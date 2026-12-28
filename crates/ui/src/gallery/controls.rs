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

//! The controls: buttons, the rocker and the header slots, sliders with their markers,
//! warnings and curves, a graph's points, choices and collapsible groups.

use std::ops::RangeInclusive;

use egui::{Color32, RichText, Sense, Stroke, Ui, pos2, vec2};

use crate::Icon;
use crate::components::{
    ActionRow, Button, ButtonState, Checkbox, Choice, ChoiceAction, ChoiceStyle, CollapsibleGroup,
    CurvePoint, EndItem, IconButton, Mark, PlainGroup, Quad, ReadoutRow, Rocker, RockerForm,
    Section, SectionAction, Segmented, ShowAs, ShownAs, SliderAction, SliderCurve, SliderRow, Slot,
    Swatch, SwatchFill, Swatches, Switch, ToggleRow, ToolButton, Track,
};
use crate::popup::{Entry, Item};
use crate::theme::Theme;

use super::curves::{agx_curve, colour_wheels, curves, equalizers, hue_curve, sigmoid_curve};
use super::{DEGREES, Demo, EV, ISO, KELVIN, PERCENT};

/// Each state of the three pressable controls side by side, pinned with their `state`
/// (`docs/gui.md`, Checkboxes, text buttons and icon buttons): a column a state, a row a
/// control, then an icon toggle's own looks. The live ones are under Controls. Short words,
/// so the five states fit the snapshots' width.
pub(super) fn button_states(ui: &mut Ui, t: &Theme) {
    const COLUMN: f32 = 84.0;
    let label = |ui: &mut Ui, text: &str| {
        ui.allocate_ui(vec2(COLUMN, t.sizes.control), |ui| {
            ui.set_width(COLUMN);
            ui.label(RichText::new(text).color(t.colors.text_secondary));
        });
    };
    let row = |ui: &mut Ui, name: &str, cell: &mut dyn FnMut(&mut Ui, ButtonState)| {
        ui.push_id(name, |ui| {
            ui.horizontal(|ui| {
                label(ui, name);
                for state in ButtonState::ALL {
                    ui.allocate_ui(vec2(COLUMN, t.sizes.toolbar - 14.0), |ui| {
                        ui.set_width(COLUMN);
                        ui.push_id(state, |ui| cell(ui, state));
                    });
                }
            });
        });
    };
    ui.horizontal(|ui| {
        label(ui, "");
        for state in ButtonState::ALL {
            label(ui, &format!("{state:?}"));
        }
    });
    for ticked in [false, true] {
        let name = if ticked { "Ticked" } else { "Unticked" };
        row(ui, name, &mut |ui, state| {
            let mut on = ticked;
            Checkbox::new(&mut on, "Guides").state(state).show(ui);
        });
    }
    // The switch of a boolean's row, the track and its knob in each state.
    for on in [false, true] {
        let name = if on { "Switch on" } else { "Switch off" };
        row(ui, name, &mut |ui, state| {
            let mut on = on;
            Switch::new(&mut on, "Guides").state(state).show(ui);
        });
    }
    row(ui, "Button", &mut |ui, state| {
        Button::new("Close").state(state).show(ui);
    });
    row(ui, "Primary", &mut |ui, state| {
        Button::new("Export").primary(true).state(state).show(ui);
    });
    // The Export tool's button where it cannot run: centred, a row high, drawn disabled yet
    // a stop for the keyboard, its reason its tooltip.
    row(ui, "Held off", &mut |ui, state| {
        Button::new("Export")
            .primary(true)
            .centred(true)
            .held_off(true)
            .tip("Fix the path first.")
            .width(72.0)
            .height(crate::theme(ui.ctx()).sizes.row)
            .state(state)
            .show(ui);
    });
    row(ui, "Quiet", &mut |ui, state| {
        ToolButton::new("Reset")
            .icon(Icon::Reset)
            .state(state)
            .show(ui);
    });
    row(ui, "Icon button", &mut |ui, state| {
        IconButton::new(Icon::Reset, "Reset Exposure")
            .state(state)
            .show(ui);
    });
    // A toggle: off, on with its filled form, and on under the pointer; a picker on, its
    // filled pipette; on in `accent_text`, never on a plate (decision 81).
    ui.horizontal(|ui| {
        label(ui, "Icon toggle");
        let toggles = [
            (
                "Proof margin, off",
                Icon::ProofMargin,
                false,
                ButtonState::Rest,
            ),
            (
                "Proof margin, on",
                Icon::ProofMargin,
                true,
                ButtonState::Rest,
            ),
            (
                "Proof margin, on, hover",
                Icon::ProofMargin,
                true,
                ButtonState::Hover,
            ),
            ("Picker, on", Icon::Pick, true, ButtonState::Rest),
        ];
        for (name, icon, on, state) in toggles {
            ui.allocate_ui(vec2(COLUMN, t.sizes.toolbar - 14.0), |ui| {
                ui.set_width(COLUMN);
                IconButton::new(icon, name)
                    .size(28.0)
                    .toggled(on)
                    .state(state)
                    .show(ui);
            });
        }
    });
    ui.label(
        RichText::new(
            "Icon toggle: off; on, its filled form; on under the pointer; a picker on, its \
             filled form too. No plate in any state.",
        )
        .color(t.colors.text_secondary),
    );
}

