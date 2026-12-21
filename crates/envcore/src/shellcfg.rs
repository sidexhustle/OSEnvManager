//! Parsing and minimal-change editing of POSIX shell start-up files (`~/.profile`, `~/.bashrc`, `~/.zshenv`,
//! `/etc/profile.d/*.sh`, `/etc/environment`, …) used by WSL distributions.
//!
//! Design rules:
//! * Every byte that is not part of an edited statement is preserved (comments, formatting, unrelated code,
//!   line endings, missing final newline).
//! * Only *simple* top-level definitions are editable: `export NAME=value`, `NAME=value`, `declare -x NAME=value`
//!   and `/etc/environment` lines. Anything inside `if`/`case`/loops/functions/subshells, lines with several
//!   assignments, or values using command substitution are reported read-only with a reason.
//! * New values are rendered so that they can never run commands: in *expand* mode only `$NAME`/`${NAME}`
//!   references stay active (everything else is escaped); in *literal* mode the value is single-quoted.

use crate::expand::expand_posix;
use std::ops::Range;

pub const BLOCK_BEGIN: &str = "# >>> OS Environment Manager >>>";
pub const BLOCK_END: &str = "# <<< OS Environment Manager <<<";
pub const BLOCK_NOTE: &str =
    "# Variables added by OS Environment Manager. You can edit them here or in the application.";
/// File the application fully manages for system-wide variables.
pub const SYSTEM_MANAGED_FILE: &str = "/etc/profile.d/osenvmanager.sh";

/// How a start-up file is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileSyntax {
    /// POSIX/bash/zsh shell script.
    Shell,
    /// `/etc/environment` (pam_env `KEY=VALUE` lines, no expansion).
    PamEnvironment,
    /// fish configuration (displayed read-only).
    Fish,
}

/// One segment of a parsed shell value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Lit(String),
    /// `$NAME` or `${NAME}`.
    Var(String),
    /// Anything the application does not evaluate: `$(…)`, backticks, `${X:-y}`, `$1`, `~` expansion, globs.
    Complex(String),
}

/// A parsed value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShellValue {
    pub segments: Vec<Seg>,
}

impl ShellValue {
    pub fn is_static(&self) -> bool {
        self.segments.iter().all(|s| matches!(s, Seg::Lit(_)))
    }

    pub fn has_complex(&self) -> bool {
        self.segments.iter().any(|s| matches!(s, Seg::Complex(_)))
    }

    /// The literal value when it contains no references.
    pub fn literal(&self) -> Option<String> {
        self.is_static().then(|| {
            self.segments
                .iter()
                .map(|s| if let Seg::Lit(l) = s { l.as_str() } else { "" })
                .collect()
        })
    }

    /// Text in *expand-mode* syntax: literals with `$`, `\`, `"` and `` ` `` escaped, references as `${NAME}`
    /// or `$NAME`. This is what the editor shows and what [`render_value`] accepts back.
    pub fn to_editable(&self) -> String {
        let mut out = String::new();
        for (i, s) in self.segments.iter().enumerate() {
            match s {
                Seg::Lit(l) => {
                    for c in l.chars() {
                        if matches!(c, '$' | '\\' | '"' | '`') {
                            out.push('\\');
                        }
                        out.push(c);
                    }
                }
                Seg::Var(n) => {
                    let next_is_name_char = match self.segments.get(i + 1) {
                        Some(Seg::Lit(l)) => l
                            .chars()
                            .next()
                            .is_some_and(|c| c == '_' || c.is_ascii_alphanumeric()),
                        _ => false,
                    };
                    if next_is_name_char {
                        out.push_str(&format!("${{{n}}}"));
                    } else {
                        out.push('$');
                        out.push_str(n);
                    }
                }
                Seg::Complex(c) => out.push_str(c),
            }
        }
        out
    }

    /// Expands references with `lookup` (unknown names become empty, as in a shell).
    pub fn expand(&self, lookup: impl Fn(&str) -> Option<String>) -> (String, Vec<String>) {
        let mut out = String::new();
        let mut unresolved = Vec::new();
        for s in &self.segments {
            match s {
                Seg::Lit(l) => out.push_str(l),
                Seg::Var(n) => match lookup(n) {
                    Some(v) => out.push_str(&v),
                    None => {
                        if !unresolved.contains(n) {
                            unresolved.push(n.clone());
                        }
                    }
                },
                Seg::Complex(c) => out.push_str(c),
            }
        }
        (out, unresolved)
    }

    pub fn references(&self) -> Vec<String> {
        let mut v = Vec::new();
        for s in &self.segments {
            if let Seg::Var(n) = s
                && !v.contains(n)
            {
                v.push(n.clone());
            }
        }
        v
    }

    fn push_lit(&mut self, c: char) {
        if let Some(Seg::Lit(l)) = self.segments.last_mut() {
            l.push(c);
        } else {
            self.segments.push(Seg::Lit(c.to_string()));
        }
    }

    fn push_lit_str(&mut self, s: &str) {
        for c in s.chars() {
            self.push_lit(c);
        }
    }
}

/// Kind of definition statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    /// `export NAME=value`
    Export,
    /// `NAME=value` (an environment variable only if exported somewhere)
    Assign,
    /// `declare -x NAME=value` / `typeset -x NAME=value`
    Declare,
    /// `/etc/environment` line
    PamEnv,
    /// fish `set -x NAME value`
    FishSet,
}

/// A variable definition found in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellDef {
    pub name: String,
    pub kind: DefKind,
    /// 1-based line number of the statement.
    pub line: usize,
    /// Byte range of the whole statement.
    pub stmt: Range<usize>,
    /// Byte range of the value text (after `=`); empty range for `NAME=`.
    pub value_span: Range<usize>,
    pub raw_value: String,
    pub value: ShellValue,
    /// Statement is the only thing on its line(s) (apart from whitespace and a trailing comment).
    pub whole_line: bool,
    pub conditional: bool,
    pub in_managed_block: bool,
    /// Why the definition cannot be edited in place, if it cannot.
    pub readonly_reason: Option<String>,
}

impl ShellDef {
    pub fn editable(&self) -> bool {
        self.readonly_reason.is_none()
    }
}

/// Result of parsing a file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedFile {
    pub defs: Vec<ShellDef>,
    /// Names exported by a bare `export NAME` (or `declare -x NAME`) statement.
    pub exported_names: Vec<String>,
    /// Byte range of the managed block (from the begin marker line start to the end marker line end).
    pub managed_block: Option<Range<usize>>,
    /// Non-fatal parse problems; when present every definition is read-only.
    pub problems: Vec<String>,
}

impl ParsedFile {
    /// Definitions that are environment variables: exported ones, or plain assignments of names that are
    /// exported elsewhere or present in `effective_names`.
    pub fn env_defs<'a>(
        &'a self,
        is_effective: impl Fn(&str) -> bool + 'a,
    ) -> impl Iterator<Item = &'a ShellDef> + 'a {
        self.defs.iter().filter(move |d| {
            d.kind != DefKind::Assign || self.exported_names.contains(&d.name) || is_effective(&d.name)
        })
    }
}

