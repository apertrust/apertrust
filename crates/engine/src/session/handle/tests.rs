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

//! The session's handle with no engine thread: the count of the commands sent, and what
//! a zoomed round gives way to.

use super::*;

/// The values are due through the last command sent that the session reports them after:
/// a command on the edit moves it, one off the edit (a photo closed, its metadata set)
/// does not.
#[test]
fn values_are_due_through_the_last_command_that_reports_them() {
    let mut counter = Counter {
        sent: 0,
        valued: 0,
        commands: None,
    };
    assert_eq!(counter.send(Command::Undo), 1);
    assert_eq!(counter.valued, 1);
    counter.send(Command::Close);
    assert_eq!(counter.valued, 1, "Close reports no values");
    counter.send(Command::Redo);
    assert_eq!(counter.valued, 3);
    assert!(Command::Undo.reports_values() && !Command::Close.reports_values());
}

/// Each item `take_next` gives, by its kind, until none is left.
fn kinds_taken(
    first: &mut Option<Inbox>,
    carried: &mut VecDeque<Inbox>,
    received: &mpsc::Receiver<Inbox>,
) -> Vec<&'static str> {
    std::iter::from_fn(|| take_next(first, carried, received))
        .map(|item| match item {
            Inbox::Command(..) => "command",
            Inbox::Saved => "saved",
            Inbox::Evict => "evict",
            Inbox::SetupDone => "setup done",
            Inbox::Stop => "stop",
            Inbox::Task(_)
            | Inbox::Open(_)
            | Inbox::Newer
            | Inbox::Listing(_)
            | Inbox::Classified { .. }
            | Inbox::Route(_)
            | Inbox::BatchEnded
            | Inbox::Facts { .. }
            | Inbox::Fields { .. }
            | Inbox::Cards { .. } => "other",
        })
        .collect()
}

/// A zoomed round gives way only to a command, an open's stage or the stop (decision 99):
/// what arrives before one is carried, not waited for, and everything is taken next turn
/// in the order it came, the carried first, then what is left in the inbox.
#[test]
fn a_zoomed_round_gives_way_only_to_what_a_turn_answers_first() {
    let (inbox, received) = mpsc::channel();
    let mut carried = VecDeque::new();
    for item in [Inbox::Saved, Inbox::Evict, Inbox::SetupDone] {
        inbox.send(item).expect("the inbox takes it");
    }
    assert!(!arrived(&received, &mut carried), "none to answer first");
    assert_eq!(carried.len(), 3, "each carried");
    inbox
        .send(Inbox::Command(Instant::now(), Box::new(Command::Undo)))
        .expect("the inbox takes it");
    inbox.send(Inbox::Saved).expect("the inbox takes it");
    assert!(arrived(&received, &mut carried), "a command waits");
    assert!(arrived(&received, &mut carried), "it waits still");
    assert_eq!(carried.len(), 4, "the rest left in the inbox");
    inbox.send(Inbox::Stop).expect("the inbox takes it");
    let mut first = None;
    assert_eq!(
        kinds_taken(&mut first, &mut carried, &received),
        ["saved", "evict", "setup done", "command", "saved", "stop"]
    );
    inbox.send(Inbox::Stop).expect("the inbox takes it");
    assert!(arrived(&received, &mut carried), "the stop waits");
}
