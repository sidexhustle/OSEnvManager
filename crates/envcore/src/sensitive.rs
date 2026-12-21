//! Detection of sensitive values (secrets) by variable name and by value shape.
//!
//! Over-masking is harmless (the user can reveal a value); under-masking can leak a secret on screen, in
//! screenshots or exports. The rules therefore err on the side of masking.

/// Why a value is considered sensitive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitiveReason {
    Name,
    Value,
}

const NAME_TOKENS: &[&str] = &[
    "PASSWORD",
    "PASSWD",
    "PASSPHRASE",
    "PASS",
    "PWD",
    "SECRET",
    "SECRETS",
    "TOKEN",
    "TOKENS",
    "APIKEY",
    "CREDENTIAL",
    "CREDENTIALS",
    "CREDS",
    "AUTH",
    "PAT",
    "PRIVATE",
    "CONNSTR",
    "SAS",
    "COOKIE",
    "SIGNATURE",
];

const NAME_EXCEPTIONS: &[&str] = &[
    "PWD",
    "OLDPWD",
    "SSH_AUTH_SOCK",
    "XAUTHORITY",
    "GPG_TTY",
    "KEYTIMEOUT",
    "PASSWORD_STORE_DIR",
    "PATHEXT",
    "PATH",
];

fn tokens(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur).to_uppercase());
            }
            continue;
        }
        // camelCase boundary: lower followed by upper.
        if c.is_uppercase() && i > 0 && chars[i - 1].is_lowercase() && !cur.is_empty() {
            out.push(std::mem::take(&mut cur).to_uppercase());
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur.to_uppercase());
    }
    out
}

/// True when the variable name suggests a secret (e.g. `DB_PASSWORD`, `GITHUB_TOKEN`, `OPENAI_API_KEY`).
pub fn is_sensitive_name(name: &str) -> bool {
    let upper = name.to_uppercase();
    if NAME_EXCEPTIONS.contains(&upper.as_str()) {
        return false;
    }
    let toks = tokens(name);
    if toks.iter().any(|t| NAME_TOKENS.contains(&t.as_str())) {
        // "PASS"/"PAT" alone are too generic as whole names (e.g. a variable literally named PAT is still a
        // token in practice, so keep them) — only exclude a few path-like suffixes.
        let last = toks.last().map(String::as_str).unwrap_or("");
        return !matches!(
            last,
            "DIR" | "PATH" | "FILE" | "SOCK" | "URL_PATH" | "HOME" | "ENABLED" | "MODE" | "TYPE"
        );
    }
    // `*_KEY` / `*_KEYS` (API_KEY, ACCESS_KEY, SECRET_ACCESS_KEY, ENCRYPTION_KEY …) unless public or a path.
    if toks.iter().any(|t| t == "KEY" || t == "KEYS") {
        let public = toks.iter().any(|t| t == "PUBLIC" || t == "PUB");
        let last = toks.last().map(String::as_str).unwrap_or("");
        let pathish = matches!(
            last,
            "DIR" | "PATH" | "FILE" | "STORE" | "ID" | "NAME" | "SIZE" | "TYPE"
        );
        // ACCESS_KEY_ID is still masked: it is half of a credential pair.
        let access_key_id = upper.contains("ACCESS_KEY_ID");
        return !public && (!pathish || access_key_id);
    }
    upper.contains("CONNECTION_STRING") || upper.contains("CONNECTIONSTRING")
}

