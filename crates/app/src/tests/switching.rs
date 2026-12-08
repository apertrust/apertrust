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

//! A switch to another photo: what is drawn and what never reaches it.

use super::*;

/// A drag along Exposure's slider, then a double-click on it and → with it focused,
/// each in frames of its own: what a person does to change or reset it.
fn work_exposure_slider(harness: &mut Harness<'_, Editing>) {
    let slider = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect();
    let (from, to) = (slider.center(), slider.center() + egui::vec2(40.0, 0.0));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(from);
    harness.run();
    harness.event(button(from, true));
    harness.run();
    for step in 1..=4 {
        let at = from + (to - from) * (step as f32 / 4.0);
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
    }
    harness.event(button(to, false));
    harness.run();
    for _ in 0..2 {
        harness.event(button(from, true));
        harness.event(button(from, false));
    }
    harness.run();
    harness.key_press(egui::Key::ArrowRight);
    harness.run();
}

/// A switch to another photo: every frame from the click until the next photo's values
/// arrive draws the photo left's values, never a frame of the defaults, as they were
/// for `HELD_PLAIN`, saying nothing of the opening, then disabled with their tooltip;
/// no control takes a drag, a double-click or a key meanwhile, not even one focused
/// before the switch; the next photo's values replace them in one frame.
#[test]
fn a_switch_draws_the_photo_left_until_the_next_one_s_values_arrive() {
    use crate::testing::mirror::photo;
    let report = photo_values;
    let folder = crate::testing::settings::Folder::new("panel-switch");
    let mut harness = editing(&folder);
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(report(1.5, 1)));
    mirror.apply(Event::Scopes(crate::testing::scopes::reading(
        true, false, false,
    )));
    harness.run();
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+1.500 EV"), false)
    );
    // Live, the slider takes the person's changes.
    work_exposure_slider(&mut harness);
    assert!(!harness.state().changes.is_empty());
    harness.state_mut().changes.clear();
    // Another photo is asked for, the slider focused: every frame until `HELD_PLAIN`
    // draws the photo left's values as they were, saying nothing of the opening, and
    // takes nothing.
    let left = Instant::now();
    harness
        .state_mut()
        .mirror
        .opening(PathBuf::from("/photos/b.ARW"), 2, left);
    let tip = "Opening b…";
    let saying = |harness: &Harness<'_, Editing>| {
        (harness.query_all_by_role(Role::Group))
            .filter(|row| row.accesskit_node().description().as_deref() == Some(tip))
            .count()
    };
    let reset_disabled = |harness: &Harness<'_, Editing>| {
        let reset = harness.get_by_role_and_label(Role::Button, "Reset Exposure");
        reset.accesskit_node().is_disabled()
    };
    for _ in 0..3 {
        harness.run();
        assert_eq!(
            exposure_slider(&harness),
            (String::from("+1.500 EV"), false)
        );
        assert!(!reset_disabled(&harness));
        assert_eq!(saying(&harness), 0);
        assert_eq!(graph_says_in(&harness, "Histogram"), "Nothing measured yet");
    }
    // A key for the slider focused before the switch reaches nothing.
    harness.key_press(egui::Key::ArrowRight);
    harness.run();
    assert_eq!(harness.state().changes, []);
    work_exposure_slider(&mut harness);
    assert_eq!(harness.state().changes, []);
    assert_eq!(harness.state().sent, []);
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+1.500 EV"), false)
    );
    // From `HELD_PLAIN` on, disabled, each row saying why; still taking nothing.
    let mirror = &mut harness.state_mut().mirror;
    let next = mirror.let_go(left + mirror::HELD_PLAIN);
    assert_eq!(next, Some(mirror::HELD_FOR - mirror::HELD_PLAIN));
    harness.run();
    assert_eq!(exposure_slider(&harness), (String::from("+1.500 EV"), true));
    assert!(reset_disabled(&harness));
    assert!(saying(&harness) > 1);
    work_exposure_slider(&mut harness);
    assert_eq!(harness.state().changes, []);
    assert_eq!(harness.state().sent, []);
    // Its metadata and values arrive in one batch: the next frame is the next photo's.
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(2)));
    mirror.apply(Event::Values(report(0.5, 2)));
    harness.run();
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+0.500 EV"), false)
    );
    assert_eq!(graph_says_in(&harness, "Histogram"), "Nothing measured yet");
    // Every tab's sections, live, keep ids of their own: the Effects tab's three among
    // them, whose sliders share names.
    for tab in (ADJUST + 1..HISTORY).filter(|tab| default_enabled()[*tab]) {
        harness.state_mut().shell.workspace.panel_tab = tab;
        harness.run();
        for title in titles(tab) {
            assert!(has_button(&harness, &title), "{title}'s header");
        }
    }
}

