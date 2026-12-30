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

//! `export`: raws rendered and written where File on disk says (decision 56), through an
//! in-process session's export job as the app exports, or rendered directly for the
//! timings, a tile size and what a flag changes of the saved edit; the format and its
//! options from `-o` and the export settings, as darktable-cli takes them, and an Export
//! preset with `--preset` (decision 106).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use apertrust_base::folders::Folders;
use apertrust_base::settings::{Declared, Setting, Store, Stored};
use apertrust_engine::compute::Timings;
use apertrust_engine::export::{Tiling, export_at};
use apertrust_engine::export_job;
use apertrust_engine::export_preview::{self, Ask, folder_of, on_card};
use apertrust_engine::gpu::{self, GpuContext};
use apertrust_engine::jobs::JobEvent;
use apertrust_engine::names::{self, Shot};
use apertrust_engine::pipeline::{self, Limits, Pipe, Pipeline};
use apertrust_engine::raw_histogram;
use apertrust_engine::session::{
    self, ExportSettings, ExportStatus, PhotoResult, Session, SessionError, tool_notes,
};
use apertrust_engine::settings::{self as engine, Source};
use apertrust_engine::{raw, sidecar};
use apertrust_export::disk::{
    Disk, Error as DiskError, Prepared, Skipped, Stored as DiskStored, Target, Why,
};
use apertrust_export::settings::registry::{
    EXPORT_DISK_ON_CONFLICT, EXPORT_DISK_PATH, EXPORT_FORMAT, EXPORT_JPEG_QUALITY,
    EXPORT_JPEG_SUBSAMPLE, EXPORT_PNG_BIT_DEPTH, EXPORT_PNG_COMPRESSION, EXPORT_SIZE_DPI,
    EXPORT_SIZE_MODE,
};
use apertrust_export::settings::{self as export_settings, FileFormat, SizeMode};
use apertrust_export::size::Request;
use apertrust_export::{Format, Places, variables};
use apertrust_library::presets;
use apertrust_plugin::ImageDesc;
use apertrust_tools::Base;

use crate::set_flags::{SetFlags, read_sets, set_controls, set_params};
use crate::sidecar_edit::{clamp_read, instances, saved_edit};
use crate::{OPERATIONS, TOOLS, backend_named, notes, places};

/// `export FILE...` and its flags.
#[derive(Debug, clap::Args)]
pub struct Args {
    #[arg(required = true, value_name = "FILE")]
    pub files: Vec<PathBuf>,
    /// Where to write: a pattern of darktable's variables such as
    /// `$(FILE.FOLDER)/exported/$(FILE.NAME)`, export.disk.path where left out; a
    /// folder that exists is `FOLDER/$(FILE.NAME)`. An extension chooses the format, as
    /// darktable-cli's does, whatever export.format says (jpg or jpeg for JPEG, png
    /// for PNG), and is not part of the name; without one the format is export.format's.
    /// With several files and no variable, `_$(SEQUENCE)` is added. Never a folder in a
    /// camera card's `DCIM`: it is refused, and another folder here is the way out.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Apply an Export preset over the export settings first, every setting it holds
    /// and the defaults for the rest, its size included, the other flags winning over
    /// it: a built-in by its id (for-sharing, full-size-jpeg), else the user data
    /// folder's preset of exactly this name, else a built-in by its English name. None
    /// is an error listing them.
    #[arg(long, value_name = "NAME")]
    pub preset: Option<String>,
    /// The largest width in pixels, as darktable-cli's --width; 0 for no limit, by
    /// default, or the preset's.
    #[arg(long)]
    pub width: Option<u32>,
    /// The largest height in pixels, as darktable-cli's --height; 0 for no limit, by
    /// default, or the preset's.
    #[arg(long)]
    pub height: Option<u32>,
    /// High quality resampling, as darktable-cli's --hq (0, 1, false or true): every
    /// operation before output colour at full resolution and the resample just
    /// before it; otherwise the resample after demosaic. True by default, as in
    /// darktable-cli, or the preset's.
    #[arg(long, value_name = "BOOL", value_parser = parse_bool)]
    pub hq: Option<bool>,
    /// Allow upscaling, as darktable-cli's --upscale (0, 1, false or true): a size
    /// larger than the image grows it, up to 100 times; a side left at 0 takes the
    /// photo's own, as darktable-cli has it, so a single limit never upscales, without
    /// --preset. False by default, or the preset's.
    #[arg(long, value_name = "BOOL", value_parser = parse_bool)]
    pub upscale: Option<bool>,
    #[command(flatten)]
    pub flags: SetFlags,
    /// Leave an operation out; repeat for more.
    #[arg(long = "skip", value_name = "OPERATION")]
    pub skips: Vec<String>,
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
    /// Render each photo this many times directly, outside the export job, and log
    /// each render's time under `-d perf`: at 1 tiled as it needs, as the job does, as
    /// the timing workflow exports; above 1 whole, with each operation's median GPU
    /// time and the median render, the first, on a cold GPU, counted too.
    #[arg(long)]
    pub runs: Option<u32>,
    /// Render in tiles of this many pixels across and down. Without it the export
    /// tiles only when the whole image would take more GPU memory than the engine's
    /// budget or a buffer larger than the adapter can bind.
    #[arg(long, value_name = "PIXELS")]
    pub tile: Option<u32>,
}

