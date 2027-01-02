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

mod drag_freeze;
mod drag_memory;
mod notes;
mod reuse;

use apertrust_plugin::{
    Binding, Checkerboard, Domain, Extent, Geometry, ImageContext, Kernel, Kind, Manifest,
    NotPorted, Note, Operation, OperationView, Param, ParamValues, Pass, PassKind, PrepareError,
    Prepared, Schema, Scratch, Slot, Stage, Strips, Unavailable, Value,
};

use super::chunks::{Timed, Unit, units, untimed_alone};
use super::*;
use crate::testing::gpu;

/// A pass is named with its operation where its entry point names it, and the same
/// pass of each viewport tile is added up, so the lines add up by operation.
#[test]
fn pass_lines_name_each_pass_with_its_operation() {
    let passes = [
        ("rawprepare", 0.9),
        ("rcd_step_1", 2.3),
        ("rcd_step_2", 1.0),
        ("downscale", 0.5),
        ("rcd_step_1", 2.0),
        ("rcd_step_2", 1.3),
        ("downscale", 0.8),
        ("agx", 3.7),
    ];
    let operations = [
        "rawprepare",
        "demosaic",
        "demosaic",
        "downscale",
        "demosaic",
        "demosaic",
        "downscale",
        "agx",
    ];
    assert_eq!(
        pass_lines(&passes, &operations),
        [
            "pass rawprepare: 0.9 ms",
            "pass demosaic rcd_step_1: 4.3 ms (2×)",
            "pass demosaic rcd_step_2: 2.3 ms (2×)",
            "pass downscale: 1.3 ms (2×)",
            "pass agx: 3.7 ms",
        ]
    );
}

/// The passes' times `chunks` sums, by their chunk.
fn sums(times: &[Option<f64>], chunks: &[Range<usize>]) -> Vec<f64> {
    let time = |pass: usize| times[pass].unwrap_or(f64::NAN);
    chunks
        .iter()
        .map(|chunk| chunk.clone().map(time).sum())
        .collect()
}

/// Each chunk of several passes stays within the bound, filled in order: a pass that
/// would take a chunk past it starts the next.
#[test]
fn chunks_stay_within_the_bound_but_for_a_single_pass() {
    let times = [3.0, 4.0, 5.0, 2.0, 9.0, 1.5, 0.5, 11.5].map(Some);
    let cut = chunks(&times, 12.0);
    assert_eq!(cut, [0..3, 3..5, 5..7, 7..8]);
    assert_eq!(sums(&times, &cut), [12.0, 11.0, 2.0, 11.5]);
    // A pass longer than the bound is a chunk of its own, and the passes round it
    // chunks of their own too.
    let times = [2.0, 1.0, 20.0, 2.0, 12.5, 3.0].map(Some);
    assert_eq!(chunks(&times, 12.0), [0..2, 2..3, 3..4, 4..5, 5..6]);
}

/// A pass with no time yet, as in a new plan's first render or on a device without
/// timestamp queries, is a chunk of its own; so is one whose time is NaN.
#[test]
fn a_pass_with_no_time_is_a_chunk_of_its_own() {
    let times = [
        Some(1.0),
        Some(1.0),
        None,
        Some(1.0),
        Some(f64::NAN),
        Some(2.0),
    ];
    assert_eq!(chunks(&times, 12.0), [0..2, 2..3, 3..4, 4..5, 5..6]);
    let first = [None; 4];
    assert_eq!(chunks(&first, 12.0), [0..1, 1..2, 2..3, 3..4]);
}

/// A render within the bound is one chunk, one submission, as before; no passes, no
/// chunks.
#[test]
fn a_render_within_the_bound_is_one_chunk() {
    let times = [0.4, 2.0, 1.1, 0.0, 3.5].map(Some);
    assert_eq!(chunks(&times, CHUNK_BOUND), vec![0..5]);
    assert_eq!(chunks(&times, 7.5), vec![0..5]);
    assert!(chunks(&[], CHUNK_BOUND).is_empty());
}

/// Whatever the times and the bound, every pass is in exactly one chunk, the chunks
/// in order, each but a single pass within the bound.
#[test]
fn every_pass_is_in_exactly_one_chunk_in_order() {
    // A fixed pseudo-random sequence, a pass in seven with no time.
    let mut state = 0x9e37_79b9_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for bound in [0.0, 0.5, 4.0, CHUNK_BOUND, 100.0] {
        for len in 0..40 {
            let times: Vec<Option<f64>> = (0..len)
                .map(|_| {
                    let n = next();
                    (n % 7 != 0).then(|| f64::from(n % 2000) / 100.0)
                })
                .collect();
            let cut = chunks(&times, bound);
            let passes: Vec<usize> = cut.iter().flat_map(Clone::clone).collect();
            assert_eq!(
                passes,
                (0..len).collect::<Vec<_>>(),
                "{times:?} within {bound}"
            );
            assert!(cut.iter().all(|chunk| !chunk.is_empty()));
            for (chunk, sum) in cut.iter().zip(sums(&times, &cut)) {
                assert!(chunk.len() == 1 || sum <= bound, "{chunk:?} of {times:?}");
            }
        }
    }
}

/// A pass past the bound is cut into as few row strips as keep each within it by its
/// share of the rows, whole granules each but the last, at most [`MOST_STRIPS`] or a
/// strip a granule; one that cannot pass the bound, or has rows for one strip only,
/// stays whole (decision 112).
#[test]
fn a_pass_past_the_bound_is_cut_into_row_strips_within_it() {
    // Its time, the bound, its rows of invocations and their granularity.
    let cut = [
        (44.0, 12.0, 6336, 1),
        (13.0, 12.0, 6335, 1),
        (17.9, 12.0, 2112, 1),
        (27.5, 12.0, 1584, 16),
        (40.0, 4.0, 6336, 1),
        (12.5, 12.0, 33, 16),
        (1000.0, 12.0, 6336, 1),
        (100.0, 12.0, 40, 16),
        (0.1, 0.0, 9, 1),
    ];
    for (time, bound, rows, granularity) in cut {
        let strips = strip_rows(Some(time), bound, rows, granularity);
        let case = format!("{time} ms within {bound} over {rows} rows of {granularity}");
        assert!(strips.len() > 1, "{case}: {strips:?}");
        // In order, every row once, each starting on a granule.
        let mut next = 0;
        for &[first, count] in &strips {
            assert_eq!(first, next, "{case}: {strips:?}");
            assert_eq!(first % granularity, 0, "{case}: {strips:?}");
            assert!(count > 0, "{case}: {strips:?}");
            next = first + count;
        }
        assert_eq!(next, rows, "{case}: {strips:?}");
        // Each within the bound by its share, but where the strips can be no more.
        let most = rows.div_ceil(granularity).min(MOST_STRIPS) as usize;
        assert!(strips.len() <= most, "{case}: {strips:?}");
        let share = |count: u32| time * f64::from(count) / f64::from(rows);
        if strips.len() < most {
            assert!(
                strips.iter().all(|&[_, count]| share(count) <= bound),
                "{case}: {strips:?}"
            );
        }
    }
    assert_eq!(
        strip_rows(Some(44.0), 12.0, 6336, 1),
        [[0, 1584], [1584, 1584], [3168, 1584], [4752, 1584]]
    );
    // Two strips of 32 rows would take 12.1 ms each.
    assert_eq!(
        strip_rows(Some(12.5), 12.0, 33, 16),
        [[0, 16], [16, 16], [32, 1]]
    );
    assert_eq!(strip_rows(Some(1000.0), 12.0, 6336, 1).len(), 16);

    // Whole: no time, a NaN, within the bound, one granule, no rows.
    let whole = [
        (None, 12.0, 6336, 1),
        (Some(f64::NAN), 12.0, 6336, 1),
        (Some(12.0), 12.0, 6336, 1),
        (Some(3.0), 12.0, 6336, 1),
        (Some(0.0), 0.0, 6336, 1),
        (Some(100.0), 12.0, 16, 16),
        (Some(100.0), 12.0, 1, 1),
        (Some(100.0), 12.0, 0, 1),
    ];
    for (time, bound, rows, granularity) in whole {
        let strips = strip_rows(time, bound, rows, granularity);
        assert!(strips.is_empty(), "{time:?} within {bound}: {strips:?}");
    }
}

/// The step of a white balance drag on a 61 MP raw, by the M4's times: the raw stage's
/// passes, which take row strips (a pass's rows and their granularity), then passes that
/// take none, one with no time yet.
fn raw_drag() -> Vec<Timed> {
    let cut = |time, rows, granularity| Timed {
        time: Some(time),
        rows: Some([rows, granularity]),
    };
    let whole = |time| Timed {
        time: Some(time),
        rows: None,
    };
    vec![
        cut(6.1, 6336, 1),
        cut(7.2, 6336, 1),
        cut(9.5, 2112, 1),
        cut(17.9, 2112, 1),
        cut(6.7, 1584, 16),
        whole(0.05),
        cut(13.7, 6336, 1),
        whole(24.2),
        whole(28.3),
        whole(40.7),
        Timed {
            time: None,
            rows: Some([6336, 1]),
        },
        whole(10.9),
        whole(1.3),
        whole(1.4),
    ]
}

/// Cut into units within each bound, then into chunks, a render's every chunk stays within
/// the bound, but for one pass that takes no strips, one with no time, and a strip of one
/// cut into as many as it can be; every pass that can be cut past the bound is, in order,
/// its strips covering its rows (decision 112).
#[test]
fn no_chunk_passes_the_bound_but_a_pass_that_stays_whole() {
    let passes = raw_drag();
    for bound in [CHUNK_BOUND, 4.0, 2.0, 0.5] {
        let (units, times) = units(&passes, bound, usize::MAX);
        assert_eq!(units.len(), times.len());
        // Every pass in order, whole or in strips over all its rows.
        for (at, pass) in passes.iter().enumerate() {
            let own: Vec<Unit> = units.iter().copied().filter(|u| u.at == at).collect();
            let past = pass.time.is_some_and(|time| time > bound);
            match pass.rows.filter(|_| past) {
                Some([rows, _]) => {
                    let strips: Vec<[u32; 2]> = own.iter().map(|u| u.strip.unwrap().rows).collect();
                    assert_eq!(strips.first().map(|s| s[0]), Some(0), "pass {at}");
                    let covered: u32 = strips.iter().map(|s| s[1]).sum();
                    assert_eq!(covered, rows, "pass {at} within {bound}");
                    assert!(own.len() > 1, "pass {at} within {bound}: {own:?}");
                }
                None => assert_eq!(own, [Unit { at, strip: None }], "pass {at}"),
            }
        }
        let places: Vec<usize> = units.iter().map(|unit| unit.at).collect();
        assert!(places.is_sorted(), "{places:?}");
        for chunk in chunks(&times, bound) {
            let sum: f64 = times[chunk.clone()]
                .iter()
                .map(|t| t.unwrap_or(f64::NAN))
                .sum();
            if sum <= bound {
                continue;
            }
            assert_eq!(chunk.len(), 1, "{chunk:?} within {bound}: {sum} ms");
            let unit = units[chunk.start];
            let pass = passes[unit.at];
            let most = |[rows, granularity]: [u32; 2]| {
                rows.div_ceil(granularity).min(MOST_STRIPS) as usize
            };
            let stays = match unit.strip {
                None => pass.rows.is_none() || pass.time.is_none(),
                Some(cut) => pass.rows.is_some_and(|rows| cut.of == most(rows)),
            };
            assert!(stays, "{unit:?} within {bound}: {sum} ms");
        }
    }
}

/// An export's renders of the 7R V's 61 MP raw through the colour equalizer, by the M4's
/// times, each pass whether it has a time yet, its time or the one its size gives it, and
/// where it takes row strips its rows and their granularity: the operations before the
/// tiles, the raw stage over the whole image, run once, so with no times; a tile of 1024
/// rendered before, timed; and the last tile of the equalizer's first round, its guided
/// filter's whole-image passes, line passes of one invocation a row, which take no strips
/// and whose sizes say a thousandth of their times, with none yet.
fn an_export_s_renders() -> [Vec<(bool, Timed)>; 3] {
    let groups = |width: u64, height: u64| width.div_ceil(16) * height.div_ceil(16);
    let untimed = |[width, height]: [u32; 2], granularity| {
        let time = Some(untimed_ms(groups(width.into(), height.into())));
        (
            false,
            Timed {
                time,
                rows: Some([height, granularity]),
            },
        )
    };
    let timed = |time| {
        (
            true,
            Timed {
                time: Some(time),
                rows: None,
            },
        )
    };
    let line = |lines: u64| {
        let time = Some(untimed_ms(groups(16, lines.div_ceil(16))));
        (false, Timed { time, rows: None })
    };
    let raw_stage = vec![
        untimed([9504, 6336], 1),
        untimed([9504, 6336], 1),
        untimed([3168, 2112], 1),
        untimed([3168, 2112], 1),
        untimed([2376, 1584], 16),
        (
            false,
            Timed {
                time: Some(untimed_ms(1)),
                rows: None,
            },
        ),
        untimed([9504, 6336], 1),
    ];
    let tile = [
        0.1, 0.6, 0.4, 0.3, 0.5, 0.4, 0.3, 0.6, 0.6, 0.5, 0.2, 0.4, 0.3, 0.3, 0.4, 0.2,
    ]
    .map(timed)
    .to_vec();
    let mut whole_image: Vec<(bool, Timed)> = tile.clone();
    whole_image.extend((0..36).flat_map(|_| [line(9504), line(6336)]));
    whole_image.extend([line(2112), line(9504), line(6336)]);
    [raw_stage, tile, whole_image]
}

