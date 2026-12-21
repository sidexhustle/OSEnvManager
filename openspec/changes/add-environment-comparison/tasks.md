# Tasks

## 1. Comparison engine (envcore)

- [ ] 1.1 Implement `Side` projections for Windows scopes, Windows effective, WSL distributions, profiles and backups; verify with unit tests per side kind.
- [ ] 1.2 Implement variable comparison (missing, different, duplicate definitions, overridden, name case rules, masked sensitive equality); verify with unit tests per scenario.
- [ ] 1.3 Implement PATH alignment (LCS, missing vs. moved) and display translation Windows↔WSL with automount root; verify with unit tests.
- [ ] 1.4 Implement runtime version comparison from active installations and profile selections; verify with unit tests.
- [ ] 1.5 Implement differences-only and preset filtering; verify with unit tests.

## 2. Compare UI (osenvmanager)

- [ ] 2.1 Build the Compare page with side pickers and shortcuts for the six common pairs, including the load notice for stopped distributions; verify with UI tests that no distribution is started without Load.
- [ ] 2.2 Build result views for variables, PATH (with order markers and translated paths) and runtimes with masking; verify with UI tests on fixtures.
- [ ] 2.3 Add Differences only and preset selection; verify with UI tests.
- [ ] 2.4 Verify with a test that comparisons leave the change set empty and call no writer.
- [ ] 2.5 Document comparisons, matching rules and path translation in `docs/user-guide.md`; verify each requirement is described.
