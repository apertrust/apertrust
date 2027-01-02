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

use apertrust_operations::OPERATIONS;
use apertrust_operations::toneequal::{self, ToneEqual};
use apertrust_plugin::{Kind, Operation, ReadoutValue};

use super::*;
use crate::testing::DarktableSlider;
use crate::values::ControlValue;
use crate::{check, transfer};

fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&ToneEqualizer.defaults(&image, &Base::new(OPERATIONS, &image)));
    ToneEqualizer.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

fn value(settings: &[Setting], param: &str) -> Option<Value> {
    settings
        .iter()
        .find(|setting| setting.param == param)
        .map(|setting| setting.value.clone())
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&ToneEqualizer], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in [crate::testing::image(), ImageContext::full(8, 8)] {
        let problems = check::sweep(&ToneEqualizer, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// Adjust on the photo, its one photo mode (decision 139): it reads its operation's
/// `mask_at` at places, a click fixing one, takes the scroll, shows no view of
/// its own, and its cursor is in Pick with no key; its button and its cursor show the
/// pipette with an up-down arrow.
#[test]
fn adjust_on_the_photo_reads_the_zones_and_takes_the_scroll() {
    assert_eq!(
        DEFINITION.adjust,
        [AdjustDef {
            id: "adjust_on_the_photo",
            operation: "toneequal",
            view: None,
            gestures: &[Gesture::Click],
            secondary: &[],
            guides: None,
            level_grid: false,
            reads: Some("mask_at"),
            scroll: true,
        }]
    );
    let places = ToneEqual.manifest().readout(MASK_AT).map(|r| r.places);
    assert_eq!(places, Some(toneequal::MASK_AT_PLACES));
    let [cursor] = DEFINITION.tool.cursors else {
        panic!("one cursor: {:?}", DEFINITION.tool.cursors);
    };
    assert_eq!(
        (cursor.cursor.id, cursor.does, cursor.cursor.group),
        (
            ADJUST_ON_THE_PHOTO,
            CursorDoes::Mode(ADJUST_ON_THE_PHOTO),
            CursorGroup::Pick
        )
    );
    assert_eq!((cursor.cursor.key, cursor.cursor.order), (None, 800));
    assert_eq!(cursor.cursor.icon, "pick-tone-equalizer");
    let button = DEFINITION.rows().find_map(|row| match row {
        Row::Line { end, .. } => end.iter().find_map(|end| match end {
            End::Mode(mode) if mode.id == ADJUST_ON_THE_PHOTO => Some(mode.icon),
            _ => None,
        }),
        _ => None,
    });
    assert_eq!(button, Some(ButtonIcon::PickToneEqualizer));
}

/// Adjust on the photo's line is one per view (decision 139): the graph's has Zone and Change
/// before the button, which report what the graph marks, the sliders' the button alone, and
/// Curve smoothing, outside both, shows in either.
#[test]
fn the_line_of_adjust_on_the_photo_is_one_per_view() {
    let tones = DEFINITION.tool.tabs[0].rows;
    let line = |wanted| {
        tones.iter().find_map(|row| match row {
            Row::WhenView {
                view,
                rows: [Row::Line { readouts, end, .. }],
            } if *view == wanted => {
                let readouts = readouts
                    .iter()
                    .map(|readout| readout.id)
                    .collect::<Vec<_>>();
                let modes = end.iter().filter_map(End::mode).map(|mode| mode.id);
                Some((readouts, modes.collect::<Vec<_>>()))
            }
            _ => None,
        })
    };
    let button = vec![ADJUST_ON_THE_PHOTO];
    assert_eq!(
        line(OpensIn::Second),
        Some((vec![ZONE, CHANGE], button.clone()))
    );
    assert_eq!(line(OpensIn::Sliders), Some((vec![], button)));
    let smoothing = tones
        .iter()
        .any(|row| matches!(row, Row::Slider(s) if s.control == CURVE_SMOOTHING));
    assert!(smoothing, "Curve smoothing is outside both views' rows");
}

#[test]
fn every_control_has_one_row_in_the_page_s_order() {
    // The graph is a second view of the bands, which their sliders show first.
    let shown: Vec<&str> = DEFINITION
        .rows()
        .filter(|row| !matches!(row, Row::Custom { .. }))
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    let mut expected = BANDS.to_vec();
    expected.extend([
        CURVE_SMOOTHING,
        "zone_shift",
        "zone_spread",
        PRESERVE_DETAILS,
        "smoothing_size",
        "follow_edges",
        BRIGHTNESS_FROM,
        SMOOTHING_PASSES,
        "zone_steps",
    ]);
    assert_eq!(shown, expected);
    // The controls stay in darktable's parameters' order, which the page's does not follow.
    let mut controls: Vec<&str> = CONTROLS.iter().map(|c| c.id).collect();
    controls.sort_unstable();
    expected.sort_unstable();
    assert_eq!(controls, expected);
}

/// The page is one untitled tab, with no strip of tabs, whose last row is the group
/// Zones, an options group.
#[test]
fn the_page_is_one_tab_ending_in_the_zones_options_group() {
    let tabs: Vec<_> = DEFINITION.tool.tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(tabs, [None]);
    assert!(!DEFINITION.tool.strip());
    let group = zones();
    assert_eq!((group.id, group.kind), ("zones", GroupKind::Options));
    assert!(matches!(
        DEFINITION.tool.tabs[0].rows.last(),
        Some(Row::Group(last)) if last.id == "zones"
    ));
    DEFINITION.check().unwrap();
}

/// The Zones group among the page's rows.
fn zones() -> &'static Group {
    DEFINITION.tool.tabs[0]
        .rows
        .iter()
        .find_map(|row| match row {
            Row::Group(group) => Some(group),
            _ => None,
        })
        .expect("the Zones group")
}

/// What `show_guiding_controls` hides, by Preserve details' option: darktable's rule,
/// written here from the source, not from the definition.
const GUIDING: [(&str, &[&str]); 5] = [
    (
        "off",
        &[
            "zone_spread",
            "smoothing_size",
            "follow_edges",
            SMOOTHING_PASSES,
            "zone_steps",
        ],
    ),
    ("half", &["zone_spread"]),
    ("full", &[]),
    ("half_guided", &["zone_spread"]),
    ("full_guided", &[]),
];

/// The controls with a row under `rows` while Preserve details holds `option`.
fn shown_with(rows: &[Row], option: &str, found: &mut Vec<&'static str>) {
    for row in rows {
        match row {
            Row::When { control, is, rows } => {
                assert_eq!(*control, PRESERVE_DETAILS);
                if is.contains(&option) {
                    shown_with(rows, option, found);
                }
            }
            other => found.extend(other.controls().iter().copied()),
        }
    }
}

#[test]
fn preserve_details_shows_the_filter_s_rows_as_darktable_s_guiding_controls_do() {
    let zones = zones().rows;
    let mut all = Vec::new();
    for option in FILTERS {
        shown_with(zones, option, &mut all);
    }
    for (option, hidden) in GUIDING {
        let mut shown = Vec::new();
        shown_with(zones, option, &mut shown);
        for control in &all {
            assert_eq!(
                !shown.contains(control),
                hidden.contains(control),
                "{option}: {control}"
            );
        }
        // Zone shift and the two choices answer whatever the filter.
        for control in ["zone_shift", PRESERVE_DETAILS, BRIGHTNESS_FROM] {
            assert!(shown.contains(&control), "{option}: {control}");
        }
    }
    assert_eq!(GUIDING.map(|(option, _)| option), FILTERS);
}

#[test]
fn the_zones_header_holds_fit_zones_and_show_zones_its_view() {
    let ends: Vec<_> = zones().ends.iter().collect();
    assert_eq!(ends.len(), 2);
    assert!(matches!(
        ends[0],
        End::Compute(c)
            if c.id == "fit_zones" && !c.unported && c.face == Face::Icon(ButtonIcon::Wand)
    ));
    assert_eq!(
        DEFINITION.computes().collect::<Vec<_>>(),
        [FIT_ZONES, FIT_ZONE_SHIFT, FIT_ZONE_SPREAD]
    );
    assert!(matches!(ends[1], End::View(v) if v.id == ZONES && v.operation == "toneequal"));
    assert_eq!(
        DEFINITION.views_shown().map(|v| v.id).collect::<Vec<_>>(),
        [ZONES]
    );
    // Neither is a control, so neither is stored or written.
    for compute in [FIT_ZONES, FIT_ZONE_SHIFT, FIT_ZONE_SPREAD] {
        assert!(DEFINITION.control(compute).is_none(), "{compute}");
    }
    assert!(DEFINITION.control(ZONES).is_none());
    assert_eq!(
        DEFINITION.show_as,
        [ShowAsTab {
            tab: ShowAsTab::UNTITLED,
            opens_in: OpensIn::Sliders
        }]
    );
}

#[test]
fn it_owns_every_parameter_of_the_operation_each_with_one_control() {
    let schema = ToneEqual.schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned.len(), params.len());
    for param in &params {
        assert!(owned.contains(param), "{param}");
    }
    let bands: Vec<&str> = PARAMS[..BANDS.len()].iter().map(|p| p.1).collect();
    assert_eq!(bands, toneequal::BANDS);
    for (id, name) in PARAMS {
        let control = DEFINITION.control(id).unwrap();
        let param = schema.param(name).unwrap();
        match (control.kind, param.kind) {
            // Curve smoothing shows σ as darktable's slider does.
            (ControlKind::Number { .. }, _) if control.id == CURVE_SMOOTHING => {}
            (
                ControlKind::Number {
                    min, max, default, ..
                },
                Kind::Float {
                    min: low,
                    max: high,
                    default: untouched,
                },
            ) => assert_eq!(
                (min, max, default),
                (low, high, untouched),
                "{}",
                control.id
            ),
            (
                ControlKind::Number {
                    min, max, default, ..
                },
                Kind::Int {
                    min: low,
                    max: high,
                    default: untouched,
                },
            ) => assert_eq!(
                (min, max, default),
                (low as f32, high as f32, untouched as f32),
                "{}",
                control.id
            ),
            // Each option is one of the operation's choices, through the value table where
            // the page lists them in its own order, and the default the same choice.
            (
                ControlKind::Choice {
                    options, default, ..
                },
                Kind::Choice {
                    choices,
                    default: untouched,
                },
            ) => {
                let value = |option: usize| match control.id {
                    PRESERVE_DETAILS => FILTER_VALUES[option],
                    _ => option as u32,
                };
                assert_eq!(options.len(), choices.len(), "{}", control.id);
                assert_eq!(value(default as usize), untouched, "{}", control.id);
                let mut values: Vec<u32> = (0..options.len()).map(value).collect();
                values.sort_unstable();
                assert_eq!(values, (0..choices.len() as u32).collect::<Vec<_>>());
            }
            (kind, param) => panic!("{}: {kind:?} for {param:?}", control.id),
        }
    }
}