fn is_name_start(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphabetic()
}

fn is_name_char(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphanumeric()
}

/// Splits `NAME=value` into the name and the byte offset of the value, if the word is an assignment.
fn split_assignment(word: &str) -> Option<(&str, usize)> {
    let b = word.as_bytes();
    if b.is_empty() || !is_name_start(b[0]) {
        return None;
    }
    let mut i = 1;
    while i < b.len() && is_name_char(b[i]) {
        i += 1;
    }
    // `NAME+=value` (append) is deliberately not treated as a plain definition.
    if i < b.len() && b[i] == b'=' {
        Some((&word[..i], i + 1))
    } else {
        None
    }
}

/// Parses one shell word (value part) into segments. Never fails: unknown constructs become `Complex`.
pub fn parse_value(raw: &str) -> ShellValue {
    let b = raw.as_bytes();
    let mut v = ShellValue::default();
    let mut i = 0;
    let mut first = true;
    while i < b.len() {
        let c = b[i];
        match c {
            b'\'' => {
                let end = raw[i + 1..].find('\'').map(|p| i + 1 + p).unwrap_or(b.len());
                v.push_lit_str(&raw[i + 1..end]);
                i = (end + 1).min(b.len());
            }
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\'
                        && i + 1 < b.len()
                        && matches!(b[i + 1], b'$' | b'\\' | b'"' | b'`' | b'\n')
                    {
                        if b[i + 1] != b'\n' {
                            v.push_lit(b[i + 1] as char);
                        }
                        i += 2;
                    } else if b[i] == b'$' || b[i] == b'`' {
                        i = parse_dollar(raw, i, &mut v);
                    } else {
                        let ch = raw[i..].chars().next().unwrap_or('\u{FFFD}');
                        v.push_lit(ch);
                        i += ch.len_utf8();
                    }
                }
                i += 1;
            }
            b'\\' => {
                if i + 1 < b.len() {
                    let ch = raw[i + 1..].chars().next().unwrap_or('\\');
                    if ch != '\n' {
                        v.push_lit(ch);
                    }
                    i += 1 + ch.len_utf8();
                } else {
                    i += 1;
                }
            }
            b'$' | b'`' => {
                if c == b'$' && i + 1 < b.len() && b[i + 1] == b'\'' {
                    // ANSI-C quoting: keep as complex to avoid misinterpreting escapes.
                    let end = find_ansi_end(raw, i + 2);
                    v.segments.push(Seg::Complex(raw[i..end].to_string()));
                    i = end;
                } else {
                    i = parse_dollar(raw, i, &mut v);
                }
            }
            b'~' if first => {
                // Tilde expansion at the start of an unquoted word.
                let end = raw[i..].find(['/', ':']).map(|p| i + p).unwrap_or(b.len());
                v.segments.push(Seg::Complex(raw[i..end].to_string()));
                i = end;
            }
            b'*' | b'?' | b'[' => {
                v.segments.push(Seg::Complex((c as char).to_string()));
                i += 1;
            }
            _ => {
                let ch = raw[i..].chars().next().unwrap_or('\u{FFFD}');
                v.push_lit(ch);
                i += ch.len_utf8();
            }
        }
        first = false;
    }
    v
}

fn find_ansi_end(raw: &str, mut i: usize) -> usize {
    let b = raw.as_bytes();
    while i < b.len() {
        if b[i] == b'\\' {
            i += 2;
            continue;
        }
        if b[i] == b'\'' {
            return i + 1;
        }
        i += 1;
    }
    b.len()
}

/// Parses a `$…` or backtick construct starting at `i`; returns the index after it.
fn parse_dollar(raw: &str, i: usize, v: &mut ShellValue) -> usize {
    let b = raw.as_bytes();
    if b[i] == b'`' {
        let end = scan_backtick(b, i);
        v.segments.push(Seg::Complex(raw[i..end].to_string()));
        return end;
    }
    if i + 1 >= b.len() {
        v.push_lit('$');
        return i + 1;
    }
    match b[i + 1] {
        b'{' => {
            let end = scan_braces(b, i + 1);
            let inner = &raw[i + 2..end.saturating_sub(1).max(i + 2)];
            let simple =
                !inner.is_empty() && is_name_start(inner.as_bytes()[0]) && inner.bytes().all(is_name_char);
            if simple {
                v.segments.push(Seg::Var(inner.to_string()));
            } else {
                v.segments.push(Seg::Complex(raw[i..end].to_string()));
            }
            end
        }
        b'(' => {
            let end = scan_parens(b, i + 1);
            v.segments.push(Seg::Complex(raw[i..end].to_string()));
            end
        }
        c if is_name_start(c) => {
            let mut end = i + 1;
            while end < b.len() && is_name_char(b[end]) {
                end += 1;
            }
            v.segments.push(Seg::Var(raw[i + 1..end].to_string()));
            end
        }
        c if c.is_ascii_digit() || matches!(c, b'@' | b'*' | b'#' | b'?' | b'-' | b'$' | b'!') => {
            v.segments.push(Seg::Complex(raw[i..i + 2].to_string()));
            i + 2
        }
        _ => {
            v.push_lit('$');
            i + 1
        }
    }
}

