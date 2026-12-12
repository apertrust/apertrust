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

//! The tone equalizer's `mask_at` in a viewport pipeline (decision 139), on every adapter,
//! CI's software GPUs among them: a point against darktable's 3 × 3 read of the mask on
//! the CPU, an area's least, mean and greatest zone against a count of it, with each
//! ported filter, at the edges, across workgroups and off the image.

use apertrust_operations::toneequal::{self, Filter, MASK_AT, Settings, ToneEqual, filters};
use apertrust_plugin::{
    ImageContext, ImageDesc, Operation, PlaceStats, ReadoutPlace, ReadoutValue,
};

use super::{Asked, counts};
use crate::compute::GpuImage;
use crate::gpu::GpuContext;
use crate::pipeline::{Instance, Limits, Pipe, Pipeline, plan};
use crate::testing::gpu;

/// The image: odd sides, three workgroups of the readout's 64 pixels across and two down.
const SIZE: [u32; 2] = [150, 97];

/// A gradient with a bright disc, so the filters' masks differ from the per-pixel one.
fn scene() -> Vec<[f32; 3]> {
    let [width, height] = SIZE.map(|side| side as usize);
    (0..width * height)
        .map(|i| {
            let (u, v) = (
                (i % width) as f32 / width as f32,
                (i / width) as f32 / height as f32,
            );
            let mut level = 0.002 + 0.3 * u * u + 0.05 * v;
            if (u - 0.65).powi(2) + (v - 0.4).powi(2) < 0.03 {
                level += 2.5;
            }
            [level, 0.8 * level, 0.6 * level]
        })
        .collect()
}

/// The settings: no filter, EIGF, averaged EIGF, and EIGF iterating, which reads the mask
/// its whole-image passes keep at the image's size.
fn modes() -> [Settings; 4] {
    let with = |details, iterations| Settings {
        details,
        iterations,
        blending: 12.0,
        exposure_boost: 0.5,
        ..Settings::defaults()
    };
    [
        with(Filter::None, 1),
        with(Filter::Eigf, 1),
        with(Filter::AveragedEigf, 1),
        with(Filter::Eigf, 2),
    ]
}

/// The pipeline of the tone equalizer alone over the scene, the fitted viewport at the
/// image's size, rendered.
fn rendered(gpu: &GpuContext, settings: &Settings, pixels: &[[f32; 3]]) -> Pipeline {
    let [width, height] = SIZE;
    let instances = [Instance {
        operation: &ToneEqual,
        params: toneequal::values(settings),
    }];
    let pipe = Pipe::Viewport { width, height };
    let image = ImageContext::full(width, height);
    let input = ImageDesc::rgba(width, height);
    let plan = plan(&instances, &image, input, pipe, &Limits::of(gpu)).expect("a plan");
    let rgba: Vec<[f32; 4]> = pixels.iter().map(|&[r, g, b]| [r, g, b, 1.0]).collect();
    let input = GpuImage::upload(gpu, width, height, &rgba).expect("it uploads");
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
    pipeline.render(gpu).expect("it renders");
    pipeline
}

/// `mask_at` at `places`, by a sample-only render, decoded.
fn read(
    gpu: &GpuContext,
    pipeline: &mut Pipeline,
    places: &[ReadoutPlace],
) -> Vec<Option<PlaceStats>> {
    let op = (pipeline.plan().operations.iter())
        .position(|op| op.id == "toneequal")
        .expect("planned");
    let asked = Asked {
        places,
        ..Asked::whole("toneequal", MASK_AT)
    };
    pipeline.ask_readouts(gpu, &[asked]);
    assert!(pipeline.sample(gpu, op, true, |_, _, _| {}), "sampled");
    let [(readout, words)] = &counts(gpu, pipeline)[..] else {
        panic!("one readout counted");
    };
    assert_eq!(*readout, MASK_AT);
    match ToneEqual.readout(MASK_AT, words) {
        Some(ReadoutValue::Places(stats)) => stats,
        other => panic!("decoded as {other:?}"),
    }
}

