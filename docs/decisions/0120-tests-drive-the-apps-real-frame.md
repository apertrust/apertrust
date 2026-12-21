# 0120. Tests drive the app's real frame

## Context

The app's frame is `App::ui` and `App::logic` (`crates/app/src/main.rs`): eframe calls `logic` before each frame, and alone while the window is minimised, then `ui`. `App::new` needs eframe's `CreationContext`, its wgpu render state and a session started on the window's device, none of which a test has. A test bench that copies the frame drifts from it, and a test of the frame's order then proves the copy, not the app; an order kept only in comments fails nothing when the code moves.

What the frame asks of the session is narrow: `send` (about thirty calls in `App`'s methods), `events`, `values_due` and `sender`, nothing else. `placing`, `turning`, `facts` and `oriented`, which the tests call on a session, are the zoom tests' model of the session's view and a bench's fixture, not calls of the frame. What it asks of the platform is the window (its colour tag, buttons, shadow, surface and moves), the native menus, the open dialog, the files the system asks it to open and the Dock's reopen. It also asks for the dialog host, already behind a trait (`dialog_host::Dialogs`). egui_kittest 0.38 runs an `eframe::App` (`HarnessBuilder::build_eframe`, its `eframe` feature), calling `logic` then `ui` at each step with an `eframe::Frame` that has no window.

The question is how the frame becomes testable without the tests re-implementing it, keeping the engine–UI boundary ([0058](0058-a-native-engine-every-client-through-the-session-protocol.md)), the one reducer drained in `logic` ([0059](0059-one-event-system.md)) and one place per rule ([0119](0119-code-organised-by-concept-for-people-to-read.md)).

## Decision

**The tests run the app's own `ui` and `logic` on an app made by the app's own constructor, its session and its platform behind two narrow traits of the app's.** Built.

1. **`App::new` split in two.** `App::new(cc, …)` keeps the platform's part: everything that needs the window, the render state or the GPU. That is:
   - the adapters logged and the uncaptured-error handler;
   - the viewport's paint callback installed;
   - the dialog host attached to the window;
   - the native menus and popups;
   - the window placed and reshaped for the start window;
   - the present mode;
   - the Finder and Dock wakes.

   It also starts the session on the window's device. It then calls `App::with(ctx: &egui::Context, parts: Parts) -> App`, which makes everything else: the shell, the mirror, the Export and Metadata tools, the reopening, and whether the start window shows. The native menus and popups are installed once it returns, in the language it set.

   `Parts` (`crates/app/src/parts.rs`) holds three things:
   - what `App::new` is handed: the command line's paths, settings, keeper, recents, workspaces and their folder, presets, storage folders, the kept log and the launch;
   - the system's language;
   - what it reads from the window: the session, the platform, the dialog host, the hardware in use, the notice, and the present mode or none.

   `App::with` needs no window, render state or device. Tests make the app with `App::with`, never a constructor of their own.
2. **The session behind `SessionLink`,** a trait of the app's (`crates/app/src/session_link.rs`) holding exactly what the frame calls:

   ```rust
   trait SessionLink {
       fn send(&self, command: Command) -> u64;
       fn sender(&self) -> task::Sender;
       fn values_due(&self) -> u64;
       fn events(&self) -> Vec<Event>;
   }
   ```

   - It is implemented for `apertrust_engine::session::Session`, and `App.session` is a `Box<dyn SessionLink>`. The engine does not change and knows nothing of it. A new call of the frame on the session joins the trait.
   - **The tests' `Recorded`** (`crates/app/src/testing/session.rs`) numbers commands on one counter shared with its senders, keeps them in order, gives `values_due` by the engine's own `Command::reports_values`, and hands out the events the test queues, oldest first. The test keeps a handle on the same record to read what was sent and to queue events. An optional responder, `FnMut(&Command, u64) -> Vec<Event>`, answers each command as it is sent: the zoom tests' model of the session's view (`SessionView` in `tests/zooming.rs`, its `placing`, `turning` and `ViewState` facts) becomes one. Those belong to the test's model, never to the trait.
   - A test that needs real renders boxes a real session on the test's GPU (`session::testing::start`, as `testing::mirror::Live` does) through the same trait.
3. **The platform behind `Platform`** (`crates/app/src/platform.rs`): the open dialog (`dialogs::OpenDialog`), the window's gestures (`window::WindowControl`), the files the system asked to open with the Dock's reopen, and the system's preference for less motion. That preference is read as a task opens inside the window and as the Toolbar's customise mode starts, and the shell reads it through the function `Platform::motion` gives it. The real one is made by `App::new`, over eframe's frame each frame (`dialogs::Native`, `System`) and `apertrust_display`'s calls; the tests' stand-in holds today's `Person` and `Stub` and a queue of opened files, and never asks for less motion. The dialog host stays behind `dialog_host::Dialogs` (`testing::dialog_host::FakeHost` in tests), and the native menus are `None` in tests, as where muda fails. Everything else that takes eframe's `Frame` (the colour tag, the window's buttons and shadow, the surface's present mode, the start window's reshape) does nothing without a window, and the tests' frame has none.
4. **No GPU of the frame's own in tests:** no surface, no present mode and no viewport. A recorded session sends no `Event::Frame`, which carries a buffer of the session's device, so the Viewer draws the opening picture or its empty state and adds no paint callback; `viewport::install` is `App::new`'s. A frame test needs no adapter; kittest's renderer still makes snapshots on the test's GPU, as now.
5. **`logic` a list of named steps.** `logic` calls one method per step, in order, each named for what it does:
   - the start marker;
   - the system's opens and the hand-offs;
   - the photo mode on followed;
   - the task windows' jobs noted;
   - the drain;
   - the photo left let go;
   - the photo mode on followed again;
   - the recents and references looked at again;
   - the alert answered;
   - the close held;
   - the dialogs' outputs taken;
   - the menus' choices run;
   - a card's Import opened;
   - the dialogs' other outputs;
   - the View's checkerboard, the screen's colour and the display's profile followed;
   - the start window closed, or Close run for the main window's red button;
   - the placement settled and Quit run again;
   - the Undo and Redo words.

   Two follow the code where it differs from this list. Settings › Storage's asks are taken with the dialogs' outputs, before the menus. The Dock's reopen is looked at with the recents. The step's doc comment and `docs/gui.md`'s [A frame](../gui.md#the-frames-steps) state eight order rules; steps no rule orders may move:
   1. The photo mode on is followed before the drain and again after it, so one the engine refuses before its first reading is seen to turn on and off ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)).
   2. The jobs a task window started are noted before the drain, so a job's `Added` never comes before its note ([0113](0113-task-windows-resizable-modal-windows-of-the-dialog-host.md)).
   3. The drain comes before every step that reads the mirror, but the photo mode's first follow (rule 1), and before `ui`.
   4. An alert answered comes before the close is held, the dialogs' outputs and the menus' choices.
   5. A close asked of the window sends the Metadata tool's drafts before the close is held ([0110](0110-the-metadata-tool-groups-after-exif-and-iptc-metadata-as-values-beside-the-edit.md)).
   6. Settings' changes are applied before the menus' choices run and before a card's Import opens.
   7. Quit runs again only after every other action of the frame.
   8. The Undo and Redo words come last, in the language Settings may just have changed.