#[test]
fn curve_smoothing_is_darktable_s_slider_for_sigma() {
    let range = -2.33..=1.67;
    transfer::check(&CurveSmoothing, range.clone()).unwrap();
    assert!(transfer::increasing(&CurveSmoothing, range));
    // At 0, darktable's default, √2; at the slider's ends, the schema's, exactly.
    assert_eq!(smoothing(0.0), std::f32::consts::SQRT_2);
    assert_eq!(smoothing(-2.33), toneequal::SMOOTHING_MIN);
    assert_eq!(smoothing(1.67), toneequal::SMOOTHING_MAX);
    // darktable's own round trip, `gui_update`'s log over log √2 less 1, gives σ back
    // within an f32 step.
    for sigma in [0.8_f32, 1.0, 1.2, 1.5, 2.0] {
        let s = sigma.ln() / std::f32::consts::SQRT_2.ln() - 1.0;
        let back = smoothing(s);
        assert!(
            (back - sigma).abs() <= 2.0 * f32::EPSILON * sigma,
            "{sigma}: {back}"
        );
    }
}

const fn band(id: &'static str) -> DarktableSlider {
    DarktableSlider::new(id, (-2.0, 2.0), 2)
}

/// darktable's tone equalizer sliders (`src/iop/toneequal.c`, the params and
/// `gui_init`), in its parameters' units: `docs/tools/tone-equalizer.md`'s slider
/// table. None shows a factor; Smoothing diameter's "%" format gives none, its range
/// above ±10. Curve smoothing is a slider of no parameter, from
/// `dt_bauhaus_slider_new_with_range`.
const DARKTABLE: [DarktableSlider; 16] = [
    band(BANDS[0]),
    band(BANDS[1]),
    band(BANDS[2]),
    band(BANDS[3]),
    band(BANDS[4]),
    band(BANDS[5]),
    band(BANDS[6]),
    band(BANDS[7]),
    band(BANDS[8]),
    DarktableSlider::new(CURVE_SMOOTHING, (-2.33, 1.67), 2).soft(-1.0, 1.0),
    DarktableSlider::new("zone_shift", (-16.0, 16.0), 2).soft(-4.0, 4.0),
    DarktableSlider::new("zone_spread", (-16.0, 16.0), 2).soft(-2.0, 2.0),
    // `dt_bauhaus_slider_set_soft_max(g->iterations, 5)`.
    DarktableSlider::whole(SMOOTHING_PASSES, (1.0, 20.0)).soft(1.0, 5.0),
    DarktableSlider::new("smoothing_size", (0.01, 100.0), 2).soft(1.0, 45.0),
    DarktableSlider::new("follow_edges", (0.01, 10000.0), 2).soft(0.1, 50.0),
    DarktableSlider::new("zone_steps", (0.0, 2.0), 2),
];

