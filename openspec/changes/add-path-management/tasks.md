# Tasks

## 1. List model (envcore)

- [ ] 1.1 Implement `envcore::pathlist` parse/serialise for Windows and POSIX formats with self-references, empty entries, quotes and trailing separators; verify with property tests that parse → serialise is byte-identical for unmodified lists.
- [ ] 1.2 Implement list edit operations (insert, edit, remove, move, multi-move); verify with unit tests including boundary moves that produce no operation.
- [ ] 1.3 Implement normalisation and duplicate detection for both formats; verify with unit tests for each duplicate scenario.
- [ ] 1.4 Implement empty, whitespace-only, unresolved-reference and REG_SZ-not-expanded detection; verify with unit tests.
- [ ] 1.5 Implement separator validation and Windows-path detection in WSL lists; verify with unit tests.
- [ ] 1.6 Implement the WSL contribution analysis and write-back planner (contributing definition, managed-block prepend/append, blocked cross-definition reorder); verify with unit tests on fixture start-up files.
- [ ] 1.7 Implement executable-conflict computation from directory listings (PATHEXT on Windows, execute bit in WSL); verify with unit tests.

## 2. System access (envsys)

- [ ] 2.1 Implement background existence checks with UNC timeout and `Unknown` status; verify with tests on temporary directories and a non-routable UNC path.
- [ ] 2.2 Implement Windows directory executable listing and the batched WSL existence/executable script; verify the script with `/bin/sh` in Linux CI.
- [ ] 2.3 Implement the folder picker, `wslpath -u` conversion and Explorer launch via `ShellExecuteExW`; verify conversion with a test distribution and the launcher with a test double.

## 3. PATH editor (osenvmanager)

- [ ] 3.1 Build the entry list (position, raw, expanded, origin, status icons) for user, system, effective and WSL lists; verify with UI tests on fixtures.
- [ ] 3.2 Build add/edit/remove, multi-select, drag-and-drop and Alt+Up/Alt+Down; verify with UI tests including keyboard-only reordering.
- [ ] 3.3 Build text and status filters, raw/expanded toggle and copy commands; verify with UI tests.
- [ ] 3.4 Build the entry details pane (duplicate-of, missing, unresolved, conflicting executables, priority explanation); verify with UI tests.
- [ ] 3.5 Add the entry-level PATH diff to the review; verify with a UI test for move + remove.
- [ ] 3.6 Enable the editor for `PSModulePath`, `PYTHONPATH`, `CLASSPATH` and "Edit as list"; verify with UI tests.
- [ ] 3.7 Document the PATH editor, detection rules and WSL write-back behaviour in `docs/user-guide.md`; verify each requirement is described.

## 4. Integration checks

- [ ] 4.1 Run an end-to-end Windows test on test registry roots that edits a `Path` containing `%JAVA_HOME%\bin` and verifies type and untouched entries; verify it passes in CI.
- [ ] 4.2 Run an end-to-end WSL test on temporary start-up files that prepends, removes and reorders entries; verify file contents byte-for-byte.
