# Proposal

## Why

Developers routinely keep API keys, tokens and passwords in environment variables. A tool that displays, copies,
backs up and exports environments must not become a way to leak them: shoulder surfing, clipboard history,
cloud clipboard sync, log files, backups and exported files are all realistic leak paths. The brief makes
protection of sensitive values a P0 requirement (§4, §6, §3.8).

## What Changes

- Detect sensitive variables by name patterns and value patterns (JWT, GitHub tokens, AWS key IDs, PEM private
  keys, URLs with passwords); allow manual override per variable.
- Mask sensitive values everywhere by default with a fixed-length mask; explicit per-value reveal that is undone
  automatically; masked editor input; value search ignores sensitive values.
- Never write any variable value to logs or crash reports.
- Copy sensitive values with clipboard formats that exclude them from clipboard history and cloud sync.
- Protect values at rest with DPAPI (backups, profiles) and protect the elevated-helper hand-off file.
- Exports omit sensitive values by default or encrypt them with a passphrase (Argon2id + AES-256-GCM).

## Capabilities

### New Capabilities

- `sensitive-values`: detection, masking, reveal, logging exclusion, clipboard protection, at-rest protection
  and export protection of sensitive environment values.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (sensitive value protection).
- `envcore`: detection rules, redacting value type (`Debug`/`Display` never print values), export encryption
  format.
- `envsys`: DPAPI, clipboard with exclusion formats, ACL-restricted hand-off directory.
- `osenvmanager`: masking/reveal UI, override commands, logging setup, passphrase dialogs.
- New dependencies (pinned): Argon2id and AES-256-GCM implementations, zeroization helper.
- Used by `variable-filtering`, `change-review`, `backup-restore`, `environment-profiles`,
  `configuration-exchange`, `environment-comparison`, `environment-diagnostics`, `temporary-environments`.
