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

//! Select mode in Touch mode (decision 94; `docs/gui.md`, Touch mode's layout): its toggle
//! on the browser bar, a tap and a slide on the thumbnails, and the batch bar, through the
//! app's own frame (decision 120).

use apertrust_engine::session::{RatingChange, RatingState, SelectionCommand};
use apertrust_ui::Mode;

use super::*;

/// The folder the tests open, other than the photo's the bench starts with, which closes.
const FOLDER: &str = "/photos/Lisbon";

/// Its photos.
const NAMES: [&str; 5] = ["a.ARW", "b.ARW", "c.ARW", "d.ARW", "e.ARW"];

fn photo(name: &str) -> PathBuf {
    PathBuf::from(FOLDER).join(name)
}

/// The bench in `mode` with [`FOLDER`] open in its Browser, none of its photos
/// active, what it sent so far looked at.
fn folder(mode: Mode) -> Harness<'static, Bench> {
    let settings = Settings {
        mode,
        ..Settings::default()
    };
    // Tall enough for the Browser's column to show every photo.
    let size = egui::vec2(1200.0, 1000.0);
    let mut harness = bench_in(OperatingSystem::Nix, &settings, size, 1.0);
    harness.state_mut().open_folder_at(FOLDER, &NAMES);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// [`folder`] in Touch mode, Select mode turned on by its toggle.
fn selecting() -> Harness<'static, Bench> {
    let mut harness = folder(Mode::Touch);
    press_select(&mut harness);
    assert!(harness.state().shell.selecting());
    harness
}

/// Whether the browser bar shows Select mode's toggle.
fn shows_select(harness: &Harness<'_, Bench>) -> bool {
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Browser bar");
    bar.query_by_role_and_label(Role::Button, "Select")
        .is_some()
}

/// Presses Select mode's toggle on the browser bar.
fn press_select(harness: &mut Harness<'_, Bench>) {
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Browser bar");
    bar.get_by_role_and_label(Role::Button, "Select").click();
    harness.run();
}

/// Taps the thumbnail of `name`.
fn tap(harness: &mut Harness<'_, Bench>, name: &str) {
    harness.get_by_role_and_label(Role::ListItem, name).click();
    harness.run();
}

/// Whether the thumbnail of `name` is marked selected.
fn selected(harness: &Harness<'_, Bench>, name: &str) -> bool {
    let cell = harness.get_by_role_and_label(Role::ListItem, name);
    cell.accesskit_node().is_selected() == Some(true)
}

/// What the app sent since the test last looked, but the view it asks of the Viewer's
/// room, which the batch bar changes as it comes and goes.
fn sent(harness: &mut Harness<'_, Bench>) -> Vec<Command> {
    let sent = harness.state_mut().take_commands().into_iter();
    sent.filter(|command| !matches!(command, Command::View(_)))
        .collect()
}

fn add(name: &str) -> Command {
    Command::Selection(SelectionCommand::Add(photo(name)))
}

/// Whether the batch bar is drawn.
fn batch_bar(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::Toolbar, "Batch bar")
        .is_some()
}

/// Whether the batch bar's count says `words` to screen readers.
fn batch_says(harness: &Harness<'_, Bench>, words: &str) -> bool {
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Batch bar");
    bar.query_by_role_and_label(Role::Label, words).is_some()
}

/// The session tells `names` selected, `active` active, through every command sent.
fn told(harness: &mut Harness<'_, Bench>, names: &[&str], active: Option<&str>) {
    let through = harness.state().record.count();
    harness
        .state()
        .queue(Event::Selection(apertrust_engine::session::Selection {
            photos: names.iter().map(|name| photo(name)).collect(),
            active: active.map(photo),
            previous: true,
            through,
        }));
    harness.run();
}

/// Decision 94: the browser bar holds Select mode's toggle in Touch mode alone, and
/// Standard ends Select mode.
#[test]
fn the_select_toggle_shows_in_touch_mode_alone() {
    let mut harness = folder(Mode::Standard);
    assert!(!shows_select(&harness));
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert!(shows_select(&harness));
    press_select(&mut harness);
    assert!(harness.state().shell.selecting());
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert!(!shows_select(&harness));
    assert!(!harness.state().shell.selecting());
    assert!(!batch_bar(&harness), "no batch bar in Standard");
}

