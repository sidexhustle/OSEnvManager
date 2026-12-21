//! WSL integration through `wsl.exe`.
//!
//! Security model: every command run inside a distribution is a fixed script that ships with the application.
//! The script travels base64-encoded as a positional argument (so no quoting layer can alter it), runtime data
//! (paths, hashes) travel as further positional arguments, and file contents travel through stdin. No user
//! data is ever interpolated into script text.

use crate::util::{SysError, SysResult, decode_console_output};
use base64::Engine;
use envcore::envmap::{EnvMap, Flavor};
use envcore::model::{DistroInfo, DistroState, WslFile, WslState};
use envcore::shellcfg::{self, FileSyntax};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Output of a finished command.
#[derive(Debug, Clone)]
pub struct ExecOutput {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl ExecOutput {
    pub fn stderr_text(&self) -> String {
        decode_console_output(&self.stderr).trim().to_string()
    }
}

/// Runs a program with optional stdin data and a timeout. Never shows a console window.
pub fn run_with_timeout(mut cmd: Command, stdin: Option<&[u8]>, timeout: Duration) -> SysResult<ExecOutput> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let program = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd
        .spawn()
        .map_err(|e| SysError::new(format!("Starting {program}"), e.to_string()))?;
    if let Some(data) = stdin {
        let mut s = child.stdin.take().expect("piped stdin");
        let data = data.to_vec();
        std::thread::spawn(move || {
            let _ = s.write_all(&data);
        });
    }
    let mut out = child.stdout.take().expect("piped stdout");
    let mut err = child.stderr.take().expect("piped stderr");
    let t_out = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = out.read_to_end(&mut v);
        v
    });
    let t_err = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = err.read_to_end(&mut v);
        v
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(SysError::new(format!("Waiting for {program}"), e.to_string())),
        }
    };
    let stdout = t_out.join().unwrap_or_default();
    let stderr = t_err.join().unwrap_or_default();
    match status {
        Some(s) => Ok(ExecOutput {
            code: s.code(),
            stdout,
            stderr,
        }),
        None => Err(SysError::new(
            format!("Running {program}"),
            format!(
                "The command did not finish within {} seconds and was stopped.",
                timeout.as_secs()
            ),
        )),
    }
}

/// How to reach `wsl.exe`.
#[derive(Debug, Clone)]
pub struct Wsl {
    pub exe: String,
}

impl Default for Wsl {
    fn default() -> Self {
        Self {
            exe: "wsl.exe".into(),
        }
    }
}

/// The `-c` program that decodes and runs the shipped script passed as `$1`.
const BOOTSTRAP: &str = r#"eval "$(echo "$1" | base64 -d)""#;

impl Wsl {
    fn base_command(&self) -> Command {
        let mut c = Command::new(&self.exe);
        c.env("WSL_UTF8", "1");
        c
    }

    /// Lists distributions currently running (`wsl --list --running --quiet`). Does not start anything.
    pub fn running_distros(&self) -> SysResult<Vec<String>> {
        let mut c = self.base_command();
        c.args(["--list", "--running", "--quiet"]);
        let out = run_with_timeout(c, None, Duration::from_secs(15))?;
        let text = decode_console_output(&out.stdout);
        Ok(text
            .lines()
            .map(|l| l.trim().trim_matches('\u{feff}').to_string())
            .filter(|l| !l.is_empty())
            .collect())
    }

    /// Runs a shipped script inside `distro`. `root` runs it as root (`-u root`).
    pub fn run_script(
        &self,
        distro: &str,
        root: bool,
        script: &str,
        args: &[&str],
        stdin: Option<&[u8]>,
        timeout: Duration,
    ) -> SysResult<ExecOutput> {
        let encoded = base64::engine::general_purpose::STANDARD.encode(script.as_bytes());
        let mut c = self.base_command();
        c.args(["-d", distro]);
        if root {
            c.args(["-u", "root"]);
        }
        c.args(["--exec", "/bin/sh", "-c", BOOTSTRAP, "sh", &encoded]);
        c.args(args);
        run_with_timeout(c, stdin, timeout)
    }
}

