# Tasks

## 1. Descriptors and parsers (envcore)

- [ ] 1.1 Define runtime kind descriptors for Java, Maven, Gradle, Node.js, Python and Go (commands, home variable, version sources, well-known roots); verify with unit tests that each kind has Windows and WSL entries.
- [ ] 1.2 Implement metadata version parsers (JDK `release`, Maven/Gradle jar names, `node_version.h`, Go `VERSION`, Python directory names); verify with fixture-based unit tests.
- [ ] 1.3 Implement runtime-manager descriptors and detection rules (nvm-windows, pyenv-win, SDKMAN!, nvm, pyenv, fnm; guidance-only Volta, asdf, mise, jEnv, jabba, goenv); verify with fixture directory trees.
- [ ] 1.4 Implement active-installation and conflict rules using the effective search order; verify with unit tests for the JAVA_HOME/PATH and shadowed-manager scenarios.
- [ ] 1.5 Implement the switch planner (home variable, PATH placement, removal of other installations, shadowing detection, manager `FileEdit`/`ExternalAction`); verify with unit tests for Windows and WSL plans.
- [ ] 1.6 Add a unit test asserting that no planner output ever targets a project version file name.

## 2. Discovery and verification (envsys)

- [ ] 2.1 Implement Windows discovery (well-known roots, `*_HOME`, PATH, PEP 514, registered directories, file version resources) on a worker thread; verify with a test on a temporary directory tree and test registry keys.
- [ ] 2.2 Implement the WSL discovery script (lists candidates, prints metadata, executes no runtime); verify with `/bin/sh` on fixture trees in Linux CI.
- [ ] 2.3 Implement verification runs (Windows environment block, WSL login-shell constant script, 30 s timeout); verify with fake executables that report versions, fail, and hang.
- [ ] 2.4 Verify with a test that discovery starts no process, using a fake `java.exe` that records any execution.

## 3. Runtimes page (osenvmanager)

- [ ] 3.1 Build the Runtimes page per environment (kinds, installations, active, executables, selection mechanism, conflicts); verify with UI tests on fixtures.
- [ ] 3.2 Build register/remove directory with validation and persistence; verify with UI tests.
- [ ] 3.3 Build the switch dialog (scope choice, shadowing warning, manager delegation, guidance-only managers) feeding the review; verify with UI tests that nothing is written before Apply.
- [ ] 3.4 Build post-apply verification display, Verify again, and Restore previous; verify with UI tests.
- [ ] 3.5 Document runtime support, discovery sources, manager behaviour and limitations in `docs/user-guide.md`; verify each requirement is described.

## 4. Integration checks

- [ ] 4.1 On a disposable Windows 11 VM with two JDKs, Node.js via nvm-windows and Python via the installer, switch, verify and restore each kind; record the evidence in the test report.
- [ ] 4.2 In a disposable test distribution with SDKMAN! and pyenv fixtures, switch and restore; verify file diffs and that no network connection was opened (offline VM).
