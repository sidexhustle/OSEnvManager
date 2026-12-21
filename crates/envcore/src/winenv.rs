//! Windows environment model: registry values and simulation of the environment block that a new process
//! receives (`CreateEnvironmentBlock` semantics) so that pending changes can be previewed.

use crate::envmap::{EnvMap, Flavor};
use crate::expand::expand_windows;
use serde::{Deserialize, Serialize};

/// Registry value type of an environment variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegKind {
    /// `REG_SZ`: the value is used literally.
    Sz,
    /// `REG_EXPAND_SZ`: `%NAME%` references are expanded when the environment is built.
    ExpandSz,
    /// Any other registry type (Windows ignores or mis-handles these for environment variables).
    Other(u32),
}

impl RegKind {
    pub const REG_SZ: u32 = 1;
    pub const REG_EXPAND_SZ: u32 = 2;

    pub fn from_raw(raw: u32) -> Self {
        match raw {
            Self::REG_SZ => RegKind::Sz,
            Self::REG_EXPAND_SZ => RegKind::ExpandSz,
            other => RegKind::Other(other),
        }
    }

    pub fn raw(self) -> u32 {
        match self {
            RegKind::Sz => Self::REG_SZ,
            RegKind::ExpandSz => Self::REG_EXPAND_SZ,
            RegKind::Other(v) => v,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RegKind::Sz => "REG_SZ",
            RegKind::ExpandSz => "REG_EXPAND_SZ",
            RegKind::Other(_) => "other",
        }
    }

    /// The type Windows' own editor would pick for a new value: expandable when it contains `%`.
    pub fn default_for(value: &str) -> Self {
        if value.contains('%') {
            RegKind::ExpandSz
        } else {
            RegKind::Sz
        }
    }
}

/// One value of an environment registry key, in enumeration order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegValue {
    pub name: String,
    pub value: String,
    pub kind: RegKind,
}

impl RegValue {
    pub fn new(name: impl Into<String>, value: impl Into<String>, kind: RegKind) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            kind,
        }
    }
}

/// Variables whose user value is appended to the system value instead of replacing it.
pub fn is_concatenated(name: &str) -> bool {
    ["PATH", "LIBPATH", "OS2LIBPATH"]
        .iter()
        .any(|n| n.eq_ignore_ascii_case(name))
}

fn apply_scope(env: &mut EnvMap, values: &[RegValue], concatenate: bool) {
    // Pass 1: literal values; pass 2: expandable values (expanded against the environment built so far).
    for pass_expand in [false, true] {
        for v in values {
            let expandable = matches!(v.kind, RegKind::ExpandSz);
            if expandable != pass_expand || matches!(v.kind, RegKind::Other(_)) {
                continue;
            }
            // Windows does not create variables for empty registry values.
            if v.value.is_empty() {
                continue;
            }
            let value = if expandable {
                expand_windows(&v.value, |n| env.get(n).map(str::to_string)).text
            } else {
                v.value.clone()
            };
            if concatenate && is_concatenated(&v.name) {
                // The user value is appended to the system value; trailing separators are dropped.
                let user_part = value.trim_end_matches(';');
                if let Some(existing) = env.get(&v.name).map(str::to_string)
                    && !existing.is_empty()
                {
                    let joined = if existing.ends_with(';') || user_part.is_empty() {
                        format!("{existing}{user_part}")
                    } else {
                        format!("{existing};{user_part}")
                    };
                    env.set(v.name.clone(), joined);
                } else {
                    env.set(v.name.clone(), user_part);
                }
                continue;
            }
            env.set(v.name.clone(), value);
        }
    }
}

/// Values Windows provides without registry definitions, split by when they become available.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseEnv {
    /// Available before system variables are expanded (SystemRoot, USERPROFILE, …).
    pub early: EnvMap,
    /// Set after the system variables (ProgramFiles, CommonProgramFiles, …): `%ProgramFiles%` in a system
    /// variable stays literal.
    pub late: EnvMap,
}

/// Default list of base variables that Windows sets only after processing system variables.
const LATE_BASE: &[&str] = &[
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "PROGRAMW6432",
    "COMMONPROGRAMFILES",
    "COMMONPROGRAMFILES(X86)",
    "COMMONPROGRAMW6432",
];

