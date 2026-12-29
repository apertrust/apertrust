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

//! What macOS, Windows and Linux share of the app's platform module: the start from the
//! process's own command line and the platform's folders, a window's life with nothing to
//! do as the system pauses it, the open and save dialogs as rfd shows them, and the files,
//! volumes and window that Android alone limits.

use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::mpsc::Receiver;

use apertrust_base::folders::{self, Folders, Given};
use apertrust_engine::gpu::SubmitGate;
use apertrust_engine::session::library::Volume;
use eframe::egui;
use egui_winit::winit::event::WindowEvent;
use egui_winit::winit::event_loop::ActiveEventLoop;

use crate::App;
use crate::alerts::Alerts;
use crate::dialog_host::{AppDialogs, Parent};
use crate::dialogs::{Answer, Pick};

/// Whether the system gives the app one process, so that no second start can run beside
/// the first: never on a desktop, where a second start hands its command line to the first
/// (decision 89).
pub(crate) const ONE_PROCESS: bool = false;

/// The command line after the program's name: the process's.
pub(crate) fn command_line() -> Vec<OsString> {
    std::env::args_os().skip(1).collect()
}

/// The user data and cache folders, `user_data` and `cache` as the command line gives them
/// ([`Folders::find`]), the platform's where it gives none.
pub(crate) fn find_folders(
    user_data: Option<Given>,
    cache: Option<Given>,
    dev: bool,
) -> Result<Option<Folders>, folders::Error> {
    Folders::find(user_data, cache, dev)
}

/// Nothing: the library's machine id is its own here.
pub(crate) fn give_machine_id(files: Option<&Path>) {
    let _ = files;
}

/// Whether the package kind's file is never read: every desktop package carries one
/// (`package`).
pub(crate) const KIND_UNREAD: bool = false;

/// Whether the app may read the person's files: always on a desktop.
pub(crate) fn files_allowed() -> bool {
    true
}

/// Nothing: the person's files can always be read on a desktop.
pub(crate) fn ask_files() {}

/// Whether the app sets its window's size, as the Guide's screenshot layout does: on a
/// desktop.
pub(crate) const SIZES_WINDOW: bool = true;

/// Whether Import's sources are the volumes the system reports ([`listed_volumes`]) in
/// place of the session's: never on a desktop, whose mounts the library lists.
pub(crate) const REPORTS_VOLUMES: bool = false;

/// The volumes the system reports, as they are read: none on a desktop.
pub(crate) fn listed_volumes() -> Option<Receiver<Vec<Volume>>> {
    None
}

/// Nothing: a desktop's dialogs refuse no choice for its provider.
pub(crate) fn say_refused(alerts: &mut Alerts, dialogs: &mut AppDialogs, ctx: &egui::Context) {
    let _ = (alerts, dialogs, ctx);
}

/// Tells the person `text` under `title` in the system's own alert, with one button, and
/// returns once it is closed: for the one thing the window cannot say, that its graphics
/// device is lost, so nothing it draws can show (`lost`). rfd's message dialog, which asks
/// no GPU:
///
/// - on the Mac, with no parent window, `CFUserNotificationDisplayAlert`, its button
///   labelled `button`;
/// - on Windows, `MessageBoxW`, since rfd is built without `common-controls-v6`: its button
///   is the system's own OK, in the system's language, not `button`, the one place the
///   alerts' rule that a button never takes the system's own OK does not hold, as the
///   task dialog that would keep `button` needs a manifest and a feature this one dialog
///   does not justify;
/// - on Linux, zenity, which rfd runs with `--no-markup`, so the words show as they are,
///   and which, where it is missing, shows nothing.
///
/// The caller logs the words first (`lost::System`), so they reach the log wherever the
/// alert shows nothing. Not [`Alerts`], whose confirmations the window draws.
pub(crate) fn native_alert(title: &str, text: &str, button: &str) {
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::OkCustom(button.to_owned()))
        .show();
}

/// The part of the root `ui` the interface is laid out in, where it is not the whole
/// window: none on a desktop, whose window no system bar covers.
pub(crate) fn within_bars(ui: &mut egui::Ui) -> Option<egui::Ui> {
    let _ = ui;
    None
}

/// What the event loop's handler does as the app's life changes, which on a desktop is
/// nothing: a window is never suspended, nor the app asked to free memory.
#[derive(Clone, Default)]
pub(crate) struct Lifecycle(());

impl Lifecycle {
    /// Nothing is given the main window's context `ctx` at the start.
    pub(crate) fn install(&self, ctx: &egui::Context) {
        let _ = ctx;
    }

