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

//! Rotate and Perspective's invariants (`docs/tools/rotate-and-perspective.md`,
//! Invariants), one test per row, each named after its row: a switched tool's (decision
//! 32), J0 off, J1 the first step, J2 moved and reset, J3 the order, J6 on at darktable's
//! defaults; then J7, the margins the follow writes store, J9, the lens model's rows, and
//! J13, Lens dependence fixed. J4, the darktable match, is the golden cases' and the
//! operation's (`crates/op/ashift`); J5, on a layer, is the definition's (`layers`); J10,
//! the lens shifts' labels, is the session's (`crates/engine/src/session/tests/values.rs`)
//! and the panel's (`crates/app/src/tool_panel/processing/tests.rs`); J8, the uncropped
//! view, is the session's (`crates/engine/src/session/tests/photo_mode.rs`) and the
//! operation's, its app part with Freehand rotation; J11, Freehand rotation, and J12, insane data, come
//! with their sub-issues and the operation's tests. The small raw and the synthetic sweep
//! run on CI's software GPUs, J3's margins, J6, J7, J9 and J13 on the CPU. The raw.pixls.us
//! corpus runs locally, with `APERTRUST_RAW_CORPUS` naming it:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test rotate_and_perspective -- --ignored --nocapture
//! ```

#[expect(
    dead_code,
    reason = "Rotate and perspective's rows read neither the ramps nor a luminance"
)]
mod common;
mod corpus;
#[expect(
    dead_code,
    reason = "its rows use switched::Rows' off, moved and order rows alone"
)]
mod switched;

use apertrust_color::perspective::{Correction, Fit, crop};
use apertrust_engine::edit::{self, Edit, EditError, FellBack};
use apertrust_engine::pipeline::Pipe;
use apertrust_operations::OPERATIONS;
use apertrust_plugin::{ImageContext, Operation, Value};
use apertrust_tools::Base;
use apertrust_tools::processing::rotate_and_perspective::{
    MARGINS, ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
};
use apertrust_tools::{ControlValue, ProcessingTool, Row, TOOLS};

use common::{Bench, exact, small_raw, sweep};
use switched::{Frame, Rows};

/// The operation it drives.
const ASHIFT: &str = "ashift";

const TOOL: &RotateAndPerspective = &RotateAndPerspective;

const ROWS: Rows = Rows {
    tool: TOOL,
    letter: "J",
};

/// A colour raw's context of 6000 × 4000, as a 24 MP raw develops.
fn photo() -> ImageContext {
    let mut image = common::photo();
    image.width = 6000;
    image.height = 4000;
    image.region = [0, 0, 6000, 4000];
    image
}

/// `control` set to `value` with its follow writes, as the session sets one: the controls
/// they set to their fallback, each a notice.
fn set_following(
    edit: &mut Edit,
    control: &str,
    value: ControlValue,
    image: &ImageContext,
) -> FellBack {
    let before = edit.clone();
    edit.set_control(TOOL, control, value, image, &Base::new(OPERATIONS, image))
        .unwrap();
    edit.follow(
        &before,
        TOOL,
        edit::written(TOOL, control),
        image,
        &Base::new(OPERATIONS, image),
    )
    .unwrap()
}

/// `control` reset with its follow writes, as the session resets one.
fn reset_following(edit: &mut Edit, control: &str, image: &ImageContext) {
    let before = edit.clone();
    edit.reset_control(TOOL, control).unwrap();
    edit.follow(
        &before,
        TOOL,
        edit::written(TOOL, control),
        image,
        &Base::new(OPERATIONS, image),
    )
    .unwrap();
}

/// The margins the edit stores, the defaults where it holds none.
fn stored(edit: &Edit) -> [f32; 4] {
    let values = edit.tool(ROTATE_AND_PERSPECTIVE);
    MARGINS.map(|id| {
        values.and_then(|values| values.number(id)).unwrap_or(
            if id == "left_edge" || id == "top_edge" {
                0.0
            } else {
                1.0
            },
        )
    })
}

/// The generic model's correction for a rotation shown, darktable's negated, and the
/// lens shifts.
fn generic(rotation: f32, lensshift_v: f32, lensshift_h: f32) -> Correction<f32> {
    Correction {
        rotation: -rotation,
        lensshift_v,
        lensshift_h,
        shear: 0.0,
        f_length_kb: 28.0,
        orthocorr: 0.0,
        aspect: 1.0,
    }
}

const fn number(value: f32) -> ControlValue {
    ControlValue::Number(value)
}

// J0: off.

#[test]
fn j0_off_renders_as_no_edit() {
    ROWS.off_renders_as_no_edit(sweep(-0.67));
}

#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn j0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

// J1: the first step, which keeps `ashift` out of the plan.

