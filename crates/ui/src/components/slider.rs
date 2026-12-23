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

//! The slider row, in two lines (`docs/gui.md`, How the rows are laid out): the label and
//! its marker at the start of the top line, the quad and the value at its end, and the
//! track the row's full width under them.
//!
//! - The track is one line, plain or a colour band; the fill, from the value shown as 0 to
//!   the value, is drawn on it at the same thickness, as darktable's from its origin: 0
//!   held to the track's ends, so a range spanning 0 fills from 0 either way, an
//!   all-positive one from its start and an all-negative one from its end. The row holds no
//!   default: a reset is [`SliderAction::Reset`], which its caller applies. Its handle, the
//!   marker Settings chooses ([`super::Marker`], decision 75), at the theme's size, larger
//!   in Touch mode, points at the value and stays whole at the track's ends: its travel,
//!   and the fill's but where it starts at an end, stop short of each end by the marker's
//!   stop, and a press anywhere on the strip maps onto that travel, so one at the very end
//!   gives the track's end.
//! - The marker, beside the label, shows ● on a slider you have kept, ○ under the pointer
//!   or focus (a click keeps it), and "A" with a tick at the old value while a Match
//!   proposal waits.
//! - The value, at rest, is text with its unit as darktable's `dt_bauhaus_slider_get_text`
//!   writes it (decision 42, `docs/gui.md`, Slider values and choices): "+0.42 EV",
//!   "25.00%", "1600 ISO", signed whenever the range spans zero, zero as "+0.00", in the
//!   small text, its end 5 points from the row's end. It is never cut: the label is, at its
//!   end with …, whole in its tooltip. Under the pointer it takes the `hover` band and an
//!   I-beam. A click on it, a digit, a minus sign or the decimal separator typed on the
//!   focused track opens the value field in its place, the number alone
//!   with no `+`, selected, or replaced by the character typed. It takes a number only, for
//!   now (`ValueField::number_only`); Enter, Tab or a click elsewhere sets it, clamped to
//!   the range, Escape puts it back, and so does leaving it empty or with a sign or a
//!   separator alone; the value is text again.
//! - The quad is an optional action just before the value: a line drawn on the photo, or a
//!   colour picker's [`PickerButton`] in its quad mode (`docs/pickers.md`, The picker button).
//! - The track spans the soft range, as darktable's sliders do (`soft_range`), inside the
//!   range, which stays what a value may hold: a value beyond it, typed, pasted or set by
//!   a script, widens the track just enough to show it, and the track keeps that span
//!   until the row is reset, or until the soft range itself moves, as a range that follows
//!   other controls does (decision 30), when it starts again from the new one, as
//!   darktable's `dt_bauhaus_slider_set_soft_min` resets its visible range. A drag and the
//!   keys stay inside the span the track shows.
//! - A value sits along the span on darktable's curve ([`SliderCurve`]), linear unless one
//!   is given: the handle, the fill's end, the Match tick, a drag's or a click's value and a
//!   painted track's colours follow it, the fill starting where 0 sits on a linear track, as darktable's; on the
//!   log curve a key's step is a ratio of the value, rounded to the decimals shown.
//!   A curve may follow the span the track shows ([`SliderCurve::Spanned`]), as a temperature's
//!   scale does: the span a value past the soft range widens is the one it is placed over.
//! - A row given a reciprocal step ([`SliderRow::step_reciprocal`], darktable master's)
//!   steps `1 / value` by it instead, rounded to the decimals shown: a temperature in kelvin
//!   by 1 mired.
//!
//! Dragging sends a value on every change and once more, marked done, on release, so the
//! history can merge a drag into one step. In Touch mode a finger drags the whole row
//! instead (decision 94, `docs/gui.md`, Touch mode's gestures): sideways it moves the value
//! from where it is by the finger's travel along the track, on its curve, never to the
//! finger; a tap sets nothing, a double-tap on the track resets as a double-click does, and
//! a drag that starts vertical scrolls the panel, the Tools panel's scroll area taking it
//! over with egui's fling (`taking_finger_scroll`). A dragged or typed value is rounded to
//! the decimals shown, as darktable rounds it to its digits; the step is what a key moves,
//! growing with the track's span as darktable's does, and never less than the last decimal
//! shown. Arrow keys step (Shift ten steps, Ctrl a tenth, Option on the Mac), Home and End
//! go to the track's ends, Delete, Backspace or a double-click on the label or the track
//! resets, and Enter, a right-click on the row (a Control-click on the Mac), Shift+F10, the
//! Menu key and a screen reader's ShowContextMenu open darktable's fine control, the slider popup
//! ([`crate::popup::slider`]; decision 42; `docs/gui.md`, The slider popup), which reports
//! `Set { done: false }` as the value follows the pointer, `Set { done: true }` as it closes
//! keeping it and `Cancel` as it closes putting back the value it opened with. A row given a [`Wheel`] takes the scroll wheel as
//! darktable's slider does, a notch a key's step, each sent done as a key's is, and takes
//! the focus with it ([`super::wheel`]). Tab goes through the row as it reads: the marker,
//! the quad, the value field while it is open, then the track. Screen readers hear the
//! value as it is drawn, with its unit, and are told the range a value may hold, which a
//! value they set may reach, and step inside the track's span, as the keys do.

use std::borrow::Cow;
use std::ops::RangeInclusive;

use egui::accesskit::{Action, ActionData};
use egui::epaint::Mesh;
use egui::os::OperatingSystem;
use egui::style::ScrollAnimation;
use egui::{
    Align2, Color32, CornerRadius, Event, EventFilter, FontId, Id, Key, Modifiers, PointerButton,
    Pos2, Rangef, Rect, Response, Role, Sense, Stroke, TouchPhase, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2, vec2,
};

use super::steps::take_presses;
use super::track_span::over_span;
use super::value_field::number_char;
use super::wheel::{key_scale, notches};
use super::{
    ButtonState, IconButton, PickerAction, PickerButton, ValueField, Wheel, field_inset,
    focus_ring, focus_ring_centred, marker, paint_keep_marker, truncated, under_pointer,
};
use super::{context_click, keep_keys, menu_asked};
use crate::Tip as _;
use crate::pointer::{self, Pointer};
use crate::popup;
use crate::touch;
use crate::{Icon, Mode, Theme, theme, translator};

/// Where a focused slider notes its id, so a digit typed on it starts a value and the
/// app's digits rest ([`takes_digits`]).
const TAKES_DIGITS: &str = "slider-takes-digits";

/// Whether the widget with the focus in `ctx` is a slider, which takes a digit, a minus
/// sign or the decimal separator as the start of a typed value: the app's rating keys rest
/// then, so typing "50" never rates the photo (`docs/gui.md`, The caption under the photo).
/// Read before the frame's widgets, as the app's keys are, from the last frame's.
pub fn takes_digits(ctx: &egui::Context) -> bool {
    let focused = ctx.memory(|m| m.focused());
    focused.is_some()
        && ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::unique(TAKES_DIGITS))) == focused
}

/// The track's look.
#[derive(Clone, Debug, PartialEq)]
pub enum Track {
    /// One plain line.
    Plain,
    /// A colour band, with colour stops at fractions of the span the track shows at rest:
    /// colour is the point (temperature, tint, hue). These colours are data, not theme
    /// colours. A row widened past that span keeps each stop at the value it was set at,
    /// and holds the end colours beyond them.
    Gradient(Vec<(f32, Color32)>),
    /// A colour band whose stops sit at fractions of `domain`, a span of values in the row's
    /// units, whatever span the track shows: where a value widens the track, the colour at
    /// each place is that of the value there, as darktable remaps a gradient's stops from
    /// the hard range onto the visible one (`_draw_baseline`). A row whose span is smaller
    /// than `domain` shows the part of the band over it.
    Ramp {
        domain: (f64, f64),
        stops: Vec<(f32, Color32)>,
    },
}

impl Track {
    /// The colour stops of the track over the span `shown`, as fractions of it, for a row
    /// whose span at rest is `rest`; empty for a plain one.
    pub fn stops(&self, rest: (f64, f64), shown: (f64, f64)) -> Vec<(f32, Color32)> {
        match self {
            Track::Plain => Vec::new(),
            Track::Gradient(stops) => over_span(rest, stops, shown),
            Track::Ramp { domain, stops } => over_span(*domain, stops, shown),
        }
    }

    /// The track as it is painted over the span `shown`, for a row whose span at rest is
    /// `rest`: a gradient whose stops are fractions of `shown`.
    fn over(&self, rest: (f64, f64), shown: (f64, f64)) -> Cow<'_, Track> {
        match self {
            Track::Plain => Cow::Borrowed(self),
            Track::Gradient(_) if shown == rest => Cow::Borrowed(self),
            Track::Gradient(_) | Track::Ramp { .. } => {
                Cow::Owned(Track::Gradient(self.stops(rest, shown)))
            }
        }
    }

    /// Cool to warm, through neutral at 40%.
    pub fn temperature() -> Track {
        Track::Gradient(vec![
            (0.0, Color32::from_rgb(0x5B, 0x7F, 0xD6)),
            (0.4, Color32::from_rgb(0xE6, 0xE6, 0xDF)),
            (1.0, Color32::from_rgb(0xE2, 0xC1, 0x4F)),
        ])
    }

    /// Green to magenta, through neutral at `neutral`, a fraction of the track's length:
    /// where 0 sits on a track from a green end to a magenta one.
    pub fn tint(neutral: f32) -> Track {
        Track::Gradient(vec![
            (0.0, Color32::from_rgb(0x4E, 0x9F, 0x5C)),
            (neutral.clamp(0.0, 1.0), Color32::from_rgb(0xE6, 0xE6, 0xDF)),
            (1.0, Color32::from_rgb(0xB8, 0x5A, 0xAE)),
        ])
    }
}

