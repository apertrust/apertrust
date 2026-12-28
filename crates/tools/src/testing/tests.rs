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

use super::*;
use apertrust_operations::OPERATIONS;

#[test]
fn darktable_s_step_is_get_step_s_over_the_span_at_rest() {
    // In f32, as darktable computes it: 0.049999997 for 0.05.
    let step = |slider: DarktableSlider| (f64::from(slider.step()) * 1e6).round() / 1e6;
    // A hundredth of the span, taken to 1 or 5 times a power of ten: exposure's 0.04
    // is 0.05, a highlights chroma's 0.2 % is 0.1 %.
    let exposure = DarktableSlider::new("exposure", (-18.0, 18.0), 3);
    assert_eq!(step(exposure.soft(-3.0, 4.0)), 0.05);
    assert_eq!(step(exposure), 0.1);
    let chroma = DarktableSlider::new("chroma", (0.0, 1.0), 2).shown_as(100.0, 0.0);
    assert_eq!(step(chroma), 1.0);
    assert_eq!(step(chroma.soft(0.0, 0.2)), 0.1);
    assert_eq!(step(chroma.soft(0.0, 0.01)), 0.01);
    // 1 where the span reaches 100 in the parameter's units, as a hue's 360°.
    assert_eq!(step(DarktableSlider::new("hue", (0.0, 360.0), 2)), 1.0);
    assert_eq!(step(DarktableSlider::new("level", (0.0, 100.0), 1)), 1.0);
    // Ranges shown with a factor and an offset, in order.
    let purity = DarktableSlider::new("purity", (0.01, 5.0), 1)
        .shown_as(100.0, -100.0)
        .soft(0.5, 1.5);
    assert_eq!(purity.range(), (-99.0, 400.0));
    assert_eq!(purity.track(), (-50.0, 50.0));
    assert_eq!(step(purity), 1.0);
}

#[test]
fn a_definition_s_sliders_are_held_to_darktable_s_each_difference_named() {
    // Sample's sliders, in the panel's order: brightness, before every tab's, −3 to 4
    // by 0.01 with two decimals; grain and bias, 0 to 100 by 1, with none, and
    // coarseness, 50 to 200 by 1; the pair's sum and difference, 0 to 200, its track
    // over 50 to 150, and ±100 by 1.
    let darktable = [
        DarktableSlider::new("brightness", (-3.0, 4.0), 2).soft(-1.0, 1.0),
        // A percentage shown as darktable's factor of 100 shows it.
        DarktableSlider::new("grain", (0.0, 1.0), 0).shown_as(100.0, 0.0),
        DarktableSlider::whole("coarseness", (50.0, 200.0)),
        DarktableSlider::new("bias", (0.0, 50.0), 1),
        DarktableSlider::new("sum", (0.0, 200.0), 0).soft(50.0, 150.0),
        // darktable's log curve, where the row's track is linear.
        DarktableSlider::new("difference", (-100.0, 100.0), 0).curve(Curve::Log10),
        DarktableSlider::new("missing", (0.0, 1.0), 2),
    ];
    assert_eq!(
        slider_differences(&Sample, &DEFINITION.defaults(), &darktable),
        [
            "brightness: its track spans -3 to 4, darktable's -1 to 1",
            "bias: holds 0 to 100, darktable's 0 to 50",
            "bias: its track spans 0 to 100, darktable's 0 to 50",
            "bias: shows 0 decimals, darktable's 1",
            "bias: steps by 1, darktable's 0.5",
            "difference: its track is linear, darktable's logarithmic",
            "missing: no row shows darktable's slider",
        ]
    );
    assert_eq!(
        slider_differences(&Sample, &DEFINITION.defaults(), &[]),
        [
            "brightness: not in darktable's table",
            "grain: not in darktable's table",
            "coarseness: not in darktable's table",
            "bias: not in darktable's table",
            "sum: not in darktable's table",
            "difference: not in darktable's table",
        ]
    );
}

