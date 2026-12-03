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

//! The app as it leaves the screen on Android (decision 122, steps 2 and 4).
//!
//! winit 0.30 drops android-activity's `Pause` and `Stop`, so the app acts when winit
//! reports `Suspended`, android-activity's `TerminateWindow`: Android takes the window away
//! as the activity stops. Android waits for the event loop to handle it, so the session and
//! the writers have what changed before the system goes on. Then, in order:
//!
//! - **A gesture under way** ends as a cancelled touch, as a lifted finger would end it
//!   (`touch`): one more frame, the window still there, in which egui sees the press
//!   released, so the change completes, one history step, and the session saves it.
//! - **What the app keeps,** its settings and `state.toml`, is written, as the desktop
//!   writes it on exit, since Android may end a process in the background with no exit,
//!   through the same `App::write_kept`, which waits for its writers.
//!
//! eframe owns the app and gives the event loop no way to it, and runs no frame once the
//! window has gone, so the app is shared ([`Pausing::share`]): eframe runs its frames
//! through [`Shared`], and the event loop's handler, `launch::Gated`, reaches it through
//! [`Pausing::pause`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use eframe::egui;
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::event::WindowEvent;
use egui_winit::winit::event_loop::ActiveEventLoop;
use egui_winit::winit::window::WindowId;

use crate::App;

/// The app, once eframe has made it, for the event loop's handler to reach when winit
/// reports `Suspended`. Both live on the event loop's thread.
#[derive(Clone, Default)]
pub(crate) struct Pausing(Rc<RefCell<Option<Rc<Running>>>>);

/// The app as eframe runs it, and what the pause asks of its next frame.
struct Running {
    app: RefCell<App>,
    ctx: egui::Context,
    /// Whether the next frame releases the press egui holds: the pause's.
    release: Cell<bool>,
}

impl Pausing {
    /// `app`, on the main window's context `ctx`, as eframe runs it, shared with this.
    pub(crate) fn share(&self, app: App, ctx: &egui::Context) -> Box<dyn eframe::App> {
        let running = Rc::new(Running {
            app: RefCell::new(app),
            ctx: ctx.clone(),
            release: Cell::new(false),
        });
        *self.0.borrow_mut() = Some(Rc::clone(&running));
        Box::new(Shared(running))
    }

    /// When winit reports `Suspended`, as the app leaves the screen: a gesture under way
    /// ended in one more frame of eframe's `app`, and what the app keeps written, its writers
    /// going on. Called from the event loop's handler before eframe drops the window, never
    /// inside one of eframe's calls into the app.
    pub(crate) fn pause(
        &self,
        app: &mut eframe::EframeWinitApplication<'_>,
        event_loop: &ActiveEventLoop,
    ) {
        let Some(running) = self.running() else {
            return;
        };
        if running.ctx.input(|i| i.pointer.any_down()) {
            tracing::debug!(target: "control", "pausing: the gesture under way ends");
            running.release.set(true);
            // Android's one window.
            app.window_event(event_loop, WindowId::dummy(), WindowEvent::RedrawRequested);
        }
        running.app.borrow_mut().write_kept(false);
    }

    /// The app, once eframe has made it.
    fn running(&self) -> Option<Rc<Running>> {
        self.0.borrow().clone()
    }
}

/// The app as eframe runs it: each of the methods `App` implements, handed on. One `App`
/// implements anew is handed on here too.
struct Shared(Rc<Running>);

impl eframe::App for Shared {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.0.app.borrow_mut().ui(ui, frame);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.0.app.borrow_mut().logic(ctx, frame);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // A touch Android cancelled, or the pause, ends a gesture under way as a release.
        super::touch::end_cancelled(ctx, raw_input, self.0.release.take());
        self.0.app.borrow_mut().raw_input_hook(ctx, raw_input);
    }

    fn on_exit(&mut self) {
        self.0.app.borrow_mut().on_exit();
    }
}