/// The tool on at darktable's defaults, its margins refitted by a control moved and put
/// back, as a person's first drag that returns does: the crop fit keeps them full within
/// 1e-4, darktable's `_isneutral`, so `ashift` is not planned and the frame is no edit's,
/// on the small raw through the export and the viewport.
#[test]
fn j1_on_at_its_defaults_ashift_stays_out_of_the_plan() {
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let (mosaic, image) = small_raw(-0.67);
        let mut bench = Bench::mosaic(&mosaic, image.clone(), pipe);
        let none = bench.edit(&Edit::default(), Frame);
        let mut edit = Edit::default();
        set_following(&mut edit, "rotation", number(3.0), &image);
        set_following(&mut edit, "rotation", number(0.0), &image);
        assert!(edit.is_on(TOOL));
        for (margin, full) in stored(&edit).into_iter().zip([0.0, 1.0, 0.0, 1.0]) {
            assert!((margin - full).abs() < 1e-4, "{:?}", stored(&edit));
        }
        // The same operations and keys as no edit: `ashift` is not planned.
        assert!(exact(&none, &bench.edit(&edit, Frame)), "J1 on {pipe:?}");
    }
}

// J2: each control moved, then reset.

/// Rotation −1.14° and 0°, a write at its default; each lens shift; the shear; the
/// specific model at 100 mm with an aspect of 1.2; margins of test `ashift-crop`'s.
const MOVES: [&[(&str, f32)]; 6] = [
    &[("rotation", -1.14), ("rotation", 0.0), ("rotation", -1.14)],
    &[("lens_shift_vertical", 0.087)],
    &[("lens_shift_horizontal", -0.111)],
    &[("shear", 0.06)],
    &[
        ("lens_model", 1.0),
        ("focal_length", 100.0),
        ("aspect_adjust", 1.2),
        ("lens_shift_vertical", 0.3),
    ],
    &[
        ("left_edge", 0.05),
        ("right_edge", 0.93),
        ("top_edge", 0.04),
        ("bottom_edge", 0.97),
    ],
];

#[test]
fn j2_a_control_moved_and_reset_renders_as_on_and_the_tool_reset_as_no_edit() {
    ROWS.moved_and_reset(&MOVES, sweep(-0.67));
}

#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn j2_and_j3_on_the_90d() {
    ROWS.moved_and_order_on_the_corpus(&MOVES, &PAIRS);
}

// J3: the order controls were set in.

const PAIRS: [[(&str, f32); 2]; 2] = [
    [("rotation", -2.0), ("lens_shift_vertical", 0.3)],
    [("shear", 0.1), ("automatic_cropping", 2.0)],
];

#[test]
fn j3_controls_render_the_same_whichever_came_first() {
    ROWS.order(&PAIRS, sweep(-0.67));
}

/// The margins the follow writes store come out bit for bit the same whichever control
/// was set first.
#[test]
fn j3_the_margins_are_the_same_whichever_control_came_first() {
    let image = photo();
    for [first, second] in PAIRS {
        let value = |(control, value): (&str, f32)| match control {
            "automatic_cropping" => ControlValue::Choice(value as u32),
            _ => number(value),
        };
        let mut one = Edit::default();
        set_following(&mut one, first.0, value(first), &image);
        set_following(&mut one, second.0, value(second), &image);
        let mut other = Edit::default();
        set_following(&mut other, second.0, value(second), &image);
        set_following(&mut other, first.0, value(first), &image);
        let bits = |edit: &Edit| stored(edit).map(f32::to_bits);
        assert_eq!(bits(&one), bits(&other), "{first:?} and {second:?}");
    }
}

// J6: on at darktable's defaults.

#[test]
fn j6_on_at_darktable_s_defaults_binds_the_operation_s_defaults() {
    switched::on_at_defaults_holds(TOOL, ASHIFT);
    // A photo that records a focal length and crop factor, and one that records none.
    for (focal_length, crop_factor) in [(24.0, 1.6), (0.0, 0.0)] {
        let mut image = photo();
        if let Some(camera) = &mut image.camera {
            camera.focal_length = focal_length;
            camera.crop_factor = crop_factor;
        }
        assert!(apertrust_tools::check::switched_defaults(TOOL, OPERATIONS, &image).is_empty());
    }
}

// J7: the margins for given controls.

/// The follow writes store the crop fit's margins for the controls and the input's
/// extent, bit for bit: Off full; Largest area and Original format the fit's.
#[test]
fn j7_the_margins_are_the_crop_fit_s() {
    let image = photo();
    let mut edit = Edit::default();
    set_following(&mut edit, "rotation", number(3.0), &image);
    let fit = crop(&generic(3.0, 0.0, 0.0), 1500, 1000, Fit::Largest).unwrap();
    assert_eq!(stored(&edit), [fit.cl, fit.cr, fit.ct, fit.cb]);
    set_following(
        &mut edit,
        "automatic_cropping",
        ControlValue::Choice(2),
        &image,
    );
    let fit = crop(&generic(3.0, 0.0, 0.0), 1500, 1000, Fit::Original).unwrap();
    assert_eq!(stored(&edit), [fit.cl, fit.cr, fit.ct, fit.cb]);
    // Off chosen is no fallback taken: no notice.
    let said = set_following(
        &mut edit,
        "automatic_cropping",
        ControlValue::Choice(0),
        &image,
    );
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(stored(&edit), [0.0, 1.0, 0.0, 1.0]);
    // Both lens shifts at their soft ends.
    let mut edit = Edit::default();
    set_following(&mut edit, "lens_shift_vertical", number(1.0), &image);
    set_following(&mut edit, "lens_shift_horizontal", number(-1.0), &image);
    let fit = crop(&generic(0.0, 1.0, -1.0), 1500, 1000, Fit::Largest).unwrap();
    assert_eq!(stored(&edit), [fit.cl, fit.cr, fit.ct, fit.cb]);
    // A reset is a change with its follow writes: the margins refit for what is left.
    reset_following(&mut edit, "lens_shift_horizontal", &image);
    let fit = crop(&generic(0.0, 1.0, 0.0), 1500, 1000, Fit::Largest).unwrap();
    assert_eq!(stored(&edit), [fit.cl, fit.cr, fit.ct, fit.cb]);
}

