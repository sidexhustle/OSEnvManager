# Spec Delta

## Purpose

Detects secrets stored in environment variables and protects them so that they are masked in the user interface,
never logged, excluded from clipboard history, encrypted at rest and never exported unprotected.

## ADDED Requirements

### Requirement: Detect sensitive variables by name
The system SHALL classify a variable as sensitive when a word of its name, compared case-insensitively, denotes a
secret (such as `PASSWORD`, `PASSWD`, `PASSPHRASE`, `PASS`, `PWD`, `SECRET`, `TOKEN`, `APIKEY`, `CREDENTIAL`,
`AUTH`, `PRIVATE` or `KEY`), except names that denote a path, file, directory or public key and known non-secret
variables such as `PWD`, `OLDPWD` and `SSH_AUTH_SOCK`; the rules SHALL be documented.

#### Scenario: Sensitive names
- **WHEN** the environment contains `GITHUB_TOKEN`, `AWS_SECRET_ACCESS_KEY`, `DB_PASSWORD`, `OPENAI_API_KEY` and `NPM_CONFIG__AUTH`
- **THEN** all of them are classified as sensitive

#### Scenario: Ordinary names
- **WHEN** the environment contains `PWD`, `OLDPWD`, `PATH` and `JAVA_HOME` with ordinary values
- **THEN** none of them is classified as sensitive

#### Scenario: Paths and public keys
- **WHEN** the environment contains `SSH_KEY_PATH`, `GITHUB_TOKEN_FILE`, `PUBLIC_KEY` and `SSH_AUTH_SOCK` with ordinary values
- **THEN** none of them is classified as sensitive by name

