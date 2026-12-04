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
//! bar): its toggle on the browser bar after Sort, in Touch mode alone, and the batch bar,
//! with how many photos are selected, a button for each entry it is given and Done.

use apertrust_ui::components::{
    BatchBar, BatchBarOutput, Browser, BrowserAction, BrowserPosition, Thumb, ThumbnailSize,
    browser_width,
};
use apertrust_ui::popup::{Entry, Item, Submenu};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Mode, Theme};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotResults};

/// What the Browser is told, and what it reported.
struct Browsing {
    position: BrowserPosition,
    on: bool,
    selected: Vec<usize>,
    asked: Vec<bool>,
    actions: Vec<BrowserAction>,
}

/// The Browser of eight photos at `position`, `selected` marked, the first active, Select
/// mode offered and `on`, in the dark theme in `mode`.
fn browsing(
    mode: Mode,
    position: BrowserPosition,
    on: bool,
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
            |ui, state: &mut Browsing| {
                let names: Vec<String> = (0..8).map(|i| format!("IMG_{i:04}.ARW")).collect();
                let thumb = |i: usize| Thumb {
                    name: &names[i],
                    edited: false,
                    status: None,
                    selected: state.selected.contains(&i),
                    picture: None,
                    no_preview: false,
                    rating: None,
                };
                let output = Browser::new(names.len(), Some(0), thumb)
                    .position(state.position)
                    .count(state.selected.len(), names.len())
                    .select_mode(state.on)
                    .show(ui);
                state.asked.extend(output.select_mode);
                state.actions.extend(output.action);
            },
            Browsing {
                position,
                on,
                selected: selected.to_vec(),
                asked: Vec::new(),
                actions: Vec::new(),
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
/// bar's row room for Sort, Select mode's toggle and Zoom, each whole inside the bar.
#[test]
fn a_side_browser_s_one_column_holds_the_bar_s_three_buttons() {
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
        let buttons = ["Sort", "Select", "Thumbnail size"]
            .map(|name| bar.get_by_role_and_label(Role::Button, name).rect());
        for (name, button) in ["Sort", "Select", "Zoom"].iter().zip(buttons) {
            assert!(
                rect.contains_rect(button),
                "{size:?}: {name} {button:?} in {rect:?}"
            );
        }
        assert!(
            buttons[0].right() <= buttons[1].left() && buttons[1].right() <= buttons[2].left(),
            "{size:?}: {buttons:?}"
        );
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

/// The browser bar with Select mode on, as a row across a column's top and as a column at
/// the bottom's start, and the batch bar, in Touch mode's sizes.
#[test]
fn select_mode_in_touch_mode_is_photographed() {
    let mut results = SnapshotResults::new();
    for (position, name) in [
        (BrowserPosition::Left, "touch-browser-bar-select-row"),
        (BrowserPosition::Bottom, "touch-browser-bar-select-column"),
    ] {
        let mut harness = browsing(Mode::Touch, position, true, &[0, 2, 3]);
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
