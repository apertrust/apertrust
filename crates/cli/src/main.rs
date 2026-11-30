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

//! `apertrust-cli`: headless Apertrust.
//!
//! It reads the engine's settings, `[engine]`, and the export settings, `[export]`, from
//! `settings.toml` in its user data folder, the app's, found by `apertrust_base::folders`
//! (`--user-data-dir`, then `APERTRUST_USER_DATA_DIR`, then the platform's), and never
//! writes them: it creates nothing in finding the folder (`Folders::find_to_read`) and its
//! store is read-only (decision 43). Only the commands that run the engine read them, and
//! `cache info` the cache's, `[cache]`. A flag of its own, `--adapter` or `--backend`,
//! comes first (wgpu's `WGPU_BACKEND` before `--backend`, decision 82), then
//! `--conf KEY=VALUE`, which sets one for the run and is never written, then the file.
//! `export` takes from the export settings what darktable-cli takes from darktablerc, the
//! format's options, and its own flags give the rest (decision 56); `export --preset`
//! applies an Export preset over them first, a built-in or one in the user data folder's
//! `presets/export/` (decision 106).

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use apertrust_base::folders::{self, Folders, Given};
use apertrust_base::settings::{Declared, FileStorage, Overrides, Store};
use apertrust_engine::compute::{GpuImage, Timings};
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::gpu::{self, GpuContext};
use apertrust_engine::history::{
    Change, Clock, Entry, Log, MachineId, Note, StepSource, Wrote, advance, default_tools, latest,
};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe, Pipeline};
use apertrust_engine::raw_histogram;
use apertrust_engine::scopes::{Graphs, Meter, Reading};
use apertrust_engine::settings::{self as engine, Flags};
use apertrust_engine::{raw, sidecar};
use apertrust_export::settings::{self as export_settings, FileFormat};
use apertrust_export::size::Request;
use apertrust_export::{Format, Places, png};
use apertrust_plugin::{ImageContext, Operation, ParamValues};
use apertrust_tools::{ControlValue, Mark, ProcessingTool, ToolValues};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

use crate::export::{Sizes, export_all, export_preset, format_with_options};
use crate::set_flags::{ControlSet, SetFlags, read_sets, set_controls, set_params};
use crate::sidecar_edit::{clamp_read, instances, saved, saved_edit, stamp, write_history};

mod beside;
mod cache;
mod export;
mod history;
mod import;
mod info;
mod library;
mod set_flags;
mod sidecar_edit;
mod zoom;

/// The operations and the tools the CLI hands the engine, as the app hands them.
const OPERATIONS: &[&dyn Operation] = apertrust_operations::OPERATIONS;
const TOOLS: &[&dyn ProcessingTool] = apertrust_tools::TOOLS;

/// The control `preview` times: the Exposure tool's Exposure.
const EXPOSURE: (&str, &str) = ("exposure", "exposure");

