# Proposal

## Why

Developers who work in WSL have environment variables scattered across several shell start-up files in each
distribution, and there is no tool that shows the effective values together with where they are defined.
Editing those files by hand risks breaking login shells, and existing tools start stopped distributions just to
read them. OS Environment Manager must manage WSL environments as safely as Windows ones (P0, brief §3.2).

## What Changes

- List all installed WSL distributions with their state without starting them; start a stopped distribution only
  when the user explicitly loads it.
- Show the effective environment of the default user's login interactive shell, the values provided by WSL
  before start-up files run, and runtime-injected variables.
- Parse start-up files and show every definition with `file:line`; mark the effective and overridden ones.
- Edit simple definitions in place, preserving every other byte; add new user variables in a marked managed
  block in the login-shell start-up file; add system variables in `/etc/profile.d/osenvmanager.sh` as root.
- Show complex or conditional definitions read-only with the reason; quote values safely.
- Keep full Windows functionality when WSL is missing; switch quickly between Windows and each distribution.

## Capabilities

### New Capabilities

- `wsl-variables`: discovery of WSL distributions and viewing/editing of their environment variables and shell
  start-up file definitions.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (core; includes "multiple WSL distributions").
- `envcore`: POSIX shell start-up file parser and editor, managed-block logic, quoting, start-up order model,
  POSIX `$NAME` expansion for display.
- `envsys`: WSL discovery (Lxss registry, `wsl.exe --list --running --quiet`), command execution through
  `wsl.exe --exec` with stdin transport, environment capture, fixed apply script.
- `osenvmanager`: environment selector, WSL view, load/refresh actions, file diff preview.
- Relies on `change-review`, `backup-restore`, `configuration-integrity`, `variable-filtering`,
  `path-management`.
- Writes only inside WSL distributions (user start-up files, `/etc/profile.d/osenvmanager.sh`, existing simple
  definitions). No network access.
