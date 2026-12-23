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

//! Select mode in Touch mode (decision 94; `docs/gui.md`, Touch mode's layout, The browser
//! bar): its toggle on the browser bar at its start, in Touch mode alone, ⋯ at its end in
//! place of Sort and Zoom, and the batch bar, with how many photos are selected, a button
//! for each entry it is given and Done.

use apertrust_ui::components::{
    BatchBar, BatchBarOutput, Browser, BrowserAction, BrowserBarAction, BrowserPosition, SortKey,
    SpaceMenu, Thumb, ThumbnailSize, browser_height, browser_thickness, browser_width,
};
use apertrust_ui::popup::{Entry, Item, Submenu};
use apertrust_ui::testing::{harness, long_press};
use apertrust_ui::{Builtin, Mode, Theme};
use egui::accesskit::{HasPopup, Role};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

/// What the Browser is told, and what it reported.
struct Browsing {
    position: BrowserPosition,
    /// Whether Select mode is offered, and on.
    on: Option<bool>,
    selected: Vec<usize>,
    asked: Vec<bool>,
    actions: Vec<BrowserAction>,
    /// What the browser bar's menus chose, and whether Help was.
    chosen: Vec<BrowserBarAction>,
    helped: bool,
    /// The Browser's own menus asked for.
    spaces: Vec<SpaceMenu>,
}

/// The Browser of eight photos at `position`, `selected` marked, the first active, Select
/// mode offered and `on`, in the dark theme in `mode`.
fn browsing(
    mode: Mode,
    position: BrowserPosition,
    on: bool,
    selected: &[usize],
) -> Harness<'static, Browsing> {
    browsing_with(mode, position, Some(on), selected)
}

/// [`browsing`] with Select mode offered and on as `select` says, not offered with none.
fn browsing_with(
    mode: Mode,
    position: BrowserPosition,
    select: Option<bool>,
    selected: &[usize],
) -> Harness<'static, Browsing> {
    browsing_of(8, mode, position, select, selected)
}

/// [`browsing_with`] of `photos` photos, none with none.
fn browsing_of(
    photos: usize,
    mode: Mode,
    position: BrowserPosition,
    select: Option<bool>,
    selected: &[usize],
) -> Harness<'static, Browsing> {
    let size = if position.is_column() {
        egui::vec2(320.0, 420.0)
    } else {
        egui::vec2(720.0, 220.0)
    };
    harness()
        .with_size(size)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
            apertrust_ui::set_mode(ctx, mode);
        })
        .build_ui_state(
            move |ui, state: &mut Browsing| {
                let names: Vec<String> = (0..photos).map(|i| format!("IMG_{i:04}.ARW")).collect();
                let thumb = |i: usize| Thumb {
                    name: &names[i],
                    edited: false,
                    status: None,
                    selected: state.selected.contains(&i),
                    picture: None,
                    no_preview: false,
                    rating: None,
                };
                let mut panel = Browser::new(names.len(), Some(0), thumb)
                    .position(state.position)
                    .count(state.selected.len(), names.len());
                if let Some(on) = state.on {
                    panel = panel.select_mode(on);
                }
                let output = panel.show(ui);
                state.asked.extend(output.select_mode);
                state.actions.extend(output.action);
                state.chosen.extend(output.bar);
                state.helped |= output.help;
                state.spaces.extend(output.space_menu);
            },
            Browsing {
                position,
                on: select,
                selected: selected.to_vec(),
                asked: Vec::new(),
                actions: Vec::new(),
                chosen: Vec::new(),
                helped: false,
                spaces: Vec::new(),
            },
        )
}

/// What the batch bar is given, a thumbnail's menu for several photos as the app builds
/// it: Rating ▸ and Colour Label ▸, then Export…, and what it reported.
struct Batching {
    entries: Vec<Entry>,
    output: Vec<BatchBarOutput>,
}