/// Lists installed distributions from the registry without starting WSL.
#[cfg(windows)]
pub fn installed_distros() -> SysResult<Vec<(String, u32, bool)>> {
    use crate::win::registry::{Hive, RegKey};
    const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    let Some(root) = RegKey::open(Hive::CurrentUser, LXSS, false)? else {
        return Ok(Vec::new());
    };
    let default = root.get_string("DefaultDistribution")?.unwrap_or_default();
    let mut out = Vec::new();
    for sub in root.subkeys()? {
        if let Some(k) = RegKey::open(Hive::CurrentUser, &format!(r"{LXSS}\{sub}"), false)? {
            let Some(name) = k.get_string("DistributionName")? else {
                continue;
            };
            let version = k.get_dword("Version")?.unwrap_or(2);
            // State 1 = installed; other states are installing/uninstalling.
            if k.get_dword("State")?.unwrap_or(1) != 1 {
                continue;
            }
            out.push((name, version, sub.eq_ignore_ascii_case(&default)));
        }
    }
    out.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    Ok(out)
}

#[cfg(not(windows))]
pub fn installed_distros() -> SysResult<Vec<(String, u32, bool)>> {
    Err(SysError::unsupported("Listing WSL distributions"))
}

/// Lists distributions with their run state. Never starts a distribution.
pub fn list_distros(wsl: &Wsl) -> SysResult<Vec<DistroInfo>> {
    let installed = installed_distros()?;
    if installed.is_empty() {
        return Ok(Vec::new());
    }
    let running = wsl.running_distros();
    Ok(installed
        .into_iter()
        .map(|(name, version, is_default)| {
            let state = match &running {
                Ok(r) if r.iter().any(|n| n.eq_ignore_ascii_case(&name)) => DistroState::Running,
                Ok(_) => DistroState::Stopped,
                Err(_) => DistroState::Unknown,
            };
            DistroInfo {
                name,
                state,
                version,
                is_default,
            }
        })
        .collect())
}

// --------------------------------------------------------------------------------------------------------
// Capture
// --------------------------------------------------------------------------------------------------------

/// Candidate start-up files for any shell (filtered later for the actual login shell).
fn candidate_files() -> Vec<&'static str> {
    vec![
        "/etc/environment",
        "/etc/profile",
        "/etc/bash.bashrc",
        "GLOB:/etc/profile.d/*.sh",
        "/etc/zsh/zshenv",
        "/etc/zsh/zprofile",
        "/etc/zsh/zshrc",
        "/etc/zsh/zlogin",
        "/etc/fish/config.fish",
        "/etc/wsl.conf",
        "~/.profile",
        "~/.bash_profile",
        "~/.bash_login",
        "~/.bashrc",
        "~/.zshenv",
        "~/.zprofile",
        "~/.zshrc",
        "~/.zlogin",
        "~/.config/fish/config.fish",
    ]
}

/// Shipped script: prints identity, the WSL-provided environment, start-up files (length-prefixed) and the
/// environment of a login + interactive shell (with existence checks for its PATH directories).
pub const CAPTURE_SCRIPT: &str = r#"shift
u=$(id -un 2>/dev/null)
ls=$(getent passwd "$u" 2>/dev/null | cut -d: -f7)
[ -n "$ls" ] || ls=${SHELL:-/bin/sh}
[ -x "$ls" ] || ls=/bin/sh
printf 'OSENV1\000user\000%s\000home\000%s\000shell\000%s\000' "$u" "$HOME" "$ls"
printf 'base\000'; env -0 2>/dev/null; printf 'end-base\000'
emit() {
  if [ -f "$1" ]; then
    if [ -r "$1" ]; then
      n=$(wc -c < "$1" | tr -d ' ')
      printf 'file\000%s\000ok\000%s\000' "$1" "$n"; cat -- "$1"; printf '\000'
    else
      printf 'file\000%s\000unreadable\000' "$1"
    fi
  else
    printf 'file\000%s\000missing\000' "$1"
  fi
}
for f in "$@"; do
  case "$f" in
    GLOB:*) for p in ${f#GLOB:}; do [ -f "$p" ] && emit "$p"; done ;;
    "~/"*) emit "$HOME/${f#\~/}" ;;
    *) emit "$f" ;;
  esac