/// `export FILE...`: an Export preset applied first over the export settings in `store`,
/// the user data folder's from `folders`, then the size the flags ask for, and the photos
/// rendered and written; `engine` gives the engine's options from the settings and the
/// command's own `--adapter` and `--backend`.
pub(crate) fn run(
    args: Args,
    mut store: Store,
    folders: Option<&Folders>,
    engine: impl FnOnce(&Store, Option<String>, Option<gpu::Backend>) -> engine::Options,
) -> Result<()> {
    let Args {
        files,
        output,
        preset,
        width,
        height,
        hq,
        upscale,
        flags,
        skips,
        adapter,
        backend,
        runs,
        tile,
    } = args;
    if let Some(name) = &preset {
        let presets = folders.map(|folders| folders.presets("export"));
        let settings = export_preset(name, presets.as_deref())?;
        export_settings::apply_preset(&mut store, &settings);
    }
    let engine = engine(&store, adapter, backend);
    let sizes = Sizes {
        width,
        height,
        hq,
        upscale,
    };
    let request = sizes.request(preset.is_some().then_some(&store));
    if let Some(name) = &preset {
        let Request { width, height, .. } = request;
        let (upscale, hq) = (request.upscale, request.high_quality);
        let scale = request.scale.as_deref().unwrap_or("none");
        tracing::debug!(
            target: "settings",
            "--preset {name}: size {width} × {height} px, scale {scale}, upscale {upscale}, high quality {hq}"
        );
    }
    export_all(
        &files,
        output.as_deref(),
        &request,
        &store,
        &flags,
        &skips,
        engine,
        runs.map(|runs| runs.max(1)),
        tile,
        &export_preview::ask(),
    )
}

/// What `export` does for every photo of its run.
struct Run<'a> {
    request: &'a Request,
    flags: &'a SetFlags,
    skips: &'a [String],
    engine: &'a engine::Options,
    runs: u32,
    tile: Option<u32>,
    format: Format,
    disk: Disk,
    /// What the variables take from the run itself.
    names: names::Export,
}

