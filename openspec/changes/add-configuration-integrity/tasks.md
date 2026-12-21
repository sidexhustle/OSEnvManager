# Tasks

## 1. Safe write primitives

- [ ] 1.1 Keep `WinEnvStore`/`RegistryStore` narrow (set one value with REG_SZ/REG_EXPAND_SZ, delete one value; no key replacement); verify with an integration test on a test key with 20 mixed-type values that only the targeted value changes.
- [ ] 1.2 Reject unsupported value types in the `envcore` planner and in the writer; verify with unit and integration tests using a REG_DWORD value.
- [ ] 1.3 Use `envsys::storage::atomic_write` (temp file, flush, replace-rename) for all application data; verify with a test that kills a child process mid-write and checks the file is old or new, never partial.
- [ ] 1.4 Audit that every process start uses argument vectors and that `envsys::util::quote_windows_arg` follows `CommandLineToArgvW` rules; verify with unit tests for arguments containing spaces, quotes, `&`, `|` and `%`.

## 2. WSL file safety

- [ ] 2.1 Add the CRLF warning (convention kept for written lines) and the hard-link verdict to the shell editor and apply script; verify with unit tests and script tests on temporary files.
- [ ] 2.2 Add symlink resolution, `.osenvmanager.bak`, owner/mode preservation and cleanup trap to the apply script; verify with script tests run as root and as a normal user in Linux CI.
- [ ] 2.3 Add byte-preservation golden tests (comments, tabs, blank lines, no final newline, non-UTF-8 bytes, references); verify they pass.
- [ ] 2.4 Add injection tests (values and distribution names with metacharacters) that assert literal storage and no execution; verify they pass.

## 3. Elevated helper

- [ ] 3.1 Implement constant-time hash verification and whole-file validation with the hard-coded target key; verify with unit tests for tampered files and foreign keys.

## 4. Blocking and presentation (osenvmanager)

- [ ] 4.1 Render unavailable actions with reasons and reject blocked operations from shortcuts, profiles, restores and imports; verify with UI tests.
- [ ] 4.2 Document integrity guarantees and blocked cases in `docs/user-guide.md` and `docs/security.md`; verify each requirement is described.

## 5. Test isolation

- [ ] 5.1 Implement the `test-guard` feature in `envsys` (refuses real Environment keys, `broadcast_*` and real WSL start-up files) and enable it for all test binaries; verify with a test that a write through `EnvKeys::real()` is refused.
- [ ] 5.2 Provide RAII fixtures for `EnvKeys::test(id)` keys, `/tmp/osenvmanager-test-*` directories and test distributions; verify cleanup with a test that lists leftovers after the suite.
- [ ] 5.3 Add a CI step that snapshots the real Environment keys and WSL start-up file hashes before and after `cargo test --workspace --locked` and fails on differences; verify the job passes on the Windows runner.
- [ ] 5.4 Assert in CI that release builds have `test-guard` disabled (via `--self-check` output); verify the check runs in the release workflow.
