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

//! The cursors' well and the picker cursors (decision 104).

use super::*;

/// The cursors' well on the Toolbar (decision 104; `docs/cursors.md`): Select chosen at
/// start; each cursor chosen from its face, its group's list and its key, which the
/// well shows checked, a picker cursor as its picker turns on; Esc back to Select; K
/// White balance's; A held borrowing Pan and giving the cursor back on release.
#[test]
fn the_cursors_are_chosen_from_the_well_and_their_keys() {
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    let checked = |harness: &Harness<'_, Bench>, name: &str| {
        let face = harness.get_by_role_and_label(Role::RadioButton, name);
        face.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    };
    let exposure = cursors::Cursor {
        owner: cursors::Owner::Tool("exposure"),
        id: "exposure",
    };
    for os in [OperatingSystem::Mac, OperatingSystem::Windows] {
        let mut harness = bench(os);
        harness.run();
        assert_eq!(chosen(&harness), cursors::Cursor::SELECT, "{os:?}");
        assert!(checked(&harness, "Select, Esc"), "{os:?}");
        harness
            .get_by_role_and_label(Role::RadioButton, "Pan, A")
            .click();
        harness.run();
        assert_eq!(chosen(&harness), cursors::Cursor::PAN);
        assert!(checked(&harness, "Pan, A"));
        // Pick's list, its cursors with their keys: Exposure's turns its picker on, which
        // chooses it.
        harness
            .get_by_role_and_label(Role::Button, "Pick cursors")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, "Exposure picker")
            .click();
        harness.run();
        assert_eq!(chosen(&harness), exposure, "{os:?}");
        assert!(checked(&harness, "Exposure picker"));
        // Its key chooses White balance's, which the face shows from now on.
        harness.key_press(Key::K);
        harness.run();
        assert_eq!(chosen(&harness), SPOT, "{os:?}");
        assert!(checked(&harness, "White balance picker, K"));
        assert_eq!(
            harness
                .state()
                .shell
                .cursors
                .mode
                .active(apertrust_tools::CursorGroup::Pick),
            Some(SPOT)
        );
        // A held borrows Pan, the cursor chosen coming back on release.
        harness.key_down(Key::A);
        harness.run();
        assert_eq!(
            harness.state().shell.cursors.mode.acting(),
            cursors::Cursor::PAN
        );
        assert_eq!(chosen(&harness), SPOT);
        harness.key_up(Key::A);
        harness.run();
        assert_eq!(harness.state().shell.cursors.mode.acting(), SPOT);
        // Esc ends the picker on wherever the focus is, the chevron its list gave the
        // focus back to among them, and goes back to Select.
        harness.key_press(Key::Escape);
        harness.run();
        assert_eq!(chosen(&harness), cursors::Cursor::SELECT, "{os:?}");
        assert!(checked(&harness, "Select, Esc"));
        assert_eq!(harness.state().mirror.pickers.active(), None);
    }
}

/// With the cursors' well out of the list, every cursor's key still chooses it
/// (decision 92).
#[test]
fn with_no_cursors_listed_every_cursor_s_key_still_chooses_it() {
    let folder = crate::testing::settings::Folder::new("toolbar-no-cursors");
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    show_toolbar(
        &mut harness,
        &folder,
        &["import", "flexible-space", "save-state"],
    );
    assert!(harness.query_by_role(Role::RadioGroup).is_none());
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    harness.key_press(Key::K);
    harness.run();
    assert_eq!(chosen(&harness), SPOT);
    harness.key_down(Key::A);
    harness.run();
    assert_eq!(
        harness.state().shell.cursors.mode.acting(),
        cursors::Cursor::PAN
    );
    harness.key_up(Key::A);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}

/// Esc chooses Select only where nothing focused keeps it: a focused control takes it
/// first, as egui gives up its focus, and the next Esc chooses Select (`docs/cursors.md`,
/// Keys). Without a photo, the well is disabled and K chooses nothing.
#[test]
fn esc_chooses_select_only_where_nothing_focused_keeps_it() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness
        .state_mut()
        .shell
        .cursors
        .mode
        .choose(cursors::Cursor::PAN);
    harness.run();
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::PAN
    );
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .focus();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::PAN
    );
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::SELECT
    );

    let mut harness = bench(OperatingSystem::Mac);
    harness.state_mut().no_photo();
    harness.run();
    harness.key_press(Key::K);
    harness.run();
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::SELECT
    );
    let pan = harness.get_by_role_and_label(Role::RadioButton, "Pan, A");
    assert!(pan.accesskit_node().is_disabled());
    assert_eq!(
        pan.accesskit_node().description().as_deref(),
        Some("Open a photo to choose a cursor")
    );
}

