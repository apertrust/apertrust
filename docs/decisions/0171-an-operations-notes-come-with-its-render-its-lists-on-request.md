# 0171. An operation's notes come with its render, its lists on request

## Context

An operation knows things about a photo that its tool must show, and that the CLI and MCP must report. They reach clients only through the session (rule 17): the engine never depends on an operation crate, and `apertrust-tools` reaches none. Lens correction is the first operation that needs four of them:

1. **the camera and lens lists** of the Lensfun rows, from lensfun's database of 1,062 cameras and 1,582 lenses;
2. **the corrections done,** `corrections_done(params, image)` in `apertrust-op-lens`;
3. **the shading warning,** `shading_overcorrected(params, image)`;
4. **why the Lensfun method corrects nothing:** lensfun's database is unavailable, or no camera or lens is found.

The fourth is decided product behaviour. The photo renders without the Lensfun corrections in every client, as darktable and darktable-cli do. The app says why on the tool's rows. The CLI prints it as a warning, and MCP results carry it, so it is never silent.

What darktable 5.8.0 does (`src/iop/lens.cc` at `release-5.8.0`):

- **No camera or lens found:** `_process_lf` copies its input (1409). Its only print is "lensfun bypass", under `-d pipe`. The "camera/lens not found" message comes from `_display_errors` (4705), which only the GUI calls: `gui_changed` (4828), `_have_corrections_done` (4831, its call at 4853), run as the preview pipe finishes, and `gui_focus` (5126). So darktable-cli says nothing and exits 0.
- **The database not loaded:** `init_global` (3699) prints "[iop_lens]: could not load Lensfun database in `…'!" to stderr at `DT_DEBUG_ALWAYS`, once a run. Every photo then finds no camera and renders uncorrected, and darktable-cli exits 0.
- **The corrections done and the shading warning** are computed by the GUI from the preview pipe's `commit_params`.

What Apertrust has:

- `Operation::computed(id, params, image, input) -> Option<f32>` ([0087](0087-the-raws-histogram-counted-once-for-an-operation-that-reads-it.md)), reported in `ToolState::computed`. The session plans the edit up to the operation for it, 0.035 ms a values report on the M4 for exposure on the 7R V's 61 MP raw.
- `ToolState::warnings`, each `WarningState { id, on }` on by the tool's pure check, `ProcessingTool::warning`, which cannot read lensfun's database.
- Decision 170's `PrepareError::Unavailable`, an operation's refusal where the install lacks what it ships. A render it refuses fails in every client, the app's included.

## Decision

Three paths, each fitted to what it carries:

| What | Path | When it is computed |
| --- | --- | --- |
| The corrections done | `Operation::computed("corrections_done")`, decision 87's path | each values report, while its row shows |
| Why nothing is corrected, and the shading warning | notes that `prepare` returns with its passes | in every plan; reported with the values while an instance that can give one renders |
| The camera and lens lists | `Operation::text_choices`, asked by `Command::TextChoices` | only when a client asks |

### Notes from `prepare`

A note says something about a render that is made. A refusal (`PrepareError`, decision 170) stays for a render that cannot be made. `apertrust-plugin` gains, in `crates/plugin/src/note.rs`, re-exported:

```rust
/// What an operation tells about its render of the photo, for its tool and every client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// Snake_case, one of its manifest's `notes`; its tool's warning of the same id shows it.
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub kind: NoteKind,
    /// The operation's own words, in English, for the log, the CLI and MCP.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteKind {
    /// What its parameters ask is not applied, since the photo lacks what it needs.
    NotApplied,
    /// What its parameters ask is not applied, since the install lacks what it needs.
    Unavailable,
    /// Applied as asked, though it may not be what the person wants.
    Warning,
}
```

- **`Prepared` gains `notes: Vec<Note>`.** `Prepared::per_pixel` leaves it empty, as most operations do.
- **`Manifest` gains `notes: &'static [&'static str]`,** every id its `prepare` can give, empty for most operations.
- **A note depends only on the parameters and the photo.** It reads neither the input's description nor the image context's fields that the planner sets for one plan: the pipe's kind, its scale, the output region, the window or the photo mode. So a viewport, a tile and an export of one edit give the same notes.
- **A note changes no pixel.** The passes are the ones `prepare` would return without it.
- **The engine** copies each `prepare`'s notes into its `PlannedOperation::notes`, or into `Plan::left_out_notes` for an instance the plan leaves out as having nothing to do, as the Lensfun method that copies its input. `Plan::notes()` gives each instance's notes once, with its operation and instance, however many tiles the plan has.

