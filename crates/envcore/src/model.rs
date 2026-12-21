//! Loaded environment state for Windows and WSL distributions.

use crate::envmap::{EnvMap, Flavor};
use crate::shellcfg::{FileSyntax, ParsedFile};
use crate::winenv::RegValue;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Identifies an environment the user can look at.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvId {
    Windows,
    Wsl(String),
}

impl EnvId {
    pub fn flavor(&self) -> Flavor {
        match self {
            EnvId::Windows => Flavor::Windows,
            EnvId::Wsl(_) => Flavor::Posix,
        }
    }

    pub fn label(&self) -> String {
        match self {
            EnvId::Windows => "Windows".to_string(),
            EnvId::Wsl(d) => format!("WSL: {d}"),
        }
    }

    pub fn distro(&self) -> Option<&str> {
        match self {
            EnvId::Wsl(d) => Some(d),
            EnvId::Windows => None,
        }
    }
}

/// Where a definition lives / what kind of value a row represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// HKCU\Environment
    WinUser,
    /// HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment
    WinSystem,
    /// HKCU\Volatile Environment (generated at logon, read-only)
    WinVolatile,
    /// Provided by Windows for every process without a registry definition (USERPROFILE, SystemRoot …)
    WinDefault,
    /// Present only in this application's process environment (inherited from its parent)
    WinProcess,
    /// A file in the user's home directory
    WslUser,
    /// A system file (/etc/…)
    WslSystem,
    /// Present in the WSL environment without a recognised definition
    WslRuntime,
}

impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Scope::WinUser => "User",
            Scope::WinSystem => "System",
            Scope::WinVolatile => "Session",
            Scope::WinDefault => "Windows",
            Scope::WinProcess => "Process",
            Scope::WslUser => "User",
            Scope::WslSystem => "System",
            Scope::WslRuntime => "Runtime",
        }
    }

    pub fn is_persistent(self) -> bool {
        matches!(
            self,
            Scope::WinUser | Scope::WinSystem | Scope::WslUser | Scope::WslSystem
        )
    }

    pub fn is_user(self) -> bool {
        matches!(self, Scope::WinUser | Scope::WslUser)
    }

    pub fn is_system(self) -> bool {
        matches!(self, Scope::WinSystem | Scope::WslSystem)
    }
}

pub const HKCU_ENV: &str = r"HKCU\Environment";
pub const HKLM_ENV: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
pub const HKCU_VOLATILE: &str = r"HKCU\Volatile Environment";

/// Snapshot of the Windows environment configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsState {
    pub user: Vec<RegValue>,
    pub system: Vec<RegValue>,
    pub volatile: Vec<RegValue>,
    /// Environment a new process receives (CreateEnvironmentBlock with the current registry).
    pub fresh: EnvMap,
    /// Environment this application inherited when it started.
    pub process: EnvMap,
    /// The application runs elevated and can write system variables directly.
    pub elevated: bool,
}

impl WindowsState {
    pub fn empty() -> Self {
        Self {
            user: Vec::new(),
            system: Vec::new(),
            volatile: Vec::new(),
            fresh: EnvMap::new(Flavor::Windows),
            process: EnvMap::new(Flavor::Windows),
            elevated: false,
        }
    }

    pub fn user_value(&self, name: &str) -> Option<&RegValue> {
        self.user
            .iter()
            .find(|v| Flavor::Windows.names_equal(&v.name, name))
    }

    pub fn system_value(&self, name: &str) -> Option<&RegValue> {
        self.system
            .iter()
            .find(|v| Flavor::Windows.names_equal(&v.name, name))
    }
}

/// One start-up file read from a WSL distribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WslFile {
    pub path: String,
    pub syntax: FileSyntax,
    pub system: bool,
    pub exists: bool,
    pub readable: bool,
    pub content: String,
    pub sha256: String,
    #[serde(skip)]
    pub parsed: ParsedFile,
}

impl WslFile {
    pub fn display_path(&self, home: &str) -> String {
        match self.path.strip_prefix(home) {
            Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
                format!("~{rest}")
            }
            _ => self.path.clone(),
        }
    }
}

/// Snapshot of one WSL distribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WslState {
    pub distro: String,
    pub user: String,
    pub home: String,
    pub shell: String,
    pub files: Vec<WslFile>,
    /// Environment provided by WSL before any start-up file runs (`wsl --exec env`).
    pub base_env: EnvMap,
    /// Environment of a login + interactive shell (what a new terminal gets).
    pub effective_env: EnvMap,
    /// User file that receives new variables (`None` when the shell is unsupported for writing, e.g. fish).
    pub managed_target: Option<String>,
    /// Existence of directories referenced by the effective PATH.
    pub dir_exists: BTreeMap<String, bool>,
    /// `[interop] appendWindowsPath` from /etc/wsl.conf (default true).
    pub append_windows_path: bool,
    /// Problems while loading (e.g. the shell printed errors); shown to the user.
    pub warnings: Vec<String>,
}

impl WslState {
    pub fn file(&self, path: &str) -> Option<&WslFile> {
        self.files.iter().find(|f| f.path == path)
    }

    pub fn display_path(&self, path: &str) -> String {
        match path.strip_prefix(&self.home) {
            Some(rest) if !self.home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
                format!("~{rest}")
            }
            _ => path.to_string(),
        }
    }

    /// Re-parses every file (after deserialisation or edits).
    pub fn reparse(&mut self) {
        for f in &mut self.files {
            f.parsed = crate::shellcfg::parse(f.syntax, &f.content);
        }
    }
}

/// Run state of a WSL distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistroState {
    Running,
    Stopped,
    Unknown,
}

/// A WSL distribution as listed without starting it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistroInfo {
    pub name: String,
    pub state: DistroState,
    pub version: u32,
    pub is_default: bool,
}
