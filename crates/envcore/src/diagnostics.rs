//! Environment diagnostics. Pure functions over loaded snapshots that produce findings; a finding may carry a
//! proposed fix, which only becomes pending changes when the user explicitly asks for it.

use crate::changes::{ChangeOp, ChangeSet, Original, WriteTarget};
use crate::envmap::Flavor;
use crate::expand::{find_cycles, windows_references};
use crate::lookup::{DirLister, MatchKind, pathext_list, windows_lookup, windows_path_entries};
use crate::model::{EnvId, Scope, WindowsState, WslState};
use crate::pathlist::{PathList, analyze, normalize_path, unquote_entry};
use crate::shellcfg::ValueMode;
use crate::winenv::RegKind;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Info => "Info",
        }
    }
}

/// A proposed change (becomes a pending change only after the user accepts it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedChange {
    pub env: EnvId,
    pub target: WriteTarget,
    pub name: String,
    pub op: ChangeOp,
    pub original: Option<Original>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fix {
    Changes {
        label: String,
        changes: Vec<ProposedChange>,
    },
    /// Notify running applications (WM_SETTINGCHANGE); harmless.
    Broadcast,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Stable identifier (used to remember dismissed findings).
    pub id: String,
    pub severity: Severity,
    pub environment: String,
    pub title: String,
    pub detail: String,
    pub why: String,
    pub suggestion: String,
    pub impact: String,
    pub subject: Option<String>,
    pub fix: Option<Fix>,
}

impl Finding {
    /// Adds the fix's changes to `changes`. Returns the number of changes added.
    pub fn stage_fix(&self, changes: &mut ChangeSet) -> usize {
        let Some(Fix::Changes { changes: list, .. }) = &self.fix else {
            return 0;
        };
        list.iter()
            .filter(|p| {
                changes
                    .upsert(
                        p.env.clone(),
                        p.target.clone(),
                        &p.name,
                        p.op.clone(),
                        p.original.clone(),
                        &format!("Fix: {}", self.title),
                    )
                    .is_some()
            })
            .count()
    }
}

/// Developer tools checked for shadowed executables.
const DEV_TOOLS: &[&str] = &[
    "java", "javac", "mvn", "gradle", "python", "python3", "pip", "node", "npm", "go", "git", "dotnet",
    "cargo",
];

/// (home variable, executable) pairs checked for consistency.
const HOME_VARS: &[(&str, &str)] = &[
    ("JAVA_HOME", "java"),
    ("MAVEN_HOME", "mvn"),
    ("M2_HOME", "mvn"),
    ("GRADLE_HOME", "gradle"),
    ("GOROOT", "go"),
];

fn path_without(raw: &str, flavor: Flavor, remove: &[usize]) -> String {
    let mut l = PathList::parse(raw, flavor);
    let mut i = 0usize;
    l.entries.retain(|_| {
        let keep = !remove.contains(&i);
        i += 1;
        keep
    });
    l.to_string()
}

fn set_change(
    env: EnvId,
    target: WriteTarget,
    name: &str,
    value: String,
    kind: Option<RegKind>,
    orig: (&str, Option<RegKind>),
) -> ProposedChange {
    ProposedChange {
        env,
        target,
        name: name.to_string(),
        op: ChangeOp::Set {
            value,
            reg_kind: kind,
            mode: ValueMode::Expand,
        },
        original: Some(Original {
            value: orig.0.to_string(),
            reg_kind: orig.1,
        }),
    }
}

fn looks_like_dir_var(name: &str) -> bool {
    let u = name.to_uppercase();
    u.ends_with("_HOME") || u.ends_with("_ROOT") || u.ends_with("_DIR") || u == "GOROOT" || u == "GOPATH"
}

