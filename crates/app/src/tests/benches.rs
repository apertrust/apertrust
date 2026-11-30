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

use super::*;

/// The Default workspace's tabs by place, as the tests choose them: Photos first, which
/// holds Collections, Adjust, which it opens on, and History last
/// (`the_default_workspace_s_tabs_are_where_the_tests_choose_them`).
pub(super) const PHOTOS: usize = 0;
pub(super) const ADJUST: usize = 1;
pub(super) const HISTORY: usize = 6;
pub(super) const COLLECTIONS: usize = PHOTOS;

/// Whether each of the Default workspace's tabs can be chosen, by place.
pub(super) fn default_enabled() -> [bool; layout::MOST_TABS] {
    layout::Workspace::builtin_default().enabled()
}

/// The tools the Default workspace's tab `tab` holds, pinned first.
pub(super) fn default_tools(tab: usize) -> Vec<&'static str> {
    let workspace = layout::Workspace::builtin_default();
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

pub(super) fn read(line: &[&str]) -> Result<Arguments, String> {
    arguments(line.iter().map(OsString::from))
}

/// `photo.ARW`, as the command line gives it: from the folder the app starts in.
pub(super) fn photo_arw() -> Vec<PathBuf> {
    vec![std::path::absolute("photo.ARW").expect("absolute")]
}

/// The library command that tells the session the photos at `paths` opened alone.
pub(super) fn told_alone(paths: &[PathBuf]) -> Command {
    Command::Library(LibraryCommand::Open(Source::Photos(paths.to_vec())))
}

/// The view a way in tells the session: Fit ([`fit_view`]).
pub(super) fn fitted() -> Command {
    Command::View(zoom::Zoomed::FIT.view())
}

/// A list of the commands sent, numbered from 1, and what sends to it.
pub(super) fn sender(sent: &mut Vec<Command>) -> impl FnMut(Command) -> u64 + '_ {
    |command| {
        sent.push(command);
        sent.len() as u64
    }
}

/// The zoom of a route that fits it or keeps it, where the test looks at the rest:
/// 100% off the middle.
pub(super) fn any_zoom() -> zoom::Zoomed {
    zoom::Zoomed {
        scale: zoom::Scale::Factor(1.0),
        centre: [0.3, 0.7],
    }
}

pub(super) fn listed(open: u64, names: &[&str], done: bool) -> Event {
    let cell = |name: &&str| apertrust_engine::session::library::Photo {
        name: (*name).to_owned(),
        size: 1,
        modified: None,
        edit: EditState::None,
        rating: Default::default(),
        fields: Default::default(),
    };
    let photos = names.iter().map(cell).collect();
    Event::Library(LibraryEvent::Listed { open, photos, done })
}

pub(super) fn folder_opened(open: u64, folder: &Path) -> Event {
    Event::Library(LibraryEvent::Opened {
        open,
        name: folder.file_name().unwrap().to_string_lossy().into_owned(),
        folder: folder.to_owned(),
    })
}

/// The folder `AT` open with `R0001176.DNG` active, opening as a click in the
/// Browser opens it, its subfolders `New 1`, empty, and `Day 2`.
pub(super) fn at_with_its_photo() -> (Mirror, Vec<Command>, Remembered, PathBuf) {
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let at = PathBuf::from("/photos/AT");
    open_folder(at.clone(), &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &at));
    m.apply(listed(1, &["R0001175.DNG", "R0001176.DNG"], true));
    open_listed(at.join("R0001176.DNG"), &mut m, &mut sender(&mut sent));
    let mut remembered = Remembered::default();
    remembered.remember(&m);
    (m, sent, remembered, at)
}

