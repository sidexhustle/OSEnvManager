//! Smaller Windows integrations: DPAPI, elevation, file versions, clipboard, shell, theme, consoles.

use crate::util::{SysError, SysResult, from_wide, quote_windows_arg, to_wide};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HWND, LocalFree};
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FindClose, FindFirstFileW, GetFileAttributesW, GetFileVersionInfoSizeW,
    GetFileVersionInfoW, INVALID_FILE_ATTRIBUTES, VS_FIXEDFILEINFO, VerQueryValueW, WIN32_FIND_DATAW,
};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

fn last_error() -> u32 {
    // SAFETY: trivial FFI call.
    unsafe { GetLastError() }
}

const DPAPI_ENTROPY: &[u8] = b"OSEnvManager.v1";

/// Encrypts data for the current Windows user (DPAPI).
pub fn dpapi_protect(data: &[u8]) -> SysResult<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let entropy = CRYPT_INTEGER_BLOB {
        cbData: DPAPI_ENTROPY.len() as u32,
        pbData: DPAPI_ENTROPY.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let desc = to_wide("OS Environment Manager");
    // SAFETY: input blobs point to live buffers; output is freed with LocalFree.
    unsafe {
        if CryptProtectData(
            &input,
            desc.as_ptr(),
            &entropy,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        ) == 0
        {
            return Err(SysError::with_code("Encrypting data", last_error()));
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(v)
    }
}

/// Decrypts DPAPI data produced by [`dpapi_protect`] for the same user.
pub fn dpapi_unprotect(data: &[u8]) -> SysResult<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let entropy = CRYPT_INTEGER_BLOB {
        cbData: DPAPI_ENTROPY.len() as u32,
        pbData: DPAPI_ENTROPY.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // SAFETY: as above.
    unsafe {
        if CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            &entropy,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        ) == 0
        {
            return Err(SysError::with_code(
                "Decrypting data (it may belong to another Windows user or computer)",
                last_error(),
            ));
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(v)
    }
}

/// Starts `exe` elevated ("Run as administrator") with the given arguments and waits for it to exit.
/// Returns the exit code. A declined UAC prompt returns an error whose `is_cancelled()` is true.
pub fn run_elevated_and_wait(exe: &str, args: &[String], owner: Option<isize>) -> SysResult<u32> {
    let verb = to_wide("runas");
    let file = to_wide(exe);
    let params = to_wide(
        args.iter()
            .map(|a| quote_windows_arg(a))
            .collect::<Vec<_>>()
            .join(" "),
    );
    // SAFETY: zero-initialising a plain C struct.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.hwnd = owner.unwrap_or(0) as HWND;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;
    // SAFETY: all string pointers outlive the call; process handle is closed below.
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            return Err(SysError::with_code("Starting the elevated helper", last_error()));
        }
        if info.hProcess.is_null() {
            return Err(SysError::new(
                "Starting the elevated helper",
                "No process was started.",
            ));
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok(code)
    }
}

