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

//! The system's pickers in place of the desktop's file dialogs on Android (decision 122,
//! step 3): Open… asks the file picker, `ACTION_OPEN_DOCUMENT`, and Open Folder…, Locate…
//! and the Export and Import tools' folder buttons the folder picker,
//! `ACTION_OPEN_DOCUMENT_TREE` ([`asked`]); no folder chooser of the app's own.
//!
//! A picker answers with content URIs, which the app maps to paths ([`path_of`]): with All
//! files access the library reads and writes by path, each edit beside its photo. Only
//! Android's external storage provider's documents have one; a choice another provider
//! gives, a cloud drive's or another app's, is refused, the alert saying to choose one on
//! the tablet, its card or a drive ([`say_refused`]).

use std::path::{Component, Path, PathBuf};

/// The authority of Android's external storage provider, whose documents are files on the
/// tablet's storage, its card or a drive.
pub(crate) const EXTERNAL_STORAGE: &str = "com.android.externalstorage.documents";

/// The path the document or tree at `uri`, a picker's choice, is at: an external storage
/// provider's document id `<volume>:<path>` names it, `primary` the running user's own
/// storage, `primary_storage` (`/storage/emulated/<user>`), `home` its Documents folder, as
/// the provider has it, and any other volume, a card's or a drive's, `/storage/<volume>`.
/// None for another provider's, or an id that names no path.
pub(crate) fn path_of(uri: &str, primary_storage: &Path) -> Option<PathBuf> {
    let rest = uri.strip_prefix("content://")?;
    let (authority, rest) = rest.split_once('/')?;
    if authority != EXTERNAL_STORAGE {
        return None;
    }
    // `tree/<id>`, `document/<id>`, or a document within a tree, `tree/<id>/document/<id>`:
    // the last id names it.
    let parts: Vec<&str> = rest.split('/').collect();
    let id = match parts.as_slice() {
        ["tree" | "document", id] | ["tree", _, "document", id] => decoded(id)?,
        _ => return None,
    };
    let (volume, path) = id.split_once(':')?;
    let root = match volume {
        "primary" => primary_storage.to_owned(),
        "home" => primary_storage.join("Documents"),
        "" => return None,
        volume if volume.contains('/') || volume == "." || volume == ".." => return None,
        volume => Path::new("/storage").join(volume),
    };
    let path = Path::new(path);
    let plain = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    plain.then(|| root.join(path))
}

/// `text` with its percent-escapes decoded, where it is UTF-8 then.
pub(crate) fn decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The paths of `uris`, a picker's choice; none, the choice refused, where one has no
/// path ([`path_of`]): the uris of one choice come from one provider.
pub(crate) fn paths_of(uris: &[String], primary_storage: &Path) -> Option<Vec<PathBuf>> {
    uris.iter()
        .map(|uri| path_of(uri, primary_storage))
        .collect()
}

#[cfg(target_os = "android")]
pub(crate) use picking::{asked, primary_storage, refuse, say_refused};

/// Asking the system's pickers, through `apertrust-display`.
#[cfg(target_os = "android")]
mod picking {
    use std::future::Future;
    use std::path::PathBuf;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::task::{Context, Poll, Waker};

    use apertrust_display::android::Picker;
    use apertrust_ui::alert::{Request, Role};
    use apertrust_ui::tr;
    use eframe::egui;

    use crate::alerts::{Alerts, Purpose};
    use crate::dialog_host::AppDialogs;
    use crate::dialogs::Pick;

    /// Whether the last choice was refused, not yet said.
    static REFUSED: AtomicBool = AtomicBool::new(false);

    /// The picker's answer as it comes, and who waits for it.
    #[derive(Default)]
    struct Waiting {
        answer: Option<Option<Vec<String>>>,
        waker: Option<Waker>,
    }

    /// The picker's answer, once it comes: the content URIs chosen, or none.
    struct Answered(Arc<Mutex<Waiting>>);

    impl Future for Answered {
        type Output = Option<Vec<String>>;

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            match waiting.answer.take() {
                Some(answer) => Poll::Ready(answer),
                None => {
                    waiting.waker = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        }
    }

    /// The system's picker for `pick`, asked now: the file picker for Open…, the folder
    /// picker for every folder. Its answer is the paths chosen, or none for a cancel, or
    /// for a choice refused, which [`say_refused`] then says; and none at once where the
    /// picker cannot open.
    pub(crate) fn asked(pick: &Pick) -> Pin<Box<dyn Future<Output = Option<Vec<PathBuf>>>>> {
        let picker = match pick {
            // A workspace file is any file to the system's picker, a `.toml` one's type
            // unknown to it; nowhere to save one with a path, so Export is a cancel.
            Pick::Files | Pick::ImportWorkspace(_) => Picker::Files,
            Pick::ExportWorkspace { .. } => return Box::pin(std::future::ready(None)),
            Pick::Folder | Pick::Locate(_) | Pick::Destination(_) | Pick::ImportFolder { .. } => {
                Picker::Folder
            }
        };
        let waiting = Arc::new(Mutex::new(Waiting::default()));
        let given = Arc::clone(&waiting);
        let give = move |uris| {
            let mut waiting = given.lock().unwrap_or_else(PoisonError::into_inner);
            waiting.answer = Some(uris);
            if let Some(waker) = waiting.waker.take() {
                waker.wake();
            }
        };
        let Some(app) = crate::android::start::activity() else {
            return Box::pin(std::future::ready(None));
        };
        if let Err(e) = apertrust_display::android::pick(app, picker, give) {
            tracing::warn!(target: "control", "the system's picker not opened: {e}");
            return Box::pin(std::future::ready(None));
        }
        Box::pin(async move {
            let uris = Answered(waiting).await?;
            let paths = super::paths_of(&uris, &primary_storage());
            tracing::debug!(target: "control", "picked {uris:?}: {paths:?}");
            if paths.is_none() {
                REFUSED.store(true, Ordering::Relaxed);
            }
            paths.filter(|paths| !paths.is_empty())
        })
    }

