//! Environment profiles: reusable sets of variables, PATH modifications and runtime selections that can be
//! applied persistently (through the review pipeline) or used for temporary sessions.

use crate::changes::{ChangeOp, ChangeSet, DefRef, Original, WriteTarget};
use crate::envmap::{EnvMap, Flavor};
use crate::expand::expand_windows;
use crate::model::{EnvId, WindowsState, WslState};
use crate::names::{validate_name, validate_value};
use crate::pathlist::{PathList, normalize_path};
use crate::shellcfg::{FileSyntax, ValueMode, path_entries};
use crate::winenv::RegKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ProfileTarget {
    WindowsUser,
    WindowsSystem,
    Wsl { distro: String },
}

impl ProfileTarget {
    pub fn label(&self) -> String {
        match self {
            ProfileTarget::WindowsUser => "Windows — user variables".into(),
            ProfileTarget::WindowsSystem => "Windows — system variables".into(),
            ProfileTarget::Wsl { distro } => format!("WSL — {distro}"),
        }
    }

    pub fn flavor(&self) -> Flavor {
        match self {
            ProfileTarget::Wsl { .. } => Flavor::Posix,
            _ => Flavor::Windows,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileVar {
    pub name: String,
    /// `None` removes (unsets) the variable.
    pub value: Option<String>,
    #[serde(default)]
    pub sensitive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathOpKind {
    Prepend,
    Append,
    Remove,
}

impl PathOpKind {
    pub fn label(self) -> &'static str {
        match self {
            PathOpKind::Prepend => "Add to the beginning",
            PathOpKind::Append => "Add to the end",
            PathOpKind::Remove => "Remove",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathOp {
    pub kind: PathOpKind,
    pub entry: String,
}

/// Runtime selection: kind label (e.g. "Java") and installation directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeSel {
    pub kind: String,
    pub home: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub target: ProfileTarget,
    #[serde(default)]
    pub vars: Vec<ProfileVar>,
    #[serde(default)]
    pub path: Vec<PathOp>,
    #[serde(default)]
    pub runtimes: Vec<RuntimeSel>,
    #[serde(default)]
    pub created_utc: String,
    #[serde(default)]
    pub modified_utc: String,
}

/// Home variable and PATH sub-directories for a runtime kind label.
pub fn runtime_layout(kind: &str, flavor: Flavor) -> (Option<&'static str>, Vec<&'static str>) {
    match (kind.to_ascii_lowercase().as_str(), flavor) {
        ("java" | "jdk", _) => (Some("JAVA_HOME"), vec!["bin"]),
        ("maven", _) => (Some("MAVEN_HOME"), vec!["bin"]),
        ("gradle", _) => (Some("GRADLE_HOME"), vec!["bin"]),
        ("go", _) => (Some("GOROOT"), vec!["bin"]),
        ("node" | "node.js" | "nodejs", Flavor::Windows) => (None, vec![""]),
        ("python", Flavor::Windows) => (None, vec!["", "Scripts"]),
        ("node" | "node.js" | "nodejs" | "python", Flavor::Posix) => (None, vec!["bin"]),
        _ => (None, vec![]),
    }
}

impl Profile {
    pub fn new(id: String, name: String, target: ProfileTarget, now_utc: &str) -> Self {
        Self {
            id,
            name,
            description: String::new(),
            target,
            vars: Vec::new(),
            path: Vec::new(),
            runtimes: Vec::new(),
            created_utc: now_utc.into(),
            modified_utc: now_utc.into(),
        }
    }

    /// Problems that prevent using the profile (empty = valid).
    pub fn validate(&self) -> Vec<String> {
        let flavor = self.target.flavor();
        let mut out = Vec::new();
        if self.name.trim().is_empty() {
            out.push("The profile needs a name.".into());
        }
        for v in &self.vars {
            if let Err(e) = validate_name(flavor, &v.name) {
                out.push(format!(
                    "{}: {e}",
                    if v.name.is_empty() { "(unnamed)" } else { &v.name }
                ));
            }
            if let Some(val) = &v.value
                && let Err(e) = validate_value(flavor, val)
            {
                out.push(format!("{}: {e}", v.name));
            }
            if flavor.names_equal(&v.name, flavor.path_var()) {
                out.push("Use PATH modifications instead of setting PATH directly.".into());
            }
        }
        for p in &self.path {
            if p.entry.trim().is_empty() {
                out.push("A PATH modification has an empty entry.".into());
            }
        }
        for r in &self.runtimes {
            if runtime_layout(&r.kind, flavor).1.is_empty() {
                out.push(format!("Unknown runtime kind '{}'.", r.kind));
            }
            if r.home.trim().is_empty() {
                out.push(format!("{}: no installation directory selected.", r.kind));
            }
        }
        out
    }

    /// Variables and PATH operations including those implied by runtime selections.
    pub fn resolved(&self) -> (Vec<ProfileVar>, Vec<PathOp>) {
        let flavor = self.target.flavor();
        let mut vars = self.vars.clone();
        let mut path_pre: Vec<PathOp> = Vec::new();
        for r in &self.runtimes {
            let (home_var, subdirs) = runtime_layout(&r.kind, flavor);
            if let Some(hv) = home_var {
                vars.retain(|v| !flavor.names_equal(&v.name, hv));
                vars.push(ProfileVar {
                    name: hv.into(),
                    value: Some(r.home.clone()),
                    sensitive: false,
                });
            }
            for sd in subdirs {
                let entry = match (home_var, flavor) {
                    (Some(hv), Flavor::Windows) => format!(
                        "%{hv}%{}",
                        if sd.is_empty() {
                            String::new()
                        } else {
                            format!("\\{sd}")
                        }
                    ),
                    (Some(hv), Flavor::Posix) => format!(
                        "${hv}{}",
                        if sd.is_empty() {
                            String::new()
                        } else {
                            format!("/{sd}")
                        }
                    ),
                    (None, Flavor::Windows) => {
                        if sd.is_empty() {
                            r.home.clone()
                        } else {
                            format!("{}\\{sd}", r.home.trim_end_matches('\\'))
                        }
                    }
                    (None, Flavor::Posix) => {
                        if sd.is_empty() {
                            r.home.clone()
                        } else {
                            format!("{}/{sd}", r.home.trim_end_matches('/'))
                        }
                    }
                };
                path_pre.push(PathOp {
                    kind: PathOpKind::Prepend,
                    entry,
                });
            }
        }
        path_pre.extend(self.path.iter().cloned());
        (vars, path_pre)
    }
}

/// Applies PATH operations to a list of raw entries. `eq` compares entries.
pub fn apply_path_ops(entries: &mut Vec<String>, ops: &[PathOp], eq: impl Fn(&str, &str) -> bool) {
    let mut prepend_at = 0usize;
    for op in ops {
        match op.kind {
            PathOpKind::Remove => entries.retain(|e| !eq(e, &op.entry)),
            PathOpKind::Prepend => {
                if let Some(pos) = entries.iter().position(|e| eq(e, &op.entry)) {
                    let e = entries.remove(pos);
                    let at = prepend_at.min(entries.len());
                    entries.insert(at, e);
                } else {
                    entries.insert(prepend_at.min(entries.len()), op.entry.clone());
                }
                prepend_at += 1;
            }
            PathOpKind::Append => {
                if !entries.iter().any(|e| eq(e, &op.entry)) {
                    entries.push(op.entry.clone());
                }
            }
        }
    }
}

/// Plans a persistent Windows apply of `profile` as pending changes. Returns the number of changes added.
pub fn plan_windows(
    profile: &Profile,
    state: &WindowsState,
    changes: &mut ChangeSet,
) -> Result<usize, String> {
    let problems = profile.validate();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let (target, list) = match profile.target {
        ProfileTarget::WindowsUser => (WriteTarget::WinUser, &state.user),
        ProfileTarget::WindowsSystem => (WriteTarget::WinSystem, &state.system),
        ProfileTarget::Wsl { .. } => return Err("This profile targets WSL.".into()),
    };
    let origin = format!("Profile '{}'", profile.name);
    let (vars, path_ops) = profile.resolved();
    let mut added = 0;
    for v in &vars {
        let current = list
            .iter()
            .find(|r| Flavor::Windows.names_equal(&r.name, &v.name));
        let original = current.map(|c| Original {
            value: c.value.clone(),
            reg_kind: Some(c.kind),
        });
        let op = match &v.value {
            Some(val) => {
                if current.is_some_and(|c| &c.value == val) {
                    continue;
                }
                ChangeOp::Set {
                    value: val.clone(),
                    reg_kind: None,
                    mode: ValueMode::Expand,
                }
            }
            None => {
                if current.is_none() {
                    continue;
                }
                ChangeOp::Delete
            }
        };
        if changes
            .upsert(EnvId::Windows, target.clone(), &v.name, op, original, &origin)
            .is_some()
        {
            added += 1;
        }
    }
    if !path_ops.is_empty() {
        let current = list.iter().find(|r| r.name.eq_ignore_ascii_case("Path"));
        let base = changes
            .find(&EnvId::Windows, &target, "Path")
            .and_then(|c| c.new_value().map(str::to_string))
            .or_else(|| current.map(|c| c.value.clone()))
            .unwrap_or_default();
        let mut list_p = PathList::parse(&base, Flavor::Windows);
        let lookup = |n: &str| state.fresh.get(n).map(str::to_string);
        apply_path_ops(&mut list_p.entries, &path_ops, |a, b| {
            a.eq_ignore_ascii_case(b)
                || normalize_path(Flavor::Windows, &expand_windows(a, lookup).text)
                    == normalize_path(Flavor::Windows, &expand_windows(b, lookup).text)
        });
        let new_value = list_p.to_string();
        if Some(new_value.as_str()) != current.map(|c| c.value.as_str())
            || changes.find(&EnvId::Windows, &target, "Path").is_some()
        {
            let kind = if new_value.contains('%') {
                Some(RegKind::ExpandSz)
            } else {
                current.map(|c| c.kind)
            };
            let original = current.map(|c| Original {
                value: c.value.clone(),
                reg_kind: Some(c.kind),
            });
            let name = current.map(|c| c.name.clone()).unwrap_or_else(|| "Path".into());
            if changes
                .upsert(
                    EnvId::Windows,
                    target.clone(),
                    &name,
                    ChangeOp::Set {
                        value: new_value,
                        reg_kind: kind,
                        mode: ValueMode::Expand,
                    },
                    original,
                    &origin,
                )
                .is_some()
            {
                added += 1;
            }
        }
    }
    Ok(added)
}

/// Plans a persistent WSL apply: existing editable definitions are edited in place, new variables go to the
/// managed block, PATH operations edit (or create) the managed `PATH` line.
pub fn plan_wsl(profile: &Profile, state: &WslState, changes: &mut ChangeSet) -> Result<usize, String> {
    let problems = profile.validate();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let ProfileTarget::Wsl { distro } = &profile.target else {
        return Err("This profile targets Windows.".into());
    };
    if distro != &state.distro {
        return Err(format!("This profile targets '{distro}'."));
    }
    let Some(managed) = state.managed_target.clone() else {
        return Err("Your login shell is not supported for writing (fish).".into());
    };
    let managed_file = state.file(&managed);
    let managed_sha = managed_file
        .filter(|f| f.exists)
        .map(|f| f.sha256.clone())
        .unwrap_or_default();
    let env = EnvId::Wsl(distro.clone());
    let origin = format!("Profile '{}'", profile.name);
    let (vars, path_ops) = profile.resolved();
    let mut added = 0;
    // Find the last editable user definition of a name (the one that most likely wins).
    let find_def = |name: &str| {
        let mut found = None;
        for f in state
            .files
            .iter()
            .filter(|f| f.exists && !f.system && f.syntax == FileSyntax::Shell)
        {
            for d in f.parsed.defs.iter().filter(|d| d.name == name && d.editable()) {
                found = Some((f, d));
            }
        }
        found
    };
    for v in &vars {
        let (target, original) = match find_def(&v.name) {
            Some((f, d)) => (
                WriteTarget::WslFile {
                    path: f.path.clone(),
                    syntax: f.syntax,
                    system: false,
                    existing: Some(DefRef {
                        line: d.line,
                        stmt_start: d.stmt.start,
                        raw_value: d.raw_value.clone(),
                    }),
                    base_sha256: f.sha256.clone(),
                },
                Some(Original {
                    value: d.value.to_editable(),
                    reg_kind: None,
                }),
            ),
            None => {
                if v.value.is_none() {
                    continue;
                }
                (
                    WriteTarget::WslFile {
                        path: managed.clone(),
                        syntax: FileSyntax::Shell,
                        system: false,
                        existing: None,
                        base_sha256: managed_sha.clone(),
                    },
                    None,
                )
            }
        };
        let op = match &v.value {
            Some(val) => ChangeOp::Set {
                value: val.clone(),
                reg_kind: None,
                mode: ValueMode::Expand,
            },
            None => ChangeOp::Delete,
        };
        if changes
            .upsert(env.clone(), target, &v.name, op, original, &origin)
            .is_some()
        {
            added += 1;
        }
    }
    if !path_ops.is_empty() {
        // Managed PATH definition inside the block (self-referencing $PATH).
        let managed_def = managed_file.and_then(|f| {
            f.parsed
                .defs
                .iter()
                .rfind(|d| d.name == "PATH" && d.in_managed_block && d.editable())
        });
        let (target, original, mut entries) = match managed_def {
            Some(d) => (
                WriteTarget::WslFile {
                    path: managed.clone(),
                    syntax: FileSyntax::Shell,
                    system: false,
                    existing: Some(DefRef {
                        line: d.line,
                        stmt_start: d.stmt.start,
                        raw_value: d.raw_value.clone(),
                    }),
                    base_sha256: managed_sha.clone(),
                },
                Some(Original {
                    value: d.value.to_editable(),
                    reg_kind: None,
                }),
                path_entries(&d.value).unwrap_or_else(|| vec!["$PATH".into()]),
            ),
            None => (
                WriteTarget::WslFile {
                    path: managed.clone(),
                    syntax: FileSyntax::Shell,
                    system: false,
                    existing: None,
                    base_sha256: managed_sha.clone(),
                },
                None,
                vec!["$PATH".to_string()],
            ),
        };
        if !entries.iter().any(|e| e == "$PATH" || e == "${PATH}") {
            entries.push("$PATH".into());
        }
        apply_path_ops(&mut entries, &path_ops, |a, b| a == b);
        let value = entries.join(":");
        if changes
            .upsert(
                env,
                target,
                "PATH",
                ChangeOp::Set {
                    value,
                    reg_kind: None,
                    mode: ValueMode::Expand,
                },
                original,
                &origin,
            )
            .is_some()
        {
            added += 1;
        }
    }
    Ok(added)
}

/// Environment for a temporary Windows session: `base` (the fresh environment) with the profile applied.
/// References like `%JAVA_HOME%` are expanded because a process environment is never expanded again.
pub fn temp_env_windows(profile: &Profile, base: &EnvMap) -> EnvMap {
    let mut env = base.clone();
    let (vars, path_ops) = profile.resolved();
    for v in &vars {
        match &v.value {
            Some(val) => {
                let e = expand_windows(val, |n| env.get(n).map(str::to_string)).text;
                env.set(v.name.clone(), e);
            }
            None => {
                env.remove(&v.name);
            }
        }
    }
    if !path_ops.is_empty() {
        let mut list = PathList::parse(env.get("Path").unwrap_or(""), Flavor::Windows);
        let ops: Vec<PathOp> = path_ops
            .iter()
            .map(|o| PathOp {
                kind: o.kind,
                entry: expand_windows(&o.entry, |n| env.get(n).map(str::to_string)).text,
            })
            .collect();
        apply_path_ops(&mut list.entries, &ops, |a, b| {
            normalize_path(Flavor::Windows, a) == normalize_path(Flavor::Windows, b)
        });
        let name = env.name_of("Path").unwrap_or("Path").to_string();
        env.set(name, list.to_string());
    }
    env
}

/// `export` lines (rendered, injection-safe) for a temporary WSL session.
pub fn temp_exports_wsl(profile: &Profile) -> Result<Vec<String>, String> {
    let (vars, path_ops) = profile.resolved();
    let mut out = Vec::new();
    for v in &vars {
        match &v.value {
            Some(val) => out.push(format!(
                "export {}={}",
                v.name,
                crate::shellcfg::render_value(val, ValueMode::Expand).map_err(|e| e.to_string())?
            )),
            None => out.push(format!("unset {}", v.name)),
        }
    }
    if !path_ops.is_empty() {
        let mut entries = vec!["$PATH".to_string()];
        apply_path_ops(&mut entries, &path_ops, |a, b| a == b);
        out.push(format!(
            "export PATH={}",
            crate::shellcfg::render_path_value(&entries).map_err(|e| e.to_string())?
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WslFile;
    use crate::shellcfg::parse;
    use crate::winenv::RegValue;

    fn win_state() -> WindowsState {
        let mut s = WindowsState::empty();
        s.user = vec![
            RegValue::new("Path", r"C:\old-jdk\bin;C:\tools", RegKind::Sz),
            RegValue::new("REMOVE_ME", "x", RegKind::Sz),
        ];
        s.fresh = EnvMap::from_pairs(
            Flavor::Windows,
            [
                ("Path", r"C:\WINDOWS;C:\old-jdk\bin;C:\tools"),
                ("REMOVE_ME", "x"),
            ],
        );
        s
    }

    fn profile() -> Profile {
        let mut p = Profile::new(
            "p1".into(),
            "Java 21".into(),
            ProfileTarget::WindowsUser,
            "2026-12-21T00:00:00Z",
        );
        p.runtimes.push(RuntimeSel {
            kind: "Java".into(),
            home: r"C:\jdk21".into(),
        });
        p.vars.push(ProfileVar {
            name: "SPRING_PROFILES_ACTIVE".into(),
            value: Some("dev".into()),
            sensitive: false,
        });
        p.vars.push(ProfileVar {
            name: "REMOVE_ME".into(),
            value: None,
            sensitive: false,
        });
        p.path.push(PathOp {
            kind: PathOpKind::Remove,
            entry: r"C:\old-jdk\bin".into(),
        });
        p.path.push(PathOp {
            kind: PathOpKind::Append,
            entry: r"C:\extra".into(),
        });
        p
    }

    #[test]
    fn windows_persistent_plan() {
        let mut cs = ChangeSet::new();
        let n = plan_windows(&profile(), &win_state(), &mut cs).unwrap();
        assert_eq!(n, 4);
        let path = cs.iter().find(|c| c.name == "Path").unwrap();
        assert_eq!(path.new_value(), Some(r"%JAVA_HOME%\bin;C:\tools;C:\extra"));
        assert_eq!(path.effective_reg_kind(), RegKind::ExpandSz);
        assert!(
            cs.iter()
                .any(|c| c.name == "JAVA_HOME" && c.new_value() == Some(r"C:\jdk21"))
        );
        assert!(
            cs.iter()
                .any(|c| c.name == "REMOVE_ME" && c.new_value().is_none())
        );
        // Applying again on top of the pending state is idempotent.
        let n2 = plan_windows(&profile(), &win_state(), &mut cs).unwrap();
        assert!(n2 <= 4);
        assert_eq!(cs.len(), 4);
    }

    #[test]
    fn temporary_windows_env() {
        let env = temp_env_windows(&profile(), &win_state().fresh);
        assert_eq!(env.get("JAVA_HOME"), Some(r"C:\jdk21"));
        assert_eq!(
            env.get("Path"),
            Some(r"C:\jdk21\bin;C:\WINDOWS;C:\tools;C:\extra")
        );
        assert!(!env.contains("REMOVE_ME"));
    }

    #[test]
    fn validation() {
        let mut p = profile();
        p.vars.push(ProfileVar {
            name: "A=B".into(),
            value: Some("1".into()),
            sensitive: false,
        });
        p.vars.push(ProfileVar {
            name: "PATH".into(),
            value: Some("x".into()),
            sensitive: false,
        });
        p.name = " ".into();
        assert_eq!(p.validate().len(), 3);
    }

    #[test]
    fn wsl_plan_and_temp_exports() {
        let profile_src = "export JAVA_HOME=/opt/jdk17\n";
        let mut f = WslFile {
            path: "/home/u/.profile".into(),
            syntax: FileSyntax::Shell,
            system: false,
            exists: true,
            readable: true,
            content: profile_src.into(),
            sha256: "h".into(),
            parsed: Default::default(),
        };
        f.parsed = parse(f.syntax, &f.content);
        let st = WslState {
            distro: "U".into(),
            user: "u".into(),
            home: "/home/u".into(),
            shell: "/bin/bash".into(),
            files: vec![f],
            base_env: EnvMap::new(Flavor::Posix),
            effective_env: EnvMap::new(Flavor::Posix),
            managed_target: Some("/home/u/.profile".into()),
            dir_exists: Default::default(),
            append_windows_path: true,
            warnings: vec![],
        };
        let mut p = Profile::new(
            "w".into(),
            "WSL Java".into(),
            ProfileTarget::Wsl { distro: "U".into() },
            "",
        );
        p.runtimes.push(RuntimeSel {
            kind: "Java".into(),
            home: "/opt/jdk21".into(),
        });
        p.vars.push(ProfileVar {
            name: "EDITOR".into(),
            value: Some("vim".into()),
            sensitive: false,
        });
        let mut cs = ChangeSet::new();
        assert_eq!(plan_wsl(&p, &st, &mut cs).unwrap(), 3);
        let java = cs.iter().find(|c| c.name == "JAVA_HOME").unwrap();
        assert!(
            matches!(
                &java.target,
                WriteTarget::WslFile {
                    existing: Some(_),
                    ..
                }
            ),
            "edited in place"
        );
        let path = cs.iter().find(|c| c.name == "PATH").unwrap();
        assert_eq!(path.new_value(), Some("$JAVA_HOME/bin:$PATH"));
        let exports = temp_exports_wsl(&p).unwrap();
        assert_eq!(
            exports,
            vec![
                "export EDITOR=\"vim\"",
                "export JAVA_HOME=\"/opt/jdk21\"",
                "export PATH=\"$JAVA_HOME/bin:$PATH\""
            ]
        );
    }
}
