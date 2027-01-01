// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! The harnesses the app's tests share, and the helpers several of their files use.

use apertrust_base::settings::Overrides;
use apertrust_engine::picker::DEFAULT_AREA;
use apertrust_engine::session::PickerReading;
use apertrust_engine::session::photo_modes::PhotoGesture;
use apertrust_ui::testing::harness;

use super::*;

/// The Complete workspace's tabs by place, as the tests choose them: Photos first, which
/// holds Collections, Adjust, which it opens on, and History last
/// (`the_complete_workspace_s_tabs_are_where_the_tests_choose_them`).
pub(super) const PHOTOS: usize = 0;
pub(super) const ADJUST: usize = 1;

/// The Complete workspace's Geometry tab, which lists Rotate and Perspective, Crop and
/// Orientation.
pub(super) const GEOMETRY: usize = 3;
pub(super) const HISTORY: usize = 6;
pub(super) const COLLECTIONS: usize = PHOTOS;

/// Whether each of the Complete workspace's tabs can be chosen, by place.
pub(super) fn default_enabled() -> [bool; workspaces::MOST_TABS] {
    workspaces::Workspace::builtin_complete().enabled()
}

/// The tools the Complete workspace's tab `tab` holds, pinned first.
pub(super) fn default_tools(tab: usize) -> Vec<&'static str> {
    let workspace = workspaces::Workspace::builtin_complete();
    workspace
        .tab(tab)
        .map(|t| t.tools().collect())
        .unwrap_or_default()
}

/// What Settings' window hands the app, the setting `id` set to `value`, kept by
/// `keeper` and shown by `shell` in `ctx`'s window, as `App::logic` takes it.
pub(super) fn set_in_settings(
    shell: &mut Shell,
    keeper: &mut Keeper,
    id: &'static str,
    value: impl Into<toml::Value>,
    ctx: &egui::Context,
) {
    let change = settings_dialog::Change::Set(id, value.into());
    apply_settings(&[change], shell, keeper, ctx);
}

/// The zooms the tests of the zoom across photos carry or fit: each mode, and the
/// menu's 50%, 100% and 200%, about the middle and off it.
pub(super) const CARRIED: [zoom::Zoomed; 6] = [
    zoom::Zoomed::FIT,
    zoom::Zoomed {
        scale: zoom::Scale::Small,
        centre: [0.5, 0.5],
    },
    zoom::Zoomed {
        scale: zoom::Scale::Fill,
        centre: [0.2, 0.5],
    },
    zoom::Zoomed {
        scale: zoom::Scale::Factor(0.5),
        centre: [0.4, 0.6],
    },
    zoom::Zoomed {
        scale: zoom::Scale::Factor(1.0),
        centre: [0.3, 0.7],
    },
    zoom::Zoomed {
        scale: zoom::Scale::Factor(2.0),
        centre: [0.9, 0.1],
    },
];

/// A live photo's values with Orientation at the option `choice`, the tool hidden by
/// `Hide` where `hidden`, through the command `through`: a 6000 × 4000 photo
/// as that orientation, on the photo of `image`, turns it.
pub(super) fn oriented(
    choice: u32,
    hidden: bool,
    through: u64,
    image: &apertrust_plugin::ImageContext,
) -> Values {
    use apertrust_tools::processing::orientation::{ORIENTATION, SWAP_XY, TRANSFORM, shown_bits};
    let mut values = photo_values(0.0, through);
    let flip = (values.tools.iter_mut())
        .find(|state| state.tool == ORIENTATION)
        .expect("Orientation");
    flip.hidden = hidden;
    for control in flip.controls.iter_mut() {
        if control.control == TRANSFORM {
            control.value = ControlValue::Choice(choice);
        }
    }
    // Hidden, it renders as if reset: auto.
    let bits = shown_bits(if hidden { 0 } else { choice }, image);
    values.extent = if bits & SWAP_XY == 0 {
        [6000, 4000]
    } else {
        [4000, 6000]
    };
    values
}

/// The session reports Orientation at the option `choice`, the tool hidden by
/// `Hide` where `hidden`, through the command `through`; the shell follows
/// it in the room of a 6000 × 4000 photo as that orientation turns it, as `App::viewer`
/// does.
pub(super) fn turned(
    shell: &mut Shell,
    mirror: &mut Mirror,
    choice: u32,
    hidden: bool,
    through: u64,
) {
    let values = oriented(choice, hidden, through, &mirror.photo.image());
    let extent = values.extent;
    mirror.apply(Event::Values(values));
    shell.zoom.room = Some(zoom::Room {
        extent,
        bounds: (2400, 1600),
    });
    shell.follow_photo(
        mirror,
        (0, apertrust_engine::view::View::default()),
        (2400, 1600),
    );
}

/// The bench with the settings in `folder`, kept there by the app's keeper as its frame
/// keeps them, for a later bench on the same folder to start from.
pub(super) fn kept_bench(folder: &crate::testing::settings::Folder) -> Harness<'static, Bench> {
    let (keeper, settings) = Keeper::open(folder.storage());
    let mut harness = bench_with(OperatingSystem::Mac, &settings);
    harness.state_mut().keeper = keeper;
    harness
}

/// What the app asked the session's scopes to count, from its start, in order.
pub(super) fn scopes_sent(harness: &Harness<'_, Bench>) -> Vec<Command> {
    let sent = harness.state().record.sent().into_iter();
    sent.filter(|command| matches!(command, Command::Scopes(_)))
        .collect()
}

/// The Tools panel's editing tab as the app draws it from its mirror ([`edit_tab`]),
/// the mirror fed events by the test. With nothing to edit, a frame may change only the
/// sections' own state.
pub(super) struct Editing {
    pub(super) shell: Shell,
    pub(super) mirror: Mirror,
    /// What the History section asked for, on the History tab.
    pub(super) history: Vec<history::Pressed>,
    /// The commands it sent, where the test carries out its actions as the app does.
    pub(super) sent: Vec<Command>,
    /// What the sections asked to change of the edit, which [`App::change`] would send.
    pub(super) changes: Vec<Change>,
}

/// The settings and the actions' state the Tools panel is drawn with, as
/// [`App::tools_panel`] makes them, for `mirror`'s photo.
pub(super) fn editing_state(
    ctx: &egui::Context,
    shell: &Shell,
    mirror: &Mirror,
) -> (Settings, State) {
    let takes = mirror.takes_edits();
    let open = matches!(mirror.photo, PhotoState::Open(_));
    let options = history_options(mirror, shell.discard, ctx.os());
    let mut state = State {
        editable: takes,
        ..shell.state(ctx, open, takes && mirror.resettable())
    };
    state.can.extend(options.can());
    (shell.drawn_settings(ctx), state)
}

/// The processing tool `id`'s declaration.
pub(super) fn processing(id: &str) -> &'static ToolDefinition {
    let mut tools = apertrust_tools::TOOLS.iter();
    let tool = tools.find(|tool| tool.definition().tool.id == id);
    &tool.expect("a processing tool").definition().tool
}

/// `shell` with every processing tool's section opened, as the person would, so their
/// pages are drawn: each is closed at first (`ToolDefinition::open_at_first`).
pub(super) fn tools_opened(mut shell: Shell) -> Shell {
    for tool in apertrust_tools::TOOLS {
        shell.set_section_open(tool.definition().tool.id, true);
    }
    shell
}

pub(super) fn editing(folder: &crate::testing::settings::Folder) -> Harness<'static, Editing> {
    let (_, settings) = Keeper::open(folder.storage());
    harness()
        // Tall enough for every section of a tab to be laid out.
        .with_size(egui::vec2(360.0, 6000.0))
        // egui's warning of two widgets with one id, drawn in a glyph the theme's fonts
        // lack, fails these tests: every tool's section keeps ids of its own.
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, editing: &mut Editing| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let panels = tool_panel::Panels::default();
                let (shell, mirror) = (&editing.shell, &editing.mirror);
                let (settings, state) = editing_state(ui.ctx(), shell, mirror);
                let tab = edit_tab(
                    ui,
                    shell,
                    mirror,
                    &settings,
                    &state,
                    &panels,
                    false,
                    &mut |_, _, _| {},
                );
                let changes = tab.changes;
                editing.history.extend(tab.history);
                editing.sent.extend(tab.commands);
                let own = |change: &Change| {
                    matches!(
                        change,
                        Change::Toggle { .. }
                            | Change::Tab { .. }
                            | Change::Wheel { .. }
                            | Change::Group { .. }
                            | Change::More { .. }
                    )
                };
                assert!(
                    mirror.takes_edits() || changes.iter().all(own),
                    "{changes:?}"
                );
                editing
                    .changes
                    .extend(changes.into_iter().filter(|change| !own(change)));
            },
            Editing {
                shell: tools_opened(Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac)),
                mirror: crate::testing::mirror::mirror(),
                history: Vec::new(),
                sent: Vec::new(),
                changes: Vec::new(),
            },
        )
}

/// The tool titles `tab` lists, in English.
pub(super) fn titles(tab: usize) -> Vec<String> {
    let words = Translator::new(Locale::EnGb);
    default_tools(tab)
        .iter()
        .filter(|id| **id != scopes::ID)
        .map(|id| words.text(&apertrust_tools::messages::title(id)))
        .collect()
}