    /// The running user's primary shared storage, which `primary` and `home` ids are in;
    /// the first user's, `/storage/emulated/0`, where it cannot be read, with a warning.
    pub(crate) fn primary_storage() -> PathBuf {
        apertrust_display::android::primary_storage().unwrap_or_else(|e| {
            tracing::warn!(target: "control", "the primary storage not read: {e}");
            PathBuf::from("/storage/emulated/0")
        })
    }

    /// Notes a choice with no path refused, for [`say_refused`] to say: another app's open
    /// whose URI maps to none, as a picker's choice from another provider
    /// (`android::opened`).
    pub(crate) fn refuse() {
        REFUSED.store(true, Ordering::Relaxed);
    }

    /// Says a choice refused since the last call, with its alert.
    pub(crate) fn say_refused(alerts: &mut Alerts, dialogs: &mut AppDialogs, ctx: &egui::Context) {
        if REFUSED.swap(false, Ordering::Relaxed) {
            alerts.ask(dialogs, Purpose::Refused, &refused_request(ctx), ctx);
        }
    }

    /// The alert saying a choice was refused: what opens, and where to choose it.
    fn refused_request(ctx: &egui::Context) -> Request {
        Request::new(
            tr(ctx, "android-elsewhere-title"),
            tr(ctx, "android-elsewhere-message"),
        )
        .button(tr(ctx, "alert-refused-button"), Role::Cancel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCUMENTS: &str = "content://com.android.externalstorage.documents";

    /// The first user's primary shared storage.
    const FIRST: &str = "/storage/emulated/0";

    /// The tablet's storage, its Documents root, and a card's or a drive's volume, as a
    /// document, a tree and a document within a tree, their ids decoded.
    #[test]
    fn external_storage_choices_map_to_their_paths() {
        let cases = [
            (
                "/document/primary%3ADCIM%2Ftest%2FDSC_0001.NEF",
                "/storage/emulated/0/DCIM/test/DSC_0001.NEF",
            ),
            (
                "/tree/primary%3ADCIM%2Ftest",
                "/storage/emulated/0/DCIM/test",
            ),
            (
                "/tree/primary%3ADCIM/document/primary%3ADCIM%2F2026%2011",
                "/storage/emulated/0/DCIM/2026 11",
            ),
            (
                "/tree/1234-ABCD%3ADCIM%2F100CANON",
                "/storage/1234-ABCD/DCIM/100CANON",
            ),
            ("/tree/1234-ABCD%3A", "/storage/1234-ABCD"),
            (
                "/document/home%3AScans%2Fx.dng",
                "/storage/emulated/0/Documents/Scans/x.dng",
            ),
            (
                "/document/primary%3AKrak%C3%B3w%2Fa.ARW",
                "/storage/emulated/0/Kraków/a.ARW",
            ),
        ];
        for (uri, path) in cases {
            let uri = format!("{DOCUMENTS}{uri}");
            assert_eq!(
                path_of(&uri, Path::new(FIRST)),
                Some(PathBuf::from(path)),
                "{uri}"
            );
        }
    }

    /// Another user's `primary` and `home` ids are in that user's storage; a card's volume
    /// is the same for every user.
    #[test]
    fn primary_and_home_follow_the_running_users_storage() {
        let user = Path::new("/storage/emulated/10");
        let cases = [
            (
                "/tree/primary%3ADCIM%2Ftest",
                "/storage/emulated/10/DCIM/test",
            ),
            (
                "/document/home%3AScans%2Fx.dng",
                "/storage/emulated/10/Documents/Scans/x.dng",
            ),
            ("/tree/1234-ABCD%3ADCIM", "/storage/1234-ABCD/DCIM"),
        ];
        for (uri, path) in cases {
            let uri = format!("{DOCUMENTS}{uri}");
            assert_eq!(path_of(&uri, user), Some(PathBuf::from(path)), "{uri}");
        }
    }

    /// Another provider's choice has no path, nor an id that names none or climbs out of
    /// its volume; one refused refuses the whole choice.
    #[test]
    fn other_providers_and_odd_ids_are_refused() {
        let refused = [
            "content://com.google.android.apps.docs.storage/document/acc%3D1%3Bdoc%3D9",
            "content://com.android.providers.downloads.documents/document/raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2Fa.NEF",
            "content://com.android.providers.media.documents/document/image%3A1234",
            "file:///storage/emulated/0/DCIM/a.NEF",
            "content://com.android.externalstorage.documents/root/primary",
            "content://com.android.externalstorage.documents/document/primary",
            "content://com.android.externalstorage.documents/document/%3ADCIM",
            "content://com.android.externalstorage.documents/document/primary%3A..%2F..%2Fdata",
            "content://com.android.externalstorage.documents/document/..%3Adata",
            "content://com.android.externalstorage.documents/document/primary%3AD%ZZ",
        ];
        for uri in refused {
            assert_eq!(path_of(uri, Path::new(FIRST)), None, "{uri}");
        }
        let one = format!("{DOCUMENTS}/document/primary%3Aa.NEF");
        assert_eq!(
            paths_of(std::slice::from_ref(&one), Path::new(FIRST)),
            Some(vec![PathBuf::from("/storage/emulated/0/a.NEF")])
        );
        assert_eq!(
            paths_of(&[one, refused[0].to_owned()], Path::new(FIRST)),
            None
        );
    }
}
