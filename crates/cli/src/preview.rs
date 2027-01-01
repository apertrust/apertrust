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

//! `preview`: a raw rendered through the viewport pipe, changes of the Exposure tool's
//! Exposure timed as a slider drag sends them, and, with `--scopes` and `--join`, the
//! scopes' count and an operation joining the plan timed too; `--png` saves the
//! viewport image. Its other modes have modules of their own: `--change`'s drag in
//! `drag`, `--zoom` in `zoom`, `--beside-export` in `beside`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use apertrust_engine::compute::{GpuImage, Timings};
use apertrust_engine::edit;
use apertrust_engine::gpu::{self, GpuContext};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe, Pipeline};
use apertrust_engine::raw;
use apertrust_engine::raw_histogram;
use apertrust_engine::scopes::{Graphs, Meter, Reading};
use apertrust_engine::settings as engine;
use apertrust_export::{Format, png};
use apertrust_plugin::{Operation, ParamValues};
use apertrust_tools::{Base, ControlValue};

use crate::sidecar_edit::{clamp_read, instances, saved_edit};
use crate::{OPERATIONS, TOOLS, backend_named, drag, notes};

/// `preview FILE` and its flags, those of its other modes among them.
#[derive(Debug, clap::Args)]
pub struct Args {
    pub file: PathBuf,
    /// Viewport bounds in pixels; the image is fitted inside.
    #[arg(long, default_value_t = 2560)]
    pub width: u32,
    #[arg(long, default_value_t = 1600)]
    pub height: u32,
    /// The Exposure tool's Exposure, in EV as darktable's slider shows it, −18 to
    /// +18 (+0.7 for a colour raw as first shown, plus a DNG's baseline exposure); the
    /// saved edit's when left out.
    #[arg(long, allow_negative_numbers = true)]
    pub exposure: Option<f32>,
    /// Exposure changes to time, or with --change the drag's steps before its release.
    #[arg(long, default_value_t = 30)]
    pub changes: u32,
    /// Spike G1: in place of the exposure changes, time a drag of an operation's number
    /// parameter, such as ashift.rotation=0.5:3, from FROM to TO in --changes steps and
    /// the release at TO, the steps a slider sends, though of the parameter, never a
    /// tool's control, so no binding or follow write runs: each re-plans, takes the
    /// plan and renders, timed to its frame with the re-plan apart and on the GPU, beside
    /// the cost its passes' last times predicted; first, the first step's cost and the
    /// scale it gives; the steps lowered as the session lowers a slow drag at Fit, and
    /// the release timed apart, at the fitted scale. The drag starts with each change at
    /// FROM, rendered untimed, an operation the edit leaves out joining the plan at its
    /// defaults. Repeat to move several together; one whose FROM is its TO holds the
    /// parameter there. With --zoom, once, the number control of the tool that owns the
    /// parameter whose change sets it, whatever its id, such as Rotate and Perspective's
    /// lens_shift_vertical for ashift.lensshift_v, dragged through the session as the
    /// app's slider drags it, in place of the exposure changes there, its release timed
    /// where it renders; FROM and TO are then the control's values, as its slider shows
    /// them, which a binding may turn into the parameter's (Rotation's is negated).
    #[arg(
        long = "change",
        value_name = "OPERATION.PARAM=FROM:TO",
        value_parser = drag::change,
        conflicts_with_all = ["png", "join", "scopes", "beside_export"]
    )]
    pub drag: Vec<drag::Change>,
    /// With --change, make the drag this many times, each from its start rendered again
    /// after the release of the one before, as a tool's next drags: a later drag takes
    /// what the trials before it found, a lower scale kept or dropped with no trial of its
    /// own, while the edit's operations and the bounds hold (decision 132).
    #[arg(
        long,
        value_name = "N",
        default_value_t = 1,
        value_parser = clap::value_parser!(u32).range(1..),
        requires = "drag",
        conflicts_with = "zoom"
    )]
    pub drags: u32,
    /// Save the viewport image here, as export writes a PNG.
    #[arg(long)]
    pub png: Option<PathBuf>,
    /// Then time an operation an unedited photo does not run joining the plan at its
    /// defaults, as a tool adds it, leaving, and joining again: each rebuild keeps
    /// the compiled kernels and the cache points that still hold (decision 28), and
    /// the first is compared with a pipeline built from nothing. Any operation
    /// whose manifest leaves `default_enabled` off, such as colorbalancergb or grain.
    #[arg(long, value_name = "OPERATION")]
    pub join: Option<String>,
    /// Then time the same exposure changes with each frame counted for the scopes as
    /// the app's session counts it, the count and its readback submitted after the
    /// frame and picked up without waiting, and print what the last frame clips:
    /// `--scopes=totals` alone, as with the Scopes section closed, or with the graph
    /// shown, `--scopes=histogram` (`--scopes` alone), `--scopes=waveform` or
    /// `--scopes=vectorscope`.
    #[arg(
        long,
        value_name = "GRAPH",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "histogram"
    )]
    pub scopes: Option<ScopesGraph>,
    /// In place of the timings above, zoom the view to this factor, 1 being 100%, one
    /// photo pixel a pixel, through an in-process session as the app sends it: a
    /// Resize to --width and --height, then a View. The engine renders the visible
    /// region at the zoom's scale, at most 100%, beside the fitted frame (decision 99),
    /// or at Fit and below the fitted frame alone. Times entering the zoom
    /// and the --changes exposure changes there, a drag's, the detail's frame first and
    /// the fitted frame after it, each timed, or where a change would rerun a
    /// whole-image round the fitted frame alone, the detail pending until the drag's
    /// end, which renders it after the round's tiles, timed;
    /// --png writes the zoomed frame.
    #[arg(
        long,
        value_name = "FACTOR",
        value_parser = factor,
        conflicts_with_all = ["join", "scopes"]
    )]
    pub zoom: Option<f32>,
    /// With --zoom, the point shown at the bounds' centre, in the photo's coordinates:
    /// 0 to 1 across and down the photo as export renders it; 0.5,0.5 when left out.
    #[arg(long, value_name = "X,Y", value_parser = point, requires = "zoom")]
    pub at: Option<[f32; 2]>,
    /// With --zoom, once zoomed, move the centre across by a tenth of the view this
    /// many times, back at the photo's edge, each waited for, then print how many
    /// rendered and each render's time: a pan inside the rendered region's margin
    /// renders nothing (viewer.anticipate_move; decision 99).
    #[arg(long, value_name = "N", default_value_t = 0, requires = "zoom")]
    pub pans: u32,
    /// With --zoom at 100% or below, after any --pans, step the zoom this many times by
    /// 2% between Fit and 100%, towards 100% and back from it, as a pinch sends it, each
    /// waited for, then print each step's time to its frame: every new scale renders the
    /// detail.
    #[arg(long, value_name = "N", default_value_t = 0, requires = "zoom")]
    pub pinch: u32,
    /// With --zoom, send each exposure change done, as a slider's release does, so each
    /// runs the detail's whole-image rounds, rather than as a drag's steps, which leave
    /// the detail pending until the drag ends.
    #[arg(long, requires = "zoom")]
    pub done: bool,
    /// With --done, after each change's exact frame, move the centre one view across at
    /// once, right and left in turn, and print its time to its exact frame: past the
    /// areas a round run area by area has done, its part runs first (decision 99).
    #[arg(long, requires = "done")]
    pub pan_after: bool,
    /// With --zoom, after the changes, send nothing for this many seconds, so the rest of
    /// a round run area by area can finish at the engine's idle turns, its time logged
    /// under -d perf (decision 99).
    #[arg(long, value_name = "SECONDS", default_value_t = 0.0, requires = "zoom")]
    pub idle: f64,
    /// With --zoom, turn this tool on before the changes, then after them off and on
    /// again --toggles times, each waited for, and print how long each took to its frame,
    /// off and on apart: a tool with whole-image passes runs its round as it comes on.
    #[arg(long, value_name = "TOOL", requires = "zoom")]
    pub toggle: Option<String>,
    /// With --toggle, how many times to turn the tool off and on again.
    #[arg(long, value_name = "N", default_value_t = 3, requires = "toggle")]
    pub toggles: u32,
    /// Spike X1: in place of the timings
    /// above, time the changes through an in-process session, as the app sends them,
    /// one every --interval, with nothing else to do and while the session's export
    /// job exports the photo as a JPEG at full size, in this many rounds of --changes
    /// changes alone, an export alone and an export beside changes. The export tiles
    /// as the session's budget says, engine.memory_budget.
    #[arg(
        long,
        value_name = "ROUNDS",
        conflicts_with_all = ["png", "join", "scopes", "exposure", "zoom"]
    )]
    pub beside_export: Option<u32>,
    /// With --beside-export, the milliseconds between two changes, as a drag sends one
    /// a display frame.
    #[arg(
        long,
        value_name = "MS",
        default_value_t = 16.7,
        value_parser = interval_ms,
        requires = "beside_export"
    )]
    pub interval: f64,
    /// Use the adapter of exactly this name, else the first whose name contains it,
    /// ignoring case, or cpu for the software adapter (WARP, lavapipe); one that
    /// names none is an error. Before the settings' engine.adapter; empty for wgpu's
    /// choice.
    #[arg(long)]
    pub adapter: Option<String>,
    /// The graphics API: auto (wgpu's primary ones, Metal on macOS), dx12 or vulkan;
    /// one this build lacks, or that finds no adapter, is an error. Before --conf and
    /// the settings' engine.backend, after WGPU_BACKEND.
    #[arg(long, value_name = "NAME", value_parser = backend_named)]
    pub backend: Option<gpu::Backend>,
}