/// Whether a button named `name` is drawn: one at least, as a tool's header and Crop's
/// button at its Aspect row's end are both "Crop".
pub(super) fn has_button<T>(harness: &Harness<'_, T>, name: &str) -> bool {
    (harness.query_all_by_role_and_label(Role::Button, name))
        .next()
        .is_some()
}

/// Whether `tab` draws the no-photo state: each of its tools' sections, their resets
/// and every control disabled, and Scopes with no graph. Panics saying what differs.
pub(super) fn draws_no_photo(harness: &Harness<'_, Editing>, tab: usize) {
    // Scopes keeps its section, open as it was, with no graph.
    harness.get_by_role_and_label(Role::Button, "Scopes");
    assert_eq!(
        graph_says_in(harness, "Histogram"),
        "Nothing measured yet",
        "tab {tab}"
    );
    for title in titles(tab) {
        assert!(has_button(harness, &title), "{title}'s header");
        let reset = format!("Reset {title}");
        let reset = harness.get_by_role_and_label(Role::Button, &reset);
        assert!(reset.accesskit_node().is_disabled(), "{title}'s reset");
    }
    // A tool's setting, such as Exposure's Picker target, is the app's, not the
    // photo's, and stays usable, as it does while a photo opens (decision 77).
    let words = Translator::new(Locale::EnGb);
    let settings: Vec<String> =
        (apertrust_tools::TOOLS.iter())
            .flat_map(|tool| {
                let definition = tool.definition();
                definition.rows().filter_map(|row| match row {
                    apertrust_tools::Row::Setting(setting) => Some(words.text(
                        &apertrust_tools::messages::setting(definition.tool.id, setting.id)[1],
                    )),
                    _ => None,
                })
            })
            .collect();
    let mut drawn = 0;
    for role in [Role::Slider, Role::ComboBox, Role::Switch, Role::SpinButton] {
        for node in harness.query_all_by_role(role) {
            let node = node.accesskit_node();
            let name = node.label().unwrap_or_default();
            if settings.contains(&name) {
                continue;
            }
            assert!(node.is_disabled(), "tab {tab}: {role:?} {name}");
            drawn += 1;
        }
    }
    assert!(drawn > 0, "tab {tab} drew no control");
}

/// Exposure's slider: its value as screen readers hear it, and whether it is disabled.
pub(super) fn exposure_slider<S>(harness: &Harness<'_, S>) -> (String, bool) {
    let slider = harness.get_by_role_and_label(Role::Slider, "Exposure");
    let node = slider.accesskit_node();
    (
        node.value().unwrap_or_default().to_owned(),
        node.is_disabled(),
    )
}

/// The Essentials workspace's shell, kept in `folder`'s `state.toml`, as built.
pub(super) fn essentials(folder: &crate::testing::settings::Folder, show_hidden: bool) -> Shell {
    let (recents, _) = Recents::open(folder.0.join("state.toml"), Vec::new);
    let settings = Settings {
        show_hidden,
        ..Settings::default()
    };
    let mut shell = Shell {
        recents,
        ..Shell::new(&settings, Locale::EnGb, OperatingSystem::Nix)
    };
    let (workspace, _) = workspaces::Workspaces::builtin().open(workspaces::ESSENTIALS);
    shell.open_workspace(workspace);
    shell
}

/// The id of the tab the Tools panel shows.
pub(super) fn shown_id(shell: &Shell) -> &str {
    shell.shown_tab().map_or("", |tab| tab.id.as_str())
}

/// Every tool's values as the session reports them for a photo, every control live,
/// Exposure's at `exposure`, after `through` commands.
pub(super) fn photo_values(exposure: f32, through: u64) -> Values {
    let mut values = crate::testing::mirror::mirror().values;
    for state in &mut values.tools {
        for control in &mut state.controls {
            control.available = true;
            if (state.tool, control.control) == ("exposure", "exposure") {
                control.value = ControlValue::Number(exposure);
            }
        }
        // As the session reports it (decision 115).
        state.edited = state.controls.iter().any(|c| c.value != c.default);
    }
    values.through = through;
    values.live = true;
    values
}

/// The bench with the photo open and live, its values as `edit` leaves them, `tool` shown,
/// what the app sent so far looked at.
pub(super) fn revealed(
    tool: &'static str,
    edit: impl FnOnce(&mut Values),
) -> Harness<'static, Bench> {
    revealed_with(tool, edit, &Settings::default())
}

/// [`revealed`] with the shell as `settings` leave it.
pub(super) fn revealed_with(
    tool: &'static str,
    edit: impl FnOnce(&mut Values),
    settings: &Settings,
) -> Harness<'static, Bench> {
    let mut harness = bench_with(OperatingSystem::Nix, settings);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let mut values = photo_values(0.0, harness.state().record.count());
    edit(&mut values);
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(tool, &ctx);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// A reading of `tool`'s `chroma_grid`, White Balance's or Colour Calibration's, of 20,000
/// cells, all of their weight in the bin holding `(u, v)`, `ln(G/R)` and `ln(G/B)`.
pub(super) fn chroma_grid_at(tool: &str, u: f32, v: f32) -> Event {
    use apertrust_engine::session::ReadoutReading;
    use apertrust_plugin::{Grid, ReadoutValue};
    use apertrust_tools::processing::white_balance::CHROMA_GRID;
    let bin = |x: f32| ((x + 1.0) * 32.0) as usize;
    let mut counts = vec![0; 128 * 128];
    counts[bin(v) * 128 + bin(u)] = 16 * 20_000;
    Event::Readout(ReadoutReading {
        tool: tool.to_owned(),
        readout: CHROMA_GRID.to_owned(),
        through: 1,
        value: Some(ReadoutValue::Grid(Grid {
            range: [-1.0, 3.0],
            size: [128, 128],
            counts,
            cells: 20_000,
        })),
        too_large: false,
    })
}

/// `tool`'s control `id` set to `value` in `values`, the tool edited.
pub(super) fn set_in(values: &mut Values, tool: &str, id: &str, value: ControlValue) {
    let state = (values.tools.iter_mut()).find(|state| state.tool == tool);
    let state = state.unwrap_or_else(|| panic!("{tool}'s values"));
    let control = (state.controls.iter_mut()).find(|control| control.control == id);
    control.unwrap_or_else(|| panic!("{tool}.{id}")).value = value;
    state.edited = true;
}

/// The points of the longest curve painted inside the strip screen readers call `label`:
/// a tone mapper's curve, 201 samples.
pub(super) fn strip_curve(harness: &Harness<'_, Bench>, label: &str) -> Option<Vec<egui::Pos2>> {
    let strip = harness.get_by_label(label).rect().expand(1.0);
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Path(path) if strip.contains_rect(path.visual_bounding_rect()) => {
                Some(path.points.clone())
            }
            _ => None,
        })
        .max_by_key(Vec::len)
}

/// How far apart two rectangles' corners are, the most on either axis.
pub(super) fn apart(a: egui::Rect, b: egui::Rect) -> f32 {
    let corners = (a.min - b.min).abs().max((a.max - b.max).abs());
    corners.max_elem()
}

/// A 6000 × 4000 photo in a room of 2400 × 1600 physical pixels, fitted at 40%.
pub(super) const ZOOM_ROOM: zoom::Room = zoom::Room {
    extent: [6000, 4000],
    bounds: (2400, 1600),
};

pub(super) fn zoomed_to(scale: zoom::Scale, centre: [f32; 2]) -> zoom::Zoomed {
    zoom::Zoomed { scale, centre }
}

/// The physical pixels of the area, from its corner, a layer drawn as `shown` from a
/// frame of `size` covers on each axis.
pub(super) fn covered(shown: &viewport::Shown, size: [u32; 2]) -> [std::ops::Range<f32>; 2] {
    [0, 1].map(|axis| {
        let start = -shown.source[axis] * shown.scale[axis];
        start..start + size[axis] as f32 * shown.scale[axis]
    })
}

/// White Balance's cursor (decision 104).
pub(super) const SPOT: cursors::Cursor = cursors::Cursor {
    owner: cursors::Owner::Tool("white_balance"),
    id: "spot",
};

/// A shell with a live photo in [`ZOOM_ROOM`] at `zoomed`, and a context to run its
/// actions in.
pub(super) fn zoomed_shell(zoomed: zoom::Zoomed) -> (Shell, egui::Context) {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.zoom.room = Some(ZOOM_ROOM);
    shell.zoom.zoomed = zoomed;
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    (shell, ctx)
}

pub(super) fn focused<S>(harness: &Harness<'_, S>) -> Option<egui::Id> {
    harness.ctx.memory(|m| m.focused())
}

/// What the scopes' graph, `name`, says to screen readers, in the editing tab.
pub(super) fn graph_says_in(harness: &Harness<'_, Editing>, name: &str) -> String {
    let graph = harness.get_by_role_and_label(Role::Image, name);
    let said = graph.accesskit_node().description();
    said.unwrap_or_default().to_owned()
}

