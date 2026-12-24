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

//! Asking the system's pickers, through `apertrust-display` (decision 122, step 3): the file
//! picker, `ACTION_OPEN_DOCUMENT`, and the folder picker, `ACTION_OPEN_DOCUMENT_TREE`
//! ([`asked`]), their content URIs mapped to paths (`android_logic::documents`), and a
//! choice with no path refused ([`say_refused`]).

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
use crate::platform::android_logic::documents;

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
    let Some(app) = super::start::activity() else {
        return Box::pin(std::future::ready(None));
    };
    if let Err(e) = apertrust_display::android::pick(app, picker, give) {
        tracing::warn!(target: "control", "the system's picker not opened: {e}");
        return Box::pin(std::future::ready(None));
    }
    Box::pin(async move {
        let uris = Answered(waiting).await?;
        let paths = documents::paths_of(&uris, &primary_storage());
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
/// ([`receiving`](super::receiving)).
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
