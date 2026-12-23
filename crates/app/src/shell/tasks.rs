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

//! Task windows as the shell opens and follows them (decisions 85, 113 and 114;
//! `docs/gui.md`, Task windows): Import asked for with what it opens with, a task in a
//! window of its own or inside the main window, and what a task asks for as it runs. The
//! windows themselves are [`crate::task`]'s.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use apertrust_engine::session::Places;
use apertrust_ui::components;
use eframe::egui;

use super::Ask;
use crate::settings::{self, Settings};
use crate::{Shell, collections, dialog_host, export, import, jobs, platform, task};

/// Import's state as the shell keeps it (decisions 85, 113 and 114): where its window
/// opens and how it was left, its settings, the card in and what the app does as one
/// comes, the folder `$(FOLDER.OPEN)` names, the photos its imports have landed, and its
/// Folder button's chooser while the disk is asked where it starts.
pub(crate) struct ImportState {
    /// Where Import opens, `import.window` (decision 114), read as it opens.
    pub(crate) opens: components::ImportWindow,
    /// The Import window's tool column's width, `import.column_width`.
    pub(crate) column: f32,
    /// Where the Import window was last left, its size alone, in whole points without the
    /// host's frame, `import.window_size`; none until it has closed once.
    pub(crate) window: settings::WindowPlace,
    /// The Import tool's settings, `import.*`, kept as its window leaves them (decision 85).
    pub(crate) settings: settings::Import,
    /// Those `--conf` gives for this run, by key in full, drawn disabled.
    pub(crate) given: Vec<String>,
    /// The folder the Browser shows as the latest action ran, none for photos opened alone
    /// or nothing open: what Import's `$(FOLDER.OPEN)` expands to (decision 85).
    pub(crate) folder_open: Option<PathBuf>,
    /// The card in with new photos, as the mirror last told it: the dot on Import…, and the
    /// card Import chooses as it opens (decision 85).
    pub(crate) card: Option<import::cards::Card>,
    /// What the app does as a card comes in, `import.card_connected` (decision 85).
    pub(crate) card_connected: import::cards::CardConnected,
    /// The card Import opens by itself for, newly in, by its mount point, chosen in place
    /// of the card marked while Open Import runs Import… for it
    /// ([`App::open_import_for`](crate::App::open_import_for)).
    pub(crate) card_come: Option<PathBuf>,
    /// The photos each import this app started has landed so far, by its command's
    /// number, its own or Try again's, the copies' paths: where it ends with one, its
    /// destination opens (decision 85).
    pub(crate) landed: HashMap<u64, Vec<PathBuf>>,
    /// Where the Import tool's folder chooser starts, as the disk says (`task::Asked::ChooseFolder`).
    pub(crate) chooser: export::folder::Looking,
    /// The open flag of the Import window whose folder chooser is being looked for or asks.
    pub(crate) asker: Option<Rc<Cell<bool>>>,
    /// Whether that chooser is for a place of the person's own, Places' ＋: titled Add a
    /// Place, and taken as it opens.
    pub(crate) place: bool,
}

impl ImportState {
    /// Import as `settings` left it, with no card in and nothing landed.
    pub(crate) fn new(settings: &Settings) -> ImportState {
        ImportState {
            opens: settings.import_opens,
            column: settings.import_column,
            window: settings.import_window,
            settings: settings.import.clone(),
            given: Vec::new(),
            folder_open: None,
            card: None,
            card_connected: settings.card_connected,
            card_come: None,
            landed: HashMap::new(),
            chooser: export::folder::Looking::default(),
            asker: None,
            place: false,
        }
    }

    /// The folder chooser the person asked, once its look has come: Places' ＋'s, or
    /// Folder's. Reads and clears whether ＋ asked it.
    pub(crate) fn pick(&mut self) -> crate::dialogs::Pick {
        crate::dialogs::Pick::ImportFolder {
            place: std::mem::take(&mut self.place),
        }
    }
}

impl Shell {
    /// Asks for the Import window (decisions 85, 86 and 113) with the import settings kept,
    /// its tool's groups as the person left them, the keys `--conf` gives, Source's place
    /// and folder last used and the recent folders for Folder's ⌄, which the app opens
    /// ([`App::open_task`](crate::App::open_task)), choosing the card Open Import opens it for, else the card
    /// marked. It never acts on what is open, one photo and folder mode alike, but
    /// `$(FOLDER.OPEN)` is the folder the Browser shows.
    pub(crate) fn open_import(&mut self) {
        let places = Places {
            open_folder: self.import.folder_open.clone(),
            ..export::places()
        };
        let settings = self.import.settings.settings(places);
        let groups = (self
            .groups
            .get(apertrust_tools::utility::import::ID)
            .cloned())
        .unwrap_or_default();
        let recents = (self.recent_folders().into_iter())
            .map(|recent| import::tool::Recent {
                path: recent.path.to_owned(),
                failed: match recent.missing {
                    Some(collections::Missing::Failed(why)) => Some(why.to_owned()),
                    _ => None,
                },
                gone: recent.missing == Some(collections::Missing::Gone),
            })
            .collect();
        let marked = self
            .import
            .card
            .as_ref()
            .map(|card| card.mount_point.as_path());
        let card = self.import.card_come.as_deref().or(marked);
        let kept = &self.import.settings;
        let listed = import::source::Listed {
            own: kept.places.iter().map(PathBuf::from).collect(),
            pictures: kept.show_pictures,
            home: kept.show_home,
            volumes: kept.show_mounted,
        };
        let tool = import::tool::Tool::new(settings)
            .groups(groups)
            .given(self.import.given.iter().cloned())
            .source(&kept.place, &kept.folder)
            .listed(listed)
            .card(card)
            .recents(recents);
        let sheet = import::ImportSheet::with(None, tool);
        self.ask(Ask::Task(Box::new(sheet)));
    }

