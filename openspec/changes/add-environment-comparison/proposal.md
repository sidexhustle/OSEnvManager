# Proposal

## Why

Developers regularly need to answer "why does it work in WSL but not on Windows?", "what changed since last
week's backup?" or "how does my Java 8 profile differ from the company profile?". Today that means exporting
environments and diffing text by hand, which breaks on PATH order, case rules and path formats. The brief
(§3.7, P2) asks for structured comparisons with clear highlighting.

## What Changes

- Compare Windows user vs system, Windows vs WSL, distribution vs distribution, current vs profile, current vs
  backup and profile vs profile (and other combinations of these sides).
- Highlight missing variables, different values, duplicate definitions, overridden values, PATH differences
  (entry-level, with order and Windows↔WSL path translation for display) and runtime version differences.
- Filter to differences only; use the variable-list presets; keep sensitive values masked.

## Capabilities

### New Capabilities

- `environment-comparison`: structured comparison of two environment configurations from live environments,
  profiles and backups.

### Modified Capabilities

None.

## Impact

- **Priority: P2** (environment comparison).
- `envcore`: `compare` module (side projection, name matching rules, PATH alignment, path translation, runtime
  comparison).
- `osenvmanager`: Compare page with side pickers and result views.
- Uses snapshots from `windows-variables` and `wsl-variables`, profiles from `environment-profiles`, backups from
  `backup-restore`, runtimes from `runtime-management`, presets from `variable-filtering`, masking from
  `sensitive-values`. Read-only: never writes configuration.
