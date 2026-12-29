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

//! The Lensfun method's projections on a GPU adapter (`docs/ports/lens-lensfun.md`,
//! Tests): `lensfun_main`'s positions through lensfun's twenty projection maps are
//! `apertrust-lensfun`'s `ApplySubpixelGeometryDistortion`; a channel whose position
//! lensfun gives as NaN or an infinity is 0 where darktable's NaN checks are on, but for at
//! most 500 where lensfun's passes f32's largest value on one axis alone, which lie at an
//! edge (234 of 193,788 on the M4); a tiled render equals the untiled one bit for bit and a
//! tile's pixels read only its region; and a target other than the lens's own projects even
//! with no correction asked for.
//! Over a table of lenses of every projection, the database's and the synthetic ones of
//! `crates/lensfun/tests/fixtures/synthetic.xml` for the three it holds no lens of, each
//! to every target darktable offers, at scales that carry the frame past each map's
//! domain.

use apertrust_color::interpolation::Interpolator;
use apertrust_lensfun::{CoordMap, Database, Modifier, STAND_IN};
use apertrust_op_lens::lensfun::{self as lf, pipe_size};
use apertrust_op_lens::testing::{LensfunLens, PROJECTED, Projected, lensfun_params};
use apertrust_op_lens::{CORRECT, DISTORT, LensfunGeometry};

use super::*;

/// The parameters of `lens` to `target` at image scale `scale`, distortion and TCA on,
/// devignetting off so `lensfun_main` reads the input.
fn params(lens: &LensfunLens, target: u32, scale: f32) -> ParamValues {
    params_in(lens, target, scale, CORRECT)
}

/// [`params`] in `mode`, correct or distort.
fn params_in(lens: &LensfunLens, target: u32, scale: f32, mode: u32) -> ParamValues {
    lensfun_params(
        lens,
        &[
            ("target_geom", Value::Choice(target)),
            ("scale", Value::Float(scale)),
            (
                "modify_flags",
                Value::Choice(modify_flags_of(DISTORTION | TCA)),
            ),
            ("inverse", Value::Choice(mode)),
        ],
    )
}

/// The render of `params` from `database`.
fn render_from(
    database: &'static Database,
    params: &ParamValues,
    image: &ImageContext,
    place: Place,
    pixels: &[[f32; 4]],
) -> Render {
    render_with(
        |context, desc| lf::prepare_with(Ok(database), params, context, desc).unwrap(),
        image,
        place,
        pixels,
    )
}

/// The maps of `params` from `database`, as `lensfun::geometry` gives them from the
/// shipped one.
fn geometry_from(
    database: &'static Database,
    params: &ParamValues,
    image: &ImageContext,
) -> LensfunGeometry {
    LensfunGeometry {
        committed: lf::commit(database, params, image),
        interpolator: Interpolator::Bicubic,
    }
}

/// Whether lensfun's first map of a conversion through equirectangular gives a stand-in
/// for infinity at `(x, y)` other than its constant ones, `StereographicERect`'s for the
/// longitude alone, on two points of a circle, where its second map is noise the kernel
/// does not restate: it keeps the stand-in (`docs/ports/lens-lensfun.md`, Deliberate
/// differences).
fn far_through_erect(modifier: &Modifier, x: f32, y: f32) -> bool {
    let mut point = [
        (f64::from(x) * modifier.norm_scale - modifier.center_x) as f32,
        (f64::from(y) * modifier.norm_scale - modifier.center_y) as f32,
    ];
    let maps = modifier.coord_maps();
    for (k, callback) in maps.iter().enumerate() {
        point = callback.map.apply(point);
        let next_projects = maps
            .get(k + 1)
            .is_some_and(|next| matches!(next.map, CoordMap::Geometry { .. }));
        if matches!(callback.map, CoordMap::Geometry { .. })
            && next_projects
            && point.iter().any(|v| v.abs() >= 1e15)
            && point != [STAND_IN; 2]
            && point != [0.0, STAND_IN]
        {
            return true;
        }
    }
    false
}

