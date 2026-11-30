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

//! The disk cache's folder, its limit and the raw thumbnails setting.

use super::*;

/// A cache folder that cannot be created or written is warned of once, as the app
/// starts, and the app runs with no disk cache; one that can is created (decision 76).
#[test]
fn a_cache_folder_that_cannot_be_written_is_warned_of_once_and_left_out() {
    let folder = std::env::temp_dir().join(format!("apertrust-app-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // A file where the cache folder should be, on every platform.
    let file = folder.join("cache");
    std::fs::write(&file, b"").unwrap();
    let (kept, dispatch, _serial) = crate::testing::kept(Some(&[]));
    let cache = tracing::dispatcher::with_default(&dispatch, || open_cache(&file));
    assert!(cache.is_none());
    let read = kept.read(&mut Default::default());
    let warnings: Vec<&str> = read
        .lines
        .iter()
        .map(|line| line.text())
        .filter(|text| text.contains("cache folder"))
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("warning:"), "{warnings:?}");
    assert!(warnings[0].contains(&file.display().to_string()));

    let made = folder.join("made");
    let cache = open_cache(&made).expect("a cache folder that can be written");
    assert_eq!(cache.folder(), made);
    assert!(made.is_dir());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The session is given the cache's limit again only where Settings changed it: lowered,
/// turned off, or reset to its default.
#[test]
fn the_cache_s_limit_is_sent_again_only_when_it_changes() {
    let folder = crate::testing::settings::Folder::new("cache-limit");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let mut last = keeper.cache_limit();
    assert_eq!(last, Limit::Bytes(4_000_000_000));
    let mut set = |id, value: Option<toml::Value>| {
        keeper.apply(&settings, id, value.as_ref());
        keeper.cache_limit()
    };
    let lowered = set("cache.limit", Some(2.0.into()));
    assert_eq!(
        changed(&mut last, lowered),
        Some(Limit::Bytes(2_000_000_000))
    );
    let same = set("cache.limit", Some(2.0.into()));
    assert_eq!(changed(&mut last, same), None);
    let off = set("cache.limited", Some(false.into()));
    assert_eq!(changed(&mut last, off), Some(Limit::Unlimited));
    let on = set("cache.limited", None);
    assert_eq!(changed(&mut last, on), Some(Limit::Bytes(2_000_000_000)));
    let reset = set("cache.limit", None);
    assert_eq!(changed(&mut last, reset), Some(Limit::Bytes(4_000_000_000)));
    assert_eq!(last, Limit::Bytes(4_000_000_000));
}

/// The thumbnails' setting is read from the engine's settings, darktable's never by
/// default, and sent again only when Settings changes it.
#[test]
fn the_raw_thumbnails_setting_is_sent_again_only_when_it_changes() {
    let folder = crate::testing::settings::Folder::new("raw-thumbnails");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let mut last = keeper.raw_thumbnails();
    assert_eq!(last, RawThumbnails::Never);
    let mut set = |value: Option<toml::Value>| {
        keeper.apply(&settings, "library.raw_thumbnails_from", value.as_ref());
        keeper.raw_thumbnails()
    };
    let p720 = set(Some("720p".into()));
    assert_eq!(changed(&mut last, p720), Some(RawThumbnails::P720));
    let same = set(Some("720p".into()));
    assert_eq!(changed(&mut last, same), None);
    let reset = set(None);
    assert_eq!(changed(&mut last, reset), Some(RawThumbnails::Never));
}

/// A limit Settings changed is sent, then the sizes asked again, so Storage's total and
/// limit agree; the same limit sends nothing.
#[test]
fn a_changed_limit_asks_for_the_sizes_again() {
    let mut last = Limit::Bytes(4_000_000_000);
    let lowered = Limit::Bytes(2_000_000_000);
    assert_eq!(
        cache_commands(&mut last, lowered),
        [
            Command::Cache(CacheCommand::Limit(lowered)),
            Command::Cache(CacheCommand::Sizes),
        ]
    );
    assert_eq!(cache_commands(&mut last, lowered), []);
    assert_eq!(
        cache_commands(&mut last, Limit::Unlimited),
        [
            Command::Cache(CacheCommand::Limit(Limit::Unlimited)),
            Command::Cache(CacheCommand::Sizes),
        ]
    );
}
