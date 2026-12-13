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

//! The equalizer: the tone equalizer's graph of its bands, as darktable draws it at
//! the top of its Advanced tab, the Tones tab's second view here (`src/iop/toneequal.c`, `_init_drawing` and `area_draw`),
//! in Apertrust's theme. Each band is a node over its exposure, 1 EV apart up to +0 EV,
//! −8 EV to +0 EV for darktable's nine, its correction from +2 EV at the top to −2 EV at
//! the bottom, with a bar from the ground, 0 EV, to it; through them the curve the caller
//! gives, the one the operation renders, in the warning colour when no curve fits them;
//! and behind them, once the engine has measured it, the mask's histogram, with
//! darktable's warning sign at the top right while the mask's 95th percentile lies above
//! −0.1 EV and at the top left while its 5th lies below −7.9 EV.
//!
//! It knows nothing of the fit: the caller gives the bands, the curve sampled over their
//! exposures, whether the fit failed, and the curve's smoothing σ, which sets how far a
//! drag reaches.
//!
//! - **Pointer:** as darktable's (`area_motion_notify`, `set_new_params_interactive`,
//!   `area_enter_leave_notify`), a drag anywhere on the graph moves the bands around the
//!   pointer's exposure: each step of the pointer moves every band by its rise, the graph's
//!   height being 4 EV, times a Gaussian of the band's distance from the exposure the
//!   pointer left, of variance σ⁴/4, then settles them on the curve that gives, as the
//!   caller says ([`Equalizer::settle`]), which keeps them within ±2 EV as darktable's
//!   `pixel_correction` does; without a settle each band is kept within ±2 EV itself. A
//!   caller that holds the rule hands it over whole instead ([`Equalizer::raise`]), as the
//!   app hands it the rule the Tone equalizer's scroll on the photo follows. The
//!   pointer leaving the graph ends the drag, as the release does. Under the pointer a ring
//!   on the curve, of radius σ/√2, shows how far a drag reaches, and the node in reach of
//!   it is drawn larger. A double-click resets every band, as the tooltip says.
//! - **Reading:** where a photo mode reads the photo (decision 139), the caller hands over
//!   the zone it read ([`Equalizer::reading`]): a dashed line at it and, while the pointer
//!   is not on the graph, a ring of the same radius on the curve; for an area also the
//!   bands within 0.45 EV of it tinted and its darkest to brightest zones shaded, a point
//!   shading no band. The other way, [`Equalizer::show_at`] hands the caller the exposure
//!   under the pointer, which the app's readouts under the graph show in place of the
//!   photo mode's.
//! - **Keys:** Tab focuses the graph. Page Up and Page Down choose the previous and the
//!   next node, Home and End the first and the last; the arrow keys move the chosen one by
//!   its step (Shift ten steps, Ctrl a tenth, Option on the Mac), up and right raising it,
//!   never by less than the last decimal shown, each press with the modifiers it came with
//!   and held within the two stops before the next; Delete resets it and Shift with Delete
//!   resets them all; no arrow moves a band during a drag. Other keys with Ctrl, and the
//!   arrows with another of the app's modifiers, are left to the app.
//! - **Screen readers:** the graph is a group named by its full name, described by its
//!   keys and by where the mask overflows the bands, which darktable's sign says with no
//!   words; each node is a slider named by its band, the chosen one active.
//!
//! A drag reports every change and once more, marked done, on release, so history merges
//! it into one step.
//!
//! It is a graph on the band graph ([`BandGraph`]), which owns the nodes, the keys, the
//! screen readers' sliders and the double-click; the graph supplies its axes, its drag by
//! darktable's falloff, its histogram, warnings and reach ring.
//!
//! [`BandGraph`]: super::band_graph::BandGraph

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};

use super::band_graph::{self, BandGraph, Graph, REACH, Report};
use super::under_pointer;
use crate::Tip as _;
use crate::{Theme, Translator, theme, translator};

