//! Windows environment variables: where they live, how to read the effective environment, and how to write.

use super::registry::{Hive, RegKey};
use crate::store::{WinEnvStore, WinScope};
use crate::util::{SysError, SysResult, to_wide};
use envcore::envmap::{EnvMap, Flavor};
use envcore::model::WindowsState;
use envcore::winenv::{RegKind, RegValue};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_DUPLICATE, TOKEN_ELEVATION, TOKEN_IMPERSONATE, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};

pub const USER_ENV_PATH: &str = "Environment";
pub const SYSTEM_ENV_PATH: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
pub const VOLATILE_ENV_PATH: &str = "Volatile Environment";
/// Root under which tests create throw-away keys (never the real environment).
pub const TEST_ROOT: &str = r"Software\OSEnvManagerTests";

/// Locations of the three environment keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvKeys {
    pub user: (Hive, String),
    pub system: (Hive, String),
    pub volatile: (Hive, String),
    /// True for the real Windows locations (enables the fresh-environment query and broadcasts).
    pub real: bool,
}

impl EnvKeys {
    pub fn real() -> Self {
        Self {
            user: (Hive::CurrentUser, USER_ENV_PATH.into()),
            system: (Hive::LocalMachine, SYSTEM_ENV_PATH.into()),
            volatile: (Hive::CurrentUser, VOLATILE_ENV_PATH.into()),
            real: true,
        }
    }

    /// Throw-away locations under `HKCU\Software\OSEnvManagerTests\<id>` (no administrator rights needed).
    pub fn test(id: &str) -> Self {
        let base = format!(r"{TEST_ROOT}\{id}");
        Self {
            user: (Hive::CurrentUser, format!(r"{base}\User")),
            system: (Hive::CurrentUser, format!(r"{base}\System")),
            volatile: (Hive::CurrentUser, format!(r"{base}\Volatile")),
            real: false,
        }
    }

    pub fn scope_key(&self, scope: WinScope) -> &(Hive, String) {
        match scope {
            WinScope::User => &self.user,
            WinScope::System => &self.system,
        }
    }
}

/// Registry-backed store for user and system variables.
#[derive(Debug, Clone)]
pub struct RegistryStore {
    pub keys: EnvKeys,
}

impl RegistryStore {
    pub fn new(keys: EnvKeys) -> Self {
        Self { keys }
    }

    fn open_for_write(&self, scope: WinScope) -> SysResult<RegKey> {
        let (hive, path) = self.keys.scope_key(scope);
        match RegKey::open(*hive, path, true)? {
            Some(k) => Ok(k),
            None if scope == WinScope::User || !self.keys.real => RegKey::create(*hive, path),
            None => Err(SysError::new(
                "Opening the system environment key",
                "The key does not exist.",
            )),
        }
    }
}

impl WinEnvStore for RegistryStore {
    fn read(&self, scope: WinScope) -> SysResult<Vec<RegValue>> {
        let (hive, path) = self.keys.scope_key(scope);
        match RegKey::open(*hive, path, false)? {
            Some(k) => k.env_values(),
            None => Ok(Vec::new()),
        }
    }

    fn write(&self, scope: WinScope, name: &str, value: &str, kind: RegKind) -> SysResult<()> {
        let key = self.open_for_write(scope)?;
        key.set_string(name, value, kind)?;
        key.flush();
        Ok(())
    }

    fn delete(&self, scope: WinScope, name: &str) -> SysResult<()> {
        let key = self.open_for_write(scope)?;
        key.delete_value(name)?;
        key.flush();
        Ok(())
    }

    fn can_write_system_directly(&self) -> bool {
        !self.keys.real || is_elevated()
    }
}

