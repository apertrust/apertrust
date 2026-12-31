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

//! The Import sheet on Anna's card and what the session tells it there, ready to import,
//! for the tests of the sheet alone and of the app's Import window.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use apertrust_engine::session::library::{
    self, DateTime, ImportPreview, ImportSettings, Places, SourceFile, SourceShot, SourceState,
    Thumbnail,
};
use apertrust_engine::session::{Command, LibraryCommand, LibraryEvent};

use crate::import::{ImportSheet, Source, tool};

/// The listing's number in these tests: the first command the bench sends.
pub(crate) const LISTING: u64 = 1;

/// Anna's settings: Folder and the default folder in her Pictures.
pub(crate) fn settings() -> ImportSettings {
    ImportSettings {
        base_folder: "$(FOLDER.PICTURES)/Apertrust".to_owned(),
        default_folder: "$(FOLDER.PICTURES)/Apertrust".to_owned(),
        subfolder: "$(YEAR)$(MONTH)$(DAY)_$(IMPORT.NAME)".to_owned(),
        job_code: "Wedding".to_owned(),
        places: Places {
            home: Some(PathBuf::from("/Users/anna")),
            pictures: Some(PathBuf::from("/Users/anna/Pictures")),
            desktop: None,
            user_name: "anna".to_owned(),
            open_folder: None,
        },
    }
}

/// The import's day in these tests, 15 November 2026.
pub(crate) fn today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 11, 15).expect("a date")
}

/// The card EOS_DIGITAL, its DCIM as Source chooses it.
pub(crate) fn card() -> Source {
    Source {
        folder: PathBuf::from("/Volumes/EOS_DIGITAL/DCIM"),
        name: "EOS_DIGITAL".to_owned(),
        card: true,
    }
}

/// A raw of the card's `100CANON`, of `size` bytes, on the disk.
pub(crate) fn file(name: &str, size: u64) -> SourceFile {
    SourceFile {
        path: PathBuf::from("100CANON").join(name),
        size,
        modified: Some(UNIX_EPOCH + std::time::Duration::from_secs(1_763_215_320)),
        local: true,
    }
}

/// The photo a thumbnail's answer names for `name` of the card's `100CANON`: its path
/// as the listing has it, as text.
pub(crate) fn thumbnail_of(name: &str) -> String {
    file(name, 0).path.to_string_lossy().into_owned()
}

/// A chunk of the listing numbered `open`.
pub(crate) fn listed(open: u64, files: Vec<SourceFile>, done: bool) -> LibraryEvent {
    LibraryEvent::SourceListed {
        open,
        folder: PathBuf::from("/Volumes/EOS_DIGITAL/DCIM"),
        files,
        done,
        left_out: done.then(Default::default),
    }
}

/// A clock's time on 15 November 2026, at `hour`:`minute`.
pub(crate) fn at(hour: u8, minute: u8) -> DateTime {
    DateTime {
        year: 2026,
        month: 11,
        day: 15,
        hour,
        minute,
        second: 0,
        millisecond: 0,
        offset_minutes: None,
    }
}

/// The capture times of the listing numbered `open`, each by a Canon EOS R5.
pub(crate) fn taken(open: u64, times: &[Option<DateTime>]) -> LibraryEvent {
    let shots = (times.iter())
        .map(|taken| SourceShot {
            taken: *taken,
            make: Some("Canon".to_owned()),
            model: Some("Canon EOS R5".to_owned()),
        })
        .collect();
    LibraryEvent::SourceTaken { open, shots }
}

/// A chunk of the check numbered `check` of the listing numbered `open`: `states` ending at
/// `checked` of `of`.
pub(crate) fn checked(
    open: u64,
    check: u64,
    states: Vec<SourceState>,
    checked: usize,
    of: usize,
) -> LibraryEvent {
    LibraryEvent::SourceChecked {
        open,
        check,
        folders: vec![PathBuf::from("/Users/anna/Pictures/Apertrust")],
        not_answering: Vec::new(),
        states,
        checked,
        of,
        done: checked == of,
    }
}

/// A photo imported before, its copy in the Studio's folder of the trees.
pub(crate) fn before(name: &str) -> SourceState {
    SourceState::ImportedBefore {
        copy: PathBuf::from("/Users/anna/Pictures/Apertrust/20261108_Studio").join(name),
    }
}

/// The Import tool over Anna's settings, on 15 November 2026.
pub(crate) fn anna_s_tool() -> tool::Tool {
    tool::Tool::new(settings()).today(today())
}

/// Anna's tool with the card EOS_DIGITAL her place last used, its DCIM the folder.
pub(crate) fn on_the_card() -> tool::Tool {
    let card = "/Volumes/EOS_DIGITAL";
    anna_s_tool().source(card, &format!("{card}/DCIM"))
}