/// The correction the graph spans either way of its ground, EV: darktable's spans 4 EV.
const SPAN: f32 = 2.0;
/// The graph's height over its width: the wireframe's 160 over 256, at the Tools panel's
/// 320 points.
const ASPECT: f32 = 0.625;
/// The ring under the pointer: darktable's 1.5.
const RING_WIDTH: f32 = 1.5;
/// How close in x to a node the pointer must be to reach it: darktable's 0.45 of the
/// nodes' spacing.
const NEAR: f32 = 0.45;
/// The dashed line at a reading's zone: its dashes and the gaps between them.
const READING_DASH: f32 = 4.0;
const READING_GAP: f32 = 3.0;
/// How strongly an area's darkest to brightest zones are shaded.
const SPAN_SHADE: f32 = 0.25;
/// The tallest bin's height, as a share of the graph's: darktable's 0.96.
const HISTOGRAM_TOP: f32 = 0.96;
/// Where darktable warns that the mask overflows the bands: its 95th percentile above
/// −0.1 EV, its 5th below −7.9 EV.
const OVERFLOWS_HIGH: f32 = -0.1;
const OVERFLOWS_LOW: f32 = -7.9;
/// The warning sign's side: darktable's two lines of text.
const WARNING: f32 = 18.0;
/// The Zones strip's height: the warning sign's and the insets about it, twice.
pub(super) const STRIP: f32 = 2.0 * WARNING + 8.0;
/// One key press, unless the caller sets it: darktable's bands' 0.01 EV.
const STEP: f32 = 0.01;
/// darktable's default smoothing, √2.
const SMOOTHING: f32 = std::f32::consts::SQRT_2;

/// The histogram behind the bands: what the engine measured of the mask, as plain data.
#[derive(Clone, Copy, Debug)]
pub struct MaskHistogram<'a> {
    /// Counts, evenly spaced over `range`, darkest first; the end bins hold what lies
    /// beyond it. The tallest reaches 0.96 of the graph.
    pub bins: &'a [f32],
    /// The exposures, in EV, of the first bin and the last: −8 and 0 for the mask.
    pub range: [f32; 2],
    /// The mask's 5th and 95th percentiles, in EV.
    pub percentiles: [f32; 2],
}

impl MaskHistogram<'_> {
    /// Whether the mask overflows the bands at the bottom and at the top, as darktable's
    /// warnings say.
    fn overflows(&self) -> (bool, bool) {
        let [low, high] = self.percentiles;
        (low < OVERFLOWS_LOW, high > OVERFLOWS_HIGH)
    }
}

/// What a reading Adjust photo mode reads at the place it shows, which the graph marks: a
/// zone, and for an area the zones of its darkest and brightest pixels, all in EV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqualizerReading {
    /// The zone at the place, its mean: a dashed line at it, a ring on the curve and the
    /// bands within 0.45 EV of it highlighted, as darktable's cursor shows the exposure.
    pub zone: f32,
    /// An area's darkest and brightest zones, shaded; none for a point.
    pub span: Option<[f32; 2]>,
}

/// What the user did to the graph this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum EqualizerAction {
    /// The bands move from `from`, where the gesture found them, to `to`: a drag's every
    /// change and once more, `done`, on release; a key's step, done.
    Move {
        from: Vec<f32>,
        to: Vec<f32>,
        done: bool,
    },
    /// The band, counted from 0, the darkest first, back to its default.
    ResetBand(usize),
    /// Every band back to its default.
    Reset,
}

/// Where a drag's bands settle after a step: the bands, or none where no curve fits them.
pub type Settle<'a> = dyn Fn(&[f32]) -> Option<Vec<f32>> + 'a;

/// A drag's step as the caller moves the bands: the bands after a rise of `rise` EV at the
/// exposure `at` EV, `(bands, at, rise)`, or none where no curve fits them.
pub type Raise<'a> = dyn Fn(&[f32], f32, f32) -> Option<Vec<f32>> + 'a;

pub struct Equalizer<'a> {
    graph: BandGraph<'a>,
    settle: Option<&'a Settle<'a>>,
    raise: Option<&'a Raise<'a>>,
    failed: bool,
    smoothing: f32,
    histogram: Option<MaskHistogram<'a>>,
    reading: Option<EqualizerReading>,
}

