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

//! Tools with an auto adjust (decision 143), for the tests of the session's
//! `Command::AutoAdjust` and of the header's wand: [`Lifting`] on exposure and
//! [`Leveling`], switched, on grain, which the pipeline runs after it, and [`Metering`],
//! switched, whose auto adjust computes from a readout of sigmoid's, between the two.

use apertrust_plugin::{ImageContext, ReadoutValue};

use super::{Sample, grey};
use crate::definition::{
    AutoAdjust, Control, End, OperationReadout, Picker, PickerKind, ProcessingDefinition, Row,
    Slider, Space, Tab, ToolDefinition, Unit,
};
use crate::pick::{PickKeys, Picked, Reading};
use crate::{
    Base, ControlValue, Controls, NoReading, Owned, ProcessingTool, Reason, Setting, ToolValues,
};

/// A tool on by default whose auto adjust picks, as Exposure's does: `brightness`, in EV,
/// added to the photo's default exposure as [`Sample`]'s is (`exposure.exposure`), and
/// its picker `brightness`, an area at exposure's output, which moves brightness by what
/// brings the area's mean to 18 % grey, as Sample's does. Its auto adjust is that picker
/// read once over its default area, not ready while brightness is over 2 EV
/// ([`LIFTING_BRIGHT`]).
pub struct Lifting;

/// Why [`Lifting`]'s auto adjust is not ready: its brightness is over 2 EV.
pub const LIFTING_BRIGHT: &str = "tool-lifting-auto_adjust-bright";

static LIFTING_PICKERS: [Picker; 1] = [Picker {
    id: "brightness",
    operation: "exposure",
    kind: PickerKind::Area,
    denoise: false,
    output: true,
    space: Space::Operation,
    keep: false,
    writes: &["brightness"],
    settings: &[],
    words_by: None,
    once: None,
    icon: None,
}];

static LIFTING: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "lifting",
        &[Tab {
            id: None,
            rows: &[Row::Slider(
                Slider::new("brightness").end(End::Picker("brightness")),
            )],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: Some(AutoAdjust::Pick(&LIFTING_PICKERS[0])),
    auto_adjust_excludes: &[],
    switched: false,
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
    controls: &[Control::number(
        "brightness",
        (-3.0, 4.0),
        0.01,
        0.0,
        Some(Unit::Ev),
    )],
    preset_rows: &[],
    views: &[],
    pickers: &LIFTING_PICKERS,
    facts: None,
};

static LIFTING_OWNS: [Owned; 1] = [Owned::new("exposure", "exposure")];

impl ProcessingTool for Lifting {
    fn definition(&self) -> &'static ProcessingDefinition {
        &LIFTING
    }

    fn owns(&self) -> &'static [Owned] {
        &LIFTING_OWNS
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        values: &Controls,
        image: &ImageContext,
        settings: &[(&str, ControlValue)],
        channel: Option<&str>,
        last: Option<&Reading>,
        keys: PickKeys,
    ) -> Option<Picked> {
        let lifts = picker == "brightness";
        lifts.then(|| {
            Sample.pick(
                picker, reading, values, image, settings, channel, last, keys,
            )
        })?
    }

    fn auto_adjust_ready(
        &self,
        values: &Controls,
        _: &ImageContext,
        _: &[(&str, ControlValue)],
        _: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> Result<(), Reason> {
        match values.number("brightness") > 2.0 {
            true => Err(Reason(LIFTING_BRIGHT)),
            false => Ok(()),
        }
    }
}

/// A switched tool whose auto adjust picks, off by default: `level`, from 0 to 10 at 0,
/// owning grain's strength, so grain runs while it is on, and binding nothing; its picker
/// `level`, an area at grain's input, which writes ten times the area's mean grey. Its
/// auto adjust is that picker read once over its default area, always ready.
pub struct Leveling;