/// Fixed file version (`major.minor.build.revision`) of an executable or DLL, if it has a version resource.
pub fn file_version(path: &str) -> Option<String> {
    let wpath = to_wide(path);
    let mut handle = 0u32;
    // SAFETY: standard version-info retrieval into an owned buffer.
    unsafe {
        let size = GetFileVersionInfoSizeW(wpath.as_ptr(), &mut handle);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(wpath.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let root = to_wide("\\");
        if VerQueryValueW(buf.as_ptr().cast(), root.as_ptr(), &mut ptr, &mut len) == 0
            || len < std::mem::size_of::<VS_FIXEDFILEINFO>() as u32
        {
            return None;
        }
        let info = &*(ptr as *const VS_FIXEDFILEINFO);
        if info.dwSignature != 0xFEEF04BD {
            return None;
        }
        // Prefer the ProductVersion string (e.g. "21.0.2" or "v20.11.0") when present.
        let trans = to_wide("\\VarFileInfo\\Translation");
        let mut tptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut tlen = 0u32;
        if VerQueryValueW(buf.as_ptr().cast(), trans.as_ptr(), &mut tptr, &mut tlen) != 0 && tlen >= 4 {
            let lang = *(tptr as *const u16);
            let cp = *((tptr as *const u16).add(1));
            let key = to_wide(format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\ProductVersion"));
            let mut sptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut slen = 0u32;
            if VerQueryValueW(buf.as_ptr().cast(), key.as_ptr(), &mut sptr, &mut slen) != 0 && slen > 1 {
                let s = std::slice::from_raw_parts(sptr as *const u16, slen as usize);
                let text = from_wide(s).trim().to_string();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
        Some(format!(
            "{}.{}.{}.{}",
            info.dwFileVersionMS >> 16,
            info.dwFileVersionMS & 0xFFFF,
            info.dwFileVersionLS >> 16,
            info.dwFileVersionLS & 0xFFFF
        ))
    }
}

const IO_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;

/// True for Microsoft Store "App execution alias" stubs (e.g. `WindowsApps\python.exe`).
pub fn is_app_execution_alias(path: &str) -> bool {
    let wpath = to_wide(path);
    // SAFETY: attribute query and FindFirstFileW on a NUL-terminated path; handle closed.
    unsafe {
        let attrs = GetFileAttributesW(wpath.as_ptr());
        if attrs == INVALID_FILE_ATTRIBUTES || attrs & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
            return false;
        }
        let mut data: WIN32_FIND_DATAW = std::mem::zeroed();
        let h = FindFirstFileW(wpath.as_ptr(), &mut data);
        if h.is_null() || h as isize == -1 {
            return false;
        }
        FindClose(h);
        data.dwReserved0 == IO_REPARSE_TAG_APPEXECLINK
    }
}

/// Opens a folder (or file) with the shell — for folders this opens File Explorer.
pub fn shell_open(path: &str) -> SysResult<()> {
    let op = to_wide("open");
    let file = to_wide(path);
    // SAFETY: valid NUL-terminated strings.
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if rc as isize <= 32 {
        return Err(SysError::new(
            "Opening in File Explorer",
            format!("Windows could not open the location (code {}).", rc as isize),
        ));
    }
    Ok(())
}

/// Opens File Explorer with the given file selected.
pub fn reveal_in_explorer(path: &str) -> SysResult<()> {
    use std::os::windows::process::CommandExt;
    if path.contains('"') {
        return Err(SysError::new("Opening in File Explorer", "Invalid path."));
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| SysError::new("Opening in File Explorer", e.to_string()))
}

/// Copies text to the clipboard. When `private` is set, the text is excluded from Windows clipboard history
/// and cloud clipboard sync (used for sensitive values).
pub fn clipboard_set_text(text: &str, private: bool) -> SysResult<()> {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;

    unsafe fn put(format: u32, bytes: &[u8]) -> bool {
        // SAFETY: allocate a movable global block, copy, hand ownership to the clipboard on success.
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if h.is_null() {
                return false;
            }
            let p = GlobalLock(h) as *mut u8;
            if p.is_null() {
                GlobalFree(h);
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            GlobalUnlock(h);
            if SetClipboardData(format, h).is_null() {
                GlobalFree(h);
                return false;
            }
            true
        }
    }

    let mut opened = false;
    for _ in 0..10 {
        // SAFETY: no owner window.
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if !opened {
        return Err(SysError::new(
            "Copying to the clipboard",
            "The clipboard is in use by another application.",
        ));
    }
    let wide: Vec<u8> = text
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|u| u.to_le_bytes())
        .collect();
    // SAFETY: clipboard is open; formats registered with NUL-terminated names.
    let ok = unsafe {
        EmptyClipboard();
        let mut ok = put(CF_UNICODETEXT, &wide);
        if private && ok {
            let zero = 0u32.to_le_bytes();
            for name in [
                "ExcludeClipboardContentFromMonitorProcessing",
                "CanIncludeInClipboardHistory",
                "CanUploadToCloudClipboard",
            ] {
                let w = to_wide(name);
                let fmt = RegisterClipboardFormatW(w.as_ptr());
                if fmt != 0 {
                    ok &= put(fmt, &zero);
                }
            }
        }
        CloseClipboard();
        ok
    };
    if ok {
        Ok(())
    } else {
        Err(SysError::new(
            "Copying to the clipboard",
            "Windows rejected the clipboard data.",
        ))
    }
}

/// Reads a DWORD under HKCU (used for theme settings).
fn hkcu_dword(path: &str, name: &str) -> Option<u32> {
    super::registry::RegKey::open(super::registry::Hive::CurrentUser, path, false)
        .ok()
        .flatten()?
        .get_dword(name)
        .ok()
        .flatten()
}

/// True when Windows apps should use the dark theme.
pub fn system_prefers_dark() -> bool {
    hkcu_dword(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    ) == Some(0)
}

/// The Windows accent colour as (r, g, b).
pub fn accent_color() -> Option<(u8, u8, u8)> {
    // AccentColor is stored as 0xAABBGGRR.
    let v = hkcu_dword(r"Software\Microsoft\Windows\DWM", "AccentColor")?;
    Some((
        (v & 0xFF) as u8,
        ((v >> 8) & 0xFF) as u8,
        ((v >> 16) & 0xFF) as u8,
    ))
}

/// Switches the native title bar between dark and light.
pub fn set_dark_title_bar(hwnd: isize, dark: bool) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    let value: i32 = dark as i32;
    // SAFETY: hwnd comes from the live window; attribute data is a BOOL.
    unsafe {
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&value as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Attaches to the parent console (for `--version`, `--self-check` output from the GUI executable).
pub fn attach_parent_console() -> bool {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: trivial FFI call.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) != 0 }
}
