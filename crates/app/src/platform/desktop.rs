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

//! What macOS, Windows and Linux share of the app's platform module: the open and save
//! dialogs as rfd shows them.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use eframe::egui;

use crate::dialog_host::Parent;
use crate::dialogs::{Answer, Pick};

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
