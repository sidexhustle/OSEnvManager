# Product status — OS Environment Manager

Product Owner dashboard. Last updated: 2026-12-21. Target: [v1.0.0](https://github.com/sidexhustle/OSEnvManager/milestone/1).

**Project board:** [OS Environment Manager — Roadmap](https://github.com/users/sidexhustle/projects/5) (fields: Priority P0/P1/P2, Status Todo/In Progress/Done). **Backlog:** [backlog.md](backlog.md).

## Summary

| Priority | Capabilities | Planned | In progress | Implemented | Verified | Done |
|---|---|---|---|---|---|---|
| P0 | 11 | 11 | 0 | 0 | 0 | 0 |
| P1 | 4 | 4 | 0 | 0 | 0 | 0 |
| P2 | 3 | 3 | 0 | 0 | 0 | 0 |
| **Total** | **18** | **18** | 0 | 0 | 0 | 0 |

## Features

| Feature | Priority | Status | Issue | Spec | Test evidence |
|---|---|---|---|---|---|
| Windows variable management | P0 | Planned | [#1](https://github.com/sidexhustle/OSEnvManager/issues/1) | [windows-variables](../../openspec/changes/add-windows-variables/specs/windows-variables/spec.md) | pending |
| WSL variable management | P0 | Planned | [#2](https://github.com/sidexhustle/OSEnvManager/issues/2) | [wsl-variables](../../openspec/changes/add-wsl-variables/specs/wsl-variables/spec.md) | pending |
| Smart variable filtering | P0 | Planned | [#3](https://github.com/sidexhustle/OSEnvManager/issues/3) | [variable-filtering](../../openspec/changes/add-variable-filtering/specs/variable-filtering/spec.md) | pending |
| PATH management | P0 | Planned | [#4](https://github.com/sidexhustle/OSEnvManager/issues/4) | [path-management](../../openspec/changes/add-path-management/specs/path-management/spec.md) | pending |
| Change review and safe apply | P0 | Planned | [#5](https://github.com/sidexhustle/OSEnvManager/issues/5) | [change-review](../../openspec/changes/add-change-review/specs/change-review/spec.md) | pending |
| Backup and restore | P0 | Planned | [#6](https://github.com/sidexhustle/OSEnvManager/issues/6) | [backup-restore](../../openspec/changes/add-backup-restore/specs/backup-restore/spec.md) | pending |
| Sensitive value protection | P0 | Planned | [#7](https://github.com/sidexhustle/OSEnvManager/issues/7) | [sensitive-values](../../openspec/changes/add-sensitive-values/specs/sensitive-values/spec.md) | pending |
| Configuration integrity | P0 | Planned | [#8](https://github.com/sidexhustle/OSEnvManager/issues/8) | [configuration-integrity](../../openspec/changes/add-configuration-integrity/specs/configuration-integrity/spec.md) | pending |
| Application shell and user experience | P0 | Planned | [#16](https://github.com/sidexhustle/OSEnvManager/issues/16) | [app-experience](../../openspec/changes/add-app-experience/specs/app-experience/spec.md) | pending |
| Performance | P0 | Planned | [#17](https://github.com/sidexhustle/OSEnvManager/issues/17) | [performance](../../openspec/changes/add-performance/specs/performance/spec.md) | pending |
| Distribution and release | P0 | Planned | [#18](https://github.com/sidexhustle/OSEnvManager/issues/18) | [distribution](../../openspec/changes/add-distribution/specs/distribution/spec.md) | pending |
| Installed runtime management | P1 | Planned | [#9](https://github.com/sidexhustle/OSEnvManager/issues/9) | [runtime-management](../../openspec/changes/add-runtime-management/specs/runtime-management/spec.md) | pending |
| Environment profiles | P1 | Planned | [#10](https://github.com/sidexhustle/OSEnvManager/issues/10) | [environment-profiles](../../openspec/changes/add-environment-profiles/specs/environment-profiles/spec.md) | pending |
| Environment diagnostics | P1 | Planned | [#12](https://github.com/sidexhustle/OSEnvManager/issues/12) | [environment-diagnostics](../../openspec/changes/add-environment-diagnostics/specs/environment-diagnostics/spec.md) | pending |
| Executable lookup | P1 | Planned | [#13](https://github.com/sidexhustle/OSEnvManager/issues/13) | [executable-lookup](../../openspec/changes/add-executable-lookup/specs/executable-lookup/spec.md) | pending |
| Temporary environments | P2 | Planned | [#11](https://github.com/sidexhustle/OSEnvManager/issues/11) | [temporary-environments](../../openspec/changes/add-temporary-environments/specs/temporary-environments/spec.md) | pending |
| Environment comparison | P2 | Planned | [#14](https://github.com/sidexhustle/OSEnvManager/issues/14) | [environment-comparison](../../openspec/changes/add-environment-comparison/specs/environment-comparison/spec.md) | pending |
| Configuration import and export | P2 | Planned | [#15](https://github.com/sidexhustle/OSEnvManager/issues/15) | [configuration-exchange](../../openspec/changes/add-configuration-exchange/specs/configuration-exchange/spec.md) | pending |

## How to read this page

- **Status**: Planned → In progress → Implemented (automated tests pass) → Verified (manual evidence on Windows 11 recorded) → Done (OpenSpec change archived, user docs updated). The board's Status field maps Planned to Todo, In progress/Implemented/Verified to In Progress, and Done to Done.
- **Test evidence**: link to the CI run, test report or recorded manual verification proving the issue's acceptance checklist. `pending` means no evidence exists yet; a feature without evidence is never reported as done.
- Known gaps and deviations: `docs/known-limitations.md` (created with the first release preparation).
