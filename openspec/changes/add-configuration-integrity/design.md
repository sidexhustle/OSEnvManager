# Design

## Context

See `proposal.md` and `specs/configuration-integrity/spec.md`. The write paths are: registry writes (user scope
in-process, system scope via the elevated helper), WSL file writes via the fixed apply script, and the
application's own data files. `docs/architecture.md` already prescribes hash checks, `.osenvmanager.bak`,
same-directory temp files and atomic renames.

## Goals / Non-Goals

**Goals:**
- Make integrity properties enforceable by construction (APIs that cannot express unsafe writes).
- Make test isolation verifiable automatically, not by convention.

**Non-Goals:**
- Protecting against concurrent writers that bypass hash checks between check and rename (the window is
  milliseconds; documented).
- Repairing configuration damaged by other tools.

## Decisions

1. **Narrow write API.** `envsys::store::WinEnvStore` (implemented by `RegistryStore` and `MemoryStore`) exposes
   only setting one value with REG_SZ or REG_EXPAND_SZ and deleting one value of an Environment key; there is no
   "replace key" operation. Unsupported types are
   rejected by the planner (`envcore`) and again by the writer.
2. **Byte-level editing.** The shell editor works on `&[u8]` with byte ranges from the tokenizer; only the value
   range or whole definition lines are replaced. Written lines use the file's own line-ending convention; CRLF
   files additionally carry a warning shown in the details and the review.
3. **Apply script semantics.** `readlink -f` resolves symlinks (write the target); `stat -c %h` > 1 → exit code
   `HARDLINK`; `sha256sum` mismatch → `CONFLICT`; `cp -p` to `.osenvmanager.bak`; `mktemp "$dir/.osem.XXXXXX"`;
   `chown --reference`, `chmod --reference`; `mv -f`. A trap removes the temp file on failure.
4. **App data atomicity.** `envsys::storage::atomic_write(path, bytes)` writes a temporary sibling file, flushes
   (`sync_all`), renames with replace semantics (`MoveFileExW(MOVEFILE_REPLACE_EXISTING |
   MOVEFILE_WRITE_THROUGH)` on Windows).
5. **Process spawning.** Processes are started with `std::process::Command` argument lists only (AGENTS.md
   rule 3); where a single command line must be built, `envsys::util::quote_windows_arg` applies the documented
   `CommandLineToArgvW` rules; no API takes a shell string. `wsl.exe` calls use `--exec` with the constant scripts
   of `envsys::wsl`, so no Linux shell parses user data.
6. **Elevated helper.** Hash comparison in constant time; schema validation of every operation before the first
   write; the target key is hard-coded in the helper, not taken from the file.
7. **Test write guard.** Tests use `EnvKeys::test(id)` and WSL paths under `/tmp/osenvmanager-test-*` (AGENTS.md
   rule 1). In addition, every test binary enables the `test-guard` feature of `envsys`, with which registry writes
   to keys outside `HKCU\Software\OSEnvManagerTests\`, `broadcast_*` calls, and WSL writes outside test paths or
   test distributions named `OSEnvManagerTest-*` are refused. A CI job exports HKCU\Environment, the
   system Environment key and hashes of the runner's WSL start-up files before and after `cargo test` and fails on
   any difference. Test fixtures use RAII guards that delete their keys/directories on drop.

## Risks / Trade-offs

- [Feature unification could enable `test-guard` in release builds] → the feature is only enabled through
  dev-dependencies of test targets (Cargo resolver 2 keeps dev-dependency features out of normal builds);
  `--self-check` reports the guard state and the release workflow asserts that it is off.
- [CRLF start-up files already confuse shells] → the convention is preserved (never converted silently) and a
  warning explains the problem; a conversion could be offered later as an explicit, reviewable change.
- [Atomic rename changes the inode, breaking open file handles of editors] → acceptable; the same as most
  editors' save behaviour.
