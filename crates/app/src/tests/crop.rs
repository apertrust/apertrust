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

//! Crop's page through the app's frame (decision 120): the Aspect list's options and a
//! ratio typed in it, the frame's way up by its button and X, and Size typed, each one
//! change; a ratio refused sending nothing and saying why (`docs/tools/crop.md`, X12 and
//! X13); the last aspect chosen, shown in a new crop and written with its first change,
//! never the flip's, and the original image again after the header's reset (The last
//! aspect); a refusal ended by the next photo.

use apertrust_engine::session::ToolState;
use apertrust_tools::Typed;
use apertrust_tools::processing::crop::{CROP, Crop, FLIP, RATIO_D, RATIO_N};

use super::*;

/// Crop's Aspect ratio row, as screen readers name it.
const ASPECT_ROW: &str = "Aspect ratio";

/// The flip's button in its first state, a landscape frame.
const LANDSCAPE: &str = "Landscape: click for portrait (X)";

/// Crop at 3:2, 10 % from each edge of a 6000 × 4000 photo.
const AT_3_2: [(&str, f32); 6] = [
    ("aspect_first_term", 3.0),
    ("aspect_second_term", 2.0),
    ("left", 10.0),
    ("right", 10.0),
    ("top", 10.0),
    ("bottom", 10.0),
];

/// The bench with Crop's section open, first in the Geometry tab, the photo open from its
/// folder and live with Crop holding `set`, what the app sent so far looked at.
fn crop_bench(set: &[(&str, f32)]) -> Harness<'static, Bench> {
    crop_bench_of(photo_at(OPEN_PHOTO), set, &Settings::default(), SIZE)
}

/// The window's size, as the bench has it.
const SIZE: egui::Vec2 = egui::vec2(1200.0, 600.0);

/// [`crop_bench`] with `photo` open, the shell as `settings` leave it and a window `size`
/// large.
fn crop_bench_of(
    photo: Photo,
    set: &[(&str, f32)],
    settings: &Settings,
    size: egui::Vec2,
) -> Harness<'static, Bench> {
    let mut harness = bench_in(OperatingSystem::Nix, settings, size, 1.0);
    let bench = harness.state_mut();
    bench.shell.choose_tab(GEOMETRY);
    bench.shell.set_section_open(CROP, true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo));
    report(&mut harness, set);
    harness.state_mut().forget_sent();
    harness
}

