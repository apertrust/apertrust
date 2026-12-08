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

//! Grid, the Browser covering the Viewer (decision 37; `docs/gui.md`, Grid): View › Grid
//! and Shift+G, the `browser-grid` action, and the ways out of it.

use apertrust_engine::session::SelectionCommand;
use apertrust_ui::components::ToolsPanelPosition;
use apertrust_ui::{Icon, Mode};

use super::benches::{bench_remembering, icons_in, photo_room, scopes_sent};
use super::*;

/// One way the person turns Grid on or off.
#[derive(Clone, Copy, Debug)]
enum Way {
    Menu,
    Key,
}

/// The folder the bench opens, and its photos, the bench's open photo, [`OPEN_PHOTO`],
/// the first.
const FOLDER: &str = "/photos";
const NAMES: [&str; 5] = ["a.ARW", "b.ARW", "c.ARW", "d.ARW", "e.ARW"];

/// The bench on Linux, whose menus the app draws, with `settings`, its frames a sixtieth of
/// a second apart so two clicks make a double-click, and [`FOLDER`] open in the Browser,
/// its first photo open, what it sent so far looked at.
fn browsing(settings: &Settings, size: egui::Vec2) -> Harness<'static, Bench> {
    let mut harness = quick_bench(OperatingSystem::Nix, settings, size);
    harness.state_mut().open_folder_at(FOLDER, &NAMES);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// Grid turned on or off `way`.
