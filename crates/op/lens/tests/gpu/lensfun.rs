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

//! The Lensfun method's passes, `lensfun_vignette` and `lensfun_main`, on a GPU adapter
//! (`docs/ports/lens-lensfun.md`, Tests), in correct mode and distort mode: each channel
//! samples where `apertrust-lensfun`'s `ApplySubpixelGeometryDistortion` says, distort
//! mode's inverses by Newton's method in f32 among them, each pixel is multiplied by its
//! `ApplyColorModification` factor after the manual vignette's gain, on the input in
//! correct mode and on the output in distort mode, a tiled render equals the untiled one
//! bit for bit and a tile's pixels read nothing outside its region, where darktable copies
//! only the manual vignette's gain is left, the output is finite for zero, negative and
//! very bright input, the engine runs both passes with derivatives of 0, and the planner
//! gives the method's notes alike in every pipe. Over the tests' lenses
//! (`LENSFUN_LENSES`) and, in distort mode, lenses whose Newton iterations leave the
//! frame's corners unsolved (`NEWTON_LENSES`), odd sizes and a 6000 × 4000 frame, two
//! image scales, two pipe scales and tile grids off the workgroup's.

use apertrust_op_lens::lensfun::rim::{self, Inverse, Rim};
use apertrust_op_lens::lensfun::{self as lf, pipe_size};
use apertrust_op_lens::testing::{LENSFUN_LENSES, LensfunLens, NEWTON_LENSES, lensfun_params};
use apertrust_op_lens::{CORRECT, DISTORT};

use super::*;

/// The lensfun database's commit of `params` on `image`.
fn committed(params: &ParamValues, image: &ImageContext) -> lf::Committed {
    lf::commit(lf::database().unwrap(), params, image)
}

/// The Lensfun method for `lens` with the image scale `scale` and the corrections
/// `flags`, in correct mode.
fn lensfun(lens: &LensfunLens, scale: f32, flags: u32) -> ParamValues {
    lensfun_in(lens, scale, flags, CORRECT)
}

/// The Lensfun method for `lens` with the image scale `scale` and the corrections
/// `flags`, in `mode`.
fn lensfun_in(lens: &LensfunLens, scale: f32, flags: u32, mode: u32) -> ParamValues {
    lensfun_params(
        lens,
        &[
            ("scale", Value::Float(scale)),
            ("modify_flags", Value::Choice(modify_flags_of(flags))),
            ("inverse", Value::Choice(mode)),
        ],
    )
}

/// The Lensfun method's two modes, with their names.
const MODES: [(&str, u32); 2] = [("correct mode", CORRECT), ("distort mode", DISTORT)];

/// The lenses whose devignetting is on.
fn devignetting_lenses() -> impl Iterator<Item = &'static LensfunLens> {
    LENSFUN_LENSES.iter().filter(|lens| {
        let params = lensfun(lens, 1.0, VIGNETTING);
        let image = ImageContext::full(97, 63);
        let (modifier, _) = committed(&params, &image)
            .modifier([97.0, 63.0], false)
            .unwrap();
        !modifier.colour_maps().is_empty()
    })
}

/// Output regions of a stage of `size` pixels: off the corner for the small photos; on
/// the 6000 × 4000 frame, small ones at its corner, its centre and its far edge, where
/// lensfun's coordinates are largest.
fn regions([w, h]: [u32; 2]) -> Vec<[u32; 4]> {
    if w < 1000 {
        vec![[w / 5, h / 6, w / 2, h / 2]]
    } else {
        vec![
            [0, 0, 48, 40],
            [w / 2 - 20, h / 2 - 17, 48, 40],
            [w - 48, h - 40, 48, 40],
        ]
    }
}

/// Photos the positions take: the two odd sizes, and a 6000 × 4000 frame.
const POSITION_SIZES: [[u32; 2]; 3] = [SIZES[0], SIZES[1], [6000, 4000]];