impl<'a> Equalizer<'a> {
    /// `name` is the graph's full, translated name, unique in its tool ("Tone equalizer,
    /// curve"): what screen readers say, and its id. `bands` are their corrections in EV,
    /// the darkest first, each a node named by `names`, its band's full name.
    pub fn new(name: &'a str, bands: &'a [f32], names: &'a [&'a str]) -> Self {
        Equalizer {
            graph: BandGraph::new(name, bands, names, [-SPAN, SPAN], STEP).unit("unit-ev-value"),
            settle: None,
            raise: None,
            failed: false,
            smoothing: SMOOTHING,
            histogram: None,
            reading: None,
        }
    }

    /// The curve through the bands, in EV, at evenly spaced exposures from the first
    /// band's to the last's, at least two; without it the bands are joined by straight
    /// lines.
    pub fn curve(mut self, samples: &'a [f32]) -> Self {
        self.graph = self.graph.curve(samples);
        self
    }

    /// No curve at all, as where the tool's code failed to give one.
    pub fn no_curve(mut self) -> Self {
        self.graph = self.graph.no_curve();
        self
    }

    /// Where the bands settle after each step of a drag: darktable's
    /// `set_new_params_interactive` replaces them with the curve's correction at each node,
    /// the curve the bands moved by the step give, so they sit on the curve drawn. `None`
    /// from it where no curve fits them, as darktable's "the interpolation is unstable":
    /// the step is undone and the drag ends. Without it the bands stay as the step moved
    /// them.
    pub fn settle(mut self, settle: &'a Settle<'a>) -> Self {
        self.settle = Some(settle);
        self
    }

    /// The caller's rule for each step of a drag, in place of the graph's own falloff and
    /// [`Self::settle`]: the bands after a rise at an exposure, darktable's
    /// `set_new_params_interactive`, as the app hands it the rule the tool's scroll on the
    /// photo follows too, so the two are one. `None` from it where no curve fits the bands:
    /// the step is undone and the drag ends. A step of no rise moves nothing.
    pub fn raise(mut self, raise: &'a Raise<'a>) -> Self {
        self.raise = Some(raise);
        self
    }

    /// Whether no curve fits the bands, as darktable's "the interpolation is unstable":
    /// the curve is drawn in the warning colour.
    pub fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }

    /// The width σ of the Gaussians the curve is a sum of, in EV, darktable's √2 unless
    /// set: a drag moves the bands by a Gaussian of variance σ⁴/4, and the ring under the
    /// pointer has a radius of σ/√2.
    pub fn smoothing(mut self, sigma: f32) -> Self {
        if sigma.is_finite() && sigma > 0.0 {
            self.smoothing = sigma;
        }
        self
    }

    /// The mask's histogram behind the bands; none, as until the engine measures it,
    /// draws none and no warning.
    pub fn histogram(mut self, histogram: Option<MaskHistogram<'a>>) -> Self {
        self.histogram = histogram;
        self
    }

    /// What the photo mode on reads at its place, which the graph marks (decision 139):
    /// none draws nothing. A zone outside the graph's exposures draws no line or ring.
    pub fn reading(mut self, reading: Option<EqualizerReading>) -> Self {
        self.reading = reading.filter(|reading| {
            reading.zone.is_finite()
                && reading
                    .span
                    .is_none_or(|span| span.iter().all(|v| v.is_finite()))
        });
        self
    }

    /// How far one press of an arrow key moves a node, EV: 0.01 unless set.
    pub fn step(mut self, step: f32) -> Self {
        self.graph = self.graph.step(step);
        self
    }

    /// The decimals the bands show, two unless set: no key or screen reader's step moves a
    /// band by less than the last of them, as a slider row's never does, so a tenth of a
    /// step still moves.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.graph = self.graph.decimals(decimals);
        self
    }

    /// A disabled graph is dimmed and ignores input.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.graph = self.graph.enabled(enabled);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Option<EqualizerAction> {
        self.show_at(ui).0
    }

    /// [`Equalizer::show`], with the exposure under the pointer in EV while it is over the
    /// graph and the graph takes input, where the ring under it is drawn: the zone a
    /// readout under the graph shows (decision 139). None with the pointer elsewhere.
    pub fn show_at(self, ui: &mut Ui) -> (Option<EqualizerAction>, Option<f32>) {
        let t = theme(ui.ctx());
        let id = ui.make_persistent_id(("equalizer", self.graph.name()));
        let n = self.graph.len();

        // The wireframe's layout at the Tools panel's 320 points, 296 wide: the labels
        // across the top, 20 high; the tone bar at the start, 8 wide, 8 before the graph;
        // the labels down the end, 24 wide; the tone bar under the graph, 8 below it.
        let width = ui.available_width();
        let top = t.spacing.xl + t.spacing.xs;
        let graph_width = (width - t.spacing.xl - t.spacing.xxl).max(0.0);
        let graph_height = graph_width * ASPECT;
        let (outer, _) = ui.allocate_exact_size(
            vec2(width, top + graph_height + 2.0 * t.spacing.m),
            Sense::hover(),
        );
        let plot = Plot {
            area: Rect::from_min_size(
                outer.min + vec2(t.spacing.xl, top),
                vec2(graph_width, graph_height),
            ),
            first: -(n.saturating_sub(1) as f32),
        };
        if n < 2 || graph_width <= 0.0 {
            return (None, None);
        }
        let area = plot.area;
        let at = (self.graph.is_enabled() && under_pointer(ui, area, Some(id)))
            .then(|| ui.input(|i| i.pointer.hover_pos()))
            .flatten()
            .map(|p| plot.exposure_at(p.x).clamp(plot.first, 0.0));
        let tone = Tone {
            equalizer: &self,
            plot,
            outer,
        };
        let action = self.graph.show(ui, id, outer, &tone);
        if let Some(histogram) = self.histogram {
            warning_tips(ui, id, area, histogram);
        }
        (action, at)
    }
}