fn toggle(harness: &mut Harness<'_, Bench>, way: Way) {
    match way {
        Way::Menu => {
            harness.key_press(Key::F10);
            harness.run();
            harness
                .get_by_role_and_label(Role::MenuItem, "View")
                .click();
            harness.run();
            (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Grid")).click();
        }
        Way::Key => harness.key_press_modifiers(Modifiers::SHIFT, Key::G),
    }
    harness.run();
}

/// The Browser's list, if drawn.
fn browser_list(harness: &Harness<'_, Bench>) -> Option<egui::Rect> {
    let list = harness.query_by_role_and_label(Role::List, "Browser");
    list.map(|list| list.rect())
}

/// The browser bar, if drawn.
fn browser_bar(harness: &Harness<'_, Bench>) -> Option<egui::Rect> {
    let bar = harness.query_by_role_and_label(Role::Toolbar, "Browser bar");
    bar.map(|bar| bar.rect())
}

/// Whether the viewer bar is drawn.
fn viewer_bar_drawn(harness: &Harness<'_, Bench>) -> bool {
    (harness.query_by_role_and_label(Role::Toolbar, "Viewer bar")).is_some()
}

/// Whether the Browser can be resized: its edge drawn.
fn edge_drawn(harness: &Harness<'_, Bench>) -> bool {
    let width = harness.query_by_role_and_label(Role::Splitter, "Browser width");
    let height = harness.query_by_role_and_label(Role::Splitter, "Browser height");
    width.is_some() || height.is_some()
}

/// The Tools panel's tab bar, whose left edge Grid's Browser ends at with the panel on the
/// right.
fn tools_panel_left(harness: &Harness<'_, Bench>) -> f32 {
    let tabs = harness.get_by_role_and_label(Role::TabList, "Tools panel tabs");
    tabs.rect().left()
}

/// The settings with the Browser at `position`.
fn at(position: BrowserPosition) -> Settings {
    Settings {
        browser: settings::BrowserSettings {
            position,
            ..settings::BrowserSettings::default()
        },
        ..Settings::default()
    }
}

/// Decision 37: View › Grid and Shift+G each turn Grid on, the Browser covering the Viewer
/// and its viewer bar with its browser bar along its top, wherever its place, its edge not
/// drawn, and off again, the photo and the Browser back as they were; the item says whether
/// it is on.
#[test]
fn view_grid_and_shift_g_each_cover_the_viewer_with_the_browser_and_back() {
    for position in BrowserPosition::ALL {
        for way in [Way::Menu, Way::Key] {
            let case = format!("{position:?}, {way:?}");
            let size = egui::vec2(1200.0, 600.0);
            let mut harness = browsing(&at(position), size);
            let (room, list) = (photo_room(&harness), browser_list(&harness));
            assert!(viewer_bar_drawn(&harness), "{case}");
            toggle(&mut harness, way);
            assert!(harness.state().shell.grid.on, "{case}");
            assert!(!viewer_bar_drawn(&harness), "{case}");
            assert!(!edge_drawn(&harness), "{case}");
            let grid = browser_list(&harness).expect("the Browser");
            let bar = browser_bar(&harness).expect("the browser bar");
            assert_eq!(
                bar.left_top(),
                grid.left_top(),
                "{case}: {bar:?} in {grid:?}"
            );
            assert!((bar.width() - grid.width()).abs() <= 1.0, "{case}: {bar:?}");
            let first = harness.get_by_role_and_label(Role::ListItem, "a.ARW");
            assert!(bar.bottom() <= first.rect().top(), "{case}: {bar:?}");
            // From the window's left to the Tools panel, under the Toolbar.
            let toolbar = toolbar(&harness).bottom();
            assert!((bar.top() - toolbar).abs() <= 1.0, "{case}: {bar:?}");
            assert!(grid.left() <= 1.0, "{case}: {grid:?}");
            let right = tools_panel_left(&harness);
            assert!((grid.right() - right).abs() <= 2.0, "{case}: {grid:?}");
            // Nothing is sent for the photo while it is covered.
            let sent = harness.state_mut().take_commands();
            assert!(
                !sent.iter().any(|c| matches!(c, Command::View(_))),
                "{case}: {sent:?}"
            );
            toggle(&mut harness, way);
            if matches!(way, Way::Menu) {
                assert!(!menu_open(&harness, "Menu"), "{case}");
            }
            assert!(!harness.state().shell.grid.on, "{case}");
            assert!(viewer_bar_drawn(&harness), "{case}");
            assert_eq!(photo_room(&harness), room, "{case}");
            assert_eq!(browser_list(&harness), list, "{case}");
        }
    }
}

/// The Toolbar's Grid, found in the last frame.
fn toolbar_grid<'a>(harness: &'a Harness<'_, Bench>) -> egui_kittest::Node<'a> {
    let bar = toolbar(harness);
    (harness.query_all_by_role_and_label(Role::Button, "Grid"))
        .find(|node| bar.contains(node.rect().center()))
        .expect("the Toolbar's Grid")
}

/// The Toolbar's Grid, right after Browser, turns Grid on and off, drawn with the icon of
/// the side Tools Panel Position puts the Tools panel at, in outline while off and filled
/// while on, saying what a press does in its tooltip and its description.
#[test]
fn the_toolbar_s_grid_turns_grid_on_and_off_beside_the_tools_panel() {
    for (position, icon) in [
        (ToolsPanelPosition::Right, Icon::BrowserGrid),
        (ToolsPanelPosition::Left, Icon::BrowserGridLeft),
    ] {
        let settings = Settings {
            panel_position: position,
            ..Settings::default()
        };
        let mut harness = browsing(&settings, egui::vec2(1200.0, 600.0));
        let button = toolbar_grid(&harness);
        let browser = harness
            .get_by_role_and_label(Role::Button, "Browser")
            .rect();
        assert!(button.rect().left() > browser.right(), "{position:?}");
        assert_eq!(button.accesskit_node().toggled(), Some(Toggled::False));
        let says = button.accesskit_node().description();
        assert_eq!(says.as_deref(), Some("Show the photos as a grid"));
        assert_eq!(
            icons_in(&harness, button.rect()),
            [icon.name()],
            "{position:?}"
        );
        button.hover();
        harness.run();
        let tip = "Grid (Shift+G)\nShow the photos as a grid";
        assert!(harness.query_by_label(tip).is_some(), "{position:?}");
        toolbar_grid(&harness).click();
        harness.run();
        assert!(harness.state().shell.grid.on, "{position:?}");
        assert!(!viewer_bar_drawn(&harness), "{position:?}");
        let button = toolbar_grid(&harness);
        assert_eq!(button.accesskit_node().toggled(), Some(Toggled::True));
        let says = button.accesskit_node().description();
        assert_eq!(says.as_deref(), Some("Back to the photo"));
        let filled = [icon.filled().name()];
        assert_eq!(icons_in(&harness, button.rect()), filled, "{position:?}");
        toolbar_grid(&harness).click();
        harness.run();
        assert!(!harness.state().shell.grid.on, "{position:?}");
        assert!(viewer_bar_drawn(&harness), "{position:?}");
    }
}

/// View › Grid is checked while Grid is on.
#[test]
fn view_grid_is_checked_while_grid_is_on() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    for on in [false, true] {
        if on {
            toggle(&mut harness, Way::Key);
        }
        harness.key_press(Key::F10);
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "View")
            .click();
        harness.run();
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Grid");
        let toggled = if on { Toggled::True } else { Toggled::False };
        assert_eq!(item.accesskit_node().toggled(), Some(toggled), "{on}");
        harness.key_press(Key::Escape);
        harness.run();
        harness.key_press(Key::Escape);
        harness.run();
    }
}

