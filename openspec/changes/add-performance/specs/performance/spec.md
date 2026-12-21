# Spec Delta

## Purpose

Defines measurable resource budgets and lifecycle rules so that the application starts quickly, uses little memory,
consumes no CPU when idle, never starts WSL needlessly, leaves nothing running after exit, and documents real
measurements for every release.

## ADDED Requirements

### Requirement: Fast start-up
On the reference machine described in `docs/performance.md`, the time from process start to the first rendered
frame of the Windows Variables page with its data SHALL be at most 1.0 second as the median of 10 warm starts and
at most 2.0 seconds for a cold start after a reboot.

#### Scenario: Warm start
- **WHEN** the application is started 10 times on the reference machine with its files in the disk cache
- **THEN** the median time to the first frame with Windows data is at most 1.0 second

#### Scenario: Cold start
- **WHEN** the application is started for the first time after a reboot of the reference machine
- **THEN** the time to the first frame with Windows data is at most 2.0 seconds

### Requirement: Defer non-essential start-up work
Start-up SHALL not wait for WSL discovery, runtime discovery, directory scans or backup listing; these SHALL run
in the background after the first frame or on demand.

#### Scenario: Slow WSL
- **WHEN** `wsl.exe` takes 10 seconds to answer
- **THEN** the Windows Variables page is shown within the start-up budget and the WSL area shows that it is still loading

### Requirement: Low memory use
With the Windows view loaded and the window at 1920 × 1080 and 100% scale, the private memory of the application
SHALL be at most 80 MB, and repeated refreshes SHALL not increase it by more than 10 MB.

#### Scenario: Memory after start-up
- **WHEN** the application has started and shows the Windows Variables page at 1920 × 1080 and 100% scale
- **THEN** its private memory is at most 80 MB

#### Scenario: No growth from refreshing
- **WHEN** the user refreshes the Windows environment 100 times
- **THEN** private memory is at most 10 MB higher than after the first refresh

### Requirement: No CPU use when idle
When no input arrives, no operation runs and nothing is animated, the application SHALL render no frames, SHALL use
no polling timers, and SHALL consume less than 50 ms of CPU time per 60 seconds, whether the window is visible,
in the background or minimised.

#### Scenario: Idle window
- **WHEN** the window is visible and untouched for 60 seconds with no running operation
- **THEN** no frame is rendered and the process consumes less than 50 ms of CPU time

#### Scenario: Focused text field
- **WHEN** a text field has keyboard focus and the user does not type
- **THEN** no frame is rendered for cursor blinking

#### Scenario: Minimised window
- **WHEN** the window is minimised for 60 seconds
- **THEN** no frame is rendered and the process consumes less than 50 ms of CPU time

### Requirement: Responsive normal operations
With 1,000 variables and 200 PATH entries loaded, typing in the search field, scrolling, selecting and switching
pages SHALL update the display within 100 ms for at least 95% of interactions.

#### Scenario: Search typing
- **WHEN** the user types a 10-character query into the search field with 1,000 variables loaded
- **THEN** at least 95% of the keystrokes update the list within 100 ms

### Requirement: Start WSL only when needed
The application SHALL start a WSL distribution only for an explicit user action that requires it (Load, refresh
of a loaded distribution, apply, launch, lookup in that distribution) and SHALL never start the WSL virtual
machine to list distributions.

#### Scenario: Windows-only session
- **WHEN** the user starts the application, works only in the Windows environment and closes it
- **THEN** the set of running distributions and the state of the WSL virtual machine are the same as before the application started

### Requirement: No background services
The application SHALL not install or start services, scheduled tasks, autostart entries, tray icons or background
processes, and SHALL not keep running after its window is closed.

#### Scenario: After using the application
- **WHEN** the user has used and closed the application
- **THEN** no service, scheduled task, Run or RunOnce entry, startup-folder item, tray icon or process of the application exists

### Requirement: Release all resources on exit
On exit the application SHALL end all its threads and child processes, delete its temporary files and release all
handles, and the process SHALL end within 2 seconds after the window closes unless an apply is still being
completed.

#### Scenario: Exit during a WSL load
- **WHEN** the user closes the window while a distribution is loading
- **THEN** the `wsl.exe` child process is terminated, temporary files are removed and the application process ends within 2 seconds

#### Scenario: Exit during an apply
- **WHEN** the user closes the window while an apply is writing
- **THEN** the window shows that the apply is completing and the process ends when the apply has finished or rolled back

### Requirement: Small distribution
The release executable SHALL be at most 15 MB and the release ZIP at most 10 MB.

#### Scenario: Release artefact sizes
- **WHEN** the release workflow builds `OSEnvManager.exe` and the ZIP
- **THEN** the workflow checks both sizes against the limits and fails if either is exceeded

### Requirement: Measure and document performance
Every release SHALL have `docs/performance.md` updated with measured start-up times, private memory, idle CPU,
responsiveness, executable and ZIP sizes, the method, machine and Windows version, produced by actual runs of the
repository's measurement scripts; unmet budgets SHALL be listed as known limitations.

#### Scenario: Release measurements
- **WHEN** a release is prepared
- **THEN** `docs/performance.md` contains the release version and measured values with date, method, machine and Windows version

#### Scenario: Budget not met
- **WHEN** a measured value exceeds its budget
- **THEN** the value is documented as measured and the deviation is listed in `docs/known-limitations.md`

#### Scenario: Repeatable measurements
- **WHEN** a developer runs the measurement scripts on the reference machine
- **THEN** the scripts produce the values reported in `docs/performance.md` within normal measurement variance
