//! Application data locations, atomic file writes, the encrypted backup store and the apply journal.

use crate::util::{SysError, SysResult};
use envcore::backup::{BackupMeta, BackupPayload, RetentionPolicy, select_for_pruning};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

/// Where the application keeps its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub root: PathBuf,
    pub portable: bool,
}

pub const PORTABLE_MARKER: &str = "OSEnvManager.portable";

impl AppPaths {
    /// `%LOCALAPPDATA%\OSEnvManager`, or `<exe dir>\data` when `OSEnvManager.portable` sits next to the exe.
    pub fn resolve() -> Self {
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
            && dir.join(PORTABLE_MARKER).exists()
        {
            return Self {
                root: dir.join("data"),
                portable: true,
            };
        }
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(std::env::temp_dir);
        Self {
            root: base.join("OSEnvManager"),
            portable: false,
        }
    }

    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            portable: false,
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn profiles_file(&self) -> PathBuf {
        self.root.join("profiles.json")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn elevation_dir(&self) -> PathBuf {
        self.root.join("elevation")
    }

    pub fn journal_file(&self) -> PathBuf {
        self.root.join("apply-journal.json")
    }

    pub fn ensure(&self) -> SysResult<()> {
        for d in [
            self.root.clone(),
            self.backups_dir(),
            self.logs_dir(),
            self.elevation_dir(),
        ] {
            std::fs::create_dir_all(&d)
                .map_err(|e| SysError::new(format!("Creating {}", d.display()), e.to_string()))?;
        }
        Ok(())
    }
}

/// Writes a file atomically: temporary file in the same directory, flushed, then renamed over the target.
pub fn atomic_write(path: &Path, data: &[u8]) -> SysResult<()> {
    use std::io::Write;
    let dir = path
        .parent()
        .ok_or_else(|| SysError::new("Saving a file", "Invalid path."))?;
    std::fs::create_dir_all(dir)
        .map_err(|e| SysError::new(format!("Creating {}", dir.display()), e.to_string()))?;
    let tmp = dir.join(format!(
        ".{}.tmp{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id()
    ));
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(SysError::new(format!("Saving {}", path.display()), e.to_string()));
    }
    Ok(())
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> SysResult<Option<T>> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|e| {
            SysError::new(
                format!("Reading {}", path.display()),
                format!("The file is not valid: {e}"),
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(SysError::new(
            format!("Reading {}", path.display()),
            e.to_string(),
        )),
    }
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> SysResult<()> {
    let data =
        serde_json::to_vec_pretty(value).map_err(|e| SysError::new("Serialising data", e.to_string()))?;
    atomic_write(path, &data)
}

/// Encryption used for data at rest.
pub trait Protector: Send + Sync {
    /// One-byte identifier stored in the file header.
    fn id(&self) -> u8;
    fn protect(&self, data: &[u8]) -> SysResult<Vec<u8>>;
    fn unprotect(&self, data: &[u8]) -> SysResult<Vec<u8>>;
}

/// Windows DPAPI (current user).
#[cfg(windows)]
pub struct DpapiProtector;

#[cfg(windows)]
impl Protector for DpapiProtector {
    fn id(&self) -> u8 {
        1
    }

    fn protect(&self, data: &[u8]) -> SysResult<Vec<u8>> {
        crate::win::misc::dpapi_protect(data)
    }

    fn unprotect(&self, data: &[u8]) -> SysResult<Vec<u8>> {
        crate::win::misc::dpapi_unprotect(data)
    }
}

/// Test-only protector (XOR obfuscation, *not* encryption). Never used by the application binary.
#[doc(hidden)]
pub struct TestProtector;

impl Protector for TestProtector {
    fn id(&self) -> u8 {
        0xEE
    }

    fn protect(&self, data: &[u8]) -> SysResult<Vec<u8>> {
        Ok(data.iter().map(|b| b ^ 0x5A).collect())
    }

    fn unprotect(&self, data: &[u8]) -> SysResult<Vec<u8>> {
        Ok(data.iter().map(|b| b ^ 0x5A).collect())
    }
}

/// The protector used by the application: DPAPI on Windows.
pub fn default_protector() -> Box<dyn Protector> {
    #[cfg(windows)]
    {
        Box::new(DpapiProtector)
    }
    #[cfg(not(windows))]
    {
        Box::new(TestProtector)
    }
}

const BACKUP_MAGIC: &[u8] = b"OEMBAK1\n";

/// Encrypted backups on disk: `<id>.oembak` (header + protected JSON) and `<id>.meta.json` (no values).
pub struct BackupStore {
    dir: PathBuf,
    protector: Box<dyn Protector>,
}

impl BackupStore {
    pub fn new(dir: PathBuf, protector: Box<dyn Protector>) -> Self {
        Self { dir, protector }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn valid_id(id: &str) -> bool {
        !id.is_empty() && id.len() < 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }

    fn data_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.oembak"))
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.meta.json"))
    }

    /// Stores a backup and returns its metadata.
    pub fn save(&self, payload: &BackupPayload) -> SysResult<BackupMeta> {
        if !Self::valid_id(&payload.id) {
            return Err(SysError::new("Creating a backup", "Invalid backup id."));
        }
        let json =
            serde_json::to_vec(payload).map_err(|e| SysError::new("Creating a backup", e.to_string()))?;
        let blob = self.protector.protect(&json)?;
        let mut file = Vec::with_capacity(blob.len() + 16);
        file.extend_from_slice(BACKUP_MAGIC);
        file.push(self.protector.id());
        file.extend_from_slice(&blob);
        atomic_write(&self.data_path(&payload.id), &file)?;
        let meta = payload.meta(file.len() as u64);
        write_json(&self.meta_path(&payload.id), &meta)?;
        Ok(meta)
    }

    /// Metadata of all backups, newest first.
    pub fn list(&self) -> Vec<BackupMeta> {
        let mut out: Vec<BackupMeta> = Vec::new();
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return out;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".meta.json"))
                && let Ok(Some(m)) = read_json::<BackupMeta>(&p)
                && self.data_path(&m.id).exists()
            {
                out.push(m);
            }
        }
        out.sort_by(|a, b| b.created_utc.cmp(&a.created_utc).then_with(|| b.id.cmp(&a.id)));
        out
    }

    pub fn load(&self, id: &str) -> SysResult<BackupPayload> {
        if !Self::valid_id(id) {
            return Err(SysError::new("Opening a backup", "Invalid backup id."));
        }
        let data = std::fs::read(self.data_path(id))
            .map_err(|e| SysError::new("Opening a backup", e.to_string()))?;
        if !data.starts_with(BACKUP_MAGIC) || data.len() < BACKUP_MAGIC.len() + 1 {
            return Err(SysError::new(
                "Opening a backup",
                "The file is not an OS Environment Manager backup.",
            ));
        }
        let pid = data[BACKUP_MAGIC.len()];
        if pid != self.protector.id() {
            return Err(SysError::new(
                "Opening a backup",
                "The backup was protected with a different method.",
            ));
        }
        let json = self.protector.unprotect(&data[BACKUP_MAGIC.len() + 1..])?;
        serde_json::from_slice(&json)
            .map_err(|e| SysError::new("Opening a backup", format!("The backup is damaged: {e}")))
    }

    pub fn delete(&self, id: &str) -> SysResult<()> {
        if !Self::valid_id(id) {
            return Err(SysError::new("Deleting a backup", "Invalid backup id."));
        }
        for p in [self.data_path(id), self.meta_path(id)] {
            if let Err(e) = std::fs::remove_file(&p)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(SysError::new("Deleting a backup", e.to_string()));
            }
        }
        Ok(())
    }

    pub fn update_meta(&self, id: &str, f: impl FnOnce(&mut BackupMeta)) -> SysResult<()> {
        let path = self.meta_path(id);
        let mut m: BackupMeta =
            read_json(&path)?.ok_or_else(|| SysError::new("Updating a backup", "Backup not found."))?;
        f(&mut m);
        write_json(&path, &m)
    }

    /// Deletes backups according to the retention policy; returns the deleted ids.
    pub fn prune(&self, policy: &RetentionPolicy, now_unix: i64) -> Vec<String> {
        let ids = select_for_pruning(&self.list(), policy, now_unix);
        ids.into_iter().filter(|id| self.delete(id).is_ok()).collect()
    }
}