/// The batch bar of [`Batching`] in a window `width` points wide and `height` high, along
/// its top: the bar's own height to photograph it, more for its menus.
fn batching(width: f32, height: f32) -> Harness<'static, Batching> {
    let item = |id: &str, text: &str| Entry::Item(Item::new(id, text));
    let stars = ["rating-0", "rating-1", "rating-3"].map(|id| item(id, id));
    let labels = ["label-red", "label-blue"].map(|id| item(id, id));
    let entries = vec![
        Submenu::new("menu-rating", "Rating", stars.to_vec()).into(),
        Submenu::new("menu-colour-label", "Colour Label", labels.to_vec()).into(),
        Entry::Separator,
        item("export", "Export 3 Photos…"),
    ];
    harness()
        .with_size(egui::vec2(width, height))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, state: &mut Batching| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                let output = BatchBar::new(3, &state.entries).show(ui);
                if output != BatchBarOutput::default() {
                    state.output.push(output);
                }
            },
            Batching {
                entries,
                output: Vec::new(),
            },
        )
}

#[test]
fn select_mode_s_toggle_is_on_the_browser_bar_in_touch_mode_alone() {
    for (mode, drawn) in [(Mode::Standard, false), (Mode::Touch, true)] {
        let mut harness = browsing(mode, BrowserPosition::Left, false, &[]);
        harness.run();
        let toggle = harness.query_by_role_and_label(Role::Button, "Select");
        assert_eq!(toggle.is_some(), drawn, "{mode:?}");
        if drawn {
            toggle.expect("drawn").click();
            harness.run();
            assert_eq!(harness.state().asked, [true]);
        }
    }
}

/// In Select mode a tap on a picture toggles its photo, with Shift or Ctrl held too, and a
/// tap on the empty space between two pictures clears nothing; off, a tap opens it.
#[test]
fn in_select_mode_a_tap_toggles_a_photo() {
    for (on, expected) in [
        (true, BrowserAction::ToggleSelected(2)),
        (false, BrowserAction::Open(2)),
    ] {
        let mut harness = browsing(Mode::Touch, BrowserPosition::Bottom, on, &[0]);
        harness.run();
        harness.get_by_label("IMG_0002.ARW").click();
        harness.run();
        assert_eq!(harness.state().actions, [expected], "{on}");
    }
    let mut harness = browsing(Mode::Touch, BrowserPosition::Bottom, true, &[0]);
    harness.run();
    for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::COMMAND] {
        harness
            .get_by_label("IMG_0002.ARW")
            .click_modifiers(modifiers);
        harness.run();
    }
    let first = harness.get_by_label("IMG_0000.ARW").rect();
    let between = egui::pos2(first.right() + 4.0, first.center().y);
    harness.hover_at(between);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: between,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
    }
    assert_eq!(
        harness.state().actions,
        [BrowserAction::ToggleSelected(2); 2],
        "the modifiers changing nothing, the empty space clearing nothing"
    );
}

/// At a side, one column of any size, the default Medium among them, leaves the browser
/// bar's row room for Select mode's toggle and ⋯, each whole inside the bar.
#[test]
fn a_side_browser_s_one_column_holds_the_bar_s_two_buttons() {
    for size in ThumbnailSize::ALL {
        let mut harness = harness()
            .with_size(egui::vec2(640.0, 420.0))
            .with_context_setup(|ctx| {
                apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
                apertrust_ui::set_mode(ctx, Mode::Touch);
            })
            .build_ui(move |ui| {
                let ctx = ui.ctx().clone();
                let names: Vec<String> = (0..8).map(|i| format!("IMG_{i:04}.ARW")).collect();
                let thumb = |i: usize| Thumb {
                    name: &names[i],
                    edited: false,
                    status: None,
                    selected: false,
                    picture: None,
                    no_preview: false,
                    rating: None,
                };
                let panel = Browser::new(names.len(), Some(0), thumb)
                    .size(size)
                    .position(BrowserPosition::Left)
                    .select_mode(false);
                egui::Panel::left("browser")
                    .exact_size(browser_width(&ctx, size, 1))
                    .resizable(false)
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| panel.show(ui));
            });
        harness.run();
        let bar = harness.get_by_role_and_label(Role::Toolbar, "Browser bar");
        let rect = bar.rect();
        let buttons: Vec<_> = bar
            .query_all_by_role(Role::Button)
            .map(|button| button.rect())
            .collect();
        assert!(
            bar.query_by_role_and_label(Role::Button, "Sort").is_none()
                && bar
                    .query_by_role_and_label(Role::Button, "Thumbnail size")
                    .is_none(),
            "{size:?}: Sort and Zoom are in ⋯"
        );
        let select = bar.get_by_role_and_label(Role::Button, "Select").rect();
        let more = bar.get_by_role_and_label(Role::Button, "More").rect();
        assert_eq!(buttons.len(), 2, "{size:?}: {buttons:?}");
        for (name, button) in [("Select", select), ("More", more)] {
            assert!(
                rect.contains_rect(button),
                "{size:?}: {name} {button:?} in {rect:?}"
            );
        }
        assert!(
            select.right() <= more.left(),
            "{size:?}: {select:?} {more:?}"
        );
    }
}

