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

//! What the engine needs to know about an operation before running it.

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ReadoutDecl;

/// An operation's place and properties (architecture decision 20).
#[derive(Debug)]
pub struct Manifest {
    /// darktable's operation name for a port, such as `exposure`; edits and the CLI
    /// name the operation by it.
    pub id: &'static str,
    /// The operation's own version, raised when its output changes.
    pub version: u32,
    pub slot: Slot,
    /// Its second place, after the tone mappers, where its tool lets an edit move every
    /// instance of it (decision 151): rgb curve's and rgb levels', in the same stage as their
    /// first. `None` for every other operation.
    pub second_slot: Option<Slot>,
    pub domain: Domain,
    /// Whether the operation can run on a masked layer.
    pub layers: bool,
    /// Whether its kernel exports the derivative entry points.
    pub differentiable: bool,
    /// Its neighbourhood radius at full resolution, in pixels; 0 for a per-pixel
    /// operation. Tiles overlap by it.
    pub radius: u32,
    /// Whether an unedited photo runs it, darktable's name for the same idea (decision
    /// 28): decision 22's eight and colour calibration (decision 27) do. Any other
    /// operation is planned only while a tool's binding sets one of its parameters, so
    /// it needs no identity setting, and none of its parameters can be set or saved at
    /// operation level.
    pub default_enabled: bool,
    pub provenance: Option<Provenance>,
    /// The views it shows while an Adjust photo mode on asks for one (decision 124), each
    /// a word whose meaning the operation gives through
    /// [`ImageContext::photo_mode_view`](crate::ImageContext::photo_mode_view): rotate and
    /// perspective's `uncropped`. None for most.
    pub photo_mode_views: &'static [&'static str],
    /// The views it shows on the photo in place of the render while its tool's View is on
    /// (decision 107), each a word its `prepare` reads through
    /// [`ImageContext::view_of`](crate::ImageContext::view_of). None for most.
    pub views: &'static [ViewDef],
    /// The readouts it can measure for its tool's panel (decision 19), each an id its
    /// `prepare` gives a [`crate::ReadoutPass`] of and its
    /// [`crate::Operation::readout`] decodes, with how many places its pass reads
    /// (decision 139): the tone equalizer's `mask_histogram`, of none. None for most.
    pub readouts: &'static [ReadoutDecl],
    /// The ids of the notes its `prepare` can give (decision 171), each a
    /// [`crate::Note`]'s, which its tool's warning of the same id shows. None for most.
    pub notes: &'static [&'static str],
}

impl Manifest {
    /// Its readout `id`, where it lists one.
    pub fn readout(&self, id: &str) -> Option<&'static ReadoutDecl> {
        self.readouts.iter().find(|readout| readout.id == id)
    }

    /// Where it runs: its second slot where `second` places it there and it declares one,
    /// else its first (decision 151).
    pub fn slot_at(&self, second: bool) -> Slot {
        match self.second_slot {
            Some(slot) if second => slot,
            _ => self.slot,
        }
    }
}

/// A view of [`Manifest::views`] (decision 107).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewDef {
    /// Its word: the tone equalizer's `zones`.
    pub id: &'static str,
    /// Whether it is shown alone, the operations after it left out but those that move
    /// pixels, as darktable's pass-through display of a module's mask skips every module
    /// after it but those that distort (`pixelpipe_hb.c`, `dt_pipe_mask_display`): the
    /// tone equalizer's zones, a grey the screen shows as it is. Otherwise the rest of the
    /// pipe renders what it shows, as darktable's does with color balance rgb's
    /// checkerboard over its output (`colorbalancergb.c:908-935`).
    pub alone: bool,
}

/// Where an operation runs: the stage whose data it reads, and its number in the
/// pipeline order within that stage (decision 22: darktable's place in its v5.0 order,
/// `src/common/iop_order.c`, where Apertrust keeps it, otherwise a number between the new
/// neighbours). An operation cannot reorder the pipeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub stage: Stage,
    pub order: f32,
}

impl Slot {
    /// Pipeline order: by stage, then by order number.
    pub fn pipeline_order(&self, other: &Self) -> Ordering {
        self.stage
            .cmp(&other.stage)
            .then(self.order.total_cmp(&other.order))
    }
}

/// A stretch of the pipeline with one data format (`docs/engine.md`, Data).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stage {
    /// The mosaic, one value per photosite, up to demosaic.
    Raw,
    /// RGBA in the camera's own primaries, from demosaic to the input profile.
    CameraRgb,
    /// RGBA in the working space, linear Rec2020, up to the tone mapper.
    WorkingSpace,
    /// RGBA after the tone mapper.
    Display,
    /// RGBA in the output's colour space, from output colour on.
    Output,
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stage::Raw => "raw",
            Stage::CameraRgb => "camera RGB",
            Stage::WorkingSpace => "working space",
            Stage::Display => "display",
            Stage::Output => "output",
        })
    }
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.stage, self.order)
    }
}

/// Whether an operation works on scene light or on the image as displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Scene,
    Display,
}

/// Where a darktable port comes from, for traceability and GPL attribution.
#[derive(Debug, Clone, Copy)]
pub struct Provenance {
    /// darktable's module, by its operation name.
    pub darktable_module: &'static str,
    /// The release its port follows, and that release's commit: the one it was ported from,
    /// or, for a port from a commit of darktable's master that release holds, the release it
    /// was followed to, the master commit named in its port spec.
    pub release: &'static str,
    pub commit: &'static str,
    /// The darktable source files it ports.
    pub sources: &'static [&'static str],
}
