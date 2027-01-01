// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2021-2026  darktable developers (ported from src/iop/crop.c)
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

//! Crop, ported from darktable (`src/iop/crop.c`, `docs/ports/crop.md`): keeps a window of
//! the photo, its margins fractions of the input, and in an export trims it to an exact
//! aspect, as darktable's does.
//!
//! Its [`Geometry`] holds darktable's `modify_roi_out`, `modify_roi_in`,
//! `distort_transform` and `distort_backtransform`, their sizes in
//! [`apertrust_color::crop`], which its tool shares. Every window is a translation of its
//! input region (decision 16), so `prepare` returns no pass: the planner hands the input's
//! buffer on, its origin moved. The kernel is kept for its own test and, later, a mask's
//! warp. Off on a new photo, as darktable's is (decision 32).

use apertrust_color::crop::{clamped, reduce_aligners, region_corner, window};
use apertrust_plugin::{
    Binding, Domain, Extent, Geometry, ImageContext, ImageDesc, Kernel, Kind, Manifest, Operation,
    Param, ParamValues, Pass, PipeKind, PrepareError, Prepared, Provenance, Resource, Schema, Slot,
    Stage, Value,
};

/// Generated from `slang/crop.slang`. A window has no continuous parameter to
/// differentiate.
pub const KERNEL: Kernel = Kernel {
    name: "crop",
    wgsl: include_str!("../generated/crop.wgsl"),
    derivatives: false,
};

pub struct Crop;

static MANIFEST: Manifest = Manifest {
    id: "crop",
    version: 1,
    slot: Slot {
        stage: Stage::CameraRgb,
        order: 24.5,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    // darktable leaves it off on a new photo.
    default_enabled: false,
    // Crop's (decision 124): the photo uncropped ([`Crop::geometry`]).
    photo_mode_views: &[UNCROPPED],
    views: &[],
    readouts: &[],
    provenance: Some(Provenance {
        darktable_module: "crop",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &["src/iop/crop.c", "src/common/imagebuf.c"],
    }),
    notes: &[],
};

/// The aspect's terms' range: every one of darktable's aspects, and every whole number
/// an f32 control holds exactly (`docs/ports/crop.md`, Parameters).
const RATIO_RANGE: i64 = 1 << 24;

const fn margin(name: &'static str, default: f32) -> Param {
    Param {
        name,
        kind: Kind::Float {
            default,
            min: 0.0,
            max: 1.0,
        },
    }
}

const fn ratio(name: &'static str) -> Param {
    Param {
        name,
        kind: Kind::Int {
            default: -1,
            min: -RATIO_RANGE,
            max: RATIO_RANGE,
        },
    }
}

/// darktable `dt_iop_crop_params_t`, version 3: the frame's left, top, right and bottom
/// edges as fractions of the input, and the aspect's terms, −1:−1 darktable's "not set
/// yet", which renders as freehand.
static SCHEMA: Schema = Schema {
    version: 3,
    params: &[
        margin("cx", 0.0),
        margin("cy", 0.0),
        margin("cw", 1.0),
        margin("ch", 1.0),
        ratio("ratio_n"),
        ratio("ratio_d"),
    ],
};

/// The frame `params` hold, left, top, right and bottom, as `commit_params` clamps it.
pub fn frame(params: &ParamValues) -> [f32; 4] {
    clamped(["cx", "cy", "cw", "ch"].map(|name| params.float(name)))
}

/// The aspect `params` hold, `ratio_d` and `ratio_n`.
pub fn aspect(params: &ParamValues) -> [i32; 2] {
    ["ratio_d", "ratio_n"].map(|name| params.int(name).clamp(-RATIO_RANGE, RATIO_RANGE) as i32)
}

/// darktable's maps for one frame and aspect in one pipe: only an export aligns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CropGeometry {
    pub frame: [f32; 4],
    pub ratio: [i32; 2],
    pub export: bool,
}

