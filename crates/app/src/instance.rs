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

//! One app instance per user data folder (decision 89; `docs/gui.md`, Instances and
//! windows): a start that finds the app running on its folder hands it what it was asked
//! to open and exits, on Windows and Linux; on macOS it is refused.
//!
//! - **The lock** ([`start`]): `instance.lock` in the user data folder, by its canonical
//!   path, held with `File::try_lock` for the whole run, the file holding nothing; the
//!   system releases it as the process ends, a crash included. The start that takes it is
//!   the [`Instance`].
//! - **The channel,** on Windows and Linux alone: a named pipe, `\\.\pipe\apertrust-<hash>`,
//!   the first instance of its name and open to the user's own account alone
//!   (`apertrust-display`), or an abstract Unix socket, `apertrust-<uid>-<hash>`, which has
//!   no file, named `snap.<SNAP_INSTANCE_NAME>.apertrust-<uid>-<hash>` inside a snap, which
//!   may bind only names under its own prefix (decision 144). `<hash>` is the first 16 hex
//!   digits of BLAKE3 over the canonical path. Each end checks that the other runs as its
//!   own user: the instance drops another user's connection unanswered, and a second start
//!   sends nothing to another user's server.
//! - **A second start** sends a [`HandOff`]: the format, its arguments, its paths made
//!   absolute, its working folder, its activation token and its flags for one run. The
//!   answer is [`Answer::Taken`] or [`Answer::Refused`] with the reason; another format is
//!   refused, saying another version is running. A start that cannot connect while the
//!   lock is held retries for 2 s, then gives up.
//! - **On macOS** there is no channel: Finder's opens reach the running app through
//!   LaunchServices, and a start that finds the lock held is refused.
//! - **The joins** ([`Join`]): hand-offs arriving before the window shows join its own
//!   command line into one open; on Windows, where Explorer starts the app once per file,
//!   those arriving within [`JOIN`] of the one before join too.
//!
//! The instance's thread answers each hand-off with the [`Handler`] it is given, which
//! decides the answer and posts what opens to the window ([`Post`], [`Inbox`]).

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// The lock's file in the user data folder.
pub const LOCK: &str = "instance.lock";

/// On Windows, the longest gap between two hand-offs that open together.
pub const JOIN: Duration = Duration::from_millis(500);

/// A second start's activation token, which lets the instance come forward: Wayland's
/// `XDG_ACTIVATION_TOKEN` and X11's `DESKTOP_STARTUP_ID`, as the launcher set them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Token {
    pub wayland: Option<String>,
    pub x11: Option<String>,
}

impl Token {
    /// The token this process was started with.
    pub fn from_environment() -> Token {
        let read = |name| std::env::var(name).ok().filter(|token| !token.is_empty());
        Token {
            wayland: read("XDG_ACTIVATION_TOKEN"),
            x11: read("DESKTOP_STARTUP_ID"),
        }
    }
}

/// What a second start hands the instance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandOff {
    /// Its command line after the program's name, its paths made absolute from its own
    /// working folder, so a drive-relative one on Windows is its own drive's.
    pub arguments: Vec<OsString>,
    /// Its working folder, which its relative paths are taken from.
    pub folder: PathBuf,
    pub token: Token,
    /// Its flags for one run but the cache folder, as given: `--safe-mode`, `-d DOMAIN`,
    /// `--conf KEY=VALUE`.
    pub one_run: Vec<OsString>,
    /// The cache folder its `--cache-dir` names, absolute, where it gave one.
    pub cache: Option<PathBuf>,
}

/// The instance's answer to a hand-off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// What it was asked to open opens there, its window forward.
    Taken,
    /// Refused, saying why, for the second start's stderr.
    Refused(String),
}

/// What the instance's thread does with each hand-off of its format: its answer.
pub type Handler = Arc<dyn Fn(HandOff) -> Answer + Send + Sync>;

/// What a start found on its user data folder.
pub enum Start {
    /// It took the lock: it is the instance.
    Instance(Instance),
    /// The lock can be neither taken nor checked, as on a file system without locks: the
    /// app runs as it would with no instance, saying why.
    Alone(String),
    /// The instance took its hand-off: it exits.
    #[cfg_attr(
        not(any(windows, target_os = "linux")),
        allow(dead_code, reason = "macOS hands nothing off")
    )]
    Taken,
    /// The hand-off ended without being taken, or on macOS the start was refused, saying
    /// why: it exits with status 1.
    Ended(String),
}

/// Takes the lock on the user data folder `user_data` and, on Windows and Linux, binds the
/// channel, its hand-offs answered by `handler`; or, where an instance holds it, hands it
/// `request()` and says how that went, or on macOS that it runs.
pub fn start(user_data: &Path, request: impl FnOnce() -> HandOff, handler: Handler) -> Start {
    start_as(user_data, request, handler, own_user())
}

/// The user the process runs as, whose instance alone a start hands off to on Linux.
#[cfg(target_os = "linux")]
fn own_user() -> u32 {
    apertrust_display::instance::user_id()
}

#[cfg(not(target_os = "linux"))]
fn own_user() -> u32 {
    0
}

/// What a try at the lock found.
enum Lock {
    Taken(File),
    /// Another start holds it.
    Held,
    Unusable(String),
}

