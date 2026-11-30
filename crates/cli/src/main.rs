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
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use apertrust_base::folders::{self, Folders, Given};
use apertrust_base::settings::{Declared, FileStorage, Overrides, Setting, Store, Stored};
use apertrust_engine::compute::{GpuImage, Timings};
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::export::{Tiling, export_at};
use apertrust_engine::export_job;
use apertrust_engine::gpu::{self, GpuContext};
use apertrust_engine::history::{
    Change, Clock, Entry, Log, MachineId, Note, StepSource, Wrote, advance, default_tools, latest,
};
use apertrust_engine::jobs::JobEvent;
use apertrust_engine::names::{self, Shot};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe, Pipeline};
use apertrust_engine::raw_histogram;
use apertrust_engine::scopes::{Graphs, Meter, Reading};
use apertrust_engine::session::{
    self, ExportSettings, ExportStatus, PhotoResult, Session, SessionError,
};
use apertrust_engine::settings::{self as engine, Flags, Source};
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
use apertrust_export::{Format, Places, png, variables};
use apertrust_library::presets;
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ParamValues};
use apertrust_raw::{CfaColor, Pixels, Rect};
use apertrust_tools::{Control, ControlKind, ControlValue, Mark, ProcessingTool, ToolValues};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

mod beside;
mod cache;
mod history;
mod import;
mod library;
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

/// Values set on top of the saved edit, as a client of the session sets them: tool
/// controls, and parameters no tool owns yet (decision 28).
#[derive(Debug, Default, clap::Args)]
struct SetFlags {
    /// Set a tool's control, such as `colorbalancergb.contrast=20`, which keeps it;
    /// repeat for more.
    #[arg(long = "set", value_name = "TOOL.CONTROL=VALUE")]
    sets: Vec<String>,
    /// Set a parameter no tool owns yet, of an operation an unedited photo runs; any
    /// other is refused, since tools set it. Repeat for more.
    #[arg(long = "param", value_name = "OPERATION.PARAMETER=VALUE")]
    params: Vec<String>,
}

impl SetFlags {
    fn is_empty(&self) -> bool {
        self.sets.is_empty() && self.params.is_empty()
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
            pollster::block_on(show_gpu(engine(&store(), adapter, backend)))
        }
        Command::Info { file } => show_info(&file),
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

/// The edit saved beside the photo (`sidecar`), read as far as this build can (a newer
/// Apertrust's too, decision 43), or none.
fn saved(
    photo: &Path,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Result<Option<sidecar::Loaded>> {
    let path = sidecar::path_for(photo);
    if !path.exists() {
        return Ok(None);
    }
    let loaded = sidecar::read(&path, operations, tools, apertrust_tools::RETIRED)
        .with_context(|| format!("reading {}", path.display()))?;
    tracing::debug!(target: "pipe", "read {}", apertrust_base::log::file_name(&path));
    Ok(Some(loaded))
}

/// The edit `export` and `preview` render: what this build reads of the one saved beside
/// the photo, the warnings logged, or none; and whether a newer Apertrust wrote it, which
/// is rendered as it was (decision 43).
fn saved_edit(
    photo: &Path,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Result<(Edit, bool)> {
    Ok(saved(photo, operations, tools)?.map_or_else(
        || (Edit::default(), false),
        |loaded| {
            let newer = loaded.view_only().is_some();
            (loaded.edit, newer)
        },
    ))
}

/// One `--set TOOL.CONTROL=VALUE`, read: a value its control takes, which only the
/// photo's list of a choice's options may still refuse.
struct ControlSet<'m> {
    flag: &'m str,
    tool: &'m dyn ProcessingTool,
    control: &'static Control,
    value: ControlValue,
}

impl ControlSet<'_> {
    /// Whether it sets a choice, whose options depend on the photo (decision 30).
    fn is_choice(&self) -> bool {
        matches!(self.control.kind, ControlKind::Choice { .. })
    }
}

/// Reads each `--set`, refusing one that names no control or a value the control cannot
/// take, before any photo is decoded.
fn read_sets<'m>(
    sets: &'m [String],
    tools: &[&'m dyn ProcessingTool],
) -> Result<Vec<ControlSet<'m>>> {
    sets.iter()
        .map(|set| read_set(tools, set).with_context(|| format!("--set {set}")))
        .collect()
}

/// `TOOL.CONTROL=VALUE`.
fn read_set<'m>(tools: &[&'m dyn ProcessingTool], set: &'m str) -> Result<ControlSet<'m>> {
    let (target, text) = set.split_once('=').context("expected TOOL.CONTROL=VALUE")?;
    let (id, name) = target.split_once('.').context("expected TOOL.CONTROL")?;
    let tool = edit::tool(tools, id)?;
    let control = tool
        .definition()
        .control(name)
        .with_context(|| format!("{id} has no control {name}"))?;
    let value = control.parse(text)?;
    control.check(&value)?;
    Ok(ControlSet {
        flag: set,
        tool,
        control,
        value,
    })
}

/// Sets each control read on the photo `image`, bringing back inside its range a number
/// the change's move of a range leaves outside (decision 30).
fn set_controls(edit: &mut Edit, sets: &[ControlSet], image: &ImageContext) -> Result<()> {
    for set in sets {
        let before = edit.clone();
        edit.set_control(set.tool, set.control.id, set.value.clone(), image)
            .and_then(|()| edit.clamp(&before, &[set.tool], image))
            .with_context(|| format!("--set {}", set.flag))?;
        // A change of its tool, which applies it where a saved end leaves it not applied,
        // as its step would (decision 78).
        let id = set.tool.definition().tool.id;
        if edit.tool(id) != before.tool(id) {
            edit.apply(id);
        }
    }
    Ok(())
}

/// Brings a saved edit's numbers inside the ranges its tools' values give on `image`
/// (decision 30), each with a warning. Never for an edit a newer Apertrust wrote, which
/// is rendered as it was, as the session shows it (decision 43).
fn clamp_read(edit: &mut Edit, tools: &[&dyn ProcessingTool], image: &ImageContext) {
    for warning in edit.clamp_read(tools, image) {
        tracing::warn!(target: "pipe", "{warning}");
    }
}

