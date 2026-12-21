# Design

## Context

See `proposal.md` and `specs/configuration-exchange/spec.md`. Backups and profiles are protected with DPAPI on the
local machine; exchange files must be portable, so sensitive values use the passphrase scheme defined in
`sensitive-values`.

## Goals / Non-Goals

**Goals:**
- A small, documented, stable JSON format with a JSON Schema that third parties can validate.
- Import never writes directly; it always produces pending operations (or profiles).

**Non-Goals:**
- Importing other tools' formats (`.env` files, `setx` scripts, registry `.reg` exports) in v1.0.0.
- Automatic synchronisation between machines.

## Decisions

1. **Format (schema version 1).**
   `{ "format": "osenvmanager-export", "schemaVersion": 1, "appVersion", "createdUtc", "kind":
   "configuration"|"profiles"|"backup", "encryption": null | { "kdf": "argon2id", "m", "t", "p", "salt" },
   "environments": [ { "type": "windows", "scopes": [ { "scope": "user"|"system", "variables": [ { "name",
   "type": "REG_SZ"|"REG_EXPAND_SZ", "value" | "omitted": true | "encrypted": { "nonce", "ct" },
   "sensitive" } ] } ] } | { "type": "wsl", "distribution", "scopes": [ { "scope": "user"|"system",
   "variables": [ { "name", "value" … } ] } ] } ], "profiles": [ … ] }`. Documented in
   `docs/export-format.md`; JSON Schema in `docs/schemas/export-v1.schema.json`, validated in tests.
2. **Parsing and validation (`envcore::exchange`).** `serde_json` with position-aware errors (line/column);
   semantic validation adds JSON-pointer locations (e.g. `/environments/0/scopes/1/variables/3/name`). Size is
   checked before parsing. Unknown fields are ignored within schema version 1; a higher `schemaVersion` is
   rejected.
3. **Import planner.** Maps each exported environment to a target chosen by the user (default: same type and
   name), builds `SetValue`/`DeleteValue`/`SetList` operations with merge or replace semantics, preserves exported
   value types (new variables) or existing types (rules from `configuration-integrity` apply when the file has no
   type).
4. **Profiles and backups.** Kind `profiles` delegates to `environment-profiles` import (Rename/Replace on
   collisions); kind `backup` is converted into an in-memory snapshot for comparison and restore.
5. **Encryption** reuses the `sensitive-values` export primitives; the passphrase prompt appears only when the file
   contains encrypted values.

## Risks / Trade-offs

- [Format evolution] → `schemaVersion` with additive changes inside version 1; breaking changes bump the version
  and keep a reader for version 1.
- [Importing values written for another machine (paths, user names)] → review shows expanded values and
  pending-change diagnostics flag missing directories.
