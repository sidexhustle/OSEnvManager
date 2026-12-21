# Tasks

## 1. Snapshot and planning (envcore)

- [ ] 1.1 Implement the `BackupPayload`/`BackupMeta` model in `envcore::backup` with format version and embedded content hash; verify serialisation round trips in unit tests.
- [ ] 1.2 Implement the full-restore planner in `plan_restore` (including deletions of later variables and WSL file restores); verify with unit tests.
- [ ] 1.3 Implement the selective planner for variables and PATH entries with neighbour-based positioning; verify with unit tests for each positioning case.
- [ ] 1.4 Implement `RetentionPolicy`/`select_for_pruning` (age, count, keep newest automatic, pinned, manual unless included); verify with unit tests for each retention scenario.

## 2. Storage (envsys + osenvmanager)

- [ ] 2.1 Implement DPAPI protection (`envsys::storage::DpapiProtector` over `win::misc::dpapi_protect`, `TestProtector` for tests); verify with a Windows test that the encrypted file contains no plaintext value and decrypts again.
- [ ] 2.2 Implement `envsys::storage::BackupStore` (data file, metadata sidecar, portable-mode location, atomic writes, integrity check); verify with tests on temporary directories, including truncated and modified files.
- [ ] 2.3 Implement WSL file capture (content, hash, owner, mode) for loaded distributions; verify with the capture script against temporary files in Linux CI.
- [ ] 2.4 Hook the automatic backup into the apply pipeline before the first write and run retention afterwards; verify with an integration test that each apply creates exactly one backup.

## 3. Backups UI (osenvmanager)

- [ ] 3.1 Build the history list from sidecars (newest first, trigger labels, failed-apply label); verify with a UI test on fixture metadata.
- [ ] 3.2 Build manual backup creation with scope selection and note, excluding unloaded distributions; verify with UI tests.
- [ ] 3.3 Build the compare view using the comparison engine; verify with a UI test.
- [ ] 3.4 Build complete and selective restore actions that feed the review; verify with UI tests that nothing is written before Apply.
- [ ] 3.5 Build pin/unpin/delete (with confirmation) and retention settings; verify with UI tests.
- [ ] 3.6 Add Export backup via `configuration-exchange`; verify with a test that exported files omit sensitive values by default.
- [ ] 3.7 Document backups, retention, privacy (DPAPI, local only) and recovery in `docs/user-guide.md`; verify each requirement is described.

## 4. Integration checks

- [ ] 4.1 Run a backup → modify → selective restore → full restore cycle on test registry roots and temporary WSL files; verify the final state is byte-identical to the original.
