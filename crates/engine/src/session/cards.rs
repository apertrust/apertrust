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

//! A card coming in, in the session (decision 85; `docs/library.md`, Import in folder
//! mode): while a client watches, the volumes mounted are read every [`PERIOD`] on a
//! thread of the watch's own, and the cards come in or gone since the read before
//! ([`library::card_changes`]) go to the engine thread as [`Inbox::Cards`]. There each card
//! come in is counted for its new photos by a job on darktable's `SystemBackground` queue
//! with no progress, so the jobs window never shows it, and each card gone has its count
//! cancelled and is told out. The first read finds the cards in already, so each is counted
//! as the watch starts; a watch replacing another also tells out the cards the one before
//! knew that are gone by then. A count that could not read its card, which tells nothing,
//! is tried again at the next read while the card is in, once a read at most. A read that
//! does not come in time, as where a share hangs ([`volumes::mounts`]), tells nothing: the
//! cards known stay in, uncounted again, until a read comes.
//!
//! A count tells its card in under a lock the engine thread takes to mark the card out
//! before telling it so, so a count ending as its card goes never tells the card in after
//! it is told out.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use apertrust_library::ops::{self as library, CardChanges, Counted, Fingerprints, Trees, Volume};
use apertrust_library::volumes::{self, System};

use super::{Engine, Event, Inbox, Jobs, LibraryEvent, Outbox, cards};
use crate::jobs::{self, JobId, Queue};

/// How often the volumes are read while a client watches: a card shows within a few
/// seconds of its mount, which itself takes the system a second or two, and a read, a
/// system call for each mount and a look at each volume's top, costs about 12 ms on the
/// M4 with a share mounted, under half a percent of one core.
pub(super) const PERIOD: Duration = Duration::from_secs(3);

/// How a watch reads the volumes mounted, and how often: the system's, every [`PERIOD`],
/// or a test's.
#[derive(Clone)]
pub(super) struct Reader {
    /// The volumes, `None` for a read that did not come in time.
    pub read: Arc<dyn Fn() -> Option<Vec<Volume>> + Send + Sync>,
    pub period: Duration,
    /// Holds each count before it begins, for a test.
    #[cfg(test)]
    pub hold: Option<crate::testing::Hold>,
}

impl Default for Reader {
    fn default() -> Self {
        Reader {
            read: Arc::new(|| {
                volumes::mounts().map(|mounts| volumes::volumes(&mounts, System::THIS))
            }),
            period: PERIOD,
            #[cfg(test)]
            hold: None,
        }
    }
}

/// A watch of the cards, as a `WatchCards` started it, which the next one or a
/// `StopWatchingCards` ends.
pub(super) struct Watch {
    /// Its command's number, which its reads name, so one of a watch ended is dropped.
    number: u64,
    trees: Trees,
    #[cfg(test)]
    hold: Option<crate::testing::Hold>,
    /// Dropped with the watch, it ends the reading thread as it next wakes.
    _stop: mpsc::Sender<()>,
    /// Each card in, by its mount point, and its count.
    cards: HashMap<PathBuf, Count>,
    /// The cards the watch before knew, until the first read here reaches the engine
    /// thread, so a watch replacing this one before then still tells out those gone.
    inherited: Vec<PathBuf>,
    /// The cards whose counts could not read them, which the reading thread tells come in
    /// again at its next read while they are in, so each is counted again.
    unread: Arc<Mutex<Vec<Volume>>>,
}

/// A card's count: its job, and whether the card is out, which ends what it tells.
struct Count {
    job: JobId,
    out: Arc<Mutex<bool>>,
}

impl Count {
    /// The card out: nothing more is told of it, and its count is cancelled.
    fn end(&self, jobs: &Jobs) {
        *self.out.lock().unwrap_or_else(PoisonError::into_inner) = true;
        jobs.control.cancel(self.job);
    }
}