/// The photo the Viewer shows, open or opening.
pub(super) fn photo_shown(m: &Mirror) -> Option<&Path> {
    m.photo.asked()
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
    use apertrust_tools::processing::orientation::{FLIP, ORIENTATION, SWAP_XY, shown_bits};
    let mut values = photo_values(0.0, through);
    let flip = (values.tools.iter_mut())
        .find(|state| state.tool == FLIP)
        .expect("Orientation");
    flip.hidden = hidden;
    for control in flip.controls.iter_mut() {
        if control.control == ORIENTATION {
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
    shell.room = Some(zoom::Room {
        extent,
        bounds: (2400, 1600),
    });
    shell.follow_photo(
        mirror,
        (0, apertrust_engine::view::View::default()),
        (2400, 1600),
    );
}

/// What was open last: the root `/photos/Wedding`, with the folder of its tree and the
/// photo given.
pub(super) fn kept_last(folder: Option<&str>, photo: Option<&str>) -> recents::Last {
    let root = PathBuf::from("/photos/Wedding");
    recents::Last {
        kind: recents::OpenKind::Folder,
        folder: folder.map(|folder| root.join(folder)),
        path: root,
        photo: photo.map(str::to_owned),
    }
}

pub(super) fn last(photo: Option<&str>) -> recents::Last {
    kept_last(None, photo)
}

/// The Tools panel as the app draws it with a photo open, Exposure untouched in the
/// mirror: what Scopes asks for applied to the shell, what the session is asked to
/// count sent as `App::ui` sends it, and the settings kept as the app's frame keeps
/// them.
pub(super) struct Side {
    pub(super) shell: Shell,
    pub(super) keeper: Keeper,
    /// Its photo open and live, its readings in its `scopes`.
    pub(super) mirror: Mirror,
    pub(super) sent: Vec<Command>,
}

/// The Tools panel with the settings in `folder`.
pub(super) fn side(folder: &crate::testing::settings::Folder) -> Harness<'static, Side> {
    use apertrust_engine::session::{ControlState, ToolState};

    let (keeper, settings) = Keeper::open(folder.storage());
    let exposure = apertrust_tools::TOOLS
        .iter()
        .find(|tool| tool.definition().tool.id == "exposure")
        .expect("Exposure is built in")
        .definition();
    let untouched = ToolState {
        tool: exposure.tool.id,
        always_on: exposure.always_on,
        off: false,
        enabled: true,
        edited: false,
        hidden: false,
        controls: exposure
            .controls
            .iter()
            .map(|control| ControlState {
                control: control.id,
                value: control.default(),
                default: control.default(),
                mark: None,
                available: true,
                options: Vec::new(),
                range: None,
                visible: true,
                label_value: None,
            })
            .collect(),
        presets: Vec::new(),
        views: Vec::new(),
        computed: Vec::new(),
        readouts: Vec::new(),
        actions: Vec::new(),
        warnings: Vec::new(),
    };
    let mut mirror = crate::testing::mirror::mirror();
    mirror.apply(Event::Opened(crate::testing::mirror::photo(1)));
    mirror.apply(Event::Values(Values {
        tools: vec![untouched],
        settings: Vec::new(),
        edited: false,
        through: 1,
        extent: [84, 62],
        live: true,
        styles: Vec::new(),
    }));
    Harness::builder()
        .with_size(egui::vec2(360.0, 700.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, side: &mut Side| {
                let ctx = ui.ctx().clone();
                let state = side.shell.state(&ctx, true, false);
                if let Some(id) = side.shell.tab_bar(ui, &state, &[]) {
                    side.shell.run(id, &state, &ctx, &[]);
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                let shell = &side.shell;
                let panels = tools::Panels::default();
                let (settings, words) = (shell.to_settings(&ctx), translator(&ctx));
                let mut commands = Vec::new();
                let mut cx = utility::Context {
                    mirror: Some(&side.mirror),
                    settings: &settings,
                    words: &words,
                    commands: &mut commands,
                };
                let (scopes, _, _, _) = panel_body(
                    ui,
                    shell,
                    &mut cx,
                    &state,
                    &panels,
                    false,
                    true,
                    None,
                    &tools::Pickers::NONE,
                    &mut |_, _, _| {},
                );
                for change in scopes {
                    side.shell.scopes_change(change);
                }
                let wanted = side.shell.scopes_wanted();
                side.sent.extend(side.mirror.scopes.ask(wanted));
                keep(&mut side.shell, &mut side.keeper, &ctx, true);
            },
            Side {
                shell: Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac),
                keeper,
                mirror,
                sent: Vec::new(),
            },
        )
}

/// The Tools panel's editing tab as the app draws it from its mirror ([`edit_tab`]),
/// the mirror fed events by the test. With nothing to edit, a frame may change only the
/// sections' own state.
pub(super) struct Editing {
    pub(super) shell: Shell,
    pub(super) mirror: Mirror,
    /// What the History section asked for, on the History tab.
    pub(super) history: Vec<history::Action>,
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
    let state = State {
        editable: takes,
        compress: options.compress,
        truncate: options.truncate,
        discard: options.discard,
        ..shell.state(ctx, open, takes && mirror.resettable())
    };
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
    Harness::builder()
        // Tall enough for every section of a tab to be laid out.
        .with_size(egui::vec2(360.0, 6000.0))
        // egui's warning of two widgets with one id, drawn in a glyph the theme's fonts
        // lack, fails these tests: every tool's section keeps ids of its own.
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, editing: &mut Editing| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let panels = tools::Panels::default();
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
                        Change::Toggle { .. } | Change::Tab { .. } | Change::Group { .. }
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
        harness.get_by_role_and_label(Role::Button, &title);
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

/// The Tools panel as `App::tools_panel` draws it, its tab bar with every tab in sight:
/// a tab clicked runs its action, and what the History section asks for is carried
/// out as the app does ([`Shell::history_asked`]), the commands it sends kept in
/// `sent`.
pub(super) fn tools_panel(folder: &crate::testing::settings::Folder) -> Harness<'static, Editing> {
    tools_panel_in(folder, egui::vec2(560.0, 3000.0), Theme::default())
}

/// [`tools_panel`] at `size`, in `theme`.
pub(super) fn tools_panel_in(
    folder: &crate::testing::settings::Folder,
    size: egui::Vec2,
    theme: Theme,
) -> Harness<'static, Editing> {
    let (_, settings) = Keeper::open(folder.storage());
    Harness::builder()
        .with_size(size)
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, theme.clone()))
        .build_ui_state(
            |ui, editing: &mut Editing| {
                let ctx = ui.ctx().clone();
                let state = editing.shell.state(&ctx, false, false);
                let changing = editing.shell.hidden_changing(editing.mirror.edited());
                if let Some(id) = editing.shell.tab_bar(ui, &state, &changing) {
                    editing.shell.run(id, &state, &ctx, &[]);
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                editing.shell.announce(ui);
                let panels = tools::Panels::default();
                let (shell, mirror) = (&editing.shell, &editing.mirror);
                let revealed = shell.revealing();
                let (settings, state) = editing_state(&ctx, shell, mirror);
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
                if revealed {
                    editing.shell.reveal = None;
                }
                editing.sent.extend(tab.commands);
                editing.changes.extend(tab.changes);
                editing.history.extend(tab.history.iter().copied());
                editing.shell.history_asked(tab.pressed, &tab.history, &ctx);
                let (history, photo) = (
                    editing.mirror.history.as_ref(),
                    editing.mirror.photo.asked(),
                );
                let step = (editing.shell).step_menu(&ctx, &tab.history, history, &state, photo);
                editing.sent.extend(step);
                editing.shell.layout_asked(&state, &ctx);
            },
            Editing {
                shell: Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac),
                mirror: crate::testing::mirror::mirror(),
                history: Vec::new(),
                sent: Vec::new(),
                changes: Vec::new(),
            },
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
    let (workspace, _) = layout::Workspaces::builtin().open(layout::ESSENTIALS);
    shell.open_workspace(workspace);
    shell
}

/// The id of the tab the Tools panel shows.
pub(super) fn shown_id(shell: &Shell) -> &str {
    shell.shown_tab().map_or("", |tab| tab.id.as_str())
}

/// The Tools panel of the Default workspace on its Effects tab, its workspace's file
/// kept in `folder`'s `workspaces`.
pub(super) fn effects_tab(folder: &crate::testing::settings::Folder) -> Harness<'static, Editing> {
    let mut harness = tools_panel(folder);
    let shell = &mut harness.state_mut().shell;
    shell.workspace_files = layout::Files::new(folder.0.join("workspaces"));
    let effects = shell.workspace.position("effects").unwrap();
    shell.choose_tab(effects);
    harness.run();
    harness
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

/// White balance's cursor (decision 104).
pub(super) const SPOT: cursors::Cursor = cursors::Cursor {
    owner: cursors::Owner::Tool("temperature"),
    id: "spot",
};

/// A shell with a live photo in [`ZOOM_ROOM`] at `zoomed`, and a context to run its
/// actions in.
pub(super) fn zoomed_shell(zoomed: zoom::Zoomed) -> (Shell, egui::Context) {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.room = Some(ZOOM_ROOM);
    shell.zoom = zoomed;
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
    Harness::builder()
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
                let (keymap, asked) = (&thumbnail.shell.keymap, Some(&*thumbnail.asked));
                let chosen = context_popup(&ctx, id, opened, keymap, &state, asked);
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

/// The window as the app's frame lays out the Tools panel, with its tab bar, the
/// Browser, with `count` photos, and the Viewer; what the browser bar and the tab bar's
/// ⋮ choose runs as the app runs it, and each edge resizes its panel as the app keeps
/// it. The rects are each part's, as the last frame laid them out.
pub(super) struct Window {
    pub(super) shell: Shell,
    pub(super) count: usize,
    pub(super) side: egui::Rect,
    pub(super) browser: egui::Rect,
    pub(super) viewer: egui::Rect,
}

pub(super) fn window(settings: &Settings, count: usize) -> Harness<'static, Window> {
    window_in(settings, count, egui::vec2(1400.0, 900.0))
}

