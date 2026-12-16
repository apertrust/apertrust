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

//! Levels' invariants (`docs/tools/levels.md`, Invariants), one test per row, each named
//! after its row: L0 to L2, a switched tool's (decision 32), L3, which instances run, and
//! L4, grey between black and white; L5 is the golden case `levels-tabs`. The synthetic
//! ramp and sweep run on CI's software GPUs, L3 and L4 on the CPU:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test levels -- --nocapture
//! ```
//!
//! Synthetic images enter after demosaic, already in the working space: their rows plan
//! the operations from exposure on and leave colorin out. Every row reads the frame,
//! colorout's output before it is rounded to 8 bits.

#[expect(
    dead_code,
    reason = "Levels' rows read neither the extended ramp nor a luminance"
)]
mod common;
mod corpus;
#[expect(
    dead_code,
    reason = "Levels' rows read neither darktable's chart nor older edits"
)]
mod switched;

use apertrust_engine::edit::{self, Edit};
use apertrust_engine::pipeline::Pipe;
use apertrust_operations::OPERATIONS;
use apertrust_plugin::ImageContext;
use apertrust_tools::processing::levels::{
    self, BLUE_BLACK, BLUE_GREY, BLUE_WHITE, DEFAULTS, GAP, GREEN_BLACK, GREEN_GREY, GREEN_WHITE,
    LUMA_BLACK, LUMA_GREY, LUMA_WHITE, LUMINANCE, Levels, NORMS, PRESERVE, RED_BLACK, RED_GREY,
    RED_WHITE,
};
use apertrust_tools::{ControlValue, ProcessingTool, TOOLS, check};

use common::{Bench, Picture, exact, id, small_raw, sweep};
use switched::{Frame, Rows};

const RGB_LEVELS: &str = "rgblevels";

/// Each tab's levels, black, grey and white.
const TABS: [[&str; 3]; 4] = [
    [LUMA_BLACK, LUMA_GREY, LUMA_WHITE],
    [RED_BLACK, RED_GREY, RED_WHITE],
    [GREEN_BLACK, GREEN_GREY, GREEN_WHITE],
    [BLUE_BLACK, BLUE_GREY, BLUE_WHITE],
];

/// The ramp (`docs/tools/README.md`, Test images): neutral greys one per 1/16 EV from
/// 2⁻¹⁶ to 2⁴, then RGB 0.18. One row, over a colour raw's context with an exposure bias
/// of −0.67 EV.
fn ramp() -> (Picture, ImageContext) {
    common::ramp(&[0.18], -0.67)
}

/// The rows every switched tool's table has the same way ([`switched::Rows`]).
const ROWS: Rows = Rows {
    tool: &Levels,
    letter: "L",
};

/// `control` set to `value` in `edit`, with its follow writes, as the session sets it.
fn set(edit: &mut Edit, control: &str, value: ControlValue) {
    let before = edit.clone();
    let image = common::photo();
    edit.set_control(&Levels, control, value, &image).unwrap();
    let written = [Levels.definition().control(control).unwrap().id];
    edit.follow(&before, &Levels, &written, &image).unwrap();
}

/// An edit with these controls set in this order, each as the session sets it.
fn edit_of(controls: &[(&str, ControlValue)]) -> Edit {
    let mut edit = Edit::default();
    for (control, value) in controls {
        set(&mut edit, control, value.clone());
    }
    edit
}

/// The numbers of `rgblevels`' instances `edit` plans, in order.
fn planned(edit: &Edit) -> Vec<u32> {
    let image = common::photo();
    let instances = edit::instances(edit, OPERATIONS, TOOLS, &image)
        .all()
        .unwrap();
    (instances.iter())
        .filter(|instance| id(instance) == RGB_LEVELS)
        .map(|instance| instance.number)
        .collect()
}

/// The edits that leave the tool on with every value at its default: each control
/// written at its default alone, and every control written at its default.
fn on_at_every_default() -> Vec<Edit> {
    let controls = Levels.definition().controls;
    let mut edits: Vec<Edit> = (controls.iter())
        .map(|control| edit_of(&[(control.id, control.default())]))
        .collect();
    let all: Vec<(&str, ControlValue)> = (controls.iter())
        .map(|control| (control.id, control.default()))
        .collect();
    edits.push(edit_of(&all));
    for edit in &edits {
        assert!(edit.is_on(&Levels), "{edit:?}");
    }
    edits
}

