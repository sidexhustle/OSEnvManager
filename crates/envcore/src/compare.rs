//! Environment comparison: variables, PATH entries and runtime versions between two sides.

use crate::envmap::Flavor;
use crate::pathlist::{PathList, normalize_path};
use std::collections::BTreeMap;

/// One side of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    pub label: String,
    pub flavor: Flavor,
    /// Variables with their values (one value per name; see `definitions` for duplicates).
    pub vars: Vec<(String, String)>,
    /// How many times each variable is defined (e.g. in several files); >1 is reported.
    pub definitions: BTreeMap<String, usize>,
    /// Notes per variable explaining overrides (e.g. "overridden by the user value").
    pub notes: BTreeMap<String, String>,
}

impl Side {
    pub fn new(label: impl Into<String>, flavor: Flavor, vars: Vec<(String, String)>) -> Self {
        Self {
            label: label.into(),
            flavor,
            vars,
            definitions: BTreeMap::new(),
            notes: BTreeMap::new(),
        }
    }

    fn get(&self, name: &str, case_insensitive: bool) -> Option<(&str, &str)> {
        self.vars
            .iter()
            .find(|(n, _)| {
                if case_insensitive {
                    n.eq_ignore_ascii_case(name)
                } else {
                    n == name
                }
            })
            .map(|(n, v)| (n.as_str(), v.as_str()))
    }