/// [`window`] `size` points in size.
pub(super) fn window_in(
    settings: &Settings,
    count: usize,
    size: egui::Vec2,
) -> Harness<'static, Window> {
    Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            registry_keys_only(ctx);
        })
        .build_ui_state(
            |ui, window: &mut Window| {
                let ctx = ui.ctx().clone();
                let shell = &mut window.shell;
                let state = shell.state(&ctx, false, false);
                let name = tr(&ctx, "tools-panel-width");
                let panel_edge = shell.panel_edge(&ctx, ui.available_width(), &name);
                let fill = egui::Frame::NONE.fill(theme(&ctx).colors.panel);
                let side = (shell.panel_frame(panel_edge.width(&ctx)))
                    .frame(fill)
                    .show(ui, |ui| shell.tab_bar(ui, &state, &[]));
                window.side = side.response.rect;
                if let Some(id) = side.inner {
                    shell.run(id, &state, &ctx, &[]);
                }
                let browser = shell.browser;
                let (frame, edge, lines) = shell.browser_frame(&ctx);
                let names: Vec<String> = (0..window.count)
                    .map(|i| format!("IMG_{i:04}.ARW"))
                    .collect();
                let panel = frame.show(ui, |ui| {
                    let thumb = |i: usize| Thumb {
                        name: &names[i],
                        edited: false,
                        status: None,
                        selected: false,
                        picture: None,
                        no_preview: false,
                        rating: None,
                    };
                    Browser::new(names.len(), None, thumb)
                        .sort(browser.sort)
                        .size(browser.thumbnails)
                        .lines(lines)
                        .position(browser.position)
                        .labels(browser.labels)
                        .show(ui)
                        .bar
                });
                let surround = theme(&ctx).colors.photo_surround;
                let viewer = egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(surround))
                    .show(ui, |_| {});
                (window.browser, window.viewer) = (panel.response.rect, viewer.response.rect);
                if let Some(action) = panel_edge.show(ui, window.side) {
                    shell.resize_panel(action);
                }
                if let Some(action) = edge.show(ui, panel.response.rect) {
                    shell.resize_browser(action);
                }
                if let Some(chosen) = panel.inner {
                    let state = State {
                        shown: !names.is_empty(),
                        ..shell.state(&ctx, false, false)
                    };
                    shell.run(ActionId(chosen.id()), &state, &ctx, &[]);
                }
            },
            Window {
                shell: Shell::new(settings, Locale::EnGb, OperatingSystem::Mac),
                count,
                side: egui::Rect::NOTHING,
                browser: egui::Rect::NOTHING,
                viewer: egui::Rect::NOTHING,
            },
        )
}

/// Runs a frame of `ctx` with `input`, without a painter to take the font atlas.
pub(super) fn run_frame(ctx: &egui::Context, input: egui::RawInput, f: impl FnMut(&mut egui::Ui)) {
    ctx.run_ui(input, f).textures_delta.clear();
}

/// The shell as `state.toml` keeping `tab` as the Default workspace's opens it.
pub(super) fn opened_on(tab: &str) -> Shell {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.recents.set_tab(layout::DEFAULT, tab);
    shell.open_workspace(layout::Workspace::builtin_default());
    shell
}

/// The Default workspace's Adjust shown, Open one processing tool at a time `on` or
/// off, with White balance there and Grain, in Effects, open, and Scopes open as
/// declared.
pub(super) fn one_tool_at_a_time(on: bool) -> Shell {
    let settings = Settings {
        single_tool: on,
        ..Settings::default()
    };
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    shell.open_workspace(layout::Workspace::builtin_default());
    shell.choose_tab(ADJUST);
    for tool in ["temperature", "grain"] {
        shell.sections.insert(tool.to_owned(), true);
    }
    shell
}

/// The tab `state.toml` keeps for the workspace.
pub(super) fn kept_tab(shell: &Shell) -> Option<&str> {
    shell.recents.tab(&shell.workspace.id)
}

/// The shell as the app's frame runs it, without the engine, which `App` needs a GPU
/// for: the keys read first, then the Toolbar, the Tools panel's tabs and a section,
/// the settings dialog, then what the keys and clicks asked for, Open…'s dialog, which a
/// stand-in for the person answers, and last what was dropped onto the window.
pub(super) struct Bench {
    pub(super) shell: Shell,
    pub(super) photo: bool,
    pub(super) edited: bool,
    /// Whether a folder or a photo is open, as the app's mirror says: File › Close's.
    pub(super) anything_open: bool,
    /// The photo's history, as the app's mirror holds it: what Undo and Redo would do.
    pub(super) history: Option<apertrust_engine::session::History>,
    /// The active photo's rating where it takes one, as the app's mirror gives it.
    pub(super) rating: Option<apertrust_engine::session::Rating>,
    /// Every action the keys asked for that could run.
    pub(super) pressed: Vec<ActionId>,
    /// The hold actions held in the last frame.
    pub(super) held: Vec<ActionId>,
    /// Every action chosen in the menu button's menu.
    pub(super) chosen: Vec<ActionId>,
    /// The commands sent to the session.
    pub(super) commands: Vec<Command>,
    pub(super) peeking: bool,
    /// The Toolbar's and the Tools panel's rectangles, the regions F6 goes through.
    pub(super) regions: Vec<egui::Rect>,
    /// The room the window's buttons take where the Toolbar is the title bar.
    pub(super) title_bar: Option<f32>,
    /// Whether the Toolbar draws the caption buttons, and the window is maximised.
    pub(super) caption: Option<bool>,
    /// The window's platform, as the Toolbar's gestures see it.
    pub(super) system: Stub,
    /// The open dialog, as Open… sees it.
    pub(super) dialog: Person,
    /// The dialog host, which shows Settings in its platform's form.
    pub(super) dialogs: dialog_host::AppDialogs,
    pub(super) host: FakeHost,
    /// What was dropped, while it is looked at.
    pub(super) drops: dropped::Drops,
    /// The files the system asked the app to open, and the command line's paths, while
    /// they are looked at.
    pub(super) opened: dropped::Drops,
    /// Each drop or Open… that opened nothing: the path it names, and why.
    pub(super) refused: Vec<(PathBuf, dropped::Refusal)>,
    /// What the app's mirror makes of what opens, through `open_alone` and
    /// `open_folder`, as `carry_out_opening` opens it.
    pub(super) mirror: Mirror,
    /// The alert up, and what each refusal's asking of it came to.
    pub(super) alerts: alerts::Alerts,
    pub(super) asked: Vec<dialog_host::Ask>,
    /// The Export tool, which the Photos tab draws after Collections, as the app's
    /// does.
    pub(super) export: export::Export,
    /// The commands a task window sent the session, through its own sender.
    pub(super) task_sent: std::rc::Rc<std::cell::RefCell<Vec<Command>>>,
    /// Whether the window is the start window, as `App::start` says it is shown.
    pub(super) start_shown: bool,
}

