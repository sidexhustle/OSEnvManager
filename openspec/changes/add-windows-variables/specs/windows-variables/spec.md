# Spec Delta

## Purpose

Lets users view, create, edit and delete Windows user and system environment variables and understand each
variable's scope, source, value type, raw and expanded value, and which value new processes and the running
application actually see.

## ADDED Requirements

### Requirement: List Windows variables with scope and source
The system SHALL list every variable defined in the Windows user scope (HKCU\Environment), the system scope
(HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment) and the volatile scope
(HKCU\Volatile Environment), plus variables present only in the environment inherited by the application,
showing for each definition its name, scope, configuration source and registry value type.

#### Scenario: User and system definitions are listed
- **WHEN** HKCU\Environment contains `FOO` = `1` (REG_SZ) and the system Environment key contains `BAR` = `2` (REG_EXPAND_SZ)
- **THEN** the Windows view lists `FOO` with scope User, source `HKCU\Environment` and type REG_SZ
- **AND** lists `BAR` with scope System, source `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment` and type REG_EXPAND_SZ

#### Scenario: Variable defined in both scopes
- **WHEN** `TEMP` is defined in both the user and the system scope
- **THEN** the list shows one row for `TEMP` whose details contain both definitions, each with its own scope, source and value

#### Scenario: Process-only variable
- **WHEN** the application inherited a variable that exists in no registry scope
- **THEN** the variable is listed with scope Process, labelled temporary, and offers no edit or delete action

### Requirement: Show raw and expanded values
The system SHALL show each definition's raw value exactly as stored and its expanded value, expanding `%NAME%`
references in REG_EXPAND_SZ values with Windows rules: case-insensitive names, references to undefined variables
kept literally, and a single expansion pass. REG_SZ values SHALL be shown unexpanded because Windows does not
expand them.

#### Scenario: Reference is expanded
- **WHEN** user variable `JAVA_HOME` is `C:\jdk-17` and the user `Path` (REG_EXPAND_SZ) contains `%java_home%\bin`
- **THEN** the raw value shows `%java_home%\bin` and the expanded value shows `C:\jdk-17\bin`

#### Scenario: Undefined reference is kept
- **WHEN** a REG_EXPAND_SZ value is `%NOT_DEFINED%\tools`
- **THEN** the expanded value is `%NOT_DEFINED%\tools` and the reference is marked unresolved

#### Scenario: Expansion result is not expanded again
- **WHEN** REG_EXPAND_SZ value `A` is `%B%` and REG_SZ value `B` is the literal text `%C%`
- **THEN** the expanded value of `A` is `%C%`

#### Scenario: REG_SZ value is not expanded
- **WHEN** a REG_SZ value contains `%USERPROFILE%\bin`
- **THEN** the expanded value equals the raw value and a hint states that Windows does not expand REG_SZ values

### Requirement: Show the effective value for new processes
The system SHALL show for each variable name the effective value that a process newly started by the current
user receives, computed from the current registry state the way Windows builds a fresh user environment: system
definitions first, user definitions overriding them, and the user `Path` appended to the system `Path`.

#### Scenario: User definition overrides system definition
- **WHEN** `TEMP` is `C:\SysTemp` in the system scope and `C:\Users\me\Temp` in the user scope
- **THEN** the effective value of `TEMP` is `C:\Users\me\Temp`

#### Scenario: Path is combined
- **WHEN** the system `Path` is `C:\Windows\system32;C:\Windows` and the user `Path` is `C:\Users\me\bin`
- **THEN** the effective `Path` is `C:\Windows\system32;C:\Windows;C:\Users\me\bin`

#### Scenario: Effective value matches a fresh process
- **WHEN** a variable change has been applied and broadcast, and a new `cmd.exe` is then started from Windows Explorer
- **THEN** the value printed by `set <name>` in that process equals the effective value shown by the application

### Requirement: Show the inherited value of the running application
The system SHALL show, next to the effective value, the value the running application inherited at start-up,
and SHALL mark variables whose inherited and effective values differ as not yet in effect for already running
programs.

#### Scenario: Value changed after the application started
- **WHEN** another program changes user variable `FOO` from `old` to `new` after the application started and the view is refreshed
- **THEN** `FOO` shows effective value `new` and inherited value `old`
- **AND** `FOO` is marked as not yet in effect for already running programs

#### Scenario: Values are identical
- **WHEN** the inherited and effective values of a variable are equal
- **THEN** no difference marker is shown for that variable

### Requirement: Distinguish definitions, effective, inherited and temporary values
The variable details SHALL present configuration definitions, the effective value, the inherited value and
temporary values as separately labelled items, so the user can tell which value is stored, which applies to new
processes, which the running application sees, and which exists only at runtime and is never persisted.

