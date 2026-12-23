# 0078. Undo, redo and the edit's history

## Context

[0047](0047-where-edits-live-and-what-the-sidecar-holds.md) made history a log of steps in the sidecar, Undo and Redo moving its end. It left these open:

- the step's exact contents;
- what merges into one step;
- the commands and events clients use;
- how a client names who made a change;
- how the log is stored beside the library's step 8;
- the order of the work.

The clients are the app's Undo, Redo and History tab (the wireframe's History frame), `apertrust-cli`, the assistant and MCP, batch edits and styles. Later come virtual copies, snapshots, several computers and the web client.

darktable 5.6.2, the reference ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), keeps a history list with `history_end`. It also keeps an undo stack in memory that holds the whole history and its end before each change. A click on a history item and a compress are among its operations (`src/common/undo.c`, `src/libs/history.c:664-686` and `:1297-1318`).

Its history item is exactly one module: its parameters, blend parameters and on/off (`dt_dev_history_item_t`, `src/develop/develop.h:34`). Applying a style, or copying or pasting history, adds one item per module, wrapped in one undo group (`dt_undo_start_group`, `src/common/styles.c:954`, `src/common/history.c:157`, `:200`, `:229`, `:971`). So one Ctrl+Z takes the whole group back, while the history lists each module.

Its history merges a module's consecutive changes (`_dev_add_history_item_ext`). Its undo merges a widget's changes within `darkroom/undo/merge_same_secs` (10 s), unless `review_secs` (2 s) have passed since the pipe finished the last (`src/develop/develop.c:1351-1370`, `:885`).

## Decision

**One log per virtual copy in the sidecar, undo records in the session's memory as darktable's, and one `History` fact for every client of a session.**

[history.md](../history.md) holds the design in full: the types, the sidecar's layout, the behaviour, the CLI and the plan. Planned, as the library's step 9.

- **A step is exactly one tool's change,** or one unowned operation's parameters, as darktable's history item. A step holds:
  - a 64-bit id;
  - a hybrid logical clock;
  - a `StepSource` (You, Auto, Style, Assistant or Default);
  - an optional note (a message id or an assistant's own text);
  - an optional batch id;
  - the tool with its **whole stored state after it**, an empty entry being the tool's reset state.

  The before is derived from the tool's previous entry and never stored. Planned ([0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo)): a step that changes the styles applied also holds their whole list, each style stored with the before states of its tools. A step that changes nothing else holds the list alone, with no tool. An entry's key leaves room for a layer and an instance (Phase 4).
- **A completed change touching several tools** (a preset row writing several, a `Step` whose commands write several; later styles and assistants) is a step of each tool. The steps follow the order the commands wrote them. Each carries the change's source and note, and they share one batch id, the session's, as darktable's undo group. A tool the change touched that no command named, as one tool turning another off, comes after them.

  One command on several photos, such as a style on the selection, gives every photo's steps one batch id. One Undo takes the batch back on every photo where it is still the last, while the session remembers the batch. After a restart it does so on the active photo alone ([0109](0109-a-style-on-every-selected-photo-one-batch-one-undo.md), planned).

  The History tab shows a batch as one closed group. Its line shows its note or how many tools, its range of numbers and its tools. It opens to its steps, a line a tool. A click on its line goes to its last step, as Undo moves it whole.
- **What merges:** darktable's undo rule, by target. A change merges into the step before it when all of these hold:
  - it is a change of one tool, of the same source, with no note;
  - it is on the target the step before changed. That is a control set or reset, a preset row applied, a picker's pick ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)), or an Adjust photo mode's scroll. Planned: its arrow keys, whose target is the photo mode ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md));
  - it is made just before that step, within 10 s of that step's start and 2 s of the first frame published that includes its last change.

  An Assistant step never merges, unless Settings › Assistants' Merge an assistant's quick changes is on. Then its changes merge by this rule, of the same client (`ClientId`), with the same note in place of none (planned, [0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)). A step of a batch never merges and is never merged into.
