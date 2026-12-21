# OS Environment Manager — Product Brief (Product Owner requirements)

> Source of truth for product intent. Written by the Product Owner on 2026-12-21.
> Specifications derived from this brief live in `openspec/`. Do not silently drop or
> reduce any requirement listed here; record deviations in `docs/known-limitations.md`.

## 1. Product Overview

Build a lightweight, standalone Windows 11 desktop application called OS Environment Manager.

The application provides a unified graphical interface for managing environment variables, PATH entries and
development environments across Windows and WSL.

The target users are software developers who frequently work with multiple development environments, programming
languages, runtime versions and WSL distributions.

The application should simplify everyday environment management while minimizing unnecessary information,
repetitive operations and configuration mistakes.

## 2. Target Platform

- Windows 11 x64 only.
- Windows environment variables.
- WSL environment variables.
- Multiple installed WSL distributions.
- Full Windows functionality when WSL is unavailable.
- No requirement to support older Windows versions.
- No requirement to support standalone Linux or macOS.

## 3. Functional Requirements

### 3.1 Environment Variable Management

Users should be able to:

- View environment variables.
- Create, edit and delete variables.
- Search by variable name and value.
- Sort and filter variables.
- Copy variable names and values.
- View variable scope and configuration source.
- View original and expanded values.
- Identify conflicting and overridden variables.
- Identify effective runtime values.
- Manage long and multiline values.
- Refresh environment information.
- Modify multiple variables before applying changes.
- Preview pending changes.
- Discard pending changes.

### 3.2 Windows and WSL Management

Users should be able to manage:

- Windows user environment variables.
- Windows system environment variables.
- Individual WSL distributions.
- Persistent environment variables.
- Relevant runtime environment information.

Users should be able to switch conveniently between Windows and WSL environments.

The application should clearly distinguish between configuration definitions, effective values, temporary values
and inherited values.

Stopped WSL distributions should remain stopped unless the user initiates an operation requiring them.

### 3.3 Smart Variable Filtering

The default view should focus on meaningful, actionable and configurable environment variables.

Users should not be overwhelmed by system-generated variables, temporary runtime information or variables that
cannot be meaningfully managed.

Examples of variables that should normally be visible: JAVA_HOME, MAVEN_HOME, M2_HOME, GRADLE_HOME, GOPATH, GOROOT,
ANDROID_HOME, ANDROID_SDK_ROOT, PYTHONPATH, NODE_OPTIONS, NVM_HOME, NVM_SYMLINK, SPRING_PROFILES_ACTIVE, PATH,
custom user-defined variables, application-specific configurable variables.

Examples of variables that should normally be hidden when automatically generated: NUMBER_OF_PROCESSORS,
PROCESSOR_IDENTIFIER, PROCESSOR_ARCHITECTURE, SESSIONNAME, LOGONSERVER, COMPUTERNAME, USERNAME, USERDOMAIN, PWD,
OLDPWD, SHLVL, TERM, WSL_INTEROP, WSL_DISTRO_NAME.

Users should be able to:

- Show all variables.
- Show configurable variables only.
- Show user-defined variables.
- Show system variables.
- Show runtime-only variables.
- Show read-only variables.
- Show conflicting variables.
- Manually hide and unhide variables.
- Understand why a variable is hidden or read-only.

Filtering preferences should persist between sessions.

Unknown or potentially unused variables must never be automatically deleted.

### 3.4 PATH Management

Users should be able to:

- View individual PATH entries separately.
- Add, edit and remove entries.
- Reorder entries using drag and drop.
- Move entries up and down.
- Search and filter entries.
- Select and modify multiple entries.
- Browse and select directories.
- Open directories in File Explorer.
- Copy individual paths.
- View expanded paths.
- Identify duplicate entries.
- Identify missing directories.
- Identify empty entries.
- Identify conflicting executable locations.
- Understand executable resolution priority.
- Preview PATH changes before applying them.

Windows and WSL PATH formats should be supported independently.

Existing variable references and valid configuration semantics must be preserved.

### 3.5 Installed Runtime Management

Users should be able to manage and switch between already installed development runtimes.

Expected runtime support: Java/JDK, Maven, Gradle, Node.js, Python, Go.

Users should be able to:

- Discover installed runtime versions.
- View currently active versions.
- View installation directories.
- View executable locations.
- Register additional installation directories manually.
- Switch active runtime versions where supported.
- Identify conflicting installations.
- Understand which executable will actually be used.
- Verify the effective version after switching.
- Restore previous runtime configurations.

Existing runtime managers and project-specific configurations must be respected.

Downloading, installing and uninstalling runtimes are outside the scope of this application.

### 3.6 Environment Profiles

Users should be able to create reusable environment profiles.

Example profiles: Java 8 Legacy, Java 17 Company, Java 25 Personal, Python Development, Local Testing.

A profile may contain: environment variables, PATH modifications, runtime selections, target environment,
target WSL distribution.

Users should be able to: create, edit, duplicate, delete, apply, preview, import and export profiles; restore
previous configurations; switch between profiles conveniently.

Support both persistent and temporary profiles.

Temporary profiles should allow users to launch applications or terminals with specific environment settings
without modifying persistent system configurations.

### 3.7 Environment Comparison

Users should be able to compare: Windows user and system variables; Windows and WSL environments; different WSL
distributions; current configurations and saved profiles; current configurations and previous backups; two saved
profiles.

