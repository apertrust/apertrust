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

//! Tones, the tuning spike's prototype (decision 131): four sliders in EV over one gain a
//! pixel, the guide a grid of linear Y smoothed by an EIGF, every ramp placed by the
//! guide's floor, median and top. On the spike's branch only, never merged.

mod setup;

use apertrust_plugin::{
    Domain, ImageContext, ImageDesc, Kernel, Manifest, NotPorted, Operation, Param, ParamValues,
    Prepared, Schema, Slot, Stage,
};
pub use setup::*;

/// Generated from `slang/tones.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "tones",
    wgsl: include_str!("../generated/tones.wgsl"),
    derivatives: false,
};

pub struct Tones;

static MANIFEST: Manifest = Manifest {
    id: "tones",
    version: 1,
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 44.5,
    },
    domain: Domain::Scene,
    layers: true,
    differentiable: false,
    radius: 0,
    default_enabled: false,
    photo_mode_views: &[],
    provenance: None,
};

static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        Param::float("highlights", 0.0, -8.0, 8.0),
        Param::float("shadows", 0.0, -8.0, 8.0),
        Param::float("whites", 0.0, -8.0, 8.0),
        Param::float("blacks", 0.0, -8.0, 8.0),
        Param::float("probe", 0.0, 0.0, 3.0),
    ],
};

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

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, NotPorted> {
        let sliders = [
            params.float("highlights"),
            params.float("shadows"),
            params.float("whites"),
            params.float("blacks"),
        ];
        Ok(prepare(
            &Constants::from_env(),
            sliders,
            params.float("probe"),
            input,
            image.whole_image(input),
        ))
    }
}