/// `export`: `files` to the files File on disk (decision 56) names, `output` over
/// export.disk.path, as darktable-cli has it, through an in-process session's export job
/// ([`export_in_session`]), as the app exports; with `--runs` above 1, `--tile`, `--skip`,
/// `--set` or `--param`, each through [`export`] in turn, rendered directly outside the
/// job, for the timings and the harness, and for what a flag changes of the saved edit,
/// which the job takes as it is (D12). Either way a photo that fails is reported and the
/// others go on, and the status is that of any having failed, as darktable-cli's; a
/// failure of the destination, a folder that cannot be made or written, stops the run,
/// since every later photo would fail the same way, as darktable's export job stops
/// (`Error::destination`). `-o`'s path is asked through `ask` before it is read
/// ([`destination`]), and the direct render asks the destination's folder before any photo,
/// as the job does ([`export_job::ask_destination`]): one that does not answer stops the
/// run, nothing rendered or written.
#[allow(
    clippy::too_many_arguments,
    reason = "the export command's flags, one by one"
)]
/// Blocking CLI orchestration: one export command owns the calling thread. Engine
/// futures are driven individually with pollster, never on a shared async executor.
fn export_all(
    files: &[PathBuf],
    output: Option<&Path>,
    request: &Request,
    store: &Store,
    flags: &SetFlags,
    skips: &[String],
    engine: engine::Options,
    runs: Option<u32>,
    tile: Option<u32>,
    ask: &Ask,
) -> Result<()> {
    // The destination and the pattern are checked before any raw is decoded (D8).
    let (pattern, format) = destination(output, store, ask)?;
    log_setting(store, &EXPORT_DISK_ON_CONFLICT, "");
    let on_conflict = store.get(&EXPORT_DISK_ON_CONFLICT);
    let largest = |side: u32| {
        if side == 0 {
            0
        } else {
            side.min(format.largest())
        }
    };
    let names = names::Export::new(
        names::now(),
        variables::Size {
            width: largest(request.width),
            height: largest(request.height),
        },
        request.upscale,
        apertrust_base::program!().version,
        places(),
    );
    let disk = Disk::new(&pattern, on_conflict, files.len(), names.home())?;
    // Any of these renders each photo directly, outside the job: the timings, a tile size
    // and what a flag changes of the saved edit, which the job takes as it is (D12).
    let Some(runs) =
        runs.or_else(|| (tile.is_some() || !skips.is_empty() || !flags.is_empty()).then_some(1))
    else {
        let settings = ExportSettings {
            path: pattern,
            on_conflict,
            format,
            size: request.clone(),
        };
        return export_in_session(files, settings, places(), engine);
    };
    // The folder the photos go under, asked before any photo as the job asks it, so a
    // share that hangs ends the run, not holds it.
    export_job::ask_destination(&pattern, names.home(), ask)?;
    let run = Run {
        request,
        flags,
        skips,
        engine: &engine,
        runs,
        tile,
        format,
        disk,
        names,
    };
    // Made once, for the first photo that is decoded, and kept for the others, with the
    // budget measured as it opens.
    let mut gpu = None;
    let mut failed = 0;
    for (index, file) in files.iter().enumerate() {
        let number = index as u32 + 1;
        let Err(error) = export(file, number, &run, &mut gpu) else {
            continue;
        };
        if files.len() == 1 {
            return Err(error);
        }
        eprintln!("apertrust-cli: {}: {error:#}", file.display());
        failed += 1;
        let destination = destination_failed(&error);
        if destination {
            let rest = files.len() - index - 1;
            if rest > 0 {
                eprintln!("apertrust-cli: the destination failed: {rest} not reached");
            }
            failed += rest;
            break;
        }
    }
    if failed > 0 {
        bail!("{failed} of {} photos not exported", files.len());
    }
    Ok(())
}

/// `export` through an in-process session's export job (decision 56; `docs/engine.md`,
/// The CLI): the session started, and the job run in it ([`run_job`]), its notes said on
/// stderr.
fn export_in_session(
    files: &[PathBuf],
    settings: ExportSettings,
    places: Places,
    engine: engine::Options,
) -> Result<()> {
    // The CLI writes no disk cache: none of its commands keeps anything there yet, and it
    // creates no folder (decision 43).
    let (session, _, wakes) = Session::headless(
        &engine,
        OPERATIONS,
        TOOLS,
        apertrust_base::program!().version,
        None,
    )?;
    run_job(
        &session,
        &wakes,
        files,
        settings,
        places,
        &mut std::io::stderr(),
    )
}

/// `export`'s job in `session`, whose events `wakes` wakes this for: `Export` sent, and
/// each photo's result printed as the job reports it, each note of a photo written said on
/// `warnings` ([`notes::warn`]), until the job ends. A single photo's failure is the
/// command's error, as before the job.
fn run_job(
    session: &Session,
    wakes: &Receiver<()>,
    files: &[PathBuf],
    settings: ExportSettings,
    places: Places,
    warnings: &mut dyn Write,
) -> Result<()> {
    let command = session.send(session::Command::Export {
        photos: files.to_vec(),
        settings,
        places,
    });
    let mut job = None;
    let mut printed = Printed::new(files, warnings);
    let mut ended = None;
    while ended.is_none() {
        // The session wakes this as events arrive; a look now and then besides, should
        // its thread end without a word.
        let _ = wakes.recv_timeout(Duration::from_millis(200));
        for event in session.events() {
            match event {
                session::Event::Job {
                    event: JobEvent::Added { job: added, .. },
                    command: Some(sent),
                } if sent == command => job = Some(added),
                session::Event::Export { job: own, status } if Some(own) == job => {
                    printed.status(status);
                }
                session::Event::Job {
                    event:
                        JobEvent::Ended {
                            job: own, failure, ..
                        },
                    ..
                } if Some(own) == job => ended = Some(failure),
                session::Event::Failed(SessionError::Stopped) => bail!("the engine stopped"),
                session::Event::Failed(error) => tracing::warn!(target: "pipe", "{error}"),
                _ => {}
            }
        }
    }
    if let Some(message) = printed.single {
        return Err(anyhow!(message));
    }
    // A job that ended failed before any photo, which the checks before it leave only to
    // the engine itself.
    if let Some(Some(failure)) = ended
        && printed.done == 0
    {
        bail!("{}", failure.reason);
    }
    if printed.failed > 0 {
        bail!("{} of {} photos not exported", printed.failed, files.len());
    }
    Ok(())
}

