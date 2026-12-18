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

//! Folders through the session (decisions 46 and 54; `docs/library.md`): each
//! [`LibraryCommand`], a folder's reading, the tree's walk and its subfolders among them,
//! each a job on darktable's control (decision 57), their events going out as
//! [`Event::Library`].

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use apertrust_library::ops::{self as library, LibraryCommand, LibraryEvent};

use super::{Engine, Event, Inbox};
use crate::jobs::{self, JobId, Queue};

/// The folder open, or the photos opened alone, and the jobs listing them: what an open or
/// a close of the library cancels and starts.
#[derive(Default)]
pub(super) struct State {
    /// The job reading the folder last opened, which the next open or a close cancels, and
    /// whether its last chunk or its failure, or a cancel, came first: whichever does
    /// stands ([`Engine::cancel_job`]).
    pub(super) reading: Option<(JobId, Arc<AtomicBool>)>,
    /// The folder last opened, with its open's number, whose thumbnails are asked for.
    pub(super) shown: Option<(u64, PathBuf)>,
    /// The number of the latest open or close, which the thumbnails of photos opened alone
    /// name; 0 before any.
    pub(super) latest_library: u64,
    /// The jobs listing subfolders inside that folder's tree, which the next open or a close
    /// cancels.
    pub(super) subfolders: Vec<JobId>,
    /// The root of the tree whose subfolders are listed: the first folder opened, kept
    /// while each later open lies inside it, as Collections shows a folder inside its tree,
    /// so the siblings of the folder last opened can be listed; a close forgets it.
    pub(super) tree: Option<PathBuf>,
    /// The job walking that tree for each folder's raw count ([`library::walk`]), which a
    /// new root or a close cancels, and an open inside the tree leaves running.
    pub(super) walk: Option<JobId>,
    /// The job reading the edit states of the photos opened alone, which the next open or
    /// close cancels.
    pub(super) alone: Option<JobId>,
}