/// The photo left's values, held as another photo opens, end in no photo once that
/// open fails, or once it has gone [`mirror::HELD_FOR`] with none of its values.
#[test]
fn a_switch_that_fails_or_is_slow_ends_in_no_photo() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-switch-ends");
    let mut harness = editing(&folder);
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 1)));
    mirror.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    harness.run();
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+1.500 EV"), false)
    );
    harness
        .state_mut()
        .mirror
        .apply(Event::Failed(SessionError::Open {
            open: 2,
            error: Box::new(SessionError::NotAMosaic),
        }));
    harness.run();
    draws_no_photo(&harness, ADJUST);
    assert_eq!(exposure_slider(&harness), (String::from("+0.000 EV"), true));

    // Slow: held until `HELD_FOR` after the click, then no photo.
    let mirror = &mut harness.state_mut().mirror;
    mirror.opening(PathBuf::from("/photos/a.ARW"), 3, Instant::now());
    mirror.apply(Event::Opened(photo(3)));
    mirror.apply(Event::Values(photo_values(1.0, 3)));
    let asked = Instant::now();
    mirror.opening(PathBuf::from("/photos/c.ARW"), 4, asked);
    let early = mirror.let_go(asked + mirror::HELD_FOR / 2);
    assert_eq!(early, Some(mirror::HELD_FOR / 2));
    harness.run();
    assert_eq!(exposure_slider(&harness), (String::from("+1.000 EV"), true));
    let ended = harness.state_mut().mirror.let_go(asked + mirror::HELD_FOR);
    assert_eq!(ended, None);
    harness.run();
    draws_no_photo(&harness, ADJUST);
}

/// A number typed in Exposure's value field and not yet committed, as another photo is
/// asked for with no click, by a menu or a key: the switch drops it, as Escape does, so
/// it never reaches the next photo, even one live by the next frame.
#[test]
fn a_value_typed_before_a_switch_never_reaches_the_next_photo() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-switch-draft");
    let mut harness = editing(&folder);
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 1)));
    harness.run();
    // The track focused by a click, then Enter opens its field, and "2" is typed.
    let slider = harness.get_by_role_and_label(Role::Slider, "Exposure");
    slider.click();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.run();
    harness.event(egui::Event::Text("2".to_owned()));
    harness.run();
    harness.get_by_role_and_label(Role::TextInput, "Exposure, in EV");
    harness.state_mut().changes.clear();
    // The switch, then the next photo live before the frame after it.
    harness
        .state_mut()
        .mirror
        .opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    harness.run();
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(2)));
    mirror.apply(Event::Values(photo_values(0.5, 2)));
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(harness.state().changes, []);
    assert_eq!(harness.state().sent, []);
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+0.500 EV"), false)
    );
}

