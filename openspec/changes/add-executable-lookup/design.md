# Design

## Context

See `proposal.md` and `specs/executable-lookup/spec.md`. `docs/architecture.md`: lookup emulates
`CreateProcess`/`cmd.exe` PATH + `PATHEXT` resolution on Windows and `command -v` style lookup in WSL, reporting
all matches in priority order with their PATH entry and scope.

## Goals / Non-Goals

**Goals:**
- One pure resolution function per platform, shared by lookup, runtimes and diagnostics.
- Lookup results in < 100 ms on Windows once directory listings are cached.

**Non-Goals:**
- Emulating PowerShell command precedence (aliases, cmdlets, functions) — documented as a limitation.
- Resolving relative paths or the current directory (the UI notes that `cmd.exe` checks it first).

## Decisions

1. **Windows algorithm (`envcore::lookup::windows_lookup`).** Inputs: expanded effective PATH entries with scope tags,
   `PATHEXT` (from the effective environment), cached directory listings (case-insensitive name sets). Name with
   an extension → exact match per directory; otherwise each `PATHEXT` extension in order per directory. Output:
   ordered matches with entry index, scope and file kind.
2. **App Execution Aliases (`envsys::win::misc::is_app_execution_alias`).** `envsys` opens matches in `WindowsApps` with `FILE_FLAG_OPEN_REPARSE_POINT`, reads
   the reparse buffer (`IO_REPARSE_TAG_APPEXECLINK`) and extracts package id and target executable.
3. **WSL lookup (`envsys::wsl::LOOKUP_SCRIPT`, `find_executables`; results annotated by `envcore::lookup::annotate_posix_matches`).** A constant script run as `--exec <login shell> -l -i -c '<script>' sh <name>`: `type`/
   `command -V` classification for alias/function/builtin, then a POSIX loop over `$PATH` that prints every
   executable match and its `readlink -f` chain (`namei`-like walk), NUL-separated. The name is an argument only.
4. **Versions.** Windows file version resource (`win::misc::file_version`, product version); runtime metadata via the
   runtime-management parsers when the match lies inside a discovered installation. Run --version uses a
   per-command argument table (`java -version`, `go version`, `mvn -v`, default `--version`), 10 s timeout,
   `CREATE_NO_WINDOW`, the current fresh environment.
5. **After pending changes.** `envcore::winenv::simulate_fresh_env` is computed with the pending change set applied; the same resolution
   runs on the resulting PATH with the same listings; differences are rendered as "now → after apply".

## Risks / Trade-offs

- [Directory listings stale] → refreshed with environment refresh and on demand from the lookup page.
- [Shell start-up files with side effects during WSL lookup] → lookup in WSL runs only for loaded distributions on
  explicit user action, like the environment capture.
- [`cmd.exe` current-directory and `NoDefaultCurrentDirectoryInExePath` nuances] → explained in the UI and user
  guide.
