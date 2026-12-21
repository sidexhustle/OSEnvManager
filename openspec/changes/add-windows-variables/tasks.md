# Tasks

## 1. Domain model and rules (envcore)

- [ ] 1.1 Define `EnvId`, `Scope` (User, System, Volatile, Process), the Windows state and definition types in `envcore::model` and `RegKind`/`RegValue` (REG_SZ, REG_EXPAND_SZ, unsupported) in `envcore::winenv`; verify with unit tests that build user, system, volatile and process-only definitions.
- [ ] 1.2 Implement Windows `%NAME%` expansion in `envcore::expand::expand_windows` (case-insensitive, unknown references kept literally, single pass, unresolved-reference list); verify with unit tests covering every expansion scenario of the spec.
- [ ] 1.3 Implement the fresh-environment simulation `envcore::winenv::simulate_fresh_env` (system then user, REG_SZ before REG_EXPAND_SZ, user `Path` appended to system `Path`); verify with unit tests for override and Path combination.
- [ ] 1.4 Implement override/conflict classification (effective definition, overridden definitions, combined `Path`); verify with unit tests for the conflicting and combined scenarios.
- [ ] 1.5 Implement name/value validation in `envcore::names` (empty name, `=`, NUL, value longer than 32,767 characters, duplicate name in scope ignoring case) with user-facing messages; verify with unit tests.
- [ ] 1.6 Implement `EffectHint` rules for Windows operations (new processes, restart running programs, services after reboot for system scope); verify with unit tests.

## 2. Windows integration (envsys)

- [ ] 2.1 Implement registry access through `EnvKeys` (`real()`/`test(id)`) and `RegistryStore`, returning raw data and type without expansion; verify with an integration test on `HKCU\Software\OSEnvManagerTests\<id>`.
- [ ] 2.2 Implement user-scope writes in `RegistryStore` (set/delete preserving type); verify with an integration test that other values of the test key stay byte-identical.
- [ ] 2.3 Wrap `CreateEnvironmentBlock(token, FALSE)` (`fresh_environment`) and the inherited-environment snapshot (`process_environment`); verify with a read-only test that `simulation_mismatches` is empty for the current registry on the CI runner.
- [ ] 2.4 Implement the WM_SETTINGCHANGE broadcast `broadcast_environment_change` (`SMTO_ABORTIFHUNG`, 5 s timeout) on a worker thread; verify that the call returns within the timeout in a test.
- [ ] 2.5 Implement the environment-change listener that converts WM_SETTINGCHANGE("Environment") into a coalesced refresh event; verify with a test that posts the message to the window and observes one refresh.
- [ ] 2.6 Implement the elevated-helper hand-off (`envsys::apply::run_elevated_request`): owner-only operations file, SHA-256 check, validation restricted to REG_SZ/REG_EXPAND_SZ operations on the system Environment key, result file; verify with unit tests for tampered files and foreign keys and an integration test against a test key in a test-only build.
- [ ] 2.7 Implement `ShellExecuteExW("runas")` launch with `ERROR_CANCELLED` detection and wait-with-timeout; verify cancellation handling with a test double for the launcher.
- [ ] 2.8 Provide non-Windows stubs returning `Unsupported`; verify `cargo test --workspace --locked` passes on Linux.

## 3. Windows variables page (osenvmanager)

- [ ] 3.1 Build the Windows variable list (name, scope badges, source, type, raw and expanded value) from a snapshot provider; verify with a UI test on a fixture snapshot.
- [ ] 3.2 Build the details panel with labelled definitions, effective, inherited and temporary values and the "not yet in effect" marker; verify with a UI test on a fixture where inherited and effective differ.
- [ ] 3.3 Build the create/edit dialog with type selector, default-type rule, REG_SZ reference warning and validation messages; verify with UI tests for create, edit, unchanged edit and duplicate name.
- [ ] 3.4 Implement Delete (single and multi-select) and the read-only handling of volatile and process-only variables; verify with UI tests.
- [ ] 3.5 Implement the long/multiline value editor and single-line preview; verify with a UI test using a 32,000-character multiline value.
- [ ] 3.6 Implement Copy name / Copy value / Copy expanded value through the `envsys` clipboard abstraction; verify with a test clipboard.
- [ ] 3.7 Implement refresh (F5 and broadcast event) that keeps pending changes and marks outdated ones conflicting; verify with a test using an in-memory snapshot provider.
- [ ] 3.8 Show administrator-required markers for system scope when not elevated and render effect hints in the result report; verify with UI tests.
- [ ] 3.9 Document the Windows view (scopes, value types, effective vs inherited, elevation, when changes take effect) in `docs/user-guide.md`; verify every spec requirement is covered by a section.

## 4. Integration checks

- [ ] 4.1 Run an end-to-end apply test on Windows against test roots (create, edit, delete, type preservation, untouched neighbours); verify it passes in CI.
- [ ] 4.2 Verify on a disposable Windows 11 VM: system change with UAC, cancelled UAC rollback, new `cmd.exe` from Explorer sees the value; record the evidence in the test report.
