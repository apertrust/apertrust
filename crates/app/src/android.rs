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

//! The app on an Android tablet (decision 122; experimental): how it starts and runs there.
//!
//! **The entry** is `android_main` (`start`), which android-activity's GameActivity glue
//! calls on a thread of its own once the activity is created, in place of `main`. It reads
//! the activity's intent's `args` extra as the command line ([`command_line`]), refusing the
//! flags that name a folder ([`folder_flag`]), checks the device is a tablet with the
//! memory the app needs ([`check`]), showing an alert and ending where it is not, then
//! runs the desktop's `main` on the event loop android-activity gives
//! (`with_android_app`), the command line it read its own (`command_line_given`). Its log
//! lines go to stderr as on the desktop, which android-activity hands to logcat through
//! liblog, tagged `RustStdoutStderr`.
//!
//! **The window** is drawn edge to edge, as Android 15 and later have it, its interface laid
//! out within the system bars and the display cutout ([`insets`], `within_bars`).
//!
//! **The type** follows Android's Font size, the design system's type tokens alone, read as
//! the app starts and again as Android's configuration changes ([`font_size`]; decision 122,
//! step 5). **Touch mode,** step 5's other part, is the interface mode there: the
//! `interface.mode` setting's computed default on Android is Touch, and the desktop's Touch
//! mode is the app's own (`docs/gui.md`, Touch mode).
//!
//! **Typing** reaches egui through GameActivity's text input, which winit 0.30 drops
//! ([`text`]), installed on the main window's context as it is made (`install`).
//!
//! **The folders** are the app's own ([`folders`]): the user data folder its files folder,
//! the cache in its no-backup folder (decision 122, step 2). **The machine id** is
//! `ANDROID_ID`'s, hashed with the files folder ([`machine`]).
//!
//! **As the app leaves the screen,** when winit reports `Suspended`, a gesture under way
//! ends as a cancelled touch, completing its change ([`touch`]), its settings and
//! `state.toml` are written, as the desktop writes them on exit, since Android may end a
//! process in the background with none, and the session frees the memory the engine can
//! render again, as it does on a low-memory warning ([`pause`]; decision 122, step 4). The
//! surface comes and goes with the window; the engine stays.
//!
//! **All files access** is read as the app starts and as it comes back, and the start
//! window asks for it; without it nothing opens ([`files`]; decision 122, step 3).
//!
//! **The system's pickers** take the file dialogs' place, their choices mapped to paths
//! ([`documents`]); the log window's save dialog answers as a cancel. **Import's sources**
//! are the volumes Android reports ([`volumes`]).
//!
//! **Another app's open,** `ACTION_VIEW` as the app starts or while it runs, opens as a drop
//! of the file would where its URI maps to a path, and is refused otherwise ([`opened`];
//! decision 122, step 6).

pub(crate) mod documents;
#[cfg(target_os = "android")]
pub(crate) mod files;
#[cfg(target_os = "android")]
mod folders;
#[cfg(target_os = "android")]
pub(crate) mod font_size;
#[cfg(target_os = "android")]
mod insets;
#[cfg(target_os = "android")]
mod machine;
mod opened;
#[cfg(target_os = "android")]
mod pause;
#[cfg(target_os = "android")]
mod start;
pub(crate) mod text;
mod touch;
#[cfg(target_os = "android")]
pub(crate) mod volumes;

use std::ffi::OsString;
use std::time::{Duration, Instant};

#[cfg(target_os = "android")]
pub(crate) use folders::folders;
#[cfg(target_os = "android")]
pub(crate) use insets::within_bars;
#[cfg(target_os = "android")]
pub(crate) use machine::give_machine_id;
#[cfg(target_os = "android")]
pub(crate) use pause::Pausing;
#[cfg(target_os = "android")]
pub(crate) use start::{command_line_given, install, with_android_app};

/// The smallest width a device's screen has at its narrowest, in dp, that the app starts
/// on: a tablet's (decision 122).
pub(crate) const LEAST_WIDTH_DP: i32 = 600;

