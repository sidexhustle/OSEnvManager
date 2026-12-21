//! Builds the variable rows shown in the main list from a loaded state, pending changes and user preferences.

use crate::changes::{Action, Change, ChangeSet, DefRef, WriteTarget};
use crate::classify::{Categories, RowFacts, classify};
use crate::envmap::Flavor;
use crate::expand::expand_windows;
use crate::model::{EnvId, HKCU_ENV, HKCU_VOLATILE, HKLM_ENV, Scope, WindowsState, WslState};
use crate::sensitive;
use crate::shellcfg::{DefKind, FileSyntax};
use crate::winenv::{RegKind, is_concatenated};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Per-user display preferences for variables. Keys are `win:NAME` (upper-case) or `wsl:NAME`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VarPrefs {
    #[serde(default)]
    pub hidden: BTreeSet<String>,
    /// Automatically hidden variables the user chose to show.
    #[serde(default)]
    pub shown: BTreeSet<String>,
    /// Manual sensitivity overrides.
    #[serde(default)]
    pub sensitive: BTreeMap<String, bool>,
}

impl VarPrefs {
    pub fn key(flavor: Flavor, name: &str) -> String {
        match flavor {
            Flavor::Windows => format!("win:{}", name.to_uppercase()),
            Flavor::Posix => format!("wsl:{name}"),
        }
    }

    pub fn is_hidden(&self, flavor: Flavor, name: &str) -> bool {
        self.hidden.contains(&Self::key(flavor, name))
    }

    pub fn is_shown(&self, flavor: Flavor, name: &str) -> bool {
        self.shown.contains(&Self::key(flavor, name))
    }

    pub fn sensitive_override(&self, flavor: Flavor, name: &str) -> Option<bool> {
        self.sensitive.get(&Self::key(flavor, name)).copied()
    }

    /// Hides a variable (and forgets a previous "show").
    pub fn hide(&mut self, flavor: Flavor, name: &str) {
        let k = Self::key(flavor, name);
        self.shown.remove(&k);
        self.hidden.insert(k);
    }

    /// Unhides a variable; for automatically hidden variables this records an explicit "show".
    pub fn unhide(&mut self, flavor: Flavor, name: &str, auto_hidden: bool) {
        let k = Self::key(flavor, name);
        self.hidden.remove(&k);
        if auto_hidden {
            self.shown.insert(k);
        }
    }
}

/// Pending state of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub change_id: u64,
    pub action: Action,
    pub new_value: Option<String>,
    pub reg_kind: Option<RegKind>,
}

/// One row of the variable list (one definition, or one runtime-only value).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarRow {
    pub env: EnvId,
    pub name: String,
    pub scope: Scope,
    /// Where an edit of this row is written; `None` when the row is read-only.
    pub target: Option<WriteTarget>,
    pub source: String,
    /// Current persisted value in editable syntax (`None` for runtime-only rows and pending additions).
    pub raw: Option<String>,
    pub reg_kind: Option<RegKind>,
    pub value_type: String,
    pub expanded: Option<String>,
    pub unresolved: Vec<String>,
    /// Value a new process / new shell gets.
    pub effective: Option<String>,
    /// Value this application inherited (Windows) / provided by WSL before start-up files (WSL).
    pub inherited: Option<String>,
    pub pending: Option<Pending>,
    pub categories: Categories,
    pub hidden_reason: Option<String>,
    pub readonly_reason: Option<String>,
    pub notes: Vec<String>,
    pub line: Option<usize>,
}

impl VarRow {
    pub fn is_sensitive(&self) -> bool {
        self.categories.has(Categories::SENSITIVE)
    }

    /// Value to show in the list: the pending value when modified, otherwise the raw or effective value.
    pub fn display_value(&self) -> Option<&str> {
        if let Some(p) = &self.pending {
            return p.new_value.as_deref().or(self.raw.as_deref());
        }
        self.raw.as_deref().or(self.effective.as_deref())
    }

    pub fn is_editable(&self) -> bool {
        self.target.is_some() && self.readonly_reason.is_none()
    }

