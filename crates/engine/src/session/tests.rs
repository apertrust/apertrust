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

//! The session's tests, by what they test, beside the harness and the helpers they share
//! (`support`).

mod batch;
mod chunks;
mod controls;
mod disk_cache;
mod fields;
mod folders;
mod frames;
mod gestures;
mod history;
mod import;
mod metadata;
mod numbering;
mod opening;
/// The colour pickers through the session (decision 79).
mod pickers;
mod protocol;
mod rendered_thumbnails;
mod saving;
mod scopes;
mod selection;
mod set_tool;
mod styles;
mod summary;
mod support;
mod tasks;
mod values;
mod view;

use std::sync::mpsc::Receiver;

use apertrust_operations::OPERATIONS;
use apertrust_tools::testing::{self, Defaultless, Faulty, Pushing, Sample};
use apertrust_tools::{
    ChoiceStyle, Control, ControlError, ControlKind, Coordinate, Owned, PresetRow,
    ProcessingDefinition, Reset, Row, Slider, Tab, ToolDefinition, ToolValues, View,
};

use super::*;
use crate::compute::read_buffer;
use crate::gpu::GpuOptions;
use crate::jobs::testing::{Fault, Synthetic, Told};
use crate::jobs::{Destination, Message, Offer, State, TaskError};
use crate::pipeline::Instance;
use crate::raw;
use open::testing::loading;
use open::{Metadata, Mosaic};
use support::{
    BUILD, CAMERA, Driven, Heard, Touchy, answered, apply, beside_a_viewport, brightened,
    brightened_log, cancel, control, coordinate, corpus_raw, direct, ended, failures, follow,
    frame, frame_after, frame_pixels, frame_through, gpu, grain_and_bias, job_of, library_of, live,
    look, of_job, open_folder, open_live, pair, photo_folder, pixels, refusal, remove, reset,
    scratch, set, slot_of, spawned, start, start_with, synthetic, until, unviewed, values, viewed,
    written,
};