/// A right-click at `at`, in frames of its own.
pub(super) fn right_click_at<T>(harness: &mut Harness<'_, T>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
}

/// A drag with `button` held from `from` to `to`, in `steps` moves, each in frames of its
/// own, `modifiers` held throughout.
pub(super) fn drag(
    harness: &mut Harness<'_, Bench>,
    button: egui::PointerButton,
    modifiers: Modifiers,
    [from, to]: [egui::Pos2; 2],
    steps: usize,
) {
    harness.hover_at(from);
    harness.run();
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    };
    harness.event_modifiers(press(from, true), modifiers);
    harness.run();
    for step in 1..=steps {
        let at = from + (to - from) * (step as f32 / steps as f32);
        harness.event_modifiers(egui::Event::PointerMoved(at), modifiers);
        harness.run();
    }
    harness.event_modifiers(press(to, false), modifiers);
    harness.run();
}

/// The gestures sent since the last look, each with whether it is done.
pub(super) fn gestures(harness: &mut Harness<'_, Bench>) -> Vec<(PhotoGesture, bool)> {
    (picker_commands(harness).into_iter())
        .map(|command| match command {
            PhotoModeCommand::Gesture { gesture, done } => (gesture, done),
            other => panic!("only gestures sent: {other:?}"),
        })
        .collect()
}

/// The pointer over `at` on the photo.
pub(super) fn pointer_at(harness: &mut Harness<'_, Bench>, at: egui::Pos2) -> egui::CursorIcon {
    harness.hover_at(at);
    harness.run();
    harness.output().platform_output.cursor_icon
}

/// A frame with a thumbnail's menu opened on a right-click anywhere for the photo
/// `asked` for, `live` or still opening, as one a right-click has just made active is,
/// and what was chosen in it.
pub(super) struct Thumbnail {
    pub(super) shell: Shell,
    pub(super) asked: PathBuf,
    pub(super) live: bool,
    pub(super) chosen: Vec<ActionId>,
    /// The menu's popup, once drawn.
    pub(super) menu: Option<egui::Id>,
}

/// [`Thumbnail`] in a window of 600 × 400 points, its photo `a.ARW`, `live` or not.
pub(super) fn thumbnail(live: bool) -> Harness<'static, Thumbnail> {
    harness()
        .with_size(egui::vec2(600.0, 400.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            registry_keys_only(ctx);
        })
        .build_ui_state(
            |ui, thumbnail: &mut Thumbnail| {
                let ctx = ui.ctx().clone();
                let slot = ui.allocate_rect(ui.max_rect(), egui::Sense::click());
                let live = thumbnail.live;
                let state = State {
                    waiting: !live,
                    ..thumbnail.shell.state(&ctx, live, live)
                };
                let opened = (slot.interact_pointer_pos())
                    .filter(|_| slot.secondary_clicked())
                    .map(|at| Opened {
                        place: menus::Place::Open(apertrust_tools::Place::Thumbnail),
                        target: menus::Target::Selection,
                        anchor: egui::Rect::from_min_size(at, egui::Vec2::ZERO),
                        opener: Some(slot.id),
                    });
                let id = slot.id.with("menu");
                thumbnail.menu = Some(id);
                let (bound, asked) = (thumbnail.shell.bound(), Some(&*thumbnail.asked));
                let chosen = context_popup(&ctx, id, opened, bound, &state, asked);
                thumbnail.chosen.extend(chosen);
            },
            Thumbnail {
                shell: Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix),
                asked: PathBuf::from("a.ARW"),
                live,
                chosen: Vec::new(),
                menu: None,
            },
        )
}

/// Runs a frame of `ctx` with `input`, without a painter to take the font atlas.
pub(super) fn run_frame(ctx: &egui::Context, input: egui::RawInput, f: impl FnMut(&mut egui::Ui)) {
    ctx.run_ui(input, f).textures_delta.clear();
}

/// The shell as `state.toml` keeping `tab` as the Complete workspace's opens it.
pub(super) fn opened_on(tab: &str) -> Shell {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.recents.set_tab(workspaces::COMPLETE, tab);
    shell.open_workspace(workspaces::Workspace::builtin_complete());
    shell
}

/// The Complete workspace's Adjust shown, Open one processing tool at a time `on` or
/// off, with White Balance there and Grain, in Effects, open, and Scopes open as
/// declared.
pub(super) fn one_tool_at_a_time(on: bool) -> Shell {
    let settings = Settings {
        single_tool: on,
        ..Settings::default()
    };
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    shell.open_workspace(workspaces::Workspace::builtin_complete());
    shell.choose_tab(ADJUST);
    for tool in ["white_balance", "grain"] {
        shell.workspace.sections.insert(tool.to_owned(), true);
    }
    shell
}

/// The tab `state.toml` keeps for the workspace.
pub(super) fn kept_tab(shell: &Shell) -> Option<&str> {
    shell.recents.tab(&shell.workspace.shown.id)
}

/// A change to the app a test makes as a frame ends ([`Bench::at_frame_end`]).
type AtFrameEnd = Box<dyn FnOnce(&mut App)>;

/// The app as its frame runs it (decision 120; `docs/gui.md`, Testing): made by
/// [`App::with`] of [`parts`], its `logic` and `ui` run by egui_kittest's eframe harness,
/// beside the handles the test keeps on it: the recorded session, the platform's
/// stand-ins and the dialog host. It reads as the app, whose fields and methods it
/// lends. It starts with a photo open and live, untouched ([`Bench::open_photo`]).
pub(crate) struct Bench {
    pub(super) app: App,
    /// The session's record: what the app sent, and the events the test queues.
    pub(crate) record: Recorded,
    /// The open dialog's person, the window and the system's opens.
    pub(super) stand: Standing,
    pub(crate) host: FakeHost,
    /// Restart now's slot: the relaunch `launch::run` would start, never started here.
    pub(crate) relaunch: restart::Slot,
    /// How many of the commands sent the test has looked at ([`Bench::forget_sent`]).
    seen: usize,
    /// A change to the app made as the next frame ends, once ([`Bench::at_frame_end`]).
    at_frame_end: Option<AtFrameEnd>,
}

impl std::ops::Deref for Bench {
    type Target = App;

    fn deref(&self) -> &App {
        &self.app
    }
}

impl std::ops::DerefMut for Bench {
    fn deref_mut(&mut self) -> &mut App {
        &mut self.app
    }
}

/// The app's own frame, with its `raw_input_hook` as the frame ends.
impl eframe::App for Bench {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
        if let Some(change) = self.at_frame_end.take() {
            change(&mut self.app);
        }
        // eframe calls `raw_input_hook` between two frames, with the next one's input;
        // egui_kittest makes that input itself and never calls it. So the hook runs as a
        // frame ends, with no input of its own: what it steps between frames (a drag let
        // go on a switch of photos) happens before the next frame begins, and what it
        // would add to or take from that frame's events does not reach it.
        self.app
            .raw_input_hook(ui.ctx(), &mut egui::RawInput::default());
    }
}

/// The parts of a test's app: `settings` kept nowhere, British English the system's, the
/// built-in workspaces, nothing to open and nothing reopened, with the session `record`,
/// the platform `stand` and the dialog host `host`.
pub(super) fn parts(
    settings: &Settings,
    record: &Recorded,
    stand: &Standing,
    host: &FakeHost,
    restart: restart::Restart,
) -> Parts {
    let (keeper, _) = Keeper::nowhere();
    // Each workspace placing the panels where the settings do, as a test sets them.
    let positions = workspaces::Positions {
        tools_panel: settings.panel_position,
        browser: settings.browser.position,
    };
    let workspaces = workspaces::Workspaces::builtin().placed(positions);
    let (workspace, _) = workspaces.open(&settings.workspace);
    let (kept, _) = apertrust_base::log::Kept::scoped::<&str>(&[]).expect("a log");
    Parts {
        paths: Vec::new(),
        keeper,
        settings: settings.clone(),
        system: Locale::EnGb,
        recents: Recents::nowhere(),
        workspaces,
        workspace,
        workspaces_folder: None,
        presets: presets::Presets::default(),
        storage_folders: storage::Folders::default(),
        kept,
        launch: Launch {
            reopen_last: false,
            restart,
            run: recovery::Run::Settings,
            marker: recovery::Pending::new(None),
            hand_offs: None,
            began: Instant::now(),
        },
        session: record.link(),
        platform: Box::new(stand.clone()),
        dialogs: dialog_host::AppDialogs::new(host.clone()),
        hardware: hardware::Running::default(),
        notice: None,
        present_mode: None,
        // No device in a test's app: a test that needs the loss gives it one (`watching`, in
        // `tests/lost_device.rs`).
        lost: Arc::new(lost::Ending::new(None, Arc::new(stand.ends()))),
    }
}

/// The photo the bench opens.
pub(super) const OPEN_PHOTO: &str = "/photos/a.ARW";

/// The photo at `path` as the session reports it opened.
pub(super) fn photo_at(path: &str) -> Photo {
    Photo {
        path: rooted(path),
        ..crate::testing::mirror::photo(1)
    }
}

