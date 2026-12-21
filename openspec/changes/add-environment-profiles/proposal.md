# Proposal

## Why

Developers repeatedly switch between sets of settings — a legacy Java 8 project, the company's Java 17 stack, a
Python data project — and re-create the same variables, PATH entries and runtime selections by hand each time.
The brief (§3.6, P1) asks for reusable profiles that can be previewed, applied, switched quickly, imported,
exported and undone, used persistently or temporarily.

## What Changes

- Profiles containing variables (set/unset with optional type), PATH operations (prepend/append/remove),
  runtime selections, a target environment (Windows user/system scope or a WSL distribution and scope) and a usage
  mode (persistent + temporary, or temporary only).
- Create (empty or from current selection), edit, duplicate, rename, delete.
- Preview against the current configuration with match state; apply through the review pipeline.
- Quick switcher (Ctrl+P) with active/partial markers; Undo last profile.
- Import/export via the portable exchange format with sensitive values protected.

## Capabilities

### New Capabilities

- `environment-profiles`: definition, storage, preview, persistent application, switching, undo and exchange of
  reusable environment profiles.

### Modified Capabilities

None.

## Impact

- **Priority: P1** (developer productivity). Temporary use of profiles is specified in `temporary-environments`
  (P2).
- `envcore`: profile model, idempotent PATH operations, profile planner and match state.
- `osenvmanager`: Profiles page, profile editor, Ctrl+P switcher, `profiles.json` storage (DPAPI for sensitive
  values), Undo last profile.
- Relies on `change-review`, `backup-restore`, `runtime-management`, `sensitive-values`,
  `configuration-exchange`; used by `temporary-environments` and `environment-comparison`.
