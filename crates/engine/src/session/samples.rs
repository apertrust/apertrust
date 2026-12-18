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

//! The sample photos through the session (decision 129; `docs/library.md`, The sample
//! photos): [`LibraryCommand::LookUpSamples`]'s job, which looks their release up from its
//! own downloads, off the session's thread, and [`LibraryCommand::GetSamples`]'s, which
//! downloads and unpacks them through the library's `samples`, with its progress and
//! Cancel.
//!
//! [`LibraryCommand::LookUpSamples`]: apertrust_library::ops::LibraryCommand::LookUpSamples
//! [`LibraryCommand::GetSamples`]: apertrust_library::ops::LibraryCommand::GetSamples

use std::path::PathBuf;

use apertrust_base::download::Downloader;
use apertrust_library::ops::{self as library, LibraryEvent, SamplesFailure};
use apertrust_library::samples;

use super::{Engine, Event};
use crate::jobs::{self, Queue};

impl Engine {
    /// [`LibraryCommand::LookUpSamples`], the command numbered [`Self::applied`]: the
    /// release `release`, `samples.release`, names, the build's where it is none, looked up
    /// from its own downloads by a job of kind `samples release` on darktable's
    /// `UserForeground` queue with no progress, so it shows nowhere, through a downloader
    /// made with the session's build; answered in this command's number by
    /// [`LibraryEvent::SamplesRelease`] or [`LibraryEvent::SamplesFailed`].
    ///
    /// [`LibraryCommand::LookUpSamples`]: apertrust_library::ops::LibraryCommand::LookUpSamples
    pub(super) fn look_up_samples(&mut self, release: Option<u32>) {
        let asked = self.applied;
        let outbox = self.jobs.outbox.clone();
        let downloader = Downloader::new(&self.build);
        let downloads = self.samples_downloads();
        let description = "looking up the sample photos' release";
        self.jobs.add(asked, Queue::UserForeground, |_| {
            jobs::Job::new("samples release", description, move |_| {
                let tell = |event| outbox.send(Event::Library(event));
                library::look_up_samples(asked, &downloader, &downloads, release, &tell);
                Ok(())
            })
        });
    }

    /// [`LibraryCommand::GetSamples`], the command numbered [`Self::applied`]: the sample
    /// photos of `release`, as looked up, its zip's address built from its number under the
    /// session's own downloads, got into `parent`, replacing the folder there where `replace`,
    /// by a job of kind `samples`
    /// on darktable's `UserForeground` queue, as Import's copy, cancellable, its title
    /// "Getting the sample photos", its progress the zip's bytes and its destination the
    /// folder they go to, through a downloader made with the session's build; answered in
    /// this command's number by [`LibraryEvent::SamplesGot`] or
    /// [`LibraryEvent::SamplesFailed`], a failure also ending the job with its cause, and by
    /// nothing for a cancel.
    ///
    /// [`LibraryCommand::GetSamples`]: apertrust_library::ops::LibraryCommand::GetSamples
    pub(super) fn get_samples(
        &mut self,
        release: samples::Release,
        parent: PathBuf,
        replace: bool,
    ) {
        let asked = self.applied;
        let outbox = self.jobs.outbox.clone();
        let downloader = Downloader::new(&self.build);
        let downloads = self.samples_downloads();
        let destination = samples::destination(&parent);
        let description = format!("getting the sample photos into {}", parent.display());
        let title = jobs::Message::new("job-samples");
        self.jobs.add(asked, Queue::UserForeground, |_| {
            jobs::Job::new("samples", description, move |context| {
                let failed = std::cell::Cell::new(None);
                let tell = |event: LibraryEvent| {
                    if let LibraryEvent::SamplesFailed { failure, .. } = &event {
                        failed.set(Some(failure.clone()));
                    }
                    outbox.send(Event::Library(event));
                };
                let mut progress = |done, total| context.set_progress(done, Some(total));
                let cancel = || context.cancelled();
                library::get_samples(
                    asked,
                    &downloader,
                    &downloads,
                    &release,
                    &parent,
                    replace,
                    &tell,
                    &mut progress,
                    &cancel,
                );
                failed
                    .take()
                    .map_or(Ok(()), |failure| Err(job_failure(failure)))
            })
            .progress(title, true)
            .destination(jobs::Destination::Folder(destination))
        });
    }

    /// Where the sample photos' releases are: [`samples::DOWNLOADS`], or a test's server.
    fn samples_downloads(&self) -> String {
        #[cfg(test)]
        if let Some(downloads) = &self.seams.samples_downloads {
            return downloads.clone();
        }
        samples::DOWNLOADS.to_owned()
    }
}

/// The job's failure for `failure`: its cause, which a client words as `job-cause-<cause>`,
/// and the file it could not write, where it names one.
fn job_failure(failure: SamplesFailure) -> jobs::Failure {
    match failure {
        SamplesFailure::Connection => jobs::Failure::new("connection", "no connection"),
        SamplesFailure::Status { status } => {
            jobs::Failure::new("server", format!("the server answered {status}"))
        }
        SamplesFailure::Damaged => jobs::Failure::new("damaged", "not the release looked up"),
        SamplesFailure::Release { number } => {
            jobs::Failure::new("release", format!("release {number} cannot be looked up"))
        }
        SamplesFailure::File { path, reason } => jobs::Failure::new("write", reason).file(path),
    }
}
