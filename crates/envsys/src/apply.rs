//! The apply engine: turns a reviewed [`ChangeSet`] into persistent changes safely.
//!
//! Order of operations (each step aborts and rolls back everything before it on failure):
//! 1. validate every change and compute new file contents;
//! 2. re-read the current values/files and refuse to continue if anything changed since it was loaded;
//! 3. create an encrypted backup of everything that will be touched;
//! 4. write a journal (crash recovery);
//! 5. WSL file writes (hash-guarded) → 6. Windows user writes → 7. Windows system writes (elevated helper last,
//!    so a declined UAC prompt rolls back the earlier steps without needing elevation again);
//! 8. verify by re-reading, remove the journal.

use crate::storage::{BackupStore, Journal, JournalEntry};
use crate::store::{WinEnvStore, WinScope};
use crate::util::SysResult;
use crate::wsl::{WriteOutcome, sha256_hex};
use envcore::backup::{
    BackupPayload, BackupReason, FORMAT_VERSION, FileBackup, RetentionPolicy, WindowsBackup, WslBackup,
    new_backup_id,
};
use envcore::changes::{Change, ChangeOp, ChangeSet, WriteTarget};
use envcore::envmap::Flavor;
use envcore::model::{EnvId, WslState};
use envcore::names::{validate_name, validate_value};
use envcore::shellcfg::{self, FileEdit, FileSyntax};
use envcore::timefmt;
use envcore::winenv::{RegKind, RegValue};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One Windows registry operation with the value it is expected to replace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WinOp {
    pub name: String,
    /// New value and type; `None` deletes the variable.
    pub set: Option<(String, RegKind)>,
    /// Value expected to be present before the change; `None` = must not exist.
    pub original: Option<(String, RegKind)>,
}

/// Failure of a batch of registry operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WinOpsError {
    pub message: String,
    /// True when nothing remains changed (no write happened or everything was rolled back).
    pub clean: bool,
    pub conflict: bool,
}

fn find<'a>(list: &'a [RegValue], name: &str) -> Option<&'a RegValue> {
    list.iter().find(|v| Flavor::Windows.names_equal(&v.name, name))
}

fn matches_state(list: &[RegValue], name: &str, expected: &Option<(String, RegKind)>) -> bool {
    match (find(list, name), expected) {
        (None, None) => true,
        (Some(v), Some((val, kind))) => &v.value == val && v.kind == *kind,
        _ => false,
    }
}

/// Validates and applies registry operations for one scope: conflict check, write, verify, roll back on failure.
pub fn apply_win_ops(store: &dyn WinEnvStore, scope: WinScope, ops: &[WinOp]) -> Result<usize, WinOpsError> {
    for op in ops {
        if let Err(e) = validate_name(Flavor::Windows, &op.name) {
            return Err(WinOpsError {
                message: format!("{}: {e}", op.name),
                clean: true,
                conflict: false,
            });
        }
        if let Some((v, k)) = &op.set {
            if let Err(e) = validate_value(Flavor::Windows, v) {
                return Err(WinOpsError {
                    message: format!("{}: {e}", op.name),
                    clean: true,
                    conflict: false,
                });
            }
            if matches!(k, RegKind::Other(_)) {
                return Err(WinOpsError {
                    message: format!("{}: unsupported value type", op.name),
                    clean: true,
                    conflict: false,
                });
            }
        }
    }
    let current = store.read(scope).map_err(|e| WinOpsError {
        message: e.to_string(),
        clean: true,
        conflict: false,
    })?;
    let conflicts: Vec<&str> = ops
        .iter()
        .filter(|op| !matches_state(&current, &op.name, &op.original))
        .map(|op| op.name.as_str())
        .collect();
    if !conflicts.is_empty() {
        return Err(WinOpsError {
            message: format!(
                "These {} variables were changed by another program since they were loaded: {}. Refresh and try again.",
                scope.label(),
                conflicts.join(", ")
            ),
            clean: true,
            conflict: true,
        });
    }
    let mut applied: Vec<&WinOp> = Vec::new();
    let rollback = |applied: &[&WinOp]| -> bool {
        let mut ok = true;
        for op in applied.iter().rev() {
            let r = match &op.original {
                Some((v, k)) => store.write(scope, &op.name, v, *k),
                None => store.delete(scope, &op.name),
            };
            ok &= r.is_ok();
        }
        ok
    };
    for op in ops {
        let r = match &op.set {
            Some((v, k)) => store.write(scope, &op.name, v, *k),
            None => store.delete(scope, &op.name),
        };
        if let Err(e) = r {
            let clean = rollback(&applied);
            return Err(WinOpsError {
                message: format!(
                    "{e}{}",
                    if clean {
                        " All changes were rolled back."
                    } else {
                        " Rollback was incomplete; restore from the automatic backup."
                    }
                ),
                clean,
                conflict: false,
            });
        }
        applied.push(op);
    }
    // Verify.
    let after = store.read(scope).map_err(|e| WinOpsError {
        message: e.to_string(),
        clean: false,
        conflict: false,
    })?;
    let bad: Vec<&str> = ops
        .iter()
        .filter(|op| !matches_state(&after, &op.name, &op.set))
        .map(|op| op.name.as_str())
        .collect();
    if !bad.is_empty() {
        let clean = rollback(&applied);
        return Err(WinOpsError {
            message: format!(
                "Verification failed for: {}.{}",
                bad.join(", "),
                if clean { " Changes were rolled back." } else { "" }
            ),
            clean,
            conflict: false,
        });
    }
    Ok(applied.len())
}