done
cmd=$(cat <<'EOS'
printf '\036OSENV-EFF\036'; env -0; printf 'OSENV-DIRS\000'; sh -c 'IFS=:; for d in $PATH; do if [ -d "$d" ]; then printf "1%s\000" "$d"; else printf "0%s\000" "$d"; fi; done'
EOS
)
printf 'effective\000'
# setsid: the interactive shell must not own a terminal, otherwise it can stop on terminal access (SIGTTOU)
# and hang; timeout -s KILL bounds slow start-up files.
if command -v setsid >/dev/null 2>&1 && command -v timeout >/dev/null 2>&1; then
  timeout -s KILL 25 setsid "$ls" -l -i -c "$cmd" </dev/null 2>/dev/null
elif command -v setsid >/dev/null 2>&1; then
  setsid "$ls" -l -i -c "$cmd" </dev/null 2>/dev/null
elif command -v timeout >/dev/null 2>&1; then
  timeout --foreground -s KILL 25 "$ls" -l -i -c "$cmd" </dev/null 2>/dev/null
else
  "$ls" -l -i -c "$cmd" </dev/null 2>/dev/null
fi
printf '\000end-effective\000'
"#;

/// Cursor over NUL-framed script output.
struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn field(&mut self) -> Option<&'a [u8]> {
        if self.i > self.b.len() {
            return None;
        }
        let rest = &self.b[self.i..];
        let end = rest.iter().position(|&c| c == 0)?;
        self.i += end + 1;
        Some(&rest[..end])
    }

    fn text(&mut self) -> Option<String> {
        self.field().map(|f| String::from_utf8_lossy(f).into_owned())
    }

    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.i + n > self.b.len() {
            return None;
        }
        let s = &self.b[self.i..self.i + n];
        self.i += n;
        Some(s)
    }

    fn find(&mut self, marker: &[u8]) -> bool {
        let rest = &self.b[self.i.min(self.b.len())..];
        match rest.windows(marker.len()).position(|w| w == marker) {
            Some(p) => {
                self.i += p + marker.len();
                true
            }
            None => false,
        }
    }
}

fn split_kv(field: &[u8]) -> Option<(String, String)> {
    let eq = field.iter().position(|&c| c == b'=')?;
    if eq == 0 {
        return None;
    }
    Some((
        String::from_utf8_lossy(&field[..eq]).into_owned(),
        String::from_utf8_lossy(&field[eq + 1..]).into_owned(),
    ))
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Parses `/etc/wsl.conf` for `[interop] appendWindowsPath` (default true).
pub fn parse_append_windows_path(conf: &str) -> bool {
    let mut section = String::new();
    let mut value = true;
    for line in conf.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            section = t[1..t.len() - 1].trim().to_lowercase();
        } else if section == "interop"
            && let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case("appendWindowsPath")
        {
            value = !matches!(
                v.trim().trim_matches('"').to_lowercase().as_str(),
                "false" | "0" | "no"
            );
        }
    }
    value
}