/// A state column's width in the pinned-states rows.
const STATE_COLUMN: f32 = 84.0;

/// `text` in a state column's cell, as the rows' names and the states' are.
fn state_label(ui: &mut Ui, t: &Theme, text: &str) {
    ui.allocate_ui(vec2(STATE_COLUMN, t.sizes.control), |ui| {
        ui.set_width(STATE_COLUMN);
        ui.label(RichText::new(text).color(t.colors.text_secondary));
    });
}

/// The pinned-states rows' header: an empty cell over the rows' names, then each state's.
fn state_header(ui: &mut Ui, t: &Theme) {
    ui.horizontal(|ui| {
        state_label(ui, t, "");
        for state in ButtonState::ALL {
            state_label(ui, t, &format!("{state:?}"));
        }
    });
}

/// A tool's rocker and a section header's slot (decision 115). First the rocker's three
/// forms in each state, pinned, as the buttons' states: off, on, and fixed, no button, the
/// same in every state. Then headers as wide as the Tools panel: a processing tool's rocker,
/// a click on it turning the tool on and off and never opening it; a tool every photo runs,
/// its rocker fixed; and a utility's icon, a click on it the header's. Every title starts
/// at one edge.
pub(super) fn header_slots(ui: &mut Ui, t: &Theme, demo: &mut ControlsDemo) {
    const COLUMN: f32 = STATE_COLUMN;
    let label = |ui: &mut Ui, text: &str| state_label(ui, t, text);
    state_header(ui, t);
    // Off and no button, as an always-on tool the photo does not run (decision 115).
    for (form, button, name) in [
        (RockerForm::Off, true, "Rocker off"),
        (RockerForm::On, true, "Rocker on"),
        (RockerForm::Fixed, true, "Rocker fixed"),
        (RockerForm::Off, false, "Off, no button"),
    ] {
        ui.push_id(name, |ui| {
            ui.horizontal(|ui| {
                label(ui, name);
                for state in ButtonState::ALL {
                    ui.allocate_ui(vec2(COLUMN, t.sizes.section_header), |ui| {
                        ui.set_width(COLUMN);
                        ui.push_id(state, |ui| {
                            Rocker::new(form, "Apply Vignetting")
                                .button(button)
                                .state(state)
                                .show(ui)
                        });
                    });
                }
            });
        });
    }
    ui.add_space(t.spacing.m);
    let width = t.sizes.tools_panel;
    ui.push_id("header slots", |ui| {
        ui.allocate_ui(vec2(width, 0.0), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let form = if demo.rocker_on {
                RockerForm::On
            } else {
                RockerForm::Off
            };
            let vignetting = Section::new("Vignetting", demo.slot_open[0])
                .edits()
                .reset(false)
                .slot(Slot::Rocker(Rocker::new(form, "Apply Vignetting")))
                .show(ui, |_| {});
            Section::new("Exposure", false)
                .edits()
                .reset(false)
                .slot(Slot::Rocker(Rocker::new(
                    RockerForm::Fixed,
                    "Apply Exposure",
                )))
                .show(ui, |_| {});
            let history = Section::new("History", demo.slot_open[1])
                .utility_reset("Reset edit")
                .reset(false)
                .slot(Slot::Icon(Icon::History))
                .show(ui, |_| {});
            for (i, out) in [vignetting, history].into_iter().enumerate() {
                for action in out.actions {
                    match action {
                        SectionAction::Toggle => demo.slot_open[i] = !demo.slot_open[i],
                        SectionAction::Rocker => demo.rocker_on = !demo.rocker_on,
                        _ => {}
                    }
                }
            }
        });
    });
}

/// The rocker with Accent colour on rockers on ([`Rocker::accent`]): the On rocker's paddle
/// in the accent in each state, I on it in `text_on_accent`, the Off and Fixed forms the
/// same as ever, and a processing tool's header as it then reads. Not in the gallery's pages,
/// which show the rocker as it is by default; photographed alone (`tests/rocker.rs`).
pub(super) fn accent_rockers(ui: &mut Ui, t: &Theme) {
    const COLUMN: f32 = STATE_COLUMN;
    let label = |ui: &mut Ui, text: &str| state_label(ui, t, text);
    state_header(ui, t);
    for (form, name) in [
        (RockerForm::On, "Rocker on"),
        (RockerForm::Off, "Rocker off"),
        (RockerForm::Fixed, "Rocker fixed"),
    ] {
        ui.push_id(name, |ui| {
            ui.horizontal(|ui| {
                label(ui, name);
                for state in ButtonState::ALL {
                    ui.allocate_ui(vec2(COLUMN, t.sizes.section_header), |ui| {
                        ui.set_width(COLUMN);
                        ui.push_id(state, |ui| {
                            Rocker::new(form, "Apply Vignetting")
                                .accent(true)
                                .state(state)
                                .show(ui)
                        });
                    });
                }
            });
        });
    }
    ui.add_space(t.spacing.m);
    let width = t.sizes.tools_panel;
    ui.push_id("accent header", |ui| {
        ui.allocate_ui(vec2(width, 0.0), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            Section::new("Vignetting", false)
                .edits()
                .reset(false)
                .slot(Slot::Rocker(
                    Rocker::new(RockerForm::On, "Apply Vignetting").accent(true),
                ))
                .show(ui, |_| {});
        });
    });
}

