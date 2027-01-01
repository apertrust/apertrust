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

//! A frame rendered while an operation's setup work runs as a job, in the Viewer through
//! the app's real frame (decision 179; `docs/gui.md`, While the view renders): the pending
//! frame and the exact one after it each come in one cut, at Fit, and Rendering… shows
//! only once the exact frame is a second late. The wait's timing is `interim`'s own
//! tests'.

use super::zoom_interim::{painted, sets};
use super::*;

const EXTENT: [u32; 2] = [3000, 2000];
const RED: [f32; 4] = [0.8, 0.2, 0.2, 1.0];
const BLUE: [f32; 4] = [0.2, 0.2, 0.8, 1.0];
const GREEN: [f32; 4] = [0.2, 0.8, 0.2, 1.0];

#[test]
fn a_release_s_setup_pending_frame_and_the_exact_frame_after_it_are_cuts() {
    // A drag's release would blend its frame in over the step's (decision 177); its frame
    // pending on Lens correction's search, and the exact frame the search's end brings,
    // come in one cut instead.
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
    // The release's frame, pending on the search: drawn at once, the step's frame gone.
    harness.state().setup_pending_drawn(EXTENT, |_, _| BLUE);
    harness.step();
    assert!(whole(painted(&mut harness, BLUE)));
    assert_eq!(painted(&mut harness, RED), 0);
    // The exact frame, the same `through`, with no command: drawn at once, the pending
    // one gone.
    harness.state().frame_drawn(EXTENT, |_, _| GREEN);
    harness.step();
    assert!(whole(painted(&mut harness, GREEN)));
    assert_eq!(painted(&mut harness, BLUE), 0);
}

#[test]
fn rendering_shows_once_the_exact_frame_after_a_setup_pending_one_is_a_second_late() {
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness.state().open_sized(EXTENT);
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    // An edit, and its pending frame at once: no Rendering….
    let command = Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: apertrust_tools::ControlValue::Number(0.5),
        done: true,
    };
    let ctx = harness.ctx.clone();
    let number = harness.state_mut().send_edit(command, &ctx);
    harness.state().setup_pending_drawn(EXTENT, |_, _| BLUE);
    harness.run();
    assert!(painted(&mut harness, BLUE) > 100_000, "drawn at once");
    assert!(harness.query_by_label("Rendering…").is_none());
    // The same frame, its edit sent a second ago: Rendering….
    let wait = &mut harness.state_mut().interim;
    *wait = crate::interim::Wait::default();
    wait.sent(number, Instant::now() - mirror::RENDERING_AFTER);
    harness.run();
    assert!(harness.query_by_label("Rendering…").is_some());
    // The exact frame: gone.
    harness.state().frame_drawn(EXTENT, |_, _| GREEN);
    harness.run();
    assert!(harness.query_by_label("Rendering…").is_none());
}
