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

use std::io::Read as _;

use super::*;
use crate::testing::instance::{Fixture, ROLE, ROOT, photo, printing, second};

/// A process of the app's tests, the instance or the lock's holder, as another test
/// starts it: nothing without its role, so it passes as a test of its own. Never a
/// window: it takes the lock, serves or not, says it is ready and runs until its
/// stdin closes.
#[test]
fn instance_process() {
    let (Some(role), Some(root)) = (std::env::var_os(ROLE), std::env::var_os(ROOT)) else {
        return;
    };
    let root = PathBuf::from(root);
    let fixture = Fixture {
        user_data: root.join("u"),
        root,
    };
    let held = if role == "serve" {
        let cache = fixture.user_data.join("cache");
        let handler = printing(cache, fixture.canonical());
        match start(&fixture.user_data, HandOff::default, handler) {
            Start::Instance(instance) => Some(instance),
            _ => panic!("not the instance"),
        }
    } else {
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(fixture.user_data.join(LOCK))
            .unwrap();
        lock.try_lock().unwrap();
        std::mem::forget(lock);
        None
    };
    println!("ready");
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    drop(held);
    // The fixture is the starting test's to remove.
    std::mem::forget(fixture);
}

/// Restart now's release leaves the folder to the next start, which becomes the
/// instance; until then a start on it is a second start, taken where there is a
/// channel, refused on macOS.
#[test]
fn a_released_instance_leaves_the_folder_to_the_next_start() {
    let fixture = Fixture::new("release");
    let Start::Instance(first) = second(&fixture, photo()) else {
        panic!("not the instance");
    };
    let next = second(&fixture, photo());
    if cfg!(any(windows, target_os = "linux")) {
        assert!(matches!(next, Start::Taken));
    } else {
        assert!(matches!(next, Start::Ended(_)));
    }
    first.release();
    let Start::Instance(next) = second(&fixture, photo()) else {
        panic!("not the instance");
    };
    drop(next);
}

/// The lock file holds nothing, the channel's name included.
#[test]
fn the_lock_file_holds_nothing() {
    let fixture = Fixture::new("empty");
    let Start::Instance(instance) = second(&fixture, photo()) else {
        panic!("not the instance");
    };
    let held = std::fs::read(fixture.user_data.join(LOCK)).unwrap();
    assert!(held.is_empty(), "{held:?}");
    drop(instance);
}

/// An exchange is waited for no later than its deadline, whatever its reads do, as on
/// Windows' pipe, which has no timeouts: given up as unsent while nothing was being
/// sent, its thread then sending nothing, or sent without an answer; a quick one gives
/// its answer.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn an_exchange_is_waited_for_no_later_than_its_deadline() {
    use channel::{Failed, within};
    let slow = Duration::from_secs(5);
    let limit = Duration::from_millis(300);
    let began = Instant::now();
    let (late, told) = mpsc::channel();
    let greeting = within(began + limit, move |turn| {
        std::thread::sleep(limit * 2);
        let _ = late.send(turn.send());
        Ok(Answer::Taken)
    });
    assert!(matches!(greeting, Err(Failed::Unsent)), "{greeting:?}");
    assert!(began.elapsed() < limit + Duration::from_millis(250));
    let sent = told.recv_timeout(Duration::from_secs(2));
    assert_eq!(sent, Ok(false), "nothing sent once given up");
    let began = Instant::now();
    let answer = within(began + limit, move |turn| {
        assert!(turn.send());
        std::thread::sleep(slow);
        Ok(Answer::Taken)
    });
    assert!(matches!(answer, Err(Failed::Unconfirmed(_))), "{answer:?}");
    let quick = within(Instant::now() + limit, |_| Ok(Answer::Taken));
    assert!(matches!(quick, Ok(Answer::Taken)));
}

/// Release waits for the threads serving starts, for a while at most: those that end
/// in time are joined, one that never would is left behind at the deadline.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn release_waits_for_the_starts_served_for_a_while() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let ended = Arc::new(AtomicBool::new(false));
    let ending = Arc::clone(&ended);
    let quick = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        ending.store(true, Ordering::Release);
    });
    let stuck = std::thread::spawn(|| std::thread::sleep(Duration::from_secs(30)));
    let began = Instant::now();
    channel::wait_for(vec![quick, stuck], began + Duration::from_millis(400));
    assert!(ended.load(Ordering::Acquire), "the quick one waited for");
    let took = began.elapsed();
    assert!(
        took >= Duration::from_millis(400) && took < Duration::from_secs(2),
        "{took:?}"
    );
    let began = Instant::now();
    channel::wait_for(Vec::new(), began + Duration::from_secs(5));
    assert!(
        began.elapsed() < Duration::from_millis(100),
        "nothing to wait for"
    );
}

