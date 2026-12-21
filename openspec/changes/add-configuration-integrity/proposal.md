# Proposal

## Why

Environment configuration is shared with Windows, installers, shells and other tools; a manager that rewrites
whole registry keys or reformats shell files silently destroys other people's settings and comments. The brief
ranks correctness and configuration integrity first and second (§8) and requires preservation of unrelated
content, protection against corruption and command injection, clear indication of unsafe operations, and tests
that never damage the developer's real environment (§6, §11–14).

## What Changes

- Write only the registry values named in a change set; never change unrelated values, subkeys or value types;
  never touch unsupported registry types.
- Byte-preserving WSL file edits; block files that cannot be edited safely (CRLF shell files, multiply hard-linked
  files); write through symbolic links instead of replacing them.
- Atomic WSL writes with SHA-256 check, `.osenvmanager.bak` copy, owner/mode preservation, atomic rename; atomic
  writes of the application's own data files.
- Visible, explained blocking of unsafe operations.
- Command-injection-proof process invocation; hash-checked, narrowly scoped elevated helper.
- Test isolation: tests use `HKCU\Software\OSEnvManagerTests\<id>`, temporary files and disposable
  distributions only, enforced by a write guard and verified in CI.

## Capabilities

### New Capabilities

- `configuration-integrity`: preservation guarantees, safe write mechanics, unsafe-operation blocking, injection
  protection and test isolation for all configuration the application touches.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (configuration integrity).
- `envcore`: byte-level shell editing guarantees, editability verdicts, atomic-write helper for app data.
- `envsys`: registry writer, WSL apply script, elevated helper validation, process spawning API (argument
  vectors only), test write guard.
- `osenvmanager`: unavailable-operation presentation; CI job that snapshots real configuration around tests.
- Cross-cutting: constrains `windows-variables`, `wsl-variables`, `path-management`, `change-review`,
  `backup-restore`, `runtime-management`, `temporary-environments`.
