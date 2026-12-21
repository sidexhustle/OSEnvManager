# Tasks

## 1. Resolution (envcore)

- [ ] 1.1 Implement the Windows resolution algorithm `envcore::lookup::windows_lookup` (PATH order, `PATHEXT` order, names with extensions, scope tags); verify with unit tests for each Windows scenario.
- [ ] 1.2 Implement the POSIX resolution model (classification results, ordered matches, link chains) from the WSL script output; verify with parser unit tests.
- [ ] 1.3 Implement conflict rules (different versions or installations) and explanations; verify with unit tests.
- [ ] 1.4 Implement current vs. after-pending resolution using `simulate_fresh_env` with the change set applied; verify with a unit test for a pending Java switch.

## 2. System access (envsys)

- [ ] 2.1 Implement cached directory listings and App Execution Alias reparse reading; verify alias parsing with captured reparse buffers in unit tests and on a Windows runner with the `python.exe` alias.
- [ ] 2.2 Implement the WSL lookup script with the name passed as an argument; verify with `/bin/sh`, bash and zsh in Linux CI, including aliases, builtins and symlink chains.
- [ ] 2.3 Implement Run --version with argument table, 10 s timeout and output capture; verify with fake executables that print, fail and hang.

## 3. Lookup UI (osenvmanager)

- [ ] 3.1 Build the Lookup page (input with suggestions, effective match, all matches with entry/position/scope, versions, conflicts, not-found message); verify with UI tests on fixtures.
- [ ] 3.2 Add side-by-side Windows/WSL comparison with interop highlighting and the now/after-apply columns; verify with UI tests.
- [ ] 3.3 Add inline lookup links from the PATH editor and Runtimes page; verify with UI tests.
- [ ] 3.4 Document lookup semantics and limitations (current directory, PowerShell precedence) in `docs/user-guide.md`; verify each requirement is described.