/// A slider held through a switch, by a key with the button still down: its drag ends
/// with the switch, so moving on once the next photo is live changes nothing of it.
#[test]
fn a_drag_begun_before_a_switch_never_reaches_the_next_photo() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-switch-drag");
    let mut harness = editing(&folder);
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 1)));
    harness.run();
    let slider = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect();
    let from = slider.center();
    let at = |step: f32| from + egui::vec2(10.0 * step, 0.0);
    harness.hover_at(from);
    harness.run();
    harness.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    for step in 1..=2 {
        harness.event(egui::Event::PointerMoved(at(step as f32)));
        harness.run();
    }
    assert!(!harness.state().changes.is_empty());
    harness.state_mut().changes.clear();
    // The switch, then the next photo live at once, the button still down.
    harness
        .state_mut()
        .mirror
        .opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    harness.run();
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(2)));
    mirror.apply(Event::Values(photo_values(0.5, 2)));
    harness.run();
    for step in 3..=6 {
        harness.event(egui::Event::PointerMoved(at(step as f32)));
        harness.run();
    }
    harness.event(egui::Event::PointerButton {
        pos: at(6.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert_eq!(harness.state().changes, []);
    assert_eq!(harness.state().sent, []);
}

/// A slider held through a switch whose next photo is live in the drain after it, so no
/// frame draws the values plain: the drag ends as the open photo changes, and moving on
/// sets nothing on the next photo.
#[test]
fn a_drag_held_through_a_switch_to_a_live_photo_never_reaches_it() {
    use crate::testing::mirror::photo;
    // Each frame as the app runs it: the open photo's number checked before it
    // (`App::raw_input_hook`), which the bench does not run.
    let mut seen = None;
    let mut run = |harness: &mut Harness<'_, Editing>| {
        let open = harness.state().mirror.photo.open();
        let_go_on_switch(&harness.ctx, open, &mut seen, false);
        harness.run();
    };
    let folder = crate::testing::settings::Folder::new("panel-switch-drag-live");
    let mut harness = editing(&folder);
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 1)));
    run(&mut harness);
    let slider = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect();
    let from = slider.center();
    let at = |step: f32| from + egui::vec2(10.0 * step, 0.0);
    harness.hover_at(from);
    run(&mut harness);
    harness.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    run(&mut harness);
    for step in 1..=2 {
        harness.event(egui::Event::PointerMoved(at(step as f32)));
        run(&mut harness);
    }
    assert!(!harness.state().changes.is_empty());
    harness.state_mut().changes.clear();
    // The switch after the frame's Tools panel, then the next photo live in the next
    // frame's drain, the button still down: no frame draws the values plain.
    let mirror = &mut harness.state_mut().mirror;
    mirror.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    mirror.apply(Event::Opened(photo(2)));
    mirror.apply(Event::Values(photo_values(0.5, 2)));
    assert_eq!(mirror.inert(), None);
    run(&mut harness);
    assert_eq!(harness.ctx.dragged_id(), None);
    for step in 3..=6 {
        harness.event(egui::Event::PointerMoved(at(step as f32)));
        run(&mut harness);
    }
    harness.event(egui::Event::PointerButton {
        pos: at(6.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    run(&mut harness);
    assert_eq!(harness.state().changes, []);
    assert_eq!(harness.state().sent, []);
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+0.500 EV"), false)
    );
}

/// A Toolbar item dragged in the customise mode keeps its drag through a switch, to end
/// as the button comes up; the open photo's number is taken in all the same.
#[test]
fn a_drag_in_the_customise_mode_is_kept_through_a_switch() {
    let ctx = egui::Context::default();
    let dragged = egui::Id::unique("toolbar-item");
    ctx.set_dragged_id(dragged);
    let mut seen = Some(1);
    let_go_on_switch(&ctx, None, &mut seen, true);
    assert_eq!((ctx.dragged_id(), seen), (Some(dragged), None));
    let_go_on_switch(&ctx, Some(2), &mut seen, false);
    assert_eq!((ctx.dragged_id(), seen), (None, Some(2)));
}

/// A switch as the session's events come: the next photo's metadata in one drain draws
/// the photo left's values still, never the defaults; its first values, not yet live,
/// within `HELD_PLAIN` of the switch draw as live, saying nothing of the opening and
/// taking no input; from then on disabled, saying why, until it is live.
#[test]
fn the_next_photo_opening_draws_plain_until_held_plain() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-switch-stage-two");
    let mut harness = editing(&folder);
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 1)));
    harness.run();
    let left = Instant::now();
    harness
        .state_mut()
        .mirror
        .opening(PathBuf::from("/photos/b.ARW"), 2, left);
    harness.run();
    let opened = Photo {
        path: PathBuf::from("/photos/b.ARW"),
        ..photo(2)
    };
    harness.state_mut().mirror.apply(Event::Opened(opened));
    harness.run();
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+1.500 EV"), false)
    );
    let not_live = Values {
        live: false,
        ..photo_values(0.5, 2)
    };
    harness.state_mut().mirror.apply(Event::Values(not_live));
    let saying = |harness: &Harness<'_, Editing>| {
        (harness.query_all_by_role(Role::Group))
            .filter(|row| row.accesskit_node().description().as_deref() == Some("Opening b…"))
            .count()
    };
    harness.run();
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+0.500 EV"), false)
    );
    assert_eq!(saying(&harness), 0);
    work_exposure_slider(&mut harness);
    assert_eq!(harness.state().changes, []);
    assert_eq!(harness.state().sent, []);
    // From `HELD_PLAIN` on, disabled, saying why.
    harness.state_mut().mirror.let_go(left + mirror::HELD_PLAIN);
    harness.run();
    assert_eq!(exposure_slider(&harness), (String::from("+0.500 EV"), true));
    assert!(saying(&harness) > 1);
    // Live: enabled.
    let live = photo_values(0.5, 2);
    harness.state_mut().mirror.apply(Event::Values(live));
    harness.run();
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+0.500 EV"), false)
    );
    assert_eq!(saying(&harness), 0);
}
