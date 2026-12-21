//! PATH-style list parsing, serialisation, analysis and editing operations.
//!
//! Round-trip guarantee: `PathList::parse(s, f).to_string() == s` for every input string, so an unmodified list
//! is written back byte-for-byte (empty entries, trailing separators, quotes and references are preserved).

use crate::envmap::Flavor;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathList {
    pub flavor: Flavor,
    pub entries: Vec<String>,
    /// The original text ended with a separator (e.g. `C:\a;`).
    pub trailing_separator: bool,
}

impl PathList {
    pub fn new(flavor: Flavor) -> Self {
        Self {
            flavor,
            entries: Vec::new(),
            trailing_separator: false,
        }
    }

    pub fn parse(raw: &str, flavor: Flavor) -> Self {
        if raw.is_empty() {
            return Self::new(flavor);
        }
        let sep = flavor.list_separator();
        let mut parts = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;
        for c in raw.chars() {
            if flavor == Flavor::Windows && c == '"' {
                in_quotes = !in_quotes;
                current.push(c);
            } else if c == sep && !in_quotes {
                parts.push(std::mem::take(&mut current));
            } else {
                current.push(c);
            }
        }
        parts.push(current);
        let mut trailing_separator = false;
        if parts.len() > 1 && parts.last().is_some_and(|p| p.is_empty()) {
            parts.pop();
            trailing_separator = true;
        }
        Self {
            flavor,
            entries: parts,
            trailing_separator,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl std::fmt::Display for PathList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sep = self.flavor.list_separator().to_string();
        f.write_str(&self.entries.join(&sep))?;
        if self.trailing_separator {
            f.write_str(&sep)?;
        }
        Ok(())
    }
}

/// Returns the entry without surrounding double quotes and whitespace (how programs interpret it).
pub fn unquote_entry(entry: &str) -> String {
    let t = entry.trim();
    t.replace('"', "")
}

/// Canonical form used to detect duplicates: expanded, unquoted, separators unified, trailing separator
/// removed (except for roots) and, on Windows, case-folded.
pub fn normalize_path(flavor: Flavor, expanded: &str) -> String {
    let mut p = unquote_entry(expanded);
    match flavor {
        Flavor::Windows => {
            p = p.replace('/', "\\");
            while p.len() > 3 && p.ends_with('\\') {
                p.pop();
            }
            if p.len() == 2 && p.ends_with(':') {
                p.push('\\');
            }
            p.to_uppercase()
        }
        Flavor::Posix => {
            while p.contains("//") {
                p = p.replace("//", "/");
            }
            while p.len() > 1 && p.ends_with('/') {
                p.pop();
            }
            p
        }
    }
}

/// Is this entry a self-reference to the variable being defined (`$PATH`, `${PATH}`, `%PATH%`)?
pub fn is_self_reference(flavor: Flavor, entry: &str, var_name: &str) -> bool {
    let e = entry.trim();
    match flavor {
        Flavor::Posix => e == format!("${var_name}") || e == format!("${{{var_name}}}"),
        Flavor::Windows => e.eq_ignore_ascii_case(&format!("%{var_name}%")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryAnalysis {
    pub index: usize,
    pub raw: String,
    pub expanded: String,
    pub normalized: String,
    pub empty: bool,
    pub quoted: bool,
    /// Leading/trailing whitespace that some tools do not trim.
    pub padded: bool,
    pub unresolved: Vec<String>,
    /// `Some(false)` when the directory is known not to exist; `None` when unknown (e.g. not checked).
    pub exists: Option<bool>,
    /// Index of the first earlier entry pointing to the same directory.
    pub duplicate_of: Option<usize>,
    /// The entry refers to the variable's previous value (`$PATH`).
    pub self_reference: bool,
}

impl EntryAnalysis {
    pub fn is_missing(&self) -> bool {
        self.exists == Some(false) && !self.empty && !self.self_reference && self.unresolved.is_empty()
    }

    pub fn has_problem(&self) -> bool {
        self.empty || self.is_missing() || self.duplicate_of.is_some() || !self.unresolved.is_empty()
    }
}

/// Analyses each entry. `expand` returns the expanded text plus unresolved reference names; `exists`
/// answers whether an (expanded, unquoted) directory exists, or `None` if unknown.
pub fn analyze(
    list: &PathList,
    var_name: &str,
    expand: impl Fn(&str) -> (String, Vec<String>),
    exists: impl Fn(&str) -> Option<bool>,
) -> Vec<EntryAnalysis> {
    let mut first_seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::with_capacity(list.entries.len());
    for (index, raw) in list.entries.iter().enumerate() {
        let self_reference = is_self_reference(list.flavor, raw, var_name);
        let empty = raw.trim().is_empty();
        let (expanded, unresolved) = if self_reference {
            (raw.clone(), Vec::new())
        } else {
            expand(raw)
        };
        let normalized = normalize_path(list.flavor, &expanded);
        let exists = if empty || self_reference {
            None
        } else {
            exists(&unquote_entry(&expanded))
        };
        let duplicate_of = if empty || self_reference {
            None
        } else {
            match first_seen.get(&normalized) {
                Some(&i) => Some(i),
                None => {
                    first_seen.insert(normalized.clone(), index);
                    None
                }
            }
        };
        out.push(EntryAnalysis {
            index,
            raw: raw.clone(),
            expanded,
            normalized,
            empty,
            quoted: raw.contains('"'),
            padded: !empty && raw.trim() != raw,
            unresolved,
            exists,
            duplicate_of,
            self_reference,
        });
    }
    out
}

/// Editing operations on a list of entries. All operations are pure and return the new selection.
pub mod ops {
    use super::*;

    /// Moves the selected entries one position up, keeping their relative order. Returns the new selection.
    pub fn move_up(entries: &mut [String], selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut sel: Vec<usize> = selected.iter().copied().filter(|&i| i < entries.len()).collect();
        sel.sort_unstable();
        let mut new_sel = BTreeSet::new();
        let mut blocked = 0usize; // first index that may still move
        for &i in &sel {
            if i > blocked && !new_sel.contains(&(i - 1)) {
                entries.swap(i, i - 1);
                new_sel.insert(i - 1);
            } else {
                new_sel.insert(i);
                blocked = i + 1;
            }
        }
        new_sel
    }

    /// Moves the selected entries one position down. Returns the new selection.
    pub fn move_down(entries: &mut [String], selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        let len = entries.len();
        let mut sel: Vec<usize> = selected.iter().copied().filter(|&i| i < len).collect();
        sel.sort_unstable_by(|a, b| b.cmp(a));
        let mut new_sel = BTreeSet::new();
        let mut limit = len; // entries at or beyond `limit` cannot move
        for &i in &sel {
            if i + 1 < limit && !new_sel.contains(&(i + 1)) {
                entries.swap(i, i + 1);
                new_sel.insert(i + 1);
            } else {
                new_sel.insert(i);
                limit = i;
            }
        }
        new_sel
    }

    /// Moves the selected entries so that they are inserted before the entry currently at `target`
    /// (`target == len` appends). Used by drag and drop. Returns the new selection.
    pub fn move_to(entries: &mut Vec<String>, selected: &BTreeSet<usize>, target: usize) -> BTreeSet<usize> {
        let len = entries.len();
        let sel: Vec<usize> = selected.iter().copied().filter(|&i| i < len).collect();
        if sel.is_empty() {
            return BTreeSet::new();
        }
        let target = target.min(len);
        let moving: Vec<String> = sel.iter().map(|&i| entries[i].clone()).collect();
        let before_target = sel.iter().filter(|&&i| i < target).count();
        let mut remaining: Vec<String> = Vec::with_capacity(len);
        for (i, e) in entries.iter().enumerate() {
            if !selected.contains(&i) {
                remaining.push(e.clone());
            }
        }
        let insert_at = target - before_target;
        let count = moving.len();
        remaining.splice(insert_at..insert_at, moving);
        *entries = remaining;
        (insert_at..insert_at + count).collect()
    }

    pub fn move_to_top(entries: &mut Vec<String>, selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        move_to(entries, selected, 0)
    }

    pub fn move_to_bottom(entries: &mut Vec<String>, selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        let len = entries.len();
        move_to(entries, selected, len)
    }

    /// Removes the selected entries.
    pub fn remove(entries: &mut Vec<String>, selected: &BTreeSet<usize>) {
        let mut i = 0usize;
        entries.retain(|_| {
            let keep = !selected.contains(&i);
            i += 1;
            keep
        });
    }

    /// Indices that are exact duplicates (by normalised form) of an earlier entry.
    pub fn duplicate_indices(analysis: &[EntryAnalysis]) -> BTreeSet<usize> {
        analysis
            .iter()
            .filter(|a| a.duplicate_of.is_some())
            .map(|a| a.index)
            .collect()
    }

    /// Indices of entries whose directory is known to be missing, plus empty entries.
    pub fn missing_or_empty_indices(analysis: &[EntryAnalysis]) -> BTreeSet<usize> {
        analysis
            .iter()
            .filter(|a| a.is_missing() || a.empty)
            .map(|a| a.index)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::ops::*;
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn round_trip_is_byte_identical() {
        for raw in [
            "",
            ";",
            ";;",
            r"C:\a",
            r"C:\a;",
            r"C:\a;;C:\b",
            r"%JAVA_HOME%\bin;C:\x;",
            r#""C:\Program Files;odd";C:\y"#,
            r" C:\padded ;C:\b",
        ] {
            assert_eq!(
                PathList::parse(raw, Flavor::Windows).to_string(),
                raw,
                "windows {raw:?}"
            );
        }
        for raw in ["", ":", "/usr/bin:/bin", "$HOME/bin:$PATH", "/a::/b:"] {
            assert_eq!(
                PathList::parse(raw, Flavor::Posix).to_string(),
                raw,
                "posix {raw:?}"
            );
        }
    }

    #[test]
    fn quoted_semicolon_does_not_split() {
        let l = PathList::parse(r#""C:\a;b";C:\c"#, Flavor::Windows);
        assert_eq!(l.entries, s(&[r#""C:\a;b""#, r"C:\c"]));
    }

    #[test]
    fn normalization() {
        assert_eq!(normalize_path(Flavor::Windows, r"c:\Tools\\"), r"C:\TOOLS");
        assert_eq!(
            normalize_path(Flavor::Windows, r#""C:\Program Files\X\""#),
            r"C:\PROGRAM FILES\X"
        );
        assert_eq!(normalize_path(Flavor::Windows, "C:/a/b/"), r"C:\A\B");
        assert_eq!(normalize_path(Flavor::Windows, r"C:\"), r"C:\");
        assert_eq!(normalize_path(Flavor::Windows, "C:"), r"C:\");
        assert_eq!(normalize_path(Flavor::Posix, "/usr//bin/"), "/usr/bin");
        assert_eq!(normalize_path(Flavor::Posix, "/"), "/");
    }

    #[test]
    fn analysis_flags() {
        let list = PathList::parse(
            r"%JAVA_HOME%\bin;;C:\jdk\bin\;%NOPE%\x;C:\gone; C:\pad",
            Flavor::Windows,
        );
        let a = analyze(
            &list,
            "Path",
            |raw| {
                let e = crate::expand::expand_windows(raw, |n| {
                    n.eq_ignore_ascii_case("JAVA_HOME").then(|| r"C:\jdk".to_string())
                });
                (e.text, e.unresolved)
            },
            |p| Some(!p.contains("gone")),
        );
        assert_eq!(a[0].expanded, r"C:\jdk\bin");
        assert!(a[1].empty);
        assert_eq!(a[2].duplicate_of, Some(0));
        assert_eq!(a[3].unresolved, vec!["NOPE".to_string()]);
        assert!(a[4].is_missing());
        assert!(a[5].padded);
        assert!(!a[0].has_problem());
    }

    #[test]
    fn posix_self_reference() {
        let list = PathList::parse("$HOME/bin:$PATH:${PATH}", Flavor::Posix);
        let a = analyze(&list, "PATH", |r| (r.to_string(), vec![]), |_| Some(true));
        assert!(!a[0].self_reference);
        assert!(a[1].self_reference && a[2].self_reference);
        assert_eq!(a[2].duplicate_of, None);
    }

    #[test]
    fn move_up_down_groups() {
        let mut e = s(&["a", "b", "c", "d"]);
        let sel = move_up(&mut e, &BTreeSet::from([0, 2]));
        assert_eq!(e, s(&["a", "c", "b", "d"]));
        assert_eq!(sel, BTreeSet::from([0, 1]));
        let sel = move_up(&mut e, &sel);
        assert_eq!(e, s(&["a", "c", "b", "d"]), "blocked at top");
        assert_eq!(sel, BTreeSet::from([0, 1]));
        let mut e = s(&["a", "b", "c", "d"]);
        let sel = move_down(&mut e, &BTreeSet::from([1, 3]));
        assert_eq!(e, s(&["a", "c", "b", "d"]));
        assert_eq!(sel, BTreeSet::from([2, 3]));
    }

    #[test]
    fn move_to_for_drag_and_drop() {
        let mut e = s(&["a", "b", "c", "d", "e"]);
        let sel = move_to(&mut e, &BTreeSet::from([3]), 1);
        assert_eq!(e, s(&["a", "d", "b", "c", "e"]));
        assert_eq!(sel, BTreeSet::from([1]));
        let mut e = s(&["a", "b", "c", "d", "e"]);
        let sel = move_to(&mut e, &BTreeSet::from([0, 1]), 4);
        assert_eq!(e, s(&["c", "d", "a", "b", "e"]));
        assert_eq!(sel, BTreeSet::from([2, 3]));
        let mut e = s(&["a", "b", "c"]);
        let sel = move_to_bottom(&mut e, &BTreeSet::from([0]));
        assert_eq!(e, s(&["b", "c", "a"]));
        assert_eq!(sel, BTreeSet::from([2]));
    }

    #[test]
    fn remove_selected() {
        let mut e = s(&["a", "b", "c"]);
        remove(&mut e, &BTreeSet::from([0, 2]));
        assert_eq!(e, s(&["b"]));
    }
}