/// Every field of a hand-off comes through, a path that is not UTF-8 among them on
/// Linux; another format is told by its first two fields alone.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn a_hand_off_comes_through_whole() {
    use channel::{
        MOST_FIELDS, Request, answer_fields, answer_of, hand_off_of, read_frame, request_fields,
        write_frame,
    };
    #[cfg(unix)]
    let odd: OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'a', 0xff]);
    #[cfg(not(unix))]
    let odd: OsString = "ä".into();
    let hand_off = HandOff {
        arguments: vec!["-d".into(), "gpu".into(), odd.clone(), "".into()],
        folder: PathBuf::from(odd),
        token: Token {
            wayland: Some("token".into()),
            x11: None,
        },
        one_run: vec!["-d".into(), "gpu".into()],
        cache: Some(PathBuf::from("/cache")),
    };
    let mut wire = Vec::new();
    write_frame(&mut wire, &request_fields(&hand_off, channel::FORMAT)).unwrap();
    let fields = read_frame(&mut wire.as_slice()).unwrap();
    let Request::HandOff(read) = hand_off_of(&fields).unwrap() else {
        panic!("another format");
    };
    assert_eq!(read, hand_off);
    let other = request_fields(&hand_off, channel::FORMAT + 1);
    assert!(matches!(hand_off_of(&other[..2]), Ok(Request::OtherFormat)));
    assert!(hand_off_of(&[b"nonsense".to_vec()]).is_err());
    for answer in [Answer::Taken, Answer::Refused("why".into())] {
        assert_eq!(answer_of(&answer_fields(&answer)).unwrap(), answer);
    }
    let mut huge = (MOST_FIELDS + 1).to_le_bytes().to_vec();
    huge.extend([0; 8]);
    assert!(read_frame(&mut huge.as_slice()).is_err());
}

/// A closed inbox takes nothing more, and gives back what came before it closed.
#[test]
fn a_closed_inbox_takes_nothing_more() {
    let (post, inbox) = mailbox();
    let open = |name: &str| post.open(paths(&[name]), Token::default());
    assert!(open("a").is_some());
    let left = inbox.close();
    assert!(
        matches!(&left[..], [Arrival::Open { paths: given, .. }] if *given == paths(&["a"])),
        "{left:?}"
    );
    assert!(open("b").is_none());
    assert!(inbox.take().is_empty());
}

