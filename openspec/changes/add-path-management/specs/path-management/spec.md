# Spec Delta

## Purpose

Provides an entry-based editor for PATH and other list variables in Windows and WSL that detects problems,
explains executable resolution priority and preserves the original text and variable references.

## ADDED Requirements

### Requirement: Show PATH as separate entries
The system SHALL show PATH as an ordered list of entries for the Windows user `Path`, the Windows system `Path`,
the Windows effective `Path` (system entries followed by user entries) and the `PATH` of each loaded WSL
distribution, showing for each entry its position, raw text, expanded text and origin.

#### Scenario: Windows user Path
- **WHEN** the user `Path` is `%JAVA_HOME%\bin;C:\tools`
- **THEN** the user list shows entry 1 with raw text `%JAVA_HOME%\bin` and its expanded path, and entry 2 `C:\tools`

#### Scenario: Effective Windows Path
- **WHEN** the user opens the effective `Path`
- **THEN** all system entries are listed before all user entries, each labelled with its scope, and editing is done in the user or system list

#### Scenario: WSL PATH with origins
- **WHEN** `/etc/environment` defines `PATH` and `~/.profile` prepends `$HOME/bin`
- **THEN** the WSL list shows `/home/dev/bin` with origin `~/.profile:<line>` and the other entries with origin `/etc/environment:<line>`

### Requirement: Add, edit and remove entries
The user SHALL be able to add an entry at a chosen position, edit the text of an entry and remove one or more
entries; every modification SHALL be added to the pending change set.

#### Scenario: Add at a position
- **WHEN** the user selects entry 3 and adds `C:\tools\bin` above it
- **THEN** `C:\tools\bin` becomes entry 3, marked new, and the previous entry 3 becomes entry 4

#### Scenario: Edit an entry
- **WHEN** the user changes `C:\jdk-17\bin` to `%JAVA_HOME%\bin`
- **THEN** the entry is marked modified and shows the new raw and expanded text

#### Scenario: Remove entries
- **WHEN** the user selects two entries and presses Delete
- **THEN** both entries are marked deleted in the pending change set

### Requirement: Reorder entries
The user SHALL be able to reorder entries by drag and drop and with Move up and Move down commands (Alt+Up,
Alt+Down), including moving several selected entries at once while keeping their relative order.

#### Scenario: Drag and drop
- **WHEN** the user drags entry 5 above entry 1
- **THEN** it becomes entry 1 and is marked moved

#### Scenario: Move several entries
- **WHEN** entries 4 and 6 are selected and the user presses Alt+Up
- **THEN** they become entries 3 and 5 and keep their relative order

#### Scenario: Move at the boundary
- **WHEN** entry 1 is selected and the user presses Alt+Up
- **THEN** the order does not change and no pending change is created

### Requirement: Select multiple entries
The user SHALL be able to select several entries with Ctrl+click, Shift+click and Ctrl+A and remove, move or
copy them in one operation.

#### Scenario: Range selection
- **WHEN** the user clicks entry 2 and Shift+clicks entry 5
- **THEN** entries 2 to 5 are selected and the next Remove, Move or Copy applies to all four

### Requirement: Search and filter entries
The system SHALL filter the entry list by text contained in the raw or expanded value and by problem status
(missing, duplicate, empty, unresolved), keeping each matching entry's original position visible.

#### Scenario: Text filter
- **WHEN** the user types `python` in the PATH filter
- **THEN** only entries whose raw or expanded text contains `python` are shown, each with its original position

#### Scenario: Status filter
- **WHEN** the user selects the Missing status filter
- **THEN** only entries whose directory does not exist are shown

