//! Import/export of configurations and profiles as portable JSON. Sensitive values are either excluded or
//! encrypted with a passphrase; they are never written in clear text.

use crate::changes::{ChangeOp, ChangeSet, Original, WriteTarget};
use crate::crypto::{self, Sealed};
use crate::envmap::Flavor;
use crate::model::{EnvId, WindowsState, WslState};
use crate::profiles::Profile;
use crate::shellcfg::{DefKind, FileSyntax, ValueMode};
use crate::winenv::RegKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: &str = "osenvmanager-export";
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensitiveMode {
    /// Sensitive values are left out (marked as excluded).
    Excluded,
    /// Sensitive values are stored in the passphrase-encrypted `secrets` section.
    Encrypted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportVar {
    pub name: String,
    /// Clear-text value (`None` for sensitive values).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reg_kind: Option<RegKind>,
    #[serde(default)]
    pub sensitive: bool,
    /// Key of the value inside the encrypted secrets map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ExportedConfig {
    #[serde(default)]
    pub windows_user: Vec<ExportVar>,
    #[serde(default)]
    pub windows_system: Vec<ExportVar>,
    /// distro → variables (user-scope definitions, editable syntax).
    #[serde(default)]
    pub wsl: BTreeMap<String, Vec<ExportVar>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportFile {
    pub format: String,
    pub version: u32,
    pub created_utc: String,
    pub app_version: String,
    pub sensitive_mode: SensitiveMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub configuration: Option<ExportedConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profiles: Option<Vec<Profile>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secrets: Option<Sealed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeError(pub String);

impl std::fmt::Display for ExchangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExchangeError {}

/// Collects secrets while building an export.
struct Secrets {
    mode: SensitiveMode,
    map: BTreeMap<String, String>,
}

impl Secrets {
    fn var(&mut self, name: &str, value: &str, kind: Option<RegKind>, sensitive: bool) -> ExportVar {
        if !sensitive {
            return ExportVar {
                name: name.into(),
                value: Some(value.into()),
                reg_kind: kind,
                sensitive: false,
                secret_ref: None,
            };
        }
        let secret_ref = match self.mode {
            SensitiveMode::Encrypted => {
                let key = format!("s{}", self.map.len() + 1);
                self.map.insert(key.clone(), value.to_string());
                Some(key)
            }
            SensitiveMode::Excluded => None,
        };
        ExportVar {
            name: name.into(),
            value: None,
            reg_kind: kind,
            sensitive: true,
            secret_ref,
        }
    }

    fn seal(self, passphrase: Option<&str>) -> Result<Option<Sealed>, ExchangeError> {
        if self.mode == SensitiveMode::Excluded || self.map.is_empty() {
            return Ok(None);
        }
        let pass = passphrase
            .ok_or_else(|| ExchangeError("A passphrase is required to include sensitive values.".into()))?;
        let json = serde_json::to_vec(&self.map).map_err(|e| ExchangeError(e.to_string()))?;
        crypto::seal(&json, pass)
            .map(Some)
            .map_err(|e| ExchangeError(e.to_string()))
    }
}

/// What to include in a configuration export.
pub struct ConfigExportInput<'a> {
    pub windows: Option<&'a WindowsState>,
    pub include_system: bool,
    pub wsl: Vec<&'a WslState>,
    /// Decides whether a (name, value) pair is sensitive (detection + user overrides).
    pub is_sensitive: &'a dyn Fn(Flavor, &str, &str) -> bool,
}

pub fn export_configuration(
    input: &ConfigExportInput<'_>,
    mode: SensitiveMode,
    passphrase: Option<&str>,
    created_utc: &str,
    app_version: &str,
) -> Result<String, ExchangeError> {
    let mut secrets = Secrets {
        mode,
        map: BTreeMap::new(),
    };
    let mut cfg = ExportedConfig::default();
    if let Some(w) = input.windows {
        for v in &w.user {
            if matches!(v.kind, RegKind::Other(_)) {
                continue;
            }
            let s = (input.is_sensitive)(Flavor::Windows, &v.name, &v.value);
            cfg.windows_user
                .push(secrets.var(&v.name, &v.value, Some(v.kind), s));
        }
        if input.include_system {
            for v in &w.system {
                if matches!(v.kind, RegKind::Other(_)) {
                    continue;
                }
                let s = (input.is_sensitive)(Flavor::Windows, &v.name, &v.value);
                cfg.windows_system
                    .push(secrets.var(&v.name, &v.value, Some(v.kind), s));
            }
        }
    }
    for st in &input.wsl {
        let mut vars = Vec::new();
        for f in st
            .files
            .iter()
            .filter(|f| f.exists && !f.system && f.syntax == FileSyntax::Shell)
        {
            for d in f.parsed.env_defs(|n| st.effective_env.contains(n)) {
                if !d.editable() || d.kind == DefKind::FishSet {
                    continue;
                }
                let value = d.value.to_editable();
                let s = (input.is_sensitive)(Flavor::Posix, &d.name, &value);
                // Last definition wins.
                vars.retain(|x: &ExportVar| x.name != d.name);
                vars.push(secrets.var(&d.name, &value, None, s));
            }
        }
        cfg.wsl.insert(st.distro.clone(), vars);
    }
    let file = ExportFile {
        format: FORMAT.into(),
        version: VERSION,
        created_utc: created_utc.into(),
        app_version: app_version.into(),
        sensitive_mode: mode,
        configuration: Some(cfg),
        profiles: None,
        secrets: secrets.seal(passphrase)?,
    };
    serde_json::to_string_pretty(&file).map_err(|e| ExchangeError(e.to_string()))
}

pub fn export_profiles(
    profiles: &[Profile],
    mode: SensitiveMode,
    passphrase: Option<&str>,
    created_utc: &str,
    app_version: &str,
) -> Result<String, ExchangeError> {
    let mut secrets = Secrets {
        mode,
        map: BTreeMap::new(),
    };
    let mut out = Vec::new();
    for p in profiles {
        let mut p = p.clone();
        for v in &mut p.vars {
            let sensitive = v.sensitive
                || v.value
                    .as_deref()
                    .is_some_and(|val| crate::sensitive::detect(&v.name, val, None).is_some());
            if sensitive && let Some(val) = v.value.take() {
                let ev = secrets.var(&v.name, &val, None, true);
                // Store the reference in the value slot with a recognisable marker.
                // Excluded secrets keep a marker so that importing never turns them into "unset".
                v.value = Some(format!(
                    "{SECRET_MARKER}{}",
                    ev.secret_ref.unwrap_or_else(|| "excluded".into())
                ));
                v.sensitive = true;
            }
        }
        out.push(p);
    }
    let file = ExportFile {
        format: FORMAT.into(),
        version: VERSION,
        created_utc: created_utc.into(),
        app_version: app_version.into(),
        sensitive_mode: mode,
        configuration: None,
        profiles: Some(out),
        secrets: secrets.seal(passphrase)?,
    };
    serde_json::to_string_pretty(&file).map_err(|e| ExchangeError(e.to_string()))
}

const SECRET_MARKER: &str = "\u{0}osenv-secret:";

/// Parses and validates an export file.
pub fn parse(json: &str) -> Result<ExportFile, ExchangeError> {
    let f: ExportFile = serde_json::from_str(json)
        .map_err(|e| ExchangeError(format!("This is not a valid export file: {e}")))?;
    if f.format != FORMAT {
        return Err(ExchangeError(
            "This file was not created by OS Environment Manager.".into(),
        ));
    }
    if f.version != VERSION {
        return Err(ExchangeError(format!(
            "Unsupported export version {} (this application reads version {VERSION}).",
            f.version
        )));
    }
    Ok(f)
}

pub fn needs_passphrase(f: &ExportFile) -> bool {
    f.secrets.is_some()
}

/// Decrypts the secrets section into the variables/profiles (in memory).
pub fn reveal(f: &mut ExportFile, passphrase: &str) -> Result<(), ExchangeError> {
    let Some(sealed) = &f.secrets else { return Ok(()) };
    let plain = crypto::open(sealed, passphrase).map_err(|e| ExchangeError(e.to_string()))?;
    let map: BTreeMap<String, String> =
        serde_json::from_slice(&plain).map_err(|e| ExchangeError(e.to_string()))?;
    if let Some(cfg) = &mut f.configuration {
        for v in cfg
            .windows_user
            .iter_mut()
            .chain(cfg.windows_system.iter_mut())
            .chain(cfg.wsl.values_mut().flatten())
        {
            if let Some(r) = &v.secret_ref {
                v.value = map.get(r).cloned();
            }
        }
    }
    if let Some(ps) = &mut f.profiles {
        for p in ps {
            for v in &mut p.vars {
                if let Some(r) = v.value.as_deref().and_then(|x| x.strip_prefix(SECRET_MARKER)) {
                    v.value = map.get(r).cloned();
                }
            }
        }
    }
    f.secrets = None;
    Ok(())
}

/// Profiles from an export (sensitive values that were excluded or not decrypted are dropped).
pub fn imported_profiles(
    f: &ExportFile,
    new_id: &mut dyn FnMut() -> String,
    existing_names: &[String],
) -> Vec<Profile> {
    let mut out = Vec::new();
    for p in f.profiles.clone().unwrap_or_default() {
        let mut p = p;
        p.id = new_id();
        p.vars
            .retain(|v| !v.value.as_deref().is_some_and(|x| x.starts_with(SECRET_MARKER)));
        if existing_names.iter().any(|n| n.eq_ignore_ascii_case(&p.name)) {
            p.name = format!("{} (imported)", p.name);
        }
        out.push(p);
    }
    out
}

/// Options for importing a configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportOptions {
    pub include_system: bool,
    /// Also delete variables that exist now but not in the file.
    pub replace: bool,
}

/// Turns an imported configuration into pending changes. Variables whose value is unavailable (excluded
/// secrets) are skipped and reported. Returns (changes added, skipped names).
pub fn plan_import(
    f: &ExportFile,
    windows: Option<&WindowsState>,
    wsl: &[&WslState],
    opts: ImportOptions,
    changes: &mut ChangeSet,
) -> (usize, Vec<String>) {
    let origin = format!("Import ({})", f.created_utc);
    let mut added = 0;
    let mut skipped = Vec::new();
    let Some(cfg) = &f.configuration else {
        return (0, skipped);
    };
    if let Some(w) = windows {
        let scopes = [
            (false, &cfg.windows_user, &w.user),
            (true, &cfg.windows_system, &w.system),
        ];
        for (system, vars, current) in scopes {
            if system && !opts.include_system {
                continue;
            }
            let target = if system {
                WriteTarget::WinSystem
            } else {
                WriteTarget::WinUser
            };
            for v in vars {
                let Some(value) = &v.value else {
                    skipped.push(v.name.clone());
                    continue;
                };
                let cur = current
                    .iter()
                    .find(|c| Flavor::Windows.names_equal(&c.name, &v.name));
                let kind = v.reg_kind.unwrap_or_else(|| RegKind::default_for(value));
                if cur.is_some_and(|c| &c.value == value && c.kind == kind) {
                    continue;
                }
                let original = cur.map(|c| Original {
                    value: c.value.clone(),
                    reg_kind: Some(c.kind),
                });
                let op = ChangeOp::Set {
                    value: value.clone(),
                    reg_kind: Some(kind),
                    mode: ValueMode::Expand,
                };
                if changes
                    .upsert(EnvId::Windows, target.clone(), &v.name, op, original, &origin)
                    .is_some()
                {
                    added += 1;
                }
            }
            if opts.replace && !vars.is_empty() {
                for c in current {
                    if !vars.iter().any(|v| Flavor::Windows.names_equal(&v.name, &c.name)) {
                        let original = Some(Original {
                            value: c.value.clone(),
                            reg_kind: Some(c.kind),
                        });
                        if changes
                            .upsert(
                                EnvId::Windows,
                                target.clone(),
                                &c.name,
                                ChangeOp::Delete,
                                original,
                                &origin,
                            )
                            .is_some()
                        {
                            added += 1;
                        }
                    }
                }
            }
        }
    }
    for (distro, vars) in &cfg.wsl {
        let Some(st) = wsl.iter().find(|s| &s.distro == distro) else {
            continue;
        };
        let mut profile = Profile::new(
            String::new(),
            origin.clone(),
            crate::profiles::ProfileTarget::Wsl {
                distro: distro.clone(),
            },
            "",
        );
        for v in vars {
            match &v.value {
                Some(val) => profile.vars.push(crate::profiles::ProfileVar {
                    name: v.name.clone(),
                    value: Some(val.clone()),
                    sensitive: v.sensitive,
                }),
                None => skipped.push(format!("{distro}: {}", v.name)),
            }
        }
        // Skip values that are already identical.
        profile.vars.retain(|pv| {
            let current = st.effective_env.get(&pv.name);
            current != pv.value.as_deref()
        });
        if let Ok(n) = crate::profiles::plan_wsl(&profile, st, changes) {
            added += n;
        }
    }
    (added, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{ProfileTarget, ProfileVar};
    use crate::winenv::RegValue;

    fn state() -> WindowsState {
        let mut s = WindowsState::empty();
        s.user = vec![
            RegValue::new("JAVA_HOME", r"C:\jdk", RegKind::Sz),
            RegValue::new("GITHUB_TOKEN", "ghp_secretsecretsecretsecretsecret", RegKind::Sz),
        ];
        s.system = vec![RegValue::new("Path", r"%SystemRoot%", RegKind::ExpandSz)];
        s
    }

    fn sens(_: Flavor, n: &str, v: &str) -> bool {
        crate::sensitive::detect(n, v, None).is_some()
    }

    #[test]
    fn excluded_mode_never_contains_secrets() {
        let st = state();
        let input = ConfigExportInput {
            windows: Some(&st),
            include_system: true,
            wsl: vec![],
            is_sensitive: &sens,
        };
        let json = export_configuration(
            &input,
            SensitiveMode::Excluded,
            None,
            "2026-12-21T00:00:00Z",
            "1.0.0",
        )
        .unwrap();
        assert!(!json.contains("ghp_secret"));
        let f = parse(&json).unwrap();
        assert!(!needs_passphrase(&f));
        let mut cs = ChangeSet::new();
        let mut cur = WindowsState::empty();
        cur.user = vec![RegValue::new("JAVA_HOME", r"C:\old", RegKind::Sz)];
        let (n, skipped) = plan_import(&f, Some(&cur), &[], ImportOptions::default(), &mut cs);
        assert_eq!(n, 1);
        assert_eq!(skipped, vec!["GITHUB_TOKEN".to_string()]);
    }

    #[test]
    fn encrypted_mode_round_trip() {
        let st = state();
        let input = ConfigExportInput {
            windows: Some(&st),
            include_system: false,
            wsl: vec![],
            is_sensitive: &sens,
        };
        assert!(
            export_configuration(&input, SensitiveMode::Encrypted, None, "t", "1").is_err(),
            "passphrase required"
        );
        let json = export_configuration(
            &input,
            SensitiveMode::Encrypted,
            Some("long passphrase"),
            "t",
            "1",
        )
        .unwrap();
        assert!(!json.contains("ghp_secret"));
        let mut f = parse(&json).unwrap();
        assert!(needs_passphrase(&f));
        assert!(reveal(&mut f.clone(), "wrong passphrase").is_err());
        reveal(&mut f, "long passphrase").unwrap();
        let cfg = f.configuration.as_ref().unwrap();
        assert_eq!(
            cfg.windows_user[1].value.as_deref(),
            Some("ghp_secretsecretsecretsecretsecret")
        );
        assert!(cfg.windows_system.is_empty());
        let mut cs = ChangeSet::new();
        let (n, skipped) = plan_import(
            &f,
            Some(&WindowsState::empty()),
            &[],
            ImportOptions::default(),
            &mut cs,
        );
        assert_eq!((n, skipped.len()), (2, 0));
    }

    #[test]
    fn profiles_round_trip_with_secret() {
        let mut p = Profile::new("a".into(), "Dev".into(), ProfileTarget::WindowsUser, "");
        p.vars.push(ProfileVar {
            name: "API_KEY".into(),
            value: Some("k-123".into()),
            sensitive: true,
        });
        p.vars.push(ProfileVar {
            name: "MODE".into(),
            value: Some("dev".into()),
            sensitive: false,
        });
        let json = export_profiles(
            &[p.clone()],
            SensitiveMode::Encrypted,
            Some("long passphrase"),
            "t",
            "1",
        )
        .unwrap();
        assert!(!json.contains("k-123"));
        let mut f = parse(&json).unwrap();
        reveal(&mut f, "long passphrase").unwrap();
        let mut n = 0;
        let imported = imported_profiles(
            &f,
            &mut || {
                n += 1;
                format!("new{n}")
            },
            &["dev".into()],
        );
        assert_eq!(imported[0].name, "Dev (imported)");
        assert_eq!(imported[0].vars[0].value.as_deref(), Some("k-123"));
        // Excluded mode drops the secret on import.
        let json = export_profiles(&[p], SensitiveMode::Excluded, None, "t", "1").unwrap();
        let f = parse(&json).unwrap();
        let imported = imported_profiles(&f, &mut || "x".into(), &[]);
        assert_eq!(imported[0].vars.len(), 1);
    }

    #[test]
    fn rejects_foreign_files() {
        assert!(parse("{}").is_err());
        assert!(parse(r#"{"format":"other","version":1,"created_utc":"","app_version":"","sensitive_mode":"excluded"}"#).is_err());
        assert!(parse(r#"{"format":"osenvmanager-export","version":9,"created_utc":"","app_version":"","sensitive_mode":"excluded"}"#).is_err());
    }
}
