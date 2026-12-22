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

//! A processing tool's painted graphs: a curve of points (`Widget::Curve`), with Curves'
//! histograms behind it, darktable's
//! graph of a tone equalizer's bands (`Widget::Equalizer`) and of one of a colour
//! equalizer's curves (`Widget::HueCurve`), each drawn through the curve the tool says the
//! operation renders, the tool's code guarded on the UI thread; and darktable's read-only
//! graph of color balance rgb's zones (`Widget::TonalRanges`), from its tool's values alone,
//! AgX's strip of its tone curve (`Widget::AgxCurve`), from its tool's values with the
//! histogram of its readout behind it, and Sigmoid's (`Widget::SigmoidCurve`), the same.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_color::colour_balance::Zones;
use apertrust_color::tone_equalizer;
use apertrust_engine::session::{ControlValue, PhotoModeRef, ToolState};
use apertrust_plugin::Histogram;
use apertrust_tools::processing::curves;
use apertrust_tools::{
    ControlKind, Controls, MAX_POINTS, OperationReadout, ProcessingDefinition, ProcessingTool, Row,
    Slider, messages,
};
use apertrust_ui::components::{
    AgxCurve, Curve, CurveAction, CurveEnd, Equalizer, EqualizerAction, HistogramInk, HueCurve,
    HueCurveAction, MaskHistogram, ShownAs, SigmoidCurve, TonalRanges, ZonesStrip, peak,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Tip as _, Translator};
use eframe::egui;

use crate::mirror::pending::{self, control};
use crate::readouts::{self, Readouts};

use super::page::Rows as _;
use super::processing::Page;
use super::{Change, shown_as};

/// The curve a band graph draws through the bands from `start` EV to +0 EV, sampled: the
/// tool's curve for `values`, `None` where it says no curve fits them, and an error
/// where its code panicked. On or off, it is the curve the operation renders with those
/// values, which a tool turned off keeps (decision 115): darktable's ripple at the
/// defaults.
pub(super) fn equalizer_curve(
    tool: &dyn ProcessingTool,
    first: &str,
    values: &Controls,
    start: f32,
) -> std::thread::Result<Option<Vec<f32>>> {
    catch_unwind(AssertUnwindSafe(|| {
        let curve = tool.curve(first, values)?;
        Some(
            (0..EQUALIZER_SAMPLES)
                .map(|k| curve(start * (1.0 - k as f32 / (EQUALIZER_SAMPLES - 1) as f32)))
                .collect::<Vec<f32>>(),
        )
    }))
}

