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

//! Synthetic test images, for checks that need no darktable render.
//!
//! The sweep covers every hue, from neutral to beyond the working gamut, at levels from
//! deep shadow to well above white, so a check sees colours a test photo may lack. The
//! step chart, the edge and the textured patches are neutral regions for operations that
//! read a neighbourhood, Tones' guide first (`docs/tools/README.md`, Test images): each
//! region at least four times the guide's EIGF σ, 32 cells of the 1,024 on the long
//! edge, across.

use crate::pfm::Image;

/// Hues across the sweep, one per degree.
pub const HUES: usize = 360;
/// Saturations down each level's band: 0 is neutral, 1 a pure hue with one channel at
/// zero, and above 1 out of the working gamut, with a negative channel.
pub const SATURATIONS: [f32; 23] = [
    0.0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8,
    0.85, 0.9, 0.95, 1.0, 1.1, 1.25,
];
/// Levels of the brightest channel, one band each, top to bottom.
pub const LEVELS: [f32; 8] = [0.001, 0.01, 0.05, 0.18, 0.5, 1.0, 2.0, 4.0];

/// The sweep in linear working RGB: hue across, saturation down within each level's
/// band. Pixel (x, y) has hue x degrees, saturation `SATURATIONS[y % 23]` and level
/// `LEVELS[y / 23]`.
pub fn sweep() -> Image {
    let mut pixels = Vec::with_capacity(HUES * SATURATIONS.len() * LEVELS.len());
    for level in LEVELS {
        for saturation in SATURATIONS {
            for hue in 0..HUES {
                let pure = pure_hue(hue as f32);
                pixels.push(pure.map(|c| level * (1.0 + saturation * (c - 1.0))));
            }
        }
    }
    Image::new(HUES, SATURATIONS.len() * LEVELS.len(), pixels)
        .expect("the sweep's size matches its pixels")
}

/// Where pixel `index` of the sweep sits, for reports.
pub fn describe(index: usize) -> String {
    let (x, y) = (index % HUES, index / HUES);
    format!(
        "hue {x}°, saturation {}, level {}",
        SATURATIONS[y % SATURATIONS.len()],
        LEVELS[y / SATURATIONS.len()]
    )
}

/// Middle grey, which the step chart and the edge sit around.
pub const GREY: f32 = 0.18;

/// The step chart's patches: ½ EV apart from −8 to +4 EV around [`GREY`], darkest first.
pub const STEPS: usize = 25;
/// Patches across and down the step chart, in rows from the top left.
pub const STEP_COLUMNS: usize = 5;
/// Each patch's side, pixels: 1/5 of the side, 205 of the guide's cells, 6.4 σ.
pub const PATCH: usize = 64;

/// Patch `patch`'s level, EV from [`GREY`].
pub fn step_ev(patch: usize) -> f32 {
    -8.0 + 0.5 * patch as f32
}

/// The step chart: [`STEPS`] flat grey patches, [`STEP_COLUMNS`] across, each [`PATCH`]
/// pixels square, patch k at `GREY · 2^step_ev(k)`. Square, so the guide's grid is 1,024
/// cells each way.
pub fn step_chart() -> Image {
    let side = STEP_COLUMNS * PATCH;
    let pixels = (0..side * side)
        .map(|i| {
            let v = GREY * step_ev(step_of(i, side)).exp2();
            [v; 3]
        })
        .collect();
    Image::new(side, side, pixels).expect("the step chart's size matches its pixels")
}

/// The patch pixel `index` of a step chart `side` pixels square lies in.
fn step_of(index: usize, side: usize) -> usize {
    let (x, y) = (index % side, index / side);
    (y / PATCH) * STEP_COLUMNS + x / PATCH
}

/// The pixels of patch `patch`'s central quarter, the middle half of its side each way,
/// where a check reads it.
pub fn step_centre(patch: usize) -> Vec<usize> {
    let side = STEP_COLUMNS * PATCH;
    let (left, top) = (
        (patch % STEP_COLUMNS) * PATCH,
        (patch / STEP_COLUMNS) * PATCH,
    );
    let middle = PATCH / 4..3 * PATCH / 4;
    middle
        .clone()
        .flat_map(|y| middle.clone().map(move |x| (top + y) * side + left + x))
        .collect()
}

/// Where pixel `index` of the step chart sits, for reports.
pub fn describe_step(index: usize) -> String {
    let side = STEP_COLUMNS * PATCH;
    let patch = step_of(index, side);
    format!("patch {patch}, {:+} EV", step_ev(patch))
}

/// The edge's size in pixels: its guide 1,024 × 512 cells.
pub const EDGE_SIZE: [usize; 2] = [320, 160];
/// The edge's dark and bright levels: 8 EV apart, 4 EV either side of [`GREY`].
pub const EDGE_LEVELS: [f32; 2] = [GREY / 16.0, GREY * 16.0];

