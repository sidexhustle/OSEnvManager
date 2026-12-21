# Spec Delta

## Purpose

Discovers installed Java/JDK, Maven, Gradle, Node.js, Python and Go installations on Windows and in WSL and lets
users switch the active version through previewed changes, respecting runtime managers and project files and
never installing or removing software.

## ADDED Requirements

### Requirement: Supported runtimes and environments
The system SHALL provide runtime management for Java/JDK, Maven, Gradle, Node.js, Python and Go in the Windows
environment and in each loaded WSL distribution.

#### Scenario: Runtimes page
- **WHEN** the user opens the Runtimes page for Windows or for a loaded distribution
- **THEN** it lists the kinds Java/JDK, Maven, Gradle, Node.js, Python and Go with their discovered installations

### Requirement: Discover installations without executing programs
The system SHALL discover installations from well-known installation directories, `*_HOME` variables, PATH
entries, the PEP 514 Python registry keys on Windows, runtime-manager directories and user-registered
directories, and SHALL determine versions from metadata without executing any program.

#### Scenario: JDK with a release file
- **WHEN** `C:\Program Files\Eclipse Adoptium\jdk-17.0.10.7-hotspot` contains a `release` file with `JAVA_VERSION="17.0.10"`
- **THEN** a Java installation with version 17.0.10 and that directory is listed

#### Scenario: Python registered under PEP 514
- **WHEN** `HKCU\Software\Python\PythonCore\3.12\InstallPath` points to an existing Python installation
- **THEN** that installation is listed as Python 3.12

#### Scenario: Installations in WSL
- **WHEN** `Ubuntu` contains `/usr/lib/jvm/java-21-openjdk-amd64` and `~/.sdkman/candidates/java/17.0.10-tem`
- **THEN** both are listed as Java installations of `Ubuntu` with their versions

#### Scenario: No program is executed during discovery
- **WHEN** discovery runs
- **THEN** no runtime executable is started, and installations whose version cannot be read from metadata show "version unknown" with a Verify action

### Requirement: Register additional installation directories
The user SHALL be able to register additional installation directories per runtime kind and environment; a
directory SHALL be accepted only when it contains the kind's expected executable, and registrations SHALL be
persisted and removable.

#### Scenario: Register a valid directory
- **WHEN** the user registers `D:\sdks\jdk-11` for Java and it contains `bin\java.exe`
- **THEN** the installation is listed, including after the application is restarted

#### Scenario: Reject an invalid directory
- **WHEN** the user registers a directory without the expected executable
- **THEN** the registration is rejected with a message naming the missing executable

#### Scenario: Remove a registration
- **WHEN** the user removes a registered directory
- **THEN** it is no longer listed unless another discovery source finds it

### Requirement: Show the active installation
For each runtime kind the system SHALL show the active installation, which is the one whose executable resolves
first in the effective PATH, with its version, installation directory, executable path and selection mechanism
(home variable, PATH entry or runtime manager).

#### Scenario: Active Java
- **WHEN** `java.exe` resolves first to `C:\jdk-17\bin\java.exe` through the entry `%JAVA_HOME%\bin`
- **THEN** Java shows `C:\jdk-17` as active with its version, its executable and the selection "JAVA_HOME + PATH entry"

#### Scenario: Kind not on PATH
- **WHEN** no Go executable resolves through PATH
- **THEN** Go shows "not active" together with its discovered installations

### Requirement: Show which executables are used
The system SHALL show, for each runtime kind, which executable a new terminal would run for the kind's main
commands (`java`/`javac`, `mvn`, `gradle`, `node`/`npm`, `python`/`pip`, `go`) and the PATH entry it comes from.

#### Scenario: Maven command
- **WHEN** `mvn` resolves to `C:\tools\maven\bin\mvn.cmd` from user `Path` entry 3
- **THEN** the Maven section shows that file and "user Path entry 3"

### Requirement: Identify conflicting installations
The system SHALL flag a conflict when a kind's home variable points to a different installation than the
executable resolved from PATH, when several installations of the same kind are on PATH, or when a runtime
manager's selection is shadowed by another installation.

#### Scenario: JAVA_HOME and PATH disagree
- **WHEN** `JAVA_HOME` points to JDK 17 and `java` on PATH comes from JDK 8
- **THEN** Java shows a conflict naming both installations

#### Scenario: Manager selection shadowed
- **WHEN** nvm-windows selects Node.js 20 but an earlier PATH entry contains another `node.exe`
- **THEN** Node.js shows a conflict naming the shadowing entry

### Requirement: Plan switches as reviewable changes
Switching the active installation SHALL produce pending operations that set the kind's home variable where one is
used, place the installation's executable directory before other installations of that kind in the chosen scope,
and remove that scope's PATH entries of other installations of the kind; nothing SHALL be written before apply.