    /// The task window for `content` (decision 113), sending through `send`: drawn with the
    /// settings as it opens, its column on the Tools panel's side at its kept width, opening
    /// at the size it was left at, else at its share of the main window, `ctx`'s, held to
    /// the monitor and its least ([`task::opening_size`]). winit gives no work area, so the
    /// monitor's size stands in for it.
    pub(crate) fn task_window(
        &self,
        content: Box<dyn task::Content>,
        send: task::Sender,
        ctx: &egui::Context,
    ) -> task::TaskWindow {
        let place = self.task_place();
        let main = ctx.content_rect().size();
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        let strip = if platform::dialog_host::draws_frame(ctx.os()) {
            dialog_host::FRAME
        } else {
            0.0
        };
        let kept = self.import.window.size.map(egui::Vec2::from);
        let size = task::opening_size(main, monitor, kept, content.least(), strip);
        task::TaskWindow::new(content, send, self.to_settings(ctx), place, size)
    }

    /// Where a task's column is, in either form: on the Tools panel's side at its kept
    /// width, its footer's buttons in this desktop's order.
    fn task_place(&self) -> task::Place {
        task::Place {
            column: self.import.column,
            at_start: self.panel_position.at_start(),
            order: self.button_order,
        }
    }

    /// Opens `content` inside the main window, `ctx`'s (decision 114), sending through
    /// `send`, drawn with the settings as it opens, `still` where the system asks for
    /// reduced motion. Returns its open flag.
    pub(crate) fn open_inside(
        &mut self,
        content: Box<dyn task::Content>,
        send: task::Sender,
        still: bool,
        ctx: &egui::Context,
    ) -> std::rc::Rc<std::cell::Cell<bool>> {
        let (place, settings) = (self.task_place(), self.to_settings(ctx));
        let inside = task::Inside::new(content, send, settings, place, still, ctx);
        let open = inside.open();
        self.inside = Some(inside);
        // Asked after the frame drew, it is drawn from the next.
        ctx.request_repaint();
        open
    }

    /// Closes the task inside the main window, if one is, sending what it sends as it goes
    /// and giving the focus back to what opened it. Returns whether one was open.
    pub(crate) fn close_inside(&mut self, ctx: &egui::Context) -> bool {
        let Some(inside) = self.inside.take() else {
            return false;
        };
        inside.close(ctx);
        true
    }

    /// Draws the task inside the main window, if one is, over the window below the
    /// Toolbar, `below` ([`task::below`]; decision 114), doing what it asked as it asks, the
    /// job it started noted in this frame, and closing it as it asks.
    pub(crate) fn show_inside(
        &mut self,
        ctx: &egui::Context,
        below: egui::Rect,
        jobs: &mut jobs::Mirror,
    ) {
        let Some(inside) = self.inside.as_mut() else {
            return;
        };
        let id = inside.id();
        let (asked, closed) = inside.show(ctx, below);
        for asked in asked {
            self.task_asked(id, asked, jobs);
        }
        if closed {
            self.close_inside(ctx);
        }
    }

    /// Notes the job a task window started, by its command's number (decision 85): quitting
    /// waits for it, its jobs window opens as it is added, and the photos it lands are kept
    /// for its destination to open as it ends.
    pub(crate) fn note_started(&mut self, number: u64, jobs: &mut jobs::Mirror) {
        self.import.landed.insert(number, Vec::new());
        jobs.starting(number);
    }

    /// Does what a task window asked (decision 113), `task` its id: writes its settings at
    /// once with no history step, keeps its tool's groups open or closed and its column's
    /// width, notes a job it started, and asks for the folder chooser on its window, which
    /// opens a later frame, once the disk has said what of its start is there; keeps the
    /// size its window was left at in whole points, as the schema has it.
    pub(crate) fn task_asked(
        &mut self,
        task: &'static str,
        asked: task::Asked,
        jobs: &mut jobs::Mirror,
    ) {
        match asked {
            task::Asked::Settings(settings) => {
                for (key, value) in &settings {
                    self.import.settings.set(key, value);
                }
            }
            task::Asked::Groups(groups) => {
                let kept = self.groups.entry(task.to_owned()).or_default();
                for (group, open) in groups {
                    kept.insert(group.to_owned(), open);
                }
            }
            task::Asked::Column(width) => self.import.column = width,
            task::Asked::Started(number) => self.note_started(number, jobs),
            task::Asked::ChooseFolder(start) => self.ask_import_folder(start, false),
            task::Asked::AddPlace(start) => self.ask_import_folder(start, true),
            task::Asked::Sized(size) => {
                self.import.window.size = Some([size.x.round(), size.y.round()]);
            }
            task::Asked::Help(topic) => self.ask(Ask::Help(Some(topic))),
        }
    }

    /// The Import tool's folder chooser, starting at `start` where given: for Folder, or
    /// for a place of the person's own where `place`.
    fn ask_import_folder(&mut self, start: Option<PathBuf>, place: bool) {
        self.import.place = place;
        let start = start.as_deref().map(Path::display);
        let start = start.map(|s| s.to_string()).unwrap_or_default();
        self.ask(Ask::ImportFolder(start));
    }
}
