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

//! The platform's file dialogs (`docs/gui.md`, The menu bar, File): File › Open…'s, which
//! asks for one or more raws, and File › Open Folder…'s, which asks for a folder; the
//! Export tool's folder button's, which asks for the folder its files go to; and the log
//! window's save dialog ([`Saving`]); and Customise Workspace's Import Workspace…'s, which
//! asks for one `.toml` file, and Export Workspace…'s, which asks where to save one, as the
//! other choosers do, over that window.
//!
//! Open… shows the raws the decoder reads and nothing else; on Android the system's file
//! picker shows every file, `*/*`, and a chosen file that is not a raw is refused as a
//! dropped one is.
//!
//! They are rfd's asynchronous dialogs, so the window keeps drawing and the engine keeps
//! rendering while one is open: a blocking dialog would run its modal loop inside an
//! eframe callback, holding the engine's submit gate until it closed (decision 18). It rises
//! from the open modal dialog's window where one is open, else the main window's. On macOS
//! it is AppKit's open panel, as a sheet on that window; on Windows the system's dialog,
//! through COM on a thread of rfd's; on Linux the desktop's file chooser, through the XDG
//! desktop portal on a thread of rfd's, never GTK (decision 5). Where no portal
//! answers, rfd runs zenity, a program of its own, instead; with neither, the dialog cannot
//! be shown, and that reads as a cancel. The app polls the answer each frame, and a repaint
//! brings that frame when the answer comes. On Android the system's pickers take their
//! place, the file picker for Open… and the folder picker for every folder, their choices
//! mapped to paths (`android::documents`; decision 122); the save dialog answers there as a
//! cancel.
//!
//! [`OpenDialog`] stands between, so the tests answer the dialog as a person would.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use eframe::egui;

use crate::dialog_host::Parent;
use crate::workspaces::Ticket;

/// What a dialog asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// One or more raws, for File › Open….
    Files,
    /// A folder, for File › Open Folder….
    Folder,
    /// The folder the missing recent at this path went to, for Locate….
    Locate(PathBuf),
    /// The folder the Export tool's files go to, for its folder button, with the file part
    /// the path keeps after it (`export::folder`).
    Destination(String),
    /// The Import tool's Folder, for its folder button and the fix Choose a folder…, or, with
    /// `place`, a place of its own, for Places' ＋.
    ImportFolder { place: bool },
    /// One workspace file, for Customise Workspace's Import Workspace….
    ImportWorkspace(Ticket),
    /// Where to save the workspace file `text`, offered as `file`, for Customise
    /// Workspace's Export Workspace….
    ExportWorkspace { file: String, text: String },
}

/// What the person chose: one path or more for [`Pick::Files`], in the dialog's order, and
/// one for a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub pick: Pick,
    pub paths: Vec<PathBuf>,
}

/// The dialog that asks for raws or a folder to open, or the folder to export to: the
/// platform's ([`Native`]), or a test's.
pub trait OpenDialog {
    /// Whether it is asking now, between [`OpenDialog::ask`] and the answer.
    fn asking(&self) -> bool;

    /// Starts asking for `pick`, in `folder`, and returns at once.
    fn ask(&mut self, pick: Pick, folder: Option<&Path>);

    /// What the person chose, once they have; nothing while it asks, nor when they cancel
    /// it.
    fn chosen(&mut self) -> Option<Chosen>;
}

/// Asks `dialog` for `asked` when Open… or Open Folder… ran, starting in `folder()`,
/// unless it is asking already, and returns what the person chose once they have, for the
/// app to open; nothing while it asks, nor when they cancel.
pub fn open(
    dialog: &mut impl OpenDialog,
    asked: Option<Pick>,
    folder: impl FnOnce() -> Option<PathBuf>,
) -> Option<Chosen> {
    if let Some(pick) = asked
        && !dialog.asking()
    {
        dialog.ask(pick, folder().as_deref());
    }
    dialog.chosen()
}

/// Where Locate…'s dialog starts, where `asked` is Locate…: in the missing folder's parent,
/// unchecked, which the platform's dialog passes over for one that is there should it have
/// gone too, so no disk is asked on the interface's thread. None for any other dialog.
pub fn locate_start(asked: Option<&Pick>) -> Option<Option<PathBuf>> {
    match asked {
        Some(Pick::Locate(from)) => Some(from.parent().map(Path::to_owned)),
        _ => None,
    }
}

/// Where the open dialog starts: in `open`, the folder open, else the folder of `photo`,
/// the photo open, or in `pictures`, the Pictures folder, when none is.
pub fn folder(
    open: Option<&Path>,
    photo: Option<&Path>,
    pictures: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(open) = open {
        return std::path::absolute(open).ok();
    }
    // A raw named on the command line may be relative to where the app started.
    let photo = photo.and_then(|photo| std::path::absolute(photo).ok());
    photo
        .as_deref()
        .and_then(Path::parent)
        .or(pictures)
        .map(Path::to_owned)
}