/// The value the coordinate images start from, so that a channel written 0 stands apart
/// from every position.
const OFFSET: f32 = 16.0;

/// How far in pixels lensfun's position may lie for the kernel's to be compared with it:
/// beyond, a point has passed a pole of a projection, where lensfun's trigonometry in
/// double gives a number with no image at it, then overflows f32 or not by its rounding.
const FAR: f32 = 1e20;

/// The least and greatest of lensfun's position of channel `c` along `axis`, relative to
/// `bounds` and clamped into them, at `(x, y)` and at its four neighbours a sixty-fourth of
/// a pixel away: the whole bounds where one of them lies past [`FAR`].
fn spread(
    modifier: &Modifier,
    x: f32,
    y: f32,
    c: usize,
    axis: usize,
    bounds: [u32; 4],
) -> [f32; 2] {
    const H: f32 = 1.0 / 64.0;
    let last = bounds[axis + 2] as f32 - 1.0;
    let mut range = [f32::MAX, f32::MIN];
    for (dx, dy) in [(0.0, 0.0), (-H, 0.0), (H, 0.0), (0.0, -H), (0.0, H)] {
        let position = modifier
            .apply_subpixel_geometry_distortion(x + dx, y + dy)
            .unwrap()[c];
        if !position.iter().all(|v| v.abs() < FAR) {
            return [0.0, last];
        }
        let v = (position[axis] - bounds[axis] as f32).clamp(0.0, last);
        range = [range[0].min(v), range[1].max(v)];
    }
    range
}

/// What the position test counts.
#[derive(Default)]
struct Counts {
    compared: usize,
    clamped: usize,
    /// Channels lensfun gives no finite position under the NaN checks.
    not_finite: usize,
    /// Of those, the kernel's channels not black.
    kept: usize,
    /// Channels lensfun gives no finite position with the NaN checks off.
    unchecked: usize,
    /// The kernel's black channels.
    black: usize,
    skipped: usize,
    far: usize,
    /// Channels past [`FAR`] black where lensfun's position is finite.
    far_black: usize,
    jumps: usize,
    /// Windows read from the box of their taps, not the geometry's region, and the
    /// largest box's bytes ([`lensfun_input`]).
    tight: usize,
    tight_bytes: u64,
    /// Windows whose taps the adapter cannot bind, which the engine refuses too, and their
    /// channels, none of them compared.
    refused: (usize, usize),
    /// Each render's worst miss, with where.
    misses: Vec<(f32, String)>,
}

