# Design

## Context

See `proposal.md` and `specs/temporary-environments/spec.md`. Profiles come from `environment-profiles`; the base
environment for Windows launches is the fresh user environment (`CreateEnvironmentBlock`), not the possibly stale
environment the application inherited.

## Goals / Non-Goals

**Goals:**
- Exactly the same environment semantics as a persistent apply, but scoped to one process tree.
- No values on command lines or in files; no lingering helper processes.

**Non-Goals:**
- Changing the environment of already running processes.
- Launching Windows Terminal profiles by name (the default terminal application, including Windows Terminal via
  default-terminal hand-off, hosts the launched console).

## Decisions

1. **Environment construction (`envcore::profiles::launch_env`).** Start from the base map, apply profile variable
   operations, PATH operations (same idempotent rules as profiles) and runtime selections (home variable + bin
   directory first), then add `OSENVMANAGER_PROFILE`. Pure function with unit tests.
2. **Windows launch (`envsys::win::launch::launch_detached`, new).** `CreateProcessW` with `CREATE_UNICODE_ENVIRONMENT |
   CREATE_NEW_CONSOLE` (terminals) or default creation flags (GUI applications), explicit
   `lpCurrentDirectory`, argument vector quoted per `CommandLineToArgvW` rules; process and thread handles are
   closed immediately. Terminal executables: `%SystemRoot%\System32\cmd.exe`,
   `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`; `pwsh.exe` via App Paths, `Program
   Files\PowerShell\7` and PATH lookup.
3. **WSL launch.** Values are placed in `wsl.exe`'s environment as `OSEM_N`, `OSEM_K<i>` (name) and `OSEM_V<i>`
   (value) and listed in `WSLENV` (appended to any existing `WSLENV`). `wsl.exe -d <name> --exec /bin/sh -c
   '<constant bootstrap>' sh <login shell>` starts the user's shell so that it first runs its normal start-up
   files and then a constant override script exports each `OSEM_K<i>` name with its `OSEM_V<i>` value (no
   `eval`) and unsets the transport variables. bash: `--rcfile` read from an inherited descriptor carrying the
   constant script; zsh: a temporary `ZDOTDIR` containing only constant scripts that source the user's files. No
   file ever contains a value.
4. **Recent applications** are stored per profile id in `settings.json` (paths and arguments only; arguments are
   user-provided and never contain profile values).

## Risks / Trade-offs

- [Shells other than bash/zsh/sh cannot receive overrides after start-up] → for unsupported shells the override
  is applied before the shell starts and the dialog warns that start-up files may override profile values.
- [Applications that re-read the registry environment (rare) ignore the temporary values] → documented in known
  limitations.
- [`WSLENV` size limits with many variables] → profiles with very large values report an error before launch.