/// `photo` with a newer Apertrust's edit, which it opens for viewing only.
pub(super) fn viewed_only(photo: Photo) -> Photo {
    use apertrust_engine::sidecar::Newer;
    Photo {
        view_only: Some(ViewOnly {
            build: Some("9.9.9".to_owned()),
            reason: Reason::Newer(Newer::Tool("lens".to_owned())),
        }),
        ..photo
    }
}

/// The export of `photo` with the settings the shell keeps, as the app sends it.
pub(super) fn export_of(app: &App, photo: &str) -> Command {
    let photos = vec![rooted(photo)];
    export_again::export(photos, &app.shell.kept_export, &app.export_places())
}

/// The export of the photo [`dialogged`] opens, as the app sends it.
pub(super) fn export_command(app: &App) -> Command {
    export_of(app, crate::testing::export_again::PHOTO)
}

/// How many exports the app sent since the test last looked.
pub(super) fn exported(bench: &Bench) -> usize {
    let commands = bench.commands();
    commands
        .iter()
        .filter(|command| matches!(command, Command::Export { .. }))
        .count()
}

/// The jobs the app asked the session to stop since the test last looked.
pub(super) fn stopped(bench: &Bench) -> Vec<apertrust_engine::jobs::JobId> {
    let commands = bench.commands().into_iter();
    commands
        .filter_map(|command| match command {
            Command::CancelJob { job } => Some(job),
            _ => None,
        })
        .collect()
}

impl Bench {
    /// The session reports `photo` open and live, every tool untouched, as the next
    /// frame's drain takes it.
    pub(super) fn open(&self, photo: Photo) {
        self.record.queue(Event::Opened(photo));
        let through = self.record.count();
        self.record.queue(Event::Values(photo_values(0.0, through)));
    }

    /// [`Bench::open`] the photo at `path`.
    pub(super) fn open_photo_at(&self, path: &str) {
        self.open(photo_at(path));
    }

    /// The session reports a photo `extent` pixels wide and high open and live, every tool
    /// untouched: the Viewer then places it in its own room.
    pub(super) fn open_sized(&self, extent: [u32; 2]) {
        let photo = Photo {
            width: extent[0],
            height: extent[1],
            ..photo_at(OPEN_PHOTO)
        };
        self.record.queue(Event::Opened(photo));
        let through = self.record.count();
        let values = Values {
            extent,
            ..photo_values(0.0, through)
        };
        self.record.queue(Event::Values(values));
    }

    /// The session reports the frame of the photo open, `extent` pixels large, the whole
    /// photo at a tenth of its size as a fitted frame is: the Viewer then draws the photo
    /// live, and the active picker over it. Its buffer, on the test binary's device, is
    /// black.
    pub(super) fn frame_shown(&self, extent: [u32; 2]) {
        self.frame_drawn(extent, |_, _| [0.0; 4]);
    }

    /// [`Bench::frame_shown`], the frame's pixels as `pixel` gives them, sRGB-encoded RGBA
    /// as the session's are: for a test that draws the photo. Returns the frame's buffer,
    /// for a test that writes it again, as the session writes its display buffers.
    pub(super) fn frame_drawn(
        &self,
        extent: [u32; 2],
        pixel: impl Fn(u32, u32) -> [f32; 4],
    ) -> eframe::wgpu::Buffer {
        self.drawn(extent, pixel, None, false)
    }

    /// [`Bench::frame_drawn`], zoomed past Fit: the detail's frame with its overview, black,
    /// pending where `pending`, an interim (decision 99).
    pub(super) fn detail_drawn(
        &self,
        extent: [u32; 2],
        pending: bool,
        pixel: impl Fn(u32, u32) -> [f32; 4],
    ) -> eframe::wgpu::Buffer {
        self.drawn(extent, pixel, Some(pending), false)
    }

    /// [`Bench::frame_drawn`], rendered while an operation's setup work runs as a job,
    /// pending (`Frame::setup_pending`, decision 179).
    pub(super) fn setup_pending_drawn(
        &self,
        extent: [u32; 2],
        pixel: impl Fn(u32, u32) -> [f32; 4],
    ) -> eframe::wgpu::Buffer {
        self.drawn(extent, pixel, None, true)
    }

    /// [`Bench::frame_drawn`], with an overview where `detail` says whether it is pending,
    /// and pending on an operation's setup where `setup`.
    fn drawn(
        &self,
        extent: [u32; 2],
        pixel: impl Fn(u32, u32) -> [f32; 4],
        detail: Option<bool>,
        setup: bool,
    ) -> eframe::wgpu::Buffer {
        use apertrust_engine::session::{Frame, Overview};
        use eframe::wgpu;
        use eframe::wgpu::util::DeviceExt;
        const SCALE: f64 = 0.1;
        let [width, height] = extent.map(|side| (f64::from(side) * SCALE).round() as u32);
        let pixels: Vec<[f32; 4]> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| pixel(x, y))
            .collect();
        let device = apertrust_ui::testing::device();
        // As the session's display buffers, which a frame fading out is copied from
        // (decision 177).
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bench frame"),
            contents: bytemuck::cast_slice(&pixels),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
        });
        self.record.queue(Event::Frame(Frame {
            buffer: buffer.clone(),
            width,
            height,
            through: self.record.count(),
            timings: Default::default(),
            latency_ms: 0.0,
            place: FramePlace {
                scale: SCALE,
                origin: [0, 0],
                extent,
            },
            overview: detail.map(|_| Overview {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("bench overview"),
                    size: u64::from(width * height) * 16,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                width,
                height,
            }),
            detail_pending: detail == Some(true),
            setup_pending: setup,
            moved: None,
        }));
        buffer
    }

    /// The folder at `path` opens, as Collections opens it ([`App::open_folder`]), the
    /// photo open closing, with `names` listed and none active, as the session answers
    /// it to the next frame's drain.
    pub(super) fn open_folder_at(&mut self, path: &str, names: &[&str]) {
        use crate::testing::opening::{folder_opened, listed};
        let path = rooted(path);
        self.app.open_folder(path.clone());
        let sent = self.record.sent();
        let open = sent
            .iter()
            .rposition(|command| matches!(command, Command::Library(LibraryCommand::Open(_))));
        let open = open.expect("the folder asked for") as u64 + 1;
        self.queue(folder_opened(open, &path));
        self.queue(listed(open, names, true));
    }

    /// The folder at `path`, of the tree open, chosen in Collections' tree
    /// ([`App::choose_folder`]), with `names` listed and none active, as the session answers
    /// it to the next frame's drain.
    pub(super) fn choose_folder_at(&mut self, path: &Path, names: &[&str]) {
        use crate::testing::opening::{folder_opened, listed};
        self.app.choose_folder(path.to_owned());
        let open = self.app.mirror.folder.latest();
        self.queue(folder_opened(open, path));
        self.queue(listed(open, names, true));
    }

    /// A change of the photo's edit sent, as Reset sends it ([`App::send_edit`]), its
    /// write not yet confirmed: returns its number.
    pub(super) fn change_edit(&mut self) -> u64 {
        self.app
            .send_edit(Command::Reset, &egui::Context::default())
    }

    /// The session reports the photo's edit written through the command `through`.
    pub(super) fn saved(&self, through: u64) {
        let path = self.edit_file();
        self.queue(Event::Saved { path, through });
    }

    /// The session reports the write of the photo's edit through `through` failed, as
    /// `why` says.
    pub(super) fn save_failed(&self, through: u64, why: &str) {
        let path = self.edit_file();
        let source = std::io::Error::other(why.to_owned());
        let error = SessionError::Save {
            path,
            through,
            source,
        };
        self.queue(Event::Failed(error));
    }

    /// The edit file of the photo open.
    fn edit_file(&self) -> PathBuf {
        let photo = self.mirror.photo.path().expect("a photo open");
        apertrust_engine::sidecar::path_for(photo)
    }

    /// No photo open: an empty folder open in its place ([`Bench::open_folder_at`]).
    pub(super) fn no_photo(&mut self) {
        self.open_folder_at("/photos/Empty", &[]);
    }

    /// [`Bench::open_photo_at`] [`OPEN_PHOTO`].
    pub(super) fn open_photo(&self) {
        self.open_photo_at(OPEN_PHOTO);
    }

    /// Queues `event`, as the session would send it, for the next frame's drain.
    pub(crate) fn queue(&self, event: Event) {
        self.record.queue(event);
    }

    /// The commands the app sent since the test last looked ([`Bench::forget_sent`]),
    /// but the frame's own: the photo area's size, what the scopes count, the readouts the
    /// Tools panel draws, the Browser's thumbnails and the cards watched as the folder open
    /// changes.
    pub(super) fn commands(&self) -> Vec<Command> {
        let sent = self.record.sent();
        let own = |command: &Command| {
            matches!(
                command,
                Command::Resize { .. }
                    | Command::Scopes(_)
                    | Command::Readouts(_)
                    | Command::Library(
                        LibraryCommand::PhotoThumbnails { .. } | LibraryCommand::WatchCards { .. }
                    )
            )
        };
        sent.into_iter()
            .skip(self.seen)
            .filter(|command| !own(command))
            .collect()
    }

    /// Runs `change` on the app as the next frame ends, after its panels are drawn and
    /// before the app's `raw_input_hook` runs, as an action or the session's answer does
    /// within a frame, where a change made between frames comes before the hook.
    pub(super) fn at_frame_end(&mut self, change: impl FnOnce(&mut App) + 'static) {
        self.at_frame_end = Some(Box::new(change));
    }

    /// Looks at the commands sent so far, which [`Bench::commands`] then leaves out.
    pub(super) fn forget_sent(&mut self) {
        self.seen = self.record.sent().len();
    }

    /// [`Bench::commands`], then [`Bench::forget_sent`].
    pub(super) fn take_commands(&mut self) -> Vec<Command> {
        let commands = self.commands();
        self.forget_sent();
        commands
    }

    /// Whether Settings is open in the host.
    pub(super) fn settings_open(&self) -> bool {
        let hosted = self.host.0.borrow();
        hosted.shown.is_some() && !hosted.settings.is_empty()
    }
}