### Requirement: Browse for directories
When adding or editing an entry, the user SHALL be able to choose a directory with the Windows folder picker; for
a WSL list, a chosen directory under `\\wsl.localhost\<distribution>\` or on a Windows drive SHALL be converted to
the distribution's Linux path.

#### Scenario: Windows folder
- **WHEN** the user browses and selects `C:\tools\bin` for the user `Path`
- **THEN** the entry text becomes `C:\tools\bin`

#### Scenario: WSL folder
- **WHEN** the user browses for the `Ubuntu` `PATH` and selects `\\wsl.localhost\Ubuntu\home\dev\bin`
- **THEN** the entry text becomes `/home/dev/bin`

#### Scenario: Windows drive folder for WSL
- **WHEN** the user browses for the `Ubuntu` `PATH` and selects `C:\tools`
- **THEN** the entry text becomes the distribution's path for that folder, for example `/mnt/c/tools`

### Requirement: Open entries in File Explorer
The user SHALL be able to open the directory of an entry in File Explorer, using the expanded path for Windows
entries and the `\\wsl.localhost\<distribution>` path for WSL entries; the command SHALL be unavailable, with the
reason, for directories that do not exist.

#### Scenario: Open an existing directory
- **WHEN** the user chooses Open in Explorer on `%JAVA_HOME%\bin`
- **THEN** File Explorer opens the expanded directory

#### Scenario: Missing directory
- **WHEN** the selected entry's directory does not exist
- **THEN** Open in Explorer is disabled and its tooltip states that the directory does not exist

### Requirement: Copy entries
The user SHALL be able to copy the raw or the expanded text of the selected entries to the clipboard, one entry
per line.

#### Scenario: Copy expanded entries
- **WHEN** the user selects two entries and chooses Copy expanded
- **THEN** the clipboard contains the two expanded paths separated by a line break

### Requirement: Show expanded paths
The system SHALL show each entry's expanded path next to its raw text, expanding `%NAME%` references for Windows
entries and `$NAME`/`${NAME}` references for WSL entries, and SHALL let the user switch the whole list between
raw and expanded display.

#### Scenario: Switch to expanded display
- **WHEN** the user switches the list to expanded display
- **THEN** every entry shows its expanded path and entries containing references keep an indicator showing they are expanded

### Requirement: Detect duplicate entries
The system SHALL mark an entry as duplicate when its normalised expanded path equals that of an earlier entry
in the effective list, naming the earlier entry; Windows comparison SHALL ignore case, trailing separators and
slash style, and WSL comparison SHALL be case-sensitive and ignore a trailing slash.

#### Scenario: Windows duplicate
- **WHEN** the `Path` contains `C:\Tools\` and later `c:/tools`
- **THEN** the later entry is marked as a duplicate of the earlier one

#### Scenario: WSL entries differing in case
- **WHEN** the WSL `PATH` contains `/opt/Tools` and `/opt/tools`
- **THEN** neither entry is marked as a duplicate

#### Scenario: User entry duplicates a system entry
- **WHEN** a user `Path` entry equals a system `Path` entry
- **THEN** the user entry is marked as a duplicate of the system entry in both the user and the effective list

### Requirement: Detect missing directories
The system SHALL mark entries whose expanded path does not exist or is not a directory, checking WSL entries
inside the distribution, and SHALL check slow or network paths without blocking the user interface, showing
their status as unknown until the check completes.

#### Scenario: Missing directory
- **WHEN** an entry points to `C:\old\jdk-8\bin`, which does not exist
- **THEN** the entry is marked missing

#### Scenario: Unreachable network path
- **WHEN** an entry points to an unreachable network share
- **THEN** the list stays responsive, the entry is shown with status unknown, and later marked missing or reachable when the check completes

### Requirement: Detect empty entries
The system SHALL mark empty and whitespace-only entries, and in WSL lists SHALL warn that an empty entry makes
shells search the current directory.

#### Scenario: Empty Windows entry
- **WHEN** the `Path` is `C:\a;;C:\b`
- **THEN** entry 2 is marked empty

#### Scenario: Empty WSL entry
- **WHEN** a WSL `PATH` starts with `:`
- **THEN** the empty entry is marked with a warning that the current directory will be searched

### Requirement: Detect unresolved references
The system SHALL mark entries that reference undefined variables, naming each undefined variable, and SHALL mark
Windows references that are never expanded because the `Path` value is of type REG_SZ.

#### Scenario: Undefined variable
- **WHEN** an entry is `%MISSING_HOME%\bin` and `MISSING_HOME` is not defined
- **THEN** the entry is marked unresolved, naming `MISSING_HOME`

#### Scenario: Path stored as REG_SZ
- **WHEN** the user `Path` is of type REG_SZ and contains `%JAVA_HOME%\bin`
- **THEN** the entry is marked as not expanded because the value type is REG_SZ

### Requirement: Identify conflicting executables
For each entry the system SHALL identify executables that also exist in other entries of the effective list,
considering `PATHEXT` on Windows and the executable permission in WSL, and SHALL show which entry's executable
wins by position and which copies are shadowed.

#### Scenario: Two Java installations
- **WHEN** `C:\jdk-8\bin` (entry 2) and `C:\jdk-17\bin` (entry 5) both contain `java.exe`
- **THEN** entry 5 shows that its `java.exe` is shadowed by entry 2 and entry 2 shows that it wins

#### Scenario: Non-executable files are ignored
- **WHEN** two entries contain `java.txt` on Windows
- **THEN** no conflict is reported for `java.txt`

### Requirement: Explain executable resolution priority
The system SHALL show each entry's position in the effective search order and SHALL explain that earlier entries
take precedence and that, on Windows, system `Path` entries are searched before user `Path` entries.

#### Scenario: User entry behind a system entry
- **WHEN** a user entry and a system entry both provide `java.exe`
- **THEN** the details explain that the system entry wins because system entries are searched first

### Requirement: Preview PATH changes
The review SHALL show PATH modifications at entry level, listing added, removed, edited and moved entries with old
and new positions, together with the resulting raw value.

#### Scenario: Entry-level preview
- **WHEN** the user moved one entry and removed another and opens the review
- **THEN** the review lists the moved entry with old and new positions, the removed entry, and the resulting raw `Path` value

### Requirement: Preserve raw text and references
The system SHALL keep each entry's raw text, including variable references, quotes and empty entries, SHALL write
unmodified entries exactly as they were, and SHALL produce no change for a list that was not modified.

#### Scenario: Unmodified list
- **WHEN** the user opens the PATH editor and closes it without modifications
- **THEN** no pending change exists and the stored value would be serialised byte-identical

#### Scenario: References survive an edit
- **WHEN** the user edits one entry of a `Path` containing `%JAVA_HOME%\bin`
- **THEN** the written value still contains `%JAVA_HOME%\bin` unexpanded and all other entries unchanged

#### Scenario: WSL self-reference is kept
- **WHEN** the definition is `export PATH="$HOME/bin:$PATH"` and the user adds `$HOME/.local/bin` after `$HOME/bin`
- **THEN** the line becomes `export PATH="$HOME/bin:$HOME/.local/bin:$PATH"`

### Requirement: Separate Windows and WSL list formats
Windows lists SHALL use `;` as separator with case-insensitive comparison and WSL lists `:` with case-sensitive
comparison; an entry containing its list's separator SHALL be rejected, and a Windows-style path entered in a
WSL list SHALL be offered for conversion to the distribution's path.

#### Scenario: Separator inside a Windows entry
- **WHEN** the user enters `C:\a;b` as a Windows entry
- **THEN** the entry is rejected with a message that entries must not contain `;`

#### Scenario: Windows path in a WSL list
- **WHEN** the user enters `C:\tools` in a WSL `PATH`
- **THEN** the entry is rejected as a WSL entry and the conversion to `/mnt/c/tools` is offered

### Requirement: Write WSL PATH changes to the right definition
WSL `PATH` changes SHALL be written to the definition that contributes the affected entries when it is editable;
new entries SHALL be added to the managed block as an assignment that keeps `$PATH`; changes needing a read-only
definition, or reordering entries of different definitions, SHALL be blocked with the reason.

#### Scenario: Prepend a new entry
- **WHEN** the user adds `/opt/tool/bin` at the top of the `Ubuntu` `PATH`
- **THEN** the managed block receives `export PATH="/opt/tool/bin:$PATH"`

#### Scenario: Remove an entry of a simple definition
- **WHEN** the user removes `$HOME/go/bin` contributed by `export PATH="$HOME/go/bin:$PATH"` in `~/.bashrc`
- **THEN** that line is edited in place and no other line changes

#### Scenario: Reorder across definitions
- **WHEN** the user tries to move an entry from `/etc/environment` above an entry from `~/.profile`
- **THEN** the move is blocked with the reason that the entries come from different definitions

### Requirement: Show WSL interop entries read-only
WSL `PATH` entries appended from the Windows `Path` by WSL interop SHALL be shown read-only with the origin
"Windows PATH (WSL interop)".

#### Scenario: Interop entries
- **WHEN** WSL appends the Windows `Path` to the distribution's `PATH`
- **THEN** the entries such as `/mnt/c/Windows/system32` are shown read-only with origin "Windows PATH (WSL interop)"

### Requirement: Edit other list variables
The entry editor SHALL be available for `PSModulePath`, `PYTHONPATH`, `CLASSPATH` and any other variable the
user chooses to edit as a list, using the environment's separator and checking file or directory existence as
appropriate for the entry.

#### Scenario: PYTHONPATH as a list
- **WHEN** the user opens `PYTHONPATH` in the entry editor
- **THEN** its entries are shown with the same add, edit, move, remove and detection features as PATH

#### Scenario: CLASSPATH with archives
- **WHEN** a `CLASSPATH` entry points to an existing `.jar` file
- **THEN** the entry is not marked missing

#### Scenario: Edit any variable as a list
- **WHEN** the user chooses Edit as list on a variable that is not a known list variable
- **THEN** the entry editor opens with the environment's separator
