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

use apertrust_operations::colorequal::{self, ColorEqual, Settings};
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ParamValues};

use super::*;

/// The detail counted beside the fitted pipeline as its tool comes back on: its plan's
/// bytes, the result parked for it counted once, in the plan, as with nothing parked
/// (#1106). The Colour equalizer's on a 16 MP photo, its result parked, 2 GiB.
#[test]
fn a_result_parked_for_a_tool_back_on_is_counted_once() {
    let (width, height) = (4928, 3264);
    let image = ImageContext::full(width, height);
    let source = ImageDesc::rgba(width, height);
    let params = ColorEqual
        .schema()
        .resolve(&colorequal::values(&Settings::default()));
    let after = [Instance {
        operation: &ColorEqual,
        params: params.expect("darktable's defaults"),
        number: 0,
        second_slot: false,
    }];
    let limits = Limits {
        budget: 8 << 30,
        ..Limits::NONE
    };
    let region = Pipe::Detail {
        region: [0, 0, 1984, 1856],
        scale: 1.0,
    };
    let region = pipeline::plan(&after, &image, source, region, &limits).expect("a plan");
    let results = Results {
        parked: vec![Held {
            id: pipeline::runs(&region.operations, 0)[0],
            key: Some(1),
            sizes: vec![Some(2 << 30)],
            buffers: vec![None],
            borrowed: false,
            lent: vec![false],
            interim: interim::Declared::default(),
            by_area: None,
        }],
        parked_at: 1.0,
        ..Results::default()
    };
    assert_eq!(
        results.counted_beside(&region),
        pipeline::detail_bytes(&region)
    );
}

/// A round planned with a result parked beside it: where its tiles fit beside the parked
/// result, it keeps it; where the ceiling leaves no room beside it, the tiles are planned
/// in the room it holds, and the round lets it go before it makes them. The Colour
/// equalizer's round on a 16 MP photo, the tone equalizer's result parked, 2 GiB.
#[test]
fn a_round_in_the_parked_results_room_lets_them_go() {
    let (width, height) = (4928, 3264);
    let image = ImageContext::full(width, height);
    let source = ImageDesc::rgba(width, height);
    let params = ColorEqual
        .schema()
        .resolve(&colorequal::values(&Settings::default()));
    let after = [Instance {
        operation: &ColorEqual,
        params: params.expect("darktable's defaults"),
        number: 0,
        second_slot: false,
    }];
    let limits = Limits {
        budget: 8 << 30,
        ..Limits::NONE
    };
    let region = Pipe::Detail {
        region: [0, 0, 1984, 1856],
        scale: 1.0,
    };
    let region = pipeline::plan(&after, &image, source, region, &limits).expect("a plan");
    let parked: u64 = 2 << 30;
    let with_parked = || Results {
        parked: vec![Held {
            id: "toneequal",
            key: Some(1),
            sizes: vec![Some(parked)],
            buffers: vec![None],
            borrowed: false,
            lent: vec![false],
            interim: interim::Declared::default(),
            by_area: None,
        }],
        parked_at: 1.0,
        ..Results::default()
    };
    let plan = |results: &mut Results, ceiling| {
        let left = limits.budget;
        let planned = results.plan(
            region.clone(),
            0,
            &after,
            &image,
            &limits,
            left,
            ceiling,
            None,
            None,
        );
        planned.expect("a round").1
    };
    // Within the budget alone, the tiles fit beside it: kept.
    let mut results = with_parked();
    let rounds = plan(&mut results, None);
    assert!(!rounds.is_empty() && !rounds.takes_parked);
    results.make_room(&rounds);
    assert_eq!(results.parked_bytes(), scratch_size(parked));
    // A ceiling of the detail's own buffers and the parked result: no room beside it.
    let own = {
        let (planned, _) = (Results::default())
            .plan(
                region.clone(),
                0,
                &after,
                &image,
                &limits,
                limits.budget,
                None,
                None,
                None,
            )
            .expect("a round");
        pipeline::detail_bytes(&planned)
    };
    let mut results = with_parked();
    let rounds = plan(&mut results, Some(own + scratch_size(parked)));
    assert!(
        !rounds.is_empty() && rounds.takes_parked,
        "planned in its room"
    );
    results.make_room(&rounds);
    assert_eq!(results.parked_bytes(), 0, "let go before the tiles");
}

