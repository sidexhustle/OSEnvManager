# Tasks

## 1. Engine (envcore)

- [ ] 1.1 Implement the `Finding` model with stable ids, severity and what/why/suggestion/impact texts; verify id stability across refreshes in unit tests.
- [ ] 1.2 Implement PATH rules (missing, duplicate, empty, unknown network status suppression); verify with unit tests per scenario.
- [ ] 1.3 Implement reference rules (unresolved, cycles via SCC); verify with unit tests including the two-variable cycle.
- [ ] 1.4 Implement conflict, empty-value and same-named-executable rules; verify with unit tests.
- [ ] 1.5 Implement runtime rules (home vs. resolved executable, `java` vs. `javac`) and override rules (user over system, system entry shadowing user entry, interop executables in WSL); verify with unit tests.
- [ ] 1.6 Implement obsolete-entry, not-yet-in-effect and definition-without-effect rules; verify with unit tests on Windows and WSL fixtures.
- [ ] 1.7 Implement fix-proposal fragments and pending-change diagnostics (post-apply snapshot difference); verify with unit tests that rules never emit operations without a user call.

## 2. Facts gathering (envsys)

- [ ] 2.1 Provide cached file-system facts (existence, executables per directory) for Windows and loaded distributions from the background scanners; verify with tests on temporary directory trees.

## 3. Diagnostics UI (osenvmanager)

- [ ] 3.1 Build the Diagnostics page (overview by environment and severity, finding list, details, not-analysed notice for unloaded distributions); verify with UI tests on fixtures.
- [ ] 3.2 Build filters, Go to navigation and Ignore/Ignored with persistence; verify with UI tests across restart.
- [ ] 3.3 Build Fix and Fix selected feeding the pending change set; verify with UI tests that nothing is written before Apply.
- [ ] 3.4 Show pending-change findings in the review; verify with a UI test adding a missing directory.
- [ ] 3.5 Verify with a test that running diagnostics after start-up and refresh leaves the change set empty and calls no writer.
- [ ] 3.6 Document all finding kinds with examples in `docs/user-guide.md`; verify the list matches the rule registry via a unit test.
