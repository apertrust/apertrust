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
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Result, anyhow};
use apertrust_base::folders::{self, Folders, Given};
use apertrust_base::settings::{Declared, FileStorage, Overrides, Store};
use apertrust_engine::gpu;
use apertrust_engine::pipeline::Pipe;
use apertrust_engine::settings::{self as engine, Flags};
use apertrust_export::Places;
use apertrust_export::settings::{self as export_settings, FileFormat};
use apertrust_export::size::Request;
use apertrust_plugin::Operation;
use apertrust_tools::ProcessingTool;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

use crate::edit::{EditArgs, FlagOrder, edit};
use crate::export::{Sizes, export_all, export_preset, format_with_options};
use crate::preview::{PreviewOptions, preview};

mod beside;
mod cache;
mod edit;
mod export;
mod history;
mod import;
mod info;
mod library;
mod preview;
mod set_flags;
mod sidecar_edit;
mod zoom;

/// The operations and the tools the CLI hands the engine, as the app hands them.
const OPERATIONS: &[&dyn Operation] = apertrust_operations::OPERATIONS;
const TOOLS: &[&dyn ProcessingTool] = apertrust_tools::TOOLS;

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
    Gpu(info::GpuArgs),
    /// Decode a raw file and show what the decoder reports about it.
    Info(info::Args),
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
    Preview(preview::Args),
    /// Change the edit saved beside a raw, `FILE.apxmp`: tool values, and the parameters
    /// no tool owns yet, and which tools are on, one change added to its history, a step
    /// of each tool it writes; then show it. `export` and `preview` start from it. Resets
    /// apply before sets, and --enable and --disable after them, in the order given. An
    /// edit a newer Apertrust wrote is refused and left as it is; `export` and `preview`
    /// render what this build reads of it.
    Edit(edit::Args),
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
    Export(export::Args),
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
    reason = "the CLI's start, then one arm per command, each handing its flags to the command's module"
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
        Command::Gpu(info::GpuArgs { adapter, backend }) => {
            pollster::block_on(info::show_gpu(engine(&store(), adapter, backend)))
        }
        Command::Info(info::Args { file }) => info::show_info(&file),
        Command::Library { command } => library::run(command),
        Command::Import(args) => import::run(args, &store(), places()),
        Command::Cache { command } => cache::run(command, folders.as_ref(), &store()),
        Command::Edit(edit::Args {
            file,
            flags,
            note,
            resets,
            param_resets,
            enables,
            disables,
            clear,
        }) => edit(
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
        Command::Preview(preview::Args {
            file,
            width,
            height,
            changes,
            beside_export: Some(rounds),
            interval,
            adapter,
            backend,
            ..
        }) => {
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
        Command::Preview(preview::Args {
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
        }) => zoom::run(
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
        Command::Preview(preview::Args {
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
        }) => pollster::block_on(preview(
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
        Command::Export(export::Args {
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
        }) => {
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

#[cfg(test)]
mod tests;