**Lens correction's notes** (built, `crates/op/lens/src/lensfun/notes.rs`). The Lensfun method's `prepare` gives at most one note that it did not apply, the first of these that holds, and then the shading warning:

| Id | Kind | When |
| --- | --- | --- |
| `database_unavailable` | `Unavailable` | lensfun's database is unavailable; the text is `lensfun::Unavailable`'s, naming the file |
| `camera_not_detected` | `NotApplied` | `camera` is empty: the metadata names no camera |
| `camera_not_found` | `NotApplied` | the database finds no camera for `camera` |
| `lens_not_detected` | `NotApplied` | `lens` is empty |
| `lens_not_found` | `NotApplied` | the database finds no lens for `lens`, or one with no maker |
| `shading_overcorrected` | `Warning` | `shading_overcorrected` holds |

- **Where a note says it is not applied,** the render is `Committed::copies`' bypass, the manual vignette still applied, as darktable's is.
- **Where the database is unavailable,** `prepare` no longer refuses (built). It renders as darktable's empty database does, finding no camera. `corrections_done` is then 0 and `shading_overcorrected` false, both plain values with no `Result`. `corrections_done` is still `None` where the embedded method's commit refuses, as its `prepare` does.
- **The text** is the operation's: "the Lensfun method: lensfun's database has no camera Fujifilm X-T3", or for the database "the Lensfun method: lensfun's database is unavailable: cannot read its file slr-nikon.xml in /Applications/Apertrust.app/Contents/Resources/lensfun: No such file or directory (os error 2)".
- **The embedded method and Only manual vignette** give no note.

### The session reports them

- **`ToolState::notes: Vec<Note>`** (built): the notes of the tool's instances that render, in pipeline order. The session also turns on each `WarningState` whose id a note holds. So the tool's warning line (`LineStart::Warning`) shows it with its words from the locales, `tool-lens_correction-warning-<id>`, and no new row kind is needed.
- **When:** on each values report, only while an instance that renders can give a note with its parameters: `Operation::can_note(params)`, by default whether its manifest lists any. It gives no note and no reason, and only the values report asks it, so the notes still come from `prepare` alone; a test holds that a method it says cannot note prepares none. Lens correction answers true for the Lensfun method alone, so the embedded method and only manual vignette plan nothing for their notes. The session then plans the edit up to that operation for an export, pure planning with no GPU, as it does for a computed value, and takes the notes from the plan. One plan serves that operation's computed values too.
- **lensfun's searches kept.** Decision 87 measured such a plan at 0.035 ms a report on the M4. Lens correction's plan searches lensfun's database for the same camera and lens in its `prepare`, at each question the planner asks of its geometry and at each resolve of its defaults, each search a scan of the whole database. `apertrust-op-lens` keeps the last eight of each search by every argument it reads, so a repeat gives the entries a new search finds (`lensfun/kept.rs`). With the Lensfun method on a 24 MP raw the plan takes 1.1 to 1.3 ms a report on a busy M4, against 4.5 to 11.4 ms searching anew there and 2.7 ms on a quiet one; most of the rest is the geometry's input region, which sweeps the image's border through lensfun's maps, 1.0 ms. With the embedded method or only manual vignette no plan is made for the notes, which take 0.008 to 0.009 ms a report, against 1.2 to 1.8 ms and 0.12 to 0.14 ms planning (`docs/ports/lens-lensfun.md`, slices 22 and 29).
- **A tool that is off or hidden** has no instance that renders, so it reports no notes (decision 32).
- **The log:** the session warns once a photo under `pipe` with each note's text.
- **An export** (built) carries them for every photo, whoever started it. `PhotoResult::Written` gains `notes: Vec<ToolNote>`, with `ToolNote { tool: Id, note: Note }`, from the photo's export plan. `tool` is the tool whose binding made the instance, since clients speak tools (decision 4).

### What each client does

