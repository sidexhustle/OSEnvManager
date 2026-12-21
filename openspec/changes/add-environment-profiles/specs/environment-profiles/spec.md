# Spec Delta

## Purpose

Lets users save named, reusable sets of variable, PATH and runtime settings for a target environment, preview and
apply them persistently through the review pipeline, switch between them quickly and undo an application.

## ADDED Requirements

### Requirement: Profile contents
A profile SHALL consist of a unique name, an optional description, a target environment (Windows user scope,
Windows system scope, or a named WSL distribution with user or system scope), variable operations (set with an
optional value type, or unset), PATH operations (prepend, append, remove), runtime selections and a usage mode.

#### Scenario: Windows profile
- **WHEN** the user saves profile "Java 17 Company" targeting the Windows user scope with `JAVA_HOME` set to `C:\jdk-17`, a prepend of `%JAVA_HOME%\bin` and `MAVEN_OPTS` set to `-Xmx2g`
- **THEN** the profile list shows "Java 17 Company" with target "Windows – User" and the three settings

#### Scenario: WSL profile
- **WHEN** the user saves profile "Python Development" targeting the user scope of `Ubuntu` with a Python runtime selection
- **THEN** the profile list shows target "Ubuntu – User" and the runtime selection

### Requirement: Manage profiles
The user SHALL be able to create, edit, duplicate under a new unique name, rename and delete profiles; these
actions SHALL change only the stored profiles and never any environment configuration.

#### Scenario: Duplicate
- **WHEN** the user duplicates "Java 17 Company"
- **THEN** a profile "Java 17 Company (copy)" with identical settings is created

#### Scenario: Unique names
- **WHEN** the user renames a profile to the name of another existing profile
- **THEN** the rename is rejected with a message that the name is already used

#### Scenario: Delete
- **WHEN** the user deletes a profile that was applied earlier
- **THEN** the profile is removed and no variable or PATH entry changes

### Requirement: Create profiles from the current configuration
The user SHALL be able to create a profile from selected variables and PATH entries of the current
configuration, taking their current values, types and positions as profile settings.

#### Scenario: Profile from selection
- **WHEN** the user selects `JAVA_HOME`, `MAVEN_HOME` and the PATH entry `%MAVEN_HOME%\bin` and chooses Create profile from selection
- **THEN** a new profile contains set operations for both variables with their current values and types and a prepend of `%MAVEN_HOME%\bin`

### Requirement: Preview a profile
The user SHALL be able to preview a profile against the current configuration of its target, showing the
operations applying it would cause and which of its settings are already in effect.

#### Scenario: Partially applied profile
- **WHEN** `JAVA_HOME` already has the profile's value and `MAVEN_OPTS` differs
- **THEN** the preview lists `JAVA_HOME` as already in effect and an operation for `MAVEN_OPTS`

### Requirement: Apply profiles through the review
Applying a profile SHALL add its resulting operations to the pending change set and open the review; the profile
SHALL be written only after the user confirms, through the standard apply pipeline with backup, verification and
rollback.

#### Scenario: Apply a profile
- **WHEN** the user chooses Apply on "Java 17 Company"
- **THEN** the review opens with the profile's operations, and the registry is unchanged until the user confirms Apply

### Requirement: Idempotent PATH operations
Profile PATH operations SHALL be idempotent: prepend SHALL make the entry the first entry, moving it if present;
append SHALL add the entry at the end only if no equal entry exists; remove SHALL delete every entry equal to it
under the list's comparison rules.

#### Scenario: Prepend an existing entry
- **WHEN** `%JAVA_HOME%\bin` is entry 4 and the profile prepends it
- **THEN** the operation moves it to position 1 without creating a duplicate

#### Scenario: Append an existing entry
- **WHEN** the profile appends `C:\tools` and `c:\Tools\` already exists
- **THEN** no operation is created for that entry

#### Scenario: Remove case-insensitively on Windows
- **WHEN** the profile removes `C:\jdk-8\bin` and the `Path` contains `c:\JDK-8\bin`
- **THEN** that entry is removed

### Requirement: Resolve runtime selections
A runtime selection SHALL be resolved, when the profile is previewed or applied, to a discovered installation of
the selected kind and version in the target environment; a selection without a matching installation SHALL be
reported as unresolved and excluded from the operations.

#### Scenario: Selection resolved
- **WHEN** a profile selects Java 17 and `C:\jdk-17` is discovered
- **THEN** the preview contains the switch operations for `C:\jdk-17`

#### Scenario: Selection unresolved
- **WHEN** no Java 17 installation is discovered
- **THEN** the preview reports "Java 17 not found" and contains no Java operations

### Requirement: Unavailable targets
A profile whose target WSL distribution is not installed SHALL be shown as unavailable with the reason and SHALL
not be previewed or applied.

#### Scenario: Distribution removed
- **WHEN** a profile targets `Debian` and `Debian` is no longer installed
- **THEN** the profile is marked unavailable with the reason "Debian is not installed"

### Requirement: Switch profiles quickly
The system SHALL provide a profile switcher, reachable from the main window and with Ctrl+P, that lists profiles
with their target and match state (active, partially active, not active) and opens the review for a chosen
profile in one action.

#### Scenario: Open the switcher
- **WHEN** the user presses Ctrl+P
- **THEN** the switcher lists all profiles with target and match state and the filter field has keyboard focus

#### Scenario: Active profile
- **WHEN** all settings of "Java 17 Company" are in effect
- **THEN** the switcher marks it as active

#### Scenario: Switch in one action
- **WHEN** the user selects "Java 8 Legacy" in the switcher and presses Enter
- **THEN** the review opens with that profile's operations

### Requirement: Undo the last profile application
After a profile has been applied, the system SHALL offer Undo last profile, which creates pending operations that
restore the affected variables and PATH entries from the backup taken before that apply.

#### Scenario: Undo
- **WHEN** the user applied "Java 17 Company" and chooses Undo last profile
- **THEN** the review shows operations that return every affected variable and PATH entry to its state before the apply

### Requirement: Import and export profiles
The user SHALL be able to export selected profiles to a portable file and import profiles from such a file, with
sensitive values excluded or passphrase-encrypted; on import, a profile whose name already exists SHALL be renamed
or replace the existing profile, as the user chooses.

#### Scenario: Round trip
- **WHEN** the user exports two profiles and imports the file on another machine
- **THEN** both profiles are available with identical settings, except sensitive values that were excluded

#### Scenario: Name collision
- **WHEN** an imported profile has the same name as an existing profile
- **THEN** the user chooses between Rename and Replace before anything is saved

### Requirement: Persistent and temporary usage
Each profile SHALL have a usage mode, "persistent and temporary" by default or "temporary only"; temporary-only
profiles SHALL not be applicable persistently, and every profile SHALL be launchable temporarily.

#### Scenario: Temporary-only profile
- **WHEN** a profile's usage mode is "temporary only"
- **THEN** its Apply action is disabled with the reason, and Launch with profile is available

#### Scenario: Default usage
- **WHEN** a profile has the default usage mode
- **THEN** both Apply and Launch with profile are available

### Requirement: Store profiles locally
Profiles SHALL be stored in the application data directory and SHALL be available after the application is
restarted.

#### Scenario: Restart
- **WHEN** the user creates a profile and restarts the application
- **THEN** the profile is listed with the same settings
