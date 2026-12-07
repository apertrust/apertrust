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

//! A line of fields a tool works out, through the app's frame (decision 120):
//! `testing::Following`'s amounts (`Follow::Worked`), whose total writes grain the total
//! less the bias and refuses a value that is no whole number as `whole`, as Crop's Size is
//! to write its margins (#815).

use apertrust_tools::Typed;
use apertrust_tools::testing::{Follow, Following};

use super::*;

/// The tools of the bench's session: Following's amounts alone.
static WORKED_TOOLS: [&dyn ProcessingTool; 1] = [&Following(Follow::Worked)];

/// The total's field, as screen readers name it: the fixture has no messages, so its name
/// is its message id.
const TOTAL: &str = "tool-sample-worked-total";

/// The words of the total's refusal of a value that is no whole number.
const NOT_WHOLE: &str = "tool-sample-worked-total-refused-whole";

/// The bench whose session runs Following's amounts alone, first in the Adjust tab with
/// its section open, the photo open from its folder and live with the tool untouched: the
/// total at 100 %, grain at 0 and the bias at 100.
fn worked_bench() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.app.mirror = Mirror::new(&WORKED_TOOLS, jobs::Mirror::new(None));
    let adjust = &mut bench.shell.workspace.shown.shown.tabs[ADJUST];
    adjust.order.insert(0, "sample");
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("sample", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    let bench = harness.state_mut();
    bench.queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let through = bench.record.count();
    let state = crate::testing::tool_panel::untouched(&Following(Follow::Worked));
    bench.queue(Event::Values(Values {
        tools: vec![state],
        ..crate::testing::mirror::report(0.0, through)
    }));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The total's field, found by its name.
fn total<'h>(harness: &'h Harness<'static, Bench>) -> egui_kittest::Node<'h> {
    harness.get_by(|node| {
        node.role() == Role::TextInput && node.label().is_some_and(|label| label.contains(TOTAL))
    })
}

/// `text` typed in the total, its number selected as the focus arrives, and Enter pressed.
fn type_in_total(harness: &mut Harness<'static, Bench>, text: &str) {
    total(harness).focus();
    harness.run();
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// The total's refusal the app keeps, if any.
fn refused(harness: &Harness<'static, Bench>) -> Option<Typed> {
    harness.state().panels.refused_worked("sample", "total")
}

/// Whether the total's tooltip says the refusal, the field hovered.
fn says_refusal(harness: &mut Harness<'static, Bench>) -> bool {
    total(harness).hover();
    harness.run();
    harness.query_by_label_contains(NOT_WHOLE).is_some()
}

/// The field shows what the session reports the tool works out: the total, 100.
#[test]
fn a_worked_field_shows_the_value_the_session_reports() {
    let harness = worked_bench();
    assert_eq!(total(&harness).value().as_deref(), Some("100"));
}

/// A value the tool takes is sent as its writes, one change whose follow writes run once
/// over them all: a total of 160 with the bias at 100 sets grain at 60.
#[test]
fn a_value_the_tool_takes_sends_its_writes_as_one_change() {
    let mut harness = worked_bench();
    type_in_total(&mut harness, "160");
    let set = Command::SetControls {
        tool: "sample".to_owned(),
        values: vec![("grain".to_owned(), ControlValue::Number(60.0))],
    };
    assert_eq!(harness.state().commands(), [set]);
    assert_eq!(refused(&harness), None);
}

/// A value the tool refuses sends nothing, and the field keeps the refusal, its words its
/// tooltip, until it takes the focus again.
#[test]
fn a_value_the_tool_refuses_sends_nothing_and_shows_why() {
    let mut harness = worked_bench();
    type_in_total(&mut harness, "130.5");
    assert_eq!(harness.state().commands(), []);
    assert_eq!(refused(&harness), Some(Typed("whole")));
    assert!(says_refusal(&mut harness));
    total(&harness).focus();
    harness.run();
    assert_eq!(refused(&harness), None);
}