/// Tries the lock at `path` once.
fn try_lock(path: &Path) -> Lock {
    let opened = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path);
    let lock = match opened {
        Ok(lock) => lock,
        Err(e) => return Lock::Unusable(format!("{}: {e}", path.display())),
    };
    match lock.try_lock() {
        Ok(()) => Lock::Taken(lock),
        Err(TryLockError::WouldBlock) => Lock::Held,
        Err(TryLockError::Error(e)) => {
            Lock::Unusable(format!("{}: not locked: {e}", path.display()))
        }
    }
}

/// [`start`], handing off only to an instance running as `user` (on Linux).
#[cfg(any(windows, target_os = "linux"))]
fn start_as(
    user_data: &Path,
    request: impl FnOnce() -> HandOff,
    handler: Handler,
    user: u32,
) -> Start {
    let canonical = match std::fs::canonicalize(user_data) {
        Ok(canonical) => canonical,
        Err(e) => return Start::Alone(format!("{}: {e}", user_data.display())),
    };
    let path = canonical.join(LOCK);
    let deadline = Instant::now() + channel::RETRY;
    let mut request = Some(request);
    let mut hand_off = None;
    loop {
        // Tried again each time, so a start whose instance has quit meanwhile takes over.
        match try_lock(&path) {
            Lock::Taken(lock) => {
                return Start::Instance(Instance::begin(lock, &canonical, handler, user));
            }
            Lock::Held => {}
            Lock::Unusable(why) => return Start::Alone(why),
        }
        let hand_off = hand_off.get_or_insert_with(|| (request.take().expect("asked once"))());
        match channel::attempt(&canonical, hand_off, channel::FORMAT, user, deadline) {
            channel::Attempt::Answered(Answer::Taken) => return Start::Taken,
            channel::Attempt::Answered(Answer::Refused(why)) => return Start::Ended(why),
            channel::Attempt::NotOwn => {
                return Start::Ended(format!(
                    "the channel of the instance on {} is another user's: nothing sent",
                    canonical.display()
                ));
            }
            channel::Attempt::Unconfirmed(error) => {
                return Start::Ended(format!(
                    "the hand-off reached the instance on {}, but its answer did not come \
                     ({error}): what was asked may or may not open there, and is not sent again",
                    canonical.display()
                ));
            }
            channel::Attempt::Unreached => {}
        }
        if Instant::now() >= deadline {
            return Start::Ended(format!(
                "Apertrust runs on the user data folder {}, but is not answering",
                canonical.display()
            ));
        }
        std::thread::sleep(channel::RETRY_STEP);
    }
}

/// [`start`] on macOS, which has no channel: a start that finds the lock held is refused.
#[cfg(not(any(windows, target_os = "linux")))]
fn start_as(
    user_data: &Path,
    _request: impl FnOnce() -> HandOff,
    handler: Handler,
    user: u32,
) -> Start {
    let canonical = match std::fs::canonicalize(user_data) {
        Ok(canonical) => canonical,
        Err(e) => return Start::Alone(format!("{}: {e}", user_data.display())),
    };
    match try_lock(&canonical.join(LOCK)) {
        Lock::Taken(lock) => Start::Instance(Instance::begin(lock, &canonical, handler, user)),
        Lock::Held => Start::Ended(running_words(&canonical)),
        Lock::Unusable(why) => Start::Alone(why),
    }
}

/// What a start refused on macOS says on stderr: the app runs on the folder `folder`.
#[cfg(not(any(windows, target_os = "linux")))]
fn running_words(folder: &Path) -> String {
    format!(
        "Apertrust is already running with the user data folder {}",
        folder.display()
    )
}

/// The running instance: the lock held and, on Windows and Linux, the channel bound and
/// served, until it is released or dropped.
pub struct Instance {
    lock: Option<File>,
    #[cfg(any(windows, target_os = "linux"))]
    channel: Option<channel::Served>,
}

impl Instance {
    /// The instance on `canonical` once its `lock` is taken, its channel served by `handler`
    /// for `user`. A channel that cannot be made leaves the instance without one, with a
    /// warning: a second start then finds it not answering.
    fn begin(lock: File, canonical: &Path, handler: Handler, user: u32) -> Instance {
        #[cfg(any(windows, target_os = "linux"))]
        let channel = match channel::Served::bind(canonical, handler, user) {
            Ok(served) => Some(served),
            Err(e) => {
                let folder = canonical.display();
                tracing::warn!(target: "control", "no channel for a second start on {folder}: {e}");
                None
            }
        };
        #[cfg(not(any(windows, target_os = "linux")))]
        let _ = (canonical, handler, user);
        Instance {
            lock: Some(lock),
            #[cfg(any(windows, target_os = "linux"))]
            channel,
        }
    }

    /// Releases the channel and the lock, so the next start becomes the instance: Restart
    /// now's, before it starts it (decision 82). Dropping the instance does the same.
    pub fn release(mut self) {
        self.close();
    }