/// A curve of points: the points from the mirror, its ends among them, which start at the
/// corners and move like the rest (decision 31), drawn through the curve the tool says it
/// renders (`ProcessingTool::curve`), straight lines if it says none. Moving, adding and
/// removing a point set the whole list; a double-click or Delete on an end puts it back at
/// its corner, never removing it, so a curve keeps two. Resetting the curve resets its
/// control. Its point at hand, dragged, under the pointer or chosen, is the readout's under
/// it ([`Page::curve_at`]). While one of the tool's pickers is on, its latest pick's reading of this curve
/// is marked on it (`Shown::curve`), and the point it chose chosen, for the keys once the
/// plot has focus; the focus stays on the photo. Behind it, the histograms of the tool's
/// readout as `readouts` last measured it that this curve's tab draws ([`histograms`]),
/// none until then, on the Scopes' histogram's scale, linear or logarithmic (`Page::scale`).
pub(super) fn curve_row(
    ui: &mut egui::Ui,
    page: &Page<'_>,
    id: &'static str,
    changes: &mut Vec<Change>,
) {
    let (words, tool, state) = (page.words, page.tool, page.state);
    let definition = tool.definition();
    let Some(shown) = control(state, id) else {
        return;
    };
    let ControlValue::Points(points) = &shown.value else {
        return;
    };
    let full = words.text(&messages::full(definition.tool.id, id));
    let pairs: Vec<(f32, f32)> = points.iter().map(|&[x, y]| (x, y)).collect();
    let values = pending::values(state);
    let drawn = tool.curve(id, &values);
    let mut curve = Curve::new(&full, &pairs)
        .corners()
        .max_points(MAX_POINTS)
        .enabled(shown.available);
    if let Some(drawn) = &drawn {
        curve = curve.function(drawn.as_ref());
    }
    let (bins, peak) = histograms(tool, &values, id, page.readouts);
    let inked: Vec<_> = (bins.iter())
        .map(|(ink, bins)| (*ink, bins.as_slice()))
        .collect();
    curve = curve.histograms(&inked, page.scale, peak);
    let tool = definition.tool.id;
    let picking =
        matches!(page.pickers.on, Some(PhotoModeRef::Tool { tool: on, .. }) if on == tool);
    if let Some(mark) = (page.pickers.picked.curve(tool)).filter(|mark| picking && mark.curve == id)
    {
        curve = curve
            .reading(mark.low, mark.mean, mark.high)
            .choose(mark.point);
    }
    let mut points = points.clone();
    // The handles come with the controls they set; this curve draws none. The point at
    // hand goes to the readout under it.
    let (action, at) = curve.show_at(ui);
    page.curve_at.set(at);
    let done = match action {
        Some(CurveAction::Move { index, x, y, done }) if index < points.len() => {
            points[index] = [x, y];
            done
        }
        Some(CurveAction::Add { x, y }) => {
            points.insert(points.partition_point(|p| p[0] < x), [x, y]);
            true
        }
        Some(CurveAction::Remove(index)) if index < points.len() => {
            points.remove(index);
            true
        }
        Some(CurveAction::Reset) => {
            return changes.push(Change::Reset { tool, control: id });
        }
        _ => return,
    };
    changes.push(Change::Set {
        tool,
        control: id,
        value: ControlValue::Points(points),
        done,
    });
}

/// The colours of a readout's histograms behind a curve, by channel: red, green, blue and
/// luminance, the scopes' and the grey, on either axis; Levels' graph inks its tab's with
/// them too.
pub(super) const INKS: [HistogramInk; 4] = [
    HistogramInk::Red,
    HistogramInk::Green,
    HistogramInk::Blue,
    HistogramInk::Grey,
];

/// The histograms behind the curve `curve`, each with its colour, and the count that
/// reaches the plot's top: of the readout `tool` draws for `values`, as `readouts` last
/// measured it, the channels the tab of `curve` draws, in order, on its curve's axis
/// (`curves::histograms`): Curves' luminance on Luma, luminance then red, green and blue on
/// RGB, its channel's on Red, Green and Blue. The peak is the Scopes' (`peak`), the
/// tallest of every histogram some tab draws (`curves::histograms_drawn`), so each is
/// drawn at one height on every tab of its axis. None until a reading has come, or for a
/// tool that draws no readout.
fn histograms(
    tool: &dyn ProcessingTool,
    values: &Controls,
    curve: &str,
    readouts: &Readouts,
) -> (Vec<(HistogramInk, Vec<f32>)>, f32) {
    let Some(readout) = tool.drawn_readout(values) else {
        return (Vec::new(), 0.0);
    };
    let id = tool.definition().tool.id;
    let Some(histogram) = readouts.histogram(id, readout.id) else {
        return (Vec::new(), 0.0);
    };
    let bins = |channel: usize| {
        histogram
            .channels
            .get(channel)
            .map(|counts| readouts::bins(counts))
    };
    let top = (curves::histograms_drawn(values).into_iter())
        .filter_map(|channel| bins(channel).map(|bins| peak(&bins)))
        .fold(0.0, f32::max);
    let drawn = (curves::histograms(curve, values).into_iter())
        .filter_map(|channel| {
            let ink = *INKS.get(channel % curves::HISTOGRAM_CHANNELS)?;
            Some((ink, bins(channel)?))
        })
        .collect();
    (drawn, top)
}

