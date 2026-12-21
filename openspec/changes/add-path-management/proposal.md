# Proposal

## Why

PATH is the most frequently edited and most frequently broken environment variable. As a single long string it
hides duplicates, missing directories, empty entries and which `java.exe` actually wins; editing it by hand easily
destroys references such as `%JAVA_HOME%\bin` or `$HOME/bin`. The brief (§3.4, P0) requires an entry-based PATH
editor for Windows and WSL that preserves configuration semantics.

## What Changes

- Entry lists for Windows user, system and effective `Path` and for each loaded WSL distribution's `PATH`, with
  origin of every entry.
- Add, edit, remove, drag-and-drop and Move up/down (Alt+Up/Alt+Down), multi-select, search/filter, folder
  browsing, Open in Explorer, copy, raw/expanded display.
- Detection of duplicate, missing, empty and unresolved entries; conflicting executables and resolution
  priority.
- Entry-level preview in the review; byte-identical round trip of unmodified lists; reference preservation.
- Independent Windows (`;`, case-insensitive) and WSL (`:`, case-sensitive) formats; correct write-back of WSL
  PATH changes to the contributing definition or the managed block.
- The same editor for other list variables (`PSModulePath`, `PYTHONPATH`, `CLASSPATH`, any user-chosen variable).

## Capabilities

### New Capabilities

- `path-management`: viewing, analysing and editing PATH and other separator-delimited list variables in Windows
  and WSL.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (PATH management; search and filtering).
- `envcore`: `pathlist` model (raw-preserving parse/serialise, self-references), normalisation, duplicate /
  empty / unresolved detection, WSL contribution analysis, executable-conflict computation.
- `envsys`: directory existence and executable listing (Windows and in-distribution), folder picker, Explorer
  launch, `wslpath` conversion.
- `osenvmanager`: PATH editor page, entry details, review contribution.
- Relies on `windows-variables`, `wsl-variables`, `change-review`, `configuration-integrity`; feeds
  `executable-lookup` and `environment-diagnostics`.
