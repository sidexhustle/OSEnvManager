# Spec Delta

## Purpose

Collects every pending edit across Windows and WSL into one reviewable change set and applies it safely with
validation, conflict detection, automatic backup, verification, rollback and crash recovery, so that
configuration is never modified silently.

## ADDED Requirements

### Requirement: Collect edits in one pending change set
The system SHALL collect all edits (variables, PATH entries, runtime switches, profile applications, restores,
imports and accepted diagnostic fixes) in one pending change set spanning Windows scopes and WSL distributions,
and SHALL write nothing before the user applies it.

#### Scenario: Several pending edits
- **WHEN** the user edits two Windows variables and one variable in `Ubuntu`
- **THEN** the pending-change counter shows 3 and no registry value or WSL file has changed

#### Scenario: Repeated edits of one variable
- **WHEN** the user edits `FOO` from `a` to `b` and then to `c`
- **THEN** the change set contains one operation for `FOO` from `a` to `c`

#### Scenario: Edit back to the original value
- **WHEN** the user edits `FOO` from `a` to `b` and then back to `a`
- **THEN** the change set contains no operation for `FOO`

### Requirement: Ask before closing with pending changes
When the user closes the application while changes are pending, the system SHALL offer to review the changes,
discard them, or cancel closing, and SHALL never apply pending changes automatically.

#### Scenario: Close with pending changes
- **WHEN** the user closes the window with 2 pending changes
- **THEN** a dialog offers Review, Discard and Cancel, and no change is written unless the user reviews and applies

#### Scenario: Close without pending changes
- **WHEN** the user closes the window with no pending changes
- **THEN** the application closes without a confirmation dialog

### Requirement: Show change states
The variable and PATH lists SHALL distinguish existing, modified, new, deleted, conflicting, hidden, read-only and
requires-elevation items by an icon or text label in addition to colour, and SHALL include the state in each
item's accessible name.

#### Scenario: Modified, new and deleted items
- **WHEN** the change set modifies `A`, creates `B` and deletes `C`
- **THEN** `A` is shown as modified with old and new value, `B` as new and `C` as deleted until the change set is applied or discarded

#### Scenario: Conflicting, hidden, read-only and elevation states
- **WHEN** the list contains a conflicting variable, a hidden variable shown in the All view, a read-only variable and a system variable while the application is not elevated
- **THEN** each of them carries its own distinct state marker

#### Scenario: State without colour
- **WHEN** the application runs in a Windows high-contrast theme
- **THEN** every state remains identifiable by its icon or label

#### Scenario: Accessible state
- **WHEN** a screen reader reads the item for modified user variable `JAVA_HOME`
- **THEN** the announced name includes `JAVA_HOME`, the scope and the state "modified"

### Requirement: Review pending changes
The review SHALL list every pending operation grouped by environment and scope with its before and after values
(raw and expanded), entry-level PATH differences, WSL file diffs, required elevation, and the expected effect
(new processes, new terminal, application or computer restart).

#### Scenario: Open the review
- **WHEN** the user presses Ctrl+S or chooses Review changes
- **THEN** the review lists all pending operations grouped by environment and scope with before and after values and expected effect

#### Scenario: Elevation summary
- **WHEN** the change set contains system-scope Windows operations and root-owned WSL file operations
- **THEN** the review states before applying that one UAC prompt and root access in the named distributions are required

### Requirement: Discard pending changes
The user SHALL be able to discard a single pending operation or all pending operations from the lists or the
review; discarding SHALL restore the displayed state and SHALL not touch persistent configuration.

#### Scenario: Discard one operation
- **WHEN** the user discards the pending edit of `FOO`
- **THEN** `FOO` shows its stored value again and the other pending operations remain

#### Scenario: Discard all
- **WHEN** the user chooses Discard all
- **THEN** the change set is empty and no registry value or file was written

### Requirement: Validate before writing
Applying SHALL first validate every operation (names, values, length limits, list formats, value types and
target writability) and SHALL write nothing when any operation is invalid, listing each problem with its
operation.

#### Scenario: Invalid operation blocks the apply
- **WHEN** one of three pending operations targets a WSL file that has become read-only
- **THEN** nothing is written and the review names that operation and the reason

### Requirement: Detect external modifications
Before writing, the system SHALL re-read every affected registry value and file and compare it with the state
captured when the edit started; if any differs, it SHALL abort before writing anything and show the original,
current and intended values.