/// Settings whose fit fails store full margins and Automatic cropping off, as darktable's
/// `failed:` does, whether the change was another control's or Automatic cropping's own,
/// its declared fallback (decision 126); one change, the edit's, and one notice, as
/// darktable logs "automatic cropping failed" once a fit fails, none after it while
/// Automatic cropping stays off.
#[test]
fn j7_a_failed_fit_stores_full_margins_and_the_crop_mode_off() {
    let image = photo();
    let mut edit = Edit::default();
    let mut said = set_following(&mut edit, "lens_shift_vertical", number(2.0), &image);
    said.extend(set_following(
        &mut edit,
        "lens_shift_horizontal",
        number(2.0),
        &image,
    ));
    said.extend(set_following(&mut edit, "shear", number(0.5), &image));
    let values = edit.tool(ROTATE_AND_PERSPECTIVE).unwrap();
    assert_eq!(values.choice("automatic_cropping"), Some(0));
    assert_eq!(stored(&edit), [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(said, ["automatic_cropping"], "one notice, as the fit fails");
    // Off, the next change fits nothing, so nothing falls back.
    let said = set_following(&mut edit, "rotation", number(1.0), &image);
    assert!(said.is_empty(), "{said:?}");
    // Choosing Largest area again fails again: the choice itself falls back to off, and
    // says so again.
    let said = set_following(
        &mut edit,
        "automatic_cropping",
        ControlValue::Choice(1),
        &image,
    );
    assert_eq!(said, ["automatic_cropping"]);
    assert_eq!(
        edit.tool(ROTATE_AND_PERSPECTIVE)
            .unwrap()
            .choice("automatic_cropping"),
        Some(0)
    );
    assert_eq!(stored(&edit), [0.0, 1.0, 0.0, 1.0]);
}

// J9: the lens model's rows.

/// Focal length, Crop factor and Aspect adjust show for the specific model alone; in the
/// generic model their values leave the parameters `ashift` renders with as they were.
#[test]
fn j9_the_lens_model_s_rows_follow_the_lens_model() {
    let definition = TOOL.definition();
    let specifics = definition.rows().find_map(|row| match row {
        Row::When {
            control: "lens_model",
            is,
            rows,
        } => Some((*is, *rows)),
        _ => None,
    });
    let (is, rows) = specifics.expect("a mode's rows");
    assert_eq!(is, ["specific"]);
    let shown: Vec<&str> = rows.iter().flat_map(|r| r.controls().to_vec()).collect();
    assert_eq!(shown, ["focal_length", "crop_factor", "aspect_adjust"]);
    let image = photo();
    let committed = |edit: &Edit| {
        let params = switched::bound(edit, ASHIFT, &image).unwrap();
        let resolved = apertrust_operations::ashift::Ashift
            .schema()
            .resolve_over(&apertrust_operations::ashift::defaults(&image), &params)
            .unwrap();
        apertrust_operations::ashift::commit(&resolved)
    };
    let mut generic = Edit::default();
    set_following(&mut generic, "rotation", number(2.0), &image);
    let before = committed(&generic);
    for (control, value) in [
        ("focal_length", 200.0),
        ("crop_factor", 2.0),
        ("aspect_adjust", 1.5),
    ] {
        set_following(&mut generic, control, number(value), &image);
    }
    assert_eq!(committed(&generic), before);
}

// J13: Lens dependence.

/// `orthocorr` is fixed at 100 by the tool, which no command sets: `--param` and
/// `Command::Set` are refused, as for every parameter of an operation an unedited photo
/// does not run (`EditError::Optional`), and the tool binds it at 100, never setting it.
#[test]
fn j13_lens_dependence_is_fixed() {
    let mut edit = Edit::default();
    let error = edit
        .set_param(
            OPERATIONS,
            TOOLS,
            (ASHIFT, 0),
            "orthocorr",
            Value::Float(50.0),
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            EditError::Optional {
                operation: "ashift"
            }
        ),
        "{error:?}"
    );
    assert_eq!(TOOL.fixed().len(), 1);
    let mut on = Edit::default();
    set_following(&mut on, "rotation", number(2.0), &photo());
    let params = switched::bound(&on, ASHIFT, &photo()).unwrap();
    assert_eq!(params.get("orthocorr"), None);
}
