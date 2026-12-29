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

//! Controls, what an edit stores, and the sliders that show numbers.

use apertrust_plugin::text;
use serde::{Deserialize, Serialize};

use super::{ControlError, End, Track};
#[cfg(doc)]
use super::{DefinitionError, ProcessingDefinition, Row, TemperatureScale};
use crate::values::ControlValue;

/// What an edit stores for a tool: one value of one kind.
#[derive(Debug, Clone, Copy)]
pub struct Control {
    /// snake_case ASCII and permanent, as the tool's.
    pub id: &'static str,
    pub kind: ControlKind,
    /// A number's unit; `None` for a plain number and every other kind.
    pub unit: Option<Unit>,
    /// Whether its parameter is not ported (decision 29). darktable shows it, so it is a
    /// control, but it takes only its default, as a choice takes no option not ported:
    /// any other value is refused, so no edit stores a value the render ignores and
    /// nothing needs migrating once it is ported. The session reports it unavailable, so
    /// a panel draws it disabled.
    pub unported: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlKind {
    /// A number in `min..=max`. `step` is what a key or a scroll step moves it by; a
    /// command may set any value in the range.
    Number {
        min: f32,
        max: f32,
        step: f32,
        default: f32,
    },
    /// One of `options`, snake_case ids, by index: every option darktable lists
    /// (decision 29). Those its operation does not port are `unported`, by id: the panel
    /// draws them disabled and a value naming one is refused, so the default is never
    /// one.
    Choice {
        options: &'static [&'static str],
        default: u32,
        unported: &'static [&'static str],
    },
    Bool {
        default: bool,
    },
    /// A curve's points, its ends among them, stored and movable like the rest (decision
    /// 31): [`MIN_POINTS`] to [`MAX_POINTS`] of them, each coordinate from 0 to 1, x
    /// increasing from left to right by at least [`MIN_GAP`].
    Points {
        default: &'static [[f32; 2]],
    },
    /// A text of at most `max_bytes` bytes of UTF-8 with no control character, the empty
    /// text among its values (decision 169; `apertrust_plugin::text`): a name chosen from
    /// a list its operation gives ([`apertrust_plugin::Operation::text_choices`]), as Lens
    /// Correction's camera and lens. Nothing is trimmed or normalised, and values compare
    /// byte for byte.
    Text {
        default: &'static str,
        max_bytes: usize,
    },
}

/// The fewest points a curve keeps: its two ends, which are never removed (decision 31).
pub const MIN_POINTS: usize = 2;

/// The most points a curve takes, its ends among them: darktable's RGB curve's 20 nodes
/// (`DT_IOP_RGBCURVE_MAXNODES`).
pub const MAX_POINTS: usize = 20;

/// How close in x two of a curve's points may come: darktable's RGB curve keeps its nodes
/// this far apart (`DT_IOP_RGBCURVE_MIN_X_DISTANCE`), and so does the design system's
/// curve, measuring in f32 as [`ControlKind::Points`] does.
pub const MIN_GAP: f32 = 0.0025;

/// A number's unit, from the closed list the translator has messages for: `unit-<id>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    Ev,
    Percent,
    Degrees,
    Kelvin,
    Pixels,
    /// A film's speed, as darktable's grain shows its coarseness.
    Iso,
    /// A lens's focal length, as darktable's rotate and perspective shows it.
    Millimetres,
    /// A distance to the subject, as darktable's lens correction shows it.
    Metres,
}

impl Unit {
    pub const ALL: [Unit; 8] = [
        Unit::Ev,
        Unit::Percent,
        Unit::Degrees,
        Unit::Kelvin,
        Unit::Pixels,
        Unit::Iso,
        Unit::Millimetres,
        Unit::Metres,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Unit::Ev => "ev",
            Unit::Percent => "percent",
            Unit::Degrees => "degrees",
            Unit::Kelvin => "kelvin",
            Unit::Pixels => "pixels",
            Unit::Iso => "iso",
            Unit::Millimetres => "millimetres",
            Unit::Metres => "metres",
        }
    }
}