/// The session's values with Crop holding `set` on a 6000 × 4000 photo, through the last
/// command sent.
fn report(harness: &mut Harness<'static, Bench>, set: &[(&str, f32)]) {
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    values.tools[at.expect("Crop among the tools")] = crate::testing::tool_panel::crop(set);
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// The session's values with Crop as on a photo it never cropped: off, at −1:−1.
fn report_new(harness: &mut Harness<'static, Bench>) {
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    let mut new = crate::testing::tool_panel::crop(&[]);
    (new.enabled, new.off, new.edited) = (false, true, false);
    values.tools[at.expect("Crop among the tools")] = new;
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// The last aspect the app keeps, `aspect_first_term` then `aspect_second_term`.
fn remembered(harness: &Harness<'static, Bench>) -> [Option<ControlValue>; 2] {
    let settings = &harness.state().shell.tool_settings;
    [RATIO_D, RATIO_N].map(|term| settings.get(CROP, term).cloned())
}

/// `terms` as the app keeps them.
fn kept(terms: [f32; 2]) -> [Option<ControlValue>; 2] {
    terms.map(|term| Some(ControlValue::Number(term)))
}

/// The option the Aspect list shows.
fn aspect_shown(harness: &Harness<'static, Bench>) -> Option<String> {
    let row = harness.get_by_role_and_label(Role::ComboBox, ASPECT_ROW);
    row.accesskit_node().value().as_deref().map(str::to_owned)
}

/// The terms' gesture changes a new crop's first change starts with.
fn terms_first(terms: [f32; 2]) -> [Command; 2] {
    [(RATIO_D, terms[0]), (RATIO_N, terms[1])].map(|(control, value)| Command::SetControl {
        tool: CROP.to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: false,
    })
}

/// Margins opened, Left focused and `key` pressed on it.
fn press_on_left(harness: &mut Harness<'static, Bench>, key: Key) {
    let shell = &mut harness.state_mut().shell;
    shell.set_group_open(CROP, "margins", true);
    harness.run();
    let left = harness.get_by(|node| {
        node.role() == Role::Slider && node.label().is_some_and(|label| label.contains("Left"))
    });
    left.focus();
    harness.run();
    press_in_frame(harness, Modifiers::NONE, key);
}

/// Crop's state as the app shows it.
fn crop_state(harness: &Harness<'static, Bench>) -> ToolState {
    let tools = &harness.state().mirror.values.tools;
    let state = tools.iter().find(|state| state.tool == CROP);
    state.expect("Crop among the tools").clone()
}

/// `SetControls` on Crop of `writes`, in their order.
fn set_together(writes: &apertrust_tools::Controls) -> Command {
    Command::SetControls {
        tool: CROP.to_owned(),
        values: (writes.iter())
            .map(|(control, value)| (control.to_owned(), value.clone()))
            .collect(),
    }
}

/// The values Crop shows with `set`, every control.
fn shown(set: &[(&str, f32)]) -> apertrust_tools::Controls {
    let state = crate::testing::tool_panel::crop(set);
    crate::mirror::pending::values(&state)
}

/// `text` typed in the Aspect list, opened by a click, and Enter pressed.
fn type_in_aspect(harness: &mut Harness<'static, Bench>, text: &str) {
    harness
        .get_by_role_and_label(Role::ComboBox, ASPECT_ROW)
        .click();
    harness.run();
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// The Aspect list opened and `option` chosen in it.
fn choose_aspect(harness: &mut Harness<'static, Bench>, option: &str) {
    harness
        .get_by_role_and_label(Role::ComboBox, ASPECT_ROW)
        .click();
    harness.run();
    harness.get_by_label(option).click();
    harness.run();
}

/// The tool follows Lens Correction and Rotate and Perspective in the Complete workspace's
/// Geometry tab, after Scopes, which every tab pins, its page drawn there.
#[test]
fn crop_follows_rotate_and_perspective_in_the_geometry_tab() {
    let harness = crop_bench(&AT_3_2);
    let tools = default_tools(GEOMETRY);
    let mut placed = tools.iter().filter(|id| **id != scopes::ID);
    assert_eq!(placed.next(), Some(&"lens_correction"));
    assert_eq!(placed.next(), Some(&"rotate_and_perspective"));
    assert_eq!(placed.next(), Some(&CROP));
    harness.get_by_role_and_label(Role::ComboBox, ASPECT_ROW);
}

/// An Aspect option is one change, sent as the option for the session to write with the
/// frame it holds; the option already shown sends nothing.
#[test]
fn an_aspect_option_is_one_change() {
    let mut harness = crop_bench(&AT_3_2);
    choose_aspect(&mut harness, "16:9, HDTV");
    let chosen = Command::ApplyPreset {
        tool: CROP.to_owned(),
        preset: "aspect_ratio".to_owned(),
        option: "ratio_16_9".to_owned(),
    };
    assert_eq!(harness.state_mut().take_commands(), [chosen]);
    let mut harness = crop_bench(&AT_3_2);
    choose_aspect(&mut harness, "3:2, 35mm");
    assert_eq!(harness.state().commands(), []);
}

/// Custom shows its terms alone, as every option shows its ratio, with no ratio as a
/// decimal after them.
#[test]
fn custom_shows_its_terms() {
    let mut set = AT_3_2;
    (set[0], set[1]) = (("aspect_first_term", 173.0), ("aspect_second_term", 10.0));
    let harness = crop_bench(&set);
    let row = harness.get_by_role_and_label(Role::ComboBox, ASPECT_ROW);
    let shown = row.accesskit_node().value();
    assert_eq!(shown.as_deref(), Some("173:10"));
}

/// A ratio typed in the Aspect list is its two terms, one change, and the last aspect
/// (X12).
#[test]
fn a_typed_ratio_is_one_change() {
    let mut harness = crop_bench(&AT_3_2);
    type_in_aspect(&mut harness, "7:4");
    let typed = Crop
        .typed(
            "aspect_ratio",
            "7:4",
            &crate::testing::tool_panel::crop_photo(),
        )
        .unwrap();
    assert_eq!(harness.state().commands(), [set_together(&typed)]);
    assert_eq!(remembered(&harness), kept([7.0, 4.0]));
}

/// A ratio refused sends nothing; the row keeps darktable's words for why, its value in
/// its error state, its tooltip saying them while it has the focus (X12).
#[test]
fn a_refused_ratio_sends_nothing_and_says_darktable_s_words() {
    for (text, why, words) in [
        (
            "0:3",
            "pair",
            "Invalid ratio format. It should be \"number:number\".",
        ),
        (
            "abc",
            "positive",
            "Invalid ratio format. It should be a positive number.",
        ),
    ] {
        let mut harness = crop_bench(&AT_3_2);
        type_in_aspect(&mut harness, text);
        assert_eq!(harness.state().commands(), [], "{text}");
        assert_eq!(
            harness.state().panels.refused(CROP, "aspect_ratio"),
            Some(Typed(why)),
            "{text}"
        );
        harness
            .get_by_role_and_label(Role::ComboBox, ASPECT_ROW)
            .hover();
        harness.run();
        assert!(harness.query_by_label_contains(words).is_some(), "{text}");
    }
}

/// The flip's button and X each send its writes on the values shown, one change: the
/// term negated with every margin (X13).
#[test]
fn the_flip_s_button_and_x_each_send_one_change() {
    let image = crate::testing::tool_panel::crop_photo();
    let writes = (Crop.action(FLIP, &shown(&AT_3_2), &Default::default(), &image)).unwrap();
    let flipped = set_together(&writes);
    let mut harness = crop_bench(&AT_3_2);
    harness
        .get_by_role_and_label(Role::Button, LANDSCAPE)
        .click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_commands(),
        std::slice::from_ref(&flipped)
    );
    let mut harness = crop_bench(&AT_3_2);
    press_in_frame(&mut harness, Modifiers::NONE, Key::X);
    harness.run();
    assert_eq!(harness.state_mut().take_commands(), [flipped]);
}

/// In Freehand the flip's button is drawn disabled and X sends nothing (X13).
#[test]
fn in_freehand_the_flip_sends_nothing() {
    let freehand = [
        ("aspect_first_term", 0.0),
        ("aspect_second_term", 0.0),
        ("left", 10.0),
    ];
    let mut harness = crop_bench(&freehand);
    let button = harness.get_by_role_and_label(Role::Button, LANDSCAPE);
    assert!(button.accesskit_node().is_disabled());
    press_in_frame(&mut harness, Modifiers::NONE, Key::X);
    harness.run();
    assert_eq!(harness.state().commands(), []);
}

/// A width typed in Size is the four margins that give it, one change; a width that is
/// no whole number above 0 sends nothing (X10).
#[test]
fn a_size_typed_is_one_change() {
    let image = crate::testing::tool_panel::crop_photo();
    let writes = Crop
        .field("width", 3000.0, &shown(&AT_3_2), &image)
        .unwrap();
    for (typed, sent) in [("3000", vec![set_together(&writes)]), ("0", Vec::new())] {
        let mut harness = crop_bench(&AT_3_2);
        let width = harness.get_by(|node| {
            let label = node.label();
            node.role() == Role::TextInput && label.is_some_and(|label| label.contains("Width"))
        });
        width.focus();
        harness.run();
        harness.event(egui::Event::Text(typed.to_owned()));
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(harness.state_mut().take_commands(), sent, "{typed}");
    }
}

/// A width typed in Size while Crop is off works from its defaults, the whole photo Size
/// shows, never the frame it keeps, at the aspect its Aspect row shows, never the one
/// remembered: 3:2 kept, 1:1 remembered, the frame kept off centre.
#[test]
fn a_size_typed_while_off_starts_from_the_whole_photo() {
    let kept = [
        ("aspect_first_term", 3.0),
        ("aspect_second_term", 2.0),
        ("left", 30.0),
        ("right", 10.0),
        ("top", 10.0),
        ("bottom", 10.0),
    ];
    let mut harness = crop_bench(&kept);
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    let mut off = crate::testing::tool_panel::crop(&kept);
    off.enabled = false;
    values.tools[at.expect("Crop among the tools")] = off;
    harness.state().queue(Event::Values(values));
    harness.run();
    crate::crop::remember(&mut harness.state_mut().shell.tool_settings, [1, 1]);
    let defaults = shown(&[("aspect_first_term", 3.0), ("aspect_second_term", 2.0)]);
    let image = crate::testing::tool_panel::crop_photo();
    let writes = Crop.field("width", 3000.0, &defaults, &image).unwrap();
    let width = harness.get_by(|node| {
        let label = node.label();
        node.role() == Role::TextInput && label.is_some_and(|label| label.contains("Width"))
    });
    width.focus();
    harness.run();
    harness.event(egui::Event::Text("3000".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state_mut().take_commands(), [set_together(&writes)]);
}

/// A width typed in Freehand while Crop is off keeps the whole height Size shows: the
/// top and bottom it keeps go back to their defaults with the typed width, never left to
/// turn on with it.
#[test]
fn a_freehand_width_typed_while_off_keeps_the_whole_height() {
    let kept = [("top", 10.0), ("bottom", 10.0)];
    let mut harness = crop_bench(&kept);
    crate::crop::remember(&mut harness.state_mut().shell.tool_settings, [0, 0]);
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    let mut off = crate::testing::tool_panel::crop(&kept);
    off.enabled = false;
    values.tools[at.expect("Crop among the tools")] = off;
    harness.state().queue(Event::Values(values));
    harness.run();
    let width = harness.get_by(|node| {
        let label = node.label();
        node.role() == Role::TextInput && label.is_some_and(|label| label.contains("Width"))
    });
    width.focus();
    harness.run();
    harness.event(egui::Event::Text("3000".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let sent = harness.state_mut().take_commands();
    let [Command::SetControls { values, .. }] = &sent[..] else {
        panic!("one SetControls: {sent:?}");
    };
    for margin in ["top", "bottom"] {
        let written = values.iter().find(|(control, _)| control == margin);
        assert_eq!(
            written.map(|(_, value)| value),
            Some(&ControlValue::Number(0.0)),
            "{margin}"
        );
    }
}

/// An Aspect option chosen is the last aspect, which a new crop on the next photo shows
/// and its first margin change starts with, in the same change: 3:2 chosen, the next
/// photo's Left moved at 3:2.
#[test]
fn a_new_crop_starts_at_the_last_aspect_chosen() {
    let mut harness = crop_bench(&[("aspect_first_term", 16.0), ("aspect_second_term", 9.0)]);
    choose_aspect(&mut harness, "3:2, 35mm");
    assert_eq!(remembered(&harness), kept([3.0, 2.0]));
    report_new(&mut harness);
    harness.state_mut().forget_sent();
    assert_eq!(aspect_shown(&harness).as_deref(), Some("3:2, 35mm"));
    press_on_left(&mut harness, Key::ArrowRight);
    harness.run();
    let sent = harness.state_mut().take_commands();
    let [
        Command::Step {
            source,
            note,
            commands,
        },
    ] = &sent[..]
    else {
        panic!("one change: {sent:?}");
    };
    assert_eq!((*source, note), (StepSource::You, &None));
    assert_eq!(commands[..2], terms_first([3.0, 2.0]));
    assert!(
        matches!(&commands[2..], [Command::SetControl { control, .. }] if control == "left"),
        "{commands:?}"
    );
}

/// A control's reset on a new crop writes nothing: it sends the reset alone, no terms,
/// and leaves Crop off, as darktable's reset at the default changes nothing.
#[test]
fn a_reset_on_a_new_crop_sends_no_terms_and_leaves_it_off() {
    let mut harness = crop_bench(&AT_3_2);
    choose_aspect(&mut harness, "16:9, HDTV");
    report_new(&mut harness);
    harness.state_mut().forget_sent();
    press_on_left(&mut harness, Key::Delete);
    harness.run();
    let reset = Command::ResetControl {
        tool: CROP.to_owned(),
        control: "left".to_owned(),
    };
    assert_eq!(harness.state_mut().take_commands(), [reset]);
    assert!(!crop_state(&harness).enabled);
}

/// A new crop is shown at the last aspect chosen, the original image where none was,
/// Custom's words for terms no option holds, its flip available there, as darktable's
/// `gui_update` writes them in.
#[test]
fn a_new_crop_is_shown_at_the_remembered_aspect() {
    let mut harness = crop_bench(&AT_3_2);
    assert_eq!(aspect_shown(&harness).as_deref(), Some("3:2, 35mm"));
    report_new(&mut harness);
    assert_eq!(aspect_shown(&harness).as_deref(), Some("Original image"));
    let terms = [("aspect_first_term", 9.0), ("aspect_second_term", 7.0)];
    for (term, value) in terms {
        let value = ControlValue::Number(value);
        harness
            .state_mut()
            .shell
            .tool_settings
            .set(CROP, term, value);
    }
    harness.run();
    assert_eq!(aspect_shown(&harness).as_deref(), Some("9:7"));
    let button = harness.get_by_role_and_label(Role::Button, LANDSCAPE);
    assert!(!button.accesskit_node().is_disabled());
}

/// X on a new crop with 3:2 remembered runs the flip its button shows enabled: the
/// remembered aspect turned, its term added to the flip's writes, one change.
#[test]
fn x_flips_a_new_crop_at_the_remembered_aspect() {
    let mut harness = crop_bench(&AT_3_2);
    for (term, value) in [("aspect_first_term", 3.0), ("aspect_second_term", 2.0)] {
        let value = ControlValue::Number(value);
        harness
            .state_mut()
            .shell
            .tool_settings
            .set(CROP, term, value);
    }
    report_new(&mut harness);
    harness.state_mut().forget_sent();
    press_in_frame(&mut harness, Modifiers::NONE, Key::X);
    harness.run();
    let image = crate::testing::tool_panel::crop_photo();
    let at_3_2 = shown(&[("aspect_first_term", 3.0), ("aspect_second_term", 2.0)]);
    let writes = (Crop.action(FLIP, &at_3_2, &Default::default(), &image)).unwrap();
    let Command::SetControls { tool, mut values } = set_together(&writes) else {
        unreachable!("set_together sends SetControls");
    };
    values.insert(
        0,
        ("aspect_second_term".to_owned(), ControlValue::Number(2.0)),
    );
    let flipped = Command::SetControls { tool, values };
    assert_eq!(harness.state_mut().take_commands(), [flipped]);
}

/// Size on a new crop with 16:9 remembered is the photo's whole size, as the session
/// reports it while Crop is off, since an off tool crops nothing.
#[test]
fn an_off_crop_s_size_is_the_whole_photo() {
    let mut harness = crop_bench(&AT_3_2);
    for (term, value) in [("aspect_first_term", 16.0), ("aspect_second_term", 9.0)] {
        let value = ControlValue::Number(value);
        harness
            .state_mut()
            .shell
            .tool_settings
            .set(CROP, term, value);
    }
    report_new(&mut harness);
    let size = ["Width", "Height"].map(|field| {
        let node = harness.get_by(|node| {
            let label = node.label();
            node.role() == Role::TextInput && label.is_some_and(|label| label.contains(field))
        });
        node.accesskit_node().value().as_deref().map(str::to_owned)
    });
    assert_eq!(size, [Some("6000".to_owned()), Some("4000".to_owned())]);
}

/// The flip changes the frame's way up, never the last aspect: darktable keeps the terms'
/// magnitudes.
#[test]
fn the_flip_is_not_remembered() {
    let mut harness = crop_bench(&AT_3_2);
    choose_aspect(&mut harness, "16:9, HDTV");
    report(&mut harness, &AT_3_2);
    harness
        .get_by_role_and_label(Role::Button, LANDSCAPE)
        .click();
    harness.run();
    assert!(matches!(
        &harness.state_mut().take_commands()[..],
        [.., Command::SetControls { .. }]
    ));
    assert_eq!(remembered(&harness), kept([16.0, 9.0]));
}

/// The header's reset sets the last aspect to the original image, its default, where
/// darktable's `gui_reset` sets Freehand, and sends the reset alone.
#[test]
fn the_header_s_reset_sets_the_original_image() {
    let mut harness = crop_bench(&AT_3_2);
    choose_aspect(&mut harness, "16:9, HDTV");
    harness.state_mut().forget_sent();
    harness
        .get_by_role_and_label(Role::Button, "Reset Crop")
        .click();
    harness.run();
    let reset = Command::ResetTool {
        tool: CROP.to_owned(),
    };
    assert_eq!(harness.state_mut().take_commands(), [reset]);
    assert_eq!(remembered(&harness), kept([1.0, 0.0]));
}

/// A ratio refused is the photo's it was typed on: the next photo opening ends it, the
/// row's focus kept.
#[test]
fn a_refusal_ends_as_the_next_photo_opens() {
    let mut harness = crop_bench(&AT_3_2);
    type_in_aspect(&mut harness, "0:3");
    assert_eq!(
        harness.state().panels.refused(CROP, "aspect_ratio"),
        Some(Typed("pair"))
    );
    harness
        .state()
        .queue(Event::Opened(photo_at("/photos/b.ARW")));
    harness.run();
    report(&mut harness, &AT_3_2);
    assert_eq!(harness.state().panels.refused(CROP, "aspect_ratio"), None);
}

/// Crop's group in the cursors' well, as its chevron names its list.
const CROP_LIST: &str = "Crop settings";

/// Crop's frame as a portrait one: 2400 × 3200 on the 6000 × 4000 photo, at 3:2 turned.
const PORTRAIT: [(&str, f32); 6] = [
    ("aspect_first_term", -3.0),
    ("aspect_second_term", 2.0),
    ("left", 30.0),
    ("right", 30.0),
    ("top", 10.0),
    ("bottom", 10.0),
];

/// Crop's frame in Freehand, 10 % from each edge.
const FREEHAND: [(&str, f32); 6] = [
    ("aspect_first_term", 0.0),
    ("aspect_second_term", 0.0),
    ("left", 10.0),
    ("right", 10.0),
    ("top", 10.0),
    ("bottom", 10.0),
];

/// Crop's cursor, the one its group's list chooses.
const CROP_CURSOR: cursors::Cursor = cursors::Cursor {
    owner: cursors::Owner::Tool(CROP),
    id: "crop",
};

/// The `On` Crop's frame turns on with, as its face, C and the panel's button send it.
fn frame_on() -> Command {
    Command::PhotoMode(PhotoModeCommand::On {
        mode: crate::crop::FRAME,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    })
}

/// The cursor chosen.
fn chosen(harness: &Harness<'static, Bench>) -> cursors::Cursor {
    harness.state().shell.cursors.mode.chosen()
}

/// `change`, then Crop's frame turned on: what the group's list sends for a choice.
fn then_frame_on(change: &[Command]) -> Vec<Command> {
    [change, &[frame_on()]].concat()
}

/// The Crop group's list, opened from its chevron.
fn open_crop_list(harness: &mut Harness<'static, Bench>) {
    harness
        .get_by_role_and_label(Role::Button, CROP_LIST)
        .click();
    harness.run();
}

/// The line `name` of the open list: whether it is checked, its key, whether it is disabled.
fn list_line(harness: &Harness<'static, Bench>, name: &str) -> (bool, Option<String>, bool) {
    let menu = harness.get_by_role_and_label(Role::Menu, CROP_LIST);
    let line = menu.get_by_role_and_label(Role::MenuItemRadio, name);
    let node = line.accesskit_node();
    let checked = node.toggled() == Some(egui::accesskit::Toggled::True);
    let key = node.data().keyboard_shortcut().map(str::to_owned);
    (checked, key, node.is_disabled())
}

/// `name` chosen in the open list.
fn choose_in_list(harness: &mut Harness<'static, Bench>, name: &str) {
    let menu = harness.get_by_role_and_label(Role::Menu, CROP_LIST);
    menu.get_by_role_and_label(Role::MenuItemRadio, name)
        .click();
    harness.run();
}

/// The Crop group's list holds the frame's two ways up, a separator and the 22 aspects, with
/// no heading and no icon: the way up the frame has checked, X on the other, the aspect it
/// is at checked, none for a typed ratio, Freehand for 0:0.
#[test]
fn the_crop_group_s_list_holds_the_ways_up_a_separator_and_the_aspects() {
    let mut harness = crop_bench(&AT_3_2);
    open_crop_list(&mut harness);
    let menu = harness.get_by_role_and_label(Role::Menu, CROP_LIST);
    let lines: Vec<String> = (menu.query_all_by_role(Role::MenuItemRadio))
        .map(|line| line.accesskit_node().label().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(lines.len(), 2 + 22);
    assert_eq!(
        lines[..3],
        ["Landscape orientation", "Portrait orientation", "Freehand"]
    );
    assert_eq!(lines[3], "Original image");
    assert_eq!(menu.query_all_by_role(Role::Splitter).count(), 1);
    // The group's cursor stays one face; nothing of the list is a cursor or an action, and
    // no heading stands over the lines.
    assert_eq!(menu.query_all_by_role(Role::MenuItem).count(), 0);
    assert_eq!(menu.query_all_by_role(Role::MenuItemCheckBox).count(), 0);
    assert_eq!(menu.query_all_by_role(Role::Label).count(), 0);
    let checked: Vec<&String> = lines
        .iter()
        .filter(|name| list_line(&harness, name).0)
        .collect();
    assert_eq!(checked, ["Landscape orientation", "3:2, 35mm"]);
    assert_eq!(list_line(&harness, "Landscape orientation").1, None);
    assert_eq!(
        list_line(&harness, "Portrait orientation").1.as_deref(),
        Some("X")
    );
    assert_eq!(list_line(&harness, "3:2, 35mm").1, None);

    // A portrait frame checks the other way up and puts X on the first.
    let mut harness = crop_bench(&PORTRAIT);
    open_crop_list(&mut harness);
    assert!(list_line(&harness, "Portrait orientation").0);
    assert_eq!(list_line(&harness, "Portrait orientation").1, None);
    assert_eq!(
        list_line(&harness, "Landscape orientation").1.as_deref(),
        Some("X")
    );

    // A typed ratio checks no aspect; Freehand at 0:0.
    let mut set = AT_3_2;
    (set[0], set[1]) = (("aspect_first_term", 173.0), ("aspect_second_term", 10.0));
    let mut harness = crop_bench(&set);
    open_crop_list(&mut harness);
    let menu = harness.get_by_role_and_label(Role::Menu, CROP_LIST);
    let aspects = menu.query_all_by_role(Role::MenuItemRadio).skip(2);
    let checked = aspects
        .filter(|line| line.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True));
    assert_eq!(checked.count(), 0);
    let mut harness = crop_bench(&FREEHAND);
    open_crop_list(&mut harness);
    assert!(list_line(&harness, "Freehand").0);
}

/// An aspect chosen in the well leaves what the same aspect chosen in the Aspect row does:
/// the same command, so the same edit and the same history step, and the same aspect
/// remembered; the one already checked sends nothing, in either; and the choice makes Crop
/// the cursor chosen, its frame turned on after the change; for each of the 22 aspects, on
/// a landscape frame and a portrait one; in a window tall enough for the whole list.
#[test]
fn an_aspect_chosen_in_the_well_does_what_the_aspect_row_does() {
    let crop_bench = |set: &[(&str, f32)]| {
        let tall = egui::vec2(SIZE.x, 800.0);
        crop_bench_of(photo_at(OPEN_PHOTO), set, &Settings::default(), tall)
    };
    let mut harness = crop_bench(&AT_3_2);
    open_crop_list(&mut harness);
    let menu = harness.get_by_role_and_label(Role::Menu, CROP_LIST);
    let options: Vec<String> = (menu.query_all_by_role(Role::MenuItemRadio).skip(2))
        .map(|line| line.accesskit_node().label().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(options.len(), 22);
    for (frame, set) in [("landscape", AT_3_2), ("portrait", PORTRAIT)] {
        for option in &options {
            let mut panel = crop_bench(&set);
            choose_aspect(&mut panel, option);
            let mut well = crop_bench(&set);
            open_crop_list(&mut well);
            choose_in_list(&mut well, option);
            let sent = panel.state_mut().take_commands();
            let asked = well.state_mut().take_commands();
            assert_eq!(asked, then_frame_on(&sent), "{frame} {option}");
            assert_eq!(chosen(&well), CROP_CURSOR, "{frame} {option}");
            assert_eq!(remembered(&well), remembered(&panel), "{frame} {option}");
            assert!(
                sent.len() <= 1,
                "{frame} {option}: one change, one history step: {sent:?}"
            );
        }
    }
    // A new crop, off at -1:-1, writes the remembered terms first as the row does.
    let mut panel = crop_bench(&AT_3_2);
    report_new(&mut panel);
    choose_aspect(&mut panel, "Square");
    let mut well = crop_bench(&AT_3_2);
    report_new(&mut well);
    open_crop_list(&mut well);
    choose_in_list(&mut well, "Square");
    let sent = panel.state_mut().take_commands();
    assert!(!sent.is_empty());
    assert_eq!(well.state_mut().take_commands(), then_frame_on(&sent));
    assert_eq!(chosen(&well), CROP_CURSOR);
    assert_eq!(remembered(&well), remembered(&panel));
}

/// A new crop, off at -1:-1, checks the aspect remembered and its frame's way up, Freehand
/// where the last aspect is Freehand, as the Aspect row and the flip's button show them; and
/// its other way up sends what X sends there.
#[test]
fn a_new_crop_s_list_checks_the_remembered_aspect() {
    let remember = |harness: &mut Harness<'static, Bench>, terms: [f32; 2]| {
        let ids = ["aspect_first_term", "aspect_second_term"];
        for (term, value) in ids.into_iter().zip(terms) {
            let value = ControlValue::Number(value);
            (harness.state_mut().shell.tool_settings).set(CROP, term, value);
        }
    };
    let cases: [([f32; 2], &[&str]); 2] = [
        ([3.0, 2.0], &["Landscape orientation", "3:2, 35mm"]),
        // The whole frame's way up stays checked, disabled, as the flip's button shows it.
        ([0.0, 0.0], &["Landscape orientation", "Freehand"]),
    ];
    for (terms, expected) in cases {
        let mut harness = crop_bench(&AT_3_2);
        remember(&mut harness, terms);
        report_new(&mut harness);
        open_crop_list(&mut harness);
        let menu = harness.get_by_role_and_label(Role::Menu, CROP_LIST);
        let checked: Vec<String> = (menu.query_all_by_role(Role::MenuItemRadio))
            .filter(|line| line.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
            .map(|line| line.accesskit_node().label().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(checked, expected, "{terms:?}");
        assert_eq!(
            aspect_shown(&harness).as_deref(),
            expected.last().copied(),
            "{terms:?}"
        );
    }
    let mut x = crop_bench(&AT_3_2);
    remember(&mut x, [3.0, 2.0]);
    report_new(&mut x);
    x.state_mut().forget_sent();
    press_in_frame(&mut x, Modifiers::NONE, Key::X);
    x.run();
    let flipped = x.state_mut().take_commands();
    assert_eq!(flipped.len(), 1);
    let mut well = crop_bench(&AT_3_2);
    remember(&mut well, [3.0, 2.0]);
    report_new(&mut well);
    well.state_mut().forget_sent();
    open_crop_list(&mut well);
    choose_in_list(&mut well, "Portrait orientation");
    assert_eq!(well.state_mut().take_commands(), then_frame_on(&flipped));
}

/// The other way up chosen in the well is X's change, then Crop's frame turned on and Crop
/// the cursor chosen, as its face does; from a landscape frame and from a portrait one.
#[test]
fn the_way_up_chosen_in_the_well_is_x_s_change_and_chooses_crop() {
    for (frame, set, name) in [
        ("landscape", AT_3_2, "Portrait orientation"),
        ("portrait", PORTRAIT, "Landscape orientation"),
    ] {
        let mut x = crop_bench(&set);
        press_in_frame(&mut x, Modifiers::NONE, Key::X);
        x.run();
        let flipped = x.state_mut().take_commands();
        assert_eq!(flipped.len(), 1, "{frame}");
        let mut harness = crop_bench(&set);
        assert_eq!(chosen(&harness), cursors::Cursor::SELECT, "{frame}");
        open_crop_list(&mut harness);
        choose_in_list(&mut harness, name);
        assert_eq!(
            harness.state_mut().take_commands(),
            then_frame_on(&flipped),
            "{frame}"
        );
        assert_eq!(chosen(&harness), CROP_CURSOR, "{frame}");
        assert_eq!(
            harness.state().mirror.photo_modes.active(),
            Some(crate::crop::FRAME),
            "{frame}"
        );
    }
}

/// An option chosen while Crop's frame is on already sends only its change: the frame stays
/// on, with no second `On`, and Crop stays the cursor chosen.
#[test]
fn an_option_chosen_with_the_frame_on_sends_only_its_change() {
    let mut panel = crop_bench(&AT_3_2);
    choose_aspect(&mut panel, "Square");
    let change = panel.state_mut().take_commands();
    assert!(!change.is_empty());
    let mut well = crop_bench(&AT_3_2);
    told(&mut well, Some((crate::crop::FRAME, PhotoModeKind::Adjust)));
    well.state_mut().forget_sent();
    assert_eq!(chosen(&well), CROP_CURSOR, "the frame on chooses Crop");
    open_crop_list(&mut well);
    choose_in_list(&mut well, "Square");
    assert_eq!(well.state_mut().take_commands(), change);
    assert_eq!(chosen(&well), CROP_CURSOR);
}

/// The line already checked, a way up or an aspect, writes nothing but still turns Crop's
/// frame on and chooses Crop's cursor.
#[test]
fn the_line_checked_writes_nothing_and_chooses_crop() {
    for (frame, set, names) in [
        ("landscape", AT_3_2, ["Landscape orientation", "3:2, 35mm"]),
        ("portrait", PORTRAIT, ["Portrait orientation", "3:2, 35mm"]),
    ] {
        for name in names {
            let mut harness = crop_bench(&set);
            open_crop_list(&mut harness);
            assert!(list_line(&harness, name).0, "{frame} {name} is checked");
            choose_in_list(&mut harness, name);
            let sent = harness.state_mut().take_commands();
            assert_eq!(sent, [frame_on()], "{frame} {name}");
            assert_eq!(chosen(&harness), CROP_CURSOR, "{frame} {name}");
        }
    }
}

/// A disabled item does nothing at all, writes nothing and chooses no cursor: the ways up in
/// Freehand, with the reason; and every line while the photo is open for viewing only, with
/// its notice.
#[test]
fn a_disabled_item_writes_nothing_and_says_why() {
    let mut harness = crop_bench(&FREEHAND);
    open_crop_list(&mut harness);
    for name in ["Landscape orientation", "Portrait orientation"] {
        assert!(list_line(&harness, name).2, "{name}");
        choose_in_list(&mut harness, name);
        open_crop_list(&mut harness);
    }
    assert_eq!(harness.state().commands(), []);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    // The aspects stay chosen from Freehand: the list takes them.
    assert!(!list_line(&harness, "Square").2);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "Portrait orientation")
        .hover();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Freehand has no orientation")
            .is_some()
    );

    let viewing = viewed_only(photo_at(OPEN_PHOTO));
    let mut harness = crop_bench_of(viewing, &AT_3_2, &Settings::default(), SIZE);
    open_crop_list(&mut harness);
    for name in [
        "Landscape orientation",
        "Portrait orientation",
        "Square",
        "16:9, HDTV",
    ] {
        assert!(list_line(&harness, name).2, "{name}");
        choose_in_list(&mut harness, name);
        open_crop_list(&mut harness);
    }
    assert_eq!(harness.state().commands(), []);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}

/// The Crop group's list photographed open, in the dark and light themes.
#[test]
fn the_crop_group_s_list_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        let settings = Settings {
            theme,
            ..Settings::default()
        };
        // Tall enough for the whole list.
        let size = egui::vec2(1200.0, 760.0);
        let mut harness = crop_bench_of(photo_at(OPEN_PHOTO), &AT_3_2, &settings, size);
        open_crop_list(&mut harness);
        harness.snapshot(format!("crop-group-list-{name}"));
        results.extend_harness(&mut harness);
    }
}
