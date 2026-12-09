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

//! Tones' invariants (`docs/tools/tones.md`, Invariants), one test per row, each named
//! after its row: a switched tool's (decision 32), L0 off, L1 on at 0 byte for byte, L2
//! moved and reset, L3 the order and L4 on at its defaults on the CPU. The synthetic ramp
//! and sweep and the small raw run on CI's software GPUs, L4 on the CPU. The raw.pixls.us
//! corpus runs locally, with `APERTRUST_RAW_CORPUS` naming it:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test tones -- --ignored --nocapture
//! ```
//!
//! Synthetic images enter after demosaic, already in the working space: their rows plan
//! the operations from exposure on and leave colorin out. The frame is colorout's output
//! before it is rounded to 8 bits.

#[expect(
    dead_code,
    reason = "L0 to L4 read neither the extended ramp, a jump nor Tones' own synthetic images"
)]
mod common;
mod corpus;
#[expect(
    dead_code,
    reason = "Tones' first step is exact, not measured, and it has no earlier version"
)]
mod switched;

use apertrust_engine::edit::Edit;
use apertrust_engine::export::{BUDGET, Tiling, export};
use apertrust_engine::pipeline::{Instance, Pipe};
use apertrust_plugin::ImageContext;
use apertrust_tools::processing::tones::{BLACKS, HIGHLIGHTS, SHADOWS, Tones, WHITES};

use common::{Bench, Picture, gpu, id, same_pixels, small_raw, sweep};
use corpus::{each_corpus_raw, export_bench};
use switched::{Frame, Rows};

const TONES: &str = "tones";

/// The ramp (`docs/tools/README.md`, Test images): neutral greys one per 1/16 EV from
/// 2⁻¹⁶ to 2⁴, then RGB 0.18. One row, over a colour raw's context with an exposure bias
/// of −0.67 EV.
fn ramp() -> (Picture, ImageContext) {
    common::ramp(&[0.18], -0.67)
}

/// The rows every switched tool's table has the same way ([`switched::Rows`]).
const ROWS: Rows = Rows {
    tool: &Tones,
    letter: "L",
};

// L0: off.

#[test]
fn l0_off_renders_as_no_edit() {
    ROWS.off_renders_as_no_edit(ramp());
}

/// L0 on every corpus raw.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

// L1: on at 0, byte for byte.

/// The tool on at its defaults, a control written at 0, plans `tones`; its frame is no
/// edit's, bit for bit, on one pipeline the operation joins.
fn on_at_0_holds(bench: &mut Bench) {
    let none = bench.edit(&Edit::default(), Frame);
    let on = ROWS.on_at_defaults(bench);
    assert!(on.iter().any(|i| id(i) == TONES), "L1: tones not planned");
    assert!(
        same_pixels(&none, &bench.render(&on)),
        "L1 on {:?}: the frame changed",
        bench.pipe
    );
}

/// L1 on the small raw through the export and the viewport, and on the ramp and the sweep
/// through the export.
#[test]
fn l1_on_at_0_is_byte_identical() {
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let (mosaic, image) = small_raw(-0.67);
        on_at_0_holds(&mut Bench::mosaic(&mosaic, image, pipe));
    }
    for (picture, image) in [ramp(), sweep(-0.67)] {
        on_at_0_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    }
}

/// L1 on every corpus raw: its export, tiled where the raw does not fit, the same bit for
/// bit with the tool on at 0 as with no edit.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l1_on_the_corpus() {
    let mut raws = 0;
    each_corpus_raw(|name, image, input| {
        let export_of = |instances: &[Instance]| {
            let tiling = Tiling::Auto { budget: BUDGET };
            pollster::block_on(export(gpu(), instances, &image, input.clone(), tiling))
                .unwrap()
                .pixels
        };
        let bench = export_bench(image.clone(), input.clone());
        let none = export_of(&bench.instances(&Edit::default(), Frame));
        let on = ROWS.on_at_defaults(&bench);
        assert!(on.iter().any(|i| id(i) == TONES), "L1 on {name}");
        let on = export_of(&on);
        let bits = |pixels: &[[f32; 4]]| pixels.iter().map(|p| p.map(f32::to_bits)).collect();
        let (none, on): (Vec<_>, Vec<_>) = (bits(&none), bits(&on));
        assert!(none == on, "L1 on {name}: the frame changed");
        raws += 1;
    });
    println!("L1 holds on {raws} raws");
}

// L2: each control moved, then reset.

/// Each slider at −1 and +1 EV alone, Highlights −1.5 with Shadows +1.5, and Whites −1
/// with Blacks +0.5: each changes the frame.
const MOVES: [&[(&str, f32)]; 10] = [
    &[(HIGHLIGHTS, -1.0)],
    &[(HIGHLIGHTS, 1.0)],
    &[(SHADOWS, -1.0)],
    &[(SHADOWS, 1.0)],
    &[(WHITES, -1.0)],
    &[(WHITES, 1.0)],
    &[(BLACKS, -1.0)],
    &[(BLACKS, 1.0)],
    &[(HIGHLIGHTS, -1.5), (SHADOWS, 1.5)],
    &[(WHITES, -1.0), (BLACKS, 0.5)],
];

#[test]
fn l2_each_control_moved_then_reset() {
    ROWS.moved_and_reset(&MOVES, ramp());
}

// L3: the order controls were set in.

const PAIRS: [[(&str, f32); 2]; 2] = [
    [(HIGHLIGHTS, -1.0), (SHADOWS, 1.0)],
    [(WHITES, 0.5), (BLACKS, -0.5)],
];

#[test]
fn l3_the_order_controls_are_set_in_does_not_matter() {
    ROWS.order(&PAIRS, sweep(-0.67));
}

/// L2 and L3 on the 90D, through the viewport's frame and the export's.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l2_and_l3_on_the_90d() {
    ROWS.moved_and_order_on_the_corpus(&MOVES, &PAIRS);
}

// L4: on at its defaults, on the CPU.

/// The tool's defaults, each made explicit, bind `tones`' own, every parameter 0, and the
/// tool on at its defaults plans it with no parameter set; off, it plans none.
#[test]
fn l4_on_at_its_defaults_binds_the_operation_s_own() {
    switched::on_at_defaults_holds(&Tones, TONES);
}
