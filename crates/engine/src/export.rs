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

//! Exports (`docs/engine.md`, Tiling): the whole image at full resolution, in tiles
//! when it would not fit (decision 13). The operations up to the raw stage's last one
//! that needs the whole image, a whole-image pass's (highlight reconstruction so far),
//! run once over it; the rest run tile by tile, each tile from a copy of the part of
//! that image it needs, and each finished tile is read back into the output image. An
//! operation with whole-image passes after demosaic, the tone equalizer's mask, takes a
//! first round of tiles that builds their result in scratch the export holds, before
//! the last round renders the tiles (decision 15). A tiled export equals an untiled one
//! bit for bit. On a GPU that binds less than the image at once, the operations before
//! the tiles run in row strips, and each tile copies from a window of their output
//! (decision 14). Tiles are regions of the output image, after any operation that moves
//! pixels, and a tile copies the region its operations read back through it (decision
//! 16). An export at a size resamples as darktable does, after demosaic or at
//! finalscale's place, its tiles regions of the output at its scale walked back through
//! the resample's plans, so a tiled export at a size equals an untiled one too (decision
//! 56); without high quality it resamples after haze removal while that is planned. A
//! first round there takes tiles of the image its whole-image passes cover: at full
//! resolution before the resample, and the output's own at the export's scale after it,
//! so one export may take both (decision 15).
//!
//! A session's export job shares the GPU with the viewport (`export_handing`, decision 56):
//! it plans, compiles and allocates where it runs, on the job's worker, and hands each
//! render the export makes to the engine thread as a `Submit`, a step per chunk of bounded
//! GPU time (decision 112), each finished tile read back through a mapping the worker
//! waits for, which the engine thread's polls give. It always tiles, its tiles at most
//! [`Tiling::AtMost`]'s edge (spike X1). Beside a live frame the operations before the
//! tiles (the raw stage on a default edit) take a step per pass, a pass in row strips of
//! the size the job gives a step per strip, each buffer they make touched in a step of its
//! own first; with nothing live sharing the GPU they take a step per chunk, as the tiles
//! do. The renders and their order are [`export_at`]'s, and
//! strips change only how a pass dispatches (decision 14), so the two give the same pixels.

use std::sync::mpsc;
use std::time::Instant;

use apertrust_plugin::{ImageContext, ImageDesc, Note, PassKind, Resource};
use thiserror::Error;

use crate::compute::{ComputeError, GpuImage, Timings, read_back};
use crate::gpu::GpuContext;
use crate::jobs::{GpuTask, Step, TaskError};
pub use crate::pipeline::BUDGET;
use crate::pipeline::{
    self, AsRegion, CHUNK_BOUND, Chunking, Chunks, Instance, Limits, Parts, PassTimes, Pipe,
    Pipeline, Plan, PlanError, Recording, Resample, SMALLEST_TILE, reads_the_whole_image, runs,
    split,
};
use crate::raw_histogram;

/// The narrowest tile a row or column of tiles may end with. A tile at the image's edge
/// gets the operations' border on one side only, demosaic's 12 so far, and demosaic needs
/// 16 photosites, 20 for RCD; a last tile narrower than this shares its width with the
/// one before it instead.
const NARROWEST_TILE: u32 = 32;

/// How an export is cut up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tiling {
    /// Tiles only when the whole image would take more than `budget` bytes of GPU
    /// memory or a buffer larger than the adapter can bind, then the largest square
    /// tiles that fit.
    Auto { budget: u64 },
    /// The whole image at once.
    Whole,
    /// Tiles of at most this many pixels across and down.
    Tiles([u32; 2]),
    /// Always tiles, even where the whole image fits, square ones of at most `edge`
    /// pixels, or the smaller ones `Auto`'s search finds within `budget`: a session's
    /// export job, each of whose tiles is a render beside the viewport (spike X1).
    /// `edge` must be a power of two of at least the search's smallest tile, 64, one of
    /// the sizes the search tries, so that its tiles are those it would find below
    /// `edge`.
    AtMost { budget: u64, edge: u32 },
}

/// A finished export: RGBA in the output profile's encoding, rows top to bottom.
pub struct Exported {
    pub desc: ImageDesc,
    pub pixels: Vec<[f32; 4]>,
    /// How many tiles it took; 1 when the image ran whole.
    pub tiles: usize,
    /// How many rounds of tiles: one, and one more per operation whose whole-image
    /// passes after demosaic took a first round (decision 15); 1 when it ran whole.
    pub rounds: usize,
    /// Its plan's notes (decision 171), each with its operation and its instance's number,
    /// in pipeline order, as [`Plan::notes`] gives them: the same whether it ran whole or
    /// in tiles. A client names each by its tool ([`crate::session::tool_notes`]).
    pub notes: Vec<(&'static str, u32, Note)>,
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error(transparent)]
    Compute(#[from] ComputeError),
    #[error(
        "no tiles down to {SMALLEST_TILE} pixels fit the GPU, which binds at most {:.1} MiB at once, within the {:.0} MiB budget",
        *binding as f64 / (1 << 20) as f64,
        *budget as f64 / (1 << 20) as f64
    )]
    NoTiles { binding: u64, budget: u64 },
    /// Whole-image scratch an export holds across its rounds of tiles, which no tile
    /// size makes smaller and which is bound whole, larger than the GPU binds or makes
    /// at once (decision 15), until decision 15's image-shaped scratch in row strips.
    #[error(
        "{operation}'s {pass} binds {:.1} MiB of whole-image scratch at once, which no tile size makes smaller, more than the GPU allows ({:.1} MiB)",
        *bytes as f64 / (1 << 20) as f64,
        *limit as f64 / (1 << 20) as f64
    )]
    HeldScratch {
        operation: &'static str,
        pass: &'static str,
        bytes: u64,
        limit: u64,
    },
    /// An operation whose pass binds more of its input at once than the GPU allows even
    /// in the smallest tiles: its tile's pixels sample across its input, as a geometry's
    /// may near a projection's pole or where its map folds, so no tile size makes the
    /// region it reads smaller (decision 16).
    #[error(
        "{operation}'s {pass} binds {:.1} MiB of its input at once even in tiles of {SMALLEST_TILE} pixels, more than the GPU allows ({:.1} MiB), so no tile size fits it",
        *bytes as f64 / (1 << 20) as f64,
        *limit as f64 / (1 << 20) as f64
    )]
    SpreadInput {
        operation: &'static str,
        pass: &'static str,
        bytes: u64,
        limit: u64,
    },
    /// A render handed to the engine thread did not come back: the job was cancelled,
    /// the engine stopped, or its step failed.
    #[error(transparent)]
    Handed(#[from] TaskError),
}