impl Watch {
    /// Watches the cards for the command numbered `number`, counting against `trees`: the
    /// volumes read by `reader` on a thread of its own, their changes sent to `inbox`, the
    /// first read's with the cards of `was_in`, those the watch before knew, gone by then.
    /// None where the thread cannot start, which is logged.
    pub fn start(
        number: u64,
        trees: Trees,
        reader: &Reader,
        inbox: mpsc::Sender<Inbox>,
        was_in: Vec<PathBuf>,
    ) -> Option<Watch> {
        let (stop, stopped) = mpsc::channel();
        let unread = Arc::new(Mutex::new(Vec::new()));
        let reading = {
            let (reader, unread) = (reader.clone(), Arc::clone(&unread));
            thread::Builder::new().name("cards".to_owned()).spawn({
                let was_in = was_in.clone();
                move || read(number, &reader, &inbox, &stopped, was_in, &unread)
            })
        };
        if let Err(error) = reading {
            tracing::warn!("the cards cannot be watched: {error}");
            return None;
        }
        Some(Watch {
            number,
            trees,
            #[cfg(test)]
            hold: reader.hold.clone(),
            _stop: stop,
            cards: HashMap::new(),
            inherited: was_in,
            unread,
        })
    }

    /// The cards in as the watch knows them, by their mount points, with those inherited
    /// its first read has not settled yet: what a watch replacing it starts from.
    pub fn cards_in(&self) -> Vec<PathBuf> {
        let inherited = self.inherited.iter();
        (self.cards.keys()).chain(inherited).cloned().collect()
    }

    /// Ends the watch: every count cancelled, nothing more told of the cards.
    pub fn end(self, jobs: &Jobs) {
        for count in self.cards.values() {
            count.end(jobs);
        }
    }

    /// [`Inbox::Cards`] from the watch numbered `watch`, this one alone: each card gone has
    /// its count cancelled and is told out, `CardOut`; then each card come in is counted
    /// by a job of kind `card` on darktable's `SystemBackground` queue with no progress, its
    /// fingerprints through the session's memo, and told in with its new photos, `CardIn`;
    /// a count that could not read its card is handed to the reading thread, which tells
    /// the card come in again at its next read while it is in.
    pub fn changed(
        &mut self,
        watch: u64,
        changes: CardChanges,
        jobs: &mut Jobs,
        fingerprints: &Arc<Fingerprints>,
    ) {
        if watch != self.number {
            return;
        }
        // The first read tells each card inherited gone or come in again.
        self.inherited.clear();
        for mount_point in changes.gone {
            // Any `CardIn` of its count has gone out by now, and none goes after; a card the
            // watch before knew has none here, its count ended with that watch.
            if let Some(count) = self.cards.remove(&mount_point) {
                count.end(jobs);
            }
            jobs.outbox
                .send(Event::Library(LibraryEvent::CardOut { mount_point }));
        }
        for card in changes.came {
            let mount_point = card.mount_point.clone();
            let count = self.count(card, jobs, fingerprints);
            if let Some(older) = self.cards.insert(mount_point, count) {
                older.end(jobs);
            }
        }
    }

    /// `card` counted by a job against the watch's trees; where the count could not read
    /// the card, and the card is not out, it is added to the cards unread.
    fn count(&self, card: Volume, jobs: &mut Jobs, fingerprints: &Arc<Fingerprints>) -> Count {
        let out = Arc::new(Mutex::new(false));
        let (trees, fingerprints) = (self.trees.clone(), Arc::clone(fingerprints));
        let (told, outbox) = (Arc::clone(&out), jobs.outbox.clone());
        let unread = Arc::clone(&self.unread);
        let description = format!("counting the new photos on {}", card.name);
        #[cfg(test)]
        let hold = self.hold.clone();
        let job = jobs.add(self.number, Queue::SystemBackground, |_| {
            jobs::Job::new("card", description, move |context| {
                #[cfg(test)]
                if let Some(hold) = &hold
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                let tell = |event| tell(&told, &outbox, event);
                let cancel = || context.cancelled();
                let counted = library::count_card(&card, &trees, &fingerprints, &tell, &cancel);
                let is_out = told.lock().unwrap_or_else(PoisonError::into_inner);
                if counted == Counted::CardUnread && !*is_out {
                    (unread.lock().unwrap_or_else(PoisonError::into_inner)).push(card);
                }
                Ok(())
            })
        });
        Count { job, out }
    }
}

