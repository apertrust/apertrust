// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2017-2025  darktable developers (ported from src/iop/hazeremoval.c)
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

//! Haze removal: the `hazeremoval` kernel's passes and their uniforms, from darktable's
//! `process()`, which computes its windows and constants itself (the module has no
//! `commit_params`). See `docs/ports/hazeremoval.md`.

use apertrust_plugin::{
    Binding, Format, ImageDesc, NotPorted, Pass, PassKind, Prepared, Resource, Scratch,
};

/// darktable's `w1` at full resolution, `2 + ceil(4 × wscale)` with `wscale` 1: the
/// radius of the dark channel's and the transmission's boxes.
pub const DARK_RADIUS: u32 = 6;
/// darktable's `w2` at full resolution, `3 + ceil(6 × wscale)`: the guided filter's.
pub const GUIDE_RADIUS: u32 = 9;

/// darktable's quantiles: the haziest pixels are the dark channel's top 5%, and A0 the
/// mean of the brightest 5% of those.
const QUANTILE: f32 = 0.95;

/// The pixels a side each invocation of the counts and the ambient sums adds up, as the
/// kernel's `BLOCK`, and the kernel's workgroups a side: the counts, with 8 KB of bins
/// each workgroup clears and adds up, run fewer, larger workgroups.
const BLOCK: u32 = 4;
const WORKGROUP: u32 = 16;
/// The selections' bins, as `apertrust-color`'s `select.slang`'s `SELECT_BINS`, and the
/// words of the kernel's `state`.
const BINS: u64 = 2048;
const STATE_WORDS: u64 = 16;

/// Bytes of the kernel's `HazeParams`: twenty 32-bit words.
pub const PARAMS_SIZE: usize = 80;

/// darktable `dt_iop_hazeremoval_params_t` version 3, the fields a new instance uses.
/// `compatibility_mode` (off) and `adaptive` (on) are what darktable gives a new
/// instance and are not settings here (`docs/ports/hazeremoval.md`, Parameters).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How much haze to remove, −1 to 1; negative adds haze.
    pub strength: f32,
    /// How far into the scene to remove it, 0 to 1.
    pub distance: f32,
}

impl Default for Settings {
    /// darktable's defaults, its introspection's `$DEFAULT`s.
    fn default() -> Self {
        Self {
            strength: 0.2,
            distance: 0.2,
        }
    }
}

/// darktable's `w1` and `w2` at a pipe's `scale`. darktable's adaptive windows,
/// `2 + ceil(4 × scale)` and `3 + ceil(6 × scale)`, follow its preview pipe; Apertrust's
/// are the full-resolution radii times the scale, rounded to the nearest integer, as
/// every pipe shows the export at its own scale (decision 15). At scale 1 they are
/// darktable's.
pub fn radii(scale: f32) -> [u32; 2] {
    let scaled = |radius: u32| ((radius as f32 * scale.clamp(0.0, 1.0)).round() as u32).min(radius);
    [scaled(DARK_RADIUS), scaled(GUIDE_RADIUS)]
}

/// darktable's `p = (size_t)(size * dark_channel_quantil)`: the rank, from 0, of the
/// dark channel's critical haze level among `pixels`, the product in f32.
pub fn rank(pixels: u64) -> u32 {
    (pixels as f32 * QUANTILE) as u32
}

/// darktable's `eps`: `sqrtf(0.025f)`, squared by the guided filter.
pub fn eps() -> f32 {
    let sqrt_eps = 0.025f32.sqrt();
    sqrt_eps * sqrt_eps
}