/// The Zones tab's strip: the mask's histogram of the Tones graph drawn alone over its
/// range, −8 to 0 EV, with no curve or nodes, and darktable's warning signs where the mask
/// overflows the bands, each with its tooltip. Read-only; with no histogram, as until the
/// engine measures the mask, its ground alone.
pub struct ZonesStrip<'a> {
    name: &'a str,
    histogram: Option<MaskHistogram<'a>>,
}

impl<'a> ZonesStrip<'a> {
    /// `name` is its full, translated name, what screen readers say, and its id.
    pub fn new(name: &'a str, histogram: Option<MaskHistogram<'a>>) -> Self {
        ZonesStrip { name, histogram }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let id = ui.make_persistent_id(("zones-strip", self.name));
        let (area, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), STRIP), Sense::hover());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, t.shape.radius_small, t.colors.sunken);
        let overflow = self
            .histogram
            .and_then(|h| overflow_text(&tr, h.overflows()));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, self.name));
        if let Some(overflow) = &overflow {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description(overflow.clone());
            });
        }
        if let Some(histogram) = self.histogram {
            let [low, high] = histogram.range;
            let plot = Plot {
                area,
                first: low - high,
            };
            let shifted = MaskHistogram {
                range: [low - high, 0.0],
                ..histogram
            };
            draw_histogram(&painter, &plot, shifted, t.colors.graph_histogram);
            paint_warnings(&painter, &t, area, histogram, |c| c);
            warning_tips(ui, id, area, histogram);
        }
        response
    }
}

/// Where darktable's warning sign sits in `area`: at the top left for the shadows, at the
/// top right for the highlights.
fn warning_rect(area: Rect, t: &Theme, highlights: bool) -> Rect {
    let inset = Vec2::splat(t.spacing.xxs);
    let corner = if highlights {
        area.right_top() + vec2(-inset.x - WARNING, inset.y)
    } else {
        area.left_top() + inset
    };
    Rect::from_min_size(corner, Vec2::splat(WARNING))
}

/// darktable's warning signs in `area` where `histogram` overflows the bands.
fn paint_warnings(
    painter: &Painter,
    t: &Theme,
    area: Rect,
    histogram: MaskHistogram,
    fade: impl Fn(Color32) -> Color32,
) {
    let (low, high) = histogram.overflows();
    for (shown, highlights) in [(low, false), (high, true)] {
        if shown {
            let at = warning_rect(area, t, highlights);
            paint_warning(painter, at, fade(t.colors.warning), t.colors.sunken);
        }
    }
}

/// Each warning sign's tooltip, saying which end of the bands the mask overflows.
fn warning_tips(ui: &mut Ui, id: egui::Id, area: Rect, histogram: MaskHistogram) {
    let t = theme(ui.ctx());
    let tr = translator(ui.ctx());
    let (low, high) = histogram.overflows();
    for (shown, highlights) in [(low, false), (high, true)] {
        if !shown {
            continue;
        }
        let text = tr.text(overflow_id((!highlights, highlights)).unwrap_or_default());
        let rect = warning_rect(area, &t, highlights);
        ui.interact(rect, id.with(("warning", highlights)), Sense::hover())
            .tip(text);
    }
}

/// The tone equalizer on the band graph: its plot, its drag by darktable's falloff, its
/// axes, histogram and warnings under the curve and its reach ring over it.
struct Tone<'e, 'a> {
    equalizer: &'e Equalizer<'a>,
    plot: Plot,
    /// The graph with its labels and tone bars.
    outer: Rect,
}

impl Graph for Tone<'_, '_> {
    type Action = EqualizerAction;
    type Drag = Drag;

    fn area(&self) -> Rect {
        self.plot.area
    }

    /// Its nodes, at the graph's edges, are reached past them.
    fn beyond(&self) -> f32 {
        REACH
    }

    fn wraps(&self) -> bool {
        false
    }

    fn x_of(&self, k: i32) -> f32 {
        self.plot.x_at(self.plot.first + k as f32)
    }

    fn y_at(&self, value: f32) -> f32 {
        self.plot.y_at(value)
    }

    fn along(&self, x: f32) -> f32 {
        ((self.plot.exposure_at(x) - self.plot.first) / -self.plot.first).clamp(0.0, 1.0)
    }

    fn nearest(&self, x: f32) -> Option<usize> {
        self.plot.near(x, self.equalizer.graph.len())
    }

