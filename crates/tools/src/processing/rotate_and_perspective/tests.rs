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

use apertrust_color::perspective::Correction;
use apertrust_operations::OPERATIONS;
use apertrust_operations::ashift::{self, Ashift};
use apertrust_plugin::{Kind, Operation};

use super::*;
use crate::PhotoModeDef;
use crate::check;
use crate::testing::DarktableSlider;

/// A colour raw's context of `width` × `height`, recording `focal_length` and
/// `crop_factor`.
fn photo(width: u32, height: u32, focal_length: f32, crop_factor: f32) -> ImageContext {
    let mut image = crate::testing::image();
    image.width = width;
    image.height = height;
    image.region = [0, 0, width, height];
    if let Some(camera) = &mut image.camera {
        camera.focal_length = focal_length;
        camera.crop_factor = crop_factor;
    }
    image
}

/// Every control, the tool's defaults on `image` with `set` over them.
fn every(image: &ImageContext, set: &[(&'static str, ControlValue)]) -> Controls {
    let mut values = RotateAndPerspective.defaults(image, &Base::new(OPERATIONS, image));
    for (control, value) in set {
        values.set(control, value.clone());
    }
    values
}

fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&RotateAndPerspective.defaults(&image, &Base::new(OPERATIONS, &image)));
    RotateAndPerspective.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

/// The parameter `control` binds.
fn param_of(control: &str) -> &'static str {
    BOUND
        .iter()
        .find(|(id, _)| *id == control)
        .expect("a bound control")
        .1
}