/// In Touch mode, one column of Small cells at a side makes the Browser as wide as its
/// cells, and one row of them at the bottom, with no captions, as tall as they are: the
/// bar's two buttons fit within, as Standard's do, so choosing Small makes the Browser as
/// small as its thumbnails.
#[test]
fn in_touch_mode_a_browser_of_one_line_of_small_cells_is_as_thin_as_its_cells() {
    let ctx = |mode| {
        let ctx = egui::Context::default();
        apertrust_ui::install(&ctx, Theme::builtin(Builtin::Dark));
        apertrust_ui::set_mode(&ctx, mode);
        ctx
    };
    let (standard, touch) = (ctx(Mode::Standard), ctx(Mode::Touch));
    // One cell, its separator and the scroll bar's lane: 110 points either way.
    let cells = 110.0;
    for position in [
        BrowserPosition::Left,
        BrowserPosition::Right,
        BrowserPosition::Bottom,
    ] {
        for ctx in [&standard, &touch] {
            assert_eq!(
                browser_thickness(ctx, position, ThumbnailSize::Small, false, 1),
                cells,
                "{position:?}"
            );
        }
    }
    assert_eq!(browser_width(&touch, ThumbnailSize::Small, 1), cells);
    assert_eq!(
        browser_height(&touch, ThumbnailSize::Small, false, 1),
        cells
    );
    // Every size and number of lines needs as much in Touch mode as in Standard, no more.
    for size in ThumbnailSize::ALL {
        for lines in 1..=4 {
            assert_eq!(
                browser_width(&touch, size, lines),
                browser_width(&standard, size, lines),
                "{size:?} {lines}"
            );
            for labels in [false, true] {
                assert_eq!(
                    browser_height(&touch, size, labels, lines),
                    browser_height(&standard, size, labels, lines),
                    "{size:?} {labels} {lines}"
                );
            }
        }
    }
}

/// Where `action` is chosen: Sort's or Zoom's button in Standard mode, ⋯'s submenu in Touch
/// mode, and the menu item's name in both.
fn menu_path(action: BrowserBarAction) -> (&'static str, &'static str, &'static str) {
    match action {
        BrowserBarAction::Sort(key) => (
            "Sort",
            "Sort By",
            match key {
                SortKey::CaptureTime => "Capture Time",
                SortKey::FileName => "File Name",
                SortKey::Edited => "Edited",
                SortKey::Rating => "Rating",
            },
        ),
        BrowserBarAction::Descending(false) => ("Sort", "Sort By", "Ascending"),
        BrowserBarAction::Descending(true) => ("Sort", "Sort By", "Descending"),
        BrowserBarAction::Size(size) => (
            "Thumbnail size",
            "Thumbnail Size",
            match size {
                ThumbnailSize::Small => "Small",
                ThumbnailSize::Medium => "Medium",
                ThumbnailSize::Large => "Large",
                ThumbnailSize::ExtraLarge => "Extra Large",
            },
        ),
        BrowserBarAction::Position(_) | BrowserBarAction::Labels => {
            unreachable!("not in Sort's or Zoom's menu: {action:?}")
        }
    }
}