    fn on_node(&self) -> Option<f32> {
        None
    }

    /// A press anywhere drags the bands round the pointer, as darktable's.
    fn takes_node(&self) -> bool {
        false
    }

    /// What the keys do, after where the mask overflows the bands.
    fn description(&self, tr: &Translator, mac: bool) -> String {
        let keys = tr.text(if mac {
            "equalizer-keys-mac"
        } else {
            "equalizer-keys"
        });
        let overflow = (self.equalizer.histogram).and_then(|h| overflow_text(tr, h.overflows()));
        match overflow {
            Some(overflow) => format!("{overflow} {keys}"),
            None => keys,
        }
    }

    fn curve_colour(&self, t: &Theme) -> Color32 {
        if self.equalizer.failed {
            t.colors.warning
        } else {
            t.colors.text
        }
    }

    /// A drag from where the press was.
    fn press(&self, ui: &Ui, _: Option<usize>, values: &[f32]) -> Option<Drag> {
        let origin = ui.input(|i| i.pointer.press_origin());
        origin.map(|last| Drag {
            last,
            from: values.to_vec(),
            to: values.to_vec(),
            moved: false,
            ended: false,
        })
    }

    /// Each step of the pointer moves the bands; the release ends the drag.
    fn drag(
        &self,
        ui: &Ui,
        response: &Response,
        drag: &mut Drag,
        values: &[f32],
        down: bool,
    ) -> (Option<EqualizerAction>, bool) {
        let (plot, equalizer) = (&self.plot, self.equalizer);
        let mut action = None;
        // The pointer's last move before a release counts, as darktable's last motion event
        // before its button's release does; leaving the graph ends the drag, as darktable's
        // `area_enter_leave_notify` commits and ends it.
        let at = ui.input(|i| i.pointer.interact_pos());
        if let Some(at) = at
            && !response.rect.contains(at)
        {
            drag.ended = true;
        } else if let Some(at) = at
            && at != drag.last
        {
            let exposure = plot.exposure_at(drag.last.x);
            let rise = (drag.last.y - at.y) / plot.area.height() * 2.0 * SPAN;
            drag.last = at;
            let before = drag.to.clone();
            // The caller's rule, or the graph's own falloff, settled as the caller says.
            let stepped = match equalizer.raise {
                Some(raise) => (rise != 0.0).then(|| raise(&drag.to, exposure, rise)),
                None => {
                    let clamped = equalizer.settle.is_none();
                    let smoothing = equalizer.smoothing;
                    (drag.raise(exposure, rise, smoothing, plot.first, clamped)).then(|| {
                        (equalizer.settle).map_or_else(|| Some(drag.to.clone()), |f| f(&drag.to))
                    })
                }
            };
            if let Some(stepped) = stepped {
                match stepped {
                    Some(settled) if settled.len() == values.len() => {
                        drag.to = settled.iter().map(|&v| equalizer.graph.within(v)).collect();
                        if drag.to != before {
                            drag.moved = true;
                            action = Some(drag.action(false));
                        }
                    }
                    // No curve fits the bands: as darktable, the step is undone and the
                    // drag ends.
                    _ => {
                        drag.to = before;
                        drag.ended = true;
                    }
                }
            }
        }
        if !down || drag.ended {
            // One action a frame: the step this frame took ends the gesture with it.
            return (drag.moved.then(|| drag.action(true)), true);
        }
        (action, false)
    }

    /// A drag moves the bands round the pointer, no node of its own: the node it reaches
    /// is the one near the pointer.
    fn held(&self, _: &Drag, hovered: Option<usize>) -> Option<usize> {
        hovered
    }

    fn paint_under(
        &self,
        painter: &Painter,
        t: &Theme,
        tr: &Translator,
        fade: &dyn Fn(Color32) -> Color32,
    ) {
        let plot = &self.plot;
        self.draw_axes(painter, t, tr, fade);
        if let Some(histogram) = self.equalizer.histogram {
            draw_histogram(painter, plot, histogram, fade(t.colors.graph_histogram));
            paint_warnings(painter, t, plot.area, histogram, fade);
        }
        if let Some(reading) = self.equalizer.reading {
            self.shade_reading(painter, t, reading, fade);
        }
    }

