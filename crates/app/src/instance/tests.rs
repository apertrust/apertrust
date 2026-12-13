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

use std::io::{BufRead as _, BufReader, Read as _};
use std::process::{Child, ChildStdout, Command, Stdio};

use super::*;

/// A test's own user data folder, removed as it drops.
struct Fixture {
    root: PathBuf,
    user_data: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let root = std::env::temp_dir().join(format!("ai-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let user_data = root.join("u");
        std::fs::create_dir_all(&user_data).unwrap();
        Fixture { root, user_data }
    }

    fn canonical(&self) -> PathBuf {
        std::fs::canonicalize(&self.user_data).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A handler as the app's decides, with the user data folder's `cache` folder as the
/// instance's: what it takes printed on stdout, for a test in another process.
fn printing(cache: PathBuf, folder: PathBuf) -> Handler {
    Arc::new(move |hand_off| {
        if let Some(flags) = refused(&hand_off, &cache) {
            return Answer::Refused(refused_words(&folder, &flags));
        }
        println!("got {:?} in {:?}", hand_off.arguments, hand_off.folder);
        Answer::Taken
    })
}

fn taking() -> Handler {
    Arc::new(|_| Answer::Taken)
}

fn photo() -> HandOff {
    HandOff {
        arguments: vec!["IMG_2041.ARW".into()],
        folder: PathBuf::from("/photos"),
        ..HandOff::default()
    }
}

const ROLE: &str = "APERTRUST_INSTANCE_TEST_ROLE";
const ROOT: &str = "APERTRUST_INSTANCE_TEST_ROOT";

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

/// The test executable itself, as [`instance_process`] in `role` on `fixture`, once it
/// has said it is ready: its stdout, to read what it took.
fn spawn(role: &str, fixture: &Fixture) -> (Child, BufReader<ChildStdout>) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "instance::tests::instance_process",
            "--nocapture",
        ])
        .args(["--test-threads", "1", "-q"])
        .env(ROLE, role)
        .env(ROOT, &fixture.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let ready = line(&mut out, "ready");
    assert_eq!(ready, "ready");
    (child, out)
}

/// The next line of `out` that starts with `start`.
fn line(out: &mut BufReader<ChildStdout>, start: &str) -> String {
    loop {
        let mut line = String::new();
        assert_ne!(
            out.read_line(&mut line).unwrap(),
            0,
            "ended before {start:?}"
        );
        if let Some(found) = line.trim_end().find(start) {
            return line.trim_end()[found..].to_owned();
        }
    }
}

/// Ends a process [`spawn`] started, its stdin closed.
fn end(mut child: Child) {
    drop(child.stdin.take());
    child.wait().unwrap();
}

fn second(fixture: &Fixture, hand_off: HandOff) -> Start {
    start(&fixture.user_data, || hand_off, taking())
}

/// The first start is the instance; a second, in another process, hands it its
/// arguments and working folder, and is taken.
#[cfg(any(windows, target_os = "linux"))]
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

/// On macOS a second start, in another process, is refused: Apertrust is already
/// running with that folder.
#[cfg(not(any(windows, target_os = "linux")))]
#[test]
fn a_second_start_is_refused_on_macos() {
    let fixture = Fixture::new("macos");
    let (child, _out) = spawn("serve", &fixture);
    let Start::Ended(why) = second(&fixture, photo()) else {
        panic!("not refused");
    };
    assert!(why.contains("already running"), "{why}");
    end(child);
}

/// A start with `--conf` while the instance runs is refused, saying so; and one naming
/// another cache folder; the instance's own cache folder is taken.
#[cfg(any(windows, target_os = "linux"))]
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
#[cfg(any(windows, target_os = "linux"))]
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
#[cfg(any(windows, target_os = "linux"))]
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

/// A start whose channel's name is still taken, as by the instance before it while it
/// ends, tries again until it is free, for 2 s at most, then serves it.
#[cfg(target_os = "linux")]
#[test]
fn a_name_still_taken_is_tried_again() {
    let fixture = Fixture::new("taken-name");
    let address = channel::socket::address(&fixture.canonical(), own_user()).unwrap();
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

/// An instance killed leaves nothing behind but its lock file, which the system has
/// unlocked: the next start is the instance, and serves at once.
#[cfg(any(windows, target_os = "linux"))]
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

/// An instance of the test's own on `fixture`, in this process: the lock held, the
/// socket of `user`'s name served by `serve` for each connection, what each served
/// sent on the receiver it gives. Its thread runs until the test process ends.
#[cfg(target_os = "linux")]
fn fake_instance(
    fixture: &Fixture,
    user: u32,
    serve: fn(&mut channel::Stream) -> usize,
) -> (File, mpsc::Receiver<usize>) {
    let Lock::Taken(lock) = try_lock(&fixture.user_data.join(LOCK)) else {
        panic!("not locked");
    };
    let address = channel::socket::address(&fixture.canonical(), user).unwrap();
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
    let address = channel::socket::address(&fixture.canonical(), other).unwrap();
    let mut stream = std::os::unix::net::UnixStream::connect_addr(&address).unwrap();
    stream.set_read_timeout(Some(channel::RETRY)).unwrap();
    let mut greeting = Vec::new();
    assert_eq!(stream.read_to_end(&mut greeting).unwrap(), 0, "no greeting");
    assert!(!asked.load(std::sync::atomic::Ordering::SeqCst));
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

/// Outside a snap the abstract name is `apertrust-<uid>-<hash>`; inside one, with
/// `SNAP_INSTANCE_NAME` set and not empty, it sits under the snap's own prefix.
#[cfg(target_os = "linux")]
#[test]
fn a_snap_instance_name_prefixes_the_socket_name() {
    use channel::socket::name;
    let path = Path::new("/home/ana/.config/apertrust");
    let plain = format!("apertrust-1000-{}", channel::hash(path));
    assert_eq!(name(path, 1000, None), plain);
    assert_eq!(name(path, 1000, Some("")), plain);
    assert_eq!(
        name(path, 1000, Some("apertrust")),
        format!("snap.apertrust.{plain}")
    );
    assert_eq!(
        name(path, 1000, Some("apertrust-nightly")),
        format!("snap.apertrust-nightly.{plain}")
    );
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