/// A round area by area is refused, as a round's tiles are, where an area's own buffers
/// pass what the GPU's free memory leaves beside the detail: the box sum on a 400 by
/// 320 image in areas of 64, its region in the first, within a ceiling of the detail's
/// own buffers and that area's, then a byte less.
#[test]
fn a_round_area_by_area_past_the_ceiling_is_refused() {
    let (width, height) = (400, 320);
    let image = ImageContext::full(width, height);
    let source = ImageDesc::rgba(width, height);
    let after = [Instance {
        operation: &box_sum::BOX_SUM,
        params: ParamValues::new(),
        number: 0,
        second_slot: false,
    }];
    let limits = Limits::NONE;
    let region = Pipe::Detail {
        region: [0, 0, 64, 64],
        scale: 1.0,
    };
    let region = pipeline::plan(&after, &image, source, region, &limits).expect("a plan");
    let plan = |ceiling| {
        (Results::default().with_area_edge(64)).plan(
            region.clone(),
            0,
            &after,
            &image,
            &limits,
            limits.budget,
            ceiling,
            None,
            None,
        )
    };
    let (planned, rounds) = plan(None).expect("a round");
    assert!(rounds.due[0].areas.is_some(), "a round area by area");
    let own = pipeline::detail_bytes(&planned);
    let area = rounds.bytes + source.buffer_size();
    assert!(plan(Some(own + area)).is_ok(), "within the ceiling");
    match plan(Some(own + area - 1)) {
        Err(ExportError::NoTiles { budget, .. }) => assert_eq!(budget, area - 1),
        other => panic!("refused, not {:?}", other.map(|(plan, _)| plan.pipe)),
    }
}

/// The areas of one round lay their working scratch out at sizes of their own: the
/// Colour Equalizer at a chroma radius of 9 and an effect radius of 12 on 1023 by 240 in
/// areas of 32, the region in the top row's areas 20 and 21, neither of which holds
/// every buffer the other lays out, as `tests/detail.rs`'
/// `areas_whose_working_scratch_differs_in_size_run_in_one_round` renders.
#[test]
fn areas_of_one_round_lay_their_working_scratch_out_at_sizes_of_their_own() {
    let (width, height) = (1023, 240);
    let image = ImageContext::full(width, height);
    let source = ImageDesc::rgba(width, height);
    let settings = Settings {
        chroma_size: 9.0,
        param_size: 12.0,
        ..Settings::default()
    };
    let params = ColorEqual.schema().resolve(&colorequal::values(&settings));
    let after = [Instance {
        operation: &ColorEqual,
        params: params.expect("in range"),
        number: 0,
        second_slot: false,
    }];
    let limits = Limits::NONE;
    let region = Pipe::Detail {
        region: [20 * 32 + 16, 2, 32, 4],
        scale: 1.0,
    };
    let region = pipeline::plan(&after, &image, source, region, &limits).expect("a plan");
    let (_, rounds) = (Results::default().with_area_edge(32))
        .plan(
            region,
            0,
            &after,
            &image,
            &limits,
            limits.budget,
            None,
            None,
            None,
        )
        .expect("a round");
    let due = &rounds.due[0];
    assert_eq!(due.areas.as_deref(), Some(&[20, 21][..]));
    let sizes = |plan: &Plan| -> Vec<u64> {
        (operation(plan, "colorequal").scratch.iter())
            .map(|&index| plan.scratch[index])
            .collect()
    };
    let [first, second] = [&due.plans[0], &due.plans[1]].map(sizes);
    let holds = |a: &[u64], b: &[u64]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a >= b);
    assert!(
        !holds(&first, &second) && !holds(&second, &first),
        "{first:?} {second:?}"
    );
}

/// The Colour Equalizer at a chroma radius of 9 and an effect radius of 12 on 1023 by 240,
/// its round in areas of 32, planned for a region in the top row's areas 20 and 21 as the
/// test above plans it: its results, the region's plan, the round and the source it reads
/// on `gpu`.
fn in_areas_20_and_21(gpu: &GpuContext) -> (Results, Plan, Rounds, GpuImage) {
    let (width, height) = (1023, 240);
    let image = ImageContext::full(width, height);
    let source = ImageDesc::rgba(width, height);
    let settings = Settings {
        chroma_size: 9.0,
        param_size: 12.0,
        ..Settings::default()
    };
    let params = ColorEqual.schema().resolve(&colorequal::values(&settings));
    let after = [Instance {
        operation: &ColorEqual,
        params: params.expect("in range"),
        number: 0,
        second_slot: false,
    }];
    let limits = Limits::NONE;
    let region = Pipe::Detail {
        region: [20 * 32 + 16, 2, 32, 4],
        scale: 1.0,
    };
    let region = pipeline::plan(&after, &image, source, region, &limits).expect("a plan");
    let mut results = Results::default().with_area_edge(32);
    let (planned, rounds) = (results.plan(
        region,
        0,
        &after,
        &image,
        &limits,
        limits.budget,
        None,
        None,
        None,
    ))
    .expect("a round");
    assert_eq!(rounds.due[0].areas.as_deref(), Some(&[20, 21][..]));
    let pixels: Vec<[f32; 4]> = (0..height)
        .flat_map(|y| (0..width).map(move |x| [x as f32 / 1023.0, y as f32 / 240.0, 0.4, 1.0]))
        .collect();
    let input = GpuImage::upload(gpu, width, height, &pixels).expect("it uploads");
    (results, planned, rounds, input)
}