    fn close(&mut self) {
        #[cfg(any(windows, target_os = "linux"))]
        if let Some(channel) = self.channel.take() {
            channel.stop();
        }
        // Unlocked, not only closed: a process another thread is starting holds a copy of
        // the file until it runs, and the lock with it, so the next start would find it held.
        if let Some(lock) = self.lock.take() {
            let _ = lock.unlock();
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.close();
    }
}

/// The flags of `hand_off` that the instance refuses, with its own cache folder `cache`:
/// every flag for one run, and `--cache-dir` where it names another folder. None where it
/// is taken.
pub fn refused(hand_off: &HandOff, cache: &Path) -> Option<Vec<OsString>> {
    let mut flags = hand_off.one_run.clone();
    if let Some(given) = &hand_off.cache
        && !same_folder(given, cache)
    {
        flags.extend([
            apertrust_base::folders::CACHE_FLAGS[0].into(),
            given.clone().into_os_string(),
        ]);
    }
    (!flags.is_empty()).then_some(flags)
}

/// Whether `a` and `b` are one folder: by their canonical paths where both exist, else as
/// written.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The flags `flags` as one line, as they were typed.
pub fn flags_line(flags: &[OsString]) -> String {
    let flags: Vec<_> = flags.iter().map(|flag| flag.to_string_lossy()).collect();
    flags.join(" ")
}

/// What a refused start says on stderr: the instance runs on the folder `folder`, and
/// must be quit before a start with `flags`.
pub fn refused_words(folder: &Path, flags: &[OsString]) -> String {
    format!(
        "Apertrust is already running with the user data folder {}: quit it first, then start \
         again with {}",
        folder.display(),
        flags_line(flags)
    )
}

/// What a start is told when the instance can no longer open what it hands over, its
/// window gone as it quits.
pub fn closing_words(folder: &Path) -> String {
    format!(
        "Apertrust is quitting on the user data folder {}: start again once it has",
        folder.display()
    )
}

/// What reached the instance, for its window.
#[derive(Clone, Debug, PartialEq)]
pub enum Arrival {
    /// A hand-off taken: its paths, absolute, none for a start with none, which only
    /// brings the window forward; when it came, and its token.
    Open {
        paths: Vec<PathBuf>,
        at: Instant,
        token: Token,
    },
    /// A start refused for its flags for one run: the alert says so.
    Refused { flags: Vec<OsString>, token: Token },
}

/// The instance's thread's end of what it hands the window.
#[derive(Clone)]
pub struct Post {
    sender: mpsc::Sender<Arrival>,
    wake: Waker,
}

/// The window's end: what arrived, and how its thread wakes it.
pub struct Inbox {
    receiver: mpsc::Receiver<Arrival>,
    wake: Waker,
}

/// How the window is woken, and whether it still takes arrivals: one lock for both, so an
/// arrival is either delivered before the inbox closes or refused after.
type Waker = Arc<Mutex<Door>>;

#[derive(Default)]
struct Door {
    wake: Option<Box<dyn Fn() + Send>>,
    closed: bool,
}

/// A post and the inbox it delivers to.
pub fn mailbox() -> (Post, Inbox) {
    let (sender, receiver) = mpsc::channel();
    let wake = Waker::default();
    let post = Post {
        sender,
        wake: Arc::clone(&wake),
    };
    (post, Inbox { receiver, wake })
}

impl Post {
    /// Delivers a hand-off's `paths` and `token` to open, when it arrives: the time is taken
    /// as it joins the inbox's queue, under its lock, so the arrivals' times keep the
    /// queue's order however the threads serving starts interleave, as the join needs.
    /// None where it cannot be delivered, the inbox closed or gone as the app ends.
    pub fn open(&self, paths: Vec<PathBuf>, token: Token) -> Option<Instant> {
        let mut at = None;
        let sent = self.send(|| {
            let now = Instant::now();
            at = Some(now);
            Arrival::Open {
                paths,
                at: now,
                token,
            }
        });
        at.filter(|_| sent)
    }

    /// Delivers a start refused for its `flags`, with its `token`: false where it cannot be.
    pub fn refuse(&self, flags: Vec<OsString>, token: Token) -> bool {
        self.send(|| Arrival::Refused { flags, token })
    }

    /// Delivers the arrival `make` makes inside the inbox's lock, waking the window where it
    /// has said how; false where it cannot be.
    fn send(&self, make: impl FnOnce() -> Arrival) -> bool {
        let Ok(door) = self.wake.lock() else {
            return false;
        };
        if door.closed || self.sender.send(make()).is_err() {
            return false;
        }
        if let Some(wake) = door.wake.as_ref() {
            wake();
        }
        true
    }
}

impl Inbox {
    /// Wakes the window with `wake` as each arrival comes from now on.
    pub fn wake_with(&self, wake: impl Fn() + Send + 'static) {
        if let Ok(mut door) = self.wake.lock() {
            door.wake = Some(Box::new(wake));
        }
    }

    /// Takes no more arrivals, as the app commits to quitting: each later [`Post::send`]
    /// is refused. Returns what arrived since the last [`Inbox::take`], which can no longer
    /// open.
    pub fn close(&self) -> Vec<Arrival> {
        if let Ok(mut door) = self.wake.lock() {
            door.closed = true;
        }
        self.take()
    }

