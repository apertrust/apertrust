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

//! Lens Correction's invariants for the embedded method and Only manual vignette
//! (`docs/tools/lens-correction.md`,
//! Invariants), one test per row, each named after its row: a switched tool's (decision
//! 32), N0 off, N1 on at darktable's defaults, N3 each control moved and the tool reset,
//! N4 the order, then N5, the method's options, N6, the fine-tunes' conditions, N8,
//! Corrections None, N9, the tool not safe to copy, and N14, on a layer. N2, the first
//! step on `xtransIV.raf`, N7, Corrections done, the Lensfun rows N10 to N12 and N15, and
//! N13, Show vignette correction, come with the parts that build them. The small raw and
//! the synthetic sweep run on CI's software GPUs, N1 and N5 to N9 on the CPU; N6 and N8's
//! conditions and N14 are held by the tool's own tests too (`lens_correction/tests.rs`).
//! The raw.pixls.us corpus runs locally, with `APERTRUST_RAW_CORPUS` naming it:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test lens_correction -- --ignored --nocapture
//! ```
//!
//! The synthetic images carry Fujifilm's X-T3 corrections, as the tool lists Embedded
//! metadata, which is the method the rows run, only on a photo that records them.

#[expect(
    dead_code,
    reason = "Lens Correction's rows read neither the ramps nor a luminance"
)]
mod common;
mod corpus;
#[expect(
    dead_code,
    reason = "its rows use switched::Rows' edit builder and the off rows alone"
)]
mod switched;

use apertrust_engine::edit::{Edit, EditError};
use apertrust_engine::pipeline::Pipe;
use apertrust_operations::OPERATIONS;
use apertrust_operations::lens::{self, Lens};
use apertrust_plugin::{
    FujifilmCorrection, ImageContext, LensCorrection, Operation, ParamValues, Value,
};
use apertrust_tools::processing::lens_correction::{LENS_CORRECTION, LensCorrection as Tool};
use apertrust_tools::{ControlValue, ProcessingTool, TOOLS, check};
use apertrust_ui::{Locale, Translator};

use common::{Bench, exact, same_pixels, small_raw, sweep};
use switched::{Frame, Rows};

/// The operation it drives.
const LENS: &str = "lens";

const TOOL: &Tool = &Tool;

const ROWS: Rows = Rows {
    tool: TOOL,
    letter: "N",
};

/// An X-Trans IV or V profile from its tags' values: the knots in 1420ths, distortion and
/// chromatic aberration in 65536ths, vignetting in 2048ths, as Exiv2 reads them.
fn x_trans_iv(
    distortion: [i32; 9],
    ca_r: [i32; 9],
    ca_b: [i32; 9],
    vignetting: [i32; 9],
) -> FujifilmCorrection {
    let knots = [502, 710, 870, 1004, 1123, 1230, 1328, 1420, 1506];
    let mut fuji = FujifilmCorrection {
        nc: 9,
        cropf: 1.0,
        ..FujifilmCorrection::default()
    };
    for i in 0..9 {
        fuji.knots[i] = knots[i] as f32 / 1420.0;
        fuji.distortion[i] = distortion[i] as f32 / 65536.0;
        fuji.ca_r[i] = ca_r[i] as f32 / 65536.0;
        fuji.ca_b[i] = ca_b[i] as f32 / 65536.0;
        fuji.vignetting[i] = vignetting[i] as f32 / 2048.0;
    }
    fuji
}

/// `xtransIV.raf`'s: the X-T3 with a Sigma 18-50mm F2.8 DC DN, barrel distortion, its
/// vignetting down to 40% past the corner.
fn x_t3() -> LensCorrection {
    LensCorrection::Fujifilm(x_trans_iv(
        [
            -90947, -181789, -267578, -345684, -414736, -469789, -506315, -518421, -530526,
        ],
        [2, 2, 2, 2, 2, 0, 0, -6, -6],
        [4, 4, 6, 8, 8, 12, 18, 24, 24],
        [
            200014, 195174, 189615, 183157, 176751, 167906, 151037, 106023, 81680,
        ],
    ))
}

/// `image` recording the X-T3's corrections.
fn corrected(mut image: ImageContext) -> ImageContext {
    image.camera.as_mut().unwrap().lens_correction = Some(x_t3());
    image
}

/// A small raw that carries corrections, with this exposure bias.
fn lensed_raw(bias: f32) -> (Vec<u16>, ImageContext) {
    let (mosaic, image) = small_raw(bias);
    (mosaic, corrected(image))
}

