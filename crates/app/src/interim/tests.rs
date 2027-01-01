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

use apertrust_engine::session::Overview;
use apertrust_engine::view::FramePlace;
use eframe::wgpu;

use super::*;

/// A buffer for a frame of 4 × 4 pixels.
fn buffer() -> wgpu::Buffer {
    apertrust_ui::testing::device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("interim test frame"),
        size: 4 * 4 * 16,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// A zoomed frame through `through`: the detail with its overview, an interim where
/// `pending`; with no overview, the fitted frame of a drag's step, pending, or a frame at
/// Fit.
fn frame(through: u64, pending: bool, overview: bool) -> Frame {
    Frame {
        buffer: buffer(),
        width: 4,
        height: 4,
        through,
        timings: Default::default(),
        latency_ms: 0.0,
        place: FramePlace {
            scale: 1.0,
            origin: [0, 0],
            extent: [4, 4],
        },
        overview: overview.then(|| Overview {
            buffer: buffer(),
            width: 4,
            height: 4,
        }),
        detail_pending: pending,
        setup_pending: false,
        moved: None,
    }
}

#[test]
fn rendering_shows_a_second_after_the_edit_an_interim_answers_until_the_exact_frame() {
    let sent = Instant::now();
    let mut wait = Wait::default();
    wait.sent(4, sent - Duration::from_millis(300));
    wait.sent(5, sent);
    let interim = frame(5, true, true);
    // At the interim, 200 ms after the edit: not yet, 800 ms to go.
    let at = sent + Duration::from_millis(200);
    assert_eq!(
        wait.rendering(Some(&interim), at),
        (false, Some(Duration::from_millis(800)))
    );
    // A second after the edit, still the interim: Rendering…
    let later = sent + RENDERING_AFTER;
    assert_eq!(wait.rendering(Some(&interim), later), (true, None));
    // The exact frame, the same `through`, not pending: gone.
    let exact = frame(5, false, true);
    assert_eq!(wait.rendering(Some(&exact), later), (false, None));
    // A second edit's interim waits from that edit.
    let again = later + Duration::from_millis(500);
    wait.sent(6, again);
    let at = again + Duration::from_millis(100);
    assert_eq!(
        wait.rendering(Some(&frame(6, true, true)), at),
        (false, Some(Duration::from_millis(900)))
    );
}

#[test]
fn an_interim_with_no_edit_recorded_waits_from_when_it_was_first_seen() {
    // A pan's interim, or one whose edit came from elsewhere: from its first sight, not
    // again from each frame drawn after it.
    let seen = Instant::now();
    let mut wait = Wait::default();
    let interim = frame(3, true, true);
    assert_eq!(
        wait.rendering(Some(&interim), seen),
        (false, Some(RENDERING_AFTER))
    );
    let half = seen + Duration::from_millis(500);
    assert_eq!(
        wait.rendering(Some(&interim), half),
        (false, Some(Duration::from_millis(500)))
    );
    assert_eq!(
        wait.rendering(Some(&interim), seen + RENDERING_AFTER),
        (true, None)
    );
}

#[test]
fn no_rendering_for_a_drag_s_pending_frame_an_exact_frame_or_no_frame() {
    let sent = Instant::now();
    let later = sent + RENDERING_AFTER * 2;
    for frame in [
        Some(frame(1, true, false)),
        Some(frame(1, false, true)),
        Some(frame(1, false, false)),
        None,
    ] {
        let mut wait = Wait::default();
        wait.sent(1, sent);
        assert_eq!(
            wait.rendering(frame.as_ref(), later),
            (false, None),
            "{frame:?}"
        );
    }
}

#[test]
fn a_setup_pending_frame_waits_as_an_interim_does_at_fit_too() {
    // Lens correction's search running as a job (decision 179): the frame at Fit, no
    // overview, pending until the job's end brings the exact one, the same `through`.
    let sent = Instant::now();
    let mut wait = Wait::default();
    wait.sent(2, sent);
    let pending = Frame {
        setup_pending: true,
        moved: None,
        ..frame(2, false, false)
    };
    let at = sent + Duration::from_millis(400);
    assert_eq!(
        wait.rendering(Some(&pending), at),
        (false, Some(Duration::from_millis(600)))
    );
    let later = sent + RENDERING_AFTER;
    assert_eq!(wait.rendering(Some(&pending), later), (true, None));
    let exact = frame(2, false, false);
    assert_eq!(wait.rendering(Some(&exact), later), (false, None));
}
