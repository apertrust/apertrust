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

//! Import's source in the session (decision 85; `docs/library.md`, Import in folder mode):
//! the latest listing, its jobs, and its checks against the destination.
//!
//! A listing's job lists the source, then checks it with the latest trees asked for: its
//! own, or a `CheckSource`'s that came while it listed. A `CheckSource` after the listing
//! is a job of its own. Each check is numbered within its listing, the listing's own 1,
//! and asks whether it is still the latest before each event, so one a newer check
//! replaced sends nothing more.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use apertrust_library::import::source::Listed;
use apertrust_library::ops::{self as library, LibraryCommand, LibraryEvent, Trees};

use super::{Command, Engine, Event, cards, import, thumbnail};
use crate::export_job::Numbering;
use crate::jobs::{self, JobId, Queue};

/// What the session holds of Import's source: the latest listing, the volumes' listing,
/// the cards' watch, the places' subfolders and the import's preview, each job cancelled by
/// the next of its kind; opens and closes of the library leave them.
#[derive(Default)]
pub(super) struct Sources {
    /// The latest listing of Import's source, its jobs and its checks, which the next
    /// `ListSource` or a `CancelListing` naming it cancels; opens and closes leave it.
    pub(super) source: Option<SourceListing>,
    /// The job listing the volumes mounted, which the next `ListVolumes` cancels.
    pub(super) volumes: Option<JobId>,
    /// The watch of the cards coming in, which the next `WatchCards` or a
    /// `StopWatchingCards` ends.
    pub(super) cards: Option<cards::Watch>,
    /// How a watch reads the volumes: the system's, or a test's.
    pub(super) card_reader: cards::Reader,
    /// The job previewing an import, which the next `PreviewImport` cancels.
    pub(super) preview: Option<JobId>,
    /// The jobs listing a place's subfolders for the Import tool's Folders tree, each with
    /// its folder, which a second ask for the folder or a `CancelListing` cancels.
    pub(super) source_subfolders: Vec<(PathBuf, JobId)>,
}

/// The latest listing of Import's source, which the next `ListSource` or a
/// `CancelListing` naming it cancels.
pub(super) struct SourceListing {
    /// Its `ListSource`'s number.
    pub listing: u64,
    /// The job listing it, then checking it.
    pub job: JobId,
    /// The job of the latest `CheckSource` after the listing, which the next cancels.
    pub check: Option<JobId>,
    /// The thumbnail jobs asked for of its photos, which a new listing or a
    /// `CancelListing` cancels.
    pub thumbnails: Vec<JobId>,
    pub checks: Arc<Checks>,
}

/// A listing's checks: the listing, once done, and the latest check asked for with its
/// trees; and the folder listed, once its first chunk names it, which its photos'
/// thumbnails are read from. Shared by its jobs and the engine thread.
pub(super) struct Checks(Mutex<State>);

struct State {
    folder: Option<PathBuf>,
    listed: Option<Arc<Listed>>,
    latest: u64,
    trees: Trees,
}

