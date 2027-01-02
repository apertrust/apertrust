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

//! Tone Equalizer (`docs/tools/tone-equalizer.md`): darktable's tone equalizer as
//! the user edits with it, a darktable tool with a page of Apertrust's own (decisions 131
//! and 137): one page with no tabs, in photographers' words.
//!
//! - **The bands:** the nine bands, −8 EV to +0 EV, as sliders or as darktable's graph of
//!   them (Show as, `show_as`, alone on the strip's row), then Adjust on the photo's line,
//!   one for each view, and Curve smoothing in both.
//! - **Zones:** an options group, last and closed at first, with Fit zones, darktable's two
//!   wands (`fit.rs`), and Show zones, the view `zones`, on its header; the zones'
//!   histogram strip, with the bands as sliders only, as the graph draws that histogram
//!   behind them; Zone shift; Zone spread, Preserve details and its filter's settings
//!   as darktable's `show_guiding_controls` shows them, Brightness from among them.
//!
//! Each control is one `toneequal` parameter as darktable's slider shows it: the bands, the
//! compensations and the mask settings as they are, and the curve's σ as darktable's
//! slider shows it, `s` with σ = √2^(1 + s). It is switched (decision 32), as darktable
//! leaves the tone equalizer off on a new photo: off, it renders nothing; any write of a
//! control turns it on, with darktable's defaults for the others, until its reset turns it
//! off, `toneequal` planned while it is on. Its first step, on at its defaults, brings
//! the operation's curve with every band at 0, darktable's ripple of −0.013 to +0.025 EV
//! at the default smoothing, as darktable's first step does.
//!
//! Every slider is darktable's: its hard range the control's, its track darktable's soft
//! range, its decimals and its step darktable's (`docs/tools/tone-equalizer.md`, Sliders
//! against darktable). Zone spread shows only with Full and Full, guided, as darktable's
//! contrast compensation does, and the filter's settings with any filter but Off.
//!
//! The graph of the bands is a second view of them (decision 2): the design
//! system's equalizer, drawing the curve the operation renders through them
//! ([`ProcessingTool::curve`], decision 31), from the fit `apertrust-color` holds for the
//! operation's setup and the graph alike (decision 65). Behind it, and alone in the Zones
//! group while the bands show as sliders, the zones' histogram: the operation's
//! `mask_histogram` readout (decision 19).
//!
//! Its one photo mode, Adjust on the photo (decision 139), an Adjust photo mode that reads
//! the operation's `mask_at` at the pointer's place and a fixed one and takes the scroll,
//! is declared with its cursor, and the session reads it at its places; its scroll's write
//! is darktable's `scrolled` ([`ProcessingTool::gesture`]); its line under the bands has its
//! button, and under the graph, before the button, the zone read at the place shown and the
//! curve's correction there ([`ProcessingTool::readout`]); its marks on the photo are
//! darktable's cursor at the pointer and the fixed place's pin (`on_photo`); the app
//! draws them and sends the places and the scroll (`docs/tools/tone-equalizer.md`, Adjust on
//! the photo).

use apertrust_color::tone_equalizer::{self, Curve};
use apertrust_plugin::{ImageContext, PlaceStats, ReadoutValue, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    AdjustDef, ButtonIcon, ChoiceStyle, ComputeEnd, Control, ControlKind, CursorDef, CursorDoes,
    CursorGroup, End, Face, Gesture, Group, GroupKind, LineStart, MenuEntry, MenuItem, ModeEnd,
    OpensIn, OperationReadout, Place, ProcessingDefinition, ReadoutDef, Reset, Row,
    SHOW_AS_SLIDERS, Section, ShowAsTab, Slider, Surface, Tab, ToolCursor, ToolDefinition, Unit,
    ViewEnd, Widget,
};
use crate::photo_modes::{Mark, OperationGesture, PlaceRead, Stage, StepSize};
use crate::pick::Readout;
use crate::transfer::Transfer;
use crate::values::{ControlValue, Controls};
use crate::{Base, Owned, ProcessingTool, Setting, ToolValues, switched_from};

pub struct ToneEqualizer;

