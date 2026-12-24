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

//! All files access on Android (decision 122, step 3): the app reads and writes the
//! person's folders by path, each edit beside its photo, which needs
//! `MANAGE_EXTERNAL_STORAGE`, allowed by the person on a screen of the system's. Without
//! it nothing opens: Open…, Open Folder…, Import… and Open Recent rest, saying why, the
//! last folder is not reopened at the start, and the start window explains it, with a
//! button opening that screen ([`ask`]).
//!
//! Whether the app has it is read through JNI as the app starts and each time it comes
//! back, winit's `Resumed` (`launch::Gated::resumed`, through `platform::Lifecycle`), the
//! way back from that screen ([`check`]), and kept for the frame to read ([`allowed`]).

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the app had All files access when last read.
static ALLOWED: AtomicBool = AtomicBool::new(false);

/// Reads whether the app has All files access, and keeps it; logged under `-d control` as
/// it changes. Read as not allowed where it cannot be read, with a warning.
pub(crate) fn check() {
    let allowed = match apertrust_display::android::files_access() {
        Ok(allowed) => allowed,
        Err(e) => {
            tracing::warn!(target: "control", "All files access not read: {e}");
            false
        }
    };
    if ALLOWED.swap(allowed, Ordering::Relaxed) != allowed {
        tracing::debug!(target: "control", "All files access: {allowed}");
    }
}

/// Whether the app had All files access when last read ([`check`]).
pub(crate) fn allowed() -> bool {
    ALLOWED.load(Ordering::Relaxed)
}

/// Opens the system's screen where the person allows the app All files access; the app
/// reads it again as it comes back.
pub(crate) fn ask() {
    let Some(app) = super::start::activity() else {
        return;
    };
    if let Err(e) = apertrust_display::android::ask_files_access(app) {
        tracing::warn!(target: "control", "All files access's screen not opened: {e}");
    }
}
