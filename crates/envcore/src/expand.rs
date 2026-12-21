//! Variable reference expansion for Windows (`%NAME%`) and POSIX (`$NAME`, `${NAME}`) values.

use std::collections::{BTreeMap, BTreeSet};

/// Result of expanding a value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Expansion {
    /// The expanded text.
    pub text: String,
    /// Names that looked like references but were not defined (kept literally in `text`).
    pub unresolved: Vec<String>,
    /// Names that were successfully substituted.
    pub resolved: Vec<String>,
}

/// Returns true when `candidate` looks like a variable reference name rather than ordinary text between two
/// percent signs (e.g. `"100% and 50%"`).
pub fn is_plausible_windows_ref(candidate: &str) -> bool {
    !candidate.is_empty()
        && candidate.len() <= 255
        && candidate
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '(' | ')' | '-' | '.' | '{' | '}' | '$' | '#'))
}

/// Expands `%NAME%` references exactly like `ExpandEnvironmentStringsW`:
/// case-insensitive lookup, a single pass (substituted text is not re-scanned), and when a name is not
/// defined the first `%` is copied and scanning resumes right after it, so the closing `%` may start a
/// new reference (`%UNDEFINED%X%` expands `%X%`).
pub fn expand_windows(input: &str, lookup: impl Fn(&str) -> Option<String>) -> Expansion {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut unresolved = Vec::new();
    let mut resolved = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c != '%' {
            out.push(c);
            i += 1;
            continue;
        }
        let close = chars[i + 1..].iter().position(|&ch| ch == '%').map(|p| p + i + 1);
        if let Some(end) = close {
            let name: String = chars[i + 1..end].iter().collect();
            if !name.is_empty()
                && let Some(value) = lookup(&name)
            {
                out.push_str(&value);
                resolved.push(name);
                i = end + 1;
                continue;
            }
            if is_plausible_windows_ref(&name) && !unresolved.contains(&name) {
                unresolved.push(name);
            }
        }
        out.push('%');
        i += 1;
    }
    Expansion {
        text: out,
        unresolved,
        resolved,
    }
}

