//! Backups: what is captured, how restores become reviewable change sets, and retention.

use crate::changes::{ChangeOp, ChangeSet, Original, WriteTarget};
use crate::envmap::Flavor;
use crate::model::{EnvId, WindowsState, WslState};
use crate::pathlist::PathList;
use crate::shellcfg::{FileSyntax, ValueMode};
use crate::winenv::{RegKind, RegValue};
use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupReason {
    Manual,
    BeforeApply,
    Imported,
}

impl BackupReason {
    pub fn label(self) -> &'static str {
        match self {
            BackupReason::Manual => "Manual backup",
            BackupReason::BeforeApply => "Automatic (before applying changes)",
            BackupReason::Imported => "Imported",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsBackup {
    pub user: Vec<RegValue>,
    /// `None` when system variables were not captured.
    pub system: Option<Vec<RegValue>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileBackup {
    pub path: String,
    pub syntax: FileSyntax,
    pub system: bool,
    pub exists: bool,
    pub content: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WslBackup {
    pub distro: String,
    pub home: String,
    pub files: Vec<FileBackup>,
}

/// Complete backup content (stored encrypted).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupPayload {
    pub format: u32,
    pub id: String,
    pub created_utc: String,
    pub reason: BackupReason,
    pub label: String,
    pub app_version: String,
    pub windows: Option<WindowsBackup>,
    #[serde(default)]
    pub wsl: Vec<WslBackup>,
}

/// Non-sensitive metadata kept next to each backup for fast listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupMeta {
    pub id: String,
    pub created_utc: String,
    pub reason: BackupReason,
    pub label: String,
    #[serde(default)]
    pub pinned: bool,
    pub summary: Vec<String>,
    pub size_bytes: u64,
    pub app_version: String,
}

impl BackupPayload {
    pub fn summary(&self) -> Vec<String> {
        let mut s = Vec::new();
        if let Some(w) = &self.windows {
            s.push(format!("Windows user ({} variables)", w.user.len()));
            if let Some(sys) = &w.system {
                s.push(format!("Windows system ({} variables)", sys.len()));
            }
        }
        for d in &self.wsl {
            s.push(format!(
                "WSL {} ({} files)",
                d.distro,
                d.files.iter().filter(|f| f.exists).count()
            ));
        }
        s
    }

    pub fn meta(&self, size_bytes: u64) -> BackupMeta {
        BackupMeta {
            id: self.id.clone(),
            created_utc: self.created_utc.clone(),
            reason: self.reason,
            label: self.label.clone(),
            pinned: false,
            summary: self.summary(),
            size_bytes,
            app_version: self.app_version.clone(),
        }
    }
}

/// Builds a backup of Windows variables (system included when requested).
pub fn windows_backup(state: &WindowsState, include_system: bool) -> WindowsBackup {
    WindowsBackup {
        user: state.user.clone(),
        system: include_system.then(|| state.system.clone()),
    }
}

/// Builds a backup of the given files of a WSL distribution (all start-up files when `paths` is empty).
pub fn wsl_backup(state: &WslState, paths: &[String]) -> WslBackup {
    WslBackup {
        distro: state.distro.clone(),
        home: state.home.clone(),
        files: state
            .files
            .iter()
            .filter(|f| paths.is_empty() || paths.contains(&f.path))
            .map(|f| FileBackup {
                path: f.path.clone(),
                syntax: f.syntax,
                system: f.system,
                exists: f.exists,
                content: f.content.clone(),
                sha256: f.sha256.clone(),
            })
            .collect(),
    }
}

/// What to restore from a backup.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RestoreSelection {
    /// Restore every captured Windows variable (adds, changes and deletes to match the backup).
    pub windows_all: bool,
    /// Selected Windows variables: `(system, name)`.
    pub windows_vars: Vec<(bool, String)>,
    /// Selected PATH entries to put back: `(system, entry)`.
    pub path_entries: Vec<(bool, String)>,
    /// Selected WSL files: `(distro, path)`; restored as whole files.
    pub wsl_files: Vec<(String, String)>,
}

fn reg_find<'a>(list: &'a [RegValue], name: &str) -> Option<&'a RegValue> {
    list.iter().find(|v| Flavor::Windows.names_equal(&v.name, name))
}

fn set_op(value: &str, kind: RegKind) -> ChangeOp {
    ChangeOp::Set {
        value: value.to_string(),
        reg_kind: Some(kind),
        mode: ValueMode::Expand,
    }
}

