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

//! Straighten's photo mode turned on and off (decision 124): its button at Rotation's end
//! and its cursor in the well's Geometry group.

use apertrust_engine::session::{PhotoModeKind, PhotoModeOn};

use super::*;

/// Rotate and perspective's Adjust photo mode.
const STRAIGHTEN: PhotoModeRef = PhotoModeRef::Tool {
    tool: "ashift",
    mode: "straighten",
};

/// Its cursor in the well.
const STRAIGHTEN_CURSOR: cursors::Cursor = cursors::Cursor {
    owner: cursors::Owner::Tool("ashift"),
    id: "straighten",
};

/// The Default workspace's Geometry tab, which lists Rotate and perspective.
const GEOMETRY: usize = 3;

/// The bench with Rotate and perspective's section open in the Geometry tab, what the
/// app sent so far looked at.
fn geometry() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Mac);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open("ashift", true);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The `On` Straighten's button and cursor send: nothing of a picker's.
fn straighten_on() -> PhotoModeCommand {
    PhotoModeCommand::On {
        mode: STRAIGHTEN,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    }
}

/// The session tells the photo mode on, `on`, through every command sent so far.
fn told(harness: &mut Harness<'_, Bench>, on: Option<(PhotoModeRef, PhotoModeKind)>) {
    let through = harness.state().record.count();
    let on = on.map(|(mode, kind)| PhotoModeOn {
        mode,
        kind,
        marks: Vec::new(),
    });
    harness.state().queue(Event::PhotoMode { through, on });
    harness.run();
}

/// [`told`] Straighten on.
fn told_on(harness: &mut Harness<'_, Bench>) {
    told(harness, Some((STRAIGHTEN, PhotoModeKind::Adjust)));
}

/// Whether Straighten's button at Rotation's end is lit.
fn lit(harness: &Harness<'_, Bench>) -> bool {
    let button = harness.get_by_role_and_label(Role::Button, "Straighten");
    button.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// Whether Straighten's cursor is chosen, the well showing its face checked.
fn chosen(harness: &Harness<'_, Bench>) -> bool {
    let face = harness.get_by_role_and_label(Role::RadioButton, "Straighten");
    let checked = face.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    let mode = harness.state().shell.cursors.mode.chosen() == STRAIGHTEN_CURSOR;
    assert_eq!(checked, mode, "the face checked as the cursor is chosen");
    mode
}

/// Straighten's button and its cursor are two doors to one state (decision 124): each
/// sends one `On`, nothing of a picker's in it, lit and chosen at once, and pressed again
/// one `Off`, Select chosen again.
#[test]
fn straighten_s_button_and_cursor_each_send_one_on_and_off_pressed_again() {
    let mut harness = geometry();
    assert!(!lit(&harness) && !chosen(&harness));
    for (role, door) in [(Role::Button, "button"), (Role::RadioButton, "cursor")] {
        harness.get_by_role_and_label(role, "Straighten").click();
        harness.run();
        assert_eq!(picker_commands(&mut harness), [straighten_on()], "{door}");
        assert!(lit(&harness) && chosen(&harness), "{door}");
        harness.get_by_role_and_label(role, "Straighten").click();
        harness.run();
        assert_eq!(
            picker_commands(&mut harness),
            [PhotoModeCommand::Off],
            "{door}"
        );
        assert!(!lit(&harness) && !chosen(&harness), "{door}");
        let select = harness.state().shell.cursors.mode.chosen();
        assert_eq!(select, cursors::Cursor::SELECT, "{door}");
    }
}

/// The button is lit, and the cursor chosen, exactly while the `PhotoMode` fact shows
/// Straighten on, whichever door turned it on: a script's `On`, which the app never
/// sent, said as it turns on; told off, both go; a picker told on in its place takes the
/// well.
#[test]
fn straighten_is_lit_and_chosen_exactly_while_the_fact_shows_it_on() {
    let mut harness = geometry();
    told_on(&mut harness);
    assert!(lit(&harness) && chosen(&harness));
    let turned = harness.state().shell.cursors.mode.turned().to_owned();
    assert_eq!(turned, "Straighten on");
    told(&mut harness, None);
    assert!(!lit(&harness) && !chosen(&harness));
    assert_eq!(picker_commands(&mut harness), []);
    // Its button's `On`, answered.
    harness
        .get_by_role_and_label(Role::Button, "Straighten")
        .click();
    harness.run();
    assert_eq!(picker_commands(&mut harness), [straighten_on()]);
    told_on(&mut harness);
    assert!(lit(&harness) && chosen(&harness));
    // A script's picker in its place.
    told(&mut harness, Some((SPOT_PICKER, PhotoModeKind::Pick)));
    assert!(!lit(&harness) && !chosen(&harness));
    assert_eq!(harness.state().shell.cursors.mode.chosen(), SPOT);
    assert_eq!(picker_commands(&mut harness), []);
}

/// Esc turns Straighten off and chooses Select, with nothing focused and from a slider of
/// its own tool; from a value being typed in, the first Esc is the field's, which puts the
/// value back, the next Straighten's (`docs/cursors.md`, Keys).
#[test]
fn esc_ends_straighten_but_not_while_a_field_is_being_typed_in() {
    let mut harness = geometry();
    told_on(&mut harness);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(picker_commands(&mut harness), [PhotoModeCommand::Off]);
    assert!(!chosen(&harness));
    told(&mut harness, None);
    told_on(&mut harness);
    (harness.get_by_role_and_label(Role::Slider, "Rotation")).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.ctx.text_edit_focused());
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(picker_commands(&mut harness), []);
    assert!(lit(&harness) && chosen(&harness));
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(picker_commands(&mut harness), [PhotoModeCommand::Off]);
    assert!(!lit(&harness) && !chosen(&harness));
}