- **A tool turned on or off** (`Enable`, [0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)) is one step of its tool, its entry the tool's whole state after it, its values kept. Toggles of one tool in a row merge, with the tool's on state as their target. An `Enable` merges into the step before when that is an `Enable`'s step of the same tool. The rule above applies, but whatever the time, as darktable's history replaces its top item for the same module. It never merges into a step whose change dropped later steps, so Undo can still bring them back. A merged on/off step that ends where it began is dropped with its undo record, so a comparison leaves no step. An `Enable` and a control's change never merge.
- **Original** is end 0 and steps count from 1.
- **A photo opened with no history is given its default steps,** as darktable's `dt_dev_read_history_ext` gives a new raw its default modules and its workflow's auto-applied presets. Each default step has source Default, is of one of darktable's default modules, and is at its reset state. The steps follow darktable's history order for a new raw, as steps 1 to n, in three groups:
  1. the modules it has on by default with no on/off button (Raw Black/White Point, Demosaic, Input Colour Profile, Output Colour Profile);
  2. those with one (White Balance, Highlight Reconstruction, Orientation);
  3. those its default scene-referred workflow auto-applies (Exposure, Colour Calibration and the tone mapper, Dynamic Range).

  Each group is in the pipe's order. Any other tool, which no preset applies, Curves among them, has no default step. Opening writes nothing. Nor does a move among the default steps before the first change, which writes them with it. Once the log is in the file, a move among them is saved as any move of the end.
  - **Stable numbers:** a history that has steps is given none. A default tool a later build adds runs at its defaults with no step, and the steps keep their numbers. Every log Apertrust has written that holds default steps holds those of all three tools darktable's workflow applies. So the rule below, which leaves one of them not applied with no step up to the end, stands for them. Adding a tool to them is a change of the sidecar's format, with a migration ([0048](0048-the-apxmp-format.md)). It is not a default tool a later build adds.
  - **Version 1 and any history with steps but no default steps** are read as they are, with no default step added. Original shows every tool at its defaults. darktable likewise applies its auto-applied presets once in a history's lifetime (`DT_IMAGE_AUTO_PRESETS_APPLIED`, `_dev_auto_apply_presets`). One rule keeps every history's numbers.
  - **Undo's fallback stops above them,** above the last default step before the end, wherever it lies, as darktable's auto-applied items are no undo records; `GoTo` reaches 0 to n.
  - **A tool darktable leaves off until its workflow applies it** (Exposure, Colour Calibration and the tone mapper) is not applied while no step up to the end holds it, in a log that holds a default step. Its default step is then after the end, or dropped (below). Its operations are left out of the plan and it is reported off. darktable's photo shows the same below its auto-applied items, or without them, with its `DT_IMAGE_AUTO_PRESETS_APPLIED` flag set. A log with no default step, version 1's and any history with steps but none, shows the tool applied, as before.

    A tool darktable has on by default runs at its defaults below its step, as darktable's `dt_dev_pop_history_items_ext` resets it to `default_enabled`. So a click on step k shows the photo with the first k steps applied. This is the history's state at that step, and never an edit turning a tool off ([0032](0032-tools-off-until-first-touched.md)). Every reader of the file folds it from the log at its saved end, so thumbnails and exports render what the view shows.
  - **A default step is a step like any other.** It is the photo's starting point, which the person changes, resets, turns off ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)) or reverts as any step.

    A change with the end among the default steps drops the later steps, as any edit below the end does and as darktable's `_dev_add_history_item_ext` drops its items (`src/develop/develop.c:1191-1229`). Among the later steps:
    - It keeps only a step of a tool that is always on or on by default (Raw Black/White Point, Demosaic, Input and Output Colour Profile, White Balance, Highlight Reconstruction, Orientation) with no step up to the end. It moves that step below the end, before the change's steps. darktable likewise keeps an always-on or default-enabled module's item with no earlier entry, a person's among them.
    - It drops the rest, Exposure's, Colour Calibration's and the tone mapper's default steps among them (`:1215-1222`). Those tools are not applied after the change, as darktable's photo goes on without them.

    Its Undo brings the dropped steps back.

    Reset there is one step holding an empty entry for every tool, including those the kept steps hold. So every tool is applied at its defaults, and is available though the edit holds nothing. A tool's reset, and a tool's picker turned on there, are a step of their tool, which applies it. An override `apertrust-cli` applies to a saved edit there is such a change too.
  - **The History tab** numbers the default steps 1 to n and Original 0. It shows them as one closed group, Defaults, over Original, which opens as a batch's does. A click on the group's line goes to its last step. A click on a step inside it goes to that step. Shift-click opens its tool, as on any step.