pub(super) fn bench(os: OperatingSystem) -> Harness<'static, Bench> {
    bench_with(os, &Settings::default())
}

/// The bench with the shell as `settings` leave it.
pub(super) fn bench_with(os: OperatingSystem, settings: &Settings) -> Harness<'static, Bench> {
    let size = egui::vec2(1200.0, 600.0);
    bench_in(os, settings, size, 1.0)
}

/// The bench `size` points large, at `scale` pixels a point.
pub(super) fn bench_in(
    os: OperatingSystem,
    settings: &Settings,
    size: egui::Vec2,
    scale: f32,
) -> Harness<'static, Bench> {
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    bench_on(os, settings, size, scale, FakeHost::on(os), restart)
}

/// The bench, tall enough for the Metadata tool's fields to show unscrolled, with the tool
/// revealed on the photo open, its fields empty, and `typed` typed into Title with no
/// press to end it: a draft, nothing sent yet.
pub(super) fn title_typed(typed: &str) -> Harness<'static, Bench> {
    let mut harness = metadata_bench();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(metadata::ID, &ctx);
    harness.run();
    type_title(&mut harness, typed);
    harness
}

/// The bench of [`title_typed`], its photo's Metadata told with its fields empty, the tool
/// not yet shown.
pub(super) fn metadata_bench() -> Harness<'static, Bench> {
    let size = egui::vec2(1200.0, 1200.0);
    let harness = bench_in(OperatingSystem::Nix, &Settings::default(), size, 1.0);
    tell_empty_metadata(&harness);
    harness
}

/// The session tells `harness`'s photo open's Metadata, its fields empty, as the next
/// frame reads it.
pub(super) fn tell_empty_metadata(harness: &Harness<'static, Bench>) {
    use apertrust_engine::session::{CopyState, MetadataState};
    harness.state().queue(Event::Metadata(MetadataState {
        through: 0,
        photo: rooted(OPEN_PHOTO),
        fields: Vec::new(),
        copy: CopyState {
            name: String::new(),
            number: 1,
            count: 1,
        },
        preserved_file_name: None,
        darktable: false,
    }));
}

/// `typed` typed into the Metadata tool's Title, shown, with no press to end it.
pub(super) fn type_title(harness: &mut Harness<'static, Bench>, typed: &str) {
    harness.get_by_label("Title").click();
    harness.run();
    harness.get_by_label("Title").type_text(typed);
    harness.run();
}

/// [`bench_in`] at one point a pixel, its frames a sixtieth of a second apart rather than a
/// quarter, so two clicks on one place make a double-click: egui_kittest runs a click's
/// press and release in frames of their own.
pub(super) fn quick_bench(
    os: OperatingSystem,
    settings: &Settings,
    size: egui::Vec2,
) -> Harness<'static, Bench> {
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let builder = harness().with_step_dt(1.0 / 60.0);
    let given = Overrides::default();
    bench_from(
        builder,
        os,
        (settings, &given, Recents::nowhere()),
        size,
        1.0,
        FakeHost::on(os),
        restart,
    )
}

/// The bench with the dialog host `host` and Restart now made by `restart` on its slot.
pub(super) fn bench_on(
    os: OperatingSystem,
    settings: &Settings,
    size: egui::Vec2,
    scale: f32,
    host: FakeHost,
    restart: impl FnOnce(restart::Slot) -> restart::Restart + 'static,
) -> Harness<'static, Bench> {
    let given = Overrides::default();
    bench_from(
        harness(),
        os,
        (settings, &given, Recents::nowhere()),
        size,
        scale,
        host,
        restart,
    )
}

/// The app on Linux, whose host draws its alerts, with Help's settings `help`.
pub(super) fn helped(help: settings::Help) -> Harness<'static, Bench> {
    helped_on(OperatingSystem::Nix, with_drawn_alerts(), help)
}

/// The app on `os` with the dialog host `host` and Help's settings `help`.
pub(super) fn helped_on(
    os: OperatingSystem,
    host: FakeHost,
    help: settings::Help,
) -> Harness<'static, Bench> {
    let settings = Settings {
        help,
        ..Settings::default()
    };
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let size = egui::vec2(1200.0, 600.0);
    bench_on(os, &settings, size, 1.0, host, restart)
}

/// The bench `size` points large, at `scale` pixels a point, its renderer drawing the
/// photo as the window's does (`viewport::install`): for a snapshot of the photo.
pub(super) fn bench_drawing_the_photo(size: egui::Vec2, scale: f32) -> Harness<'static, Bench> {
    bench_drawing_the_photo_stepping(size, scale, 1.0 / 4.0)
}

/// [`bench_drawing_the_photo`], each `step` of the harness taking `dt` seconds of egui's
/// time: for a test of what happens within a blend's 100 ms.
pub(super) fn bench_drawing_the_photo_stepping(
    size: egui::Vec2,
    scale: f32,
    dt: f32,
) -> Harness<'static, Bench> {
    let os = OperatingSystem::Nix;
    let given = Overrides::default();
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let builder =
        apertrust_ui::testing::harness_installing(crate::viewport::install).with_step_dt(dt);
    let settings = (&Settings::default(), &given, Recents::nowhere());
    bench_from(
        builder,
        os,
        settings,
        size,
        scale,
        FakeHost::on(os),
        restart,
    )
}

/// The bench on Linux's frame, its caption buttons drawn, `size` points large at `scale`
/// pixels a point, its session `session`, a real one, in place of the record, and its
/// renderer drawing the photo on `device`, the session's device, as the window's does
/// (`viewport::install`): for the Guide's screenshots. It opens `paths` as the command line
/// gives them and the settings' defaults, and its record holds nothing.
pub(super) fn live_bench(
    device: egui_wgpu::RenderState,
    session: Box<dyn SessionLink>,
    paths: Vec<PathBuf>,
    size: egui::Vec2,
    scale: f32,
) -> Harness<'static, Bench> {
    let os = OperatingSystem::Nix;
    let builder = apertrust_ui::testing::harness_on(move || device, crate::viewport::install);
    builder
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_os(os)
        // Before the app is made, whose shell draws its menus where the platform has none.
        .with_context_setup(move |ctx| ctx.set_os(os))
        .build_eframe(move |cc| {
            let (record, stand, host) =
                (Recorded::default(), Standing::default(), FakeHost::on(os));
            let relaunch = restart::Slot::default();
            let restart = restart::Restart::new(Vec::new(), false, relaunch.clone());
            let settings = Settings::default();
            let parts = Parts {
                paths,
                session,
                ..parts(&settings, &record, &stand, &host, restart)
            };
            let mut app = App::with(&cc.egui_ctx, parts);
            app.shell.caption_buttons = true;
            Bench {
                app,
                record,
                stand,
                host,
                relaunch,
                seen: 0,
                at_frame_end: None,
            }
        })
}

/// The bench with `--conf`'s `given`, `KEY=VALUE` each, set for the run over the defaults,
/// as the app reads them as it starts (decision 43).
pub(super) fn bench_given(os: OperatingSystem, given: &[&str]) -> Harness<'static, Bench> {
    bench_given_in(os, given, egui::vec2(1200.0, 600.0))
}

/// [`bench_given`] in a window `size` large.
pub(super) fn bench_given_in(
    os: OperatingSystem,
    given: &[&str],
    size: egui::Vec2,
) -> Harness<'static, Bench> {
    let given: Vec<String> = given.iter().map(|&setting| setting.to_owned()).collect();
    let given = settings::overrides(&given).expect("settings for the run");
    let (_, settings) = Keeper::open_in(None, &given);
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let host = FakeHost::on(os);
    let settings = (&settings, &given, Recents::nowhere());
    bench_from(harness(), os, settings, size, 1.0, host, restart)
}

/// The bench on Linux with the photo open alone and `state.toml` read from `file`, as the
/// app reads it as it starts, and kept there.
pub(super) fn bench_remembering(file: &Path) -> Harness<'static, Bench> {
    let os = OperatingSystem::Nix;
    let (recents, _) = Recents::open(file.to_owned(), Vec::new);
    let given = Overrides::default();
    let settings = (&Settings::default(), &given, recents);
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let size = egui::vec2(1200.0, 600.0);
    bench_from(
        harness(),
        os,
        settings,
        size,
        1.0,
        FakeHost::on(os),
        restart,
    )
}