/// The control `preview` times: the Exposure tool's Exposure.
pub(crate) const EXPOSURE: (&str, &str) = ("exposure", "exposure");

/// What `preview --scopes` counts besides the totals.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum ScopesGraph {
    Totals,
    Histogram,
    Waveform,
    Vectorscope,
}

impl ScopesGraph {
    fn graphs(self) -> Graphs {
        Graphs {
            histogram: matches!(self, Self::Histogram),
            waveform: matches!(self, Self::Waveform),
            vectorscope: matches!(self, Self::Vectorscope),
        }
    }
}

/// Writes an image output colour has encoded for darktable's sRGB in `format` to `path`
/// as it is, for `preview --png`.
pub(crate) fn write_file(
    path: &Path,
    format: &Format,
    rgba: &[[f32; 4]],
    width: u32,
    height: u32,
) -> Result<()> {
    let image = apertrust_export::Image::new(rgba, width, height)?;
    let file = std::fs::File::create_new(path)
        .with_context(|| format!("cannot create new file {}", path.display()))?;
    let mut out = std::io::BufWriter::new(file);
    let context = || format!("cannot write {}", path.display());
    format.write(image, &mut out).with_context(context)?;
    out.flush().with_context(context)
}

pub(crate) struct PreviewOptions {
    pub pipe: Pipe,
    pub exposure: Option<f32>,
    pub changes: u32,
    /// A drag to time in place of the exposure changes, `--change`'s, made `--drags`
    /// times.
    pub drag: drag::Drag,
    /// An optional operation to time joining the plan.
    pub join: Option<String>,
    /// The scopes to count while timing the changes again.
    pub scopes: Option<ScopesGraph>,
}

