# Design

## Context

See `proposal.md` and `specs/environment-diagnostics/spec.md`. `docs/architecture.md` states that diagnostics are
pure functions over loaded snapshots producing findings and optional proposed `ChangeSet`s.

## Goals / Non-Goals

**Goals:**
- Deterministic, unit-testable rules; one rule per finding kind.
- Fast enough to rerun after every refresh (< 50 ms for a typical machine once file-system facts are cached).

**Non-Goals:**
- Heuristic "unused variable" detection that would suggest deletion of unknown variables.
- Diagnosing programs' own configuration files (Maven `settings.xml`, `.npmrc`, …).

## Decisions

1. **Inputs.** `DiagInput { snapshots (Windows + loaded distributions), fs_facts (existence, executables per
   directory, from envsys background scans), lookup (resolution results from executable-lookup), runtimes
   (from runtime-management), inherited environment }`. Rules never perform I/O, so they run on the UI thread
   or a worker interchangeably.
2. **Finding model.** `Finding { id, kind, severity, environment, scope, target, what, why, suggestion, impact,
   fix: Option<ChangeSetFragment> }`; `id` is a stable hash of kind + environment + target so ignores survive
   restarts and refreshes.
3. **Rules (`envcore::diagnostics`).** Missing/duplicate/empty entries (from `pathlist`), unresolved references
   and cycles (reference graph with Tarjan SCC), conflicts (scope/definition comparison), empty values,
   same-named executables, runtime conflicts (home vs. resolved, `java` vs. `javac`), overrides (user over system,
   system entry shadowing user entry, interop executables under `/mnt/<drive>/` in WSL), obsolete
   (`*_HOME`/path-valued variables to missing directories), not yet in effect (inherited ≠ effective) and
   definitions without effect (start-up order model from `wsl-variables`). Cycles reuse
   `envcore::expand::find_cycles`; PATH facts reuse `envcore::pathlist::analyze`.
4. **Fix proposals.** Only for findings with an unambiguous resolution (remove duplicate, remove empty entry,
   remove missing entry, align home variable with chosen installation). Applying a proposal merges its fragment
   into the pending change set; it is never written directly.
5. **Pending-change diagnostics.** The review runs the same rules on the simulated post-apply snapshot and shows
   findings that do not exist in the current snapshot (set difference by finding id).
6. **Ignore list.** Stored as finding ids in `settings.json`.

## Risks / Trade-offs

- [Noise from many information findings] → severity filter and ignore; information findings collapsed by default.
- [File-system facts outdated] → refreshed with every environment refresh; findings show the time of the last
  scan.
- [False "missing" on temporarily unreachable network paths] → network paths with unknown status produce no
  finding until resolved.