/// Sets each `--param OPERATION.PARAMETER=VALUE`, which no photo changes.
fn set_params(
    edit: &mut Edit,
    params: &[String],
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Result<()> {
    for set in params {
        set_param(edit, operations, tools, set).with_context(|| format!("--param {set}"))?;
    }
    Ok(())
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

/// `OPERATION.PARAMETER=VALUE`.
fn set_param(
    edit: &mut Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    set: &str,
) -> Result<()> {
    let (target, text) = set
        .split_once('=')
        .context("expected OPERATION.PARAMETER=VALUE")?;
    let (id, name) = target
        .split_once('.')
        .context("expected OPERATION.PARAMETER")?;
    let (_, param) = edit::unowned(operations, tools, id, name)?;
    edit.set_param(operations, tools, id, name, param.parse(text)?)?;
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

/// The instances `edit` renders on `image` (`edit::instances`), less those left out.
fn instances(
    edit: &Edit,
    image: &ImageContext,
    skips: &[String],
) -> Result<Vec<Instance<'static>>> {
    for id in skips {
        if apertrust_operations::operation(id).is_none() {
            bail!("no operation {id}");
        }
    }
    // A tool whose binding fails is an error here: an export renders the edit as it
    // is, or not at all.
    let mut instances = edit::instances(edit, OPERATIONS, TOOLS, image).all()?;
    instances.retain(|instance| {
        !skips
            .iter()
            .any(|id| id == instance.operation.manifest().id)
    });
    Ok(instances)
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

/// A file's size, modified time and the BLAKE3 hash of its bytes, `None` where there is none:
/// what tells `edit` another program wrote it after it was read, one that kept the size and
/// set the time back among them ([`sidecar::FileStamp`]).
type Stamp = Option<sidecar::FileStamp>;

fn stamp(path: &Path) -> Result<Stamp> {
    // No file is a stamp of its own; one that is there but cannot be read stops `edit`,
    // which never writes over what it could not read.
    sidecar::FileStamp::read(path).with_context(|| format!("reading {}", path.display()))
}

/// Writes `bytes` to the file at `path` through the safe write where it still has the stamp
/// `read`, as it was read, and again just before the rename
/// ([`apertrust_base::fs::write_if`]): whether it wrote, `false` where another program
/// changed the file meanwhile, and an error, writing nothing, where a file is there that
/// cannot be read.
fn write_if_unchanged(path: &Path, read: Stamp, bytes: &[u8]) -> Result<bool> {
    if stamp(path)? != read {
        return Ok(false);
    }
    let still = || -> std::io::Result<bool> { Ok(sidecar::FileStamp::read(path)? == read) };
    let written = apertrust_base::fs::write_if(path, bytes, still)
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(written.is_some())
}

/// Writes `log`, with its copy's clock vector `clocks`, into `file`, the sidecar beside
/// `photo` as read, with the photo's name and fingerprint, as version 2, where the sidecar
/// still has the stamp `read`: whether it wrote, as [`write_if_unchanged`].
fn write_history(
    photo: &Path,
    read: Stamp,
    mut file: sidecar::Edits,
    (log, clocks): (&Log, &[Clock]),
    (operations, tools): (&[&dyn Operation], &[&dyn ProcessingTool]),
) -> Result<bool> {
    let path = sidecar::path_for(photo);
    file.photo = Some(apertrust_base::log::file_name(photo).into_owned());
    if let Ok(fingerprint) = sidecar::read_fingerprint(photo) {
        file.fingerprint = Some(fingerprint);
    }
    let build = apertrust_base::program!().version;
    let xml = sidecar::log_xml(&file, log, clocks, (operations, tools), build);
    write_if_unchanged(&path, read, xml.as_bytes())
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
/// (`Error::destination`).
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
) -> Result<()> {
    // The destination and the pattern are checked before any raw is decoded (D8).
    let (pattern, format) = destination(output, store)?;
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
    // Made once, for the first photo that is decoded, and kept for the others.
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
/// The CLI): `Export` sent, and each photo's result printed as the job reports it, until
/// the job ends. A single photo's failure is the command's error, as before the job.
fn export_in_session(
    files: &[PathBuf],
    settings: ExportSettings,
    places: Places,
    engine: engine::Options,
) -> Result<()> {
    let gpu = pollster::block_on(GpuContext::new(&engine.gpu))?;
    let (woken, wakes) = mpsc::channel();
    let session = Session::start(
        gpu,
        OPERATIONS,
        TOOLS,
        apertrust_base::program!().version,
        engine.view(),
        // The CLI writes no disk cache: none of its commands keeps anything there yet, and
        // it creates no folder (decision 43).
        None,
        move || {
            let _ = woken.send(());
        },
    );
    let command = session.send(session::Command::Export {
        photos: files.to_vec(),
        settings,
        places,
    });
    let mut job = None;
    let mut printed = Printed::new(files);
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

/// What `export` has printed of its job's photos.
struct Printed<'a> {
    files: &'a [PathBuf],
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
    fn new(files: &'a [PathBuf]) -> Self {
        Self {
            files,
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
fn export(path: &Path, number: u32, run: &Run<'_>, gpu: &mut Option<GpuContext>) -> Result<()> {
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
    let (mut edit, newer) = saved_edit(path, OPERATIONS, TOOLS)?;
    let sets = read_sets(&flags.sets, TOOLS)?;
    set_params(&mut edit, &flags.params, OPERATIONS, TOOLS)?;
    let start = Instant::now();
    let raw = apertrust_raw::decode_file(path)?;
    let image = raw::image_context(&raw);
    if !newer {
        clamp_read(&mut edit, TOOLS, &image);
    }
    set_controls(&mut edit, &sets, &image)?;
    if gpu.is_none() {
        *gpu = Some(pollster::block_on(GpuContext::new(&engine.gpu))?);
    }
    let gpu = gpu.as_ref().expect("made above");
    let instances = instances(&edit, &image, skips)?;
    let input =
        raw::upload(gpu, &raw).context("the raw stage takes only 16-bit mosaics so far")??;
    let limits = Limits {
        budget: engine.budget,
        ..Limits::of(gpu)
    };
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
                budget: engine.budget,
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
        return Ok(());
    }
    // The raw's histogram where an instance reads it, as an export counts it (decision 87).
    let mut image = image;
    pollster::block_on(raw_histogram::fill(gpu, &instances, &mut image, &input))?;
    let pipe = resample.map_or(Pipe::Export, Pipe::Resampled);
    let plan = pipeline::plan(&instances, &image, input.desc(), pipe, &limits)?;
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

/// darktable-cli's boolean options' values, `--hq` and `--upscale`: 0, 1, false or true,
/// whatever their case.
fn parse_bool(value: &str) -> Result<bool, String> {
    match value.to_ascii_uppercase().as_str() {
        "0" | "FALSE" => Ok(false),
        "1" | "TRUE" => Ok(true),
        _ => Err(format!("{value} is none of 0, 1, false and true")),
    }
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
fn format_with_options(store: &Store, chosen: FileFormat) -> Format {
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
/// - a folder that exists: `FOLDER/$(FILE_NAME)`, and the format export.format gives, where
///   darktable-cli's is JPEG;
/// - a name with an extension: the name without it, and the format the extension chooses
///   ([`format_of`]), whatever export.format says.
fn destination(output: Option<&Path>, store: &Store) -> Result<(String, Format)> {
    let from_settings = || {
        log_setting(store, &EXPORT_FORMAT, "");
        format_with_options(store, store.get(&EXPORT_FORMAT))
    };
    // A pattern reads `/` only: a `\` would escape.
    let text = |path: &Path| {
        let text = path.to_string_lossy();
        if cfg!(windows) {
            text.replace('\\', "/")
        } else {
            text.into_owned()
        }
    };
    let Some(output) = output else {
        log_setting(store, &EXPORT_DISK_PATH, "");
        return Ok((store.get(&EXPORT_DISK_PATH), from_settings()));
    };
    if output.is_dir() {
        let folder = text(output);
        let pattern = format!("{}/$(FILE_NAME)", folder.trim_end_matches('/'));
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
        apertrust_base::log::file_name(&path),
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

fn show_info(path: &Path) -> Result<()> {
    let start = Instant::now();
    let raw = apertrust_raw::decode_file(path)?;
    let decoded = start.elapsed();

    let camera = &raw.camera;
    if camera.alias == camera.model {
        println!("Camera: {} {}", camera.make, camera.model);
    } else {
        println!(
            "Camera: {} {}, an alias of the {}",
            camera.make, camera.alias, camera.model
        );
    }
    println!(
        "Size: {}×{}, {} value(s) per pixel, orientation {:?}",
        raw.width, raw.height, raw.components, raw.orientation
    );
    let rect = |r: Rect| format!("{}×{} at ({}, {})", r.width, r.height, r.x, r.y);
    println!(
        "Active area: {}; default crop: {}; {} masked area(s)",
        rect(raw.active_area),
        raw.default_crop.map_or("none".to_owned(), rect),
        raw.masked_areas.len()
    );
    match &raw.cfa {
        Some(cfa) => {
            let rows: Vec<String> = cfa
                .colors
                .chunks(cfa.width as usize)
                .map(|row| row.iter().map(|&c| cfa_letter(c)).collect())
                .collect();
            println!("Mosaic: {}×{}, {}", cfa.width, cfa.height, rows.join(" "));
        }
        None => println!("Mosaic: none"),
    }
    let black = &raw.black_level;
    println!(
        "Levels: black {}×{} {:?}, white {:?}",
        black.width, black.height, black.values, raw.white_levels
    );
    if let Some(masked) = raw.masked_black() {
        println!(
            "Black measured from the masked areas, as darktable measures it: {:?}",
            masked.values
        );
    }
    match &raw.white_balance {
        Some(wb) => println!("White balance as shot: {wb:?}"),
        None => println!("White balance as shot: none"),
    }
    match raw.iso {
        Some(iso) => println!("ISO: {iso}"),
        None => println!("ISO: none recorded"),
    }
    match raw.exposure_bias {
        Some(ev) => println!("Exposure bias: {ev:+.2} EV"),
        None => println!("Exposure bias: none recorded"),
    }
    if let Some(limit) = raw.linear_response_limit {
        println!("Linear response limit: {limit}");
    }
    for matrix in &raw.color_matrices {
        println!(
            "XYZ to camera ({:?}): {:?}",
            matrix.illuminant, matrix.xyz_to_camera
        );
    }
    let (min, max) = match &raw.pixels {
        Pixels::U16(values) => {
            let (min, max) = values
                .iter()
                .fold((u16::MAX, 0), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            (f64::from(min), f64::from(max))
        }
        Pixels::F32(values) => values.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &v| {
            (lo.min(f64::from(v)), hi.max(f64::from(v)))
        }),
    };
    println!("Values: {min} to {max}");
    println!("Read and decoded in {:.0} ms", decoded.as_secs_f64() * 1e3);
    Ok(())
}

fn cfa_letter(color: CfaColor) -> char {
    match color {
        CfaColor::Red => 'R',
        CfaColor::Green => 'G',
        CfaColor::Blue => 'B',
        CfaColor::Cyan => 'C',
        CfaColor::Magenta => 'M',
        CfaColor::Yellow => 'Y',
        CfaColor::White => 'W',
        CfaColor::FujiGreen => 'g',
        CfaColor::Unknown => '?',
    }
}

async fn show_gpu(engine: engine::Options) -> Result<()> {
    // A backend this build lacks lists nothing: said before anything is listed.
    gpu::check_backend(&engine.gpu)?;
    // What the instance asks for, of what this build has: wgpu's primary set names Metal
    // on every platform. wgpu says nothing of which of them loaded: one that did not lists
    // no adapter.
    let asked =
        gpu::instance_descriptor(&engine.gpu).backends & wgpu::Instance::enabled_backend_features();
    let variable = std::env::var(engine::BACKEND_VARIABLE).ok();
    println!(
        "{}",
        backends_line(
            asked,
            engine.gpu.backend,
            engine.sources[2],
            variable.as_deref()
        )
    );
    let adapters: Vec<wgpu::AdapterInfo> = gpu::adapters(&gpu::instance(&engine.gpu))
        .await
        .iter()
        .map(wgpu::Adapter::get_info)
        .collect();
    print!("{}", adapter_lines(&adapters, gpu::power_preference()));

    let gpu = GpuContext::new(&engine.gpu).await?;
    let info = gpu.adapter.get_info();
    let limits = gpu.device.limits();
    const MIB: u64 = 1 << 20;
    println!();
    println!(
        "Engine device: {} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );
    if !info.driver.is_empty() {
        println!("  Driver: {} {}", info.driver, info.driver_info);
    }
    println!("  Max buffer: {} MiB", limits.max_buffer_size / MIB);
    println!(
        "  Max storage buffer binding: {} MiB",
        limits.max_storage_buffer_binding_size / MIB
    );
    Ok(())
}

/// The graphics APIs' names, as the app's Settings names them.
fn api_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Dx12 => "Direct3D 12",
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Gl => "OpenGL",
        wgpu::Backend::BrowserWebGpu => "WebGPU",
        wgpu::Backend::Noop => "none",
    }
}

/// `gpu`'s line of the backends the engine's instance `asked` for, as this build has them,
/// and why: `engine.backend`'s `chosen` value and where it came from, `from`, or
/// `WGPU_BACKEND`'s text, `variable`, where it came first (decision 82).
fn backends_line(
    asked: wgpu::Backends,
    chosen: gpu::Backend,
    from: Source,
    variable: Option<&str>,
) -> String {
    let every = [
        wgpu::Backend::Dx12,
        wgpu::Backend::Vulkan,
        wgpu::Backend::Metal,
        wgpu::Backend::Gl,
        wgpu::Backend::BrowserWebGpu,
    ];
    let names: Vec<&str> = every
        .into_iter()
        .filter(|backend| asked.contains(wgpu::Backends::from(*backend)))
        .map(api_name)
        .collect();
    let names = names.join(", ");
    let why = match (from, variable) {
        (Source::Variable(name), Some(text)) => format!("from {name}={text}"),
        (from, _) => {
            let chosen = match chosen {
                gpu::Backend::Auto => "Automatic",
                gpu::Backend::Dx12 => "Direct3D 12",
                gpu::Backend::Vulkan => "Vulkan",
            };
            let source = match from {
                Source::Default => "the default".to_owned(),
                Source::File => "the settings file".to_owned(),
                other => other.to_string(),
            };
            format!("{chosen}, from {source}")
        }
    };
    format!("Backends asked for: {names} ({why})")
}

/// `gpu`'s list of `adapters`, in wgpu's order, each with its name, backend and kind, the
/// one Automatic opens for `preference` marked, and the software adapter marked as CPU,
/// which `--adapter cpu` opens; its own name kept, as this is a tool for finding out.
fn adapter_lines(adapters: &[wgpu::AdapterInfo], preference: wgpu::PowerPreference) -> String {
    let kinds: Vec<wgpu::DeviceType> = adapters.iter().map(|info| info.device_type).collect();
    let automatic = gpu::automatic(&kinds, preference);
    let mut text = String::from("Adapters:\n");
    for (at, info) in adapters.iter().enumerate() {
        let mut line = format!(
            "  {} ({:?}, {:?})",
            info.name, info.backend, info.device_type
        );
        if info.device_type == wgpu::DeviceType::Cpu {
            line.push_str("  CPU, --adapter cpu");
        }
        if automatic == Some(at) {
            line.push_str("  <- Automatic");
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use apertrust_engine::edit::EditError;
    use apertrust_export::jpeg;
    use apertrust_plugin::Value;
    use apertrust_tools::testing::Sample;

    use super::*;

    const WITH_SAMPLE: &[&dyn ProcessingTool] = &[&Sample];

    #[test]
    fn preview_output_never_truncates_an_existing_photo() {
        let directory = std::env::temp_dir().join(format!(
            "apertrust-cli-preview-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let photo = directory.join("photo.ARW");
        std::fs::write(&photo, b"original raw bytes").unwrap();
        let alias = directory.join("alias.png");
        std::fs::hard_link(&photo, &alias).unwrap();
        for path in [&photo, &alias] {
            assert!(
                write_file(
                    path,
                    &Format::Png(png::Options::default()),
                    &[[0.5; 4]],
                    1,
                    1
                )
                .is_err()
            );
            assert_eq!(std::fs::read(&photo).unwrap(), b"original raw bytes");
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn intervals_must_convert_to_nonzero_durations() {
        for value in ["1e-17", "1e300", "0", "-1", "NaN"] {
            assert!(interval_ms(value).is_err(), "{value}");
        }
        assert_eq!(interval_ms("0.001"), Ok(0.001));
    }

    /// `gpu` says which backends were asked for and why, then lists the adapters,
    /// Automatic's marked, and the software one as CPU, under its own name (decision 82).
    #[test]
    fn gpu_says_what_was_asked_for_and_marks_automatic_and_the_cpu() {
        let both = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
        let line = |chosen, from, variable| backends_line(both, chosen, from, variable);
        assert_eq!(
            line(gpu::Backend::Auto, Source::Default, None),
            "Backends asked for: Direct3D 12, Vulkan (Automatic, from the default)"
        );
        let dx12 = wgpu::Backends::DX12;
        assert_eq!(
            backends_line(dx12, gpu::Backend::Dx12, Source::File, None),
            "Backends asked for: Direct3D 12 (Direct3D 12, from the settings file)"
        );
        let vulkan = wgpu::Backends::VULKAN;
        for (from, said) in [
            (Source::Flag("--backend"), "--backend"),
            (Source::Conf, "--conf"),
        ] {
            assert_eq!(
                backends_line(vulkan, gpu::Backend::Vulkan, from, None),
                format!("Backends asked for: Vulkan (Vulkan, from {said})")
            );
        }
        let gl = wgpu::Backends::GL;
        let variable = Source::Variable("WGPU_BACKEND");
        assert_eq!(
            backends_line(gl, gpu::Backend::Dx12, variable, Some("gl")),
            "Backends asked for: OpenGL (from WGPU_BACKEND=gl)"
        );
        let info = |name: &str, backend, device_type| wgpu::AdapterInfo {
            name: name.to_owned(),
            ..wgpu::AdapterInfo::new(device_type, backend)
        };
        let adapters = [
            info(
                "AMD Radeon 780M Graphics",
                wgpu::Backend::Vulkan,
                wgpu::DeviceType::IntegratedGpu,
            ),
            info(
                "NVIDIA GeForce RTX 5060",
                wgpu::Backend::Vulkan,
                wgpu::DeviceType::DiscreteGpu,
            ),
            info(
                "Microsoft Basic Render Driver",
                wgpu::Backend::Dx12,
                wgpu::DeviceType::Cpu,
            ),
        ];
        let high = adapter_lines(&adapters, wgpu::PowerPreference::HighPerformance);
        assert_eq!(
            high,
            "Adapters:\n  AMD Radeon 780M Graphics (Vulkan, IntegratedGpu)\n  NVIDIA GeForce \
             RTX 5060 (Vulkan, DiscreteGpu)  <- Automatic\n  Microsoft Basic Render Driver \
             (Dx12, Cpu)  CPU, --adapter cpu\n"
        );
        let low = adapter_lines(&adapters, wgpu::PowerPreference::LowPower);
        assert!(
            low.lines()
                .nth(1)
                .is_some_and(|l| l.ends_with("<- Automatic")),
            "{low}"
        );
        assert_eq!(
            adapter_lines(&[], wgpu::PowerPreference::HighPerformance),
            "Adapters:\n"
        );
    }

    #[test]
    fn a_full_disk_stops_a_run_whether_the_rename_or_the_encoder_found_it() {
        let full = || std::io::Error::from(std::io::ErrorKind::StorageFull);
        let renamed = anyhow::Error::new(DiskError::Write {
            path: "a.jpg".into(),
            source: full(),
        });
        let encoded =
            anyhow::Error::new(apertrust_export::Error::Io(full())).context("cannot write a.jpg");
        assert!(destination_failed(&renamed));
        assert!(destination_failed(&encoded));
        // A photo's own error does not.
        let bad = anyhow::Error::new(apertrust_export::Error::Quality(1)).context("cannot write");
        assert!(!destination_failed(&bad));
        assert!(!destination_failed(&anyhow!("any other")));
    }

    fn flags(sets: &[&str], params: &[&str]) -> SetFlags {
        SetFlags {
            sets: sets.iter().map(|s| (*s).to_owned()).collect(),
            params: params.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    /// The edit error under the CLI's context, if that is what failed.
    fn refusal(result: Result<()>) -> String {
        format!("{:#}", result.unwrap_err())
    }

    /// Applies the flags as `edit` and `export` do, on `image`.
    fn apply_on(
        edit: &mut Edit,
        flags: &SetFlags,
        operations: &[&dyn Operation],
        tools: &[&dyn ProcessingTool],
        image: &ImageContext,
    ) -> Result<()> {
        let sets = read_sets(&flags.sets, tools)?;
        set_controls(edit, &sets, image)?;
        set_params(edit, &flags.params, operations, tools)
    }

    /// Applies the flags on Sample's photo, `testing::image`, which records no exposure
    /// bias.
    fn apply(
        edit: &mut Edit,
        flags: &SetFlags,
        operations: &[&dyn Operation],
        tools: &[&dyn ProcessingTool],
    ) -> Result<()> {
        let image = apertrust_tools::testing::image();
        apply_on(edit, flags, operations, tools, &image)
    }

    /// An override of a saved edit whose end lies before its default steps, as `--set`, is a
    /// change: it applies the tools the end leaves not applied, as the
    /// session's first change there does (decision 78), so `export --set` renders what
    /// `edit --set` then `export` would.
    #[test]
    fn an_override_applies_the_tools_a_saved_end_leaves_out() {
        use apertrust_engine::history::{Clock, Log, MachineId};

        let image = apertrust_tools::testing::image();
        let planned = |edit: &Edit| {
            let bound = edit::instances(edit, OPERATIONS, TOOLS, &image);
            (bound.instances.iter()).any(|i| i.operation.manifest().id == "exposure")
        };
        let at_original = || {
            let mut log = Log::default();
            log.add_defaults(&["exposure"], Clock::at(1, None, MachineId::UNKNOWN));
            log.set_end(0);
            log.fold()
        };
        let mut edit = at_original();
        assert!(!planned(&edit));
        let set = flags(&["exposure.exposure=1"], &[]);
        apply_on(&mut edit, &set, OPERATIONS, TOOLS, &image).unwrap();
        assert!(planned(&edit));
    }

    /// `--set` refuses a choice's option the photo does not list, after reading every
    /// flag, and takes it on a photo that lists it (decision 30): Sample's method lists
    /// camera only on a photo that records an exposure bias.
    #[test]
    fn set_refuses_an_option_the_photo_does_not_list() {
        let camera = flags(&["sample.method=camera"], &[]);
        let mut edit = Edit::default();
        let said = refusal(apply(&mut edit, &camera, OPERATIONS, WITH_SAMPLE));
        assert!(said.contains("this photo does not list camera"), "{said}");
        assert!(edit.is_empty());
        // A flag that cannot be read is refused before any photo, here none.
        let unread = flags(&["sample.method=sepia"], &[]);
        assert!(read_sets(&unread.sets, WITH_SAMPLE).is_err());
        assert!(read_sets(&camera.sets, WITH_SAMPLE).is_ok_and(|s| s[0].is_choice()));
        let mut biased = apertrust_tools::testing::image();
        if let Some(camera) = &mut biased.camera {
            camera.exposure_bias = -0.7;
        }
        apply_on(&mut edit, &camera, OPERATIONS, WITH_SAMPLE, &biased).unwrap();
        assert_eq!(
            edit.tool("sample").unwrap().get("method"),
            Some(&ControlValue::Choice(3))
        );
    }

    /// A switched tool on at its defaults is shown on, not as no settings, and its
    /// reset control by control leaves it so.
    #[test]
    fn a_switched_tool_on_at_its_defaults_is_shown_on() {
        use apertrust_tools::grain::Grain;
        let tools: &[&dyn ProcessingTool] = &[&Grain];
        let mut edit = Edit::default();
        apply(
            &mut edit,
            &flags(&["grain.strength=25"], &[]),
            OPERATIONS,
            tools,
        )
        .unwrap();
        assert_eq!(
            describe(&edit, OPERATIONS, tools),
            ["grain: strength 25 (kept)"]
        );
        edit.reset_control(&Grain, "strength").unwrap();
        assert_eq!(describe(&edit, OPERATIONS, tools), ["grain: on"]);
    }

    /// A tool turned off is shown off with the values it keeps, switched or on by default,
    /// and one on by default turned off at its defaults as off alone (decision 115); a
    /// switched tool off holding nothing is no setting. An always-on tool and an unknown
    /// one are refused.
    #[test]
    fn a_tool_turned_off_is_shown_off_with_the_values_it_keeps() {
        use apertrust_tools::exposure::Exposure;
        use apertrust_tools::grain::Grain;
        use apertrust_tools::highlight_reconstruction::HighlightReconstruction;
        let tools: &[&dyn ProcessingTool] = &[&HighlightReconstruction, &Exposure, &Grain];
        let mut edit = Edit::default();
        let sets = flags(&["grain.strength=25", "exposure.exposure=1"], &[]);
        apply(&mut edit, &sets, OPERATIONS, tools).unwrap();
        let on = describe(&edit, OPERATIONS, tools);
        assert_eq!(on.len(), 2, "{on:?}");
        for id in ["grain", "exposure", "highlights"] {
            enable(&mut edit, tools, id, false).unwrap();
        }
        let off = describe(&edit, OPERATIONS, tools);
        let expected: Vec<String> = ["highlights: off".to_owned()]
            .into_iter()
            .chain(on.iter().map(|line| {
                let (id, values) = line.split_once(": ").unwrap();
                format!("{id}: off, {values}")
            }))
            .collect();
        let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
        assert_eq!(off, expected);
        // On again: the values it kept; a switched tool off at its defaults is no setting.
        for id in ["grain", "exposure", "highlights"] {
            enable(&mut edit, tools, id, true).unwrap();
        }
        assert_eq!(describe(&edit, OPERATIONS, tools), on);
        edit.reset_control(&Grain, "strength").unwrap();
        enable(&mut edit, tools, "grain", false).unwrap();
        assert_eq!(describe(&edit, OPERATIONS, tools), on[..1]);
        // Refused, naming why.
        let refused = |id, on| {
            format!(
                "{:#}",
                enable(&mut Edit::default(), TOOLS, id, on).unwrap_err()
            )
        };
        assert_eq!(
            refused("demosaic", false),
            "demosaic is always on: it cannot be turned on or off"
        );
        assert_eq!(refused("nosuch", true), "no tool nosuch");
    }

    #[test]
    fn set_and_reset_take_tool_controls() {
        let mut edit = Edit::default();
        apply(
            &mut edit,
            &flags(&["sample.brightness=0.5", "sample.size=coarse"], &[]),
            OPERATIONS,
            WITH_SAMPLE,
        )
        .unwrap();
        let values = edit.tool("sample").unwrap();
        assert_eq!(values.number("brightness"), Some(0.5));
        assert_eq!(values.get("size"), Some(&ControlValue::Choice(2)));
        assert_eq!(values.mark("brightness"), Some(Mark::Kept));
        assert_eq!(
            describe(&edit, OPERATIONS, WITH_SAMPLE),
            ["sample: brightness 0.5 (kept), size coarse (kept)"]
        );

        for (set, says) in [
            ("sample.brightness=9", "outside -3 to 4"),
            ("sample.brightness=bright", "cannot read"),
            ("sample.contrast=1", "no control contrast"),
            ("exposure.exposure=1", "no tool exposure"),
            ("sample.brightness", "expected TOOL.CONTROL=VALUE"),
            ("brightness=1", "expected TOOL.CONTROL"),
        ] {
            let said = refusal(apply(
                &mut edit,
                &flags(&[set], &[]),
                OPERATIONS,
                WITH_SAMPLE,
            ));
            assert!(said.contains(says), "--set {set}: {said}");
        }
        reset_control(
            &mut edit,
            WITH_SAMPLE,
            "sample.brightness",
            &ImageContext::full(0, 0),
        )
        .unwrap();
        reset_control(
            &mut edit,
            WITH_SAMPLE,
            "sample.size",
            &ImageContext::full(0, 0),
        )
        .unwrap();
        assert!(edit.is_empty());
        assert!(
            reset_control(
                &mut edit,
                WITH_SAMPLE,
                "sample.contrast",
                &ImageContext::full(0, 0)
            )
            .is_err()
        );
    }

    /// `--set` and `--reset` bring back inside its range a number their move of a range
    /// leaves outside, in the same change, kept (decision 30): AgX's pivot reaches from
    /// black to white relative exposure.
    #[test]
    fn set_and_reset_clamp_what_a_moved_range_leaves_outside() {
        use apertrust_tools::agx::PIVOT;
        let pivot = |edit: &Edit| {
            let values = edit.tool("agx").unwrap();
            (values.number(PIVOT), values.mark(PIVOT))
        };
        // Black raised past the pivot at −5 EV.
        let mut edit = Edit::default();
        let raised = flags(
            &["agx.curve_pivot_x=-5", "agx.range_black_relative_ev=-4"],
            &[],
        );
        apply(&mut edit, &raised, OPERATIONS, TOOLS).unwrap();
        assert_eq!(pivot(&edit), (Some(-4.0), Some(Mark::Kept)));
        // Black reset from −15 EV to its default of −10, past the pivot at −12.
        let mut edit = Edit::default();
        let lowered = flags(
            &["agx.range_black_relative_ev=-15", "agx.curve_pivot_x=-12"],
            &[],
        );
        apply(&mut edit, &lowered, OPERATIONS, TOOLS).unwrap();
        edit.keep(edit::tool(TOOLS, "agx").unwrap(), PIVOT, false)
            .unwrap();
        let image = ImageContext::full(0, 0);
        reset_control(&mut edit, TOOLS, "agx.range_black_relative_ev", &image).unwrap();
        assert_eq!(pivot(&edit), (Some(-10.0), Some(Mark::Kept)));
    }

    #[test]
    fn param_takes_only_unowned_parameters_of_operations_an_unedited_photo_runs() {
        let mut edit = Edit::default();
        apply(
            &mut edit,
            &flags(&[], &["exposure.black=0.01", "agx.base_primaries=srgb"]),
            OPERATIONS,
            WITH_SAMPLE,
        )
        .unwrap();
        assert_eq!(
            edit.params("exposure").unwrap().get("black"),
            Some(Value::Float(0.01))
        );
        for (set, refused) in [
            (
                "exposure.exposure=1",
                EditError::Owned {
                    operation: "exposure",
                    param: "exposure",
                    tool: "sample",
                },
            ),
            (
                "grain.strength=10",
                EditError::Optional { operation: "grain" },
            ),
        ] {
            let error = apply(&mut edit, &flags(&[], &[set]), OPERATIONS, WITH_SAMPLE).unwrap_err();
            assert_eq!(
                error.downcast_ref::<EditError>(),
                Some(&refused),
                "--param {set}"
            );
        }
        let said = refusal(apply(
            &mut edit,
            &flags(&[], &["exposure.black=2"]),
            OPERATIONS,
            WITH_SAMPLE,
        ));
        assert!(said.contains("outside -1 to 1"), "{said}");
        // The built-in Exposure tool owns every exposure parameter, so its control sets
        // them instead.
        let error = apply(
            &mut edit,
            &flags(&[], &["exposure.exposure=1"]),
            OPERATIONS,
            TOOLS,
        )
        .unwrap_err();
        assert_eq!(
            error.downcast_ref::<EditError>(),
            Some(&EditError::Owned {
                operation: "exposure",
                param: "exposure",
                tool: "exposure",
            })
        );
        apply(
            &mut edit,
            &flags(&["exposure.exposure=1"], &[]),
            OPERATIONS,
            TOOLS,
        )
        .unwrap();
        assert_eq!(edit.tool("exposure").unwrap().number("exposure"), Some(1.0));
        reset_control(
            &mut edit,
            TOOLS,
            "exposure.exposure",
            &ImageContext::full(0, 0),
        )
        .unwrap();
        reset_param(&mut edit, OPERATIONS, WITH_SAMPLE, "exposure.black").unwrap();
        assert!(reset_param(&mut edit, OPERATIONS, WITH_SAMPLE, "grain.strength").is_err());
        assert_eq!(
            describe(&edit, OPERATIONS, WITH_SAMPLE),
            ["agx: base_primaries srgb"]
        );
    }

    #[test]
    fn the_edit_command_saves_what_its_flags_set_beside_the_photo() {
        let directory =
            std::env::temp_dir().join(format!("apertrust-cli-edit-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let photo = directory.join("IMG.ARW");
        std::fs::write(&photo, b"not read").unwrap();
        let run = |sets: &[&str], params: &[&str], resets: &[&str], clear| {
            let resets: Vec<String> = resets.iter().map(|s| (*s).to_owned()).collect();
            edit(
                &photo,
                EditArgs {
                    flags: &flags(sets, params),
                    note: None,
                    resets: &resets,
                    param_resets: &[],
                    enables: &[],
                    disables: &[],
                    clear,
                    order: FlagOrder::default(),
                },
                OPERATIONS,
                WITH_SAMPLE,
            )
        };
        run(&["sample.grain=40"], &["exposure.black=0.01"], &[], false).unwrap();
        // A choice's options are the photo's (decision 30), so setting one decodes the
        // raw, which this file is not: refused, the saved edit as it was.
        let refused = run(&["sample.size=fine"], &[], &[], false).unwrap_err();
        assert!(
            format!("{refused:#}").contains("for its options"),
            "{refused:#}"
        );
        run(&["sample.brightness=0.5"], &[], &[], false).unwrap();
        let (saved, newer) = saved_edit(&photo, OPERATIONS, WITH_SAMPLE).unwrap();
        assert!(!newer);
        let values = saved.tool("sample").unwrap();
        assert_eq!(values.number("grain"), Some(40.0));
        assert_eq!(values.number("brightness"), Some(0.5));
        assert_eq!(values.choice("size"), None);
        assert_eq!(
            saved.params("exposure").unwrap().get("black"),
            Some(Value::Float(0.01))
        );
        let xml = std::fs::read_to_string(sidecar::path_for(&photo)).unwrap();
        assert!(xml.contains(r#"apertrust:version="2""#), "{xml}");
        assert!(xml.contains(r#"apertrust:photo="IMG.ARW""#), "{xml}");
        // The build that wrote it: this one's version (decision 44).
        let build = format!(
            r#"x:xmptk="Apertrust {}""#,
            apertrust_base::program!().version
        );
        assert!(xml.contains(&build), "{xml}");

        // The instances an export renders from it: grain joins the default pipeline.
        let ids: Vec<&str> = edit::instances(
            &saved,
            OPERATIONS,
            WITH_SAMPLE,
            &apertrust_tools::testing::image(),
        )
        .all()
        .unwrap()
        .iter()
        .map(|instance| instance.operation.manifest().id)
        .collect();
        assert!(ids.contains(&"grain"), "{ids:?}");

        run(&[], &[], &["sample.grain"], false).unwrap();
        assert!(
            saved_edit(&photo, OPERATIONS, WITH_SAMPLE)
                .unwrap()
                .0
                .tool("sample")
                .unwrap()
                .get("grain")
                .is_none()
        );
        run(&[], &[], &[], true).unwrap();
        assert!(
            saved_edit(&photo, OPERATIONS, WITH_SAMPLE)
                .unwrap()
                .0
                .is_empty()
        );
        // Each run a change of its own, a step of each tool and operation it wrote, in
        // the order of its flags, sharing a batch where there are several, after the steps
        // before it; --clear one Reset, the log kept. A run that changes nothing adds none.
        run(&[], &[], &["sample.grain"], false).unwrap();
        let path = sidecar::path_for(&photo);
        let log = sidecar::read(&path, OPERATIONS, WITH_SAMPLE, &[])
            .unwrap()
            .log;
        let steps = log.steps();
        assert_eq!((steps.len(), log.end()), (5, 5));
        assert!(steps[0].batch.is_some() && steps[0].batch == steps[1].batch);
        let names: Vec<_> = (steps.iter())
            .map(|step| match step.change.entries() {
                [Entry::Tool { tool, .. }] => tool.clone(),
                [Entry::Operation { operation, .. }] => operation.clone(),
                _ => "reset".to_owned(),
            })
            .collect();
        assert_eq!(names, ["sample", "exposure", "sample", "sample", "reset"]);
        assert!(steps.iter().all(|step| step.source == StepSource::You));
        assert_eq!(steps[4].note, Some(Note::reset()));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// `edit`'s steps follow the command line: each flag at its place, `--clear` first
    /// wherever it came.
    #[test]
    fn the_edit_command_s_steps_follow_the_command_line() {
        let argv = [
            "apertrust-cli",
            "edit",
            "IMG.ARW",
            "--param",
            "exposure.black=0.01",
            "--disable",
            "exposure",
            "--set",
            "sample.grain=40",
            "--reset-param",
            "colorin.type",
            "--clear",
            "--reset",
            "grain.strength",
            "--enable",
            "grain",
        ];
        let matches = Cli::command().try_get_matches_from(argv).unwrap();
        let cli = Cli::from_arg_matches(&matches).unwrap();
        let Command::Edit {
            flags,
            resets,
            param_resets,
            enables,
            disables,
            clear,
            ..
        } = cli.command
        else {
            panic!("edit");
        };
        let args = EditArgs {
            flags: &flags,
            note: None,
            resets: &resets,
            param_resets: &param_resets,
            enables: &enables,
            disables: &disables,
            clear,
            order: FlagOrder::of(matches.subcommand_matches("edit").unwrap()),
        };
        let sets = read_sets(&flags.sets, WITH_SAMPLE).unwrap();
        let tool = |id: &str| Wrote::Tool(id.to_owned());
        let operation = |id: &str| Wrote::Operation(id.to_owned());
        assert_eq!(
            wrote(&args, &sets),
            [
                Wrote::All,
                operation("exposure"),
                tool("exposure"),
                tool("sample"),
                operation("colorin"),
                tool("grain"),
                tool("grain"),
            ]
        );
        // `--enable` and `--disable` turn their tools on and off in that order too.
        assert_eq!(args.toggles(), [("exposure", false), ("grain", true)]);
        // With no command line, kind by kind.
        let args = EditArgs {
            order: FlagOrder::default(),
            ..args
        };
        assert_eq!(
            wrote(&args, &sets),
            [
                Wrote::All,
                tool("grain"),
                operation("colorin"),
                tool("sample"),
                operation("exposure"),
                tool("grain"),
                tool("exposure"),
            ]
        );
        assert_eq!(args.toggles(), [("grain", true), ("exposure", false)]);
    }

    /// `edit` writes only over the file it read: one another program changed meanwhile is
    /// left as it is, for `edit` to read again.
    #[test]
    fn the_edit_command_writes_only_over_the_file_it_read() {
        let directory =
            std::env::temp_dir().join(format!("apertrust-cli-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("IMG.ARW.apxmp");
        std::fs::write(&path, "read").unwrap();
        let read = stamp(&path).unwrap();
        std::fs::write(&path, "another program's").unwrap();
        let written = write_if_unchanged(&path, read, b"ours");
        assert!(!written.unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "another program's");
        let read = stamp(&path).unwrap();
        let written = write_if_unchanged(&path, read, b"ours");
        assert!(written.unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "ours");
        // Another program's bytes of the same size, the modified time set back as it was.
        let read = stamp(&path).unwrap();
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::write(&path, "them").unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(modified).unwrap();
        drop(file);
        let written = write_if_unchanged(&path, read, b"ours");
        assert!(!written.unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "them");
        // No file as it was read, then one that is there but cannot be read, here a folder
        // in its place: refused, nothing written over it.
        std::fs::remove_file(&path).unwrap();
        let read = stamp(&path).unwrap();
        assert_eq!(read, None);
        std::fs::create_dir(&path).unwrap();
        let written = write_if_unchanged(&path, read, b"ours");
        assert!(written.is_err());
        assert!(path.is_dir());
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn the_edit_command_refuses_a_newer_apertrust_s_edit_and_leaves_it_as_it_is() {
        let directory =
            std::env::temp_dir().join(format!("apertrust-cli-newer-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let photo = directory.join("IMG.ARW");
        std::fs::write(&photo, b"not read").unwrap();
        // Sample's grain, and a tool of a newer Apertrust's that this build lacks.
        let mut grainy = Edit::default();
        grainy
            .set_control(
                &Sample,
                "grain",
                ControlValue::Number(40.0),
                &apertrust_tools::testing::image(),
            )
            .unwrap();
        let xml = sidecar::to_xml(&grainy, OPERATIONS, WITH_SAMPLE, "0.9.0").replacen(
            "<rdf:Seq>\n",
            "<rdf:Seq>\n<rdf:li><rdf:Description apertrust:tool=\"lens\" apertrust:toolVersion=\"1\"/></rdf:li>\n",
            1,
        );
        let path = sidecar::path_for(&photo);
        std::fs::write(&path, &xml).unwrap();
        for (sets, clear) in [(&["sample.grain=10"][..], false), (&[], true), (&[], false)] {
            let refused = edit(
                &photo,
                EditArgs {
                    flags: &flags(sets, &[]),
                    note: None,
                    resets: &[],
                    param_resets: &[],
                    enables: &[],
                    disables: &[],
                    clear,
                    order: FlagOrder::default(),
                },
                OPERATIONS,
                WITH_SAMPLE,
            )
            .unwrap_err();
            let view_only = refused
                .downcast_ref::<sidecar::ViewOnly>()
                .expect("refused as a newer Apertrust's");
            assert_eq!(view_only.build.as_deref(), Some("0.9.0"));
            assert!(
                format!("{refused:#}").contains("Apertrust 0.9.0"),
                "{refused:#}"
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), xml);
        }
        // Export and preview render what this build reads of it, as it was: no read clamp.
        let (saved, newer) = saved_edit(&photo, OPERATIONS, WITH_SAMPLE).unwrap();
        assert_eq!(saved, grainy);
        assert!(newer);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn output_extension_chooses_the_format_as_darktable_cli_does() {
        let defaults = Store::nowhere(&registries());
        let format =
            |output: &str| format_of(Path::new(output), &defaults).map_err(|e| e.to_string());
        let jpeg = Ok(Format::Jpeg(jpeg::Options::default()));
        assert_eq!(format("out.jpg"), jpeg);
        assert_eq!(format("folder.d/out.jpeg"), jpeg);
        assert_eq!(format("out.png"), Ok(Format::Png(png::Options::default())));
        // darktable-cli compares the extension as it is, so an upper-case one is unknown.
        for output in ["out.JPG", "out.tif", "out.webp"] {
            assert!(format(output).unwrap_err().starts_with("unknown extension"));
        }
        for output in ["out", "out.", "folder.d/out"] {
            assert!(
                format(output)
                    .unwrap_err()
                    .starts_with("no output file extension")
            );
        }
    }

    /// `-o` is a pattern over export.disk.path, as darktable-cli reads it: its extension
    /// is the format and no part of the name, a folder that exists is `FOLDER/$(FILE_NAME)`
    /// and an `-o` left out is the setting's.
    #[test]
    fn output_is_the_pattern_over_export_disk_path() {
        let folder =
            std::env::temp_dir().join(format!("apertrust-cli-dest-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let conf = ["export.disk.path=~/shots/$(FILE_NAME)", "export.format=png"];
        let overrides = Overrides::read(conf, &registries()).expect("read");
        let store = Store::nowhere(&registries()).with_overrides(&overrides);
        let jpeg = Format::Jpeg(jpeg::Options::default());
        let png = Format::Png(png::Options::default());
        let destination = |output: Option<&Path>| destination(output, &store).expect("a pattern");

        assert_eq!(
            destination(Some(Path::new("$(FILE_NAME)_x.jpg"))),
            ("$(FILE_NAME)_x".to_owned(), jpeg)
        );
        assert_eq!(
            destination(Some(Path::new("out/a.b.png"))),
            ("out/a.b".to_owned(), png)
        );
        // Left out: the setting's pattern and format.
        assert_eq!(destination(None), ("~/shots/$(FILE_NAME)".to_owned(), png));
        // A folder that exists: its files by their names, in export.format's format.
        let text = folder.to_string_lossy().replace('\\', "/");
        let expected = (format!("{text}/$(FILE_NAME)"), png);
        assert_eq!(destination(Some(&folder)), expected);
        assert_eq!(destination(Some(&folder.join(""))), expected);
        std::fs::remove_dir_all(&folder).expect("removed");
        // A name with no extension that is no folder is an error, as darktable-cli's.
        assert!(
            super::destination(Some(&folder), &store)
                .unwrap_err()
                .to_string()
                .starts_with("no output file extension")
        );
    }

    /// Several files, and `-o` left out, parse.
    #[test]
    fn export_takes_several_files_and_an_optional_output() {
        let parsed = |args: &[&str]| {
            let args = [&["apertrust-cli", "export"], args].concat();
            match Cli::try_parse_from(args).map(|cli| cli.command) {
                Ok(Command::Export { files, output, .. }) => Ok((files.len(), output)),
                Ok(other) => panic!("{other:?}"),
                Err(error) => Err(error.kind()),
            }
        };
        assert_eq!(
            parsed(&["a.ARW", "b.ARW", "-o", "out/$(FILE_NAME).jpg"]),
            Ok((2, Some(PathBuf::from("out/$(FILE_NAME).jpg"))))
        );
        assert_eq!(parsed(&["a.ARW"]), Ok((1, None)));
        assert!(parsed(&["-o", "out.jpg"]).is_err());
    }

    /// The format's options are the export settings', and `-o`'s extension comes over
    /// `export.format` (decision 56); the settings file's are `tests/settings.rs`'.
    #[test]
    fn the_format_s_options_are_the_settings_and_its_kind_the_extension_s() {
        let conf = [
            "export.format=png",
            "export.jpeg.quality=80",
            "export.png.compression=9",
        ];
        let overrides = Overrides::read(conf, &registries()).expect("read");
        let store = Store::nowhere(&registries()).with_overrides(&overrides);
        let jpeg = jpeg::Options {
            quality: 80,
            ..jpeg::Options::default()
        };
        let format = |output: &str| format_of(Path::new(output), &store).expect("a format");
        assert_eq!(format("out.jpg"), Format::Jpeg(jpeg));
        let png = png::Options {
            compression: 9,
            ..png::Options::default()
        };
        assert_eq!(format("out.png"), Format::Png(png));
    }

    #[test]
    fn preview_parses_zoom_and_at() {
        // `preview a.ARW` with `flags`, split at spaces.
        let zoom = |flags: &str| {
            let args = ["apertrust-cli", "preview", "a.ARW"]
                .into_iter()
                .chain(flags.split_whitespace());
            match Cli::try_parse_from(args).map(|cli| cli.command) {
                Ok(Command::Preview {
                    zoom,
                    at,
                    pans,
                    pinch,
                    ..
                }) => Ok((zoom, at, pans, pinch)),
                Ok(other) => panic!("{other:?}"),
                Err(error) => Err(error.kind()),
            }
        };
        assert_eq!(
            zoom("--zoom 1 --at 0.5,0.25"),
            Ok((Some(1.0), Some([0.5, 0.25]), 0, 0))
        );
        assert_eq!(
            zoom("--at=0.1,0.9 --zoom=2 --pans 50"),
            Ok((Some(2.0), Some([0.1, 0.9]), 50, 0))
        );
        assert_eq!(zoom("--zoom 0.5 --pinch 20"), Ok((Some(0.5), None, 0, 20)));
        // The centre left out is the photo's, which the run takes as 0.5,0.5; a factor below
        // 100%, between Fit and 1.
        assert_eq!(zoom("--zoom 4"), Ok((Some(4.0), None, 0, 0)));
        assert_eq!(zoom("--zoom 0.5"), Ok((Some(0.5), None, 0, 0)));
        assert_eq!(zoom(""), Ok((None, None, 0, 0)));
        // --at, --pans and --pinch need --zoom, --at two numbers, --pans and --pinch counts; --zoom times its
        // own changes.
        for flags in [
            "--at 0.5,0.5",
            "--pans 5",
            "--pinch 5",
            "--zoom 0.5 --pinch -1",
            "--zoom 1 --pans -1",
            "--zoom 1 --pans x",
            "--zoom 1 --at 0.5",
            "--zoom 1 --at x,0.5",
            "--zoom 1 --at nan,0.5",
            "--zoom 0",
            "--zoom -1",
            "--zoom inf",
            "--zoom 1 --join grain",
            "--zoom 1 --scopes",
            "--zoom 1 --beside-export 1",
        ] {
            assert!(zoom(flags).is_err(), "{flags}");
        }
    }

    #[test]
    fn scopes_takes_its_graph_only_after_an_equals_sign() {
        let scopes = |args: &[&str]| match Cli::try_parse_from(args).map(|cli| cli.command) {
            Ok(Command::Preview { file, scopes, .. }) => {
                Ok((file, scopes.map(ScopesGraph::graphs)))
            }
            Ok(other) => panic!("{other:?}"),
            Err(error) => Err(error.kind()),
        };
        let histogram = ScopesGraph::Histogram.graphs();
        // Bare, before the file: the histogram, and the file stays the file.
        assert_eq!(
            scopes(&["apertrust-cli", "preview", "--scopes", "photo.CR2"]),
            Ok((PathBuf::from("photo.CR2"), Some(histogram)))
        );
        assert_eq!(
            scopes(&["apertrust-cli", "preview", "photo.CR2", "--scopes=waveform"]),
            Ok((
                PathBuf::from("photo.CR2"),
                Some(ScopesGraph::Waveform.graphs())
            ))
        );
        assert_eq!(
            scopes(&["apertrust-cli", "preview", "photo.CR2"]),
            Ok((PathBuf::from("photo.CR2"), None))
        );
        assert_eq!(
            scopes(&[
                "apertrust-cli",
                "preview",
                "photo.CR2",
                "--scopes=vectorscope"
            ]),
            Ok((
                PathBuf::from("photo.CR2"),
                Some(ScopesGraph::Vectorscope.graphs())
            ))
        );
        assert!(scopes(&["apertrust-cli", "preview", "photo.CR2", "--scopes=all"]).is_err());
    }

    /// darktable-cli's size flags and their defaults: no limit, high quality resampling,
    /// no upscaling; `--hq` and `--upscale` take 0, 1, false or true in any case.
    #[test]
    fn export_takes_darktable_cli_s_size_flags() {
        let size = |args: &[&str]| {
            sizes(args).map(|sizes| {
                let request = sizes.request(None);
                assert!(!request.dialog && request.scale.is_none());
                let (width, height) = (request.width, request.height);
                (width, height, request.high_quality, request.upscale)
            })
        };
        assert_eq!(size(&[]), Ok((0, 0, true, false)));
        assert_eq!(
            size(&["--width", "2048", "--height", "1024", "--hq", "FALSE"]),
            Ok((2048, 1024, false, false))
        );
        assert_eq!(
            size(&["--hq", "0", "--upscale", "True"]),
            Ok((0, 0, false, true))
        );
        assert_eq!(size(&["--upscale", "1"]), Ok((0, 0, true, true)));
        assert!(size(&["--hq", "yes"]).is_err());
        assert!(size(&["--width", "-5"]).is_err());
    }

    /// `export`'s size flags as given after `args`.
    fn sizes(args: &[&str]) -> Result<Sizes, clap::error::ErrorKind> {
        let args = [
            &["apertrust-cli", "export", "photo.CR2", "-o", "out.jpg"],
            args,
        ]
        .concat();
        match Cli::try_parse_from(args).map(|cli| cli.command) {
            Ok(Command::Export {
                width,
                height,
                hq,
                upscale,
                ..
            }) => Ok(Sizes {
                width,
                height,
                hq,
                upscale,
            }),
            Ok(other) => panic!("{other:?}"),
            Err(error) => Err(error.kind()),
        }
    }

    /// A store of the export settings with the Export preset `name` applied, as `export
    /// --preset` applies it, the person's presets in `folder`.
    fn with_preset(name: &str, folder: Option<&Path>) -> Result<Store> {
        let mut store = Store::nowhere(&registries());
        let settings = export_preset(name, folder)?;
        export_settings::apply_preset(&mut store, &settings);
        Ok(store)
    }

    /// `--preset for-sharing` exports a JPEG within 2048 × 2048 in sRGB, whatever the
    /// settings held, the size flags given winning over the preset's; without a preset the
    /// size is darktable-cli's flags' alone, never export.size's.
    #[test]
    fn a_preset_s_size_applies_and_the_size_flags_win_over_it() {
        let store = with_preset("for-sharing", None).unwrap();
        let request = sizes(&[]).unwrap().request(Some(&store));
        assert_eq!((request.width, request.height), (2048, 2048));
        assert_eq!(request.scale, None);
        assert!(!request.upscale && !request.high_quality && request.dialog);
        assert_eq!(store.get(&EXPORT_FORMAT), FileFormat::Jpeg);
        let profile = store.get(&export_settings::registry::EXPORT_PROFILE);
        assert_eq!(profile, export_settings::Profile::Srgb);
        let flags = sizes(&["--width", "1024", "--hq", "true"]).unwrap();
        let request = flags.request(Some(&store));
        assert_eq!((request.width, request.height), (1024, 2048));
        assert!(request.high_quality);
        let full = with_preset("Full size JPEG", None).unwrap();
        // A single limit given never upscales, the preset's other side left at 0.
        let one = sizes(&["--width", "8000", "--upscale", "true"]).unwrap();
        let request = one.request(Some(&full));
        assert_eq!((request.width, request.height), (8000, 0));
        assert!(request.upscale && !request.dialog);
        let request = sizes(&[]).unwrap().request(Some(&full));
        assert_eq!((request.width, request.height), (0, 0));
        // No preset: darktable-cli's flags, the settings' size left alone.
        let request = sizes(&[]).unwrap().request(None);
        assert_eq!((request.width, request.high_quality), (0, true));
    }

    /// `--preset NAME` takes a built-in by its id first, then the person's preset named
    /// exactly NAME, then a built-in by its English name; none is an error naming the
    /// presets there are, and one a newer Apertrust wrote is refused.
    #[test]
    fn a_preset_is_named_by_a_built_in_s_id_then_the_person_s_then_a_built_in_s_name() {
        let folder =
            std::env::temp_dir().join(format!("apertrust-cli-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let write = |name: &str, settings: &[(&str, &str)], version: u32| {
            let mut stored = presets::Stored::new(presets::Kind::Preset, name);
            stored.settings_tool = Some("export".to_owned());
            stored.settings = (settings.iter())
                .map(|(key, text)| (key.to_string(), text.to_string()))
                .collect();
            stored.version = version;
            let path = folder.join(format!("{}.appreset", presets::file_name(name)));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(path, stored.to_xml("0.1.0")).unwrap();
        };
        write("for-sharing", &[("export.size.width", "100")], 1);
        write("For sharing", &[("export.size.width", "300")], 1);
        write("Web", &[("export.format", "png")], 1);
        write("Later", &[], 2);
        let width = |name: &str| {
            let store = with_preset(name, Some(&folder)).unwrap();
            store.get(&export_settings::registry::EXPORT_SIZE_WIDTH)
        };
        // The id first, then the person's by exact name, before the built-in's name.
        assert_eq!(width("for-sharing"), 2048.0);
        assert_eq!(width("For sharing"), 300.0);
        assert_eq!(width("Full size JPEG"), 0.0);
        let web = with_preset("Web", Some(&folder)).unwrap();
        assert_eq!(web.get(&EXPORT_FORMAT), FileFormat::Png);
        let none = export_preset("web", Some(&folder)).unwrap_err().to_string();
        assert!(none.contains("for-sharing, full-size-jpeg"), "{none}");
        assert!(none.contains("Web"), "{none}");
        let later = export_preset("Later", Some(&folder))
            .unwrap_err()
            .to_string();
        assert!(later.contains("cannot apply"), "{later}");
        assert!(export_preset("Web", None).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// `--user-data-dir` and its aliases, apart or joined to the folder, before the command
    /// or after it, the last given counting and named; a leading `~` is left to the folders,
    /// which take it as the home folder in both forms.
    #[test]
    fn the_user_data_folder_is_named_by_any_of_its_flags_the_last_counting() {
        let parsed = |args: &[&str]| {
            let cli = Cli::try_parse_from(args).expect("parsed");
            let flag = flag_named(&folders::FLAGS, args.iter().map(OsString::from));
            (cli.user_data_dir, flag)
        };
        for flag in folders::FLAGS {
            let joined = format!("{flag}=~/dev");
            for args in [
                ["apertrust-cli", flag, "~/dev", "gpu"].as_slice(),
                &["apertrust-cli", "gpu", &joined],
            ] {
                assert_eq!(
                    parsed(args),
                    (Some(PathBuf::from("~/dev")), flag),
                    "{args:?}"
                );
            }
        }
        let last = [
            "apertrust-cli",
            "--configdir",
            "one",
            "gpu",
            "--user-data-dir=two",
        ];
        assert_eq!(parsed(&last), (Some("two".into()), "--user-data-dir"));
        let last = [
            "apertrust-cli",
            "--user-data-dir",
            "one",
            "--config-dir=two",
            "gpu",
        ];
        assert_eq!(parsed(&last), (Some("two".into()), "--config-dir"));
        // Past `--`, an argument names a file, never a flag.
        let past = [
            "apertrust-cli",
            "--configdir",
            "one",
            "info",
            "--",
            "--config-dir",
        ];
        assert_eq!(parsed(&past), (Some("one".into()), "--configdir"));
        // A flag without its folder is refused, so the platform's is never used for it.
        for args in [
            ["apertrust-cli", "gpu", "--user-data-dir"].as_slice(),
            &["apertrust-cli", "--configdir=", "gpu"],
        ] {
            assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
        }
        // None given: the variable's, then the platform's (`Folders::find`).
        assert_eq!(parsed(&["apertrust-cli", "gpu"]).0, None);
    }

    /// `--cache-dir` or darktable's `--cachedir`, apart or joined, before the command or
    /// after it, the last counting and named; one without its folder is refused.
    #[test]
    fn the_cache_folder_is_named_by_its_flag_the_last_counting() {
        let parsed = |args: &[&str]| {
            let cli = Cli::try_parse_from(args).expect("parsed");
            let flag = flag_named(&folders::CACHE_FLAGS, args.iter().map(OsString::from));
            (cli.cache_dir, flag)
        };
        let args = [
            "apertrust-cli",
            "--cache-dir",
            "one",
            "gpu",
            "--cachedir=two",
        ];
        assert_eq!(parsed(&args), (Some(PathBuf::from("two")), "--cachedir"));
        let args = [
            "apertrust-cli",
            "--cachedir",
            "one",
            "gpu",
            "--cache-dir=two",
        ];
        assert_eq!(parsed(&args), (Some(PathBuf::from("two")), "--cache-dir"));
        assert_eq!(parsed(&["apertrust-cli", "gpu"]).0, None);
        for args in [
            ["apertrust-cli", "gpu", "--cache-dir"].as_slice(),
            &["apertrust-cli", "--cachedir=", "gpu"],
        ] {
            assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
        }
    }
}
