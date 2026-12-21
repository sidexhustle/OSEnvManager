# Spec Delta

## Purpose

Analyses Windows and WSL environments for broken, duplicate, conflicting, obsolete or not-yet-effective
configuration and explains every finding with a suggested resolution, never changing configuration without
explicit user action.

## ADDED Requirements

### Requirement: Analyse loaded environments
The system SHALL analyse the Windows environment and every loaded WSL distribution when the user opens or reruns
diagnostics and after each refresh, without starting stopped distributions and without changing any
configuration.

#### Scenario: Diagnostics overview
- **WHEN** the user opens Diagnostics
- **THEN** findings are listed per environment with counts by severity

#### Scenario: Stopped distribution
- **WHEN** `Ubuntu` is stopped and not loaded
- **THEN** `Ubuntu` is not started and the overview states that it was not analysed

### Requirement: Explain every finding
Each finding SHALL state what was detected, why it may be a problem, the affected environment, scope and variable
or entry, a suggested resolution, the potential impact of that resolution, and a severity of error, warning or
information.

#### Scenario: Finding details
- **WHEN** the user opens a finding about a missing PATH directory
- **THEN** the details show the entry, the environment and scope, why it matters, the suggestion to remove or correct it, the impact of removing it, and the severity

### Requirement: Report broken, duplicate and empty PATH entries
The system SHALL report PATH entries that point to missing directories, duplicate entries and empty entries in the
Windows user, system and effective PATH and in each loaded WSL PATH.

#### Scenario: Broken entry
- **WHEN** the user `Path` contains `C:\old\jdk-8\bin`, which does not exist
- **THEN** a warning reports the missing directory

#### Scenario: Duplicate entry
- **WHEN** the effective `Path` contains `C:\tools` in the system and in the user `Path`
- **THEN** an information finding reports the duplicate and names both positions

#### Scenario: Empty entry
- **WHEN** a WSL `PATH` contains an empty entry
- **THEN** a warning reports it and explains that the current directory will be searched

### Requirement: Report unresolved references
The system SHALL report variable values and PATH entries that reference undefined variables, naming the undefined
variable.

#### Scenario: Undefined reference
- **WHEN** `MAVEN_HOME` is `%TOOLS_ROOT%\maven` and `TOOLS_ROOT` is not defined
- **THEN** a warning reports that `MAVEN_HOME` references the undefined variable `TOOLS_ROOT`

### Requirement: Report circular references
The system SHALL report circular references between variables, naming every variable in the cycle.

#### Scenario: Two-variable cycle
- **WHEN** `A` is `%B%\x` and `B` is `%A%\y`
- **THEN** an error reports the cycle `A → B → A`

### Requirement: Report conflicting definitions
The system SHALL report variables with conflicting definitions: different values in the Windows user and system
scope, or several definitions with different values in a distribution's start-up files.

#### Scenario: WSL definitions disagree
- **WHEN** `~/.profile` sets `EDITOR=vim` and `~/.bashrc` sets `EDITOR=nano`
- **THEN** a finding reports both definitions and which one is effective

### Requirement: Report empty values
The system SHALL report variables whose value is empty or contains only whitespace.

#### Scenario: Empty variable
- **WHEN** user variable `HTTP_PROXY` has an empty value
- **THEN** an information finding reports the empty value

### Requirement: Report same-named executables
The system SHALL report executables with the same name in several PATH entries, naming the entry that wins and the
shadowed ones.

#### Scenario: Python shadowed by an App Execution Alias
- **WHEN** `python.exe` exists in `%LOCALAPPDATA%\Microsoft\WindowsApps` before the real Python installation in the effective `Path`
- **THEN** a warning reports that the App Execution Alias wins and the real Python is shadowed

### Requirement: Report runtime version conflicts
The system SHALL report runtime version conflicts, such as a home variable pointing to a different installation
than the executable on PATH, or related commands of one runtime (for example `java` and `javac`) resolving to
different installations.

