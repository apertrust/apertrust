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

//! The session's test seams: [`TestCommand`], what a test sends the session as
//! [`Command::Test`], a synthetic job started or a hold set on the next of a kind of work,
//! and `Seams`, the tests' seams in the session: those holds, kept until that work takes
//! them, the faults the tests inject and what the session counts for them.
//!
//! Outside the engine's own tests `TestCommand` has no variant, so no `Command::Test` can
//! be made, and the variant exists in every build only so that the classifying matches on
//! [`Command`] name it with no `#[cfg]` arm, which clippy's `wildcard_enum_match_arm`
//! would otherwise skip (decision 119).

#[cfg(test)]
use std::time::{Duration, Instant};

use super::Engine;
#[cfg(test)]
use super::Poison;
#[cfg(test)]
use crate::pipeline;
#[cfg(test)]
use crate::testing::Hold;
// Named by the docs alone.
#[cfg(doc)]
use super::Command;

/// A test's own command, sent as [`Command::Test`]: it starts no work of its own, but a
/// synthetic job, and acts on nothing a client sees.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub enum TestCommand {
    /// A synthetic GPU job, started as a command starts a job.
    Synthetic(crate::jobs::testing::Synthetic),
    /// Holds the first render step of each photo of the next export.
    HoldExport(Hold),
    /// Holds the next export preview before it looks.
    HoldPreview(Hold),
    /// Hangs the next export's destination folder, as on a share that does not answer: it
    /// answers after `hang`, and the job waits `wait` for it in place of 2 s.
    HangExportFolder { wait: Duration, hang: Duration },
    /// Holds the next summary before it is built.
    HoldSummary(Hold),
    /// Holds the next folder's reading before it begins, or the job of the next photos
    /// opened alone once it has sent their edit states.
    HoldFolder(Hold),
    /// Holds the next tree's walk once its root is listed, before it walks.
    HoldWalk(Hold),
    /// Holds each thumbnail the next `LibraryCommand::Thumbnails` or
    /// `LibraryCommand::PhotoThumbnails` asks for before it is read.
    HoldThumbnails(Hold),
    /// Holds the next open's decode, the decode slot taken.
    HoldDecode(Hold),
    /// Cuts the next live frame at Fit before each pass and holds it once its first chunk
    /// is submitted, before the next (decision 112).
    HoldChunks(Hold),
    /// Holds the next `CacheCommand::Clear` at each progress it tells, before each
    /// removal.
    HoldClear(Hold),
    /// Chooses a slider drag's scale with this budget and target, in milliseconds
    /// (`Seams::drag_budget`).
    DragBudget([f64; 2]),
    /// Looks the sample photos' releases up and gets them under this address, a test's
    /// server, in place of `samples::DOWNLOADS`.
    SamplesDownloads(String),
}

/// No test's command outside the engine's tests: no value, so no [`Command::Test`].
#[cfg(not(test))]
#[derive(Debug, Clone, PartialEq)]
pub enum TestCommand {}

/// The tests' seams of a zoomed round's areas (decision 99).
#[cfg(test)]
#[derive(Default)]
pub(super) struct AreaSeams {
    /// The longest side of an area, in place of [`crate::detail`]'s own: areas small
    /// enough that the test photos take several.
    pub(super) edge: Option<u32>,
    /// How many areas the background pass has run.
    pub(super) ran: usize,
    /// How often the background pass gave way to a command.
    pub(super) gave_way: usize,
}