const fn number(value: f32) -> ControlValue {
    ControlValue::Number(value)
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&RotateAndPerspective], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in [
        crate::testing::image(),
        ImageContext::full(8, 8),
        photo(6000, 4000, 24.0, 1.6),
    ] {
        let problems = check::sweep(&RotateAndPerspective, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// The page in the tool's own order: Rotation, Automatic cropping, the Structure line,
/// then Manual perspective, closed at first, holding the lens shifts, Shear, Lens model
/// and, for the specific model alone, Focal length, Crop factor and Aspect adjust. The
/// margins are in no row.
#[test]
fn its_page_is_in_the_tool_s_own_order() {
    let shown: Vec<&str> = DEFINITION
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    assert_eq!(
        shown,
        [
            "rotation",
            "automatic_cropping",
            "lens_shift_vertical",
            "lens_shift_horizontal",
            "shear",
            "lens_model",
            "focal_length",
            "crop_factor",
            "aspect_adjust",
        ]
    );
    let rows = DEFINITION.tool.tabs[0].rows;
    assert!(matches!(
        rows[2],
        Row::Line {
            start: LineStart::Label("structure"),
            readouts: &[],
            end,
        } if end.len() == 4
    ));
    assert!(matches!(
        rows[3],
        Row::Group(Group {
            id: "manual_perspective",
            kind: GroupKind::Collapsible,
            ..
        })
    ));
    assert!(matches!(
        MANUAL_PERSPECTIVE[4],
        Row::When {
            control: "lens_model",
            is: ["specific"],
            ..
        }
    ));
    // Freehand rotation's button built, the Structure line's items drawn disabled until built;
    // Auto one of the tool's actions.
    let ends: Vec<&End> = DEFINITION.rows().flat_map(Row::end).collect();
    let ids: Vec<&str> = ends.iter().map(|end| end.id()).collect();
    assert_eq!(
        ids,
        [
            "freehand_rotation",
            "vertical",
            "horizontal",
            "rectangle",
            "auto"
        ]
    );
    let unported: Vec<bool> = (ends.iter())
        .map(|end| match end {
            End::Mode(mode) => mode.unported,
            End::Compute(compute) => compute.unported,
            _ => false,
        })
        .collect();
    assert_eq!(unported, [false, true, true, true, true]);
    // Freehand rotation's cursor first, then Straighten's, which comes later, drawn disabled
    // (decisions 104, 124 and 161); both in Geometry, with no key.
    let [freehand, straighten] = DEFINITION.tool.cursors else {
        panic!("two cursors: {:?}", DEFINITION.tool.cursors);
    };
    assert_eq!(
        (freehand.cursor.id, freehand.does, freehand.cursor.group),
        (
            "freehand_rotation",
            CursorDoes::Mode("freehand_rotation"),
            CursorGroup::Geometry
        )
    );
    assert_eq!(
        (
            freehand.cursor.key,
            freehand.cursor.order,
            freehand.unported
        ),
        (None, 200, false)
    );
    assert_eq!(freehand.cursor.icon, "freehand-rotation");
    assert_eq!(
        (
            straighten.cursor.id,
            straighten.cursor.group,
            straighten.unported
        ),
        ("straighten", CursorGroup::Geometry, true)
    );
    assert_eq!(
        (straighten.cursor.key, straighten.cursor.order),
        (None, 300)
    );
    assert_eq!(straighten.cursor.icon, "straighten");
    // It names no photo mode: the automatic straightening is not built.
    assert!(DEFINITION.photo_mode("straighten").is_none());
    assert_eq!(DEFINITION.own_actions(), [("auto", true)]);
    // Freehand rotation's button names its Adjust photo mode, the operation's margins full in the
    // viewport while it is on, taking a drag and a secondary drag (decision 124), the level
    // grid over the photo for as long as it is on (decision 182); the Structure line's have
    // none yet (#526).
    assert_eq!(
        DEFINITION.adjust,
        [AdjustDef {
            id: "freehand_rotation",
            operation: "ashift",
            view: Some(ashift::UNCROPPED),
            gestures: &[Gesture::Area],
            secondary: &[Gesture::Shape],
            guides: None,
            level_grid: true,
            reads: None,
            scroll: false,
        }]
    );
    assert!(matches!(
        DEFINITION.photo_mode("freehand_rotation"),
        Some(PhotoModeDef::Adjust(_))
    ));
    for mode in ["vertical", "horizontal", "rectangle"] {
        assert!(DEFINITION.photo_mode(mode).is_none(), "{mode}");
    }
    for margin in MARGINS {
        assert!(
            DEFINITION
                .rows()
                .all(|row| !row.controls().contains(&margin))
        );
    }
    assert!(!DEFINITION.layers);
    assert!(DEFINITION.switched);
}

/// It owns every parameter of `ashift`, `orthocorr` fixed at its default; each number
/// control is its parameter's range and default, Rotation shown with the factor −1, and
/// its defaults bind the operation's for each photo (J6).
#[test]
fn it_owns_every_parameter_its_ranges_and_defaults_darktable_s() {
    let schema = Ashift.schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned.len(), params.len());
    for param in &params {
        assert!(owned.contains(param), "{param}");
    }
    assert_eq!(
        RotateAndPerspective.fixed(),
        [Owned::new(ASHIFT, "orthocorr")]
    );
    for control in &CONTROLS {
        let ControlKind::Number {
            min, max, default, ..
        } = control.kind
        else {
            continue;
        };
        let Kind::Float {
            min: low,
            max: high,
            default: darktable,
        } = schema.param(param_of(control.id)).unwrap().kind
        else {
            panic!("{} is a float", control.id);
        };
        // Rotation's range is symmetric, so the factor −1 leaves it as it is.
        assert_eq!((min, max), (low, high), "{}", control.id);
        assert_eq!(
            default.abs().to_bits(),
            darktable.to_bits(),
            "{}",
            control.id
        );
    }
    let Kind::Choice { choices, default } = schema.param("mode").unwrap().kind else {
        panic!("mode is a choice");
    };
    assert_eq!((choices, default), (&MODES[..], 0));
    assert!(schema.param("cropmode").is_none());
    for image in [
        crate::testing::image(),
        ImageContext::full(8, 8),
        photo(6000, 4000, 24.0, 1.6),
        photo(6000, 4000, 0.0, 0.0),
        photo(6000, 4000, 5000.0, 2000.0),
    ] {
        assert!(check::switched_defaults(&RotateAndPerspective, OPERATIONS, &image).is_empty());
        let defaults = RotateAndPerspective.defaults(&image, &Base::new(OPERATIONS, &image));
        let theirs = ashift::defaults(&image);
        for control in ["focal_length", "crop_factor"] {
            assert_eq!(
                Some(Value::Float(defaults.number(control))),
                theirs.get(param_of(control)),
                "{control}"
            );
        }
    }
}

/// darktable's sliders (`src/iop/ashift.c`, the params at 271-290 and `gui_init`,
/// 5962-6020), in its parameters' units: `docs/tools/rotate-and-perspective.md`'s slider
/// table.
#[test]
fn its_sliders_are_darktable_s() {
    let darktable = [
        DarktableSlider::new("rotation", (-180.0, 180.0), 2)
            .soft(-10.0, 10.0)
            .shown_as(-1.0, 0.0),
        DarktableSlider::new("lens_shift_vertical", (-2.0, 2.0), 3).soft(-1.0, 1.0),
        DarktableSlider::new("lens_shift_horizontal", (-2.0, 2.0), 3).soft(-1.0, 1.0),
        DarktableSlider::new("shear", (-0.5, 0.5), 3).soft(-0.2, 0.2),
        DarktableSlider::new("focal_length", (1.0, 2000.0), 0)
            .soft(10.0, 1000.0)
            .curve(Curve::Log10),
        DarktableSlider::new("crop_factor", (0.5, 10.0), 2).soft(1.0, 2.0),
        DarktableSlider::new("aspect_adjust", (0.5, 2.0), 2).curve(Curve::Custom {
            set: log2_set,
            get: log2_get,
        }),
    ];
    let differences = crate::testing::slider_differences(
        &RotateAndPerspective,
        &DEFINITION.defaults(),
        &darktable,
    );
    assert!(differences.is_empty(), "{differences:#?}");
    // darktable's log2 curve: 1 at the track's middle, its ends the range's.
    assert_eq!(log2_set(0.5 / 1.5), 0.5);
    for position in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert!((log2_get(log2_set(position)) - position).abs() < 1e-6);
    }
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    let image = crate::testing::image();
    let base = Base::new(OPERATIONS, &image);
    assert!(
        RotateAndPerspective
            .bind(&ToolValues::new(), &image, &base)
            .is_empty()
    );
    let defaults: Vec<(&str, ControlValue)> = RotateAndPerspective
        .defaults(&image, &Base::new(OPERATIONS, &image))
        .iter()
        .map(|(id, value)| (id, value.clone()))
        .collect();
    assert!(bind(&defaults).is_empty());
}

