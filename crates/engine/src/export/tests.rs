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

use apertrust_operations::hazeremoval::HazeRemoval;
use apertrust_operations::toneequal::ToneEqual;
use apertrust_operations::{OPERATIONS, bloom, hazeremoval};
use apertrust_plugin::{
    Domain, Extent, Geometry, Kernel, Manifest, Operation, ParamValues, PrepareError, Prepared,
    Schema, Slot, Stage,
};
use apertrust_tools::testing as tools;

use super::*;
use crate::edit::{self, Edit};
use crate::gpu::GpuOptions;

/// An export handed a submission at a time, each stepped as the engine thread steps it,
/// waiting between steps, gives what one rendered here gives, bit for bit: in tiles, at
/// a size after demosaic and at finalscale's place, through bloom, whose first round of
/// tiles holds its scratch across rounds (decision 15), the operations before the tiles
/// (the raw stage on a default edit) in row strips, a step each, as beside a live
/// frame, or a step per chunk, as with none.
#[test]
fn a_handed_export_equals_one_rendered_where_it_runs() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    let image = tools::image();
    let mut instances = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
        .all()
        .unwrap();
    let settings = bloom::Settings::default();
    instances.push(Instance {
        operation: &bloom::Bloom,
        params: bloom::values(&settings),
        number: 0,
        second_slot: false,
    });
    let input = || GpuImage::upload_mosaic(&gpu, 96, 72, &tools::mosaic()).unwrap();
    // The synthetic photo is 84 × 62.
    let half = |finalscale| Resample {
        output: [42, 31],
        scale: 0.5,
        finalscale,
    };
    // And with haze removal, whose first round at full resolution comes before the
    // resample without high quality and bloom's at the export's scale after it
    // (decision 15).
    let mut hazy = instances.clone();
    hazy.push(Instance {
        operation: &hazeremoval::HazeRemoval,
        params: hazeremoval::values(&hazeremoval::Settings {
            strength: 0.9,
            distance: 0.8,
        }),
        number: 0,
        second_slot: false,
    });
    // A job's tiling, which tiles where the budget would not: two tiles across.
    let job = Tiling::AtMost {
        budget: BUDGET,
        edge: SMALLEST_TILE,
    };
    let cases = [
        (&instances, Tiling::Whole, None, 1),
        (&instances, Tiling::Tiles([24, 20]), None, 2),
        (&instances, job, None, 2),
        (&instances, Tiling::Tiles([24, 20]), Some(half(false)), 2),
        (&instances, Tiling::Tiles([24, 20]), Some(half(true)), 2),
        (&hazy, Tiling::Tiles([24, 20]), Some(half(false)), 3),
    ];
    let strips = [Some(SYNTHETIC_STRIP), None];
    for ((instances, tiling, resample, rounds), strip) in cases
        .into_iter()
        .flat_map(|case| strips.map(|strip| (case, strip)))
    {
        let at = format!("{tiling:?} at {resample:?} in {rounds} rounds, strip {strip:?}");
        let here = export_at(&gpu, instances, &image, input(), tiling, resample);
        let here = pollster::block_on(here).unwrap_or_else(|e| panic!("{at}: {e}"));
        let mut hand = Stepped::new(&gpu, strip);
        let handed = export_handing(
            &gpu,
            instances,
            &image,
            input(),
            tiling,
            resample,
            &mut hand,
        );
        let handed = pollster::block_on(handed).unwrap_or_else(|e| panic!("{at}: {e}"));
        let Stepped { steps, chunks, .. } = hand;
        let renders = steps.len();
        // Each tile's render a step per chunk (decision 112), its readback's included in
        // the last: a turn of the engine thread each, a readback taking no turn of its own
        // (spike X1); the operations before them, the raw stage on a default edit, a step
        // per strip of each pass and per pass without them, rawprepare, temperature and
        // highlights' mask, dilation, sums and inpainting in two strips, its chroma
        // (`opposed_chroma`) whole, and a step touching each new buffer before its first
        // use, its two work buffers and highlights' four scratch buffers; or, with no
        // strip's size, a step per chunk too.
        let in_parts = usize::from(tiling != Tiling::Whole && strip.is_some());
        // Each pass alone, untimed, only on a device that times passes.
        if in_parts == 1 && timed(&gpu) {
            let touches = 2 + 4;
            let before = 2 * 6 + 1 + touches;
            assert_eq!(steps[0], before, "{at}: the steps before the tiles");
        }
        assert_eq!(
            steps[in_parts..],
            chunks[in_parts..],
            "{at}: a step a chunk"
        );
        // A pass with no time yet is a chunk of its own: each pipeline's first render, on a
        // device that times passes; without timestamp queries the passes take their sizes'.
        assert!(!timed(&gpu) || chunks[in_parts] > 1, "{at}: {chunks:?}");
        assert_eq!(
            (handed.tiles, handed.rounds, handed.desc),
            (here.tiles, here.rounds, here.desc),
            "{at}"
        );
        assert_eq!(here.rounds, rounds, "{at}");
        assert!(tiling == Tiling::Whole || here.tiles > 1, "{at}: one tile");
        // Whole, one; tiled, the operations before the tiles, then each tile of each
        // round, all of the output's but haze removal's, at full resolution.
        match (tiling, rounds) {
            (Tiling::Whole, _) => assert_eq!(renders, 1, "{at}"),
            (_, 2) => assert_eq!(renders, 1 + here.tiles * 2, "{at}"),
            _ => assert!(renders > 1 + here.tiles * 2, "{at}: {renders}"),
        }
        assert!(handed.pixels == here.pixels, "{at}: the pixels differ");
    }
}

