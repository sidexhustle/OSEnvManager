# Design

## Context

See `proposal.md` and `specs/path-management/spec.md`. Windows stores `Path` per scope (usually REG_EXPAND_SZ);
the effective value is system + user. In WSL, `PATH` is assembled at runtime from `/etc/environment`, WSL interop
(Windows `Path` appended when `appendWindowsPath` is enabled) and shell start-up assignments that usually
reference `$PATH` itself.

## Goals / Non-Goals

**Goals:**
- Raw-preserving list model shared by Windows and WSL; unmodified lists serialise byte-identically.
- Background analysis (existence, executables) that never blocks a frame.

**Non-Goals:**
- Changing WSL interop settings in `/etc/wsl.conf`.
- Moving entries between Windows scopes as one operation (remove + add is used instead).

## Decisions

1. **`envcore::pathlist` model.** `PathList { format, elements, trailing_separator, original }` where an element
   is `Entry { raw }` or `SelfRef` (`$PATH`, `${PATH}`, `%PATH%`). Serialisation returns `original` when no edit
   operation was applied; otherwise elements are joined with the format's separator and the trailing separator is
   kept. Quotes inside entries are preserved as raw text.
2. **Normalisation.** Windows: expand, `/` → `\`, strip trailing `\` except for roots, ordinal case-insensitive
   comparison. WSL: strip one trailing `/` except for `/`, case-sensitive. No file-system access during
   normalisation.
3. **Effective list and origins.** Windows: concatenation of system and user lists with scope tags. WSL: the
   contribution analysis evaluates PATH-defining definitions in start-up order, tracking which definition inserted
   each element; elements matching translated Windows `Path` entries (and `appendWindowsPath` not disabled) are
   tagged as interop. The captured effective `PATH` is the truth; unmatched elements get origin "unknown".
4. **Write-back for WSL.** Edits map to operations on the contributing definition (`wsl-variables` in-place
   editor). New entries become `export PATH="<entry>:$PATH"` or `export PATH="$PATH:<entry>"` in the managed block.
   Reorders spanning definitions are rejected by the planner with a reason.
5. **Analysis in the background.** `envsys` checks existence on a worker pool with a 2 s per-path timeout for
   UNC paths (status `Unknown` until then). WSL existence and executable listing run as one batched fixed script
   per distribution with the paths as arguments. Executable conflicts: Windows lists files whose extension is in
   `PATHEXT`; WSL lists regular files with an execute bit.
6. **UI.** egui drag-and-drop for reordering; Alt+Up/Alt+Down; multi-selection model shared with the variable
   list. Folder picker via `IFileOpenDialog` (`FOS_PICKFOLDERS`); conversions to Linux paths use `wslpath -u`
   inside the distribution (honours custom automount roots). Explorer is opened with `ShellExecuteExW("open")`
   on the directory, never through `cmd.exe`.
7. **List variables.** A table of known list variables (`Path`, `PATHEXT` without existence checks,
   `PSModulePath`, `PYTHONPATH`, `CLASSPATH`) and per-entry checks: directory, or file for `CLASSPATH` archives;
   a wildcard entry `dir/*` checks `dir`. "Edit as list" works for any variable.

## Risks / Trade-offs

- [Scanning large directories such as System32 for conflicts costs time] → background task, results cached per
  directory and invalidated on refresh; UI shows progress.
- [Static WSL contribution analysis cannot attribute entries added by complex scripts] → shown with origin
  "unknown" and read-only.
- [Drag and drop is hard for keyboard and screen-reader users] → Alt+Up/Alt+Down and accessible move commands
  provide the same function.