/// Journal written while changes are being applied; a leftover journal means an apply was interrupted.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JournalEntry {
    pub started_utc: String,
    pub backup_id: String,
    /// Names of the variables/files being changed (no values).
    pub items: Vec<String>,
    pub app_version: String,
}

pub struct Journal {
    path: PathBuf,
}

impl Journal {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn begin(&self, e: &JournalEntry) -> SysResult<()> {
        write_json(&self.path, e)
    }

    pub fn finish(&self) -> SysResult<()> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(SysError::new("Completing the apply journal", e.to_string())),
        }
    }

    /// An interrupted apply, if any.
    pub fn pending(&self) -> Option<JournalEntry> {
        read_json(&self.path).ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use envcore::backup::{BackupReason, FORMAT_VERSION, WindowsBackup};
    use envcore::winenv::{RegKind, RegValue};

    fn payload(id: &str, created: &str) -> BackupPayload {
        BackupPayload {
            format: FORMAT_VERSION,
            id: id.into(),
            created_utc: created.into(),
            reason: BackupReason::BeforeApply,
            label: "test".into(),
            app_version: "1.0.0".into(),
            windows: Some(WindowsBackup {
                user: vec![RegValue::new("SECRET_TOKEN", "s3cr3t-value", RegKind::Sz)],
                system: None,
            }),
            wsl: vec![],
        }
    }

    #[test]
    fn backup_store_round_trip_and_values_not_in_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let store = BackupStore::new(dir.path().to_path_buf(), Box::new(TestProtector));
        let p = payload("20261201T000000Z-aaaaaa", "2026-12-01T00:00:00Z");
        store.save(&p).unwrap();
        store
            .save(&payload("20261202T000000Z-bbbbbb", "2026-12-02T00:00:00Z"))
            .unwrap();
        let list = store.list();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "20261202T000000Z-bbbbbb", "newest first");
        assert_eq!(store.load(&p.id).unwrap(), p);
        for e in std::fs::read_dir(dir.path()).unwrap().flatten() {
            let bytes = std::fs::read(e.path()).unwrap();
            assert!(
                !String::from_utf8_lossy(&bytes).contains("s3cr3t-value"),
                "{:?}",
                e.path()
            );
        }
        store.update_meta(&p.id, |m| m.pinned = true).unwrap();
        assert!(store.list().iter().any(|m| m.pinned));
        store.delete(&p.id).unwrap();
        assert_eq!(store.list().len(), 1);
        assert!(store.load("../evil").is_err());
    }

    #[test]
    fn journal_lifecycle() {
        let dir = tempfile::tempdir().unwrap();
        let j = Journal::new(dir.path().join("j.json"));
        assert!(j.pending().is_none());
        let e = JournalEntry {
            started_utc: "x".into(),
            backup_id: "b".into(),
            items: vec!["A".into()],
            app_version: "1".into(),
        };
        j.begin(&e).unwrap();
        assert_eq!(j.pending(), Some(e));
        j.finish().unwrap();
        assert!(j.pending().is_none());
    }

    #[test]
    fn atomic_write_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.json");
        atomic_write(&p, b"1").unwrap();
        atomic_write(&p, b"2").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"2");
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            1,
            "no temp files left behind"
        );
    }
}