#### Scenario: Details of a variable with several values
- **WHEN** the user opens the details of a variable that has a user definition, a system definition and a differing inherited value
- **THEN** the details show both definitions with scope and source, the effective value and the inherited value, each under its own label

#### Scenario: Temporary value is never persisted
- **WHEN** the user applies any change set
- **THEN** no volatile or process-only value is written to a persistent registry scope by the application

### Requirement: Volatile variables are read-only
The system SHALL display variables from HKCU\Volatile Environment as temporary and read-only, with the reason that
Windows manages them for the current logon session, and SHALL not offer edit or delete actions for them.

#### Scenario: Volatile variable shown read-only
- **WHEN** HKCU\Volatile Environment contains `LOGONSERVER`
- **THEN** `LOGONSERVER` is shown with scope Volatile, labelled temporary and read-only, with the reason that Windows sets it for the current logon session

#### Scenario: Edit attempt on a volatile variable
- **WHEN** the user presses F2 or Delete on a volatile variable
- **THEN** no pending change is created and the read-only reason is displayed

### Requirement: Mark overridden and conflicting definitions
The system SHALL mark a variable as conflicting when it has definitions with different values in more than one
Windows scope, SHALL indicate which definition determines the effective value and mark the others as overridden,
and SHALL indicate for `Path` that the user and system definitions are combined rather than overridden.

#### Scenario: Different values in user and system scope
- **WHEN** `MAVEN_OPTS` is `-Xmx1g` in the system scope and `-Xmx4g` in the user scope
- **THEN** `MAVEN_OPTS` is marked conflicting, the user definition is marked effective and the system definition overridden

#### Scenario: Path definitions are combined
- **WHEN** both scopes define `Path`
- **THEN** `Path` is not marked conflicting and both definitions are shown as combined into the effective value

### Requirement: Create a variable
The system SHALL let the user create a variable in the user or system scope by entering a name, a value and a
value type, and SHALL add the creation to the pending change set without writing it until the change set is
applied.

#### Scenario: Create a user variable
- **WHEN** the user creates `MY_TOOL_HOME` = `C:\tools\my` in the user scope
- **THEN** `MY_TOOL_HOME` appears in the list marked new and HKCU\Environment is unchanged until the change set is applied

#### Scenario: Default value type
- **WHEN** the user creates a variable whose value contains a `%NAME%` reference
- **THEN** the value type defaults to REG_EXPAND_SZ, otherwise to REG_SZ, and the user can change the type before applying

#### Scenario: Name already exists in the scope
- **WHEN** the user creates `JAVA_HOME` in the user scope while `java_home` already exists there
- **THEN** the creation is rejected with a message offering to edit the existing variable instead

### Requirement: Validate names and values
The system SHALL reject, with a specific message and without adding a pending change, a variable name that is
empty or contains `=` or a NUL character, and a value that contains a NUL character or exceeds 32,767
characters.

#### Scenario: Name contains an equals sign
- **WHEN** the user enters the name `A=B`
- **THEN** the edit is rejected with a message that names must not contain `=` and no pending change is added

#### Scenario: Value too long
- **WHEN** the user enters a value of 32,768 characters
- **THEN** the edit is rejected with a message that values are limited to 32,767 characters

#### Scenario: Empty name
- **WHEN** the user confirms the create dialog with an empty name
- **THEN** the dialog stays open with a message that a name is required

### Requirement: Edit a variable preserving its value type
The system SHALL let the user edit the value of a user or system variable, SHALL keep the existing registry value
type (REG_SZ or REG_EXPAND_SZ) unless the user explicitly changes it, and SHALL add the edit to the pending
change set.

#### Scenario: Type is preserved
- **WHEN** the user edits the value of the REG_EXPAND_SZ variable `Path` and applies the change set
- **THEN** the registry value is still of type REG_EXPAND_SZ

#### Scenario: Reference typed into a REG_SZ value
- **WHEN** the user types `%JAVA_HOME%\bin` into an existing REG_SZ value
- **THEN** the type stays REG_SZ and the editor warns that the reference will not be expanded and offers to switch to REG_EXPAND_SZ

#### Scenario: Unchanged edit is not pending
- **WHEN** the user opens the editor and confirms without changing value or type
- **THEN** no pending change is created

### Requirement: Delete a variable
The system SHALL let the user mark one or more user or system definitions for deletion; deletions SHALL appear
as pending changes showing the resulting effective value and SHALL be written only when the change set is
applied.

#### Scenario: Delete a user definition
- **WHEN** the user deletes user variable `FOO` and applies the change set
- **THEN** `FOO` no longer exists in HKCU\Environment and all other values of that key are unchanged

#### Scenario: Definition in the other scope remains
- **WHEN** `FOO` exists in the user and the system scope and the user deletes only the user definition
- **THEN** the pending change shows that the effective value of `FOO` becomes the system value

