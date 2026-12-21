# Tasks

## 1. Environment construction (envcore)

- [ ] 1.1 Implement `envcore::profiles::launch_env` (variable sets/unsets, PATH operations, runtime selections, `OSENVMANAGER_PROFILE`); verify with unit tests for each scenario including unset and runtime selection.

## 2. Launchers (envsys)

- [ ] 2.1 Implement `envsys::win::launch::launch_detached` with explicit Unicode environment block, working directory and argument vector; verify with a Windows test that launches a helper test executable which writes its environment and command line to a temporary file for comparison.
- [ ] 2.2 Implement terminal discovery (cmd, Windows PowerShell, `pwsh.exe`); verify with tests on fake App Paths entries under test registry roots.
- [ ] 2.3 Implement the WSL launch (WSLENV transport, constant bootstrap and override scripts for bash, zsh and sh); verify by running the scripts with each shell in Linux CI and checking that profile values win and no transport variable remains.
- [ ] 2.4 Verify with a test that neither `wsl.exe` nor the launched shell's command line contains a profile value (read `/proc/<pid>/cmdline` in the test distribution).

## 3. Launch UI (osenvmanager)

- [ ] 3.1 Build the Launch with profile dialog (terminal choice, distribution choice with start notice, application picker, arguments, working directory, recent applications); verify with UI tests.
- [ ] 3.2 Show launch failures with reasons and the remove-from-recent action; verify with UI tests.
- [ ] 3.3 Verify with an integration test that launching changes no registry value, WSL file, pending change or backup.
- [ ] 3.4 Document temporary sessions, the `OSENVMANAGER_PROFILE` marker and limitations in `docs/user-guide.md`; verify each requirement is described.

## 4. Integration checks

- [ ] 4.1 On a disposable Windows 11 VM, launch cmd, Windows PowerShell, PowerShell 7 and an application with a Java profile, close the application and confirm the sessions survive; record the evidence in the test report.