/// An export in chunks (decision 112) gives what one with each render one submission
/// gives, bit for bit, here and handed, with the operations before the tiles in parts or
/// not: untiled, its passes over the photo cut into row strips, and in tiles, through the
/// colour equalizer and, on the Bayer photo, haze removal; on a Bayer photo and an X-Trans
/// one, the first render after any in parts in more than one chunk.
#[test]
fn an_export_in_chunks_equals_one_whose_renders_are_one_submission_each() {
    use crate::pipeline::untimed_ms;
    use apertrust_operations::colorequal;
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    // So small an image hardly shows the colour equalizer at its defaults, which only
    // filter: its curves, as its tiled test has them.
    let curved = colorequal::Settings {
        param_size: 25.0,
        chroma_size: 2.0,
        saturation: [1.3, 1.0, 0.7, 1.0, 1.3, 1.0, 0.7, 1.0],
        hue: [40.0, -20.0, 0.0, 0.0, 40.0, 0.0, -45.0, 0.0],
        brightness: [1.0, 1.2, 1.0, 0.8, 1.0, 1.3, 1.0, 0.7],
        ..colorequal::Settings::default()
    };
    let haze = hazeremoval::Settings {
        strength: 0.9,
        distance: 0.8,
    };
    // Half what a pass over the 84 × 62 photo is taken to cost with no time yet, so an
    // untiled export's passes over it that take strips or bands run in two or three; only
    // its one render, untimed, sees it, so the strips are the same on every GPU.
    let photo_pass = untimed_ms(84_u64.div_ceil(16) * 62_u64.div_ceil(16));
    let in_strips = Chunking::Measured(photo_pass / 2.0);
    let tiled = Tiling::Tiles([24, 20]);
    for (photo, (image, mosaic)) in [
        ("Bayer", (tools::image(), tools::mosaic())),
        ("X-Trans", x_trans()),
    ] {
        let input = || GpuImage::upload_mosaic(&gpu, 96, 72, &mosaic).unwrap();
        let defaults = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
            .all()
            .unwrap();
        let with = |operation: &'static dyn Operation, params| {
            let mut instances = defaults.clone();
            instances.push(Instance {
                operation,
                params,
                number: 0,
                second_slot: false,
            });
            instances
        };
        let equalized = with(&colorequal::ColorEqual, colorequal::values(&curved));
        let hazy = with(&HazeRemoval, hazeremoval::values(&haze));
        let mut cases = vec![
            (&defaults, Tiling::Whole, in_strips),
            (&equalized, tiled, EXPORT_CHUNKING),
        ];
        if photo == "Bayer" {
            cases.push((&hazy, tiled, EXPORT_CHUNKING));
        }
        for (instances, tiling, chunking) in cases {
            let at = format!("{photo}, {tiling:?}");
            let run = |turns: Turns<'_>, chunking| {
                let export = render_export(
                    &gpu,
                    instances,
                    &image,
                    input(),
                    tiling,
                    None,
                    turns,
                    chunking,
                );
                pollster::block_on(export).unwrap_or_else(|e| panic!("{at}: {e}"))
            };
            let one = run(Turns::Waiting, Chunking::Whole);
            let here = run(Turns::Waiting, chunking);
            assert!(here.pixels == one.pixels, "{at}: here");
            let strips = match tiling {
                Tiling::Whole => &[None][..],
                _ => &[Some(SYNTHETIC_STRIP), None],
            };
            for &strip in strips {
                let at = format!("{at}, strip {strip:?}");
                let mut hand = Stepped::new(&gpu, strip);
                let handed = run(Turns::Handed(&mut hand), chunking);
                assert!(handed.pixels == one.pixels, "{at}: handed");
                // The first render after any in parts, untimed, in a chunk a pass where the
                // device times passes, and untiled, its passes over the photo cut into strips.
                let in_parts = usize::from(strip.is_some());
                let first = hand.chunks[in_parts];
                assert!(!timed(&gpu) || first > 1, "{at}: {:?}", hand.chunks);
                if tiling == Tiling::Whole {
                    assert!(hand.strips[0] > 0, "{at}: no strips");
                }
            }
        }
    }
}

