# Spec Delta

## Purpose

Guarantees that the application never corrupts or needlessly alters existing Windows and WSL configuration, clearly
blocks operations it cannot perform safely, resists command injection, and keeps automated tests away from the
developer's real configuration.

## ADDED Requirements

### Requirement: Preserve unrelated registry values
When applying Windows changes, the system SHALL write or delete only the registry values named in the change set
and SHALL leave all other values and subkeys of the Environment keys unchanged in name, data and type.

#### Scenario: Neighbouring values untouched
- **WHEN** an Environment key with 20 values of different types is modified by changing one value
- **THEN** the other 19 values and all subkeys are identical in name, data and type after the apply

### Requirement: Preserve registry value types
The system SHALL write every value with its original registry type or the type the user explicitly chose, and
SHALL never convert between REG_SZ and REG_EXPAND_SZ implicitly, including during restores, profile
applications and runtime switches.

#### Scenario: Restore keeps the type
- **WHEN** a REG_EXPAND_SZ value is restored from a backup
- **THEN** it is written as REG_EXPAND_SZ

#### Scenario: Profile keeps the type
- **WHEN** a profile without an explicit type sets an existing REG_SZ variable to a value containing `%HOME%`
- **THEN** the variable is written as REG_SZ and the review warns that the reference will not be expanded

### Requirement: Never modify unsupported registry types
Values of types other than REG_SZ and REG_EXPAND_SZ in the Environment keys SHALL be shown read-only with the
reason and SHALL never be modified or deleted by the application, including by restores.

#### Scenario: REG_DWORD value
- **WHEN** the user Environment key contains a REG_DWORD value `LEGACY_FLAG`
- **THEN** `LEGACY_FLAG` is shown read-only with the reason "unsupported registry value type" and no operation can target it

### Requirement: Preserve shell file content
When editing a WSL start-up file the system SHALL change only the bytes of the edited definitions or of the
managed block, preserving all other content byte-for-byte, including comments, blank lines, indentation, the
presence of a final newline, bytes that are not valid UTF-8, and variable references.

#### Scenario: Comments and formatting
- **WHEN** the user edits one definition in a file with comments, tab indentation and blank lines
- **THEN** a byte comparison shows that only the edited value changed

#### Scenario: Missing final newline
- **WHEN** the edited file does not end with a newline and the edit is not on the last line
- **THEN** the file still does not end with a newline after the apply

#### Scenario: Non-UTF-8 bytes
- **WHEN** a comment in the file contains bytes that are not valid UTF-8
- **THEN** those bytes are preserved unchanged

### Requirement: Write WSL files atomically with a hash check
WSL file writes SHALL abort when the file's SHA-256 differs from the hash read when the change was prepared, and
SHALL otherwise write the new content to a temporary file in the same directory, keep a `.osenvmanager.bak`
copy of the previous content, preserve owner and mode, and replace the file by an atomic rename.

#### Scenario: File changed since it was read
- **WHEN** the file's hash differs from the hash captured when the change was prepared
- **THEN** the write is aborted and the file is unchanged

#### Scenario: Owner, mode and backup copy
- **WHEN** a file owned by `dev` with mode 0600 is written
- **THEN** it is still owned by `dev` with mode 0600 and `<file>.osenvmanager.bak` contains the previous content

#### Scenario: Interrupted write
- **WHEN** the write is interrupted before the rename
- **THEN** the original file is intact and no partially written content exists at the original path

### Requirement: Respect linked files
The system SHALL write to the target of a symbolic link instead of replacing the link, and SHALL block editing a
file that has more than one hard link, stating the reason.

#### Scenario: Symbolic link
- **WHEN** `~/.profile` is a symbolic link to `~/dotfiles/profile` and the user edits a definition in it
- **THEN** `~/.profile` is still a symbolic link and `~/dotfiles/profile` contains the change

