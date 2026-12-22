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

//! An arrow in the frame right after Tab gave a widget that keeps its arrows the focus is
//! the widget's, as in any frame after (`docs/gui.md`, Keyboard and actions).

use apertrust_ui::testing::harness;

use super::*;

/// How the widget is given the focus again: by Tab from the widget before it, or by
/// Shift+Tab from the item named after it, as a History line is, whose rocker shows only
/// while it has the focus.
enum Reach {
    Tab,
    ShiftTab(Role, &'static str),
}

/// Where the focus is after the arrow: on the widget, whose value the arrow changed, or
/// on the item named, where the arrow moves the focus inside the widget.
enum Then {
    Stays,
    Moves(&'static str),
}

/// A widget that keeps its arrows, which `setup` shows and gives the focus; reached again
/// as `reach` says, then `key` pressed on it.
struct Case {
    name: &'static str,
    setup: fn(&mut Harness<'_, Bench>),
    reach: Reach,
    key: Key,
    then: Then,
}

/// Gives the focus to the item `name` in `role`.
fn focus(harness: &mut Harness<'_, Bench>, role: Role, name: &str) {
    harness.get_by_role_and_label(role, name).focus();
    harness.run();
}

/// Find Tool… open, its search finding the tools named with "colour".
fn find_colour(harness: &mut Harness<'_, Bench>) {
    harness.state_mut().shell.toggle_find();
    harness.run();
    let field = harness.get_by_role_and_label(Role::SearchInput, "Find a tool");
    field.type_text("colour");
    harness.run();
}

const CASES: [Case; 7] = [
    Case {
        name: "the Tools panel's edge",
        setup: |harness| focus(harness, Role::Splitter, "Tools panel width"),
        reach: Reach::Tab,
        key: Key::ArrowLeft,
        then: Then::Stays,
    },
    Case {
        name: "the Browser's edge",
        setup: |harness| focus(harness, Role::Splitter, "Browser width"),
        reach: Reach::Tab,
        key: Key::ArrowRight,
        then: Then::Stays,
    },
    Case {
        name: "a cell of the Browser",
        setup: |harness| {
            let names = ["a.ARW", "b.ARW", "c.ARW", "d.ARW", "e.ARW"];
            harness.state_mut().open_folder_at("/photos", &names);
            harness.run();
            focus(harness, Role::ListItem, "a.ARW");
        },
        reach: Reach::Tab,
        key: Key::ArrowDown,
        then: Then::Moves("b.ARW"),
    },
    Case {
        name: "the search of Find Tool…",
        setup: |harness| {
            find_colour(harness);
            focus(harness, Role::SearchInput, "Find a tool");
        },
        reach: Reach::Tab,
        key: Key::ArrowDown,
        then: Then::Moves("Colour Calibration"),
    },
    Case {
        name: "a tool Find Tool… found",
        setup: |harness| {
            find_colour(harness);
            focus(harness, Role::Button, "Colour Calibration");
        },
        reach: Reach::Tab,
        key: Key::ArrowDown,
        then: Then::Moves("Colour Equalizer"),
    },
    Case {
        name: "the first tool Find Tool… found",
        setup: |harness| {
            find_colour(harness);
            focus(harness, Role::Button, "Colour Calibration");
        },
        reach: Reach::Tab,
        key: Key::ArrowUp,
        then: Then::Moves("Colour Calibration"),
    },
    Case {
        name: "a line of the History tab",
        setup: |harness| {
            harness.state_mut().shell.workspace.panel_tab = HISTORY;
            let steps = vec![
                crate::testing::history::step(7, &["exposure"], None),
                crate::testing::history::step(8, &["grain"], None),
                crate::testing::history::step(9, &["vignetting"], None),
            ];
            let history = crate::testing::history::history(3, steps, None, None);
            harness.state().queue(Event::History(history));
            harness.run();
            focus(harness, Role::TreeItem, "Step 2: Grain");
        },
        reach: Reach::ShiftTab(Role::TreeItem, "Step 1: Exposure"),
        key: Key::ArrowDown,
        then: Then::Moves("Step 1: Exposure"),
    },
];

/// What screen readers hear of the focused widget's value.
fn said(harness: &Harness<'_, Bench>) -> String {
    let node = harness.get_by(|node| node.is_focused()).accesskit_node();
    format!("{:?} {:?}", node.value(), node.numeric_value())
}

/// Tab into a widget that keeps its arrows, then one of them in the very next frame, with
/// no frame between: the widget has the arrow, and the focus stays with it, as it does in
/// any frame after, F6 into it the same.
#[test]
fn an_arrow_right_after_tab_stays_with_the_widget() {
    let mut wrong = Vec::new();
    for case in &CASES {
        let mut harness = bench(OperatingSystem::Windows);
        harness.state().open_sized([6000, 4000]);
        harness.run();
        (case.setup)(&mut harness);
        let widget = focused(&harness);
        let before = said(&harness);
        match case.reach {
            Reach::Tab => {
                harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
                harness.run();
                press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
            }
            Reach::ShiftTab(role, after) => {
                focus(&mut harness, role, after);
                press_in_frame(&mut harness, Modifiers::SHIFT, Key::Tab);
            }
        }
        assert_eq!(focused(&harness), widget, "{}", case.name);
        press_in_frame(&mut harness, Modifiers::NONE, case.key);
        harness.run();
        let kept = match case.then {
            Then::Stays => focused(&harness) == widget && said(&harness) != before,
            Then::Moves(name) => focused_name(&harness) == name,
        };
        if !kept {
            wrong.push((case.name, focused_name(&harness)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A point picker's mark on the photo given the focus by Tab from a button above the
/// photo, then ↑ in the very next frame: the mark moves up, and the focus stays on it.
#[test]
fn an_arrow_right_after_tab_moves_the_picker_s_mark() {
    use apertrust_engine::session::{PhotoModeRef, Region};
    let mut harness = harness()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, sent: &mut Vec<PhotoModeCommand>| {
                let above =
                    egui::Rect::from_min_size(egui::pos2(100.0, 40.0), egui::vec2(400.0, 30.0));
                ui.put(above, egui::Button::new("Above"));
                let photo =
                    egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(400.0, 300.0));
                let on = pickers::OnPhoto {
                    picker: PhotoModeRef::ColourPicker,
                    kind: PickerKind::Point,
                    area: photo,
                    photo,
                    fitted: photo.size(),
                    pixels: [400, 300],
                    region: Region::Point([0.5, 0.5]),
                    switched: Region::Area([0.02, 0.02, 0.98, 0.98]),
                    colour: egui::Color32::GRAY,
                    name: "",
                    label: "",
                    badge: apertrust_ui::Icon::Pick,
                    panning: false,
                };
                sent.extend(pickers::on_photo(ui, &on).commands);
            },
            Vec::new(),
        );
    harness.run();
    harness.get_by_label("Above").focus();
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
    assert_eq!(focused(&harness), Some(pickers::photo_id()));
    press_in_frame(&mut harness, Modifiers::NONE, Key::ArrowUp);
    harness.run();
    assert_eq!(focused(&harness), Some(pickers::photo_id()));
    let up = PhotoModeCommand::Point {
        at: [0.5, 0.5 - 1.0 / 300.0],
        done: true,
        keys: Default::default(),
    };
    assert_eq!(harness.state(), &[up]);
}

/// The start window's list given the focus by Tab, then ↓ in the very next frame: the
/// second recent is chosen and has the focus, the list keeping it.
#[test]
fn an_arrow_right_after_tab_chooses_in_the_start_window_s_list() {
    let photos = crate::testing::settings::Folder::new("start-arrow-after-tab");
    let (lisbon, krakow) = (photos.0.join("Lisbon"), photos.0.join("Kraków"));
    let mut harness = bench(OperatingSystem::Windows);
    let kept = &mut harness.state_mut().shell.recents;
    for folder in [&krakow, &lisbon] {
        std::fs::create_dir_all(folder).expect("made");
        kept.opened(recents::OpenKind::Folder, folder.clone());
    }
    harness.state_mut().close();
    harness.run();
    assert!(harness.state().start.shown);
    assert_eq!(focused_name(&harness), "Lisbon");
    let first = focused(&harness);
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
    assert_eq!(focused(&harness), first);
    press_in_frame(&mut harness, Modifiers::NONE, Key::ArrowDown);
    harness.run();
    assert_eq!(focused_name(&harness), "Kraków");
}

/// The customise mode's line given the focus by Tab from Done, then → in the very next
/// frame: the line chooses its first entry and keeps the focus, never giving it to Done.
#[test]
fn an_arrow_right_after_tab_chooses_on_the_customised_toolbar() {
    let chosen = |harness: &Harness<'_, Bench>| -> Vec<String> {
        (harness.query_all_by_role(Role::ListBoxOption))
            .filter(|option| option.accesskit_node().is_selected() == Some(true))
            .map(|option| option.accesskit_node().label().unwrap_or_default())
            .collect()
    };
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.start_customising(None, &ctx);
    harness.run();
    assert_eq!(focused_name(&harness), "Toolbar");
    let line = focused(&harness);
    assert!(chosen(&harness).is_empty());
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness), "Done");
    press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
    assert_eq!(focused(&harness), line);
    press_in_frame(&mut harness, Modifiers::NONE, Key::ArrowRight);
    harness.run();
    assert_eq!(focused(&harness), line);
    assert_eq!(chosen(&harness), ["Browser"]);
}