/// Renders `instances` over the whole image of `input` at full resolution, tiled as
/// `tiling` says.
pub async fn export(
    gpu: &GpuContext,
    instances: &[Instance<'_>],
    image: &ImageContext,
    input: GpuImage,
    tiling: Tiling,
) -> Result<Exported, ExportError> {
    export_at(gpu, instances, image, input, tiling, None).await
}

/// Renders `instances` over the whole image of `input`, at full resolution or at the
/// size `resample` gives, tiled as `tiling` says (decision 56).
pub async fn export_at(
    gpu: &GpuContext,
    instances: &[Instance<'_>],
    image: &ImageContext,
    input: GpuImage,
    tiling: Tiling,
    resample: Option<Resample>,
) -> Result<Exported, ExportError> {
    let turns = Turns::Waiting;
    render_export(
        gpu,
        instances,
        image,
        input,
        tiling,
        resample,
        turns,
        EXPORT_CHUNKING,
    )
    .await
}

/// How an export's renders are submitted (decision 112): in chunks within the live frame's
/// bound by their passes' measured times, a pass with no time yet a chunk of its own, and
/// a pass longer than the bound in row strips where it takes them, so that no submission
/// of an export runs for seconds, past a driver's limit, amdgpu's 2 s: on a 61 MP photo
/// the guided filter's whole-image passes in one ran 1.7 s on the M4.
pub(crate) const EXPORT_CHUNKING: Chunking = Chunking::Measured(CHUNK_BOUND);

/// What a thread that may not submit does with each of an export's renders: hands it to the
/// thread that may, the engine thread for a session's job, and waits for its submissions to
/// be made, a step per chunk; then, where it reads the render back, waits for the
/// readback's mapping, which that thread's polls give. Both waits return at a cancel.
pub(crate) trait Hand {
    /// Hands `submit` and waits for its steps.
    fn hand(&mut self, submit: Submit) -> Result<Rendered, TaskError>;
    /// Hands `commands`, the engine's own, and waits for their step, which asks for their
    /// readback's mapping: the raw's histogram's count (decision 87).
    fn hand_commands(&mut self, commands: Commands) -> Result<Readback, TaskError>;
    /// Waits for a readback's mapping.
    fn wait(&mut self, mapping: &Mapping) -> Result<MapResult, TaskError>;
    /// The most bytes a row strip of a pass before the tiles binds of an image, asked as
    /// each export's operations before the tiles are planned: the passes that take strips
    /// run in strips of it, a step each, and every pass is a step. `None` where no live
    /// frame shares the GPU, as in the CLI's session: those operations then take a step
    /// per chunk, as the tiles do, fewer steps than a pass's (spike X1).
    fn strip(&self) -> Option<u64>;
}

/// A readback's mapping, as wgpu answers it.
pub(crate) type MapResult = Result<(), wgpu::BufferAsyncError>;

/// Where a readback's mapping is heard.
pub(crate) type Mapping = mpsc::Receiver<MapResult>;

/// [`export_at`] for a session's export job, run on the job's worker (decision 57):
/// planned, compiled and allocated there, and each render handed through `hand` as a
/// [`Submit`], which the engine thread steps after the live frame, so it only ever makes
/// submissions and asks for readbacks' mappings, never waiting for either. Where
/// [`Hand::strip`] gives a size, the operations before the tiles take a step per pass, a
/// pass that takes row strips planned in strips whose windows bind at most its bytes, a
/// step per strip; where it gives none, in chunks as the rest. Each render in chunks is
/// timed, its times read through a mapping the worker waits for, so the perf line adds
/// them up as [`export_at`]'s.
pub(crate) async fn export_handing(
    gpu: &GpuContext,
    instances: &[Instance<'_>],
    image: &ImageContext,
    input: GpuImage,
    tiling: Tiling,
    resample: Option<Resample>,
    hand: &mut dyn Hand,
) -> Result<Exported, ExportError> {
    let turns = Turns::Handed(hand);
    render_export(
        gpu,
        instances,
        image,
        input,
        tiling,
        resample,
        turns,
        EXPORT_CHUNKING,
    )
    .await
}

/// How an export's renders reach the GPU.
enum Turns<'a> {
    /// Rendered and read back here, waiting for each and timing the renders, as a caller
    /// with the GPU to itself does.
    Waiting,
    /// Handed to another thread ([`export_handing`]), the operations before the tiles in
    /// parts, a step each, where it gives a strip's size.
    Handed(&'a mut dyn Hand),
}

/// [`export_at`], its renders reaching the GPU as `turns` says, each submitted as
/// `chunking` says, [`EXPORT_CHUNKING`] but in a test.
#[expect(
    clippy::too_many_arguments,
    reason = "an export's inputs and how it runs"
)]
#[expect(
    clippy::too_many_lines,
    reason = "an export's parts in order: the operations before the tiles, then each round of tiles"
)]
async fn render_export(
    gpu: &GpuContext,
    instances: &[Instance<'_>],
    image: &ImageContext,
    input: GpuImage,
    tiling: Tiling,
    resample: Option<Resample>,
    mut turns: Turns<'_>,
    chunking: Chunking,
) -> Result<Exported, ExportError> {
    let start = Instant::now();
    let image = &with_raw_histogram(gpu, instances, image, &input, &mut turns).await?;
    let pipe = resample.map_or(Pipe::Export, Pipe::Resampled);
    let limits = match tiling {
        Tiling::Auto { budget } | Tiling::AtMost { budget, .. } => Limits {
            budget,
            ..Limits::of(gpu)
        },
        Tiling::Whole | Tiling::Tiles(_) => Limits::of(gpu),
    };
    let whole = pipeline::plan(instances, image, input.desc(), pipe, &limits)?;
    let notes = (whole.notes().into_iter())
        .map(|(operation, instance, note)| (operation, instance, note.clone()))
        .collect();
    // The parts before the tiles and the first rounds' tiles leave colorout out, so every
    // part is planned with the whole export's output profile (decision 26), and those
    // after temperature with what it applied (decision 27).
    let image = &ImageContext {
        output_profile: whole.image.output_profile,
        applied_white_balance: whole.image.applied_white_balance,
        ..image.clone()
    };
    let (split, resampled) = split_at_size(&whole);
    let size = match tiling {
        Tiling::Whole => None,
        Tiling::Tiles(size) => Some(size),
        Tiling::Auto { .. } => auto_tile(&whole, split, instances, image, &limits, resample, None)?,
        Tiling::AtMost { edge, .. } => {
            debug_assert!(
                edge.is_power_of_two() && edge >= SMALLEST_TILE,
                "Tiling::AtMost's edge, {edge}, is not a power of two of at least {SMALLEST_TILE}"
            );
            auto_tile(
                &whole,
                split,
                instances,
                image,
                &limits,
                resample,
                Some(edge),
            )?
        }
    };
    let Some([tile_width, tile_height]) = size.filter(|_| split < whole.operations.len()) else {
        let mut pipeline = Pipeline::new(gpu, whole, input).await?;
        pipeline.set_chunking(chunking);
        let desc = pipeline.output().desc();
        let (_, pixels) = render_and_read(pipeline, gpu, &mut turns, &mut Vec::new())?;
        return Ok(Exported {
            desc,
            pixels,
            tiles: 1,
            rounds: 1,
            notes,
        });
    };
    let runs = runs(&whole.operations, split);

    // The operations before the tiles (the raw stage on a default edit), once over the
    // whole image, at the export's size once they take in its resample; only their output
    // is kept. Handed beside a live frame, in row strips of the job's size where a pass
    // takes them, which change only how it dispatches (decision 14), each strip, each pass
    // and each touch of a new buffer a step; with none, in chunks as the tiles.
    let (before, after) = divide(instances, &whole, split);
    let before_pipe = match resample {
        Some(resample) if resampled => Pipe::Resampled(in_its_stage(&whole, resample)),
        _ => Pipe::Export,
    };
    let strip = match &turns {
        Turns::Waiting => None,
        Turns::Handed(hand) => hand.strip(),
    };
    let before_limits = Limits {
        binding: strip.map_or(limits.binding, |strip| limits.binding.min(strip)),
        ..limits
    };
    let mut prefix = Pipeline::new(
        gpu,
        pipeline::plan(&before, image, input.desc(), before_pipe, &before_limits)?,
        input,
    )
    .await?;
    prefix.set_chunking(chunking);
    let mut renders = Vec::new();
    let prefix = match strip {
        Some(_) => render_in_parts(prefix, gpu, &mut turns, &mut renders)?,
        None => render(prefix, gpu, &mut turns, &mut renders)?,
    };
    let source = prefix.output().clone();
    drop(prefix);

    // Tiles of the output image, after any geometry (decision 16), at the export's size
    // (decision 56).
    let extent = output_extent(&whole);
    let regions = regions(extent, [tile_width, tile_height]);
    tracing::debug!(
        target: "pipe",
        "export: {} tiles, up to {tile_width}×{tile_height}, after {}{}",
        regions.len(),
        whole.operations[split - 1].id,
        match runs.len() {
            0 => String::new(),
            n => format!(", {} rounds for {}", n + 1, runs.join(", ")),
        }
    );
    let rounds = TileRounds {
        whole: &whole,
        after: &after,
        image,
        source: source.desc(),
        regions: &regions,
        size: [tile_width, tile_height],
        resample,
        limits: &limits,
    };
    let mut held: Vec<(&'static str, Vec<Option<wgpu::Buffer>>)> = Vec::new();
    // The times each round measured, which the rounds after it take for the passes they
    // share, so their first tiles are cut by them too (decision 112).
    let mut measured = PassTimes::default();
    for &run in &runs {
        let earlier: Vec<&str> = held.iter().map(|&(id, _)| id).collect();
        let plans = rounds.first(run, &earlier)?;
        let mut tiles =
            Pipeline::holding(gpu, largest(&plans).clone(), source.clone(), &held).await?;
        tiles.set_chunking(chunking);
        held.push((run, tiles.scratch_of(run).into_iter().map(Some).collect()));
        for plan in plans {
            tiles = tiles.update_holding(gpu, plan, &held).await?;
            tiles.take_pass_times(&measured);
            tiles = render(tiles, gpu, &mut turns, &mut renders)?;
        }
        tiles.keep_pass_times(&mut measured);
    }

    let earlier: Vec<&str> = held.iter().map(|&(id, _)| id).collect();
    let plans = rounds.last(&earlier)?;
    // Buffers for the largest tile, so every other one fits them.
    let mut tiles = Pipeline::holding(gpu, largest(&plans).clone(), source, &held).await?;
    tiles.set_chunking(chunking);
    let (width, height) = (extent[0] as usize, extent[1] as usize);
    let mut pixels = vec![[0.0; 4]; width * height];
    for (region, plan) in regions.iter().zip(plans) {
        tiles = tiles.update_holding(gpu, plan, &held).await?;
        tiles.take_pass_times(&measured);
        let output = tiles.output();
        let [x, y, w, h] = region.map(|v| v as usize);
        assert_eq!(
            (output.width() as usize, output.height() as usize),
            (w, h),
            "a tile renders its region"
        );
        let tile;
        (tiles, tile) = render_and_read(tiles, gpu, &mut turns, &mut renders)?;
        for row in 0..h {
            let to = (y + row) * width + x;
            pixels[to..to + w].copy_from_slice(&tile[row * w..(row + 1) * w]);
        }
    }
    tracing::debug!(
        target: "perf",
        "{}",
        exported(regions.len(), start.elapsed().as_secs_f64() * 1e3, &renders)
    );
    Ok(Exported {
        desc: ImageDesc::rgba(extent[0], extent[1]),
        pixels,
        tiles: regions.len(),
        rounds: 1 + runs.len(),
        notes,
    })
}

/// An export's rounds of tiles of `size`, the output image cut as `regions`, through
/// `after`, the operations in the tiles, from `source`, the image the tiles start from.
struct TileRounds<'a> {
    whole: &'a Plan,
    after: &'a [Instance<'a>],
    image: &'a ImageContext,
    source: ImageDesc,
    regions: &'a [[u32; 4]],
    size: [u32; 2],
    resample: Option<Resample>,
    limits: &'a Limits,
}