// L0: off, and on at every default.

#[test]
fn l0_off_renders_as_no_edit() {
    ROWS.off_renders_as_no_edit(ramp());
}

/// L0 on every corpus raw: off plans the very instances and cache keys no edit does.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

/// L0 on at every default, on the CPU: the defaults made explicit bind `rgblevels`' own,
/// and on with every value at its default the tool plans no instance, as off does.
#[test]
fn l0_on_at_every_default_plans_no_instance() {
    for image in [common::photo(), ImageContext::full(8, 8)] {
        let problems = check::switched_defaults(&Levels, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
    for edit in on_at_every_default() {
        assert_eq!(planned(&edit), Vec::<u32>::new(), "{edit:?}");
    }
    for edit in switched::off(&Levels) {
        assert_eq!(planned(&edit), Vec::<u32>::new(), "{edit:?}");
    }
}

/// L0 on every default, on the GPU: each such edit renders byte for byte as no edit, on
/// one pipeline on which `rgblevels` joins and leaves on the way.
fn on_at_every_default_holds(bench: &mut Bench) {
    let none = bench.edit(&Edit::default(), Frame);
    let moved = edit_of(&[(LUMA_GREY, ControlValue::Number(0.4))]);
    bench.edit(&moved, Frame);
    for edit in on_at_every_default() {
        assert!(
            exact(&none, &bench.edit(&edit, Frame)),
            "L0 on {:?}: {edit:?}",
            bench.pipe
        );
    }
}

#[test]
fn l0_on_at_every_default_renders_as_no_edit() {
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let (mosaic, image) = small_raw(-0.67);
        on_at_every_default_holds(&mut Bench::mosaic(&mosaic, image, pipe));
    }
    for (picture, image) in [ramp(), sweep(-0.67)] {
        on_at_every_default_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    }
}

// L1: a control moved and reset.

const MOVES: [&[(&str, f32)]; 6] = [
    &[(LUMA_BLACK, 0.1)],
    &[(LUMA_GREY, 0.35)],
    &[(RED_WHITE, 0.85)],
    &[(GREEN_GREY, 0.6)],
    &[(BLUE_BLACK, 0.05)],
    &[(LUMA_WHITE, 0.9), (RED_GREY, 0.45), (BLUE_WHITE, 0.95)],
];

#[test]
fn l1_a_control_moved_and_reset_renders_as_no_edit() {
    ROWS.moved_and_reset(&MOVES, sweep(-0.67));
}

// L2: the order controls were set in.

const PAIRS: [[(&str, f32); 2]; 3] = [
    [(LUMA_BLACK, 0.1), (LUMA_WHITE, 0.9)],
    [(LUMA_GREY, 0.4), (RED_GREY, 0.55)],
    [(GREEN_WHITE, 0.9), (BLUE_BLACK, 0.05)],
];

#[test]
fn l2_controls_render_the_same_whichever_came_first() {
    ROWS.order(&PAIRS, sweep(-0.67));
}

/// L1 and L2 on the 90D, through the viewport's frame and the export's.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l1_and_l2_on_the_corpus() {
    ROWS.moved_and_order_on_the_corpus(&MOVES, &PAIRS);
}

// L3: which instances run.

