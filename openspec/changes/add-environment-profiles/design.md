# Design

## Context

See `proposal.md` and `specs/environment-profiles/spec.md`. Profiles are stored in
`%LOCALAPPDATA%\OSEnvManager\profiles.json` (portable: `data\profiles.json`) per `docs/architecture.md`. Applying a
profile is just another producer of `ChangeSet` operations for `change-review`.

## Goals / Non-Goals

**Goals:**
- Profiles are declarative and idempotent: applying twice yields no second change.
- Profile planning reuses the PATH list engine and the runtime switch planner.

**Non-Goals:**
- Profiles spanning several targets at once (one target per profile; users combine by applying several).
- Automatic profile activation (per directory, per time); profiles are applied only by explicit action.

## Decisions

1. **Model (`envcore::profiles`).** `Profile { id: Uuid, name, description, target, usage, variables:
   [Set { name, value, type? } | Unset { name }], path: [Prepend | Append | Remove { entry }], runtimes: [{ kind,
   version_req }], created, modified }`. Target = `WindowsUser | WindowsSystem | Wsl { distribution, scope }`.
   Names are unique case-insensitively.
2. **Planner.** `plan(profile, snapshot, discovery) → (ChangeSet, MatchReport)`. Variable sets keep the existing
   type unless the profile specifies one (rule from `configuration-integrity`). PATH operations use
   `envcore::pathlist` comparisons of the target format. Runtime selections call the runtime switch planner with
   the profile's target scope. `MatchReport` classifies each setting as in effect / will change / unresolved /
   blocked, which drives "active" and "partially active".
3. **Storage.** `profiles.json` with `schema_version`, written with `envsys::storage::atomic_write`; sensitive values stored as
   `dpapi:<base64>` strings. Unknown fields are preserved on rewrite for forward compatibility.
4. **Undo.** The apply result of a profile records `{ profile_id, backup_id, targets }` in settings; Undo last
   profile performs a selective restore of those targets from that backup.
5. **Switcher.** A modal list (egui `Area`) opened by Ctrl+P with incremental filter, arrow-key navigation and
   Enter to open the review; match states are computed in the background from the cached snapshot.
6. **Exchange.** Export/import delegate to `configuration-exchange` with document kind `profiles`.

## Risks / Trade-offs

- [Match state stale after external changes] → recomputed on every refresh and before preview.
- [A profile written for one machine references paths missing on another] → preview shows unresolved runtime
  selections and missing directories (path diagnostics) before anything is applied.
- [DPAPI-protected values cannot be read by another user or machine] → export with passphrase encryption is the
  supported way to move secrets.
