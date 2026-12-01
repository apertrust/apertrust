// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2025  darktable developers (ported from src/control/jobs.c)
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

//! darktable's adding and scheduling, `dt_control_add_job` and `_control_schedule_job`
//! in `src/control/jobs.c` at the reference release, restated as pure functions over the
//! queues (decision 57): [`add`] and [`pick`] change only the [`Queues`] they are given,
//! with no threads, time or locks, so tables worked through darktable's code hold them.
//! The [`Control`](super::Control) calls them under its lock.

use std::collections::VecDeque;

use super::Queue;

/// darktable's `DT_CONTROL_FG_PRIORITY`: the priority a job of a foreground queue starts
/// with; a background queue's starts with 0.
pub const FG_PRIORITY: u8 = 4;

/// darktable's `DT_CONTROL_MAX_JOBS`: how many jobs `SystemForeground`'s stack holds.
pub const MAX_JOBS: usize = 30;

/// What tells two jobs apart for `SystemForeground`'s deduplication, darktable's
/// `_control_job_equal` without the queue, which [`add`] compares itself: the kind for
/// darktable's execute function (Apertrust's jobs have no state callback to compare),
/// then the key for its params' bytes, or the description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub kind: &'static str,
    pub key: Option<Vec<u8>>,
    pub description: String,
}

impl Identity {
    /// darktable's `_control_job_equal`: the keys compared where this one has a key that
    /// is not empty and the other's is as long, as darktable compares params by their
    /// size; otherwise the descriptions, so keys of different lengths fall back to the
    /// descriptions, as darktable's do.
    pub fn equal(&self, other: &Identity) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match (&self.key, &other.key) {
            (Some(mine), Some(theirs)) if !mine.is_empty() && mine.len() == theirs.len() => {
                mine == theirs
            }
            _ => self.description == other.description,
        }
    }
}

/// A job as the queues hold it: what identifies it and darktable's per-job priority,
/// which ageing raises while it heads its queue and which it keeps when it moves.
pub trait Scheduled {
    fn identity(&self) -> &Identity;
}

/// A queued job with its priority, darktable's `unsigned char priority`, saturating
/// here (difference J15).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry<J> {
    pub job: J,
    pub priority: u8,
}

/// darktable's `control->queues`: one list per [`Queue`], in [`Queue::ALL`]'s order, the
/// head at the front.
#[derive(Clone, Debug)]
pub struct Queues<J> {
    lists: [VecDeque<Entry<J>>; 5],
}

impl<J> Default for Queues<J> {
    fn default() -> Self {
        Self {
            lists: std::array::from_fn(|_| VecDeque::new()),
        }
    }
}

impl<J> Queues<J> {
    /// The jobs a queue holds, its head first.
    pub fn list(&self, queue: Queue) -> &VecDeque<Entry<J>> {
        &self.lists[queue as usize]
    }

    fn list_mut(&mut self, queue: Queue) -> &mut VecDeque<Entry<J>> {
        &mut self.lists[queue as usize]
    }

    /// Takes the first job of a queue that `matches` from it, as a cancel does.
    pub fn remove(&mut self, queue: Queue, matches: impl Fn(&J) -> bool) -> Option<Entry<J>> {
        let list = self.list_mut(queue);
        let at = list.iter().position(|entry| matches(&entry.job))?;
        list.remove(at)
    }

    /// Empties every queue, as a shutdown discards what waits, in queue order.
    pub fn drain(&mut self) -> Vec<(Queue, Entry<J>)> {
        let mut drained = Vec::new();
        for queue in Queue::ALL {
            drained.extend(self.list_mut(queue).drain(..).map(|entry| (queue, entry)));
        }
        drained
    }

    /// How many jobs wait in every queue together.
    pub fn len(&self) -> usize {
        self.lists.iter().map(VecDeque::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// What [`add`] did with a job.
#[derive(Debug, PartialEq, Eq)]
pub enum Added<J> {
    /// Queued, at the stack's top for `SystemForeground`, else at its queue's end; past
    /// [`MAX_JOBS`], `dropped` the stack's bottom job, discarded.
    Queued { dropped: Option<J> },
    /// An equal job was queued in `SystemForeground`: it moved to the top, keeping its
    /// priority, and the new one, handed back, is discarded.
    Moved { new: J },
    /// An equal job is running: the new one, handed back, is discarded.
    Running { new: J },
}

/// darktable's `dt_control_add_job` for one of the five queues, given the running jobs
/// with their queues (darktable's `control->job`). `SystemForeground` is a stack of at
/// most [`MAX_JOBS`] with deduplication: a job equal to a running one of that queue is
/// discarded; one equal to a queued one moves that one to the top and is discarded;
/// past the limit the bottom one is. The other queues are FIFOs. A job starts at
/// [`FG_PRIORITY`] in the foreground queues and at 0 in the rest.
pub fn add<J: Scheduled>(
    queues: &mut Queues<J>,
    running: &[(Queue, J)],
    queue: Queue,
    job: J,
) -> Added<J> {
    if queue != Queue::SystemForeground {
        queues.list_mut(queue).push_back(Entry {
            job,
            priority: queue.priority(),
        });
        return Added::Queued { dropped: None };
    }

    let equal = |other: &J| job.identity().equal(other.identity());
    if running
        .iter()
        .any(|(other_queue, other)| *other_queue == queue && equal(other))
    {
        return Added::Running { new: job };
    }

    let list = queues.list_mut(queue);
    if let Some(at) = list.iter().position(|entry| equal(&entry.job)) {
        let moved = list.remove(at).expect("the position is in the list");
        list.push_front(moved);
        return Added::Moved { new: job };
    }

    list.push_front(Entry {
        job,
        priority: FG_PRIORITY,
    });
    let dropped = if list.len() > MAX_JOBS {
        list.pop_back().map(|entry| entry.job)
    } else {
        None
    };
    Added::Queued { dropped }
}

/// darktable's `_control_schedule_job`: each queue's head in queue order, `UserExport`
/// skipped while an export runs; the head of strictly highest priority wins, so a tie
/// goes to the earlier queue; it leaves its queue, and every other queue's head gains
/// one priority, `UserExport`'s too while it is skipped. Returns the winner with its
/// queue and the priority it won with, or `None` when no head may run.
///
/// A priority stops at 255, where darktable's `unsigned char` wraps back to 0 after a
/// head has lost 256 times in a row, and then loses to every other (difference J15).
pub fn pick<J>(queues: &mut Queues<J>, export_running: bool) -> Option<(Queue, Entry<J>)> {
    let mut winner = None;
    let mut max_priority = -1;
    for queue in Queue::ALL {
        if export_running && queue == Queue::UserExport {
            continue;
        }
        if let Some(head) = queues.list(queue).front()
            && i32::from(head.priority) > max_priority
        {
            max_priority = i32::from(head.priority);
            winner = Some(queue);
        }
    }
    let winner = winner?;
    let entry = queues
        .list_mut(winner)
        .pop_front()
        .expect("the winner has a head");
    for queue in Queue::ALL {
        if queue == winner {
            continue;
        }
        if let Some(head) = queues.list_mut(queue).front_mut() {
            head.priority = head.priority.saturating_add(1);
        }
    }
    Some((winner, entry))
}

#[cfg(test)]
mod tests;