    /// How far a drag reaches: a ring on the curve under the pointer.
    fn paint_over(
        &self,
        painter: &Painter,
        t: &Theme,
        pointer: Option<Pos2>,
        curve: &dyn Fn(f32) -> f32,
        fade: &dyn Fn(Color32) -> Color32,
    ) {
        let radius = self.equalizer.smoothing / std::f32::consts::SQRT_2 * self.plot.per_ev();
        if let Some(p) = pointer {
            painter.circle_stroke(
                pos2(p.x, self.plot.y_at(curve(p.x))),
                radius,
                Stroke::new(RING_WIDTH, t.colors.text),
            );
        }
        // The place the photo mode reads: a dashed line at its zone, and where the pointer
        // is not on the graph its ring, as under the pointer, on the curve.
        let area = self.plot.area;
        if let Some(reading) = self.equalizer.reading {
            let x = self.plot.x_at(reading.zone);
            if area.x_range().contains(x) {
                let stroke = Stroke::new(RING_WIDTH, fade(t.colors.accent));
                painter.add(Shape::dashed_line(
                    &[pos2(x, area.top()), pos2(x, area.bottom())],
                    stroke,
                    READING_DASH,
                    READING_GAP,
                ));
                if pointer.is_none() {
                    painter.circle_stroke(pos2(x, self.plot.y_at(curve(x))), radius, stroke);
                }
            }
        }
    }

    fn action(&self, report: Report<EqualizerAction>) -> EqualizerAction {
        match report {
            Report::Drag(action) => action,
            Report::Set { from, to } => EqualizerAction::Move {
                from,
                to,
                done: true,
            },
            Report::ResetNode(i) => EqualizerAction::ResetBand(i),
            Report::Reset => EqualizerAction::Reset,
        }
    }
}

impl Tone<'_, '_> {
    /// What an area the photo mode reads shows under the curve: the bands within 0.45 EV
    /// of its zone tinted, the nodes' spacing being 1 EV, and its darkest to brightest
    /// zones shaded. A point shades nothing: its dashed line and ring show it.
    fn shade_reading(
        &self,
        painter: &Painter,
        t: &Theme,
        reading: EqualizerReading,
        fade: &dyn Fn(Color32) -> Color32,
    ) {
        let plot = &self.plot;
        let shade = |from: f32, to: f32, colour: Color32| {
            let x = |exposure: f32| {
                plot.x_at(exposure)
                    .clamp(plot.area.left(), plot.area.right())
            };
            let rect = Rect::from_x_y_ranges(x(from)..=x(to), plot.area.y_range());
            if rect.width() > 0.0 {
                painter.rect_filled(rect, 0.0, fade(colour));
            }
        };
        let Some([low, high]) = reading.span else {
            return;
        };
        shade(
            reading.zone - NEAR,
            reading.zone + NEAR,
            t.colors.accent_subtle,
        );
        shade(low, high, t.colors.accent.gamma_multiply(SPAN_SHADE));
    }

    /// The labels, the tone bars at the start and under the graph, its ground, grid and
    /// frame, and its ground line at 0 EV.
    fn draw_axes(
        &self,
        painter: &Painter,
        t: &Theme,
        tr: &Translator,
        fade: impl Fn(Color32) -> Color32,
    ) {
        let (plot, outer) = (&self.plot, self.outer);
        let font = FontId::proportional(t.text.caption);
        let label = |value: f32| {
            // darktable's "%+.0f": +0, not 0.
            if value == 0.0 {
                format!("+{}", tr.format_number(0.0, 0, false))
            } else {
                tr.format_number(f64::from(value), 0, true)
            }
        };
        let across = outer.top() + (plot.area.top() - outer.top() - t.spacing.xs) / 2.0;
        for i in 0..self.equalizer.graph.len() {
            let exposure = plot.first + i as f32;
            painter.text(
                pos2(plot.x_at(exposure), across),
                Align2::CENTER_CENTER,
                label(exposure),
                font.clone(),
                t.colors.text_secondary,
            );
        }
        let down = (plot.area.right() + outer.right()) / 2.0;
        for k in 0..5 {
            let correction = SPAN - k as f32;
            painter.text(
                pos2(down, plot.y_at(correction)),
                Align2::CENTER_CENTER,
                label(correction),
                font.clone(),
                t.colors.text_secondary,
            );
        }

        // The tones the axes stand for, black to white, as darktable's gradients: colours
        // that are data, not tokens.
        let start = Rect::from_x_y_ranges(
            outer.left()..=outer.left() + t.spacing.m,
            plot.area.y_range(),
        );
        let under = Rect::from_x_y_ranges(
            plot.area.x_range(),
            plot.area.bottom() + t.spacing.m..=plot.area.bottom() + 2.0 * t.spacing.m,
        );
        painter.add(gradient(start, false));
        painter.add(gradient(under, true));

        painter.rect(
            plot.area,
            0.0,
            t.colors.sunken,
            Stroke::new(t.shape.hairline, t.colors.divider),
            StrokeKind::Inside,
        );
        let grid = Stroke::new(t.shape.hairline, t.colors.divider);
        for k in 1..8 {
            let f = k as f32 / 8.0;
            painter.vline(
                plot.area.left() + f * plot.area.width(),
                plot.area.y_range(),
                grid,
            );
            painter.hline(
                plot.area.x_range(),
                plot.area.top() + f * plot.area.height(),
                grid,
            );
        }
        painter.hline(
            plot.area.x_range(),
            plot.y_at(0.0),
            Stroke::new(t.shape.hairline, fade(t.colors.text_secondary)),
        );
    }
}