/// Every control of [`Sample`] at its default for `image`, but those the look's
/// `option` writes, as the session reports them: what [`ProcessingTool::matching`]
/// reads.
fn holding(image: &ImageContext, option: &Controls) -> Controls {
    let mut values = Sample.defaults(image, &Base::new(OPERATIONS, image));
    for control in ["brightness", "grain", "size"] {
        values.set(control, option.get(control).unwrap().clone());
    }
    values
}

#[test]
fn the_look_matches_the_option_its_values_hold_and_custom_off_them() {
    let image = image();
    let look = |values: &Controls| Sample.matching("look", values, &image);
    assert_eq!(
        look(&Sample.defaults(&image, &Base::new(OPERATIONS, &image))).as_deref(),
        Some("untouched")
    );
    let grainy = Sample.preset("look", "grainy", &image).unwrap();
    let mut values = holding(&image, &grainy);
    assert_eq!(look(&values).as_deref(), Some("grainy"));
    // A control the row does not write leaves the match as it is.
    values.set("method", ControlValue::Choice(BIASED));
    assert_eq!(look(&values).as_deref(), Some("grainy"));
    // One it writes, moved off the option's value by however little, is Custom.
    values.set("grain", ControlValue::Number(50.0_f32.next_up()));
    assert_eq!(look(&values), None);
    assert_eq!(Sample.matching("tone", &values, &image), None);
}

/// Grain and bias as [`ProcessingTool::unview`] gives them for the pair's
/// `coordinates`.
fn unviewed(coordinates: [f32; 2]) -> [f32; 2] {
    let values = Sample.unview("pair", &coordinates, &image()).unwrap();
    ["grain", "bias"].map(|id| values.number(id))
}

/// Every operation's defaults for [`image`], built once for the sweeps that read them.
fn base() -> &'static Base {
    static BASE: std::sync::OnceLock<Base> = std::sync::OnceLock::new();
    BASE.get_or_init(|| Base::new(OPERATIONS, &image()))
}

/// The pair's coordinates for grain and bias, the other controls at their defaults.
fn viewed([grain, bias]: [f32; 2]) -> [f32; 2] {
    let mut values = Sample.defaults(&image(), base());
    values.set("grain", ControlValue::Number(grain));
    values.set("bias", ControlValue::Number(bias));
    let coordinates = Sample.view("pair", &values, &image()).unwrap();
    [coordinates[0], coordinates[1]]
}

/// Whether `a` and `b` differ by a few f32 units at most, at the scale of 200, the
/// pair's largest coordinate.
fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    a.iter()
        .zip(&b)
        .all(|(a, b)| (a - b).abs() <= 4.0 * 200.0 * f32::EPSILON)
}

#[test]
fn the_pair_round_trips_over_its_controls_and_its_coordinates_ranges() {
    let steps = |from: f32, to: f32| (0..=97).map(move |i| from + (to - from) * i as f32 / 97.0);
    // View then unview, over grain's and bias's ranges, and back, over the sum's and the
    // difference's, where grain or bias may leave theirs: a rounding apart at most.
    for grain in steps(0.0, 100.0) {
        for bias in steps(0.0, 100.0) {
            let values = [grain, bias];
            assert!(near(unviewed(viewed(values)), values), "{values:?}");
        }
    }
    for sum in steps(0.0, 200.0) {
        for difference in steps(-100.0, 100.0) {
            let coordinates = [sum, difference];
            assert!(
                near(viewed(unviewed(coordinates)), coordinates),
                "{coordinates:?}"
            );
        }
    }
    // Exact where every value is a whole number of percent, the defaults among them.
    assert_eq!(viewed([0.0, 100.0]), [100.0, -100.0]);
    assert_eq!(unviewed([100.0, -100.0]), [0.0, 100.0]);
    assert_eq!(unviewed(viewed([37.0, 64.0])), [37.0, 64.0]);
    // No other view.
    assert_eq!(
        Sample.view(
            "tone",
            &Sample.defaults(&image(), &Base::new(OPERATIONS, &image())),
            &image()
        ),
        None
    );
    assert_eq!(Sample.unview("pair", &[100.0], &image()), None);
}