/// A slider's value, as the app's frame reads the keys first and notes who has them
/// last, and the cursor chosen ([`Esc`'s test](esc_in_a_slider_s_value_field_puts_the_value_back)).
struct Sliding {
    shell: Shell,
    value: f64,
}

/// Esc in a slider's typed value cancels it, the value put back, as before the cursors
/// had a key: egui takes the focus as Esc begins the frame, and the app leaves Esc to
/// the field that had it. The next Esc, nothing focused, chooses Select (decision 104).
#[test]
fn esc_in_a_slider_s_value_field_puts_the_value_back() {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    shell.cursors.mode.choose(cursors::Cursor::PAN);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 200.0))
        .with_os(OperatingSystem::Mac)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            registry_keys_only(ctx);
        })
        .build_ui_state(
            |ui, sliding: &mut Sliding| {
                let ctx = ui.ctx().clone();
                let state = sliding.shell.state(&ctx, true, false);
                let keys = actions::read(&ctx, sliding.shell.bound(), &state);
                for id in keys.pressed {
                    sliding.shell.run(id, &state, &ctx, &[]);
                }
                let row = SliderRow::new("Brightness", sliding.value, -100.0..=100.0);
                if let Some(components::SliderAction::Set { value, .. }) = row.show(ui) {
                    sliding.value = value;
                }
                sliding.shell.find_keys(&ctx, ui.max_rect());
            },
            Sliding { shell, value: 0.0 },
        );
    harness.run();
    harness
        .get_by_role_and_label(Role::Slider, "Brightness")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    harness.event(egui::Event::Text("42".to_owned()));
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().value, 0.0);
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::PAN
    );
    // The slider took the focus back; the next Esc is its, the one after it Select's.
    for _ in 0..3 {
        harness.key_press(Key::Escape);
        harness.run();
    }
    assert_eq!(harness.state().value, 0.0);
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::SELECT
    );
}

/// The well follows the picker on whichever door turned it on (decision 104;
/// `docs/cursors.md`, A cursor): White balance's cursor chosen while its picker is on,
/// said politely; Select in the same frame as it turns off, its button pressed again or
/// its face; the reason said where the person did not ask; Pan chosen in the well
/// ending it and staying; neither its tool's section opened nor scrolled to.
#[test]
fn the_well_follows_the_picker_whichever_door_turned_it_on() {
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    let turned =
        |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.turned().to_owned();
    let checked = |harness: &Harness<'_, Bench>, name: &str| {
        let face = harness.get_by_role_and_label(Role::RadioButton, name);
        face.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    };
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let sections = harness.state().shell.workspace.sections.clone();
    spot_on(&mut harness);
    assert_eq!(chosen(&harness), SPOT);
    assert!(checked(&harness, "White balance picker, K"));
    assert_eq!(turned(&harness), "White balance picker on");
    assert_eq!(harness.state().shell.workspace.reveal, None);
    assert_eq!(harness.state().shell.workspace.sections, sections);
    // Its button pressed again: `Off`, which says nothing more.
    harness
        .state_mut()
        .shell
        .cursors
        .mode
        .ending(200, cursors::Ended::Asked);
    harness.state_mut().mirror.pickers.asked(200, None);
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    assert!(checked(&harness, "Select, Esc"));
    assert_eq!(turned(&harness), "");
    // Its face pressed again.
    spot_on(&mut harness);
    offs(&mut harness);
    (harness.get_by_role_and_label(Role::RadioButton, "White balance picker, K")).click();
    harness.run();
    assert_eq!(offs(&mut harness), 1);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    // Turned off by the session as Undo moves its tool: said with why.
    spot_on(&mut harness);
    (harness.state_mut().shell.cursors.mode).ending(300, cursors::Ended::History);
    harness.state_mut().mirror.pickers.apply(300, None);
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    assert_eq!(
        turned(&harness),
        "White balance picker off: history changed"
    );
    // Pan chosen in the well ends it, and stays.
    spot_on(&mut harness);
    offs(&mut harness);
    harness
        .get_by_role_and_label(Role::RadioButton, "Pan, A")
        .click();
    harness.run();
    assert_eq!(offs(&mut harness), 1);
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::PAN);
    assert_eq!(harness.state().mirror.pickers.active(), None);
}