impl TileRounds<'_> {
    /// The plans of the first round of `run`, binding the results of the operations
    /// `earlier` names.
    fn first(&self, run: &'static str, earlier: &[&str]) -> Result<Vec<Plan>, PlanError> {
        let TileRounds {
            whole,
            after,
            image,
            source,
            regions,
            size: [tile_width, tile_height],
            resample,
            limits,
        } = *self;
        let extent = output_extent(whole);
        // A first round of tiles per operation with whole-image passes after demosaic
        // (decision 15): each tile runs up to it and through its whole-image passes that read
        // its input, writing its part of their result into scratch the export holds, and the
        // last tile then runs the passes that read only scratch. Its tiles grow to the right
        // and below by its operation's overlap, a pixel unless it says more, so a grid sample
        // on a tile's edge reads its next node there.
        // Each run's tiles are of the image it covers, by its place against the resample in
        // the plan (decision 15): after the resample, or at full size, the output image's,
        // walked back through the resample as the last round's are; before it, at
        // finalscale's place or without high quality haze removal's, the image's at full
        // resolution, none larger than the region the largest output tile walks back to less
        // its taps' reach (decision 56); `auto_tile` sizes them on these plans too. One
        // export may take both, haze removal's at full resolution and the tone equalizer's at
        // the export's scale.
        // A run before a geometry, haze removal's before orientation's turn, covers its own
        // stage, the photo before the turn: its tiles are of that stage, which its plans
        // without the geometry make (decision 16). Before one that keeps part of the stage,
        // as crop's window, or a scale that keeps its size, the run covers that part, the
        // window the untiled plan told it, at full size and at full resolution before an
        // export's resample alike: its tiles are of the window, and its plans are told it,
        // which they work back through a geometry they hold, as orientation's turn before
        // the tone equalizer.
        let stage_of = |run: &str| {
            whole
                .operations
                .iter()
                .find(|op| op.id == run)
                .map_or(whole.extent(), |op| op.extent)
        };
        let window_of = |run: &str| whole.operations.iter().find(|op| op.id == run)?.window;
        let full_resolution = |run: &str| {
            resample.map(|resample| {
                let full = stage_of(run);
                let largest = |axis: usize| regions.iter().map(|r| r[axis + 2]).max().unwrap_or(1);
                // The output's tiles in the stage's own frame: a quarter turn's sides swapped.
                let output = whole.extent();
                let turned = full != output && full == [output[1], output[0]];
                let edge = [0, 1].map(|axis| {
                    let axis = if turned { 1 - axis } else { axis };
                    let side = f64::from(largest(axis)) / f64::from(resample.scale);
                    (side.ceil() as u32).max(1)
                });
                (full, edge)
            })
        };
        let through = &instances_through(after, run);
        let own_stage;
        let mut window = None;
        // The run's own stage and its tiles' size, where it does not cover the output's.
        let in_stage = match full_resolution(run) {
            Some((full, edge)) if !past_the_resample(whole, run) => Some((full, edge)),
            None if stage_of(run) != extent || window_of(run).is_some() => {
                let stage = stage_of(run);
                let [.., width, height] = covered(stage, window_of(run));
                let edge = if [width, height] == [extent[1], extent[0]] {
                    [tile_height, tile_width]
                } else {
                    [tile_width, tile_height]
                };
                Some((stage, edge))
            }
            _ => None,
        };
        let (round_extent, round_regions, round_resample) = match in_stage {
            Some((stage, edge)) => {
                window = window_of(run);
                let (end, tiles) = window_tiles(stage, window, edge);
                own_stage = tiles;
                (end, &own_stage[..], None)
            }
            None => (extent, regions, resample),
        };
        let image = &ImageContext {
            window,
            ..image.clone()
        };
        let round = Round {
            run,
            overlap: overlap(whole, run),
            extent: round_extent,
            regions: round_regions,
            resample: round_resample,
            detail: None,
            as_region: None,
        };
        round.plans(through, image, source, earlier, limits)
    }

    /// The bytes of the largest tile's buffers in any round, less the whole-image scratch
    /// of the operations in `runs` the export holds, where every tile of every round, the
    /// first rounds' as their own plans make them, fits the budget and binds; otherwise
    /// the first plan that does not.
    fn fit(&self, runs: &[&'static str]) -> Result<Result<u64, Plan>, PlanError> {
        let mut largest = 0;
        for k in 0..=runs.len() {
            let plans = match runs.get(k) {
                Some(&run) => self.first(run, &runs[..k])?,
                None => self.last(runs)?,
            };
            for plan in plans {
                let own = plan.bytes() - held_bytes(&plan, runs);
                if own > self.limits.budget || !plan.binds_within(self.limits) {
                    return Ok(Err(plan));
                }
                largest = largest.max(own);
            }
        }
        Ok(Ok(largest))
    }

    /// The plans of the last round, every tile through every operation, without the
    /// whole-image passes the first rounds of the operations `held` names ran, binding
    /// their results.
    fn last(&self, held: &[&str]) -> Result<Vec<Plan>, PlanError> {
        let TileRounds {
            after,
            image,
            source,
            regions,
            resample,
            limits,
            ..
        } = *self;
        let tile = |region| Pipe::Tile { region, resample };
        regions
            .iter()
            .map(|&region| {
                let mut plan = pipeline::plan(after, image, source, tile(region), limits)?;
                for id in held {
                    plan.retain_passes(id, |pass| pass.kind != PassKind::Reduction);
                }
                Ok(plan)
            })
            .collect()
    }
}