/// darktable's slider curve (`dt_bauhaus_slider_set_curve`): where a value at a position
/// in the span the track shows, 0 at its start to 1 at its end, sits along the track, 0 to
/// 1, and back. The handle, a drag's and a click's value, the fill's end, the Match tick
/// and a painted track's colours follow it; the value shown, typed and stored never
/// changes. The design system's own, plain functions with no tool types: the app converts
/// a tool definition's.
#[derive(Clone, Copy, Debug, Default)]
pub enum SliderCurve {
    /// The place is the position, darktable's `_default_linear_curve`.
    #[default]
    Linear,
    /// darktable's log curve (`_curve_log10`): three decades along the track. A key's
    /// step on it is a ratio of the value, as darktable's `_slider_add_step` makes it.
    Log10,
    /// A curve of the caller's own: `set` from a position to a place, `get` back, each the
    /// other's inverse on 0 to 1, and 0 and 1 their own.
    Custom {
        set: fn(f32) -> f32,
        get: fn(f32) -> f32,
    },
    /// A curve of the caller's own that follows the span the track shows, which a track
    /// widened to a value past its soft range changes: `set` from a position in the span
    /// `(low, high)` to a place, `get` back, as [`Self::Custom`]'s, each the other's inverse
    /// on 0 to 1 for a span. A temperature's scale is one (`apertrust_tools::TemperatureScale`),
    /// its place a function of the kelvin the span's ends are.
    Spanned {
        set: fn(f32, (f64, f64)) -> f32,
        get: fn(f32, (f64, f64)) -> f32,
    },
}

impl PartialEq for SliderCurve {
    fn eq(&self, other: &SliderCurve) -> bool {
        match (self, other) {
            (SliderCurve::Linear, SliderCurve::Linear)
            | (SliderCurve::Log10, SliderCurve::Log10) => true,
            (
                SliderCurve::Custom { set, get },
                SliderCurve::Custom {
                    set: other_set,
                    get: other_get,
                },
            ) => std::ptr::fn_addr_eq(*set, *other_set) && std::ptr::fn_addr_eq(*get, *other_get),
            (
                SliderCurve::Spanned { set, get },
                SliderCurve::Spanned {
                    set: other_set,
                    get: other_get,
                },
            ) => std::ptr::fn_addr_eq(*set, *other_set) && std::ptr::fn_addr_eq(*get, *other_get),
            (
                SliderCurve::Linear
                | SliderCurve::Log10
                | SliderCurve::Custom { .. }
                | SliderCurve::Spanned { .. },
                _,
            ) => false,
        }
    }
}

impl SliderCurve {
    /// The place along the track of a value at `position` in its span `span`, darktable's
    /// `curve(position, DT_BAUHAUS_SET)`, held to the track.
    pub fn set(self, position: f32, span: (f64, f64)) -> f32 {
        let place = match self {
            SliderCurve::Linear => position,
            // `apertrust_tools::Curve::set` writes it too; neither crate may use the other.
            SliderCurve::Log10 => (position * 999.0 + 1.0).log10() / 3.0,
            SliderCurve::Custom { set, .. } => set(position),
            SliderCurve::Spanned { set, .. } => set(position, span),
        };
        place.clamp(0.0, 1.0)
    }

    /// The position in the span `span` of a value at `place` along the track, darktable's
    /// `curve(place, DT_BAUHAUS_GET)`, held to the span.
    pub fn get(self, place: f32, span: (f64, f64)) -> f32 {
        let position = match self {
            SliderCurve::Linear => place,
            // darktable's `expf(M_LN10 * inval * 3.0f)`, its exponent in double, as
            // `apertrust_tools::Curve::get` writes it too.
            SliderCurve::Log10 => {
                (((std::f64::consts::LN_10 * f64::from(place) * 3.0) as f32).exp() - 1.0) / 999.0
            }
            SliderCurve::Custom { get, .. } => get(place),
            SliderCurve::Spanned { get, .. } => get(place, span),
        };
        position.clamp(0.0, 1.0)
    }

    /// What `steps` key steps, signed and scaled by the modifiers held, move `value` by:
    /// `step` each, or on the log curve darktable's ratio of the value, `value ·
    /// (0.97^(−steps) − 1)` in f32 as `_slider_add_step` computes it, so a step up from 10
    /// moves as far in proportion as one from 1000, and a value of 0 never moves.
    pub(crate) fn moved(self, value: f64, steps: f64, step: f64) -> f64 {
        match self {
            SliderCurve::Log10 => {
                let ratio = 0.97f32.powf(-(steps as f32)) - 1.0;
                f64::from(value as f32 * ratio)
            }
            SliderCurve::Linear | SliderCurve::Custom { .. } | SliderCurve::Spanned { .. } => {
                steps * step
            }
        }
    }
}

/// What the marker shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    /// You set it: Auto, Match and assistants leave it alone.
    Kept,
    /// Set by Auto or Match; shown as "A" while a Match proposal waits.
    Auto,
}

/// An action just before the row's value field.
#[derive(Clone, Copy, Debug)]
pub struct Quad<'a> {
    pub icon: Icon,
    /// Translated: the tooltip and the accessible name.
    pub name: &'a str,
    /// On while what it runs is in use: its filled icon (decision 81).
    pub active: bool,
    /// Whether it can be pressed, the row enabled: false for one drawn disabled until what
    /// it runs is built, its [`Self::tip`] saying why.
    pub enabled: bool,
    /// A line of its tooltip after its name, translated, where it says more: why it is
    /// drawn disabled. A slider row also gives it to screen readers as its description.
    pub tip: Option<&'a str>,
    /// Whether it only shows, editing nothing, so it stays usable while its row is
    /// disabled: a view's eye on a photo open for viewing only.
    pub shows: bool,
}

impl Quad<'_> {
    /// Whether it can be pressed in a row `enabled` or not ([`Self::shows`]).
    pub fn usable(&self, enabled: bool) -> bool {
        self.enabled && (enabled || self.shows)
    }
}

/// What the user did to the row this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SliderAction {
    /// A new value; `done` on the last change of a drag, a click, a key or a typed value.
    Set { value: f64, done: bool },
    /// Back to the default, which the caller holds.
    Reset,
    /// The slider popup closed putting back `value`, the one it opened with, after its
    /// value had moved: the caller puts the control back as it was before the gesture.
    Cancel { value: f64 },
    /// Keep the slider, or release it.
    ToggleKeep,
    /// The quad was pressed.
    Quad,
    /// The quad's colour picker was pressed ([`SliderRow::picker`]).
    Picker(PickerAction),
}

pub struct SliderRow<'a> {
    label: &'a str,
    name: &'a str,
    promise: Option<&'a str>,
    value: f64,
    range: RangeInclusive<f64>,
    soft: Option<RangeInclusive<f64>>,
    step: f64,
    step_reciprocal: f64,
    decimals: usize,
    fill: bool,
    track: Track,
    curve: SliderCurve,
    mark: Mark,
    before_match: Option<f64>,
    quad: Option<Quad<'a>>,
    picker: Option<PickerButton<'a>>,
    /// A warning end item's place, and its message while it shows (decision 107).
    warning: Option<Option<&'a str>>,
    enabled: bool,
    unit: Option<&'a str>,
    wheel: Wheel,
    /// Where the widened span is kept where another view of the control shares it.
    span: Option<Id>,
}

impl<'a> SliderRow<'a> {
    /// `label` is the short, translated label; the full name defaults to it. `range` is
    /// what a value may hold, and the track spans it unless a soft range is given.
    pub fn new(label: &'a str, value: f64, range: RangeInclusive<f64>) -> Self {
        SliderRow {
            label,
            name: label,
            promise: None,
            value,
            range,
            soft: None,
            step: 0.0,
            step_reciprocal: 0.0,
            decimals: 0,
            fill: true,
            track: Track::Plain,
            curve: SliderCurve::Linear,
            mark: Mark::None,
            before_match: None,
            quad: None,
            picker: None,
            warning: None,
            enabled: true,
            unit: None,
            wheel: Wheel::Off,
            span: None,
        }
    }

    /// The control's full name, unique in its tool: what screen readers say, and the
    /// row's id.
    pub fn name(mut self, full: &'a str) -> Self {
        self.name = full;
        self
    }

    /// The control's promise, in the tooltip.
    pub fn promise(mut self, text: &'a str) -> Self {
        self.promise = Some(text);
        self
    }

    /// darktable's soft range: what the track spans at rest, inside the range, which
    /// stays what a value may hold. A value beyond it widens the track to reach it until
    /// the row is reset, as darktable's `dt_bauhaus_slider_set` does.
    pub fn soft_range(mut self, soft: RangeInclusive<f64>) -> Self {
        self.soft = Some(soft);
        self
    }

    /// What a key, or a screen reader's increment, moves the value by while the track
    /// spans its rest: darktable's step there. Once the track widens, and when none is
    /// given, it is darktable's step for the span shown, as its zoom step makes it, never
    /// less; a move is never less than the last decimal shown. A dragged or typed value is
    /// rounded to the decimals shown instead.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// darktable master's reciprocal step (`dt_bauhaus_slider_set_step_reciprocal`): a
    /// key's step moves `1 / value` by `step_reciprocal` in place of [`Self::step`], as a
    /// temperature in kelvin steps by 1 mired with 1e-6, so its steps are as large to the
    /// eye at 2000 K as at 10000 K. 0, the default, for none.
    pub fn step_reciprocal(mut self, step_reciprocal: f64) -> Self {
        self.step_reciprocal = step_reciprocal;
        self
    }

    /// The decimals the value is shown with, darktable's digits. Whether it is signed
    /// follows from the range: signed while it spans zero, as darktable's
    /// `dt_bauhaus_slider_get_text` writes it.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// No fill from 0 to the value: for values with no "more" direction, such as a hue,
    /// as darktable's sliders with `fill_feedback` off.
    pub fn no_fill(mut self) -> Self {
        self.fill = false;
        self
    }

    pub fn track(mut self, track: Track) -> Self {
        self.track = track;
        self
    }