/// Reads `HKCU\Volatile Environment` including its per-session subkeys.
pub fn read_volatile(keys: &EnvKeys) -> SysResult<Vec<RegValue>> {
    let (hive, path) = &keys.volatile;
    let Some(key) = RegKey::open(*hive, path, false)? else {
        return Ok(Vec::new());
    };
    let mut values = key.env_values()?;
    for sub in key.subkeys()? {
        if let Some(sk) = RegKey::open(*hive, &format!(r"{path}\{sub}"), false)? {
            values.extend(sk.env_values()?);
        }
    }
    Ok(values)
}

/// True when the current process token is elevated.
pub fn is_elevated() -> bool {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: querying our own process token; the handle is closed below.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Parses a Windows environment block (`NAME=VALUE\0...\0\0`).
fn parse_env_block(ptr: *const u16) -> EnvMap {
    let mut map = EnvMap::new(Flavor::Windows);
    if ptr.is_null() {
        return map;
    }
    let mut offset = 0usize;
    loop {
        // SAFETY: the block is a sequence of NUL-terminated strings ending with an empty string; we only read
        // until the terminating NUL of each entry.
        let len = unsafe {
            let mut l = 0usize;
            while *ptr.add(offset + l) != 0 {
                l += 1;
            }
            l
        };
        if len == 0 {
            break;
        }
        // SAFETY: `len` units were just verified readable.
        let entry = unsafe { std::slice::from_raw_parts(ptr.add(offset), len) };
        let s = String::from_utf16_lossy(entry);
        // Names may start with '=' (per-drive current directories); search for '=' after the first char.
        if let Some(eq) = s.char_indices().skip(1).find(|(_, c)| *c == '=').map(|(i, _)| i) {
            map.set(&s[..eq], &s[eq + 1..]);
        }
        offset += len + 1;
    }
    map
}

/// The environment a newly started process receives from the current registry (`CreateEnvironmentBlock`).
pub fn fresh_environment() -> SysResult<EnvMap> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: standard token query; block destroyed and handle closed below.
    unsafe {
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_IMPERSONATE,
            &mut token,
        ) == 0
        {
            return Err(SysError::with_code(
                "Opening the process token",
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32,
            ));
        }
        let mut block: *mut core::ffi::c_void = std::ptr::null_mut();
        let ok = CreateEnvironmentBlock(&mut block, token, 0);
        CloseHandle(token);
        if ok == 0 {
            return Err(SysError::with_code(
                "Building the environment for new processes",
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32,
            ));
        }
        let map = parse_env_block(block as *const u16);
        DestroyEnvironmentBlock(block);
        Ok(map)
    }
}

/// This process's environment.
pub fn process_environment() -> EnvMap {
    let mut map = EnvMap::new(Flavor::Windows);
    for (k, v) in std::env::vars_os() {
        map.set(k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned());
    }
    map
}

/// Loads the complete Windows state for the given key locations.
pub fn load_state(keys: &EnvKeys) -> SysResult<WindowsState> {
    let store = RegistryStore::new(keys.clone());
    let user = store.read(WinScope::User)?;
    let system = store.read(WinScope::System)?;
    let volatile = read_volatile(keys)?;
    let fresh = if keys.real {
        fresh_environment()?
    } else {
        // Test keys: simulate the fresh environment from the test values plus this process's defaults.
        let base = envcore::winenv::derive_base(&process_environment(), &system, &volatile, &user);
        envcore::winenv::simulate_fresh_env(&base, &system, &volatile, &user)
    };
    Ok(WindowsState {
        user,
        system,
        volatile,
        fresh,
        process: process_environment(),
        elevated: is_elevated(),
    })
}

/// Notifies running applications (Explorer in particular) that the environment changed, so that programs
/// started afterwards from them receive the new values. Uses a timeout so hung windows cannot block us.
pub fn broadcast_environment_change() -> SysResult<()> {
    let param = to_wide("Environment");
    let mut result = 0usize;
    // SAFETY: lParam points to a NUL-terminated string that outlives the call.
    let rc = unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            param.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            5000,
            &mut result,
        )
    };
    if rc == 0 {
        return Err(SysError::with_code(
            "Notifying applications about the change",
            std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32,
        ));
    }
    Ok(())
}