/// Through bicubic taps, which reproduce a linear function, a coordinate image gives the
/// position each channel samples wherever its taps lie inside the bounds: each channel's
/// is lensfun's `ApplySubpixelGeometryDistortion` at the pipe's size, distortion and TCA on,
/// within `tolerance` pixels; where lensfun's lies well past an edge of the bounds, the
/// edge's pixel; where lensfun gives NaN or an infinity, 0 with darktable's NaN checks on,
/// but an edge's pixel, counted, where it passes f32's largest value on one axis alone, and
/// the bounds' last column and row with them off, which none of the table's settings gives.
/// The coordinates are relative to the bounds' corner and start at [`OFFSET`].
#[expect(
    clippy::too_many_arguments,
    reason = "the table's coordinates, one each"
)]
fn positions_match(
    case: &Projected,
    target: u32,
    scale: f32,
    mode: u32,
    size: [u32; 2],
    pipe: f32,
    tolerance: f32,
    counts: &mut Counts,
) {
    let database = case.source.database();
    let image = ImageContext::full(size[0], size[1]);
    let params = params_in(&case.lens, target, scale, mode);
    let committed = lf::commit(database, &params, &image);
    assert!(!committed.copies(), "{}: found", case.lens.name);
    let checks = committed.nan_checks();
    let geometry = geometry_from(database, &params, &image);
    let extent = stage(size, pipe);
    let scaled = extent.scaled;
    let (modifier, _) = committed.modifier(pipe_size(pipe, size), false).unwrap();
    let outputs = if size[0] < 1000 {
        vec![[0, 0, scaled[0], scaled[1]]]
    } else {
        vec![
            [0, 0, 48, 40],
            [scaled[0] / 2 - 24, scaled[1] / 2 - 20, 48, 40],
            [scaled[0] - 48, scaled[1] / 3, 48, 40],
        ]
    };
    let name = format!(
        "{} to {target}, scale {scale}, mode {mode}, {size:?} at {pipe}",
        case.lens.name
    );
    let mut local = (0.0f32, String::new());
    for output in outputs {
        let bounds = geometry.input_region(&extent, output);
        let Some(input) = lensfun_input(&modifier, output, bounds, &mut counts.refused) else {
            continue;
        };
        if input != bounds {
            counts.tight += 1;
            counts.tight_bytes = counts
                .tight_bytes
                .max(u64::from(input[2]) * u64::from(input[3]) * 16);
        }
        let place = Place {
            input,
            bounds,
            output,
            scale: pipe,
        };
        let ramp = |value: fn(u32, u32) -> f32, origin: u32| {
            coordinates(input, value)
                .into_iter()
                .map(|[v, _, _, a]| {
                    let v = v - origin as f32 + OFFSET;
                    [v, v, v, a]
                })
                .collect::<Vec<_>>()
        };
        let ramps = [
            ramp(|x, _| x as f32, bounds[0]),
            ramp(|_, y| y as f32, bounds[1]),
        ];
        let rendered = ramps.map(|ramp| {
            let rendered = render_from(database, &params, &image, place, &ramp);
            assert_eq!(rendered.passes, ["lensfun_main"], "{name}");
            rendered.output
        });
        for (k, (xs, ys)) in rendered[0].iter().zip(&rendered[1]).enumerate() {
            counts.black += (0..3).filter(|&c| [xs[c], ys[c]] == [0.0; 2]).count();
            let at = [
                output[0] + k as u32 % output[2],
                output[1] + k as u32 / output[2],
            ];
            let (x, y) = (at[0] as f32, at[1] as f32);
            if far_through_erect(&modifier, x, y) {
                // The kernel keeps the stand-in, past every edge: black, or at an edge.
                let last = [bounds[2] as f32 - 1.0, bounds[3] as f32 - 1.0];
                for c in 0..3 {
                    let gpu = [xs[c], ys[c]];
                    let edge = (0..2).any(|axis| [0.0, last[axis]].contains(&(gpu[axis] - OFFSET)));
                    assert!(
                        (gpu == [0.0; 2] && checks) || edge,
                        "{name}, pixel {at:?}, channel {c}: {gpu:?} for a stand-in"
                    );
                }
                counts.skipped += 1;
                continue;
            }
            let positions = modifier.apply_subpixel_geometry_distortion(x, y).unwrap();
            for (c, position) in positions.iter().enumerate() {
                let gpu = [xs[c], ys[c]];
                let last = [bounds[2] as f32 - 1.0, bounds[3] as f32 - 1.0];
                if !position.iter().all(|v| v.abs() < FAR) {
                    // Past `FAR`, lensfun's own position is the noise of its arithmetic at
                    // a pole, where every direction meets: the kernel's too lies past the
                    // frame, its channel black or at an edge.
                    counts.far += 1;
                    let black = gpu == [0.0; 2];
                    let edge = (0..2).any(|axis| [0.0, last[axis]].contains(&(gpu[axis] - OFFSET)));
                    assert!(
                        (black && checks) || edge,
                        "{name}, pixel {at:?}, channel {c}: {gpu:?} for lensfun's {position:?}"
                    );
                    if position.iter().all(|v| v.is_finite()) {
                        counts.far_black += usize::from(black);
                    } else if !checks {
                        counts.unchecked += 1;
                        assert_eq!(gpu, last.map(|v| v + OFFSET), "{name}, pixel {at:?}");
                    } else {
                        // Under the NaN checks the channel is black, but where lensfun's
                        // position passes f32's largest value on one axis alone, the other
                        // past 10³⁵, and the kernel's arithmetic stays finite: there it
                        // lies at an edge, as above, and is counted.
                        counts.not_finite += 1;
                        if !black {
                            let one_axis = position[0].is_finite() != position[1].is_finite();
                            assert!(
                                one_axis
                                    && position.iter().all(|v| v.is_infinite() || v.abs() > 1e35),
                                "{name}, pixel {at:?}, channel {c}: {gpu:?} for lensfun's \
                                 {position:?} under the NaN checks"
                            );
                            counts.kept += 1;
                        }
                    }
                    continue;
                }
                for axis in 0..2 {
                    let cpu = position[axis] - bounds[axis] as f32;
                    let side = bounds[axis + 2] as f32;
                    let expected = if (1.01..side - 3.01).contains(&cpu) {
                        counts.compared += 1;
                        cpu
                    } else if cpu < -1.0 || cpu > side + 1.0 {
                        counts.clamped += 1;
                        cpu.clamp(0.0, last[axis])
                    } else {
                        continue;
                    };
                    let got = gpu[axis] - OFFSET;
                    let miss = (got - expected).abs();
                    if miss >= tolerance {
                        // Where lensfun's position jumps for an input moved by a sixty-fourth
                        // of a pixel, at a pole or on a centre line past one, where the
                        // side a point lands on is the sign of a rounding residue, the
                        // kernel's need only lie among the jump's clamped ends.
                        let [lo, hi] = spread(&modifier, x, y, c, axis, bounds);
                        assert!(
                            hi - lo > 1.0 && (lo - tolerance..=hi + tolerance).contains(&got),
                            "{name}, pixel {at:?}, channel {c}, axis {axis}: {got} against \
                             lensfun's {expected} in the bounds {bounds:?}, its neighbours' \
                             [{lo}, {hi}]"
                        );
                        counts.jumps += 1;
                        continue;
                    }
                    if miss > local.0 {
                        local = (
                            miss,
                            format!(
                                "{name}, pixel {at:?}, channel {c}, axis {axis}: {got} against \
                                 {expected}, lensfun's {position:?}"
                            ),
                        );
                    }
                }
            }
        }
    }
    counts.misses.push(local);
}