/// An export's tile whose passes dispatch other workgroups than the tile's before it, at
/// the edges of the synthetic 84 × 62 photo in tiles of 24 × 20, keeps their times through
/// the pipeline's update, scaled by their workgroups (`Chunking::resized_time`), so in the
/// job each tile after the first takes fewer chunks than the first, untimed, a chunk a
/// pass (decision 112).
#[test]
fn an_export_s_tiles_of_another_size_keep_their_passes_times() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    // Without timestamp queries no pass has a time to keep.
    if !timed(&gpu) {
        return;
    }
    let image = tools::image();
    let instances = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
        .all()
        .unwrap();
    let input = GpuImage::upload_mosaic(&gpu, 96, 72, &tools::mosaic()).unwrap();
    let mut hand = Stepped::new(&gpu, None);
    let tiling = Tiling::Tiles([24, 20]);
    let handed = export_handing(&gpu, &instances, &image, input, tiling, None, &mut hand);
    let handed = pollster::block_on(handed).expect("the export");
    // The operations before the tiles, then each tile, in one round.
    let tiles = &hand.chunks[1..];
    assert_eq!(tiles.len(), handed.tiles, "{:?}", hand.chunks);
    assert!(tiles[0] > 1, "the first tile, untimed: {tiles:?}");
    // A slow device, lavapipe, may need more than one chunk for a tile's timed passes.
    assert!(
        tiles[1..].iter().all(|&chunks| chunks < tiles[0]),
        "{tiles:?}"
    );
}

/// An export's round of tiles after the first takes the times the round before measured
/// for the passes they share (`PassTimes`), so its first tile, through bloom's last round
/// on the synthetic 84 × 62 photo in tiles of 24 × 20, takes fewer chunks in the job than
/// the first round's first tile, untimed, a chunk a pass (decision 112).
#[test]
fn an_export_s_later_round_takes_the_times_the_round_before_measured() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    // Without timestamp queries no pass has a time to carry.
    if !timed(&gpu) {
        return;
    }
    let image = tools::image();
    let mut instances = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
        .all()
        .unwrap();
    instances.push(Instance {
        operation: &bloom::Bloom,
        params: bloom::values(&bloom::Settings::default()),
        number: 0,
        second_slot: false,
    });
    let input = GpuImage::upload_mosaic(&gpu, 96, 72, &tools::mosaic()).unwrap();
    let mut hand = Stepped::new(&gpu, None);
    let tiling = Tiling::Tiles([24, 20]);
    let handed = export_handing(&gpu, &instances, &image, input, tiling, None, &mut hand);
    let handed = pollster::block_on(handed).expect("the export");
    // The operations before the tiles, then bloom's first round and the last, each of the
    // output's tiles.
    assert_eq!(handed.rounds, 2);
    assert_eq!(hand.chunks.len(), 1 + 2 * handed.tiles, "{:?}", hand.chunks);
    let (first, last) = (hand.chunks[1], hand.chunks[1 + handed.tiles]);
    assert!(last < first, "the rounds' first tiles: {first} and {last}");
}

/// Whether `gpu` times passes, without which an export's chunks follow their passes'
/// sizes alone and no pass is a chunk of its own for want of a time.
fn timed(gpu: &GpuContext) -> bool {
    (gpu.device.features()).contains(wgpu::Features::TIMESTAMP_QUERY)
}

/// [`tools::image`] with the X-Trans colour filter array, and its mosaic, the same
/// gradient over its colours.
fn x_trans() -> (ImageContext, Vec<u16>) {
    #[rustfmt::skip]
    const X_TRANS: [u32; 36] = [
        1, 1, 0, 1, 1, 2,
        1, 1, 2, 1, 1, 0,
        2, 0, 1, 0, 2, 1,
        1, 1, 2, 1, 1, 0,
        1, 1, 0, 1, 1, 2,
        0, 2, 1, 2, 0, 1,
    ];
    let mut image = tools::image();
    let camera = image.camera.as_mut().expect("a raw's");
    camera.cfa = Some(apertrust_plugin::Pattern {
        width: 6,
        height: 6,
        values: X_TRANS.to_vec(),
    });
    let (width, height) = (96, 72);
    let mosaic = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let c = X_TRANS[((y % 6) * 6 + x % 6) as usize] as f32;
            let level =
                0.1 + 0.6 * x as f32 / width as f32 + 0.1 * c + 0.2 * y as f32 / height as f32;
            (level.min(1.0) * 4000.0).round() as u16
        })
        .collect();
    (image, mosaic)
}

/// What a strip of the synthetic mosaic binds at most in
/// [`a_handed_export_equals_one_rendered_where_it_runs`]: 66 of the 68 rows of 92
/// f32 photosites rawprepare's crop leaves, less up to an alignment, so that every
/// pass that takes strips takes two, highlights' sums, in strips of 64 rows and a row
/// above and below, and its dilation, in bands of 22 of its 24 rows, included.
const SYNTHETIC_STRIP: u64 = 24 << 10;

/// A [`Hand`] that steps each render as the engine thread steps it, waiting for its
/// work before the next, as the engine thread's polls do, and counts each render's
/// steps, those of the operations before the tiles in strips of `strip` bytes, or in
/// chunks with none, and the chunks and row strips its pipeline last took.
struct Stepped<'a> {
    gpu: &'a GpuContext,
    strip: Option<u64>,
    steps: Vec<usize>,
    chunks: Vec<usize>,
    strips: Vec<usize>,
}

