# Spec Delta

## Purpose

Lets users compare two environment configurations, taken from Windows scopes, WSL distributions, saved profiles or
backups, and clearly see missing, different, duplicate and overridden values as well as PATH and runtime version
differences.

## ADDED Requirements

### Requirement: Choose what to compare
The system SHALL let the user compare two sides, each being the Windows user scope, the Windows system scope, the
Windows effective environment, a loaded WSL distribution, a saved profile or a backup, and SHALL offer the common
pairs directly.

#### Scenario: Windows user and system
- **WHEN** the user compares the Windows user scope with the Windows system scope
- **THEN** the result lists the variables of both scopes side by side

#### Scenario: Windows and WSL
- **WHEN** the user compares Windows with `Ubuntu`
- **THEN** the result compares the Windows effective environment with the effective environment of `Ubuntu`

#### Scenario: Two distributions
- **WHEN** the user compares `Ubuntu` with `Debian`
- **THEN** the result compares the effective environments of both distributions

#### Scenario: Current configuration and a profile
- **WHEN** the user compares the current configuration with profile "Java 17 Company"
- **THEN** the result compares each setting of the profile with the current configuration of its target

#### Scenario: Current configuration and a backup
- **WHEN** the user compares the current configuration with a backup
- **THEN** the result compares each scope contained in the backup with its current state

#### Scenario: Two profiles
- **WHEN** the user compares profile "Java 8 Legacy" with profile "Java 17 Company"
- **THEN** the result compares the settings of the two profiles

#### Scenario: Stopped distribution
- **WHEN** the user selects a stopped distribution as a side
- **THEN** the distribution is not started until the user explicitly loads it from the comparison page

### Requirement: Highlight missing variables
The comparison SHALL list variables present on only one side as missing on the other side; names SHALL be matched
case-insensitively when either side is Windows and case-sensitively otherwise.

#### Scenario: Variable on one side only
- **WHEN** `GOPATH` exists in `Ubuntu` but not on Windows
- **THEN** `GOPATH` is shown as missing on the Windows side

#### Scenario: Case rules
- **WHEN** Windows has `Path` and `Ubuntu` has `PATH`
- **THEN** the two are compared as the same variable

### Requirement: Highlight different values
The comparison SHALL list variables present on both sides with different values, showing the raw and expanded
value of each side, and SHALL indicate differing sensitive values without revealing them.

#### Scenario: Different values
- **WHEN** `MAVEN_OPTS` is `-Xmx1g` on one side and `-Xmx4g` on the other
- **THEN** `MAVEN_OPTS` is highlighted as different with both values

#### Scenario: Sensitive values
- **WHEN** `API_TOKEN` differs between the sides
- **THEN** it is highlighted as different while both values stay masked

### Requirement: Highlight duplicate definitions
The comparison SHALL mark variables that have more than one definition on a side, such as several assignments in a
distribution's start-up files or both a user and a system definition, as duplicate definitions.

#### Scenario: Several WSL definitions
- **WHEN** `EDITOR` is assigned in `~/.profile` and in `~/.bashrc` of `Ubuntu`
- **THEN** `EDITOR` is marked as having duplicate definitions on the `Ubuntu` side

### Requirement: Highlight overridden values
The comparison SHALL mark values that are overridden on a side, such as a system value overridden by a user value
or a WSL definition overridden by a later one, and SHALL compare the effective values.

#### Scenario: User overrides system
- **WHEN** the Windows side has `TEMP` in both scopes
- **THEN** the system value is shown as overridden and the user value is compared with the other side

### Requirement: Compare PATH entry by entry
The comparison SHALL compare PATH entry by entry, showing entries present on only one side and order differences,
and when comparing Windows with WSL SHALL display Windows entries in their WSL form and WSL entries under `/mnt/`
in their Windows form, for display only.

#### Scenario: Entries on one side only
- **WHEN** the left PATH contains `C:\tools` and the right PATH does not
- **THEN** `C:\tools` is shown as missing on the right side

#### Scenario: Order difference
- **WHEN** both sides contain the same two entries in opposite order
- **THEN** the entries are shown as present on both sides with an order difference

#### Scenario: Path translation
- **WHEN** Windows PATH contains `C:\tools` and the `Ubuntu` PATH contains `/mnt/c/tools`
- **THEN** the two entries are shown as the same directory, with `C:\tools` also displayed as `/mnt/c/tools`

### Requirement: Compare runtime versions
The comparison SHALL show, for each runtime kind, the active version on each side, or the selected version for a
profile, and SHALL highlight differences.

#### Scenario: Different Java versions
- **WHEN** Java 17 is active on Windows and Java 21 in `Ubuntu`
- **THEN** the runtime section highlights Java with 17 and 21

### Requirement: Filter comparison results
The user SHALL be able to show only differences, and the comparison SHALL apply the variable-list presets, using
Configurable by default.

#### Scenario: Differences only
- **WHEN** the user enables Differences only
- **THEN** variables, PATH entries and runtimes that are equal on both sides are hidden

#### Scenario: Preset
- **WHEN** the user selects the All preset in the comparison
- **THEN** generated and runtime-only variables are included in the comparison

### Requirement: Comparison is read-only
Comparing SHALL never change configuration and SHALL create no pending operation.

#### Scenario: After comparing
- **WHEN** the user runs several comparisons
- **THEN** the pending change set and all configuration are unchanged