/// Grid lays its cells out by the Browser's Zoom, as many columns as fit, stretched to fill
/// the room: no wider than the Browser, and one cell's column for each that fits.
#[test]
fn grid_lays_out_its_cells_in_columns_that_fill_its_width() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    toggle(&mut harness, Way::Key);
    let list = browser_list(&harness).expect("the Browser");
    let cells: Vec<egui::Rect> = NAMES
        .iter()
        .map(|name| harness.get_by_role_and_label(Role::ListItem, name).rect())
        .collect();
    // The five in one row, the room wider than five cells.
    assert!(
        cells
            .iter()
            .all(|cell| (cell.top() - cells[0].top()).abs() <= 0.5),
        "{cells:?}"
    );
    assert!(
        cells
            .windows(2)
            .all(|pair| pair[0].right() < pair[1].left())
    );
    assert!(
        cells.iter().all(|cell| list.contains_rect(*cell)),
        "{cells:?}"
    );
    // Stretched: as many columns as fit, the cells and the gaps between them filling the
    // room inside the margins and the scroll bar.
    let room = list.width() - 2.0 * 8.0 - 8.0;
    let pitch = cells[1].left() - cells[0].left();
    let columns = ((room + 12.0) / pitch).round();
    let filled = columns * pitch - 12.0;
    assert!(
        (filled - room).abs() <= 0.5,
        "{columns} columns, {filled} of {room}"
    );
}

/// Grid on shows a hidden Browser; the Browser hidden turns Grid off; both kept as the
/// Browser's own toggle keeps them.
#[test]
fn grid_shows_a_hidden_browser_and_hiding_the_browser_ends_grid() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    let modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    harness.key_press_modifiers(modifiers, Key::B);
    harness.run();
    assert!(browser_list(&harness).is_none());
    toggle(&mut harness, Way::Key);
    assert!(harness.state().shell.grid.on);
    assert!(harness.state().shell.browser.shown);
    assert!(!viewer_bar_drawn(&harness));
    assert!(browser_list(&harness).is_some());
    harness.key_press_modifiers(modifiers, Key::B);
    harness.run();
    assert!(!harness.state().shell.grid.on);
    assert!(!harness.state().shell.browser.shown);
    assert!(browser_list(&harness).is_none());
    assert!(viewer_bar_drawn(&harness));
}

/// Where `--conf` sets `browser.shown` for the run, Grid cannot show the Browser: View ›
/// Grid is disabled, saying why, and Shift+G changes nothing.
#[test]
fn a_browser_shown_given_by_conf_disables_grid() {
    let mut harness = bench_given(OperatingSystem::Nix, &["browser.shown=false"]);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::G);
    harness.run();
    assert!(!harness.state().shell.grid.on);
    assert!(viewer_bar_drawn(&harness));
    harness.key_press(Key::F10);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "View")
        .click();
    harness.run();
    let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Grid");
    assert!(item.accesskit_node().is_disabled());
    let why = Some("Set by --conf for this run".to_owned());
    assert_eq!(item.accesskit_node().description(), why);
}