/// Controls set in order, each with its value.
type Set = Vec<(&'static str, ControlValue)>;

/// Luma's instance runs only while one of its values is off its default, its levels or
/// Preserve colours; Red, Green and Blue's only while one of their levels is.
#[test]
fn l3_each_instance_runs_only_while_its_values_are_off_their_defaults() {
    let number = ControlValue::Number;
    let choice = ControlValue::Choice;
    let mut cases: Vec<(Set, &[u32])> = Vec::new();
    for (tab, levels) in TABS.iter().enumerate() {
        let runs: &[u32] = if tab == 0 { &[0] } else { &[1] };
        for (point, &control) in levels.iter().enumerate() {
            let moved = if point == 1 {
                0.4
            } else {
                0.25 * point as f32 + 0.1
            };
            cases.push((vec![(control, number(moved))], runs));
            cases.push((vec![(control, number(DEFAULTS[point]))], &[]));
        }
    }
    for norm in 0..NORMS.len() as u32 {
        let runs: &[u32] = if norm == LUMINANCE { &[] } else { &[0] };
        cases.push((vec![(PRESERVE, choice(norm))], runs));
    }
    cases.push((
        vec![(LUMA_GREY, number(0.4)), (BLUE_WHITE, number(0.9))],
        &[0, 1],
    ));
    cases.push((
        vec![(PRESERVE, choice(0)), (GREEN_BLACK, number(0.1))],
        &[0, 1],
    ));
    for (controls, runs) in cases {
        assert_eq!(planned(&edit_of(&controls)), runs, "{controls:?}");
    }
}

// L4: grey between black and white.

/// Black, grey and white each set through the session over a grid of starting levels,
/// with the follow writes: black and white stay at least twice the gap apart, grey at
/// least the gap from each, and the value set lands where it was put unless the others'
/// room refuses it.
#[test]
fn l4_grey_stays_between_black_and_white() {
    let steps = [0.0, 0.05, 0.2, 0.45, 0.5, 0.55, 0.8, 0.95, 1.0];
    let mut checked = 0;
    for levels in TABS {
        for &black in &steps[..5] {
            for &white in &steps[4..] {
                let start = levels::held([black, (black + white) / 2.0, white], 1);
                let start_edit = edit_of(&[
                    (levels[0], ControlValue::Number(start[0])),
                    (levels[2], ControlValue::Number(start[2])),
                    (levels[1], ControlValue::Number(start[1])),
                ]);
                for (point, &control) in levels.iter().enumerate() {
                    for &value in &steps {
                        let mut edit = start_edit.clone();
                        set(&mut edit, control, ControlValue::Number(value));
                        let read = |id: &str| match edit.tool("levels").unwrap().get(id) {
                            Some(ControlValue::Number(v)) => *v,
                            _ => DEFAULTS[levels.iter().position(|c| *c == id).unwrap()],
                        };
                        let [b, g, w] = [read(levels[0]), read(levels[1]), read(levels[2])];
                        let at = format!("{control} = {value} from {start:?}: {b} {g} {w}");
                        assert!((0.0..=1.0).contains(&b) && (0.0..=1.0).contains(&w), "{at}");
                        assert!(w - b >= 2.0 * GAP - 1e-6, "{at}");
                        assert!(g - b >= GAP - 1e-6 && w - g >= GAP - 1e-6, "{at}");
                        assert_eq!([b, g, w], levels::held([b, g, w], point), "{at}");
                        checked += 1;
                    }
                }
            }
        }
    }
    println!("L4 holds over {checked} moves");
}

/// The graph's moves, a handle set first and then grey where the drag keeps it
/// (`levels::moved`), as the app sends them, land through the session's follow writes where
/// `moved` puts them: the follow holds each level against the others as they stand, and
/// grey set last overrides what it holds, so the proportional move is never lost, whichever
/// way black or white goes.
#[test]
fn l4_the_graph_s_moves_land_where_the_drag_keeps_them() {
    let targets = [0.0, 0.05, 0.2, 0.45, 0.5, 0.55, 0.8, 0.95, 1.0];
    let mut checked = 0;
    for levels in TABS {
        for black in [0.0, 0.1, 0.3, 0.5] {
            for white in [0.6, 0.75, 0.9, 1.0] {
                for share in [0.1, 0.25, 0.5, 0.75, 0.9] {
                    let start = [black, black + share * (white - black), white];
                    if white - black < 2.0 * GAP || start[1] - black < GAP || white - start[1] < GAP
                    {
                        continue;
                    }
                    let start_edit = edit_of(&[
                        (levels[0], ControlValue::Number(start[0])),
                        (levels[2], ControlValue::Number(start[2])),
                        (levels[1], ControlValue::Number(start[1])),
                    ]);
                    for handle in 0..3 {
                        for &to in &targets {
                            let want = levels::moved(start, handle, to, share);
                            let mut edit = start_edit.clone();
                            set(
                                &mut edit,
                                levels[handle],
                                ControlValue::Number(want[handle]),
                            );
                            if handle != 1 {
                                set(&mut edit, levels[1], ControlValue::Number(want[1]));
                            }
                            let read =
                                |at: usize| match edit.tool("levels").unwrap().get(levels[at]) {
                                    Some(ControlValue::Number(v)) => *v,
                                    _ => DEFAULTS[at],
                                };
                            let got = [read(0), read(1), read(2)];
                            assert_eq!(
                                got, want,
                                "{} to {to} from {start:?}, share {share}",
                                levels[handle]
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    println!("L4's graph moves land over {checked} moves");
}