- **Undo and Redo** take back and put back the session's undo records, as darktable's do. A record is one of these:
  - one change's steps added;
  - a batch's whole, as darktable's undo group, which Undo takes out of the log, bringing back any steps they dropped;
  - a `GoTo`;
  - a `Compress`, a `Truncate` or a `DiscardHistory`, which hold the log as it was.

  So Undo takes back a click on a step. After a click and an edit, which drops the later steps, it brings them back while the photo is open.

  The records live in the session's memory alone, as a done stack and an undone stack, cleared as the photo closes. The end moves only as a fallback:
  - Only when the done stack is empty does Undo move the end back over the step before it and the rest of its batch.
  - Only when the undone stack is empty does Redo move the end forward over the next step and the rest of its batch.

  Each such move is pushed onto the opposite stack as a record of the steps it crosses, named `Move::Steps`. The next Redo or Undo reverses it, and it clears no undone record.

  `GoTo` lands on any step, one inside a batch among them, as darktable's click on any item. Each move of the end, and each Compress or Truncate or its Undo or Redo, advances the copy's clock vector with a clock of its own.
- **Reset is the one exception, one step.** It is noted `history-reset`. It holds an empty entry for every tool it reset and, planned, the empty list of styles applied where the list was not empty. So the History tab shows one Reset line. It turns switched tools off ([0032](0032-tools-off-until-first-touched.md)) and keeps the log. It covers the Toolbar's Reset, Edit › Reset Edit and the History header's ↺.
- **Discard History…** is a command of its own, `DiscardHistory`, darktable's discard. It clears the history and resets the edit. This does what going to Original and then Compress does, since Compress at end 0 deletes the whole log. It is one undo record that takes the log back while the photo is open. It asks first, with Don't ask again (darktable's `ask_before_discard`, kept as `history.ask_before_discard`). It lives in Edit › Discard History… and the History section's ⋯ options menu. It is never a button in the History header, and never in the photo's right-click menu.
  - It is the one command allowed on an edit open for viewing only because of a `sidecar::Problem` ([0048](0048-the-apxmp-format.md)). It is never allowed on an edit a newer build wrote.
  - It warns first, so the person can keep a copy of the file. Then it writes a fresh log, and what the file held that could not be read goes with the old one. It ends the view-only state.
  - The fresh log is a new photo's default steps, then a step of each tool the edit holds as far as it was read. These steps share a batch, have source You and are noted `history-discard`, and the end is the last of them.
  - The default steps of the tools not applied in the edit as read come after the end. So nothing changes on screen, and Original stays the untouched photo.
- **Compress** is darktable's compress:
  - It keeps each tool's last entry up to the end and drops empty ones.
  - It takes the list of styles applied off every step kept. Where the edit's list is not empty, it writes the list on a list-only step of its own at the end (planned, [0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo)).
  - It drops every step after the end, the default ones among them (`src/common/history.c:1244-1255`).
  - It keeps a default step where it is its tool's last up to the end, as darktable keeps its module's item. The last step of Exposure, Colour Calibration or the tone mapper is kept the same way, empty or not, because that step is what applies the tool.
  - Where one of those three is not applied and no default step would be left, it keeps the last default step up to the end too, so the tool stays not applied.

  **Truncate** is darktable's Ctrl-click on it. It drops every step after the end, the default ones among them, and keeps the rest as they are (`dt_history_truncate_on_image`, `src/common/history.c:1348-1399`, its delete `:1366-1376`).

  Both live in the History section's ⋯ options menu, with no buttons under the list. They are Compress History and Truncate History, an item of its own ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)), offered where there is a step after the end.

  Neither changes what the photo shows at the end, as darktable keeps its auto-applied flag. The steps they drop were not applied, and a tool darktable's workflow applies stays not applied once its default step is gone. Only at end 0 do they drop every step, as darktable deletes the whole history. The photo, with no history, is then given its default steps again. Both are undoable while the photo is open and advance the copy's clock vector.

  Each takes an optional step, `Compress { up_to }` and `Truncate { after }`, as a History step's menu asks ([0091](0091-context-menus-places-and-tools-items-as-actions.md)). With a step, the end goes just after it, as `GoTo` puts it, and the log is rewritten there in the same undo record, so one Undo brings back both. A step not in the log is refused, as `GoTo`'s is. Without a step, they act at the end.
- **The rocker** on a step's line of a tool that is not always on is the header rocker's second control and the same rocker. It is a toggle of the tool's on state, sending `Enable { tool, on }` as the header's does ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)). The change is saved in the edit and followed by the export, and a step merges as the rocker's toggles do. While the tool is off, its lines are struck through. The rocker shows under the pointer or with the focus alone, never at rest. There is none on a step of an always-on tool, on a step after the end, on Reset's line, on a group's line or on Original. It sends no `Hide` (below), which stays view only, for H's planned peek.
- **Commands,** all on the edit but `Hide`: `Undo`, `Redo`, `GoTo { step }`, `Compress { up_to }`, `Truncate { after }`, `Reset`, `DiscardHistory`, `Step { source, note, commands }` and `Hide { tool, hidden }`.

  `Hide` is view state only, for H's planned peek (the History tab's rocker sends `Enable`, above).
  - It shows the view as if the tool were reset: off for a switched tool and at its defaults for every other. Its operation is kept, as its reset leaves it. A default tool the end leaves not applied stays out.
  - It is a momentary peek, never a toggle. A client sends `hidden` true as the peek begins and false as it ends. Nothing is kept once the photo closes or another opens.
  - While any tool is hidden, a tool's colour picker measures nothing, and its reading waits until all are shown. `PhotoMode` `On` for one is refused (`Hidden`), since it would read the view and write the edit ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)). The Colour picker's picker reads the frame shown and writes nothing, so it is untouched.

  `Step` takes only the edit's own commands and applies them in place, in order. It keeps the edit, its held coordinates and whether the writer has it put back, should one command be refused. It is refused whole, naming the failing index (`InStep { index, error }`). It refuses `Default` and a `Step` holding nothing before it touches the gesture under way.

  A gesture has one source. Only a change of its source and note goes on with it or takes it in. The app sends its changes of several commands, the tone equalizer's release and band reset, each on its one tool, as one `Step`. Batch ids are the session's.
