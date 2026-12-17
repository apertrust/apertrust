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

//! The Tools panel's and the Browser's places and sizes, and the browser bar.

use apertrust_ui::Mode;

use super::*;
use crate::testing::actions::registry;

#[test]
fn the_browser_bar_s_choices_change_the_grid_and_survive_a_new_shell() {
    use apertrust_ui::components::{Sort, SortKey, ThumbnailSize};
    let folder = crate::testing::settings::Folder::new("grid-kept");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    // With no photos in the Browser its items rest.
    let resting = shell.state(&ctx, false, false);
    assert!(shell.run(ActionId::SORT[1], &resting, &ctx, &[]).is_none());
    assert_eq!(shell.browser, settings::BrowserSettings::default());
    let shown = State {
        shown: true,
        ..resting
    };
    for id in [
        // Rating, then File name in its place.
        ActionId::SORT[3],
        ActionId::SORT[1],
        ActionId::SORT_DESCENDING,
        ActionId::THUMBNAILS[3],
        // The browser bar's Labels, which turns the captions off.
        ActionId::SHOW_LABELS,
    ] {
        shell.run(id, &shown, &ctx, &[]);
    }
    let chosen = settings::BrowserSettings {
        sort: Sort {
            key: SortKey::FileName,
            descending: true,
        },
        thumbnails: ThumbnailSize::ExtraLarge,
        labels: false,
        ..settings::BrowserSettings::default()
    };
    assert_eq!(shell.browser, chosen);
    // The menus check what the Browser's settings hold.
    let state = State {
        shown: true,
        ..shell.state(&ctx, false, false)
    };
    let checked = |id| registry().action(id).and_then(|a| a.checked(&state));
    assert_eq!(checked(ActionId::SORT[1]), Some(true));
    assert_eq!(checked(ActionId::SORT[0]), Some(false));
    assert_eq!(checked(ActionId::SORT_DESCENDING), Some(true));
    assert_eq!(checked(ActionId::THUMBNAILS[1]), Some(false));
    assert_eq!(checked(ActionId::SHOW_LABELS), Some(false));
    // The app ends, and starts again.
    keeper.frame(std::time::Instant::now(), &shell.to_settings(&ctx));
    keeper.flush();
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.browser, chosen);
    assert_eq!(
        Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac).browser,
        chosen
    );
}

#[test]
fn the_browser_s_rows_are_kept_and_never_more_than_half_the_window() {
    use apertrust_ui::components::{ThumbnailSize, browser_height};
    let folder = crate::testing::settings::Folder::new("grid-rows");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    shell.browser.position = apertrust_ui::components::BrowserPosition::Bottom;
    assert_eq!(shell.browser.rows, 1);
    shell.resize_browser(&ctx, BrowserEdgeAction::Resize(3));
    keeper.frame(std::time::Instant::now(), &shell.to_settings(&ctx));
    keeper.flush();
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.browser.rows, 3);
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    shell.browser.position = apertrust_ui::components::BrowserPosition::Bottom;
    // A window where two rows of Medium fit in half its height shows two, keeping three.
    let size = ThumbnailSize::Medium;
    let window = 2.0 * browser_height(&ctx, size, true, 2) + 1.0;
    assert_eq!(
        shell
            .browser_edge(&ctx, egui::vec2(1600.0, window), egui::vec2(1600.0, window))
            .lines(&ctx),
        2
    );
    assert_eq!(shell.browser.rows, 3);
    // The rows count the captions: without them five fit in half a window where four
    // rows with them do.
    let window = 2.0 * browser_height(&ctx, size, true, 4) + 1.0;
    shell.resize_browser(&ctx, BrowserEdgeAction::Resize(9));
    let rows = |shell: &Shell| {
        shell
            .browser_edge(&ctx, egui::vec2(1600.0, window), egui::vec2(1600.0, window))
            .lines(&ctx)
    };
    assert_eq!(rows(&shell), 4);
    shell.browser.labels = false;
    assert_eq!(rows(&shell), 5);
    shell.browser.labels = true;
    shell.resize_browser(&ctx, BrowserEdgeAction::Resize(3));
    assert_eq!(
        shell
            .browser_edge(&ctx, egui::vec2(1600.0, 3000.0), egui::vec2(1600.0, 3000.0))
            .lines(&ctx),
        3
    );
    // However small, one; a reset goes back to it.
    assert_eq!(
        shell
            .browser_edge(&ctx, egui::vec2(1600.0, 10.0), egui::vec2(1600.0, 10.0))
            .lines(&ctx),
        1
    );
    shell.resize_browser(&ctx, BrowserEdgeAction::Reset);
    assert_eq!(shell.browser.rows, 1);
}

