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
//!   (`android_logic::touch`): one more frame, the window still there, in which egui sees
//!   the press released, so the change completes, one history step, and the session saves it. The
//!   app then waits, at most [`SAVE_WAIT`] and with the submit gate let go, so the engine
//!   can render the change, for the session to report it saved ([`Pausing::wait_saved`]),
//!   the signal Quit waits for, since Android may end the process once `Suspended`
//!   returns.
//! - **What the app keeps,** its settings and `state.toml`, is written, as the desktop
//!   writes it on exit, since Android may end a process in the background with no exit,
//!   through the same `App::write_kept`, which waits for its writers.
//! - **Memory:** the session frees what the engine can render again,
//!   `Command::FreeMemory`; the frame shown stays, drawn again with no render as the app
//!   comes back. It is sent on winit's memory warning too, android-activity's `LowMemory`,
//!   which GameActivity gives for each `onTrimMemory`, best effort: Android 14 and later
//!   call it only once the app has left the screen.
//!
//! The surface comes and goes with the window, eframe dropping it and making a new one on
//! `Resumed`; the engine's device, session and buffers are the app's, which live on.
//!
//! eframe owns the app and gives the event loop no way to it, and runs no frame once the
//! window has gone, so the app is shared ([`Pausing::share`]): eframe runs its frames
//! through [`Shared`], and the event loop's handler, `launch::Gated`, reaches it, through
//! `platform::Lifecycle`, by [`Pausing::pause`], [`Pausing::wait_saved`] and
//! [`Pausing::low_memory`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use apertrust_engine::session::Command;
use eframe::egui;
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::event::WindowEvent;
use egui_winit::winit::event_loop::ActiveEventLoop;
use egui_winit::winit::window::WindowId;

use crate::App;
use crate::platform::android_logic::{self, SAVE_WAIT, SaveWait};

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
    /// ended in one more frame of eframe's `app`, what the app keeps written, its writers
    /// going on, and the session's memory freed. Called from the event loop's handler before
    /// eframe drops the window, never inside one of eframe's calls into the app.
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
        let mut kept = running.app.borrow_mut();
        kept.write_kept(false);
        tracing::debug!(target: "control", "pausing: the session frees memory");
        kept.session.send(Command::FreeMemory);
    }

    /// After [`Self::pause`], without the submit gate, which the engine takes to render the
    /// change the pause completed before it saves it: waits, at most [`SAVE_WAIT`], until
    /// the session reports every change the app sent saved, the signal Quit waits for
    /// (`Saving::writing`), so Android ending the process once `Suspended` returns loses no
    /// edit. A write that failed is told apart from one saved by the mirror's failure, as
    /// Quit's alert tells it, and logged with its reason, as is a wait that runs out.
    pub(crate) fn wait_saved(&self) {
        let Some(running) = self.running() else {
            return;
        };
        let started = Instant::now();
        let ended = android_logic::wait_for_save(SAVE_WAIT, || {
            let mut app = running.app.borrow_mut();
            app.drain(&running.ctx);
            let saving = &app.mirror.saving;
            (saving.writing(), saving.failed().map(str::to_owned))
        });
        let waited = started.elapsed().as_secs_f64() * 1e3;
        match ended {
            SaveWait::Saved => {
                tracing::debug!(target: "control", "pausing: the edit saved after {waited:.0} ms");
            }
            SaveWait::Failed(why) => {
                tracing::warn!(target: "control", "pausing: the edit not saved: {why}");
            }
            SaveWait::Unconfirmed => {
                tracing::warn!(target: "control", "pausing: the edit not reported saved after {waited:.0} ms; going on");
            }
        }
    }

    /// As Android says memory runs low: the session's memory freed.
    pub(crate) fn low_memory(&self) {
        if let Some(running) = self.running() {
            tracing::debug!(target: "control", "memory low: the session frees memory");
            running.app.borrow().session.send(Command::FreeMemory);
        }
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
        android_logic::touch::end_cancelled(ctx, raw_input, self.0.release.take());
        self.0.app.borrow_mut().raw_input_hook(ctx, raw_input);
    }

    fn on_exit(&mut self) {
        self.0.app.borrow_mut().on_exit();
    }
}