    /// darktable's curve along the track ([`SliderCurve`]): linear unless given.
    pub fn curve(mut self, curve: SliderCurve) -> Self {
        self.curve = curve;
        self
    }

    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }

    /// While a Match proposal waits: the value before it, shown as a tick.
    pub fn before_match(mut self, value: f64) -> Self {
        self.before_match = Some(value);
        self
    }

    pub fn quad(mut self, quad: Quad<'a>) -> Self {
        self.quad = Some(quad);
        self
    }

    /// A colour picker's button as the quad, darktable's picker on a slider: drawn in its
    /// quad mode ([`PickerButton::quad`]), disabled with the row, and reported as
    /// [`SliderAction::Picker`]. It takes the place of any [`Self::quad`].
    pub fn picker(mut self, button: PickerButton<'a>) -> Self {
        self.picker = Some(button.quad(true));
        self
    }

    /// A warning at the row's end, in the quad's place (decision 107): while `message`, the
    /// translated message, is given, `Icon::Warning` in `warning`, 18 by 18 with no plate,
    /// its message the tooltip and the description screen readers hear on the slider; the
    /// place stays reserved while it is `None`, so the value never moves. The sign takes no
    /// press and is no focus stop. It takes the place of any [`Self::quad`] and picker.
    pub fn warning(mut self, message: Option<&'a str>) -> Self {
        self.warning = Some(message);
        self
    }

    /// A disabled row is dimmed and ignores input: a tool's Basic sliders in manual mode.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The value's unit, as the id of the message that writes a value with it, such as
    /// `unit-ev-value` (`{ $value } EV`): the value at rest reads "+0.42 EV", and so do
    /// screen readers, while the value field holds the number alone, named with the unit
    /// its message less `-value` writes, `unit-ev`: "Exposure, in EV".
    pub fn unit(mut self, message: &'a str) -> Self {
        self.unit = Some(message);
        self
    }

    /// Keeps the row's widened span under the control's own id ([`control_span_id`]), so a
    /// view of the same control that keeps one too, as a colour wheel does, shares it, and a
    /// reset of either takes both back to the soft range.
    pub fn span_of(mut self, tool: &str, control: &str) -> Self {
        self.span = Some(control_span_id(tool, control));
        self
    }

    /// Where the row takes the scroll wheel, a notch a step as its keys' ([`Wheel`]):
    /// nowhere unless given, as in the Settings dialog.
    pub fn wheel(mut self, wheel: Wheel) -> Self {
        self.wheel = wheel;
        self
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one widget's drawing and its input, in the order egui needs them"
    )]
    pub fn show(mut self, ui: &mut Ui) -> Option<SliderAction> {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let id = ui.make_persistent_id(("slider", self.name));
        let (row, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), t.sizes.slider_row),
            Sense::hover(),
        );
        // Under every part of the row, so a right-click on the row but its buttons, which
        // sit above it, opens the popup.
        let row_response = ui.interact(
            row,
            id.with("row"),
            if self.enabled {
                Sense::CLICK
            } else {
                Sense::hover()
            },
        );
        let popup_id = id.with("popup");
        let mut asked = self.enabled && context_click(ui.ctx(), &row_response);
        let fade = |c: Color32| {
            if self.enabled {
                c
            } else {
                c.gamma_multiply(0.6)
            }
        };
        let (min, max) = (*self.range.start(), *self.range.end());
        // darktable's sign rule (`dt_bauhaus_slider_get_text`): a sign whenever the range
        // spans zero, zero included.
        let signed = min < 0.0 && max > 0.0;
        let strip = Places::strip(row, &t);
        // Where the marker's centre runs: the strip less the marker's stop at each end.
        let handle = marker(ui.ctx());
        let travel = handle.travel(strip.x_range(), &t.sizes);
        // What the track spans, darktable's visible range: the soft range at rest, widened
        // to reach each value shown since the row was last reset, never beyond the range,
        // as darktable's `dt_bauhaus_slider_set` widens it ([`kept_span`]).
        let span_id = self.span.unwrap_or_else(|| id.with("span"));
        let rest = rest_span(self.soft.as_ref(), (min, max));
        let (low, high) = widened_span(
            kept_span(ui, span_id, rest, (min, max)),
            (min, max),
            self.value,
        );
        let span = (high - low).max(f64::EPSILON);
        // A dragged or typed value as the row shows it, rounded to its decimals, as
        // darktable rounds one to its digits.
        let scale = 10f64.powi(self.decimals as i32);
        let round = |v: f64| (v * scale).round() / scale;
        let resolution = scale.recip();
        // What a key moves, as darktable's `dt_bauhaus_slider_get_step` with its zoom step
        // on: the step given while the track spans its rest, and once it widens darktable's
        // step for the span shown, never less. A move is never less than the last decimal
        // shown, darktable's `min_visible`, so a tenth of a step still moves.
        let step = if self.step > 0.0 && (low, high) == rest {
            self.step
        } else {
            zoom_step(low, high).max(self.step)
        };
        let nudge = |delta: f64| {
            if delta != 0.0 && delta.abs() < resolution {
                resolution.copysign(delta)
            } else {
                delta
            }
        };
        // What `steps` key steps move `value` by, on the track's curve, or by its reciprocal
        // step.
        let reciprocal = self.step_reciprocal > 0.0;
        let moved = |value: f64, steps: f64| {
            nudge(if reciprocal && value > 0.0 {
                reciprocal_delta(value, steps * self.step_reciprocal, max)
            } else {
                self.curve.moved(value, steps, step)
            })
        };
        // A stepped value on the log curve or by a reciprocal step, rounded to the decimals
        // shown, as darktable's `_slider_add_step` sets it through `_slider_set_normalized`,
        // so a ratio's step lands on the values the row shows.
        let settle = |value: f64| {
            if reciprocal || matches!(self.curve, SliderCurve::Log10) {
                round(value)
            } else {
                value
            }
        };

        let mut actions: Vec<SliderAction> = Vec::new();
        let mut shown = self.value;
        let value_id = id.with("value");
        let open_id = id.with("open");
        let text_id = id.with("value-text");
        // The value field opens on a character that starts a number, typed on the focused
        // track (Enter opens the popup, a click on the value the field): the field, focused at once, holds the number selected, so
        // that character, which it reads in the same frame, takes its place.
        let separator = tr.decimal_separator();
        let starts_number = |c: char| number_char(c, separator);
        let mut keyed_open = false;
        // The popup asked for by a key or a screen reader, not the pointer.
        let mut keyed_popup = false;

        // In Touch mode a finger drags the whole row, under the top line's parts, which so
        // still take its taps (decision 94): sideways it moves the value from where it is,
        // never to the finger; a tap changes nothing, a double-tap on the track resets, and a
        // vertical move scrolls the panel. The track then takes no pointer of its own.
        // A value a finger or the pointer drags the row to, the track taking the focus. Sent
        // only as the pointer's value changes, never again while it holds still: a caller
        // that writes back another value (a crop margin past its aspect) keeps it shown, as
        // darktable's handle stays at the clipped value.
        let at_id = id.with("drag-at");
        if !ui.input(|i| i.pointer.any_down()) {
            ui.data_mut(|d| d.remove_temp::<f64>(at_id));
        }
        let mut dragged_to = |value: f64, done: bool| {
            let moved = ui.data(|d| d.get_temp::<f64>(at_id)) != Some(value);
            if done || (value != self.value && moved) {
                shown = value;
                actions.push(SliderAction::Set { value, done });
            }
            ui.data_mut(|d| {
                if done {
                    d.remove_temp::<f64>(at_id);
                } else {
                    d.insert_temp(at_id, value);
                }
            });
            ui.memory_mut(|m| {
                if !m.has_focus(id) {
                    m.request_focus(id);
                }
            });
        };
        let touch = self.enabled && crate::mode(ui.ctx()) == Mode::Touch;
        // A double-tap on the track, which resets as the track's double-click does.
        let mut double_tapped = false;
        if touch {
            // No focus stop and no node for screen readers: the track is both.
            let finger = ui.interact(row, id.with("finger"), Sense::DRAG);
            // The finger's travel moves the handle as far along the track, on its curve.
            let moved = |from: f64, by: f32| {
                let place = self.curve.set(fraction_of(from, low, high), (low, high));
                let x = self
                    .curve
                    .get(place + by / travel.span().max(1.0), (low, high));
                round(low + f64::from(x) * span).clamp(low, high)
            };
            if let Some((value, done)) = finger_drag(ui, &finger, self.value, moved) {
                dragged_to(value, done);
            }
            // Each tap ends the row's drag; egui counts the taps as clicks wherever they land.
            double_tapped = finger.drag_stopped()
                && (finger.interact_pointer_pos()).is_some_and(|at| strip.contains(at))
                && ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary));
        }

        // The track: drag, click, double-click, keys, and a screen reader's actions. It is
        // added after the top line's parts, so that Tab reaches it last, as it reads; egui
        // decides what the pointer did to it as the frame begins, so that is read here.
        let pointer = ui.ctx().read_response(id);
        // A right-click, or on the Mac a Control-click, asks for the popup and sets nothing.
        let asks = self.enabled
            && pointer
                .as_ref()
                .is_some_and(|pointer| context_click(ui.ctx(), pointer));
        asked |= asks;
        let secondary = ui.input(|i| {
            i.pointer.secondary_down() || i.pointer.button_released(PointerButton::Secondary)
        });
        if self.enabled {
            if let Some(pointer) = pointer.as_ref().filter(|_| !asks && !secondary) {
                if pointer.double_clicked() || double_tapped {
                    actions.push(SliderAction::Reset);
                } else if let Some(at) = pointer.interact_pointer_pos() {
                    let done = pointer.drag_stopped() || pointer.clicked();
                    if pointer.is_pointer_button_down_on() || done {
                        let x = self.curve.get(fraction_at(travel, at.x), (low, high));
                        dragged_to(round(low + f64::from(x) * span).clamp(low, high), done);
                    }
                }
            }
            if ui.memory(|m| m.has_focus(id)) {
                // A digit typed here starts a value, never the app's rating key.
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(TAKES_DIGITS), id));
                keep_keys(
                    ui.ctx(),
                    id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
                let os = ui.ctx().os();
                // Each press in order, with its own modifiers, held in the range before the
                // next. Keys with a modifier of the app's are the app's, and so are Page Up
                // and Page Down with Ctrl: only the arrows take its tenth.
                let mut keyed = None;
                ui.input_mut(|i| {
                    let keys = [
                        Key::ArrowRight,
                        Key::ArrowUp,
                        Key::ArrowLeft,
                        Key::ArrowDown,
                        Key::PageUp,
                        Key::PageDown,
                        Key::Home,
                        Key::End,
                    ];
                    take_presses(i, &keys, |key, modifiers| {
                        let steps = match key {
                            Key::Home => {
                                keyed = Some(low);
                                return true;
                            }
                            Key::End => {
                                keyed = Some(high);
                                return true;
                            }
                            Key::ArrowRight | Key::ArrowUp => 1.0,
                            Key::ArrowLeft | Key::ArrowDown => -1.0,
                            Key::PageUp => 10.0,
                            _ => -10.0,
                        };
                        let page = matches!(key, Key::PageUp | Key::PageDown);
                        let Some(scale) = key_scale(os, modifiers)
                            .filter(|_| !(page && (modifiers.command || modifiers.ctrl)))
                        else {
                            return false;
                        };
                        let value = keyed.unwrap_or(self.value);
                        keyed = Some(settle(value + moved(value, steps * scale)).clamp(low, high));
                        true
                    });
                });
                if let Some(value) = keyed {
                    shown = value;
                    actions.push(SliderAction::Set { value, done: true });
                }
                if ui.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
                    actions.push(SliderAction::Reset);
                }
                // Enter opens the popup; it is consumed, or the field would take it as its end.
                keyed_popup |= ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                let typed = ui.input(|i| {
                    i.events.iter().any(|event| {
                        matches!(event, Event::Text(text)
                            if text.chars().next().is_some_and(starts_number))
                    })
                });
                keyed_open = typed;
            }
            // The wheel over the row, as darktable's `_widget_scroll`: a notch a step, as a
            // key's, and the focus with it; none while the value field is open.
            let field_open = ui.data(|d| d.get_temp::<Field>(open_id)) == Some(Field::Open);
            if let Some(turned) = notches(ui, id, row, self.wheel, !field_open) {
                // Each notch by its own steps and in the order it came, held to the range
                // after each run, so notches in one frame move it as far as the same notches
                // in frames of their own.
                // On the log curve, and by a reciprocal step, the notches move all at once,
                // as `_widget_scroll` hands `_slider_add_step` them.
                let value = (turned.steps.iter()).fold(shown, |value, &(notches, steps)| {
                    let notches = f64::from(notches);
                    let by = if reciprocal || matches!(self.curve, SliderCurve::Log10) {
                        moved(value, notches * steps)
                    } else {
                        notches * moved(value, steps)
                    };
                    settle(value + by).clamp(low, high)
                });
                if value != shown {
                    // One value a frame: a key's in the same frame is taken in, not lost.
                    actions.retain(|a| !matches!(a, SliderAction::Set { .. }));
                    shown = value;
                    actions.push(SliderAction::Set { value, done: true });
                }
                ui.memory_mut(|m| m.request_focus(id));
            }
            let (more, less, set) = ui.input(|i| {
                (
                    i.num_accesskit_action_requests(id, Action::Increment),
                    i.num_accesskit_action_requests(id, Action::Decrement),
                    i.accesskit_action_requests(id, Action::SetValue)
                        .filter_map(|request| match request.data {
                            Some(ActionData::NumericValue(v)) => Some(v),
                            _ => None,
                        })
                        .last(),
                )
            });
            // A value set may reach the range, as a typed one may; a step stays inside the
            // track's span, as a key's does.
            let requested = set.map(|v| round(v).clamp(min, max)).or_else(|| {
                (more != less).then(|| {
                    let delta = moved(self.value, more as f64 - less as f64);
                    settle(self.value + delta).clamp(low, high)
                })
            });
            if let Some(value) = requested {
                shown = value;
                actions.push(SliderAction::Set { value, done: true });
            }
        }

        // The value field, open from a click on the value too, until it loses the focus. A
        // click opens it on the next frame: egui takes the focus from a widget a click
        // lands beside, and the field, new under the pointer, is beside it this frame.
        let text = ui.ctx().read_response(text_id);
        let text_asks = self.enabled
            && text
                .as_ref()
                .is_some_and(|text| context_click(ui.ctx(), text));
        asked |= text_asks;
        let clicked = self.enabled && !text_asks && text.is_some_and(|text| text.clicked());
        let was = ui.data(|d| d.get_temp::<Field>(open_id));
        if clicked {
            ui.data_mut(|d| d.insert_temp(open_id, Field::Clicked));
            ui.ctx().request_repaint();
        }
        // A row disabled since the click opens nothing.
        let opening = self.enabled && (keyed_open || (!clicked && was == Some(Field::Clicked)));
        if opening {
            ui.data_mut(|d| d.insert_temp(open_id, Field::Open));
            ValueField::forget(ui.ctx(), value_id);
            ui.memory_mut(|m| m.request_focus(value_id));
        }
        // The field shows while it has the focus, or is losing it and so sets or puts back
        // the value. One whose focus went while it was not drawn, its row hidden as a tab
        // switched or disabled, or never came, closes unseen, and what was typed in it
        // goes with it, so it never comes back.
        let live = opening
            || ui.memory(|m| m.has_focus(value_id))
            || ui
                .ctx()
                .read_response(value_id)
                .is_some_and(|field| field.lost_focus());
        let state = ui.data(|d| d.get_temp::<Field>(open_id));
        let open = self.enabled && live && state == Some(Field::Open);
        let stale = match state {
            Some(Field::Open) => !open,
            Some(Field::Clicked) => !self.enabled,
            None => false,
        };
        if stale {
            ui.data_mut(|d| d.remove::<Field>(open_id));
            ValueField::forget(ui.ctx(), value_id);
        }
        // A number only, for now (decision 42), without the `+` the value at rest has:
        // typed up to the range, past the track's span, rounded to the decimals. Its name
        // says its unit, `unit-ev` for `unit-ev-value`.
        let unit = self
            .unit
            .and_then(|message| message.strip_suffix("-value"))
            .filter(|word| tr.has(word))
            .map(|word| tr.text(word));
        let mut field = ValueField::new(value_id, self.name, shown, self.range.clone())
            .decimals(self.decimals)
            .number_only()
            .step(resolution);
        if let Some(unit) = &unit {
            field = field.unit(unit);
        }
        // At rest the value as darktable writes it, with its unit, and the hover band 4
        // points before it; the field as wide as its number needs.
        let resting = ui.painter().layout_no_wrap(
            written(&tr, shown, self.decimals, signed, self.unit),
            FontId::proportional(t.text.small),
            fade(t.colors.text),
        );
        let value_width = if open {
            field.width(ui)
        } else {
            resting.size().x + t.spacing.xs + field_inset(&t)
        };
        // The label takes what the rest of the top line leaves, cut with … when long: the
        // value is never cut.
        let quad = self.quad.is_some() || self.picker.is_some() || self.warning.is_some();
        let body = FontId::proportional(t.text.body);
        let room = Places::across(row, &t, quad, f32::INFINITY, value_width)
            .label
            .width();
        let label_width = ui
            .painter()
            .layout_no_wrap(self.label.to_owned(), body.clone(), Color32::PLACEHOLDER)
            .size()
            .x;
        let label_galley =
            ui.painter()
                .layout_job(truncated(self.label, body, room, fade(t.colors.text)));
        let places = Places::across(row, &t, quad, label_galley.size().x, value_width);

        // The label: a double-click resets. No focus stop: the marker after it is one.
        let label = ui.interact(places.label, id.with("label"), Sense::CLICK);
        asked |= self.enabled && context_click(ui.ctx(), &label);
        if self.enabled && label.double_clicked() {
            actions.push(SliderAction::Reset);
        }

        // The marker, its press over a target where its column is narrower, a finger's in
        // Touch mode, with the row's drag round it; drawn in its column.
        let marker = ui.interact(
            places.marker_target,
            id.with("marker"),
            if self.enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        touch::disabled(&marker, !self.enabled);
        if self.enabled && marker.clicked() {
            actions.push(SliderAction::ToggleKeep);
        }
        let kept = self.mark == Mark::Kept;
        let mut keep_args = crate::i18n::Args::new();
        keep_args.set("control", self.name);
        let keep_name = tr.text_with("marker-keep", Some(&keep_args));
        marker.widget_info(|| WidgetInfo::selected(Role::Button, self.enabled, kept, &keep_name));
        let marker_tip = tr.text(if kept { "slider-kept" } else { "slider-keep" });

        // The quad and the value field, each in a child that leaves the row's cursor under
        // the row, where a scope would move it back up to its own bottom. A warning's sign
        // takes the pointer for its tooltip alone.
        if let Some(warning) = self.warning {
            if let Some(message) = warning {
                let sign = ui.interact(places.quad, id.with("warning"), Sense::hover());
                if ui.is_rect_visible(places.quad) {
                    let side = t.sizes.icon;
                    let at = Rect::from_center_size(places.quad.center(), vec2(side, side));
                    Icon::Warning.paint(ui.painter(), at, t.colors.warning);
                }
                sign.tip(message);
            }
        } else if let Some(mut picker) = self.picker.take() {
            if !self.enabled {
                picker = picker.state(ButtonState::Disabled);
            }
            let (_, pressed) =
                picker.show(&mut ui.new_child(UiBuilder::new().max_rect(places.quad)));
            if let Some(pressed) = pressed {
                actions.push(SliderAction::Picker(pressed));
            }
        } else if let Some(quad) = self.quad {
            let mut button = IconButton::in_row(quad.icon, quad.name, &t)
                .toggled(quad.active)
                .enabled(quad.usable(self.enabled));
            if let Some(tip) = quad.tip {
                button = button.tip_line(tip);
            }
            let response = button.show(&mut ui.new_child(UiBuilder::new().max_rect(places.quad)));
            // Screen readers hear why it is drawn disabled after its name.
            if let Some(tip) = quad.tip {
                ui.ctx()
                    .accesskit_node_builder(response.id, |node| node.set_description(tip));
            }
            let pressed = response.clicked();
            if pressed {
                actions.push(SliderAction::Quad);
            }
        }
        // The value: the field while it is open, a focus stop only then; at rest text,
        // which a click opens, no focus stop, since the track tells screen readers the
        // value as it reads.
        // The field a field high, in the middle of the top line, where the value at rest is;
        // its hover band the same.
        let above = (places.value.height() - t.sizes.field) / 2.0;
        let field_rect = places.value.shrink2(vec2(0.0, above));
        let value = if open {
            let inside = UiBuilder::new().max_rect(field_rect);
            let (response, typed) = field.show(&mut ui.new_child(inside));
            if let Some(value) = typed {
                shown = value;
                actions.push(SliderAction::Set { value, done: true });
            }
            // Closed once it has set or put back the value. Enter and Escape give the
            // focus back to the track, so the keyboard keeps its place; Tab and a click
            // elsewhere have put it where they meant to.
            if response.lost_focus() {
                ui.data_mut(|d| d.remove::<Field>(open_id));
                if ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) {
                    ui.memory_mut(|m| m.request_focus(id));
                }
            }
            None
        } else {
            let sense = if self.enabled {
                Sense::CLICK
            } else {
                Sense::hover()
            };
            Some(ui.interact(places.value, text_id, sense))
        };

        // The track shows this frame's value, and keeps its span until a reset, which
        // takes it back to the soft range.
        let (low, high) = widened_span((low, high), (min, max), shown);
        let reset = actions.contains(&SliderAction::Reset);
        // A painted track's stops follow the span it shows, widened or not.
        let painted = self.track.over(rest, (low, high));
        keep_span(ui, span_id, rest, (low, high), reset);
        // Where a value sits along the track, on its curve.
        let x_of = |v: f64| {
            x_at(
                travel,
                self.curve.set(fraction_of(v, low, high), (low, high)),
            )
        };

        // The track, last in the row's focus order. Screen readers hear the value as the
        // row writes it, with its unit, and the key that opens its field.
        let sense = if touch {
            Sense::focusable_noninteractive()
        } else if self.enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let track = ui.interact(places.track, id, sense);
        touch::disabled(&track, !self.enabled);
        track.widget_info(|| WidgetInfo::slider(self.enabled, shown, self.name));
        // Shift+F10, the Menu key and a screen reader's ShowContextMenu ask for the popup.
        keyed_popup |= self.enabled && menu_asked(ui.ctx(), &track);
        let heard = written(&tr, shown, self.decimals, signed, self.unit);
        let mac = ui.ctx().os() == OperatingSystem::Mac;
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_value(heard);
            node.set_min_numeric_value(min);
            node.set_max_numeric_value(max);
            if self.step > 0.0 {
                node.set_numeric_value_step(self.step);
            }
            node.set_keyboard_shortcut(open_key(mac));
            node.add_action(Action::SetValue);
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
        });

        // Drawing.
        if ui.is_rect_visible(row) {
            let painter = ui.painter();
            painter.galley(
                pos2(
                    places.label.left(),
                    places.label.center().y - label_galley.size().y / 2.0,
                ),
                label_galley,
                fade(t.colors.text),
            );

            let pointer_near =
                under_pointer(ui, row, Some(id)) || track.has_focus() || marker.has_focus();
            let centre = places.marker.center();
            match self.mark {
                Mark::Auto if self.before_match.is_some() => {
                    let square = Rect::from_center_size(centre, vec2(13.0, 13.0));
                    painter.rect_stroke(
                        square,
                        t.shape.radius_small - 1.0,
                        Stroke::new(1.0, fade(t.colors.text)),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        centre,
                        egui::Align2::CENTER_CENTER,
                        "A",
                        FontId::new(9.0, egui::FontFamily::Name(crate::fonts::SEMIBOLD.into())),
                        fade(t.colors.text),
                    );
                }
                mark => {
                    let hinted = pointer_near && self.enabled;
                    paint_keep_marker(painter, centre, mark == Mark::Kept, hinted, &t, fade);
                }
            }
            if marker.has_focus() {
                focus_ring(painter, places.marker, &t);
            }

            // The value at rest, its end 5 points from the row's, where the field's text
            // sits, so nothing moves as the field opens.
            if let Some(value) = &value {
                if self.enabled && value.hovered() {
                    painter.rect_filled(field_rect, t.shape.radius_small, t.colors.hover);
                }
                let end = pos2(
                    places.value.right() - field_inset(&t),
                    places.value.center().y,
                );
                let at = Align2::RIGHT_CENTER.anchor_size(end, resting.size()).min;
                painter.galley(at, resting, fade(t.colors.text));
            }

            let line = places.line;
            let shape = Line {
                line,
                travel,
                track: &painted,
                fill: self.fill,
                curve: self.curve,
                enabled: self.enabled,
            };
            paint_line(painter, &t, &shape, (low, high), shown, fade);
            if let Some(before) = self.before_match {
                let tick =
                    Rect::from_center_size(pos2(x_of(before), line.center().y), vec2(2.0, 14.0));
                painter.rect_filled(tick, 0.0, fade(t.colors.accent_text));
            }
            // The marker points at the value, centred on the track's middle: within the
            // strip's ends, which its stop keeps it inside where it crosses the track, and
            // within the row, over the top line's foot where it is taller than the strip, as
            // in Touch mode.
            let centre = pos2(x_of(shown), line.center().y);
            let within = Rect::from_x_y_ranges(places.track.x_range(), row.y_range());
            let clipped = painter.with_clip_rect(within.intersect(painter.clip_rect()));
            handle.paint(&clipped, centre, &track, &t, fade);
            // Around the whole row, as far out as a dropdown row's hover band, so it runs
            // into neither the top line nor the next row.
            if track.has_focus() {
                focus_ring_centred(painter, row.expand2(vec2(t.spacing.xs, 0.0)), &t);
            }
        }

        // A label cut short is whole in its tooltip, before the promise.
        let mut tip = if label_width > places.label.width() + 0.5 {
            self.label.to_owned()
        } else {
            String::new()
        };
        for line in self
            .promise
            .map(str::to_owned)
            .into_iter()
            .chain(self.before_match.map(|before| {
                let mut args = crate::i18n::Args::new();
                args.set("value", tr.format_number(before, self.decimals, signed));
                tr.text_with("slider-before-match", Some(&args))
            }))
        {
            if !tip.is_empty() {
                tip.push('\n');
            }
            tip.push_str(&line);
        }
        // A warning shown is heard first, before the tooltip's lines (decision 107).
        let described = self.warning.flatten().map(|message| match tip.is_empty() {
            true => message.to_owned(),
            false => format!("{message}\n{tip}"),
        });
        if !tip.is_empty() {
            track.tip(tip.clone());
            label.tip(tip);
        }
        if let Some(described) = described {
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_description(described));
        }
        marker.tip(marker_tip);
        if let Some(value) = value
            && self.enabled
        {
            if value.hovered() {
                pointer::request(ui.ctx(), Pointer::Text);
            }
            value.tip(tr.text(if mac {
                "slider-value-tip-mac"
            } else {
                "slider-value-tip"
            }));
        }

        // The slider popup: opened by the ways above, drawn and answered in the frame it
        // opens in, as a dropdown is. Its live values and its end are this row's actions.
        let opened_id = id.with("opened");
        if self.enabled && (asked || keyed_popup) && !popup::is_open(ui.ctx(), popup_id) {
            let spec = popup::slider::Spec {
                row,
                label: places.label,
                value_at: places.value,
                strip: places.track,
                line: places.line,
                text: self.label.to_owned(),
                name: self.name.to_owned(),
                value: self.value,
                low,
                high,
                min,
                max,
                decimals: self.decimals,
                step,
                unit: self.unit.map(str::to_owned),
                signed,
                track: painted.into_owned(),
                fill: self.fill,
                curve: self.curve,
                keyboard: keyed_popup && !asked,
            };
            let request = popup::Request::slider(row, self.name, spec).opened_by(id);
            ui.data_mut(|d| d.insert_temp(opened_id, self.value));
            popup::open(ui.ctx(), popup_id, request);
        }
        if popup::is_open(ui.ctx(), popup_id) {
            popup::show(ui.ctx());
        }
        match popup::answer(ui.ctx(), popup_id) {
            Some(popup::Answer::Live(value)) => {
                actions.push(SliderAction::Set { value, done: false });
            }
            Some(popup::Answer::Set(value)) => {
                actions.push(SliderAction::Set { value, done: true });
            }
            Some(popup::Answer::Cancelled) => {
                let value = ui
                    .data(|d| d.get_temp::<f64>(opened_id))
                    .unwrap_or(self.value);
                actions.push(SliderAction::Cancel { value });
            }
            Some(popup::Answer::Chosen(_) | popup::Answer::Typed(_) | popup::Answer::Dismissed)
            | None => {}
        }

        // One action a frame: resetting wins over cancelling and setting, which never share one.
        actions.sort_by_key(|a| match a {
            SliderAction::Reset => 0,
            SliderAction::Cancel { .. } => 1,
            SliderAction::Set { .. } => 1,
            SliderAction::ToggleKeep => 2,
            SliderAction::Quad | SliderAction::Picker(_) => 3,
        });
        actions.into_iter().next()
    }
}