/// Exposure, −4 to +4 EV, at its minimum, its default and its maximum, the marker in use
/// whole and flush at the track's ends, and once more for the tests to drag.
pub(super) fn slider_markers(ui: &mut Ui, demo: &mut ControlsDemo) {
    let names = [
        "Exposure, at its minimum",
        "Exposure, at its default",
        "Exposure, at its maximum",
        "Exposure, dragged",
    ];
    // Ids of their own, apart from the controls' Exposure.
    ui.push_id("slider markers", |ui| {
        for (value, name) in demo.markers.iter_mut().zip(names) {
            let action = SliderRow::new("Exposure", *value, -4.0..=4.0)
                .name(name)
                .step(0.01)
                .decimals(2)
                .unit(EV)
                .show(ui);
            if let Some(
                SliderAction::Set { value: set, .. } | SliderAction::Cancel { value: set },
            ) = action
            {
                *value = set;
            }
        }
    });
}

/// A graph's point in each of its states, each on a graph's ground with a bar up to it and
/// the line through it: at rest, under the pointer, dragged (and so chosen), chosen,
/// chosen in a focused graph, and at rest in a disabled one, dimmed as the graphs dim it.
pub(super) fn curve_points(ui: &mut Ui, t: &Theme) {
    const COLUMN: f32 = 84.0;
    let chosen = CurvePoint {
        chosen: true,
        lit: true,
        ..CurvePoint::default()
    };
    let states = [
        ("At rest", CurvePoint::default(), true),
        (
            "Hovered",
            CurvePoint {
                hovered: true,
                ..CurvePoint::default()
            },
            true,
        ),
        (
            "Dragged",
            CurvePoint {
                dragged: true,
                ..chosen
            },
            true,
        ),
        ("Chosen", chosen, true),
        (
            "Focused",
            CurvePoint {
                focused: true,
                ..chosen
            },
            true,
        ),
        ("Disabled", CurvePoint::default(), false),
    ];
    ui.horizontal(|ui| {
        for (name, point, enabled) in states {
            ui.vertical(|ui| {
                ui.set_width(COLUMN);
                let (ground, _) =
                    ui.allocate_exact_size(vec2(COLUMN, 2.0 * t.sizes.row), Sense::hover());
                let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.6) };
                let painter = ui.painter();
                painter.rect_filled(ground, 0.0, t.colors.sunken);
                let centre = ground.center();
                painter.line_segment(
                    [pos2(centre.x, ground.bottom()), centre],
                    Stroke::new(t.sizes.curve_bar, fade(t.colors.slider_fill)),
                );
                painter.hline(
                    ground.x_range(),
                    centre.y,
                    Stroke::new(t.sizes.curve_line, fade(t.colors.text)),
                );
                point.paint(painter, centre, t, fade);
                ui.label(RichText::new(name).color(t.colors.text_secondary));
            });
        }
    });
}

/// Rotate and Perspective's sliders on darktable's curves: Focal length on its log curve,
/// 1 to 2000 mm, its track over 10 to 1000, and Aspect adjust on the tool's own
/// `log2_curve`, 0.5 to 2, each at its default, so 1 sits at the track's middle.
pub(super) fn slider_curves(ui: &mut Ui, t: &Theme, demo: &mut ControlsDemo) {
    ui.push_id("slider curves", |ui| {
        ui.set_width(296.0);
        let [focal, aspect] = &mut demo.curves;
        let action = SliderRow::new("Focal length", *focal, 1.0..=2000.0)
            .soft_range(10.0..=1000.0)
            .decimals(0)
            .curve(SliderCurve::Log10)
            .show(ui);
        if let Some(SliderAction::Set { value, .. } | SliderAction::Cancel { value }) = action {
            *focal = value;
        }
        let action = SliderRow::new("Aspect adjust", *aspect, 0.5..=2.0)
            .decimals(2)
            .curve(SliderCurve::Custom {
                set: log2_set,
                get: log2_get,
            })
            .show(ui);
        if let Some(SliderAction::Set { value, .. } | SliderAction::Cancel { value }) = action {
            *aspect = value;
        }
    });
    ui.label(
        RichText::new(
            "A log track spends its first tenth on the span's first thousandth; a key steps \
             it by about 3% of its value.",
        )
        .color(t.colors.text_secondary),
    );
}

/// darktable's rotate and perspective's `log2_curve` (`ashift.c`), SET, as its tool
/// restates it.
fn log2_set(position: f32) -> f32 {
    (position * 1.5 + 0.5).log2() / 2.0 + 0.5
}

/// Its GET, the exponent in double as darktable's.
fn log2_get(place: f32) -> f32 {
    (((f64::from(place) * 2.0 - 1.0) as f32).exp2() - 0.5) / 1.5
}

