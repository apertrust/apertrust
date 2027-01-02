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

mod auto_adjust;
/// The rest of a zoomed round run area by area, at idle turns (decision 99).
mod background;
mod batch;
mod chunks;
mod classifiers;
mod computes;
mod controls;
mod crop_frame;
mod device_lost;
mod disk_cache;
mod drag_freeze;
mod drag_scale;
mod fields;
mod folders;
mod frames;
mod gestures;
mod history;
mod hold;
mod import;
mod interim;
mod levels_pickers;
mod listed;
mod memory;
mod metadata;
mod mode_reading;
mod mode_scroll;
/// A geometry drag's placement of the last frame through the session (decision 181).
mod moved;
/// An operation's notes through the session (decision 171).
mod notes;
mod numbering;
mod opening;
mod photo_gestures;
mod photo_mode;
/// The colour pickers through the session (decision 79).
mod pickers;
mod protocol;
/// The readouts through the session (decision 19).
mod readouts;
mod rendered_thumbnails;
mod samples;
mod saving;
mod scopes;
mod selection;
mod set_tool;
mod setup_work;
mod styles;
mod summary;
mod support;
mod tasks;
mod text_choices;
mod tone_mapper;
mod tool_view;
mod update;
mod values;
mod view;
mod warp;

use std::sync::mpsc::Receiver;

use apertrust_operations::OPERATIONS;
use apertrust_plugin::ParamValues;
use apertrust_tools::testing::{self, Defaultless, Faulty, Pushing, Sample};
use apertrust_tools::{
    Base, ChoiceStyle, Control, ControlError, ControlKind, Coordinate, Owned, PresetRow,
    ProcessingDefinition, Row, Slider, Tab, ToolDefinition, ToolValues, View,
};

use super::*;
use crate::compute::{Timings, read_buffer};
use crate::gpu::{GpuOptions, Submissions};
use crate::jobs::testing::{Fault, Synthetic, Told};
use crate::jobs::{Destination, Message, Offer, State, TaskError};
use crate::pipeline::{Instance, Pipe, PlanError};
use crate::raw;
use crate::testing::{remove, scratch};
use open::testing::loading;
use open::{Metadata, Mosaic};
use support::{
    BUILD, CAMERA, COPIED_FROM, Card, DEFAULTS, Driven, Heard, TOOLS, Touchy, apply,
    beside_a_viewport, bits, brightened, brightened_log, cancel, control, coordinate, corpus_raw,
    direct, edit, ended, failures, file, fitted, follow, frame, frame_after, frame_pixels,
    frame_through, framed, gpu, grain_and_bias, hide, history, job_of, last_frame, library_of,
    live, look, of_job, on, open_folder, open_live, pair, photo_folder, pixels, placed, rated,
    refusal, reset, set, slot_of, spawned, start, start_with, synthetic, synthetic_on_an_x_t5,
    taken, undo, until, unviewed, values, viewed, write_elsewhere, written,
};