6. **Each order rule held by one test** through the real frame (`crates/app/src/tests/frame_steps.rs`), named for its rule and written so that swapping the two steps it orders fails it. Each is checked once, as it is written, by swapping them. Rule 5 orders two parts of one step, the close held, and its test swaps those. `ui`'s rules are held the same way:
   - the keys read before any widget;
   - the view flushed before the panels and before each action;
   - the actions run after the panels are drawn;
   - the keys' actions before the clicks' and the menus';
   - the dialog asked at the frame's end;
   - the keys' owner for the next Escape last.

   Three are held short of that. The keys' owner is held after the frame's actions only, not after the dialog asked at the frame's end, where a menu open rests Escape whichever comes first. Rule 6's half before the menus' choices has no test, as the tests have no native menus. Its half before a card's Import has one. Rule 4's test holds the alert answered before the close is held. Its halves before the dialogs' outputs and the menus' choices have no test.
7. **The benches drive the real frame.** `Bench` and `Dialogged` become harnesses of `App`, built by `build_eframe` over `App::with` (egui_kittest's `eframe` feature, on the existing dev-dependency). A test feeds events through the recorded session and reads the app's own `state`, `shell` and `mirror` and the record's commands. No test re-implements a frame step; a harness of one panel draws it through the app's own function. The Tools panel's harness (`ToolsPanel`, `tools_panel_in`, `effects_tab`) draws `App::tools_panel` of an app made by `App::with` and runs the tab it returns, the test reading the record's commands. Fixtures several test files share (`Recorded`, `Person`, `Stub`) live in the crate's `testing` module ([0119](0119-code-organised-by-concept-for-people-to-read.md)).

**What stays out of the tests:**
- the window, the native menus, the native dialogs and alerts, and the window's surface, checked by hand on each platform, as dialogs are ([0041](0041-dialogs-as-native-modal-windows.md));
- the clock, so a rule that depends on time passing is tested on its part alone (`ViewSync`, `Mirror::let_go`), as now.

## Options considered

- **An enum of the real session and a fake:** every method a `match`, test code in the shipped binary or a `cfg(test)` variant, and a third kind (a real session on the test's GPU) another variant.
- **A generic `App<S: SessionLink>`:** the type parameter spreads through `App`'s 200 methods and every helper that takes it, to save a few dozen indirect calls a frame.
- **A fake session in the engine** (`Session::recorded()`, a session with no thread): a test double in the engine's public API and a second mode of its handle, the app's tests shaping the engine.
- **A real session for every bench:** an adapter for every frame test, events arriving when the thread sends them, and seconds a test; kept for the few tests that need real renders.
- **`logic`'s order as a table of steps run in a loop, with a test of pairs:** it tests the list against itself, not what the steps do, and the values passed between steps become a scratch struct.
- **The order in comments alone:** nothing fails when the code moves.
- **`build_ui_state` calling `logic` and `ui` by hand,** with eframe's hidden `Frame::_new_kittest`: the test writes eframe's order again.
- **A test constructor,** `#[cfg(test)] App::for_tests`: a second constructor that drifts as the benches did.

## Consequences

- `crates/app`: `App::new` split, `App::with` and `Parts` (`parts.rs`), `SessionLink` (`session_link.rs`), `Platform` (`platform.rs`), `Recorded` and the platform's stand-in in `testing/`; `logic`'s steps as methods; the benches made thin, the copied lines going with them, and their `too_many_lines` reasons with them.
- `crates/app/Cargo.toml`: egui_kittest's `eframe` feature among the dev-dependencies; eframe is a dependency already, so no new crate and nothing new for `cargo deny`.
- The engine, the session protocol and the CLI do not change.
- `docs/gui.md`'s A frame and Testing, `docs/crates.md` and `docs/session-protocol.md` describe it; the agent kit's `desktop-architecture` skill follows once the code lands (the app's side tested through `App::with` and `Recorded`).
