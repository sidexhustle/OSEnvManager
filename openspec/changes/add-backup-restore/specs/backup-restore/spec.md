# Spec Delta

## Purpose

Preserves environment configurations automatically and on demand so that users can compare, completely or
selectively restore, and recover from failed changes, while backups stay local, private and encrypted.

## ADDED Requirements

### Requirement: Back up automatically before persistent changes
Before every apply that writes persistent configuration, including restores, profile applications, runtime
switches and imports, the system SHALL create an automatic backup of the complete prior state of each affected
scope: all values with their registry types, or the full content, hash, owner and mode of each affected file.

#### Scenario: Complete scope is captured
- **WHEN** an apply changes one user variable
- **THEN** the automatic backup contains every value of the Windows user scope with its type, not only the changed variable

#### Scenario: WSL file is captured
- **WHEN** an apply edits `~/.profile` in `Ubuntu`
- **THEN** the automatic backup contains the full previous content of that file with its SHA-256 hash, owner and mode

#### Scenario: Backup appears in the history
- **WHEN** an apply with 3 operations completes
- **THEN** the history shows a new automatic backup labelled as taken before applying 3 changes

### Requirement: Create manual backups
The user SHALL be able to create a manual backup at any time of the Windows user scope, the Windows system scope
and the start-up files of loaded WSL distributions, with an optional note, without starting any stopped
distribution.

#### Scenario: Manual backup with a note
- **WHEN** the user creates a manual backup of the Windows user and system scopes with the note "before JDK upgrade"
- **THEN** the history shows a manual backup with that note and both scopes

#### Scenario: Stopped distribution
- **WHEN** the user creates a manual backup while `Ubuntu` is stopped and not loaded
- **THEN** `Ubuntu` is not started and the backup dialog states that `Ubuntu` is not included until it is loaded

### Requirement: Show the backup history
The system SHALL list backups newest first with date and time, trigger (manual, automatic before an apply with
the kind of apply such as restore or profile, or imported), environments and scopes, number of variables and
files, pinned state and note, without decrypting backup contents.

#### Scenario: History list
- **WHEN** the user opens the backup history
- **THEN** all backups are listed newest first with date, trigger, scopes, counts, pinned state and note

### Requirement: Compare a backup with the current configuration
The user SHALL be able to compare a backup with the current configuration, showing added, removed and changed
variables and PATH entries per environment and scope.

#### Scenario: Differences since the backup
- **WHEN** `FOO` was changed and `BAR` was created after the backup was taken
- **THEN** the comparison shows `FOO` as changed with both values and `BAR` as not present in the backup

### Requirement: Restore a complete backup
The user SHALL be able to restore every scope contained in a backup; the restore SHALL become pending operations
that make each scope equal to its backed-up state, shown in the review and written only after confirmation
through the standard apply pipeline.

#### Scenario: Complete restore
- **WHEN** the user restores a backup of the Windows user scope
- **THEN** the review shows the operations needed to return to the backed-up values and types, and nothing is written before Apply

#### Scenario: Variables created after the backup
- **WHEN** variable `NEWER` was created after the backup and the user restores the complete backup
- **THEN** the review shows the deletion of `NEWER` as part of the restore

### Requirement: Restore selected variables and PATH entries
The user SHALL be able to select individual variables or individual PATH entries in a backup and restore only
them, producing pending operations only for the selection.

#### Scenario: Restore one variable
- **WHEN** the user selects only `JAVA_HOME` in a backup and chooses Restore selected
- **THEN** the change set contains exactly one operation, setting `JAVA_HOME` to its backed-up value and type

#### Scenario: Restore one PATH entry
- **WHEN** the user restores the removed entry `C:\tools\bin` from a backup
- **THEN** the entry is inserted after the entry that preceded it in the backup, or appended when that entry no longer exists

### Requirement: Apply a retention policy
Each time a backup is created, the system SHALL delete unpinned automatic backups older than the maximum age
(default 90 days) and then the oldest unpinned automatic backups while more than the maximum count of backups
(default 50) exist; pinned backups, the newest automatic backup and, unless the user includes them in the
policy, manual backups SHALL never be deleted automatically.

#### Scenario: Count limit
- **WHEN** a new automatic backup is created while 50 backups, none pinned or manual, already exist under the default policy
- **THEN** the oldest automatic backup is deleted and 50 backups remain

#### Scenario: Pinned and manual backups are kept
- **WHEN** pinned or manual backups are older than the maximum age under the default policy
- **THEN** they are kept

#### Scenario: Newest automatic backup is kept
- **WHEN** the maximum count is 1 and a manual backup exists when a new automatic backup is created
- **THEN** the new automatic backup is kept

#### Scenario: Change the policy
- **WHEN** the user sets the maximum count to 10 in the settings
- **THEN** the next backup creation deletes the oldest unpinned automatic backups until at most 10 backups remain or only protected backups are left

### Requirement: Pin and delete backups
The user SHALL be able to pin and unpin any backup and to delete backups explicitly; deleting SHALL require a
confirmation that names the backups to be deleted.

#### Scenario: Delete a backup
- **WHEN** the user deletes a backup and confirms
- **THEN** the backup and its metadata are removed from disk

### Requirement: Keep backups local and private
The system SHALL store backups only in the local application data directory, encrypted with Windows DPAPI for the
current user, with a separate metadata file that contains no variable values, and SHALL never transmit backup
data over the network.

#### Scenario: No plaintext values on disk
- **WHEN** a backup contains `GITHUB_TOKEN` with a known value
- **THEN** neither the backup file nor its metadata file contains that value in plaintext

#### Scenario: Another Windows account
- **WHEN** a different Windows user account opens the same backup directory
- **THEN** the application cannot decrypt the backups and states that they belong to another account

#### Scenario: Storage location
- **WHEN** the application runs normally, or in portable mode
- **THEN** backups are stored in `%LOCALAPPDATA%\OSEnvManager\backups`, or in `data\backups` beside the executable in portable mode

### Requirement: Verify backup integrity
Before comparing or restoring, the system SHALL verify the backup's integrity through successful decryption and a
content checksum, and SHALL refuse to use a damaged backup, explaining the problem.

#### Scenario: Damaged backup
- **WHEN** a backup file has been modified or truncated
- **THEN** compare and restore are refused with a message that the backup is damaged, and no operation is created

### Requirement: Recover from failed changes
The backup history SHALL identify backups taken before failed, rolled-back or interrupted applies, and the system
SHALL offer to restore the affected targets from such a backup.

#### Scenario: Backup of a failed apply
- **WHEN** an apply failed and could not be fully rolled back
- **THEN** its backup is labelled as taken before a failed apply and offers Restore affected targets

### Requirement: Export a backup
The user SHALL be able to export a backup as a portable configuration file, with sensitive values excluded or
passphrase-encrypted.

#### Scenario: Export without sensitive values
- **WHEN** the user exports a backup and keeps the default option
- **THEN** the exported file contains the backup's variables except sensitive values, which are marked as omitted