/// A slider's warning end item (decision 107), as AgX's toe and shoulder power have them:
/// one on, its sign in the quad's place before the value, and one off, its place kept, so
/// the two values line up.
pub(super) fn slider_warnings(ui: &mut Ui, t: &Theme) {
    ui.push_id("slider warnings", |ui| {
        ui.set_width(296.0);
        let message = "Shoulder power cannot be applied because the curve has lost its S shape.";
        for (label, warning) in [("Shoulder power", Some(message)), ("Toe power", None)] {
            SliderRow::new(label, 3.3, 0.0..=10.0)
                .soft_range(1.0..=5.0)
                .decimals(2)
                .warning(warning)
                .show(ui);
        }
    });
    ui.label(
        RichText::new(
            "A warning in the quad's place, in the warning colour while the tool's check \
             reports it; its place is kept while it is off, so the value never moves.",
        )
        .color(t.colors.text_secondary),
    );
}

/// The painted tracks White Balance's rows use: Temperature from blue to amber, and Tint from
/// green to magenta, neutral where 0 sits on its track, each enabled and disabled.
pub(super) fn slider_tracks(ui: &mut Ui, t: &Theme) {
    ui.push_id("slider tracks", |ui| {
        ui.set_width(296.0);
        let (low, high) = (-84.0, 200.0);
        let neutral = (-low / (high - low)) as f32;
        for enabled in [true, false] {
            ui.push_id(enabled, |ui| {
                SliderRow::new("Temperature", 5139.0, 1901.0..=25000.0)
                    .decimals(0)
                    .unit(KELVIN)
                    .track(Track::temperature())
                    .no_fill()
                    .enabled(enabled)
                    .show(ui);
                SliderRow::new("Tint", 3.0, low..=high)
                    .decimals(0)
                    .track(Track::tint(neutral))
                    .no_fill()
                    .enabled(enabled)
                    .show(ui);
            });
        }
    });
    ui.label(
        RichText::new(
            "Colour tracks painted with the effect: blue to amber, and green to magenta.",
        )
        .color(t.colors.text_secondary),
    );
}

/// A slider's sample state.
#[derive(Clone, Debug)]
struct DemoSlider {
    value: f64,
    default: f64,
    mark: Mark,
    /// The value and mark before a popup's live changes, which a cancel puts back.
    before: Option<(f64, Mark)>,
}

impl DemoSlider {
    fn new(value: f64, default: f64, mark: Mark) -> Self {
        DemoSlider {
            value,
            default,
            mark,
            before: None,
        }
    }

    fn apply(&mut self, action: SliderAction) {
        match action {
            SliderAction::Set { value, done } => {
                if !done {
                    self.before.get_or_insert((self.value, self.mark));
                } else {
                    self.before = None;
                }
                self.value = value;
                self.mark = Mark::Kept;
            }
            SliderAction::Cancel { value } => {
                let (_, mark) = self.before.take().unwrap_or((value, self.mark));
                self.value = value;
                self.mark = mark;
            }
            SliderAction::Reset => {
                self.value = self.default;
                self.mark = Mark::None;
            }
            SliderAction::ToggleKeep => {
                self.mark = if self.mark == Mark::Kept {
                    Mark::None
                } else {
                    Mark::Kept
                };
            }
            SliderAction::Quad | SliderAction::Picker(_) => {}
        }
    }
}

/// A sample slider: its label, full name, range, step, decimal places and unit, the
/// message that writes a value with it. Its sign follows from its range.
type DemoRow = (
    &'static str,
    &'static str,
    RangeInclusive<f64>,
    f64,
    usize,
    Option<&'static str>,
);

/// White Balance's modes, and colour calibration's illuminants as darktable names them.
/// Custom is no mode: what Mode's box shows while the light matches none (decision 2).
const WHITE_BALANCE_MODES: [&str; 3] = ["As shot", "Camera reference", "Daylight"];
const ILLUMINANTS: [&str; 4] = [
    "Daylight",
    "Black body",
    "Fluorescent F11 (narrow tri-band)",
    "Custom",
];

