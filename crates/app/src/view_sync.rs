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

//! The view's sync (decision 99; `docs/gui.md`, The zoom's centre): what the app has told
//! the session of the photo area's size and of the view, each sent once settled or
//! changed, and the zoom's retained centre kept in step with the session's.

use std::time::Instant;

use apertrust_engine::session::Command;

use crate::mirror::Mirror;
use crate::window::Bounds;
use crate::{SendCommand, Shell};

/// What the app has told the session of the photo area's size and of the view (decision
/// 99), so each goes once settled or changed, and the zoom's retained centre takes the
/// session's where it carries it (`docs/gui.md`, The zoom's centre).
#[derive(Debug)]
pub(crate) struct ViewSync {
    /// The photo area's size for the engine, sent once the window has settled.
    pub(crate) bounds: Bounds,
    /// The view last sent; None after the session refused one, after a `Resize`, and where
    /// the extent of the photo whose values place it changed, so the next is sent whatever
    /// it is.
    pub(crate) sent: Option<apertrust_engine::view::View>,
    /// The number of that view's command and when it was sent, until the session tells a
    /// view through it, for Rendering… a second after (`docs/gui.md`, While the view
    /// renders).
    pub(crate) pending: Option<(u64, Instant, apertrust_engine::view::View)>,
    /// The number of the last view's command, which a refusal of an earlier one, overtaken,
    /// leaves the zoom alone for.
    pub(crate) number: u64,
    /// That view, or the one taken from the session since ([`Shell::follow_photo`]): the
    /// view the session holds while the zoom is still it.
    asked: apertrust_engine::view::View,
    /// The extent of the photo whose values place it at the last frame, none with none:
    /// another photo's or a turn's, each of which the session may have clamped the view
    /// for, so the view goes again once that photo is live.
    extent: Option<[u32; 2]>,
}

impl Default for ViewSync {
    /// Nothing sent but the view the session starts at, Fit.
    fn default() -> ViewSync {
        ViewSync {
            bounds: Bounds::default(),
            sent: Some(apertrust_engine::view::View::default()),
            pending: None,
            number: 0,
            asked: apertrust_engine::view::View::default(),
            extent: None,
        }
    }
}

impl ViewSync {
    /// The frame's start, before anything zooms: the photo area's `size`, `resized` this
    /// frame, sent once settled ([`Bounds`]), and the zoom kept in step with what the
    /// session reports ([`Shell::follow_photo`]).
    pub(crate) fn start(
        &mut self,
        shell: &mut Shell,
        mirror: &Mirror,
        size: (u32, u32),
        resized: bool,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        let sent = self.bounds.update(size, resized, now);
        if let Some((width, height)) = sent {
            send(Command::Resize { width, height });
            // The view again after it, so the session clamps its centre in the new room.
            self.sent = None;
        }
        if shell.follow_photo(mirror, (self.number, self.asked), self.bounds.sent) {
            self.asked = shell.zoom.zoomed.view();
            if self.sent.is_some() {
                self.sent = Some(self.asked);
            }
        }
    }

    /// The frame's end, once the person's moves are in, the photo whose values place it
    /// `extent` pixels: `view` is sent where `sends` and the session may hold another, and,
    /// live or not, wherever it is not the view the session was asked for or told, as a
    /// pan in the frame a click leaves the photo, which the session then carries, its clamp
    /// to an opening photo provisional. The session takes the last of a batch.
    pub(crate) fn end(
        &mut self,
        view: apertrust_engine::view::View,
        extent: Option<[u32; 2]>,
        sends: bool,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        if extent != self.extent {
            self.extent = extent;
            self.sent = None;
        }
        if (sends && self.sent != Some(view)) || view != self.asked {
            self.send(view, now, send);
        }
    }

    /// `view` sent where it is not the view the session was asked for or told: a move the
    /// person made since the last was sent, before the next command, which may turn the
    /// photo or leave it, so the session maps it through the turn or carries it.
    pub(crate) fn flush(
        &mut self,
        view: apertrust_engine::view::View,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        if view != self.asked {
            self.send(view, now, send);
        }
    }

    fn send(
        &mut self,
        view: apertrust_engine::view::View,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        let number = send(Command::View(view));
        self.sent = Some(view);
        self.asked = view;
        self.number = number;
        self.pending = Some((number, now, view));
    }
}