/// Esc, with a cell of Grid's Browser focused, turns Grid off, the photo shown again.
#[test]
fn esc_in_the_browser_leaves_grid() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    toggle(&mut harness, Way::Key);
    harness
        .get_by_role_and_label(Role::ListItem, "c.ARW")
        .focus();
    harness.run();
    assert!(harness.state().shell.grid.on);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().shell.grid.on);
    assert!(viewer_bar_drawn(&harness));
}

/// A cell's double-click, or Enter on it, opens its photo in the Viewer, leaving Grid; a
/// single click selects it alone, opening nothing, and stays.
#[test]
fn a_double_click_or_enter_on_a_cell_opens_its_photo_in_the_viewer() {
    for enter in [false, true] {
        let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
        toggle(&mut harness, Way::Key);
        harness
            .get_by_role_and_label(Role::ListItem, "b.ARW")
            .click();
        harness.run();
        assert!(harness.state().shell.grid.on, "{enter}: a click stays");
        let clicked = harness.state_mut().take_commands();
        let b = PathBuf::from(FOLDER).join("b.ARW");
        let alone = Command::Selection(SelectionCommand::Set(vec![b]));
        assert!(clicked.contains(&alone), "{enter}: {clicked:?}");
        let opens = |command: &Command| matches!(command, Command::Open(_));
        assert!(!clicked.iter().any(opens), "{enter}: {clicked:?}");
        if enter {
            // On another cell than the one clicked, so only Enter opens it.
            (harness.get_by_role_and_label(Role::ListItem, "c.ARW")).focus();
            harness.run();
            harness.key_press(Key::Enter);
        } else {
            // Past the first click's time, then two clicks a frame apart.
            for _ in 0..30 {
                harness.step();
            }
            for _ in 0..2 {
                harness
                    .get_by_role_and_label(Role::ListItem, "d.ARW")
                    .click();
                harness.step();
            }
        }
        harness.run();
        assert!(!harness.state().shell.grid.on, "{enter}");
        assert!(viewer_bar_drawn(&harness), "{enter}");
        let opened = harness.state_mut().take_commands();
        let photo = PathBuf::from(FOLDER).join(if enter { "c.ARW" } else { "d.ARW" });
        let opens = |command: &Command| matches!(command, Command::Open(path) if *path == photo);
        assert!(opened.iter().any(opens), "{enter}: {opened:?}");
    }
}

/// A double-click with Shift or Ctrl, or Shift+Enter, on a cell selects rather than opens,
/// so Grid stays on.
#[test]
fn a_double_click_or_enter_that_selects_stays_in_grid() {
    for (modifiers, enter) in [
        (Modifiers::SHIFT, false),
        (Modifiers::COMMAND, false),
        (Modifiers::SHIFT, true),
    ] {
        let case = format!("{modifiers:?}, {enter}");
        let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
        toggle(&mut harness, Way::Key);
        if enter {
            (harness.get_by_role_and_label(Role::ListItem, "c.ARW")).focus();
            harness.run();
            harness.key_press_modifiers(modifiers, Key::Enter);
        } else {
            for _ in 0..2 {
                harness
                    .get_by_role_and_label(Role::ListItem, "c.ARW")
                    .click_modifiers(modifiers);
                harness.step();
            }
        }
        harness.run();
        assert!(harness.state().shell.grid.on, "{case}");
        assert!(!viewer_bar_drawn(&harness), "{case}");
    }
}