/// The least memory the app starts with, in bytes: what an 8 GB tablet reports after the
/// share its firmware keeps, 7 GiB (decision 122).
pub(crate) const LEAST_MEMORY: u64 = 7 << 30;

/// `args`, the intent's extra, as a command line: split at white space, a part in double or
/// single quotes kept whole with its spaces, the quotes dropped.
pub(crate) fn command_line(args: &str) -> Vec<OsString> {
    let mut parts = Vec::new();
    let mut part: Option<String> = None;
    let mut quote = None;
    for c in args.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => part.get_or_insert_default().push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                part.get_or_insert_default();
            }
            (None, c) if c.is_whitespace() => parts.extend(part.take().map(OsString::from)),
            (None, c) => part.get_or_insert_default().push(c),
        }
    }
    parts.extend(part.map(OsString::from));
    parts
}

/// The flag among `args` that names a folder, which Android refuses: its folders are the
/// app's own (decision 122, step 2), whatever the command line says. Read as the desktop
/// reads its command line, so a command line it cannot read names none here and fails as
/// it does there.
pub(crate) fn folder_flag(args: &[OsString]) -> Option<&'static str> {
    let arguments = crate::launch::arguments(args.iter().cloned()).ok()?;
    let given = arguments.user_data.or(arguments.cache)?;
    Some(given.flag)
}

/// What the check at start reads of the device: its screen's smallest width, in dp, and
/// its memory, in bytes, each where it could be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Device {
    pub(crate) smallest_width_dp: Option<i32>,
    pub(crate) memory: Option<u64>,
}

/// Why a device is refused at start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Its screen is narrower than a tablet's at its narrowest: a phone's.
    Narrow,
    /// It has less memory than the app needs.
    Memory,
}

/// Whether the app starts on `device`: a tablet, its screen at least [`LEAST_WIDTH_DP`]
/// across at its narrowest, with at least [`LEAST_MEMORY`]. A value that could not be read
/// refuses nothing, the system having said nothing against it.
///
/// The width is the configuration's, the app's window's: a tablet that starts the app in
/// split screen, in a pane narrower than 600 dp, is refused too, and starts it full screen.
/// The memory's bar is what an 8 GB tablet is expected to report, not yet read on one: the
/// reference tablet has 12 GB.
pub(crate) fn check(device: Device) -> Result<(), Refusal> {
    if device
        .smallest_width_dp
        .is_some_and(|dp| dp < LEAST_WIDTH_DP)
    {
        return Err(Refusal::Narrow);
    }
    if device.memory.is_some_and(|bytes| bytes < LEAST_MEMORY) {
        return Err(Refusal::Memory);
    }
    Ok(())
}

/// The longest the app waits, as it leaves the screen, for the session to report its edit
/// saved: Android may end the process once `Suspended` returns, and waits a few seconds at
/// most for an app to handle it.
pub(crate) const SAVE_WAIT: Duration = Duration::from_secs(2);

/// How often that wait looks.
const SAVE_POLL: Duration = Duration::from_millis(10);

/// How the wait for the edit's save ended ([`wait_for_save`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SaveWait {
    /// Every change sent is on disk.
    Saved,
    /// The write was tried and failed, for this reason.
    Failed(String),
    /// No answer came within the wait.
    Unconfirmed,
}

/// Waits, looking every [`SAVE_POLL`] and at most `limit`, until the edit's write is over:
/// `look` takes in what the session reported and gives whether a write is still awaited
/// and, where the last one failed, why, as the mirror keeps them (`Saving::writing`,
/// `Saving::failed`).
pub(crate) fn wait_for_save(
    limit: Duration,
    mut look: impl FnMut() -> (bool, Option<String>),
) -> SaveWait {
    let until = Instant::now() + limit;
    loop {
        let (writing, failure) = look();
        if !writing {
            return failure.map_or(SaveWait::Saved, SaveWait::Failed);
        }
        if Instant::now() >= until {
            return SaveWait::Unconfirmed;
        }
        std::thread::sleep(SAVE_POLL);
    }
}

#[cfg(test)]
mod tests;
