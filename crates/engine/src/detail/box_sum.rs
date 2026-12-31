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

//! A whole-image operation of the engine's tests for a zoomed round run area by area
//! (decision 99): a direct box sum of [`RADIUS`] that declares its whole-image reach, the
//! smallest shape of what the promise asks. Its first whole-image pass gathers its input
//! into a working buffer laid out as the round area's window, or as the whole stage, its
//! second sums each place's box in a fixed order into a held buffer laid out as the whole
//! stage, writing only the area, and `main` mixes the box's mean into the input by `gain`.
//! [`BOX_SUM_SHORT`] declares a reach a pixel short, so an area near its window's edge
//! clamps where the whole stage reads on; [`BOX_SUM_AFTER`] is the same operation later in
//! the pipeline, for two such rounds in a row. Each covers the window before a crop.

use apertrust_plugin::{
    Binding, Domain, ImageContext, ImageDesc, Kernel, Kind, Manifest, Operation, Param,
    ParamValues, Pass, PassKind, PrepareError, Prepared, Resource, Schema, Scratch, Slot, Stage,
};

/// The box's radius, at the pipe's scale.
pub const RADIUS: u32 = 3;

const WGSL: &str = r#"
struct Uniforms {
    width: u32, height: u32, origin_x: u32, origin_y: u32,
    full_width: u32, full_height: u32, scale: f32, repeat: u32,
    input_base: u32, output_base: u32, reserved0: u32, reserved1: u32,
    gain: f32, radius: u32, reserved2: u32, reserved3: u32,
    whole: vec4<u32>,
    working: vec4<u32>,
    area: vec4<u32>,
    image: vec4<u32>,
}

@group(0) @binding(0) var<storage, read> source: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> written: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> u: Uniforms;
@group(0) @binding(10) var<storage, read_write> gathered: array<vec4<f32>>;
@group(0) @binding(11) var<storage, read_write> summed: array<vec4<f32>>;

fn local(p: vec2<u32>, box: vec4<u32>) -> u32 {
    return (p.y - box.y) * box.z + (p.x - box.x);
}

@compute @workgroup_size(16, 16)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.image.z || id.y >= u.image.w) { return; }
    let p = u.image.xy + id.xy;
    let end = u.working.xy + u.working.zw;
    if (p.x < u.working.x || p.y < u.working.y || p.x >= end.x || p.y >= end.y) { return; }
    gathered[local(p, u.working)] = source[id.y * u.image.z + id.x];
}

@compute @workgroup_size(16, 16)
fn sum(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.area.z || id.y >= u.area.w) { return; }
    let p = vec2<i32>(u.area.xy + id.xy);
    let r = i32(u.radius);
    let low = vec2<i32>(u.whole.xy);
    let high = vec2<i32>(u.whole.xy + u.whole.zw) - vec2<i32>(1);
    let near = vec2<i32>(u.working.xy);
    let far = vec2<i32>(u.working.xy + u.working.zw) - vec2<i32>(1);
    var total = vec4<f32>(0.0);
    for (var dy = -r; dy <= r; dy++) {
        for (var dx = -r; dx <= r; dx++) {
            let q = clamp(clamp(p + vec2<i32>(dx, dy), low, high), near, far);
            total += gathered[local(vec2<u32>(q), u.working)];
        }
    }
    summed[local(vec2<u32>(p), u.whole)] = total;
}

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.image.z || id.y >= u.image.w) { return; }
    let i = id.y * u.image.z + id.x;
    let side = f32(2u * u.radius + 1u);
    let mean = summed[local(u.image.xy + id.xy, u.whole)] / (side * side);
    written[i] = vec4<f32>(mix(source[i].rgb, mean.rgb, u.gain), source[i].a);
}
"#;

static SCHEMA: Schema = Schema {
    version: 1,
    params: &[Param {
        name: "gain",
        kind: Kind::Float {
            default: 0.5,
            min: 0.0,
            max: 1.0,
        },
    }],
};

