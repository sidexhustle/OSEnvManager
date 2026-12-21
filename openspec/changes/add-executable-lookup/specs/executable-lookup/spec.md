# Spec Delta

## Purpose

Lets users enter a command name and see which executable Windows or a WSL distribution will run, together with all
other matches in priority order, their PATH entries, versions and conflicts, for the current configuration and
after pending changes.

## ADDED Requirements

### Requirement: Resolve commands on Windows
The system SHALL resolve a command name for Windows by searching the effective PATH in order and, for names without
an extension, trying each `PATHEXT` extension in order within each directory, and SHALL show the executable that
a new Command Prompt would run, noting that the current directory is not considered.

#### Scenario: Resolve java
- **WHEN** the user looks up `java` and `C:\jdk-17\bin` is the first PATH entry containing `java.exe`
- **THEN** the effective executable is `C:\jdk-17\bin\java.exe`

#### Scenario: PATHEXT order
- **WHEN** `C:\maven\bin` contains `mvn` and `mvn.cmd` and the user looks up `mvn`
- **THEN** the effective executable is `C:\maven\bin\mvn.cmd`

#### Scenario: Name with extension
- **WHEN** the user looks up `java.exe`
- **THEN** only files named exactly `java.exe` are matched

### Requirement: Identify App Execution Aliases
The system SHALL identify matches that are App Execution Aliases in `%LOCALAPPDATA%\Microsoft\WindowsApps`, label
them as such and show the application they open when it can be read from the alias.

#### Scenario: Python alias
- **WHEN** `python.exe` in `%LOCALAPPDATA%\Microsoft\WindowsApps` is an App Execution Alias
- **THEN** the match is labelled "App Execution Alias" together with the application it opens

### Requirement: Resolve commands in WSL
The system SHALL resolve a command name for a loaded WSL distribution with the semantics of `command -v` in the
default user's login interactive shell, reporting aliases, functions and builtins as such, and showing the
symbolic link chain of executable matches.

#### Scenario: Executable through alternatives
- **WHEN** the user looks up `java` in `Ubuntu` and `/usr/bin/java` links via `/etc/alternatives/java` to `/usr/lib/jvm/java-21-openjdk-amd64/bin/java`
- **THEN** the effective match is `/usr/bin/java` with the full link chain to the final file

#### Scenario: Alias and builtin
- **WHEN** the user looks up `ll`, defined as an alias, and `cd`
- **THEN** `ll` is reported as an alias with its definition and `cd` as a shell builtin

### Requirement: List all matches in priority order
The system SHALL list every matching executable in priority order with its full path, the PATH entry and position
it comes from, and that entry's scope or origin, marking the effective match.

#### Scenario: Two installations
- **WHEN** `java.exe` exists in the second system `Path` entry and in the first user `Path` entry
- **THEN** the list shows the system match first as effective and the user match second as shadowed, each with entry, position and scope

### Requirement: Show versions
The system SHALL show a version for each match when it can be determined without running the program, from the
Windows file version resource or runtime metadata, and SHALL offer an explicit Run --version action that runs the
program with a timeout and shows its output.

#### Scenario: Version from metadata
- **WHEN** a matching `java.exe` belongs to a JDK whose `release` file states 17.0.10
- **THEN** the match shows version 17.0.10 without running the program

#### Scenario: Explicit run
- **WHEN** the user chooses Run --version on the `node` match
- **THEN** the program is run with its version option and the output is shown, or a timeout error after 10 seconds

#### Scenario: No implicit execution
- **WHEN** the user performs a lookup
- **THEN** no matched program is executed unless Run --version is chosen

### Requirement: Flag conflicts
The system SHALL flag a conflict when matches of a command have different versions or belong to different
installations of the same runtime, explaining which one wins and why.

#### Scenario: Different Python versions
- **WHEN** `python` matches Python 3.12 first and Python 3.9 later
- **THEN** a conflict is shown explaining that 3.12 wins because its PATH entry comes first

### Requirement: Compare Windows and WSL resolution
The system SHALL show the resolution of a command in Windows and in a chosen loaded distribution side by side and
SHALL highlight when the distribution resolves the command to a Windows executable through interop.

#### Scenario: Side-by-side lookup
- **WHEN** the user looks up `git` with Windows and `Ubuntu` selected
- **THEN** both resolutions are shown side by side with their versions

#### Scenario: Interop resolution
- **WHEN** `npm` in `Ubuntu` resolves to `/mnt/c/Program Files/nodejs/npm`
- **THEN** the WSL result is highlighted as a Windows executable used through interop

### Requirement: Compare current and pending resolution
When changes are pending, the system SHALL show the resolution under the current configuration and under the
configuration after applying the pending changes, highlighting differences.

#### Scenario: Pending Java switch
- **WHEN** a pending change moves `%JAVA_HOME%\bin` before `C:\jdk-8\bin`
- **THEN** the lookup of `java` shows `C:\jdk-8\bin\java.exe` now and `C:\jdk-17\bin\java.exe` after the pending changes

### Requirement: Suggest common commands and report misses
The lookup SHALL suggest common commands (`java`, `javac`, `mvn`, `gradle`, `python`, `pip`, `node`, `npm`,
`go`, `git`) and SHALL report a command that is not found together with the number of PATH entries searched.

#### Scenario: Suggestions
- **WHEN** the user focuses the empty lookup field
- **THEN** the common commands are offered as suggestions

#### Scenario: Not found
- **WHEN** the user looks up `kubectl` and no entry contains it
- **THEN** the result states that `kubectl` was not found in the 24 PATH entries searched
