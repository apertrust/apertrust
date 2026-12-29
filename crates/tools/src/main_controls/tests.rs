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
use crate::Base;
use crate::testing::definition::{CONTRAST, PAGE, PAGE_CONTROLS, group, page_ending};
use crate::testing::image;
use crate::{ChoiceStyle, Control, ControlKind, ControlValue, ToolDefinition};
use apertrust_operations::OPERATIONS;
use apertrust_plugin::{Camera, LensCorrection, SonyCorrection};

/// `definition` with `main` its main controls.
fn with_main(
    definition: ProcessingDefinition,
    main: &'static [&'static str],
) -> ProcessingDefinition {
    ProcessingDefinition {
        tool: ToolDefinition {
            main_controls: main,
            ..definition.tool
        },
        ..definition
    }
}

/// Each main control names a row of the page: a control a row shows, a group, a widget;
/// one no row shows is refused.
#[test]
fn a_main_control_is_one_of_the_page_s_rows() {
    let page = || ProcessingDefinition { ..PAGE };
    assert_eq!(
        with_main(page(), &["amount", "fine_tuning"]).check(),
        Ok(())
    );
    assert_eq!(
        with_main(page(), &["amount", "exposure"]).check(),
        Err(DefinitionError::MainControlUnknown("exposure"))
    );
}

/// An options group is never a main control (rule 8), nor a row only inside one, which
/// never shows first; a feature group is, and so is a row inside it.
#[test]
fn an_options_group_is_never_a_main_control() {
    let ending = |kind| page_ending(&[group("details", kind, CONTRAST)]);
    for main in [&["details"], &["contrast"]] {
        let collapsible = with_main(ending(GroupKind::Collapsible), main);
        assert_eq!(collapsible.check(), Ok(()));
        assert_eq!(
            with_main(ending(GroupKind::Options), main).check(),
            Err(DefinitionError::MainControlOptions(main[0]))
        );
    }
}

/// A tool with a Method row lists it among its main controls (rule 7), unless it lists
/// none, shown whole.
#[test]
fn a_method_row_is_always_a_main_control() {
    let method = Control {
        id: METHOD,
        kind: ControlKind::Choice {
            options: &["fast", "fine"],
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    };
    let controls = Box::leak([PAGE_CONTROLS, &[method]].concat().into_boxed_slice());
    let mut definition = ProcessingDefinition { controls, ..PAGE };
    definition.tool.before = Box::leak(Box::new([
        Row::Choice {
            control: METHOD,
            style: ChoiceStyle::Segmented,
            end: &[],
        },
        Row::slider("amount"),
    ]));
    let with = |main| with_main(ProcessingDefinition { ..definition }, main);
    assert_eq!(with(&[]).check(), Ok(()));
    assert_eq!(with(&["method", "amount"]).check(), Ok(()));
    assert_eq!(
        with(&["amount"]).check(),
        Err(DefinitionError::MainControlsMethod)
    );
}

/// Every built tool's main controls hold together, so its definition passes its check.
#[test]
fn every_built_tool_s_main_controls_pass_the_check() {
    for tool in crate::TOOLS {
        let definition = tool.definition();
        assert_eq!(definition.check(), Ok(()), "{}", definition.tool.id);
    }
}

/// A built tool in one of its modes or methods on a photo: its controls set over its
/// defaults, by their texts ([`Control::text`]), and what it shows first: its tabs, its rows, each by
/// what it is ([`described`]), and More (n)'s n.
struct Case {
    tool: &'static str,
    set: &'static [(&'static str, &'static str)],
    /// The photo it is on.
    image: fn() -> ImageContext,
    tabs: &'static [&'static str],
    shows: &'static [&'static str],
    more: usize,
}

/// A tool shown whole, as its main controls hide nothing.
const fn whole(tool: &'static str, set: &'static [(&'static str, &'static str)]) -> Case {
    Case {
        tool,
        set,
        image,
        tabs: &[],
        shows: &[],
        more: 0,
    }
}