/// A task window's sender that records what it sends in `sent`, numbering from 1.
pub(super) fn recording(sent: &std::rc::Rc<std::cell::RefCell<Vec<Command>>>) -> task::Sender {
    let sent = std::rc::Rc::clone(sent);
    Box::new(move |command| {
        let mut sent = sent.borrow_mut();
        sent.push(command);
        sent.len() as u64
    })
}

/// A stand-in for the open dialog and the person answering it: `answer` is what they
/// will choose, raws or a folder, or None to cancel, and None while they have not
/// answered yet; `asked` holds the folder of every dialog asked for, a second over the
/// first too.
#[derive(Default)]
pub(super) struct Person {
    pub(super) asking: bool,
    pub(super) answer: Option<Option<Vec<PathBuf>>>,
    pub(super) asked: Vec<Option<PathBuf>>,
    /// What each dialog asked for, a raw or a folder.
    pub(super) picks: Vec<dialogs::Pick>,
    pick: Option<dialogs::Pick>,
}

impl dialogs::OpenDialog for Person {
    fn asking(&self) -> bool {
        self.asking
    }

    fn ask(&mut self, pick: dialogs::Pick, folder: Option<&Path>) {
        self.asking = true;
        self.pick = Some(pick.clone());
        self.picks.push(pick);
        self.asked.push(folder.map(Path::to_owned));
    }

    fn chosen(&mut self) -> Option<dialogs::Chosen> {
        if !self.asking {
            return None;
        }
        let answer = self.answer.take()?;
        self.asking = false;
        let pick = self.pick.take()?;
        answer.map(|paths| dialogs::Chosen { pick, paths })
    }
}

/// A stand-in for the window's platform: its double-click setting, and whether it
/// moves and zooms the window itself (`native`), else egui's `StartDrag` and
/// `Maximized` do; `drags` and `zooms` count what was asked of it, and `menus` holds
/// where the window's menu was asked for.
pub(super) struct Stub {
    pub(super) double_click: DoubleClick,
    pub(super) native: bool,
    pub(super) drags: usize,
    pub(super) zooms: usize,
    pub(super) menus: Vec<egui::Pos2>,
}

impl WindowControl for Stub {
    fn double_click(&self) -> DoubleClick {
        self.double_click
    }

    fn zoom(&mut self) -> bool {
        self.zooms += 1;
        self.native
    }

    fn drag(&mut self) -> bool {
        self.drags += 1;
        self.native
    }

    fn menu(&mut self, at: egui::Pos2) {
        self.menus.push(at);
    }
}

pub(super) fn bench(os: OperatingSystem) -> Harness<'static, Bench> {
    bench_with(os, &Settings::default())
}

/// The bench with the shell as `settings` leave it.
pub(super) fn bench_with(os: OperatingSystem, settings: &Settings) -> Harness<'static, Bench> {
    let size = egui::vec2(1200.0, 600.0);
    bench_in(os, settings, size, Theme::default(), 1.0)
}