/// Photos opened alone are no collection the session selects in: in Touch mode their
/// browser bar has no Select toggle, and Select mode left on from a folder draws no batch
/// bar over them.
#[test]
fn photos_opened_alone_offer_no_select_mode() {
    let mut harness = selecting();
    let absolute = |path: &str| std::path::absolute(path).expect("absolute");
    let raws = ["/trips/x.ARW", "/trips/y.ARW"].map(absolute);
    harness.state().stand.person().answer = Some(Some(raws.to_vec()));
    harness.state_mut().shell.ask(Ask::Open);
    harness.run();
    assert_eq!(harness.state().mirror.folder.alone_paths(), raws);
    // The Browser drawn again, its photos the ones alone.
    harness.run();
    assert!(!shows_select(&harness));
    assert!(!batch_bar(&harness));
}

/// In Select mode a tap on a thumbnail selects its photo, and a second takes it out,
/// opening none; with Select mode off, a tap opens it.
#[test]
fn in_select_mode_taps_select_and_deselect() {
    let mut harness = selecting();
    tap(&mut harness, "b.ARW");
    assert_eq!(sent(&mut harness), [add("b.ARW")]);
    assert!(selected(&harness, "b.ARW"));
    tap(&mut harness, "c.ARW");
    assert_eq!(sent(&mut harness), [add("c.ARW")]);
    tap(&mut harness, "b.ARW");
    let removed = Command::Selection(SelectionCommand::Remove(photo("b.ARW")));
    assert_eq!(sent(&mut harness), [removed]);
    assert!(!selected(&harness, "b.ARW"));
    assert!(selected(&harness, "c.ARW"));
    assert_eq!(harness.state().mirror.photo.asked(), None, "nothing opened");
    // Select mode off: a tap opens the photo.
    press_select(&mut harness);
    tap(&mut harness, "d.ARW");
    assert_eq!(harness.state().mirror.photo.asked(), Some(&*photo("d.ARW")));
}

/// Slides from the thumbnail of `from` to that of `to` in eight steps, the finger held
/// there; returns where it is.
fn slide(harness: &mut Harness<'_, Bench>, from: &str, to: &str) -> egui::Pos2 {
    let at = |harness: &Harness<'_, Bench>, name: &str| {
        let cell = harness.get_by_role_and_label(Role::ListItem, name);
        cell.rect().center()
    };
    let (from, to) = (at(harness, from), at(harness, to));
    harness.drag_at(from);
    harness.run();
    for step in 1..=8 {
        harness.hover_at(from + (to - from) * (step as f32 / 8.0));
        harness.run();
    }
    to
}

/// A slide from one thumbnail across the next ones adds each photo it crosses, from the
/// one it began on to the one under the finger, shown as it goes and sent as the finger
/// lifts, one `Set` of the photos selected.
#[test]
fn in_select_mode_a_slide_selects_a_run() {
    let mut harness = selecting();
    let to = slide(&mut harness, "b.ARW", "d.ARW");
    let marked = |harness: &Harness<'_, Bench>| NAMES.map(|name| selected(harness, name));
    let run = [false, true, true, true, false];
    assert_eq!(marked(&harness), run, "shown as it goes");
    assert_eq!(
        sent(&mut harness),
        [],
        "nothing sent while the finger is down"
    );
    harness.drop_at(to);
    harness.run();
    let photos = ["b.ARW", "c.ARW", "d.ARW"].map(photo).to_vec();
    let set = Command::Selection(SelectionCommand::Set(photos));
    assert_eq!(sent(&mut harness), [set]);
    assert_eq!(marked(&harness), run, "kept as sent");
}