    /// Everything that arrived since the last call, in order.
    pub fn take(&self) -> Vec<Arrival> {
        self.receiver.try_iter().collect()
    }
}

/// The hand-offs' joins into opens: each open the paths of the hand-offs it joined, each
/// hand-off's apart, in the order they came, for the window to open as `dropped`'s
/// `joined` has it, so that raws handed in after a folder are not lost to it.
///
/// - **While the window has not shown** every hand-off joins the instance's own command
///   line, however long the start takes, and nothing opens.
/// - **Once it shows,** a hand-off arriving within `interval` of the one before joins it,
///   and the joined paths open once none has arrived for `interval`: on Windows [`JOIN`],
///   since Explorer starts the app once per file; elsewhere none, so each opens at once.
/// - A hand-off with no paths joins nothing; it only brings the window forward.
/// - **Every open comes,** in order: a hand-off that joins none comes after the open waiting
///   before it, however many arrive before the window takes them.
#[derive(Debug)]
pub struct Join {
    interval: Duration,
    shown: bool,
    batch: Vec<Vec<PathBuf>>,
    last: Instant,
    /// Opens that no later hand-off can join, oldest first, each due at once.
    ready: VecDeque<Vec<Vec<PathBuf>>>,
}

impl Join {
    /// The joins of an instance whose own command line opens `own`, started at `started`.
    pub fn new(own: Vec<PathBuf>, started: Instant, interval: Duration) -> Join {
        let mut join = Join {
            interval,
            shown: false,
            batch: Vec::new(),
            last: started,
            ready: VecDeque::new(),
        };
        join.arrive(own, started);
        join
    }

    /// The interval of this platform's joins: [`JOIN`] on Windows, none elsewhere.
    pub fn platform() -> Duration {
        if cfg!(windows) { JOIN } else { Duration::ZERO }
    }

    /// A hand-off's `paths`, arrived `at`.
    pub fn arrive(&mut self, paths: Vec<PathBuf>, at: Instant) {
        if paths.is_empty() {
            return;
        }
        let joins = !self.shown || at.saturating_duration_since(self.last) < self.interval;
        if !joins && !self.batch.is_empty() {
            self.ready.push_back(std::mem::take(&mut self.batch));
        }
        self.batch.push(paths);
        self.last = self.last.max(at);
    }

    /// The window has shown.
    pub fn show(&mut self) {
        self.shown = true;
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Whether an open waits: the start window is not shown meanwhile.
    pub fn pending(&self) -> bool {
        !self.batch.is_empty() || !self.ready.is_empty()
    }

    /// The hand-offs of the oldest open due `now`, one an open; the next is taken once it
    /// has opened.
    pub fn take(&mut self, now: Instant) -> Option<Vec<Vec<PathBuf>>> {
        if !self.shown {
            return None;
        }
        if let Some(paths) = self.ready.pop_front() {
            return Some(paths);
        }
        if self.batch.is_empty() || now.saturating_duration_since(self.last) < self.interval {
            return None;
        }
        Some(std::mem::take(&mut self.batch))
    }

    /// How long until an open is due, for the window to wake then.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        if !self.shown {
            return None;
        }
        if !self.ready.is_empty() {
            return Some(Duration::ZERO);
        }
        (!self.batch.is_empty()).then(|| {
            self.interval
                .saturating_sub(now.saturating_duration_since(self.last))
        })
    }
}