/// Index after the matching `}` for a `{` at `open`.
fn scan_braces(b: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'\'' => i = skip_single(b, i),
            b'"' => i = skip_double(b, i),
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// Index after the matching `)` for a `(` at `open`.
fn scan_parens(b: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'\'' => i = skip_single(b, i),
            b'"' => i = skip_double(b, i),
            b'`' => i = scan_backtick(b, i) - 1,
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// Index after the closing backtick for a backtick at `open`.
fn scan_backtick(b: &[u8], open: usize) -> usize {
    let mut i = open + 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'`' => return i + 1,
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// Returns the index of the closing single quote (or end).
fn skip_single(b: &[u8], open: usize) -> usize {
    let mut i = open + 1;
    while i < b.len() && b[i] != b'\'' {
        i += 1;
    }
    i.min(b.len().saturating_sub(1)).max(open)
}

/// Returns the index of the closing double quote (or end).
fn skip_double(b: &[u8], open: usize) -> usize {
    let mut i = open + 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'"' => return i,
            b'$' if i + 1 < b.len() && b[i + 1] == b'(' => i = scan_parens(b, i + 1) - 1,
            b'$' if i + 1 < b.len() && b[i + 1] == b'{' => i = scan_braces(b, i + 1) - 1,
            b'`' => i = scan_backtick(b, i) - 1,
            _ => {}
        }
        i += 1;
    }
    b.len().saturating_sub(1).max(open)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Word(Range<usize>),
    /// `;`, `&&`, `||`, `|`, `&`, `;;`, newline
    Sep,
    Open,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    If,
    Loop,
    Case,
    Brace,
    Subshell,
}

struct Lexer<'a> {
    src: &'a str,
    b: &'a [u8],
    i: usize,
    heredocs: Vec<(String, bool)>,
    problems: Vec<String>,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            b: src.as_bytes(),
            i: 0,
            heredocs: Vec::new(),
            problems: Vec::new(),
        }
    }

    fn skip_heredoc_bodies(&mut self) {
        let docs = std::mem::take(&mut self.heredocs);
        for (delim, strip_tabs) in docs {
            loop {
                if self.i >= self.b.len() {
                    self.problems
                        .push(format!("Here-document '{delim}' is not terminated."));
                    return;
                }
                let line_end = self.src[self.i..]
                    .find('\n')
                    .map(|p| self.i + p)
                    .unwrap_or(self.b.len());
                let mut line = &self.src[self.i..line_end];
                line = line.strip_suffix('\r').unwrap_or(line);
                if strip_tabs {
                    line = line.trim_start_matches('\t');
                }
                self.i = (line_end + 1).min(self.b.len());
                if line == delim {
                    break;
                }
            }
        }
    }

    fn next(&mut self) -> Option<Tok> {
        loop {
            if self.i >= self.b.len() {
                return None;
            }
            let c = self.b[self.i];
            match c {
                b' ' | b'\t' | b'\r' => self.i += 1,
                b'\\' if self.i + 1 < self.b.len() && self.b[self.i + 1] == b'\n' => self.i += 2,
                b'\\'
                    if self.i + 2 < self.b.len()
                        && self.b[self.i + 1] == b'\r'
                        && self.b[self.i + 2] == b'\n' =>
                {
                    self.i += 3
                }
                b'#' => {
                    while self.i < self.b.len() && self.b[self.i] != b'\n' {
                        self.i += 1;
                    }
                }
                b'\n' => {
                    self.i += 1;
                    self.skip_heredoc_bodies();
                    return Some(Tok::Sep);
                }
                b';' | b'&' | b'|' => {
                    self.i += 1;
                    if self.i < self.b.len() && (self.b[self.i] == c || (c == b'|' && self.b[self.i] == b'&'))
                    {
                        self.i += 1;
                    }
                    return Some(Tok::Sep);
                }
                b'(' => {
                    self.i += 1;
                    return Some(Tok::Open);
                }
                b')' => {
                    self.i += 1;
                    return Some(Tok::Close);
                }
                b'<' | b'>' => {
                    // Redirection operator; here-documents need their bodies skipped.
                    let start = self.i;
                    while self.i < self.b.len() && matches!(self.b[self.i], b'<' | b'>' | b'&' | b'|' | b'-')
                    {
                        self.i += 1;
                    }
                    let op = &self.src[start..self.i];
                    if op.starts_with("<<") && !op.starts_with("<<<") {
                        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t') {
                            self.i += 1;
                        }
                        let ws = self.i;
                        let we = self.word_end(ws);
                        let delim: String = self.src[ws..we]
                            .chars()
                            .filter(|c| !matches!(c, '\'' | '"' | '\\'))
                            .collect();
                        self.i = we;
                        if !delim.is_empty() {
                            self.heredocs.push((delim, op.ends_with('-')));
                        }
                    }
                    // Redirections are not command words; continue lexing.
                }
                _ => {
                    let start = self.i;
                    let end = self.word_end(start);
                    self.i = end.max(start + 1);
                    return Some(Tok::Word(start..self.i));
                }
            }
        }
    }

    fn word_end(&mut self, start: usize) -> usize {
        let b = self.b;
        let mut i = start;
        while i < b.len() {
            match b[i] {
                b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'<' | b'>' | b')' => break,
                b'\r' if i + 1 < b.len() && b[i + 1] == b'\n' => break,
                b'(' => {
                    // `name(` is a function header (`f()`), `=(` an array assignment; stop at the paren.
                    break;
                }
                b'\\' => i += 2,
                b'\'' => {
                    let close = skip_single(b, i);
                    if close >= b.len() - 1 && b[close] != b'\'' {
                        self.problems.push("Unterminated single quote.".into());
                    }
                    i = close + 1;
                }
                b'"' => {
                    let close = skip_double(b, i);
                    if b.get(close) != Some(&b'"') || close == i {
                        self.problems.push("Unterminated double quote.".into());
                    }
                    i = close + 1;
                }
                b'`' => i = scan_backtick(b, i),
                b'$' if i + 1 < b.len() && b[i + 1] == b'(' => i = scan_parens(b, i + 1),
                b'$' if i + 1 < b.len() && b[i + 1] == b'{' => i = scan_braces(b, i + 1),
                _ => i += 1,
            }
        }
        i.min(b.len())
    }
}

fn line_of(src: &str, offset: usize) -> usize {
    src[..offset.min(src.len())]
        .bytes()
        .filter(|&c| c == b'\n')
        .count()
        + 1
}

fn line_start(src: &str, offset: usize) -> usize {
    src[..offset].rfind('\n').map(|p| p + 1).unwrap_or(0)
}

fn line_end(src: &str, offset: usize) -> usize {
    src[offset..].find('\n').map(|p| offset + p).unwrap_or(src.len())
}

/// Is the statement alone on its lines (only whitespace before; whitespace or a comment after)?
fn is_whole_line(src: &str, stmt: &Range<usize>) -> bool {
    let ls = line_start(src, stmt.start);
    let before_ok = src[ls..stmt.start].trim().is_empty();
    let le = line_end(src, stmt.end);
    let after = src[stmt.end..le].trim();
    before_ok && (after.is_empty() || after.starts_with('#'))
}

fn find_managed_block(src: &str) -> Option<Range<usize>> {
    let mut begin = None;
    let mut offset = 0;
    for line in src.split_inclusive('\n') {
        let t = line.trim_end_matches(['\n', '\r']).trim();
        if t == BLOCK_BEGIN && begin.is_none() {
            begin = Some(offset);
        } else if t == BLOCK_END
            && let Some(b) = begin
        {
            return Some(b..offset + line.len());
        }
        offset += line.len();
    }
    None
}

