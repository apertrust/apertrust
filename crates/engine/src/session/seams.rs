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
//! and `Seams`, the holds kept until that work takes them.
//!
//! Outside the engine's own tests `TestCommand` has no variant, so no `Command::Test` can
//! be made, and the variant exists in every build only so that the classifying matches on
//! [`Command`] name it with no `#[cfg]` arm, which clippy's `wildcard_enum_match_arm`
//! would otherwise skip (decision 119).

use super::Engine;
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
}

/// No test's command outside the engine's tests: no value, so no [`Command::Test`].
#[cfg(not(test))]
#[derive(Debug, Clone, PartialEq)]
pub enum TestCommand {}

/// The holds the tests' own commands set, each taken by the next of its kind of work.
/// Only the holds: the tests' other fields, as `poison` and `chunking`, stay in `Engine`.
#[cfg(test)]
#[derive(Default)]
pub(super) struct Seams {
    /// The next export's renders.
    pub(super) export: Option<Hold>,
    /// The next export preview.
    pub(super) preview: Option<Hold>,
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
            TestCommand::HoldSummary(hold) => self.seams.summary = Some(hold),
            TestCommand::HoldFolder(hold) => self.seams.folder = Some(hold),
            TestCommand::HoldWalk(hold) => self.seams.walk = Some(hold),
            TestCommand::HoldThumbnails(hold) => self.seams.thumbnails = Some(hold),
            TestCommand::HoldDecode(hold) => self.seams.decode = Some(hold),
            TestCommand::HoldChunks(hold) => self.seams.chunks = Some(hold),
            TestCommand::HoldClear(hold) => self.seams.clear = Some(hold),
        }
    }

    /// Outside the tests there is no test's command to apply.
    #[cfg(not(test))]
    pub(super) fn test_command(&mut self, command: TestCommand) {
        match command {}
    }
}
