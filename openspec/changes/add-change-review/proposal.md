# Proposal

## Why

Environment changes are hard to undo once tools and terminals have picked them up, and partial writes (for
example a user-scope change succeeding while the system-scope change fails) leave machines in inconsistent
states. The brief requires previewing and confirming all changes, never modifying anything silently, recovering
from failed or partial operations and telling users what still needs a new terminal or restart (§3.1, §4, §6).

## What Changes

- One pending change set across Windows scopes and WSL distributions, fed by every editing feature.
- Visual states for existing, modified, new, deleted, conflicting, hidden, read-only and requires-elevation
  items.
- A review screen with before/after values, PATH entry differences, WSL file diffs, elevation needs and expected
  effect; discard one or all.
- A safe apply pipeline: validation, external-modification conflict detection, automatic backup, journaled
  writes, verification, automatic rollback, crash recovery at next start-up.
- A result report that separates "persisted and effective for new processes" from "needs a new terminal /
  application restart / computer restart"; no silent modification anywhere.

## Capabilities

### New Capabilities

- `change-review`: pending change set, visual change states, review/preview, discard, and the transactional
  apply pipeline with result reporting and recovery.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (change preview and confirmation; recovery from failed changes).
- `envcore`: `ChangeSet` with captured originals, coalescing, validation, conflict comparison, result and effect
  model.
- `envsys`: registry and WSL writers, elevated helper, verification reads.
- `osenvmanager`: review page, state badges, apply orchestrator on a background thread, apply journal, start-up
  recovery prompt, close-with-pending-changes prompt.
- Every editing capability (`windows-variables`, `wsl-variables`, `path-management`, `runtime-management`,
  `environment-profiles`, `backup-restore`, `environment-diagnostics`, `configuration-exchange`) produces
  operations for this pipeline; `backup-restore` provides the automatic backup.
