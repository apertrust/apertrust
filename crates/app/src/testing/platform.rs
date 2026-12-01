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

//! Stand-ins for the platform: the open dialog with the person answering it, and the
//! window's gestures, for the tests of every module that opens a dialog or moves the
//! window.

use std::path::{Path, PathBuf};

use apertrust_display::DoubleClick;
use eframe::egui;

use crate::dialogs;
use crate::window::WindowControl;

/// A stand-in for the open dialog and the person answering it: `answer` is what they
/// will choose, raws or a folder, or None to cancel, and None while they have not
/// answered yet; `asked` holds the folder of every dialog asked for, a second over the
/// first too.
#[derive(Default)]
pub(crate) struct Person {
    pub(crate) asking: bool,
    pub(crate) answer: Option<Option<Vec<PathBuf>>>,
    pub(crate) asked: Vec<Option<PathBuf>>,
    /// What each dialog asked for, a raw or a folder.
    pub(crate) picks: Vec<dialogs::Pick>,
    pick: Option<dialogs::Pick>,
}

impl dialogs::OpenDialog for Person {
    fn asking(&self) -> bool {
        self.asking
    }

    fn ask(&mut self, pick: dialogs::Pick, folder: Option<&Path>) {
        self.asking = true;
        self.pick = Some(pick.clone());
        self.picks.push(pick);
        self.asked.push(folder.map(Path::to_owned));
    }

    fn chosen(&mut self) -> Option<dialogs::Chosen> {
        if !self.asking {
            return None;
        }
        let answer = self.answer.take()?;
        self.asking = false;
        let pick = self.pick.take()?;
        answer.map(|paths| dialogs::Chosen { pick, paths })
    }
}

/// A stand-in for the window's platform: its double-click setting, and whether it
/// moves and zooms the window itself (`native`), else egui's `StartDrag` and
/// `Maximized` do; `drags` and `zooms` count what was asked of it, and `menus` holds
/// where the window's menu was asked for.
pub(crate) struct Stub {
    pub(crate) double_click: DoubleClick,
    pub(crate) native: bool,
    pub(crate) drags: usize,
    pub(crate) zooms: usize,
    pub(crate) menus: Vec<egui::Pos2>,
}

impl WindowControl for Stub {
    fn double_click(&self) -> DoubleClick {
        self.double_click
    }

    fn zoom(&mut self) -> bool {
        self.zooms += 1;
        self.native
    }

    fn drag(&mut self) -> bool {
        self.drags += 1;
        self.native
    }

    fn menu(&mut self, at: egui::Pos2) {
        self.menus.push(at);
    }
}
