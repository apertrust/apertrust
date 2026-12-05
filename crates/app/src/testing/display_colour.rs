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

//! Display colour's fixtures (decision 26): a display's ICC profile written as a file, as
//! `display.profile` names one, and its transform built as the app builds it.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use crate::display_colour::Display;

/// Display P3's ICC profile, as moxcms writes it, written into `folder`: no profile file is
/// committed.
pub fn display_p3(folder: &Path) -> PathBuf {
    let bytes = moxcms::ColorProfile::new_display_p3()
        .encode()
        .expect("moxcms writes it");
    let path = folder.join("Display P3.icc");
    std::fs::write(&path, bytes).expect("the profile written");
    path
}

/// `display` following `profile`, `display.profile`'s value, once its transform is built
/// and swapped in.
pub fn followed(display: &Display, profile: &str) {
    let (built, waited) = mpsc::channel();
    display.follow(profile, move || {
        let _ = built.send(());
    });
    waited
        .recv_timeout(Duration::from_secs(30))
        .expect("the transform built");
}