/// The operation it drives.
const TONE_EQUALIZER: &str = "toneequal";
/// Its operation's readout, the mask's histogram (decision 19).
pub const MASK_HISTOGRAM: &str = "mask_histogram";
/// Fit zones, its `Compute` end item over that readout (decisions 107 and 137): both of
/// darktable's wands as one change.
pub const FIT_ZONES: &str = "fit_zones";
/// Fit zone shift, the `Compute` end of Zone shift's row: darktable's exposure wand alone.
pub const FIT_ZONE_SHIFT: &str = "fit_zone_shift";
/// Fit zone spread, the `Compute` end of Zone spread's row: darktable's contrast wand alone.
pub const FIT_ZONE_SPREAD: &str = "fit_zone_spread";
/// Show zones, its `View` end item: its operation's view of the mask in grey (decision 107).
pub const ZONES: &str = "zones";
/// Its operation's readout of the zones at places, the pointer's and a fixed one, which
/// Adjust on the photo reads (decision 139).
pub const MASK_AT: &str = "mask_at";
/// Adjust on the photo, its one photo mode (decision 139): the zone under the pointer read,
/// and the tones there raised or lowered with the scroll, darktable's on-photo editing.
pub const ADJUST_ON_THE_PHOTO: &str = "adjust_on_the_photo";
const ZONE_SHIFT: &str = "zone_shift";
const ZONE_SPREAD: &str = "zone_spread";
const FOLLOW_EDGES: &str = "follow_edges";

/// The nine bands, −8 EV to 0 EV of the zones, by their ids, each its label.
pub const BANDS: [&str; 9] = [
    "ev_minus_8",
    "ev_minus_7",
    "ev_minus_6",
    "ev_minus_5",
    "ev_minus_4",
    "ev_minus_3",
    "ev_minus_2",
    "ev_minus_1",
    "ev_0",
];

/// Curve smoothing: darktable's slider for the curve's σ, `s` with σ = √2^(1 + s).
pub const CURVE_SMOOTHING: &str = "curve_smoothing";
/// The zones' filter's passes, a whole number the slider shows without decimals.
pub const SMOOTHING_PASSES: &str = "smoothing_passes";
/// The brightness estimator, its options the operation's choices in the operation's order.
pub const BRIGHTNESS_FROM: &str = "brightness_from";
pub const METHODS: [&str; 7] = [
    "rgb_average",
    "hsl_lightness",
    "hsv_value_rgb_max",
    "rgb_sum",
    "rgb_euclidean_norm",
    "rgb_power_norm",
    "rgb_geometric_mean",
];
/// Preserve details, the zones' filter, its options as the page lists them: darktable's
/// no, averaged EIGF, EIGF, averaged guided filter and guided filter.
pub const PRESERVE_DETAILS: &str = "preserve_details";
pub const FILTERS: [&str; 5] = ["off", "half", "full", "half_guided", "full_guided"];
/// Each of [`FILTERS`] as the operation's choice (`docs/ports/toneequal.md`): no, averaged
/// guided filter, guided filter, averaged EIGF, EIGF, by their index.
const FILTER_VALUES: [u32; 5] = [0, 3, 4, 1, 2];
/// The filters the operation does not port yet (`docs/ports/toneequal.md`, Planned).
const GUIDED_FILTERS: [&str; 2] = ["half_guided", "full_guided"];
/// Every filter: darktable shows the filter's settings with any of them, none without
/// (`show_guiding_controls`).
const FILTERED: [&str; 4] = ["half", "full", "half_guided", "full_guided"];
/// The filters darktable shows the contrast compensation with, those it acts with: the
/// guided filter and EIGF, not their averaged forms (`show_guiding_controls`).
const CONTRASTED: [&str; 2] = ["full", "full_guided"];

/// Each control with the `toneequal` parameter it sets, darktable's name, which is not the
/// control's: the bands' below −2 EV are not their labels (`shadows` is the −4 EV band;
/// `docs/ports/toneequal.md`, Parameters).
pub const PARAMS: [(&str, &str); 18] = [
    (BANDS[0], "noise"),
    (BANDS[1], "ultra_deep_blacks"),
    (BANDS[2], "deep_blacks"),
    (BANDS[3], "blacks"),
    (BANDS[4], "shadows"),
    (BANDS[5], "midtones"),
    (BANDS[6], "highlights"),
    (BANDS[7], "whites"),
    (BANDS[8], "speculars"),
    (CURVE_SMOOTHING, "smoothing"),
    (ZONE_SHIFT, "exposure_boost"),
    (ZONE_SPREAD, "contrast_boost"),
    (BRIGHTNESS_FROM, "method"),
    (PRESERVE_DETAILS, "details"),
    (SMOOTHING_PASSES, "iterations"),
    ("smoothing_size", "blending"),
    (FOLLOW_EDGES, "feathering"),
    ("zone_steps", "quantization"),
];

