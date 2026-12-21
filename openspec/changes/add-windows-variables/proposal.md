# Proposal

## Why

Developers edit Windows environment variables through the legacy System Properties dialog, which hides how user
and system scopes interact, which registry value type is used, what a value expands to and whether a change is
already in effect. Every other feature of OS Environment Manager (PATH, runtimes, profiles, backups) builds on a
correct, safe model of Windows user and system variables, so it has to come first.

## What Changes

- Add a Windows view listing user (HKCU), system (HKLM), volatile and process-only variables with scope,
  configuration source, registry value type, raw value and expanded value.
- Show the effective value a newly started process receives and the value the running application inherited,
  and flag differences as "not yet in effect".
- Create, edit and delete user and system variables through the pending change set; preserve `REG_SZ` /
  `REG_EXPAND_SZ`; validate names and values; edit long and multiline values; copy names and values.
- Refresh on demand (F5) and when Windows broadcasts an environment change.
- Request elevation through UAC only when system-scope changes are applied; volatile variables are read-only.
- Broadcast `WM_SETTINGCHANGE("Environment")` after applying and report which changes need a new terminal or a
  restart to take effect.

## Capabilities

### New Capabilities

- `windows-variables`: viewing and editing Windows user and system environment variables, their scope, source,
  value type, raw, expanded, effective, inherited and temporary values.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (core, first in development order).
- `envcore`: domain model, Windows `%NAME%` expansion, fresh-environment simulation, validation, effect hints.
- `envsys`: registry read/write with injectable roots, `CreateEnvironmentBlock`, `WM_SETTINGCHANGE`
  broadcast/listener, elevated helper launch (`runas`).
- `osenvmanager`: Windows variables page, details panel, value editor, `--elevated-apply` entry point.
- Relies on `change-review` (apply pipeline), `backup-restore`, `configuration-integrity`,
  `variable-filtering` and `sensitive-values`.
- Touches HKCU\Environment, HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment and
  HKCU\Volatile Environment (read-only). No network access.