/// The edge: a flat dark area beside a flat bright one, [`EDGE_LEVELS`], the dark one the
/// left `dark_share` of the width. At 0.4 and 0.6 the median lies on the larger area,
/// and the other is 8 EV from it, in Highlights' or Shadows' full reach.
pub fn edge(dark_share: f32) -> Image {
    let [width, height] = EDGE_SIZE;
    let pixels = (0..width * height)
        .map(|i| [EDGE_LEVELS[usize::from(!edge_is_dark(i, dark_share))]; 3])
        .collect();
    Image::new(width, height, pixels).expect("the edge's size matches its pixels")
}

/// The column the edge's bright area starts at.
pub fn edge_column(dark_share: f32) -> usize {
    (dark_share * EDGE_SIZE[0] as f32).round() as usize
}

fn edge_is_dark(index: usize, dark_share: f32) -> bool {
    index % EDGE_SIZE[0] < edge_column(dark_share)
}

/// Where pixel `index` of the edge sits, for reports.
pub fn describe_edge(index: usize, dark_share: f32) -> String {
    let [width, _] = EDGE_SIZE;
    let side = if edge_is_dark(index, dark_share) {
        "dark"
    } else {
        "bright"
    };
    format!(
        "column {} of {width}, {side}, the edge at {}",
        index % width,
        edge_column(dark_share)
    )
}

/// The textured patches' size in pixels: square, its guide 1,024 cells each way.
pub const TEXTURED_SIZE: usize = 512;
/// The textured patches' grey, holding the median.
pub const TEXTURED_GREY: f32 = 0.5;
/// Each patch's side in pixels, 5 % of the frame, 228 of the guide's cells, 7 σ.
pub const TEXTURE_PATCH: usize = 114;
/// The patches' places, their top left corners, and their levels, EV from the grey: the
/// bright one on the left, the dark one on the right, each 4.4 σ from the frame's edge.
pub const TEXTURE_PATCHES: [([usize; 2], f32); 2] = [([71, 199], 8.0), ([327, 199], -8.0)];
/// The noise's half-width in log₂ Y: uniform from −3 to +3 EV about each patch's level, a
/// spread (a standard deviation) of √3 EV, straddling where Highlights' weight is full.
pub const TEXTURE_SPREAD: f32 = 3.0;

/// The textured patches: a flat grey over 90 % of the frame, [`TEXTURED_GREY`], which
/// holds the median, and [`TEXTURE_PATCHES`], two patches of noise uniform in log₂ Y over
/// ±[`TEXTURE_SPREAD`] EV, each 5 % of it, one 8 EV above the grey and one 8 EV below,
/// the noise from a fixed seed.
pub fn textured_patches() -> Image {
    let mut noise = Noise(0x2545_f491_4f6c_dd1d);
    let pixels = (0..TEXTURED_SIZE * TEXTURED_SIZE)
        .map(|i| {
            let ev = match texture_patch(i) {
                Some(patch) => TEXTURE_PATCHES[patch].1 + TEXTURE_SPREAD * noise.signed(),
                None => 0.0,
            };
            [TEXTURED_GREY * ev.exp2(); 3]
        })
        .collect();
    Image::new(TEXTURED_SIZE, TEXTURED_SIZE, pixels)
        .expect("the textured patches' size matches their pixels")
}

/// The patch of [`TEXTURE_PATCHES`] pixel `index` lies in, if any.
pub fn texture_patch(index: usize) -> Option<usize> {
    let (x, y) = (index % TEXTURED_SIZE, index / TEXTURED_SIZE);
    TEXTURE_PATCHES.iter().position(|&([left, top], _)| {
        (left..left + TEXTURE_PATCH).contains(&x) && (top..top + TEXTURE_PATCH).contains(&y)
    })
}

/// Where pixel `index` of the textured patches sits, for reports.
pub fn describe_textured(index: usize) -> String {
    let (x, y) = (index % TEXTURED_SIZE, index / TEXTURED_SIZE);
    match texture_patch(index) {
        Some(patch) => format!(
            "({x}, {y}), the patch {:+} EV from the grey",
            TEXTURE_PATCHES[patch].1
        ),
        None => format!("({x}, {y}), the grey"),
    }
}

/// xorshift64*, the textured patches' noise: the same on every machine.
struct Noise(u64);

impl Noise {
    /// The next value, uniform in [−1, 1).
    fn signed(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40;
        bits as f32 / (1u64 << 23) as f32 - 1.0
    }
}