#[test]
fn its_sliders_are_darktable_s() {
    let differences =
        crate::testing::slider_differences(&ToneEqualizer, &DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    let image = crate::testing::image();
    let base = Base::new(OPERATIONS, &image);
    assert!(
        ToneEqualizer
            .bind(&ToolValues::new(), &image, &base)
            .is_empty()
    );
    let defaults: Vec<(&str, ControlValue)> =
        CONTROLS.iter().map(|c| (c.id, c.default())).collect();
    assert!(bind(&defaults).is_empty());
}

#[test]
fn each_control_sets_its_parameter_as_darktable_s_slider_shows_it() {
    let number = ControlValue::Number;
    let settings = bind(&[
        (BANDS[4], number(0.75)),
        (CURVE_SMOOTHING, number(1.0)),
        ("zone_shift", number(-1.57)),
        ("smoothing_size", number(2.0)),
        (SMOOTHING_PASSES, number(4.6)),
        (BRIGHTNESS_FROM, ControlValue::Choice(5)),
        (PRESERVE_DETAILS, ControlValue::Choice(0)),
    ]);
    // The −4 EV band is darktable's `shadows`.
    assert_eq!(value(&settings, "shadows"), Some(Value::Float(0.75)));
    // √2², within a step of the platform's powf.
    let Some(Value::Float(sigma)) = value(&settings, "smoothing") else {
        panic!("curve smoothing sets σ");
    };
    assert!((sigma - 2.0).abs() <= 2.0 * f32::EPSILON, "{sigma}");
    assert_eq!(
        value(&settings, "exposure_boost"),
        Some(Value::Float(-1.57))
    );
    assert_eq!(value(&settings, "blending"), Some(Value::Float(2.0)));
    assert_eq!(value(&settings, "iterations"), Some(Value::Int(5)));
    assert_eq!(value(&settings, "method"), Some(Value::Choice(5)));
    assert_eq!(value(&settings, "details"), Some(Value::Choice(0)));
    assert_eq!(settings.len(), 7);
}

/// Every control at its default, `set` over them, as the panel hands
/// `ProcessingTool::curve` its values.
fn shown(set: &[(&str, ControlValue)]) -> Controls {
    let mut values = DEFINITION.defaults();
    for (control, value) in set {
        let id = CONTROLS.iter().find(|c| c.id == *control).unwrap().id;
        values.set(id, value.clone());
    }
    values
}

#[test]
fn the_graph_draws_the_curve_the_operation_renders() {
    // Test 0131's bands at σ 1.2, as darktable's slider shows it, then at both ends of
    // the smoothing slider: the graph's curve is the operation's setup's, exactly.
    let bands = [
        -1.283, -0.788, 0.445, 1.148, 1.321, 0.994, 0.211, -0.449, -0.755,
    ];
    let s = 1.2f32.ln() / std::f32::consts::SQRT_2.ln() - 1.0;
    for smoothing in [s, -2.33, 1.67, 0.0] {
        let mut set: Vec<(&str, ControlValue)> = BANDS
            .iter()
            .zip(bands)
            .map(|(&band, value)| (band, ControlValue::Number(value)))
            .collect();
        set.push((CURVE_SMOOTHING, ControlValue::Number(smoothing)));
        let mut params = apertrust_plugin::ParamValues::new();
        for setting in bind(&set) {
            params.set(setting.param, setting.value.clone());
        }
        let params = ToneEqual.schema().resolve(&params).unwrap();
        let prepared = toneequal::prepare(
            &toneequal::settings(&params),
            &toneequal::Geometry::full(8, 8),
        )
        .unwrap();
        let values = shown(&set);
        let curve = ToneEqualizer.curve(BANDS[0], &values).unwrap();
        for k in 0..=800 {
            let exposure = -8.0 + k as f32 / 100.0;
            let rendered = prepared.correction(f64::from(exposure)).log2() as f32;
            assert_eq!(curve(exposure), rendered, "s {smoothing}, {exposure} EV");
        }
        // A drag on the graph reaches as far as the curve is wide: the σ bound.
        let sigma = ToneEqualizer.curve_width(BANDS[4], &values).unwrap();
        assert_eq!(sigma, toneequal::settings(&params).smoothing);
    }
}

#[test]
fn the_graph_at_the_defaults_is_darktable_s_ripple() {
    // On at its defaults the tool renders darktable's zero bands' ripple, so the
    // curve is that ripple, which the panel draws off too.
    let ripple = ToneEqualizer
        .curve(BANDS[0], &DEFINITION.defaults())
        .unwrap();
    let highest = (0..=800)
        .map(|k| ripple(-8.0 + k as f32 / 100.0))
        .fold(f32::MIN, f32::max);
    assert!((highest - 0.0253).abs() < 1e-3, "{highest}");
    let stepped = shown(&[("zone_shift", ControlValue::Number(0.05))]);
    // Only the bands have a graph.
    assert!(ToneEqualizer.curve(CURVE_SMOOTHING, &stepped).is_none());
    assert!(
        ToneEqualizer
            .curve_width(CURVE_SMOOTHING, &stepped)
            .is_none()
    );
    assert_eq!(
        ToneEqualizer.curve_width(BANDS[0], &stepped),
        Some(std::f32::consts::SQRT_2)
    );
}

#[test]
fn the_guided_filters_are_listed_and_refused() {
    let details = DEFINITION.control(PRESERVE_DETAILS).unwrap();
    for (i, option) in FILTERS.iter().enumerate() {
        let refused = details.check(&ControlValue::Choice(i as u32)).is_err();
        assert_eq!(refused, GUIDED_FILTERS.contains(option), "{option}");
    }
}

/// The mask's reading, its 5th and 95th percentiles at `first` and `last`, in EV.
fn mask(first: f32, last: f32) -> ReadoutValue {
    ReadoutValue::Histogram(apertrust_plugin::Histogram {
        range: [-8.0, 0.0],
        channels: vec![vec![1; 256]],
        pixels: 256,
        percentiles: [(0.05, first), (0.95, last)]
            .map(|(share, value)| apertrust_plugin::Percentile { share, value })
            .to_vec(),
    })
}

/// Fit zones is darktable's two wands as one change: Zone shift, then Zone spread from the
/// shifted zones where Preserve details is a Full option, corrected for its filter; Zone
/// shift alone with Off and Half, whose Zone spread darktable hides and the mask leaves
/// out, so a spread kept from Full is no part of the solve; nothing with no reading or for
/// another compute.
#[test]
fn fit_zones_sets_zone_shift_then_zone_spread_as_darktable_s_wands() {
    let reading = mask(-9.0, -2.0);
    let readings = [(MASK_HISTOGRAM, &reading)];
    let fitted = |filter: &str| {
        let option = FILTERS.iter().position(|&f| f == filter).unwrap() as u32;
        let values = shown(&[
            (PRESERVE_DETAILS, ControlValue::Choice(option)),
            (ZONE_SHIFT, ControlValue::Number(0.5)),
            (ZONE_SPREAD, ControlValue::Number(-0.25)),
        ]);
        let writes = ToneEqualizer
            .apply(FIT_ZONES, &readings, &[], &values, &crate::testing::image())
            .unwrap();
        let number = |id| match writes.get(id) {
            Some(ControlValue::Number(value)) => Some(*value),
            _ => None,
        };
        (number(ZONE_SHIFT).unwrap(), number(ZONE_SPREAD))
    };
    // The solve's own, from the same reading at the same compensations.
    let solved =
        |spread_too, filter| fit::fit([-9.0, -2.0], [0.5, -0.25], spread_too, filter, 1.0).unwrap();
    let full = solved(true, fit::Filter::Eigf);
    assert_eq!(fitted("full"), (full.shift, full.spread));
    let guided = solved(true, fit::Filter::Guided);
    assert_eq!(fitted("full_guided"), (guided.shift, guided.spread));
    let alone = fit::fit([-9.0, -2.0], [0.5, 0.0], false, fit::Filter::Other, 1.0).unwrap();
    assert_ne!(alone.shift, full.shift);
    for filter in ["off", "half", "half_guided"] {
        assert_eq!(fitted(filter), (alone.shift, None), "{filter}");
    }
    // A spread kept from Full that would leave no solve, were it counted.
    let option = FILTERS.iter().position(|&f| f == "off").unwrap() as u32;
    let off = shown(&[
        (PRESERVE_DETAILS, ControlValue::Choice(option)),
        (ZONE_SPREAD, ControlValue::Number(-1.0)),
    ]);
    assert!(
        ToneEqualizer
            .apply(FIT_ZONES, &readings, &[], &off, &crate::testing::image())
            .is_some()
    );
    let values = DEFINITION.defaults();
    assert!(
        ToneEqualizer
            .apply(FIT_ZONES, &[], &[], &values, &crate::testing::image())
            .is_none()
    );
    assert!(
        ToneEqualizer
            .apply(ZONES, &readings, &[], &values, &crate::testing::image())
            .is_none()
    );
}

/// The wand of each of the two sliders, Zone shift's and Zone spread's: a built compute,
/// drawn with the wand icon on the row it fits, the Zone spread's where Preserve details is
/// a Full option, as the row is.
#[test]
fn each_zone_slider_has_its_own_wand() {
    let wand = |control: &str, id: &str| {
        let row = zones()
            .rows
            .iter()
            .find_map(|row| match row {
                Row::Slider(slider) if slider.control == control => Some(row),
                Row::When { rows, .. } => rows.iter().find(|row| row.controls() == [control]),
                _ => None,
            })
            .unwrap();
        matches!(
            row.end(),
            [End::Compute(c)] if c.id == id && !c.unported && c.face == Face::Icon(ButtonIcon::Wand)
        )
    };
    assert!(wand(ZONE_SHIFT, FIT_ZONE_SHIFT));
    assert!(wand(ZONE_SPREAD, FIT_ZONE_SPREAD));
    assert_eq!(FIT_ZONE_SHIFT, "fit_zone_shift");
    assert_eq!(FIT_ZONE_SPREAD, "fit_zone_spread");
}

/// Fit zone shift is darktable's exposure wand alone: it writes Zone shift and nothing
/// else, `log2(F · (s₁ + s₂) / (s₂ · p₅ + s₁ · p₉₅))` from the percentiles with the current
/// compensations undone, whatever Preserve details and Zone spread hold; and it is as
/// Fit zones' Zone shift.
#[test]
fn fit_zone_shift_writes_zone_shift_alone_as_darktable_s_exposure_wand() {
    const F: f32 = 0.0625;
    let (s1, s2) = (F - (-7.0f32).exp2(), (-1.0f32).exp2() - F);
    let reading = mask(-9.0, -2.0);
    let readings = [(MASK_HISTOGRAM, &reading)];
    // At no compensation, darktable's formula on the linear percentiles.
    let (first, last) = ((-9.0f32).exp2(), (-2.0f32).exp2());
    let expected = (F * (s1 + s2) / (first * s2 + last * s1)).log2();
    let at_rest = ToneEqualizer
        .apply(
            FIT_ZONE_SHIFT,
            &readings,
            &[],
            &shown(&[]),
            &crate::testing::image(),
        )
        .unwrap();
    assert_eq!(at_rest.iter().count(), 1);
    let Some(ControlValue::Number(shift)) = at_rest.get(ZONE_SHIFT) else {
        panic!("{at_rest:?}");
    };
    assert!((shift - expected).abs() < 1e-5, "{shift} {expected}");
    // With compensations in force, undone on the percentiles first.
    for filter in FILTERS.iter().copied() {
        let option = FILTERS.iter().position(|&f| f == filter).unwrap() as u32;
        let values = shown(&[
            (PRESERVE_DETAILS, ControlValue::Choice(option)),
            (ZONE_SHIFT, ControlValue::Number(0.5)),
            (ZONE_SPREAD, ControlValue::Number(-0.25)),
        ]);
        let writes = ToneEqualizer
            .apply(
                FIT_ZONE_SHIFT,
                &readings,
                &[],
                &values,
                &crate::testing::image(),
            )
            .unwrap();
        assert_eq!(writes.iter().count(), 1, "{filter}");
        let spread = if CONTRASTED.contains(&filter) {
            -0.25
        } else {
            0.0
        };
        let want = fit::shift([-9.0, -2.0], [0.5, spread]).unwrap();
        assert_eq!(writes.get(ZONE_SHIFT), Some(&ControlValue::Number(want)));
        let fit_zones = ToneEqualizer
            .apply(FIT_ZONES, &readings, &[], &values, &crate::testing::image())
            .unwrap();
        assert_eq!(
            writes.get(ZONE_SHIFT),
            fit_zones.get(ZONE_SHIFT),
            "{filter}"
        );
    }
    assert!(
        ToneEqualizer
            .apply(
                FIT_ZONE_SHIFT,
                &[],
                &[],
                &shown(&[]),
                &crate::testing::image()
            )
            .is_none()
    );
}

/// Fit zone spread is darktable's contrast wand alone: it writes Zone spread and nothing
/// else, at the Zone shift it is given, with the guided filter's correction and EIGF's by
/// feathering; and only where Preserve details is a Full option, as the row is.
#[test]
fn fit_zone_spread_writes_zone_spread_alone_as_darktable_s_contrast_wand() {
    const F: f32 = 0.0625;
    let (s1, s2) = (F - (-7.0f32).exp2(), (-1.0f32).exp2() - F);
    let reading = mask(-6.0, -2.0);
    let readings = [(MASK_HISTOGRAM, &reading)];
    let with = |filter: &str, feathering: f32, shift: f32, spread: f32| {
        let option = FILTERS.iter().position(|&f| f == filter).unwrap() as u32;
        let values = shown(&[
            (PRESERVE_DETAILS, ControlValue::Choice(option)),
            (FOLLOW_EDGES, ControlValue::Number(feathering)),
            (ZONE_SHIFT, ControlValue::Number(shift)),
            (ZONE_SPREAD, ControlValue::Number(spread)),
        ]);
        let writes = ToneEqualizer.apply(
            FIT_ZONE_SPREAD,
            &readings,
            &[],
            &values,
            &crate::testing::image(),
        )?;
        assert_eq!(writes.iter().count(), 1, "{filter}: Zone spread alone");
        match writes.get(ZONE_SPREAD) {
            Some(ControlValue::Number(value)) => Some(*value),
            other => panic!("{other:?}"),
        }
    };
    // darktable's formula at no compensation: the contrast added, then each filter's
    // correction of it.
    let (first, last) = ((-6.0f32).exp2(), (-2.0f32).exp2());
    let added = ((first * s2 + last * s1) / (F * (last - first))).log2();
    assert!(added > 0.0);
    let close = |value: Option<f32>, want: f32, what: &str| {
        let value = value.unwrap();
        assert!((value - want).abs() < 1e-5, "{what}: {value} {want}");
    };
    close(
        with("full", 10.0, 0.0, 0.0),
        added,
        "EIGF's feathering of 10",
    );
    let eigf = -0.0276 + 0.01823 * 1.0 + (0.7566 - 1.0) * added;
    close(with("full", 1.0, 0.0, 0.0), added + eigf, "EIGF");
    close(
        with("full_guided", 1.0, 0.0, 0.0),
        0.0235 + 1.1225 * added,
        "guided",
    );
    // The held compensations are undone on the reading first, the Zone shift's too, which
    // the contrast it adds is the same through: the wand writes the held Zone spread and
    // what it adds.
    let held = with("full", 10.0, 1.5, 0.25);
    close(
        held,
        fit::spread([-6.0, -2.0], [1.5, 0.25], fit::Filter::Eigf, 10.0).unwrap(),
        "at the held compensations",
    );
    close(
        with("full", 10.0, 0.0, 0.25),
        held.unwrap(),
        "any Zone shift",
    );
    assert_ne!(held, with("full", 10.0, 0.0, 0.0));
    // No row, so no wand, where Zone spread is hidden.
    for filter in ["off", "half", "half_guided"] {
        assert_eq!(with(filter, 1.0, 0.0, 0.0), None, "{filter}");
    }
    assert!(
        ToneEqualizer
            .apply(
                FIT_ZONE_SPREAD,
                &[],
                &[],
                &shown(&[]),
                &crate::testing::image()
            )
            .is_none()
    );
}

/// Fit zones writes both sliders, as it did before the sliders had wands of their own, and
/// each slider's wand writes what Fit zones writes to it.
#[test]
fn the_slider_wands_write_what_fit_zones_writes_between_them() {
    let reading = mask(-7.5, -1.5);
    let readings = [(MASK_HISTOGRAM, &reading)];
    let values = shown(&[
        (ZONE_SHIFT, ControlValue::Number(0.75)),
        (ZONE_SPREAD, ControlValue::Number(0.3)),
    ]);
    let run = |compute| {
        ToneEqualizer
            .apply(compute, &readings, &[], &values, &crate::testing::image())
            .unwrap()
    };
    let both = run(FIT_ZONES);
    assert_eq!(both.iter().count(), 2);
    assert_eq!(run(FIT_ZONE_SHIFT).get(ZONE_SHIFT), both.get(ZONE_SHIFT));
    assert_eq!(run(FIT_ZONE_SPREAD).get(ZONE_SPREAD), both.get(ZONE_SPREAD));
}

/// What Fit zones writes stays within each control's range: from Zone shift at its top,
/// the solve's shift past it is brought to the top.
#[test]
fn fit_zones_keeps_each_control_within_its_range() {
    let reading = mask(-6.0, -2.0);
    let values = shown(&[(ZONE_SHIFT, ControlValue::Number(16.0))]);
    let solved = fit::fit([-6.0, -2.0], [16.0, 0.0], true, fit::Filter::Eigf, 1.0).unwrap();
    assert!(solved.shift > 16.0, "{solved:?}");
    let writes = ToneEqualizer
        .apply(
            FIT_ZONES,
            &[(MASK_HISTOGRAM, &reading)],
            &[],
            &values,
            &crate::testing::image(),
        )
        .unwrap();
    assert_eq!(writes.get(ZONE_SHIFT), Some(&ControlValue::Number(16.0)));
    for (control, value) in writes.iter() {
        let range = DEFINITION.range(control).unwrap();
        let ControlValue::Number(value) = value else {
            panic!("{control}: {value:?}");
        };
        assert!(range.contains(*value), "{control}: {value}");
    }
}

/// Adjust on the photo's line (decision 139): Zone is the zone read at the place shown,
/// its mean, and Change the correction the curve through the bands makes
/// there, darktable's `pixel_correction` in EV, over bands raised, lowered and flat, at
/// zones across the bands and past them, where the curve holds its ends.
#[test]
fn zone_and_change_read_the_place_shown() {
    let image = crate::testing::image();
    let raised = shown(&[
        (BANDS[2], ControlValue::Number(1.5)),
        (BANDS[6], ControlValue::Number(-0.75)),
        (CURVE_SMOOTHING, ControlValue::Number(0.5)),
    ]);
    let flat = shown(&[]);
    let point = |zone| PlaceStats { mean: zone };
    for (case, values) in [("raised", &raised), ("flat", &flat)] {
        let bands = BANDS.map(|band| value_of(values, band));
        let curve = tone_equalizer::Curve::new(&bands, sigma(values)).unwrap();
        for stats in [-9.0, -6.0, -4.25, -1.0, 0.0, 1.5].map(point) {
            let read = |readout| ToneEqualizer.readout(readout, values, &image, Some(&stats));
            let ev = |value: f32| {
                Some(Readout {
                    text: EV,
                    value: Some(value),
                    swatch: None,
                })
            };
            assert_eq!(read(ZONE), ev(stats.mean), "{case} {stats:?}");
            let change = curve.ev(f64::from(stats.mean)) as f32;
            assert_eq!(read(CHANGE), ev(change), "{case} {stats:?}");
        }
    }
    // The bands raise at −6 EV and lower at −2 EV.
    let change = |zone| {
        let stats = point(zone);
        ToneEqualizer
            .readout(CHANGE, &raised, &image, Some(&stats))
            .unwrap()
            .value
            .unwrap()
    };
    assert!(
        change(-6.0) > 0.5 && change(-2.0) < -0.25,
        "{} {}",
        change(-6.0),
        change(-2.0)
    );
}

/// With nothing read, or a reading that is no number, Zone and Change are a dash
/// (decision 139); a readout the tool lacks is none.
#[test]
fn zone_and_change_are_a_dash_with_no_reading() {
    let image = crate::testing::image();
    let values = shown(&[]);
    let dash = Some(Readout {
        text: ReadoutDef::NONE,
        value: None,
        swatch: None,
    });
    let nan = PlaceStats { mean: f32::NAN };
    for readout in [ZONE, CHANGE] {
        assert_eq!(ToneEqualizer.readout(readout, &values, &image, None), dash);
        assert_eq!(
            ToneEqualizer.readout(readout, &values, &image, Some(&nan)),
            dash
        );
    }
    assert_eq!(ToneEqualizer.readout("cct", &values, &image, None), None);
    // Both on the line under the graph, of Adjust on the photo, and none with the tool's
    // state.
    let ids = |readouts: Vec<&ReadoutDef>| readouts.iter().map(|r| r.id).collect::<Vec<_>>();
    let readouts = DEFINITION.mode_readouts(ADJUST_ON_THE_PHOTO).collect();
    assert_eq!(ids(readouts), [ZONE, CHANGE]);
    assert_eq!(DEFINITION.value_readouts().count(), 0);
}

mod on_photo;
mod scroll;