/// Parses the capture script output into a [`WslState`].
pub fn parse_capture(distro: &str, out: &[u8]) -> SysResult<WslState> {
    let err = |m: &str| SysError::new(format!("Reading WSL distribution '{distro}'"), m.to_string());
    let mut r = Reader { b: out, i: 0 };
    if !r.find(b"OSENV1\0") {
        return Err(err(
            "The distribution did not return the expected data (is /bin/sh available?).",
        ));
    }
    let mut user = String::new();
    let mut home = String::new();
    let mut shell = String::from("/bin/sh");
    for _ in 0..3 {
        let tag = r.text().ok_or_else(|| err("Truncated output."))?;
        let val = r.text().ok_or_else(|| err("Truncated output."))?;
        match tag.as_str() {
            "user" => user = val,
            "home" => home = val,
            "shell" => shell = val,
            _ => return Err(err("Unexpected output.")),
        }
    }
    if r.text().as_deref() != Some("base") {
        return Err(err("Unexpected output (environment)."));
    }
    let mut base_env = EnvMap::new(Flavor::Posix);
    loop {
        let f = r.field().ok_or_else(|| err("Truncated environment."))?;
        if f == b"end-base" {
            break;
        }
        if let Some((k, v)) = split_kv(f) {
            base_env.set(k, v);
        }
    }
    let mut raw_files: Vec<(String, bool, bool, Vec<u8>)> = Vec::new();
    let mut effective_env = EnvMap::new(Flavor::Posix);
    let mut dir_exists = BTreeMap::new();
    let mut warnings = Vec::new();
    while let Some(tag) = r.text() {
        match tag.as_str() {
            "file" => {
                let path = r.text().ok_or_else(|| err("Truncated file list."))?;
                let status = r.text().ok_or_else(|| err("Truncated file list."))?;
                match status.as_str() {
                    "ok" => {
                        let n: usize = r
                            .text()
                            .and_then(|s| s.trim().parse().ok())
                            .ok_or_else(|| err("Bad file size."))?;
                        let data = r
                            .bytes(n)
                            .ok_or_else(|| err("A file changed while it was read; refresh to retry."))?
                            .to_vec();
                        if r.field() != Some(&b""[..]) {
                            return Err(err("A file changed while it was read; refresh to retry."));
                        }
                        raw_files.push((path, true, true, data));
                    }
                    "unreadable" => raw_files.push((path, true, false, Vec::new())),
                    _ => raw_files.push((path, false, false, Vec::new())),
                }
            }
            "effective" => {
                if r.find(b"\x1eOSENV-EFF\x1e") {
                    while let Some(f) = r.field() {
                        if f == b"OSENV-DIRS" {
                            break;
                        }
                        if let Some((k, v)) = split_kv(f) {
                            effective_env.set(k, v);
                        }
                    }
                    while let Some(f) = r.field() {
                        if f.is_empty() {
                            // the "\0" printed before end-effective
                            continue;
                        }
                        if f == b"end-effective" {
                            break;
                        }
                        let s = String::from_utf8_lossy(f);
                        let (flag, dir) = s.split_at(1);
                        dir_exists.insert(dir.to_string(), flag == "1");
                    }
                } else {
                    warnings.push(
                        "The login shell did not report its environment (it may have timed out or failed); values shown are what WSL provides without start-up files."
                            .to_string(),
                    );
                    effective_env = base_env.clone();
                }
                break;
            }
            _ => break,
        }
    }
    if effective_env.is_empty() {
        effective_env = base_env.clone();
    }
    // Keep only the files relevant to the login shell, in evaluation order.
    let order = shellcfg::startup_files(&shell, &home);
    let mut files = Vec::new();
    for (path, syntax, system) in &order {
        if path.ends_with("osenvmanager.sh") {
            continue;
        }
        if let Some((_, exists, readable, data)) = raw_files.iter().find(|(p, ..)| p == path) {
            files.push(make_file(path, *syntax, *system, *exists, *readable, data));
        }
        if path == "/etc/profile" {
            // profile.d scripts run from /etc/profile, in name order.
            let mut extra: Vec<&(String, bool, bool, Vec<u8>)> = raw_files
                .iter()
                .filter(|(p, ..)| p.starts_with("/etc/profile.d/") && p.ends_with(".sh"))
                .collect();
            extra.sort_by(|a, b| a.0.cmp(&b.0));
            for (p, e, rd, d) in extra {
                files.push(make_file(p, FileSyntax::Shell, true, *e, *rd, d));
            }
        }
    }
    // The system managed file is always listed (it may not exist yet).
    if !files.iter().any(|f| f.path == shellcfg::SYSTEM_MANAGED_FILE) {
        let existing = raw_files
            .iter()
            .find(|(p, ..)| p == shellcfg::SYSTEM_MANAGED_FILE);
        match existing {
            Some((p, e, rd, d)) => files.push(make_file(p, FileSyntax::Shell, true, *e, *rd, d)),
            None => files.push(make_file(
                shellcfg::SYSTEM_MANAGED_FILE,
                FileSyntax::Shell,
                true,
                false,
                false,
                &[],
            )),
        }
    }
    let append_windows_path = raw_files
        .iter()
        .find(|(p, ..)| p == "/etc/wsl.conf")
        .map(|(_, _, _, d)| parse_append_windows_path(&String::from_utf8_lossy(d)))
        .unwrap_or(true);
    let exists = |p: &str| raw_files.iter().any(|(path, e, ..)| path == p && *e);
    let managed_target = shellcfg::managed_target(&shell, &home, exists).map(|(p, _)| p);
    if let Some(t) = &managed_target
        && !files.iter().any(|f| &f.path == t)
    {
        files.push(make_file(t, FileSyntax::Shell, false, false, false, &[]));
    }
    if shell.ends_with("/fish") {
        warnings.push("Your login shell is fish. Variables are shown read-only; new variables cannot be added for fish yet.".into());
    }
    Ok(WslState {
        distro: distro.to_string(),
        user,
        home,
        shell,
        files,
        base_env,
        effective_env,
        managed_target,
        dir_exists,
        append_windows_path,
        warnings,
    })
}

