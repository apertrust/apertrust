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

//! Stand-ins for the platform (decision 120): the open dialog with the person answering
//! it, the window's gestures and hit testing, and the files the system asks the app to
//! open, and the system's pointer, for the tests of every module that opens a dialog or
//! moves the window, and the app's own ([`Standing`]).

use std::cell::{RefCell, RefMut};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use apertrust_display::pointer::SystemPointer;
use apertrust_display::{CaptionEvent, DoubleClick, HitMap};
use eframe::egui;

use crate::dialog_host::Parent;
use crate::dialogs;
use crate::platform::Platform;
use crate::pointers::Sharp;
use crate::testing::lost::Recording;
use crate::window::{TitleBar, WindowControl, run_title_bar};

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
/// where the window's menu was asked for; `screen` is the screen it is on, in physical
/// pixels, none unless the test gives one.
pub(crate) struct Stub {
    pub(crate) double_click: DoubleClick,
    pub(crate) native: bool,
    pub(crate) drags: usize,
    pub(crate) zooms: usize,
    pub(crate) menus: Vec<egui::Pos2>,
    pub(crate) screen: Option<egui::Rect>,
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

impl Default for Stub {
    /// A window whose double-click zooms it, through egui.
    fn default() -> Stub {
        Stub {
            double_click: DoubleClick::Zoom,
            native: false,
            drags: 0,
            zooms: 0,
            menus: Vec::new(),
            screen: None,
        }
    }
}

/// The app's platform in a test: the person answering the open dialog, the window's
/// stand-in, the files the system asks the app to open, in turn, and the URLs opened in
/// the system's browser, recorded and never opened; the last hit map published, recorded, and
/// the maximise button's events the test queues, the system asking the map only where the
/// test says (`hit_testing`); the system's pointer the one the test gives, 24 logical pixels
/// with no colours read until it gives one, each read counted, and what the Mac's route
/// did with the frame's pointer, recorded; the Dock icon is never
/// clicked, and the system never asks for less motion, whatever the machine running the
/// test does. A clone is a handle on the same, the test's beside the app's.
#[derive(Clone, Default)]
pub(crate) struct Standing(Rc<RefCell<Stand>>);

#[derive(Default)]
struct Stand {
    person: Person,
    window: Stub,
    opened: VecDeque<Vec<PathBuf>>,
    urls: Vec<String>,
    hit_map: Option<HitMap>,
    hit_testing: bool,
    caption_events: Vec<CaptionEvent>,
    pointer: Option<SystemPointer>,
    pointer_reads: Vec<f32>,
    sharp: Vec<Sharp>,
    ends: Recording,
}

impl Standing {
    /// What the app asked of the world as it ended for a lost graphics device: the system's
    /// alert, and the process's end.
    pub(crate) fn ends(&self) -> Recording {
        self.0.borrow().ends.clone()
    }

    /// The person answering the open dialog.
    pub(crate) fn person(&self) -> RefMut<'_, Person> {
        RefMut::map(self.0.borrow_mut(), |stand| &mut stand.person)
    }

    /// The window, as the title bar's gestures find it.
    pub(crate) fn window(&self) -> RefMut<'_, Stub> {
        RefMut::map(self.0.borrow_mut(), |stand| &mut stand.window)
    }

    /// The system asks the app to open `files`, as Finder does.
    pub(crate) fn open_files(&self, files: Vec<PathBuf>) {
        self.0.borrow_mut().opened.push_back(files);
    }

    /// The URLs the app opened in the system's browser, in turn.
    pub(crate) fn urls(&self) -> Vec<String> {
        self.0.borrow().urls.clone()
    }

    /// The hit map the app published last, if any.
    pub(crate) fn hit_map(&self) -> Option<HitMap> {
        self.0.borrow().hit_map.clone()
    }

    /// Makes the system ask the app's hit map, or not, as Windows does once the app's hit
    /// testing is installed.
    pub(crate) fn set_hit_testing(&self, on: bool) {
        self.0.borrow_mut().hit_testing = on;
    }

    /// The system sends `events` to the maximise button and the caption.
    pub(crate) fn caption(&self, events: impl IntoIterator<Item = CaptionEvent>) {
        self.0.borrow_mut().caption_events.extend(events);
    }

    /// Makes `pointer` the system's from the next read on.
    pub(crate) fn set_pointer(&self, pointer: SystemPointer) {
        self.0.borrow_mut().pointer = Some(pointer);
    }

    /// The scale of each read of the system's pointer, in turn.
    pub(crate) fn pointer_reads(&self) -> Vec<f32> {
        self.0.borrow().pointer_reads.clone()
    }

    /// What the Mac's route did with each frame's pointer since the last look, in turn.
    pub(crate) fn take_sharp(&self) -> Vec<Sharp> {
        std::mem::take(&mut self.0.borrow_mut().sharp)
    }
}

impl Platform for Standing {
    fn asking(&self) -> bool {
        dialogs::OpenDialog::asking(&self.0.borrow().person)
    }

    fn open(
        &mut self,
        asked: Option<dialogs::Pick>,
        folder: &mut dyn FnMut() -> Option<PathBuf>,
        _: &dyn Parent,
        _: &egui::Context,
    ) -> Option<dialogs::Chosen> {
        dialogs::open(&mut *self.person(), asked, folder)
    }

    fn title_bar(&mut self, gesture: TitleBar, ctx: &egui::Context, _: &eframe::Frame) -> bool {
        run_title_bar(gesture, ctx, &mut *self.window());
        false
    }

    fn screen(&self, _: &eframe::Frame) -> Option<egui::Rect> {
        self.0.borrow().window.screen
    }

    fn opened_files(&mut self) -> Option<Vec<PathBuf>> {
        self.0.borrow_mut().opened.pop_front()
    }

    fn reopened(&mut self) -> bool {
        false
    }

    fn motion(&self) -> fn() -> bool {
        || false
    }

    fn open_url(&mut self, url: &str, _: &egui::Context) {
        self.0.borrow_mut().urls.push(url.to_owned());
    }

    fn hit_map(&mut self, map: HitMap) {
        self.0.borrow_mut().hit_map = Some(map);
    }

    fn hit_testing(&self) -> bool {
        self.0.borrow().hit_testing
    }

    fn caption_events(&mut self) -> Vec<CaptionEvent> {
        std::mem::take(&mut self.0.borrow_mut().caption_events)
    }

    fn system_pointer(&mut self, _: &eframe::Frame, scale: f32) -> SystemPointer {
        let mut stand = self.0.borrow_mut();
        stand.pointer_reads.push(scale);
        stand.pointer.clone().unwrap_or(SystemPointer {
            size: 24.0 * scale,
            source: "default",
            colours: None,
            shadow: None,
            reproducible: true,
            pending: false,
        })
    }
    fn sharp_pointer(&mut self, _: &eframe::Frame, sharp: &Sharp) {
        self.0.borrow_mut().sharp.push(sharp.clone());
    }
}