    /// Stable identity of a row for selection.
    pub fn identity(&self) -> String {
        format!(
            "{:?}|{}|{}|{}",
            self.scope,
            self.source,
            self.name,
            self.line.unwrap_or(0)
        )
    }
}

fn pending_for(changes: &ChangeSet, env: &EnvId, target: &WriteTarget, name: &str) -> Option<Pending> {
    changes.find(env, target, name).map(pending_of)
}

fn pending_of(c: &Change) -> Pending {
    Pending {
        change_id: c.id,
        action: c.action(),
        new_value: c.new_value().map(str::to_string),
        reg_kind: match &c.target {
            WriteTarget::WinUser | WriteTarget::WinSystem => Some(c.effective_reg_kind()),
            _ => None,
        },
    }
}

struct Finisher<'a> {
    flavor: Flavor,
    prefs: &'a VarPrefs,
}

impl Finisher<'_> {
    fn finish(&self, row: &mut VarRow, conflict: bool, overridden: bool, requires_elevation: bool) {
        let value_for_detection = row
            .pending
            .as_ref()
            .and_then(|p| p.new_value.clone())
            .or_else(|| row.raw.clone())
            .or_else(|| row.effective.clone())
            .unwrap_or_default();
        let sensitive = sensitive::detect(
            &row.name,
            &value_for_detection,
            self.prefs.sensitive_override(self.flavor, &row.name),
        )
        .is_some();
        let persistent = row.scope.is_persistent();
        let editable = row.target.is_some() && row.readonly_reason.is_none();
        let c = classify(
            self.flavor,
            &RowFacts {
                name: &row.name,
                user_defined: row.scope.is_user(),
                system_defined: row.scope.is_system(),
                persistent,
                editable,
                requires_elevation,
                conflict,
                overridden,
                sensitive,
                manually_hidden: self.prefs.is_hidden(self.flavor, &row.name),
                manually_shown: self.prefs.is_shown(self.flavor, &row.name),
            },
        );
        row.categories = c.categories;
        row.hidden_reason = c.hidden_reason;
    }
}

fn new_rows_for_additions(
    env: &EnvId,
    changes: &ChangeSet,
    existing: &[VarRow],
    home: Option<&str>,
    mut scope_of: impl FnMut(&WriteTarget) -> Scope,
) -> Vec<VarRow> {
    let flavor = env.flavor();
    let mut out = Vec::new();
    for c in changes.for_env(env) {
        if c.action() != Action::Add {
            continue;
        }
        let already = existing.iter().any(|r| {
            r.target.as_ref().is_some_and(|t| t.same_place(&c.target)) && flavor.names_equal(&r.name, &c.name)
        });
        if already {
            continue;
        }
        out.push(VarRow {
            env: env.clone(),
            name: c.name.clone(),
            scope: scope_of(&c.target),
            target: Some(c.target.clone()),
            source: c.target.label(home),
            raw: None,
            reg_kind: None,
            value_type: match &c.target {
                WriteTarget::WinUser | WriteTarget::WinSystem => c.effective_reg_kind().label().to_string(),
                WriteTarget::WslFile {
                    syntax: FileSyntax::PamEnvironment,
                    ..
                } => "/etc/environment".into(),
                _ => "export".into(),
            },
            expanded: None,
            unresolved: Vec::new(),
            effective: None,
            inherited: None,
            pending: Some(pending_of(c)),
            categories: Categories::default(),
            hidden_reason: None,
            readonly_reason: None,
            notes: vec!["New variable (not yet applied).".to_string()],
            line: None,
        });
    }
    out
}