/// The kernel's positions through every projection are lensfun's, over every lens type
/// to every target darktable offers, at two image scales, on a small photo whole and a
/// 6000 × 4000 one at its corner, centre and edge, at pipe scales 1 and 0.5 for the small
/// one and 1 and 0.25 for the large.
#[test]
fn the_kernels_projected_positions_are_lensfuns() {
    let mut counts = Counts::default();
    for case in &PROJECTED {
        for target in case.targets() {
            for scale in case.scales {
                for (size, pipe) in [
                    ([301, 199], 1.0),
                    ([301, 199], 0.5),
                    ([6000, 4000], 1.0),
                    ([6000, 4000], 0.25),
                ] {
                    positions_match(case, target, scale, CORRECT, size, pipe, 0.02, &mut counts);
                }
            }
        }
    }
    eprintln!(
        "projected positions: {} compared, {} clamped, {} where lensfun's jumps, {} past \
         {FAR:e}, {} of them black where lensfun's is finite; {} not finite under the NaN \
         checks, {} of them not black, and {} with the checks off; {} black channels, {} \
         pixels skipped; {} windows from the box of their taps, the largest {} bytes; {} \
         windows of {} channels refused",
        counts.compared,
        counts.clamped,
        counts.jumps,
        counts.far,
        counts.far_black,
        counts.not_finite,
        counts.kept,
        counts.unchecked,
        counts.black,
        counts.skipped,
        counts.tight,
        counts.tight_bytes,
        counts.refused.0,
        counts.refused.1,
    );
    counts.misses.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (miss, at) in counts.misses.iter().take(5) {
        eprintln!("{miss}: {at}");
    }
    assert!(counts.compared > 100_000, "{}", counts.compared);
    // Every window's taps bind on an adapter of 128 MiB, as lavapipe's.
    assert_eq!(counts.refused, (0, 0), "windows refused");
    assert!(counts.not_finite > 0, "no position past a map's domain");
    // On the M4, of the 193,788 channels not finite, 193,554 are infinite on both axes and
    // black; 234, infinite on one axis and past 10³⁶ on the other, are not black, all the
    // Distagon's to orthographic at image scale 0.45 beside the vertical centre line. None
    // past `FAR` is black where lensfun's position is finite. The bounds leave about twice
    // the first, and a thousandth of the channels past `FAR`, to GPUs that round otherwise.
    assert!(
        counts.kept <= 500,
        "{} not finite but not black",
        counts.kept
    );
    assert!(
        counts.far_black <= counts.far / 1000,
        "{} of {} black past {FAR:e}",
        counts.far_black,
        counts.far
    );
    assert!(counts.black > 0, "no channel black");
}