/// What `export` has printed of its job's photos.
struct Printed<'a> {
    files: &'a [PathBuf],
    /// Where the notes of the photos written are said: stderr, but in a test.
    warnings: &'a mut dyn Write,
    /// When each photo began, for its line.
    started: Vec<Instant>,
    /// How many photos have ended.
    done: usize,
    /// How many were not exported: failed, or not reached after a failure of the
    /// destination.
    failed: usize,
    /// A single photo's failure, which is the command's error, as before the job.
    single: Option<String>,
}

impl<'a> Printed<'a> {
    fn new(files: &'a [PathBuf], warnings: &'a mut dyn Write) -> Self {
        Self {
            files,
            warnings,
            started: vec![Instant::now(); files.len()],
            done: 0,
            failed: 0,
            single: None,
        }
    }

    /// Prints what the job reports, as `export` printed each photo before the job.
    fn status(&mut self, status: ExportStatus) {
        match status {
            ExportStatus::Started { index, .. } => self.started[index] = Instant::now(),
            ExportStatus::Done { index, result } => {
                self.done += 1;
                self.photo(index, result);
            }
            ExportStatus::Finished(summary) => {
                if summary.not_reached > 0 && self.failed > 0 && self.files.len() > 1 {
                    let rest = summary.not_reached;
                    eprintln!("apertrust-cli: the destination failed: {rest} not reached");
                }
                self.failed += summary.not_reached;
            }
        }
    }

    fn photo(&mut self, index: usize, result: PhotoResult) {
        match result {
            PhotoResult::Written {
                path,
                width,
                height,
                tiles,
                notes,
                ..
            } => {
                let tiles = if tiles > 1 {
                    format!(" in {tiles} tiles")
                } else {
                    String::new()
                };
                let stored = DiskStored::Written(path);
                let started = self.started[index];
                println!("{}", stored_line(&stored, width, height, &tiles, started));
                notes::warn(self.warnings, &self.files[index], &notes);
            }
            PhotoResult::Skipped { path, why } => {
                println!("{}", skipped_line(&Skipped { path, why }));
            }
            PhotoResult::Failed(failure) => {
                self.failed += 1;
                if self.files.len() == 1 {
                    self.single = Some(failure.message);
                } else {
                    let file = self.files[index].display();
                    eprintln!("apertrust-cli: {file}: {}", failure.message);
                }
            }
        }
    }
}