#[test]
fn the_twin_s_views_hold_together_and_invert_to_a_rounding() {
    TWIN.check().unwrap();
    let image = image();
    let defaults = Twin.defaults(&image, &Base::new(OPERATIONS, &image));
    assert_eq!(
        Twin.view("pair", &defaults, &image),
        Some(vec![80.0, -40.0])
    );
    assert_eq!(
        Twin.view("mix", &defaults, &image),
        Some(vec![140.0, -20.0])
    );
    for (view, coordinates) in [("pair", [110.0, -40.3]), ("mix", [251.0, 17.0])] {
        let values = Twin.unview(view, &coordinates, &image).unwrap();
        let back = Twin.view(view, &values, &image).unwrap();
        for (a, b) in back.iter().zip(coordinates) {
            assert!(
                (a - b).abs() <= 4.0 * 300.0 * f32::EPSILON,
                "{view}: {back:?}"
            );
        }
    }
    assert_eq!(Twin.view("tone", &defaults, &image), None);
}

#[test]
fn coarseness_is_available_only_on_coarse_grain_that_is_on_and_sets_nothing_otherwise() {
    let image = image();
    let available = |size: u32, grain: f32| {
        let mut values = Sample.defaults(&image, &Base::new(OPERATIONS, &image));
        values.set("size", ControlValue::Choice(size));
        values.set("grain", ControlValue::Number(grain));
        values.set("coarseness", ControlValue::Number(150.0));
        let others = ["brightness", "grain", "size", "method", "bias"];
        assert!(others.iter().all(|c| Sample.available(c, &values, &image)));
        Sample.available("coarseness", &values, &image)
    };
    assert!(!available(0, 50.0));
    assert!(!available(1, 50.0));
    assert!(!available(COARSE, 0.0));
    assert!(available(COARSE, 1.0));
    assert!(available(COARSE, 50.0));
    // Where it is unavailable it changes nothing: grain's scale is size's alone, and
    // without grain nothing is set at all.
    let base = Base::new(apertrust_operations::OPERATIONS, &image);
    let bound = |grain: Option<f32>, size: u32, coarseness: Option<f32>| {
        let mut values = ToolValues::new();
        if let Some(grain) = grain {
            values.set("grain", ControlValue::Number(grain));
        }
        values.set("size", ControlValue::Choice(size));
        if let Some(coarseness) = coarseness {
            values.set("coarseness", ControlValue::Number(coarseness));
        }
        Sample.bind(&values, &image, &base)
    };
    let scale = |size: u32, coarseness: Option<f32>| {
        let settings = bound(Some(50.0), size, coarseness);
        settings
            .iter()
            .find(|s| (s.operation, s.param) == ("grain", "scale"))
            .map(|s| s.value.clone())
    };
    assert!(bound(None, COARSE, Some(150.0)).is_empty());
    assert_eq!(scale(0, Some(150.0)), scale(0, None));
    assert_eq!(scale(1, Some(150.0)), scale(1, None));
    let default = base.float("grain", "scale");
    assert_eq!(scale(COARSE, None), Some(Value::Float(default * 2.0)));
    assert_eq!(
        scale(COARSE, Some(150.0)),
        Some(Value::Float(default * 3.0))
    );
}

#[test]
fn the_look_s_camera_option_needs_a_photo_that_records_a_bias() {
    let plain = image();
    assert_eq!(Sample.preset("look", "camera", &plain), None);
    assert_eq!(Sample.preset("look", "film", &plain), None);
    let mut biased = image();
    if let Some(camera) = &mut biased.camera {
        camera.exposure_bias = -0.7;
    }
    let camera = Sample.preset("look", "camera", &biased).unwrap();
    assert_eq!(camera.get("brightness"), Some(&ControlValue::Number(-0.7)));
    let values = holding(&biased, &camera);
    assert_eq!(
        Sample.matching("look", &values, &biased).as_deref(),
        Some("camera")
    );
}