#[expect(
    clippy::too_many_lines,
    reason = "one gallery demo, a sample of each state"
)]
pub(super) fn controls(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let rows: [DemoRow; 9] = [
        ("Exposure", "Exposure", -4.0..=4.0, 0.01, 2, Some(EV)),
        (
            "Contrast",
            "Contrast",
            -100.0..=100.0,
            1.0,
            0,
            Some(PERCENT),
        ),
        (
            "Brightness",
            "Brightness",
            -100.0..=100.0,
            1.0,
            0,
            Some(PERCENT),
        ),
        (
            "Temperature",
            "Temperature",
            2000.0..=12000.0,
            50.0,
            0,
            Some(KELVIN),
        ),
        ("Hue", "Shadows hue", 0.0..=360.0, 1.0, 0, Some(DEGREES)),
        (
            "Saturation",
            "Saturation, at its minimum",
            -100.0..=100.0,
            1.0,
            0,
            Some(PERCENT),
        ),
        (
            "Highlights",
            "Highlights, at its maximum",
            -100.0..=100.0,
            1.0,
            0,
            Some(PERCENT),
        ),
        (
            "Pivot",
            "Contrast pivot, disabled",
            1.0..=50.0,
            0.1,
            1,
            Some(PERCENT),
        ),
        (
            "Coarseness",
            "Grain coarseness",
            20.0..=6400.0,
            1.0,
            0,
            Some(ISO),
        ),
    ];
    for (i, (label, name, range, step, decimals, unit)) in rows.into_iter().enumerate() {
        let sample = &demo.controls.sliders[i];
        let mut row = SliderRow::new(label, sample.value, range)
            .name(name)
            .promise("The control's promise: what it changes and what it keeps. 0 = untouched.")
            .step(step)
            .decimals(decimals)
            .mark(sample.mark);
        if let Some(unit) = unit {
            row = row.unit(unit);
        }
        row = match i {
            0 => row.before_match(0.0),
            3 => row.track(Track::temperature()).no_fill().quad(Quad {
                icon: Icon::Pick,
                name: "Pick a neutral on the photo",
                active: demo.controls.picking,
                enabled: true,
                tip: None,
                shows: false,
            }),
            4 | 8 => row.no_fill(),
            7 => row.no_fill().enabled(false),
            _ => row,
        };
        if let Some(action) = row.show(ui) {
            if action == SliderAction::Quad {
                demo.controls.picking = !demo.controls.picking;
            }
            demo.controls.sliders[i].apply(action);
            demo.last = format!("{name}: {action:?}");
        }
    }
    ui.label(RichText::new(format!("Last action: {}", demo.last)).color(t.colors.text_secondary));
    ui.add_space(t.spacing.s);
    ui.horizontal(|ui| {
        IconButton::new(Icon::Wand, "Auto").show(ui);
        IconButton::new(Icon::Reset, "Reset Exposure")
            .shortcut("Ctrl+R")
            .show(ui);
        IconButton::new(Icon::Presets, "Exposure presets").show(ui);
        IconButton::new(Icon::Options, "Scopes options").show(ui);
        IconButton::new(Icon::Pick, "Picking")
            .toggled(true)
            .show(ui);
        IconButton::new(Icon::Undo, "Undo, nothing to undo")
            .enabled(false)
            .show(ui);
        ui.add_space(t.spacing.l);
        if let Some(i) = Segmented::new("Scale", &["Linear", "Log"], demo.controls.scale).show(ui) {
            demo.controls.scale = i;
        }
    });
    ui.add_space(t.spacing.s);
    // Dropdown rows, Boxed as everywhere but tool panels; then the same rows Blended, as
    // tool panels draw them, at the Tools panel's width under a slider row whose value
    // their options end with, stacked as a section stacks rows.
    ui.push_id("boxed", |ui| {
        choices(ui, t, &mut demo.controls, ChoiceStyle::Boxed)
    });
    ui.add_space(t.spacing.s);
    let column = t.sizes.tools_panel - 2.0 * t.spacing.l;
    ui.push_id("blended", |ui| {
        ui.allocate_ui(vec2(column, t.sizes.row), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            SliderRow::new("Exposure", 0.42, -4.0..=4.0)
                .name("Exposure, over the blended rows")
                .decimals(2)
                .unit(EV)
                .show(ui);
            choices(ui, t, &mut demo.controls, ChoiceStyle::Blended);
        });
    });
    ui.add_space(t.spacing.s);
    // A segmented row in a tool: the options across the width, with no label.
    if let Some(i) = Segmented::new(
        "Retouch tool",
        &["Heal", "Clone", "AI erase"],
        demo.controls.tool,
    )
    .full_width()
    .show(ui)
    {
        demo.controls.tool = i;
    }
    // A segmented row with an option disabled, its reason the tooltip: an edit from a raw
    // holding Automatic on an image that is not one, Manual still to choose; then, with
    // Manual chosen there, nothing left to choose: it stays as drawn anywhere, only
    // Automatic disabled.
    let automatic = [(1, "Automatic needs a raw photo's histogram")];
    if let Some(i) = Segmented::new(
        "Mode, pasted",
        &["Manual", "Automatic"],
        demo.controls.exposure_mode,
    )
    .full_width()
    .promise("Manual sets the exposure by hand.")
    .disabled_options(&automatic)
    .show(ui)
    {
        demo.controls.exposure_mode = i;
    }
    Segmented::new("Mode, not a raw", &["Manual", "Automatic"], 0)
        .full_width()
        .disabled_options(&automatic)
        .show(ui);
    // The Show as switch at a tab strip's end, live, then drawn disabled on a tab with one
    // view, still showing the view the other tab chose.
    let column = t.sizes.tools_panel - 2.0 * t.spacing.l;
    let (strip, _) = ui.allocate_exact_size(vec2(column, t.sizes.row), Sense::hover());
    if let Some(shown) = ShowAs::new(demo.controls.shown_as).show(ui, strip) {
        demo.controls.shown_as = shown;
    }
    let (strip, _) = ui.allocate_exact_size(vec2(column, t.sizes.row), Sense::hover());
    ShowAs::new(demo.controls.shown_as)
        .enabled(false)
        .show(ui, strip);
    // A boolean's row, live with the photo's value after its label, and disabled off and
    // on, as on a photo that records no camera bias.
    if let Some(on) = ToggleRow::new("Use camera bias", demo.controls.camera_bias)
        .name("Use the camera's exposure bias")
        .value("−⅔ EV")
        .promise("Undoes the exposure compensation set on the camera.")
        .show(ui)
    {
        demo.controls.camera_bias = on;
    }
    ToggleRow::new("Use camera bias", true)
        .name("Use the camera's exposure bias, no bias recorded")
        .enabled(false)
        .show(ui);
    ToggleRow::new("Use camera bias", false)
        .name("Use the camera's exposure bias, none recorded")
        .enabled(false)
        .show(ui);
    // An action row, live, and disabled as an action is until what it runs is built.
    if ActionRow::new("Set from above")
        .name("Set the primaries after tone mapping from above")
        .promise("Set parameters to completely reverse primaries modifications.")
        .show(ui)
    {
        demo.last = "Set from above: run".to_owned();
    }
    ActionRow::new("Auto tune levels")
        .promise("Set black and white relative exposure using the selected area.")
        .enabled(false)
        .show(ui);
    // A readout row, with its value and with none yet, as Exposure's computed EC.
    ReadoutRow::new("Computed EC", Some(0.83))
        .promise("What exposure correction has actually been used.")
        .signed(true)
        .unit("unit-ev-value")
        .show(ui);
    ReadoutRow::new("Computed EC", None).show(ui);
    groups(ui, demo);
    let colour = |rgb: u32| {
        let [_, r, g, b] = rgb.to_be_bytes();
        SwatchFill::Color(Color32::from_rgb(r, g, b))
    };
    let swatches = [
        Swatch {
            name: "Red",
            fill: colour(0xD9534F),
        },
        Swatch {
            name: "Orange",
            fill: colour(0xD98A4F),
        },
        Swatch {
            name: "Yellow",
            fill: colour(0xD9B44F),
        },
        Swatch {
            name: "Green",
            fill: colour(0x8CC152),
        },
        Swatch {
            name: "Aqua",
            fill: colour(0x4FC1C1),
        },
        Swatch {
            name: "Blue",
            fill: colour(0x4F7BD9),
        },
        Swatch {
            name: "Purple",
            fill: colour(0x8A5FD1),
        },
        Swatch {
            name: "Magenta",
            fill: colour(0xC25FA8),
        },
        Swatch {
            name: "Custom",
            fill: SwatchFill::Spectrum,
        },
    ];
    if let Some(i) = Swatches::new("Colour range", &swatches, demo.controls.range).show(ui) {
        demo.controls.range = i;
    }
    ui.add_space(t.spacing.s);
    curves(ui, t, demo);
    ui.add_space(t.spacing.l);
    equalizers(ui, t, demo);
    ui.add_space(t.spacing.l);
    hue_curve(ui, t, demo);
    ui.add_space(t.spacing.l);
    colour_wheels(ui, t, demo);
    ui.add_space(t.spacing.l);
    agx_curve(ui, t);
    ui.add_space(t.spacing.l);
    sigmoid_curve(ui, t);
}

