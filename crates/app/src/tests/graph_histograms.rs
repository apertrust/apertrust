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

//! What the frame tests of a tool's graph with its histogram share, Curves' and Levels':
//! the bench with the tool shown, its tabs, the readouts the app asked for it, and the
//! histograms the frame drew in its graph.

use apertrust_engine::session::ReadoutId;

use super::*;

/// The bench with the photo open and live and the tool `tool` shown, on its first tab.
pub(super) fn tool_bench(tool: &'static str) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let values = photo_values(0.0, harness.state().record.count());
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(tool, &ctx);
    harness.run();
    harness.run();
    harness
}

/// Chooses the tool's tab named `tab`.
pub(super) fn choose_tab(harness: &mut Harness<'static, Bench>, tab: &str) {
    harness.get_by_role_and_label(Role::Tab, tab).click();
    harness.run();
    harness.run();
}

/// The tool `tool`'s readouts the app asked the session to count last.
pub(super) fn asked(harness: &Harness<'static, Bench>, tool: &str) -> Vec<ReadoutId> {
    let sent = harness.state().record.sent();
    let last = (sent.into_iter().rev()).find_map(|command| match command {
        Command::Readouts(asked) => Some(asked),
        _ => None,
    });
    let asked = last.expect("the readouts asked");
    asked.into_iter().filter(|id| id.tool == tool).collect()
}

/// Each histogram the frame drawn last fills inside `area`, in order, by its hue, its
/// dominant channel, `'r'`, `'g'` or `'b'`, or `'k'` for a grey, with its bars, one a bin,
/// each as a rectangle from `area`'s top left.
pub(super) fn bars(
    harness: &Harness<'static, Bench>,
    area: egui::Rect,
) -> Vec<(char, Vec<egui::Rect>)> {
    let hue = |c: egui::Color32| {
        let [r, g, b, _] = c.to_array();
        if r.abs_diff(g) <= 2 && g.abs_diff(b) <= 2 {
            'k'
        } else if r > g && r > b {
            'r'
        } else if g > b {
            'g'
        } else {
            'b'
        }
    };
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh)
                if !mesh.vertices.is_empty()
                    && area.expand(0.5).contains_rect(mesh.calc_bounds())
                    && (mesh.vertices.iter()).all(|v| v.color == mesh.vertices[0].color) =>
            {
                let bar = |corners: &[egui::epaint::Vertex]| {
                    let rect =
                        egui::Rect::from_points(&corners.iter().map(|v| v.pos).collect::<Vec<_>>());
                    rect.translate(-area.min.to_vec2())
                };
                Some((
                    hue(mesh.vertices[0].color),
                    mesh.vertices.chunks(4).map(bar).collect(),
                ))
            }
            _ => None,
        })
        .collect()
}