/// One slide across three photos is one change of the selection: Select › Previous
/// Selection after it puts back the selection from before it, the session keeping the
/// selection from before its last change (decision 90).
#[test]
fn in_select_mode_previous_selection_after_a_slide_puts_back_the_selection_before_it() {
    let mut harness = selecting();
    // The session's selection and the one from before its last change, as it keeps them.
    let (mut now, mut earlier) = (Vec::new(), None);
    harness.state().record.answer(move |command, through| {
        let Command::Selection(command) = command else {
            return Vec::new();
        };
        let next = match command {
            SelectionCommand::Add(photo) => [now.clone(), vec![photo.clone()]].concat(),
            SelectionCommand::Set(photos) => photos.clone(),
            SelectionCommand::Previous => Option::clone(&earlier).expect("an earlier one"),
            other => panic!("not sent here: {other:?}"),
        };
        let before = std::mem::replace(&mut now, next);
        if !before.is_empty() {
            earlier = Some(before);
        }
        let selection = apertrust_engine::session::Selection {
            photos: now.clone(),
            active: None,
            previous: earlier.is_some(),
            through,
        };
        vec![Event::Selection(selection)]
    });
    tap(&mut harness, "a.ARW");
    let to = slide(&mut harness, "b.ARW", "d.ARW");
    harness.drop_at(to);
    harness.run();
    harness.run();
    let marked = |harness: &Harness<'_, Bench>| NAMES.map(|name| selected(harness, name));
    assert_eq!(marked(&harness), [true, true, true, true, false]);
    sent(&mut harness);
    press_action(&mut harness, ActionId::PREVIOUS_SELECTION);
    harness.run();
    let previous = Command::Selection(SelectionCommand::Previous);
    assert_eq!(sent(&mut harness), [previous]);
    assert_eq!(marked(&harness), [true, false, false, false, false]);
}

/// The batch bar shows while Select mode is on, its count following the selection as each
/// tap shows it; Done leaves Select mode and keeps the selection.
#[test]
fn the_batch_bar_s_count_follows_the_selection() {
    let mut harness = folder(Mode::Touch);
    assert!(!batch_bar(&harness));
    press_select(&mut harness);
    assert!(batch_says(&harness, "0 selected"));
    tap(&mut harness, "b.ARW");
    assert!(batch_says(&harness, "1 selected"));
    tap(&mut harness, "c.ARW");
    assert!(batch_says(&harness, "2 selected"));
    tap(&mut harness, "b.ARW");
    assert!(batch_says(&harness, "1 selected"));
    sent(&mut harness);
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Batch bar");
    bar.get_by_role_and_label(Role::Button, "Done").click();
    harness.run();
    assert!(!batch_bar(&harness));
    assert!(!harness.state().shell.selecting());
    assert!(selected(&harness, "c.ARW"));
    assert_eq!(sent(&mut harness), [], "the selection kept");
}

/// Hides or shows the Browser by the Toolbar's button or by Ctrl+Shift+B, the `browser`
/// action's two doors on the bench.
fn flip_browser(harness: &mut Harness<'_, Bench>, button: bool) {
    if button {
        let bar = super::benches::toolbar(harness);
        let mut found = harness.query_all_by_role_and_label(Role::Button, "Browser");
        found
            .find(|node| bar.contains(node.rect().center()))
            .unwrap()
            .click();
    } else {
        let modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
        harness.key_press_modifiers(modifiers, Key::B);
    }
    harness.run();
}

/// Hiding the Browser, by any of its doors, leaves Select mode and keeps the selection, and
/// showing it again does not turn Select mode back on.
#[test]
fn hiding_the_browser_leaves_select_mode_and_keeps_the_selection() {
    for button in [true, false] {
        let mut harness = selecting();
        tap(&mut harness, "b.ARW");
        tap(&mut harness, "c.ARW");
        assert!(batch_says(&harness, "2 selected"), "button {button}");
        sent(&mut harness);
        flip_browser(&mut harness, button);
        assert!(!harness.state().shell.selecting(), "button {button}");
        assert!(!batch_bar(&harness), "button {button}");
        assert_eq!(
            sent(&mut harness),
            [],
            "the selection kept, button {button}"
        );
        flip_browser(&mut harness, button);
        assert!(!harness.state().shell.selecting(), "button {button}");
        assert!(!batch_bar(&harness), "button {button}");
        assert!(selected(&harness, "b.ARW"), "button {button}");
        assert!(selected(&harness, "c.ARW"), "button {button}");
    }
}

