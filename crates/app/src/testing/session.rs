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

//! A recorded session (decision 120): what the app's frame sends, kept for the test to
//! read, and the events the test queues, handed out as the session's.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use apertrust_engine::session::{Command, Event};

use crate::session_link::SessionLink;
use crate::task;

/// What answers each command as it is sent, with its number: the events it gives, queued
/// after those already waiting.
pub(crate) type Responder = Box<dyn FnMut(&Command, u64) -> Vec<Event>>;

/// A session that sends nowhere: it numbers each command on one counter its senders share,
/// keeps them in order, reports values after those the engine reports them after
/// ([`Command::reports_values`]), and hands out the events the test queues, oldest
/// first, and those its responder, where it has one, answers a command with. A clone is a
/// handle on the same record, the test's beside the app's.
#[derive(Clone, Default)]
pub(crate) struct Recorded(Rc<Record>);

#[derive(Default)]
struct Record {
    sent: RefCell<Vec<Command>>,
    valued: Cell<u64>,
    events: RefCell<VecDeque<Event>>,
    responder: RefCell<Option<Responder>>,
}

impl Recorded {
    /// The session for the app, a handle on this record.
    pub(crate) fn link(&self) -> Box<dyn SessionLink> {
        Box::new(self.clone())
    }

    /// Answers each command sent from now on with `responder`.
    pub(crate) fn answer(&self, responder: impl FnMut(&Command, u64) -> Vec<Event> + 'static) {
        *self.0.responder.borrow_mut() = Some(Box::new(responder));
    }

    /// Every command sent, in the order of their numbers, the first numbered 1.
    pub(crate) fn sent(&self) -> Vec<Command> {
        self.0.sent.borrow().clone()
    }

    /// How many commands have been sent: the number of the last.
    pub(crate) fn count(&self) -> u64 {
        self.0.sent.borrow().len() as u64
    }

    /// Queues `event`, handed out after those waiting.
    pub(crate) fn queue(&self, event: Event) {
        self.0.events.borrow_mut().push_back(event);
    }
}

impl SessionLink for Recorded {
    fn send(&self, command: Command) -> u64 {
        let number = {
            let mut sent = self.0.sent.borrow_mut();
            sent.push(command.clone());
            sent.len() as u64
        };
        if command.reports_values() {
            self.0.valued.set(number);
        }
        if let Some(responder) = self.0.responder.borrow_mut().as_mut() {
            let answered = responder(&command, number);
            self.0.events.borrow_mut().extend(answered);
        }
        number
    }

    fn sender(&self) -> task::Sender {
        let record = self.clone();
        Box::new(move |command| record.send(command))
    }

    fn values_due(&self) -> u64 {
        self.0.valued.get()
    }

    fn events(&self) -> Vec<Event> {
        self.0.events.borrow_mut().drain(..).collect()
    }
}