/// Renders `pipeline` once, here, waiting, or handed, its timings kept in `renders`.
fn render(
    mut pipeline: Pipeline,
    gpu: &GpuContext,
    turns: &mut Turns,
    renders: &mut Vec<Timings>,
) -> Result<Pipeline, ExportError> {
    match turns {
        Turns::Waiting => renders.push(pipeline.render(gpu)?),
        Turns::Handed(hand) => {
            let rendered = hand.hand(Submit::new(pipeline, None))?;
            pipeline = rendered.pipeline;
            timed(&mut **hand, &mut pipeline, rendered.timestamps, renders)?;
        }
    }
    Ok(pipeline)
}

/// Keeps in `renders` the timings of a render handed, once its `timestamps` are mapped,
/// which the worker waits for; none where the device took none.
fn timed(
    hand: &mut dyn Hand,
    pipeline: &mut Pipeline,
    timestamps: Option<Timestamps>,
    renders: &mut Vec<Timings>,
) -> Result<(), ExportError> {
    let Some(Timestamps { recording, mapping }) = timestamps else {
        return Ok(());
    };
    hand.wait(&mapping)?
        .map_err(|error| TaskError::Failed(format!("reading the timestamps back: {error}")))?;
    renders.push(pipeline.mapped_timings(recording));
    Ok(())
}