impl<'a> Stepped<'a> {
    fn new(gpu: &'a GpuContext, strip: Option<u64>) -> Self {
        let (steps, chunks, strips) = (Vec::new(), Vec::new(), Vec::new());
        Self {
            gpu,
            strip,
            steps,
            chunks,
            strips,
        }
    }
}

impl Hand for Stepped<'_> {
    fn hand(&mut self, mut submit: Submit) -> Result<Rendered, TaskError> {
        self.steps.push(0);
        loop {
            *self.steps.last_mut().expect("this render's") += 1;
            let step = submit.step(self.gpu).map_err(TaskError::Failed)?;
            self.gpu.wait().unwrap();
            if let Step::Done(rendered) = step {
                self.chunks.push(rendered.pipeline.chunks());
                self.strips.push(rendered.pipeline.strips());
                return Ok(rendered);
            }
        }
    }

    fn hand_commands(&mut self, mut commands: Commands) -> Result<Readback, TaskError> {
        let step = commands.step(self.gpu).map_err(TaskError::Failed)?;
        self.gpu.wait().unwrap();
        match step {
            Step::Done(readback) => Ok(readback),
            _ => unreachable!("commands are one step"),
        }
    }

    fn wait(&mut self, mapping: &Mapping) -> Result<MapResult, TaskError> {
        // The wait after the step answered it.
        mapping.try_recv().map_err(|_| TaskError::Stopped)
    }

    fn strip(&self) -> Option<u64> {
        self.strip
    }
}

/// A job's export of the corpus's largest raws, the 7R V's 61 MP and the X-T5's 40 MP
/// X-Trans, the operations before its tiles (the raw stage on a default edit) in row
/// strips of [`STRIP_BINDING`] a step each, as beside a live frame, or a step per chunk,
/// as with none, gives what the same tiles rendered here give, bit for bit, so its file is
/// the same too.
#[test]
#[ignore = "needs the raw.pixls.us corpus: tools/fetch-raw-corpus.sh"]
fn a_job_s_raw_stage_in_strips_or_whole_exports_the_corpus_s_largest_raws_unchanged() {
    use crate::export_job::{LARGEST_TILE, STRIP_BINDING};
    use crate::raw;
    let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || {
            let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
            manifest.join("../../test-images/raw.pixls.us")
        },
        std::path::PathBuf::from,
    );
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    let tiling = Tiling::AtMost {
        budget: BUDGET,
        edge: LARGEST_TILE,
    };
    let raws = [
        "Sony/ILCE-7RM5/7RM5-LosslessCompressedLarge.ARW",
        "Fujifilm/X-T5/DSCF0021.RAF",
    ];
    for name in raws {
        let decoded = apertrust_raw::decode_file(corpus.join(name)).expect("the raw decodes");
        let input = || raw::upload(&gpu, &decoded).expect("a mosaic").unwrap();
        let image = raw::image_context(&decoded);
        let instances = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
            .all()
            .unwrap();
        let here = export_at(&gpu, &instances, &image, input(), tiling, None);
        let here = pollster::block_on(here).unwrap_or_else(|e| panic!("{name}: {e}"));
        for strip in [Some(STRIP_BINDING), None] {
            let mut hand = Stepped::new(&gpu, strip);
            let handed = export_handing(&gpu, &instances, &image, input(), tiling, None, &mut hand);
            let at = format!("{name}, strip {strip:?}");
            let handed = pollster::block_on(handed).unwrap_or_else(|e| panic!("{at}: {e}"));
            // The raw stage's seven passes, a default edit's operations before the
            // tiles, in more steps than seven, in strips; or a step a chunk.
            match strip {
                Some(_) => assert!(hand.steps[0] > 7, "{at}: {:?}", &hand.steps[..2]),
                None => assert_eq!(hand.steps[0], hand.chunks[0], "{at}"),
            }
            assert_eq!(handed.tiles, here.tiles, "{at}");
            assert!(handed.pixels == here.pixels, "{at}: the pixels differ");
        }
    }
}

/// A job's tiling always tiles, at most its edge, where the budget would run the whole
/// image, and never larger than the tiles the budget's search finds, so a budget that
/// asks for smaller tiles gets them.
#[test]
fn a_job_s_tiles_are_at_most_its_edge_and_the_budget_s() {
    let image = tools::image();
    let instances = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
        .all()
        .unwrap();
    let mosaic = ImageDesc::new(96, 72, apertrust_plugin::Format::Mosaic16);
    let whole = pipeline::plan(&instances, &image, mosaic, Pipe::Export, &Limits::NONE);
    let whole = whole.unwrap();
    let split = split(&whole.operations);
    let tiles = |budget, at_most| {
        let limits = Limits {
            budget,
            ..Limits::NONE
        };
        auto_tile(&whole, split, &instances, &image, &limits, None, at_most).unwrap()
    };
    assert_eq!(tiles(BUDGET, None), None, "the whole image fits");
    assert_eq!(tiles(BUDGET, Some(1024)), Some([1024, 1024]));
    // The 84 × 62 photo in one tile takes one byte more than this budget, and in the
    // search's next tiles, of 64, two across, it fits.
    let (_, after) = divide(&instances, &whole, split);
    let source = whole.operations[split - 1].output_desc;
    let pipe = Pipe::Tile {
        region: [0, 0, 84, 62],
        resample: None,
    };
    let one = pipeline::plan(&after, &image, source, pipe, &Limits::NONE).unwrap();
    let budget = one.bytes() - 1;
    assert_eq!(tiles(budget, None), Some([64, 64]));
    assert_eq!(tiles(budget, Some(1024)), Some([64, 64]));
}

