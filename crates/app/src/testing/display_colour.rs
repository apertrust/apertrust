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
//! `display.profile` names one, its transform built as the app builds it, and a probe
//! transform that shows what it leaves unconverted.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use apertrust_color::display::{DisplayTransform, GRID, Profile};
use apertrust_display::ScreenColour;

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

/// The transform from sRGB to Display P3, as moxcms writes its profile.
pub fn display_p3_transform() -> DisplayTransform {
    let bytes = moxcms::ColorProfile::new_display_p3()
        .encode()
        .expect("moxcms writes it");
    let p3 = Profile::from_icc(&bytes).expect("a profile");
    DisplayTransform::new(&Profile::srgb(), &p3)
        .expect("a transform")
        .expect("one that converts")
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

/// `display` following `screen`, the main window's screen as the system tells it, once its
/// transform is built and swapped in.
pub fn followed_screen(display: &Display, screen: ScreenColour) {
    let (built, waited) = mpsc::channel();
    display.follow_screen(screen, move || {
        let _ = built.send(());
    });
    waited
        .recv_timeout(Duration::from_secs(30))
        .expect("the transform built");
}

/// A transform that takes every colour to black: a frame drawn through it is black
/// wherever it draws, so a colour that reaches the window unconverted shows.
pub fn probe() -> DisplayTransform {
    DisplayTransform::from_cells(vec![[0.0; 3]; GRID * GRID * GRID]).expect("GRID³ cells")
}
