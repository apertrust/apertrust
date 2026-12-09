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

//! The engine's box filter, restated for tests that compare a frame with an export.

/// The engine's downscale of `pixels`, `source` wide and high, to `output`: output pixel
/// `o` covers the source pixels from `o × source / output` up to `(o + 1) × source / output`
/// and averages them, the sums in `f64`.
pub fn box_downscale(pixels: &[[f32; 3]], source: [usize; 2], output: [usize; 2]) -> Vec<[f32; 3]> {
    let [source_width, source_height] = source;
    let [width, height] = output;
    let bounds = |o: usize, out: usize, source: usize| (o * source / out, (o + 1) * source / out);
    let mut downscaled = Vec::with_capacity(width * height);
    for oy in 0..height {
        let (y0, y1) = bounds(oy, height, source_height);
        for ox in 0..width {
            let (x0, x1) = bounds(ox, width, source_width);
            let mut sum = [0.0f64; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    for (s, c) in sum.iter_mut().zip(pixels[y * source_width + x]) {
                        *s += f64::from(c);
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as f64;
            downscaled.push(sum.map(|s| (s / n) as f32));
        }
    }
    downscaled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_output_pixel_averages_its_footprint() {
        // 5 by 2 to 2 by 1: columns 0 and 1, then 2 to 4.
        let pixels: Vec<[f32; 3]> = (0..10).map(|i| [i as f32, 0.0, 1.0]).collect();
        let downscaled = box_downscale(&pixels, [5, 2], [2, 1]);
        assert_eq!(downscaled, [[3.0, 0.0, 1.0], [5.5, 0.0, 1.0]]);
    }

    #[test]
    fn the_same_size_is_the_identity() {
        let pixels: Vec<[f32; 3]> = (0..12).map(|i| [i as f32, 0.5, 0.25]).collect();
        assert_eq!(box_downscale(&pixels, [4, 3], [4, 3]), pixels);
    }
}