/// Photo number `number` of the run: rendered, and written as File on disk says, or
/// skipped before it is rendered where On conflict leaves it out.
fn export(
    path: &Path,
    number: u32,
    run: &Run<'_>,
    gpu: &mut Option<(GpuContext, u64)>,
) -> Result<()> {
    let Run {
        request,
        flags,
        skips,
        engine,
        runs,
        tile,
        format,
        disk,
        names,
    } = run;
    let runs = (*runs).max(1);
    // The flags are checked before the raw is decoded, and a choice's option against the
    // photo's list after it (decision 30).
    let (mut edit, newer) = saved_edit(path, OPERATIONS, TOOLS, engine.tone_mapper)?;
    let sets = read_sets(&flags.sets, TOOLS)?;
    set_params(&mut edit, &flags.params, OPERATIONS, TOOLS)?;
    let start = Instant::now();
    let raw = apertrust_raw::decode_file(path)?;
    let mut image = raw::image_context(&raw);
    image.warp_interpolator = engine.warp_interpolator;
    let base = Base::new(OPERATIONS, &image);
    if !newer {
        clamp_read(&mut edit, TOOLS, &image, &base);
    }
    set_controls(&mut edit, &sets, OPERATIONS, TOOLS, (&image, &base))?;
    // The budget measured once a command, before any upload, which the plan counts as
    // its input (decision 117).
    if gpu.is_none() {
        let opened = pollster::block_on(GpuContext::new(&engine.gpu))?;
        let budget = engine.budget(&opened);
        *gpu = Some((opened, budget));
    }
    let (gpu, budget) = gpu.as_ref().expect("made above");
    let instances = instances(&edit, (&image, &base), skips)?;
    let limits = Limits {
        budget: *budget,
        ..Limits::of(gpu)
    };
    let input =
        raw::upload(gpu, &raw).context("the raw stage takes only 16-bit mosaics so far")??;
    let (resample, extent) =
        export_job::size(request, format, &instances, &image, input.desc(), &limits)?;
    // The file's name, and so whether the photo is exported at all, before it is rendered:
    // the folder made, On conflict applied, and the temporary file the render is written to.
    let sizes = names::Sizes {
        sensor: variables::Size {
            width: raw.width,
            height: raw.height,
        },
        developed: variables::Size {
            width: image.width,
            height: image.height,
        },
        crop: variables::Size {
            width: extent[0],
            height: extent[1],
        },
    };
    // The copy's fields, name and count from its sidecar, or darktable's `.xmp` with none.
    let copy = names::CopyFields::read(path);
    let values = names.values(path, &Shot::of(&raw), number, sizes, &copy);
    // The edit's change time, for Overwrite if changed: the sidecar's; none, no edit.
    let changed = std::fs::metadata(sidecar::path_for(path))
        .and_then(|m| m.modified())
        .ok();
    refuse_card(disk, &values, format.extension())?;
    let target = match disk.prepare(&values, format.extension(), changed)? {
        Prepared::Write(target) => target,
        Prepared::Skip(skipped) => {
            println!("{}", skipped_line(&skipped));
            return Ok(());
        }
    };
    if runs == 1 {
        let tiling = tile.map_or(
            Tiling::Auto {
                budget: limits.budget,
            },
            |edge| Tiling::Tiles([edge, edge]),
        );
        let exported =
            pollster::block_on(export_at(gpu, &instances, &image, input, tiling, resample))?;
        let ImageDesc { width, height, .. } = exported.desc;
        let stored = write(target, format, &exported.pixels, width, height)?;
        let tiles = if exported.tiles > 1 {
            format!(" in {} tiles", exported.tiles)
        } else {
            String::new()
        };
        println!("{}", stored_line(&stored, width, height, &tiles, start));
        if matches!(stored, DiskStored::Written(_)) {
            let noted = (exported.notes.iter()).map(|(operation, i, note)| (*operation, *i, note));
            notes::warn_of_plan(&mut std::io::stderr(), path, noted, TOOLS);
        }
        return Ok(());
    }
    // The raw's histogram where an instance reads it, as an export counts it (decision 87).
    pollster::block_on(raw_histogram::fill(gpu, &instances, &mut image, &input))?;
    let pipe = resample.map_or(Pipe::Export, Pipe::Resampled);
    let plan = pipeline::plan(&instances, &image, input.desc(), pipe, &limits)?;
    let noted = tool_notes(TOOLS, plan.notes());
    let (_, output_desc) = plan.output();
    let (width, height) = (output_desc.width, output_desc.height);
    // Each operation's passes, in dispatch order, to add their times up.
    let operations: Vec<(&str, usize)> = plan
        .operations
        .iter()
        .map(|op| (op.id, op.passes.len()))
        .collect();
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input))?;
    let mut renders = Vec::new();
    for _ in 0..runs {
        renders.push(pipeline.render(gpu)?);
    }
    if runs > 1 {
        log_medians(&operations, &renders);
    }

    let stored = write(
        target,
        format,
        &pipeline.output().download(gpu)?,
        width,
        height,
    )?;
    println!("{}", stored_line(&stored, width, height, "", start));
    if matches!(stored, DiskStored::Written(_)) {
        notes::warn(&mut std::io::stderr(), path, &noted);
    }
    Ok(())
}