/// The bench on Linux started as `launch` starts the app on the user data folder `folder`:
/// its `settings.toml` read by a keeper, `--conf`'s `given` over it, its `workspaces`
/// folder read and written, the workspace the settings name shown.
pub(super) fn bench_started_in(
    folder: &crate::testing::settings::Folder,
    given: &[&str],
) -> Harness<'static, Bench> {
    let os = OperatingSystem::Nix;
    let given: Vec<String> = given.iter().map(|&setting| setting.to_owned()).collect();
    let given = settings::overrides(&given).expect("settings for the run");
    let (keeper, settings) = Keeper::open_with(folder.storage(), &given);
    let files = folder.0.join("workspaces");
    let (workspaces, warnings) = workspaces::Workspaces::read(Some(&files));
    // A newer build's file warns, as a test of one means.
    assert!(warnings.iter().all(|w| w.contains("newer")), "{warnings:?}");
    let (workspace, _) = workspaces.open(&settings.workspace);
    let mut harness = harness()
        .with_size(egui::vec2(1200.0, 600.0))
        .with_os(os)
        .with_context_setup(move |ctx| ctx.set_os(os))
        .build_eframe(move |cc| {
            let (record, stand, host) =
                (Recorded::default(), Standing::default(), FakeHost::on(os));
            answering_views(&record);
            let restart = restart::Restart::new(Vec::new(), false, restart::Slot::default());
            let parts = Parts {
                keeper,
                workspaces,
                workspace,
                workspaces_folder: Some(files),
                ..parts(&settings, &record, &stand, &host, restart)
            };
            let mut bench = Bench {
                app: App::with(&cc.egui_ctx, parts),
                record,
                stand,
                host,
                relaunch: restart::Slot::default(),
                seen: 0,
                at_frame_end: None,
            };
            bench.shell.caption_buttons = false;
            bench.open_photo();
            bench
        });
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The bench on Linux started as `launch` starts the app on the user data folder `folder`
/// with nothing to open, so the start window shows: `settings.toml` and `state.toml` read
/// as they are, Welcome decided from them (decision 155), no photo open.
pub(super) fn bench_welcoming(
    folder: &crate::testing::settings::Folder,
) -> Harness<'static, Bench> {
    bench_welcoming_on(folder, OperatingSystem::Nix)
}

/// [`bench_welcoming`] on `os`.
pub(super) fn bench_welcoming_on(
    folder: &crate::testing::settings::Folder,
    os: OperatingSystem,
) -> Harness<'static, Bench> {
    let given = Overrides::default();
    let found = folder.settings().exists();
    let (keeper, settings) = Keeper::open_with(folder.storage(), &given);
    let (mut recents, _) = Recents::open(folder.0.join("state.toml"), Vec::new);
    recents.decide_welcome(found, crate::welcome::Page::FIRST.id());
    let mut harness = harness()
        .with_size(egui::vec2(820.0, 520.0))
        .with_os(os)
        .with_context_setup(move |ctx| ctx.set_os(os))
        .build_eframe(move |cc| {
            let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
            let mut bench = made(cc, (&settings, &given), recents, FakeHost::on(os), restart);
            bench.keeper = keeper;
            bench.shell.caption_buttons = false;
            bench
        });
    harness.run();
    harness
}

/// [`bench_on`], built from `builder`, with `settings`, `--conf`'s settings for the run
/// over them, and `state.toml`'s `recents`.
fn bench_from(
    builder: egui_kittest::HarnessBuilder<Bench>,
    os: OperatingSystem,
    (settings, given, recents): (&Settings, &Overrides, Recents),
    size: egui::Vec2,
    scale: f32,
    host: FakeHost,
    restart: impl FnOnce(restart::Slot) -> restart::Restart + 'static,
) -> Harness<'static, Bench> {
    let (settings, given) = (settings.clone(), given.clone());
    let mut harness = builder
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_os(os)
        // Before the app is made, whose shell draws its menus where the platform has none.
        .with_context_setup(move |ctx| ctx.set_os(os))
        .build_eframe(move |cc| {
            let mut bench = made(cc, (&settings, &given), recents, host, restart);
            // Tooltips at once, as the tests hover and read them.
            (cc.egui_ctx).global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
            // The person's Pictures folder, where the open dialog starts with nothing open.
            bench.pictures = Some(PathBuf::from("Pictures"));
            // No caption buttons of the app's own, whatever machine runs the test: a test of
            // Windows' or Linux's frame turns them on.
            bench.shell.caption_buttons = false;
            bench.open_photo();
            bench
        });
    // The photo opened, and what the app sends as it starts looked at.
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The view each `View` asks for, told at once, so nothing waits on the clock for a frame
/// that never comes (decision 120).
fn answering_views(record: &Recorded) {
    record.answer(|command, through| match command {
        Command::View(view) => vec![Event::View(apertrust_engine::session::ViewState {
            through,
            view: view.normalized(),
            placement: None,
        })],
        _ => Vec::new(),
    });
}

/// The bench's app, made in `cc` by [`App::with`] of [`parts`] with `settings` and
/// `--conf`'s `given` for the run, `state.toml`'s `recents`, the dialog host `host` and
/// Restart now made by `restart` on its slot, nothing open yet.
fn made(
    cc: &eframe::CreationContext<'_>,
    (settings, given): (&Settings, &Overrides),
    recents: Recents,
    host: FakeHost,
    restart: impl FnOnce(restart::Slot) -> restart::Restart,
) -> Bench {
    let (record, stand) = (Recorded::default(), Standing::default());
    answering_views(&record);
    let relaunch = restart::Slot::default();
    let restart = restart(relaunch.clone());
    let mut parts = parts(settings, &record, &stand, &host, restart);
    parts.keeper = Keeper::open_in(None, given).0;
    parts.recents = recents;
    let app = App::with(&cc.egui_ctx, parts);
    Bench {
        app,
        record,
        stand,
        host,
        relaunch,
        seen: 0,
        at_frame_end: None,
    }
}

/// The Tools panel as the app draws it (decision 120): [`App::tools_panel`] of a bench's app
/// ([`made`]), drawn alone where egui_kittest draws a `ui` harness's closure, and the tab
/// it says was clicked run as the frame runs it. Its `logic` is not run: a test feeds the
/// mirror itself, and reads what the panel sent from the record ([`Bench::commands`]).
/// Nothing is open at first.
pub(super) struct ToolsPanel(Bench);

impl std::ops::Deref for ToolsPanel {
    type Target = Bench;

    fn deref(&self) -> &Bench {
        &self.0
    }
}

impl std::ops::DerefMut for ToolsPanel {
    fn deref_mut(&mut self) -> &mut Bench {
        &mut self.0
    }
}

impl eframe::App for ToolsPanel {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // In the frame egui_kittest draws a `ui` harness's closure in, where the panel's
        // snapshots have it.
        ui.scope_builder(egui::UiBuilder::new(), |ui| {
            let framed = egui::Frame::central_panel(ui.style())
                .outer_margin(8.0)
                .inner_margin(0.0);
            framed.show(ui, |ui| {
                let clicked = self.0.app.tools_panel(ui, false, true);
                let ctx = ui.ctx().clone();
                self.0.app.run_actions(clicked, &ctx, &[]);
            });
        });
    }
}

/// The Tools panel of the Mac's app with the settings in `folder`, as [`ToolsPanel`] draws
/// it, its tab bar with every tab in sight.
pub(super) fn tools_panel(
    folder: &crate::testing::settings::Folder,
) -> Harness<'static, ToolsPanel> {
    tools_panel_in(folder, egui::vec2(560.0, 3000.0), Builtin::default())
}

/// [`tools_panel`] at `size`, in the theme `which`.
pub(super) fn tools_panel_in(
    folder: &crate::testing::settings::Folder,
    size: egui::Vec2,
    which: Builtin,
) -> Harness<'static, ToolsPanel> {
    tools_panel_localised(folder, size, which, None)
}

/// [`tools_panel_in`] in the language `locale`, the Settings' own where none.
pub(super) fn tools_panel_localised(
    folder: &crate::testing::settings::Folder,
    size: egui::Vec2,
    which: Builtin,
    locale: Option<Locale>,
) -> Harness<'static, ToolsPanel> {
    let (_, settings) = Keeper::open(folder.storage());
    let settings = Settings {
        theme: which,
        locale: locale.or(settings.locale),
        ..settings
    };
    let os = OperatingSystem::Mac;
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let mut harness = harness()
        .with_size(size)
        .with_os(os)
        .with_context_setup(move |ctx| ctx.set_os(os))
        .build_eframe(move |cc| {
            let given = Overrides::default();
            let host = FakeHost::on(os);
            let mut bench = made(cc, (&settings, &given), Recents::nowhere(), host, restart);
            // The main window's, which the Tools panel is drawn in, though nothing is open.
            bench.start.shown = false;
            ToolsPanel(bench)
        });
    harness.state_mut().forget_sent();
    harness
}