#[derive(Debug, Parser)]
#[command(version, about = "Headless Apertrust")]
struct Cli {
    #[command(subcommand)]
    command: Command,
    /// Switch on a debug domain, as darktable's -d, on stderr: gpu, raw, pipe, perf,
    /// memory, golden or settings; `all` for every one, `verbose` for more detail. Repeat
    /// for more. With a domain on, a banner naming the build comes first.
    #[arg(short = 'd', long = "debug", global = true, value_name = "DOMAIN")]
    debug: Vec<String>,
    /// The user data folder, whose settings.toml gives the engine's settings as it gives
    /// the app's: read, never written, and nothing created. In place of
    /// APERTRUST_USER_DATA_DIR's, else the platform's. A leading ~ is the home folder; one
    /// given that is missing is an error. The last given counts.
    #[arg(
        long,
        global = true,
        value_name = "DIR",
        visible_aliases = ["config-dir", "configdir"],
        overrides_with = "user_data_dir"
    )]
    user_data_dir: Option<PathBuf>,
    /// The cache folder, in place of APERTRUST_CACHE_DIR's, else the user data folder's
    /// cache when that is given, else the platform's. Nothing is created. A leading ~ is
    /// the home folder. The last given counts.
    #[arg(
        long,
        global = true,
        value_name = "DIR",
        visible_alias = "cachedir",
        overrides_with = "cache_dir"
    )]
    cache_dir: Option<PathBuf>,
    /// Set an engine, export or import setting for this run only, as darktable's --conf,
    /// never written: KEY is its id in settings.toml, such as engine.memory_budget,
    /// export.jpeg.quality or import.subfolder, and VALUE as the file holds it, but text without quotes. Before
    /// the file; a flag of its own, such as --adapter, comes first. Repeat for more; the
    /// last for one key counts.
    #[arg(long, global = true, value_name = "KEY=VALUE")]
    conf: Vec<String>,
    /// Open the GPU binding at most this many MiB of a buffer at once, as on a GPU that
    /// binds less, such as lavapipe's 128: the engine then runs the raw stage in row
    /// strips and tiles as it would there.
    #[arg(long, global = true, value_name = "MIB")]
    max_binding: Option<u64>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List GPU adapters and show the one the engine opens.
    Gpu {
        /// Use the adapter of exactly this name, else the first whose name contains it,
        /// ignoring case, or cpu for the software adapter (WARP, lavapipe); one that
        /// names none is an error. Before the settings' engine.adapter; empty for wgpu's
        /// choice.
        #[arg(long)]
        adapter: Option<String>,
        /// The graphics API: auto (wgpu's primary ones, Metal on macOS), dx12 or vulkan;
        /// one this build lacks, or that finds no adapter, is an error. Before --conf and
        /// the settings' engine.backend, after WGPU_BACKEND.
        #[arg(long, value_name = "NAME", value_parser = backend_named)]
        backend: Option<gpu::Backend>,
    },
    /// Decode a raw file and show what the decoder reports about it.
    Info { file: PathBuf },
    /// Import photos from a card or a folder, run in this process with no GPU: only those
    /// not imported before, by the check against Folder's tree and the default folder's,
    /// copied one at a time in the order of their paths, each whole or not at all, under
    /// its camera name, `_01` and on where the name is taken, its sidecars and darktable's
    /// .xmp with it; a copy already there byte for byte is skipped, and nothing on the
    /// source is written. The defaults are the user data folder's import.* settings, --conf
    /// over them, the flags over both; nothing is written to the settings. A problem
    /// (an unknown variable, a folder that cannot be written, a destination on the source,
    /// too little space) refuses the run before anything is copied. Exits with 1 where a
    /// photo failed, the copy stopped, the source could not be listed or a problem refused
    /// it; with 0 when every new photo was copied, or none was new.
    Import(import::Args),
    /// The library's commands, run in this process.
    Library {
        #[command(subcommand)]
        command: library::Command,
    },
    /// The disk cache's commands, run in this process with no GPU, in the cache folder
    /// --cache-dir names, else APERTRUST_CACHE_DIR's, else the user data folder's cache
    /// when that is given, else the platform's. Nothing is created: a folder that is
    /// missing is an empty cache.
    Cache {
        #[command(subcommand)]
        command: cache::Command,
    },
    /// Render a raw through the viewport pipe, time changes of the Exposure tool's
    /// Exposure as a slider drag sends them, and optionally save the viewport image. The
    /// raw stage and demosaic run at full resolution, every later operation at the
    /// viewport's size, and each change restarts from the newest cache point it leaves
    /// valid.
    Preview {
        file: PathBuf,
        /// Viewport bounds in pixels; the image is fitted inside.
        #[arg(long, default_value_t = 2560)]
        width: u32,
        #[arg(long, default_value_t = 1600)]
        height: u32,
        /// The Exposure tool's Exposure, in EV as darktable's slider shows it, −18 to
        /// +18 (+0.7 for a colour raw as first shown); the saved edit's when left out.
        #[arg(long, allow_negative_numbers = true)]
        exposure: Option<f32>,
        /// Exposure changes to time.
        #[arg(long, default_value_t = 30)]
        changes: u32,
        /// Save the viewport image here, as export writes a PNG.
        #[arg(long)]
        png: Option<PathBuf>,
        /// Then time an operation an unedited photo does not run joining the plan at its
        /// defaults, as a tool adds it, leaving, and joining again: each rebuild keeps
        /// the compiled kernels and the cache points that still hold (decision 28), and
        /// the first is compared with a pipeline built from nothing. Any operation
        /// whose manifest leaves `default_enabled` off, such as colorbalancergb or grain.
        #[arg(long, value_name = "OPERATION")]
        join: Option<String>,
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
        scopes: Option<ScopesGraph>,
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
        zoom: Option<f32>,
        /// With --zoom, the point shown at the bounds' centre, in the photo's coordinates:
        /// 0 to 1 across and down the photo as export renders it; 0.5,0.5 when left out.
        #[arg(long, value_name = "X,Y", value_parser = point, requires = "zoom")]
        at: Option<[f32; 2]>,
        /// With --zoom, once zoomed, move the centre across by a tenth of the view this
        /// many times, back at the photo's edge, each waited for, then print how many
        /// rendered and each render's time: a pan inside the rendered region's margin
        /// renders nothing (viewer.anticipate_move; decision 99).
        #[arg(long, value_name = "N", default_value_t = 0, requires = "zoom")]
        pans: u32,
        /// With --zoom at 100% or below, after any --pans, step the zoom this many times by
        /// 2% between Fit and 100%, towards 100% and back from it, as a pinch sends it, each
        /// waited for, then print each step's time to its frame: every new scale renders the
        /// detail.
        #[arg(long, value_name = "N", default_value_t = 0, requires = "zoom")]
        pinch: u32,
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
        beside_export: Option<u32>,
        /// With --beside-export, the milliseconds between two changes, as a drag sends one
        /// a display frame.
        #[arg(
            long,
            value_name = "MS",
            default_value_t = 16.7,
            value_parser = interval_ms,
            requires = "beside_export"
        )]
        interval: f64,
        /// Use the adapter of exactly this name, else the first whose name contains it,
        /// ignoring case, or cpu for the software adapter (WARP, lavapipe); one that
        /// names none is an error. Before the settings' engine.adapter; empty for wgpu's
        /// choice.
        #[arg(long)]
        adapter: Option<String>,
        /// The graphics API: auto (wgpu's primary ones, Metal on macOS), dx12 or vulkan;
        /// one this build lacks, or that finds no adapter, is an error. Before --conf and
        /// the settings' engine.backend, after WGPU_BACKEND.
        #[arg(long, value_name = "NAME", value_parser = backend_named)]
        backend: Option<gpu::Backend>,
    },
    /// Change the edit saved beside a raw, `FILE.apxmp`: tool values, and the parameters
    /// no tool owns yet, and which tools are on, one change added to its history, a step
    /// of each tool it writes; then show it. `export` and `preview` start from it. Resets
    /// apply before sets, and --enable and --disable after them, in the order given. An
    /// edit a newer Apertrust wrote is refused and left as it is; `export` and `preview`
    /// render what this build reads of it.
    Edit {
        file: PathBuf,
        #[command(flatten)]
        flags: SetFlags,
        /// The change's note, in your own words, stored as written: `history` lists it
        /// beside each step the change makes. Not used where nothing changes.
        #[arg(long, value_name = "TEXT", value_parser = clap::builder::NonEmptyStringValueParser::new())]
        note: Option<String>,
        /// Return a control to its default for the image, no longer kept; repeat for
        /// more.
        #[arg(long = "reset", value_name = "TOOL.CONTROL")]
        resets: Vec<String>,
        /// Return a parameter `--param` sets to its default for the image; repeat for
        /// more.
        #[arg(long = "reset-param", value_name = "OPERATION.PARAMETER")]
        param_resets: Vec<String>,
        /// Turn a tool on, with the values it kept and its defaults for the rest, as its
        /// header's rocker in the app does; repeat for more. A tool always on, as
        /// demosaic, is refused.
        #[arg(long = "enable", value_name = "TOOL")]
        enables: Vec<String>,
        /// Turn a tool off, keeping its values for when it is turned on again; repeat for
        /// more. A tool always on, as demosaic, is refused.
        #[arg(long = "disable", value_name = "TOOL")]
        disables: Vec<String>,
        /// Start from no settings at all. The saved edit is still read first, and one
        /// this build cannot read, or a newer Apertrust's, is refused and left as it is;
        /// delete `FILE.apxmp` to start over.
        #[arg(long)]
        clear: bool,
    },
    /// List the history of the edit saved beside a raw, `FILE.apxmp`, newest first, as the
    /// app's History tab lists it: each step's number, tool, what changed and its time in
    /// UTC, its source where it is not yours, its note; a change of several tools and the
    /// default steps each under a line of their own; Original, 0; the end marked with >.
    /// Or make one move, a write of the file that the app takes in, only over the file as
    /// it was read, then list it. A move that would change nothing writes nothing. An edit
    /// a newer Apertrust wrote is refused and left as it is; one part of whose history
    /// cannot be read takes --discard alone.
    History(history::Args),
    /// Render raws through the engine's operations and save each, with darktable's sRGB
    /// profile, as a JPEG or a PNG as darktable writes them, with the format's options
    /// the user data folder's export settings give, as darktable-cli takes them from
    /// darktablerc: export.jpeg.quality and .subsample, by default 95 and auto, and
    /// export.png.bit_depth and .compression, by default 8 and 5; in the cm and inch size
    /// modes a JPEG's density is export.size.dpi. --conf export.… sets one for the run. At
    /// full resolution, or within --width and --height as darktable-cli sizes it: the size
    /// comes from these flags alone, as darktable-cli's, never from export.size, but with
    /// --preset, whose size settings apply, these flags winning over them.
    /// Where the files go is File on disk, as darktable-cli has it: -o is a pattern of
    /// darktable's variables, over export.disk.path, and export.disk.on_conflict decides
    /// what happens to a file already there (create unique filename, overwrite, overwrite
    /// if changed or skip). Each file is written beside its name and renamed into place.
    /// The photo is turned upright as its EXIF orientation says, unless its edit's
    /// Orientation says otherwise, and a size fits the photo as it is turned.
    Export {
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
        /// Where to write: a pattern of darktable's variables such as
        /// `$(FILE_FOLDER)/exported/$(FILE_NAME)`, export.disk.path where left out; a
        /// folder that exists is `FOLDER/$(FILE_NAME)`. An extension chooses the format, as
        /// darktable-cli's does, whatever export.format says (jpg or jpeg for JPEG, png
        /// for PNG), and is not part of the name; without one the format is export.format's.
        /// With several files and no variable, `_$(SEQUENCE)` is added.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Apply an Export preset over the export settings first, every setting it holds
        /// and the defaults for the rest, its size included, the other flags winning over
        /// it: a built-in by its id (for-sharing, full-size-jpeg), else the user data
        /// folder's preset of exactly this name, else a built-in by its English name. None
        /// is an error listing them.
        #[arg(long, value_name = "NAME")]
        preset: Option<String>,
        /// The largest width in pixels, as darktable-cli's --width; 0 for no limit, by
        /// default, or the preset's.
        #[arg(long)]
        width: Option<u32>,
        /// The largest height in pixels, as darktable-cli's --height; 0 for no limit, by
        /// default, or the preset's.
        #[arg(long)]
        height: Option<u32>,
        /// High quality resampling, as darktable-cli's --hq (0, 1, false or true): every
        /// operation before output colour at full resolution and the resample just
        /// before it; otherwise the resample after demosaic. True by default, as in
        /// darktable-cli, or the preset's.
        #[arg(long, value_name = "BOOL", value_parser = parse_bool)]
        hq: Option<bool>,
        /// Allow upscaling, as darktable-cli's --upscale (0, 1, false or true): a size
        /// larger than the image grows it, up to 100 times; a side left at 0 takes the
        /// photo's own, as darktable-cli has it, so a single limit never upscales, without
        /// --preset. False by default, or the preset's.
        #[arg(long, value_name = "BOOL", value_parser = parse_bool)]
        upscale: Option<bool>,
        #[command(flatten)]
        flags: SetFlags,
        /// Leave an operation out; repeat for more.
        #[arg(long = "skip", value_name = "OPERATION")]
        skips: Vec<String>,
        /// Use the adapter of exactly this name, else the first whose name contains it,
        /// ignoring case, or cpu for the software adapter (WARP, lavapipe); one that
        /// names none is an error. Before the settings' engine.adapter; empty for wgpu's
        /// choice.
        #[arg(long)]
        adapter: Option<String>,
        /// The graphics API: auto (wgpu's primary ones, Metal on macOS), dx12 or vulkan;
        /// one this build lacks, or that finds no adapter, is an error. Before --conf and
        /// the settings' engine.backend, after WGPU_BACKEND.
        #[arg(long, value_name = "NAME", value_parser = backend_named)]
        backend: Option<gpu::Backend>,
        /// Render each photo this many times directly, outside the export job, and log
        /// each render's time under `-d perf`: at 1 tiled as it needs, as the job does, as
        /// the timing workflow exports; above 1 whole, with each operation's median GPU
        /// time and the median render, the first, on a cold GPU, counted too.
        #[arg(long)]
        runs: Option<u32>,
        /// Render in tiles of this many pixels across and down. Without it the export
        /// tiles only when the whole image would take more GPU memory than the engine's
        /// budget or a buffer larger than the adapter can bind.
        #[arg(long, value_name = "PIXELS")]
        tile: Option<u32>,
    },
}

