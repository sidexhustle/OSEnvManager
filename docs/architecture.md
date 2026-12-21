# Architecture

OS Environment Manager is a single, portable Windows 11 x64 executable written in Rust. It reads and edits
Windows environment variables (registry) and WSL shell configuration, and renders its UI with
[egui](https://github.com/emilk/egui) through a small CPU renderer — no GPU, WebView or runtime installation.

See `docs/adr/` for the reasoning behind each major decision.

## Crates

```
crates/
  envcore/      Pure domain logic. No OS calls except std::fs where a path is explicitly passed in.
                Fully unit-tested on Linux and Windows.
  envsys/       Operating-system integration: Windows registry, environment blocks, WM_SETTINGCHANGE,
                DPAPI, elevation helper, process launching, file version info, clipboard, theme;
                WSL discovery and execution through wsl.exe. Compiles on non-Windows with stubs that
                return `Unsupported` so the workspace (and UI tests) build everywhere.
  softrender/   egui CPU renderer (tile-based, multi-threaded rasterizer) and a winit + softbuffer
                runner that replaces eframe. Knows nothing about environment variables.
  osenvmanager/ The application: UI pages, application state, background tasks, settings, CLI entry
                points (`--version`, `--self-check`, `--elevated-apply`). Produces `OSEnvManager.exe`.
```

Dependency direction: `osenvmanager → envsys → envcore`, `osenvmanager → softrender`. `envcore` never depends
on the other crates.

## Domain model (envcore)

| Concept | Meaning |
|---|---|
| `EnvKind` | `Windows` or `Wsl { distro }` — the environment the user is looking at. |
| `Scope` | Where a definition lives: Windows `User` (HKCU\Environment), `System` (HKLM ...\Session Manager\Environment), `Volatile` (HKCU\Volatile Environment, read-only), `Process` (inherited by this app only); WSL `UserFile`, `SystemFile`, `Managed` block, `Runtime` (injected by WSL/shell). |
| Definition | One persisted assignment of a variable: scope, source (registry key or file:line), raw value, value type (`REG_SZ`/`REG_EXPAND_SZ`, or shell quoting), editability. |
| Effective value | What a *new* process/shell gets. Windows: `CreateEnvironmentBlock(token, FALSE)` (registry-derived, fresh). WSL: environment printed by the user's login + interactive shell. |
| Inherited value | What *this* process inherited (Windows) / what `wsl.exe --exec` provides before any shell startup file runs (WSL). Differences from the effective value mean "changes not yet in effect" or "set by shell startup". |
| Temporary value | Exists only at runtime (volatile environment, process-only values, WSL-injected values, temporary profile sessions). Never persisted by the app. |
| `ChangeSet` | Ordered pending operations (`Set`/`Delete` per target+name, `SetPathList`) with the original value captured when the edit started (optimistic concurrency). Nothing is written until the user reviews and applies. |

### Variable classification (smart filtering)

Each variable gets a set of categories: `configurable`, `user`, `system`, `runtime_only`, `read_only`,
`conflict`, `hidden` (with a human-readable reason), `sensitive`, `requires_admin`. A built-in knowledge base lists
runtime-generated names (e.g. `NUMBER_OF_PROCESSORS`, `SESSIONNAME`, `PWD`, `SHLVL`, `WSL_INTEROP`); generated
variables are hidden by default *only when they are not user-defined*. Users can hide/unhide any variable; the
reason is always shown. The app never deletes a variable on its own.

### PATH model

A PATH list is parsed into entries while preserving raw text (`%JAVA_HOME%\bin`, `$HOME/bin`, quotes, empty
entries, trailing separator). Each entry has: raw text, expanded text, scope, status flags (missing, duplicate-of,
empty, unresolved reference, quoted). Re-serialisation of an unmodified list is byte-identical. Windows uses `;`,
case-insensitive comparison and `PATHEXT`; WSL uses `:` and case-sensitive comparison. A WSL PATH assignment line
such as `export PATH="$HOME/bin:$PATH"` is modelled as a list containing a self-reference element.

### Expansion

Windows `%NAME%` expansion follows Windows rules (case-insensitive, unknown references kept literally, single
pass). The fresh-environment simulation used for previews mirrors `CreateEnvironmentBlock` ordering (system then
user; `REG_SZ` before `REG_EXPAND_SZ`; user `Path` appended to system `Path`). POSIX `$NAME`/`${NAME}` expansion is
used for WSL display only. Reference graphs detect unresolved and circular references.

## Persistence and safety (envsys + osenvmanager)

### Applying changes (Windows)

1. Validate (names, NUL, length ≤ 32 767, value type).
2. Re-read current values; if any differ from the originals captured in the `ChangeSet`, abort with a conflict
   report (no write happens).
3. Create an automatic, DPAPI-encrypted backup of every affected scope.
4. Write a journal (`apply-journal.json`) describing the operation.
5. Apply user-scope operations in-process (`RegSetValueExW`/`RegDeleteValueW`), preserving the value type.
6. Apply system-scope operations through the elevated helper: the app writes the operations to a file and starts
   itself with `runas` and `--elevated-apply <file> --sha256 <hash>`; the helper refuses to run if the file hash
   differs, validates every operation, writes only to the system Environment key, verifies and reports a result
   file. Cancelling UAC aborts the whole apply and rolls back user-scope operations.
7. Verify by re-reading; on any failure roll back from the captured originals and report.
8. Broadcast `WM_SETTINGCHANGE("Environment")` with a timeout; remove the journal.
9. Report per change whether it is effective for new processes or needs a new terminal / restart.

A journal left behind by a crash is detected at start-up and the user is offered a restore from its backup.

### Applying changes (WSL)

WSL files are edited inside the distribution with `wsl.exe -d <distro> [-u root] --exec /bin/sh -c '<fixed
script>' sh <args>`; file content travels through stdin, never through a shell command line. The fixed script
checks the SHA-256 of the current file against the hash read earlier (abort on mismatch), keeps a `.osenvmanager.bak`
copy, writes to a temporary file in the same directory, restores owner and mode and renames atomically.

* Existing *simple* definitions (`export NAME=value`, `NAME=value` + `export NAME`, `/etc/environment` lines) are
  edited in place; every other byte of the file is preserved.
* New user variables go into a marked block in the login-shell start-up file (`~/.profile`,
  `~/.bash_profile`/`~/.bash_login` when present, `~/.zshenv` for zsh):
  `# >>> OS Environment Manager >>>` … `# <<< OS Environment Manager <<<`.
* New system variables go into `/etc/profile.d/osenvmanager.sh` (requires `wsl -u root`, shown as elevated).
* Definitions inside conditionals, functions, loops or multi-assignment lines are shown read-only with a reason.

Stopped distributions are listed from the registry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`) and
`wsl.exe --list --running --quiet`; they are never started unless the user explicitly loads them.

### Backups

Backups are JSON snapshots of the affected scopes (Windows values with types; WSL file contents with hashes),
encrypted with DPAPI (current user) and stored under `%LOCALAPPDATA%\OSEnvManager\backups`. A plain sidecar file
holds non-sensitive metadata (time, reason, scopes, counts) for fast listing. Retention is configurable; pinned and
manual backups are kept unless the user deletes them. Restores (complete or selective) are turned into a normal
`ChangeSet` and go through the same review/apply pipeline (which itself backs up first).

### Sensitive values

Sensitivity is detected from the name (e.g. `*_TOKEN`, `*SECRET*`, `*PASSWORD*`, `*_API_KEY`) and the value
(JWTs, `ghp_…`, `AKIA…`, private-key blocks, credentials in URLs) and can be overridden per variable. Sensitive
values are masked in the UI, excluded from the clipboard history when copied, never logged, DPAPI-protected at rest
(backups, profiles) and either excluded or passphrase-encrypted (Argon2id + AES-256-GCM) in exports.

## Runtimes, lookup and diagnostics

* Runtime discovery scans well-known install roots, `*_HOME` variables, PATH, PEP 514 registry keys and
  user-registered directories. Versions come from metadata files (`release`, `VERSION`, jar names, file version
  resources) without executing anything; executing `--version` is an explicit verification step.
* Switching a runtime is planned as a `ChangeSet` (home variable + `%HOME%\bin` PATH entry, removing conflicting
  user PATH entries) and previewed like any other change. Runtime managers (nvm-windows, pyenv-win, SDKMAN!, nvm,
  pyenv, …) are detected and switching is delegated to them; project files (`.nvmrc`, `.java-version`, …) are never
  modified.
* Executable lookup emulates `CreateProcess`/`cmd.exe` PATH + `PATHEXT` resolution on Windows and `command -v`
  style lookup in WSL, reporting all matches in priority order with their PATH entry and scope.
* Diagnostics are pure functions over loaded snapshots producing findings (what / why / environment / suggestion /
  impact) and optional proposed `ChangeSet`s that the user must review and apply explicitly.

## UI (osenvmanager + softrender)

* egui immediate-mode UI; repaint only on input or when a background task completes — zero idle CPU.
* `softrender` tessellates egui shapes and rasterises them on the CPU into a softbuffer surface. The frame is split
  into tiles; only tiles whose primitives changed are re-rasterised and presented.
* Fluent-inspired theme: Segoe UI Variable/Segoe UI and Segoe Fluent Icons loaded from `C:\Windows\Fonts` at run
  time (not bundled), system accent colour, light/dark following Windows or user choice, dark title bar via DWM.
* All slow work (WSL calls, runtime scans, version probes, apply) runs on background threads; results are sent back
  over channels.
* AccessKit (UI Automation) is enabled for screen readers and automated UI tests.

## Data locations

| Data | Location |
|---|---|
| Settings, profiles, hidden/sensitive marks | `%LOCALAPPDATA%\OSEnvManager\` (`settings.json`, `profiles.json`) |
| Backups | `%LOCALAPPDATA%\OSEnvManager\backups\` (DPAPI-encrypted) |
| Logs (no values) | `%LOCALAPPDATA%\OSEnvManager\logs\` |
| Portable mode | If `OSEnvManager.portable` exists next to the exe, everything lives in `.\data\` beside it |

No data ever leaves the machine; the application makes no network connections.