/// Under [`Chunking::Measured`], an export's on a 61 MP raw, every chunk of several units
/// stays within the bound, its units all timed, and every unit of a pass with no time yet
/// is a chunk alone, those the bound passes by their sizes cut into row strips where they
/// take them; so no submission of an export runs the guided filter's whole-image passes
/// together, as one of 1.7 s did on the M4, nor groups them by their sizes, as one of
/// 486 ms did (decision 112).
#[test]
fn an_export_s_chunks_stay_within_the_bound_but_for_a_unit_alone() {
    for (render, passes) in an_export_s_renders().into_iter().enumerate() {
        let (timed, passes): (Vec<bool>, Vec<Timed>) = passes.into_iter().unzip();
        let (units, mut times) = units(&passes, CHUNK_BOUND, usize::MAX);
        untimed_alone(&units, &mut times, &timed);
        let chunks = chunks(&times, CHUNK_BOUND);
        for (chunk, sum) in chunks.iter().zip(sums(&times, &chunks)) {
            let own: Vec<Unit> = units[chunk.clone()].to_vec();
            if own.len() > 1 {
                assert!(sum <= CHUNK_BOUND, "render {render}, {chunk:?}: {sum} ms");
                // Each unit of a pass with no time yet alone, the line passes among them.
                assert!(
                    own.iter().all(|unit| timed[unit.at]),
                    "render {render}, {chunk:?}"
                );
            }
        }
        for (at, pass) in passes.iter().enumerate() {
            let cut = units.iter().filter(|unit| unit.at == at).count();
            let past = pass.time.is_some_and(|time| time > CHUNK_BOUND);
            match (timed[at], pass.rows) {
                (false, Some(_)) if past => assert!(cut > 1, "render {render}, pass {at}"),
                _ => assert!(cut <= 1 || past, "render {render}, pass {at}: {cut}"),
            }
        }
    }
    // The tile, timed, is one chunk.
    let [_, tile, _] = an_export_s_renders();
    let (timed, tile): (Vec<bool>, Vec<Timed>) = tile.into_iter().unzip();
    let (units, mut times) = units(&tile, CHUNK_BOUND, usize::MAX);
    untimed_alone(&units, &mut times, &timed);
    assert_eq!(chunks(&times, CHUNK_BOUND).len(), 1);
}

/// A pass whose dispatches change size keeps its last time scaled by their workgroups
/// under a bound: under [`Chunking::Measured`], as an export's tile at the 7R V's right
/// edge, 288 of 1024 wide, does after a whole one, and under [`Chunking::Bounded`], as the
/// live frame's step of a rotation drag does as its held frame grows. In one submission it
/// has no time until it runs again, and none from no workgroups (decision 112).
#[test]
fn a_resized_pass_keeps_its_time_scaled_under_a_bound() {
    let (before, after) = (64 * 64, 18 * 64);
    for chunking in [
        Chunking::Measured(CHUNK_BOUND),
        Chunking::Bounded(CHUNK_BOUND),
    ] {
        let resized = |time| chunking.resized_time(time, before, after);
        assert_eq!(resized(Some(20.0)), Some(5.625), "{chunking:?}");
        assert_eq!(resized(None), None, "{chunking:?}");
        assert_eq!(chunking.resized_time(Some(0.5), 0, after), None);
    }
    let whole = Chunking::Whole.resized_time(Some(0.5), before, after);
    assert_eq!(whole, None);
}

/// A step of a rotation drag with the Colour equalizer's guided filter, by the Radeon
/// 780M's times at 1680 × 1528 (#2194): its held frame grows a few pixels a step, so
/// every pass's dispatches change size. Its line passes, the guide's recursive blurs, one
/// invocation a line each, keep their times scaled, so the live frame's chunks of the
/// step, taking the time its size gives each pass that has none, stay within the bound
/// at the step's own times. By their sizes alone the blurs would be a fiftieth of their
/// times, and the guide's first chunk would take the twelve after `guide_init`, about
/// 20 ms.
#[test]
fn a_geometry_drag_s_resized_passes_stay_within_the_bound() {
    let groups =
        |[width, height]: [u32; 2]| u64::from(width.div_ceil(16)) * u64::from(height.div_ceil(16));
    // Each pass's time and its invocations at a held frame's size: the frame's pixels, or
    // a line pass's, a column pass's one a column, a row pass's one in 16 dispatch rows a
    // group of 32 rows.
    type Size = fn([u32; 2]) -> [u32; 2];
    let frame: Size = |size| size;
    let columns: Size = |[width, _]| [16, width.div_ceil(16)];
    let rows: Size = |[_, height]| [16, 16 * height.div_ceil(32)];
    let pixels = |times: &[f64]| times.iter().map(|&ms| (ms, frame)).collect::<Vec<_>>();
    let blurs = |count| [(1.3, columns), (1.85, rows)].repeat(count);
    // From Rotate and Perspective to output colour, the guide's blurs after `guide_init`
    // and `guide_coefficients`.
    let step = [
        pixels(&[1.4, 0.9, 0.9, 0.9, 0.9, 1.5, 1.3, 1.2, 1.1, 0.7, 1.7]),
        blurs(6),
        pixels(&[0.3, 2.0]),
        blurs(3),
        pixels(&[1.5, 1.4, 0.9, 0.9]),
    ]
    .concat();
    let (last, next) = ([1680, 1120], [1688, 1153]);
    let planned: Vec<Timed> = (step.iter())
        .map(|&(ms, size)| {
            let (before, after) = (groups(size(last)), groups(size(next)));
            let time = Chunking::Bounded(CHUNK_BOUND).resized_time(Some(ms), before, after);
            Timed {
                time: time.or_else(|| Some(untimed_ms(after))),
                rows: None,
            }
        })
        .collect();
    // The step's own times, its passes' at the new size.
    let taken: Vec<Option<f64>> = (step.iter())
        .map(|&(ms, size)| Some(ms * groups(size(next)) as f64 / groups(size(last)) as f64))
        .collect();
    let (units, times) = units(&planned, CHUNK_BOUND, usize::MAX);
    assert_eq!(units.len(), step.len(), "no pass in strips");
    let cut = chunks(&times, CHUNK_BOUND);
    assert!(cut.len() > 1, "{cut:?}");
    for (chunk, sum) in cut.iter().zip(sums(&taken, &cut)) {
        assert!(sum <= CHUNK_BOUND, "{chunk:?}: {sum} ms");
    }
}

/// A resized pass's time scaled down is floored at the time its new size gives it with no
/// time ([`untimed_ms`]), as a pass's fixed cost does not shrink with its tile, so an edge
/// tile's chunks are cut by no less; the floor never passes the time measured at the
/// larger size, and a time scaled up, or scaled above the floor, keeps its scale
/// (decision 112).
#[test]
fn a_resized_pass_s_time_is_floored_at_its_untimed_estimate() {
    let measured = Chunking::Measured(CHUNK_BOUND);
    let (whole, edge) = (64 * 64, 18 * 64);
    let floor = untimed_ms(edge);
    // 2 ms scaled to the edge is 0.5625, below the 1.18 its size gives it.
    assert_eq!(measured.resized_time(Some(2.0), whole, edge), Some(floor));
    // A pass faster than the estimate keeps no more than it took at the larger size.
    assert_eq!(measured.resized_time(Some(0.5), whole, edge), Some(0.5));
    // Above the floor, and scaled up, the time keeps its scale.
    assert_eq!(measured.resized_time(Some(20.0), whole, edge), Some(5.625));
    assert_eq!(
        measured.resized_time(Some(0.5), edge, whole),
        Some(0.5 * 64.0 / 18.0)
    );
}

/// Where the timer has too few slots for every pass's strips, the passes are cut in order
/// while their strips fit, a slot a unit, and those after stay whole; a pass that cannot
/// fit stays whole while a later one with fewer strips is cut (decision 112).
#[test]
fn passes_are_cut_while_their_strips_fit_the_timer_s_slots() {
    let passes = raw_drag();
    let (all, _) = units(&passes, 0.5, usize::MAX);
    for slots in [
        passes.len(),
        passes.len() + 3,
        passes.len() + 20,
        all.len() - 1,
        all.len(),
    ] {
        let (units, times) = units(&passes, 0.5, slots);
        assert_eq!(units.len(), times.len());
        assert!(
            units.len() <= slots,
            "{} units in {slots} slots",
            units.len()
        );
        // Every pass once at least, in order, each cut as it is with room for all or whole.
        for (at, _) in passes.iter().enumerate() {
            let own: Vec<Unit> = units.iter().copied().filter(|u| u.at == at).collect();
            let unbounded: Vec<Unit> = all.iter().copied().filter(|u| u.at == at).collect();
            assert!(
                own == unbounded || own == [Unit { at, strip: None }],
                "pass {at} in {slots} slots: {own:?}"
            );
        }
        // A pass left whole was one whose strips did not fit.
        let cut = |units: &[Unit]| units.iter().filter(|u| u.strip.is_some()).count();
        if slots >= all.len() {
            assert_eq!(units, all);
        } else {
            assert!(cut(&units) < cut(&all), "{slots} slots");
        }
    }
    // With no room beyond a slot a pass, nothing is cut.
    assert_eq!(
        units(&passes, 0.5, passes.len()).0,
        Unit::whole(passes.len())
    );
}

/// Plans as [`super::plan`] does on a GPU that binds anything.
fn plan(
    instances: &[Instance],
    image: &ImageContext,
    input: ImageDesc,
    pipe: Pipe,
) -> Result<Plan, PlanError> {
    super::plan(instances, image, input, pipe, &Limits::NONE)
}

/// An operation with a place, one parameter, and whatever output, passes and scratch
/// buffers a test gives it.
struct Fake {
    manifest: &'static Manifest,
    output: Option<ImageDesc>,
    /// Writes RGBA of the size of the pipe's region, as demosaic does.
    demosaics: bool,
    passes: Vec<Pass>,
    scratch: Vec<Scratch>,
    /// A scratch buffer of this many bytes for each pixel of its input, after
    /// `scratch`, as demosaic's planes are.
    scratch_per_pixel: Option<u32>,
    image_default: Option<f32>,
    /// What it answers to `tiles_whole_image_passes`.
    tiles: bool,
    /// What it answers to `whole_image_at_full_resolution`: where the viewport gives
    /// it the full-resolution image, it estimates from it as haze removal does.
    estimates: bool,
    /// What `prepare` refuses with, if it refuses.
    refuses: Option<PrepareError>,
    /// The notes `prepare` gives with its passes (decision 171).
    notes: Vec<Note>,
    /// Runs no pass and keeps its input, as an operation with nothing to do with its
    /// parameters, which the plan leaves out.
    copies: bool,
}

static KERNEL: Kernel = Kernel {
    name: "fake",
    wgsl: "",
    derivatives: false,
};

static SCHEMA: Schema = Schema {
    version: 1,
    params: &[Param {
        name: "amount",
        kind: Kind::Float {
            default: 0.0,
            min: -1.0,
            max: 1.0,
        },
    }],
};

impl Operation for Fake {
    fn manifest(&self) -> &'static Manifest {
        self.manifest
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    fn defaults(&self, _: &ImageContext) -> ParamValues {
        let mut values = SCHEMA.defaults();
        if let Some(amount) = self.image_default {
            values.set("amount", Value::Float(amount));
        }
        values
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        if let Some(refusal) = &self.refuses {
            return Err(refusal.clone());
        }
        let amount = params.float("amount").to_le_bytes().to_vec();
        let mut prepared = Prepared::per_pixel(input, amount, Vec::new());
        if let Some(output) = self.output {
            prepared.output = output;
        }
        if self.demosaics {
            // The region of a declared image at the sensor's corner.
            let [x, y, width, height] = image.region;
            prepared.output = ImageDesc {
                width,
                height,
                format: Format::Rgba,
                sensor_origin: [x, y],
                ..*input
            };
        }
        if !self.passes.is_empty() {
            prepared.passes = self.passes.clone();
        }
        prepared.scratch = self.scratch.clone();
        if let Some(bytes) = self.scratch_per_pixel {
            prepared.scratch.push(Scratch::per_pixel(input, bytes));
        }
        if let (true, Some(full)) = (self.estimates, image.full_resolution) {
            (prepared.passes, prepared.scratch) = estimate(&full, input);
        }
        if self.copies {
            prepared.passes.clear();
        }
        prepared.notes = self.notes.clone();
        Ok(prepared)
    }

    fn tiles_whole_image_passes(&self, _: &ParamValues) -> bool {
        self.tiles
    }

    fn whole_image_at_full_resolution(&self, _: &ParamValues) -> bool {
        self.estimates
    }
}