/// A slider in a collapsible group: its label, full name, range, decimal places and
/// unit, the message that writes a value with it.
type GroupRow = (
    &'static str,
    &'static str,
    RangeInclusive<f64>,
    usize,
    Option<&'static str>,
);

/// Collapsible groups as darktable's modules have them, two sliders each: AgX's Advanced
/// curve parameters and Look, and Lens correction's Manual vignette correction.
/// Dropdown rows in `style`: one listing an option it cannot choose, as darktable's options
/// that are not ported, a preset row with a picker before its option, showing Custom while
/// none of its options is chosen, one disabled, and in narrow columns one whose widest
/// illuminant does not fit beside its label, so the label and the option share the line,
/// each cut at its end, and narrower still share less. Blended, as in a tool panel, the
/// controls have the kept marker, the first kept, and the preset row, which stores
/// nothing, has none.
fn choices(ui: &mut Ui, t: &Theme, demo: &mut ControlsDemo, style: ChoiceStyle) {
    let blended = style == ChoiceStyle::Blended;
    let marked = |row: Choice<'static>, mark: Mark| {
        if blended { row.mark(mark) } else { row }
    };
    let adaptation = Choice::new(
        "Adaptation",
        &["CAT16", "Bradford", "XYZ scaling", "None"],
        demo.adaptation,
    )
    .name("Chromatic adaptation")
    .promise("How the photo's white is carried to the display's.")
    // Each option's own tooltip in the list (decision 88).
    .option_tips(&[
        "The most robust and accurate",
        "Consistent with ICC v4",
        "A simple scaling in XYZ",
    ])
    .disabled_options(&[3], "Coming in a later version")
    .style(style);
    match marked(adaptation, demo.adaptation_mark).show(ui) {
        Some(ChoiceAction::Set(i)) => demo.adaptation = i,
        Some(ChoiceAction::ToggleKeep) => {
            demo.adaptation_mark = if demo.adaptation_mark == Mark::Kept {
                Mark::None
            } else {
                Mark::Kept
            };
        }
        Some(
            ChoiceAction::Quad
            | ChoiceAction::Typed(_)
            | ChoiceAction::End(..)
            | ChoiceAction::Picked(_),
        )
        | None => {}
    }
    match Choice::new("Mode", &WHITE_BALANCE_MODES, demo.mode)
        .name("White balance mode")
        .none_chosen("Custom")
        // The camera's presets under their heading, as White Balance's Light lists them.
        .heading_before(2, "Fujifilm X-T5")
        .quad(Quad {
            icon: Icon::Pick,
            name: "Pick a neutral on the photo",
            active: demo.picking,
            enabled: true,
            tip: None,
            shows: false,
        })
        .style(style)
        .show(ui)
    {
        Some(ChoiceAction::Set(i)) => demo.mode = Some(i),
        Some(ChoiceAction::Quad) => demo.picking = !demo.picking,
        Some(
            ChoiceAction::ToggleKeep
            | ChoiceAction::Typed(_)
            | ChoiceAction::End(..)
            | ChoiceAction::Picked(_),
        )
        | None => {}
    }
    // A list that takes typed text, as Crop's Aspect: a ratio typed as x:y, shown as
    // Custom, or refused, the value in its error state while the row has the focus.
    let refused = demo
        .aspect_refused
        .then_some("Invalid ratio format. It should be \"number:number\"");
    match Choice::new("Aspect", &ASPECTS, demo.aspect)
        .name("Crop aspect")
        .none_chosen(&demo.aspect_typed)
        .typed(refused)
        .end(vec![EndItem::Either {
            icons: [Icon::Landscape, Icon::Portrait],
            states: ["Landscape", "Portrait"],
            name: "Flip crop orientation between horizontal and vertical",
            promise: None,
            on: Some(demo.aspect_portrait),
            enabled: true,
        }])
        .style(style)
        .show(ui)
    {
        Some(ChoiceAction::End(0, _)) => demo.aspect_portrait = !demo.aspect_portrait,
        Some(ChoiceAction::Set(i)) => {
            demo.aspect = Some(i);
            demo.aspect_refused = false;
        }
        Some(ChoiceAction::Typed(text)) => {
            let terms = text
                .split_once(':')
                .and_then(|(d, n)| {
                    Some((d.trim().parse::<u32>().ok()?, n.trim().parse::<u32>().ok()?))
                })
                .filter(|&(d, n)| d > 0 && n > 0);
            demo.aspect_refused = terms.is_none();
            if let Some((d, n)) = terms {
                demo.aspect = None;
                demo.aspect_typed = format!("{d}:{n}");
            }
        }
        Some(
            ChoiceAction::ToggleKeep
            | ChoiceAction::Quad
            | ChoiceAction::End(..)
            | ChoiceAction::Picked(_),
        )
        | None => {}
    }
    let disabled = Choice::new("Adaptation", &["CAT16", "Bradford", "XYZ scaling"], 1)
        .name("Chromatic adaptation, disabled")
        .enabled(false)
        .style(style);
    marked(disabled, Mark::None).show(ui);
    for (width, name) in [(240.0, "Illuminant"), (160.0, "Illuminant, cut")] {
        ui.allocate_ui(vec2(width, t.sizes.row), |ui| {
            let row = Choice::new("Illuminant", &ILLUMINANTS, 2)
                .name(name)
                .style(style);
            marked(row, Mark::None).show(ui)
        });
    }
}

