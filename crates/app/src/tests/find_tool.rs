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

//! Find Tool: its field, the tools found and the keys between them.

use super::*;
use crate::testing::actions::registry;

/// The app on the Mac as its frame runs it ([`Bench`]), its photo open and its Tools
/// panel 560 points wide, every tab in sight, and `height` points tall under the Toolbar:
/// Find Tool… as the app reads its keys, draws the panel and notes who has the keys last
/// (decision 96).
fn find_bench(height: f32) -> Harness<'static, Bench> {
    let size = egui::vec2(1400.0, height);
    let settings = Settings {
        panel_width: Some(560.0),
        ..Settings::default()
    };
    let mut harness = bench_in(OperatingSystem::Mac, &settings, size, 1.0);
    let under = toolbar(&harness).bottom();
    harness.set_size(egui::vec2(size.x, height + under));
    harness.run();
    harness
}

/// The search field, found by its role and name.
fn find_field<'h, S>(harness: &'h Harness<'_, S>) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::SearchInput, "Find a tool")
}

/// A widget outside the Tools panel that takes the focus, as a found tool's picker on the
/// photo does, which needs a frame the tests' session never sends: the Browser's edge.
fn outside<'h>(harness: &'h Harness<'_, Bench>) -> egui_kittest::Node<'h> {
    harness.get_by_label("Browser width")
}

/// Cmd+Shift+F opens Find Tool…, its field in the tab bar's place with the focus, the
/// tabs gone and their keys resting, nothing listed until something is typed; then the
/// tools found, each saying where it lives, and the count said politely. Escape closes
/// it, giving back the tab shown before, and so does Cmd+Shift+F again (decision 96).
#[test]
fn find_tool_opens_in_the_tab_bar_s_place_and_escape_gives_the_tab_back() {
    let mut harness = find_bench(900.0);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Effects").click();
    harness.run();
    let effects = harness.state().shell.workspace.panel_tab;
    harness.get_by_role_and_label(Role::Button, "Vignetting");

    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run();
    assert!(find_field(&harness).is_focused());
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Effects")
            .is_none()
    );
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    assert_eq!(state.tabs, [false; workspaces::MOST_TABS]);
    assert_eq!(state.hidden_tab, None);
    let tab_1 = registry().action(ActionId::PANEL_TABS[0]).unwrap();
    assert!(!tab_1.enabled(&state));
    // Nothing listed until something is typed.
    harness.get_by_label("Type a tool’s name.");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Vignetting")
            .is_none()
    );

    find_field(&harness).type_text("vign");
    harness.run();
    let found = harness.get_by_role_and_label(Role::Button, "Vignetting");
    let said = found.accesskit_node().description().unwrap_or_default();
    assert!(said.starts_with("in Effects"), "{said}");
    harness.get_by_role_and_label(Role::Status, "1 tool");
    assert!(harness.query_by_label("Type a tool’s name.").is_none());

    // Escape closes the search at once, giving back the tab shown before.
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_none());
    assert!(harness.query_by_role(Role::SearchInput).is_none());
    let tab = harness.get_by_role_and_label(Role::Tab, "Effects");
    assert_eq!(tab.accesskit_node().toggled(), Some(Toggled::True));
    assert_eq!(harness.state().shell.workspace.panel_tab, effects);
    harness.get_by_role_and_label(Role::Button, "Vignetting");

    // Cmd+Shift+F again closes it, from its own field too.
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_some());
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_none());
    harness.get_by_role_and_label(Role::Tab, "Effects");
}