/// Choosing each item of ⋯'s Sort By and Thumbnail Size submenus reports what the same item
/// of Sort's or Zoom's menu does in Standard mode, and shows the same checks.
#[test]
fn more_s_sort_by_and_thumbnail_size_choose_what_sort_and_zoom_choose() {
    let checks = |harness: &Harness<'_, Browsing>| -> Vec<_> {
        ["Capture Time", "File Name", "Edited", "Rating"]
            .into_iter()
            .chain(["Ascending", "Descending"])
            .chain(["Small", "Medium", "Large", "Extra Large"])
            .filter_map(|name| {
                let node = harness.query_by_role_and_label(Role::MenuItemCheckBox, name)?;
                Some((name, node.accesskit_node().toggled()))
            })
            .collect()
    };
    for action in &BrowserBarAction::ALL[..10] {
        let (standard, submenu, item) = menu_path(*action);
        // Sort's or Zoom's menu in Standard mode.
        let mut harness = browsing_with(Mode::Standard, BrowserPosition::Left, None, &[]);
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, standard)
            .click();
        harness.run();
        let in_standard = checks(&harness);
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, item)
            .click();
        harness.run();
        // ⋯'s, in Touch mode.
        let mut touch = browsing_with(Mode::Touch, BrowserPosition::Left, Some(false), &[]);
        touch.run();
        touch.get_by_role_and_label(Role::Button, "More").click();
        touch.run();
        touch.get_by_label(submenu).click();
        touch.run();
        // Its other submenu's items are not drawn while this one is open.
        let in_more = checks(&touch);
        touch
            .get_by_role_and_label(Role::MenuItemCheckBox, item)
            .click();
        touch.run();
        assert_eq!(harness.state().chosen, [*action], "{action:?} in Standard");
        assert_eq!(touch.state().chosen, [*action], "{action:?} in ⋯");
        assert_eq!(in_more, in_standard, "{action:?}: the checks");
        assert!(!in_more.is_empty(), "{action:?}: the submenu's items");
    }
}

/// ⋯'s menu lists Sort By ▸ and Thumbnail Size ▸, then the browser bar's options, which it
/// runs as the right-click menu does: Show Labels, a Position and Help.
#[test]
fn more_s_menu_holds_the_options_after_sort_by_and_thumbnail_size() {
    let mut harness = browsing_with(Mode::Touch, BrowserPosition::Left, None, &[]);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "More").click();
    harness.run();
    let menu = harness.get_by_role_and_label(Role::Menu, "More");
    let entries: Vec<String> = menu
        .query_all_by_role(Role::MenuItem)
        .chain(menu.query_all_by_role(Role::MenuItemCheckBox))
        .map(|item| item.accesskit_node().label().unwrap_or_default())
        .collect();
    let mut sorted = entries.clone();
    sorted.sort();
    let mut expected = [
        "Sort By",
        "Thumbnail Size",
        "Show Labels",
        "Position",
        "Help",
    ];
    expected.sort();
    assert_eq!(sorted, expected, "{entries:?}");
    // Show Labels, a Position's choice and Help.
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Show Labels")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "More").click();
    harness.run();
    harness.get_by_label("Position").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Bottom")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "More").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Help")
        .click();
    harness.run();
    assert_eq!(
        harness.state().chosen,
        [
            BrowserBarAction::Labels,
            BrowserBarAction::Position(BrowserPosition::Bottom)
        ]
    );
    assert!(harness.state().helped);
}

/// ⋯ is a button with a menu named "More" for screen readers, and its tooltip, on a long
/// press in Touch mode, says what the menu holds.
#[test]
fn more_is_named_has_a_menu_and_a_tooltip() {
    let mut harness = browsing_with(Mode::Touch, BrowserPosition::Left, Some(false), &[]);
    harness.run();
    let more = harness.get_by_role_and_label(Role::Button, "More");
    assert_eq!(
        more.accesskit_node().data().has_popup(),
        Some(HasPopup::Menu)
    );
    // Touch mode shows a tooltip on a long press.
    let at = more.rect().center();
    long_press(&mut harness, at);
    assert!(
        harness
            .query_by_label("Sort, thumbnail size and options")
            .is_some()
    );
    assert!(harness.query_by_role(Role::Menu).is_none(), "no menu");
}