- **One event:** `Event::History(History)`, a fact (`Fact::History`), whole each time, with its steps shared behind `Arc`s. It holds:
  - the steps, with their batch ids and changes before → after, the default steps among them;
  - the end;
  - what Undo and Redo would do: the steps of one change, or a batch's whole.

  It is sent as a photo opens, once per batch that changed the history (after `Values` and before `Frame`), and when a newer file is taken from disk.
- **The sidecar:** version 2's copy holds its steps and `apertrust:end`, the last applied step's id. Each entry is a tool as version 1 writes it. Version 1 reads as a step of each tool, sharing a batch, with ids hashed from its bytes.

  The target is conformance to ISO 16684-1:2019, as the XMP layer's is ([0050](0050-our-own-xmp-layer.md)). It revises ISO 16684-1:2012, whose text Adobe publishes free as the XMP Specification Part 1. Conformance means:
  - every namespace is declared with its URI;
  - each step's time is an XMP Date (`apertrust:when`, ISO 8601 with milliseconds in UTC) beside its counter and machine id;
  - a fixture holds this, which ExifTool and exiv2 read without error.

  There is no limit on steps, measured at 1,000.

  Switched tools ([0032](0032-tools-off-until-first-touched.md)) come before the log, as history relies on them throughout. Step 8's clock, in `apertrust-library`, comes before the log too, and so does its version 2 with one virtual copy before history is saved.