    fn path_value(&self) -> Option<&str> {
        self.get(self.flavor.path_var(), self.flavor == Flavor::Windows)
            .map(|(_, v)| v)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffKind {
    Different,
    OnlyLeft,
    OnlyRight,
    Same,
}

impl DiffKind {
    pub fn label(self) -> &'static str {
        match self {
            DiffKind::Different => "Different",
            DiffKind::OnlyLeft => "Only left",
            DiffKind::OnlyRight => "Only right",
            DiffKind::Same => "Same",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarDiff {
    pub name: String,
    pub left: Option<String>,
    pub right: Option<String>,
    pub kind: DiffKind,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathEntryDiff {
    /// Display text (left spelling when present).
    pub entry: String,
    pub left_pos: Option<usize>,
    pub right_pos: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDiff {
    pub runtime: String,
    pub variable: String,
    pub left: Option<String>,
    pub right: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Comparison {
    pub vars: Vec<VarDiff>,
    pub path: Vec<PathEntryDiff>,
    /// Entries present on both sides appear in a different relative order.
    pub path_order_differs: bool,
    pub runtimes: Vec<RuntimeDiff>,
    pub translated_paths: bool,
}

impl Comparison {
    pub fn count(&self, kind: DiffKind) -> usize {
        self.vars.iter().filter(|v| v.kind == kind).count()
    }
}

/// `C:\Users\me` → `/mnt/c/Users/me` (used to compare Windows and WSL paths).
pub fn windows_to_wsl_path(p: &str) -> Option<String> {
    let b = p.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        let rest = p[2..].replace('\\', "/");
        let rest = rest.trim_end_matches('/');
        Some(format!(
            "/mnt/{}{}",
            (b[0] as char).to_ascii_lowercase(),
            if rest.is_empty() { "" } else { rest }
        ))
    } else {
        None
    }
}

/// Extracts a version-looking token from a path such as `C:\Program Files\Java\jdk-17.0.2` → `17.0.2`.
pub fn version_from_path(p: &str) -> Option<String> {
    let last = p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next()?;
    let mut best: Option<String> = None;
    let chars: Vec<char> = last.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let tok: String = chars[start..i]
                .iter()
                .collect::<String>()
                .trim_end_matches('.')
                .to_string();
            if best.as_ref().is_none_or(|b| tok.len() > b.len()) {
                best = Some(tok);
            }
        } else {
            i += 1;
        }
    }
    best
}

const RUNTIME_VARS: &[(&str, &str)] = &[
    ("Java", "JAVA_HOME"),
    ("Maven", "MAVEN_HOME"),
    ("Maven", "M2_HOME"),
    ("Gradle", "GRADLE_HOME"),
    ("Go", "GOROOT"),
    ("Node.js", "NVM_SYMLINK"),
    ("Python", "PYTHONHOME"),
];

pub fn compare(left: &Side, right: &Side, include_same: bool) -> Comparison {
    let ci = left.flavor == Flavor::Windows || right.flavor == Flavor::Windows;
    let cross = left.flavor != right.flavor;
    let mut names: Vec<String> = Vec::new();
    for (n, _) in left.vars.iter().chain(right.vars.iter()) {
        if !names
            .iter()
            .any(|x| if ci { x.eq_ignore_ascii_case(n) } else { x == n })
        {
            names.push(n.clone());
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    let path_name_l = left.flavor.path_var();
    let mut out = Comparison::default();
    for name in names {
        let l = left.get(&name, ci);
        let r = right.get(&name, ci);
        let is_path = name.eq_ignore_ascii_case(path_name_l);
        let kind = match (l, r) {
            (Some((_, a)), Some((_, b))) if a == b => DiffKind::Same,
            (Some(_), Some(_)) => DiffKind::Different,
            (Some(_), None) => DiffKind::OnlyLeft,
            (None, Some(_)) => DiffKind::OnlyRight,
            (None, None) => continue,
        };
        let mut notes = Vec::new();
        if let (Some((ln, _)), Some((rn, _))) = (l, r)
            && ln != rn
        {
            notes.push(format!(
                "Name spelled '{ln}' on the left and '{rn}' on the right."
            ));
        }
        for (side, s) in [("left", left), ("right", right)] {
            let key = s.definitions.iter().find(|(k, _)| {
                if ci {
                    k.eq_ignore_ascii_case(&name)
                } else {
                    *k == &name
                }
            });
            if let Some((_, n)) = key
                && *n > 1
            {
                notes.push(format!("Defined {n} times on the {side} side."));
            }
            if let Some((_, note)) = s.notes.iter().find(|(k, _)| {
                if ci {
                    k.eq_ignore_ascii_case(&name)
                } else {
                    *k == &name
                }
            }) {
                notes.push(format!("{} ({side})", note));
            }
        }
        if is_path && cross {
            notes.push("PATH formats differ between Windows and WSL; see the PATH comparison.".into());
        }
        if kind == DiffKind::Same && !include_same && notes.is_empty() {
            continue;
        }
        out.vars.push(VarDiff {
            name,
            left: l.map(|x| x.1.to_string()),
            right: r.map(|x| x.1.to_string()),
            kind,
            notes,
        });
    }
    out.vars.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    // PATH entry comparison.
    let norm = |flavor: Flavor, e: &str, translate: bool| -> String {
        if translate
            && flavor == Flavor::Windows
            && let Some(t) = windows_to_wsl_path(&crate::pathlist::unquote_entry(e))
        {
            return normalize_path(Flavor::Posix, &t).to_lowercase();
        }
        let n = normalize_path(flavor, e);
        if cross { n.to_lowercase() } else { n }
    };
    let lp = left
        .path_value()
        .map(|v| PathList::parse(v, left.flavor).entries)
        .unwrap_or_default();
    let rp = right
        .path_value()
        .map(|v| PathList::parse(v, right.flavor).entries)
        .unwrap_or_default();
    out.translated_paths = cross;
    let ln: Vec<String> = lp.iter().map(|e| norm(left.flavor, e, cross)).collect();
    let rn: Vec<String> = rp.iter().map(|e| norm(right.flavor, e, cross)).collect();
    for (i, e) in lp.iter().enumerate() {
        if e.trim().is_empty() || ln[..i].contains(&ln[i]) {
            continue;
        }
        out.path.push(PathEntryDiff {
            entry: e.clone(),
            left_pos: Some(i),
            right_pos: rn.iter().position(|x| x == &ln[i]),
        });
    }
    for (j, e) in rp.iter().enumerate() {
        if e.trim().is_empty() || rn[..j].contains(&rn[j]) || ln.contains(&rn[j]) {
            continue;
        }
        out.path.push(PathEntryDiff {
            entry: e.clone(),
            left_pos: None,
            right_pos: Some(j),
        });
    }
    let common: Vec<(usize, usize)> = out
        .path
        .iter()
        .filter_map(|p| Some((p.left_pos?, p.right_pos?)))
        .collect();
    out.path_order_differs = common.windows(2).any(|w| w[1].1 < w[0].1);

    // Runtime homes.
    for (rt, var) in RUNTIME_VARS {
        let l = left.get(var, ci).map(|x| x.1.to_string());
        let r = right.get(var, ci).map(|x| x.1.to_string());
        if l.is_none() && r.is_none() {
            continue;
        }
        let lv = l.as_deref().map(|p| {
            version_from_path(p)
                .map(|v| format!("{v} ({p})"))
                .unwrap_or_else(|| p.to_string())
        });
        let rv = r.as_deref().map(|p| {
            version_from_path(p)
                .map(|v| format!("{v} ({p})"))
                .unwrap_or_else(|| p.to_string())
        });
        out.runtimes.push(RuntimeDiff {
            runtime: rt.to_string(),
            variable: var.to_string(),
            left: lv,
            right: rv,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(label: &str, flavor: Flavor, vars: &[(&str, &str)]) -> Side {
        Side::new(
            label,
            flavor,
            vars.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        )
    }

    #[test]
    fn variable_differences() {
        let l = side(
            "User",
            Flavor::Windows,
            &[("JAVA_HOME", r"C:\jdk-17.0.2"), ("A", "1"), ("Same", "x")],
        );
        let mut r = side(
            "System",
            Flavor::Windows,
            &[("java_home", r"C:\jdk-21"), ("B", "2"), ("SAME", "x")],
        );
        r.definitions.insert("B".into(), 2);
        let c = compare(&l, &r, false);
        assert_eq!(c.count(DiffKind::Different), 1);
        assert_eq!(c.count(DiffKind::OnlyLeft), 1);
        assert_eq!(c.count(DiffKind::OnlyRight), 1);
        assert_eq!(
            c.count(DiffKind::Same),
            1,
            "same value kept because the spelling differs (note)"
        );
        let b = c.vars.iter().find(|v| v.name == "B").unwrap();
        assert!(b.notes.iter().any(|n| n.contains("Defined 2 times")));
        assert_eq!(c.runtimes[0].left.as_deref(), Some(r"17.0.2 (C:\jdk-17.0.2)"));
        assert_eq!(c.runtimes[0].right.as_deref(), Some(r"21 (C:\jdk-21)"));
    }

    #[test]
    fn path_comparison_across_windows_and_wsl() {
        let l = side(
            "Windows",
            Flavor::Windows,
            &[("Path", r"C:\Windows;C:\Tools\bin;C:\OnlyWin")],
        );
        let r = side(
            "WSL",
            Flavor::Posix,
            &[("PATH", "/usr/bin:/mnt/c/tools/bin:/mnt/c/Windows")],
        );
        let c = compare(&l, &r, true);
        assert!(c.translated_paths);
        let tools = c.path.iter().find(|p| p.entry == r"C:\Tools\bin").unwrap();
        assert_eq!(tools.right_pos, Some(1));
        assert!(
            c.path
                .iter()
                .any(|p| p.entry == r"C:\OnlyWin" && p.right_pos.is_none())
        );
        assert!(
            c.path
                .iter()
                .any(|p| p.entry == "/usr/bin" && p.left_pos.is_none())
        );
        assert!(c.path_order_differs);
    }

    #[test]
    fn helpers() {
        assert_eq!(windows_to_wsl_path(r"D:\a\b\"), Some("/mnt/d/a/b".into()));
        assert_eq!(windows_to_wsl_path("/usr"), None);
        assert_eq!(
            version_from_path("/usr/lib/jvm/java-17-openjdk-amd64"),
            Some("17".into())
        );
        assert_eq!(
            version_from_path(r"C:\tools\apache-maven-3.9.6\"),
            Some("3.9.6".into())
        );
        assert_eq!(version_from_path(r"C:\Go"), None);
    }
}
