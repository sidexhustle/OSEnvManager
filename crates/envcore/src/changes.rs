//! Pending changes: a reviewable set of operations that is only written when the user applies it.

use crate::envmap::Flavor;
use crate::model::EnvId;
use crate::pathlist::PathList;
use crate::shellcfg::{FileSyntax, ValueMode};
use crate::winenv::RegKind;
use serde::{Deserialize, Serialize};

/// Reference to an existing definition inside a WSL file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DefRef {
    pub line: usize,
    pub stmt_start: usize,
    pub raw_value: String,
}

/// Where a change is written.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteTarget {
    WinUser,
    WinSystem,
    WslFile {
        path: String,
        syntax: FileSyntax,
        system: bool,
        /// Existing definition to edit in place; `None` appends a new definition (managed block or
        /// `/etc/environment` line).
        existing: Option<DefRef>,
        /// SHA-256 of the file content this change was computed against (empty for a missing file).
        base_sha256: String,
    },
}

impl WriteTarget {
    /// Identity used to merge repeated edits of the same definition.
    fn identity(&self) -> (u8, &str, Option<usize>) {
        match self {
            WriteTarget::WinUser => (0, "", None),
            WriteTarget::WinSystem => (1, "", None),
            WriteTarget::WslFile { path, existing, .. } => {
                (2, path.as_str(), existing.as_ref().map(|d| d.stmt_start))
            }
        }
    }

    pub fn same_place(&self, other: &WriteTarget) -> bool {
        self.identity() == other.identity()
    }

    pub fn is_system(&self) -> bool {
        match self {
            WriteTarget::WinSystem => true,
            WriteTarget::WslFile { system, .. } => *system,
            WriteTarget::WinUser => false,
        }
    }

    pub fn label(&self, home: Option<&str>) -> String {
        match self {
            WriteTarget::WinUser => "User variables (HKCU)".to_string(),
            WriteTarget::WinSystem => "System variables (HKLM)".to_string(),
            WriteTarget::WslFile { path, existing, .. } => {
                let shown = match home.and_then(|h| path.strip_prefix(h).map(|r| (h, r))) {
                    Some((h, rest)) if !h.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
                        format!("~{rest}")
                    }
                    _ => path.clone(),
                };
                match existing {
                    Some(d) => format!("{shown}:{}", d.line),
                    None => format!("{shown} (new)"),
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "op")]
pub enum ChangeOp {
    Set {
        value: String,
        /// Windows value type to write (`None` keeps the existing type or picks the default).
        reg_kind: Option<RegKind>,
        /// WSL rendering mode.
        mode: ValueMode,
    },
    Delete,
    /// Replace a whole WSL file (used when restoring a backup). `name` holds the file path.
    ReplaceFile {
        content: String,
    },
}

/// The value a change replaces, captured when the edit started (used for conflict detection and rollback).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    pub value: String,
    pub reg_kind: Option<RegKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: u64,
    pub env: EnvId,
    pub target: WriteTarget,
    pub name: String,
    pub op: ChangeOp,
    /// `None` when the variable does not exist yet.
    pub original: Option<Original>,
    /// Human-readable origin ("Edited", "Profile 'Java 17'", "Restore from backup …").
    pub origin: String,
}

impl Change {
    pub fn action(&self) -> Action {
        match (&self.op, &self.original) {
            (ChangeOp::Delete, _) => Action::Delete,
            (ChangeOp::Set { .. } | ChangeOp::ReplaceFile { .. }, None) => Action::Add,
            (ChangeOp::Set { .. } | ChangeOp::ReplaceFile { .. }, Some(_)) => Action::Modify,
        }
    }

    pub fn new_value(&self) -> Option<&str> {
        match &self.op {
            ChangeOp::Set { value, .. } => Some(value),
            ChangeOp::ReplaceFile { content } => Some(content),
            ChangeOp::Delete => None,
        }
    }

    pub fn is_file_replacement(&self) -> bool {
        matches!(self.op, ChangeOp::ReplaceFile { .. })
    }

    /// The Windows value type that will be written.
    pub fn effective_reg_kind(&self) -> RegKind {
        match &self.op {
            ChangeOp::Set {
                reg_kind: Some(k), ..
            } => *k,
            ChangeOp::Set {
                value,
                reg_kind: None,
                ..
            } => match &self.original {
                Some(Original {
                    reg_kind: Some(k), ..
                }) if !matches!(k, RegKind::Other(_)) => *k,
                _ => RegKind::default_for(value),
            },
            ChangeOp::Delete | ChangeOp::ReplaceFile { .. } => RegKind::Sz,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Add,
    Modify,
    Delete,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Add => "Add",
            Action::Modify => "Modify",
            Action::Delete => "Delete",
        }
    }
}

/// Ordered set of pending changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeSet {
    next_id: u64,
    changes: Vec<Change>,
}