/// The kernel's `HazeParams` for one pass. The whole-image passes leave the strength
/// and distance zero, so their bytes depend on the strength's sign alone.
#[derive(Debug, Clone, Copy, Default)]
struct Uniforms {
    width: u32,
    height: u32,
    dark_radius: u32,
    guide_radius: u32,
    rank: u32,
    partials_across: u32,
    partials: u32,
    maximum: u32,
    normalise: u32,
    selection: u32,
    digit: u32,
    eps: f32,
    max_depth: f32,
    /// The corner of the window the whole-image passes cover in the stage, 0 for the
    /// whole image (decision 16).
    window: [u32; 2],
    strength: f32,
    distance: f32,
}

impl Uniforms {
    fn bytes(&self) -> Vec<u8> {
        let words = [
            self.width,
            self.height,
            self.dark_radius,
            self.guide_radius,
            self.rank,
            self.partials_across,
            self.partials,
            self.maximum,
            self.normalise,
            self.selection,
            self.digit,
            self.eps.to_bits(),
            self.max_depth.to_bits(),
            self.window[0],
            self.window[1],
            0,
            self.strength.to_bits(),
            self.distance.to_bits(),
            0,
            0,
        ];
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        debug_assert_eq!(bytes.len(), PARAMS_SIZE);
        bytes
    }
}

/// The scratch buffers, by the kernel's bindings from 10: two planes of one float a
/// pixel, the guided filter's coefficients, the selections' bins and state, the ambient
/// sums' partial results, and the image, the input's RGB and smallest channel, which
/// every whole-image pass but the first reads in place of the input (decision 15).
const PLANE_A: (u32, Resource) = (10, Resource::Scratch(0));
const PLANE_B: (u32, Resource) = (11, Resource::Scratch(1));
const COEFFICIENTS: (u32, Resource) = (12, Resource::Scratch(2));
const SELECTION_BINS: (u32, Resource) = (13, Resource::Scratch(3));
const STATE: (u32, Resource) = (14, Resource::Scratch(4));
const PARTIALS: (u32, Resource) = (15, Resource::Scratch(5));
const IMAGE: (u32, Resource) = (16, Resource::Scratch(6));
/// In the viewport (decision 15): the full-resolution image its downscale read, bound in
/// the image's place, which no pass copies; and the filtered transmission's input
/// downscaled to the whole image at the pipe's scale, which `main` reads in plane A's
/// place, the sixth scratch buffer there, as no image is held.
const FULL_RESOLUTION: (u32, Resource) = (16, Resource::FullResolution);
const VIEWPORT_PLANE: (u32, Resource) = (17, Resource::Scratch(6));
const VIEWPORT_PLANE_FOR_MAIN: (u32, Resource) = (10, Resource::Scratch(6));
const INPUT: (u32, Resource) = (0, Resource::Input);
const OUTPUT: (u32, Resource) = (1, Resource::Output);
const UNIFORMS: (u32, Resource) = (2, Resource::Uniforms);

/// One workgroup's invocations, for the passes that combine.
const ONE_WORKGROUP: Option<[u32; 2]> = Some([WORKGROUP, WORKGROUP]);