/// Parses a shell start-up file.
pub fn parse_shell(src: &str) -> ParsedFile {
    let mut out = ParsedFile {
        managed_block: find_managed_block(src),
        ..Default::default()
    };
    let mut lx = Lexer::new(src);
    let mut stack: Vec<Block> = Vec::new();
    let mut cmd: Vec<Range<usize>> = Vec::new();
    let mut cmd_starts_line_after_sep = true;
    let mut pending_defs: Vec<ShellDef> = Vec::new();

    // Processes the words of one simple command.
    let finish = |cmd: &mut Vec<Range<usize>>,
                  stack: &mut Vec<Block>,
                  out: &mut ParsedFile,
                  defs: &mut Vec<ShellDef>| {
        let words: Vec<Range<usize>> = std::mem::take(cmd);
        if words.is_empty() {
            return;
        }
        let mut idx = 0;
        // Leading reserved words.
        while idx < words.len() {
            let w = &src[words[idx].clone()];
            match w {
                "then" | "do" | "else" | "!" | "time" => idx += 1,
                "elif" | "if" => {
                    if w == "if" {
                        stack.push(Block::If);
                    }
                    // The condition is a command; definitions in it are conditional anyway.
                    idx += 1;
                }
                "while" | "until" | "for" | "select" => {
                    stack.push(Block::Loop);
                    return;
                }
                "case" => {
                    // Multi-line header (`case x` newline `in`) — rare; treat the block as opened here.
                    stack.push(Block::Case);
                    return;
                }
                "fi" => {
                    while let Some(b) = stack.pop() {
                        if b == Block::If {
                            break;
                        }
                    }
                    idx += 1;
                }
                "done" => {
                    while let Some(b) = stack.pop() {
                        if b == Block::Loop {
                            break;
                        }
                    }
                    idx += 1;
                }
                "esac" => {
                    while let Some(b) = stack.pop() {
                        if b == Block::Case {
                            break;
                        }
                    }
                    idx += 1;
                }
                "{" => {
                    stack.push(Block::Brace);
                    idx += 1;
                }
                "}" => {
                    while let Some(b) = stack.pop() {
                        if b == Block::Brace {
                            break;
                        }
                    }
                    idx += 1;
                }
                "function" => {
                    // `function name {` — the brace is handled as the next word.
                    idx += 2;
                }
                _ => break,
            }
        }
        if idx >= words.len() {
            return;
        }
        let conditional = !stack.is_empty();
        let rest = &words[idx..];
        let first = &src[rest[0].clone()];
        let stmt = rest[0].start..rest[rest.len() - 1].end;
        let whole_line = is_whole_line(src, &stmt);
        let make =
            |name: &str, kind: DefKind, word: &Range<usize>, value_off: usize, multi: bool| -> ShellDef {
                let value_span = word.start + value_off..word.end;
                let raw_value = src[value_span.clone()].to_string();
                let value = parse_value(&raw_value);
                let readonly_reason = if conditional {
                    Some(
                        "Defined inside a conditional block, loop or function; edit the file manually."
                            .to_string(),
                    )
                } else if multi {
                    Some("Several variables are set in one statement; edit the file manually.".to_string())
                } else if value.has_complex() {
                    Some("The value uses command substitution or advanced shell expansion.".to_string())
                } else if raw_value.contains('\n') {
                    Some("The value spans several lines.".to_string())
                } else {
                    None
                };
                ShellDef {
                    name: name.to_string(),
                    kind,
                    line: line_of(src, stmt.start),
                    stmt: stmt.clone(),
                    value_span,
                    raw_value,
                    value,
                    whole_line,
                    conditional,
                    in_managed_block: false,
                    readonly_reason,
                }
            };
        match first {
            "export" | "declare" | "typeset" => {
                let kind = if first == "export" {
                    DefKind::Export
                } else {
                    DefKind::Declare
                };
                let mut exported = first == "export";
                let mut items = Vec::new();
                for w in &rest[1..] {
                    let t = &src[w.clone()];
                    if t.starts_with('-') {
                        if t.contains('x') {
                            exported = true;
                        }
                        if t.contains('n') || t.contains('f') {
                            return; // `export -n` / functions: not a definition we manage.
                        }
                        continue;
                    }
                    items.push(w.clone());
                }
                if !exported {
                    return;
                }
                let multi = items.len() > 1;
                for w in &items {
                    let t = &src[w.clone()];
                    if let Some((name, off)) = split_assignment(t) {
                        defs.push(make(name, kind, w, off, multi));
                    } else if t.bytes().all(is_name_char)
                        && !t.is_empty()
                        && is_name_start(t.as_bytes()[0])
                        && !out.exported_names.iter().any(|n| n == t)
                    {
                        out.exported_names.push(t.to_string());
                    }
                }
            }
            _ => {
                // Plain assignments: every word must be an assignment (otherwise it is a command with a
                // temporary environment, e.g. `LANG=C sort`).
                let all_assign = rest.iter().all(|w| split_assignment(&src[w.clone()]).is_some());
                if all_assign {
                    let multi = rest.len() > 1;
                    for w in rest {
                        if let Some((name, off)) = split_assignment(&src[w.clone()]) {
                            defs.push(make(name, DefKind::Assign, w, off, multi));
                        }
                    }
                }
            }
        }
    };

    let mut paren_after_word = false;
    while let Some(tok) = lx.next() {
        match tok {
            Tok::Word(r) => {
                let is_in = &src[r.clone()] == "in";
                cmd.push(r);
                paren_after_word = true;
                cmd_starts_line_after_sep = false;
                // `case WORD in` ends the case header; patterns follow on the same or later lines.
                if is_in {
                    let first_real = cmd
                        .iter()
                        .position(|w| !matches!(&src[w.clone()], "then" | "do" | "else" | "!" | "{"));
                    if let Some(fi) = first_real
                        && &src[cmd[fi].clone()] == "case"
                        && cmd.len() == fi + 3
                    {
                        // Let `finish` handle leading reserved words (e.g. `{`), then open the case block.
                        cmd.truncate(fi);
                        finish(&mut cmd, &mut stack, &mut out, &mut pending_defs);
                        stack.push(Block::Case);
                        paren_after_word = false;
                    }
                }
            }
            Tok::Sep => {
                finish(&mut cmd, &mut stack, &mut out, &mut pending_defs);
                paren_after_word = false;
                cmd_starts_line_after_sep = true;
            }
            Tok::Open => {
                if paren_after_word && !cmd.is_empty() {
                    // Function header `name()`; the body brace follows. Drop the name word.
                    cmd.clear();
                    paren_after_word = false;
                } else if cmd.is_empty() {
                    stack.push(Block::Subshell);
                }
            }
            Tok::Close => {
                if stack.last() == Some(&Block::Case) {
                    // case pattern terminator
                    cmd.clear();
                } else if stack.last() == Some(&Block::Subshell) {
                    finish(&mut cmd, &mut stack, &mut out, &mut pending_defs);
                    stack.pop();
                }
                paren_after_word = false;
            }
        }
    }
    let _ = cmd_starts_line_after_sep;
    finish(&mut cmd, &mut stack, &mut out, &mut pending_defs);
    if !stack.is_empty() {
        lx.problems
            .push("The file has unbalanced if/case/loop/function blocks.".into());
    }
    if !lx.heredocs.is_empty() {
        lx.problems.push("A here-document is not terminated.".into());
    }
    out.problems = lx.problems;
    if !out.problems.is_empty() {
        for d in &mut pending_defs {
            d.readonly_reason.get_or_insert_with(|| {
                "The file could not be parsed completely; edit it manually.".to_string()
            });
        }
    }
    if let Some(block) = &out.managed_block {
        for d in &mut pending_defs {
            d.in_managed_block = block.contains(&d.stmt.start);
        }
    }
    out.defs = pending_defs;
    out
}