impl ChangeSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.changes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Change> {
        self.changes.iter()
    }

    pub fn for_env<'a>(&'a self, env: &'a EnvId) -> impl Iterator<Item = &'a Change> + 'a {
        self.changes.iter().filter(move |c| &c.env == env)
    }

    pub fn get(&self, id: u64) -> Option<&Change> {
        self.changes.iter().find(|c| c.id == id)
    }

    pub fn find(&self, env: &EnvId, target: &WriteTarget, name: &str) -> Option<&Change> {
        let flavor = env.flavor();
        self.changes
            .iter()
            .find(|c| &c.env == env && c.target.same_place(target) && flavor.names_equal(&c.name, name))
    }

    /// Records an edit. Repeated edits of the same variable/target are merged and keep the first original
    /// value. Returns the change id, or `None` when the edit restores the original state (the pending change
    /// is dropped).
    pub fn upsert(
        &mut self,
        env: EnvId,
        target: WriteTarget,
        name: &str,
        op: ChangeOp,
        original: Option<Original>,
        origin: &str,
    ) -> Option<u64> {
        let flavor = env.flavor();
        let pos = self
            .changes
            .iter()
            .position(|c| c.env == env && c.target.same_place(&target) && flavor.names_equal(&c.name, name));
        let original = match pos {
            Some(p) => self.changes[p].original.clone(),
            None => original,
        };
        let is_noop = match (&op, &original) {
            (ChangeOp::Delete, None) => true,
            (ChangeOp::Set { value, reg_kind, .. }, Some(o)) => {
                value == &o.value && (reg_kind.is_none() || *reg_kind == o.reg_kind)
            }
            (ChangeOp::ReplaceFile { content }, Some(o)) => content == &o.value,
            _ => false,
        };
        if is_noop {
            if let Some(p) = pos {
                self.changes.remove(p);
            }
            return None;
        }
        match pos {
            Some(p) => {
                let c = &mut self.changes[p];
                c.op = op;
                c.target = target;
                if !origin.is_empty() {
                    c.origin = origin.to_string();
                }
                Some(c.id)
            }
            None => {
                self.next_id += 1;
                let id = self.next_id;
                self.changes.push(Change {
                    id,
                    env,
                    target,
                    name: name.to_string(),
                    op,
                    original,
                    origin: origin.to_string(),
                });
                Some(id)
            }
        }
    }

    pub fn remove(&mut self, id: u64) -> Option<Change> {
        let p = self.changes.iter().position(|c| c.id == id)?;
        Some(self.changes.remove(p))
    }

    pub fn retain(&mut self, f: impl FnMut(&Change) -> bool) {
        self.changes.retain(f);
    }

    pub fn clear(&mut self) {
        self.changes.clear();
    }

    pub fn clear_env(&mut self, env: &EnvId) {
        self.changes.retain(|c| &c.env != env);
    }

    pub fn needs_elevation(&self, windows_elevated: bool) -> bool {
        self.changes.iter().any(|c| match &c.target {
            WriteTarget::WinSystem => !windows_elevated,
            WriteTarget::WslFile { system, .. } => *system,
            WriteTarget::WinUser => false,
        })
    }
}

/// Entry-level difference between two PATH-like values.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// Entries kept but in a different relative order.
    pub reordered: bool,
}

impl ListDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && !self.reordered
    }
}

/// Is this a list-valued variable whose changes should be shown entry by entry?
pub fn is_list_variable(flavor: Flavor, name: &str) -> bool {
    const LISTS: &[&str] = &[
        "PATH",
        "PATHEXT",
        "PSMODULEPATH",
        "PYTHONPATH",
        "CLASSPATH",
        "LD_LIBRARY_PATH",
        "MANPATH",
        "INFOPATH",
        "NODE_PATH",
        "GOPATH",
        "XDG_DATA_DIRS",
        "XDG_CONFIG_DIRS",
        "WSLENV",
        "LIBPATH",
        "INCLUDE",
        "LIB",
        "CDPATH",
        "FPATH",
    ];
    let upper = name.to_uppercase();
    match flavor {
        Flavor::Windows => LISTS.contains(&upper.as_str()),
        Flavor::Posix => LISTS.contains(&name),
    }
}

