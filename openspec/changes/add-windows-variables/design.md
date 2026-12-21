# Design

## Context

Greenfield implementation following `docs/architecture.md`. Windows stores persistent variables in
HKCU\Environment (user) and HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment (system); logon
session values live in HKCU\Volatile Environment. A new process gets an environment built by
`CreateEnvironmentBlock`, while the running application keeps the block it inherited. Requirements are in
`specs/windows-variables/spec.md`; motivation in `proposal.md`.

## Goals / Non-Goals

**Goals:**
- Exact, type-preserving read/write of the two persistent Environment keys.
- A pure, testable simulation of the fresh user environment so previews of pending changes are exact.
- Least privilege: the main process never runs elevated by design; only system-scope writes are elevated.

**Non-Goals:**
- Editing per-process environments of other running programs.
- Supporting registry value types other than REG_SZ/REG_EXPAND_SZ (shown read-only, see
  `configuration-integrity`).
- Group Policy or domain-pushed variables (shown as ordinary values; Group Policy may overwrite them, which is
  documented in known limitations).

## Decisions

1. **Injectable registry keys.** `envsys::win::envkeys::EnvKeys` names the user, system and volatile keys:
   `EnvKeys::real()` in production, `EnvKeys::test(id)` (under `HKCU\Software\OSEnvManagerTests\<id>`) in tests.
   `RegistryStore` (implementing `envsys::store::WinEnvStore`; `MemoryStore` for UI tests) reads raw data and type
   through `envsys::win::registry` without expansion. *Alternative:* mocking the Win32 API — rejected, it would not
   prove type preservation.
2. **Two sources of "effective".** The current effective environment comes from
   `CreateEnvironmentBlock(user token, bInherit = FALSE)` (`fresh_environment`, ground truth). Previews of pending
   changes use `envcore::winenv::simulate_fresh_env`, which mirrors its ordering (system, then user; REG_SZ before REG_EXPAND_SZ; user `Path`
   appended to system `Path`; the precedence of volatile values is pinned down by the comparison test). A
   read-only integration test asserts that `simulation_mismatches` is empty for the current registry on the CI
   runner.
3. **Inherited snapshot.** `process_environment()` is captured once at start-up and never refreshed; it is what
   the running process actually has.
4. **Own expansion engine.** `envcore::expand::expand_windows` implements `%NAME%` expansion against a given map
   (case-insensitive, unknown kept literally, single pass, reports unresolved references).
   `ExpandEnvironmentStringsW` is not used because it expands against the process' own, possibly stale,
   environment.
5. **User-scope writes in-process, system-scope writes through an elevated helper.** User operations use
   `RegSetValueExW`/`RegDeleteValueW` with the original type. System operations are serialised to a file in a
   per-user directory with an owner-only ACL; the app starts itself with `ShellExecuteExW("runas")` and
   `--elevated-apply <file> --sha256 <hash>`. The helper verifies the hash, accepts only REG_SZ/REG_EXPAND_SZ
   operations on the system Environment key, writes, re-reads, writes a result file and exits
   (`envsys::apply::{ElevatedRequest, run_elevated_request, HelperElevator}`, `win::misc::run_elevated_and_wait`).
   `ERROR_CANCELLED` from `ShellExecuteExW` means the UAC prompt was cancelled. *Alternatives:* a second helper executable (larger
   distribution, two binaries to sign) or a COM elevation moniker (registration needed) — rejected.
6. **Broadcast and listener.** After a successful apply, `broadcast_environment_change` calls `SendMessageTimeoutW(HWND_BROADCAST,
   WM_SETTINGCHANGE, 0, "Environment", SMTO_ABORTIFHUNG, 5000)` runs on a worker thread. Incoming
   WM_SETTINGCHANGE("Environment") messages are observed by the window procedure and turned into a refresh event
   (coalesced within 300 ms) — no polling.
7. **Effect hints.** `envcore` attaches an `EffectHint` to every applied operation (new processes; restart
   running programs; services after reboot for system scope) so `change-review` can render the result report
   without Windows-specific logic in the UI.

## Risks / Trade-offs

- [Simulation diverges from `CreateEnvironmentBlock` in edge cases (trailing `;`, volatile overrides)] → the
  comparison test plus fixtures captured from real machines; previews label themselves as "computed".
- [Explorer or other programs ignore WM_SETTINGCHANGE] → the result report tells users to restart programs; the
  app never claims more than "effective for new processes started afterwards".
- [UAC prompt hidden behind the window] → the helper is started with the main window as owner so the prompt is
  foreground; a cancelled or timed-out helper aborts and rolls back.
- [Group Policy rewrites values after apply] → verification re-reads immediately; later rewrites are outside the
  app's control and documented.
