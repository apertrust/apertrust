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

//! Crop's frame on the photo through the app's frame (decision 124; `docs/tools/crop.md`,
//! On the photo): choosing it revealing the tool; leaving it by Enter, a double-click,
//! another cursor or its button again, but not by a field's Enter; Esc giving a drag up, a
//! right-click or a key during a drag changing nothing; the right-click reset; a new crop's
//! first drag starting with the last aspect; the frame's node, its words following a drag,
//! and its arrows; the pointer; where the guides go (`App::guides_in_frame`); and the live
//! region.

use apertrust_engine::session::photo_modes::{Keys, PhotoGesture};
use apertrust_tools::processing::crop::{CROP, RATIO_D, RATIO_N, on_photo};
use egui::PointerButton;

use super::*;
use crate::crop::FRAME;

/// The photo's extent, 3:2, Crop's input as the session gives it.
const EXTENT: [u32; 2] = [6000, 4000];

/// Crop at 3:2, 10 % from each edge.
const AT_3_2: [(&str, f32); 6] = [
    ("aspect_first_term", 3.0),
    ("aspect_second_term", 2.0),
    ("left", 10.0),
    ("right", 10.0),
    ("top", 10.0),
    ("bottom", 10.0),
];

/// The `On` the cursor, its key and the Crop button send: nothing of a picker's.
fn frame_on() -> PhotoModeCommand {
    PhotoModeCommand::On {
        mode: FRAME,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    }
}

/// The session's values through the last command sent, Crop holding `set` on the photo;
/// a new crop, off at −1:−1, with `set` empty.
fn report(harness: &mut Harness<'static, Bench>, set: &[(&str, f32)]) {
    let through = harness.state().record.count();
    let mut values = Values {
        extent: EXTENT,
        ..photo_values(0.0, through)
    };
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    let mut crop = crate::testing::tool_panel::crop(set);
    if set.is_empty() {
        (crop.enabled, crop.off, crop.edited) = (false, true, false);
    }
    values.tools[at.expect("Crop among the tools")] = crop;
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// The session tells Crop's frame on, its mark as Crop's `marks` gives it for `set`.
fn told_frame(harness: &mut Harness<'static, Bench>, set: &[(&str, f32)]) {
    let state = crate::testing::tool_panel::crop(set);
    let values = crate::mirror::pending::values(&state);
    let on = (!set.is_empty()).then_some(&values);
    let marks = on_photo::marks(on, &crate::testing::tool_panel::crop_photo());
    told_marks(harness, Some((FRAME, PhotoModeKind::Adjust)), marks);
}

/// The bench on `os` with the photo open and live, Crop at 3:2 10 % in, its frame off.
fn live(os: OperatingSystem) -> Harness<'static, Bench> {
    let mut harness = bench(os);
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    harness.run();
    report(&mut harness, &AT_3_2);
    harness.state_mut().forget_sent();
    harness
}

/// [`live`] with Crop's frame on, as the session tells it.
fn framing(os: OperatingSystem) -> Harness<'static, Bench> {
    let mut harness = live(os);
    told_frame(&mut harness, &AT_3_2);
    harness.state_mut().forget_sent();
    harness
}

/// The frame's node, which screen readers reach after the photo.
fn frame_node<'h>(harness: &'h Harness<'static, Bench>) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::Group, "Crop frame")
}

/// The frame on the screen: its node's box less the 5 points it reaches past it.
fn frame_rect(harness: &Harness<'static, Bench>) -> egui::Rect {
    frame_node(harness).rect().shrink(5.0)
}

/// A double-click at `at`, two clicks 0.1 s apart, within egui's 0.3 s.
fn double_click(harness: &mut Harness<'static, Bench>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run();
    for _ in 0..2 {
        let now = harness.ctx.input(|i| i.time);
        harness.input_mut().time = Some(now + 0.1);
        frame(harness, vec![pointer(at, true), pointer(at, false)]);
    }
    harness.input_mut().time = None;
    harness.run();
}

/// Whether Crop's section is shown: the Geometry tab chosen, its section open.
fn crop_shown(harness: &Harness<'static, Bench>) -> bool {
    let shell = &harness.state().shell;
    shell.workspace.panel_tab == GEOMETRY && shell.section_open(processing(CROP))
}

/// The Photos tab shown, Crop's section closed, the photo mode told off.
fn elsewhere(harness: &mut Harness<'static, Bench>) {
    told(harness, None);
    let shell = &mut harness.state_mut().shell;
    shell.set_section_open(CROP, false);
    shell.choose_tab(PHOTOS);
    harness.run();
    harness.state_mut().forget_sent();
}