/// The channel of Windows and Linux: the second start's side, the instance's, and the
/// message between them.
#[cfg(any(windows, target_os = "linux"))]
mod channel {
    use std::ffi::{OsStr, OsString};
    use std::io::{self, Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use super::{Answer, HandOff, Handler, Token};

    #[cfg(target_os = "linux")]
    pub use socket::{Listener, Stream, connect, wake};

    #[cfg(windows)]
    pub use pipe::{Listener, Stream, connect, wake};

    /// The message's format, which both ends must speak: raised whenever a message changes.
    pub const FORMAT: u32 = 1;

    /// How long a second start that cannot reach the instance keeps trying.
    pub const RETRY: Duration = Duration::from_secs(2);

    /// How long a start waits between tries.
    pub const RETRY_STEP: Duration = Duration::from_millis(50);

    /// The first field of every message, so a channel that is not the instance's is told.
    pub const MAGIC: &[u8] = b"apertrust-instance";

    /// The most fields a message has, and the most bytes in all, past which it is refused.
    pub const MOST_FIELDS: u32 = 1 << 16;
    const MOST_BYTES: usize = 16 << 20;

    /// The first 16 hex digits of BLAKE3 over `canonical`, the user data folder's canonical
    /// path: the channel's name for that folder.
    pub fn hash(canonical: &Path) -> String {
        let digest = blake3::hash(canonical.as_os_str().as_encoded_bytes());
        digest.to_hex()[..16].to_owned()
    }

    /// How one try to reach the instance went.
    #[derive(Debug)]
    pub enum Attempt {
        Answered(Answer),
        /// The server runs as another user: nothing was sent.
        NotOwn,
        /// No channel yet, or one that refused or broke off before the hand-off was sent
        /// whole: tried again.
        Unreached,
        /// The hand-off was sent whole, but no answer came: never sent again, since the
        /// instance may have taken it.
        Unconfirmed(io::Error),
    }

    /// One try to hand `hand_off` in format `format` to the instance on `canonical`, its
    /// server checked to run as `user` first, the whole exchange, its connection included, over by `deadline`.
    pub fn attempt(
        canonical: &Path,
        hand_off: &HandOff,
        format: u32,
        user: u32,
        deadline: Instant,
    ) -> Attempt {
        let (canonical, hand_off) = (canonical.to_owned(), hand_off.clone());
        // The connection inside the deadline too: on Linux a full queue of connections
        // waiting on an instance that does not accept them holds the connect.
        let exchanged = within(deadline, move |turn| {
            let mut stream = match connect(&canonical, user) {
                Ok(Some(stream)) => stream,
                Ok(None) => return Err(Failed::NotOwn),
                Err(_) => return Err(Failed::Unsent),
            };
            exchange(&mut stream, &hand_off, format, turn)
        });
        match exchanged {
            Ok(answer) => Attempt::Answered(answer),
            Err(Failed::Unsent) => Attempt::Unreached,
            Err(Failed::NotOwn) => Attempt::NotOwn,
            Err(Failed::Unconfirmed(error)) => Attempt::Unconfirmed(error),
        }
    }

    /// Runs `work`, an exchange, on a thread of its own, and waits for it no later than
    /// `deadline`: Windows' pipe has no timeouts, so an instance that never greets or never
    /// answers would hold a read for ever. Past the deadline the exchange is given up as
    /// unsent, `work` then never sending; or, once `work` has taken the [`Turn`] it is
    /// given to send, counts as sent without an answer. Its thread is left to end with the
    /// process.
    pub fn within(
        deadline: Instant,
        work: impl FnOnce(&Turn) -> Result<Answer, Failed> + Send + 'static,
    ) -> Result<Answer, Failed> {
        let turn = Arc::new(Turn(AtomicU8::new(Turn::WAITING)));
        let marked = Arc::clone(&turn);
        let (answer, answered) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("hand-off".into())
            .spawn(move || {
                let _ = answer.send(work(&marked));
            });
        if spawned.is_err() {
            return Err(Failed::Unsent);
        }
        match answered.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(exchanged) => exchanged,
            Err(_) if turn.give_up() => Err(Failed::Unsent),
            Err(_) => Err(Failed::Unconfirmed(io::ErrorKind::TimedOut.into())),
        }
    }

    /// An exchange's one turn, taken by whichever comes first: its thread, to send the
    /// hand-off, or the side waiting for it, to give it up at the deadline. So a hand-off
    /// is never sent once its start has said it was not.
    pub struct Turn(AtomicU8);

    impl Turn {
        const WAITING: u8 = 0;
        const SENDING: u8 = 1;
        const GIVEN_UP: u8 = 2;