impl Engine {
    /// [`Command::Library`], the command numbered [`Self::applied`]. An open cancels the
    /// folder's reading before it and reads the new one as a job on darktable's
    /// `UserBackground` queue, a folder's reading as darktable's film import (decision 57),
    /// cancellable, its events going out as [`Event::Library`]. A close cancels the reading
    /// and answers at once; photos opened alone close it too, answered by nothing, and are
    /// the selection's collection ([`Self::photos_alone`]). Each cancels the thumbnails and
    /// subfolders asked for before it. An open outside [`State::tree`] becomes the tree's
    /// root, whose whole tree is walked ([`Self::walk_tree`]); the root opened again is
    /// walked again; a folder inside it keeps the tree and its walk.
    ///
    /// [`Command::Library`]: super::Command::Library
    #[expect(clippy::too_many_lines, reason = "one arm per library command")]
    pub(super) fn library(&mut self, command: LibraryCommand, events: &mut Vec<Event>) {
        let source = match command {
            LibraryCommand::Thumbnails { photos, size } => {
                self.thumbnails(photos, size);
                return;
            }
            LibraryCommand::PhotoThumbnails { paths, size } => {
                self.photo_thumbnails(paths, size);
                return;
            }
            LibraryCommand::Subfolders { folder } => {
                self.subfolders(folder);
                return;
            }
            LibraryCommand::ListSource {
                source,
                include_subfolders,
                base_folder,
                default_folder,
                places,
            } => {
                let trees = library::Trees {
                    base_folder,
                    default_folder,
                    places,
                };
                self.list_source(source, include_subfolders, trees);
                return;
            }
            // The sheet closing: its listing, the volumes' and every place's subfolders it
            // asked for.
            LibraryCommand::CancelListing { listing } => {
                if (self.import.source.as_ref()).is_some_and(|source| source.listing == listing) {
                    self.drop_listing();
                }
                if let Some(volumes) = self.import.volumes.take() {
                    self.jobs.control.cancel(volumes);
                }
                for (_, job) in self.import.source_subfolders.drain(..) {
                    self.jobs.control.cancel(job);
                }
                return;
            }
            LibraryCommand::CheckSource {
                listing,
                base_folder,
                default_folder,
                places,
            } => {
                let trees = library::Trees {
                    base_folder,
                    default_folder,
                    places,
                };
                self.check_source(listing, trees);
                return;
            }
            LibraryCommand::SourceThumbnails {
                listing,
                photos,
                size,
            } => {
                self.source_thumbnails(listing, photos, size);
                return;
            }
            LibraryCommand::ListVolumes => {
                self.list_volumes();
                return;
            }
            LibraryCommand::WatchCards {
                base_folder,
                default_folder,
                places,
            } => {
                let trees = library::Trees {
                    base_folder,
                    default_folder,
                    places,
                };
                self.watch_cards(trees);
                return;
            }
            LibraryCommand::StopWatchingCards => {
                self.stop_watching_cards();
                return;
            }
            LibraryCommand::SourceSubfolders { folder } => {
                self.source_subfolders(folder);
                return;
            }
            LibraryCommand::PreviewImport { photos, settings } => {
                self.preview_import(photos, settings);
                return;
            }
            LibraryCommand::Import { photos, settings } => {
                self.import(photos, settings, None);
                return;
            }
            LibraryCommand::LookUpSamples { release } => {
                self.look_up_samples(release);
                return;
            }
            LibraryCommand::GetSamples {
                release,
                parent,
                replace,
            } => {
                self.get_samples(release, parent, replace);
                return;
            }
            // The live photo's thumbnail is chosen again under it.
            LibraryCommand::RawThumbnails(raw) => {
                self.thumbnails.raw = raw;
                self.thumbnails.rendered.forget_done();
                return;
            }
            LibraryCommand::Open(source) => Some(source),
            LibraryCommand::Close => None,
        };
        self.thumbnails.rendered.clear_asked();
        if let Some((older, _)) = self.folders.reading.take() {
            self.jobs.control.cancel(older);
        }
        if let Some(older) = self.folders.alone.take() {
            self.jobs.control.cancel(older);
        }
        for job in self
            .thumbnails
            .jobs
            .drain(..)
            .chain(self.folders.subfolders.drain(..))
        {
            self.jobs.control.cancel(job);
        }
        let open = self.applied;
        self.folders.latest_library = open;
        let folder = match source {
            Some(library::Source::Folder(folder)) => folder,
            closing => {
                self.folders.shown = None;
                self.folders.tree = None;
                if let Some(walk) = self.folders.walk.take() {
                    self.jobs.control.cancel(walk);
                }
                if let Some(library::Source::Photos(paths)) = closing {
                    self.photos_alone(open, &paths);
                } else {
                    self.selection.folder_closed();
                    events.push(Event::Library(LibraryEvent::Closed { open }));
                }
                return;
            }
        };
        let path = &folder;
        self.folders.shown = Some((open, path.clone()));
        self.selection.folder_opened(open, path);
        // A new root's walk starts once its own photos are listed, or its reading ends
        // otherwise, when the sender goes.
        let (listed, walk) = mpsc::channel::<()>();
        let new_root =
            !(self.folders.tree.as_deref()).is_some_and(|root| library::inside(root, path));
        // The root opened again, as a recent or Open Folder… opens it, is walked again,
        // so its counts are fresh; a folder inside it keeps the walk.
        let again = self.folders.tree.as_deref() == Some(path.as_path());
        if new_root || again {
            self.folders.tree = Some(path.clone());
            self.walk_tree(open, path.clone(), walk);
        }
        let message = jobs::Message::new("job-folder").with("folder", path.as_path());
        let description = format!("reading {}", path.display());
        let source = library::Source::Folder(folder.clone());
        let outbox = self.jobs.outbox.clone();
        // The engine thread follows the photos listed, for the selection.
        let inbox = self.jobs.inbox.clone();
        let ended = Arc::new(AtomicBool::new(false));
        let ending = Arc::clone(&ended);
        #[cfg(test)]
        let hold = self.seams.folder.take();
        let job = self.jobs.add(open, Queue::UserBackground, |_| {
            jobs::Job::new("folder", description, move |context| {
                // Held for a test until let go, or cancelled.
                #[cfg(test)]
                if let Some(hold) = hold.as_ref().filter(|hold| !hold.holds_last_chunk())
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                let tell = |event| {
                    let last = matches!(
                        event,
                        LibraryEvent::Listed { done: true, .. } | LibraryEvent::Failed { .. }
                    );
                    // The last word or a cancel, whichever comes first, stands: one taken
                    // first drops it, so the selection and the client both see the reading
                    // cancelled ([`Engine::cancel_job`]).
                    if last && ending.swap(true, Ordering::AcqRel) {
                        return;
                    }
                    // Held for a test with the last word claimed, before it is sent.
                    #[cfg(test)]
                    if last && let Some(hold) = hold.as_ref().filter(|hold| hold.holds_last_chunk())
                    {
                        hold.wait();
                    }
                    if matches!(
                        event,
                        LibraryEvent::Listed { .. } | LibraryEvent::Failed { .. }
                    ) {
                        // Gone with the engine thread, which then needs it no more.
                        let _ = inbox.send(Inbox::Listing(event.clone()));
                    }
                    outbox.send(Event::Library(event));
                    if last {
                        // The walk may have ended already: nothing waits then.
                        let _ = listed.send(());
                    }
                };
                library::open(open, &source, &tell, &|| context.cancelled());
                Ok(())
            })
            .progress(message, true)
        });
        self.folders.reading = Some((job, ended));
    }

