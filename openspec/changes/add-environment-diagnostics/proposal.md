# Proposal

## Why

Many environment problems are silent: a PATH entry to an uninstalled JDK, `JAVA_HOME` disagreeing with `java`
on PATH, a variable defined in `~/.profile` that bash never reads because `~/.bash_profile` exists, or a change
that running terminals have not picked up. Developers notice them only when builds fail. The brief (§3.9, P1)
requires diagnostics that explain what, why, where, how to fix and with what impact — and never change anything
on their own.

## What Changes

- A diagnostics engine over loaded Windows and WSL snapshots: broken/duplicate/empty PATH entries, unresolved and
  circular references, conflicting definitions, empty values, same-named executables, runtime version conflicts,
  unexpected overrides (including Windows executables used inside WSL), potentially obsolete entries, changes not
  yet in effect and definitions without effect.
- Findings with severity, what/why/environment/suggestion/impact, navigation to the affected item, filters, and a
  persistent "ignore".
- Optional fix proposals that become pending changes only by explicit user action; findings introduced by the
  pending change set are shown in the review.

## Capabilities

### New Capabilities

- `environment-diagnostics`: detection, explanation and optional fix proposals for environment configuration
  problems on Windows and WSL.

### Modified Capabilities

None.

## Impact

- **Priority: P1** (diagnostics; conflict detection). Includes the "advanced runtime diagnostics" listed as P2 in
  brief §10.
- `envcore`: `diag` module with pure rule functions, finding model, fix-proposal builders.
- `envsys`: file-system facts (existence, executables) gathered in the background.
- `osenvmanager`: Diagnostics page, finding details, ignore list, review integration.
- Uses `path-management`, `runtime-management`, `executable-lookup`, `windows-variables`, `wsl-variables`;
  produces operations for `change-review`.