/// Builds rows for the Windows environment.
pub fn windows_rows(state: &WindowsState, changes: &ChangeSet, prefs: &VarPrefs) -> Vec<VarRow> {
    let env = EnvId::Windows;
    let flavor = Flavor::Windows;
    let fin = Finisher { flavor, prefs };
    let lookup = |n: &str| state.fresh.get(n).map(str::to_string);
    let mut rows: Vec<VarRow> = Vec::new();
    let defined: BTreeSet<String> = state
        .user
        .iter()
        .chain(state.system.iter())
        .chain(state.volatile.iter())
        .map(|v| v.name.to_uppercase())
        .collect();

    let mut push_reg = |scope: Scope, v: &crate::winenv::RegValue| {
        let (target, source, readonly) = match scope {
            Scope::WinUser => (Some(WriteTarget::WinUser), HKCU_ENV, None),
            Scope::WinSystem => (Some(WriteTarget::WinSystem), HKLM_ENV, None),
            _ => (
                None,
                HKCU_VOLATILE,
                Some(
                    "Generated by Windows at sign-in for this session; it cannot be changed persistently."
                        .to_string(),
                ),
            ),
        };
        let readonly = match (readonly, v.kind) {
            (None, RegKind::Other(t)) => Some(format!(
                "Stored with an unsupported registry type ({t}); edit it with Registry Editor."
            )),
            (r, _) => r,
        };
        let (expanded, unresolved) = if v.kind == RegKind::ExpandSz {
            let e = expand_windows(&v.value, lookup);
            (Some(e.text), e.unresolved)
        } else {
            (Some(v.value.clone()), Vec::new())
        };
        let pending = target
            .as_ref()
            .and_then(|t| pending_for(changes, &env, t, &v.name));
        rows.push(VarRow {
            env: env.clone(),
            name: v.name.clone(),
            scope,
            target,
            source: source.to_string(),
            raw: Some(v.value.clone()),
            reg_kind: Some(v.kind),
            value_type: v.kind.label().to_string(),
            expanded,
            unresolved,
            effective: state.fresh.get(&v.name).map(str::to_string),
            inherited: state.process.get(&v.name).map(str::to_string),
            pending,
            categories: Categories::default(),
            hidden_reason: None,
            readonly_reason: readonly,
            notes: Vec::new(),
            line: None,
        });
    };
    for v in &state.user {
        push_reg(Scope::WinUser, v);
    }
    for v in &state.system {
        push_reg(Scope::WinSystem, v);
    }
    for v in &state.volatile {
        push_reg(Scope::WinVolatile, v);
    }

    // Values present without registry definitions.
    for (name, value) in state.fresh.iter() {
        if defined.contains(&name.to_uppercase()) {
            continue;
        }
        rows.push(VarRow {
            env: env.clone(),
            name: name.to_string(),
            scope: Scope::WinDefault,
            target: None,
            source: "Provided by Windows".into(),
            raw: None,
            reg_kind: None,
            value_type: "runtime".into(),
            expanded: Some(value.to_string()),
            unresolved: Vec::new(),
            effective: Some(value.to_string()),
            inherited: state.process.get(name).map(str::to_string),
            pending: None,
            categories: Categories::default(),
            hidden_reason: None,
            readonly_reason: Some(
                "Provided by Windows for every process; it has no registry definition that could be edited."
                    .into(),
            ),
            notes: Vec::new(),
            line: None,
        });
    }
    for (name, value) in state.process.iter() {
        if defined.contains(&name.to_uppercase()) || state.fresh.contains(name) {
            continue;
        }
        rows.push(VarRow {
            env: env.clone(),
            name: name.to_string(),
            scope: Scope::WinProcess,
            target: None,
            source: "Inherited by this application only".into(),
            raw: None,
            reg_kind: None,
            value_type: "runtime".into(),
            expanded: Some(value.to_string()),
            unresolved: Vec::new(),
            effective: None,
            inherited: Some(value.to_string()),
            pending: None,
            categories: Categories::default(),
            hidden_reason: None,
            readonly_reason: Some(
                "Temporary value set by the program that started this application; new processes do not get it.".into(),
            ),
            notes: Vec::new(),
            line: None,
        });
    }

    let additions = new_rows_for_additions(&env, changes, &rows, None, |t| match t {
        WriteTarget::WinSystem => Scope::WinSystem,
        _ => Scope::WinUser,
    });
    rows.extend(additions);

    // Conflicts and notes.
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        by_name.entry(r.name.to_uppercase()).or_default().push(i);
    }
    let mut flags = vec![(false, false); rows.len()];
    for idxs in by_name.values() {
        let user = idxs.iter().copied().find(|&i| rows[i].scope == Scope::WinUser);
        let system = idxs.iter().copied().find(|&i| rows[i].scope == Scope::WinSystem);
        let volatile = idxs
            .iter()
            .copied()
            .find(|&i| rows[i].scope == Scope::WinVolatile);
        if let (Some(u), Some(s)) = (user, system) {
            if is_concatenated(&rows[u].name) {
                rows[u].notes.push(
                    "New processes get the system entries first, followed by these user entries.".into(),
                );
                rows[s]
                    .notes
                    .push("User entries are appended after these for new processes.".into());
            } else {
                let differ = rows[u].raw != rows[s].raw;
                rows[u]
                    .notes
                    .push("Overrides the system variable with the same name.".into());
                rows[s]
                    .notes
                    .push("Overridden by the user variable with the same name.".into());
                flags[u].0 = differ;
                flags[s].0 = differ;
                flags[s].1 = true;
            }
        }
        if let Some(v) = volatile {
            for &i in idxs {
                if i != v && rows[i].scope.is_persistent() {
                    rows[i]
                        .notes
                        .push("Also set by Windows at sign-in (session value).".into());
                    flags[i].0 = true;
                }
            }
        }
    }
    for (i, r) in rows.iter_mut().enumerate() {
        if r.scope.is_persistent()
            && r.raw.is_some()
            && r.effective.is_some()
            && r.inherited.is_some()
            && r.effective != r.inherited
        {
            r.notes.push(
                "Changed after this application started; programs started earlier still use the old value."
                    .into(),
            );
        }
        if !r.unresolved.is_empty() {
            r.notes
                .push(format!("Unresolved reference(s): {}", r.unresolved.join(", ")));
        }
        let requires_elevation = r.scope == Scope::WinSystem && !state.elevated;
        fin.finish(r, flags[i].0, flags[i].1, requires_elevation);
    }
    rows
}