/// An export gives its plan's notes once, the same whole and in tiles (decision 171): Lens
/// correction's Lensfun method on a camera lensfun's database lacks, which it renders
/// uncorrected.
#[test]
fn an_export_gives_its_plan_s_notes_whole_and_in_tiles() {
    use apertrust_operations::lens::{self, LENSFUN};
    use apertrust_plugin::{Note, NoteKind, Value};

    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    let image = tools::image();
    let mut instances = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
        .all()
        .unwrap();
    let mut params = ParamValues::new();
    params.set("method", Value::Choice(LENSFUN));
    params.set("camera", Value::Text(tools::UNKNOWN_CAMERA.to_owned()));
    instances.push(Instance {
        operation: &lens::Lens,
        params,
        number: 0,
        second_slot: false,
    });
    instances.sort_by(|a, b| a.slot().pipeline_order(&b.slot()));
    let note = Note {
        id: "camera_not_found",
        kind: NoteKind::NotApplied,
        text: tools::UNKNOWN_CAMERA_NOTE.to_owned(),
    };
    for (tiling, tiled) in [(Tiling::Whole, false), (Tiling::Tiles([32, 32]), true)] {
        let input = GpuImage::upload_mosaic(&gpu, 96, 72, &tools::mosaic()).unwrap();
        let exported =
            pollster::block_on(export(&gpu, &instances, &image, input, tiling)).expect("exported");
        assert_eq!(exported.tiles > 1, tiled, "{tiling:?}");
        assert_eq!(exported.notes, [("lens", 0, note.clone())], "{tiling:?}");
    }
}