/// What `mask_at` gives at `place` of `mask`, the CPU's: a point darktable's read and its
/// `log2`, as its cursor takes it; an area the least, mean and greatest of its pixels'
/// zones within the image.
fn expected(mask: &[f32], place: ReadoutPlace) -> Option<PlaceStats> {
    let [width, height] = SIZE.map(|side| side as usize);
    match place {
        ReadoutPlace::Point([x, y]) => {
            let read = filters::get_luminance_from_buffer(mask, width, height, x as _, y as _);
            read.map(|read| {
                let zone = read.log2();
                PlaceStats {
                    mean: zone,
                    min: zone,
                    max: zone,
                }
            })
        }
        ReadoutPlace::Area([left, top, right, bottom]) => {
            let zones: Vec<f32> = (top as usize..(bottom as usize).min(height))
                .flat_map(|y| (left as usize..(right as usize).min(width)).map(move |x| (x, y)))
                .map(|(x, y)| mask[y * width + x].log2())
                .collect();
            let sum: f64 = zones.iter().copied().map(f64::from).sum();
            (!zones.is_empty()).then(|| PlaceStats {
                mean: (sum / zones.len() as f64) as f32,
                min: zones.iter().copied().fold(f32::INFINITY, f32::min),
                max: zones.iter().copied().fold(f32::NEG_INFINITY, f32::max),
            })
        }
        ReadoutPlace::Missed => None,
    }
}

/// The GPU's mask and the CPU's differ by f32 rounding, which EIGF's recursion carries
/// along its lines: 2e-5 relative at most (`crates/golden/tests/toneequal.rs`), 3e-5 EV.
const TOLERANCE: f32 = 1e-4;

/// Each mode's readings at a table of pairs of places, the pointer's and the fixed one,
/// against the CPU's: inside, at each edge and corner, across workgroups, past the edges,
/// off the image and missed.
#[test]
fn mask_at_reads_darktables_point_and_an_area_s_zones() {
    let gpu = gpu();
    let [w, h] = SIZE;
    use ReadoutPlace::{Area, Missed, Point};
    let pairs = [
        [Point([75, 48]), Area([20, 10, 90, 70])],
        [Point([0, 0]), Area([0, 0, w, h])],
        [Point([w - 1, h - 1]), Area([w - 5, h - 3, w, h])],
        [Point([1, h / 2]), Point([w - 2, 0])],
        [Area([63, 63, 65, 65]), Point([w - 1, 1])],
        [Area([0, 40, 1, 41]), Area([w - 3, 40, w + 10, 50])],
        [Point([w, 5]), Point([3, h])],
        [Missed, Area([w, 0, w + 4, 4])],
    ];
    let pixels = scene();
    for settings in modes() {
        let [width, height] = SIZE.map(|side| side as usize);
        let mask = filters::compute_luminance_mask(&pixels, width, height, SIZE, &settings);
        let mut pipeline = rendered(&gpu, &settings, &pixels);
        for places in pairs {
            let read = read(&gpu, &mut pipeline, &places);
            assert_eq!(read.len(), places.len());
            for (place, read) in places.into_iter().zip(read) {
                let what = format!("{:?}, {place:?}", settings.details);
                let expected = expected(&mask, place);
                assert_eq!(read.is_some(), expected.is_some(), "{what}: {read:?}");
                let (Some(read), Some(expected)) = (read, expected) else {
                    continue;
                };
                for (read, expected) in [
                    (read.mean, expected.mean),
                    (read.min, expected.min),
                    (read.max, expected.max),
                ] {
                    assert!(
                        (read - expected).abs() <= TOLERANCE,
                        "{what}: {read} EV, the CPU's {expected}"
                    );
                }
            }
        }
    }
}