/// Where the value field is: clicked open, taking the focus on the next frame, or open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Clicked,
    Open,
}

/// What a finger's drag on a row in Touch mode has become, kept while it lasts: until it
/// moves further than a tap may, it is neither.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Finger {
    /// Moving the value from `from`, the value as the finger pressed, by the finger's
    /// travel from `x`, where it pressed.
    Sideways { from: f64, x: f32 },
    /// Scrolling the panel, the value left alone.
    Scrolling,
}

/// A finger's drag on a row in Touch mode, `finger` the row's response, `value` the row's
/// value now: the value it moves to and whether the drag has ended, `moved` making it from
/// the value the finger pressed on and how far it has gone sideways. Its first move further
/// than a tap may decides it: more sideways than vertical moves the value, otherwise it
/// scrolls the panel the row is in up and down, by the finger's whole travel, and sets
/// nothing. A tap sets nothing either.
///
/// A touch the system cancels, as Android's back swipe does, ends the drag as a lifted
/// finger does, keeping the value it reached, `value`, sent done (decision 122): egui-winit
/// makes it no release, only the pointer gone, so egui would hold the drag until the next
/// touch. Where the app has given egui that release already, as its Android hook does, the
/// drag has stopped and ends as a lift; either way it is sent done once.
fn finger_drag(
    ui: &Ui,
    finger: &Response,
    value: f64,
    moved: impl Fn(f64, f32) -> f64,
) -> Option<(f64, bool)> {
    let id = finger.id;
    let held = ui.data(|d| d.get_temp::<Finger>(id));
    let cancelled = ui.input(|i| {
        (i.events.iter()).any(|e| {
            matches!(
                e,
                Event::Touch {
                    phase: TouchPhase::Cancel,
                    ..
                }
            )
        })
    });
    if cancelled && finger.dragged() {
        ui.data_mut(|d| d.remove::<Finger>(id));
        ui.ctx().stop_dragging();
        return match held {
            Some(Finger::Sideways { .. }) => Some((value, true)),
            Some(Finger::Scrolling) | None => None,
        };
    }
    if !finger.dragged() {
        ui.data_mut(|d| d.remove::<Finger>(id));
        return match (held, finger.interact_pointer_pos()) {
            (Some(Finger::Sideways { from, x }), Some(at)) if finger.drag_stopped() => {
                Some((moved(from, at.x - x), true))
            }
            _ => None,
        };
    }
    // Up and down alone: the panel scrolls no other way, and what it leaves would scroll the
    // next area drawn that does, the Browser's row. At once, as the finger moves, until an
    // area that takes the scroll does ([`taking_finger_scroll`]).
    let scroll =
        |by: Vec2| ui.scroll_with_delta_animation(vec2(0.0, by.y), ScrollAnimation::none());
    let held = match held {
        Some(held) => {
            if held == Finger::Scrolling {
                scroll(finger.drag_delta());
            }
            held
        }
        None => {
            let slop = ui.ctx().options(|o| o.input_options.max_click_dist);
            let (origin, total) =
                ui.input(|i| (i.pointer.press_origin(), i.pointer.total_drag_delta()));
            let (origin, total) = (origin?, total?);
            if total.length() <= slop {
                return None;
            }
            let held = if total.x.abs() > total.y.abs() {
                Finger::Sideways {
                    from: value,
                    x: origin.x,
                }
            } else {
                scroll(total);
                hand_scroll(ui, total.y);
                Finger::Scrolling
            };
            ui.data_mut(|d| d.insert_temp(id, held));
            held
        }
    };
    match held {
        Finger::Sideways { from, x } => {
            let at = finger.interact_pointer_pos()?;
            Some((moved(from, at.x - x), false))
        }
        Finger::Scrolling => None,
    }
}