/// Applies system-scope operations with elevation (implemented by the elevated helper).
pub trait SystemElevator: Send + Sync {
    fn apply_system(&self, ops: &[WinOp]) -> Result<usize, WinOpsError>;
}

/// File access inside WSL distributions (real implementation in [`RealWslIo`]).
pub trait WslIo: Send + Sync {
    fn read_file(&self, distro: &str, root: bool, path: &str) -> SysResult<Option<Vec<u8>>>;
    fn write_file(
        &self,
        distro: &str,
        root: bool,
        path: &str,
        expected_sha256: &str,
        content: &[u8],
    ) -> SysResult<WriteOutcome>;
}

/// [`WslIo`] through `wsl.exe`.
pub struct RealWslIo(pub crate::wsl::Wsl);

impl WslIo for RealWslIo {
    fn read_file(&self, distro: &str, root: bool, path: &str) -> SysResult<Option<Vec<u8>>> {
        crate::wsl::read_file(&self.0, distro, root, path)
    }

    fn write_file(
        &self,
        distro: &str,
        root: bool,
        path: &str,
        expected_sha256: &str,
        content: &[u8],
    ) -> SysResult<WriteOutcome> {
        crate::wsl::write_file(&self.0, distro, root, path, expected_sha256, content)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemStatus {
    Applied,
    NotApplied,
    RolledBack,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemResult {
    pub change_id: u64,
    pub env: EnvId,
    pub name: String,
    pub status: ItemStatus,
}

/// Outcome of an apply.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApplyReport {
    pub ok: bool,
    pub backup_id: Option<String>,
    pub items: Vec<ItemResult>,
    pub error: Option<String>,
    /// The failure was caused by changes made outside the application (refresh needed).
    pub conflict: bool,
    /// Something could not be undone automatically; the user should restore the backup.
    pub needs_manual_recovery: bool,
    pub windows_changed: bool,
    pub wsl_changed: Vec<String>,
    pub cancelled: bool,
}

pub struct ApplyDeps<'a> {
    pub win: &'a dyn WinEnvStore,
    pub elevator: Option<&'a dyn SystemElevator>,
    pub wsl: &'a dyn WslIo,
    pub backups: &'a BackupStore,
    pub journal: &'a Journal,
    pub app_version: &'a str,
    pub retention: RetentionPolicy,
}

struct FileJob {
    distro: String,
    path: String,
    system: bool,
    syntax: FileSyntax,
    base_sha: String,
    current: Option<Vec<u8>>,
    new_content: Vec<u8>,
    change_ids: Vec<u64>,
}

fn to_win_op(c: &Change) -> WinOp {
    WinOp {
        name: c.name.clone(),
        set: match &c.op {
            ChangeOp::Set { value, .. } => Some((value.clone(), c.effective_reg_kind())),
            _ => None,
        },
        original: c
            .original
            .as_ref()
            .map(|o| (o.value.clone(), o.reg_kind.unwrap_or(RegKind::Sz))),
    }
}

fn fail(report: &mut ApplyReport, msg: String) -> ApplyReport {
    report.ok = false;
    report.error = Some(msg);
    std::mem::take(report)
}

/// Builds the new content of one WSL file from the changes targeting it.
fn plan_file(
    job_changes: &[&Change],
    current: &str,
    syntax: FileSyntax,
    path: &str,
) -> Result<String, String> {
    let parsed = shellcfg::parse(syntax, current);
    let mut edits: Vec<FileEdit> = Vec::new();
    let mut managed_new: Vec<(String, String)> = Vec::new();
    for c in job_changes {
        if let ChangeOp::ReplaceFile { content } = &c.op {
            if job_changes.len() > 1 {
                return Err(format!(
                    "{path}: a file restore cannot be combined with other edits of the same file."
                ));
            }
            return Ok(content.clone());
        }
        let posix_ok = validate_name(Flavor::Posix, &c.name);
        if let Err(e) = posix_ok {
            return Err(format!("{}: {e}", c.name));
        }
        let existing = match &c.target {
            WriteTarget::WslFile { existing, .. } => existing.clone(),
            _ => None,
        };
        let rendered = match &c.op {
            ChangeOp::Set { value, mode, .. } => Some(match syntax {
                FileSyntax::PamEnvironment => {
                    shellcfg::render_pam_value(value).map_err(|e| format!("{}: {e}", c.name))?
                }
                FileSyntax::Shell => {
                    shellcfg::render_value(value, *mode).map_err(|e| format!("{}: {e}", c.name))?
                }
                FileSyntax::Fish => return Err(format!("{path}: fish files are read-only.")),
            }),
            _ => None,
        };
        match existing {
            Some(d) => {
                let def = parsed
                    .defs
                    .iter()
                    .find(|x| x.stmt.start == d.stmt_start && x.name == c.name && x.raw_value == d.raw_value)
                    .ok_or_else(|| {
                        format!(
                            "{path}: the definition of {} changed; refresh and try again.",
                            c.name
                        )
                    })?;
                let edit = match rendered {
                    Some(r) => shellcfg::edit_set(def, r),
                    None => shellcfg::edit_delete(def),
                }
                .map_err(|e| format!("{}: {e}", c.name))?;
                edits.push(edit);
            }
            None => {
                let Some(r) = rendered else { continue };
                match syntax {
                    FileSyntax::PamEnvironment => edits.push(FileEdit::AppendPam {
                        name: c.name.clone(),
                        rendered: r,
                    }),
                    _ => managed_new.push((c.name.clone(), r)),
                }
            }
        }
    }
    if !managed_new.is_empty() {
        if path == shellcfg::SYSTEM_MANAGED_FILE && current.is_empty() {
            let mut base = shellcfg::render_system_managed_file(&[]);
            base = shellcfg::apply_edits(&base, &[]).map_err(|e| e.to_string())?;
            let appends: Vec<FileEdit> = managed_new
                .into_iter()
                .map(|(name, rendered)| FileEdit::AppendManaged { name, rendered })
                .collect();
            return shellcfg::apply_edits(&base, &appends).map_err(|e| e.to_string());
        }
        for (name, rendered) in managed_new {
            edits.push(FileEdit::AppendManaged { name, rendered });
        }
    }
    shellcfg::apply_edits(current, &edits).map_err(|e| format!("{path}: {e}"))
}

/// Applies all pending changes. `wsl_states` are the loaded states the WSL changes were made against.
pub fn apply(
    changes: &ChangeSet,
    wsl_states: &BTreeMap<String, WslState>,
    deps: &ApplyDeps<'_>,
) -> ApplyReport {
    let mut report = ApplyReport {
        items: changes
            .iter()
            .map(|c| ItemResult {
                change_id: c.id,
                env: c.env.clone(),
                name: c.name.clone(),
                status: ItemStatus::NotApplied,
            })
            .collect(),
        ..Default::default()
    };
    if changes.is_empty() {
        report.ok = true;
        return report;
    }
    let user_changes: Vec<&Change> = changes
        .iter()
        .filter(|c| c.target == WriteTarget::WinUser)
        .collect();
    let system_changes: Vec<&Change> = changes
        .iter()
        .filter(|c| c.target == WriteTarget::WinSystem)
        .collect();
    let user_ops: Vec<WinOp> = user_changes.iter().map(|c| to_win_op(c)).collect();
    let system_ops: Vec<WinOp> = system_changes.iter().map(|c| to_win_op(c)).collect();

    // 1. Validate Windows changes.
    for op in user_ops.iter().chain(system_ops.iter()) {
        if let Err(e) = validate_name(Flavor::Windows, &op.name) {
            return fail(&mut report, format!("{}: {e}", op.name));
        }
        if let Some((v, _)) = &op.set
            && let Err(e) = validate_value(Flavor::Windows, v)
        {
            return fail(&mut report, format!("{}: {e}", op.name));
        }
    }
    if !system_ops.is_empty() && !deps.win.can_write_system_directly() && deps.elevator.is_none() {
        return fail(
            &mut report,
            "System variables require administrator rights.".into(),
        );
    }

    // 1b. Group WSL changes per file and read current contents (2. conflict detection).
    let mut jobs: Vec<FileJob> = Vec::new();
    let mut groups: BTreeMap<(String, String), Vec<&Change>> = BTreeMap::new();
    for c in changes.iter() {
        if let (EnvId::Wsl(d), WriteTarget::WslFile { path, .. }) = (&c.env, &c.target) {
            groups.entry((d.clone(), path.clone())).or_default().push(c);
        }
    }
    for ((distro, path), group) in &groups {
        let (system, syntax, base_sha) = match &group[0].target {
            WriteTarget::WslFile {
                system,
                syntax,
                base_sha256,
                ..
            } => (*system, *syntax, base_sha256.clone()),
            _ => unreachable!(),
        };
        if group.iter().any(
            |c| matches!(&c.target, WriteTarget::WslFile { base_sha256, .. } if *base_sha256 != base_sha),
        ) {
            return fail(
                &mut report,
                format!("{path}: edits were made against different versions; refresh and try again."),
            );
        }
        if !wsl_states.contains_key(distro) {
            return fail(&mut report, format!("WSL distribution '{distro}' is not loaded."));
        }
        let current = match deps.wsl.read_file(distro, system, path) {
            Ok(c) => c,
            Err(e) => return fail(&mut report, e.to_string()),
        };
        let current_sha = current.as_deref().map(sha256_hex).unwrap_or_default();
        if current_sha != base_sha {
            report.conflict = true;
            return fail(
                &mut report,
                format!(
                    "{path} in '{distro}' was changed by another program since it was loaded. Refresh and try again."
                ),
            );
        }
        let text = current
            .as_deref()
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default();
        let new_content = match plan_file(group, &text, syntax, path) {
            Ok(n) => n,
            Err(e) => return fail(&mut report, e),
        };
        jobs.push(FileJob {
            distro: distro.clone(),
            path: path.clone(),
            system,
            syntax,
            base_sha,
            current,
            new_content: new_content.into_bytes(),
            change_ids: group.iter().map(|c| c.id).collect(),
        });
    }

    // 2. Windows conflict detection (before any write or backup).
    let cur_user = match deps.win.read(WinScope::User) {
        Ok(v) => v,
        Err(e) => return fail(&mut report, e.to_string()),
    };
    let cur_system = match deps.win.read(WinScope::System) {
        Ok(v) => v,
        Err(e) => return fail(&mut report, e.to_string()),
    };
    let conflicts: Vec<String> = user_ops
        .iter()
        .filter(|op| !matches_state(&cur_user, &op.name, &op.original))
        .map(|op| format!("{} (user)", op.name))
        .chain(
            system_ops
                .iter()
                .filter(|op| !matches_state(&cur_system, &op.name, &op.original))
                .map(|op| format!("{} (system)", op.name)),
        )
        .collect();
    if !conflicts.is_empty() {
        report.conflict = true;
        return fail(
            &mut report,
            format!(
                "Changed by another program since they were loaded: {}. Refresh and try again.",
                conflicts.join(", ")
            ),
        );
    }

    // 3. Backup.
    let now = timefmt::now_unix();
    let windows_touched = !user_ops.is_empty() || !system_ops.is_empty();
    let mut wsl_backups: BTreeMap<String, WslBackup> = BTreeMap::new();
    for j in &jobs {
        let home = wsl_states
            .get(&j.distro)
            .map(|s| s.home.clone())
            .unwrap_or_default();
        let entry = wsl_backups.entry(j.distro.clone()).or_insert_with(|| WslBackup {
            distro: j.distro.clone(),
            home,
            files: vec![],
        });
        entry.files.push(FileBackup {
            path: j.path.clone(),
            syntax: j.syntax,
            system: j.system,
            exists: j.current.is_some(),
            content: j
                .current
                .as_deref()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default(),
            sha256: j.base_sha.clone(),
        });
    }
    let payload = BackupPayload {
        format: FORMAT_VERSION,
        id: new_backup_id(now),
        created_utc: timefmt::format_rfc3339(now),
        reason: BackupReason::BeforeApply,
        label: format!("Before applying {} change(s)", changes.len()),
        app_version: deps.app_version.to_string(),
        windows: windows_touched.then(|| WindowsBackup {
            user: cur_user.clone(),
            system: (!system_ops.is_empty()).then(|| cur_system.clone()),
        }),
        wsl: wsl_backups.into_values().collect(),
    };
    if let Err(e) = deps.backups.save(&payload) {
        return fail(
            &mut report,
            format!("Could not create the automatic backup, so nothing was changed: {e}"),
        );
    }
    report.backup_id = Some(payload.id.clone());
    let _ = deps.backups.prune(&deps.retention, now);

    // 4. Journal.
    let items: Vec<String> = changes
        .iter()
        .map(|c| format!("{}: {}", c.env.label(), c.name))
        .collect();
    if let Err(e) = deps.journal.begin(&JournalEntry {
        started_utc: timefmt::format_rfc3339(now),
        backup_id: payload.id.clone(),
        items,
        app_version: deps.app_version.to_string(),
    }) {
        return fail(
            &mut report,
            format!("Could not write the recovery journal, so nothing was changed: {e}"),
        );
    }

    let set_status = |report: &mut ApplyReport, ids: &[u64], st: ItemStatus| {
        for it in report.items.iter_mut().filter(|i| ids.contains(&i.change_id)) {
            it.status = st.clone();
        }
    };

    // 5. WSL writes.
    let mut written: Vec<(&FileJob, String)> = Vec::new();
    let rollback_wsl = |written: &[(&FileJob, String)]| -> bool {
        let mut ok = true;
        for (j, new_sha) in written.iter().rev() {
            let content = j.current.clone().unwrap_or_default();
            let r = deps
                .wsl
                .write_file(&j.distro, j.system, &j.path, new_sha, &content);
            ok &= matches!(r, Ok(WriteOutcome::Written { .. }));
        }
        ok
    };
    for j in &jobs {
        let r = deps
            .wsl
            .write_file(&j.distro, j.system, &j.path, &j.base_sha, &j.new_content);
        let err = match r {
            Ok(WriteOutcome::Written { sha256 }) if sha256 == sha256_hex(&j.new_content) => {
                written.push((j, sha256));
                set_status(&mut report, &j.change_ids, ItemStatus::Applied);
                continue;
            }
            Ok(WriteOutcome::Written { .. }) => {
                format!("{}: the written content could not be verified.", j.path)
            }
            Ok(WriteOutcome::Conflict) => {
                report.conflict = true;
                format!("{} was changed by another program during the update.", j.path)
            }
            Err(e) => e.to_string(),
        };
        set_status(&mut report, &j.change_ids, ItemStatus::Failed(err.clone()));
        let clean = rollback_wsl(&written);
        for (wj, _) in &written {
            set_status(&mut report, &wj.change_ids, ItemStatus::RolledBack);
        }
        let _ = deps.journal.finish();
        report.needs_manual_recovery = !clean;
        return fail(
            &mut report,
            format!(
                "{err} {}",
                if clean {
                    "Nothing remains changed."
                } else {
                    "Some files could not be restored automatically; restore the automatic backup."
                }
            ),
        );
    }

    // 6. Windows user writes.
    let user_ids: Vec<u64> = user_changes.iter().map(|c| c.id).collect();
    if !user_ops.is_empty() {
        match apply_win_ops(deps.win, WinScope::User, &user_ops) {
            Ok(_) => set_status(&mut report, &user_ids, ItemStatus::Applied),
            Err(e) => {
                set_status(&mut report, &user_ids, ItemStatus::Failed(e.message.clone()));
                let clean = rollback_wsl(&written) && e.clean;
                for (wj, _) in &written {
                    set_status(&mut report, &wj.change_ids, ItemStatus::RolledBack);
                }
                let _ = deps.journal.finish();
                report.conflict |= e.conflict;
                report.needs_manual_recovery = !clean;
                return fail(&mut report, e.message);
            }
        }
    }

    // 7. Windows system writes (elevated last).
    let system_ids: Vec<u64> = system_changes.iter().map(|c| c.id).collect();
    if !system_ops.is_empty() {
        let r = if deps.win.can_write_system_directly() {
            apply_win_ops(deps.win, WinScope::System, &system_ops)
        } else {
            deps.elevator.expect("checked above").apply_system(&system_ops)
        };
        if let Err(e) = r {
            set_status(&mut report, &system_ids, ItemStatus::Failed(e.message.clone()));
            // Undo user writes (inverse ops) and WSL writes.
            let inverse: Vec<WinOp> = user_ops
                .iter()
                .map(|op| WinOp {
                    name: op.name.clone(),
                    set: op.original.clone(),
                    original: op.set.clone(),
                })
                .collect();
            let user_clean = inverse.is_empty() || apply_win_ops(deps.win, WinScope::User, &inverse).is_ok();
            let wsl_clean = rollback_wsl(&written);
            set_status(&mut report, &user_ids, ItemStatus::RolledBack);
            for (wj, _) in &written {
                set_status(&mut report, &wj.change_ids, ItemStatus::RolledBack);
            }
            let _ = deps.journal.finish();
            report.cancelled = e.message.contains("cancelled");
            report.conflict |= e.conflict;
            report.needs_manual_recovery = !(user_clean && wsl_clean && e.clean);
            return fail(&mut report, e.message);
        }
        set_status(&mut report, &system_ids, ItemStatus::Applied);
    }

    // 8. Done.
    let _ = deps.journal.finish();
    report.ok = true;
    report.windows_changed = windows_touched;
    report.wsl_changed = jobs
        .iter()
        .map(|j| j.distro.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    report
}

// ------------------------------------------------------------------------------------------------------
// Elevated helper protocol
// ------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElevatedRequest {
    pub version: u32,
    pub ops: Vec<WinOp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElevatedResponse {
    pub ok: bool,
    pub applied: usize,
    pub error: Option<WinOpsError>,
}

pub fn response_path(request: &std::path::Path) -> std::path::PathBuf {
    let mut p = request.as_os_str().to_owned();
    p.push(".result.json");
    std::path::PathBuf::from(p)
}

/// Body of the elevated helper process (`OSEnvManager.exe --elevated-apply <file> --sha256 <hex>`). Reads the
/// request once, refuses it unless its SHA-256 matches the hash given on the (tamper-proof) command line,
/// validates every operation and applies it to the system environment through `store`.
pub fn run_elevated_request(
    store: &dyn WinEnvStore,
    request_path: &std::path::Path,
    expected_sha256: &str,
) -> i32 {
    let respond = |resp: &ElevatedResponse| {
        let _ = crate::storage::write_json(&response_path(request_path), resp);
    };
    let bytes = match std::fs::read(request_path) {
        Ok(b) => b,
        Err(e) => {
            respond(&ElevatedResponse {
                ok: false,
                applied: 0,
                error: Some(WinOpsError {
                    message: format!("Cannot read the request: {e}"),
                    clean: true,
                    conflict: false,
                }),
            });
            return 2;
        }
    };
    if sha256_hex(&bytes) != expected_sha256.to_ascii_lowercase() {
        respond(&ElevatedResponse {
            ok: false,
            applied: 0,
            error: Some(WinOpsError {
                message: "The request was modified after it was approved; nothing was changed.".into(),
                clean: true,
                conflict: false,
            }),
        });
        return 3;
    }
    let req: ElevatedRequest = match serde_json::from_slice(&bytes) {
        Ok(r) => r,
        Err(e) => {
            respond(&ElevatedResponse {
                ok: false,
                applied: 0,
                error: Some(WinOpsError {
                    message: format!("Invalid request: {e}"),
                    clean: true,
                    conflict: false,
                }),
            });
            return 4;
        }
    };
    if req.version != 1 || req.ops.is_empty() || req.ops.len() > 10_000 {
        respond(&ElevatedResponse {
            ok: false,
            applied: 0,
            error: Some(WinOpsError {
                message: "Unsupported request.".into(),
                clean: true,
                conflict: false,
            }),
        });
        return 4;
    }
    match apply_win_ops(store, WinScope::System, &req.ops) {
        Ok(n) => {
            respond(&ElevatedResponse {
                ok: true,
                applied: n,
                error: None,
            });
            0
        }
        Err(e) => {
            respond(&ElevatedResponse {
                ok: false,
                applied: 0,
                error: Some(e),
            });
            1
        }
    }
}

/// [`SystemElevator`] that runs this executable elevated with a hash-pinned request file.
#[cfg(windows)]
pub struct HelperElevator {
    pub exe: String,
    pub dir: std::path::PathBuf,
    pub owner_hwnd: Option<isize>,
}

#[cfg(windows)]
impl SystemElevator for HelperElevator {
    fn apply_system(&self, ops: &[WinOp]) -> Result<usize, WinOpsError> {
        let err = |m: String| WinOpsError {
            message: m,
            clean: true,
            conflict: false,
        };
        let req = ElevatedRequest {
            version: 1,
            ops: ops.to_vec(),
        };
        let bytes = serde_json::to_vec(&req).map_err(|e| err(e.to_string()))?;
        let id = new_backup_id(timefmt::now_unix());
        let path = self.dir.join(format!("request-{id}.json"));
        crate::storage::atomic_write(&path, &bytes).map_err(|e| err(e.to_string()))?;
        let sha = sha256_hex(&bytes);
        let args = vec![
            "--elevated-apply".to_string(),
            path.to_string_lossy().into_owned(),
            "--sha256".to_string(),
            sha,
        ];
        let result = crate::win::misc::run_elevated_and_wait(&self.exe, &args, self.owner_hwnd);
        let resp_path = response_path(&path);
        let outcome = match result {
            Err(e) if e.is_cancelled() => Err(err(
                "Administrator approval was cancelled; no changes were made.".into(),
            )),
            Err(e) => Err(err(e.to_string())),
            Ok(_code) => match crate::storage::read_json::<ElevatedResponse>(&resp_path) {
                Ok(Some(r)) if r.ok => Ok(r.applied),
                Ok(Some(r)) => Err(r
                    .error
                    .unwrap_or_else(|| err("The elevated helper failed.".into()))),
                _ => Err(WinOpsError {
                    message: "The elevated helper did not report a result.".into(),
                    clean: false,
                    conflict: false,
                }),
            },
        };
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&resp_path);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::TestProtector;
    use crate::store::MemoryStore;
    use crate::util::SysError;
    use envcore::changes::{DefRef, Original};
    use envcore::envmap::EnvMap;
    use envcore::shellcfg::ValueMode;
    use std::sync::Mutex;

    struct FakeWsl {
        files: Mutex<BTreeMap<(String, String), Vec<u8>>>,
        fail_writes_to: Mutex<Option<String>>,
    }

    impl WslIo for FakeWsl {
        fn read_file(&self, distro: &str, _root: bool, path: &str) -> SysResult<Option<Vec<u8>>> {
            Ok(self
                .files
                .lock()
                .unwrap()
                .get(&(distro.into(), path.into()))
                .cloned())
        }

        fn write_file(
            &self,
            distro: &str,
            _root: bool,
            path: &str,
            expected: &str,
            content: &[u8],
        ) -> SysResult<WriteOutcome> {
            if self.fail_writes_to.lock().unwrap().as_deref() == Some(path) {
                return Err(SysError::new("write", "simulated failure"));
            }
            let mut f = self.files.lock().unwrap();
            let key = (distro.to_string(), path.to_string());
            let cur = f.get(&key).map(|c| sha256_hex(c)).unwrap_or_default();
            if cur != expected && !(expected.is_empty() && !f.contains_key(&key)) {
                return Ok(WriteOutcome::Conflict);
            }
            f.insert(key, content.to_vec());
            Ok(WriteOutcome::Written {
                sha256: sha256_hex(content),
            })
        }
    }

    struct FakeElevator {
        store: MemoryStore,
        cancel: bool,
    }

    impl SystemElevator for FakeElevator {
        fn apply_system(&self, ops: &[WinOp]) -> Result<usize, WinOpsError> {
            if self.cancel {
                return Err(WinOpsError {
                    message: "Administrator approval was cancelled; no changes were made.".into(),
                    clean: true,
                    conflict: false,
                });
            }
            apply_win_ops(&self.store, WinScope::System, ops)
        }
    }

    struct Env {
        _dir: tempfile::TempDir,
        backups: BackupStore,
        journal: Journal,
    }

    fn env() -> Env {
        let dir = tempfile::tempdir().unwrap();
        Env {
            backups: BackupStore::new(dir.path().join("b"), Box::new(TestProtector)),
            journal: Journal::new(dir.path().join("j.json")),
            _dir: dir,
        }
    }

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

    fn no_wsl() -> FakeWsl {
        FakeWsl {
            files: Mutex::new(BTreeMap::new()),
            fail_writes_to: Mutex::new(None),
        }
    }

    #[test]
    fn applies_user_and_system_with_backup_and_journal_cleanup() {
        let e = env();
        let store = MemoryStore::new(vec![RegValue::new("A", "1", RegKind::Sz)], vec![]);
        let wsl = no_wsl();
        let mut cs = ChangeSet::new();
        cs.upsert(EnvId::Windows, WriteTarget::WinUser, "A", set("2"), orig("1"), "");
        cs.upsert(EnvId::Windows, WriteTarget::WinSystem, "B", set("%A%"), None, "");
        let deps = ApplyDeps {
            win: &store,
            elevator: None,
            wsl: &wsl,
            backups: &e.backups,
            journal: &e.journal,
            app_version: "t",
            retention: Default::default(),
        };
        let r = apply(&cs, &BTreeMap::new(), &deps);
        assert!(r.ok, "{:?}", r.error);
        assert!(r.items.iter().all(|i| i.status == ItemStatus::Applied));
        assert_eq!(store.read(WinScope::User).unwrap()[0].value, "2");
        let b = store.read(WinScope::System).unwrap();
        assert_eq!(
            b[0].kind,
            RegKind::ExpandSz,
            "default type for a value with % references"
        );
        assert!(e.journal.pending().is_none());
        let backup = e.backups.load(r.backup_id.as_ref().unwrap()).unwrap();
        assert_eq!(
            backup.windows.unwrap().user[0].value,
            "1",
            "backup holds the pre-change state"
        );
    }

    #[test]
    fn conflict_detection_writes_nothing() {
        let e = env();
        let store = MemoryStore::new(vec![RegValue::new("A", "changed-elsewhere", RegKind::Sz)], vec![]);
        let wsl = no_wsl();
        let mut cs = ChangeSet::new();
        cs.upsert(EnvId::Windows, WriteTarget::WinUser, "A", set("2"), orig("1"), "");
        let deps = ApplyDeps {
            win: &store,
            elevator: None,
            wsl: &wsl,
            backups: &e.backups,
            journal: &e.journal,
            app_version: "t",
            retention: Default::default(),
        };
        let r = apply(&cs, &BTreeMap::new(), &deps);
        assert!(!r.ok && r.conflict);
        assert!(r.backup_id.is_none());
        assert_eq!(store.read(WinScope::User).unwrap()[0].value, "changed-elsewhere");
    }

    #[test]
    fn failure_mid_batch_rolls_back_user_changes() {
        let e = env();
        let store = MemoryStore::new(vec![RegValue::new("A", "1", RegKind::Sz)], vec![]);
        store
            .fail_on
            .lock()
            .unwrap()
            .insert((WinScope::User, "C".into()), 5);
        let wsl = no_wsl();
        let mut cs = ChangeSet::new();
        cs.upsert(EnvId::Windows, WriteTarget::WinUser, "A", set("2"), orig("1"), "");
        cs.upsert(EnvId::Windows, WriteTarget::WinUser, "B", set("new"), None, "");
        cs.upsert(EnvId::Windows, WriteTarget::WinUser, "C", set("x"), None, "");
        let deps = ApplyDeps {
            win: &store,
            elevator: None,
            wsl: &wsl,
            backups: &e.backups,
            journal: &e.journal,
            app_version: "t",
            retention: Default::default(),
        };
        let r = apply(&cs, &BTreeMap::new(), &deps);
        assert!(!r.ok);
        assert!(!r.needs_manual_recovery);
        let user = store.read(WinScope::User).unwrap();
        assert_eq!(user.len(), 1);
        assert_eq!(user[0].value, "1");
        assert!(e.journal.pending().is_none());
    }

    #[test]
    fn cancelled_elevation_rolls_back_user_and_wsl() {
        let e = env();
        let mut store = MemoryStore::new(vec![], vec![]);
        store.system_writable = false;
        let elevator = FakeElevator {
            store: MemoryStore::new(vec![], vec![]),
            cancel: true,
        };
        let wsl = no_wsl();
        let profile = "export X=1\n";
        wsl.files.lock().unwrap().insert(
            ("U".into(), "/home/u/.profile".into()),
            profile.as_bytes().to_vec(),
        );
        let mut states = BTreeMap::new();
        states.insert("U".to_string(), wsl_state("U", profile));
        let mut cs = ChangeSet::new();
        cs.upsert(EnvId::Windows, WriteTarget::WinUser, "U1", set("1"), None, "");
        cs.upsert(EnvId::Windows, WriteTarget::WinSystem, "S1", set("1"), None, "");
        cs.upsert(
            EnvId::Wsl("U".into()),
            managed_target(profile),
            "NEWVAR",
            set("$HOME/x"),
            None,
            "",
        );
        let deps = ApplyDeps {
            win: &store,
            elevator: Some(&elevator),
            wsl: &wsl,
            backups: &e.backups,
            journal: &e.journal,
            app_version: "t",
            retention: Default::default(),
        };
        let r = apply(&cs, &states, &deps);
        assert!(!r.ok && r.cancelled, "{:?}", r);
        assert!(
            store.read(WinScope::User).unwrap().is_empty(),
            "user change rolled back"
        );
        assert_eq!(
            wsl.files.lock().unwrap()[&("U".to_string(), "/home/u/.profile".to_string())],
            profile.as_bytes()
        );
        assert!(r.items.iter().any(|i| i.status == ItemStatus::RolledBack));
    }

    fn managed_target(content: &str) -> WriteTarget {
        WriteTarget::WslFile {
            path: "/home/u/.profile".into(),
            syntax: FileSyntax::Shell,
            system: false,
            existing: None,
            base_sha256: sha256_hex(content.as_bytes()),
        }
    }

    fn wsl_state(distro: &str, profile: &str) -> WslState {
        let mut f = envcore::model::WslFile {
            path: "/home/u/.profile".into(),
            syntax: FileSyntax::Shell,
            system: false,
            exists: true,
            readable: true,
            content: profile.into(),
            sha256: sha256_hex(profile.as_bytes()),
            parsed: Default::default(),
        };
        f.parsed = shellcfg::parse(f.syntax, &f.content);
        WslState {
            distro: distro.into(),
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
        }
    }

    #[test]
    fn wsl_edits_in_place_and_managed_block() {
        let e = env();
        let store = MemoryStore::new(vec![], vec![]);
        let wsl = no_wsl();
        let profile = "# keep me\nexport JAVA_HOME=/opt/jdk17 # comment\n";
        wsl.files.lock().unwrap().insert(
            ("U".into(), "/home/u/.profile".into()),
            profile.as_bytes().to_vec(),
        );
        let state = wsl_state("U", profile);
        let def = state.files[0].parsed.defs[0].clone();
        let mut states = BTreeMap::new();
        states.insert("U".to_string(), state);
        let existing = WriteTarget::WslFile {
            path: "/home/u/.profile".into(),
            syntax: FileSyntax::Shell,
            system: false,
            existing: Some(DefRef {
                line: def.line,
                stmt_start: def.stmt.start,
                raw_value: def.raw_value.clone(),
            }),
            base_sha256: sha256_hex(profile.as_bytes()),
        };
        let mut cs = ChangeSet::new();
        cs.upsert(
            EnvId::Wsl("U".into()),
            existing,
            "JAVA_HOME",
            set("/opt/jdk21"),
            Some(Original {
                value: "/opt/jdk17".into(),
                reg_kind: None,
            }),
            "",
        );
        cs.upsert(
            EnvId::Wsl("U".into()),
            managed_target(profile),
            "M2_HOME",
            set("$HOME/.m2"),
            None,
            "",
        );
        let deps = ApplyDeps {
            win: &store,
            elevator: None,
            wsl: &wsl,
            backups: &e.backups,
            journal: &e.journal,
            app_version: "t",
            retention: Default::default(),
        };
        let r = apply(&cs, &states, &deps);
        assert!(r.ok, "{:?}", r.error);
        let out = String::from_utf8(
            wsl.files.lock().unwrap()[&("U".to_string(), "/home/u/.profile".to_string())].clone(),
        )
        .unwrap();
        assert!(
            out.starts_with("# keep me\nexport JAVA_HOME=\"/opt/jdk21\" # comment\n"),
            "{out}"
        );
        assert!(out.contains("export M2_HOME=\"$HOME/.m2\"\n# <<< OS Environment Manager <<<"));
        assert_eq!(r.wsl_changed, vec!["U".to_string()]);
    }

    #[test]
    fn wsl_conflict_when_file_changed_externally() {
        let e = env();
        let store = MemoryStore::new(vec![], vec![]);
        let wsl = no_wsl();
        let profile = "export A=1\n";
        wsl.files.lock().unwrap().insert(
            ("U".into(), "/home/u/.profile".into()),
            b"export A=1\nexport SNEAKY=1\n".to_vec(),
        );
        let mut states = BTreeMap::new();
        states.insert("U".to_string(), wsl_state("U", profile));
        let mut cs = ChangeSet::new();
        cs.upsert(
            EnvId::Wsl("U".into()),
            managed_target(profile),
            "B",
            set("2"),
            None,
            "",
        );
        let deps = ApplyDeps {
            win: &store,
            elevator: None,
            wsl: &wsl,
            backups: &e.backups,
            journal: &e.journal,
            app_version: "t",
            retention: Default::default(),
        };
        let r = apply(&cs, &states, &deps);
        assert!(!r.ok && r.conflict);
        assert!(r.backup_id.is_none());
    }

    #[test]
    fn elevated_request_is_hash_pinned() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::new(vec![], vec![]);
        let req = ElevatedRequest {
            version: 1,
            ops: vec![WinOp {
                name: "S".into(),
                set: Some(("1".into(), RegKind::Sz)),
                original: None,
            }],
        };
        let bytes = serde_json::to_vec(&req).unwrap();
        let p = dir.path().join("req.json");
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(run_elevated_request(&store, &p, "deadbeef"), 3);
        assert!(store.read(WinScope::System).unwrap().is_empty());
        assert_eq!(run_elevated_request(&store, &p, &sha256_hex(&bytes)), 0);
        assert_eq!(store.read(WinScope::System).unwrap()[0].name, "S");
        let resp: ElevatedResponse = crate::storage::read_json(&response_path(&p)).unwrap().unwrap();
        assert!(resp.ok);
        // Invalid names are rejected even with a valid hash.
        let bad = ElevatedRequest {
            version: 1,
            ops: vec![WinOp {
                name: "A=B".into(),
                set: Some(("1".into(), RegKind::Sz)),
                original: None,
            }],
        };
        let bytes = serde_json::to_vec(&bad).unwrap();
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(run_elevated_request(&store, &p, &sha256_hex(&bytes)), 1);
    }
}
