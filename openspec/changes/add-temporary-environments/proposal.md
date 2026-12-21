# Proposal

## Why

Often a developer needs a specific environment only for one terminal or one IDE session — building a legacy
project with Java 8 while the machine stays on Java 17 — and changing the persistent configuration for that is
risky and slow. The brief (§3.6, P2) requires temporary profiles that launch terminals or applications with
specific environment settings without modifying persistent configuration.

## What Changes

- Launch Command Prompt, Windows PowerShell, PowerShell 7 (when installed) or a WSL distribution's login shell
  with a profile's environment applied to that process only.
- Launch any chosen Windows application with a profile's environment, arguments and working directory; remember
  recent applications per profile.
- Apply profile variables, PATH operations and runtime selections to the launched environment only; mark the
  session with `OSENVMANAGER_PROFILE`.
- Pass values only through the process environment (and `WSLENV` forwarding), never on command lines; no
  persistent configuration is written; launched sessions are independent of the application.

## Capabilities

### New Capabilities

- `temporary-environments`: launching terminals and applications with a profile's environment without changing
  persistent configuration.

### Modified Capabilities

None.

## Impact

- **Priority: P2** (temporary environment profiles).
- `envcore`: building an environment map from a base environment plus profile operations.
- `envsys`: `CreateProcessW` with an explicit Unicode environment block, terminal discovery (`pwsh.exe`), WSL
  launch with fixed bootstrap scripts and `WSLENV` forwarding.
- `osenvmanager`: Launch with profile dialog, recent applications.
- Relies on `environment-profiles`, `runtime-management`, `sensitive-values` (values never on command lines).