/// How many points darktable samples its tone equalizer's graph at (`UI_SAMPLES`).
const EQUALIZER_SAMPLES: usize = 256;

/// darktable's graph of a tone equalizer's bands (`Widget::Equalizer`): the bands from the
/// mirror, each node named by its band, the curve the tool says the operation renders
/// through them (`ProcessingTool::curve` of the first) sampled as darktable samples its
/// graph, in the warning colour where the tool says none fits, and a drag reaching as far
/// as the tool says the curve is wide (`ProcessingTool::curve_width`), each step of it
/// darktable's `set_new_params_interactive` at that width (`tone_equalizer::raise`), the
/// rule the tool's scroll on the photo follows too (decision 139). Behind
/// them, the histogram of the tool's readout as `readouts` last measured it (decision 19),
/// none until then. Moving the bands sets
/// each band whose value, rounded to the decimals of the band's own row, changes, no key
/// moving one by less than the last of them, and the release ends the gesture on each band
/// it moved, as one history step with the drag; a reset resets the bands, one or all, all
/// as one step. The exposure under the pointer is the zone the line's readouts under it
/// show ([`Page::zone_at`]). The tool's code runs on the UI thread, so a panic in it draws
/// no curve and moves nothing, as a pending change's `view` and `unview` are guarded.
pub(super) fn equalizer_row(
    ui: &mut egui::Ui,
    page: &Page<'_>,
    controls: &[&'static str],
    changes: &mut Vec<Change>,
) {
    let (words, tool, state) = (page.words, page.tool, page.state);
    let (readouts, reading) = (page.readouts, page.pickers.reading);
    let definition = tool.definition();
    let id = definition.tool.id;
    // Each band as the mirror shows it, with its range, its row's decimals and its step.
    let shown: Option<Vec<Band>> = controls
        .iter()
        .map(|&band| Band::of(definition, state, band))
        .collect();
    let (Some(shown), Some(&first)) = (shown, controls.first()) else {
        return;
    };
    let bands: Vec<f32> = shown.iter().map(|band| band.value).collect();
    let names: Vec<String> = controls
        .iter()
        .map(|band| words.text(&messages::full(id, band)))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let values = pending::values(state);
    // The bands lie 1 EV apart up to +0 EV.
    let start = -(bands.len().saturating_sub(1) as f32);
    let drawn = equalizer_curve(tool, first, &values, start);
    let width = catch_unwind(AssertUnwindSafe(|| tool.curve_width(first, &values)));
    let mut args = Args::new();
    args.set("tool", words.text(&messages::title(id)));
    let name = words.text_with("equalizer-name", Some(&args));
    let histogram = histogram_of(tool, readouts);
    let mut graph = Equalizer::new(&name, &bands, &names)
        .histogram(histogram.as_ref().map(Drawn::histogram))
        .reading(reading)
        .step(shown[0].step)
        .decimals(usize::from(shown[0].decimals))
        .enabled(shown.iter().any(|band| band.available))
        .zones_behind_more(page.more.is_some_and(|more| more.behind(tool, "zones")));
    graph = match &drawn {
        Ok(Some(samples)) => graph.curve(samples),
        Ok(None) => graph.failed(true),
        Err(_) => graph.no_curve(),
    };
    if let Ok(Some(width)) = width {
        graph = graph.smoothing(width);
    }
    // Each step of a drag is darktable's `set_new_params_interactive`, the rule the tool's
    // scroll on the photo follows too (decision 139): the bands raised round the pointer,
    // then settled on the curve they give, its correction at each node; none where no
    // curve fits them, or where the tool's code panicked, so a drag then moves nothing.
    let sigma = match (&drawn, width) {
        (Ok(_), Ok(Some(sigma))) => Some(sigma),
        _ => None,
    };
    let raise = |bands: &[f32], at: f32, rise: f32| -> Option<Vec<f32>> {
        let raised = tone_equalizer::raise(bands.try_into().ok()?, at, rise, sigma?)?;
        Some(raised.to_vec())
    };
    graph = graph.raise(&raise);
    // The zone under the pointer goes to the line's readouts under the graph.
    let (action, at) = graph.show_at(ui);
    page.zone_at.set(at);
    match action {
        Some(EqualizerAction::Move { from, to, done }) => {
            let mut moved = Vec::new();
            for ((band, &control), (&from, &to)) in
                shown.iter().zip(controls).zip(from.iter().zip(&to))
            {
                let value = band.rounded(to);
                // While dragged, what moves; on release, everything the gesture moved.
                if value != band.value || (done && value != band.rounded(from)) {
                    moved.push(Change::Set {
                        tool: id,
                        control,
                        value: ControlValue::Number(value),
                        done,
                    });
                }
            }
            // The release, one step with the drag (decision 31).
            if done {
                changes.extend(one_step(moved));
            } else {
                changes.extend(moved);
            }
        }
        Some(EqualizerAction::ResetBand(i)) => {
            if let Some(&control) = controls.get(i) {
                changes.push(Change::Reset { tool: id, control });
            }
        }
        Some(EqualizerAction::Reset) => {
            let resets = controls
                .iter()
                .map(|&control| Change::Reset { tool: id, control });
            changes.extend(one_step(resets.collect()));
        }
        Some(EqualizerAction::MiddleClick) => changes.extend(show_other_view(id, page.view)),
        None => {}
    }
}

/// A middle-click on a tab's graph shows the tab's other view, darktable's switch of its
/// two layouts: the change the Show as switch makes, for a tab with two views (`view` the
/// one it shows now); none for a tab with one.
fn show_other_view(tool: &'static str, view: Option<ShownAs>) -> Option<Change> {
    view.map(|shown| Change::ShowAs {
        tool,
        shown: shown.other(),
    })
}

/// The tone equalizer's zones' histogram alone (`Widget::ZonesHistogram`): the histogram
/// of the tool's readout as `readouts` last measured it, with darktable's warnings, read
/// only; its ground alone until the engine measures it (decision 19).
pub(super) fn zones_strip_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &dyn ProcessingTool,
    readouts: &Readouts,
) {
    let mut args = Args::new();
    args.set(
        "tool",
        words.text(&messages::title(tool.definition().tool.id)),
    );
    let name = words.text_with("zones-strip-name", Some(&args));
    let histogram = histogram_of(tool, readouts);
    ZonesStrip::new(&name, histogram.as_ref().map(Drawn::histogram)).show(ui);
}