pub fn list_diff(flavor: Flavor, before: &str, after: &str) -> ListDiff {
    let b = PathList::parse(before, flavor).entries;
    let a = PathList::parse(after, flavor).entries;
    let eq = |x: &String, y: &String| match flavor {
        Flavor::Windows => x.eq_ignore_ascii_case(y),
        Flavor::Posix => x == y,
    };
    let added: Vec<String> = a
        .iter()
        .filter(|x| !b.iter().any(|y| eq(x, y)))
        .cloned()
        .collect();
    let removed: Vec<String> = b
        .iter()
        .filter(|x| !a.iter().any(|y| eq(x, y)))
        .cloned()
        .collect();
    let kept_b: Vec<&String> = b.iter().filter(|x| a.iter().any(|y| eq(x, y))).collect();
    let kept_a: Vec<&String> = a.iter().filter(|x| b.iter().any(|y| eq(x, y))).collect();
    let reordered = kept_a.len() == kept_b.len() && kept_a.iter().zip(&kept_b).any(|(x, y)| !eq(x, y));
    ListDiff {
        added,
        removed,
        reordered,
    }
}

/// One line in the review dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewItem {
    pub id: u64,
    pub env: EnvId,
    pub target_label: String,
    pub name: String,
    pub action: Action,
    pub before: Option<String>,
    pub after: Option<String>,
    pub requires_elevation: bool,
    pub notes: Vec<String>,
    pub list_diff: Option<ListDiff>,
    pub origin: String,
}