const GROUPS: [(&str, [GroupRow; 2]); 3] = [
    (
        "Advanced curve parameters",
        [
            (
                "Shoulder start",
                "Shoulder start",
                0.0..=100.0,
                2,
                Some(PERCENT),
            ),
            (
                "Target white",
                "Target white",
                50.0..=100.0,
                2,
                Some(PERCENT),
            ),
        ],
    ),
    (
        "Look",
        [
            ("Slope", "Look slope", 0.0..=2.0, 2, None),
            ("Lift", "Look lift", -0.5..=0.5, 2, None),
        ],
    ),
    (
        "Manual vignette correction",
        [
            (
                "Strength",
                "Manual vignette strength",
                0.0..=100.0,
                0,
                Some(PERCENT),
            ),
            (
                "Radius",
                "Manual vignette radius",
                0.0..=100.0,
                0,
                Some(PERCENT),
            ),
        ],
    ),
];

/// A plain group holding its row, then collapsible groups: one closed, one closed with a
/// control in it set, which shows the dot, one open, and one disabled, with nothing behind
/// it yet. A group counts as set the sliders in it off their defaults, as the app reads them
/// from the session's mirror.
fn groups(ui: &mut Ui, demo: &mut Demo) {
    PlainGroup::new("Basic curve parameters").show(ui, |ui| {
        SliderRow::new("Contrast", 3.0, 0.1..=5.0)
            .name("AgX contrast")
            .decimals(2)
            .no_fill()
            .show(ui);
    });
    for (g, (title, rows)) in GROUPS.iter().enumerate() {
        let sliders = &mut demo.controls.group_sliders[2 * g..2 * g + 2];
        let set = sliders.iter().filter(|s| s.value != s.default).count();
        let mut changed = None;
        let toggled = CollapsibleGroup::new(title, demo.controls.groups[g])
            .set(set)
            .show(ui, |ui| {
                for (i, ((label, name, range, decimals, unit), sample)) in
                    rows.iter().zip(sliders.iter()).enumerate()
                {
                    let mut row = SliderRow::new(label, sample.value, range.clone())
                        .name(name)
                        .decimals(*decimals)
                        .no_fill()
                        .mark(sample.mark);
                    if let Some(unit) = unit {
                        row = row.unit(unit);
                    }
                    let action = row.show(ui);
                    if let Some(action) = action {
                        changed = Some((i, action));
                    }
                }
            });
        if let Some((i, action)) = changed {
            sliders[i].apply(action);
            demo.last = format!("{}: {action:?}", rows[i].1);
        }
        if toggled {
            demo.controls.groups[g] = !demo.controls.groups[g];
            demo.last = format!("{title}: toggled");
        }
    }
    // A problem that covers a whole group: a warning button before its chevron.
    let menu = vec![
        Entry::Item(
            Item::new("why", "3 of 12 photos are view-only and keep their fields.").enabled(false),
        ),
        Entry::Separator,
        Entry::Item(Item::new("select", "Select Only Editable Photos")),
    ];
    let out = CollapsibleGroup::new("Content", false)
        .end_warning("3 of 12 photos are view-only and keep their fields", menu)
        .show_with(ui, |_| {});
    if let Some(chosen) = out.chosen {
        demo.last = format!("Content: {chosen}");
    }
    // A group with nothing behind it yet, drawn disabled, as AgX's Show curve is.
    CollapsibleGroup::new("Show curve", false)
        .disabled("Coming in a later version")
        .show(ui, |_| {});
}