/// Hidden tools are found too, each marked: the eye struck through and Hidden after its
/// title, "hidden" to screen readers; what matches nothing says so, the count said
/// (decision 96).
#[test]
fn find_tool_finds_hidden_tools_and_says_when_nothing_matches() {
    let mut harness = find_bench(900.0);
    let (workspace, _) = workspaces::Workspaces::builtin().open(workspaces::ESSENTIALS);
    harness.state_mut().shell.open_workspace(workspace);
    assert!(harness.state().shell.workspace.shown.hides("vignetting"));
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("vignetting");
    harness.run();
    let found = harness.get_by_role_and_label(Role::Button, "Vignetting");
    let said = found.accesskit_node().description().unwrap_or_default();
    assert!(said.starts_with("hidden"), "{said}");
    // A tool a tab holds, by darktable's alias: Colour calibration's "white balance",
    // after White balance, whose name it is.
    find_field(&harness).focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    find_field(&harness).type_text("white balance");
    harness.run();
    let tops: Vec<f32> = ["White balance", "Colour calibration"]
        .map(|name| {
            harness
                .get_by_role_and_label(Role::Button, name)
                .rect()
                .top()
        })
        .into();
    assert!(tops[0] < tops[1]);
    harness.get_by_role_and_label(Role::Status, "2 tools");
    // Nothing matches.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    find_field(&harness).type_text("xyz");
    harness.run();
    harness.get_by_label("No tool matches “xyz”.");
    harness.get_by_role_and_label(Role::Status, "0 tools");
}

/// ↓ from the field goes to the first tool found's header, ↑ and ↓ between the
/// headers; Return in the field opens the first (decision 96).
#[test]
fn the_keys_move_from_the_field_to_the_tools_found() {
    let mut harness = find_bench(900.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("colour");
    harness.run();
    harness.run();
    let header = |harness: &Harness<'_, Bench>, name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .is_focused()
    };
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert!(header(&harness, "Colour calibration"));
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert!(header(&harness, "Colour equalizer"));
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert!(header(&harness, "Colour calibration"));
    // Return in the field opens the first, the field keeping the focus.
    find_field(&harness).focus();
    harness.run();
    assert!(
        !harness
            .state()
            .shell
            .section_open(processing("colour_calibration"))
    );
    harness.key_press(Key::Enter);
    harness.run();
    assert!(
        harness
            .state()
            .shell
            .section_open(processing("colour_calibration"))
    );
    assert!(find_field(&harness).is_focused());
    // Opened in the search alone: closed, the tab's sections are as they were.
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_none());
    assert_eq!(
        harness
            .state()
            .shell
            .workspace
            .sections
            .get("colour_calibration"),
        None
    );
}

/// View › Collections while Find Tool… is open closes the search, its tab chosen, so
/// the next Escape changes nothing (decision 96).
#[test]
fn view_collections_closes_the_search() {
    let mut harness = find_bench(900.0);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Effects").click();
    harness.run();
    harness.state_mut().shell.toggle_find();
    harness.run();
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    harness
        .state_mut()
        .shell
        .run(ActionId::SHOW_COLLECTIONS, &state, &ctx, &[]);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_none());
    let photos = harness.get_by_role_and_label(Role::Tab, "Photos");
    assert_eq!(photos.accesskit_node().toggled(), Some(Toggled::True));
    harness.key_press(Key::Escape);
    harness.run();
    let photos = harness.get_by_role_and_label(Role::Tab, "Photos");
    assert_eq!(photos.accesskit_node().toggled(), Some(Toggled::True));
}

