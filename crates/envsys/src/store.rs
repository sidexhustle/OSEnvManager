//! Abstractions over persistent stores so that the apply engine can be tested without touching the real
//! Windows registry or WSL files.

use crate::util::{SysError, SysResult};
use envcore::winenv::{RegKind, RegValue};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WinScope {
    User,
    System,
}

impl WinScope {
    pub fn label(self) -> &'static str {
        match self {
            WinScope::User => "user",
            WinScope::System => "system",
        }
    }
}

/// Read/write access to Windows user and system variables.
pub trait WinEnvStore: Send + Sync {
    fn read(&self, scope: WinScope) -> SysResult<Vec<RegValue>>;
    fn write(&self, scope: WinScope, name: &str, value: &str, kind: RegKind) -> SysResult<()>;
    fn delete(&self, scope: WinScope, name: &str) -> SysResult<()>;
    /// Whether system-scope writes can be done by this process (elevated, or a test store).
    fn can_write_system_directly(&self) -> bool;
}

/// In-memory store with failure injection, used by tests.
#[derive(Debug, Default)]
pub struct MemoryStore {
    pub user: Mutex<Vec<RegValue>>,
    pub system: Mutex<Vec<RegValue>>,
    /// Fail the next write/delete of these `(scope, NAME)` pairs (upper-case names).
    pub fail_on: Mutex<BTreeMap<(WinScope, String), u32>>,
    pub system_writable: bool,
}

impl MemoryStore {
    pub fn new(user: Vec<RegValue>, system: Vec<RegValue>) -> Self {
        Self {
            user: Mutex::new(user),
            system: Mutex::new(system),
            fail_on: Mutex::new(BTreeMap::new()),
            system_writable: true,
        }
    }

    fn list(&self, scope: WinScope) -> &Mutex<Vec<RegValue>> {
        match scope {
            WinScope::User => &self.user,
            WinScope::System => &self.system,
        }
    }

    fn check_fail(&self, scope: WinScope, name: &str) -> SysResult<()> {
        let mut f = self.fail_on.lock().unwrap();
        if let Some(code) = f.remove(&(scope, name.to_uppercase())) {
            return Err(SysError::with_code(format!("Writing {name}"), code));
        }
        Ok(())
    }
}

impl WinEnvStore for MemoryStore {
    fn read(&self, scope: WinScope) -> SysResult<Vec<RegValue>> {
        Ok(self.list(scope).lock().unwrap().clone())
    }

    fn write(&self, scope: WinScope, name: &str, value: &str, kind: RegKind) -> SysResult<()> {
        self.check_fail(scope, name)?;
        let mut l = self.list(scope).lock().unwrap();
        match l.iter_mut().find(|v| v.name.eq_ignore_ascii_case(name)) {
            Some(v) => {
                v.value = value.to_string();
                v.kind = kind;
            }
            None => l.push(RegValue::new(name, value, kind)),
        }
        Ok(())
    }

    fn delete(&self, scope: WinScope, name: &str) -> SysResult<()> {
        self.check_fail(scope, name)?;
        self.list(scope)
            .lock()
            .unwrap()
            .retain(|v| !v.name.eq_ignore_ascii_case(name));
        Ok(())
    }

    fn can_write_system_directly(&self) -> bool {
        self.system_writable
    }
}