/// Curve smoothing's transfer function, darktable's `smoothing_callback`: σ = √2^(1 + s),
/// `powf(M_SQRT2_F, 1.0f + s)`, correctly rounded from f64 so every platform binds the
/// same σ, so `s` at 0 is darktable's default, √2, and the slider's ends are the schema's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSmoothing;

impl Transfer for CurveSmoothing {
    fn value(&self, s: f32) -> f32 {
        f64::from(std::f32::consts::SQRT_2).powf(f64::from(1.0 + s)) as f32
    }

    fn derivative(&self, s: f32) -> f32 {
        self.value(s) * std::f32::consts::LN_2 / 2.0
    }
}

/// A band's gain, −2 EV to +2 EV, darktable's default 0.
const fn band(id: &'static str) -> Control {
    Control::number(id, (-2.0, 2.0), 0.01, 0.0, Some(Unit::Ev))
}

/// darktable's hard ranges are the controls', in the units its sliders show; its soft
/// ranges, the rows', lie within them. Every control is named after its parameter. Each
/// step is darktable's, what its slider steps by over its soft range, which a key steps
/// by here.
static CONTROLS: [Control; 18] = [
    band(BANDS[0]),
    band(BANDS[1]),
    band(BANDS[2]),
    band(BANDS[3]),
    band(BANDS[4]),
    band(BANDS[5]),
    band(BANDS[6]),
    band(BANDS[7]),
    band(BANDS[8]),
    // σ = √2^(1 + s), so 0.6306887 to 2.5227547, the schema's range.
    Control::number(CURVE_SMOOTHING, (-2.33, 1.67), 0.01, 0.0, None),
    Control::number(ZONE_SHIFT, (-16.0, 16.0), 0.05, 0.0, Some(Unit::Ev)),
    Control::number(ZONE_SPREAD, (-16.0, 16.0), 0.01, 0.0, Some(Unit::Ev)),
    Control {
        id: BRIGHTNESS_FROM,
        kind: ControlKind::Choice {
            options: &METHODS,
            default: 4,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control {
        id: PRESERVE_DETAILS,
        kind: ControlKind::Choice {
            options: &FILTERS,
            default: 2,
            unported: &GUIDED_FILTERS,
        },
        unit: None,
        unported: false,
    },
    Control::number(SMOOTHING_PASSES, (1.0, 20.0), 1.0, 1.0, None),
    Control::number(
        "smoothing_size",
        (0.01, 100.0),
        0.5,
        5.0,
        Some(Unit::Percent),
    ),
    Control::number(FOLLOW_EDGES, (0.01, 10000.0), 0.5, 1.0, None),
    Control::number("zone_steps", (0.0, 2.0), 0.01, 0.0, Some(Unit::Ev)),
];

/// Zone, the zone Adjust on the photo reads at the place shown, its mean in EV,
/// darktable's cursor label "%+.1f EV" (decision 139); while the pointer is over the bands'
/// graph, the exposure under it there, the mode on or off.
pub const ZONE: &str = "zone";
/// Change, the curve's correction at that zone, EV.
pub const CHANGE: &str = "change";
/// Each readout's one text with a number.
const EV: &str = "ev";

const ZONE_READOUT: ReadoutDef = ReadoutDef {
    id: ZONE,
    texts: &[EV, ReadoutDef::NONE],
    decimals: 1,
    swatch: false,
    mode: Some(ADJUST_ON_THE_PHOTO),
};

const CHANGE_READOUT: ReadoutDef = ReadoutDef {
    id: CHANGE,
    texts: &[EV, ReadoutDef::NONE],
    decimals: 2,
    swatch: false,
    mode: Some(ADJUST_ON_THE_PHOTO),
};

/// Adjust on the photo's button, at the end of its line in each view of the bands.
const ADJUST_BUTTON: End = End::Mode(ModeEnd {
    id: ADJUST_ON_THE_PHOTO,
    icon: ButtonIcon::PickToneEqualizer,
    unported: false,
});

/// Adjust on the photo's cursor (decisions 104 and 139): its photo mode's second door, in
/// the well's Pick group beside the pickers since it reads the photo under the pointer,
/// after Colour Balance's, with no key, as darktable's on-photo editing has none. Its icon
/// is the pipette with an up-down arrow, as its button's.
const ADJUST_ON_THE_PHOTO_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: ADJUST_ON_THE_PHOTO,
        group: CursorGroup::Pick,
        icon: "pick-tone-equalizer",
        key: None,
        order: 800,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    does: CursorDoes::Mode(ADJUST_ON_THE_PHOTO),
    unported: false,
};

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "tone_equalizer",
        tabs: &[
            // One page with no tab strip (decision 137). The bands, as sliders or as
            // darktable's graph of them, a second view of the same controls (decisions 2
            // and 137): `show_as` lists the tab, so the page draws one of them and leaves
            // the other's rows out.
            Tab {
                id: None,
                rows: &[
                    Row::slider(BANDS[0]),
                    Row::slider(BANDS[1]),
                    Row::slider(BANDS[2]),
                    Row::slider(BANDS[3]),
                    Row::slider(BANDS[4]),
                    Row::slider(BANDS[5]),
                    Row::slider(BANDS[6]),
                    Row::slider(BANDS[7]),
                    Row::slider(BANDS[8]),
                    Row::Custom {
                        widget: Widget::Equalizer,
                        controls: &BANDS,
                    },
                    // Adjust on the photo's line under the bands or the graph (decision
                    // 139), the button in both views and Zone and Change before it in the
                    // graph's alone, which they report what it marks.
                    Row::WhenView {
                        view: OpensIn::Sliders,
                        rows: &[Row::Line {
                            start: LineStart::None,
                            readouts: &[],
                            end: &[ADJUST_BUTTON],
                        }],
                    },
                    Row::WhenView {
                        view: OpensIn::Second,
                        rows: &[Row::Line {
                            start: LineStart::None,
                            readouts: &[ZONE_READOUT, CHANGE_READOUT],
                            end: &[ADJUST_BUTTON],
                        }],
                    },
                    Row::soft_slider(CURVE_SMOOTHING, -1.0, 1.0),
                    // Where the bands sit on the photo and how its tones are told apart: an
                    // options group, last, closed at first, the tool's own set-up rather
                    // than what it does to the photo (decision 100). Fit zones, darktable's
                    // two wands as one change, and Show zones, darktable's display of the
                    // exposure mask, the tool's one view (decision 107), are on its header,
                    // so they work with it closed; each wand alone is on its slider.
                    // darktable's `show_guiding_controls`: the filter's rows are hidden
                    // while Preserve details is Off, Zone spread also with the Half
                    // filters.
                    Row::Group(Group {
                        id: "zones",
                        kind: GroupKind::Options,
                        rows: &[
                            // The zones' histogram alone, its warnings with it, in the
                            // sliders' view only: the graph draws the same histogram behind
                            // the bands (decisions 19 and 137).
                            Row::WhenView {
                                view: OpensIn::Sliders,
                                rows: &[Row::Custom {
                                    widget: Widget::ZonesHistogram,
                                    controls: &[],
                                }],
                            },
                            // Each with darktable's wand on its slider: Fit zone shift
                            // and Fit zone spread, one each of the two Fit zones runs.
                            Row::Slider(Slider::new(ZONE_SHIFT).soft(-4.0, 4.0).end(End::Compute(
                                ComputeEnd {
                                    id: FIT_ZONE_SHIFT,
                                    face: Face::Icon(ButtonIcon::Wand),
                                    unported: false,
                                    computed: &[],
                                },
                            ))),
                            Row::When {
                                control: PRESERVE_DETAILS,
                                is: &CONTRASTED,
                                rows: &[Row::Slider(Slider::new(ZONE_SPREAD).soft(-2.0, 2.0).end(
                                    End::Compute(ComputeEnd {
                                        id: FIT_ZONE_SPREAD,
                                        face: Face::Icon(ButtonIcon::Wand),
                                        unported: false,
                                        computed: &[],
                                    }),
                                ))],
                            },
                            Row::Choice {
                                control: PRESERVE_DETAILS,
                                style: ChoiceStyle::List,
                                end: &[],
                            },
                            Row::When {
                                control: PRESERVE_DETAILS,
                                is: &FILTERED,
                                rows: &[
                                    Row::soft_slider("smoothing_size", 1.0, 45.0),
                                    Row::soft_slider(FOLLOW_EDGES, 0.1, 50.0),
                                ],
                            },
                            Row::Choice {
                                control: BRIGHTNESS_FROM,
                                style: ChoiceStyle::List,
                                end: &[],
                            },
                            Row::When {
                                control: PRESERVE_DETAILS,
                                is: &FILTERED,
                                rows: &[
                                    Row::Slider(
                                        Slider::new(SMOOTHING_PASSES).decimals(0).soft(1.0, 5.0),
                                    ),
                                    Row::slider("zone_steps"),
                                ],
                            },
                        ],
                        ends: &[
                            End::Compute(ComputeEnd {
                                id: FIT_ZONES,
                                face: Face::Icon(ButtonIcon::Wand),
                                unported: false,
                                computed: &[],
                            }),
                            End::View(ViewEnd {
                                id: ZONES,
                                operation: TONE_EQUALIZER,
                            }),
                        ],
                    }),
                ],
            },
        ],
        before: &[],
        after: &[],
        main_controls: &["equalizer"],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        // Show as Sliders, checked while the page shows the sliders (decision 137).
        menus: &[MenuItem {
            place: Place::Options,
            section: Section::EDIT,
            order: 200,
            entry: MenuEntry::Action(SHOW_AS_SLIDERS),
        }],
        header: &[],
        toolbar: &[],
        cursors: &[ADJUST_ON_THE_PHOTO_CURSOR],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 2,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/toneequal.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::QuasiLinearRgb,
        output: Line::QuasiLinearRgbSceneReferred,
    }),
    // src/iop/toneequal.c's flags: `IOP_FLAGS_INCLUDE_IN_STYLES`, not `_UNSAFE_COPY`.
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    // Adjust on the photo (decision 139): the zones read at the pointer's place and at a
    // point a click fixes, and the scroll raising or lowering the tones there, darktable's
    // on-photo editing with the module focused.
    adjust: &[AdjustDef {
        id: ADJUST_ON_THE_PHOTO,
        operation: TONE_EQUALIZER,
        view: None,
        gestures: &[Gesture::Click],
        secondary: &[],
        guides: None,
        level_grid: false,
        reads: Some(MASK_AT),
        scroll: true,
    }],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[ShowAsTab {
        tab: ShowAsTab::UNTITLED,
        opens_in: OpensIn::Sliders,
    }],
    // The mask's histogram behind the bands' graph and in the Zones strip, and what Fit
    // zones reads (decision 19).
    readouts: &[OperationReadout {
        id: MASK_HISTOGRAM,
        operation: TONE_EQUALIZER,
    }],
};

