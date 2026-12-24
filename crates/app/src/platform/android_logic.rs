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

//! What Android's part of the platform module decides with nothing of Android's to ask,
//! built on every platform so that its tests run there too (decision 164): the start's
//! command line read from the intent ([`command_line`]), the flag that names a folder
//! ([`folder_flag`]), the check of the device ([`check`]), the wait for the edit's save as
//! the app leaves the screen ([`wait_for_save`]), the pickers' and another app's URIs
//! mapped to paths ([`documents`], [`opened`]), the soft keyboard's text as egui's events
//! ([`text`]) and a touch the system cancels ended ([`touch`]). Android's own calls are in
//! `android`.

pub(crate) mod documents;
pub(crate) mod opened;
pub(crate) mod text;
pub(crate) mod touch;

use std::ffi::OsString;
use std::time::{Duration, Instant};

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