Comparisons should clearly highlight: missing variables, different values, duplicate definitions, overridden values,
PATH differences, runtime version differences.

### 3.8 Backup and Restore

Users should be able to: create manual backups; automatically preserve configurations before persistent changes;
view backup history; compare backups with current configurations; restore complete configurations; restore selected
variables or PATH entries; import and export configurations; configure backup retention; recover from failed
configuration changes.

Backups should remain local and private by default. Sensitive information must be protected.

### 3.9 Environment Diagnostics

The application should help users identify: broken PATH entries, duplicate PATH entries, empty PATH entries,
unresolved variable references, circular variable references, conflicting variable definitions, empty variable
values, multiple executables with identical names, runtime version conflicts, unexpected variable overrides,
potentially obsolete configuration entries, configuration changes that have not taken effect.

Each diagnostic should clearly communicate: what was detected, why it may be a problem, which environment is
affected, suggested resolution, potential impact of the resolution.

Diagnostics must never automatically change configurations without explicit user action.

### 3.10 Executable Lookup

Users should be able to enter a command or executable name and determine which installation will be used.
Examples: java, javac, mvn, gradle, python, pip, node, npm, go, git.

Expected information: effective executable location, other matching executable locations, resolution priority,
associated PATH entries, detected version where available, potential conflicts, differences between Windows and WSL.

## 4. User Interface and Experience

The application should feel like a modern, native Windows 11 developer utility: clean and professional appearance;
compact and information-rich layout; minimal unnecessary whitespace; consistent visual hierarchy; light and dark
themes; high-DPI support; resizable window; remembered window size and position; keyboard-friendly navigation;
convenient search and filtering; minimal clicks for common operations; clear error messages; no unnecessary
animations; no unnecessary confirmation dialogs for harmless actions.

The primary interface should prioritize environment variable management and easy switching between Windows and WSL.

Users should easily distinguish: existing values, modified values, newly created variables, deleted variables,
conflicting variables, hidden variables, read-only variables, variables requiring elevated permissions.

Sensitive values should be masked by default. The interface should remain responsive during long-running operations.

## 5. Performance Requirements

Minimal memory consumption; minimal idle CPU consumption; fast application startup; small distribution size; no
unnecessary background processing; no unnecessary WSL startup; no mandatory background services; no mandatory system
tray process; no noticeable delays during normal operations; all application resources released when closed.
Performance should be measured and documented using actual execution results wherever possible.

## 6. Security and Configuration Safety

Fully offline functionality; no telemetry; no analytics; no mandatory internet connection; no cloud account
requirements; no collection of personal information; no unnecessary administrator privileges; elevated permissions
only when genuinely required; protection of sensitive environment values; no sensitive values in application logs;
no unprotected sensitive information in exported files; protection against command injection; protection against
accidental configuration corruption; preservation of unrelated configuration content; clear indication of operations
that cannot be safely performed; recovery from failed or partially completed operations; no silent modification of
environment variables.

Existing Windows and WSL configurations, shell scripts, comments, formatting, variable references and unrelated
settings should be preserved wherever reasonably possible.

The application must distinguish between successful persistent changes and changes that require a new terminal,
application restart or other user action to become effective.

## 7. Application Independence

Completely independent standalone application: independent repository, lifecycle, versioning, releases and
configuration; no dependency on or awareness of ZE Utilities or other personal applications; no mandatory external
application manager or plugin system. Suitable for independent distribution and evaluation on personal and company
Windows 11 computers, subject to applicable company policies.

## 8. Technical Expectations (priority order)

1. Correctness and reliability. 2. Security and configuration integrity. 3. Low memory and CPU consumption.
4. Native Windows 11 user experience. 5. Small distribution size. 6. Maintainability. 7. Ease of future AI-assisted
development. 8. Extensibility without unnecessary complexity.

## 9. Development and Project Management

Use OpenSpec for specification-driven development. The repository contains complete product specifications,
feature requirements, acceptance criteria, product backlog, development documentation, architecture documentation,
technical decision records, AI agent instructions, user documentation, build and release documentation and change
history. GitHub Issues and GitHub Projects are used for tracking, with a simple Product Owner view.

## 10. Feature Priorities

- P0 — Core: Windows variable management; WSL variable management; multiple WSL distributions; smart filtering;
  PATH management; search and filtering; change preview and confirmation; automatic backup and restoration;
  sensitive value protection; configuration integrity.
- P1 — Developer productivity: installed runtime management; environment profiles; diagnostics; executable lookup;
  conflict detection.
- P2 — Advanced: environment comparison; temporary environment profiles; advanced configuration import and export;
  selective restoration; advanced runtime diagnostics.

All priorities are in the delivery scope. Priority determines development order only.

## 11–14. Quality, Distribution, Definition of Done

Unit, integration, regression, UI, Windows-specific, WSL-specific, configuration-preservation, backup/recovery and
error-handling testing; security review; performance measurements; usability review. Tests must not damage the
developer's real environment. All results genuine; unverified functionality must be identified.

Distribution via GitHub Releases: Windows 11 x64, portable, single executable preferred, self-contained ZIP, no
development tools or manual dependencies for end users, semantic versioning, SHA-256 checksums, release notes,
installation instructions, user documentation, known limitations, automated CI/CD, reproducible builds. Initial
stable release: v1.0.0. The release must be downloadable and verified before the project is considered complete.