/// Turns a restore selection into pending changes (reviewed and applied like any other change).
/// Returns the number of changes added.
pub fn plan_restore(
    payload: &BackupPayload,
    sel: &RestoreSelection,
    windows: Option<&WindowsState>,
    wsl: &[&WslState],
    changes: &mut ChangeSet,
) -> usize {
    let origin = format!("Restore from backup {}", payload.created_utc);
    let mut added = 0;
    if let (Some(wb), Some(cur)) = (&payload.windows, windows) {
        let scopes: Vec<(bool, &Vec<RegValue>, &Vec<RegValue>)> =
            std::iter::once((false, &wb.user, &cur.user))
                .chain(wb.system.as_ref().map(|s| (true, s, &cur.system)))
                .collect();
        for (system, backup_vals, cur_vals) in scopes {
            let target = if system {
                WriteTarget::WinSystem
            } else {
                WriteTarget::WinUser
            };
            let selected = |name: &str| {
                sel.windows_all
                    || sel
                        .windows_vars
                        .iter()
                        .any(|(s, n)| *s == system && Flavor::Windows.names_equal(n, name))
            };
            for b in backup_vals {
                if !selected(&b.name) || matches!(b.kind, RegKind::Other(_)) {
                    continue;
                }
                let current = reg_find(cur_vals, &b.name);
                if current.is_some_and(|c| c.value == b.value && c.kind == b.kind) {
                    continue;
                }
                let original = current.map(|c| Original {
                    value: c.value.clone(),
                    reg_kind: Some(c.kind),
                });
                if changes
                    .upsert(
                        EnvId::Windows,
                        target.clone(),
                        &b.name,
                        set_op(&b.value, b.kind),
                        original,
                        &origin,
                    )
                    .is_some()
                {
                    added += 1;
                }
            }
            for c in cur_vals {
                if !selected(&c.name) || reg_find(backup_vals, &c.name).is_some() {
                    continue;
                }
                let original = Some(Original {
                    value: c.value.clone(),
                    reg_kind: Some(c.kind),
                });
                if changes
                    .upsert(
                        EnvId::Windows,
                        target.clone(),
                        &c.name,
                        ChangeOp::Delete,
                        original,
                        &origin,
                    )
                    .is_some()
                {
                    added += 1;
                }
            }
            // Selected PATH entries: put back entries missing from the current Path at their old position.
            let wanted: Vec<&String> = sel
                .path_entries
                .iter()
                .filter(|(s, _)| *s == system)
                .map(|(_, e)| e)
                .collect();
            if !wanted.is_empty() {
                let backup_path = reg_find(backup_vals, "Path");
                let current_path = reg_find(cur_vals, "Path");
                if let Some(bp) = backup_path {
                    let old = PathList::parse(&bp.value, Flavor::Windows);
                    let base_value = changes
                        .find(&EnvId::Windows, &target, "Path")
                        .and_then(|c| c.new_value().map(str::to_string))
                        .or_else(|| current_path.map(|c| c.value.clone()))
                        .unwrap_or_default();
                    let mut cur = PathList::parse(&base_value, Flavor::Windows);
                    for e in wanted {
                        if cur.entries.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                            continue;
                        }
                        let pos = old
                            .entries
                            .iter()
                            .position(|x| x.eq_ignore_ascii_case(e))
                            .unwrap_or(cur.entries.len());
                        cur.entries.insert(pos.min(cur.entries.len()), e.clone());
                    }
                    let new_value = cur.to_string();
                    let kind = current_path.map(|c| c.kind).unwrap_or(bp.kind);
                    let original = current_path.map(|c| Original {
                        value: c.value.clone(),
                        reg_kind: Some(c.kind),
                    });
                    if changes
                        .upsert(
                            EnvId::Windows,
                            target.clone(),
                            "Path",
                            set_op(&new_value, kind),
                            original,
                            &origin,
                        )
                        .is_some()
                    {
                        added += 1;
                    }
                }
            }
        }
    }
    for wb in &payload.wsl {
        let Some(cur) = wsl.iter().find(|s| s.distro == wb.distro) else {
            continue;
        };
        for f in &wb.files {
            if !f.exists || !sel.wsl_files.iter().any(|(d, p)| d == &wb.distro && p == &f.path) {
                continue;
            }
            let current = cur.file(&f.path);
            if current.is_some_and(|c| c.exists && c.content == f.content) {
                continue;
            }
            let target = WriteTarget::WslFile {
                path: f.path.clone(),
                syntax: f.syntax,
                system: f.system,
                existing: None,
                base_sha256: current
                    .filter(|c| c.exists)
                    .map(|c| c.sha256.clone())
                    .unwrap_or_default(),
            };
            let original = current.filter(|c| c.exists).map(|c| Original {
                value: c.content.clone(),
                reg_kind: None,
            });
            if changes
                .upsert(
                    EnvId::Wsl(wb.distro.clone()),
                    target,
                    &f.path,
                    ChangeOp::ReplaceFile {
                        content: f.content.clone(),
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
    added
}

/// Backup retention settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionPolicy {
    /// Maximum number of backups kept (pinned and, if enabled, manual backups are never removed).
    pub max_count: usize,
    /// Automatic backups older than this are removed (0 = keep regardless of age).
    pub max_age_days: u32,
    pub keep_manual: bool,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            max_count: 50,
            max_age_days: 90,
            keep_manual: true,
        }
    }
}