impl Checks {
    /// The checks of a listing asked to check against `trees` as it ends.
    pub fn new(trees: Trees) -> Self {
        Checks(Mutex::new(State {
            folder: None,
            listed: None,
            latest: 1,
            trees,
        }))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The listing, done: kept for the checks after it. The check its job runs now, the
    /// latest asked for, with its number and its trees.
    pub fn listed(&self, listed: Arc<Listed>) -> (u64, Trees) {
        let mut state = self.lock();
        state.listed = Some(listed);
        (state.latest, state.trees.clone())
    }

    /// A new check against `trees`: its number, one past the last, and the listing to check
    /// where it is done; none while it is listed, its job then running this check as it
    /// ends.
    pub fn ask(&self, trees: Trees) -> (u64, Option<Arc<Listed>>) {
        let mut state = self.lock();
        state.latest += 1;
        state.trees = trees;
        (state.latest, state.listed.clone())
    }

    /// Whether the check numbered `check` is still the latest.
    pub fn latest(&self, check: u64) -> bool {
        self.lock().latest == check
    }

    /// The folder listed, the card's `DCIM` or the folder, as its first chunk named it.
    pub fn found(&self, folder: &Path) {
        self.lock().folder.get_or_insert_with(|| folder.to_owned());
    }

    /// The folder listed, once its first chunk has named it.
    pub fn folder(&self) -> Option<PathBuf> {
        self.lock().folder.clone()
    }
}

/// An import's ended row's title: what became of its photos, cancelled, failed, or
/// finished, "214 photos imported".
fn import_outcome(end: &library::ImportEnd) -> jobs::Message {
    let id = if end.cancelled {
        "job-import-cancelled"
    } else if end.refused.is_some() || end.failure.is_some() {
        "job-import-failed-outcome"
    } else {
        "job-import-finished"
    };
    jobs::Message::new(id)
        .with("copied", end.copied)
        .with("skipped", end.there + end.diverged)
        .with("failed", end.failed)
        .with("total", end.total)
}

impl Engine {
    /// [`LibraryCommand::ListSource`], the command numbered [`Self::applied`] (decision
    /// 85): Import's source listed by a job of kind `import-source` on darktable's
    /// `UserBackground` queue, beside a folder's reading, cancellable, with no progress, so
    /// it shows in the Import sheet alone, never in the spinner or the jobs window; its
    /// events go out as [`Event::Library`] in this command's number. As it ends it checks
    /// the listing against `trees`, or those of a [`LibraryCommand::CheckSource`] that came
    /// meanwhile ([`import::Checks`]), its fingerprints through the session's memo.
    /// Whatever folder is open, or none; it cancels the listing before it.
    pub(super) fn list_source(
        &mut self,
        source: PathBuf,
        include_subfolders: bool,
        trees: library::Trees,
    ) {
        self.drop_listing();
        let listing = self.applied;
        let checks = Arc::new(import::Checks::new(trees));
        let outbox = self.jobs.outbox.clone();
        let fingerprints = Arc::clone(&self.fingerprints);
        let description = format!("listing the import source {}", source.display());
        // A test holds it with the folder's hold, which no reading has taken.
        #[cfg(test)]
        let hold = self.seams.folder.take();
        let shared = Arc::clone(&checks);
        let job = self.jobs.add(listing, Queue::UserBackground, |_| {
            jobs::Job::new("import-source", description, move |context| {
                #[cfg(test)]
                if let Some(hold) = &hold
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                // The folders are read on the library's own thread, so a card or a share
                // that hangs holds that thread alone, never this worker. The folder listed
                // is noted before its first chunk goes, for its photos' thumbnails.
                let tell = |event: LibraryEvent| {
                    if let LibraryEvent::SourceListed { folder, .. } = &event {
                        shared.found(folder);
                    }
                    outbox.send(Event::Library(event));
                };
                let cancel = || context.cancelled();
                let listed =
                    library::list_source(listing, &source, include_subfolders, &tell, &cancel);
                let Some(listed) = listed.map(Arc::new) else {
                    return Ok(());
                };
                let (check, trees) = shared.listed(Arc::clone(&listed));
                let cancel = || context.cancelled() || !shared.latest(check);
                library::check_source(
                    listing,
                    check,
                    &listed,
                    &trees,
                    &fingerprints,
                    &tell,
                    &cancel,
                );
                Ok(())
            })
        });
        self.import.source = Some(import::SourceListing {
            listing,
            job,
            check: None,
            thumbnails: Vec::new(),
            checks,
        });
    }

    /// [`LibraryCommand::CheckSource`], for the latest listing of Import's source alone: its
    /// next check against `trees`, the check before it cancelled. Once the listing is done,
    /// a job of kind `import-source` on darktable's `UserBackground` queue with no progress,
    /// as the listing's, its events in the listing's number; while it is listed, the check
    /// its job runs as it ends.
    pub(super) fn check_source(&mut self, listing: u64, trees: library::Trees) {
        let Some(source) = self
            .import
            .source
            .as_mut()
            .filter(|source| source.listing == listing)
        else {
            return;
        };
        if let Some(older) = source.check.take() {
            self.jobs.control.cancel(older);
        }
        let (check, listed) = source.checks.ask(trees.clone());
        let Some(listed) = listed else {
            return;
        };
        let checks = Arc::clone(&source.checks);
        let outbox = self.jobs.outbox.clone();
        let fingerprints = Arc::clone(&self.fingerprints);
        let description = format!("checking the import source {}", listed.folder.display());
        let job = self.jobs.add(self.applied, Queue::UserBackground, |_| {
            jobs::Job::new("import-source", description, move |context| {
                let tell = |event| outbox.send(Event::Library(event));
                let cancel = || context.cancelled() || !checks.latest(check);
                library::check_source(
                    listing,
                    check,
                    &listed,
                    &trees,
                    &fingerprints,
                    &tell,
                    &cancel,
                );
                Ok(())
            })
        });
        if let Some(source) = self.import.source.as_mut() {
            source.check = Some(job);
        }
    }