/// A round's own buffers, kept from one area for the next, grow to the largest an area
/// needs and stay (decision 99): the Colour Equalizer as [`in_areas_20_and_21`] plans it,
/// its part in areas neither of which holds every buffer the other lays out, then the
/// rest, an area a call. An area needing less than one before it at a place takes the
/// larger buffer there rather than a smaller one made: after the part each place holds
/// the larger of the two areas' buffers, then what is kept never falls, and some areas
/// make none.
#[test]
fn an_area_needing_less_than_an_earlier_one_keeps_its_buffers() {
    let gpu = crate::testing::gpu();
    let (mut results, planned, rounds, input) = in_areas_20_and_21(&gpu);
    // What the part's areas make at each place, the larger of the two.
    let plans = &rounds.due[0].plans;
    let most = |sizes: fn(&Plan) -> Vec<u64>| {
        let [first, second] = [&plans[0], &plans[1]].map(sizes);
        assert_eq!(first.len(), second.len(), "the same places");
        (first.iter().zip(&second))
            .map(|(a, b)| *a.max(b))
            .collect::<Vec<u64>>()
    };
    let needed = [
        most(|plan| plan.work.iter().map(ImageDesc::buffer_size).collect()),
        most(|plan| {
            plan.scratch
                .iter()
                .map(|&bytes| scratch_size(bytes))
                .collect()
        }),
    ];
    let built = results.pipeline(&gpu, planned, input.clone(), None);
    pollster::block_on(built).expect("it builds");
    pollster::block_on(results.run(&gpu, rounds, &input, Chunking::Whole)).expect("it runs");
    let sizes = (results.spare.as_ref()).map(|(_, spare)| spare.sizes());
    let sizes = sizes.expect("the part's buffers kept");
    for (kept, needed) in sizes.iter().zip(&needed) {
        assert_eq!(kept.len(), needed.len());
        for (place, (kept, needed)) in kept.iter().zip(needed).enumerate() {
            // None at the places of the result the detail holds, never the round's own.
            let kept = kept.unwrap_or(u64::MAX);
            assert!(kept >= *needed, "place {place}: {kept} kept for {needed}");
        }
    }
    let bytes = |buffers: &[wgpu::Buffer]| -> u64 { buffers.iter().map(wgpu::Buffer::size).sum() };
    let mut kept = results.spare();
    let (mut areas, mut unchanged) = (0, 0);
    let mut waiting = || false;
    while results.background_due() {
        let ran = results.background(&gpu, &input, 0, Chunking::Whole, &mut waiting);
        let ran = pollster::block_on(ran).expect("it runs");
        assert!(matches!(ran, Background::Ran { .. }), "{ran:?}");
        let now = results.spare();
        let (before, after) = (bytes(&kept), bytes(&now));
        assert!(
            after >= before,
            "area {areas}: {after} bytes kept after {before}"
        );
        unchanged += usize::from(now == kept);
        kept = now;
        areas += 1;
    }
    assert_eq!(areas, 32 * 8 - 2, "the rest, an area a call");
    assert!(unchanged > 0, "no area kept every buffer");
}

/// An area of the rest is checked as the part's are, against the GPU's binding and the
/// budget: the Colour Equalizer as [`in_areas_20_and_21`] plans it, its part run, then the
/// budget a byte under the next area's own buffers. That area is refused, ending the
/// pass with nothing run, as a planning error does.
#[test]
fn an_area_of_the_rest_past_the_budget_ends_the_pass() {
    let gpu = crate::testing::gpu();
    let (mut results, planned, rounds, input) = in_areas_20_and_21(&gpu);
    let built = results.pipeline(&gpu, planned, input.clone(), None);
    pollster::block_on(built).expect("it builds");
    pollster::block_on(results.run(&gpu, rounds, &input, Chunking::Whole)).expect("it runs");
    let next = {
        let planning = results.planning.as_ref().expect("the rest due");
        let entry = (results.held.iter()).find(|held| held.by_area.is_some());
        let entry = entry.expect("a round area by area");
        let by = entry.by_area.as_ref().expect("its areas");
        let index = by.areas.nearest(by.centre, &by.coverage)[0];
        let plans = area_plans(planning, entry.id, by, &[index]).expect("its plan");
        planning.checked(by, &plans).expect("within the budget")
    };
    let planning = results.planning.as_mut().expect("the rest due");
    planning.budget = next - 1;
    let mut waiting = || false;
    let ran = results.background(&gpu, &input, 0, Chunking::Whole, &mut waiting);
    let ran = pollster::block_on(ran).expect("no GPU error");
    assert_eq!(ran, Background::Idle, "the area refused");
    assert!(!results.background_due(), "the pass ended");
    let by = (results.held.iter()).find_map(|held| held.by_area.as_ref());
    let by = by.expect("its areas not done");
    let done: Vec<usize> = (0..by.areas.len())
        .filter(|&at| by.coverage.done(at))
        .collect();
    assert_eq!(done, [20, 21], "only the part's areas done");
}