/// The HSV colour of this hue at full saturation and value: the brightest channel at 1,
/// the dimmest at 0.
fn pure_hue(degrees: f32) -> [f32; 3] {
    let h = degrees / 60.0;
    let channel = |n: f32| {
        let k = (n + h) % 6.0;
        1.0 - k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [channel(5.0), channel(3.0), channel(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primaries_and_secondaries() {
        assert_eq!(pure_hue(0.0), [1.0, 0.0, 0.0]);
        assert_eq!(pure_hue(60.0), [1.0, 1.0, 0.0]);
        assert_eq!(pure_hue(120.0), [0.0, 1.0, 0.0]);
        assert_eq!(pure_hue(240.0), [0.0, 0.0, 1.0]);
        assert_eq!(pure_hue(30.0), [1.0, 0.5, 0.0]);
    }

    #[test]
    fn sweep_layout() {
        let image = sweep();
        assert_eq!(image.width, HUES);
        assert_eq!(image.height, SATURATIONS.len() * LEVELS.len());
        // Neutral at saturation 0, whatever the hue.
        assert_eq!(image.pixels[123], [0.001; 3]);
        // Level 0.18, saturation 1, hue 120°: pure green.
        let index = (3 * SATURATIONS.len() + 20) * HUES + 120;
        assert_eq!(image.pixels[index], [0.0, 0.18, 0.0]);
        assert_eq!(describe(index), "hue 120°, saturation 1, level 0.18");
        // Saturation above 1 leaves the gamut.
        let last = image.pixels.len() - HUES;
        assert!(image.pixels[last][1] < 0.0);
    }

    #[test]
    fn step_chart_layout() {
        let image = step_chart();
        let side = STEP_COLUMNS * PATCH;
        assert_eq!((image.width, image.height), (side, side));
        assert_eq!(STEPS, STEP_COLUMNS * STEP_COLUMNS);
        assert_eq!(step_ev(0), -8.0);
        assert_eq!(step_ev(STEPS - 1), 4.0);
        // Each patch flat, at its level, over its central quarter.
        for patch in 0..STEPS {
            let centre = step_centre(patch);
            assert_eq!(centre.len(), PATCH * PATCH / 4);
            let level = GREY * step_ev(patch).exp2();
            assert!(centre.iter().all(|&i| image.pixels[i] == [level; 3]));
        }
        assert_eq!(describe_step(side * PATCH + PATCH), "patch 6, -5 EV");
    }

    #[test]
    fn edge_layout() {
        for (share, column) in [(0.4, 128), (0.6, 192)] {
            let image = edge(share);
            assert_eq!([image.width, image.height], EDGE_SIZE);
            assert_eq!(edge_column(share), column);
            let row = &image.pixels[EDGE_SIZE[0]..2 * EDGE_SIZE[0]];
            assert!(row[..column].iter().all(|p| *p == [EDGE_LEVELS[0]; 3]));
            assert!(row[column..].iter().all(|p| *p == [EDGE_LEVELS[1]; 3]));
        }
        assert_eq!((EDGE_LEVELS[1] / EDGE_LEVELS[0]).log2(), 8.0);
        assert_eq!(
            describe_edge(130, 0.4),
            "column 130 of 320, bright, the edge at 128"
        );
    }

    #[test]
    fn textured_patches_layout() {
        let image = textured_patches();
        let total = TEXTURED_SIZE * TEXTURED_SIZE;
        for (patch, (_, level)) in TEXTURE_PATCHES.into_iter().enumerate() {
            let evs: Vec<f32> = (0..total)
                .filter(|&i| texture_patch(i) == Some(patch))
                .map(|i| (image.pixels[i][0] / TEXTURED_GREY).log2() - level)
                .collect();
            // 5 % of the frame each.
            let share = evs.len() as f32 / total as f32;
            assert!((share - 0.05).abs() < 0.001, "{share}");
            // Uniform over ±3 EV: its mean near 0 and its spread near √3.
            let mean = evs.iter().sum::<f32>() / evs.len() as f32;
            let spread =
                (evs.iter().map(|e| (e - mean).powi(2)).sum::<f32>() / evs.len() as f32).sqrt();
            assert!(mean.abs() < 0.05, "{mean}");
            assert!((spread - 3.0f32.sqrt()).abs() < 0.02, "{spread}");
            assert!(evs.iter().all(|e| e.abs() <= TEXTURE_SPREAD + 1e-4));
        }
        // The rest is the grey, 90 % of the frame, so it holds the median.
        let grey = image
            .pixels
            .iter()
            .filter(|p| **p == [TEXTURED_GREY; 3])
            .count();
        assert_eq!(grey, total - 2 * TEXTURE_PATCH * TEXTURE_PATCH);
        assert_eq!(textured_patches().pixels, image.pixels, "the seed is fixed");
        assert_eq!(describe_textured(0), "(0, 0), the grey");
    }
}
