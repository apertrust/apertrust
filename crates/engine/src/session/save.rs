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

//! The edit saving itself beside the photo (decisions 17 and 78; `docs/history.md`,
//! Behaviour): each completed change handed to the writer, a change never completed saved
//! as the photo closes, and a sidecar another program wrote meanwhile taken in.

use std::time::Instant;

use apertrust_library::ops as library;
use apertrust_tools::Moment;

use super::{Engine, Event, SessionError, fields, history, remember};
use crate::edit::Edit;
use crate::sidecar;

impl Engine {
    /// Whether the open photo's edit differs from what was last written: changed since,
    /// its last write failed, or its file was found changed and could not be read, so a
    /// write finds it again and takes it in once it reads. Never for an edit a newer
    /// Apertrust wrote, whose file stays as it was.
    pub(super) fn needs_save(&self) -> bool {
        self.open.as_ref().is_some_and(|open| {
            let again = open.unreadable.is_some() || self.writer.failed(&open.sidecar);
            open.view_only.is_none() && (open.unsaved || again)
        })
    }

    /// Whether the open photo's edit holds a change not yet handed to the writer, as a
    /// gesture's under way: unlike [`Self::needs_save`], not an edit whose last write failed.
    pub(super) fn unsaved(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| open.view_only.is_none() && open.unsaved)
    }

    /// Hands the open photo's edit to the writer, unless a newer Apertrust wrote it.
    pub(super) fn save(&mut self) {
        self.hand_over(false);
    }

    /// Hands the open photo's edit to the writer as one the file holds already, as after a
    /// cancel that leaves the edit handed over last: reported saved, and written only
    /// should that write have failed.
    pub(super) fn save_held(&mut self) {
        self.hand_over(true);
    }

    fn hand_over(&mut self, held: bool) {
        // Every command before it is answered by this write, but one whose pick is still
        // to come.
        let through = self.pickers.owed_through(self.applied);
        if let Some(open) = &mut self.open
            && open.view_only.is_none()
        {
            // A log of default steps alone, never in the file, waits for the first change
            // (decision 78): handed over as one the file holds, answered and not written,
            // wherever its end; but written with no step where it took the place of steps
            // the file may hold, by Compress, Truncate or Discard History.
            // A change of its fields alone writes the file with no step all the same
            // (decision 110), and leaves the photo unedited.
            let log_held = open.history.unwritten() && !open.history.cleared();
            let fields = std::mem::take(&mut open.fields_unsaved);
            let held = if log_held && !fields {
                true
            } else {
                open.history.handed();
                held
            };
            // A change handed over to be written edits the photo: it leaves the path of one
            // never edited for good, whatever it holds.
            if !held && !log_held {
                open.unedited = false;
            }
            // darktable's fields go into the first write, each with its clock.
            if !held {
                fields::stamp_darktable(&mut open.file, || open.history.stamp());
            }
            let xml = open.xml(self.operations, &self.tools, &self.build);
            if !held || self.writer.failed(&open.sidecar) {
                // The edit's hash, the fields left out: a rating renders nothing anew.
                if !log_held {
                    let hash = library::edit_hash(xml.as_bytes());
                    if open.thumbnail_hash != Some(hash) {
                        self.thumbnails
                            .rendered
                            .invalidate(&open.sidecar.with_extension(""));
                    }
                    open.thumbnail_hash = Some(hash);
                    open.thumbnail_saved_at = None;
                }
                open.written = true;
            }
            // The thumbnail waits for the write by the number the writer reports.
            open.thumbnail_through = Some(through);
            let base = open.history.base();
            self.writer
                .write(open.sidecar.clone(), xml, through, held, base);
            #[cfg(test)]
            {
                self.seams.handed += 1;
            }
            // The file holds the log, whose fold is the edit but for a change not yet a
            // step, as a gesture a batch began after completing a change: that is still to
            // write, and so is the edit before a gesture where it is not the log's fold. A
            // clamp or a redraw of the fold alone is never a step, and nothing to write.
            open.unsaved = !history::as_read_only(open);
            if let Some(gesture) = &mut open.gesture {
                gesture.unsaved = !open.history.holds(&gesture.edit);
            }
        }
    }

    /// Before the photo closes: saves a change never completed, which becomes a history
    /// step, and writes again an edit whose last write failed, once any write still under
    /// way is done.
    pub(super) fn save_unsaved(&mut self) -> Vec<Event> {
        self.step_pending();
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let sidecar = open.sidecar.clone();
        self.writer.flush(Some(&sidecar));
        if self.needs_save() {
            self.save();
            // Written before the photo goes, as the next photo's open would wait for it
            // anyway, so a newer file the write finds is taken in.
            self.writer.flush(Some(&sidecar));
        }
        // A newer file a write found is taken in and its log written; one it cannot write
        // over is told, as the photo's last word.
        let mut events = self.newer_file(true);
        self.writer.flush(Some(&sidecar));
        // Another program may write again between the take-in and its write: taken in again,
        // twice more, then told, so the photo never closes on a conflict left unread.
        for _ in 0..2 {
            if !self.writer.has_newer(&sidecar) {
                break;
            }
            events.extend(self.newer_file(true));
            self.writer.flush(Some(&sidecar));
        }
        if self.writer.has_newer(&sidecar) {
            tracing::warn!(target: "pipe", "{} kept changing as the photo closed: not saved", sidecar.display());
            events.push(Event::Failed(SessionError::NotSaved {
                path: sidecar.clone(),
                through: self.applied,
                error: Box::new(SessionError::StillChanging),
            }));
        }
        events
            .into_iter()
            .filter(|event| matches!(event, Event::Failed(_)))
            .collect()
    }

    /// The live photo's sidecar as the writer found it, changed by another program, taken
    /// in (`docs/history.md`, Behaviour), compared with what the session last read or the
    /// writer last wrote ([`history::Base`]):
    ///
    /// - one holding nothing newer by its clock vector, every machine's clock at or below
    ///   the base's, as an older copy put back or one removed, is not taken in: the
    ///   session's log is written over it, with nothing to tell;
    /// - one a newer Apertrust wrote, or with a [`sidecar::Problem`], is shown as it reads,
    ///   for viewing only: `Opened` again with its reason, its values and history, the
    ///   steps not yet saved reported unwritten, and a tool's picker turned off;
    /// - one that cannot be read is reported once, and nothing is written over it: each
    ///   later write finds it again, until it reads;
    /// - any other is taken in: the steps not yet saved laid on its log after its end, the
    ///   change not yet a step, a gesture under way among them, kept on top, then written,
    ///   with `Values`, `History` and a frame where the edit changed, none of it rendered
    ///   while the photo `closing`;
    ///
    /// and `Rating` and `Rated` where taking it in changed the open photo's rating, and
    /// `Metadata` where it changed its fields or its copy's name.
    pub(super) fn newer_file(&mut self, closing: bool) -> Vec<Event> {
        let rating = self.open_rating();
        let beside = self.open_beside();
        let mut events = self.take_newer_file(closing);
        events.extend(self.rating_events(rating));
        events.extend(self.metadata_events(beside));
        events
    }

    /// [`Self::newer_file`] but for its rating's events.
    fn take_newer_file(&mut self, closing: bool) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(open) = &mut self.open else {
            return events;
        };
        let Some(snapshot) = self.writer.take_newer(&open.sidecar) else {
            return events;
        };
        #[cfg(test)]
        if let Some(taking) = &mut self.seams.taking {
            taking();
        }
        let name = sidecar::file_name(&open.sidecar).into_owned();
        let (modified, stamp) = (snapshot.changed(), snapshot.stamp());
        let existed = stamp.is_some();
        let loaded = match snapshot.xml() {
            Ok(Some(xml)) => {
                let loaded = sidecar::from_xml_at(
                    &xml,
                    modified,
                    self.operations,
                    &self.tools,
                    self.retired,
                );
                loaded.map_err(SessionError::Sidecar)
            }
            // Removed: no clock past the base's, so the session's log is written over it.
            Ok(None) => Ok(sidecar::Loaded {
                edit: Edit::default(),
                log: crate::history::Log::default(),
                version: sidecar::COPIES_VERSION,
                build: None,
                newer: None,
                problems: Vec::new(),
                warnings: Vec::new(),
                file: sidecar::Edits::new(""),
            }),
            Err(error) => Err(SessionError::Sidecar(sidecar::SidecarError::Io(error))),
        };
        let loaded = match loaded {
            Ok(loaded) => loaded,
            Err(error) => {
                // The writer keeps the stamp it had, so it never writes over this file. Each
                // write it dropped is answered, so a client waiting for one stops waiting;
                // the log says it once a file.
                if open.unreadable != Some(stamp) {
                    tracing::warn!(target: "pipe", "{name} changed and cannot be read, so it is not written over: {error}");
                    open.unreadable = Some(stamp);
                }
                // Through what a write handed over now answers: a command whose pick is
                // still to come is answered by a later one (decision 79).
                let through = self.pickers.owed_through(self.applied);
                events.push(Event::Failed(SessionError::NotSaved {
                    path: open.sidecar.clone(),
                    through,
                    error: Box::new(error),
                }));
                return events;
            }
        };
        open.unreadable = None;
        let base = self.writer.base();
        let path = open.sidecar.clone();
        if base.covers(loaded.clocks()) && loaded.view_only().is_none() {
            tracing::debug!(target: "pipe", "{name} changed, holding nothing newer: written over");
            self.writer.adopt(&path, stamp, (*base).clone());
            // What else the file holds is kept: other tools' properties, as a rating, and
            // the other virtual copies, whatever another program changed of them.
            if existed {
                open.take_file(loaded.file);
            }
            open.unsaved = true;
            self.save();
            return events;
        }
        let before = open.edit.clone();
        if let Some(view_only) = loaded.view_only() {
            tracing::warn!(target: "pipe", "{name} changed, now for viewing only: {view_only}");
            let unsaved = (open.history.base() != *base
                && (!open.history.unwritten() || open.history.cleared()))
                || !history::as_read_only(open);
            if unsaved {
                events.push(Event::Failed(SessionError::NotSaved {
                    path: path.clone(),
                    through: self.applied,
                    error: Box::new(SessionError::ViewOnly(view_only.clone())),
                }));
            }
            let clocks = loaded.clocks().to_vec();
            // Part of its history cannot be read: the file the writer compares from now on,
            // and lays Discard History's fresh log on, the only write it takes while
            // view-only. A newer build's is never written, so the stamp before it stays.
            if matches!(view_only.reason, sidecar::Reason::Unreadable(_)) {
                self.writer
                    .adopt(&path, stamp, history::Base::of(&loaded.log, &clocks));
                open.take_file(loaded.file);
            }
            open.history = history::PhotoHistory::read(loaded.log, clocks, &[]);
            open.history.set_reader(&self.tools, &open.image);
            open.edit = loaded.edit;
            // Shown as read, redrawn but not clamped, in the session alone: it is never
            // written.
            open.edit.redraw(&self.tools, &open.image);
            open.remember(&self.tools, Moment::Redrawn, None);
            open.view_only = Some(view_only.clone());
            open.gesture = None;
            open.unsaved = false;
            open.photo.view_only = Some(view_only);
            *open.photo.image = open.image.clone();
            let photo = open.photo.clone();
            events.insert(0, Event::Opened(photo));
            // A tool's picker writes the edit, which no longer takes a change.
            self.tool_picker_off(&mut events);
        } else {
            tracing::debug!(target: "pipe", "{name} changed: its steps taken in");
            for warning in &loaded.warnings {
                tracing::warn!(target: "pipe", "{name}: {warning}");
            }
            let clocks = loaded.clocks().to_vec();
            self.writer
                .adopt(&path, stamp, history::Base::of(&loaded.log, &clocks));
            open.take_file(loaded.file);
            // What the changes not yet a step are measured from: the old fold, but for a
            // tool the edit holds as the fold as read, so that neither a clamp nor a redraw,
            // nor a pick's value the redraw would change, is laid over the newer file's tool.
            let from = open.history.baseline(&open.edit);
            let gesture_from = (open.gesture.as_ref()).map(|g| open.history.baseline(&g.edit));
            let (_, kept) = open.history.take_in(loaded.log, clocks, &base);
            if !kept {
                tracing::warn!(target: "pipe", "{name}: another program moved the end of its history, so the session's move since its last save is not kept");
                events.push(Event::Failed(SessionError::MoveNotKept {
                    path: path.clone(),
                }));
            }
            // The changes not yet a step laid on the newer fold, then read in turn.
            let now = open.history.stepped().clone();
            if let (Some(gesture), Some(from)) = (&mut open.gesture, gesture_from) {
                let rebased = crate::history::rebase(&gesture.edit, &from, &now);
                gesture.edit = open.history.read_of(&rebased);
                // Its memories follow the edit a cancel puts back, as the open ones do.
                let (memories, image) = (&mut gesture.memories, &open.image);
                remember(
                    memories,
                    &gesture.edit,
                    image,
                    &self.tools,
                    Moment::Redrawn,
                    None,
                );
            }
            open.edit = crate::history::rebase(&open.edit, &from, &now);
            history::as_read(&mut open.edit, &self.tools, &open.image);
            open.remember(&self.tools, Moment::Redrawn, None);
            open.held.prune(&open.edit);
            open.unsaved = true;
        }
        let changed = self.open.as_ref().is_some_and(|open| open.edit != before);
        self.edited_events(&mut events, changed, closing);
        events
    }

    /// What follows a change of the open photo's edit made outside a batch of commands, a
    /// newer file taken in or a batch on several photos reaching it live, after `events`:
    /// its values and history, its view, its save, and where the edit `changed`, its frame;
    /// as it closes, its view and frame not told.
    pub(super) fn edited_events(&mut self, events: &mut Vec<Event>, changed: bool, closing: bool) {
        let facts = events.len();
        self.count_raw_histogram(events);
        let Some(open) = &mut self.open else {
            return;
        };
        events.push(Event::Values(open.values(
            self.operations,
            &self.tools,
            self.applied,
        )));
        events.extend(self.history_event());
        // An edit taken in may turn the photo; as it closes, its events but failures are
        // dropped, so nothing is told, nor taken as told.
        if !closing {
            events.extend(self.view_event());
        }
        if self.needs_save() {
            self.save();
        }
        if changed && !closing && self.open.as_ref().is_some_and(|open| open.input.is_some()) {
            let rendered = self.render(Instant::now(), false, events);
            self.view.answer(&rendered, events, facts);
            match rendered {
                Ok(Some(frame)) => events.push(Event::Frame(frame)),
                Ok(None) => {}
                Err(error) => events.push(Event::Failed(error)),
            }
        }
    }
}