/// How many points the tonal ranges' graph samples each weight at: darktable's
/// `LUT_ELEM`.
const TONAL_RANGES_SAMPLES: usize = 512;

/// Colour Balance's graph of its three zones' weights over brightness
/// (`Widget::TonalRanges`): darktable's `opacity_masks` as the kernel applies it, from
/// `controls`, the shadows fall-off, the mid-tones centre and the highlights fall-off,
/// each a percentage of darktable's parameter, at their values shown, a change pending
/// included, so a drag of one redraws it at once. Read only.
pub(super) fn tonal_ranges_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &dyn ProcessingTool,
    controls: &[&'static str],
    state: &ToolState,
) {
    let fraction = |id: &str| match control(state, id)?.value {
        ControlValue::Number(percent) => Some(percent / 100.0),
        _ => None,
    };
    let &[shadows, centre, highlights] = controls else {
        return;
    };
    let (Some(shadows), Some(centre), Some(highlights)) =
        (fraction(shadows), fraction(centre), fraction(highlights))
    else {
        return;
    };
    let zones = Zones::new(shadows, centre, highlights);
    let mut weights: [Vec<f32>; 3] = Default::default();
    for k in 0..TONAL_RANGES_SAMPLES {
        let at = zones.weights(k as f32 / (TONAL_RANGES_SAMPLES - 1) as f32);
        for (samples, weight) in weights.iter_mut().zip(at) {
            samples.push(weight);
        }
    }
    let mut args = Args::new();
    args.set(
        "tool",
        words.text(&messages::title(tool.definition().tool.id)),
    );
    let name = words.text_with("tonal-ranges-name", Some(&args));
    let [s, m, h] = &weights;
    TonalRanges::new(&name, [s, m, h], zones.fulcrum).show(ui);
}