/// C, the well's face and the Crop button at the Aspect row's end each turn the frame on
/// and reveal Crop: the Geometry tab chosen, its section open.
#[test]
fn c_the_face_and_the_crop_button_choose_the_frame_and_reveal_crop() {
    let mut harness = live(OperatingSystem::Nix);
    elsewhere(&mut harness);
    harness.key_press(Key::C);
    harness.run();
    assert_eq!(picker_commands(&mut harness), [frame_on()], "C");
    assert!(crop_shown(&harness), "C");

    elsewhere(&mut harness);
    (harness.get_by_role_and_label(Role::RadioButton, "Crop, C")).click();
    harness.run();
    assert_eq!(picker_commands(&mut harness), [frame_on()], "the face");
    assert!(crop_shown(&harness), "the face");

    elsewhere(&mut harness);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open(CROP, true);
    harness.run();
    // The tool's header is a "Crop" button too, before the Aspect row's.
    let button = (harness.get_all_by_role_and_label(Role::Button, "Crop")).nth(1);
    let button = button.expect("the Crop button at the Aspect row's end");
    button.click();
    harness.run();
    assert_eq!(picker_commands(&mut harness), [frame_on()], "the button");
    assert!(crop_shown(&harness), "the button");
}

/// The Crop button's tip is its cursor's, as the well says it: Cmd on the Mac, Ctrl
/// elsewhere, every variable filled in.
#[test]
fn the_crop_button_s_tip_names_the_key_of_this_platform() {
    for (os, key) in [
        (OperatingSystem::Mac, "Cmd"),
        (OperatingSystem::Nix, "Ctrl"),
    ] {
        let mut harness = live(os);
        let shell = &mut harness.state_mut().shell;
        shell.choose_tab(GEOMETRY);
        shell.set_section_open(CROP, true);
        harness.run();
        // The tool's header is a "Crop" button too, before the Aspect row's.
        let button = (harness.get_all_by_role_and_label(Role::Button, "Crop")).nth(1);
        let button = button.expect("the Crop button at the Aspect row's end");
        let tip = button.accesskit_node().description().unwrap_or_default();
        assert!(
            tip.contains(&format!("{key} only horizontally")),
            "{os:?}: {tip}"
        );
        assert!(!tip.contains("{$"), "{os:?}: {tip}");
    }
}

/// Enter with nothing focused and a double-click inside the frame each leave it, one `Off`
/// and Select chosen; a double-click outside it does nothing.
#[test]
fn enter_and_a_double_click_inside_the_frame_leave_it() {
    let mut harness = framing(OperatingSystem::Nix);
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(offs(&mut harness), 1, "Enter");
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::SELECT
    );

    told_frame(&mut harness, &AT_3_2);
    let chosen = |harness: &Harness<'static, Bench>| harness.state().shell.cursors.mode.chosen();
    assert_ne!(
        chosen(&harness),
        cursors::Cursor::SELECT,
        "the frame told on"
    );
    let frame = frame_rect(&harness);
    double_click(&mut harness, frame.center());
    assert_eq!(offs(&mut harness), 1, "a double-click inside");
    assert_eq!(
        chosen(&harness),
        cursors::Cursor::SELECT,
        "a double-click inside"
    );

    told_frame(&mut harness, &AT_3_2);
    harness.state_mut().forget_sent();
    double_click(&mut harness, frame.left_top() - egui::vec2(20.0, 20.0));
    assert_eq!(offs(&mut harness), 0, "a double-click outside");
}

/// Another cursor chosen leaves the frame, Select with one `Off`; Crop's button at the
/// Aspect row's end, pressed again while the frame is on, leaves it, one `Off`, Select
/// chosen.
#[test]
fn another_cursor_or_the_crop_button_again_leaves_the_frame() {
    let mut harness = framing(OperatingSystem::Nix);
    (harness.get_by_role_and_label(Role::RadioButton, "Select, Esc")).click();
    harness.run();
    assert_eq!(
        picker_commands(&mut harness),
        [PhotoModeCommand::Off],
        "Select"
    );
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(chosen, cursors::Cursor::SELECT);

    told_frame(&mut harness, &AT_3_2);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open(CROP, true);
    harness.run();
    harness.state_mut().forget_sent();
    // The tool's header is a "Crop" button too, before the Aspect row's.
    let button = (harness.get_all_by_role_and_label(Role::Button, "Crop")).nth(1);
    button
        .expect("the Crop button at the Aspect row's end")
        .click();
    harness.run();
    let sent = picker_commands(&mut harness);
    assert_eq!(sent, [PhotoModeCommand::Off], "the button");
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(chosen, cursors::Cursor::SELECT, "the button");
}