/// Refuses the photo whose file `disk` names under a folder in a camera card's `DCIM`, before
/// the folder is made: Apertrust writes nothing among a camera's photos (decision 85), and the
/// job refuses it too. Run just before `Disk::prepare`, which reads the same folders.
fn refuse_card(disk: &Disk, values: &variables::Values, extension: &str) -> Result<()> {
    if let Ok(file) = disk.name(values, extension)
        && let Some(on) = on_card(&folder_of(&file))
    {
        return Err(on.into());
    }
    Ok(())
}

/// What `export` says of a photo it left out.
fn skipped_line(skipped: &Skipped) -> String {
    let why = match skipped.why {
        Why::Exists => "a file is there",
        Why::NotChanged => "not changed since it was exported",
    };
    format!("Skipped {} ({why})", skipped.path.display())
}

/// What `export` says of a photo it stored, `extra` after the size.
fn stored_line(
    stored: &DiskStored,
    width: u32,
    height: u32,
    extra: &str,
    start: Instant,
) -> String {
    match stored {
        DiskStored::Written(path) => format!(
            "Wrote {} ({width}×{height}){extra} in {:.2} s",
            path.display(),
            start.elapsed().as_secs_f64()
        ),
        DiskStored::Skipped(skipped) => skipped_line(skipped),
    }
}

/// The size flags of `export`, `--width`, `--height`, `--hq` and `--upscale`, each
/// where given, to make the size it asks for with or without a preset.
struct Sizes {
    width: Option<u32>,
    height: Option<u32>,
    hq: Option<bool>,
    upscale: Option<bool>,
}

impl Sizes {
    /// The size `export` asks for: as darktable-cli's flags give it, each at darktable-cli's
    /// default where not given, and its rules; or, with a preset applied to `preset`'s
    /// store, the size its settings ask for, as the Export tool asks it, each flag given
    /// winning over it, a width or height given ending a scale and the export module's
    /// rule, so a single limit given never upscales, as without a preset (decision 106).
    fn request(&self, preset: Option<&Store>) -> Request {
        let Some(store) = preset else {
            return Request {
                width: self.width.unwrap_or(0),
                height: self.height.unwrap_or(0),
                scale: None,
                upscale: self.upscale.unwrap_or(false),
                high_quality: self.hq.unwrap_or(true),
                // darktable-cli's rules, not its export module's.
                dialog: false,
            };
        };
        let mut request = export_settings::size(store);
        if self.width.is_some() || self.height.is_some() {
            request.scale = None;
            request.dialog = false;
        }
        request.width = self.width.unwrap_or(request.width);
        request.height = self.height.unwrap_or(request.height);
        request.upscale = self.upscale.unwrap_or(request.upscale);
        request.high_quality = self.hq.unwrap_or(request.high_quality);
        request
    }
}

/// The settings of the Export preset `--preset` names (decision 106): a built-in by its
/// id, else the person's in `folder`, the user data folder's `presets/export`, whose name
/// is exactly `name`, else a built-in by its British English name. None is an error
/// listing the presets there are; one a newer Apertrust wrote is refused.
fn export_preset(name: &str, folder: Option<&Path>) -> Result<Vec<(String, String)>> {
    let builtins = presets::builtins("export");
    if let Some((_, stored)) = builtins.iter().find(|(id, _)| *id == name) {
        return Ok(stored.settings.clone());
    }
    let listed = folder.map(|folder| presets::list(folder, presets::Kind::Preset));
    for (path, error) in listed.iter().flat_map(|listed| &listed.failed) {
        let path = path.display();
        tracing::warn!(target: "settings", "preset {path} not read: {error}");
    }
    let own: Vec<presets::Stored> = (listed.into_iter())
        .flat_map(|listed| listed.files)
        .filter(|stored| {
            stored.entries.is_empty() && stored.settings_tool.as_deref() == Some("export")
        })
        .collect();
    if let Some(stored) = own.iter().find(|stored| stored.name.trim() == name) {
        if let Some(newer) = stored.newer() {
            bail!("the Export preset {name}: {newer}, which this Apertrust cannot apply");
        }
        tracing::debug!(target: "settings", "--preset {name}: {}", stored.path.display());
        return Ok(stored.settings.clone());
    }
    if let Some((_, stored)) = builtins.iter().find(|(_, stored)| stored.name == name) {
        return Ok(stored.settings.clone());
    }
    let mut names: Vec<String> = builtins.iter().map(|(id, _)| (*id).to_owned()).collect();
    names.extend(own.iter().map(|stored| stored.name.trim().to_owned()));
    bail!(
        "no Export preset named {name:?}; the presets are: {}",
        names.join(", ")
    )
}