/// The bench `size` points large, in `theme`, at `scale` pixels a point.
#[expect(
    clippy::too_many_lines,
    reason = "the bench's Shell, made field by field as App::new makes it; #896 drives the real frame instead"
)]
pub(super) fn bench_in(
    os: OperatingSystem,
    settings: &Settings,
    size: egui::Vec2,
    theme: Theme,
    scale: f32,
) -> Harness<'static, Bench> {
    let host = FakeHost::on(os);
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_os(os)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, theme.clone());
            registry_keys_only(ctx);
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, bench: &mut Bench| {
                let ctx = ui.ctx().clone();
                // As `App::logic` words them before each frame.
                let tools = apertrust_tools::TOOLS;
                let words = translator(&ctx);
                bench.shell.steps = history::steps(bench.history.as_ref(), tools, &words);
                let state = bench.state(&ctx);
                bench.shell.access_key(&ctx, &state);
                let keys = actions::read(&ctx, &bench.shell.keymap, &state);
                bench.shell.close_menu(&keys.pressed);
                bench.pressed.extend(&keys.pressed);
                bench.held.clone_from(&keys.held);
                // A held borrows Pan, as `App::ui` reads it.
                (bench.shell.cursors).hold_pan(keys.held.contains(&ActionId::CURSOR_PAN));
                // The well follows the picker on, as `App::logic` has it.
                bench.shell.follow_picker(&bench.mirror, &words);
                let keyed = keys.pressed.len();
                let mut run = keys.pressed;
                let top = ui.scope(|ui| {
                    let (title_bar, caption) = (bench.title_bar, bench.caption);
                    let shell = &bench.shell;
                    customise_dialog(ui, shell, |ui| {
                        shell.toolbar(ui, &state, SaveState::None, title_bar, caption, &[])
                    })
                });
                let mut window = None;
                let mut asked = None;
                let mut edited = None;
                match top.inner {
                    Some(FromToolbar::Action(id)) => run.push(id),
                    Some(FromToolbar::Edit(edit)) => edited = Some(edit),
                    Some(FromToolbar::Window(gesture)) => window = Some(gesture),
                    Some(FromToolbar::Menu(menu)) => asked = Some(menu),
                    Some(FromToolbar::Cursor(cursor)) => bench.shell.choose_cursor(cursor, &ctx),
                    Some(FromToolbar::CursorAgain(cursor)) => {
                        let active = bench.mirror.pickers.active();
                        if bench.shell.cursors.again(cursor, active) {
                            bench.picker_off();
                        }
                    }
                    Some(FromToolbar::Jobs | FromToolbar::NotSaved) | None => {}
                }
                run.extend(bench.shell.toolbar_menu(&ctx, asked, &state));
                run.extend(bench.shell.customise(&ctx, edited, &state));
                bench.shell.scrim(&ctx, top.response.rect);
                // The card's live region, as `App::ui` draws it after the Toolbar.
                let card = (bench.shell.card.as_ref()).map(|card| card.words(&words));
                let said = card.as_deref().unwrap_or_default();
                import::cards::said_region(ui, top.response.rect.left_bottom(), said);
                let name = tr(&ctx, "tools-panel-width");
                let edge = bench.shell.panel_edge(&ctx, ui.available_width(), &name);
                let width = edge.width(&ctx);
                let covered = bench.shell.inside.is_some();
                let side = ui.scope(|ui| {
                    hide_from_readers(ui, covered);
                    ui.set_width(width);
                    let state = bench.shell.state(&ctx, false, false);
                    let tab = bench.shell.tab_bar(ui, &state, &[]);
                    if bench.shell.panel_tab == PHOTOS {
                        // As `App::tools_panel` draws it: Collections, then the Export
                        // tool.
                        let revealed = bench.shell.revealing();
                        let shown = ExportShown {
                            head: tools::Head {
                                open: bench.shell.section_open(&export::definition().tool),
                                ..tools::Head::default()
                            },
                            shown: export::Shown {
                                summary: export::SUMMARY_OPEN,
                                photo: if bench.photo {
                                    export::Photo::Ready {
                                        name: "IMG_2041.ARW".to_owned(),
                                    }
                                } else {
                                    export::Photo::None
                                },
                                others: export::Others::default(),
                                jobs: export::Jobs::default(),
                            },
                            reveal: revealed && bench.shell.reveal == Some(export::ID),
                        };
                        let collections_keys = library::Keys::default();
                        let card =
                            (bench.shell.card.as_ref()).map(|card| card.words(&translator(&ctx)));
                        let mut collections = library::Collections {
                            folder: &folder::Folder::None,
                            root: None,
                            counts: &HashMap::new(),
                            recent: &[],
                            open: bench.shell.collections_open(),
                            tree: &BTreeMap::new(),
                            inside: &HashMap::new(),
                            keys: &collections_keys,
                            home: None,
                            import: true,
                            card: card.as_deref(),
                        };
                        let (mirror, settings) =
                            (crate::testing::mirror::mirror(), Settings::default());
                        let (words, mut commands) = (translator(&ctx), Vec::new());
                        let mut cx = utility::Context {
                            mirror: Some(&mirror),
                            settings: &settings,
                            words: &words,
                            commands: &mut commands,
                        };
                        let export = &mut bench.export;
                        let mut shown = PhotosShown {
                            collections: tools::Head::default(),
                            styles: None,
                            metadata: None,
                            info: None,
                            export: Some(shown),
                        };
                        let no_titles = |id: &str| id.to_owned();
                        let kept = styles::tool::Kept::default();
                        let mut styles = styles::tool::StylesTool {
                            listed: &[],
                            applied: None,
                            kept: &kept,
                            unavailable: None,
                            titles: &no_titles,
                            alerts: true,
                            photos: 1,
                            clearable: true,
                            custom: true,
                        };
                        let mut metadata_tool = metadata::Metadata::new(metadata::View::default());
                        let mut drawn = PhotosDrawn::default();
                        PanelBody::new().show(ui, |ui| {
                            for id in [library::ID, export::ID] {
                                let out = &mut drawn;
                                let tools = PhotosTools {
                                    collections: &mut collections,
                                    styles: &mut styles,
                                    metadata: &mut metadata_tool,
                                    export: &mut *export,
                                };
                                photos_tool(ui, id, &mut cx, tools, &mut shown, out);
                            }
                        });
                        let drawn = drawn.export;
                        if revealed {
                            bench.shell.reveal = None;
                        }
                        if drawn.toggle {
                            bench
                                .shell
                                .toggle_section(&export::definition().tool, false);
                        }
                        return tab;
                    }
                    let out = Section::new("Exposure", true)
                        .edits()
                        .peek(keys.held.contains(&ActionId::PEEK))
                        .show(ui, |ui| {
                            SliderRow::new("Brightness", 0.0, -100.0..=100.0).show(ui);
                        });
                    bench.peeking = out.peeking;
                    tab
                });
                run.extend(side.inner);
                // A task inside the main window, as `App::ui` draws it.
                let jobs = &mut bench.mirror.jobs;
                bench.shell.show_inside(&ctx, top.response.rect, jobs);
                bench.shell.about.show(&ctx);
                let chosen = bench.shell.popups(&ctx);
                bench.chosen.extend(chosen);
                run.extend(chosen);
                bench.regions = vec![top.response.rect, side.response.rect];
                // The keys first, about the pointer, as `App::ui` runs them.
                let pointed = bench.shell.pointed;
                for (at, id) in run.into_iter().enumerate() {
                    bench.shell.pointed = pointed.filter(|_| at < keyed);
                    let state = bench.state(&ctx);
                    let regions = bench.regions.clone();
                    let command = bench.shell.run(id, &state, &ctx, &regions);
                    bench.commands.extend(command);
                }
                bench.shell.pointed = pointed;
                // Another cursor chosen ends a tool's picker, and a picker cursor turns
                // its picker on, as `App::follow_chosen_cursor` has it.
                let active = bench.mirror.pickers.active();
                if bench.shell.cursors.ends(active) {
                    bench.picker_off();
                }
                if let Some(picker) = bench.shell.cursors.asked_picker(active) {
                    bench.picker_on(picker);
                }
                // Settings asked for goes to the host, as `run_action` hands it on.
                if std::mem::take(&mut bench.shell.settings) {
                    let (keeper, _) = Keeper::nowhere();
                    let close = ctx.os() != OperatingSystem::Mac;
                    let settings = settings_dialog::Settings::new(&keeper, close);
                    bench.dialogs.open(settings, None, &ctx);
                }
                // A task asked for opens in its window or inside the main window, as
                // `App::open_task` opens it, its commands recorded; still, as with
                // reduced motion.
                if let Some(content) = bench.shell.task.take() {
                    let send = recording(&bench.task_sent);
                    let chosen = bench.shell.import_opens;
                    match task::presentation(chosen, false, bench.start_shown) {
                        task::Presentation::Window => {
                            let window = bench.shell.task_window(content, send, &ctx);
                            bench.dialogs.open(window, None, &ctx);
                        }
                        task::Presentation::Inside => {
                            bench.dialogs.close_modeless();
                            bench.shell.open_inside(content, send, true, &ctx);
                        }
                    }
                }
                let state = bench.state(&ctx);
                bench.shell.open_menu(&ctx, &state);
                let asked = if std::mem::take(&mut bench.shell.open) {
                    Some(dialogs::Pick::Files)
                } else if std::mem::take(&mut bench.shell.open_folder) {
                    Some(dialogs::Pick::Folder)
                } else {
                    bench.shell.locate.take().map(dialogs::Pick::Locate)
                };
                let pictures = || Some(PathBuf::from("Pictures"));
                // The app's own start and answer, `App` needing a session and a GPU.
                let start = dialogs::locate_start(asked.as_ref());
                let folder = || start.unwrap_or_else(pictures);
                // What Open… or a drop opens, or the alert asked, as `carry_out_opening`.
                let carry_out = |bench: &mut Bench, opening: crate::Opening| match opening {
                    Ok(chosen) => {
                        let commands = &mut bench.commands;
                        let send = &mut |command| {
                            commands.push(command);
                            commands.len() as u64
                        };
                        let (zoom, mirror) = (&mut bench.shell.zoom, &mut bench.mirror);
                        // A folder as `App::open_folder` opens it, a way in.
                        let (way_in, remembered) =
                            (FolderChange::WayIn, &mut Remembered::default());
                        match chosen {
                            Opens::Photos(paths) => open_alone(paths, zoom, mirror, send),
                            Opens::Folder(path) => {
                                change_folder(path, way_in, None, remembered, zoom, mirror, send)
                            }
                        }
                    }
                    Err((path, why)) => {
                        let request = alerts::refused_request(&ctx, &file_name(&path), why);
                        let purpose = alerts::Purpose::Refused;
                        bench.asked.push(bench.alerts.ask(
                            &mut bench.dialogs,
                            purpose,
                            &request,
                            &ctx,
                        ));
                        bench.refused.push((path, why));
                    }
                };
                let chosen = dialogs::open(&mut bench.dialog, asked, folder);
                if let Some(opening) = chosen.and_then(|c| answered(&mut bench.shell, c)) {
                    carry_out(bench, opening);
                }
                let modal = bench.state(&ctx).modal;
                if let Some(dropped) = bench.drops.looked().filter(|_| !modal) {
                    carry_out(bench, dropped_opens(dropped));
                }
                bench.drops.take(&ctx, modal);
                if !modal && let Some(opened) = bench.opened.looked() {
                    carry_out(bench, dropped_opens(opened));
                }
                if let Some(gesture) = window {
                    run_title_bar(gesture, &ctx, &mut bench.system);
                }
                // Who has the keys for the next frame's Escape, last, as `App::ui`.
                let panel = bench.regions[1];
                bench.shell.find_keys(&ctx, panel);
            },
            Bench {
                shell: Shell::new(settings, Locale::EnGb, os),
                photo: true,
                edited: false,
                anything_open: false,
                history: None,
                rating: None,
                pressed: Vec::new(),
                held: Vec::new(),
                chosen: Vec::new(),
                commands: Vec::new(),
                peeking: false,
                regions: Vec::new(),
                title_bar: None,
                caption: None,
                system: Stub {
                    double_click: DoubleClick::Zoom,
                    native: false,
                    drags: 0,
                    zooms: 0,
                    menus: Vec::new(),
                },
                dialog: Person::default(),
                dialogs: dialog_host::AppDialogs::new(host.clone()),
                host,
                drops: dropped::Drops::default(),
                opened: dropped::Drops::default(),
                refused: Vec::new(),
                mirror: crate::testing::mirror::mirror(),
                alerts: alerts::Alerts::default(),
                asked: Vec::new(),
                export: export::Export::new(export::Values::default()),
                task_sent: std::rc::Rc::default(),
                start_shown: false,
            },
        )
}