/// Another cursor chosen turns Straighten off, Pan with an `Off`; a picker turned on, by
/// its key, sends only its own `On`, which replaces Straighten in the session, the well
/// showing the picker's cursor and the button unlit at once.
#[test]
fn another_cursor_or_a_picker_turns_straighten_off() {
    let mut harness = geometry();
    told_on(&mut harness);
    harness
        .get_by_role_and_label(Role::RadioButton, "Pan, A")
        .click();
    harness.run();
    assert_eq!(picker_commands(&mut harness), [PhotoModeCommand::Off]);
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::PAN
    );
    assert!(!lit(&harness));
    told(&mut harness, None);
    told_on(&mut harness);
    harness.key_press(Key::K);
    harness.run();
    let sent = picker_commands(&mut harness);
    assert!(
        matches!(sent.as_slice(), [PhotoModeCommand::On { mode, area: true, .. }] if *mode == SPOT_PICKER),
        "{sent:?}"
    );
    assert_eq!(harness.state().shell.cursors.mode.chosen(), SPOT);
    assert!(!lit(&harness));
}

/// What turns a picker off never ends Straighten (decision 124): another tool's control
/// changing, its own section collapsing and another photo opening each leave it on, no
/// `Off` sent, its button lit and its cursor chosen.
#[test]
fn another_tool_s_control_the_section_collapsing_and_another_photo_leave_straighten_on() {
    let folder = crate::testing::settings::Folder::new("straighten-another-photo");
    let raw = folder.0.join("B.CR3");
    std::fs::write(&raw, b"").expect("a raw");
    let mut harness = geometry();
    told_on(&mut harness);
    // Another tool's control.
    let ctx = harness.ctx.clone();
    let exposure = Change::Set {
        tool: "exposure",
        control: "exposure",
        value: ControlValue::Number(0.5),
        done: true,
    };
    harness.state_mut().change(exposure, &ctx);
    harness.run();
    assert_eq!(picker_commands(&mut harness), []);
    assert!(lit(&harness) && chosen(&harness));
    // Its section collapsing, then opened again to show the button.
    harness
        .get_by_role_and_label(Role::Button, "Rotate and perspective")
        .click();
    harness.run();
    assert!(!harness.state().shell.section_open(processing("ashift")));
    assert_eq!(picker_commands(&mut harness), []);
    assert!(chosen(&harness));
    harness.state_mut().shell.set_section_open("ashift", true);
    harness.run();
    assert!(lit(&harness));
    // Another photo, dropped onto the window, opening then open.
    let file = crate::testing::dropped::File(raw.clone());
    harness.input_mut().dropped_files.push(Arc::new(file));
    harness.step();
    harness.state_mut().drops.wait();
    harness.run();
    let sent = harness.state_mut().take_commands();
    assert!(sent.contains(&Command::Open(raw.clone())), "{sent:?}");
    assert!(!sent.contains(&Command::PhotoMode(PhotoModeCommand::Off)));
    assert!(chosen(&harness));
    harness.state().open(photo_at(&raw.to_string_lossy()));
    harness.run();
    assert_eq!(picker_commands(&mut harness), []);
    assert!(lit(&harness) && chosen(&harness));
}

/// The well with Straighten chosen in its Geometry group, after Pick's, in the theme
/// `which`, drawn as the Toolbar draws it from the app's registry.
fn photograph_the_well(which: Builtin, name: &str) {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    shell.cursors.mode.follow(Some(STRAIGHTEN), Some(1), None);
    let mut harness = apertrust_ui::testing::harness()
        .with_size(egui::vec2(150.0, 48.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            let ctx = ui.ctx().clone();
            shell.well(&ctx, true).with(|well| well.show(ui));
        });
    harness.run();
    harness.snapshot(name);
}

#[test]
fn the_well_with_the_geometry_group_in_the_dark_theme() {
    photograph_the_well(Builtin::Dark, "cursor-well-geometry-dark");
}

#[test]
fn the_well_with_the_geometry_group_in_the_light_theme() {
    photograph_the_well(Builtin::Light, "cursor-well-geometry-light");
}