/// Rotation is stored as shown and bound negated, darktable's factor of −1 (decision
/// 30); every other control as it is; Automatic cropping binds nothing.
#[test]
fn the_binding_negates_rotation_and_binds_the_rest_as_they_are() {
    assert_eq!(
        bind(&[("rotation", number(-1.14))]),
        [Setting::new(ASHIFT, "rotation", Value::Float(1.14))]
    );
    assert_eq!(
        bind(&[("rotation", number(3.0))]),
        [Setting::new(ASHIFT, "rotation", Value::Float(-3.0))]
    );
    assert!(bind(&[("automatic_cropping", ControlValue::Choice(2))]).is_empty());
    let settings = bind(&[
        ("lens_shift_vertical", number(0.087)),
        ("lens_shift_horizontal", number(-0.111)),
        ("shear", number(0.06)),
        ("lens_model", ControlValue::Choice(SPECIFIC)),
        ("focal_length", number(100.0)),
        ("crop_factor", number(1.6)),
        ("aspect_adjust", number(1.25)),
        ("left_edge", number(0.05)),
        ("right_edge", number(0.93)),
        ("top_edge", number(0.04)),
        ("bottom_edge", number(0.97)),
    ]);
    assert_eq!(
        settings,
        [
            Setting::new(ASHIFT, "lensshift_v", Value::Float(0.087)),
            Setting::new(ASHIFT, "lensshift_h", Value::Float(-0.111)),
            Setting::new(ASHIFT, "shear", Value::Float(0.06)),
            Setting::new(ASHIFT, "f_length", Value::Float(100.0)),
            Setting::new(ASHIFT, "crop_factor", Value::Float(1.6)),
            Setting::new(ASHIFT, "aspect", Value::Float(1.25)),
            Setting::new(ASHIFT, "mode", Value::Choice(SPECIFIC)),
            Setting::new(ASHIFT, "cl", Value::Float(0.05)),
            Setting::new(ASHIFT, "cr", Value::Float(0.93)),
            Setting::new(ASHIFT, "ct", Value::Float(0.04)),
            Setting::new(ASHIFT, "cb", Value::Float(0.97)),
        ]
    );
}