/// The app with the shell as `settings` leave it, `size` points large, a folder of 30
/// photos open in its Browser, none active.
fn window_in(settings: &Settings, size: egui::Vec2) -> Harness<'static, Bench> {
    let mut harness = bench_in(OperatingSystem::Mac, settings, size, 1.0);
    let names: Vec<String> = (0..30).map(|i| format!("IMG_{i:04}.ARW")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    harness.state_mut().open_folder_at("/photos/Lisbon", &names);
    harness.run();
    harness
}

/// [`window_in`] 1400 × 900 points.
fn window(settings: &Settings) -> Harness<'static, Bench> {
    window_in(settings, egui::vec2(1400.0, 900.0))
}

/// The Tools panel's rectangle as the last frame laid it out, kept by egui under the
/// panel's id in the window's root.
fn tools_rect(harness: &Harness<'_, Bench>) -> egui::Rect {
    let salt = egui::IdSalt::new("tools panel");
    let id = (harness.ctx).root_ui(|ui| ui.scope_id().with_salt(salt));
    let panel = egui::containers::panel::PanelState::load(&harness.ctx, id);
    panel.expect("the Tools panel laid out").outer_rect
}

/// The Viewer's width, as its bar spans it, and its top, under the Toolbar.
fn viewer(harness: &Harness<'_, Bench>) -> egui::Rect {
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Viewer bar");
    bar.rect()
}

fn browser_list(harness: &Harness<'_, Bench>) -> egui::Rect {
    harness.get_by_role_and_label(Role::List, "Browser").rect()
}

/// Right-clicks the browser bar's empty part, its middle between Sort at its start and
/// Zoom at its far end, and chooses Position's `place`.
fn move_browser(harness: &mut Harness<'_, Bench>, place: &str) {
    let bar = harness
        .get_by_role_and_label(Role::Toolbar, "Browser bar")
        .rect();
    right_click_at(harness, bar.center());
    harness.get_by_label("Position").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, place)
        .click();
    harness.run();
    harness.run();
}

#[test]
fn the_browser_bar_s_options_move_the_panel_and_each_place_keeps_its_lines() {
    use apertrust_ui::components::BrowserPosition;
    let settings = Settings {
        browser: settings::BrowserSettings {
            rows: 2,
            columns: 3,
            position: BrowserPosition::Bottom,
            ..settings::BrowserSettings::default()
        },
        ..Settings::default()
    };
    let mut harness = window(&settings);
    // At the bottom, under the photo and beside the Tools panel, two rows high.
    let list = browser_list(&harness);
    let side = tools_rect(&harness);
    assert_eq!(list.right(), side.left());
    assert_eq!(list.bottom(), 900.0);
    let height = |harness: &Harness<'_, Bench>| {
        harness
            .get_by_role_and_label(Role::Splitter, "Browser height")
            .accesskit_node()
            .numeric_value()
    };
    assert_eq!(height(&harness), Some(2.0));
    // At the right, a column between the photo and the Tools panel, three columns wide.
    move_browser(&mut harness, "Right");
    assert_eq!(
        harness.state().shell.browser.position,
        BrowserPosition::Right
    );
    let list = browser_list(&harness);
    assert_eq!(list.right(), side.left());
    assert_eq!(list.top(), toolbar(&harness).bottom());
    let width = |harness: &Harness<'_, Bench>| {
        harness
            .get_by_role_and_label(Role::Splitter, "Browser width")
            .accesskit_node()
            .numeric_value()
    };
    assert_eq!(width(&harness), Some(3.0));
    // At the left, at the window's left edge.
    move_browser(&mut harness, "Left");
    let list = browser_list(&harness);
    assert_eq!(list.left(), 0.0);
    assert_eq!(width(&harness), Some(3.0));
    // Back at the bottom with its two rows; the place is kept.
    move_browser(&mut harness, "Bottom");
    assert_eq!(height(&harness), Some(2.0));
    let ctx = egui::Context::default();
    let kept = harness.state().shell.to_settings(&ctx).browser;
    assert_eq!(kept.position, BrowserPosition::Bottom);
    assert_eq!((kept.rows, kept.columns), (2, 3));
}

