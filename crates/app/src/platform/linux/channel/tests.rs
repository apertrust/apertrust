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

//! What Linux's channel alone does: a socket's name still taken, a hand-off sent whole whose
//! answer never comes, one deadline over the whole hand-off, another user's server and
//! client, and a snap's prefix.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use apertrust_base::folders::instance::{LOCK, Lock, try_lock};

use super::own_user;
use crate::instance::{Answer, Handler, Start, channel, start_as};
use crate::testing::instance::{Fixture, photo, second, taking};

/// A start whose channel's name is still taken, as by the instance before it while it
/// ends, tries again until it is free, for 2 s at most, then serves it.
#[test]
fn a_name_still_taken_is_tried_again() {
    let fixture = Fixture::new("taken-name");
    let address = super::address(&channel::hash(&fixture.canonical()), own_user()).unwrap();
    let before = std::os::unix::net::UnixListener::bind_addr(&address).unwrap();
    let let_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(before);
    });
    let began = Instant::now();
    let Start::Instance(instance) = second(&fixture, photo()) else {
        panic!("not the instance");
    };
    assert!(began.elapsed() >= Duration::from_millis(300));
    let_go.join().unwrap();
    assert!(matches!(second(&fixture, photo()), Start::Taken));
    drop(instance);
}

/// An instance of the test's own on `fixture`, in this process: the lock held, the
/// socket of `user`'s name served by `serve` for each connection, what each served
/// sent on the receiver it gives. Its thread runs until the test process ends.
fn fake_instance(
    fixture: &Fixture,
    user: u32,
    serve: fn(&mut channel::Stream) -> usize,
) -> (File, mpsc::Receiver<usize>) {
    let Lock::Taken(lock) = try_lock(&fixture.user_data.join(LOCK)) else {
        panic!("not locked");
    };
    let address = super::address(&channel::hash(&fixture.canonical()), user).unwrap();
    let listener = std::os::unix::net::UnixListener::bind_addr(&address).unwrap();
    let (served, each) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let _ = served.send(serve(&mut stream.unwrap()));
        }
    });
    (lock, each)
}

/// The instance's greeting, as it writes it.
fn greeting() -> Vec<u8> {
    let mut hello = Vec::new();
    let fields = [
        channel::MAGIC.to_vec(),
        channel::FORMAT.to_le_bytes().to_vec(),
        1u32.to_le_bytes().to_vec(),
    ];
    channel::write_frame(&mut hello, &fields).unwrap();
    hello
}

/// A hand-off sent whole whose answer never comes is not sent again: the start ends,
/// saying it cannot tell whether it was taken.
#[test]
fn a_hand_off_sent_whole_is_never_sent_again() {
    use std::io::Write as _;
    let fixture = Fixture::new("unanswered");
    let (_lock, served) = fake_instance(&fixture, own_user(), |stream| {
        stream.write_all(&greeting()).unwrap();
        channel::read_frame(stream).map_or(0, |fields| fields.len())
    });
    let Start::Ended(why) = second(&fixture, photo()) else {
        panic!("not ended");
    };
    assert!(why.contains("answer did not come"), "{why}");
    assert!(served.recv_timeout(channel::RETRY).unwrap() > 0, "sent");
    assert!(served.try_recv().is_err(), "sent once");
}

/// The two seconds bound the whole hand-off, not each read: an instance that greets a
/// byte at a time, each well inside the limit, is given up on once they have passed.
#[test]
fn one_deadline_bounds_the_whole_hand_off() {
    use std::io::Write as _;
    let fixture = Fixture::new("slow");
    let (_lock, _served) = fake_instance(&fixture, own_user(), |stream| {
        for byte in greeting() {
            if stream.write_all(&[byte]).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        0
    });
    let began = Instant::now();
    let Start::Ended(why) = second(&fixture, photo()) else {
        panic!("not ended");
    };
    assert!(why.contains("not answering"), "{why}");
    let took = began.elapsed();
    assert!(
        took >= channel::RETRY && took < channel::RETRY + Duration::from_secs(1),
        "{took:?}"
    );
}

/// A second start sends nothing to a server of another user: here one whose name is
/// that user's, run by this one, which its credentials give away.
#[test]
fn a_second_start_sends_nothing_to_another_user() {
    let fixture = Fixture::new("other");
    let other = own_user().wrapping_add(1);
    let (_lock, served) = fake_instance(&fixture, other, |stream| {
        let mut received = Vec::new();
        let _ = stream.read_to_end(&mut received);
        received.len()
    });
    let Start::Ended(why) = start_as(&fixture.user_data, photo, taking(), other) else {
        panic!("sent");
    };
    assert!(why.contains("another user's"), "{why}");
    // Connected, then closed with nothing written.
    assert_eq!(served.recv_timeout(channel::RETRY), Ok(0));
}

/// The instance drops a connection from another user unanswered: here an instance that
/// takes only another user's, reached by this one.
#[test]
fn the_instance_drops_another_user_s_connection() {
    let fixture = Fixture::new("peer");
    let other = own_user().wrapping_add(1);
    let asked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let noted = Arc::clone(&asked);
    let handler: Handler = Arc::new(move |_| {
        noted.store(true, std::sync::atomic::Ordering::SeqCst);
        Answer::Taken
    });
    let Start::Instance(instance) = start_as(&fixture.user_data, photo, handler, other) else {
        panic!("not the instance");
    };
    let address = super::address(&channel::hash(&fixture.canonical()), other).unwrap();
    let mut stream = std::os::unix::net::UnixStream::connect_addr(&address).unwrap();
    stream.set_read_timeout(Some(channel::RETRY)).unwrap();
    let mut greeting = Vec::new();
    assert_eq!(stream.read_to_end(&mut greeting).unwrap(), 0, "no greeting");
    assert!(!asked.load(std::sync::atomic::Ordering::SeqCst));
    drop(instance);
}

/// Outside a snap the abstract name is `apertrust-<uid>-<hash>`; inside one, with
/// `SNAP_INSTANCE_NAME` set and not empty, it sits under the snap's own prefix.
#[test]
fn a_snap_instance_name_prefixes_the_socket_name() {
    use super::name;
    let path = Path::new("/home/ana/.config/apertrust");
    let plain = format!("apertrust-1000-{}", channel::hash(path));
    assert_eq!(name(&channel::hash(path), 1000, None), plain);
    assert_eq!(name(&channel::hash(path), 1000, Some("")), plain);
    assert_eq!(
        name(&channel::hash(path), 1000, Some("apertrust")),
        format!("snap.apertrust.{plain}")
    );
    assert_eq!(
        name(&channel::hash(path), 1000, Some("apertrust-nightly")),
        format!("snap.apertrust-nightly.{plain}")
    );
}
