# Spec Delta

## Purpose

Defines how OS Environment Manager is packaged, versioned, documented, built and released: a portable, offline,
telemetry-free Windows 11 x64 application delivered through reproducible, automated GitHub releases that are
verified after publication.

## ADDED Requirements

### Requirement: Portable single executable
Each release SHALL provide `OSEnvManager.exe`, a single Windows 11 x64 executable that runs without installation,
without administrator rights and without runtime prerequisites such as .NET, Visual C++ redistributables, WebView2
or GPU drivers.

#### Scenario: Clean Windows 11
- **WHEN** `OSEnvManager.exe` is copied to a clean Windows 11 x64 installation without development tools and started by a standard user
- **THEN** the application starts without an installer, an elevation prompt or a missing-component error

#### Scenario: No runtime DLL dependencies
- **WHEN** the imports of the release executable are inspected
- **THEN** it depends only on DLLs that are part of Windows 11

### Requirement: Self-contained ZIP
Each release SHALL provide a ZIP containing the executable, the user guide, installation instructions, release
notes, known limitations, the licence and third-party licence notices, usable directly after extraction.

#### Scenario: Extract and run
- **WHEN** the user extracts the ZIP to any folder and starts the executable
- **THEN** the application runs and the documents are available beside it

### Requirement: Portable data mode
When a file named `OSEnvManager.portable` exists beside the executable, the application SHALL store all its data
in `data\` beside the executable and write nothing to `%LOCALAPPDATA%`; otherwise it SHALL use
`%LOCALAPPDATA%\OSEnvManager`.

#### Scenario: Portable mode
- **WHEN** `OSEnvManager.portable` exists beside the executable
- **THEN** settings, profiles, backups and logs are created under `data\` beside the executable and `%LOCALAPPDATA%\OSEnvManager` is not created

#### Scenario: Normal mode
- **WHEN** no `OSEnvManager.portable` file exists
- **THEN** the data is stored under `%LOCALAPPDATA%\OSEnvManager`

### Requirement: Supported platform
The executable SHALL target Windows x64, SHALL declare Windows 11 compatibility and the `asInvoker` execution level
in its manifest, and SHALL warn once that the platform is unsupported when started on an older Windows version.

#### Scenario: Older Windows
- **WHEN** the executable is started on Windows 10
- **THEN** a message states that only Windows 11 is supported, and the warning is not repeated at later starts

### Requirement: Semantic versioning
Releases SHALL use semantic versioning with tags `vMAJOR.MINOR.PATCH`, the first stable release being `v1.0.0`;
the executable's file version resource, `--version` output and About page SHALL show the same version.

#### Scenario: Consistent version
- **WHEN** release `v1.0.0` is built
- **THEN** the tag, the file version resource, `OSEnvManager.exe --version` and the About page all show 1.0.0

### Requirement: Self-check
`OSEnvManager.exe --self-check` SHALL check the platform, data directory access, registry read access and WSL
availability without starting any distribution, print the version and build information, and exit with a non-zero
code when a check fails.

#### Scenario: Smoke test
- **WHEN** `OSEnvManager.exe --self-check` runs on a supported system
- **THEN** it prints each check with its result and the version, and exits with code 0

### Requirement: SHA-256 checksums
Each release SHALL publish a `SHA256SUMS.txt` file with the SHA-256 checksum of every artefact, and the release
notes SHALL explain how to verify the checksums on Windows.

#### Scenario: Verify a download
- **WHEN** the user runs `Get-FileHash -Algorithm SHA256` on a downloaded artefact
- **THEN** the hash equals the entry for that artefact in `SHA256SUMS.txt`

### Requirement: Release notes and change history
Each release SHALL include release notes listing new features, fixes, known limitations and checksum verification
instructions, and the repository SHALL keep a `CHANGELOG.md` entry for every release.

#### Scenario: Release page
- **WHEN** the user opens the GitHub release `v1.0.0`
- **THEN** the release notes list the features, fixes, known limitations and verification instructions, matching the `CHANGELOG.md` entry

### Requirement: Documentation set
The repository SHALL contain installation instructions, a user guide covering every capability, known
limitations, security and privacy information, architecture documentation, architecture decision records, build
and release documentation, development documentation, AI agent instructions, the specifications and the product
backlog.

#### Scenario: User documentation
- **WHEN** a release is prepared
- **THEN** the installation instructions, the user guide and the known limitations describe that release's behaviour

#### Scenario: Project documentation
- **WHEN** a contributor or AI agent opens the repository
- **THEN** the architecture, ADRs, build/release and development documentation, agent instructions, OpenSpec specifications and `docs/product/backlog.md` are present and linked from the README

### Requirement: Known limitations and unverified functionality
`docs/known-limitations.md` SHALL list every deviation from the product brief and every function not verified on a
real Windows 11 system, and the release notes SHALL link to it; unverified functions SHALL never be described as
done.

#### Scenario: Unverified feature
- **WHEN** a capability has passed automated tests but has not been verified on Windows 11
- **THEN** it is listed as unverified in `docs/known-limitations.md`

### Requirement: Product tracking
Each capability SHALL be tracked by a GitHub issue whose acceptance checklist mirrors the scenarios of its
specification, on a GitHub Project board with Priority and Status fields, and `docs/product/STATUS.md` SHALL give
the Product Owner a view of feature, priority, status, issue, specification and test evidence.

#### Scenario: Product Owner view
- **WHEN** the Product Owner opens `docs/product/STATUS.md`
- **THEN** every capability is listed with priority, status, links to its issue and specification, test evidence and a link to the Project board

### Requirement: Continuous integration
Every push and pull request SHALL run GitHub Actions jobs for formatting, linting with warnings denied, building
and all automated tests on Windows and Linux, using the pinned toolchain and `--locked`.

#### Scenario: Failing test
- **WHEN** a pull request breaks a test
- **THEN** the CI run fails and reports the failing test

### Requirement: Automated releases
Pushing a `v*` tag SHALL run a GitHub Actions workflow that builds the release artefacts, runs all tests, checks
artefact sizes, computes checksums and publishes a GitHub Release with the executable, ZIP, `SHA256SUMS.txt` and
release notes.

#### Scenario: Tag push
- **WHEN** the maintainer pushes the tag `v1.0.0`
- **THEN** the workflow publishes the release with all artefacts, or fails without publishing if any step fails

### Requirement: Reproducible builds
Builds SHALL use the toolchain pinned in `rust-toolchain.toml`, the committed `Cargo.lock` with `--locked`, and
GitHub Actions pinned by commit SHA, and two release builds of the same commit SHALL produce executables with
identical SHA-256 checksums.

#### Scenario: Rebuild
- **WHEN** the release workflow is run twice for the same commit
- **THEN** both executables have the same SHA-256 checksum

#### Scenario: Lock file drift
- **WHEN** `Cargo.lock` does not match `Cargo.toml`
- **THEN** the build fails because of `--locked`

### Requirement: Offline operation without telemetry
The application SHALL make no network connections and SHALL contain no telemetry, analytics, crash upload or update
check; it SHALL require no account and collect no personal information.

#### Scenario: Network monitoring
- **WHEN** the application is used through all its pages while its network activity is monitored
- **THEN** the application process opens no network connection

#### Scenario: Dependency audit
- **WHEN** CI inspects the dependency tree
- **THEN** it contains no HTTP or network client library, and the build fails if one is added

### Requirement: Standalone application
The application SHALL be standalone with its own repository, versioning, releases and configuration, SHALL have no
dependency on or awareness of ZE Utilities or other personal applications, and SHALL require no external
application manager or plugin system.

#### Scenario: No external application
- **WHEN** the application runs on a machine where no other personal application is installed
- **THEN** every function works and no other application or plugin host is required

### Requirement: Release quality gate
A release SHALL be published only after unit, integration, regression, UI, Windows-specific, WSL-specific,
configuration-preservation, backup/recovery and error-handling tests pass and after a recorded security review,
performance measurement and usability review.

#### Scenario: Missing review
- **WHEN** the security review for a release has not been recorded
- **THEN** the release checklist is incomplete and the release is not published

### Requirement: Verify the published release
After publication, the release SHALL be downloaded from GitHub Releases, its checksums verified, and the executable
started on a clean Windows 11 system with `--self-check` and a smoke test; the release SHALL count as complete only
when this result is recorded.

#### Scenario: Post-release verification
- **WHEN** release `v1.0.0` has been published
- **THEN** a recorded verification shows the downloaded artefacts match `SHA256SUMS.txt` and the application passed `--self-check` and the smoke test on Windows 11