/// The synthetic sweep, over a context that carries corrections.
fn lensed_sweep(bias: f32) -> (common::Picture, ImageContext) {
    let (picture, image) = sweep(bias);
    (picture, corrected(image))
}

/// The benches every row runs on, each fresh: the small raw through the export and the
/// viewport, and the sweep through the export.
const BENCHES: usize = 3;

fn bench(which: usize) -> Bench {
    let viewport = Pipe::Viewport {
        width: 40,
        height: 30,
    };
    if which == 2 {
        let (picture, image) = lensed_sweep(-0.67);
        return Bench::picture(&picture, image, Pipe::Export);
    }
    let (mosaic, image) = lensed_raw(-0.67);
    Bench::mosaic(&mosaic, image, [Pipe::Export, viewport][which])
}

fn benches() -> impl Iterator<Item = Bench> {
    (0..BENCHES).map(bench)
}

// N0: off.

/// Row 0: no edit, then the tool on at darktable's defaults joining the plan and leaving
/// it, then each edit that leaves the tool off, every frame as the first.
#[test]
fn n0_off_renders_as_no_edit() {
    for mut bench in benches() {
        let none = bench.edit(&Edit::default(), Frame);
        let joined = ROWS.on_at_defaults(&bench);
        bench.render(&joined);
        for edit in switched::off(TOOL) {
            assert!(
                exact(&none, &bench.edit(&edit, Frame)),
                "N0 on {:?}",
                bench.pipe
            );
        }
    }
}

#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn n0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

// N1: on at darktable's defaults.