/// How many points the strips sample their curve at: darktable's 200 steps of AgX's and one.
const STRIP_SAMPLES: usize = 201;

/// AgX's strip of its tone curve (`Widget::AgxCurve`): the curve the operation renders and
/// the marks on it, from the tool's values shown, a change pending included, so a drag
/// redraws it at once, the tool's code guarded on the UI thread; behind the curve, the
/// histogram of the tool's readout as `readouts` last measured it, none until then. Read
/// only; its tooltip says what it shows.
pub(super) fn agx_curve_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &dyn ProcessingTool,
    state: &ToolState,
    readouts: &Readouts,
) {
    let values = pending::values(state);
    let Ok(Some((strip, samples))) = catch_unwind(AssertUnwindSafe(|| {
        let strip = tool.curve_strip(&values)?;
        let samples: Vec<f32> = (0..STRIP_SAMPLES)
            .map(|k| (strip.curve)(k as f32 / (STRIP_SAMPLES - 1) as f32))
            .collect();
        Some((strip, samples))
    })) else {
        return;
    };
    let mut args = Args::new();
    args.set(
        "tool",
        words.text(&messages::title(tool.definition().tool.id)),
    );
    let name = words.text_with("agx-curve-name", Some(&args));
    let end = |end: apertrust_tools::StripEnd| CurveEnd {
        at: end.at,
        fallback: end.fallback,
    };
    let measured = measured(tool, tool.drawn_readout(&values), readouts);
    let mut curve = AgxCurve::new(
        &name,
        &samples,
        strip.subject,
        (end(strip.shadows), end(strip.highlights)),
    );
    if let Some((histogram, bins)) = &measured {
        curve = curve.histogram(bins, histogram.range);
    }
    curve.show(ui).tip(words.text("agx-curve-tip"));
}

/// Sigmoid's strip of its tone curve (`Widget::SigmoidCurve`): the curve the operation
/// renders over [`STRIP_EV`](apertrust_color::sigmoid_curve::STRIP_EV) around middle grey,
/// from the tool's values shown, a change pending included, so a drag redraws it at once,
/// the tool's code guarded on the UI thread, sampled as AgX's; behind the curve, the histogram of the readout the
/// tool draws for those values as `readouts` last measured it, none until then. Read only;
/// its tooltip says what it shows.
pub(super) fn sigmoid_curve_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &dyn ProcessingTool,
    state: &ToolState,
    readouts: &Readouts,
) {
    let values = pending::values(state);
    let Ok(Some(samples)) = catch_unwind(AssertUnwindSafe(|| {
        let curve = tool.grey_strip(&values)?;
        let samples: Vec<f32> = (0..STRIP_SAMPLES)
            .map(|k| curve(k as f32 / (STRIP_SAMPLES - 1) as f32))
            .collect();
        Some(samples)
    })) else {
        return;
    };
    let mut args = Args::new();
    args.set(
        "tool",
        words.text(&messages::title(tool.definition().tool.id)),
    );
    let name = words.text_with("sigmoid-curve-name", Some(&args));
    let measured = measured(tool, tool.drawn_readout(&values), readouts);
    let mut curve = SigmoidCurve::new(&name, &samples);
    if let Some((histogram, bins)) = &measured {
        curve = curve.histogram(bins, histogram.range);
    }
    curve.show(ui).tip(words.text("sigmoid-curve-tip"));
}

/// A readout's histogram as the graphs draw it: its first channel's counts, its range,
/// and its 5th and 95th percentiles.
struct Drawn {
    bins: Vec<f32>,
    range: [f32; 2],
    percentiles: [f32; 2],
}