    /// [`LibraryCommand::SourceThumbnails`], for the latest listing of Import's source alone,
    /// once its first chunk has named the folder listed: each of `photos`, by its path
    /// relative to that folder, a job of kind `thumbnail` on darktable's `SystemForeground`
    /// queue as a folder's photo's ([`Self::thumbnails`]), from the cache by its fingerprint
    /// or its own file, whatever folder is open, its event naming the path asked in the
    /// listing's number. A path that is absolute or holds a `..` is refused and read
    /// nothing.
    pub(super) fn source_thumbnails(&mut self, listing: u64, photos: Vec<PathBuf>, size: u32) {
        let Some(source) = self
            .import
            .source
            .as_ref()
            .filter(|source| source.listing == listing)
        else {
            return;
        };
        let Some(root) = source.checks.folder() else {
            return;
        };
        let (inside, refused): (Vec<PathBuf>, Vec<PathBuf>) = photos
            .into_iter()
            .partition(|photo| library::relative_inside(photo));
        for photo in &refused {
            tracing::warn!("{}: not inside the source; no thumbnail", photo.display());
        }
        let wanted = inside.into_iter().map(|photo| {
            let path = root.join(&photo);
            thumbnail::Wanted {
                folder: path.parent().unwrap_or(&root).to_owned(),
                photo: (path.file_name().unwrap_or_default().to_string_lossy()).into_owned(),
                named: thumbnail::Named::Source(photo),
            }
        });
        let jobs = self.thumbnail_jobs(listing, wanted.collect(), size);
        if let Some(source) = self.import.source.as_mut() {
            let control = &self.jobs.control;
            source
                .thumbnails
                .retain(|&job| control.state(job).is_some());
            source.thumbnails.extend(jobs);
        }
    }