/// Windows diagnostics. `dir_exists` answers whether a directory exists; `fs` lists directories (cached).
pub fn diagnose_windows(
    state: &WindowsState,
    fs: &dyn DirLister,
    dir_exists: &dyn Fn(&str) -> bool,
) -> Vec<Finding> {
    let mut out = Vec::new();
    let env_name = "Windows";
    let lookup = |n: &str| state.fresh.get(n).map(str::to_string);

    // PATH problems per scope.
    let mut seen: BTreeMap<String, (Scope, usize)> = BTreeMap::new();
    for (scope, target, label) in [
        (Scope::WinSystem, WriteTarget::WinSystem, "System Path"),
        (Scope::WinUser, WriteTarget::WinUser, "User Path"),
    ] {
        let value = match scope {
            Scope::WinSystem => state.system_value("Path"),
            _ => state.user_value("Path"),
        };
        let Some(v) = value else { continue };
        let list = PathList::parse(&v.value, Flavor::Windows);
        let analysis = analyze(
            &list,
            "Path",
            |raw| {
                if v.kind == RegKind::ExpandSz {
                    let e = crate::expand::expand_windows(raw, lookup);
                    (e.text, e.unresolved)
                } else {
                    (raw.to_string(), Vec::new())
                }
            },
            |p| Some(dir_exists(p)),
        );
        let mut remove = Vec::new();
        for a in &analysis {
            let env_label = format!("{env_name} — {label}");
            if a.empty {
                remove.push(a.index);
                continue;
            }
            if a.is_missing() {
                out.push(Finding {
                    id: format!("win.path.missing.{}.{}", scope.label(), a.normalized),
                    severity: Severity::Warning,
                    environment: env_label.clone(),
                    title: "PATH entry points to a missing directory".into(),
                    detail: format!("Entry #{} '{}' does not exist.", a.index + 1, a.raw),
                    why: "Every command lookup checks this directory first, which slows lookups and hides mistakes (for example a runtime that was uninstalled).".into(),
                    suggestion: "Remove the entry, or reinstall/restore the missing directory.".into(),
                    impact: "Removing it changes nothing for programs that work today, because the directory is empty.".into(),
                    subject: Some("Path".into()),
                    fix: Some(Fix::Changes {
                        label: "Remove this entry".into(),
                        changes: vec![set_change(EnvId::Windows, target.clone(), &v.name, path_without(&v.value, Flavor::Windows, &[a.index]), None, (&v.value, Some(v.kind)))],
                    }),
                });
            }
            if !a.unresolved.is_empty() {
                out.push(Finding {
                    id: format!("win.path.unresolved.{}.{}", scope.label(), a.raw),
                    severity: Severity::Warning,
                    environment: env_label.clone(),
                    title: "PATH entry uses an undefined variable".into(),
                    detail: format!("Entry '{}' references {} which is not defined.", a.raw, a.unresolved.join(", ")),
                    why: "Windows keeps the reference literally, so the entry points to a directory that cannot exist.".into(),
                    suggestion: format!("Define {} or correct the entry.", a.unresolved.join(", ")),
                    impact: "Defining the variable makes the entry active, which can change which programs run.".into(),
                    subject: Some("Path".into()),
                    fix: None,
                });
            }
            if let Some(first) = a.duplicate_of {
                out.push(Finding {
                    id: format!("win.path.dup.{}.{}", scope.label(), a.normalized),
                    severity: Severity::Info,
                    environment: env_label.clone(),
                    title: "Duplicate PATH entry".into(),
                    detail: format!("Entry #{} '{}' repeats entry #{}.", a.index + 1, a.raw, first + 1),
                    why: "The second occurrence is never used and makes PATH longer and harder to read."
                        .into(),
                    suggestion: "Remove the later duplicate.".into(),
                    impact: "No program behaviour changes; the first occurrence keeps its priority.".into(),
                    subject: Some("Path".into()),
                    fix: Some(Fix::Changes {
                        label: "Remove the duplicate".into(),
                        changes: vec![set_change(
                            EnvId::Windows,
                            target.clone(),
                            &v.name,
                            path_without(&v.value, Flavor::Windows, &[a.index]),
                            None,
                            (&v.value, Some(v.kind)),
                        )],
                    }),
                });
            } else if !a.empty
                && let Some((other_scope, other_idx)) = seen.get(&a.normalized)
                && *other_scope != scope
            {
                out.push(Finding {
                    id: format!("win.path.crossdup.{}", a.normalized),
                    severity: Severity::Info,
                    environment: format!("{env_name} — User and System Path"),
                    title: "Directory listed in both system and user PATH".into(),
                    detail: format!(
                        "'{}' is entry #{} of the system Path and entry #{} of the user Path.",
                        a.raw,
                        other_idx + 1,
                        a.index + 1
                    ),
                    why: "System entries are searched first, so the user entry has no effect.".into(),
                    suggestion: "Remove the user entry (or the system entry if it should only apply to you).".into(),
                    impact: "Removing the user entry changes nothing; removing the system entry affects other users.".into(),
                    subject: Some("Path".into()),
                    fix: Some(Fix::Changes {
                        label: "Remove the user entry".into(),
                        changes: vec![set_change(EnvId::Windows, target.clone(), &v.name, path_without(&v.value, Flavor::Windows, &[a.index]), None, (&v.value, Some(v.kind)))],
                    }),
                });
            }
            if !a.empty {
                seen.entry(a.normalized.clone()).or_insert((scope, a.index));
            }
            if a.quoted || a.padded {
                out.push(Finding {
                    id: format!("win.path.quoted.{}.{}", scope.label(), a.normalized),
                    severity: Severity::Info,
                    environment: env_label.clone(),
                    title: "PATH entry contains quotes or surrounding spaces".into(),
                    detail: format!("Entry '{}'.", a.raw),
                    why: "cmd.exe tolerates this, but many tools (Python, Git for Windows, build tools) do not and will not find programs in it.".into(),
                    suggestion: "Remove the quotes/spaces; PATH entries never need quotes.".into(),
                    impact: "Makes the entry work consistently in all tools.".into(),
                    subject: Some("Path".into()),
                    fix: None,
                });
            }
        }
        if !remove.is_empty() {
            out.push(Finding {
                id: format!("win.path.empty.{}", scope.label()),
                severity: Severity::Info,
                environment: format!("{env_name} — {label}"),
                title: "Empty PATH entries".into(),
                detail: format!(
                    "{} empty entr{} (';;').",
                    remove.len(),
                    if remove.len() == 1 { "y" } else { "ies" }
                ),
                why:
                    "Empty entries are ignored by Windows but some tools treat them as the current directory."
                        .into(),
                suggestion: "Remove the empty entries.".into(),
                impact: "No effect on Windows itself; avoids surprising behaviour in some tools.".into(),
                subject: Some("Path".into()),
                fix: Some(Fix::Changes {
                    label: "Remove empty entries".into(),
                    changes: vec![set_change(
                        EnvId::Windows,
                        target.clone(),
                        &v.name,
                        path_without(&v.value, Flavor::Windows, &remove),
                        None,
                        (&v.value, Some(v.kind)),
                    )],
                }),
            });
        }
        if v.value.chars().count() > 2047 {
            out.push(Finding {
                id: format!("win.path.long.{}", scope.label()),
                severity: Severity::Info,
                environment: format!("{env_name} — {label}"),
                title: "Very long PATH".into(),
                detail: format!("The {} is {} characters long.", label, v.value.chars().count()),
                why: "Some older tools and installers truncate PATH at 1024 or 2047 characters, which can silently drop entries.".into(),
                suggestion: "Remove duplicates and missing directories, or use variables such as %JAVA_HOME%\\bin to shorten entries.".into(),
                impact: "Shorter PATH values are safer to edit with other tools.".into(),
                subject: Some("Path".into()),
                fix: None,
            });
        }
    }

    // Variables: references, cycles, empty values, overrides, type mismatches, obsolete directories.
    let mut refs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (scope, target, list) in [
        (Scope::WinUser, WriteTarget::WinUser, &state.user),
        (Scope::WinSystem, WriteTarget::WinSystem, &state.system),
    ] {
        let scope_label = if scope == Scope::WinUser { "user" } else { "system" };
        for v in list.iter() {
            let r = windows_references(&v.value);
            let defined: Vec<String> = r
                .iter()
                .filter(|n| {
                    state.fresh.contains(n)
                        || state.user_value(n).is_some()
                        || state.system_value(n).is_some()
                })
                .map(|n| n.to_uppercase())
                .collect();
            refs.entry(v.name.to_uppercase())
                .or_default()
                .extend(defined.clone());
            if v.value.is_empty() {
                out.push(Finding {
                    id: format!("win.var.empty.{scope_label}.{}", v.name.to_uppercase()),
                    severity: Severity::Info,
                    environment: format!("{env_name} — {scope_label} variables"),
                    title: "Variable with an empty value".into(),
                    detail: format!("{} is defined with an empty value.", v.name),
                    why: "Windows does not create variables with empty values, so programs will not see it at all.".into(),
                    suggestion: "Set a value or delete the variable.".into(),
                    impact: "Deleting it has no effect on programs.".into(),
                    subject: Some(v.name.clone()),
                    fix: Some(Fix::Changes {
                        label: "Delete the variable".into(),
                        changes: vec![ProposedChange { env: EnvId::Windows, target: target.clone(), name: v.name.clone(), op: ChangeOp::Delete, original: Some(Original { value: v.value.clone(), reg_kind: Some(v.kind) }) }],
                    }),
                });
            }
            if v.kind == RegKind::Sz && !defined.is_empty() && !crate::winenv::is_concatenated(&v.name) {
                out.push(Finding {
                    id: format!("win.var.sz_refs.{scope_label}.{}", v.name.to_uppercase()),
                    severity: Severity::Warning,
                    environment: format!("{env_name} — {scope_label} variables"),
                    title: "Variable reference will not be expanded".into(),
                    detail: format!("{} contains {} but is stored as REG_SZ.", v.name, r.iter().map(|x| format!("%{x}%")).collect::<Vec<_>>().join(", ")),
                    why: "Only REG_EXPAND_SZ values have their %NAME% references expanded; programs see the literal text.".into(),
                    suggestion: "Change the value type to REG_EXPAND_SZ (expandable).".into(),
                    impact: "Programs will see the expanded path, which is usually what was intended.".into(),
                    subject: Some(v.name.clone()),
                    fix: Some(Fix::Changes {
                        label: "Make it expandable".into(),
                        changes: vec![set_change(EnvId::Windows, target.clone(), &v.name, v.value.clone(), Some(RegKind::ExpandSz), (&v.value, Some(v.kind)))],
                    }),
                });
            }
            if v.kind == RegKind::ExpandSz && !crate::winenv::is_concatenated(&v.name) {
                let undefined: Vec<&String> = r
                    .iter()
                    .filter(|n| {
                        !state.fresh.contains(n)
                            && state.user_value(n).is_none()
                            && state.system_value(n).is_none()
                    })
                    .collect();
                if !undefined.is_empty() {
                    out.push(Finding {
                        id: format!("win.var.unresolved.{scope_label}.{}", v.name.to_uppercase()),
                        severity: Severity::Warning,
                        environment: format!("{env_name} — {scope_label} variables"),
                        title: "Unresolved variable reference".into(),
                        detail: format!(
                            "{} references {} which is not defined.",
                            v.name,
                            undefined
                                .iter()
                                .map(|x| format!("%{x}%"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        why: "Windows keeps unresolved references literally, so the value is probably wrong."
                            .into(),
                        suggestion: "Define the referenced variable or correct the value.".into(),
                        impact: "Fixing it changes the value programs receive.".into(),
                        subject: Some(v.name.clone()),
                        fix: None,
                    });
                }
            }
            if scope == Scope::WinUser
                && let Some(sys) = state.system_value(&v.name)
                && !crate::winenv::is_concatenated(&v.name)
                && sys.value != v.value
            {
                out.push(Finding {
                    id: format!("win.var.override.{}", v.name.to_uppercase()),
                    severity: Severity::Info,
                    environment: format!("{env_name} — user and system variables"),
                    title: "User variable overrides a system variable".into(),
                    detail: format!("{} is defined for the system and for your user with different values.", v.name),
                    why: "Your user value wins for programs you start; other users get the system value. This is often intentional (e.g. TEMP) but can be surprising.".into(),
                    suggestion: "Keep it if intended; otherwise delete the user variable to use the system value.".into(),
                    impact: "Deleting the user variable makes your programs use the system value.".into(),
                    subject: Some(v.name.clone()),
                    fix: None,
                });
            }
            let expanded = if v.kind == RegKind::ExpandSz {
                crate::expand::expand_windows(&v.value, lookup).text
            } else {
                v.value.clone()
            };
            if looks_like_dir_var(&v.name)
                && !expanded.is_empty()
                && !expanded.contains(';')
                && (expanded.contains(":\\") || expanded.starts_with("\\\\"))
                && !dir_exists(&expanded)
            {
                out.push(Finding {
                    id: format!("win.var.obsolete.{scope_label}.{}", v.name.to_uppercase()),
                    severity: Severity::Warning,
                    environment: format!("{env_name} — {scope_label} variables"),
                    title: "Variable points to a missing directory".into(),
                    detail: format!("{} = '{}' does not exist.", v.name, expanded),
                    why: "This is often left over from an uninstalled tool; tools that read it will fail or fall back unexpectedly.".into(),
                    suggestion: "Point it to the current installation or delete it if the tool is gone.".into(),
                    impact: "Deleting it affects only tools that read this variable (they already cannot use it).".into(),
                    subject: Some(v.name.clone()),
                    fix: Some(Fix::Changes {
                        label: "Delete the variable".into(),
                        changes: vec![ProposedChange { env: EnvId::Windows, target: target.clone(), name: v.name.clone(), op: ChangeOp::Delete, original: Some(Original { value: v.value.clone(), reg_kind: Some(v.kind) }) }],
                    }),
                });
            }
        }
    }
    for cycle in find_cycles(&refs) {
        out.push(Finding {
            id: format!("win.var.cycle.{}", cycle.join(".")),
            severity: Severity::Error,
            environment: env_name.into(),
            title: "Circular variable references".into(),
            detail: format!("{} reference each other.", cycle.join(" → ")),
            why: "Windows cannot expand circular references; the values keep literal %NAME% text.".into(),
            suggestion: "Replace one of the references with a literal value.".into(),
            impact: "Programs will receive correct, fully expanded values.".into(),
            subject: cycle.first().cloned(),
            fix: None,
        });
    }

    // Executables: duplicates and runtime/home-variable conflicts.
    let entries = windows_path_entries(state, None, None);
    let pathext = pathext_list(state.fresh.get("PATHEXT"));
    for tool in DEV_TOOLS {
        let m = windows_lookup(tool, &entries, &pathext, fs);
        let dirs: Vec<String> = m
            .iter()
            .map(|x| {
                normalize_path(
                    Flavor::Windows,
                    x.path.rsplit_once('\\').map(|p| p.0).unwrap_or(""),
                )
            })
            .collect();
        let distinct = {
            let mut d = dirs.clone();
            d.dedup();
            d.len()
        };
        if distinct > 1 {
            let list: Vec<String> = m
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    format!(
                        "{}. {} ({:?} PATH #{})",
                        i + 1,
                        x.path,
                        x.entry.scope,
                        x.entry.scope_index + 1
                    )
                })
                .collect();
            out.push(Finding {
                id: format!("win.exe.dup.{tool}"),
                severity: Severity::Warning,
                environment: format!("{env_name} — PATH"),
                title: format!("Several '{tool}' executables on PATH"),
                detail: list.join("\n"),
                why: format!("Only the first one runs when you type '{tool}'; the others are shadowed, which is a common cause of 'wrong version' problems."),
                suggestion: "Check that the first match is the installation you want; reorder or remove PATH entries otherwise (use Executable lookup for details).".into(),
                impact: "Reordering PATH changes which version runs in new terminals.".into(),
                subject: Some((*tool).into()),
                fix: None,
            });
        }
        if let Some(first) = m.first()
            && first.kind == MatchKind::AppAlias
            && m.len() > 1
        {
            out.push(Finding {
                id: format!("win.exe.alias.{tool}"),
                severity: Severity::Warning,
                environment: format!("{env_name} — PATH"),
                title: format!("Store alias shadows the installed '{tool}'"),
                detail: format!("{} runs instead of {}.", first.path, m[1].path),
                why: "The Microsoft Store alias may open the Store instead of your installation.".into(),
                suggestion: "Turn the alias off in Settings → Apps → Advanced app settings → App execution aliases, or move your installation's PATH entry earlier.".into(),
                impact: "Your installed version will run.".into(),
                subject: Some((*tool).into()),
                fix: None,
            });
        }
    }
    for (var, exe) in HOME_VARS {
        let Some(home) = state.fresh.get(var) else {
            continue;
        };
        let m = windows_lookup(exe, &entries, &pathext, fs);
        let Some(first) = m.first() else { continue };
        let home_norm = normalize_path(Flavor::Windows, home);
        let first_norm = normalize_path(Flavor::Windows, &first.path);
        if !first_norm.starts_with(&format!("{home_norm}\\")) && first.kind != MatchKind::Shim {
            out.push(Finding {
                id: format!("win.runtime.mismatch.{var}"),
                severity: Severity::Warning,
                environment: format!("{env_name} — runtimes"),
                title: format!("{var} and '{exe}' on PATH disagree"),
                detail: format!("{var} = {home}, but '{exe}' runs {}.", first.path),
                why: "Build tools use the home variable while your terminal uses the PATH executable, so different versions are mixed.".into(),
                suggestion: format!("Put %{var}%\\bin before other entries in PATH (Runtimes page → Use this version does it for you)."),
                impact: format!("New terminals will run the {var} installation."),
                subject: Some((*var).into()),
                fix: None,
            });
        } else if first.kind == MatchKind::Shim && *exe == "java" {
            out.push(Finding {
                id: format!("win.runtime.shim.{var}"),
                severity: Severity::Info,
                environment: format!("{env_name} — runtimes"),
                title: "'java' runs through a launcher shim".into(),
                detail: format!("{} is found before {var}\\bin.", first.path),
                why: "Shims such as Oracle's javapath choose their own Java version and ignore JAVA_HOME.".into(),
                suggestion: "Move %JAVA_HOME%\\bin before the shim directory (system PATH, requires administrator) or remove the shim entry.".into(),
                impact: "'java' will follow JAVA_HOME.".into(),
                subject: Some((*var).into()),
                fix: None,
            });
        }
    }

    // Changes not in effect for already running programs.
    let mut stale = Vec::new();
    for v in state.user.iter().chain(state.system.iter()) {
        if let (Some(f), Some(p)) = (state.fresh.get(&v.name), state.process.get(&v.name))
            && f != p
            && !stale.contains(&v.name)
        {
            stale.push(v.name.clone());
        }
    }
    if !stale.is_empty() {
        out.push(Finding {
            id: "win.stale".into(),
            severity: Severity::Info,
            environment: env_name.into(),
            title: "Changes not yet in effect for running programs".into(),
            detail: format!("Changed since this application started: {}.", stale.join(", ")),
            why: "Programs receive their environment when they start; terminals and IDEs opened earlier still use the old values.".into(),
            suggestion: "Open a new terminal or restart the affected programs. If new programs still see old values, notify Windows of the change.".into(),
            impact: "Notifying Windows is harmless; running programs are not changed.".into(),
            subject: None,
            fix: Some(Fix::Broadcast),
        });
    }
    out.sort_by(|a, b| a.severity.cmp(&b.severity).then_with(|| a.title.cmp(&b.title)));
    out
}

/// WSL diagnostics for one distribution.
pub fn diagnose_wsl(state: &WslState) -> Vec<Finding> {
    let mut out = Vec::new();
    let env = EnvId::Wsl(state.distro.clone());
    let env_label = format!("WSL: {}", state.distro);
    let path = state.effective_env.get("PATH").unwrap_or("");
    let list = PathList::parse(path, Flavor::Posix);
    let analysis = analyze(
        &list,
        "PATH",
        |r| (r.to_string(), Vec::new()),
        |p| state.dir_exists.get(p).copied(),
    );
    for a in &analysis {
        if a.is_missing() && !a.raw.starts_with("/mnt/") {
            out.push(Finding {
                id: format!("wsl.{}.path.missing.{}", state.distro, a.normalized),
                severity: Severity::Warning,
                environment: env_label.clone(),
                title: "PATH entry points to a missing directory".into(),
                detail: format!("'{}' (PATH #{}) does not exist.", a.raw, a.index + 1),
                why: "Command lookups check it for nothing; it often remains after a tool was removed.".into(),
                suggestion: "Remove it from the start-up file that adds it (see the PATH page for its source).".into(),
                impact: "No effect on commands that work today.".into(),
                subject: Some("PATH".into()),
                fix: None,
            });
        }
        if let Some(first) = a.duplicate_of {
            out.push(Finding {
                id: format!("wsl.{}.path.dup.{}", state.distro, a.normalized),
                severity: Severity::Info,
                environment: env_label.clone(),
                title: "Duplicate PATH entry".into(),
                detail: format!("'{}' (PATH #{}) repeats #{}.", a.raw, a.index + 1, first + 1),
                why: "Usually caused by a start-up file that adds the same directory every time it runs (for example in both ~/.profile and ~/.bashrc).".into(),
                suggestion: "Guard the PATH addition or remove one of the definitions.".into(),
                impact: "No behaviour change.".into(),
                subject: Some("PATH".into()),
                fix: None,
            });
        }
    }
    // Windows directories shadowing Linux tools.
    if state.append_windows_path {
        let win_node = list.entries.iter().any(|e| {
            e.starts_with("/mnt/")
                && (e.to_lowercase().contains("/nodejs") || e.contains("/AppData/Roaming/npm"))
        });
        let linux_node = list
            .entries
            .iter()
            .any(|e| !e.starts_with("/mnt/") && (e.contains("/.nvm/") || e.contains("node")));
        if win_node && !linux_node {
            out.push(Finding {
                id: format!("wsl.{}.winnode", state.distro),
                severity: Severity::Warning,
                environment: env_label.clone(),
                title: "Windows Node.js is reachable from WSL".into(),
                detail: "The Windows Node.js directory is on the WSL PATH and no Linux Node.js was found.".into(),
                why: "Running 'npm' then executes the Windows npm script inside Linux, which fails or installs Windows binaries into Linux projects.".into(),
                suggestion: "Install Node.js inside the distribution (e.g. with nvm), or set [interop] appendWindowsPath=false in /etc/wsl.conf.".into(),
                impact: "Linux projects will use Linux Node.js.".into(),
                subject: Some("PATH".into()),
                fix: None,
            });
        }
    }
    // Definitions: unresolved references, empty values, JAVA_HOME without PATH entry.
    for f in state.files.iter().filter(|f| f.exists) {
        for d in f.parsed.env_defs(|n| state.effective_env.contains(n)) {
            let src = format!("{}:{}", state.display_path(&f.path), d.line);
            let (_, unresolved) = d.value.expand(|n| {
                state
                    .effective_env
                    .get(n)
                    .or_else(|| state.base_env.get(n))
                    .map(str::to_string)
            });
            let unresolved: Vec<String> = unresolved.into_iter().filter(|n| n != &d.name).collect();
            if !unresolved.is_empty() {
                out.push(Finding {
                    id: format!("wsl.{}.unresolved.{}.{}", state.distro, f.path, d.line),
                    severity: Severity::Warning,
                    environment: env_label.clone(),
                    title: "Unresolved variable reference".into(),
                    detail: format!("{} ({src}) uses ${} which is not set.", d.name, unresolved.join(", $")),
                    why: "The shell expands unknown variables to an empty string, so the value is probably incomplete.".into(),
                    suggestion: "Define the referenced variable earlier or correct the definition.".into(),
                    impact: "Fixing it changes the value of new shells.".into(),
                    subject: Some(d.name.clone()),
                    fix: None,
                });
            }
            if d.value.literal().is_some_and(|l| l.is_empty()) {
                let fix = d.editable().then(|| Fix::Changes {
                    label: "Delete the definition".into(),
                    changes: vec![ProposedChange {
                        env: env.clone(),
                        target: WriteTarget::WslFile {
                            path: f.path.clone(),
                            syntax: f.syntax,
                            system: f.system,
                            existing: Some(crate::changes::DefRef {
                                line: d.line,
                                stmt_start: d.stmt.start,
                                raw_value: d.raw_value.clone(),
                            }),
                            base_sha256: f.sha256.clone(),
                        },
                        name: d.name.clone(),
                        op: ChangeOp::Delete,
                        original: Some(Original {
                            value: d.value.to_editable(),
                            reg_kind: None,
                        }),
                    }],
                });
                out.push(Finding {
                    id: format!("wsl.{}.empty.{}.{}", state.distro, f.path, d.line),
                    severity: Severity::Info,
                    environment: env_label.clone(),
                    title: "Variable with an empty value".into(),
                    detail: format!("{} is exported empty at {src}.", d.name),
                    why: "An empty variable is different from an unset one; some tools treat it as a valid (empty) setting.".into(),
                    suggestion: "Remove the definition or give it a value.".into(),
                    impact: "Tools will see the variable as unset.".into(),
                    subject: Some(d.name.clone()),
                    fix,
                });
            }
        }
    }
    if let Some(jh) = state.effective_env.get("JAVA_HOME") {
        let bin = format!("{}/bin", jh.trim_end_matches('/'));
        let java_dirs: Vec<&String> = list
            .entries
            .iter()
            .filter(|e| {
                e.contains("jvm")
                    || e.contains("jdk")
                    || e.contains("java")
                    || e.contains(".sdkman/candidates/java")
            })
            .collect();
        if !list
            .entries
            .iter()
            .any(|e| normalize_path(Flavor::Posix, e) == normalize_path(Flavor::Posix, &bin))
            && !java_dirs.is_empty()
        {
            out.push(Finding {
                id: format!("wsl.{}.javahome", state.distro),
                severity: Severity::Warning,
                environment: env_label.clone(),
                title: "JAVA_HOME is not on PATH".into(),
                detail: format!("JAVA_HOME = {jh}, but PATH contains other Java directories ({}) and not {bin}.", java_dirs.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
                why: "Build tools use JAVA_HOME while 'java' in the terminal comes from PATH, so versions can differ.".into(),
                suggestion: "Add $JAVA_HOME/bin at the start of PATH (Runtimes page → Use this version).".into(),
                impact: "'java' will match JAVA_HOME in new shells.".into(),
                subject: Some("JAVA_HOME".into()),
                fix: None,
            });
        }
    }
    for w in &state.warnings {
        out.push(Finding {
            id: format!("wsl.{}.load.{}", state.distro, w.len()),
            severity: Severity::Info,
            environment: env_label.clone(),
            title: "Loading note".into(),
            detail: w.clone(),
            why: "The information shown for this distribution may be incomplete.".into(),
            suggestion: "Check your shell start-up files for commands that need a terminal or take long."
                .into(),
            impact: "None.".into(),
            subject: None,
            fix: None,
        });
    }
    let _ = unquote_entry;
    out.sort_by(|a, b| a.severity.cmp(&b.severity).then_with(|| a.title.cmp(&b.title)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envmap::EnvMap;
    use crate::winenv::RegValue;
    use std::collections::BTreeSet;

    struct Fs(BTreeMap<String, Vec<&'static str>>);

    impl DirLister for Fs {
        fn list(&self, dir: &str) -> Option<Vec<String>> {
            self.0.get(dir).map(|v| v.iter().map(|s| s.to_string()).collect())
        }
    }

    fn state() -> WindowsState {
        let mut s = WindowsState::empty();
        s.system = vec![RegValue::new(
            "Path",
            r"C:\WINDOWS;C:\jdk17\bin;C:\shared",
            RegKind::Sz,
        )];
        s.user = vec![
            RegValue::new(
                "Path",
                r"%JAVA_HOME%\bin;;C:\gone;C:\shared;C:\jdk21\bin\;%NOPE%\x",
                RegKind::ExpandSz,
            ),
            RegValue::new("JAVA_HOME", r"C:\jdk21", RegKind::Sz),
            RegValue::new("OLD_HOME", r"C:\removed", RegKind::Sz),
            RegValue::new("LITERAL", r"%JAVA_HOME%\lib", RegKind::Sz),
            RegValue::new("A", "%B%", RegKind::ExpandSz),
            RegValue::new("B", "%A%", RegKind::ExpandSz),
            RegValue::new("EMPTY", "", RegKind::Sz),
        ];
        s.fresh = EnvMap::from_pairs(
            Flavor::Windows,
            [("JAVA_HOME", r"C:\jdk21"), ("A", "%B%"), ("B", "%A%")],
        );
        s.process = s.fresh.clone();
        s.process.set("JAVA_HOME", r"C:\jdk11");
        s
    }

    #[test]
    fn windows_findings_cover_the_rules() {
        let mut m = BTreeMap::new();
        m.insert(r"C:\jdk17\bin".to_string(), vec!["java.exe"]);
        m.insert(r"C:\jdk21\bin".to_string(), vec!["java.exe"]);
        let existing: BTreeSet<&str> = [
            r"C:\WINDOWS",
            r"C:\jdk17\bin",
            r"C:\shared",
            r"C:\jdk21\bin",
            r"C:\jdk21\bin\",
            r"C:\jdk21",
        ]
        .into_iter()
        .collect();
        let f = diagnose_windows(&state(), &Fs(m), &|p| existing.contains(p));
        let titles: Vec<&str> = f.iter().map(|x| x.title.as_str()).collect();
        for t in [
            "PATH entry points to a missing directory",
            "Empty PATH entries",
            "Duplicate PATH entry",
            "Directory listed in both system and user PATH",
            "PATH entry uses an undefined variable",
            "Variable points to a missing directory",
            "Variable reference will not be expanded",
            "Circular variable references",
            "Variable with an empty value",
            "Several 'java' executables on PATH",
            "JAVA_HOME and 'java' on PATH disagree",
            "Changes not yet in effect for running programs",
        ] {
            assert!(titles.contains(&t), "missing finding: {t}\n{titles:#?}");
        }
        assert_eq!(f[0].severity, Severity::Error, "sorted by severity");
        // Fixes are proposals only.
        let missing = f
            .iter()
            .find(|x| x.title == "PATH entry points to a missing directory")
            .unwrap();
        let mut cs = ChangeSet::new();
        assert_eq!(missing.stage_fix(&mut cs), 1);
        let c = cs.iter().next().unwrap();
        assert_eq!(
            c.new_value(),
            Some(r"%JAVA_HOME%\bin;;C:\shared;C:\jdk21\bin\;%NOPE%\x")
        );
        assert!(c.origin.starts_with("Fix:"));
    }

    #[test]
    fn wsl_findings() {
        let mut dirs = BTreeMap::new();
        dirs.insert("/usr/bin".to_string(), true);
        dirs.insert("/opt/gone".to_string(), false);
        let s = WslState {
            distro: "U".into(),
            user: "u".into(),
            home: "/home/u".into(),
            shell: "/bin/bash".into(),
            files: vec![],
            base_env: EnvMap::new(Flavor::Posix),
            effective_env: EnvMap::from_pairs(
                Flavor::Posix,
                [
                    (
                        "PATH",
                        "/usr/bin:/opt/gone:/usr/bin:/usr/lib/jvm/java-17/bin:/mnt/c/Program Files/nodejs",
                    ),
                    ("JAVA_HOME", "/usr/lib/jvm/java-21"),
                ],
            ),
            managed_target: None,
            dir_exists: dirs,
            append_windows_path: true,
            warnings: vec![],
        };
        let f = diagnose_wsl(&s);
        let titles: Vec<&str> = f.iter().map(|x| x.title.as_str()).collect();
        assert!(titles.contains(&"PATH entry points to a missing directory"));
        assert!(titles.contains(&"Duplicate PATH entry"));
        assert!(titles.contains(&"Windows Node.js is reachable from WSL"));
        assert!(titles.contains(&"JAVA_HOME is not on PATH"));
    }
}
