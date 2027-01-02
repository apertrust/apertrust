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

//! Which of a moved frame's layers fill the step's output (decision 181): the whole
//! photo's alone, the frame at Fit or the overview zoomed, never a detail.

use super::*;
use apertrust_engine::session::Overview;
use apertrust_engine::view::{View as ViewOf, ViewScale, place};
use eframe::wgpu;

const EXTENT: [u32; 2] = [6000, 4000];

fn buffer(label: &'static str) -> wgpu::Buffer {
    apertrust_ui::testing::device().create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: 16 * 60 * 40,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// A 60 × 40 frame of the whole photo, or of a detail with an overview, placed by a step
/// that shifts it, its outline the photo's rectangle.
fn frame(zoomed: bool) -> Frame {
    let [w, h] = EXTENT.map(f64::from);
    let corners = [[100.0, 0.0], [w + 100.0, 0.0], [w + 100.0, h], [100.0, h]];
    Frame {
        buffer: buffer("frame"),
        width: 60,
        height: 40,
        through: 1,
        timings: Default::default(),
        latency_ms: 0.0,
        place: FramePlace {
            scale: 0.01,
            origin: [0, 0],
            extent: EXTENT,
        },
        overview: zoomed.then(|| Overview {
            buffer: buffer("overview"),
            width: 60,
            height: 40,
        }),
        detail_pending: false,
        setup_pending: false,
        moved: Some(Moved {
            through: 2,
            frame: 1,
            extent: EXTENT,
            corners,
            overview: zoomed.then_some(corners),
            outline: [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
            marks: Vec::new(),
        }),
    }
}

#[test]
fn only_the_whole_photo_s_layer_fills() {
    let at = place(
        EXTENT,
        (2400, 1600),
        &ViewOf {
            scale: ViewScale::Fit,
            centre: [0.5, 0.5],
        },
    );
    // At Fit the frame is the whole photo: it fills, with nothing under it.
    let (under, shown) = layers(&frame(false), &at).expect("moved");
    assert!(under.is_none());
    assert!(shown.outline.is_some(), "the frame at Fit fills");
    // Zoomed, the overview under the detail fills, and the detail draws only where it
    // reaches, so the overview shows round it.
    let (under, shown) = layers(&frame(true), &at).expect("moved");
    assert!(
        under.expect("the overview").outline.is_some(),
        "the overview fills"
    );
    assert!(shown.outline.is_none(), "the detail does not fill");
}