/// What `preview --scopes` counts besides the totals.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum ScopesGraph {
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

/// What the banner and `--version` list this binary as built with.
fn build(program: &apertrust_base::log::Program) -> Vec<apertrust_base::log::Item> {
    vec![
        apertrust_base::log::wgpu(program, gpu::backends()),
        apertrust_base::log::rawler(program),
        apertrust_base::log::kernels(program),
        apertrust_base::log::onnx_runtime(),
    ]
}

#[expect(
    clippy::too_many_lines,
    reason = "the CLI's start and dispatch; shorter once #886 gives each command its module"
)]
fn main() -> Result<()> {
    if apertrust_base::log::version_asked() {
        let program = apertrust_base::program!();
        apertrust_base::log::print_version(program, &build(&program));
        return Ok(());
    }
    // The matches as well as the flags, for where each of `edit`'s came on the command line.
    let matches = Cli::command().get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    let _logging = apertrust_base::log::init(&cli.debug)?;
    apertrust_base::log::starting(apertrust_base::program!(), build);
    // `--conf`'s values for this run, checked against the engine's and the export settings
    // before anything is read, by every command: one the CLI cannot take stops it, as a
    // usage error, with clap's and the app's exit status, 2 (decision 43).
    let overrides = match Overrides::read(&cli.conf, &registries()) {
        Ok(overrides) => overrides,
        Err(error) => {
            eprintln!("apertrust-cli: {error}");
            std::process::exit(2);
        }
    };
    // The user data folder, before anything is read, for reading alone: nothing is created
    // or probed in it, and one given that is missing or cannot be read stops the start,
    // never falling back to the platform's (decision 43). Its error once, cause and all.
    let given = cli.user_data_dir.clone().map(|folder| Given {
        flag: flag_named(&folders::FLAGS, std::env::args_os()),
        folder,
    });
    let cache = cli.cache_dir.clone().map(|folder| Given {
        flag: flag_named(&folders::CACHE_FLAGS, std::env::args_os()),
        folder,
    });
    let folders = Folders::find_to_read(given, cache, apertrust_base::program!().dev)
        .map_err(|e| anyhow!("{e}"))?;
    // The settings, read only by the commands that run the engine and by `cache`,
    // `--conf`'s over the file's.
    let store = || settings(folders.as_ref()).with_overrides(&overrides);
    // The engine's, under the command's own flags, as its options; the developer's switch,
    // never a setting, lowers the binding after them.
    let engine = |store: &Store, adapter, backend| {
        let mut options = engine::Options::read(store, &Flags { adapter, backend });
        options.gpu.max_storage_binding = cli.max_binding.map(|mib| mib << 20);
        options
    };
    match cli.command {
        Command::Gpu { adapter, backend } => {
            pollster::block_on(info::show_gpu(engine(&store(), adapter, backend)))
        }
        Command::Info { file } => info::show_info(&file),
        Command::Library { command } => library::run(command),
        Command::Import(args) => import::run(args, &store(), places()),
        Command::Cache { command } => cache::run(command, folders.as_ref(), &store()),
        Command::Edit {
            file,
            flags,
            note,
            resets,
            param_resets,
            enables,
            disables,
            clear,
        } => edit(
            &file,
            EditArgs {
                flags: &flags,
                note: note.as_deref(),
                resets: &resets,
                param_resets: &param_resets,
                enables: &enables,
                disables: &disables,
                clear,
                order: (matches.subcommand_matches("edit"))
                    .map(FlagOrder::of)
                    .unwrap_or_default(),
            },
            OPERATIONS,
            TOOLS,
        ),
        Command::History(history::Args { file, moves }) => {
            history::run(&file, moves.chosen(), OPERATIONS, TOOLS)
        }
        Command::Preview {
            file,
            width,
            height,
            changes,
            beside_export: Some(rounds),
            interval,
            adapter,
            backend,
            ..
        } => {
            let store = store();
            beside::run(
                &file,
                beside::Options {
                    bounds: (width, height),
                    changes,
                    interval: Duration::from_secs_f64(interval / 1e3),
                    rounds,
                    format: format_with_options(&store, FileFormat::Jpeg),
                },
                engine(&store, adapter, backend),
            )
        }
        Command::Preview {
            file,
            width,
            height,
            exposure,
            changes,
            png,
            zoom: Some(factor),
            at,
            pans,
            pinch,
            adapter,
            backend,
            ..
        } => zoom::run(
            &file,
            zoom::Options {
                bounds: (width, height),
                factor,
                centre: at.unwrap_or([0.5, 0.5]),
                exposure,
                pans,
                pinch,
                changes,
                png,
            },
            engine(&store(), adapter, backend),
        ),
        Command::Preview {
            file,
            width,
            height,
            exposure,
            changes,
            png,
            join,
            scopes,
            adapter,
            backend,
            ..
        } => pollster::block_on(preview(
            &file,
            PreviewOptions {
                pipe: Pipe::Viewport { width, height },
                exposure,
                changes,
                join,
                scopes,
            },
            png.as_deref(),
            engine(&store(), adapter, backend),
        )),
        Command::Export {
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
        } => {
            let mut store = store();
            if let Some(name) = &preset {
                let presets = folders.as_ref().map(|folders| folders.presets("export"));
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
            )
        }
    }
}