    /// [`LibraryCommand::ListVolumes`]: the cards and drives mounted, listed by a job of kind
    /// `volumes` on darktable's `UserBackground` queue with no progress, the one before it
    /// cancelled, as a `CancelListing` cancels it, answered by [`LibraryEvent::Volumes`],
    /// which carries no number.
    pub(super) fn list_volumes(&mut self) {
        if let Some(older) = self.import.volumes.take() {
            self.jobs.control.cancel(older);
        }
        let outbox = self.jobs.outbox.clone();
        let job = self.jobs.add(self.applied, Queue::UserBackground, |_| {
            jobs::Job::new("volumes", "listing the volumes", move |context| {
                // The mounts are read on the library's own thread, so a share that hangs
                // holds that thread alone, never this worker.
                let tell = |event| outbox.send(Event::Library(event));
                library::volumes(&tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.import.volumes = Some(job);
    }

    /// [`LibraryCommand::PreviewImport`], the command numbered [`Self::applied`] (decision
    /// 85): where each checked photo would go and what stands in the way, worked out by a
    /// job of kind `import preview` on darktable's `UserForeground` queue with no progress,
    /// as Export's preview, the one before cancelled, answered by
    /// [`LibraryEvent::ImportPreview`] in this command's number; the import's time is now,
    /// and the check for the photos imported before reads its fingerprints through the
    /// session's memo. Whatever folder is open, or none.
    pub(super) fn preview_import(
        &mut self,
        photos: library::ImportPhotos,
        settings: library::ImportSettings,
    ) {
        if let Some(older) = self.import.preview.take() {
            self.jobs.control.cancel(older);
        }
        let preview = self.applied;
        let outbox = self.jobs.outbox.clone();
        let fingerprints = Arc::clone(&self.fingerprints);
        let now = crate::names::now();
        let description = format!("previewing an import from {}", photos.folder.display());
        let job = self.jobs.add(preview, Queue::UserForeground, |_| {
            jobs::Job::new("import preview", description, move |context| {
                let tell = |event| outbox.send(Event::Library(event));
                library::preview_import(
                    preview,
                    &photos,
                    &settings,
                    now,
                    &fingerprints,
                    &tell,
                    &|| context.cancelled(),
                );
                Ok(())
            })
        });
        self.import.preview = Some(job);
    }

    /// [`LibraryCommand::Import`], the command numbered [`Self::applied`] (decision 85): the
    /// photos copied by a job of kind `import` on darktable's `UserForeground` queue, as
    /// `dt_control_import`, cancellable, its title "Importing 214 photos", its progress the
    /// photos done of all, its detail the photo under way and its destination the folder the
    /// photos go to, the deepest common one; each photo as it ends in
    /// [`LibraryEvent::Imported`] chunks in this command's number. As it ends, its outcome
    /// counts what landed; one stopped by the source or the destination failing fails with
    /// that, else with its first photo's failure; and one that had photos fail or not
    /// reached, but not cancelled nor refused, offers Try again, which copies those with the
    /// same settings. Where it is a retry, `retry` names the job it tries again. Whatever
    /// folder is open, or none.
    pub(super) fn import(
        &mut self,
        photos: library::ImportPhotos,
        settings: library::ImportSettings,
        retry: Option<JobId>,
    ) {
        let import = self.applied;
        let outbox = self.jobs.outbox.clone();
        let retries = self.jobs.retries.clone();
        let build = self.build.clone();
        let now = crate::names::now();
        let total = photos.in_order().len();
        let description = format!("import {total} images from {}", photos.folder.display());
        let title = jobs::Message::new("job-import").with("count", total);
        self.jobs.add(import, Queue::UserForeground, |_| {
            let job = jobs::Job::new("import", description, move |context| {
                let tell = |event| outbox.send(Event::Library(event));
                let step = |step: library::ImportStep<'_>| match step {
                    library::ImportStep::Destination(folder) => {
                        context.set_destination(jobs::Destination::Folder(folder.to_owned()));
                    }
                    library::ImportStep::Photo { name, .. } => {
                        let now = jobs::Message::new("job-import-now").with("photo", name);
                        context.set_detail(Some(now));
                    }
                    library::ImportStep::Done { done, total } => {
                        context.set_progress(done as u64, Some(total as u64));
                    }
                };
                let cancel = || context.cancelled();
                let end = library::run_import(
                    import, &photos, &settings, now, &build, &tell, &step, &cancel,
                );
                context.set_outcome(import_outcome(&end));
                // Its retry is kept before the body returns, so before the offer reaches a
                // client.
                if !end.cancelled && end.refused.is_none() && !end.left.is_empty() {
                    context.offer(jobs::Offer::Retry {
                        items: end.left.len() as u64,
                    });
                    let left = library::ImportPhotos {
                        folder: photos.folder.clone(),
                        files: end.left.clone(),
                    };
                    let again = Command::Library(LibraryCommand::Import {
                        photos: left,
                        settings: settings.clone(),
                    });
                    retries.keep(context.job(), again, Numbering::of(end.left.len()));
                }
                match end.refused.or(end.failure) {
                    Some(failure) => {
                        let ended = jobs::Failure::new(failure.cause.id(), failure.reason);
                        Err(match failure.photo {
                            Some(photo) => ended.item(photos.folder.join(photo)),
                            None => ended,
                        })
                    }
                    None => Ok(()),
                }
            })
            .progress(title, true)
            .total(total as u64);
            match retry {
                Some(old) => job.retries(old),
                None => job,
            }
        });
    }

    /// [`LibraryCommand::SourceSubfolders`], the command numbered [`Self::applied`]: a
    /// place's subfolders for the Import tool's Folders tree, listed by a job of kind
    /// `subfolders` on darktable's `UserBackground` queue with no progress, as
    /// [`Self::subfolders`] lists the open folder's, but whatever folder is open, or none,
    /// answered in this command's own number; the library refuses a relative folder or one
    /// with a `..`. A second ask for the same folder cancels the first.
    pub(super) fn source_subfolders(&mut self, folder: PathBuf) {
        let control = &self.jobs.control;
        self.import.source_subfolders.retain(|(asked, job)| {
            let running = control.state(*job).is_some();
            if running && *asked == folder {
                control.cancel(*job);
            }
            running && *asked != folder
        });
        let open = self.applied;
        let outbox = self.jobs.outbox.clone();
        let description = format!("listing the subfolders of {}", folder.display());
        let place = folder.clone();
        // A test holds it with the folder's hold, which no reading has taken.
        #[cfg(test)]
        let hold = self.seams.folder.take();
        let job = self.jobs.add(open, Queue::UserBackground, |_| {
            jobs::Job::new("subfolders", description, move |context| {
                #[cfg(test)]
                if let Some(hold) = &hold
                    && !hold.wait_unless(|| context.cancelled())
                {
                    return Ok(());
                }
                let tell = |event| outbox.send(Event::Library(event));
                library::source_subfolders(open, &place, &tell, &|| context.cancelled());
                Ok(())
            })
        });
        self.import.source_subfolders.push((folder, job));
    }

    /// Cancels the latest listing of Import's source, its check and its photos'
    /// thumbnails, which then send nothing more.
    pub(super) fn drop_listing(&mut self) {
        if let Some(source) = self.import.source.take() {
            let jobs = [source.job].into_iter().chain(source.check);
            for job in jobs.chain(source.thumbnails) {
                self.jobs.control.cancel(job);
            }
        }
    }
}
