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

//! Customise Workspace's Import Workspace… and Export Workspace… as the app carries them
//! out (decision 96; `docs/gui.md`, Customise Workspace; [`crate::workspaces::share`]): the
//! file the system's dialog chose, read or written on a thread of its own, so a slow disk
//! never holds a frame.
//!
//! - **Import** reads the file, at most [`LARGEST`] bytes, then takes it in as
//!   [`share::import`] reads it: a file refused, or one that cannot be read, is told in an
//!   alert that names it and says why, and nothing is added; else the workspace is added as
//!   the person's own, as New and Duplicate add one
//!   ([`Shell::workspace_operated`](crate::Shell::workspace_operated)), and the window, if
//!   it is still open, shows it ([`Handed::WorkspaceImported`]).
//! - **Export** writes the text the window made, through the safe write; a failure is
//!   logged.

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use apertrust_ui::translator;
use eframe::egui;

use crate::alerts::{self, NotImported};
use crate::customise_workspace_dialog::workspace_name;
use crate::dialog_host::{Ask, Handed};
use crate::workspaces::Refused;
use crate::workspaces::share::{self, Imported};
use crate::{App, dialogs};

/// The most a workspace file read may hold: a workspace is a few kilobytes of text, so a
/// larger file is no workspace, and the read never takes more.
const LARGEST: u64 = 1 << 20;

/// The workspace file being read: the file, and its bytes or why they could not be read,
/// once the thread has them.
pub(crate) struct Reading(Receiver<(PathBuf, io::Result<Vec<u8>>)>);

/// The bytes of `file`, at most [`LARGEST`] of them.
fn read_limited(file: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)?
        .take(LARGEST + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LARGEST {
        return Err(io::Error::other("the file is too large"));
    }
    Ok(bytes)
}

impl App {
    /// What the open dialog chose for Import Workspace…, or the save dialog for Export
    /// Workspace…, taken: the file read, or the workspace written to it. Returns any other
    /// answer, for Open… and the rest.
    pub(crate) fn workspace_file_chosen(
        &mut self,
        chosen: dialogs::Chosen,
        ctx: &egui::Context,
    ) -> Option<dialogs::Chosen> {
        let dialogs::Chosen { pick, paths } = chosen;
        match pick {
            dialogs::Pick::ImportWorkspace => {
                if let Some(file) = paths.into_iter().next() {
                    self.read_workspace(file, ctx);
                }
                None
            }
            dialogs::Pick::ExportWorkspace { text, .. } => {
                if let Some(file) = paths.into_iter().next() {
                    write_workspace(file, text);
                }
                None
            }
            pick => Some(dialogs::Chosen { pick, paths }),
        }
    }

    /// Starts reading `file`, the workspace file chosen, on a thread of its own, asking for
    /// a frame when it is read ([`App::workspace_read`]).
    fn read_workspace(&mut self, file: PathBuf, ctx: &egui::Context) {
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let bytes = read_limited(&file);
            _ = send.send((file, bytes));
            ctx.request_repaint();
        });
        self.workspace_reading = Some(Reading(receive));
    }

    /// Takes in the workspace file once its read is done: added as one of the person's own
    /// and handed to the window, or told in an alert.
    pub(crate) fn workspace_read(&mut self, ctx: &egui::Context) {
        let Some(Reading(receive)) = &self.workspace_reading else {
            return;
        };
        let (file, bytes) = match receive.try_recv() {
            Ok(read) => read,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.workspace_reading = None;
                return;
            }
        };
        self.workspace_reading = None;
        let name =
            (file.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let stem =
            (file.file_stem()).map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let imported = match bytes {
            Ok(bytes) => share::import(&bytes).map_err(|refused| match refused {
                Refused::Damaged(why) => NotImported::Damaged(why),
                Refused::NoTab => NotImported::NoTab,
                Refused::Newer => NotImported::Newer,
            }),
            Err(e) => Err(NotImported::Unread(e.to_string())),
        };
        match imported {
            Ok(Imported { layout, left_out }) => {
                let words = translator(ctx);
                let listed = self.shell.workspace.workspaces.listed().iter();
                let taken: Vec<String> = listed.map(|l| workspace_name(&words, l)).collect();
                let op = (self.shell.workspace.workspaces).imported(layout, &stem, &taken);
                self.shell.workspace_operated(op.clone(), ctx);
                self.dialogs
                    .hand(Handed::WorkspaceImported { op, left_out });
            }
            Err(why) => {
                tracing::warn!(target: "control", "workspace file {name} not imported: {why:?}");
                let request = alerts::workspace_not_imported_request(ctx, &name, &why);
                let purpose = alerts::Purpose::WorkspaceNotImported;
                let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
                if asked != Ask::Shown {
                    tracing::warn!(target: "control", "workspace file {name} not told: {asked:?}");
                }
            }
        }
    }
}

/// Writes `text` to `file` on a thread of its own, through the safe write; a failure is
/// logged.
fn write_workspace(file: PathBuf, text: String) {
    std::thread::spawn(move || {
        if let Err(e) = apertrust_base::fs::write(&file, text.as_bytes()) {
            let file = file.display();
            tracing::warn!(target: "control", "workspace not exported to {file}: {e}");
        }
    });
}
