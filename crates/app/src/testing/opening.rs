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

//! The fixtures of opening that other modules' tests use too: the commands sent and the
//! library's events as a folder opens, and a folder open with its photo.

use std::path::{Path, PathBuf};

use apertrust_engine::session::library::{EditState, Source};
use apertrust_engine::session::{Command, Event, LibraryCommand, LibraryEvent};

use crate::mirror::Mirror;
use crate::opening::{Remembered, open_folder, open_listed};
use crate::testing::paths::rooted;
use crate::{recents, zoom};

/// The library command that tells the session the photos at `paths` opened alone.
pub(crate) fn told_alone(paths: &[PathBuf]) -> Command {
    Command::Library(LibraryCommand::Open(Source::Photos(paths.to_vec())))
}

/// The view a way in tells the session: Fit ([`fit_view`](crate::opening::fit_view)).
pub(crate) fn fitted() -> Command {
    Command::View(zoom::Zoomed::FIT.view())
}

/// A list of the commands sent, numbered from 1, and what sends to it.
pub(crate) fn sender(sent: &mut Vec<Command>) -> impl FnMut(Command) -> u64 + '_ {
    |command| {
        sent.push(command);
        sent.len() as u64
    }
}

/// The zoom of a route that fits it or keeps it, where the test looks at the rest:
/// 100% off the middle.
pub(crate) fn any_zoom() -> zoom::Zoomed {
    zoom::Zoomed {
        scale: zoom::Scale::Factor(1.0),
        centre: [0.3, 0.7],
    }
}

pub(crate) fn listed(open: u64, names: &[&str], done: bool) -> Event {
    let cell = |name: &&str| apertrust_engine::session::library::Photo {
        name: (*name).to_owned(),
        size: 1,
        modified: None,
        edit: EditState::None,
        rating: Default::default(),
        fields: Default::default(),
    };
    let photos = names.iter().map(cell).collect();
    Event::Library(LibraryEvent::Listed { open, photos, done })
}

pub(crate) fn folder_opened(open: u64, folder: &Path) -> Event {
    Event::Library(LibraryEvent::Opened {
        open,
        name: folder.file_name().unwrap().to_string_lossy().into_owned(),
        folder: folder.to_owned(),
        card: None,
    })
}

/// The folder `AT` open with `R0001176.DNG` active, opening as a click in the
/// Browser opens it, its subfolders `New 1`, empty, and `Day 2`.
pub(crate) fn at_with_its_photo() -> (Mirror, Vec<Command>, Remembered, PathBuf) {
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let at = rooted("/photos/AT");
    open_folder(at.clone(), &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &at));
    m.apply(listed(1, &["R0001175.DNG", "R0001176.DNG"], true));
    open_listed(at.join("R0001176.DNG"), &mut m, &mut sender(&mut sent));
    let mut remembered = Remembered::default();
    remembered.remember(&m);
    (m, sent, remembered, at)
}

/// What was open last: the root `/photos/Wedding`, with the folder of its tree and the
/// photo given.
pub(crate) fn kept_last(folder: Option<&str>, photo: Option<&str>) -> recents::Last {
    let root = rooted("/photos/Wedding");
    recents::Last {
        kind: recents::OpenKind::Folder,
        folder: folder.map(|folder| root.join(folder)),
        path: root,
        photo: photo.map(str::to_owned),
    }
}

pub(crate) fn last(photo: Option<&str>) -> recents::Last {
    kept_last(None, photo)
}