/// Every built tool in each of its modes and methods (`docs/tools/README.md`, rule 16):
/// what shows first and More (n), the n decision 152's table gives but where its rules
/// give another.
static CASES: &[Case] = &[
    // Flat field correction offers nothing but off yet, so is not counted: shown whole.
    whole("raw_black_white_point", &[]),
    whole("highlight_reconstruction", &[]),
    // The table's 2 to 3: colour smoothing and match greens offer nothing but off yet,
    // capture sharpening is not ported, so none is counted and the tool is shown whole.
    whole("demosaic", &[]),
    whole("demosaic", &[("method", "markesteijn_1_pass")]),
    Case {
        tool: "input_colour_profile",
        set: &[],
        image,
        tabs: &[],
        // The working profile offers nothing but linear Rec. 2020 yet: not counted.
        shows: &["input_profile"],
        more: 1,
    },
    Case {
        tool: "dynamic_range",
        set: &[],
        image,
        // Colours is hidden, so the tab strip goes.
        tabs: &["agx_tones"],
        shows: &["method", "agx_fit_to_photo", "agx_contrast"],
        more: 8,
    },
    Case {
        tool: "dynamic_range",
        set: &[("method", "sigmoid")],
        image,
        tabs: &["sigmoid_tones"],
        shows: &["method", "sigmoid_contrast"],
        more: 4,
    },
    // A mode off its default shows, and with it its tab (rules 3 and 7).
    Case {
        tool: "dynamic_range",
        set: &[("agx_colour_adjustments", "true")],
        image,
        tabs: &["agx_tones", "agx_colours"],
        shows: &[
            "method",
            "agx_fit_to_photo",
            "agx_contrast",
            "agx_colour_adjustments",
        ],
        more: 9,
    },
    whole("output_colour_profile", &[]),
    Case {
        tool: "white_balance",
        set: &[],
        image,
        tabs: &[],
        shows: &["light_presets", "temperature", "tint", "warning"],
        more: 1,
    },
    // Correction method and Corrections show first (decision 152). While Lensfun database
    // is not ported Correction method still offers Embedded metadata and Only manual
    // vignette (rule 6). The embedded method's Fine-tuning group and the Manual vignette
    // correction group are one entry each of More's; Only manual vignette hides Corrections
    // and Fine-tuning, leaving its group alone. The shading warning's line always shows (rule
    // 5).
    Case {
        tool: "lens_correction",
        set: &[],
        image: corrected,
        tabs: &[],
        shows: &["method", "corrections", "warning"],
        more: 2,
    },
    Case {
        tool: "lens_correction",
        set: &[("method", "only_manual_vignette")],
        image: corrected,
        tabs: &[],
        shows: &["method", "warning"],
        more: 1,
    },
    whole("rotate_and_perspective", &[]),
    // The guides are not built yet.
    whole("orientation", &[]),
    // Its two camera rows only where the photo gives them something to undo.
    Case {
        tool: "exposure",
        set: &[],
        image,
        tabs: &[],
        shows: &["exposure", "pick warnings"],
        more: 3,
    },
    Case {
        tool: "exposure",
        set: &[],
        image: biased,
        tabs: &[],
        shows: &["exposure", "pick warnings"],
        more: 5,
    },
    Case {
        tool: "exposure",
        set: &[("mode", "automatic")],
        image,
        tabs: &[],
        shows: &["mode", "computed_exposure"],
        more: 3,
    },
    // The table's 6: the Method row is a main control too (rule 7), and Gamut
    // compression, Clip out-of-range colours and the Picker group are behind More with
    // the Mixer's five other groups; the colour checker's group is not built yet.
    Case {
        tool: "colour_calibration",
        set: &[],
        image,
        tabs: &["adaptation", "mixer"],
        shows: &[
            "light",
            "warning",
            "readout cct",
            "temperature",
            "method",
            "black_and_white",
        ],
        more: 8,
    },
    Case {
        tool: "colour_calibration",
        set: &[("light", "fluorescent")],
        image,
        tabs: &["adaptation", "mixer"],
        shows: &[
            "light",
            "warning",
            "readout cct",
            "fluorescent_type",
            "method",
            "black_and_white",
        ],
        more: 8,
    },
    Case {
        tool: "colour_calibration",
        set: &[("light", "led")],
        image,
        tabs: &["adaptation", "mixer"],
        shows: &[
            "light",
            "warning",
            "readout cct",
            "led_type",
            "method",
            "black_and_white",
        ],
        more: 8,
    },
    Case {
        tool: "colour_calibration",
        set: &[("light", "custom")],
        image,
        tabs: &["adaptation", "mixer"],
        shows: &[
            "light",
            "warning",
            "readout cct",
            "hue",
            "chroma",
            "method",
            "black_and_white",
        ],
        more: 8,
    },
    Case {
        tool: "colour_calibration",
        set: &[("method", "none")],
        image,
        tabs: &["adaptation", "mixer"],
        shows: &["method", "black_and_white"],
        more: 8,
    },
    // The bands as sliders and as the graph, and Adjust on the photo with each view.
    Case {
        tool: "tone_equalizer",
        set: &[],
        image,
        tabs: &[],
        shows: &[
            "ev_minus_8",
            "ev_minus_7",
            "ev_minus_6",
            "ev_minus_5",
            "ev_minus_4",
            "ev_minus_3",
            "ev_minus_2",
            "ev_minus_1",
            "ev_0",
            "equalizer",
            "line adjust_on_the_photo",
            "readout zone",
        ],
        more: 2,
    },
    Case {
        tool: "colour_balance",
        set: &[],
        image,
        tabs: &["master", "colour_grading"],
        shows: &[
            "vibrance",
            "saturation",
            "colour_wheels",
            "global",
            "global_luminance",
            "global_hue",
            "global_chroma",
            "shadows",
            "shadows_luminance",
            "shadows_hue",
            "shadows_chroma",
            "mid_tones",
            "mid_tones_luminance",
            "mid_tones_hue",
            "mid_tones_chroma",
            "highlights",
            "highlights_luminance",
            "highlights_hue",
            "highlights_chroma",
        ],
        more: 5,
    },
    Case {
        tool: "colour_equalizer",
        set: &[],
        image,
        tabs: &["hue", "saturation", "lightness"],
        shows: &[
            "red_hue",
            "orange_hue",
            "yellow_hue",
            "green_hue",
            "cyan_hue",
            "blue_hue",
            "purple_hue",
            "magenta_hue",
            "hue_curve",
            "red_saturation",
            "orange_saturation",
            "yellow_saturation",
            "green_saturation",
            "cyan_saturation",
            "blue_saturation",
            "purple_saturation",
            "magenta_saturation",
            "hue_curve",
            "red_lightness",
            "orange_lightness",
            "yellow_lightness",
            "green_lightness",
            "cyan_lightness",
            "blue_lightness",
            "purple_lightness",
            "magenta_lightness",
            "hue_curve",
        ],
        more: 2,
    },
    Case {
        tool: "curves",
        set: &[],
        image,
        tabs: &["luma", "rgb", "red", "green", "blue"],
        shows: &["curve", "curve", "curve", "curve", "curve", "line point"],
        more: 1,
    },
    // Every row but Options, Works on's group (decision 151).
    Case {
        tool: "levels",
        set: &[],
        image,
        tabs: &["luma", "red", "green", "blue"],
        shows: &[
            "levels",
            "levels",
            "levels",
            "levels",
            "line black",
            "fit_to_photo",
        ],
        more: 1,
    },
    Case {
        tool: "haze_removal",
        set: &[],
        image,
        tabs: &[],
        shows: &["strength"],
        more: 1,
    },
    Case {
        tool: "primaries",
        set: &[],
        image,
        tabs: &[],
        shows: &[
            "red_hue",
            "red_purity",
            "green_hue",
            "green_purity",
            "blue_hue",
            "blue_purity",
        ],
        more: 2,
    },
    whole("grain", &[]),
    whole("soften", &[]),
    // The table's 7: dithering offers nothing but off yet, so is not counted.
    Case {
        tool: "vignetting",
        set: &[],
        image,
        tabs: &[],
        shows: &["size", "feather", "brightness"],
        more: 6,
    },
    Case {
        tool: "crop",
        set: &[],
        image,
        tabs: &[],
        shows: &["aspect_ratio"],
        more: 3,
    },
    whole("tones", &[]),
];

