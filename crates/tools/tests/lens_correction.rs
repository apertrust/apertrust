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

//! Lens Correction's invariants for the embedded method, Only manual vignette and the
//! Lensfun method's rows (`docs/tools/lens-correction.md`,
//! Invariants), one test per row, each named after its row: a switched tool's (decision
//! 32), N0 off, N1 on at darktable's defaults, N3 each control moved and the tool reset,
//! N4 the order, then N5, the method's options, N6, the fine-tunes' conditions, N8,
//! Corrections None, N9, the tool not safe to copy, N14, on a layer, N16, the Lensfun
//! controls and the methods that bind them, N17, Target geometry and Mode, and N18, TCA
//! override on and off and on a monochrome raw. N2, the first
//! step on `xtransIV.raf`, N7, Corrections done, N10, N12 and N15, the lens list and the
//! warning lines (the check that each note has its line is in `check/tests.rs`, the lines'
//! place in `lensfun/tests.rs` and their drawing in the app's frame tests), and N13, Show vignette correction, come with the parts that build them;
//! N11, the fields line, is held in the app's frame tests (`crates/app/src/tests/`). The small raw and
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

use apertrust_engine::edit::{self, Edit, EditError};
use apertrust_engine::pipeline::Pipe;
use apertrust_operations::OPERATIONS;
use apertrust_operations::lens::{self, Lens};
use apertrust_plugin::{
    ExifLens, FujifilmCorrection, ImageContext, ImageDesc, Kernel, LensCorrection, Manifest,
    Operation, ParamValues, PrepareError, Prepared, Schema, Value,
};
use apertrust_tools::Base;
use apertrust_tools::mapping::Map;
use apertrust_tools::processing::lens_correction::{
    LENS_CORRECTION, LensCorrection as Tool, Ungated,
};
use apertrust_tools::{
    ControlKind, ControlValue, End, FieldOf, ProcessingTool, Row, Separator, Slider, TOOLS, Unit,
    check,
};
use apertrust_ui::{Locale, Translator};

use common::{Bench, exact, same_pixels, small_raw, sweep};
use switched::{Frame, Rows};

/// The operation it drives.
const LENS: &str = "lens";

const TOOL: &Tool = &Tool;

/// The same tool with Lensfun database not gated, which N16 to N18 drive: the tool as the
/// app shows it binds nothing for that method (`n16_the_gated_tool_binds_nothing...`).
const UNGATED: &Ungated = &Ungated;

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
        let default = TOOL
            .defaults(&image, &Base::new(OPERATIONS, &image))
            .get("corrections")
            .unwrap()
            .clone();
        on.set_control(
            TOOL,
            "corrections",
            default,
            &image,
            &Base::new(OPERATIONS, &image),
        )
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

/// A colour raw's context whose camera's EXIF is `maker`, `model` and `lens`, at `focal` mm
/// and f/`aperture`, its crop factor `crop`, carrying no corrections.
fn shot_with(
    (maker, model, lens): (&str, &str, &str),
    focal: f32,
    aperture: f32,
    crop: f32,
) -> ImageContext {
    let mut image = common::photo();
    let camera = image.camera.as_mut().unwrap();
    camera.exif_lens = ExifLens {
        maker: maker.into(),
        model: model.into(),
        lens: lens.into(),
        aperture,
        focus_distance: 0.0,
    };
    camera.focal_length = focal;
    camera.crop_factor = crop;
    image
}

/// The RX100 III, whose fixed lens lensfun's database lists under an empty name: its crop
/// factor there 2.73 where the EXIF's is 2.7, and an automatic scale other than 1.
fn rx100_iii() -> ImageContext {
    shot_with(("Sony", "DSC-RX100M3", ""), 8.8, 5.6, 2.7)
}

/// The 40D with Canon's 8-15mm fisheye at 15 mm, whose type, equisolid, the database gives
/// as the target geometry.
fn fisheye_40d() -> ImageContext {
    shot_with(
        ("Canon", "Canon EOS 40D", "Canon EF 8-15mm f/4L Fisheye USM"),
        15.0,
        8.0,
        1.6,
    )
}

