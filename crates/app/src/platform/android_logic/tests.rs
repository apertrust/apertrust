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

use super::*;

fn line(parts: &[&str]) -> Vec<OsString> {
    parts.iter().map(OsString::from).collect()
}

#[test]
fn the_args_extra_is_split_at_spaces_its_quotes_keeping_a_part_whole() {
    assert_eq!(
        command_line("-d perf /sdcard/Download/x.ARW"),
        line(&["-d", "perf", "/sdcard/Download/x.ARW"])
    );
    assert_eq!(
        command_line("  \"/sdcard/My photos/x.ARW\"  -d 'all' "),
        line(&["/sdcard/My photos/x.ARW", "-d", "all"])
    );
    assert_eq!(command_line("''"), line(&[""]));
    assert!(command_line("   ").is_empty());
}

#[test]
fn a_flag_naming_a_folder_is_refused_on_android() {
    assert_eq!(folder_flag(&line(&["-d", "perf", "/sdcard/x.ARW"])), None);
    assert_eq!(
        folder_flag(&line(&["/sdcard/x.ARW", "--user-data-dir", "/sdcard"])),
        Some("--user-data-dir")
    );
    assert_eq!(
        folder_flag(&line(&["--cachedir=/sdcard/cache"])),
        Some("--cachedir")
    );
    assert_eq!(
        folder_flag(&line(&["--configdir", "x"])),
        Some("--configdir")
    );
}

#[test]
fn a_phone_or_a_device_with_too_little_memory_is_refused() {
    let tablet = Device {
        smallest_width_dp: Some(800),
        memory: Some(11 << 30),
    };
    assert_eq!(check(tablet), Ok(()));
    let phone = Device {
        smallest_width_dp: Some(411),
        ..tablet
    };
    assert_eq!(check(phone), Err(Refusal::Narrow));
    // What an 8 GB tablet reports passes; a 6 GB one's does not.
    let eight = Device {
        memory: Some(7_600_000_000),
        ..tablet
    };
    assert_eq!(check(eight), Ok(()));
    let six = Device {
        memory: Some(5_700_000_000),
        ..tablet
    };
    assert_eq!(check(six), Err(Refusal::Memory));
    // Exactly at the bars passes; nothing read refuses nothing.
    let least = Device {
        smallest_width_dp: Some(LEAST_WIDTH_DP),
        memory: Some(LEAST_MEMORY),
    };
    assert_eq!(check(least), Ok(()));
    let unread = Device {
        smallest_width_dp: None,
        memory: None,
    };
    assert_eq!(check(unread), Ok(()));
}

/// The wait as the app leaves the screen: over as soon as the edit is reported saved,
/// looking again until it is; bounded where it never is.
#[test]
fn the_wait_for_the_save_ends_once_saved_or_at_its_limit() {
    let mut looks = 0;
    let ended = wait_for_save(SAVE_WAIT, || {
        looks += 1;
        (looks < 3, None)
    });
    assert_eq!(ended, SaveWait::Saved);
    assert_eq!(looks, 3);
    let started = Instant::now();
    let limit = Duration::from_millis(50);
    assert_eq!(wait_for_save(limit, || (true, None)), SaveWait::Unconfirmed);
    assert!(started.elapsed() >= limit && started.elapsed() < SAVE_WAIT);
}

/// A write that failed ends the wait too, as the mirror clears what it awaited, but is
/// told apart from one saved, with the failure's reason.
#[test]
fn the_wait_tells_a_failed_write_from_a_saved_one() {
    let failed = || (false, Some("No space left on device".to_owned()));
    assert_eq!(
        wait_for_save(SAVE_WAIT, failed),
        SaveWait::Failed("No space left on device".to_owned())
    );
}