fn make_file(
    path: &str,
    syntax: FileSyntax,
    system: bool,
    exists: bool,
    readable: bool,
    data: &[u8],
) -> WslFile {
    let content = String::from_utf8_lossy(data).into_owned();
    let sha256 = if exists { sha256_hex(data) } else { String::new() };
    let mut f = WslFile {
        path: path.to_string(),
        syntax,
        system,
        exists,
        readable,
        content,
        sha256,
        parsed: Default::default(),
    };
    f.parsed = shellcfg::parse(syntax, &f.content);
    if exists && !readable {
        f.parsed
            .problems
            .push("The file is not readable by your WSL user.".into());
    }
    f
}

/// Loads (and, if needed, starts) a distribution and captures its environment.
pub fn capture(wsl: &Wsl, distro: &str) -> SysResult<WslState> {
    let args = candidate_files();
    let out = wsl.run_script(
        distro,
        false,
        CAPTURE_SCRIPT,
        &args,
        None,
        Duration::from_secs(60),
    )?;
    if out.stdout.is_empty() {
        let msg = out.stderr_text();
        return Err(SysError::new(
            format!("Loading WSL distribution '{distro}'"),
            if msg.is_empty() {
                "wsl.exe returned no output.".to_string()
            } else {
                msg
            },
        ));
    }
    parse_capture(distro, &out.stdout)
}

// --------------------------------------------------------------------------------------------------------
// Writing
// --------------------------------------------------------------------------------------------------------

/// Shipped script: replaces a file atomically if (and only if) its current SHA-256 matches `$2`
/// (`-` = the file must not exist). Content comes from stdin. Symlinks are followed so dotfile setups keep
/// working; owner and mode are preserved; a single rolling `<file>.osenvmanager.bak` copy is kept.
pub const WRITE_SCRIPT: &str = r#"shift
set -e
f=$1; expected=$2; newmode=$3
if [ -L "$f" ]; then f=$(readlink -f -- "$f"); fi
d=$(dirname -- "$f")
if [ -e "$f" ]; then
  cur=$(sha256sum -- "$f" | cut -d' ' -f1)
  if [ "$cur" != "$expected" ]; then echo "OSENV-CONFLICT" >&2; exit 3; fi
  cp -p -- "$f" "$f.osenvmanager.bak"