/// Escape is what has the keys first while Find Tool… is open: an open list in a tool
/// found, its value field, a widget outside the Tools panel, as its picker on the
/// photo, or a dialog, each keeping the search open; with the field's focus it closes
/// the search (decision 96).
#[test]
fn escape_closes_what_has_the_keys_before_the_search() {
    let mut harness = find_bench(900.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    let open = |harness: &Harness<'_, Bench>| harness.state().shell.workspace.find.is_some();

    // A found tool's list: Highlight reconstruction's Method, opened from the field.
    find_field(&harness).type_text("highlight");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Method")
        .click();
    harness.run();
    assert!(popup::any_open(&harness.ctx));
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!popup::any_open(&harness.ctx));
    assert!(open(&harness), "the list's Escape closed the search");

    // A found tool's value field: Exposure's, opened by a digit typed on its slider.
    find_field(&harness).focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    find_field(&harness).type_text("exposure");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .focus();
    harness.run();
    harness.event(egui::Event::Text("1".to_owned()));
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(open(&harness), "the value field's Escape closed the search");

    // A widget outside the Tools panel with the focus, as a found tool's picker on the
    // photo.
    outside(&harness).focus();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        open(&harness),
        "the outside widget's Escape closed the search"
    );

    // A dialog open over the window.
    find_field(&harness).focus();
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(open(&harness), "a dialog's Escape closed the search");
    harness.state_mut().shell.about = about::About::default();
    harness.run();

    // The field's own Escape closes it.
    find_field(&harness).focus();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!open(&harness));
}

/// The tools found scroll apart from the tab, which keeps its place for when the
/// search closes (decision 96).
#[test]
fn the_tools_found_scroll_apart_from_the_tab() {
    let mut harness = find_bench(260.0);
    harness.run();
    let top = |harness: &Harness<'_, Bench>, name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .rect()
            .top()
    };
    let exposure = top(&harness, "Exposure");
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("o");
    harness.run();
    let first = harness
        .state()
        .shell
        .workspace
        .find
        .as_ref()
        .unwrap()
        .found()
        .order[0];
    let first = tr(&harness.ctx, &tool_panel::title_message(first));
    let before = top(&harness, &first);
    harness.get_by_role_and_label(Role::Button, &first).hover();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -200.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    });
    // Under the pointer, its header waits to show its tooltip.
    harness.run_steps(8);
    assert!(
        top(&harness, &first) < before,
        "the tools found did not scroll"
    );
    find_field(&harness).focus();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_none());
    assert_eq!(top(&harness, "Exposure"), exposure);
}

/// ↓ and ↑ between the tools found scroll the header focused into view.
#[test]
fn the_keys_scroll_the_header_focused_into_view() {
    let mut harness = find_bench(200.0);
    let (top, bottom) = (
        toolbar(&harness).bottom(),
        harness.ctx.content_rect().bottom(),
    );
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("o");
    harness.run();
    harness.run();
    let found = harness
        .state()
        .shell
        .workspace
        .find
        .as_ref()
        .unwrap()
        .found()
        .order
        .len();
    assert!(found > 6, "{found} tools found, too few to scroll");
    for _ in 0..found {
        harness.key_press(Key::ArrowDown);
        harness.run();
    }
    let focused = harness
        .ctx
        .memory(|m| m.focused())
        .and_then(|id| harness.ctx.read_response(id))
        .expect("a header has the focus");
    assert!(focused.rect.bottom() <= bottom, "{:?}", focused.rect);
    for _ in 0..found {
        harness.key_press(Key::ArrowUp);
        harness.run();
    }
    let focused = harness
        .ctx
        .memory(|m| m.focused())
        .and_then(|id| harness.ctx.read_response(id))
        .expect("a header has the focus");
    assert!(focused.rect.top() >= top, "{:?}", focused.rect);
}

/// ↓ twice in two frames in a row, as a held key does, goes from the field to the first
/// tool found, then to the second, never past it: the header that took the focus a
/// frame before moves it alone, egui's own move cancelled (decision 96).
#[test]
fn down_twice_in_a_row_goes_to_the_second_tool_found() {
    let mut harness = find_bench(900.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("o");
    harness.run();
    let order = &harness
        .state()
        .shell
        .workspace
        .find
        .as_ref()
        .unwrap()
        .found()
        .order;
    let (first, second) = (
        tool_panel::title_message(order[0]),
        tool_panel::title_message(order[1]),
    );
    let (first, second) = (tr(&harness.ctx, &first), tr(&harness.ctx, &second));
    // Each ↓'s press and release in one frame, the frames back to back.
    let down = |harness: &mut Harness<'_, Bench>| {
        let event = |pressed| egui::Event::Key {
            key: Key::ArrowDown,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        harness
            .input_mut()
            .events
            .extend([event(true), event(false)]);
        harness.step();
    };
    down(&mut harness);
    assert!(
        harness
            .get_by_role_and_label(Role::Button, &first)
            .is_focused()
    );
    down(&mut harness);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, &second)
            .is_focused()
    );
}