/// [`image`] with an exposure bias and a highlight-preserving mode's to undo, so Exposure
/// shows its two camera rows.
fn biased() -> ImageContext {
    let image = image();
    let camera = image.camera.clone().unwrap();
    ImageContext {
        camera: Some(Camera {
            exposure_bias: -0.7,
            highlight_preservation: 1.0,
            ..camera
        }),
        ..image
    }
}

/// [`image`] on a raw that carries Sony's lens corrections, so Lens Correction lists
/// Embedded metadata beside Lensfun database and shows its method.
fn corrected() -> ImageContext {
    let image = image();
    let camera = image.camera.clone().unwrap();
    ImageContext {
        camera: Some(Camera {
            lens_correction: Some(LensCorrection::Sony(SonyCorrection::default())),
            ..camera
        }),
        ..image
    }
}

/// `tool`'s values: its definition's defaults, with `set` over them.
fn values(tool: &dyn ProcessingTool, set: &[(&'static str, &str)]) -> Controls {
    let definition = tool.definition();
    let mut values = definition.defaults();
    for &(id, text) in set {
        let control = definition.control(id).unwrap();
        let value = match control.kind {
            ControlKind::Choice { options, .. } => {
                ControlValue::Choice(options.iter().position(|o| *o == text).unwrap() as u32)
            }
            ControlKind::Bool { .. } => ControlValue::Bool(text == "true"),
            ControlKind::Number { .. } => ControlValue::Number(text.parse().unwrap()),
            ControlKind::Points { .. } => panic!("{id}: no points in a case"),
            ControlKind::Text { .. } => ControlValue::Text(text.to_owned()),
        };
        values.set(control.id, value);
    }
    values
}

/// What each row of `rows` that is drawn and shows is, in order: a control row by its
/// control, a widget by its id, a preset row, group or labelled line by its id, a plain
/// group's rows after it, and any other line by its kind.
fn described(main: &MainControls, lists: &Lists, rows: &'static [Row], out: &mut Vec<String>) {
    for row in rows {
        if !main.shows(row) {
            continue;
        }
        let text = match row {
            Row::When { control, is, rows } => {
                if lists.holds(control, is) {
                    described(main, lists, rows, out);
                }
                continue;
            }
            Row::WhenTab { rows, .. }
            | Row::WhenView { rows, .. }
            | Row::WhenSetting { rows, .. } => {
                described(main, lists, rows, out);
                continue;
            }
            Row::Group(group) if group.kind == GroupKind::Plain => {
                out.push(group.id.to_owned());
                described(main, lists, group.rows, out);
                continue;
            }
            Row::Group(group) => group.id.to_owned(),
            Row::Custom { widget, .. } => widget.id().to_owned(),
            Row::Preset { preset, .. } => (*preset).to_owned(),
            Row::Line {
                start: LineStart::Label(label),
                ..
            } => (*label).to_owned(),
            Row::Line {
                start: LineStart::Warning(_),
                ..
            } => "warning".to_owned(),
            Row::Line {
                readouts: [readout, ..],
                ..
            } => format!("readout {}", readout.id),
            Row::Line {
                start: LineStart::Control(control),
                ..
            } => (*control).to_owned(),
            Row::Line { end, .. } => format!("line {}", end[0].id()),
            Row::PickWarnings { .. } => "pick warnings".to_owned(),
            Row::Computed(computed) => computed.id.to_owned(),
            Row::Setting(setting) => setting.id.to_owned(),
            Row::Fields(fields) => fields.id.to_owned(),
            Row::Reference { .. } => "reference".to_owned(),
            _ => row.controls().join(" "),
        };
        out.push(text);
    }
}

/// The lines More adds in `rows` ([`MainControls::shows_with_more`]): a row hidden and
/// shown with it, a group one line however many rows it holds, a plain group's title none
/// but its rows their own.
fn added(main: &MainControls, lists: &Lists, rows: &'static [Row]) -> usize {
    let mut lines = 0;
    for row in rows {
        lines += match row {
            Row::When { control, is, rows } if lists.holds(control, is) => added(main, lists, rows),
            Row::When { .. } => 0,
            Row::WhenTab { rows, .. }
            | Row::WhenView { rows, .. }
            | Row::WhenSetting { rows, .. } => added(main, lists, rows),
            Row::Group(group) if group.kind == GroupKind::Plain || main.shows(row) => {
                added(main, lists, group.rows)
            }
            _ => usize::from(main.shows_with_more(row) && !main.shows(row)),
        };
    }
    lines
}

/// Each built tool, in each of its modes and methods, shows what its case says first, its
/// rows behind More counted as the case's n, More adding exactly those lines; one shown
/// whole hides nothing (rule 2).
#[test]
fn each_built_tool_shows_its_main_controls_first() {
    for tool in crate::TOOLS {
        let definition = tool.definition();
        let id = definition.tool.id;
        let cases: Vec<&Case> = CASES.iter().filter(|case| case.tool == id).collect();
        assert!(!cases.is_empty(), "{id} has no case");
        for case in cases {
            let values = values(*tool, case.set);
            let image = (case.image)();
            let defaults = tool.defaults(&image, &Base::new(OPERATIONS, &image));
            let main = MainControls::of(*tool, &values, &defaults, &image);
            let lists = Lists::new(*tool, &values, &defaults, &image);
            let tabs = tool.tabs(&values);
            let mut shows = Vec::new();
            described(&main, &lists, definition.tool.before, &mut shows);
            let mut titles = Vec::new();
            let mut more = added(&main, &lists, definition.tool.before);
            for (at, tab) in tabs.iter().enumerate() {
                if main.shows_tab(at) {
                    titles.extend(tab.id);
                    described(&main, &lists, tab.rows, &mut shows);
                    more += added(&main, &lists, tab.rows);
                } else {
                    more += usize::from(main.shows_tab_with_more(at));
                }
            }
            described(&main, &lists, definition.tool.after, &mut shows);
            more += added(&main, &lists, definition.tool.after);
            let case_of = format!("{id} with {:?}", case.set);
            assert_eq!(main.more(), case.more, "{case_of}");
            assert_eq!(more, case.more, "{case_of}: the lines More adds");
            if case.more == 0 {
                assert!(definition.rows().all(|row| main.shows(row)), "{case_of}");
                assert!((0..tabs.len()).all(|at| main.shows_tab(at)), "{case_of}");
                continue;
            }
            assert_eq!(titles, case.tabs, "{case_of}");
            assert_eq!(main.strip(), case.tabs.len() > 1, "{case_of}");
            assert_eq!(shows, case.shows, "{case_of}");
        }
    }
}

/// More's "· N changed" counts the controls behind it off their defaults, edit values only
/// (rule 4): Vignetting's Saturation, a hidden row, and Shape, inside a group, count; a
/// control the tool shows, and the defaults, do not; AgX's Colours, a hidden tab, counts
/// each control of it.
#[test]
fn more_counts_the_hidden_controls_off_their_defaults() {
    let counted = |id: &str, set: &[(&'static str, &str)]| {
        let tool = *crate::TOOLS
            .iter()
            .find(|tool| tool.definition().tool.id == id)
            .unwrap();
        let values = values(tool, set);
        let image = image();
        let defaults = tool.defaults(&image, &Base::new(OPERATIONS, &image));
        MainControls::of(tool, &values, &defaults, &image).changed()
    };
    assert_eq!(counted("vignetting", &[]), 0);
    // Shown first: Brightness, which no More hides.
    assert_eq!(counted("vignetting", &[("brightness", "0.3")]), 0);
    assert_eq!(counted("vignetting", &[("saturation", "0.5")]), 1);
    // Rows inside a plain group count as the rows beside them do.
    assert_eq!(
        counted("vignetting", &[("saturation", "0.5"), ("shape", "3")]),
        2
    );
    // Written back to its default, it counts no more.
    assert_eq!(counted("vignetting", &[("saturation", "-0.5")]), 0);
    // Behind the hidden Colours tab, with the mode that shows the tab off.
    assert_eq!(counted("dynamic_range", &[]), 0);
    assert_eq!(counted("dynamic_range", &[("agx_white_point", "5")]), 1);
    assert_eq!(counted("dynamic_range", &[("agx_red_fade", "10")]), 1);
    assert_eq!(
        counted(
            "dynamic_range",
            &[("agx_red_fade", "10"), ("agx_green_fade", "10")]
        ),
        2
    );
    // A tool shown whole has nothing behind More to count.
    assert_eq!(counted("tones", &[]), 0);
}

/// "· N changed" counts against the photo's own defaults: Crop's margins, behind More, at
/// a DNG's default crop count none, and one moved from it counts.
#[test]
fn more_counts_against_the_photo_s_defaults() {
    let tool = *crate::TOOLS
        .iter()
        .find(|tool| tool.definition().tool.id == "crop")
        .unwrap();
    let image = image();
    let camera = image.camera.clone().unwrap();
    let image = ImageContext {
        camera: Some(Camera {
            user_crop: Some([0.1, 0.05, 0.9, 0.95]),
            ..camera
        }),
        ..image
    };
    let mut values = tool.defaults(&image, &Base::new(OPERATIONS, &image));
    assert_ne!(values, tool.definition().defaults());
    let defaults = values.clone();
    assert_eq!(
        MainControls::of(tool, &values, &defaults, &image).changed(),
        0
    );
    values.set("left", ControlValue::Number(20.0));
    assert_eq!(
        MainControls::of(tool, &values, &defaults, &image).changed(),
        1
    );
}