/// The margins written: each of the four, as the crop fit gives them for the controls.
fn written(writes: &Controls) -> [f32; 4] {
    MARGINS.map(|id| writes.number(id))
}

/// After a change of each control but a margin, the margins the crop fit gives for every
/// control on the input's extent, darktable's `do_crop` after `gui_changed`; after a
/// margin, none, so a script's margin stands.
#[test]
fn every_control_but_a_margin_refits_the_margins() {
    let image = photo(6000, 4000, 24.0, 1.6);
    let values = every(
        &image,
        &[
            ("rotation", number(-2.0)),
            ("lens_shift_vertical", number(0.3)),
        ],
    );
    let correction = Correction {
        rotation: 2.0,
        lensshift_v: 0.3,
        lensshift_h: 0.0,
        shear: 0.0,
        f_length_kb: DEFAULT_F_LENGTH,
        orthocorr: 0.0,
        aspect: 1.0,
    };
    let fit = crop(&correction, 1500, 1000, Fit::Largest).unwrap();
    for control in [
        "rotation",
        "automatic_cropping",
        "lens_shift_vertical",
        "lens_shift_horizontal",
        "shear",
        "lens_model",
        "focal_length",
        "crop_factor",
        "aspect_adjust",
    ] {
        let writes = RotateAndPerspective.follow(control, &values, &image);
        assert_eq!(writes.get("automatic_cropping"), None, "{control}");
        assert_eq!(
            written(&writes),
            [fit.cl, fit.cr, fit.ct, fit.cb],
            "{control}"
        );
    }
    for margin in MARGINS {
        assert!(
            RotateAndPerspective
                .follow(margin, &values, &image)
                .is_empty()
        );
    }
}

/// The crop modes: Off full margins; Largest area and Original format the fit's, the
/// specific model's focal length, lens dependence and aspect read as `commit_params`
/// reads them; the image's own size, whatever the pipe's.
#[test]
fn each_crop_mode_fits_as_darktable_s() {
    let image = photo(6000, 4000, 24.0, 1.6);
    let off = every(
        &image,
        &[
            ("rotation", number(3.0)),
            ("automatic_cropping", ControlValue::Choice(OFF)),
        ],
    );
    assert_eq!(
        written(&RotateAndPerspective.follow("rotation", &off, &image)),
        [0.0, 1.0, 0.0, 1.0]
    );
    let original = every(
        &image,
        &[
            ("rotation", number(3.0)),
            ("automatic_cropping", ControlValue::Choice(2)),
        ],
    );
    let generic = Correction {
        rotation: -3.0,
        lensshift_v: 0.0,
        lensshift_h: 0.0,
        shear: 0.0,
        f_length_kb: DEFAULT_F_LENGTH,
        orthocorr: 0.0,
        aspect: 1.0,
    };
    let fit = crop(&generic, 1500, 1000, Fit::Original).unwrap();
    assert_eq!(
        written(&RotateAndPerspective.follow("automatic_cropping", &original, &image)),
        [fit.cl, fit.cr, fit.ct, fit.cb]
    );
    let specific = every(
        &image,
        &[
            ("lens_shift_vertical", number(0.3)),
            ("lens_model", ControlValue::Choice(SPECIFIC)),
            ("focal_length", number(100.0)),
            ("aspect_adjust", number(1.25)),
        ],
    );
    let correction = Correction {
        rotation: -0.0,
        lensshift_v: 0.3,
        lensshift_h: 0.0,
        shear: 0.0,
        f_length_kb: 100.0 * 1.6,
        orthocorr: 100.0,
        aspect: 1.25,
    };
    let fit = crop(&correction, 1500, 1000, Fit::Largest).unwrap();
    assert_eq!(
        written(&RotateAndPerspective.follow("aspect_adjust", &specific, &image)),
        [fit.cl, fit.cr, fit.ct, fit.cb]
    );
    // The viewport's scale changes nothing: the fit is on the developed image's extent,
    // scaled to a longer side of 1500 pixels ([`fit_extent`]), whatever the pipe's.
    let mut scaled = image.clone();
    scaled.scale = 0.25;
    assert_eq!(
        RotateAndPerspective.follow("aspect_adjust", &specific, &scaled),
        RotateAndPerspective.follow("aspect_adjust", &specific, &image)
    );
}