/// [`render`], but handed in parts, a step each ([`Pipeline::parts`]).
fn render_in_parts(
    mut pipeline: Pipeline,
    gpu: &GpuContext,
    turns: &mut Turns,
    renders: &mut Vec<Timings>,
) -> Result<Pipeline, ExportError> {
    let Turns::Handed(hand) = turns else {
        return render(pipeline, gpu, turns, renders);
    };
    let parts = pipeline.parts();
    let submit = Submit {
        pipeline: Some(pipeline),
        readback: None,
        parts: Some((parts, 0)),
        chunks: None,
    };
    Ok(hand.hand(submit)?.pipeline)
}

/// `image` with the raw's histogram, counted from `input` where an instance reads it and
/// `image` holds none (decision 87): here, waiting, or handed as the renders are.
async fn with_raw_histogram(
    gpu: &GpuContext,
    instances: &[Instance<'_>],
    image: &ImageContext,
    input: &GpuImage,
    turns: &mut Turns<'_>,
) -> Result<ImageContext, ExportError> {
    let mut image = image.clone();
    let Some(camera) = &image.camera else {
        return Ok(image);
    };
    if image.raw_histogram.is_some() || !raw_histogram::read_by(instances, &image) {
        return Ok(image);
    }
    let mut counting = raw_histogram::record(gpu, input, camera.declared).await?;
    let bytes = match turns {
        Turns::Waiting => {
            gpu.submit(counting.commands.take());
            read_back(gpu, &counting.readback)?
        }
        Turns::Handed(hand) => {
            let commands = Commands {
                commands: counting.commands.take(),
                readback: Some(counting.readback.clone()),
            };
            let Readback {
                buffer, mapping, ..
            } = hand.hand_commands(commands)?;
            hand.wait(&mapping)?.map_err(|error| {
                TaskError::Failed(format!("reading the raw's histogram back: {error}"))
            })?;
            let bytes = buffer
                .get_mapped_range(..)
                .expect("its mapping was answered")
                .to_vec();
            buffer.unmap();
            bytes
        }
    };
    image.raw_histogram = Some(counting.finish(&bytes));
    Ok(image)
}

/// Renders `pipeline` once and reads its output back: here, waiting, its timings kept in
/// `renders`, or handed with a buffer the CPU maps, into which its last chunk copies the
/// output, its mapping waited for here, so a readback takes the engine thread no step of
/// its own (spike X1).
fn render_and_read(
    mut pipeline: Pipeline,
    gpu: &GpuContext,
    turns: &mut Turns,
    renders: &mut Vec<Timings>,
) -> Result<(Pipeline, Vec<[f32; 4]>), ExportError> {
    let output = pipeline.output();
    let Turns::Handed(hand) = turns else {
        renders.push(pipeline.render(gpu)?);
        let pixels = output.download(gpu)?;
        return Ok((pipeline, pixels));
    };
    let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("export readback"),
        size: output.desc().buffer_size(),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let Rendered {
        mut pipeline,
        readback,
        timestamps,
    } = hand.hand(Submit::new(pipeline, Some(staging)))?;
    let Readback {
        buffer,
        mapping,
        submitted,
    } = readback.expect("a readback was asked for");
    hand.wait(&mapping)?
        .map_err(|error| TaskError::Failed(format!("reading the export back: {error}")))?;
    timed(&mut **hand, &mut pipeline, timestamps, renders)?;
    let ms = submitted.elapsed().as_secs_f64() * 1e3;
    tracing::trace!(target: "perf", "readback mapped {ms:.2} ms after its submission");
    // Copied here, on the worker, and unmapped, so the engine thread copies nothing.
    let start = Instant::now();
    let pixels = bytemuck::pod_collect_to_vec(
        &buffer
            .get_mapped_range(..)
            .expect("its mapping was answered"),
    );
    buffer.unmap();
    tracing::trace!(
        target: "perf",
        "copied the readback, {:.0} MiB, in {:.1} ms",
        buffer.size() as f64 / f64::from(1 << 20),
        start.elapsed().as_secs_f64() * 1e3
    );
    Ok((pipeline, pixels))
}

/// One render of an export's pipeline, built on the job's worker and handed to the engine
/// thread as its [`GpuTask`] (decision 57), a step per chunk of bounded GPU time, as the
/// pipeline cuts it ([`EXPORT_CHUNKING`], decision 112): the last chunk with the output's
/// copy into the readback buffer where there is one and the timestamps' copy, whose
/// mappings it asks for before it hands the pipeline back. The engine thread polls until
/// a step's work is done before it steps again, and the poll that finds the last done
/// answers the mappings too, for which the worker waits ([`Hand::wait`]); so a readback
/// takes no turn of its own (spike X1). A later submission, and the uniforms the worker
/// writes for it, come after this one on the queue. A render in parts, the operations
/// before the tiles beside a live frame, takes a step per part instead, untimed, with no
/// readback.
pub(crate) struct Submit {
    pipeline: Option<Pipeline>,
    readback: Option<wgpu::Buffer>,
    /// A render in parts and the next part to submit; `None` for one in chunks.
    parts: Option<(Parts, usize)>,
    /// A render in chunks, once its first is submitted.
    chunks: Option<Chunks>,
}

/// A [`Submit`] done: its pipeline, its readback where it has one, and its timestamps
/// where they were taken, on their way.
pub(crate) struct Rendered {
    pipeline: Pipeline,
    readback: Option<Readback>,
    timestamps: Option<Timestamps>,
}

/// A render's recording, with the mapping of the buffer its timestamps are copied into,
/// for the worker to read its timings once mapped ([`Pipeline::mapped_timings`]).
pub(crate) struct Timestamps {
    recording: Recording,
    mapping: Mapping,
}

/// A readback asked for: the buffer the submission copies the output into, for the
/// worker to copy and unmap once mapped, so the engine thread never copies an image, and
/// where its mapping is heard.
pub(crate) struct Readback {
    buffer: wgpu::Buffer,
    mapping: Mapping,
    /// When it was submitted, for `-d perf`'s trace (spike X1).
    submitted: Instant,
}

impl Submit {
    fn new(pipeline: Pipeline, readback: Option<wgpu::Buffer>) -> Self {
        let pipeline = Some(pipeline);
        Self {
            pipeline,
            readback,
            parts: None,
            chunks: None,
        }
    }

    /// Whether it reads its output back, for a test that refuses those renders.
    #[cfg(test)]
    pub(crate) fn reads_back(&self) -> bool {
        self.readback.is_some()
    }
}

/// The engine's own commands recorded on a job's worker, with the buffer they copy their
/// result into: the raw's histogram's count (decision 87). The engine thread submits them
/// in one step and asks for the buffer's mapping, for which the worker waits, as for a
/// render's readback.
pub(crate) struct Commands {
    commands: Option<wgpu::CommandBuffer>,
    readback: Option<wgpu::Buffer>,
}

impl GpuTask for Commands {
    type Output = Readback;

    fn step(&mut self, gpu: &GpuContext) -> Result<Step<Readback>, String> {
        gpu.submit(self.commands.take());
        let buffer = self.readback.take().expect("its commands are one step");
        Ok(Step::Done(Readback {
            mapping: mapped(&buffer),
            buffer,
            submitted: Instant::now(),
        }))
    }
}

impl GpuTask for Submit {
    type Output = Rendered;

    fn step(&mut self, gpu: &GpuContext) -> Result<Step<Rendered>, String> {
        if let Some((parts, next)) = &mut self.parts {
            if *next < parts.len() {
                let pipeline = self.pipeline.as_mut().expect("stepped until done");
                pipeline.submit_part(gpu, parts, *next);
                *next += 1;
            }
            if *next < parts.len() {
                return Ok(Step::Again);
            }
            let pipeline = self.pipeline.take().expect("stepped until done");
            return Ok(Step::Done(Rendered {
                pipeline,
                readback: None,
                timestamps: None,
            }));
        }
        let pipeline = self.pipeline.as_mut().expect("stepped until done");
        let chunks = (self.chunks).get_or_insert_with(|| pipeline.plan_chunks(gpu));
        let output = pipeline.output();
        let readback = &self.readback;
        let mut then = Some(|encoder: &mut wgpu::CommandEncoder| {
            if let Some(readback) = readback {
                let bytes = readback.size();
                encoder.copy_buffer_to_buffer(output.buffer(), 0, readback, 0, bytes);
            }
        });
        let submit = |commands| {
            gpu.submit([commands]);
            Ok(())
        };
        (pipeline.submit_chunk(gpu, chunks, &mut None, &mut then, submit))
            .map_err(|error| error.to_string())?;
        if !chunks.all_submitted() {
            return Ok(Step::Again);
        }
        let chunks = self.chunks.take().expect("its chunks are planned");
        let mut pipeline = self.pipeline.take().expect("stepped until done");
        let recording = pipeline.recorded(chunks);
        let timestamps = recording
            .timestamps()
            .map(mapped)
            .map(|mapping| Timestamps { recording, mapping });
        let readback = self.readback.take().map(|buffer| Readback {
            mapping: mapped(&buffer),
            buffer,
            submitted: Instant::now(),
        });
        Ok(Step::Done(Rendered {
            pipeline,
            readback,
            timestamps,
        }))
    }
}

/// Asks for `buffer`'s mapping for reading, and where it is heard.
fn mapped(buffer: &wgpu::Buffer) -> Mapping {
    let (sender, mapping) = mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        // A worker that has stopped waiting hears nothing.
        let _ = sender.send(result);
    });
    mapping
}

