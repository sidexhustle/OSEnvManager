# Tasks

## 1. Shell model (envcore)

- [ ] 1.1 Implement the POSIX start-up file tokenizer in `envcore::shellcfg` (comments, quotes, export, assignments, `source`, block keywords, continuations, command substitution); verify with unit tests on fixture files from Ubuntu, Debian and Fedora defaults.
- [ ] 1.2 Implement definition extraction with file, line, value byte range and editability verdict plus reason; verify with unit tests for every read-only reason in the spec.
- [ ] 1.3 Implement the start-up order model for bash, zsh and sh/dash, including literal `source` targets; verify with unit tests for effective/overridden marking.
- [ ] 1.4 Implement in-place value edit and line delete preserving all other bytes (missing final newline, non-UTF-8 bytes, references, the file's line-ending convention per `configuration-integrity`); verify with byte-for-byte golden tests.
- [ ] 1.5 Implement managed-block insertion/update and target-file selection (`~/.bash_profile`, `~/.bash_login`, `~/.profile`, `~/.zshenv`); verify with unit tests for each scenario.
- [ ] 1.6 Implement value quoting (references expand, everything else literal) and NAME validation; verify by running generated lines through `/bin/sh`, `bash` and `zsh` in Linux CI and comparing the resulting values.
- [ ] 1.7 Implement POSIX `$NAME`/`${NAME}` display expansion; verify with unit tests.

## 2. WSL integration (envsys)

- [ ] 2.1 Implement distribution discovery from the Lxss registry and `wsl.exe --list --running --quiet` (UTF-8 and UTF-16LE); verify with parser unit tests and a Windows integration test that a stopped distribution stays stopped.
- [ ] 2.2 Implement the argument-vector `wsl.exe --exec` runner with stdin transport, timeout and kill; verify with a test that no process remains in the distribution after a timeout.
- [ ] 2.3 Implement capture of the effective environment (markers + `env -0`), the inherited environment and default user/shell; verify marker parsing with noisy start-up output in unit tests.
- [ ] 2.4 Implement the fixed atomic apply script (hash check, `.osenvmanager.bak`, same-directory temp file, owner/mode preservation, rename) and its root variant; verify by running the script with `/bin/sh` against temporary files in Linux CI, including hash-mismatch and interrupted-write cases.
- [ ] 2.5 Detect WSL absent / no distributions / `wsl.exe` failure and return typed states; verify with test doubles for each state.

## 3. WSL view (osenvmanager)

- [ ] 3.1 Build the environment selector (Windows + distributions with state and default marker, one-click and keyboard switching, cached data); verify with a UI test that pending changes survive switching.
- [ ] 3.2 Build the stopped-distribution panel with the explicit Load action and the running-distribution auto-load; verify with a UI test that no load request is issued for a stopped distribution until Load is chosen.
- [ ] 3.3 Build the WSL variable list and details (effective, WSL-provided, runtime labels, definitions with `file:line`, read-only reasons, default user and shell); verify with a UI test on a fixture snapshot.
- [ ] 3.4 Build create/edit/delete for user and system scope with root markers, validation and multiline editing; verify with UI tests.
- [ ] 3.5 Build the file-diff preview contribution to the review and the WSL effect messages in the result report; verify with a UI test.
- [ ] 3.6 Implement refresh semantics (list/state only for stopped, full reload for loaded); verify with a test using a fake WSL provider.
- [ ] 3.7 Show WSL-unavailable states while keeping the Windows view functional; verify with a UI test using the "not installed" provider.
- [ ] 3.8 Document WSL behaviour (no implicit start, file selection, managed block, root operations, read-only reasons) in `docs/user-guide.md`; verify each spec requirement is described.

## 4. Integration checks

- [ ] 4.1 On a Windows runner or VM with a disposable test distribution imported from a tarball, run load/edit/apply end to end against a test user's files; verify the results and that the distribution stops after the WSL idle timeout.
- [ ] 4.2 Verify on Windows without WSL installed that the application starts and the Windows view is fully usable; record the evidence in the test report.
