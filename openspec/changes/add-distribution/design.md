# Design

## Context

See `proposal.md` and `specs/distribution/spec.md`. The workspace (`envcore`, `envsys`, `softrender`,
`osenvmanager`) builds one binary, `OSEnvManager.exe`. `envsys` compiles on Linux with stubs, so formatting,
linting and most tests also run on Linux runners. Data locations and portable mode are defined in
`docs/architecture.md`.

## Goals / Non-Goals

**Goals:**
- A release is a pure function of a tagged commit: same inputs, same bytes.
- The release process cannot publish an untested or undocumented build.

**Non-Goals:**
- MSI/MSIX installers, winget or Microsoft Store distribution in v1.0.0.
- Authenticode signing in v1.0.0 (no certificate available; SmartScreen behaviour documented in known
  limitations).
- Auto-update (would require network access).

## Decisions

1. **Static, self-describing executable.** Target `x86_64-pc-windows-msvc` with `+crt-static`; `build.rs` embeds
   the version resource and a manifest (`asInvoker`, per-monitor-v2 DPI, Windows 10/11 `supportedOS`, long-path
   aware, Common Controls v6). A CI step lists the PE imports and fails on non-system DLLs.
2. **Determinism.** `rust-toolchain.toml` pins the exact toolchain and target; `.cargo/config.toml` sets
   `--remap-path-prefix` for the workspace and cargo home and passes `/Brepro` to the MSVC linker; `SOURCE_DATE_EPOCH`
   is derived from the commit time; ZIP entries use fixed timestamps and order. The release workflow builds twice
   in separate jobs and compares hashes.
3. **Workflows.** `ci.yml` (push/PR): `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D
   warnings`, `cargo test --workspace --locked` on `windows-2022` and `ubuntu-24.04`, the real-configuration
   snapshot guard from `configuration-integrity`, and `cargo deny check` (licences, bans of network crates such as
   `reqwest`, `hyper`, `ureq`, `curl`, `rustls`, `native-tls`). `release.yml` (tag `v*`): CI steps, release build,
   size checks, PE import check, reproducibility comparison, ZIP assembly, `SHA256SUMS.txt`, third-party notices
   (`cargo about`), `gh release create` with notes taken from the `CHANGELOG.md` section. All actions pinned by
   commit SHA; permissions minimal (`contents: write` only for the release job).
4. **Version source.** `Cargo.toml` workspace version; the release workflow fails if the tag differs.
5. **Self-check.** `--self-check` runs without opening a window, prints a table of checks and build info
   (version, commit, toolchain, `test-guard` state) and returns non-zero on failure.
6. **Quality gate and verification.** `docs/release-checklist.md` lists test suites, security review, performance
   measurement, usability review and post-release verification; the release workflow requires a checklist file for
   the tag (`docs/releases/vX.Y.Z.md`) with all items ticked. Post-release verification: a workflow job downloads
   the assets with `gh release download` on a fresh runner and verifies checksums and `--self-check`; the Windows
   11 smoke test is performed on a clean VM and recorded in `docs/releases/vX.Y.Z.md`.
7. **Offline guarantee.** No network crates (enforced by `cargo deny`); a manual test monitors the process with
   `Get-NetTCPConnection`/`Get-NetUDPEndpoint` during a scripted session; documented in `docs/security.md`.

## Risks / Trade-offs

- [Unsigned executable triggers SmartScreen and may be blocked by company policy] → documented with checksum
  verification instructions; signing can be added later without changing the build.
- [Bit-for-bit reproducibility broken by toolchain or linker updates] → the double-build comparison catches it;
  any remaining difference is investigated before release and recorded if unavoidable.
- [GitHub-hosted runners are Windows Server, not Windows 11] → Windows 11 verification is a recorded manual step on
  a clean VM.