/// The window with the Tools panel at `panel` and the Browser at `browser`, 30 photos
/// in it, as [`window()`] lays it out.
fn placed(
    panel: ToolsPanelPosition,
    browser: BrowserPosition,
    size: egui::Vec2,
) -> Harness<'static, Bench> {
    let settings = Settings {
        panel_position: panel,
        browser: settings::BrowserSettings {
            position: browser,
            ..settings::BrowserSettings::default()
        },
        ..Settings::default()
    };
    window_in(&settings, size)
}

/// The Tools panel's edge's middle, as screen readers find it, in a [`window()`].
fn window_panel_edge(harness: &Harness<'_, Bench>) -> egui::Pos2 {
    let edge = harness.get_by_role_and_label(Role::Splitter, "Tools panel width");
    edge.rect().center()
}

/// The six layouts of `docs/gui.md`'s table (Its position): the Tools panel the
/// window's height under the Toolbar at its right or left edge, outside the Browser on
/// its side, the Viewer over the Browser at the bottom with the panel beside both; the
/// panel as wide either side, its edge towards the Viewer.
#[test]
fn the_tools_panel_and_the_browser_take_the_six_layouts() {
    use ToolsPanelPosition::{Left, Right};
    let (width, height) = (1400.0, 900.0);
    for panel in [Right, Left] {
        for browser in BrowserPosition::ALL {
            let harness = placed(panel, browser, egui::vec2(width, height));
            let (side, list, viewer) = (
                tools_rect(&harness),
                browser_list(&harness),
                viewer(&harness),
            );
            let under = toolbar(&harness).bottom();
            let case = format!("{panel:?}, {browser:?}");
            assert_eq!((side.top(), side.bottom()), (under, height), "{case}");
            assert_eq!(side.width(), 320.0, "{case}");
            assert_eq!(viewer.top(), under, "{case}");
            // Left to right, as the table reads.
            let across: Vec<egui::Rect> = match (panel, browser) {
                (Right, BrowserPosition::Left) => vec![list, viewer, side],
                (Right, BrowserPosition::Right) => vec![viewer, list, side],
                (Right, BrowserPosition::Bottom) => vec![viewer, side],
                (Left, BrowserPosition::Left) => vec![side, list, viewer],
                (Left, BrowserPosition::Right) => vec![side, viewer, list],
                (Left, BrowserPosition::Bottom) => vec![side, viewer],
            };
            assert_eq!(across[0].left(), 0.0, "{case}");
            assert_eq!(across[across.len() - 1].right(), width, "{case}");
            for pair in across.windows(2) {
                assert_eq!(pair[0].right(), pair[1].left(), "{case}");
            }
            if browser == BrowserPosition::Bottom {
                // The Viewer over the Browser, the two as wide as each other.
                assert_eq!(list.bottom(), height, "{case}");
                assert_eq!(viewer.x_range(), list.x_range(), "{case}");
            } else {
                assert_eq!((list.top(), list.bottom()), (under, height), "{case}");
            }
            // The edge on the side towards the Viewer, at the panel's inner side.
            let edge = window_panel_edge(&harness).x;
            let inner = match panel {
                Right => side.left(),
                Left => side.right(),
            };
            assert!((edge - inner).abs() <= 1.0, "{case}: {edge} for {inner}");
        }
    }
}

/// The Tools panel at the left, with the Browser at the left between it and the Viewer,
/// and with the Browser along the bottom under the Viewer: nothing in the panel is
/// mirrored, its edge on the Viewer's side.
#[test]
fn the_tools_panel_at_the_left_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (browser, name) in [
        (BrowserPosition::Left, "tools-panel-left-browser-left"),
        (BrowserPosition::Bottom, "tools-panel-left-browser-bottom"),
    ] {
        let size = egui::vec2(1000.0, 420.0);
        let mut harness = placed(ToolsPanelPosition::Left, browser, size);
        harness.run();
        results.add(harness.try_snapshot(name));
    }
}

