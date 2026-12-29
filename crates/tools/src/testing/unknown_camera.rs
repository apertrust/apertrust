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

//! [`UnknownCamera`], a switched tool that binds Lens correction's Lensfun method on a
//! camera lensfun's database lacks, so every photo renders with the method's note that it
//! is not applied (decision 171) while the tool is on, for the clients' tests that they
//! say it: the export job's results, the CLI's warning lines and MCP's results. Lens
//! correction binds the method once its Lensfun rows are built.

use apertrust_plugin::{ImageContext, Value};

use crate::definition::{ProcessingDefinition, Tab, ToolDefinition};
use crate::processing::lens_correction::LENSFUN_DATABASE;
use crate::processing::lens_correction::lensfun::{NOT_APPLIED_LINE, NOTED, SHADING_LINE};
use crate::{Base, Owned, ProcessingTool, Setting, ToolValues};

/// The camera [`UnknownCamera`] names, which lensfun's database has none of.
pub const UNKNOWN_CAMERA: &str = "Nonesuch NS-1";

/// The text of the note the Lensfun method gives for [`UNKNOWN_CAMERA`].
pub const UNKNOWN_CAMERA_NOTE: &str =
    "the Lensfun method: lensfun's database has no camera Nonesuch NS-1";

/// A switched tool with no control, turned on by `Command::Enable`, that binds lens's
/// Lensfun method on [`UNKNOWN_CAMERA`], so the method's `prepare` gives its note
/// `camera_not_found` and the render copies its input. It owns the parameters it sets, so
/// a note of lens's first instance is its own.
pub struct UnknownCamera;

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "unknown_camera",
        &[Tab {
            id: None,
            // The note it makes the operation give shows on its warning line, as the
            // tool's check holds every tool that owns `lens` to.
            rows: &[NOT_APPLIED_LINE, SHADING_LINE],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &[],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

static OWNS: [Owned; 2] = [Owned::new("lens", "method"), Owned::new("lens", "camera")];

impl ProcessingTool for UnknownCamera {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn noted(&self) -> &'static [&'static str] {
        &NOTED
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        let camera = Value::Text(UNKNOWN_CAMERA.to_owned());
        vec![
            Setting::new("lens", "method", Value::Choice(LENSFUN_DATABASE)),
            Setting::new("lens", "camera", camera),
        ]
    }
}
