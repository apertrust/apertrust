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

//! An update's package through the session (decision 149): [`Command::DownloadUpdate`]'s
//! job, which downloads the file the app's verified version list pins through base's
//! downloader, with its progress and Cancel, as Get Sample Photos… downloads its zip. The
//! app installs it; the session only fetches and checks the file.
//!
//! [`Command::DownloadUpdate`]: super::Command::DownloadUpdate

use std::path::PathBuf;

use apertrust_base::download::{self, Downloader, Pinned};

use super::{Engine, Event};
use crate::jobs::{self, Queue};

impl Engine {
    /// [`Command::DownloadUpdate`], the command numbered [`Self::applied`]: the file at
    /// `url`, `size` bytes with the SHA-256 `sha256`, downloaded into `destination`, its
    /// folder made first, by a cancellable job of kind `update` on darktable's
    /// `UserForeground` queue, its title "Downloading the update" and its progress the
    /// file's bytes, through a downloader made with the session's build; answered in this
    /// command's number by [`Event::UpdateDownload`], a failure also ending the job with its
    /// cause, and by nothing for a cancel.
    ///
    /// [`Command::DownloadUpdate`]: super::Command::DownloadUpdate
    pub(super) fn download_update(
        &mut self,
        url: String,
        size: u64,
        sha256: String,
        destination: PathBuf,
    ) {
        let asked = self.applied;
        let outbox = self.jobs.outbox.clone();
        let downloader = Downloader::new(&self.build);
        let description = format!("downloading the update into {}", destination.display());
        let title = jobs::Message::new("job-update");
        self.jobs.add(asked, Queue::UserForeground, |_| {
            jobs::Job::new("update", description, move |context| {
                let pinned = Pinned {
                    url: &url,
                    size,
                    sha256: &sha256,
                };
                let mut progress = |done, total| context.set_progress(done, Some(total));
                let cancel = || context.cancelled();
                let fetched = destination
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .map_err(|source| download::Error::File {
                        path: destination.clone(),
                        source,
                    })
                    .and_then(|()| downloader.fetch(&pinned, &destination, &mut progress, &cancel));
                let result = match fetched {
                    Ok(()) => Ok(destination),
                    Err(download::Error::Cancelled) => return Ok(()),
                    Err(error) => {
                        tracing::warn!("update: {url} not downloaded: {error}");
                        let failure = job_failure(&error);
                        outbox.send(Event::UpdateDownload {
                            open: asked,
                            result: Err(error.to_string()),
                        });
                        return Err(failure);
                    }
                };
                outbox.send(Event::UpdateDownload {
                    open: asked,
                    result,
                });
                Ok(())
            })
            .progress(title, true)
        });
    }
}

/// The job's failure for the downloader's `error`: its cause, which a client words as
/// `job-cause-<cause>`, the causes Get Sample Photos… gives its own, and the file it could
/// not write, where it names one.
fn job_failure(error: &download::Error) -> jobs::Failure {
    let reason = error.to_string();
    match error {
        download::Error::Connection { .. } => jobs::Failure::new("connection", reason),
        download::Error::Status { .. } | download::Error::NoSize { .. } => {
            jobs::Failure::new("server", reason)
        }
        download::Error::Pin { .. }
        | download::Error::Size { .. }
        | download::Error::Checksum { .. }
        | download::Error::TooLong { .. } => jobs::Failure::new("damaged", reason),
        download::Error::File { path, .. } => jobs::Failure::new("write", reason).file(path),
        // Never a failure: a cancel ends the job with no answer.
        download::Error::Cancelled => jobs::Failure::new("cancelled", reason),
    }
}
