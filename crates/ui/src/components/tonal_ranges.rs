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

//! The tonal ranges' graph: color balance rgb's graph of its three zones' weights over
//! brightness, as darktable draws it first under its masks tab's luminance ranges
//! (`src/iop/colorbalancergb.c`, `dt_iop_tonecurve_draw`), in Apertrust's theme and the
//! Zones strip's size. Read-only: the shadows', mid-tones' and highlights' curves, from 0
//! at the foot to 1 at the top, over brightness from dark to light, darktable's grey ramp
//! under them, and the mid-tones centre marked where the three meet.
//!
//! It knows no zone: the caller gives each weight sampled evenly over the brightness, and
//! the centre's.

use egui::{Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::equalizer::{STRIP, gradient};
use crate::theme;

pub struct TonalRanges<'a> {
    name: &'a str,
    weights: [&'a [f32]; 3],
    centre: f32,
}

impl<'a> TonalRanges<'a> {
    /// `name` is its full, translated name, what screen readers say, and its id. `weights`
    /// are the shadows', the mid-tones' and the highlights', each from 0 to 1, sampled
    /// evenly over the brightness from black to white, at least two; `centre` is where the
    /// mid-tones centre lies on that brightness, from 0 to 1.
    pub fn new(name: &'a str, weights: [&'a [f32]; 3], centre: f32) -> Self {
        TonalRanges {
            name,
            weights,
            centre,
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let t = theme(ui.ctx());
        // The graph the Zones strip's size, darktable's grey ramp under it, as the band
        // graph's tone bar is under its graph.
        let (outer, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), STRIP + t.spacing.xs + t.spacing.m),
            Sense::hover(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, self.name));
        let area = Rect::from_min_size(outer.min, vec2(outer.width(), STRIP));
        let ramp = Rect::from_x_y_ranges(
            area.x_range(),
            area.bottom() + t.spacing.xs..=outer.bottom(),
        );
        let painter = ui.painter_at(outer);
        painter.rect_filled(area, t.shape.radius_small, t.colors.sunken);
        // The tones across, black to white, as darktable's gradient: colours that are
        // data, not tokens.
        painter.add(gradient(ramp, true));

        // A weight of 0 or 1 drawn whole inside the graph.
        let plot = area.shrink2(vec2(0.0, t.sizes.curve_line / 2.0));
        let x_at = |along: f32| plot.left() + along.clamp(0.0, 1.0) * plot.width();
        let y_at = |weight: f32| plot.bottom() - weight.clamp(0.0, 1.0) * plot.height();
        painter.vline(
            x_at(self.centre),
            area.y_range(),
            Stroke::new(t.shape.hairline, t.colors.text_secondary),
        );
        // darktable draws its graph's colour dimmed for the shadows, at half, and the
        // mid-tones, at three quarters: here the text's tokens, the brightest last.
        let colours: [Color32; 3] = [
            t.colors.text_disabled,
            t.colors.text_secondary,
            t.colors.text,
        ];
        for (samples, colour) in self.weights.into_iter().zip(colours) {
            if samples.len() < 2 {
                continue;
            }
            let last = (samples.len() - 1) as f32;
            let points: Vec<Pos2> = (samples.iter().enumerate())
                .map(|(k, &weight)| pos2(x_at(k as f32 / last), y_at(weight)))
                .collect();
            painter.add(Shape::line(points, Stroke::new(t.sizes.curve_line, colour)));
        }
        response
    }
}
