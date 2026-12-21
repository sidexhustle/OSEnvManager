# Design

## Context

See `proposal.md` and `specs/backup-restore/spec.md`. `docs/architecture.md` ("Backups") defines backups as JSON
snapshots of affected scopes, DPAPI-encrypted, with a plain metadata sidecar, stored under
`%LOCALAPPDATA%\OSEnvManager\backups` (or `.\data\backups` in portable mode). Restores reuse the
`change-review` pipeline.

## Goals / Non-Goals

**Goals:**
- A backup always allows returning every affected scope/file to its exact previous bytes and types.
- Listing hundreds of backups without decrypting any of them.

**Non-Goals:**
- Cloud or network backup targets; cross-machine restore of DPAPI backups (use export instead).
- Backing up arbitrary files beyond environment-related registry scopes and WSL start-up files.

## Decisions

1. **Snapshot format.** `envcore::backup::BackupPayload` (format version, id, time, reason, apply id, note,
   items) with `WindowsBackup { scope, values: [{ name, type, data }] }` and `WslBackup` /
   `FileBackup { distribution, path, existed, content, sha256, owner, mode }`; `BackupMeta` is the sidecar. Serialised to JSON, prefixed by the SHA-256 of
   the JSON, then encrypted with `CryptProtectData` (current user, no UI) into `<id>.osembak`.
2. **Metadata sidecar (`BackupMeta`).** `<id>.meta.json` contains id, time, trigger, scopes, counts, pinned, note and result of
   the related apply — never variable values. Written after the encrypted file; a backup without valid sidecar is
   listed as "metadata missing" and still restorable.
3. **Restore planner.** `envcore::backup::plan_restore` (with `RestoreSelection`) diffs snapshot vs. current state to produce a `ChangeSet`: full restore
   makes the scope equal (including deletions); selective restore emits only selected operations. PATH entry
   positioning: insert after the nearest preceding backed-up neighbour still present, else before the nearest
   following neighbour, else append.
4. **Retention (`RetentionPolicy`, `select_for_pruning`).** Runs right after a backup is written: delete
   unprotected backups older than `max_age_days`, then the oldest unprotected ones while more than `max_count`
   backups exist; protected = pinned, the newest automatic backup, and manual backups while `keep_manual` is set
   (default). 0 disables the age limit. Deletion removes the data file first, then the sidecar. Storage is
   `envsys::storage::BackupStore` under `AppPaths` with the `DpapiProtector`.
5. **WSL capture.** Uses the same fixed `cat`-style script as the apply step and records owner/mode from `stat`;
   capture only for loaded distributions.
6. **Export.** Decrypts in memory and hands the snapshot to `configuration-exchange`, which applies the
   sensitive-value policy.

## Risks / Trade-offs

- [DPAPI keys lost after a password reset by an administrator] → documented in known limitations; export
  regularly to passphrase-protected files.
- [Backups grow with large WSL files] → only start-up files are captured; typical size is kilobytes; retention
  bounds the total.
- [Crash between encrypted file and sidecar] → listing tolerates missing sidecars; integrity is checked from the
  encrypted file itself.