/// The Tools panel's ⋮ holds Position ▸ after Workspace ▸, Left and Right, the one in
/// use checked: Left moves the panel to the window's left on that frame, its edge
/// with it, its width as it was, and the place is kept; View › Tools Panel Position's
/// actions move it back.
#[test]
fn the_tools_panel_s_options_move_it_left_and_right() {
    let folder = crate::testing::settings::Folder::new("panel-position");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let settings = Settings {
        panel_width: Some(400.0),
        ..settings
    };
    let mut harness = window(&settings);
    assert_eq!(tools_rect(&harness).right(), 1400.0);
    harness.get_by_label("Tab options").click();
    harness.run();
    let top = |harness: &Harness<'_, Bench>, label: &str| harness.get_by_label(label).rect().top();
    assert!(top(&harness, "Workspace") < top(&harness, "Position"));
    assert!(top(&harness, "Position") < top(&harness, "Show tab names"));
    harness.get_by_label("Position").click();
    harness.run();
    let toggled = |harness: &Harness<'_, Bench>, place: &str| {
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, place);
        item.accesskit_node().toggled()
    };
    let (on, off) = (
        Some(egui::accesskit::Toggled::True),
        Some(egui::accesskit::Toggled::False),
    );
    assert_eq!(
        (toggled(&harness, "Left"), toggled(&harness, "Right")),
        (off, on)
    );
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Left")
        .click();
    harness.run();
    let left = tools_rect(&harness);
    assert_eq!(
        harness.state().shell.panel_position,
        ToolsPanelPosition::Left
    );
    assert_eq!((left.left(), left.width()), (0.0, 400.0));
    assert!((window_panel_edge(&harness).x - left.right()).abs() <= 1.0);
    // The ⋮ shows Left checked now.
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_label("Position").click();
    harness.run();
    assert_eq!(
        (toggled(&harness, "Left"), toggled(&harness, "Right")),
        (on, off)
    );
    harness.key_press(Key::Escape);
    harness.run();
    // The workspace's, never settings': the app-wide setting stays as it was.
    let ctx = egui::Context::default();
    keeper.frame(Instant::now(), &harness.state().shell.to_settings(&ctx));
    keeper.flush();
    let kept = std::fs::read_to_string(folder.settings()).unwrap_or_default();
    assert!(!kept.contains("position"), "{kept}");
    let state = harness.state().shell.state(&ctx, false, false);
    let checked = |id: ActionId| registry().action(id).unwrap().checked(&state);
    assert_eq!(checked(ActionId::TOOLS_PANEL_POSITION[0]), Some(true));
    assert_eq!(checked(ActionId::TOOLS_PANEL_POSITION[1]), Some(false));
    // View › Tools Panel Position › Right, back at the window's right edge.
    let shell = &mut harness.state_mut().shell;
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::TOOLS_PANEL_POSITION[1], &state, &ctx, &[]);
    harness.run();
    assert_eq!(tools_rect(&harness).right(), 1400.0);
}

/// Where `--conf` sets `tools_panel.position` for the run, the Tools panel cannot move,
/// as the settings store refuses the change: ⋮'s Position items are disabled, saying
/// why, as a Settings row does, and running one changes nothing (decision 43).
#[test]
fn a_tools_panel_position_given_by_conf_cannot_be_changed() {
    let folder = crate::testing::settings::Folder::new("panel-position-given");
    let given = settings::overrides(&["tools_panel.position=left".to_owned()]).unwrap();
    let (keeper, settings) = Keeper::open_with(folder.storage(), &given);
    let mut harness = window(&settings);
    harness.state_mut().shell.panel_position_given =
        keeper.overridden(&settings::registry::TOOLS_PANEL_POSITION);
    harness.run();
    assert_eq!(tools_rect(&harness).left(), 0.0);
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    assert!(state.panel_position_given);
    for id in ActionId::TOOLS_PANEL_POSITION {
        assert!(!registry().action(id).unwrap().enabled(&state), "{}", id.0);
    }
    harness
        .state_mut()
        .shell
        .run(ActionId::TOOLS_PANEL_POSITION[1], &state, &ctx, &[]);
    assert_eq!(
        harness.state().shell.panel_position,
        ToolsPanelPosition::Left
    );
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_label("Position").click();
    harness.run();
    // Each disabled, its tip, which screen readers hear as its description, saying why.
    for place in ["Left", "Right"] {
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, place);
        let node = item.accesskit_node();
        assert!(node.is_disabled(), "{place}");
        let why = node.description();
        assert_eq!(
            why.as_deref(),
            Some("Set by --conf for this run"),
            "{place}"
        );
    }
}