- **The CLI** works on the sidecar outside any session, through the same engine functions. One `edit` is one change: a step of each tool its flags write, sharing a batch. `history` lists, undoes, redoes, goes to a step, compresses, truncates and discards. The session takes a newer file before its own write, laying its unsaved steps on it.

## Options considered

- Compress History as a button under the list, with Ctrl-click (Cmd-click on the Mac) truncating, as darktable's. A modifier on a click has no menu or screen-reader equivalent, and the list keeps its room. The ⋯ menu's alternate item is the platform's own form of the same choice.
- Every default step kept, by a change with the end among them and by Compress and Truncate, wherever the end, so the Defaults group is always whole. The default steps are the person's starting point, to change and revert as any step. But darktable drops the auto-applied ones above the end. The tool such a drop leaves with no step stays not applied, by the presence rule, so the photo changes only as darktable's does.
- Every later step dropped by a change with the end among them, those of tools always on or on by default too. But darktable keeps an always-on or default-enabled module's item with no earlier entry, moved below the end. And the log keeps a default step, which tells a tool its workflow applies with no step apart from one in a history never given default steps.
- One step holding several tools, a change's or a style's. It is not darktable's history, whose items are one module each, grouped only in undo. A style or a paste would read as one line with nothing under it. darktable lists each module, and a batch's group opens to them.
- Undo as the end's move alone, with no records. It is one model in memory and on disk. But the steps an edit drops after a click on an old step are lost for good, at once, where darktable's Ctrl+Z brings them back.
- `Hide` skipping its tool's operation: it shows a tool as its reset leaves it, and the reset of a tool on by default leaves it on; a tool turned off, its operations skipped, is `Enable`'s (0115).
- The eye as a toggle of the view, a tool left hidden until shown again: a slider of the hidden tool then seems to do nothing. The eye toggles the edit's own on state instead, a slider's write turning the tool on (0115).
- The eye kept as a held peek of the view beside the rocker: two signs of a tool not shown, the edit's and the view's, that mean different things (0115).
- A tool's picker turned off as a tool is hidden: a momentary peek would end the picker the person was using.
- A tool's picker sampling the real edit's plan while a tool is hidden: a second pipe rendered beside the view for the peek's moment.
- The clock as one text value (`2026-03-14T14:02:11.120Z 0 5e1f22c9`): no other tool would read the step's time as a date.
- darktable's undo stack as the only undo, history in memory: undo lost on closing, against [0047](0047-where-edits-live-and-what-the-sidecar-holds.md).
- No merging. The wheel or the arrow keys make dozens of steps where darktable's undo makes one.
- On/off toggles merging by the 10 s and 2 s, or a merged one that ends where it began kept, as a control's. A comparison longer than 2 s, or any comparison, would leave lines in History that change nothing (0115).
- Merging as darktable's history items, by module until focus moves. One Undo would take back a whole run on a tool.
- Steps storing a delta, or before and after: a before stored twice, and deltas cannot migrate one at a time.
- A history event of deltas: against [0059](0059-one-event-system.md)'s whole facts, needing a replay for `Sync` and a merge in every client, for a topic smaller than a frame.
- Source and note on every edit command, or a session-wide current source: every command grows, a request on several controls still needs grouping, and two clients in one session would race.
- A client's batch id: clients could collide, and a batch must be one command.
- Discard History as Reset, one step with the log kept: darktable's discard clears the history, and an edit view-only because part of its history cannot be read needs a way to start the log afresh.
- Compress and Truncate that cannot be undone: against principle 3's "history and undo cover everything" and darktable.
- Truncate as a flag of Compress (`Compress { truncate }`): two operations of different effect under one name, where a command each reads beside `Undo`, `Redo` and `GoTo`.
- History in a version 2 of its own before step 8: moving it into `apertrust:copies` later would change how existing files read, against [0048](0048-the-apxmp-format.md)'s one fixed layout.
- The default tools as Default lines, derived, never stored and unnumbered: darktable numbers its default and auto-applied items, and a click on one goes there; without them as steps no step shows the photo before them.
- Default steps holding each tool's defaults for the photo: they would duplicate defaults that tool versions carry ([0048](0048-the-apxmp-format.md)); an empty entry is the tool's reset state already.
- A default step for Curves too: darktable leaves rgbcurve off and no preset of its applies it, so its history has no item of it.
- A default step added to a history that has steps, for a default tool a later build adds, as darktable's `_dev_add_default_modules` prepends a default-enabled module missing from any history it reads: every existing step's number would shift.
- Undo moving over the default steps: darktable's auto-applied items are no undo records.
- The end below a default step changing nothing, every tool at its defaults: a click on a default step would show nothing of it.
- The end stored as a count: it shifts when two logs join by clock (step 14). 32-bit step ids: a collision becomes likely across many joined logs.