/// The format `-o`'s extension chooses, as darktable-cli chooses it (`src/cli/main.c`):
/// `jpg` or `jpeg` for JPEG and `png` for PNG, its case counting, whatever `export.format`
/// says; with the options the export settings in `store` give it, as darktable-cli's
/// format takes them from darktablerc (decision 56). Each is logged under `-d settings`
/// with where it came from.
fn format_of(output: &Path, store: &Store) -> Result<Format> {
    let extension = output.extension().map(|e| e.to_string_lossy());
    let chosen = match extension.as_deref() {
        None | Some("") => bail!("no output file extension given: {}", output.display()),
        Some("jpg" | "jpeg") => FileFormat::Jpeg,
        Some("png") => FileFormat::Png,
        Some(other) => bail!("unknown extension '.{other}': export writes .jpg, .jpeg and .png"),
    };
    let (id, value) = (EXPORT_FORMAT.id, shown(&EXPORT_FORMAT, &chosen));
    tracing::debug!(target: "settings", "{id}: {value}, from: {}", Source::Flag("-o"));
    Ok(format_with_options(store, chosen))
}

/// `chosen` with the options the export settings in `store` give it, each logged with
/// where it came from.
pub(crate) fn format_with_options(store: &Store, chosen: FileFormat) -> Format {
    let format = export_settings::format(store, chosen);
    match format {
        Format::Jpeg(options) => {
            log_setting(store, &EXPORT_JPEG_QUALITY, "");
            log_setting(store, &EXPORT_JPEG_SUBSAMPLE, "");
            // The density follows the size's mode, as darktable's `metadata/resolution`,
            // and the dpi gives it in the print modes.
            let density = format!("density: {} dpi", options.dpi);
            log_setting(store, &EXPORT_SIZE_MODE, &density);
            if matches!(store.get(&EXPORT_SIZE_MODE), SizeMode::Cm | SizeMode::Inch) {
                log_setting(store, &EXPORT_SIZE_DPI, "");
            }
        }
        Format::Png(_) => {
            log_setting(store, &EXPORT_PNG_BIT_DEPTH, "");
            log_setting(store, &EXPORT_PNG_COMPRESSION, "");
        }
    }
    format
}

/// Where `-o` sends the files, as darktable-cli reads it (`src/cli/main.c`), as a pattern
/// of darktable's variables without the format's extension, and the format:
///
/// - left out: export.disk.path, and the format export.format gives;
/// - a folder that exists: `FOLDER/$(FILE.NAME)`, and the format export.format gives, where
///   darktable-cli's is JPEG;
/// - a name with an extension: the name without it, and the format the extension chooses
///   ([`format_of`]), whatever export.format says.
///
/// A path given with `-o` is asked through `ask` ([`export_job::ask_folder`]) before anything
/// reads it, so one on a share that does not answer ends the run, not holds it. The ask is
/// of the path itself, as written, whether it is a folder or a file: a
/// folder needs it, a file's metadata waits on its folder just the same, and the text alone
/// cannot tell the two apart, since a folder may be named with an extension.
fn destination(output: Option<&Path>, store: &Store, ask: &Ask) -> Result<(String, Format)> {
    let from_settings = || {
        log_setting(store, &EXPORT_FORMAT, "");
        format_with_options(store, store.get(&EXPORT_FORMAT))
    };
    // A pattern reads `/` only: a `\` would escape, so where `\` separates a path's folders
    // too, as on Windows, it becomes a `/`.
    let text = |path: &Path| {
        let text = path.to_string_lossy();
        if std::path::is_separator('\\') {
            text.replace('\\', "/")
        } else {
            text.into_owned()
        }
    };
    let Some(output) = output else {
        log_setting(store, &EXPORT_DISK_PATH, "");
        return Ok((store.get(&EXPORT_DISK_PATH), from_settings()));
    };
    export_job::ask_folder(output, ask)?;
    if output.is_dir() {
        let folder = text(output);
        let pattern = format!("{}/$(FILE.NAME)", folder.trim_end_matches('/'));
        tracing::debug!(target: "pipe", "output is a folder: the pattern is {pattern}");
        return Ok((pattern, from_settings()));
    }
    let format = format_of(output, store)?;
    Ok((text(&output.with_extension("")), format))
}