/// A number control, or a view's coordinate, as a slider row
/// (`apertrust_ui::components::SliderRow`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slider {
    /// A number control's id, or a coordinate's.
    pub control: &'static str,
    /// Decimals the value shows.
    pub decimals: u8,
    /// darktable's soft range (`dt_bauhaus_slider_set_soft_range`), `(min, max)` in the
    /// control's units, inside its range, or its hard range where it has one: what the
    /// track spans at rest. The control's range stays what a value may hold, so a typed
    /// value, a script or a preset goes beyond it, and the track widens to show it, as
    /// darktable's does. `None` where darktable sets none: the track spans the whole range.
    pub soft: Option<(f32, f32)>,
    /// darktable's hard range, `(min, max)` in the control's units, inside its range, where
    /// darktable's parameters hold more than its slider takes, as White Balance's
    /// coefficients hold what temperature and tint give past the sliders' 8: what a drag,
    /// a key or a typed value reaches, while the control's range stays what a value may
    /// hold. A value beyond it shows as itself, the handle at the track's end, where
    /// darktable's `dt_bauhaus_slider_set` shows the end's value. `None`, as on every
    /// other slider: the control's range.
    pub hard: Option<(f32, f32)>,
    pub track: Track,
    /// Whether the track fills from 0, held to its ends, to the value, as darktable's.
    pub fill: bool,
    /// The item at the row's end, if any, darktable's quad (decision 107): one, as
    /// darktable's is, and a picker, a warning, a mode, a view or a compute with an icon until
    /// the other kinds are drawn there ([`DefinitionError::EndNotDrawn`]).
    pub end: Option<End>,
    /// The row's own words, by an id, where darktable labels the control otherwise in
    /// the mode the row shows for; `None` for the control's own.
    pub label: Option<&'static str>,
    /// Whether its label reads otherwise while the photo is turned a quarter after the
    /// tool (`ToolState::turned`), as darktable swaps its lens shifts' labels: its words
    /// then `tool-<tool>-control-<control>-label-turned` and `-full-turned`
    /// ([`crate::messages::turned`]).
    pub turned: bool,
    /// Where a value sits along the track, darktable's slider curve
    /// (`dt_bauhaus_slider_set_curve`): linear unless darktable gives the slider another.
    pub curve: Curve,
    /// Whether the tooltip ends with the photo's own value, the control's default for it, as
    /// White Balance's "As shot: 5139 K": the words
    /// `tool-<tool>-control-<control>-default-note` ([`crate::messages::default_note`]),
    /// `$value` the default written as the row writes its value, unit included.
    pub default_noted: bool,
    /// darktable's reciprocal step (`dt_bauhaus_slider_set_step_reciprocal`, darktable's
    /// master): a key's step moves `1 / value` by this much, in place of the control's
    /// step, as a temperature in kelvin steps by 1 mired with 1e-6. `None`, as darktable
    /// sets none: the control's step.
    pub step_reciprocal: Option<f32>,
}

impl Slider {
    /// Two decimals, the track over the whole range, plain, with its fill, no end item, the
    /// control's own words, linear.
    pub const fn new(control: &'static str) -> Self {
        Self {
            control,
            decimals: 2,
            soft: None,
            hard: None,
            track: Track::Plain,
            fill: true,
            end: None,
            label: None,
            turned: false,
            curve: Curve::Linear,
            default_noted: false,
            step_reciprocal: None,
        }
    }

    /// Words of the row's own, `words` a snake_case id: one row per mode where darktable
    /// shows one parameter under two labels, as local contrast's `sigma_r` is Contrast
    /// with the bilateral grid and Highlights with the local Laplacian filter, each row
    /// in a [`Row::When`] of its mode ([`crate::messages::row_words`]).
    pub const fn label(mut self, words: &'static str) -> Self {
        self.label = Some(words);
        self
    }

    /// Its label read otherwise while the photo is turned a quarter after the tool
    /// ([`Self::turned`]).
    pub const fn turned(mut self) -> Self {
        self.turned = true;
        self
    }