/// While Grid is on, the session is asked to count nothing, the Scopes section still drawn
/// with its last graph; off, it is asked for the graph again.
#[test]
fn grid_asks_for_no_scopes() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    let before = scopes_sent(&harness).len();
    let histogram = Command::Scopes(Some(Graphs {
        histogram: true,
        ..Graphs::default()
    }));
    assert_eq!(scopes_sent(&harness).last(), Some(&histogram));
    toggle(&mut harness, Way::Key);
    assert_eq!(scopes_sent(&harness)[before..], [Command::Scopes(None)]);
    toggle(&mut harness, Way::Key);
    assert_eq!(scopes_sent(&harness)[before + 1..], [histogram]);
}

/// While Grid is on, F6 goes from the Toolbar past the Viewer, whose viewer bar is not
/// drawn, to the Tools panel and the Browser.
#[test]
fn f6_skips_the_viewer_while_grid_is_on() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    toggle(&mut harness, Way::Key);
    let mut names = Vec::new();
    for _ in 0..4 {
        harness.key_press(Key::F6);
        harness.run();
        names.push(focused_name(&harness));
    }
    assert_eq!(names[0], "Menu", "{names:?}");
    assert_eq!(names[1], "Photos", "{names:?}");
    assert_eq!(names[3], "Menu", "{names:?}");
    let list = browser_list(&harness).expect("the Browser");
    harness.key_press(Key::F6);
    harness.run();
    harness.key_press(Key::F6);
    harness.run();
    let focused = harness.get_by(|node| node.is_focused()).rect();
    assert!(
        list.union(browser_bar(&harness).unwrap())
            .contains_rect(focused)
    );
}

/// Grid is kept in `state.toml` for the next start, which opens with it on.
#[test]
fn grid_is_kept_for_the_next_start() {
    let folder = crate::testing::settings::Folder::new("browser-grid");
    let file = folder.0.join("state.toml");
    let mut harness = bench_remembering(&file);
    harness.run();
    assert!(!harness.state().shell.grid.on);
    toggle(&mut harness, Way::Key);
    harness.state_mut().shell.recents.flush();
    let kept = std::fs::read_to_string(&file).expect("state.toml");
    assert!(kept.contains("[browser]\ngrid = true"), "{kept}");
    drop(harness);
    let mut again = bench_remembering(&file);
    again.run();
    assert!(again.state().shell.grid.on);
    assert!(!viewer_bar_drawn(&again));
}

/// In Touch mode's portrait, Grid's Browser covers the photo above the Tools panel's sheet,
/// the sheet as it was; Grid off leaves Select mode, the photo shown again.
#[test]
fn in_portrait_grid_covers_the_photo_above_the_sheet_and_off_leaves_select_mode() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = browsing(&settings, egui::vec2(1200.0, 1680.0));
    let sheet = || {
        let name = "Tools panel height";
        move |harness: &Harness<'_, Bench>| {
            harness.get_by_role_and_label(Role::Splitter, name).rect()
        }
    };
    let before = sheet()(&harness);
    toggle(&mut harness, Way::Key);
    assert!(!viewer_bar_drawn(&harness));
    assert_eq!(sheet()(&harness), before);
    let list = browser_list(&harness).expect("the Browser");
    assert!(
        list.bottom() <= before.top() + 1.0,
        "{list:?} over {before:?}"
    );
    // Select mode, from the browser bar's toggle.
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Browser bar");
    bar.get_by_role_and_label(Role::Button, "Select").click();
    harness.run();
    assert!(harness.state().shell.selecting());
    toggle(&mut harness, Way::Key);
    assert!(!harness.state().shell.grid.on);
    assert!(!harness.state().shell.selecting());
    assert!(viewer_bar_drawn(&harness));
    assert_eq!(sheet()(&harness), before);
}

/// In Touch mode's landscape, Grid is as on the desktop: the Browser covers the Viewer.
#[test]
fn in_landscape_grid_covers_the_viewer() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = browsing(&settings, egui::vec2(1600.0, 900.0));
    toggle(&mut harness, Way::Key);
    assert!(!viewer_bar_drawn(&harness));
    let list = browser_list(&harness).expect("the Browser");
    assert!(list.left() <= 1.0, "{list:?}");
}

