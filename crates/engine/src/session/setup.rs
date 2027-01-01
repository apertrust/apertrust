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

//! Setup work a plan on the engine thread left out, run as jobs (decision 179;
//! `docs/engine.md`, Planning). Every plan the engine thread builds sets
//! `ImageContext::defer_setup` ([`super::photo_mode::live`], the rendered thumbnail's
//! plan), so an operation's `prepare` leaves out setup work that may take long and the plan
//! lists it ([`Plan::deferred`](crate::pipeline::Plan::deferred)). For each of a live
//! plan's, the session adds an `operation-setup` job on `SystemForeground`, deduplicated by
//! the operation's id and the work's key, with no progress, so it shows nowhere, whose body
//! calls `Operation::run_setup` on a worker and never checks for a cancel. Its end sends the
//! engine thread [`Inbox::SetupDone`]: a frame rendered meanwhile went out pending
//! (`Frame::setup_pending`), and the live frame is planned again, the exact one following
//! with no command. The live photo's rendered thumbnail waits for the jobs too.

use std::sync::mpsc;
use std::time::Instant;

use apertrust_base::jobs::Control;
use apertrust_plugin::Operation;

use super::{Engine, Event, Inbox};
use crate::jobs::{Job, Queue};
use crate::pipeline::Deferred;

/// The kind of an operation's setup job, as `-d control` names it.
pub(super) const KIND: &str = "operation-setup";

/// What the live frame waits for of the operations' setup work.
#[derive(Default)]
pub(super) struct Setup {
    /// The setup work the plans of the render under way left out, the fitted pipeline's,
    /// the detail's and its rounds', whose jobs it adds once it has planned.
    pub(super) planned: Vec<Deferred>,
    /// Since when the frame shown has stood in for an exact one, rendered from a plan with
    /// setup work left out: the first command it answers. `None` where it is exact.
    pub(super) behind: Option<Instant>,
    /// Whether a setup job has ended since the turn before.
    pub(super) ended: bool,
}

/// Adds an `operation-setup` job for each of `deferred` on `control`, each running its
/// operation's `run_setup`, found among `operations`, and then waking the engine thread
/// through `inbox`. One equal to a job queued or running, by the operation's id and the
/// work's key, is left to that one ([`Queue::SystemForeground`]'s deduplication).
pub(super) fn add(
    control: &Control,
    inbox: &mpsc::Sender<Inbox>,
    operations: &'static [&'static dyn Operation],
    deferred: &[Deferred],
) {
    for Deferred {
        operation: id,
        work,
    } in deferred
    {
        let Some(&operation) = (operations.iter()).find(|op| op.manifest().id == *id) else {
            continue;
        };
        let mut key = id.as_bytes().to_vec();
        key.push(0);
        key.extend_from_slice(&work.key);
        let bytes: String = work.key.iter().map(|byte| format!("{byte:02x}")).collect();
        let (work, inbox) = (work.clone(), inbox.clone());
        let job = Job::new(KIND, format!("{id}'s setup {bytes}"), move |_| {
            // Its end wakes the engine thread, a panic's too, so no frame waits for a job
            // that has gone.
            let _ended = Ended(inbox);
            operation.run_setup(&work);
            Ok(())
        });
        control.add(Queue::SystemForeground, job.dedup(key));
    }
}

/// Sends [`Inbox::SetupDone`] as it drops.
struct Ended(mpsc::Sender<Inbox>);

impl Drop for Ended {
    fn drop(&mut self) {
        // An engine thread that has gone plans nothing again.
        let _ = self.0.send(Inbox::SetupDone);
    }
}

impl Engine {
    /// Adds the jobs of `deferred` ([`add`]).
    pub(super) fn add_setup(&self, deferred: &[Deferred]) {
        add(
            &self.jobs.control,
            &self.jobs.inbox,
            self.operations,
            deferred,
        );
    }

    /// A setup job has ended: the live frame is planned again at the turn's end where the
    /// frame shown waits for one ([`Self::setup_frame`]), and the live photo's thumbnail
    /// is due, should it wait for one.
    pub(super) fn setup_ended(&mut self) {
        self.setup.ended = true;
        if let Some(open) = &self.open {
            let path = open.sidecar.path.with_extension("");
            self.thumbnails.rendered.due(&path);
        }
    }

    /// Whether the turn plans the live frame again: a setup job ended since the turn
    /// before, and the frame shown was rendered from a plan with setup work left out.
    pub(super) fn setup_due(&self) -> bool {
        self.setup.ended && self.setup.behind.is_some()
    }

    /// The live frame planned again after a setup job ended, where the frame shown stood in
    /// for the exact one: rendered whatever the pipelines rendered last, since a job's
    /// result may leave every key as it was, as a search that decides nothing does, and
    /// only a frame of its own is not pending. As the drag's step it follows, while a
    /// gesture is under way. Its latency counts from the first command the pending frame
    /// answered.
    pub(super) fn setup_frame(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.setup.ended = false;
        let Some(since) = self.setup.behind else {
            return events;
        };
        if let Some(open) = &mut self.open {
            if let Some(pipeline) = &mut open.viewport.pipeline {
                pipeline.forget_render();
            }
            if let Some(detail) = &mut open.viewport.detail {
                detail.pipeline.forget_render();
            }
        }
        let rendered = self.render(since, self.dragging(true), &mut events);
        self.view.answer(&rendered, &mut events, 0);
        match rendered {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        events
    }
}