/// The Tools panel of the Complete workspace on its Effects tab, its workspace's file
/// kept in `folder`'s `workspaces`.
pub(super) fn effects_tab(
    folder: &crate::testing::settings::Folder,
) -> Harness<'static, ToolsPanel> {
    let mut harness = tools_panel(folder);
    let shell = &mut harness.state_mut().shell;
    shell.workspace.files = workspaces::Files::new(folder.0.join("workspaces"));
    let effects = shell.workspace.shown.position("effects").unwrap();
    shell.choose_tab(effects);
    harness.run();
    harness
}

/// Runs one frame with `events` as its input, all of them, as egui-winit hands over
/// what arrived since the last frame.
pub(super) fn frame(
    harness: &mut Harness<'_, Bench>,
    events: impl IntoIterator<Item = egui::Event>,
) {
    harness.input_mut().events.extend(events);
    harness.step();
}

/// [`frame`], the events first handed to the app's `raw_input_hook` as eframe hands it the
/// next frame's input, for what the hook adds to or takes from it (the bench's own call, as
/// a frame ends, has no input to change).
pub(super) fn hooked_frame(
    harness: &mut Harness<'_, Bench>,
    events: impl IntoIterator<Item = egui::Event>,
) {
    let mut input = egui::RawInput {
        events: events.into_iter().collect(),
        ..Default::default()
    };
    let ctx = harness.ctx.clone();
    eframe::App::raw_input_hook(&mut harness.state_mut().app, &ctx, &mut input);
    frame(harness, input.events);
}

pub(super) fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// The Toolbar's rectangle: the topmost toolbar, above the viewer bar and the Browser's.
pub(super) fn toolbar<S>(harness: &Harness<'_, S>) -> egui::Rect {
    let bars = harness
        .query_all_by_role(Role::Toolbar)
        .map(|bar| bar.rect());
    let top = bars.min_by(|a, b| a.top().total_cmp(&b.top()));
    top.expect("the Toolbar")
}

/// The Toolbar's Tools, its last control by default, found in the last frame.
pub(super) fn toolbar_tools<'a>(harness: &'a Harness<'_, Bench>) -> egui_kittest::Node<'a> {
    let bar = toolbar(harness);
    (harness.query_all_by_role_and_label(Role::Button, "Tools"))
        .find(|node| bar.contains(node.rect().center()))
        .expect("the Toolbar's Tools")
}

/// The room the Viewer leaves the photo, in pixels, one a point.
pub(super) fn photo_room(harness: &Harness<'_, Bench>) -> egui::Vec2 {
    let room = harness.state().shell.zoom.room.expect("the photo live");
    egui::vec2(room.bounds.0 as f32, room.bounds.1 as f32)
}

/// The icons the last frame painted inside `rect`, by their textures' names, as
/// `apertrust-ui` names an icon's texture: "icon <file> <pixels>px".
pub(super) fn icons_in(harness: &Harness<'_, Bench>, rect: egui::Rect) -> Vec<String> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if rect.contains_rect(mesh.calc_bounds()) => {
                textures.meta(mesh.texture_id).map(|meta| meta.name.clone())
            }
            _ => None,
        })
        .filter_map(|name| Some(name.strip_prefix("icon ")?.split(' ').next()?.to_owned()))
        .collect()
}

/// The cursors' well's rectangle, on the Toolbar.
pub(super) fn well<S>(harness: &Harness<'_, S>) -> egui::Rect {
    let bar = toolbar(harness);
    let mut groups = harness.query_all_by_role(Role::RadioGroup);
    let well = groups.find(|group| bar.contains(group.rect().center()));
    well.expect("the cursors' well").rect()
}

/// An empty point of the Toolbar: between Redo, the last action at its start, and the
/// cursors' well.
pub(super) fn empty_point(harness: &Harness<'_, Bench>) -> egui::Pos2 {
    // The last button before the well, Auto adjust, whose chevron is drawn beside it.
    let last = harness.get_by_label("Auto adjust options").rect();
    let well = well(harness);
    egui::pos2((last.right() + well.left()) / 2.0, last.center().y)
}

/// Presses `key` with `modifiers` and lets it go, in one frame, as egui-winit hands over
/// a quick press, so that frame's output says what it asked of the window.
pub(super) fn press_in_frame<S>(harness: &mut Harness<'_, S>, modifiers: Modifiers, key: Key) {
    press_keys_in_frame(harness, &[(modifiers, key)]);
}

/// Presses each of `keys`, a modifiers and a key, and lets it go, in one frame, in order:
/// the actions they ask for run in that order.
pub(super) fn press_keys_in_frame<S>(harness: &mut Harness<'_, S>, keys: &[(Modifiers, Key)]) {
    for &(modifiers, key) in keys {
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            });
        }
    }
    harness.step();
}

/// The app on the Mac with its dialogs in `host`, Settings in a window of its own, the
/// photo [`crate::testing::export_again::PHOTO`] open with a history Discard History can
/// clear, and Restart now finding the app to start (`testing::restart::launcher`), from
/// a run with `-d gpu` and `--safe-mode`.
pub(super) type Dialogged = Bench;

pub(super) fn dialogged(host: FakeHost) -> Harness<'static, Dialogged> {
    dialogged_on(OperatingSystem::Mac, host)
}

/// [`dialogged`] on `os`, whose platform decides whether it shows alerts.
pub(super) fn dialogged_on(os: OperatingSystem, host: FakeHost) -> Harness<'static, Dialogged> {
    let restart = |slot| {
        let flags = vec!["-d".into(), "gpu".into()];
        restart::Restart::new(flags, true, slot).finding(crate::testing::restart::launcher)
    };
    let size = egui::vec2(1200.0, 600.0);
    let mut harness = bench_on(os, &Settings::default(), size, 1.0, host, restart);
    let bench = harness.state_mut();
    bench.open_photo_at(crate::testing::export_again::PHOTO);
    let step = crate::testing::history::step(1, &["exposure"], None);
    let through = bench.record.count();
    let history = crate::testing::history::history(through, vec![step], None, None);
    bench.queue(Event::History(history));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The photo's history as the session tells it: `steps` of the person's steps with the End
/// after `end` of them.
pub(super) fn history_ending(harness: &mut Harness<'_, Dialogged>, steps: u64, end: usize) {
    let steps: Vec<_> = (1..=steps)
        .map(|id| crate::testing::history::step(id, &["exposure"], None))
        .collect();
    let bench = harness.state_mut();
    let through = bench.record.count();
    let history = crate::testing::history::history(through, steps, None, None);
    bench.queue(Event::History(apertrust_engine::session::History {
        end,
        ..history
    }));
    harness.run();
}

/// The `Compress` commands sent so far.
pub(super) fn compresses(harness: &Harness<'_, Dialogged>) -> usize {
    (harness.state().commands().iter())
        .filter(|command| matches!(command, Command::Compress { .. }))
        .count()
}

/// The keys of `id`, giving it a key of the test's where it has none.
pub(super) fn keyed(harness: &mut Harness<'_, Dialogged>, id: ActionId) -> actions::Shortcut {
    let shell = &mut harness.state_mut().shell;
    match shell.keymap.keys(id).first() {
        Some(shortcut) => *shortcut,
        None => {
            let shortcut = actions::Shortcut {
                modifiers: Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT,
                key: Key::F13,
            };
            shell.keymap.set(&shell.registry, id, vec![shortcut]);
            shortcut
        }
    }
}

/// Runs `id` as its keys would, giving it a key of the test's where it has none, then a
/// frame.
pub(crate) fn press_action(harness: &mut Harness<'_, Dialogged>, id: ActionId) {
    let shortcut = keyed(harness, id);
    press_in_frame(harness, shortcut.modifiers, shortcut.key);
}

/// Whether the last frame asked the main window to close, or cancelled its close.
pub(super) fn commanded(harness: &Harness<'_, Dialogged>, command: &egui::ViewportCommand) -> bool {
    harness
        .output()
        .viewport_output
        .values()
        .any(|v| v.commands.contains(command))
}

pub(crate) fn closing(harness: &Harness<'_, Dialogged>) -> bool {
    commanded(harness, &egui::ViewportCommand::Close)
}

/// The window's close button pressed, as egui-winit hands it to the next frame.
pub(super) fn press_close_button(harness: &mut Harness<'_, Bench>) {
    let input = harness.input_mut();
    let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
    root.events.push(egui::ViewportEvent::Close);
}

// The alerts (`docs/gui.md`, Dialogs and alerts). The system's alert cannot be shown in
// a test: these drive the app's decisions with a host that records what it is asked and
// is answered as a person would.

/// A host whose platform shows alerts.
pub(super) fn with_alerts() -> FakeHost {
    let host = FakeHost::default();
    host.0.borrow_mut().native_alerts = true;
    host
}

/// A host that draws its alerts, as Linux's does.
pub(super) fn with_drawn_alerts() -> FakeHost {
    let host = with_alerts();
    host.0.borrow_mut().drawn_alerts = true;
    host
}

/// The person answers the alert up, which goes.
pub(crate) fn answer_alert(host: &FakeHost, answer: dialog_host::Answer) {
    let mut hosted = host.0.borrow_mut();
    hosted.answer = Some(answer);
    hosted.alert = None;
}