/// The window with Grid on, in the dark theme.
#[test]
fn grid_is_photographed() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    toggle(&mut harness, Way::Key);
    harness.snapshot("browser-grid-dark");
}

/// Grid's click on another photo than the one open closes it, as the session does, so a
/// double-click on that photo then opens it again.
#[test]
fn a_click_on_another_cell_closes_the_photo_so_its_double_click_opens_it() {
    let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
    toggle(&mut harness, Way::Key);
    harness
        .get_by_role_and_label(Role::ListItem, "b.ARW")
        .click();
    harness.run();
    harness.state_mut().forget_sent();
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::ListItem, "a.ARW")
            .click();
        harness.step();
    }
    harness.run();
    let opened = harness.state_mut().take_commands();
    let a = PathBuf::from(FOLDER).join("a.ARW");
    let opens = |command: &Command| matches!(command, Command::Open(path) if *path == a);
    assert!(opened.iter().any(opens), "{opened:?}");
}

/// Grid off with no photo open opens the selected one in the Viewer, the one Grid's click
/// selected, once, from View › Grid, Shift+G or Esc (`None`).
#[test]
fn grid_off_opens_the_selected_photo_where_none_is_open() {
    for way in [Some(Way::Menu), Some(Way::Key), None] {
        let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
        toggle(&mut harness, Way::Key);
        harness
            .get_by_role_and_label(Role::ListItem, "b.ARW")
            .click();
        harness.run();
        harness.state_mut().forget_sent();
        match way {
            Some(way) => toggle(&mut harness, way),
            None => {
                (harness.get_by_role_and_label(Role::ListItem, "b.ARW")).focus();
                harness.run();
                harness.key_press(Key::Escape);
                harness.run();
            }
        }
        assert!(!harness.state().shell.grid.on, "{way:?}");
        let sent = harness.state_mut().take_commands();
        let b = PathBuf::from(FOLDER).join("b.ARW");
        let opens = |command: &Command| matches!(command, Command::Open(path) if *path == b);
        let count = sent.iter().filter(|command| opens(command)).count();
        assert_eq!(count, 1, "{way:?}: {sent:?}");
    }
}

/// Grid off with the photo still open opens nothing.
#[test]
fn grid_off_with_a_photo_open_opens_nothing() {
    for way in [Way::Menu, Way::Key] {
        let mut harness = browsing(&Settings::default(), egui::vec2(1200.0, 600.0));
        toggle(&mut harness, way);
        toggle(&mut harness, way);
        let sent = harness.state_mut().take_commands();
        let opens = |command: &Command| matches!(command, Command::Open(_));
        assert!(!sent.iter().any(opens), "{way:?}: {sent:?}");
    }
}

/// Among photos opened alone, as File › Open… opens several, Grid's click selects the photo
/// as in a folder, so Grid off opens it in the Viewer.
#[test]
fn among_photos_opened_alone_grid_off_opens_the_photo_clicked() {
    let mut harness = quick_bench(
        OperatingSystem::Nix,
        &Settings::default(),
        egui::vec2(1200.0, 600.0),
    );
    let absolute = |path: &str| std::path::absolute(path).expect("absolute");
    let raws = ["/trips/x.ARW", "/trips/y.ARW"].map(absolute);
    harness.state().stand.person().answer = Some(Some(raws.to_vec()));
    harness.state_mut().shell.ask(Ask::Open);
    harness.run();
    assert_eq!(harness.state().mirror.folder.alone_paths(), raws);
    toggle(&mut harness, Way::Key);
    harness
        .get_by_role_and_label(Role::ListItem, "y.ARW")
        .click();
    harness.run();
    toggle(&mut harness, Way::Key);
    assert!(!harness.state().shell.grid.on);
    let sent = harness.state_mut().take_commands();
    let set = Command::Selection(SelectionCommand::Set(vec![raws[1].clone()]));
    assert!(sent.contains(&set), "{sent:?}");
    let opens = |command: &Command| matches!(command, Command::Open(path) if *path == raws[1]);
    assert!(sent.iter().any(opens), "{sent:?}");
}