impl Drawn {
    fn histogram(&self) -> MaskHistogram<'_> {
        MaskHistogram {
            bins: &self.bins,
            range: self.range,
            percentiles: self.percentiles,
        }
    }
}

/// The histogram of `tool`'s readout `readout` as `readouts` last measured it, with its
/// first channel's counts as a graph draws them: none until then, or where it lacks a
/// channel.
fn measured<'r>(
    tool: &dyn ProcessingTool,
    readout: Option<&OperationReadout>,
    readouts: &'r Readouts,
) -> Option<(&'r Histogram, Vec<f32>)> {
    let histogram = readouts.histogram(tool.definition().tool.id, readout?.id)?;
    let channel = histogram.channels.first()?;
    Some((histogram, readouts::bins(channel)))
}

/// The histogram of `tool`'s first readout as `readouts` last measured it ([`measured`]):
/// none until then, or where it lacks a channel or the percentiles the warnings read.
fn histogram_of(tool: &dyn ProcessingTool, readouts: &Readouts) -> Option<Drawn> {
    let (histogram, bins) = measured(tool, tool.definition().readouts.first(), readouts)?;
    Some(Drawn {
        bins,
        range: histogram.range,
        percentiles: [histogram.percentile(0.05)?, histogram.percentile(0.95)?],
    })
}

/// How many points darktable samples its colour equalizer's graph at, one a degree.
const HUE_CURVE_SAMPLES: usize = 361;

