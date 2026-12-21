# Proposal

## Why

A wrong PATH or a deleted variable can break every tool on a developer machine, and Windows offers no history
of environment changes. The brief (§3.8, P0) requires automatic preservation before every persistent change,
manual backups, comparison, complete and selective restore, retention control and recovery from failed changes,
with backups kept local, private and protected.

## What Changes

- Automatic backup of every affected scope/file before each apply (including restores, profiles, runtime
  switches, imports).
- Manual backups of Windows user/system scopes and loaded WSL distributions, with notes.
- Backup history with metadata readable without decryption; pin, unpin, delete.
- Compare any backup with the current configuration.
- Complete or selective restore (single variables, single PATH entries) through the review pipeline.
- Configurable retention (count and age) that never removes pinned or manual backups.
- DPAPI per-user encryption, integrity checks, local storage only; recovery offers after failed applies;
  export of a backup as a portable file.

## Capabilities

### New Capabilities

- `backup-restore`: creation, listing, comparison, restoration, retention and protection of environment
  configuration backups.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (automatic backup and restoration). Selective restoration is listed as P2 in brief §10; it is
  delivered within this capability and may be implemented after the P0 parts.
- `envcore`: snapshot model, restore planner (full and selective, PATH entry positioning), retention policy.
- `envsys`: DPAPI protect/unprotect, WSL file capture.
- `osenvmanager`: backups page, history, compare view, restore actions, retention settings, data directory
  (`%LOCALAPPDATA%\OSEnvManager\backups` or portable `data\backups`).
- Used by `change-review` (automatic backup, recovery) and `environment-profiles` (undo last apply); export uses
  `configuration-exchange`.
