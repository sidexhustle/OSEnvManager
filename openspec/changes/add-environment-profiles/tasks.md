# Tasks

## 1. Profile model and planner (envcore)

- [ ] 1.1 Implement the `Profile` model with targets, usage mode and case-insensitive unique names; verify serialisation round trips in unit tests.
- [ ] 1.2 Implement idempotent PATH operations (prepend moves, append-if-absent, remove-all-equal) for Windows and POSIX lists; verify with unit tests for each scenario.
- [ ] 1.3 Implement the profile planner with type preservation, runtime resolution and `MatchReport`; verify with unit tests for active, partial, unresolved and blocked settings.
- [ ] 1.4 Verify with a unit test that planning an already applied profile produces an empty change set.

## 2. Storage (osenvmanager)

- [ ] 2.1 Implement `profiles.json` storage with schema version, atomic writes, unknown-field preservation and DPAPI-protected sensitive values; verify with tests on temporary directories.
- [ ] 2.2 Record profile apply results (profile id, backup id, targets) for Undo last profile; verify with a unit test.

## 3. Profiles UI (osenvmanager)

- [ ] 3.1 Build the Profiles page (list with target, usage and match state; create, edit, duplicate, rename, delete); verify with UI tests that no configuration writer is called.
- [ ] 3.2 Build the profile editor (variables with optional type, PATH operations, runtime selections, target, usage mode) and Create from selection; verify with UI tests.
- [ ] 3.3 Build preview and Apply (feeding the review) and the unavailable-target state; verify with UI tests.
- [ ] 3.4 Build the Ctrl+P switcher with filter, keyboard navigation and match markers; verify with UI tests.
- [ ] 3.5 Build Undo last profile via selective restore; verify with an integration test on test registry roots that the original values return.
- [ ] 3.6 Wire import/export through `configuration-exchange` with Rename/Replace on collisions; verify with a round-trip test.
- [ ] 3.7 Document profiles, usage modes, switching and undo in `docs/user-guide.md`; verify each requirement is described.