/// The tool's defaults, each made explicit, bind the operation's defaults for each photo
/// (`check::switched_defaults`): a raw that carries corrections, one that carries none and
/// a monochrome one; on at its defaults it plans `lens` with only its method set, the
/// operation's default for the photo, where the method applies, nothing where it cannot,
/// and off it plans nothing.
#[test]
fn n1_on_at_darktable_s_defaults_binds_the_operation_s_defaults() {
    let mut monochrome = common::photo();
    monochrome.camera.as_mut().unwrap().cfa = None;
    for image in [
        corrected(common::photo()),
        common::photo(),
        monochrome,
        ImageContext::full(8, 8),
    ] {
        let problems = check::switched_defaults(TOOL, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
        // Corrections written at its default: a click that leaves a value where it was.
        let mut on = Edit::default();
        let default = TOOL.defaults(&image).get("corrections").unwrap().clone();
        on.set_control(TOOL, "corrections", default, &image)
            .unwrap();
        assert!(on.is_on(TOOL));
        let defaults = lens::defaults(&image);
        match switched::bound(&on, LENS, &image) {
            Some(params) => {
                let set: Vec<_> = params.iter().collect();
                assert_eq!(set.len(), 1, "{params:?}");
                assert_eq!(params.choice("method"), defaults.choice("method"));
                assert_eq!(params.choice("method"), lens::EMBEDDED_METADATA);
            }
            None => assert!(
                image
                    .camera
                    .as_ref()
                    .is_none_or(|c| c.lens_correction.is_none())
            ),
        }
        for edit in switched::off(TOOL) {
            assert!(switched::bound(&edit, LENS, &image).is_none());
        }
    }
}

// N3: each control moved, then reset.

/// Each fine-tune moved to a value that changes the frame, Image scale, Corrections set to
/// an option that leaves a correction out, each manual vignette control, alone and with
/// Only manual vignette; Correction method written at its default, which turns the tool on
/// and leaves the frame as it was.
const MOVES: [&[(&str, f32)]; 11] = [
    &[("distortion", 0.5)],
    &[("vignetting", 1.5)],
    &[("fine_tune_tca_red", 2.0), ("fine_tune_tca_blue", 0.0)],
    &[("image_scale", 1.2)],
    &[("corrections", 5.0)],
    &[("distortion", 0.5), ("method", 0.0), ("vignetting", 0.2)],
    &[("strength", 50.0)],
    &[("strength", 60.0), ("radius", 20.0)],
    &[("strength", 80.0), ("steepness", 90.0)],
    &[("method", 2.0), ("strength", 50.0)],
    &[("method", 2.0), ("strength", 80.0), ("radius", 10.0)],
];

/// Each move changes the frame from the tool on at its defaults; reset by `ResetControl`,
/// control by control, it leaves the tool on at darktable's defaults, and by `ResetTool`
/// it renders as no edit.
#[test]
fn n3_a_control_moved_and_reset_renders_as_on_and_the_tool_reset_as_no_edit() {
    for mut bench in benches() {
        let none = bench.edit(&Edit::default(), Frame);
        let on = ROWS.on_at_defaults(&bench);
        let on = bench.render(&on);
        for set in MOVES {
            let mut edit = edit_of(set, &bench.image);
            let moved = bench.edit(&edit, Frame);
            assert!(
                !same_pixels(&on, &moved),
                "{set:?} moves the frame from the tool on"
            );
            for (control, _) in set {
                edit.reset_control(TOOL, control).unwrap();
            }
            assert!(edit.is_on(TOOL), "{set:?}, reset control by control");
            assert!(
                exact(&on, &bench.edit(&edit, Frame)),
                "{set:?}, reset control by control on {:?}",
                bench.pipe
            );
            let mut edit = edit_of(set, &bench.image);
            bench.edit(&edit, Frame);
            edit.reset_tool(TOOL);
            assert_eq!(edit, Edit::default());
            assert!(
                exact(&none, &bench.edit(&edit, Frame)),
                "{set:?}, the tool reset on {:?}",
                bench.pipe
            );
        }
    }
}

/// An edit with these controls set, in this order, on `image`, the photo they are listed
/// for: a number as itself, a choice by its option's index.
fn edit_of(set: &[(&str, f32)], image: &ImageContext) -> Edit {
    let mut edit = Edit::default();
    for &(control, value) in set {
        let value = match control {
            "method" | "corrections" => ControlValue::Choice(value as u32),
            _ => ControlValue::Number(value),
        };
        edit.set_control(TOOL, control, value, image).unwrap();
    }
    edit
}

// N4: the order controls were set in.

const PAIRS: [[(&str, f32); 2]; 4] = [
    [("distortion", 0.5), ("image_scale", 1.1)],
    [("corrections", 5.0), ("vignetting", 0.3)],
    [("fine_tune_tca_red", 1.5), ("fine_tune_tca_blue", 0.5)],
    [("strength", 40.0), ("method", 2.0)],
];

/// One pipeline sets `first`, then both; another sets `second`, then both: the two frames
/// are the same, byte for byte.
#[test]
fn n4_controls_render_the_same_whichever_came_first() {
    for [first, second] in PAIRS {
        for which in 0..BENCHES {
            let frame = |order: [(&str, f32); 2]| {
                let mut one = bench(which);
                let image = one.image.clone();
                one.edit(&edit_of(&order[..1], &image), Frame);
                one.edit(&edit_of(&order, &image), Frame)
            };
            assert!(
                exact(&frame([first, second]), &frame([second, first])),
                "N4 with {first:?} and {second:?} on bench {which}"
            );
        }
    }
}

// N5: the method's options.

/// Correction method lists Embedded metadata, Lensfun database and Only manual vignette on a
/// raw that carries corrections, the last two on one without; writing Embedded metadata on a
/// raw without is refused, and Lensfun database, which is not ported, on either.
#[test]
fn n5_the_method_lists_what_the_photo_has() {
    let with = corrected(common::photo());
    let without = common::photo();
    assert_eq!(
        TOOL.options("method", &with),
        [
            "embedded_metadata",
            "lensfun_database",
            "only_manual_vignette"
        ]
    );
    assert_eq!(
        TOOL.options("method", &without),
        ["lensfun_database", "only_manual_vignette"]
    );
    let embedded = ControlValue::Choice(0);
    let lensfun = ControlValue::Choice(1);
    Edit::default()
        .set_control(TOOL, "method", embedded.clone(), &with)
        .unwrap();
    let mut edit = Edit::default();
    let error = edit
        .set_control(TOOL, "method", embedded, &without)
        .unwrap_err();
    assert!(matches!(error, EditError::NotListed { .. }), "{error:?}");
    for image in [&with, &without] {
        let error = edit
            .set_control(TOOL, "method", lensfun.clone(), image)
            .unwrap_err();
        assert!(matches!(error, EditError::Control { .. }), "{error:?}");
        edit.set_control(TOOL, "method", ControlValue::Choice(2), image)
            .unwrap();
    }
}

/// Only manual vignette applies to every raw: on one that carries no corrections the tool
/// binds it with its manual vignette, and the operation accepts it.
#[test]
fn n5_only_manual_vignette_applies_without_corrections() {
    for image in [common::photo(), corrected(common::photo())] {
        let edit = edit_of(&[("method", 2.0), ("strength", 50.0)], &image);
        let params = switched::bound(&edit, LENS, &image).unwrap();
        assert_eq!(params.choice("method"), lens::ONLY_VIGNETTE);
        assert_eq!(params.float("v_strength"), 0.5);
        let resolved = Lens
            .schema()
            .resolve_over(&lens::defaults(&image), &params)
            .unwrap();
        assert!(lens::commit(&resolved, &image).is_ok());
    }
}

/// An edit another photo made, holding Embedded metadata, on a photo that carries none:
/// kept as it is, the tool on, and the operation refusing it (`NotPorted`), so the tool
/// binds nothing there, as the page's states say.
#[test]
fn n5_embedded_metadata_held_by_a_pasted_edit_is_not_applied_without_corrections() {
    let with = corrected(common::photo());
    let without = common::photo();
    let edit = edit_of(&[("method", 0.0)], &with);
    assert!(edit.is_on(TOOL));
    // The operation refuses the method there, and would fail the whole render; the tool
    // plans nothing instead.
    let mut embedded = ParamValues::new();
    embedded.set("method", Value::Choice(lens::EMBEDDED_METADATA));
    let refused = Lens
        .schema()
        .resolve_over(&lens::defaults(&without), &embedded)
        .unwrap();
    assert!(lens::commit(&refused, &without).is_err());
    assert_eq!(switched::bound(&edit, LENS, &without), None);
    // On a photo that carries corrections the same edit applies.
    let params = switched::bound(&edit, LENS, &with).unwrap();
    let resolved = Lens
        .schema()
        .resolve_over(&lens::defaults(&with), &params)
        .unwrap();
    assert!(lens::commit(&resolved, &with).is_ok());
}

// N6: the fine-tunes' conditions.

/// The conditions are the tool's own (`lens_correction/tests.rs`, Sony, Fujifilm, DNG with
/// and without each opcode, Olympus with and without chromatic aberration data, Panasonic); here each
/// reason a control gives for being disabled has its words in every language.
#[test]
fn n6_the_reason_a_control_is_disabled_has_its_words() {
    for reason in ["not_recorded", "method_not_applied", "lensfun_not_ported"] {
        let id = apertrust_tools::messages::unavailable(LENS_CORRECTION, reason);
        for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
            assert!(Translator::new(locale).has(&id), "{}: no {id}", locale.id());
        }
    }
}