/// A finger's scroll a slider row hands to the scroll area round it, in Touch mode: the
/// area listens while its content is drawn ([`taking_finger_scroll`]), and a row that
/// decides on a scroll hands it over, with how far the finger had gone up or down by then.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Handing {
    #[default]
    Listening,
    Handed(f32),
}

/// Where [`Handing`] is kept while an area listens.
fn handing_id() -> egui::Id {
    egui::Id::unique("apertrust-ui handed finger scroll")
}

/// Hands the scroll a row's finger has become, `by` its travel down so far, to the scroll
/// area round `ui` where that area takes it.
fn hand_scroll(ui: &Ui, by: f32) {
    ui.data_mut(|d| {
        if d.get_temp(handing_id()) == Some(Handing::Listening) {
            d.insert_temp(handing_id(), Handing::Handed(by));
        }
    });
}

/// Shows `area`, named `name`, so that a finger's scroll that a slider row in it decides on
/// in Touch mode becomes the area's own drag, as one that starts between its rows is: egui's
/// fling as the finger lifts and its rubber band at the ends. The row scrolls by the
/// finger's travel so far and hands the scroll over ([`hand_scroll`]); once the content is
/// drawn, the area takes egui's drag on its background, `id.with("area")` in egui 0.38's
/// `ScrollArea`, and starts the next pass moved by that travel, held at its ends, egui's
/// rubber band being private; the drag drops the row's own scroll, an animated area's
/// target. Where the area has no such drag, its content fitting or egui seeing no touch
/// screen, the row goes on scrolling by the finger's moves.
pub(super) fn taking_finger_scroll<R>(
    ui: &mut Ui,
    name: &str,
    area: egui::ScrollArea,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let ctx = ui.ctx().clone();
    let at = ui.make_persistent_id(("handed finger scroll", name));
    let area = match ctx.data_mut(|d| d.remove_temp::<f32>(at)) {
        Some(y) => area.vertical_scroll_offset(y),
        None => area,
    };
    let outer = ctx.data_mut(|d| d.remove_temp::<Handing>(handing_id()));
    ctx.data_mut(|d| d.insert_temp(handing_id(), Handing::Listening));
    let out = area.id_salt(name).show(ui, add);
    let handed = ctx.data_mut(|d| {
        let handed = d.remove_temp::<Handing>(handing_id());
        if let Some(outer) = outer {
            d.insert_temp(handing_id(), outer);
        }
        handed
    });
    let drag = out.id.with("area");
    if let Some(Handing::Handed(by)) = handed
        && ctx.read_response(drag).is_some()
    {
        let end = (out.content_size.y - out.inner_rect.height()).max(0.0);
        let y = (out.state.unclamped_offset().y - by).clamp(0.0, end);
        ctx.data_mut(|d| d.insert_temp(at, y));
        ctx.set_dragged_id(drag);
    }
    out
}

