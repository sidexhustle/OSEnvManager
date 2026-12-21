# Design

## Context

See `proposal.md` and `specs/performance/spec.md`. The architecture already chooses a CPU renderer with dirty-tile
presentation, repaint only on input or task completion, background threads with channels, and fonts loaded from
the Windows fonts directory (not bundled).

## Goals / Non-Goals

**Goals:**
- Budgets that are checked automatically where possible (sizes, idle frames, leak test) and measured by scripts
  otherwise (start-up, memory, CPU).

**Non-Goals:**
- GPU acceleration or animation smoothness beyond responsiveness.
- Optimising for machines below the reference configuration (documented, not budgeted).

## Decisions

1. **Reference machine.** Documented in `docs/performance.md` (CPU, RAM, SSD, Windows 11 build, display) at the
   first measurement; later releases measure on the same machine or document the change.
2. **Start-up sequence.** `main` → settings → window + fonts → registry read (user/system/volatile) and
   `CreateEnvironmentBlock` → first frame. WSL discovery, runtime discovery, directory scans and backup listing
   are queued as background tasks after the first frame.
3. **Idle discipline.** egui repaint requests are honoured only for input, task completion and running progress
   indicators; `TextCursorStyle::blink` is disabled; no `request_repaint_after` calls except for progress
   indicators of running tasks. `softrender` presents only dirty tiles.
4. **Trace mode.** Setting `OSENVMANAGER_PERF_TRACE=1` makes the app write timestamps (process creation from
   `GetProcessTimes`, first frame, task durations) and a frame counter to the log — names and timings only. The
   measurement scripts read this log.
5. **Measurement scripts.** `scripts/measure-performance.ps1` (warm/cold start, private memory via
   `Get-Process`, CPU time over 60 s idle and minimised, frame counter) and `scripts/check-sizes.ps1`; the
   responsiveness test is a Rust benchmark that drives the UI harness with 1,000 variables and 200 PATH entries.
6. **Shutdown.** The window close handler signals cancellation tokens, terminates tracked child processes (job
   object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` for `wsl.exe` and verification processes; launched user
   sessions are not in the job), removes the temp directory and joins workers with a 1.5 s deadline.
7. **Release profile.** `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`,
   `opt-level = 3`; CI fails if the executable exceeds 15 MB or the ZIP 10 MB.

## Risks / Trade-offs

- [Large framebuffers at 4K raise memory] → the 80 MB budget is defined at 1920 × 1080/100%; 4K values are
  measured and documented.
- [Windows Defender scanning slows cold start] → measured as-is and documented; no exclusions are requested.
- [Third-party DLL injection (shell extensions in file pickers) adds memory] → measurements are taken before any
  file dialog is opened.