/// Parses `/etc/environment` (pam_env): `NAME=VALUE` or `NAME="VALUE"` lines, optional `export ` prefix,
/// `#` comments, no expansion.
pub fn parse_pam_environment(src: &str) -> ParsedFile {
    let mut out = ParsedFile::default();
    let mut offset = 0;
    for (n, line) in src.split_inclusive('\n').enumerate() {
        let content = line.trim_end_matches(['\n', '\r']);
        let lead = content.len() - content.trim_start().len();
        let mut body = content.trim_start();
        let mut start = offset + lead;
        if let Some(rest) = body.strip_prefix("export ") {
            body = rest.trim_start();
            start = offset + content.len() - body.len();
        }
        if !body.starts_with('#')
            && let Some((name, voff)) = split_assignment(body)
        {
            let value_raw = body[voff..].trim_end();
            let value_start = start + voff;
            let (value, reason) = if value_raw.len() >= 2
                && ((value_raw.starts_with('"') && value_raw.ends_with('"'))
                    || (value_raw.starts_with('\'') && value_raw.ends_with('\'')))
            {
                (value_raw[1..value_raw.len() - 1].to_string(), None)
            } else if value_raw.contains(['"', '\'']) {
                (
                    value_raw.to_string(),
                    Some("The value has unbalanced quotes.".to_string()),
                )
            } else {
                (value_raw.to_string(), None)
            };
            out.defs.push(ShellDef {
                name: name.to_string(),
                kind: DefKind::PamEnv,
                line: n + 1,
                stmt: start..value_start + value_raw.len(),
                value_span: value_start..value_start + value_raw.len(),
                raw_value: value_raw.to_string(),
                value: ShellValue {
                    segments: vec![Seg::Lit(value)],
                },
                whole_line: true,
                conditional: false,
                in_managed_block: false,
                readonly_reason: reason,
            });
        }
        offset += line.len();
    }
    out
}

/// Parses fish configuration for `set -x`/`set -gx`/`set -Ux` definitions (read-only).
pub fn parse_fish(src: &str) -> ParsedFile {
    let mut out = ParsedFile::default();
    let mut offset = 0;
    for (n, line) in src.split_inclusive('\n').enumerate() {
        let t = line.trim();
        let mut words = t.split_whitespace();
        if words.next() == Some("set") {
            let mut exported = false;
            let mut name = None;
            for w in words.by_ref() {
                if w.starts_with('-') {
                    exported |= w.contains('x') || w == "--export";
                } else {
                    name = Some(w);
                    break;
                }
            }
            if exported && let Some(name) = name {
                let rest: Vec<&str> = words.collect();
                let raw = rest.join(" ");
                let start = offset + (line.len() - line.trim_start().len());
                out.defs.push(ShellDef {
                    name: name.to_string(),
                    kind: DefKind::FishSet,
                    line: n + 1,
                    stmt: start..start + t.len(),
                    value_span: start + t.len()..start + t.len(),
                    raw_value: raw.clone(),
                    value: ShellValue {
                        segments: vec![Seg::Lit(raw.trim_matches(['"', '\'']).to_string())],
                    },
                    whole_line: true,
                    conditional: false,
                    in_managed_block: false,
                    readonly_reason: Some("fish configuration is shown read-only.".to_string()),
                });
            }
        }
        offset += line.len();
    }
    out
}

pub fn parse(syntax: FileSyntax, src: &str) -> ParsedFile {
    match syntax {
        FileSyntax::Shell => parse_shell(src),
        FileSyntax::PamEnvironment => parse_pam_environment(src),
        FileSyntax::Fish => parse_fish(src),
    }
}

// ------------------------------------------------------------------------------------------------------
// Rendering and editing
// ------------------------------------------------------------------------------------------------------

/// How a new value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ValueMode {
    /// `$NAME` / `${NAME}` references are expanded by the shell; nothing else is active.
    #[default]
    Expand,
    /// The value is used literally (single-quoted).
    Literal,
}

/// Error for edits that cannot be performed safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditError(pub String);

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EditError {}

/// Renders a value for a shell file. In `Expand` mode the input uses editable syntax (see
/// [`ShellValue::to_editable`]): `$NAME`/`${NAME}` stay references, `\$` is a literal dollar; any other `$`
/// or a backtick is escaped so that it cannot execute anything.
pub fn render_value(input: &str, mode: ValueMode) -> Result<String, EditError> {
    if input.contains('\0') {
        return Err(EditError("Values cannot contain NUL characters.".into()));
    }
    match mode {
        ValueMode::Literal => Ok(format!("'{}'", input.replace('\'', r"'\''"))),
        ValueMode::Expand => {
            let b = input.as_bytes();
            let mut out = String::from("\"");
            let mut i = 0;
            while i < b.len() {
                let c = b[i];
                match c {
                    b'\\' => {
                        if i + 1 < b.len() && matches!(b[i + 1], b'$' | b'\\' | b'"' | b'`') {
                            out.push('\\');
                            out.push(b[i + 1] as char);
                            i += 2;
                        } else {
                            out.push_str("\\\\");
                            i += 1;
                        }
                    }
                    b'"' => {
                        out.push_str("\\\"");
                        i += 1;
                    }
                    b'`' => {
                        out.push_str("\\`");
                        i += 1;
                    }
                    b'$' => {
                        if i + 1 < b.len() && is_name_start(b[i + 1]) {
                            let mut end = i + 1;
                            while end < b.len() && is_name_char(b[end]) {
                                end += 1;
                            }
                            out.push_str(&input[i..end]);
                            i = end;
                        } else if i + 1 < b.len() && b[i + 1] == b'{' {
                            let close = input[i + 2..].find('}').map(|p| i + 2 + p);
                            let simple = close.is_some_and(|e| {
                                let inner = &input[i + 2..e];
                                !inner.is_empty()
                                    && is_name_start(inner.as_bytes()[0])
                                    && inner.bytes().all(is_name_char)
                            });
                            if let (true, Some(e)) = (simple, close) {
                                out.push_str(&input[i..=e]);
                                i = e + 1;
                            } else {
                                out.push_str("\\$");
                                i += 1;
                            }
                        } else {
                            out.push_str("\\$");
                            i += 1;
                        }
                    }
                    _ => {
                        let ch = input[i..].chars().next().unwrap_or('\u{FFFD}');
                        out.push(ch);
                        i += ch.len_utf8();
                    }
                }
            }
            out.push('"');
            Ok(out)
        }
    }
}

