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

//! The scopes: a gradient measured, and the scopes in use beside the Tools panel's.

use egui::{Color32, Ui, vec2};

use crate::components::{
    Clipped, Histogram, HistogramBins, Scale, Scope, ScopeView, VectorscopeBins, WaveformBins,
};
use crate::theme::Theme;

use super::Demo;

/// The four graphs of a photo that clips at both ends, with their controls shown, as the
/// pointer over them would show them.
///
/// The first two have the clipping overlays to toggle, the next two not yet. The last has
/// nothing measured yet and an app that cannot measure the vectorscope.
pub(super) fn scopes_in_use(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let width = (ui.available_width() - t.spacing.l) / 2.0;
    let measured = &demo.scopes.clipping;
    let mut actions = Vec::new();
    for row in [0..2, 2..4, 4..5] {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.l;
            for k in row.clone() {
                let scopes = if k < 4 {
                    measured.scopes(demo.scopes.in_use[k]).overlays(k < 2)
                } else {
                    Histogram::new(demo.scopes.in_use[k]).available(&[
                        Scope::Histogram,
                        Scope::Waveform,
                        Scope::Parade,
                    ])
                }
                .show_controls(true)
                .id_salt(("scopes in use", k));
                let action = ui.allocate_ui(vec2(width, 0.0), |ui| scopes.show(ui)).inner;
                if let Some(action) = action {
                    actions.push((k, action));
                }
            }
        });
        ui.add_space(t.spacing.l);
    }
    for (k, action) in actions {
        demo.scopes.in_use[k].apply(action);
        demo.last = format!("Scopes {}: {action:?}", k + 1);
    }
}

/// The gallery's photo for the scopes: brightness rising across it, from near black to
/// near white, under a cool sky that warms down to sunlit ground. Its red, green and blue
/// at a point from 0 to 1 across and down.
fn gradient(x: f32, y: f32) -> [f32; 3] {
    let value = 0.04 + 0.9 * x.powf(1.4);
    let sky = [0.70, 0.86, 1.0];
    let ground = [1.0, 0.80, 0.55];
    std::array::from_fn(|k| value * (sky[k] + (ground[k] - sky[k]) * y))
}

/// A photo measured as the engine is to measure the shown frame for the scopes: the counts
/// of a histogram, a waveform and a vectorscope, and how much clips.
#[derive(Clone, Debug)]
pub(super) struct Measured {
    /// Red, green, blue and luminance.
    histogram: [Vec<f32>; 4],
    waveform: [Vec<f32>; 4],
    vectorscope: Vec<f32>,
    /// Each vectorscope cell's hue at full saturation and brightness, as the engine gives
    /// darktable's.
    colours: Vec<Color32>,
    clipped: Clipped,
}

const BINS: usize = 128;
const COLUMNS: usize = 64;
const LEVELS: usize = 64;
const GRID: usize = 48;

impl Measured {
    /// Measures a 1024 × 96 photo whose pixel at a point, 0 to 1 across and down, is `pixel`
    /// before it is clipped to the display.
    fn of(pixel: impl Fn(f32, f32) -> [f32; 3]) -> Measured {
        let (width, height) = (1024, 96);
        let bin = |v: f32, n: usize| ((v * n as f32) as usize).min(n - 1);
        let mut histogram: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; BINS]);
        let mut waveform: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; COLUMNS * LEVELS]);
        let mut vectorscope = vec![0.0; GRID * GRID];
        let (mut shadows, mut highlights) = (0, 0);
        for y in 0..height {
            for x in 0..width {
                let raw = pixel(
                    (x as f32 + 0.5) / width as f32,
                    (y as f32 + 0.5) / height as f32,
                );
                shadows += usize::from(raw.iter().any(|&c| c <= 0.0));
                highlights += usize::from(raw.iter().any(|&c| c >= 1.0));
                let [r, g, b] = raw.map(|c| c.clamp(0.0, 1.0));
                let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let column = x * COLUMNS / width;
                for (k, value) in [r, g, b, luminance].into_iter().enumerate() {
                    histogram[k][bin(value, BINS)] += 1.0;
                    waveform[k][column * LEVELS + bin(value, LEVELS)] += 1.0;
                }
                // The hue plane, red to the right and green a third of a turn on.
                let (a, c) = (r - (g + b) / 2.0, (g - b) * 3f32.sqrt() / 2.0);
                let cell = bin((1.0 - c) / 2.0, GRID) * GRID + bin((a + 1.0) / 2.0, GRID);
                vectorscope[cell] += 1.0;
            }
        }
        let colours = (0..GRID * GRID)
            .map(|cell| {
                // The hue at the cell's centre, in sixths of a turn from red.
                let centre = |k: usize| 2.0 * (k as f32 + 0.5) / GRID as f32 - 1.0;
                let (a, c) = (centre(cell % GRID), -centre(cell / GRID));
                let hue = c.atan2(a).to_degrees().rem_euclid(360.0) / 60.0;
                let channel = |n: f32| {
                    let k = (n + hue) % 6.0;
                    1.0 - k.min(4.0 - k).clamp(0.0, 1.0)
                };
                let byte = |v: f32| (v * 255.0).round() as u8;
                Color32::from_rgb(byte(channel(5.0)), byte(channel(3.0)), byte(channel(1.0)))
            })
            .collect();
        let pixels = (width * height) as f32;
        Measured {
            histogram,
            waveform,
            vectorscope,
            colours,
            clipped: Clipped {
                shadows: shadows as f32 / pixels,
                highlights: highlights as f32 / pixels,
            },
        }
    }

    pub(super) fn scopes(&self, view: ScopeView) -> Histogram<'_> {
        let [red, green, blue, luminance] = &self.histogram;
        let [w_red, w_green, w_blue, w_luminance] = &self.waveform;
        Histogram::new(view)
            .histogram(HistogramBins {
                red,
                green,
                blue,
                luminance,
            })
            .waveform(WaveformBins {
                columns: COLUMNS,
                levels: LEVELS,
                red: w_red,
                green: w_green,
                blue: w_blue,
                luminance: w_luminance,
            })
            .vectorscope(VectorscopeBins {
                size: GRID,
                counts: &self.vectorscope,
                colours: &self.colours,
            })
            .clipped(self.clipped)
    }
}

/// The scopes' sample state: a gradient measured, and the same half as bright again from a
/// lower black, clipping at both ends; the pinned section's view, and the five in use.
#[derive(Clone, Debug)]
pub(super) struct ScopesDemo {
    pub(super) gradient: Measured,
    clipping: Measured,
    pub(super) pinned: ScopeView,
    in_use: [ScopeView; 5],
}

impl Default for ScopesDemo {
    fn default() -> Self {
        ScopesDemo {
            gradient: Measured::of(gradient),
            clipping: Measured::of(|x, y| gradient(x, y).map(|c| 1.5 * c - 0.05)),
            pinned: ScopeView::default(),
            in_use: [
                ScopeView {
                    scale: Scale::Logarithmic,
                    channels: [true, true, true, true],
                    highlight_clipping: true,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Waveform,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Parade,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Vectorscope,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Waveform,
                    ..ScopeView::default()
                },
            ],
        }
    }
}