    pub const fn decimals(mut self, decimals: u8) -> Self {
        self.decimals = decimals;
        self
    }

    /// darktable's soft range, in the control's units ([`Self::soft`]).
    pub const fn soft(mut self, min: f32, max: f32) -> Self {
        self.soft = Some((min, max));
        self
    }

    /// darktable's hard range, in the control's units, inside the control's range
    /// ([`Self::hard`]).
    pub const fn hard(mut self, min: f32, max: f32) -> Self {
        self.hard = Some((min, max));
        self
    }

    pub const fn track(mut self, track: Track) -> Self {
        self.track = track;
        self
    }

    pub const fn no_fill(mut self) -> Self {
        self.fill = false;
        self
    }

    /// The item at the row's end ([`Self::end`]).
    pub const fn end(mut self, end: End) -> Self {
        self.end = Some(end);
        self
    }

    /// darktable's curve for the track ([`Self::curve`]).
    pub const fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    /// The tooltip ends with the photo's default ([`Self::default_noted`]).
    pub const fn noting_default(mut self) -> Self {
        self.default_noted = true;
        self
    }

    /// A temperature in kelvin stepping by 1 mired, darktable master's
    /// `dt_bauhaus_slider_set_step_reciprocal(…, 1e-6f)` ([`Self::step_reciprocal`]).
    pub const fn mired_steps(mut self) -> Self {
        self.step_reciprocal = Some(1e-6);
        self
    }
}

/// darktable's slider curve (`dt_bauhaus_slider_set_curve`, `bauhaus.c`): how a value's
/// position in the span the track shows, 0 at its start to 1 at its end, maps to the
/// handle's place along the track, 0 to 1, and back. The handle, a drag's and a click's
/// value, the fill and the track's widening follow it; the value shown, typed and stored
/// never changes, only where it sits. Two curves are equal where they place every value
/// alike, bit for bit at 33 places along the track, since a function's address says
/// nothing of what it does: a tool's own curve and its restatement in the tool's
/// `DarktableSlider` table must be written identically to compare equal.
#[derive(Debug, Clone, Copy)]
pub enum Curve {
    /// The place is the position, darktable's `_default_linear_curve`.
    Linear,
    /// darktable's log curve (`_curve_log10`, `dt_bauhaus_slider_set_log_curve`): three
    /// decades along the track, its first tenth the span's first thousandth. A key's step
    /// on it is a ratio of the value, darktable's `_slider_add_step`.
    Log10,
    /// A temperature in kelvin, placed by the person's Temperature Scale
    /// ([`TemperatureScale`]), a preference the app puts on the track: it marks the sliders
    /// the preference moves, White Balance's and Colour Calibration's Temperature. The
    /// definition has none of its own, so [`Curve::set`] and [`Curve::get`] are darktable's
    /// linear track, the Even scale; a scale over the span the track shows is
    /// [`TemperatureScale::set`] and [`TemperatureScale::get`].
    Temperature,
    /// A tool's own, as rotate and perspective's `log2_curve` for its aspect adjust,
    /// restated in the tool's source: `set` from a position to a place, `get` back, each
    /// the other's inverse on 0 to 1.
    Custom {
        set: fn(f32) -> f32,
        get: fn(f32) -> f32,
    },
}

impl Curve {
    /// The place along the track of a value at `position` in its span, darktable's
    /// `curve(position, DT_BAUHAUS_SET)`.
    pub fn set(self, position: f32) -> f32 {
        match self {
            Curve::Linear | Curve::Temperature => position,
            // `apertrust_ui::components::SliderCurve::set` writes it too; neither crate may
            // use the other.
            Curve::Log10 => (position * 999.0 + 1.0).log10() / 3.0,
            Curve::Custom { set, .. } => set(position),
        }
    }