#### Scenario: Switch Java in the Windows user scope
- **WHEN** the user switches Java from `C:\jdk-8` to `C:\jdk-17` in the user scope
- **THEN** the review shows `JAVA_HOME` set to `C:\jdk-17`, `%JAVA_HOME%\bin` placed before other Java entries in the user `Path`, and `C:\jdk-8\bin` removed from the user `Path`

#### Scenario: Switch Java in WSL
- **WHEN** the user switches Java in `Ubuntu` to `/usr/lib/jvm/java-21-openjdk-amd64`
- **THEN** the review shows the edited `JAVA_HOME` definition or a managed-block assignment, and the `PATH` change, as file diffs

### Requirement: Warn about switches that would be shadowed
When a PATH entry outside the chosen scope would still provide the kind's executable first, such as a system
`Path` entry during a user-scope switch, the system SHALL show the shadowing entry in the plan and offer to
include the system-scope change (requiring elevation) or to continue with a warning.

#### Scenario: Shadowed by a system entry
- **WHEN** the system `Path` contains `C:\Program Files\Common Files\Oracle\Java\javapath` and the user switches Java in the user scope
- **THEN** the plan names that entry as shadowing the switch and offers to remove it in the system scope

### Requirement: Delegate switching to runtime managers
When a runtime kind is controlled by a detected runtime manager (nvm-windows, pyenv-win, SDKMAN!, nvm, pyenv or
fnm), the system SHALL switch through that manager's persistent default setting instead of editing the home
variable or PATH, SHALL offer only versions installed in the manager, and SHALL show the action in the review.

#### Scenario: SDKMAN! default
- **WHEN** Java in `Ubuntu` is managed by SDKMAN! and the user selects `17.0.10-tem`
- **THEN** the review shows SDKMAN!'s default for Java changing to `17.0.10-tem` and no direct `JAVA_HOME` or `PATH` edit

#### Scenario: nvm-windows
- **WHEN** Node.js on Windows is managed by nvm-windows with versions 18.19.0 and 20.11.0 installed
- **THEN** only these versions are offered, and switching changes nvm-windows' active version

#### Scenario: Version not installed in the manager
- **WHEN** a manager lists no installed version 22
- **THEN** version 22 is not offered

### Requirement: Guide when delegation is not safe
For detected runtime managers whose switching could download software or would modify project files, such as
Volta or asdf, the system SHALL show the manager and the command the user can run, and SHALL disable its own
switch action for that kind with this reason.

#### Scenario: Volta
- **WHEN** Node.js is managed by Volta
- **THEN** the switch action is disabled with the reason, and the Volta command to switch is shown for the user to run

### Requirement: Never modify project files
The system SHALL never create, modify or delete project version files, including `.nvmrc`, `.node-version`,
`.java-version`, `.python-version`, `.tool-versions`, `.sdkmanrc` and the `engines` or `volta` fields of
`package.json`.

#### Scenario: Project files after a switch
- **WHEN** the user switches runtimes while project directories contain such files
- **THEN** every such file is byte-identical afterwards

### Requirement: Never download or install runtimes
The system SHALL not download, install, update or uninstall runtimes and SHALL not run runtime-manager commands
that do so.

#### Scenario: Only installed versions
- **WHEN** the user opens the switch dialog
- **THEN** only installations already present on the machine are offered and the application opens no network connection

### Requirement: Verify the effective version after switching
After a runtime switch is applied, the system SHALL run the resolved executable with its version option in an
environment built from the new persistent configuration, with a timeout, and SHALL show the output and whether
the version matches the selection; the user SHALL be able to repeat the verification.

#### Scenario: Verification matches
- **WHEN** Java was switched to 17.0.10 and verification runs `java -version`
- **THEN** the output is shown and the switch is reported as verified

#### Scenario: Verification does not match
- **WHEN** the resolved `java` still reports version 1.8
- **THEN** the switch is reported as not effective, naming the executable that was run and the PATH entry it came from

#### Scenario: Executable fails or hangs
- **WHEN** the executable exits with an error or does not finish within 30 seconds
- **THEN** it is terminated and the verification is reported as failed without affecting the applied change

### Requirement: Restore the previous runtime configuration
The system SHALL remember the configuration active before each runtime switch and offer Restore previous, which
creates pending operations returning the home variable, PATH entries and runtime-manager default to their
previous state.

#### Scenario: Restore previous Java
- **WHEN** the user switched Java from 8 to 17 and chooses Restore previous
- **THEN** the review shows the operations that set `JAVA_HOME` and the PATH entries back to JDK 8