#### Scenario: JAVA_HOME and java disagree
- **WHEN** `JAVA_HOME` points to JDK 17 and `java` resolves to JDK 8
- **THEN** a warning reports the conflict naming both installations

#### Scenario: java and javac from different installations
- **WHEN** `java` resolves to a JRE and `javac` to a JDK of another version
- **THEN** a warning reports that the two commands come from different installations

### Requirement: Report unexpected overrides
The system SHALL report unexpected overrides: a user variable hiding a different system value, a system `Path`
entry shadowing an executable provided by a user `Path` entry, and a command in WSL that resolves to a Windows
executable through WSL interop.

#### Scenario: System entry shadows user entry
- **WHEN** the system `Path` provides `java.exe` and the user `Path` provides another `java.exe`
- **THEN** a finding explains that the system entry wins although the user entry was probably intended

#### Scenario: Windows executable used inside WSL
- **WHEN** `node` in `Ubuntu` resolves to `/mnt/c/Program Files/nodejs/node.exe`
- **THEN** a warning reports that a Windows executable is used inside WSL

### Requirement: Report potentially obsolete entries
The system SHALL report potentially obsolete configuration, such as `*_HOME` and other path-valued variables or
PATH entries pointing to missing directories, labelled "potentially obsolete" without claiming that they are
unused.

#### Scenario: Obsolete home variable
- **WHEN** `MAVEN_HOME` points to `C:\apache-maven-3.6.0`, which does not exist
- **THEN** a finding labels `MAVEN_HOME` as potentially obsolete and suggests updating or removing it

### Requirement: Report changes not yet in effect
The system SHALL report Windows variables whose value inherited by the application differs from the effective
value, and WSL definitions that have no effect because a later definition overrides them or because the login
shell does not read their file.

#### Scenario: Windows change not yet in effect
- **WHEN** `JAVA_HOME` was changed after the application and other programs were started
- **THEN** an information finding states that already running programs still use the old value and must be restarted

#### Scenario: File not read by the login shell
- **WHEN** `~/.profile` defines `GOPATH` and `~/.bash_profile` exists without sourcing `~/.profile`
- **THEN** a warning reports that the definition in `~/.profile` has no effect for bash login shells

### Requirement: Offer fix proposals on request
For findings with an automatic resolution, the system SHALL offer a fix proposal that becomes pending operations
only when the user explicitly chooses it, shown in the review like any other change.

#### Scenario: Remove duplicates
- **WHEN** the user chooses Fix on the duplicate-entry finding
- **THEN** the removal of the later duplicate becomes a pending operation and nothing is written before Apply

#### Scenario: Several fixes
- **WHEN** the user selects several findings and chooses Fix selected
- **THEN** each proposal becomes pending operations, and findings without an automatic resolution are listed as not fixable

### Requirement: Never change configuration automatically
Diagnostics SHALL never change configuration and SHALL never create pending operations without an explicit user
action.

#### Scenario: Running diagnostics
- **WHEN** diagnostics run after start-up or a refresh
- **THEN** the pending change set and all configuration are unchanged

### Requirement: Navigate, filter and ignore findings
The user SHALL be able to filter findings by severity and environment, navigate from a finding to the affected
variable or PATH entry, and ignore a finding, which hides it but keeps it listed under Ignored and persists across
restarts.

#### Scenario: Go to the affected entry
- **WHEN** the user chooses Go to on a finding
- **THEN** the PATH editor or variable list opens with the affected item selected

#### Scenario: Ignore a finding
- **WHEN** the user ignores the empty-value finding for `HTTP_PROXY`
- **THEN** it disappears from the active list, appears under Ignored, and stays ignored after a restart

### Requirement: Diagnose pending changes
The review SHALL show findings that the pending change set would introduce, such as a new PATH entry pointing to a
missing directory, before the user applies it.

#### Scenario: New broken entry in the review
- **WHEN** the user adds a PATH entry to a directory that does not exist and opens the review
- **THEN** the review shows a warning that the new entry points to a missing directory