    /// The position in the span of a value at `place` along the track, darktable's
    /// `curve(place, DT_BAUHAUS_GET)`: the inverse of [`Self::set`].
    pub fn get(self, place: f32) -> f32 {
        match self {
            Curve::Linear | Curve::Temperature => place,
            // darktable's `expf(M_LN10 * inval * 3.0f)`, its exponent in double, as
            // `apertrust_ui::components::SliderCurve::get` writes it too.
            Curve::Log10 => {
                (((std::f64::consts::LN_10 * f64::from(place) * 3.0) as f32).exp() - 1.0) / 999.0
            }
            Curve::Custom { get, .. } => get(place),
        }
    }
}

impl PartialEq for Curve {
    fn eq(&self, other: &Self) -> bool {
        (0..=32u8).map(|i| f32::from(i) / 32.0).all(|at| {
            self.set(at).to_bits() == other.set(at).to_bits()
                && self.get(at).to_bits() == other.get(at).to_bits()
        })
    }
}

/// A number control's range for the tool's values (decision 30), as darktable's slider
/// has them: what a value may hold, `min..=max`; what the track spans at rest, `soft`,
/// inside it; and what a key moves, `step`. Most are the definition's
/// ([`ProcessingDefinition::range`]); where darktable's `gui_changed` moves a slider's
/// range with other controls, as AgX's pivot spans black to white relative exposure, the
/// tool gives it ([`crate::ProcessingTool::range`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub min: f32,
    pub max: f32,
    pub soft: (f32, f32),
    pub step: f32,
}

impl Range {
    /// Whether `value` lies in `min..=max`.
    pub fn contains(&self, value: f32) -> bool {
        (self.min..=self.max).contains(&value)
    }

    /// `value` at the range's nearer end, if it lies outside it.
    pub fn clamp(&self, value: f32) -> f32 {
        value.clamp(self.min, self.max)
    }

    /// Whether it holds together inside `within`, the definition's range: finite, `min`
    /// below `max`, inside `within`'s `min..=max`, its track in order inside its own, and
    /// its step above 0.
    pub fn holds_inside(&self, within: &Range) -> bool {
        let (low, high) = self.soft;
        [self.min, self.max, low, high, self.step]
            .iter()
            .all(|v| v.is_finite())
            && self.min < self.max
            && within.min <= self.min
            && self.max <= within.max
            && self.min <= low
            && low < high
            && high <= self.max
            && self.step > 0.0
    }
}

/// darktable's step for a slider given none (`dt_bauhaus_slider_get_step`), in the units
/// it shows: from `min` to `max`, the span at rest in the parameter's units, and `factor`,
/// what it shows a parameter by. 1 in the parameter's units where the span's top reaches
/// 100, else a hundredth of it in the units shown, taken to the power of ten at or just
/// below it (within a tenth of a decade above), times 5 where it lies more than half a
/// decade above that power: 0.04 EV gives 0.05, 0.2 % gives 0.1 %. In f32, as darktable
/// computes it.
pub fn slider_step(min: f32, max: f32, factor: f32) -> f32 {
    let top = (max - min).min(min.abs().max(max.abs()));
    let factor = factor.abs();
    if top >= 100.0 {
        return factor;
    }
    let log10step = (top * factor / 100.0).log10();
    let digits = (log10step + 0.1).floor();
    let step = 10f32.powf(digits);
    if log10step - digits > 0.5 {
        step * 5.0
    } else {
        step
    }
}

/// Whether `points` are a curve's, its ends among them: [`MIN_POINTS`] to
/// [`MAX_POINTS`], each coordinate from 0 to 1, x increasing by at least [`MIN_GAP`],
/// measured in f32 as the curve widget measures it.
pub fn points_hold(points: &[[f32; 2]]) -> bool {
    (MIN_POINTS..=MAX_POINTS).contains(&points.len())
        && points
            .iter()
            .flatten()
            .all(|coordinate| (0.0..=1.0).contains(coordinate))
        && points
            .windows(2)
            .all(|pair| pair[1][0] - pair[0][0] >= MIN_GAP)
}