/// A tiled export's line adds up its renders, the GPU's times only where the device
/// gave them all.
#[test]
fn a_tiled_export_adds_up_its_renders() {
    let render = |wall_ms, passes: &[(&'static str, f64)]| Timings {
        passes: passes.to_vec(),
        wall_ms,
    };
    let renders = [
        render(6.6, &[("rawprepare", 4.5)]),
        render(300.3, &[("rcd_step_1", 150.0), ("agx", 100.5)]),
        render(325.0, &[("rcd_step_1", 160.0), ("agx", 95.0)]),
    ];
    assert_eq!(
        exported(2, 1195.4, &renders),
        "exported 2 tiles in 1195 ms, rendering: 631.9 ms, GPU: 510.0 ms"
    );
    let untimed = [render(6.6, &[("rawprepare", f64::NAN)]), render(300.0, &[])];
    assert_eq!(
        exported(1, 400.0, &untimed),
        "exported 1 tile in 400 ms, rendering: 306.6 ms"
    );
    // Without its renders' timings, as on a device without timestamp queries.
    assert_eq!(exported(3, 812.4, &[]), "exported 3 tiles in 812 ms");
}

/// A run's side of the resample is its place in the plan (decision 15), not whether
/// its stage at the pipe's scale differs from its stage at full resolution. The two
/// rules agree wherever an export can tell them apart: before the resample the stage
/// at the pipe's scale is the stage itself, and after it the output, which equals the
/// stage only at a scale of exactly 1, where a round in the output's tiles and one in
/// tiles at full resolution take the same tiles and make the same pixels. So only
/// this test, of the rule itself, fails under the extents': the tone equalizer after
/// a resample at 1 is past it, its stage at the export's scale its stage, and haze
/// removal before it is not.
#[test]
fn a_runs_side_of_the_resample_is_its_place_in_the_plan() {
    use apertrust_operations::hazeremoval::HazeRemoval;
    use apertrust_operations::toneequal::ToneEqual;
    use apertrust_plugin::ParamValues;
    let [width, height] = [96, 64];
    let instances =
        [&ToneEqual as &dyn apertrust_plugin::Operation, &HazeRemoval].map(|operation| Instance {
            operation,
            params: ParamValues::new(),
            number: 0,
            second_slot: false,
        });
    let resample = Resample {
        output: [width, height],
        scale: 1.0,
        finalscale: false,
    };
    let whole = pipeline::plan(
        &instances,
        &ImageContext::full(width, height),
        ImageDesc::rgba(width, height),
        Pipe::Resampled(resample),
        &Limits::NONE,
    )
    .unwrap();
    let ids: Vec<&str> = whole.operations.iter().map(|op| op.id).collect();
    assert_eq!(ids, ["hazeremoval", "toneequal"], "no pass at a scale of 1");
    assert_eq!(whole.resample, Some(1..1));
    let tone = &whole.operations[1].output_desc;
    assert_eq!(tone.scaled_extent, tone.extent);
    assert!(past_the_resample(&whole, "toneequal"));
    assert!(!past_the_resample(&whole, "hazeremoval"));
}

#[test]
fn tiles_cover_the_image_and_none_is_narrower_than_demosaic_needs() {
    let check = |length: u32, size: u32| {
        let spans = spans(length, size);
        assert_eq!(
            spans.len(),
            length.div_ceil(size) as usize,
            "{length} by {size}"
        );
        let mut next = 0;
        for &(start, span) in &spans {
            assert_eq!(start, next, "{length} by {size}: {spans:?}");
            assert!(span <= size, "{length} by {size}: {spans:?}");
            if spans.len() > 1 {
                assert!(
                    span >= NARROWEST_TILE.min(size / 2),
                    "{length} by {size}: {spans:?}"
                );
            }
            next += span;
        }
        assert_eq!(next, length);
        spans
    };
    // The 7R V's declared width in tiles of 4096: the last is wide enough as it is.
    assert_eq!(check(9504, 4096), [(0, 4096), (4096, 4096), (8192, 1312)]);
    // One pixel over a tile: the last two share it.
    assert_eq!(check(8193, 4096), [(0, 4096), (4096, 2048), (6144, 2049)]);
    for length in [1, 31, 32, 33, 98, 1000, 6336, 9504] {
        for size in [24, 37, 64, 256, 2048, 8192] {
            check(length, size);
        }
    }
}

/// A test operation's manifest, at `order` in camera RGB.
const fn manifest(id: &'static str, order: f32) -> Manifest {
    Manifest {
        id,
        version: 1,
        slot: Slot {
            stage: Stage::CameraRgb,
            order,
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
    }
}

static LEAD: Manifest = manifest("lead", 13.0);
static MAGNIFY: Manifest = manifest("magnify", 15.5);
static NO_PARAMS: Schema = Schema {
    version: 1,
    params: &[],
};
static NO_KERNEL: Kernel = Kernel {
    name: "planned only",
    wgsl: "",
    derivatives: false,
};

/// A per-pixel operation before haze removal, so an export of an RGBA image starts its
/// tiles after it, as after the raw stage.
struct Lead;

impl Operation for Lead {
    fn manifest(&self) -> &'static Manifest {
        &LEAD
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        &NO_KERNEL
    }

    fn prepare(
        &self,
        _: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        Ok(Prepared::per_pixel(input, Vec::new(), Vec::new()))
    }
}

/// A geometry between haze removal and the tone equalizer that magnifies its stage
/// twice, its output twice as large on each side, as lens correction's scale or rotate
/// and perspective's autoscale magnify (decision 16).
struct Magnify;

impl Geometry for Magnify {
    fn extent(&self, [width, height]: [u32; 2]) -> [u32; 2] {
        [2 * width, 2 * height]
    }

    fn input_region(&self, input: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
        let [stage_width, stage_height] = input.scaled;
        let right = (x + width).div_ceil(2).min(stage_width);
        let bottom = (y + height).div_ceil(2).min(stage_height);
        [x / 2, y / 2, right - x / 2, bottom - y / 2]
    }

    fn forward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([2.0 * x, 2.0 * y])
    }

    fn backward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([x / 2.0, y / 2.0])
    }

    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        false
    }
}

impl Operation for Magnify {
    fn manifest(&self) -> &'static Manifest {
        &MAGNIFY
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        &NO_KERNEL
    }

    /// Its output region, from its input region.
    fn prepare(
        &self,
        _: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let [.., width, height] = image
            .output_region
            .expect("a geometry is told its output region");
        let mut prepared = Prepared::per_pixel(input, Vec::new(), Vec::new());
        (prepared.output.width, prepared.output.height) = (width, height);
        Ok(prepared)
    }

    fn geometry(&self, _: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        Some(Box::new(Magnify))
    }
}

static CENTRE: Manifest = manifest("centre", 15.5);

/// A geometry between haze removal and the tone equalizer that keeps its stage's size
/// and magnifies its centre half twice, nearest neighbour, as lens correction's scale
/// may: the whole output needs only that half, the window before it (decision 16).
struct Centre;

/// The corner of the centre half of a stage of `size`.
fn centre_corner(size: [u32; 2]) -> [u32; 2] {
    size.map(|side| side / 4)
}

impl Geometry for Centre {
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        input
    }

    fn input_region(&self, input: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
        let [left, top] = centre_corner(input.scaled);
        let [stage_width, stage_height] = input.scaled;
        let right = (left + (x + width).div_ceil(2)).min(stage_width);
        let bottom = (top + (y + height).div_ceil(2)).min(stage_height);
        let [x, y] = [left + x / 2, top + y / 2];
        [x, y, right - x, bottom - y]
    }

    fn forward(&self, input: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [left, top] = centre_corner(input).map(|side| side as f32);
        Some([2.0 * (x - left), 2.0 * (y - top)])
    }

    fn backward(&self, input: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [left, top] = centre_corner(input).map(|side| side as f32);
        Some([left + x / 2.0, top + y / 2.0])
    }

    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        false
    }
}

