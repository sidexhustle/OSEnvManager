//! Safe wrapper around the Win32 registry API (only what the application needs).

use crate::util::{SysError, SysResult, from_reg_bytes, from_wide, to_wide};
use envcore::winenv::{RegKind, RegValue};
use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS,
};
use windows_sys::Win32::System::Registry::*;

/// Registry root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

impl Hive {
    fn handle(self) -> HKEY {
        match self {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Hive::CurrentUser => "HKCU",
            Hive::LocalMachine => "HKLM",
        }
    }
}

/// A value as stored in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawValue {
    pub name: String,
    pub kind: u32,
    pub data: Vec<u8>,
}

/// An open registry key; closed on drop.
pub struct RegKey {
    hkey: HKEY,
    display: String,
}

// SAFETY: registry handles may be used from any thread.
unsafe impl Send for RegKey {}

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: `hkey` was opened by RegOpenKeyExW/RegCreateKeyExW and is closed exactly once.
        unsafe {
            RegCloseKey(self.hkey);
        }
    }
}

impl RegKey {
    /// Opens a key. Returns `Ok(None)` when the key does not exist.
    pub fn open(hive: Hive, path: &str, write: bool) -> SysResult<Option<RegKey>> {
        let display = format!(r"{}\{}", hive.short(), path);
        let wpath = to_wide(path);
        let access = if write { KEY_READ | KEY_SET_VALUE } else { KEY_READ };
        let mut hkey: HKEY = std::ptr::null_mut();
        // SAFETY: valid NUL-terminated path and out pointer.
        let rc = unsafe { RegOpenKeyExW(hive.handle(), wpath.as_ptr(), 0, access, &mut hkey) };
        match rc {
            ERROR_SUCCESS => Ok(Some(RegKey { hkey, display })),
            ERROR_FILE_NOT_FOUND => Ok(None),
            code => Err(SysError::with_code(format!("Opening {display}"), code)),
        }
    }

