# Design

## Context

See `proposal.md` and `specs/runtime-management/spec.md`. `docs/architecture.md` ("Runtimes, lookup and
diagnostics") fixes: discovery from metadata without execution; switching planned as a `ChangeSet`; delegation to
runtime managers; `--version` execution only as explicit verification.

## Goals / Non-Goals

**Goals:**
- Data-driven runtime and manager descriptors so new kinds/managers are table entries, not new code paths.
- Discovery that is fast (< 1 s on Windows for typical machines) and runs in the background.

**Non-Goals:**
- Project-level version resolution (which version a project directory would use).
- Managing IDE-internal JDKs beyond listing them as discovered installations.

## Decisions

1. **Kind descriptors (`envcore::runtime::kinds`).** Per kind: commands (Windows and POSIX names), home variable
   (`JAVA_HOME`, `MAVEN_HOME` (also reads `M2_HOME`), `GRADLE_HOME`, `GOROOT`; none for Node.js and Python),
   executable subdirectory, version sources (JDK `release`; Maven `lib/maven-core-<v>.jar`; Gradle
   `lib/gradle-launcher-<v>.jar`; Node.js `include/node/node_version.h` or file version resource; Python PEP 514
   `Version`/file version or `lib/pythonX.Y`; Go `VERSION`), and well-known roots (e.g. `Program Files\Java`,
   `Eclipse Adoptium`, `Microsoft\jdk-*`, `Zulu`, `Amazon Corretto`, `%USERPROFILE%\.jdks`, Scoop apps,
   `C:\Program Files\nodejs`, `%LOCALAPPDATA%\Programs\Python`, `C:\Program Files\Go`; WSL `/usr/lib/jvm`,
   `/usr/share/maven`, `/opt/*`, `/usr/local/go`, `/usr/bin/python3*`).
2. **Manager descriptors.** Detection marker and default mechanism: nvm-windows (`NVM_HOME`, `NVM_SYMLINK`;
   `nvm use <v>` as `ExternalAction`, verified by the symlink target), pyenv-win (`%PYENV%\version` file),
   SDKMAN! (`~/.sdkman/candidates/<c>/current` link), nvm (`~/.nvm/alias/default` file), pyenv
   (`$(pyenv root)/version` file), fnm (`aliases/default` link). These become `FileEdit` operations so they are
   backed up, hash-checked and rolled back like any other change. Volta, asdf, mise, jEnv, jabba, goenv: detected,
   guidance only.
3. **Discovery execution.** Windows: worker-thread directory scans with depth limits, PEP 514 reads, file version
   resources via `envsys::win::misc::file_version`. WSL: one fixed script per distribution that lists candidate directories
   and prints metadata files; no runtime binaries are executed.
4. **Switch planner.** Produces a `ChangeSet` for the chosen scope; prefers `%HOME_VAR%\bin` (Windows) or
   `$HOME_VAR/bin` (WSL) entries; reuses existing simple definitions; detects shadowing using the effective
   search order from `executable-lookup`.
5. **Verification.** Windows: `CreateProcessW` with an environment block from `CreateEnvironmentBlock` after the
   apply, `CREATE_NO_WINDOW`, 30 s timeout, output captured and parsed. WSL: `envsys::wsl::run_program` (constant
   `RUN_SCRIPT`, argument vector `<cmd> <version-arg>`) in a login shell.
6. **Restore previous.** Each switch records the id of the automatic backup taken before it and the affected
   targets in settings (no values); Restore previous builds a selective restore from that backup.

## Risks / Trade-offs

- [Unusual installation layouts are missed] → user-registered directories and PATH/`*_HOME` sources cover them.
- [`nvm use` (nvm-windows) prompts for elevation itself] → the review states that nvm-windows may show its own UAC
  prompt; verification checks the resulting symlink.
- [Version metadata missing or misleading] → "version unknown" plus explicit Verify.
- [Running `gradle --version` is slow] → runs only during verification, on a worker thread with progress.