/// Builds review items. `home_of` gives the home directory of a WSL distribution for display.
pub fn preview(
    changes: &ChangeSet,
    windows_elevated: bool,
    home_of: impl Fn(&str) -> Option<String>,
) -> Vec<PreviewItem> {
    changes
        .iter()
        .map(|c| {
            let flavor = c.env.flavor();
            let home = c.env.distro().and_then(&home_of);
            let mut notes = Vec::new();
            let requires_elevation = match &c.target {
                WriteTarget::WinSystem => !windows_elevated,
                WriteTarget::WslFile { system, .. } => *system,
                WriteTarget::WinUser => false,
            };
            if requires_elevation {
                notes.push(match &c.target {
                    WriteTarget::WinSystem => "Requires administrator approval (UAC).".to_string(),
                    _ => "Written as root inside the distribution (wsl -u root).".to_string(),
                });
            }
            if let (ChangeOp::Set { .. }, WriteTarget::WinUser | WriteTarget::WinSystem) = (&c.op, &c.target) {
                let new_kind = c.effective_reg_kind();
                match &c.original {
                    Some(Original { reg_kind: Some(old), .. }) if *old != new_kind => {
                        notes.push(format!("Value type changes from {} to {}.", old.label(), new_kind.label()))
                    }
                    _ => {}
                }
                if new_kind == RegKind::Sz && c.new_value().is_some_and(|v| !crate::expand::windows_references(v).is_empty()) {
                    notes.push("References like %NAME% will not be expanded because the type is REG_SZ.".to_string());
                }
            }
            if let ChangeOp::Set { mode: ValueMode::Literal, .. } = &c.op
                && matches!(c.target, WriteTarget::WslFile { .. })
            {
                notes.push("Written literally (no $ expansion).".to_string());
            }
            if c.is_file_replacement() {
                let before_lines = c.original.as_ref().map(|o| o.value.lines().count()).unwrap_or(0);
                let after_lines = c.new_value().map(|v| v.lines().count()).unwrap_or(0);
                notes.push(format!(
                    "The whole file is restored ({before_lines} → {after_lines} lines); other edits made since the backup are replaced."
                ));
            }
            let before = c.original.as_ref().map(|o| o.value.clone());
            let after = c.new_value().map(str::to_string);
            let list_diff = match (&before, &after) {
                (Some(b), Some(a)) if is_list_variable(flavor, &c.name) => Some(list_diff(flavor, b, a)),
                _ => None,
            };
            PreviewItem {
                id: c.id,
                env: c.env.clone(),
                target_label: c.target.label(home.as_deref()),
                name: c.name.clone(),
                action: c.action(),
                before,
                after,
                requires_elevation,
                notes,
                list_diff,
                origin: c.origin.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &str) -> ChangeOp {
        ChangeOp::Set {
            value: v.into(),
            reg_kind: None,
            mode: ValueMode::Expand,
        }
    }

    fn orig(v: &str) -> Option<Original> {
        Some(Original {
            value: v.into(),
            reg_kind: Some(RegKind::Sz),
        })
    }

    #[test]
    fn merging_and_reverting() {
        let mut cs = ChangeSet::new();
        let id = cs.upsert(
            EnvId::Windows,
            WriteTarget::WinUser,
            "JAVA_HOME",
            set("a"),
            orig("old"),
            "Edited",
        );
        assert!(id.is_some());
        let id2 = cs.upsert(
            EnvId::Windows,
            WriteTarget::WinUser,
            "java_home",
            set("b"),
            orig("ignored"),
            "Edited",
        );
        assert_eq!(id, id2);
        assert_eq!(cs.len(), 1);
        assert_eq!(cs.iter().next().unwrap().original.as_ref().unwrap().value, "old");
        // Editing back to the original drops the pending change.
        assert!(
            cs.upsert(
                EnvId::Windows,
                WriteTarget::WinUser,
                "JAVA_HOME",
                set("old"),
                None,
                ""
            )
            .is_none()
        );
        assert!(cs.is_empty());
    }

    #[test]
    fn deleting_a_new_variable_drops_it() {
        let mut cs = ChangeSet::new();
        cs.upsert(
            EnvId::Windows,
            WriteTarget::WinUser,
            "NEW",
            set("1"),
            None,
            "Edited",
        );
        assert_eq!(cs.iter().next().unwrap().action(), Action::Add);
        cs.upsert(
            EnvId::Windows,
            WriteTarget::WinUser,
            "NEW",
            ChangeOp::Delete,
            None,
            "Edited",
        );
        assert!(cs.is_empty());
    }

    #[test]
    fn user_and_system_are_distinct_and_posix_is_case_sensitive() {
        let mut cs = ChangeSet::new();
        cs.upsert(EnvId::Windows, WriteTarget::WinUser, "X", set("1"), None, "");
        cs.upsert(EnvId::Windows, WriteTarget::WinSystem, "X", set("1"), None, "");
        let wsl = EnvId::Wsl("Ubuntu".into());
        let t = WriteTarget::WslFile {
            path: "/home/u/.profile".into(),
            syntax: FileSyntax::Shell,
            system: false,
            existing: None,
            base_sha256: String::new(),
        };
        cs.upsert(wsl.clone(), t.clone(), "x", set("1"), None, "");
        cs.upsert(wsl.clone(), t, "X", set("1"), None, "");
        assert_eq!(cs.len(), 4);
        assert!(cs.needs_elevation(false));
        assert!(
            !cs.needs_elevation(true),
            "elevated app + WSL user file needs nothing"
        );
        let sys = WriteTarget::WslFile {
            path: "/etc/profile.d/osenvmanager.sh".into(),
            syntax: FileSyntax::Shell,
            system: true,
            existing: None,
            base_sha256: String::new(),
        };
        cs.upsert(wsl, sys, "Y", set("1"), None, "");
        assert!(cs.needs_elevation(true), "WSL system file still needs root");
    }

    #[test]
    fn reg_kind_defaults() {
        let c = Change {
            id: 1,
            env: EnvId::Windows,
            target: WriteTarget::WinUser,
            name: "P".into(),
            op: set("%A%\\bin"),
            original: None,
            origin: String::new(),
        };
        assert_eq!(c.effective_reg_kind(), RegKind::ExpandSz);
        let c2 = Change {
            original: orig("x"),
            ..c.clone()
        };
        assert_eq!(c2.effective_reg_kind(), RegKind::Sz, "existing type is preserved");
    }

    #[test]
    fn preview_notes_and_path_diff() {
        let mut cs = ChangeSet::new();
        cs.upsert(
            EnvId::Windows,
            WriteTarget::WinSystem,
            "Path",
            set(r"C:\b;C:\a;C:\new"),
            Some(Original {
                value: r"C:\a;C:\b;C:\old".into(),
                reg_kind: Some(RegKind::ExpandSz),
            }),
            "Edited",
        );
        cs.upsert(
            EnvId::Windows,
            WriteTarget::WinUser,
            "X",
            ChangeOp::Set {
                value: "%A%".into(),
                reg_kind: Some(RegKind::Sz),
                mode: ValueMode::Expand,
            },
            None,
            "",
        );
        let items = preview(&cs, false, |_| None);
        assert!(items[0].requires_elevation);
        let d = items[0].list_diff.as_ref().unwrap();
        assert_eq!(d.added, vec![r"C:\new".to_string()]);
        assert_eq!(d.removed, vec![r"C:\old".to_string()]);
        assert!(d.reordered);
        assert!(items[1].notes.iter().any(|n| n.contains("REG_SZ")));
    }
}
