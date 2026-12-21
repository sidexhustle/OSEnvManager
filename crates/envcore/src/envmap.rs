//! Ordered environment maps with Windows (case-insensitive) or POSIX (case-sensitive) name semantics.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which naming/format rules an environment follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flavor {
    /// Windows: names are case-insensitive, list separator `;`, references `%NAME%`.
    Windows,
    /// POSIX (WSL): names are case-sensitive, list separator `:`, references `$NAME` / `${NAME}`.
    Posix,
}

impl Flavor {
    pub fn list_separator(self) -> char {
        match self {
            Flavor::Windows => ';',
            Flavor::Posix => ':',
        }
    }

    /// Normalised lookup key for a variable name.
    pub fn key(self, name: &str) -> String {
        match self {
            Flavor::Windows => name.to_uppercase(),
            Flavor::Posix => name.to_string(),
        }
    }

    pub fn names_equal(self, a: &str, b: &str) -> bool {
        match self {
            Flavor::Windows => a.eq_ignore_ascii_case(b) || a.to_uppercase() == b.to_uppercase(),
            Flavor::Posix => a == b,
        }
    }

    /// The canonical display name of the search path variable.
    pub fn path_var(self) -> &'static str {
        match self {
            Flavor::Windows => "Path",
            Flavor::Posix => "PATH",
        }
    }
}

/// An environment map that remembers the original spelling of each name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvMap {
    flavor: Flavor,
    entries: BTreeMap<String, (String, String)>,
}

impl EnvMap {
    pub fn new(flavor: Flavor) -> Self {
        Self {
            flavor,
            entries: BTreeMap::new(),
        }
    }

    pub fn from_pairs<I, K, V>(flavor: Flavor, pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let mut map = Self::new(flavor);
        for (k, v) in pairs {
            map.set(k.into(), v.into());
        }
        map
    }

    pub fn flavor(&self) -> Flavor {
        self.flavor
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries.get(&self.flavor.key(name)).map(|(_, v)| v.as_str())
    }

    /// Original spelling of a name, if present.
    pub fn name_of(&self, name: &str) -> Option<&str> {
        self.entries.get(&self.flavor.key(name)).map(|(n, _)| n.as_str())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(&self.flavor.key(name))
    }

    /// Sets a value. When the name already exists with a different spelling, the existing spelling is kept
    /// (this mirrors how Windows keeps the first spelling of an environment variable).
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let key = self.flavor.key(&name);
        let value = value.into();
        match self.entries.get_mut(&key) {
            Some(existing) => existing.1 = value,
            None => {
                self.entries.insert(key, (name, value));
            }
        }
    }

    pub fn remove(&mut self, name: &str) -> Option<String> {
        self.entries.remove(&self.flavor.key(name)).map(|(_, v)| v)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates `(name, value)` sorted by normalised key.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.values().map(|(n, v)| (n.as_str(), v.as_str()))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.values().map(|(n, _)| n.as_str())
    }

    pub fn to_pairs(&self) -> Vec<(String, String)> {
        self.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_names_are_case_insensitive_and_keep_first_spelling() {
        let mut m = EnvMap::new(Flavor::Windows);
        m.set("Path", "a");
        m.set("PATH", "b");
        assert_eq!(m.get("path"), Some("b"));
        assert_eq!(m.name_of("PATH"), Some("Path"));
        assert_eq!(m.len(), 1);
    }

    #[test]
    fn posix_names_are_case_sensitive() {
        let mut m = EnvMap::new(Flavor::Posix);
        m.set("PATH", "a");
        m.set("Path", "b");
        assert_eq!(m.len(), 2);
        assert_eq!(m.get("PATH"), Some("a"));
        assert_eq!(m.get("path"), None);
    }

    #[test]
    fn non_ascii_names_compare_case_insensitively_on_windows() {
        assert!(Flavor::Windows.names_equal("ÄPFEL", "äpfel"));
        assert!(!Flavor::Posix.names_equal("ÄPFEL", "äpfel"));
    }
}
