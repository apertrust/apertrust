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

//! What Windows and Linux share of the second start (decision 89): a second start, in a
//! process of its own, hands its files to the instance through the channel, which refuses
//! the flags for one run and another format, gives up on an instance not answering, and
//! is the next instance's once released or killed.

use std::time::Instant;

use crate::instance::{Answer, HandOff, Start, channel};
use crate::platform::channel::own_user;
use crate::testing::instance::{Fixture, end, line, photo, second, spawn};

/// The first start is the instance; a second, in another process, hands it its
/// arguments and working folder, and is taken.
#[test]
fn a_second_start_is_taken() {
    let fixture = Fixture::new("taken");
    let (child, mut out) = spawn("serve", &fixture);
    assert!(matches!(second(&fixture, photo()), Start::Taken));
    assert_eq!(
        line(&mut out, "got"),
        r#"got ["IMG_2041.ARW"] in "/photos""#
    );
    end(child);
}

/// A start with `--conf` while the instance runs is refused, saying so; and one naming
/// another cache folder; the instance's own cache folder is taken.
#[test]
fn a_start_with_flags_for_one_run_is_refused() {
    let fixture = Fixture::new("refused");
    let (child, mut out) = spawn("serve", &fixture);
    let conf = HandOff {
        one_run: vec!["--conf".into(), "ui.theme=light".into()],
        ..photo()
    };
    let Start::Ended(why) = second(&fixture, conf) else {
        panic!("not refused");
    };
    assert!(why.contains("already running"), "{why}");
    assert!(why.contains("--conf ui.theme=light"), "{why}");
    let other = HandOff {
        cache: Some(fixture.root.join("elsewhere")),
        ..photo()
    };
    let Start::Ended(why) = second(&fixture, other) else {
        panic!("not refused");
    };
    assert!(why.contains("--cache-dir"), "{why}");
    let own = HandOff {
        cache: Some(fixture.user_data.join("cache")),
        ..photo()
    };
    assert!(matches!(second(&fixture, own), Start::Taken));
    line(&mut out, "got");
    end(child);
}

/// A start that finds the lock held and no channel tries for two seconds, then says
/// the instance is not answering.
#[test]
fn a_second_start_with_no_answer_gives_up() {
    let fixture = Fixture::new("silent");
    let (child, _out) = spawn("hold", &fixture);
    let began = Instant::now();
    let Start::Ended(why) = second(&fixture, photo()) else {
        panic!("not ended");
    };
    assert!(why.contains("not answering"), "{why}");
    assert!(began.elapsed() >= channel::RETRY, "{:?}", began.elapsed());
    end(child);
}

/// Another build's format is refused, saying another version runs.
#[test]
fn another_format_is_refused() {
    let fixture = Fixture::new("format");
    let (child, _out) = spawn("serve", &fixture);
    let attempted = channel::attempt(
        &fixture.canonical(),
        &photo(),
        channel::FORMAT + 1,
        own_user(),
        Instant::now() + channel::RETRY,
    );
    let channel::Attempt::Answered(Answer::Refused(why)) = attempted else {
        panic!("not refused: {attempted:?}");
    };
    assert!(why.contains("another version"), "{why}");
    end(child);
}

/// An instance killed leaves nothing behind but its lock file, which the system has
/// unlocked: the next start is the instance, and serves at once.
#[test]
fn a_killed_instance_leaves_the_folder_to_the_next_start() {
    let fixture = Fixture::new("killed");
    let (mut child, _out) = spawn("serve", &fixture);
    child.kill().unwrap();
    child.wait().unwrap();
    let Start::Instance(instance) = second(&fixture, photo()) else {
        panic!("not the instance");
    };
    assert!(matches!(second(&fixture, photo()), Start::Taken));
    drop(instance);
}

/// Restart now's release leaves the folder to the next start, which becomes the
/// instance; until then a start on it is a second start, taken through the channel.
#[test]
fn a_released_instance_leaves_the_folder_to_the_next_start() {
    let fixture = Fixture::new("release");
    let Start::Instance(first) = second(&fixture, photo()) else {
        panic!("not the instance");
    };
    let next = second(&fixture, photo());
    assert!(matches!(next, Start::Taken));
    first.release();
    let Start::Instance(next) = second(&fixture, photo()) else {
        panic!("not the instance");
    };
    drop(next);
}
