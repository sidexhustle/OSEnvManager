# Spec Delta

## Purpose

Defines the application shell and the user experience shared by all pages: a Windows 11-style, keyboard-friendly,
accessible and responsive interface focused on environment variable management and quick switching between
Windows and WSL.

## ADDED Requirements

### Requirement: Shell and navigation
The main window SHALL open on the Variables page of the last used environment without starting a stopped
distribution, and SHALL provide a navigation pane with Variables, PATH, Runtimes, Profiles, Compare, Diagnostics,
Lookup, Backups and Settings, with the environment selector visible on every environment-specific page.

#### Scenario: Start-up page
- **WHEN** the user starts the application
- **THEN** the Variables page of the last used environment is shown, or its Load panel if that distribution is stopped

#### Scenario: One-click navigation
- **WHEN** the user clicks PATH in the navigation pane
- **THEN** the PATH page of the currently selected environment opens and the environment selector stays visible

### Requirement: Status bar
The window SHALL show a status bar with the number of pending changes, whether the application runs elevated, and
the background activity in progress; when elevated, the title bar SHALL also state "Administrator".

#### Scenario: Pending changes and activity
- **WHEN** 3 changes are pending and a WSL distribution is loading
- **THEN** the status bar shows "3 pending changes" and the loading activity

#### Scenario: Elevated instance
- **WHEN** the application was started as administrator
- **THEN** the title bar and status bar indicate that it runs elevated

### Requirement: Single instance
Only one instance SHALL run per Windows user session; starting the application again SHALL bring the existing
window to the foreground instead of opening a second window.

#### Scenario: Second start
- **WHEN** the application is running and the user starts it again
- **THEN** the existing window is restored and activated and no second instance remains running

### Requirement: Windows 11 appearance
The application SHALL use a Windows 11 Fluent-style appearance with Segoe UI Variable text (Segoe UI when
unavailable), Segoe Fluent Icons, the Windows accent colour, Windows 11 corner radii and a title bar matching the
active theme.

#### Scenario: Fonts and accent colour
- **WHEN** the application starts on Windows 11
- **THEN** text uses Segoe UI Variable, icons use Segoe Fluent Icons and accented controls use the current Windows accent colour

#### Scenario: Font fallback
- **WHEN** Segoe UI Variable is not installed
- **THEN** Segoe UI is used and the application starts normally

### Requirement: Light, dark and system themes
The user SHALL be able to choose a light, dark or system theme; with the system theme the application SHALL follow
the Windows app mode, including changes made while it is running.

#### Scenario: Follow Windows
- **WHEN** the theme is System and the user switches Windows from light to dark app mode
- **THEN** the application switches to dark, including its title bar, without a restart

#### Scenario: Fixed theme
- **WHEN** the user selects Light
- **THEN** the application stays light regardless of the Windows app mode, including after a restart

### Requirement: High-DPI rendering
The application SHALL render text and icons crisply at Windows display scales from 100% to 300% and SHALL rescale
immediately when the window moves to a monitor with a different scale.

#### Scenario: 150% scale
- **WHEN** the display scale is 150%
- **THEN** text and icons are rendered at native resolution without blur and all sizes are scaled by 1.5

#### Scenario: Moving between monitors
- **WHEN** the window moves from a 100% monitor to a 200% monitor
- **THEN** the layout is rendered at 200% as soon as the move completes

### Requirement: Resizable window
The window SHALL be resizable down to a minimum of 800 × 500 effective pixels, and the layout SHALL adapt without
overlapping or clipped controls.

#### Scenario: Minimum size
- **WHEN** the user resizes the window to its minimum size
- **THEN** all pages remain usable with scrollable content and no overlapping controls

### Requirement: Remember window placement
The application SHALL remember the window size, position and maximised state and restore them at the next start,
placing the window fully on a visible monitor when the saved position is no longer visible.

#### Scenario: Restore placement
- **WHEN** the user closes the application with the window at a custom size and position
- **THEN** the next start opens the window with the same size and position

#### Scenario: Monitor disconnected
- **WHEN** the window was last on a monitor that is no longer connected
- **THEN** the window opens fully visible on the primary monitor

### Requirement: Keyboard operation and shortcuts
All functions SHALL be operable with the keyboard with a visible focus indicator and logical tab order, and the
application SHALL provide at least the shortcuts Ctrl+F, F5, Ctrl+S, Ctrl+N, F2, Delete, Alt+Up, Alt+Down,
Ctrl+C, Ctrl+Shift+C, Ctrl+P, Ctrl+1 to Ctrl+9, Escape and F1.

#### Scenario: Search and refresh
- **WHEN** the user presses Ctrl+F and then F5
- **THEN** the search field of the current list receives focus, and then the current environment is refreshed

#### Scenario: Review, new, edit and delete
- **WHEN** the user presses Ctrl+N, F2, Delete or Ctrl+S in the variable list
- **THEN** the new-variable dialog, the editor for the selected variable, a pending deletion of the selection, or the review opens respectively