/// A round tile size that cannot fit is ruled out by its first and last tiles, not by
/// every tile (issue 771): the Colour equalizer's round at darktable's defaults, its
/// guided filter on, on a 16 MP photo, within the 345 MiB the fitted pipeline leaves,
/// which its whole-image scratch alone passes at every size, then within a 2 GiB budget,
/// where the whole stage fits as one tile. The search tried every tile of every size,
/// 5,300 plans and 29 seconds; now two a size, one for 8192's single tile, and the
/// fitting size's.
#[test]
fn a_round_tile_size_that_cannot_fit_is_ruled_out_by_two_plans() {
    let (width, height) = (4928, 3264);
    let image = ImageContext::full(width, height);
    let source = ImageDesc::rgba(width, height);
    let params = ColorEqual
        .schema()
        .resolve(&colorequal::values(&Settings::default()));
    let after = [Instance {
        operation: &ColorEqual,
        params: params.expect("darktable's defaults"),
        number: 0,
        second_slot: false,
    }];
    let limits = Limits {
        budget: 2 << 30,
        ..Limits::NONE
    };
    let whole = pipeline::plan(&after, &image, source, Pipe::Export, &limits).expect("a plan");
    let tiles = Tiles {
        after: &after,
        image: &image,
        source,
        scale: 1.0,
        as_region: None,
        earlier: &[],
        kept: 0,
        left: 345 << 20,
        fallback: limits.budget,
        limits: &limits,
        shape: 0,
        searched: &Default::default(),
    };
    PLANNED.set(0);
    let (plans, _) = tiles
        .plan(operation(&whole, "colorequal"), 0)
        .expect("a round");
    assert_eq!(plans.len(), 1, "the whole stage as one tile");
    let sizes = (8192 / SMALLEST_TILE).ilog2() as usize + 1;
    assert_eq!(
        PLANNED.get(),
        1 + 2 * (sizes - 1) + 1,
        "two plans a size, then the fitting one"
    );
    // The same search again, as a node moved in the Colour equalizer asks: its
    // outcome known, the fitting size's plan alone.
    PLANNED.set(0);
    let (again, _) = tiles
        .plan(operation(&whole, "colorequal"), 0)
        .expect("a round");
    assert_eq!(again.len(), plans.len());
    assert_eq!(PLANNED.get(), 1, "the size found, planned once");
    // Within another budget, searched afresh.
    let tighter = Tiles {
        left: 344 << 20,
        ..tiles
    };
    PLANNED.set(0);
    tighter
        .plan(operation(&whole, "colorequal"), 0)
        .expect("a round");
    assert!(PLANNED.get() > 1);
}

/// A size whose last tile fits but whose whole tiles do not is ruled out by its first
/// tile's plan, before the others are planned: the same round within 1600 MiB, which
/// 4096's last tile fits, 1617 MiB against 1942 for its first, and 2048's first tile
/// passes, 1662 MiB, while 1024's tiles all fit.
#[test]
fn a_size_whose_whole_tiles_pass_the_budget_is_ruled_out_by_its_first() {
    let (width, height) = (4928, 3264);
    let image = ImageContext::full(width, height);
    let source = ImageDesc::rgba(width, height);
    let params = ColorEqual
        .schema()
        .resolve(&colorequal::values(&Settings::default()));
    let after = [Instance {
        operation: &ColorEqual,
        params: params.expect("darktable's defaults"),
        number: 0,
        second_slot: false,
    }];
    let limits = Limits {
        budget: 1600 << 20,
        ..Limits::NONE
    };
    let whole = pipeline::plan(&after, &image, source, Pipe::Export, &limits).expect("a plan");
    let tiles = Tiles {
        after: &after,
        image: &image,
        source,
        scale: 1.0,
        as_region: None,
        earlier: &[],
        kept: 0,
        left: limits.budget,
        fallback: limits.budget,
        limits: &limits,
        shape: 0,
        searched: &Default::default(),
    };
    PLANNED.set(0);
    let (plans, _) = tiles
        .plan(operation(&whole, "colorequal"), 0)
        .expect("a round");
    let tiles_of = |edge| export::regions([width, height], [edge, edge]).len();
    assert_eq!(plans.len(), tiles_of(1024), "1024's tiles");
    // 8192's one tile, 4096's two, 2048's first and last, then all of 1024's after its
    // first and last.
    assert_eq!(PLANNED.get(), 1 + 2 + 2 + 2 + tiles_of(1024));
}