/// Through bicubic taps, which reproduce a linear function, a coordinate image gives the
/// position each channel samples wherever its taps lie inside the bounds and no position
/// is clamped: each channel's is lensfun's `ApplySubpixelGeometryDistortion` at the
/// pipe's size, distortion and TCA on, vignetting off so `lensfun_main` reads the input,
/// within `tolerance` pixels, in distort mode times the map's [`stretch`] where it passes 1:
/// where the inverse stretches the input, lensfun's own position moves by that many times
/// the f32 rounding of its point, so the miss is held in output pixels. The coordinates are relative to the bounds' corner, so a
/// 6000-pixel frame keeps f32's precision. Over every lens, `image_scales`, pipe
/// scales 1 and 0.5, the windows of [`regions`] and, on a large frame, of [`rim`], the
/// input either the bounds or the whole stage on a small frame, and on a large one the
/// bounds or, where the adapter cannot bind them, the box of the window's taps
/// ([`lensfun_input`]); in correct mode and
/// in distort mode, whose inverses the kernel finds by Newton's method in f32 where
/// lensfun's run in double.
fn positions_are_lensfuns(
    lenses: &[LensfunLens],
    image_scales: &[f32],
    mode: u32,
    tolerance: f32,
) -> Misses {
    let mut checked = 0;
    let mut left = 0;
    let mut stretched = 0;
    let mut at_jumps = 0;
    let mut across_jumps = 0;
    let mut tight = 0;
    let mut refused = (0, 0);
    let mut worst = (0.0f32, String::new());
    let mut worst_output = (0.0f32, String::new());
    for lens in lenses {
        for size in POSITION_SIZES {
            let image = ImageContext::full(size[0], size[1]);
            for &image_scale in image_scales {
                let params = lensfun_in(lens, image_scale, DISTORTION | TCA, mode);
                let committed = committed(&params, &image);
                let geometry = lens::Lens
                    .geometry(&params, &image)
                    .unwrap_or_else(|| panic!("{}: maps", lens.name));
                for scale in [1.0, 0.5] {
                    let extent = stage(size, scale);
                    let scaled = extent.scaled;
                    let (modifier, _) = committed.modifier(pipe_size(scale, size), false).unwrap();
                    let mut windows = regions(scaled);
                    if size[0] >= 1000 {
                        windows.extend(rim(&modifier, scaled));
                    }
                    for output in windows {
                        let bounds = geometry.input_region(&extent, output);
                        let lines = (mode == DISTORT).then(|| Lines::new(&modifier, output));
                        let inputs = if size[0] < 1000 {
                            vec![bounds, [0, 0, scaled[0], scaled[1]]]
                        } else if let Some(input) =
                            lensfun_input(&modifier, output, bounds, &mut refused)
                        {
                            tight += usize::from(input != bounds);
                            vec![input]
                        } else {
                            continue;
                        };
                        for input in inputs {
                            let place = Place {
                                input,
                                bounds,
                                output,
                                scale,
                            };
                            let relative = |value: fn(u32, u32) -> f32, origin: f32| {
                                coordinates(input, value)
                                    .into_iter()
                                    .map(|[v, _, _, a]| {
                                        let v = v - origin;
                                        [v, v, v, a]
                                    })
                                    .collect::<Vec<_>>()
                            };
                            let xs = render(
                                &params,
                                &image,
                                place,
                                &relative(|x, _| x as f32, bounds[0] as f32),
                            );
                            assert_eq!(xs.passes, ["lensfun_main"]);
                            let xs = xs.output;
                            let ys = render(
                                &params,
                                &image,
                                place,
                                &relative(|_, y| y as f32, bounds[1] as f32),
                            )
                            .output;
                            for k in 0..xs.len() {
                                let pixel = [k as u32 % output[2], k as u32 / output[2]];
                                let at = [output[0] + pixel[0], output[1] + pixel[1]];
                                // lensfun's jumps by the pixel, for the three channels.
                                let jumps = lines.as_ref().map(|lines| lines.jump(pixel));
                                let positions = modifier
                                    .apply_subpixel_geometry_distortion(at[0] as f32, at[1] as f32)
                                    .unwrap();
                                for (c, position) in positions.iter().enumerate() {
                                    let cpu = [
                                        position[0] - bounds[0] as f32,
                                        position[1] - bounds[1] as f32,
                                    ];
                                    let inside = (0..2).all(|axis| {
                                        (1.01..bounds[axis + 2] as f32 - 3.01).contains(&cpu[axis])
                                    });
                                    if !inside {
                                        continue;
                                    }
                                    checked += 1;
                                    left += usize::from(unsolved(
                                        &modifier,
                                        at[0] as f32,
                                        at[1] as f32,
                                    ));
                                    let gpu = [xs[k][c], ys[k][c]];
                                    let (stretch, jump) = if mode == DISTORT {
                                        (stretch(&modifier, at, c).max(1.0), jumps.unwrap()[c])
                                    } else {
                                        (1.0, 0.0)
                                    };
                                    stretched += usize::from(stretch > 2.0);
                                    // A jump of Newton's test, not the rim of what it
                                    // solves; only there may the kernel's lie past it.
                                    let jump = if (JUMP..=NEWTON_JUMP).contains(&jump) {
                                        jump
                                    } else {
                                        0.0
                                    };
                                    at_jumps += usize::from(jump > 0.0);
                                    let mut across = false;
                                    for axis in 0..2 {
                                        let off = (gpu[axis] - cpu[axis]).abs();
                                        let at = format!(
                                            "{}, {size:?}, image scale {image_scale}, scale \
                                             {scale}, input {input:?}, pixel {at:?}, channel \
                                             {c}, stretch {stretch}, jump {jump}: {gpu:?} \
                                             against {cpu:?}",
                                            lens.name
                                        );
                                        assert!(off < tolerance * stretch + jump, "{at}");
                                        if off >= tolerance * stretch {
                                            across = true;
                                            continue;
                                        }
                                        if off > worst.0 {
                                            worst = (off, at.clone());
                                        }
                                        if off / stretch > worst_output.0 {
                                            worst_output = (off / stretch, at);
                                        }
                                    }
                                    across_jumps += usize::from(across);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Misses {
        checked,
        left,
        stretched,
        at_jumps,
        across_jumps,
        tight,
        refused,
        worst,
        worst_output,
    }
}

/// What [`positions_are_lensfuns`] found.
struct Misses {
    /// The channel positions checked.
    checked: usize,
    /// How many of them distort mode's Newton iteration leaves unsolved ([`unsolved`]).
    left: usize,
    /// How many lie where distort mode's map stretches the input more than twice.
    stretched: usize,
    /// How many lie by a jump of lensfun's position from [`JUMP`] to [`NEWTON_JUMP`]
    /// ([`Lines::jump`]), the only ones the tolerance allows that jump.
    at_jumps: usize,
    /// How many of those the kernel puts on the jump's other side, past the tolerance.
    across_jumps: usize,
    /// The windows read from the box of their taps, not the geometry's region
    /// ([`lensfun_input`]).
    tight: usize,
    /// The windows whose taps the adapter cannot bind, which the engine refuses too, and
    /// their channels, none of them checked.
    refused: (usize, usize),
    /// The worst miss in input pixels, and where, but for those across a jump.
    worst: (f32, String),
    /// The worst miss over the map's stretch there, in output pixels, and where.
    worst_output: (f32, String),
}

/// The smallest jump of lensfun's position [`Lines::jump`] counts, in pixels, half the
/// tolerance: f32's rounding of the positions and the map's curvature at [`Lines`]'
/// spacing keep the reading at about it or below where lensfun's position does not jump,
/// so a reading with no jump adds at most about this to the allowance.
const JUMP: f32 = 1e-3;

/// The largest jump of lensfun's position [`Lines::jump`] counts as its Newton test's, in
/// pixels: past it, a jump is the rim of what Newton solves, where the position falls back
/// to the point, and the kernel's must be lensfun's side.
const NEWTON_JUMP: f32 = 0.05;

/// How many samples of lensfun's position [`Lines`] takes to a pixel, a sixteenth of a
/// pixel apart.
const PER_PIXEL: usize = 16;

/// The samples [`Lines::jump`] reads for one pixel along a row or a column: from two
/// pixels and a sample before it to as far after, so that its second differences reach two
/// pixels either side and no farther.
const SAMPLES: usize = 4 * PER_PIXEL + 3;

/// lensfun's positions of the three channels along each row and each column of an output
/// window, [`PER_PIXEL`] to a pixel, two pixels and a sample past its edges.
struct Lines {
    /// Each row's samples, from the left.
    rows: Vec<Vec<[[f32; 2]; 3]>>,
    /// Each column's samples, from the top.
    columns: Vec<Vec<[[f32; 2]; 3]>>,
}

impl Lines {
    /// The samples of `modifier`'s positions along the rows and columns of `output`.
    fn new(modifier: &apertrust_lensfun::Modifier, output: [u32; 4]) -> Lines {
        let [x0, y0, w, h] = output.map(|v| v as usize);
        let line = |start: usize, pixels: usize, at: &dyn Fn(f32) -> [f32; 2]| {
            (0..(pixels - 1) * PER_PIXEL + SAMPLES)
                .map(|i| {
                    let s = start as f32 + (i as f32 - (SAMPLES / 2) as f32) / PER_PIXEL as f32;
                    let [x, y] = at(s);
                    modifier.apply_subpixel_geometry_distortion(x, y).unwrap()
                })
                .collect::<Vec<_>>()
        };
        Lines {
            rows: (y0..y0 + h)
                .map(|y| line(x0, w, &|x| [x, y as f32]))
                .collect(),
            columns: (x0..x0 + w)
                .map(|x| line(y0, h, &|y| [x as f32, y]))
                .collect(),
        }
    }

    /// How far lensfun's position of each channel jumps by the window's pixel `[x, y]`:
    /// along its row and its column, for either coordinate, from two pixels before it to
    /// two after, so a jump between any two of the five pixels around it on either axis,
    /// the smaller of the largest second difference and a third of the largest fourth
    /// difference of the samples. A jump J between two samples gives second differences
    /// of J and fourth differences of 3J. The map's curvature, which near the rim of what
    /// Newton solves passes 0.1 px between whole pixels where the inverse stretches the
    /// input three times, is 1/256 of that in the second difference at this spacing and
    /// leaves the fourth, so that a jump there is read as itself, not taken for the rim.
    /// lensfun's Newton iterations stop at a residual of 10⁻⁵, so a radius that takes one
    /// step more than the next moves the position by up to that over the residual's
    /// slope, a hundredth of a pixel; the kernel's f32 residual crosses the test a pixel to
    /// either side, so its position may lie on the jump's other side.
    fn jump(&self, [x, y]: [u32; 2]) -> [f32; 3] {
        let (x, y) = (x as usize, y as usize);
        let mut second = [0.0f32; 3];
        let mut fourth = [0.0f32; 3];
        for line in [
            &self.rows[y][x * PER_PIXEL..][..SAMPLES],
            &self.columns[x][y * PER_PIXEL..][..SAMPLES],
        ] {
            for c in 0..3 {
                for axis in [0, 1] {
                    let p = |i: usize| line[i][c][axis];
                    for i in 2..SAMPLES - 2 {
                        let second_difference = p(i + 1) - 2.0 * p(i) + p(i - 1);
                        second[c] = second[c].max(second_difference.abs());
                        let fourth_difference =
                            p(i + 2) - 4.0 * p(i + 1) + 6.0 * p(i) - 4.0 * p(i - 1) + p(i - 2);
                        fourth[c] = fourth[c].max(fourth_difference.abs() / 3.0);
                    }
                }
            }
        }
        std::array::from_fn(|c| second[c].min(fourth[c]))
    }
}

/// How far channel `c`'s position moves, in input pixels, for output pixel `at` moved by
/// a pixel, the larger of the two axes: for each, the smaller of the moves by a
/// sixty-fourth of a pixel either way, so that a step across the rim of what Newton's
/// iteration solves, where the position jumps, does not count.
fn stretch(modifier: &apertrust_lensfun::Modifier, at: [u32; 2], c: usize) -> f32 {
    let step = 1.0 / 64.0;
    let position = |x: f32, y: f32| modifier.apply_subpixel_geometry_distortion(x, y).unwrap()[c];
    let [x, y] = [at[0] as f32, at[1] as f32];
    let here = position(x, y);
    let moved = |there: [f32; 2]| (there[0] - here[0]).hypot(there[1] - here[1]) / step;
    let along_x = moved(position(x + step, y)).min(moved(position(x - step, y)));
    let along_y = moved(position(x, y + step)).min(moved(position(x, y - step)));
    along_x.max(along_y)
}

/// Windows of 48 × 40 pixels where distort mode's Newton iterations change their course:
/// on the rim of what they solve, where they take the most steps, on each line from the
/// frame's centre to its four corners and the middle of its right edge, the window
/// centred on the first pixel [`unsolved`] finds; and where lensfun's position jumps, by
/// the 10⁻⁵ its iteration's test leaves, between radii that take one step more or fewer,
/// or where TCA's inverse starts within the test and stays: [`jumps`] along the centre
/// row and the top row, which together reach every radius.
fn rim(modifier: &apertrust_lensfun::Modifier, [w, h]: [u32; 2]) -> Vec<[u32; 4]> {
    let window = |x: u32, y: u32| {
        [
            x.saturating_sub(24).min(w - 48),
            y.saturating_sub(20).min(h - 40),
            48,
            40,
        ]
    };
    let centre = [f64::from(w) / 2.0, f64::from(h) / 2.0];
    let ends = [
        [0.0, 0.0],
        [f64::from(w - 1), 0.0],
        [0.0, f64::from(h - 1)],
        [f64::from(w - 1), f64::from(h - 1)],
        [f64::from(w - 1), centre[1]],
    ];
    let mut windows: Vec<_> = ends
        .iter()
        .filter_map(|end| {
            let steps = 4000;
            (0..=steps).find_map(|i| {
                let t = f64::from(i) / f64::from(steps);
                let x = (centre[0] + t * (end[0] - centre[0])).round() as u32;
                let y = (centre[1] + t * (end[1] - centre[1])).round() as u32;
                unsolved(modifier, x as f32, y as f32).then(|| window(x, y))
            })
        })
        .collect();
    for y in [h / 2, 0] {
        windows.extend(
            jumps(modifier, w / 2..w, y)
                .into_iter()
                .map(|x| window(x, y)),
        );
    }
    windows
}

/// The pixels of row `y` over `columns` where lensfun's position of some channel jumps: its
/// second difference along the row past 5·10⁻³ px, a ring of them; at most six, each 48
/// pixels past the one before.
fn jumps(
    modifier: &apertrust_lensfun::Modifier,
    columns: std::ops::Range<u32>,
    y: u32,
) -> Vec<u32> {
    let at = |x: u32| {
        modifier
            .apply_subpixel_geometry_distortion(x as f32, y as f32)
            .unwrap()
    };
    let mut found: Vec<u32> = Vec::new();
    let mut before = [at(columns.start), at(columns.start + 1)];
    for x in columns.start + 2..columns.end {
        let here = at(x);
        let jumped = (0..3).any(|c| {
            (0..2).any(|axis| {
                let second = here[c][axis] - 2.0 * before[1][c][axis] + before[0][c][axis];
                second.abs() > 5e-3
            })
        });
        if jumped && found.last().is_none_or(|&last| x >= last + 48) && found.len() < 6 {
            found.push(x - 1);
        }
        before = [before[1], here];
    }
    found
}

/// Whether lensfun's Newton iteration leaves pixel `(x, y)` where it is in distort mode,
/// though its distortion moves it: the first map the distortion's inverse, and the point
/// unchanged by it but moved by the distortion itself by more than 10⁻⁴ of the first
/// coordinate system, an eighth of a pixel at 6000 × 4000.
fn unsolved(modifier: &apertrust_lensfun::Modifier, x: f32, y: f32) -> bool {
    use apertrust_lensfun::CoordMap::{
        DistPoly3, DistPoly5, DistPtLens, UnDistPoly3, UnDistPoly5, UnDistPtLens,
    };
    let Some(first) = modifier.coord_maps().first() else {
        return false;
    };
    let forward = match first.map {
        UnDistPoly3 { inv_k1 } => DistPoly3 {
            k1: (1.0 / f64::from(inv_k1)) as f32,
        },
        UnDistPoly5 { k1, k2 } => DistPoly5 { k1, k2 },
        UnDistPtLens { a, b, c } => DistPtLens { a, b, c },
        _ => return false,
    };
    let point = [
        (f64::from(x) * modifier.norm_scale - modifier.center_x) as f32,
        (f64::from(y) * modifier.norm_scale - modifier.center_y) as f32,
    ];
    let moved = forward.apply(point);
    first.map.apply(point) == point
        && (moved[0] - point[0]).abs() + (moved[1] - point[1]).abs() > 1e-4
}

#[test]
fn the_kernels_positions_are_lensfuns() {
    let misses = positions_are_lensfuns(&LENSFUN_LENSES, &[1.0, 1.1], CORRECT, 2e-3);
    eprintln!(
        "positions: {} checked, worst {} pixels, {}; {} windows from the box of their taps, \
         {} windows of {} channels refused",
        misses.checked,
        misses.worst.0,
        misses.worst.1,
        misses.tight,
        misses.refused.0,
        misses.refused.1
    );
    assert!(misses.checked > 100_000, "{}", misses.checked);
    assert_eq!(misses.refused, (0, 0), "windows refused");
}

/// Distort mode's positions, its Newton iterations in f32, are lensfun's in double within
/// correct mode's tolerance, over the tests' lenses and the lenses whose iteration leaves
/// the frame's corners unsolved (`NEWTON_LENSES`), whose corners the test reaches, and
/// the rim of what it solves ([`rim`]), where lensfun takes up to its six steps.
#[test]
fn the_kernels_positions_are_lensfuns_in_distort_mode() {
    let mut all = positions_are_lensfuns(&LENSFUN_LENSES, &[1.0, 1.1], DISTORT, 2e-3);
    let newton = positions_are_lensfuns(&NEWTON_LENSES, &[1.0, 0.5], DISTORT, 2e-3);
    all.checked += newton.checked;
    all.left += newton.left;
    all.stretched += newton.stretched;
    all.at_jumps += newton.at_jumps;
    all.across_jumps += newton.across_jumps;
    all.tight += newton.tight;
    all.refused.0 += newton.refused.0;
    all.refused.1 += newton.refused.1;
    if newton.worst.0 > all.worst.0 {
        all.worst = newton.worst;
    }
    if newton.worst_output.0 > all.worst_output.0 {
        all.worst_output = newton.worst_output;
    }
    eprintln!(
        "positions in distort mode: {} checked, {} of them left unsolved, {} where the map \
         stretches the input more than twice, {} by a jump of lensfun's, {} of them across \
         it; worst {} input pixels, {}; worst {} output pixels, {}; {} windows from the box \
         of their taps, {} windows of {} channels refused",
        all.checked,
        all.left,
        all.stretched,
        all.at_jumps,
        all.across_jumps,
        all.worst.0,
        all.worst.1,
        all.worst_output.0,
        all.worst_output.1,
        all.tight,
        all.refused.0,
        all.refused.1
    );
    assert!(all.checked > 100_000, "{}", all.checked);
    // A window whose region the adapter cannot bind, the whole frame where its border's
    // positions cannot bound it, reads the box of its taps, and every window's
    // bind on an adapter of 128 MiB, as lavapipe's.
    assert_eq!(all.refused, (0, 0), "windows refused");
    assert!(all.left > 1000, "{} positions left unsolved", all.left);
    assert!(
        all.stretched > 1000,
        "{} positions stretched",
        all.stretched
    );
    assert!(all.at_jumps > 100, "{} positions by a jump", all.at_jumps);
    // The kernel's residual crosses the test within f32's rounding of lensfun's, so a
    // jump's other side takes a few of the positions beside it: 27 of 145,247 on the M4.
    assert!(
        all.across_jumps <= 200,
        "{} of {} positions across a jump",
        all.across_jumps,
        all.at_jumps
    );
}

/// The RX100's lens at 15.3 mm on its own camera, whose ptlens distortion changes its
/// decision most often of the database's inverses below a radius of 4: 67 times, all from
/// 2, past its frame's corners.
const RX100: LensfunLens = LensfunLens {
    name: "the RX100's lens at 15.3 mm",
    camera: "DSC-RX100",
    lens: "DSC-RX100 & compatibles (Standard)",
    focal: 15.3,
    aperture: 8.0,
    distance: 1000.0,
    target_geom: 1,
};

/// A grid of points of lensfun's first coordinate system around one threshold `t` of the
/// squared radius, each pixel (i, j) of the output at (x0 + i · step, y0 + j · step): the
/// kernel's `normalized` with a frame of `step` and the centre (−x0 / 2, −y0 / 2) twice,
/// once as the frame's and once as its rounding, which gives those points exactly. Along
/// i the squared radius moves by one to four of t's f32 steps, along j by an eighth to
/// a half of one, so the grid holds the squared radii either side of t, t itself and the
/// one below it. Back to pixels the point (x, y) lies at ((x − x0 / 2) · scale, (y − y0 /
/// 2) · scale), with `scale` 512 / x0: a point left where it is at about (256, 64).
struct Grid {
    x0: f32,
    y0: f32,
    step: f32,
    scale: f32,
}

/// The output's side, in pixels, of a [`Grid`] window.
const GRID: u32 = 16;

impl Grid {
    fn at(t: f32) -> Grid {
        let below = t - t.next_down();
        let root = f64::from(t).sqrt();
        let y0 = 2.0f32.powi((root / 4.0).log2().floor() as i32);
        let x0 =
            (f64::from(t) - f64::from(y0) * f64::from(y0) - 6.0 * f64::from(below)).sqrt() as f32;
        let step = 2.0f32.powi(x0.log2().floor() as i32 - 23);
        Grid {
            x0,
            y0,
            step,
            scale: 512.0 / x0,
        }
    }

    /// Pixel (i, j)'s point, in the kernel's f32 arithmetic.
    fn point(&self, i: u32, j: u32) -> [f32; 2] {
        let (hx, hy) = (self.x0 / 2.0, self.y0 / 2.0);
        [
            (i as f32).mul_add(self.step, hx) + hx,
            (j as f32).mul_add(self.step, hy) + hy,
        ]
    }

    /// Where the kernel samples for the point `p`, along x: back to pixels, as `pixel`.
    fn sampled(&self, p: [f32; 2]) -> f32 {
        (p[0] - self.x0 / 2.0) * self.scale
    }

    /// `table` with this grid's frame and `rim`'s decisions.
    fn table(&self, mut table: lf::Table, rim: &Rim) -> Vec<u8> {
        let centre = [-self.x0 / 2.0, -self.y0 / 2.0];
        table.frame = [self.step, centre[0], centre[1], self.scale];
        table.rounding = [0.0, centre[0], centre[1], 0.0];
        table.bytes(None, rim)
    }
}

/// Distort mode decides whether each Newton inverse moves a point as lensfun does, at
/// every change of lensfun's decision, from the squared radius x² + y² rounded as lensfun
/// rounds it, whatever the GPU's fma and square root: for the M.Zuiko 14-42mm at 14 mm,
/// whose poly3 distortion leaves a 6000 × 4000 frame's corners unsolved, its TCA poly3 on
/// red and blue, and the RX100's lens at 15.3 mm ([`RX100`]), each inverse's thresholds
/// up to a radius of 4. Each threshold's window ([`Grid`]) holds pixels one f32 step of the
/// squared radius below it and at it; at each pixel the kernel's position is lensfun's
/// point left as it is where lensfun's `apertrust_lensfun` map leaves it, and moved where
/// it moves it by more than 0.01 px, within 0.01 px of the point lensfun gives (in pixels
/// of 512 / x0 to the unit) where that point lies inside the window's frame.
#[test]
fn the_kernel_decides_every_rim_edge_as_lensfun_does() {
    const SIDE: u32 = 1024;
    let image = ImageContext::full(SIDE, SIDE);
    let place = Place {
        input: [0, 0, SIDE, SIDE],
        bounds: [0, 0, SIDE, SIDE],
        output: [0, 0, GRID, GRID],
        scale: 1.0,
    };
    let xs = coordinates(place.input, |x, _| x as f32);
    let (mut thresholds, mut pixels, mut moved, mut far) = (0, 0, 0, 0);
    let mut worst = (0.0f32, String::new());
    let cases = [
        (&NEWTON_LENSES[1], DISTORTION),
        (&NEWTON_LENSES[1], TCA),
        (&RX100, DISTORTION),
    ];
    for (lens, flags) in cases {
        let params = lensfun_in(lens, 1.0, flags, DISTORT);
        let (modifier, _) = committed(&params, &image)
            .modifier([SIDE as f32; 2], false)
            .unwrap();
        let coordinate = modifier.coord_maps().iter().find_map(|callback| {
            Inverse::of_coordinates(&callback.map).map(|inverse| (callback.map, inverse))
        });
        let tca = (modifier.subpixel_maps().iter())
            .find_map(|callback| Inverse::of_tca(&callback.map).map(|i| (callback.map, i)));
        let inverses = [
            coordinate.map(|(_, inverse)| inverse),
            tca.map(|(_, [red, _])| red),
            tca.map(|(_, [_, blue])| blue),
        ];
        let rim = Rim {
            edges: inverses.map(|inverse| inverse.map(|inverse| rim::edges(inverse, 4.0).unwrap())),
        };
        for list in 0..3 {
            let (Some(inverse), Some(edges)) = (inverses[list], rim.edges[list].clone()) else {
                continue;
            };
            // Each list's thresholds are read through the kernel's binary search.
            for &t in &edges.thresholds {
                thresholds += 1;
                let grid = Grid::at(t);
                let rendered = render_with(
                    |context, desc| {
                        let mut prepared = lens::prepare(&params, context, desc).unwrap();
                        let pass = prepared.passes.last_mut().unwrap();
                        pass.tables[0] = grid.table(lf::Table::of(&modifier).unwrap(), &rim);
                        prepared
                    },
                    &image,
                    place,
                    &xs,
                );
                assert_eq!(rendered.passes, ["lensfun_main"]);
                let channel = [1, 0, 2][list];
                let mut sides = [false; 2];
                for k in 0..GRID * GRID {
                    let point = grid.point(k % GRID, k / GRID);
                    let s = point[0] * point[0] + point[1] * point[1];
                    sides[0] |= s == t.next_down();
                    sides[1] |= s == t;
                    let decided = edges.decides(s).unwrap();
                    assert_eq!(decided, inverse.moves(s.sqrt()), "{} at s = {s}", lens.name);
                    let lensfun = match (list, coordinate, tca) {
                        (0, Some((map, _)), _) => map.apply(point),
                        (_, _, Some((map, _))) => map.apply([point; 3])[channel],
                        _ => unreachable!(),
                    };
                    let left = grid.sampled(point);
                    let expected = grid.sampled(lensfun);
                    let gpu = rendered.output[k as usize][channel];
                    let at = format!(
                        "{}, list {list}, threshold {t}, s = {s}, point {point:?}: {gpu} \
                         against {expected}, left at {left}",
                        lens.name
                    );
                    pixels += 1;
                    if (expected - left).abs() > 0.01 || !decided {
                        assert_eq!((gpu - left).abs() > 0.01, decided, "{at}");
                    }
                    if !decided {
                        continue;
                    }
                    moved += 1;
                    if !(2.0..SIDE as f32 - 4.0).contains(&expected) {
                        far += 1;
                        continue;
                    }
                    let off = (gpu - expected).abs();
                    if off > worst.0 {
                        worst = (off, at.clone());
                    }
                    assert!(off < 0.01, "{at}");
                }
                assert_eq!(sides, [true, true], "{}, threshold {t}", lens.name);
            }
        }
    }
    eprintln!(
        "rim edges: {thresholds} thresholds, {pixels} pixels, {moved} moved, {far} of them \
         outside the frame; worst {} px, {}",
        worst.0, worst.1
    );
    assert!(thresholds > 67, "{thresholds} thresholds");
}

/// `lensfun_vignette` alone, vignetting on and the warp off: each pixel's red, green and
/// blue times 1 + the manual vignette's gain, then times lensfun's factor at its position,
/// `ApplyColorModification` of 0.5 doubled, as darktable asks for it, devignetting's in
/// correct mode and vignetting's in distort mode, where darktable copies the input and
/// multiplies the copy; alpha kept bit for bit. From a buffer off the stage's corner, at
/// pipe scales 1 and 0.5, with the manual vignette off and on, over every lens with a
/// vignetting calibration, in both modes.
#[test]
fn the_vignetting_factors_are_lensfuns() {
    for (mode_name, mode) in MODES {
        let mut checked = 0;
        let mut worst = 0.0f32;
        for lens in devignetting_lenses() {
            for size in [SIZES[0], [6000, 4000]] {
                let image = ImageContext::full(size[0], size[1]);
                for vignette in [None, Some(MANUAL_VIGNETTE)] {
                    let params = lensfun_in(lens, 1.0, VIGNETTING, mode);
                    let params = vignette.map_or(params.clone(), |v| vignetted(&params, v));
                    assert!(lens::Lens.geometry(&params, &image).is_none());
                    let manual =
                        vignette.map(|[strength, radius, steepness]| lens::ManualVignette {
                            strength,
                            radius,
                            steepness,
                        });
                    for scale in [1.0, 0.5] {
                        let [w, h] = stage(size, scale).scaled;
                        let region = if size[0] < 1000 {
                            [3, 5, w - 7, h - 9]
                        } else {
                            [w - 61, 7, 53, 45]
                        };
                        let place = Place {
                            input: region,
                            bounds: region,
                            output: region,
                            scale,
                        };
                        let pixels = noise(region[2] * region[3], 0x1f);
                        let rendered = render(&params, &image, place, &pixels);
                        assert_eq!(rendered.passes, ["lensfun_vignette"], "{}", lens.name);
                        let (modifier, _) = committed(&params, &image)
                            .modifier(pipe_size(scale, size), false)
                            .unwrap();
                        assert_eq!(
                            modifier.colour_maps()[0].map.reverse,
                            mode == DISTORT,
                            "{mode_name}"
                        );
                        let [w2, h2, r] = Uniforms::centre(scale, size);
                        for (k, (out, pixel)) in rendered.output.iter().zip(&pixels).enumerate() {
                            let x = region[0] + k as u32 % region[2];
                            let y = region[1] + k as u32 / region[2];
                            let factor = modifier
                                .apply_color_modification(x as f32, y as f32, [0.5; 3])
                                .unwrap()
                                .map(|half| 2.0 * half);
                            let gain = manual.map_or(1.0, |manual| {
                                let radius = (x as f32 - w2).hypot(y as f32 - h2);
                                1.0 + manual.gain(&manual.spline(), radius * r)
                            });
                            for c in 0..3 {
                                let expected = gain * pixel[c] * factor[c];
                                let off = (out[c] - expected).abs() / expected.abs().max(1.0);
                                worst = worst.max(off);
                                assert!(
                                    off <= 1e-6,
                                    "{}, {mode_name}, {size:?}, {vignette:?}, scale {scale}, \
                                     ({x}, {y}), channel {c}: {} against {expected}",
                                    lens.name,
                                    out[c]
                                );
                                checked += 1;
                            }
                            assert_eq!(out[3].to_bits(), pixel[3].to_bits());
                        }
                    }
                }
            }
        }
        eprintln!("factors, {mode_name}: {checked} checked, worst {worst} relative");
        assert!(checked > 10_000, "{checked}");
    }
}

/// In distort mode with a warp, `lensfun_main` multiplies each output pixel's red, green
/// and blue by vignetting's factor at that pixel, after sampling, as darktable multiplies
/// its output (`_process_lf`): each channel is the warp's without vignetting times
/// `ApplyColorModification` of 0.5 doubled at the output pixel, within the factor's
/// rounding; alpha the warp's. With the manual vignette too, `lensfun_vignette` applies
/// its gain alone first. Over every lens with a vignetting calibration, both small sizes
/// and the 6000 × 4000 frame's corner, at pipe scales 1 and 0.5, the corner read from the
/// box of its taps where the adapter cannot bind its region ([`lensfun_input`]).
#[test]
fn distort_mode_vignettes_the_output() {
    let mut checked = 0;
    let (mut tight, mut refused) = (0, (0, 0));
    for lens in devignetting_lenses() {
        for size in [SIZES[0], SIZES[1], [6000, 4000]] {
            let image = ImageContext::full(size[0], size[1]);
            let params = lensfun_in(lens, 1.0, ALL_BITS, DISTORT);
            let geometry = lens::Lens.geometry(&params, &image).unwrap();
            for scale in [1.0, 0.5] {
                let extent = stage(size, scale);
                let scaled = extent.scaled;
                let output = if size[0] < 1000 {
                    [0, 0, scaled[0], scaled[1]]
                } else {
                    [0, 0, 64, 48]
                };
                let bounds = geometry.input_region(&extent, output);
                let (modifier, _) = committed(&params, &image)
                    .modifier(pipe_size(scale, size), false)
                    .unwrap();
                let Some(input) = lensfun_input(&modifier, output, bounds, &mut refused) else {
                    continue;
                };
                tight += usize::from(input != bounds);
                let place = Place {
                    input,
                    bounds,
                    output,
                    scale,
                };
                let pixels = noise(input[2] * input[3], 0x5d);
                let rendered = render(&params, &image, place, &pixels);
                assert_eq!(rendered.passes, ["lensfun_main"], "{}", lens.name);
                let warp = lensfun_in(lens, 1.0, DISTORTION | TCA, DISTORT);
                let plain = render(&warp, &image, place, &pixels).output;
                for (k, (out, plain)) in rendered.output.iter().zip(&plain).enumerate() {
                    let x = output[0] + k as u32 % output[2];
                    let y = output[1] + k as u32 / output[2];
                    let factor = modifier
                        .apply_color_modification(x as f32, y as f32, [0.5; 3])
                        .unwrap()
                        .map(|half| 2.0 * half);
                    for c in 0..3 {
                        let expected = plain[c] * factor[c];
                        assert!(
                            (out[c] - expected).abs() <= 1e-6 * expected.abs().max(1.0),
                            "{}, {size:?}, scale {scale}, ({x}, {y}), channel {c}: {} against \
                             {expected}",
                            lens.name,
                            out[c],
                        );
                        checked += 1;
                    }
                    assert_eq!(out[3].to_bits(), plain[3].to_bits(), "{}: alpha", lens.name);
                }
                // The manual vignette's gain first, then the warp and the factor.
                let both = vignetted(&params, MANUAL_VIGNETTE);
                let rendered = render(&both, &image, place, &pixels);
                assert_eq!(
                    rendered.passes,
                    ["lensfun_vignette", "lensfun_main"],
                    "{}",
                    lens.name
                );
                let gained = render(&vignetted(&warp, MANUAL_VIGNETTE), &image, place, &pixels);
                assert_eq!(gained.passes, rendered.passes, "{}", lens.name);
                for (k, (out, gained)) in rendered.output.iter().zip(&gained.output).enumerate() {
                    let x = output[0] + k as u32 % output[2];
                    let y = output[1] + k as u32 / output[2];
                    let factor = modifier
                        .apply_color_modification(x as f32, y as f32, [0.5; 3])
                        .unwrap()
                        .map(|half| 2.0 * half);
                    for c in 0..3 {
                        let expected = gained[c] * factor[c];
                        assert!(
                            (out[c] - expected).abs() <= 1e-6 * expected.abs().max(1.0),
                            "{}, the manual vignette, {size:?}, scale {scale}, ({x}, {y}), \
                             channel {c}: {} against {expected}",
                            lens.name,
                            out[c],
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    eprintln!(
        "factors on the output: {checked} checked; {tight} windows from the box of their \
         taps, {} refused",
        refused.0
    );
    assert!(checked > 10_000, "{checked}");
    assert_eq!(refused, (0, 0), "windows refused");
}

/// A lens whose vignetting polynomial falls below 0 at the frame's corners: at 24 mm and
/// f/4.5, c ≈ −0.044 at the half-diagonal.
const NEGATIVE_DEVIGNETTING: LensfunLens = LensfunLens {
    name: "the RF 24-50mm at 24 mm and f/4.5",
    camera: "Canon EOS R",
    lens: "Canon RF 24-50mm F4.5-6.3 IS STM",
    focal: 24.0,
    aperture: 4.5,
    distance: 1000.0,
    target_geom: 1,
};

/// Where the vignetting polynomial is negative, the factor is 0 in both modes, as lensfun
/// clamps each corrected pixel below at 0 and darktable doubles a corrected 0.5, never a
/// negative gain that would turn the photo's values negative.
#[test]
fn a_negative_vignetting_polynomial_gives_a_factor_of_zero() {
    let lens = &NEGATIVE_DEVIGNETTING;
    let size = [6000, 4000];
    let image = ImageContext::full(size[0], size[1]);
    for (mode_name, mode) in MODES {
        let params = lensfun_in(lens, 1.0, VIGNETTING, mode);
        let region = [0, 0, 48, 40];
        let place = Place {
            input: region,
            bounds: region,
            output: region,
            scale: 1.0,
        };
        let pixels = noise(region[2] * region[3], 0x2b);
        let rendered = render(&params, &image, place, &pixels);
        let (modifier, _) = committed(&params, &image)
            .modifier(pipe_size(1.0, size), false)
            .unwrap();
        let mut zeros = 0;
        for (k, (out, pixel)) in rendered.output.iter().zip(&pixels).enumerate() {
            let x = region[0] + k as u32 % region[2];
            let y = region[1] + k as u32 / region[2];
            let factor = modifier
                .apply_color_modification(x as f32, y as f32, [0.5; 3])
                .unwrap()
                .map(|half| 2.0 * half);
            for c in 0..3 {
                let expected = pixel[c] * factor[c];
                assert!(
                    (out[c] - expected).abs() <= 1e-6 * expected.abs().max(1.0),
                    "{mode_name}, ({x}, {y}), channel {c}: {} against {expected}",
                    out[c]
                );
                zeros += usize::from(factor[c] == 0.0);
            }
        }
        assert!(
            zeros > 0,
            "{mode_name}: no factor clamped: the case does not test the clamp"
        );
    }
}

/// The settings the tile tests take, in both modes: every correction, so that in correct
/// mode `lensfun_main` reads `lensfun_vignette`'s scratch where the lens devignettes and
/// in distort mode multiplies its output by vignetting's factor, and the warp alone,
/// reading the input.
const TILED_FLAGS: [(&str, u32, u32); 4] = [
    ("every correction", ALL_BITS, CORRECT),
    ("the warp alone", DISTORTION | TCA, CORRECT),
    ("every correction in distort mode", ALL_BITS, DISTORT),
    ("the warp alone in distort mode", DISTORTION | TCA, DISTORT),
];

/// Every correction's bits, distortion, TCA and vignetting.
const ALL_BITS: u32 = DISTORTION | TCA | VIGNETTING;

/// Each tile's render, both passes from its region of the input, which the geometry
/// gives with the bounds in hand, equals the untiled render's window bit for bit: every
/// position and factor comes from absolute coordinates. Over every lens, both sizes, the
/// two settings in both modes, two pipe scales and tile grids off the workgroup's.
#[test]
fn a_tiled_render_equals_the_untiled_one() {
    let mut compared = 0;
    for lens in &LENSFUN_LENSES {
        for size in SIZES {
            let image = ImageContext::full(size[0], size[1]);
            for (what, flags, mode) in TILED_FLAGS {
                let params = lensfun_in(lens, 1.1, flags, mode);
                let geometry = lens::Lens.geometry(&params, &image).unwrap();
                for scale in [1.0, 0.5] {
                    let extent = stage(size, scale);
                    let scaled = extent.scaled;
                    let whole = [0, 0, scaled[0], scaled[1]];
                    let stage_pixels = noise(scaled[0] * scaled[1], 0x7e57 + size[0]);
                    let bounds = geometry.input_region(&extent, whole);
                    let untiled = render(
                        &params,
                        &image,
                        Place {
                            input: bounds,
                            bounds,
                            output: whole,
                            scale,
                        },
                        &windowed(&stage_pixels, scaled[0], bounds),
                    )
                    .output;
                    for tile_size in TILE_GRIDS {
                        for tile in tiles(scaled, tile_size) {
                            let region = geometry.tile_region(&extent, tile, bounds);
                            let place = Place {
                                input: region,
                                bounds,
                                output: tile,
                                scale,
                            };
                            let input = windowed(&stage_pixels, scaled[0], region);
                            let tiled = render(&params, &image, place, &input).output;
                            assert!(
                                tiled == windowed(&untiled, scaled[0], tile),
                                "{}, {what}, {size:?}, scale {scale}, tile {tile:?} of \
                                 {tile_size:?}, its region {region:?} in {bounds:?}",
                                lens.name
                            );
                            compared += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(compared > 1000, "{compared}");
}

/// Every tap of a tile's pixels lies in the tile's region: the untiled render, from the
/// bounds with every pixel outside the tile's region set to 10³⁰, gives the tile's pixels
/// as the clean untiled render does, bit for bit. Over three lenses, both settings in both
/// modes, two pipe scales and the tile grids.
#[test]
fn a_tiles_pixels_read_only_its_region() {
    const POISON: [f32; 4] = [1e30; 4];
    let size = SIZES[0];
    let image = ImageContext::full(size[0], size[1]);
    let mut compared = 0;
    for lens in [&LENSFUN_LENSES[1], &LENSFUN_LENSES[4], &LENSFUN_LENSES[7]] {
        for (what, flags, mode) in TILED_FLAGS {
            let params = lensfun_in(lens, 1.0, flags, mode);
            let geometry = lens::Lens.geometry(&params, &image).unwrap();
            for scale in [1.0, 0.5] {
                let extent = stage(size, scale);
                let scaled = extent.scaled;
                let whole = [0, 0, scaled[0], scaled[1]];
                let bounds = geometry.input_region(&extent, whole);
                let place = Place {
                    input: bounds,
                    bounds,
                    output: whole,
                    scale,
                };
                let clean = noise(bounds[2] * bounds[3], 0xb0b);
                let untiled = render(&params, &image, place, &clean).output;
                for tile_size in TILE_GRIDS {
                    for tile in tiles(scaled, tile_size) {
                        let [rx, ry, rw, rh] = geometry.tile_region(&extent, tile, bounds);
                        let poisoned: Vec<[f32; 4]> = (0..bounds[3])
                            .flat_map(|j| (0..bounds[2]).map(move |i| (i, j)))
                            .zip(&clean)
                            .map(|((i, j), pixel)| {
                                let [x, y] = [bounds[0] + i, bounds[1] + j];
                                let inside =
                                    (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y);
                                if inside { *pixel } else { POISON }
                            })
                            .collect();
                        let read = render(&params, &image, place, &poisoned).output;
                        assert!(
                            windowed(&read, scaled[0], tile) == windowed(&untiled, scaled[0], tile),
                            "{}, {what}, scale {scale}, tile {tile:?} of {tile_size:?}: a tap \
                             outside its region [{rx}, {ry}, {rw}, {rh}]",
                            lens.name
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    assert!(compared > 100, "{compared}");
}

/// Where darktable copies, with no camera, so no crop factor, the input is left as it
/// is, and with the manual vignette on only its gain is applied, bit for bit as the only
/// manual vignette method applies it.
#[test]
fn where_darktable_copies_only_the_manual_vignette_is_left() {
    let size = SIZES[1];
    let image = ImageContext::full(size[0], size[1]);
    let pixels = noise(size[0] * size[1], 0xc0);
    let mut no_camera = lensfun_params(&LENSFUN_LENSES[7], &[]);
    no_camera.set("camera", Value::Text(String::new()));
    let no_camera = lens::SCHEMA.resolve(&no_camera).unwrap();
    assert!(committed(&no_camera, &image).copies());
    let copied = render(&no_camera, &image, Place::whole(size), &pixels);
    assert!(copied.passes.is_empty());
    assert!(copied.output == pixels);
    let gained = render(
        &vignetted(&no_camera, MANUAL_VIGNETTE),
        &image,
        Place::whole(size),
        &pixels,
    );
    assert_eq!(gained.passes, ["lensfun_vignette"]);
    let only = render(
        &only_vignette(MANUAL_VIGNETTE),
        &image,
        Place::whole(size),
        &pixels,
    );
    assert_eq!(only.passes, ["vignette"]);
    assert!(gained.output == only.output);
    assert!(gained.output != pixels);
}

/// Zero, negative and very bright values, every correction on, at image scales 0.5 and
/// 2, give a finite output and derivatives of 0 in both derivative modes, in correct mode
/// and distort mode alike; a negative value vignetted stays negative where it is not
/// resampled.
#[test]
fn finite_for_zero_negative_and_bright_input() {
    let gpu = gpu();
    let size = SIZES[0];
    let image = ImageContext::full(size[0], size[1]);
    let pixels: Vec<[f32; 4]> = (0..size[0] * size[1])
        .map(|k| match k % 5 {
            0 => [0.0; 4],
            1 => [-1e3, -0.5, -1e-30, 1.0],
            2 => [1e6, 3e5, 1e4, 1.0],
            3 => [1e-30, 0.0, 1e6, 0.0],
            _ => [0.25, 0.5, 0.75, 1.0],
        })
        .collect();
    let ones = vec![[1.0; 4]; pixels.len()];
    for lens in &LENSFUN_LENSES {
        for (mode_name, mode) in MODES {
            for scale in [0.5, 2.0] {
                let params = vignetted(&lensfun_in(lens, scale, ALL_BITS, mode), MANUAL_VIGNETTE);
                let rendered = render(&params, &image, Place::whole(size), &pixels);
                assert_eq!(rendered.passes, ["lensfun_vignette", "lensfun_main"]);
                assert!(
                    rendered.output.iter().flatten().all(|v| v.is_finite()),
                    "{}, {mode_name}, scale {scale}: output not finite",
                    lens.name
                );
                for kernel in [&gpu.backward, &gpu.forward] {
                    let derivative = derivative(kernel, &rendered, &ones);
                    assert!(
                        derivative.iter().all(|pixel| *pixel == [0.0; 4]),
                        "{}, {mode_name}, scale {scale}: a derivative",
                        lens.name
                    );
                }
            }
            // Vignetting alone keeps a negative value's sign.
            let params = lensfun_in(lens, 1.0, VIGNETTING, mode);
            let rendered = render(&params, &image, Place::whole(size), &pixels);
            for (out, pixel) in rendered.output.iter().zip(&pixels) {
                for c in 0..3 {
                    assert!(out[c].is_finite(), "{}, {mode_name}", lens.name);
                    assert!(
                        pixel[c] >= 0.0 || out[c] <= 0.0,
                        "{}, {mode_name}",
                        lens.name
                    );
                }
            }
        }
    }
}

/// The engine plans both passes, binds the scratch between them as `prepare` says, and
/// runs the derivative entry points bound as `lensfun_main`: its render equals this
/// file's bit for bit, in correct mode and distort mode, and both derivative modes give
/// 0, no slot being a Lensfun parameter.
#[test]
fn the_engine_runs_both_passes_with_derivatives_of_zero() {
    let gpu = gpu();
    let size = SIZES[1];
    let pixels = noise(size[0] * size[1], 0xe9);
    let image = ImageContext::full(size[0], size[1]);
    let lumix = &LENSFUN_LENSES[7];
    let g12 = &LENSFUN_LENSES[4];
    for (params, passes) in [
        (
            lensfun(lumix, 1.0, ALL_BITS),
            ["lensfun_vignette", "lensfun_main"].as_slice(),
        ),
        (lensfun(lumix, 1.1, DISTORTION | TCA), &["lensfun_main"]),
        (lensfun(g12, 1.0, ALL_BITS), &["lensfun_main"]),
        (lensfun(lumix, 1.0, VIGNETTING), &["lensfun_vignette"]),
        (lensfun_in(lumix, 1.1, ALL_BITS, DISTORT), &["lensfun_main"]),
        (
            vignetted(&lensfun_in(lumix, 1.0, ALL_BITS, DISTORT), MANUAL_VIGNETTE),
            &["lensfun_vignette", "lensfun_main"],
        ),
        (
            lensfun_in(lumix, 1.0, VIGNETTING, DISTORT),
            &["lensfun_vignette"],
        ),
    ] {
        let input = GpuImage::upload(&gpu.context, size[0], size[1], &pixels).unwrap();
        let instances = [Instance {
            operation: &Lens,
            params: params.clone(),
            number: 0,
            second_slot: false,
        }];
        let plan = pipeline::plan(
            &instances,
            &image,
            input.desc(),
            Pipe::Export,
            &Limits::NONE,
        )
        .unwrap();
        let mut engine = pollster::block_on(Pipeline::new(&gpu.context, plan, input)).unwrap();
        engine.render(&gpu.context).unwrap();
        let output = engine.output().download(&gpu.context).unwrap();
        let whole = [0, 0, size[0], size[1]];
        let bounds = lens::Lens
            .geometry(&params, &image)
            .map_or(whole, |geometry| {
                geometry.input_region(&stage(size, 1.0), whole)
            });
        let place = Place {
            input: bounds,
            bounds,
            output: whole,
            scale: 1.0,
        };
        let rendered = render(&params, &image, place, &windowed(&pixels, size[0], bounds));
        assert_eq!(rendered.passes, passes);
        assert!(output == rendered.output, "{passes:?}: the render");
        assert!(output != pixels, "{passes:?}: the correction");
        let weights = noise(size[0] * size[1], 0x3a);
        let out = GpuImage::new(&gpu.context, size[0], size[1]);
        for mode in [Derivative::Backward, Derivative::ForwardDiff] {
            let given = GpuImage::upload(&gpu.context, size[0], size[1], &weights).unwrap();
            pollster::block_on(engine.derivative(&gpu.context, mode, &given, &out)).unwrap();
            let derivatives = out.download(&gpu.context).unwrap();
            assert!(
                derivatives.iter().all(|pixel| *pixel == [0.0; 4]),
                "{passes:?}: {mode:?}"
            );
        }
    }
}

/// The Lensfun method's notes through the planner are the same in every pipe (decision
/// 171): an export and its tiles, at full resolution and resampled to half, and the
/// viewport fitted at scale 1 and at half, over odd sizes and every state of the Lumix's
/// that gives a note, on a photo whose camera applied its shading compensation and one
/// whose did not. Where the render copies and runs no pass, the plan leaves the instance
/// out and keeps its notes; where it renders, they are its planned operation's, once
/// however many tiles.
#[test]
fn the_notes_are_the_same_in_every_pipe() {
    use apertrust_engine::pipeline::{Plan, Resample};
    use apertrust_op_lens::testing::photo;

    let lumix = &LENSFUN_LENSES[7];
    let named = |camera: &str, lens: &str| {
        let mut params = lensfun_params(lumix, &[]);
        for (param, value) in [("camera", camera), ("lens", lens)] {
            if value != "-" {
                params.set(param, Value::Text(value.to_owned()));
            }
        }
        lens::SCHEMA.resolve(&params).unwrap()
    };
    let shading = "shading_overcorrected";
    // The parameters, whether the camera compensated shading, and the notes.
    let cases = [
        ("found", named("-", "-"), false, &[][..]),
        ("found, compensated", named("-", "-"), true, &[shading]),
        (
            "no camera named",
            named("", "-"),
            false,
            &["camera_not_detected"],
        ),
        (
            "no camera named, the manual vignette",
            vignetted(&named("", "-"), MANUAL_VIGNETTE),
            false,
            &["camera_not_detected"],
        ),
        (
            "no camera found, compensated",
            named("No such camera", "-"),
            true,
            &["camera_not_found", shading],
        ),
        (
            "no lens named",
            named("-", ""),
            true,
            &["lens_not_detected"],
        ),
        (
            "no lens found, the manual vignette",
            vignetted(&named("-", "no such lens at all"), MANUAL_VIGNETTE),
            false,
            &["lens_not_found"],
        ),
    ];
    let noted = |plan: &Plan| -> Vec<(&'static str, u32, &'static str)> {
        (plan.notes().into_iter())
            .map(|(operation, instance, note)| (operation, instance, note.id))
            .collect()
    };
    let mut planned = 0;
    for (size, grid) in [([600, 400], [128, 96]), (SIZES[0], [37, 29])] {
        let half = Resample {
            output: size.map(|side| side / 2),
            scale: 0.5,
            finalscale: false,
        };
        let mut pipes = vec![
            (Pipe::Export, 1.0),
            (Pipe::Resampled(half), 0.5),
            (
                Pipe::Viewport {
                    width: size[0],
                    height: size[1],
                },
                1.0,
            ),
            (
                Pipe::Viewport {
                    width: half.output[0],
                    height: half.output[1],
                },
                0.5,
            ),
        ];
        for region in tiles(size, grid) {
            pipes.push((
                Pipe::Tile {
                    region,
                    resample: None,
                },
                1.0,
            ));
        }
        for region in tiles(half.output, grid) {
            pipes.push((
                Pipe::Tile {
                    region,
                    resample: Some(half),
                },
                0.5,
            ));
        }
        let input = ImageDesc::rgba(size[0], size[1]);
        for (state, params, compensated, ids) in &cases {
            let mut image = photo(size, None, false);
            image.camera.as_mut().unwrap().shading_compensation = *compensated;
            let instances = [Instance {
                operation: &Lens,
                params: params.clone(),
                number: 0,
                second_slot: false,
            }];
            let expected: Vec<_> = ids.iter().map(|id| ("lens", 0, *id)).collect();
            for (pipe, scale) in &pipes {
                let what = format!("{size:?}, {state}, {pipe:?}");
                let plan = pipeline::plan(&instances, &image, input, *pipe, &Limits::NONE)
                    .unwrap_or_else(|error| panic!("{what}: {error}"));
                assert_eq!(noted(&plan), expected, "{what}");
                let lenses: Vec<_> = (plan.operations.iter())
                    .filter(|op| op.id == "lens")
                    .collect();
                // Left out where it runs no pass, its notes then the plan's own.
                assert_eq!(lenses.is_empty(), !plan.left_out_notes.is_empty(), "{what}");
                for op in lenses {
                    assert_eq!(
                        op.notes.iter().map(|note| note.id).collect::<Vec<_>>(),
                        *ids
                    );
                    assert!(
                        (op.scale - scale).abs() < 0.02,
                        "{what}: scale {}",
                        op.scale
                    );
                }
                planned += 1;
            }
        }
    }
    assert!(planned > 100, "{planned}");
}