impl Bench {
    /// Sends `On` for `picker` as its button sends it, from the area it holds, shown at
    /// once as `App::send_picker` shows it.
    fn picker_on(&mut self, picker: PickerRef) {
        let PickerRef::Tool { tool, .. } = picker else {
            return;
        };
        let on = PickerAction::On { area: true };
        let settings = self.shell.tool_settings.of(tool);
        let command = pickers::pressed(picker, on, PickKeys::default(), settings);
        self.commands.push(Command::Picker(command));
        let number = self.commands.len() as u64;
        self.mirror.pickers.asked(number, Some((picker, true)));
    }

    /// Sends `Off` for the picker on, shown at once as `App::send_picker` shows it.
    fn picker_off(&mut self) {
        self.commands.push(Command::Picker(PickerCommand::Off));
        let number = self.commands.len() as u64;
        self.mirror.pickers.asked(number, None);
        self.shell.cursors.ending(number, cursors::Ended::Asked);
    }

    /// The actions' availability, the shell's with the host's dialog, as the app has it.
    pub(super) fn state(&self, ctx: &egui::Context) -> State {
        let history = self.history.as_ref();
        let shell = State {
            opened: self.anything_open,
            undo: history.is_some_and(|h| h.undo.is_some()),
            redo: history.is_some_and(|h| h.redo.is_some()),
            rating: self.rating,
            // As `App::shell_state` has them, from the mirror and the edit copied.
            copy: styles::can_copy(&self.mirror, 0),
            apply: styles::can_apply(self.shell.copied.as_ref(), &self.mirror),
            photos: (self.mirror.selected_count()).max(usize::from(self.photo)),
            ..self.shell.state(ctx, self.photo, self.edited)
        };
        // The open dialog asking and an alert up, as `App::asking_modal`.
        let asking = self.dialog.asking || self.alerts.pending().is_some();
        with_dialogs(shell, asking, self.dialogs.shown())
    }

    /// Whether Settings is open in the host.
    pub(super) fn settings_open(&self) -> bool {
        let hosted = self.host.0.borrow();
        hosted.shown.is_some() && !hosted.settings.is_empty()
    }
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

pub(super) fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// An empty point of the Toolbar: between Redo, the last action at its start, and the
/// cursors' well.
pub(super) fn empty_point(harness: &Harness<'_, Bench>) -> egui::Pos2 {
    let redo = harness.get_by_label("Redo").rect();
    let well = harness.get_by_role(Role::RadioGroup).rect();
    egui::pos2((redo.right() + well.left()) / 2.0, redo.center().y)
}

/// The main window's frame with its dialogs as the app runs them, Settings in a window
/// of its own as on the Mac: what the dialogs bring before it, as `App::logic` takes it,
/// with Quit then; a button to hold the focus; and the actions the test presses, each run as `App::run_actions` runs it, and the alerts
/// as `App::logic` answers them, over the jobs the test reports.
pub(super) struct Dialogged {
    pub(super) shell: Shell,
    /// The settings' keeper, which keeps what Settings changes.
    pub(super) keeper: Keeper,
    pub(super) dialogs: dialog_host::AppDialogs,
    pub(super) button: Option<egui::Id>,
    pub(super) pressed: Vec<ActionId>,
    /// The jobs the user started, as the mirror folds them.
    pub(super) jobs: jobs::Mirror,
    pub(super) alerts: alerts::Alerts,
    pub(super) quit: alerts::Guard,
    /// Quit is to run again, and the jobs the app stopped.
    quit_again: bool,
    pub(super) stopped: Vec<apertrust_engine::jobs::JobId>,
    /// Whether Export would have been sent: the overwrite question answered yes.
    pub(super) exported: usize,
    /// Export Again, and the commands the app would have sent the session for it.
    pub(super) again: export_again::Again,
    pub(super) sent: Vec<Command>,
    /// Quit waits for the overwrite question's answer, as `App::quit_held` does.
    pub(super) quit_held: bool,
    /// The photo open, as the exports find it.
    pub(super) open: PathBuf,
    /// The photo open is open for viewing only, which no export takes.
    pub(super) view_only: bool,
    /// The Export tool, which notes when an export starts.
    pub(super) export: export::Export,
    /// The open photo's edit as Quit finds it.
    pub(super) edit: TestEdit,
    /// Restart now, as `App::restart` notes it; its slot is the relaunch `main` would
    /// start, never started here.
    pub(super) restart: restart::Restart,
    pub(super) relaunch: restart::Slot,
    /// The photo open, as Discard History… finds it, and the one it was asked for.
    pub(super) photo: Option<alerts::Discarding>,
    discarding: Option<alerts::Discarding>,
}

/// The open photo's edit, as `quit_edit` reads the mirror.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TestEdit {
    Saved,
    Writing,
    Failed(String),
}

