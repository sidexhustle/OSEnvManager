# Design

## Context

See `proposal.md` and `specs/environment-comparison/spec.md`. All sides can be expressed as an `envcore`
projection: live snapshots (Windows, loaded distributions), profiles (settings only, or settings applied to the
target snapshot for "current vs profile"), and decrypted backups.

## Goals / Non-Goals

**Goals:**
- One comparison engine for every pair; the UI only picks sides.
- PATH comparison that understands order, case rules and Windows↔WSL translation.

**Non-Goals:**
- Three-way comparison or merge.
- Writing results; taking values from the other side is done through normal editing or restore features.

## Decisions

1. **Side projection (`envcore::compare::Side`).** `{ kind (windows/wsl/profile/backup), variables: name →
   { definitions, effective }, path: entries, runtimes: kind → version }`. Profiles produce definitions from their
   settings; "current vs profile" compares only the names/entries the profile touches.
2. **Name matching.** Case-insensitive when either side is Windows (Windows semantics), otherwise case-sensitive.
3. **PATH alignment.** Normalised entries (rules from `path-management`) aligned with a longest-common-subsequence
   to separate "missing" from "moved"; translation Windows → WSL uses the distribution's automount root (from
   `/etc/wsl.conf`, default `/mnt/`) and lower-case drive letters; WSL `/mnt/<d>/…` → `<D>:\…`; other WSL paths
   are shown as `\\wsl.localhost\<distribution>\…`. Translation is display-only.
4. **Runtime comparison** uses the active installations from `runtime-management` or the profile's selections.
5. **Filtering** reuses `variable-filtering` presets on the union of both sides; "Differences only" drops equal
   items. Sensitive values compare by equality in memory and render masked.
6. **Backups** are decrypted in memory only after an integrity check; nothing is written.

## Risks / Trade-offs

- [Large comparisons (All preset, long PATHs)] → LCS on a few hundred entries is trivial; computed on a worker
  thread when either side needs loading.
- [Custom automount roots or `wsl.conf` options unknown for unloaded distributions] → translation uses the
  default `/mnt/` until the distribution is loaded, and labels it as assumed.
