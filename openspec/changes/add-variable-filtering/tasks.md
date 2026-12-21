# Tasks

## 1. Classification engine (envcore)

- [ ] 1.1 Implement classification flags and `Reason` data in `envcore::classify`; verify with unit tests that each flag is derived correctly for Windows and WSL fixture views.
- [ ] 1.2 Add the built-in generated-variable knowledge base with "normally generated where" information; verify with unit tests for every brief example (visible and hidden lists) and the user-defined exceptions.
- [ ] 1.3 Implement preset predicates (All, Configurable, User-defined, System, Runtime-only, Read-only, Conflicting, Hidden); verify with one unit test per preset.
- [ ] 1.4 Implement case-insensitive name/value search in `envcore::rows::filter_and_sort` with match ranges and hidden-match counting; verify with unit tests, including a 2,000-variable benchmark under 5 ms.
- [ ] 1.5 Implement stable sorting by name, scope, source, state and value in both directions; verify with unit tests.

## 2. Preferences (osenvmanager)

- [ ] 2.1 Add preset, sort, column widths and hide/unhide marks to `settings.json` with schema version and atomic write; verify round-trip and unreadable-file handling with unit tests on temporary directories.
- [ ] 2.2 Apply marks per environment id and name (case rules per environment); verify with unit tests that a Windows mark does not affect WSL views.

## 3. List UI (osenvmanager)

- [ ] 3.1 Add the preset selector to the Windows and WSL views with Configurable as default; verify with a UI test on first start.
- [ ] 3.2 Add the incremental search box with match highlighting and the "N hidden matches" hint; verify with UI tests.
- [ ] 3.3 Add sortable column headers; verify with a UI test toggling direction.
- [ ] 3.4 Add hide/unhide commands, hidden and read-only markers with tooltips and accessible names, and the hidden-count indicator; verify with UI tests that query the accessibility tree.
- [ ] 3.5 Verify with a test that hiding, unhiding, searching and sorting leave the pending change set empty and call no write API of the snapshot providers.
- [ ] 3.6 Document presets, the built-in hidden list and hide/unhide in `docs/user-guide.md`; verify the documented list matches the knowledge base by a unit test that renders it.
