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

use super::*;

fn word(bytes: &[u8], index: usize) -> u32 {
    u32::from_le_bytes(bytes[4 * index..4 * index + 4].try_into().unwrap())
}

fn float(bytes: &[u8], index: usize) -> f32 {
    f32::from_bits(word(bytes, index))
}

fn prepared(settings: Settings, width: u32, height: u32, scale: f32) -> Prepared {
    prepare(
        &settings,
        &ImageDesc::rgba(width, height),
        [width, height],
        scale,
        None,
        None,
    )
    .unwrap()
}

#[test]
fn the_uniform_has_the_kernels_size() {
    let prepared = prepared(Settings::default(), 100, 60, 1.0);
    for pass in &prepared.passes {
        assert_eq!(pass.params.len(), PARAMS_SIZE, "{}", pass.entry_point);
    }
}

#[test]
fn the_windows_are_darktables_at_full_resolution_and_scale_with_the_pipe() {
    assert_eq!(radii(1.0), [6, 9]);
    // A viewport at a quarter: 1.5 and 2.25, rounded.
    assert_eq!(radii(0.25), [2, 2]);
    assert_eq!(radii(0.5), [3, 5]);
    // Never wider than at full resolution.
    assert_eq!(radii(2.0), [6, 9]);
    let uniforms = &prepared(Settings::default(), 100, 60, 0.5).passes[0].params;
    assert_eq!([word(uniforms, 2), word(uniforms, 3)], [3, 5]);
}

#[test]
fn the_rank_is_darktables_f32_product() {
    assert_eq!(rank(100 * 60), 5700);
    // 3908 × 2602 pixels, test 0026's: the product rounds in f32 as darktable's.
    assert_eq!(rank(3908 * 2602), (10_168_616.0f32 * 0.95f32) as u32);
    // Above 2^24 pixels the count itself rounds to an f32.
    let big = (1u64 << 25) + 1;
    assert_eq!(rank(big), ((1u64 << 25) as f32 * 0.95) as u32);
}

#[test]
fn eps_is_darktables_regularisation() {
    assert!((eps() - 0.025).abs() < 1e-8);
    assert_eq!(eps(), 0.025f32.sqrt() * 0.025f32.sqrt());
}

#[test]
fn only_main_holds_the_strength_and_distance() {
    let a = prepared(Settings::default(), 100, 60, 1.0);
    let b = prepared(
        Settings {
            strength: 0.9,
            distance: 0.8,
        },
        100,
        60,
        1.0,
    );
    let (main, whole) = a.passes.split_last().unwrap();
    let (main_b, whole_b) = b.passes.split_last().unwrap();
    assert_eq!(main.entry_point, "main");
    assert_eq!(main.kind, PassKind::PerPixel);
    // The whole-image passes' bytes, their key, are the same for any strength of the
    // same sign and any distance.
    for (pass, other) in whole.iter().zip(whole_b) {
        assert_eq!(pass.kind, PassKind::Reduction, "{}", pass.entry_point);
        assert_eq!(pass.params, other.params, "{}", pass.entry_point);
        assert_eq!([float(&pass.params, 16), float(&pass.params, 17)], [0.0; 2]);
    }
    assert_eq!(
        [float(&main.params, 16), float(&main.params, 17)],
        [0.2, 0.2]
    );
    assert_eq!(
        [float(&main_b.params, 16), float(&main_b.params, 17)],
        [0.9, 0.8]
    );
}

