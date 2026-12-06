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

//! Opening a photo from another app on Android (decision 122, step 6): a file manager's or
//! a gallery's open, an intent `ACTION_VIEW` whose data is a URI, as the app starts or while
//! it runs, a new intent then (`receive`).
//!
//! A URI that maps to a path on the tablet's storage, a card or a drive opens as a drop of
//! that file would, with All files access, through the files the system opens with the app
//! (`apertrust_display::give_opened_files`): its photo alone, replacing the window's place.
//! Any other, a cloud drive's say, which may have no path and no folder for its edit, is
//! refused with the alert a picker's choice from another provider gets
//! (`documents::say_refused`), until a design for copying one is decided.
//!
//! The URIs that map ([`viewed`]):
//!
//! - `file://` paths;
//! - Android's external storage provider's documents, as a picker's choice
//!   ([`documents::path_of`]): the system's Files app's, browsing the tablet, a card or a
//!   drive;
//! - the downloads provider's `raw:` documents, whose id is the path;
//! - the media and downloads providers' documents that stand for a MediaStore item
//!   (`image:`, `video:`, `document:` and `msf:` ids), the Files app's Images and Downloads:
//!   the item's path, asked of MediaStore;
//! - any other provider's item whose provider gives its path, its `_data` column:
//!   MediaStore's own, `content://media/…`, and Files by Google's.
//!
//! A path is taken only under `/storage` or `/sdcard`, the person's storage, never in the
//! app's own folders.

use std::path::{Component, Path, PathBuf};

use super::documents;

/// The authority of Android's downloads provider, the system's Files app's Downloads.
const DOWNLOADS: &str = "com.android.providers.downloads.documents";

/// The authority of Android's media documents provider, the Files app's Images, Videos and
/// Documents.
const MEDIA_DOCUMENTS: &str = "com.android.providers.media.documents";

/// Where the file another app asks the app to open is, by its URI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Viewed {
    /// At this path.
    Path(PathBuf),
    /// The item at this content URI, whose path its provider may give.
    Asked(String),
}

/// Where the file at `uri`, the data of another app's `ACTION_VIEW`, is: its path, or the
/// content URI whose provider is to be asked for it; `primary_storage` is the running
/// user's own, `/storage/emulated/<user>`, as for a picker's choice
/// ([`documents::path_of`]). None for a URI that names no file, or a path outside the
/// person's storage.
pub(crate) fn viewed(uri: &str, primary_storage: &Path) -> Option<Viewed> {
    if let Some(path) = uri.strip_prefix("file://") {
        return shared(&documents::decoded(path)?).map(Viewed::Path);
    }
    let (authority, rest) = uri.strip_prefix("content://")?.split_once('/')?;
    match authority {
        "" => None,
        documents::EXTERNAL_STORAGE => documents::path_of(uri, primary_storage).map(Viewed::Path),
        DOWNLOADS | MEDIA_DOCUMENTS => document(authority, rest),
        _ => Some(Viewed::Asked(uri.to_owned())),
    }
}

/// Where the downloads or media documents provider's document at `rest`, its URI after the
/// authority, is: a `raw:` id's path, or the MediaStore item an id names.
fn document(authority: &str, rest: &str) -> Option<Viewed> {
    let id = match rest.split('/').collect::<Vec<_>>().as_slice() {
        ["document", id] => documents::decoded(id)?,
        _ => return None,
    };
    let (kind, rest) = id.split_once(':')?;
    let table = match (authority, kind) {
        (DOWNLOADS, "raw") => return shared(rest).map(Viewed::Path),
        (DOWNLOADS, "msf") | (MEDIA_DOCUMENTS, "document") => "file",
        (MEDIA_DOCUMENTS, "image") => "images/media",
        (MEDIA_DOCUMENTS, "video") => "video/media",
        _ => return None,
    };
    let number = !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    number.then(|| Viewed::Asked(format!("content://media/external/{table}/{rest}")))
}

/// `path` where it is on the person's storage, under `/storage` or `/sdcard` with nothing
/// but plain names below: the path a file URI or a provider gives.
pub(crate) fn shared(path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let mut parts = path.components();
    let plain = parts.next() == Some(Component::RootDir)
        && matches!(
            parts.next(),
            Some(Component::Normal(root)) if root == "storage" || root == "sdcard"
        )
        && parts.all(|part| matches!(part, Component::Normal(_)));
    plain.then(|| path.to_owned())
}

#[cfg(target_os = "android")]
pub(crate) use receiving::receive;

/// The intents' URIs, read through `apertrust-display`, and the paths they map to opened.
#[cfg(target_os = "android")]
mod receiving {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use eframe::egui;
    use egui_winit::winit::platform::android::activity::AndroidApp;

    use super::Viewed;
    use crate::android::{documents, files};

    /// The main window's context, woken to say a URI refused.
    static WAKE: OnceLock<egui::Context> = OnceLock::new();

    /// Opens what the intent the app started with asks for, then what each new intent asks
    /// for as it comes. Once, as the main window's context is made, before the app is: the
    /// start's file is then among the files it opens first.
    pub(crate) fn receive(app: &AndroidApp, ctx: &egui::Context) {
        let _ = WAKE.set(ctx.clone());
        match apertrust_display::android::intent_viewed(app) {
            Ok(Some(uri)) => open(app, &uri),
            Ok(None) => {}
            Err(e) => tracing::warn!(target: "control", "the start's intent not read: {e}"),
        }
        let running = app.clone();
        apertrust_display::android::on_viewed(move |uri| open(&running, &uri));
    }

    /// Opens the file at `uri` as a drop of it would, where it maps to a path, or says it
    /// refused. Without All files access nothing opens, as the start window says.
    fn open(app: &AndroidApp, uri: &str) {
        files::check();
        if !files::allowed() {
            tracing::warn!(target: "control", "{uri}: not opened without All files access");
            return;
        }
        let path = path(app, uri);
        tracing::debug!(target: "control", "viewed {uri}: {path:?}");
        match path {
            Some(path) => apertrust_display::give_opened_files(vec![path]),
            None => {
                documents::refuse();
                if let Some(ctx) = WAKE.get() {
                    ctx.request_repaint();
                }
            }
        }
    }

    /// The path `uri` maps to ([`super::viewed`]), a content URI's asked of its provider.
    fn path(app: &AndroidApp, uri: &str) -> Option<PathBuf> {
        match super::viewed(uri, &documents::primary_storage())? {
            Viewed::Path(path) => Some(path),
            Viewed::Asked(asked) => match apertrust_display::android::data_path(app, &asked) {
                Ok(path) => super::shared(&path?),
                Err(e) => {
                    tracing::debug!(target: "control", "{asked}: its provider gives no path: {e}");
                    None
                }
            },
        }
    }
}

#[cfg(test)]
mod tests;