/// Logs `store`'s value of `setting` under `-d settings`, with where it came from, then
/// `note` where there is one.
fn log_setting<T: Stored>(store: &Store, setting: &Setting<T>, note: &str) {
    let value = shown(setting, &store.get(setting));
    let from = source(store, setting);
    let note = if note.is_empty() {
        String::new()
    } else {
        format!(", {note}")
    };
    tracing::debug!(target: "settings", "{}: {value}, from: {from}{note}", setting.id);
}

/// Where `store`'s value of `setting` came from: `--conf`, the file or the default.
fn source<T: Stored>(store: &Store, setting: &Setting<T>) -> Source {
    if store.overridden(setting) {
        Source::Conf
    } else if store.kept(setting).is_some() {
        Source::File
    } else {
        Source::Default
    }
}

/// `value` of `setting` as `settings.toml` holds it: a choice by its id, in quotes.
fn shown<T: Stored>(setting: &Setting<T>, value: &T::Owned) -> String {
    setting
        .write(value)
        .map_or_else(String::new, |value| value.to_string())
}

/// Whether `error` is the destination's, not the photo's: a folder that cannot be made or
/// written, or a disk full, over quota or read-only, found by the rename or by the encoder
/// as it writes. A run of several photos stops at one.
fn destination_failed(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<DiskError>()
        .is_some_and(DiskError::destination)
        || error
            .downcast_ref::<apertrust_export::Error>()
            .is_some_and(apertrust_export::Error::destination)
}

/// Writes an image output colour has encoded for darktable's sRGB in `format`, through
/// `apertrust-export`, into the photo's temporary file, and renames it into place. Dropped
/// on an error, the target removes the file.
fn write(
    mut target: Target,
    format: &Format,
    rgba: &[[f32; 4]],
    width: u32,
    height: u32,
) -> Result<DiskStored> {
    let image = apertrust_export::Image::new(rgba, width, height)?;
    let start = Instant::now();
    let path = target.path();
    let mut out = std::io::BufWriter::new(target.file());
    let context = || format!("cannot write {}", path.display());
    format.write(image, &mut out).with_context(context)?;
    // The buffer's last bytes can meet a full disk too: an export error, so it is told.
    out.flush()
        .map_err(apertrust_export::Error::Io)
        .with_context(context)?;
    drop(out);
    let stored = target.finish()?;
    tracing::debug!(
        target: "perf",
        "wrote {} in {:.0} ms",
        apertrust_base::fs::file_name(&path),
        start.elapsed().as_secs_f64() * 1e3
    );
    Ok(stored)
}

/// The median of the whole render and of each operation's GPU time, its passes added
/// up, over several renders: one line each, since they are what `--runs` asks for.
fn log_medians(operations: &[(&str, usize)], renders: &[Timings]) {
    let median = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    };
    let gpu = median(
        renders
            .iter()
            .map(|r| r.passes.iter().map(|(_, ms)| ms).sum())
            .collect(),
    );
    let wall = median(renders.iter().map(|r| r.wall_ms).collect());
    tracing::debug!(
        target: "perf",
        "median of {} renders: {wall:.1} ms, GPU: {gpu:.1} ms",
        renders.len(),
    );
    let mut first = 0;
    for &(id, count) in operations {
        let times = renders
            .iter()
            .map(|r| {
                r.passes[first..first + count]
                    .iter()
                    .map(|(_, ms)| ms)
                    .sum()
            })
            .collect();
        tracing::debug!(target: "perf", "median {id}: {:.1} ms GPU", median(times));
        first += count;
    }
}

/// darktable-cli's boolean options' values, `--hq` and `--upscale`: 0, 1, false or true,
/// whatever their case.
fn parse_bool(value: &str) -> Result<bool, String> {
    match value.to_ascii_uppercase().as_str() {
        "0" | "FALSE" => Ok(false),
        "1" | "TRUE" => Ok(true),
        _ => Err(format!("{value} is none of 0, 1, false and true")),
    }
}

#[cfg(test)]
mod tests;
