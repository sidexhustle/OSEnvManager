# Tasks

## 1. Change set (envcore)

- [ ] 1.1 Implement `envcore::changes` (`ChangeSet`, `ChangeOp`, captured originals) with coalescing (last edit wins, no-op removal); verify with unit tests for the repeated-edit and edit-back scenarios.
- [ ] 1.2 Implement change-set validation (names, values, limits, list formats, types) returning per-operation problems; verify with unit tests.
- [ ] 1.3 Implement conflict comparison and re-base; verify with unit tests for registry values and file hashes.
- [ ] 1.4 Implement the result and effect model (`ApplyReport`, `ItemResult`, effect categories); verify with unit tests.

## 2. Apply pipeline (osenvmanager + envsys)

- [ ] 2.1 Drive `envsys::apply::apply` from a worker thread with progress messages and single-apply locking; verify with a test using fake writers that the steps run in the specified order.
- [ ] 2.2 Integrate the automatic backup step and abort-on-backup-failure; verify with a test that simulates a full disk.
- [ ] 2.3 Implement the journal (`envsys::storage::Journal`, metadata only, atomic writes) and start-up detection; verify with a unit test that the journal never contains values.
- [ ] 2.4 Implement verification by re-reading targets and rollback in reverse order; verify with fault-injection tests for system-part failure, WSL failure and verification mismatch on test registry roots and temporary files.
- [ ] 2.5 Implement the recovery dialog flow (Restore through review, Keep closes the journal); verify with a test that kills the apply process after the first write and restarts the app against the same data directory.

## 3. Review UI (osenvmanager)

- [ ] 3.1 Implement `ChangeState` badges with icon, label, colour and accessible name in variable and PATH lists; verify with UI tests in light, dark and high-contrast themes.
- [ ] 3.2 Implement the review page (grouping, before/after raw and expanded, PATH diffs, WSL diffs, elevation summary, effects) opened by Ctrl+S; verify with a UI test on a mixed change set.
- [ ] 3.3 Implement discard one / discard all; verify with UI tests that no writer is called.
- [ ] 3.4 Implement the progress view, result report and "Last result"; verify with UI tests.
- [ ] 3.5 Implement the close-with-pending-changes dialog; verify with UI tests for both pending and empty change sets.
- [ ] 3.6 Document review, apply, rollback and recovery in `docs/user-guide.md`; verify each requirement is described.

## 4. Integration checks

- [ ] 4.1 Run a regression test that starts, refreshes and exits the application against test roots and asserts that no value or file changed; verify it passes in CI.
- [ ] 4.2 Run the full apply/rollback/recovery suite on Windows CI with test registry roots and a temporary WSL file fixture; verify all scenarios of this spec pass.