/// With a photo open, an action chosen on the batch bar acts as a thumbnail's menu's item
/// does, on every selected photo: Rating ▸ 3 stars rates the three.
#[test]
fn with_a_photo_open_an_action_on_the_batch_bar_acts_on_every_selected_photo() {
    let mut harness = folder(Mode::Touch);
    // a.ARW opened by a tap before Select mode, as the session tells it.
    tap(&mut harness, "a.ARW");
    let asked = harness.state().record.sent();
    let open = asked
        .iter()
        .rposition(|command| matches!(command, Command::Open(_)));
    let open = open.expect("a.ARW asked for") as u64 + 1;
    harness.state().open(Photo {
        path: photo("a.ARW"),
        ..crate::testing::mirror::photo(open)
    });
    harness.run();
    press_select(&mut harness);
    tap(&mut harness, "b.ARW");
    tap(&mut harness, "c.ARW");
    told(&mut harness, &["a.ARW", "b.ARW", "c.ARW"], Some("a.ARW"));
    let through = harness.state().record.count();
    harness.state().queue(Event::Rating(RatingState {
        through,
        photo: photo("a.ARW"),
        rating: Default::default(),
    }));
    harness.run();
    sent(&mut harness);
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Batch bar");
    bar.get_by_role_and_label(Role::Button, "Rating").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "3 stars")
        .click();
    harness.run();
    let rated = Command::Rate {
        photos: ["a.ARW", "b.ARW", "c.ARW"].map(photo).to_vec(),
        change: RatingChange::Stars(3),
    };
    assert_eq!(sent(&mut harness), [rated]);
}

/// Selects `names` in Select mode with no photo open, as the session tells it.
fn selecting_with_none_open(names: &[&str]) -> Harness<'static, Bench> {
    let mut harness = selecting();
    for name in names {
        tap(&mut harness, name);
    }
    told(&mut harness, names, None);
    assert_eq!(harness.state().mirror.photo.asked(), None, "nothing open");
    sent(&mut harness);
    harness
}

/// Chooses `item` in the batch bar's submenu `button`.
fn choose(harness: &mut Harness<'_, Bench>, button: &str, item: &str) {
    let bar = harness.get_by_role_and_label(Role::Toolbar, "Batch bar");
    bar.get_by_role_and_label(Role::Button, button).click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, item)
        .click();
    harness.run();
}

/// With no photo open, Rating ▸ 3 stars on the batch bar rates every selected photo, one
/// as well as several (#1118).
#[test]
fn with_no_photo_open_rating_on_the_batch_bar_rates_every_selected_photo() {
    for names in [&["b.ARW"][..], &["b.ARW", "c.ARW"]] {
        let mut harness = selecting_with_none_open(names);
        choose(&mut harness, "Rating", "3 stars");
        let rated = Command::Rate {
            photos: names.iter().map(|name| photo(name)).collect(),
            change: RatingChange::Stars(3),
        };
        assert_eq!(sent(&mut harness), [rated], "{names:?}");
    }
}

/// With no photo open, a colour label on the batch bar turns on for every selected photo
/// unless every one has it, as darktable's does on a list, and off where every one does.
#[test]
fn with_no_photo_open_a_label_turns_on_unless_every_selected_photo_has_it() {
    let mut harness = selecting_with_none_open(&["b.ARW", "c.ARW"]);
    let red = |harness: &Harness<'_, Bench>, name: &str| {
        let rating = apertrust_engine::session::Rating {
            labels: 0b1,
            ..Default::default()
        };
        let photo = photo(name);
        harness.state().queue(Event::Rated { photo, rating });
    };
    red(&harness, "b.ARW");
    harness.run();
    let label = |on| Command::Rate {
        photos: ["b.ARW", "c.ARW"].map(photo).to_vec(),
        change: RatingChange::Label { label: 0, on },
    };
    choose(&mut harness, "Colour Label", "Red label");
    assert_eq!(sent(&mut harness), [label(true)]);
    red(&harness, "c.ARW");
    harness.run();
    choose(&mut harness, "Colour Label", "Red label");
    assert_eq!(sent(&mut harness), [label(false)]);
}