/// The passes for `input`, part of an image `whole` pixels at the pipe's `scale` (all of
/// it but in a tile of an export): the whole-image passes that estimate A0, the depth
/// and the filtered transmission (decision 15), then `main`, the only one whose
/// uniforms hold the strength and distance.
///
/// Before a geometry that keeps part of the image, `window`, x, y, width and height of
/// the part the whole output needs, the passes cover that part in place of the image,
/// their scratch laid out as it and each pixel placed at its corner, as darktable
/// estimates over its `roi_in` (decision 16). Never given with `full_resolution`, which
/// the viewport offers only without geometry.
///
/// The whole-image passes are one run (decision 15): the first, `image_copy`, the only
/// one that reads the input, writes it into scratch laid out as the whole image, so a
/// tile of an export's first round writes only its own pixels there; every later one
/// reads only scratch and covers the whole image. The scratch takes 40 bytes a pixel of
/// the whole image: the two planes, the coefficients and the image.
///
/// In the viewport, `full_resolution`, the size of the image the viewport's downscale
/// read, which the whole-image passes then bind as [`Resource::FullResolution`] in the
/// image's place, with no `image_copy` (decision 15): they estimate A0, the depth and
/// the filtered transmission from it, with darktable's windows at full resolution, as
/// an export does; `plane_downscale` downscales the transmission's input to the whole
/// image at the pipe's scale, `whole`, by the viewport's own box filter; and `main` runs
/// at that scale on `input`, reading that at its place in it and the statistics as they
/// are. The fitted viewport's input is the whole image at its scale; the zoomed view's
/// detail between Fit and 100% is a region of it (decision 99). The scratch then takes
/// 24 bytes a pixel of the full resolution, and 4 of the whole image at the pipe's
/// scale.
#[expect(
    clippy::too_many_lines,
    reason = "darktable's set-up for haze removal, pass by pass in its order"
)]
pub fn prepare(
    settings: &Settings,
    input: &ImageDesc,
    whole: [u32; 2],
    scale: f32,
    full_resolution: Option<[u32; 2]>,
    window: Option<[u32; 4]>,
) -> Result<Prepared, NotPorted> {
    if input.format != Format::Rgba {
        return Err(NotPorted {
            operation: "hazeremoval",
            what: "images other than RGBA",
        });
    }
    debug_assert!(
        window.is_none() || full_resolution.is_none(),
        "a window with the full resolution"
    );
    // The whole image at the pipe's scale, or the window of it, at its corner.
    let (corner, whole) = match window {
        Some([x, y, width, height]) => ([x, y], [width, height]),
        None => ([0, 0], whole),
    };
    // The image the whole-image passes estimate from: the full resolution, at scale 1,
    // or the whole image at the pipe's scale.
    let (estimated, estimate_scale) = match full_resolution {
        Some(full) => (full, 1.0),
        None => (whole, scale),
    };
    let [width, height] = estimated;
    let pixels = u64::from(width) * u64::from(height);
    // Every whole-image pass after the first runs over the whole image.
    let everywhere = Some(estimated);
    let [dark_radius, guide_radius] = radii(estimate_scale);
    let blocks = [width.div_ceil(BLOCK), height.div_ceil(BLOCK)];
    let partials_across = blocks[0].div_ceil(WORKGROUP);
    let partials = partials_across * blocks[1].div_ceil(WORKGROUP);
    let base = Uniforms {
        width,
        height,
        dark_radius,
        guide_radius,
        rank: rank(pixels),
        partials_across,
        partials,
        eps: eps(),
        max_depth: f32::MAX.ln() / 2.0,
        window: corner,
        ..Uniforms::default()
    };

    let pass = |entry_point, kind, uniforms: Uniforms, size, bindings: &[(u32, Resource)]| Pass {
        entry_point,
        kind,
        params: uniforms.bytes(),
        tables: Vec::new(),
        bindings: [UNIFORMS]
            .iter()
            .chain(bindings)
            .map(|&(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size,
        strips: None,
        bands: false,
        frozen_in_drag: false,
    };
    let whole_image = |entry_point, uniforms, size, bindings: &[(u32, Resource)]| {
        pass(entry_point, PassKind::Reduction, uniforms, size, bindings)
    };
    // What the whole-image passes read of the image: the copy, or the full-resolution
    // image itself.
    let image = if full_resolution.is_some() {
        FULL_RESOLUTION
    } else {
        IMAGE
    };
    let box_pass = |entry_point, maximum: bool, normalise: bool| {
        let uniforms = Uniforms {
            maximum: u32::from(maximum),
            normalise: u32::from(normalise),
            ..base
        };
        match entry_point {
            "image_rows" => {
                whole_image(entry_point, uniforms, everywhere, &[image, PLANE_A, STATE])
            }
            _ => whole_image(entry_point, uniforms, everywhere, &[PLANE_A, PLANE_B]),
        }
    };

    let mut passes = Vec::new();
    if full_resolution.is_none() {
        // The input, at its place in the whole image.
        passes.push(whole_image("image_copy", base, None, &[INPUT, IMAGE]));
    }
    passes.extend([
        // The dark channel, into plane B.
        box_pass("image_rows", false, false),
        box_pass("plane_cols", false, false),
        whole_image(
            "select_begin",
            base,
            ONE_WORKGROUP,
            &[SELECTION_BINS, STATE],
        ),
    ]);
    // darktable's two quick selects: the critical haze level, then the brightness among
    // the pixels at or above it.
    for selection in 0..2 {
        for digit in 0..3 {
            let uniforms = Uniforms {
                selection,
                digit,
                ..base
            };
            passes.push(whole_image(
                "select_count",
                uniforms,
                Some(blocks),
                &[image, PLANE_B, SELECTION_BINS, STATE],
            ));
            passes.push(whole_image(
                "select_scan",
                uniforms,
                ONE_WORKGROUP,
                &[SELECTION_BINS, STATE],
            ));
        }
    }
    // A0 and the depth.
    passes.push(whole_image(
        "ambient_sums",
        base,
        Some(blocks),
        &[image, PLANE_B, STATE, PARTIALS],
    ));
    passes.push(whole_image(
        "ambient_combine",
        base,
        ONE_WORKGROUP,
        &[STATE, PARTIALS],
    ));
    // The transmission's smallest channel over A0, eroded then dilated: darktable's box
    // maximum of 1 − strength × m, then its box minimum. A negative strength turns the
    // map around, and with it the order.
    let erode_first = settings.strength >= 0.0;
    passes.push(box_pass("image_rows", !erode_first, true));
    passes.push(box_pass("plane_cols", !erode_first, false));
    passes.push(box_pass("plane_rows", erode_first, false));
    passes.push(box_pass("plane_cols", erode_first, false));
    // The guided filter, into plane A: a workgroup per 16×16 tile.
    passes.push(whole_image(
        "guide_coefficients",
        base,
        everywhere,
        &[image, PLANE_B, COEFFICIENTS],
    ));
    passes.push(whole_image(
        "guide_result",
        base,
        everywhere,
        &[image, PLANE_A, COEFFICIENTS],
    ));
    // In the viewport, the transmission's input downscaled from the full resolution to
    // the whole image at the pipe's scale, which `main` reads at its place in it, as it
    // reads plane A at its scale otherwise.
    let transmission = match full_resolution {
        Some(_) => {
            passes.push(whole_image(
                "plane_downscale",
                base,
                Some(whole),
                &[PLANE_A, VIEWPORT_PLANE],
            ));
            VIEWPORT_PLANE_FOR_MAIN
        }
        None => PLANE_A,
    };
    let [main_width, main_height] = whole;
    // The haze-free image.
    let dehaze = Uniforms {
        width: main_width,
        height: main_height,
        strength: settings.strength,
        distance: settings.distance,
        ..base
    };
    passes.push(pass(
        "main",
        PassKind::PerPixel,
        dehaze,
        None,
        &[INPUT, OUTPUT, transmission, STATE],
    ));

    let plane = |bytes: u64| Scratch {
        bytes: pixels * bytes,
    };
    let mut scratch = vec![
        plane(4),
        plane(4),
        plane(16),
        Scratch { bytes: BINS * 4 },
        Scratch {
            bytes: STATE_WORDS * 4,
        },
        Scratch {
            bytes: u64::from(partials) * 16,
        },
    ];
    scratch.push(match full_resolution {
        // The plane at the pipe's scale, its image the full-resolution one the plan holds.
        Some(_) => Scratch {
            bytes: u64::from(whole[0]) * u64::from(whole[1]) * 4,
        },
        None => plane(16),
    });
    Ok(Prepared {
        output: *input,
        passes,
        scratch,
        readouts: Vec::new(),
        notes: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