## Consequences

- The engine gains `history`. Each part gains its piece:
  - the session gains its commands, undo records and `Event::History`;
  - the library gains the sidecar version 2's copies and steps;
  - the app gains Undo, Redo, the History tab and its changes of several commands as one `Step`;
  - the CLI gains `edit`'s step and `history`.
- The default steps:
  - The log gives a new photo's, the session as the photo opens.
  - The edit holds the tools not applied, which `edit::instances` leaves out and the values report off.
  - The saved log (9.5) holds them from the first change, never before. Its readers fold the tools not applied from its end.
  - Compress and Truncate (9.8) never change what the photo shows but at end 0.
  - Step 9.10 makes default steps ordinary steps. A change with the end among them, Compress and Truncate drop the steps after the end as darktable does, the default ones among them. A tool darktable's workflow applies, with no step up to the end in a log holding a default step, is not applied. The CLI's listing and moves follow.
  - The CLI's first `edit` of a photo with no history (9.9) writes them before its change.
  - `DiscardHistory` (9.8) leaves a photo with no history, given its default steps again, as darktable clears its auto-applied flag with the history (`src/common/history.c:54`).
- [0047](0047-where-edits-live-and-what-the-sidecar-holds.md) names a step's source and note, the end's id and the clock vector's moves; [0052](0052-comparing-two-copies-of-a-sidecar.md) compares each copy's latest clock, its clock vector included; [0031](0031-views-and-curves-of-the-same-stored-values.md) the tone equalizer's release as one `Step`; [0050](0050-our-own-xmp-layer.md) cites ISO 16684-1:2019 and gains a fixture with a history; the roadmap's step 9 lists its pull requests, 9.1 to 9.9, with step 8's parts 8.1 and 8.2 where history needs them.
- Auto, styles, batches, the assistant, snapshots, virtual copies, diverged logs and layers each add their steps when built, through `Step` and the entries' key. Styles go through `ApplyStyle` and `ClearStyle`, and their steps hold the styles applied ([0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo)). A picker's pick is a change the session makes itself, of source Auto ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)), but an agent's one-shot pick is of source Assistant with its request's note (planned, [0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)).
