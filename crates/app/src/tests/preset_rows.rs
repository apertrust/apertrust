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

//! A preset row that takes typed text and ends with a button between two states, through
//! the app's frame (decision 120): `testing::Following`'s look, which takes a grain typed as
//! a number and refuses the rest as `number`, as Crop's Aspect is to take a ratio (#815),
//! and ends with `swap`, which swaps grain and bias, as Crop's frame's way up.

use apertrust_engine::session::{Selection, SelectionCommand};
use apertrust_tools::Typed;
use apertrust_tools::testing::{Follow, Following};
use apertrust_ui::Icon;

use super::*;

/// The tools of the bench's session: Following's look alone.
static LOOK_TOOLS: [&dyn ProcessingTool; 1] = [&Following(Follow::Look)];

/// The look's row, as screen readers name it: the fixture has no messages, so its words
/// are its message ids.
const LOOK: &str = "tool-sample-preset-look-full";

/// The words of the look's refusal of text that is no number.
const NOT_A_NUMBER: &str = "tool-sample-preset-look-refused-number";

/// The bench whose session runs Following's look alone, first in the Adjust tab with its
/// section open, the photo open from its folder and live with the tool untouched.
fn look_bench() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.app.mirror = Mirror::new(&LOOK_TOOLS, jobs::Mirror::new(None));
    let adjust = &mut bench.shell.workspace.shown.shown.tabs[ADJUST];
    adjust.order.insert(0, "sample");
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("sample", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    let bench = harness.state_mut();
    bench.queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let through = bench.record.count();
    bench.queue(Event::Values(look_values(through)));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The session's values with the look untouched, through the command `through`.
fn look_values(through: u64) -> Values {
    let state = crate::testing::tool_panel::untouched(&Following(Follow::Look));
    Values {
        tools: vec![state],
        ..crate::testing::mirror::report(0.0, through)
    }
}

/// `text` typed in the look's list, opened by a click, and Enter pressed.
fn type_in_look(harness: &mut Harness<'static, Bench>, text: &str) {
    harness.get_by_role_and_label(Role::ComboBox, LOOK).click();
    harness.run();
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// The look's refusal the app keeps, if any.
fn refused(harness: &Harness<'static, Bench>) -> Option<Typed> {
    harness.state().panels.refused("sample", "look")
}

/// Whether the look's tooltip says the refusal, the row hovered.
fn says_refusal(harness: &mut Harness<'static, Bench>) -> bool {
    harness.get_by_role_and_label(Role::ComboBox, LOOK).hover();
    harness.run();
    harness.query_by_label_contains(NOT_A_NUMBER).is_some()
}

/// A press on the photo, away from the Tools panel.
fn press_photo(harness: &mut Harness<'static, Bench>) {
    let at = egui::pos2(200.0, 300.0);
    let events = [
        egui::Event::PointerMoved(at),
        pointer(at, true),
        pointer(at, false),
    ];
    frame(harness, events);
    harness.run();
}

/// Text the tool takes is sent as its writes, one change whose follow writes run once
/// over both (#815): the bias at 20 and the grain at 60, as darktable's aspect callback
/// sets both terms before it applies the aspect.
#[test]
fn typed_text_the_tool_takes_sends_its_writes_as_one_change() {
    let mut harness = look_bench();
    type_in_look(&mut harness, "60:20");
    let together = Command::SetControls {
        tool: "sample".to_owned(),
        values: vec![
            ("bias".to_owned(), ControlValue::Number(20.0)),
            ("grain".to_owned(), ControlValue::Number(60.0)),
        ],
    };
    assert_eq!(harness.state().commands(), [together]);
    assert_eq!(refused(&harness), None);
}

/// Text the tool refuses sends nothing, and the row keeps the refusal, its words its
/// tooltip.
#[test]
fn typed_text_the_tool_refuses_sends_nothing_and_shows_why() {
    let mut harness = look_bench();
    type_in_look(&mut harness, "abc");
    assert_eq!(harness.state().commands(), []);
    assert_eq!(refused(&harness), Some(Typed("number")));
    assert!(says_refusal(&mut harness));
}

/// The refusal lasts while the row has the focus (#815): a press on the photo ends it,
/// and the row, focused again as its list closes on Escape, says nothing of it.
#[test]
fn a_refusal_ends_as_the_row_loses_the_focus() {
    let mut harness = look_bench();
    type_in_look(&mut harness, "abc");
    assert_eq!(refused(&harness), Some(Typed("number")));
    press_photo(&mut harness);
    assert_eq!(refused(&harness), None);
    harness.get_by_role_and_label(Role::ComboBox, LOOK).click();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!says_refusal(&mut harness));
}

/// No typed text is sent while the photo takes no edit: Previous Selection sent as the
/// list is open, which may make another photo active, before its Enter lands.
#[test]
fn typed_text_is_not_sent_while_the_photo_takes_no_edit() {
    let mut harness = look_bench();
    let selection = Selection {
        photos: vec![PathBuf::from(OPEN_PHOTO)],
        active: Some(PathBuf::from(OPEN_PHOTO)),
        previous: true,
        through: harness.state().record.count(),
    };
    harness.state().queue(Event::Selection(selection));
    harness.run();
    harness.get_by_role_and_label(Role::ComboBox, LOOK).click();
    harness.run();
    harness.event(egui::Event::Text("60".to_owned()));
    harness.run();
    press_action(&mut harness, ActionId::PREVIOUS_SELECTION);
    harness.run();
    assert!(!harness.state().mirror.takes_edits());
    harness.key_press(Key::Enter);
    harness.run();
    let previous = Command::Selection(SelectionCommand::Previous);
    assert_eq!(harness.state().commands(), [previous]);
}

/// Where no option matches, a row that says its own Custom (`PresetRow::custom`) shows
/// the tool's words for the values the session reports their arguments for, in place of
/// the shared Custom, which it shows where the session reports none.
#[test]
fn a_row_that_says_its_own_custom_shows_the_tool_s_words() {
    let mut harness = look_bench();
    let shown = |harness: &Harness<'static, Bench>| {
        let row = harness.get_by_role_and_label(Role::ComboBox, LOOK);
        row.accesskit_node().value().as_deref().map(str::to_owned)
    };
    for (custom, words) in [
        (None, "Custom"),
        (
            Some(vec![("grain".to_owned(), 42.0)]),
            "tool-sample-preset-look-custom",
        ),
    ] {
        let mut values = look_values(harness.state().record.count());
        let look = &mut values.tools[0].presets[0];
        look.matching = None;
        look.custom = custom;
        harness.state().queue(Event::Values(values));
        harness.run();
        assert_eq!(shown(&harness).as_deref(), Some(words));
    }
}