/// The built-in operations an unedited photo does not run, which `preview --join` adds
/// as their tools do (decision 28).
fn optional() -> impl Iterator<Item = &'static dyn Operation> {
    OPERATIONS
        .iter()
        .copied()
        .filter(|operation| !operation.manifest().default_enabled)
}

pub(crate) async fn preview(
    path: &Path,
    options: PreviewOptions,
    png_path: Option<&Path>,
    engine: engine::Options,
) -> Result<()> {
    let joining = options
        .join
        .as_deref()
        .map(|id| {
            optional()
                .find(|operation| operation.manifest().id == id)
                .with_context(|| {
                    let ids: Vec<&str> = optional().map(|op| op.manifest().id).collect();
                    format!("--join {id}: expected one of {}", ids.join(", "))
                })
        })
        .transpose()?;
    let start = Instant::now();
    let raw = apertrust_raw::decode_file(path)?;
    let decoded_ms = start.elapsed().as_secs_f64() * 1e3;
    let gpu = GpuContext::new(&engine.gpu).await?;
    println!("GPU: {}", gpu.adapter.get_info().name);
    let mut image = raw::image_context(&raw);
    image.warp_interpolator = engine.warp_interpolator;
    // Measured before the upload, which the plan counts as its input.
    let limits = Limits {
        budget: engine.budget(&gpu),
        ..Limits::of(&gpu)
    };
    let input =
        raw::upload(&gpu, &raw).context("the raw stage takes only 16-bit mosaics so far")??;
    let sensor = input.desc();

    // Each change sets the Exposure tool's Exposure, as the app's slider does.
    let (mut edit, newer) = saved_edit(path, OPERATIONS, TOOLS, engine.tone_mapper)?;
    let base = Base::new(OPERATIONS, &image);
    if !newer {
        clamp_read(&mut edit, TOOLS, &image, &base);
    }
    let tool = edit::tool(TOOLS, EXPOSURE.0)?;
    let base_ev = match options.exposure {
        Some(ev) => ev,
        None => edit
            .tool(EXPOSURE.0)
            .and_then(|values| values.number(EXPOSURE.1))
            .unwrap_or_else(|| tool.defaults(&image, &base).number(EXPOSURE.1)),
    };
    // Each change moves a hundredth of a stop, back from +4 rather than past it.
    let step = if base_ev + 0.01 > 4.0 { -0.01 } else { 0.01 };
    // Exposure set, a change of it, which applies it where a saved end leaves it not
    // applied (decision 78).
    edit.apply(EXPOSURE.0);
    // The raw's histogram where the edit reads it, as the session counts it (decision 87).
    let read = instances(&edit, (&image, &base), &[])?;
    raw_histogram::fill(&gpu, &read, &mut image, &input).await?;
    let image = image;
    let plan_of =
        |instances: &[Instance]| pipeline::plan(instances, &image, sensor, options.pipe, &limits);
    // The photo at the Exposure set, which a drag and an operation joining start from.
    let at = ControlValue::Number(base_ev);
    (edit.set_control(tool, EXPOSURE.1, at, &image, &base)).context("preview --exposure")?;
    let at_base = instances(&edit, (&image, &base), &[])?;
    let mut plan_at = |ev: f32| -> Result<pipeline::Plan> {
        edit.set_control(tool, EXPOSURE.1, ControlValue::Number(ev), &image, &base)
            .context("preview --exposure")?;
        Ok(plan_of(&instances(&edit, (&image, &base), &[])?)?)
    };
    let mut pipeline = Pipeline::new(&gpu, plan_at(base_ev)?, input.clone()).await?;
    let first = pipeline.render(&gpu)?;
    let desc = pipeline.output().desc();
    let plan = pipeline.plan();
    let tiles = plan.tiled.as_ref().map_or(String::new(), |tiled| {
        // One downscale per tile.
        let count = plan.operations[tiled.clone()]
            .iter()
            .filter(|op| op.id == "downscale")
            .count();
        format!(", demosaic in {count} tiles")
    });
    println!(
        "Decoded in {decoded_ms:.0} ms. First render, {}×{}, the raw stage and demosaic at full resolution{tiles}: {:.1} ms ({})",
        desc.width,
        desc.height,
        first.wall_ms,
        gpu_times(&first)
    );

    if !options.drag.changes.is_empty() {
        let n = options.changes;
        let slow = [engine.lower_slow_drags, engine.freeze_slow_drags];
        let planner = drag::Planner::new(&image, sensor, options.pipe, limits, slow);
        return drag::time(&gpu, pipeline, &at_base, &planner, &options.drag, n, path).await;
    }
    // What its operations note of the photo as its saved edit renders it (decision 171); a
    // drag says its start's.
    notes::warn_of_plan(&mut std::io::stderr(), path, pipeline.plan().notes(), TOOLS);

    // Exposure changes, as a slider drag sends them: each re-plans, writes the changed
    // uniforms and restarts at exposure, which reads the downscale's cache point.
    let mut runs = Vec::new();
    for i in 0..options.changes {
        let ev = base_ev + if i % 2 == 0 { step } else { 0.0 };
        pipeline = pipeline.update(&gpu, plan_at(ev)?).await?;
        runs.push(pipeline.render(&gpu)?);
    }
    if !runs.is_empty() {
        let (wall, wall_min) = median(runs.iter().map(|t| t.wall_ms).collect());
        println!(
            "Per exposure change, median of {}: {wall:.2} ms submit to done (min {wall_min:.2})",
            runs.len()
        );
        for (pass, (name, _)) in runs[0].passes.iter().enumerate() {
            let (median_ms, min_ms) = median(runs.iter().map(|t| t.passes[pass].1).collect());
            println!("  {name}: {median_ms:.2} ms GPU (min {min_ms:.2})");
        }
    }

    match (options.scopes, runs.is_empty()) {
        (Some(_), true) => tracing::warn!(
            target: "perf",
            "--scopes with --changes 0: no changes to count scopes on"
        ),
        (Some(graph), false) => {
            let changes = Changes {
                base_ev,
                step,
                without: &runs,
            };
            pipeline = time_scopes(&gpu, pipeline, &mut plan_at, changes, graph).await?;
        }
        (None, _) => {}
    }

    if let Some(png_path) = png_path {
        pipeline = pipeline.update(&gpu, plan_at(base_ev)?).await?;
        pipeline.render(&gpu)?;
        let desc = pipeline.output().desc();
        write_file(
            png_path,
            &Format::Png(png::Options::default()),
            &pipeline.output().download(&gpu)?,
            desc.width,
            desc.height,
        )?;
        println!(
            "Wrote {}×{} to {}",
            desc.width,
            desc.height,
            png_path.display()
        );
    }

    if let Some(operation) = joining {
        // From the photo at the Exposure set, rendered, as a drag leaves it.
        let id = operation.manifest().id;
        let unjoined = at_base;
        if unjoined.iter().any(|i| i.operation.manifest().id == id) {
            bail!("--join {id}: the photo's saved edit runs it already");
        }
        // At its schema's defaults, as its tool's first step adds it.
        let mut with = unjoined.clone();
        with.push(Instance {
            operation,
            params: ParamValues::new(),
            number: 0,
            second_slot: false,
        });
        let (base, joined) = (plan_of(&unjoined)?, plan_of(&with)?);
        pipeline = pipeline.update(&gpu, base.clone()).await?;
        pipeline.render(&gpu)?;
        time_rebuilds(&gpu, pipeline, input, id, base, joined).await?;
    }
    Ok(())
}

