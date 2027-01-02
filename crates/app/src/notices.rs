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

//! Notices (`docs/gui.md`, Notices and states; decision 118): what tells the person what
//! happened, and [`Notices`], the queue they are posted into. It keeps what the bottom lane
//! shows, in what order and for how long. It draws and words nothing: a notice holds a
//! message, which whoever draws it words, and the queue is handed those words only to time
//! a result.

#![cfg_attr(not(test), expect(dead_code, reason = "posted to from #2509"))]

use std::ffi::OsString;

use apertrust_engine::jobs::Message;
use apertrust_engine::session::Command;

use crate::actions::{ActionId, Registry};

/// The bottom lane's plates, at most.
const PLATES: usize = 2;
/// The results held, at most, shown or waiting.
const RESULTS: usize = 2;
/// A result's time is darktable's log's: these seconds, and one more for each
/// [`CHARS_PER_SECOND`] characters of its words.
const RESULT_SECONDS: f64 = 5.0;
const CHARS_PER_SECOND: usize = 40;

/// Something that happened, as it is posted.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub key: NoticeKey,
    /// A Fluent id and its arguments, worded each time it is drawn, so that a change of
    /// language rewords it.
    pub message: Message,
    pub action: Option<NoticeAction>,
    pub source: NoticeSource,
    /// The photo it is about.
    pub photo: Option<std::path::PathBuf>,
}

/// Which lane a notice goes to, how long it stays and how a screen reader hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    /// The feedback of a change made away from its control: the top lane's, built with
    /// step 118.3.
    Echo,
    /// Something that ended, shown for its time.
    Result,
    /// Something gone wrong, kept until it is closed or withdrawn.
    Problem,
}

/// What a later notice replaces or withdraws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoticeKey {
    /// No key: it replaces no notice and none withdraws it. Never a problem's.
    Unkeyed,
    Keyed {
        source: NoticeSource,
        /// What it says, as `save` or `batch`.
        topic: &'static str,
        /// What it says that of, as a photo's path or a batch's id; empty where the topic
        /// has one alone.
        subject: OsString,
    },
}

/// A notice's button.
#[derive(Clone, Debug, PartialEq)]
pub struct NoticeAction {
    /// The message id of its words.
    pub words: &'static str,
    pub run: Run,
    /// The registry's action that is its second way, so that no time limit stands between
    /// the person and it.
    pub elsewhere: ActionId,
}

/// What a notice's button does.
#[derive(Clone, Debug, PartialEq)]
pub enum Run {
    Action(ActionId),
    /// Boxed, a command being far larger than an id.
    Command(Box<Command>),
}

/// Who posted a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeSource {
    App,
    /// A tool, by its id.
    Tool(&'static str),
    Session,
    Library,
}

/// What is posted to the queue.
#[derive(Clone, Debug, PartialEq)]
pub enum Post {
    Show(Notice),
    /// A problem resolved, or a notice no longer true.
    Withdraw(NoticeKey),
}

/// Why a notice breaks the queue's rules ([`check`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Its button runs, or has as its second way, an action the registry lacks.
    UnknownAction(ActionId),
    /// An echo has no button.
    EchoWithAction,
    /// A problem has a key, so that a repeat replaces it and its owner can withdraw it.
    UnkeyedProblem,
}

/// Whether `notice` keeps the queue's rules, its actions looked up in `registry`.
pub fn check(notice: &Notice, registry: &Registry) -> Result<(), Refused> {
    if let Some(action) = &notice.action {
        if notice.kind == NoticeKind::Echo {
            return Err(Refused::EchoWithAction);
        }
        let run = match &action.run {
            Run::Action(id) => Some(*id),
            Run::Command(_) => None,
        };
        let mut ids = [Some(action.elsewhere), run].into_iter().flatten();
        if let Some(unknown) = ids.find(|id| registry.action(*id).is_none()) {
            return Err(Refused::UnknownAction(unknown));
        }
    }
    if notice.kind == NoticeKind::Problem && notice.key == NoticeKey::Unkeyed {
        return Err(Refused::UnkeyedProblem);
    }
    Ok(())
}

/// A notice the queue holds, as [`Notices::close`] names it. One replaced by its key keeps
/// its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoticeId(u64);

/// A plate of the bottom lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate<'a> {
    pub id: NoticeId,
    /// Counts the times its words changed in place: a screen reader hears a plate whose id
    /// and revision it has not heard.
    pub revision: u32,
    pub notice: &'a Notice,
    /// On the upper plate, how many notices wait for room, for its "+N more"; else 0.
    pub more: usize,
}

/// The queue. Problems come first, oldest first, and wait in order beyond the lane's room,
/// never pushed out or timed out. The newest results take the room they leave. A result's
/// time runs only while it is shown and seen, with neither the pointer nor the keyboard
/// focus on it.
#[derive(Debug, Default)]
pub struct Notices {
    /// Results and problems, in the order first posted.
    held: Vec<Held>,
    /// How many ids were given out.
    ids: u64,
    /// The plates the pointer and the keyboard focus are on.
    attended: [Option<NoticeId>; 2],
    /// The time of the last [`Notices::tick`].
    ticked: f64,
}

#[derive(Debug)]
struct Held {
    id: NoticeId,
    revision: u32,
    notice: Notice,
    /// A result's seconds left; none for a problem, which stays.
    left: Option<f64>,
    /// Whether its clock runs since the last tick.
    running: bool,
}

