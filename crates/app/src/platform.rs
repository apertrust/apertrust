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

//! The platform as the app's frame reaches it (decision 120): the open dialog, the
//! window's gestures on its title bar, the files the system asks the app to open with
//! the Dock icon's click, the system's preference for less motion, and the system's
//! browser, which Help opens the Apertrust Guide in (decision 97). [`Desktop`] is
//! the platform's own, made by `App::new`; the tests' stand-in is
//! `testing::platform::Standing`. Everything else that takes eframe's frame (the colour
//! tag, the window's buttons and shadow, the surface, the start window's reshape) does
//! nothing without a window, as the tests' frame has none.

use std::path::PathBuf;

use eframe::egui;

use crate::dialog_host::Parent;
use crate::dialogs;
use crate::window::{System, TitleBar, run_title_bar};

/// What the app's frame asks of its platform.
pub(crate) trait Platform {
    /// Whether the open dialog is asking, between its ask and the person's answer.
    fn asking(&self) -> bool;

    /// Asks the open dialog for `asked`, over `parent`, starting in `folder()`, unless it
    /// is asking already, and returns what the person chose once they have
    /// ([`dialogs::open`]).
    fn open(
        &mut self,
        asked: Option<dialogs::Pick>,
        folder: &mut dyn FnMut() -> Option<PathBuf>,
        parent: &dyn Parent,
        ctx: &egui::Context,
    ) -> Option<dialogs::Chosen>;

    /// Does what `gesture` on the title bar asks of `frame`'s window ([`run_title_bar`]),
    /// and returns whether a move went to the system, which may keep its release from egui.
    fn title_bar(&mut self, gesture: TitleBar, ctx: &egui::Context, frame: &eframe::Frame) -> bool;

    /// The files the system asked the app to open since the last look, Finder's.
    fn opened_files(&mut self) -> Option<Vec<PathBuf>>;

    /// Whether the Dock icon was clicked since the last look.
    fn reopened(&mut self) -> bool;

    /// Whether the system asks apps to reduce motion, read as an animation begins.
    fn reduce_motion(&self) -> bool {
        (self.motion())()
    }

    /// How the system's preference for less motion is read ([`Platform::reduce_motion`]),
    /// for the shell, which holds no platform, to read as the Toolbar's customise mode
    /// begins.
    fn motion(&self) -> fn() -> bool;

    /// Opens `url` in the system's browser, as Help opens the Apertrust Guide.
    fn open_url(&mut self, url: &str, ctx: &egui::Context);
}

/// The platform the app runs on: rfd's open dialog ([`dialogs::Native`]), the window's
/// own moves and zoom ([`System`]), and `apertrust-display`'s opens and preference for
/// less motion.
#[derive(Default)]
pub(crate) struct Desktop {
    /// The open dialog's answer on its way, while it asks.
    asking: Option<dialogs::Asking>,
}

impl Platform for Desktop {
    fn asking(&self) -> bool {
        self.asking.is_some()
    }

    fn open(
        &mut self,
        asked: Option<dialogs::Pick>,
        folder: &mut dyn FnMut() -> Option<PathBuf>,
        parent: &dyn Parent,
        ctx: &egui::Context,
    ) -> Option<dialogs::Chosen> {
        let mut dialog = dialogs::Native {
            window: parent,
            ctx,
            asking: &mut self.asking,
        };
        dialogs::open(&mut dialog, asked, folder)
    }

    fn title_bar(&mut self, gesture: TitleBar, ctx: &egui::Context, frame: &eframe::Frame) -> bool {
        let mut system = System {
            frame,
            handed_off: false,
        };
        run_title_bar(gesture, ctx, &mut system);
        system.handed_off
    }

    fn opened_files(&mut self) -> Option<Vec<PathBuf>> {
        apertrust_display::take_opened_files()
    }

    fn reopened(&mut self) -> bool {
        apertrust_display::take_reopened()
    }

    fn motion(&self) -> fn() -> bool {
        apertrust_display::reduce_motion
    }

    /// Through egui's `open_url`, which eframe hands to the system's browser at the end of
    /// the frame.
    fn open_url(&mut self, url: &str, ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
}