/// Every parameter of `toneequal`, each by its control: the tool is darktable's and owns
/// them all.
static OWNS: [Owned; 18] = owns();

const fn owns() -> [Owned; 18] {
    let mut owns = [Owned::new(TONE_EQUALIZER, ""); 18];
    let mut i = 0;
    while i < PARAMS.len() {
        owns[i] = Owned::new(TONE_EQUALIZER, PARAMS[i].1);
        i += 1;
    }
    owns
}

/// The curve's σ for curve smoothing's `s`.
fn smoothing(s: f32) -> f32 {
    CurveSmoothing.value(s)
}

impl ProcessingTool for ToneEqualizer {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Each control off its default sets its parameter: a number as it is, curve
    /// smoothing as σ, the passes as the nearest whole number, a brightness estimator by
    /// its index, a filter by the operation's choice of it.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        PARAMS
            .iter()
            .filter_map(|&(id, param)| {
                let value = match id {
                    BRIGHTNESS_FROM => Value::Choice(values.choice(id)?),
                    PRESERVE_DETAILS => {
                        Value::Choice(*FILTER_VALUES.get(values.choice(id)? as usize)?)
                    }
                    CURVE_SMOOTHING => Value::Float(smoothing(values.number(id)?)),
                    SMOOTHING_PASSES => Value::Int(values.number(id)?.round() as i64),
                    _ => Value::Float(values.number(id)?),
                };
                Some(Setting::new(TONE_EQUALIZER, param, value))
            })
            .collect()
    }

    /// Version 1 planned `toneequal` while a control was off its default, darktable's then
    /// as now, and bound every one that was: such an edit is on, its values as they were;
    /// any other rendered nothing, so it is off, its values dropped (decision 32).
    fn migrate(&self, from: u32, values: ToolValues) -> ToolValues {
        if from >= 2 {
            return values;
        }
        let off = values.off_defaults(&DEFINITION.defaults());
        let rendered = off.values().next().is_some();
        switched_from(values, rendered)
    }

    /// The bands' curve as `toneequal` renders it (decision 31), on the graph's axes: the
    /// correction in EV for the mask's exposure in EV, darktable's fit of the nine gains at
    /// the σ the binding sets, through the curve `apertrust-color` gives the operation's
    /// setup too: at the defaults, darktable's ripple, which the tool on renders. The
    /// panel draws it while the tool is off too, through the values it keeps (decision
    /// 115). `None` where the fit fails.
    fn curve(&self, control: &str, values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        if !BANDS.contains(&control) {
            return None;
        }
        let bands = BANDS.map(|band| value_of(values, band));
        let curve = Curve::new(&bands, sigma(values))?;
        Some(Box::new(move |exposure| {
            curve.ev(f64::from(exposure)) as f32
        }))
    }

    /// The curve's σ, which sets how far a drag on the graph reaches, as darktable's.
    fn curve_width(&self, control: &str, values: &Controls) -> Option<f32> {
        BANDS.contains(&control).then(|| sigma(values))
    }

    /// Adjust on the photo's scroll (decision 139), darktable's `scrolled`: `steps` notches
    /// of darktable's step for `size`, 0.25 EV, 1 EV with Shift or 0.1 EV with the fine key,
    /// at the zone the reading's mean gives, each notch moving the bands by darktable's
    /// `set_new_params_interactive` ([`tone_equalizer::raise`]) in turn, as darktable takes
    /// one notch an event, the graph's drag's rule too, unrounded. The notches up to the
    /// first no curve fits, as darktable refuses that one; nothing where the first is
    /// refused, for no notch or for a reading that is not a number.
    fn gesture(
        &self,
        mode: &str,
        gesture: &OperationGesture,
        _stage: Stage,
        values: &Controls,
        _image: &ImageContext,
    ) -> Option<Controls> {
        let OperationGesture::Scroll {
            reading,
            steps,
            size,
        } = *gesture
        else {
            return None;
        };
        if mode != ADJUST_ON_THE_PHOTO || steps == 0 || !reading.mean.is_finite() {
            return None;
        }
        let first = BANDS.map(|band| value_of(values, band));
        let by = steps.signum() as f32 * notch(size);
        let mut raised = tone_equalizer::raise(&first, reading.mean, by, sigma(values))?;
        for _ in 1..steps.unsigned_abs() {
            match tone_equalizer::raise(&raised, reading.mean, by, sigma(values)) {
                Some(bands) => raised = bands,
                None => break,
            }
        }
        let mut writes = Controls::new();
        for (band, value) in BANDS.into_iter().zip(raised) {
            writes.set(band, ControlValue::Number(value));
        }
        Some(writes)
    }

    /// Adjust on the photo's Zone and Change (decision 139): the zone read at the place
    /// shown, its mean in EV, and the correction the curve through the bands makes there in
    /// EV, darktable's `pixel_correction` as its cursor shows it; a dash while nothing is
    /// read, or the reading is not a number, or no curve fits the bands.
    fn readout(
        &self,
        readout: &str,
        values: &Controls,
        _image: &ImageContext,
        reading: Option<&PlaceStats>,
    ) -> Option<Readout> {
        let zone = reading
            .map(|reading| reading.mean)
            .filter(|mean| mean.is_finite());
        let value = match readout {
            ZONE => zone,
            CHANGE => zone.and_then(|zone| change(values, zone)),
            _ => return None,
        };
        Some(Readout {
            text: if value.is_some() {
                EV
            } else {
                ReadoutDef::NONE
            },
            value,
            swatch: None,
        })
    }

    /// Adjust on the photo's marks (`on_photo::marks`): darktable's exposure cursor at
    /// the pointer and a pin at a fixed point.
    fn marks(
        &self,
        mode: &str,
        values: Option<&Controls>,
        _under_way: Option<&OperationGesture>,
        read: &[PlaceRead],
        _image: &ImageContext,
    ) -> Vec<Mark> {
        if mode != ADJUST_ON_THE_PHOTO {
            return Vec::new();
        }
        on_photo::marks(values, read)
    }

    /// The tool's wands (decisions 107 and 137), darktable's two on the zones' histogram's
    /// 5th and 95th percentiles, each within its control's range: Fit zone shift writes Zone
    /// shift alone, Fit zone spread Zone spread alone, at the Zone shift it holds, and Fit
    /// zones both as one change, Zone shift, then Zone spread from the same reading. Zone
    /// spread is fitted only where Preserve details is a Full option, as darktable's
    /// contrast wand shows only there; elsewhere the mask holds no Zone spread, so the one
    /// kept from a Full option is left out of the solve.
    fn apply(
        &self,
        compute: &str,
        readings: &[(&str, &ReadoutValue)],
        _: &[(&str, f32)],
        values: &Controls,
        _: &ImageContext,
    ) -> Option<Controls> {
        if ![FIT_ZONES, FIT_ZONE_SHIFT, FIT_ZONE_SPREAD].contains(&compute) {
            return None;
        }
        let (_, ReadoutValue::Histogram(histogram)) =
            readings.iter().find(|(id, _)| *id == MASK_HISTOGRAM)?
        else {
            return None;
        };
        let percentiles = [histogram.percentile(0.05)?, histogram.percentile(0.95)?];
        let filter = FILTERS.get(values.choice(PRESERVE_DETAILS) as usize)?;
        let spread_too = CONTRASTED.contains(filter);
        // Zone spread kept from a Full option is not in the mask Off and Half count.
        let spread = if spread_too {
            values.number(ZONE_SPREAD)
        } else {
            0.0
        };
        let compensations = [values.number(ZONE_SHIFT), spread];
        let kind = match *filter {
            "full" => fit::Filter::Eigf,
            "full_guided" => fit::Filter::Guided,
            _ => fit::Filter::Other,
        };
        let feathering = values.number(FOLLOW_EDGES);
        let (shift, spread) = match compute {
            FIT_ZONES => {
                let fitted = fit::fit(percentiles, compensations, spread_too, kind, feathering)?;
                (Some(fitted.shift), fitted.spread)
            }
            FIT_ZONE_SHIFT => (Some(fit::shift(percentiles, compensations)?), None),
            // The row, and so its wand, is not there where Zone spread is hidden.
            _ if !spread_too => return None,
            _ => {
                let fitted = fit::spread(percentiles, compensations, kind, feathering)?;
                (None, Some(fitted))
            }
        };
        let within = |id: &str, value: f32| {
            let range = DEFINITION.range(id)?;
            Some(ControlValue::Number(value.clamp(range.min, range.max)))
        };
        let mut writes = Controls::new();
        if let Some(shift) = shift {
            writes.set(ZONE_SHIFT, within(ZONE_SHIFT, shift)?);
        }
        if let Some(spread) = spread {
            writes.set(ZONE_SPREAD, within(ZONE_SPREAD, spread)?);
        }
        Some(writes)
    }
}