impl TestEdit {
    pub(super) fn edit(&self) -> alerts::Edit<'_> {
        match self {
            TestEdit::Saved => alerts::Edit::Saved,
            TestEdit::Writing => alerts::Edit::Writing,
            TestEdit::Failed(why) => alerts::Edit::Failed(why),
        }
    }
}

/// As `App::send_job`: the export command is sent, and has no job yet.
pub(super) fn send_job(d: &mut Dialogged, command: Command) {
    d.exported += 1;
    d.jobs.starting(d.exported as u64);
    d.sent.push(command);
}

/// The export of the photo open with the settings as the shell keeps them, as the app
/// makes it.
pub(super) fn export_command(d: &Dialogged) -> Command {
    export_again::export(vec![d.open.clone()], &d.shell.export, &export::places())
}

/// When the bench's frames say the export started, for the tool's guard.
pub(super) const NOW: f64 = 100.0;

/// As `App::overwrite_confirmed`: the export held when the question was asked is sent,
/// the tool staying as it is and noting the start where it asked. With none held,
/// nothing is sent.
pub(super) fn overwrite_confirmed(d: &mut Dialogged) {
    if let Some((command, tool)) = d.again.confirmed_by() {
        let view_only = d.view_only.then_some(d.open.as_path());
        let Some(command) = export_again::without(command, view_only) else {
            return;
        };
        send_job(d, command);
        if tool {
            d.export.note_started(NOW);
        }
    }
}

/// As `App::ask_overwrite`: the question is asked unless the setting says not to, when
/// the export goes ahead as a yes would send it. Returns whether it was settled.
pub(super) fn ask_overwrite(d: &mut Dialogged, ctx: &egui::Context) -> bool {
    if !d.shell.overwrite.asks() {
        overwrite_confirmed(d);
        return true;
    }
    let request = alerts::overwrite_request(ctx, d.shell.overwrite.held());
    let purpose = alerts::Purpose::Overwrite;
    let asked = d.alerts.ask(&mut d.dialogs, purpose, &request, ctx);
    assert_eq!(asked, dialog_host::Ask::Shown);
    true
}

/// As `App::export_again`: the export of the settings as last kept for the photo open,
/// sent at once unless On conflict is Overwrite, which asks first.
pub(super) fn export_again(d: &mut Dialogged, ctx: &egui::Context) {
    ask_export(d, ctx, false);
}

/// As `App::ask_export`.
pub(super) fn ask_export(d: &mut Dialogged, ctx: &egui::Context, tool: bool) {
    if d.view_only || d.quit.quitting() || d.quit_held {
        return;
    }
    let command = export_command(d);
    if !export::asks_before(d.shell.export.on_conflict) {
        send_job(d, command);
        return;
    }
    if tool {
        d.again.hold_for_tool(command);
    } else {
        d.again.hold(command);
    }
    if !ask_overwrite(d, ctx) {
        d.again.declined();
    }
}

/// As `App::discard_history`, on a photo that takes edits: asked first unless the
/// setting says not to, when it is sent at once.
pub(super) fn discard_history(d: &mut Dialogged, ctx: &egui::Context) {
    let step = alerts::discard(d.photo, d.shell.discard, true);
    discard_step(d, step, ctx);
}

/// As `App::discard_step`, the photo's file named `a.apxmp`.
pub(super) fn discard_step(d: &mut Dialogged, step: alerts::Discard, ctx: &egui::Context) {
    d.discarding = None;
    match step {
        alerts::Discard::Nothing => {}
        alerts::Discard::Send(_) => d.sent.push(Command::DiscardHistory),
        alerts::Discard::Ask(asked) => {
            let held = d.shell.discard.held();
            let request = alerts::discard_request(ctx, held, asked.unreadable, "a.apxmp");
            let purpose = alerts::Purpose::Discard;
            let shown = d.alerts.ask(&mut d.dialogs, purpose, &request, ctx);
            assert_eq!(shown, dialog_host::Ask::Shown);
            d.discarding = Some(asked);
        }
    }
}