/// The centre's kernel: each output pixel from the input pixel at half its place in the
/// stage, the input its input region, whose corner is half the output region's.
const CENTRE_WGSL: &str = r#"
struct Header {
    width: u32, height: u32, origin_x: u32, origin_y: u32,
    full_width: u32, full_height: u32, scale: f32, repeat: u32,
    input_base: u32, output_base: u32, reserved0: u32, reserved1: u32,
}
struct Params { header: Header, region_x: u32, region_y: u32, input_width: u32, pad0: u32 }

@group(0) @binding(0) var<storage, read> input: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> output: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.header.width || id.y >= params.header.height) { return; }
    let x = (params.region_x + id.x) / 2u - params.region_x / 2u;
    let y = (params.region_y + id.y) / 2u - params.region_y / 2u;
    output[id.y * params.header.width + id.x] = input[y * params.input_width + x];
}
"#;

static CENTRE_KERNEL: Kernel = Kernel {
    name: "centre",
    wgsl: CENTRE_WGSL,
    derivatives: false,
};

impl Operation for Centre {
    fn manifest(&self) -> &'static Manifest {
        &CENTRE
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        &CENTRE_KERNEL
    }

    /// Its output region, from its input region.
    fn prepare(
        &self,
        _: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let [x, y, width, height] = image
            .output_region
            .expect("a geometry is told its output region");
        let params = [x, y, input.width, 0]
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let mut prepared = Prepared::per_pixel(input, params, Vec::new());
        (prepared.output.width, prepared.output.height) = (width, height);
        Ok(prepared)
    }

    fn geometry(&self, _: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        Some(Box::new(Centre))
    }
}