/// Haze removal's shape in the viewport (decision 15): an estimate from the
/// full-resolution image `full` into scratch 0, combined into scratch 1 by one
/// workgroup, filtered at full resolution, then downscaled into scratch 2 at the
/// viewport's size, `input`'s, and `main` reading that and the statistic.
fn estimate(full: &ImageDesc, input: &ImageDesc) -> (Vec<Pass>, Vec<Scratch>) {
    let pass = |entry_point, size, bindings: &[(u32, Resource)]| Pass {
        entry_point,
        kind: PassKind::Reduction,
        bindings: [(2, Resource::Uniforms)]
            .iter()
            .chain(bindings)
            .map(|&(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size: Some(size),
        ..Pass::per_pixel(Vec::new(), Vec::new())
    };
    let full_size = [full.width, full.height];
    let passes = vec![
        pass(
            "estimate",
            full_size,
            &[(16, Resource::FullResolution), (10, Resource::Scratch(0))],
        ),
        pass(
            "combine",
            [16, 16],
            &[(10, Resource::Scratch(0)), (11, Resource::Scratch(1))],
        ),
        pass(
            "filter",
            full_size,
            &[(16, Resource::FullResolution), (10, Resource::Scratch(0))],
        ),
        pass(
            "plane_downscale",
            [input.width, input.height],
            &[(10, Resource::Scratch(0)), (17, Resource::Scratch(2))],
        ),
        Pass {
            bindings: [
                (0, Resource::Input),
                (1, Resource::Output),
                (2, Resource::Uniforms),
                (10, Resource::Scratch(2)),
                (11, Resource::Scratch(1)),
            ]
            .iter()
            .map(|&(binding, resource)| Binding::new(binding, resource))
            .collect(),
            ..Pass::per_pixel(Vec::new(), Vec::new())
        },
    ];
    let scratch = vec![
        Scratch::per_pixel(full, 4),
        Scratch::new(64),
        Scratch::per_pixel(input, 4),
    ];
    (passes, scratch)
}

fn fake(id: &'static str, stage: Stage, order: f32) -> Fake {
    Fake {
        // Leaked, so it can be 'static as the trait asks; tests can afford it.
        manifest: Box::leak(Box::new(Manifest {
            id,
            version: 1,
            slot: Slot { stage, order },
            second_slot: None,
            domain: Domain::Scene,
            layers: true,
            differentiable: true,
            radius: 0,
            default_enabled: true,
            photo_mode_views: &[],
            views: &[],
            readouts: &[],
            provenance: None,
            notes: &[],
        })),
        output: None,
        demosaics: false,
        passes: Vec::new(),
        scratch: Vec::new(),
        scratch_per_pixel: None,
        image_default: None,
        tiles: false,
        estimates: false,
        refuses: None,
        notes: Vec::new(),
        copies: false,
    }
}

fn instance(operation: &dyn Operation) -> Instance<'_> {
    Instance {
        operation,
        params: ParamValues::new(),
        number: 0,
        second_slot: false,
    }
}

const RGBA: ImageDesc = ImageDesc::rgba(4, 4);

fn image() -> ImageContext {
    ImageContext::full(4, 4)
}

#[test]
fn operations_run_in_slot_order_and_alternate_buffers() {
    let tone = fake("tone", Stage::WorkingSpace, 45.5);
    let exposure = fake("exposure", Stage::CameraRgb, 21.0);
    let colour = fake("colour", Stage::WorkingSpace, 28.5);
    let plan = plan(
        &[instance(&tone), instance(&exposure), instance(&colour)],
        &image(),
        RGBA,
        Pipe::Export,
    )
    .unwrap();
    let order: Vec<_> = plan.operations.iter().map(|op| op.id).collect();
    assert_eq!(order, ["exposure", "colour", "tone"]);
    let buffers: Vec<_> = plan
        .operations
        .iter()
        .map(|op| (op.input, op.output))
        .collect();
    assert_eq!(
        buffers,
        [
            (Buffer::Input, Buffer::Work(0)),
            (Buffer::Work(0), Buffer::Work(1)),
            (Buffer::Work(1), Buffer::Work(0)),
        ]
    );
    assert_eq!(plan.output(), (Buffer::Work(0), RGBA));
    assert_eq!(plan.work, [RGBA, RGBA]);
}

/// A View shown alone shows its operation's output: the operations after it are left out
/// but those that move pixels, as darktable's pass-through display skips every module
/// after the one shown but those that distort (decision 107); a view the rest of the pipe
/// renders, as Colour balance's ranges, another operation's view, or none, leaves every
/// one.
#[test]
fn a_view_shown_alone_leaves_out_the_operations_after_its_own_but_those_that_move_pixels() {
    let operation = |id| apertrust_operations::operation(id).expect("an operation");
    let mut crop = instance(operation("crop"));
    crop.params.set("cx", Value::Float(0.25));
    let instances = [
        instance(operation("colorout")),
        crop,
        instance(operation("toneequal")),
        instance(operation("colorbalancergb")),
        instance(operation("exposure")),
    ];
    let image = ImageContext::full(64, 64);
    let ids = |image: &ImageContext| {
        let planned = plan(&instances, image, ImageDesc::rgba(64, 64), Pipe::Export);
        let planned = planned.expect("a plan");
        (planned.operations.iter())
            .map(|op| op.id)
            .collect::<Vec<_>>()
    };
    // The region crop's window takes of the image first (decision 16).
    let every = [
        "region",
        "exposure",
        "toneequal",
        "crop",
        "colorbalancergb",
        "colorout",
    ];
    assert_eq!(ids(&image), every);
    let shown = |operation: &str, view: &str| ImageContext {
        view: Some(OperationView {
            operation: operation.to_owned(),
            view: view.to_owned(),
            checkerboard: Checkerboard::default(),
        }),
        ..image.clone()
    };
    let zones = ["region", "exposure", "toneequal", "crop"];
    assert_eq!(ids(&shown("toneequal", "zones")), zones);
    assert_eq!(ids(&shown("colorbalancergb", "shadows")), every);
    assert_eq!(ids(&shown("grain", "zones")), every);
}

#[test]
fn an_empty_plan_leaves_the_input() {
    let plan = plan(&[], &image(), RGBA, Pipe::Export).unwrap();
    assert_eq!(plan.output(), (Buffer::Input, RGBA));
    assert!(plan.work.is_empty());
}

#[test]
fn the_raw_stage_changes_size_and_format_and_gets_its_scratch() {
    let sensor = ImageDesc::new(9, 7, Format::Mosaic16);
    let cropped = ImageDesc {
        sensor_origin: [1, 2],
        ..ImageDesc::new(6, 4, Format::Mosaic)
    };
    // The developed image, the stage every RGBA image lies in (decision 16), at the
    // export's scale of 1 (decision 15).
    let rgb = ImageDesc {
        format: Format::Rgba,
        extent: [6, 4],
        scaled_extent: [6, 4],
        ..cropped
    };
    let mut prepare_raw = fake("rawprepare", Stage::Raw, 1.0);
    prepare_raw.output = Some(cropped);
    let mut temperature = fake("temperature", Stage::Raw, 3.0);
    temperature.output = Some(cropped);
    let mut demosaic = fake("demosaic", Stage::Raw, 8.0);
    demosaic.output = Some(rgb);
    demosaic.scratch = vec![Scratch::per_pixel(&rgb, 4); 2];
    demosaic.passes = vec![
        Pass {
            entry_point: "populate",
            kind: PassKind::Spatial { radius: 1 },
            params: Vec::new(),
            tables: Vec::new(),
            bindings: vec![
                Binding::new(0, Resource::Input),
                Binding::new(10, Resource::Scratch(0)),
                Binding::new(11, Resource::Scratch(1)),
            ],
            size: Some([9, 7]),
            strips: None,
            bands: false,
            frozen_in_drag: false,
        },
        Pass {
            entry_point: "write",
            kind: PassKind::PerPixel,
            params: Vec::new(),
            tables: Vec::new(),
            bindings: vec![
                Binding::new(1, Resource::Output),
                Binding::new(10, Resource::Scratch(0)),
            ],
            size: None,
            strips: None,
            bands: false,
            frozen_in_drag: false,
        },
    ];
    let exposure = fake("exposure", Stage::CameraRgb, 21.0);
    let plan = plan(
        &[
            instance(&exposure),
            instance(&demosaic),
            instance(&temperature),
            instance(&prepare_raw),
        ],
        &ImageContext::full(6, 4),
        sensor,
        Pipe::Export,
    )
    .unwrap();

    let ops: Vec<_> = plan
        .operations
        .iter()
        .map(|op| (op.id, op.input, op.output))
        .collect();
    assert_eq!(
        ops,
        [
            ("rawprepare", Buffer::Input, Buffer::Work(0)),
            ("temperature", Buffer::Work(0), Buffer::Work(1)),
            ("demosaic", Buffer::Work(1), Buffer::Work(2)),
            ("exposure", Buffer::Work(2), Buffer::Work(3)),
        ]
    );
    assert_eq!(plan.work, [cropped, cropped, rgb, rgb]);
    assert_eq!(plan.operations[2].scratch, [0, 1]);
    assert_eq!(plan.scratch, [6 * 4 * 4, 6 * 4 * 4]);
    let entry_points: Vec<_> = plan.passes().map(|(_, pass)| pass.entry_point).collect();
    assert_eq!(entry_points, ["main", "main", "populate", "write", "main"]);
}

#[test]
fn each_stage_takes_only_its_own_format() {
    let mosaic = ImageDesc {
        format: Format::Mosaic,
        ..RGBA
    };
    let exposure = fake("exposure", Stage::CameraRgb, 21.0);
    assert!(matches!(
        plan(&[instance(&exposure)], &image(), mosaic, Pipe::Export),
        Err(PlanError::Format {
            operation: "exposure",
            ..
        })
    ));
    let temperature = fake("temperature", Stage::Raw, 3.0);
    assert!(matches!(
        plan(&[instance(&temperature)], &image(), RGBA, Pipe::Export),
        Err(PlanError::Format {
            operation: "temperature",
            ..
        })
    ));
}

#[test]
fn a_pass_may_bind_only_what_its_operation_has() {
    let mut broken = fake("broken", Stage::WorkingSpace, 30.0);
    broken.passes = vec![Pass {
        bindings: vec![Binding::new(10, Resource::Scratch(0))],
        ..Pass::per_pixel(Vec::new(), Vec::new())
    }];
    assert!(matches!(
        plan(&[instance(&broken)], &image(), RGBA, Pipe::Export),
        Err(PlanError::Binding {
            operation: "broken",
            resource: Resource::Scratch(0)
        })
    ));
}

#[test]
fn parameters_resolve_over_the_image_defaults() {
    let mut exposure = fake("exposure", Stage::CameraRgb, 21.0);
    exposure.image_default = Some(0.25);
    let planned = plan(&[instance(&exposure)], &image(), RGBA, Pipe::Export).unwrap();
    assert_eq!(
        planned.operations[0].passes[0].params,
        0.25f32.to_le_bytes()
    );

    let mut set = instance(&exposure);
    set.params.set("amount", Value::Float(0.5));
    let planned = plan(&[set], &image(), RGBA, Pipe::Export).unwrap();
    assert_eq!(planned.operations[0].passes[0].params, 0.5f32.to_le_bytes());

    let mut wrong = instance(&exposure);
    wrong.params.set("amount", Value::Float(2.0));
    assert!(matches!(
        plan(&[wrong], &image(), RGBA, Pipe::Export),
        Err(PlanError::Param {
            operation: "exposure",
            ..
        })
    ));
}

#[test]
fn a_reduction_plans_its_statistic_into_scratch_for_the_passes_after_it() {
    let mosaic = ImageDesc::new(6, 4, Format::Mosaic);
    let mut highlights = fake("highlights", Stage::Raw, 4.0);
    highlights.output = Some(mosaic);
    // Partial sums, then the statistic, then the pass that reads it.
    highlights.scratch = vec![Scratch::new(32), Scratch::new(16)];
    let pass = |entry_point, kind, size, bindings: &[(u32, Resource)]| Pass {
        entry_point,
        kind,
        params: Vec::new(),
        tables: Vec::new(),
        bindings: bindings
            .iter()
            .map(|&(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size,
        strips: None,
        bands: false,
        frozen_in_drag: false,
    };
    highlights.passes = vec![
        pass(
            "partials",
            PassKind::Reduction,
            Some([2, 1]),
            &[(0, Resource::Input), (10, Resource::Scratch(0))],
        ),
        pass(
            "combine",
            PassKind::Reduction,
            Some([1, 1]),
            &[(10, Resource::Scratch(0)), (11, Resource::Scratch(1))],
        ),
        pass(
            "apply",
            PassKind::PerPixel,
            None,
            &[
                (0, Resource::Input),
                (1, Resource::Output),
                (11, Resource::Scratch(1)),
            ],
        ),
    ];
    let plan = plan(
        &[instance(&highlights)],
        &ImageContext::full(6, 4),
        mosaic,
        Pipe::Export,
    )
    .unwrap();
    let passes: Vec<_> = plan
        .passes()
        .map(|(_, pass)| (pass.entry_point, pass.kind))
        .collect();
    assert_eq!(
        passes,
        [
            ("partials", PassKind::Reduction),
            ("combine", PassKind::Reduction),
            ("apply", PassKind::PerPixel),
        ]
    );
    assert_eq!(plan.scratch, [32, 16]);
    assert_eq!(plan.output(), (Buffer::Work(0), mosaic));
}

/// rawprepare and demosaic on a 12×8 sensor, then an operation in camera RGB and
/// one in the working space.
fn raw_chain() -> [Fake; 4] {
    let mosaic = ImageDesc::new(12, 8, Format::Mosaic);
    let mut prepare_raw = fake("rawprepare", Stage::Raw, 1.0);
    prepare_raw.output = Some(mosaic);
    let mut demosaic = fake("demosaic", Stage::Raw, 8.0);
    demosaic.output = Some(ImageDesc {
        format: Format::Rgba,
        ..mosaic
    });
    [
        prepare_raw,
        demosaic,
        fake("exposure", Stage::CameraRgb, 21.0),
        fake("tone", Stage::WorkingSpace, 45.0),
    ]
}

fn plan_raw(chain: &[Fake; 4], pipe: Pipe) -> Plan {
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let sensor = ImageDesc::new(12, 8, Format::Mosaic16);
    plan(&instances, &ImageContext::full(12, 8), sensor, pipe).unwrap()
}

#[test]
fn the_viewport_pipe_downscales_once_where_the_raw_stage_ends() {
    let chain = raw_chain();
    let viewport = plan_raw(
        &chain,
        Pipe::Viewport {
            width: 6,
            height: 6,
        },
    );
    let ids: Vec<_> = viewport.operations.iter().map(|op| op.id).collect();
    assert_eq!(
        ids,
        ["rawprepare", "demosaic", "downscale", "exposure", "tone"]
    );
    let small = ImageDesc {
        width: 6,
        height: 4,
        format: Format::Rgba,
        // A downscale of the whole developed image (decision 16), which is its
        // stage at the viewport's scale (decision 15).
        extent: [12, 8],
        scaled_extent: [6, 4],
        // As every description the planner makes, its own region (decision 25).
        bounds: [0, 0, 6, 4],
        ..ImageDesc::new(12, 8, Format::Mosaic)
    };
    assert_eq!(viewport.operations[2].output_desc, small);
    let scales: Vec<_> = viewport.operations.iter().map(|op| op.scale).collect();
    assert_eq!(scales, [1.0, 1.0, 0.5, 0.5, 0.5]);
    // Demosaic's full-resolution image and its downscale are cache points, which no
    // later operation writes over.
    assert_eq!(viewport.cached, [1, 2]);
    let kept = [viewport.operations[1].output, viewport.operations[2].output];
    assert!(
        viewport.operations[3..]
            .iter()
            .all(|op| !kept.contains(&op.output))
    );
    assert_eq!(viewport.edit_cache, Some(small));

    let export = plan_raw(&chain, Pipe::Export);
    assert!(
        export
            .operations
            .iter()
            .all(|op| op.id != "downscale" && op.scale == 1.0)
    );
    assert!(export.cached.is_empty() && export.edit_cache.is_none());
}

#[test]
fn an_image_that_fits_the_viewport_is_not_downscaled() {
    let chain = raw_chain();
    let viewport = plan_raw(
        &chain,
        Pipe::Viewport {
            width: 100,
            height: 100,
        },
    );
    let ids: Vec<_> = viewport.operations.iter().map(|op| op.id).collect();
    assert_eq!(ids, ["rawprepare", "demosaic", "exposure", "tone"]);
    assert_eq!(viewport.cached, [1]);
    assert!(viewport.operations.iter().all(|op| op.scale == 1.0));
    assert_eq!(
        viewport.edit_cache,
        Some(viewport.operations[1].output_desc)
    );
}

#[test]
fn keys_change_from_the_changed_operation_on() {
    let [a, b, c] = [
        fake("a", Stage::CameraRgb, 21.0),
        fake("b", Stage::WorkingSpace, 30.0),
        fake("c", Stage::WorkingSpace, 45.0),
    ];
    let with_b = |amount| {
        let mut changed = instance(&b);
        changed.params.set("amount", Value::Float(amount));
        plan(
            &[instance(&a), changed, instance(&c)],
            &image(),
            RGBA,
            Pipe::Export,
        )
        .unwrap()
    };
    let keys = |plan: &Plan| plan.operations.iter().map(|op| op.key).collect::<Vec<_>>();
    let (before, after) = (with_b(0.25), with_b(0.5));
    assert_eq!(keys(&before), keys(&with_b(0.25)));
    assert_eq!(keys(&before)[0], keys(&after)[0]);
    assert!(keys(&before)[1] != keys(&after)[1] && keys(&before)[2] != keys(&after)[2]);
    // A changed value keeps the structure, so a pipeline only rewrites uniforms.
    assert!(before.same_shape(&after));
}

/// Two instances of one operation (decision 140) run one after the other at its slot, in
/// their numbers' order whatever the order given, and an instance's key holds its
/// number, so the same parameters at another instance never share a cache entry.
#[test]
fn instances_of_one_operation_run_in_number_order_each_keyed_by_its_number() {
    let [a, b, c] = [
        fake("a", Stage::CameraRgb, 21.0),
        fake("b", Stage::WorkingSpace, 30.0),
        fake("c", Stage::WorkingSpace, 45.0),
    ];
    let b_at = |number, amount| {
        let mut b = instance(&b);
        b.params.set("amount", Value::Float(amount));
        Instance { number, ..b }
    };
    let both = plan(
        &[instance(&c), b_at(1, 0.5), instance(&a), b_at(0, 0.25)],
        &image(),
        RGBA,
        Pipe::Export,
    )
    .unwrap();
    let planned: Vec<_> = (both.operations.iter())
        .map(|op| (op.id, op.instance))
        .collect();
    assert_eq!(planned, [("a", 0), ("b", 0), ("b", 1), ("c", 0)]);
    let keys: Vec<u64> = both.operations.iter().map(|op| op.key).collect();
    assert!(keys[1] != keys[2]);
    // Alone, the same parameters at instance 0 and 1 keep different keys.
    let alone = |number| {
        let plan = plan(&[b_at(number, 0.25)], &image(), RGBA, Pipe::Export).unwrap();
        plan.operations[0].key
    };
    assert_eq!(alone(0), alone(0));
    assert_ne!(alone(0), alone(1));
}

#[test]
fn a_new_viewport_size_keeps_the_shape_and_another_operation_does_not() {
    let chain = raw_chain();
    let small = plan_raw(
        &chain,
        Pipe::Viewport {
            width: 6,
            height: 6,
        },
    );
    let smaller = plan_raw(
        &chain,
        Pipe::Viewport {
            width: 4,
            height: 4,
        },
    );
    assert!(small.same_shape(&smaller));
    let [prepare_raw, demosaic, exposure, _] = &chain;
    let instances = [
        instance(prepare_raw),
        instance(demosaic),
        instance(exposure),
    ];
    let sensor = ImageDesc::new(12, 8, Format::Mosaic16);
    let without_tone = plan(
        &instances,
        &ImageContext::full(12, 8),
        sensor,
        Pipe::Viewport {
            width: 6,
            height: 6,
        },
    )
    .unwrap();
    assert!(!small.same_shape(&without_tone));
}

/// A raw stage whose images are larger than 32 KiB: a crop from a 16-bit mosaic
/// whose rows end inside words, then an operation adding up blocks of four rows per
/// invocation into a partial result per workgroup, combining them, and applying them
/// with a neighbourhood of one.
fn banded_raw_stage() -> ([Fake; 2], ImageDesc, ImageDesc) {
    let sensor = ImageDesc::new(75, 300, Format::Mosaic16);
    let cropped = ImageDesc {
        sensor_origin: [1, 3],
        ..ImageDesc::new(72, 290, Format::Mosaic)
    };
    let mut crop = fake("rawprepare", Stage::Raw, 1.0);
    crop.output = Some(cropped);
    crop.passes = vec![Pass {
        strips: Some(Strips::PER_PIXEL),
        ..Pass::per_pixel(Vec::new(), Vec::new())
    }];
    let mut reduce = fake("highlights", Stage::Raw, 4.0);
    reduce.output = Some(cropped);
    reduce.scratch = vec![Scratch::new(64)];
    let pass = |entry_point, kind, size, strips, bindings: &[(u32, Resource)]| Pass {
        entry_point,
        kind,
        params: Vec::new(),
        tables: Vec::new(),
        bindings: bindings
            .iter()
            .map(|&(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size,
        strips,
        bands: false,
        frozen_in_drag: false,
    };
    reduce.passes = vec![
        pass(
            "sums",
            PassKind::Reduction,
            Some([18, 73]),
            Some(Strips {
                rows: 4,
                granularity: 16,
                halo: 1,
            }),
            &[(0, Resource::Input), (10, Resource::Scratch(0))],
        ),
        pass(
            "combine",
            PassKind::Reduction,
            Some([16, 16]),
            None,
            &[(10, Resource::Scratch(0))],
        ),
        pass(
            "apply",
            PassKind::Spatial { radius: 1 },
            None,
            Some(Strips {
                halo: 1,
                ..Strips::PER_PIXEL
            }),
            &[
                (0, Resource::Input),
                (1, Resource::Output),
                (10, Resource::Scratch(0)),
            ],
        ),
    ];
    ([crop, reduce], sensor, cropped)
}

const SMALL: Limits = Limits {
    binding: 32 << 10,
    buffer: u64::MAX,
    offset_alignment: 256,
    budget: u64::MAX,
    tile_viewport: false,
};

#[test]
fn passes_that_bind_too_much_run_in_row_strips_over_aligned_windows() {
    let ([crop, reduce], sensor, cropped) = banded_raw_stage();
    let instances = [instance(&crop), instance(&reduce)];
    let image = ImageContext::full(72, 290);
    let plan = super::plan(&instances, &image, sensor, Pipe::Export, &SMALL).unwrap();
    assert!(plan.fits(&SMALL));
    let row = |image: &ImageDesc| row_bytes(image) as i64;
    for (op, input) in plan.operations.iter().zip([sensor, cropped]) {
        for (pass, dispatches) in op.passes.iter().zip(&op.dispatches) {
            let name = pass.entry_point;
            let Some(strips) = pass.strips else {
                assert_eq!(dispatches.len(), 1, "{name}");
                assert!(dispatches[0].input.is_none() && dispatches[0].output.is_none());
                continue;
            };
            assert!(dispatches.len() > 1, "{name}");
            let height = pass.size.map_or(cropped.height, |size| size[1]);
            let (k, halo) = (i64::from(strips.rows), i64::from(strips.halo));
            let shift = i64::from(cropped.sensor_origin[1] - input.sensor_origin[1]);
            let mut next = 0;
            for (i, dispatch) in dispatches.iter().enumerate() {
                let [first, rows] = dispatch.rows;
                assert_eq!(first, next, "{name}: the strips run in order");
                next += rows;
                if i + 1 < dispatches.len() {
                    assert_eq!(rows % strips.granularity, 0, "{name}");
                }
                let (a, b) = (i64::from(first) * k, i64::from(first + rows) * k);
                // Each window binds what the strip reads or writes, and no more than a
                // binding, at an aligned offset.
                let read = [
                    (a - halo + shift).max(0),
                    (b + halo + shift).min(i64::from(input.height)),
                ];
                let written = [a, b.min(i64::from(cropped.height))];
                for (window, image, rows) in [
                    (dispatch.input, &input, read),
                    (dispatch.output, &cropped, written),
                ] {
                    let Some(window) = window else { continue };
                    assert_eq!(window.offset % 256, 0, "{name}");
                    assert_eq!(window.size % 4, 0, "{name}");
                    assert!(window.size <= SMALL.binding, "{name}");
                    assert!(window.offset + window.size <= image.buffer_size(), "{name}");
                    assert!(window.offset as i64 <= rows[0] * row(image), "{name}");
                    assert!(
                        (window.offset + window.size) as i64 >= rows[1] * row(image),
                        "{name}"
                    );
                }
            }
            assert_eq!(next, height, "{name}: the strips cover the pass");
        }
    }
    // Without limits, every pass runs whole.
    let whole = super::plan(&instances, &image, sensor, Pipe::Export, &Limits::NONE).unwrap();
    assert!(
        whole
            .operations
            .iter()
            .flat_map(|op| &op.dispatches)
            .all(|d| { d.len() == 1 && d[0].input.is_none() && d[0].output.is_none() })
    );
    assert!(whole.same_shape(&whole.clone()) && !whole.same_shape(&plan));
}

#[test]
fn a_pass_that_cannot_run_in_strips_leaves_a_plan_that_does_not_fit() {
    let ([crop, mut reduce], sensor, _) = banded_raw_stage();
    reduce.passes[2].strips = None;
    let plan = super::plan(
        &[instance(&crop), instance(&reduce)],
        &ImageContext::full(72, 290),
        sensor,
        Pipe::Export,
        &SMALL,
    )
    .unwrap();
    assert_eq!(plan.operations[1].dispatches[2].len(), 1);
    assert!(!plan.fits(&SMALL));
    assert_eq!(
        plan.oversized_binding(SMALL.binding, sensor.buffer_size()),
        Some(("highlights", "apply", 72 * 290 * 4))
    );
}

/// The tiles' parts of the image and of the viewport each cut the whole without
/// overlapping, and each tile's part of the image is exactly the union of the
/// footprints of its output pixels, as the downscale computes them.
fn check_tiles(tiles: &[ViewportTile], source: [u32; 2], output: [u32; 2]) {
    let footprint = |o: u32, axis: usize| {
        let (s, out) = (u64::from(source[axis]), u64::from(output[axis]));
        [
            (u64::from(o) * s / out) as u32,
            (u64::from(o + 1) * s / out) as u32,
        ]
    };
    for (rects, size) in [(0, source), (1, output)] {
        let mut covered = vec![0u8; (size[0] * size[1]) as usize];
        for tile in tiles {
            let [x, y, w, h] = if rects == 0 { tile.source } else { tile.output };
            for row in y..y + h {
                for col in x..x + w {
                    covered[(row * size[0] + col) as usize] += 1;
                }
            }
        }
        assert!(
            covered.iter().all(|&n| n == 1),
            "{source:?} into {output:?}"
        );
    }
    for tile in tiles {
        for axis in 0..2 {
            let (o, n) = (tile.output[axis], tile.output[axis + 2]);
            let (s, m) = (tile.source[axis], tile.source[axis + 2]);
            assert!(n > 0 && m > 0);
            for pixel in o..o + n {
                let [start, end] = footprint(pixel, axis);
                assert!(start >= s && end <= s + m && end > start, "{tile:?}");
            }
            assert_eq!(footprint(o, axis)[0], s, "{tile:?}");
            assert_eq!(footprint(o + n - 1, axis)[1], s + m, "{tile:?}");
        }
    }
}

#[test]
fn viewport_tiles_fall_on_the_downscales_footprints() {
    for (source, output) in [
        // The 7R V's 9504 × 6336 into 2400 × 1600, a fifth as large.
        ([1901, 1267], [480, 320]),
        ([1000, 700], [286, 200]),
        ([752, 500], [200, 133]),
        ([97, 61], [97, 61]),
        ([5000, 3], [7, 1]),
    ] {
        for edge in [64, 128, 256, 2048, 8192] {
            let tiles = viewport_tiles(source, output, edge);
            let across = source[0].div_ceil(edge).clamp(1, output[0]);
            let down = source[1].div_ceil(edge).clamp(1, output[1]);
            assert_eq!(tiles.len() as u32, across * down);
            check_tiles(&tiles, source, output);
        }
    }
}

/// rawprepare, a demosaic that writes its region, then an operation in camera RGB
/// and one in the working space, on a 1000 × 700 sensor.
fn tiled_chain() -> [Fake; 4] {
    let mosaic = ImageDesc::new(1000, 700, Format::Mosaic);
    let mut prepare_raw = fake("rawprepare", Stage::Raw, 1.0);
    prepare_raw.output = Some(mosaic);
    prepare_raw.passes = vec![Pass {
        strips: Some(Strips::PER_PIXEL),
        ..Pass::per_pixel(Vec::new(), Vec::new())
    }];
    let mut demosaic = fake("demosaic", Stage::Raw, 8.0);
    demosaic.demosaics = true;
    demosaic.scratch = vec![Scratch::new(1000)];
    [
        prepare_raw,
        demosaic,
        fake("exposure", Stage::CameraRgb, 21.0),
        fake("tone", Stage::WorkingSpace, 45.0),
    ]
}

#[test]
fn a_viewport_too_large_to_bind_demosaics_and_downscales_in_tiles() {
    let chain = tiled_chain();
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let image = ImageContext::full(1000, 700);
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let pipe = Pipe::Viewport {
        width: 300,
        height: 200,
    };
    // Demosaic's whole image, 11 MB, binds more than 2 MiB.
    let limits = Limits {
        binding: 2 << 20,
        ..Limits::NONE
    };
    let untiled = super::plan(&instances, &image, sensor, pipe, &Limits::NONE).unwrap();
    assert!(untiled.tiled.is_none());
    let plan = super::plan(&instances, &image, sensor, pipe, &limits).unwrap();
    assert!(plan.fits(&limits) && !untiled.fits(&limits));

    // Per tile: the copy, demosaic and the downscale, each always into the same
    // buffer; then the operations at the viewport's size.
    let tiled = plan.tiled.clone().unwrap();
    let ops = &plan.operations;
    assert_eq!(tiled.start, 1);
    let count = tiled.len() / 3;
    assert_eq!(count, 12, "tiles of 256 at most, 4 by 3");
    for (i, op) in ops[tiled.clone()].iter().enumerate() {
        assert_eq!(op.id, ["region", "demosaic", "downscale"][i % 3]);
        assert_eq!(op.output, ops[tiled.start + i % 3].output);
        assert_eq!(op.scratch, ops[tiled.start + i % 3].scratch);
    }
    let ids: Vec<_> = ops[tiled.end..].iter().map(|op| op.id).collect();
    assert_eq!(ids, ["exposure", "tone"]);
    // The raw stage's output and the viewport image are the cache points, and the
    // viewport image is the untiled plan's downscale.
    assert_eq!(plan.cached, [0, tiled.end - 1]);
    let viewport = ops[tiled.end - 1].output_desc;
    assert_eq!(viewport, untiled.operations[2].output_desc);
    assert_eq!(plan.edit_cache, Some(viewport));
    // Later operations are prepared as the untiled plan prepares them.
    for (a, b) in ops[tiled.end..].iter().zip(&untiled.operations[3..]) {
        assert_eq!(
            (a.passes.clone(), a.scale, a.origin),
            (b.passes.clone(), b.scale, b.origin)
        );
    }

    // Each downscale writes its part of the viewport from its demosaic's part of the
    // image: their parameters give the tiles back.
    let word = |op: &PlannedOperation, i: usize| {
        u32::from_le_bytes(op.passes[0].params[4 * i..4 * i + 4].try_into().unwrap())
    };
    let tiles: Vec<ViewportTile> = (0..count)
        .map(|t| {
            let (demosaic, downscale) =
                (&ops[tiled.start + 3 * t + 1], &ops[tiled.start + 3 * t + 2]);
            let [width, height] = downscale.passes[0].size.unwrap();
            assert_eq!([word(downscale, 0), word(downscale, 1)], [1000, 700]);
            assert_eq!(
                [word(downscale, 2), word(downscale, 3)],
                [viewport.width, viewport.height]
            );
            assert_eq!(word(downscale, 6), demosaic.output_desc.width);
            ViewportTile {
                source: [
                    word(downscale, 4),
                    word(downscale, 5),
                    demosaic.output_desc.width,
                    demosaic.output_desc.height,
                ],
                output: [downscale.origin[0], downscale.origin[1], width, height],
            }
        })
        .collect();
    check_tiles(&tiles, [1000, 700], [viewport.width, viewport.height]);

    // Without the limit, or within it, the viewport runs whole, as before.
    let within = Limits {
        binding: 16 << 20,
        ..Limits::NONE
    };
    assert!(
        super::plan(&instances, &image, sensor, pipe, &within)
            .unwrap()
            .tiled
            .is_none()
    );
    // Over the budget, demosaic's full-resolution image tiles too.
    let budget = Limits {
        budget: 8 << 20,
        ..Limits::NONE
    };
    assert!(
        super::plan(&instances, &image, sensor, pipe, &budget)
            .unwrap()
            .tiled
            .is_some()
    );
}

fn tiled_viewport(chain: &[Fake], width: u32, limits: &Limits) -> Result<Plan, PlanError> {
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let pipe = Pipe::Viewport { width, height: 200 };
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    super::plan(
        &instances,
        &ImageContext::full(1000, 700),
        sensor,
        pipe,
        limits,
    )
}

const TWO_MIB: Limits = Limits {
    binding: 2 << 20,
    ..Limits::NONE
};

#[test]
fn the_detail_counts_in_the_viewports_budget() {
    // A fitted viewport and a zoomed detail of 256 × 256 at 100% over its demosaic
    // image (decision 99): where the detail takes them past the budget, the fitted
    // plan, planned again within what `fitted_beside` gives, tiles, and both then fit;
    // where both fit, where it tiles already, as it does at Fit where it passes the
    // budget alone (decision 14), and where an operation keeps a whole-image result at
    // full resolution, nothing gives way.
    let image = ImageContext::full(1000, 700);
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let pipe = Pipe::Viewport {
        width: 300,
        height: 200,
    };
    let [prepare_raw, demosaic, exposure, tone] = tiled_chain();
    let mut haze = fake("haze", Stage::CameraRgb, 14.0);
    haze.estimates = true;
    let plain = [&prepare_raw, &demosaic, &exposure, &tone];
    let estimating = [&prepare_raw, &demosaic, &haze, &exposure, &tone];
    let sizes = |instances: &[Instance]| {
        let fitted = super::plan(instances, &image, sensor, pipe, &Limits::NONE).unwrap();
        assert!(fitted.tiled.is_none());
        let source = fitted.operations[fitted.cached[0]].output_desc;
        let after = detail_instances(instances, &fitted);
        let detail = Pipe::Detail {
            region: [100, 100, 256, 256],
            scale: 1.0,
        };
        let detail = super::plan(&after, &image, source, detail, &Limits::NONE).unwrap();
        (fitted, detail_bytes(&detail))
    };
    let instances: Vec<Instance> = plain.iter().map(|&op| instance(op)).collect();
    let (fitted, own) = sizes(&instances);
    // The detail's own: its buffers but the image it reads, and its display pair.
    assert!(own > 2 * 256 * 256 * 16);
    let both = fitted.bytes() + own;
    let within = |budget| Limits {
        budget,
        ..Limits::NONE
    };
    // Both fit: nothing gives way. The fitted plan alone passes the budget: it tiles at
    // Fit already, and gives way no further.
    assert_eq!(fitted_beside(&fitted, own, &within(both)), None);
    let alone = within(fitted.bytes() - 1);
    let at_fit = super::plan(&instances, &image, sensor, pipe, &alone).unwrap();
    assert!(at_fit.tiled.is_some());
    assert_eq!(fitted_beside(&at_fit, own, &alone), None);
    // The detail takes them past it, by a byte or by all but the fitted plan's own.
    for budget in [both - 1, fitted.bytes()] {
        let given = fitted_beside(&fitted, own, &within(budget)).expect("a smaller budget");
        let tiled = super::plan(&instances, &image, sensor, pipe, &given).unwrap();
        assert!(tiled.tiled.is_some(), "at {budget}");
        assert!(tiled.bytes() + own <= budget, "at {budget}");
        // A plan that tiles already gives way no further.
        assert_eq!(fitted_beside(&tiled, own, &within(budget)), None);
    }
    // Haze removal's estimate at full resolution keeps the fitted plan as it is.
    let estimating: Vec<Instance> = estimating.iter().map(|&op| instance(op)).collect();
    let (estimating, own) = sizes(&estimating);
    let budget = estimating.bytes() + own - 1;
    assert_eq!(fitted_beside(&estimating, own, &within(budget)), None);
}

#[test]
fn a_fitted_viewport_beside_a_detail_never_tiles_below_its_floor() {
    // Demosaic's planes at full resolution, 16 bytes a pixel, which the untiled plan
    // holds and the tiled one only a tile's worth of, and a detail that takes the whole
    // budget, as a round's whole-image results can. With nothing left beside the
    // detail, the tiles still get a sixteenth of demosaic's image: tiles larger than the
    // smallest, the floor adding at most that to what the detail takes past the budget
    // (#839).
    let image = ImageContext::full(1000, 700);
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let pipe = Pipe::Viewport {
        width: 300,
        height: 200,
    };
    let [prepare_raw, mut demosaic, exposure, tone] = tiled_chain();
    demosaic.scratch_per_pixel = Some(16);
    let chain = [&prepare_raw, &demosaic, &exposure, &tone];
    let instances: Vec<Instance> = chain.iter().map(|&op| instance(op)).collect();
    let plan = |budget| {
        let limits = Limits {
            budget,
            ..Limits::NONE
        };
        super::plan(&instances, &image, sensor, pipe, &limits).unwrap()
    };
    let fitted = plan(Limits::NONE.budget);
    assert!(fitted.tiled.is_none());
    let full = fitted.operations[fitted.cached[0]]
        .output_desc
        .buffer_size();
    let budget = fitted.bytes();
    let within = Limits {
        budget,
        ..Limits::NONE
    };
    let given = fitted_beside(&fitted, budget, &within).expect("the detail passes the budget");
    assert_eq!(given.budget, 0, "nothing left beside the detail");
    let floored = plan(given.budget);
    let tiled = floored.tiled.clone().expect("a tiled viewport");
    let smallest = viewport_tiles([1000, 700], [300, 200], SMALLEST_TILE).len();
    assert!(
        tiled.len() / 3 < smallest,
        "larger tiles: {} tiles, against {smallest} of the smallest",
        tiled.len() / 3
    );
    // Past what is left, nothing, by the plan's buffers outside its tiles and at most the
    // floor.
    assert!(floored.tile_bytes() <= full / 16);
}

#[test]
fn a_viewport_whose_untiled_plan_passes_the_budget_tiles_within_it() {
    // Demosaic's scratch at full resolution, as RCD's planes (26 bytes a pixel) and
    // Markesteijn's (96), past the budget though demosaic's image alone is within it:
    // the viewport tiles (decision 14), its plan within the budget, its tiles' own
    // buffers within what its other buffers leave; at the untiled plan's own size it
    // runs whole.
    let image = ImageContext::full(1000, 700);
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let pipe = Pipe::Viewport {
        width: 300,
        height: 200,
    };
    for per_pixel in [26, 96] {
        let [prepare_raw, mut demosaic, exposure, tone] = tiled_chain();
        demosaic.scratch_per_pixel = Some(per_pixel);
        let chain = [&prepare_raw, &demosaic, &exposure, &tone];
        let instances: Vec<Instance> = chain.iter().map(|&op| instance(op)).collect();
        let plan = |budget| {
            let limits = Limits {
                budget,
                ..Limits::NONE
            };
            super::plan(&instances, &image, sensor, pipe, &limits).unwrap()
        };
        let untiled = plan(Limits::NONE.budget);
        assert!(untiled.tiled.is_none());
        let full = untiled.operations[untiled.cached[0]].output_desc;
        assert_eq!(full.format, Format::Rgba);
        let (whole, image_alone) = (untiled.bytes(), full.buffer_size());
        assert!(plan(whole).tiled.is_none(), "{per_pixel} bytes a pixel");
        // Past it by a byte, by a quarter and by a half, the image alone always within.
        for budget in [whole - 1, whole - whole / 4, whole - whole / 2] {
            assert!(image_alone <= budget);
            let tiled = plan(budget);
            let at = format!("{per_pixel} bytes a pixel, at {budget}");
            assert!(tiled.tiled.is_some(), "{at}");
            assert!(tiled.bytes() <= budget, "{at}: {}", tiled.bytes());
        }
    }
}

#[test]
fn a_reduction_after_demosaic_leaves_the_viewport_in_tiles() {
    // A tone mapper with a statistic of its own runs at the viewport's size, after
    // the tiles; only the raw stage's reductions decide where they begin.
    let [prepare_raw, demosaic, exposure, mut tone] = tiled_chain();
    tone.scratch = vec![Scratch::new(64)];
    tone.passes = vec![
        Pass {
            kind: PassKind::Reduction,
            bindings: vec![
                Binding::new(0, Resource::Input),
                Binding::new(2, Resource::Uniforms),
                Binding::new(10, Resource::Scratch(0)),
            ],
            ..Pass::per_pixel(Vec::new(), Vec::new())
        },
        Pass::per_pixel(Vec::new(), Vec::new()),
    ];
    let plan = tiled_viewport(&[prepare_raw, demosaic, exposure, tone], 300, &TWO_MIB).unwrap();
    assert_eq!(plan.tiled.map(|tiled| tiled.start), Some(1));
}

/// A whole-image pass writing scratch 0, reading the input or not.
fn statistic(input: bool) -> Pass {
    Pass {
        kind: PassKind::Reduction,
        bindings: [Binding::new(2, Resource::Uniforms)]
            .into_iter()
            .chain(input.then(|| Binding::new(0, Resource::Input)))
            .chain([Binding::new(10, Resource::Scratch(0))])
            .collect(),
        ..Pass::per_pixel(Vec::new(), Vec::new())
    }
}

/// The tiled chain with these passes in its last operation, `tiles` its answer to
/// `tiles_whole_image_passes`, planned for an export.
fn exported_tone(passes: Vec<Pass>, tiles: bool) -> Plan {
    let [prepare_raw, demosaic, exposure, mut tone] = tiled_chain();
    tone.scratch = vec![Scratch::new(64)];
    tone.passes = passes;
    tone.tiles = tiles;
    let chain = [prepare_raw, demosaic, exposure, tone];
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let image = ImageContext::full(1000, 700);
    super::plan(&instances, &image, sensor, Pipe::Export, &Limits::NONE).unwrap()
}

#[test]
fn an_exports_tiles_take_a_round_for_a_whole_image_pass_after_demosaic() {
    // The export's split stops after the 16-bit mosaic's reader, not after the tone
    // mapper's statistic, which takes a first round of tiles of its own (decision 15):
    // its pass that reads the input there, then, cut away, the pass after it.
    let passes = vec![
        statistic(true),
        statistic(false),
        Pass::per_pixel(Vec::new(), Vec::new()),
    ];
    let mut plan = exported_tone(passes, true);
    let split = split(&plan.operations);
    assert_eq!(split, 1);
    assert_eq!(runs(&plan.operations, split), ["tone"]);
    let reads: Vec<bool> = plan.operations[3]
        .passes
        .iter()
        .map(reads_the_whole_image)
        .collect();
    assert_eq!(reads, [true, false, false]);
    plan.retain_passes("tone", |pass| pass.kind == PassKind::Reduction);
    let tone = &plan.operations[3];
    assert_eq!((tone.passes.len(), tone.dispatches.len()), (2, 2));
    assert!(
        tone.passes
            .iter()
            .all(|pass| pass.kind == PassKind::Reduction)
    );
}

#[test]
fn a_whole_image_pass_after_demosaic_runs_whole_unless_it_takes_one_round() {
    // Without the operation's word that its passes own what each tile writes, or
    // with passes that are not one run, a pass reading the input after one reading
    // only scratch or after a per-pixel one, the operations up to it run whole, as
    // they did before first rounds existed, and no round is planned.
    let pixel = || Pass::per_pixel(Vec::new(), Vec::new());
    let one_run = || vec![statistic(true), statistic(false), pixel()];
    let whole = [
        (one_run(), false),
        (
            vec![statistic(true), statistic(false), statistic(true), pixel()],
            true,
        ),
        (vec![statistic(true), pixel(), statistic(false)], true),
        (vec![statistic(false), statistic(true), pixel()], true),
    ];
    for (passes, tiles) in whole {
        let plan = exported_tone(passes, tiles);
        let split = split(&plan.operations);
        assert_eq!(split, 4, "{:?}", plan.operations[3].passes);
        assert!(runs(&plan.operations, split).is_empty());
    }
    let plan = exported_tone(one_run(), true);
    assert_eq!(split(&plan.operations), 1);
}

#[test]
fn a_whole_image_result_is_keyed_apart_from_the_passes_after_it() {
    // Two whole-image passes with a per-pixel one into scratch between them, then
    // `main`: their result's key covers the three and their input's, never `main`'s
    // uniforms, so a change to those leaves it (decision 15).
    let pixel = |params: u8| Pass::per_pixel(vec![params], Vec::new());
    let passes = |mask: u8, main: u8| {
        vec![
            Pass {
                params: vec![mask],
                ..statistic(true)
            },
            Pass {
                bindings: vec![
                    Binding::new(2, Resource::Uniforms),
                    Binding::new(10, Resource::Scratch(0)),
                ],
                ..pixel(mask)
            },
            Pass {
                params: vec![mask],
                ..statistic(false)
            },
            pixel(main),
        ]
    };
    let planned = |upstream: f32, passes: Vec<Pass>, pipe: Pipe| {
        let [prepare_raw, demosaic, mut exposure, mut tone] = raw_chain();
        exposure.image_default = Some(upstream);
        tone.scratch = vec![Scratch::new(64)];
        tone.passes = passes;
        plan_raw(&[prepare_raw, demosaic, exposure, tone], pipe)
    };
    let viewport = Pipe::Viewport {
        width: 6,
        height: 6,
    };
    let whole = |plan: Plan| plan.operations.last().unwrap().whole_image;
    let before = planned(0.0, passes(1, 1), viewport);
    assert!(
        before.operations[..before.operations.len() - 1]
            .iter()
            .all(|op| op.whole_image.is_none())
    );
    let before = whole(before).unwrap();
    assert_eq!(before.passes, 3);
    assert_eq!(whole(planned(0.0, passes(1, 2), viewport)), Some(before));
    // The same bytes bound elsewhere, or of another kind, compute something else.
    let mut rebound = passes(1, 1);
    rebound[2].bindings[1] = Binding::new(11, Resource::Scratch(0));
    let mut spatial = passes(1, 1);
    spatial[1].kind = PassKind::Spatial { radius: 1 };
    for changed in [
        planned(0.0, passes(2, 1), viewport),
        planned(0.5, passes(1, 1), viewport),
        planned(0.0, rebound, viewport),
        planned(0.0, spatial, viewport),
    ] {
        assert!(whole(changed).unwrap().key != before.key);
    }
    // An export's rounds hold the result by construction, never by key.
    assert_eq!(whole(planned(0.0, passes(1, 1), Pipe::Export)), None);
    // A pass among them that writes the output is not skipped: a render would leave
    // the output as an earlier operation wrote it.
    let writes = vec![statistic(true), pixel(1), statistic(false), pixel(1)];
    assert_eq!(whole(planned(0.0, writes, viewport)), None);
}

#[test]
fn a_full_resolution_estimate_is_keyed_apart_from_the_viewports_size() {
    // An operation prepared with the full-resolution image keeps its passes up to
    // the last that binds it on that image's key, with nothing of the viewport's
    // size in it, so two viewport sizes share it; the whole-image passes as a whole,
    // which bring the estimate to the viewport's size, keep a key that holds it
    // (decision 15).
    let haze_at = |pipe: Pipe, upstream: f32| {
        let [prepare_raw, mut demosaic, exposure, tone] = raw_chain();
        demosaic.image_default = Some(upstream);
        let mut haze = fake("haze", Stage::CameraRgb, 14.0);
        haze.estimates = true;
        let chain = [&prepare_raw, &demosaic, &haze, &exposure, &tone];
        let instances: Vec<Instance> = chain.iter().map(|&op| instance(op)).collect();
        let sensor = ImageDesc::new(12, 8, Format::Mosaic16);
        let plan = plan(&instances, &ImageContext::full(12, 8), sensor, pipe).unwrap();
        plan.operations
            .into_iter()
            .find(|op| op.id == "haze")
            .unwrap()
    };
    let viewport = |width, height| Pipe::Viewport { width, height };
    let (small, smaller) = (haze_at(viewport(6, 6), 0.0), haze_at(viewport(4, 4), 0.0));
    assert!(small.full_resolution.is_some());
    assert_ne!(small.output_desc.width, smaller.output_desc.width);
    let whole = |op: &PlannedOperation| op.whole_image.unwrap();
    let part = |op: &PlannedOperation| whole(op).full_resolution.unwrap();
    // Up to the filter, the last pass that binds the full-resolution image.
    assert_eq!(part(&small).passes, 3);
    assert_eq!(part(&small), part(&smaller));
    assert_eq!(whole(&small).passes, 4);
    assert_ne!(whole(&small).key, whole(&smaller).key);
    // A change upstream reaches both.
    let changed = haze_at(viewport(6, 6), 0.5);
    assert_ne!(part(&changed).key, part(&small).key);
    assert_ne!(whole(&changed).key, whole(&small).key);
    // The part's pass header says the whole image at scale 1 it runs over.
    let scale = |op: &PlannedOperation, index: usize| {
        let block = uniform_block(op, index, &op.dispatches[index][0]);
        f32::from_le_bytes(block[24..28].try_into().unwrap())
    };
    assert_eq!((scale(&small, 2), scale(&small, 3)), (1.0, small.scale));
    assert!(small.scale < 1.0);

    // A part that binds the viewport's images, or runs over the output, depends on
    // the viewport's size: the operation keeps one part.
    let (passes, scratch) = estimate(&ImageDesc::rgba(12, 8), &ImageDesc::rgba(6, 4));
    let sizes: Vec<u64> = scratch.iter().map(|s| s.bytes).collect();
    let keyed = |passes: &[Pass]| full_resolution_part(1, "haze", 1, passes, &sizes);
    assert!(keyed(&passes[..4]).is_some());
    let mut reads_input = passes.clone();
    reads_input[1]
        .bindings
        .push(Binding::new(0, Resource::Input));
    let mut over_output = passes.clone();
    over_output[1].size = None;
    for changed in [reads_input, over_output] {
        assert_eq!(keyed(&changed[..4]), None);
    }
}

#[test]
#[should_panic(expected = "2 instances in an export's tiles")]
fn a_first_round_takes_one_instance_of_its_operation() {
    // The export holds a run's scratch by operation ID.
    let pixel = Pass::per_pixel(Vec::new(), Vec::new());
    let mut plan = exported_tone(vec![statistic(true), pixel], true);
    let again = plan.operations[3].clone();
    plan.operations.push(again);
    runs(&plan.operations, 1);
}

#[test]
fn a_tile_that_does_not_make_its_region_is_refused() {
    // A demosaic that writes the whole image whatever the region, as demosaic does
    // when the region is not inside its input.
    let [prepare_raw, mut demosaic, exposure, tone] = tiled_chain();
    demosaic.demosaics = false;
    demosaic.output = Some(ImageDesc::rgba(1000, 700));
    assert!(matches!(
        tiled_viewport(&[prepare_raw, demosaic, exposure, tone], 300, &TWO_MIB),
        Err(PlanError::TileRegion {
            operation: "demosaic",
            ..
        })
    ));
}

#[test]
fn a_viewport_too_large_to_bind_is_refused_at_once() {
    // 1000 × 700 RGBA takes 11 MB; demosaic's image fits the viewport whole, so no
    // tile helps the operations after it.
    let limits = Limits {
        binding: 4 << 20,
        ..Limits::NONE
    };
    let chain = tiled_chain();
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let pipe = Pipe::Viewport {
        width: 1000,
        height: 700,
    };
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let image = ImageContext::full(1000, 700);
    let refused = super::plan(&instances, &image, sensor, pipe, &limits);
    assert!(
        matches!(
            refused,
            Err(PlanError::Viewport {
                width: 1000,
                height: 700,
                ..
            })
        ),
        "{refused:?}"
    );
}

#[test]
fn the_same_tiles_at_another_viewport_size_fit_the_same_buffers() {
    // A pipeline takes a plan of the same shape whose images, scratch and edit cache
    // its buffers hold (`Pipeline::accepts`): every smaller width with the same tiles
    // here, the footprint growing from 4 to 5 pixels on the way.
    let chain = tiled_chain();
    let first = tiled_viewport(&chain, 300, &TWO_MIB).unwrap();
    let held =
        |a: &ImageDesc, b: &ImageDesc| a.format == b.format && b.buffer_size() <= a.buffer_size();
    for width in (230..300).rev() {
        let resized = tiled_viewport(&chain, width, &TWO_MIB).unwrap();
        assert!(first.same_shape(&resized), "{width}");
        let work = first.work.iter().zip(&resized.work_used);
        assert!(work.clone().all(|(a, b)| held(a, b)), "{width}");
        let scratch = first.scratch.iter().zip(&resized.scratch_used);
        assert!(scratch.clone().all(|(a, b)| b <= a), "{width}");
        let edit = (first.edit_cache.unwrap(), resized.edit_cache.unwrap());
        assert!(held(&edit.0, &edit.1), "{width}");
    }
}

#[test]
fn an_operation_after_the_tiles_never_writes_a_tiles_buffer() {
    // An operation at the viewport's size whose image is as large as a tile buffer
    // is made, as a crop might make it: reusing that buffer would leave what the
    // plan uses of it at the largest tile's.
    let first = tiled_viewport(&tiled_chain(), 300, &TWO_MIB).unwrap();
    let tiled = first.tiled.clone().unwrap();
    let Buffer::Work(demosaic) = first.operations[tiled.start + 1].output else {
        panic!("demosaic writes a working buffer");
    };
    let [prepare_raw, demosaic_op, exposure, mut tone] = tiled_chain();
    tone.output = Some(first.work[demosaic]);
    let plan = tiled_viewport(&[prepare_raw, demosaic_op, exposure, tone], 300, &TWO_MIB).unwrap();
    let tone = plan.operations.last().unwrap();
    assert!(
        plan.operations[tiled]
            .iter()
            .all(|op| op.output != tone.output)
    );
    for op in &plan.operations {
        let Buffer::Work(index) = op.output else {
            continue;
        };
        let used = plan.work_used[index];
        assert!(
            used.format == op.output_desc.format
                && op.output_desc.buffer_size() <= used.buffer_size(),
            "{}",
            op.id
        );
    }
}

#[test]
fn an_empty_output_is_refused() {
    let mut crop = fake("rawprepare", Stage::Raw, 1.0);
    crop.output = Some(ImageDesc::new(0, 4, Format::Mosaic));
    let mosaic = ImageDesc {
        format: Format::Mosaic16,
        ..RGBA
    };
    assert!(matches!(
        plan(&[instance(&crop)], &image(), mosaic, Pipe::Export),
        Err(PlanError::Empty {
            operation: "rawprepare",
            ..
        })
    ));
}

#[test]
fn an_operation_s_refusal_keeps_its_cause_in_the_plan_error() {
    // Not ported and unavailable each reach the client as their own error (decision 170).
    let not_ported = NotPorted {
        operation: "lens",
        what: "the Lensfun method's distort mode",
    };
    let unavailable = Unavailable {
        operation: "lens",
        what: "the Lensfun method",
        why: "lensfun's database is unavailable: no folder".to_owned(),
    };
    let mut lens = fake("lens", Stage::CameraRgb, 22.0);
    lens.refuses = Some(not_ported.into());
    let error = plan(&[instance(&lens)], &image(), RGBA, Pipe::Export).unwrap_err();
    assert!(matches!(error, PlanError::NotPorted(refusal) if refusal == not_ported));
    lens.refuses = Some(unavailable.clone().into());
    let error = plan(&[instance(&lens)], &image(), RGBA, Pipe::Export).unwrap_err();
    assert_eq!(
        error.to_string(),
        "lens: the Lensfun method cannot run: lensfun's database is unavailable: no folder"
    );
    assert!(matches!(error, PlanError::Unavailable(refusal) if refusal == unavailable));
}

/// A geometry that doubles its input's width, at orientation's place: an image that
/// grows, as rotate and perspective's can (decision 16).
struct Widen;

static WIDEN: Manifest = Manifest {
    id: "widen",
    version: 1,
    slot: Slot {
        stage: Stage::CameraRgb,
        order: 16.0,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: None,
    notes: &[],
};

impl Geometry for Widen {
    fn extent(&self, [width, height]: [u32; 2]) -> [u32; 2] {
        [2 * width, height]
    }

    fn input_region(&self, input: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
        let right = (x + width).div_ceil(2).min(input.scaled[0]);
        [x / 2, y, right - x / 2, height]
    }

    fn forward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([2.0 * x, y])
    }

    fn backward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([x / 2.0, y])
    }

    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        false
    }
}

impl Operation for Widen {
    fn manifest(&self) -> &'static Manifest {
        &WIDEN
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    fn prepare(
        &self,
        _: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let mut prepared = Prepared::per_pixel(input, Vec::new(), Vec::new());
        prepared.output.width *= 2;
        Ok(prepared)
    }

    fn geometry(&self, _: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        Some(Box::new(Widen))
    }
}

#[test]
fn the_edit_cache_holds_the_largest_image_after_its_start() {
    // A 20 by 10 image the viewport shows whole, widened to 40 by 10: the edit cache,
    // made for the input, grows to hold the widened image, which exposure reads
    // (decision 16).
    let exposure = fake("exposure", Stage::CameraRgb, 21.0);
    let viewport = Pipe::Viewport {
        width: 100,
        height: 100,
    };
    let input = ImageDesc::rgba(20, 10);
    let instances = [instance(&Widen), instance(&exposure)];
    let plan = plan(&instances, &ImageContext::full(20, 10), input, viewport).unwrap();
    let ids: Vec<&str> = plan.operations.iter().map(|op| op.id).collect();
    assert_eq!(ids, ["widen", "exposure"]);
    let widened = plan.operations[0].output_desc;
    assert_eq!((widened.width, widened.height), (40, 10));
    assert_eq!(plan.edit_cache, Some(widened));
    assert!(plan.edit_cache_takes(1));
}

/// The synthetic photo's operations from the raw stage to the display, exposure at `ev`
/// EV, planned for `pipe` over `input`.
fn synthetic_plan(gpu: &GpuContext, input: &ImageDesc, ev: f32, pipe: Pipe) -> Plan {
    synthetic_plan_with(gpu, input, ("exposure", "exposure", Value::Float(ev)), pipe)
}

/// [`synthetic_plan`] with one operation's parameter set, `(operation, param, value)`.
/// `temperature`'s Camera reference.
const CAMERA_REFERENCE: Value = Value::Choice(apertrust_operations::temperature::D65);

fn synthetic_plan_with(
    gpu: &GpuContext,
    input: &ImageDesc,
    set: (&str, &str, Value),
    pipe: Pipe,
) -> Plan {
    synthetic_plan_of(gpu, input, &SYNTHETIC, set, pipe)
}

/// The operations of [`synthetic_plan`], in order.
const SYNTHETIC: [&str; 7] = [
    "rawprepare",
    "temperature",
    "highlights",
    "demosaic",
    "exposure",
    "colorin",
    "colorout",
];

/// [`synthetic_plan_with`] of the operations `ids`, in order.
fn synthetic_plan_of(
    gpu: &GpuContext,
    input: &ImageDesc,
    ids: &[&str],
    (set, param, value): (&str, &str, Value),
    pipe: Pipe,
) -> Plan {
    let instances: Vec<Instance> = (ids.iter())
        .map(|id| {
            let operation = apertrust_operations::operation(id).expect("an operation");
            let mut params = ParamValues::new();
            if *id == set {
                params.set(param, value.clone());
            }
            Instance {
                operation,
                params,
                number: 0,
                second_slot: false,
            }
        })
        .collect();
    let image = apertrust_tools::testing::image();
    crate::pipeline::plan(&instances, &image, *input, pipe, &Limits::of(gpu)).expect("a plan")
}

/// The fitted viewport of the synthetic photo at 40 × 40, rendered once, exposure at 0 EV.
fn rendered_viewport(gpu: &GpuContext) -> Pipeline {
    let mosaic = apertrust_tools::testing::mosaic();
    let input = GpuImage::upload_mosaic(gpu, 96, 72, &mosaic).expect("it uploads");
    let plan = synthetic_plan(gpu, &input.desc(), 0.0, viewport(40));
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
    pipeline.render(gpu).expect("it renders");
    pipeline
}

/// The viewport pipe at `side` × `side`.
fn viewport(side: u32) -> Pipe {
    Pipe::Viewport {
        width: side,
        height: side,
    }
}

/// A plan the same as the one a pipeline rendered last, taken again, as a change the view
/// plans out makes it, needs no render: the live frame shown is the plan's already.
#[test]
fn a_plan_the_same_as_the_one_rendered_needs_no_render() {
    let gpu = gpu();
    let pipeline = rendered_viewport(&gpu);
    assert!(pipeline.rendered());
    let same = synthetic_plan(&gpu, &pipeline.plan().input, 0.0, viewport(40));
    let pipeline = pollster::block_on(pipeline.update(&gpu, same)).expect("it updates");
    assert!(pipeline.rendered());
}

/// A plan with one uniform changed, exposure's, still renders.
#[test]
fn a_plan_with_a_uniform_changed_renders() {
    let gpu = gpu();
    let pipeline = rendered_viewport(&gpu);
    let brighter = synthetic_plan(&gpu, &pipeline.plan().input, 1.0, viewport(40));
    let pipeline = pollster::block_on(pipeline.update(&gpu, brighter)).expect("it updates");
    assert!(!pipeline.rendered());
}

/// A plan at another viewport size still renders.
#[test]
fn a_plan_at_another_size_renders() {
    let gpu = gpu();
    let pipeline = rendered_viewport(&gpu);
    let smaller = synthetic_plan(&gpu, &pipeline.plan().input, 0.0, viewport(30));
    let pipeline = pollster::block_on(pipeline.update(&gpu, smaller)).expect("it updates");
    assert!(!pipeline.rendered());
}

/// A plan at another viewport size, taken in place, keeps each pass's last time scaled
/// by its workgroups where its dispatches change size, so the live frame's next render is
/// chunked by them rather than by the times the passes' sizes give them (decision 112).
#[test]
fn a_plan_at_another_size_keeps_its_passes_times_scaled() {
    let gpu = gpu();
    let pipeline = rendered_viewport(&gpu);
    if pipeline.timer.is_none() {
        // A device without timestamp queries times no pass.
        return;
    }
    let last: Vec<(Option<f64>, u64)> = (pipeline.times.iter().copied())
        .zip(pipeline.passes.iter().map(CompiledPass::groups))
        .collect();
    let smaller = synthetic_plan(&gpu, &pipeline.plan().input, 0.0, viewport(30));
    assert!(pipeline.accepts(&smaller), "taken in place");
    let pipeline = pollster::block_on(pipeline.update(&gpu, smaller)).expect("it updates");
    let mut resized = 0;
    for (&(time, before), (compiled, &kept)) in
        last.iter().zip(pipeline.passes.iter().zip(&pipeline.times))
    {
        let after = compiled.groups();
        if before == after {
            assert_eq!(kept, time, "{}", compiled.label);
            continue;
        }
        let scaled = Chunking::Bounded(CHUNK_BOUND).resized_time(time, before, after);
        assert_eq!(kept, scaled, "{}", compiled.label);
        resized += usize::from(kept.is_some());
    }
    assert!(resized > 0, "a pass at the new size keeps a time: {last:?}");
}

/// [`rendered_viewport`] with every pass's last time set to `ms`, as a line pass's, far
/// above what the synthetic photo's sizes give them, or to none, and the plan of its
/// operations with Sigmoid before output colour, whose passes it has never run, which
/// rebuilds it.
fn timed_viewport_and_a_new_operation(gpu: &GpuContext, ms: Option<f64>) -> (Pipeline, Plan) {
    let mut pipeline = rendered_viewport(gpu);
    pipeline.times.iter_mut().for_each(|time| *time = ms);
    let mut ids = SYNTHETIC.to_vec();
    ids.insert(ids.len() - 1, "sigmoid");
    let exposure = ("exposure", "exposure", Value::Float(0.0));
    let plan = synthetic_plan_of(gpu, &pipeline.plan().input, &ids, exposure, viewport(40));
    assert!(!pipeline.accepts(&plan), "a rebuild");
    (pipeline, plan)
}

/// Whether compiled pass `pass` of `pipeline` is Sigmoid's.
fn sigmoid_s(pipeline: &Pipeline, pass: usize) -> bool {
    pipeline.plan.operations[pipeline.passes[pass].op].id == "sigmoid"
}

/// A rebuilt live pipeline takes its passes' times from the one it replaces (decision
/// 112), so its first render is cut within the bound by them: passes whose sizes say a
/// small part of their times, as the Colour Equalizer's line passes, are not grouped by
/// their sizes into one chunk past it.
#[test]
fn a_rebuilt_pipeline_s_first_render_is_chunked_by_the_times_it_replaces() {
    let gpu = gpu();
    let (pipeline, plan) = timed_viewport_and_a_new_operation(&gpu, Some(5.0));
    let mut rebuilt = pollster::block_on(pipeline.update(&gpu, plan)).expect("it rebuilds");
    let run: Vec<usize> = (0..rebuilt.passes.len()).collect();
    let (units, times) = rebuilt.units(&gpu, &run);
    let cut = rebuilt.chunks_of(&times);
    // What each pass takes: the replaced pipeline's passes 5 ms, Sigmoid's what its size
    // gives it.
    let taken: Vec<Option<f64>> = (units.iter().zip(&times))
        .map(|(unit, &time)| match sigmoid_s(&rebuilt, unit.at) {
            true => time,
            false => Some(5.0),
        })
        .collect();
    assert!(cut.len() > 1, "{cut:?}");
    for (chunk, sum) in cut.iter().zip(sums(&taken, &cut)) {
        assert!(
            chunk.len() == 1 || sum <= CHUNK_BOUND,
            "{chunk:?}: {sum} ms"
        );
    }
}

/// A rebuilt pipeline's pass that the one it replaces never ran, as an operation just
/// added, has no time, and is taken to cost what its size gives it; the rest take theirs
/// (decision 112).
#[test]
fn a_rebuilt_pipeline_s_unmatched_pass_takes_its_size_s_estimate() {
    let gpu = gpu();
    let (pipeline, plan) = timed_viewport_and_a_new_operation(&gpu, Some(5.0));
    let mut rebuilt = pollster::block_on(pipeline.update(&gpu, plan)).expect("it rebuilds");
    let run: Vec<usize> = (0..rebuilt.passes.len()).collect();
    let (units, times) = rebuilt.units(&gpu, &run);
    let mut unmatched = 0;
    for (unit, &time) in units.iter().zip(&times) {
        let pass = unit.at;
        let compiled = &rebuilt.passes[pass];
        if sigmoid_s(&rebuilt, pass) {
            assert_eq!(rebuilt.times[pass], None, "{}", compiled.label);
            assert_eq!(time, Some(compiled.untimed_ms()), "{}", compiled.label);
            unmatched += 1;
        } else {
            assert_eq!(rebuilt.times[pass], Some(5.0), "{}", compiled.label);
        }
    }
    assert!(unmatched > 0, "Sigmoid's passes");
}

/// A pipeline whose passes have no times, as every pipeline on a device without timestamp
/// queries, carries none into the one rebuilt from it, whose passes take their sizes'
/// estimates (decision 112).
#[test]
fn a_pipeline_with_no_times_carries_none_through_a_rebuild() {
    let gpu = gpu();
    let (pipeline, plan) = timed_viewport_and_a_new_operation(&gpu, None);
    let rebuilt = pollster::block_on(pipeline.update(&gpu, plan)).expect("it rebuilds");
    assert!(
        rebuilt.times.iter().all(Option::is_none),
        "{:?}",
        rebuilt.times
    );
}

/// The plan of [`synthetic_plan`]'s operations but Exposure, at 0 EV, at the viewport's
/// 40 × 40: a pipeline for it runs no pass of Exposure's.
fn without_exposure(gpu: &GpuContext, input: &ImageDesc) -> Plan {
    let ids: Vec<&str> = SYNTHETIC
        .into_iter()
        .filter(|&id| id != "exposure")
        .collect();
    let exposure = ("exposure", "exposure", Value::Float(0.0));
    let plan = synthetic_plan_of(gpu, input, &ids, exposure, viewport(40));
    assert!(plan.operations.iter().all(|op| op.id != "exposure"));
    plan
}

/// Compiled pass `pass` of `pipeline`'s operation's id.
fn id_of(pipeline: &Pipeline, pass: usize) -> &'static str {
    pipeline.plan.operations[pipeline.passes[pass].op].id
}

/// A time carried into a rebuilt pipeline that does not run its pass, as the fitted
/// frame's blurs through a lowered drag that runs other ones, reaches the pipeline rebuilt
/// after it that runs the pass again, as the release does (decision 112).
#[test]
fn a_carried_time_passes_through_a_rebuild_that_does_not_run_its_pass() {
    let gpu = gpu();
    let (pipeline, plan) = timed_viewport_and_a_new_operation(&gpu, Some(5.0));
    let input = pipeline.plan().input;
    let lowered = without_exposure(&gpu, &input);
    let pipeline = pollster::block_on(pipeline.update(&gpu, lowered)).expect("it rebuilds");
    let release = pollster::block_on(pipeline.update(&gpu, plan)).expect("it rebuilds");
    let mut exposure = 0;
    for pass in (0..release.passes.len()).filter(|&pass| id_of(&release, pass) == "exposure") {
        assert_eq!(
            release.times[pass],
            Some(5.0),
            "{}",
            release.passes[pass].label
        );
        exposure += 1;
    }
    assert!(exposure > 0, "Exposure's passes");
}

/// A time a render measures replaces the one a pipeline carried for the pass, so the
/// pipeline rebuilt after it takes the measured one (decision 112).
#[test]
fn a_measured_time_replaces_a_carried_one() {
    let gpu = gpu();
    let (pipeline, plan) = timed_viewport_and_a_new_operation(&gpu, Some(5.0));
    // A device without timestamp queries measures nothing to replace the carried time.
    if pipeline.timer.is_none() {
        return;
    }
    let input = pipeline.plan().input;
    let mut rebuilt = pollster::block_on(pipeline.update(&gpu, plan.clone())).expect("it rebuilds");
    rebuilt.render(&gpu).expect("it renders");
    let measured: Vec<Option<f64>> = (0..rebuilt.passes.len())
        .filter(|&pass| id_of(&rebuilt, pass) == "exposure")
        .map(|pass| rebuilt.times[pass])
        .collect();
    // Exposure's pass over 40 × 40 pixels takes far less than the 5 ms carried, on any GPU.
    assert!(!measured.is_empty() && measured.iter().all(|time| time.is_some_and(|ms| ms < 5.0)));
    let lowered = without_exposure(&gpu, &input);
    let pipeline = pollster::block_on(rebuilt.update(&gpu, lowered)).expect("it rebuilds");
    let release = pollster::block_on(pipeline.update(&gpu, plan)).expect("it rebuilds");
    let carried: Vec<Option<f64>> = (0..release.passes.len())
        .filter(|&pass| id_of(&release, pass) == "exposure")
        .map(|pass| release.times[pass])
        .collect();
    assert_eq!(carried, measured);
}

/// A slow drag's cost on a rebuilt pipeline counts the times its passes took from the one
/// it replaces, and is none where a counted pass, one the replaced pipeline never ran,
/// has none (decisions 112 and 132).
#[test]
fn a_rebuilt_pipeline_s_drag_cost_counts_the_times_it_carried() {
    let gpu = gpu();
    let (pipeline, plan) = timed_viewport_and_a_new_operation(&gpu, Some(5.0));
    let rebuilt = pollster::block_on(pipeline.update(&gpu, plan.clone())).expect("it rebuilds");
    let at = |id: &str| (plan.operations.iter()).position(|op| op.id == id);
    let colorout = at("colorout").expect("in the plan");
    let passes = plan.operations[colorout].passes.len() as f64;
    assert_eq!(
        rebuilt.drag_cost(&plan, colorout, &[]),
        Some(DragCost {
            full_ms: 0.0,
            scaled_ms: 5.0 * passes
        }),
        "output colour's"
    );
    let exposure = at("exposure").expect("in the plan");
    assert_eq!(
        rebuilt.drag_cost(&plan, exposure, &[]),
        None,
        "over Sigmoid's, untimed"
    );
}

/// A detail's plan of another region, as a pan past the margin makes it, still renders;
/// of the same region it needs none.
#[test]
fn a_detail_s_plan_of_another_region_renders() {
    let gpu = gpu();
    let fitted = rendered_viewport(&gpu);
    let (source, key) = fitted.demosaiced().expect("demosaic's image");
    let at = |x: u32| {
        let pipe = Pipe::Detail {
            region: [x, 0, 32, 32],
            scale: 1.0,
        };
        synthetic_plan(&gpu, &source.desc(), 0.0, pipe).keyed_on(key)
    };
    let detail = pollster::block_on(Pipeline::new(&gpu, at(0), source.clone()));
    let mut detail = detail.expect("it builds");
    detail.render(&gpu).expect("it renders");
    let detail = pollster::block_on(detail.update(&gpu, at(0))).expect("it updates");
    assert!(detail.rendered());
    let detail = pollster::block_on(detail.update(&gpu, at(8))).expect("it updates");
    assert!(!detail.rendered());
}

/// A detail made for a region and taking the plan of a smaller one in place keeps its
/// buffers: it is counted at the size it was made, not at the smaller plan's (#913).
#[test]
fn a_detail_taking_a_smaller_region_in_place_counts_as_made() {
    let gpu = gpu();
    let fitted = rendered_viewport(&gpu);
    let (source, key) = fitted.demosaiced().expect("demosaic's image");
    let at = |side: u32| {
        let pipe = Pipe::Detail {
            region: [0, 0, side, side],
            scale: 1.0,
        };
        synthetic_plan(&gpu, &source.desc(), 0.0, pipe).keyed_on(key)
    };
    let (wide, narrow) = (at(32), at(16));
    let detail = pollster::block_on(Pipeline::new(&gpu, wide.clone(), source.clone()));
    let detail = detail.expect("it builds");
    assert!(detail.accepts(&narrow));
    // The buffers as made, the display pair at the narrow plan's output.
    let display = |plan: &Plan| 2 * plan.output().1.buffer_size();
    assert_eq!(
        detail.detail_bytes_made(&narrow),
        detail_bytes(&wide) - display(&wide) + display(&narrow)
    );
    assert!(detail.detail_bytes_made(&narrow) > detail_bytes(&narrow));
    assert_eq!(detail.detail_bytes_made(&wide), detail_bytes(&wide));
}

/// A drag's step costs the last times of the passes from its tool's first operation to
/// the end that the step reruns, split at the viewport's downscale (decision 132): none
/// before a render, the render's own times after it, the whole-image passes whose results
/// the step keeps left out, and none for a plan whose passes would have none, at another
/// size or of another shape, but on the pipeline rebuilt for it the times it carried.
#[test]
fn a_drag_s_cost_sums_its_passes_last_times_split_at_the_downscale() {
    let gpu = gpu();
    let mosaic = apertrust_tools::testing::mosaic();
    let input = GpuImage::upload_mosaic(&gpu, 96, 72, &mosaic).expect("it uploads");
    let desc = input.desc();
    let plan = synthetic_plan(&gpu, &desc, 0.0, viewport(40));
    let ids: Vec<&str> = plan.operations.iter().map(|op| op.id).collect();
    let at = |id: &str| ids.iter().position(|&op| op == id).expect("in the plan");
    let (temperature, downscale, exposure) = (at("temperature"), at("downscale"), at("exposure"));
    assert!(temperature < downscale && downscale < exposure, "{ids:?}");
    // Each pass's operation, and whether it makes its operation's whole-image result, in
    // the order a render times them.
    let passes: Vec<(usize, bool)> = (plan.operations.iter().enumerate())
        .flat_map(|(index, op)| {
            let whole = op.whole_image.map_or(0, |whole| whole.passes);
            (0..op.passes.len()).map(move |pass| (index, pass < whole))
        })
        .collect();
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, input)).expect("it builds");
    let exposure_step = synthetic_plan(&gpu, &desc, 0.5, viewport(40));
    // Camera reference, the D65 coefficients: As shot applies the photo's own whatever
    // the stored ones, so a coefficient alone would change nothing.
    let white_balance_step = synthetic_plan_with(
        &gpu,
        &desc,
        ("temperature", "preset", CAMERA_REFERENCE),
        viewport(40),
    );
    assert_eq!(
        pipeline.drag_cost(&exposure_step, exposure, &[]),
        None,
        "before a render"
    );

    let timings = pipeline.render(&gpu).expect("it renders");
    if pipeline.timer.is_none() {
        // A device without timestamp queries times no pass, so never lowers a drag.
        assert_eq!(pipeline.drag_cost(&exposure_step, exposure, &[]), None);
        return;
    }
    assert_eq!(
        timings.passes.len(),
        passes.len(),
        "the first render runs every pass"
    );
    let sum = |runs: &dyn Fn(usize, bool) -> bool| -> f64 {
        (passes.iter().zip(&timings.passes))
            .filter(|&(&(op, whole), _)| runs(op, whole))
            .map(|(_, &(_, ms))| ms)
            .sum()
    };
    let scaled_ms = sum(&|op, _| op > downscale);
    let raw_stage = |op: usize| (temperature..=downscale).contains(&op);
    let cases = [
        (
            "White balance's",
            &white_balance_step,
            temperature,
            sum(&|op, _| raw_stage(op)),
        ),
        // Exposure's step keeps the raw stage's whole-image results.
        (
            "Exposure's from White balance",
            &exposure_step,
            temperature,
            { sum(&|op, whole| raw_stage(op) && !whole) },
        ),
        ("Exposure's", &exposure_step, exposure, 0.0),
    ];
    for (drag, step, operation, full_ms) in cases {
        let cost = pipeline
            .drag_cost(step, operation, &[])
            .expect("every pass timed");
        assert_eq!(cost, DragCost { full_ms, scaled_ms }, "{drag}");
    }

    // At another size the passes' dispatches change, so their times go.
    let smaller = synthetic_plan(&gpu, &desc, 0.5, viewport(30));
    assert_eq!(
        pipeline.drag_cost(&smaller, exposure, &[]),
        None,
        "at another size"
    );
    // A plan of another shape rebuilds the pipeline, which takes its passes' times from
    // this one's (decision 112).
    let other = synthetic_plan(&gpu, &desc, 0.5, Pipe::Export);
    assert_eq!(
        pipeline.drag_cost(&other, exposure, &[]),
        None,
        "of another shape"
    );
    let rebuilt = pollster::block_on(pipeline.update(&gpu, other.clone())).expect("it builds");
    assert!(rebuilt.drag_cost(&other, 0, &[]).is_some(), "rebuilt");
}

/// What a pass with no time is taken to cost follows its size: a 66-pixel tile's pass is
/// a few hundred to a chunk, the viewport's pass of a 1605 × 1070 image a chunk's half,
/// and a 61 MP pass more than a chunk, so a chunk of its own.
#[test]
fn an_untimed_pass_costs_by_its_size() {
    let groups = |width: u64, height: u64| width.div_ceil(16) * height.div_ceil(16);
    let tile = untimed_ms(groups(66, 66));
    assert!((200.0..2000.0).contains(&(CHUNK_BOUND / tile)), "{tile}");
    let viewport = untimed_ms(groups(1605, 1070));
    assert!(
        viewport > 0.25 * CHUNK_BOUND && viewport < CHUNK_BOUND,
        "{viewport}"
    );
    assert!(untimed_ms(groups(9504, 6336)) > CHUNK_BOUND);
    // Many tiles' passes in the times the planner takes, a few chunks.
    let times = vec![Some(tile); 191_821];
    assert!(chunks(&times, CHUNK_BOUND).len() < 1_000);
}
