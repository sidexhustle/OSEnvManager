//! Small helpers shared by the Windows FFI wrappers.

use std::ffi::OsStr;

/// Error from an operating-system call, with a user-facing context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysError {
    pub context: String,
    pub code: Option<u32>,
    pub message: String,
}

impl SysError {
    pub fn new(context: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            context: context.into(),
            code: None,
            message: message.into(),
        }
    }

    pub fn with_code(context: impl Into<String>, code: u32) -> Self {
        Self {
            context: context.into(),
            code: Some(code),
            message: describe_os_error(code),
        }
    }

    pub fn unsupported(what: &str) -> Self {
        Self::new(what, "This operation is only available on Windows.")
    }

    pub fn is_access_denied(&self) -> bool {
        self.code == Some(5)
    }

    pub fn is_cancelled(&self) -> bool {
        self.code == Some(1223)
    }

    pub fn is_not_found(&self) -> bool {
        self.code == Some(2)
    }
}

impl std::fmt::Display for SysError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.code {
            Some(c) => write!(f, "{}: {} (code {c})", self.context, self.message),
            None => write!(f, "{}: {}", self.context, self.message),
        }
    }
}

impl std::error::Error for SysError {}

pub type SysResult<T> = Result<T, SysError>;

/// Human-readable message for common Win32 error codes (kept short and free of user data).
pub fn describe_os_error(code: u32) -> String {
    match code {
        0 => "The operation completed successfully.".into(),
        2 => "The item was not found.".into(),
        3 => "The path was not found.".into(),
        5 => "Access is denied. Administrator rights may be required.".into(),
        32 => "The file is in use by another process.".into(),
        87 => "A parameter is incorrect.".into(),
        206 => "The name or value is too long.".into(),
        234 => "More data is available.".into(),
        740 => "The operation requires elevation (run as administrator).".into(),
        1223 => "The operation was cancelled by the user.".into(),
        1460 => "The operation timed out.".into(),
        _ => {
            #[cfg(windows)]
            {
                std::io::Error::from_raw_os_error(code as i32).to_string()
            }
            #[cfg(not(windows))]
            {
                format!("Operating system error {code}.")
            }
        }
    }
}

/// UTF-16, NUL-terminated.
pub fn to_wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
    }
    #[cfg(not(windows))]
    {
        s.as_ref()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    }
}

/// Decodes UTF-16 up to the first NUL.
pub fn from_wide(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

/// Decodes registry string data (little-endian UTF-16 bytes, optional trailing NULs).
pub fn from_reg_bytes(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    while units.last() == Some(&0) {
        units.pop();
    }
    String::from_utf16_lossy(&units)
}

/// Decodes process output that may be UTF-16LE (wsl.exe) or UTF-8.
pub fn decode_console_output(bytes: &[u8]) -> String {
    let looks_utf16 = bytes.len() >= 2
        && (bytes.starts_with(&[0xFF, 0xFE])
            || bytes
                .iter()
                .skip(1)
                .step_by(2)
                .take(64)
                .filter(|&&b| b == 0)
                .count()
                > 8);
    if looks_utf16 {
        let start = if bytes.starts_with(&[0xFF, 0xFE]) { 2 } else { 0 };
        let units: Vec<u16> = bytes[start..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// Quotes one argument for a Windows command line (CommandLineToArgvW rules).
pub fn quote_windows_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reg_bytes() {
        let b: Vec<u8> = "C:\\x\0".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(from_reg_bytes(&b), "C:\\x");
        assert_eq!(from_reg_bytes(&[]), "");
    }

    #[test]
    fn console_decoding() {
        let utf16: Vec<u8> = "Ubuntu\r\nDebian\r\n"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(decode_console_output(&utf16), "Ubuntu\r\nDebian\r\n");
        assert_eq!(decode_console_output("plain\n".as_bytes()), "plain\n");
    }

    #[test]
    fn windows_quoting() {
        assert_eq!(quote_windows_arg("simple"), "simple");
        assert_eq!(
            quote_windows_arg("C:\\Program Files\\x"),
            "\"C:\\Program Files\\x\""
        );
        assert_eq!(quote_windows_arg("a\"b"), "\"a\\\"b\"");
        assert_eq!(
            quote_windows_arg("C:\\dir with space\\"),
            "\"C:\\dir with space\\\\\""
        );
        assert_eq!(quote_windows_arg(""), "\"\"");
    }
}
