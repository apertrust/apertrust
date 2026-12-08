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

use super::*;

/// A grey image of linear Y from 2^-8 to 2^4: a ramp across, a checkerboard of edges a
/// stop each way, and a texture of a quarter stop.
fn scene(width: usize, height: usize) -> Vec<f32> {
    let mut image = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let ramp = -7.0 + 10.0 * x as f32 / (width - 1) as f32;
            let edge = if (x / 12 + y / 12) % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            let texture = 0.25 * ((x * 7 + y * 13) % 5) as f32 / 4.0 - 0.125;
            image.push((ramp + edge + texture).clamp(-8.0, 4.0).exp2());
        }
    }
    image
}

#[test]
fn the_filter_commutes_with_a_gain_on_linear_data() {
    // Tones' guide (decision 131): EIGF without quantisation on linear Y, then times k,
    // equals EIGF on Y times k, so the guide moves with Exposure. Above the blend's floor
    // on avg · value (1e-6) and the mask's (MIN_FLOAT), every step scales: the averages by
    // k, the variances and the floor's product by k², their ratio not at all.
    let (width, height) = (97, 61);
    let image = scene(width, height);
    for (sigma, feathering, iterations, geomean) in [
        (8.0, 1.0, 1, false),
        (3.0, 0.2, 1, false),
        (8.0, 1.0, 2, true),
    ] {
        let mut reference = image.clone();
        fast_eigf_surface_blur(
            &mut reference,
            width,
            height,
            sigma,
            feathering,
            iterations,
            geomean,
            0.0,
        );
        for k in [0.25f32, 0.5, 2.0, 4.0] {
            let mut gained: Vec<f32> = image.iter().map(|&y| k * y).collect();
            fast_eigf_surface_blur(
                &mut gained,
                width,
                height,
                sigma,
                feathering,
                iterations,
                geomean,
                0.0,
            );
            for (i, (&ours, &theirs)) in gained.iter().zip(&reference).enumerate() {
                let expected = k * theirs;
                assert!(
                    (ours - expected).abs() <= 1e-5 * expected,
                    "σ {sigma}, k {k}, pixel {i}: {ours} against {expected}"
                );
            }
        }
    }
}