/// The tests' seams in the session: the holds their own commands set, each taken by the
/// next of its kind of work, the faults and the chunking they inject, and what the session
/// counts and records for them.
#[cfg(test)]
#[derive(Default)]
pub(super) struct Seams {
    /// The next export's renders.
    pub(super) export: Option<Hold>,
    /// The next export preview.
    pub(super) preview: Option<Hold>,
    /// How long the next export's destination folder is waited for, and how long it takes
    /// to answer.
    pub(super) export_folder: Option<[Duration; 2]>,
    /// The next summary.
    pub(super) summary: Option<Hold>,
    /// The next folder's reading, or the next photos opened alone.
    pub(super) folder: Option<Hold>,
    /// The next tree's walk.
    pub(super) walk: Option<Hold>,
    /// The next thumbnails asked for.
    pub(super) thumbnails: Option<Hold>,
    /// The next open's decode.
    pub(super) decode: Option<Hold>,
    /// The next live frame at Fit, after its first chunk.
    pub(super) chunks: Option<Hold>,
    /// The next Clear of the cache.
    pub(super) clear: Option<Hold>,
    /// When a frame is published, for a test of the history's merging; else when it is.
    pub(super) published_at: Option<Instant>,
    /// How every live render, the fitted pipeline's and the detail's, is cut into chunks
    /// in place of their own (decision 112).
    pub(super) chunking: Option<pipeline::Chunking>,
    /// The live frame's chunks still tracked as a zoomed frame's rounds began, one entry a
    /// frame that ran them (decision 112).
    pub(super) in_flight_at_rounds: Vec<usize>,
    /// The operations each zoomed frame's rounds ran, in order, one entry a frame that
    /// ran them, and the tiles each round took.
    pub(super) rounds_ran: Vec<Vec<&'static str>>,
    pub(super) round_tiles: Vec<Vec<usize>>,
    /// The memory each of those frames' largest round tile took ([`Rounds::bytes`]).
    ///
    /// [`Rounds::bytes`]: crate::detail::Rounds::bytes
    pub(super) round_bytes: Vec<u64>,
    /// Whether the zoomed view makes no interim frame (decision 99): a session the
    /// interim's exact frame is checked against.
    pub(super) no_interim: bool,
    /// A zoomed round's areas (decision 99).
    pub(super) areas: AreaSeams,
    /// The opens whose decode began, and those whose mosaic was uploaded, in order.
    pub(super) decoding: Vec<u64>,
    pub(super) uploaded: Vec<u64>,
    /// How many kernels the session has compiled.
    pub(super) compiled: usize,
    /// How many sample-only renders the readouts asked with no render have made.
    pub(super) readout_samples: usize,
    /// How many of the edit's frames beside a view the session has rendered (decision 107).
    pub(super) edit_frames: usize,
    /// How many edits the session has handed the writer: the writer writes only the latest
    /// of those still waiting, so its saves count fewer.
    pub(super) handed: usize,
    /// Called as a newer sidecar is taken: another program's write landing between the take
    /// and the write that follows it, at a set point, whatever the timing.
    pub(super) taking: Option<Box<dyn FnMut() + Send>>,
    /// A GPU error each render raises.
    pub(super) poison: Option<Poison>,
    /// Whether counting the raw's histogram fails.
    pub(super) fail_histogram: bool,
    /// Whether a stale frame's refresh raises a GPU error.
    pub(super) poison_refresh: bool,
    /// Whether the next build of the fitted pipeline finds no memory, once, as a GPU
    /// without room for its plan's buffers.
    pub(super) fitted_out_of_memory: bool,
    /// Whether a detail was kept as each build of the fitted pipeline started, beside
    /// whose source the build made its buffers.
    pub(super) fitted_beside_detail: Vec<bool>,
    /// The budget and the target a slider drag's scale is chosen with, in milliseconds,
    /// in place of `DRAG_BUDGET` and `DRAG_TARGET`, so a test's small photo lowers
    /// (decision 132). With none, a test's drag is never lowered, whatever the GPU's
    /// times, so a slow software GPU's drags render fitted as each test expects.
    pub(super) drag_budget: Option<[f64; 2]>,
    /// Whether a test's drag's trials fail, whatever the GPU's times, as a lower scale
    /// that does not pay; else, with a budget set, they pay (decision 132).
    pub(super) trials_fail: bool,
    /// Whether every render plans the fitted viewport first, a lowered or frozen drag's
    /// step too: the session whose frames a step that keeps to its own plan is checked
    /// against (decisions 132 and 176).
    pub(super) plans_fitted: bool,
    /// How many fitted plans of the viewport the live renders have made.
    pub(super) fitted_plans: usize,
    /// Where the sample photos' releases are looked up and got, in place of
    /// `samples::DOWNLOADS`.
    pub(super) samples_downloads: Option<String>,
}

impl Engine {
    /// Applies a test's own command: a synthetic job started, numbered as the command, or a
    /// hold kept for the next of its kind of work.
    #[cfg(test)]
    pub(super) fn test_command(&mut self, command: TestCommand) {
        match command {
            TestCommand::Synthetic(synthetic) => {
                let command = self.applied;
                (self.jobs).add(command, synthetic.queue, |tasks| synthetic.job(tasks));
            }
            TestCommand::HoldExport(hold) => self.seams.export = Some(hold),
            TestCommand::HoldPreview(hold) => self.seams.preview = Some(hold),
            TestCommand::HangExportFolder { wait, hang } => {
                self.seams.export_folder = Some([wait, hang]);
            }
            TestCommand::HoldSummary(hold) => self.seams.summary = Some(hold),
            TestCommand::HoldFolder(hold) => self.seams.folder = Some(hold),
            TestCommand::HoldWalk(hold) => self.seams.walk = Some(hold),
            TestCommand::HoldThumbnails(hold) => self.seams.thumbnails = Some(hold),
            TestCommand::HoldDecode(hold) => self.seams.decode = Some(hold),
            TestCommand::HoldChunks(hold) => self.seams.chunks = Some(hold),
            TestCommand::HoldClear(hold) => self.seams.clear = Some(hold),
            TestCommand::DragBudget(budget) => self.seams.drag_budget = Some(budget),
            TestCommand::SamplesDownloads(url) => self.seams.samples_downloads = Some(url),
        }
    }

    /// Outside the tests there is no test's command to apply.
    #[cfg(not(test))]
    pub(super) fn test_command(&mut self, command: TestCommand) {
        match command {}
    }
}