/// The median of `values` and their least.
fn median(mut values: Vec<f64>) -> (f64, f64) {
    values.sort_by(f64::total_cmp);
    (values[values.len() / 2], values[0])
}

/// The exposure changes `preview` timed: from `base_ev`, every other one `step` away.
struct Changes<'a> {
    base_ev: f32,
    step: f32,
    /// Their timings without the scopes.
    without: &'a [Timings],
}

/// Times the same exposure changes again, each frame counted for the scopes as the
/// session counts it: the count and its copy into a staging buffer submitted after the
/// frame, the reading picked up by polling between changes, never waited for. Prints what
/// that adds to a change, how late the readings arrive, and what the last frame clips
/// (the pipeline timings).
async fn time_scopes(
    gpu: &GpuContext,
    mut pipeline: Pipeline,
    mut plan_at: impl FnMut(f32) -> Result<pipeline::Plan>,
    changes: Changes<'_>,
    graph: ScopesGraph,
) -> Result<Pipeline> {
    let Changes {
        base_ev,
        step,
        without,
    } = changes;
    let graphs = graph.graphs();
    let mut meter = Meter::new(gpu).await?;
    let (mut with, mut counting, mut readings) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..without.len() {
        let ev = base_ev + if i % 2 == 0 { step } else { 0.0 };
        pipeline = pipeline.update(gpu, plan_at(ev)?).await?;
        with.push(pipeline.render(gpu)?.wall_ms);
        let start = Instant::now();
        meter.measure(gpu, &pipeline.output(), graphs, i as u64 + 1);
        counting.push(start.elapsed().as_secs_f64() * 1e3);
        meter.poll(gpu, &mut readings)?;
    }
    readings.extend(meter.wait(gpu)?);
    // The same frame counted with nothing else to do, its reading polled for as the
    // session's thread polls between commands.
    let mut idle: Vec<Reading> = Vec::new();
    for through in 0..10 {
        meter.measure(gpu, &pipeline.output(), graphs, through);
        idle.extend(meter.wait(gpu)?);
    }

    let (wall, wall_min) = median(with);
    let (plain, _) = median(without.iter().map(|t| t.wall_ms).collect());
    let (cpu, _) = median(counting);
    // A count the GPU gave no times for has none.
    let timed: Vec<f64> = readings
        .iter()
        .chain(&idle)
        .map(|r| r.gpu_ms)
        .filter(|ms| !ms.is_nan())
        .collect();
    let on_gpu = if timed.is_empty() {
        String::new()
    } else {
        let (gpu_ms, gpu_min) = median(timed);
        format!(", {gpu_ms:.2} ms on the GPU (min {gpu_min:.2})")
    };
    let (late, late_min) = median(readings.iter().map(|r| r.latency_ms).collect());
    let (idle_late, idle_min) = median(idle.iter().map(|r| r.latency_ms).collect());
    let name = match graph {
        ScopesGraph::Totals => "the totals",
        ScopesGraph::Histogram => "the totals and the histogram",
        ScopesGraph::Waveform => "the totals and the waveform",
        ScopesGraph::Vectorscope => "the totals and the vectorscope",
    };
    println!(
        "With {name} counted after each frame, per exposure change, median of {}: {wall:.2} ms submit to done (min {wall_min:.2}), {:+.2} ms; counting took {cpu:.3} ms to submit{on_gpu}",
        without.len(),
        wall - plain,
    );
    let replaced = without.len() - readings.len();
    println!(
        "Read back: {} of {} frames' readings{}; each picked up {late:.2} ms after its count was submitted (min {late_min:.2}), polled for between changes; {idle_late:.2} ms (min {idle_min:.2}) with nothing else to do, median of {}",
        readings.len(),
        without.len(),
        if replaced == 0 {
            String::new()
        } else {
            format!(
                ", {replaced} replaced by a later frame's while both staging buffers were mapping"
            )
        },
        idle.len()
    );
    let last = readings
        .last()
        .context("the last frame's reading arrives")?;
    let share = |count: u32| 100.0 * f64::from(count) / f64::from(last.totals.pixels.max(1));
    println!(
        "The last frame, {}×{}: {} pixels counted, {:.2}% with every channel at or below 0, {:.2}% with one at or above 1",
        last.width,
        last.height,
        last.totals.pixels,
        share(last.totals.shadows),
        share(last.totals.highlights)
    );
    Ok(pipeline)
}