/// Renders a value for `/etc/environment` (no escapes are possible there).
pub fn render_pam_value(input: &str) -> Result<String, EditError> {
    if input.contains(['\n', '\r', '\0']) {
        return Err(EditError("/etc/environment values must be a single line.".into()));
    }
    if input.contains('"') {
        return Err(EditError(
            "/etc/environment values cannot contain double quotes.".into(),
        ));
    }
    if input.is_empty() || input.contains([' ', '\t', '#', '\'']) {
        Ok(format!("\"{input}\""))
    } else {
        Ok(input.to_string())
    }
}

fn dominant_newline(src: &str) -> &'static str {
    if src.contains("\r\n") { "\r\n" } else { "\n" }
}

/// An edit of a file computed against a specific content (identified by its SHA-256 elsewhere).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileEdit {
    /// Replace the value of an existing definition.
    SetValue {
        def_stmt_start: usize,
        value_span: Range<usize>,
        rendered: String,
    },
    /// Remove an existing definition statement (whole lines only).
    Delete { stmt: Range<usize> },
    /// Append `export NAME=<rendered>` to the managed block (created if absent).
    AppendManaged { name: String, rendered: String },
    /// Append a `/etc/environment` line `NAME=<rendered>`.
    AppendPam { name: String, rendered: String },
}

/// Builds a [`FileEdit`] that sets a new value for `def`.
pub fn edit_set(def: &ShellDef, rendered: String) -> Result<FileEdit, EditError> {
    if let Some(r) = &def.readonly_reason {
        return Err(EditError(r.clone()));
    }
    Ok(FileEdit::SetValue {
        def_stmt_start: def.stmt.start,
        value_span: def.value_span.clone(),
        rendered,
    })
}

/// Builds a [`FileEdit`] that deletes `def`.
pub fn edit_delete(def: &ShellDef) -> Result<FileEdit, EditError> {
    if let Some(r) = &def.readonly_reason {
        return Err(EditError(r.clone()));
    }
    if !def.whole_line {
        return Err(EditError(
            "The definition shares its line with other commands; edit the file manually.".into(),
        ));
    }
    Ok(FileEdit::Delete {
        stmt: def.stmt.clone(),
    })
}

/// Applies edits to `src`, preserving every other byte. Edits must have been computed against `src`.
pub fn apply_edits(src: &str, edits: &[FileEdit]) -> Result<String, EditError> {
    let nl = dominant_newline(src);
    // Range replacements first, from the end of the file backwards so offsets stay valid.
    let mut ranged: Vec<(Range<usize>, String)> = Vec::new();
    let mut appends_managed: Vec<(String, String)> = Vec::new();
    let mut appends_pam: Vec<(String, String)> = Vec::new();
    for e in edits {
        match e {
            FileEdit::SetValue {
                value_span, rendered, ..
            } => ranged.push((value_span.clone(), rendered.clone())),
            FileEdit::Delete { stmt } => {
                let ls = line_start(src, stmt.start);
                let le = line_end(src, stmt.end);
                let end = if le < src.len() { le + 1 } else { le };
                // When deleting the final line without a trailing newline, also remove the preceding newline.
                let start = if end == src.len() && !src.ends_with('\n') && ls > 0 {
                    ls - 1
                } else {
                    ls
                };
                ranged.push((start..end, String::new()));
            }
            FileEdit::AppendManaged { name, rendered } => {
                appends_managed.push((name.clone(), rendered.clone()))
            }
            FileEdit::AppendPam { name, rendered } => appends_pam.push((name.clone(), rendered.clone())),
        }
    }
    ranged.sort_by_key(|r| std::cmp::Reverse(r.0.start));
    for w in ranged.windows(2) {
        if w[1].0.end > w[0].0.start {
            return Err(EditError("Two edits overlap in the same file.".into()));
        }
    }
    let mut out = src.to_string();
    for (r, text) in &ranged {
        if r.end > out.len() || !out.is_char_boundary(r.start) || !out.is_char_boundary(r.end) {
            return Err(EditError("An edit no longer matches the file content.".into()));
        }
        out.replace_range(r.clone(), text);
    }
    if !appends_managed.is_empty() {
        let lines: String = appends_managed
            .iter()
            .map(|(n, v)| format!("export {n}={v}{nl}"))
            .collect();
        match find_managed_block(&out) {
            Some(block) => {
                // Insert before the end marker line.
                let block_text = &out[block.clone()];
                let end_marker_pos = block.start + block_text.rfind(BLOCK_END).unwrap_or(block_text.len());
                let insert_at = line_start(&out, end_marker_pos);
                out.insert_str(insert_at, &lines);
            }
            None => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push_str(nl);
                }
                if !out.is_empty() {
                    out.push_str(nl);
                }
                out.push_str(BLOCK_BEGIN);
                out.push_str(nl);
                out.push_str(BLOCK_NOTE);
                out.push_str(nl);
                out.push_str(&lines);
                out.push_str(BLOCK_END);
                out.push_str(nl);
            }
        }
    }
    if !appends_pam.is_empty() {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(nl);
        }
        for (n, v) in &appends_pam {
            out.push_str(&format!("{n}={v}{nl}"));
        }
    }
    Ok(out)
}

/// Content for the fully managed system file `/etc/profile.d/osenvmanager.sh`.
pub fn render_system_managed_file(vars: &[(String, String)]) -> String {
    let mut s = String::new();
    s.push_str(
        "# Managed by OS Environment Manager. Changes made here are kept, but the application may add\n",
    );
    s.push_str("# or update lines when you apply system-wide WSL variables.\n");
    s.push_str(BLOCK_BEGIN);
    s.push('\n');
    for (n, v) in vars {
        s.push_str(&format!("export {n}={v}\n"));
    }
    s.push_str(BLOCK_END);
    s.push('\n');
    s
}

/// Splits a PATH-like value into list entries in editable syntax. `None` when the value cannot be represented
/// as a list (command substitution, globbing, …).
pub fn path_entries(value: &ShellValue) -> Option<Vec<String>> {
    if value.has_complex() {
        return None;
    }
    let mut entries = vec![String::new()];
    let mut last_var_next = false;
    for (i, s) in value.segments.iter().enumerate() {
        match s {
            Seg::Lit(l) => {
                for c in l.chars() {
                    if c == ':' {
                        entries.push(String::new());
                    } else {
                        if matches!(c, '$' | '\\' | '"' | '`') {
                            entries.last_mut().unwrap().push('\\');
                        }
                        entries.last_mut().unwrap().push(c);
                    }
                }
            }
            Seg::Var(n) => {
                let next_is_name_char = match value.segments.get(i + 1) {
                    Some(Seg::Lit(l)) => l
                        .chars()
                        .next()
                        .is_some_and(|c| c == '_' || c.is_ascii_alphanumeric()),
                    _ => false,
                };
                let e = entries.last_mut().unwrap();
                if next_is_name_char {
                    e.push_str(&format!("${{{n}}}"));
                } else {
                    e.push('$');
                    e.push_str(n);
                }
                last_var_next = true;
            }
            Seg::Complex(_) => return None,
        }
    }
    let _ = last_var_next;
    Some(entries)
}