/// The tool's defaults for `image` are its operation's in the `Base` the session builds:
/// the camera's and the lens's names, the crop factor and the scale as they are, the
/// target geometry by its option's place after "unknown" (decision 173).
fn assert_the_defaults_are_the_operation_s(name: &str, image: &ImageContext) {
    let base = Base::new(OPERATIONS, image);
    let defaults = UNGATED.defaults(image, &base);
    let own = base.params(LENS).expect("lens is an operation");
    for (control, param) in [("camera_model", "camera"), ("lens_model", "lens")] {
        let name_of = ControlValue::Text(own.text(param).to_owned());
        assert_eq!(defaults.get(control), Some(&name_of), "{name}: {control}");
    }
    for (control, param) in [("crop_factor", "crop"), ("scale", "scale")] {
        assert_eq!(
            defaults.number(control),
            own.float(param),
            "{name}: {control}"
        );
    }
    let target = defaults.choice("target_geometry") + 1;
    assert_eq!(target, own.choice("target_geom"), "{name}: target geometry");
}

/// On a photo whose camera and lens lensfun's database lists, the tool's defaults are the
/// operation's, the database's crop factor, the fixed lens's empty name, the lens's type and
/// the automatic scale among them, so the tool without the gate, on at its defaults, binds
/// the operation's defaults exactly (decision 173).
#[test]
fn n1_on_a_photo_the_database_lists_binds_the_operation_s_defaults() {
    // What the database gives that the EXIF does not.
    let rx100 = lens::defaults(&rx100_iii());
    assert_eq!(rx100.float("crop"), 2.73);
    assert_ne!(rx100.float("scale"), 1.0);
    let geometry = lens::defaults(&fisheye_40d()).choice("target_geom");
    assert_eq!(lens::TARGET_GEOMS[geometry as usize], "equisolid");
    for (name, image) in [("RX100 III", rx100_iii()), ("40D fisheye", fisheye_40d())] {
        let problems = check::switched_defaults(UNGATED, OPERATIONS, &image);
        assert!(problems.is_empty(), "{name}: {problems:?}");
        assert_the_defaults_are_the_operation_s(name, &image);
    }
}

/// `lens` where lensfun's database is unavailable: its Lensfun fields those
/// `reload_defaults` gives without one, the EXIF's, scale 1 and rectilinear.
struct NoDatabase;

impl Operation for NoDatabase {
    fn manifest(&self) -> &'static Manifest {
        Lens.manifest()
    }

    fn schema(&self) -> &'static Schema {
        Lens.schema()
    }

    fn kernel(&self) -> &'static Kernel {
        Lens.kernel()
    }

    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let mut values = Lens.defaults(image);
        let exif = lens::lensfun::defaults::reload_defaults(None, image);
        values.set("scale", Value::Float(exif.scale));
        values.set("crop", Value::Float(exif.crop));
        values.set("target_geom", Value::Choice(exif.target_geom));
        values.set("camera", Value::Text(exif.camera));
        values.set("lens", Value::Text(exif.lens));
        values
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        Lens.prepare(params, image, input)
    }
}

/// Without lensfun's database the operation's defaults are the EXIF's, and so are the
/// tool's: on at them it still binds the operation's defaults, scale 1 and Rectilinear, the
/// crop factor the EXIF's.
#[test]
fn n1_without_the_database_binds_the_operation_s_defaults() {
    let operations: Vec<&dyn Operation> = (OPERATIONS.iter())
        .map(|&operation| match operation.manifest().id {
            LENS => &NoDatabase,
            _ => operation,
        })
        .collect();
    for (name, image) in [
        ("RX100 III", rx100_iii()),
        ("40D fisheye", fisheye_40d()),
        ("no corrections", common::photo()),
    ] {
        let problems = check::switched_defaults(UNGATED, &operations, &image);
        assert!(problems.is_empty(), "{name}: {problems:?}");
        let defaults = UNGATED.defaults(&image, &Base::new(&operations, &image));
        assert_eq!(defaults.number("scale"), 1.0, "{name}");
        assert_eq!(defaults.choice("target_geometry"), 0, "{name}");
        let crop = image.camera.as_ref().unwrap().crop_factor;
        assert_eq!(defaults.number("crop_factor"), crop, "{name}");
    }
}