/// ↓ from the field with the tools found scrolled down takes the focus to the first
/// header and scrolls it back into view (decision 96).
#[test]
fn down_from_the_field_scrolls_the_first_header_back_into_view() {
    let mut harness = find_bench(200.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("o");
    harness.run();
    let first = harness
        .state()
        .shell
        .workspace
        .find
        .as_ref()
        .unwrap()
        .found()
        .order[0];
    let first = tr(&harness.ctx, &tool_panel::title_message(first));
    let below = find_field(&harness).rect().bottom();
    harness.get_by_role_and_label(Role::Button, &first).hover();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -300.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    });
    // Under the pointer, a header waits to show its tooltip.
    harness.run_steps(8);
    let header =
        |harness: &Harness<'_, Bench>| harness.get_by_role_and_label(Role::Button, &first).rect();
    assert!(
        header(&harness).top() < below,
        "not scrolled: {:?}",
        header(&harness)
    );
    find_field(&harness).focus();
    harness.run_steps(4);
    harness.key_press(Key::ArrowDown);
    harness.run_steps(8);
    let node = harness.get_by_role_and_label(Role::Button, &first);
    assert!(node.is_focused());
    assert!(header(&harness).top() >= below, "{:?}", header(&harness));
}

/// ↓ in the frame that empties the field leaves the focus in the field, as nothing is
/// listed; with the text unchanged it goes to the first tool found (decision 96).
#[test]
fn down_as_the_text_is_deleted_keeps_the_focus_in_the_field() {
    let mut harness = find_bench(900.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("colour");
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    // Backspace and ↓ in one frame: kittest's queue gives each event a frame.
    let key = |key, pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let events = &mut harness.input_mut().events;
    events.extend([key(Key::Backspace, true), key(Key::Backspace, false)]);
    events.extend([key(Key::ArrowDown, true), key(Key::ArrowDown, false)]);
    harness.step();
    harness.run();
    let shell = &harness.state().shell;
    assert_eq!(
        shell.workspace.find.as_ref().map(|s| s.text.as_str()),
        Some("")
    );
    assert!(find_field(&harness).is_focused());
    // The text unchanged, ↓ goes to the first tool found.
    find_field(&harness).type_text("colour");
    harness.run();
    let events = &mut harness.input_mut().events;
    events.extend([key(Key::ArrowDown, true), key(Key::ArrowDown, false)]);
    harness.step();
    harness.run();
    let first = harness.get_by_role_and_label(Role::Button, "Colour calibration");
    assert!(first.is_focused());
}

/// The collapsible groups opened or closed while Find Tool… is open are the search's
/// alone: the tab's come back as they were (decision 96).
#[test]
fn groups_opened_in_the_search_are_the_search_s() {
    let folder = crate::testing::settings::Folder::new("find-tool-groups");
    let (_, settings) = Keeper::open(folder.storage());
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    shell.set_group_open("dynamic_range", "agx_look", true);
    shell.toggle_find();
    assert!(shell.group_open("dynamic_range", "agx_look"));
    shell.toggle_group("dynamic_range", "agx_look");
    shell.toggle_group("tone_equalizer", "zones");
    assert!(!shell.group_open("dynamic_range", "agx_look"));
    shell.toggle_find();
    assert!(shell.group_open("dynamic_range", "agx_look"));
    assert_eq!(shell.groups.get("tone_equalizer"), None);
}

/// A utility's group, Export's Global options, opened while Find Tool… is open: the
/// page is drawn with the search's groups, the settings keep the tab's (decision 96).
#[test]
fn a_utility_s_group_opened_in_the_search_is_drawn_open() {
    let folder = crate::testing::settings::Folder::new("find-tool-utility-groups");
    let (_, settings) = Keeper::open(folder.storage());
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    let ctx = egui::Context::default();
    let open = |settings: &Settings| {
        let groups = settings.edit.groups.get(export::ID);
        groups.and_then(|groups| groups.get("global")).copied()
    };
    let before = open(&shell.to_settings(&ctx));
    shell.toggle_find();
    shell.toggle_group(export::ID, "global");
    let opened = shell.group_open(export::ID, "global");
    assert_eq!(open(&shell.drawn_settings(&ctx)), Some(opened));
    assert_eq!(open(&shell.to_settings(&ctx)), before);
    shell.toggle_find();
    assert_eq!(open(&shell.drawn_settings(&ctx)), before);
}

/// Opening or closing Find Tool… forgets the header with the focus, so a layout action
/// in the same frame, Remove Tool by a key of the person's own, hides no tool whose
/// header is no longer shown (decision 96).
#[test]
fn find_tool_forgets_the_focused_header() {
    let folder = crate::testing::settings::Folder::new("find-tool-forgets-header");
    let mut harness = effects_tab(&folder);
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let ctx = harness.ctx.clone();
    let shell = &mut harness.state_mut().shell;
    assert_eq!(shell.focused_section(&ctx), Some("grain"));
    shell.toggle_find();
    assert_eq!(shell.focused_section(&ctx), None);
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::SECTION_HIDE, &state, &ctx, &[]);
    assert!(!shell.workspace.shown.hides("grain"));
    // A tool found, its header drawn, then the search closed: forgotten too.
    let shell = &mut harness.state_mut().shell;
    shell
        .workspace
        .headers
        .push(("grain", egui::Id::unique("grain")));
    shell.toggle_find();
    assert!(shell.workspace.headers.is_empty());
}

