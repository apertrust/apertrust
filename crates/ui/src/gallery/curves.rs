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

//! The curves: Curves', the tone equalizer's and the colour equalizer's hue curve; and
//! Colour balance's colour wheels; and AgX's and Sigmoid's strips of their tone curves.

use egui::{Color32, Ui, vec2};

use crate::components::{
    AgxCurve, Axis, ColourWheel, ColourWheels, ColourWheelsAction, Curve, CurveAction, CurveEnd,
    Equalizer, EqualizerAction, HueCurve, HueCurveAction, MaskHistogram, SigmoidCurve,
};
use crate::theme::Theme;

use super::Demo;

/// Curves' Luma curve, its handles the curve's ends, over a histogram; its red
/// curve on a logarithmic axis, with levels; and its green curve, disabled.
pub(super) fn curves(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let width = (ui.available_width() - 2.0 * t.spacing.l) / 3.0;
    let green = [(0.0, 0.0), (0.5, 0.42), (1.0, 1.0)];
    let (black, white) = demo.curves.levels;
    let nodes: Vec<(f32, f32)> = std::iter::once((black, 0.0))
        .chain(demo.curves.curve.iter().copied())
        .chain(std::iter::once((white, 1.0)))
        .collect();
    let luma = Smooth::through(&nodes);
    let red = Smooth::through(&demo.curves.red_curve);
    let (luma_action, red_action) = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.l;
            let luma_action = ui
                .allocate_ui(vec2(width, width + t.sizes.row), |ui| {
                    Curve::new("Curves, Luma", &demo.curves.curve)
                        .function(&|x| luma.at(x))
                        .ends(black, white)
                        .histogram(&demo.curves.histogram)
                        .max_points(18)
                        .show(ui)
                })
                .inner;
            let red_action = ui
                .allocate_ui(vec2(width, width + t.sizes.row), |ui| {
                    Curve::new("Curves, Red", &demo.curves.red_curve)
                        .function(&|x| red.at(x))
                        .levels(demo.curves.red_levels.0, demo.curves.red_levels.1)
                        .axis(Axis::Log(32.0))
                        .max_points(20)
                        .show(ui)
                })
                .inner;
            ui.allocate_ui(vec2(width, width + t.sizes.row), |ui| {
                Curve::new("Curves, Green", &green)
                    .levels(0.0, 1.0)
                    .enabled(false)
                    .show(ui)
            });
            (luma_action, red_action)
        })
        .inner;
    for (action, points, levels, name, reset) in [
        (
            luma_action,
            &mut demo.curves.curve,
            &mut demo.curves.levels,
            "Luma",
            vec![],
        ),
        (
            red_action,
            &mut demo.curves.red_curve,
            &mut demo.curves.red_levels,
            "Red",
            vec![(0.0, 0.0), (1.0, 1.0)],
        ),
    ] {
        let Some(action) = action else { continue };
        match action {
            CurveAction::Move { index, x, y, .. } => points[index] = (x, y),
            CurveAction::Add { x, y } => {
                let at = points.partition_point(|p| p.0 < x);
                points.insert(at, (x, y));
            }
            CurveAction::Remove(index) => {
                points.remove(index);
            }
            CurveAction::BlackPoint { value, .. } => levels.0 = value,
            CurveAction::WhitePoint { value, .. } => levels.1 = value,
            CurveAction::Reset => {
                *points = reset;
                *levels = (0.0, 1.0);
            }
        }
        demo.last = format!("Curves, {name}: {action:?}");
    }
}

/// A smooth curve through points, monotone between them (Fritsch and Carlson's cubic
/// Hermite): a stand-in for the engine's interpolation, which the curve leaves to its
/// caller.
struct Smooth<'a> {
    points: &'a [(f32, f32)],
    slopes: Vec<f32>,
}