/// The graph inside its frame, and how exposures and corrections map onto it.
struct Plot {
    area: Rect,
    /// The first band's exposure, EV; the last's is 0.
    first: f32,
}

impl Plot {
    /// Points per EV across.
    fn per_ev(&self) -> f32 {
        self.area.width() / -self.first
    }

    fn x_at(&self, exposure: f32) -> f32 {
        self.area.left() + (exposure - self.first) * self.per_ev()
    }

    /// darktable's `(0.5 − correction / 4) · height`.
    fn y_at(&self, correction: f32) -> f32 {
        self.area.top() + (0.5 - correction / (2.0 * SPAN)) * self.area.height()
    }

    fn exposure_at(&self, x: f32) -> f32 {
        self.first + (x - self.area.left()) / self.per_ev()
    }

    /// The node within reach of the pointer at `x`, as darktable's `area_motion_notify`
    /// finds it: within 0.45 of the nodes' spacing.
    fn near(&self, x: f32, n: usize) -> Option<usize> {
        let i = band_graph::nearest(x, self.x_at(self.first), self.per_ev(), n, false);
        ((x - self.x_at(self.first + i as f32)).abs() < NEAR * self.per_ev()).then_some(i)
    }
}

/// A drag under way: where the pointer was last, the bands where it found them, and the
/// bands it has moved them to, unrounded, whatever the caller rounds what it shows to.
#[derive(Clone, Debug)]
struct Drag {
    last: Pos2,
    from: Vec<f32>,
    to: Vec<f32>,
    moved: bool,
    /// It ended before the release: the pointer left the graph, or no curve fits the bands
    /// a step gave.
    ended: bool,
}

impl Drag {
    /// darktable's `set_new_params_interactive`: every band raised by `rise` EV times a
    /// Gaussian of its distance from `exposure`, of darktable's `gaussian_denom(σ² / 2)`,
    /// with no limit, as darktable fits them, unless `clamped`, when each stays within
    /// ±2 EV. Whether a band moved.
    fn raise(
        &mut self,
        exposure: f32,
        rise: f32,
        smoothing: f32,
        first: f32,
        clamped: bool,
    ) -> bool {
        let blending = smoothing * smoothing / 2.0;
        let denominator = 2.0 * blending * blending;
        let mut moved = false;
        for (i, band) in self.to.iter_mut().enumerate() {
            let d = first + i as f32 - exposure;
            let mut raised = *band + rise * (-d * d / denominator).exp();
            if clamped {
                raised = raised.clamp(-SPAN, SPAN);
            }
            moved |= raised != *band;
            *band = raised;
        }
        moved
    }

    fn action(&self, done: bool) -> EqualizerAction {
        EqualizerAction::Move {
            from: self.from.clone(),
            to: self.to.clone(),
            done,
        }
    }
}

/// Where the mask overflows the bands, in words, as darktable's signs show it.
fn overflow_text(tr: &Translator, overflows: (bool, bool)) -> Option<String> {
    overflow_id(overflows).map(|id| tr.text(id))
}

/// The message saying where the mask overflows the bands, at the bottom and at the top.
fn overflow_id((low, high): (bool, bool)) -> Option<&'static str> {
    match (low, high) {
        (true, true) => Some("equalizer-overflows-both"),
        (true, false) => Some("equalizer-overflows-shadows"),
        (false, true) => Some("equalizer-overflows-highlights"),
        (false, false) => None,
    }
}

