# Proposal

## Why

Developers keep several JDKs, Node.js, Python and Go versions side by side and switch between them by hand-editing
`JAVA_HOME` and PATH, often ending up with `JAVA_HOME` pointing to one JDK while `java` on PATH comes from
another. Runtime managers solve part of this but differ per tool and per platform. The brief (§3.5, P1) asks for
discovery, conflict detection, safe switching with verification and restore — without ever installing software
or touching project files.

## What Changes

- Discover installed Java/JDK, Maven, Gradle, Node.js, Python and Go on Windows and in loaded WSL distributions
  from well-known roots, `*_HOME` variables, PATH, PEP 514 registry keys, runtime-manager directories and
  user-registered directories, reading versions from metadata without executing anything.
- Show active version, installation directory, executable, selection mechanism, and conflicts.
- Switch versions through a previewed change set (home variable + PATH entry, removal of conflicting entries),
  or through a detected runtime manager's own default setting; show guidance where delegation is not safe.
- Verify the effective version after switching by running the resolved executable; restore the previous runtime
  configuration in one step.
- Never modify project version files; never download, install, update or uninstall runtimes.

## Capabilities

### New Capabilities

- `runtime-management`: discovery, inspection, switching, verification and restoration of installed development
  runtimes on Windows and WSL.

### Modified Capabilities

None.

## Impact

- **Priority: P1** (developer productivity). Advanced runtime diagnostics (P2 in brief §10) are covered by
  `environment-diagnostics`.
- `envcore`: runtime kind descriptors, metadata version parsers, discovery rules, switch planner, manager
  descriptors, conflict rules.
- `envsys`: directory scanning, PEP 514 registry reads, file version resources, WSL discovery script, process
  launch with an explicit environment block for verification.
- `osenvmanager`: Runtimes page, register-directory dialog, switch/verify/restore flows.
- Relies on `change-review`, `backup-restore`, `path-management`, `executable-lookup`.