/// In distort mode the kernel's positions through every projection are lensfun's too,
/// over the same table, its Newton iterations in f32 where lensfun's run in double.
#[test]
fn the_kernels_projected_positions_are_lensfuns_in_distort_mode() {
    let mut counts = Counts::default();
    for case in &PROJECTED {
        for target in case.targets() {
            for scale in case.scales {
                for (size, pipe) in [
                    ([301, 199], 1.0),
                    ([301, 199], 0.5),
                    ([6000, 4000], 1.0),
                    ([6000, 4000], 0.25),
                ] {
                    positions_match(case, target, scale, DISTORT, size, pipe, 0.02, &mut counts);
                }
            }
        }
    }
    eprintln!(
        "projected positions in distort mode: {} compared, {} clamped, {} where lensfun's \
         jumps, {} past {FAR:e}, {} of them black where lensfun's is finite; {} not finite \
         under the NaN checks, {} of them not black, and {} with the checks off; {} black \
         channels, {} pixels skipped; {} windows from the box of their taps, the largest {} \
         bytes; {} windows of {} channels refused",
        counts.compared,
        counts.clamped,
        counts.jumps,
        counts.far,
        counts.far_black,
        counts.not_finite,
        counts.kept,
        counts.unchecked,
        counts.black,
        counts.skipped,
        counts.tight,
        counts.tight_bytes,
        counts.refused.0,
        counts.refused.1,
    );
    counts.misses.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (miss, at) in counts.misses.iter().take(5) {
        eprintln!("{miss}: {at}");
    }
    assert!(counts.compared > 100_000, "{}", counts.compared);
    // Where the adapter binds less than the 6000 × 4000 frame, 128 MiB on lavapipe, the
    // EF 8-15mm's equisolid to rectilinear at pipe scale 1, image scales 1 and 0.5, is
    // refused at the frame's corner: rectilinear's tangent changes sign past 90° from the
    // axis, so the corner window's taps lie at both ends of the frame, clamped, and the
    // box of them is the frame. Its channels are all clamped, none compared, so such an
    // adapter compares the same positions.
    assert!(
        counts.refused.0 <= 2,
        "{} windows refused",
        counts.refused.0
    );
}

/// The lenses and targets the tile tests take: every lens type to one other target, and
/// the rectilinear and fisheye lenses each to a radial target and to a non-radial one,
/// whose tiles' regions are the bounds, at an image scale that keeps the frame inside the
/// maps' domains and one that carries it past them.
const TILED: [(usize, u32); 10] = [
    (0, 2),
    (0, 4),
    (1, 1),
    (1, 3),
    (2, 1),
    (3, 5),
    (4, 2),
    (5, 6),
    (6, 8),
    (7, 7),
];