/// Times operation `id` joining the plan, leaving it and joining again, each a rebuild
/// that keeps the compiled kernels and the cache points that still hold (decision 28),
/// then the joined plan built from nothing, as every rebuild was before, and checks that
/// the two give the same frame bit for bit.
async fn time_rebuilds(
    gpu: &GpuContext,
    mut pipeline: Pipeline,
    input: GpuImage,
    id: &str,
    base: pipeline::Plan,
    joined: pipeline::Plan,
) -> Result<()> {
    let ms = |since: Instant| since.elapsed().as_secs_f64() * 1e3;
    let mut kept = None;
    for (what, plan) in [
        ("joins", &joined),
        ("leaves", &base),
        ("joins again", &joined),
    ] {
        let kernels = pipeline.kernels();
        let start = Instant::now();
        pipeline = pipeline.update(gpu, plan.clone()).await?;
        let rebuilt_ms = ms(start);
        let timings = pipeline.render(gpu)?;
        let compiled = pipeline.kernels() - kernels;
        println!("{id} {what}: {}", rebuild(rebuilt_ms, compiled, &timings));
        if kept.is_none() {
            kept = Some(pipeline.output().download(gpu)?);
        }
    }

    // Every buffer freed and every kernel compiled again.
    drop(pipeline);
    let start = Instant::now();
    let mut fresh = Pipeline::new(gpu, joined, input).await?;
    let built_ms = ms(start);
    let timings = fresh.render(gpu)?;
    println!(
        "From nothing, as every rebuild was before: {}",
        rebuild(built_ms, fresh.kernels(), &timings)
    );
    let fresh = fresh.output().download(gpu)?;
    let kept = kept.expect("it joined");
    let same = kept.len() == fresh.len()
        && kept
            .iter()
            .zip(&fresh)
            .all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits));
    if !same {
        bail!("the frame after {id} joined differs from the one built from nothing");
    }
    println!("The frame after {id} joined equals the one built from nothing, bit for bit.");
    Ok(())
}