impl Control {
    /// A number control in `min..=max`, ported, `step` what a key moves it by
    /// ([`ControlKind::Number`]).
    pub const fn number(
        id: &'static str,
        (min, max): (f32, f32),
        step: f32,
        default: f32,
        unit: Option<Unit>,
    ) -> Self {
        Self {
            id,
            kind: ControlKind::Number {
                min,
                max,
                step,
                default,
            },
            unit,
            unported: false,
        }
    }

    /// An on or off control, ported.
    pub const fn flag(id: &'static str, default: bool) -> Self {
        Self {
            id,
            kind: ControlKind::Bool { default },
            unit: None,
            unported: false,
        }
    }

    /// A text control of at most `max_bytes` bytes, ported ([`ControlKind::Text`]).
    pub const fn text_of(id: &'static str, default: &'static str, max_bytes: usize) -> Self {
        Self {
            id,
            kind: ControlKind::Text { default, max_bytes },
            unit: None,
            unported: false,
        }
    }

    /// The control with its parameter not ported, taking only its default (decision 29).
    pub const fn unported(mut self) -> Self {
        self.unported = true;
        self
    }

    pub fn default(&self) -> ControlValue {
        match self.kind {
            ControlKind::Number { default, .. } => ControlValue::Number(default),
            ControlKind::Choice { default, .. } => ControlValue::Choice(default),
            ControlKind::Bool { default } => ControlValue::Bool(default),
            ControlKind::Points { default } => ControlValue::Points(default.to_vec()),
            ControlKind::Text { default, .. } => ControlValue::Text(default.to_owned()),
        }
    }

    /// Whether `value` has this control's kind and lies in its range: for a choice, one
    /// of its options that is ported; for a control that is not ported, its default.
    pub fn check(&self, value: &ControlValue) -> Result<(), ControlError> {
        self.check_kind_of(value)?;
        if self.unported && *value != self.default() {
            return Err(ControlError::NotPorted { control: self.id });
        }
        Ok(())
    }

    /// Whether `value` has this control's kind and lies in its range: for a choice, one
    /// of its options that is ported.
    fn check_kind_of(&self, value: &ControlValue) -> Result<(), ControlError> {
        let control = self.id;
        match (self.kind, value) {
            (ControlKind::Number { min, max, .. }, ControlValue::Number(value)) => {
                // Also refuses NaN, which no range contains.
                if (min..=max).contains(value) {
                    Ok(())
                } else {
                    Err(ControlError::OutOfRange {
                        control,
                        value: f64::from(*value),
                        min: f64::from(min),
                        max: f64::from(max),
                    })
                }
            }
            (
                ControlKind::Choice {
                    options, unported, ..
                },
                ControlValue::Choice(index),
            ) => match options.get(*index as usize) {
                Some(option) if unported.contains(option) => {
                    Err(ControlError::Unported { control, option })
                }
                Some(_) => Ok(()),
                None => Err(ControlError::NoOption {
                    control,
                    option: index.to_string(),
                }),
            },
            (ControlKind::Bool { .. }, ControlValue::Bool(_)) => Ok(()),
            (ControlKind::Points { .. }, ControlValue::Points(points)) => {
                if points_hold(points) {
                    Ok(())
                } else {
                    Err(ControlError::Points { control })
                }
            }
            (ControlKind::Text { max_bytes, .. }, ControlValue::Text(text)) => {
                match apertrust_plugin::text::check(text, max_bytes) {
                    Ok(()) => Ok(()),
                    Err(text::Fault::TooLong { bytes }) => Err(ControlError::TooLong {
                        control,
                        bytes,
                        max_bytes,
                    }),
                    Err(text::Fault::Control) => Err(ControlError::Invalid {
                        control,
                        text: text.clone(),
                    }),
                }
            }
            (kind, _) => Err(ControlError::WrongKind {
                control,
                expected: match kind {
                    ControlKind::Number { .. } => "a number",
                    ControlKind::Choice { .. } => "one of its options",
                    ControlKind::Bool { .. } => "true or false",
                    ControlKind::Points { .. } => "points",
                    ControlKind::Text { .. } => "text",
                },
            }),
        }
    }