#[test]
fn a_negative_strength_dilates_before_it_erodes() {
    let order = |strength| {
        let settings = Settings {
            strength,
            distance: 0.2,
        };
        let prepared = prepared(settings, 100, 60, 1.0);
        let passes = &prepared.passes;
        let n = passes.len();
        // The transmission's four box passes come before the guided filter's two
        // and main.
        passes[n - 7..n - 3]
            .iter()
            .map(|pass| {
                (
                    pass.entry_point,
                    word(&pass.params, 7),
                    word(&pass.params, 8),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        order(0.2),
        [
            ("image_rows", 0, 1),
            ("plane_cols", 0, 0),
            ("plane_rows", 1, 0),
            ("plane_cols", 1, 0)
        ]
    );
    assert_eq!(
        order(-0.2),
        [
            ("image_rows", 1, 1),
            ("plane_cols", 1, 0),
            ("plane_rows", 0, 0),
            ("plane_cols", 0, 0)
        ]
    );
    // The dark channel is always a minimum, of the plain smallest channel.
    let first = &prepared(Settings::default(), 100, 60, 1.0).passes[1];
    assert_eq!((word(&first.params, 7), word(&first.params, 8)), (0, 0));
}

#[test]
fn the_passes_and_scratch_cover_the_image() {
    let prepared = prepared(Settings::default(), 101, 61, 1.0);
    let entry_points: Vec<_> = prepared.passes.iter().map(|p| p.entry_point).collect();
    assert_eq!(entry_points.len(), 25);
    assert_eq!(
        entry_points[..4],
        ["image_copy", "image_rows", "plane_cols", "select_begin"]
    );
    assert_eq!(
        entry_points[4..16]
            .iter()
            .filter(|&&e| e == "select_count")
            .count(),
        6
    );
    assert_eq!(
        entry_points[16..],
        [
            "ambient_sums",
            "ambient_combine",
            "image_rows",
            "plane_cols",
            "plane_rows",
            "plane_cols",
            "guide_coefficients",
            "guide_result",
            "main"
        ]
    );
    // The sums add up blocks of 4×4 pixels, one partial result per workgroup of
    // 64×64 pixels: two across, one down.
    let sums = &prepared.passes[16];
    assert_eq!(sums.size, Some([26, 16]));
    assert_eq!([word(&sums.params, 5), word(&sums.params, 6)], [2, 2]);
    let bytes: Vec<u64> = prepared.scratch.iter().map(|s| s.bytes).collect();
    let pixels = 101 * 61;
    assert_eq!(
        bytes,
        [
            pixels * 4,
            pixels * 4,
            pixels * 16,
            8192,
            64,
            32,
            pixels * 16
        ]
    );
    // Decision 15's estimate: 40 bytes a pixel, the bins, state and partial results
    // aside.
    let per_pixel: u64 = bytes.iter().filter(|&&b| b % pixels == 0).sum();
    assert_eq!(per_pixel, 40 * pixels);
    assert_eq!(prepared.output, ImageDesc::rgba(101, 61));
}

#[test]
fn its_whole_image_passes_are_one_run() {
    // Decision 15: the first pass alone of the whole-image passes reads the input,
    // and every later one only scratch, so an export's first round of tiles runs the
    // first in each tile and the rest once; `main` reads the input in the last round.
    let prepared = prepared(Settings::default(), 101, 61, 1.0);
    let reads_input = |pass: &Pass| {
        pass.bindings
            .iter()
            .any(|binding| binding.resource == Resource::Input)
    };
    let readers: Vec<&str> = prepared
        .passes
        .iter()
        .filter(|pass| reads_input(pass))
        .map(|pass| pass.entry_point)
        .collect();
    assert_eq!(readers, ["image_copy", "main"]);
    let (main, whole) = prepared.passes.split_last().unwrap();
    assert_eq!(main.kind, PassKind::PerPixel);
    assert!(whole.iter().all(|pass| pass.kind == PassKind::Reduction));
}

#[test]
fn a_tile_writes_its_own_pixels_and_the_rest_covers_the_whole_image() {
    // In a tile of an export, `image_copy` and `main` run over the tile, which the
    // pass header places in the whole image; every other pass, the uniforms' image
    // and the scratch are the whole image's.
    let tile = ImageDesc::rgba(64, 48);
    let prepared = prepare(&Settings::default(), &tile, [300, 200], 1.0, None, None).unwrap();
    assert_eq!(prepared.output, tile);
    let (first, rest) = prepared.passes.split_first().unwrap();
    let (main, rest) = rest.split_last().unwrap();
    assert_eq!((first.entry_point, first.size), ("image_copy", None));
    assert_eq!((main.entry_point, main.size), ("main", None));
    for pass in prepared.passes.iter() {
        assert_eq!(
            [word(&pass.params, 0), word(&pass.params, 1)],
            [300, 200],
            "{}",
            pass.entry_point
        );
    }
    for pass in rest {
        let size = pass.size.unwrap_or_else(|| panic!("{}", pass.entry_point));
        match pass.entry_point {
            "select_count" | "ambient_sums" => assert_eq!(size, [75, 50]),
            "select_begin" | "select_scan" | "ambient_combine" => assert_eq!(size, [16, 16]),
            _ => assert_eq!(size, [300, 200], "{}", pass.entry_point),
        }
    }
    assert_eq!(word(&first.params, 4), rank(300 * 200));
    let pixels = 300 * 200;
    let bytes: Vec<u64> = prepared.scratch.iter().map(|s| s.bytes).collect();
    assert_eq!(bytes[..3], [pixels * 4, pixels * 4, pixels * 16]);
    assert_eq!(bytes[6], pixels * 16);
}

#[test]
fn before_a_window_every_pass_covers_it_from_its_corner() {
    // Before a geometry that keeps the 120×90 window at (40, 30) of a 300×200 image
    // (decision 16): the uniforms' image, the whole-image passes and the scratch are the
    // window's, and every pass places its pixels from the window's corner, words 13 and
    // 14, which are 0 without a window.
    let tile = ImageDesc::rgba(64, 48);
    let window = Some([40, 30, 120, 90]);
    let prepared = prepare(&Settings::default(), &tile, [300, 200], 1.0, None, window).unwrap();
    for pass in &prepared.passes {
        let corner = [13, 14].map(|i| word(&pass.params, i));
        assert_eq!(
            [word(&pass.params, 0), word(&pass.params, 1)],
            [120, 90],
            "{}",
            pass.entry_point
        );
        assert_eq!(corner, [40, 30], "{}", pass.entry_point);
        if pass.entry_point == "guide_result" {
            assert_eq!(pass.size, Some([120, 90]));
        }
    }
    assert_eq!(word(&prepared.passes[0].params, 4), rank(120 * 90));
    let bytes: Vec<u64> = prepared.scratch.iter().map(|s| s.bytes).collect();
    assert_eq!(bytes[..3], [120 * 90 * 4, 120 * 90 * 4, 120 * 90 * 16]);
    assert_eq!(bytes[6], 120 * 90 * 16);
    // Without one, the same passes over the whole image with those words 0.
    let whole = prepare(&Settings::default(), &tile, [300, 200], 1.0, None, None).unwrap();
    for pass in &whole.passes {
        assert_eq!([13, 14].map(|i| word(&pass.params, i)), [0, 0]);
    }
}

#[test]
fn in_the_viewport_it_estimates_from_the_full_resolution() {
    // Decision 15: a viewport of 100×60 from a full resolution of 400×240. No copy:
    // the whole-image passes bind the full-resolution image in the image's place and
    // run over it with darktable's windows; `plane_downscale` brings plane A to the
    // viewport's size, and `main` reads it there at the viewport's size.
    let settings = Settings {
        strength: 0.9,
        distance: 0.8,
    };
    let viewport = ImageDesc::rgba(100, 60);
    let prepared = prepare(
        &settings,
        &viewport,
        [100, 60],
        0.25,
        Some([400, 240]),
        None,
    )
    .unwrap();
    let bound = |pass: &Pass, binding: u32| {
        pass.bindings
            .iter()
            .find(|b| b.binding == binding)
            .map(|b| b.resource)
    };
    let names: Vec<&str> = prepared.passes.iter().map(|p| p.entry_point).collect();
    assert_eq!(names.len(), 25);
    assert!(!names.contains(&"image_copy"));
    let first = &prepared.passes[0];
    assert_eq!(
        (first.entry_point, first.size),
        ("image_rows", Some([400, 240]))
    );
    assert_eq!(bound(first, 16), Some(Resource::FullResolution));
    let words: Vec<u32> = (0..5).map(|i| word(&first.params, i)).collect();
    assert_eq!(words, [400, 240, 6, 9, rank(400 * 240)]);
    let (main, whole) = prepared.passes.split_last().unwrap();
    let downscale = whole.last().unwrap();
    assert_eq!(
        (downscale.entry_point, downscale.size),
        ("plane_downscale", Some([100, 60]))
    );
    assert_eq!(bound(downscale, 10), Some(Resource::Scratch(0)));
    assert_eq!(bound(downscale, 17), Some(Resource::Scratch(6)));
    assert_eq!((main.entry_point, main.size), ("main", None));
    assert_eq!([word(&main.params, 0), word(&main.params, 1)], [100, 60]);
    assert_eq!(bound(main, 0), Some(Resource::Input));
    assert_eq!(bound(main, 10), Some(Resource::Scratch(6)));
    // Only `main` reads the viewport's input; every image the estimate reads is the
    // full resolution's.
    for pass in whole {
        assert_ne!(
            bound(pass, 0),
            Some(Resource::Input),
            "{}",
            pass.entry_point
        );
        if let Some(image) = bound(pass, 16) {
            assert_eq!(image, Resource::FullResolution, "{}", pass.entry_point);
        }
    }
    let full = 400 * 240;
    let bytes: Vec<u64> = prepared.scratch.iter().map(|s| s.bytes).collect();
    assert_eq!(bytes.len(), 7);
    assert_eq!(bytes[..3], [full * 4, full * 4, full * 16]);
    assert_eq!(bytes[6], 100 * 60 * 4);
}

#[test]
fn a_region_lays_its_plane_out_as_the_whole_image() {
    // The zoomed view's detail between Fit and 100% (decision 99): a region of 30×20
    // of the whole 100×60 takes the whole image's passes, uniforms and scratch, so its
    // plane is the fitted viewport's at that scale and `main` reads it at the region's
    // place, the pass header's origin.
    let settings = Settings {
        strength: 0.9,
        distance: 0.8,
    };
    let full = Some([400, 240]);
    let whole = prepare(
        &settings,
        &ImageDesc::rgba(100, 60),
        [100, 60],
        0.25,
        full,
        None,
    )
    .unwrap();
    let region = prepare(
        &settings,
        &ImageDesc::rgba(30, 20),
        [100, 60],
        0.25,
        full,
        None,
    )
    .unwrap();
    assert_eq!(region.passes, whole.passes);
    assert_eq!(region.scratch, whole.scratch);
    assert_eq!(region.output, ImageDesc::rgba(30, 20));
}

#[test]
fn mosaics_are_not_ported() {
    let mosaic = ImageDesc::new(100, 60, Format::Mosaic);
    assert!(prepare(&Settings::default(), &mosaic, [100, 60], 1.0, None, None).is_err());
}
