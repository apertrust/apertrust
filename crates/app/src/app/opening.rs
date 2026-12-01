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

//! What opens, as the app asks the session for it ([`crate::opening`]): photos alone, a
//! folder as a way in or chosen in Collections' tree, an import's destination, what Open…,
//! a drop or the command line asked for, File › Close, and what Collections and the empty
//! states ask.

use std::path::{Path, PathBuf};

use apertrust_engine::session::{Command, LibraryCommand};
use eframe::egui;

use crate::actions::ActionId;
use crate::format::file_name;
use crate::opening::{
    FolderChange, Opening, Opens, change_folder, close, destination, forget_last, keep_at_exit,
    open_alone, open_destination,
};
use crate::shell::Ask;
use crate::{App, alerts, collections, reveal};

impl App {
    /// Opens the photos at `paths` alone, together, the first active ([`open_alone`]).
    /// Leaving folder mode for them, what was open last keeps the folder and photo active
    /// now where its root is the one open, as the app's end would keep them.
    fn open_alone(&mut self, paths: Vec<PathBuf>) {
        let (reopening, waiting) = (self.reopening.as_ref(), self.remembered.waiting.as_ref());
        keep_at_exit(&mut self.shell.recents, reopening, waiting, &self.mirror);
        self.shell.recents.save();
        let (session, before) = (&self.session, self.shell.zoom.zoomed);
        open_alone(
            paths,
            &mut self.shell.zoom.zoomed,
            &mut self.mirror,
            &mut |command| session.send(command),
        );
        self.shell.fitted_from(before);
    }

    /// Opens what Open…, a drop, Open With or the command line asked for, or asks the alert
    /// that says why nothing opens, naming the path it refused.
    pub(crate) fn carry_out_opening(&mut self, opening: Opening, ctx: &egui::Context) {
        if opening.is_ok() {
            self.send_drafts(ctx);
        }
        match opening {
            Ok(Opens::Photos(paths)) => self.open_alone(paths),
            Ok(Opens::Folder(path)) => self.open_folder(path),
            Err((path, why)) => {
                let request = alerts::refused_request(ctx, &file_name(&path), why);
                let purpose = alerts::Purpose::Refused;
                self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
            }
        }
    }

    /// Opens the destination of an import that ended having landed the copies `landed`
    /// ([`open_destination`]), the fields' drafts sent first; over several subfolders, the
    /// first is chosen once the root has opened ([`destination_opened`]).
    ///
    /// [`destination_opened`]: crate::opening::destination_opened
    pub(crate) fn open_destination(&mut self, landed: &[PathBuf], ctx: &egui::Context) {
        if destination(landed).is_none() {
            return;
        }
        self.send_drafts(ctx);
        let (session, before) = (&self.session, self.shell.zoom.zoomed);
        self.choose_after = open_destination(
            landed,
            self.shell.recents.last(),
            &mut self.remembered,
            &mut self.shell.zoom.zoomed,
            &mut self.mirror,
            &mut |command| session.send(command),
        );
        self.shell.fitted_from(before);
    }

    /// Opens the folder at `path` in the library, its photos going into the Browser, a way
    /// in: it becomes Collections' root and, once open, the first of the recents; Open
    /// Folder…, Open Recent, Collections' recents and Open This Folder, Locate… and a
    /// dropped folder. The photo shown follows it ([`change_folder`]).
    pub(crate) fn open_folder(&mut self, path: PathBuf) {
        self.change_folder(path, FolderChange::WayIn);
    }

    /// Shows the folder at `path`, chosen in Collections' tree, in the Browser. The photo
    /// shown follows it ([`change_folder`]).
    fn choose_folder(&mut self, path: PathBuf) {
        self.change_folder(path, FolderChange::Choose);
    }

    /// The active folder changed to `path` by `change` ([`change_folder`]).
    fn change_folder(&mut self, path: PathBuf, change: FolderChange) {
        let (session, before) = (&self.session, self.shell.zoom.zoomed);
        change_folder(
            path,
            change,
            self.shell.recents.last(),
            &mut self.remembered,
            &mut self.shell.zoom.zoomed,
            &mut self.mirror,
            &mut |command| session.send(command),
        );
        self.shell.fitted_from(before);
    }

    /// File › Close ([`close`]): what was open last is forgotten where it is the folder
    /// closed, and no longer reopens; a photo opened alone leaves it. The photos remembered
    /// this run are forgotten too.
    pub(crate) fn close(&mut self) {
        let session = &self.session;
        let closed = self.mirror.folder.root().map(Path::to_owned);
        close(&mut self.remembered, &mut self.mirror, &mut |command| {
            session.send(command)
        });
        forget_last(&mut self.shell.recents, closed.as_deref());
        self.reopening = None;
    }

    /// What Collections and the empty states asked for: the dialogs are asked after the
    /// frame, a recent opened or a folder in the tree chosen through the session at once,
    /// Collections' header, its Folders' row and the tree's folders open or close them, the
    /// file manager is started, and a missing recent is taken out of the recents or
    /// located.
    pub(crate) fn carry_out(&mut self, actions: Vec<collections::Action>, ctx: &egui::Context) {
        let mut repaint = false;
        for action in actions {
            // An ask comes each frame a folder waits for its listing, and needs no frame.
            repaint |= !matches!(action, collections::Action::Ask(_));
            match action {
                collections::Action::OpenFolder => self.shell.ask(Ask::OpenFolder),
                collections::Action::Import => self.run_actions([ActionId::IMPORT], ctx, &[]),
                collections::Action::OpenFiles => self.shell.ask(Ask::Open),
                // A field's draft goes to its photos before another folder leaves them.
                collections::Action::Open(path) => {
                    self.send_drafts(ctx);
                    self.open_folder(path);
                }
                collections::Action::Choose(path) => {
                    self.send_drafts(ctx);
                    self.choose_folder(path);
                }
                collections::Action::Toggle => self.shell.toggle_collections(false),
                collections::Action::ToggleFolders => self.shell.toggle_collections(true),
                collections::Action::ToggleTree(path) => {
                    let root = self.mirror.folder.root() == Some(path.as_path());
                    self.shell.toggle_tree(&path, root);
                }
                // Asked while the tree is drawn, sent once an open.
                collections::Action::Ask(folder) => {
                    if self.mirror.folder.ask_inside(&folder) {
                        let command = LibraryCommand::Subfolders { folder };
                        self.session.send(Command::Library(command));
                    }
                }
                collections::Action::Retry(folder) => self.mirror.folder.forget_inside(&folder),
                collections::Action::Reveal(path) => reveal::reveal(&reveal::Reveal::Folder(path)),
                collections::Action::ShowInFolder(path) => {
                    reveal::reveal(&reveal::Reveal::File(path))
                }
                collections::Action::Remove(path) => self.shell.forget_recent(&path),
                collections::Action::Locate(path) => self.shell.ask(Ask::Locate(path)),
                // Open Recent's Clear Menu, run as its item runs, on the list as it stands.
                collections::Action::ClearRecents => {
                    self.shell.show_recents(ctx);
                    let state = self.state(ctx);
                    self.shell.run(ActionId::CLEAR_RECENT, &state, ctx, &[]);
                }
            }
        }
        if repaint {
            ctx.request_repaint();
        }
    }
}
