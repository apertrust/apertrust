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

//! The viewport's downscale on a GPU adapter, hardware or software, run alone, against
//! its box filter restated on the CPU: each output pixel the mean of its footprint,
//! where a workgroup's footprints are wider than its chunk of workgroup memory and
//! several rows deep, as at a quarter of a 61 MP raw's fitted scale (#1822), and where a
//! pass writes a region of the output from a part of the source alone, as a tile's.

mod common;

use apertrust_engine::compute::{GpuImage, ImageKernel};
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::DOWNSCALE;
use apertrust_plugin::PassHeader;

/// Output pixel `o`'s mean: source pixels o × source / output up to (o + 1) × source /
/// output, added row by row.
fn mean(pixels: &[[f32; 4]], source: [u32; 2], output: [u32; 2], o: [u32; 2]) -> [f32; 4] {
    let span = |axis: usize| {
        o[axis] * source[axis] / output[axis]..(o[axis] + 1) * source[axis] / output[axis]
    };
    let (mut sum, mut n) = ([0.0f32; 4], 0.0f32);
    for y in span(1) {
        for x in span(0) {
            let pixel = pixels[(y * source[0] + x) as usize];
            for c in 0..4 {
                sum[c] += pixel[c];
            }
            n += 1.0;
        }
    }
    sum.map(|s| s / n)
}

/// The downscale of a `source`-sized image to `output`, its pass writing `region` of the
/// output, [x, y, width, height], from the part of the source that region's footprints
/// cover, then checked against [`mean`] there.
fn check(
    gpu: &GpuContext,
    kernel: &ImageKernel,
    source: [u32; 2],
    output: [u32; 2],
    region: [u32; 4],
) {
    let pixels = common::detailed(source[0], source[1]);
    let [x, y, width, height] = region;
    let corner = [x * source[0] / output[0], y * source[1] / output[1]];
    let end = [
        (x + width) * source[0] / output[0],
        (y + height) * source[1] / output[1],
    ];
    let part: Vec<[f32; 4]> = (corner[1]..end[1])
        .flat_map(|sy| (corner[0]..end[0]).map(move |sx| (sx, sy)))
        .map(|(sx, sy)| pixels[(sy * source[0] + sx) as usize])
        .collect();
    let part_width = end[0] - corner[0];
    let input = GpuImage::upload(gpu, part_width, end[1] - corner[1], &part).unwrap();
    let out = GpuImage::new(gpu, output[0], output[1]);
    // `DownscaleParams`: the whole source and output, then where the input lies in the
    // source and its rows' length.
    let words = [
        source[0], source[1], output[0], output[1], corner[0], corner[1], part_width, 0,
    ];
    let params: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let header = PassHeader {
        width,
        height,
        origin: [x, y],
        ..PassHeader::whole(output[0], output[1])
    };
    kernel.dispatch_with(gpu, &header, &input, &out, &params, &[], None);
    let frame = out.download(gpu).unwrap();
    for oy in y..y + height {
        for ox in x..x + width {
            let gpu = frame[(oy * output[0] + ox) as usize];
            let cpu = mean(&pixels, source, output, [ox, oy]);
            // The same sums in the same order; the division a few units in the last
            // place apart on some GPUs.
            for c in 0..4 {
                let tolerance = 1e-6 * gpu[c].abs().max(cpu[c].abs()).max(1.0);
                assert!(
                    (gpu[c] - cpu[c]).abs() <= tolerance,
                    "{source:?} to {output:?}, pixel ({ox}, {oy}): {gpu:?} on the GPU, {cpu:?} on the CPU"
                );
            }
        }
    }
}

#[test]
fn each_output_pixel_is_its_footprint_s_mean() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    let kernel =
        pollster::block_on(ImageKernel::new(&gpu, DOWNSCALE.name, DOWNSCALE.wgsl)).unwrap();
    // Footprints of 1 by 1, about 4 by 4 as at the fitted scale, about 16 by 16 as at a
    // quarter of it, a workgroup's 16 of them 256 pixels wide, and 75 by 61, uneven
    // ones, some a pixel wider or taller than the rest; outputs that end inside a
    // workgroup.
    let sizes = [
        ([150, 101], [150, 101]),
        ([601, 397], [150, 99]),
        ([1203, 805], [75, 50]),
        ([1203, 805], [16, 13]),
        ([1001, 701], [93, 67]),
    ];
    for (source, output) in sizes {
        check(&gpu, &kernel, source, output, [0, 0, output[0], output[1]]);
    }
    // A region of the output, from the part of the source its footprints cover, its
    // workgroups starting at the region's corner.
    check(&gpu, &kernel, [1203, 805], [75, 50], [7, 19, 41, 22]);
    check(&gpu, &kernel, [1001, 701], [93, 67], [30, 3, 17, 60]);
}