impl CropGeometry {
    /// Its maps for `params` in the pipe `image` names, `None` where every input keeps
    /// all of itself: the whole frame, unaligned.
    pub fn of(params: &ParamValues, image: &ImageContext) -> Option<Self> {
        let geometry = Self {
            frame: frame(params),
            ratio: aspect(params),
            export: image.pipe == PipeKind::Export,
        };
        let [d, n] = geometry.ratio;
        let aligns = geometry.export && d != 0 && n != 0 && reduce_aligners(d, n).1;
        (geometry.frame != [0.0, 0.0, 1.0, 1.0] || aligns).then_some(geometry)
    }

    /// The window of an input `input` at full resolution.
    fn window(&self, input: [u32; 2]) -> [u32; 4] {
        window(input, self.frame, self.ratio, self.export)
    }
}

impl Geometry for CropGeometry {
    /// darktable's `modify_roi_out`: the window's size.
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        let [.., width, height] = self.window(input);
        [width, height]
    }

    /// darktable's `modify_roi_in`: the output region moved by the frame's corner at the
    /// pipe's scale, its size kept, then pulled back where it would end past the input.
    fn input_region(&self, input: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
        let [cx, cy] = region_corner(input.full, input.scale, self.frame, [x, y]);
        let [w, h] = input.scaled;
        [
            cx.min(w.saturating_sub(width)),
            cy.min(h.saturating_sub(height)),
            width,
            height,
        ]
    }

    /// darktable's `distort_transform`: less the window's corner on the input at full
    /// resolution, `None` outside the window.
    fn forward(&self, input: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [left, top, width, height] = self.window(input).map(|v| v as f32);
        let (x, y) = (x - left, y - top);
        ((0.0..=width).contains(&x) && (0.0..=height).contains(&y)).then_some([x, y])
    }

    /// darktable's `distort_backtransform`: plus the window's corner.
    fn backward(&self, input: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [left, top, ..] = self.window(input).map(|v| v as f32);
        Some([x + left, y + top])
    }

    /// Yes: a translation, whatever its window (decision 181).
    fn projective(&self) -> bool {
        true
    }

    /// No: a window runs no pass, its output its input region moved (decision 153).
    fn makes_any_region(&self, _input: [u32; 2]) -> bool {
        false
    }
}

/// The kernel's pass reading `input`, the input region, whose output region's corner,
/// the pass header's origin, moved by `corner` is the input region's corner at the pipe's
/// scale (`slang/crop.slang`). `prepare` never returns it: a window is a translation. Its
/// test dispatches it.
pub fn kernel_pass(input: &ImageDesc, corner: [u32; 2]) -> Pass {
    let words = [
        corner[0],
        corner[1],
        input.origin[0],
        input.origin[1],
        input.width,
        0,
        0,
        0,
    ];
    Pass {
        bindings: vec![
            Binding::new(0, Resource::Input),
            Binding::new(1, Resource::Output),
            Binding::new(2, Resource::Uniforms),
        ],
        ..Pass::per_pixel(
            words.iter().flat_map(|w| w.to_le_bytes()).collect(),
            Vec::new(),
        )
    }
}

impl Operation for Crop {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// darktable's `reload_defaults`: the margins from a DNG's user crop, its left, top,
    /// right and bottom applied to crop's input as they are, else the whole frame; the
    /// aspect −1:−1 either way.
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let mut values = SCHEMA.defaults();
        let user_crop = image.camera.as_ref().and_then(|camera| camera.user_crop);
        if let Some([top, left, bottom, right]) = user_crop {
            for (name, edge) in [("cx", left), ("cy", top), ("cw", right), ("ch", bottom)] {
                values.set(name, Value::Float(edge));
            }
        }
        values
    }

    /// No pass: the output is the input region, which the planner places at the window
    /// (decision 16).
    fn prepare(
        &self,
        _params: &ParamValues,
        _image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        Ok(Prepared {
            output: *input,
            passes: Vec::new(),
            scratch: Vec::new(),
            readouts: Vec::new(),
            notes: Vec::new(),
            deferred: Vec::new(),
        })
    }

    /// Its maps, none where the window keeps every input whole, and none under the
    /// [`UNCROPPED`] view, the photo uncropped while Crop's frame is edited on it.
    fn geometry(&self, params: &ParamValues, image: &ImageContext) -> Option<Box<dyn Geometry>> {
        if image.photo_mode_view(MANIFEST.id) == Some(UNCROPPED) {
            return None;
        }
        CropGeometry::of(params, image).map(|geometry| Box::new(geometry) as Box<dyn Geometry>)
    }
}

