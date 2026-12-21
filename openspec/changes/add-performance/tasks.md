# Tasks

## 1. Runtime discipline

- [ ] 1.1 Implement the start-up sequence that defers WSL, runtime, scan and backup tasks until after the first frame; verify with a test using a WSL provider that sleeps 10 s.
- [ ] 1.2 Disable cursor blinking and restrict repaint requests to input, task completion and running progress; verify with a UI-harness test that counts zero frames over a simulated idle minute, including with a focused text field.
- [ ] 1.3 Implement dirty-tile presentation in `softrender`; verify with a renderer test that an unchanged frame presents no tiles.
- [ ] 1.4 Implement the shutdown sequence (cancellation, job object for helper children, temp cleanup, 1.5 s join deadline, wait for running apply); verify with a test that closes during a fake WSL load and checks the child process is gone.
- [ ] 1.5 Verify with a test that the application creates no service, scheduled task, Run/RunOnce entry, startup-folder item or tray icon (inspect before/after on the Windows runner).

## 2. Instrumentation and scripts

- [ ] 2.1 Implement `OSENVMANAGER_PERF_TRACE` logging (process start, first frame, task durations, frame counter) without values; verify with a unit test that the trace contains no variable values.
- [ ] 2.2 Write `scripts/measure-performance.ps1` (warm/cold start, private memory, idle and minimised CPU, frame counter) and `scripts/check-sizes.ps1`; verify by running them on the reference machine.
- [ ] 2.3 Add the responsiveness benchmark (1,000 variables, 200 PATH entries, search typing, scrolling, page switches); verify that the 95th percentile is reported.
- [ ] 2.4 Add a leak test that refreshes 100 times and compares private memory; verify it runs in Windows CI.

## 3. Build and documentation

- [ ] 3.1 Configure the release profile (LTO, codegen-units 1, panic abort, strip) and CI size checks for the executable and ZIP; verify the release workflow fails when a limit is exceeded (test with a lowered limit).
- [ ] 3.2 Create `docs/performance.md` with the reference machine, method and the first real measurements; verify every number comes from a script run recorded with date and version.
- [ ] 3.3 Record unmet budgets in `docs/known-limitations.md`; verify the release checklist links both documents.
- [ ] 3.4 Verify on the reference machine that a Windows-only session leaves the WSL VM and distribution states unchanged (`wsl --list --running` before/after); record the evidence.