/// Returns the ids of backups to delete under `policy`. Pinned backups, manual backups (when configured) and the
/// newest automatic backup (the recovery point of the last apply) are never selected.
pub fn select_for_pruning(metas: &[BackupMeta], policy: &RetentionPolicy, now_unix: i64) -> Vec<String> {
    let newest_auto = metas
        .iter()
        .filter(|m| m.reason == BackupReason::BeforeApply)
        .max_by(|a, b| a.created_utc.cmp(&b.created_utc).then_with(|| a.id.cmp(&b.id)))
        .map(|m| m.id.clone());
    let protected = |m: &BackupMeta| {
        m.pinned || (policy.keep_manual && m.reason == BackupReason::Manual) || Some(&m.id) == newest_auto.as_ref()
    };
    let mut sorted: Vec<&BackupMeta> = metas.iter().collect();
    sorted.sort_by(|a, b| a.created_utc.cmp(&b.created_utc)); // oldest first
    let mut remove: Vec<String> = Vec::new();
    if policy.max_age_days > 0 {
        let limit = now_unix - policy.max_age_days as i64 * 86_400;
        for m in &sorted {
            if !protected(m) && crate::timefmt::parse_rfc3339(&m.created_utc).is_some_and(|t| t < limit) {
                remove.push(m.id.clone());
            }
        }
    }
    let mut remaining = metas.len() - remove.len();
    for m in &sorted {
        if remaining <= policy.max_count.max(1) {
            break;
        }
        if !protected(m) && !remove.contains(&m.id) {
            remove.push(m.id.clone());
            remaining -= 1;
        }
    }
    remove
}