/// The volumes mounted: the drive Backup, then the card EOS_DIGITAL, as the system lists
/// them.
pub(crate) fn volumes() -> LibraryEvent {
    let volume = |name: &str, card: bool| library::Volume {
        name: name.to_owned(),
        mount_point: PathBuf::from("/Volumes").join(name),
        card,
        removable: true,
        available: 40_000_000_000,
        total: 64_000_000_000,
        id: None,
    };
    LibraryEvent::Volumes {
        volumes: vec![volume("Backup", false), volume("EOS_DIGITAL", true)],
    }
}

/// The subfolders of `folder`, the answer to the `SourceSubfolders` asking for them.
pub(crate) fn subfolders(folder: &str, names: &[&str]) -> LibraryEvent {
    LibraryEvent::SubfoldersOf {
        open: 0,
        folder: PathBuf::from(folder),
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        unreadable: None,
    }
}

/// Where an Import sheet is drawn for these states: this bench, or the app's with Import
/// inside the main window (decision 114).
pub(crate) trait Told {
    /// Hands the sheet `event`, with no frame.
    fn receive(&mut self, event: LibraryEvent);
    /// A frame.
    fn frame(&mut self);
    /// What the sheet sent, in order, each numbered by its place from 1.
    fn sent(&self) -> Vec<Command>;
    /// The number of the sheet's listing, which the session's answers name: the first
    /// command where the sheet alone sends, else as numbered among the app's.
    fn listing(&self) -> u64 {
        LISTING
    }
    /// Hands the sheet `event`, then a frame.
    fn tell(&mut self, event: LibraryEvent) {
        self.receive(event);
        self.frame();
    }
}

/// The Import sheet on the card, Anna's tool on it, as these states start.
pub(crate) fn on_card() -> ImportSheet {
    ImportSheet::with(Some(card()), on_the_card())
}

/// Forty photos of the card, DSCF1001 to DSCF1040 by capture time, the first ten imported
/// before, told to the sheet's listing.
pub(crate) fn forty(harness: &mut impl Told) {
    let files: Vec<SourceFile> = (0..40)
        .map(|i| file(&format!("DSCF{}.RAF", 1001 + i), 30_000_000))
        .collect();
    let listing = harness.listing();
    harness.tell(listed(listing, files, true));
    let times: Vec<Option<DateTime>> = (0..40).map(|i| Some(at(10, i as u8))).collect();
    harness.tell(taken(listing, &times));
    let states = (0..40)
        .map(|i| {
            if i < 10 {
                before(&format!("DSCF{}.RAF", 1001 + i))
            } else {
                SourceState::New
            }
        })
        .collect();
    harness.tell(checked(listing, 1, states, 40, 40));
    harness.frame();
}

/// A preview of `photos` photos into `folders`, each new or with its raws there, 6.2 GB on
/// Macintosh HD's 412 GB free.
pub(crate) fn preview_into(
    folders: &[(&str, Option<usize>)],
    imported_before: usize,
) -> ImportPreview {
    ImportPreview {
        folders: (folders.iter())
            .map(|(folder, there)| library::FolderPreview {
                folder: PathBuf::from(folder),
                photos: 1,
                there: *there,
            })
            .collect(),
        imported_before,
        size: 6_200_000_000,
        free: Some(library::FreeSpace {
            volume: "Macintosh HD".to_owned(),
            available: 412_000_000_000,
            total: 994_000_000_000,
        }),
        ..ImportPreview::default()
    }
}

/// The number of the last `PreviewImport` the bench sent, and the files it asked about.
pub(crate) fn last_preview(harness: &impl Told) -> Option<(u64, usize)> {
    let sent = harness.sent();
    (sent.iter().enumerate())
        .rev()
        .find_map(|(at, command)| match command {
            Command::Library(LibraryCommand::PreviewImport { photos, .. }) => {
                Some((at as u64 + 1, photos.files.len()))
            }
            _ => None,
        })
}

/// The answer to the preview numbered `open`.
pub(crate) fn answer(harness: &mut impl Told, open: u64, preview: ImportPreview) {
    let preview = Box::new(preview);
    harness.tell(LibraryEvent::ImportPreview { open, preview });
}

/// The ready sheet where `harness` draws it.
pub(crate) fn ready_in(harness: &mut impl Told) {
    harness.tell(volumes());
    harness.tell(subfolders("/Volumes/EOS_DIGITAL", &["DCIM", "MISC"]));
    forty(harness);
    for i in 0..40u8 {
        // A small gradient, a little different for each photo.
        let pixels: Vec<u8> = (0..12u8)
            .flat_map(|p| [40 + 4 * i, 90 + 8 * (p % 4), 140 - 2 * i, 255])
            .collect();
        let image = Thumbnail {
            width: 4,
            height: 3,
            pixels: Arc::from(pixels),
        };
        let photo = thumbnail_of(&format!("DSCF{}.RAF", 1001 + u32::from(i)));
        let thumbnail = LibraryEvent::Thumbnail {
            open: harness.listing(),
            photo,
            size: 256,
            image: Some(image),
        };
        harness.receive(thumbnail);
    }
    let (open, _) = last_preview(harness).expect("asked at opening");
    let wedding = "/Users/anna/Pictures/Apertrust/20261115_Wedding";
    answer(harness, open, preview_into(&[(wedding, None)], 0));
}