    /// Opens or creates a key with read/write access.
    pub fn create(hive: Hive, path: &str) -> SysResult<RegKey> {
        let display = format!(r"{}\{}", hive.short(), path);
        let wpath = to_wide(path);
        let mut hkey: HKEY = std::ptr::null_mut();
        let mut disposition = 0u32;
        // SAFETY: valid pointers; no security attributes; class is null.
        let rc = unsafe {
            RegCreateKeyExW(
                hive.handle(),
                wpath.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                &mut disposition,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(SysError::with_code(format!("Creating {display}"), rc));
        }
        Ok(RegKey { hkey, display })
    }

    pub fn display(&self) -> &str {
        &self.display
    }

    /// All values in enumeration order.
    pub fn values(&self) -> SysResult<Vec<RawValue>> {
        let mut out = Vec::new();
        let mut name_cap = 512usize;
        let mut data_cap = 4096usize;
        let mut index = 0u32;
        loop {
            let mut name = vec![0u16; name_cap];
            let mut data = vec![0u8; data_cap];
            let mut name_len = name_cap as u32;
            let mut data_len = data_cap as u32;
            let mut kind = 0u32;
            // SAFETY: buffers are sized as declared in the length arguments.
            let rc = unsafe {
                RegEnumValueW(
                    self.hkey,
                    index,
                    name.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null(),
                    &mut kind,
                    data.as_mut_ptr(),
                    &mut data_len,
                )
            };
            match rc {
                ERROR_SUCCESS => {
                    data.truncate(data_len as usize);
                    out.push(RawValue {
                        name: from_wide(&name[..name_len as usize]),
                        kind,
                        data,
                    });
                    index += 1;
                }
                ERROR_NO_MORE_ITEMS => break,
                ERROR_MORE_DATA => {
                    // Grow both buffers and retry the same index.
                    name_cap = (name_cap * 2).max(name_len as usize + 1).min(32_768);
                    data_cap = (data_cap * 2).max(data_len as usize + 2);
                    if data_cap > 64 * 1024 * 1024 {
                        return Err(SysError::new(
                            format!("Reading {}", self.display),
                            "A value is too large.",
                        ));
                    }
                }
                code => return Err(SysError::with_code(format!("Reading {}", self.display), code)),
            }
        }
        Ok(out)
    }

    /// Environment-style values (strings decoded; other types reported as `RegKind::Other`).
    pub fn env_values(&self) -> SysResult<Vec<RegValue>> {
        Ok(self
            .values()?
            .into_iter()
            .map(|v| {
                let kind = RegKind::from_raw(v.kind);
                let value = match kind {
                    RegKind::Sz | RegKind::ExpandSz => from_reg_bytes(&v.data),
                    RegKind::Other(_) => String::new(),
                };
                RegValue {
                    name: v.name,
                    value,
                    kind,
                }
            })
            .collect())
    }

    pub fn get(&self, name: &str) -> SysResult<Option<RawValue>> {
        let wname = to_wide(name);
        let mut cap = 1024usize;
        loop {
            let mut data = vec![0u8; cap];
            let mut len = cap as u32;
            let mut kind = 0u32;
            // SAFETY: buffer sized as declared.
            let rc = unsafe {
                RegQueryValueExW(
                    self.hkey,
                    wname.as_ptr(),
                    std::ptr::null(),
                    &mut kind,
                    data.as_mut_ptr(),
                    &mut len,
                )
            };
            match rc {
                ERROR_SUCCESS => {
                    data.truncate(len as usize);
                    return Ok(Some(RawValue {
                        name: name.to_string(),
                        kind,
                        data,
                    }));
                }
                ERROR_FILE_NOT_FOUND => return Ok(None),
                ERROR_MORE_DATA => cap = (len as usize).max(cap * 2),
                code => {
                    return Err(SysError::with_code(
                        format!("Reading {}\\{name}", self.display),
                        code,
                    ));
                }
            }
        }
    }

    pub fn get_string(&self, name: &str) -> SysResult<Option<String>> {
        Ok(self.get(name)?.and_then(|v| match v.kind {
            REG_SZ | REG_EXPAND_SZ => Some(from_reg_bytes(&v.data)),
            _ => None,
        }))
    }

    pub fn get_dword(&self, name: &str) -> SysResult<Option<u32>> {
        Ok(self.get(name)?.and_then(|v| {
            (v.kind == REG_DWORD && v.data.len() >= 4)
                .then(|| u32::from_le_bytes([v.data[0], v.data[1], v.data[2], v.data[3]]))
        }))
    }

    /// Writes a string value with the given type (`REG_SZ` or `REG_EXPAND_SZ`).
    pub fn set_string(&self, name: &str, value: &str, kind: RegKind) -> SysResult<()> {
        let raw_kind = match kind {
            RegKind::Sz => REG_SZ,
            RegKind::ExpandSz => REG_EXPAND_SZ,
            RegKind::Other(_) => {
                return Err(SysError::new(
                    format!("Writing {name}"),
                    "Only REG_SZ and REG_EXPAND_SZ values can be written.",
                ));
            }
        };
        let wname = to_wide(name);
        let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = (data.len() * 2) as u32;
        // SAFETY: data pointer/length describe a valid UTF-16 buffer including the terminating NUL.
        let rc = unsafe {
            RegSetValueExW(
                self.hkey,
                wname.as_ptr(),
                0,
                raw_kind,
                data.as_ptr().cast(),
                bytes,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(SysError::with_code(
                format!("Writing {}\\{name}", self.display),
                rc,
            ));
        }
        Ok(())
    }

    /// Writes raw bytes (used to restore values exactly).
    pub fn set_raw(&self, name: &str, kind: u32, data: &[u8]) -> SysResult<()> {
        let wname = to_wide(name);
        // SAFETY: pointer/length describe `data`.
        let rc = unsafe {
            RegSetValueExW(
                self.hkey,
                wname.as_ptr(),
                0,
                kind,
                data.as_ptr(),
                data.len() as u32,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(SysError::with_code(
                format!("Writing {}\\{name}", self.display),
                rc,
            ));
        }
        Ok(())
    }

    /// Deletes a value. Returns `false` when it did not exist.
    pub fn delete_value(&self, name: &str) -> SysResult<bool> {
        let wname = to_wide(name);
        // SAFETY: valid key handle and NUL-terminated name.
        let rc = unsafe { RegDeleteValueW(self.hkey, wname.as_ptr()) };
        match rc {
            ERROR_SUCCESS => Ok(true),
            ERROR_FILE_NOT_FOUND => Ok(false),
            code => Err(SysError::with_code(
                format!("Deleting {}\\{name}", self.display),
                code,
            )),
        }
    }

    pub fn flush(&self) {
        // SAFETY: valid key handle.
        unsafe {
            RegFlushKey(self.hkey);
        }
    }

    /// Names of the direct subkeys.
    pub fn subkeys(&self) -> SysResult<Vec<String>> {
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name = vec![0u16; 512];
            let mut len = name.len() as u32;
            // SAFETY: buffer sized as declared.
            let rc = unsafe {
                RegEnumKeyExW(
                    self.hkey,
                    index,
                    name.as_mut_ptr(),
                    &mut len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            match rc {
                ERROR_SUCCESS => {
                    out.push(from_wide(&name[..len as usize]));
                    index += 1;
                }
                ERROR_NO_MORE_ITEMS => break,
                code => return Err(SysError::with_code(format!("Listing {}", self.display), code)),
            }
        }
        Ok(out)
    }
}

/// Deletes a key and everything below it. Missing keys are not an error.
pub fn delete_tree(hive: Hive, path: &str) -> SysResult<()> {
    let wpath = to_wide(path);
    // SAFETY: valid root handle and NUL-terminated subkey path.
    let rc = unsafe { RegDeleteTreeW(hive.handle(), wpath.as_ptr()) };
    match rc {
        ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => {
            // RegDeleteTreeW leaves the key itself; remove it too.
            // SAFETY: as above.
            let rc2 = unsafe { RegDeleteKeyW(hive.handle(), wpath.as_ptr()) };
            match rc2 {
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
                code => Err(SysError::with_code(
                    format!(r"Deleting {}\{path}", hive.short()),
                    code,
                )),
            }
        }
        code => Err(SysError::with_code(
            format!(r"Deleting {}\{path}", hive.short()),
            code,
        )),
    }
}
