# Design

## Context

See `proposal.md` for motivation and `specs/wsl-variables/spec.md` for requirements. WSL distributions are
registered under `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss\{GUID}` (name, version, base path, default
UID); `DefaultDistribution` names the default one. All interaction with a distribution goes through
`wsl.exe`. Starting a distribution costs seconds and memory, so it must be explicit.

## Goals / Non-Goals

**Goals:**
- Never start a distribution implicitly; never leave processes behind.
- Byte-preserving edits of POSIX shell start-up files; anything not provably safe is read-only.
- No user data ever placed on a command line (injection-proof transport).

**Non-Goals:**
- Editing fish, csh/tcsh, nushell or PowerShell-in-WSL configuration (read-only).
- Following arbitrary `source` chains with computed paths, or evaluating shell code statically.
- Managing `/etc/wsl.conf` or `.wslconfig` (only read for interop information).

## Decisions

1. **Discovery without start (`envsys::wsl::list_distros`).** Read the Lxss registry keys for names, versions and the default; run
   `wsl.exe --list --running --quiet` (with `WSL_UTF8=1`, falling back to UTF-16LE decoding) for state. Neither
   starts a distribution or the VM. Runs on a background thread at start-up.
2. **Fixed-script execution.** Every call is `wsl.exe -d <name> [-u root] --exec /bin/sh -c '<constant script>' sh
   <args…>` built as an argument vector; file contents travel through stdin and results through stdout. Scripts
   are constants compiled into the binary and unit-tested with `/bin/sh` on Linux.
3. **Environment capture.** Effective: `--exec <login shell> -l -i -c '<constant marker script>'` run under
   `setsid` and `timeout -s KILL 25` when available (no controlling terminal, bounded time), stdin = `/dev/null`; the script prints a fixed begin marker, `env -0`
   and an end marker so start-up noise is ignored. Inherited: `--exec /usr/bin/env -0`. Default user and shell:
   `getent passwd "$(id -un)"`. The `wsl.exe` child is killed on timeout and the script runs in the foreground
   only, so nothing outlives the call.
4. **Shell parser/editor (`envcore::shellcfg`).** A line-oriented tokenizer for the POSIX subset: comments, quotes,
   `export`, simple assignments, `. file`/`source file` with literal paths, and block keywords (`if/fi`,
   `for|while|until/done`, `case/esac`, function bodies, `{ }`), continuations and command substitution. Each
   definition records file, line, byte range of the value and an editability verdict with reason. Edits splice
   only the value byte range; deletes remove whole lines; all other bytes are copied unchanged, and written lines
   use the file's line-ending convention (see `configuration-integrity`).
5. **Start-up order model.** Per shell (bash, zsh, sh/dash) a static order of files (e.g. bash login:
   `/etc/profile` → `/etc/profile.d/*.sh` → first of `~/.bash_profile`, `~/.bash_login`, `~/.profile`, plus
   literal `source` targets such as `~/.bashrc`). The last definition in order is "effective"; this is
   cross-checked against the captured effective value and flagged "uncertain" on mismatch.
6. **Managed block and quoting.** Block markers `shellcfg::BLOCK_BEGIN`/`BLOCK_END`, target file from
   `shellcfg::managed_target`, system file `SYSTEM_MANAGED_FILE`; one `export NAME="…"` per line rendered by
   `shellcfg::render_value`. Quoting inside
   double quotes escapes `\`, `"`, backquote and every `$` not followed by `NAME` or `{NAME}`.
7. **Atomic apply script (`envsys::wsl::WRITE_SCRIPT`, `write_file`).** Arguments: target path, expected SHA-256 (or `absent`), backup flag. The script
   resolves symlinks, compares the hash (abort on mismatch), copies the original to `<file>.osenvmanager.bak`,
   writes stdin to a `mktemp` file in the same directory, copies owner/mode with `chown/chmod --reference`, then
   `mv -f` (atomic rename). Exit codes map to typed errors in `envsys::wsl`.
8. **Caching.** A loaded distribution's snapshot stays in memory until the user refreshes it; switching
   environments never re-runs a shell.

## Risks / Trade-offs

- [Distribution images without `timeout`, `getent` or `sha256sum`] → probe once per load; fall back to
  `busybox` applets or mark the distribution read-only with a reason.
- [Static start-up order differs from the real shell (distribution-specific patches)] → the captured effective
  environment is the source of truth for values; definitions show "uncertain" when the model disagrees.
- [Start-up files with side effects run during capture] → unavoidable for correctness; done only on explicit load
  or refresh, documented in the user guide.
- [`wsl.exe` output encoding changes between WSL releases] → tolerant decoder with tests for UTF-8 and UTF-16LE.
