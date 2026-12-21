# Design

## Context

See `proposal.md` and `specs/sensitive-values/spec.md`. `docs/architecture.md` ("Sensitive values") fixes the
detection approach, DPAPI at rest and Argon2id + AES-256-GCM for exports. Values flow through every layer
(registry reads, WSL capture, change sets, backups, UI), so protection has to be structural, not a UI afterthought.

## Goals / Non-Goals

**Goals:**
- Make it impossible to log a value by accident (type-level redaction).
- Keep detection deterministic and documented so users can predict masking.

**Non-Goals:**
- Protecting values from other processes of the same user, administrators or memory forensics (out of scope for
  a desktop tool; values are zeroised on drop as hygiene only).
- Integrating with secret managers (Credential Manager, vaults).

## Decisions

1. **No values in logs or errors.** Logging calls and error types (`envsys::SysError`, apply reports) carry only
   names, scopes, operation kinds and OS error codes, never values (AGENTS.md golden rule 4). A regression test
   fails an apply with a known secret and scans the log directory and the error texts for it. Wrapping values in a
   redacting newtype (`Debug`/`Display` print `<redacted>`) is used where values cross module boundaries in error
   paths.
2. **Detection (`envcore::sensitive`).** `is_sensitive_name` splits names into words and matches a token table
   (PASSWORD, PASS, PWD, SECRET, TOKEN, APIKEY, CREDENTIAL(S), AUTH, PAT, PRIVATE, … and `KEY`/`KEYS`), with an
   exception list (`PWD`, `OLDPWD`, `SSH_AUTH_SOCK`, …) and exclusions for path/file/directory suffixes and public
   keys. `is_sensitive_value` uses hand-written matchers (JWT `eyJ…` three segments; GitHub, GitLab, Slack, npm,
   PyPI and similar token prefixes with length checks; `AKIA`/`ASIA` key IDs; `PRIVATE KEY-----`; URL userinfo with
   a password) — no regex engine, keeping the binary small. Overrides from `settings.json` win over detection; the
   tables are rendered into the user guide.
3. **Masking.** A fixed mask of 8 bullet characters; reveal state is a single `Option<ItemId>` cleared on
   selection change, view switch and `WindowEvent::Occluded`/minimise.
4. **Clipboard.** `envsys::win::misc::clipboard_set_text` (private mode) puts `CF_UNICODETEXT` plus the registered formats
   `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` (DWORD 0) and
   `CanUploadToCloudClipboard` (DWORD 0) in one clipboard transaction.
5. **At rest.** Profiles store sensitive values as DPAPI blobs (base64) inside `profiles.json`; backups are
   encrypted as a whole (`backup-restore`). The elevated hand-off directory
   (`%LOCALAPPDATA%\OSEnvManager\elevation`) gets a DACL for the current user SID and Administrators only; files
   are deleted in a `finally`-style guard.
6. **Export encryption (`envcore::crypto::{seal, open}`).** Argon2id key derivation from the passphrase with a
   random salt and AES-256-GCM with a random nonce per sealed value; `MIN_PASSPHRASE_CHARS` = 8. A wrong passphrase
   is detected by tag failure. Randomness comes from the OS. Passphrases and derived keys are zeroised after
   use; parameters are recorded in the exported file so they can be raised later.

## Risks / Trade-offs

- [False negatives in detection] → manual override; mask is per variable and persisted.
- [False positives such as `PUBLIC_KEY`] → harmless (masking only) and overridable.
- [Clipboard managers that ignore the exclusion formats] → documented in known limitations; Windows' own
  history and cloud sync honour them.
- [Argon2id parameters slow on old hardware] → ~0.5 s per export/import is acceptable; runs on a worker thread.