impl<'a> Smooth<'a> {
    fn through(points: &'a [(f32, f32)]) -> Self {
        let secants: Vec<f32> = points
            .windows(2)
            .map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0).max(f32::EPSILON))
            .collect();
        let n = points.len();
        let mut slopes: Vec<f32> = (0..n)
            .map(
                |i| match (i.checked_sub(1).map(|k| secants[k]), secants.get(i)) {
                    (Some(a), Some(&b)) if a * b > 0.0 => (a + b) / 2.0,
                    (Some(_), Some(_)) => 0.0,
                    (Some(a), None) => a,
                    (None, Some(&b)) => b,
                    (None, None) => 0.0,
                },
            )
            .collect();
        for (i, &secant) in secants.iter().enumerate() {
            if secant == 0.0 {
                slopes[i] = 0.0;
                slopes[i + 1] = 0.0;
                continue;
            }
            let (a, b) = (slopes[i] / secant, slopes[i + 1] / secant);
            let length = a * a + b * b;
            if length > 9.0 {
                let scale = 3.0 / length.sqrt();
                slopes[i] = scale * a * secant;
                slopes[i + 1] = scale * b * secant;
            }
        }
        Smooth { points, slopes }
    }

    fn at(&self, x: f32) -> f32 {
        let p = self.points;
        let after = p.partition_point(|q| q.0 <= x);
        if after == 0 || after == p.len() {
            return p
                .get(after.min(p.len().saturating_sub(1)))
                .map_or(x, |q| q.1);
        }
        let ((x0, y0), (x1, y1)) = (p[after - 1], p[after]);
        let h = x1 - x0;
        let s = (x - x0) / h;
        let (s2, s3) = (s * s, s * s * s);
        (2.0 * s3 - 3.0 * s2 + 1.0) * y0
            + (s3 - 2.0 * s2 + s) * h * self.slopes[after - 1]
            + (3.0 * s2 - 2.0 * s3) * y1
            + (s3 - s2) * h * self.slopes[after]
    }
}

/// The tone equalizer's graph of its bands: with nothing measured yet, over a mask that
/// fits the bands, over one that overflows them at both ends, which shows darktable's two
/// warnings, and with no curve fitting the bands, drawn in the warning colour.
pub(super) fn equalizers(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let width = (ui.available_width() - t.spacing.l) / 2.0;
    let names = [
        "−8 EV", "−7 EV", "−6 EV", "−5 EV", "−4 EV", "−3 EV", "−2 EV", "−1 EV", "+0 EV",
    ];
    let curve = stand_in_curve(&demo.curves.bands);
    fn histogram((bins, percentiles): &(Vec<f32>, [f32; 2])) -> MaskHistogram<'_> {
        MaskHistogram {
            bins,
            range: [-8.0, 0.0],
            percentiles: *percentiles,
        }
    }
    let mut actions = Vec::new();
    for row in [[0, 1], [2, 3]] {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.l;
            for k in row {
                let (name, mask) = match k {
                    0 => ("Tone equalizer, nothing measured", None),
                    1 => (
                        "Tone equalizer, its mask",
                        Some(histogram(&demo.curves.mask)),
                    ),
                    2 => (
                        "Tone equalizer, a mask past both ends",
                        Some(histogram(&demo.curves.overflowing)),
                    ),
                    _ => ("Tone equalizer, no curve fits", None),
                };
                let mut graph = Equalizer::new(name, &demo.curves.bands, &names).histogram(mask);
                graph = if k == 3 {
                    graph.failed(true)
                } else {
                    graph.curve(&curve)
                };
                if let Some(action) = ui.allocate_ui(vec2(width, 0.0), |ui| graph.show(ui)).inner {
                    actions.push(action);
                }
            }
        });
        ui.add_space(t.spacing.l);
    }
    for action in actions {
        match &action {
            EqualizerAction::Move { to, .. } => demo.curves.bands.clone_from(to),
            EqualizerAction::ResetBand(i) => demo.curves.bands[*i] = 0.0,
            EqualizerAction::Reset => demo.curves.bands = vec![0.0; 9],
            EqualizerAction::MiddleClick => {}
        }
        demo.last = format!("Tone equalizer: {action:?}");
    }
}