/// One notch of a scroll on the photo, EV: darktable's `scrolled`, 0.25 EV, 1 EV with
/// Shift, 0.1 EV with Ctrl.
fn notch(size: StepSize) -> f32 {
    match size {
        StepSize::Normal => 0.25,
        StepSize::Coarse => 1.0,
        StepSize::Fine => 0.1,
    }
}

/// The correction in EV the curve through the bands makes at the zone `zone`, darktable's
/// `pixel_correction` as its cursor shows it; none where no curve fits them.
fn change(values: &Controls, zone: f32) -> Option<f32> {
    let bands = BANDS.map(|band| value_of(values, band));
    let curve = Curve::new(&bands, sigma(values))?;
    Some(curve.ev(f64::from(zone)) as f32)
}

/// The curve's σ while the controls hold `values`, as the binding sets it.
fn sigma(values: &Controls) -> f32 {
    smoothing(value_of(values, CURVE_SMOOTHING))
}

/// A band's or curve smoothing's value in `values`; its default, 0, where they hold none.
fn value_of(values: &Controls, control: &str) -> f32 {
    match values.get(control) {
        Some(ControlValue::Number(value)) => *value,
        _ => 0.0,
    }
}

mod fit;
mod on_photo;

#[cfg(test)]
mod tests;
