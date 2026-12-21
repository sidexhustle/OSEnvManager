# Proposal

## Why

The product must be trivially easy to obtain and evaluate on personal and company Windows 11 machines: no
installer, no prerequisites, no network access, verifiable downloads, honest documentation of what works. The
brief (§2, §6, §7, §9, §11–14) requires a portable single executable and ZIP, semantic versioning, checksums,
release notes, user and project documentation, automated CI/CD, reproducible builds, a quality gate before release
and verification of the published release.

## What Changes

- Portable `OSEnvManager.exe` (Windows 11 x64, static CRT, no prerequisites, `asInvoker`) and a self-contained ZIP
  with documentation and licences; optional portable data mode.
- Semantic versioning (`vMAJOR.MINOR.PATCH`, first stable v1.0.0), consistent version in file resource,
  `--version` and About; `--self-check` for smoke tests.
- `SHA256SUMS.txt`, release notes, `CHANGELOG.md`, installation instructions, user guide, known limitations,
  security/privacy notes, and the project documentation set.
- GitHub Actions CI (fmt, clippy, build, tests on Windows and Linux) and tag-driven release workflow; pinned
  toolchain, `Cargo.lock`, `--locked`, SHA-pinned actions, deterministic builds.
- Guarantees: offline, no telemetry/analytics/update checks/accounts; standalone with no dependency on other
  personal applications or plugin systems; release quality gate and post-release verification.

## Capabilities

### New Capabilities

- `distribution`: packaging, versioning, documentation, CI/CD, reproducibility, offline guarantees and release
  verification.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (non-functional; required for the v1.0.0 release).
- Repository: `rust-toolchain.toml`, `Cargo.lock`, `.cargo/config.toml`, `.github/workflows/`, `CHANGELOG.md`,
  `docs/` (user guide, install, known limitations, security, build/release, ADRs, agent instructions), scripts.
- `osenvmanager`: version resource and manifest, `--version`, `--self-check`, portable-mode data location,
  platform warning.
- GitHub: Releases, Issues and the Project board used for Product Owner tracking.