/// New backup id: `20261221T134500Z-1a2b3c` (sortable, unique enough for one user).
pub fn new_backup_id(now_unix: i64) -> String {
    let mut r = [0u8; 3];
    let _ = getrandom::fill(&mut r);
    format!(
        "{}-{:02x}{:02x}{:02x}",
        crate::timefmt::format_compact(now_unix),
        r[0],
        r[1],
        r[2]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::Action;
    use crate::envmap::EnvMap;

    fn state(user: Vec<RegValue>, system: Vec<RegValue>) -> WindowsState {
        WindowsState {
            user,
            system,
            ..WindowsState::empty()
        }
    }

    fn payload(user: Vec<RegValue>, system: Option<Vec<RegValue>>) -> BackupPayload {
        BackupPayload {
            format: FORMAT_VERSION,
            id: "b1".into(),
            created_utc: "2026-12-01T10:00:00Z".into(),
            reason: BackupReason::BeforeApply,
            label: String::new(),
            app_version: "1.0.0".into(),
            windows: Some(WindowsBackup { user, system }),
            wsl: vec![],
        }
    }

    #[test]
    fn complete_restore_adds_changes_and_deletes() {
        let p = payload(
            vec![
                RegValue::new("A", "1", RegKind::Sz),
                RegValue::new("B", "old", RegKind::ExpandSz),
            ],
            None,
        );
        let cur = state(
            vec![
                RegValue::new("B", "new", RegKind::Sz),
                RegValue::new("C", "x", RegKind::Sz),
            ],
            vec![],
        );
        let mut cs = ChangeSet::new();
        let n = plan_restore(
            &p,
            &RestoreSelection {
                windows_all: true,
                ..Default::default()
            },
            Some(&cur),
            &[],
            &mut cs,
        );
        assert_eq!(n, 3);
        let by: Vec<(String, Action)> = cs.iter().map(|c| (c.name.clone(), c.action())).collect();
        assert!(by.contains(&("A".into(), Action::Add)));
        assert!(by.contains(&("B".into(), Action::Modify)));
        assert!(by.contains(&("C".into(), Action::Delete)));
        let b = cs.iter().find(|c| c.name == "B").unwrap();
        assert_eq!(b.effective_reg_kind(), RegKind::ExpandSz, "type restored too");
    }

    #[test]
    fn selective_variable_and_path_entry_restore() {
        let p = payload(
            vec![
                RegValue::new("Path", r"C:\a;C:\gone;C:\b", RegKind::ExpandSz),
                RegValue::new("X", "1", RegKind::Sz),
            ],
            None,
        );
        let cur = state(
            vec![RegValue::new("Path", r"C:\a;C:\b;C:\new", RegKind::ExpandSz)],
            vec![],
        );
        let mut cs = ChangeSet::new();
        let sel = RestoreSelection {
            path_entries: vec![(false, r"C:\gone".into())],
            ..Default::default()
        };
        assert_eq!(plan_restore(&p, &sel, Some(&cur), &[], &mut cs), 1);
        assert_eq!(
            cs.iter().next().unwrap().new_value(),
            Some(r"C:\a;C:\gone;C:\b;C:\new")
        );
        let mut cs = ChangeSet::new();
        let sel = RestoreSelection {
            windows_vars: vec![(false, "x".into())],
            ..Default::default()
        };
        assert_eq!(plan_restore(&p, &sel, Some(&cur), &[], &mut cs), 1);
        assert_eq!(cs.iter().next().unwrap().name, "X");
    }

    #[test]
    fn identical_state_produces_no_changes() {
        let vals = vec![RegValue::new("A", "1", RegKind::Sz)];
        let p = payload(vals.clone(), Some(vec![]));
        let cur = state(vals, vec![]);
        let mut cs = ChangeSet::new();
        assert_eq!(
            plan_restore(
                &p,
                &RestoreSelection {
                    windows_all: true,
                    ..Default::default()
                },
                Some(&cur),
                &[],
                &mut cs
            ),
            0
        );
    }

    #[test]
    fn wsl_file_restore() {
        let mut p = payload(vec![], None);
        p.windows = None;
        p.wsl = vec![WslBackup {
            distro: "Ubuntu".into(),
            home: "/home/u".into(),
            files: vec![FileBackup {
                path: "/home/u/.profile".into(),
                syntax: FileSyntax::Shell,
                system: false,
                exists: true,
                content: "old\n".into(),
                sha256: "h0".into(),
            }],
        }];
        let cur = WslState {
            distro: "Ubuntu".into(),
            user: "u".into(),
            home: "/home/u".into(),
            shell: "/bin/bash".into(),
            files: vec![crate::model::WslFile {
                path: "/home/u/.profile".into(),
                syntax: FileSyntax::Shell,
                system: false,
                exists: true,
                readable: true,
                content: "new\n".into(),
                sha256: "h1".into(),
                parsed: Default::default(),
            }],
            base_env: EnvMap::new(Flavor::Posix),
            effective_env: EnvMap::new(Flavor::Posix),
            managed_target: None,
            dir_exists: Default::default(),
            append_windows_path: true,
            warnings: vec![],
        };
        let mut cs = ChangeSet::new();
        let sel = RestoreSelection {
            wsl_files: vec![("Ubuntu".into(), "/home/u/.profile".into())],
            ..Default::default()
        };
        assert_eq!(plan_restore(&p, &sel, None, &[&cur], &mut cs), 1);
        let c = cs.iter().next().unwrap();
        assert!(c.is_file_replacement());
        match &c.target {
            WriteTarget::WslFile { base_sha256, .. } => assert_eq!(base_sha256, "h1"),
            _ => panic!(),
        }
    }

    fn meta(id: &str, created: &str, reason: BackupReason, pinned: bool) -> BackupMeta {
        BackupMeta {
            id: id.into(),
            created_utc: created.into(),
            reason,
            label: String::new(),
            pinned,
            summary: vec![],
            size_bytes: 1,
            app_version: "1".into(),
        }
    }

    #[test]
    fn retention() {
        let now = crate::timefmt::parse_rfc3339("2026-12-21T00:00:00Z").unwrap();
        let metas = vec![
            meta(
                "old-auto",
                "2026-01-01T00:00:00Z",
                BackupReason::BeforeApply,
                false,
            ),
            meta("old-manual", "2026-01-02T00:00:00Z", BackupReason::Manual, false),
            meta(
                "old-pinned",
                "2026-01-03T00:00:00Z",
                BackupReason::BeforeApply,
                true,
            ),
            meta("a1", "2026-12-01T00:00:00Z", BackupReason::BeforeApply, false),
            meta("a2", "2026-12-02T00:00:00Z", BackupReason::BeforeApply, false),
            meta("a3", "2026-12-03T00:00:00Z", BackupReason::BeforeApply, false),
        ];
        let policy = RetentionPolicy {
            max_count: 4,
            max_age_days: 90,
            keep_manual: true,
        };
        let r = select_for_pruning(&metas, &policy, now);
        assert_eq!(r, vec!["old-auto".to_string(), "a1".to_string()]);
        let r = select_for_pruning(
            &metas,
            &RetentionPolicy {
                max_count: 100,
                max_age_days: 0,
                keep_manual: true,
            },
            now,
        );
        assert!(r.is_empty());
        // The newest automatic backup survives even a limit of 1 with protected backups present.
        let tight = RetentionPolicy { max_count: 1, max_age_days: 0, keep_manual: true };
        let r = select_for_pruning(&metas, &tight, now);
        assert!(!r.contains(&"a3".to_string()), "{r:?}");
        assert!(r.contains(&"a2".to_string()) && r.contains(&"old-auto".to_string()));
    }
}
