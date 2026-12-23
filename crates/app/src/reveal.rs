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

//! Showing a file or a folder in the platform's file manager: Finder, File Explorer or the
//! desktop's, which the Jobs window, Collections and Settings › Storage ask for, and the words for it, "Show in Finder", "Show in Explorer" or "Show in Files".
//! The command is the base's ([`reveal_command`]); the file manager is started with
//! [`start`], which `Platform::open_url` shares to start `xdg-open` for a link on Linux and
//! the BSDs.

pub use apertrust_base::process::{Reveal, reveal_command};
use apertrust_ui::components::FileManager;

/// Shows `what` in the platform's file manager, started with [`start`].
pub fn reveal(what: &Reveal) {
    let (program, args) = reveal_command(what);
    if let Err(e) = start(program, args) {
        tracing::warn!(target: "pipe", "cannot show the export in the file manager: {e}");
    }
}

/// Starts `program` with `args` and leaves it to its own: the UI thread never waits for it.
/// Its input and output are null, so what it or the program it hands to prints (a browser's
/// own lines) never reaches the app's terminal. A thread of its own reaps it, so it never
/// lingers as a zombie, and logs a failed call; Err where it could not be started.
pub fn start(program: &'static str, args: Vec<std::ffi::OsString>) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || match child.wait() {
        Ok(status) if !status.success() => {
            tracing::warn!(target: "pipe", "{program} failed: {status}");
        }
        Err(e) => tracing::warn!(target: "pipe", "{program} failed: {e}"),
        Ok(_) => {}
    });
    Ok(())
}

/// The platform's file manager, for the button's words.
pub const FILE_MANAGER: FileManager = crate::platform::FILE_MANAGER;