/// Builds rows for a WSL distribution.
pub fn wsl_rows(state: &WslState, changes: &ChangeSet, prefs: &VarPrefs) -> Vec<VarRow> {
    let env = EnvId::Wsl(state.distro.clone());
    let flavor = Flavor::Posix;
    let fin = Finisher { flavor, prefs };
    let lookup = |n: &str| state.effective_env.get(n).map(str::to_string);
    let mut rows: Vec<VarRow> = Vec::new();
    let mut defined: BTreeSet<String> = BTreeSet::new();

    for file in &state.files {
        if !file.exists {
            continue;
        }
        let shown_path = state.display_path(&file.path);
        for d in file
            .parsed
            .env_defs(|n| state.effective_env.contains(n) || state.base_env.contains(n))
        {
            defined.insert(d.name.clone());
            let editable_text = match d.kind {
                DefKind::PamEnv | DefKind::FishSet => {
                    d.value.literal().unwrap_or_else(|| d.raw_value.clone())
                }
                _ => d.value.to_editable(),
            };
            let target = d.readonly_reason.is_none().then(|| WriteTarget::WslFile {
                path: file.path.clone(),
                syntax: file.syntax,
                system: file.system,
                existing: Some(DefRef {
                    line: d.line,
                    stmt_start: d.stmt.start,
                    raw_value: d.raw_value.clone(),
                }),
                base_sha256: file.sha256.clone(),
            });
            let (expanded, unresolved) = match d.kind {
                DefKind::PamEnv | DefKind::FishSet => (editable_text.clone(), Vec::new()),
                _ => d.value.expand(lookup),
            };
            let pending = target
                .as_ref()
                .and_then(|t| pending_for(changes, &env, t, &d.name));
            let mut notes = Vec::new();
            if d.in_managed_block {
                notes.push("Managed by OS Environment Manager.".into());
            }
            rows.push(VarRow {
                env: env.clone(),
                name: d.name.clone(),
                scope: if file.system {
                    Scope::WslSystem
                } else {
                    Scope::WslUser
                },
                target,
                source: format!("{shown_path}:{}", d.line),
                raw: Some(editable_text),
                reg_kind: None,
                value_type: match d.kind {
                    DefKind::Export => "export",
                    DefKind::Assign => "assignment",
                    DefKind::Declare => "declare -x",
                    DefKind::PamEnv => "/etc/environment",
                    DefKind::FishSet => "fish set -x",
                }
                .to_string(),
                expanded: Some(expanded),
                unresolved,
                effective: state.effective_env.get(&d.name).map(str::to_string),
                inherited: state.base_env.get(&d.name).map(str::to_string),
                pending,
                categories: Categories::default(),
                hidden_reason: None,
                readonly_reason: d.readonly_reason.clone(),
                notes,
                line: Some(d.line),
            });
        }
    }

    for (name, value) in state.effective_env.iter() {
        if defined.contains(name) {
            continue;
        }
        let base = state.base_env.get(name);
        let (source, reason) = match base {
            Some(b) if b == value => (
                "Provided by WSL",
                "Provided by WSL or the login process; it is not defined in a start-up file.",
            ),
            _ => (
                "Shell start-up (no recognised definition)",
                "Set while the shell starts (for example by a sourced script such as nvm or SDKMAN!); edit that script or define the variable here to override it.",
            ),
        };
        rows.push(VarRow {
            env: env.clone(),
            name: name.to_string(),
            scope: Scope::WslRuntime,
            target: None,
            source: source.into(),
            raw: None,
            reg_kind: None,
            value_type: "runtime".into(),
            expanded: Some(value.to_string()),
            unresolved: Vec::new(),
            effective: Some(value.to_string()),
            inherited: base.map(str::to_string),
            pending: None,
            categories: Categories::default(),
            hidden_reason: None,
            readonly_reason: Some(reason.into()),
            notes: Vec::new(),
            line: None,
        });
    }

    let additions = new_rows_for_additions(&env, changes, &rows, Some(&state.home), |t| {
        if t.is_system() {
            Scope::WslSystem
        } else {
            Scope::WslUser
        }
    });
    rows.extend(additions);

    // Multiple definitions: find the active one (value matches the effective value).
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        if r.scope.is_persistent() && r.raw.is_some() {
            by_name.entry(r.name.clone()).or_default().push(i);
        }
    }
    let mut flags = vec![(false, false); rows.len()];
    for idxs in by_name.values() {
        if idxs.len() < 2 {
            continue;
        }
        let self_refs: Vec<bool> = idxs
            .iter()
            .map(|&i| {
                let r = &rows[i];
                r.raw.as_deref().is_some_and(|raw| {
                    raw.contains(&format!("${}", r.name)) || raw.contains(&format!("${{{}}}", r.name))
                })
            })
            .collect();
        let replacing: Vec<usize> = idxs
            .iter()
            .zip(&self_refs)
            .filter(|(_, s)| !**s)
            .map(|(&i, _)| i)
            .collect();
        for (&i, &is_self) in idxs.iter().zip(&self_refs) {
            if is_self {
                let note = format!("Adds entries to the existing {} value.", rows[i].name);
                rows[i].notes.push(note);
            }
        }
        if replacing.len() < 2 {
            continue;
        }
        let active = replacing
            .iter()
            .rev()
            .copied()
            .find(|&i| rows[i].expanded.is_some() && rows[i].expanded == rows[i].effective)
            .unwrap_or(*replacing.last().unwrap());
        let active_src = rows[active].source.clone();
        for &i in &replacing {
            flags[i].0 = true;
            if i != active {
                flags[i].1 = true;
                rows[i].notes.push(format!("Overridden by {active_src}."));
            } else {
                let others: Vec<String> = replacing
                    .iter()
                    .filter(|&&j| j != i)
                    .map(|&j| rows[j].source.clone())
                    .collect();
                rows[i].notes.push(format!(
                    "Active definition; also defined in {}.",
                    others.join(", ")
                ));
            }
        }
    }
    for (i, r) in rows.iter_mut().enumerate() {
        if !r.unresolved.is_empty() {
            r.notes
                .push(format!("Unresolved reference(s): {}", r.unresolved.join(", ")));
        }
        let requires_elevation = r.scope == Scope::WslSystem;
        fin.finish(r, flags[i].0, flags[i].1, requires_elevation);
    }
    rows
}

