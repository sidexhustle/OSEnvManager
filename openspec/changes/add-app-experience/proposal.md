# Proposal

## Why

OS Environment Manager competes with the built-in System Properties dialog and with editing files by hand; it is
only worth using if it feels like a fast, native Windows 11 developer utility that puts variables and the
Windows/WSL switch first. The brief (§4) defines the expected experience: Fluent look, light/dark themes,
high-DPI, remembered window placement, keyboard-friendly, compact, few confirmations, responsive during long
operations, clear errors, and accessible.

## What Changes

- Application shell: navigation (Variables, PATH, Runtimes, Profiles, Compare, Diagnostics, Lookup, Backups,
  Settings), always-visible environment selector, status bar, single instance.
- Windows 11 Fluent-style theme with Segoe UI Variable / Segoe Fluent Icons, accent colour, light/dark/system
  themes that follow Windows at runtime, dark title bar.
- Per-monitor high-DPI rendering, resizable window with minimum size, remembered and on-screen-validated
  placement.
- Full keyboard operation with documented shortcuts; compact layout; confirmations only for consequential
  actions; no decorative animations.
- Background execution with progress and cancellation; clear, actionable error messages; UI Automation via
  AccessKit and WCAG 2.1 AA contrast.

## Capabilities

### New Capabilities

- `app-experience`: application shell, navigation, theming, window behaviour, keyboard and accessibility, and
  interaction rules shared by all pages.

### Modified Capabilities

None.

## Impact

- **Priority: P0** for the shell, navigation and Windows/WSL switching; the remaining UI requirements apply to
  every page as it is delivered.
- `softrender`: CPU renderer and winit/softbuffer runner (DPI, repaint-on-demand, AccessKit adapter).
- `envsys`: theme and accent detection, fonts from `C:\Windows\Fonts`, DWM title-bar attributes, single-instance
  primitives, monitor information.
- `osenvmanager`: shell layout, navigation, shortcuts, notifications, settings page, background task framework.
- Constrains all UI capabilities; performance budgets are defined in `performance`.