/// Each tile's render, from its region of the input the geometry gives with the bounds in
/// hand, equals the untiled render's window bit for bit, black channels among them: every
/// position comes from absolute coordinates. Over the tiled lenses to their targets, two
/// image scales, both small sizes at pipe scales 1 and 0.5 and a 6000 × 4000 frame at
/// 0.125, and tile grids off the workgroup's.
#[test]
fn a_tiled_render_equals_the_untiled_one() {
    let mut compared = 0;
    for (index, target) in TILED {
        let case = &PROJECTED[index];
        let database = case.source.database();
        for scale in case.scales {
            let params = params(&case.lens, target, scale);
            for (size, pipe) in [(SIZES[0], 1.0), (SIZES[1], 0.5), ([6000, 4000], 0.125)] {
                let image = ImageContext::full(size[0], size[1]);
                let geometry = geometry_from(database, &params, &image);
                let extent = stage(size, pipe);
                let scaled = extent.scaled;
                let whole = [0, 0, scaled[0], scaled[1]];
                let stage_pixels = noise(scaled[0] * scaled[1], 0x9e0 + size[0]);
                let bounds = geometry.input_region(&extent, whole);
                let untiled = render_from(
                    database,
                    &params,
                    &image,
                    Place {
                        input: bounds,
                        bounds,
                        output: whole,
                        scale: pipe,
                    },
                    &windowed(&stage_pixels, scaled[0], bounds),
                )
                .output;
                let grids: &[[u32; 2]] = if size[0] > 1000 {
                    &[[96, 80], [127, 1000]]
                } else {
                    &TILE_GRIDS
                };
                for &grid in grids {
                    for tile in tiles(scaled, grid) {
                        let region = geometry.tile_region(&extent, tile, bounds);
                        let place = Place {
                            input: region,
                            bounds,
                            output: tile,
                            scale: pipe,
                        };
                        let input = windowed(&stage_pixels, scaled[0], region);
                        let tiled = render_from(database, &params, &image, place, &input).output;
                        assert!(
                            tiled == windowed(&untiled, scaled[0], tile),
                            "{} to {target}, scale {scale}, {size:?} at {pipe}, tile {tile:?} \
                             of {grid:?}, its region {region:?} in {bounds:?}",
                            case.lens.name
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    assert!(compared > 1000, "{compared}");
}

/// Every tap of a tile's pixels lies in the tile's region: the untiled render, from the
/// bounds with every pixel outside the tile's region set to 10³⁰, gives the tile's pixels
/// as the clean untiled render does, bit for bit. Over the tiled lenses to their targets,
/// two image scales, pipe scales 1 and 0.5 and the tile grids; where the lens's projection
/// and the target's are both radial, the regions are smaller than the bounds, so the test
/// tells.
#[test]
fn a_tiles_pixels_read_only_its_region() {
    const POISON: [f32; 4] = [1e30; 4];
    let size = SIZES[0];
    let image = ImageContext::full(size[0], size[1]);
    let mut compared = 0;
    let mut smaller = 0;
    for (index, target) in TILED {
        let case = &PROJECTED[index];
        let database = case.source.database();
        for scale in case.scales {
            let params = params(&case.lens, target, scale);
            let geometry = geometry_from(database, &params, &image);
            for pipe in [1.0, 0.5] {
                let extent = stage(size, pipe);
                let scaled = extent.scaled;
                let whole = [0, 0, scaled[0], scaled[1]];
                let bounds = geometry.input_region(&extent, whole);
                let place = Place {
                    input: bounds,
                    bounds,
                    output: whole,
                    scale: pipe,
                };
                let clean = noise(bounds[2] * bounds[3], 0xb0c);
                let untiled = render_from(database, &params, &image, place, &clean).output;
                for grid in TILE_GRIDS {
                    for tile in tiles(scaled, grid) {
                        let region = geometry.tile_region(&extent, tile, bounds);
                        let [rx, ry, rw, rh] = region;
                        smaller += usize::from(region != bounds);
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
                        let read = render_from(database, &params, &image, place, &poisoned).output;
                        assert!(
                            windowed(&read, scaled[0], tile) == windowed(&untiled, scaled[0], tile),
                            "{} to {target}, scale {scale}, at {pipe}, tile {tile:?} of {grid:?}: \
                             a tap outside its region {region:?}",
                            case.lens.name
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    assert!(compared > 1000, "{compared}");
    assert!(
        smaller > compared / 4,
        "{smaller} of {compared} regions smaller than the bounds"
    );
}

/// A target other than the lens's own projects even with no correction asked for, as
/// darktable's modifier does: with `modify_flags` none, the kernel's positions are the
/// projection alone, lensfun's within the positions' tolerance; and with the target the
/// lens's own and no correction, the plan has no pass. Over every lens type.
#[test]
fn a_projection_alone_still_moves_the_pixels() {
    let size = SIZES[0];
    let image = ImageContext::full(size[0], size[1]);
    let whole = [0, 0, size[0], size[1]];
    for case in &PROJECTED {
        let database = case.source.database();
        let target = case.targets().next().unwrap();
        let none = |target: u32| {
            lensfun_params(
                &case.lens,
                &[
                    ("target_geom", Value::Choice(target)),
                    ("modify_flags", Value::Choice(modify_flags_of(0))),
                ],
            )
        };
        let params = none(target);
        let committed = lf::commit(database, &params, &image);
        let (modifier, _) = committed
            .modifier([size[0] as f32, size[1] as f32], false)
            .unwrap();
        assert!(
            modifier
                .coord_maps()
                .iter()
                .all(|callback| matches!(callback.map, CoordMap::Geometry { .. })),
            "{}: {:?}",
            case.lens.name,
            modifier.coord_maps()
        );
        let xs: Vec<[f32; 4]> = coordinates(whole, |x, _| x as f32)
            .into_iter()
            .map(|[v, _, _, a]| [v + OFFSET, v + OFFSET, v + OFFSET, a])
            .collect();
        let rendered = render_from(database, &params, &image, Place::whole(size), &xs);
        assert_eq!(rendered.passes, ["lensfun_main"], "{}", case.lens.name);
        let mut compared = 0;
        for (k, pixel) in rendered.output.iter().enumerate() {
            let at = [k as u32 % size[0], k as u32 / size[0]];
            let position = modifier
                .apply_subpixel_geometry_distortion(at[0] as f32, at[1] as f32)
                .unwrap()[1];
            if (1.01..size[0] as f32 - 3.01).contains(&position[0])
                && position[1].is_finite()
                && position[1].abs() < FAR
            {
                assert!(
                    (pixel[1] - OFFSET - position[0]).abs() < 0.02,
                    "{}, pixel {at:?}: {} against lensfun's {position:?}",
                    case.lens.name,
                    pixel[1] - OFFSET
                );
                compared += 1;
            }
        }
        assert!(compared > 1000, "{}: {compared}", case.lens.name);
        let params = none(case.lens.target_geom);
        assert!(!lf::commit(database, &params, &image).nan_checks());
        let pixels = noise(size[0] * size[1], 0x0e);
        let copied = render_from(database, &params, &image, Place::whole(size), &pixels);
        assert!(
            copied.passes.is_empty(),
            "{}: {:?}",
            case.lens.name,
            copied.passes
        );
        assert!(copied.output == pixels, "{}", case.lens.name);
    }
}
/// Zero, negative and very bright values through every lens type to every target, at
/// the image scale that carries the frame past the maps' domains, give a finite output:
/// a position past a domain is black or clamped, never NaN.
#[test]
fn finite_for_zero_negative_and_bright_input() {
    let size = SIZES[1];
    let image = ImageContext::full(size[0], size[1]);
    let pixels: Vec<[f32; 4]> = (0..size[0] * size[1])
        .map(|k| match k % 4 {
            0 => [0.0; 4],
            1 => [-1e3, -0.5, -1e-30, 1.0],
            2 => [1e6, 3e5, 1e4, 1.0],
            _ => [0.25, 0.5, 0.75, 1.0],
        })
        .collect();
    for case in &PROJECTED {
        for target in case.targets() {
            let scale = case.scales[1];
            let params = params(&case.lens, target, scale);
            let rendered = render_from(
                case.source.database(),
                &params,
                &image,
                Place::whole(size),
                &pixels,
            );
            assert!(
                rendered.output.iter().flatten().all(|v| v.is_finite()),
                "{} to {target}, scale {scale}: output not finite",
                case.lens.name
            );
        }
    }
}