/// darktable's graph of one of a colour equalizer's curves (`Widget::HueCurve`): the
/// nodes from the mirror, each named by its node, around the hue circle from where the
/// tool says the first sits (`ProcessingTool::curve_offset`), the curve the tool says the
/// operation renders through them (`ProcessingTool::curve` of the first) sampled as
/// darktable samples its graph, and the colours the tool paints (`ProcessingTool::curve_paint`).
/// A node moved sets its control, rounded to the decimals of its own row, the release
/// ending the gesture; a reset resets one node or all, all as one step; a middle-click shows
/// the tab's other view (`view` the one it shows). The tool's code runs on the UI thread, so a
/// panic in it draws no curve and moves nothing.
pub(super) fn hue_curve_row(
    ui: &mut egui::Ui,
    page: &Page<'_>,
    controls: &[&'static str],
    changes: &mut Vec<Change>,
) {
    let (words, tool, state) = (page.words, page.tool, page.state);
    let (wheel, view) = (page.wheel(), page.view);
    let definition = tool.definition();
    let id = definition.tool.id;
    let shown: Option<Vec<Band>> = controls
        .iter()
        .map(|&node| Band::of(definition, state, node))
        .collect();
    let (Some(shown), Some(&first)) = (shown, controls.first()) else {
        return;
    };
    let nodes: Vec<f32> = shown.iter().map(|node| node.value).collect();
    let names: Vec<String> = controls
        .iter()
        .map(|node| words.text(&messages::full(id, node)))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let values = pending::values(state);
    // On or off, the curve its values give, which a tool turned off keeps (decision 115).
    let drawn = catch_unwind(AssertUnwindSafe(|| {
        let curve = tool.curve(first, &values)?;
        let last = (HUE_CURVE_SAMPLES - 1) as f32;
        Some(
            (0..HUE_CURVE_SAMPLES)
                .map(|k| curve(360.0 * k as f32 / last))
                .collect::<Vec<f32>>(),
        )
    }));
    let offset = catch_unwind(AssertUnwindSafe(|| tool.curve_offset(first, &values)));
    let paint = catch_unwind(AssertUnwindSafe(|| tool.curve_paint(first, &values)))
        .ok()
        .flatten();
    let colour = |[r, g, b]: [f32; 3]| {
        let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        egui::Color32::from_rgb(byte(r), byte(g), byte(b))
    };
    let strip: Vec<egui::Color32> = paint
        .iter()
        .flat_map(|paint| paint.strip.iter().copied().map(colour))
        .collect();
    let background: Vec<egui::Color32> = paint
        .iter()
        .flat_map(|paint| paint.background.iter().copied().map(colour))
        .collect();
    let mut args = Args::new();
    args.set("tool", words.text(&messages::title(id)));
    let name = words.text_with("equalizer-name", Some(&args));
    let unit = definition
        .control(first)
        .and_then(|c| c.unit)
        .map(messages::unit_value);
    let mut graph = HueCurve::new(&name, &nodes, &names, [shown[0].min, shown[0].max])
        .step(shown[0].step)
        .decimals(usize::from(shown[0].decimals))
        .wheel(wheel)
        .strip(&strip)
        .enabled(shown.iter().any(|node| node.available));
    if let Some(paint) = &paint {
        graph = graph.background(&background, paint.columns);
    }
    if let Some(unit) = &unit {
        graph = graph.unit(unit);
    }
    if let Ok(Some(offset)) = offset {
        graph = graph.offset(offset);
    }
    let guarded = drawn.is_ok() && offset.is_ok();
    graph = match &drawn {
        Ok(Some(samples)) => graph.curve(samples),
        Ok(None) => graph,
        Err(_) => graph.no_curve(),
    };
    if !guarded {
        graph = graph.enabled(false);
    }
    match graph.show(ui) {
        Some(HueCurveAction::Move { node, value, done }) => {
            let (Some(band), Some(&control)) = (shown.get(node), controls.get(node)) else {
                return;
            };
            let value = band.rounded(value);
            // While dragged, what moves; on release, the value the gesture ends at.
            if value != band.value || done {
                changes.push(Change::Set {
                    tool: id,
                    control,
                    value: ControlValue::Number(value),
                    done,
                });
            }
        }
        Some(HueCurveAction::ResetNode(i)) => {
            if let Some(&control) = controls.get(i) {
                changes.push(Change::Reset { tool: id, control });
            }
        }
        Some(HueCurveAction::Reset) => {
            let resets = controls
                .iter()
                .map(|&control| Change::Reset { tool: id, control });
            changes.extend(one_step(resets.collect()));
        }
        Some(HueCurveAction::MiddleClick) => changes.extend(show_other_view(id, view)),
        None => {}
    }
}

/// `changes` as one history step: the change itself where there is one, else
/// [`Change::Step`].
pub(super) fn one_step(mut changes: Vec<Change>) -> Option<Change> {
    match changes.len() {
        0 => None,
        1 => changes.pop(),
        _ => Some(Change::Step(changes)),
    }
}

/// One band of a band graph as the mirror shows it, with what its own row would round a
/// value to.
pub(super) struct Band {
    pub(super) value: f32,
    pub(super) min: f32,
    pub(super) max: f32,
    step: f32,
    decimals: u8,
    pub(super) available: bool,
}

impl Band {
    /// The number control `id`, its decimals those of its own slider row.
    pub(super) fn of(
        definition: &ProcessingDefinition,
        state: &ToolState,
        id: &'static str,
    ) -> Option<Self> {
        let shown = control(state, id)?;
        let (Some(ControlKind::Number { min, max, step, .. }), ControlValue::Number(value)) =
            (definition.control(id).map(|c| c.kind), &shown.value)
        else {
            return None;
        };
        let decimals = definition
            .rows()
            .find_map(|row| match row {
                Row::Slider(slider) if slider.control == id => Some(slider.decimals),
                _ => None,
            })
            .unwrap_or(Slider::new(id).decimals);
        Some(Self {
            value: *value,
            min,
            max,
            step,
            decimals,
            available: shown.available,
        })
    }

    /// `value` as the band's row shows it, in its range.
    pub(super) fn rounded(&self, value: f32) -> f32 {
        shown_as(f64::from(value), self.decimals, self.min, self.max)
    }
}

#[cfg(test)]
mod tests;
