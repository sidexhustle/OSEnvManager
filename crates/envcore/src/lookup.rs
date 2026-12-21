//! Executable lookup: which file a command name resolves to, emulating `cmd.exe`/PowerShell PATH + PATHEXT
//! resolution on Windows and `command -v` on Linux.

use crate::envmap::{EnvMap, Flavor};
use crate::expand::expand_windows;
use crate::model::{Scope, WindowsState};
use crate::pathlist::{PathList, normalize_path, unquote_entry};
use crate::winenv::RegKind;

/// One PATH entry with its origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathEntryRef {
    /// Position in the effective PATH (0 = searched first).
    pub position: usize,
    pub raw: String,
    pub expanded: String,
    pub scope: Scope,
    /// Index inside its own scope's list.
    pub scope_index: usize,
}

/// Directory listing access (cached by the caller).
pub trait DirLister {
    /// File names in `dir`, or `None` when the directory does not exist/cannot be read.
    fn list(&self, dir: &str) -> Option<Vec<String>>;
    /// Microsoft Store app execution alias (zero-byte reparse point).
    fn is_app_alias(&self, _path: &str) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    Executable,
    Script,
    AppAlias,
    Shim,
}

impl MatchKind {
    pub fn label(self) -> &'static str {
        match self {
            MatchKind::Executable => "executable",
            MatchKind::Script => "script",
            MatchKind::AppAlias => "app execution alias",
            MatchKind::Shim => "shim",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExeMatch {
    pub path: String,
    pub entry: PathEntryRef,
    pub kind: MatchKind,
}

pub const DEFAULT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC";

pub fn pathext_list(value: Option<&str>) -> Vec<String> {
    value
        .filter(|v| !v.trim().is_empty())
        .unwrap_or(DEFAULT_PATHEXT)
        .split(';')
        .map(|e| e.trim().to_uppercase())
        .filter(|e| e.starts_with('.') && e.len() > 1)
        .collect()
}

/// Effective Windows PATH entries for new processes: system entries first, then user entries, each expanded
/// against the fresh environment. `user_path`/`system_path` override the registry values (pending changes).
pub fn windows_path_entries(
    state: &WindowsState,
    system_path: Option<(&str, RegKind)>,
    user_path: Option<(&str, RegKind)>,
) -> Vec<PathEntryRef> {
    let env = &state.fresh;
    let mut out = Vec::new();
    let sys = system_path.or_else(|| state.system_value("Path").map(|v| (v.value.as_str(), v.kind)));
    let usr = user_path.or_else(|| state.user_value("Path").map(|v| (v.value.as_str(), v.kind)));
    for (scope, value) in [(Scope::WinSystem, sys), (Scope::WinUser, usr)] {
        let Some((raw, kind)) = value else { continue };
        for (i, e) in PathList::parse(raw, Flavor::Windows)
            .entries
            .into_iter()
            .enumerate()
        {
            let expanded = if kind == RegKind::ExpandSz {
                expand_windows(&e, |n| env.get(n).map(str::to_string)).text
            } else {
                e.clone()
            };
            out.push(PathEntryRef {
                position: out.len(),
                raw: e,
                expanded,
                scope,
                scope_index: i,
            });
        }
    }
    out
}

/// PATH entries of an already-expanded PATH value (e.g. a WSL environment or a temporary environment).
pub fn plain_path_entries(flavor: Flavor, value: &str, scope: Scope) -> Vec<PathEntryRef> {
    PathList::parse(value, flavor)
        .entries
        .into_iter()
        .enumerate()
        .map(|(i, e)| PathEntryRef {
            position: i,
            raw: e.clone(),
            expanded: e,
            scope,
            scope_index: i,
        })
        .collect()
}

fn is_shim_dir(dir_upper: &str) -> bool {
    dir_upper.ends_with(r"\CHOCOLATEY\BIN")
        || dir_upper.ends_with(r"\COMMON FILES\ORACLE\JAVA\JAVAPATH")
        || dir_upper.ends_with(r"\SCOOP\SHIMS")
        || dir_upper.contains(r"\VOLTA\BIN")
        || dir_upper.ends_with(r"\.PYENV\PYENV-WIN\SHIMS")
}

/// Resolves `name` on Windows. Returns every match in priority order (first = what runs).
pub fn windows_lookup(
    name: &str,
    entries: &[PathEntryRef],
    pathext: &[String],
    fs: &dyn DirLister,
) -> Vec<ExeMatch> {
    let name = name.trim();
    if name.is_empty() || name.contains(['\\', '/', ':']) {
        return Vec::new();
    }
    let upper = name.to_uppercase();
    let has_ext = pathext.iter().any(|e| upper.ends_with(e.as_str()));
    let candidates: Vec<String> = if has_ext {
        vec![upper.clone()]
    } else {
        pathext.iter().map(|e| format!("{upper}{e}")).collect()
    };
    let mut out = Vec::new();
    let mut seen_dirs: Vec<String> = Vec::new();
    for entry in entries {
        let dir = unquote_entry(&entry.expanded);
        if dir.is_empty() {
            continue;
        }
        let norm = normalize_path(Flavor::Windows, &dir);
        if seen_dirs.contains(&norm) {
            continue; // duplicate entries do not produce new matches
        }
        seen_dirs.push(norm.clone());
        let Some(files) = fs.list(&dir) else { continue };
        for cand in &candidates {
            if let Some(actual) = files.iter().find(|f| f.to_uppercase() == *cand) {
                let sep = if dir.ends_with('\\') { "" } else { "\\" };
                let path = format!("{dir}{sep}{actual}");
                let ext = cand.rsplit('.').next().unwrap_or("");
                let kind = if fs.is_app_alias(&path) {
                    MatchKind::AppAlias
                } else if is_shim_dir(&norm) {
                    MatchKind::Shim
                } else if matches!(ext, "EXE" | "COM") {
                    MatchKind::Executable
                } else {
                    MatchKind::Script
                };
                out.push(ExeMatch {
                    path,
                    entry: entry.clone(),
                    kind,
                });
            }
        }
    }
    out
}

/// Annotates paths found inside WSL (in PATH order) with their PATH entries.
pub fn annotate_posix_matches(paths: &[String], entries: &[PathEntryRef]) -> Vec<ExeMatch> {
    paths
        .iter()
        .filter_map(|p| {
            let dir = p
                .rsplit_once('/')
                .map(|(d, _)| if d.is_empty() { "/" } else { d })
                .unwrap_or("/");
            let nd = normalize_path(Flavor::Posix, dir);
            let entry = entries
                .iter()
                .find(|e| normalize_path(Flavor::Posix, &e.expanded) == nd)?
                .clone();
            let kind = if p.starts_with("/mnt/") {
                MatchKind::Script
            } else {
                MatchKind::Executable
            };
            Some(ExeMatch {
                path: p.clone(),
                entry,
                kind,
            })
        })
        .collect()
}

/// Common developer commands offered as quick lookups.
pub const COMMON_COMMANDS: &[&str] = &[
    "java", "javac", "mvn", "gradle", "python", "pip", "node", "npm", "go", "git",
];

/// Human-readable notes about a lookup result.
pub fn lookup_notes(flavor: Flavor, name: &str, matches: &[ExeMatch]) -> Vec<String> {
    let mut notes = Vec::new();
    if matches.is_empty() {
        notes.push(format!("'{name}' was not found in any PATH directory."));
        return notes;
    }
    if matches.len() > 1 {
        notes.push(format!(
            "{} matches: the first one runs; the others are shadowed by PATH order.",
            matches.len()
        ));
    }
    if let Some(first) = matches.first() {
        match first.kind {
            MatchKind::AppAlias => notes.push(
                "The first match is a Microsoft Store app execution alias; it may open the Store instead of running an installed program.".into(),
            ),
            MatchKind::Shim => notes.push("The first match is a shim/launcher that forwards to another installation.".into()),
            _ => {}
        }
        if flavor == Flavor::Windows {
            if first.entry.scope == Scope::WinSystem
                && matches.iter().any(|m| m.entry.scope == Scope::WinUser)
            {
                notes.push("System PATH entries are searched before user PATH entries.".into());
            }
            notes.push("cmd.exe also searches the current directory first; programs that start a command directly only consider .exe files.".into());
        }
    }
    notes
}

/// Builds the effective environment's PATH entries for a plain env map.
pub fn env_path_entries(env: &EnvMap) -> Vec<PathEntryRef> {
    let flavor = env.flavor();
    let scope = if flavor == Flavor::Windows {
        Scope::WinProcess
    } else {
        Scope::WslRuntime
    };
    env.get(flavor.path_var())
        .map(|p| plain_path_entries(flavor, p, scope))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::winenv::RegValue;
    use std::collections::BTreeMap;

    struct Fs(BTreeMap<String, Vec<&'static str>>, Vec<&'static str>);

    impl DirLister for Fs {
        fn list(&self, dir: &str) -> Option<Vec<String>> {
            self.0.get(dir).map(|v| v.iter().map(|s| s.to_string()).collect())
        }

        fn is_app_alias(&self, path: &str) -> bool {
            self.1.contains(&path)
        }
    }

    fn state() -> WindowsState {
        let mut s = WindowsState::empty();
        s.system = vec![RegValue::new(
            "Path",
            r"C:\Program Files\Common Files\Oracle\Java\javapath;%SystemRoot%\system32",
            RegKind::ExpandSz,
        )];
        s.user = vec![
            RegValue::new(
                "Path",
                r"%JAVA_HOME%\bin;C:\Users\me\AppData\Local\Microsoft\WindowsApps;C:\tools\",
                RegKind::ExpandSz,
            ),
            RegValue::new("JAVA_HOME", r"C:\jdk21", RegKind::Sz),
        ];
        s.fresh = EnvMap::from_pairs(
            Flavor::Windows,
            [("SystemRoot", r"C:\WINDOWS"), ("JAVA_HOME", r"C:\jdk21")],
        );
        s
    }

    fn fs() -> Fs {
        let mut m = BTreeMap::new();
        m.insert(
            r"C:\Program Files\Common Files\Oracle\Java\javapath".to_string(),
            vec!["java.exe", "javaw.exe"],
        );
        m.insert(r"C:\WINDOWS\system32".to_string(), vec!["cmd.exe", "where.exe"]);
        m.insert(r"C:\jdk21\bin".to_string(), vec!["java.exe", "javac.exe"]);
        m.insert(
            r"C:\Users\me\AppData\Local\Microsoft\WindowsApps".to_string(),
            vec!["python.exe", "python3.exe"],
        );
        m.insert(r"C:\tools\".to_string(), vec!["mvn.cmd", "MVN.bat", "Python.exe"]);
        Fs(
            m,
            vec![r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\python.exe"],
        )
    }

    #[test]
    fn system_before_user_and_shims() {
        let entries = windows_path_entries(&state(), None, None);
        assert_eq!(entries[0].scope, Scope::WinSystem);
        assert_eq!(entries[2].expanded, r"C:\jdk21\bin");
        let m = windows_lookup("java", &entries, &pathext_list(None), &fs());
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].kind, MatchKind::Shim, "Oracle javapath shim wins");
        assert_eq!(m[1].path, r"C:\jdk21\bin\java.exe");
        let notes = lookup_notes(Flavor::Windows, "java", &m);
        assert!(
            notes
                .iter()
                .any(|n| n.contains("System PATH entries are searched before"))
        );
    }

    #[test]
    fn pathext_order_and_aliases() {
        let entries = windows_path_entries(&state(), None, None);
        let m = windows_lookup("mvn", &entries, &pathext_list(Some(".COM;.EXE;.BAT;.CMD")), &fs());
        assert_eq!(
            m.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(),
            vec![r"C:\tools\MVN.bat", r"C:\tools\mvn.cmd"]
        );
        let m = windows_lookup("python", &entries, &pathext_list(None), &fs());
        assert_eq!(m[0].kind, MatchKind::AppAlias);
        assert_eq!(m[1].path, r"C:\tools\Python.exe");
        let m = windows_lookup("java.exe", &entries, &pathext_list(None), &fs());
        assert_eq!(m.len(), 2);
        assert!(windows_lookup("..\\evil", &entries, &pathext_list(None), &fs()).is_empty());
    }

    #[test]
    fn pending_path_overrides() {
        let entries = windows_path_entries(&state(), None, Some((r"C:\tools", RegKind::Sz)));
        let m = windows_lookup("java", &entries, &pathext_list(None), &fs());
        assert_eq!(m.len(), 1, "jdk entry removed by the pending user Path");
    }

    #[test]
    fn posix_annotation() {
        let entries = plain_path_entries(
            Flavor::Posix,
            "/usr/local/bin:/usr/bin:/mnt/c/Program Files/nodejs",
            Scope::WslRuntime,
        );
        let m = annotate_posix_matches(
            &["/usr/bin/node".into(), "/mnt/c/Program Files/nodejs/npm".into()],
            &entries,
        );
        assert_eq!(m[0].entry.position, 1);
        assert_eq!(m[1].entry.position, 2);
    }
}