else
  if [ "$expected" != "-" ]; then echo "OSENV-CONFLICT" >&2; exit 3; fi
  mkdir -p -- "$d"
fi
t="$d/.osenvmanager.tmp.$$"
trap 'rm -f -- "$t"' EXIT
cat > "$t"
if [ -e "$f" ]; then
  chmod "$(stat -c %a -- "$f")" "$t"
  chown "$(stat -c %u:%g -- "$f")" "$t" 2>/dev/null || true
else
  chmod "$newmode" "$t"
fi
mv -f -- "$t" "$f"
trap - EXIT
printf 'OSENV-OK %s\n' "$(sha256sum -- "$f" | cut -d' ' -f1)"
"#;

/// Result of a WSL file write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    Written {
        sha256: String,
    },
    /// The file changed since it was read; nothing was written.
    Conflict,
}

/// Writes a file inside a distribution, guarded by the expected hash (empty = file must not exist).
pub fn write_file(
    wsl: &Wsl,
    distro: &str,
    root: bool,
    path: &str,
    expected_sha256: &str,
    content: &[u8],
) -> SysResult<WriteOutcome> {
    let expected = if expected_sha256.is_empty() {
        "-"
    } else {
        expected_sha256
    };
    let out = wsl.run_script(
        distro,
        root,
        WRITE_SCRIPT,
        &[path, expected, "644"],
        Some(content),
        Duration::from_secs(60),
    )?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if out.code == Some(3) && out.stderr_text().contains("OSENV-CONFLICT") {
        return Ok(WriteOutcome::Conflict);
    }
    match stdout.lines().find_map(|l| l.strip_prefix("OSENV-OK ")) {
        Some(h) if out.code == Some(0) => Ok(WriteOutcome::Written {
            sha256: h.trim().to_string(),
        }),
        _ => Err(SysError::new(format!("Writing {path} in '{distro}'"), {
            let e = out.stderr_text();
            if e.is_empty() {
                format!("The write failed (exit code {:?}).", out.code)
            } else {
                e
            }
        })),
    }
}

/// Shipped script: prints `ok\0<size>\0<bytes>\0` for a readable file or `missing\0` (symlinks followed).
pub const READ_SCRIPT: &str = r#"shift
f=$1
if [ -f "$f" ]; then
  n=$(wc -c < "$f" | tr -d ' ')
  printf 'ok\000%s\000' "$n"; cat -- "$f"; printf '\000'
else
  printf 'missing\000'
fi
"#;

/// Reads a file inside a distribution. `None` when it does not exist.
pub fn read_file(wsl: &Wsl, distro: &str, root: bool, path: &str) -> SysResult<Option<Vec<u8>>> {
    let out = wsl.run_script(distro, root, READ_SCRIPT, &[path], None, Duration::from_secs(30))?;
    let err = || {
        SysError::new(
            format!("Reading {path} in '{distro}'"),
            "Unexpected output from the distribution.",
        )
    };
    let mut r = Reader { b: &out.stdout, i: 0 };
    match r.text().as_deref() {
        Some("missing") => Ok(None),
        Some("ok") => {
            let n: usize = r.text().and_then(|s| s.trim().parse().ok()).ok_or_else(err)?;
            let data = r.bytes(n).ok_or_else(err)?.to_vec();
            if r.field() != Some(&b""[..]) {
                return Err(err());
            }
            Ok(Some(data))
        }
        _ => {
            let e = out.stderr_text();
            Err(if e.is_empty() {
                err()
            } else {
                SysError::new(format!("Reading {path} in '{distro}'"), e)
            })
        }
    }
}

/// Shipped script: lists every executable named `$2` (or `$2.exe` etc. when given) in the colon-separated
/// directory list `$1`, in order.
pub const LOOKUP_SCRIPT: &str = r#"shift
dirs=$1; shift
IFS=:
for d in $dirs; do
  for n in "$@"; do
    p="$d/$n"
    if [ -f "$p" ] && [ -x "$p" ]; then printf '%s\000' "$p"; fi
  done