    /// `app`, as eframe runs it.
    pub(crate) fn share(&self, app: App, ctx: &egui::Context) -> Box<dyn eframe::App> {
        let _ = ctx;
        Box::new(app)
    }

    /// Nothing as winit reports the app resumed.
    pub(crate) fn resumed(&self) {}

    /// Nothing as winit reports `event` of a window.
    pub(crate) fn window_event(&self, event: &WindowEvent) {
        let _ = event;
    }

    /// Nothing as the event loop is about to wait.
    pub(crate) fn about_to_wait(&self) {}

    /// Nothing as winit reports the app suspended.
    pub(crate) fn suspended(
        &self,
        app: &mut eframe::EframeWinitApplication<'_>,
        event_loop: &ActiveEventLoop,
        gate: &SubmitGate,
    ) {
        let _ = (app, event_loop, gate);
    }

    /// Nothing as winit warns of low memory.
    pub(crate) fn memory_warning(&self) {}
}

/// rfd's dialog for `pick` over `window`, starting in `folder`, asked now.
pub(crate) fn asked(
    window: &dyn Parent,
    ctx: &egui::Context,
    pick: &Pick,
    folder: Option<&Path>,
) -> Answer<Vec<PathBuf>> {
    use apertrust_engine::session;
    use apertrust_ui::tr;

    let mut dialog = rfd::AsyncFileDialog::new().set_parent(window);
    let answer: Pin<Box<dyn Future<Output = Option<Vec<rfd::FileHandle>>>>> = match pick {
        Pick::Files => {
            // The decoder's extensions are upper case; a portal's chooser may match case.
            let extensions: Vec<String> = session::raw_extensions()
                .iter()
                .flat_map(|e| [e.to_string(), e.to_lowercase()])
                .collect();
            dialog = dialog
                .set_title(tr(ctx, "open-title"))
                .add_filter(tr(ctx, "open-filter"), &extensions);
            if let Some(folder) = folder {
                dialog = dialog.set_directory(folder);
            }
            Box::pin(dialog.pick_files())
        }
        Pick::ImportWorkspace(_) | Pick::ExportWorkspace { .. } => {
            // Case matters to a portal's chooser, as for the raws.
            let extensions = ["toml", "TOML"];
            dialog = dialog.add_filter(tr(ctx, "customise-workspace-file-filter"), &extensions);
            if let Some(folder) = folder {
                dialog = dialog.set_directory(folder);
            }
            match pick {
                Pick::ExportWorkspace { file, .. } => {
                    let title = tr(ctx, "customise-workspace-export-title");
                    let file = dialog.set_title(title).set_file_name(file).save_file();
                    Box::pin(async move { file.await.map(|file| vec![file]) })
                }
                _ => {
                    let title = tr(ctx, "customise-workspace-import-title");
                    let file = dialog.set_title(title).pick_file();
                    Box::pin(async move { file.await.map(|file| vec![file]) })
                }
            }
        }
        Pick::Folder | Pick::Locate(_) | Pick::Destination(_) | Pick::ImportFolder { .. } => {
            let title = match pick {
                Pick::Locate(_) => "collections-locate-title",
                // rfd names no accept button, so `export-choose-folder-accept`, darktable's
                // "select as output destination", waits for a platform it can reach.
                Pick::Destination(_) => {
                    dialog = dialog.set_can_create_directories(true);
                    "export-choose-folder-title"
                }
                Pick::ImportFolder { place: true } => "import-add-place-title",
                Pick::ImportFolder { place: false } => {
                    dialog = dialog.set_can_create_directories(true);
                    "import-choose-folder-title"
                }
                _ => "open-folder-title",
            };
            dialog = dialog.set_title(tr(ctx, title));
            if let Some(folder) = folder {
                dialog = dialog.set_directory(folder);
            }
            // Asked now, so the sheet is up as it is for the files.
            let folder = dialog.pick_folder();
            Box::pin(async move { folder.await.map(|folder| vec![folder]) })
        }
    };
    Box::pin(async move {
        let files = answer.await?;
        Some(files.iter().map(|f| f.path().to_owned()).collect())
    })
}

/// rfd's save dialog, offering `name` in `folder`, asked now.
pub(crate) fn save_asked(
    ctx: &egui::Context,
    name: &str,
    folder: Option<&Path>,
) -> Answer<PathBuf> {
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title(apertrust_ui::tr(ctx, "log-save-title"))
        .set_file_name(name);
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    let answer = dialog.save_file();
    Box::pin(async move { answer.await.map(|file| file.path().to_owned()) })
}