/// The arrivals' times keep the inbox's order, however many threads post at once and
/// however they interleave: each is taken as its arrival joins the queue, so the join
/// on Windows never sees a later arrival before an earlier one.
#[test]
fn arrival_times_keep_the_inbox_s_order() {
    let (post, inbox) = mailbox();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let post = post.clone();
            std::thread::spawn(move || {
                for _ in 0..200 {
                    assert!(post.open(paths(&["a"]), Token::default()).is_some());
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    let times: Vec<Instant> = inbox
        .take()
        .into_iter()
        .map(|arrival| match arrival {
            Arrival::Open { at, .. } => at,
            Arrival::Refused { .. } => panic!("refused"),
        })
        .collect();
    assert_eq!(times.len(), 1600);
    assert!(times.is_sorted(), "out of the queue's order");
}

/// The flags for one run are refused, all of them; the cache folder only where it is
/// another than the instance's.
#[test]
fn the_flags_for_one_run_are_refused() {
    let cache = Path::new("/home/ana/.cache/apertrust");
    assert_eq!(refused(&photo(), cache), None);
    let safe = HandOff {
        one_run: vec!["--safe-mode".into()],
        ..photo()
    };
    assert_eq!(refused(&safe, cache), Some(vec!["--safe-mode".into()]));
    let same = HandOff {
        cache: Some(cache.to_owned()),
        ..photo()
    };
    assert_eq!(refused(&same, cache), None);
    let other = HandOff {
        cache: Some("/elsewhere".into()),
        one_run: vec!["-d".into(), "gpu".into()],
        ..photo()
    };
    let flags = refused(&other, cache).unwrap();
    assert_eq!(flags_line(&flags), "-d gpu --cache-dir /elsewhere");
}

/// The hash is BLAKE3's first 16 hex digits over the canonical path, the same for every
/// way of writing the folder.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn the_hash_is_of_the_canonical_path() {
    use channel::hash;
    let path = Path::new("/home/ana/.config/apertrust");
    let digest = blake3::hash(b"/home/ana/.config/apertrust").to_hex();
    assert_eq!(hash(path), digest[..16]);
    assert_eq!(hash(path).len(), 16);
    let fixture = Fixture::new("hash");
    let roundabout = fixture.user_data.join("..").join("u");
    let canonical = std::fs::canonicalize(roundabout).unwrap();
    assert_eq!(hash(&canonical), hash(&fixture.canonical()));
    #[cfg(unix)]
    {
        let link = fixture.root.join("link");
        std::os::unix::fs::symlink(&fixture.user_data, &link).unwrap();
        assert_eq!(
            hash(&std::fs::canonicalize(link).unwrap()),
            hash(&fixture.canonical())
        );
    }
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

/// Hand-offs, each its paths.
fn hand_offs(each: &[&[&str]]) -> Vec<Vec<PathBuf>> {
    each.iter().map(|names| paths(names)).collect()
}

/// While the window has not shown, every hand-off joins the instance's own command
/// line, however long it takes, each kept apart; then on Windows those within 500 ms
/// of the one before join, and open once none has come for 500 ms.
#[test]
fn hand_offs_join_while_starting_and_within_the_interval() {
    let started = Instant::now();
    let at = |ms| started + Duration::from_millis(ms);
    let mut join = Join::new(paths(&["a"]), started, JOIN);
    assert!(join.pending());
    join.arrive(paths(&["b"]), at(900));
    join.arrive(paths(&["a", "c"]), at(5000));
    assert_eq!(
        join.take(at(9000)),
        None,
        "nothing opens before the window shows"
    );
    join.show();
    assert_eq!(join.take(at(5400)), None, "within 500 ms of the last");
    assert_eq!(join.wait(at(5400)), Some(Duration::from_millis(100)));
    let joined = hand_offs(&[&["a"], &["b"], &["a", "c"]]);
    assert_eq!(join.take(at(5500)), Some(joined));
    assert!(!join.pending());
    // Running: within 500 ms of the one before, one open.
    join.arrive(paths(&["d"]), at(7000));
    join.arrive(paths(&["e"]), at(7400));
    join.arrive(paths(&["f"]), at(7800));
    assert_eq!(join.take(at(8100)), None);
    let joined = hand_offs(&[&["d"], &["e"], &["f"]]);
    assert_eq!(join.take(at(8300)), Some(joined));
    // Later than that, an open of its own; none for a start with no paths.
    join.arrive(paths(&["g"]), at(9000));
    join.arrive(Vec::new(), at(9100));
    assert_eq!(join.take(at(9500)), Some(hand_offs(&[&["g"]])));
    assert_eq!(join.take(at(9600)), None);
}

/// Hand-offs that join none, taken by the window together, each open in order, none
/// lost: on Windows past the interval, elsewhere any two.
#[test]
fn every_open_comes_however_many_arrive_at_once() {
    let started = Instant::now();
    let at = |ms| started + Duration::from_millis(ms);
    let mut join = Join::new(Vec::new(), started, Duration::ZERO);
    join.show();
    join.arrive(paths(&["a"]), at(100));
    join.arrive(paths(&["b"]), at(100));
    join.arrive(paths(&["c"]), at(120));
    assert_eq!(join.wait(at(120)), Some(Duration::ZERO));
    assert_eq!(join.take(at(120)), Some(hand_offs(&[&["a"]])));
    assert_eq!(join.take(at(120)), Some(hand_offs(&[&["b"]])));
    assert!(join.pending());
    assert_eq!(join.take(at(120)), Some(hand_offs(&[&["c"]])));
    assert!(!join.pending());
    assert_eq!(join.take(at(120)), None);
    let mut windows = Join::new(Vec::new(), started, JOIN);
    windows.show();
    windows.arrive(paths(&["a"]), at(1000));
    windows.arrive(paths(&["b"]), at(1200));
    windows.arrive(paths(&["c"]), at(1800));
    let joined = hand_offs(&[&["a"], &["b"]]);
    assert_eq!(windows.take(at(1900)), Some(joined));
    assert_eq!(windows.take(at(1900)), None, "within 500 ms of c");
    assert_eq!(windows.take(at(2300)), Some(hand_offs(&[&["c"]])));
}

/// Elsewhere each hand-off once the window shows opens at once, alone; an instance with
/// nothing of its own to open waits for nothing.
#[test]
fn hand_offs_open_at_once_off_windows() {
    let started = Instant::now();
    let at = |ms| started + Duration::from_millis(ms);
    let mut join = Join::new(Vec::new(), started, Duration::ZERO);
    assert!(!join.pending());
    join.arrive(paths(&["a"]), at(100));
    join.show();
    assert_eq!(join.take(at(100)), Some(hand_offs(&[&["a"]])));
    join.arrive(paths(&["b"]), at(150));
    assert_eq!(join.take(at(150)), Some(hand_offs(&[&["b"]])));
    assert_eq!(
        Join::platform(),
        if cfg!(windows) { JOIN } else { Duration::ZERO }
    );
}
