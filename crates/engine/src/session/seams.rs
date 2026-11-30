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
//! [`Command::Test`], a synthetic job started or a hold set on the next of a kind of work.
//!
//! Outside the engine's own tests `TestCommand` has no variant, so no `Command::Test` can
//! be made, and the variant exists in every build only so that the classifying matches on
//! [`Command`] name it with no `#[cfg]` arm, which clippy's `wildcard_enum_match_arm`
//! would otherwise skip (decision 119).

use super::Engine;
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
    HoldExport(crate::testing::Hold),
    /// Holds the next export preview before it looks.
    HoldPreview(crate::testing::Hold),
    /// Holds the next summary before it is built.
    HoldSummary(crate::testing::Hold),
    /// Holds the next folder's reading before it begins, or the job of the next photos
    /// opened alone once it has sent their edit states.
    HoldFolder(crate::testing::Hold),
    /// Holds the next tree's walk once its root is listed, before it walks.
    HoldWalk(crate::testing::Hold),
    /// Holds each thumbnail the next `LibraryCommand::Thumbnails` or
    /// `LibraryCommand::PhotoThumbnails` asks for before it is read.
    HoldThumbnails(crate::testing::Hold),
    /// Holds the next open's decode, the decode slot taken.
    HoldDecode(crate::testing::Hold),
    /// Cuts the next live frame at Fit before each pass and holds it once its first chunk
    /// is submitted, before the next (decision 112).
    HoldChunks(crate::testing::Hold),
    /// Holds the next `CacheCommand::Clear` at each progress it tells, before each
    /// removal.
    HoldClear(crate::testing::Hold),
}

/// No test's command outside the engine's tests: no value, so no [`Command::Test`].
#[cfg(not(test))]
#[derive(Debug, Clone, PartialEq)]
pub enum TestCommand {}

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
            TestCommand::HoldExport(hold) => self.export_hold = Some(hold),
            TestCommand::HoldPreview(hold) => self.preview_hold = Some(hold),
            TestCommand::HoldSummary(hold) => self.summary_hold = Some(hold),
            TestCommand::HoldFolder(hold) => self.folder_hold = Some(hold),
            TestCommand::HoldWalk(hold) => self.walk_hold = Some(hold),
            TestCommand::HoldThumbnails(hold) => self.thumbnails_hold = Some(hold),
            TestCommand::HoldDecode(hold) => self.decode_hold = Some(hold),
            TestCommand::HoldChunks(hold) => self.chunks_hold = Some(hold),
            TestCommand::HoldClear(hold) => self.clear_hold = Some(hold),
        }
    }

    /// Outside the tests there is no test's command to apply.
    #[cfg(not(test))]
    pub(super) fn test_command(&mut self, command: TestCommand) {
        match command {}
    }
}