/// Its manifest at `order` among the camera RGB operations, after exposure and before the
/// tone equalizer and crop, as `id`.
const fn manifest(id: &'static str, order: f32) -> Manifest {
    Manifest {
        id,
        version: 1,
        slot: Slot {
            stage: Stage::CameraRgb,
            order,
        },
        second_slot: None,
        domain: Domain::Scene,
        layers: false,
        differentiable: false,
        radius: 0,
        default_enabled: true,
        photo_mode_views: &[],
        views: &[],
        readouts: &[],
        provenance: None,
        notes: &[],
    }
}

static MANIFEST: Manifest = manifest("box_sum", 22.5);
static MANIFEST_AFTER: Manifest = manifest("box_sum_after", 23.5);
static KERNEL: Kernel = Kernel {
    name: "box_sum",
    wgsl: WGSL,
    derivatives: false,
};
static KERNEL_AFTER: Kernel = Kernel {
    name: "box_sum_after",
    wgsl: WGSL,
    derivatives: false,
};

/// The box sum, as `manifest` names it, declaring `declared` as its reach.
pub struct BoxSum {
    manifest: &'static Manifest,
    kernel: &'static Kernel,
    declared: u32,
}

/// The box sum, its reach declared right.
pub static BOX_SUM: BoxSum = BoxSum {
    manifest: &MANIFEST,
    kernel: &KERNEL,
    declared: RADIUS,
};

/// The box sum, its reach declared a pixel short.
pub static BOX_SUM_SHORT: BoxSum = BoxSum {
    manifest: &MANIFEST,
    kernel: &KERNEL,
    declared: RADIUS - 1,
};

/// A second box sum after the first.
pub static BOX_SUM_AFTER: BoxSum = BoxSum {
    manifest: &MANIFEST_AFTER,
    kernel: &KERNEL_AFTER,
    declared: RADIUS,
};

impl Operation for BoxSum {
    fn manifest(&self) -> &'static Manifest {
        self.manifest
    }
    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }
    fn kernel(&self) -> &'static Kernel {
        self.kernel
    }
    fn tiles_whole_image_passes(&self, _params: &ParamValues) -> bool {
        true
    }
    fn whole_image_reach(&self, _params: &ParamValues, _image: &ImageContext) -> Option<u32> {
        Some(self.declared)
    }
    fn whole_image_covers_window(&self, _params: &ParamValues) -> bool {
        true
    }
    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let [width, height] = image.whole_image(input);
        let whole = image.window.unwrap_or([0, 0, width, height]);
        // Its working buffer is the round area's window, which its input is, or the whole
        // stage; its held one always the whole stage, of which it writes the area.
        let layout = image.round_area.map_or(whole, |_| input.region());
        let area = image.round_area.unwrap_or(whole);
        let words = [params.float("gain").to_bits(), RADIUS, 0, 0]
            .into_iter()
            .chain(whole)
            .chain(layout)
            .chain(area)
            .chain(input.region());
        let uniforms: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
        let pass = |entry_point, kind, bindings: &[(u32, Resource)]| Pass {
            entry_point,
            kind,
            bindings: [(2, Resource::Uniforms)]
                .iter()
                .chain(bindings)
                .map(|&(binding, resource)| Binding::new(binding, resource))
                .collect(),
            ..Pass::per_pixel(uniforms.clone(), Vec::new())
        };
        let gather = pass(
            "gather",
            PassKind::Reduction,
            &[(0, Resource::Input), (10, Resource::Scratch(0))],
        );
        let sum = Pass {
            size: Some([area[2], area[3]]),
            ..pass(
                "sum",
                PassKind::Reduction,
                &[(10, Resource::Scratch(0)), (11, Resource::Scratch(1))],
            )
        };
        let main = pass(
            "main",
            PassKind::PerPixel,
            &[
                (0, Resource::Input),
                (1, Resource::Output),
                (11, Resource::Scratch(1)),
            ],
        );
        let bytes = |[.., width, height]: [u32; 4]| 16 * u64::from(width) * u64::from(height);
        Ok(Prepared {
            passes: vec![gather, sum, main],
            scratch: vec![Scratch::new(bytes(layout)), Scratch::new(bytes(whole))],
            ..Prepared::per_pixel(input, Vec::new(), Vec::new())
        })
    }
}