/// The perf domain's line for a tiled export of `tiles` that took `ms`, from planning to
/// the last tile read back, compiling included, with its `renders` added up, the
/// operations' before the tiles and each tile's, from submission to the GPU finishing:
/// `exported 20 tiles in 1195 ms, rendering: 632.1 ms, GPU: 610.3 ms`. Without them, as on
/// a device without timestamp queries, the time alone.
fn exported(tiles: usize, ms: f64, renders: &[Timings]) -> String {
    let tiles = format!("{tiles} {}", if tiles == 1 { "tile" } else { "tiles" });
    if renders.is_empty() {
        return format!("exported {tiles} in {ms:.0} ms");
    }
    let rendering: f64 = renders.iter().map(|render| render.wall_ms).sum();
    let gpu: f64 = renders
        .iter()
        .flat_map(|render| &render.passes)
        .map(|(_, ms)| ms)
        .sum();
    let gpu = if gpu.is_nan() {
        String::new()
    } else {
        format!(", GPU: {gpu:.1} ms")
    };
    format!("exported {tiles} in {ms:.0} ms, rendering: {rendering:.1} ms{gpu}")
}

/// The output image's size: the last operation's whole output, after any geometry
/// (decision 16) and at the export's size (decision 56).
fn output_extent(whole: &Plan) -> [u32; 2] {
    let (_, output) = whole.output();
    [output.width, output.height]
}

/// `resample` with its output in the stage it runs in, as the whole plan resamples: the
/// output image's size taken back through the geometries after it, a quarter turn's sides
/// swapped back (decision 16), for a plan of the operations before them alone.
fn in_its_stage(whole: &Plan, resample: Resample) -> Resample {
    let made = whole
        .resample
        .as_ref()
        .map(|range| match range.end.checked_sub(1) {
            Some(index) => whole.operations[index].output_desc,
            None => whole.input,
        });
    match made {
        Some(desc) => Resample {
            output: [desc.width, desc.height],
            ..resample
        },
        None => resample,
    }
}

/// Where an export's tiles begin ([`split`]), and whether the operations before them
/// take in its resample, wherever the plan has it (decisions 15 and 56): a split just
/// before the resample takes it in too, so a tile's RGBA input is past the resample
/// whenever the operations before it were, and its first rounds lie on either side.
fn split_at_size(whole: &Plan) -> (usize, bool) {
    let split = split(&whole.operations);
    match &whole.resample {
        Some(resample) if resample.contains(&split) => (resample.end, true),
        Some(resample) => (split, resample.end <= split),
        None => (split, false),
    }
}