impl Notices {
    /// Shows or withdraws, as `post` says. `words` gives a message's words in the language
    /// shown, whose length sets a result's time. A notice that breaks the rules of
    /// [`check`] panics in debug builds and tests.
    pub fn post(
        &mut self,
        post: Post,
        registry: &Registry,
        words: impl FnOnce(&Message) -> String,
    ) {
        match post {
            Post::Show(notice) => self.show(notice, registry, words),
            Post::Withdraw(key) => self.withdraw(&key),
        }
    }

    /// A notice of the same key and kind is replaced, keeping its id, its time starting
    /// again. A problem keeps its place, oldest first; a result is said anew, so it is the
    /// newest, shown before an older one and pushed out after it.
    fn show(
        &mut self,
        notice: Notice,
        registry: &Registry,
        words: impl FnOnce(&Message) -> String,
    ) {
        if let Err(refused) = check(&notice, registry) {
            debug_assert!(false, "notice refused, {refused:?}: {notice:?}");
        }
        let left = match notice.kind {
            // The top lane comes with step 118.3: no echo is held before it.
            NoticeKind::Echo => return,
            NoticeKind::Result => Some(result_seconds(&words(&notice.message))),
            NoticeKind::Problem => None,
        };
        let same_key = self.keyed(&notice.key);
        match same_key {
            Some(at) if self.held[at].notice.kind == notice.kind => {
                let held = &mut self.held[at];
                if held.notice.message != notice.message {
                    held.revision += 1;
                }
                held.notice = notice;
                held.left = left;
                held.running = false;
                if held.notice.kind == NoticeKind::Result {
                    let held = self.held.remove(at);
                    self.held.push(held);
                }
            }
            // A new notice, and so is one whose key a notice of the other kind has.
            _ => {
                if let Some(at) = same_key {
                    self.held.remove(at);
                }
                self.ids += 1;
                self.held.push(Held {
                    id: NoticeId(self.ids),
                    revision: 0,
                    notice,
                    left,
                    running: false,
                });
            }
        }
        let is_result = |held: &Held| held.notice.kind == NoticeKind::Result;
        if self.held.iter().filter(|held| is_result(held)).count() > RESULTS
            && let Some(oldest) = self.held.iter().position(is_result)
        {
            self.held.remove(oldest);
        }
    }

    /// Takes out the notice of `key`, shown or waiting; nothing for [`NoticeKey::Unkeyed`].
    pub fn withdraw(&mut self, key: &NoticeKey) {
        if let Some(at) = self.keyed(key) {
            self.held.remove(at);
        }
    }

    /// Takes out the notice `id`, as its ✕ or Esc does.
    pub fn close(&mut self, id: NoticeId) {
        self.held.retain(|held| held.id != id);
    }

    /// The plates the pointer and the keyboard focus are on now, whose clocks stop from the
    /// next [`Notices::tick`] until they leave.
    pub fn attend(&mut self, hovered: Option<NoticeId>, focused: Option<NoticeId>) {
        self.attended = [hovered, focused];
    }

    /// Advances the clocks to `now`, in seconds, and takes out the results whose time is
    /// up. `seen` is whether the lane can be seen from now on, so the time since the last
    /// tick counts as that tick left it. Returns the seconds until the next result's time
    /// is up, if a clock runs, for the app to draw a frame then.
    pub fn tick(&mut self, now: f64, seen: bool) -> Option<f64> {
        let passed = (now - self.ticked).max(0.0);
        self.ticked = now;
        self.held.retain_mut(|held| match &mut held.left {
            Some(left) if held.running => {
                *left -= passed;
                *left > 0.0
            }
            _ => true,
        });
        let shown = self.shown();
        for (at, held) in self.held.iter_mut().enumerate() {
            held.running = seen && shown.contains(&at) && !self.attended.contains(&Some(held.id));
        }
        (self.held.iter())
            .filter(|held| held.running)
            .filter_map(|held| held.left)
            .min_by(f64::total_cmp)
    }

    /// The bottom lane's plates, the upper first: the newest of a kind is nearest the
    /// photo's edge.
    pub fn plates(&self) -> Vec<Plate<'_>> {
        let shown = self.shown();
        let waiting = self.held.len() - shown.len();
        (shown.into_iter().enumerate())
            .map(|(row, at)| {
                let held = &self.held[at];
                Plate {
                    id: held.id,
                    revision: held.revision,
                    notice: &held.notice,
                    more: if row == 0 { waiting } else { 0 },
                }
            })
            .collect()
    }

    /// The places in `held` of the notices shown, the upper first: the oldest problems,
    /// then the newest results there is room for.
    fn shown(&self) -> Vec<usize> {
        let of = |kind| {
            (self.held.iter().enumerate())
                .filter(move |(_, held)| held.notice.kind == kind)
                .map(|(at, _)| at)
        };
        let mut shown: Vec<usize> = of(NoticeKind::Problem).take(PLATES).collect();
        let results: Vec<usize> = of(NoticeKind::Result).collect();
        let room = PLATES - shown.len();
        shown.extend(&results[results.len().saturating_sub(room)..]);
        shown
    }

    /// The place in `held` of the notice of `key`.
    fn keyed(&self, key: &NoticeKey) -> Option<usize> {
        if *key == NoticeKey::Unkeyed {
            return None;
        }
        self.held.iter().position(|held| held.notice.key == *key)
    }
}

/// The seconds a result saying `words` stays.
fn result_seconds(words: &str) -> f64 {
    RESULT_SECONDS + (words.chars().count() / CHARS_PER_SECOND) as f64
}

#[cfg(test)]
mod tests;