/// Renders list entries (editable syntax) back into a double-quoted PATH value.
pub fn render_path_value(entries: &[String]) -> Result<String, EditError> {
    render_value(&entries.join(":"), ValueMode::Expand)
}

/// Expands an editable-syntax string for display (`$NAME` with lookup).
pub fn expand_editable(text: &str, lookup: impl Fn(&str) -> Option<String>) -> (String, Vec<String>) {
    let e = expand_posix(text, lookup);
    (e.text, e.unresolved)
}

/// Start-up files read by a login + interactive shell, in evaluation order.
pub fn startup_files(shell: &str, home: &str) -> Vec<(String, FileSyntax, bool)> {
    let shell_name = shell.rsplit('/').next().unwrap_or(shell);
    let h = |p: &str| format!("{home}/{p}");
    let mut v: Vec<(String, FileSyntax, bool)> =
        vec![("/etc/environment".into(), FileSyntax::PamEnvironment, true)];
    match shell_name {
        "zsh" => {
            for (p, sys) in [
                ("/etc/zsh/zshenv".to_string(), true),
                (h(".zshenv"), false),
                ("/etc/zsh/zprofile".to_string(), true),
                ("/etc/profile".to_string(), true),
                (h(".zprofile"), false),
                ("/etc/zsh/zshrc".to_string(), true),
                (h(".zshrc"), false),
                ("/etc/zsh/zlogin".to_string(), true),
                (h(".zlogin"), false),
            ] {
                v.push((p, FileSyntax::Shell, sys));
            }
        }
        "fish" => {
            v.push(("/etc/fish/config.fish".into(), FileSyntax::Fish, true));
            v.push((h(".config/fish/config.fish"), FileSyntax::Fish, false));
        }
        "bash" => {
            for (p, sys) in [
                ("/etc/profile".to_string(), true),
                ("/etc/bash.bashrc".to_string(), true),
                (h(".bash_profile"), false),
                (h(".bash_login"), false),
                (h(".profile"), false),
                (h(".bashrc"), false),
            ] {
                v.push((p, FileSyntax::Shell, sys));
            }
        }
        _ => {
            v.push(("/etc/profile".into(), FileSyntax::Shell, true));
            v.push((h(".profile"), FileSyntax::Shell, false));
        }
    }
    v.push((SYSTEM_MANAGED_FILE.into(), FileSyntax::Shell, true));
    v
}