/// The colour equalizer's graph of its hue nodes, over a stand-in for the hues the tool
/// paints: the hue strip under it, and each hue turned by the height behind it.
pub(super) fn hue_curve(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let names = [
        "Hue: red",
        "Hue: orange",
        "Hue: yellow",
        "Hue: green",
        "Hue: cyan",
        "Hue: blue",
        "Hue: lavender",
        "Hue: magenta",
    ];
    let hue = |turns: f32| -> Color32 {
        egui::ecolor::Hsva::new(turns.rem_euclid(1.0), 0.55, 0.85, 1.0).into()
    };
    const COLUMNS: usize = 25;
    let strip: Vec<Color32> = (0..COLUMNS)
        .map(|k| hue(k as f32 / (COLUMNS - 1) as f32))
        .collect();
    let background: Vec<Color32> = (0..9)
        .flat_map(|row| {
            let turned = 0.5 - row as f32 / 8.0;
            (0..COLUMNS).map(move |k| hue(k as f32 / (COLUMNS - 1) as f32 + turned))
        })
        .collect();
    // Straight lines between the nodes stand in for the tool's curve.
    let width = (ui.available_width() - t.spacing.l) / 2.0;
    let graph = HueCurve::new(
        "Colour equalizer, curve",
        &demo.curves.hue_nodes,
        &names,
        [-180.0, 180.0],
    )
    .offset(-10.0 / 360.0)
    .strip(&strip)
    .background(&background, COLUMNS)
    .unit("unit-degrees-value")
    .step(1.0);
    if let Some(action) = ui.allocate_ui(vec2(width, 0.0), |ui| graph.show(ui)).inner {
        match &action {
            HueCurveAction::Move { node, value, .. } => demo.curves.hue_nodes[*node] = *value,
            HueCurveAction::ResetNode(i) => demo.curves.hue_nodes[*i] = 0.0,
            HueCurveAction::Reset => demo.curves.hue_nodes = vec![0.0; 8],
            HueCurveAction::MiddleClick => {}
        }
        demo.last = format!("Colour equalizer: {action:?}");
    }
}

/// A smooth curve near the bands, 256 samples from −8 EV to +0 EV: a Gaussian-weighted
/// mean of them, a stand-in for the engine's fit, which the graph leaves to its caller.
fn stand_in_curve(bands: &[f32]) -> Vec<f32> {
    (0..256)
        .map(|k| {
            let exposure = -8.0 + 8.0 * k as f32 / 255.0;
            let (mut sum, mut weights) = (0.0, 0.0);
            for (i, &band) in bands.iter().enumerate() {
                let d = exposure - (i as f32 - 8.0);
                let weight = (-d * d / 0.8).exp();
                sum += weight * band;
                weights += weight;
            }
            sum / weights
        })
        .collect()
}

/// A sample of the tone equalizer's mask: 256 bins from −8 EV to +0 EV, a photo's tones
/// in three humps, or one whose shadows and highlights pile into the end bins, with its
/// 5th and 95th percentiles in EV.
fn mask_histogram(overflowing: bool) -> (Vec<f32>, [f32; 2]) {
    let hump = |e: f32, at: f32, width: f32| (-(e - at) * (e - at) / (2.0 * width * width)).exp();
    let bins: Vec<f32> = (0..256)
        .map(|k| {
            let e = -8.0 + 8.0 * k as f32 / 255.0;
            // A little grain, as a photo's counts have, from an integer hash: a sine's last
            // bit, which each system's maths library rounds its own way, would move it.
            let hash = (k as u32).wrapping_mul(2_654_435_761) >> 16;
            let grain = 0.9 + 0.2 * hash as f32 / 65_535.0;
            let counts = if overflowing {
                if !(2..=253).contains(&k) {
                    return 1.0;
                }
                0.06 * hump(e, -4.0, 1.2) + 0.4 * (e + 0.3).exp() + 0.4 * (-(e + 7.7)).exp()
            } else {
                0.45 * hump(e, -5.4, 0.9) + 0.8 * hump(e, -3.2, 0.8) + 0.3 * hump(e, -1.6, 0.4)
            };
            counts * grain
        })
        .collect();
    let total: f32 = bins.iter().sum();
    let percentile = |share: f32| {
        let mut sum = 0.0;
        let k = bins
            .iter()
            .position(|&count| {
                sum += count;
                sum >= share * total
            })
            .unwrap_or(255);
        -8.0 + 8.0 * k as f32 / 255.0
    };
    let percentiles = [percentile(0.05), percentile(0.95)];
    (bins, percentiles)
}

