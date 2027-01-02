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

//! What the colour crate's GPU tests share: a seeded random source and a test kernel's
//! entry point run over many arguments, a pixel each.

use apertrust_engine::compute::{GpuImage, ImageKernel};
use apertrust_engine::gpu::GpuContext;

/// The invocations of one dispatch, a row of 1024 each, 16 MiB of arguments.
const WIDTH: usize = 1024;
const CHUNK: usize = WIDTH * 1024;

/// A seeded xorshift, so every run takes the same arguments.
pub struct Random(pub u64);

impl Random {
    /// A number in [0, 1).
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn within(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

/// `kernel`'s `entry_point` at each pixel of `arguments`, on the GPU, with `params` as its
/// uniforms, in dispatches of up to `CHUNK` pixels.
pub fn run(
    gpu: &GpuContext,
    kernel: &str,
    wgsl: &str,
    entry_point: &str,
    arguments: &[[f32; 4]],
    params: &[u8],
) -> Vec<[f32; 4]> {
    let kernel = pollster::block_on(ImageKernel::with_entry_point(
        gpu,
        kernel,
        wgsl,
        entry_point,
    ))
    .unwrap();
    let mut results = Vec::with_capacity(arguments.len());
    for chunk in arguments.chunks(CHUNK) {
        let height = chunk.len().div_ceil(WIDTH);
        let mut pixels = chunk.to_vec();
        pixels.resize(WIDTH * height, [0.0; 4]);
        let input = GpuImage::upload(gpu, WIDTH as u32, height as u32, &pixels).unwrap();
        let output = GpuImage::new(gpu, WIDTH as u32, height as u32);
        kernel.dispatch(gpu, &input, &output, params, &[]);
        let output = output.download(gpu).unwrap();
        results.extend_from_slice(&output[..chunk.len()]);
    }
    results
}