/// An export of the user's starts running, as the session reports it to the next frame.
pub(super) fn start_export(harness: &mut Harness<'_, Dialogged>) -> apertrust_engine::jobs::JobId {
    let job = crate::testing::jobs::ids(1)[0];
    let event = crate::testing::jobs::added(job, apertrust_engine::jobs::Queue::UserExport, None);
    harness.state().queue(event);
    job
}

/// The export ends, cancelled as the engine reports it to the next frame.
pub(super) fn end_export(harness: &mut Harness<'_, Dialogged>, job: apertrust_engine::jobs::JobId) {
    let event = crate::testing::jobs::ended(job, apertrust_engine::jobs::State::Cancelled, None);
    harness.state().queue(event);
}

pub(super) fn asked_alerts(host: &FakeHost) -> usize {
    host.0.borrow().alerts.len()
}

/// The settings the Export tool left, as the shell keeps them.
pub(super) fn kept(
    harness: &mut Harness<'_, Dialogged>,
    on_conflict: apertrust_export::settings::OnConflict,
) -> export::Values {
    let values = export::Values {
        on_conflict,
        jpeg_quality: 64,
        ..export::Values::default()
    };
    harness.state_mut().shell.kept_export = values.clone();
    values
}

/// A key as egui-winit hands it over: `key` is the logical key, or the physical one
/// where egui has no name for the logical key.
pub(super) fn press(harness: &Harness<'_, Bench>, modifiers: Modifiers, key: Key, physical: Key) {
    harness.event_modifiers(
        egui::Event::Key {
            key,
            physical_key: Some(physical),
            pressed: true,
            repeat: false,
            modifiers,
        },
        modifiers,
    );
}

/// The Toolbar's control named `label`, where it draws one, Collections' Import… aside.
pub(super) fn on_toolbar<'h>(
    harness: &'h Harness<'static, Bench>,
    label: &'h str,
) -> Option<egui_kittest::Node<'h>> {
    let bar = toolbar(harness);
    (harness.query_all_by_label(label)).find(|node| bar.contains(node.rect().center()))
}

/// Shows a person's own workspace, `listed`, whose Toolbar is `list` (decision 92), read
/// from its file in `folder` as the app reads it at its start.
pub(super) fn show_toolbar(
    harness: &mut Harness<'_, Bench>,
    folder: &crate::testing::settings::Folder,
    list: &[&str],
) {
    let files = folder.0.join("workspaces");
    std::fs::create_dir_all(&files).expect("made");
    let list: Vec<String> = list.iter().map(|id| format!("\"{id}\"")).collect();
    let own = format!(
        "toolbar = [{}]\n[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"collections\", \"export\"]\n",
        list.join(", ")
    );
    std::fs::write(files.join("listed.toml"), own).expect("written");
    let (workspaces, warnings) = workspaces::Workspaces::read(Some(&files));
    assert!(warnings.is_empty(), "{warnings:?}");
    let shell = &mut harness.state_mut().shell;
    shell.workspace.workspaces = workspaces;
    shell.switch_workspace("listed");
    harness.run();
}

/// White Balance's picker, as the mirror shows it on and off.
pub(super) const SPOT_PICKER: PhotoModeRef = PhotoModeRef::Tool {
    tool: "white_balance",
    mode: "spot",
};

/// The picker turned on as its button or Light's Pick an area… turns it on
/// ([`App::send_picker`]), shown at once, then a frame drawn.
pub(super) fn spot_on(harness: &mut Harness<'_, Bench>) {
    let ctx = harness.ctx.clone();
    let bench = harness.state_mut();
    let settings = bench.shell.tool_settings.of("white_balance");
    let on = PickerAction::On { area: true };
    let command = pickers::pressed(SPOT_PICKER, on, PickKeys::default(), settings, None);
    bench.send_picker(command, &ctx);
    harness.run();
}

/// The photo's extent, 3:2.
pub(super) const EXTENT: [u32; 2] = [6000, 4000];

/// The bench on `os` in `mode` with a live photo [`EXTENT`] large and its frame, what the
/// app sent so far looked at.
pub(super) fn live(os: OperatingSystem, mode: Mode) -> Harness<'static, Bench> {
    let settings = Settings {
        mode,
        ..Settings::default()
    };
    let mut harness = bench_with(os, &settings);
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The whole photo's rectangle on the screen at Fit, where White Balance's picker on
/// [`live`]'s photo puts its node, which covers the photo area.
pub(super) fn photo_rect() -> egui::Rect {
    let mut harness = live(OperatingSystem::Nix, Mode::Standard);
    spot_on(&mut harness);
    let through = harness.state().record.count();
    let reading = PickerReading {
        through,
        mode: SPOT_PICKER,
        region: DEFAULT_AREA,
        tool: None,
        frame: None,
    };
    let reading = Some(reading);
    harness.state().queue(Event::Picker { through, reading });
    harness.run();
    let node = harness.get_by(|node| node.role() == Role::Group && node.value().is_some());
    node.rect()
}

/// `at` in the photo's coordinates, 0 to 1 across `photo`.
pub(super) fn share(photo: egui::Rect, at: egui::Pos2) -> [f32; 2] {
    let p = (at - photo.min) / photo.size();
    [p.x, p.y]
}

/// Whether `a` and `b` are the same point, to a thousandth of the photo.
pub(super) fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

/// Rotate and Perspective's Adjust photo mode (decision 124).
pub(super) const FREEHAND_ROTATION: PhotoModeRef = PhotoModeRef::Tool {
    tool: "rotate_and_perspective",
    mode: "freehand_rotation",
};

/// The session tells the photo mode on, `on`, through every command sent so far.
pub(super) fn told(harness: &mut Harness<'_, Bench>, on: Option<(PhotoModeRef, PhotoModeKind)>) {
    told_marks(harness, on, Vec::new());
}

/// [`told`], the photo mode on with `marks`.
pub(super) fn told_marks(
    harness: &mut Harness<'_, Bench>,
    on: Option<(PhotoModeRef, PhotoModeKind)>,
    marks: Vec<apertrust_engine::session::photo_modes::Mark>,
) {
    let through = harness.state().record.count();
    let on = on.map(|(mode, kind)| PhotoModeOn {
        mode,
        kind,
        marks,
        reading: None,
    });
    harness.state().queue(Event::PhotoMode { through, on });
    harness.run();
}

/// [`told`] Freehand rotation on.
pub(super) fn told_on(harness: &mut Harness<'_, Bench>) {
    told(harness, Some((FREEHAND_ROTATION, PhotoModeKind::Adjust)));
}

/// The photo mode commands sent since the last look.
pub(super) fn picker_commands(harness: &mut Harness<'_, Bench>) -> Vec<PhotoModeCommand> {
    let commands = harness.state_mut().take_commands();
    (commands.into_iter())
        .filter_map(|command| match command {
            Command::PhotoMode(command) => Some(command),
            _ => None,
        })
        .collect()
}

/// The `Off`s sent since the last look.
pub(super) fn offs(harness: &mut Harness<'_, Bench>) -> usize {
    let commands = harness.state_mut().take_commands();
    let off = Command::PhotoMode(PhotoModeCommand::Off);
    commands.iter().filter(|c| **c == off).count()
}

/// The menu named `name` is open.
pub(super) fn menu_open(harness: &Harness<'_, Bench>, name: &str) -> bool {
    harness.query_by_role_and_label(Role::Menu, name).is_some()
}

/// The name of what has the focus.
pub(super) fn focused_name(harness: &Harness<'_, Bench>) -> String {
    harness
        .get_by(|node| node.is_focused())
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

/// Whether the focus is on a widget inside the dialog named `name`, as screen readers
/// meet it.
pub(super) fn focus_in_dialog<S>(harness: &Harness<'_, S>, name: &str) -> bool {
    let Some(focused) = harness.query_by(|node| node.is_focused()) else {
        return false;
    };
    let mut at = Some(focused.accesskit_node());
    while let Some(node) = at {
        if node.role() == Role::Dialog && node.label().as_deref() == Some(name) {
            return true;
        }
        at = node.parent();
    }
    false
}

/// The line `name` of an open menu, as screen readers read it: whether it is enabled,
/// its keys and whether it is checked.
pub(super) fn menu_line(
    harness: &Harness<'_, Bench>,
    role: Role,
    name: &str,
) -> (bool, Option<String>, Option<Toggled>) {
    let node = harness.get_by_role_and_label(role, name).accesskit_node();
    let keys = node.data().keyboard_shortcut().map(str::to_owned);
    (!node.is_disabled(), keys, node.toggled())
}

/// Alt with the letter key `key` in one frame, as egui-winit sends it: the press, what
/// it typed, if anything, and the release.
pub(super) fn alt(harness: &mut Harness<'_, Bench>, key: Key, typed: Option<&str>) {
    alt_with(harness, Modifiers::ALT, key, typed);
}

pub(super) fn alt_with(
    harness: &mut Harness<'_, Bench>,
    modifiers: Modifiers,
    key: Key,
    typed: Option<&str>,
) {
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    };
    let events = &mut harness.input_mut().events;
    events.push(event(true));
    events.extend(typed.map(|t| egui::Event::Text(t.to_owned())));
    events.push(event(false));
    harness.run();
}
