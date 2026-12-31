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

//! A slow control drag's frames in the Viewer through the app's real frame (decision 177):
//! a step's frame and the settle after it blend in under the step's frame before them,
//! drawn from the Viewer's own copy, made as that frame was first drawn, the app repainting
//! only meanwhile. The blend's timing is `blend`'s own tests'.

use super::*;

const EXTENT: [u32; 2] = [3000, 2000];
const RED: [f32; 4] = [0.8, 0.2, 0.2, 1.0];
const BLUE: [f32; 4] = [0.2, 0.2, 0.8, 1.0];
const GREEN: [f32; 4] = [0.2, 0.8, 0.2, 1.0];

/// The pixels of `harness`'s frame, drawn, within an 8-bit step of the frame pixel
/// `colour`, sRGB-encoded as a frame's are.
fn painted(harness: &mut Harness<'_, Bench>, colour: [f32; 4]) -> usize {
    let drawn = harness.render().expect("drawn");
    let (pixels, _) = drawn.as_raw().as_chunks::<4>();
    let wanted = [0, 1, 2].map(|c| (colour[c] * 255.0).round() as u8);
    let near = |pixel: &&[u8; 4]| pixel.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 1);
    pixels.iter().filter(near).count()
}

/// The changes of Exposure sent since the last look, each with whether it is done.
fn sets(harness: &mut Harness<'_, Bench>) -> Vec<bool> {
    (harness.state_mut().take_commands().into_iter())
        .filter_map(|command| match command {
            Command::SetControl { tool, done, .. } if tool == "exposure" => Some(done),
            _ => None,
        })
        .collect()
}

#[test]
fn a_slow_drag_s_frames_blend_in_under_the_frame_before_them() {
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    // The harness holds egui's animations still; the theme's motion would not.
    harness
        .ctx
        .global_style_mut(|style| style.animation_time = 0.1);
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.state().open_sized(EXTENT);
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    let photo = painted(&mut harness, RED);
    assert!(photo > 100_000, "the photo drawn: {photo} pixels");
    // The slider's tooltip may cover a corner of it while it is dragged.
    let whole = |pixels: usize| pixels > photo * 9 / 10;
    sets(&mut harness);
    // A press on Exposure's slider and a move: steps of a drag.
    let at = (harness.get_by_role_and_label(Role::Slider, "Exposure"))
        .rect()
        .center();
    harness.hover_at(at);
    harness.run();
    harness.event(pointer(at, true));
    harness.run();
    harness.event(egui::Event::PointerMoved(at + egui::vec2(40.0, 0.0)));
    harness.run();
    let steps = sets(&mut harness);
    assert!(
        !steps.is_empty() && !steps.contains(&true),
        "steps sent: {steps:?}"
    );
    // The first step's frame: a cut, the frame before it no step's.
    let first = harness.state().frame_drawn(EXTENT, |_, _| BLUE);
    harness.step();
    assert!(whole(painted(&mut harness, BLUE)));
    assert_eq!(painted(&mut harness, RED), 0);
    // A second move and its frame, the session having written into the first step's
    // buffer again before the window's next frame: the first step's frame is drawn over the
    // second's, at full strength at first, from the copy made as it was first drawn.
    harness.event(egui::Event::PointerMoved(at + egui::vec2(80.0, 0.0)));
    harness.run();
    let steps = sets(&mut harness);
    assert!(
        !steps.is_empty() && !steps.contains(&true),
        "steps sent: {steps:?}"
    );
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    let pixels = (first.size() / 16) as usize;
    let queue = apertrust_ui::testing::queue();
    queue.write_buffer(&first, 0, bytemuck::cast_slice(&vec![GREEN; pixels]));
    queue.submit([]);
    harness.step();
    assert!(
        harness.ctx.has_requested_repaint(),
        "it repaints while it blends"
    );
    assert_eq!(painted(&mut harness, GREEN), 0, "the buffer's new frame");
    assert!(whole(painted(&mut harness, BLUE)));
    assert_eq!(painted(&mut harness, RED), 0);
    // A display frame later, past the blend's 100 ms: the step's frame alone.
    harness.step();
    assert!(whole(painted(&mut harness, RED)));
    assert_eq!(painted(&mut harness, BLUE), 0);
    // The release, and its settled frame: blended in the same way.
    harness.event(pointer(at + egui::vec2(80.0, 0.0), false));
    harness.run();
    assert_eq!(sets(&mut harness), [true], "the release sent");
    harness.state().frame_drawn(EXTENT, |_, _| BLUE);
    harness.step();
    assert!(whole(painted(&mut harness, RED)));
    assert_eq!(painted(&mut harness, BLUE), 0);
    harness.step();
    assert!(whole(painted(&mut harness, BLUE)));
    assert_eq!(painted(&mut harness, RED), 0);
    let now = harness.ctx.input(|input| input.time);
    assert!(
        harness.state().blend.outgoing(now).is_none(),
        "its copy dropped"
    );
}