fn has_run(s: &str, start: usize, min: usize, allowed: impl Fn(char) -> bool) -> bool {
    s[start..].chars().take_while(|&c| allowed(c)).count() >= min
}

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// True when the value looks like a credential regardless of the name.
pub fn is_sensitive_value(value: &str) -> bool {
    let v = value.trim();
    if v.len() < 12 {
        return false;
    }
    let prefixes: &[(&str, usize)] = &[
        ("ghp_", 20),
        ("gho_", 20),
        ("ghu_", 20),
        ("ghs_", 20),
        ("ghr_", 20),
        ("github_pat_", 20),
        ("glpat-", 16),
        ("xoxb-", 10),
        ("xoxp-", 10),
        ("xoxa-", 10),
        ("xoxs-", 10),
        ("sk-", 20),
        ("sk_live_", 16),
        ("rk_live_", 16),
        ("npm_", 30),
        ("AIza", 30),
        ("hf_", 20),
        ("pypi-", 30),
    ];
    for (prefix, min) in prefixes {
        let mut search_from = 0;
        while let Some(pos) = v[search_from..].find(prefix) {
            let start = search_from + pos;
            let boundary = start == 0
                || !v[..start]
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_ascii_alphanumeric());
            if boundary && has_run(v, start + prefix.len(), *min, token_char) {
                return true;
            }
            search_from = start + prefix.len();
        }
    }
    // AWS access key ids.
    for p in ["AKIA", "ASIA"] {
        if let Some(pos) = v.find(p)
            && has_run(v, pos + 4, 16, |c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return true;
        }
    }
    // JSON Web Tokens: three base64url segments, the first starting with eyJ.
    if let Some(pos) = v.find("eyJ") {
        let rest = &v[pos..];
        let segs: Vec<&str> = rest.split('.').take(3).collect();
        if segs.len() == 3 && segs[0].len() >= 10 && segs[1].len() >= 10 {
            return true;
        }
    }
    if v.contains("PRIVATE KEY-----") {
        return true;
    }
    // Credentials embedded in URLs: scheme://user:password@host
    if let Some(scheme_end) = v.find("://") {
        let after = &v[scheme_end + 3..];
        let authority = after.split(['/', '?', '#']).next().unwrap_or("");
        if let Some(at) = authority.rfind('@') {
            let userinfo = &authority[..at];
            if let Some(colon) = userinfo.find(':')
                && colon + 1 < userinfo.len()
            {
                return true;
            }
        }
    }
    // Connection strings.
    let lower = v.to_ascii_lowercase();
    for key in [
        "password=",
        "pwd=",
        "accountkey=",
        "sharedaccesskey=",
        "sharedaccesssignature=",
        "sig=",
    ] {
        if let Some(pos) = lower.find(key) {
            let boundary = pos == 0 || matches!(lower.as_bytes()[pos - 1], b';' | b' ' | b'&' | b'?');
            if boundary && lower[pos + key.len()..].chars().next().is_some_and(|c| c != ';') {
                return true;
            }
        }
    }
    false
}

/// Combined detection. A user override (`Some(true|false)`) always wins.
pub fn detect(name: &str, value: &str, user_override: Option<bool>) -> Option<SensitiveReason> {
    match user_override {
        Some(true) => Some(SensitiveReason::Name),
        Some(false) => None,
        None => {
            if is_sensitive_name(name) {
                Some(SensitiveReason::Name)
            } else if is_sensitive_value(value) {
                Some(SensitiveReason::Value)
            } else {
                None
            }
        }
    }
}

/// Fixed-width mask used wherever a sensitive value would be displayed. The length of the secret is not
/// revealed.
pub const MASK: &str = "••••••••";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_names() {
        for n in [
            "DB_PASSWORD",
            "GITHUB_TOKEN",
            "OPENAI_API_KEY",
            "AWS_SECRET_ACCESS_KEY",
            "AWS_ACCESS_KEY_ID",
            "NPM_AUTH_TOKEN",
            "AZURE_DEVOPS_PAT",
            "ClientSecret",
            "SQL_CONNECTION_STRING",
            "MY_PASS",
            "DB_PWD",
            "ENCRYPTION_KEY",
            "STRIPE_KEY",
        ] {
            assert!(is_sensitive_name(n), "{n} should be sensitive");
        }
        for n in [
            "PWD",
            "OLDPWD",
            "PATH",
            "JAVA_HOME",
            "SSH_AUTH_SOCK",
            "PUBLIC_KEY",
            "KEY_PATH",
            "SSH_KEY_FILE",
            "KEYBOARD_LAYOUT",
            "AUTHOR_NAME",
            "PASSWORD_STORE_DIR",
            "PATHEXT",
            "COMPASS_HOME",
        ] {
            assert!(!is_sensitive_name(n), "{n} should not be sensitive");
        }
    }

    #[test]
    fn sensitive_values() {
        for v in [
            "ghp_0123456789abcdefghijABCDEFGHIJ",
            "github_pat_11ABCDEFG0123456789_abcdefghijklmnop",
            "AKIAIOSFODNN7EXAMPLE",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U",
            "-----BEGIN OPENSSH PRIVATE KEY-----\nabc",
            "postgres://admin:hunter2@db.local:5432/app",
            "Server=x;Database=y;User Id=u;Password=p4ss;",
            "DefaultEndpointsProtocol=https;AccountName=a;AccountKey=abc123==;",
            "sk-proj-abcdefghijklmnopqrstuvwxyz012345",
        ] {
            assert!(is_sensitive_value(v), "{v} should be sensitive");
        }
        for v in [
            r"C:\Program Files\Java\jdk-17",
            "https://example.com/path?x=1",
            "https://user@example.com",
            "/usr/local/bin:/usr/bin",
            "-Xmx2g -XX:+UseG1GC",
            "task-runner-config",
            "Password=;",
        ] {
            assert!(!is_sensitive_value(v), "{v} should not be sensitive");
        }
    }

    #[test]
    fn override_wins() {
        assert_eq!(detect("JAVA_HOME", "x", Some(true)), Some(SensitiveReason::Name));
        assert_eq!(detect("DB_PASSWORD", "x", Some(false)), None);
        assert_eq!(
            detect("X", "ghp_0123456789abcdefghijABCDEFGHIJ", None),
            Some(SensitiveReason::Value)
        );
    }
}
