# Spec Delta

## Purpose

Lets users export selected environment configurations, profiles and backups to a portable, versioned JSON file and
import such files as reviewable changes, with sensitive values protected and invalid files rejected with clear
errors.

## ADDED Requirements

### Requirement: Export selected configuration
The user SHALL be able to export selected scopes (Windows user, Windows system, scopes of loaded WSL distributions)
or selected variables within them to a file, including raw values, Windows value types and PATH entries.

#### Scenario: Export the Windows user scope
- **WHEN** the user exports the Windows user scope
- **THEN** the file contains every user variable with its raw value and value type, except omitted sensitive values

#### Scenario: Export selected variables
- **WHEN** the user selects `JAVA_HOME`, `MAVEN_HOME` and `Path` and exports the selection
- **THEN** the file contains exactly these three variables

### Requirement: Use a portable, versioned format
Exported files SHALL be UTF-8 JSON documents with a format identifier, a schema version, the application version,
the export time and the document kind (configuration, profiles or backup), and SHALL not depend on DPAPI or any
other protection bound to one machine or account.

#### Scenario: Readable file
- **WHEN** the user opens an exported file in a text editor
- **THEN** it is JSON containing the format identifier `osenvmanager-export`, `schemaVersion` 1 and the document kind

#### Scenario: Another machine
- **WHEN** a file exported on one machine is imported by another Windows account on another machine
- **THEN** all non-sensitive values import correctly, and encrypted sensitive values import with the passphrase

### Requirement: Protect sensitive values in exported files
Exported files SHALL contain sensitive values only in passphrase-encrypted form and SHALL otherwise mark them as
omitted.

#### Scenario: Default export
- **WHEN** the selection contains `GITHUB_TOKEN` and the user keeps the default option
- **THEN** the file marks `GITHUB_TOKEN` as omitted and contains no part of its value

### Requirement: Import configuration as reviewable changes
Importing a configuration file SHALL show its contents, let the user select scopes and variables and the target
environment for each exported environment, and turn the selection into pending operations shown in the review;
nothing SHALL be written before the user applies.

#### Scenario: Import into the review
- **WHEN** the user imports a file with 10 Windows user variables and selects 4 of them
- **THEN** the review shows operations for exactly these 4 variables and the registry is unchanged until Apply

#### Scenario: Different target distribution
- **WHEN** a file exported from `Ubuntu` is imported into `Debian`
- **THEN** the review shows the operations for the start-up files of `Debian`

#### Scenario: Paths missing on this machine
- **WHEN** an imported PATH entry points to a directory that does not exist on this machine
- **THEN** the review flags the entry as pointing to a missing directory

### Requirement: Merge or replace on import
The user SHALL choose between merge, which only sets the imported variables, and replace, which additionally
deletes the variables of the target scope that are absent from the file; with replace, every deletion SHALL be
listed in the review.

#### Scenario: Merge
- **WHEN** the target scope has `OTHER` and the file does not contain it, and the user imports with merge
- **THEN** no operation affects `OTHER`

#### Scenario: Replace
- **WHEN** the same import uses replace
- **THEN** the review lists the deletion of `OTHER`

### Requirement: Import profiles and backups
Files of kind profiles SHALL be imported as profiles and files of kind backup SHALL be offered for comparison and
restore through the review, using the same validation as configuration files.

#### Scenario: Profiles file
- **WHEN** the user imports a file of kind profiles
- **THEN** the contained profiles are added to the profile list after name-collision handling and no configuration is changed

### Requirement: Reject invalid files
The system SHALL reject files that are not valid JSON, larger than 10 MB, of an unknown format, of a newer
unsupported schema version, missing required fields, or containing invalid names or values, with an error naming
the file, the problem and its location, and SHALL create no pending operation.

#### Scenario: Malformed JSON
- **WHEN** the user imports a file with a syntax error on line 12
- **THEN** the import is rejected with a message naming the file, the syntax error and line 12

#### Scenario: Newer schema version
- **WHEN** the file has `schemaVersion` 2 and the application supports only version 1
- **THEN** the import is rejected with a message that the file was created by a newer version

#### Scenario: Invalid variable name
- **WHEN** the file contains a Windows variable named `A=B`
- **THEN** the import is rejected with a message naming the variable and its JSON path, and nothing is imported
