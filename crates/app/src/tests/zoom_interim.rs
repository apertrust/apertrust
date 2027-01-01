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

//! The zoomed view's interim frame in the Viewer through the app's real frame (decision
//! 99; `docs/gui.md`, While the view renders): a release's interim and the exact frame
//! after it each come in one cut, and Rendering… shows only once the exact frame is a
//! second late. The wait's timing is `interim`'s own tests'.

use super::*;

const EXTENT: [u32; 2] = [3000, 2000];
const RED: [f32; 4] = [0.8, 0.2, 0.2, 1.0];
const BLUE: [f32; 4] = [0.2, 0.2, 0.8, 1.0];
const GREEN: [f32; 4] = [0.2, 0.8, 0.2, 1.0];

/// The pixels of `harness`'s frame, drawn, within an 8-bit step of the frame pixel
/// `colour`, sRGB-encoded as a frame's are.
pub(super) fn painted(harness: &mut Harness<'_, Bench>, colour: [f32; 4]) -> usize {
    let drawn = harness.render().expect("drawn");
    let (pixels, _) = drawn.as_raw().as_chunks::<4>();
    let wanted = [0, 1, 2].map(|c| (colour[c] * 255.0).round() as u8);
    let near = |pixel: &&[u8; 4]| pixel.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 1);
    pixels.iter().filter(near).count()
}

/// The changes of Exposure sent since the last look, each with whether it is done.
pub(super) fn sets(harness: &mut Harness<'_, Bench>) -> Vec<bool> {
    (harness.state_mut().take_commands().into_iter())
        .filter_map(|command| match command {
            Command::SetControl { tool, done, .. } if tool == "exposure" => Some(done),
            _ => None,
        })
        .collect()
}

#[test]
fn a_release_s_interim_and_the_exact_frame_after_it_are_cuts() {
    // A drag's release would blend its frame in over the step's (decision 177); its
    // interim and the exact frame, each with its overview, come in one cut instead.
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness
        .ctx
        .global_style_mut(|style| style.animation_time = 0.1);
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.state().open_sized(EXTENT);
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    let photo = painted(&mut harness, RED);
    assert!(photo > 100_000, "the photo drawn: {photo} pixels");
    let whole = |pixels: usize| pixels > photo * 9 / 10;
    sets(&mut harness);
    // A drag of Exposure's slider, a step's frame, then its release.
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
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.step();
    harness.step();
    assert!(whole(painted(&mut harness, RED)));
    harness.event(pointer(at + egui::vec2(40.0, 0.0), false));
    harness.run();
    assert_eq!(sets(&mut harness), [true], "the release sent");
    // The release's interim: drawn at once, the step's frame gone.
    harness.state().detail_drawn(EXTENT, true, |_, _| BLUE);
    harness.step();
    assert!(whole(painted(&mut harness, BLUE)));
    assert_eq!(painted(&mut harness, RED), 0);
    // Its exact frame, the same `through`: drawn at once, the interim gone.
    harness.state().detail_drawn(EXTENT, false, |_, _| GREEN);
    harness.step();
    assert!(whole(painted(&mut harness, GREEN)));
    assert_eq!(painted(&mut harness, BLUE), 0);
}

#[test]
fn rendering_shows_once_the_exact_frame_after_an_interim_is_a_second_late() {
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness.state().open_sized(EXTENT);
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    // An edit, and its interim at once: no Rendering….
    let command = Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: apertrust_tools::ControlValue::Number(0.5),
        done: true,
    };
    let ctx = harness.ctx.clone();
    let number = harness.state_mut().send_edit(command, &ctx);
    harness.state().detail_drawn(EXTENT, true, |_, _| BLUE);
    harness.run();
    assert!(harness.query_by_label("Rendering…").is_none());
    // The same interim, its edit sent a second ago: Rendering….
    let wait = &mut harness.state_mut().interim;
    *wait = crate::interim::Wait::default();
    wait.sent(number, Instant::now() - mirror::RENDERING_AFTER);
    harness.run();
    assert!(harness.query_by_label("Rendering…").is_some());
    // The exact frame: gone.
    harness.state().detail_drawn(EXTENT, false, |_, _| GREEN);
    harness.run();
    assert!(harness.query_by_label("Rendering…").is_none());
}