- **The app** shows the note on the tool's rows, in its warning line, as `docs/tools/lens-correction.md` lays out its states. An export job with a photo whose notes say a tool was not applied posts one problem notice for the job. The warning lines are built with the tool's Lensfun rows, and the tools' check holds each note a manifest lists to a line of its id; the notice is planned.
- **The CLI** (built) renders and exits 0. It prints each note to stderr, one line a photo and note: `apertrust-cli: FILE: warning: lens_correction: TEXT`. Where each command takes them:
  - `export` through the session's job reads them from `PhotoResult::Written`;
  - `export` with `--runs`, `--tile`, `--skip` or a set or param flag renders each photo itself through `export_at`, whose `Exported` gains the plan's notes (`Plan::notes()`);
  - `preview` and `drag`, which build their `Pipeline` with no session, read `Plan::notes()` of their plan;
  - `zoom` and `preview --beside-export`, which run a session, read `ToolState::notes`.

  Where the CLI reads a plan's notes, it names each by the tool that owns the operation's parameters (decision 29), as the session does.
- **The MCP server's** `render` and `get_state` results (built) carry every note of the open photo's tools in their text, as a result, never as an error.

**The three kinds read alike in the CLI and MCP,** as warnings. darktable-cli renders an uncorrected photo in both cases, the lens missing from the database and the database missing.

- **A camera or lens the database lacks** is an ordinary result: the method is ported and does all it can with what the photo gives, so rule 20 does not apply.
- **An install file the operation ships that is missing or isn't the build's, said in a note,** is rule 20's one exception: the CLI and MCP give it as a warning and render without it, as darktable-cli does without lensfun's database, and never fail. Every other render that leaves out what its parameters ask for lack of something Apertrust should give stays under rule 20.

`NoteKind` keeps the install's lack apart from the photo's, so a client that must treat them differently changes one match.

### The corrections done

`apertrust-op-lens` answers `computed("corrections_done")` (built) with what `corrections_done(params, image)` gives: the index of the `modify_flags` option whose bits it applies, a whole number from 0 to 7, exact in an `f32`, never the bits themselves. The session reports it in `ToolState::computed` on each values report while its row shows, as decision 87 does for exposure. Nothing in the protocol changes for it. The tool's readout row shows that option's words, "None" among them where the Lensfun method applies nothing. That row is the tool's own task.

### The lists on request

Built, for the Lensfun rows, which are the tool's own tasks. `apertrust-plugin` has, in `crates/plugin/src/text_choices.rs`:

```rust
// On `Operation`, with these defaults:
fn text_choices(&self, param: &str, params: &ParamValues, image: &ImageContext,
    typed: Option<&str>) -> Result<Option<TextChoices>, Unavailable> { Ok(None) }
fn text_chosen(&self, param: &str, params: &ParamValues, image: &ImageContext)
    -> Vec<(Id, Value)> { Vec::new() }

pub struct TextChoices { pub matches: Vec<TextChoice>, pub all: Vec<TextChoice> }
pub struct TextChoice {
    pub value: String,             // what the parameter stores
    pub group: String,             // the maker
    pub label: String,             // the model
    pub details: Vec<TextDetail>,  // the tooltip's lines: mount, crop factor, focal range…
}
pub struct TextDetail { pub id: Id, pub value: String }
```

- **`text_choices`:** `Ok(None)` for a parameter with no choices. `matches` are darktable's find camera and find lens for the photo. `all` is every camera, or the lenses for the chosen camera, empty where no camera is found. With `typed`, `all` is the lenses lensfun finds for that name on every mount. Lens correction answers `Err` where the database is unavailable.
- **`text_chosen`:** the follow writes for the value `params` now hold: a camera's crop factor (`crop`), and a lens's automatic scale (`scale`) and, for a prime, its focal length (`focal`). They are parameters, which the edit does not store (decision 28), so the session maps them through the tool's binding, below.
- **The session:** `Command::TextChoices { tool, control, typed: Option<String> }`, at `View`, changing nothing. It is answered by `Event::TextChoices { command, tool, control, choices: Result<TextChoices, Unavailable> }`, a notice answering that one command, and refused as `SessionError::Refused` for a control with no choices (`NoTextChoices`).
- **Controls and parameters:** clients name the tool's control, and the operation the parameter. The session finds the parameter a text control binds through the tool's binding, where a text control maps one parameter as it is (`Map::Same`, decision 169), and asks `text_choices` for it. When a `SetControl` sets that control, the session asks `text_chosen` and turns each parameter it gives into the value of the control that owns it (decision 29), through the same binding. Each such control maps its parameter as it is, which the tools' check holds. The session writes those values as follow writes in the same change, one history step.
- **Why on request:** the lists come to about 100 KB of JSON. In `ToolState` they would go out with every values report, every step of a drag, and into every MCP `get_state`. darktable builds its menus when they are clicked. The first request reads the database where nothing has yet, which the tool's "Reading lens profiles…" covers.

