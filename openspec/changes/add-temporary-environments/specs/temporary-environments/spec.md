# Spec Delta

## Purpose

Lets users launch terminals or applications with a profile's environment applied only to the launched process,
without modifying any persistent configuration.

## ADDED Requirements

### Requirement: Launch Windows terminals with a profile
The user SHALL be able to launch Command Prompt, Windows PowerShell and, when `pwsh.exe` is installed,
PowerShell 7 with a profile's environment applied on top of the current effective user environment, in a chosen
working directory.

#### Scenario: Command Prompt with a profile
- **WHEN** the user launches Command Prompt with profile "Java 8 Legacy", which sets `JAVA_HOME` to `C:\jdk-8`
- **THEN** `echo %JAVA_HOME%` in the new window prints `C:\jdk-8` while the persistent `JAVA_HOME` is unchanged

#### Scenario: PowerShell 7 availability
- **WHEN** `pwsh.exe` is not installed
- **THEN** PowerShell 7 is not offered, and Command Prompt and Windows PowerShell are offered

#### Scenario: Working directory
- **WHEN** the user chooses `D:\projects\legacy` as working directory
- **THEN** the terminal starts in `D:\projects\legacy`

### Requirement: Launch a WSL shell with a profile
The user SHALL be able to launch an interactive login shell of a chosen WSL distribution in which the profile's
variables are set for that session and take precedence over values set by the shell start-up files.

#### Scenario: Profile value wins over start-up files
- **WHEN** `~/.profile` exports `JAVA_HOME=/usr/lib/jvm/java-21` and the profile sets `JAVA_HOME=/usr/lib/jvm/java-17`
- **THEN** `echo $JAVA_HOME` in the launched shell prints `/usr/lib/jvm/java-17`

#### Scenario: Launching a stopped distribution
- **WHEN** the user launches a shell of a stopped distribution
- **THEN** the dialog states that the launch starts the distribution and the shell starts after confirmation

### Requirement: Launch an application with a profile
The user SHALL be able to launch a chosen Windows executable with a profile's environment, optional arguments and
a working directory, and the system SHALL remember recently launched applications per profile.

#### Scenario: Launch an IDE
- **WHEN** the user launches `idea64.exe` with profile "Java 17 Company"
- **THEN** the IDE process has `JAVA_HOME` from the profile in its environment

#### Scenario: Recent applications
- **WHEN** the user opens Launch with profile again for "Java 17 Company"
- **THEN** `idea64.exe` is offered in the recent applications list

### Requirement: Apply all profile settings to the launched environment
The launched environment SHALL contain the profile's variable sets and unsets, its PATH operations applied to the
session PATH, and its runtime selections applied by setting the home variable and placing the installation's
executable directory first in PATH, without changing any runtime-manager default.

#### Scenario: Runtime selection
- **WHEN** the profile selects Java 8 and the persistent configuration uses Java 17
- **THEN** `java -version` in the launched terminal reports Java 8, and a terminal started normally still reports Java 17

#### Scenario: Unset variable
- **WHEN** the profile unsets `JAVA_TOOL_OPTIONS`
- **THEN** the variable does not exist in the launched process

### Requirement: Mark temporary sessions
The launched environment SHALL contain `OSENVMANAGER_PROFILE` with the profile name so that users and scripts can
recognise a temporary session.

#### Scenario: Session marker
- **WHEN** the user launches a terminal with profile "Java 8 Legacy"
- **THEN** `OSENVMANAGER_PROFILE` in that terminal is `Java 8 Legacy`

### Requirement: Never modify persistent configuration when launching
Launching with a profile SHALL not change any registry value, WSL start-up file, runtime-manager setting or other
persistent configuration, and SHALL create no backup and no pending change.

#### Scenario: Configuration unchanged
- **WHEN** the user launches three sessions with different profiles
- **THEN** the Windows Environment keys, the WSL start-up files and the pending change set are unchanged

### Requirement: Pass values only through the process environment
Profile values SHALL reach launched processes only through the process environment, for WSL through
`WSLENV`-forwarded variables, and SHALL never appear in command-line arguments or in temporary files.

#### Scenario: Windows command line
- **WHEN** a terminal is launched with a profile containing `API_TOKEN`
- **THEN** the command line of the launched process does not contain the token value

#### Scenario: WSL command line
- **WHEN** a WSL shell is launched with a profile
- **THEN** neither the `wsl.exe` command line nor the command lines of processes inside the distribution contain profile values

### Requirement: Keep launched sessions independent
Launched processes SHALL run independently of the application: the application SHALL keep no helper process or
handle for them, and closing the application SHALL not close them.

#### Scenario: Close the application
- **WHEN** the user closes the application while a launched terminal is open
- **THEN** the terminal stays open and no process of the application remains

### Requirement: Report launch failures
When a launch fails, the system SHALL show the reason, such as executable not found, access denied or distribution
unavailable, and SHALL not retry automatically.

#### Scenario: Executable missing
- **WHEN** the remembered application no longer exists
- **THEN** the launch fails with the message that the executable was not found and offers to remove it from the recent list