// N8: Corrections None.

/// Corrections None applies nothing, the manual vignette being off: the tool on renders as
/// no edit. The fine-tunes then take values and keep them, only unavailable.
#[test]
fn n8_corrections_none_renders_as_no_edit() {
    for mut bench in benches() {
        let none = bench.edit(&Edit::default(), Frame);
        let on = ROWS.on_at_defaults(&bench);
        assert!(
            !same_pixels(&none, &bench.render(&on)),
            "it corrects at all"
        );
        let image = bench.image.clone();
        let mut edit = edit_of(&[("corrections", 0.0)], &image);
        assert!(
            same_pixels(&none, &bench.edit(&edit, Frame)),
            "None on {:?}",
            bench.pipe
        );
        edit.set_control(TOOL, "distortion", ControlValue::Number(0.3), &image)
            .unwrap();
        assert!(same_pixels(&none, &bench.edit(&edit, Frame)));
        let mut values = TOOL.defaults(&image);
        values.set("corrections", ControlValue::Choice(0));
        assert!(!TOOL.available("distortion", &values, &image));
    }
}

// N9: not safe to copy.

/// darktable flags the module `IOP_FLAGS_UNSAFE_COPY` and not `_INCLUDE_IN_STYLES`, so Copy
/// Edit leaves the tool out and a new style starts with it unchecked (decision 106); the
/// built-in tools' flags table (`builtin.rs`) holds the same.
#[test]
fn n9_the_tool_is_not_safe_to_copy() {
    let definition = TOOL.definition();
    assert!(!definition.copy_safe);
    assert!(!definition.in_styles);
    let built = TOOLS
        .iter()
        .find(|tool| tool.definition().tool.id == LENS_CORRECTION)
        .expect("built in");
    assert!(!built.definition().copy_safe);
}

// N14: on a layer.

#[test]
fn n14_it_is_never_offered_on_a_layer() {
    assert!(!TOOL.definition().layers);
    assert!(!Lens.manifest().layers);
}