#[test]
fn the_method_lists_camera_only_on_a_photo_that_records_a_bias() {
    let plain = image();
    let mut biased = image();
    if let Some(camera) = &mut biased.camera {
        camera.exposure_bias = -0.7;
    }
    let method = DEFINITION.control("method").unwrap();
    let lists = |image: &ImageContext| Sample.options("method", image);
    assert_eq!(lists(&plain), ["even", "biased", "film"]);
    assert_eq!(lists(&biased), METHODS);
    assert_eq!(lists(&ImageContext::full(8, 8)), ["even", "biased", "film"]);
    for image in [plain, biased] {
        let default = Sample
            .defaults(&image, &Base::new(OPERATIONS, &image))
            .get("method")
            .unwrap()
            .clone();
        assert_eq!(crate::check::listed(method, &lists(&image), &default), None);
    }
    // Every other control lists as provided: each option of a choice, nothing else.
    assert_eq!(
        Sample.options("size", &image()),
        ["fine", "medium", "coarse"]
    );
    assert!(Sample.options("grain", &image()).is_empty());
}

#[test]
fn a_list_holds_when_it_is_the_definition_s_in_order_with_the_default() {
    let method = DEFINITION.control("method").unwrap();
    let even = ControlValue::Choice(0);
    let listed = |list: &[&str]| crate::check::listed(method, list, &even);
    assert_eq!(listed(&["even", "film"]), None);
    assert!(listed(&[]).is_some());
    assert!(listed(&["even", "sepia"]).is_some());
    assert!(listed(&["even", "even"]).is_some());
    assert!(listed(&["film", "even"]).is_some());
    assert!(listed(&["biased"]).is_some());
    // A control that is no choice lists nothing, and that holds.
    let grain = DEFINITION.control("grain").unwrap();
    assert_eq!(
        crate::check::listed(grain, &[], &ControlValue::Number(0.0)),
        None
    );
}