#[test]
fn the_browser_bar_s_show_labels_turns_the_captions_off_and_the_panel_loses_their_height() {
    use apertrust_ui::components::{BrowserPosition, ThumbnailSize, browser_height};
    // At the bottom, where the captions add to the panel's height.
    let settings = Settings {
        browser: settings::BrowserSettings {
            position: BrowserPosition::Bottom,
            ..settings::BrowserSettings::default()
        },
        ..Settings::default()
    };
    let mut harness = window(&settings);
    let ctx = harness.ctx.clone();
    let size = ThumbnailSize::Medium;
    assert_eq!(
        browser_list(&harness).height(),
        browser_height(&ctx, size, true, 1)
    );
    // Show Labels, in the browser bar's options menu.
    let show_labels = |harness: &mut Harness<'_, Bench>| {
        let bar = harness
            .get_by_role_and_label(Role::Toolbar, "Browser bar")
            .rect();
        right_click_at(harness, bar.center());
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, "Show labels")
            .accesskit_node()
            .toggled()
    };
    assert_eq!(show_labels(&mut harness), Some(Toggled::True));
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Show labels")
        .click();
    harness.run();
    harness.run();
    assert!(!harness.state().shell.browser.labels);
    assert_eq!(
        browser_list(&harness).height(),
        browser_height(&ctx, size, false, 1)
    );
    assert_eq!(show_labels(&mut harness), Some(Toggled::False));
    harness.key_press(Key::Escape);
    harness.run();
    // Kept for the next start.
    let kept = harness.state().shell.to_settings(&egui::Context::default());
    assert!(!kept.browser.labels);
}

#[test]
fn the_browser_s_columns_are_never_more_than_half_the_window_s_width() {
    use apertrust_ui::components::{BrowserPosition, ThumbnailSize, browser_width};
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let settings = Settings {
        browser: settings::BrowserSettings {
            position: BrowserPosition::Left,
            columns: 9,
            ..settings::BrowserSettings::default()
        },
        ..Settings::default()
    };
    let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    let size = ThumbnailSize::Medium;
    let window = egui::vec2(2.0 * browser_width(&ctx, size, 4) + 1.0, 400.0);
    assert_eq!(shell.browser_edge(&ctx, window, window).lines(&ctx), 4);
    assert_eq!(shell.browser.columns, 9);
}

/// Every choice of the browser bar's menus is an action of the registry, so View's
/// items run the same.
#[test]
fn every_browser_bar_choice_is_an_action() {
    use apertrust_ui::components::BrowserBarAction;
    for chosen in BrowserBarAction::ALL {
        let action = registry().action(ActionId(chosen.id())).expect("declared");
        assert_eq!(action.message, format!("action-{}", chosen.id()));
    }
}

#[test]
fn the_scopes_view_and_whether_they_are_open_survive_a_new_shell() {
    let folder = crate::testing::settings::Folder::new("scopes-kept");
    let mut harness = kept_bench(&folder);
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "RGB parade")
        .click();
    harness.run();
    harness.get_by_label("Blue channel").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Scopes")
        .click();
    harness.run();
    // The app ends, and starts again.
    harness.state_mut().keeper.flush();
    drop(harness);
    let (_, settings) = Keeper::open(folder.storage());
    let parade = ScopeView {
        scope: apertrust_ui::components::Scope::Parade,
        channels: [true, true, false, false],
        ..ScopeView::default()
    };
    assert_eq!(settings.scopes, parade);
    let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    assert_eq!(shell.scopes, parade);
    assert!(!shell.section_open(&scopes::declared().tool));
    // Closed, the next run asks for the totals alone.
    let ctx = egui::Context::default();
    assert_eq!(shell.scopes_wanted(&ctx), Some(Graphs::default()));
}