        /// Takes the turn to send: false where the exchange was given up, nothing to be
        /// sent.
        pub fn send(&self) -> bool {
            let taken = self.0.compare_exchange(
                Turn::WAITING,
                Turn::SENDING,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            taken.is_ok()
        }

        /// Gives the exchange up, unless sending has begun: whether it was.
        fn give_up(&self) -> bool {
            let taken = self.0.compare_exchange(
                Turn::WAITING,
                Turn::GIVEN_UP,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            taken.is_ok()
        }
    }

    /// How an exchange failed: before the hand-off was sent whole, which the instance
    /// cannot have taken, since it reads only a whole message; at once, its server another
    /// user's, nothing sent; or after, waiting for its answer.
    #[derive(Debug)]
    pub enum Failed {
        Unsent,
        NotOwn,
        Unconfirmed(io::Error),
    }

    /// A second start's side of the exchange on `stream`: the instance's greeting, the
    /// foreground right handed to its process on Windows, `hand_off` sent in format
    /// `format` once `turn` is taken, then the answer.
    fn exchange(
        stream: &mut Stream,
        hand_off: &HandOff,
        format: u32,
        turn: &Turn,
    ) -> Result<Answer, Failed> {
        let hello = read_frame(stream).map_err(|_| Failed::Unsent)?;
        let process = hello_process(&hello).map_err(|_| Failed::Unsent)?;
        // Before the hand-off, so the instance may come forward as it takes it.
        let _ = apertrust_display::instance::allow_foreground(process);
        // Before the first byte, so a deadline that passes while it is written never counts
        // as unsent, to be sent again; and never once the exchange was given up.
        if !turn.send() {
            return Err(Failed::Unsent);
        }
        write_frame(stream, &request_fields(hand_off, format)).map_err(|_| Failed::Unsent)?;
        stream.flush().map_err(Failed::Unconfirmed)?;
        let answer = read_frame(stream).map_err(Failed::Unconfirmed)?;
        answer_of(&answer).map_err(Failed::Unconfirmed)
    }

    /// The instance's channel, served on a thread of its own, each second start on a thread
    /// of its own: a client that connects and never writes holds only its own thread, never
    /// the next start's hand-off.
    pub struct Served {
        stop: Arc<AtomicBool>,
        thread: JoinHandle<()>,
        /// What a connection of its own goes to, to wake the thread for the stop.
        canonical: PathBuf,
        user: u32,
        serving: Arc<Mutex<Vec<JoinHandle<()>>>>,
    }

    impl Served {
        /// The channel of the instance on `canonical`, bound and served by `handler`, its
        /// connections from `user` alone. A name still taken is tried again for [`RETRY`]:
        /// the instance before, as Restart now's, may not have let it go yet.
        pub fn bind(canonical: &Path, handler: Handler, user: u32) -> io::Result<Served> {
            let deadline = Instant::now() + RETRY;
            let mut listener = loop {
                match Listener::bind(canonical, user) {
                    Ok(listener) => break listener,
                    Err(e) if Listener::taken(&e) && Instant::now() < deadline => {
                        std::thread::sleep(RETRY_STEP);
                    }
                    Err(e) => return Err(e),
                }
            };
            let stop = Arc::new(AtomicBool::new(false));
            let stopped = Arc::clone(&stop);
            let serving: Arc<Mutex<Vec<JoinHandle<()>>>> = Arc::default();
            let started = Arc::clone(&serving);
            let thread = std::thread::Builder::new()
                .name("instance".into())
                .spawn(move || {
                    loop {
                        let accepted = listener.accept();
                        if stopped.load(Ordering::Acquire) {
                            break;
                        }
                        let Ok(mut stream) = accepted else {
                            std::thread::sleep(RETRY_STEP);
                            continue;
                        };
                        let handler = Arc::clone(&handler);
                        let served = std::thread::Builder::new()
                            .name("instance start".into())
                            .spawn(move || {
                                let served = serve(&mut stream, &handler);
                                // Until the second start has read the answer.
                                #[cfg(windows)]
                                if served.is_ok() {
                                    let _ = stream.sync_all();
                                }
                                #[cfg(not(windows))]
                                let _ = served;
                            });
                        match served {
                            Ok(served) => {
                                if let Ok(mut threads) = started.lock() {
                                    threads.retain(|thread| !thread.is_finished());
                                    threads.push(served);
                                }
                            }
                            Err(e) => {
                                tracing::warn!(target: "control", "a second start not answered: no thread: {e}");
                            }
                        }
                    }
                })?;
            Ok(Served {
                stop,
                thread,
                canonical: canonical.to_owned(),
                user,
                serving,
            })
        }

        /// Stops serving: the thread woken by a connection of its own and joined, then each
        /// start's thread, for a while at most, so its end of the channel is closed and the
        /// next instance can bind it.
        pub fn stop(self) {
            self.stop.store(true, Ordering::Release);
            if wake(&self.canonical, self.user) {
                let _ = self.thread.join();
            }
            if let Ok(mut serving) = self.serving.lock() {
                wait_for(std::mem::take(&mut *serving), Instant::now() + RETRY);
            }
        }
    }

    /// Waits for `threads` until `deadline`, joining each that has ended; one still running
    /// then, as a Windows start that never writes holds its read, is left to the process's
    /// end.
    pub fn wait_for(threads: Vec<JoinHandle<()>>, deadline: Instant) {
        let mut running = threads;
        loop {
            let (ended, still): (Vec<_>, Vec<_>) =
                running.into_iter().partition(JoinHandle::is_finished);
            for thread in ended {
                let _ = thread.join();
            }
            if still.is_empty() || Instant::now() >= deadline {
                return;
            }
            running = still;
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The instance's side of one exchange on `stream`: its greeting with its process id,
    /// then the hand-off's answer, `handler`'s for one of its format.
    fn serve(stream: &mut Stream, handler: &Handler) -> io::Result<()> {
        write_frame(
            stream,
            &[
                MAGIC.to_vec(),
                FORMAT.to_le_bytes().to_vec(),
                std::process::id().to_le_bytes().to_vec(),
            ],
        )?;
        stream.flush()?;
        let answer = match hand_off_of(&read_frame(stream)?)? {
            Request::HandOff(hand_off) => handler(hand_off),
            Request::OtherFormat => Answer::Refused(ANOTHER_VERSION.to_owned()),
        };
        write_frame(stream, &answer_fields(&answer))?;
        stream.flush()
    }

    /// The refusal of a hand-off of another format.
    const ANOTHER_VERSION: &str =
        "another version of Apertrust is running with this user data folder: quit it first";

    /// What a second start's message turned out to be.
    pub enum Request {
        HandOff(HandOff),
        /// Another format, as another build sends: refused, saying another version runs.
        OtherFormat,
    }

    /// The fields of `hand_off` in format `format`: the magic and the format first, which
    /// every format keeps; then the folder, the tokens, the cache folder, the flags for one
    /// run counted, and the arguments, each an empty field where there is none.
    pub fn request_fields(hand_off: &HandOff, format: u32) -> Vec<Vec<u8>> {
        let text = |text: &Option<String>| text.clone().unwrap_or_default().into_bytes();
        let mut fields = vec![
            MAGIC.to_vec(),
            format.to_le_bytes().to_vec(),
            os_bytes(hand_off.folder.as_os_str()),
            text(&hand_off.token.wayland),
            text(&hand_off.token.x11),
            hand_off
                .cache
                .as_deref()
                .map(|cache| os_bytes(cache.as_os_str()))
                .unwrap_or_default(),
            (hand_off.one_run.len() as u32).to_le_bytes().to_vec(),
        ];
        fields.extend(hand_off.one_run.iter().map(|flag| os_bytes(flag)));
        fields.extend(hand_off.arguments.iter().map(|argument| os_bytes(argument)));
        fields
    }

    /// The hand-off `fields` hold, or another format's.
    pub fn hand_off_of(fields: &[Vec<u8>]) -> io::Result<Request> {
        if fields.first().map(Vec::as_slice) != Some(MAGIC) {
            return Err(garbled("not a hand-off"));
        }
        if fields.get(1).and_then(|format| number(format)) != Some(FORMAT) {
            return Ok(Request::OtherFormat);
        }
        let [_, _, folder, wayland, x11, cache, count, rest @ ..] = fields else {
            return Err(garbled("a hand-off's fields missing"));
        };
        let count = number(count).ok_or_else(|| garbled("the flags' count"))? as usize;
        if count > rest.len() {
            return Err(garbled("fewer flags than counted"));
        }
        let text = |field: &Vec<u8>| -> io::Result<Option<String>> {
            let text =
                String::from_utf8(field.clone()).map_err(|_| garbled("a token not UTF-8"))?;
            Ok((!text.is_empty()).then_some(text))
        };
        let strings = |fields: &[Vec<u8>]| -> io::Result<Vec<OsString>> {
            fields
                .iter()
                .map(|field| os_string(field.clone()))
                .collect()
        };
        let (one_run, arguments) = rest.split_at(count);
        Ok(Request::HandOff(HandOff {
            arguments: strings(arguments)?,
            folder: os_string(folder.clone())?.into(),
            token: Token {
                wayland: text(wayland)?,
                x11: text(x11)?,
            },
            one_run: strings(one_run)?,
            cache: (!cache.is_empty())
                .then(|| os_string(cache.clone()).map(PathBuf::from))
                .transpose()?,
        }))
    }

    /// The process id the instance's greeting gives, once it is told as the instance's.
    fn hello_process(fields: &[Vec<u8>]) -> io::Result<u32> {
        match fields {
            [magic, _format, process] if magic == MAGIC => {
                number(process).ok_or_else(|| garbled("the instance's process"))
            }
            _ => Err(garbled("not the instance's greeting")),
        }
    }

    pub fn answer_fields(answer: &Answer) -> Vec<Vec<u8>> {
        match answer {
            Answer::Taken => vec![MAGIC.to_vec(), b"taken".to_vec()],
            Answer::Refused(why) => {
                vec![MAGIC.to_vec(), b"refused".to_vec(), why.as_bytes().to_vec()]
            }
        }
    }

    pub fn answer_of(fields: &[Vec<u8>]) -> io::Result<Answer> {
        match fields {
            [magic, taken] if magic == MAGIC && taken == b"taken" => Ok(Answer::Taken),
            [magic, refused, why] if magic == MAGIC && refused == b"refused" => {
                Ok(Answer::Refused(String::from_utf8_lossy(why).into_owned()))
            }
            _ => Err(garbled("not an answer")),
        }
    }

    fn number(field: &[u8]) -> Option<u32> {
        Some(u32::from_le_bytes(field.try_into().ok()?))
    }

    fn garbled(what: &str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
    }

    /// Writes `fields` as one message: their count, then each field's length and bytes,
    /// every number four bytes little-endian.
    pub fn write_frame(stream: &mut impl Write, fields: &[Vec<u8>]) -> io::Result<()> {
        let mut out = (fields.len() as u32).to_le_bytes().to_vec();
        for field in fields {
            out.extend((field.len() as u32).to_le_bytes());
            out.extend(field);
        }
        stream.write_all(&out)
    }

    /// Reads one message [`write_frame`] wrote, refusing one past [`MOST_FIELDS`] or
    /// [`MOST_BYTES`].
    pub fn read_frame(stream: &mut impl Read) -> io::Result<Vec<Vec<u8>>> {
        let mut number = || -> io::Result<u32> {
            let mut bytes = [0; 4];
            stream.read_exact(&mut bytes)?;
            Ok(u32::from_le_bytes(bytes))
        };
        let count = number()?;
        if count > MOST_FIELDS {
            return Err(garbled("too many fields"));
        }
        let mut fields = Vec::with_capacity(count as usize);
        let mut total = 0;
        for _ in 0..count {
            let mut bytes = [0; 4];
            stream.read_exact(&mut bytes)?;
            let length = u32::from_le_bytes(bytes) as usize;
            total += length;
            if total > MOST_BYTES {
                return Err(garbled("too long"));
            }
            let mut field = vec![0; length];
            stream.read_exact(&mut field)?;
            fields.push(field);
        }
        Ok(fields)
    }

    /// `text`'s bytes as the platform keeps them: Unix's bytes, Windows' UTF-16 units.
    #[cfg(unix)]
    fn os_bytes(text: &OsStr) -> Vec<u8> {
        use std::os::unix::ffi::OsStrExt as _;
        text.as_bytes().to_vec()
    }

    #[cfg(unix)]
    fn os_string(bytes: Vec<u8>) -> io::Result<OsString> {
        use std::os::unix::ffi::OsStringExt as _;
        Ok(OsString::from_vec(bytes))
    }

    #[cfg(windows)]
    fn os_bytes(text: &OsStr) -> Vec<u8> {
        use std::os::windows::ffi::OsStrExt as _;
        text.encode_wide().flat_map(u16::to_le_bytes).collect()
    }

    #[cfg(windows)]
    fn os_string(bytes: Vec<u8>) -> io::Result<OsString> {
        use std::os::windows::ffi::OsStringExt as _;
        let (units, rest) = bytes.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(garbled("an odd number of bytes"));
        }
        let units: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
        Ok(OsString::from_wide(&units))
    }

    /// Linux's channel: an abstract Unix socket, which has no file, each end checking the
    /// other's user (`SO_PEERCRED`).
    #[cfg(target_os = "linux")]
    pub mod socket {
        use std::io;
        use std::os::linux::net::SocketAddrExt as _;
        use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
        use std::path::Path;

        use apertrust_display::instance::peer_user;

        use super::RETRY;

        pub type Stream = UnixStream;

        /// The socket's address for the folder `canonical` and `user`, in the abstract
        /// namespace: `apertrust-<uid>-<hash>`, or inside a snap, which may bind only names
        /// under its own prefix, `snap.<SNAP_INSTANCE_NAME>.apertrust-<uid>-<hash>`.
        pub fn address(canonical: &Path, user: u32) -> io::Result<SocketAddr> {
            let snap = std::env::var("SNAP_INSTANCE_NAME").ok();
            SocketAddr::from_abstract_name(name(canonical, user, snap.as_deref()))
        }

        /// The abstract name for the folder `canonical` and `user`, in the snap `snap` names
        /// when it is set and not empty.
        pub fn name(canonical: &Path, user: u32, snap: Option<&str>) -> String {
            let name = format!("apertrust-{user}-{}", super::hash(canonical));
            match snap.filter(|snap| !snap.is_empty()) {
                Some(snap) => format!("snap.{snap}.{name}"),
                None => name,
            }
        }

        /// Connects to the instance on `canonical` and checks that its server runs as
        /// `user`, before anything is sent: None where it does not.
        pub fn connect(canonical: &Path, user: u32) -> io::Result<Option<Stream>> {
            let stream = UnixStream::connect_addr(&address(canonical, user)?)?;
            Ok((peer_user(&stream)? == user).then_some(stream))
        }

        /// Wakes the instance's thread waiting for a connection: whether it could be.
        pub fn wake(canonical: &Path, user: u32) -> bool {
            address(canonical, user)
                .and_then(|address| UnixStream::connect_addr(&address))
                .is_ok()
        }

        /// The instance's end of the socket.
        pub struct Listener {
            listener: UnixListener,
            user: u32,
        }

        impl Listener {
            /// Binds the socket, failing where another process, of any user, has its name.
            pub fn bind(canonical: &Path, user: u32) -> io::Result<Listener> {
                let listener = UnixListener::bind_addr(&address(canonical, user)?)?;
                Ok(Listener { listener, user })
            }

            /// Whether `error`, a bind's, says another process has the name.
            pub fn taken(error: &io::Error) -> bool {
                error.kind() == io::ErrorKind::AddrInUse
            }

            /// The next connection, from the user's own account, each read and write limited
            /// to [`RETRY`]; another user's is dropped unanswered, an error.
            pub fn accept(&mut self) -> io::Result<Stream> {
                let (stream, _) = self.listener.accept()?;
                if !peer_user(&stream).is_ok_and(|peer| peer == self.user) {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                stream.set_read_timeout(Some(RETRY))?;
                stream.set_write_timeout(Some(RETRY))?;
                Ok(stream)
            }
        }
    }

    /// Windows' channel: a named pipe, open to the user's own account alone, its server
    /// checked to run as the same user (`apertrust-display`).
    #[cfg(windows)]
    mod pipe {
        use std::fs::File;
        use std::io;
        use std::path::Path;

        use apertrust_display::instance::{PipeListener, connect_pipe, pipe_server_is_own};

        pub type Stream = File;

        /// The pipe's name for the folder `canonical`: `\\.\pipe\apertrust-<hash>`.
        fn name(canonical: &Path) -> String {
            format!(r"\\.\pipe\apertrust-{}", super::hash(canonical))
        }

        /// Connects to the instance on `canonical` and checks that its server runs as this
        /// process's user: None where it does not.
        pub fn connect(canonical: &Path, _user: u32) -> io::Result<Option<Stream>> {
            let pipe = connect_pipe(&name(canonical))?;
            let (own, _) = pipe_server_is_own(&pipe)?;
            Ok(own.then_some(pipe))
        }

        /// Wakes the instance's thread waiting for a connection: whether it could be.
        pub fn wake(canonical: &Path, _user: u32) -> bool {
            connect_pipe(&name(canonical)).is_ok()
        }

        /// The instance's end of the pipe.
        pub struct Listener(PipeListener);

        impl Listener {
            /// Creates the pipe as the first instance of its name.
            pub fn bind(canonical: &Path, _user: u32) -> io::Result<Listener> {
                PipeListener::bind(&name(canonical)).map(Listener)
            }

            /// Whether `error`, a bind's, says another process has the name: an instance of
            /// it there already (`ERROR_ACCESS_DENIED`), or all busy (`ERROR_PIPE_BUSY`).
            pub fn taken(error: &io::Error) -> bool {
                matches!(error.raw_os_error(), Some(5 | 231))
            }

            /// The next second start's end of the pipe.
            pub fn accept(&mut self) -> io::Result<Stream> {
                self.0.accept()
            }
        }
    }
}

#[cfg(test)]
mod tests;