/// What a dialog answers, once it does: the paths chosen, or nothing for a cancel.
type Answer<T> = Pin<Box<dyn Future<Output = Option<T>>>>;

/// The answer on its way from the platform's dialog, kept from frame to frame.
pub struct Asking(Pick, Answer<Vec<PathBuf>>);

/// The platform's open dialog over the app's window, for one frame.
pub struct Native<'a> {
    /// The window it rises from: the open modal dialog's where one is open
    /// (`AppDialogs::parent`), else the main window.
    pub window: &'a dyn Parent,
    pub ctx: &'a egui::Context,
    /// The answer on its way, while the dialog asks.
    pub asking: &'a mut Option<Asking>,
}

impl OpenDialog for Native<'_> {
    fn asking(&self) -> bool {
        self.asking.is_some()
    }

    fn ask(&mut self, pick: Pick, folder: Option<&Path>) {
        let answer = asked(self.window, self.ctx, &pick, folder);
        // On macOS the sheet is up once this returns; elsewhere rfd's thread shows it.
        *self.asking = Some(Asking(pick, answer));
    }

    fn chosen(&mut self) -> Option<Chosen> {
        let Asking(pick, answer) = self.asking.as_mut()?;
        let pick = pick.clone();
        let waker = Waker::from(Arc::new(Repaint(self.ctx.clone())));
        let Poll::Ready(paths) = answer.as_mut().poll(&mut Context::from_waker(&waker)) else {
            return None;
        };
        *self.asking = None;
        let paths = paths?;
        (!paths.is_empty()).then_some(Chosen { pick, paths })
    }
}

/// rfd's dialog for `pick` over `window`, starting in `folder`, asked now.
#[cfg(not(target_os = "android"))]
fn asked(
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

/// The system's picker for `pick` on Android, which starts where it last was (decision
/// 122).
#[cfg(target_os = "android")]
fn asked(_: &dyn Parent, _: &egui::Context, pick: &Pick, _: Option<&Path>) -> Answer<Vec<PathBuf>> {
    crate::android::documents::asked(pick)
}

/// The log window's Save to file… (`docs/gui.md`, The log window): the platform's save
/// dialog, asynchronous as the open dialog is, with the text it is to write once the
/// person chooses where.
pub struct Saving {
    text: String,
    answer: Answer<PathBuf>,
}

impl Saving {
    /// Asks where to save `text`, offering `name` in `folder`, and returns at once. A
    /// window of its own, on no parent: the log window that asked is the dialog host's.
    pub fn ask(ctx: &egui::Context, text: String, name: &str, folder: Option<&Path>) -> Saving {
        Saving {
            text,
            answer: save_asked(ctx, name, folder),
        }
    }

    /// The file chosen, with the text to write to it, once the person has chosen; None
    /// inside while they cancelled. Nothing while it asks; `ctx` is asked for a frame when
    /// the answer comes.
    pub fn chosen(&mut self, ctx: &egui::Context) -> Option<Option<(PathBuf, String)>> {
        let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
        let Poll::Ready(file) = self.answer.as_mut().poll(&mut Context::from_waker(&waker)) else {
            return None;
        };
        let text = std::mem::take(&mut self.text);
        Some(file.map(|file| (file, text)))
    }
}

/// rfd's save dialog, offering `name` in `folder`, asked now.
#[cfg(not(target_os = "android"))]
fn save_asked(ctx: &egui::Context, name: &str, folder: Option<&Path>) -> Answer<PathBuf> {
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title(apertrust_ui::tr(ctx, "log-save-title"))
        .set_file_name(name);
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    let answer = dialog.save_file();
    Box::pin(async move { answer.await.map(|file| file.path().to_owned()) })
}

/// No save dialog on Android: a cancel, the system's creating a document with no path to
/// write to (decision 122).
#[cfg(target_os = "android")]
fn save_asked(_: &egui::Context, _: &str, _: Option<&Path>) -> Answer<PathBuf> {
    Box::pin(std::future::ready(None))
}

/// Asks for a frame when the dialog's answer comes, so the app looks at it.
struct Repaint(egui::Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_open_dialog_starts_in_the_open_folder_the_photo_s_folder_or_else_in_pictures() {
        let pictures = Path::new("pictures");
        let here = std::env::current_dir().expect("a working folder");
        // A raw from the command line, relative to where the app started.
        assert_eq!(
            folder(None, Some(Path::new("raws/IMG_2041.CR3")), Some(pictures)),
            Some(here.join("raws"))
        );
        assert_eq!(
            folder(None, Some(&here.join("IMG_2041.CR3")), Some(pictures)),
            Some(here.clone())
        );
        assert_eq!(
            folder(None, None, Some(pictures)),
            Some(PathBuf::from("pictures"))
        );
        assert_eq!(folder(None, None, None), None);
        // The folder open comes first, a photo from elsewhere notwithstanding.
        assert_eq!(
            folder(
                Some(&here.join("Wedding")),
                Some(Path::new("/other/IMG.CR3")),
                Some(pictures)
            ),
            Some(here.join("Wedding"))
        );
    }
}
