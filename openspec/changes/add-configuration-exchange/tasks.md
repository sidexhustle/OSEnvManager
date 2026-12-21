# Tasks

## 1. Format (envcore)

- [ ] 1.1 Implement the schema-version-1 model for kinds configuration, profiles and backup with omitted and encrypted values; verify serialisation round trips in unit tests.
- [ ] 1.2 Write `docs/schemas/export-v1.schema.json` and `docs/export-format.md`; verify with a test that every exported fixture validates against the JSON Schema.
- [ ] 1.3 Implement validation with size limit, line/column syntax errors, JSON-pointer semantic errors and newer-version rejection; verify with unit tests per rejection scenario.

## 2. Export and import logic (envcore)

- [ ] 2.1 Implement export builders from snapshots (scopes or selected variables), profiles and backups, applying the sensitive-value policy; verify with unit tests that default exports contain no sensitive value.
- [ ] 2.2 Implement the import planner (selection, target mapping, merge/replace, type rules); verify with unit tests for merge, replace and cross-distribution targets.

## 3. Dialogs (osenvmanager)

- [ ] 3.1 Build the Export dialog (source selection, sensitive-value option with passphrase entry, file picker); verify with UI tests.
- [ ] 3.2 Build the Import dialog (validation errors, content preview, selection, target mapping, merge/replace, passphrase prompt) feeding the review or the profile list; verify with UI tests that nothing is written before Apply.
- [ ] 3.3 Document export/import usage in `docs/user-guide.md`; verify each requirement is described.

## 4. Integration checks

- [ ] 4.1 Export from test registry roots and a fixture distribution, import into empty test roots, apply, and compare; verify values and types are identical except omitted sensitive values.