#### Scenario: Registry value changed externally
- **WHEN** another program changed user variable `FOO` after the user started editing it, and the user applies
- **THEN** the apply is aborted before any write and the conflict shows the original, the current and the intended value

#### Scenario: WSL file changed externally
- **WHEN** `~/.profile` was modified by another program after it was read
- **THEN** the apply is aborted before any write and the conflict names the file

#### Scenario: Re-base a conflicting operation
- **WHEN** the user chooses to keep the intended change for a conflicting operation
- **THEN** the operation is recomputed on top of the current value and must be reviewed and applied again

### Requirement: Back up before writing
Before the first write of an apply, the system SHALL create an automatic backup of every affected scope and file,
and SHALL abort the apply without writing when the backup cannot be created.

#### Scenario: Backup precedes the write
- **WHEN** an apply succeeds
- **THEN** a backup created before the first write exists and the result report references it

#### Scenario: Backup fails
- **WHEN** the backup cannot be written, for example because the disk is full
- **THEN** the apply is aborted, nothing is written and the error explains that no backup could be created

### Requirement: Apply in the background with progress
The system SHALL run an apply as a background task that shows its current step (validate, check conflicts, back
up, write, verify, notify) while the user interface stays responsive, and SHALL not start a second apply until
the running one has finished.

#### Scenario: Progress during apply
- **WHEN** an apply that includes a WSL distribution is running
- **THEN** the current step is displayed and the window can still be moved, resized and scrolled

#### Scenario: Second apply
- **WHEN** an apply is running
- **THEN** the Apply command is disabled until it has finished

### Requirement: Verify written changes
After writing, the system SHALL re-read every changed value and file and compare it with the intended result, and
SHALL treat any mismatch as a failure of the apply.

#### Scenario: Verification mismatch
- **WHEN** a written value differs from the intended value when it is read back
- **THEN** the apply is treated as failed and rolled back

### Requirement: Roll back failed applies
If any write or verification fails, including a cancelled UAC prompt or a failed WSL command, the system SHALL
restore every target already written by the same apply to its captured original state and SHALL report which
operations failed and whether the rollback succeeded.

#### Scenario: System part fails
- **WHEN** user-scope operations were written and the elevated system-scope step fails
- **THEN** the user-scope operations are restored to their original values and the report names the failed operation

#### Scenario: WSL part fails
- **WHEN** Windows operations were written and the WSL operation for `Ubuntu` fails
- **THEN** the Windows operations are restored and the report names the failing distribution and file

#### Scenario: Rollback fails
- **WHEN** restoring an already written target also fails
- **THEN** the report lists the affected targets and offers to restore them from the backup taken before the apply

### Requirement: Recover after an interrupted apply
The system SHALL record an apply journal before the first write and remove it when the apply finishes; when a
journal is found at start-up, the system SHALL report the interrupted apply and offer to restore the pre-apply
state from its backup through the review, or to keep the current state.

#### Scenario: Crash during apply
- **WHEN** the application is terminated during an apply and started again
- **THEN** it reports the interrupted apply, listing the affected scopes and files, and offers Restore and Keep

#### Scenario: Restore after a crash
- **WHEN** the user chooses Restore
- **THEN** the restore operations from the pre-apply backup are shown in the review and written only after confirmation

#### Scenario: Keep after a crash
- **WHEN** the user chooses Keep
- **THEN** nothing is written and the journal is closed so the prompt does not appear again

### Requirement: Report apply results
After every apply, the system SHALL show a result report listing each operation as applied, failed or rolled back,
and for applied operations whether they are effective for new processes or need a new terminal, an application
restart or a computer restart; the last report SHALL stay available until the next apply.

#### Scenario: Successful apply
- **WHEN** an apply with Windows and WSL changes succeeds
- **THEN** the report lists every operation as applied with its effect, such as "new processes", "open a new terminal" or "restart running applications"

#### Scenario: Reopen the last report
- **WHEN** the user dismisses the report and later chooses Last result
- **THEN** the same report is shown again

### Requirement: Never modify configuration silently
The system SHALL change persistent configuration only after the user confirms an apply in the review or confirms a
restore or recovery, and SHALL never write configuration at start-up, on refresh, in the background or on exit.

#### Scenario: Start, refresh and exit
- **WHEN** the application starts, refreshes all environments and exits without an apply
- **THEN** every registry Environment value and every WSL start-up file is unchanged

#### Scenario: Explicit confirmation
- **WHEN** a feature such as a profile, a restore or a diagnostic fix produces operations
- **THEN** the operations only become pending and are written only after the user confirms Apply in the review