/// A rebuild's time, the kernels it compiled, and its first render's: where it began,
/// from submission to the GPU finishing, and on the GPU.
pub(crate) fn rebuild(rebuilt_ms: f64, compiled: usize, timings: &Timings) -> String {
    let gpu_ms: f64 = timings.passes.iter().map(|(_, ms)| ms).sum();
    let from = timings.passes.first().map_or("nothing", |(name, _)| name);
    format!(
        "rebuilt in {rebuilt_ms:.1} ms, compiling {compiled} kernel{}; its first render, from {from}, {:.1} ms submit to done{}; {:.1} ms in all",
        if compiled == 1 { "" } else { "s" },
        timings.wall_ms,
        if gpu_ms.is_nan() {
            String::new()
        } else {
            format!(" ({gpu_ms:.1} ms on the GPU)")
        },
        rebuilt_ms + timings.wall_ms
    )
}

/// Each pass's GPU time, those of the same name added up, as a viewport's tiles run
/// theirs once per tile.
pub(crate) fn gpu_times(timings: &Timings) -> String {
    let mut passes: Vec<(&str, f64, usize)> = Vec::new();
    for &(name, ms) in &timings.passes {
        match passes.iter_mut().find(|(seen, ..)| *seen == name) {
            Some((_, total, count)) => {
                *total += ms;
                *count += 1;
            }
            None => passes.push((name, ms, 1)),
        }
    }
    passes
        .iter()
        .map(|&(name, ms, count)| match count {
            1 => format!("{name} {ms:.2} ms GPU"),
            _ => format!("{name} {ms:.2} ms GPU in {count}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `preview --zoom`'s factor: a number above 0, 1 being 100%.
fn factor(value: &str) -> Result<f32, String> {
    match value.parse::<f32>() {
        Ok(factor) if factor.is_finite() && factor > 0.0 => Ok(factor),
        _ => Err(format!("a number above 0, 1 being 100%, not '{value}'")),
    }
}

/// `preview --at`'s point: two numbers, X and Y, separated by a comma.
fn point(value: &str) -> Result<[f32; 2], String> {
    let refuse = || format!("X,Y: two numbers separated by a comma, not '{value}'");
    let (x, y) = value.split_once(',').ok_or_else(refuse)?;
    let number = |text: &str| text.trim().parse::<f32>().ok().filter(|v| v.is_finite());
    match (number(x), number(y)) {
        (Some(x), Some(y)) => Ok([x, y]),
        _ => Err(refuse()),
    }
}

/// `--interval`: milliseconds above 0, a finite number.
fn interval_ms(value: &str) -> Result<f64, String> {
    match value.parse::<f64>() {
        Ok(ms)
            if std::time::Duration::try_from_secs_f64(ms / 1000.0)
                .is_ok_and(|duration| !duration.is_zero()) =>
        {
            Ok(ms)
        }
        _ => Err(format!("milliseconds above 0, not '{value}'")),
    }
}

#[cfg(test)]
mod tests;