/// A paste over the text and Return in one frame open the first tool the pasted text
/// finds, never the one the text before it found (decision 96).
#[test]
fn a_paste_and_return_together_open_the_first_the_paste_finds() {
    let mut harness = find_bench(900.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("grain");
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    // In one frame: kittest's queue gives each event a frame of its own.
    let enter = |pressed| egui::Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let events = &mut harness.input_mut().events;
    events.push(egui::Event::Paste("exposure".to_owned()));
    events.extend([enter(true), enter(false)]);
    harness.step();
    harness.run();
    let shell = &harness.state().shell;
    assert_eq!(
        shell.workspace.find.as_ref().map(|s| s.text.as_str()),
        Some("exposure")
    );
    assert!(shell.section_open(processing("exposure")));
    assert!(!shell.section_open(processing("grain")));
}

/// Return on a tool found that ↓ gave the focus, in the next frame, is the header's: the
/// field takes no focus back and opens nothing, although egui still counts it as having
/// lost the focus then (decision 96).
#[test]
fn return_on_a_tool_found_is_the_header_s() {
    let mut harness = find_bench(900.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("exposure");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state().shell.section_open(processing("exposure")));
    assert!(find_field(&harness).is_focused());
    // Each key's press and release in one frame, ↓ then Return in the next.
    let press = |harness: &mut Harness<'_, Bench>, key| {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        harness
            .input_mut()
            .events
            .extend([event(true), event(false)]);
        harness.step();
    };
    press(&mut harness, Key::ArrowDown);
    let header = harness.get_by_role_and_label(Role::Button, "Exposure");
    assert!(header.is_focused());
    harness.key_press(Key::Enter);
    harness.run();
    let header = harness.get_by_role_and_label(Role::Button, "Exposure");
    assert!(header.is_focused());
    assert!(!find_field(&harness).is_focused());
}