/// A bar from black to white, along its width or up its height.
pub(super) fn gradient(rect: Rect, across: bool) -> Mesh {
    let mut mesh = Mesh::default();
    let (black, white) = (Color32::BLACK, Color32::WHITE);
    let corners = if across {
        [black, white, white, black]
    } else {
        [white, white, black, black]
    };
    let points = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for (pos, color) in points.into_iter().zip(corners) {
        mesh.vertices.push(Vertex {
            pos,
            uv: WHITE_UV,
            color,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}

/// The histogram as darktable fills it: from the graph's foot through each bin at its
/// exposure, the tallest at 0.96 of the graph.
fn draw_histogram(painter: &Painter, plot: &Plot, histogram: MaskHistogram, colour: Color32) {
    let place = |exposure| plot.x_at(exposure);
    fill_histogram(
        painter,
        plot.area,
        (histogram.bins, histogram.range),
        &place,
        colour,
    );
}

/// A histogram filled as darktable fills the tone equalizer's: from `area`'s foot through
/// each of `bins`, evenly spaced over `range`, its first's value and its last's, at the
/// place across `x_at` gives a value, held inside `area`, the tallest at 0.96 of its
/// height. Nothing for fewer than two bins or none counted.
pub(super) fn fill_histogram(
    painter: &Painter,
    area: Rect,
    (bins, range): (&[f32], [f32; 2]),
    x_at: &dyn Fn(f32) -> f32,
    colour: Color32,
) {
    let tallest = bins
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0, f32::max);
    if bins.len() < 2 || tallest <= 0.0 {
        return;
    }
    let [low, high] = range;
    let foot = area.bottom();
    let at = |k: usize| {
        let value = low + (high - low) * k as f32 / (bins.len() - 1) as f32;
        let count = if bins[k].is_finite() {
            bins[k].max(0.0)
        } else {
            0.0
        };
        let x = x_at(value).clamp(area.left(), area.right());
        pos2(x, foot - count / tallest * HISTOGRAM_TOP * area.height())
    };
    let mut mesh = Mesh::default();
    for k in 0..bins.len() - 1 {
        let (a, b) = (at(k), at(k + 1));
        let base = mesh.vertices.len() as u32;
        for pos in [a, b, pos2(b.x, foot), pos2(a.x, foot)] {
            mesh.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color: colour,
            });
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(Shape::mesh(mesh));
}

/// darktable's warning sign (`dtgtk_cairo_paint_warning`) in `rect`: a triangle in
/// `colour` with an exclamation mark cut out of it, drawn in `ground`, the graph's.
fn paint_warning(painter: &Painter, rect: Rect, colour: Color32, ground: Color32) {
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * rect.width();
    painter.add(Shape::convex_polygon(
        vec![at(0.5, 0.067), at(1.0, 0.933), at(0.0, 0.933)],
        colour,
        Stroke::NONE,
    ));
    let line = [
        (0.415, 0.317),
        (0.585, 0.317),
        (0.585, 0.448),
        (0.552, 0.71),
        (0.447, 0.71),
        (0.415, 0.448),
    ];
    let dot = [(0.42, 0.75), (0.58, 0.75), (0.58, 0.89), (0.42, 0.89)];
    for mark in [&line[..], &dot[..]] {
        let points = mark.iter().map(|&(x, y)| at(x, y)).collect();
        painter.add(Shape::convex_polygon(points, ground, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plot() -> Plot {
        Plot {
            area: Rect::from_min_size(pos2(16.0, 20.0), vec2(256.0, 160.0)),
            first: -8.0,
        }
    }

    #[test]
    fn the_graph_maps_darktable_s_axes() {
        let plot = plot();
        assert_eq!(plot.x_at(-8.0), 16.0);
        assert_eq!(plot.x_at(0.0), 272.0);
        assert_eq!(plot.y_at(2.0), 20.0);
        assert_eq!(plot.y_at(0.0), 100.0);
        assert_eq!(plot.y_at(-2.0), 180.0);
        assert_eq!(plot.exposure_at(144.0), -4.0);
        // Within 0.45 of the spacing of a node, not between two.
        assert_eq!(plot.near(144.0 + 14.0, 9), Some(4));
        assert_eq!(plot.near(144.0 + 16.0, 9), None);
    }

    #[test]
    fn a_drag_s_falloff_is_darktable_s() {
        // At darktable's default σ, √2, a Gaussian of variance 1 EV²: the bands around
        // −4 EV take e^(−d²/2) of the rise.
        let mut drag = Drag {
            last: Pos2::ZERO,
            from: vec![0.0; 9],
            to: vec![0.0; 9],
            moved: false,
            ended: false,
        };
        assert!(drag.raise(-4.0, 1.0, SMOOTHING, -8.0, true));
        for (i, &band) in drag.to.iter().enumerate() {
            let d = i as f32 - 4.0;
            assert!((band - (-d * d / 2.0).exp()).abs() < 1e-6, "{i}: {band}");
        }
        // Each band stays within ±2 EV, but for the fit, which takes them as raised.
        assert!(drag.raise(-4.0, 5.0, SMOOTHING, -8.0, true));
        assert_eq!(drag.to[4], 2.0);
        assert!(drag.raise(-4.0, 1.0, SMOOTHING, -8.0, false));
        assert_eq!(drag.to[4], 3.0);
    }
}