/// The key that opens the slider popup on the focused track, as screen readers are told it
/// and as the app's actions spell it: Return on the Mac, Enter elsewhere (decision 42).
fn open_key(mac: bool) -> &'static str {
    if mac { "Return" } else { "Enter" }
}

/// A value as darktable's `dt_bauhaus_slider_get_text` writes it: its decimals in the
/// language's format, `+` before zero and above while `signed`, then its unit through
/// `unit`, the message that places it, such as `unit-ev-value`.
pub(crate) fn written(
    tr: &crate::Translator,
    value: f64,
    decimals: usize,
    signed: bool,
    unit: Option<&str>,
) -> String {
    let number = tr.format_number(value, decimals, signed);
    match unit {
        Some(unit) => {
            let mut args = crate::i18n::Args::new();
            args.set("value", number);
            tr.text_with(unit, Some(&args))
        }
        None => number,
    }
}

/// How a track is drawn: its line, the marker's travel along it, its look, and whether it
/// fills.
pub(crate) struct Line<'a> {
    /// The track as drawn, `shape.track` thick.
    pub line: Rect,
    /// Where the marker's centre runs along it.
    pub travel: Rangef,
    pub track: &'a Track,
    pub fill: bool,
    pub curve: SliderCurve,
    pub enabled: bool,
}

/// Draws the track `shape` of a span `(low, high)` with its fill up to `shown`, as the
/// row and the slider popup draw it; `fade` dims it on a disabled row.
pub(crate) fn paint_line(
    painter: &egui::Painter,
    t: &Theme,
    shape: &Line<'_>,
    (low, high): (f64, f64),
    shown: f64,
    fade: impl Fn(Color32) -> Color32,
) {
    let Line {
        line,
        travel,
        track,
        curve,
        ..
    } = *shape;
    match track {
        Track::Plain => {
            painter.rect_filled(line, t.shape.track / 2.0, fade(t.colors.slider_track));
        }
        // A ramp is cut to the span before it is drawn (`Track::over`), so its stops are
        // fractions of it.
        Track::Gradient(stops) | Track::Ramp { stops, .. } => {
            let stops = along_curve(stops, curve, (low, high));
            painter.add(gradient(line, &stops, shape.enabled));
        }
    }
    if shape.fill {
        // From 0's place on a linear track, darktable's origin, to the value's on the
        // curve (`_draw_baseline`).
        let (origin, value) = fill_ends(low, high, shown);
        let value = curve.set(value, (low, high));
        // From the track's very end where 0 is held there, rounded as the track is:
        // the marker's travel stops short of the end, which would leave it unfilled.
        let r = (t.shape.track / 2.0).round() as u8;
        let (a, corners) = if origin == 0.0 {
            let corners = CornerRadius {
                nw: r,
                sw: r,
                ..CornerRadius::ZERO
            };
            (line.left(), corners)
        } else if origin == 1.0 {
            let corners = CornerRadius {
                ne: r,
                se: r,
                ..CornerRadius::ZERO
            };
            (line.right(), corners)
        } else {
            (x_at(travel, origin), CornerRadius::ZERO)
        };
        let b = x_at(travel, value);
        let moved = Rect::from_x_y_ranges(a.min(b)..=a.max(b), line.y_range());
        let colour = match track {
            Track::Plain => t.colors.slider_fill,
            Track::Gradient(_) | Track::Ramp { .. } => Color32::from_white_alpha(166),
        };
        painter.rect_filled(moved, corners, fade(colour));
    }
}

/// The fraction of the track's span, from `low` to `high`, that `value` lies at, held to
/// its ends.
fn fraction_of(value: f64, low: f64, high: f64) -> f32 {
    let span = (high - low).max(f64::EPSILON);
    ((value - low) / span).clamp(0.0, 1.0) as f32
}

/// The fill's ends, as fractions of the track's span from `low` to `high`: from darktable's
/// origin, the value shown as 0 held to the track's ends, to `shown`
/// (`dt_bauhaus_draw_baseline`). The default has no part in it.
fn fill_ends(low: f64, high: f64, shown: f64) -> (f32, f32) {
    (fraction_of(0.0, low, high), fraction_of(shown, low, high))
}

/// The x a fraction `f` of the track's span puts the marker at, along its `travel`.
fn x_at(travel: Rangef, f: f32) -> f32 {
    travel.min + f * travel.span()
}