/// Tells `event` of a card through `outbox` unless the card is `out`.
fn tell(out: &Mutex<bool>, outbox: &Outbox, event: LibraryEvent) {
    let out = out.lock().unwrap_or_else(PoisonError::into_inner);
    if !*out {
        outbox.send(Event::Library(event));
    }
}

/// The reading thread of the watch numbered `number`: the volumes read by `reader` at once
/// and then every period, each read's changes from the one before sent to `inbox`, the
/// first's with the cards of `was_in` no card is at now gone, and each with the cards
/// `unread` holds that are still in told come in again, `unread` emptied, until
/// `stopped`'s sender is dropped or the engine thread has gone. A read that did not come
/// changes nothing: the next is compared with the one before it.
fn read(
    number: u64,
    reader: &Reader,
    inbox: &mpsc::Sender<Inbox>,
    stopped: &mpsc::Receiver<()>,
    mut was_in: Vec<PathBuf>,
    unread: &Mutex<Vec<Volume>>,
) {
    let mut before = Vec::new();
    let waited = || {
        matches!(
            stopped.recv_timeout(reader.period),
            Err(RecvTimeoutError::Timeout)
        )
    };
    loop {
        let Some(now) = (reader.read)() else {
            if !waited() {
                return;
            }
            continue;
        };
        let mut changes = library::card_changes(&before, &now);
        let retried = std::mem::take(&mut *unread.lock().unwrap_or_else(PoisonError::into_inner));
        for card in retried {
            // A card gone, or another at its mount point, is told by the changes alone.
            let again = !changes
                .came
                .iter()
                .any(|came| came.mount_point == card.mount_point);
            if again
                && library::card_changes(std::slice::from_ref(&card), &now)
                    .gone
                    .is_empty()
            {
                changes.came.push(card);
            }
        }
        let came = &changes.came;
        let gone = std::mem::take(&mut was_in)
            .into_iter()
            .filter(|point| !came.iter().any(|card| card.mount_point == *point));
        changes.gone.extend(gone.collect::<Vec<_>>());
        if !changes.is_empty()
            && inbox
                .send(Inbox::Cards {
                    watch: number,
                    changes,
                })
                .is_err()
        {
            return;
        }
        before = now;
        if !waited() {
            return;
        }
    }
}

impl Engine {
    /// [`LibraryCommand::WatchCards`], the command numbered [`Self::applied`] (decision 85,
    /// A card coming in): the watch before it ended, the volumes read every few seconds on
    /// a thread of the watch's own and each card in counted against `trees`
    /// ([`cards::Watch`]), whatever folder is open, or none; a card the watch before knew
    /// that is gone by the new one's first read told out.
    ///
    /// [`LibraryCommand::WatchCards`]: super::LibraryCommand::WatchCards
    pub(super) fn watch_cards(&mut self, trees: library::Trees) {
        let was_in = (self.import.cards.as_ref()).map_or_else(Vec::new, cards::Watch::cards_in);
        self.stop_watching_cards();
        let (inbox, reader) = (self.jobs.inbox.clone(), &self.import.card_reader);
        self.import.cards = cards::Watch::start(self.applied, trees, reader, inbox, was_in);
    }

    /// [`LibraryCommand::StopWatchingCards`]: the watch ended, its counts cancelled.
    ///
    /// [`LibraryCommand::StopWatchingCards`]: super::LibraryCommand::StopWatchingCards
    pub(super) fn stop_watching_cards(&mut self) {
        if let Some(watch) = self.import.cards.take() {
            watch.end(&self.jobs);
        }
    }

    /// [`Inbox::Cards`]: the cards the watch numbered `watch` found come in or gone, for
    /// the watch now alone ([`cards::Watch::changed`]).
    pub(super) fn cards_changed(&mut self, watch: u64, changes: library::CardChanges) {
        if let Some(cards) = self.import.cards.as_mut() {
            cards.changed(watch, changes, &mut self.jobs, &self.fingerprints);
        }
    }
}

#[cfg(test)]
mod tests;