/// Sort keys for the variable list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    #[default]
    Name,
    Value,
    Scope,
    Source,
    Status,
}

fn status_rank(r: &VarRow) -> u8 {
    match r.pending.as_ref().map(|p| p.action) {
        Some(Action::Add) => 0,
        Some(Action::Modify) => 1,
        Some(Action::Delete) => 2,
        None if r.categories.has(Categories::CONFLICT) => 3,
        None => 4,
    }
}

/// Filters rows by preset and search text (name or value), then sorts them. Values of sensitive rows are not
/// searched unless `search_sensitive_values` is true.
pub fn filter_and_sort(
    rows: &[VarRow],
    preset: crate::classify::FilterPreset,
    search: &str,
    search_sensitive_values: bool,
    sort: SortKey,
    descending: bool,
) -> Vec<usize> {
    let needle = search.trim().to_lowercase();
    let mut idx: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            // Pending changes are always visible so the user can see what will be written.
            let preset_ok = preset.matches(r.categories)
                || (r.pending.is_some() && preset != crate::classify::FilterPreset::Hidden);
            if !preset_ok {
                return false;
            }
            if needle.is_empty() {
                return true;
            }
            if r.name.to_lowercase().contains(&needle) {
                return true;
            }
            if r.is_sensitive() && !search_sensitive_values {
                return false;
            }
            [r.display_value(), r.expanded.as_deref(), r.effective.as_deref()]
                .into_iter()
                .flatten()
                .any(|v| v.to_lowercase().contains(&needle))
        })
        .map(|(i, _)| i)
        .collect();
    idx.sort_by(|&a, &b| {
        let (ra, rb) = (&rows[a], &rows[b]);
        let ord = match sort {
            SortKey::Name => ra.name.to_lowercase().cmp(&rb.name.to_lowercase()),
            SortKey::Value => {
                let va = if ra.is_sensitive() {
                    ""
                } else {
                    ra.display_value().unwrap_or("")
                };
                let vb = if rb.is_sensitive() {
                    ""
                } else {
                    rb.display_value().unwrap_or("")
                };
                va.to_lowercase().cmp(&vb.to_lowercase())
            }
            SortKey::Scope => ra.scope.cmp(&rb.scope),
            SortKey::Source => ra.source.cmp(&rb.source),
            SortKey::Status => status_rank(ra).cmp(&status_rank(rb)),
        }
        .then_with(|| ra.name.to_lowercase().cmp(&rb.name.to_lowercase()))
        .then_with(|| ra.scope.cmp(&rb.scope));
        if descending { ord.reverse() } else { ord }
    });
    idx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{ChangeOp, Original};
    use crate::classify::FilterPreset;
    use crate::envmap::EnvMap;
    use crate::model::WslFile;
    use crate::shellcfg::{ValueMode, parse};
    use crate::winenv::RegValue;

    fn win_state() -> WindowsState {
        let mut s = WindowsState::empty();
        s.user = vec![
            RegValue::new("JAVA_HOME", r"C:\jdk17", RegKind::Sz),
            RegValue::new("Path", r"%JAVA_HOME%\bin", RegKind::ExpandSz),
            RegValue::new("TEMP", r"C:\Users\me\Temp", RegKind::Sz),
            RegValue::new("API_TOKEN", "abc", RegKind::Sz),
        ];
        s.system = vec![
            RegValue::new("Path", r"C:\WINDOWS", RegKind::ExpandSz),
            RegValue::new("TEMP", r"C:\WINDOWS\TEMP", RegKind::Sz),
            RegValue::new("NUMBER_OF_PROCESSORS", "8", RegKind::Sz),
        ];
        s.volatile = vec![RegValue::new("SESSIONNAME", "Console", RegKind::Sz)];
        s.fresh = EnvMap::from_pairs(
            Flavor::Windows,
            [
                ("JAVA_HOME", r"C:\jdk17"),
                ("Path", r"C:\WINDOWS;C:\jdk17\bin"),
                ("TEMP", r"C:\Users\me\Temp"),
                ("API_TOKEN", "abc"),
                ("NUMBER_OF_PROCESSORS", "8"),
                ("SESSIONNAME", "Console"),
                ("SystemRoot", r"C:\WINDOWS"),
            ],
        );
        s.process = s.fresh.clone();
        s.process.set("JAVA_HOME", r"C:\jdk11");
        s.process.set("WT_SESSION", "x");
        s
    }

    #[test]
    fn windows_rows_classification() {
        let rows = windows_rows(&win_state(), &ChangeSet::new(), &VarPrefs::default());
        let find = |n: &str, s: Scope| rows.iter().find(|r| r.name == n && r.scope == s).unwrap();
        let path_user = find("Path", Scope::WinUser);
        assert_eq!(path_user.expanded.as_deref(), Some(r"C:\jdk17\bin"));
        assert!(
            !path_user.categories.has(Categories::CONFLICT),
            "Path is concatenated, not a conflict"
        );
        let temp_user = find("TEMP", Scope::WinUser);
        assert!(temp_user.categories.has(Categories::CONFLICT));
        assert!(
            find("TEMP", Scope::WinSystem)
                .categories
                .has(Categories::OVERRIDDEN)
        );
        assert!(find("API_TOKEN", Scope::WinUser).is_sensitive());
        let nproc = find("NUMBER_OF_PROCESSORS", Scope::WinSystem);
        assert!(nproc.categories.has(Categories::HIDDEN));
        assert!(nproc.categories.has(Categories::REQUIRES_ELEVATION));
        let session = find("SESSIONNAME", Scope::WinVolatile);
        assert!(!session.is_editable());
        assert!(
            find("SystemRoot", Scope::WinDefault)
                .categories
                .has(Categories::RUNTIME_ONLY)
        );
        assert!(find("WT_SESSION", Scope::WinProcess).readonly_reason.is_some());
        assert!(
            find("JAVA_HOME", Scope::WinUser)
                .notes
                .iter()
                .any(|n| n.contains("Changed after"))
        );

        let visible = filter_and_sort(&rows, FilterPreset::Configurable, "", false, SortKey::Name, false);
        let names: Vec<&str> = visible.iter().map(|&i| rows[i].name.as_str()).collect();
        assert_eq!(
            names,
            vec!["API_TOKEN", "JAVA_HOME", "Path", "Path", "TEMP", "TEMP"]
        );
        let search = filter_and_sort(&rows, FilterPreset::All, "abc", false, SortKey::Name, false);
        assert!(search.is_empty(), "sensitive values are not searched");
        let search = filter_and_sort(&rows, FilterPreset::All, "jdk17", false, SortKey::Name, false);
        assert!(!search.is_empty());
    }

    #[test]
    fn pending_rows() {
        let mut cs = ChangeSet::new();
        cs.upsert(
            EnvId::Windows,
            WriteTarget::WinUser,
            "JAVA_HOME",
            ChangeOp::Set {
                value: r"C:\jdk21".into(),
                reg_kind: None,
                mode: ValueMode::Expand,
            },
            Some(Original {
                value: r"C:\jdk17".into(),
                reg_kind: Some(RegKind::Sz),
            }),
            "Edited",
        );
        cs.upsert(
            EnvId::Windows,
            WriteTarget::WinSystem,
            "NEW_ONE",
            ChangeOp::Set {
                value: "1".into(),
                reg_kind: None,
                mode: ValueMode::Expand,
            },
            None,
            "Edited",
        );
        let rows = windows_rows(&win_state(), &cs, &VarPrefs::default());
        let java = rows
            .iter()
            .find(|r| r.name == "JAVA_HOME" && r.scope == Scope::WinUser)
            .unwrap();
        assert_eq!(java.pending.as_ref().unwrap().action, Action::Modify);
        assert_eq!(java.display_value(), Some(r"C:\jdk21"));
        let new = rows.iter().find(|r| r.name == "NEW_ONE").unwrap();
        assert_eq!(new.scope, Scope::WinSystem);
        assert_eq!(new.pending.as_ref().unwrap().action, Action::Add);
        let visible = filter_and_sort(
            &rows,
            FilterPreset::Configurable,
            "",
            false,
            SortKey::Status,
            false,
        );
        assert_eq!(rows[visible[0]].name, "NEW_ONE");
    }

    #[test]
    fn manual_hide_and_sensitive_override() {
        let mut prefs = VarPrefs::default();
        prefs.hide(Flavor::Windows, "java_home");
        prefs
            .sensitive
            .insert(VarPrefs::key(Flavor::Windows, "API_TOKEN"), false);
        let rows = windows_rows(&win_state(), &ChangeSet::new(), &prefs);
        let java = rows
            .iter()
            .find(|r| r.name == "JAVA_HOME" && r.scope == Scope::WinUser)
            .unwrap();
        assert!(FilterPreset::Hidden.matches(java.categories));
        assert!(
            !rows
                .iter()
                .find(|r| r.name == "API_TOKEN")
                .unwrap()
                .is_sensitive()
        );
    }

    fn wsl_state() -> WslState {
        let profile = "export JAVA_HOME=/opt/jdk17\nexport PATH=\"$JAVA_HOME/bin:$PATH\"\n";
        let bashrc = "export JAVA_HOME=/opt/jdk21\nexport EDITOR=vim\nHISTSIZE=100\n";
        let mk = |path: &str, content: &str, system: bool| {
            let mut f = WslFile {
                path: path.into(),
                syntax: FileSyntax::Shell,
                system,
                exists: true,
                readable: true,
                content: content.into(),
                sha256: "h".into(),
                parsed: Default::default(),
            };
            f.parsed = parse(f.syntax, &f.content);
            f
        };
        WslState {
            distro: "Ubuntu".into(),
            user: "u".into(),
            home: "/home/u".into(),
            shell: "/bin/bash".into(),
            files: vec![
                mk("/home/u/.profile", profile, false),
                mk("/home/u/.bashrc", bashrc, false),
            ],
            base_env: EnvMap::from_pairs(
                Flavor::Posix,
                [("PATH", "/usr/bin"), ("WSL_DISTRO_NAME", "Ubuntu")],
            ),
            effective_env: EnvMap::from_pairs(
                Flavor::Posix,
                [
                    ("PATH", "/opt/jdk21/bin:/usr/bin"),
                    ("JAVA_HOME", "/opt/jdk21"),
                    ("EDITOR", "vim"),
                    ("WSL_DISTRO_NAME", "Ubuntu"),
                    ("NVM_BIN", "/x"),
                ],
            ),
            managed_target: Some("/home/u/.profile".into()),
            dir_exists: BTreeMap::new(),
            append_windows_path: true,
            warnings: vec![],
        }
    }

    #[test]
    fn wsl_rows_conflicts_and_runtime() {
        let rows = wsl_rows(&wsl_state(), &ChangeSet::new(), &VarPrefs::default());
        let java: Vec<&VarRow> = rows.iter().filter(|r| r.name == "JAVA_HOME").collect();
        assert_eq!(java.len(), 2);
        let active = java.iter().find(|r| r.source.starts_with("~/.bashrc")).unwrap();
        assert!(
            active.categories.has(Categories::CONFLICT) && !active.categories.has(Categories::OVERRIDDEN)
        );
        let over = java.iter().find(|r| r.source.starts_with("~/.profile")).unwrap();
        assert!(over.categories.has(Categories::OVERRIDDEN));
        assert!(
            rows.iter().all(|r| r.name != "HISTSIZE"),
            "unexported shell variable is not listed"
        );
        let nvm = rows.iter().find(|r| r.name == "NVM_BIN").unwrap();
        assert_eq!(nvm.scope, Scope::WslRuntime);
        assert!(nvm.source.contains("start-up"));
        let distro = rows.iter().find(|r| r.name == "WSL_DISTRO_NAME").unwrap();
        assert!(distro.categories.has(Categories::HIDDEN));
        let path = rows.iter().find(|r| r.name == "PATH").unwrap();
        assert!(path.is_editable());
        assert_eq!(path.raw.as_deref(), Some("$JAVA_HOME/bin:$PATH"));
        match &path.target {
            Some(WriteTarget::WslFile {
                existing: Some(d), ..
            }) => assert_eq!(d.line, 2),
            other => panic!("unexpected target {other:?}"),
        }
    }
}