/// The fraction of the track's span a pointer at `x` sets: along the marker's `travel`, so
/// a press at or past either end of the strip gives that end.
fn fraction_at(travel: Rangef, x: f32) -> f32 {
    if travel.span() <= 0.0 {
        return 0.5;
    }
    ((x - travel.min) / travel.span()).clamp(0.0, 1.0)
}

/// Where the row's parts go, from the theme's sizes. The top line, a field high and at
/// least a target, holds the label and its marker at the start and the quad and the value
/// at the end; under it the track's strip runs the row's full width, with `spacing.xxs`
/// under it, and what the row has left is over the top line.
struct Places {
    label: Rect,
    marker: Rect,
    /// The marker's press: its column, or a target round it where the column is narrower,
    /// held to the room before the quad and the value, moved back from them first and
    /// narrowed only at the line's start.
    marker_target: Rect,
    quad: Rect,
    value: Rect,
    /// The strip: where the pointer drags the value.
    track: Rect,
    /// The track as drawn, `shape.track` thick.
    line: Rect,
}

impl Places {
    /// `label` is the width of the label's text, which gets at most what the rest of the
    /// top line leaves; its marker follows it. `quad`: whether the row has one. `value`:
    /// the value's width, its text and hover band at rest or the field while open, at the
    /// line's end.
    fn across(row: Rect, t: &Theme, quad: bool, label: f32, value: f32) -> Places {
        let gap = t.spacing.xs;
        let s = &t.sizes;
        let track = Places::strip(row, t);
        // The line in the strip's middle, 6 points under its top in a 16-point strip, as the
        // wireframe draws it (`docs/gui.md`, How the rows are laid out): Standard's marker,
        // 5.5 points each way of the line's middle with its outline, then stays inside it,
        // and Touch mode's, 9 each way, inside the row, whose foot is 10 under the line.
        let line_top = track.top() + (track.height() - t.shape.track) / 2.0;
        let line = Rect::from_x_y_ranges(row.x_range(), line_top..=line_top + t.shape.track);
        // The top line and the quad, a field high and at least a target.
        let side = s.target_of(s.field);
        let top = Rect::from_x_y_ranges(row.x_range(), track.top() - side..=track.top());
        let value = Rect::from_x_y_ranges(top.right() - value..=top.right(), top.y_range());
        let quad_rect = Rect::from_x_y_ranges(
            value.left() - gap - side..=value.left() - gap,
            top.y_range(),
        );
        let end = if quad { quad_rect.left() } else { value.left() } - gap;
        let room = (end - gap - s.marker_column - top.left()).max(0.0);
        let label = Rect::from_min_size(top.min, vec2(label.min(room), top.height()));
        let marker = Rect::from_min_size(
            pos2(label.right() + gap, top.top()),
            vec2(s.marker_column, top.height()),
        );
        let wide = vec2(s.target_of(marker.width()), marker.height());
        let target = Rect::from_center_size(marker.center(), wide);
        let back = (end.max(marker.right()) - target.right()).min(0.0);
        let target = target.translate(vec2(back, 0.0));
        let marker_target = Rect::from_x_y_ranges(
            target.left().max(top.left()).min(marker.left())..=target.right(),
            target.y_range(),
        );
        Places {
            label,
            marker,
            marker_target,
            quad: quad_rect,
            value,
            track,
            line,
        }
    }

    /// The track's strip, the row's full width at its bottom, with `spacing.xxs` under it.
    fn strip(row: Rect, t: &Theme) -> Rect {
        let bottom = row.bottom() - t.spacing.xxs;
        Rect::from_x_y_ranges(row.x_range(), bottom - t.sizes.track_strip..=bottom)
    }
}

/// What a reciprocal step of `by` in `1 / value`, signed, moves `value` by, darktable master's
/// `_slider_reciprocal_delta` in `f64`: a step up past `1 / value = 0` lands on `max`. Its
/// zoom is always 1 here, as the track never spans less than its rest.
fn reciprocal_delta(value: f64, by: f64, max: f64) -> f64 {
    let inverse = 1.0 / value - by;
    let target = if inverse > 1.0 / max {
        1.0 / inverse
    } else {
        max
    };
    target - value
}

/// Where a control's widened span is kept in memory, whichever view of the control keeps
/// it: a tool's slider row ([`SliderRow::span_of`]) and its colour wheel, so a value that
/// widened one widens the other, and a reset of either takes both back to the soft range.
pub fn control_span_id(tool: &str, control: &str) -> Id {
    Id::unique(("control span", tool, control))
}

/// A row's span at rest: its soft range inside its range, or the range.
pub fn rest_span(soft: Option<&RangeInclusive<f64>>, (min, max): (f64, f64)) -> (f64, f64) {
    soft.map_or((min, max), |soft| {
        (soft.start().clamp(min, max), soft.end().clamp(min, max))
    })
}

/// The span a row kept in memory under `id` while it was widened, if it widened from this
/// `rest`; a moved rest starts the span again (decision 30). `range` holds it.
pub fn kept_span(ui: &Ui, id: Id, rest: (f64, f64), (min, max): (f64, f64)) -> (f64, f64) {
    ui.data(|d| d.get_temp::<((f64, f64), (f64, f64))>(id))
        .filter(|(from, _)| *from == rest)
        .map_or(rest, |(_, (low, high))| {
            (low.max(min).min(rest.0), high.min(max).max(rest.1))
        })
}

/// A span widened to reach `value`, never beyond `range`, as darktable's
/// `dt_bauhaus_slider_set` widens a slider's visible range.
pub fn widened_span((low, high): (f64, f64), (min, max): (f64, f64), value: f64) -> (f64, f64) {
    let value = value.clamp(min, max);
    (low.min(value), high.max(value))
}

/// Keeps a widened `span` in memory under `id` until the row is reset or the span is back
/// at its `rest`.
pub fn keep_span(ui: &Ui, id: Id, rest: (f64, f64), span: (f64, f64), reset: bool) {
    ui.data_mut(|d| {
        if reset || span == rest {
            d.remove::<((f64, f64), (f64, f64))>(id);
        } else {
            d.insert_temp(id, (rest, span));
        }
    });
}

/// darktable's `dt_bauhaus_slider_get_step` for a slider given none, over the span from
/// `low` to `high` in the units shown: a hundredth of its top, the smaller of its width
/// and its larger end's size, taken to 1 or 5 times a power of ten, and 1 from a top of
/// 100.
fn zoom_step(low: f64, high: f64) -> f64 {
    let top = (high - low).min(low.abs().max(high.abs()));
    if top >= 100.0 {
        return 1.0;
    }
    let log = (top / 100.0).log10();
    let digits = (log + 0.1).floor();
    let step = 10f64.powf(digits);
    if log - digits > 0.5 { step * 5.0 } else { step }
}

/// How many places along the track a band is sampled at where the slider's curve is not
/// linear ([`along_curve`]).
const CURVE_STOPS: usize = 48;

/// The colour stops `stops`, fractions of the span `span` the track shows, as places along
/// the track under `curve`: the colour at each place is the colour of the value there, so
/// the band follows the curve as the handle does. A linear curve leaves them as they are;
/// under another, the band is sampled at [`CURVE_STOPS`] places, as its colours between two
/// stops no longer run evenly along the track, and at each stop's own place.
fn along_curve(
    stops: &[(f32, Color32)],
    curve: SliderCurve,
    span: (f64, f64),
) -> Cow<'_, [(f32, Color32)]> {
    if matches!(curve, SliderCurve::Linear) || stops.is_empty() {
        return Cow::Borrowed(stops);
    }
    // Each stop at its own place, so its colour is exact there, and the rest sampled
    // evenly along the track.
    let at_stops = stops.iter().map(|&(at, _)| curve.set(at, span));
    let even = (0..=CURVE_STOPS).map(|i| i as f32 / CURVE_STOPS as f32);
    let mut places: Vec<f32> = at_stops.chain(even).collect();
    places.sort_by(f32::total_cmp);
    places.dedup();
    Cow::Owned(
        places
            .into_iter()
            .map(|place| (place, colour_at(stops, curve.get(place, span))))
            .collect(),
    )
}

/// The colour of the band `stops` at `at`, a fraction of the span: between two stops, as the
/// band's mesh blends them; before the first and after the last, the end colours.
fn colour_at(stops: &[(f32, Color32)], at: f32) -> Color32 {
    let next = stops.iter().position(|&(place, _)| place >= at);
    match next.and_then(|i| Some((stops.get(i.checked_sub(1)?)?, stops.get(i)?))) {
        Some((&(from, before), &(to, after))) => {
            let t = if to > from {
                (at - from) / (to - from)
            } else {
                1.0
            };
            before.lerp_to_gamma(after, t)
        }
        None => match next {
            Some(_) => stops
                .first()
                .map_or(Color32::TRANSPARENT, |&(_, colour)| colour),
            None => stops
                .last()
                .map_or(Color32::TRANSPARENT, |&(_, colour)| colour),
        },
    }
}