/// Whether every tile of every round of an export of `whole` in tiles of `edge`, planned
/// as `render_export` plans them, fits `limits`: binds within them, and its buffers but
/// the whole-image scratch the export holds come within the budget. Each round named by
/// its operation, the last round by "last".
fn rounds_fit(
    whole: &Plan,
    instances: &[Instance],
    image: &ImageContext,
    limits: &Limits,
    resample: Option<Resample>,
    edge: u32,
) -> Vec<(&'static str, bool)> {
    let (split, _) = split_at_size(whole);
    let runs = runs(&whole.operations, split);
    let (_, after) = divide(instances, whole, split);
    let regions = regions(output_extent(whole), [edge, edge]);
    let rounds = TileRounds {
        whole,
        after: &after,
        image,
        source: whole.operations[split - 1].output_desc,
        regions: &regions,
        size: [edge, edge],
        resample,
        limits,
    };
    let fit = |plans: Vec<Plan>| {
        plans.iter().all(|plan| {
            plan.binds_within(limits) && plan.bytes() - held_bytes(plan, &runs) <= limits.budget
        })
    };
    let mut fits: Vec<(&'static str, bool)> = (0..runs.len())
        .map(|k| (runs[k], fit(rounds.first(runs[k], &runs[..k]).unwrap())))
        .collect();
    fits.push(("last", fit(rounds.last(&runs).unwrap())));
    fits
}

/// The tiles `auto_tile` picks for an export of a 1536 by 1024 RGBA image fit every
/// round, each first round's tiles in their own stage at their own scale: haze removal
/// before a geometry that magnifies twice, whose tiles of its stage at the output's edge
/// are four times those of the output walked back to it, and the tone equalizer after
/// one, each at full size, upscaled twice and downscaled to half, under a tight binding
/// and under a budget of 32 MiB. Sized on the last round's tiles alone, haze removal's
/// first round at full size took more than the budget.
#[test]
fn every_round_of_an_auto_tiled_export_fits() {
    let [width, height] = [1536, 1024];
    let image = ImageContext::full(width, height);
    // Of the output, twice the image on each side.
    let resample = |scale: f64| Resample {
        output: [width, height].map(|side| (f64::from(2 * side) * scale) as u32),
        scale: scale as f32,
        finalscale: scale > 1.0,
    };
    // Each binding less than the output's RGBA image, 96 MiB, and more than the
    // whole-image scratch the export binds whole: haze removal's, 16 bytes a pixel of its
    // stage, 24 MiB.
    let cases: [(&str, [&dyn Operation; 3], u64); 2] = [
        (
            "haze removal before it",
            [&Lead, &HazeRemoval, &Magnify],
            32 << 20,
        ),
        (
            "the tone equalizer after it",
            [&Lead, &Magnify, &ToneEqual],
            8 << 20,
        ),
    ];
    for (name, operations, binding) in cases {
        let instances = operations.map(|operation| Instance {
            operation,
            params: ParamValues::new(),
            number: 0,
            second_slot: false,
        });
        for resample in [None, Some(resample(2.0)), Some(resample(0.5))] {
            let binding = Limits {
                binding,
                ..Limits::NONE
            };
            let budget = Limits {
                budget: 32 << 20,
                ..Limits::NONE
            };
            for limits in [binding, budget] {
                let scale = resample.map_or(1.0, |resample| resample.scale);
                let case = format!("{name} at {scale}, {limits:?}");
                let pipe = resample.map_or(Pipe::Export, Pipe::Resampled);
                let input = ImageDesc::rgba(width, height);
                let whole = pipeline::plan(&instances, &image, input, pipe, &limits).unwrap();
                let (split, _) = split_at_size(&whole);
                // Always tiles, from the search's largest edge, as a job's export does.
                let tiles = auto_tile(
                    &whole,
                    split,
                    &instances,
                    &image,
                    &limits,
                    resample,
                    Some(8192),
                );
                let [edge, _] = tiles.unwrap().expect("tiles");
                let fits = rounds_fit(&whole, &instances, &image, &limits, resample, edge);
                assert_eq!(fits.len(), 2, "{case}: a first round and the last");
                assert!(
                    fits.iter().all(|&(_, fits)| fits),
                    "{case}: {edge}: {fits:?}"
                );
            }
        }
    }
}

/// Haze removal before a geometry that keeps its stage's size and reads its centre
/// half, at full size with no resample: its first round's tiles cover the window the
/// whole plan tells it, each plan told that window, and the export in tiles of several
/// edges, one off the 16-pixel grid, equals the untiled one bit for bit. A bright corner
/// outside the window would move its estimates were they taken over the whole stage.
#[test]
fn a_run_before_a_size_keeping_geometry_is_tiled_over_its_window() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    let [width, height] = [1536, 1024];
    let image = ImageContext::full(width, height);
    let haze = Instance {
        operation: &HazeRemoval as &dyn Operation,
        params: hazeremoval::values(&hazeremoval::Settings {
            strength: 0.6,
            distance: 0.5,
        }),
        number: 0,
        second_slot: false,
    };
    let instances = [
        haze,
        Instance {
            operation: &Centre,
            params: ParamValues::new(),
            number: 0,
            second_slot: false,
        },
    ];
    let scene: Vec<[f32; 4]> = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let (fx, fy) = (x as f32 / width as f32, y as f32 / height as f32);
            if fx < 0.1 && fy < 0.1 {
                return [0.98, 0.97, 0.99, 1.0];
            }
            [0.2 + 0.6 * fx, 0.3 + 0.4 * fy, 0.5 - 0.3 * fx * fy, 1.0]
        })
        .collect();
    let exported = |tiling| {
        let input = GpuImage::upload(&gpu, width, height, &scene).unwrap();
        pollster::block_on(export(&gpu, &instances, &image, input, tiling)).unwrap()
    };
    let whole = pipeline::plan(
        &instances,
        &image,
        ImageDesc::rgba(width, height),
        Pipe::Export,
        &Limits::NONE,
    )
    .unwrap();
    let window = [width / 4, height / 4, width / 2, height / 2];
    let haze = whole.operations.iter().find(|op| op.id == "hazeremoval");
    assert_eq!(
        haze.unwrap().window,
        Some(window),
        "the whole plan's window"
    );
    let untiled = exported(Tiling::Whole);
    assert_eq!((untiled.tiles, untiled.rounds), (1, 1));

    let (split, _) = split_at_size(&whole);
    let (_, after) = divide(&instances, &whole, split);
    for edge in [512, 200, 1000] {
        let regions = regions(output_extent(&whole), [edge, edge]);
        let rounds = TileRounds {
            whole: &whole,
            after: &after,
            image: &image,
            source: whole.operations[split - 1].output_desc,
            regions: &regions,
            size: [edge, edge],
            resample: None,
            limits: &Limits::NONE,
        };
        let plans = rounds.first("hazeremoval", &[]).unwrap();
        let tiles: Vec<[u32; 4]> = plans
            .iter()
            .map(|plan| match plan.pipe {
                Pipe::Tile { region, .. } => region,
                pipe => panic!("{edge}: a first round's plan of {pipe:?}"),
            })
            .collect();
        let told = |plan: &Plan| {
            let haze = plan.operations.iter().find(|op| op.id == "hazeremoval");
            haze.unwrap().window
        };
        assert!(
            plans.iter().all(|plan| told(plan) == Some(window)),
            "{edge}: each tile told the window"
        );
        let [x, y, w, h] = window;
        let inside = |&[tx, ty, tw, th]: &[u32; 4]| {
            tx >= x && ty >= y && tx + tw <= x + w && ty + th <= y + h
        };
        assert!(
            tiles.iter().all(inside),
            "{edge}: {tiles:?} leave {window:?}"
        );
        let left = tiles.iter().map(|t| t[0]).min();
        let top = tiles.iter().map(|t| t[1]).min();
        let right = tiles.iter().map(|t| t[0] + t[2]).max();
        let bottom = tiles.iter().map(|t| t[1] + t[3]).max();
        assert_eq!(
            [left, top, right, bottom],
            [Some(x), Some(y), Some(x + w), Some(y + h)],
            "{edge}: {tiles:?} cover {window:?}"
        );

        let tiled = exported(Tiling::Tiles([edge, edge]));
        assert_eq!(tiled.rounds, 2, "{edge}");
        if let Some(i) = (tiled.pixels.iter().zip(&untiled.pixels)).position(|(a, b)| a != b) {
            panic!(
                "tiles of {edge}: pixel ({}, {}) is {:?} tiled, {:?} whole",
                i as u32 % width,
                i as u32 / width,
                tiled.pixels[i],
                untiled.pixels[i]
            );
        }
    }
}