### The protocol

- **Additions only,** so no version rises (decision 43's rule): `ToolState::notes` and `PhotoResult::Written`'s `notes`, each `#[serde(default)]`, and the new variants `Command::TextChoices` and `Event::TextChoices`.
- **Rule 13:** both new variants are named in every classifier, and `NoteKind` is matched with no wildcard where the CLI and MCP word it.
- **The round-trip samples** gain `Command::TextChoices`, `Event::TextChoices`, and a `Written` result with a note.

## Options considered

- **A policy the client chooses on each render,** uncorrected for the app and refused for the CLI and MCP: every render command and every export job would carry it, and one edit would export differently by client. The decided behaviour is the same render everywhere.
- **The plan dropping the operation:** the manual vignette, which darktable's bypass still applies, would be lost, and the notes would still need a path of their own.
- **A second hook beside `prepare`,** `Operation::notes(params, image)`: the session's report would need no plan, but two calls would hold one truth, the copy decided in `prepare` and its reason elsewhere. Every path that renders, the export, the CLI and the golden harness, would have to remember to ask. Decision 170 turned down the same split.
- **The notes as warnings alone,** `WarningState` turned on with no kind and no text: the CLI could not tell a correction not applied from a warning, and an export has no `ToolState` to carry them.
- **The corrections done as a note:** a note is words. The number already has decision 87's path, built and measured.
- **The lists with the tool's state:** about 100 KB on every values report and every MCP state, for lists that change only with the camera.
- **The CLI and MCP failing where the database is unavailable,** as rule 20 reads for an install missing what it ships. A batch export would then stop rather than write uncorrected photos. darktable-cli renders them, and `NoteKind::Unavailable` keeps this one match away.
- **Keeping decision 170's refusal for the database:** the render would fail in the app too, which could then not show the photo uncorrected beside the tool's notice.

## Consequences

**The build steps,** in order, each one pull request (`docs/ports/lens-lensfun.md`, Slices):

1. **Notes in the interface** (task 25). `Note`, `NoteKind`, `Prepared::notes` and `Manifest::notes` in `apertrust-plugin`, `PlannedOperation::notes` and `Plan::notes()` in the engine, a test operation's note through the planner. A mechanical step: every `Prepared` and `Manifest` written out gains the field, empty, as the compiler lists.
2. **Lens correction's notes** (task 28). The Lensfun method's notes for the camera and lens not detected or not found, and for the shading warning, and its manifest's list.
3. **The session's report** (task 22). `ToolState::notes`, the warnings a note turns on, the plan for them and the log, `computed("corrections_done")`, the protocol's sample, the timing on the M4, and the corpus check of the two DC-S5M2 raws. A warning turned on by a note is tested with a test tool and operation; Lens Correction's warning lines, and the tools' check that each of a manifest's notes has one, come with the tool's Lensfun rows.
4. **The clients say it** (task 26). `PhotoResult::Written`'s notes and `Exported`'s, the CLI's warning lines for every command that renders, and MCP's `render` and `get_state`.
5. **The database unavailable renders uncorrected** (task 27). The Lensfun method's `prepare` gives the `database_unavailable` note in place of its refusal, and `corrections_done` and `shading_overcorrected` lose their `Result`. It comes after step 4, so a missing database is never silent.
6. **The lists** (task 20). `text_choices`, `text_chosen`, `Command::TextChoices` and `Event::TextChoices`. It needs none of the steps before it.

The tool's rows that show all of this are its own tasks.

**The documents:** decision 165's lists are asked for as above. Decision 170 keeps its refusal for a render that cannot be made, and no longer names lensfun's database as its case. AGENTS.md rule 20 and [standards/code.md](../../standards/code.md#unsupported-is-never-success) state its one exception. [docs/plugins.md](../plugins.md), [docs/session-protocol.md](../session-protocol.md), [docs/events.md](../events.md), [docs/engine.md](../engine.md), [docs/crates.md](../crates.md), [docs/ports/lens.md](../ports/lens.md), [docs/ports/lens-lensfun.md](../ports/lens-lensfun.md) and [docs/tools/lens-correction.md](../tools/lens-correction.md) describe the notes and the lists.

**The agent kit:** the `new-plugin` and `port-module` skills say a port reports what its render leaves out as a note, never a silent copy, and the `tool-bindings` skill that a warning line can be on from its operation's note. These go to the kit as a pull request once this lands.
