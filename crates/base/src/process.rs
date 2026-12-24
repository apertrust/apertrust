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

//! Other programs as the system starts them, and what one process hands another (decision
//! 164): a file shown in the platform's file manager, a program started with no console
//! window of its own, an argument's length as the system counts it on a command line, a
//! path's or an argument's bytes as the platform keeps them, and whether the file manager
//! starts a program once for each file it opens. The platform's part of each is in the
//! base's `platform` module; what is the same everywhere is here.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::PathBuf;
use std::process::Command;

use crate::platform;

/// What the file manager shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reveal {
    /// A file, selected in its folder.
    File(PathBuf),
    /// A folder, opened.
    Folder(PathBuf),
}

/// The program and arguments that show `what` in the platform's file manager: Finder's
/// `open`, File Explorer, or the desktop's through `xdg-open`, which opens a file's folder,
/// since it selects nothing.
pub fn reveal_command(what: &Reveal) -> (&'static str, Vec<OsString>) {
    let (file, path) = match what {
        Reveal::File(path) => (true, path),
        Reveal::Folder(path) => (false, path),
    };
    // Absolute, so a name that starts with `-` is never read as an option.
    let path = &std::path::absolute(path).unwrap_or_else(|_| path.clone());
    platform::file_manager(path, file)
}

/// Has `command` start its program with no console window of its own, as a script started
/// on Windows would otherwise open; elsewhere nothing.
pub fn no_window(command: &mut Command) {
    platform::no_window(command);
}

/// The characters `argument` takes on a command line: on Windows its UTF-16 units, as
/// `CreateProcess` counts them; elsewhere, where the system counts no characters, its
/// characters, a name that is not UTF-8 counted as its lossy text.
pub fn argument_length(argument: &OsStr) -> usize {
    platform::argument_length(argument)
}

/// `text`'s bytes as the platform keeps them, for another process to read back with
/// [`os_string`]: Unix's bytes, Windows' UTF-16 units, each little-endian.
pub fn os_bytes(text: &OsStr) -> Vec<u8> {
    platform::os_bytes(text)
}

/// The text [`os_bytes`] gave `bytes` for; on Windows an error for an odd number of bytes.
pub fn os_string(bytes: Vec<u8>) -> io::Result<OsString> {
    platform::os_string(bytes)
}

/// Whether the file manager starts a program once for each file it is asked to open with
/// it, as Windows' Explorer does, rather than once for all of them.
pub const ONE_START_PER_FILE: bool = platform::ONE_START_PER_FILE;

#[cfg(test)]
mod tests;