/// The view of Crop's Adjust photo mode, under which the viewport shows the photo
/// uncropped, as darktable's focused module takes the whole image (`crop.c` 625–632;
/// decision 124, [`Manifest::photo_mode_views`]); an export, a thumbnail and a still crop.
pub const UNCROPPED: &str = "uncropped";

#[cfg(test)]
mod tests {
    use apertrust_plugin::{Camera, Pattern};

    use super::*;

    fn params(frame: [f32; 4], ratio: [i64; 2]) -> ParamValues {
        let mut values = ParamValues::new();
        for (name, value) in ["cx", "cy", "cw", "ch"].into_iter().zip(frame) {
            values.set(name, Value::Float(value));
        }
        values.set("ratio_d", Value::Int(ratio[0]));
        values.set("ratio_n", Value::Int(ratio[1]));
        SCHEMA.resolve(&values).unwrap()
    }

    fn export() -> ImageContext {
        ImageContext::full(3908, 2602)
    }

    fn viewport() -> ImageContext {
        ImageContext {
            pipe: PipeKind::Viewport,
            ..export()
        }
    }

    /// A raw's context whose camera has `user_crop`, top, left, bottom and right.
    fn dng(user_crop: Option<[f32; 4]>) -> ImageContext {
        ImageContext {
            camera: Some(Camera {
                make: "Leica".to_owned(),
                model: "Q2".to_owned(),
                alias: "Q2".to_owned(),
                width: 3908,
                height: 2602,
                cfa: None,
                black: Pattern {
                    width: 1,
                    height: 1,
                    values: vec![0.0],
                },
                white: 16383.0,
                white_balance: None,
                xyz_to_camera: None,
                embedded_matrix: false,
                crop: [0, 0, 3908, 2602],
                declared: [0, 0, 3908, 2602],
                exposure_bias: 0.0,
                iso: 0.0,
                linear_response_limit: 1.0,
                user_crop,
                lens_correction: None,
                highlight_preservation: 0.0,
                baseline_exposure: 0.0,
                orientation: 0,
                focal_length: 0.0,
                crop_factor: 0.0,
                exif_lens: Default::default(),
                shading_compensation: false,
                white_balance_presets: [].into(),
            }),
            ..export()
        }
    }

    #[test]
    fn defaults_are_the_schemas() {
        // 0, 0, 1, 1 and −1:−1 on a photo with no DNG's user crop.
        for image in [export(), dng(None)] {
            let defaults = Crop.defaults(&image);
            assert_eq!(frame(&defaults), [0.0, 0.0, 1.0, 1.0]);
            assert_eq!(aspect(&defaults), [-1, -1]);
        }
        assert!(!Crop.manifest().default_enabled);
    }

    /// Under Crop's `uncropped` view, the viewport's while its frame is edited, the photo
    /// is uncropped; another operation's view, and an export, crop.
    #[test]
    fn the_uncropped_view_keeps_the_photo_whole() {
        let viewing = |operation: &str| ImageContext {
            photo_mode: Some(apertrust_plugin::PhotoModeView {
                operation: operation.to_owned(),
                view: Some(UNCROPPED.to_owned()),
            }),
            ..viewport()
        };
        assert!(MANIFEST.photo_mode_views.contains(&UNCROPPED));
        let cropped = params([0.1, 0.2, 0.8, 0.9], [0, 0]);
        assert!(Crop.geometry(&cropped, &viewing("crop")).is_none());
        assert!(Crop.geometry(&cropped, &viewing("ashift")).is_some());
        assert!(Crop.geometry(&cropped, &export()).is_some());
    }

    /// darktable's `reload_defaults`: `cx` the user crop's left, `cy` its top, `cw` its
    /// right and `ch` its bottom, exactly, with −1:−1.
    #[test]
    fn defaults_take_a_dngs_user_crop() {
        let defaults = Crop.defaults(&dng(Some([0.1, 0.05, 0.9, 0.95])));
        let margins = ["cx", "cy", "cw", "ch"].map(|name| defaults.float(name));
        assert_eq!(margins, [0.05, 0.1, 0.95, 0.9]);
        assert_eq!(aspect(&defaults), [-1, -1]);
        assert_eq!(Crop.defaults(&dng(None)), Crop.schema().defaults());
    }

