# History and undo

## In short

### What history is for

Every change to a photo's edit makes steps of its history, one for each tool it changed, as darktable's history lists one item per module. A slider's drag, a preset, a reset and an assistant's request each make steps. Undo and Redo move through those steps, the History tab lists them, and the sidecar keeps them, so reopening a photo brings Undo back. The log of steps stores the edit, and the session folds it as a photo opens ([The log](#the-log)).

[Decision 78](decisions/0078-undo-redo-and-the-edits-history.md) records the design, with the options considered, on [decision 47](decisions/0047-where-edits-live-and-what-the-sidecar-holds.md)'s log of steps. Where edits live and the sidecar's other parts are in [library.md](library.md#sidecars). The session's other commands and events are in [session-protocol.md](session-protocol.md) and [events.md](events.md).

Every client of a session uses the same commands and `History` fact. The CLI's `edit` and `history` work on the sidecar outside any session, through the same engine functions ([What it serves](#what-it-serves), [The CLI](#the-cli)).

### The rules a change keeps

- **The log is the truth.** The edit is folded from it: each tool's entry at its last step among the first `end`, else its reset state. Nothing else stores the edit ([The log](#the-log)).
- **A step is one tool's change, with its whole state after it.** The before is derived, never stored, but for an applied style's ([Whole entries after, the before derived](#whole-entries-after-the-before-derived)).
- **One completed change makes a step of each tool it touched.** The steps share a batch id, the session's, so Undo and Redo move them whole. A change that changes nothing makes no step ([What makes a step](#what-makes-a-step), [A change of several tools](#a-change-of-several-tools)).
- **Merging follows darktable's undo.** A change merges into the step before it only with the same target, a source of You or Auto, no note and no batch. It must come within 10 s of the step's first write and 2 s of the frame that showed its last. An Assistant step never merges. A tool's toggle (`Enable`) merges into the toggle before it of the same tool on the same conditions but the times, and a run of toggles that ends where it began leaves no step ([Merging consecutive changes](#merging-consecutive-changes)).
- **Ratings, rejects, labels, keywords and metadata are never in a step.** The History tab never lists them. Undo takes them back through undo records of their own ([Its fields](#its-fields)).
- **An edit made with the end below the last step drops the later steps,** except those of tools always on or on by default with no earlier step, which move below the end. Undo brings the dropped steps back while the photo is open ([Behaviour](#behaviour)).
- **The default steps are the session's own.** A photo with no history is given a step of source Default for each of darktable's default modules. They are written with the first change, Undo stops above them, and a client cannot send `StepSource::Default` ([Original and the default steps](#original-and-the-default-steps)).
- **Undo records live in memory; the sidecar keeps the steps.** Only when a stack is empty, as after reopening, do Undo and Redo move the end through the saved steps, never over a default step ([Behaviour](#behaviour)).
- **A write never covers a newer file.** Before every write the writer compares the file with what the session last read or wrote. A newer file is taken in, and one this build cannot write over opens for viewing only ([A newer file on disk](#behaviour)).
- **The session owns batch ids and the Assistant source.** A client never makes a batch id. The session sets the source of every `Step` from an agent's connection to Assistant, so no agent's change is recorded as the person's ([Commands](#commands)).
- **Commands on the edit end a gesture under way** and are refused on a photo open for viewing only or not yet live. `DiscardHistory` on an unreadable edit is the exception ([Commands](#commands)).
- **The sidecar is written in one fixed layout,** in XMP that ExifTool and exiv2 read whole, and a file in that layout reads and writes back byte for byte. An unknown field or an unreadable value makes the edit view-only rather than lose it ([In the sidecar](#in-the-sidecar)).

### The main parts

| Part | What it is |
| --- | --- |
| Log | A virtual copy's steps in order, with its **end**, how many apply (`history_end`); `apertrust_engine::history::Log` ([The log](#the-log)) |
| Original | End 0, the photo before its default steps; steps count from 1 |
| Step | One tool's change: `id`, `clock`, `source`, `note`, `batch`, `change` and `styles` ([A step](#a-step)) |
| Batch | The steps of one change of several tools, one `BatchId`, moved whole by Undo and Redo |
| Default steps | A new photo's steps of source Default, shown as the Defaults group ([Original and the default steps](#original-and-the-default-steps)) |
| Undo record | What one command on the history changed, kept in the session's memory, in a done and an undone stack ([Behaviour](#behaviour)) |
| The fallback | Undo and Redo moving the end through the saved steps when a stack is empty |
| Styles applied | The list of styles on the edit, newest first, folded with the log ([The styles applied](#the-styles-applied)) |
| `History` | The event that sends the whole topic: steps, `end`, and what `undo` and `redo` would do ([The `History` event](#the-history-event)) |
| `Move` | What Undo or Redo would do: `Steps`, `GoTo`, `Compress`, `Truncate`, `DiscardHistory`, `Field`, `Metadata`, `CopyName` |
| `Clock` | A step's hybrid logical clock, and the copy's clock vector in the sidecar |
| `.apxmp` version 2 | The sidecar that holds each virtual copy's log, end and clock vector ([In the sidecar](#in-the-sidecar)) |

### How a change becomes a step

1. A client sends a command on the edit, such as `SetControl { done: true }`, a preset, `Reset` or a `Step`. The session ends any gesture under way first ([Commands](#commands)).
2. The session makes a step of each tool the change touched, in the order written, with a batch id where there are several. It merges the change into the step before it where the merge rules hold, which adds no undo record ([What makes a step](#what-makes-a-step)).
3. The step is added to the log. Steps after the end are dropped first, and the end moves to the new step. The session adds an undo record, folds the edit and renders it.
4. The session hands the log to the edit writer, which writes `.apxmp` version 2 after checking for a newer file. It sends `Event::History` after the batch's `Values` and before its `Frame` ([In the sidecar](#in-the-sidecar)).
5. Undo takes back the newest done record and puts it on the undone stack. Only with no done record does it move the end back over the step before it and the rest of its batch. Redo is the reverse.

### Which crates and modules hold it

- `apertrust-engine`'s `history` (`crates/engine/src/history.rs`) holds the log, steps, fold, merge, compress, truncate and the default steps. Its `session/history.rs` holds the commands, the undo records and the merge clocks, and `session/styles.rs` the styles applied.
- `apertrust-engine`'s `sidecar` reads and writes steps with the tool definitions. `apertrust-library`'s `sidecar` and `clock` hold version 2's text layer and the clocks ([Where the code lives](#where-the-code-lives)).
- The app's `history`, `actions`, `menus` and mirror draw the History tab and the Edit menu, and `apertrust-ui` holds `Section` and `Rail`.
- `apertrust-cli`'s `edit` and `history` (`crates/cli/src/history.rs`) work on the sidecar directly ([The CLI](#the-cli)).

### Built and planned

- **Built:**
  - the log and its undo records, `GoTo`, `Step`, merging and saving in the sidecar;
  - the newer file taken in, the default steps, `Compress`, `Truncate` and `DiscardHistory`;
  - the History tab with its groups, rocker and step menu, and Edit › Undo and Redo;
  - `Hide`, the styles applied, and a style or a copied edit on every selected photo as one batch;
  - the CLI's `edit` and `history` ([Status](#status)).
- **Planned:**
  - an assistant's steps, their merge setting and the agent's own Undo and Redo with MCP (Phase 6, decision 108);
  - H's peek sending `Hide`, and the 1,000-step measurements over SMB to the NAS;
  - darktable's auto-applied presets as default steps (Phase 3);
  - virtual copies' own logs (step 11), diverged logs (step 12) and snapshots (step 16);
  - layers' entries and their eye (Phase 4), and Undo of a batch across photos after a restart ([The plan](#the-plan)).

### Checking a change

- `cargo test -p apertrust-engine history` runs the log's and the session's history tests. `cargo test -p apertrust-engine sidecar` runs the engine's sidecar tests, the crash test among them. Each part's tests are listed under [Tests](#tests).
- `cargo test -p apertrust-library sidecar` and `cargo test -p apertrust-library clock` run the text layer and the clocks. `crates/library/tests/sidecar_fixtures.rs` reads `crates/library/tests/fixtures/xmp/version-2-history.apxmp` back byte for byte and, where installed, through ExifTool and exiv2.
- `cargo test -p apertrust history_tab` and `cargo test -p apertrust undo_redo` run the History tab's and the Undo and Redo tests of the app. `cargo test -p apertrust-cli history` runs the CLI's.
- `cargo test --release -p apertrust-engine a_1000_step_log -- --ignored --nocapture` times a 1,000-step log, and the ignored test `the_fact_s_budgets` times the `History` fact.

## Details

### Status

- [Decision 78](decisions/0078-undo-redo-and-the-edits-history.md) records the design, with the options considered, on [decision 47](decisions/0047-where-edits-live-and-what-the-sidecar-holds.md)'s log of steps.

**Built:**

- **Step 9.1:** the log in the session's memory, each completed change a step of each tool it touched, several sharing a batch id that Undo and Redo move whole. Also `Reset` as one step, `Undo` and `Redo` with the undo records, and `Event::History`.
- **Step 9.2:** `GoTo` with its undo record, and `Step` with its refusals and the gesture taken in. The app sends the tone equalizer's release of several bands and its reset of the nine as one `Step { source: You }`.
- **Step 9.3:** merging consecutive changes by target, darktable's 10 s and 2 s, timed from when each command was sent and each frame published.
- **Step 9.4:** Edit › Undo and Redo and their keys in the app, enabled from the mirror's `History` and naming what they would do.
- **Step 9.6:** the History tab's list, with these parts:
  - a click going to a step or Original, Shift-click opening tools, and Reset in its header;
  - a tool this build does not know, listed by its stored name;
  - what each line says changed;
  - a batch as a closed group, day headings, a tree's keys and the header staying at the tab's top.
- **Step 8.2:** version 2's text layer, `sidecar::Edits`, with its fixture, and a version 1 file read through it as a step of each tool, sharing a batch.
- **Step 9.5:** the log saved in the sidecar's version 2 with its end and the copy's clock vector. Reopening a photo shows every step, and Undo and Redo go on through their fallback. The rest of it:
  - a newer file taken in before a write;
  - an edit with a `sidecar::Problem` open for viewing only, with a caption of its own;
  - `apertrust-cli edit` adding a step of each tool it writes.
- **The default steps:** a photo with no history is given a default step of each of darktable's default modules, written with the first change. Undo stops above them, `GoTo` one shows the photo with the first k applied, and the History tab's Defaults group numbers them ([Original and the default steps](#original-and-the-default-steps)).
- **Step 9.7:** `Hide` and `ToolState::hidden`, the live frame showing a tool as if reset, kept for H's planned peek.
- **Decision 115's step 115.3:** the History tab's rocker, a toggle of the on state of a tool that is not always on. It is the header rocker's second control and sends `Enable` as it does, with its lines struck through while it is off ([decision 115](decisions/0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)).
- **Step 9.8's engine half:** `Compress`, `Truncate` and `DiscardHistory` with their undo records. A log they leave with no step is given the default steps again, and the file is then written with none. `DiscardHistory` starts afresh an edit open for viewing only because of a `sidecar::Problem`.
- **Step 9.8's app half:** the History section's ⋯ options, with these items:
  - Compress History, asking first where the History end is not at the last step;
  - Truncate History, an item of its own (decision 93);
  - Create a Style…, which opens its dialog ([gui.md](gui.md#creating-a-style));
  - Discard History…, also in Edit › Discard History…, asking first with Don't ask again (`history.ask_before_discard`), and available too on an edit view-only because of a `sidecar::Problem`.
- **Step 9.9:** `apertrust-cli edit --note` and `apertrust-cli history`, listing the history and moving it on the sidecar by the session's rules ([The CLI](#the-cli)).
- **Decision 91:** a History step's menu with Go to Step, Show Tool, Compress up to Here and Truncate after Here. The last two are `Compress { up_to }` and `Truncate { after }`, which rewrite the log at a step in one undo record.
- **Decision 106:** the engine's half of the styles applied: `ApplyStyle` and `ClearStyle`, the list on `Step::styles`, folded, compressed, written, read and rebuilt on a newer file with the log, and `Values::styles` ([The styles applied](#the-styles-applied)). Also the Styles tool ([gui.md](gui.md#the-styles-tool)).

**Planned:** the rest of the library's step 9 follows, with the items [The plan](#the-plan) lists under "Later, with their features".

### What it serves

| Client | What it needs |
| --- | --- |
| The desktop app | Edit › Undo and Redo and their keys, naming the step ("Undo Exposure"); the History tab; Reset in its header as a step |
| `apertrust-cli` | `edit` adding one change, a step of each tool it writes; `history` to list, undo, redo, go to a step, compress, truncate and discard |
| The assistant and the MCP server | One `Step` per request that edits, a step of each tool it writes, sharing a batch id, one Undo for all, a one-shot pick `PhotoMode(Once)` alone, which no `Step` holds, split in two only where the person's command comes before its reading ([pickers.md](pickers.md#a-one-shot-pick)), carrying its source and a note on what it did, never merged but by the planned setting; Undo and Redo of its own newest change alone (principle 8; decision 108; [ai.md](ai.md), [session-protocol.md](session-protocol.md#history)) |
| Batch edits | A style on every selected photo (decision 109, built) and a copied edit on it, `ApplyEdit` (built, the app's Copy Edit and Apply Edit): a step of each tool on each photo, sharing a batch id, one Undo for all (decision 37) |
| Later | Virtual copies and snapshots (the library's steps 11 and 16), several computers (steps 8 and 12), the web client over the session protocol (decision 58) |

Every client of a session, the app, MCP and later the web client, uses the same commands and draws the same `History` fact. The CLI's `edit` and `history` work on the sidecar outside any session, through the same engine functions ([The CLI](#the-cli)).

### The History tab

The wireframe's History frame, which the API serves:

- one line per step, newest first, a batch's as one closed group, then the Defaults, a closed group of a new photo's default steps, then Original at the bottom;
- a heading over each day's steps, from their clocks, in the interface's language (CLDR's long month and day):
  - "Today", "Yesterday, 12 November", then the date alone, "10 November", with its year where it is another year's;
  - steps whose time is unknown, as a version 1 edit's whose file's time was unknown, have no heading over them at the top, and "No date" under a day's steps, never the newer day's heading;
- a step's line names its tool, as darktable's history lists each item's module:
  - darktable's label follows the name after a •, and a layer after a ·;
  - a batch's steps each have their own line inside its group;
  - a step with a note, a style's or an assistant's, still names its tool, as darktable's item does, with its note in its tooltip;
  - Reset's one step reads Reset, and a step holding the styles applied alone reads its note, "Clear Warm film" or "Styles applied";
- what changed, after the tool's name in the small secondary text. The control comes with a direction, and its values before and after are left to the tooltip:
  - one number reads its label and an arrow for which way it went ("Shadows ↑", "Strength ↓"), the arrow alone where the control is the tool's own, as Exposure's slider ("↑"), and no arrow where it did not move;
  - any other control, a curve, a choice, a toggle, or one kept, released or set by Auto, reads its label alone, nothing where it is the tool's own;
  - several controls read how many ("3 controls");
  - a tool that sums up its own steps says that in place of the control, for a step that writes one of its controls. It is worked from the tool's values after the step on the photo's context with the tool's stage (`ProcessingTool::summary`). Crop says the window's size in full-size pixels, before any resize an export makes ("4179 × 2786", `tool-crop-summary`). It does so for a drag's, a slider's and an Aspect option's step alike. A step that only turns it on or off reads as any other;
  - Reset, a default step and a tool this build does not know read nothing;
  - the text is cut with … at the panel's width;
- a source tag only where it is not the person's own: Auto, Style or Assistant at the line's end; You and Default only in the tooltip;
- a rail down the lines' start: a dot a step, and Reset's glyph on Reset. The end is a larger filled dot in the strong text on the chosen band, told apart by its shape as well as its colour. The steps after the end are hollow on a dashed rail, with no accent;
- under the steps after the end, the undone mark: "↑ 2 undone · your next edit replaces them", the steps themselves in the secondary text, not the disabled, as lines that still take a click;
- **a batch**, one change's steps on several tools, which Undo and Redo move whole, is one closed line, a group:
  - the line shows, after a chevron:
    - its note (a style's name, an assistant's own words) or how many tools ("3 tools"), in the medium weight;
    - its numbers as a range centred in the numbers' column ("3–5");
    - its tools' titles in the small secondary text;
    - its source's tag;
    - a square on the rail, the end's larger and ringed, an undone one's hollow;
  - its tooltip gives each step's rows under its tool's title, then its note, who and when;
  - the chevron, or →, opens it, with its steps under it indented by the chevron's width, each with its number and no tag. A click on the line goes to its last step, as Undo moves it, and a click on the chevron only opens or closes it;
  - while closed, the line is the end's where the end is its last step or inside it, and its square is the end's. With the end inside it the undone mark goes under it, counting its undone steps out of sight with any over it;
  - it opens itself when the end lands inside it, under its last step, as Undo, Redo or another photo's history may leave it;
  - the app keeps which groups are open while it runs, and never saves them;
- a tooltip with each change, before → after, who made it and when (date and time). A step made on another computer also names that machine ("You on Studio Mac · 14/03/2026, 14:02"), with the library's step 12, which brings machines' names. Until then the tooltip shows who and when alone:
  - a small table with a row for each control the step changed: its label, its value before, an arrow and its value after. The columns line up down the rows, and the values are right-aligned in the small text a slider row writes its value in. It has no tool's name, which the line names. Reset's, the one step of several tools, has the tool's title over each tool's rows;
  - then who and when, apart, on a line of their own in the secondary text ("You · 21/10/2026, 17:52"), a step's note before them ("Brighter shadows · Assistant · 21/10/2026, 17:52");
  - a default step's tooltip is that last line alone: "Default" and its time;
  - screen readers hear it as plain text in the same order, each line's description: "Exposure, +0.700 EV to +1.200 EV; You, 21/10/2026, 17:52";
  - each value is written as its row writes it, as darktable's history tooltip writes the slider's text: its decimals, its sign where the range spans zero, its unit, a choice's option, On or Off, a curve's count of points. A control whose value stayed says it was kept, released or set by Auto. A step that turns its tool on or off has a row of its own ([decision 115](decisions/0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)): "Applied" (`history-applied`), the tool's on state before → after, Off or On. It comes before its controls' rows, so an `Enable`'s step, which changes no value, says what it did. There is none where the state stayed as it was;
  - the date and time are the local clock's, in the interface's language, CLDR's short date with the year whole and the time to the minute;
- a click on a step goes to it: the later steps go grey, and the next edit drops them. A click on the end's line changes nothing, as darktable's on its active item, and a click on Original goes to end 0;
- Shift-click on a step, a default step among them, opens its tool, as darktable's does, Reset's its first tool the app knows;
- a right-click on a step, a default step among them, or a Control-click on the Mac, opens the step's menu, the app's own (decision 91): Go to Step and Show Tool, a line, then Compress up to Here and Truncate after Here. Each is the History command it names with the step as its target:
  - Go to Step is the click's `GoTo`, and Show Tool is what Shift-click does;
  - Compress up to Here and Truncate after Here are `Compress` and `Truncate` with the step. They put the end just after it and rewrite the log there in one move, as going to it and choosing ⋯'s Compress History or Truncate History would, which one Undo takes back whole. Each asks first where it drops steps, as ⋯'s items do: Compress up to Here where steps follow its step, as Compress History does where the end is not at the last step (see Compress History under the app below);
  - each item says in its tip what it does;
  - Go to Step is disabled on the end's line;
  - Compress up to Here is disabled where ⋯'s Compress History is, with none of the person's own steps in the log and no step after the end (Go to Step then does what it would), and where the platform shows no alert on a step with steps after it;
  - Truncate after Here is disabled with no step after it;
  - the three that change the edit are disabled while the photo takes none, not live or open for viewing only, and Show Tool still opens the tool;
  - a group's line and Original have no menu;
- a rocker on a step's line of a tool that is not always on, switched or on by default ([decision 115](decisions/0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)). It is the header rocker's second control, the same rocker in the same states, a toggle of the tool's on state:
  - a click, or Space or Enter while it has the focus, sends the same `Enable { tool, on }`, saved, followed by the export. It is undone as any step and merges as the rocker's toggles do;
  - it shows only under the pointer or with the focus, the tool on or off, and none at rest. A tool that is off is told by its name struck through on its lines;
  - there is none on a step of an always-on tool, on a step after the end, on Reset's line, a group's line or Original;
  - while the photo takes no edits it shows the state and takes no click;
  - a right-click on it, or a Control-click on the Mac, opens the step's menu as on the rest of the line;
  - to screen readers it is the header's rocker, "Apply <Tool>", its pressed state the tool's on state, described by the tool's state;
  - it sends no `Hide`, which stays for H's planned peek;
- the History section's ⋯ options menu holds Compress History and Truncate History, each an item of its own (decision 93). They come after darktable's button and its Ctrl-click ("create a minimal history stack which produces the same image / ctrl+click to truncate history to the selected item", `src/libs/history.c:139-142`). Their tips say what each does. Compress History asks first where the end is not at the last step, since it then drops the steps after it. Then come Create a Style…, also in Edit, and Discard History…, never in the photo's right-click menu. There are no buttons under the list, and Reset is in the header, as a step.

**Numbers.** Original is 0 and the steps count from 1, so the step numbered `end` is the last applied, matching `History::end`. A batch's line carries its steps' range, and so does the Defaults', a new photo's default steps, 1 to n.

**The default steps** are one closed group over Original, with a gap over it. It reads "Defaults", how many tools ("10 tools every photo runs") and their range ("1–10"), with a square on the rail. It opens as a batch does, to their lines, numbered, last added first, Raw Black/White Point just over Original, as darktable lists the modules it adds to a new photo, with no tag. A click on the Defaults' line goes to its last step, as a batch's does, and a click on one inside it goes to that step, showing the photo with the default steps up to it applied. Shift-click opens its tool, as on any step. Original, 0, is chosen at end 0, every step greyed, the default steps among them, and a click on it there changes nothing.

**Opening a tool** chooses the first tab that lists it, opens its section and scrolls it into sight, as darktable's Shift-click switches to the module's group and expands it. A tool no tab lists, as an operation's unowned parameters or a newer build's tool, opens nothing.

**Keys and screen readers.** The list is a tree:

- **Moving:** ↑ and ↓ move between the lines shown. → opens a closed group and goes into an open one. ← closes an open group and goes from a line inside one to its group's. Home goes to the newest line and End to Original. None of them leaves the list.
- **A key with nothing to do** keeps the focus where it is: → on a line with nothing inside, or ← on a top line or a closed group.
- **Acting:** Enter does what a click does and Shift+Enter what Shift-click does. Shift+F10 or the Menu key on a step opens its menu under its line.
- **To screen readers** the list is a tree named History. Each line is an item named by its number, its name and what changed in words, with its values before and after ("Step 3: Exposure, +1.200 EV to +0.950 EV"), never an arrow. A batch's is named by its numbers, name and tools ("Steps 3 to 5: Warm film, Colour Balance, Grain, Vignetting"), and the Defaults' by its name and how many. Each is described by its tooltip.
- **Groups and levels:** a group's line is expanded or not, and the lines inside it are a level down, in a group of their own. Each line says where it is among its level's, "2 of 6", a group's lines among their group's, counting lines alone.
- **A group's line** offers Expand while closed and Collapse while open, which open and close it. Its Click goes to its last step, as a click on the line does, never opening it. A step's line offers ShowContextMenu, which opens its menu.
- **The rest:** the day headings are never focused. The undone mark is a note between lines ("2 undone: your next edit replaces them"). A later step's description says first that it is not applied, and the end's line is selected.

**The header** stays at the top of the tab while a history longer than the panel scrolls under it, a hairline and a soft shadow under it while it does. Whenever the end moves, by a click, Undo or Redo, or another photo's history comes, its line is scrolled into sight.

### The log

Each virtual copy of a photo has one log: its steps in order, and its **end**, how many of them apply, darktable's `history_end`. End 0 is Original.

**The edit is folded from the log:**

- for each tool, its entry at its last step among the first `end`, else its reset state, which is its defaults for the photo and off when it is switched ([decision 32](decisions/0032-tools-off-until-first-touched.md));
- the styles applied to it: the list at the last step among the first `end` that holds one, else none ([The styles applied](#the-styles-applied)).

Nothing else stores the edit. The session folds it as a photo opens and keeps it in step with each change, and export, thumbnails and the index read the same fold.

The log is the engine's (`apertrust_engine::history`): `Log`, `Step` and the functions that add, fold, merge, compress (`Log::compressed`), truncate (`Log::truncated`) and start an unreadable history afresh (`Log::afresh`), plain data, used by the session and by `apertrust-cli`, Undo's and Redo's fallback among them (`Log::undo_end`, `Log::redo_end`). The sidecar's text layer (`apertrust_library::sidecar`, [decision 54](decisions/0054-four-layers-for-the-librarys-code.md)) holds the steps as strings, knowing no tool's meaning.

### A step

#### Its fields

| Field | Type | What it holds |
| --- | --- | --- |
| `id` | `StepId`, 16 hex digits | Random, 64 bits, so two logs joined step by step (step 14) do not collide; drawn again on a clash within its log |
| `clock` | `Clock` | The hybrid logical clock of its last change: UTC milliseconds, a counter and the machine id (decision 47; `apertrust_library::clock`, built with step 8's first part). The tooltip's when, and from step 12 its machine's name, from a library's `.apertrust/machines/` or, in folder mode, "another computer" |
| `source` | `StepSource` | `You`, `Auto`, `Style`, `Assistant` or `Default`, and, planned, `Darktable`, a darktable edit imported, noted "Imported from darktable" (decision 51), its note's arguments carrying each module left out or reordered with its reason, the line's standing note and its tooltip's list: the tooltip's who and the line's tag |
| `note` | `Option<Note>` | `Note::Message`, Apertrust's own words as a message id with its arguments, worded by the client with Fluent ("Applied from IMG_2041", `history-reset`); or `Note::Text`, an assistant's or script's own words, stored as written and never translated |
| `batch` | `Option<BatchId>`, 16 hex digits | The session's, shared by the steps of one change that touched several tools; a style's on each of its steps, one step's too, and by every step a style on several photos makes on each (decision 109) ([A batch on several photos](#a-batch-on-several-photos)); `None` for a change of one tool but a style's |
| `change` | `Change` | `Change::Entry`: the one tool it touched with its whole stored state after it, its version, its controls set, its marks and whether it is on, as version 1 writes a tool, or an unowned operation's parameters likewise while `Set` exists; or `Change::Reset`: an empty entry for each tool and operation Reset reset; or `Change::None`: no tool, for a step that changes the styles applied alone |
| `styles` | `Option<Vec<AppliedStyle>>` | The whole list of styles applied after the step, where the step changed it; `None` where it did not ([The styles applied](#the-styles-applied), [decision 106](decisions/0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo)) |

- **An empty entry** is the tool's reset state: its defaults, or `off` for a switched tool (decision 32).
- **Never in a step:** the rating, the reject, the colour labels, the keywords and the metadata fields, the photo's current values kept beside the history, each with the clock of its last change ([decision 110](decisions/0110-the-metadata-tool-groups-after-exif-and-iptc-metadata-as-values-beside-the-edit.md)). The History tab never lists them, and Reset, `GoTo`, Compress, Truncate and Discard History never touch them; Undo takes them back through an undo record of their own (below).
- **Room for layers** (Phase 4, [decision 34](decisions/0034-layers-masked-tool-instances-in-a-fixed-order.md)): an entry's key, a tool id today, gains a layer and an instance, as darktable keys its history by operation and `multi_priority`. A line then names the layer after a ·; nothing else in the step changes.

#### Whole entries after, the before derived

A step stores each tool's **whole state after** it, never the change alone:

- an entry migrates on its own when its tool's version rises ([decision 48](decisions/0048-the-apxmp-format.md)), where a delta could not be read without the steps before it;
- the fold is a lookup of each tool's last entry, with no replay;
- Compress keeps whole entries, so nothing it keeps depends on what it dropped;
- a step can be laid on another log as it is, which the session does when it takes a newer file ([Behaviour](#behaviour)), its list of styles applied rebuilt there ([The styles applied](#the-styles-applied)).

**The before is derived, never stored:** a step's before, for a tool, is that tool's entry at the previous step that touched it, else its reset state. Stored, it would be a second truth beside the log. After Compress, a kept entry's before is the reset state, as darktable's compressed history shows it. The one state before that is stored is an applied style's, in the list a step holds ([The styles applied](#the-styles-applied)): Clear must put back what a tool held before the style after Compress too, and after it the derived before would be the reset state.

The tooltip compares the two, control by control: each control whose value or mark changed, before → after.

#### The styles applied

Built: in the engine, `history::AppliedStyle` and `StyleTool`, and the Styles tool that lists them and sends the commands ([gui.md](gui.md#the-styles-tool); [decision 106](decisions/0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo), which describes the list and Clear). The edit remembers the styles applied to it, newest first. Each holds its name, its file name and, for each tool it set, that tool's whole state before and after it, so that Clear can put back the tools that still hold the style's values. The list is one more part of the log:

- **A step that changes it holds it whole after it,** in `styles`:
  - the last step of an `ApplyStyle`'s or a `ClearStyle`'s change, a style applied again that leaves the list as it was among them, so a newer file taken in replays it;
  - Reset's, Replace's among them, which holds the empty list only where the list was not empty, so a photo Reset with no style applied holds none;
  - a change that moves the list and no tool is one step of its own, `Change::None`, its line reading its note, written with an empty `apertrust:entries` ([In the sidecar](#in-the-sidecar)). A Clear whose tools have all changed since is one, and so is a style applied again whose tools hold its values already.
- **The fold** takes the list at the last step up to the end that holds any list, else none. So Undo, Redo, `GoTo`, Undo's fallback after reopening and Truncate move it with the tools, with nothing of their own. Undo of a style's change puts the list back as it was before it, taking a newly applied style off and a re-applied one back to its earlier place and before state. Redo puts it back. Going to a step inside the style's batch shows the list before it.
- **The same style** is matched by its file where either the item's or the applied style's file is a built-in's, `builtin:<id>`. The two are the same style only where both files are the same. It is matched by name only where neither is a built-in's (`AppliedStyle::is`, the library's `sidecar::same_style`, [decision 109](decisions/0109-a-style-on-every-selected-photo-one-batch-one-undo.md#one-batch-across-photos)). The rule holds in these places:
  - applying it, a built-in matched taking the name sent;
  - laying the session's list on a newer file's;
  - reading a list, where the same style twice in one is a `sidecar::Problem`;
  - so a built-in applied again in another language moves to the top rather than being listed twice, and a person's style named as a built-in is never taken for it;
  - Clear names the item by its name and file, `ClearStyle { name, file }`, matched by the same rule, and takes that item alone off the list.
- **Reset,** and Replace, which resets first, empty it:
  - a change that resets the whole edit, a Replace among them, always records its Reset step, an empty one where it reset no tool. So the log says the edit was reset, and a newer file it is laid on reads each tool's before state as the Replace's own application recorded it: a new photo's edit, Dynamic Range on the method the Default tone mapper named as the Replace was applied, whatever it names as the file is taken in. The step holds the emptied list only where the list was not empty;
  - after a Replace each tool's before state is a new photo's, its reset state but Dynamic Range's, on the Default tone mapper's method ([decision 142](decisions/0142-dynamic-range-one-tool-with-a-method-row.md)), so Clear leaves those tools as the Replace began. On several photos the batch's notice counts those whose method the reset moved, where the style sets no Dynamic Range ("Warm film applied to 40 photos; 12 moved from AgX to Sigmoid, the default tone mapper"; `BatchEvent::Ended`'s `moved`);
  - Discard History leaves no step, so none.
- **Compress** takes the list off every step it keeps. Where the edit's list is not empty, it writes the list on a list-only step of its own, `Change::None`, source Style, noted `history-styles-applied` ("Styles applied"), after the last step it keeps up to the end, the end then on it. Keeping the step that held the list would keep its tool's entry over a later one Compress drops, a reset among them, and change what the photo shows. A log whose end is already on such a step holding the edit's list keeps it as it is. A style cleared before Compress stays cleared.
- **Steps laid on a newer file** have their lists rebuilt, the session's changes of the list replayed in order onto the list at the newer log's end ([decision 106](decisions/0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo)):
  - every Reset step laid empties it, whether or not it stores a list;
  - a step that stores a list replays what it differs by from the list before it: a style added or moved to the top is put at the top, and a style cleared is taken out. An `ApplyStyle`'s step, noted `history-style`, replays the style it applied even where its item and place are as they were;
  - Compress's list-only step, whose log holds no list before it, replays what it differs by from the list the file held as the session last read or wrote it. A style applied since is put at the top, each tool's state before it the joined log's just before the last step laid that set it. One cleared since is taken out, and the rest keep the newer file's place and record. The step is not laid where the list was empty, and stays so;
  - a replayed style stays at the top with the session's after states. Each tool's before state is what that tool holds in the joined log just before the step that first set it for this item. A tool a later application did not set keeps the earlier item's whole state, its after included, as the newer file left it, not what the session recorded. For example, the session sets X from 0 to 1 by applying A while the newer file set X to 2, and A's before for X is 2;
  - so the styles the other side applied stay listed beside the session's, the steps laid on its log after its end.

#### What makes a step

One completed change makes a step of each tool it touched: a gesture ending with `done`, a reset, a preset or a `Step`, a control's quick repeats merged into one ([below](#merging-consecutive-changes)). On the edit's own rules (decisions 28 and 42):

| Command | Step |
| --- | --- |
| `SetControl { done: true }`, with the gesture's `done: false` changes before it | One, its tool's |
| `SetControls`, `ResetControl`, `Keep`, `ApplyPreset`, `SetTool` | One, its tool's |
| `Compute { tool, compute }` ([decision 107](decisions/0107-packed-lines-one-line-row-with-end-items.md)) | One, its tool's: the `SetControls` it becomes |
| `ResetTool` | One, its tool's entry empty |
| `Enable { tool, on }` ([decision 115](decisions/0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)) | One, its tool's, its entry the tool's whole state, its values kept; toggles of one tool in a row merged into one, dropped where it ends where it began ([below](#merging-consecutive-changes)); none where the tool is so already |
| `Reset` | One, with an empty entry for every tool the edit holds at the end, switched tools going off (decision 32), and the note `history-reset`; the edit goes back to a new photo's, Dynamic Range on the Default tone mapper's method ([decision 142](decisions/0142-dynamic-range-one-tool-with-a-method-row.md)); where that method is not AgX and Dynamic Range held anything else before, a step of Dynamic Range after it, in its batch |
| `Step { source, note, commands }` | One for each tool its commands write, in a batch where there are several |
| `ApplyStyle { name, file, mode, tools, photos }` | For Replace, Reset's step first; then one for each tool it sets, source Style, noted `history-style`, each in the command's batch, one step's too (decision 109), the last holding the list; one holding the list alone where no tool changes but the list does |
| `ClearStyle { name, file }` | One for each tool it puts back, source Style, noted `history-clear-style`, in a batch where there are several, the last holding the list; one holding the list alone where it puts back none |
| `ApplyEdit { from, tools, photos }` | One for each tool it sets, as `ApplyStyle`'s in Append mode, source Style, noted `history-applied-from` with the file name of the photo it came from, each in the command's batch, one step's too; none holds a list, the styles applied left as they were |
| `ApplyStyle` or `ApplyEdit` naming several photos (built, decision 109) | On each photo it changes, the steps the command makes on one, every one with the command's batch id ([A batch on several photos](#a-batch-on-several-photos)) |
| `Set` (unowned parameters) | None until the next change, where it is a step of its own in that change's batch |
| `PhotoMode(Once)`, a one-shot pick (decision 79), from a script, the MCP or an assistant | One, its tool's, of source Auto: the tool's turning on, where it needs one, with the pick's writes; none where neither changes anything ([pickers.md](pickers.md#a-one-shot-pick)). Planned (decision 108), from an agent, of source Assistant with the request's note |
| `AutoAdjust { tools }` ([decision 143](decisions/0143-auto-adjust-a-wand-per-tool-and-one-toolbar-button-for-all.md)) | One for each tool it writes, of source Auto, in a batch where there are several, so one Undo takes back the whole run; never merged; none where nothing changes |
| `CancelGesture` | None ([decision 42](decisions/0042-numbers-shown-typed-and-stored.md)) |
| `Undo`, `Redo`, `GoTo`, `Compress`, `Truncate` | None: they move the end or rewrite the log; Compress writes the styles applied on a list-only step of its own where the list is not empty ([The styles applied](#the-styles-applied)) |

- **A change that changes nothing makes no step,** as it writes nothing.
- **What the session makes of history's saved state as it reads it is no step:** the clamp of a value outside its range (decision 30) and what a tool writes as darktable's `gui_update` redraws it (`ProcessingTool::redrawn`, decision 79; White Balance's from image area becoming what its coefficients match). Another tool's change is measured from the saved state as read, so it carries neither; each is saved with its own tool's next step, as darktable's parameters reach its history only with the module's next history item.
- **Opening a photo with no history** makes its default steps, source Default, the session's own ([below](#original-and-the-default-steps)).
- **A pending `Set` followed by `Reset`** joins the reset's step, which resets it with the rest.
- **A pending `Set`** with no step after it becomes a step of its own, source You, before an Undo, Redo, GoTo, Compress or Truncate and as the photo closes, so no value waits outside the log.
- **Reset** (the Toolbar's Reset, Edit › Reset Edit, the History header's ↺) is one step that resets the edit, holding every tool it reset, with the same note, on the active photo alone, however many are selected (decision 37). It goes back to a new photo's edit, as darktable's reset of the history applies the workflow's defaults again: Dynamic Range on the Default tone mapper's method, `engine.tone_mapper` ([decision 142](decisions/0142-dynamic-range-one-tool-with-a-method-row.md)), whatever method the edit held; where that method is not AgX and Dynamic Range held anything else before, a step of Dynamic Range follows Reset's, last in its batch. A style applied in Replace mode and the CLI's `edit --clear` reset so too. The log stays; Compress shrinks it.
- **Discard History…** (decision 78; built, the command and the app's items) is darktable's discard, a command of its own, `DiscardHistory`:
  - it clears the history and resets the edit, doing what going to Original and then Compress does, since Compress at end 0 deletes the whole log. So it makes no step, and is one undo record that takes it back while the photo is open. The photo, with no history, is given its default steps again ([below](#original-and-the-default-steps));
  - it asks first, with Don't ask again (darktable's `ask_before_discard`, kept as `history.ask_before_discard`);
  - it lives in Edit › Discard History… and the History section's ⋯ options menu, never as a button in the History header nor in the photo's right-click menu.
- **The app's changes of several commands are one `Step { source: You }`:** the tone equalizer's release of the bands a drag moved, and its reset of the nine bands by a double-click or Shift+Delete, each one step, since each writes the tone equalizer alone ([tools/tone-equalizer.md](tools/tone-equalizer.md), [decision 31](decisions/0031-views-and-curves-of-the-same-stored-values.md)). A `Step` takes in the gesture under way when its commands write that gesture's tool and its source and note are the gesture's, so the drag's `done: false` changes and the release are one step ([Commands](#commands)).

#### A change of several tools

A step is exactly one tool's change, as darktable's history item holds one module (`dt_dev_history_item_t`, `src/develop/develop.h:34`), but for one holding the styles applied alone ([The styles applied](#the-styles-applied)). A completed change that touches several tools makes a step of each, as darktable's style and paste add an item per module (`src/common/styles.c`, `src/common/history.c`). Examples are a `Step` whose commands write several, as an action and the tools that follow it (Orientation's turn and Crop's margins, decision 27), a preset row writing several, and later a style or an assistant's request. The steps follow these rules:

- **In the order written:** each tool and operation in the order its commands first wrote it after the last `Reset`; one no command named, as a tool another turned off, after them, in id order (`Change::between`).
- **One batch:** the steps share a `BatchId`, the session's, and the change's source and note, as darktable wraps the items in one undo group (`dt_undo_start_group`, `src/common/styles.c:954`; `src/common/history.c:157`, `:200`, `:229`, `:971`), so Undo and Redo move the batch whole while the History tab lists each tool. A change of one tool has no batch.
- **Reset is the exception:** one step noted `history-reset`, holding an empty entry for every tool and operation it reset, and the empty list of styles applied where the list was not empty, shown as one Reset line. In a `Step`, Reset's step takes the place of the `Reset`, holding what no later command wrote, and the tools written after it follow; that step is noted `history-reset`, not with the `Step`'s note, which the other steps keep.
- **The fold is unchanged:** each tool's last entry up to the end, so the batch's last step's fold is the edit the change left, and a step inside it the batch's steps up to there.

#### Merging consecutive changes

A slider nudged with the arrow keys or the wheel sends a completed change each time. darktable's undo merges such changes by their target, the widget changed (`_dev_undo_start_record_target`, `src/develop/develop.c:1351-1370`). A slider's move and its reset by a double-click merge alike, for the widgets wired through `dt_iop_gui_changed` (`src/develop/imageop.c:3997-4006`, `src/bauhaus/bauhaus.c:1844-1857`, `:3386-3394`). A change through a module's own callback has no target and never merges (`develop.c:1359`). A change to the widget changed last starts no new undo record within `darkroom/undo/merge_same_secs` (10 s) of the record's start. Nor does it within `darkroom/undo/review_secs` (2 s) of the pipe finishing the last change, `gui_previous_pipe_time`, set as the pipe ends (`develop.c:885`). Apertrust merges the same way, every control and preset row alike, as decision 78 decided, so one Undo takes back what one darktable undo takes back for such a widget.

A completed change merges into the step before it when all of these hold:

- both have the same **target**, darktable's widget, of the same tool:
  - the control a `SetControl` or `ResetControl` names, the preset row an `ApplyPreset` names, or the picker a pick came from ([pickers.md](pickers.md#what-a-pick-writes));
  - an Adjust photo mode's gesture's change has the control it writes as its target. One writing several, as a crop area's move, merges with none (decision 124);
  - the exception is a scroll's or an arrow key's change of an Adjust photo mode, whose target is the photo mode itself, so a run of them merges whatever bands each writes (decision 139);
  - so a reset or a preset on the target changed last merges too, and a `SetControl` gesture counts as one change;
- both have the same source, You or Auto, no note and no batch, the change touches one tool, and neither is a `Step` of several commands;
- the step is the log's last and the end, made by the session's previous command on the edit (a pick counting as the `PhotoMode` command that asked for its reading, [pickers.md](pickers.md#what-a-pick-writes)). No Undo, Redo, GoTo, Compress, Truncate or other command on the edit came between, nor a rating, reject, label, keyword or metadata field set on any photo (decision 110), so Undo takes changes back in the order they were made;
- the change's first write came less than 10 s after the step's first, and, once the first frame whose `through` includes the step's last change is published, less than 2 s after that publication. A turn that leaves the frame shown as it was, publishing none, as a drag of Crop's frame does, counts as that publication and starts the 2 s too. Until the first such frame or turn only the 10 s counts.

The merged step keeps its id, its entry takes the new state and its clock becomes the latest. A change merged adds no undo record, so one Undo takes back the merged step whole. The two times are darktable's defaults, constants rather than settings (`MERGE_WITHIN` and `REVIEW` in `session/history.rs`).

- **An Assistant step never merges,** since the source must be You or Auto, so each agent request stays one line the person sees and can undo (decision 108). Planned with MCP (Phase 6): a setting, Merge an assistant's quick changes (`assistants.merge_quick_changes`, off by default, Settings › Assistants), whose value the app sends to the session.
  - While it is on, an Assistant change merges as You's and Auto's do, by the same target and times, of the same client (`ClientId`).
  - The rule's no note becomes the same note, so two steps with different notes, or of two clients, never merge.
  - One agent's Undo never takes back another's change.

- **The times.** A change's first write is timed when the client sent its command, as the session receives each command with that time. A frame's publication is timed when the session publishes it. Where the change leaves the frame shown as it was and none is published, as a drag of Crop's frame does, it is timed in its turn ([engine.md](engine.md#a-render-end-to-end)). A test hands both in, so it merges and splits without waiting.
- **What counts as a command between:** any command on the edit that writes no value, Undo, Redo, `GoTo` and `CancelGesture` among them, and any command refused, a `Step` refused as `DefaultSource` or `EmptyStep` too. `RetrySave` does not count, since it changes nothing and leaves a gesture under way. A change that changes nothing, a gesture's or a `Set`'s too, makes no step and counts as none: it sets neither a target nor when the change began.
- **A `Step` of one command** has that command's target, so Auto's single writes, each a `Step { source: Auto }`, merge as the person's do. A `SetControls`, `ResetTool`, `SetTool`, `Keep`, `Set`, `Reset` or one-shot pick (`PhotoMode(Once)`) has no target: it never merges, and a step holding one is merged into by none.
- **A merged step whose changes come back to where it began** stays, its one entry the state now, as darktable's history item stays after its undo record merged; Undo takes it back as any step. An on/off step is the exception (below).
- **A tool turned on or off** (`Enable`, [decision 115](decisions/0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)) has its on state as its target. It merges into the step before when that is an `Enable`'s step of the same tool and every condition above but the times holds. So an Assistant step merges only by its setting, and a rating set between keeps two toggles apart. This is as darktable's history, which replaces its top item for the same module whatever the time (`_dev_add_history_item_ext`). A merged on/off step that ends where it began is dropped, with its undo record, so a person flicking a tool off and on to compare leaves no step, and Undo takes back the change before it. An `Enable` never merges into an `Enable`'s step whose change dropped later steps, after a click on an earlier step. So off and on there stay two steps, and Undo can still bring the dropped steps back. An `Enable` never merges with a control's change, nor a control's change with it.

**Pickers and Auto** write with source Auto and gesture semantics:

- **A picker's pick** is a change the session makes itself as the reading arrives, through the tool's `pick` ([pickers.md](pickers.md#what-a-pick-writes), decision 79). A drag's readings are `done: false` changes ending with the release's `done: true`, one step, merged as a slider's, its target the picker.
- **Auto** sends its writes as `Step { source: Auto }`.
- **An Adjust photo mode's gesture,** as Freehand rotation's drag, is the person's own. The session writes it through the tool's `gesture`. A drag's steps are one change and its release one step of source You, as a slider's drag. It merges with the change before it as any control's change does, by the control it writes. One writing several, as a crop area's four margins, never merges (decision 124).
- **A scroll of an Adjust photo mode,** as the Tone Equalizer's on the photo, is one completed change each, with the photo mode as its target. So a run of scrolls and ↑ ↓ is one step, as a slider nudged by the wheel. darktable's own undo takes each scroll back alone, its `scrolled` having no target, while its history shows one item (decision 139).
- **Built with 9.5,** a pick reaches the saved log. What a picker command or a drag's picks wrote is made one step of source Auto where the session saves it, sent as `History` with the pick's values. It is saved as the drag ends, before a `Settings` command's or another drag's pick, and as the picker turns off, with a slider's gesture under way made a step of its own source first. The merge by picker comes with the pickers' own steps ([pickers.md](pickers.md#what-a-pick-writes)).

darktable's history items merge further: a module's consecutive changes are one item until the person focuses another module (`_dev_add_history_item_ext`). Apertrust merges steps only as darktable's undo merges changes, so the History tab and Undo always agree.

#### Original and the default steps

- **Original** is end 0: no step applied, the photo before its default steps.
- **The default steps.** A photo opened with no history is given a step of source Default of each of darktable's default modules for a new raw. Each is at its reset state, an empty entry, its defaults for the photo ([decision 21](decisions/0021-the-operation-interface.md), decision 32). darktable's `dt_dev_read_history_ext` likewise gives a new raw its default modules and its workflow's auto-applied presets (`src/develop/develop.c:2301-2352`).
  - They are steps 1 to n, in darktable's history order for a new raw, in three groups:
    - first, those darktable has on by default with no on/off button (Raw Black/White Point, Demosaic, Input Colour Profile, Output Colour Profile);
    - then those on by default with one (White Balance, Highlight Reconstruction, Orientation), as its `_dev_add_default_modules` adds them (`:2142-2171`, called at `:2339`);
    - then those its default scene-referred workflow applies as presets after them (`_dev_auto_apply_presets`, `:2343`): Exposure, Colour Calibration and the tone mapper, Apertrust's Dynamic Range.
  - Each group is in the pipe's order (`history::default_tools`).
  - Dynamic Range's step holds the method the Default tone mapper names, `engine.tone_mapper`, nothing for AgX, whose step is empty as darktable's. So the edit records its method, and a later change of the setting leaves it alone (decision 142; `history::Defaults`).
  - Any other tool, which no preset applies, Curves among them, has no default step.
  - A tool its photo sets off by default keeps its default step, the tool at that default: Highlight Reconstruction's is off on a raw with no clipped photosite (decision 174, planned). So the steps and their numbers never depend on the engine's count.
  - No batch: each is its own step. A client cannot send `StepSource::Default`.
- **An image that is not a raw** (decision 111, planned) is given darktable's default modules for a new non-raw instead: Input Colour Profile, Orientation and Output Colour Profile, with no raw stage, Exposure, Colour Calibration or tone mapper among them, which darktable leaves off there.
- **Nothing is written as the photo opens.** A log holding the default steps alone is not written, wherever its end, so moving among them before the first change writes nothing. The first change writes them with it, and a photo left untouched keeps no file. Once the log is in the file, a move among them is saved as any move of the end.
- **Stable numbers.** A history that has steps is given none: its steps keep their numbers, and a default tool a later build adds runs at its defaults with no step.
  - Every log Apertrust has written that holds default steps holds those of all three tools darktable's workflow applies, Exposure, Colour Calibration and the tone mapper. So the rule that leaves one not applied with no step up to the end (below) stands for them. Adding a tool to them is a change of the sidecar's format, with a migration (decision 48), not a default tool a later build adds.
  - So is an edit read from version 1, a step of each tool it holds and no default step, and any history with steps but no default steps. Once in a history's lifetime darktable applies its workflow's auto-applied presets (`DT_IMAGE_AUTO_PRESETS_APPLIED`, `:1866-1871`). One rule keeps every history's numbers.
  - Such a photo's Original shows every tool at its defaults, none left out.
  - A photo whose history is discarded has none, and is given its default steps again, as darktable clears its flag with the history (`src/common/history.c:54`).
- **Undo stops above them.** Undo's fallback never moves the end over a default step. It stops above the last default step before the end, wherever it lies (`Log::undo_end`), as one Discard History leaves after the end of an edit started afresh once Redo applies it. This is as darktable's auto-applied items are no undo records. Undo still takes back a record that moved the end among them, a `GoTo`.
- **The end among them** (`GoTo`, or Undo and Redo of one) shows the photo with the first k default steps applied.
  - A tool darktable leaves off until its workflow applies it is not applied while no step up to the end holds it, in a log that holds a default step. These tools are Exposure, Colour Calibration and the tone mapper. Its default step is then after the end or dropped by a change (below). This is as darktable's `DT_IMAGE_AUTO_PRESETS_APPLIED` leaves such a module off with no item.
  - The edit holds it as not applied: `edit::instances` leaves out each operation it owns a parameter of, and `ToolState::enabled` reports it off, as darktable's photo below its auto-applied items shows.
  - The modules darktable has on by default run at their defaults below their steps, as darktable's `dt_dev_pop_history_items_ext` resets each module to `default_enabled` (`:1614-1636`), so Original renders as the end after Orientation's step.
  - It is the history's state at that step, never an edit turning a tool off (decision 32).
  - Every reader of the file folds the tools not applied from the log at its saved end (`sidecar`'s `Loaded::edit`, the log's fold). The file-based export, `apertrust-cli export` and `preview` and the thumbnails are among them, so they render what the view shows.
  - The live export and the open photo's thumbnail render the edit as the file holds it (`Open::saved_edit`), every tool applied while the log of default steps alone is not yet written.
- **A default step is a step like any other:** the photo's starting point, which the person changes, resets, turns off (decision 115) or reverts as any step.
  - A change with the end among them drops the later steps as any edit below the end does, as darktable's `_dev_add_history_item_ext` drops its items (`:1191-1229`).
  - It keeps, moved below the end before the change's steps, only a step of a tool always on or on by default with no step of its tool up to the end: Raw Black/White Point, Demosaic, Input and Output Colour Profile, White Balance, Highlight Reconstruction and Orientation. darktable likewise keeps an always-on or default-enabled module's item with no earlier entry, a person's among them.
  - It drops the rest, the default steps of Exposure, Colour Calibration and the tone mapper among them (`:1215-1222`), so those tools are not applied after it, as darktable's photo goes on without them. The person turns one on with its rocker, a control or its reset.
  - Its Undo brings the dropped steps back. A gesture's first change drops them already, and a gesture whose release leaves the values as they were puts them back.
  - Reset there moves no value but is one step, holding an empty entry for every tool, those the steps it keeps hold among them, so the edit is the photo's defaults with every tool applied. Reset Edit and the History header's ↺ are available there though the edit holds nothing.
  - A tool's reset there is a step of its tool, which applies it. So is a tool's picker turned on there, its operation then planned and its tool on, as darktable's picker turning its module on is a history item.
  - An override `apertrust-cli` applies to a saved edit whose end lies among them, `export --set`, `--param` or `preview --exposure`, is a change too. It drops the later steps as `edit` would, so it renders what `edit` with the same flags, then `export`, would.
- **Planned:** darktable's auto-applied presets (Phase 3) are written as default steps too, by the session itself as they are applied.

### Behaviour

**Undo follows darktable's undo** (`src/libs/history.c:664-686`: every change to the history, a click on an item among them, records the history and its end for Ctrl+Z). The session keeps, in memory, a stack of **undo records**, each what one command on the history changed:

| Record | Undo | Redo |
| --- | --- | --- |
| One change's steps added, one or a batch's | The steps leave the log, as darktable's undo restores the history without them, a batch's whole as darktable's undo group; any steps they dropped after the end come back, and the end as it was | The steps again, the steps after the end dropped again |
| `GoTo` | The end where it was | The end where `GoTo` put it |
| `Compress` | The log as it was before | Compress again |
| `Truncate` | The log as it was before | Truncate again |
| `DiscardHistory` | The log as it was before | Discard again, the default steps given anew |
| A rating, reject, label, keyword or metadata field set, or the copy renamed, on one photo or a batch of them (decision 110; built for the rating, reject and labels, the Metadata fields, on one photo or several, and the copy's name of one photo, `Record::Field` on the active photo, a batch's other photos by the record it keeps for each) | Each field as it was before on each photo, but where it changed since, which keeps its later value | Each field Undo put back set again; one it kept left as it is |

A change merged into the step before it adds no record, as darktable's merged change records no undo: Undo takes back the merged step whole.

- **A metadata record** is no change to the log: the sidecar holds the values, not a log of their changes, so it is never written to the sidecar. A change of one photo is a record of that photo's, ending as it closes, as its edit's records do. A batch's on several photos lasts while the app runs ([below](#a-batch-on-several-photos)). Undo takes back the newest record, a metadata change's or the edit's, in the order they were made. Consecutive commits of one field within the merge times are one record, as a control's quick repeats are one step. No other change may come between, of the edit or of metadata, which breaks the merge both ways ([Merging consecutive changes](#merging-consecutive-changes)).
- **Built for the rating,** the reject and the labels (`Command::Rate`, `session/fields.rs`): `Record::Field` on the photo's done records, which Undo puts back and Redo sets again. Each field is written with a clock of its own that advances the copy's clock vector, a field changed since, by a newer file taken in, keeping its later value. `History`'s `undo` and `redo` name it `Move::Field { change, photos }`, the change its last `RatingChange`. A second change of the same kind (stars, the reject, one label, a clear) within `MERGE_WITHIN` of the record's first, with no other change between, is one record; a batch's record is never merged. On several photos it is a batch (decision 109): the batch keeps each photo's record, which its Undo puts back on the photos the active one is not.
- **Built for the Metadata tool's fields and the copy's name of one photo** (`Command::SetMetadata` and `Command::RenameCopy`, `session/fields.rs`):
  - it is the same `Record::Field`, the name one of its fields (`fields::COPY_NAME`), named `Move::Metadata { field, photos }` ("Undo Title") and `Move::CopyName`;
  - a second commit of the same fields within `MERGE_WITHIN` of the record's first, with no other change between, is one record;
  - Undo of a field lasts while the photo is open, as darktable's metadata undo lasts its session. After the photo closes a field change can no longer be taken back;
  - a field change is no step: the History tab does not list it, `Reset`, `Compress`, `Truncate` and `DiscardHistory` leave the fields and the name as they are, and a photo whose only change is its title stays unedited;
  - on several photos (`SetMetadata`'s `photos`) it is a batch as a rating's is (decision 109). Its `Move::Metadata` names the batch's count of photos, "Undo Title on 12 Photos". The batch keeps each photo's record. Its Undo puts the record back on every photo whose field still holds the batch's value with the batch's clock, a photo changed since named, a field set back to the same value by a later change among them.
- **Two stacks:** the done records and the undone ones. Undo takes the newest done record back and puts it on the undone stack; Redo puts the newest undone record back and returns it to the done stack; a new command on the history clears the undone stack. Both are the session's memory alone, not a second log. The edit's records end as the photo closes, as darktable's end on leaving the darkroom, and so does a single photo's metadata record. A batch's lasts while the app runs (above).
- **The fallback.**
  - Only when the done stack is empty, as after reopening a photo, does Undo move the end back through the steps the sidecar kept. It moves over the step before the end and the rest of its batch before that, never over a default step.
  - Only when the undone stack is empty does Redo move the end forward over the next step and the rest of its batch.
  - Each fallback move is recorded on the opposite stack, Undo's on the undone stack and Redo's on the done stack, so the next Redo or Undo reverses it. It is named as `Move::Steps` of the steps it crosses, not as a `GoTo`. A fallback move clears no undone record.
  - With nothing to undo or redo they change nothing. The `History` fact says beforehand what they would do (`undo`, `redo`).
- **Each move of the end,** by Undo, Redo or `GoTo`, holds the edit it moves to to the ranges its tools' values give on the photo, as the photo's open does. A value clamped is a change not yet a step (decision 30). Such a clamp, a move's or the open's, never becomes a step of its own. Where it is the only change not yet a step, the next move, and the photo's close, leave it as it is rather than make it one, so Undo and Redo pass an out-of-range step both ways. So does what a tool writes as darktable's `gui_update` redraws it (`ProcessingTool::redrawn`, decision 79), applied after the clamp: White Balance's from image area becoming what its coefficients match ([tools/white-balance.md](tools/white-balance.md#controls), After a pick). Each is saved only with its own tool's next step, never a step of its own ([What makes a step](#what-makes-a-step)).
- **Going to a step** (`GoTo`) sets the end just after it, any step, one inside a batch among them, as darktable's click on any item, or to 0 for Original. The later steps stay, greyed, and are saved, so Redo's fallback still reaches them after reopening. Undo takes the click back, as darktable's does (`src/libs/history.c:1297-1318`, recorded by `:664-686`), and after a click and an edit, which drops the later steps, Undo brings them back while the photo is open. Going to where the end is already changes nothing and records nothing, as darktable's click on the item applied last does nothing (`src/libs/history.c:1265`).
- **An edit while the end is below the last step** drops the steps after the end, then adds its own, as darktable's `_dev_add_history_item_ext` removes the items above `history_end` (`src/develop/develop.c:1191-1229`). One kind is kept above the end by darktable, moved below it: an always-on module's item (default-enabled, or with no on-off button) with no earlier entry, its first item of a new photo. Apertrust keeps the same kind, a step of a tool always on or on by default with no step up to the end, a default step or the person's ([above](#original-and-the-default-steps)). Until the photo closes, Undo brings the dropped steps back; after that they are gone.
- **Reset** is a step (above): Undo brings the edit back.
- **Compress** is darktable's compress history stack (`src/libs/history.c:1239-1242`, `dt_history_compress_on_image` in `src/common/history.c:1193`).
  - darktable keeps, of the items below `history_end`, the last of each operation and instance and deletes every other item, those above the end among them (`src/common/history.c:1244-1255`). At end 0 it deletes the whole history (`:1212-1216`).
  - So Apertrust's Compress keeps, of the steps up to the end, each tool's and field's last step, a default step among them, with its id, clock, source, note and batch.
  - It drops a step whose entry is empty, Reset's among them, since the reset state is what no entry gives. The exceptions are a default step and the last step of Exposure, Colour Calibration or the tone mapper, which is what applies its tool.
  - Where the end leaves one of those three not applied and no default step would be left, it keeps the last default step up to the end, though a later step of its tool follows. So they stay not applied.
  - It drops every step after the end, the default ones among them.
  - It makes no step but one. It takes the list of styles applied off every step it keeps and, where the edit's list is not empty, writes it on a list-only step after the last step kept up to the end, noted `history-styles-applied` ([The styles applied](#the-styles-applied)).
  - The end is then the last step kept up to it, or that list-only step. At end 0 it drops every step, as darktable deletes the whole history.
- **Truncate** is darktable's Ctrl-click on the same button (`src/libs/history.c:1244-1250`, `dt_history_truncate_on_image` in `src/common/history.c:1348-1399`): it deletes the items at and above `history_end` and nothing else (`:1366-1376`), all of them at end 0 (`:1357-1362`). So Apertrust's Truncate drops every step after the end, the default ones among them, keeping every step up to it as it is, and makes no step; at end 0 it drops every step.
- **At a step** (decision 91), as a History step's menu asks: `Compress { up_to }` and `Truncate { after }` put the end just after the step, as `GoTo` does, then rewrite the log there, in one undo record. So one Undo brings back the log and the end together, and Redo does both again. The photo then shows that step, as after `GoTo`, the rewrite keeping what it shows there. A step not in the log is refused, `UnknownStep`, as `GoTo`'s is: a gesture under way is still ended first, as by any command on the edit, and the refused rewrite changes nothing more. Without a step they act at the end, as ⋯'s items and the CLI ask.
- **Neither changes what the photo shows** at the end, as darktable keeps its auto-applied flag so neither changes its photo. The steps they drop were not applied. A tool darktable's workflow applies stays not applied once its default step is gone, the log still holding a default step. Only at end 0 do they change it, back to a new photo's default look. The Defaults group then holds the default steps they kept.
- **A log left with no step,** by Discard History, or by Compress or Truncate at end 0, is a photo with no history: it is given its default steps again, the end after them, as a new photo is. The file is written with no step, so it holds nothing of the history it had, and the default steps go into it with the first change; reopened before then, the photo is given them again.
- **One that changes nothing** records nothing and writes nothing, as `GoTo` to the end does. Examples are a Compress of a log compressed already, a Truncate with no step after the end, and a Discard History of default steps never written with the end after them.
- **Both are undoable:** darktable's `_lib_history_truncate` (`src/libs/history.c:1189-1235`) records an undo for each, and Undo puts the log back while the photo is open.
- **The clock.** Each step carries its own clock. Each move of the end (Undo, Redo, GoTo) and each Compress or Truncate, or its Undo or Redo, advances the copy's clock vector with a clock of its own. So two copies of the sidecar converge under [decision 52](decisions/0052-comparing-two-copies-of-a-sidecar.md).
- **A gesture under way** is ended as completed by Undo, Redo, GoTo, Compress and Truncate, as by any command on the edit (decision 42), so Undo during a drag takes back the drag.
- **A batch on several photos** (decision 109, built): Undo on a batch takes it back on every photo where its last step is still the end, whichever of them is active. A photo changed since keeps it under its own steps, and the notice says so ([below](#a-batch-on-several-photos), [gui.md](gui.md#selection-and-the-active-photo), decision 37).
- **Leaving and reopening a photo:** the log and its end are in the sidecar, so Undo and Redo come back through their fallback, and so do the greyed steps; the undo records do not.
- **A crash** loses at most the gesture in flight: each completed change, Undo, Redo, GoTo, Compress and Truncate is handed to the edit writer at once (decision 47).
- **A newer file on disk.** Before every write, a cancel's held write among them, the writer compares the file's size and modified time with those the session last read or it last wrote. The written file's are taken from the file itself after its rename, so another program's write just after it is never taken for it. Where they differ, as after `apertrust-cli edit` wrote a step, it writes nothing and reads the newer file for the session (`Engine::newer_file`). Every write handed over before the session takes the file is dropped unwritten. The writer's generation does this: it is kept by file and raised for a file as it is taken and as its photo opens or closes, so no other file's write is dropped (decision 109). The session compares the file with its **base**, never with the session's own vector, which this machine's other programs share (decision 52). The base is what the file held as the session last read it or the writer last wrote it, its steps by id and clock and its clock vector:
  - **Nothing newer:** every machine's clock in the file's vector at or below the base's, as an older copy put back, or no file at all. The session's log is written over it, with nothing to tell.
  - **Newer:** the session handles it in these steps:
    - it lays the steps up to its end that neither the newer log nor the base holds, by id and clock, the steps not yet saved, on the newer log after its end, as an edit after Undo would. A step whose id the newer log holds already takes a new one, and a step the other side dropped stays dropped;
    - it keeps a change not yet a step, a gesture under way among them, on top;
    - it joins the clock vectors and writes the joined log;
    - it sends `Values` and `History` again, and a frame where the edit changed;
    - a step laid holds its tool's whole state. Its list of styles applied is rebuilt on the newer log's, a Reset's emptying it, a replayed style's before states taken from the joined log ([The styles applied](#the-styles-applied)). So where both sides changed one tool the session's state is the tool's at the end, the other side's change kept in the log beneath it. A merge tool by tool is decision 52's later setting;
    - the undo records and the merge state are cleared, since they describe a log that is gone, so Undo moves the end;
    - a Compress, Truncate or Discard History not yet saved that took out steps the base holds is not kept. The newer log keeps them, its end stands, and `SessionError::MoveNotKept` says so.
  - **One this build cannot write over:** a newer Apertrust's, or one with a `sidecar::Problem`. The photo shows it as it reads, for viewing only:
    - `Opened` comes again with the same open's number and its `view_only`, so the caption says why;
    - the session's steps not yet saved are not written, and `SessionError::NotSaved` says so;
    - a tool's picker turns off;
    - every change is refused, a pick's too.
  - **One that cannot be read,** as a sync tool's half-written file:
    - each write it drops is answered with `SessionError::NotSaved`, with the commands it includes, which the app takes as that write's failure, so no write stays awaited. The log says it once a file;
    - it is never written over: the writer keeps the stamp it had, so each later write finds it again and writes nothing, until it reads and is taken in;
    - the session's steps stay in memory meanwhile, to be laid on it;
    - the photo's close hands over a write that finds it again. Once it reads, they reach it. While it does not, the close tells it, as the photo's last word, which `Open` and `Close` pass on;
    - this is chosen rather than view-only, which would never write them.
  - **A move not yet saved,** an Undo, Redo or `GoTo` with no step to lay:
    - it is made again on the newer log where the other side only added steps after the base's end. The end goes back to the step the session's end is on, the steps added after it, so an Undo stays undone;
    - in any of the next three cases the newer end stands, unless it is on the session's end's step already, and `SessionError::MoveNotKept` says so (a lasting notice in the app, `edit-move-not-kept`):
      - the other side moved its end, a Redo of a step of the base among its moves;
      - it dropped steps of the base;
      - the session's end is on a step the newer log lacks;
    - an Undo that took steps the base applied out of the session's log does not take them out of the newer one. With no step to lay they come after the end, where Redo's fallback reaches them. With an edit after that Undo, its steps laid on the newer log, they apply again beneath them, and `MoveNotKept` says so too;
    - `MoveNotKept` also says so for a step of the base the session applies and the base did not, by a Redo before a change, that the joined log does not;
    - a step the base applied already that the other side dropped is the other side's change, and tells nothing. So does one the base had not applied, dropped by the session's edit and redone by the other side.
  - **What other tools wrote** beside the edit since, as a rating, is kept when the file holds nothing newer of the history, as when it is taken in.
  - **As the photo closes,** its last write is waited for, and only its own photo's, a batch's writes of other photos going on meanwhile ([engine.md](engine.md#how-the-session-behaves)).
    - A newer file it finds is taken in and its log written, and waited for too, before the next photo opens, as that open's read of its own sidecar waits for the writes before it anyway. Nothing is rendered then.
    - A file another program changes again between the take-in and its write is taken in again, twice more. Still changing, it is told as `NotSaved` (`SessionError::StillChanging`), the close's steps not written.
  - **Steps laid,** or a move made again, on a newer log get a clock of their own in the copy's vector, as a move of the end does. So the file written is newer than the one read for every reader, this machine's other programs among them.
  - **Where the file holds nothing newer** of the first copy's history, the session's log is written into the file as read: other tools' properties and the other virtual copies, whatever another program changed of them, kept.
  - **A known limit** (decision 52): the check narrows the window to the rename that replaces the file, which no filesystem Apertrust supports makes conditional on the file it replaces. Another program's write that lands between the check and the rename is lost, as with any tool that writes the same file without a lock; the CLI's `edit`, which checks its file the same way, has the same limit.
  - This is the part of the library's step 10 (read before every write, decision 52) that history needs. Step 10 adds the rest: a diverged copy, both sides changed, kept as a virtual copy of its own rather than laid on the newer log.
- **A photo open for viewing only, or not yet live** ([decision 77](decisions/0077-a-photo-opens-in-stages.md)): its history is sent and shown. Undo, Redo, GoTo, Compress, Truncate and `Step` are commands on the edit, refused as every change is (`ViewOnly`, `NotLive`).
  - `DiscardHistory` is the one exception, and only for an edit view-only because of a `sidecar::Problem`, any of them, never for one a newer build wrote.
  - Warning first, so the person can keep a copy of the file, it writes a fresh log. What the file held that could not be read goes with the old log: part of the history, a field a save would drop, another virtual copy's.
  - The fresh log is a new photo's default steps, then a step of each tool and operation the edit holds as far as it was read, sharing a batch, source You, noted `history-discard`, the end the last of them.
  - The default steps of the tools the edit as read holds not applied come after the end, so they stay so and nothing changes on screen, and Original is the untouched photo.
  - It ends the view-only state: `Opened` comes again with the same open's number and no `view_only`, then its values, editable, and its history.
  - It makes no undo record, as the log it replaces cannot be written back.
  - Default steps alone are written as no step where every one applies, as a new photo's are (decision 78). With the end among them, they are written as they are, so the tools not applied stay so as the photo reopens.
- **A sidecar changed on another computer:** until the library's step 12, step 10 opens a diverged sidecar view-only; step 12 keeps the other side as a virtual copy with its own log (decision 52).

#### A batch on several photos

Built in the engine ([decision 109](decisions/0109-a-style-on-every-selected-photo-one-batch-one-undo.md), #373):

- a style applied to every selected photo, one `ApplyStyle` naming them;
- an edit copied from a photo and applied to them, one `ApplyEdit` naming them, by an `apply-edit` job (the app's Apply Edit, "Edit applied to 12 photos · Undo").

A rating (`Rate`) and the Metadata tool's fields (`SetMetadata`, #644) on several photos are batches the same way, by a `rate` and a `set-metadata` job. Their changes are no steps but each photo's fields, each with the batch's wall time after the photo's latest clock, the batch keeping each photo's record for its Undo. The command, the job and the events are the decision's; here, what it does to each photo's history.

- **Each photo's steps** are those `ApplyStyle` or `ApplyEdit` makes on one photo ([What makes a step](#what-makes-a-step)):
  - every one has the command's batch id, a change of one step included;
  - the source is Style, noted `history-style` with the style's name, or `history-applied-from` with the file name of the photo a copied edit came from;
  - the clock is the command's wall time after the photo's latest clock as `history::latest` reads it, within the drift bound;
  - each photo's History tab shows them as one closed group where there are several, a single step as its own line, as for any batch.
- **The active photo** changes at once, as built, with an undo record of its own. **A photo that is not open** has its log read from its sidecar and the change made on it by the same function. The default steps come first where it has no history, and the steps after its end are dropped for good, as `apertrust-cli edit` drops them. The log is then written over the file as read, by its size, modified time and hash ([engine.md](engine.md#writing-an-edit-without-opening-the-photo)). A log that already holds the batch's id is left as it is.
- **In the order sent:** a command changing the active photo while an earlier batch's job still has it to come has that batch applied to it first, then the command. So each photo's batches land in the order sent, and the job then finds the batch there and leaves the photo. An Undo or a Redo across photos still waits for the job of the move before it. It has the photo to come where that move has changed it so far, a write that landed after the Undo among them, so it is applied first there too.
- **Skipped and named:** these photos are skipped, and the rest change:
  - a photo open for viewing only (a newer build's edit, or one with a `sidecar::Problem`);
  - one whose raw is not on the disk or cannot be read;
  - one refusing a value of the style or the copied edit;
  - one whose file kept changing, the active photo among them;
  - the photo a copied edit came from may be among them: the edit changes nothing there unless that photo has changed since.
- **Undo.**
  - While the session runs it remembers the batch's photos, the latest 64 batches. The 65th forgets the oldest, and where the open photo's Undo or Redo moves over that one, the `History` fact is told again, naming one photo.
  - Undo on the active photo that takes back the batch's steps, by its record or its fallback, takes the batch back too on every other photo of it whose end is still on the batch's last step. It moves that end back before the batch's first step as the fallback does, the steps kept after it. Each photo is routed as the batch's job routes it: open and live, Undo there; opening, once live; any other, over the file as read.
  - A batch whose job still runs is cancelled first, then taken back on the photos it reached. Redo puts it back where the batch's first step is the next after the end.
  - A photo changed since keeps the batch under its own steps, and the notice counts and names them ("Warm film taken back on 11 of 12 photos; IMG_2045 has changed since").
  - A photo open live and found already where the move leaves it, as the job's write that landed as it opened leaves it, counts as reached, so Redo puts the batch back there too. For a style's batch this is by its steps. For a rating's, it is where the photo opened on the bytes the move handed to the writer, by their length and hash, and its fields are as it read them. So a rating set back since to the value the move leaves, by hand or by another program, is changed since. Undo there takes its own steps first, then the batch on it alone.
  - Each move of the batch moves the photos the move before it changed. Where that one moved it the same way, those are counted as left so. A photo whose write failed or whose file kept changing there, or that a cancel left it short of, is tried again. So the notice's Undo after an Undo that failed on a photo, or was cancelled, takes the batch back there.
  - A move the other way never tries such a photo, so a photo an Undo skipped is none Redo puts back, and an Undo after that Redo leaves it with the batch.
  - `UndoBatch { batch }`, the notice's Undo, does the same from any photo. Any other batch still to reach the active photo is applied to it first, as before a command on the edit, never the batch it takes back.
  - The `History` fact's `Move::Steps` gains `photos`, the batch's count, so Edit › Undo names it ("Undo Warm film on 12 Photos").
- **After a restart** every photo keeps the batch id on its steps, and Undo takes the batch back on the active photo alone, through its fallback, as darktable's undo group is gone at quit. Planned after #373, with no change to the file: the collection's listing reads each photo's last applied step's batch id, so Undo finds the batch's other photos still on it.
- **A cancel** leaves the photos done in the batch, which one Undo takes back, and the rest untouched.

### Through the session

#### Commands

All but `Hide` are commands on the edit (`on_edit`):

- each ends a gesture under way, a gesture being one tool's changes of one source and note. The exceptions are a change that goes on with it or takes it in, of its source and note, and a `Step` refused as `DefaultSource` or `EmptyStep`, which leave it under way;
- each is followed by a `Values`;
- each is refused on a photo open for viewing only, but `DiscardHistory` on one whose history cannot be read, or not yet live.

| Command | What it does |
| --- | --- |
| `Undo` | Takes back the newest done record, a batch's steps whole; only when there is none, moves the end back over the step before it and its batch |
| `Redo` | Puts back the newest undone record; only when there is none, moves the end forward over the next step and its batch |
| `GoTo { step: Option<StepId> }` | The end just after `step`, one inside a batch among them, or Original with `None`, once a change not yet a step is made one; a step not in the log then refused, `UnknownStep` |
| `Compress { up_to: Option<StepId> }` | Compress History, as above, darktable's compress, at the end, or with `up_to` the end first just after that step, in the same undo record; a step not in the log refused, `UnknownStep` |
| `Truncate { after: Option<StepId> }` | The steps after the end dropped, as above, darktable's Ctrl-click on compress, or with `after` those after that step, the end just after it, as `Compress`'s `up_to` |
| `Reset` | The whole edit back to nothing, as one step noted `history-reset`, holding every tool it reset |
| `DiscardHistory` | Discard History…, darktable's discard, the log cleared and the edit reset, as going to Original and then Compress, one undo record; on an edit view-only because of a `sidecar::Problem`, the one command allowed, a fresh log of a new photo's default steps and a step of each tool the edit holds as far as it was read, sharing a batch, noted `history-discard` |
| `Step { source, note, commands }` | Several commands on the edit as one change with that source and note, a step of each tool they write, in a batch where there are several |
| `ApplyStyle { name, file, mode, tools, photos }` | A style applied as one change of source Style, `Reset` first for `StyleMode::Replace`, then each tool's values as `SetTool` sets them, the style put at the top of the list with each tool's state before and after it ([decision 106](decisions/0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo)) |
| `ClearStyle { name, file }` | Clear, each tool the style set that still holds its state after the style put back to its state before, the style taken off the list, one change of source Style; refused, `UnknownStyle`, where no item of the list is that style |
| `ApplyEdit { from, tools, photos }` | Built: an edit copied from the photo `from` applied as `ApplyStyle` applies a style in Append mode, each tool's values as `SetTool` sets them, all or none, noted `history-applied-from` with `from`'s file name; it never joins the styles applied (decisions 106 and 109) |
| `ApplyStyle { photos, .. }`, `ApplyEdit { photos, .. }`, `UndoBatch { batch }` | Built (decision 109): a style or a copied edit on every photo `photos` names, one batch, the active photo at once and the others by a job; and the notice's Undo of such a batch from any photo ([A batch on several photos](#a-batch-on-several-photos)) |
| `Hide { tool, hidden }` | For H's planned peek: the live frame shown as if the tool were reset, then, `hidden` false, as the edit has it; no step, nothing written. No client sends it yet; the History tab's rocker sends `Enable` (decision 115) |

**`Step`** is how a client names a source and a note:

- it holds only `SetControl`, `SetControls`, `ResetControl`, `ResetTool`, `SetTool`, `Keep`, `ApplyPreset`, `Set` and `Reset`, so a client's changes of several tools are one change sharing a batch and its note; `ApplyStyle`, `ApplyEdit` and `ClearStyle` make their own change and are refused inside it, `NotInStep`;
- they are applied in order to the edit in place, all or none. The edit, its held coordinates and whether the writer has it are kept aside and put back should one be refused, so one refused refuses the whole and changes nothing. The error is `SessionError::Refused { command, error: InStep { index, error } }`, naming the `Step`'s number, the failing command's index, counting from 0, and its error;
- any other command inside, a `Step` among them, is refused the same way at its index, `NotInStep`;
- `source` cannot be `StepSource::Default`, which the session alone writes: refused, `DefaultSource`; a `Step` holding no command is refused, `EmptyStep`; both before the gesture under way is touched, so it goes on;
- it completes as one change when it holds any command but `SetControl { done: false }`. That makes a step of each tool it writes, sharing a batch id, which one Undo takes back. One of `done: false` changes alone is a gesture's change of its source and note, on the tool of the last of them;
- **one source per gesture:** a gesture has the source and note of the change that began it.
  - A `done: false` change on its tool of another source or note ends it as a step of its own and begins another with its own.
  - A completed change takes it in, a release on its tool or a `Step` writing it, only with its source and note. Otherwise the gesture is a step of its own first.
  - A `Step` refused begins no gesture, and one that would have taken the gesture in leaves it a step of its own, as a release refused does;
- a client's plain commands are steps of source You with no note;
- the app sends:
  - Auto's writes as `Step { source: Auto }` (a picker's are the session's own, [pickers.md](pickers.md#what-a-pick-writes));
  - a style's as `ApplyStyle` and its Clear as `ClearStyle` (the Styles tool; decision 106);
  - a copied edit's as `ApplyEdit` (Apply Edit; decision 109);
  - its own changes of several commands as `Step { source: You }`;
- the MCP adapter sends one `Step { source: Assistant, note }` per request that edits, and a one-shot pick as `PhotoMode(Once)` alone, which no `Step` holds (Phase 6; decision 108). The session sets the source of every `Step` from an agent's connection to Assistant itself, whatever it sends, so no agent's change is recorded as the person's.

**An agent's history commands** (decision 108, Phase 6; [session-protocol.md](session-protocol.md#history)): an agent's connection may send `Undo` only where the newest done record is its own Assistant change, and `Redo` only where the newest undone one is, else refused, `NotOwnChange`. The undo record keeps the client that made it, in memory alone, never in the sidecar. `GoTo`, `Compress`, `Truncate`, `DiscardHistory` and `Reset` are refused from it, `Reset` inside a `Step` too, which each command of is checked against its own access, so such a `Step` is refused whole. The person's Undo stays global and linear, taking back the newest record, the agent's or the person's. Later, if asked: Revert this assistant change, for the person, each tool the step changed put back where it still holds the agent's value, as `ClearStyle` does.

**A batch id is the session's,** never a client's: one change of several tools gets one `BatchId`, written into each of its steps, and one command acting on several photos gets one, written into each photo's steps (decision 109). A client cannot make two requests one batch, nor two clients collide on an id.

**`Hide { tool, hidden }`** (H's planned peek at the photo without the section under the pointer) is view state, as `Resize` and `Scopes` are. A client sends it with `hidden` true as the peek begins and false as it ends: a peek, never a toggle. The app sends it nowhere yet. The History tab's rocker sends `Enable` (decision 115). While hidden, the live frame renders as if the tool were reset: off for a switched tool, its defaults for every other, so hiding an untouched tool that is not switched changes nothing. A tool that is not switched keeps its operation, at its defaults, as its reset leaves it: a tool on by default's reset turns it on (decision 115). A switched tool, off, drops out of the plan as any switched tool off does. It is no step, writes nothing, changes no export, still or thumbnail, and ends as the photo closes or another opens. Hiding never adds an effect: a default tool the history's end leaves not applied stays out of the plan when hidden. `Values` reports it as `ToolState::hidden`. A tool's picker reads the view and writes the edit. So while any tool is hidden, one already on measures nothing and applies no reading. Its reading due waits until all are shown, when the next reading applies as usual. `PhotoMode` `On` for a tool's picker is refused, `SessionError::Hidden`. The Colour picker's picker, which reads the frame shown and writes nothing, works as before. A layer's eye comes with layers.

#### The `History` event

`Event::History(History)`, a fact (`Fact::History`), the whole topic each time ([decision 59](decisions/0059-one-event-system.md)):

```rust
pub struct History {
    /// How many commands it includes, as `Values::through` counts them.
    pub through: u64,
    /// Oldest first; a client lists them newest first. Each behind an `Arc`, so
    /// facts sent one after another share the steps they have in common.
    pub steps: Vec<Arc<HistoryStep>>,
    /// How many steps apply, darktable's `history_end`: 0 is Original, and the
    /// step numbered `end`, counting from 1, is the last applied.
    pub end: usize,
    /// What Undo and Redo would do now, so a menu names it; `None` when nothing.
    pub undo: Option<Move>,
    pub redo: Option<Move>,
    /// The steps `redo` puts back where the log does not hold them, as after an
    /// Undo took a change's steps out of it, described as they will stand, so a
    /// client names them as it names the log's; empty otherwise.
    pub held: Vec<Arc<HistoryStep>>,
}

pub struct HistoryStep {
    pub id: StepId,
    pub clock: Clock,
    pub source: StepSource,
    pub note: Option<Note>,
    /// Shared by the steps of one change of several modules, which Undo and
    /// Redo move whole.
    pub batch: Option<BatchId>,
    /// The module the step touched, with what changed: one, or for a reset
    /// each module it reset.
    pub changes: Vec<ToolChange>,
}

pub struct ToolChange {
    /// Borrowed for a module or operation this build knows, owned for one it does not.
    pub tool: Cow<'static, str>,
    /// Before and after, where the step turned the module on or off.
    pub enabled: Option<[bool; 2]>,
    pub controls: Vec<ControlChange>,
}

pub struct ControlChange {
    pub control: &'static str,
    pub before: ControlValue,
    pub after: ControlValue,
    pub mark: [Option<Mark>; 2],
}

pub enum Move {
    /// One change's steps, a batch's whole, added, taken back or put back, or
    /// the end moved over them; a batch's part where `GoTo` left the end
    /// inside it.
    Steps { first: StepId, count: usize },
    /// A `GoTo` taken back or put back.
    GoTo,
    /// A `Compress`, `Truncate` or `DiscardHistory` taken back or put back.
    Compress,
    Truncate,
    DiscardHistory,
    /// A rating, reject or label change taken back or put back (decision 110), on
    /// `photos` photos, a batch's count where it is one on several photos (decision 109),
    /// else 1.
    Field { change: RatingChange, photos: usize },
}
```

- **The types** live in `apertrust_engine::history`, re-exported by the session, plain data that moves into `apertrust-protocol` unchanged when it is made. `Clock` and `MachineId` are `apertrust_library::clock`'s, built with step 8's first part. `StepSource`, `StepId`, `BatchId` and `Note` are written by name or as text on the wire, a client ignoring a source it does not know.
- **The steps Redo puts back.** Undo of a change takes its steps out of the log, the steps the change dropped coming back, and its record holds them for Redo. `held` describes the change's own steps, not the default steps it kept, each entry's before read from the log up to where Redo puts them back. So a client names them as it names the log's steps, a batch's on several photos with how many, as `Move::Steps::photos` counts them. Where Redo's fallback moves the end over steps the log holds, `held` is empty.
- **When it is sent:**
  - at a photo's open, right after its `Values { live: false }` (decision 77's stage 2);
  - in each batch whose commands changed the log, its end or the undo records, once, after the batch's `Values` and before its `Frame`;
  - when the session takes a newer file from disk;
  - a gesture's `done: false` changes change no step and send none.
- **Whole, not a delta.** A fact is always its whole topic (decision 59), a remote client is sent the latest and a client joining late needs nothing more. It is sent once per completed change, never per frame of a drag, and in process the steps it shares with the last are not copied. A step with one control changed is about 200 bytes in memory and 160 as JSON, so 200 steps make about 40 kB and 1,000 about 200 kB, estimated, a curve's points more. Deltas would need ordered notices, `Sync` replaying them and a merge in every client, for a topic smaller than one frame.
- **Its budgets:** at 200 and at 1,000 steps on the M4, building the fact takes under 1 ms, and its JSON, as the remote protocol will encode it, is under 256 kB. A measurement that misses its budget brings the planned fallback. The fact then holds the step range the client shows, which it names with a command, the count and the end always whole, so a client still knows where the end is and what Undo would do.
- **Measured in 9.1** on the M4, release build, each step one control changed, three runs alike (`the_fact_s_budgets` in `session/history/tests.rs`, ignored, run by hand):

  | Steps | A batch's fact | Every step described anew | JSON, serde's derive | Its `null`s left out |
  | --- | --- | --- | --- | --- |
  | 200 | 0.007 ms | 0.08 ms | 59 kB | 51 kB |
  | 1,000 | 0.014 ms | 0.35 to 0.40 ms | 295 kB | 255 kB |

  A batch describes only the steps it added, the rest shared behind their `Arc`s, so the time is well within its budget. The JSON is an estimate, the test's imitation of serde's derive, with nothing in process serialising the fact. A step is about 295 bytes, not the 160 estimated. It holds its id, clock and source as text, its note, batch and `enabled` as `null`, and both values and marks named.
- **So the fallback is planned with the remote protocol,** the fact's only reader that serialises it. The JSON misses the budget at 1,000 steps: 295 kB, and 255 kB with its `null`s left out. So there the fact holds the step range a client names, with the count, the end, `undo` and `redo` always whole. Leaving out a field that is `None` (serde's `skip_serializing_if`) is a wire convention of `apertrust-protocol`; field names are not shortened.
- **The app's mirror** keeps the latest, by its `through`, and drops a replaced open's as it drops its values (`PhotoState::stale`).

**Gaps left for later, on purpose:**

- `History` names no photo or copy: it is the active photo's, its open's number ordering it. With several photos (decision 37) and virtual copies (step 11) it gains the photo's `PhotoRef`, its copy included.
- `Step` names no photos: a copied edit on the selection is `ApplyEdit`, through decision 109's job and Undo; `ApplyStyle` gains `photos` (decision 109).
- `Move::Steps::photos`, built: how many photos a remembered batch named, else 1 (decision 109).
- `ToolChange` is keyed by tool alone: layers (Phase 4) add a layer and an instance to its key.
- An unowned operation's parameters, while `Set` exists, show as a `ToolChange` under the operation's id, its controls the parameters, an integer as a number.
- **Built:**
  - `Move::Steps` and `Move::GoTo`;
  - with 9.8's engine half, `Move::Compress`, `Move::Truncate` and `Move::DiscardHistory`;
  - with step 14, `Move::Field`, a rating's change (decision 110);
  - with step 15, `Move::Metadata { field, photos }`, a change of the Metadata tool's fields, `field` the property of the one field it set or `None` for several, and `Move::CopyName`, the copy renamed;
  - a move of the end by Undo's or Redo's fallback names the steps it takes back or puts back, as `Move::Steps`.
- **Built (9.6):** a tool or an operation this build does not know, as in a photo a newer build wrote, open for viewing only, is a `ToolChange` under its stored name, owned. It has no control, since nothing here can describe its values. The History tab lists the step by that name.

### In the sidecar

History is part of `.apxmp` version 2 (decision 47; [library.md](library.md#version-2)), written through the XMP layer ([decision 50](decisions/0050-our-own-xmp-layer.md)) in one fixed layout, read and written back byte for byte. **Its target is conformance to ISO 16684-1:2019 (which revises ISO 16684-1:2012, whose text Adobe publishes free as the XMP Specification Part 1).** This is XMP Part 1: data model, serialization and core properties, as the XMP layer's is. The layer's fixtures and 8.2's fixture below hold it:

- every property is in a namespace declared with its URI, `apertrust`, `control` and `param` among them (decision 48);
- arrays are `rdf:Seq` and `rdf:Bag`;
- structures are nested `rdf:Description`s;
- times are XMP Date values.

So ExifTool, exiv2 and other XMP readers read the whole file.

Built with step 8.2, the text layer's `sidecar::Edits` (`crates/library/src/sidecar/copies.rs`). **The file** holds `apertrust:version` 2, `apertrust:photo`, the photo's file name, `apertrust:fingerprint`, its size, a colon and 64 hex digits ([library.md](library.md#fingerprints)), and `apertrust:copies`, an `rdf:Seq` of its virtual copies. It declares a fourth namespace, `https://apertrust.org/ns/xmp/arg/` (`arg`), for notes' arguments ([decision 48](decisions/0048-the-apxmp-format.md)).

**Each virtual copy** holds:

- `apertrust:id`, 8 hex digits;
- `apertrust:number`;
- `apertrust:name` (empty for none);
- `apertrust:end`, the id of the last step applied (empty for Original);
- its clock vector, `apertrust:clocks`, an `rdf:Bag` of one clock per machine, written in the order of their machine ids so two machines writing the same copy write the same bytes (decision 52);
- `apertrust:history`, an `rdf:Seq` of its steps, oldest first.

An empty array is closed at once (`<rdf:Bag/>`), as ExifTool reads the whitespace inside an open one as text. Each step holds, in this order:

- `apertrust:id`, 16 hex digits;
- its clock in three fields: `apertrust:when`, the time as an XMP Date in ISO 8601 with milliseconds in UTC (`2026-03-14T14:02:11.120Z`), so other tools read it as a date; `apertrust:counter`, the hybrid logical clock's counter; and `apertrust:machine`, the machine id. A clock in the copy's vector is the same three fields;
- `apertrust:source` by name: `you`, `auto`, `style`, `assistant` or `default`;
- its note: `apertrust:note`, the words as written, or `apertrust:noteMessage`, the message id;
- `apertrust:batch`, 16 hex digits, when it has one;
- a message's arguments, where it has any: `apertrust:noteArgs`, a struct whose fields are the arguments in the `arg` namespace by their names (`<apertrust:noteArgs><rdf:Description arg:style="Film grain"/></apertrust:noteArgs>`). Nested, an argument named as a step's own field, `id` or `when`, stays apart from it in tools that name a struct's fields by their local names alone, as ExifTool does;
- `apertrust:entries`, one `rdf:Seq` of its tools' and unowned operations' entries in the step's order, each written as version 1 writes it;
- where the step changed the styles applied, or is a style's application's last step, `apertrust:styles` (the text layer's `sidecar::AppliedStyle`, with a fixture ExifTool and exiv2 read whole):
  - it is an `rdf:Seq` of the list after it, newest first, each a struct of `apertrust:name`, `apertrust:file` and `apertrust:before` and `apertrust:after`, each an `rdf:Seq` of entries as version 1 writes them ([decision 106](decisions/0106-presets-and-styles-as-appreset-and-apstyle-files.md#the-styles-applied-to-a-photo), with an example);
  - a step holding the list alone writes its `apertrust:entries` empty, and is told from a Reset by its note, not `history-reset`, and its `apertrust:styles`;
  - the engine's `typed_step` reads a step of no entry holding a list, its note not `history-reset`, as `Change::None`, and one of no entry and no list as an empty Reset, as before. A step whose entries are all left out as it is read, a retired tool's, stays as `Change::None` where it holds a list;
  - it is an addition, so the file stays version 2 (decision 48). A build without it reads it as a field it does not write, `UnknownField`, and opens the photo for viewing only;
  - an edit no style was ever applied to holds none. One whose styles have all been cleared still holds the steps that listed them, until Compress or Discard History leaves no step holding a list.

Every value is read as the text the file holds but the clocks. What cannot be read as written is read as far as it can be and told to the caller as a `sidecar::Problem` in `Edits::problems`. This follows decision 48, which leaves out or clamps an unreadable value with a warning while the photo opens:

- a step's clock that cannot be read keeps the step with no clock;
- a clock of the vector that cannot be read is left out;
- a step with both `apertrust:note` and `apertrust:noteMessage` reads the message;
- either that is no plain text (a struct, an array, a resource or a text with qualifiers) is left out;
- `apertrust:noteArgs` without `apertrust:noteMessage` is left out, and so is whatever `apertrust:noteArgs` holds that is not a text argument (a field of another namespace, an argument that is no plain text, `noteArgs` that is no struct).

So is what the engine reads as a number or a name, kept as written:

- a step's id or batch that is not 16 lowercase hex digits;
- a source none of the five (`sidecar::SOURCES`);
- an end that names none of the copy's steps, every step then taken as applied;
- a step's id twice in its copy (`DuplicateStep`);
- a step's clock past its machine's clock in the copy's vector, or of a machine the vector lacks (`ClockPastVector`), as the vector is to hold the latest clock of each machine that changed the copy;
- `apertrust:entries` that is no `rdf:Seq`;
- a field a save would drop (below).

An edit with any problem opens for viewing only (`sidecar::Reason::Unreadable`), so nothing is written over what this build could not read. Its caption says some of its history can't be read, not that a newer build wrote it. A file of a version above 2 is read as version 2 lays it out, and `Edits::newer` names it. A whole file with one step:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Apertrust 0.5.0+3~g1a2b3c4">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:apertrust="https://apertrust.org/ns/xmp/"
    xmlns:control="https://apertrust.org/ns/xmp/control/"
    xmlns:param="https://apertrust.org/ns/xmp/param/"
    xmlns:arg="https://apertrust.org/ns/xmp/arg/"
    apertrust:version="2"
    apertrust:photo="DSCF0001.RAF"
    apertrust:fingerprint="30482117:4d0ef7895cd32cf78b2af8b9f7a8ee88feb39286faf31897966133fdde7b601d">
   <apertrust:copies>
    <rdf:Seq>
     <rdf:li>
      <rdf:Description
        apertrust:id="7c0e9a14"
        apertrust:number="0"
        apertrust:name=""
        apertrust:end="a1b2c3d4e5f60718">
       <apertrust:clocks>
        <rdf:Bag>
         <rdf:li>
          <rdf:Description
            apertrust:when="2026-03-14T14:02:11.120Z"
            apertrust:counter="0"
            apertrust:machine="5e1f22c9"/>
         </rdf:li>
        </rdf:Bag>
       </apertrust:clocks>
       <apertrust:history>
        <rdf:Seq>
         <rdf:li>
          <rdf:Description
            apertrust:id="a1b2c3d4e5f60718"
            apertrust:when="2026-03-14T14:02:11.120Z"
            apertrust:counter="0"
            apertrust:machine="5e1f22c9"
            apertrust:source="you">
           <apertrust:entries>
            <rdf:Seq>
             <rdf:li>
              <rdf:Description
                apertrust:tool="exposure"
                apertrust:toolVersion="2"
                apertrust:kept="exposure"
                control:exposure="1.2"/>
             </rdf:li>
             <rdf:li>
              <rdf:Description
                apertrust:operation="highlights"
                apertrust:schema="1"
                param:clip="0.9"/>
             </rdf:li>
            </rdf:Seq>
           </apertrust:entries>
          </rdf:Description>
         </rdf:li>
        </rdf:Seq>
       </apertrust:history>
      </rdf:Description>
     </rdf:li>
    </rdf:Seq>
   </apertrust:copies>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
```

- **A fixture holds it:** `crates/library/tests/fixtures/xmp/version-2-history.apxmp`, one virtual copy with five steps, the end on the fourth. It has:
  - every source but Default;
  - a note in words;
  - a message with its arguments, one of them named `id`;
  - a batch;
  - a switched tool on;
  - an unowned operation's entry;
  - two machines' clocks.

  The checks on it:
  - the text layer writes it back byte for byte;
  - ExifTool 13.55 (`exiftool -a -G1 -struct`) and exiv2 0.28.9 (`exiv2 -px`) read it whole, without error or warning. ExifTool reads each `apertrust:when` as a date and shows it in its own form (`2026:03:14 14:02:11.120Z`), and shows the argument `id` apart from the step's (`NoteArgs={Id=…}`);
  - a copy at Original, with no clock and no step, written by the text layer, reads in ExifTool (`exiftool -j`) with its empty arrays empty;
  - the tests run each tool where it is installed and skip it where not (`tests/sidecar_fixtures.rs`).
- **The end is stored as a step's id,** not a count, so it stays right when two logs join by clock (step 14); the protocol's `end` is its count, worked out as the log is read.
- **Version 1 reads as a step of each tool,** tools first, then each operation's unowned parameters, each in id order, whatever the file's order:
  - source You, no note, sharing a batch where there are several, so one Undo takes the edit read back whole;
  - the first step's id is the first 16 hex digits of the BLAKE3 hash of the file's bytes, each next one more, and the batch's the next 16, so every machine reading the same file gives the same steps;
  - their clock's time is the file's modified time, its counter 0 and its machine id `00000000`, unknown;
  - the end is after the last;
  - a file with no tool and no parameter reads as no step, end 0;
  - only such a file, or none, is a photo with no history given its default steps ([Original and the default steps](#original-and-the-default-steps)). Every other log, an older build's version 2 among them, is given none;
  - version 0 reads through version 1's reading, as now. Such a file is written as version 2 only at the next change;
  - `Edits::parse` is the one conversion, the engine's `sidecar` reading each step's entries with the tool definitions as for a file of version 2;
  - `Edits::parse` reads it as one virtual copy, `sidecar::FIRST_COPY`, id `00000000`, number 0 and no name. It is the same on every machine so that two machines changing the same version 1 file compare one copy (decision 52). Its history is those steps, its end the last step's id and its clock vector their clock. A file holding no entry reads as the copy with no step, its end empty.
- **Every entry of every step** follows decision 48's rules, not only the edit at the end, since a save writes them all. A newer tool version or an unknown tool anywhere in the log makes the photo view-only, and an older one is migrated entry by entry. An entry this build leaves out with a warning, a retired tool's or an operation's it does not run unedited, is left out of its step. A step left with none is left out, its place in the end with it.
- **The engine reads the first copy,** the one a photo opens, and writes its log, end and clock vector into the file as read. In it the photo's name and fingerprint are worked out as the photo opens, and any other copy is kept as it was, so a save drops nothing (several copies are the library's step 11).
- **Compress and Truncate in the file** leave only the steps they kept, and the copy's clock vector advanced with their own clock; Discard History, and either at end 0, leave the copy with no step and its end empty, the vector advanced likewise. Discard History on an edit whose history cannot be read writes its fresh log there, the copy's other fields and the other copies kept as read.
- **No limit on the number of steps,** as darktable has none; Compress and Truncate are how the person shrinks a log. As written, one tool's step of two controls set and kept is about 720 bytes, so 1,000 steps are about 0.7 MB (decision 47). A 1,000-step log is read within 20 ms and written within 50 ms on the M4's SSD, measured below; over SMB to the NAS it is still to be measured.
- **What other tools write beside the edit,** at the file's top level in their own namespaces, as ExifTool's `dc:subject` or `xmp:Rating`, is kept as read (`Edits::other`) and written back after Apertrust's own properties.
  - These are a `Problem` (`UnknownField`):
    - a property of Apertrust's own at the top that this build does not know;
    - any field in a copy, a step or a step's entry that it does not write, of any namespace;
    - a field a step's entry holds twice, a control or a parameter among them;
    - an entries item that is no entry;
    - an attribute the XMP layer keeps nothing of, `rdf:datatype` or an `xml:` one but `xml:lang` (`Xmp::dropped`).
  - So the edit opens for viewing only rather than lose them, its caption saying some of the history can't be kept (decision 48).
- **Measured with 9.5** on the M4's SSD, release build, a log of 1,000 steps of Exposure, two controls set and kept in each. Each figure is the median of nine runs (`a_1000_step_log_reads_within_20_ms_and_writes_within_50_ms` in the engine's `sidecar`, ignored, run by hand; it fails over either bound). There were four runs with the machine otherwise quiet and three while other builds loaded it:

  | File | Machine | Read: the file, the text layer, the typed entries | Written: the XML and the safe write | Of it, the XML |
  | --- | --- | --- | --- | --- |
  | 722 kB | quiet | 6.4 to 7.2 ms | 12.0 to 12.9 ms | 6.4 to 7.1 ms |
  | 722 kB | loaded | 11.6 to 15.7 ms | 17.0 to 21.8 ms | 11.9 to 15.8 ms |

  The session builds the XML on the engine thread as it hands each completed change and each move of the end to the writer. So at 1,000 steps a change costs that thread about 6 to 16 ms beside its frame, and the writer writes it on its own thread.
- **The index** counts a photo edited when some tool's last entry up to the end is not empty, a fold of the entries as text, and keeps the history's length for Filters' History (decision 73).

#### Step 8 first, in two parts

History needs two parts of the library's step 8, and they come first:

- **8.1, the clock and the machine id,** built in `apertrust-library`'s `clock`, before the log, so every step carries its real clock from its first build. The system's machine id is read through the safe crate `machine-uid`, with no `unsafe` of Apertrust's ([library.md](library.md#version-2)).
- **8.2, version 2's text layer,** built in `apertrust-library`'s `sidecar` before history is saved:
  - the photo's identity (`apertrust:photo` and `apertrust:fingerprint`);
  - `apertrust:copies` with its virtual copies, each with its id, number, name, clock vector, log and end, each time an XMP Date;
  - version 1 read as a step of each tool, sharing a batch;
  - the history fixture ExifTool and exiv2 read;
  - the clocks' drift bound, `Clock::observe` ignoring another machine's clock read more than 5 minutes past the wall clock ([decision 47](decisions/0047-where-edits-live-and-what-the-sidecar-holds.md)).

**Why history does not land in a version 2 of its own first:** history belongs inside `apertrust:copies`, one log per virtual copy. Holding it elsewhere first and moving it into `apertrust:copies` with step 8 would change how existing version 2 files read, against decision 48's one fixed layout per version. It would need a third version, and builds between the two layouts, nightly ones among them, would open each other's edits view-only.

**What step 8 leaves to later steps:**

- the fingerprint's uses, re-pairing a renamed raw (step 18) and keying thumbnails (step 6);
- the commands for more than one virtual copy, and tombstones (step 11);
- comparing two copies by their clock vectors (steps 10 and 12).

### The CLI

`apertrust-cli` works on the sidecar directly through the engine's `history` and `sidecar`, as `edit` does today, never through a session. The app's session finds such a write before its own and takes the newer file ([Behaviour](#behaviour)).

- **`edit FILE`** adds one change for all its flags, source You:
  - `--note TEXT` is its note, `Note::Text`, stored as written on each of its steps. An empty note is a usage error, and one with nothing to change is not used, which `edit` says;
  - it makes a step of each tool its flags write, in the order of its flags, sharing a batch, as the session's change of several tools is;
  - `--clear` resets the edit within that change, the log kept, as one Reset step first, which keeps its `history-reset` note whatever `--note` says. With the end among the default steps it is that step though it moves no value, applying the tools not applied, as the session's Reset there;
  - `--enable TOOL` and `--disable TOOL` turn a tool on or off as the session's `Enable` does (decision 115), each a step of its tool at its place among the flags. `--enable` of a tool the end leaves not applied is that step though it moves no value;
  - an edit while the end is below the last step drops the later steps, keeping only those of tools always on or on by default with no step up to the end, as in the app;
  - a photo with no history is given its default steps before the change, as the app's first change gives them, so the History tab and `history` list the Defaults group and Original leaves out the tools darktable's workflow applies;
  - a photo with no `.apxmp` takes darktable's rating, reject, colour labels, metadata fields and version name from its `.xmp` into that first write, as the app's does (decisions 51 and 110);
  - one that changes nothing writes nothing;
  - the file is written as version 2, and an edit open for viewing only is refused;
  - built with 9.5, `--note` and the default steps with 9.9, `--enable` and `--disable` with decision 115's step 115.4.
- **`history FILE`** (built with 9.9, `crates/cli/src/history.rs`) lists the history as the History tab does, in words, newest first:
  - each step shows:
    - its number;
    - its tool's id (Reset for Reset's step, an operation's id for its unowned parameters);
    - what changed as the tab's line says it (the control with ↑ or ↓, the arrow alone for the tool's own control, `N controls` for several);
    - its source where it is not You;
    - a default step's ` · default` outside the Defaults group, as an edit started afresh leaves after the end;
    - its note (`Note::Text` in quotes, a message by its id);
    - its time in UTC to the minute (`no date` for a version 1 edit's of unknown time);
  - a batch of two or more steps is under a line with its range, how many steps, its source and its note;
  - the default steps are under a line of their own (`defaults: 10 tools every photo runs`);
  - then Original, 0;
  - the end's line is marked `>`, and under the steps after it come how many there are and, where it keeps any, how many the next edit drops and how many it keeps, moved below the end;
  - changes are described on the photo's defaults, its image context read from the raw's metadata alone, in milliseconds, with no decode. A file the decoder cannot read is described on no metadata;
  - an edit open for viewing only is listed with a line saying why and what changes it;
  - there is no `--json` yet.
- **One move a run,** each a write of the sidecar, with the copy's clock vector advanced with a clock of its own. It is written only over the file as it was read (the size, modified time and BLAKE3 hash `edit` compares, before the write and again just before its rename). Another program's write between the read and that last check refuses the run, exit status 1, the file left as it is, since a move chosen from one listing is not made again on another. One landing between the last check and the rename is lost, the same limit as the session's writer (decision 52). A move that would change nothing writes nothing and says why, exit status 0. Each follows the session's rules, through the engine's own functions:
  - `--undo` and `--redo` are the session's fallback, as after reopening the photo, since the CLI keeps no undo records. `--undo` moves the end back over the step before it and the rest of its batch, stopping above the last default step before the end, wherever it lies (`Log::undo_end`). `--redo` moves it forward over the next and the rest of its batch (`Log::redo_end`);
  - `--go-to N` puts the end after step N as the listing numbers it, 0 for Original; a step the history lacks is refused, exit status 1;
  - `--compress` (`Log::compressed`) and `--truncate` (`Log::truncated`) drop the steps after the end, the default ones among them, as the session's do. So neither changes what the photo shows but at end 0, where both drop every step and say, as `--discard` does, that the photo is given its default steps as it next opens;
  - `--discard` drops every step, the file written with none and the photo given its default steps as it next opens.
- **Refusals,** as `edit`'s:
  - an edit a newer Apertrust wrote takes no move;
  - one with a `sidecar::Problem` takes `--discard` alone, which starts its log afresh from the edit as read, as the session's `DiscardHistory` does (`Log::afresh`, noted `history-discard`). Default steps alone are written as no step where every one applies, else as they are. What could not be read goes with the old log;
  - two moves at once, or an empty `--note`, are usage errors, exit status 2.

A history of 14 steps after `--undo`: three changes by `edit`, the first giving the photo its default steps, the second of two tools with `--note`:

```text
$ apertrust-cli history IMG_0001.ARW
IMG_0001.ARW: 14 steps, the end at step 13; times in UTC
     14  exposure ↓                             2026-11-14 10:05
         1 undone: the next edit drops it
  12–13  2 steps · "Warmer look"
>    13    dynamic_range agx_subject_exposure ↓  2026-11-14 10:04
     12    colour_balance contrast ↑            2026-11-14 10:04
     11  exposure ↑                             2026-11-14 10:02
   1–10  defaults: 10 tools every photo runs
     10    dynamic_range                         2026-11-14 10:00
      ⋮
      1    rawprepare                           2026-11-14 10:00
      0  Original
```

### In the app

- **Edit › Undo and Redo** and their keys (Ctrl+Z, Shift+Ctrl+Z, Ctrl+Y off the Mac; [gui.md](gui.md#the-menus)) send `Undo` and `Redo`, enabled from the mirror's `History::undo` and `redo`, naming what they would do as History names it ("Undo Exposure · Sky", "Undo Go to Step", "Undo Compress History", "Undo Truncate History"; `menu-undo-step`). In a focused text field they act on the field (decision 39).
  - Built (9.4), on the Mac's bar and in the menu button's menu:
    - enabled while the photo is live and not open for viewing only, on the main window with no modal dialog over it, and repeating while a key is held;
    - the Toolbar's Undo and Redo run them too, enabled from the history alone, and keep the plain words Undo and Redo for now.
  - The words of the steps they would move (`history::steps`, the app's), named only while the photo takes edits:
    - their note, which a batch's steps share (`history-reset` reads Reset), else the title of the first step's tool the app knows, with how many more it knows for a batch ("Undo Exposure and 2 more", `history-tools`);
    - a `GoTo` is `history-go-to-step`;
    - steps none of whose tools the app knows, as an operation's unowned parameters alone, read Undo alone;
    - darktable's label after a • and a layer after a · join with layers.
  - A focused text field keeps the keys for its own undo, and the Mac's items keep them too. Performed or chosen from a menu while it has the focus, Undo and Redo read Undo and Redo and hand the field egui's own keys for the next frame.
- **The History tab** draws `History` ([The History tab](#the-history-tab)):
  - a line per step from `changes` and `note`, the tag from `source`, the tooltip from `changes`, `note` and `clock` (dates and times through `icu_datetime`), the end's later steps greyed;
  - a click on a step, a default step among them, sends `GoTo` of it, on a group's line `GoTo` of its last step, and on Original `GoTo` of Original;
  - Shift-click on a step opens the tool;
  - a step's menu sends `GoTo`, `Compress { up_to }` or `Truncate { after }` with the step;
  - the rocker on the step of a tool not always on sends `Enable` as the header's rocker does (decision 115);
  - the ⋯ options menu's Compress History sends `Compress` at once with the end at the last step, and once asked otherwise, Truncate History `Truncate`, Discard History… sends `DiscardHistory` once asked, and Reset sends `Reset`;
  - Create a style…, in Edit and the History section's ⋯, comes with styles (Phase 3).
  - Built (9.6), the app's `history::tab`, the History tab, with no Scopes, Snapshots to come over it. The History section is open at first and kept open or closed as every section is. Its header is drawn apart with `Section::show_header` in `PanelBody::header`, staying over its body, `section_body`, as it scrolls.
    - The list is from the mirror's `History` (`history::listed`), each line 26 points, holding:
      - its piece of the rail, `apertrust-ui`'s `Rail`;
      - its number in the caption size, centred in a column between the rail and the names. The column has one width for the whole section, so nothing moves as it scrolls. It is wide enough for a two-digit range ("12–16") by default, and wider where the highest step's number or a batch's range needs it, the names moving right by as much (`Columns`);
      - the name;
      - what changed in the small secondary text (`history::summary`), cut at its end where the line has no room;
      - the tag, only for Auto, Style and Assistant, in the caption size at the line's end.
    - The end's line is on `list_chosen`, its name in `text_strong` and its change and number in `text`.
    - The steps after the end are in `text_secondary`. The undone mark (`history-undone`, 20 points) is under the last of them, cut at the row's end with its whole words in its tooltip. To screen readers it is a note, not one of the list's items, with no arrow or dot: "2 undone: your next edit replaces them" (`history-undone-said`).
    - A name, a change or the mark that has no room is cut at its end with …, and where not even one character and … fit, nothing shows (`history::fit`).
    - Reset at the end has its glyph ringed, a shape as well as a colour. With no history the rail is drawn in `text_disabled`, as the words.
    - Screen readers hear a step with its values before and after in place of the arrows, which they have no tooltip to explain, as "Step 3: Exposure, +1.200 EV to +0.950 EV" (`history-step-name-change`, `history::heard`, the tooltip's words). An undone one's description says first that it is not applied.
    - With no history, no photo or one opening before its history arrives, there is Original alone, drawn disabled. While another photo opens, the photo left's history stays until the next one's metadata, taking no click and its rocker resting.
    - The lines are worded once for each history, language and day and kept in egui's memory, one slot (`history::kept`). Wording 1,000 steps takes 4.6 to 5.3 ms in a release build on the M4, three runs, too much for every frame.
    - Each frame lays out only the groups open, kept in egui's memory by their key (`GroupKey`: a batch's id, or the Defaults). Each line's widget id comes from what it is, a step's id, a group's key or Original, so the focus stays on its line as groups open and close.
    - A group's line is a 26-point line with its chevron, 10 points, where the names start, its name 13 points after it in the body size's medium weight. A line inside a group stands 13 points further in.
    - A day's heading is 18 points, its words in the caption size's medium weight and the secondary text where the names start, the rail through it. The gap over the Defaults is 4 points.
  - A click on a step sends `GoTo` of it, and on Original `GoTo` of Original, only while the photo takes edits, live and not open for viewing only, and the lines take no hover band otherwise. Shift-click on a step opens the tool whatever the photo (`Shell::reveal`). Reset, the header's reset button before its options (`Section::utility_reset`), runs Reset Edit, the action the Toolbar's Reset runs. It is enabled as that is, while the photo takes edits and the edit holds anything, or the end lies before a default step, which Reset applies (`Mirror::resettable`). A step's line is its tool's title even with a note, which its tooltip gives beside who and when. Reset's reads Reset, and a step that names nothing reads its source. In Reset's tooltip a tool with nothing to describe reads its title alone.
  - The dates through `Translator::format_date_time` in `apertrust-ui`, ICU4X's `icu_datetime` with CLDR's data compiled in.
  - Built (115.3), the rocker:
    - it is at the end of a step's line of one tool the app knows that is not always on for the photo (`ToolState::always_on`), switched or on by default. It is never on a step of an always-on tool, a step after the end (`Line::greyed`), Reset's, a group's line or Original;
    - it is the design system's `Rocker` in a 16-point slot (`Rocker::size`). It is shown under the pointer and while the line or the rocker has the focus, so Tab reaches it from the line, and never at rest, the tool on or off. Every line leaves its room, so the tags line up;
    - it is the header rocker's second control, the same rocker in the same states. It shows On or Off as the header's does (`tool_panel::header::Applied`, from the mirror's values, `ToolState::enabled`, what renders at the history's position, a pending change shown), with no plate, lit under the pointer and held down as the header's;
    - a click, Space or Enter with its focus, or a press that began on its place before it was drawn, as a tap's, sends `history::Pressed::Enable`. The app turns it into the header rocker's own change, `Change::Enable` (`rocker_toggles`), so it is sent as `Enable`, shown at once and said politely as the header's click is, and goes to no step;
    - a right-click on it, or a Control-click on the Mac, is the line's: it opens the step's menu and never toggles;
    - while the photo takes no edits it is drawn disabled, its state shown, and takes no click;
    - while the tool is off, its name is struck through in `text_secondary` on its lines, and their descriptions say "Not applied" first (`section-not-applied`), as a later step's do;
    - to screen readers it is the header's rocker: named "Apply Grain" (`section-rocker`), pressed while the tool is on, described by the tool's state (`section-rocker-at-defaults` and the rest);
    - with the pointer on it, no tooltip shows, as on the header's;
    - it sends no `Hide`.
  - Built (9.8; decision 93), the options: ⋯ at the header's end, enabled while there is a history, opens a pull-down of the popup service, native on the Mac. Its items are those History declares (`ToolDefinition::menus` at `Place::Options`), registry actions the menu builder lists (`menus::options`):
    - Compress History (`compress-history`);
    - Truncate History (`truncate-history`), an item of its own;
    - Create a Style… (`create-style`), its dialog ([gui.md](gui.md#creating-a-style)), enabled while the photo takes edits and its edit touches a tool;
    - a separator;
    - Discard History… (`discard-history`).

    Each is enabled from the mirror's `History` (`history::options`), carried by the actions' state:
    - Compress History while the photo takes edits and a step follows the end or a step is not a default one, since a log of default steps alone with the end after them is compressed already;
    - Truncate History where a step follows the end, drawn disabled otherwise;
    - Discard History… while the photo takes edits, unless the log is a new photo's default steps with the end after them, and always on an edit view-only because of a `sidecar::Problem` once it is live. The session refuses it before.

    Compress may still find nothing to do, each tool's step up to the end its last and none empty, which `History` does not tell. The session then records nothing. A menu opened for one photo closes as another opens, and a choice from it is dropped (`tool_panel::header::pressed`). Compress History's tip says it keeps each tool's last step up to the chosen one, the photo unchanged but at Original, where the whole history goes. Truncate History's says it removes the steps after the chosen one, with the same exception (`actions::options_tip`).
  - Built (9.8), Discard History…: the item and Edit › Discard History… (`discard-history`, no default key) run one action, enabled as the actions' `State::can` says. It asks first, with the system's alert (decision 41; `alerts::discard_request`):
    - "Discard this photo’s history?", Discard History, destructive with no key, and Cancel, the default, which Return and Escape press;
    - the message says Undo brings it back while the photo is open;
    - it has Don't ask again, which a yes with it ticked turns off, kept as `history.ask_before_discard` (Settings › General › Confirmations; `alerts::Question`), unless `--conf` holds it;
    - on an edit open for viewing only because of a `sidecar::Problem` it always asks, with no box. The message says what cannot be read is lost for good and names the edit's file, so the person can copy it first. It is the one history command enabled there;
    - a yes sends `DiscardHistory` to the photo it was asked for, opened the same way. Another photo, or none, open by then drops it, and the same photo whose history became unreadable or readable meanwhile is asked again in the other words (`alerts::discard_confirmed`);
    - what it does is decided in one pure function of the photo, the setting and the platform (`alerts::discard`): ask, send at once, or nothing;
    - where the platform shows no alert, Discard History… is disabled wherever it would ask, with the setting on or on an unreadable edit, both items saying why (`history::discard_why`: `history-discard-no-alert`, which points to the setting, or on an unreadable edit, which always asks, `history-discard-no-alert-unreadable`; `alerts::discard_runs`, `actions::why_unavailable`). With the setting off on an edit that reads whole it runs;
    - its tip says what it does, on an unreadable edit that it starts the history afresh.
  - Built, Compress History: the header's button and ⋯'s item (`compress-history`, `Intent::CompressHistory`) ask first whenever the History end is not at the last step, with the system's alert, as Discard History… does (`alerts::compress_request`):
    - "Compress the history?", Compress, destructive with no key, and Cancel, the default, which Return and Escape press;
    - the message says what goes: with the end in the middle, "The 3 steps after the selected one will be removed."; at Original, "All 12 steps will be removed and the photo will be unedited.", the count in each language's plural form (`alert-compress-after-message`, `alert-compress-all-message`). It has no Don't ask again and no setting;
    - with the end at the last step nothing the edit holds is lost, so it sends `Compress` at once;
    - a yes sends `Compress` to the photo it was asked for, if the question is still the same. Another photo, or none, open by then drops it, and the same photo whose steps after the end changed meanwhile is asked again (`alerts::compress_confirmed`);
    - what it does is decided in one pure function (`alerts::compress`) of the photo, what it would drop (`history::compress_drops`) and the platform: ask, send at once, or nothing;
    - where the platform shows no alert, Compress History is enabled only with the end at the last step and disabled elsewhere, both items saying why (`history::compress_why`: `history-compress-no-alert`; `alerts::compress_runs`, `actions::why_unavailable`), as Delete Style… is;
    - a step's Compress up to Here asks the same question wherever steps follow its step, the step the one selected ("The 2 steps after the selected one will be removed.", `history::step_drops`, the default steps among them), and runs at once on the last step. A yes reaches only the same photo, the same step and the same steps after it (`alerts::Compressing::up_to`); where the steps after it changed meanwhile it asks again, and another step or photo drops it. Where the platform shows no alert it is disabled on a step with steps after it, saying why (`history-step-compress-no-alert`, `State::no_alert`), and enabled on the last.
  - Built (decision 91), a step's menu:
    - a right-click on a step's line, a Control-click on the Mac, Shift+F10 or the Menu key with the line focused, or a screen reader's ShowContextMenu on it, asks for it (`history::Pressed::Menu`, `history::StepMenu`). The shell opens it through the popup service, native on the Mac, at the pointer or under the line. The focus goes back to the line as it closes (`Shell::step_menu`, `menus::context` at `menus::Place::Step` with `Target::Step`, named "Step 3" to screen readers, `context-menu-step`);
    - its items are registry actions with no default key, `history-step-go-to`, `history-step-show-tool`, `history-step-compress` and `history-step-truncate` (`Intent::HistoryStep`), drawn disabled with their tips as ⋯'s are (`actions::options_tip`);
    - they are enabled from what they can do on the step (`history::stepping`, carried as `State::step`). Only the step's menu sets it, so a key settings give one does nothing, since they act on a step, which no key names. The conditions are:
      - Go to Step while the photo takes edits and the step is not the end;
      - Show Tool where the step has a tool the app knows;
      - Compress up to Here as Compress History is, and where the platform shows no alert not on a step with steps after it, which it would ask about;
      - Truncate after Here while the photo takes edits and a step lies after it, a default step among them;
    - each sends one command with the step, `GoTo { step }`, `Compress { up_to }` or `Truncate { after }`, Show Tool none;
    - a choice runs on the step as the history then stands, and nothing where the step is gone. One made for another photo is dropped, as the photo's menu drops it (`context_popup`).
  - Compress, Truncate and Discard History take away the colour pickers' warnings shown on the photo, as Undo does (`Picked::clears`), since darktable reloads the history and its modules' `gui_update` after each (`dt_dev_history_truncate`, `src/develop/develop.c:1860`).
- **Changes of several commands** go as one `Step { source: You }`: the tone equalizer's release and its reset of the nine bands.
- **A batch on several photos** (decision 109):
  - built, Edit › Undo and Redo name how many photos they take the batch back or put it back on ("Undo Warm film on 12 Photos", `history-on-photos`), from `Move::Steps::photos`. Redo's steps come from `History::held` where Undo took them out of the log;
  - built, the notice after it, its Undo sending `UndoBatch` ([gui.md](gui.md#selection-and-the-active-photo)).
- **An edit part of whose history cannot be read** opens for viewing only with its own words in the caption's tooltip, not a newer build's (9.5):
  - "Some of this edit’s history can’t be read: open for viewing only" (`photo-view-only-unreadable`);
  - or, where it holds a field this build would drop, "… can’t be kept …" (`photo-view-only-unkept`).
- **A move another program's change did not keep** (`SessionError::MoveNotKept`) is a lasting notice over the photo, in the app's words (`edit-move-not-kept`, naming Undo, Redo, Go to, Compress, Truncate and Discard History). No frame clears it, until another photo is asked for (9.5). Screen readers hear the Viewer's words as a polite status. Planned, a problem notice in the bottom lane, kept until closed and said once, assertively, nothing left in the photo's middle (decision 118, [gui.md](gui.md#notices-and-states)).
- **An edit not saved over another program's file** (`SessionError::NotSaved`) is the save state's failed write, in the app's words (`edit-not-saved-unreadable`, `edit-not-saved-view-only`): Quit asks rather than waits, no frame clears it, and one told as the photo closes is the photo left's, `edit-not-saved` over the next photo (9.5), planned a problem notice naming it, kept until closed (decision 118).
- **Reset Edit and Discard History…** have no default key, as darktable's discard history has none (its button registered with no key, `src/libs/copy_history.c:328-330`; the history module's reset asking first, `src/libs/history.c:1335-1354`), since it throws the whole edit away at once. A person may bind one in Settings › Shortcuts, as every action. The registry's comment on `reset` says so.

### Against darktable

| darktable 5.6.2 | Apertrust | Why |
| --- | --- | --- |
| A history list saved with the image, and an undo stack in memory of the whole history and its end before each change, lost on leaving the darkroom (`src/common/undo.c`, `src/libs/history.c:664-686`) | One log saved in the sidecar, and done and undone records in the session's memory, lost as the photo closes; only with no record, Undo and Redo move the log's end, each such move recorded for the other to reverse | Undo survives reopening and a crash (decision 47) |
| Undo of a change restores the history without its item; Redo brings it back | The same: Undo takes the step out of the log, any steps it dropped coming back | Kept |
| History items merge a tool's consecutive changes until another tool takes focus (`_dev_add_history_item_ext`) | Steps merge only as undo merges a widget's changes | History and Undo agree |
| A history item is one module's (`develop.h:34`); a style, a copy or a paste adds an item per module in one undo group (`styles.c:954`, `history.c:157`) | The same: a step of each tool, sharing a batch id, which Undo and Redo move whole; `GoTo` lands on any step | Kept |
| Undo merges changes to the widget changed last, a move or a reset alike, within 10 s of the record's start unless 2 s have passed since the pipe finished the last (`develop.c:1351-1370`, `:885`); only widgets wired through `dt_iop_gui_changed` merge, so changes through a module's own callbacks never do, White Balance's settings, finetune, temperature and tint among them (`develop.c:1359`; `src/iop/temperature.c:1712`, `:1782-1945`, `:2198-2201`) | The same, by target, every control and preset row alike, White Balance's among them; the 2 s from the first frame published that includes the step's last change | One rule for every tool, whatever its controls are wired through (decision 78) |
| An edit below `history_end` deletes the items above it, but moves an always-on module's item with no earlier entry below the end, a person's later item among them, and drops the auto-applied items of Exposure, Colour Calibration and the tone mapper, which are not on by default and have an on/off button (`develop.c:1191-1229`, `:1215-1222`), so the photo goes on without them | The same: the steps above the end dropped but one of a tool always on or on by default with no step up to the end, moved below; Exposure's, Colour Calibration's and the tone mapper's default steps dropped, those tools then not applied | Kept: a default step is a step like any other |
| A click on a history item is undone by Ctrl+Z (`history.c:1297-1318`) | The same, while the photo is open | Kept |
| Shift-click on the active item, the one at `history_end`, does nothing: the click returns before it looks at Shift (`history.c:1265`) | Shift-click on the end's line opens its tool, as on any other line | Shift-click only shows a tool, so it serves on every line alike |
| Items above `history_end` look as the others; only the active item is marked (`gui_update`, `history.c:1129-1187`) | The later steps in the secondary text, hollow on a dashed rail, the undone mark under them saying the next edit replaces them; the end's line chosen, its dot larger | What a click on a later step would bring back is seen at once, and what the next edit drops |
| An item reads its tool's name alone; what changed is in its tooltip | The line says what changed after the tool's name, the control with a direction, and its source where it is not the person's own | The step is found without a tooltip for each |
| An item's tooltip lists its changes alone (`_changes_tooltip_callback`) | The changes, then who made the step and when | Steps come from several sources and are kept across sessions (decision 78) |
| The history module's reset asks first, "delete image's history?", while `ask_before_discard` is on, as it is by default (`gui_reset`, `history.c:1335-1354`) | Reset in the History header asks nothing | It is a step, which Undo takes back; after reopening too once step 9.5 saves the log |
| Compress keeps the last item per operation and instance below `history_end` and deletes the rest, those above the end among them, the whole history at end 0, undone by Ctrl+Z (`src/common/history.c:1212-1216`, `:1244-1255`) | The same, empty entries dropped, since an empty entry and none are the same reset state, but a default step and the last step of a tool darktable's workflow applies, which applies it | Kept; neither changes what the photo shows but at end 0. Compress keeps the last default step up to the end, a later step of its tool following, where a tool darktable's workflow applies is not applied and no other default step would be left, as darktable's flag keeps that tool off |
| Ctrl-click on compress truncates: the items at and above `history_end` deleted, the rest kept, undone by Ctrl+Z (`src/common/history.c:1366-1376`) | `Truncate`, Truncate History, an item of its own in the History section's ⋯ (decision 93) | Departs: an item of its own, found without knowing to hold a modifier |
| A new photo's history lists the modules on by default with no on/off button, then those with one, each in the pipe's order, then the workflow's auto-applied presets in the order its preset query returns them (`develop.c:2142-2171`, `:2343`) | The default steps, 1 to n, in the same three groups, the third, Exposure, Colour Calibration and the tone mapper, in the pipe's order | The third group is no presets in Apertrust, but the tools darktable's workflow auto-applies; Curves, which none applies, has no step |
| Original, and the end below an auto-applied item, show the image without that module; the default-enabled modules run at their defaults (`dt_dev_pop_history_items_ext`) | The same: the end before a default step leaves a tool darktable has off by default not applied, and so does a change there that drops the step | Kept |
| Auto-applied presets applied once in a history's lifetime (`DT_IMAGE_AUTO_PRESETS_APPLIED`); a default-enabled module missing from any history prepended at each read (`_dev_add_default_modules`), renumbering its items | Default steps given only to a photo with no history; a default tool a later build adds runs at its defaults with no step | Every step keeps its number |
| Auto-applied items are no undo records | Undo's fallback stops above the default steps | Kept |
| A new photo's default modules are listed as items like any other, a line each (`gui_update`, `history.c:1129-1187`) | The default steps are one closed group, Defaults, over Original, their range and how many tools, opening to a numbered line each | They are the same on every photo; closed, they stop reading as edits |
| A style, a copy or a paste lists an item per module, a line each, though one Ctrl+Z takes them back together (`styles.c:954`, `history.c:157`) | A batch is one closed line, its note or how many tools, its range of numbers, its tools and its source, opening to a line a step; a click on it goes to its last step | Undo moves a batch whole, so the tab shows it whole, its tools still a line each inside it |
| The list has no dates: a history item holds no time (`develop.h:34`) | A heading over each day's steps, Today, Yesterday with its date, then the date, from the steps' clocks | Steps are kept across sessions with their clocks (decision 47), and an edit worked on over several sittings reads in chapters |
| Discard history removes the history, asking first unless told not to (`ask_before_discard`), undone by Ctrl+Z until leaving the darkroom; no default key | Discard History… (`DiscardHistory`) the same, as going to Original and then Compress, undone through its one undo record while the photo is open; no default key. Reset, a step that resets the edit with the log kept, beside it | Kept; Reset is undoable after reopening too once step 9.5 saves the log (decision 47) |
| A reset leaves no item of its own: discard deletes the items, and a tool's reset is that tool's item | Reset is one step holding an empty entry for every tool it reset, one Reset line | One line says what was done, where a step of each tool would list every tool the edit held |
| `history_end` stored as a count | The last applied step's id | Logs that join by clock (step 14) |
| A style applied tags the photo `darktable\|style\|<name>`, with no order and nothing to take one off alone; every such tag goes whenever the history is deleted, as by discard, the lighttable's Undo, a style in overwrite mode, Compress or Truncate at end 0 and an overwriting paste (`src/common/styles.c:965-972`, `src/common/history.c:137-138`, `src/common/history_snapshot.c:169`) | The styles applied a list in the log, newest first, with each tool's state before and after, which Undo and Redo move, and Clear (decision 106) | A style can be taken off later without undoing what came after it |

### Where the code lives

| Part | Where |
| --- | --- |
| The log, steps, fold and merge, the default steps and the tools not applied, compress, truncate and an unreadable history started afresh | `apertrust-engine`'s `history` |
| Leaving out the operations of a tool not applied | the engine's `edit` (`instances`) |
| Commands, `Event::History`, the undo records, the gesture and merge clocks, the newer file taken in | the engine's `session` |
| The styles applied: the list's rules, its replay on a newer file, `ApplyStyle`, `ApplyEdit` and `ClearStyle`, a style or a copied edit on a photo open or not | the engine's `history` (`AppliedStyle`, `on_top`, `replay`) and `session/styles.rs` (`style_photo`, `style_log`) |
| Version 2's copies and steps as strings | `apertrust-library`'s `sidecar`, built with step 8.2 (`sidecar::Edits`) |
| Reading and writing steps with the tool definitions | the engine's `sidecar` |
| The clock and the machine id | `apertrust-library`'s `clock`, built with step 8.1, its drift bound with 8.2; the system's machine id read through `machine-uid` |
| Undo and Redo, the History tab, its rocker, changes of several commands as one `Step` | the app's `actions`, `menus`, mirror, `tools` and `history`, and `apertrust-ui`'s `Section` and dates |
| `edit` and `history` | `apertrust-cli`, `history` in `crates/cli/src/history.rs` |

### Tests

**Built with 9.1:**

- **The log** (`history/tests.rs`):
  - a change's entries holding each changed tool's whole state, an empty entry its reset;
  - the fold, each tool's last entry up to the end;
  - a step added below the end dropping the steps after it;
  - the steps described control by control, before → after, a switched tool's on and off and an unowned parameter, each described once.
- **The session's history** (`session/history/tests.rs`):
  - over 40 seeded random sequences of 300 changes, completed changes, Undo, Redo and reopening, which clears the records so Undo and Redo fall back, half of them from an edit read from a file:
    - the fold is always the edit;
    - every step's fold is the edit as it left it;
    - Undo and Redo are each other's inverse;
  - Undo taking a step out of the log and Redo putting it back;
  - an edit below the end dropping the later steps and Undo bringing them back;
  - the fallback mixed with records;
  - a change not yet a step made one before Undo;
  - the budgets measured (`the_fact_s_budgets`, ignored).
- **The session** (`session/tests/history.rs`):
  - the `History` after an open's values not yet live;
  - one `History` per batch that changed it, after `Values` and before `Frame`, none during a gesture, `through` never decreasing, shared steps the same `Arc`s;
  - Undo and Redo rendering and saving each other's inverse;
  - Reset a step, turning a switched tool off, its Undo bringing each back;
  - a pending `Set` and a drag taken back by Undo, a gesture another command ends, or whose release is refused, a step of its own;
  - after reopening, the fallback and an edit dropping the step read, which Undo brings back;
  - `Undo` and `Redo` refused while not live and view-only.

**Built with 9.2:**

- **The session's history** (`session/history/tests.rs`):
  - the random sequences with `GoTo`s among them, each landing on the edit its step left, or Original's, and Undo and Redo taking it back and putting it back;
  - `GoTo` and Undo, after it and after it and an edit, which brings the dropped steps back, then the end;
  - Original, the end where it is, and an unknown step refused.
- **The session** (`session/tests/history.rs`):
  - a `Step` of its source and note, which Undo takes back whole;
  - a `Step` refused whole with its index, writing nothing, a command not on the edit's values inside refused as `NotInStep`;
  - `Default` refused, beginning no gesture, and no step of `Default` following;
  - an empty `Step` refused, the gesture under way going on;
  - a refused `Step` beginning no gesture, in these cases:
    - one going on with the gesture leaves it under way;
    - one of another source ends it as a step of its own;
    - one that would have taken the gesture in leaves it a step of its own, the edit as the gesture left it;
  - a `Step` taking in the gesture on a tool it writes, and one on another tool leaving the gesture a step of its own;
  - a `Step` of `done: false` changes alone a gesture of its source;
  - one source per gesture, a change of another source or note on its tool ending it or not taking it in;
  - `GoTo` rendering and saving, Undo and Redo taking it back and putting it back, Undo after it and an edit bringing the dropped steps back, Original, and the end where it is changing nothing;
  - `GoTo` with an unknown step refused;
  - `Undo`, `Redo`, `GoTo` and `Step` refused while not live and view-only.
- **The app:** the tone equalizer's release of several bands and its reset of the nine, by a double-click and by Shift+Delete, each one `Change::Step` (`tool_panel/curves/tests.rs`), which `app/edit.rs`'s `sent` turns into one `Step { source: You }`, each change shown as it would be alone, the save state waiting for it as a completed change, but not for a `Step` of a gesture's changes alone, as the engine says (`changes_of_several_commands_are_sent_as_one_step`).

**Built with 9.3:**

- **The log** (`history/tests.rs`): a merged change taking the place of the last applied step's entry, keeping its id, its clock the merge's.
- **The session's history** (`session/history/tests.rs`):
  - the random sequences with each change writing a target at a random time and frames published, some merging, each merge adding no record, the fold always the edit and Undo and Redo each other's inverse;
  - a merge by the two times and a split at each boundary, the 10 s counted from the step's first write however many changes merged since and the 2 s from the first frame including the last;
  - one Undo taking back a merged step whole;
  - no merge across another control, a preset row, another source, a note, several targets or none, a command between, or Undo and Redo, and a step of Style, Assistant or with a note merged into by none;
  - a cancelled gesture forgotten.
- **The session** (`session/tests/history.rs`), on injected command and frame times:
  - a control's quick repeats:
    - one step keeping its id, described from before the first to after the last;
    - split at 10 s from its first and at 2 s from the frame of the last;
    - a reset of the control merging too;
    - one Undo taking back each merged step whole;
  - no merge across another control, a refused command, a `Step` refused as `DefaultSource` or `EmptyStep`, a keep, a note, another source or a `Step` of several commands, Auto's repeats merging and a preset row's too;
  - a change that changes nothing, a gesture's on another control or a `Set`'s, counting as none, the next change still merging.

**Built with 9.4:**

- **The mirror** (`mirror/tests.rs`): `the_mirror_keeps_the_photo_s_latest_history`, the latest by its `through`, one with the same `through` replacing it, none before a photo or once it closes or fails, the photo left's while another opens until that one's metadata, an earlier open's dropped.
- **The words** (`history/tests.rs`): a step named by its tool's title, its note, `Go to Step`, and nothing it cannot name, in en-GB, uk and pl.
- **The actions** (`actions/registry/tests.rs`, `actions/dispatch/tests.rs`): Undo and Redo enabled from each side of the history or a focused text field, resting under a modal dialog and in a dialog's own window; the keys a text field is handed.
- **The menus** (`menus/bar/tests.rs`):
  - the items' words naming the step, Undo alone with nothing to name and while a text field has the focus, the Mac's words the same, and enabled from the history;
  - the Mac's items keeping Cmd+Z and Shift+Cmd+Z while a text field has the focus, and holding none while a dialog's own window has it.
- **The app** (`tests/undo_redo.rs`):
  - Cmd+Z and Shift+Cmd+Z on the Mac, Ctrl+Z, Shift+Ctrl+Z and Ctrl+Y on Windows, and the Toolbar's Undo, sending `Undo` and `Redo` once there is a step, a held key repeating, nothing without one;
  - the menu button's Edit naming the steps and sending the commands, Redo showing Ctrl+Y on Windows and Ctrl+Shift+Z on Linux;
  - a text field's own undo by its keys and from the menus, Edit › Undo from the menu button's menu opened by F10 among them, the photo's history sent nothing.

**Built with 8.2:**

- **The clock** (`clock/tests.rs`):
  - a clock read within 5 minutes past the wall clock honoured, the next clock after it, at the bound too;
  - another machine's past the bound, an hour ahead or dated 9999, ignored, the next clock the wall clock's again;
  - this machine's own clock honoured after its wall clock is set back an hour, the next clock after its own step;
  - observing never moving the clock back.
- **The text layer** (`sidecar/tests.rs`):
  - version 2 read back as written, a note in words, a message with its arguments in their struct after the batch, a batch and a step's entries in its order among it;
  - the clock vector written in the order of its machines;
  - an empty file and a copy at Original;
  - version 1 read as a step of each tool, tools first and each in id order, in a batch, the same ids on every read and others for other bytes, written as version 2;
  - version 1 and 0 holding nothing read as a copy with no step;
  - a version above 2 read as version 2 lays it out and named newer;
  - a step's clock that cannot be read keeping the step with no clock, a vector's left out, each a problem;
  - a note beside a message, arguments without a message, and note arguments of another namespace, not text or not in a struct, and a note or message that is no plain text, problems;
  - a step written with no clock reading back the same;
  - a file read with its modified time;
  - the fingerprint, the size and the hash of a file's first and last 64 KiB, its middle unread.
- **The XMP layer** (`xmp/tests.rs`): an empty array closed at once.
- **The fixture** (`tests/sidecar_fixtures.rs`): written back byte for byte, read by ExifTool and exiv2 where installed, an argument named `id` kept apart from the step's; a copy at Original read by ExifTool with no text in its empty arrays.

**Built with one tool a step:**

- **The log** (`history/tests.rs`):
  - a change a step of each tool and operation in the order written, those no command named after them, and a `Reset` one step in its place holding what no later command wrote (`a_change_is_a_step_of_each_tool_in_the_order_written_and_reset_one`);
  - the fallback's bounds over a batch, from its end and from inside it, and the fold inside it (`the_fallback_moves_over_a_whole_batch`);
  - a merge into a step of one tool only, none into another tool's or a batch's;
  - version 1 read as a step of each tool sharing a batch, the same ids on every read;
  - a batch's steps and a Reset's described.
- **The session's history** (`session/history/tests.rs`):
  - the random sequences with changes not yet a step going on over several rounds, so some touch several tools:
    - each change's fold, up to its last step, is the edit it left;
    - a step inside a batch changes only the batch's tools up to it;
    - Undo takes back batches whole and `GoTo` lands inside them;
  - a change of two tools two steps in one batch, in the order written, of its source and note, which one Undo takes back and one Redo puts back, and the fallback moving over both;
  - a batch's step merged into by none;
  - `GoTo` inside a batch, Undo and Redo of it, the fallback over the part applied and the rest, and an edit there dropping the rest, which Undo brings back.
- **The session** (`session/tests/history.rs`):
  - a `Step` writing two tools two steps in one batch, `undo` and `redo` naming both, one Undo taking both back, `held` then holding them as they stood and empty again after Redo, and, after reopening, the fallback both;
  - a command of a `Step` that changes nothing ordering none of its steps;
  - Reset one step in no batch.
- **The app** (`history/tests.rs`): a batch named by its note, else its first step's tool and how many more, the part `GoTo` left of one alike, in en-GB, uk and pl.
- **The app** (`history/tests.rs`): Redo naming the steps it puts back from `held`, a step by its tool, a batch by its note and on several photos with how many, and nothing for steps neither in the log nor held (`redo_names_the_steps_it_puts_back_from_outside_the_log`).

**Built with 9.5:**

- **The text layer** (`sidecar/tests.rs`):
  - each a problem, kept as written and written back the same:
    - a step's id or batch that is not 16 hex digits;
    - a source none of the five;
    - an end that names no step, which takes every step as applied;
  - a copy edited where a last entry up to the end is not empty, at Original and with its last entries empty not.
- **The index** (`tests/index.rs`): a version 2 sidecar edited by its log up to the end, not at Original or where its last entries are empty.
- **The engine's sidecar** (`sidecar/tests.rs`):
  - a log written as version 2 reading back as it was, ids, clocks, sources, notes, batch, Reset, end and clock vector, and written back byte for byte;
  - another virtual copy kept as read;
  - a newer file version for viewing only;
  - each kind of `Problem` opening the edit for viewing only as `Reason::Unreadable`, a match over every kind (`testing::problem_kind`, which the session's tests share), so a new one fails to compile until it has its case;
  - a newer tool version in an old step making the edit view-only, an older one migrated entry by entry, and a step whose only entry is left out going with its place in the end;
  - a version 1 file written back as version 2, the same log;
  - **the crash test**, a child process writing two 1,000-step logs over the sidecar in turn through the safe write, killed 24 times at different points, the file reading whole as one of the two after each kill;
  - the 1,000-step measurements (ignored).
- **The log** (`history/tests.rs`):
  - version 1 read as a step of each tool, through the sidecar;
  - a change added as a step of each, sharing a batch, a Reset's noted;
  - the clock vector keeping each machine's latest, and the latest clock read ignoring another machine's far past the wall clock;
  - a change not yet a step moved onto another log's edit.
- **The session** (`session/tests/history.rs`):
  - reopened, every step shown, those after the end too, and Undo and Redo going on through their fallback, each move saved;
  - each step and each move advancing the clock vector;
  - a version 1 file written as version 2 at the next change;
  - a newer file taken in, the session's step laid on it, `Values`, `History` and a frame sent and the joined log written, Undo then moving the end;
  - another program's step on this machine, sharing its machine id, taken in rather than written over;
  - another program's write during a drag found by the cancel's held write, and kept;
  - a file holding nothing newer written over;
  - a newer file found as the photo closes taken in;
  - a newer build's file found before a write making the photo view-only, `Opened` again and `NotSaved` sent, no write handed over before it written;
  - an unreadable newer file:
    - answered at each write it drops, and never written over;
    - taken in once it reads, its steps reaching it as the photo closes;
    - the close telling it while it does not read, after a report while editing too;
  - an Undo over a step another program dropped, and an Undo then an edit over another program's step, each `MoveNotKept`, and one the other program made too kept. Cases that tell nothing: both sides' Undo of one step, and a quick repeat merged after another program's write;
  - two Undos and two Redos through an out-of-range step, each clamped, no clamp a step;
  - a rating added by hand kept at the next save;
  - an Undo not yet saved staying undone over another program's step, the move made again getting a clock past that program's;
  - a `GoTo` over another program's Redo `MoveNotKept`, and a change dropping a step another program redid telling nothing;
  - each kind of `Problem` opening the photo for viewing only, its history sent, every change refused and nothing written.
- **The writer** (`session/writer/tests.rs`): a write handed over before a newer file was taken dropped; a held write finding another program's file, which stays the file to compare with.
- **A pick** (`session/tests/pickers.rs`): one that ends a slider's gesture on another tool making it a step of source You first.
- **The CLI** (`crates/cli/src/edit/tests.rs`): `edit` writing version 2, each run a step of each tool and operation in the order of its flags on the command line, sharing a batch, `--clear` one Reset first.
- **The text layer** (`sidecar/tests.rs`):
  - other tools' properties kept and written back, byte for byte from then on;
  - an unknown field of Apertrust's own at the top, in a copy or a step, and another tool's in a step, a problem;
  - in an entry, a field of Apertrust's own it does not write, another namespace's, and an item that is no entry, each a problem.
- **The mirror** (`mirror/tests.rs`):
  - an edit not saved over another program's file:
    - a failed write, no longer awaited;
    - a write sent after it answered by the next, not the Viewer's;
    - the same after `Opened` again for viewing only;
    - and the photo left's as it closes;
  - the caption's words for a field that can't be kept.
- **The CLI** (`crates/cli/src/sidecar_edit/tests.rs`): `edit` writing only over the file it read, one of the same size with its time set back found changed by its bytes, and none over a file that appeared and cannot be read.
- **After review** (`sidecar/tests.rs`, `session/tests/history.rs`, `session/tests/pickers.rs`, the app's `tests/editing.rs`):
  - a duplicate step, a step's clock past the vector and `entries` that is no `rdf:Seq`, each a problem;
  - another program's change to another copy kept;
  - a Redo of a step another program dropped told;
  - steps laid advancing the vector;
  - a file another program keeps changing as the photo closes told, a test-only hook rewriting it as each newer file is taken, so the outcome never hangs on timing;
  - a settled pick sending `History` after its values;
  - the Viewer's words a status screen readers hear.
- **The app** (`tests/opening.rs`): the caption's words for an edit whose history cannot be read, in en-GB, uk and pl.

**Built with 9.6:**

- **The log** (`history/tests.rs`): a tool and an operation this build does not know described by their stored names, with no control.
- **The words** (`apertrust-ui`'s `i18n`): a date and time in British and American English, Ukrainian and Polish.
- **The section** (`sections.rs` in `apertrust-ui`'s tests): a utility's reset before its options, reporting `Reset` and drawn disabled while it cannot run.
- **The History tab** (the app's `history/tests.rs`):
  - the lines, steps newest first, then Original, the end chosen mid-list and at 0, the later steps greyed;
  - a step with a note named by its tool, the note in its tooltip;
  - the tooltips, a row a control and a heading a tool for Reset's, who and when apart, a default step's who and when alone, and what screen readers hear of them in en-GB, en-US, uk and pl;
  - values as their rows write them, a kept or released control, an unowned parameter and a newer build's tool;
  - a click going to a step, and on Original to Original, none on the end, on Original at end 0 or on a photo that takes no edit;
  - Shift-click on a step opening its tool, Shift read from the click's own event;
  - at end 0 every step greyed and Original chosen;
  - Reset in the header;
  - ↑, ↓ and Enter;
  - the list, its items' names, descriptions and the end selected for screen readers;
  - Original alone and disabled with no history;
  - the lines worded once for each history and language;
  - and three snapshots, `history-tab-dark` and `history-tab-light`, the end mid-list with the undone mark and a step's tooltip shown, and `history-tab-older`, the end at the first step, four undone over it.
- **The app** (`tests/history_tab.rs`, `tests/tools_panel.rs`, `tests/keys.rs`):
  - the History tab showing the section from the mirror, with no Scopes:
    - kept and opened by its id;
    - chosen by a click on it and from »;
    - its action `panel-tab-7` having no default key, Ctrl+6 refused as scale-down's and another key given it in settings choosing it;
    - a click on it showing the section;
  - a tool a line opens shown in its tab, open, and none for a tool no tab lists.

**Built with the History lines:**

- **The History tab** (the app's `history/tests.rs`):
  - what each line says changed:
    - a number's label and ↑ or ↓, the arrow alone where the control is the tool's own and none where it did not move;
    - another control's label, a curve's and a choice's;
    - several, how many, in en-GB, uk and pl;
    - nothing for Reset, a default step or a newer build's tool;
    - screen readers hearing the values before and after in the step's name;
  - the tag only for Auto, Style and Assistant;
  - the rail's nodes and lines, the end's, Reset's glyph, and the undone steps' hollow dots and dashed rail;
  - the undone mark under the last undone step:
    - its words in en-GB, uk and pl, Ukrainian's pronoun following the number itself;
    - to screen readers a note with no arrow or dot;
  - what a line shows in a given room, cut with …, never a lone … (`a_line_is_cut_at_its_end_and_never_to_a_lone_ellipsis`);
  - the section at 240 points, a line's change and the mark cut, a tag kept, the mark's whole words in its tooltip, and its snapshot, `history-tab-narrow`;
  - the numbers centred in their column, the same width at 9, 99 and 150 steps, wider at 12,345, the names after the widest (`the_numbers_are_centred_in_a_column_as_wide_as_the_widest`).
- **The design system** (`apertrust-ui`'s gallery): `Rail`'s nodes and lines, a row each, in every theme's gallery snapshot.

**Built with the History groups:**

- **The History tab** (the app's `history/tests.rs`):
  - a batch one closed group, named by its note or how many tools in en-GB, uk and pl, its range, its tools, its source and its tooltip, its steps inside it a level down with no tag (`a_batch_is_one_closed_group_of_its_steps`);
  - a click on its line going to its last step and on its chevron opening it, ← from a step inside to its line and ← there closing it, the closed line chosen at its last step (`a_group_opens_on_its_chevron_and_a_click_goes_to_its_last_step`);
  - the end landing inside opening it, closed again by the person until the end moves (`a_group_opens_itself_when_the_end_lands_inside_it`);
  - the default steps one closed group, Defaults, numbered 1 to n, a click on it going to its last step, on one inside it to that step (`a_click_on_the_defaults_goes_to_their_last_step`);
  - the day headings, Today, Yesterday with its date, a date, a date of another year, in en-GB, uk and pl, none for a step whose time is unknown, and to screen readers a heading (`a_heading_names_each_day_the_edit_was_worked_on`);
  - Home, End, → and ← and Shift+Enter, the arrows never leaving the list, and the keys with nothing to do keeping the focus (`the_arrows_with_nothing_to_do_keep_the_focus`);
  - a closed group holding the end chosen, its square the end's, the undone mark under it, a click on it still going to its last step;
  - screen readers' Expand and Collapse opening and closing a group, their Click going to its last step (`screen_readers_open_and_close_a_group_by_its_own_actions`);
  - the tree, its items' levels from 0 and expanded states, each line's place among its level's and its group's (`each_line_says_where_it_is_among_its_level_s`);
  - steps of unknown time under a day's steps headed No date;
  - a batch's range, 101–104, widening the numbers' column;
  - the rail through the headings, the gap and the mark;
  - the lines worded again on another day;
  - the header staying put over a 30-step history scrolled to its end (`the_header_stays_at_the_top_as_a_long_history_scrolls`);
  - and four snapshots: `history-tab-group` and `history-tab-group-open`, a style's batch closed and open under Today's heading and over Yesterday's, `history-tab-defaults`, the default steps open with the end on the fourth, and `history-tab-scrolled`, a long history scrolled with the header stuck.
- **The section** (`sections.rs` in `apertrust-ui`'s tests): a header drawn apart laying its body out as any section's, and staying over it as it scrolls (`a_header_drawn_apart_stays_over_its_body_as_it_scrolls`).
- **The words** (`apertrust-ui`'s `i18n`): a day, its month and day, its year where it is another's, in British and American English, Ukrainian and Polish, and the local calendar's day of a time.
- **The theme** (`apertrust-ui`'s `theme`): `list_chosen` apart from `hover`, `panel` and `sunken` by 1.08:1 in every theme, `text` on `list_chosen` at 4.5:1.

**Built with the default steps:**

- **The log** (`history/tests.rs`):
  - a new photo's log given a default step of each of darktable's default modules, and of no other tool, in darktable's history order, source Default, each empty, folding to the untouched photo;
  - a log that has steps, and one read from version 1, given none (`a_later_build_s_new_default_tool_adds_no_step`):
    - a later build's new tool on by default running at its defaults with no step;
    - Dynamic Range, which every log holding default steps holds a default step of, left not applied by a change at Original that drops it;
  - the end at each default step leaving not applied exactly the later tools darktable has off by default;
  - a change with the end among them (`a_change_within_the_default_steps_drops_the_later_ones`):
    - keeping below it only the later steps of tools on by default with no step up to the end;
    - Exposure's and Dynamic Range's default steps dropped and those tools then not applied.
- **The session** (`session/tests/history.rs`):
  - White Balance, Exposure and Colour Calibration as default steps:
    - `GoTo` each planning the first k, the later ones of Exposure and Colour Calibration left out of the plan and reported off, White Balance always planned;
    - Original rendering as White Balance's step, nothing written;
  - Undo taking each `GoTo` back, then stopping above the default steps;
  - an edit of Exposure at Original keeping White Balance's default step below it and dropping Exposure's and Colour Calibration's, Colour Calibration then not applied, its Undo back to Original bringing them back and its Redo dropping them again (`go_to_a_default_step_renders_the_first_k_and_undo_stops_above_them`);
  - Reset at Original one step applying every tool, Exposure's reset there one step applying Exposure alone, White Balance's none (`a_reset_among_the_default_steps_is_one_step_applying_its_tools`);
  - a tool's picker turned on at Original applying its tool alone, its operation planned;
  - the thumbnail's plan and the live export's edit at Original the file's, every tool applied;
  - a view-only file holding nothing opening with no step.
- **The session's history** (`session/history/tests.rs`): the random sequences, a third of them from a new photo with three default steps. `GoTo` lands among them and Undo's fallback stops above them, and the tools not applied follow the edit as the session keeps them.
- **The session**, with the log saved:
  - the default steps saved with the first change and read again (`the_default_steps_are_saved_with_the_first_change_and_read_again`):
    - written with the first change and not before, a move among them saved once they are in the file;
    - the file read folding the tools not applied from its end as the session and the live export do;
    - reopening listing the same steps, numbered as they were, the fallback stopping above them, the file reading with no `Problem`;
  - a newer file another program wrote meanwhile taken in with no default step laid on it (`a_newer_file_taken_in_gets_no_default_step_never_written`);
  - a view-only file holding nothing opening with no step.
- **The History tab** (the app's `history/tests.rs`):
  - the default steps one closed group, Defaults (`the_default_steps_are_the_defaults_group_numbered_from_1`):
    - its range 1–10 and how many tools;
    - its steps numbered with no tag, each opening its tool;
    - the photo's own steps numbered after them;
    - greyed at end 0, holding the end inside it;
  - the keys and screen readers on it;
  - Reset available while a default tool is not applied (`reset_is_available_while_a_default_tool_is_not_applied`, in `mirror/tests.rs`).

**Built with 9.7:**

- **The session** (`session/tests/history.rs`):
  - `Hide` (`the_eye_hides_a_tool_from_the_view_alone`):
    - hiding a switched tool, its operation out of the live plan, and one every photo runs, at its defaults with its operation planned, its controls and `edited` the edit's;
    - `Values` then `Frame` and no `History`;
    - the frame the untouched photo's with both hidden;
    - the file, the log, the live export's edit and the thumbnail's plan unchanged;
    - hiding what is hidden reporting nothing, and shown again the edit's frame;
  - `Hide` on an untouched tool every photo runs changing nothing (`the_eye_on_an_untouched_tool_every_photo_runs_changes_nothing`);
  - a gesture under way left one step, taken while opening, the first live frame showing it, and on a photo open for viewing only, writing nothing, and a tool the session lacks refused (`the_eye_leaves_a_gesture_under_way_and_is_taken_view_only_and_opening`);
  - what it hides gone as the photo closes and as another opens (`what_the_eye_hides_ends_as_the_photo_closes_or_another_opens`);
  - a default tool the end leaves not applied staying out of the plan when hidden (`a_tool_the_end_leaves_not_applied_stays_out_when_hidden`);
  - and in `session/tests/pickers.rs` (`a_tool_picker_applies_no_reading_while_a_tool_is_hidden`):
    - a tool's picker on left on by a `Hide`, a move meanwhile applying nothing and writing nothing to the edit or its file;
    - `On` for a tool's picker refused, `Hidden`, the next reading applied once shown;
    - the Colour picker's turning on while hidden.

**Built with 9.8's engine half:**

- **The log** (`history/tests.rs`):
  - Compress keeping each tool's last entry as it was, with its note and batch, dropping empty ones, Reset's and every step after the end, nothing at end 0, and rendering the same (`compress_keeps_each_tool_s_last_entry_drops_empty_ones_and_every_step_after_the_end`);
  - a default step kept where it is its tool's last, dropped where a later step of its tool follows (`compress_keeps_a_default_step_where_it_is_its_tool_s_last`), and the last step of a tool darktable's workflow applies kept though empty (`compress_keeps_the_last_step_of_a_tool_the_workflow_applies`);
  - Compress and Truncate at every end past Original, among the default steps too (`compress_and_truncate_leave_the_photo_as_it_shows_at_the_end`):
    - folding as before at the end and at Original;
    - every step after the end dropped, the default ones among them;
    - dropping every step at end 0;
  - Truncate dropping the steps after the end alone, at end 0 all of them (`truncate_drops_the_steps_after_the_end_alone`);
  - an edit started afresh a new photo's default steps then a step of each tool and operation it holds, sharing a batch, noted `history-discard`, Original untouched, a tool not applied keeping its default step after the end (`an_edit_started_afresh_is_the_default_steps_and_a_step_of_each_tool_it_holds`);
  - a change with the end among the default steps (`a_change_within_the_default_steps_drops_the_later_ones`):
    - dropping the later ones but those of tools darktable has on by default with no step up to the end, a default one or the person's, moved below it;
    - Exposure's and Dynamic Range's dropped and their tools then not applied;
    - a change of Exposure at Original applying it alone.
- **The session's history** (`session/history/tests.rs`):
  - over 60 random histories of eight rewrites each:
    - Compress and Truncate leaving what the photo shows at the end and at Original as it was at every end past Original, among the default steps too;
    - the default steps whole;
  - at end 0 and Discard History the default steps given again;
  - `undo` and `redo` naming them, Undo putting the log back exactly and Redo making it again (`compress_truncate_and_discard_are_undone_and_redone_whole`).
- **The session** (`session/tests/history.rs`):
  - Compress keeping each tool's last step (`compress_keeps_each_tool_s_last_step_and_undo_brings_the_log_back`):
    - nothing rendered, Undo bringing back the steps and the end, Redo compressing again;
    - each file read back through the sidecar matching the log and its clock vector advanced;
    - a log compressed already changing nothing;
  - Truncate, its Undo and Redo, and at Original every step (`truncate_drops_the_steps_after_the_end_and_undo_brings_them_back`);
  - Compress right after Reset leaving an empty history (`compress_right_after_reset_leaves_an_empty_history`);
  - Discard History giving the default steps again, the file holding no step, Undo restoring the log and the frame, Redo, reopening given the default steps, and nothing on a photo of default steps never written (`discard_history_gives_the_default_steps_again_and_undo_restores_the_log`);
  - Discard History on an edit whose history cannot be read (`discard_history_starts_an_unreadable_history_afresh`):
    - writing a fresh log of a step of each tool, `Opened` again before its values, editable, the file reading with no problem;
    - refused on a newer build's edit, nothing written;
  - a Compress not yet saved over another program's step not kept and told (`a_compress_not_yet_saved_over_another_program_s_step_is_not_kept_and_told`), and one Undo took back telling nothing (`a_compress_undone_is_not_told_when_a_newer_file_is_taken_in`);
  - Compress and Truncate with the end among the default steps rendering nothing and leaving those tools not applied (`compress_and_truncate_among_the_default_steps_change_nothing_shown`);
  - Discard History on an unreadable history there keeping them not applied, nothing rendered (`discard_history_afresh_keeps_the_tools_not_applied`);
  - `Compress`, `Truncate` and `DiscardHistory` refused while not live and view-only.

**Built with 9.8's app half:**

- **The History tab** (the app's `history/tests.rs`):
  - the options offered only where `History` shows they can do something, Discard History alone on an unreadable edit (`the_options_offer_only_what_the_history_shows_they_can_do`);
  - Compress History, Truncate History, an item of its own, disabled where nothing is after the end, Create a Style…, enabled and running `create-style`, Discard History…, each running its registry action, and nothing from a disabled one (`the_options_compress_truncate_and_discard_each_an_item_of_its_own`);
  - the snapshot `history-tab-options`.
- **The alert** (`alerts/tests.rs`):
  - its words, roles and default in every language, no box under `--conf` nor on an unreadable edit, whose message names the edit's file, a yes alone sending it (`the_discard_question_is_a_destructive_yes_and_a_default_cancel_in_every_language`);
  - a ticked yes turning off its question alone (`only_a_yes_with_the_box_ticked_stops_the_overwrite_question`);
  - the snapshots `alert-discard` and `alert-discard-unreadable`.
- **The app** (`tests/export_alerts.rs`):
  - Discard History… asking first, a yes sending it, a no, a dismissal or a ticked no nothing, and a ticked yes sending it and turning the question off in the settings, the next sent at once (`discard_history_asks_first_and_don_t_ask_again_sends_it_from_then_on`);
  - a yes dropped where another photo or none is open by then, and asked again where the history became unreadable (`a_yes_to_discard_history_reaches_only_the_photo_it_was_asked_for`);
  - a step's Compress up to Here asking first where steps follow it, Cancel and a dismissal leaving the log, a yes sending `Compress` up to the step, the last step running it at once, and the question asked again where steps were added meanwhile (`a_step_s_compress_up_to_here_asks_first_where_steps_follow_it`), resting on a step with steps after it where no alert can be shown (`where_no_alert_can_be_shown_compress_up_to_here_rests_but_on_the_last_step`);
  - Compress History asking first with the end in the middle and at Original, naming the steps it removes, Cancel and a dismissal leaving the log, a yes sending `Compress`, and sending it at once with the end at the last step (`compress_history_asks_first_with_the_end_in_the_middle_and_at_original`, `compress_history_runs_at_once_with_the_end_at_the_last_step`), and, where no alert can be shown, resting with its reason except at the last step (`where_no_alert_can_be_shown_compress_rests_but_at_the_last_step`);
  - the decision (`alerts/tests.rs`, `compress_history_asks_sends_or_does_nothing_by_the_photo_what_it_drops_and_the_platform`) and its question in every language and plural form (`the_compress_question_names_the_steps_it_removes_in_every_language`);
  - the decision by photo, setting and platform (`alerts/tests.rs`, `discard_history_asks_sends_or_does_nothing_by_the_photo_the_setting_and_the_platform`);
  - Edit's item disabled with its reason where no alert can be shown (`menus/bar/tests.rs`);
  - Edit › Discard History… enabled from the actions' `State::can` and resting under a modal dialog (`menus/bar/tests.rs`);
  - the picker's warnings taken away by the three (`pickers/tests.rs`);
  - the setting in the every-key file (`settings/tests.rs`).
- **The design system** (`apertrust-ui`):
  - a pull-down item's alternate, shown in its place while Option (Alt) is held, the focus staying on its line and the level as wide as either, chosen by a click or Enter with it held (`tests/menu.rs`, `option_shows_an_item_s_alternate_in_its_place_and_chooses_it`);
  - on the Mac, AppKit's alternate item, a hand check.

**Built with 9.9:**

- **The log** (`history/tests.rs`):
  - where the fallback moves the end from each end, Undo over a batch whole and never over a default step, Redo over a batch whole (`the_fallback_s_ends_stop_above_the_default_steps`);
  - and above a default step after the person's, one an edit started afresh left after the end once Redo applies it, and after an edit there, which drops the later ones (`undo_s_fallback_stops_above_a_default_step_after_the_person_s`).
- **The CLI** (`crates/cli/src/history/tests.rs`):
  - `edit` giving a photo with no history its default steps first (`edit_gives_a_photo_with_no_history_its_default_steps_first`):
    - before its first change, at a clock before the change's;
    - Original leaving out the tools darktable's workflow applies;
    - a later change adding none;
    - a note with nothing to change writing nothing;
  - `--clear` at Original a Reset step applying the tools not applied (`clear_at_original_applies_the_tools_not_applied`);
  - on a fixture of three changes by `edit`, each move:
    - `--undo` twice, the second over a batch;
    - `--redo`, `--go-to`, `--truncate`;
    - `--undo` stopping above the default steps;
    - `--compress` among them and `--discard`;
    - read back through the engine's `sidecar` equal to the engine's log functions' log, and through `sidecar::Edits` with the same steps by id and end, the copy's clock vector advanced;
  - a move that changes nothing writing nothing (`each_move_writes_what_the_engine_s_log_functions_make`);
  - every move refused on a newer Apertrust's edit, all but `--discard` on one with a `sidecar::Problem`, `--discard` starting it afresh as `Log::afresh` does, and a step the log lacks refused, each file left as it was (`refused_moves_leave_the_file_as_it_is`);
  - `--undo` refused above a default step an edit started afresh left after the end once `--redo` applies it, listed ` · default` (`undo_stops_above_a_default_step_redo_applied`);
  - a file another program wrote between the read and the write refused, not written over (`a_file_changed_after_it_was_read_is_not_written_over`);
  - `--note` on each step of its change, as written, and listed (`edit_s_note_is_stored_as_written_and_listed`);
  - the listing's text for a small history, the end, the undone mark, a batch, the default steps, a step of unknown time and Original (`the_listing_says_what_each_step_changed_newest_first`). The binary's exit statuses, 0, 1 for a step the log lacks and 2 for two moves or an empty note, and `edit` saying a note it did not use (`tests/history.rs`).

**Built with a step's menu (decision 91):**

- **The session's history** (`session/history/tests.rs`): in the random histories, half of Compress's and Truncate's naming a random step (`compress_truncate_and_discard_are_undone_and_redone_whole`):
  - each making the log `Log::compressed` and `truncated` make with the end just after it;
  - the photo showing that step;
  - one Undo putting back the log and its end.
- **The session** (`session/tests/history.rs`):
  - Compress and Truncate at a step, the end just after it and the log rewritten there, saved, one Undo bringing back every step and the end, Redo doing it again (`compress_and_truncate_at_a_step_are_one_move_that_one_undo_takes_back`);
  - at a step not in the log refused, `UnknownStep`, the log, its end and the edit as they were and nothing written (`compress_and_truncate_at_an_unknown_step_are_refused`).
- **The History tab** (the app's `history/tests.rs`): what a step's menu's items can do on a step (`a_step_s_menu_offers_what_its_step_can_do`):
  - Go to Step anywhere but the end;
  - Truncate after Here with a step after it, a default step alone among them;
  - nothing on a step gone.
- **The menus** (`menus/context/tests.rs`): the step's menu (`a_step_s_menu_holds_its_four_items_enabled_from_the_step`):
  - named by its number;
  - Go to Step and Show Tool, a line, Compress up to Here and Truncate after Here;
  - each with its tip and no key, enabled from the step and the photo;
  - none with no step.
- **The app** (`tests/history_tab.rs`):
  - a right-click on a step opening its menu and going nowhere, each item sending one command with the step, Show Tool revealing the step's tool and sending nothing (`a_step_s_menu_sends_its_command_with_the_step`);
  - Shift+F10 and the Menu key opening a focused step's menu (`the_keys_open_a_focused_step_s_menu`);
  - on a photo open for viewing only and on one not yet live, every item but Show Tool disabled with its tip (`a_step_s_menu_rests_where_the_photo_takes_no_edit`);
  - no menu on the Defaults' line or Original (`a_group_s_line_and_original_open_no_menu`);
  - Go to Step on a step the history has lost meanwhile sending nothing (`a_step_s_menu_on_a_step_gone_sends_nothing`);
  - and the menu closing, nothing sent, as another photo opens (`a_step_s_menu_closes_as_another_photo_opens`).

**Built with 115.1 (decision 115):**

- **The session** (`session/tests/history.rs`):
  - a tool turned off one step of its tool, described on → off, one so already none;
  - toggles in a row a merge window apart one step, and one ending where it began dropped with its undo record, Undo then taking back the change before it (`toggles_in_a_row_are_one_step_and_none_where_they_end_where_they_began`);
  - no merge with a control's change either way, nor across a rating, a refused command, a note or an Assistant's step (`toggles_never_merge_with_a_control_s_change_nor_across_a_command_between`);
  - off and on after `GoTo` an earlier step two steps, Undo bringing the dropped step back (`toggles_after_a_click_on_an_earlier_step_stay_two_steps`);
  - a tool turned off saved with `apertrust:enabled="false"` and its values, reopened so (`a_tool_turned_off_is_saved_off_with_its_values`).

**Built with 115.3's rocker (decision 115):**

- **The History tab** (the app's `history/tests.rs`):
  - no rocker at rest;
  - under the pointer the header's rocker, named and described as it is, pressed while its tool is on;
  - a click turning the tool off, then on, going to no step;
  - shown with the line's focus, taking it with Tab, and Space and Enter there toggling it;
  - on a photo that takes no edits drawn disabled with its state, taking no click;
  - none at rest while the tool is off either (`the_rocker_toggles_its_switched_tool`);
  - Exposure, on by default, the same, and none at Original, every step after the end (`the_rocker_toggles_a_tool_on_by_default`);
  - none on a step after the end, one on the end's step and before it (`the_rocker_is_on_a_step_up_to_the_end_alone`);
  - a tool's lines struck through while it is off, and only its own, not another tool's nor Reset's, their descriptions saying "Not applied" first (`a_tool_s_lines_are_struck_through_while_it_is_off`);
  - a press on a rocker not yet drawn, the pointer arriving and pressing in one frame, toggling the tool on its release and going to no step (`a_press_on_a_rocker_not_yet_drawn_toggles_its_tool`);
  - a tap on a rocker, the pointer arriving, pressing and letting go in one frame, the same (`a_tap_on_a_rocker_toggles_its_tool`);
  - a Control-click on the Mac and a right-click on the rocker opening the step's menu and toggling nothing (`a_context_click_on_the_rocker_opens_the_step_s_menu_and_never_toggles`);
  - a step turning its tool on or off with a row of its own in its tooltip, Off → On and On → Off, none where the state stayed nor on a control's step (`a_step_turning_its_tool_on_or_off_has_a_row_of_its_own`). The row is also in a batch's tooltip under its tool's heading (`a_batch_s_tooltip_has_the_on_off_row_of_a_tool_it_turns_on`);
  - a press on the rocker's place on a step after the end, where none is offered, toggling nothing when the end moves past it before the release (`a_press_where_no_rocker_is_offered_toggles_nothing_when_the_end_moves`);
  - one on a step of a switched tool and of one on by default, none on a step of an always-on tool, a default step among them, on Reset's line, a group's, the Defaults' or Original (`the_rocker_is_on_a_step_of_a_tool_not_always_on_alone`);
  - the snapshots `history-tab-rocker`, the pointer on Grain's rocker, lit, and `history-tab-rocker-off`, Grain off, its rocker Off and its name struck through;
  - the others with the rocker's room and the rocker under the pointer.
- **The app** (`tests/history_tab.rs`):
  - the History tab's rocker asking for the header rocker's change, `Change::Enable`, sent as `Enable`, shown at once and said politely, and never `Hide`;
  - on a photo open for viewing only its state shown and nothing asked (`the_history_rocker_turns_its_tool_on_and_off_as_the_header_s_does`);
  - Exposure turned off as the session reports it, its rocker showing it off and asking for the change turning it on (`the_history_rocker_turns_a_tool_on_by_default_that_is_off_on`).

**Planned, with each part:**

- **The sidecar:** the 1,000-step measurements over SMB to the NAS.

### The plan

The library's step 9 ([roadmap.md](roadmap.md#the-librarys-steps)), one pull request each, each reviewed before the next. **Switched tools (decision 32) come first, as a prerequisite:** history relies on them throughout, for a reset step's `off`, an entry's `enabled`, Reset turning tools off and `Hide`'s reset state. Step 8's two parts come with them where history needs them. 9.1 to 9.4 change nothing in the file.

| # | Delivers | Touches | Out of scope |
| --- | --- | --- | --- |
| 8.1 | Built: the hybrid logical clock and the machine id in `apertrust-library`'s `clock`, the system's machine id read through `machine-uid` with no `unsafe` of Apertrust's | library | version 2 |
| 9.1 | Built: the log in the session's memory: `history`'s `Log` and `Step`, each completed change a step of each tool it touched, several in a batch, `Reset` one step with its note, a pending `Set` made a step, `Undo` and `Redo` with the undo records, `Event::History`, its build time and JSON size measured at 200 and 1,000 steps on the M4 against their budgets; the file still version 1, the edit at the end | engine | `GoTo`, `Step`, merging, the app, the file |
| 9.2 | Built: `GoTo` and `Step`, with `InStep`, applied in place all or none, the gesture taken in when of its source and note; the app sending the tone equalizer's release and nine-band reset as one `Step { source: You }` | engine, app's tone equalizer | other app work |
| 9.3 | Built: merging consecutive changes by target, darktable's 10 s and 2 s, timed from each command's sending and each frame's publication, both injected in tests; a merged change adding no undo record | engine | anything else |
| 9.4 | Built: Edit › Undo and Redo and their keys enabled, naming what they would do, from the mirror; a focused text field keeping its own undo | app | the History tab |
| 8.2 | Built: the clocks' drift bound, `Clock::observe` ignoring another machine's clock read more than 5 minutes past the wall clock (decision 47); version 2's text layer, `sidecar::Edits`: the photo's identity with its fingerprint, `apertrust:copies` with its virtual copies, each its id, number, name, clock vector, log and end, each time an XMP Date; version 1 read as a step of each tool, sharing a batch, or as none, end empty, for a file holding nothing; a fixture with a history in `tests/fixtures/xmp` that ExifTool and exiv2 read without error | library | the engine writing version 2 (9.5), virtual copies' commands (step 11), comparing copies (step 10) |
| 9.5 | Built: history saved: the engine reads and writes the log in version 2, through `Edits`, with its end and the copy's clock vector, which each step and each move advances; `Edits::parse` the one conversion of version 1 to steps, `Log::read` retired; `VERSION` retired for `COPIES_VERSION`, 2, so `Newer::Version`'s message names the version it compares against; an edit with a `Problem` opened view-only, `ViewOnly` gaining a reason, `Reason::Unreadable` beside `Reason::Newer`, with its own caption in the app, "Some of this edit’s history can’t be read"; a step's id, batch, source and the copy's end checked as problems; Undo after reopening; the newer file taken in before a write; the index reading version 2; `apertrust-cli edit` adding a step of each tool; the crash test; view-only over every entry; the 1,000-step measurements on the M4's SSD; the default steps written with the first change, none on open, none added to a log with steps | engine, library, cli, app's caption | the History tab, `edit --note`, the measurements over SMB |
| 9.6 | Built: the History tab: lines, numbers, tags, tooltips, a click going to a step, Shift-click opening tools, Reset in the header; `ToolChange::tool` widened to name a tool this build does not know; what each line says changed; a batch and the default steps as closed groups, day headings, a tree's keys, the header staying at the tab's top | engine, app | `Hide`, Compress and Truncate |
| 9.7 | Built: `Hide` and `ToolState::hidden`, the live frame showing a hidden tool as if reset, for H's planned peek, and the tab's rocker at a step's line's end, a toggle of the tool's on state sending `Enable` (decision 115, step 115.3) | engine, app | layers, hover preview |
| 9.8 | Built: the engine's half, `Compress`, `Truncate` and `DiscardHistory`, their undo records, `Move::Compress`, `Move::Truncate` and `Move::DiscardHistory`, a log left with no step given the default steps again, `DiscardHistory` allowed on an edit view-only because of a `sidecar::Problem`, writing a fresh log of the default steps and a step of each tool noted `history-discard`; and the app's, the History section's ⋯ with Compress History, Truncate History, an item of its own (decision 93), Create a Style…, which opens its dialog ([gui.md](gui.md#creating-a-style)), and Discard History…, also in Edit, asking first with Don't ask again (`history.ask_before_discard`), also on an edit view-only because of a `sidecar::Problem` | engine, app, ui | snapshots, styles |
| 9.9 | Built: the CLI: `edit --note`, and `history` listing the steps as the History tab does, in words, and its moves, `--undo`, `--redo`, `--go-to`, `--compress`, `--truncate` and `--discard`, each a write over the file as read with the copy's clock vector advanced; `edit` giving a photo with no history its default steps first; `Log::undo_end` and `Log::redo_end`, the fallback's ends, which the session uses too, Undo's stopping above the last default step before the end, wherever it lies | cli, engine's `history` | MCP, `--json`, batches over several photos, virtual copies |
| 9.10 | Built: default steps as ordinary steps (decision 78): a change with the end among them dropping the later steps as darktable's `_dev_add_history_item_ext` does, keeping only those of tools always on or on by default with no step up to the end, moved below it; `Compress` and `Truncate` dropping every step after the end, the default ones among them, Compress keeping a default step where it is its tool's last and the last step of Exposure, Colour Calibration or the tone mapper, empty or not; `Log::unapplied` naming each of those three with no step up to the end in a log that holds a default step; Truncate History offered wherever a step follows the end; `ToolChange::enabled` set for a tool the log leaves not applied before its first step, as an `Enable` at Original, off before it and on after, for the History tooltip's on/off row; `apertrust-cli history`'s listing and `edit`, `--compress` and `--truncate` following. Tests: a change at each end among the default steps keeping White Balance's step and dropping Exposure's, Exposure then not applied and Undo bringing the step back; Compress and Truncate at a default step leaving the photo as it was; a log of default steps alone at end 0 given them again | engine's `history` and session, cli | the app's lines, which follow the log |

**A style on every selected photo** (#373, [decision 109](decisions/0109-a-style-on-every-selected-photo-one-batch-one-undo.md)), one commit each, each building on its own:

| # | Delivers | Touches |
| --- | --- | --- |
| 1 | Built: a built-in style's item matched by its `builtin:<id>` file where either side is a built-in, by name only where neither is | engine's `history` |
| 2 | Built: the style applied to a log as a pure function (`session::styles::style_photo`, `style_log`), `Log::add_change` taking the caller's batch and the session's `complete` the command's wall time, the clock through `history::latest`, the session's active photo going through it; a table of cases, Append and Replace, applied again, no history, the end among the default steps and below the last step, giving the same log on a photo opened or not | engine's `history`, `session/styles.rs` |
| 3 | Built: the edit writer's generation kept by file, and its writes of a photo that is not live made only over the file as read, by size, modified time and BLAKE3 hash; tests: a newer file of the live photo dropping no other file's write, a changed file written over by none | engine's session |
| 4 | Built: `ApplyStyle`'s `photos`: the active photo at once with the command's batch, the `apply-style` job, `quiet`, the metadata and sidecar read, a log already holding the batch left, the engine thread routing each photo and applying a pending batch to the active photo before a later command, retries, skips, cancel, one batch job at a time, `Event::Batch`; the app compiling with them (`styles/tool.rs`'s `ApplyStyle`, the new `Event` variant) and the kind's icon; tests: three photos, one open, three sidecars of one batch; a view-only photo skipped and named; 200 photos with progress, cancelled, those done in one batch; a photo opened during the job; a style applied on the active photo before the batch reached it, landing after it; a file changed between its read and its write | engine's session, base's `jobs`, app, ui |
| 5 | Built: Undo and Redo across photos: the remembered batches, the `undo-batch` job routed as step 4's, a running batch cancelled first, `UndoBatch` and `UnknownBatch`, `Move::Steps::photos`, the app's `history.rs` naming the count, the kind's icon; tests: Undo takes all three back, a photo changed since keeps the batch and is named | engine's session, app, ui |
| 6 | Built: the app: the Styles tool applying to the selection, its rows' tooltips and enabled over a view-only active photo, the notice and its Undo, the Browser's pencil from `Changed` | app |

Each step marks what it builds in the docs it touches, the last the roadmap's item.

**Later, with their features:**

- H's peek sending `Hide` (decision 115);
- Auto's steps with the first Auto;
- pickers' with their pull requests ([pickers.md](pickers.md#the-plan)), source Auto once 9.1 has landed;
- ratings on several photos (decision 37 and the library's steps);
- Undo of a batch across photos after a restart (decision 109);
- the assistant's steps, their merge setting and the agent's own Undo and Redo with MCP (Phase 6, decision 108);
- the metadata undo record (decision 110, with step 14);
- snapshots (step 16);
- virtual copies' own logs (step 11);
- diverged logs (step 12);
- layers' entries and their eye (Phase 4).
