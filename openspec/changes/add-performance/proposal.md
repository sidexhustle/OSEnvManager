# Proposal

## Why

A utility that developers keep open next to their IDE must be cheap: fast to start, small in memory, silent when
idle, and it must not wake WSL's virtual machine or leave anything running. The brief (§5) makes these P0
non-functional requirements and demands that performance is measured and documented with actual results rather
than claimed.

## What Changes

- Explicit, measurable budgets: start-up time, memory, idle CPU, responsiveness, executable and ZIP size.
- Start-up that defers WSL, scans and backup listing until after the first frame.
- Zero idle work (no timers, no polling, no cursor blinking), no WSL start without explicit user action, no
  services, tasks, autostart entries or tray icons, complete resource release on exit.
- Repeatable measurement scripts and `docs/performance.md` with real numbers for every release; unmet budgets
  recorded as known limitations.

## Capabilities

### New Capabilities

- `performance`: resource budgets, idle behaviour, process lifecycle and measurement/documentation obligations.

### Modified Capabilities

None.

## Impact

- **Priority: P0** (non-functional).
- `softrender`: dirty-tile rendering, repaint-on-demand runner.
- `osenvmanager`: lazy start-up sequencing, performance trace mode, shutdown sequence, child-process tracking.
- Build: release profile (LTO, `codegen-units = 1`, `panic = "abort"`, `strip`), size checks in CI.
- Documentation: `docs/performance.md`, measurement scripts under `scripts/`.
- Constrains every capability that performs background work (`wsl-variables`, `runtime-management`,
  `path-management`, `backup-restore`).