/// Enter typed into Size sets it and leaves the frame on: the field had the keys as the
/// frame before ended, though it lets the focus go at its own Enter, before the Viewer.
#[test]
fn enter_typed_into_size_sets_it_and_keeps_the_frame() {
    let mut harness = framing(OperatingSystem::Nix);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open(CROP, true);
    harness.run();
    let width = harness.get_by(|node| {
        let label = node.label();
        node.role() == Role::TextInput && label.is_some_and(|label| label.contains("Width"))
    });
    width.focus();
    harness.run();
    harness.state_mut().forget_sent();
    harness.event(egui::Event::Text("3000".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let sent = harness.state_mut().take_commands();
    assert!(
        !sent.contains(&Command::PhotoMode(PhotoModeCommand::Off)),
        "{sent:?}"
    );
    let set =
        |command: &Command| matches!(command, Command::SetControls { tool, .. } if tool == CROP);
    assert!(sent.iter().any(set), "{sent:?}");
}

/// Another tool's change ends the frame before it is sent, as darktable's module losing
/// focus: Exposure's slider and Orientation's button each send `Off`, Select chosen; a
/// change of Crop's own controls keeps it on (and so does typing its Size, above); a
/// copied edit or a style applied ends it too.
#[test]
fn another_tool_s_change_leaves_the_frame_and_crop_s_own_keep_it() {
    let mut harness = framing(OperatingSystem::Nix);
    let ctx = harness.ctx.clone();
    let exposure = Change::Set {
        tool: "exposure",
        control: "exposure",
        value: ControlValue::Number(0.5),
        done: true,
    };
    harness.state_mut().change(exposure, &ctx);
    harness.run();
    let sent = harness.state_mut().take_commands();
    let off = Command::PhotoMode(PhotoModeCommand::Off);
    let at = |wanted: &dyn Fn(&Command) -> bool| sent.iter().position(wanted);
    let exposure_at = at(&|c| matches!(c, Command::SetControl { tool, .. } if tool == "exposure"));
    assert!(at(&|c| *c == off) < exposure_at, "Off first: {sent:?}");
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(chosen, cursors::Cursor::SELECT, "Exposure");

    told_frame(&mut harness, &AT_3_2);
    harness.state_mut().forget_sent();
    let values = harness.state().mirror.values.clone();
    let rotate =
        crate::app::edit::tool_action_change(&values, "orientation", "rotate_90_clockwise");
    harness.state_mut().change(rotate, &ctx);
    harness.run();
    assert_eq!(
        picker_commands(&mut harness),
        [PhotoModeCommand::Off],
        "Orientation"
    );

    told_frame(&mut harness, &AT_3_2);
    harness.state_mut().forget_sent();
    let margin = Change::Set {
        tool: CROP,
        control: "left",
        value: ControlValue::Number(12.0),
        done: true,
    };
    harness.state_mut().change(margin, &ctx);
    harness.run();
    assert_eq!(picker_commands(&mut harness), [], "Crop's own");
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_ne!(chosen, cursors::Cursor::SELECT, "Crop's own");

    // The whole edit changed: a copied edit applied, as Apply Edit sends it, a style
    // applied and a style cleared.
    let pasted = Command::ApplyEdit {
        from: "other.CR3".into(),
        tools: Vec::new(),
        photos: Vec::new(),
    };
    let style = Command::ApplyStyle {
        name: "Warm".to_owned(),
        file: "Warm.dtstyle".to_owned(),
        mode: apertrust_engine::session::StyleMode::Append,
        tools: Vec::new(),
        photos: Vec::new(),
    };
    let cleared = Command::ClearStyle {
        name: "Warm".to_owned(),
        file: "Warm.dtstyle".to_owned(),
    };
    for (command, what) in [
        (Command::Reset, "the edit reset"),
        (pasted, "a copied edit"),
        (style, "a style"),
        (cleared, "a style cleared"),
    ] {
        told_frame(&mut harness, &AT_3_2);
        harness.state_mut().forget_sent();
        harness.state_mut().send_edit(command, &ctx);
        harness.run();
        assert_eq!(
            picker_commands(&mut harness),
            [PhotoModeCommand::Off],
            "{what}"
        );
    }
}

/// Esc during a drag gives it up, the session asked to put Crop back, the photo mode
/// staying on and the release sending nothing; the next Esc leaves it.
#[test]
fn esc_during_a_drag_gives_it_up_and_the_next_leaves() {
    let mut harness = framing(OperatingSystem::Nix);
    let at = frame_rect(&harness).center();
    harness.hover_at(at);
    harness.run();
    harness.event(pointer(at, true));
    harness.run();
    for step in 1..=3 {
        harness.event(egui::Event::PointerMoved(
            at + egui::vec2(10.0 * step as f32, 0.0),
        ));
        harness.run();
    }
    assert_eq!(gestures(&mut harness).len(), 3, "the drag's steps");
    harness.key_press(Key::Escape);
    harness.run();
    let cancel = Command::CancelGesture {
        tool: CROP.to_owned(),
    };
    assert_eq!(harness.state_mut().take_commands(), [cancel]);
    harness.event(pointer(at + egui::vec2(30.0, 0.0), false));
    harness.run();
    assert_eq!(harness.state_mut().take_commands(), []);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(offs(&mut harness), 1);
}

/// A right-click inside the frame or outside it is one gesture, the secondary press's, of
/// no length, done at once, and the photo's menu stays shut; with Select, the menu opens.
#[test]
fn a_right_click_resets_the_frame_and_opens_no_menu() {
    let mut harness = framing(OperatingSystem::Nix);
    let frame = frame_rect(&harness);
    for at in [frame.center(), frame.left_top() - egui::vec2(20.0, 20.0)] {
        right_click_at(&mut harness, at);
        let sent = gestures(&mut harness);
        let [
            (
                PhotoGesture::Drag {
                    from,
                    to,
                    secondary,
                    ..
                },
                true,
            ),
        ] = sent.as_slice()
        else {
            panic!("one release: {sent:?}");
        };
        assert!(*secondary && from == to, "{sent:?}");
        assert!(harness.query_by_role(Role::Menu).is_none(), "{at:?}");
    }
    told(&mut harness, None);
    right_click_at(&mut harness, frame.center());
    assert!(menu_open(&harness, "Photo"), "Select's menu");
}

/// A right-click during a drag does nothing: no gesture of its own, no menu; the drag
/// goes on to its release, the primary press's.
#[test]
fn a_right_click_during_a_drag_does_nothing() {
    let mut harness = framing(OperatingSystem::Nix);
    let at = frame_rect(&harness).center();
    harness.hover_at(at);
    harness.run();
    harness.event(pointer(at, true));
    harness.run();
    let moved = at + egui::vec2(20.0, 0.0);
    harness.event(egui::Event::PointerMoved(moved));
    harness.run();
    assert_eq!(gestures(&mut harness).len(), 1, "the drag's step");
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: moved,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.run();
    }
    assert_eq!(gestures(&mut harness), [], "the right-click");
    assert!(harness.query_by_role(Role::Menu).is_none());
    harness.event(pointer(moved, false));
    harness.run();
    let sent = gestures(&mut harness);
    let [(PhotoGesture::Drag { secondary, .. }, true)] = sent.as_slice() else {
        panic!("the release: {sent:?}");
    };
    assert!(!secondary);
}

/// A key pressed or let go during a drag changes nothing: every step keeps the keys held
/// at its press, Shift pressed after it or let go after it.
#[test]
fn a_key_pressed_or_let_go_during_a_drag_changes_nothing() {
    let shift = Keys {
        shift: true,
        command: false,
    };
    for (at_press, later, kept) in [
        (Modifiers::NONE, Modifiers::SHIFT, Keys::default()),
        (Modifiers::SHIFT, Modifiers::NONE, shift),
    ] {
        let mut harness = framing(OperatingSystem::Nix);
        let at = frame_rect(&harness).center();
        harness.hover_at(at);
        harness.run();
        harness.event_modifiers(pointer(at, true), at_press);
        harness.run();
        harness.event_modifiers(
            egui::Event::PointerMoved(at + egui::vec2(10.0, 0.0)),
            at_press,
        );
        harness.run();
        let to = at + egui::vec2(20.0, 0.0);
        harness.event_modifiers(egui::Event::PointerMoved(to), later);
        harness.run();
        harness.event_modifiers(pointer(to, false), later);
        harness.run();
        let sent = gestures(&mut harness);
        assert_eq!(sent.len(), 3, "{sent:?}");
        for (gesture, _) in sent {
            let PhotoGesture::Drag { keys, .. } = gesture else {
                panic!("a drag: {gesture:?}");
            };
            assert_eq!(keys, kept, "{at_press:?} then {later:?}");
        }
    }
}

/// A new crop's first drag starts with the last aspect chosen, the remembered terms
/// written before its first step, in the same change; the drag's keys are those held at
/// its press.
#[test]
fn a_new_crop_s_first_drag_starts_with_the_last_aspect() {
    let mut harness = live(OperatingSystem::Nix);
    report(&mut harness, &[]);
    let settings = &mut harness.state_mut().shell.tool_settings;
    for (term, value) in [(RATIO_D, 3.0), (RATIO_N, 2.0)] {
        settings.set(CROP, term, ControlValue::Number(value));
    }
    told_frame(&mut harness, &[]);
    harness.state_mut().forget_sent();
    let node = frame_node(&harness).rect();
    let at = node.center();
    let steps = [at, at + egui::vec2(-40.0, 0.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::SHIFT,
        steps,
        2,
    );
    let sent = harness.state_mut().take_commands();
    let Some(Command::Step { commands, .. }) = sent.first() else {
        panic!("the terms first: {sent:?}");
    };
    let terms: Vec<_> = (commands.iter())
        .map(|command| match command {
            Command::SetControl {
                control,
                value: ControlValue::Number(value),
                done: false,
                ..
            } => (control.as_str(), *value),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(terms, [(RATIO_D, 3.0), (RATIO_N, 2.0)]);
    let drags = &sent[1..];
    assert_eq!(drags.len(), 3, "{sent:?}");
    for command in drags {
        let Command::PhotoMode(PhotoModeCommand::Gesture {
            gesture: PhotoGesture::Drag { keys, .. },
            ..
        }) = command
        else {
            panic!("{command:?}");
        };
        let shift = Keys {
            shift: true,
            command: false,
        };
        assert_eq!(*keys, shift);
    }
}

/// A new crop's frame stays at the last aspect chosen once its first drag sends it, until
/// the session's marks follow: 1:1 remembered on a 3:2 photo shows a square through the
/// drag, never the whole photo the marks of the crop at −1:−1 still give (#1314), then the
/// marks the session tells through the drag, its terms still pending.
#[test]
fn a_new_crop_s_frame_keeps_its_aspect_until_the_marks_follow() {
    let mut harness = live(OperatingSystem::Nix);
    report(&mut harness, &[]);
    let settings = &mut harness.state_mut().shell.tool_settings;
    for term in [RATIO_D, RATIO_N] {
        settings.set(CROP, term, ControlValue::Number(1.0));
    }
    told_frame(&mut harness, &[]);
    harness.state_mut().forget_sent();
    let square = frame_rect(&harness);
    assert!((square.aspect_ratio() - 1.0).abs() < 0.02, "{square:?}");
    let at = square.center();
    let steps = [at, at + egui::vec2(-10.0, 0.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        steps,
        2,
    );
    let sent = harness.state_mut().take_commands();
    assert!(
        matches!(sent.first(), Some(Command::Step { .. })),
        "{sent:?}"
    );
    let shown = frame_rect(&harness);
    assert!((shown.aspect_ratio() - 1.0).abs() < 0.02, "{shown:?}");
    told_frame(&mut harness, &AT_3_2);
    let told = frame_rect(&harness);
    assert!((told.aspect_ratio() - 1.5).abs() < 0.03, "{told:?}");
}

/// X on a new crop shows its frame turned at once, while the flip's terms are pending
/// ahead of the session's marks, never the remembered way up: 3:2 remembered on a 3:2
/// photo, the frame wide, then tall (#1314).
#[test]
fn a_new_crop_s_flip_shows_turned_until_the_marks_follow() {
    let mut harness = live(OperatingSystem::Nix);
    report(&mut harness, &[]);
    let settings = &mut harness.state_mut().shell.tool_settings;
    for (term, value) in [(RATIO_D, 3.0), (RATIO_N, 2.0)] {
        settings.set(CROP, term, ControlValue::Number(value));
    }
    told_frame(&mut harness, &[]);
    harness.state_mut().forget_sent();
    let wide = frame_rect(&harness);
    assert!(wide.aspect_ratio() > 1.0, "{wide:?}");
    harness.hover_at(wide.center());
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, egui::Key::X);
    harness.run();
    let sent = harness.state_mut().take_commands();
    assert!(!sent.is_empty(), "the flip");
    let shown = frame_rect(&harness);
    assert!(shown.aspect_ratio() < 1.0, "{shown:?}");
}

/// A new crop's drag outside the frame shown, in the darkened photo beside it, sends
/// nothing, its gesture neither, which the session would read against the whole photo:
/// 1:1 remembered on a 3:2 photo, a drag in the band left of the square frame.
#[test]
fn a_new_crop_s_drag_outside_its_frame_writes_nothing() {
    let mut harness = live(OperatingSystem::Nix);
    report(&mut harness, &[]);
    let settings = &mut harness.state_mut().shell.tool_settings;
    for (term, value) in [(RATIO_D, 1.0), (RATIO_N, 1.0)] {
        settings.set(CROP, term, ControlValue::Number(value));
    }
    told_frame(&mut harness, &[]);
    harness.state_mut().forget_sent();
    let frame = frame_rect(&harness);
    // The band left of it is a quarter of its width: a fifth in, past the edge's reach.
    let at = egui::pos2(frame.left() - frame.width() / 5.0, frame.center().y);
    assert_eq!(pointer_at(&mut harness, at), egui::CursorIcon::Default);
    let steps = [at, at + egui::vec2(20.0, 0.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        steps,
        2,
    );
    let sent = harness.state_mut().take_commands();
    assert!(sent.is_empty(), "{sent:?}");
}

/// A new crop's right-click in the band beside its frame resets the frame, as a
/// right-click anywhere does: the last aspect chosen first, then one secondary gesture,
/// done; 1:1 remembered on a 3:2 photo (#1314).
#[test]
fn a_new_crop_s_right_click_beside_its_frame_resets_it() {
    let mut harness = live(OperatingSystem::Nix);
    report(&mut harness, &[]);
    let settings = &mut harness.state_mut().shell.tool_settings;
    for term in [RATIO_D, RATIO_N] {
        settings.set(CROP, term, ControlValue::Number(1.0));
    }
    told_frame(&mut harness, &[]);
    harness.state_mut().forget_sent();
    let frame = frame_rect(&harness);
    let at = egui::pos2(frame.left() - frame.width() / 5.0, frame.center().y);
    right_click_at(&mut harness, at);
    let sent = harness.state_mut().take_commands();
    let [Command::Step { commands, .. }, Command::PhotoMode(gesture)] = sent.as_slice() else {
        panic!("the terms, then the gesture: {sent:?}");
    };
    let terms: Vec<_> = (commands.iter())
        .map(|command| match command {
            Command::SetControl {
                control,
                value: ControlValue::Number(value),
                ..
            } => (control.as_str(), *value),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(terms, [(RATIO_D, 1.0), (RATIO_N, 1.0)]);
    let PhotoModeCommand::Gesture {
        gesture: PhotoGesture::Drag { secondary, .. },
        done,
    } = gesture
    else {
        panic!("{gesture:?}");
    };
    assert!(*secondary && *done, "{gesture:?}");
}

/// A new crop's frame shows at the last aspect chosen, as the terms its first drag writes
/// first leave it, so the press is read against the frame the drag starts from: 16:9
/// remembered on a 3:2 photo, the frame as wide as the photo and 16:9 high, and its
/// bottom-right corner a resize pointer.
#[test]
fn a_new_crop_s_frame_shows_at_the_last_aspect() {
    let mut harness = live(OperatingSystem::Nix);
    report(&mut harness, &[]);
    let settings = &mut harness.state_mut().shell.tool_settings;
    for (term, value) in [(RATIO_D, 16.0), (RATIO_N, 9.0)] {
        settings.set(CROP, term, ControlValue::Number(value));
    }
    told_frame(&mut harness, &[]);
    let value = frame_node(&harness).value().unwrap_or_default();
    assert_eq!(value, "6000 by 3375 pixels, 16:9");
    let frame = frame_rect(&harness);
    let corner = frame.right_bottom() - egui::vec2(5.0, 5.0);
    let pointer = pointer_at(&mut harness, corner);
    assert_eq!(pointer, egui::CursorIcon::ResizeSouthEast);
}

/// The frame's node is named "Crop frame", its value its size and aspect spoken; focused,
/// the arrows move it by a screen pixel, ten with Shift, each one gesture done at once.
#[test]
fn the_frame_s_node_says_its_size_and_the_arrows_nudge_it() {
    let mut harness = framing(OperatingSystem::Nix);
    let node = frame_node(&harness);
    let value = node.value().unwrap_or_default();
    assert_eq!(value, "4797 by 3198 pixels, 3:2");
    node.focus();
    harness.run();
    let ppp = harness.ctx.pixels_per_point();
    let photo = frame_rect(&harness).size() / 0.8;
    for (modifiers, by) in [(Modifiers::NONE, 1.0), (Modifiers::SHIFT, 10.0)] {
        harness.key_press_modifiers(modifiers, Key::ArrowRight);
        harness.run();
        let sent = gestures(&mut harness);
        let [(PhotoGesture::Drag { from, to, keys, .. }, true)] = sent.as_slice() else {
            panic!("one gesture: {sent:?}");
        };
        let moved = (to[0] - from[0]) * photo.x * ppp;
        assert!((moved - by).abs() < 1e-2, "{moved} of {by}");
        assert_eq!(to[1], from[1]);
        assert_eq!(*keys, Keys::default());
        assert!(frame_node(&harness).is_focused(), "kept the focus");
    }
}

/// An arrow pressed while the pointer drags the frame sends nothing: the drag alone moves
/// it, its next step not starting again from a nudged frame.
#[test]
fn the_arrows_wait_while_the_frame_is_dragged() {
    let mut harness = framing(OperatingSystem::Nix);
    frame_node(&harness).focus();
    harness.run();
    let at = frame_rect(&harness).center();
    harness.hover_at(at);
    harness.run();
    harness.event(pointer(at, true));
    harness.run();
    harness.event(egui::Event::PointerMoved(at + egui::vec2(20.0, 0.0)));
    harness.run();
    assert_eq!(gestures(&mut harness).len(), 1, "the drag's first step");
    assert!(
        frame_node(&harness).is_focused(),
        "the frame kept the focus"
    );
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(gestures(&mut harness), [], "no nudge");
    harness.event(pointer(at + egui::vec2(20.0, 0.0), false));
    harness.run();
    let sent = gestures(&mut harness);
    assert!(
        matches!(sent.as_slice(), [(_, true)]),
        "the drag done: {sent:?}"
    );
}

/// The frame's size is spoken in each locale's words and plural.
#[test]
fn the_frame_s_size_is_spoken_in_each_locale() {
    use apertrust_ui::i18n::{Args, Locale};
    for (locale, height, said) in [
        (Locale::EnGb, 3198.0, "4797 by 3198 pixels"),
        (Locale::EnUs, 1.0, "4797 by 1 pixel"),
        (Locale::Uk, 2786.0, "4797 на 2786 пікселів"),
        (Locale::Uk, 3194.0, "4797 на 3194 пікселі"),
        (Locale::Pl, 3194.0, "4797 na 3194 piksele"),
        (Locale::Pl, 3198.0, "4797 na 3198 pikseli"),
    ] {
        let mut args = Args::new();
        args.set("width", 4797.0);
        args.set("height", height);
        let words = Translator::new(locale);
        let text = words.text_with("tool-crop-frame-size-spoken", Some(&args));
        assert_eq!(text, said, "{locale:?}");
    }
}

/// The frame names each aspect as its option in the Aspect list does, before the option's
/// name, in each locale: "9:7" for 45:35, "√2:1", "1.85:1" or "1,85:1"; turned, the other
/// way round.
#[test]
fn the_frame_names_each_aspect_as_its_list_does() {
    use apertrust_tools::processing::crop::ASPECTS;
    use apertrust_ui::i18n::{Args, Locale};
    let said = |words: &Translator, line: apertrust_tools::photo_modes::MarkWords| {
        let mut args = Args::new();
        for (name, value) in line.args {
            args.set(name, f64::from(value));
        }
        words.text_with(&line.id, Some(&args))
    };
    // Pseudo's brackets and padding wrap the whole option, not its ratio.
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let words = Translator::new(locale);
        // Past Freehand, the original image and Square, which go by their names.
        for (id, terms) in &ASPECTS[3..] {
            let option = words.text(&format!("tool-crop-preset-aspect_ratio-option-{id}"));
            let ratio = option.split(", ").next().unwrap_or_default();
            assert_eq!(
                said(&words, on_photo::aspect_words(*terms, false)),
                ratio,
                "{locale:?} {id}"
            );
            let (long, short) = ratio.split_once(':').expect("a ratio");
            let turned = format!("{short}:{long}");
            assert_eq!(
                said(&words, on_photo::aspect_words(*terms, true)),
                turned,
                "{locale:?} {id}"
            );
        }
    }
}

/// The frame's words follow a drag: as the session tells the frame each step leaves, its
/// node says that frame's size, while the drag is still held.
#[test]
fn the_frame_s_words_follow_a_drag() {
    let mut harness = framing(OperatingSystem::Nix);
    let value = |harness: &Harness<'static, Bench>| frame_node(harness).value().unwrap();
    assert_eq!(value(&harness), "4797 by 3198 pixels, 3:2");
    let at = frame_rect(&harness).center();
    harness.hover_at(at);
    harness.run();
    harness.event(pointer(at, true));
    harness.run();
    harness.event(egui::Event::PointerMoved(at + egui::vec2(20.0, 0.0)));
    harness.run();
    assert_eq!(gestures(&mut harness).len(), 1);
    let smaller = [
        ("aspect_first_term", 3.0),
        ("aspect_second_term", 2.0),
        ("left", 20.0),
        ("right", 20.0),
        ("top", 20.0),
        ("bottom", 20.0),
    ];
    told_frame(&mut harness, &smaller);
    let state = crate::testing::tool_panel::crop(&smaller);
    let values = crate::mirror::pending::values(&state);
    let photo = crate::testing::tool_panel::crop_photo();
    let marks = on_photo::marks(Some(&values), &photo);
    let label = marks[0].label.as_ref().expect("its words");
    let side = |name: &str| {
        (label.lines[0].args.iter())
            .find(|(n, _)| n == name)
            .unwrap()
            .1
    };
    let said = format!("{} by {} pixels, 3:2", side("width"), side("height"));
    assert_ne!(said, "4797 by 3198 pixels, 3:2");
    assert_eq!(value(&harness), said);
}

/// The pointer is darktable's over the frame: a resize one over a corner and an edge, the
/// move one inside, the arrow outside.
#[test]
fn the_pointer_follows_what_a_press_would_grab() {
    let mut harness = framing(OperatingSystem::Nix);
    let frame = frame_rect(&harness);
    let inward = egui::vec2(5.0, 5.0);
    for (at, icon) in [
        (frame.left_top() + inward, egui::CursorIcon::ResizeNorthWest),
        (
            frame.right_bottom() - inward,
            egui::CursorIcon::ResizeSouthEast,
        ),
        (
            frame.left_center() + egui::vec2(5.0, 0.0),
            egui::CursorIcon::ResizeWest,
        ),
        (frame.center(), egui::CursorIcon::Move),
        (frame.left_top() - inward * 4.0, egui::CursorIcon::Default),
    ] {
        assert_eq!(pointer_at(&mut harness, at), icon, "{at:?}");
    }
}

/// `App::guides_in_frame`, which the Viewer draws the guides by, puts them inside the frame
/// where Crop's Show guides or the Toolbar's Guides is on, none with both off; with no frame
/// on, it leaves them to the whole photo. The drawing itself is not checked here.
#[test]
fn guides_in_frame_follows_either_switch() {
    let mut harness = framing(OperatingSystem::Nix);
    for (show, guides, inside) in [
        (true, false, Some(true)),
        (false, true, Some(true)),
        (false, false, Some(false)),
    ] {
        let shell = &mut harness.state_mut().shell;
        shell.guides = guides;
        let value = ControlValue::Bool(show);
        shell.tool_settings.set(CROP, "show_guides", value);
        harness.run();
        assert_eq!(harness.state().guides_in_frame(), inside, "{show} {guides}");
    }
    told(&mut harness, None);
    assert_eq!(harness.state().guides_in_frame(), None);
}

/// Once a drag's release is reported, the live region says Crop's size in full-size
/// pixels, as its History line does.
#[test]
fn the_live_region_says_the_size_once_the_release_is_reported() {
    let mut harness = framing(OperatingSystem::Nix);
    let at = frame_rect(&harness).center();
    let steps = [at, at + egui::vec2(-20.0, 0.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        steps,
        2,
    );
    assert!(!gestures(&mut harness).is_empty());
    report(&mut harness, &AT_3_2);
    harness.get_by_role_and_label(Role::Status, "Crop 4797 × 3198");
}

/// Return in Settings' window, which has no default button, does not reach the photo behind
/// it (`docs/gui.md`, Content, buttons, focus and keys): the dialog does nothing with it and
/// stays open, and Crop's frame is not left, as Return with nothing focused in the main
/// window leaves it.
#[test]
fn return_in_settings_does_not_leave_crop_s_frame_behind_it() {
    let mut harness = framing(OperatingSystem::Mac);
    let host = harness.state().host.clone();
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run();
    assert!(harness.state().settings_open());
    let mut window = host.draw(OperatingSystem::Mac);
    window.key_press(Key::Enter);
    window.run_steps(4);
    harness.run();
    assert!(!host.0.borrow().closing, "Settings is not asked to close");
    assert!(harness.state().settings_open(), "Settings stays open");
    assert_eq!(
        harness.state_mut().take_commands(),
        [],
        "no command is sent"
    );
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_ne!(chosen, cursors::Cursor::SELECT, "the frame is still on");
}