/// A reading whose channels' means are `mean`, each from half to twice it.
fn reading(mean: [f32; 3], output: Option<[f32; 3]>) -> Reading {
    let stats = |[r, g, b]: [f32; 3]| Stats {
        mean: [r, g, b, 1.0],
        min: [0.5 * r, 0.5 * g, 0.5 * b, 1.0],
        max: [2.0 * r, 2.0 * g, 2.0 * b, 1.0],
    };
    Reading {
        input: stats(mean),
        output: output.map(stats),
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

#[test]
fn the_sample_s_pickers_write_its_controls_from_a_reading() {
    let image = image();
    let mut values = Sample.defaults(&image, &Base::new(OPERATIONS, &image));
    values.set("brightness", ControlValue::Number(0.5));
    let keys = PickKeys::default();
    let pick = |picker, reading: &Reading, channel, last, keys| {
        Sample.pick(picker, reading, &values, &image, &[], channel, last, keys)
    };
    // Brightness moves by what brings the output's mean to 18 % grey.
    let grey = reading([0.1; 3], Some([0.09; 3]));
    let picked = pick("brightness", &grey, None, None, keys).unwrap();
    assert_eq!(picked.writes.number("brightness"), 1.5);
    // With no output read, it has nothing to pick from.
    let input_only = reading([0.1; 3], None);
    assert_eq!(pick("brightness", &input_only, None, None, keys), None);
    // The spread of the channel shown, else of the widest, its size by the keys held.
    let warm = reading([0.5, 0.25, 0.125], None);
    let spread = |channel, keys| pick("spread", &warm, channel, None, keys).unwrap();
    let widest = spread(None, keys);
    assert_eq!(widest.writes.number("grain"), 75.0);
    assert_eq!(widest.writes.get("size"), None);
    assert_eq!(widest.shown, Shown::default());
    assert_eq!(spread(Some("blue"), keys).writes.number("grain"), 18.75);
    let shift = PickKeys {
        shift: true,
        ..keys
    };
    let coarse = spread(Some("green"), shift);
    assert_eq!(coarse.writes.number("grain"), 37.5);
    assert_eq!(coarse.writes.choice("size"), COARSE);
    let command = PickKeys {
        command: true,
        ..keys
    };
    assert_eq!(spread(None, command).writes.choice("size"), 0);
    // Nothing for a reading that equals the tool's last, as RGB levels'.
    assert_eq!(pick("spread", &warm, None, Some(&warm), keys), None);
    // Show writes nothing.
    let both = reading([0.1; 3], Some([0.2, 0.4, 0.6]));
    let shown = pick("show", &both, None, None, keys).unwrap();
    assert!(shown.writes.is_empty());
    // A picker it lacks, and a tool's provided pick, give nothing.
    assert_eq!(pick("contrast", &both, None, None, keys), None);
    let provided = Faulty.pick("show", &both, &values, &image, &[], None, None, keys);
    assert_eq!(provided, None);
}

/// [`Follow::Worked`]'s line of fields holds together, works out its total and what is
/// left from the values, and writes a typed value as grain, refusing one that is no whole
/// number or puts grain out of its range.
#[test]
fn the_worked_fields_follow_the_values_and_write_typed_ones_as_grain() {
    let image = image();
    let tool = Following(Follow::Worked);
    assert_eq!(tool.definition().check(), Ok(()));
    assert_eq!(
        tool.definition().worked().collect::<Vec<_>>(),
        ["total", "left"]
    );
    let mut values = tool.defaults(&image, &Base::new(OPERATIONS, &image));
    values.set("grain", ControlValue::Number(30.0));
    values.set("bias", ControlValue::Number(40.0));
    assert_eq!(tool.worked("total", &values, &image), Some(70.0));
    assert_eq!(tool.worked("left", &values, &image), Some(70.0));
    assert_eq!(tool.worked("depth", &values, &image), None);
    assert_eq!(Sample.worked("total", &values, &image), None);
    let grain = |writes: Result<Controls, Typed>| writes.map(|w| w.number("grain"));
    assert_eq!(grain(tool.field("total", 100.0, &values, &image)), Ok(60.0));
    assert_eq!(grain(tool.field("left", 25.0, &values, &image)), Ok(75.0));
    let refused = |field, value| tool.field(field, value, &values, &image).err();
    assert_eq!(refused("total", 70.5), Some(Typed("whole")));
    assert_eq!(refused("total", 150.0), Some(Typed("range")));
    assert_eq!(refused("left", -5.0), Some(Typed("range")));
    assert_eq!(
        Sample.field("total", 70.0, &values, &image).err(),
        Some(Typed(""))
    );
}

/// Keyed's definition holds together, its default shortcut on its one button.
#[test]
fn the_keyed_tool_s_shortcut_is_on_its_button() {
    let definition = Keyed.definition();
    assert_eq!(definition.check(), Ok(()));
    let shortcuts = definition.tool.shortcuts;
    assert_eq!(
        shortcuts
            .iter()
            .map(|s| (s.action, s.key))
            .collect::<Vec<_>>(),
        [("boost", "X")]
    );
    assert_eq!(definition.own_actions(), [("boost", false)]);
}

/// The tools with an auto adjust hold together, Lifting's not ready over 2 EV, and
/// Leveling's pick writes ten times its input's mean grey.
#[test]
fn the_auto_adjusting_tools_hold_and_pick() {
    for tool in [&Lifting as &dyn ProcessingTool, &Leveling] {
        assert_eq!(
            tool.definition().check(),
            Ok(()),
            "{}",
            tool.definition().tool.id
        );
    }
    let image = image();
    let mut values = Lifting.defaults(&image, &Base::new(OPERATIONS, &image));
    assert_eq!(Lifting.auto_adjust_ready(&values, &image, &[], &[]), Ok(()));
    values.set("brightness", ControlValue::Number(2.5));
    let unready = Lifting.auto_adjust_ready(&values, &image, &[], &[]);
    assert_eq!(unready.map_err(|reason| reason.0), Err(LIFTING_BRIGHT));
    let keys = PickKeys::default();
    let grey = reading([0.1; 3], Some([0.09; 3]));
    let lifted = Lifting.pick("brightness", &grey, &values, &image, &[], None, None, keys);
    assert_eq!(lifted.unwrap().writes.number("brightness"), 3.5);
    let levels = Leveling.defaults(&image, &Base::new(OPERATIONS, &image));
    let level = Leveling.pick("level", &grey, &levels, &image, &[], None, None, keys);
    assert!((level.unwrap().writes.number("level") - 1.0).abs() < 1e-6);
}