/// The look's `swap` reported in the state `on` (`ActionState::on`), with the values
/// untouched.
fn swap_in(harness: &mut Harness<'static, Bench>, on: Option<bool>) {
    let mut values = look_values(harness.state().record.count());
    let swap = (values.tools[0].actions.iter_mut()).find(|action| action.id == "swap");
    swap.expect("the look's swap reported").on = on;
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// The icons the last frame painted inside `rect`, by their textures' names, as
/// `apertrust-ui` names an icon's texture: "icon <file> <pixels>px".
fn icons_in(harness: &Harness<'_, Bench>, rect: egui::Rect) -> Vec<String> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if rect.contains_rect(mesh.calc_bounds()) => {
                textures.meta(mesh.texture_id).map(|meta| meta.name.clone())
            }
            _ => None,
        })
        .filter_map(|name| Some(name.strip_prefix("icon ")?.split(' ').next()?.to_owned()))
        .collect()
}

/// The look's `swap`, drawn with an icon of each of two states, shows the state the
/// session reports: the first's icon and words in its first state and in neither, the
/// second's in its second; screen readers hear it named by the state's words.
#[test]
fn the_look_s_button_shows_the_state_the_session_reports() {
    let first = "tool-sample-action-swap-first";
    let second = "tool-sample-action-swap-second";
    let mut harness = look_bench();
    for (on, icon, name, other) in [
        (Some(false), Icon::Landscape, first, second),
        (Some(true), Icon::Portrait, second, first),
        (None, Icon::Landscape, first, second),
    ] {
        swap_in(&mut harness, on);
        let button = harness.get_by_role_and_label(Role::Button, name);
        let drawn = icons_in(&harness, button.rect());
        assert_eq!(drawn, [icon.name()], "{on:?}");
        assert!(harness.query_by_label(other).is_none(), "{on:?}");
    }
}

/// A press on the look's `swap` sends its writes on the values shown as one change, in
/// either state: grain the bias, 100, and bias the grain, 0, in one `SetControls`.
#[test]
fn a_press_on_the_look_s_button_sends_its_writes_as_one_change() {
    let swapped = Command::SetControls {
        tool: "sample".to_owned(),
        values: vec![
            ("bias".to_owned(), ControlValue::Number(0.0)),
            ("grain".to_owned(), ControlValue::Number(100.0)),
        ],
    };
    for (on, name) in [
        (Some(false), "tool-sample-action-swap-first"),
        (Some(true), "tool-sample-action-swap-second"),
    ] {
        let mut harness = look_bench();
        swap_in(&mut harness, on);
        harness.get_by_role_and_label(Role::Button, name).click();
        harness.run();
        assert_eq!(
            harness.state().commands(),
            std::slice::from_ref(&swapped),
            "{on:?}"
        );
    }
}