/// Simulates the environment block of a freshly started process.
///
/// Order (validated against `CreateEnvironmentBlock` on Windows 11): early base values → system
/// (HKLM) → late base values → volatile (HKCU\Volatile Environment) → user (HKCU\Environment). Within a scope
/// `REG_SZ` values are set before `REG_EXPAND_SZ` values; empty values are skipped; the user `Path` is appended
/// to the system `Path` without trailing separators.
pub fn simulate_fresh_env(
    base: &BaseEnv,
    system: &[RegValue],
    volatile: &[RegValue],
    user: &[RegValue],
) -> EnvMap {
    let mut env = base.early.clone();
    apply_scope(&mut env, system, false);
    for (n, v) in base.late.iter() {
        if !env.contains(n) {
            env.set(n, v);
        }
    }
    apply_scope(&mut env, volatile, false);
    apply_scope(&mut env, user, true);
    env
}

/// Derives the base values for [`simulate_fresh_env`] from a real fresh environment, calibrating which base
/// variables are available while system variables are expanded by looking at how Windows actually expanded
/// the system values on this machine.
pub fn derive_base(fresh: &EnvMap, system: &[RegValue], volatile: &[RegValue], user: &[RegValue]) -> BaseEnv {
    let mut early = EnvMap::new(Flavor::Windows);
    let mut late = EnvMap::new(Flavor::Windows);
    let defined = |name: &str| {
        system
            .iter()
            .chain(volatile.iter())
            .chain(user.iter())
            .any(|v| v.name.to_uppercase() == name.to_uppercase())
    };
    // Evidence: a reference to base variable X inside a system REG_EXPAND_SZ value that Windows left literal
    // means X is late; expanded means early.
    let mut evidence: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
    for v in system.iter().filter(|v| v.kind == RegKind::ExpandSz) {
        if user.iter().any(|u| u.name.eq_ignore_ascii_case(&v.name)) && !is_concatenated(&v.name) {
            continue;
        }
        let Some(actual) = fresh.get(&v.name) else {
            continue;
        };
        for r in crate::expand::windows_references(&v.value) {
            if defined(&r) || !fresh.contains(&r) {
                continue;
            }
            let literal = actual.to_uppercase().contains(&format!("%{}%", r.to_uppercase()));
            evidence.insert(r.to_uppercase(), literal);
        }
    }
    for (name, value) in fresh.iter() {
        if defined(name) {
            continue;
        }
        let upper = name.to_uppercase();
        let is_late = evidence
            .get(&upper)
            .copied()
            .unwrap_or_else(|| LATE_BASE.contains(&upper.as_str()));
        if is_late {
            late.set(name, value);
        } else {
            early.set(name, value);
        }
    }
    BaseEnv { early, late }
}