#### Scenario: Hard-linked file
- **WHEN** the file to be edited has two hard links
- **THEN** editing is blocked with the reason that replacing the file would break the hard link

### Requirement: Keep the line endings of shell files
When a WSL start-up file uses CRLF line endings, the system SHALL use that convention for every line it writes,
preserving all other bytes, and SHALL warn in the variable details and in the review that shells misread files
with Windows line endings.

#### Scenario: CRLF file
- **WHEN** the user adds a variable to a `~/.profile` that uses CRLF line endings
- **THEN** the added lines end with CRLF, all other bytes are unchanged, and the review warns that the file has Windows line endings

### Requirement: Write application data atomically
The application's own files (settings, profiles, backups, journal) SHALL be written through a temporary file and
an atomic rename, so that an interruption never leaves a partially written file.

#### Scenario: Interrupted settings write
- **WHEN** the application is terminated while saving `settings.json`
- **THEN** `settings.json` afterwards contains either the previous or the new complete content

### Requirement: Indicate and block unsafe operations
Operations the system cannot perform safely SHALL be shown as unavailable with the reason before the user tries
them and SHALL be rejected if requested anyway, including through keyboard shortcuts, profiles, restores and
imports.

#### Scenario: Disabled action with reason
- **WHEN** the user selects a definition inside an if block
- **THEN** Edit and Delete are disabled and their tooltip states the reason

#### Scenario: Unsafe operation from a profile
- **WHEN** a profile would modify a read-only definition
- **THEN** that operation is listed in the review as blocked with the reason and is not written

### Requirement: Prevent command injection
Variable names, values, paths, distribution names and file contents SHALL never be interpolated into a shell or
command-line string; they SHALL be passed as separate process arguments, through standard input, or through the
process environment.

#### Scenario: Value with shell metacharacters
- **WHEN** the user sets a WSL variable to `"; rm -rf ~; echo "` and applies
- **THEN** the value is stored literally and no command contained in it is executed

#### Scenario: Unusual distribution name
- **WHEN** a distribution is named `Test & Debug`
- **THEN** all operations on it work and its name is passed to `wsl.exe` as a single argument

### Requirement: Restrict the elevated helper
The elevated helper SHALL refuse to run when its operations file does not match the SHA-256 passed by the
application, and SHALL only write REG_SZ or REG_EXPAND_SZ values in the system Environment key.

#### Scenario: Tampered operations file
- **WHEN** the operations file is modified after the application computed its hash
- **THEN** the helper writes nothing and reports a hash mismatch

#### Scenario: Operation outside the system Environment key
- **WHEN** the operations file contains an operation for another registry key
- **THEN** the helper rejects the whole file and writes nothing

### Requirement: Store references unexpanded
Values containing references (`%NAME%`, `$NAME`, `${NAME}`) SHALL be stored exactly as entered and SHALL never be
expanded before writing.

#### Scenario: Windows reference
- **WHEN** the user sets `MAVEN_HOME` to `%TOOLS%\maven`
- **THEN** the registry value data is exactly `%TOOLS%\maven`

### Requirement: Keep tests away from real configuration
Automated tests SHALL write only to `HKCU\Software\OSEnvManagerTests\<unique id>` registry keys, temporary
directories and disposable test distributions, SHALL never write the real Environment keys or real WSL start-up
files, and SHALL remove their test data when they finish.

#### Scenario: Full test suite
- **WHEN** the complete automated test suite runs on a developer machine or CI runner
- **THEN** HKCU\Environment, the system Environment key and the WSL start-up files of existing distributions are byte-identical before and after the run

#### Scenario: Write guard
- **WHEN** test code attempts to write a real Environment key or a real start-up file
- **THEN** the write layer refuses the operation and the test fails

#### Scenario: Cleanup
- **WHEN** the test suite finishes
- **THEN** no `HKCU\Software\OSEnvManagerTests\<id>` key and no temporary test file created by it remains