#[test]
fn the_tools_panel_may_take_at_most_half_the_window() {
    assert_eq!(panel_widths(1600.0, 240.0), 240.0..=600.0);
    assert_eq!(panel_widths(960.0, 240.0), 240.0..=480.0);
    assert_eq!(panel_widths(1001.0, 240.0), 240.0..=500.0);
    assert_eq!(panel_widths(500.0, 240.0), 240.0..=250.0);
    // Narrower than twice the narrowest, the panel stays at the narrowest until the
    // shell's design below 960 points says otherwise.
    assert_eq!(panel_widths(400.0, 240.0), 240.0..=240.0);
    // Touch mode's least, 360, the same way; never under the settings schema's least.
    assert_eq!(panel_widths(1600.0, 360.0), 360.0..=600.0);
    assert_eq!(panel_widths(600.0, 360.0), 360.0..=360.0);
    assert_eq!(panel_widths(1600.0, 100.0), 240.0..=600.0);
}

/// The app `width` points wide with the shell as `settings` leave it, its photo open,
/// its frames a sixtieth of a second apart, so two clicks make a double-click.
fn panels(width: f32, settings: &Settings) -> Harness<'static, Bench> {
    quick_bench(OperatingSystem::Mac, settings, egui::vec2(width, 600.0))
}

/// The Tools panel's edge, as screen readers find it: its value is the panel's width.
fn panel_edge<'h>(harness: &'h Harness<'_, Bench>) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::Splitter, "Tools panel width")
}

fn shown_width(harness: &Harness<'_, Bench>) -> Option<f64> {
    panel_edge(harness).accesskit_node().numeric_value()
}

/// Drags the Tools panel's edge `by` points along the window.
fn drag_panel_edge(harness: &mut Harness<'_, Bench>, by: f32) {
    let from = panel_edge(harness).rect().center();
    let to = from + egui::vec2(by, 0.0);
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
}

#[test]
fn the_tools_panel_keeps_the_width_its_edge_was_dragged_to() {
    let mut harness = panels(1600.0, &Settings::default());
    harness.run();
    assert_eq!(shown_width(&harness), Some(320.0));
    drag_panel_edge(&mut harness, -80.0);
    assert_eq!(harness.state().shell.panel_width, Some(400.0));
    assert_eq!(shown_width(&harness), Some(400.0));
    let ctx = egui::Context::default();
    let kept = |harness: &Harness<'_, Bench>| harness.state().shell.to_settings(&ctx);
    assert_eq!(kept(&harness).panel_width, Some(400.0));
    // Never wider than its widths.
    drag_panel_edge(&mut harness, -400.0);
    assert_eq!(harness.state().shell.panel_width, Some(600.0));

    // A double-click goes back to the theme's width, which settings then leave out.
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        panel_edge(&harness).click();
        harness.step();
    }
    harness.run();
    assert_eq!(harness.state().shell.panel_width, None);
    assert_eq!(shown_width(&harness), Some(320.0));
    assert_eq!(kept(&harness).panel_width, None);
}

/// Decision 94: in Touch mode the Tools panel opens 360 points wide and its edge takes it
/// from 360 to 600, a width kept narrower shown at 360 and kept for Standard, where it
/// shows again; a drag or Home never takes it under 360.
#[test]
fn in_touch_mode_the_tools_panel_is_360_to_600_points_wide() {
    let touch = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = panels(1600.0, &touch);
    harness.run();
    assert_eq!(shown_width(&harness), Some(360.0));
    let edge = panel_edge(&harness).accesskit_node();
    let range = (edge.min_numeric_value(), edge.max_numeric_value());
    assert_eq!(range, (Some(360.0), Some(600.0)));
    drag_panel_edge(&mut harness, -100.0);
    assert_eq!(shown_width(&harness), Some(460.0));
    drag_panel_edge(&mut harness, 200.0);
    assert_eq!(shown_width(&harness), Some(360.0));
    drag_panel_edge(&mut harness, -40.0);
    panel_edge(&harness).focus();
    harness.run();
    harness.key_press(Key::Home);
    harness.run();
    assert_eq!(shown_width(&harness), Some(360.0));

    let kept = Settings {
        panel_width: Some(300.0),
        ..touch
    };
    let mut harness = panels(1600.0, &kept);
    harness.run();
    assert_eq!(shown_width(&harness), Some(360.0));
    assert_eq!(harness.state().shell.panel_width, Some(300.0));
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert_eq!(shown_width(&harness), Some(300.0));
}

