# Design

## Context

See `proposal.md` and `specs/change-review/spec.md`. The architecture (`docs/architecture.md`, "Applying
changes") fixes the pipeline order: validate → conflict check → backup → journal → user writes → elevated system
writes → WSL writes → verify → broadcast → report. Windows writes use the registry; WSL writes use the fixed
apply script; system-scope writes use the elevated helper.

## Goals / Non-Goals

**Goals:**
- All-or-nothing behaviour across Windows scopes and WSL distributions as far as the platforms allow.
- No sensitive value ever stored in plaintext by the pipeline (journal holds metadata only).
- The pipeline is testable end-to-end against test registry roots and temporary files.

**Non-Goals:**
- Multi-step undo/redo history of pending edits (discard is per operation or all).
- Applying a subset of the pending operations (users discard what they do not want).

## Decisions

1. **`envcore::changes`.** A `ChangeSet` of `Change { target: WriteTarget, op: ChangeOp, original }` with
   `ChangeOp::{Set, Delete, ReplaceFile}`. List edits are `Set` operations of the re-serialised list (entry-level
   preview from `list_diff`); `ReplaceFile` covers whole-file restores and runtime-manager files (default-version
   files or links); an `ExternalAction` variant is added only for runtime-manager commands without a file-level
   equivalent. Each change keeps the original captured at edit time (value + type, or file SHA-256). Coalescing
   key: (environment, scope, name or path) — last edit wins, the original is kept, and a change whose result
   equals its original is dropped. `preview` produces the review items.
2. **Apply engine (`envsys::apply::apply`).** Driven by an `osenvmanager` background task through `ApplyDeps`
   (store, `SystemElevator`, `WslIo`, backup store, journal) and reports progress over a channel; the UI only
   renders the `ApplyReport`. Order: Windows user scope → Windows system scope (one elevated helper run) →
   WSL distributions in name order. Rollback runs in reverse order from the in-memory originals.
3. **Conflict check** re-reads all targets immediately before the backup; a mismatch aborts with
   `ConflictReport { original, current, intended }`. "Re-base" recomputes the operation with the current value
   as the new original.
4. **Journal (`envsys::storage::Journal`).** `apply-journal.json` (atomic write) contains apply id, backup id, phase and the list of targets —
   never values. Created after the backup, updated after each target, deleted after the report is produced. On
   start-up a journal triggers the recovery dialog; Restore builds a change set from the referenced backup.
5. **Verification** compares re-read values (type + data) and file hashes with the intended results; a mismatch
   is an apply failure.
6. **Result model.** `ApplyReport` with one `ItemResult { status: ItemStatus, … }` per change (applied, failed,
   rolled back) plus effect hints and the backup id, kept in memory until the next apply ("Last result").
7. **States and accessibility.** A `ChangeState` enum drives icon (Segoe Fluent Icons), label, colour and the
   AccessKit name ("<name>, <scope>, <state>"); colour is never the only carrier.
8. **Close handling.** `CloseRequested` from the window is intercepted when the change set is non-empty or an
   apply is running (closing is deferred until the apply finishes).

## Risks / Trade-offs

- [True atomicity across registry and WSL is impossible] → ordered writes with captured originals, rollback,
  journal and backup; the report states exactly what was restored.
- [Rollback of a system-scope write needs a second UAC prompt] → the elevated helper performs its own rollback
  within the same run when verification fails; only cross-boundary rollbacks need a new prompt, which the report
  explains.
- [Crash between write and journal update] → the backup taken before the first write covers every target listed
  in the journal.