/// Whether the operation `run` comes after the export's resample in its plan, its
/// whole-image passes covering its stage at the export's scale, the output, rather than
/// at full resolution (decision 15): its first round then takes the output's own tiles.
fn past_the_resample(whole: &Plan, run: &str) -> bool {
    let index = whole.operations.iter().position(|op| op.id == run);
    whole
        .resample
        .as_ref()
        .zip(index)
        .is_some_and(|(resample, index)| index >= resample.end)
}

/// How far the first round of the operation `run` grows its tiles, its
/// `PlannedOperation::first_round_overlap`, a pixel where `whole` does not plan it.
fn overlap(whole: &Plan, run: &str) -> u32 {
    (whole.operations.iter().find(|op| op.id == run)).map_or(1, |op| op.first_round_overlap)
}

/// A first round of tiles for the operation `run` (decision 15): tiles of `extent`, its
/// stage at the round's scale, or of the window of it that ends at `extent` before a
/// geometry that keeps part of it (decision 16), cut as `regions`, resampled as
/// `resample` says, or for a detail below 1 (decision 99), the scale its tiles are
/// details at, each downscaling its footprints as the fitted viewport at that scale does.
pub(crate) struct Round<'a> {
    pub(crate) run: &'static str,
    /// How far its tiles grow to the right and below ([`grown`]), the run's
    /// `PlannedOperation::first_round_overlap`.
    pub(crate) overlap: u32,
    pub(crate) extent: [u32; 2],
    pub(crate) regions: &'a [[u32; 4]],
    pub(crate) resample: Option<Resample>,
    pub(crate) detail: Option<f64>,
    /// How a detail's tiles plan their operations, as its region does
    /// ([`pipeline::plan_as`]).
    pub(crate) as_region: Option<AsRegion>,
}

impl Round<'_> {
    /// Its tiles' plans, of `through`, the instances in the tiles up to and including
    /// `run`, from `source`: each tile `overlap` pixels larger to the right and below, so
    /// a grid sample on its edge reads its next node there, or a Tones cell its last
    /// pixels ([`grown`]), binding the results of
    /// the operations `held` names, whose whole-image passes it leaves out, and keeping of
    /// `run`'s passes those that read its input, and on the last tile its whole-image
    /// passes that read only scratch. An export's and a detail's rounds alike (decisions
    /// 15 and 99).
    pub(crate) fn plans(
        &self,
        through: &[Instance],
        image: &ImageContext,
        source: ImageDesc,
        held: &[&str],
        limits: &Limits,
    ) -> Result<Vec<Plan>, PlanError> {
        let last = self.regions.len() - 1;
        let tile = |(k, &region): (usize, &[u32; 4])| {
            let region = grown(region, self.extent, self.overlap);
            let pipe = match self.detail {
                Some(scale) => Pipe::Detail { region, scale },
                None => Pipe::Tile {
                    region,
                    resample: self.resample,
                },
            };
            let as_region = self.as_region;
            let mut plan = pipeline::plan_as(through, image, source, pipe, limits, as_region)?;
            // A tile renders once, so it keeps no edit cache, as an export's tile has none.
            plan.edit_cache = None;
            for id in held {
                plan.retain_passes(id, |pass| pass.kind != PassKind::Reduction);
            }
            plan.retain_passes(self.run, |pass| {
                reads_the_whole_image(pass) || (k == last && pass.kind == PassKind::Reduction)
            });
            Ok(plan)
        };
        self.regions.iter().enumerate().map(tile).collect()
    }
}

/// The plan of the largest tile, whose buffers every other one fits.
pub(crate) fn largest(plans: &[Plan]) -> &Plan {
    plans
        .iter()
        .max_by_key(|plan| plan.bytes())
        .expect("at least one tile")
}

/// The instances in the tiles up to and including the operation `id`, for its first round.
pub(crate) fn instances_through<'a>(instances: &[Instance<'a>], id: &str) -> Vec<Instance<'a>> {
    let slot = Instance::slot;
    let last = instances
        .iter()
        .find(|instance| instance.operation.manifest().id == id)
        .map(slot)
        .expect("the run's operation is in the tiles");
    instances
        .iter()
        .filter(|instance| slot(instance).pipeline_order(&last).is_le())
        .cloned()
        .collect()
}

/// A first round's tile: `region` `overlap` pixels larger to the right and below, but at
/// the edges of the output image, `extent`, so the results it places can read the pixels
/// past its edges they need, a grid sample its nodes (decision 15).
pub(crate) fn grown(region: [u32; 4], extent: [u32; 2], overlap: u32) -> [u32; 4] {
    let [x, y, width, height] = region;
    [
        x,
        y,
        (width + overlap).min(extent[0] - x),
        (height + overlap).min(extent[1] - y),
    ]
}

/// The part of `stage`, an operation's stage at its first round's scale, the round covers:
/// `window`, the part the whole output needs, before a geometry that keeps part of the
/// stage (`PlannedOperation::window`, decision 16), or else the whole stage.
fn covered(stage: [u32; 2], window: Option<[u32; 4]>) -> [u32; 4] {
    window.unwrap_or([0, 0, stage[0], stage[1]])
}

/// A first round's tiles of the part of `stage` it covers, `window` or the whole stage
/// ([`covered`]), at most `size`, placed in the stage, and the extent they end at, the
/// part's far edges, to which a tile grows ([`grown`]) and not past. An export's and a
/// detail's rounds alike (decisions 15, 16 and 99).
pub(crate) fn window_tiles(
    stage: [u32; 2],
    window: Option<[u32; 4]>,
    size: [u32; 2],
) -> ([u32; 2], Vec<[u32; 4]>) {
    let [x, y, width, height] = covered(stage, window);
    let tiles = regions([width, height], size)
        .into_iter()
        .map(|[left, top, w, h]| [x + left, y + top, w, h])
        .collect();
    ([x + width, y + height], tiles)
}

/// The instances before the tiles and those in them.
fn divide<'a>(
    instances: &[Instance<'a>],
    whole: &Plan,
    split: usize,
) -> (Vec<Instance<'a>>, Vec<Instance<'a>>) {
    let before: Vec<&str> = whole.operations[..split].iter().map(|op| op.id).collect();
    instances
        .iter()
        .cloned()
        .partition(|instance| before.contains(&instance.operation.manifest().id))
}