### Requirement: Detect sensitive variables by value
The system SHALL classify a variable as sensitive when its value contains a known secret format, at least a JSON
Web Token, a GitHub token (`ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, `github_pat_`), an AWS access key ID (`AKIA`
followed by 16 upper-case letters or digits), a PEM private key block, or a URL with an embedded password
(`scheme://user:password@host`).

#### Scenario: Token in an innocuous name
- **WHEN** variable `MY_SETTING` has a value starting with `ghp_` followed by 36 alphanumeric characters
- **THEN** `MY_SETTING` is classified as sensitive

#### Scenario: Credentials in a URL
- **WHEN** `DATABASE_URL` is `postgres://app:s3cret@db.local:5432/app`
- **THEN** `DATABASE_URL` is classified as sensitive

#### Scenario: URL without a password
- **WHEN** `SERVICE_URL` is `https://example.com/api`
- **THEN** `SERVICE_URL` is not classified as sensitive

#### Scenario: Private key and JWT
- **WHEN** one value contains `-----BEGIN PRIVATE KEY-----` and another is a three-part base64url JSON Web Token
- **THEN** both variables are classified as sensitive

### Requirement: Override sensitivity manually
The user SHALL be able to mark any variable as sensitive or as not sensitive, overriding detection; the choice
SHALL be stored per environment and variable name and SHALL persist across restarts.

#### Scenario: Mark as sensitive
- **WHEN** the user marks `COMPANY_PIN` as sensitive
- **THEN** its value is masked, including after the application is restarted

#### Scenario: Mark as not sensitive
- **WHEN** the user marks the detected variable `SIGNING_KEY_ALIAS` as not sensitive
- **THEN** its value is shown unmasked

### Requirement: Mask sensitive values by default
Sensitive values SHALL be masked by default wherever values are displayed (lists, details, editor, review,
diffs, comparisons, diagnostics, backups, profiles and export previews) using a fixed-length mask that does not
reveal the value's length, and messages SHALL refer to sensitive variables by name only.

#### Scenario: Masked in list and review
- **WHEN** `GITHUB_TOKEN` is edited and the user opens the review
- **THEN** the list and the review show the before and after values as masks

#### Scenario: Mask does not reveal length
- **WHEN** two sensitive values have 8 and 80 characters
- **THEN** both are displayed with the same mask

#### Scenario: Error message
- **WHEN** an operation on `DB_PASSWORD` fails
- **THEN** the error message names `DB_PASSWORD` and does not contain its value

### Requirement: Reveal values explicitly
The user SHALL be able to reveal one sensitive value at a time by an explicit action, and the value SHALL be
masked again when the user selects another item, switches view, or the window is minimised.

#### Scenario: Reveal and re-mask
- **WHEN** the user reveals `GITHUB_TOKEN` and then selects another variable
- **THEN** `GITHUB_TOKEN` was shown in clear text and is masked again

### Requirement: Mask sensitive input
The editor for a sensitive value SHALL mask the entered text by default and offer a reveal toggle for that field.

#### Scenario: Editing a sensitive value
- **WHEN** the user edits `DB_PASSWORD`
- **THEN** the input field shows masked characters until the user toggles reveal

### Requirement: Exclude sensitive values from value search
Value search SHALL not match the values of sensitive variables, while their names remain searchable.

#### Scenario: Search for part of a token
- **WHEN** the user searches for the first characters of the value of `GITHUB_TOKEN`
- **THEN** `GITHUB_TOKEN` is not listed as a value match

#### Scenario: Search by name
- **WHEN** the user searches for `github`
- **THEN** `GITHUB_TOKEN` is listed with its value masked

### Requirement: Never log values
The application SHALL never write variable values, sensitive or not, to log files or crash reports; log entries
SHALL contain only variable names, scopes, operation types and results.

#### Scenario: Apply with a secret
- **WHEN** the user applies a change to `API_TOKEN` with a known value and the apply fails
- **THEN** no file in the log directory contains that value
- **AND** the log contains the variable name, the operation and the error

### Requirement: Exclude copied secrets from clipboard history
When the user copies a sensitive value, the system SHALL place it on the clipboard together with the formats that
exclude it from Windows clipboard history and from cloud clipboard synchronisation.

#### Scenario: Copy a sensitive value
- **WHEN** the user copies the value of `GITHUB_TOKEN`
- **THEN** the value can be pasted, does not appear in the Windows clipboard history (Win+V) and is not synchronised to other devices

### Requirement: Protect values at rest
The application SHALL encrypt sensitive values it stores in backups and profiles with Windows DPAPI for the
current user, and its settings files SHALL never contain variable values.

#### Scenario: Profile with a secret
- **WHEN** a saved profile sets `API_TOKEN`
- **THEN** the profiles file does not contain the token in plaintext and the profile still applies the correct value

### Requirement: Protect the elevated hand-off
Files that pass values to the elevated helper SHALL be created in a directory accessible only to the current user
and administrators and SHALL be deleted when the apply finishes, including after failures and cancellations.

#### Scenario: Hand-off file lifetime
- **WHEN** a system-scope apply finishes, fails or its UAC prompt is cancelled
- **THEN** no hand-off file remains on disk

### Requirement: Protect sensitive values in exports
Exports SHALL omit sensitive values by default, marking each omitted value, and SHALL include them only when the
user chooses passphrase encryption, in which case each value is encrypted with AES-256-GCM using a key derived
from the passphrase with Argon2id.

#### Scenario: Default export
- **WHEN** the user exports a configuration containing `GITHUB_TOKEN` with default options
- **THEN** the file marks `GITHUB_TOKEN` as omitted and does not contain its value

#### Scenario: Encrypted export
- **WHEN** the user exports with passphrase encryption
- **THEN** the file contains only ciphertext for `GITHUB_TOKEN`, and importing with the same passphrase restores the original value

#### Scenario: Wrong passphrase
- **WHEN** the user imports an encrypted file with a wrong passphrase
- **THEN** no sensitive value is imported, an error states that the passphrase is wrong, and the user can retry or import without the sensitive values

### Requirement: Passphrase handling
An export passphrase SHALL be entered twice, SHALL have at least 8 characters (the NIST SP 800-63B minimum for
user-chosen secrets), and SHALL never be stored by the application.

#### Scenario: Passphrase too short
- **WHEN** the user enters a 6-character passphrase for an encrypted export
- **THEN** the export is not started and a message states the 8-character minimum

#### Scenario: Passphrase confirmation
- **WHEN** the two passphrase entries differ
- **THEN** the export is not started and a message states that the entries do not match