/// Names whose simulated value differs from the real fresh environment (used by the self-check that validates
/// the simulation on the user's machine).
pub fn simulation_mismatches(simulated: &EnvMap, fresh: &EnvMap) -> Vec<String> {
    let mut out = Vec::new();
    for (name, value) in fresh.iter() {
        if simulated.get(name) != Some(value) {
            out.push(name.to_string());
        }
    }
    for name in simulated.names() {
        if !fresh.contains(name) {
            out.push(name.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> BaseEnv {
        BaseEnv {
            early: EnvMap::from_pairs(
                Flavor::Windows,
                [("SystemRoot", r"C:\WINDOWS"), ("USERPROFILE", r"C:\Users\me")],
            ),
            late: EnvMap::from_pairs(Flavor::Windows, [("ProgramFiles", r"C:\Program Files")]),
        }
    }

    #[test]
    fn user_path_is_appended_and_expanded() {
        let system = vec![RegValue::new(
            "Path",
            r"%SystemRoot%\system32;%SystemRoot%",
            RegKind::ExpandSz,
        )];
        let user = vec![
            RegValue::new("Path", r"%JAVA_HOME%\bin;%USERPROFILE%\bin", RegKind::ExpandSz),
            RegValue::new("JAVA_HOME", r"C:\jdk17", RegKind::Sz),
        ];
        let env = simulate_fresh_env(&base(), &system, &[], &user);
        assert_eq!(
            env.get("PATH"),
            Some(r"C:\WINDOWS\system32;C:\WINDOWS;C:\jdk17\bin;C:\Users\me\bin")
        );
    }

    #[test]
    fn system_path_trailing_semicolon_is_not_doubled() {
        let system = vec![RegValue::new("Path", r"C:\a;", RegKind::Sz)];
        let user = vec![RegValue::new("Path", r"C:\b", RegKind::Sz)];
        let env = simulate_fresh_env(&base(), &system, &[], &user);
        assert_eq!(env.get("Path"), Some(r"C:\a;C:\b"));
    }

    #[test]
    fn user_value_overrides_system_and_volatile_is_visible_to_user_values() {
        let system = vec![RegValue::new("TEMP", r"C:\WINDOWS\TEMP", RegKind::Sz)];
        let volatile = vec![RegValue::new(
            "LOCALAPPDATA",
            r"C:\Users\me\AppData\Local",
            RegKind::Sz,
        )];
        let user = vec![RegValue::new("TEMP", r"%LOCALAPPDATA%\Temp", RegKind::ExpandSz)];
        let env = simulate_fresh_env(&base(), &system, &volatile, &user);
        assert_eq!(env.get("TEMP"), Some(r"C:\Users\me\AppData\Local\Temp"));
    }

    #[test]
    fn late_base_values_stay_literal_in_system_scope_and_trailing_separators_are_dropped() {
        let system = vec![
            RegValue::new(
                "PSModulePath",
                r"%ProgramFiles%\M;%SystemRoot%\M",
                RegKind::ExpandSz,
            ),
            RegValue::new("Path", r"C:\sys", RegKind::Sz),
        ];
        let user = vec![
            RegValue::new("Path", r"C:\u;", RegKind::Sz),
            RegValue::new("TOOLS", r"%ProgramFiles%\tools", RegKind::ExpandSz),
        ];
        let volatile = vec![RegValue::new("CLIENTNAME", "", RegKind::Sz)];
        let env = simulate_fresh_env(&base(), &system, &volatile, &user);
        assert_eq!(env.get("PSModulePath"), Some(r"%ProgramFiles%\M;C:\WINDOWS\M"));
        assert_eq!(env.get("TOOLS"), Some(r"C:\Program Files\tools"));
        assert_eq!(env.get("Path"), Some(r"C:\sys;C:\u"));
        assert!(!env.contains("CLIENTNAME"), "empty values are not created");
    }

    #[test]
    fn calibration_learns_late_and_early_variables() {
        let fresh = EnvMap::from_pairs(
            Flavor::Windows,
            [
                ("SystemRoot", r"C:\W"),
                ("ProgramData", r"C:\PD"),
                ("X", r"%ProgramData%\x"),
                ("Y", r"C:\W\y"),
            ],
        );
        let system = vec![
            RegValue::new("X", r"%ProgramData%\x", RegKind::ExpandSz),
            RegValue::new("Y", r"%SystemRoot%\y", RegKind::ExpandSz),
        ];
        let b = derive_base(&fresh, &system, &[], &[]);
        assert!(b.late.contains("ProgramData"), "left literal by Windows → late");
        assert!(b.early.contains("SystemRoot"));
        let sim = simulate_fresh_env(&b, &system, &[], &[]);
        assert!(simulation_mismatches(&sim, &fresh).is_empty());
    }

    #[test]
    fn reg_sz_is_not_expanded() {
        let user = vec![RegValue::new("X", "%SystemRoot%", RegKind::Sz)];
        let env = simulate_fresh_env(&base(), &[], &[], &user);
        assert_eq!(env.get("X"), Some("%SystemRoot%"));
    }

    #[test]
    fn derive_base_and_mismatch_detection() {
        let fresh = EnvMap::from_pairs(
            Flavor::Windows,
            [
                ("SystemRoot", r"C:\WINDOWS"),
                ("JAVA_HOME", r"C:\jdk"),
                ("Path", r"C:\WINDOWS"),
            ],
        );
        let system = vec![RegValue::new("Path", "%SystemRoot%", RegKind::ExpandSz)];
        let user = vec![RegValue::new("JAVA_HOME", r"C:\jdk", RegKind::Sz)];
        let base = derive_base(&fresh, &system, &[], &user);
        assert_eq!(base.early.len(), 1);
        let sim = simulate_fresh_env(&base, &system, &[], &user);
        assert!(simulation_mismatches(&sim, &fresh).is_empty());
    }
}