/// The output image, `extent` at full resolution, the developed image's but after a
/// geometry (decision 16), cut into tiles of at most `size`, row by row.
pub(crate) fn regions(extent: [u32; 2], size: [u32; 2]) -> Vec<[u32; 4]> {
    let [tile_width, tile_height] = size.map(|v| v.max(1));
    let columns = spans(extent[0], tile_width);
    spans(extent[1], tile_height)
        .into_iter()
        .flat_map(|(y, height)| columns.iter().map(move |&(x, width)| [x, y, width, height]))
        .collect()
}

/// `length` cut into spans of at most `size`, start and length: all of `size` but the
/// last, which shares the length of the last two evenly when it would be narrower than
/// [`NARROWEST_TILE`].
fn spans(length: u32, size: u32) -> Vec<(u32, u32)> {
    let mut spans: Vec<(u32, u32)> = (0..length)
        .step_by(size as usize)
        .map(|start| (start, size.min(length - start)))
        .collect();
    if let [.., (start, before), (_, last)] = spans[..]
        && last < NARROWEST_TILE
    {
        let shared = (before + last) / 2;
        let n = spans.len();
        spans[n - 2] = (start, shared);
        spans[n - 1] = (start + shared, before + last - shared);
    }
    spans
}

/// The bytes of whole-image scratch `plan` gives the operations in `runs`, which an
/// export holds across its rounds and no tile size changes (decision 15).
pub(crate) fn held_bytes(plan: &Plan, runs: &[&str]) -> u64 {
    plan.operations
        .iter()
        .filter(|op| runs.contains(&op.id))
        .flat_map(|op| &op.scratch)
        .map(|&index| plan.scratch[index])
        .sum()
}

/// The first pass of an operation in `runs` that binds a scratch buffer larger than the
/// GPU binds or makes at once: an export holds that scratch whole across its rounds and
/// binds it whole, so no tile size helps (decision 15), and the export is refused,
/// naming the pass, rather than searching every tile size for nothing.
pub(crate) fn held_scratch_binds(
    whole: &Plan,
    runs: &[&str],
    limits: &Limits,
) -> Result<(), ExportError> {
    let limit = limits.binding.min(limits.buffer);
    for op in whole.operations.iter().filter(|op| runs.contains(&op.id)) {
        for pass in &op.passes {
            for binding in &pass.bindings {
                if let Resource::Scratch(index) = binding.resource {
                    let bytes = whole.scratch[op.scratch[index]];
                    if bytes > limit {
                        return Err(ExportError::HeldScratch {
                            operation: op.id,
                            pass: pass.entry_point,
                            bytes,
                            limit,
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// Logs, under `-d memory`, the whole-image scratch `pipe`, an export or a detail, holds
/// for `runs`, `held` bytes, where it and `own`, the largest plan's buffers beside it,
/// `what`, come to more than the budget (decisions 15 and 99).
pub(crate) fn log_held(
    pipe: &str,
    held: u64,
    own: u64,
    runs: &[&str],
    what: &str,
    limits: &Limits,
) {
    let mebibytes = |bytes: u64| bytes as f64 / (1 << 20) as f64;
    if held > 0 && held + own > limits.budget {
        tracing::debug!(
            target: "memory",
            "{pipe}: {:.0} MiB of whole-image scratch for {} and {:.0} MiB for {what}, {:.0} MiB, over the {:.0} MiB budget",
            mebibytes(held),
            runs.join(", "),
            mebibytes(own),
            mebibytes(held + own),
            mebibytes(limits.budget)
        );
    }
}

/// No tiles when the whole image fits; otherwise the largest square tiles, halving from
/// 8192 to [`SMALLEST_TILE`], whose plans in every round all fit beside the image the
/// tiles start from: each first round's tiles of its own stage at its own scale, grown by
/// its operation's overlap, and the last round's ([`TileRounds::fit`]).
/// Both are sized without the whole-image scratch the export holds across its rounds,
/// which no tile size changes, so an export whose other buffers fit runs whole, in one
/// round; that scratch is logged where it and the largest plan's other buffers exceed
/// the budget, and every buffer must still bind, a held one refused naming its pass
/// (decision 15). With `at_most`, always tiles, the search halving from that edge, so
/// the tiles are the smaller of it and those the search from 8192 would find. Where no
/// size fits, the refusal names a pass whose tiles of [`SMALLEST_TILE`] still bind too
/// much of its input ([`ExportError::SpreadInput`]), else none ([`ExportError::NoTiles`]).
fn auto_tile(
    whole: &Plan,
    split: usize,
    instances: &[Instance],
    image: &ImageContext,
    limits: &Limits,
    resample: Option<Resample>,
    at_most: Option<u32>,
) -> Result<Option<[u32; 2]>, ExportError> {
    if split == whole.operations.len() {
        return Ok(None);
    }
    let runs = runs(&whole.operations, split);
    let held = held_bytes(whole, &runs);
    let own = whole.bytes() - held;
    if at_most.is_none() && own <= limits.budget && whole.binds_within(limits) {
        log_held("export", held, own, &runs, "the whole image", limits);
        return Ok(None);
    }
    held_scratch_binds(whole, &runs, limits)?;
    let (_, after) = divide(instances, whole, split);
    let extent = output_extent(whole);
    let mut edge = at_most.unwrap_or(8192);
    let mut refused = None;
    while edge >= SMALLEST_TILE {
        let regions = regions(extent, [edge, edge]);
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
        match rounds.fit(&runs)? {
            Ok(largest) => {
                log_held("export", held, largest, &runs, "each tile", limits);
                return Ok(Some([edge, edge]));
            }
            Err(plan) => refused = Some(plan),
        }
        edge /= 2;
    }
    Err(no_tiles(refused.as_ref(), limits))
}

/// Why no tile size fits `limits`, from `refused`, the first plan of the smallest tiles
/// that does not: an operation that binds more of its input than the GPU allows even
/// there ([`ExportError::SpreadInput`]), else none of the sizes ([`ExportError::NoTiles`]).
fn no_tiles(refused: Option<&Plan>, limits: &Limits) -> ExportError {
    let limit = limits.binding.min(limits.buffer);
    match refused.and_then(|plan| plan.oversized_input(limit)) {
        Some((operation, pass, bytes)) => ExportError::SpreadInput {
            operation,
            pass,
            bytes,
            limit,
        },
        None => ExportError::NoTiles {
            binding: limits.binding,
            budget: limits.budget,
        },
    }
}

#[cfg(test)]
mod tests;
