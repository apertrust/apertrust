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

//! Tones, an operation of Apertrust's own (decision 131): Highlights, Shadows, Whites and
//! Blacks as one gain a pixel, 2 to the sum of four shifts in stops, each a slider's
//! stops times a weight placed by the photo's own median, top and floor. Highlights and
//! Shadows read a guide, the input's linear Y on a grid of fixed size smoothed by the EIGF
//! filter; Whites and Blacks the pixel's own Y. See `docs/tools/tones.md`.
//!
//! No darktable module is behind it: its kernel is held to the CPU reference in
//! [`reference`](mod@reference) and by the gradient check (`docs/testing.md`, Operations
//! of Apertrust's own). Version 1's constants are [`response`]'s. It is in `OPERATIONS` with
//! `default_enabled` off: an unedited photo does not run it, and the session plans it
//! only while its tool sets one of its parameters (decisions 28 and 131).

pub mod reference;
pub mod response;
mod setup;

use apertrust_plugin::{
    Domain, Format, ImageContext, ImageDesc, Kernel, Manifest, NotPorted, Operation, Param,
    ParamValues, PrepareError, Prepared, Schema, Slot, Stage, Value,
};
pub use setup::*;

/// Generated from `slang/tones.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "tones",
    wgsl: include_str!("../generated/tones.wgsl"),
    derivatives: true,
};

pub struct Tones;

static MANIFEST: Manifest = Manifest {
    id: "tones",
    version: 1,
    // Apertrust's own, between RGB levels (43) and sigmoid (45.3) (decision 131).
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 44.5,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: true,
    differentiable: true,
    // `main` reads only its own pixel; the guide and the statistic are whole-image passes.
    radius: 0,
    // Planned only while its tool is on (decisions 28 and 131).
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    // No darktable module is behind it.
    provenance: None,
    notes: &[],
};

/// The four sliders, in EV: Shadows' range is ±3, the others' ±2 (decision 131;
/// `docs/tools/tones.md`, Version 1's response).
static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        Param::float("highlights", 0.0, -2.0, 2.0),
        Param::float("shadows", 0.0, -3.0, 3.0),
        Param::float("whites", 0.0, -2.0, 2.0),
        Param::float("blacks", 0.0, -2.0, 2.0),
    ],
};

/// The four shifts, in stops at the tones each slider is named for: the operation's
/// parameters, and what its derivative entry points differentiate against, in this order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shifts {
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
}

impl Shifts {
    /// Each field, in the order of the parameters and the derivative outputs.
    pub fn to_array(self) -> [f32; 4] {
        [self.highlights, self.shadows, self.whites, self.blacks]
    }

    /// The shifts from each field's value, in [`Shifts::to_array`]'s order.
    pub fn from_array([highlights, shadows, whites, blacks]: [f32; 4]) -> Shifts {
        Shifts {
            highlights,
            shadows,
            whites,
            blacks,
        }
    }
}

/// The parameter names, in the order of [`Shifts`]' fields.
pub const PARAMETERS: [&str; 4] = ["highlights", "shadows", "whites", "blacks"];

/// The shifts from resolved parameter values.
pub fn settings(params: &ParamValues) -> Shifts {
    Shifts {
        highlights: params.float("highlights"),
        shadows: params.float("shadows"),
        whites: params.float("whites"),
        blacks: params.float("blacks"),
    }
}

/// The parameter values for these shifts: the inverse of [`settings`]. They still need
/// checking against the schema ([`Schema::resolve`]).
pub fn values(shifts: &Shifts) -> ParamValues {
    let mut values = ParamValues::new();
    for (name, value) in PARAMETERS.into_iter().zip(shifts.to_array()) {
        values.set(name, Value::Float(value));
    }
    values
}

impl Operation for Tones {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// The passes over the whole image at the pipe's scale, which the guide and the
    /// statistic cover in every pipe and `main` reads at its pixel's place there, so a
    /// region of the zoomed view binds what a round over the whole image built
    /// (decision 15).
    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        if input.format != Format::Rgba {
            return Err(NotPorted {
                operation: "tones",
                what: "images other than RGBA",
            }
            .into());
        }
        Ok(setup::prepare(
            &settings(params),
            input,
            image.whole_image(input),
        ))
    }

    /// The grid's one pass that reads the input writes only the cells whose pixels its
    /// tile holds, and the rest read only scratch: an export's first round runs it in
    /// each tile, each cell computed whole by the tile holding its first pixel
    /// (decision 15; `docs/tools/tones.md`, How it works).
    fn tiles_whole_image_passes(&self, _params: &ParamValues) -> bool {
        true
    }

    /// The widest cell, so that tile holds all of a cell's pixels.
    fn first_round_overlap(
        &self,
        _params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> u32 {
        setup::overlap(image.whole_image(input))
    }
}

#[cfg(test)]
mod tests;
