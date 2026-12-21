# Design

## Context

See `proposal.md` (Why) and `specs/variable-filtering/spec.md`. The list views of `windows-variables` and
`wsl-variables` render a `VariableView` per name (definitions, effective, inherited). Filtering is a pure
function over these views plus the user's marks.

## Goals / Non-Goals

**Goals:**
- One classification engine for Windows and WSL, fully unit-testable in `envcore`.
- Explanations (reasons) are data, not UI strings scattered across pages.
- Filtering 2,000 variables stays well under one frame (< 5 ms).

**Non-Goals:**
- Fuzzy or regular-expression search (substring only in v1.0.0).
- Learning or heuristics that hide variables based on usage.

## Decisions

1. **Classification flags.** `envcore::classify::classify` computes `Categories` per variable — `CONFIGURABLE`, `USER`,
   `SYSTEM`, `RUNTIME_ONLY`, `READ_ONLY`, `CONFLICT`, `HIDDEN`, `SENSITIVE`, `REQUIRES_ADMIN` — plus a list of
   `Reason { kind, text, location }`. Presets are predicates over the flags, so a preset can never disagree with
   the badges shown in the list.
2. **Built-in knowledge base.** The `Generated` table behind `envcore::classify::generated` lists generated names per
   environment with the place they are normally generated (Windows system scope, volatile scope, process
   environment, WSL runtime, shell) and a reason text. It contains at least the brief's examples plus, for Windows,
   `PROCESSOR_LEVEL`, `PROCESSOR_REVISION`, `OS`, `DriverData`, `USERDOMAIN_ROAMINGPROFILE`, `HOMEDRIVE`,
   `HOMEPATH`, `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `PUBLIC`, `ALLUSERSPROFILE`, `ProgramData`,
   `ProgramFiles*`, `CommonProgramFiles*`, `SystemDrive`, `SystemRoot`, `windir`, `ComSpec`, `CLIENTNAME`; for WSL,
   `HOSTTYPE`, `NAME`, `LOGNAME`, `USER`, `HOME`, `SHELL`, `MAIL`, `_`, `LS_COLORS`, `LESSOPEN`, `LESSCLOSE`,
   `XDG_RUNTIME_DIR`, `DBUS_SESSION_BUS_ADDRESS`, `WAYLAND_DISPLAY`, `DISPLAY`, `PULSE_SERVER`,
   `WSL2_GUI_APPS_ENABLED`, `WT_SESSION`, `WT_PROFILE_ID`, `MOTD_SHOWN`. A definition outside the normal place
   (user scope, start-up file) makes the variable user-defined. The table is published in the user guide.
3. **User marks.** Hide/unhide marks are stored in `settings.json` keyed by environment id (`windows`,
   `wsl:<distribution name>`) and name (case-insensitive for Windows, case-sensitive for WSL). An explicit unhide
   overrides the knowledge base.
4. **Search.** `envcore::rows::filter_and_sort` (with `VarPrefs` and `SortKey`) does a case-insensitive substring match on name, raw and effective values using Unicode lowercase;
   masked sensitive values are skipped (owned by `sensitive-values`). Matching runs on the UI thread because it is
   cheap; results are cached per query and invalidated on snapshot change.
5. **Settings persistence.** `settings.json` has a `schema_version`, is written atomically (temp file + rename)
   and is only written when a preference changes. An unreadable file is renamed to
   `settings.json.unreadable-<timestamp>` and defaults are used.

## Risks / Trade-offs

- [Knowledge base hides a variable a user cares about] → the hidden count is always visible, every hidden variable
  has a reason, and one click unhides it permanently.
- [Different Windows editions generate additional variables] → unknown variables are shown (never hidden by
  guesswork); the table can grow in later releases.
- [Hide marks keyed by distribution name break when a distribution is renamed] → acceptable; marks are cosmetic
  and can be re-applied.
