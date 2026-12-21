//! Validation of variable names and values.

use crate::envmap::Flavor;

/// Maximum length (in UTF-16 code units) of a single Windows environment variable value.
pub const WINDOWS_MAX_VALUE_UTF16: usize = 32_767;

/// Validation problem for a variable name or value. Messages are user-facing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError(pub String);

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ValidationError {}

/// Validates a variable name for the given platform.
///
/// * Windows: non-empty, no `=`, no NUL, no leading/trailing whitespace, at most 255 characters
///   (the registry value-name practical limit for environment variables).
/// * POSIX: `[A-Za-z_][A-Za-z0-9_]*` — the portable shell identifier syntax. Anything else cannot be
///   exported safely from a shell start-up file.
pub fn validate_name(flavor: Flavor, name: &str) -> Result<(), ValidationError> {
    if name.is_empty() {
        return Err(ValidationError("The variable name is empty.".into()));
    }
    match flavor {
        Flavor::Windows => {
            if name.contains('=') {
                return Err(ValidationError(
                    "Windows variable names cannot contain '='.".into(),
                ));
            }
            if name.contains('\0') {
                return Err(ValidationError(
                    "Variable names cannot contain NUL characters.".into(),
                ));
            }
            if name.trim() != name {
                return Err(ValidationError(
                    "Variable names cannot start or end with whitespace.".into(),
                ));
            }
            if name.chars().any(|c| c.is_control()) {
                return Err(ValidationError(
                    "Variable names cannot contain control characters.".into(),
                ));
            }
            if name.chars().count() > 255 {
                return Err(ValidationError(
                    "Variable names are limited to 255 characters.".into(),
                ));
            }
            Ok(())
        }
        Flavor::Posix => {
            let mut chars = name.chars();
            let first = chars.next().unwrap_or('0');
            let valid_first = first == '_' || first.is_ascii_alphabetic();
            let valid_rest = chars.all(|c| c == '_' || c.is_ascii_alphanumeric());
            if valid_first && valid_rest {
                Ok(())
            } else {
                Err(ValidationError(
                    "WSL variable names must start with a letter or '_' and contain only letters, digits and '_'."
                        .into(),
                ))
            }
        }
    }
}

/// Validates a variable value.
pub fn validate_value(flavor: Flavor, value: &str) -> Result<(), ValidationError> {
    if value.contains('\0') {
        return Err(ValidationError("Values cannot contain NUL characters.".into()));
    }
    if flavor == Flavor::Windows {
        let units = value.encode_utf16().count();
        if units > WINDOWS_MAX_VALUE_UTF16 {
            return Err(ValidationError(format!(
                "The value is {units} characters long; Windows limits a variable to {WINDOWS_MAX_VALUE_UTF16}."
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_names() {
        assert!(validate_name(Flavor::Windows, "JAVA_HOME").is_ok());
        assert!(validate_name(Flavor::Windows, "ProgramFiles(x86)").is_ok());
        assert!(validate_name(Flavor::Windows, "A=B").is_err());
        assert!(validate_name(Flavor::Windows, "").is_err());
        assert!(validate_name(Flavor::Windows, " X").is_err());
        assert!(validate_name(Flavor::Windows, "X\nY").is_err());
    }

    #[test]
    fn posix_names() {
        assert!(validate_name(Flavor::Posix, "_X1").is_ok());
        assert!(validate_name(Flavor::Posix, "1X").is_err());
        assert!(validate_name(Flavor::Posix, "A-B").is_err());
        assert!(validate_name(Flavor::Posix, "A B").is_err());
        assert!(validate_name(Flavor::Posix, "ProgramFiles(x86)").is_err());
    }

    #[test]
    fn values() {
        assert!(validate_value(Flavor::Windows, "x").is_ok());
        assert!(validate_value(Flavor::Windows, "a\0b").is_err());
        assert!(validate_value(Flavor::Windows, &"x".repeat(32_767)).is_ok());
        assert!(validate_value(Flavor::Windows, &"x".repeat(32_768)).is_err());
        assert!(validate_value(Flavor::Posix, &"x".repeat(40_000)).is_ok());
    }
}