done
"#;

/// Finds executables in a distribution (used for lookups). Only call for running/loaded distributions.
pub fn find_executables(wsl: &Wsl, distro: &str, path_value: &str, names: &[&str]) -> SysResult<Vec<String>> {
    let mut args: Vec<&str> = vec![path_value];
    args.extend_from_slice(names);
    let out = wsl.run_script(distro, false, LOOKUP_SCRIPT, &args, None, Duration::from_secs(30))?;
    Ok(out
        .stdout
        .split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect())
}

/// Runs `<exe> <args>` inside a distribution with the effective environment of a login shell (used to verify
/// runtime versions). The program path and arguments are passed as positional parameters, never parsed.
pub const RUN_SCRIPT: &str = r#"shift
"$@" 2>&1
"#;

pub fn run_program(wsl: &Wsl, distro: &str, argv: &[&str], timeout: Duration) -> SysResult<ExecOutput> {
    wsl.run_script(distro, false, RUN_SCRIPT, argv, None, timeout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capture_fixture() -> Vec<u8> {
        let mut v: Vec<u8> = Vec::new();
        v.extend(b"noise\nOSENV1\0user\0u\0home\0/home/u\0shell\0/bin/bash\0base\0PATH=/usr/bin\0WSL_DISTRO_NAME=Ubuntu\0end-base\0");
        let profile = b"export JAVA_HOME=/opt/jdk\n\0weird";
        v.extend(format!("file\0/home/u/.profile\0ok\0{}\0", profile.len()).as_bytes());
        v.extend(profile);
        v.push(0);
        v.extend(b"file\0/home/u/.bashrc\0missing\0");
        for (path, content) in [
            ("/etc/profile.d/z.sh", &b"export Z=1\n"[..]),
            ("/etc/wsl.conf", &b"[interop]\nappendWindowsPath=false\n"[..]),
        ] {
            v.extend(format!("file\0{path}\0ok\0{}\0", content.len()).as_bytes());
            v.extend(content);
            v.push(0);
        }
        v.extend(b"effective\0Welcome!\n\x1eOSENV-EFF\x1ePATH=/opt/jdk/bin:/usr/bin\0JAVA_HOME=/opt/jdk\0MULTI=a\nb\0OSENV-DIRS\0");
        v.extend(b"1/opt/jdk/bin\0" as &[u8]);
        v.extend(b"0/gone\0\0end-effective\0");
        v
    }

    #[test]
    fn parses_capture_output() {
        let s = parse_capture("Ubuntu", &capture_fixture()).unwrap();
        assert_eq!(s.user, "u");
        assert_eq!(s.home, "/home/u");
        assert_eq!(s.base_env.get("PATH"), Some("/usr/bin"));
        assert_eq!(s.effective_env.get("JAVA_HOME"), Some("/opt/jdk"));
        assert_eq!(s.effective_env.get("MULTI"), Some("a\nb"));
        assert_eq!(s.dir_exists.get("/opt/jdk/bin"), Some(&true));
        assert_eq!(s.dir_exists.get("/gone"), Some(&false));
        assert!(!s.append_windows_path);
        let profile = s.file("/home/u/.profile").unwrap();
        assert!(profile.exists);
        assert_eq!(profile.content, "export JAVA_HOME=/opt/jdk\n\0weird");
        assert_eq!(profile.sha256, sha256_hex(b"export JAVA_HOME=/opt/jdk\n\0weird"));
        assert!(s.file("/etc/profile.d/z.sh").is_some());
        assert_eq!(s.managed_target.as_deref(), Some("/home/u/.profile"));
        assert!(
            s.files
                .iter()
                .any(|f| f.path == shellcfg::SYSTEM_MANAGED_FILE && !f.exists)
        );
        assert!(s.warnings.is_empty());
    }

    #[test]
    fn truncated_file_is_an_error() {
        let mut v = capture_fixture();
        let pos = v.windows(6).position(|w| w == b"weird\0").unwrap();
        v.truncate(pos + 2);
        // The truncated data makes the length-prefixed read fail.
        assert!(parse_capture("Ubuntu", &v).is_err());
    }

    #[test]
    fn missing_effective_falls_back_with_warning() {
        let v = b"OSENV1\0user\0u\0home\0/home/u\0shell\0/bin/bash\0base\0A=1\0end-base\0effective\0\0end-effective\0";
        let s = parse_capture("D", v).unwrap();
        assert_eq!(s.effective_env.get("A"), Some("1"));
        assert_eq!(s.warnings.len(), 1);
    }

    #[test]
    fn wsl_conf_parsing() {
        assert!(parse_append_windows_path(""));
        assert!(!parse_append_windows_path(
            "[interop]\nappendWindowsPath = false\n"
        ));
        assert!(parse_append_windows_path(
            "[automount]\nappendWindowsPath=false\n"
        ));
    }

    #[test]
    fn scripts_are_posix_sh_syntax() {
        // Syntax-check the shipped scripts with the local /bin/sh when available (Linux CI and WSL).
        if !std::path::Path::new("/bin/sh").exists() {
            return;
        }
        for s in [
            CAPTURE_SCRIPT,
            WRITE_SCRIPT,
            READ_SCRIPT,
            LOOKUP_SCRIPT,
            RUN_SCRIPT,
        ] {
            let out = std::process::Command::new("/bin/sh")
                .args(["-n", "-c", s])
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        }
    }

    #[cfg(unix)]
    #[test]
    fn write_script_round_trip_locally() {
        // Exercise the shipped write script with the local shell on a temp file (no WSL needed).
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("profile");
        std::fs::write(&f, b"old\n").unwrap();
        let run = |expected: &str, content: &[u8]| {
            let mut c = std::process::Command::new("/bin/sh");
            c.args([
                "-c",
                WRITE_SCRIPT,
                "sh",
                "x",
                f.to_str().unwrap(),
                expected,
                "644",
            ]);
            c.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let mut ch = c.spawn().unwrap();
            ch.stdin.take().unwrap().write_all(content).unwrap();
            ch.wait_with_output().unwrap()
        };
        let o = run("wrong", b"new\n");
        assert_eq!(o.status.code(), Some(3));
        assert_eq!(std::fs::read(&f).unwrap(), b"old\n");
        let o = run(&sha256_hex(b"old\n"), b"new\n");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(std::fs::read(&f).unwrap(), b"new\n");
        assert_eq!(
            std::fs::read(dir.path().join("profile.osenvmanager.bak")).unwrap(),
            b"old\n"
        );
        assert!(String::from_utf8_lossy(&o.stdout).contains(&sha256_hex(b"new\n")));
        // Symlinks are followed: the link stays a link.
        let target = dir.path().join("real");
        std::fs::write(&target, b"r\n").unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let mut c = std::process::Command::new("/bin/sh");
        c.args([
            "-c",
            WRITE_SCRIPT,
            "sh",
            "x",
            link.to_str().unwrap(),
            &sha256_hex(b"r\n"),
            "644",
        ]);
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut ch = c.spawn().unwrap();
        ch.stdin.take().unwrap().write_all(b"r2\n").unwrap();
        assert!(ch.wait_with_output().unwrap().status.success());
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read(&target).unwrap(), b"r2\n");
        // New file creation requires "-".
        let nf = dir.path().join("sub/new.sh");
        let mut c = std::process::Command::new("/bin/sh");
        c.args(["-c", WRITE_SCRIPT, "sh", "x", nf.to_str().unwrap(), "-", "644"]);
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut ch = c.spawn().unwrap();
        ch.stdin.take().unwrap().write_all(b"n\n").unwrap();
        assert!(ch.wait_with_output().unwrap().status.success());
        assert_eq!(std::fs::read(&nf).unwrap(), b"n\n");
    }
}