pub(super) fn dialogged(host: FakeHost) -> Harness<'static, Dialogged> {
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let relaunch = restart::Slot::default();
    Harness::builder()
        .with_os(OperatingSystem::Mac)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, d: &mut Dialogged| {
                let ctx = ui.ctx().clone();
                let run = |d: &mut Dialogged, id| {
                    let id = quit_to_restart(id, &mut d.restart).ok()?;
                    let overwrite = d.alerts.pending() == Some(alerts::Purpose::Overwrite);
                    if !hold_for_panel(id, overwrite, &mut d.quit_held) {
                        return None;
                    }
                    // A photo whose history Discard History can clear.
                    let state = State {
                        discard: true,
                        ..d.shell.state(&ctx, true, true)
                    };
                    let asking = d.alerts.pending().is_some();
                    let state = with_dialogs(state, asking, d.dialogs.shown());
                    let running = d.jobs.running();
                    let edit = d.edit.edit();
                    let mut leave = alerts::Leave::new(&mut d.quit, running, edit);
                    // The rows as the app's `jobs_view` holds them after its drain.
                    let view = d.jobs.view(&translator(&ctx));
                    let (shell, dialogs, keeper) = (&mut d.shell, &mut d.dialogs, &d.keeper);
                    let command = run_action(
                        shell,
                        dialogs,
                        keeper,
                        &view,
                        (&storage::View::default(), &hardware::Running::default()),
                        id,
                        &state,
                        &ctx,
                        &[],
                        &mut || leave.may(),
                    );
                    if leave.ask {
                        let (alerts, quit) = (&mut d.alerts, &mut d.quit);
                        let dialogs = &mut d.dialogs;
                        d.quit_again |=
                            alerts::ask_quit(alerts, dialogs, quit, running, edit, &ctx);
                    }
                    if std::mem::take(&mut d.shell.export_again) {
                        export_again(d, &ctx);
                    }
                    if std::mem::take(&mut d.shell.discard_history) {
                        discard_history(d, &ctx);
                    }
                    command
                };
                // As `App::logic` takes what happened before a frame.
                if let Some((purpose, answer)) = d.alerts.answered(&mut d.dialogs) {
                    d.shell.overwrite.answered(purpose, answer);
                    d.shell.discard.answered(purpose, answer);
                    match alerts::then(purpose, answer, &mut d.quit, &d.jobs) {
                        alerts::Then::Nothing => {
                            d.again.declined();
                            if purpose == alerts::Purpose::Quit {
                                d.restart.cancel();
                            }
                        }
                        alerts::Then::Export => overwrite_confirmed(d),
                        alerts::Then::Stop(jobs) => {
                            d.stopped.extend(jobs);
                            d.quit_again = true;
                        }
                        alerts::Then::RetrySave => d.sent.push(Command::RetrySave),
                        alerts::Then::Discard => {
                            let step = alerts::discard_confirmed(d.discarding.take(), d.photo);
                            discard_step(d, step, &ctx);
                        }
                        alerts::Then::Leave => d.quit_again = true,
                        alerts::Then::UpdatePreset
                        | alerts::Then::DeletePreset
                        | alerts::Then::ClearMetadata
                        | alerts::Then::Told => {}
                    }
                }
                if d.quit_held && d.alerts.pending() != Some(alerts::Purpose::Overwrite) {
                    d.quit_held = false;
                    run(d, ActionId::QUIT);
                }
                let holds = d.quit.holds_close(d.jobs.running(), d.edit.edit());
                let jobs_hold = hold_close_for_jobs(&ctx, holds);
                let asking = d.alerts.pending().is_some();
                let state =
                    with_dialogs(d.shell.state(&ctx, true, true), asking, d.dialogs.shown());
                let taken = take_dialogs(&mut d.shell, &mut d.dialogs, &state, &ctx);
                apply_settings(&taken.settings, &mut d.shell, &mut d.keeper, &ctx);
                for (task, asked) in taken.tasks {
                    d.shell.task_asked(task, asked, &mut d.jobs);
                }
                for id in taken.actions {
                    run(d, id);
                }
                let finished = d.quit.confirmed() && d.jobs.running().none();
                let written = d.quit.waits_for_write() && d.edit != TestEdit::Writing;
                let again = std::mem::take(&mut d.quit_again);
                if taken.quit || jobs_hold || again || finished || written {
                    run(d, ActionId::QUIT);
                }
                d.button = Some(ui.button("Opener").id);
                // A task inside the main window, below no Toolbar, as `App::ui` draws it.
                let top = egui::Rect::from_min_size(ctx.content_rect().min, egui::Vec2::ZERO);
                d.shell.show_inside(&ctx, top, &mut d.jobs);
                for id in std::mem::take(&mut d.pressed) {
                    run(d, id);
                }
            },
            Dialogged {
                shell,
                keeper: Keeper::nowhere().0,
                dialogs: dialog_host::AppDialogs::new(host),
                button: None,
                pressed: Vec::new(),
                jobs: jobs::Mirror::new(None),
                alerts: alerts::Alerts::default(),
                quit: alerts::Guard::default(),
                quit_again: false,
                stopped: Vec::new(),
                exported: 0,
                again: export_again::Again::default(),
                sent: Vec::new(),
                quit_held: false,
                open: PathBuf::from(crate::testing::export_again::PHOTO),
                view_only: false,
                export: export::Export::new(export::Values::default()),
                edit: TestEdit::Saved,
                restart: restart::Restart::new(
                    vec!["-d".into(), "gpu".into()],
                    true,
                    relaunch.clone(),
                )
                .finding(crate::testing::restart::launcher),
                relaunch,
                photo: Some(alerts::Discarding {
                    open: 1,
                    unreadable: false,
                }),
                discarding: None,
            },
        )
}

pub(super) fn press_action(harness: &mut Harness<'_, Dialogged>, id: ActionId) {
    harness.state_mut().pressed.push(id);
    harness.step();
}

/// Whether the last frame asked the main window to close, or cancelled its close.
pub(super) fn commanded(harness: &Harness<'_, Dialogged>, command: &egui::ViewportCommand) -> bool {
    harness
        .output()
        .viewport_output
        .values()
        .any(|v| v.commands.contains(command))
}

pub(super) fn closing(harness: &Harness<'_, Dialogged>) -> bool {
    commanded(harness, &egui::ViewportCommand::Close)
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
pub(super) fn answer_alert(host: &FakeHost, answer: dialog_host::Answer) {
    let mut hosted = host.0.borrow_mut();
    hosted.answer = Some(answer);
    hosted.alert = None;
}

/// An export of the user's starts running in the harness's jobs.
pub(super) fn start_export(harness: &mut Harness<'_, Dialogged>) -> apertrust_engine::jobs::JobId {
    let job = crate::testing::jobs::ids(1)[0];
    let event = crate::testing::jobs::added(job, apertrust_engine::jobs::Queue::UserExport, None);
    harness.state_mut().jobs.apply(&event);
    job
}

/// The export ends, cancelled as the engine reports it.
pub(super) fn end_export(harness: &mut Harness<'_, Dialogged>, job: apertrust_engine::jobs::JobId) {
    let event = crate::testing::jobs::ended(job, apertrust_engine::jobs::State::Cancelled, None);
    harness.state_mut().jobs.apply(&event);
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
    harness.state_mut().shell.export = values.clone();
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

/// Shows a person's own workspace, `listed`, whose Toolbar is `list` (decision 92), read
/// from its file in `folder` as the app reads it at its start.
/// The Toolbar's control named `label`, where it draws one, Collections' Import… aside.
pub(super) fn on_toolbar<'h>(
    harness: &'h Harness<'static, Bench>,
    label: &'h str,
) -> Option<egui_kittest::Node<'h>> {
    let bar = harness.get_by_role(Role::Toolbar).rect();
    (harness.query_all_by_label(label)).find(|node| bar.contains(node.rect().center()))
}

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
    let (workspaces, warnings) = layout::Workspaces::read(Some(&files));
    assert!(warnings.is_empty(), "{warnings:?}");
    let shell = &mut harness.state_mut().shell;
    shell.workspaces = workspaces;
    shell.switch_workspace("listed");
    harness.run();
}

/// White balance's picker, as the mirror shows it on and off.
pub(super) const SPOT_PICKER: PickerRef = PickerRef::Tool {
    tool: "temperature",
    picker: "spot",
};

/// The picker turned on as its button or Settings' from image area turns it on, shown
/// at once, then a frame drawn.
pub(super) fn spot_on(harness: &mut Harness<'_, Bench>) {
    let number = harness.state().commands.len() as u64 + 100;
    harness
        .state_mut()
        .mirror
        .pickers
        .asked(number, Some((SPOT_PICKER, true)));
    harness.run();
}

/// The `Off`s sent since the last look.
pub(super) fn offs(harness: &mut Harness<'_, Bench>) -> usize {
    let commands = std::mem::take(&mut harness.state_mut().commands);
    let off = Command::Picker(PickerCommand::Off);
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