/// The menu key and Shift+F10 on ⋯ ask for the Browser's own menu under the button, which
/// the focus goes back to, and its own menu stays shut; AccessKit's ShowContextMenu does
/// the same.
#[test]
fn the_menu_keys_on_more_ask_for_the_browser_s_own_menu() {
    for position in [BrowserPosition::Left, BrowserPosition::Bottom] {
        let mut harness = browsing_with(Mode::Touch, position, Some(false), &[]);
        harness.run();
        let mut asked = 0;
        for (modifiers, key) in [
            (egui::Modifiers::NONE, egui::Key::Menu),
            (egui::Modifiers::SHIFT, egui::Key::F10),
        ] {
            harness.get_by_role_and_label(Role::Button, "More").focus();
            harness.run();
            let under = harness
                .get_by_role_and_label(Role::Button, "More")
                .rect()
                .left_bottom();
            harness.key_press_modifiers(modifiers, key);
            harness.run();
            asked += 1;
            let spaces = &harness.state().spaces;
            assert_eq!(spaces.len(), asked, "{position:?} {key:?}");
            let last = spaces.last().expect("asked for");
            assert_eq!(last.at, under, "{position:?} {key:?}");
            assert!(last.opener.is_some(), "{position:?} {key:?}");
            assert!(harness.query_by_role(Role::Menu).is_none(), "{position:?}");
        }
        // ShowContextMenu, from a screen reader.
        let more = harness.get_by_role_and_label(Role::Button, "More");
        let show = egui::accesskit::Action::ShowContextMenu;
        assert!(more.accesskit_node().data().supports_action(show));
        let (target_node, target_tree) = more.accesskit_node().locate();
        harness.event(egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                target_node,
                target_tree,
                action: show,
                data: None,
            },
        ));
        harness.run();
        assert_eq!(harness.state().spaces.len(), 3, "{position:?}");
    }
}

/// With no photos ⋯ still opens, its Show Labels, Position and Help enabled as in the
/// right-click menu, and its Sort By and Thumbnail Size items drawn disabled as Sort and
/// Zoom are.
#[test]
fn more_opens_with_no_photos_and_only_its_sort_and_size_items_are_disabled() {
    let mut harness = browsing_of(0, Mode::Touch, BrowserPosition::Left, Some(false), &[]);
    harness.run();
    let more = harness.get_by_role_and_label(Role::Button, "More");
    assert!(!more.accesskit_node().is_disabled());
    more.click();
    harness.run();
    let enabled = |harness: &Harness<'_, Browsing>, role, name: &str| {
        !harness
            .get_by_role_and_label(role, name)
            .accesskit_node()
            .is_disabled()
    };
    assert!(enabled(&harness, Role::MenuItemCheckBox, "Show Labels"));
    assert!(enabled(&harness, Role::MenuItem, "Help"));
    harness.get_by_label("Position").click();
    harness.run();
    for name in ["Left", "Right", "Bottom"] {
        assert!(enabled(&harness, Role::MenuItemCheckBox, name), "{name}");
    }
    // Sort By's and Thumbnail Size's items, none of which Sort or Zoom could choose.
    for (submenu, items) in [
        ("Sort By", ["Capture Time", "File Name", "Descending"]),
        ("Thumbnail Size", ["Small", "Large", "Extra Large"]),
    ] {
        harness.get_by_label(submenu).click();
        harness.run();
        for item in items {
            assert!(!enabled(&harness, Role::MenuItemCheckBox, item), "{item}");
        }
    }
    // Help works as it does in the right-click menu: chosen, it is reported.
    harness
        .get_by_role_and_label(Role::MenuItem, "Help")
        .click();
    harness.run();
    assert!(harness.state().helped);
}

/// Where Select mode is not offered, the Touch bar holds ⋯ alone; in Standard mode it holds
/// Sort and Zoom and no ⋯, with Select mode offered or not.
#[test]
fn the_touch_bar_holds_more_alone_where_select_mode_is_not_offered() {
    for select in [None, Some(false)] {
        let mut touch = browsing_with(Mode::Touch, BrowserPosition::Bottom, select, &[]);
        touch.run();
        let bar = touch.get_by_role_and_label(Role::Toolbar, "Browser bar");
        let names: Vec<String> = bar
            .query_all_by_role(Role::Button)
            .map(|button| button.accesskit_node().label().unwrap_or_default())
            .collect();
        let expected: &[&str] = if select.is_some() {
            &["Select", "More"]
        } else {
            &["More"]
        };
        assert_eq!(names, expected, "{select:?}");
        let mut standard = browsing_with(Mode::Standard, BrowserPosition::Bottom, select, &[]);
        standard.run();
        let bar = standard.get_by_role_and_label(Role::Toolbar, "Browser bar");
        let names: Vec<String> = bar
            .query_all_by_role(Role::Button)
            .map(|button| button.accesskit_node().label().unwrap_or_default())
            .collect();
        assert_eq!(names, ["Sort", "Thumbnail size"], "{select:?}");
    }
}

