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

const WHOLE: [u32; 2] = [6000, 4000];

fn prepared(shifts: &Shifts) -> Prepared {
    prepare(shifts, &ImageDesc::rgba(1500, 1000), WHOLE)
}

fn bindings(pass: &Pass) -> Vec<u32> {
    pass.bindings.iter().map(|b| b.binding).collect()
}

#[test]
fn the_grid_has_1024_cells_on_the_long_edge() {
    assert_eq!(grid_size([6000, 4000]), [1024, 683]);
    assert_eq!(grid_size([4000, 6000]), [683, 1024]);
    assert_eq!(grid_size([300, 200]), [1024, 683]);
    assert_eq!(grid_size([100_000, 10]), [1024, 1]);
    assert_eq!(samples_size([1024, 683]), ([256, 170], 8.0));
}

#[test]
fn the_passes_run_in_their_stages_each_binding_what_it_uses() {
    let prepared = prepared(&Shifts::default());
    let mut expected = vec![
        ("grid", vec![2, 0, 10]),
        ("eigf_range_partial", vec![2, 10, 11]),
        ("eigf_range", vec![2, 11, 12]),
        ("eigf_columns", vec![2, 10, 12, 13]),
        ("eigf_rows", vec![2, 12, 13, 14]),
        ("eigf_blend", vec![2, 10, 14, 15]),
    ];
    for _ in ANCHORS {
        expected.push(("select_begin", vec![2, 16, 17]));
        for _ in 0..3 {
            expected.push(("select_count", vec![2, 15, 16, 17]));
            expected.push(("select_scan", vec![2, 16, 17]));
        }
    }
    expected.push(("main", vec![2, 0, 1, 15, 17]));
    let got: Vec<_> = prepared
        .passes
        .iter()
        .map(|pass| (pass.entry_point, bindings(pass)))
        .collect();
    assert_eq!(got, expected);
    let (main, whole_image) = prepared.passes.split_last().unwrap();
    assert_eq!(main.kind, PassKind::PerPixel);
    assert_eq!(main.size, None);
    assert!(
        whole_image
            .iter()
            .all(|pass| pass.kind == PassKind::Reduction)
    );
    for pass in &prepared.passes {
        assert_eq!(pass.params.len(), PARAMS_SIZE, "{}", pass.entry_point);
    }
}

#[test]
fn each_anchor_is_selected_at_its_rank_digit_by_digit() {
    let prepared = prepared(&Shifts::default());
    let cells = 1024 * 683;
    let word = |pass: &Pass, index: usize| {
        let at = SHIFTS_SIZE + RAMPS_SIZE + 4 * index;
        u32::from_le_bytes(pass.params[at..at + 4].try_into().unwrap())
    };
    let selects: Vec<_> = prepared
        .passes
        .iter()
        .filter(|pass| pass.entry_point.starts_with("select_"))
        .collect();
    for (i, (anchor, percentile)) in ANCHORS.into_iter().enumerate() {
        for (j, pass) in selects[i * 7..(i + 1) * 7].iter().enumerate() {
            assert_eq!(word(pass, 8), anchor as u32, "{}", pass.entry_point);
            assert_eq!(word(pass, 9), j.saturating_sub(1) as u32 / 2);
            assert_eq!(word(pass, 10), rank(percentile, cells));
        }
    }
    assert_eq!(rank(MEDIAN_PERCENTILE, cells), 349_696);
}

/// A slider's drag reruns `main` alone: every whole-image pass's uniforms are the same
/// bytes whatever the shifts, and `main`'s change.
#[test]
fn the_sliders_stay_out_of_the_whole_image_passes() {
    let rest = prepared(&Shifts::default());
    let moved = prepared(&Shifts {
        highlights: -2.0,
        shadows: 3.0,
        whites: 1.0,
        blacks: -0.5,
    });
    let (main_rest, whole_rest) = rest.passes.split_last().unwrap();
    let (main_moved, whole_moved) = moved.passes.split_last().unwrap();
    for (a, b) in whole_rest.iter().zip(whole_moved) {
        assert_eq!(a.params, b.params, "{}", a.entry_point);
    }
    assert_ne!(main_rest.params, main_moved.params);
}

/// The whole-image passes cover the whole image at the pipe's scale, whatever region the
/// pipe asks for: the same passes for any region, but for the size of the input `grid`
/// reads, in its words 14 and 15 after the ramps, which every other pass holds as zeros.
#[test]
fn the_whole_image_passes_do_not_depend_on_the_region() {
    let region = prepare(&Shifts::default(), &ImageDesc::rgba(1500, 1000), WHOLE);
    let all = prepare(&Shifts::default(), &ImageDesc::rgba(6000, 4000), WHOLE);
    let input = SHIFTS_SIZE + RAMPS_SIZE + 4 * 14;
    let words = |pass: &Pass| {
        let word = |at: usize| u32::from_le_bytes(pass.params[at..at + 4].try_into().unwrap());
        [word(input), word(input + 4)]
    };
    let whole = |p: &Prepared| {
        p.passes[..p.passes.len() - 1]
            .iter()
            .map(|pass| {
                let mut params = pass.params.clone();
                params[input..input + 8].fill(0);
                (params, pass.size)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(whole(&region), whole(&all));
    assert_eq!(region.scratch, all.scratch);
    for (prepared, size) in [(&region, [1500, 1000]), (&all, [6000, 4000])] {
        for pass in &prepared.passes {
            let expected = if pass.entry_point == "grid" {
                size
            } else {
                [0, 0]
            };
            assert_eq!(words(pass), expected, "{}", pass.entry_point);
        }
    }
}

/// The overlap an export's first-round tiles take is the widest cell: one where a cell is
/// a pixel, two where the grid is finer than the image or each cell is two pixels
/// exactly, and more as the cells widen.
#[test]
fn the_overlap_is_the_widest_cell_less_a_pixel() {
    for (whole, overlap) in [
        ([1024, 683], 1),
        ([300, 200], 2),
        ([2048, 1366], 2),
        ([6000, 4000], 7),
        ([9504, 6336], 11),
        ([6336, 9504], 11),
    ] {
        assert_eq!(super::overlap(whole), overlap, "{whole:?}");
    }
}

#[test]
fn the_scratch_follows_the_grid() {
    let scratch: Vec<u64> = prepared(&Shifts::default())
        .scratch
        .iter()
        .map(|s| s.bytes)
        .collect();
    let cells = 1024 * 683 * 4;
    let samples = 256 * 170 * 8;
    // 16 × 11 workgroups over the 256 × 170 samples.
    let partials = 16 * 11 * 32;
    assert_eq!(
        scratch,
        [cells, partials, 32, samples, samples, cells, 8192, 32]
    );
}