/// Lists the plausible `%NAME%` references in a value (syntactic; independent of what is defined).
pub fn windows_references(input: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%'
            && let Some(rel) = chars[i + 1..].iter().position(|&c| c == '%')
        {
            let end = i + 1 + rel;
            let name: String = chars[i + 1..end].iter().collect();
            if is_plausible_windows_ref(&name) {
                if !refs.iter().any(|r: &String| r.eq_ignore_ascii_case(&name)) {
                    refs.push(name);
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    refs
}

fn is_posix_name_start(c: char) -> bool {
    c == '_' || c.is_ascii_alphabetic()
}

fn is_posix_name_char(c: char) -> bool {
    c == '_' || c.is_ascii_alphanumeric()
}

/// Expands `$NAME` and `${NAME}` references in text that follows double-quote rules (`\$`, `\\`, `\"` and
/// `` \` `` are unescaped). Unknown names expand to the empty string, as in a shell, but are reported in
/// `unresolved`. Constructs the display expander does not evaluate (`${X:-y}`, `$(cmd)`, `$1`) are copied
/// verbatim.
pub fn expand_posix(input: &str, lookup: impl Fn(&str) -> Option<String>) -> Expansion {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut unresolved = Vec::new();
    let mut resolved = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() && matches!(chars[i + 1], '$' | '\\' | '"' | '`') {
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '$' && i + 1 < chars.len() {
            if chars[i + 1] == '{' {
                if let Some(rel) = chars[i + 2..].iter().position(|&ch| ch == '}') {
                    let end = i + 2 + rel;
                    let name: String = chars[i + 2..end].iter().collect();
                    let simple = name.chars().next().is_some_and(is_posix_name_start)
                        && name.chars().all(is_posix_name_char);
                    if simple {
                        match lookup(&name) {
                            Some(v) => {
                                out.push_str(&v);
                                resolved.push(name);
                            }
                            None => {
                                if !unresolved.contains(&name) {
                                    unresolved.push(name);
                                }
                            }
                        }
                        i = end + 1;
                        continue;
                    }
                    // Complex parameter expansion: copy verbatim.
                    out.extend(&chars[i..=end]);
                    i = end + 1;
                    continue;
                }
            } else if is_posix_name_start(chars[i + 1]) {
                let mut end = i + 1;
                while end < chars.len() && is_posix_name_char(chars[end]) {
                    end += 1;
                }
                let name: String = chars[i + 1..end].iter().collect();
                match lookup(&name) {
                    Some(v) => {
                        out.push_str(&v);
                        resolved.push(name);
                    }
                    None => {
                        if !unresolved.contains(&name) {
                            unresolved.push(name);
                        }
                    }
                }
                i = end;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    Expansion {
        text: out,
        unresolved,
        resolved,
    }
}

/// Lists `$NAME` / `${NAME}` references in double-quote-context text.
pub fn posix_references(input: &str) -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::<String>::new());
    let _ = expand_posix(input, |name| {
        let mut f = found.borrow_mut();
        if !f.iter().any(|n| n == name) {
            f.push(name.to_string());
        }
        Some(String::new())
    });
    found.into_inner()
}

/// Finds reference cycles among variables. `refs` maps a variable key to the keys it references
/// (only references to defined variables should be included). Returns each cycle once, as the list of keys
/// in the cycle, starting from the smallest key.
pub fn find_cycles(refs: &BTreeMap<String, Vec<String>>) -> Vec<Vec<String>> {
    // Tarjan's strongly connected components; a component is a cycle when it has more than one node or a
    // self-reference.
    struct State<'a> {
        refs: &'a BTreeMap<String, Vec<String>>,
        index: BTreeMap<&'a str, usize>,
        low: BTreeMap<&'a str, usize>,
        on_stack: BTreeSet<&'a str>,
        stack: Vec<&'a str>,
        next: usize,
        out: Vec<Vec<String>>,
    }

    fn strong<'a>(s: &mut State<'a>, v: &'a str) {
        s.index.insert(v, s.next);
        s.low.insert(v, s.next);
        s.next += 1;
        s.stack.push(v);
        s.on_stack.insert(v);
        if let Some(targets) = s.refs.get(v) {
            for w in targets {
                let Some((w_key, _)) = s.refs.get_key_value(w.as_str()) else {
                    continue;
                };
                let w: &'a str = w_key.as_str();
                if !s.index.contains_key(w) {
                    strong(s, w);
                    let lw = s.low[w];
                    let lv = s.low[v];
                    s.low.insert(v, lv.min(lw));
                } else if s.on_stack.contains(w) {
                    let iw = s.index[w];
                    let lv = s.low[v];
                    s.low.insert(v, lv.min(iw));
                }
            }
        }
        if s.low[v] == s.index[v] {
            let mut comp = Vec::new();
            while let Some(w) = s.stack.pop() {
                s.on_stack.remove(w);
                comp.push(w.to_string());
                if w == v {
                    break;
                }
            }
            let self_loop = comp.len() == 1 && s.refs.get(v).is_some_and(|t| t.iter().any(|x| x == v));
            if comp.len() > 1 || self_loop {
                comp.sort();
                s.out.push(comp);
            }
        }
    }

    let mut s = State {
        refs,
        index: BTreeMap::new(),
        low: BTreeMap::new(),
        on_stack: BTreeSet::new(),
        stack: Vec::new(),
        next: 0,
        out: Vec::new(),
    };
    for key in refs.keys() {
        if !s.index.contains_key(key.as_str()) {
            strong(&mut s, key.as_str());
        }
    }
    s.out.sort();
    s.out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win_env(name: &str) -> Option<String> {
        match name.to_uppercase().as_str() {
            "JAVA_HOME" => Some(r"C:\jdk".into()),
            "X" => Some("x".into()),
            "EMPTY" => Some(String::new()),
            "NESTED" => Some("%X%".into()),
            _ => None,
        }
    }

    #[test]
    fn windows_basic_and_case_insensitive() {
        let e = expand_windows(r"%java_home%\bin;%X%", win_env);
        assert_eq!(e.text, r"C:\jdk\bin;x");
        assert!(e.unresolved.is_empty());
    }

    #[test]
    fn windows_unknown_reference_is_kept_and_rescanned_from_closing_percent() {
        let e = expand_windows("%NOPE%X%", win_env);
        assert_eq!(e.text, "%NOPEx");
        assert_eq!(e.unresolved, vec!["NOPE".to_string()]);
    }

    #[test]
    fn windows_single_pass_does_not_rescan_substituted_text() {
        assert_eq!(expand_windows("%NESTED%", win_env).text, "%X%");
    }

    #[test]
    fn windows_edge_cases() {
        assert_eq!(expand_windows("100%", win_env).text, "100%");
        assert_eq!(expand_windows("%%", win_env).text, "%%");
        assert_eq!(expand_windows("a%EMPTY%b", win_env).text, "ab");
        let e = expand_windows("100% and 50%", win_env);
        assert_eq!(e.text, "100% and 50%");
        assert!(
            e.unresolved.is_empty(),
            "text with spaces is not a plausible reference"
        );
    }

    #[test]
    fn windows_reference_listing() {
        assert_eq!(
            windows_references(r"%A%\%b%;%A%;50% off"),
            vec!["A".to_string(), "b".to_string()]
        );
    }

    #[test]
    fn posix_expansion() {
        let env = |n: &str| match n {
            "HOME" => Some("/home/u".to_string()),
            "PATH" => Some("/usr/bin".to_string()),
            _ => None,
        };
        assert_eq!(
            expand_posix("$HOME/bin:${PATH}", env).text,
            "/home/u/bin:/usr/bin"
        );
        assert_eq!(expand_posix(r"\$HOME", env).text, "$HOME");
        let e = expand_posix("$NOPE/x", env);
        assert_eq!(e.text, "/x");
        assert_eq!(e.unresolved, vec!["NOPE".to_string()]);
        assert_eq!(expand_posix("${X:-d} $1 $(id)", env).text, "${X:-d} $1 $(id)");
        assert_eq!(
            posix_references("$A ${B} $A"),
            vec!["A".to_string(), "B".to_string()]
        );
    }

    #[test]
    fn cycles() {
        let mut refs = BTreeMap::new();
        refs.insert("A".to_string(), vec!["B".to_string()]);
        refs.insert("B".to_string(), vec!["A".to_string()]);
        refs.insert("C".to_string(), vec!["C".to_string()]);
        refs.insert("D".to_string(), vec!["A".to_string(), "MISSING".to_string()]);
        let cycles = find_cycles(&refs);
        assert_eq!(
            cycles,
            vec![vec!["A".to_string(), "B".to_string()], vec!["C".to_string()]]
        );
    }
}
