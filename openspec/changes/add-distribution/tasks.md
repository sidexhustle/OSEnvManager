# Tasks

## 1. Build configuration

- [ ] 1.1 Add `rust-toolchain.toml` with the pinned toolchain and Windows target, and commit `Cargo.lock`; verify `cargo build --workspace --locked` succeeds on Windows and Linux.
- [ ] 1.2 Configure `.cargo/config.toml` (static CRT, `/Brepro`, path remapping) and the release profile; verify the PE import check lists only Windows system DLLs.
- [ ] 1.3 Embed the version resource and manifest (`asInvoker`, per-monitor-v2 DPI, `supportedOS`, long paths) via `build.rs`; verify with a test that reads the resource and manifest from the built executable.

## 2. Application entry points (osenvmanager)

- [ ] 2.1 Implement `--version` and the About page from the workspace version; verify they match the file version resource in a test.
- [ ] 2.2 Implement `--self-check` (platform, data directory, registry read, WSL availability without starting distributions, build info, exit codes); verify with tests for passing and failing checks.
- [ ] 2.3 Implement portable mode and the normal data location; verify with tests on temporary directories that portable mode writes nothing to `%LOCALAPPDATA%`.
- [ ] 2.4 Implement the one-time unsupported-platform warning; verify with a unit test of the version check.

## 3. CI/CD (GitHub Actions)

- [ ] 3.1 Add `ci.yml` (fmt, clippy `-D warnings`, tests on Windows and Linux, configuration snapshot guard, `cargo deny` with network-crate bans) with SHA-pinned actions; verify a deliberately failing test fails the run.
- [ ] 3.2 Add `release.yml` (tag/version check, tests, release build, size and import checks, double build with hash comparison, ZIP with fixed timestamps, `SHA256SUMS.txt`, third-party notices, GitHub Release with notes from `CHANGELOG.md`); verify with a pre-release tag on a fork or test repository.
- [ ] 3.3 Add the post-release verification job (download with `gh release download`, checksum check, `--self-check`); verify it passes for the pre-release.

## 4. Documentation

- [ ] 4.1 Write `docs/install.md`, `docs/user-guide.md` (index of all capabilities), `docs/known-limitations.md`, `docs/security.md` (offline, privacy, data locations, checksum verification) and `CHANGELOG.md`; verify all are included in the ZIP.
- [ ] 4.2 Write `docs/build-and-release.md`, `docs/development.md`, `docs/release-checklist.md` and ADRs in `docs/adr/`; verify the README links every document and the product backlog.
- [ ] 4.3 Record the security review, performance measurement and usability review for the release in `docs/releases/v1.0.0.md`; verify the release workflow refuses to publish while items are unticked.
- [ ] 4.4 Keep `docs/product/backlog.md`, `docs/product/STATUS.md`, the capability issues and the Project board in sync with the specs and test evidence; verify before release that every issue checklist matches its spec scenarios.

## 5. Release verification

- [ ] 5.1 Publish `v1.0.0`, download it on a clean Windows 11 VM, verify checksums, run `--self-check` and the smoke test, and record the result in `docs/releases/v1.0.0.md`; verify the GitHub release page links the recorded evidence.
- [ ] 5.2 Monitor network activity during a scripted session on the VM and record that no connection was opened; verify the evidence is linked from `docs/security.md`.