/// The curves' sample values: Curves' Luma curve, the points between its ends,
/// and a histogram; its red curve, on a logarithmic axis, with levels.
#[derive(Clone, Debug)]
pub(super) struct CurvesDemo {
    curve: Vec<(f32, f32)>,
    levels: (f32, f32),
    histogram: Vec<f32>,
    red_curve: Vec<(f32, f32)>,
    red_levels: (f32, f32),
    /// The tone equalizer's bands, −8 EV to +0 EV, and its mask's histograms: one that
    /// fits the bands and one that overflows them at both ends.
    bands: Vec<f32>,
    mask: (Vec<f32>, [f32; 2]),
    overflowing: (Vec<f32>, [f32; 2]),
    /// The colour equalizer's hue nodes, red to magenta, in degrees.
    hue_nodes: Vec<f32>,
    /// Colour balance's wheels, each its hue in degrees, its chroma and its luminance where
    /// they lie on the wheel, and the one selected: the board's.
    wheels: [[f32; 3]; 4],
    wheel: usize,
}

impl Default for CurvesDemo {
    fn default() -> Self {
        CurvesDemo {
            curve: vec![(0.25, 0.19), (0.72, 0.83)],
            levels: (0.03, 0.97),
            // Two humps, as a photo's luminance might have.
            histogram: (0..96)
                .map(|i| {
                    let x = (i as f32 + 0.5) / 96.0;
                    let hump = |at: f32, width: f32| (-((x - at) / width).powi(2)).exp();
                    hump(0.28, 0.11) + 0.55 * hump(0.62, 0.16) + 0.04
                })
                .collect(),
            red_curve: vec![(0.0, 0.0), (0.08, 0.14), (0.4, 0.52), (1.0, 1.0)],
            red_levels: (0.0, 1.0),
            bands: vec![0.0, 0.15, 0.4, 0.55, 0.45, 0.1, -0.35, -0.7, -0.9],
            mask: mask_histogram(false),
            overflowing: mask_histogram(true),
            hue_nodes: vec![0.0, 0.0, 20.0, 45.0, 0.0, -30.0, 0.0, 0.0],
            wheels: [
                [36.0, 0.0, 0.0],
                [216.0, 0.45, 0.2],
                [0.0, 0.0, 0.0],
                [42.0, 0.3, 0.0],
            ],
            wheel: 1,
        }
    }
}