/// The user file that receives new variables for the given login shell, chosen among existing files.
pub fn managed_target(
    shell: &str,
    home: &str,
    exists: impl Fn(&str) -> bool,
) -> Option<(String, FileSyntax)> {
    let shell_name = shell.rsplit('/').next().unwrap_or(shell);
    match shell_name {
        "zsh" => Some((format!("{home}/.zshenv"), FileSyntax::Shell)),
        "fish" => None,
        "bash" => {
            for f in [".bash_profile", ".bash_login"] {
                let p = format!("{home}/{f}");
                if exists(&p) {
                    return Some((p, FileSyntax::Shell));
                }
            }
            Some((format!("{home}/.profile"), FileSyntax::Shell))
        }
        _ => Some((format!("{home}/.profile"), FileSyntax::Shell)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UBUNTU_PROFILE: &str = r#"# ~/.profile: executed by the command interpreter for login shells.
# if running bash
if [ -n "$BASH_VERSION" ]; then
    # include .bashrc if it exists
    if [ -f "$HOME/.bashrc" ]; then
	. "$HOME/.bashrc"
    fi
fi

# set PATH so it includes user's private bin if it exists
if [ -d "$HOME/bin" ] ; then
    PATH="$HOME/bin:$PATH"
fi

export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
export PATH="$JAVA_HOME/bin:$PATH"   # java first
MAVEN_HOME='/opt/maven'
export MAVEN_HOME
export A=1 B=2
LANG=C sort file
x() { export INSIDE=1; }
case "$-" in *i*) export CASED=1;; esac
cat <<EOF
export NOT_A_DEF=1
EOF
export AFTER_HEREDOC="ok"
export SUB="$(date)"
"#;

    #[test]
    fn parses_ubuntu_like_profile() {
        let p = parse_shell(UBUNTU_PROFILE);
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        let names: Vec<&str> = p.defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "PATH",
                "JAVA_HOME",
                "PATH",
                "MAVEN_HOME",
                "A",
                "B",
                "INSIDE",
                "CASED",
                "AFTER_HEREDOC",
                "SUB"
            ]
        );
        let path_cond = &p.defs[0];
        assert!(path_cond.conditional && !path_cond.editable());
        let java = &p.defs[1];
        assert!(java.editable() && java.whole_line);
        assert_eq!(
            java.value.literal().as_deref(),
            Some("/usr/lib/jvm/java-17-openjdk-amd64")
        );
        assert_eq!(java.line, 15);
        let path = &p.defs[2];
        assert!(path.editable());
        assert_eq!(
            path.value.references(),
            vec!["JAVA_HOME".to_string(), "PATH".to_string()]
        );
        assert!(path.whole_line, "trailing comment allowed");
        assert_eq!(p.defs[3].kind, DefKind::Assign);
        assert!(p.exported_names.contains(&"MAVEN_HOME".to_string()));
        assert!(
            !p.defs[4].editable() && !p.defs[5].editable(),
            "multi-assignment is read-only"
        );
        assert!(p.defs[6].conditional, "inside function");
        assert!(p.defs[7].conditional, "inside case");
        assert!(p.defs[8].editable(), "after heredoc");
        assert!(!p.defs[9].editable(), "command substitution is read-only");
    }

    #[test]
    fn env_defs_filters_unexported_assignments() {
        let p = parse_shell("HISTSIZE=1000\nPS1='x'\nFOO=1\nexport FOO\nBAR=2\n");
        let names: Vec<&str> = p.env_defs(|n| n == "BAR").map(|d| d.name.as_str()).collect();
        assert_eq!(names, vec!["FOO", "BAR"]);
    }

    #[test]
    fn value_parsing_and_editable_round_trip() {
        let v = parse_value(r#""$HOME/bin":'/x y'\ z${JAVA_HOME}_x"#);
        assert_eq!(
            v.segments,
            vec![
                Seg::Var("HOME".into()),
                Seg::Lit("/bin:/x y z".into()),
                Seg::Var("JAVA_HOME".into()),
                Seg::Lit("_x".into())
            ]
        );
        assert_eq!(v.to_editable(), "$HOME/bin:/x y z${JAVA_HOME}_x");
        let rendered = render_value(&v.to_editable(), ValueMode::Expand).unwrap();
        assert_eq!(parse_value(&rendered), v);
        assert!(parse_value("~/bin").has_complex());
        assert!(parse_value("$(id -u)").has_complex());
        assert!(parse_value("${X:-d}").has_complex());
    }

    #[test]
    fn rendering_cannot_inject_commands() {
        for evil in [
            "$(rm -rf ~)",
            "`reboot`",
            "\"; rm -rf ~; \"",
            "a'b",
            "${X:-$(id)}",
            "\\$(id)",
            "x\ny",
        ] {
            let r = render_value(evil, ValueMode::Expand).unwrap();
            let v = parse_value(&r);
            assert!(
                !v.has_complex(),
                "{evil} -> {r} must not contain active constructs"
            );
            let lit = render_value(evil, ValueMode::Literal).unwrap();
            assert_eq!(
                parse_value(&lit).literal().as_deref(),
                Some(evil),
                "{evil} literal round trip"
            );
        }
        assert_eq!(
            render_value("$HOME/bin", ValueMode::Expand).unwrap(),
            "\"$HOME/bin\""
        );
        assert_eq!(
            render_value("cost $5", ValueMode::Expand).unwrap(),
            "\"cost \\$5\""
        );
    }

    #[test]
    fn edits_preserve_everything_else() {
        let src = "# head\r\nexport A=1 # keep\r\nexport B='two'\r\n# tail";
        let p = parse_shell(src);
        assert!(p.problems.is_empty());
        let a = &p.defs[0];
        let b = &p.defs[1];
        let set = edit_set(a, render_value("new value", ValueMode::Expand).unwrap()).unwrap();
        let del = edit_delete(b).unwrap();
        let out = apply_edits(src, &[set, del]).unwrap();
        assert_eq!(out, "# head\r\nexport A=\"new value\" # keep\r\n# tail");
        let out2 = apply_edits(
            &out,
            &[FileEdit::AppendManaged {
                name: "C".into(),
                rendered: "\"3\"".into(),
            }],
        )
        .unwrap();
        assert!(out2.starts_with(
            "# head\r\nexport A=\"new value\" # keep\r\n# tail\r\n\r\n# >>> OS Environment Manager >>>\r\n"
        ));
        assert!(out2.ends_with("export C=\"3\"\r\n# <<< OS Environment Manager <<<\r\n"));
        let p2 = parse_shell(&out2);
        let c = p2.defs.iter().find(|d| d.name == "C").unwrap();
        assert!(c.in_managed_block);
        let out3 = apply_edits(
            &out2,
            &[FileEdit::AppendManaged {
                name: "D".into(),
                rendered: "x".into(),
            }],
        )
        .unwrap();
        assert!(out3.contains("export C=\"3\"\r\nexport D=x\r\n# <<< OS Environment Manager <<<"));
        assert_eq!(out3.matches(BLOCK_BEGIN).count(), 1);
    }

    #[test]
    fn delete_last_line_without_newline() {
        let src = "export A=1\nexport B=2";
        let p = parse_shell(src);
        let out = apply_edits(src, &[edit_delete(&p.defs[1]).unwrap()]).unwrap();
        assert_eq!(out, "export A=1");
        let out = apply_edits(src, &[edit_delete(&p.defs[0]).unwrap()]).unwrap();
        assert_eq!(out, "export B=2");
    }

    #[test]
    fn cannot_delete_shared_line() {
        let p = parse_shell("export A=1; echo hi\n");
        assert!(!p.defs[0].whole_line);
        assert!(edit_delete(&p.defs[0]).is_err());
        assert!(edit_set(&p.defs[0], "2".into()).is_ok());
    }

    #[test]
    fn unbalanced_file_makes_everything_read_only() {
        let p = parse_shell("if true; then\nexport A=1\n");
        assert!(!p.problems.is_empty());
        assert!(p.defs.iter().all(|d| !d.editable()));
        let p = parse_shell("export A=\"unterminated\n");
        assert!(!p.problems.is_empty());
    }

    #[test]
    fn pam_environment() {
        let src = "PATH=\"/usr/local/sbin:/usr/bin\"\n# c\nLANG=en_US.UTF-8\nexport EDITOR=vim\nBAD=\"x\n";
        let p = parse_pam_environment(src);
        assert_eq!(p.defs.len(), 4);
        assert_eq!(
            p.defs[0].value.literal().as_deref(),
            Some("/usr/local/sbin:/usr/bin")
        );
        assert_eq!(p.defs[2].name, "EDITOR");
        assert!(!p.defs[3].editable());
        let e = edit_set(&p.defs[1], render_pam_value("C.UTF-8").unwrap()).unwrap();
        let out = apply_edits(src, &[e]).unwrap();
        assert!(out.contains("\nLANG=C.UTF-8\n"));
        let e = edit_set(&p.defs[0], render_pam_value("/a b").unwrap()).unwrap();
        assert!(apply_edits(src, &[e]).unwrap().starts_with("PATH=\"/a b\"\n"));
        assert!(render_pam_value("a\"b").is_err());
    }

    #[test]
    fn path_entries_round_trip() {
        let v = parse_value("\"$HOME/bin:${GOROOT}bin:$PATH:/opt/x\"");
        let e = path_entries(&v).unwrap();
        assert_eq!(e, vec!["$HOME/bin", "${GOROOT}bin", "$PATH", "/opt/x"]);
        let rendered = render_path_value(&e).unwrap();
        assert_eq!(rendered, "\"$HOME/bin:${GOROOT}bin:$PATH:/opt/x\"");
        assert!(path_entries(&parse_value("$(foo):$PATH")).is_none());
    }

    #[test]
    fn startup_file_selection() {
        let files = startup_files("/bin/bash", "/home/u");
        assert!(files.iter().any(|(p, _, _)| p == "/home/u/.bashrc"));
        assert_eq!(
            managed_target("/bin/bash", "/home/u", |p| p.ends_with(".bash_profile"))
                .unwrap()
                .0,
            "/home/u/.bash_profile"
        );
        assert_eq!(
            managed_target("/bin/bash", "/home/u", |_| false).unwrap().0,
            "/home/u/.profile"
        );
        assert_eq!(
            managed_target("/usr/bin/zsh", "/home/u", |_| true).unwrap().0,
            "/home/u/.zshenv"
        );
        assert!(managed_target("/usr/bin/fish", "/home/u", |_| true).is_none());
    }

    #[test]
    fn fish_is_read_only() {
        let p = parse_fish("set -gx JAVA_HOME /usr/lib/jvm/x\nset fish_greeting\n");
        assert_eq!(p.defs.len(), 1);
        assert!(!p.defs[0].editable());
    }

    #[test]
    fn functions_and_subshells() {
        let p = parse_shell(
            "f() {\n  export IN_F=1\n}\n( export IN_SUB=1 )\nfunction g {\n export IN_G=1\n}\nexport OUT=1\n",
        );
        let m: std::collections::BTreeMap<&str, bool> =
            p.defs.iter().map(|d| (d.name.as_str(), d.conditional)).collect();
        assert!(m["IN_F"]);
        assert!(m["IN_SUB"]);
        assert!(m["IN_G"]);
        assert!(!m["OUT"]);
        assert!(p.problems.is_empty(), "{:?}", p.problems);
    }
}