/// The settings the CLI reads: the engine's, which it hands the engine as options, the
/// export settings, whose format options `export` takes, and Import's, which `import` takes
/// (decisions 43, 56 and 85).
fn registries() -> Vec<&'static dyn Declared> {
    let export = export_settings::registry::ALL.iter();
    let import = apertrust_library::settings::registry::ALL.iter();
    engine::registry::ALL
        .iter()
        .chain(export)
        .chain(import)
        .copied()
        .collect()
}

/// The store of the engine's and the export settings in `folders`' user data folder,
/// read-only, so the CLI never writes settings; the defaults where there is no folder.
fn settings(folders: Option<&Folders>) -> Store {
    match folders {
        Some(folders) => {
            let storage = FileStorage::new(folders.settings());
            Store::read_only(&storage, &registries())
        }
        None => Store::nowhere(&registries()),
    }
}

/// The flag that named a folder, for the log and errors: the last of `flags`
/// (`folders::FLAGS` or `folders::CACHE_FLAGS`) in `args`, alone or as `FLAG=DIR`, since
/// clap keeps no alias's name; the first of them where none is there.
fn flag_named(flags: &[&'static str], args: impl IntoIterator<Item = OsString>) -> &'static str {
    let mut named = flags[0];
    for arg in args {
        if arg == "--" {
            break;
        }
        let bytes = arg.as_encoded_bytes();
        let flag = flags.iter().copied().find(|flag| {
            let rest = bytes.strip_prefix(flag.as_bytes());
            rest.is_some_and(|rest| rest.first().is_none_or(|&b| b == b'='))
        });
        if let Some(flag) = flag {
            named = flag;
        }
    }
    named
}

/// `--reset TOOL.CONTROL`, on the photo `image`, bringing back inside its range a
/// number the reset's move of a range leaves outside (decision 30).
fn reset_control(
    edit: &mut Edit,
    tools: &[&dyn ProcessingTool],
    reset: &str,
    image: &ImageContext,
) -> Result<()> {
    let (id, name) = reset.split_once('.').context("expected TOOL.CONTROL")?;
    let before = edit.clone();
    edit.reset_control(edit::tool(tools, id)?, name)?;
    edit.clamp(&before, tools, image)?;
    Ok(())
}

/// `--reset-param OPERATION.PARAMETER`.
fn reset_param(
    edit: &mut Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    reset: &str,
) -> Result<()> {
    let (id, name) = reset
        .split_once('.')
        .context("expected OPERATION.PARAMETER")?;
    edit.reset_param(operations, tools, id, name)?;
    Ok(())
}

/// The edit as lines to show: each tool it touches, then each operation it sets a
/// parameter of. A switched tool on with no control to show reads `<tool>: on`
/// (decision 32); a tool turned off reads `<tool>: off`, the values it keeps after it, and
/// one on by default turned off at its defaults `<tool>: off` alone (decision 115).
fn describe(
    edit: &Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Vec<String> {
    let mut lines = Vec::new();
    for tool in tools {
        let definition = tool.definition();
        let Some(values) = edit.tool(definition.tool.id) else {
            continue;
        };
        let controls: Vec<String> = definition
            .controls
            .iter()
            .filter_map(|control| {
                let mark = match values.mark(control.id) {
                    Some(Mark::Kept) => " (kept)",
                    Some(Mark::Auto) => " (Auto)",
                    None => "",
                };
                let value = match values.get(control.id) {
                    Some(value) => control.text(value),
                    None if !mark.is_empty() => "at its default".to_owned(),
                    None => return None,
                };
                Some(format!("{} {value}{mark}", control.id))
            })
            .collect();
        let shown = match (values.is_on(definition), controls.is_empty()) {
            (true, false) => Some(controls.join(", ")),
            (false, false) => Some(format!("off, {}", controls.join(", "))),
            (true, true) => definition.switched.then(|| "on".to_owned()),
            (false, true) => (!definition.switched).then(|| "off".to_owned()),
        };
        if let Some(shown) = shown {
            lines.push(format!("{}: {shown}", definition.tool.id));
        }
    }
    for operation in operations {
        let manifest = operation.manifest();
        let Some(params) = edit.params(manifest.id) else {
            continue;
        };
        let schema = operation.schema();
        let settings: Vec<String> = params
            .iter()
            .map(|(name, value)| {
                let text = schema
                    .param(name)
                    .map_or_else(|| value.to_string(), |p| p.text(value));
                format!("{name} {text}")
            })
            .collect();
        if !settings.is_empty() {
            lines.push(format!("{}: {}", manifest.id, settings.join(", ")));
        }
    }
    lines
}

/// What `edit` asks of the edit saved beside the photo.
struct EditArgs<'a> {
    flags: &'a SetFlags,
    /// The change's note, `--note`'s words.
    note: Option<&'a str>,
    resets: &'a [String],
    param_resets: &'a [String],
    /// The tools `--enable` turns on and `--disable` turns off.
    enables: &'a [String],
    disables: &'a [String],
    clear: bool,
    /// Where each flag came on the command line, which orders the change's steps.
    order: FlagOrder,
}

impl EditArgs<'_> {
    /// Each tool `--enable` or `--disable` names, with whether it turns it on, in the order
    /// they came on the command line, else `--enable`'s first.
    fn toggles(&self) -> Vec<(&str, bool)> {
        let mut placed: Vec<(usize, &str, bool)> = Vec::new();
        for (at, named, on) in [
            (&self.order.enables, self.enables, true),
            (&self.order.disables, self.disables, false),
        ] {
            for (index, tool) in named.iter().enumerate() {
                let at = at
                    .get(index)
                    .copied()
                    .unwrap_or(usize::MAX / 2 + placed.len());
                placed.push((at, tool, on));
            }
        }
        placed.sort_by_key(|(at, ..)| *at);
        placed.into_iter().map(|(_, tool, on)| (tool, on)).collect()
    }
}

/// Where each of `edit`'s flags came on the command line, clap's index of each value, which
/// orders the change's steps; empty where it is not known, as in a test, and then the flags
/// are taken kind by kind: resets, parameter resets, sets, parameters, then `--enable` and
/// `--disable`.
#[derive(Debug, Default)]
struct FlagOrder {
    resets: Vec<usize>,
    param_resets: Vec<usize>,
    sets: Vec<usize>,
    params: Vec<usize>,
    enables: Vec<usize>,
    disables: Vec<usize>,
}

impl FlagOrder {
    /// The order of `edit`'s flags in its subcommand's `matches`.
    fn of(matches: &clap::ArgMatches) -> Self {
        let at = |id: &str| {
            (matches.indices_of(id))
                .map(Iterator::collect)
                .unwrap_or_default()
        };
        FlagOrder {
            resets: at("resets"),
            param_resets: at("param_resets"),
            sets: at("sets"),
            params: at("params"),
            enables: at("enables"),
            disables: at("disables"),
        }
    }
}

/// Changes the edit saved beside `photo`, then shows it. The change is a step of each tool
/// and operation it writes, in the order of the flags, `--clear` first, sharing a batch
/// where there are several, source You, added to the log after its end, as the session's
/// change is (`docs/history.md`, The CLI), with `--note`'s words as its note; a photo with
/// no history is given its default steps first, as the app's first change gives them. The
/// file is written as version 2. An edit open for viewing only, a newer Apertrust's or one part of
/// whose history cannot be read, is refused whatever the flags, `--clear` included, and
/// left as it is (decisions 43 and 48).
fn edit(
    photo: &Path,
    args: EditArgs,
    operations: &[&'static dyn Operation],
    tools: &[&'static dyn ProcessingTool],
) -> Result<()> {
    if !photo.is_file() {
        bail!("no file {}", photo.display());
    }
    let path = sidecar::path_for(photo);
    // Another program's write between the read and the write, as the app's, is read again
    // and the change made on it, once; a second is refused.
    let edit = match edit_once(photo, &args, operations, tools)? {
        Some(edit) => edit,
        None => {
            tracing::debug!(target: "pipe", "{} changed while it was edited: read again", path.display());
            edit_once(photo, &args, operations, tools)?.with_context(|| {
                format!(
                    "{} changed while it was edited, twice: not written; run edit again",
                    path.display()
                )
            })?
        }
    };
    let lines = describe(&edit, operations, tools);
    if lines.is_empty() {
        println!("No settings: every tool and operation keeps its defaults for the image.");
    }
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// One try of [`edit`](fn@edit): the edit the change leaves, or `None` where the file
/// changed between its read and the write, which writes nothing.
fn edit_once(
    photo: &Path,
    args: &EditArgs,
    operations: &[&'static dyn Operation],
    tools: &[&'static dyn ProcessingTool],
) -> Result<Option<Edit>> {
    let path = sidecar::path_for(photo);
    let read_stamp = stamp(&path)?;
    let saved = saved(photo, operations, tools)?;
    if let Some(view_only) = saved.as_ref().and_then(sidecar::Loaded::view_only) {
        return Err(view_only).with_context(|| format!("not changing {}", path.display()));
    }
    let (file, mut log, mut clocks) = match saved {
        Some(loaded) => {
            let clocks = loaded.clocks().to_vec();
            (loaded.file, loaded.log, clocks)
        }
        None => (sidecar::Edits::new(""), Log::default(), Vec::new()),
    };
    let before = log.fold();
    let mut edit = if args.clear {
        Edit::default()
    } else {
        before.clone()
    };
    let sets = read_sets(&args.flags.sets, tools)?;
    // Only a choice reads the photo, for the options it lists (decision 30), so the raw
    // is decoded only for a --set that names one; any other is set on an empty image, as
    // no range reads the photo (decision 30).
    let image = if sets.iter().any(ControlSet::is_choice) {
        let raw = apertrust_raw::decode_file(photo)
            .with_context(|| format!("decoding {} for its options", photo.display()))?;
        raw::image_context(&raw)
    } else {
        ImageContext::full(0, 0)
    };
    clamp_read(&mut edit, tools, &image);
    for reset in args.resets.iter() {
        reset_control(&mut edit, tools, reset, &image)
            .with_context(|| format!("--reset {reset}"))?;
    }
    for reset in args.param_resets.iter() {
        reset_param(&mut edit, operations, tools, reset)
            .with_context(|| format!("--reset-param {reset}"))?;
    }
    set_controls(&mut edit, &sets, &image)?;
    set_params(&mut edit, &args.flags.params, operations, tools)?;
    for (id, on) in args.toggles() {
        let flag = if on { "--enable" } else { "--disable" };
        enable(&mut edit, tools, id, on).with_context(|| format!("{flag} {id}"))?;
    }
    let asked = args.clear
        || !args.flags.is_empty()
        || !args.resets.is_empty()
        || !args.param_resets.is_empty()
        || !args.enables.is_empty()
        || !args.disables.is_empty();
    let wrote = wrote(args, &sets);
    let mut changes = match asked {
        true => Change::between(&before, &edit, &wrote),
        false => Vec::new(),
    };
    // A tool the saved end leaves not applied that the change applies, though no value of
    // it moves, as `--enable` or `--clear` there, is a step of it as the session's
    // (decision 78): in Reset's step for `--clear`, else at its flag's place.
    let moved: Vec<&str> = (changes.iter().flat_map(Change::entries))
        .filter_map(|entry| match entry {
            Entry::Tool { tool, .. } => Some(tool.as_str()),
            Entry::Operation { .. } => None,
        })
        .collect();
    let applied: Vec<Entry> = (log.unapplied(log.end()).into_iter())
        .filter(|tool| !edit.unapplied(tool) && !moved.contains(&tool.as_str()))
        .map(|tool| Entry::Tool {
            tool,
            values: ToolValues::new(),
        })
        .collect();
    if !applied.is_empty() {
        match changes.iter_mut().find(|c| matches!(c, Change::Reset(_))) {
            Some(Change::Reset(entries)) => entries.extend(applied),
            _ if args.clear => changes.insert(0, Change::Reset(applied)),
            _ => {
                for entry in applied {
                    let change = Change::Entry(entry);
                    let at = written_at(&wrote, &change);
                    let place = (changes.iter())
                        .position(|other| written_at(&wrote, other) > at)
                        .unwrap_or(changes.len());
                    changes.insert(place, change);
                }
            }
        }
    }
    if changes.is_empty() {
        if args.note.is_some() {
            println!("Nothing changed: the note was not used");
        }
        return Ok(Some(edit));
    }
    let machine = MachineId::current();
    let read = (log.steps().iter().map(|step| &step.clock)).chain(&clocks);
    let mut last = latest(read, machine);
    // A photo with no history is given its default steps first, as the app's first change
    // gives them (decision 78), so Original leaves out the tools its workflow applies.
    if log.steps().is_empty() {
        let made = Clock::now(last.as_ref(), machine);
        log.add_defaults(&default_tools(tools, operations), made);
        advance(&mut clocks, made);
        last = Some(made);
    }
    let clock = Clock::now(last.as_ref(), machine);
    let note = args.note.map(|words| Note::Text(words.to_owned()));
    log.add_change(changes, StepSource::You, note, None, clock);
    advance(&mut clocks, clock);
    let written = write_history(
        photo,
        read_stamp,
        file,
        (&log, &clocks),
        (operations, tools),
    )?;
    if !written {
        return Ok(None);
    }
    println!("Wrote {}", path.display());
    // The log's fold, which the file holds: a step after the end of a tool on by default
    // that the change kept, moved below it, applies too (decision 78).
    Ok(Some(log.fold()))
}

/// Where in `wrote` the first of `change`'s tools and operations was written, a Reset at
/// `--clear`'s place; past the end for one none wrote.
fn written_at(wrote: &[Wrote], change: &Change) -> usize {
    let at = |entry: &Entry| {
        wrote.iter().position(|wrote| match (wrote, entry) {
            (Wrote::Tool(written), Entry::Tool { tool, .. }) => written == tool,
            (Wrote::Operation(written), Entry::Operation { operation, .. }) => written == operation,
            _ => false,
        })
    };
    match change {
        Change::Reset(_) => wrote.iter().position(|wrote| *wrote == Wrote::All),
        Change::Entry(entry) => at(entry),
        Change::None => None,
    }
    .unwrap_or(usize::MAX)
}

/// `--enable TOOL` or `--disable TOOL`: the tool on or off, its values kept, as the
/// session's `Enable` (decision 115); a tool already so is left as it is, and an unknown
/// or an always-on one refused.
fn enable(edit: &mut Edit, tools: &[&dyn ProcessingTool], id: &str, on: bool) -> Result<()> {
    edit.enable(edit::tool(tools, id)?, on)?;
    Ok(())
}

/// What `edit`'s flags write, which orders its steps: `--clear`, every tool and operation,
/// first, as the change starts from no settings, then each reset, `--set`, `--param`,
/// `--enable` and `--disable` in the order it came on the command line ([`FlagOrder`]).
fn wrote(args: &EditArgs, sets: &[ControlSet]) -> Vec<Wrote> {
    let id = |flag: &str| flag.split('.').next().unwrap_or_default().to_owned();
    // Each flag at its place on the command line, else after every flag of the kinds
    // before its own.
    let mut placed: Vec<(usize, Wrote)> = Vec::new();
    let mut place = |at: &[usize], wrote: Vec<Wrote>| {
        let after = placed.len();
        for (index, wrote) in wrote.into_iter().enumerate() {
            let at = at
                .get(index)
                .copied()
                .unwrap_or(usize::MAX / 2 + after + index);
            placed.push((at, wrote));
        }
    };
    let order = &args.order;
    place(
        &order.resets,
        (args.resets.iter()).map(|r| Wrote::Tool(id(r))).collect(),
    );
    place(
        &order.param_resets,
        (args.param_resets.iter())
            .map(|r| Wrote::Operation(id(r)))
            .collect(),
    );
    let tools = sets
        .iter()
        .map(|set| Wrote::Tool(set.tool.definition().tool.id.to_owned()));
    place(&order.sets, tools.collect());
    place(
        &order.params,
        (args.flags.params.iter())
            .map(|p| Wrote::Operation(id(p)))
            .collect(),
    );
    place(
        &order.enables,
        (args.enables.iter())
            .map(|t| Wrote::Tool(t.clone()))
            .collect(),
    );
    place(
        &order.disables,
        (args.disables.iter())
            .map(|t| Wrote::Tool(t.clone()))
            .collect(),
    );
    // Stable, so flags of unknown place keep the kinds' order.
    placed.sort_by_key(|(at, _)| *at);
    let clear = args.clear.then_some(Wrote::All);
    clear
        .into_iter()
        .chain(placed.into_iter().map(|(_, wrote)| wrote))
        .collect()
}

/// The person's folders and name on this machine, for darktable's variables, which the
/// engine reads from no platform folder itself (decision 43).
fn places() -> Places {
    let dirs = directories::UserDirs::new();
    let folder = |pick: fn(&directories::UserDirs) -> Option<&Path>| {
        dirs.as_ref().and_then(pick).map(Path::to_owned)
    };
    Places {
        home: folder(|dirs| Some(dirs.home_dir())),
        pictures: folder(directories::UserDirs::picture_dir),
        desktop: folder(directories::UserDirs::desktop_dir),
        user_name: ["USER", "USERNAME", "LOGNAME"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default(),
        // The CLI has no folder open: Import's Folder at it is the default folder.
        open_folder: None,
    }
}

/// `--backend`'s value: one of `engine.backend`'s options, by its id as written.
fn backend_named(value: &str) -> Result<gpu::Backend, String> {
    use apertrust_base::settings::Choice as _;
    gpu::Backend::from_id(value).ok_or_else(|| {
        let ids: Vec<&str> = gpu::Backend::OPTIONS.iter().map(|(_, id)| *id).collect();
        format!("{value} is none of {}", ids.join(", "))
    })
}

/// `--interval`: milliseconds above 0, a finite number.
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

/// darktable-cli's boolean options' values, `--hq` and `--upscale`: 0, 1, false or true,
/// whatever their case.
fn parse_bool(value: &str) -> Result<bool, String> {
    match value.to_ascii_uppercase().as_str() {
        "0" | "FALSE" => Ok(false),
        "1" | "TRUE" => Ok(true),
        _ => Err(format!("{value} is none of 0, 1, false and true")),
    }
}

/// Writes an image output colour has encoded for darktable's sRGB in `format` to `path`
/// as it is, for `preview --png`.
fn write_file(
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

struct PreviewOptions {
    pipe: Pipe,
    exposure: Option<f32>,
    changes: u32,
    /// An optional operation to time joining the plan.
    join: Option<String>,
    /// The scopes to count while timing the changes again.
    scopes: Option<ScopesGraph>,
}

/// The built-in operations an unedited photo does not run, which `preview --join` adds
/// as their tools do (decision 28).
fn optional() -> impl Iterator<Item = &'static dyn Operation> {
    OPERATIONS
        .iter()
        .copied()
        .filter(|operation| !operation.manifest().default_enabled)
}

async fn preview(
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
    let input =
        raw::upload(&gpu, &raw).context("the raw stage takes only 16-bit mosaics so far")??;
    let sensor = input.desc();

    // Each change sets the Exposure tool's Exposure, as the app's slider does.
    let (mut edit, newer) = saved_edit(path, OPERATIONS, TOOLS)?;
    if !newer {
        clamp_read(&mut edit, TOOLS, &image);
    }
    let tool = edit::tool(TOOLS, EXPOSURE.0)?;
    let base_ev = match options.exposure {
        Some(ev) => ev,
        None => edit
            .tool(EXPOSURE.0)
            .and_then(|values| values.number(EXPOSURE.1))
            .unwrap_or_else(|| tool.defaults(&image).number(EXPOSURE.1)),
    };
    // Each change moves a hundredth of a stop, back from +4 rather than past it.
    let step = if base_ev + 0.01 > 4.0 { -0.01 } else { 0.01 };
    let limits = Limits {
        budget: engine.budget,
        ..Limits::of(&gpu)
    };
    // Exposure set, a change of it, which applies it where a saved end leaves it not
    // applied (decision 78).
    edit.apply(EXPOSURE.0);
    // The raw's histogram where the edit reads it, as the session counts it (decision 87).
    let read = instances(&edit, &image, &[])?;
    raw_histogram::fill(&gpu, &read, &mut image, &input).await?;
    let image = image;
    let mut plan_at = |ev: f32| -> Result<pipeline::Plan> {
        edit.set_control(tool, EXPOSURE.1, ControlValue::Number(ev), &image)
            .context("preview --exposure")?;
        let instances = instances(&edit, &image, &[])?;
        Ok(pipeline::plan(
            &instances,
            &image,
            sensor,
            options.pipe,
            &limits,
        )?)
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
        edit.set_control(tool, EXPOSURE.1, ControlValue::Number(base_ev), &image)
            .context("preview --exposure")?;
        let unjoined = instances(&edit, &image, &[])?;
        if unjoined.iter().any(|i| i.operation.manifest().id == id) {
            bail!("--join {id}: the photo's saved edit runs it already");
        }
        // At its schema's defaults, as its tool's first step adds it.
        let mut with = unjoined.clone();
        with.push(Instance {
            operation,
            params: ParamValues::new(),
        });
        let plan = |instances: &[Instance]| {
            pipeline::plan(instances, &image, sensor, options.pipe, &limits)
        };
        let (base, joined) = (plan(&unjoined)?, plan(&with)?);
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
        "The last frame, {}×{}: {} pixels counted, {:.2}% with a channel at or below 0, {:.2}% with one at or above 1",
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
fn rebuild(rebuilt_ms: f64, compiled: usize, timings: &Timings) -> String {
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
fn gpu_times(timings: &Timings) -> String {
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

#[cfg(test)]
mod tests;
