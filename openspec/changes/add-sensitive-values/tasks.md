# Tasks

## 1. Detection and redaction (envcore)

- [ ] 1.1 Ensure logging calls and error types carry no values (names, scopes, kinds, codes only) and add a redacting wrapper where values pass through error paths; verify with a unit test that formatting errors never prints a value.
- [ ] 1.2 Implement word-based name detection in `envcore::sensitive` with the exception list and path/file/public-key exclusions; verify with unit tests for every name in the spec scenarios.
- [ ] 1.3 Implement value matchers (JWT, GitHub tokens, AWS key ID, PEM private key, URL with password); verify with positive and negative unit tests.
- [ ] 1.4 Implement override resolution (manual mark beats detection) per environment and name; verify with unit tests.
- [ ] 1.5 Implement export sealing in `envcore::crypto` (Argon2id + AES-256-GCM, per-value nonce, 8-character minimum, confirmation); verify with round-trip, wrong-passphrase and tamper tests.

## 2. Platform protection (envsys)

- [ ] 2.1 Implement the private clipboard write (`envsys::win::misc::clipboard_set_text`) with exclusion formats; verify on Windows that the formats are present on the clipboard after copying.
- [ ] 2.2 Implement the ACL-restricted elevation hand-off directory and guaranteed deletion; verify with a Windows test that reads the DACL and checks no file remains after success, failure and cancellation.
- [ ] 2.3 Implement DPAPI blob helpers for profile values; verify that `profiles.json` contains no plaintext secret in a test.

## 3. User interface (osenvmanager)

- [ ] 3.1 Apply the fixed mask in all value renderers (list, details, review, diffs, comparison, diagnostics, backups, profiles, export preview); verify with UI tests on a fixture containing secrets.
- [ ] 3.2 Implement single-value reveal with automatic re-mask on selection change, view switch and minimise; verify with UI tests.
- [ ] 3.3 Implement masked input with reveal toggle in the value editor; verify with a UI test.
- [ ] 3.4 Exclude sensitive values from value search; verify with a UI test.
- [ ] 3.5 Add Mark as sensitive / not sensitive commands persisted in settings; verify with a UI test across restart.
- [ ] 3.6 Configure the file logger to accept only redacted records; verify with a test that fails an apply containing a known secret and greps the log directory.
- [ ] 3.7 Document detection rules, masking, clipboard behaviour, at-rest protection and export encryption in `docs/user-guide.md` and `docs/security.md`; verify the documented rules match the implementation tables.