/// A slide from one picture across the next ones reports the run from the photo it began
/// on to the one under the finger.
#[test]
fn in_select_mode_a_slide_reports_the_run() {
    let mut harness = browsing(Mode::Touch, BrowserPosition::Bottom, true, &[]);
    harness.run();
    let at =
        |harness: &Harness<'_, Browsing>, name: &str| harness.get_by_label(name).rect().center();
    let (from, to) = (at(&harness, "IMG_0001.ARW"), at(&harness, "IMG_0003.ARW"));
    harness.hover_at(from);
    harness.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    for step in 1..=8 {
        harness.hover_at(from + (to - from) * (step as f32 / 8.0));
        harness.run();
    }
    harness.event(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    let actions = &harness.state().actions;
    assert_eq!(
        actions.last(),
        Some(&BrowserAction::Slide { from: 1, to: 3 }),
        "{actions:?}"
    );
    assert!(
        (actions.iter()).all(|action| matches!(action, BrowserAction::Slide { from: 1, .. })),
        "a slide, no tap: {actions:?}"
    );
}

/// An item's button chooses it, a submenu's opens its menu, whose item is chosen; Done says
/// so.
#[test]
fn the_batch_bar_reports_what_was_chosen_and_done() {
    let mut harness = batching(640.0, 320.0);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Export 3 Photos…")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Rating")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "rating-3")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Done").click();
    harness.run();
    let chosen = |id: &str| BatchBarOutput {
        chosen: Some(id.to_owned()),
        done: false,
    };
    let done = BatchBarOutput {
        chosen: None,
        done: true,
    };
    assert_eq!(
        harness.state().output,
        [chosen("export"), chosen("rating-3"), done]
    );
    assert!(harness.query_by_label("3 selected").is_some());
}

/// In a Viewer too narrow for every entry, Done keeps its room at the bar's end, whole, and
/// the entries that do not fit before it are left out, the last first.
#[test]
fn in_a_narrow_viewer_the_batch_bar_keeps_done() {
    let width = 300.0;
    let mut harness = batching(width, 48.0);
    harness.run();
    let bar = harness
        .get_by_role_and_label(Role::Toolbar, "Batch bar")
        .rect();
    let done = harness.get_by_role_and_label(Role::Button, "Done").rect();
    assert!(
        bar.contains_rect(done) && done.right() <= width,
        "{done:?} in {bar:?}"
    );
    let shown: Vec<&str> = ["Rating", "Colour Label", "Export 3 Photos…"]
        .into_iter()
        .filter(|name| {
            harness
                .query_by_role_and_label(Role::Button, name)
                .is_some_and(|button| {
                    assert!(button.rect().right() <= done.left(), "{name} before Done");
                    true
                })
        })
        .collect();
    assert_eq!(shown, ["Rating", "Colour Label"]);
}

/// The browser bar in Touch mode, as a row across a column's top and as a column at the
/// bottom's start, with Select mode on and ⋯, and with ⋯ alone, and the batch bar, in
/// Touch mode's sizes.
#[test]
fn select_mode_in_touch_mode_is_photographed() {
    let mut results = SnapshotResults::new();
    for (position, select, name) in [
        (
            BrowserPosition::Left,
            Some(true),
            "touch-browser-bar-select-row",
        ),
        (
            BrowserPosition::Bottom,
            Some(true),
            "touch-browser-bar-select-column",
        ),
        (BrowserPosition::Left, None, "touch-browser-bar-more-row"),
        (
            BrowserPosition::Bottom,
            None,
            "touch-browser-bar-more-column",
        ),
    ] {
        let mut harness = browsing_with(Mode::Touch, position, select, &[0, 2, 3]);
        harness.run();
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    let mut harness = batching(640.0, 48.0);
    harness.run();
    harness.snapshot("touch-batch-bar");
    results.extend_harness(&mut harness);
    results.unwrap();
}
