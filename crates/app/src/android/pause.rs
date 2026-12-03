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

//! What the app keeps, written as it leaves the screen on Android (decision 122, step 2):
//! Android may end a process in the background with no exit, so the settings and
//! `state.toml` the desktop writes on exit are written then, through the same
//! `App::write_kept`.
//!
//! winit 0.30 drops android-activity's `Pause`, so the app writes when winit reports
//! `Suspended`, android-activity's `TerminateWindow`: Android takes the window away as the
//! activity stops. Android waits for the event loop to handle it, and the app waits for its
//! writers, so what changed is written before the system goes on.
//!
//! eframe owns the app and gives the event loop no way to it, and runs no frame once the
//! window has gone, so the app is shared ([`Pausing::share`]): eframe runs its frames
//! through [`Shared`], and the event loop's handler, `launch::Gated`, writes through
//! [`Pausing::pause`].

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui;

use crate::App;

/// The app, once eframe has made it, for the event loop's handler to write what it keeps
/// when winit reports `Suspended`. Both live on the event loop's thread.
#[derive(Clone, Default)]
pub(crate) struct Pausing(Rc<RefCell<Option<Rc<RefCell<App>>>>>);

impl Pausing {
    /// `app` as eframe runs it, shared with this.
    pub(crate) fn share(&self, app: App) -> Box<dyn eframe::App> {
        let app = Rc::new(RefCell::new(app));
        *self.0.borrow_mut() = Some(Rc::clone(&app));
        Box::new(Shared(app))
    }

    /// When winit reports `Suspended`, as the app leaves the screen: writes what it keeps,
    /// its writers going on. Called from the event loop's handler, never inside one of
    /// eframe's calls into the app.
    pub(crate) fn pause(&self) {
        if let Some(app) = self.0.borrow().as_ref() {
            app.borrow_mut().write_kept(false);
        }
    }
}

/// The app as eframe runs it: each of the methods `App` implements, handed on. One `App`
/// implements anew is handed on here too.
struct Shared(Rc<RefCell<App>>);

impl eframe::App for Shared {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.0.borrow_mut().ui(ui, frame);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.0.borrow_mut().logic(ctx, frame);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.0.borrow_mut().raw_input_hook(ctx, raw_input);
    }

    fn on_exit(&mut self) {
        self.0.borrow_mut().on_exit();
    }
}