    /// The whole tree under `root`, made the tree's root by the open numbered `open`, walked
    /// by a job on darktable's `SystemBackground` queue, as its background thumbnail job
    /// (backthumbs) runs, with no progress, so the jobs window never shows it, its batches
    /// going out as
    /// [`Event::Library`] in that open's number; the walk before it cancelled. It starts once
    /// `listed` says the root's own photos are listed, or its reading has ended.
    fn walk_tree(&mut self, open: u64, root: PathBuf, listed: mpsc::Receiver<()>) {
        if let Some(older) = self.folders.walk.take() {
            self.jobs.control.cancel(older);
        }
        let outbox = self.jobs.outbox.clone();
        let description = format!("walking the tree of {}", root.display());
        #[cfg(test)]
        let hold = self.seams.walk.take();
        let job = self.jobs.add(open, Queue::SystemBackground, |_| {
            jobs::Job::new("walk", description, move |context| {
                // Listed, or the reading gone: either way the walk goes on; cancelled, not.
                if let Err(jobs::Interrupted::Cancelled) = context.wait(&listed) {
                    return Ok(());
                }
                #[cfg(test)]
                if let Some(hold) = &hold
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                // The folders are read on the library's own thread, so a share that hangs
                // holds that thread alone, never this worker.
                let tell = |event| outbox.send(Event::Library(event));
                library::walk(open, &root, &tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.folders.walk = Some(job);
    }

    /// [`LibraryCommand::Subfolders`]: `folder`'s subfolders listed by a job on darktable's
    /// `UserBackground` queue, as the open folder's reading is, cancellable, answered as
    /// [`Event::Library`] in the open folder's number; the library refuses a folder outside
    /// [`State::tree`], the tree of the folder first opened. Nothing with no folder open.
    fn subfolders(&mut self, folder: PathBuf) {
        let (Some((open, _)), Some(root)) = (&self.folders.shown, self.folders.tree.clone()) else {
            return;
        };
        let open = *open;
        let control = &self.jobs.control;
        self.folders
            .subfolders
            .retain(|&job| control.state(job).is_some());
        let outbox = self.jobs.outbox.clone();
        let description = format!("listing the subfolders of {}", folder.display());
        // A test holds it with the folder's hold, which no reading has taken.
        #[cfg(test)]
        let hold = self.seams.folder.take();
        let job = self.jobs.add(self.applied, Queue::UserBackground, |_| {
            jobs::Job::new("subfolders", description, move |context| {
                #[cfg(test)]
                if let Some(hold) = &hold {
                    hold.wait();
                }
                let tell = |event| outbox.send(Event::Library(event));
                library::subfolders(open, &root, &folder, &tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.folders.subfolders.push(job);
    }
}