static LEVELING_PICKERS: [Picker; 1] = [Picker {
    id: "level",
    operation: "grain",
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &["level"],
    settings: &[],
    words_by: None,
    once: None,
    icon: None,
}];

static LEVELING: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "leveling",
        &[Tab {
            id: None,
            rows: &[Row::Slider(Slider::new("level").end(End::Picker("level")))],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: Some(AutoAdjust::Pick(&LEVELING_PICKERS[0])),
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
    controls: &[Control::number("level", (0.0, 10.0), 0.01, 0.0, None)],
    preset_rows: &[],
    views: &[],
    pickers: &LEVELING_PICKERS,
    facts: None,
};

static LEVELING_OWNS: [Owned; 1] = [Owned::new("grain", "strength")];

impl ProcessingTool for Leveling {
    fn definition(&self) -> &'static ProcessingDefinition {
        &LEVELING
    }

    fn owns(&self) -> &'static [Owned] {
        &LEVELING_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        _: &Controls,
        _: &ImageContext,
        _: &[(&str, ControlValue)],
        _: Option<&str>,
        _: Option<&Reading>,
        _: PickKeys,
    ) -> Option<Picked> {
        if picker != "level" {
            return None;
        }
        let mut writes = Controls::new();
        let level = (10.0 * grey(&reading.input)).clamp(0.0, 10.0);
        writes.set("level", ControlValue::Number(level));
        Some(Picked {
            writes,
            shown: Default::default(),
        })
    }
}

/// A switched tool whose auto adjust computes, off by default: `level`, from 0 to 10 at 0,
/// owning sigmoid's middle grey contrast, so sigmoid runs while it is on, and binding
/// nothing; its readout, sigmoid's input histogram, and its compute [`METER`], which writes
/// ten times the histogram's mean position. Its auto adjust is that compute, always ready;
/// it works out nothing from a histogram with no pixels, or where `level` is already over
/// [`METERED_ENOUGH`].
pub struct Metering;

/// [`Metering`]'s compute, and its auto adjust.
pub const METER: &str = "meter";

/// [`Metering`]'s readout, sigmoid's input histogram.
pub const METERED: &str = "sigmoid_input_histogram";

/// The `level` over which [`Metering`] has nothing to work out.
pub const METERED_ENOUGH: f32 = 5.0;

static METERING: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "metering",
        &[Tab {
            id: None,
            rows: &[Row::Slider(Slider::new("level"))],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: Some(AutoAdjust::Compute(METER)),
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
    readouts: &[OperationReadout {
        id: METERED,
        operation: "sigmoid",
    }],
    controls: &[Control::number("level", (0.0, 10.0), 0.01, 0.0, None)],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

static METERING_OWNS: [Owned; 1] = [Owned::new("sigmoid", "middle_grey_contrast")];

impl ProcessingTool for Metering {
    fn definition(&self) -> &'static ProcessingDefinition {
        &METERING
    }

    fn owns(&self) -> &'static [Owned] {
        &METERING_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn apply(
        &self,
        compute: &str,
        readings: &[(&str, &ReadoutValue)],
        _: &[(&str, f32)],
        values: &Controls,
        _: &ImageContext,
    ) -> Option<Controls> {
        if values.number("level") > METERED_ENOUGH {
            return None;
        }
        let (_, ReadoutValue::Histogram(histogram)) =
            readings.iter().find(|(id, _)| *id == METERED)?
        else {
            return None;
        };
        let counts = histogram.channels.first()?;
        let total: f64 = counts.iter().map(|&count| f64::from(count)).sum();
        if compute != METER || total == 0.0 {
            return None;
        }
        let weighted: f64 = (counts.iter().enumerate())
            .map(|(bin, &count)| (bin as f64 + 0.5) * f64::from(count))
            .sum();
        let mean = weighted / total / counts.len() as f64;
        let mut writes = Controls::new();
        writes.set("level", ControlValue::Number((10.0 * mean) as f32));
        Some(writes)
    }
}
