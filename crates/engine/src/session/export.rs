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

//! Export through the session (decision 56): [`Command::Export`], a `UserExport` job of
//! the session's control, the open photo taken from memory, and [`Command::PreviewExport`].
//!
//! [`Command::Export`]: super::Command::Export
//! [`Command::PreviewExport`]: super::Command::PreviewExport

use std::path::PathBuf;
use std::sync::Arc;

use apertrust_export::{ExportSettings, Places};

use super::Engine;
use crate::export_job::{self, Live, Numbering};
use crate::export_preview::{self, Ask};
use crate::jobs::{JobId, Queue};
use crate::sidecar;

impl Engine {
    /// [`Command::Export`], the command numbered [`Self::applied`]: a `UserExport` job of
    /// the session's control. Where it is a retry, `retry` names the job it tries again,
    /// which its `Added` names, and its photos' numbering in the export first asked for;
    /// otherwise they are numbered from 1. Each photo's edit is taken now (D12): the open
    /// photo's from memory, and every other's read by the edit writer after the writes
    /// handed to it so far, the job waiting for them on its worker, so nothing here waits
    /// for a disk.
    ///
    /// [`Command::Export`]: super::Command::Export
    pub(super) fn export(
        &mut self,
        photos: Vec<PathBuf>,
        settings: ExportSettings,
        places: Places,
        retry: Option<(JobId, Numbering)>,
    ) {
        let live = self.live_among(&photos);
        let (retries, numbering) = match retry {
            Some((old, numbering)) => (Some(old), numbering),
            None => (None, Numbering::of(photos.len())),
        };
        let sidecars = photos.iter().map(|path| sidecar::path_for(path)).collect();
        let run = export_job::Run {
            gpu: self.gpu.clone(),
            operations: self.operations,
            tools: self.tools.clone(),
            retired: self.retired,
            limits: self.limits,
            warp_interpolator: self.warp_interpolator,
            tone_mapper: self.tone_mapper,
            load: Arc::clone(&self.load),
            photos,
            numbering,
            settings,
            places,
            now: crate::names::now(),
            build: self.build.clone(),
            live,
            live_frame: Arc::clone(&self.live_frame),
            snapshot: self.writer.read(sidecars),
            outbox: self.jobs.outbox.clone(),
            ask: self.export_ask(),
            retries: self.jobs.retries.clone(),
            #[cfg(test)]
            hold: self.seams.export.take(),
        };
        let command = self.applied;
        self.jobs.add(command, Queue::UserExport, |tasks| {
            let job = export_job::job(run, tasks);
            match retries {
                Some(old) => job.retries(old),
                None => job,
            }
        });
    }

    /// How an export job asks its destination folder: as the preview asks each folder, or,
    /// in a test that hung it, a folder that answers after its own wait
    /// (`TestCommand::HangExportFolder`).
    fn export_ask(&mut self) -> Ask {
        #[cfg(test)]
        if let Some([wait, hang]) = self.seams.export_folder.take() {
            return Arc::new(move |folder, _| {
                let asked = folder.to_owned();
                apertrust_library::testing::ask_folder_waiting(folder, None, wait, move || {
                    std::thread::sleep(hang);
                    apertrust_export::disk::preflight(&asked)
                })
            });
        }
        export_preview::ask()
    }

    /// The open photo as an export of `photos` takes it, if it is one of them and live: the
    /// raw is held only for an export of it. One still opening has no change its file
    /// lacks, so its export reads the file.
    pub(super) fn live_among(&self, photos: &[PathBuf]) -> Option<Live> {
        let open = self.open.as_ref()?;
        let input = open.raw.input.clone()?;
        let exported = photos
            .iter()
            .any(|p| sidecar::path_for(p) == open.sidecar.path);
        exported.then(|| Live {
            sidecar: open.sidecar.path.clone(),
            edit: open.saved_edit(),
            // A card's photo is view-only for the card alone, its edit this build's.
            newer: (open.view_only.as_ref())
                .is_some_and(|view_only| !matches!(view_only.reason, sidecar::Reason::Card(_))),
            image: open.image.clone(),
            input,
            shot: open.raw.shot.clone(),
            copy: crate::names::CopyFields::of(&open.sidecar.file),
            unsaved: open.sidecar.unsaved,
        })
    }

    /// [`Command::PreviewExport`], the command numbered [`Self::applied`]: the preview
    /// before it is cancelled and this one's job added, to `UserForeground`.
    ///
    /// [`Command::PreviewExport`]: super::Command::PreviewExport
    pub(super) fn preview_export(
        &mut self,
        photos: Vec<PathBuf>,
        settings: ExportSettings,
        places: Places,
    ) {
        if let Some(older) = self.preview.take() {
            self.jobs.control.cancel(older);
        }
        let run = export_preview::Run {
            operations: self.operations,
            tools: self.tools.clone(),
            limits: self.limits,
            active: self
                .live_among(&photos)
                .as_ref()
                .map(export_preview::Active::of),
            photos,
            settings,
            places,
            now: crate::names::now(),
            build: self.build.clone(),
            through: self.applied,
            outbox: self.jobs.outbox.clone(),
            ask: export_preview::ask(),
            #[cfg(test)]
            hold: self.seams.preview.take(),
        };
        let command = self.applied;
        let job = self
            .jobs
            .add(command, Queue::UserForeground, |_| export_preview::job(run));
        self.preview = Some(job);
    }
}