/// Every corpus raw: the tool's defaults are the operation's, and on at them it binds the
/// operation's defaults exactly.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn n1_on_the_corpus_binds_the_operation_s_defaults() {
    corpus::each_corpus_raw(|name, image, _| {
        let problems = check::switched_defaults(UNGATED, OPERATIONS, &image);
        assert!(problems.is_empty(), "{name}: {problems:?}");
        assert_the_defaults_are_the_operation_s(name, &image);
    });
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
        edit.set_control(TOOL, control, value, image, &Base::new(OPERATIONS, image))
            .unwrap();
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
        .set_control(
            TOOL,
            "method",
            embedded.clone(),
            &with,
            &Base::new(OPERATIONS, &with),
        )
        .unwrap();
    let mut edit = Edit::default();
    let error = edit
        .set_control(
            TOOL,
            "method",
            embedded,
            &without,
            &Base::new(OPERATIONS, &without),
        )
        .unwrap_err();
    assert!(matches!(error, EditError::NotListed { .. }), "{error:?}");
    for image in [&with, &without] {
        let error = edit
            .set_control(
                TOOL,
                "method",
                lensfun.clone(),
                image,
                &Base::new(OPERATIONS, image),
            )
            .unwrap_err();
        assert!(matches!(error, EditError::Control { .. }), "{error:?}");
        edit.set_control(
            TOOL,
            "method",
            ControlValue::Choice(2),
            image,
            &Base::new(OPERATIONS, image),
        )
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
    for reason in ["not_recorded", "method_not_applied", "monochrome"] {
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
        edit.set_control(
            TOOL,
            "distortion",
            ControlValue::Number(0.3),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
        assert!(same_pixels(&none, &bench.edit(&edit, Frame)));
        let mut values = TOOL.defaults(&image, &Base::new(OPERATIONS, &image));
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

/// Paste Settings carries the tool's kept values alone, its values off its defaults on the
/// photo it is copied from. Scale at that photo's automatic scale, as its end writes it, is
/// its default there and goes nowhere, so the photo it is pasted onto, of another lens,
/// renders its own automatic scale, beside the values that do go (decision 173).
#[test]
fn n9_a_pasted_tool_gives_the_photo_its_own_automatic_scale() {
    let from = rx100_iii();
    let onto = fisheye_40d();
    let automatic = |image: &ImageContext| lens::defaults(image).float("scale");
    assert_ne!(automatic(&from), automatic(&onto), "two automatic scales");
    let mut edit = lensfun_edit("scale", automatic(&from), &from);
    edit.set_control(
        UNGATED,
        "tca_override",
        ControlValue::Bool(true),
        &from,
        &Base::new(OPERATIONS, &from),
    )
    .unwrap();
    let held = edit.tool(LENS_CORRECTION).expect("the tool holds values");
    let copied = held.off_defaults(&UNGATED.defaults(&from, &Base::new(OPERATIONS, &from)));
    let mut pasted = Edit::default();
    pasted
        .set_tool(UNGATED, &copied, &onto, &Base::new(OPERATIONS, &onto))
        .unwrap();
    let params = bound_ungated(&pasted, &onto).expect("the tool is on");
    assert_eq!(params.get("tca_override"), Some(Value::Bool(true)));
    let scale = params
        .get("scale")
        .unwrap_or(Value::Float(automatic(&onto)));
    assert_eq!(scale, Value::Float(automatic(&onto)));
}

// N16: the Lensfun method's controls.

/// The parameters of `lens` that `edit` binds on `image` through the tool with Lensfun
/// database not gated, `None` where it plans none.
fn bound_ungated(edit: &Edit, image: &ImageContext) -> Option<ParamValues> {
    let tools: [&dyn ProcessingTool; 1] = [UNGATED];
    edit::instances(edit, OPERATIONS, &tools, image)
        .all()
        .unwrap()
        .into_iter()
        .find(|instance| instance.operation.manifest().id == LENS)
        .map(|instance| instance.params)
}

/// Each control of the Lensfun method moved from its default, with the parameter of `lens`
/// it binds and the value it binds: Target geometry by its option's place in the
/// operation's choices, "unknown" being the first.
const LENSFUN_MOVES: [(&str, f32, &str, Value); 12] = [
    ("camera_model", 0.0, "camera", Value::Float(0.0)),
    ("lens_model", 0.0, "lens", Value::Float(0.0)),
    ("crop_factor", 1.6, "crop", Value::Float(1.6)),
    ("focal_length", 35.0, "focal", Value::Float(35.0)),
    ("aperture", 2.8, "aperture", Value::Float(2.8)),
    ("distance", 3.0, "distance", Value::Float(3.0)),
    ("target_geometry", 1.0, "target_geom", Value::Choice(2)),
    ("scale", 0.8, "scale", Value::Float(0.8)),
    ("mode", 1.0, "inverse", Value::Choice(1)),
    ("tca_override", 1.0, "tca_override", Value::Bool(true)),
    ("tca_red", 1.002, "tca_r", Value::Float(1.002)),
    ("tca_blue", 0.998, "tca_b", Value::Float(0.998)),
];

/// An edit that moves the Lensfun control `control` by `value`: a name by the text its
/// parameter takes, a number as itself, a choice by its option's index, a flag by whether
/// it is nonzero.
fn lensfun_edit(control: &'static str, value: f32, image: &ImageContext) -> Edit {
    let value = match control {
        "camera_model" => ControlValue::Text("Apertrust Camera".into()),
        "lens_model" => ControlValue::Text("Apertrust 50mm".into()),
        "target_geometry" | "mode" => ControlValue::Choice(value as u32),
        "tca_override" => ControlValue::Bool(value != 0.0),
        _ => ControlValue::Number(value),
    };
    let mut edit = Edit::default();
    edit.set_control(
        UNGATED,
        control,
        value,
        image,
        &Base::new(OPERATIONS, image),
    )
    .unwrap();
    edit
}

/// The value `lens` takes for the Lensfun control `control`, as the table gives it with
/// the names its text.
fn lensfun_value(control: &str, value: &Value) -> Value {
    match control {
        "camera_model" => Value::Text("Apertrust Camera".into()),
        "lens_model" => Value::Text("Apertrust 50mm".into()),
        _ => value.clone(),
    }
}

/// On a raw that carries no corrections, whose method is Lensfun database, each control
/// of the method off its default binds its parameter of `lens` as it is, beside the
/// method; under Only manual vignette, and under Embedded metadata on a raw that carries
/// corrections, none of them binds, whatever it holds.
#[test]
fn n16_the_lensfun_controls_bind_under_the_lensfun_method_and_no_other() {
    let image = common::photo();
    let corrected = corrected(common::photo());
    for (control, value, param, bound_as) in LENSFUN_MOVES {
        let bound_as = lensfun_value(control, &bound_as);
        let edit = lensfun_edit(control, value, &image);
        let params = bound_ungated(&edit, &image).expect("the tool is on");
        assert_eq!(params.choice("method"), lens::LENSFUN, "{control}");
        assert_eq!(params.get(param), Some(bound_as.clone()), "{control}");
        assert_eq!(params.iter().count(), 2, "{control}: {params:?}");
        // The controls hold their values under another method and bind none of them.
        for (photo, method) in [
            (&image, lens::ONLY_VIGNETTE),
            (&corrected, lens::EMBEDDED_METADATA),
        ] {
            let mut edit = lensfun_edit(control, value, photo);
            edit.set_control(
                UNGATED,
                "method",
                ControlValue::Choice(method),
                photo,
                &Base::new(OPERATIONS, photo),
            )
            .unwrap();
            let params = bound_ungated(&edit, photo).expect("the tool is on");
            assert_eq!(params.choice("method"), method, "{control}");
            assert_eq!(params.get(param), None, "{control} under method {method}");
        }
    }
}

/// While Lensfun database is gated, the tool as the app shows it binds nothing for it: an
/// edit holding the method and every Lensfun control plans no `lens`, so the photo renders
/// without a correction the person can neither see nor change. The pull request that lifts
/// the gate deletes this test.
#[test]
fn n16_the_gated_tool_binds_nothing_for_lensfun_database() {
    let image = common::photo();
    for (control, value, _, _) in LENSFUN_MOVES {
        let mut edit = Edit::default();
        let moved = lensfun_edit(control, value, &image);
        for (id, held) in moved
            .tool(LENS_CORRECTION)
            .cloned()
            .unwrap_or_default()
            .values()
        {
            edit.set_control(
                TOOL,
                id,
                held.clone(),
                &image,
                &Base::new(OPERATIONS, &image),
            )
            .unwrap();
        }
        assert!(edit.is_on(TOOL), "{control}");
        assert_eq!(switched::bound(&edit, LENS, &image), None, "{control}");
    }
}

/// Each Lensfun control moved while the tool is off binds nothing: an edit holding them
/// plans no `lens`, and on again the values are as they were (decision 32).
#[test]
fn n16_the_tool_off_binds_no_lensfun_control() {
    let image = common::photo();
    for (control, value, param, _) in LENSFUN_MOVES {
        let mut edit = lensfun_edit(control, value, &image);
        assert!(edit.is_on(UNGATED), "{control}");
        edit.enable(UNGATED, false).unwrap();
        assert!(!edit.is_on(UNGATED), "{control}");
        assert_eq!(bound_ungated(&edit, &image), None, "{control}");
        edit.enable(UNGATED, true).unwrap();
        let params = bound_ungated(&edit, &image).expect("on again");
        assert!(params.get(param).is_some(), "{control} kept while off");
    }
    for edit in switched::off(UNGATED) {
        assert_eq!(bound_ungated(&edit, &image), None);
    }
}

/// The camera's crop factor has no row, only a camera chosen writes it, and is kept, never
/// offered one: the definition lists it and the tool binds it all the same, so a script or
/// an edit that holds it is applied. Focal length, Aperture and Distance are no longer kept:
/// they have the fields line.
#[test]
fn n16_the_crop_factor_has_no_row_and_is_kept_and_still_binds() {
    let definition = UNGATED.definition();
    assert_eq!(definition.kept, ["crop_factor"]);
    assert!(
        definition
            .rows()
            .all(|row| !row.controls().contains(&"crop_factor")),
        "the crop factor has a row"
    );
    assert!(
        definition
            .mapping
            .iter()
            .any(|row| row.control == "crop_factor")
    );
    for control in ["focal_length", "aperture", "distance"] {
        assert!(!definition.kept.contains(&control), "{control}");
    }
}

/// The focal length, the aperture and the distance are one line of three fields, after the
/// lens list rows and before Target geometry, as darktable packs its three comboboxes: the
/// labels at rest their units, "mm", "f/" before the number and "m", each field one of the
/// tool's number controls, kept by no one and bound to its parameter of `lens`.
#[test]
fn n16_the_focal_length_the_aperture_and_the_distance_are_one_line_of_fields() {
    let definition = UNGATED.definition();
    let lines: Vec<_> = definition
        .rows()
        .filter_map(|row| match row {
            Row::Fields(fields) => Some(fields),
            _ => None,
        })
        .collect();
    let [line] = lines[..] else {
        panic!("one line of fields, found {}", lines.len());
    };
    assert!(!line.labelled, "its fields' units are its labels");
    assert_eq!(line.controls, ["focal_length", "aperture", "distance"]);
    let fields: Vec<_> = line
        .fields
        .iter()
        .map(|field| (field.of.control(), field.before, field.unit))
        .collect();
    assert_eq!(
        fields,
        [
            (Some("focal_length"), None, Some(Unit::Millimetres)),
            (Some("aperture"), Some(Separator::FNumber), None),
            (Some("distance"), None, Some(Unit::Metres)),
        ]
    );
    assert_eq!(Separator::FNumber.text(), "f/");
    // Only the focal length and the aperture can be unknown, 0 where the photo records none.
    let unknown: Vec<_> = (line.fields.iter())
        .map(|field| match field.of {
            FieldOf::Control { unknown, .. } => unknown,
            _ => panic!("a field of a control"),
        })
        .collect();
    assert_eq!(unknown, [true, true, false]);
    let shown: Vec<_> = definition
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    let at = |id: &str| shown.iter().position(|shown| *shown == id).unwrap();
    assert!(at("lens_model") + 1 == at("focal_length"));
    assert!(at("distance") + 1 == at("target_geometry"));
    for control in line.controls {
        assert!(
            definition
                .mapping
                .iter()
                .any(|row| row.control == *control && matches!(row.map, Map::Same)),
            "{control}"
        );
    }
}

/// The camera and the lens are each shown by a lens list row, in darktable's order before
/// Target geometry, and so are not kept: a control is kept or has a row, never both.
#[test]
fn n16_the_camera_and_the_lens_each_have_a_lens_list_row() {
    let definition = UNGATED.definition();
    let rows: Vec<_> = definition
        .rows()
        .filter_map(|row| match row {
            Row::LensList {
                control,
                not_found,
                not_detected,
            } => Some((*control, *not_found, *not_detected)),
            _ => None,
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("camera_model", "camera_not_found", "camera_not_detected"),
            ("lens_model", "lens_not_found", "lens_not_detected"),
        ]
    );
    let shown: Vec<_> = definition
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    let at = |id: &str| shown.iter().position(|shown| *shown == id).unwrap();
    assert!(at("camera_model") < at("lens_model") && at("lens_model") < at("target_geometry"));
    for (control, ..) in rows {
        assert!(!definition.kept.contains(&control), "{control}");
        assert!(definition.mapping.iter().any(|row| row.control == control));
    }
}

/// The three fields' lists are cut to the lens the operation finds: each field's list reads
/// the operation's range of that lens, the session is told to compute them while the
/// Lensfun method shows the line, and the tool lists darktable's values from what `lens`
/// gives for a photo's lens, a zoom's range, and for a photo whose lens is not found, none.
#[test]
fn n16_the_fields_lists_are_cut_to_the_lens_the_operation_finds() {
    let definition = UNGATED.definition();
    let reads: Vec<_> = definition
        .rows()
        .filter_map(|row| match row {
            Row::Fields(fields) => Some(fields),
            _ => None,
        })
        .flat_map(|line| line.fields)
        .map(|field| {
            let list = field.of.list().expect("a list on each field");
            let ids: Vec<_> = list.reads.iter().map(|read| read.id).collect();
            assert!(list.reads.iter().all(|read| read.operation == LENS));
            ids
        })
        .collect();
    assert_eq!(
        reads,
        [
            vec![lens::LENSFUN_MIN_FOCAL, lens::LENSFUN_MAX_FOCAL],
            vec![lens::LENSFUN_MIN_APERTURE],
            vec![lens::LENSFUN_MIN_FOCAL],
        ]
    );
    // The values are asked for only while the Lensfun method's rows show.
    let reported = |method: u32| {
        let mut values = definition.defaults();
        values.set("method", ControlValue::Choice(method));
        (definition.computed(&values).into_iter())
            .map(|(computed, shown)| (computed.id, computed.operation, shown))
            .collect::<Vec<_>>()
    };
    for (method, shown) in [(0, false), (1, true), (2, false)] {
        assert_eq!(
            reported(method),
            [
                (lens::LENSFUN_MIN_FOCAL, LENS, shown),
                (lens::LENSFUN_MAX_FOCAL, LENS, shown),
                (lens::LENSFUN_MIN_APERTURE, LENS, shown),
            ],
            "method {method}"
        );
    }
    // The lens the photo's names find, Canon's 8-15mm f/4 fisheye, gives its lists; the
    // operation computes what the lists read from the photo's defaults.
    let image = fisheye_40d();
    let input = ImageDesc::rgba(84, 62);
    let read_from = |params: &ParamValues| -> Vec<(&'static str, Option<f32>)> {
        [
            lens::LENSFUN_MIN_FOCAL,
            lens::LENSFUN_MAX_FOCAL,
            lens::LENSFUN_MIN_APERTURE,
        ]
        .map(|id| (id, Lens.computed(id, params, &image, &input)))
        .to_vec()
    };
    let found = read_from(&lens::defaults(&image));
    let list = |control| UNGATED.field_list(control, &found);
    assert_eq!(list("focal_length"), [8.0, 10.0, 12.0, 14.0, 15.0]);
    assert_eq!(&list("aperture")[..4], [4.0, 4.5, 5.0, 5.6]);
    assert_eq!(list("aperture").last(), Some(&90.0));
    assert_eq!(list("distance").len(), 25);
    assert_eq!(list("target_geometry"), Vec::<f32>::new());
    // A name nothing matches finds no lens, and so lists nothing.
    let mut unknown = lens::defaults(&image);
    unknown.set("lens", Value::Text("No such lens 1234mm".to_owned()));
    let none = read_from(&unknown);
    assert!(none.iter().all(|(_, value)| value.is_none()), "{none:?}");
    for control in ["focal_length", "aperture", "distance"] {
        assert!(UNGATED.field_list(control, &none).is_empty(), "{control}");
    }
}

/// Scale's automatic scale is a compute whose read is `lensfun_autoscale` of `lens`: the
/// operation gives a number for it, the tool writes it to Scale within its range, and a
/// value the operation does not give writes nothing.
#[test]
fn n16_the_automatic_scale_reads_the_operation_s_automatic_scale() {
    let image = common::photo();
    let (compute, read) = UNGATED
        .definition()
        .rows()
        .find_map(|row| match row {
            Row::Slider(Slider {
                control: "scale",
                end: Some(End::Compute(compute)),
                ..
            }) => Some((compute, compute.computed)),
            _ => None,
        })
        .expect("Scale has a compute end");
    assert_eq!(read.len(), 1);
    assert_eq!(
        (read[0].id, read[0].operation),
        (lens::LENSFUN_AUTOSCALE, LENS)
    );
    let mut values = UNGATED.defaults(&image, &Base::new(OPERATIONS, &image));
    values.set("method", ControlValue::Choice(1));
    let params = lens::defaults(&image);
    let scale = Lens
        .computed(read[0].id, &params, &image, &ImageDesc::rgba(84, 62))
        .expect("the operation computes the automatic scale");
    assert!(scale.is_finite() && scale > 0.0, "{scale}");
    let writes = UNGATED
        .apply(compute.id, &[], &[(read[0].id, scale)], &values, &image)
        .expect("a write");
    let ControlValue::Number(written) = writes.get("scale").unwrap().clone() else {
        panic!("Scale is a number");
    };
    assert_eq!(written, scale.clamp(0.1, 2.0));
    assert!(
        UNGATED
            .apply(compute.id, &[], &[], &values, &image)
            .is_none()
    );
}

/// Scale set by hand to 1 where the photo's automatic scale is not, and Rectilinear chosen
/// on a fisheye, are the person's values: the tool's defaults are the operation's, so each
/// is kept and bound, never left to the operation's automatic scale or the lens's own
/// projection (decision 173).
#[test]
fn n16_a_value_set_by_hand_to_the_exif_s_is_kept_and_bound() {
    let rx100 = rx100_iii();
    let params = bound_ungated(&lensfun_edit("scale", 1.0, &rx100), &rx100).expect("on");
    assert_eq!(params.get("scale"), Some(Value::Float(1.0)));
    let fisheye = fisheye_40d();
    let edit = lensfun_edit("target_geometry", 0.0, &fisheye);
    let params = bound_ungated(&edit, &fisheye).expect("on");
    assert_eq!(
        params.get("target_geom"),
        Some(Value::Choice(lens::RECTILINEAR))
    );
}

/// On each photo of the tests, the tool's defaults for the Lensfun controls are the
/// operation's in the session's `Base` (decision 173).
#[test]
fn n16_the_lensfun_controls_default_to_the_operation_s_defaults() {
    let mut monochrome = common::photo();
    monochrome.camera.as_mut().unwrap().cfa = None;
    for (name, image) in [
        ("RX100 III", rx100_iii()),
        ("40D fisheye", fisheye_40d()),
        ("no corrections", common::photo()),
        ("corrections", corrected(common::photo())),
        ("monochrome", monochrome),
        ("not a raw", ImageContext::full(8, 8)),
    ] {
        assert_the_defaults_are_the_operation_s(name, &image);
    }
}

// N17: Target geometry and Mode.

/// Each Target geometry option binds the place of its operation's choice, and Mode's two
/// options theirs, correct and distort; the operation accepts every one on a photo.
#[test]
fn n17_target_geometry_and_mode_bind_the_operation_s_choices() {
    let image = common::photo();
    let options = UNGATED.definition().control("target_geometry").unwrap();
    let ControlKind::Choice { options, .. } = options.kind else {
        panic!("Target geometry is a choice");
    };
    assert_eq!(options.len() + 1, lens::TARGET_GEOMS.len());
    for (index, option) in options.iter().enumerate() {
        let edit = lensfun_edit("target_geometry", index as f32, &image);
        let params = bound_ungated(&edit, &image).unwrap();
        // The default option, rectilinear, is the photo's own: not written.
        let place = if index == 0 {
            None
        } else {
            Some(Value::Choice(index as u32 + 1))
        };
        assert_eq!(params.get("target_geom"), place, "{option}");
        let resolved = Lens
            .schema()
            .resolve_over(&lens::defaults(&image), &params)
            .unwrap();
        assert!(
            lens::prepare(&resolved, &image, &ImageDesc::rgba(84, 62)).is_ok(),
            "{option}"
        );
    }
    for (index, mode) in lens::MODES.iter().enumerate() {
        let edit = lensfun_edit("mode", index as f32, &image);
        let params = bound_ungated(&edit, &image).unwrap();
        let expected = if index == 0 {
            None
        } else {
            Some(Value::Choice(lens::DISTORT))
        };
        assert_eq!(params.get("inverse"), expected, "{mode}");
        let resolved = Lens
            .schema()
            .resolve_over(&lens::defaults(&image), &params)
            .unwrap();
        assert!(
            lens::prepare(&resolved, &image, &ImageDesc::rgba(84, 62)).is_ok(),
            "{mode}"
        );
    }
}

// N18: TCA override.

/// TCA override on binds the flag and its two sliders their values, off it keeps the
/// sliders' values while the operation ignores them; on a monochrome raw the three are
/// disabled with the reason `monochrome`, on a colour one they are live.
#[test]
fn n18_tca_override_binds_on_and_off_and_is_disabled_on_a_monochrome_raw() {
    let colour = common::photo();
    let mut monochrome = common::photo();
    monochrome.camera.as_mut().unwrap().cfa = None;
    let mut on = Edit::default();
    for (control, value) in [
        ("tca_override", ControlValue::Bool(true)),
        ("tca_red", ControlValue::Number(1.004)),
        ("tca_blue", ControlValue::Number(0.996)),
    ] {
        on.set_control(
            UNGATED,
            control,
            value,
            &colour,
            &Base::new(OPERATIONS, &colour),
        )
        .unwrap();
    }
    let params = bound_ungated(&on, &colour).unwrap();
    assert_eq!(params.get("tca_override"), Some(Value::Bool(true)));
    assert_eq!(params.get("tca_r"), Some(Value::Float(1.004)));
    assert_eq!(params.get("tca_b"), Some(Value::Float(0.996)));
    on.set_control(
        UNGATED,
        "tca_override",
        ControlValue::Bool(false),
        &colour,
        &Base::new(OPERATIONS, &colour),
    )
    .unwrap();
    let params = bound_ungated(&on, &colour).unwrap();
    assert_eq!(params.get("tca_override"), None);
    assert_eq!(params.get("tca_r"), Some(Value::Float(1.004)));
    for (image, live) in [(&colour, true), (&monochrome, false)] {
        let mut values = UNGATED.defaults(image, &Base::new(OPERATIONS, image));
        values.set("tca_override", ControlValue::Bool(true));
        for control in ["tca_override", "tca_red", "tca_blue"] {
            assert_eq!(
                UNGATED.available(control, &values, image),
                live,
                "{control}"
            );
            assert_eq!(
                UNGATED.unavailable(control, &values, image),
                (!live).then_some("monochrome"),
                "{control}"
            );
        }
        // Scale, Target geometry and Mode stay live on both.
        for control in ["target_geometry", "scale", "mode"] {
            assert!(UNGATED.available(control, &values, image), "{control}");
        }
    }
}

// N14: on a layer.

#[test]
fn n14_it_is_never_offered_on_a_layer() {
    assert!(!TOOL.definition().layers);
    assert!(!Lens.manifest().layers);
}