/// Crop's Aspect's first options, for the typed list.
const ASPECTS: [&str; 4] = ["Freehand", "Square", "3:2, 35mm", "16:9, HDTV"];

/// The controls' sample values, one of each state the wireframe draws.
#[derive(Clone, Debug)]
pub(super) struct ControlsDemo {
    sliders: Vec<DemoSlider>,
    picking: bool,
    scale: usize,
    adaptation: usize,
    /// The Blended Adaptation's kept marker, as a tool's choice has one.
    adaptation_mark: Mark,
    /// White Balance's Mode, a preset row: none of its options while the light is the
    /// user's own, the box then showing Custom.
    mode: Option<usize>,
    /// Crop's Aspect, a list that takes a typed ratio: the option chosen, else the ratio
    /// typed, and whether the text last typed was refused.
    aspect: Option<usize>,
    aspect_typed: String,
    aspect_refused: bool,
    /// Its frame's way up: portrait, its second state.
    aspect_portrait: bool,
    tool: usize,
    /// Exposure's Mode switch, pasted as Automatic onto an image that is not a raw.
    exposure_mode: usize,
    /// The Show as switch's view.
    shown_as: ShownAs,
    camera_bias: bool,
    /// The collapsible groups ([`GROUPS`]): which are open, and their sliders' values,
    /// two to a group.
    groups: [bool; 3],
    group_sliders: Vec<DemoSlider>,
    range: usize,
    /// The slider markers' rows: Exposure at its minimum, its default, its maximum, and
    /// one for the snapshot tests to drag.
    markers: [f64; 4],
    /// The slider curves' rows: Focal length and Aspect adjust.
    curves: [f64; 2],
    /// The header slots' tool, on or off by its rocker, and the two sections, open or not.
    rocker_on: bool,
    slot_open: [bool; 2],
}

impl Default for ControlsDemo {
    fn default() -> Self {
        ControlsDemo {
            sliders: vec![
                DemoSlider::new(0.42, 0.0, Mark::Auto),
                DemoSlider::new(12.0, 0.0, Mark::Kept),
                DemoSlider::new(0.0, 0.0, Mark::None),
                DemoSlider::new(5600.0, 5600.0, Mark::None),
                DemoSlider::new(215.0, 0.0, Mark::Kept),
                DemoSlider::new(-100.0, 0.0, Mark::None),
                DemoSlider::new(100.0, 0.0, Mark::None),
                DemoSlider::new(18.0, 18.0, Mark::None),
                DemoSlider::new(1600.0, 1600.0, Mark::None),
            ],
            picking: false,
            scale: 0,
            adaptation: 0,
            adaptation_mark: Mark::Kept,
            mode: None,
            aspect: Some(0),
            aspect_typed: String::new(),
            aspect_refused: false,
            aspect_portrait: false,
            tool: 0,
            exposure_mode: 1,
            shown_as: ShownAs::Sliders,
            camera_bias: true,
            groups: [false, false, true],
            group_sliders: vec![
                DemoSlider::new(0.0, 0.0, Mark::None),
                DemoSlider::new(100.0, 100.0, Mark::None),
                DemoSlider::new(1.0, 1.0, Mark::None),
                DemoSlider::new(-0.05, 0.0, Mark::Kept),
                DemoSlider::new(20.0, 0.0, Mark::Kept),
                DemoSlider::new(50.0, 50.0, Mark::None),
            ],
            range: 0,
            markers: [-4.0, 0.0, 4.0, 1.28],
            curves: [28.0, 1.0],
            rocker_on: true,
            slot_open: [false; 2],
        }
    }
}
