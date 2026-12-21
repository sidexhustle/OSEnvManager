# Tasks

## 1. Runner and window (softrender + envsys)

- [ ] 1.1 Configure the winit runner with per-monitor-v2 DPI awareness, minimum size 800 × 500 and scale-change handling; verify with a test that changes the scale factor and checks `pixels_per_point`.
- [ ] 1.2 Implement window placement save/restore with on-screen validation; verify with unit tests for visible, off-screen and maximised placements.
- [ ] 1.3 Implement single-instance detection and activation of the existing window; verify with an integration test that starts two instances.
- [ ] 1.4 Implement the dark/light title bar via DWM and the elevated title suffix; verify manually on Windows 11 and record screenshots in the test report.

## 2. Theme (osenvmanager + envsys)

- [ ] 2.1 Load Segoe UI Variable / Segoe UI and Segoe Fluent Icons / MDL2 from the Windows fonts directory with fallback; verify with a test using a temporary fonts directory without Segoe UI Variable.
- [ ] 2.2 Implement light/dark/system themes, accent colour and runtime switching on `WM_SETTINGCHANGE`; verify with UI tests that toggle the detected mode.
- [ ] 2.3 Implement high-contrast mode with system colours; verify with a UI test using a simulated high-contrast setting.
- [ ] 2.4 Add a palette contrast unit test (WCAG 2.1 AA ratios) for both themes; verify it passes.

## 3. Shell and interaction (osenvmanager)

- [ ] 3.1 Build the shell (navigation pane, environment selector, status bar, start-up page selection without starting distributions); verify with UI tests.
- [ ] 3.2 Implement the central command/shortcut table and the F1 shortcut reference; verify with UI tests for every listed shortcut.
- [ ] 3.3 Implement compact list metrics (≤ 28 px rows) and check 25 visible rows at 1920 × 1080; verify with a UI test at that size.
- [ ] 3.4 Define the type ramp, spacing scale and primary-action placement as theme tokens used by every page; verify with a test that page components read sizes only from the theme.
- [ ] 3.5 Verify with UI tests that edit, create, delete, copy and environment switching need at most two actions besides typing, and apply at most two more.
- [ ] 3.6 Implement the background task framework with progress, cancellation and event-loop wake-ups; verify with tests that a cancelled task stops and that idle frames are not requested.
- [ ] 3.7 Implement `UserError` rendering (inline and notification) with system codes and next steps; verify with UI tests for access-denied and WSL failures.
- [ ] 3.8 Implement the confirmation policy (only apply, discard all, delete backups/profiles, close with pending changes); verify with UI tests that harmless actions show no dialog.
- [ ] 3.9 Expose AccessKit roles, names and states for all custom widgets; verify with accessibility-tree UI tests and a recorded Narrator walkthrough.
- [ ] 3.10 Document navigation, shortcuts, themes and accessibility in `docs/user-guide.md`; verify the shortcut section is generated from the command table.

## 4. Review

- [ ] 4.1 Run a usability review of the main flows (edit variable, edit PATH, switch Windows/WSL, apply, restore) on Windows 11 at 100% and 150% scale; record findings and fixes in `docs/usability-review.md`.