#### Scenario: Delete several variables at once
- **WHEN** the user selects three user variables and presses Delete
- **THEN** three pending deletions are created and nothing is written before the change set is applied

### Requirement: Edit long and multiline values
The system SHALL display and edit values of up to 32,767 characters without truncation and SHALL preserve line
breaks and all other characters of multiline values exactly as stored.

#### Scenario: Long value round trip
- **WHEN** the user opens a 32,000-character value in the editor and closes it without changes
- **THEN** the full value was displayed and no pending change is created

#### Scenario: Multiline value
- **WHEN** a value contains line breaks
- **THEN** the list shows a single-line preview with a multiline indicator and the editor shows every line
- **AND** applying an unrelated change leaves this value's stored data byte-identical

### Requirement: Copy variable names and values
The system SHALL let the user copy a variable's name, raw value or expanded value to the clipboard with a single
command.

#### Scenario: Copy name
- **WHEN** the user selects `JAVA_HOME` and chooses Copy name
- **THEN** the clipboard contains exactly `JAVA_HOME`

#### Scenario: Copy raw and expanded value
- **WHEN** the user selects a definition with raw value `%USERPROFILE%\go` and chooses Copy value, then Copy expanded value
- **THEN** the clipboard first contains exactly `%USERPROFILE%\go` and then the expanded path

### Requirement: Refresh Windows environment information
The system SHALL reload all Windows scopes when the user requests a refresh (F5) and when Windows broadcasts an
environment change, keeping pending changes and marking a pending change as conflicting when the value it was
based on has changed.

#### Scenario: Manual refresh
- **WHEN** another program adds user variable `NEW_VAR` and the user presses F5
- **THEN** `NEW_VAR` appears in the list and existing pending changes remain pending

#### Scenario: Automatic refresh on broadcast
- **WHEN** another program changes a user variable and broadcasts WM_SETTINGCHANGE with "Environment"
- **THEN** the Windows view shows the new value without user action

#### Scenario: Pending change based on an outdated value
- **WHEN** the user has a pending edit of `FOO`, another program then changes `FOO`, and the view refreshes
- **THEN** the pending edit is marked conflicting and shows the externally changed value

### Requirement: Elevate only for system-scope changes
The system SHALL run without administrator privileges and SHALL request elevation through one UAC prompt per
apply only when the change set contains system-scope Windows operations and the application is not already
elevated; user-scope operations SHALL never trigger elevation.

#### Scenario: User-scope changes only
- **WHEN** the user applies a change set that contains only user-scope operations
- **THEN** no UAC prompt is shown and the changes are written

#### Scenario: System-scope changes
- **WHEN** the user applies a change set containing two system-scope operations and one user-scope operation
- **THEN** exactly one UAC prompt is shown and both system-scope operations are written by the elevated step

#### Scenario: UAC prompt cancelled
- **WHEN** the user cancels the UAC prompt
- **THEN** no system-scope value is written, user-scope operations of the same apply are rolled back, and the result reports that the apply was cancelled

#### Scenario: Elevation need shown in advance
- **WHEN** the application is not elevated
- **THEN** system-scope variables and pending system-scope operations are marked as requiring administrator permission before the user applies

#### Scenario: Application already elevated
- **WHEN** the application was started elevated and the user applies a system-scope change
- **THEN** the change is written without an additional UAC prompt

### Requirement: Broadcast environment changes
After Windows changes are written successfully, the system SHALL broadcast WM_SETTINGCHANGE with the parameter
"Environment" to all top-level windows using a timeout, so that unresponsive windows cannot block the apply and
the user interface stays responsive.

#### Scenario: Broadcast after apply
- **WHEN** an apply that changed Windows variables succeeds
- **THEN** WM_SETTINGCHANGE "Environment" is broadcast once
- **AND** a process started from Explorer afterwards sees the new values

#### Scenario: Unresponsive window
- **WHEN** a top-level window does not respond to the broadcast
- **THEN** the apply completes after the timeout and the user interface stays responsive during the broadcast

### Requirement: Report when Windows changes take effect
After applying, the system SHALL report each changed Windows variable as persisted and effective for processes
started afterwards, and SHALL state that running programs such as open terminals, IDEs and the application itself
keep their old values until restarted; for system-scope changes it SHALL add that Windows services see the change
only after a computer restart.

#### Scenario: User variable change
- **WHEN** the user applies a change to `JAVA_HOME`
- **THEN** the result report lists `JAVA_HOME` as persisted and effective for new processes, and states that open terminals and running applications must be restarted to see it

#### Scenario: System variable change
- **WHEN** the user applies a change to a system variable
- **THEN** the result report additionally states that Windows services see the change only after the computer is restarted
