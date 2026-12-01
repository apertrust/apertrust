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

//! What second starts hand the running app (decision 89; [`crate::instance`]): their paths
//! joined with the command line's and opened once due, the window brought forward for each,
//! and a refused start's alert raised in turn.

use std::time::Instant;

use eframe::egui;

use crate::launch::{keep_forward, raise_in_turn};
use crate::{App, alerts, dialog_host, instance};

impl App {
    /// Takes what second starts handed over (decision 89): once the window has drawn a
    /// frame, each brings it forward with its token, through `window` where winit's own
    /// request cannot, a refused one's alert raised in it, in turn, each once the one
    /// before has gone; before, their paths join the command line's, the alerts wait and
    /// the latest token is kept, to bring the window forward as it shows. Opens the paths [`instance::Join`] has joined once they are due.
    pub(crate) fn take_hand_offs(
        &mut self,
        ctx: &egui::Context,
        window: Option<&egui_winit::winit::window::Window>,
    ) {
        if !self.join.shown() && ctx.cumulative_frame_nr() > 0 {
            self.join.show();
        }
        let shown = self.join.shown();
        let arrivals = self.hand_offs.as_ref().map(instance::Inbox::take);
        for arrival in arrivals.unwrap_or_default() {
            match arrival {
                instance::Arrival::Open { paths, at, token } => {
                    self.join.arrive(paths, at);
                    if shown {
                        self.come_forward(ctx, window, &token);
                    } else {
                        keep_forward(&mut self.forward, token);
                    }
                }
                instance::Arrival::Refused { flags, token } => {
                    self.refusals.push_back((flags, token));
                }
            }
        }
        if shown && let Some(token) = self.forward.take() {
            self.come_forward(ctx, window, &token);
        }
        if shown {
            let mut waiting = std::mem::take(&mut self.refusals);
            raise_in_turn(&mut waiting, |(flags, token)| {
                if self.alerts.pending().is_some() {
                    return dialog_host::Ask::Busy;
                }
                self.come_forward(ctx, window, token);
                let request = alerts::running_request(ctx, &instance::flags_line(flags));
                let purpose = alerts::Purpose::Running;
                self.alerts.ask(&mut self.dialogs, purpose, &request, ctx)
            });
            self.refusals = waiting;
        }
        let now = Instant::now();
        // One open at a time: a look started over another under way replaces it.
        if !self.opened.looking()
            && let Some(paths) = self.join.take(now)
        {
            self.opened.look_given(paths, ctx);
        }
        match self.join.wait(now) {
            // The look under way asks for the frame that takes the next once it is done.
            Some(_) if self.opened.looking() => {}
            Some(wait) => ctx.request_repaint_after(wait),
            // The first frame drawn, for the paths and alerts waiting on it; once shown, an
            // alert waits for the answer to the one up, which brings a frame of its own.
            None if !shown && (self.join.pending() || !self.refusals.is_empty()) => {
                ctx.request_repaint();
            }
            None => {}
        }
    }

    /// Brings the window forward for a second start: shown and unminimised, then focused,
    /// which on the Mac activates the app and on Windows uses the right the second start
    /// handed over; on Wayland through `token`, the second start's activation token, which
    /// winit cannot use for a window it has made. X11's comes with the hand-off too, winit's
    /// own request going without it.
    fn come_forward(
        &mut self,
        ctx: &egui::Context,
        window: Option<&egui_winit::winit::window::Window>,
        token: &instance::Token,
    ) {
        self.reveal(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        #[cfg(target_os = "linux")]
        if let (Some(window), Some(token)) = (window, token.wayland.as_deref())
            && let Err(e) = apertrust_display::instance::activate_with_token(window, token)
        {
            tracing::warn!(target: "control", "the window not activated with the second start's token: {e}");
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (window, token);
    }
}