/// F6 from the field to a widget outside the Tools panel, the Browser's edge, then
/// Escape in the next frame: the widget has the keys, so the search stays open
/// (decision 96).
#[test]
fn escape_right_after_f6_out_of_the_panel_keeps_the_search() {
    let mut harness = find_bench(900.0);
    harness.state_mut().shell.toggle_find();
    harness.run();
    find_field(&harness).type_text("exposure");
    harness.run();
    assert!(find_field(&harness).is_focused());
    // Each key's press and release in one frame: kittest's queue gives each event a
    // frame of its own, which would note who has the keys between them.
    let press = |harness: &mut Harness<'_, Bench>, key| {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        harness
            .input_mut()
            .events
            .extend([event(true), event(false)]);
        harness.step();
    };
    press(&mut harness, Key::F6);
    assert!(outside(&harness).is_focused());
    press(&mut harness, Key::Escape);
    assert!(harness.state().shell.workspace.find.is_some());
}

/// A History line naming what no tool owns reveals nothing, so Find Tool…'s search
/// stays open; one naming a tool, shown or hidden, closes it (decision 96).
#[test]
fn a_reveal_closes_the_search_only_where_it_reveals_a_tool() {
    let folder = crate::testing::settings::Folder::new("find-tool-reveal");
    let (_, settings) = Keeper::open(folder.storage());
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    let (workspace, _) = workspaces::Workspaces::builtin().open(workspaces::ESSENTIALS);
    shell.open_workspace(workspace);
    shell.toggle_find();
    shell.reveal("no-such-tool", &egui::Context::default());
    assert!(shell.workspace.find.is_some());
    assert_eq!(shell.workspace.reveal, None);
    // Hidden in Essentials, revealed in the Hidden tab.
    assert!(shell.workspace.shown.hides("vignetting"));
    shell.reveal("vignetting", &egui::Context::default());
    assert!(shell.workspace.find.is_none());
    assert_eq!(shown_id(&shell), workspaces::HIDDEN);
    // In a tab.
    shell.toggle_find();
    shell.reveal("exposure", &egui::Context::default());
    assert!(shell.workspace.find.is_none());
    assert!(shell.shown_tab().is_some_and(|tab| tab.holds("exposure")));
}

/// The Tools panel's ⋮ holds Find Tool… first, with its keys; choosing it opens the
/// search (decision 96).
#[test]
fn the_tools_panel_s_options_open_find_tool() {
    let mut harness = find_bench(900.0);
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    let top = |label: &str| harness.get_by_label(label).rect().top();
    assert!(top("Find tool…") < top("Show hidden tools"));
    harness.get_by_label("Find tool…").click();
    harness.run();
    harness.run();
    assert!(find_field(&harness).is_focused());
}

/// Find Tool…'s field in the tab bar's place, empty, with tools found, and with
/// nothing matching, in the dark and light themes, at the Tools panel's 320 points: the
/// Complete workspace, and Essentials for a hidden tool found (decision 96).
#[test]
fn find_tool_s_field_and_the_tools_found() {
    let mut results = egui_kittest::SnapshotResults::new();
    let cases = [
        ("empty", "", workspaces::COMPLETE),
        ("found", "colour", workspaces::COMPLETE),
        ("hidden", "output", workspaces::ESSENTIALS),
        ("none", "xyz", workspaces::COMPLETE),
    ];
    for (which, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        for (what, typed, workspace) in cases {
            let folder = crate::testing::settings::Folder::new("find-tool-snapshot");
            let mut harness = tools_panel_in(&folder, egui::vec2(320.0, 220.0), which);
            let (workspace, _) = workspaces::Workspaces::builtin().open(workspace);
            harness.state_mut().shell.open_workspace(workspace);
            harness.state_mut().shell.toggle_find();
            harness.run();
            if !typed.is_empty() {
                find_field(&harness).type_text(typed);
            }
            harness.run();
            harness.snapshot(format!("find-tool-{what}-{name}"));
            results.extend(harness.take_snapshot_results());
        }
    }
}
