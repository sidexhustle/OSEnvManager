# Design

## Context

See `proposal.md` and `specs/app-experience/spec.md`. `docs/architecture.md` ("UI") fixes egui immediate-mode
UI rendered by the `softrender` CPU renderer through a winit + softbuffer runner, Fluent-inspired theme with fonts
loaded from `C:\Windows\Fonts`, repaint only on input or task completion, background threads with channels, and
AccessKit for UI Automation.

## Goals / Non-Goals

**Goals:**
- A recognisably Windows 11 utility with no GPU, WebView or bundled fonts.
- Every interaction rule (shortcuts, confirmations, errors, progress) implemented once in shared components.

**Non-Goals:**
- Mica/Acrylic backdrops (need GPU composition with transparent client areas; incompatible with the CPU
  presenter at acceptable cost).
- Localisation in v1.0.0 (English UI; strings centralised for later translation).
- Touch-optimised layouts.

## Decisions

1. **Theme (`osenvmanager::ui::theme`).** Custom `egui::Visuals` for light and dark derived from Fluent tokens;
   corner radius 4/8 px; row height 28 px at 100%. Accent colour and app mode come from
   `envsys::win::misc::{accent_color, system_prefers_dark}` and are re-read on
   `WM_SETTINGCHANGE("ImmersiveColorSet")`; the title bar follows via `set_dark_title_bar`. High contrast via `SystemParametersInfoW
   (SPI_GETHIGHCONTRAST)` and `GetSysColor`. Palette contrast is asserted by a unit test (WCAG formula).
2. **Fonts and icons.** `SegUIVar.ttf` (fallback `segoeui.ttf`) and `SegoeIcons.ttf` (fallback
   `segmdl2.ttf`) read from `%WINDIR%\Fonts` at start-up; nothing is bundled.
3. **Window.** winit with per-monitor-v2 DPI awareness (manifest) feeding `pixels_per_point`; dark/light title bar
   via `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE)`; minimum inner size 800 × 500 logical; placement
   saved in `settings.json` and validated with `MonitorFromRect(MONITOR_DEFAULTTONULL)` before restoring.
4. **Single instance.** A named mutex `Local\OSEnvManager-<user SID>`; a second instance finds the first window
   through a registered window message / named pipe, asks it to restore and activate, then exits. The
   command-line modes `--elevated-apply`, `--self-check` and `--version` bypass this check.
5. **Shortcuts.** A central command table maps shortcuts to commands; F1 renders the table, so the reference can
   never drift from the implementation.
6. **Background tasks.** A small task framework (`std::thread` workers, `std::sync::mpsc` results, cancellation
   tokens, progress messages); completions wake the event loop through `EventLoopProxy`, so there is no polling.
   Apply exposes no cancel during write/verify.
7. **Errors.** `UserError { what, why, system_code, next_steps }` rendered inline or as a notification; built from
   typed errors in `envsys`; values are never part of the type (only names).
8. **Accessibility.** `accesskit_winit` adapter; every custom widget sets role, name, state (including change
   state and masking); automated UI tests query the AccessKit tree.

## Risks / Trade-offs

- [egui widgets do not look exactly like WinUI] → Fluent tokens, Segoe fonts/icons and native title bar get
  close; usability review before v1.0.0 records gaps.
- [AccessKit coverage of custom widgets] → each custom widget has an accessibility test; Narrator walkthrough
  recorded in the release checklist.
- [Text cursor blinking would wake the UI periodically] → blinking disabled (see `performance`).
