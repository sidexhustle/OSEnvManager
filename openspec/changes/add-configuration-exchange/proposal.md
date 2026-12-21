# Proposal

## Why

Developers set up new machines, share a team's standard environment or keep an off-machine copy of their
configuration. Backups are DPAPI-bound to one Windows account, and profiles live in the local data directory, so a
portable, documented and safe file format is needed. The brief lists import/export of configurations (§3.8) and
advanced configuration import/export as P2 (§10), with no unprotected sensitive information in exported files (§6).

## What Changes

- Export selected scopes or variables (Windows user/system, loaded WSL distributions), profiles or a backup to a
  versioned, documented UTF-8 JSON format.
- Sensitive values excluded by default or passphrase-encrypted (Argon2id + AES-256-GCM).
- Import with full validation, preview, selection, target mapping and merge/replace modes, producing a reviewable
  change set (configuration) or new profiles (profiles).
- Clear rejection of invalid, oversized or newer-version files with file, problem and location.

## Capabilities

### New Capabilities

- `configuration-exchange`: portable export and validated import of environment configurations, profiles and
  backups.

### Modified Capabilities

None.

## Impact

- **Priority: P2** (advanced configuration import and export).
- `envcore`: `exchange` module (format model, validation with locations, import planner, merge/replace).
- `osenvmanager`: Export and Import dialogs; file pickers.
- Documentation: `docs/export-format.md` and a JSON Schema for the format.
- Relies on `sensitive-values` (encryption), `change-review`, `environment-profiles`, `backup-restore`.
