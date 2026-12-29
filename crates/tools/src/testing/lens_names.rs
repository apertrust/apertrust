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

//! [`LensNames`], a switched tool that binds Lens correction's Lensfun method with text
//! controls for the camera and the lens and number controls for the crop factor, the
//! focal length and the scale, each one parameter of `lens` as it is, and Scale's automatic
//! scale, a compute end item reading lens's `lensfun_autoscale`: for the session's tests of
//! the lists on request, the follow writes of a choice (decision 171) and a compute's
//! computed value (decision 87). Lens correction's own Lensfun rows are its own tasks.

use apertrust_plugin::{ImageContext, ReadoutValue, Value};

use crate::definition::{
    ButtonIcon, ComputeEnd, ComputedRead, Control, End, Face, ProcessingDefinition, Row, Slider,
    Tab, ToolDefinition,
};
use crate::mapping::{self, Map, Mapping};
use crate::processing::lens_correction::LENSFUN_DATABASE;
use crate::processing::lens_correction::lensfun::{NOT_APPLIED_LINE, NOTED, SHADING_LINE};
use crate::{Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues};

/// A switched tool whose `camera` and `lens` are text controls with lists, and whose
/// `crop`, `focal` and `scale` take a choice's follow writes. Its controls in no row,
/// the two names, are kept, as a page of its own would leave them out.
pub struct LensNames;

/// The most bytes of lens's names, darktable's `char[128]`.
const NAME_BYTES: usize = 127;

/// Scale's compute end item: lens's automatic scale, within Scale's range.
pub const AUTO_SCALE: &str = "auto_scale";

/// What lens computes that [`AUTO_SCALE`] reads.
const LENSFUN_AUTOSCALE: &str = "lensfun_autoscale";

static CONTROLS: [Control; 5] = [
    Control::text_of("camera", "", NAME_BYTES),
    Control::text_of("lens", "", NAME_BYTES),
    Control::number("crop", (0.0, 100.0), 0.01, 0.0, None),
    Control::number("focal", (0.0, 10_000.0), 1.0, 0.0, None),
    Control::number("scale", (0.1, 2.0), 0.01, 1.0, None),
];

/// Each control's parameter of `lens`, of the same name.
const fn same(control: &'static str) -> Mapping {
    Mapping {
        control,
        param: Owned::new("lens", control),
        map: Map::Same,
    }
}

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "lens_names",
        &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("crop")),
                Row::Slider(Slider::new("focal")),
                Row::Slider(Slider::new("scale").end(End::Compute(ComputeEnd {
                    id: AUTO_SCALE,
                    face: Face::Icon(ButtonIcon::Wand),
                    unported: false,
                    computed: &[ComputedRead {
                        id: LENSFUN_AUTOSCALE,
                        operation: "lens",
                    }],
                }))),
                // The operation's notes have their warning lines, as the tool's check
                // holds every tool that owns `lens` to.
                NOT_APPLIED_LINE,
                SHADING_LINE,
            ],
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
    kept: &["camera", "lens"],
    mapping: &[
        same("camera"),
        same("lens"),
        same("crop"),
        same("focal"),
        same("scale"),
    ],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

static OWNS: [Owned; 6] = [
    Owned::new("lens", "method"),
    Owned::new("lens", "camera"),
    Owned::new("lens", "lens"),
    Owned::new("lens", "crop"),
    Owned::new("lens", "focal"),
    Owned::new("lens", "scale"),
];

impl ProcessingTool for LensNames {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn noted(&self) -> &'static [&'static str] {
        &NOTED
    }

    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        let method = Setting::new("lens", "method", Value::Choice(LENSFUN_DATABASE));
        std::iter::once(method)
            .chain(mapping::bind(&DEFINITION, values))
            .collect()
    }

    fn apply(
        &self,
        compute: &str,
        _: &[(&str, &ReadoutValue)],
        computed: &[(&str, f32)],
        _: &Controls,
        _: &ImageContext,
    ) -> Option<Controls> {
        if compute != AUTO_SCALE {
            return None;
        }
        let &(_, scale) = computed.iter().find(|(id, _)| *id == LENSFUN_AUTOSCALE)?;
        let mut writes = Controls::new();
        writes.set("scale", ControlValue::Number(scale.clamp(0.1, 2.0)));
        Some(writes)
    }
}