/// Colour balance's colour wheels, over stand-ins for the colours the tool paints: the hues
/// round the ring, each chroma arc from white to its wheel's hue and the luminance arcs
/// from black to white.
pub(super) fn colour_wheels(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let hue = |degrees: f32, saturation: f32| -> Color32 {
        egui::ecolor::Hsva::new((degrees / 360.0).rem_euclid(1.0), saturation, 0.9, 1.0).into()
    };
    let ring: Vec<Color32> = (0..36).map(|k| hue(k as f32 * 10.0, 0.7)).collect();
    let arcs: Vec<[(f32, Color32); 2]> = (demo.curves.wheels.iter())
        .map(|&[degrees, ..]| [(0.0, Color32::WHITE), (1.0, hue(degrees, 0.7))])
        .collect();
    let luminance = [(0.0, Color32::BLACK), (1.0, Color32::WHITE)];
    let names = ["Global", "Shadows", "Mid-tones", "Highlights"];
    let wheels: [ColourWheel; 4] = std::array::from_fn(|k| {
        let [hue, chroma, lum] = demo.curves.wheels[k];
        ColourWheel {
            name: names[k],
            hue,
            chroma,
            luminance: lum,
            chroma_arc: &arcs[k],
            luminance_arc: &luminance,
        }
    });
    let width = (ui.available_width() - t.spacing.l) / 2.0;
    let actions = ui
        .allocate_ui(vec2(width, 0.0), |ui| {
            ColourWheels::new("Colour balance, colour wheels", &wheels, demo.curves.wheel)
                .ring(&ring)
                .show(ui)
        })
        .inner;
    for action in actions {
        match action {
            ColourWheelsAction::Select(k) => demo.curves.wheel = k,
            ColourWheelsAction::Point {
                wheel, hue, chroma, ..
            } => demo.curves.wheels[wheel][..2].copy_from_slice(&[hue, chroma]),
            ColourWheelsAction::Chroma { wheel, chroma, .. } => {
                demo.curves.wheels[wheel][1] = chroma;
            }
            ColourWheelsAction::Luminance {
                wheel, luminance, ..
            } => demo.curves.wheels[wheel][2] = luminance,
            ColourWheelsAction::Reset(k) => demo.curves.wheels[k] = [0.0; 3],
        }
        demo.last = format!("Colour wheels: {action:?}");
    }
}

/// AgX's strip of its tone curve, read-only: over the input range −10 to +6.5 EV, a curve
/// with its subject and the two ends of its straight part, and the same with its shadows'
/// side drawn in the warning colour, where it has lost its S shape.
pub(super) fn agx_curve(ui: &mut Ui, t: &Theme) {
    let logistic = |x: f32| 1.0 / (1.0 + (-9.0 * (x - 0.6)).exp());
    let at = |x: f32| (logistic(x) - logistic(0.0)) / (logistic(1.0) - logistic(0.0));
    let samples: Vec<f32> = (0..=200).map(|k| at(k as f32 / 200.0)).collect();
    let end = |x: f32, fallback| CurveEnd {
        at: [x, at(x)],
        fallback,
    };
    let width = (ui.available_width() - t.spacing.l) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = t.spacing.l;
        for (name, fallback) in [
            ("AgX, tone curve", false),
            ("AgX, tone curve, warned", true),
        ] {
            ui.allocate_ui(vec2(width, 0.0), |ui| {
                let ends = (end(0.45, fallback), end(0.75, false));
                AgxCurve::new(name, &samples, [0.6, at(0.6)], ends).show(ui);
            });
        }
    });
}

/// Sigmoid's strip of its tone curve, read-only: over −8 to +8 EV around middle grey, a
/// curve rising through middle grey, its centre cross, and the same over a photo's light.
pub(super) fn sigmoid_curve(ui: &mut Ui, t: &Theme) {
    let grey = 0.5;
    let at = |x: f32| {
        let film = (16.0 * (x - grey)).exp2();
        (film / (1.0 + film)).powf(0.42)
    };
    let samples: Vec<f32> = (0..=200).map(|k| at(k as f32 / 200.0)).collect();
    let bins: Vec<f32> = (0..256)
        .map(|k| {
            let x = (k as f32 + 0.5) / 256.0;
            (-((x - 0.5) / 0.1).powi(2)).exp()
        })
        .collect();
    let width = (ui.available_width() - t.spacing.l) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = t.spacing.l;
        for (name, light) in [
            ("Sigmoid, tone curve", false),
            ("Sigmoid, over the photo", true),
        ] {
            ui.allocate_ui(vec2(width, 0.0), |ui| {
                let mut curve = SigmoidCurve::new(name, &samples);
                if light {
                    curve = curve.histogram(&bins, [0.5 / 256.0, 255.5 / 256.0]);
                }
                curve.show(ui);
            });
        }
    });
}
