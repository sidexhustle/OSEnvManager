# Proposal

## Why

"Which `java` will run?" is the most common environment question developers ask, and the answer depends on PATH
order across scopes, `PATHEXT`, App Execution Aliases, symbolic links and, in WSL, shell aliases and Windows
interop. `where.exe` and `command -v` answer only part of it and only for the current state. The brief (§3.10, P1)
requires a lookup that shows the effective executable, all matches, priorities, PATH entries, versions, conflicts
and Windows/WSL differences.

## What Changes

- Resolve a command for Windows (effective PATH + `PATHEXT`, App Execution Alias detection) and for loaded WSL
  distributions (`command -v` semantics including aliases, functions, builtins and symbolic link chains).
- Show the effective executable and every other match in priority order with PATH entry, position and scope.
- Show versions from file version resources or runtime metadata; explicit "Run --version" with timeout.
- Flag conflicts; compare Windows and WSL side by side; compare current resolution with the resolution after
  pending changes; suggestions for common commands; clear "not found" results.

## Capabilities

### New Capabilities

- `executable-lookup`: command resolution and explanation for Windows and WSL, current and after pending changes.

### Modified Capabilities

None.

## Impact

- **Priority: P1** (executable lookup).
- `envcore`: Windows resolution algorithm (PATH order, `PATHEXT`), POSIX resolution model, conflict rules,
  after-pending simulation.
- `envsys`: directory listings, App Execution Alias reparse-point reading, file version resources, WSL lookup
  script, version runs with timeout.
- `osenvmanager`: Lookup page and inline lookup from runtime and PATH views.
- Used by `runtime-management`, `path-management` and `environment-diagnostics`.