#[test]
fn a_side_change_mid_drag_keeps_the_tools_panel_s_width() {
    let mut harness = panels(1600.0, &Settings::default());
    harness.run();
    let from = panel_edge(&harness).rect().center();
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(from + egui::vec2(-80.0, 0.0));
    harness.run();
    assert_eq!(harness.state().shell.panel_width, Some(400.0));
    // A key moves the panel to the left while the edge is held: the width stays, and
    // the drag goes on from it where the pointer is, now widening rightwards.
    harness.state_mut().shell.panel_position = ToolsPanelPosition::Left;
    harness.run();
    assert_eq!(harness.state().shell.panel_width, Some(400.0));
    let to = from + egui::vec2(-50.0, 0.0);
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
    assert_eq!(harness.state().shell.panel_width, Some(430.0));
}

#[test]
fn the_tools_panel_never_takes_more_than_half_the_window() {
    // A window 960 points wide, at the width the user kept in a wider one.
    let settings = Settings {
        panel_width: Some(600.0),
        ..Settings::default()
    };
    let mut harness = panels(960.0, &settings);
    harness.run();
    assert_eq!(shown_width(&harness), Some(480.0));
    let edge = panel_edge(&harness);
    assert_eq!(edge.accesskit_node().max_numeric_value(), Some(480.0));
    // The width kept stays, for a wider window, while a drag changes nothing, as one
    // against the limit does, until one does.
    let ctx = egui::Context::default();
    let kept = harness.state().shell.to_settings(&ctx).panel_width;
    assert_eq!(kept, Some(600.0));
    drag_panel_edge(&mut harness, -100.0);
    assert_eq!(harness.state().shell.panel_width, Some(600.0));
    assert_eq!(shown_width(&harness), Some(480.0));
    drag_panel_edge(&mut harness, 60.0);
    assert_eq!(harness.state().shell.panel_width, Some(420.0));
}

#[test]
fn the_focused_tools_panel_edge_keeps_its_keys_from_the_actions() {
    // ← and → are the photos' keys, which do nothing with no folder open, so End opens
    // Settings here.
    let settings = Settings {
        keys: BTreeMap::from([("settings".to_owned(), vec!["End".to_owned()])]),
        ..Settings::default()
    };
    let mut harness = panels(1600.0, &settings);
    harness.run();
    harness.key_press(Key::End);
    harness.run();
    assert!(harness.state().settings_open());
    harness.state().host.gone(None);
    harness.run();
    harness.state_mut().forget_sent();

    panel_edge(&harness).focus();
    harness.run();
    let width = |harness: &Harness<'_, Bench>| harness.state().shell.panel_width;
    harness.key_press(Key::ArrowLeft);
    harness.run();
    assert_eq!(width(&harness), Some(330.0));
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    harness.run();
    assert_eq!(width(&harness), Some(380.0));
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(width(&harness), Some(370.0));
    harness.key_press(Key::End);
    harness.run();
    assert_eq!(width(&harness), Some(600.0));
    harness.key_press(Key::Home);
    harness.run();
    assert_eq!(width(&harness), Some(240.0));
    // Backspace is the Mac's Delete, and the previous photo's key.
    harness.key_press(Key::Backspace);
    harness.run();
    assert_eq!(width(&harness), None);
    harness.key_press(Key::ArrowLeft);
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(width(&harness), None);
    assert!(panel_edge(&harness).is_focused());
    assert!(!harness.state().settings_open(), "End opened nothing");
    // Not the view's sync, which sends the view again once the width the keys set has
    // stood for `RESIZE_SETTLED`, whenever the frame that finds it so comes.
    let mut sent = harness.state_mut().take_commands();
    sent.retain(|command| !matches!(command, Command::View(_)));
    assert_eq!(sent, []);
}