/// Colour balance RGB's pickers in the well (decision 104; `docs/cursors.md`, A cursor):
/// a hue picker turned on by its quad makes the well show that picker's cursor, named
/// for it; a fulcrum's, an advanced picker with no cursor, leaves the well as it was,
/// Select or the cursor the person chose.
#[test]
fn the_well_shows_a_hue_picker_s_cursor_and_keeps_its_face_for_a_fulcrum_s() {
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    let checked = |harness: &Harness<'_, Bench>, name: &str| {
        let face = harness.get_by_role_and_label(Role::RadioButton, name);
        face.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    };
    let on = |harness: &mut Harness<'_, Bench>, picker: Option<&'static str>| {
        let number = harness.state().commands().len() as u64 + 100;
        let picker = picker.map(|picker| {
            let on = PickerRef::Tool {
                tool: "colorbalancergb",
                picker,
            };
            (on, true)
        });
        harness.state_mut().mirror.pickers.asked(number, picker);
        harness.run();
    };
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    on(&mut harness, Some("midtones_hue"));
    let power = cursors::Cursor {
        owner: cursors::Owner::Tool("colorbalancergb"),
        id: "midtones_hue",
    };
    assert_eq!(chosen(&harness), power);
    assert!(checked(&harness, "Power hue picker"));
    on(&mut harness, None);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    // A fulcrum's picker: Select stays, and so does Pan chosen by the person.
    on(&mut harness, Some("white_fulcrum"));
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    assert!(checked(&harness, "Select, Esc"));
    on(&mut harness, None);
    harness
        .get_by_role_and_label(Role::RadioButton, "Pan, A")
        .click();
    harness.run();
    on(&mut harness, Some("grey_fulcrum"));
    assert_eq!(chosen(&harness), cursors::Cursor::PAN);
    assert!(checked(&harness, "Pan, A"));
}

/// Esc ends a picker on wherever the focus is and chooses Select: from a slider of
/// another tool at once; from a value being typed in, the first Esc the field's, which
/// puts the value back, the next the picker's (`docs/cursors.md`, Keys).
#[test]
fn esc_ends_a_picker_from_any_focus_but_a_field_being_typed_in() {
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    let mut harness = bench(OperatingSystem::Mac);
    // Exposure's section open, its slider another tool's than the picker's.
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.run();
    spot_on(&mut harness);
    offs(&mut harness);
    (harness.get_by_role_and_label(Role::Slider, "Exposure")).focus();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(offs(&mut harness), 1);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    spot_on(&mut harness);
    (harness.get_by_role_and_label(Role::Slider, "Exposure")).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(offs(&mut harness), 0);
    assert_eq!(chosen(&harness), SPOT);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(offs(&mut harness), 1);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}

/// A held over a picker borrows Pan, the picker staying on and its cursor chosen, and
/// the photo goes back to the picker on release (`docs/cursors.md`, On the photo).
#[test]
fn a_held_pans_over_a_picker_and_gives_it_back() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    spot_on(&mut harness);
    harness.key_down(Key::A);
    harness.run();
    let mode = &harness.state().shell.cursors.mode;
    assert!(matches!(mode.press(true), cursors::Press::Pan));
    assert_eq!((mode.acting(), mode.chosen()), (cursors::Cursor::PAN, SPOT));
    assert_eq!(offs(&mut harness), 0);
    harness.key_up(Key::A);
    harness.run();
    assert!(matches!(
        harness.state().shell.cursors.mode.press(true),
        cursors::Press::Picker
    ));
}

/// A picker cursor that cannot act now is never chosen, by its key either, and turns
/// no picker on: its face is disabled, saying why (`docs/cursors.md`, A cursor).
#[test]
fn a_picker_cursor_that_cannot_act_is_never_chosen() {
    // The photo still opening: its values come, not yet live.
    let mut harness = bench(OperatingSystem::Mac);
    let through = harness.state().record.count();
    let opening = Values {
        live: false,
        ..photo_values(0.0, through)
    };
    harness.state().queue(Event::Values(opening));
    harness.run();
    assert!(harness.state().shell.cursors.pick_why.is_some());
    harness.key_press(Key::K);
    harness.run();
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::SELECT
    );
    assert_eq!(harness.state().mirror.pickers.active(), None);
    assert!(harness.state().commands().is_empty());
    let face = harness.get_by_role_and_label(Role::RadioButton, "White balance picker, K");
    assert!(face.accesskit_node().is_disabled());
    assert_eq!(
        face.accesskit_node().description().as_deref(),
        Some("Opening a…")
    );
}

/// The picker commands sent since the last look.
fn picker_commands(harness: &mut Harness<'_, Bench>) -> Vec<PickerCommand> {
    let commands = harness.state_mut().take_commands();
    (commands.into_iter())
        .filter_map(|command| match command {
            Command::Picker(command) => Some(command),
            _ => None,
        })
        .collect()
}