/// A colour band across `rect`, dimmed when the row is disabled.
fn gradient(rect: Rect, stops: &[(f32, Color32)], enabled: bool) -> Mesh {
    let mut mesh = Mesh::default();
    let place = |f: f32| rect.left() + f.clamp(0.0, 1.0) * rect.width();
    for (i, &(at, colour)) in stops.iter().enumerate() {
        let colour = if enabled {
            colour
        } else {
            colour.gamma_multiply(0.6)
        };
        let x = place(at);
        mesh.colored_vertex(Pos2::new(x, rect.top()), colour);
        mesh.colored_vertex(Pos2::new(x, rect.bottom()), colour);
        if i > 0 {
            let n = mesh.vertices.len() as u32;
            mesh.add_triangle(n - 4, n - 3, n - 2);
            mesh.add_triangle(n - 3, n - 1, n - 2);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use std::ops::RangeInclusive;

    use egui::{Rangef, Rect, Shape, vec2};

    use super::{SliderCurve, SliderRow, along_curve, colour_at, fill_ends, fraction_at, x_at};
    use crate::components::Marker;
    use crate::testing::harness;
    use crate::theme::Sizes;
    use crate::{Mode, Theme};

    /// A 300-point track, as a 320-point Tools panel's rows have.
    const TRACK: Rangef = Rangef {
        min: 10.0,
        max: 310.0,
    };

    /// The sizes in `mode`, Standard's or Touch mode's larger markers.
    fn sizes(mode: Mode) -> Sizes {
        Theme::default().in_mode(mode).sizes
    }

    #[test]
    fn the_ends_put_each_marker_flush_with_the_track_s_ends() {
        for mode in [Mode::Standard, Mode::Touch] {
            let sizes = &sizes(mode);
            for marker in Marker::ALL {
                let travel = marker.travel(TRACK, sizes);
                let stop = marker.stop(sizes);
                assert_eq!(x_at(travel, 0.0), TRACK.min + stop, "{mode:?} {marker:?}");
                assert_eq!(x_at(travel, 1.0), TRACK.max - stop, "{mode:?} {marker:?}");
            }
        }
    }

    #[test]
    fn the_fill_starts_at_the_shown_0_on_every_marker_s_travel() {
        for (mode, stop) in [(Mode::Standard, 5.75), (Mode::Touch, 8.75)] {
            let sizes = &sizes(mode);
            // Exposure's −4 to +4: 0 half way along, the track's middle for every marker,
            // since each stops alike at both ends.
            for marker in Marker::ALL {
                let travel = marker.travel(TRACK, sizes);
                let (origin, _) = fill_ends(-4.0, 4.0, 1.0);
                // Touch mode's triangle stops at no whole fraction of a point.
                let x = x_at(travel, origin);
                assert!((x - 160.0).abs() < 1e-4, "{mode:?} {marker:?}: {x}");
            }
            // A quarter of the way, −2 to +6, inside the square's travel, not the track's:
            // 5.75 in from each end in Standard, 8.75 in Touch mode.
            let travel = Marker::Square.travel(TRACK, sizes);
            let (origin, _) = fill_ends(-2.0, 6.0, 1.0);
            let span = TRACK.span() - 2.0 * stop;
            assert_eq!(x_at(travel, origin), TRACK.min + stop + 0.25 * span);
        }
    }

    #[test]
    fn a_default_other_than_0_places_no_fill() {
        // Colour Calibration's gamut compression, 0 to 5, default 1: from 0 at its default,
        // and from 0 moved either side of it, as darktable's.
        assert_eq!(fill_ends(0.0, 5.0, 1.0), (0.0, 0.2));
        assert_eq!(fill_ends(0.0, 5.0, 0.5), (0.0, 0.1));
        assert_eq!(fill_ends(0.0, 5.0, 4.0), (0.0, 0.8));
    }

    #[test]
    fn a_range_spanning_0_fills_from_its_middle_either_way() {
        // Exposure's −4 to +4.
        assert_eq!(fill_ends(-4.0, 4.0, 0.0), (0.5, 0.5));
        assert_eq!(fill_ends(-4.0, 4.0, 2.0), (0.5, 0.75));
        assert_eq!(fill_ends(-4.0, 4.0, -2.0), (0.5, 0.25));
    }

    #[test]
    fn a_range_without_0_fills_from_its_nearer_end() {
        // All positive, as JPEG's quality, 5 to 100: from its start.
        assert_eq!(fill_ends(5.0, 100.0, 5.0), (0.0, 0.0));
        assert_eq!(fill_ends(5.0, 100.0, 52.5), (0.0, 0.5));
        // All negative: from its end.
        assert_eq!(fill_ends(-8.0, -2.0, -5.0), (1.0, 0.5));
        assert_eq!(fill_ends(-8.0, -2.0, -2.0), (1.0, 1.0));
    }

    #[test]
    fn a_pointer_at_the_track_s_very_end_gives_its_end() {
        let sizes = &sizes(Mode::Standard);
        for marker in Marker::ALL {
            let travel = marker.travel(TRACK, sizes);
            assert_eq!(fraction_at(travel, TRACK.min), 0.0);
            assert_eq!(fraction_at(travel, TRACK.max), 1.0);
            // Anywhere inside the stop is the end too, and past it.
            assert_eq!(
                fraction_at(travel, TRACK.min + marker.stop(sizes) / 2.0),
                0.0
            );
            assert_eq!(fraction_at(travel, TRACK.max + 20.0), 1.0);
            // The marker's own place maps back to its fraction.
            assert!((fraction_at(travel, x_at(travel, 0.3)) - 0.3).abs() < 1e-6);
        }
    }

    #[test]
    fn a_track_too_short_for_the_stops_keeps_the_marker_in_its_middle() {
        let travel = Marker::Circle.travel(Rangef::new(0.0, 10.0), &sizes(Mode::Standard));
        assert_eq!(x_at(travel, 0.0), 5.0);
        assert_eq!(x_at(travel, 1.0), 5.0);
        assert_eq!(fraction_at(travel, 0.0), 0.5);
    }

    /// The rectangles in the fill's colour a row of gamut compression's, 0 to 5, default
    /// 1, paints at `value`, with its fill or without, and its track's line.
    fn painted(value: f64, fill: bool) -> (Vec<Rect>, Rect) {
        painted_on(value, 0.0..=5.0, fill)
    }

    /// [`painted`] on a row of the range `range`.
    fn painted_on(value: f64, range: RangeInclusive<f64>, fill: bool) -> (Vec<Rect>, Rect) {
        let mut harness = harness()
            .with_size(vec2(320.0, 60.0))
            .with_context_setup(|ctx| crate::install(ctx, Theme::default()))
            .build_ui(move |ui| {
                let row = SliderRow::new("Gamut compression", value, range.clone()).decimals(2);
                let row = if fill { row } else { row.no_fill() };
                row.show(ui);
            });
        harness.run();
        let colours = Theme::default().colors;
        let rects = |colour| -> Vec<Rect> {
            (harness.output().shapes.iter())
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Rect(rect) if rect.fill == colour => Some(rect.rect),
                    _ => None,
                })
                .collect()
        };
        let lines = rects(colours.slider_track);
        assert_eq!(lines.len(), 1, "{lines:?}");
        (rects(colours.slider_fill), lines[0])
    }

    #[test]
    fn a_row_fills_from_0_at_a_default_other_than_0() {
        let (fills, line) = painted(1.0, true);
        assert_eq!(fills.len(), 1, "{fills:?}");
        // From the track's very start, short of which the marker's travel stops, a fifth
        // of the way along.
        let fill = fills[0];
        assert_eq!(fill.left(), line.left(), "{fill:?} on {line:?}");
        assert!(fill.width() > 0.15 * line.width(), "{fill:?} on {line:?}");
    }

    #[test]
    fn a_range_without_0_fills_from_the_track_s_very_end() {
        // All positive: from the very start; all negative: from the very end.
        let (fills, line) = painted_on(50.0, 5.0..=100.0, true);
        assert_eq!(fills[0].left(), line.left(), "{fills:?} on {line:?}");
        let (fills, line) = painted_on(-5.0, -8.0..=-2.0, true);
        assert_eq!(fills[0].right(), line.right(), "{fills:?} on {line:?}");
        // Spanning 0, from 0 along the marker's travel: the middle.
        let (fills, line) = painted_on(2.0, -4.0..=4.0, true);
        assert_eq!(fills[0].left(), line.center().x, "{fills:?} on {line:?}");
    }

    #[test]
    fn no_fill_draws_none() {
        let (fills, _) = painted(1.0, false);
        assert_eq!(fills, []);
        let (fills, _) = painted(4.0, false);
        assert_eq!(fills, []);
    }

    #[test]
    fn a_key_s_step_on_the_log_curve_is_darktable_s_ratio() {
        // darktable's `_slider_add_step` on `_curve_log10`: `value · (0.97^(−steps) − 1)`,
        // in f32, whatever the step given; a step, Shift's ten and Ctrl's tenth.
        for value in [10.0f32, 100.0, 1000.0] {
            for steps in [1.0f32, -1.0, 10.0, 0.1] {
                let darktable = value * (0.97f32.powf(-steps) - 1.0);
                let moved = SliderCurve::Log10.moved(f64::from(value), f64::from(steps), 0.5);
                assert_eq!(moved, f64::from(darktable), "{value} by {steps}");
            }
        }
        // As far in proportion from 10 as from 1000: about 3.1% a step.
        assert!((SliderCurve::Log10.moved(10.0, 1.0, 0.5) - 0.309).abs() < 1e-3);
        // 0 never moves, as darktable's.
        assert_eq!(SliderCurve::Log10.moved(0.0, 1.0, 0.5), 0.0);
        // Elsewhere the step given, whatever the value.
        assert_eq!(SliderCurve::Linear.moved(1000.0, -2.0, 0.5), -1.0);
    }
    /// Under a curve, a colour band gives each place along the track the colour of the value
    /// there, as the handle's place is: a temperature's colour is under it whatever the
    /// Temperature Scale. A linear curve leaves the band as it is.
    #[test]
    fn a_band_under_a_curve_gives_each_place_its_value_s_colour() {
        use egui::Color32;
        let stops = [
            (0.0, Color32::from_rgb(0x5B, 0x7F, 0xD6)),
            (0.4, Color32::from_rgb(0xE6, 0xE6, 0xDF)),
            (1.0, Color32::from_rgb(0xE2, 0xC1, 0x4F)),
        ];
        let span = (1901.0, 25000.0);
        let squared = SliderCurve::Spanned {
            set: |position, _| position.sqrt(),
            get: |place, _| place * place,
        };
        for curve in [SliderCurve::Log10, squared] {
            let band = along_curve(&stops, curve, span);
            for position in [0.0, 0.05, 0.13, 0.2, 0.4, 0.55, 0.8, 1.0] {
                let place = curve.set(position, span);
                let (shown, wanted) = (colour_at(&band, place), colour_at(&stops, position));
                let off = (0..3)
                    .map(|c| shown[c].abs_diff(wanted[c]))
                    .max()
                    .unwrap_or(0);
                assert!(
                    off <= 2,
                    "{curve:?} at {position}: {shown:?} for {wanted:?}"
                );
            }
        }
        assert_eq!(*along_curve(&stops, SliderCurve::Linear, span), stops);
    }
}
