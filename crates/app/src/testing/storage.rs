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

//! A view of the disk cache as Settings › Storage shows it.

use std::path::PathBuf;

use apertrust_base::cache::{Cache, CacheEvent, LIBRARIES, Limit, THUMBNAILS};
use apertrust_ui::components::FileManager;

use crate::storage::{Chosen, Folder, Folders, View};

/// The person's home in the tests' folders.
pub(crate) const HOME: &str = "/Users/anna";

/// The folders as an app started with none named would have them on a Mac.
pub(crate) fn folders() -> Folders {
    Folders {
        user_data: Some(Folder {
            path: PathBuf::from("/Users/anna/Library/Application Support/Apertrust"),
            chosen: Chosen::Platform,
        }),
        cache: Some(Folder {
            path: PathBuf::from("/Users/anna/Library/Caches/Apertrust"),
            chosen: Chosen::Flag("--cache-dir"),
        }),
        home: Some(PathBuf::from(HOME)),
        file_manager: FileManager::Finder,
    }
}

/// The sizes of a cache of twelve thumbnails of 10 kB and one library's cache of 5 kB,
/// within the default limit, as the session answers them.
pub(crate) fn sizes() -> CacheEvent {
    // A folder of each call's own, as the tests run at once.
    static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("apertrust-app-storage-{}-{call}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    let cache = Cache::open(&folder);
    for slot in 0u8..12 {
        cache
            .write(THUMBNAILS, &[slot], b"v", &[0; 10_000])
            .unwrap();
    }
    let library = cache.kind_folder(LIBRARIES).join("0f3a");
    std::fs::create_dir_all(&library).unwrap();
    std::fs::write(library.join("index"), [0; 5_000]).unwrap();
    let sizes = cache.walk(&|| false).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    CacheEvent::sizes(sizes, Limit::Bytes(4_000_000_000))
}

/// The page as Settings shows it with [`sizes`].
pub(crate) fn sample() -> View {
    View {
        folders: folders(),
        cache: Some(sizes()),
        clearing: Vec::new(),
        refused: None,
    }
}