/// A failed fit writes full margins and Automatic cropping off, darktable's `failed:`
/// (`ashift.c:2796-2805`), whichever control changed, the crop mode itself among them,
/// its declared fallback (decision 126).
#[test]
fn a_failed_fit_writes_full_margins_and_the_crop_mode_off() {
    let image = photo(6000, 4000, 24.0, 1.6);
    let failing = every(
        &image,
        &[
            ("lens_shift_vertical", number(2.0)),
            ("lens_shift_horizontal", number(2.0)),
            ("shear", number(0.5)),
        ],
    );
    assert_eq!(margins(&failing, &image), None);
    for control in ["shear", "automatic_cropping"] {
        let writes = RotateAndPerspective.follow(control, &failing, &image);
        assert_eq!(written(&writes), [0.0, 1.0, 0.0, 1.0], "{control}");
        assert_eq!(
            writes.get("automatic_cropping"),
            Some(&ControlValue::Choice(OFF))
        );
    }
    assert_eq!(
        DEFINITION.fallback("automatic_cropping"),
        Some(ControlValue::Choice(OFF))
    );
}

/// The words its definition implies: the title, the controls, the options, the failed
/// fit's notice, the group, the Structure line's label, the cursors' and Auto's.
#[test]
fn its_words_follow_from_its_ids() {
    let words = crate::messages::of(&DEFINITION);
    for id in [
        "tool-rotate_and_perspective-title",
        "tool-rotate_and_perspective-control-rotation-label",
        "tool-rotate_and_perspective-control-automatic_cropping-option-largest_area",
        "tool-rotate_and_perspective-control-automatic_cropping-fallback",
        "tool-rotate_and_perspective-control-left_edge-label",
        "tool-rotate_and_perspective-group-structure",
        "tool-rotate_and_perspective-collapsible-manual_perspective",
        "tool-rotate_and_perspective-cursor-freehand_rotation",
        "tool-rotate_and_perspective-cursor-freehand_rotation-how",
        "tool-rotate_and_perspective-cursor-straighten",
        "tool-rotate_and_perspective-cursor-straighten-how",
        "tool-rotate_and_perspective-cursor-rectangle",
        "tool-rotate_and_perspective-control-lens_shift_vertical-label-turned",
        "tool-rotate_and_perspective-control-lens_shift_horizontal-full-turned",
        "tool-rotate_and_perspective-action-auto-label",
        "unit-degrees",
        "unit-millimetres",
    ] {
        assert!(words.iter().any(|w| w == id), "{id}");
    }
}

/// The crop fit runs on the developed image scaled so its longer side is 1500 pixels,
/// never up: on a 24 MP photo darktable's fit, whose stopping rule is an area in pixels,
/// takes all its iterations at a rotation where it converges at that size, so Automatic
/// cropping keeps its mode, as darktable's on its preview does.
#[test]
fn the_crop_fit_runs_at_a_longer_side_of_1500_pixels() {
    assert_eq!(fit_extent(6000, 4000), [1500, 1000]);
    assert_eq!(fit_extent(4000, 6000), [1000, 1500]);
    assert_eq!(fit_extent(8256, 5504), [1500, 1000]);
    assert_eq!(fit_extent(7008, 4672), [1500, 1000]);
    assert_eq!(fit_extent(1200, 800), [1200, 800]);
    assert_eq!(fit_extent(96, 72), [96, 72]);
    // darktable's rotation of 2.6°, the control −2.6, fails at full size.
    let full = Correction {
        rotation: 2.6,
        lensshift_v: 0.0,
        lensshift_h: 0.0,
        shear: 0.0,
        f_length_kb: DEFAULT_F_LENGTH,
        orthocorr: 0.0,
        aspect: 1.0,
    };
    assert_eq!(crop(&full, 6000, 4000, Fit::Largest), None);
    let image = photo(6000, 4000, 24.0, 1.6);
    let values = every(&image, &[("rotation", number(-2.6))]);
    let writes = RotateAndPerspective.follow("rotation", &values, &image);
    assert_eq!(writes.get("automatic_cropping"), None);
    let fit = crop(&full, 1500, 1000, Fit::Largest).unwrap();
    assert_eq!(written(&writes), [fit.cl, fit.cr, fit.ct, fit.cb]);
}
