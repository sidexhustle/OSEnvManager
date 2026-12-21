# AGENTS.md — instructions for AI coding agents

This file is the entry point for any AI agent (GitHub Copilot, Claude, Codex, …) working on this repository.
Read it fully before changing anything.

## What this is

OS Environment Manager: a portable Windows 11 x64 desktop app (single `OSEnvManager.exe`) for managing
Windows and WSL environment variables, PATH, runtimes, profiles, backups, diagnostics and executable lookup.
Product intent: `docs/product/product-brief.md`. Behaviour contracts: `openspec/specs/` (and in-flight
`openspec/changes/`). Design: `docs/architecture.md` and `docs/adr/`.

## Golden rules

1. **Never modify the developer's real environment in tests.** Windows registry tests use
   `HKCU\Software\OSEnvManagerTests\<id>` via `EnvKeys::test(id)`; WSL tests write only under
   `/tmp/osenvmanager-test-*`. Never call `RegistryStore::new(EnvKeys::real())` writers, `broadcast_*`, or
   WSL writes to real start-up files from tests.
2. **No silent modification.** Every persistent change goes through `ChangeSet` → review dialog → apply engine
   (backup first, verify, roll back on failure). Diagnostics only *propose* changes.
3. **No shell interpolation.** Windows processes are started with `std::process::Command` argument lists (never
   `cmd /c` with user data). WSL scripts are fixed constants in `crates/envsys/src/wsl.rs`; user data travels
   as positional arguments or stdin only. Values written to shell files are rendered by
   `envcore::shellcfg::render_value` (no command substitution possible).
4. **Sensitive values** are masked in the UI, never logged, DPAPI-protected at rest and excluded or
   passphrase-encrypted in exports. Logging APIs must not receive variable values.
5. **Offline only.** No network calls, telemetry or analytics. Do not add dependencies that phone home.
6. **Preserve user content.** File edits must keep every unrelated byte (see `shellcfg::apply_edits` tests);
   registry writes keep value types unless the user changes them.
7. **Do not present unfinished work as done.** Update `docs/product/STATUS.md`, the OpenSpec change tasks and
   GitHub issues truthfully.

## Layout

| Path | Purpose |
|---|---|
| `crates/envcore` | Pure domain logic (models, PATH, expansion, classification, changes, rows, diagnostics, lookup, compare, profiles, backups, crypto, shell-file parsing). Unit-tested on any OS. |
| `crates/envsys` | Windows registry/APIs (`win/`), WSL via `wsl.exe` (`wsl.rs`), storage traits (`store.rs`), apply engine. Windows integration tests in `tests/windows.rs`. |
| `crates/softrender` | egui CPU renderer + winit/softbuffer runner (no GPU). |
| `crates/osenvmanager` | The application (UI pages, state, background tasks, CLI). Produces `OSEnvManager.exe`. |
| `openspec/` | OpenSpec specs (`specs/`) and changes (`changes/`). |
| `docs/` | Architecture, ADRs, user guide, development, testing, security, performance, release docs. |
| `scripts/` | Developer and measurement scripts. |

## Commands

```sh
# Linux/WSL (fast feedback; Windows-only code is cfg'd out)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# Cross-compile from WSL and run Windows tests on the Windows host (see docs/development.md)
cargo test -p envsys --target x86_64-pc-windows-gnu --no-run   # then run the produced .exe on Windows

# Windows (PowerShell, MSVC toolchain) — what CI does
cargo test --workspace --locked
cargo build --release --locked -p osenvmanager
```

Toolchain is pinned in `rust-toolchain.toml`. Use `--locked` in CI. Keep `Cargo.lock` committed.

## Conventions

* Rust 2024 edition, `cargo fmt` (max width 110), clippy clean with `-D warnings`.
* `unsafe` only in `envsys::win` FFI wrappers and `softrender` where required; every block has a
  `// SAFETY:` comment.
* User-facing error messages: say what failed, why, and what to do; never include variable values.
* Tests live next to the code (`#[cfg(test)]`) for pure logic; Windows/WSL integration tests in
  `crates/envsys/tests/`; UI tests (egui_kittest) in `crates/osenvmanager/tests/`.
* Spec-driven: new behaviour starts as an OpenSpec change (`openspec/changes/<name>/`), is implemented with tests,
  then archived (`openspec archive <name>`).

## Definition of done for a change

Tests added and passing (`cargo test --workspace` on Linux and Windows), clippy/fmt clean, docs updated (user
guide for visible behaviour), OpenSpec tasks ticked, `CHANGELOG.md` entry, GitHub issue updated.