#### Scenario: Copy shortcuts
- **WHEN** the user presses Ctrl+C or Ctrl+Shift+C on a selected variable
- **THEN** the value or the name of the variable is copied

#### Scenario: Environment switching
- **WHEN** the user presses Ctrl+1
- **THEN** the Windows environment is shown, and Ctrl+2 to Ctrl+9 select the installed distributions in selector order

#### Scenario: Escape and help
- **WHEN** the user presses Escape in an open dialog or F1 anywhere
- **THEN** the dialog closes without changes, or the shortcut reference is shown

#### Scenario: Keyboard only
- **WHEN** a user edits a variable, reviews and applies the change using only the keyboard
- **THEN** every step is reachable and the focused element is always visibly marked

### Requirement: Compact layout
The default layout SHALL be compact: list rows SHALL be at most 28 effective pixels high at 100% scale, and a
maximised window on a 1920 × 1080 display at 100% scale SHALL show at least 25 variable rows without scrolling.

#### Scenario: Rows visible
- **WHEN** the window is maximised on a 1920 × 1080 display at 100% scale
- **THEN** at least 25 variable rows are visible without scrolling

### Requirement: Consistent visual hierarchy
All pages SHALL use the same theme-defined type ramp (title, subtitle, body, caption), spacing scale, icon set and
placement of primary actions, so that equivalent elements look and behave the same everywhere.

#### Scenario: Same element on different pages
- **WHEN** the Variables, PATH and Profiles pages are compared
- **THEN** page titles, list text, captions, spacing and the position of the primary actions use the same theme-defined values

### Requirement: Minimal steps for common operations
From the variable list, editing a value, creating a variable, deleting a variable, copying a name or value and
switching the environment SHALL each require at most two user actions besides typing, and pending changes SHALL be
appliable with at most two further actions (open review, Apply) plus any required UAC prompt.

#### Scenario: Edit and apply
- **WHEN** the user changes the value of `JAVA_HOME` and applies it
- **THEN** the user needs only F2 (or double-click), typing and Enter to edit, then Ctrl+S and Apply to write

### Requirement: Few confirmations
Harmless actions (selecting, filtering, sorting, hiding, copying, creating pending edits, discarding one pending
edit) SHALL not ask for confirmation, and confirmations SHALL be limited to applying changes, discarding all
changes, deleting backups or profiles, and closing with pending changes.

#### Scenario: Pending deletion without confirmation
- **WHEN** the user presses Delete on a variable
- **THEN** a pending deletion is created immediately without a confirmation dialog

#### Scenario: Confirmation before writing
- **WHEN** the user wants to write pending changes
- **THEN** writing happens only after the explicit Apply confirmation in the review

### Requirement: No decorative animations
The application SHALL not use decorative animations; state changes SHALL appear immediately, and progress
indicators SHALL animate only while an operation is running.

#### Scenario: Idle window
- **WHEN** no operation is running
- **THEN** nothing on screen is animated

### Requirement: Responsive during long operations
Operations that can take longer than 100 ms, such as WSL calls, scans, version runs, applies, backups, imports and
exports, SHALL run in the background with a progress indication and SHALL be cancellable where safe, while the
window keeps responding to input.

#### Scenario: Work while a distribution loads
- **WHEN** a distribution is loading
- **THEN** the user can switch to Windows and edit variables while the load continues

#### Scenario: Cancel a scan
- **WHEN** the user cancels a running runtime discovery
- **THEN** it stops and the results found so far are labelled incomplete

#### Scenario: Apply is not cancellable mid-write
- **WHEN** an apply is writing changes
- **THEN** no cancel action is offered until the write and verification steps have finished

### Requirement: Clear error messages
Error messages SHALL state what failed, why (including the system error text and code), and what the user can do
next; they SHALL appear next to the affected item or as a non-blocking notification and SHALL never contain
sensitive values.

#### Scenario: Access denied
- **WHEN** writing a system variable fails with access denied
- **THEN** the message names the variable, shows the system error text and code, and suggests applying with administrator permission

#### Scenario: WSL failure
- **WHEN** `wsl.exe` exits with an error while loading `Ubuntu`
- **THEN** the message names `Ubuntu`, shows the exit code and the error output, and offers Retry

### Requirement: Accessibility
The application SHALL expose all controls to UI Automation with names, roles, states and values so that Narrator
can operate the main functions, SHALL meet WCAG 2.1 AA contrast ratios in light and dark themes, and SHALL use
system colours in Windows high-contrast themes.

#### Scenario: Narrator
- **WHEN** Narrator is running and the user moves through the variable list
- **THEN** each row is announced with name, scope, state and masked or visible value

#### Scenario: Contrast
- **WHEN** the theme palette is checked
- **THEN** text and essential icons have a contrast ratio of at least 4.5:1 for normal text and 3:1 for large text and icons in both themes

#### Scenario: High contrast
- **WHEN** a Windows high-contrast theme is active
- **THEN** the application uses the high-contrast system colours