    /// Reads a value from text, as edits and the CLI write it: a number, an option by id
    /// or index, `true` or `false`, points as `x,y` pairs separated by spaces, or a text
    /// as it is, untrimmed. The result still needs [`Self::check`].
    pub fn parse(&self, text: &str) -> Result<ControlValue, ControlError> {
        let control = self.id;
        let invalid = || ControlError::Invalid {
            control,
            text: text.to_owned(),
        };
        let given = text;
        let text = text.trim();
        match self.kind {
            ControlKind::Number { .. } => text
                .parse()
                .map(ControlValue::Number)
                .map_err(|_| invalid()),
            ControlKind::Choice { options, .. } => options
                .iter()
                .position(|option| option.eq_ignore_ascii_case(text))
                .map(|index| index as u32)
                .or_else(|| text.parse().ok())
                .map(ControlValue::Choice)
                .ok_or_else(|| ControlError::NoOption {
                    control,
                    option: text.to_owned(),
                }),
            ControlKind::Bool { .. } => text.parse().map(ControlValue::Bool).map_err(|_| invalid()),
            ControlKind::Points { .. } => text
                .split_whitespace()
                .map(|pair| {
                    let (x, y) = pair.split_once(',')?;
                    Some([x.parse().ok()?, y.parse().ok()?])
                })
                .collect::<Option<Vec<_>>>()
                .map(ControlValue::Points)
                .ok_or_else(invalid),
            ControlKind::Text { .. } => Ok(ControlValue::Text(given.to_owned())),
        }
    }

    /// The value as text that [`Self::parse`] reads back exactly: a number in its
    /// shortest exact form, an option by its id, `true` or `false`, points as `x,y`
    /// pairs, a text as it is.
    pub fn text(&self, value: &ControlValue) -> String {
        match (self.kind, value) {
            (ControlKind::Choice { options, .. }, ControlValue::Choice(index)) => options
                .get(*index as usize)
                .map_or_else(|| index.to_string(), |option| (*option).to_owned()),
            (_, ControlValue::Number(value)) => value.to_string(),
            (_, ControlValue::Choice(index)) => index.to_string(),
            (_, ControlValue::Bool(value)) => value.to_string(),
            (_, ControlValue::Points(points)) => points
                .iter()
                .map(|[x, y]| format!("{x},{y}"))
                .collect::<Vec<_>>()
                .join(" "),
            (_, ControlValue::Text(text)) => text.clone(),
        }
    }

    /// Whether `value` is one of `values`, as this control writes them ([`Self::text`]):
    /// whether the rows of a [`Row::When`] following this control show.
    pub fn is_one_of(&self, value: &ControlValue, values: &[&str]) -> bool {
        values.contains(&self.text(value).as_str())
    }

    /// A value read from a saved edit, made usable as decision 21 asks: a number or a
    /// point's coordinate outside its range is brought to its nearer end, and a text too
    /// long cut at the last character boundary within its most bytes (decision 169). An
    /// option the control lacks or does not port, a value of the wrong kind, NaN, points
    /// out of order and a text with a control character stay refused.
    pub fn clamp(&self, value: ControlValue) -> Result<ControlValue, ControlError> {
        let value = match (self.kind, value) {
            (ControlKind::Number { min, max, .. }, ControlValue::Number(v)) if !v.is_nan() => {
                ControlValue::Number(v.clamp(min, max))
            }
            (ControlKind::Points { .. }, ControlValue::Points(points)) => ControlValue::Points(
                points
                    .into_iter()
                    .map(|point| point.map(|v| if v.is_nan() { v } else { v.clamp(0.0, 1.0) }))
                    .collect(),
            ),
            (ControlKind::Text { max_bytes, .. }, ControlValue::Text(value)) => {
                ControlValue::Text(text::cut(&value, max_bytes).to_owned())
            }
            (_, value) => value,
        };
        self.check(&value).map(|()| value)
    }
}

#[cfg(test)]
mod tests;