/// A picker cursor is its picker's second door (decision 104's 104.6; `docs/cursors.md`,
/// A cursor): its face, its line in Pick's list and its key each send its picker's `On`,
/// as its button does, from the area the picker holds, with the tool's settings, and the
/// cursor is chosen as the picker turns on; its key again leaves the picker on, and its
/// face again sends `Off`; nothing else is sent.
#[test]
fn a_picker_cursor_turns_its_picker_on_and_off() {
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    let on = |harness: &Harness<'_, Bench>| PickerCommand::On {
        picker: SPOT_PICKER,
        area: true,
        keys: PickKeys::default(),
        settings: harness.state().shell.tool_settings.of("temperature"),
        channel: None,
    };
    let face = "White balance picker, K";
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    // Its key.
    harness.key_press(Key::K);
    harness.run();
    assert_eq!(picker_commands(&mut harness), [on(&harness)]);
    assert_eq!(chosen(&harness), SPOT);
    assert_eq!(harness.state().mirror.pickers.active(), Some(SPOT_PICKER));
    // Again: left on.
    harness.key_press(Key::K);
    harness.run();
    assert_eq!(picker_commands(&mut harness), []);
    assert_eq!(chosen(&harness), SPOT);
    // Its face again: off, and Select.
    harness
        .get_by_role_and_label(Role::RadioButton, face)
        .click();
    harness.run();
    assert_eq!(picker_commands(&mut harness), [PickerCommand::Off]);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    // Its face, Pick's active cursor, while it is off.
    harness
        .get_by_role_and_label(Role::RadioButton, face)
        .click();
    harness.run();
    assert_eq!(picker_commands(&mut harness), [on(&harness)]);
    assert_eq!(chosen(&harness), SPOT);
    // Pick's list: Exposure's, whose `On` turns White balance's off in the session.
    harness
        .get_by_role_and_label(Role::Button, "Pick cursors")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Exposure picker")
        .click();
    harness.run();
    let sent = picker_commands(&mut harness);
    let exposure = PickerRef::Tool {
        tool: "exposure",
        picker: "exposure",
    };
    assert!(
        matches!(sent.as_slice(), [PickerCommand::On { picker, area: true, .. }] if *picker == exposure),
        "{sent:?}"
    );
    assert_eq!(chosen(&harness).id, "exposure");
    // Then White balance's from the list.
    harness
        .get_by_role_and_label(Role::Button, "Pick cursors")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "White balance picker")
        .click();
    harness.run();
    assert_eq!(picker_commands(&mut harness), [on(&harness)]);
    assert_eq!(chosen(&harness), SPOT);
}

/// Exposure's Reference cursor turns the Reference row's picker on, as the row's button
/// does, a picker that writes no control: the same `On`, with Exposure's settings, the
/// cursor chosen as it turns on and named by its own words (decision 104).
#[test]
fn exposure_s_reference_cursor_turns_its_picker_on() {
    let reference = PickerRef::Tool {
        tool: "exposure",
        picker: "reference",
    };
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Pick cursors")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Exposure reference picker")
        .click();
    harness.run();
    let settings = harness.state().shell.tool_settings.of("exposure");
    let button = pickers::pressed(
        reference,
        PickerAction::On { area: true },
        PickKeys::default(),
        settings,
    );
    assert_eq!(picker_commands(&mut harness), [button]);
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(
        (chosen.owner, chosen.id),
        (cursors::Owner::Tool("exposure"), "reference")
    );
    let face = harness.get_by_role_and_label(Role::RadioButton, "Exposure reference picker");
    assert_eq!(
        face.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    assert_eq!(
        face.accesskit_node().description().as_deref(),
        Some("Exposure reference picker — Click an area to keep as the reference, or drag one")
    );
}

/// Each face says its cursor's key and what it does, Exposure's following Picker target
/// (decision 88).
#[test]
fn each_face_says_its_key_and_what_it_does() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let face = harness.get_by_role_and_label(Role::RadioButton, "White balance picker, K");
    assert_eq!(
        face.accesskit_node().description().as_deref(),
        Some("White balance picker · K — Click a neutral area, or drag one")
    );
    harness
        .get_by_role_and_label(Role::Button, "Pick cursors")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Exposure picker")
        .click();
    harness.run();
    let face = harness.get_by_role_and_label(Role::RadioButton, "Exposure picker");
    let words = face.accesskit_node().description().unwrap_or_default();
    assert_eq!(words, "Exposure picker — Make an area middle grey");
    // Picker target changed to Lightness, the tooltip follows it.
    let shell = &mut harness.state_mut().shell;
    let lightness = apertrust_tools::ControlValue::Choice(1);
    shell.tool_settings.set("exposure", "target", lightness);
    harness.run();
    let face = harness.get_by_role_and_label(Role::RadioButton, "Exposure picker");
    let words = face.accesskit_node().description().unwrap_or_default();
    assert_eq!(words, "Exposure picker — Make an area L 50 %");
}