    #[test]
    fn the_clamps_are_commit_params() {
        let p = params([1.0, 1.0, 0.0, 0.0], [0, 0]);
        assert_eq!(frame(&p), [0.99, 0.99, 0.01, 0.01]);
    }

    #[test]
    fn an_identity_leaves_the_plan() {
        let whole = [0.0, 0.0, 1.0, 1.0];
        for ratio in [[0, 0], [-1, -1], [1, 1], [1, 0]] {
            for image in [export(), viewport()] {
                assert!(Crop.geometry(&params(whole, ratio), &image).is_none());
            }
        }
        // At 3:2, the viewport keeps the whole frame; an export aligns it.
        assert!(Crop.geometry(&params(whole, [3, 2]), &viewport()).is_none());
        let aligned = Crop.geometry(&params(whole, [3, 2]), &export()).unwrap();
        assert_eq!(aligned.extent([3908, 2602]), [3906, 2602]);
        assert!(
            Crop.geometry(&params([0.1, 0.0, 1.0, 1.0], [0, 0]), &viewport())
                .is_some()
        );
    }

    #[test]
    fn a_window_runs_no_pass() {
        let input = ImageDesc::rgba(61, 83);
        let prepared = Crop
            .prepare(&params([0.1, 0.1, 0.9, 0.9], [3, 2]), &export(), &input)
            .unwrap();
        assert!(prepared.passes.is_empty() && prepared.scratch.is_empty());
        assert_eq!(prepared.output, input);
    }

    #[test]
    fn the_input_region_is_modify_roi_in() {
        let frame = [0.213, 0.087, 0.677, 0.541];
        let geometry = CropGeometry {
            frame,
            ratio: [0, 0],
            export: false,
        };
        let full = [3908, 2602];
        for scale in [1.0f32, 0.5, 0.137] {
            let scaled = full.map(|side| (side as f32 * scale).round() as u32);
            let input = Extent {
                full,
                scaled,
                scale,
            };
            let [ow, oh] = geometry
                .extent(full)
                .map(|side| (side as f32 * scale) as u32);
            for output in [[0, 0, ow, oh], [7, 3, ow / 3, oh / 2]] {
                let region = geometry.input_region(&input, output);
                // darktable's corner: the output's plus `(float)(W · scale) · cx`,
                // truncated.
                let corner = |axis: usize, fraction: f32| {
                    (output[axis] as f32 + full[axis] as f32 * scale * fraction) as u32
                };
                assert_eq!(
                    region,
                    [
                        corner(0, frame[0]),
                        corner(1, frame[1]),
                        output[2],
                        output[3]
                    ]
                );
                assert!(region[0] + region[2] <= scaled[0] && region[1] + region[3] <= scaled[1]);
            }
        }
        // Pulled back inside the input at the edge.
        let edge = CropGeometry {
            frame: [0.99, 0.0, 1.0, 1.0],
            ratio: [0, 0],
            export: false,
        };
        let input = Extent {
            full: [300, 200],
            scaled: [300, 200],
            scale: 1.0,
        };
        assert_eq!(edge.input_region(&input, [0, 0, 4, 200]), [296, 0, 4, 200]);
    }

    #[test]
    fn forward_and_backward_are_the_corner_and_each_others_inverse() {
        let geometry = CropGeometry {
            frame: [0.05, 0.04, 0.9503, 0.94142],
            ratio: [3, 2],
            export: true,
        };
        let input = [3908, 2602];
        // The export's window, aligned: 3516 by 2344 at (196, 104).
        assert_eq!(geometry.forward(input, [196.0, 104.0]), Some([0.0, 0.0]));
        for point in [[200.5, 110.25], [3000.0, 2000.0], [196.0, 2448.0]] {
            let there = geometry.forward(input, point).unwrap();
            assert_eq!(geometry.backward(input, there), Some(point));
        }
        assert_eq!(geometry.forward(input, [10.0, 500.0]), None);
        assert_eq!(geometry.forward(input, [3800.0, 500.0]), None);
    }
}
