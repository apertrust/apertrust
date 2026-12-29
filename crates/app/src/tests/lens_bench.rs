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

//! The bench the Lens Correction tests share: Lens correction alone on the Lensfun method,
//! its section open in the Adjust tab, the photo live, and a recorded session that answers
//! its lists.

use apertrust_engine::session::ControlState;
use apertrust_plugin::{Note, NoteKind, TextChoice, TextChoices};
use apertrust_tools::processing::lens_correction::Ungated;

use super::*;

/// The tools of the bench's session: Lens correction as the Lensfun method works, its gate
/// lifted.
pub(super) static TOOLS: [&dyn ProcessingTool; 1] = [&Ungated];

pub(super) fn choice(group: &str, label: &str) -> TextChoice {
    TextChoice {
        value: label.to_owned(),
        group: group.to_owned(),
        label: label.to_owned(),
        details: Vec::new(),
    }
}

/// The lens list the session answers with: the photo's lens first, then three makers.
pub(super) fn lenses() -> TextChoices {
    TextChoices {
        matches: vec![choice("Fujifilm", "XF16-55mmF2.8 R LM WR")],
        all: vec![
            choice("Canon", "EF 50mm f/1.8"),
            choice("Fujifilm", "XF16-55mmF2.8 R LM WR"),
            choice("Fujifilm", "XF35mmF1.4 R"),
            choice("Laowa", "10-18mm f/4.5-5.6"),
        ],
    }
}

fn note(id: &'static str) -> Note {
    Note {
        id,
        kind: NoteKind::NotApplied,
        text: id.to_owned(),
    }
}

/// The values of Lens correction on the Lensfun method with `camera` and `lens` held and
/// `notes` of the operation's on, through the command `through`.
pub(super) fn values(through: u64, camera: &str, lens: &str, notes: &[&'static str]) -> Values {
    let mut state = crate::testing::tool_panel::untouched(&Ungated);
    let set = |state: &mut apertrust_engine::session::ToolState, id: &str, value: ControlValue| {
        let found: &mut ControlState = state.controls.iter_mut().find(|c| c.control == id).unwrap();
        found.value = value;
    };
    let method = Ungated.definition().control("method").unwrap();
    let apertrust_tools::ControlKind::Choice { options, .. } = method.kind else {
        panic!("the method is a choice");
    };
    let lensfun = options
        .iter()
        .position(|o| *o == "lensfun_database")
        .unwrap();
    set(&mut state, "method", ControlValue::Choice(lensfun as u32));
    set(
        &mut state,
        "camera_model",
        ControlValue::Text(camera.to_owned()),
    );
    set(
        &mut state,
        "lens_model",
        ControlValue::Text(lens.to_owned()),
    );
    // What the controls can do follows the method.
    crate::testing::tool_panel::report_availability(&Ungated, &mut state);
    state.off = false;
    state.enabled = true;
    state.notes = notes.iter().copied().map(note).collect();
    Values {
        tools: vec![state],
        ..crate::testing::mirror::report(0.0, through)
    }
}

/// The bench whose session runs Lens correction alone, its section open in the Adjust tab,
/// the photo open and live with the camera and lens given, the session answering a
/// `TextChoices` for the lens with `lenses()` and for the camera with a list of one.
pub(super) fn lens_bench(
    camera: &str,
    lens: &str,
    notes: &[&'static str],
) -> Harness<'static, Bench> {
    lens_bench_of(|through| values(through, camera, lens, notes))
}

/// The same bench, the photo's values the ones `values` makes, given the number of the
/// command they answer.
pub(super) fn lens_bench_of(values: impl Fn(u64) -> Values) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.app.mirror = Mirror::new(&TOOLS, jobs::Mirror::new(None));
    let adjust = &mut bench.shell.workspace.shown.shown.tabs[ADJUST];
    adjust.order.insert(0, "lens_correction");
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("lens_correction", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    let bench = harness.state_mut();
    bench.queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let through = bench.record.count();
    bench.queue(Event::Values(values(through)));
    harness.run();
    let bench = harness.state_mut();
    bench.record.answer(|command, number| match command {
        Command::TextChoices { tool, control, .. } => {
            let choices = if control == "lens_model" {
                lenses()
            } else {
                TextChoices {
                    matches: Vec::new(),
                    all: vec![choice("Fujifilm", "X-T3")],
                }
            };
            vec![Event::TextChoices {
                command: number,
                tool: tool.clone(),
                control: control.clone(),
                choices: Ok(choices),
            }]
        }
        _ => Vec::new(),
    });
    harness.state_mut().forget_sent();
    harness
}
