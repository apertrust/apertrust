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

//! `apertrust`: the desktop editor. For now it is the shell (`docs/gui.md`, The shell)
//! with one raw in Edit: the Toolbar, the Tools panel, the viewer bar and the Browser,
//! and in the Tools panel's tabs, darktable's module groups, the tools' sections, each
//! drawn from its definition (`tools`), under the Scopes section every editing tab pins
//! (`scopes`). Its buttons and keys run the actions declared in `actions`. File › Open
//! Image… opens another raw in its place, chosen in the platform's open dialog
//! (`dialogs`).
//!
//! The engine runs on its own thread, on the window's own wgpu device (decision 17):
//! the app sends it [`Command`]s, mirrors what its events report, and draws its latest
//! frame with a paint callback (`viewport`). The window is sRGB, tagged as such every
//! frame by `apertrust-display`, since wgpu leaves it untagged and macOS then shows it
//! without colour management. On macOS the Toolbar is the window's title bar (decision
//! 39): `apertrust-display` places the traffic lights in it every frame, and a drag or a
//! double-click on its empty areas moves the window or does what the system's setting
//! says, run after the frame. The menu bar there is the system's, built from the registry
//! (`menus`), and what is chosen in it runs through the same path as keys and clicks, in
//! `App::logic`, so it runs while the window is minimised too.
//!
//! What the shell keeps between runs (the theme, the language, the scale, the keys, the
//! Tools panel's tab and width, the scopes' view, the window's placement) is read from
//! `settings` before the window opens, in the user data folder `apertrust_base::folders`
//! chooses, and written back once it has stood still for a second.
//!
//! One instance runs per user data folder (decision 89, `instance`): a start that finds the
//! app running on its folder hands that instance its command line and exits, on Windows
//! and Linux, or is refused on macOS, before the settings, the GPU or a window are touched.
//!
//! On Windows it is a windowed program, so no console opens beside it, in a release
//! build or a debug one; started from a terminal, it attaches to it first thing, so
//! `--version`, `-d`'s lines and its errors print there (`apertrust-display`). Its unit
//! tests stay a console program, which cargo's test runner reads.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod about;
mod actions;
mod alerts;
mod cursors;
mod customise;
mod dialog_host;
mod dialogs;
mod dropped;
mod export;
mod export_again;
mod exposure;
mod fade;
mod find;
mod folder;
mod frame_times;
mod hardware;
mod history;
mod import;
mod info;
mod instance;
mod jobs;
mod layout;
mod library;
mod log_window;
mod menus;
mod metadata;
mod mirror;
mod paths;
mod pickers;
mod popups;
mod presets;
mod rating;
mod recents;
mod recovery;
mod restart;
mod reveal;
mod scopes;
mod selection;
mod settings;
mod settings_dialog;
mod start;
mod storage;
mod styles;
mod task;
#[cfg(test)]
mod testing;
mod thumbnails;
mod toolbar;
mod tools;
mod tree_row;
mod utility;
mod viewport;
mod zoom;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use actions::{ActionId, Emit, Focus, Intent, Keymap, SectionMove, State, StepItem, View};
use apertrust_base::cache::{Cache, Limit};
use apertrust_base::folders::{self, Folders, Given};
use apertrust_base::settings::CONF_FLAG;
use apertrust_display::{ColorSpace, DoubleClick, WindowButtons};
use apertrust_engine::gpu::{self, GpuContext, SubmitGate};
use apertrust_engine::session::library::{EditState, RawThumbnails, Source};
use apertrust_engine::session::{
    BatchId, CacheCommand, CacheOptions, Command, ControlValue, Event, Frame, Graphs, History,
    LibraryCommand, PickKeys, PickerCommand, PickerRef, Places, Session, SessionError, StepSource,
    StyleMode, Values, ViewOnly,
};
use apertrust_engine::sidecar::Reason;
use apertrust_engine::view::{FramePlace, Placement};
use apertrust_tools::{PickerKind, ProcessingTool, ToolDefinition};
use apertrust_ui::components::{
    ActivityAction, Browser, BrowserAction, BrowserEdge, BrowserEdgeAction, BrowserPosition,
    ButtonOrder, CaptionStyle, CellMenu, FindBar, FindBarAction, Jobs, Margin, Marker,
    MenuButtonStyle, PanelBody, PanelEdge, PanelEdgeAction, PanelTab, PhotoCaption, PhotoFrame,
    PickerAction, Placed, RatingNotes, SaveState, ScopeView, SpaceMenu, TabBar, TabBarAction,
    Thumb, Toggle, Toolbar, ToolbarAction, ToolbarButton, ToolbarEdit, ToolbarEntry, ToolbarSpot,
    ToolsPanelPosition, ViewMarks, ViewerBar, ViewerBarAction, Zoom, browser_lines,
    browser_thickness,
};
use apertrust_ui::{
    Background, Builtin, Locale, Theme, Translator, components, popup, theme, tr, translator,
};
use eframe::egui::{self, os::OperatingSystem};
use eframe::egui_wgpu::{self, WgpuSetup, WgpuSetupCreateNew};
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use egui_winit::winit::event_loop::ActiveEventLoop;
use egui_winit::winit::window::WindowId;
use mirror::{Mirror, PhotoState, Picture, Reaction};
use recents::Recents;
use settings::{Keeper, Settings};
use tools::{Change, Panels, Pending};
use utility::UtilityTool;

/// What the command line asks of the app: `apertrust [-d DOMAIN]... [--user-data-dir DIR]
/// [--cache-dir DIR] [--conf KEY=VALUE]... [--safe-mode] [FILE... | FOLDER]` ([`USAGE`]).
#[derive(Debug, Default, PartialEq)]
struct Arguments {
    /// What to open: every path given, absolute, from a terminal, Open With's and a
    /// double-click's on Windows and Linux (`docs/packaging.md`, Opening a raw from the
    /// system) or a restart, opened as a drop of them would open (decision 46), looked at
    /// off the interface's thread once the window is up, a refusal the alert in the window
    /// and its reason on stderr too. None given, as a desktop entry's `%F` gives none when
    /// the app is started from a menu, opens nothing given.
    paths: Vec<PathBuf>,
    /// darktable-style debug domains for stderr (`apertrust_base::log::DOMAINS`).
    domains: Vec<String>,
    /// The user data folder, where the settings are kept, in place of the platform's:
    /// `--user-data-dir DIR` or `--user-data-dir=DIR`, or `--config-dir` or darktable's
    /// `--configdir` the same way (`folders::FLAGS`); the last given; a leading `~` the home
    /// folder, which `apertrust_base::folders` expands. Until edits are kept
    /// in it, it separates settings only: edits are still written beside the photos.
    user_data: Option<Given>,
    /// The cache folder, in place of the variable's, the user data folder's or the
    /// platform's: `--cache-dir DIR` or `--cache-dir=DIR`, or darktable's `--cachedir` the
    /// same way (`folders::CACHE_FLAGS`), the last given.
    cache: Option<Given>,
    /// `--conf KEY=VALUE` or `--conf=KEY=VALUE`, darktable's, each a setting's value for
    /// this run, in the order given, which `settings::overrides` reads (decision 43).
    conf: Vec<String>,
    /// `--safe-mode`: the graphics card and API at Automatic for this run, the settings
    /// kept (decision 82, `recovery`).
    safe_mode: bool,
    /// The hidden `--reopen-last` a restart passes, true: what was open last reopens,
    /// whatever `library.reopen_last` says; or `--no-reopen-last`, false: the start window
    /// comes back (`restart`).
    reopen: Option<bool>,
    /// The flags as given, but `--safe-mode`, the two hidden ones, `--in-folder` and the paths,
    /// each with its value, a folder's made absolute: what a restart starts with again.
    flags: Vec<OsString>,
}

/// `--in-folder`, which Open With's registrations passed before the files while Open With
/// opened the photo's folder: accepted and ignored, and left out of [`USAGE`], until the
/// first release is tagged, so a registration an earlier nightly build wrote still opens its
/// files (`docs/packaging.md`, Opening a raw from the system).
const IN_FOLDER_FLAG: &str = "--in-folder";

/// What `--help` prints: the app's command line. `--list-adapters`, `--reopen-last` and
/// `--no-reopen-last` are the app's own, for Settings' helper and a restart, and left out,
/// as is `--in-folder`, which is ignored.
const USAGE: &str = "\
Usage: apertrust [OPTIONS] [FILE... | FOLDER]

Opens raw photos alone, or a folder in folder mode; with neither, what was open last.

Options:
  -d, --debug DOMAIN      Log a domain on stderr: gpu, raw, pipe, perf, memory, settings,
                          control, event, all or verbose; again for another
      --user-data-dir DIR The folder of settings and personal resources (also --config-dir,
                          --configdir; APERTRUST_USER_DATA_DIR). Edits stay beside the photos
      --cache-dir DIR     The cache folder (also --cachedir; APERTRUST_CACHE_DIR)
      --conf KEY=VALUE    A setting's value for this run only
      --safe-mode         Start with the graphics card and API at Automatic for this run,
                          the settings kept
  -h, --help              Print this help
  -V, --version           Print the version, libraries and GPU backends
";

/// Whether `args`, the command line after the program's name, asks for [`USAGE`].
fn help_asked(mut args: impl Iterator<Item = OsString>) -> bool {
    args.any(|arg| arg == "--help" || arg == "-h")
}

/// Reads `args`, the command line after the program's name, its paths made absolute, the
/// disk never asked here: what they are is looked at once the window is up, as a drop's
/// is. `--in-folder` is ignored wherever it comes. A flag of the user data folder or the
/// cache folder without one is an error, so that another is never used in its place, as is
/// `--conf` without its setting.
fn arguments(args: impl IntoIterator<Item = OsString>) -> Result<Arguments, String> {
    arguments_in(args, None)
}

/// [`arguments`], its relative paths taken from `folder` where one is given, as a second
/// start's are from its own working folder (`instance`), else from the current folder.
fn arguments_in(
    args: impl IntoIterator<Item = OsString>,
    folder: Option<&Path>,
) -> Result<Arguments, String> {
    let mut args = args.into_iter();
    let mut arguments = Arguments::default();
    while let Some(arg) = args.next() {
        if arg == IN_FOLDER_FLAG {
            // Ignored: the files after it are paths as any are.
        } else if arg == restart::SAFE_MODE_FLAG {
            arguments.safe_mode = true;
        } else if arg == restart::REOPEN_FLAG {
            arguments.reopen = Some(true);
        } else if arg == restart::NO_REOPEN_FLAG {
            arguments.reopen = Some(false);
        } else if arg == "-d" || arg == "--debug" {
            // A `-d` with no domain after it is dropped, so that a hand-off or a restart
            // never reads the path it puts next as the domain.
            if let Some(domain) = args.next() {
                arguments
                    .domains
                    .push(domain.to_string_lossy().into_owned());
                arguments.flags.extend([arg, domain]);
            }
        } else if arg == CONF_FLAG {
            let given = args
                .next()
                .ok_or_else(|| format!("{CONF_FLAG} needs KEY=VALUE"))?;
            arguments.conf.push(utf8(given.clone())?);
            arguments.flags.extend([arg, given]);
        } else if let Some(given) = conf_joined(&arg) {
            arguments.conf.push(given?);
            arguments.flags.push(arg);
        } else if let Some(flag) = FOLDER_FLAGS.into_iter().find(|flag| arg == *flag) {
            let folder = args
                .next()
                .ok_or_else(|| format!("{flag} needs a folder"))?;
            arguments.named(flag, PathBuf::from(folder));
        } else if let Some(given) = joined(&arg) {
            let (flag, folder) = given?;
            arguments.named(flag, folder);
        } else {
            let path = match folder {
                // A relative path with no folder of the sender's to take it from is never
                // taken from the receiver's own, where it may name another file.
                Some(folder) if !folder.is_absolute() && Path::new(&arg).is_relative() => {
                    let path = Path::new(&arg).display();
                    tracing::warn!(target: "control", "a second start's {path} dropped: relative, and its folder unknown");
                    continue;
                }
                Some(folder) => folder.join(arg),
                None => PathBuf::from(arg),
            };
            arguments
                .paths
                .push(std::path::absolute(&path).unwrap_or(path));
        }
    }
    Ok(arguments)
}

/// The flags that name a folder: the user data folder's (`folders::FLAGS`), then the cache
/// folder's (`folders::CACHE_FLAGS`).
const FOLDER_FLAGS: [&str; 5] = [
    folders::FLAGS[0],
    folders::FLAGS[1],
    folders::FLAGS[2],
    folders::CACHE_FLAGS[0],
    folders::CACHE_FLAGS[1],
];

impl Arguments {
    /// Takes the folder `flag`, one of [`FOLDER_FLAGS`], names: the last given counts. A
    /// restart is given it again, absolute but for a leading `~`, which `folders` expands,
    /// since the Mac's `open` starts the app in another folder.
    fn named(&mut self, flag: &'static str, folder: PathBuf) {
        let home = folder.starts_with("~");
        let kept = match std::path::absolute(&folder) {
            Ok(absolute) if !home => absolute,
            _ => folder.clone(),
        };
        self.flags.extend([flag.into(), kept.into_os_string()]);
        let given = Some(Given { flag, folder });
        if folders::CACHE_FLAGS.contains(&flag) {
            self.cache = given;
        } else {
            self.user_data = given;
        }
    }
}

/// `arg` as `FLAG=DIR`, for a flag of [`FOLDER_FLAGS`]: the flag and the folder given, or
/// an error for one whose name is not UTF-8, which goes after a space instead; None for any
/// other argument.
fn joined(arg: &OsStr) -> Option<Result<(&'static str, PathBuf), String>> {
    let bytes = arg.as_encoded_bytes();
    let flag = FOLDER_FLAGS.into_iter().find(|flag| {
        let rest = bytes.strip_prefix(flag.as_bytes());
        rest.is_some_and(|rest| rest.first() == Some(&b'='))
    })?;
    Some(match arg.to_str() {
        Some(arg) => Ok((flag, PathBuf::from(&arg[flag.len() + 1..]))),
        None => Err(format!(
            "{flag}=: a folder whose name is not UTF-8 goes after a space, as {flag} DIR"
        )),
    })
}

/// `arg` as `--conf=KEY=VALUE`: the setting given, or an error for one that is not UTF-8;
/// None for any other argument.
fn conf_joined(arg: &OsStr) -> Option<Result<String, String>> {
    let bytes = arg.as_encoded_bytes();
    let given = bytes
        .strip_prefix(CONF_FLAG.as_bytes())?
        .strip_prefix(b"=")?;
    Some(match std::str::from_utf8(given) {
        Ok(given) => Ok(given.to_owned()),
        Err(_) => Err(not_utf8(&String::from_utf8_lossy(given))),
    })
}

/// `--conf`'s `KEY=VALUE`, which settings hold as text.
fn utf8(given: OsString) -> Result<String, String> {
    given
        .into_string()
        .map_err(|given| not_utf8(&given.to_string_lossy()))
}

fn not_utf8(given: &str) -> String {
    format!("{CONF_FLAG} {given}: not UTF-8")
}

/// What the banner and `--version` list the app as built with.
fn build(program: &apertrust_base::log::Program) -> Vec<apertrust_base::log::Item> {
    let languages: Vec<&str> = Locale::ALL
        .into_iter()
        .filter(|l| offered(*l, cfg!(debug_assertions)))
        .map(Locale::id)
        .collect();
    vec![
        apertrust_base::log::wgpu(program, gpu::backends()),
        apertrust_base::log::egui(program),
        apertrust_base::log::rawler(program),
        apertrust_base::log::kernels(program),
        apertrust_base::log::accesskit(program),
        apertrust_base::log::languages(&languages),
        apertrust_base::log::onnx_runtime(),
    ]
}

#[expect(
    clippy::too_many_lines,
    reason = "the app's start in order; #878 moves its launch and window parts into launch.rs and window.rs"
)]
fn main() -> eframe::Result {
    // When this start began, which its own command line's paths count as arriving at, for
    // the hand-offs joined with them (`instance::Join`).
    let began = Instant::now();
    // Before anything is printed: a windowed program's stdout and stderr go nowhere until
    // it attaches to the terminal that started it, where one did.
    apertrust_display::attach_to_terminal();
    if apertrust_base::log::version_asked() {
        let program = apertrust_base::program!();
        apertrust_base::log::print_version(program, &build(&program));
        return Ok(());
    }
    if help_asked(std::env::args_os().skip(1)) {
        print!("{USAGE}");
        return Ok(());
    }
    // The helper Settings runs to list a graphics API's adapters (decision 82): it prints
    // them and ends, never opening a window, so a driver that crashes as it loads ends it
    // and not the app.
    if let Some(backend) = hardware::helper_asked(std::env::args_os().skip(1)) {
        hardware::print_listed(backend);
        return Ok(());
    }
    let Arguments {
        paths,
        domains,
        user_data,
        cache,
        conf,
        safe_mode,
        reopen,
        flags,
    } = match arguments(std::env::args_os().skip(1)) {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("apertrust: {error}");
            std::process::exit(2);
        }
    };
    // What this start was given for its run alone, which an instance already running on
    // the folder refuses (decision 89).
    let one_run = one_run(&domains, &conf, safe_mode);
    // Its command line as an instance takes it, its paths absolute from this start's own
    // folder: a drive-relative `C:IMG_1.ARW` on Windows is this start's C: folder's.
    let handed = handed(&flags, safe_mode, &paths);
    let logging = match apertrust_base::log::init(&domains) {
        Ok(logging) => logging,
        Err(error) => {
            eprintln!("apertrust: {error}");
            std::process::exit(2);
        }
    };
    // Only with a domain on, as the CLI: the app is as silent as decision 44 has it,
    // since its stderr goes nowhere when it is opened from the desktop.
    apertrust_base::log::starting(apertrust_base::program!(), build);
    // The log kept in memory for the log window, off until settings turn it on.
    let kept = logging.kept();
    // `--conf`'s values for this run, checked against the settings before anything is
    // read or created: one the app cannot take stops the start (decision 43).
    let overrides = match settings::overrides(&conf) {
        Ok(overrides) => overrides,
        Err(error) => {
            eprintln!("apertrust: {error}");
            std::process::exit(2);
        }
    };
    // The user data folder, before its settings are read, and the cache folder. One given
    // that cannot be used stops the start, never falling back to the platform's
    // (decision 43).
    let folders = match Folders::find(user_data, cache, apertrust_base::program!().dev) {
        Ok(folders) => folders,
        Err(error) => {
            eprintln!("apertrust: {error}");
            std::process::exit(1);
        }
    };
    // The hand-off, before the settings, the GPU or a window are touched (decision 89): a
    // start that finds the app running on its user data folder hands it its command line
    // and ends, on Windows and Linux, saying on stderr why where it is not taken; on macOS
    // it ends refused. The instance's thread posts what it takes to the window, which
    // opens it once it shows.
    let (post, inbox) = instance::mailbox();
    let instance = match folders.as_ref() {
        Some(found) => {
            let request = || hand_off(handed, one_run, found);
            let (cache, user_data) = (found.cache().to_owned(), found.user_data().to_owned());
            let handler = hand_offs(post, cache, user_data, began);
            match instance::start(found.user_data(), request, handler) {
                instance::Start::Instance(instance) => Some(instance),
                instance::Start::Alone(why) => {
                    tracing::warn!(target: "settings", "no instance lock, a second start runs beside this one: {why}");
                    None
                }
                instance::Start::Taken => return Ok(()),
                instance::Start::Ended(why) => {
                    eprintln!("apertrust: {why}");
                    std::process::exit(1);
                }
            }
        }
        None => None,
    };
    // A folder an environment variable chose is a flag for a restart, which the Mac's
    // `open` starts without this process's environment (`restart`).
    let mut flags = flags;
    flags.extend(carried(folders.as_ref()));
    // Before the window opens, since it opens where it was.
    let (keeper, settings) = Keeper::open_in(folders.as_ref(), &overrides);
    // The recents, from `state.toml` beside the settings, the old setting's moved into it
    // where it has none yet; kept nowhere without a user data folder.
    let recents = match folders.as_ref() {
        Some(folders) => {
            let file = folders.state();
            let (mut recents, warnings) =
                Recents::open(file.clone(), || keeper.old_recent_folders());
            for warning in warnings {
                tracing::warn!(target: "settings", "{}: {warning}", file.display());
            }
            // The tab an earlier build kept in settings, as the Default workspace's.
            recents.move_tab(layout::DEFAULT, || keeper.old_tab());
            recents
        }
        None => Recents::nowhere(),
    };
    // The workspaces, read once, here, each with its action made before the keys settings
    // keep are loaded, and the one settings name, its layout worked out (decision 96).
    let folder = folders.as_ref().map(Folders::workspaces);
    let (workspaces, mut warnings) = layout::Workspaces::read(folder.as_deref());
    for listed in workspaces.listed() {
        actions::workspace(&listed.id);
    }
    let (workspace, opened) = workspaces.open(&settings.workspace);
    warnings.extend(opened);
    for warning in warnings {
        tracing::warn!(target: "settings", "{warning}");
    }
    // Whether the window opens as the start window, nothing to open given or reopened:
    // Finder's files at the launch come only once the loop runs, and `App::new` gives the
    // window the main window's size and place back where they come.
    let reopen_last = reopen.unwrap_or_else(|| keeper.reopen_last());
    let reopens = reopen_last && recents.last().is_some();
    let starts = paths.is_empty() && !reopens;
    let placement = if starts {
        start_placement(&settings.window, settings.scale)
    } else {
        settings.window
    };
    // A start that did not finish, or `--safe-mode`: Automatic, or the CPU, in place of the
    // graphics settings for this run, without the API that did not start where Automatic
    // loads another (decision 82). The marker, locked for this start, is
    // written naming what it tries before anything loads a graphics driver, the engine's
    // settings included, then what they resolve to, and removed once the window has drawn
    // (`recovery`). The instance lock comes first, so only the instance writes it; one
    // another start holds is that start's, under way beside this one where neither could
    // take the lock.
    let path = folders.as_ref().map(Folders::starting);
    let (graphics, backend) = keeper.graphics();
    let tried = recovery::Tried::of(graphics, backend);
    let (run, mut marker) = recovery::begin(path, safe_mode, tried);
    // The engine's settings, from the same file, as the engine's options (decision 43).
    // The session takes the memory budget as it starts, so the settings read once here
    // give every photo of this run its budget: a change applies at the next start.
    let engine = match run.instead() {
        Some((adapter, api, by)) => keeper.engine_instead(adapter, api, by),
        None => keeper.engine(),
    };
    if let Some(marker) = marker.as_mut() {
        marker.write(&run.opened(&engine));
    }
    tracing::debug!(target: "settings", "engine.memory_budget: for this run, a change at the next start");
    // The disk cache, on the folder chosen with the user data folder (decision 76).
    let cache = folders
        .as_ref()
        .and_then(|folders| open_cache(folders.cache()));
    // The folders as Settings › Storage shows them.
    let storage_folders = storage::Folders::of(folders.as_ref(), export::places().home);
    // The tools' presets, in the user data folder (decision 106).
    let presets = presets::Presets::new(folders.clone());
    // The window's device is the engine's, so it is created from the engine's instance,
    // built from the same options, so the two load the same backends (decision 82), its
    // Direct3D 12 shader compiler included, and with the engine's needs. A display handle
    // only matters for OpenGL on Wayland; the engine uses Vulkan. A backend `--conf` names
    // that this build lacks would find no adapter: it stops the start, as the CLI's does.
    if let Err(error) = gpu::check_backend(&engine.gpu) {
        // The command line's error, not the device's: no marker is left for it.
        if let Some(marker) = marker {
            marker.remove();
        }
        eprintln!("apertrust: {error}");
        std::process::exit(1);
    }
    // Where a restart's command line goes once the app has ended, for the last step here.
    let relaunch = restart::Slot::default();
    let mut launch = Launch {
        reopen_last,
        restart: restart::Restart::new(flags, safe_mode, relaunch.clone()),
        run,
        marker: recovery::Pending::new(marker),
        hand_offs: instance.is_some().then_some(inbox),
        began,
    };
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor = gpu::instance_descriptor(&engine.gpu);
    setup.device_descriptor = Arc::new(gpu::device_descriptor);
    // On the adapter `engine.adapter` names, chosen as the engine chooses it, or wgpu's
    // choice where it names none; once, so a change applies after a restart.
    if engine.gpu.adapter != gpu::AdapterChoice::Any {
        let choice = engine.gpu.adapter.clone();
        setup.native_adapter_selector = Some(Arc::new(
            move |adapters: &[egui_wgpu::wgpu::Adapter],
                  surface: Option<&egui_wgpu::wgpu::Surface<'_>>| {
                gpu::choose_adapter(adapters, surface, &choice).map_err(|e| e.to_string())
            },
        ));
    }
    // Another user data folder's name ends the window's title (decision 89).
    let platform = Folders::platform_user_data(apertrust_base::program!().dev);
    let title = window_title(
        folders.as_ref().map(Folders::user_data),
        platform.as_deref(),
    );
    let options = eframe::NativeOptions {
        viewport: window(&placement, starts, &title, settings.system_title_bar),
        // The start window with no place kept, as on the first run, in the screen's middle.
        centered: starts && placement.position.is_none(),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: egui_wgpu::WgpuConfiguration {
            wgpu_setup: WgpuSetup::CreateNew(setup),
            ..Default::default()
        },
        ..Default::default()
    };
    // eframe runs inside a handler of the app's own, which holds the engine's submit gate
    // while eframe works, as eframe reconfigures the window's surface (`Gated`). On its
    // own event loop, so eframe ignores `NativeOptions::event_loop_builder`: what the loop
    // is built with goes here.
    let gate = SubmitGate::default();
    let engine_gate = gate.clone();
    // The app's menus have their own full-screen item: AppKit's stays out of them.
    apertrust_display::no_system_full_screen_item();
    let mut builder =
        egui_winit::winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event();
    // The Mac's menu bar is the app's own, built from the registry once the window exists
    // (`menus`), so winit's default menu, whose Quit would skip the app's exit, never comes.
    #[cfg(target_os = "macos")]
    egui_winit::winit::platform::macos::EventLoopBuilderExtMacOS::with_default_menu(
        &mut builder,
        false,
    );
    // An event loop that cannot be made is no graphics device's failure: no marker is left
    // for it. The returns before this one have none yet, or remove it themselves.
    let event_loop = match builder.build() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            launch.marker.abandon();
            return Err(error.into());
        }
    };
    // Finder's files, at the launch too, once winit's delegate is set and before its loop
    // runs.
    if let Err(e) = apertrust_display::receive_opened_files() {
        tracing::warn!(target: "control", "files Finder opens with the app not received: {e}");
    }
    // A click on the Dock icon, which shows the start window again once it was closed.
    if let Err(e) = apertrust_display::receive_reopen() {
        tracing::warn!(target: "control", "the Dock icon's click not received: {e}");
    }
    // The dialogs' windows, beside eframe's, run by `Gated` (decision 41).
    let host = dialog_host::Host::new(event_loop.create_proxy());
    let app_host = host.clone();
    // eframe ends the loop, logging why, when the window or its device cannot be made, and
    // returns the error only from its own `run_native`: this says whether the app began.
    let started = std::cell::Cell::new(false);
    let app = {
        let started = &started;
        eframe::create_native(
            APP_NAME,
            options,
            Box::new(move |cc| {
                started.set(true);
                Ok(Box::new(App::new(
                    cc,
                    paths,
                    (placement, starts),
                    keeper,
                    settings,
                    engine_gate,
                    engine,
                    cache,
                    (recents, workspaces, workspace, folder, presets),
                    storage_folders,
                    app_host,
                    kept,
                    launch,
                )))
            }),
            &event_loop,
        )
    };
    event_loop.run_app(&mut Gated { app, gate, host })?;
    if !started.get() {
        return Err(eframe::Error::AppCreation(
            "the window could not open: eframe's error is in the log above".into(),
        ));
    }
    // The lock and the channel, released before a restart starts, so its new process
    // becomes the instance (decision 89).
    if let Some(instance) = instance {
        instance.release();
    }
    // Restart now's new start, the very last step: the app has ended, its window gone,
    // its settings and recents written and its session dropped, its edit saved, so the
    // new one never races it for a file (decision 82).
    let relaunch = relaunch.lock().map(|mut slot| slot.take());
    if let Ok(Some(relaunch)) = relaunch {
        restart::start(relaunch);
    }
    Ok(())
}

/// Raises the alerts `waiting`, oldest first, each with `ask`, until one finds an alert up
/// already ([`dialog_host::Ask::Busy`]): it and those after it wait for the next call. One
/// that is shown, or cannot be, is done.
fn raise_in_turn<T>(waiting: &mut VecDeque<T>, mut ask: impl FnMut(&T) -> dialog_host::Ask) {
    while let Some(next) = waiting.front() {
        if ask(next) == dialog_host::Ask::Busy {
            return;
        }
        waiting.pop_front();
    }
}

/// Keeps `token`, a hand-off's taken before the window showed, in `kept`, to bring the
/// window forward once it has: the latest that has one, a later hand-off with none never
/// replacing it.
fn keep_forward(kept: &mut Option<instance::Token>, token: instance::Token) {
    if kept.is_none() || token != instance::Token::default() {
        *kept = Some(token);
    }
}

/// The flags for one run among the command line's, as they were typed but `-d`'s long
/// form: `--safe-mode`, each `-d DOMAIN` and each `--conf KEY=VALUE`. The cache folder's is
/// handed over as the folder it names ([`hand_off`]).
fn one_run(domains: &[String], conf: &[String], safe_mode: bool) -> Vec<OsString> {
    let mut flags: Vec<OsString> = Vec::new();
    if safe_mode {
        flags.push(restart::SAFE_MODE_FLAG.into());
    }
    for domain in domains {
        flags.extend(["-d".into(), domain.into()]);
    }
    for given in conf {
        flags.extend([CONF_FLAG.into(), given.into()]);
    }
    flags
}

/// This start's command line as it hands it over ([`handed`]): its flags as `flags`
/// keeps them, `--safe-mode` where given, then its paths, already absolute, from this
/// start's folder, never the instance's, which would take a drive-relative path on
/// Windows from its own folder on that drive.
fn handed(flags: &[OsString], safe_mode: bool, paths: &[PathBuf]) -> Vec<OsString> {
    let safe = safe_mode.then(|| OsString::from(restart::SAFE_MODE_FLAG));
    let paths = paths.iter().map(|path| path.clone().into_os_string());
    flags.iter().cloned().chain(safe).chain(paths).collect()
}

/// What this start hands an instance already running on its user data folder: its command
/// line, `arguments`, its paths absolute ([`handed`]), its working folder and activation
/// token, its flags for one run, and the cache folder its `--cache-dir` names.
fn hand_off(
    arguments: Vec<OsString>,
    one_run: Vec<OsString>,
    folders: &Folders,
) -> instance::HandOff {
    let named = matches!(folders.cache_chosen(), folders::CacheChosen::Flag(_));
    instance::HandOff {
        arguments,
        folder: std::env::current_dir().unwrap_or_default(),
        token: instance::Token::from_environment(),
        one_run,
        cache: named.then(|| folders.cache().to_owned()),
    }
}

/// The instance's answer to each second start on its folder `folder`, whose cache folder is
/// `cache`: one with flags for one run refused, the window's alert saying so; any other's
/// paths, taken from its working folder, posted to the window to open, each taken logged
/// under `control` with when it arrived after `began`, this start's beginning, for the
/// switch test to read the gaps between them (decision 89).
fn hand_offs(
    post: instance::Post,
    cache: PathBuf,
    folder: PathBuf,
    began: Instant,
) -> instance::Handler {
    std::sync::Arc::new(move |hand_off| {
        let token = hand_off.token.clone();
        if let Some(flags) = instance::refused(&hand_off, &cache) {
            let words = instance::refused_words(&folder, &flags);
            tracing::debug!(target: "control", "a second start refused: {words}");
            // Refused whether or not the window can still say so.
            post.refuse(flags, token);
            return instance::Answer::Refused(words);
        }
        match arguments_in(hand_off.arguments, Some(&hand_off.folder)) {
            Ok(given) => {
                let count = given.paths.len();
                // When it arrived is when it joined the window's queue, in that queue's order.
                if let Some(at) = post.open(given.paths, token) {
                    let line = taken_line(count, at.saturating_duration_since(began));
                    tracing::debug!(target: "control", "{line}");
                    instance::Answer::Taken
                } else {
                    instance::Answer::Refused(instance::closing_words(&folder))
                }
            }
            Err(error) => instance::Answer::Refused(error),
        }
    })
}

/// The `control` line of a hand-off taken: its `count` of paths and when it arrived, `after` the
/// start, to the tenth of a millisecond, as the log's own times.
fn taken_line(count: usize, after: Duration) -> String {
    let arrived = after.as_secs_f64();
    let noun = if count == 1 { "path" } else { "paths" };
    format!("hand-off taken: {count} {noun}, arrived: {arrived:.4} s")
}

/// The folders `folders` holds that an environment variable chose, `APERTRUST_USER_DATA_DIR`
/// or `APERTRUST_CACHE_DIR`, as their flags with the folders found, absolute, for a
/// restart: one a flag chose is among the flags already, and the platform's is found again.
fn carried(folders: Option<&Folders>) -> Vec<OsString> {
    let Some(folders) = folders else {
        return Vec::new();
    };
    let mut flags = Vec::new();
    if folders.chosen() == folders::Chosen::Variable {
        flags.extend([folders::FLAGS[0].into(), folders.user_data().into()]);
    }
    if folders.cache_chosen() == folders::CacheChosen::Variable {
        flags.extend([folders::CACHE_FLAGS[0].into(), folders.cache().into()]);
    }
    flags
}

/// What `main` hands the app of how it starts: whether it reopens what was open last, its
/// restart, what it opens its graphics device with, which decides what the window says
/// (decision 82), and the second starts' hand-offs (decision 89).
struct Launch {
    reopen_last: bool,
    restart: restart::Restart,
    run: recovery::Run,
    marker: recovery::Pending,
    /// What second starts hand the instance, none where this start holds no instance lock
    /// (decision 89).
    hand_offs: Option<instance::Inbox>,
    /// When this start began, which its own command line's paths count as arriving at.
    began: Instant,
}

/// eframe's winit application, run with the engine's [`SubmitGate`] held while any of its
/// callbacks runs. eframe reconfigures the window's surface on the UI thread, as the
/// window resizes, as a resize ends and when a frame finds the surface out of date, and
/// wgpu-core 30.0.1 fails a reconfigure during which another thread submits, a failure
/// that aborted the app inside winit's resize callback. The
/// engine thread holds the gate round each submission, so the two never overlap. They
/// take turns: a submission waits for the callback under way, however long it runs, so a
/// callback that runs a loop of its own, a modal one included, keeps the engine from
/// submitting until it returns; a callback waits for a submission asked for before it,
/// and a reconfigure inside it then waits for the GPU to finish everything submitted, a
/// render's work. On every platform, since every reconfigure is inside one of these.
///
/// The dialogs' windows are the host's, beside eframe's (decision 41): their events,
/// AccessKit requests and repaints go to the host, never to eframe, and after each of
/// eframe's callbacks the host makes or closes a dialog asked for, all with the gate held.
struct Gated<'a> {
    app: eframe::EframeWinitApplication<'a>,
    gate: SubmitGate,
    host: dialog_host::Host,
}

impl ApplicationHandler<eframe::UserEvent> for Gated<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let _held = self.gate.hold();
        self.app.resumed(event_loop);
        self.host.run(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let _held = self.gate.hold();
        if self.host.owns(window) {
            self.host.window_event(event_loop, window, &event);
        } else {
            self.app.window_event(event_loop, window, event);
        }
        self.host.run(event_loop);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        let _held = self.gate.hold();
        self.app.new_events(event_loop, cause);
        self.host.run(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: eframe::UserEvent) {
        let _held = self.gate.hold();
        if let Some(event) = self.host.user_event(event) {
            self.app.user_event(event_loop, event);
        }
        self.host.run(event_loop);
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, device: DeviceId, event: DeviceEvent) {
        let _held = self.gate.hold();
        self.app.device_event(event_loop, device, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let _held = self.gate.hold();
        self.app.about_to_wait(event_loop);
        self.host.run(event_loop);
        // eframe has set when the loop wakes for its windows; the dialog's may come first.
        self.host.wait(event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        let _held = self.gate.hold();
        self.app.suspended(event_loop);
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        let _held = self.gate.hold();
        self.host.exiting();
        self.app.exiting(event_loop);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        let _held = self.gate.hold();
        self.app.memory_warning(event_loop);
    }
}

/// The app's name, never translated: the window's title, Apertrust Nightly for a
/// development build. On macOS the app menu's comes from `Info.plist`, which the build
/// embeds in the binary (`build.rs`).
const APP_NAME: &str = apertrust_base::program!().app_name();
/// The app's id, its desktop file's name on Linux, where a Wayland compositor finds the
/// window's icon and name through it (packaging/linux); a development build's ends in
/// `.Nightly`.
const APP_ID: &str = apertrust_base::program!().app_id();

/// The smallest size the shell takes, in logical pixels; its size at first start is
/// `window.size`'s default. The width grows where the Toolbar needs more ([`window_min`]).
const WINDOW_MIN: [f32; 2] = [960.0, 600.0];

/// The main window's least inner size, in logical pixels: [`WINDOW_MIN`], wider where the
/// Toolbar's least width, `least` points at the interface size `zoom`, needs more, so it
/// never folds a part or loses its empty panel (decision 92, `Toolbar::least_width`).
fn window_min(least: Option<f32>, zoom: f32) -> [f32; 2] {
    let width = least.map_or(0.0, |least| (least * zoom).ceil());
    [WINDOW_MIN[0].max(width), WINDOW_MIN[1]]
}

/// The PCI vendor id of NVIDIA's adapters, as wgpu's `AdapterInfo::vendor` gives it.
const NVIDIA: u32 = 0x10de;

/// The present mode the main window takes in place of egui-wgpu's FIFO, where it needs
/// one: on Wayland, drawn by an adapter of `vendor` NVIDIA's, Mailbox where the surface has
/// it (wgpu's `AutoNoVsync` falls back to FIFO where it has neither it nor Immediate).
/// NVIDIA's Vulkan driver gives each FIFO frame a commit-timing target and a FIFO barrier,
/// and after the window has gone undrawn for a while, covered or with the screen blanked,
/// it sets that target minutes ahead: the compositor holds the frame, and with it the frame
/// callback winit waits for before its next `RedrawRequested`, so the window stops drawing
/// until killed (#774). Mailbox frames carry neither, and winit still paces the window's
/// frames by the frame callback.
fn present_mode(wayland: bool, vendor: u32) -> Option<egui_wgpu::wgpu::PresentMode> {
    (wayland && vendor == NVIDIA).then_some(egui_wgpu::wgpu::PresentMode::AutoNoVsync)
}

/// The inner size, in logical pixels, a main window `inner` large is given as its least
/// size becomes `least`: as wide as that where it is narrower, its height kept; None where
/// it is wide enough, so it is never made smaller.
fn widened(inner: [f32; 2], least: [f32; 2]) -> Option<[f32; 2]> {
    (inner[0] < least[0]).then_some([least[0], inner[1]])
}

/// The main window's least size as last set, in logical pixels ([`window_min`]), and
/// whether its width is still to be checked against it ([`widened`]): X11 and Wayland
/// never resize a window to a new least size themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct WindowMin {
    least: Option<[f32; 2]>,
    unchecked: bool,
}

impl WindowMin {
    /// Takes `least` as the least size; whether it changed, to be set on the window again,
    /// its width then checked.
    fn set(&mut self, least: [f32; 2]) -> bool {
        let changed = self.least.replace(least) != Some(least);
        self.unchecked |= changed;
        changed
    }

    /// The size a window `inner` large is widened to as its width is checked, once: never
    /// before it shows or while it still has the start window's size (`settling`), nor while
    /// it is maximised or full screen or about to be (`whole`), whose sizes are not its own,
    /// the check then left for a later frame.
    fn check(&mut self, inner: [f32; 2], settling: bool, whole: bool) -> Option<[f32; 2]> {
        if !self.unchecked || settling || whole {
            return None;
        }
        self.unchecked = false;
        widened(inner, self.least?)
    }
}

/// On macOS and Windows the window is moved where it was once it exists ([`place`]), and
/// only then maximised, since moving resets it, as egui-winit's `WindowSettings` does for
/// eframe's own persistence; Linux's window managers place it from the builder.
const PLACE_AFTER_CREATION: bool = cfg!(any(target_os = "macos", target_os = "windows"));

/// macOS's zoom is not maximising: egui reads it only when the window opens, so settings
/// neither follow nor restore it there, and the window opens at its last size.
const MAXIMISES: bool = !cfg!(target_os = "macos");

/// The Toolbar is the window's title bar (`docs/gui.md`, The window frame and menus;
/// decision 39). On macOS, built: the content runs to the window's top edge under a title
/// bar that is neither drawn nor titled, and the traffic lights sit in the Toolbar. On
/// Windows and Linux, see [`CAPTION_BUTTONS`].
const OWN_TITLE_BAR: bool = cfg!(target_os = "macos");

/// On Windows and on Linux, X11 and Wayland, the Toolbar is the title bar too, built as
/// decision 39 says: decorations off, so no system draws a title bar; the Toolbar draws
/// minimise, maximise or restore and close at its end, and the window resizes from bands
/// inside its edges ([`RESIZE_BAND`]). Moves, resizes and the window menu are the
/// system's: on Windows winit keeps the styles Aero Snap and Win+arrows need, and the
/// window keeps its shadow ([`frame_shadow`]). Use the system's title bar
/// (`window.system_title_bar`) gives the window the system's decorations back there, at
/// start and live ([`Shell::draws_frame`]).
const CAPTION_BUTTONS: bool = cfg!(any(target_os = "linux", target_os = "windows"));

/// The style of the caption buttons the app draws ([`CAPTION_BUTTONS`]), on the Toolbar,
/// a dialog's frame and the start window's: libadwaita's round ones on Linux, every
/// desktop alike, Windows 11's elsewhere (`docs/gui.md`, Windows' and Linux's frames).
pub(crate) const CAPTION_STYLE: CaptionStyle = if cfg!(target_os = "linux") {
    CaptionStyle::Linux
} else {
    CaptionStyle::Windows
};

/// The width of the bands inside the window's edges that resize it where the app draws
/// its own frame ([`CAPTION_BUTTONS`]), in points; a corner where two meet.
const RESIZE_BAND: f32 = 6.0;

/// The room the Mac's window buttons take where AppKit puts them in its 28-point title
/// bar, in the window system's points, for when they cannot be measured: the zoom
/// button ends about 70 points from the window's edge.
const BUTTONS_ROOM: f32 = 78.0;

/// The desktop Linux runs, as `XDG_CURRENT_DESKTOP` names it ("KDE", "ubuntu:GNOME"); none
/// elsewhere, or where it is not set.
fn linux_desktop() -> Option<String> {
    if cfg!(target_os = "linux") {
        std::env::var("XDG_CURRENT_DESKTOP").ok()
    } else {
        None
    }
}

/// The window's title: the app's name, and where the user data folder `user_data` is
/// another than the platform's, `platform`, compared by canonical path, that folder's name
/// after a dash, "Apertrust — work" (decision 89).
fn window_title(user_data: Option<&Path>, platform: Option<&Path>) -> String {
    let default =
        |folder: &&Path| platform.is_some_and(|platform| instance::same_folder(folder, platform));
    match user_data
        .filter(|folder| !default(folder))
        .and_then(Path::file_name)
    {
        Some(name) => format!("{APP_NAME} — {}", name.to_string_lossy()),
        None => APP_NAME.to_owned(),
    }
}

/// The window as it last stood: its size, its position where the platform lets an app
/// place it (Wayland does not), and maximised or not. Full screen is not restored. The
/// window is created at the interface's scale of 1, so a position in logical pixels is
/// its pixels over its scale factor. Its title is kept where it is not drawn, for
/// Mission Control, the Window menu and screen readers, `title` ([`window_title`]). As the
/// start window (`start`), the size `placement` holds, `start_placement`'s, and neither
/// resized nor maximised. On Windows and Linux it has the system's decorations where
/// `system_title_bar` says (`window.system_title_bar`), none otherwise.
fn window(
    placement: &settings::Window,
    start: bool,
    title: &str,
    system_title_bar: bool,
) -> egui::ViewportBuilder {
    let size = inner_size(placement, start);
    let viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id(APP_ID)
        .with_icon(icon());
    let viewport = if start {
        viewport
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size)
            .with_resizable(false)
            .with_maximize_button(false)
    } else {
        viewport
            .with_inner_size(size)
            .with_min_inner_size(WINDOW_MIN)
            .with_maximized(MAXIMISES && !PLACE_AFTER_CREATION && placement.maximized)
    };
    let viewport = if OWN_TITLE_BAR {
        viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_titlebar_buttons_shown(true)
    } else if CAPTION_BUTTONS {
        viewport.with_decorations(system_title_bar)
    } else {
        viewport
    };
    match placement.position {
        Some(at) => viewport.with_position(egui::Pos2::from(at.pixels) / at.scale_factor),
        None => viewport,
    }
}

/// The inner size, in logical pixels, the window is made at from `placement`: the start
/// window's as it is (`start`), the main window's never under [`WINDOW_MIN`].
fn inner_size(placement: &settings::Window, start: bool) -> [f32; 2] {
    let size = placement
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    if start {
        size
    } else {
        [size[0].max(WINDOW_MIN[0]), size[1].max(WINDOW_MIN[1])]
    }
}

/// The inner size, in logical pixels, the window made at `size` is given once it exists on
/// macOS (`mac`): at most the largest monitor's size in points, the largest width and the
/// largest height taken apart, as eframe caps it as it makes the window; the main window's
/// never under [`WINDOW_MIN`], the start window's as it is (`start`). On macOS a window
/// created at about the screen's visible size came back 20 points smaller (1450 by 848 of
/// 1470 by 868, on a screen of 1470 by 956); setting its size again once it exists keeps
/// it. None elsewhere, where the window keeps the size it is made at, and where no monitor
/// is known.
fn size_on_screen(
    size: [f32; 2],
    start: bool,
    monitors: &[Monitor],
    mac: bool,
) -> Option<[f32; 2]> {
    if !mac || monitors.is_empty() {
        return None;
    }
    let largest = monitors
        .iter()
        .map(|m| m.points().size())
        .fold(egui::Vec2::ZERO, egui::Vec2::max);
    let size = egui::Vec2::from(size).min(largest);
    let size = if start {
        size
    } else {
        size.max(egui::Vec2::from(WINDOW_MIN))
    };
    Some([size.x, size.y])
}

/// Gives the frameless window on Windows the system's drop shadow and border, which winit
/// leaves off without decorations; Windows 11 rounds its corners with them. Elsewhere the
/// system or the compositor draws them.
fn frame_shadow(window: &egui_winit::winit::window::Window) {
    #[cfg(target_os = "windows")]
    {
        use egui_winit::winit::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(true);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

/// The main window's shadow on Wayland as `apertrust-display` draws it (decision 39): the
/// hosted dialogs' card's ([`dialog_host::card_shadow`]) in theme `t`, in its margin, in the
/// window's logical pixels at the interface's `zoom`.
fn window_shadow(t: &Theme, zoom: f32) -> apertrust_display::Shadow {
    let shadow = dialog_host::card_shadow(t);
    apertrust_display::Shadow {
        margin: dialog_host::MARGIN * zoom,
        offset: shadow.offset.map(|offset| f32::from(offset) * zoom),
        blur: f32::from(shadow.blur) * zoom,
        spread: f32::from(shadow.spread) * zoom,
        color: shadow.color.to_array(),
    }
}

/// Moves the new window, not yet shown, where `placement` says, on a monitor that is still
/// there ([`on_screen`]), then maximises it if it was, on macOS and Windows: there winit
/// would place it on the monitor it is created on, with that monitor's scale factor. On
/// macOS it is given its size again first ([`size_on_screen`]), the start window's as
/// `start` says, since one created at about the screen's visible size came back 20 points
/// smaller.
fn place(window: &egui_winit::winit::window::Window, placement: &settings::Window, start: bool) {
    use egui_winit::winit::dpi::LogicalSize;
    if !PLACE_AFTER_CREATION {
        return;
    }
    if let Some(position) = placement.position {
        let size = placement
            .size
            .unwrap_or(settings::registry::WINDOW_SIZE.default());
        let monitors = monitors(window);
        if let Some(spot) = on_screen(&position, size, &monitors, cfg!(target_os = "macos")) {
            let inner = inner_size(placement, start);
            let mac = cfg!(target_os = "macos");
            if let Some([width, height]) = size_on_screen(inner, start, &monitors, mac) {
                let size = LogicalSize::new(f64::from(width), f64::from(height));
                let _ = window.request_inner_size(size);
            }
            move_to(window, spot);
        }
    }
    if MAXIMISES && placement.maximized {
        egui_winit::set_maximized(window, true);
    }
}

/// Where the start window stands at the interface's `scale` (`docs/gui.md`, The start
/// window): its size, in logical pixels, centred on `main`, the main window's last normal
/// placement, where that has a position; never maximised.
fn start_placement(main: &settings::Window, scale: f32) -> settings::Window {
    let size = (start::SIZE * scale).round();
    let kept = main
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    let kept = egui::Vec2::from(kept).max(egui::Vec2::from(WINDOW_MIN));
    let position = main.position.map(|at| {
        let offset = (kept - size) / 2.0 * at.scale_factor;
        settings::Position {
            pixels: [
                (at.pixels[0] + offset.x).round(),
                (at.pixels[1] + offset.y).round(),
            ],
            scale_factor: at.scale_factor,
        }
    });
    settings::Window {
        size: Some([size.x, size.y]),
        position,
        maximized: false,
    }
}

/// Gives the window it shows the start window's placement or the main window's, as `start`
/// says: its size, its least and greatest sizes and whether it resizes and maximises;
/// then its place, where `placement` has one on a monitor still there (Wayland places
/// none); and, for the main window, maximised if it was. The size, the resizing, the
/// buttons and the maximising go through `ctx`'s viewport commands, in that order, never
/// to winit directly: on Wayland winit applies a size at once and sends no `Resized`, so
/// eframe would keep drawing into a surface of the old size, which the compositor then
/// shrinks or stretches into the window; eframe resizes the surface for a size its
/// commands change (egui issue 4196). The resizing follows the size, since a window made
/// fixed in size on Wayland takes its size as it stands then as its least and greatest.
/// The least and greatest sizes go to winit directly, in logical pixels, which follow the
/// monitor's scale where the commands' physical pixels would not.
fn reshape(
    ctx: &egui::Context,
    window: &egui_winit::winit::window::Window,
    placement: &settings::Window,
    start: bool,
) {
    use egui::ViewportCommand;
    use egui_winit::winit::dpi::LogicalSize;
    let [width, height] = placement
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    let logical = |[width, height]: [f32; 2]| LogicalSize::new(f64::from(width), f64::from(height));
    // Logical pixels as egui's points, which the interface's scale enlarges.
    let resize = |size: [f32; 2]| {
        let points = egui::Vec2::from(size) / ctx.zoom_factor();
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(points));
    };
    window.set_min_inner_size(None::<LogicalSize<f64>>);
    window.set_max_inner_size(None::<LogicalSize<f64>>);
    if start {
        let size = logical([width, height]);
        resize([width, height]);
        window.set_min_inner_size(Some(size));
        window.set_max_inner_size(Some(size));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(ViewportCommand::EnableButtons {
            close: true,
            minimized: true,
            maximize: false,
        });
    } else {
        // On macOS at most the largest monitor's, so a first run's default size, larger
        // than a laptop's screen, never runs past its edge and is kept.
        let size = inner_size(placement, false);
        let mac = cfg!(target_os = "macos");
        let size = size_on_screen(size, false, &monitors(window), mac).unwrap_or(size);
        resize(size);
        window.set_min_inner_size(Some(logical(WINDOW_MIN)));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
        ctx.send_viewport_cmd(ViewportCommand::EnableButtons {
            close: true,
            minimized: true,
            maximize: true,
        });
    }
    if let Some(position) = placement.position {
        let monitors = monitors(window);
        let mac = cfg!(target_os = "macos");
        if let Some(spot) = on_screen(&position, [width, height], &monitors, mac) {
            move_to(window, spot);
        }
    }
    if !start && MAXIMISES && placement.maximized {
        // After the size, which would otherwise undo it.
        ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
    }
}

/// `placement` with a place where it has none, as on the first run: centred on the monitor
/// `window` is on ([`centred`]), so the main window, larger than the start window it
/// follows, never reaches past the screen's edge. Unchanged where it has a place, or no
/// monitor is known.
fn placed_on_monitor(
    window: &egui_winit::winit::window::Window,
    placement: settings::Window,
) -> settings::Window {
    if placement.position.is_some() {
        return placement;
    }
    let Some(handle) = window.current_monitor() else {
        return placement;
    };
    let monitor = Monitor {
        rect: egui::Rect::from_min_size(
            egui::pos2(handle.position().x as f32, handle.position().y as f32),
            egui::vec2(handle.size().width as f32, handle.size().height as f32),
        ),
        scale_factor: handle.scale_factor() as f32,
        primary: false,
    };
    let size = placement
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    settings::Window {
        position: Some(centred(&monitor, size)),
        ..placement
    }
}

/// Where a window of `size` logical pixels stands centred on `monitor`, its corner never
/// above or left of the monitor's.
fn centred(monitor: &Monitor, size: [f32; 2]) -> settings::Position {
    let size = egui::Vec2::from(size).max(egui::Vec2::from(WINDOW_MIN)) * monitor.scale_factor;
    let room = (monitor.rect.size() - size).max(egui::Vec2::ZERO);
    let at = monitor.rect.min + room / 2.0;
    settings::Position {
        pixels: [at.x.round(), at.y.round()],
        scale_factor: monitor.scale_factor,
    }
}

/// The monitors there are now, as `window`'s platform reports them.
fn monitors(window: &egui_winit::winit::window::Window) -> Vec<Monitor> {
    let primary = window.primary_monitor();
    window
        .available_monitors()
        .map(|m| Monitor {
            rect: egui::Rect::from_min_size(
                egui::pos2(m.position().x as f32, m.position().y as f32),
                egui::vec2(m.size().width as f32, m.size().height as f32),
            ),
            scale_factor: m.scale_factor() as f32,
            primary: primary.as_ref() == Some(&m),
        })
        .collect()
}

/// Puts `window`'s corner at `spot`, the main window's or a dialog's.
fn move_to(window: &egui_winit::winit::window::Window, spot: Spot) {
    use egui_winit::winit::dpi::{LogicalPosition, PhysicalPosition};
    match spot {
        Spot::Points(at) => window.set_outer_position(LogicalPosition::new(at.x, at.y)),
        Spot::Pixels(at) => window.set_outer_position(PhysicalPosition::new(at.x, at.y)),
    }
}

/// A monitor, as winit reports it: its rectangle in physical pixels and its scale factor.
struct Monitor {
    rect: egui::Rect,
    scale_factor: f32,
    primary: bool,
}

impl Monitor {
    /// Its rectangle in points, as macOS places windows.
    fn points(&self) -> egui::Rect {
        self.rect / self.scale_factor
    }
}

/// Where to put a window's corner, in the unit its platform places windows in.
#[derive(Debug, PartialEq)]
enum Spot {
    Points(egui::Pos2),
    Pixels(egui::Pos2),
}

/// Where a window of `size` logical pixels saved at `position` goes on the `monitors` there
/// are now, as egui-winit's `WindowSettings` does it. On macOS, in points, or nowhere when
/// no monitor holds it, as when the one it was on is unplugged. On Windows, in pixels, kept
/// on the monitor it overlaps most (or the primary one), its title bar included, so it never
/// opens out of sight.
fn on_screen(
    position: &settings::Position,
    size: [f32; 2],
    monitors: &[Monitor],
    mac: bool,
) -> Option<Spot> {
    let pixels = egui::Pos2::from(position.pixels);
    if mac {
        let points = pixels / position.scale_factor;
        return monitors
            .iter()
            .any(|m| m.points().contains(points))
            .then_some(Spot::Points(points));
    }
    let size = egui::Vec2::from(size);
    // Apart in both directions, two rectangles meet in one of positive area.
    let overlap = |m: &Monitor| {
        let window = egui::Rect::from_min_size(pixels, size * m.scale_factor);
        let both = window.intersect(m.rect);
        if both.is_positive() { both.area() } else { 0.0 }
    };
    let monitor = monitors
        .iter()
        .filter(|m| overlap(m) > 0.0)
        .max_by(|a, b| overlap(a).total_cmp(&overlap(b)))
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or(monitors.first())?;
    // Windows 10 and 11 draw a title bar of 32 points.
    let window = (size + egui::vec2(0.0, 32.0)) * monitor.scale_factor;
    let room = (monitor.rect.size() - window).max(egui::Vec2::ZERO);
    let rect = monitor.rect;
    Some(Spot::Pixels(pixels.clamp(rect.min, rect.min + room)))
}

/// The window's icon, in place of egui's (`assets/icons`): on a Mac eframe makes it the
/// Dock icon, so it is the macOS plate there, the Windows icon on Windows and the Linux
/// icon elsewhere.
fn icon() -> egui::IconData {
    #[cfg(target_os = "macos")]
    let png = include_bytes!("../assets/icons/png/macos/AppIcon.iconset/icon_512x512.png");
    #[cfg(windows)]
    let png = include_bytes!("../assets/icons/png/windows/apertrust-256.png");
    #[cfg(not(any(target_os = "macos", windows)))]
    let png = include_bytes!(
        "../assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.png"
    );
    eframe::icon_data::from_png_bytes(png).expect("the bundled icon is a valid PNG")
}

/// The language the environment asks for, as Unix sets it (`uk_UA.UTF-8`), or British
/// English: the interface's until the user chooses one in Settings, which keeps it.
fn system_locale() -> Locale {
    let wanted: Vec<String> = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .filter(|value| !value.is_empty())
        .collect();
    Locale::negotiate(
        wanted
            .iter()
            .map(|value| value.split('.').next().unwrap_or_default()),
    )
}

// Each tab a workspace shows has its action, which its click, its key and Tools Panel Tab's
// item run: a tab with none could not be chosen.
const _: () = assert!(ActionId::PANEL_TABS.len() == layout::MOST_TABS);

/// The widths the Tools panel can be dragged to, in points, as the settings schema has
/// them: down to 240 and up to 600; it opens at the theme's 320.
const PANEL_WIDTHS: std::ops::RangeInclusive<f32> = settings::registry::TOOLS_PANEL_WIDTH.range();

/// The widths the Tools panel may take in a window `window` points wide: [`PANEL_WIDTHS`],
/// but never more than half the window, so the photo keeps the other half, and never less
/// than the narrowest, where half is less: how the shell gives way below 960 points is
/// still to be designed (decision 39).
fn panel_widths(window: f32) -> std::ops::RangeInclusive<f32> {
    let (least, most) = (*PANEL_WIDTHS.start(), *PANEL_WIDTHS.end());
    least..=most.min((window / 2.0).floor()).max(least)
}

/// Whether the Settings dialog offers `locale`: the pseudo-locale is for checking layouts,
/// so only `debug` builds have it, and a release build that reads it uses the system's
/// language.
fn offered(locale: Locale, debug: bool) -> bool {
    locale != Locale::Pseudo || debug
}

struct App {
    session: Session,
    /// What the session's events have reported (`mirror.rs`, `docs/gui.md`, A frame).
    mirror: Mirror,
    /// What the session has been told of the photo area's size and the view, which the
    /// zoom's retained centre follows ([`ViewSync`]).
    view_sync: ViewSync,
    /// The window's size at the last frame, in points, to tell when it is resizing.
    window_size: egui::Vec2,
    /// The Tools panel's width at the last frame, in points, to tell when its edge moves.
    panel_width: f32,
    /// The Browser's place and lines at the last frame, to tell when it moves.
    browser_lines: (BrowserPosition, usize),
    shell: Shell,
    /// Each tool section's open state and tab.
    panels: Panels,
    /// Whether tagging the window's colour space failed, reported once.
    tag_failed: bool,
    /// The present mode the window is still to take ([`present_mode`]), at its first frame.
    present_mode: Option<egui_wgpu::wgpu::PresentMode>,
    /// The window's frame times under `-d perf` ([`App::time_frame`]).
    frame_times: frame_times::FrameTimes,
    /// Whether placing the window's buttons in the Toolbar failed, reported once.
    buttons_failed: bool,
    /// Whether drawing the window's shadow on Wayland failed, reported once.
    shadow_failed: bool,
    /// Whether the last frame handed a window move to the system, whose release egui
    /// may then never see ([`release_after_drag`]).
    handed_off: bool,
    /// Which way a press in the bands inside the window's edges resizes it, taken from
    /// egui's input before the frame ([`resize_press`]) and sent in it.
    resize: Option<egui::ResizeDirection>,
    /// Writes the shell's settings once they stand still, and on exit.
    keeper: Keeper,
    /// The Mac's menu bar (decision 39); none elsewhere, nor where muda failed.
    menus: Option<menus::NativeMenus>,
    /// The open dialog's answer on its way, while it asks.
    asking: Option<dialogs::Asking>,
    /// What was dropped onto the window, while it is looked at (`dropped`).
    drops: dropped::Drops,
    /// The files the system asked the app to open, Finder's, and the paths its command line
    /// or a second start's gave, while they are looked at.
    opened: dropped::Drops,
    /// What second starts on the user data folder hand this instance, none where it holds
    /// no instance lock (decision 89).
    hand_offs: Option<instance::Inbox>,
    /// The command line's paths and the hand-offs, joined into opens: none opens before the
    /// window shows, and on Windows those coming within 500 ms of each other open together.
    join: instance::Join,
    /// The refused starts whose alerts wait, each its flags and token: for the window to
    /// show, or for the alert up before it to go (decision 89).
    refusals: VecDeque<(Vec<OsString>, instance::Token)>,
    /// The token of the latest hand-off taken before the window showed that has one, which
    /// brings it forward once it has ([`keep_forward`]).
    forward: Option<instance::Token>,
    /// The Pictures folder, where the open dialog starts with no photo open; read once.
    pictures: Option<PathBuf>,
    /// The dialogs' windows (decision 41).
    dialogs: dialog_host::AppDialogs,
    /// The jobs as the spinner and the jobs window draw them, rebuilt each frame.
    jobs_view: Vec<apertrust_ui::components::Job>,
    /// The person's folders and name, which the export's variables give; read once.
    places: Places,
    /// Export Again, between its preview and the answer to its question.
    again: export_again::Again,
    /// The Export tool, which lives as long as the shell: its rows, and the session's
    /// answers to its previews.
    export: export::Export,
    /// When the session is asked for the Export tool's preview ([`App::preview_export`]).
    export_previews: export::Previews,
    /// The Metadata tool, its view and its presets (decision 110).
    metadata: metadata::Metadata,
    /// The Export tool's folder button, while whether its path is a folder is asked of the
    /// disk before the folder dialog opens.
    export_folder: export::folder::Looking,
    /// An import's destination opening and the subfolder to choose once it has, over
    /// several subfolders ([`destination_opened`]).
    choose_after: Option<(PathBuf, PathBuf)>,
    /// Where the Import tool's folder chooser starts, as the disk says (`task::Asked::ChooseFolder`).
    import_folder: export::folder::Looking,
    /// The open flag of the task window open now ([`task::TaskWindow::open`]).
    task_open: std::rc::Rc<std::cell::Cell<bool>>,
    /// The open flag of the Import window whose folder chooser is being looked for or asks.
    import_asker: Option<std::rc::Rc<std::cell::Cell<bool>>>,
    /// The photo Discard History was asked for, until its question is answered.
    discarding: Option<alerts::Discarding>,
    /// The tool and preset Update or Delete asked about, until its alert is answered.
    preset_asked: Option<(&'static str, String)>,
    /// Whether Quit waits for the open dialog's answer ([`hold_for_panel`]).
    quit_held: bool,
    /// The alert asked and not yet answered (`docs/gui.md`, Dialogs and alerts).
    alerts: alerts::Alerts,
    /// Whether Quit or Close Window asks about the jobs running, and what a yes does.
    quit: alerts::Guard,
    /// Quit is to run again before the next frame: the quit alert was answered yes, or
    /// could not be shown.
    quit_again: bool,
    /// The texture of the mirror's picture of a photo opening, with its generation
    /// (decision 77).
    picture: Option<(u64, egui::TextureHandle)>,
    /// That picture fading out over the photo's first live frame, its texture taken from
    /// `picture` (decision 77).
    fade: Option<fade::Fade>,
    /// What the colour picker's live region reads out (decision 79).
    said: pickers::Said,
    /// The Browser's thumbnails as textures, made of what the mirror holds.
    thumbnails: thumbnails::Textures,
    /// The thumbnails asked for of the photos in the Browser's sight.
    thumbnails_asked: thumbnails::Asking,
    /// The session's log kept in memory, while Settings says so, for the log window.
    kept: apertrust_base::log::Kept,
    /// The log window's save dialog, while it asks.
    saving: Option<dialogs::Saving>,
    /// When the session started, to the minute, which names a saved log.
    started: apertrust_export::variables::DateTime,
    /// The Downloads folder, where the log's save dialog first opens; read once.
    downloads: Option<PathBuf>,
    /// The disk cache's limit the session was last given, sent again as its settings
    /// change it (decision 76).
    cache_limit: Limit,
    /// From which size a photo with no edit shows a render of its raw, as the session was
    /// last given it.
    raw_thumbnails: RawThumbnails,
    /// The folders the trees the session last watched the cards against resolve to, sent
    /// again as they change (decision 85).
    cards_watched: Option<Vec<PathBuf>>,
    /// Whether the main window had the focus at the last frame.
    focused: bool,
    /// The number of the open photo the last frame saw ([`PhotoState::open`]), so a drag
    /// ends as it changes ([`let_go_on_switch`]).
    open_seen: Option<u64>,
    /// The folders the app started with, which Settings › Storage shows.
    storage_folders: storage::Folders,
    /// What Settings › Storage was last handed, so it is handed again only when it changes.
    storage_shown: storage::View,
    /// What Settings › Processing's Hardware acceleration group is handed: the adapter in
    /// use, how to list the others, and the values this run started with.
    hardware: hardware::Running,
    /// Restart now, once asked: the app quits, and `main` starts it again (decision 82).
    restart: restart::Restart,
    /// What the window says after a start that did not finish, until a button is pressed.
    notice: Option<recovery::Notice>,
    /// Whether Keep was pressed while `--conf` sets the graphics card or API, which then
    /// cannot change: the notice stays, saying why.
    notice_held: bool,
    /// A status message the Viewer says over the photo, with the time it came, for
    /// [`STATUS_FOR`] seconds: a style created ([`App::create_style`]), an edit copied
    /// ([`App::copy_edit`]).
    status: Option<(String, f64)>,
    /// The notice over the photo as a batch on several photos ends (decision 109), the batch
    /// its Undo takes back while the batch stands, and the time it came, for
    /// [`STATUS_FOR`] seconds.
    batch_notice: Option<(String, Option<BatchId>, f64)>,
    /// This run's start marker, removed once a frame has been drawn into the window.
    marker: recovery::Pending,
    /// What was open last, while it reopens at the start ([`reopened`]).
    reopening: Option<Reopening>,
    /// The photo last active in each folder this run, and the one the folder changed to
    /// waits to open ([`Remembered`]).
    remembered: Remembered,
    /// The number of Edit's Invert Selection or Select Unedited that closed the active
    /// photo, whose new selection's first photo opens once the session tells it
    /// ([`selection::open_first`]).
    opening_first: Option<selection::Waiting>,
    /// The main window as the start window, with nothing open (`docs/gui.md`, The start
    /// window).
    start: start::Window,
    /// The main window's least size as last set, and whether its width is still to be
    /// checked against it; unset until set, and again once the start window has set its own.
    window_min: WindowMin,
    /// The extent of the photo last live, which places the next photo's picture at a zoom
    /// carried past Fit until that photo's values come ([`photo_room`]).
    extent_before: Option<[u32; 2]>,
}

/// What the Toolbar asked for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum FromToolbar {
    /// A registry action, from its button.
    Action(ActionId),
    /// The toolbar menu, asked for anywhere on the Toolbar (decision 92).
    Menu(ToolbarAsked),
    /// Something of the window's, from the panel's empty areas where it is the title bar.
    Window(TitleBar),
    /// The jobs spinner was pressed: the jobs window opens, or comes to the front.
    Jobs,
    /// The save warning was pressed: why the edit is not saved shows, with Try Again.
    NotSaved,
    /// A cursor chosen in the cursors' well, by its face or its line in its group's list,
    /// as its action's `on` chooses it.
    Cursor(cursors::Cursor),
    /// The chosen cursor's face pressed again: a picker cursor's turns its picker off.
    CursorAgain(cursors::Cursor),
    /// What was done to the Toolbar while it is customised (decision 92).
    Edit(ToolbarEdit),
}

/// Where the toolbar menu was asked for (decision 92): the item it was asked on, by its id
/// in the workspace's list, none on the empty areas or a part with no words; where it hangs
/// from, the pointer or under the button its keys were pressed on; and that button, which the
/// focus goes back to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ToolbarAsked {
    item: Option<&'static str>,
    at: egui::Pos2,
    opener: Option<egui::Id>,
}

/// What the Toolbar's empty areas, and its caption buttons where it draws them, ask of
/// the window where the panel is its title bar. Close is the Quit action's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TitleBar {
    Move,
    DoubleClick,
    /// A right-click on the start window's strip or the Toolbar's menu button: the window's
    /// menu, where the system has one. The rest of the Toolbar's right-click is the toolbar
    /// menu's (decision 92).
    Menu,
    Minimise,
    MaximiseOrRestore,
}

/// What the window's platform does for the Toolbar's gestures, through
/// `apertrust-display`; the tests stand in for it.
trait WindowControl {
    /// What a double-click on a title bar does, by the system's setting.
    fn double_click(&self) -> DoubleClick;
    /// Zooms the window, or returns it to its size before, where the platform does it
    /// itself; false where egui's `Maximized` does it.
    fn zoom(&mut self) -> bool;
    /// Starts moving the window with the pointer where the platform does it itself;
    /// false where egui's `StartDrag` does it.
    fn drag(&mut self) -> bool;
    /// Opens the window's menu at `at`, in physical pixels from the window's top left,
    /// where the system has one: the compositor's on Wayland, none on X11 or macOS.
    fn menu(&mut self, at: egui::Pos2);
}

/// The window's platform, as the app runs on it.
struct System<'a> {
    frame: &'a eframe::Frame,
    /// Whether a move was handed to the system, which may keep the press's release
    /// from egui ([`release_after_drag`]).
    handed_off: bool,
}

impl WindowControl for System<'_> {
    fn double_click(&self) -> DoubleClick {
        apertrust_display::title_bar_double_click()
    }

    fn zoom(&mut self) -> bool {
        match apertrust_display::zoom_window(self.frame) {
            Ok(zooms) => zooms,
            Err(e) => {
                tracing::warn!(target: "gpu", "window zoom left to egui: {e}");
                false
            }
        }
    }

    fn drag(&mut self) -> bool {
        match apertrust_display::start_window_drag(self.frame) {
            Ok(Some(start)) => {
                let (x, y) = start.at;
                tracing::debug!(target: "gpu", "window move: {} at {x:.0},{y:.0}, AppKit in: {}", start.handed, start.current);
                self.handed_off = true;
                true
            }
            Ok(None) => false,
            Err(e) => {
                tracing::warn!(target: "gpu", "window move left to egui: {e}");
                false
            }
        }
    }

    fn menu(&mut self, at: egui::Pos2) {
        use egui_winit::winit::dpi::PhysicalPosition;
        if let Some(window) = self.frame.winit_window() {
            let (x, y) = (f64::from(at.x), f64::from(at.y));
            window.show_window_menu(PhysicalPosition::new(x, y));
        }
    }
}

/// The room the Toolbar keeps at its start for the window's buttons, in egui's points at
/// the interface's scale `zoom`, from where `apertrust-display` left them (`buttons`, in
/// the window system's points, `None` where it could not reach the window): none where
/// the Toolbar is not the title bar; the room measured, whether it placed them or not;
/// and where the window could not be reached, the room AppKit's own title bar gives them
/// where the app draws its own (`own_title_bar`), unless in full screen, so the panel stays
/// the title bar and the window can still be moved.
fn button_room(
    buttons: Option<WindowButtons>,
    zoom: f32,
    full_screen: bool,
    own_title_bar: bool,
) -> Option<f32> {
    match buttons {
        Some(WindowButtons::None) => None,
        Some(WindowButtons::Placed(room) | WindowButtons::Unplaced(room)) => Some(room / zoom),
        None => (own_title_bar && !full_screen).then_some(BUTTONS_ROOM / zoom),
    }
}

/// Gives egui the release of the press a window move was handed off from, if this
/// frame's input has none and egui still holds the button down: the system moves the
/// window and may keep the release from the app, and while egui thinks the button is
/// down it shows no tooltip until the next click.
fn release_after_drag(ctx: &egui::Context, input: &mut egui::RawInput) {
    let primary = egui::PointerButton::Primary;
    let released = input.events.iter().any(|event| {
        matches!(event, egui::Event::PointerButton { button, pressed: false, .. } if *button == primary)
    });
    let (down, at) = ctx.input(|i| (i.pointer.button_down(primary), i.pointer.latest_pos()));
    if let (false, true, Some(pos)) = (released, down, at) {
        let release = egui::Event::PointerButton {
            pos,
            button: primary,
            pressed: false,
            modifiers: ctx.input(|i| i.modifiers),
        };
        input.events.insert(0, release);
    }
}

/// Takes the main window's input away under a modal dialog, so nothing in it reacts: no
/// key, click, scroll or text reaches it, and the pointer is gone, so nothing shows
/// hovered. What the window itself reports, its focus and the modifiers held, stays, as
/// under an alert: a Shift released under the dialog would otherwise stay down for egui
/// once it closes, and make the next click a Shift-click. The pointer goes only with what
/// was taken, since an event each frame would ask for the next one, and the window would
/// draw for ever under the dialog.
fn under_modal(input: &mut egui::RawInput) {
    let events = input.events.len();
    input.events.retain(|event| {
        matches!(
            event,
            egui::Event::WindowFocused(_) | egui::Event::ModifiersChanged(_)
        )
    });
    if input.events.len() < events {
        input.events.push(egui::Event::PointerGone);
    }
    input.hovered_files.clear();
    input.dropped_files.clear();
}

/// Whether the task window that asked for something, by its open flag, is still open: none
/// asked counts as open.
fn asker_open(asker: Option<&std::rc::Rc<std::cell::Cell<bool>>>) -> bool {
    asker.is_none_or(|open| open.get())
}

/// Whether a press on the main window, or its taking the focus, brings the window over it
/// forward on `os` ([`dialog_host::Dialogs::raise`]): under a modal window (`modal`), but
/// not while the system's alert asks (`alert`), which would lose the front to the dialog;
/// an alert the host draws ([`dialog_host::platform::draws_alerts`]) is itself the window
/// brought forward.
fn raises_under_modal(modal: bool, alert: bool, os: OperatingSystem) -> bool {
    modal && (!alert || dialog_host::platform::draws_alerts(os))
}

/// Whether `input` reaches for the main window under a modal dialog: a press of a pointer's
/// button in it, or its taking the focus.
fn reaches_under_modal(input: &egui::RawInput) -> bool {
    input.events.iter().any(|event| {
        matches!(
            event,
            egui::Event::PointerButton { pressed: true, .. } | egui::Event::WindowFocused(true)
        )
    })
}

/// Does what the Toolbar's empty areas or its caption buttons asked of the window, as its
/// title bar would, after the frame: a drag moves it, a double-click does what the
/// system's setting says, a right-click on the start window's strip or the Toolbar's menu
/// button opens the window's menu where the pointer is, and the buttons minimise it, or
/// maximise or restore it. The platform zooms the window from its run loop, not within the
/// frame, so each step of the animation is drawn (`apertrust_display::zoom_window`);
/// elsewhere egui's `Maximized` does.
fn run_title_bar(gesture: TitleBar, ctx: &egui::Context, window: &mut impl WindowControl) {
    let maximise_or_restore = || {
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    };
    match gesture {
        TitleBar::Move => {
            if !window.drag() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        TitleBar::DoubleClick => match window.double_click() {
            DoubleClick::Zoom => {
                if !window.zoom() {
                    maximise_or_restore();
                }
            }
            DoubleClick::Minimise => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            DoubleClick::Nothing => {}
        },
        TitleBar::Menu => {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                window.menu(at * ctx.pixels_per_point());
            }
        }
        TitleBar::Minimise => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
        TitleBar::MaximiseOrRestore => maximise_or_restore(),
    }
}

/// Which way the window resizes from `at`, in the bands `band` wide inside the edges of
/// `window`, its rectangle in points: [`RESIZE_BAND`] for the main window, wider for a
/// dialog's whose card sits inside a margin (`dialog_host::resize_band`); a corner where two
/// bands meet. None elsewhere.
fn resize_direction(
    window: egui::Rect,
    at: egui::Pos2,
    band: f32,
) -> Option<egui::ResizeDirection> {
    use egui::ResizeDirection as Way;
    if !window.contains(at) {
        return None;
    }
    let west = at.x < window.left() + band;
    let east = at.x >= window.right() - band;
    let north = at.y < window.top() + band;
    let south = at.y >= window.bottom() - band;
    match (north, south, west, east) {
        (true, _, true, _) => Some(Way::NorthWest),
        (true, _, _, true) => Some(Way::NorthEast),
        (_, true, true, _) => Some(Way::SouthWest),
        (_, true, _, true) => Some(Way::SouthEast),
        (true, ..) => Some(Way::North),
        (_, true, ..) => Some(Way::South),
        (_, _, true, _) => Some(Way::West),
        (_, _, _, true) => Some(Way::East),
        _ => None,
    }
}

/// The cursor that says which way the window resizes.
fn resize_cursor(way: egui::ResizeDirection) -> egui::CursorIcon {
    use egui::{CursorIcon, ResizeDirection as Way};
    match way {
        Way::North => CursorIcon::ResizeNorth,
        Way::South => CursorIcon::ResizeSouth,
        Way::East => CursorIcon::ResizeEast,
        Way::West => CursorIcon::ResizeWest,
        Way::NorthEast => CursorIcon::ResizeNorthEast,
        Way::SouthEast => CursorIcon::ResizeSouthEast,
        Way::NorthWest => CursorIcon::ResizeNorthWest,
        Way::SouthWest => CursorIcon::ResizeSouthWest,
    }
}

/// Whether the window, as `viewport` describes it, can be resized from its edges: not
/// while it is maximised or in full screen.
fn resizable(viewport: &egui::ViewportInfo) -> bool {
    !viewport.maximized.unwrap_or(false) && !viewport.fullscreen.unwrap_or(false)
}

/// Takes from `input` a press of the primary button in the bands inside the window's
/// edges, where it can be resized, so no widget under a band sees it, and returns which
/// way the window is to resize. The compositor or window manager then resizes it and may
/// keep the release, which egui, never having seen the press, ignores.
fn resize_press(
    ctx: &egui::Context,
    input: &mut egui::RawInput,
    band: f32,
) -> Option<egui::ResizeDirection> {
    if !resizable(input.viewport()) {
        return None;
    }
    let window = input.screen_rect.unwrap_or_else(|| ctx.viewport_rect());
    let mut way = None;
    input.events.retain(|event| match event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            ..
        } => match resize_direction(window, *pos, band) {
            Some(direction) => {
                way = Some(direction);
                false
            }
            None => true,
        },
        _ => true,
    });
    way
}

/// Shows the resize cursor over the bands inside the window's edges where it can be
/// resized, in place of any a widget under them asked for, while no button is down.
fn resize_hover(ctx: &egui::Context, band: f32) {
    let (can, at, down, window) = ctx.input(|i| {
        let pointer = &i.pointer;
        let viewport = resizable(i.viewport());
        (
            viewport,
            pointer.latest_pos(),
            pointer.any_down(),
            i.viewport_rect(),
        )
    });
    if let (true, false, Some(at)) = (can, down, at)
        && let Some(way) = resize_direction(window, at, band)
    {
        ctx.set_cursor_icon(resize_cursor(way));
    }
}

/// The Toolbar's actions that go under » last as it narrows, after the status words; a
/// tool's items go first, the app's own after them (decision 92).
const TOOLBAR_LAST: [ActionId; 2] = [ActionId::UNDO, ActionId::REDO];

/// The viewer bar's zoom menu entries that are actions too, whose keys they show.
const ZOOM_MENU: [(ViewerBarAction, ActionId); 5] = [
    (ViewerBarAction::Zoom(Zoom::Small), ActionId::ZOOM_SMALL),
    (ViewerBarAction::Zoom(Zoom::Fit), ActionId::ZOOM_FIT),
    (
        ViewerBarAction::Zoom(Zoom::Percent(100.0)),
        ActionId::ZOOM_100,
    ),
    (ViewerBarAction::ZoomIn, ActionId::ZOOM_IN),
    (ViewerBarAction::ZoomOut, ActionId::ZOOM_OUT),
];

/// The shell's own state (`docs/gui.md`, A frame), part of it kept in settings.
struct Shell {
    view: View,
    /// The tools' presets' folder and the preset each last had applied or saved this run
    /// (decision 106).
    presets: presets::Presets,
    /// The workspaces read as the app started, which View › Workspace lists (decision 96).
    workspaces: layout::Workspaces,
    /// The workspace the Tools panel shows, its layout worked out as it was read
    /// (decision 96).
    workspace: layout::Workspace,
    /// The workspace settings keep, `workspace`, as read: one with no workspace stays
    /// until another is chosen.
    kept_workspace: String,
    /// The workspaces' files: each move written once the layout has stood still, at once
    /// on a switch and on exit (decision 96).
    workspace_files: layout::Files,
    /// The headers the last frame drew, by their tools: the one with the focus as an
    /// action runs is the one the layout's actions act on (decisions 83 and 96,
    /// [`Shell::focused_section`]).
    headers: Vec<(&'static str, egui::Id)>,
    /// What the last move says to screen readers ("Exposure pinned in Adjust").
    announced: String,
    /// What the polite live region in the Tools panel says now, and what it says next, a
    /// message a frame, so two moves in one frame are each heard ([`Shell::announce`]).
    said: String,
    to_say: VecDeque<String>,
    /// The workspaces whose file a write found a newer build's while another was shown:
    /// said as each is shown again (decision 96).
    newer_found: BTreeSet<String>,
    /// Whether the workspace shown keeps no change, its file a newer build's, is to be said
    /// at the next frame, the first time this run ([`Shell::warn_newer`]): one of those just
    /// shown again, or one a move was made in; never once another is shown.
    newer_shown: bool,
    /// The Toolbar's customise mode's draft, while the mode is on (decision 92).
    customising: Option<customise::CustomiseToolbar>,
    /// The task asked for, Import's, which the app opens in a task window of its own
    /// (decision 113; [`App::open_task`]).
    task: Option<Box<dyn task::Content>>,
    /// The task open inside the main window, one at a time (decision 114;
    /// [`Shell::show_inside`]): while it is, the shell's state holds the main window as a
    /// modal dialog would.
    inside: Option<task::Inside>,
    /// Where Import opens, `import.window` (decision 114), read as it opens.
    import_opens: components::ImportWindow,
    /// The Import window's tool column's width, `import.column_width`.
    sheet_column: f32,
    /// Where the Import window was last left, its size alone, in whole points without the
    /// host's frame, `import.window_size`; none until it has closed once.
    import_window: settings::WindowPlace,
    /// The Import tool's settings, `import.*`, kept as its window leaves them (decision 85).
    import: settings::Import,
    /// Those `--conf` gives for this run, by key in full, drawn disabled.
    import_given: Vec<String>,
    /// The folder the Browser shows as the latest action ran, none for photos opened alone
    /// or nothing open: what Import's `$(FOLDER.OPEN)` expands to (decision 85).
    folder_open: Option<PathBuf>,
    /// The card in with new photos, as the mirror last told it: the dot on Import…, and the
    /// card Import chooses as it opens (decision 85).
    card: Option<import::cards::Card>,
    /// What the app does as a card comes in, `import.card_connected` (decision 85).
    card_connected: import::cards::CardConnected,
    /// The card Import opens by itself for, newly in, by its mount point, chosen in place
    /// of the card marked while Open Import runs Import… for it ([`App::open_import_for`]).
    card_come: Option<PathBuf>,
    /// The photos each import this app started has landed so far, by its command's
    /// number, its own or Try again's, the copies' paths: where it ends with one, its
    /// destination opens (decision 85).
    landed: HashMap<u64, Vec<PathBuf>>,
    /// The order of a task's footer buttons on this desktop, read once at start.
    sheet_order: ButtonOrder,
    /// Where the customise menu open adds an item, by its place in the draft.
    adding_at: usize,
    /// The tab whose icon takes the focus at the next frame: where a section went.
    focus_tab: Option<usize>,
    /// The tool whose header takes the focus once drawn: the one after a hidden tool's in
    /// its tab, else the one before it; or a tool pinned or unpinned, in its new list.
    focus_section: Option<&'static str>,
    /// The header a move handed the focus to, by its tool, scrolled into view as the next
    /// frame draws it: its list may have it out of sight, as an unpinned tool's at the top
    /// of a list scrolled down.
    reveal_header: Option<(&'static str, egui::Id)>,
    /// The workspaces whose file a newer Apertrust wrote that a move has warned of this run,
    /// once each.
    newer_warned: BTreeSet<String>,
    /// Whether the Tools panel says the workspace shown keeps no change, its file a newer
    /// Apertrust's: from the first move in it this run until another is shown.
    newer_warning: bool,
    /// Whether `--conf` sets `workspace` for this run, so View › Workspace's items are
    /// disabled, saying why, as the settings store refuses the change (decision 43).
    workspace_given: bool,
    /// Whether `--conf` sets `tools_panel.show_hidden` for this run, so Show Hidden Tools
    /// is disabled, saying why, as the settings store refuses the change (decision 43).
    show_hidden_given: bool,
    /// Whether `--conf` sets `tools_panel.position` for this run, so the Tools panel's
    /// positions are disabled, saying why, as the settings store refuses the change.
    panel_position_given: bool,
    /// The tab shown, by its place among the workspace's; while the Hidden tab is chosen,
    /// the tab shown before it, shown again as it goes.
    panel_tab: usize,
    /// Whether the Hidden tab is the tab shown, while it shows (decision 96).
    hidden_chosen: bool,
    /// Show Hidden Tools: the Hidden tab shown last, kept app-wide
    /// (`tools_panel.show_hidden`).
    show_hidden: bool,
    /// Whether the Hidden tab shows for the moment while Show Hidden Tools is off, where
    /// something revealed a hidden tool there; until another tab is chosen.
    hidden_for_now: bool,
    /// Find Tool…'s search while it is open (decision 96): its field in the tab bar's
    /// place and the tools found in the tab shown's, which stays as it was beneath.
    find: Option<find::Search>,
    tab_names: bool,
    /// Whether the mouse wheel scrolls the Tools panel, a row taking it only with Ctrl,
    /// Option on the Mac; off, a row under the pointer takes it plain.
    wheel_scrolls_panel: bool,
    /// Whether opening a processing tool's section closes the tab shown's other processing
    /// tools' sections, Open one processing tool at a time ([`Shell::open_section`]).
    single_tool: bool,
    /// The sections another's opening, or a reveal, closed since the app last looked
    /// ([`Shell::closed_picker`]), for their pickers to turn off as their own close does.
    closed: Vec<&'static str>,
    /// The Tools panel's width as the user dragged it, in points; None for the theme's.
    /// Kept while a narrower window shows the panel narrower ([`panel_widths`]).
    panel_width: Option<f32>,
    /// Where the Tools panel is, at the window's right or left, kept app-wide.
    panel_position: ToolsPanelPosition,
    /// Whether the guides are drawn over the photo, Guides, for this run (decision 92).
    guides: bool,
    /// Which guides, and their flip, kept app-wide: `guides.type` and `guides.flip`.
    guide: settings::Guides,
    proof_margin: bool,
    /// The photo's zoom and its retained centre (`docs/gui.md`, The zoom's centre): Fit as
    /// the app starts and on a way in ([`fit_view`]), carried to another photo as the
    /// session reports it ([`Shell::follow_photo`]), never kept in settings. What is drawn
    /// is placed from it, never stored back.
    zoom: zoom::Zoomed,
    /// The live photo and the room the Viewer gave it at the last frame, which the zoom's
    /// steps and edges follow; None with no photo live.
    room: Option<zoom::Room>,
    /// The smooth zoom or pinch under way: its unsnapped scale.
    gesture: zoom::Gesture,
    /// The photo last seen live and its orientation as last reported, which a turn maps
    /// the retained centre from ([`Shell::follow_photo`]).
    reported: zoom::Reported,
    /// The photo area, in points, where the pointer was over it at the last frame: the
    /// zoom's keys zoom about the pointer there (`docs/gui.md`, Zooming).
    pointed: Option<egui::Rect>,
    /// When the position marks show (`docs/gui.md`, Where the view is).
    marks: zoom::Marks,
    /// What the zoom's live region says: the scale after the last key, gesture or middle
    /// click that zoomed (`docs/gui.md`, The zoom by keyboard and to screen readers).
    zoom_said: String,
    /// The Viewer's margins, from the settings (`[viewer]`).
    viewer: settings::Viewer,
    /// Whether Settings… ran, for the app to open it in the dialog host after the action.
    settings: bool,
    /// Whether Show Log ran, for the app to open the log window after the action.
    show_log: bool,
    /// Whether View › Jobs ran, for the app to open the jobs window after the action.
    show_jobs: bool,
    about: about::About,
    /// Whether Open… ran, for the app to show the open dialog after the frame.
    open: bool,
    /// Whether Open Folder… ran, for the app to show the folder dialog after the frame.
    open_folder: bool,
    /// The recent folder Open Recent chose, for the app to open after the action.
    open_recent: Option<PathBuf>,
    /// The recents' paths as Open Recent last showed them, newest first: what a choice of
    /// its item at a place opens, though the list has changed since ([`Shell::show_recents`]).
    menu_recents: Vec<PathBuf>,
    /// Whether File › Close ran, for the app to close what is open after the action.
    close: bool,
    /// Whether Quit, or Close Window on the main window, asked the window to close, which
    /// ends the app: the start window's own close on the Mac does not ([`App`]'s
    /// `raw_input_hook`).
    leaving: bool,
    /// What was opened, newest first, kept in `state.toml`: Collections' recent folders and
    /// Open Recent's list, with what was open last beside them.
    recents: Recents,
    /// Whether Collections was shown at the last frame, so the recents are checked again as
    /// it comes into sight.
    collections_shown: bool,
    /// The folders the user opened (true) or closed (false) in Collections' tree, for this
    /// run: neither a folder chosen in the tree nor a way in changes them.
    tree: BTreeMap<PathBuf, bool>,
    /// The missing recent Locate… asked about, for the folder dialog after the frame.
    locate: Option<PathBuf>,
    /// Where the Import tool asked for the system's folder chooser since the last frame,
    /// for its Folder: Folder with its variables filled in, empty where its pattern does not
    /// read.
    import_folder: Option<String>,
    /// The recent folders that could not be opened when tried this run, and why.
    missing: BTreeMap<PathBuf, String>,
    /// Whether the photos references were measured on are still there (decision 88).
    references: pickers::ReferencePhotos,
    /// Whether Export Again ran, for the app to send the preview that decides its question.
    export_again: bool,
    /// Next Photo or Previous Photo ran (`next` false), for the app to open the photo it
    /// reaches.
    step: Option<bool>,
    /// A rating's action ran, for the app to send on the active photo's rating.
    rate: Option<rating::Rate>,
    /// The Export tool's settings, as it left them (`export.*`).
    export: export::Values,
    /// The Metadata tool's view, as it left it (`metadata.*`).
    metadata: metadata::View,
    /// The tools' settings, as their rows and picks left them (`tools.*`).
    tool_settings: settings::ToolSettings,
    /// Whether Export and Export Again ask before replacing files
    /// (`export.ask_before_overwrite`).
    overwrite: alerts::Question,
    /// Whether Discard History asks first (`history.ask_before_discard`).
    discard: alerts::Question,
    /// How a click on a style applies it (`styles.mode`, decision 106).
    style_mode: StyleMode,
    /// Whether `--conf` sets `styles.mode` for this run, so ⋯ › Mode's items are disabled,
    /// saying why, as the settings store refuses the change (decision 43).
    style_mode_given: bool,
    /// The person's notes for the ratings and colour labels, `ratings.note.*` and
    /// `labels.note.*`, which the components read from the context.
    rating_notes: RatingNotes,
    /// The Styles tool's own state: the styles read, Find style's text, the folders open.
    styles: styles::tool::Kept,
    /// Whether Discard History… ran, for the app to ask first, or send it.
    discard_history: bool,
    /// Whether Create a Style… or Save Edit as Style… ran, for the app to open its dialog.
    create_style: bool,
    /// Whether Copy Edit, and Apply Edit, ran, for the app to copy the active photo's edit
    /// or apply the one copied ([`App::copy_edit`], [`App::apply_copied`]).
    copy_edit: bool,
    apply_edit: bool,
    /// The edit Copy Edit copied, kept for the run, never on disk (decision 106): Apply
    /// Edit applies it, and its Toolbar button's tooltip says what it holds.
    copied: Option<styles::Copied>,
    /// A tool's own action that ran, by its tool and action, for the app to run as its
    /// button does ([`App::tool_action`]).
    tool_action: Option<(&'static str, &'static str)>,
    /// The tool whose `tool-<tool>-enable` ran, for the app to turn on or off as
    /// its rocker does ([`App::enable`]; decision 115).
    enable: Option<&'static str>,
    /// Whether the menus are the menu button's, drawn: on Windows and Linux (decision 39),
    /// where the frameless window has no menu bar. The Mac has its own.
    drawn_menus: bool,
    /// The style of the Toolbar's caption buttons, where it draws them: the platform's,
    /// [`CAPTION_STYLE`], which a snapshot of another platform's frame sets to its own.
    caption_style: CaptionStyle,
    /// Whether the platform's window has the app's own frame, Windows' and Linux's
    /// ([`CAPTION_BUTTONS`]), which a test of another platform's frame sets to its own;
    /// [`Shell::draws_frame`] says whether it is drawn now.
    caption_buttons: bool,
    /// Whether the menu button or F10 asked for its menu, opened after the frame, or closed
    /// there where it is open ([`Shell::open_menu`]).
    menu: bool,
    /// Whether a key ran an action while the menu was open, so it closes after the frame
    /// ([`Shell::close_menu`]).
    close_menu: bool,
    /// What Undo and Redo would do, as the menus name it, from the session's history
    /// (`history::steps`), kept up to date by the app before each frame.
    steps: menus::Steps,
    /// The keys Undo or Redo hand a focused text field when chosen from a menu, for the
    /// next frame's input ([`actions::field_keys`], the app's `raw_input_hook`).
    field_keys: Vec<egui::Event>,
    theme: Builtin,
    /// The marker on the sliders' tracks and the curve's handles (decision 75).
    marker: Marker,
    /// How the Toolbar's menu button is drawn where the menus are drawn, on Windows and
    /// Linux: the app's icon or ☰, as `toolbar.menu_button` says.
    menu_button: MenuButtonStyle,
    /// Whether the window has the system's title bar on Windows and Linux, as
    /// `window.system_title_bar` says (decision 39).
    system_title_bar: bool,
    /// Whether the Toolbar's actions show their words under their icons, as
    /// `toolbar.labels` says (decision 92).
    toolbar_labels: bool,
    /// The interface's language: the user's choice, or the system's.
    locale: Locale,
    /// The language settings keep: none until the user chooses one, so the interface
    /// follows the system's. Kept as read even when this build does not offer it.
    kept_locale: Option<Locale>,
    /// The system's language, the interface's while settings keep none.
    system_locale: Locale,
    /// Each action's keys: the platform's defaults, with the user's from settings.
    keymap: Keymap,
    /// The sections the user opened or closed in Edit, by id.
    sections: BTreeMap<String, bool>,
    /// The tool whose section a History line opened, scrolled to as its tab next shows
    /// ([`Shell::reveal`]).
    reveal: Option<&'static str>,
    /// The cursor chosen, each group's active one and A held (decision 104): Select at
    /// every start, never saved; a picker cursor chosen exactly while its picker is on.
    cursors: cursors::Mode,
    /// Why no pick can be made on the photo now, and the photo open, as the cursors'
    /// readiness reads them, kept up to date by the app before each frame
    /// ([`App::follow_cursors`]).
    pick_why: Option<String>,
    pick_photo: Option<PathBuf>,
    /// The tool the session reports hidden from the view (`Command::Hide`, for H's planned
    /// peek), whose picks wait for it, kept up to date as `pick_why` is.
    pick_hidden: Option<&'static str>,
    /// Whether a widget had the keys as the last frame ended, whose Escape this frame's is
    /// ([`Shell::find_keys`]).
    escape_kept: bool,
    /// The collapsible groups the user opened or closed, by tool and group.
    groups: BTreeMap<String, BTreeMap<String, bool>>,
    /// What the Scopes section shows, as the user left it.
    scopes: ScopeView,
    /// How the Browser shows the folder: its sort and its thumbnails' size.
    browser: settings::BrowserSettings,
    /// The window's placement as it last stood while neither maximised nor full screen.
    window: settings::Window,
    /// Where Settings' own window was last left, on the Mac.
    settings_window: settings::WindowPlace,
    /// Where the jobs window was last left.
    jobs_window: settings::WindowPlace,
    /// The log kept in memory, as Settings' Diagnostics has it, and its window's place and
    /// folder.
    log: settings::Log,
    /// Whether the window is still to be maximised once it shows ([`Shell::maximise`]).
    maximise: bool,
}

impl Shell {
    /// The shell as `settings` left it, in `system`'s language unless they keep another,
    /// showing the Default workspace as built, on the tab it opens on, until the app opens
    /// the one settings name ([`Shell::open_workspace`]). A key override that would clash
    /// with another action's key is refused, with a warning.
    fn new(settings: &Settings, system: Locale, os: OperatingSystem) -> Shell {
        let (keymap, warnings) = Keymap::load(os, &settings.keys);
        for warning in warnings {
            tracing::warn!(target: "settings", "{warning}");
        }
        let workspace = layout::Workspace::builtin_default();
        let panel_tab = workspace.opening();
        let locale = settings
            .locale
            .filter(|l| offered(*l, cfg!(debug_assertions)))
            .unwrap_or(system);
        Shell {
            view: View::Edit,
            presets: presets::Presets::default(),
            workspaces: layout::Workspaces::builtin(),
            workspace,
            kept_workspace: settings.workspace.clone(),
            workspace_files: layout::Files::nowhere(),
            headers: Vec::new(),
            announced: String::new(),
            said: String::new(),
            to_say: VecDeque::new(),
            newer_found: BTreeSet::new(),
            newer_shown: false,
            customising: None,
            task: None,
            inside: None,
            import_opens: settings.import_opens,
            sheet_column: settings.sheet_column,
            import_window: settings.import_window,
            import: settings.import.clone(),
            import_given: Vec::new(),
            folder_open: None,
            card: None,
            card_connected: settings.card_connected,
            card_come: None,
            landed: HashMap::new(),
            sheet_order: task::order(linux_desktop().as_deref()),
            adding_at: 0,
            focus_tab: None,
            focus_section: None,
            reveal_header: None,
            newer_warned: BTreeSet::new(),
            newer_warning: false,
            workspace_given: false,
            show_hidden_given: false,
            panel_position_given: false,
            panel_tab,
            hidden_chosen: false,
            show_hidden: settings.show_hidden,
            hidden_for_now: false,
            find: None,
            tab_names: settings.tab_names,
            wheel_scrolls_panel: settings.wheel_scrolls_panel,
            single_tool: settings.single_tool,
            closed: Vec::new(),
            panel_width: settings.panel_width,
            panel_position: settings.panel_position,
            guides: false,
            guide: settings.guides,
            proof_margin: false,
            zoom: zoom::Zoomed::FIT,
            room: None,
            gesture: zoom::Gesture::default(),
            reported: zoom::Reported::default(),
            pointed: None,
            marks: zoom::Marks::default(),
            zoom_said: String::new(),
            viewer: settings.viewer,
            settings: false,
            show_log: false,
            show_jobs: false,
            about: about::About::default(),
            open: false,
            open_folder: false,
            open_recent: None,
            menu_recents: Vec::new(),
            close: false,
            leaving: false,
            recents: Recents::nowhere(),
            collections_shown: false,
            tree: BTreeMap::new(),
            locate: None,
            import_folder: None,
            missing: BTreeMap::new(),
            references: pickers::ReferencePhotos::new(),
            export_again: false,
            step: None,
            rate: None,
            export: settings.export.clone(),
            metadata: settings.metadata.clone(),
            tool_settings: settings.tool_settings.clone(),
            overwrite: alerts::Question::overwrite(settings.ask_before_overwrite, false),
            discard: alerts::Question::discard(settings.ask_before_discard, false),
            style_mode: settings.style_mode,
            style_mode_given: false,
            rating_notes: settings.rating_notes.clone(),
            styles: styles::tool::Kept::default(),
            discard_history: false,
            create_style: false,
            copy_edit: false,
            apply_edit: false,
            copied: None,
            tool_action: None,
            enable: None,
            drawn_menus: os != OperatingSystem::Mac,
            caption_style: CAPTION_STYLE,
            caption_buttons: CAPTION_BUTTONS,
            menu: false,
            close_menu: false,
            steps: menus::Steps::default(),
            field_keys: Vec::new(),
            theme: settings.theme,
            marker: settings.marker,
            menu_button: settings.menu_button,
            system_title_bar: settings.system_title_bar,
            toolbar_labels: settings.toolbar_labels,
            locale,
            kept_locale: settings.locale,
            system_locale: system,
            keymap,
            sections: settings.edit.sections.clone(),
            reveal: None,
            cursors: cursors::Mode::new(),
            pick_why: None,
            pick_photo: None,
            pick_hidden: None,
            escape_kept: false,
            groups: settings.edit.groups.clone(),
            scopes: settings.scopes,
            browser: settings.browser,
            window: settings.window,
            settings_window: settings.settings_window,
            jobs_window: settings.jobs_window,
            log: settings.log.clone(),
            maximise: MAXIMISES && settings.window.maximized,
        }
    }

    /// Shows `workspace`, on the tab last shown in it, as `state.toml` keeps it in
    /// [`Shell::recents`], or the one it opens on where none is kept, or the one kept is
    /// not there, as an older build's (darktable's `base`), or cannot be chosen yet
    /// (decision 38), with a warning: that id stays in `state.toml` until the user chooses
    /// a tab.
    fn open_workspace(&mut self, workspace: layout::Workspace) {
        let kept = self.recents.tab(&workspace.id);
        // The Hidden tab, last shown while Show Hidden Tools was on, opens again while it is.
        let hidden = kept == Some(layout::HIDDEN);
        self.hidden_chosen = hidden && self.show_hidden;
        self.hidden_for_now = false;
        self.newer_warning = false;
        // A write found its file a newer build's while another was shown: said now.
        self.newer_shown = self.newer_found.remove(&workspace.id);
        // Nothing of the workspace left: no header acted on or scrolled to, none or no tab
        // to focus, so a layout action in the same frame acts on nothing of it.
        self.headers.clear();
        self.focus_section = None;
        self.reveal_header = None;
        self.focus_tab = None;
        let place = kept.and_then(|id| workspace.position(id));
        let enabled = workspace.enabled();
        let id = &workspace.id;
        match (kept, place) {
            (Some(_), None) if hidden => {}
            (Some(tab), None) => {
                tracing::warn!(target: "settings", "state.toml: tab.{id}: no tab {tab}, the first shown");
            }
            (Some(tab), Some(place)) if !enabled[place] => {
                tracing::warn!(target: "settings", "state.toml: tab.{id}: {tab} cannot be chosen yet, the first shown");
            }
            _ => {}
        }
        let place = place.filter(|place| enabled[*place]);
        self.panel_tab = place.unwrap_or_else(|| workspace.opening());
        self.workspace = workspace;
    }

    /// Shows the workspace `id`, chosen by the person (decision 96, Switching): kept in
    /// settings as `workspace`, its layout worked out from what was read as the app
    /// started, with no file read now, on the tab last shown in it, else the tab it opens
    /// on ([`Shell::open_workspace`]). Chosen again, it is shown already, and nothing
    /// changes. An id of no workspace read shows Default, with a warning. The moves made in
    /// the workspace it leaves are written at once.
    fn switch_workspace(&mut self, id: &str) {
        if self.workspace.id == id && self.kept_workspace == id {
            return;
        }
        self.workspace_files.write_now();
        let (workspace, warnings) = self.workspaces.open(id);
        for warning in warnings {
            tracing::warn!(target: "settings", "{warning}");
        }
        self.kept_workspace = workspace.id.clone();
        self.open_workspace(workspace);
    }

    /// The tab shown that `tool`'s layout actions act in: the tab shown where it holds it,
    /// else the first tab shown that does; none for a hidden tool.
    fn acting_tab(&self, tool: &str) -> Option<usize> {
        let shown = self.workspace.tab(self.panel_tab);
        let hidden_chosen = self.hidden_chosen && self.hidden_shown();
        if !hidden_chosen && shown.is_some_and(|tab| tab.holds(tool)) {
            return Some(self.panel_tab);
        }
        self.workspace.holding(tool)
    }

    /// Where `tool` is, as the layout's actions see it ([`State::section`]): hidden, or in
    /// the tab they act in ([`Shell::acting_tab`]); none for no tool of the Tools panel.
    fn placing(&self, tool: &'static str) -> Option<actions::Placing> {
        let hidden = self.workspace.hides(tool);
        let place = self.acting_tab(tool);
        let place = place.and_then(|tab| self.workspace.place(tool, tab));
        if !hidden && place.is_none() {
            return None;
        }
        let receiving = self.workspace.receiving();
        let tabs = std::array::from_fn(|i| {
            let holds = self.workspace.tab(i).is_some_and(|tab| tab.holds(tool));
            receiving[i] && !holds
        });
        Some(actions::Placing {
            hidden,
            pinned: place.is_some_and(|place| place.pinned),
            up: place.is_some_and(|place| place.up),
            down: place.is_some_and(|place| place.down),
            removable: tool != export::ID,
            tabs,
            show: hidden && self.workspace.show_in(tool).is_some(),
        })
    }

    /// The polite live region that says where each move took a tool, taking no room at the
    /// top of the Tools panel's sections: screen readers hear it as it changes, one message
    /// a frame, in the order the moves came. Under it, from the first move in a workspace
    /// whose file a newer Apertrust wrote, or as one a write found so is shown, until
    /// another is shown, the one line saying its changes will not be kept (decision 96),
    /// said with the frame's message, never queued, so a switch after it says it no more.
    fn announce(&mut self, ui: &mut egui::Ui) {
        let warning = std::mem::take(&mut self.newer_shown)
            .then(|| self.warn_newer(ui.ctx()))
            .flatten();
        let mut said = self.to_say.pop_front();
        if let Some(warning) = warning {
            let words = match said {
                Some(next) => format!("{next}\n{warning}"),
                None => warning,
            };
            self.announced.clone_from(&words);
            said = Some(words);
        }
        if let Some(said) = said {
            self.said = said;
            ui.ctx().request_repaint();
        }
        if self.newer_warning {
            let t = theme(ui.ctx());
            let margin = apertrust_ui::components::Section::body_margin(&t);
            let (text, tip) = (
                tr(ui.ctx(), "tools-panel-newer"),
                tr(ui.ctx(), "tools-panel-newer-tip"),
            );
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(margin as i8, t.spacing.xs as i8))
                .show(ui, |ui| {
                    components::WarningRow::new(&text).tip(&tip).show(ui)
                });
        }
        let at = egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO);
        let live = ui.interact(at, ui.scope_id().with("layout moved"), egui::Sense::hover());
        let said = self.said.as_str();
        let role = egui::accesskit::Role::Status;
        live.widget_info(|| egui::WidgetInfo::labeled(role, true, said));
        (ui.ctx()).accesskit_node_builder(live.id, |node| {
            node.set_live(egui::accesskit::Live::Polite);
        });
    }

    /// Carries out what the headers drawn this frame asked of the layout
    /// ([`tools::layout_asked`]), each on its own section, and keeps the headers drawn, for
    /// the registry's layout actions to find the one with the focus.
    fn layout_asked(&mut self, state: &State, ctx: &egui::Context) {
        let asked = tools::layout_asked(ctx);
        self.headers = asked.headers;
        // The header a move asked the focus for, drawn this frame where the move put it:
        // the one after a hidden tool's, or a tool's pinned or unpinned. A move this frame
        // asks for its header as the next frame draws it, which scrolls it into view.
        self.reveal_header = None;
        if let Some(tool) = self.focus_section.take() {
            let header = self.headers.iter().find(|(t, _)| *t == tool);
            if let Some((_, id)) = header {
                ctx.memory_mut(|memory| memory.request_focus(*id));
                self.reveal_header = Some((tool, *id));
            }
        }
        for (tool, id) in asked.run {
            self.run_on_section(tool, id, state, ctx);
        }
    }

    /// The tool whose header has the focus now, which the registry's layout actions act on:
    /// read as each runs, so one after a key that moved the focus, F6 say, acts on where
    /// the focus went, none where it left the headers.
    fn focused_section(&self, ctx: &egui::Context) -> Option<&'static str> {
        let focused = ctx.memory(|memory| memory.focused())?;
        let header = self.headers.iter().find(|(_, id)| *id == focused);
        header.map(|(tool, _)| *tool)
    }

    /// Runs the layout action `id` on `tool`'s section, as its ⋯ or a screen reader's
    /// action on its header asks, if it can run there in `state`.
    fn run_on_section(
        &mut self,
        tool: &'static str,
        id: ActionId,
        state: &State,
        ctx: &egui::Context,
    ) {
        let state = State {
            section: self.placing(tool),
            ..*state
        };
        let action = actions::action(id).filter(|action| action.enabled(&state));
        if let Some(Emit::Intent(Intent::Section(change))) = action.map(|a| &a.emits) {
            self.move_section(tool, *change, ctx);
        }
    }

    /// Moves `tool`'s section as `change` asks (decisions 83 and 96): display order only,
    /// sending nothing to the session, so the edit, its history and its file never change.
    /// The workspace's file is written once the layout has stood still, and screen readers
    /// hear where it went. A move that changes nothing, as one at an end, does nothing.
    fn move_section(&mut self, tool: &'static str, change: SectionMove, ctx: &egui::Context) {
        let Some(placing) = self.placing(tool) else {
            return;
        };
        let tab_id = |at: usize| self.workspace.tab(at).map(|tab| tab.id.clone());
        let at = self.acting_tab(tool).and_then(tab_id);
        let change = match (change, at) {
            (SectionMove::Pin, Some(tab)) if placing.pinned => layout::Move::Unpin { tool, tab },
            (SectionMove::Pin, Some(tab)) => layout::Move::Pin { tool, tab },
            (SectionMove::Up, Some(tab)) => layout::Move::Up { tool, tab },
            (SectionMove::Down, Some(tab)) => layout::Move::Down { tool, tab },
            (SectionMove::ToTab(to), from) => match tab_id(to) {
                Some(to) => layout::Move::ToTab { tool, from, to },
                None => return,
            },
            (SectionMove::Hide, _) => layout::Move::Hide { tool },
            (SectionMove::Show, None) => match self.workspace.show_in(tool).and_then(tab_id) {
                Some(to) => layout::Move::ToTab {
                    tool,
                    from: None,
                    to,
                },
                None => return,
            },
            _ => return,
        };
        // The tab shown's tools as they were, for the focus where the tool leaves it.
        let shown = self.shown_tab();
        let was: Vec<&'static str> = shown.map(|tab| tab.tools().collect()).unwrap_or_default();
        if !self.workspace.apply(&change) {
            return;
        }
        self.workspaces.keep(&self.workspace);
        self.say(self.announcement(&change, ctx));
        // A newer build's workspace says it keeps no change with the move, as the next
        // frame shows it: a switch in the same frame drops it, never said in another.
        self.newer_shown |= self.workspace.newer;
        let left = self.shown_tab().is_none_or(|tab| !tab.holds(tool));
        if let Some(at) = was.iter().position(|t| *t == tool).filter(|_| left) {
            self.focus_left(&change, &was, at);
            // Its header gone, it no longer counts as the one with the focus, so a layout
            // action later in the frame acts on nothing.
            self.headers.retain(|(t, _)| *t != tool);
        }
        // Pinned or unpinned, its header is drawn in the other list, under another id: the
        // focus follows it there, as it follows a tool to another tab.
        if let layout::Move::Pin { .. } | layout::Move::Unpin { .. } = change {
            self.focus_section = Some(tool);
        }
        self.workspace_files
            .moved(&self.workspace, change, Instant::now());
        ctx.request_repaint();
    }

    /// The toolbar menu (decision 92; `menus::Place::Toolbar`), opened where the Toolbar
    /// asked for it this frame, `asked`, drawn while open, its items enabled from `state`
    /// ([`context_popup`]). Hide takes the item it opened on out of the workspace's list
    /// here ([`Shell::move_toolbar`]); the action of any other item chosen is returned, to
    /// run as its menu bar item's.
    fn toolbar_menu(
        &mut self,
        ctx: &egui::Context,
        asked: Option<ToolbarAsked>,
        state: &State,
    ) -> Option<ActionId> {
        let id = egui::Id::unique("toolbar menu");
        let kept = id.with("asked");
        if let Some(asked) = asked {
            ctx.data_mut(|d| d.insert_temp(kept, asked));
        }
        let kept = ctx.data(|d| d.get_temp::<ToolbarAsked>(kept));
        let item = kept.and_then(|kept| kept.item);
        let opened = asked.map(|asked| Opened {
            place: menus::Place::Toolbar,
            target: menus::Target::Toolbar { item: asked.item },
            anchor: egui::Rect::from_min_size(asked.at, egui::Vec2::ZERO),
            opener: asked.opener,
        });
        let chosen = context_popup(ctx, id, opened, &self.keymap, state, None)?;
        // Customise Toolbar… opened on an item starts with that item selected.
        if chosen == ActionId::CUSTOMISE_TOOLBAR {
            if actions::action(chosen).is_some_and(|a| a.enabled(state)) {
                self.start_customising(item, ctx);
            }
            return None;
        }
        Some(chosen)
    }

    /// Applies `change` to the workspace's Toolbar (decision 92), the whole list as it now
    /// is, ids this build does not know in their places, or the list taken out by Reset
    /// Toolbar: shown at once, and written into the workspace's file as a tab move is, once
    /// the layout has stood still.
    fn move_toolbar(&mut self, change: layout::Move, ctx: &egui::Context) {
        if !self.workspace.apply(&change) {
            return;
        }
        self.workspaces.keep(&self.workspace);
        self.newer_shown |= self.workspace.newer;
        self.workspace_files
            .moved(&self.workspace, change, Instant::now());
        ctx.request_repaint();
    }

    /// The one line saying the workspace shown keeps no change, its file a newer
    /// Apertrust's, the first time this run (decision 96): shown over the Tools panel's
    /// sections until another workspace is, and its words for screen readers to hear.
    fn warn_newer(&mut self, ctx: &egui::Context) -> Option<String> {
        if !self.workspace.newer || !self.newer_warned.insert(self.workspace.id.clone()) {
            return None;
        }
        self.newer_warning = true;
        Some(tr(ctx, "tools-panel-newer"))
    }

    /// Takes in what the workspaces' writer found since the last frame: a workspace whose
    /// file a newer Apertrust wrote after this one read it is never written from now, and,
    /// shown, says so at once, its moves lasting for the session.
    fn follow_files(&mut self, ctx: &egui::Context) {
        for id in self.workspace_files.newer() {
            self.workspaces.mark_newer(&id);
            if self.workspace.id == id {
                self.workspace.newer = true;
                if let Some(warning) = self.warn_newer(ctx) {
                    self.say(warning);
                    ctx.request_repaint();
                }
            } else {
                // Said as it is shown again.
                self.newer_found.insert(id);
            }
        }
    }

    /// Has screen readers hear `words`, after what they are still to hear ([`Shell::announce`]).
    fn say(&mut self, words: String) {
        self.announced.clone_from(&words);
        self.to_say.push_back(words);
    }

    /// Has screen readers hear what a tool section's `change` did, where it says anything:
    /// a rocker's click, "Vignetting applied" (decision 115).
    fn say_change(&mut self, change: &Change, ctx: &egui::Context) {
        if let Change::Enable { tool, on } = *change {
            self.say(tools::enable_said(&translator(ctx), tool, on));
        }
    }

    /// Where the focus goes when `change` took a tool out of the tab shown, where it was at
    /// `at` among the tools `was` lists, its header gone (decisions 83 and 96): moved to a
    /// tab, that tab's icon, or » where it is folded under it; hidden, the next header in
    /// the tab, else the one before, else the tab's own icon, or ⋮ where the tab, left
    /// empty, is drawn disabled (`TabBar::focus`).
    fn focus_left(&mut self, change: &layout::Move, was: &[&'static str], at: usize) {
        if let layout::Move::ToTab { to, .. } = change {
            self.focus_tab = self.workspace.position(to);
            return;
        }
        let next = was.get(at + 1).or_else(|| was.get(at.checked_sub(1)?));
        match next {
            Some(tool) => self.focus_section = Some(tool),
            None if self.hidden_chosen && self.hidden_shown() => {
                self.focus_tab = Some(self.workspace.tabs().len());
            }
            None => self.focus_tab = Some(self.panel_tab),
        }
    }

    /// What screen readers hear of `change`, made (decisions 83 and 96): "Exposure moved to
    /// 3 of 12 in Adjust", "Exposure pinned in Adjust", "Exposure moved to Raw", "Vignetting
    /// hidden", "Vignetting shown in Effects". Nothing for the Toolbar's list, which moves
    /// no tool.
    fn announcement(&self, change: &layout::Move, ctx: &egui::Context) -> String {
        let words = translator(ctx);
        let tool = change.tool().unwrap_or_default();
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("tool", tools::title(&words, tool));
        let at = |id: &str| self.workspace.position(id);
        let tab = |id: &str| match at(id).and_then(|at| self.workspace.tab(at)) {
            Some(tab) => tab_name(ctx, tab),
            None => id.to_owned(),
        };
        let message = match change {
            layout::Move::Up { tab: id, .. } | layout::Move::Down { tab: id, .. } => {
                let place = at(id).and_then(|at| self.workspace.place(tool, at));
                args.set("tab", tab(id));
                args.set("at", place.map_or(0, |place| place.at));
                args.set("of", place.map_or(0, |place| place.of));
                "section-moved"
            }
            layout::Move::Pin { tab: id, .. } => {
                args.set("tab", tab(id));
                "section-pinned"
            }
            layout::Move::Unpin { tab: id, .. } => {
                args.set("tab", tab(id));
                "section-unpinned"
            }
            layout::Move::ToTab { from, to, .. } => {
                args.set("tab", tab(to));
                if from.is_some() {
                    "section-moved-to"
                } else {
                    "section-shown"
                }
            }
            layout::Move::Hide { .. } => "section-hidden",
            layout::Move::Toolbar(_) | layout::Move::ResetToolbar => return String::new(),
        };
        words.text_with(message, Some(&args))
    }

    /// View › Workspace's items: each workspace's action with its name in the interface's
    /// language, a built-in's its message, a person's own as its file names it; where
    /// `--conf` sets the workspace for this run, each says so, as a Settings row does.
    fn workspace_items(&self, ctx: &egui::Context) -> Vec<menus::WorkspaceItem> {
        let tr = translator(ctx);
        let tip = self.workspace_given.then(|| utility::overridden(&tr));
        let listed = self.workspaces.listed().iter();
        listed
            .map(|listed| menus::WorkspaceItem {
                id: actions::workspace(&listed.id),
                words: match listed.name() {
                    layout::Title::Message(message) => tr.text(&message),
                    layout::Title::Own(name) => name,
                },
                tip: tip.clone(),
            })
            .collect()
    }

    /// The tab shown, with its tools: the tools Find Tool… found while it is open, the
    /// Hidden tab while it is chosen.
    fn shown_tab(&self) -> Option<&layout::Tab> {
        if let Some(search) = &self.find {
            return Some(search.found());
        }
        if self.hidden_chosen && self.hidden_shown() {
            return Some(self.workspace.hidden_tab());
        }
        self.workspace.tab(self.panel_tab)
    }

    /// Whether the Hidden tab shows, last in the tab bar: while Show Hidden Tools is on, or
    /// for the moment, where a hidden tool was revealed (decision 96).
    fn hidden_shown(&self) -> bool {
        self.show_hidden || self.hidden_for_now
    }

    /// Shows the Hidden tab and chooses it: for the moment where Show Hidden Tools is off,
    /// until another tab is chosen. Kept in `state.toml` as the tab last shown only while
    /// Show Hidden Tools is on, so a start opens on it only then.
    fn choose_hidden(&mut self) {
        if !self.hidden_chosen {
            self.left_tab();
        }
        self.hidden_for_now |= !self.show_hidden;
        self.hidden_chosen = true;
        if self.show_hidden {
            self.recents.set_tab(&self.workspace.id, layout::HIDDEN);
            self.recents.save();
        }
    }

    /// Show Hidden Tools turned on, the Hidden tab shown and chosen, or off, the Hidden tab
    /// gone and, where it was shown, the tab shown before it shown again (decision 96).
    fn toggle_show_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        self.hidden_for_now = false;
        if self.show_hidden {
            self.choose_hidden();
        } else if std::mem::take(&mut self.hidden_chosen) {
            self.left_tab();
            self.choose_tab(self.panel_tab);
        }
    }

    /// Find Tool… opened, its field taking the focus, or closed, the tab shown before it
    /// shown again as it was, which it never changed (decision 96). The headers drawn before
    /// no longer count, as on leaving a tab, so a layout action later in the frame acts on
    /// none of them.
    fn toggle_find(&mut self) {
        self.left_tab();
        self.find = match self.find {
            Some(_) => None,
            None => Some(find::Search::new()),
        };
    }

    /// The name of the tab `tool` lives in while Find Tool… lists it, the first tab shown
    /// that holds it, or Hidden: what its header says after its title (decision 96). None
    /// while the search is closed.
    fn found(&self, ctx: &egui::Context, tool: &str) -> Option<tools::Found> {
        self.find.as_ref()?;
        Some(
            match self
                .workspace
                .holding(tool)
                .and_then(|i| self.workspace.tab(i))
            {
                Some(tab) => tools::Found {
                    place: tab_name(ctx, tab),
                    hidden: false,
                },
                None => tools::Found {
                    place: tr(ctx, "tab-hidden"),
                    hidden: true,
                },
            },
        )
    }

    /// The hidden processing tools that change the photo, `edited` naming those that do
    /// (`Mirror::edited`), in the Hidden tab's order, while the Hidden tab does not show:
    /// what the dot on ⋮ says, which Show Hidden Tools there answers (decision 96).
    /// Utilities never change it.
    fn hidden_changing(&self, edited: &[&'static str]) -> Vec<&'static str> {
        if self.hidden_shown() {
            return Vec::new();
        }
        let hidden = self.workspace.shown.hidden.iter().copied();
        hidden.filter(|tool| edited.contains(tool)).collect()
    }

    /// The settings the Tools panel is drawn with: what settings keep, but while Find Tool…
    /// is open, the collapsible groups as the search left them, which a utility's page
    /// reads (decision 96). Never kept: the saved state is the tab's.
    fn drawn_settings(&self, ctx: &egui::Context) -> Settings {
        let mut settings = self.to_settings(ctx);
        if let Some(search) = &self.find {
            for ((tool, group), open) in &search.groups {
                let groups = settings.edit.groups.entry(tool.clone()).or_default();
                groups.insert(group.clone(), *open);
            }
        }
        settings
    }

    /// What settings keep of the shell, and of the interface's scale, which egui holds.
    fn to_settings(&self, ctx: &egui::Context) -> Settings {
        Settings {
            theme: self.theme,
            locale: self.kept_locale,
            scale: ctx.zoom_factor(),
            marker: self.marker,
            menu_button: self.menu_button,
            system_title_bar: self.system_title_bar,
            toolbar_labels: self.toolbar_labels,
            window: self.window,
            settings_window: self.settings_window,
            jobs_window: self.jobs_window,
            log: self.log.clone(),
            tab_names: self.tab_names,
            wheel_scrolls_panel: self.wheel_scrolls_panel,
            single_tool: self.single_tool,
            show_hidden: self.show_hidden,
            panel_position: self.panel_position,
            panel_width: self.panel_width,
            viewer: self.viewer,
            guides: self.guide,
            workspace: self.kept_workspace.clone(),
            edit: settings::ViewState {
                sections: self.sections.clone(),
                groups: self.groups.clone(),
            },
            scopes: self.scopes,
            browser: self.browser,
            keys: self.keymap.overrides().clone(),
            export: self.export.clone(),
            metadata: self.metadata.clone(),
            tool_settings: self.tool_settings.clone(),
            ask_before_overwrite: self.overwrite.asks(),
            ask_before_discard: self.discard.asks(),
            style_mode: self.style_mode,
            rating_notes: self.rating_notes.clone(),
            sheet_column: self.sheet_column,
            import_window: self.import_window,
            import_opens: self.import_opens,
            card_connected: self.card_connected,
            import: self.import.clone(),
        }
    }

    /// Follows the window's placement as the next start will place it: its inner size in
    /// logical pixels, its outer position in physical ones with the display's scale factor,
    /// and whether it is maximised. While it is maximised, full screen or minimised, its
    /// last normal size and position stay; on macOS, where egui does not follow the zoom,
    /// whether it is maximised stays as read.
    fn track_window(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        let maximise = self.maximise;
        let window = &mut self.window;
        ctx.input(|input| {
            let viewport = input.viewport();
            let full_screen = viewport.fullscreen.unwrap_or(false);
            if full_screen || viewport.minimized.unwrap_or(false) {
                return;
            }
            let maximized = MAXIMISES && viewport.maximized.unwrap_or(false);
            // Until it shows, a window to be maximised may not be yet.
            if MAXIMISES && !maximise {
                window.maximized = maximized;
            }
            if maximized {
                return;
            }
            let size = input.viewport_rect().size() * zoom;
            window.size = Some([size.x.round(), size.y.round()]);
            if let (Some(outer), Some(native)) =
                (viewport.outer_rect, viewport.native_pixels_per_point)
            {
                let pixels = outer.min * (zoom * native);
                window.position = Some(settings::Position {
                    pixels: [pixels.x.round(), pixels.y.round()],
                    scale_factor: native,
                });
            }
        });
    }

    /// Maximises the window once it shows, if settings say it was: X11 window managers
    /// ignore maximising a window before it shows, and eframe shows it after its first
    /// frame.
    fn maximise(&mut self, ctx: &egui::Context) {
        if !self.maximise || ctx.cumulative_frame_nr() < 1 {
            return;
        }
        self.maximise = false;
        if ctx.input(|i| i.viewport().maximized) == Some(false) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
    }

    /// A folder opened as a way in: first among the recents, once, at most ten, and no
    /// longer missing, since it opened, and what was open last, with no folder chosen or
    /// photo active yet, unless it is that already, whose folder and photo stay, so a reopen
    /// under way keeps them; written on the recents' own thread. A photo opened alone is
    /// never a folder opened.
    fn remember_folder(&mut self, path: PathBuf) {
        self.missing.remove(&path);
        if self.recents.last().is_none_or(|last| last.path != path) {
            self.recents.set_last(Some(recents::Last {
                kind: recents::OpenKind::Folder,
                path: path.clone(),
                folder: None,
                photo: None,
            }));
        }
        self.recents.opened(recents::OpenKind::Folder, path);
        self.recents.save();
    }

    /// Opens or closes `folder` in Collections' tree, for the run; `root` says it is the
    /// tree's root, which starts open, the others closed. Returns whether it is open now.
    fn toggle_tree(&mut self, folder: &Path, root: bool) -> bool {
        let now = !self.tree.get(folder).copied().unwrap_or(root);
        self.tree.insert(folder.to_owned(), now);
        now
    }

    /// Remove from the List: `path` taken out of the recents, and its failure this run
    /// forgotten.
    fn forget_recent(&mut self, path: &Path) {
        self.missing.remove(path);
        self.recents.remove(recents::OpenKind::Folder, path);
        self.recents.save();
    }

    /// Locate…'s answer: the missing recent `from` points to `to`, keeping its place, and
    /// is asked about again. Returns `to`, the folder to open.
    fn located(&mut self, from: &Path, to: PathBuf) -> PathBuf {
        self.missing.remove(from);
        self.recents
            .repoint(recents::OpenKind::Folder, from, to.clone());
        self.recents.save();
        self.recents.check();
        to
    }

    /// The recent folders, each with why it cannot be opened, if it cannot: its opening
    /// failed this run, or the recents' check found it gone. Nothing is asked of the disk as
    /// the list is drawn: a share can be slow, and the interface never waits for one.
    fn recent_folders(&self) -> Vec<library::Recent<'_>> {
        let folders = self.recents.entries();
        folders
            .filter(|entry| entry.kind == recents::OpenKind::Folder)
            .map(|entry| {
                let path = entry.path.as_path();
                let failed = self
                    .missing
                    .get(path)
                    .map(|why| library::Missing::Failed(why));
                let gone = self.recents.missing(entry.kind, path);
                library::Recent {
                    kind: entry.kind,
                    path,
                    missing: failed.or(gone.then_some(library::Missing::Gone)),
                }
            })
            .collect()
    }

    /// Open Recent's items, newest first, from the recents as they are: each folder's
    /// label ([`recents::OpenKind::label`]), its name with the folders it is in, the nearest
    /// first, as far up as it takes to tell it from another recent ([`told_apart`]), and its
    /// path in the tip, after why it cannot be opened where it cannot. Nothing is asked of
    /// the disk.
    fn recent_items(&self, ctx: &egui::Context) -> Vec<menus::Recent> {
        let tr = translator(ctx);
        let recents = self.recent_folders();
        let paths: Vec<&Path> = recents.iter().map(|recent| recent.path).collect();
        recents
            .iter()
            .zip(told_apart(&paths))
            .map(|(recent, names)| {
                let mut names = names.into_iter();
                let first = names.next().unwrap_or_default();
                let name = names.fold(first, |words, parent| {
                    let mut args = apertrust_ui::i18n::Args::new();
                    args.set("name", words);
                    args.set("parent", parent);
                    tr.text_with("menu-recent-in", Some(&args))
                });
                let words = recent.kind.label(&tr, &name);
                let path = recent.path.display().to_string();
                let tip = match recent.missing {
                    Some(missing) => format!("{}\n{path}", library::missing_words(&tr, missing)),
                    None => path,
                };
                let path = recent.path.to_owned();
                menus::Recent { words, tip, path }
            })
            .collect()
    }

    /// Open Recent's items as a menu shows them from now ([`Shell::recent_items`]), their
    /// paths kept for its choices: as the menu button's menu is built, and as each frame
    /// fills the Mac's bar.
    fn show_recents(&mut self, ctx: &egui::Context) -> Vec<menus::Recent> {
        let items = self.recent_items(ctx);
        self.menu_recents = items.iter().map(|item| item.path.clone()).collect();
        items
    }

    /// Whether each of Open Recent's items as last shown can be opened ([`recent_states`]).
    fn recent_states(&self) -> [Option<bool>; recents::MOST] {
        recent_states(&self.recents, &self.menu_recents)
    }

    /// The keys that open a folder and a raw, as the platform writes them.
    fn open_keys(&self, ctx: &egui::Context) -> library::Keys {
        let words = translator(ctx);
        let os = ctx.os();
        library::Keys {
            folder: self.keymap.tip(ActionId::OPEN_FOLDER, os, &words),
            files: self.keymap.tip(ActionId::OPEN, os, &words),
            import: self.keymap.tip(ActionId::IMPORT, os, &words),
        }
    }

    /// Whether `tool`'s section is open: as the person left it, kept in `[edit.sections]`,
    /// else as its declaration has it at first (`ToolDefinition::open_at_first`); while
    /// Find Tool… is open, whether it was opened in the search, every tool found closed at
    /// first.
    fn section_open(&self, tool: &ToolDefinition) -> bool {
        if let Some(search) = &self.find {
            return search.opened.contains(tool.id);
        }
        self.sections
            .get(tool.id)
            .copied()
            .unwrap_or(tool.open_at_first)
    }

    /// Opens `tool`'s section if it is closed, or closes it, for this run and the next;
    /// `shift`, Shift held on its header, doing the opposite of Open one processing tool at
    /// a time ([`Shell::open_section`]).
    fn toggle_section(&mut self, tool: &ToolDefinition, shift: bool) {
        let open = self.section_open(tool);
        self.open_section(tool.id, !open, shift);
    }

    /// Keeps the section `id` open or closed, as [`Shell::open_section`] does with no Shift.
    fn set_section_open(&mut self, id: &str, open: bool) {
        self.open_section(id, open, false);
    }

    /// Keeps the section `id` open or closed, for this run and the next. Opening a
    /// processing tool's closes the other processing tools' sections in the tab shown,
    /// where Open one processing tool at a time is on, or off with `shift`, as darktable's
    /// Shift-click on a header (`dt_iop_gui_set_expanded`): never a utility's, nor another
    /// tab's, and a section closed closes alone.
    fn open_section(&mut self, id: &str, open: bool, shift: bool) {
        if open && self.single_tool != shift && layout::processing(id) {
            let shown = self.shown_tab();
            let others: Vec<&'static str> = (apertrust_tools::TOOLS.iter())
                .map(|tool| &tool.definition().tool)
                .filter(|tool| tool.id != id && shown.is_some_and(|tab| tab.holds(tool.id)))
                .filter(|tool| self.section_open(tool))
                .map(|tool| tool.id)
                .collect();
            for other in others {
                self.keep_section_open(other, false);
                self.closed.push(other);
            }
        }
        self.keep_section_open(id, open);
    }

    /// Keeps the section `id` open or closed alone; while Find Tool… is open, for the search
    /// alone, so the tab comes back as it was (decision 96).
    fn keep_section_open(&mut self, id: &str, open: bool) {
        if let Some(search) = &mut self.find {
            match open {
                true => search.opened.insert(id.to_owned()),
                false => search.opened.remove(id),
            };
            return;
        }
        if self.sections.get(id) != Some(&open) {
            self.sections.insert(id.to_owned(), open);
        }
    }

    /// Why the picker `active` turns off, where another's opening closed its tool's section
    /// since the last call, by the rule its own header's close follows ([`cursors::closed`];
    /// decision 104): a header's toggle, a reveal or Find Tool…'s, whichever opened it; or
    /// a reveal that closed the tab's other sections ([`Shell::reveal_in`]).
    fn closed_picker(&mut self, active: Option<PickerRef>) -> Option<cursors::Ended> {
        let closed = std::mem::take(&mut self.closed);
        closed.iter().find_map(|tool| cursors::closed(tool, active))
    }

    /// Opens `tool`'s section where a tab lists it, as Shift-click on a step's History
    /// line asks, after darktable's Shift-click on a history item,
    /// which switches to the tool's group and expands it: the first tab that lists it is
    /// chosen, the section opened, for this run and the next, and scrolled to as the tab
    /// shows. A hidden tool is revealed in the Hidden tab, shown for the moment where Show
    /// Hidden Tools is off (decision 96). Anything else, as an operation's unowned
    /// parameters, changes nothing.
    fn reveal(&mut self, tool: &'static str) {
        self.reveal_in(tool, self.workspace.holding(tool));
    }

    /// Opens `tool`'s section in the tab shown at `tab`, chosen, as [`Shell::reveal`] does in
    /// the first tab that lists it; a hidden tool's in the Hidden tab, where `tab` is none.
    /// Every other open section of that tab, pinned or scrolling, is closed, as its header
    /// would close it, so the tool is the only one open there; other tabs are left as they
    /// are, and nothing reopens them.
    fn reveal_in(&mut self, tool: &'static str, tab: Option<usize>) {
        if tab.is_none() && !self.workspace.hides(tool) {
            return;
        }
        // Shown in its tab, so Find Tool…'s search, which would hide it, closes; never
        // where nothing is revealed.
        self.find = None;
        match tab {
            Some(tab) => self.choose_tab(tab),
            None => self.choose_hidden(),
        }
        let others: Vec<&'static str> = (self.shown_tab().into_iter())
            .flat_map(layout::Tab::tools)
            .filter(|&id| id != tool)
            .filter(|id| declaration(id).is_some_and(|other| self.section_open(other)))
            .collect();
        for other in others {
            self.keep_section_open(other, false);
            self.closed.push(other);
        }
        self.set_section_open(tool, true);
        self.reveal = Some(tool);
        // The header a move earlier asked the focus for, in this tab too, gives way: never
        // scrolled to after the section revealed.
        self.focus_section = None;
        self.reveal_header = None;
    }

    /// What `definition`'s header is given by the shell (decision 93): its section open as
    /// kept, or as declared at first, peeking while `peek` holds, ⋯ holding its declared
    /// items as the menu builder lists them, then the layout's ([`Shell::layout_head`]),
    /// with the keymap's keys, enabled as `state` says, while Find Tool… is open where
    /// the tool lives ([`Shell::found`]), and for a tool with presets their folder.
    fn head(
        &self,
        ctx: &egui::Context,
        definition: &ToolDefinition,
        state: &State,
        peek: bool,
    ) -> tools::Head {
        let head = tools::Head {
            open: self.section_open(definition),
            peek,
            options: menus::options(ctx, definition.id, &self.keymap, state),
            enabled: true,
            photo: None,
            layout: None,
            found: self.found(ctx, definition.id),
            presets: (definition.presets)
                .then(|| {
                    let alerts = dialog_host::platform::shows_alerts(ctx.os());
                    self.presets.menu(definition.id, alerts)
                })
                .flatten(),
        };
        head.with_layout(self.layout_head(ctx, definition.id, state))
    }

    /// The Styles tool's header (decision 106): its declared ⋯ item, Create a Style…, then its
    /// own, Mode ▸ and the later ones (`styles::tool::options`), then the layout's.
    fn styles_head(&self, ctx: &egui::Context, state: &State) -> tools::Head {
        let definition = &styles::tool::declared().tool;
        let mut options = menus::options(ctx, definition.id, &self.keymap, state);
        let (mode, given) = (self.style_mode, self.style_mode_given);
        options.extend(styles::tool::options(&translator(ctx), mode, given));
        let head = tools::Head {
            open: self.section_open(definition),
            peek: false,
            options,
            enabled: true,
            photo: None,
            layout: None,
            found: self.found(ctx, definition.id),
            presets: None,
        };
        head.with_layout(self.layout_head(ctx, definition.id, state))
    }

    /// What the workspace's layout gives `tool`'s header (decisions 83 and 96): where it is,
    /// and ⋯'s layout items, enabled as `state` says, for ⋯ to end with
    /// ([`menus::layout_items`]); nothing while a modal dialog is open, so screen readers
    /// are offered no move either.
    fn layout_head(&self, ctx: &egui::Context, tool: &'static str, state: &State) -> tools::Head {
        let state = State {
            section: self.placing(tool).filter(|_| !state.modal),
            ..*state
        };
        let receiving = self.workspace.receiving();
        let tabs: Vec<menus::TabItem> = (self.workspace.tabs().iter().zip(receiving))
            .map(|(tab, receives)| menus::TabItem {
                name: tab_name(ctx, tab),
                enabled: receives,
            })
            .collect();
        tools::Head {
            options: menus::layout_items(ctx, tool, &self.keymap, &state, &tabs),
            layout: state.section,
            ..tools::Head::default()
        }
    }

    /// Carries out what the History section's header and list asked for beyond the
    /// session's commands: its header's toggle, and a tool's section opened ([`Shell::reveal`]),
    /// as Shift-click on a step asks; returns the registry action its ↺ or ⋯ ran, Reset Edit
    /// or one of its items, run as its button runs it. The rocker's toggle is sent as its
    /// tool's rocker's change ([`edit_tab`]).
    fn history_asked(
        &mut self,
        pressed: Vec<tools::Pressed>,
        actions: &[history::Action],
        ctx: &egui::Context,
    ) -> Option<ActionId> {
        let mut run = None;
        for pressed in pressed {
            match pressed {
                tools::Pressed::Toggle => self.toggle_section(&history::declared().tool, false),
                tools::Pressed::Run(id) => run = Some(id),
                tools::Pressed::Tab(_)
                | tools::Pressed::Reset
                | tools::Pressed::Own(_)
                | tools::Pressed::Preset(_) => {}
            }
        }
        for action in actions {
            if let history::Action::Open(tool) = action {
                self.reveal(tool);
                ctx.request_repaint();
            }
        }
        run
    }

    /// A History step's menu (decision 91; `menus::Place::Step`): opened where a step's line
    /// asked for it this frame in `actions`, drawn while open, its items enabled from `state`
    /// with what each can do on the step in `history` (`history::stepping`), for the photo
    /// `photo` it opens on ([`context_popup`]). Returns the one command its choice sends, the
    /// step its target: Go to Step `GoTo`, Compress up to Here `Compress { up_to }` and
    /// Truncate after Here `Truncate { after }`, which the session refuses where the step
    /// has gone by then; Show Tool reveals the step's tool, as Shift-click does, and sends
    /// nothing ([`Shell::reveal`]). A choice its step no longer takes, the history having
    /// changed under the menu, does nothing.
    fn step_menu(
        &mut self,
        ctx: &egui::Context,
        actions: &[history::Action],
        history: Option<&History>,
        state: &State,
        photo: Option<&Path>,
    ) -> Option<Command> {
        let id = egui::Id::unique("history step menu");
        let kept = id.with("step");
        let asked = actions.iter().find_map(|action| match action {
            history::Action::Menu(menu) => Some(*menu),
            _ => None,
        });
        if let Some(asked) = asked {
            ctx.data_mut(|d| d.insert_temp(kept, asked));
        }
        let menu = asked.or_else(|| ctx.data(|d| d.get_temp::<history::StepMenu>(kept)))?;
        let state = State {
            step: history::stepping(history, menu.step, menu.tool.is_some()),
            ..*state
        };
        let opened = asked.map(|asked| Opened {
            place: menus::Place::Step,
            target: menus::Target::Step {
                number: asked.number,
            },
            anchor: egui::Rect::from_min_size(asked.at, egui::Vec2::ZERO),
            opener: Some(asked.line),
        });
        let chosen = context_popup(ctx, id, opened, &self.keymap, &state, photo);
        let action = chosen
            .and_then(actions::action)
            .filter(|a| a.enabled(&state));
        let Some(Emit::Intent(Intent::HistoryStep(item))) = action.map(|a| &a.emits) else {
            return None;
        };
        let step = Some(menu.step);
        match item {
            StepItem::GoTo => Some(Command::GoTo { step }),
            StepItem::ShowTool => {
                if let Some(tool) = menu.tool {
                    self.reveal(tool);
                    ctx.request_repaint();
                }
                None
            }
            StepItem::Compress => Some(Command::Compress { up_to: step }),
            StepItem::Truncate => Some(Command::Truncate { after: step }),
        }
    }

    /// Whether the tab shown lists the tool a History line opened, which its sections
    /// scroll to this frame ([`Shell::reveal`]).
    fn revealing(&self) -> bool {
        let shown = self.shown_tab();
        self.reveal
            .is_some_and(|tool| shown.is_some_and(|tab| tab.holds(tool)))
    }

    /// Whether `tool`'s collapsible group `group` is open: as the user left it, or
    /// closed (decision 29), but a utility's its declaration opens at first, as Export's
    /// Global options (decision 90).
    fn group_open(&self, tool: &str, group: &str) -> bool {
        let first = tools::GROUP_OPEN || apertrust_tools::utility::opens(tool, group);
        self.group_open_or(tool, group, first)
    }

    /// Whether `tool`'s collapsible group `group` is open: as the user left it, or
    /// `default`, as Collections' Folders, open in folder mode, where it is Collections
    /// alone; while Find Tool… is open, as the search left it first.
    fn group_open_or(&self, tool: &str, group: &str, default: bool) -> bool {
        let searched = (self.find.as_ref())
            .and_then(|search| search.groups.get(&(tool.to_owned(), group.to_owned())));
        let kept = self.groups.get(tool).and_then(|groups| groups.get(group));
        searched.or(kept).copied().unwrap_or(default)
    }

    /// Opens or closes `tool`'s collapsible group `group`, for this run and the next.
    /// Resetting the tool leaves it as it is.
    fn toggle_group(&mut self, tool: &str, group: &str) {
        let open = !self.group_open(tool, group);
        self.set_group_open(tool, group, open);
    }

    /// Keeps `tool`'s collapsible group `group` open or closed, for this run and the next;
    /// while Find Tool… is open, for the search alone.
    fn set_group_open(&mut self, tool: &str, group: &str, open: bool) {
        // While Find Tool… is open, for the search alone, so the tab comes back as it was.
        if let Some(search) = &mut self.find {
            search
                .groups
                .insert((tool.to_owned(), group.to_owned()), open);
            return;
        }
        let groups = self.groups.entry(tool.to_owned()).or_default();
        groups.insert(group.to_owned(), open);
    }

    /// Whether Collections and its Folders are open, as the user left them.
    fn collections_open(&self) -> library::Open {
        library::Open {
            collections: self.section_open(&library::declared().tool),
            folders: self.group_open_or(library::ID, library::FOLDERS, library::FOLDERS_OPEN),
        }
    }

    /// Opens or closes Collections, or its Folders, as Collections' header or the Folders'
    /// row asked (`library::Action::Toggle`, `ToggleFolders`), for this run and the next.
    fn toggle_collections(&mut self, folders: bool) {
        let open = self.collections_open();
        if folders {
            self.set_group_open(library::ID, library::FOLDERS, !open.folders);
        } else {
            self.set_section_open(library::ID, !open.collections);
        }
    }

    /// Whether the Tools panel shows the Scopes section: the tab shown holds it, pinned
    /// in the Default workspace's editing tabs.
    fn scopes_shown(&self) -> bool {
        self.shown_tab().is_some_and(|tab| tab.holds(scopes::ID))
    }

    /// Applies what the Scopes section asked for, for this run and the next.
    fn scopes_change(&mut self, change: scopes::Change) {
        match change {
            scopes::Change::Toggle => self.toggle_section(&scopes::declared().tool, false),
            scopes::Change::View(action) => self.scopes.apply(action),
        }
    }

    /// What the session is to count of each frame for the Scopes section as it stands
    /// ([`scopes::wanted`]); asked whether a photo is open or not, so a photo's first frame
    /// is counted as it renders.
    fn scopes_wanted(&self) -> Option<Graphs> {
        let open = self.section_open(&scopes::declared().tool);
        scopes::wanted(self.scopes_shown(), open, self.scopes)
    }

    /// The Tools panel's edge, for the panel in a window `window` points wide, on the side
    /// towards the Viewer: at the width the user dragged it to, or the theme's, within
    /// [`panel_widths`], the same at either side; `name` is `tools-panel-width`'s message,
    /// for screen readers.
    fn panel_edge<'a>(&self, ctx: &egui::Context, window: f32, name: &'a str) -> PanelEdge<'a> {
        let width = self.panel_width.unwrap_or(theme(ctx).sizes.tools_panel);
        PanelEdge::new(name, width, panel_widths(window)).at_start(self.panel_position.at_start())
    }

    /// The Tools panel's egui panel where the shell keeps it, `width` points wide, laid out
    /// before the Browser so that on the Browser's side it takes the outer place, at the
    /// window's edge (`docs/gui.md`, Its position).
    fn panel_frame(&self, width: f32) -> egui::Panel {
        match self.panel_position {
            ToolsPanelPosition::Left => egui::Panel::left("tools panel"),
            ToolsPanelPosition::Right => egui::Panel::right("tools panel"),
        }
        .exact_size(width)
        .resizable(false)
    }

    /// The Browser's edge, for a window `window` points in size: at the rows or columns
    /// the user dragged it to where it is, as many as fit in half the window's height at
    /// the bottom or half its width at a side (`docs/gui.md`, Its size).
    fn browser_edge(&self, ctx: &egui::Context, window: egui::Vec2) -> BrowserEdge {
        let (size, position) = (self.browser.thumbnails, self.browser.position);
        let room = if position.is_column() {
            window.x
        } else {
            window.y
        };
        let labels = self.browser.labels;
        let most = browser_lines(ctx, position, size, labels, room / 2.0);
        BrowserEdge::new(self.browser.lines(), most, size)
            .labels(labels)
            .position(position)
    }

    /// The Browser's egui panel where the shell keeps it, laid out after the Tools panel
    /// so that on the panel's side it lies between the photo and the Tools panel: as thick as the
    /// lines its edge gives this frame, a drag in progress included. With it, the edge, to
    /// show after the Viewer, and those lines.
    fn browser_frame(&self, ctx: &egui::Context) -> (egui::Panel, BrowserEdge, usize) {
        let browser = self.browser;
        let edge = self.browser_edge(ctx, ctx.content_rect().size());
        let lines = edge.lines(ctx);
        let panel = match browser.position {
            BrowserPosition::Bottom => egui::Panel::bottom("browser"),
            BrowserPosition::Left => egui::Panel::left("browser"),
            BrowserPosition::Right => egui::Panel::right("browser"),
        }
        .exact_size(browser_thickness(
            ctx,
            browser.position,
            browser.thumbnails,
            browser.labels,
            lines,
        ))
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE);
        (panel, edge, lines)
    }

    /// Keeps the rows or columns the Browser's edge was dragged to, or goes back to one.
    fn resize_browser(&mut self, action: BrowserEdgeAction) {
        self.browser.keep_lines(match action {
            BrowserEdgeAction::Resize(lines) => lines,
            BrowserEdgeAction::Reset => 1,
        });
    }

    /// Keeps the width the Tools panel's edge was dragged to, for this run and the next, or
    /// goes back to the theme's on a double-click.
    fn resize_panel(&mut self, action: PanelEdgeAction) {
        self.panel_width = match action {
            PanelEdgeAction::Resize(width) => Some(width),
            PanelEdgeAction::Reset => None,
        };
    }

    /// What the actions' availability depends on this frame; `photo` and `edited` come
    /// from the session mirror.
    fn state(&self, ctx: &egui::Context, photo: bool, edited: bool) -> State {
        let recents = self.recent_states();
        State {
            view: self.view,
            photo,
            // The app's, from the session's mirror ([`App::shell_state`]).
            waiting: false,
            editable: false,
            tool_actions: 0,
            view_only: false,
            edited,
            // The app's, from the photo's edit and the edit copied ([`App::shell_state`]).
            styles: false,
            copy: false,
            apply: false,
            // The app's, from the photo's history ([`App::shell_state`]).
            undo: false,
            redo: false,
            compress: false,
            truncate: false,
            discard: false,
            unreadable: false,
            discard_why: None,
            // The app's, from the photo ([`App::shell_state`]).
            exportable: photo,
            text: Focus::of(ctx) == Focus::Text,
            // The app's, from the mirror ([`App::shell_state`]).
            select: actions::Selectable::default(),
            // The app's, from the mirror ([`App::shell_state`]).
            rating: None,
            next: false,
            previous: false,
            // One photo until the catalogue.
            photos: usize::from(photo),
            // The app's, from the selection ([`App::shell_state`]).
            exported: usize::from(photo),
            // The app's, from the folder and the photo it holds ([`App::shell_state`]).
            opened: false,
            recents,
            // While Find Tool… is open, the tabs give way to its field: their keys and Tools
            // Panel Tab's items do nothing.
            tabs: match self.find {
                Some(_) => [false; layout::MOST_TABS],
                None => self.workspace.enabled(),
            },
            hidden_tab: (self.find.is_none() && self.hidden_shown()).then_some(self.hidden_chosen),
            show_hidden: self.show_hidden,
            scale: ctx.zoom_factor(),
            zoom_in: self.zoom_to_step(zoom::ZoomStep::In).is_some(),
            zoom_out: self.zoom_to_step(zoom::ZoomStep::Out).is_some(),
            fitted: self.zoom.scale == zoom::Scale::Fit,
            at_100: self.zoom.scale == zoom::Scale::Factor(1.0),
            zoomed: (self.room).is_some_and(|room| zoom::overflows(&room.place(&self.zoom))),
            dialog: self.about.is_open() || self.customising.is_some() || self.inside.is_some(),
            // About is modal over the window, and so are the Toolbar's customise mode and a
            // task inside the main window; the open dialog and the host's dialogs are the
            // app's ([`with_dialogs`]).
            modal: self.about.is_open() || self.customising.is_some() || self.inside.is_some(),
            // The host's, with the focus ([`with_dialogs`]); a task inside the main window
            // holds it as a dialog's own window would: what acts on the window or its photo
            // rests, and Close Window closes the task (decision 114).
            dialog_window: self.inside.is_some(),
            full_screen: ctx.input(|i| i.viewport().fullscreen).unwrap_or(false),
            toolbar_labels: self.labels_shown(),
            toolbar_kept: match &self.customising {
                Some(draft) => draft.resettable(),
                None => self.workspace.keeps_toolbar(),
            },
            customising: self.customising.is_some(),
            toolbar_place: (self.customising.as_ref())
                .and_then(|draft| Some((draft.selected()?, draft.list().len()))),
            panel_tab: self.panel_tab,
            workspace: actions::workspace(&self.workspace.id),
            workspace_given: self.workspace_given,
            show_hidden_given: self.show_hidden_given,
            panel_position: self.panel_position,
            panel_position_given: self.panel_position_given,
            section: self
                .focused_section(ctx)
                .and_then(|tool| self.placing(tool)),
            // A History step's menu's own, as it opens ([`Shell::step_menu`]).
            step: None,
            // A job's row's menu's own, as it is built (`jobs::Do::Menu`).
            job: None,
            browser: self.browser,
            // The app's, from the folder it shows ([`App::shell_state`]).
            shown: false,
            background: Background::of(theme(ctx).colors.photo_surround),
            guides: self.guides,
            guide: self.guide.kind,
            guide_flip: self.guide.flip,
            escape_kept: self.escape_kept,
        }
    }

    /// Alt with a top-level menu's access key, pressed this frame where the menus are
    /// drawn: opens the menu button's menu with that menu expanded, before any widget sees
    /// the press (decision 39), unless a dialog is open.
    fn access_key(&mut self, ctx: &egui::Context, state: &State) {
        if !self.drawn_menus || state.dialog {
            return;
        }
        let Some(anchor) = Toolbar::menu_anchor(ctx) else {
            return;
        };
        let mut request = None;
        let mut shown = None;
        let opened = apertrust_ui::access_key::pressed(ctx, |letter| {
            let request = request.get_or_insert_with(|| {
                let recents = self.recent_items(ctx);
                let paths: Vec<PathBuf> = recents.iter().map(|item| item.path.clone()).collect();
                let state = State {
                    recents: recent_states(&self.recents, &paths),
                    ..*state
                };
                shown = Some(paths);
                let workspaces = self.workspace_items(ctx);
                let lists = menus::Lists {
                    recents: &recents,
                    workspaces: &workspaces,
                };
                menus::request(ctx, &self.keymap, &state, lists, &self.steps, anchor)
            });
            let menu = request.access_key(letter)?.to_owned();
            Some(request.clone().expanded(menu))
        });
        if let Some(request) = opened {
            self.menu_recents = shown.unwrap_or_default();
            popup::open(ctx, Toolbar::menu_popup(), request);
        }
    }

    /// Draws the open popups, once a frame on every platform, as the popup service needs,
    /// and returns the action chosen in the menu button's menu, if one was this frame.
    fn popups(&self, ctx: &egui::Context) -> Option<ActionId> {
        popup::show(ctx);
        match popup::answer(ctx, Toolbar::menu_popup())? {
            popup::Answer::Chosen(id) => menus::chosen(&id),
            popup::Answer::Dismissed => None,
        }
    }

    /// Asks for the menu button's menu to close after the frame ([`Shell::open_menu`]) when
    /// the frame's keys ran an action, `pressed`, but its own: the menu, built as it
    /// opened, would show what that action changed as it was before.
    fn close_menu(&mut self, pressed: &[ActionId]) {
        if pressed.iter().any(|id| *id != ActionId::MENU) {
            self.close_menu = true;
        }
    }

    /// After the frame's actions, with `state` as they left it: closes the menu button's
    /// menu where a key ran an action, giving the focus back to what had it, and whenever a
    /// dialog is open, leaving the dialog the focus. Then opens it at its top, as the menu
    /// button or F10 asked during the frame, under the menu button as last drawn and with
    /// what can run in `state`; F10 closes it where it is open.
    fn open_menu(&mut self, ctx: &egui::Context, state: &State) {
        let id = Toolbar::menu_popup();
        let close = std::mem::take(&mut self.close_menu);
        if state.dialog {
            self.menu = false;
            popup::dismiss(ctx, id);
            return;
        }
        if close {
            popup::close(ctx, id);
        }
        // Open Recent's choices go by the list it shows: the recents as they are while the
        // menu is closed, as it was built while open.
        if self.drawn_menus && !popup::is_open(ctx, id) {
            self.menu_recents = self
                .recent_folders()
                .iter()
                .map(|r| r.path.to_owned())
                .collect();
        }
        if !std::mem::take(&mut self.menu) || !self.drawn_menus {
            return;
        }
        if popup::is_open(ctx, id) {
            popup::close(ctx, id);
        } else if let Some(anchor) = Toolbar::menu_anchor(ctx) {
            let recents = self.show_recents(ctx);
            let state = State {
                recents: self.recent_states(),
                ..*state
            };
            let steps = &self.steps;
            let workspaces = self.workspace_items(ctx);
            let lists = menus::Lists {
                recents: &recents,
                workspaces: &workspaces,
            };
            let request = menus::request(ctx, &self.keymap, &state, lists, steps, anchor);
            popup::open(ctx, id, request);
        }
    }

    /// The Toolbar, its list's items from what can be placed (decision 92, [`toolbar::set`]),
    /// each action from the registry: what can't run is drawn disabled, and each tooltip
    /// carries its keys. With `title_bar`, the room the window's buttons take at its start,
    /// it is the window's title bar; with `caption`, it draws the caption buttons at its
    /// end, Restore in place of Maximise where `caption` says the window is maximised.
    /// Returns what was asked for, to run after the frame.
    fn toolbar(
        &self,
        ui: &mut egui::Ui,
        state: &State,
        saved: SaveState<'_>,
        title_bar: Option<f32>,
        caption: Option<bool>,
        jobs: &[apertrust_ui::components::Job],
    ) -> Option<FromToolbar> {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        if let Some(draft) = &self.customising {
            return self.customising_toolbar(ui, draft, saved, title_bar, caption, jobs);
        }
        // Under a task inside the main window the actions rest, drawn as they are without it,
        // never greyed, and at rest under the pointer (decision 114): what the task alone
        // holds them from is left out of their look.
        let resting = self.inside.is_some();
        let at_rest = State {
            dialog: false,
            modal: false,
            dialog_window: false,
            ..*state
        };
        let state = if resting { &at_rest } else { state };
        // The photo's history alone for Undo and Redo: a click takes the focus from a text
        // field first.
        let can = |action: &actions::Action| match action.id {
            ActionId::UNDO => state.undo && action.enabled(state),
            ActionId::REDO => state.redo && action.enabled(state),
            _ => action.enabled(state),
        };
        // The workspace's list (decision 92), what this build lacks skipped.
        let listed = toolbar::listed(self.workspace.toolbar().iter().map(String::as_str));
        let mut tips: Vec<(ToolbarAction, String)> = Vec::new();
        tips.extend(
            self.keymap
                .tip(ActionId::MENU, ctx.os(), &words)
                .map(|tip| (ToolbarAction::Menu, tip)),
        );
        let entries = listed.iter().filter_map(|placed| {
            let entry = match (placed.kind, placed.id) {
                (toolbar::Kind::Part, "jobs") => ToolbarEntry::Jobs,
                (toolbar::Kind::Part, "save-state") => ToolbarEntry::SaveState,
                (toolbar::Kind::Part, "cursors") => ToolbarEntry::Cursors,
                (toolbar::Kind::Spacing, "space") => ToolbarEntry::Space,
                (toolbar::Kind::Spacing, _) => ToolbarEntry::FlexibleSpace,
                (toolbar::Kind::Part, _) => return None,
                (toolbar::Kind::App | toolbar::Kind::Tool(_), id) => {
                    let action = actions::named(id)?;
                    let (mut name, word) = placed.words.map_or_default(|message| {
                        (words.text(message), toolbar::word(&words, message))
                    });
                    // Apply edit says how many photos it applies to, as its menu item does.
                    if action.id == ActionId::APPLY_EDIT {
                        name = menus::words(action, &self.steps, state, &words);
                    }
                    let mut button = ToolbarButton::new(action.id.0, placed.icon?, name)
                        .label(word)
                        .enabled(can(action))
                        .at_rest(resting)
                        .folds_first(placed.folds_first())
                        .folds_last(TOOLBAR_LAST.contains(&action.id));
                    // On while what it turns on is, as its menu item's check mark says.
                    if let Some(on) = action.checked(state) {
                        button = button.toggled(on);
                    }
                    // Import…'s dot while a card with new photos is in (decision 85).
                    if action.id == ActionId::IMPORT {
                        button = button.dot(self.card.as_ref().map(|card| card.words(&words)));
                    }
                    // Apply edit's line, what it applies: "Copied from IMG_2041.ARW: 5 tools".
                    if action.id == ActionId::APPLY_EDIT {
                        button = button.tip(self.copied.as_ref().map(|copied| copied.tip(&words)));
                    }
                    // A menu of its own (decision 92): a submenu under », named in its
                    // tooltip.
                    if let Some(menu) = menus::action_menu(action.id.0) {
                        let entries = menus::folded(menu, ctx.os(), &self.keymap, state, &words);
                        let ids = menus::held(menu.folded).into_iter().map(|id| id.0);
                        button = button.menu(entries, ids.collect(), words.text(menu.tip));
                    }
                    if let Some(tip) = self.keymap.tip(action.id, ctx.os(), &words) {
                        tips.push((ToolbarAction::Button(action.id.0), tip));
                    }
                    ToolbarEntry::Button(button)
                }
            };
            // Each entry's id, which Customise Toolbar… from its menu starts selected; none
            // for a spacing, listed any number of times.
            Some((
                entry,
                (placed.kind != toolbar::Kind::Spacing).then_some(placed.id),
            ))
        });
        let (entries, items): (Vec<ToolbarEntry>, Vec<Option<&'static str>>) = entries.unzip();
        let mut bar = Toolbar::new()
            .entries(entries)
            .labels(self.toolbar_labels)
            .menu_button(self.drawn_menus)
            .menu_button_style(self.menu_button)
            .jobs(Jobs::new(jobs).file_manager(reveal::FILE_MANAGER))
            .saved(saved);
        if let Some(inset) = title_bar {
            bar = bar.title_bar(true).start_inset(inset);
        }
        if let Some(maximised) = caption {
            bar = bar
                .caption_buttons(Some(self.caption_style))
                .maximised(maximised);
        }
        for (button, keys) in &tips {
            bar = bar.shortcut(*button, keys);
        }
        // The cursors' well, between the actions and the end (decision 104).
        let well = self.well(&ctx, state.photo);
        // Under a task inside the main window » and the well open nothing, drawn at rest.
        let shown = well.with(|cursors| {
            (bar.cursors(cursors.at_rest(resting)))
                .at_rest(resting)
                .show(ui)
        });
        let window = |gesture| Some(FromToolbar::Window(gesture));
        // Under a task inside the main window only the jobs spinner, the save state, the
        // menu button and the window's own controls act; its drawn close closes the task
        // first.
        let shown = shown.filter(|shown| {
            !resting
                || !matches!(
                    shown,
                    ToolbarAction::Cursors(_)
                        | ToolbarAction::ContextMenu(_)
                        | ToolbarAction::Button(_)
                )
        });
        match shown? {
            ToolbarAction::Cursors(action) => match well.answer(action)? {
                cursors::Answer::Choose(cursor) => Some(FromToolbar::Cursor(cursor)),
                cursors::Answer::Again(cursor) => Some(FromToolbar::CursorAgain(cursor)),
            },
            ToolbarAction::MoveWindow => window(TitleBar::Move),
            ToolbarAction::TitleBarDoubleClick => window(TitleBar::DoubleClick),
            ToolbarAction::WindowMenu => window(TitleBar::Menu),
            ToolbarAction::ContextMenu(menu) => Some(FromToolbar::Menu(ToolbarAsked {
                item: menu.entry.and_then(|at| items.get(at).copied().flatten()),
                at: menu.at,
                opener: menu.opener,
            })),
            ToolbarAction::Minimise => window(TitleBar::Minimise),
            ToolbarAction::MaximiseOrRestore => window(TitleBar::MaximiseOrRestore),
            // Closing the window quits, through the app's way out; with a task inside the
            // main window it closes the task first.
            ToolbarAction::Close if resting => Some(FromToolbar::Action(ActionId::CLOSE_WINDOW)),
            ToolbarAction::Close => Some(FromToolbar::Action(ActionId::QUIT)),
            ToolbarAction::Jobs => Some(FromToolbar::Jobs),
            ToolbarAction::NotSaved => Some(FromToolbar::NotSaved),
            ToolbarAction::Menu => Some(FromToolbar::Action(ActionId::MENU)),
            // The edit state's, drawn only while customising ([`Shell::customising_toolbar`]).
            ToolbarAction::Edit(_) => None,
            ToolbarAction::Button(id) => {
                actions::named(id).map(|action| FromToolbar::Action(action.id))
            }
        }
    }

    /// The Toolbar in its edit state, as the customise mode draws `draft` (decision 92;
    /// `docs/gui.md`, The customise mode): every item enabled and at rest, its words and
    /// tooltip, a part's guard on a line of its own, what a drag's release does at each gap,
    /// and Done's tooltip naming the workspace. What the person did comes back as
    /// [`FromToolbar::Edit`]; the caption buttons still act on the window.
    fn customising_toolbar(
        &self,
        ui: &mut egui::Ui,
        draft: &customise::CustomiseToolbar,
        saved: SaveState<'_>,
        title_bar: Option<f32>,
        caption: Option<bool>,
        jobs: &[apertrust_ui::components::Job],
    ) -> Option<FromToolbar> {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let how = words.text("toolbar-customise-tip");
        let mut entries = Vec::new();
        let mut names = Vec::new();
        let mut tips = Vec::new();
        for id in draft.list() {
            let Some(placed) = toolbar::set().iter().find(|placed| placed.id == *id) else {
                continue;
            };
            let (entry, name, guard) = match (placed.kind, placed.id) {
                (toolbar::Kind::Part, "jobs") => (
                    ToolbarEntry::Jobs,
                    words.text("jobs-name"),
                    Some("toolbar-guard-jobs"),
                ),
                (toolbar::Kind::Part, "save-state") => (
                    ToolbarEntry::SaveState,
                    words.text("toolbar-save-state"),
                    Some("toolbar-guard-save-state"),
                ),
                (toolbar::Kind::Part, _) => (
                    ToolbarEntry::Cursors,
                    words.text("cursor-well"),
                    Some("toolbar-guard-cursors"),
                ),
                (toolbar::Kind::Spacing, "space") => {
                    (ToolbarEntry::Space, words.text("toolbar-space"), None)
                }
                (toolbar::Kind::Spacing, _) => (
                    ToolbarEntry::FlexibleSpace,
                    words.text("toolbar-flexible-space"),
                    None,
                ),
                (toolbar::Kind::App | toolbar::Kind::Tool(_), id) => {
                    let (Some(action), Some(icon)) = (actions::named(id), placed.icon) else {
                        continue;
                    };
                    let (name, word) = placed.words.map_or_default(|message| {
                        (words.text(message), toolbar::word(&words, message))
                    });
                    // A tool's own action is prefixed by its tool's title, as its tooltip is.
                    let name = match placed.kind {
                        toolbar::Kind::Tool(tool) if id.starts_with("tool-") => {
                            format!("{}: {name}", tools::title(&words, tool))
                        }
                        _ => name,
                    };
                    // Folding as at rest, so the fold marks are the Toolbar's own.
                    let button = ToolbarButton::new(action.id.0, icon, name.clone())
                        .label(word)
                        .folds_first(placed.folds_first())
                        .folds_last(TOOLBAR_LAST.contains(&action.id));
                    (ToolbarEntry::Button(button), name, None)
                }
            };
            let tip = match guard {
                Some(guard) => format!("{name}\n{how}\n{}", words.text(guard)),
                None => format!("{name}\n{how}"),
            };
            entries.push(entry);
            names.push(name);
            tips.push(tip);
        }
        // What a release does at each gap: to the start, or after the item before it.
        let mut release = vec![words.text("toolbar-customise-release-start")];
        release.extend(names.iter().map(|name| {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("item", name.as_str());
            words.text_with("toolbar-customise-release", Some(&args))
        }));
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("workspace", self.workspace_name(&ctx));
        let mut done = words.text_with("toolbar-customise-done-tip", Some(&args));
        if self.workspace.newer {
            done = format!("{done}\n{}", words.text("toolbar-customise-newer"));
        }
        let since = ctx.input(|i| i.time) - draft.started_at;
        let wiggle = f64::from(theme(&ctx).motion.wiggle_ms) / 1000.0;
        if !draft.still && since < wiggle {
            ctx.request_repaint();
        }
        let edit = apertrust_ui::components::Customising::new(names, tips)
            .selected(draft.selected())
            .marked(words.text("toolbar-customise-marked"))
            .release(release)
            .done(done, self.workspace.newer)
            .since(since, draft.still)
            .keep_focus(true);
        let mut bar = Toolbar::new()
            .entries(entries)
            .labels(draft.labels())
            .menu_button(self.drawn_menus)
            .menu_button_style(self.menu_button)
            .jobs(Jobs::new(jobs).file_manager(reveal::FILE_MANAGER))
            .saved(saved)
            .customising(edit);
        if let Some(inset) = title_bar {
            bar = bar.title_bar(true).start_inset(inset);
        }
        if let Some(maximised) = caption {
            bar = bar
                .caption_buttons(Some(self.caption_style))
                .maximised(maximised);
        }
        let well = self.well(&ctx, false);
        let window = |gesture| Some(FromToolbar::Window(gesture));
        match well.with(|cursors| bar.cursors(cursors).show(ui))? {
            ToolbarAction::Edit(edit) => Some(FromToolbar::Edit(edit)),
            ToolbarAction::Minimise => window(TitleBar::Minimise),
            ToolbarAction::MaximiseOrRestore => window(TitleBar::MaximiseOrRestore),
            // Closing the window cancels the mode, then quits, through the app's way out.
            ToolbarAction::Close => Some(FromToolbar::Action(ActionId::QUIT)),
            _ => None,
        }
    }

    /// The workspace shown's name in the interface's language.
    fn workspace_name(&self, ctx: &egui::Context) -> String {
        match self
            .workspaces
            .listed()
            .iter()
            .find(|w| w.id == self.workspace.id)
        {
            Some(listed) => match listed.name() {
                layout::Title::Message(message) => tr(ctx, &message),
                layout::Title::Own(name) => name,
            },
            None => self.workspace.id.clone(),
        }
    }

    /// The labels the Toolbar shows: the draft's while customising, else `toolbar.labels`.
    fn labels_shown(&self) -> bool {
        (self.customising.as_ref()).map_or(self.toolbar_labels, |draft| draft.labels())
    }

    /// Whether the app draws the window's frame now: on Windows and Linux
    /// (`caption_buttons`) while Use the system's title bar is off
    /// (`window.system_title_bar`; decision 39). The Toolbar is then the title bar, the
    /// caption buttons at its end, and the bands inside the window's edges resize it.
    fn draws_frame(&self) -> bool {
        self.caption_buttons && !self.system_title_bar
    }

    /// Whether the system draws the window's frame where the app would draw its own: on
    /// Windows and Linux with Use the system's title bar on.
    fn system_frame(&self) -> bool {
        self.caption_buttons && self.system_title_bar
    }

    /// The room the Toolbar keeps at its start for the window's buttons where the app draws
    /// the frame ([`Shell::draws_frame`]): none, the caption buttons being at its end, the
    /// Toolbar the title bar. Not the title bar (`None`) in full screen, where the frame
    /// is gone, nor where the system draws it.
    fn title_bar(&self, full_screen: bool) -> Option<f32> {
        (self.draws_frame() && !full_screen).then_some(0.0)
    }

    /// Whether the Toolbar draws the caption buttons, as the window is `maximised` or not,
    /// where it is the title bar (`title_bar`) of the frame the app draws: none on the Mac,
    /// in full screen or with the system's title bar.
    fn caption(&self, title_bar: Option<f32>, maximised: bool) -> Option<bool> {
        (self.draws_frame() && title_bar.is_some()).then_some(maximised)
    }

    /// The width of the bands inside the window's edges that resize it, where the app draws
    /// the frame ([`RESIZE_BAND`]); none where the system's frame resizes it.
    fn resize_band(&self) -> Option<f32> {
        self.draws_frame().then_some(RESIZE_BAND)
    }

    /// Whether the window, as `viewport` describes it, is to have the dialogs' shadow round
    /// it and their hairline inside its edge, which `apertrust-display` draws on Wayland
    /// alone (decision 39): where the app draws the frame ([`Shell::draws_frame`]), neither
    /// maximised nor in full screen. It stays while tiled, which winit 0.30 does not report.
    fn shadowed(&self, viewport: &egui::ViewportInfo) -> bool {
        self.draws_frame() && resizable(viewport)
    }

    /// Puts the main window into the Toolbar's customise mode (decision 92), `item` the one
    /// the toolbar menu opened on selected, and says so.
    fn start_customising(&mut self, item: Option<&str>, ctx: &egui::Context) {
        if self.customising.is_some() {
            return;
        }
        let draft = customise::CustomiseToolbar::new(
            self.workspace.toolbar(),
            &self.workspace.default_toolbar(),
            self.workspace.keeps_toolbar(),
            self.toolbar_labels,
            item,
            ctx.input(|i| i.time),
            apertrust_display::reduce_motion(),
        );
        let words = translator(ctx);
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("workspace", self.workspace_name(ctx));
        args.set("count", draft.list().len());
        self.say(words.text_with("toolbar-customise-entered", Some(&args)));
        self.customising = Some(draft);
        ctx.request_repaint();
    }

    /// Leaves the customise mode: Done writes the draft once, the list through the
    /// workspace's file and the labels through the setting, only what changed; a cancel,
    /// from Esc, closing the window or Quit, writes nothing.
    fn finish_customising(&mut self, done: bool, ctx: &egui::Context) {
        let Some(draft) = self.customising.take() else {
            return;
        };
        popup::dismiss(ctx, Self::customise_menu_id());
        let words = translator(ctx);
        if !done {
            self.say(words.text("toolbar-customise-unchanged"));
            return;
        }
        let written = draft.written();
        if let Some(change) = written.list {
            self.move_toolbar(change, ctx);
        }
        if let Some(labels) = written.labels {
            self.toolbar_labels = labels;
        }
        self.say(words.text("toolbar-customise-saved"));
        ctx.request_repaint();
    }

    /// The customise menu's popup (decision 92).
    fn customise_menu_id() -> egui::Id {
        egui::Id::unique("customise menu")
    }

    /// What the Toolbar's edit state reported this frame, `edit`, made into a change of the
    /// draft, and the customise menu, opened as it asks and drawn while open, `state` what
    /// its items can do: the actions chosen in it are returned, to run as any action, but
    /// Add ▸'s, which change the draft here.
    fn customise(
        &mut self,
        ctx: &egui::Context,
        edit: Option<ToolbarEdit>,
        state: &State,
    ) -> Vec<ActionId> {
        let mut run = Vec::new();
        match edit {
            Some(ToolbarEdit::Select(at)) => {
                if let Some(draft) = &mut self.customising {
                    draft.select(Some(at));
                }
            }
            Some(ToolbarEdit::Move { from, to }) => self.move_item(from, to, ctx),
            Some(ToolbarEdit::Remove(at)) => self.remove_item(at, ctx),
            Some(ToolbarEdit::Done) => self.finish_customising(true, ctx),
            Some(ToolbarEdit::Cancel) => self.finish_customising(false, ctx),
            Some(ToolbarEdit::Menu(menu)) => self.open_customise_menu(ctx, menu, state),
            None => {}
        }
        let id = Self::customise_menu_id();
        if popup::is_open(ctx, id) {
            popup::show(ctx);
        }
        if let Some(popup::Answer::Chosen(chosen)) = popup::answer(ctx, id) {
            if let Some(item) = menus::toolbar_added(&chosen) {
                self.add_item(item, ctx);
            } else if let Some(action) = menus::chosen(&chosen) {
                run.push(action);
            }
        }
        run
    }

    /// Opens the customise menu where the edit state asked: on an item, which it selects,
    /// Add ▸ adding after it; in a gap, nothing selected, Add ▸ adding there.
    fn open_customise_menu(
        &mut self,
        ctx: &egui::Context,
        menu: apertrust_ui::components::EditMenu,
        state: &State,
    ) {
        let Some(draft) = &mut self.customising else {
            return;
        };
        let at = match menu.at {
            ToolbarSpot::Entry(at) => {
                draft.select(Some(at));
                at + 1
            }
            ToolbarSpot::Gap(at) => {
                // From the keys with nothing selected, at the start.
                draft.select(None);
                at
            }
        };
        self.adding_at = at;
        let state = State {
            toolbar_place: (draft.selected()).map(|at| (at, draft.list().len())),
            toolbar_kept: draft.resettable(),
            toolbar_labels: draft.labels(),
            ..*state
        };
        let words = translator(ctx);
        let anchor = egui::Rect::from_min_size(menu.pos, egui::Vec2::ZERO);
        let request =
            menus::customise(&self.keymap, &state, ctx.os(), &words, draft.list(), anchor);
        let request = match menu.opener {
            Some(opener) => request.opened_by(opener),
            None => request,
        };
        popup::open(ctx, Self::customise_menu_id(), request);
    }

    /// Moves the draft's item at `from` to `to`, and says so: "Undo moved after Redo, 5 of
    /// 15".
    fn move_item(&mut self, from: usize, to: usize, ctx: &egui::Context) {
        let Some(draft) = &mut self.customising else {
            return;
        };
        if !draft.move_item(from, to) {
            return;
        }
        let list = draft.list().to_vec();
        self.say(placed_words(ctx, "toolbar-customise-moved", &list, to));
    }

    /// Takes the draft's item at `at` out, and says so: "Undo removed".
    fn remove_item(&mut self, at: usize, ctx: &egui::Context) {
        let Some(draft) = &mut self.customising else {
            return;
        };
        let Some(id) = draft.remove(at) else {
            return;
        };
        let words = translator(ctx);
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("item", menus::add_words(&words, id));
        self.say(words.text_with("toolbar-customise-removed", Some(&args)));
    }

    /// Adds `item` where the customise menu opened, and says so: "Open… added after Redo, 7
    /// of 16".
    fn add_item(&mut self, item: &'static str, ctx: &egui::Context) {
        let Some(draft) = &mut self.customising else {
            return;
        };
        let Some(at) = draft.add(item, self.adding_at) else {
            return;
        };
        let list = draft.list().to_vec();
        self.say(placed_words(ctx, "toolbar-customise-added", &list, at));
    }

    /// Asks for the Import window (decisions 85, 86 and 113) with the import settings kept,
    /// its tool's groups as the person left them, the keys `--conf` gives, Source's place
    /// and folder last used and the recent folders for Folder's ⌄, which the app opens
    /// ([`App::open_task`]), choosing the card Open Import opens it for, else the card
    /// marked. It never acts on what is open, one photo and folder mode alike, but
    /// `$(FOLDER.OPEN)` is the folder the Browser shows.
    fn open_import(&mut self) {
        let places = Places {
            open_folder: self.folder_open.clone(),
            ..export::places()
        };
        let settings = self.import.settings(places);
        let groups = (self
            .groups
            .get(apertrust_tools::utility::import::ID)
            .cloned())
        .unwrap_or_default();
        let recents = (self.recent_folders().into_iter())
            .map(|recent| import::tool::Recent {
                path: recent.path.to_owned(),
                failed: match recent.missing {
                    Some(library::Missing::Failed(why)) => Some(why.to_owned()),
                    _ => None,
                },
                gone: recent.missing == Some(library::Missing::Gone),
            })
            .collect();
        let marked = self.card.as_ref().map(|card| card.mount_point.as_path());
        let card = self.card_come.as_deref().or(marked);
        let tool = import::tool::Tool::new(settings)
            .groups(groups)
            .given(self.import_given.iter().cloned())
            .source(&self.import.place, &self.import.folder)
            .card(card)
            .recents(recents);
        self.task = Some(Box::new(import::ImportSheet::with(None, tool)));
    }

    /// The task window for `content` (decision 113), sending through `send`: drawn with the
    /// settings as it opens, its column on the Tools panel's side at its kept width, opening
    /// at the size it was left at, else at its share of the main window, `ctx`'s, held to
    /// the monitor and its least ([`task::opening_size`]). winit gives no work area, so the
    /// monitor's size stands in for it.
    fn task_window(
        &self,
        content: Box<dyn task::Content>,
        send: task::Sender,
        ctx: &egui::Context,
    ) -> task::TaskWindow {
        let place = self.task_place();
        let main = ctx.content_rect().size();
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        let strip = if dialog_host::platform::draws_frame(ctx.os()) {
            dialog_host::FRAME
        } else {
            0.0
        };
        let kept = self.import_window.size.map(egui::Vec2::from);
        let size = task::opening_size(main, monitor, kept, content.least(), strip);
        task::TaskWindow::new(content, send, self.to_settings(ctx), place, size)
    }

    /// Where a task's column is, in either form: on the Tools panel's side at its kept
    /// width, its footer's buttons in this desktop's order.
    fn task_place(&self) -> task::Place {
        task::Place {
            column: self.sheet_column,
            at_start: self.panel_position.at_start(),
            order: self.sheet_order,
        }
    }

    /// Opens `content` inside the main window, `ctx`'s (decision 114), sending through
    /// `send`, drawn with the settings as it opens, `still` where the system asks for
    /// reduced motion. Returns its open flag.
    fn open_inside(
        &mut self,
        content: Box<dyn task::Content>,
        send: task::Sender,
        still: bool,
        ctx: &egui::Context,
    ) -> std::rc::Rc<std::cell::Cell<bool>> {
        let (place, settings) = (self.task_place(), self.to_settings(ctx));
        let inside = task::Inside::new(content, send, settings, place, still, ctx);
        let open = inside.open();
        self.inside = Some(inside);
        // Asked after the frame drew, it is drawn from the next.
        ctx.request_repaint();
        open
    }

    /// Closes the task inside the main window, if one is, sending what it sends as it goes
    /// and giving the focus back to what opened it. Returns whether one was open.
    fn close_inside(&mut self, ctx: &egui::Context) -> bool {
        let Some(inside) = self.inside.take() else {
            return false;
        };
        inside.close(ctx);
        true
    }

    /// Draws the task inside the main window, if one is, over the window below the
    /// Toolbar, `toolbar` (decision 114), doing what it asked as it asks, the job it
    /// started noted in this frame, and closing it as it asks.
    fn show_inside(&mut self, ctx: &egui::Context, toolbar: egui::Rect, jobs: &mut jobs::Mirror) {
        let Some(inside) = self.inside.as_mut() else {
            return;
        };
        let window = ctx.content_rect();
        let below =
            egui::Rect::from_min_max(egui::pos2(window.left(), toolbar.bottom()), window.max);
        let id = inside.id();
        let (asked, closed) = inside.show(ctx, below);
        for asked in asked {
            self.task_asked(id, asked, jobs);
        }
        if closed {
            self.close_inside(ctx);
        }
    }

    /// Notes the job a task window started, by its command's number (decision 85): quitting
    /// waits for it, its jobs window opens as it is added, and the photos it lands are kept
    /// for its destination to open as it ends.
    fn note_started(&mut self, number: u64, jobs: &mut jobs::Mirror) {
        self.landed.insert(number, Vec::new());
        jobs.starting(number);
    }

    /// Does what a task window asked (decision 113), `task` its id: writes its settings at
    /// once with no history step, keeps its tool's groups open or closed and its column's
    /// width, notes a job it started, and asks for the folder chooser on its window, which
    /// opens a later frame, once the disk has said what of its start is there; keeps the
    /// size its window was left at in whole points, as the schema has it.
    fn task_asked(&mut self, task: &'static str, asked: task::Asked, jobs: &mut jobs::Mirror) {
        match asked {
            task::Asked::Settings(settings) => {
                for (key, value) in &settings {
                    self.import.set(key, value);
                }
            }
            task::Asked::Groups(groups) => {
                let kept = self.groups.entry(task.to_owned()).or_default();
                for (group, open) in groups {
                    kept.insert(group.to_owned(), open);
                }
            }
            task::Asked::Column(width) => self.sheet_column = width,
            task::Asked::Started(number) => self.note_started(number, jobs),
            task::Asked::ChooseFolder(start) => {
                let start = start.as_deref().map(Path::display);
                self.import_folder = Some(start.map(|s| s.to_string()).unwrap_or_default());
            }
            task::Asked::Sized(size) => {
                self.import_window.size = Some([size.x.round(), size.y.round()]);
            }
        }
    }

    /// The scrim over the window below the Toolbar, `toolbar`, while customising (decision
    /// 92): an area of its own, never `egui::Modal`, which would block the Toolbar too,
    /// taking every press and drop there so the dimmed window takes no input, fading in over
    /// `open_ms`, at once with reduced motion.
    fn scrim(&self, ctx: &egui::Context, toolbar: egui::Rect) {
        let Some(draft) = &self.customising else {
            return;
        };
        let t = theme(ctx);
        let window = ctx.content_rect();
        let below =
            egui::Rect::from_min_max(egui::pos2(window.left(), toolbar.bottom()), window.max);
        let length = f64::from(t.motion.open_ms) / 1000.0;
        let since = ctx.input(|i| i.time) - draft.started_at;
        let shown = if draft.still || length <= 0.0 {
            1.0
        } else {
            (since / length).clamp(0.0, 1.0) as f32
        };
        if shown < 1.0 {
            ctx.request_repaint();
        }
        egui::Area::new(egui::Id::unique("customise scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(below.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(below.size(), egui::Sense::click_and_drag());
                ui.painter()
                    .rect_filled(rect, 0.0, t.colors.scrim.gamma_multiply(shown));
            });
    }

    /// Chooses `cursor`, as its face, its line in its group's list or its key asks; a
    /// picker cursor's picker turns on, unless it cannot turn on now, its cursor then never
    /// chosen, and the cursor is chosen as it does (`docs/cursors.md`, A cursor;
    /// [`App::follow_chosen_cursor`]). Its tool's section is neither opened nor scrolled to.
    fn choose_cursor(&mut self, cursor: cursors::Cursor, ctx: &egui::Context) {
        let words = translator(ctx);
        let cx = cursors::Context {
            why: self.pick_why.as_deref(),
            hidden: self.pick_hidden,
            settings: &self.tool_settings,
            photo: self.pick_photo.as_deref(),
            words: &words,
        };
        if cursors::registry()
            .entry(cursor)
            .is_some_and(|entry| cursors::ready(entry, &cx).is_err())
        {
            return;
        }
        self.cursors.choose(cursor);
    }

    /// Follows the picker on as `mirror` shows it (decision 104; `docs/cursors.md`, A
    /// cursor): its cursor chosen while it is on, whichever door turned it on, and Select,
    /// or the cursor the person chose, as it turns off; screen readers hear it turn on and
    /// off, with why where the person did not ask. A reason noted for a command the session
    /// has answered with the picker still on goes.
    fn follow_picker(&mut self, mirror: &Mirror, words: &Translator) {
        let open = mirror.photo.open();
        let (on, through) = (mirror.pickers.active(), mirror.pickers.through());
        if let Some(turned) = self.cursors.follow(on, open, through) {
            let text = cursors::turned_words(words, mirror.tools(), &turned, open, &mirror.values);
            self.cursors.say_turned(text);
        }
        self.cursors.answered(mirror.values.through);
    }

    /// The cursors' well as this frame draws it (decision 104): the mode's cursors with
    /// their words, keys and readiness; disabled while no photo is shown, `photo`.
    fn well(&self, ctx: &egui::Context, photo: bool) -> cursors::Well {
        let words = translator(ctx);
        let cx = cursors::Context {
            why: self.pick_why.as_deref(),
            hidden: self.pick_hidden,
            settings: &self.tool_settings,
            photo: self.pick_photo.as_deref(),
            words: &words,
        };
        cursors::Well::new(&self.cursors, &cx, &self.keymap, ctx.os(), photo)
    }

    /// The Tools panel's tab bar, each tab's tooltip with its keys, the tabs that cannot be
    /// chosen yet drawn disabled, the Hidden tab last while it shows (decision 96). Its ⋮
    /// holds Show Hidden Tools and Workspace ▸, enabled as `state` says, then the tab bar's
    /// own items ([`menus::tools_panel`]), and
    /// carries the dot while `changing`, the hidden tools that change the photo
    /// ([`Shell::hidden_changing`]), names any. Returns the action of the tab clicked or
    /// the item chosen.
    fn tab_bar(
        &mut self,
        ui: &mut egui::Ui,
        state: &State,
        changing: &[&'static str],
    ) -> Option<ActionId> {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        self.tab_menu(&ctx, state);
        if self.find.is_some() {
            self.find_bar(ui, &words);
            return None;
        }
        // A tab a build knows in the interface's language, one of a person's own as written,
        // then the Hidden tab while it shows.
        let hidden = self.hidden_shown().then(|| self.workspace.hidden_tab());
        let shown: Vec<&layout::Tab> = self.workspace.tabs().iter().chain(hidden).collect();
        let names: Vec<String> = shown.iter().map(|tab| tab_name(&ctx, tab)).collect();
        // The Hidden tab is chosen by its own action, after the twelve, and can always be
        // chosen, with nothing hidden saying so in its body.
        let hidden_at = hidden.is_some().then(|| self.workspace.tabs().len());
        let action = |i: usize| match hidden_at {
            Some(at) if i == at => Some(ActionId::PANEL_TAB_HIDDEN),
            _ => ActionId::PANEL_TABS.get(i).copied(),
        };
        let tabs: Vec<PanelTab> = shown
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(i, (tab, name))| PanelTab {
                icon: tab.icon,
                name,
                shortcut: action(i).and_then(|id| self.keymap.tip(id, ctx.os(), &words)),
                enabled: hidden_at == Some(i) || tab.enabled(),
            })
            .collect();
        let chosen = match hidden_at {
            Some(at) if self.hidden_chosen => at,
            _ => self.panel_tab,
        };
        let says = (!changing.is_empty()).then(|| hidden_change(&ctx, changing));
        // Where `--conf` sets Show Hidden Tools for this run, its item says so, as a
        // Settings row does, in place of the dot's words. Then Workspace ▸, as View ›
        // Workspace lists it.
        let given = self.show_hidden_given.then(|| utility::overridden(&words));
        let tip = given.as_deref().or(says.as_deref());
        let workspaces = self.workspace_items(&ctx);
        let add = (self.adding_to(None)).and_then(|tab| self.add_tool_entry(&ctx, tab));
        let items = menus::tools_panel(&ctx, &self.keymap, state, tip, &workspaces, add);
        match TabBar::new(&tabs, chosen, self.tab_names)
            .customise(false)
            .items(items)
            .dot(says.as_deref())
            .focus(self.focus_tab.take())
            .show(ui)
        {
            Some(TabBarAction::Select(i)) => action(i),
            Some(TabBarAction::ShowNames(on)) => {
                self.tab_names = on;
                None
            }
            Some(TabBarAction::Chosen(id)) => match menus::tool_added(&id) {
                Some((tab, tool)) => {
                    self.add_tool(tab, tool, state, &ctx);
                    None
                }
                None => menus::chosen(&id),
            },
            Some(TabBarAction::Menu(asked)) => {
                self.open_tab_menu(&ctx, asked.tab, asked.at, asked.opener);
                None
            }
            Some(TabBarAction::Customise) | None => None,
        }
    }

    /// The tab Add Tool ▸ adds to (decision 96): `asked`, a tab's place among the tabs
    /// shown, else the tab shown; none for the Hidden tab, or past the tabs shown.
    fn adding_to(&self, asked: Option<usize>) -> Option<usize> {
        let hidden = self.hidden_chosen && self.hidden_shown();
        match asked {
            Some(tab) => (tab < self.workspace.tabs().len()).then_some(tab),
            None => (!hidden).then_some(self.panel_tab),
        }
    }

    /// Add Tool ▸ for the tab shown at `tab` ([`menus::add_tool`]), listing the tools it
    /// does not hold as the workspace has them, each with where it is: its tab's name, or
    /// Hidden ([`layout::Workspace::addable`]); none for a tab that takes no tool.
    fn add_tool_entry(&self, ctx: &egui::Context, tab: usize) -> Option<popup::Entry> {
        let words = translator(ctx);
        let hidden = tab_name(ctx, self.workspace.hidden_tab());
        // Each under the tab its move takes it from ([`Shell::acting_tab`]).
        let hidden_chosen = self.hidden_chosen && self.hidden_shown();
        let shown = (!hidden_chosen).then_some(self.panel_tab);
        let listed: Vec<menus::AddTool> = (self.workspace.addable(tab, shown)?.into_iter())
            .map(|(tool, at)| menus::AddTool {
                tool,
                name: tools::title(&words, tool),
                place: match at.and_then(|at| self.workspace.tab(at)) {
                    Some(holding) => tab_name(ctx, holding),
                    None => hidden.clone(),
                },
            })
            .collect();
        Some(menus::add_tool(ctx, tab, &listed))
    }

    /// The tab bar's menu's popup (decision 96; `menus::Place::TabBar`).
    fn tab_menu_id() -> egui::Id {
        egui::Id::unique("tab bar menu")
    }

    /// Opens the tab bar's menu, hung from `at`, adding to the tab `asked` on, by its place
    /// among the tabs shown, else to the tab shown ([`Shell::adding_to`]): Add Tool ▸ alone
    /// for now. Nothing opens where it would hold nothing, on the Hidden tab or a tab still to
    /// come. Asked from the keys, the focus goes back to `opener` as it closes.
    fn open_tab_menu(
        &self,
        ctx: &egui::Context,
        asked: Option<usize>,
        at: egui::Pos2,
        opener: Option<egui::Id>,
    ) {
        let add = self.adding_to(asked);
        let Some(add) = add.and_then(|tab| self.add_tool_entry(ctx, tab)) else {
            return;
        };
        let request = menus::tab_bar(ctx, add, egui::Rect::from_min_size(at, egui::Vec2::ZERO));
        let request = match opener {
            Some(opener) => request.opened_by(opener),
            None => request,
        };
        popup::open(ctx, Self::tab_menu_id(), request);
    }

    /// The tab bar's menu, drawn while open; a tool chosen in it is added to its tab
    /// ([`Shell::add_tool`]).
    fn tab_menu(&mut self, ctx: &egui::Context, state: &State) {
        let id = Self::tab_menu_id();
        if popup::is_open(ctx, id) {
            popup::show(ctx);
        }
        if let Some(popup::Answer::Chosen(chosen)) = popup::answer(ctx, id)
            && let Some((tab, tool)) = menus::tool_added(&chosen)
        {
            self.add_tool(tab, tool, state, ctx);
        }
    }

    /// Adds `tool` to the tab shown at `tab`, as Add Tool ▸ asks (decision 96): from another
    /// tab, as its ⋯'s Move Tool to Tab ▸ moves it, or hidden, as Show Tool in Tab ▸ shows
    /// it, each `section-move-to-tab-<tab + 1>` on it ([`Shell::run_on_section`]); then that
    /// tab is shown with the tool's section open, scrolled to ([`Shell::reveal_in`]).
    fn add_tool(&mut self, tab: usize, tool: &'static str, state: &State, ctx: &egui::Context) {
        let Some(&id) = ActionId::SECTION_MOVE_TO_TAB.get(tab) else {
            return;
        };
        self.run_on_section(tool, id, state, ctx);
        if self
            .workspace
            .tab(tab)
            .is_some_and(|added| added.holds(tool))
        {
            self.reveal_in(tool, Some(tab));
        }
    }

    /// Find Tool…'s field in the tab bar's place (decision 96), the tools the text finds
    /// worked out again in the interface's language, `words`, before the panel lists them:
    /// typing finds them at once, Return opens the first, and ✕ closes the search. Escape is
    /// [`Shell::find_escape`]'s.
    fn find_bar(&mut self, ui: &mut egui::Ui, words: &Translator) {
        let Some(search) = &mut self.find else {
            return;
        };
        search.refresh(words);
        let count = search.typed().then(|| search.found().order.len());
        let focus = std::mem::take(&mut search.focus);
        let asked = FindBar::new(&search.text, self.tab_names)
            .focus(focus)
            .count(count)
            .show(ui);
        match asked {
            Some(FindBarAction::Typed(text)) => {
                search.text = text;
                search.refresh(words);
            }
            Some(FindBarAction::OpenFirst { typed }) => {
                // What the frame typed first, so the first is the new text's.
                if let Some(text) = typed {
                    search.text = text;
                    search.refresh(words);
                }
                if let Some(first) = search.found().order.first().copied() {
                    self.set_section_open(first, true);
                }
            }
            Some(FindBarAction::Close) => self.find = None,
            None => {}
        }
    }

    /// Escape while Find Tool… is open, before the Tools panel is drawn (decision 96): it
    /// closes the search at once, the tab shown before it coming back as it was, unless an
    /// open list or a text field below the field had the keys as the last frame ended,
    /// which Escape closes alone ([`Shell::find_keys`]), or a dialog is open.
    fn find_escape(&mut self, ctx: &egui::Context, state: &State) {
        let Some(search) = &self.find else {
            return;
        };
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if escape && !search.inner && !state.dialog && !state.modal {
            self.find = None;
            ctx.request_repaint();
        }
    }

    /// Notes, as the frame's last step, once its Tools panel, `panel`, Browser, Viewer and
    /// popups have drawn and its actions have run, whether an open list, a text field below
    /// Find Tool…'s field or a widget outside the panel has the keys, for the next frame's
    /// Escape ([`Shell::find_escape`]); and whether any widget has the focus but the zoomed
    /// photo's stop, a list is open or Find Tool…'s search, whose Escape the next frame's is
    /// then, left in the input for them, never the Select cursor's (decision 104). While a
    /// tool's picker is on, Esc ends it wherever the focus is: only a field being typed in,
    /// an open list, Find Tool…'s search and the picker's own place on the photo, whose Esc
    /// ends it there, keep the first.
    fn find_keys(&mut self, ctx: &egui::Context, panel: egui::Rect) {
        if let Some(search) = &mut self.find {
            search.inner = inner_keys(ctx, panel);
        }
        let focused = ctx.memory(|m| m.focused());
        let focused = focused.filter(|id| *id != zoom::photo_view_id());
        let typing = ctx.text_edit_focused() || popup::any_open(ctx) || self.find.is_some();
        self.escape_kept = if self.cursors.picking() {
            typing || focused == Some(pickers::photo_id())
        } else {
            focused.is_some() || typing
        };
    }

    /// Runs `id` if it can run where it is in `state`: applies its intent, or returns its
    /// command for the session. Keys, clicks and the menu button's menu's choices arrive
    /// here after the frame, the Mac's menus' choices before it (`App::logic`); `regions`
    /// are the frame's Toolbar, viewer bar, Tools panel and Browser, for F6. Undo and Redo
    /// act on a text field with the focus, handing it its own keys for the next frame
    /// (decision 39).
    fn run(
        &mut self,
        id: ActionId,
        state: &State,
        ctx: &egui::Context,
        regions: &[egui::Rect],
    ) -> Option<Command> {
        // A layout action's availability depends on where its section is as it runs, so
        // two in one frame each see the other's move (decision 83).
        let placed;
        let state = if actions::moves_section(id) {
            let section = self
                .focused_section(ctx)
                .and_then(|tool| self.placing(tool));
            placed = State { section, ..*state };
            &placed
        } else {
            state
        };
        let action = actions::action(id).filter(|a| a.enabled(state))?;
        if state.text
            && let Some(keys) = actions::field_keys(id, ctx.os())
        {
            self.field_keys.extend(keys);
            ctx.request_repaint();
            return None;
        }
        match &action.emits {
            Emit::Command(command) => Some(command.clone()),
            Emit::Intent(intent) => {
                self.apply(*intent, ctx, regions);
                None
            }
            Emit::Later => None,
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per Intent; #880 moves the dispatch into actions/dispatch.rs"
    )]
    fn apply(&mut self, intent: Intent, ctx: &egui::Context, regions: &[egui::Rect]) {
        match intent {
            Intent::About => self.about.open(ctx),
            Intent::ShowLog => self.show_log = true,
            Intent::ShowJobs => self.show_jobs = true,
            Intent::Settings => self.settings = true,
            Intent::Open => self.open = true,
            Intent::OpenFolder => self.open_folder = true,
            // The folder its item showed, though the list has changed since.
            Intent::OpenRecent(place) => self.open_recent = self.menu_recents.get(place).cloned(),
            Intent::ClearRecent => {
                self.recents.clear();
                self.recents.save();
            }
            Intent::Close => self.close = true,
            // The tool's tab, the Photos tab in the Default workspace: chosen, opened, and
            // scrolled to.
            Intent::Import => self.open_import(),
            Intent::Export => self.reveal(export::ID),
            Intent::ExportAgain => self.export_again = true,
            Intent::Step { next } => self.step = Some(next),
            Intent::Rate(rate) => self.rate = Some(rate),
            Intent::DiscardHistory => self.discard_history = true,
            Intent::CreateStyle => self.create_style = true,
            Intent::CopyEdit => self.copy_edit = true,
            Intent::ApplyEdit => self.apply_edit = true,
            Intent::ToolAction { tool, action } => self.tool_action = Some((tool, action)),
            Intent::Enable(tool) => self.enable = Some(tool),
            Intent::Menu => self.menu = true,
            // While customising, the draft's (decision 92).
            Intent::ToolbarLabels => match &mut self.customising {
                Some(draft) => {
                    draft.flip_labels();
                    let on = if draft.labels() {
                        "toolbar-customise-labels-on"
                    } else {
                        "toolbar-customise-labels-off"
                    };
                    self.say(tr(ctx, on));
                }
                None => self.toolbar_labels = !self.toolbar_labels,
            },
            Intent::CustomiseToolbar => self.start_customising(None, ctx),
            Intent::ToolbarMoveLeft | Intent::ToolbarMoveRight => {
                let at = self.customising.as_ref().and_then(|draft| draft.selected());
                if let Some(at) = at {
                    let to = if intent == Intent::ToolbarMoveLeft {
                        at.checked_sub(1)
                    } else {
                        Some(at + 1)
                    };
                    if let Some(to) = to {
                        self.move_item(at, to, ctx);
                    }
                }
            }
            Intent::ToolbarRemove => {
                let at = self.customising.as_ref().and_then(|draft| draft.selected());
                if let Some(at) = at {
                    self.remove_item(at, ctx);
                }
            }
            Intent::ToolbarDone => self.finish_customising(true, ctx),
            // Run on its item by the toolbar menu alone ([`Shell::toolbar_menu`]): with no
            // item it never runs from here.
            // The customise mode's alone: the draft made the default.
            Intent::ResetToolbar => {
                if let Some(draft) = &mut self.customising {
                    draft.reset();
                    self.say(tr(ctx, "toolbar-customise-reset"));
                }
            }
            Intent::View(view) => self.view = view,
            // A tab bar's menu lists tools under the tab shown as it opened.
            Intent::PanelTab(tab) => {
                popup::dismiss(ctx, Self::tab_menu_id());
                self.choose_tab(tab);
            }
            Intent::HiddenTab => {
                popup::dismiss(ctx, Self::tab_menu_id());
                if self.hidden_shown() {
                    self.choose_hidden();
                }
            }
            Intent::ShowHiddenTools => self.toggle_show_hidden(),
            Intent::FindTool => self.toggle_find(),
            Intent::Workspace(id) => {
                // A tab bar's menu open on the workspace left lists its tabs' places.
                popup::dismiss(ctx, Self::tab_menu_id());
                self.switch_workspace(id);
            }
            Intent::Section(change) => {
                if let Some(tool) = self.focused_section(ctx) {
                    self.move_section(tool, change, ctx);
                }
            }
            // Run on its step by the step's menu alone ([`Shell::step_menu`]): with no step
            // it never runs from here.
            Intent::HistoryStep(_) => {}
            // Run on its job by the jobs window's row menu alone (`jobs::Window`): with no
            // job it never runs from here.
            Intent::Job(_) => {}
            // Revealed as any tool is, in the first tab holding it, else in the Hidden tab
            // (decision 96): opened, scrolled to and the only section open there, Find
            // Tool…'s search, which would hide it, closed first.
            Intent::ShowCollections => self.reveal(library::ID),
            Intent::ScaleUp | Intent::ScaleDown => {
                let up = intent == Intent::ScaleUp;
                ctx.set_zoom_factor(actions::step_scale(ctx.zoom_factor(), up));
            }
            Intent::ScaleReset => ctx.set_zoom_factor(1.0),
            Intent::NextRegion | Intent::PreviousRegion => {
                let forward = intent == Intent::NextRegion;
                let focused = ctx.memory(|m| m.focused());
                if let Some(id) = actions::next_region(regions, &focusable(ctx), focused, forward) {
                    ctx.memory_mut(|m| m.request_focus(id));
                    // The focus a move asked for earlier in the frame gives way to it.
                    self.focus_section = None;
                    self.reveal_header = None;
                    self.focus_tab = None;
                }
            }
            Intent::FullScreen => {
                let on = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!on));
            }
            // The main window, the app's one: a dialog's own is the app's to close. A close
            // the app leaves by, never the start window's own. Restart is Quit by now
            // (`App::run_actions`).
            // Closing the window with a task inside it closes the task first (decision 114).
            Intent::CloseWindow if self.inside.is_some() => {
                self.close_inside(ctx);
            }
            Intent::CloseWindow | Intent::Quit | Intent::Restart => {
                // A task inside the main window closed as Close closes it, sending what it
                // sends as it goes; the customise mode cancelled: its draft is never written.
                self.close_inside(ctx);
                self.finish_customising(false, ctx);
                self.leaving = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            // Read while held, by the sections.
            Intent::Peek => {}
            Intent::Cursor(cursor) => self.choose_cursor(cursor, ctx),
            Intent::BrowserBar(chosen) => self.browser.apply(chosen),
            Intent::ToolsPanelPosition(position) => self.panel_position = position,
            Intent::Background(background) => {
                self.viewer.background = Some(background);
                apertrust_ui::set_theme(ctx, self.look());
            }
            Intent::Guides => self.guides = !self.guides,
            // A type chosen is a type to see: the guides turn on with it.
            Intent::GuideType(kind) => {
                self.guide.kind = kind;
                self.guides = true;
            }
            Intent::GuideFlip(flip) => self.guide.flip = flip,
            // About the pointer where it is over the photo, else the view's centre.
            Intent::Zoom(step) => {
                let pointer = ctx.pointer_hover_pos();
                let about = (self.pointed.zip(pointer))
                    .filter(|(area, at)| area.contains(*at))
                    .map_or(egui::Vec2::ZERO, |(area, at)| {
                        (at - area.center()) * ctx.pixels_per_point()
                    });
                let before = self.zoom;
                self.zoom_to(step, about);
                if self.zoom != before {
                    self.say_zoom(ctx);
                }
            }
            Intent::Pan { direction, page } => {
                if let Some(room) = self.room {
                    let fraction = if page { 1.0 } else { zoom::PAN_STEP };
                    self.zoom = self.zoom.stepped(direction, fraction, &room);
                }
            }
        }
        ctx.request_repaint();
    }

    /// Moves the photo's zoom by `step`, where it has somewhere to go, keeping the screen
    /// point `about` still, in physical pixels from the photo area's centre; a gesture
    /// under way ends.
    fn zoom_to(&mut self, step: zoom::ZoomStep, about: egui::Vec2) {
        if let Some(room) = self.room
            && let Some(zoomed) = self.zoom.step_about(step, about, &room)
        {
            self.zoom = zoomed;
            self.gesture.end();
        }
    }

    /// Has the zoom's live region say the scale now shown: after a key, a gesture, a middle
    /// click or a zoom-menu choice that lands elsewhere than its item names.
    fn say_zoom(&mut self, ctx: &egui::Context) {
        let label = self.zoom.label_in(self.room.as_ref());
        self.zoom_said = components::zoom_label(ctx, label);
    }

    /// Moves the zoom as the viewer bar's zoom menu chose it, `action`, about the view's
    /// centre. Where the scale reached is the one its item names, read already, it says
    /// nothing, and what the live region said goes, so a key back to that scale is said
    /// again; Zoom In and Zoom Out, 100% from 100% (to Fit, as Z) and a scale below Fit (to
    /// Fit) say the new scale, as a key does.
    fn choose_zoom(&mut self, ctx: &egui::Context, action: ViewerBarAction) {
        let Some(step) = zoom::chosen(action) else {
            return;
        };
        let before = self.zoom;
        self.zoom_to(step, egui::Vec2::ZERO);
        if self.zoom == before {
            return;
        }
        let shown = self.zoom.label_in(self.room.as_ref());
        match action {
            ViewerBarAction::Zoom(named) if named == shown => self.zoom_said.clear(),
            _ => self.say_zoom(ctx),
        }
    }

    /// Keeps the zoom's retained centre in step with the session (`docs/gui.md`, The zoom's
    /// centre). While no photo is live, and as one is first seen live, it takes the centre
    /// of the view the session last reported (`Event::View`), the one the session renders
    /// and carries to the next photo, once that report answers the view the app last sent,
    /// `asked`, its command's number and the view, and the zoom is still that view; whether
    /// it took it. A report answers it where it includes that command, or where it already
    /// places that view as the session would in its room, the photo's extent and the size
    /// last `sent`, since a view the session clamps to the one it shows is answered with no
    /// report. A turn or a flip the session reports for the live photo, Orientation's, its
    /// undo or `Hide`, maps the centre through it, whatever change of it is
    /// still pending ([`zoom::Reported`]). Nothing else moves it: the clamp to the room
    /// drawn and a size held while the window resizes only place what is drawn.
    fn follow_photo(
        &mut self,
        mirror: &Mirror,
        asked: (u64, apertrust_engine::view::View),
        sent: (u32, u32),
    ) -> bool {
        let live = match &mirror.photo {
            PhotoState::Open(photo) if mirror.live() => Some(photo.open),
            _ => None,
        };
        let answers = |told: &apertrust_engine::session::ViewState| {
            let placed = (told.placement.as_ref()).filter(|_| sent.0 > 0 && sent.1 > 0);
            let extent = mirror.values.extent;
            let at = |placed| {
                same_place(
                    placed,
                    &apertrust_engine::view::place(extent, sent, &asked.1),
                )
            };
            told.through >= asked.0 || placed.is_some_and(at)
        };
        let mut taken = false;
        if live.is_none_or(|open| self.reported.unseen(open))
            && let Some(told) = &mirror.view
            && answers(told)
            && self.zoom.view() == asked.1
        {
            self.zoom.centre = told.view.centre;
            taken = true;
        }
        if let Some(open) = live {
            self.zoom = (self.reported).follow(open, mirror.orientation, self.zoom);
        }
        taken
    }

    /// A way in moved the zoom from `before` to Fit ([`fit_view`]): what the zoom's live
    /// region said goes with it, so a zoom back to that scale is said again. A way in that
    /// kept the zoom, its photo staying, keeps it.
    fn fitted_from(&mut self, before: zoom::Zoomed) {
        if self.zoom != before {
            self.zoom_said.clear();
        }
    }

    /// Where `step` takes the photo's zoom in the room the Viewer last gave it; None with no
    /// photo live, or where the step has nowhere to go.
    fn zoom_to_step(&self, step: zoom::ZoomStep) -> Option<zoom::Zoomed> {
        self.zoom.step(step, self.room.as_ref()?)
    }

    /// Shows the Tools panel's tab `tab`, chosen by the user: kept in `state.toml` as the
    /// workspace's tab last shown, the one kept before forgotten, even if it was one this
    /// build does not have. The Hidden tab shown for the moment goes.
    fn choose_tab(&mut self, tab: usize) {
        let Some(chosen) = self.workspace.tab(tab) else {
            return;
        };
        self.recents.set_tab(&self.workspace.id, &chosen.id);
        self.recents.save();
        if tab != self.panel_tab || self.hidden_chosen {
            self.left_tab();
        }
        self.panel_tab = tab;
        self.hidden_chosen = false;
        self.hidden_for_now = false;
    }

    /// The tab shown changed: the headers drawn in the one left no longer count, so a layout
    /// action later in the frame acts on none of its tools, and none takes the focus or is
    /// scrolled to, a move's earlier in the frame included: the tab shown may draw a header
    /// of the same tool, as Scopes'.
    fn left_tab(&mut self) {
        self.headers.clear();
        self.focus_section = None;
        self.reveal_header = None;
    }

    /// The theme in use, with the background chosen behind the photo, if any.
    fn look(&self) -> Theme {
        Theme::builtin(self.theme).with_background(self.viewer.background)
    }

    /// Takes in what the Settings dialog's rows show of `settings` and shows it in the main
    /// window, `ctx`'s: the theme, the language, the interface's size, the sliders' marker,
    /// the menu button, the system's title bar, the tab names, what the wheel does over the
    /// Tools panel, whether one processing tool is open at a time, square thumbnails and
    /// whether Export asks before overwriting. The engine's settings are the session's at
    /// its next start, and nothing of the shell's.
    fn follow(&mut self, settings: &Settings, ctx: &egui::Context) {
        if settings.theme != self.theme {
            self.theme = settings.theme;
            apertrust_ui::set_theme(ctx, self.look());
        }
        if settings.locale != self.kept_locale {
            self.kept_locale = settings.locale;
            let locale = settings
                .locale
                .filter(|l| offered(*l, cfg!(debug_assertions)));
            self.locale = locale.unwrap_or(self.system_locale);
            apertrust_ui::set_locale(ctx, self.locale);
            // The built-in styles are named in it.
            self.styles.listed = None;
        }
        if settings.scale != ctx.zoom_factor() {
            ctx.set_zoom_factor(settings.scale);
        }
        self.marker = settings.marker;
        apertrust_ui::components::set_marker(ctx, self.marker);
        self.menu_button = settings.menu_button;
        // The system's frame comes or goes at once where the app would draw its own; the
        // Mac keeps its frame.
        if settings.system_title_bar != self.system_title_bar {
            self.system_title_bar = settings.system_title_bar;
            if self.caption_buttons {
                let decorations = egui::ViewportCommand::Decorations(self.system_title_bar);
                ctx.send_viewport_cmd(decorations);
            }
        }
        self.toolbar_labels = settings.toolbar_labels;
        self.tab_names = settings.tab_names;
        self.wheel_scrolls_panel = settings.wheel_scrolls_panel;
        apertrust_ui::components::set_wheel_scrolls_panel(ctx, self.wheel_scrolls_panel);
        self.single_tool = settings.single_tool;
        self.browser.square_thumbnails = settings.browser.square_thumbnails;
        self.log.keep = settings.log.keep;
        self.log.domains.clone_from(&settings.log.domains);
        self.overwrite =
            alerts::Question::overwrite(settings.ask_before_overwrite, self.overwrite.held());
        self.discard = alerts::Question::discard(settings.ask_before_discard, self.discard.held());
        self.style_mode = settings.style_mode;
        self.rating_notes.clone_from(&settings.rating_notes);
        apertrust_ui::components::set_rating_notes(ctx, self.rating_notes.clone());
        // Settings › Import's default folder and Subfolder, which the Import tool opens with
        // next, When a card is connected, which the app follows at its next drain
        // ([`App::follow_cards`]), and Open Import, where Import opens next (decision 114).
        self.import.clone_from(&settings.import);
        self.card_connected = settings.card_connected;
        self.import_opens = settings.import_opens;
        ctx.request_repaint();
    }
}

/// Keeps the session's log in memory as `log` says, at once: while `log.keep` is on, the
/// lines of its domains from now on, the banner first as keeping starts; nothing while it
/// is off (`docs/gui.md`, The log window). The same settings again change nothing.
fn keep_log(kept: &apertrust_base::log::Kept, log: &settings::Log) {
    kept.keep(log.keep.then_some(log.domains.as_slice()), || {
        let program = apertrust_base::program!();
        let command = apertrust_base::log::command_line();
        apertrust_base::log::banner(program, &build(&program), &command)
    });
}

/// The disk cache in `folder`, its folder created as the cache's first write (decision 76).
/// One that cannot be created or written is warned of, once, as the app starts, and the
/// app runs with no disk cache: never refused, and never warned of again as it would have
/// been written.
fn open_cache(folder: &Path) -> Option<Arc<Cache>> {
    match Cache::create(folder) {
        Ok(cache) => Some(Arc::new(cache)),
        Err(error) => {
            let folder = folder.display();
            tracing::warn!(target: "settings", "cannot write the cache folder {folder}: {error}; no disk cache");
            None
        }
    }
}

/// The command a tool section's change of the edit's values sends, and what the app
/// shows of it until a report includes it: `SetControl`, `ResetControl`, `Keep`,
/// `ResetTool` or `Enable`, or several of them as one `Step { source: You }` (decision 78),
/// each shown as alone; none for any other change.
fn sent(change: Change) -> Option<(Command, Vec<Pending>)> {
    Some(match change {
        Change::Set {
            tool,
            control,
            value,
            done,
        } => (
            Command::SetControl {
                tool: tool.to_owned(),
                control: control.to_owned(),
                value: value.clone(),
                done,
            },
            vec![Pending::Control {
                tool,
                control,
                value,
            }],
        ),
        Change::Reset { tool, control } => (
            Command::ResetControl {
                tool: tool.to_owned(),
                control: control.to_owned(),
            },
            vec![Pending::Reset { tool, control }],
        ),
        Change::Keep {
            tool,
            control,
            kept,
        } => (
            Command::Keep {
                tool: tool.to_owned(),
                control: control.to_owned(),
                kept,
            },
            vec![Pending::Keep {
                tool,
                control,
                kept,
            }],
        ),
        Change::ResetTool { tool } => (
            Command::ResetTool {
                tool: tool.to_owned(),
            },
            vec![Pending::ResetTool { tool }],
        ),
        Change::Enable { tool, on } => (
            Command::Enable {
                tool: tool.to_owned(),
                on,
            },
            vec![Pending::Enable { tool, on }],
        ),
        Change::Step(changes) => {
            let (commands, shown): (Vec<_>, Vec<_>) = changes.into_iter().filter_map(sent).unzip();
            let step = Command::Step {
                source: StepSource::You,
                note: None,
                commands,
            };
            (step, shown.concat())
        }
        _ => return None,
    })
}

/// Whether `command` completes a change, which saves the edit, as the engine's history
/// says: a gesture's change is saved with the one that ends it and `Set` with the next, and
/// a `Step` completes one when it holds any command but a gesture's change.
fn completes(command: &Command) -> bool {
    let goes_on = |command: &Command| matches!(command, Command::SetControl { done: false, .. });
    match command {
        Command::SetControl { done: false, .. } | Command::Set { .. } => false,
        Command::Step { commands, .. } => !commands.iter().all(goes_on),
        _ => true,
    }
}

/// A setting `now` where it differs from the `last` the session was given, which then
/// becomes it; none where it is the same.
fn changed<T: PartialEq + Copy>(last: &mut T, now: T) -> Option<T> {
    (now != *last).then(|| {
        *last = now;
        now
    })
}

/// What the session is sent where Settings changed the disk cache's limit from `last` to
/// `now`: the limit, then the sizes, so Settings › Storage's total and limit agree; nothing
/// where it is the same.
fn cache_commands(last: &mut Limit, now: Limit) -> Vec<Command> {
    let Some(limit) = changed(last, now) else {
        return Vec::new();
    };
    vec![
        Command::Cache(CacheCommand::Limit(limit)),
        Command::Cache(CacheCommand::Sizes),
    ]
}

/// What the user changed in Settings, kept by `keeper` with the rest of settings and shown
/// by the shell in the main window, `ctx`'s, in the order changed.
fn apply_settings(
    changes: &[settings_dialog::Change],
    shell: &mut Shell,
    keeper: &mut Keeper,
    ctx: &egui::Context,
) {
    for change in changes {
        let (id, value) = change.parts();
        let settings = keeper.apply(&shell.to_settings(ctx), id, value);
        shell.follow(&settings, ctx);
    }
}

impl App {
    /// The app as `settings` left it, before its first frame, opening the paths the command
    /// line gave, `paths`, and the files Finder gave it at the launch, once they have been
    /// looked at; `keeper` writes them back. Its window was made at `built`'s placement, as
    /// the start window where it says so, and is given the other where the start turns out
    /// otherwise, before it first shows.
    /// Its session plans within `engine`'s budget, `engine.memory_budget`, zooms with its
    /// margin, `viewer.anticipate_move`, and keeps `cache`, the disk cache, if the app
    /// could open one; Settings says whether the adapter in use is the one `engine`
    /// chose. The Tools panel shows `workspace`, on the
    /// tab the recents' `state.toml` kept for it, and View › Workspace lists `workspaces`,
    /// as read. Its dialogs are the host's. It keeps the session's log in `kept` while
    /// settings say so. `launch` says whether it reopens what was open last, how it
    /// restarts, and what a start that did not finish has it say.
    #[allow(clippy::too_many_arguments, reason = "what the app is made of, once")]
    #[expect(
        clippy::too_many_lines,
        reason = "App and Shell made once, field by field; shorter as #893 gives each concept one owner"
    )]
    fn new(
        cc: &eframe::CreationContext<'_>,
        paths: Vec<PathBuf>,
        built: (settings::Window, bool),
        keeper: Keeper,
        settings: Settings,
        gate: SubmitGate,
        engine: apertrust_engine::settings::Options,
        cache: Option<Arc<Cache>>,
        (recents, workspaces, workspace, folder, presets): (
            Recents,
            layout::Workspaces,
            layout::Workspace,
            Option<PathBuf>,
            presets::Presets,
        ),
        storage_folders: storage::Folders,
        dialogs: dialog_host::Host,
        kept: apertrust_base::log::Kept,
        launch: Launch,
    ) -> Self {
        keep_log(&kept, &settings.log);
        let ask = &apertrust_export::settings::registry::EXPORT_ASK_BEFORE_OVERWRITE;
        let discard = &settings::registry::HISTORY_ASK_BEFORE_DISCARD;
        // Whether each recent entry is there, asked as the window shows, off this thread,
        // so a slow share never holds a frame; again as it gains the focus and as
        // Collections comes into sight.
        let mut recents = recents;
        recents.check();
        let mut shell = Shell {
            overwrite: alerts::Question::overwrite(
                settings.ask_before_overwrite,
                keeper.overridden(ask),
            ),
            discard: alerts::Question::discard(
                settings.ask_before_discard,
                keeper.overridden(discard),
            ),
            recents,
            workspaces,
            presets,
            workspace_files: folder.map_or_else(layout::Files::nowhere, |folder| {
                // A newer build's file found while the window rests: a frame to say so.
                let ctx = cc.egui_ctx.clone();
                layout::Files::waking(folder, move || ctx.request_repaint())
            }),
            workspace_given: keeper.overridden(&settings::registry::WORKSPACE),
            show_hidden_given: keeper.overridden(&settings::registry::TOOLS_PANEL_SHOW_HIDDEN),
            panel_position_given: keeper.overridden(&settings::registry::TOOLS_PANEL_POSITION),
            style_mode_given: keeper.overridden(&settings::registry::STYLES_MODE),
            import_given: (apertrust_library::import::settings::registry::ALL.iter())
                .copied()
                .chain([
                    &settings::registry::IMPORT_PLACE as &dyn apertrust_base::settings::Declared,
                    &settings::registry::IMPORT_FOLDER,
                ])
                .filter(|declared| keeper.overridden(*declared))
                .map(|declared| declared.id().to_owned())
                .collect(),
            ..Shell::new(&settings, system_locale(), cc.egui_ctx.os())
        };
        // On the tab last shown in it, which the recents' `state.toml` keeps.
        shell.open_workspace(workspace);
        // Its settings `--conf` gives for this run drawn read-only, and kept by its ↺.
        let given = apertrust_export::settings::registry::ALL
            .iter()
            .filter(|declared| keeper.overridden(**declared))
            .map(|declared| declared.id().to_owned());
        let mut export = export::Export::new(shell.export.clone())
            .alerts(dialog_host::platform::shows_alerts(cc.egui_ctx.os()))
            .given(given);
        // The person's Export presets, so the Summary names the one in use (decision 106).
        if let Some(folder) = shell.presets.folder(export::ID) {
            export.set_presets(presets::read_settings(&folder, export::ID));
        }
        // The Metadata tool's view, its settings `--conf` gives kept by ＋ and its presets.
        let given = apertrust_tools::settings::registry::ALL
            .iter()
            .filter(|declared| declared.id().starts_with("metadata."))
            .filter(|declared| keeper.overridden(**declared))
            .map(|declared| declared.id().to_owned());
        let metadata = metadata::Metadata::new(shell.metadata.clone()).given(given);
        prepare(&cc.egui_ctx, &shell, settings.scale);
        let (placement, built_start) = built;
        if let Some(window) = cc.winit_window() {
            frame_shadow(window);
            place(window, &placement, built_start);
        }
        // Only the Toolbar's empty areas move the window, never its buttons.
        if OWN_TITLE_BAR && let Err(e) = apertrust_display::content_never_moves_window(cc) {
            tracing::warn!(target: "gpu", "window moves not kept to the Toolbar: {e}");
        }
        // Now the window exists, in the language `prepare` set.
        let menus = menus::NativeMenus::install(&cc.egui_ctx);
        popups::install(&cc.egui_ctx);
        let state = cc
            .wgpu_render_state
            .as_ref()
            .expect("the app runs on the wgpu renderer");
        gpu::log_adapters(&state.available_adapters, &state.adapter);
        // An error no scope of the engine's takes, as the window's own drawing could make,
        // is logged rather than ending the app, as wgpu's default handler would: once,
        // since a draw that fails fails again every frame, and up to a few kinds.
        const LOGGED_KINDS: usize = 16;
        let logged = std::sync::Mutex::new(std::collections::HashSet::new());
        state.device.on_uncaptured_error(Arc::new(move |error| {
            let mut logged = logged
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if logged.len() < LOGGED_KINDS && logged.insert(error.to_string()) {
                // Whole, on one line: its cause comes last.
                let error = apertrust_base::log::one_line(&error.to_string());
                tracing::error!(target: "gpu", "window draw refused: {error}");
                if logged.len() == LOGGED_KINDS {
                    tracing::error!(target: "gpu", "window draw errors: no more logged");
                }
            }
        }));
        viewport::install(state);
        dialogs.attach(state.clone(), cc.winit_window().cloned());
        let dialogs = dialog_host::AppDialogs::new(dialogs);
        let gpu = GpuContext {
            adapter: state.adapter.clone(),
            device: state.device.clone(),
            queue: state.queue.clone(),
            gate,
        };
        // What Settings' In use line says: the adapter the window opened, the engine's
        // (decision 82), whether the setting chose it, the graphics APIs this build has,
        // and how its list of graphics cards is made; and the values this run started
        // with, for the waiting line.
        let info = state.adapter.get_info();
        let hardware = hardware::Running {
            in_use: Some(hardware::InUse::of(&info, &engine.gpu.adapter)),
            built: egui_wgpu::wgpu::Instance::enabled_backend_features(),
            lister: Some(hardware::Lister::helper()),
            started: hardware::Started::of(settings::shown(), |s| keeper.value(s)),
            restart_failed: None,
        };
        let Launch {
            reopen_last,
            restart,
            run,
            marker,
            hand_offs,
            began,
        } = launch;
        // What a start that did not finish has the window say, by what opened: where the
        // CPU was asked for and the API has none, wgpu's choice opened again.
        let notice = run.notice(info.device_type == egui_wgpu::wgpu::DeviceType::Cpu);
        let wayland = cc
            .winit_window()
            .is_some_and(|w| dialog_host::platform::wayland(w));
        let present_mode = present_mode(wayland, info.vendor);
        if let Some(mode) = present_mode {
            tracing::debug!(target: "gpu", "present mode: {mode:?}, NVIDIA's FIFO on Wayland left");
        }
        let places = export::places();
        let ctx = cc.egui_ctx.clone();
        let tools = apertrust_tools::TOOLS;
        let cache_limit = keeper.cache_limit();
        let cache = cache.map(|cache| CacheOptions {
            cache,
            limit: cache_limit,
        });
        let session = Session::start(
            gpu,
            apertrust_operations::OPERATIONS,
            tools,
            apertrust_base::program!().version,
            engine.view(),
            cache,
            move || ctx.request_repaint(),
        );
        // The setting of the thumbnails of photos with no edit, before any is asked for.
        let raw_thumbnails = keeper.raw_thumbnails();
        session.send(Command::Library(LibraryCommand::RawThumbnails(
            raw_thumbnails,
        )));
        let mut app = Self {
            session,
            mirror: Mirror::new(tools, jobs::Mirror::new(places.home.clone())),
            view_sync: ViewSync::default(),
            window_size: egui::Vec2::ZERO,
            panel_width: 0.0,
            browser_lines: (BrowserPosition::Bottom, 0),
            shell,
            panels: Panels::default(),
            tag_failed: false,
            present_mode,
            frame_times: frame_times::FrameTimes::default(),
            buttons_failed: false,
            shadow_failed: false,
            handed_off: false,
            resize: None,
            keeper,
            menus,
            asking: None,
            drops: dropped::Drops::default(),
            opened: dropped::Drops::default(),
            hand_offs: None,
            join: instance::Join::new(Vec::new(), Instant::now(), instance::Join::platform()),
            refusals: VecDeque::new(),
            forward: None,
            pictures: paths::pictures(),
            dialogs,
            jobs_view: Vec::new(),
            places,
            again: export_again::Again::default(),
            export,
            export_previews: export::Previews::default(),
            metadata,
            export_folder: export::folder::Looking::default(),
            choose_after: None,
            import_folder: export::folder::Looking::default(),
            task_open: std::rc::Rc::default(),
            import_asker: None,
            discarding: None,
            preset_asked: None,
            quit_held: false,
            alerts: alerts::Alerts::default(),
            quit: alerts::Guard::default(),
            quit_again: false,
            picture: None,
            fade: None,
            said: pickers::Said::default(),
            thumbnails: thumbnails::Textures::default(),
            thumbnails_asked: thumbnails::Asking::default(),
            kept,
            saving: None,
            started: apertrust_engine::names::now(),
            downloads: paths::downloads(),
            cache_limit,
            raw_thumbnails,
            cards_watched: None,
            focused: true,
            open_seen: None,
            storage_folders,
            storage_shown: storage::View::default(),
            hardware,
            restart,
            notice,
            notice_held: false,
            status: None,
            batch_notice: None,
            marker,
            reopening: None,
            remembered: Remembered::default(),
            opening_first: None,
            start: start::Window::new(false, settings.scale),
            window_min: WindowMin::default(),
            extent_before: None,
        };
        // The command line's paths, Finder's files at the launch, which macOS hands over as
        // it finishes launching, before the window, and the paths second starts handed over
        // meanwhile win over what was open last, looked at as a drop's are once the window
        // shows, together; any that come later open over them (decision 89).
        // The cards coming in watched from the start, Import…'s mark (decision 85).
        app.follow_cards(false);
        let mut paths = paths;
        paths.extend(apertrust_display::take_opened_files().unwrap_or_default());
        app.join = instance::Join::new(paths, began, instance::Join::platform());
        if let Some(inbox) = hand_offs {
            let ctx = cc.egui_ctx.clone();
            inbox.wake_with(move || ctx.request_repaint());
            app.hand_offs = Some(inbox);
            app.take_hand_offs(&cc.egui_ctx, None);
        }
        if !app.join.pending() {
            let session = &app.session;
            let send = &mut |command| session.send(command);
            let last = app.shell.recents.last();
            app.reopening = reopen(last, reopen_last, &mut app.mirror, send);
        }
        // With nothing to open, the start window in place of the main window; the window
        // given the other's size and place where the start turned out otherwise.
        let looking = app.opened.looking() || app.join.pending();
        let starts = shows_start(opened(&app.mirror), looking, false, false);
        app.start.shown = starts;
        if starts != built_start
            && let Some(window) = cc.winit_window()
        {
            let placement = if starts {
                start_placement(&settings.window, settings.scale)
            } else {
                settings.window
            };
            reshape(&cc.egui_ctx, window, &placement, starts);
            if !starts {
                app.start.settling = Some(start::SIZE * settings.scale);
            }
        }
        // Finder's files, at the launch and later, and a click on the Dock icon wake the app
        // as they come.
        let ctx = cc.egui_ctx.clone();
        apertrust_display::on_opened_files(move || ctx.request_repaint());
        let ctx = cc.egui_ctx.clone();
        apertrust_display::on_reopen(move || ctx.request_repaint());
        app
    }

    /// Gives the session the disk cache's limit where Settings changed it, applied at once:
    /// the session evicts where it is lowered or turned on (decision 76).
    fn follow_cache_limit(&mut self) {
        for command in cache_commands(&mut self.cache_limit, self.keeper.cache_limit()) {
            self.session.send(command);
        }
    }

    /// Gives the session the thumbnails' setting where Settings changed it, applied at
    /// once to the thumbnails asked for from then on and the photo open.
    fn follow_raw_thumbnails(&mut self) {
        if let Some(raw) = changed(&mut self.raw_thumbnails, self.keeper.raw_thumbnails()) {
            let command = LibraryCommand::RawThumbnails(raw);
            self.session.send(Command::Library(command));
        }
    }

    /// Watches the cards coming in against the trees Import's check walks, as its sheet
    /// would send them now, where the folders they resolve to changed since last sent, as
    /// at the start, or where `again`, an import having ended, so each card's count follows
    /// (decision 85). The cards mirrored stay, the new watch's counts replacing theirs.
    /// With When a card is connected at Do nothing, the watch stops and no card is kept, so
    /// none is marked, and those in are told anew, as at the start, once another choice
    /// watches again.
    fn follow_cards(&mut self, again: bool) {
        let chosen = self.shell.card_connected;
        if chosen == import::cards::CardConnected::Nothing {
            self.mirror.cards = import::cards::Cards::default();
        }
        let places = Places {
            open_folder: self.mirror.folder.shown().map(Path::to_owned),
            ..self.places.clone()
        };
        let trees = import::trees(&self.shell.import.settings(places));
        let watched = &mut self.cards_watched;
        if let Some(command) = import::cards::watch(watched, trees, again, chosen) {
            self.session.send(command);
        }
    }

    /// Opens Import with the card at `root` chosen, as Import… does, for a card newly in
    /// while When a card is connected says Open Import (decision 85), where Import is free
    /// to open ([`import_free`]); else the card is only marked. The start window closed on
    /// the Mac shows again for it, as for Import… chosen in the menus.
    fn open_import_for(&mut self, root: Option<PathBuf>, ctx: &egui::Context) {
        let free = import_free(&self.state(ctx), self.dialogs.dialog_shown());
        let chosen = self.shell.card_connected;
        let Some(root) = import::cards::opens(chosen, root, free) else {
            return;
        };
        self.reveal(ctx);
        self.shell.card_come = Some(root);
        self.run_actions([ActionId::IMPORT], ctx, &[]);
        self.shell.card_come = None;
    }

    /// Does what Settings › Storage asked: the sizes, a Clear, whose button stays disabled
    /// until its job ends, or a folder shown in the file manager.
    fn storage_asked(&mut self, asked: storage::Asked) {
        let session = &self.session;
        storage::act(
            asked,
            &mut |command| session.send(command),
            &mut self.mirror.cache,
        );
    }

    /// Hands Settings › Storage what it shows, where that has changed since last handed.
    fn show_storage(&mut self) {
        let view = self.mirror.cache.view(&self.storage_folders);
        if view != self.storage_shown {
            self.dialogs.storage(view.clone());
            self.storage_shown = view;
        }
    }

    /// Takes what the Export tool asked of the app: the settings it changed, kept by the
    /// shell, and the export itself when Export was pressed, of the settings the shell holds,
    /// which are the tool's. The photo's edit is the session's to take as the command is
    /// handled (D12). Export pressed with On conflict replacing files asks first
    /// ([`export::Press::Confirm`]), as Export Again does: the export of the photo open
    /// then is held, and a yes sends that one, whatever photo is open when it comes
    /// ([`App::alert_answered`]). Nothing closes: the tool stays as it was, and the jobs window shows the export. Not
    /// while the app is quitting, as Export Again: a job started now would be uncounted by
    /// the quit alert's yes.
    fn export(&mut self, asked: export::Asked, ctx: &egui::Context) {
        // The tool's settings as they stand, its setting rows' changes routed to it
        // included.
        if asked.changed {
            self.shell.export = self.export.values().clone();
        }
        // The folder dialog opens a later frame, once the disk has said where
        // ([`App::finish_frame`]).
        if asked.choose_folder {
            let (path, home) = (self.export.values().path.clone(), self.export.home());
            self.export_folder
                .start(path, home.map(Path::to_owned), ctx);
        }
        if !asked.pressed {
            return;
        }
        if self.quitting() {
            tracing::warn!(target: "gpu", "export dropped: the app is quitting");
            return;
        }
        // Decided from the settings the export takes, the frame's changes in, so a change
        // to Overwrite in the frame Export was pressed in asks too.
        match export::press(&self.shell.export) {
            export::Press::Start => {
                self.send_export();
                self.export.note_started(ctx.input(|i| i.time));
            }
            export::Press::Confirm => self.ask_export(ctx, true),
        }
    }

    /// Takes the folder dialog's answer where it is the Export tool's folder button's: the
    /// export's path becomes the folder chosen and the file part kept, kept by the shell as
    /// a path typed is, so the preview, the Summary and the warnings follow. Returns any
    /// other answer, for Open… and the rest.
    fn export_destination(&mut self, chosen: dialogs::Chosen) -> Option<dialogs::Chosen> {
        let dialogs::Pick::Destination(file) = &chosen.pick else {
            return Some(chosen);
        };
        if let Some(folder) = chosen.paths.first()
            && self.export.choose_folder(folder, file)
        {
            self.shell.export = self.export.values().clone();
        }
        None
    }

    /// Whether the app is quitting, or waits for an alert's answer to quit: no export
    /// starts then.
    fn quitting(&self) -> bool {
        self.quit.quitting() || self.quit_held
    }

    /// Asks the overwrite question, answered on a later frame ([`App::alert_answered`]),
    /// unless the setting says not to, when the export goes ahead as a yes would send it
    /// ([`App::overwrite_confirmed`]). Returns whether the question was settled, asked or
    /// skipped; if not, no export starts.
    fn ask_overwrite(&mut self, ctx: &egui::Context) -> bool {
        if !self.shell.overwrite.asks() {
            self.overwrite_confirmed(ctx);
            return true;
        }
        let request = alerts::overwrite_request(ctx, self.shell.overwrite.held());
        let purpose = alerts::Purpose::Overwrite;
        let shown = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        let why = match shown {
            dialog_host::Ask::Shown => return true,
            dialog_host::Ask::Busy => "another alert is up",
            dialog_host::Ask::Failed => "the alert could not be shown",
            dialog_host::Ask::NoAlerts => "this platform shows no alerts",
        };
        tracing::warn!(target: "gpu", "export not started: {why}");
        false
    }

    /// File › Export Again: darktable's export with the settings as last kept, for the
    /// photo open, with the tool left as it is. With On conflict Overwrite it asks the overwrite
    /// question first, unless the setting says not to ([`export::asks_before`],
    /// [`App::ask_overwrite`]); any other On conflict exports at once. Not while the app
    /// is quitting: a job started now would be uncounted by the quit alert's yes.
    fn export_again(&mut self, ctx: &egui::Context) {
        self.ask_export(ctx, false);
    }

    /// Exports the selected photos, else the photo open ([`selection::exported`]), with the
    /// settings as they stand, asking the overwrite question first where On conflict calls
    /// for it and holding the export through it: File › Export Again's, or the Export
    /// tool's (`tool`), which then says it started once the export is sent. A photo open
    /// for viewing only is left out, as the tool leaves it out; with none left, nothing.
    /// The places an export's variables read, `$(FOLDER.OPEN)` the folder the Browser shows.
    fn export_places(&self) -> Places {
        Places {
            open_folder: self.mirror.folder.shown().map(Path::to_owned),
            ..self.places.clone()
        }
    }

    fn ask_export(&mut self, ctx: &egui::Context, tool: bool) {
        let photos = selection::exported(&self.mirror).photos;
        if photos.is_empty() {
            return;
        }
        if self.quitting() {
            tracing::warn!(target: "gpu", "export again dropped: the app is quitting");
            return;
        }
        let command = export_again::export(photos, &self.shell.export, &self.export_places());
        if !export::asks_before(self.shell.export.on_conflict) {
            self.send_job(command);
            return;
        }
        if tool {
            self.again.hold_for_tool(command);
        } else {
            self.again.hold(command);
        }
        if !self.ask_overwrite(ctx) {
            self.again.declined();
        }
    }

    /// Sends an export job, which the jobs window follows by its events, and quitting
    /// waits for until it is added.
    fn send_job(&mut self, command: Command) -> u64 {
        let number = self.session.send(command);
        self.mirror.jobs.starting(number);
        number
    }

    /// Sends the export of the selected photos, else the photo open, with the settings the
    /// shell holds.
    fn send_export(&mut self) {
        let photos = selection::exported(&self.mirror).photos;
        if photos.is_empty() {
            return;
        }
        let command = export_again::export(photos, &self.shell.export, &self.export_places());
        self.send_job(command);
    }

    /// Asks the session for a preview of the photo open and the settings the shell holds
    /// while the Export tool is `shown`, open in the Photos tab, and again as either
    /// changes ([`export::Previews`]). A first preview for a photo, or after the tool was out
    /// of view, drops the answers to earlier ones and the answer held: they are for another
    /// photo or showing. With no photo open there is nothing to say of one, so the answer
    /// held goes too.
    fn preview_export(&mut self, shown: bool) {
        let photo = match &self.mirror.photo {
            PhotoState::Open(photo) => Some(photo.path.as_path()),
            _ => None,
        };
        if photo.is_none() {
            self.export.forget();
        }
        let generation = self.mirror.preview_generation();
        let ask = self
            .export_previews
            .next(photo, shown, &self.shell.export, generation);
        let (export::Ask::Changed(path, values) | export::Ask::Fresh(path, values)) = &ask else {
            return;
        };
        let number =
            self.session
                .send(export::preview_command(path, values, &self.export_places()));
        self.export.sent(number);
        if matches!(ask, export::Ask::Fresh(..)) {
            self.mirror.previews_from(number);
            self.export.forget();
        }
    }

    /// Does what the answer to the alert asked for `purpose` says. Overwrite: a yes sends
    /// the export, Export Again's if it asked, else the Export tool's; anything else drops
    /// Export Again and leaves the tool as it was. Quit: a yes stops the jobs that can be
    /// stopped and goes on quitting, which waits for the others; an alert that could not be
    /// shown after all leaves; anything else stays, and the next Quit asks again. Save: Try
    /// Again writes the edit again. Discard: a yes sends Discard History to the photo it
    /// was asked for, opened the same way ([`alerts::discard_confirmed`]).
    fn alert_answered(
        &mut self,
        purpose: alerts::Purpose,
        answer: dialog_host::Answer,
        ctx: &egui::Context,
    ) {
        self.shell.overwrite.answered(purpose, answer);
        self.shell.discard.answered(purpose, answer);
        match alerts::then(purpose, answer, &mut self.quit, &self.mirror.jobs) {
            alerts::Then::Nothing => {
                self.again.declined();
                self.discarding = None;
                self.preset_asked = None;
                // The app stays: a restart asked with Quit is asked no more.
                if purpose == alerts::Purpose::Quit {
                    self.restart.cancel();
                }
            }
            alerts::Then::Export => self.overwrite_confirmed(ctx),
            alerts::Then::Stop(jobs) => {
                for job in jobs {
                    self.session.send(Command::CancelJob { job });
                }
                self.quit_again = true;
            }
            alerts::Then::RetrySave => {
                self.send_edit(Command::RetrySave);
            }
            alerts::Then::Discard => {
                let step = alerts::discard_confirmed(self.discarding.take(), self.discarded());
                self.discard_step(step, ctx);
            }
            alerts::Then::Leave => self.quit_again = true,
            alerts::Then::UpdatePreset => self.preset_confirmed(true, ctx),
            alerts::Then::DeletePreset => self.preset_confirmed(false, ctx),
            alerts::Then::ClearMetadata => {
                if let Some(command) = self.metadata.cleared(true) {
                    let sent = command.clone();
                    let number = self.send_edit(command);
                    self.metadata.command_sent(&sent, number);
                }
            }
            alerts::Then::Told => {}
        }
        if purpose == alerts::Purpose::ClearMetadata {
            self.metadata.cleared(false);
        }
    }

    /// The overwrite question is settled in favour of exporting, by a yes or by the setting:
    /// the export held when it was asked, Export Again's or the Export tool's, of the photo
    /// that was open then, goes to the session; the tool stays as it is.
    fn overwrite_confirmed(&mut self, ctx: &egui::Context) {
        if let Some((command, tool)) = self.again.confirmed_by() {
            // The photo may have turned view-only while the question was open: it is taken
            // out, and with no other photo nothing is sent, nothing noted, and the hold is
            // gone.
            let Some(command) = export_again::without(command, self.view_only_photo()) else {
                return;
            };
            self.send_job(command);
            // The tool says it started now, not when the question was asked: a no says
            // nothing, and a second press waits half a second from the yes.
            if tool {
                self.export.note_started(ctx.input(|i| i.time));
            }
        }
    }

    /// The path of the photo open, if it is open for viewing only.
    fn view_only_photo(&self) -> Option<&Path> {
        match &self.mirror.photo {
            PhotoState::Open(photo) if photo.view_only.is_some() => Some(photo.path.as_path()),
            _ => None,
        }
    }

    /// Whether an alert or the open dialog keeps the main window's actions that open
    /// dialogs at rest, as a sheet does.
    fn asking_modal(&self) -> bool {
        self.asking.is_some() || self.alerts.pending().is_some()
    }

    /// Does what the log window asked: Open Diagnostics settings… opens Settings on
    /// General, as Settings… does; Save to file… asks where, offering the session's name
    /// in the folder the last save went to, or Downloads, unless it is asking already.
    fn log_asked(&mut self, asked: log_window::Asked, ctx: &egui::Context) {
        match asked {
            log_window::Asked::Settings => {
                let page = settings::registry::SETTINGS_WINDOW_PAGE.id;
                let general = apertrust_base::settings::Page::General.id();
                let general = settings_dialog::Change::Set(page, general.into());
                apply_settings(&[general], &mut self.shell, &mut self.keeper, ctx);
                self.run_actions([ActionId::SETTINGS], ctx, &[]);
            }
            log_window::Asked::Save(text) => {
                if self.saving.is_some() {
                    return;
                }
                let name = log_window::file_name(&self.started);
                let last = self.shell.log.folder.as_deref();
                let folder = log_window::save_folder(last, self.downloads.as_deref());
                let saving = dialogs::Saving::ask(ctx, text, &name, folder.as_deref());
                self.saving = Some(saving);
            }
        }
    }

    /// Once the save dialog has its answer: writes the log's text to the file chosen, on a
    /// thread of its own, so a slow disk never holds a frame, and keeps its folder for the
    /// next save. A cancel writes nothing.
    fn log_saved(&mut self, ctx: &egui::Context) {
        let Some(answer) = self.saving.as_mut().and_then(|saving| saving.chosen(ctx)) else {
            return;
        };
        self.saving = None;
        let Some((path, text)) = answer else {
            return;
        };
        if let Some(folder) = path.parent() {
            self.shell.log.folder = Some(folder.to_owned());
        }
        std::thread::spawn(move || {
            if let Err(e) = std::fs::write(&path, text) {
                let path = path.display();
                tracing::warn!(target: "control", "log not saved to {path}: {e}");
            }
        });
    }

    /// Does what a button of the jobs window asked ([`jobs::Mirror::act`]). Closing the
    /// window stops nothing.
    fn jobs_action(&mut self, action: ActivityAction, ctx: &egui::Context) {
        let changed = match self.mirror.jobs.act(action) {
            jobs::Do::Nothing => false,
            jobs::Do::Send(command) => {
                self.session.send(command);
                false
            }
            jobs::Do::Start(command) => {
                // Try again on an import: its copies are kept by its own number too.
                let import = lands(&command, &self.mirror.jobs);
                let number = self.send_job(command);
                if import {
                    self.shell.landed.insert(number, Vec::new());
                }
                true
            }
            jobs::Do::Reveal(what) => {
                reveal::reveal(&what);
                false
            }
            jobs::Do::Changed => true,
            // Built here, with the keys and the state, as every menu is (decision 91).
            jobs::Do::Menu { asked, items } => {
                let state = self.state(ctx);
                let menu = jobs::row_menu(ctx, asked, items, &self.shell.keymap, &state);
                self.dialogs.jobs_menu(asked.job, menu);
                false
            }
        };
        if changed {
            self.jobs_view = self.mirror.jobs.view(&translator(ctx));
            let place = self.shell.jobs_window.position;
            let view = &self.jobs_view;
            jobs::refresh(
                view,
                Vec::new(),
                &mut self.dialogs,
                jobs::Show::Update,
                place,
                ctx,
            );
        }
    }

    /// Opens the photos at `paths` alone, together, the first active ([`open_alone`]).
    /// Leaving folder mode for them, what was open last keeps the folder and photo active
    /// now where its root is the one open, as the app's end would keep them.
    fn open_alone(&mut self, paths: Vec<PathBuf>) {
        let (reopening, waiting) = (self.reopening.as_ref(), self.remembered.waiting.as_ref());
        keep_at_exit(&mut self.shell.recents, reopening, waiting, &self.mirror);
        self.shell.recents.save();
        let (session, before) = (&self.session, self.shell.zoom);
        open_alone(
            paths,
            &mut self.shell.zoom,
            &mut self.mirror,
            &mut |command| session.send(command),
        );
        self.shell.fitted_from(before);
    }

    /// Opens what Open…, a drop, Open With or the command line asked for, or asks the alert
    /// that says why nothing opens, naming the path it refused.
    fn carry_out_opening(&mut self, opening: Opening, ctx: &egui::Context) {
        if opening.is_ok() {
            self.send_drafts(ctx);
        }
        match opening {
            Ok(Opens::Photos(paths)) => self.open_alone(paths),
            Ok(Opens::Folder(path)) => self.open_folder(path),
            Err((path, why)) => {
                let request = alerts::refused_request(ctx, &file_name(&path), why);
                let purpose = alerts::Purpose::Refused;
                self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
            }
        }
    }

    /// Opens the destination of an import that ended having landed the copies `landed`
    /// ([`open_destination`]), the fields' drafts sent first; over several subfolders, the
    /// first is chosen once the root has opened ([`destination_opened`]).
    fn open_destination(&mut self, landed: &[PathBuf], ctx: &egui::Context) {
        if destination(landed).is_none() {
            return;
        }
        self.send_drafts(ctx);
        let (session, before) = (&self.session, self.shell.zoom);
        self.choose_after = open_destination(
            landed,
            self.shell.recents.last(),
            &mut self.remembered,
            &mut self.shell.zoom,
            &mut self.mirror,
            &mut |command| session.send(command),
        );
        self.shell.fitted_from(before);
    }

    /// Opens the folder at `path` in the library, its photos going into the Browser, a way
    /// in: it becomes Collections' root and, once open, the first of the recents; Open
    /// Folder…, Open Recent, Collections' recents and Open This Folder, Locate… and a
    /// dropped folder. The photo shown follows it ([`change_folder`]).
    fn open_folder(&mut self, path: PathBuf) {
        self.change_folder(path, FolderChange::WayIn);
    }

    /// Shows the folder at `path`, chosen in Collections' tree, in the Browser. The photo
    /// shown follows it ([`change_folder`]).
    fn choose_folder(&mut self, path: PathBuf) {
        self.change_folder(path, FolderChange::Choose);
    }

    /// The active folder changed to `path` by `change` ([`change_folder`]).
    fn change_folder(&mut self, path: PathBuf, change: FolderChange) {
        let (session, before) = (&self.session, self.shell.zoom);
        change_folder(
            path,
            change,
            self.shell.recents.last(),
            &mut self.remembered,
            &mut self.shell.zoom,
            &mut self.mirror,
            &mut |command| session.send(command),
        );
        self.shell.fitted_from(before);
    }

    /// File › Close ([`close`]): what was open last is forgotten where it is the folder
    /// closed, and no longer reopens; a photo opened alone leaves it. The photos remembered
    /// this run are forgotten too.
    fn close(&mut self) {
        let session = &self.session;
        let closed = self.mirror.folder.root().map(Path::to_owned);
        close(&mut self.remembered, &mut self.mirror, &mut |command| {
            session.send(command)
        });
        forget_last(&mut self.shell.recents, closed.as_deref());
        self.reopening = None;
    }

    /// Takes in what the engine has reported since the last frame through the mirror
    /// (`mirror.rs`), the one place events enter, and does what it asks in reply. Run first
    /// in `logic`, which eframe calls before each frame and alone while the window is
    /// minimised.
    fn drain(&mut self, ctx: &egui::Context) {
        let mut show = jobs::Show::Nothing;
        for event in self.session.events() {
            // An edit not saved over another program's file, in the person's words.
            let event = match event {
                Event::Failed(SessionError::NotSaved {
                    path,
                    through,
                    error,
                }) => {
                    let why = not_saved_words(&translator(ctx), &error);
                    self.mirror.not_saved(&path, through, &why);
                    continue;
                }
                Event::Failed(SessionError::MoveNotKept { path }) => {
                    let mut args = apertrust_ui::i18n::Args::new();
                    // The edit's file is the photo's name with `.apxmp` after it.
                    args.set("name", file_name(&path.with_extension("")));
                    let words = translator(ctx).text_with("edit-move-not-kept", Some(&args));
                    self.mirror.notice = Some(words);
                    continue;
                }
                event => event,
            };
            for reaction in self.mirror.apply(event) {
                match reaction {
                    Reaction::Jobs(asked) => show = show.max(asked),
                    // The Export tool shows the preview, the newest it holds.
                    Reaction::Preview { through, preview } => {
                        self.export.receive(through, *preview);
                    }
                    Reaction::Summary { through, summary } => {
                        self.metadata.receive(through, summary);
                    }
                    Reaction::FolderOpened(path) => self.shell.remember_folder(path),
                    // Import's, for the task open, in its window or inside the main window,
                    // which keeps its own commands'.
                    // What an import this app started landed, kept until it ends.
                    Reaction::Import(event) => match *event {
                        apertrust_engine::session::LibraryEvent::Imported { open, photos } => {
                            if let Some(landed) = self.shell.landed.get_mut(&open) {
                                landed.extend(photos.into_iter().filter_map(|photo| {
                                    match photo.result {
                                        apertrust_engine::session::library::ImportResult::Copied {
                                            copy,
                                        } => Some(copy),
                                        _ => None,
                                    }
                                }));
                            }
                        }
                        event => self.hand_task(task::Handed::Library(event)),
                    },
                    // Settings a pick measured, kept as the user's own.
                    // A reference's L comes with the photo it was measured on (decision 88).
                    // The photo is the open one's: a reading of an earlier photo is stale
                    // while the next opens, and never comes after its `Opened`.
                    Reaction::Measured { tool, settings } => {
                        let photo = match &self.mirror.photo {
                            PhotoState::Open(photo) => {
                                Some(photo.path.to_string_lossy().into_owned())
                            }
                            _ => None,
                        };
                        for (setting, value) in settings {
                            let Some(of) =
                                tools::reference_photo(self.mirror.tools(), tool, setting)
                            else {
                                self.shell.tool_settings.set(tool, setting, value);
                                continue;
                            };
                            let kept = &mut self.shell.tool_settings;
                            let was = kept.text(tool, of).map(str::to_owned);
                            kept.set_reference(tool, (setting, of), value, photo.clone());
                            // Asked after again only where it changed.
                            let now = kept.text(tool, of).map(str::to_owned);
                            if let Some(path) = now.filter(|now| was.as_ref() != Some(now)) {
                                self.shell.references.check(path, ctx);
                            }
                        }
                    }
                    Reaction::FolderFailed { path, reason } => {
                        self.shell.missing.insert(path, reason);
                    }
                    Reaction::Swapped { open, generation } => {
                        // The system's reduce-motion preference, read as each fade begins.
                        let reduce = apertrust_display::reduce_motion();
                        let kept = &mut self.picture;
                        self.fade = fade::Fade::begin(ctx, kept, open, generation, reduce);
                    }
                    // The frame stays at Fit, and so does the zoom (decision 99).
                    // Only while the zoom is still the one refused: a later choice, sent or
                    // not yet, stands.
                    Reaction::Unzoomed { command }
                        if command >= self.view_sync.number
                            && self.view_sync.sent == Some(self.shell.zoom.view()) =>
                    {
                        self.shell.zoom = zoom::Zoomed::FIT;
                        self.shell.gesture.end();
                        self.view_sync.sent = None;
                    }
                    Reaction::Unzoomed { .. } => {}
                    Reaction::Batch(ended) => {
                        let time = ctx.input(|i| i.time);
                        let notice = styles::tool::batch_notice(&ended, &translator(ctx));
                        self.batch_notice = notice.map(|(said, undo)| (said, undo, time));
                    }
                }
            }
        }
        let session = &self.session;
        reopened(&mut self.reopening, &mut self.mirror, &mut |command| {
            session.send(command)
        });
        self.remembered.remember(&self.mirror);
        self.remembered
            .restore(&mut self.mirror, &mut |command| session.send(command));
        // In the Browser's sort as it is now, which a choice since the last frame changed.
        self.mirror.folder.sort(self.shell.browser.sort);
        selection::open_first(&mut self.opening_first, &mut self.mirror, &mut |command| {
            session.send(command)
        });
        // An import that ended having landed a photo opens its destination, choosing its
        // first subfolder once the root has opened ([`choose_first_day`]).
        if let Some(first) = destination_opened(&mut self.choose_after, &self.mirror) {
            let (session, before) = (&self.session, self.shell.zoom);
            choose_first_day(
                first,
                self.shell.recents.last(),
                &mut self.remembered,
                &mut self.shell.zoom,
                &mut self.mirror,
                &mut |command| session.send(command),
            );
            self.shell.fitted_from(before);
        }
        let mut ended = false;
        for number in self.mirror.jobs.imports_ended() {
            ended = true;
            if let Some(landed) = self.shell.landed.remove(&number) {
                self.open_destination(&landed, ctx);
            }
        }
        // The card in with new photos, Import…'s mark, counted again as an import ends or
        // the trees change.
        self.follow_cards(ended);
        self.shell.card = self.mirror.cards.marked().cloned();
        // The spinner and the window show the jobs as they stand, in the language now.
        self.jobs_view = self.mirror.jobs.view(&translator(ctx));
        let place = self.shell.jobs_window.position;
        // The jobs that opened the window, for it to close itself once they end well.
        let opened = self.mirror.jobs.opened();
        let view = &self.jobs_view;
        jobs::refresh(view, opened, &mut self.dialogs, show, place, ctx);
    }

    /// Sends a tool control's new value and shows it at once, kept, until the engine
    /// reports it; `done` on the last change of a gesture, which saves the edit.
    fn set_control(
        &mut self,
        tool: &'static str,
        control: &'static str,
        value: ControlValue,
        done: bool,
    ) {
        self.send_change(Change::Set {
            tool,
            control,
            value,
            done,
        });
    }

    /// Sends a change of the edit's values ([`sent`]) and shows it at once until a report
    /// includes it.
    fn send_change(&mut self, change: Change) {
        let Some((command, shown)) = sent(change) else {
            return;
        };
        let number = self.send_edit(command);
        for pending in shown {
            self.pend(number, pending);
        }
    }

    /// Shows `pending`, sent as command `number`, until a report includes it
    /// ([`Mirror::pend`]).
    fn pend(&mut self, number: u64, pending: Pending) {
        self.mirror.pend(number, pending);
    }

    /// Sends what a tool section asks of the session, shown at once until a report
    /// includes it, or applies what it asks of the section's own state. A photo open for
    /// viewing only takes no change of its edit, whose controls and resets are drawn
    /// disabled, nor a tool's picker turned on.
    fn change(&mut self, change: Change, ctx: &egui::Context) {
        let edits = matches!(
            change,
            Change::Set { .. }
                | Change::Reset { .. }
                | Change::Keep { .. }
                | Change::ResetTool { .. }
                | Change::Enable { .. }
                | Change::ApplyPreset { .. }
                | Change::Action { .. }
                | Change::Step(_)
                | Change::Preset { .. }
                | Change::Picker {
                    action: PickerAction::On { .. },
                    ..
                }
        );
        // Only the open photo's values, once they have arrived, can be changed: not the
        // defaults drawn with no photo or while one opens, nor a photo open for viewing
        // only.
        if edits && !self.mirror.takes_edits() {
            return;
        }
        // No focused tool: a tool's picker on turns off as another tool's control changes
        // or its own section closes (decision 104), before that change.
        let open = |tool: &str| {
            let mut tools = self.mirror.tools().iter().map(|t| &t.definition().tool);
            tools
                .find(|declared| declared.id == tool)
                .is_some_and(|declared| self.shell.section_open(declared))
        };
        if let Some(why) = cursors::ended_by(&change, self.mirror.pickers.active(), open) {
            self.picker_off(why, ctx);
        }
        match change {
            change @ (Change::Set { .. }
            | Change::Reset { .. }
            | Change::Keep { .. }
            | Change::ResetTool { .. }
            | Change::Step(_)) => self.send_change(change),
            // A rocker's click, said politely as it is sent (decision 115).
            Change::Enable { .. } => {
                self.shell.say_change(&change, ctx);
                self.send_change(change);
            }
            // Nothing to show before the session reports it: the option's values are the
            // photo's, which only the session knows.
            Change::ApplyPreset {
                tool,
                preset,
                option,
            } => {
                self.send_edit(Command::ApplyPreset {
                    tool: tool.to_owned(),
                    preset: preset.to_owned(),
                    option: option.to_owned(),
                });
            }
            // darktable's button, run on the values shown: each control it writes, one
            // change, shown at once as a slider's is.
            Change::Action {
                tool,
                action,
                values,
            } => {
                let PhotoState::Open(photo) = &self.mirror.photo else {
                    return;
                };
                // The facts it reads, from the publishing tools as the mirror shows them, so
                // a button and its registry action, which both come here, read the same.
                let read = tools::published(
                    self.mirror.tools(),
                    &self.mirror.values.tools,
                    tool,
                    action,
                    &photo.image,
                );
                let writes = tools::action_writes(
                    self.mirror.tools(),
                    tool,
                    action,
                    &values,
                    &read,
                    &photo.image,
                    self.view_only(),
                );
                for (control, value, done) in writes {
                    self.set_control(tool, control, value, done);
                }
            }
            Change::Toggle { tool, shift } => {
                let mut tools = self
                    .mirror
                    .tools()
                    .iter()
                    .map(|tool| &tool.definition().tool);
                match tools.find(|declared| declared.id == tool) {
                    Some(declared) => self.shell.toggle_section(declared, shift),
                    // Only a section the mirror's tools drew asks; any other is a bug.
                    None => tracing::warn!(target: "control", "no tool {tool} to open or close"),
                }
            }
            Change::Group { tool, group } => self.shell.toggle_group(tool, group),
            Change::Tab { .. } => self.panels.apply(&change),
            // An item of the tool's ⋯, run where it can run then, as its keys run it.
            Change::Run(id) => self.run_actions([id], ctx, &[]),
            Change::Preset { tool, item } => self.preset(tool, item, ctx),
            Change::Picker {
                tool,
                picker,
                action,
                keys,
            } => {
                let settings = self.shell.tool_settings.of(tool);
                let picker = PickerRef::Tool { tool, picker };
                let command = pickers::pressed(picker, action, keys, settings);
                self.send_picker(command, ctx);
            }
            // A utility's, by its key in full: kept in the settings store through the
            // utility, never the tools' settings and never sent to the session, which takes
            // them with the command that uses them, as Export's with an export (decision
            // 93).
            Change::Setting {
                tool,
                setting,
                value,
                ..
            } if apertrust_tools::utility::utility(tool).is_some() => {
                let keeper = &self.keeper;
                let overridden = |key: &str| {
                    let declared = apertrust_export::settings::registry::ALL.iter();
                    let mut declared = declared.filter(|declared| declared.id() == key);
                    declared.any(|declared| keeper.overridden(*declared))
                };
                let (export, shell) = (&mut self.export, &mut self.shell.export);
                utility_setting(tool, setting, &value, export, shell, overridden);
                ctx.request_repaint();
            }
            // Kept as the user moves it; the session takes them as the gesture ends, and
            // applies the tool's latest reading again by them, as darktable's settings
            // callback does (`exposure.c:1170-1175`).
            Change::Setting {
                tool,
                setting,
                value,
                done,
            } => {
                self.shell.tool_settings.set(tool, setting, value);
                if done {
                    let settings = self.shell.tool_settings.of(tool);
                    self.send_picker(PickerCommand::Settings { tool, settings }, ctx);
                }
            }
            // Both go together (decision 88); a picker toward it turns off in the session.
            Change::ClearReference {
                tool,
                lightness,
                photo,
            } => {
                (self.shell.tool_settings).clear_reference(tool, (lightness, photo));
                let settings = self.shell.tool_settings.of(tool);
                let active = self.mirror.pickers.active();
                let ending = cursors::cleared_by(self.mirror.tools(), tool, &settings, active);
                let number = self.send_picker(PickerCommand::Settings { tool, settings }, ctx);
                if let Some(why) = ending {
                    self.shell.cursors.ending(number, why);
                }
                // A pick measured before it hands no reference back over the clear.
                self.mirror.picked.settings_cleared(tool, number);
            }
        }
    }

    /// Sends a colour picker's command (decision 79) and shows what it asks at once: a
    /// picker turned on, with the focus moved to the photo, or off, and a region moved; the
    /// live region waits for the reading of a command that applies one, and the save
    /// state, for a command that completes a change, for the values its pick reports.
    fn send_picker(&mut self, command: PickerCommand, ctx: &egui::Context) -> u64 {
        // The person's own `Off`, from the picker's button or its keys on the photo, is
        // said by nothing more (decision 104).
        let off = command == PickerCommand::Off;
        let showing = pickers::Showing::of(&command, self.mirror.tools());
        // A tool's pick is a change on the edit, which the session answers with a
        // write, or the edit reported held where it wrote nothing; the Colour picker's
        // writes nothing.
        let completes = pickers::completes_edit(&command, self.mirror.pickers.active());
        let number = self.session.send(Command::Picker(command));
        if off {
            self.shell.cursors.ending(number, cursors::Ended::Asked);
        }
        let mirror = &mut self.mirror;
        if completes {
            mirror.saving.sent(number, true, Instant::now());
        }
        showing.sent(
            number,
            &mut mirror.pickers,
            &mut self.said,
            &mirror.values,
            ctx,
        );
        number
    }

    /// What an item of `tool`'s presets does (decision 106; `presets.rs`): for a processing
    /// tool, Default settings and a preset applied as one history step each; for Export,
    /// Default settings, a built-in preset and the person's applied to its settings with no
    /// history step ([`App::export_preset`]); for both, Save as Preset… and Rename… their
    /// dialog, Update and Delete their alert first. A preset that has gone or is parked by
    /// the time it is chosen is not applied.
    fn preset(&mut self, tool: &'static str, item: presets::Item, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let words = apertrust_ui::translator(ctx);
        if tool == export::ID || tool == metadata::ID {
            let title = words.text(&format!("section-{tool}"));
            let taken = || presets::taken_settings(&folder, tool, &words);
            match item {
                presets::Item::Save | presets::Item::Rename(_) => {
                    self.name_preset(tool, title, taken(), item, ctx);
                }
                presets::Item::Update(_) | presets::Item::Delete(_) => {
                    self.ask_preset(tool, item, ctx);
                }
                presets::Item::Default | presets::Item::Builtin(_) | presets::Item::Apply(_)
                    if tool == metadata::ID =>
                {
                    self.metadata_preset(&folder, item);
                }
                presets::Item::Default | presets::Item::Builtin(_) | presets::Item::Apply(_) => {
                    self.export_preset(&folder, item);
                }
            }
            return;
        }
        let Some(found) = self.tool(tool) else {
            return;
        };
        let title = words.text(&apertrust_tools::messages::title(tool));
        match item {
            presets::Item::Default => {
                let number = self.send_edit(presets::default_settings(tool));
                self.pend(number, Pending::ResetTool { tool });
            }
            presets::Item::Apply(name) => match presets::find(&folder, found, &name) {
                Some(presets::Listed {
                    values: Ok(values), ..
                }) => {
                    self.send_edit(presets::apply(tool, &name, values));
                    self.shell.presets.choose(tool, &name);
                }
                _ => tracing::warn!(target: "settings", "{tool}'s preset {name} cannot be applied"),
            },
            // No processing tool has presets built in yet.
            presets::Item::Builtin(_) => {}
            presets::Item::Save | presets::Item::Rename(_) => {
                let taken = presets::taken(&folder, found, &words);
                self.name_preset(tool, title, taken, item, ctx);
            }
            presets::Item::Update(_) | presets::Item::Delete(_) => self.ask_preset(tool, item, ctx),
        }
    }

    /// Save as Preset… or Rename… of `tool`'s presets, `item`: their dialog, `title` the
    /// tool's, the names `taken` refused, a new preset's name the first free one.
    fn name_preset(
        &mut self,
        tool: &'static str,
        title: String,
        taken: Vec<String>,
        item: presets::Item,
        ctx: &egui::Context,
    ) {
        let dialog = match item {
            presets::Item::Rename(name) => presets::NameDialog::rename(tool, title, taken, name),
            _ => {
                let name = presets::free_name(&title, 1, &taken, &apertrust_ui::translator(ctx));
                presets::NameDialog::save(tool, title, taken, name)
            }
        };
        self.dialogs.open(presets::Sheet(dialog), None, ctx);
    }

    /// Update or Delete of `tool`'s preset, `item`: its alert first, the answer carried out
    /// by [`App::preset_confirmed`].
    fn ask_preset(&mut self, tool: &'static str, item: presets::Item, ctx: &egui::Context) {
        let (purpose, request, name) = match item {
            presets::Item::Update(name) => (
                alerts::Purpose::UpdatePreset,
                alerts::update_preset_request(ctx, &name),
                name,
            ),
            presets::Item::Delete(name) => (
                alerts::Purpose::DeletePreset,
                alerts::delete_preset_request(ctx, &name),
                name,
            ),
            _ => return,
        };
        let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        if asked == dialog_host::Ask::Shown {
            self.preset_asked = Some((tool, name));
        }
    }

    /// Default settings, a built-in preset or the person's, `item`, applied to the Export
    /// tool's settings, kept by the shell as a row's change is, with no history step: Export
    /// edits no photo (decision 106). The person's presets in `folder` are read again, so
    /// the Summary names the one in use.
    fn export_preset(&mut self, folder: &Path, item: presets::Item) {
        let listed = presets::read_settings(folder, export::ID);
        match item {
            presets::Item::Default => self.export.apply(&Vec::new()),
            presets::Item::Builtin(id) => {
                let builtins = presets::builtins(export::ID).into_iter();
                match builtins.into_iter().find(|(own, _)| *own == id) {
                    Some((_, settings)) => self.export.apply(&settings),
                    None => {
                        tracing::warn!(target: "settings", "export: no preset built in as {id}")
                    }
                }
            }
            presets::Item::Apply(name) => match listed.iter().find(|preset| preset.name == name) {
                Some(presets::Listed {
                    values: Ok(settings),
                    ..
                }) => {
                    self.export.apply(settings);
                    self.shell.presets.choose(export::ID, &name);
                }
                _ => tracing::warn!(target: "settings", "export's preset {name} cannot be applied"),
            },
            _ => {}
        }
        self.export.set_presets(listed);
        self.shell.export = self.export.values().clone();
    }

    /// Default settings, a built-in preset or the person's in `folder`, `item`, applied to
    /// the Metadata tool's view with no history step (decision 110), as Export's are.
    fn metadata_preset(&mut self, folder: &Path, item: presets::Item) {
        if let Some(name) = self.metadata.apply_item(folder, &item) {
            self.shell.presets.choose(metadata::ID, &name);
        }
        self.shell.metadata = self.metadata.view().clone();
    }

    /// What Save as Preset… or Rename… asked as its button was pressed: the tool's values now,
    /// or Export's settings but those `--conf` gives, written as a preset, or its preset
    /// renamed, which is then the one Update, Rename… and Delete… act on. A file that
    /// cannot be written is logged under `-d settings`.
    fn preset_named(&mut self, asked: presets::Asked) {
        let (tool, name) = match &asked {
            presets::Asked::Save { tool, name, .. } => (*tool, name.clone()),
            presets::Asked::Rename { tool, to, .. } => (*tool, to.clone()),
        };
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let build = apertrust_base::program!().version;
        let done = if tool == metadata::ID {
            match &asked {
                presets::Asked::Save { description, .. } => {
                    let named = (name.as_str(), description.as_deref());
                    let settings = self.metadata.preset_settings();
                    presets::save_settings(&folder, tool, settings, named, build)
                }
                presets::Asked::Rename { from, .. } => {
                    presets::rename_settings(&folder, tool, from, &name)
                }
            }
        } else if tool == export::ID {
            let done = match &asked {
                presets::Asked::Save { description, .. } => {
                    let named = (name.as_str(), description.as_deref());
                    let settings = self.export.preset_settings();
                    presets::save_settings(&folder, tool, settings, named, build)
                }
                presets::Asked::Rename { from, .. } => {
                    presets::rename_settings(&folder, tool, from, &name)
                }
            };
            self.export
                .set_presets(presets::read_settings(&folder, export::ID));
            done
        } else {
            let Some(found) = self.tool(tool) else {
                return;
            };
            match &asked {
                presets::Asked::Save { description, .. } => {
                    let Some(state) = self.mirror.values.tools.iter().find(|s| s.tool == tool)
                    else {
                        return;
                    };
                    let named = (name.as_str(), description.as_deref());
                    presets::save(&folder, found, state, named, build)
                }
                presets::Asked::Rename { from, .. } => presets::rename(&folder, found, from, &name),
            }
        };
        match done {
            Ok(_) => self.shell.presets.choose(tool, &name),
            Err(error) => tracing::warn!(target: "settings", "{tool}'s preset {name}: {error}"),
        }
    }

    /// The alert asked for `tool`'s preset `name` answered yes: Update writes the tool's
    /// values now, or Export's settings, over it, Delete removes it, so it is gone from the
    /// list at once.
    fn preset_confirmed(&mut self, update: bool, ctx: &egui::Context) {
        let Some((tool, name)) = self.preset_asked.take() else {
            return;
        };
        // A style's Delete Style…, from the styles folder, by its file.
        if tool == styles::tool::ID {
            let Some(folder) = self.shell.presets.styles() else {
                return;
            };
            if let Err(error) = styles::delete(&folder, &name) {
                tracing::warn!(target: "settings", "style {name}: {error}");
                let name = self
                    .listed_style(&name)
                    .map_or(name, |style| style.name.clone());
                let said =
                    styles::not_changed(&translator(ctx), styles::NOT_DELETED, &name, &error);
                self.status = Some((said, ctx.input(|i| i.time)));
            }
            self.shell.styles.listed = None;
            return;
        }
        let Some(folder) = self.shell.presets.folder(tool) else {
            return;
        };
        let build = apertrust_base::program!().version;
        let done = if tool == metadata::ID {
            if update {
                let settings = self.metadata.preset_settings();
                presets::update_settings(&folder, tool, settings, &name, build).map(drop)
            } else {
                presets::delete_settings(&folder, tool, &name)
            }
        } else if tool == export::ID {
            let done = if update {
                let settings = self.export.preset_settings();
                presets::update_settings(&folder, tool, settings, &name, build).map(drop)
            } else {
                presets::delete_settings(&folder, tool, &name)
            };
            self.export
                .set_presets(presets::read_settings(&folder, export::ID));
            done
        } else {
            let Some(found) = self.tool(tool) else {
                return;
            };
            if update {
                let Some(state) = self.mirror.values.tools.iter().find(|s| s.tool == tool) else {
                    return;
                };
                presets::update(&folder, found, state, &name, build).map(drop)
            } else {
                presets::delete(&folder, found, &name)
            }
        };
        match done {
            Ok(()) if !update => self.shell.presets.forget(tool, &name),
            Ok(()) => {}
            Err(error) => tracing::warn!(target: "settings", "{tool}'s preset {name}: {error}"),
        }
    }

    /// What the Styles tool asked for (decision 106; `styles::tool`): a style applied to the
    /// active photo as `styles.mode` says, the Viewer saying what of it was left out; a
    /// style applied cleared; Rename Style…'s and Copy to Custom Styles…'s dialogs, each
    /// refusing a name a style holds, built in or the person's; Delete Style…'s alert; a
    /// folder of the tree opened or closed; Find style's text; and the mode.
    fn styles_asked(&mut self, actions: Vec<styles::tool::Action>, ctx: &egui::Context) {
        use styles::tool::Action;
        for action in actions {
            match action {
                // Not while the photo takes no edit yet, opening, or none at all; with
                // several selected, a view-only active photo is skipped by the batch.
                Action::Apply(_)
                    if self.mirror.selection_pending()
                        || !self.mirror.takes_edits()
                            && !(self.mirror.takes_batches()
                                && selection::batched(&self.mirror).len() > 1) => {}
                Action::Clear { .. } if !self.mirror.takes_edits() => {}
                Action::Apply(file) => {
                    let Some(style) = self.listed_style(&file).cloned() else {
                        continue;
                    };
                    let (mode, applied) = (self.shell.style_mode, &self.mirror.values.styles);
                    if let Some(mut command) = styles::tool::apply(&style, mode, applied) {
                        // Every selected photo, as one batch (decision 109).
                        if let Command::ApplyStyle { photos, .. } = &mut command {
                            *photos = selection::batched(&self.mirror);
                        }
                        self.send_edit(command);
                        if let Some(said) = styles::tool::left_out(&style, &translator(ctx)) {
                            self.status = Some((said, ctx.input(|i| i.time)));
                        }
                    }
                }
                Action::Clear { name, file } => {
                    self.send_edit(styles::tool::clear(&name, &file));
                }
                Action::Rename(ref file) | Action::Copy(ref file) => {
                    let Some(folder) = self.shell.presets.styles() else {
                        continue;
                    };
                    let Some(name) = self.listed_style(file).map(|style| style.name.clone()) else {
                        continue;
                    };
                    let words = translator(ctx);
                    let refused = styles::refused(&folder, &words);
                    let file = file.clone();
                    let dialog = match action {
                        Action::Copy(_) => styles::RenameDialog::copy(name, file, refused, &words),
                        _ => styles::RenameDialog::new(name, file, refused),
                    };
                    self.dialogs.open(presets::Sheet(dialog), None, ctx);
                }
                Action::Delete(file) => {
                    let Some(style) = self.listed_style(&file) else {
                        continue;
                    };
                    let request = alerts::delete_request(ctx, &style.name, "style");
                    let purpose = alerts::Purpose::DeletePreset;
                    let asked = self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
                    if asked == dialog_host::Ask::Shown {
                        self.preset_asked = Some((styles::tool::ID, file));
                    }
                }
                Action::Toggle(path) => {
                    let open = &mut self.shell.styles.open;
                    if !open.remove(&path) {
                        open.insert(path);
                    }
                }
                Action::Find(text) => self.shell.styles.find = text,
                Action::Mode(mode) => self.shell.style_mode = mode,
            }
            ctx.request_repaint();
        }
    }

    /// The style the Styles tool lists in `file` ([`styles::tool::Listed::file`]).
    fn listed_style(&self, file: &str) -> Option<&styles::tool::Listed> {
        let mut listed = self.shell.styles.listed.iter().flatten();
        listed.find(|style| style.file() == file)
    }

    /// What Rename Style… asked: the style `from`, in `file`, named `to`, the tree read
    /// again, or the Viewer saying why it could not be.
    fn rename_style(&mut self, (from, file): (&str, &str), to: &str, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        if let Err(error) = styles::rename(&folder, file, to) {
            tracing::warn!(target: "settings", "style {from}: {error}");
            let said = styles::not_changed(&translator(ctx), styles::NOT_RENAMED, from, &error);
            self.status = Some((said, ctx.input(|i| i.time)));
        }
        self.shell.styles.listed = None;
    }

    /// What Copy to Custom Styles… asked: the built-in style shown as `from`, in `file`,
    /// `builtin:<id>`, written into the styles folder as `to`, the tree read again, or the
    /// Viewer saying why it could not be.
    fn copy_style(&mut self, (from, file): (&str, &str), to: &str, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        let Some(id) = file.strip_prefix(styles::tool::BUILT_IN_FILE) else {
            return;
        };
        let build = apertrust_base::program!().version;
        if let Err(error) = styles::copy(&folder, id, to, build) {
            tracing::warn!(target: "settings", "style {to}: {error}");
            let said = styles::not_changed(&translator(ctx), styles::NOT_COPIED, from, &error);
            self.status = Some((said, ctx.input(|i| i.time)));
        }
        self.shell.styles.listed = None;
    }

    /// Create a Style… and Save Edit as Style… (decision 106; `styles`): their dialog,
    /// over the tools the active photo's edit touches, refusing the styles' names.
    fn style_dialog(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        let words = translator(ctx);
        let lines = styles::lines(self.mirror.tools(), &self.mirror.values.tools, &words);
        let dialog = styles::StyleDialog::new(styles::refused(&folder, &words), lines);
        self.dialogs.open(presets::Sheet(dialog), None, ctx);
    }

    /// What Create a Style… asked as Create was pressed: the tools checked written as a
    /// style with their values now, and the Viewer saying so, or why it could not be,
    /// which is logged under `-d settings` too. No history step: no photo changes.
    fn create_style(&mut self, asked: styles::Asked, ctx: &egui::Context) {
        let Some(folder) = self.shell.presets.styles() else {
            return;
        };
        let build = apertrust_base::program!().version;
        let (tools, states) = (self.mirror.tools(), &self.mirror.values.tools);
        let done = styles::create(&folder, tools, states, &asked, build);
        self.shell.styles.listed = None;
        if let Err(error) = &done {
            tracing::warn!(target: "settings", "style {}: {error}", asked.name);
        }
        let said = styles::said(&translator(ctx), &asked.name, done.as_ref().err());
        self.status = Some((said, ctx.input(|i| i.time)));
    }

    /// Copy Edit (decision 106; `styles::Copied`): the active photo's edit, its tools safe
    /// to copy, kept for the run in place of any copied before, and the Viewer saying "Edit
    /// copied: 5 tools". No history step, nothing written.
    fn copy_edit(&mut self, ctx: &egui::Context) {
        let PhotoState::Open(photo) = &self.mirror.photo else {
            return;
        };
        if !styles::can_copy(&self.mirror, self.session.values_due()) {
            return;
        }
        let copied =
            styles::Copied::new(&photo.path, self.mirror.tools(), &self.mirror.values.tools);
        self.status = Some((copied.said(&translator(ctx)), ctx.input(|i| i.time)));
        self.shell.copied = Some(copied);
    }

    /// Apply Edit (decisions 106 and 109): the edit copied applied in Append mode, to the
    /// active photo, or with several selected to every one of them as one batch, which
    /// skips and names a photo that cannot take it.
    fn apply_copied(&mut self) {
        let copied = self.shell.copied.as_ref();
        let Some(copied) = copied.filter(|copied| styles::can_apply(Some(copied), &self.mirror))
        else {
            return;
        };
        let command = Command::ApplyEdit {
            from: copied.from.clone(),
            tools: copied.tools.clone(),
            photos: selection::batched(&self.mirror),
        };
        self.send_edit(command);
    }

    /// The processing tool `id`, among the mirror's.
    fn tool(&self, id: &str) -> Option<&'static dyn ProcessingTool> {
        (self.mirror.tools().iter())
            .find(|tool| tool.definition().tool.id == id)
            .copied()
    }

    /// Sends a command that changes the edit: the Toolbar's save state waits for the
    /// session to report a write that includes it, one that completes a change at once.
    fn send_edit(&mut self, command: Command) -> u64 {
        // Why a tool's picker on turns off in the session, said as it does.
        let ending = match self.mirror.pickers.active() {
            Some(PickerRef::Tool { tool, .. }) => cursors::ending_of(&command, tool),
            _ => None,
        };
        let completes = completes(&command);
        let clears = pickers::Picked::clears(&command);
        let number = self.session.send(command);
        if let Some(why) = ending {
            self.shell.cursors.ending(number, why);
        }
        self.mirror.picked.sent(number, clears);
        self.mirror.saving.sent(number, completes, Instant::now());
        number
    }

    /// The save warning pressed: why the edit's last write failed, with Try Again, which
    /// writes it again. Nothing while another alert is up.
    fn ask_why_not_saved(&mut self, ctx: &egui::Context) {
        let (Some(why), PhotoState::Open(photo)) =
            (&self.mirror.saving.failure, &self.mirror.photo)
        else {
            return;
        };
        let request = alerts::save_request(ctx, &file_name(&photo.path), why);
        self.alerts
            .ask(&mut self.dialogs, alerts::Purpose::Save, &request, ctx);
    }

    /// Sends a rating's `command`, its change laid over the open photo's rating until a
    /// report includes it, so a toggle pressed again before then goes back
    /// ([`Mirror::rating_sent`]).
    fn send_rating(&mut self, command: Command) {
        let number = self.session.send(command.clone());
        self.mirror.rating_sent(&command, number);
    }

    /// Edit › Discard History… and the History section's ⋯ item ([`alerts::discard`]): asks
    /// first, unless the setting says not to (`history.ask_before_discard`), and sends
    /// `DiscardHistory` on a yes ([`App::alert_answered`]). An edit open for viewing only
    /// because part of its history cannot be read always asks, saying that what could not
    /// be read goes too and nothing takes it back, naming its file so a copy can be kept
    /// first (decision 78). Where the platform shows no alert, only what asks nothing runs.
    fn discard_history(&mut self, ctx: &egui::Context) {
        let alerts = dialog_host::platform::shows_alerts(ctx.os());
        let step = alerts::discard(self.discarded(), self.shell.discard, alerts);
        self.discard_step(step, ctx);
    }

    /// The photo open as Discard History… acts on it, if one is.
    fn discarded(&self) -> Option<alerts::Discarding> {
        let PhotoState::Open(photo) = &self.mirror.photo else {
            return None;
        };
        Some(alerts::Discarding {
            open: photo.open,
            unreadable: unreadable(&self.mirror.photo),
        })
    }

    /// Does what Discard History… is to do: asks, noting the photo asked for, the question
    /// left unasked while another alert is up; sends it; or nothing.
    fn discard_step(&mut self, step: alerts::Discard, ctx: &egui::Context) {
        self.discarding = None;
        match step {
            alerts::Discard::Nothing => {}
            alerts::Discard::Send(_) => {
                self.send_edit(Command::DiscardHistory);
            }
            alerts::Discard::Ask(asked) => {
                let PhotoState::Open(photo) = &self.mirror.photo else {
                    return;
                };
                let file = file_name(&apertrust_engine::sidecar::path_for(&photo.path));
                let held = self.shell.discard.held();
                let request = alerts::discard_request(ctx, held, asked.unreadable, &file);
                let purpose = alerts::Purpose::Discard;
                match self.alerts.ask(&mut self.dialogs, purpose, &request, ctx) {
                    dialog_host::Ask::Shown => self.discarding = Some(asked),
                    _ => {
                        tracing::warn!(target: "control", "discard history not asked: no alert shown")
                    }
                }
            }
        }
    }

    /// What the actions' availability depends on, for the keys and the menus: the shell's,
    /// with the open dialog and the host's dialog ([`with_dialogs`]).
    fn state(&self, ctx: &egui::Context) -> State {
        let state = with_dialogs(
            self.shell_state(ctx),
            self.asking_modal(),
            self.dialogs.shown(),
        );
        if self.start.shown {
            in_start(state)
        } else {
            state
        }
    }

    /// What the main window's own controls are drawn from: [`App::state`], but as though no
    /// dialog's window had the focus, since a window's controls act on it whichever window
    /// has the focus, as AppKit checks a toolbar's items against their own window.
    fn state_in_window(&self, ctx: &egui::Context) -> State {
        let shown = self.dialogs.shown().map(|shown| dialog_host::Shown {
            focused: false,
            ..shown
        });
        with_dialogs(self.shell_state(ctx), self.asking_modal(), shown)
    }

    /// The shell's part of the actions' availability, with the photo's.
    fn shell_state(&self, ctx: &egui::Context) -> State {
        let open = matches!(self.mirror.photo, PhotoState::Open(_));
        // A photo open for viewing only has nothing Reset could take back, nor one still
        // opening, read-only until it is live (decision 77); nor anything Undo and Redo
        // could, which the session refuses there.
        let takes = self.mirror.takes_edits();
        let resettable = self.mirror.resettable() && takes;
        let state = self.shell.state(ctx, open, resettable);
        let history = self.mirror.history.as_ref().filter(|_| takes);
        let options = history_options(&self.mirror, self.shell.discard, ctx.os());
        State {
            shown: !self.mirror.folder.order().is_empty(),
            waiting: self.mirror.photo.asked().is_some() && !self.mirror.live(),
            editable: takes && self.mirror.live(),
            tool_actions: actions::tool_action_bits(&self.mirror.values.tools),
            view_only: self.view_only(),
            styles: styles::can_create(&self.mirror) && self.shell.presets.styles().is_some(),
            copy: styles::can_copy(&self.mirror, self.session.values_due()),
            apply: styles::can_apply(self.shell.copied.as_ref(), &self.mirror),
            opened: opened(&self.mirror),
            undo: history.is_some_and(|h| h.undo.is_some()),
            redo: history.is_some_and(|h| h.redo.is_some()),
            compress: options.compress,
            truncate: options.truncate,
            discard: options.discard,
            unreadable: options.unreadable,
            discard_why: history::discard_why(options),
            exportable: selection::exportable(&self.mirror),
            // The photos selected, the active one at least while there is one.
            photos: (self.mirror.selected_count())
                .max(usize::from(self.mirror.photo.asked().is_some())),
            exported: selection::exported_count(&self.mirror),
            select: selection::selectable(&self.mirror),
            next: selection::stepped(true, &self.mirror).is_some(),
            previous: selection::stepped(false, &self.mirror).is_some(),
            rating: self.mirror.rateable(),
            ..state
        }
    }

    /// Runs `tool`'s own action `action` as pressing its button does (decision 91): on the
    /// tool's values the mirror holds, through the same change, each control it writes one
    /// change and one history step.
    fn tool_action(&mut self, tool: &'static str, action: &'static str, ctx: &egui::Context) {
        let change = tool_action_change(&self.mirror.values, tool, action);
        self.change(change, ctx);
    }

    /// Turns `tool`, not always on, on or off from its `tool-<tool>-enable` (decision 115), as
    /// its rocker does: the same change from the on state the mirror shows, its pending
    /// changes included, said politely and one history step.
    fn enable(&mut self, tool: &'static str, ctx: &egui::Context) {
        if let Some(change) = enable_change(&self.mirror.values, tool) {
            self.change(change, ctx);
        }
    }

    /// Keeps what the cursors' readiness reads of the photo up to date for this frame
    /// (decision 104): why no pick can be made, the photo still opening or open for
    /// viewing only, as a tool's picker button says, and the photo open.
    fn follow_cursors(&mut self, ctx: &egui::Context) {
        let words = translator(ctx);
        let why = controls_opening(&self.mirror, &words);
        self.shell.pick_why = why.or_else(|| view_only_words(&self.mirror, &words));
        self.shell.pick_photo = self.mirror.photo.asked().map(Path::to_owned);
        let mut tools = self.mirror.values.tools.iter();
        self.shell.pick_hidden = tools.find(|state| state.hidden).map(|state| state.tool);
    }

    /// Does what the person's choice of a cursor this frame asks of the pickers (decision
    /// 104): a cursor other than the picker on's, Select by Esc among them, turns it off; a
    /// picker cursor turns its picker on as its button does, the same `On` from the area the
    /// picker holds, the well choosing the cursor as the picker turns on.
    fn follow_chosen_cursor(&mut self, ctx: &egui::Context) {
        let active = self.mirror.pickers.active();
        if self.shell.cursors.ends(active) {
            self.picker_off(cursors::Ended::Asked, ctx);
        }
        if let Some(PickerRef::Tool { tool, picker }) = self.shell.cursors.asked_picker(active) {
            let action = PickerAction::On { area: true };
            let keys = PickKeys::default();
            let change = Change::Picker {
                tool,
                picker,
                action,
                keys,
            };
            self.change(change, ctx);
        }
    }

    /// The chosen cursor's face pressed again: a picker cursor's turns its picker off, as a
    /// second press on its picker button does (`docs/cursors.md`, The well).
    fn cursor_again(&mut self, cursor: cursors::Cursor, ctx: &egui::Context) {
        if self
            .shell
            .cursors
            .again(cursor, self.mirror.pickers.active())
        {
            self.picker_off(cursors::Ended::Asked, ctx);
        }
    }

    /// Turns the picker on off, screen readers hearing `why` as it does.
    fn picker_off(&mut self, why: cursors::Ended, ctx: &egui::Context) {
        let number = self.send_picker(PickerCommand::Off, ctx);
        self.shell.cursors.ending(number, why);
    }

    /// Whether the photo open is open for viewing only: a newer Apertrust wrote its edit,
    /// which the session never changes (decision 43).
    fn view_only(&self) -> bool {
        matches!(&self.mirror.photo, PhotoState::Open(photo) if photo.view_only.is_some())
    }

    /// Runs `ids`, from the keys, the clicks or the menus, in order, each only if it can
    /// run where it is then (`Shell::run`), sending the session the commands they make;
    /// `regions` are the frame's, for F6.
    /// Sends the zoom where the person moved it since the view was last sent
    /// ([`ViewSync::flush`]), before a command that may turn the photo or leave it.
    fn flush_view(&mut self) {
        let session = &self.session;
        let send = &mut |command| session.send(command);
        let view = self.shell.zoom.view();
        self.view_sync.flush(view, Instant::now(), send);
    }

    /// Each Metadata field's draft ended with no press, sent to the photos it began on while
    /// they are still the session's (decision 110), before a command that leaves them: a
    /// batch is refused while the next photo opens.
    fn send_drafts(&mut self, ctx: &egui::Context) {
        for command in self.metadata.drafts(ctx, &translator(ctx)) {
            let sent = command.clone();
            let number = self.send_edit(command);
            self.metadata.command_sent(&sent, number);
        }
    }

    /// Opens `content` as `presentation` says (decision 114), sending the session its
    /// commands through a sender of the session's own, numbered with the app's: in a task
    /// window of its own (decision 113), modal to the main window ([`Shell::task_window`]),
    /// or inside the main window ([`Shell::open_inside`]), the Mac's modeless Settings
    /// closed first as a modal window's opening closes it.
    fn open_task(
        &mut self,
        content: Box<dyn task::Content>,
        presentation: task::Presentation,
        ctx: &egui::Context,
    ) {
        let sender = self.session.sender();
        let send: task::Sender = Box::new(move |command| sender.send(command));
        match presentation {
            task::Presentation::Window => {
                let window = self.shell.task_window(content, send, ctx);
                self.task_open = window.open();
                self.dialogs.open(window, None, ctx);
            }
            task::Presentation::Inside => {
                self.dialogs.close_modeless();
                let still = apertrust_display::reduce_motion();
                self.task_open = self.shell.open_inside(content, send, still, ctx);
            }
        }
    }

    /// Hands `handed` to the task open, inside the main window where it is there, else to
    /// the dialog open, a task window's.
    fn hand_task(&mut self, handed: task::Handed) {
        match self.shell.inside.as_mut() {
            Some(inside) => inside.hand(handed),
            None => self.dialogs.hand(handed),
        }
    }

    fn run_actions(
        &mut self,
        ids: impl IntoIterator<Item = ActionId>,
        ctx: &egui::Context,
        regions: &[egui::Rect],
    ) {
        for id in ids {
            let id = match quit_to_restart(id, &mut self.restart) {
                Ok(id) => id,
                Err(error) => {
                    self.restart_failed(&error, ctx);
                    continue;
                }
            };
            // The open dialog and the overwrite question are answered before Quit runs; the
            // quit alert is Quit's own, and decides below.
            let overwrite = self.alerts.pending() == Some(alerts::Purpose::Overwrite);
            if !hold_for_panel(id, self.asking.is_some() || overwrite, &mut self.quit_held) {
                continue;
            }
            // In the Browser's sort as an earlier action may have left it, which Next Photo
            // and Previous Photo read.
            self.mirror.folder.sort(self.shell.browser.sort);
            // A field's draft goes to its photos before an action that leaves them.
            if LEAVES_PHOTOS.contains(&id) || ActionId::OPEN_RECENT.contains(&id) {
                self.send_drafts(ctx);
            }
            // A pan or a zoom an earlier action made goes first, so a turn or another photo
            // this one asks for carries it (`docs/gui.md`, The zoom's centre).
            self.flush_view();
            let state = self.state(ctx);
            // Close Window on the start window closes it, as its close button does; on a
            // dialog's own window with the focus, that window.
            let dialog_focused = self.dialogs.shown().is_some_and(|shown| shown.focused);
            if id == ActionId::CLOSE_WINDOW && self.start.shown && !dialog_focused {
                let enabled = actions::action(id).is_some_and(|a| a.enabled(&state));
                self.start.close |= enabled;
                continue;
            }
            // On the Mac's main window, what Close does.
            let id = if id == ActionId::CLOSE_WINDOW && !self.start.shown {
                close_window_runs(ctx.os(), &state)
            } else {
                id
            };
            let running = self.mirror.jobs.running();
            let edit = quit_edit(&self.mirror.saving);
            let mut leave = alerts::Leave::new(&mut self.quit, running, edit);
            // The folder Import's `$(FOLDER.OPEN)` expands to, should this open its sheet.
            self.shell.folder_open = self.mirror.folder.shown().map(Path::to_owned);
            let (shell, dialogs, keeper) = (&mut self.shell, &mut self.dialogs, &self.keeper);
            let command = run_action(
                shell,
                dialogs,
                keeper,
                &self.jobs_view,
                (&self.storage_shown, &self.hardware),
                id,
                &state,
                ctx,
                regions,
                &mut || leave.may(),
            );
            if leave.ask {
                // The alert is a sheet on the window, which the start window closed on the
                // Mac has hidden: shown again for it ([`App::reveal`]).
                if std::mem::take(&mut self.start.hidden) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                let (alerts, quit) = (&mut self.alerts, &mut self.quit);
                let dialogs = &mut self.dialogs;
                self.quit_again |= alerts::ask_quit(alerts, dialogs, quit, running, edit, ctx);
            }
            if std::mem::take(&mut self.shell.export_again) {
                self.export_again(ctx);
            }
            if let Some(content) = self.shell.task.take() {
                // Touch mode, once built, always opens it inside; the start window never
                // does.
                let chosen = self.shell.import_opens;
                let presentation = task::presentation(chosen, false, self.start.shown);
                self.open_task(content, presentation, ctx);
            }
            if let Some(next) = self.shell.step.take() {
                let session = &self.session;
                let send = &mut |command| session.send(command);
                selection::step(next, &mut self.mirror, send);
            }
            // On every selected photo, which way a toggle goes following the active photo
            // (decision 37).
            if let Some(rate) = self.shell.rate.take()
                && let Some(rating) = self.mirror.rateable()
            {
                let photos = selection::batched(&self.mirror);
                self.send_rating(rating::command(rate.change(rating), photos));
            }
            if std::mem::take(&mut self.shell.discard_history) {
                self.discard_history(ctx);
            }
            if std::mem::take(&mut self.shell.create_style) {
                self.style_dialog(ctx);
            }
            if std::mem::take(&mut self.shell.copy_edit) {
                self.copy_edit(ctx);
            }
            if std::mem::take(&mut self.shell.apply_edit) {
                self.apply_copied();
            }
            if let Some((tool, action)) = self.shell.tool_action.take() {
                self.tool_action(tool, action, ctx);
            }
            if let Some(tool) = self.shell.enable.take() {
                self.enable(tool, ctx);
            }
            if let Some(path) = self.shell.open_recent.take() {
                self.open_folder(path);
            }
            if std::mem::take(&mut self.shell.close) {
                self.close();
            }
            if std::mem::take(&mut self.shell.show_log) {
                let place = self.shell.log.window;
                let size = place.size.map(egui::Vec2::from);
                let window = log_window::Window::new(self.kept.clone(), size);
                self.dialogs.open_log(window, place.position, ctx);
            }
            // The Select menu's items, shown in the mirror as the Browser's gestures are.
            if let Some(Command::Selection(command)) = command {
                let session = &self.session;
                let send = &mut |command| session.send(command);
                let waiting = &mut self.opening_first;
                selection::edit(command, waiting, &mut self.mirror, send);
            } else if let Some(command) = command {
                // Everything goes back to its default, what is still pending included.
                if command == Command::Reset {
                    self.mirror.pending.clear();
                }
                self.send_edit(command);
            }
        }
    }

    /// Places the window's buttons in the Toolbar, `height` points tall, where it is the
    /// title bar, and returns the room they take at its start in egui's points: none in
    /// full screen, where the system hides them, nor where it draws the title bar itself.
    /// Every frame, since the system lays them out again as the window changes. Buttons
    /// that cannot be placed keep the Toolbar the title bar, with room for them where
    /// they are, so the window can still be moved. Where the app draws the caption
    /// buttons itself ([`CAPTION_BUTTONS`]), at the panel's end, none at its start, and
    /// no title bar where the system draws it ([`Shell::title_bar`]).
    fn window_buttons(
        &mut self,
        frame: &eframe::Frame,
        ctx: &egui::Context,
        height: f32,
    ) -> Option<f32> {
        let full_screen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if CAPTION_BUTTONS {
            return self.shell.title_bar(full_screen);
        }
        // The window system's points are egui's times the interface's scale.
        let zoom = ctx.zoom_factor();
        let mut failed = |why: &dyn std::fmt::Display| {
            if !self.buttons_failed {
                tracing::warn!(target: "gpu", "window buttons not placed: {why}");
                self.buttons_failed = true;
            }
        };
        let placed = apertrust_display::place_window_buttons(frame, height * zoom);
        match &placed {
            Ok(WindowButtons::Unplaced(_)) => failed(&"unexpected views"),
            Err(e) => failed(e),
            Ok(_) => {}
        }
        button_room(placed.ok(), zoom, full_screen, OWN_TITLE_BAR)
    }

    /// The tab bar and the tab's sections, as the mirror's photo has them, which peek
    /// while `peek` holds ([`edit_tab`]). What the sections ask for is sent or applied once
    /// they are drawn. Returns the action of the tab clicked.
    #[expect(
        clippy::too_many_lines,
        reason = "the tab bar and its sections, drawn then applied in egui's order; #889 moves it into shell/workspace.rs"
    )]
    fn tools_panel(&mut self, ui: &mut egui::Ui, peek: bool) -> Option<ActionId> {
        let state = self.state_in_window(ui.ctx());
        self.shell.find_escape(ui.ctx(), &state);
        let changing = self.shell.hidden_changing(self.mirror.edited());
        let tab_clicked = self.shell.tab_bar(ui, &state, &changing);
        ui.spacing_mut().item_spacing.y = 0.0;
        self.shell.announce(ui);
        let holds = |tool: &str| self.shell.shown_tab().is_some_and(|tab| tab.holds(tool));
        let (collections, exporting) = (holds(library::ID), holds(export::ID));
        let styling = holds(styles::tool::ID);
        let describing = holds(metadata::ID);
        let glancing = holds(info::ID);
        // The styles are read as the tool first shows, and again after one is created,
        // copied, renamed or deleted, or the language changes: the built-ins whatever the
        // user data folder, the person's only with one.
        if styling && self.shell.styles.listed.is_none() {
            let folder = self.shell.presets.styles();
            let (tools, words) = (self.mirror.tools(), translator(ui.ctx()));
            let read = styles::tool::read(folder.as_deref(), tools, &words);
            self.shell.styles.listed = Some(read);
        }
        if collections && !self.shell.collections_shown {
            self.shell.recents.check();
        }
        self.shell.collections_shown = collections;
        if exporting {
            // A photo opened since the last frame has no answer of the earlier one's to draw.
            let photo = match &self.mirror.photo {
                PhotoState::Open(photo) => Some(photo.path.as_path()),
                _ => None,
            };
            self.export.retire(&self.export_previews, photo);
        }
        // A tool's section a History line asked for, or the Export tool a menu or Ctrl+E
        // asked for, is scrolled to once its tab shows.
        let revealed = self.shell.revealing();
        let (state, settings) = (
            self.state_in_window(ui.ctx()),
            self.shell.drawn_settings(ui.ctx()),
        );
        // Export's header is the shell's, as every utility's (decision 93), with the photo
        // its ⋯ acts on, so a choice made for another photo is dropped.
        let declared = &export::definition().tool;
        let head = self.shell.head(ui.ctx(), declared, &state, false);
        let mut photos_shown = PhotosShown {
            styles: styling.then(|| tools::Head {
                photo: self.mirror.photo.open(),
                ..self.shell.styles_head(ui.ctx(), &state)
            }),
            metadata: describing.then(|| self.metadata_head(ui.ctx(), &state)),
            info: glancing.then(|| self.info_head(ui.ctx(), &state)),
            collections: (self.shell).layout_head(ui.ctx(), library::ID, &state),
            export: exporting.then(|| ExportShown {
                head: tools::Head {
                    photo: self.mirror.photo.open(),
                    ..head
                },
                shown: self.export_shown(),
                reveal: revealed && self.shell.reveal == Some(export::ID),
            }),
        };
        let recent = if collections {
            self.shell.recent_folders()
        } else {
            Vec::new()
        };
        let keys = self.shell.open_keys(ui.ctx());
        let card = (self.shell.card.as_ref()).map(|card| card.words(&translator(ui.ctx())));
        let mut library = library::Collections {
            folder: &self.mirror.folder.folder,
            root: self.mirror.folder.root(),
            counts: self.mirror.folder.counts(),
            recent: &recent,
            open: self.shell.collections_open(),
            tree: &self.shell.tree,
            inside: self.mirror.folder.inside(),
            keys: &keys,
            home: self.places.home.as_deref(),
            import: actions::action(ActionId::IMPORT).is_some_and(|a| a.enabled(&state)),
            card: card.as_deref(),
        };
        // Where Collections lives while Find Tool… lists it; Export's header says so as
        // every header the shell gives does.
        let mut photos = PhotosDrawn {
            found: self.shell.found(ui.ctx(), library::ID),
            ..PhotosDrawn::default()
        };
        let words = translator(ui.ctx());
        let titles = |id: &str| styles::tool::title(&words, id);
        let ((photo_open, view_only), takes) = styles::drawn_for(&self.mirror);
        // With several selected, a style is applied to all of them, the active photo open
        // for viewing only among them skipped and named (decision 109).
        let styled = selection::batched(&self.mirror).len();
        let mut styles_tool = styles::tool::StylesTool {
            listed: self.shell.styles.listed.as_deref().unwrap_or_default(),
            applied: styles::applied(&self.mirror),
            kept: &self.shell.styles,
            unavailable: styles::tool::unavailable_on(
                (photo_open, view_only),
                takes,
                styled,
                &words,
            ),
            titles: &titles,
            alerts: dialog_host::platform::shows_alerts(ui.ctx().os()),
            photos: styled.max(1),
            clearable: styles::tool::unavailable(photo_open, view_only, takes.0, &words).is_none(),
            custom: self.shell.presets.styles().is_some(),
        };
        let export = &mut self.export;
        let metadata_tool = &mut self.metadata;
        let mut others = |ui: &mut egui::Ui, id: &'static str, cx: &mut utility::Context<'_>| {
            let shown = &mut photos_shown;
            let tools = PhotosTools {
                collections: &mut library,
                styles: &mut styles_tool,
                metadata: &mut *metadata_tool,
                export,
            };
            photos_tool(ui, id, cx, tools, shown, &mut photos);
        };
        let (mirror, panels) = (&self.mirror, &self.panels);
        let tab = edit_tab(
            ui,
            &self.shell,
            mirror,
            &settings,
            &state,
            panels,
            peek,
            &mut others,
        );
        if revealed {
            self.shell.reveal = None;
        }
        for change in tab.scopes {
            self.shell.scopes_change(change);
        }
        // The tools', then Collections' page's, then Export's: its settings, routed back to
        // it, and Global options opened or closed.
        let export_changes = std::mem::take(&mut photos.export.changes);
        for change in tab
            .changes
            .into_iter()
            .chain(photos.changes)
            .chain(export_changes)
        {
            self.change(change, ui.ctx());
        }
        // The commands the utilities send: History's and the Metadata tool's, none of
        // Collections' and Export's yet.
        for command in tab.commands {
            let sent = command.clone();
            let number = self.send_edit(command);
            self.metadata.command_sent(&sent, number);
        }
        let export = photos.export;
        // An item of its presets (decision 106).
        if let Some(item) = export.preset.clone() {
            self.preset(export::ID, item, ui.ctx());
        }
        if export.toggle {
            self.shell.toggle_section(&export::definition().tool, false);
        }
        if export.toggle_summary {
            let open = self
                .shell
                .group_open_or(export::ID, export::SUMMARY, export::SUMMARY_OPEN);
            self.shell
                .set_group_open(export::ID, export::SUMMARY, !open);
        }
        self.carry_out(photos.actions, ui.ctx());
        if photos.styles_toggle {
            self.shell
                .toggle_section(&styles::tool::declared().tool, false);
        }
        if photos.metadata_toggle {
            self.shell
                .toggle_section(&metadata::definition().tool, false);
        }
        if photos.info_toggle {
            self.shell.toggle_section(&info::definition().tool, false);
        }
        if let Some(text) = photos.copied.take() {
            ui.ctx().copy_text(text);
        }
        // Clear Metadata Fields…: its alert first, with the count (decision 110).
        if photos.metadata_clear
            && let Some(count) = self.metadata.ask_clear(&self.mirror)
        {
            let request = alerts::clear_metadata_request(ui.ctx(), count);
            let purpose = alerts::Purpose::ClearMetadata;
            self.alerts
                .ask(&mut self.dialogs, purpose, &request, ui.ctx());
        }
        // Show in Metadata: the Metadata tool opened in its tab, as Add Tool ▸ shows a tool.
        if photos.show_metadata {
            self.shell.reveal(metadata::ID);
            ui.ctx().request_repaint();
        }
        if let Some(item) = photos.metadata_preset.take() {
            self.preset(metadata::ID, item, ui.ctx());
        }
        // ＋, a group opened or closed, or a preset applied, as the settings keep them.
        self.shell.metadata = self.metadata.view().clone();
        // Several photos' summary, asked as the selection changes while the tool is shown
        // and open, its rows showing "…" if it has not come in 150 ms.
        let open = self.shell.section_open(&metadata::definition().tool);
        if let Some(command) = self
            .metadata
            .ask(photos.metadata_drawn && open, &self.mirror)
        {
            let number = self.session.send(command);
            self.metadata.sent(number);
        }
        if let Some(wait) = self.metadata.until_dotted() {
            ui.ctx().request_repaint_after(wait);
        }
        self.styles_asked(photos.styles, ui.ctx());
        self.export(export.asked, ui.ctx());
        if export.show_jobs {
            self.run_actions([ActionId::SHOW_JOBS], ui.ctx(), &[]);
        }
        self.run_actions(photos.run, ui.ctx(), &[]);
        // The preview is the tool's feedback: asked while it is open and shown.
        let open = self.shell.section_open(&export::definition().tool);
        self.preview_export(photos.exported && open);
        let asked = self
            .shell
            .history_asked(tab.pressed, &tab.history, ui.ctx());
        let menu_state = self.state(ui.ctx());
        let history = self.mirror.history.as_ref();
        let photo = self.mirror.photo.asked();
        let step = (self.shell).step_menu(ui.ctx(), &tab.history, history, &menu_state, photo);
        if let Some(command) = step {
            self.send_edit(command);
        }
        self.shell.layout_asked(&state, ui.ctx());
        asked.or(tab_clicked)
    }

    /// The Metadata tool's header (decision 110): its own ⋯ items, Copy Information and Copy
    /// Coordinates, then the layout's, with the photo they act on, and its presets.
    fn metadata_head(&self, ctx: &egui::Context, state: &State) -> tools::Head {
        let own = self.metadata.options(&translator(ctx), &self.mirror);
        self.own_head(ctx, &metadata::definition().tool, own, state)
    }

    /// The Info tool's header: its own ⋯ items, Copy Information and Show in Metadata, then
    /// the layout's.
    fn info_head(&self, ctx: &egui::Context, state: &State) -> tools::Head {
        let own = info::options(&translator(ctx), &self.mirror);
        self.own_head(ctx, &info::definition().tool, own, state)
    }

    /// A utility's header as the shell gives it, its ⋯ starting with its own items `own`,
    /// then the layout's after a separator, with the photo they act on.
    fn own_head(
        &self,
        ctx: &egui::Context,
        definition: &ToolDefinition,
        mut own: Vec<apertrust_ui::popup::Entry>,
        state: &State,
    ) -> tools::Head {
        let head = self.shell.head(ctx, definition, state, false);
        if !head.options.is_empty() {
            own.push(apertrust_ui::popup::Entry::Separator);
        }
        own.extend(head.options);
        tools::Head {
            options: own,
            photo: self.mirror.photo.open(),
            ..head
        }
    }

    /// What the Export tool is told each frame: its groups as the shell keeps them, the
    /// photo it acts on, and how the user's exports stand.
    fn export_shown(&self) -> export::Shown {
        let photo = match &self.mirror.photo {
            PhotoState::Open(photo) => {
                let name = file_name(&photo.path);
                match &photo.view_only {
                    None => export::Photo::Ready { name },
                    Some(view_only) => {
                        let why = match view_only.reason {
                            Reason::Newer(_) => export::Why::Newer,
                            Reason::Unreadable(_) => export::Why::Unreadable {
                                file: format!("{name}.apxmp"),
                            },
                        };
                        export::Photo::ViewOnly { name, why }
                    }
                }
            }
            _ => export::Photo::None,
        };
        export::Shown {
            summary: self
                .shell
                .group_open_or(export::ID, export::SUMMARY, export::SUMMARY_OPEN),
            photo,
            others: export_others(&self.mirror),
            jobs: export::Jobs {
                failed: self.mirror.jobs.failed_export(),
            },
        }
    }

    /// What Collections and the empty states asked for: the dialogs are asked after the
    /// frame, a recent opened or a folder in the tree chosen through the session at once,
    /// Collections' header, its Folders' row and the tree's folders open or close them, the
    /// file manager is started, and a missing recent is taken out of the recents or
    /// located.
    fn carry_out(&mut self, actions: Vec<library::Action>, ctx: &egui::Context) {
        let mut repaint = false;
        for action in actions {
            // An ask comes each frame a folder waits for its listing, and needs no frame.
            repaint |= !matches!(action, library::Action::Ask(_));
            match action {
                library::Action::OpenFolder => self.shell.open_folder = true,
                library::Action::Import => self.run_actions([ActionId::IMPORT], ctx, &[]),
                library::Action::OpenFiles => self.shell.open = true,
                // A field's draft goes to its photos before another folder leaves them.
                library::Action::Open(path) => {
                    self.send_drafts(ctx);
                    self.open_folder(path);
                }
                library::Action::Choose(path) => {
                    self.send_drafts(ctx);
                    self.choose_folder(path);
                }
                library::Action::Toggle => self.shell.toggle_collections(false),
                library::Action::ToggleFolders => self.shell.toggle_collections(true),
                library::Action::ToggleTree(path) => {
                    let root = self.mirror.folder.root() == Some(path.as_path());
                    self.shell.toggle_tree(&path, root);
                }
                // Asked while the tree is drawn, sent once an open.
                library::Action::Ask(folder) => {
                    if self.mirror.folder.ask_inside(&folder) {
                        let command = LibraryCommand::Subfolders { folder };
                        self.session.send(Command::Library(command));
                    }
                }
                library::Action::Retry(folder) => self.mirror.folder.forget_inside(&folder),
                library::Action::Reveal(path) => reveal::reveal(&reveal::Reveal::Folder(path)),
                library::Action::ShowInFolder(path) => reveal::reveal(&reveal::Reveal::File(path)),
                library::Action::Remove(path) => self.shell.forget_recent(&path),
                library::Action::Locate(path) => self.shell.locate = Some(path),
                // Open Recent's Clear Menu, run as its item runs, on the list as it stands.
                library::Action::ClearRecents => {
                    self.shell.show_recents(ctx);
                    let state = self.state(ctx);
                    self.shell.run(ActionId::CLEAR_RECENT, &state, ctx, &[]);
                }
            }
        }
        if repaint {
            ctx.request_repaint();
        }
    }

    /// The Browser: the open folder's photos, in the browser bar's sort, the photo open the
    /// active cell and the selected ones marked; a click or Enter opens one, Ctrl and
    /// Shift-click select ([`selection::browse`]). Always there, empty with no folder
    /// (`docs/gui.md`, The Browser), and holding the photos open alone, just them, the
    /// active one's cell active. Each cell draws its thumbnail once it has come, and those
    /// in sight without one are asked for (`thumbnails.rs`), a photo alone's from its own
    /// file, nothing of its folder read. A cell's right-click, or its menu keys, opens its
    /// photo's menu, the photo made active first unless it is already
    /// ([`App::thumbnail_menu`]); a right-click on its empty space, or the menu keys with
    /// no cell focused, opens its own ([`browser_menu`]). Returns the action a choice in
    /// the browser bar's menus, its Labels, the cell's menu or the Browser's own runs.
    fn browser(&mut self, ui: &mut egui::Ui, lines: usize) -> Option<ActionId> {
        self.thumbnails.sync(ui.ctx(), &self.mirror.folder);
        let browser = self.shell.browser;
        self.mirror.folder.sort(browser.sort);
        // A thumbnail filling its square is cut at its longer side, so a 3:2 photo's
        // shorter side must cover the square.
        let side = browser.thumbnails.side() * if browser.square_thumbnails { 1.5 } else { 1.0 };
        let size = thumbnails::size_for(side, ui.pixels_per_point());
        let (picked, asked, bar, menu, space, rated) = {
            let mirror = &self.mirror;
            let textures = &self.thumbnails;
            let listing = match &mirror.folder.folder {
                folder::Folder::Open(listing) => Some(listing),
                _ => None,
            };
            let active = mirror.folder.active_shown();
            let empty = library::Empty::of(&mirror.folder.folder);
            let (says, hint) = (empty.browser_says(ui.ctx()), empty.browser_hint(ui.ctx()));
            let photos = mirror.folder.photos();
            let order = mirror.folder.order();
            let path = |i: usize| match (listing, &mirror.folder.folder) {
                (Some(listing), _) => Some(listing.path.join(&photos[order[i]].name)),
                (None, folder::Folder::Alone { paths, .. }) => paths.get(order[i]).cloned(),
                _ => None,
            };
            let thumb = |i: usize| Thumb {
                selected: path(i).is_some_and(|path| mirror.is_selected(&path)),
                ..cell_thumb(&mirror.folder, textures, order[i], size)
            };
            let mut panel = Browser::new(order.len(), active, thumb)
                .sort(browser.sort)
                .size(browser.thumbnails)
                .lines(lines)
                .position(browser.position)
                .labels(browser.labels)
                .square(browser.square_thumbnails)
                // Photos opened alone are no collection the session selects in.
                .several(listing.is_some());
            let (selected, total) = browser_count(mirror);
            panel = panel.count(selected, total);
            if let Some(says) = &says {
                panel = panel.empty(says);
            }
            if let Some(hint) = &hint {
                panel = panel.empty_hint(hint);
            }
            let output = panel.show(ui);
            // The photos' paths in the Browser's order, which a gesture's index counts. A
            // cell's menu opens its photo first unless it is the active one (decision 91).
            let menu = output.menu;
            let opens = (menu.as_ref()).and_then(|menu| made_active(menu.photo, active));
            // A cell's first line rates the selection where the cell is one of several
            // selected (decision 37), else that cell's photo alone, from its own rating, as a
            // batch of one where it is not the active photo, never opening it (decision 110).
            let several = mirror.selected_count() > 1;
            let rated = output.cell.map(|(i, action)| {
                let in_selection = several && path(i).is_some_and(|p| mirror.is_selected(&p));
                (i, path(i), action, photos[order[i]].rating, in_selection)
            });
            let picked = (output.action.is_some() || opens.is_some()).then(|| {
                let paths: Vec<PathBuf> = (0..order.len()).filter_map(path).collect();
                (output.action, opens, paths, listing.is_none())
            });
            let shown = order.get(output.shown).unwrap_or_default();
            let asked = (self.thumbnails_asked).command(&mirror.folder, shown, size);
            (picked, asked, output.bar, menu, output.space_menu, rated)
        };
        if let Some((i, Some(photo), action, own, in_selection)) = rated {
            let cell = rating::Cell {
                action,
                photo,
                own,
                active: self.mirror.folder.active_shown() == Some(i),
                in_selection,
            };
            let batched = selection::batched(&self.mirror);
            if let Some(command) = rating::cell_command(cell, self.mirror.rateable(), batched) {
                self.send_rating(command);
            }
        }
        if let Some(asked) = asked {
            self.session.send(Command::Library(asked));
        }
        if let Some((action, opens, order, alone)) = picked {
            let session = &self.session;
            let send = &mut |command| session.send(command);
            if let Some(action) = action {
                if action == BrowserAction::ClearSelection {
                    stay_closed(&mut self.reopening, &mut self.remembered);
                }
                let waiting = &mut self.opening_first;
                selection::browse(action, &order, alone, waiting, &mut self.mirror, send);
            }
            if let Some(i) = opens {
                selection::open_for_menu(i, &order, alone, &mut self.mirror, send);
            }
        }
        let id = ui.make_persistent_id("thumbnail menu");
        let chosen = self.thumbnail_menu(ui.ctx(), id, menu);
        let id = ui.make_persistent_id("browser menu");
        let state = self.state(ui.ctx());
        let own = browser_menu(ui.ctx(), id, space, &self.shell.keymap, &state);
        bar.map(|chosen| ActionId(chosen.id())).or(chosen).or(own)
    }

    /// A thumbnail's menu (decision 91), the popup `id`, asked for on a cell this frame by
    /// `asked`, its photo opened first by [`App::browser`] where it was not the active one:
    /// opened as the photo's menu is, Reset hidden while several photos are selected, drawn
    /// while open; returns the action of the item chosen in it.
    fn thumbnail_menu(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        asked: Option<CellMenu>,
    ) -> Option<ActionId> {
        let opened = asked.map(|menu| Opened {
            place: menus::Place::Open(apertrust_tools::Place::Thumbnail),
            target: menus::Target::Selection,
            anchor: egui::Rect::from_min_size(menu.at, egui::Vec2::ZERO),
            opener: Some(menu.cell),
        });
        // The menu acts on the selection, which the shell's state counts (`State::photos`).
        let selected = self.mirror.selected_count();
        let state = self.state(ctx);
        let asked = self.mirror.photo.asked();
        let chosen = context_popup(ctx, id, opened, &self.shell.keymap, &state, asked);
        chosen.and_then(|chosen| menus::chosen_on_thumbnail(chosen, selected))
    }

    /// The viewer bar, the photo and its caption. Returns the viewer bar's rectangle, a
    /// region for F6, and the action a choice in its right-click menu runs.
    /// `panel_resized`: the Tools panel's width or the Browser's rows changed this frame.
    #[expect(
        clippy::too_many_lines,
        reason = "the Viewer's bar, photo and caption in egui's order; to split into the bar, the photo and its overlays by #900"
    )]
    fn viewer(
        &mut self,
        ui: &mut egui::Ui,
        panel_resized: bool,
    ) -> (egui::Rect, Option<egui::Rect>, Option<ActionId>) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        // The photo's slot, everything under the viewer bar, first. The photo and its
        // caption are one block in it, inside the margin (`PhotoFrame`, `docs/gui.md`, The
        // photo frame).
        let top = ui.cursor().min;
        let rest = ui.available_rect_before_wrap();
        let slot = egui::Rect::from_min_max(
            egui::pos2(rest.min.x, rest.min.y + ViewerBar::height(ui.ctx())),
            rest.max,
        );
        let margins = self.shell.viewer;
        let margin = if self.shell.proof_margin {
            Margin::Proof(margins.proof_margin)
        } else {
            Margin::Points(margins.margin)
        };
        let block = PhotoFrame::new(slot, margin);
        // The engine renders the photo to fit the room the block leaves it, in physical
        // pixels, whatever the photo's shape.
        let ppp = ui.pixels_per_point();
        let room = block.bounds();
        let bounds = ((room.x * ppp).floor() as u32, (room.y * ppp).floor() as u32);
        // A drag of the Tools panel's edge resizes the photo as a window resize does, a
        // frame at a time, so it is held the same way.
        let window = ui.ctx().input(|i| i.viewport_rect().size());
        let resized = std::mem::replace(&mut self.window_size, window) != window || panel_resized;
        let now = Instant::now();
        let session = &self.session;
        let send = &mut |command| session.send(command);
        (self.view_sync).start(&mut self.shell, &self.mirror, bounds, resized, now, send);
        if let Some(wait) = self.view_sync.bounds.wait(now) {
            ui.ctx().request_repaint_after(wait);
        }

        let photo = match &self.mirror.photo {
            PhotoState::Open(photo) => Some(photo),
            _ => None,
        };
        let layer = tr(ui.ctx(), "layer-image");
        // Until the photo is live, nothing acts on it: no proof margin or zoom
        // (decision 77).
        let live = self.mirror.live();
        let open = photo.is_some() && live;
        // The photo and its room, which the zoom places it in; the live photo's, which the
        // zoom's steps and edges follow (`docs/gui.md`, The zoom).
        let room = photo
            .filter(|_| bounds.0 > 0 && bounds.1 > 0)
            .map(|_| zoom::Room {
                extent: self.mirror.values.extent,
                bounds,
            });
        self.shell.room = room.filter(|_| open);
        if let Some(room) = self.shell.room {
            self.extent_before = Some(room.extent);
        }
        // Rendering…, quietly, only once the photo is still not live a second after it was
        // asked for, or its view still on its way a second after it was sent, from a
        // repaint asked for then.
        if let Some(from) = self.mirror.rendering_from()
            && from > now
        {
            ui.ctx().request_repaint_after(from - now);
        }
        let told = (self.mirror.view.as_ref()).map(|told| (told.through, told.placement));
        let shown = self.shell.room.as_ref();
        let (view_slow, view_wait) = view_rendering(&mut self.view_sync.pending, told, shown, now);
        if let Some(wait) = view_wait {
            ui.ctx().request_repaint_after(wait);
        }
        let rendering = (self.mirror.rendering(now) || (open && view_slow))
            .then(|| tr(ui.ctx(), "photo-rendering"));
        // The zoom menu's entries with the keys of the actions that do the same.
        let words = translator(ui.ctx());
        let keys: Vec<(ViewerBarAction, String)> = ZOOM_MENU
            .iter()
            .filter_map(|(entry, id)| {
                Some((*entry, self.shell.keymap.tip(*id, ui.ctx().os(), &words)?))
            })
            .collect();
        // While a picker is on, which it is and how to use it; what the live region said
        // goes with the picker it was about.
        self.said.follow(self.mirror.pickers.active());
        let mac = ui.ctx().os() == OperatingSystem::Mac;
        let picker_words = (self.mirror.pickers.active())
            .zip(self.mirror.pickers.area())
            .filter(|_| open)
            .and_then(|(picker, area)| {
                pickers::bar_words(
                    &words,
                    self.mirror.tools(),
                    &self.shell.tool_settings,
                    self.mirror.photo.asked(),
                    picker,
                    area,
                    mac,
                )
            });
        // Every scale of the menu, the steps in order of scale for this photo and room.
        let steps = [zoom::ZoomStep::In, zoom::ZoomStep::Out]
            .map(|step| self.shell.zoom_to_step(step).is_some());
        let mut bar = ViewerBar::new(&layer, self.shell.zoom.label_in(self.shell.room.as_ref()))
            .toggles(
                Toggle::new(false, false),
                Toggle::new(self.shell.proof_margin, open),
                Toggle::new(false, false),
            )
            .zoom_enabled(open)
            .steps(steps[0], steps[1])
            .status(rendering.as_deref());
        if let Some((name, how)) = &picker_words {
            bar = bar.picker(name, how);
        }
        for (entry, keys) in &keys {
            bar = bar.shortcut(*entry, keys);
        }
        match bar.show(ui) {
            // The area was laid out before the bar, so the margin shows from the next frame,
            // and so does a zoom.
            Some(ViewerBarAction::ProofMargin) => {
                self.shell.proof_margin = !self.shell.proof_margin;
                ui.ctx().request_repaint();
            }
            // A menu's entry zooms about the view's centre.
            Some(chosen) if zoom::chosen(chosen).is_some() => {
                self.shell.choose_zoom(ui.ctx(), chosen);
                ui.ctx().request_repaint();
            }
            Some(_) | None => {}
        }
        let viewer_bar =
            egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top()));

        // Until its first frame, the photo's picture where one is in hand, else its name.
        let picture = self
            .mirror
            .picture()
            .filter(|_| self.mirror.frame.is_none());
        if self.mirror.picture().is_none() {
            self.picture = None;
        }
        let opening = |path: &Path| {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("name", file_name(path));
            translator(ui.ctx()).text_with("photo-opening", Some(&args))
        };
        // A photo not yet live shows its picture at the zoom it opens at, Fit or the one
        // carried from the photo before, placed as its live frame will be (decision 77).
        let zoomed = self.shell.zoom;
        let shown = picture.map(|(p, _)| p);
        let shown_room = photo_room(room, shown, self.extent_before, &zoomed, bounds);
        let extent = shown_room.map(|room| room.extent);
        let placed = place_photo(&block, bounds, ppp, &zoomed, extent, shown);
        // A picture the area shows none of, letterboxed off it at a zoom carried, as a square
        // crop's 3:2 picture at the crop's top edge: the photo's name instead.
        let picture = picture.filter(|(shown, _)| {
            placed.as_ref().is_none_or(|placed| {
                let placement = shown_room.map(|room| room.place(&zoomed));
                picture_shows(placed, placement.as_ref(), shown, ppp)
            })
        });
        let message = match &self.mirror.photo {
            // The folder's own words, under the photo's: the empty state below.
            PhotoState::None => None,
            PhotoState::Opening { path, .. } => picture.is_none().then(|| opening(path)),
            PhotoState::Failed { message, .. } => Some(message.clone()),
            PhotoState::Open(photo) => (!live && picture.is_none()).then(|| opening(&photo.path)),
        };
        // Zoomed past Fit, the photo is a focus stop, the next after the viewer bar's last
        // control; its ring is drawn over the photo below.
        let viewed = room.map(|room| room.place(&zoomed));
        let stop_area = (placed.as_ref())
            .filter(|_| open && viewed.as_ref().is_some_and(zoom::overflows))
            .map(|placed| placed.photo);
        let (name, value) = match (photo, &viewed) {
            (Some(photo), Some(viewed)) => {
                let words = translator(ui.ctx());
                let scale = components::zoom_label(ui.ctx(), zoomed.label_in(room.as_ref()));
                photo_view_words(&words, &file_name(&photo.path), &scale, viewed)
            }
            _ => Default::default(),
        };
        let stop = photo_stop(ui, stop_area, &name, &value);
        // A scroll or a drag moves a zoomed photo, drawn at once where it moves to; a picker
        // on takes the drag, never the scroll, and so does a picker cursor, but while A is
        // held (`docs/gui.md`, Panning; `docs/cursors.md`, On the photo).
        if let (Some(room), Some(placed)) = (&room, &placed)
            && open
        {
            let picker = self.mirror.pickers.active().is_some();
            let drags = matches!(self.shell.cursors.press(picker), cursors::Press::Pan);
            self.shell.zoom = pan_photo(ui, placed.photo, self.shell.zoom, room, drags);
        }
        // A right-click round the photo chooses the background behind it; the photo itself
        // keeps its right-click for a menu of its own, and what is drawn over the slot later
        // keeps its own clicks. Over the photo's drag, which senses no click, so the slot
        // still takes the clicks there.
        let id = ui.scope_id().with("background");
        let background = ui.interact(slot, id, egui::Sense::click());
        // Ctrl+scroll, a pinch and middle-click zoom about the pointer, and the keys zoom
        // there while it is over the photo (`docs/gui.md`, Zooming). A zoom shows on the
        // frame of its input, in the photo area it gives.
        self.shell.pointed = None;
        let mut placed = placed;
        // Nothing under the customise mode's scrim or a task inside the main window, a touch
        // screen's pinch included, which their hit tests never see.
        if let (Some(room), Some(area)) = (&room, placed.as_ref().map(|p| p.photo))
            && open
            && self.shell.customising.is_none()
            && self.shell.inside.is_none()
        {
            let before = self.shell.zoom;
            let gesture = &mut self.shell.gesture;
            let now = Instant::now();
            self.shell.zoom = zoom_photo(ui, slot, area, before, room, gesture, now);
            if self.shell.zoom != before {
                let extent = Some(room.extent);
                placed = place_photo(&block, bounds, ppp, &self.shell.zoom, extent, None);
                self.shell.say_zoom(ui.ctx());
            }
            let area = placed.as_ref().map_or(area, |p| p.photo);
            self.shell.pointed = ui.rect_contains_pointer(area).then_some(area);
        }
        let zoomed = self.shell.zoom;
        let placement = shown_room.map(|room| room.place(&zoomed));
        // A failed save says so until a write succeeds; a failed render until the next
        // frame. The edit of a photo left, which could not be written, is said over
        // whatever follows, until another photo is asked for.
        let failure = self
            .mirror
            .failure
            .as_ref()
            .or(self.mirror.saving.failure.as_ref());
        // A failed render keeps the last frame, if any, and says what failed over it.
        let mut picking = None;
        if message.is_none()
            && let (Some(frame), Some(placed), Some(placement)) =
                (&self.mirror.frame, &placed, &placement)
        {
            let whole = whole_photo(placed.photo, placement, ppp);
            self.photo_at(ui, slot, placed.photo, whole, frame, placement);
            // The first picture fading out over the first live frame, until it ends, where
            // it was drawn: over the whole photo where the zoom overflows the area.
            let open = self.mirror.photo.open().unwrap_or_default();
            let zoomed = zoom::overflows(placement).then_some(whole);
            fade::Fade::paint(&mut self.fade, &ui.painter_at(slot), placed, zoomed, open);
            // The active picker over the live photo, once the rest is drawn.
            if live {
                // The frame's own pixels, which may be another scale's than the view's,
                // and the whole photo's size at Fit, which a click's area keeps on screen.
                let fit = shown_room.map(|room| room.place(&zoom::Zoomed::FIT));
                let fitted = fit.map_or(whole.size(), |fit| {
                    whole_photo(placed.photo, &fit, ppp).size()
                });
                let pixels = viewport::frame_image(&frame.place);
                picking = Some((placed.photo, whole, pixels, fitted));
            }
        } else if message.is_none()
            && failure.is_none()
            && let (Some((shown, generation)), Some(placed)) = (picture, &placed)
        {
            let painter = ui.painter_at(slot);
            let whole = zoomed_whole(placed, placement.as_ref(), ppp);
            paint_picture(
                &painter,
                placed,
                whole,
                shown,
                generation,
                &mut self.picture,
            );
        }
        // Where the view is: the photo stop's ring after a key, and the position marks in
        // the margin while the view zooms or moves and a second after.
        if let Some(stop) = stop.filter(egui::Response::has_focus) {
            let t = theme(ui.ctx());
            let ring = stop.rect.shrink(t.shape.focus_width / 2.0);
            components::focus_ring_centred(&ui.painter_at(slot), ring, &t);
        }
        if let (Some(placed), Some(placement)) = (&placed, &placement)
            && open
        {
            let overflows = zoom::overflows(placement);
            // The system's reduce-motion preference, read only while the marks can show.
            let still = overflows && apertrust_display::reduce_motion();
            let zoom = self.shell.zoom;
            let opacity = marks_opacity(ui.ctx(), &mut self.shell.marks, zoom, overflows, still);
            let [across, down] = zoom::spans(placement);
            // No language is right to left yet (`crates/ui/locales/README.md`).
            ViewMarks::new(placed.photo, block.margin())
                .caption(components::CAPTION_GAP + components::CAPTION_HEIGHT)
                .across(across)
                .down(down)
                .opacity(opacity)
                .paint(&ui.painter_at(slot), &theme(ui.ctx()), false);
        }
        let left = self.mirror.saving.left.as_ref().map(|(edit, why)| {
            let mut args = apertrust_ui::i18n::Args::new();
            // The edit's file is the photo's name with `.apxmp` after it.
            args.set("name", file_name(&edit.with_extension("")));
            args.set("error", why.clone());
            translator(ui.ctx()).text_with("edit-not-saved", Some(&args))
        });
        // A status message, for its time.
        let time = ui.input(|i| i.time);
        self.status = self.status.take().filter(|(_, at)| time - at < STATUS_FOR);
        if let Some((_, at)) = &self.status {
            ui.ctx()
                .request_repaint_after_secs((at + STATUS_FOR - time) as f32);
        }
        // A batch's notice, with its Undo, for its time (decision 109); none drawn under a
        // task inside the main window, its Undo out of reach there.
        self.batch_notice = (self.batch_notice.take()).filter(|(.., at)| time - at < STATUS_FOR);
        if let Some((said, undo, at)) = self.batch_notice.clone()
            && self.shell.inside.is_none()
        {
            ui.ctx()
                .request_repaint_after_secs((at + STATUS_FOR - time) as f32);
            let words = translator(ui.ctx());
            let shown = (said.as_str(), undo.is_some());
            if styles::tool::show_batch_notice(ui, slot, shown, &words)
                && let Some(batch) = undo
            {
                self.session.send(Command::UndoBatch { batch });
                self.batch_notice = None;
            }
        }
        let said: Vec<&str> = [
            left.as_deref(),
            self.mirror.notice.as_deref(),
            message.as_ref().or(failure).map(String::as_str),
            self.status.as_ref().map(|(said, _)| said.as_str()),
        ]
        .into_iter()
        .flatten()
        .collect();
        central_words(ui, slot, &said);
        ui.allocate_rect(slot, egui::Sense::hover());

        // With no photo open the folder says what to do: where to start, what is being
        // read, why it could not be, or to choose a photo.
        let mut asked = Vec::new();
        if matches!(self.mirror.photo, PhotoState::None) {
            let keys = self.shell.open_keys(ui.ctx());
            let what = library::Empty::of(&self.mirror.folder.folder);
            asked = library::empty_state(ui, slot, what, &keys);
        }

        // An opening photo's picture is the whole photo, at the zoom it opens at.
        let photo_rect = placed.as_ref().map(|placed| {
            let whole = (placement.as_ref()).map_or(placed.photo, |placement| {
                whole_photo(placed.photo, placement, ppp)
            });
            (placed.photo, whole)
        });
        if let (Some(photo), Some(placed)) = (photo, placed) {
            let words = translator(ui.ctx());
            // The shooting data the session read from the raw as it decoded it.
            let values = exposure::Exposure::of(photo).parts(&words);
            // What the tooltip and screen readers say besides the caption's line.
            let mut details = format!(
                "{} · {} × {}",
                photo.camera,
                words.format_number(f64::from(self.mirror.values.extent[0]), 0, false),
                words.format_number(f64::from(self.mirror.values.extent[1]), 0, false),
            );
            if let Some(view_only) = &photo.view_only {
                details.push('\n');
                details.push_str(&view_only_notice(&words, view_only));
            }
            // The active photo's, with a single photo shown: no ring, its name SemiBold; its
            // centre the photo's rating, which a photo open for viewing only shows unset.
            let rating = self.mirror.rateable();
            // With several selected, on all of them (decision 37).
            let batched = selection::batched(&self.mirror);
            let notes = &self.shell.rating_notes;
            let tips = rating::tips(
                &self.shell.keymap,
                ui.ctx().os(),
                &words,
                batched.len(),
                notes,
            );
            let shown = PhotoCaption::new(&file_name(&photo.path))
                .view_only(photo.view_only.is_some())
                .exposure(&values)
                .details(&details)
                .rating(rating.map(rating::cell))
                .tips(&tips)
                .show(ui, placed.caption);
            if let (Some(action), Some(rating)) = (shown.action, rating) {
                let change = rating::Rate::of_cell(action, rating).change(rating);
                self.send_rating(rating::command(change, batched));
            }
        }
        // The picker on takes the photo, whichever door turned it on; Select's and Pan's
        // drags are the pan's ([`pan_photo`]).
        if self.mirror.pickers.active().is_some()
            && let Some((area, photo, pixels, fitted)) = picking
        {
            self.picker_on_photo(ui, area, photo, pixels, fitted);
        }
        if open {
            zoom_live_region(ui, slot.left_top(), &self.shell.zoom_said);
        }
        // The view as the zoom is now, once the person's moves are in, while the photo is
        // live.
        let session = &self.session;
        let send = &mut |command| session.send(command);
        let extent = room.map(|room| room.extent);
        let view = self.shell.zoom.view();
        self.view_sync.end(view, extent, open, now, send);
        self.carry_out(asked, ui.ctx());
        (
            viewer_bar,
            stop_area,
            self.background_menu(ui.ctx(), &background, photo_rect),
        )
    }

    /// The active colour picker over the photo area `area`, the whole photo's rectangle on
    /// the screen `photo`, `pixels` of the frame's scale, `fitted` its size in points at Fit
    /// (`docs/pickers.md`, On the photo):
    /// its marks, what the pointer and the keys send, the view moved by a drag past the
    /// area's edge, and the live region reading a pick out once it has rested.
    fn picker_on_photo(
        &mut self,
        ui: &mut egui::Ui,
        area: egui::Rect,
        photo: egui::Rect,
        pixels: [u32; 2],
        fitted: egui::Vec2,
    ) {
        let mirror = &self.mirror.pickers;
        let (Some(picker), Some(region)) = (mirror.active(), mirror.region()) else {
            return;
        };
        let words = translator(ui.ctx());
        let declared = match picker {
            PickerRef::Tool { tool, picker } => (self.mirror.tools().iter())
                .find(|m| m.definition().tool.id == tool)
                .map(|m| (m.definition(), picker)),
            PickerRef::ColourPicker => None,
        };
        let name = (declared.map(|(definition, picker)| pickers::name(&words, definition, picker)))
            .unwrap_or_default();
        // The Colour picker's label comes with its tool.
        let label = (declared
            .map(|(definition, picker)| pickers::label(&words, definition, picker)))
        .unwrap_or_default();
        let badge = declared.map_or(apertrust_ui::Icon::Pick, |(definition, picker)| {
            pickers::badge(definition, picker)
        });
        // The Colour picker's takes both kinds.
        let kind = (declared.and_then(|(definition, picker)| definition.picker(picker)))
            .map_or(PickerKind::PointArea, |declared| declared.kind);
        let on = pickers::OnPhoto {
            picker,
            kind,
            area,
            photo,
            fitted,
            pixels,
            region,
            switched: mirror.switched(region),
            colour: pickers::sampled(mirror.reading()),
            name: &name,
            label: &label,
            badge,
            // A held pans over the picker, which has the photo again on release.
            panning: matches!(self.shell.cursors.press(true), cursors::Press::Pan),
        };
        let picked = pickers::on_photo(ui, &on);
        for command in picked.commands {
            self.send_picker(command, ui.ctx());
        }
        // Past the area's edge, the view follows the pointer each frame, as darktable's.
        // It stops at the photo's edge, and so do the frames it asks for.
        if let (Some(overshoot), Some(room)) = (picked.pan, self.shell.room) {
            let moved = -overshoot * ui.pixels_per_point();
            let panned = self.shell.zoom.panned(moved, &room);
            if panned != self.shell.zoom {
                self.shell.zoom = panned;
                ui.ctx().request_repaint();
            }
        }
        // A key that moved the focused mark out of the part shown moves the view just
        // enough to show it again, as a focused control is scrolled into view.
        if let (Some(mark), Some(room)) = (picked.reveal, self.shell.room) {
            let revealed = self.shell.zoom.revealing(mark, &room);
            if revealed != self.shell.zoom {
                self.shell.zoom = revealed;
                ui.ctx().request_repaint();
            }
        }
        let wait = self.said.update(
            Instant::now(),
            self.mirror.pickers.reading(),
            &self.mirror.values,
            self.mirror.tools(),
            &words,
        );
        if let Some(wait) = wait {
            ui.ctx().request_repaint_after(wait);
        }
        pickers::live_region(ui, area.left_bottom(), self.said.text());
    }

    /// The Viewer's right-click menus, hung from the pointer where `slot` was
    /// right-clicked ([`central_menu`]): the photo's on `photo`, the photo's rectangle while
    /// one is shown, unless a picker is on, and the surround's, View › Background's items,
    /// round it (`docs/gui.md`, The background, Context menus). Returns the action of the
    /// item chosen.
    fn background_menu(
        &self,
        ctx: &egui::Context,
        slot: &egui::Response,
        photo: Option<(egui::Rect, egui::Rect)>,
    ) -> Option<ActionId> {
        let picking = self.mirror.pickers.active().is_some();
        let state = self.state(ctx);
        let asked = self.mirror.photo.asked();
        central_menu(ctx, slot, photo, picking, &self.shell.keymap, &state, asked)
    }

    /// The window's frame times under `-d perf`, a line a second while a gesture or a
    /// render is under way ([`frame_times`]; decision 112): the frame's start, its interval
    /// since the frame before counted where that one ended under way
    /// ([`App::time_frame_end`]). Nothing is done with `perf` off.
    fn time_frame(&mut self, frame: &eframe::Frame) {
        if !tracing::enabled!(target: "perf", tracing::Level::DEBUG) {
            return;
        }
        let cpu_ms = (frame.info().cpu_usage).map(|seconds| f64::from(seconds) * 1e3);
        if let Some(line) = self.frame_times.start(Instant::now(), cpu_ms) {
            tracing::debug!(target: "perf", "{line}");
        }
    }

    /// The frame's end for [`App::time_frame`], once its actions have run, so the frame that
    /// sends an edit counts the interval to the next: under way while egui drags something,
    /// a slider, the photo or a panel's edge, or while an edit sent is pending, its report
    /// not yet arrived, since its frame comes with it.
    fn time_frame_end(&mut self, ctx: &egui::Context) {
        if !tracing::enabled!(target: "perf", tracing::Level::DEBUG) {
            return;
        }
        let under_way = ctx.dragged_id().is_some() || !self.mirror.pending.is_empty();
        if let Some(line) = self.frame_times.end(under_way) {
            tracing::debug!(target: "perf", "{line}");
        }
    }

    /// Whether the main window is the start window this frame ([`shows_start`]): it becomes
    /// it as nothing is open, the first recent chosen and the recents checked again, and the
    /// main window again as something opens, shown if it was hidden. The window takes the
    /// start window's size and place, centred where the main window was, once it is neither
    /// full screen nor maximised, and again as the interface's scale changes; and the main
    /// window's back, whose size it does not keep until it has it.
    fn follow_start(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let wanted = self.shows_start(ctx);
        let window = frame.winit_window();
        if wanted != self.start.shown {
            self.start.shown = wanted;
            self.window_min = WindowMin::default();
            if wanted {
                self.start.list = start::List::shown();
                self.start.reshape = true;
                self.shell.recents.check();
            } else {
                self.reveal(ctx);
                if let Some(window) = window {
                    let placement = placed_on_monitor(window, self.shell.window);
                    reshape(ctx, window, &placement, false);
                }
                self.start.settling = Some(start::SIZE * self.start.zoom);
            }
        }
        let zoom = ctx.zoom_factor();
        let viewport = ctx.input(|i| i.viewport().clone());
        let full_screen = viewport.fullscreen.unwrap_or(false);
        let maximised = MAXIMISES && viewport.maximized.unwrap_or(false);
        let changed = self.start.zoom != zoom;
        match start_shape(wanted, self.start.reshape, changed, full_screen, maximised) {
            StartShape::Keep => {}
            StartShape::LeaveFullScreen => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                ctx.request_repaint();
            }
            StartShape::Unmaximise => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                ctx.request_repaint();
            }
            StartShape::Resize { centred } => {
                let placement = start_placement(&self.shell.window, zoom);
                let placement = settings::Window {
                    position: placement.position.filter(|_| centred),
                    ..placement
                };
                if let Some(window) = window {
                    reshape(ctx, window, &placement, true);
                }
                self.start.reshape = false;
                self.start.zoom = zoom;
            }
        }
    }

    /// Keeps the main window at least as wide as what the Toolbar just drawn never folds
    /// ([`window_min`]), set again only as that changes: with the list, the interface size
    /// or the language. A window left narrower is widened to it ([`WindowMin::check`]), as
    /// X11 and Wayland do not do themselves: at once, or, before it shows, while it still has
    /// the start window's size or while it is maximised or full screen, once it no longer
    /// does or is.
    fn follow_window_min(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use egui_winit::winit::dpi::LogicalSize;
        let zoom = ctx.zoom_factor();
        let least = window_min(Toolbar::least_width(ctx), zoom);
        let Some(window) = frame.winit_window() else {
            return;
        };
        if self.window_min.set(least) {
            let [width, height] = least.map(f64::from);
            window.set_min_inner_size(Some(LogicalSize::new(width, height)));
        }
        let (inner, whole) = ctx.input(|i| {
            let viewport = i.viewport();
            let whole = viewport.maximized == Some(true) || viewport.fullscreen == Some(true);
            (i.viewport_rect().size() * zoom, whole)
        });
        // Not before it shows, after eframe's first frame, since the configure Mutter sends
        // as it maps the window gives it that frame's size back; nor while it still has the
        // start window's size, until `reshape`'s comes; nor while it is to be maximised.
        let settling = ctx.cumulative_frame_nr() < 1 || self.start.settling.is_some();
        let whole = whole || self.shell.maximise;
        if let Some(size) = self.window_min.check(inner.into(), settling, whole) {
            let points = egui::Vec2::from(size) / zoom;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(points));
        }
    }

    /// Whether the main window is to be the start window now ([`shows_start`]).
    fn shows_start(&self, ctx: &egui::Context) -> bool {
        let looking = self.opened.looking() || self.drops.looking() || self.join.pending();
        let modal = self.state(ctx).modal;
        shows_start(opened(&self.mirror), looking, modal, self.start.shown)
    }

    /// Takes what second starts handed over (decision 89): once the window has drawn a
    /// frame, each brings it forward with its token, through `window` where winit's own
    /// request cannot, a refused one's alert raised in it, in turn, each once the one
    /// before has gone; before, their paths join the command line's, the alerts wait and
    /// the latest token is kept, to bring the window forward as it shows. Opens the paths [`instance::Join`] has joined once they are due.
    fn take_hand_offs(
        &mut self,
        ctx: &egui::Context,
        window: Option<&egui_winit::winit::window::Window>,
    ) {
        if !self.join.shown() && ctx.cumulative_frame_nr() > 0 {
            self.join.show();
        }
        let shown = self.join.shown();
        let arrivals = self.hand_offs.as_ref().map(instance::Inbox::take);
        for arrival in arrivals.unwrap_or_default() {
            match arrival {
                instance::Arrival::Open { paths, at, token } => {
                    self.join.arrive(paths, at);
                    if shown {
                        self.come_forward(ctx, window, &token);
                    } else {
                        keep_forward(&mut self.forward, token);
                    }
                }
                instance::Arrival::Refused { flags, token } => {
                    self.refusals.push_back((flags, token));
                }
            }
        }
        if shown && let Some(token) = self.forward.take() {
            self.come_forward(ctx, window, &token);
        }
        if shown {
            let mut waiting = std::mem::take(&mut self.refusals);
            raise_in_turn(&mut waiting, |(flags, token)| {
                if self.alerts.pending().is_some() {
                    return dialog_host::Ask::Busy;
                }
                self.come_forward(ctx, window, token);
                let request = alerts::running_request(ctx, &instance::flags_line(flags));
                let purpose = alerts::Purpose::Running;
                self.alerts.ask(&mut self.dialogs, purpose, &request, ctx)
            });
            self.refusals = waiting;
        }
        let now = Instant::now();
        // One open at a time: a look started over another under way replaces it.
        if !self.opened.looking()
            && let Some(paths) = self.join.take(now)
        {
            self.opened.look_given(paths, ctx);
        }
        match self.join.wait(now) {
            // The look under way asks for the frame that takes the next once it is done.
            Some(_) if self.opened.looking() => {}
            Some(wait) => ctx.request_repaint_after(wait),
            // The first frame drawn, for the paths and alerts waiting on it; once shown, an
            // alert waits for the answer to the one up, which brings a frame of its own.
            None if !shown && (self.join.pending() || !self.refusals.is_empty()) => {
                ctx.request_repaint();
            }
            None => {}
        }
    }

    /// Brings the window forward for a second start: shown and unminimised, then focused,
    /// which on the Mac activates the app and on Windows uses the right the second start
    /// handed over; on Wayland through `token`, the second start's activation token, which
    /// winit cannot use for a window it has made. X11's comes with the hand-off too, winit's
    /// own request going without it.
    fn come_forward(
        &mut self,
        ctx: &egui::Context,
        window: Option<&egui_winit::winit::window::Window>,
        token: &instance::Token,
    ) {
        self.reveal(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        #[cfg(target_os = "linux")]
        if let (Some(window), Some(token)) = (window, token.wayland.as_deref())
            && let Err(e) = apertrust_display::instance::activate_with_token(window, token)
        {
            tracing::warn!(target: "control", "the window not activated with the second start's token: {e}");
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (window, token);
    }

    /// Shows the main window again where the start window was closed on the Mac, with the
    /// focus.
    fn reveal(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.start.hidden) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// The start window's close, asked by its close button, Escape or Close Window: on the
    /// Mac the window is hidden and the app runs on, its menu bar there; elsewhere the app
    /// leaves, as Quit does.
    fn close_start(&mut self, ctx: &egui::Context) {
        if !std::mem::take(&mut self.start.close) || !self.start.shown {
            return;
        }
        match start_closes(ctx.os()) {
            StartCloses::Hide => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.start.hidden = true;
            }
            StartCloses::Quit => self.run_actions([ActionId::QUIT], ctx, &[]),
        }
    }

    /// One frame of the main window as the start window (`start.rs`): its window buttons in
    /// its strip on the Mac, the app's keys, the recents and the buttons, what they ask run
    /// as Collections' would, and the rest of the frame as the main window's.
    fn start_frame(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let room = self.window_buttons(frame, &ctx, start::STRIP);
        let state = self.state(&ctx);
        let keys = actions::read(&ctx, &self.shell.keymap, &state);
        let mut run = keys.pressed;
        let recents = self.shell.recent_folders();
        let shown = start::Shown {
            home: self.places.home.as_deref(),
            // Where the app draws the window's frame, but in full screen.
            close: self.shell.caption(room, false).is_some(),
            keys: !state.modal,
            version: apertrust_base::program!().version,
        };
        let asked = start::show(ui, &recents, &mut self.start.list, shown);
        // A picker turning off as the photo closes, said here too (decision 104).
        cursors::turned_region(ui, ui.max_rect().left_top(), self.shell.cursors.turned());
        let mut gesture = None;
        let mut library = Vec::new();
        for asked in asked {
            match asked {
                start::Asked::Close => {
                    self.start.close = true;
                    ctx.request_repaint();
                }
                // The system's title bar moves the window and opens its menu where it has one.
                start::Asked::Move | start::Asked::Menu if self.shell.system_frame() => {}
                start::Asked::Move => gesture = Some(TitleBar::Move),
                start::Asked::Menu => gesture = Some(TitleBar::Menu),
                asked => library.extend(asked.library()),
            }
        }
        self.carry_out(library, &ctx);
        self.shell.about.show(&ctx);
        run.extend(self.shell.popups(&ctx));
        self.run_actions(run, &ctx, &[]);
        self.finish_frame(&ctx, frame, ui.max_rect(), gesture);
    }

    /// The end of each frame, the main window's or the start window's: the menu button's
    /// menu, the Import window's Folder lookup, the open dialog and what it chose, drops and
    /// what the system opened, over `target`, the title bar's `gesture`, the bands that
    /// resize the window, the menus, the Mac's popup menus and the settings kept. Where what
    /// ran changed whether the start window shows, the frame is drawn again before it is
    /// shown.
    fn finish_frame(
        &mut self,
        ctx: &egui::Context,
        frame: &mut eframe::Frame,
        target: egui::Rect,
        gesture: Option<TitleBar>,
    ) {
        // What a start that did not finish says, over the window's top (decision 82).
        self.show_notice(ctx);
        let state = self.state(ctx);
        self.shell.open_menu(ctx, &state);
        // Open…'s, Open Folder…'s and the Export tool's folder button's dialog, over the
        // window; what is chosen opens a later frame, or becomes the export's path.
        let open = if std::mem::take(&mut self.shell.open) {
            Some(dialogs::Pick::Files)
        } else if std::mem::take(&mut self.shell.open_folder) {
            Some(dialogs::Pick::Folder)
        } else {
            None
        };
        // The folder button's look is kept until its dialog can ask: no modal dialog or alert
        // up (`state.modal`), as drops and Open With wait, and Open… and Open Folder… first.
        let destination = (open.is_none() && !state.modal)
            .then(|| self.export_folder.looked())
            .flatten();
        // The Import window's Folder button, asked under the main window or the start
        // window: its chooser opens a later frame, once the disk has said what of Folder is
        // there.
        if let Some(start) = self.shell.import_folder.take() {
            self.import_folder
                .start(start, self.places.home.clone(), ctx);
            self.import_asker = Some(std::rc::Rc::clone(&self.task_open));
        }
        // The Import tool's, over its window, at Folder where it is there; none where the
        // window that asked has gone meanwhile.
        if !asker_open(self.import_asker.as_ref()) {
            self.import_folder = export::folder::Looking::default();
            self.import_asker = None;
        }
        let import_folder = (open.is_none() && destination.is_none())
            .then(|| self.import_folder.looked())
            .flatten();
        let asked = open
            .or_else(|| {
                (destination.as_ref()).map(|look| dialogs::Pick::Destination(look.file.clone()))
            })
            .or_else(|| self.shell.locate.take().map(dialogs::Pick::Locate))
            .or_else(|| import_folder.as_ref().map(|_| dialogs::Pick::ImportFolder));
        let (photo, pictures) = (&self.mirror.photo, self.pictures.as_deref());
        let shown = self.mirror.folder.shown();
        // Over the modal dialog open, a task window's, where one is, else the main window.
        let parent = self.dialogs.parent();
        let mut dialog = dialogs::Native {
            window: parent.as_deref().unwrap_or(&*frame),
            ctx,
            asking: &mut self.asking,
        };
        let start = match &asked {
            Some(dialogs::Pick::Destination(_)) => destination.map(|look| look.start),
            Some(dialogs::Pick::ImportFolder) => import_folder.map(|look| look.start),
            asked => dialogs::locate_start(asked.as_ref()),
        };
        let chosen = dialogs::open(&mut dialog, asked, || match start {
            Some(parent) => parent,
            None => dialogs::folder(shown, photo.path(), pictures),
        });
        let chosen = chosen.and_then(|chosen| self.export_destination(chosen));
        // The Import tool's Folder, handed to the task open, which opens nothing.
        let chosen = chosen.and_then(|chosen| match chosen.pick {
            dialogs::Pick::ImportFolder => {
                let folder = chosen.paths.first();
                // To the task that asked, if it is still open.
                if let Some(folder) = folder.filter(|_| asker_open(self.import_asker.as_ref())) {
                    self.hand_task(task::Handed::Folder(folder.clone()));
                }
                self.import_asker = None;
                None
            }
            _ => Some(chosen),
        });
        // Quit, held while the dialog asked, runs once it has answered, opening nothing.
        let overwrite = self.alerts.pending() == Some(alerts::Purpose::Overwrite);
        if self.quit_held && self.asking.is_none() && !overwrite {
            self.quit_held = false;
            self.run_actions([ActionId::QUIT], ctx, &[]);
        } else if let Some(opening) = chosen.and_then(|c| answered(&mut self.shell, c)) {
            self.carry_out_opening(opening, ctx);
        }
        // What was dropped onto the window opens as Open… or Open Folder… would, once it has
        // been looked at, a later frame; nothing while a modal dialog is up, as one may have
        // opened meanwhile. An earlier drop's answer is taken before this frame's drop is,
        // so a drop never opens the frame it came in, however soon its thread answers.
        let modal = self.state(ctx).modal;
        if let Some(dropped) = self.drops.looked().filter(|_| !modal) {
            self.carry_out_opening(dropped_opens(dropped), ctx);
        }
        self.drops.take(ctx, modal);
        // What the system asked the app to open, Finder's, taken in `logic`, and the command
        // line's paths, Open With's on Windows and Linux among them, open as a drop of them
        // would, once looked at; they wait for a modal dialog to go rather than being set
        // aside, since nothing on the screen says they came. A drop's answer and Open With's
        // in one frame both open, the later winning, and the second's refusal, if any, finds
        // the alert busy and says nothing.
        if !modal && let Some(opened) = self.opened.looked() {
            self.carry_out_opening(dropped_opens(opened), ctx);
        }
        if dropped::hovering(ctx, modal) {
            dropped::show_target(ctx, target);
        }
        if let Some(gesture) = gesture {
            let mut system = System {
                frame,
                handed_off: false,
            };
            run_title_bar(gesture, ctx, &mut system);
            // The compositor or window manager moving the window keeps the release too.
            let moved = self.shell.draws_frame() && gesture == TitleBar::Move;
            self.handed_off |= system.handed_off || moved;
        }
        // The start window is never resized.
        if let Some(band) = self.shell.resize_band().filter(|_| !self.start.shown) {
            resize_hover(ctx, band);
        }
        self.follow_shadow(ctx, frame);
        // The menus follow what ran: the keys, what can run now, the focus, the language;
        // Open Recent the recents as they are, kept for its choices, which `logic` runs
        // after the next drain.
        let recents = self.menus.is_some().then(|| self.shell.show_recents(ctx));
        let state = self.state(ctx);
        if let (Some(menus), Some(recents)) = (&mut self.menus, recents) {
            let workspaces = self.shell.workspace_items(ctx);
            let lists = menus::Lists {
                recents: &recents,
                workspaces: &workspaces,
            };
            menus.update(ctx, &self.shell.keymap, &state, lists, &self.shell.steps);
        }
        // The Mac's popup menus the frame asked for, shown from the run loop.
        popups::show(ctx, frame);
        let size = ctx.input(|i| i.viewport_rect().size()) * ctx.zoom_factor();
        let tracks = self.start.keeps_placement(size);
        keep(&mut self.shell, &mut self.keeper, ctx, tracks);
        // Something opened from the start window, or all closed: the other is drawn at once,
        // never a frame of the main window with nothing open.
        if self.shows_start(ctx) != self.start.shown {
            ctx.request_discard("the start window shows or goes");
        }
    }

    /// Draws or hides the window's shadow on Wayland ([`Shell::shadowed`]), before the frame
    /// is presented, so it changes with the window's next commit, and with it the hairline
    /// inside the window's edge, as a dialog's card has: drawn by egui, so it stays sharp at
    /// a fractional scale.
    fn follow_shadow(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else {
            return;
        };
        let t = theme(ctx);
        let viewport = ctx.input(|i| i.viewport().clone());
        let look = (self.shell.shadowed(&viewport)).then(|| window_shadow(&t, ctx.zoom_factor()));
        let size = window.inner_size();
        let size = [size.width, size.height];
        let shown =
            match apertrust_display::window_shadow(&**window, size, window.scale_factor(), look) {
                Ok(shown) => shown,
                Err(e) => {
                    if !self.shadow_failed {
                        tracing::warn!(target: "gpu", "window shadow not drawn: {e}");
                        self.shadow_failed = true;
                    }
                    false
                }
            };
        if shown {
            let edge = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("window edge"));
            ctx.layer_painter(edge).rect_stroke(
                ctx.viewport_rect(),
                0.0,
                egui::Stroke::new(t.shape.hairline, t.colors.border),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// Restart could not find the app to start: nothing quits, the error is logged and
    /// Settings' waiting line says it, in the warning colour (decision 82).
    fn restart_failed(&mut self, error: &std::io::Error, ctx: &egui::Context) {
        tracing::error!(target: "control", "not restarted: {error}");
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("error", error.to_string());
        let said = translator(ctx).text_with("settings-restart-failed", Some(&args));
        self.hardware.restart_failed = Some(said);
        self.dialogs.hardware(self.hardware.clone(), Vec::new());
    }

    /// The notice of a start that did not finish, under the Toolbar or the start window's
    /// strip, until one of its buttons is pressed: Keep sets the graphics settings to what
    /// runs, so nothing waits for a restart, but where `--conf` sets either, which then
    /// cannot change, it changes nothing and the notice stays, saying so; Try again
    /// restarts with them, `--safe-mode` left out (`recovery`).
    fn show_notice(&mut self, ctx: &egui::Context) {
        // Hidden while customising, so the window below the Toolbar takes no input, and
        // under a task inside the main window, whose panel it would cover.
        let Some(notice) = self
            .notice
            .clone()
            .filter(|_| self.shell.customising.is_none() && self.shell.inside.is_none())
        else {
            return;
        };
        let top = if self.start.shown {
            start::STRIP
        } else {
            Toolbar::height(&theme(ctx), self.shell.labels_shown())
        };
        match notice.show(ctx, top, self.notice_held) {
            Some(recovery::Pressed::Keep) if recovery::held(&self.keeper) => {
                self.notice_held = true;
            }
            Some(recovery::Pressed::Keep) => {
                apply_settings(&notice.kept(), &mut self.shell, &mut self.keeper, ctx);
                for setting in recovery::graphics() {
                    let kept = self.keeper.value(setting);
                    self.hardware.started.keep(setting.id(), kept);
                }
                // Settings open beside it, as the Mac's modeless window, takes them too.
                self.dialogs.hardware(self.hardware.clone(), notice.kept());
                self.notice = None;
            }
            Some(recovery::Pressed::Retry) => match self.restart.ask(false) {
                Ok(()) => self.run_actions([ActionId::RESTART], ctx, &[]),
                Err(error) => self.restart_failed(&error, ctx),
            },
            Some(recovery::Pressed::Close) => self.notice = None,
            None => {}
        }
    }

    /// Draws `frame` in the photo area `area` as the view `placement` shows it, the
    /// overview under it where it has one, with the guides over the whole photo's
    /// rectangle `whole`, all cut to the area (`docs/gui.md`, While the view renders).
    fn photo_at(
        &self,
        ui: &egui::Ui,
        slot: egui::Rect,
        area: egui::Rect,
        whole: egui::Rect,
        frame: &Frame,
        placement: &Placement,
    ) {
        // Cut to the area, and to the slot should a frame still be larger than it.
        let painter = ui.painter_at(area.intersect(slot));
        let overview = (frame.overview.as_ref()).map(|o| [o.width, o.height]);
        let (under, shown) = photo_layers(&frame.place, overview, placement);
        if let (Some(overview), Some(under)) = (&frame.overview, under) {
            let size = [overview.width, overview.height];
            viewport::paint(&painter, area, &overview.buffer, size, under);
        }
        let size = [frame.width, frame.height];
        viewport::paint(&painter, area, &frame.buffer, size, shown);
        if self.shell.guides {
            // darktable's guides over the whole photo, in the overlay's line.
            let guide = self.shell.guide;
            apertrust_ui::guides::draw(&painter, whole, guide.kind, guide.flip);
        }
    }
}

/// What the Viewer draws of a frame at `place`, with an overview of `overview` pixels
/// where it has one, in the view `placement` shows: the overview under the whole area,
/// enlarged smoothly, then the frame, each where it falls in the view, so the last frame
/// and the overview stand in for the next while it renders (decision 99).
fn photo_layers(
    place: &FramePlace,
    overview: Option<[u32; 2]>,
    placement: &Placement,
) -> (Option<viewport::Shown>, viewport::Shown) {
    let under = overview.map(|size| viewport::overview_shown(size, placement));
    (under, viewport::frame_shown(place, placement))
}

/// The photo area's size, in physical pixels, where `placement` puts the photo in `bounds`:
/// on each axis the photo at the scale shown, or the room where the photo overflows it; at
/// Small half the fitted frame, an odd side rounded up.
fn area_size(placement: &Placement, bounds: (u32, u32)) -> egui::Vec2 {
    let enlarged = placement.shown / placement.render;
    let side = |axis: usize, bound: u32| {
        (placement.visible[axis + 2] * enlarged)
            .round()
            .min(f64::from(bound)) as f32
    };
    egui::vec2(side(0, bounds.0), side(1, bounds.1))
}

/// The whole photo's rectangle on the screen where `placement` shows it through the photo
/// area `area` at `ppp`, larger than the area where the photo overflows it: what marks and
/// guides are placed on. Its corner is the visible rectangle's rounded, as the frame is
/// drawn ([`viewport::frame_shown`]).
fn whole_photo(area: egui::Rect, placement: &Placement, ppp: f32) -> egui::Rect {
    let enlarged = placement.shown / placement.render;
    let points = |pixels: f64| (pixels * enlarged) as f32 / ppp;
    let corner = egui::vec2(
        points(viewport::corner(placement, 0)),
        points(viewport::corner(placement, 1)),
    );
    let size = egui::vec2(
        points(f64::from(placement.size[0])),
        points(f64::from(placement.size[1])),
    );
    egui::Rect::from_min_size(area.min - corner, size)
}

/// The pointer's moves of the photo over the photo area `area` (`docs/gui.md`, Panning):
/// a scroll up and down and, with Shift or a trackpad, sideways, egui turning Shift's wheel
/// into its horizontal scroll; and where `drags`, no picker taking the drag, a drag with
/// the primary button moves it with the pointer, the open hand over a photo that can move
/// and the closed one while dragging. Returns the zoom after them in `room`; at Fit nothing
/// moves.
fn pan_photo(
    ui: &mut egui::Ui,
    area: egui::Rect,
    zoomed: zoom::Zoomed,
    room: &zoom::Room,
    drags: bool,
) -> zoom::Zoomed {
    if !zoom::overflows(&room.place(&zoomed)) {
        return zoomed;
    }
    let mut moved = egui::Vec2::ZERO;
    // A touch screen's pinch moves the pointer with its first finger: the pinch zooms, and
    // the finger's drag moves nothing.
    if drags && ui.input(|i| i.multi_touch().is_none()) {
        // No focus stop: the photo's own is ([`photo_stop`]).
        let response = ui.interact(area, ui.scope_id().with("photo"), egui::Sense::DRAG);
        if response.dragged_by(egui::PointerButton::Primary) {
            moved += response.drag_delta();
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if response.contains_pointer() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    if ui.rect_contains_pointer(area) {
        moved += ui.input(|i| i.smooth_scroll_delta);
    }
    if moved == egui::Vec2::ZERO {
        return zoomed;
    }
    zoomed.panned(moved * ui.pixels_per_point(), room)
}

/// The pointer's zooms of the photo, shown in the photo area `area` of the slot `slot`
/// (`docs/gui.md`, Zooming), each keeping the photo's point under the pointer still:
/// Ctrl+scroll (Cmd+scroll on the Mac) anywhere in the slot, a mouse wheel's notch by
/// [`zoom::notch`] and a smooth scroll or a pinch through `gesture` at `now`, a touch
/// screen's pinch where its centre is in the slot; and middle-click on the photo,
/// darktable's cycle ([`zoom::middle_click`]), a colour picker on or not, since it takes
/// the primary button alone. A click or a double-click zooms nothing, and while a popup is
/// open the wheel is the popup's, the slider popup's among them. Returns the zoom after
/// them in `room`.
fn zoom_photo(
    ui: &mut egui::Ui,
    slot: egui::Rect,
    area: egui::Rect,
    zoomed: zoom::Zoomed,
    room: &zoom::Room,
    gesture: &mut zoom::Gesture,
    now: Instant,
) -> zoom::Zoomed {
    let (fit, _) = room.modes();
    let shown = room.place(&zoomed).shown as f32;
    let about = |at: egui::Pos2| (at - area.center()) * ui.pixels_per_point();
    let middle = ui.input(|i| {
        (i.pointer.button_clicked(egui::PointerButton::Middle))
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    if let Some(at) = middle.filter(|at| area.contains(*at))
        && ui.rect_contains_pointer(area)
    {
        gesture.end();
        return zoomed.about(zoom::middle_click(shown), about(at), room);
    }
    // A touch screen's pinch by its centre, which its first finger, the pointer, may leave.
    let pinch = ui.input(|i| i.multi_touch().map(|touch| touch.center_pos));
    let inside = pinch.map_or_else(|| ui.rect_contains_pointer(slot), |at| slot.contains(at));
    if popup::any_open(ui.ctx()) || !inside {
        return zoomed;
    }
    let wheel = PointerZoom::take(ui);
    let Some(at) = pinch.or_else(|| ui.input(|i| i.pointer.hover_pos())) else {
        return zoomed;
    };
    let mut value = shown;
    for up in wheel.notches {
        value = zoom::notch(value, up, fit);
        gesture.end();
    }
    if wheel.factor != 1.0 {
        value = gesture.zoom(value, wheel.factor, fit, now);
    }
    if wheel.ended {
        gesture.end();
    }
    if (value - shown).abs() <= shown * 1e-6 {
        return zoomed;
    }
    zoomed.about(zoom::scale_at(value, fit), about(at), room)
}

/// What the pointer zooms the photo by in a frame: Ctrl+scroll's, Cmd+scroll's on the Mac,
/// and a pinch's (`docs/gui.md`, Zooming).
struct PointerZoom {
    /// A mouse wheel's notches in the order they came, true up: lines of the wheel, each one
    /// notch.
    notches: Vec<bool>,
    /// A smooth scroll's and a pinch's factor, as egui's `zoom_delta` folds them but
    /// unsmoothed, since it would fold the notches in too: a trackpad's scroll in points, a
    /// part of a line, as Windows' precision touchpad sends its pinch, and a pinch's own.
    factor: f32,
    /// Whether a trackpad's gesture ended.
    ended: bool,
}

impl PointerZoom {
    /// The frame's zoom, its events taken from the input so nothing behind the photo sees
    /// them.
    fn take(ui: &egui::Ui) -> PointerZoom {
        let (speed, line) = ui.ctx().options(|o| {
            let input = &o.input_options;
            (input.scroll_zoom_speed, input.line_scroll_speed)
        });
        let page = ui.ctx().content_rect().height();
        let mut zoom = PointerZoom {
            notches: Vec::new(),
            factor: 1.0,
            ended: false,
        };
        ui.ctx().input_mut(|i| {
            if let Some(touch) = i.multi_touch() {
                zoom.factor *= touch.zoom_delta;
            }
            i.events.retain(|event| match *event {
                egui::Event::Zoom(factor) => {
                    zoom.factor *= factor;
                    false
                }
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    phase,
                    modifiers,
                    ..
                } if modifiers.command => {
                    let along = delta.x + delta.y;
                    match unit {
                        egui::MouseWheelUnit::Line if along.fract() == 0.0 => {
                            let notches = std::iter::repeat_n(along > 0.0, along.abs() as usize);
                            zoom.notches.extend(notches);
                        }
                        egui::MouseWheelUnit::Line => zoom.factor *= (speed * along * line).exp(),
                        egui::MouseWheelUnit::Page => zoom.factor *= (speed * along * page).exp(),
                        egui::MouseWheelUnit::Point => zoom.factor *= (speed * along).exp(),
                    }
                    zoom.ended |= matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel);
                    false
                }
                _ => true,
            });
        });
        zoom
    }
}

/// What the app has told the session of the photo area's size and of the view (decision
/// 99), so each goes once settled or changed, and the zoom's retained centre takes the
/// session's where it carries it (`docs/gui.md`, The zoom's centre).
#[derive(Debug)]
struct ViewSync {
    /// The photo area's size for the engine, sent once the window has settled.
    bounds: Bounds,
    /// The view last sent; None after the session refused one, after a `Resize`, and where
    /// the extent of the photo whose values place it changed, so the next is sent whatever
    /// it is.
    sent: Option<apertrust_engine::view::View>,
    /// The number of that view's command and when it was sent, until the session tells a
    /// view through it, for Rendering… a second after (`docs/gui.md`, While the view
    /// renders).
    pending: Option<(u64, Instant, apertrust_engine::view::View)>,
    /// The number of the last view's command, which a refusal of an earlier one, overtaken,
    /// leaves the zoom alone for.
    number: u64,
    /// That view, or the one taken from the session since ([`Shell::follow_photo`]): the
    /// view the session holds while the zoom is still it.
    asked: apertrust_engine::view::View,
    /// The extent of the photo whose values place it at the last frame, none with none:
    /// another photo's or a turn's, each of which the session may have clamped the view
    /// for, so the view goes again once that photo is live.
    extent: Option<[u32; 2]>,
}

impl Default for ViewSync {
    /// Nothing sent but the view the session starts at, Fit.
    fn default() -> ViewSync {
        ViewSync {
            bounds: Bounds::default(),
            sent: Some(apertrust_engine::view::View::default()),
            pending: None,
            number: 0,
            asked: apertrust_engine::view::View::default(),
            extent: None,
        }
    }
}

impl ViewSync {
    /// The frame's start, before anything zooms: the photo area's `size`, `resized` this
    /// frame, sent once settled ([`Bounds`]), and the zoom kept in step with what the
    /// session reports ([`Shell::follow_photo`]).
    fn start(
        &mut self,
        shell: &mut Shell,
        mirror: &Mirror,
        size: (u32, u32),
        resized: bool,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        let sent = self.bounds.update(size, resized, now);
        if let Some((width, height)) = sent {
            send(Command::Resize { width, height });
            // The view again after it, so the session clamps its centre in the new room.
            self.sent = None;
        }
        if shell.follow_photo(mirror, (self.number, self.asked), self.bounds.sent) {
            self.asked = shell.zoom.view();
            if self.sent.is_some() {
                self.sent = Some(self.asked);
            }
        }
    }

    /// The frame's end, once the person's moves are in, the photo whose values place it
    /// `extent` pixels: `view` is sent where `sends` and the session may hold another, and,
    /// live or not, wherever it is not the view the session was asked for or told, as a
    /// pan in the frame a click leaves the photo, which the session then carries, its clamp
    /// to an opening photo provisional. The session takes the last of a batch.
    fn end(
        &mut self,
        view: apertrust_engine::view::View,
        extent: Option<[u32; 2]>,
        sends: bool,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        if extent != self.extent {
            self.extent = extent;
            self.sent = None;
        }
        if (sends && self.sent != Some(view)) || view != self.asked {
            self.send(view, now, send);
        }
    }

    /// `view` sent where it is not the view the session was asked for or told: a move the
    /// person made since the last was sent, before the next command, which may turn the
    /// photo or leave it, so the session maps it through the turn or carries it.
    fn flush(
        &mut self,
        view: apertrust_engine::view::View,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        if view != self.asked {
            self.send(view, now, send);
        }
    }

    fn send(
        &mut self,
        view: apertrust_engine::view::View,
        now: Instant,
        send: &mut SendCommand<'_>,
    ) {
        let number = send(Command::View(view));
        self.sent = Some(view);
        self.asked = view;
        self.number = number;
        self.pending = Some((number, now, view));
    }
}

/// Whether the view sent as the command `pending` names, at the time it holds, is still on
/// its way at `now` a second after it was sent, and how long until a second has passed
/// (`docs/gui.md`, While the view renders). `pending` is let go once the session tells a
/// view through it, its frame with it, or tells a placement that is already the view's in
/// `room`, which a batch that ends where it began, or a view the session clamps to the one
/// it shows, answers with no event: `told`, the last view fact, its `through` and its
/// placement.
fn view_rendering(
    pending: &mut Option<(u64, Instant, apertrust_engine::view::View)>,
    told: Option<(u64, Option<Placement>)>,
    room: Option<&zoom::Room>,
    now: Instant,
) -> (bool, Option<Duration>) {
    if let (Some((number, _, view)), Some((through, shown))) = (*pending, told) {
        let wanted =
            room.map(|room| apertrust_engine::view::place(room.extent, room.bounds, &view));
        let placed = shown
            .zip(wanted)
            .is_some_and(|(shown, wanted)| same_place(&shown, &wanted));
        if through >= number || placed {
            *pending = None;
        }
    }
    let Some((_, sent, _)) = *pending else {
        return (false, None);
    };
    let due = sent + mirror::RENDERING_AFTER;
    (now >= due, (now < due).then(|| due - now))
}

/// Whether two placements show the same: the scales, the image and the centre, which the
/// session holds as an `f32` once clamped, so the visible rectangles may differ in their
/// last bits.
fn same_place(a: &Placement, b: &Placement) -> bool {
    (a.shown, a.render, a.size, a.centre) == (b.shown, b.render, b.size, b.centre)
}

/// The largest size with `size`'s shape that fits `bounds`, larger than `size` too, each
/// side rounded and at least a pixel, as the engine fits the viewport (`pipeline::fit`) but
/// for its cap: an opening photo's picture takes the place its live frame will.
fn fit_scaled((width, height): (u32, u32), (room_width, room_height): (u32, u32)) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (0, 0);
    }
    let scale =
        (f64::from(room_width) / f64::from(width)).min(f64::from(room_height) / f64::from(height));
    let side = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    (side(width), side(height))
}

/// Whether `size` has `place`'s shape but for each side's rounding to whole pixels, as a
/// picture smaller or larger than the photo has the shape of the place fitted to the photo:
/// sides within half a pixel of the four make one ratio, the cross terms' extra half pixel
/// included.
fn same_shape((width, height): (u32, u32), (place_width, place_height): (u32, u32)) -> bool {
    let [width, height, place_width, place_height] =
        [width, height, place_width, place_height].map(u64::from);
    let apart = (width * place_height).abs_diff(height * place_width);
    2 * apart <= width + height + place_width + place_height + 1
}

/// Where the photo goes in `block`, for a room of `bounds` physical pixels at `ppp` (the
/// photo frame's layout, which its caption follows): where its `extent` is known, from its
/// values or [`photo_room`], the photo area at `zoomed` ([`area_size`]): at Fit the size
/// the engine renders the edit at, so a frame rendered for it is shown pixel for pixel and
/// one rendered for another size, as while the window resizes, scaled to the size its
/// successor will have; at Small half of it, the block centred as at Fit; zoomed past Fit
/// the photo at its scale, or the room where it overflows it. Else an opening photo's
/// `picture` in its own shape, scaled to fit `bounds` as the live frame will be (decision
/// 77). `None` with neither.
fn place_photo(
    block: &PhotoFrame,
    bounds: (u32, u32),
    ppp: f32,
    zoomed: &zoom::Zoomed,
    extent: Option<[u32; 2]>,
    picture: Option<&Picture>,
) -> Option<Placed> {
    let size = match (extent, picture) {
        _ if bounds.0 == 0 || bounds.1 == 0 => egui::Vec2::ZERO,
        (Some(extent), _) => area_size(&zoom::Room { extent, bounds }.place(zoomed), bounds),
        (None, Some(picture)) => {
            let (width, height) = fit_scaled((picture.image.width, picture.image.height), bounds);
            egui::vec2(width as f32, height as f32)
        }
        (None, None) => return None,
    };
    Some(block.place(size / ppp, ppp))
}

/// The room the photo shown is placed in: its own, `room`, once its values have come.
/// Before them, at a zoom `zoomed` carried past Fit (`docs/gui.md`, The Viewer's states),
/// an opening photo's `picture`'s shape at the size of the photo `before`, whose longer
/// side it takes, as a burst's photos share it, so the picture shows at the carried scale
/// and centre from the click on; it steps by up to a pixel of the picture as the values
/// come. None at Fit, where the picture is fitted in its own shape ([`place_photo`]), and
/// with no photo before.
fn photo_room(
    room: Option<zoom::Room>,
    picture: Option<&Picture>,
    before: Option<[u32; 2]>,
    zoomed: &zoom::Zoomed,
    bounds: (u32, u32),
) -> Option<zoom::Room> {
    if room.is_some() {
        return room;
    }
    let (picture, before) = (picture?, before?);
    if zoomed.scale == zoom::Scale::Fit {
        return None;
    }
    let (width, height) = (picture.image.width.max(1), picture.image.height.max(1));
    let long = before[0].max(before[1]);
    let side = |short: u32, of: u32| {
        let side = f64::from(long) * f64::from(short) / f64::from(of);
        (side.round() as u32).max(1)
    };
    let extent = if width >= height {
        [long, side(height, width)]
    } else {
        [side(width, height), long]
    };
    Some(zoom::Room { extent, bounds })
}

/// The whole photo's rectangle where `placement` shows it through the place `placed` takes
/// at `ppp`, where it overflows the photo area ([`whole_photo`]): what an opening photo's
/// picture covers, cut to the area, as the live frame will be. None where the photo shows
/// whole, or its placement is not known.
fn zoomed_whole(placed: &Placed, placement: Option<&Placement>, ppp: f32) -> Option<egui::Rect> {
    placement
        .filter(|placement| zoom::overflows(placement))
        .map(|placement| whole_photo(placed.photo, placement, ppp))
}

/// Draws an opening photo's `picture` of `generation` unmarked, scaled to the place the
/// photo takes, `placed`: from the photo's extent on, the place its live frame covers, so
/// the live frame swaps in with nothing moving (decision 77): where the zoom overflows the
/// photo area, the whole photo's rectangle `zoomed`, cut to the area, else the area; all
/// of it where it has the picture's shape, letterboxed in it where not ([`picture_rect`]).
/// Its texture, made once for each picture and kept in `kept`, filters linearly. Returns
/// where it was drawn, before the cut.
fn paint_picture(
    painter: &egui::Painter,
    placed: &Placed,
    zoomed: Option<egui::Rect>,
    picture: &Picture,
    generation: u64,
    kept: &mut Option<(u64, egui::TextureHandle)>,
) -> egui::Rect {
    let image = (picture.image.width, picture.image.height);
    let rect = picture_rect(placed, zoomed, image, painter.pixels_per_point());
    let texture = picture_texture(painter.ctx(), kept, picture, generation);
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let cut = painter.with_clip_rect(painter.clip_rect().intersect(placed.photo));
    cut.image(texture.id(), rect, uv, egui::Color32::WHITE);
    rect
}

/// Whether the photo area of `placed` at `ppp` shows any of an opening photo's `picture`,
/// drawn where [`paint_picture`] draws it at `placement`: none where it is letterboxed off
/// the area at a zoom carried past it.
fn picture_shows(
    placed: &Placed,
    placement: Option<&Placement>,
    picture: &Picture,
    ppp: f32,
) -> bool {
    let whole = zoomed_whole(placed, placement, ppp);
    let image = (picture.image.width, picture.image.height);
    let drawn = picture_rect(placed, whole, image, ppp);
    drawn.intersect(placed.photo).is_positive()
}

/// Where a picture of `image`'s size is drawn in the place the photo takes, `placed`, at
/// `ppp`: in the whole photo's rectangle, `zoomed`, where the zoom overflows the area, else
/// in the area; the whole of it where it has the picture's shape, letterboxed in it where
/// not, never stretched.
fn picture_rect(
    placed: &Placed,
    zoomed: Option<egui::Rect>,
    image: (u32, u32),
    ppp: f32,
) -> egui::Rect {
    let place = zoomed.unwrap_or(placed.photo);
    let room = place.size() * ppp;
    let room = (room.x.round() as u32, room.y.round() as u32);
    if same_shape(image, room) {
        return place;
    }
    let (width, height) = fit_scaled(image, room);
    let size = egui::vec2(width as f32, height as f32) / ppp;
    let corner = egui::Rect::from_center_size(place.center(), size).min;
    egui::Rect::from_min_size(egui::emath::GuiRounding::round_to_pixels(corner, ppp), size)
}

/// The texture of the mirror's picture of a photo opening, `picture` of `generation`, made
/// once for each and kept in `kept` (decision 77).
fn picture_texture(
    ctx: &egui::Context,
    kept: &mut Option<(u64, egui::TextureHandle)>,
    picture: &Picture,
    generation: u64,
) -> egui::TextureHandle {
    if let Some((made, texture)) = kept
        && *made == generation
    {
        return texture.clone();
    }
    let image = &picture.image;
    let size = [image.width as usize, image.height as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &image.pixels);
    let texture = ctx.load_texture("opening picture", pixels, egui::TextureOptions::LINEAR);
    *kept = Some((generation, texture.clone()));
    texture
}

/// What `tool`'s own action `action` asks of the session, run from the registry (decision
/// 91): the change pressing its button makes, on the tool's controls in `values`.
fn tool_action_change(values: &Values, tool: &'static str, action: &'static str) -> Change {
    let mut controls = apertrust_tools::Controls::new();
    let state = values.tools.iter().find(|state| state.tool == tool);
    for shown in state.iter().flat_map(|state| &state.controls) {
        controls.set(shown.control, shown.value.clone());
    }
    Change::Action {
        tool,
        action,
        values: controls,
    }
}

/// What `tool`'s `tool-<tool>-enable` asks of the session (decision 115): the change its
/// rocker's click makes from the on state in `values`, the tool turned on where it is off
/// and off where it is on; none for a tool always on for the photo.
fn enable_change(values: &Values, tool: &'static str) -> Option<Change> {
    let state = values.tools.iter().find(|state| state.tool == tool)?;
    (!state.always_on).then_some(Change::Enable {
        tool,
        on: !state.enabled,
    })
}

/// The photo a thumbnail's menu makes active as it opens, by a right-click or its keys
/// (decision 91): its cell's, `photo`, unless it is the `active` one, opened as a click on
/// its cell opens it, so the menu acts on the photo it was opened on.
fn made_active(photo: usize, active: Option<usize>) -> Option<usize> {
    (active != Some(photo)).then_some(photo)
}

/// The point `at` in the coordinates of the photo drawn at `photo`, as pickers take them: 0
/// to 1 across it, (0, 0) its top left (`apertrust_tools::pick::Region`).
fn photo_point(photo: egui::Rect, at: egui::Pos2) -> [f32; 2] {
    let point = (at - photo.min) / photo.size();
    [point.x, point.y]
}

/// Opens the context menu at the pointer when `slot` is right-clicked, or Control-clicked
/// on the Mac, built from `keymap` and `state` for the photo `asked` for
/// ([`context_popup`]), and returns the action of the item chosen in it: the photo's on
/// `photo`'s photo area while one is shown, the point in the coordinates of the whole
/// photo's rectangle beside it as pickers take them, unless `picking`, a picker on, takes
/// the right-click there (decision 91); the surround's outside it. Asked for otherwise, by AccessKit's
/// ShowContextMenu or the keys, the photo's opens at its centre with no point, or the
/// surround's at the slot's with no photo.
fn central_menu(
    ctx: &egui::Context,
    slot: &egui::Response,
    photo: Option<(egui::Rect, egui::Rect)>,
    picking: bool,
    keymap: &Keymap,
    state: &State,
    asked: Option<&Path>,
) -> Option<ActionId> {
    let id = slot.id.with("menu");
    let keys = components::menu_asked(ctx, slot);
    let clicked = components::context_click(ctx, slot);
    let at = slot.interact_pointer_pos().filter(|_| clicked);
    let centre = photo.map_or(slot.rect.center(), |(area, _)| area.center());
    let at = at.or_else(|| keys.then_some(centre));
    let opened = at.and_then(|at| {
        let (place, target) = match photo.filter(|(area, _)| area.contains(at)) {
            Some(_) if picking => return None,
            Some((_, photo)) => {
                let target = menus::Target::Photo {
                    point: (!keys).then(|| photo_point(photo, at)),
                };
                (menus::Place::Open(apertrust_tools::Place::Photo), target)
            }
            None => (menus::Place::Surround, menus::Target::App),
        };
        let anchor = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
        Some(Opened {
            place,
            target,
            anchor,
            opener: None,
        })
    });
    context_popup(ctx, id, opened, keymap, state, asked)
}

/// The Browser's own menu (decision 91), the popup `id`, asked for this frame by `asked`
/// on its empty space or from the keys with no cell focused: Select All, Select None and
/// the browser bar's options, built from `keymap` and `state` (`menus::Place::Browser`),
/// drawn while open; returns the action of the item chosen in it.
fn browser_menu(
    ctx: &egui::Context,
    id: egui::Id,
    asked: Option<SpaceMenu>,
    keymap: &Keymap,
    state: &State,
) -> Option<ActionId> {
    let opened = asked.map(|menu| Opened {
        place: menus::Place::Browser,
        target: menus::Target::App,
        anchor: egui::Rect::from_min_size(menu.at, egui::Vec2::ZERO),
        opener: menu.opener,
    });
    context_popup(ctx, id, opened, keymap, state, None)
}

/// What a context menu opened with: its place and target, where it hangs from, and the
/// control the focus goes back to as it closes, if not what had it.
#[derive(Clone, Copy, Debug)]
struct Opened {
    place: menus::Place,
    target: menus::Target,
    anchor: egui::Rect,
    opener: Option<egui::Id>,
}

/// Draws the Toolbar with `draw`, inside the customise mode's modal dialog to screen readers
/// while `shell` customises it (decision 92): "Customise Toolbar — Default".
fn customise_dialog<R>(
    ui: &mut egui::Ui,
    shell: &Shell,
    draw: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    if shell.customising.is_none() {
        return draw(ui);
    }
    let ctx = ui.ctx().clone();
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("workspace", shell.workspace_name(&ctx));
    let name = translator(&ctx).text_with("toolbar-customise-dialog", Some(&args));
    let dialog = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::hover()), draw);
    (dialog.response)
        .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Dialog, true, &name));
    ctx.accesskit_node_builder(dialog.response.id, |node| node.set_modal());
    dialog.inner
}

/// What screen readers hear of an item of `list` added or moved to `at` (decision 92), the
/// message `message`: "Undo moved after Redo, 5 of 15", or to the start.
fn placed_words(ctx: &egui::Context, message: &str, list: &[&'static str], at: usize) -> String {
    let words = translator(ctx);
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("item", menus::add_words(&words, list[at]));
    args.set("at", at + 1);
    args.set("of", list.len());
    match at.checked_sub(1).map(|before| list[before]) {
        Some(before) => {
            args.set("after", menus::add_words(&words, before));
            words.text_with(message, Some(&args))
        }
        None => words.text_with(&format!("{message}-start"), Some(&args)),
    }
}

/// The context menu `opened` this frame, if any, as the popup `id`, built from `keymap` and
/// `state` (`menus::context`), and the action of the item chosen in it.
///
/// The photo's, a thumbnail's and a History step's act on the photo asked for as they open,
/// `photo`, opening or open (decision 91): while one is open another photo can become
/// active, by a drop, Open… or an open asked for earlier, and the menu then closes with
/// nothing chosen, so it never acts on a photo other than its own. The Mac's native menu is
/// modal, so nothing changes while it is open, but it answers after it closes: its choice
/// is dropped when another photo became active meanwhile.
///
/// One opened while its photo waits to go live (decision 91), as a thumbnail's does on a
/// photo it has just made active, shows the items that wait disabled; once the photo is
/// live it is built again in place of itself, at the same anchor with the same opener, so
/// they are enabled without the menu reopening. The Mac's native menu cannot be: it is
/// modal, and shows what it was opened with until it closes.
///
/// The menu is drawn here while it is open, before its answer is read: a drawn menu
/// (Windows, Linux) answers as it is drawn, and its answer lasts only that frame, so a read
/// before the frame's later `popup::show` would miss it. The Mac's native menu answers
/// between frames.
fn context_popup(
    ctx: &egui::Context,
    id: egui::Id,
    opened: Option<Opened>,
    keymap: &Keymap,
    state: &State,
    photo: Option<&Path>,
) -> Option<ActionId> {
    let waiting = id.with("waiting");
    let own = id.with("photo");
    let open = |opened: &Opened| {
        let request = menus::context(
            ctx,
            opened.place,
            &opened.target,
            keymap,
            state,
            opened.anchor,
        );
        let request = match opened.opener {
            Some(opener) => request.opened_by(opener),
            None => request,
        };
        popup::open(ctx, id, request);
    };
    if let Some(opened) = opened {
        open(&opened);
        ctx.data_mut(|d| {
            if state.waiting {
                d.insert_temp(waiting, opened);
            } else {
                d.remove::<Opened>(waiting);
            }
            if let menus::Place::Open(_) | menus::Place::Step = opened.place {
                d.insert_temp(own, photo.map(Path::to_path_buf));
            } else {
                d.remove::<Option<PathBuf>>(own);
            }
        });
    } else if let Some(asked) = ctx.data(|d| d.get_temp::<Option<PathBuf>>(own))
        && popup::is_open(ctx, id)
        && asked.as_deref() != photo
    {
        popup::dismiss(ctx, id);
        ctx.data_mut(|d| d.remove::<Opened>(waiting));
    }
    if opened.is_none()
        && let Some(opened) = ctx.data(|d| d.get_temp::<Opened>(waiting))
    {
        if !popup::is_drawn(ctx, id) {
            ctx.data_mut(|d| d.remove::<Opened>(waiting));
        } else if !state.waiting {
            open(&opened);
            ctx.data_mut(|d| d.remove::<Opened>(waiting));
        }
    }
    if popup::is_open(ctx, id) {
        popup::show(ctx);
    }
    let answer = popup::answer(ctx, id)?;
    // The photo it was for, kept until its answer is read: the Mac's native menu answers
    // after it has closed, and its choice is taken only for the photo it opened on.
    let own = ctx.data_mut(|d| d.remove_temp::<Option<PathBuf>>(own));
    if own.is_some_and(|own| own.as_deref() != photo) {
        return None;
    }
    match answer {
        popup::Answer::Chosen(chosen) => menus::chosen(&chosen),
        popup::Answer::Dismissed => None,
    }
}

impl eframe::App for App {
    #[expect(
        clippy::too_many_lines,
        reason = "the frame: each panel in the order egui lays them out"
    )]
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Err(e) = apertrust_display::tag_window(frame, ColorSpace::Srgb)
            && !self.tag_failed
        {
            tracing::warn!(target: "gpu", "window colour space untagged: {e}");
            self.tag_failed = true;
        }
        // eframe reconfigures the surface with it before this frame is drawn.
        if let Some(present_mode) = self.present_mode.take()
            && let Some(config) = frame.wgpu_surface_config()
        {
            frame.set_wgpu_surface_config(egui_wgpu::SurfaceConfig {
                present_mode,
                ..config
            });
        }
        let ctx = ui.ctx().clone();
        self.time_frame(frame);
        // What says when this frame reaches the window, while the start marker waits.
        self.marker.mark(&ctx);
        // With nothing open the main window is the start window, and draws nothing else.
        self.follow_start(&ctx, frame);
        if self.start.shown {
            self.start_frame(ui, frame);
            self.time_frame_end(&ctx);
            return;
        }
        let t = theme(&ctx);
        // The Toolbar's height, taller with its labels, which the window's own buttons are
        // centred in and the panels below start under.
        let toolbar_height = Toolbar::height(&t, self.shell.labels_shown());
        let title_bar = self.window_buttons(frame, &ctx, toolbar_height);
        let maximised = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let caption = self.shell.caption(title_bar, maximised);
        // A press in the bands inside the window's edges, taken from egui's input.
        if let Some(way) = self.resize.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(way));
        }
        // The keys first, before any widget sees them. What they and the clicks ask for runs
        // after the frame, so the frame never draws half-updated state.
        let state = self.state(&ctx);
        self.shell.access_key(&ctx, &state);
        let keys = actions::read(&ctx, &self.shell.keymap, &state);
        self.shell.close_menu(&keys.pressed);
        // A pan or a zoom the last frame's actions made, before a panel's command can turn
        // the photo.
        self.flush_view();
        // Its own controls as its own: AppKit checks a window's controls against that window,
        // its menus against the key window.
        let drawn = self.state_in_window(&ctx);
        let peek = keys.held.contains(&ActionId::PEEK);
        // A held borrows Pan while it is down (decision 104).
        (self.shell.cursors).hold_pan(keys.held.contains(&ActionId::CURSOR_PAN));
        self.follow_cursors(&ctx);
        let keyed = keys.pressed;
        let mut run = Vec::new();
        // The Tools panel runs the window's height under the Toolbar; the Browser runs
        // under the photo only.
        let toolbar = egui::Panel::top("toolbar")
            .exact_size(toolbar_height)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                // Saving… shows once a write is unconfirmed long enough, from a repaint asked
                // for then.
                let now = Instant::now();
                if let Some(from) = self.mirror.saving.saving_from()
                    && from > now
                {
                    ui.ctx().request_repaint_after(from - now);
                }
                let saved = self.mirror.saving.state(now);
                let (shell, jobs) = (&self.shell, &self.jobs_view);
                customise_dialog(ui, shell, |ui| {
                    shell.toolbar(ui, &drawn, saved, title_bar, caption, jobs)
                })
            });
        // A picker turning on and off, said politely (decision 104).
        let said_at = toolbar.response.rect.left_bottom();
        cursors::turned_region(ui, said_at, self.shell.cursors.turned());
        // A card with new photos coming in, said once, politely, as Import…'s dot appears
        // (decision 85).
        let card = (self.shell.card.as_ref()).map(|card| card.words(&translator(&ctx)));
        import::cards::said_region(ui, said_at, card.as_deref().unwrap_or_default());
        self.follow_window_min(&ctx, frame);
        let mut window = None;
        let mut toolbar_asked = None;
        let mut edited = None;
        match toolbar.inner {
            Some(FromToolbar::Action(id)) => run.push(id),
            Some(FromToolbar::Edit(edit)) => edited = Some(edit),
            Some(FromToolbar::Window(gesture)) => window = Some(gesture),
            Some(FromToolbar::Menu(asked)) => toolbar_asked = Some(asked),
            Some(FromToolbar::Jobs) => {
                let place = self.shell.jobs_window.position;
                let view = &self.jobs_view;
                jobs::refresh(
                    view,
                    Vec::new(),
                    &mut self.dialogs,
                    jobs::Show::Front,
                    place,
                    &ctx,
                );
            }
            Some(FromToolbar::NotSaved) => self.ask_why_not_saved(&ctx),
            Some(FromToolbar::Cursor(cursor)) => self.shell.choose_cursor(cursor, &ctx),
            Some(FromToolbar::CursorAgain(cursor)) => self.cursor_again(cursor, &ctx),
            None => {}
        }
        run.extend(self.shell.toolbar_menu(&ctx, toolbar_asked, &drawn));
        // The customise mode's draft, changed as its Toolbar asked, and its menu.
        run.extend(self.shell.customise(&ctx, edited, &drawn));
        // The Tools panel is as wide as its edge was dragged, a drag in progress included.
        // While the edge moves, the photo's size is held as it is while the window resizes.
        let edge_name = tr(&ctx, "tools-panel-width");
        let edge = self
            .shell
            .panel_edge(&ctx, ui.available_width(), &edge_name);
        let panel_width = edge.width(&ctx);
        let panel_resized = std::mem::replace(&mut self.panel_width, panel_width) != panel_width;
        // At the window's right or left, outside the Browser on its side. A move lays the
        // window out again on this frame: the photo keeps its size, the panel its width.
        // Under a task inside the main window, what the scrim covers is hidden from screen
        // readers, the Toolbar staying (decision 114).
        let covered = self.shell.inside.is_some();
        let tools_panel = (self.shell.panel_frame(panel_width))
            .frame(egui::Frame::NONE.fill(t.colors.panel))
            .show(ui, |ui| {
                hide_from_readers(ui, covered);
                self.tools_panel(ui, peek)
            });
        run.extend(tools_panel.inner);
        // Never hidden: empty with no folder open (`docs/gui.md`, The Browser). Along the
        // bottom, or a column at the window's left or right, between the photo and the
        // Tools panel on the panel's side; as many rows or columns as its edge was dragged
        // to, a drag in progress included, the photo held while it moves as for the Tools
        // panel's edge.
        let (browser_frame, browser_edge, lines) = self.shell.browser_frame(&ctx);
        let placed = (self.shell.browser.position, lines);
        let browser_resized = std::mem::replace(&mut self.browser_lines, placed) != placed;
        let browser = browser_frame.show(ui, |ui| {
            hide_from_readers(ui, covered);
            self.browser(ui, lines)
        });
        run.extend(browser.inner);
        let browser = browser.response.rect;
        let central = egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(t.colors.photo_surround))
            .show(ui, |ui| {
                hide_from_readers(ui, covered);
                self.viewer(ui, panel_resized || browser_resized)
            });
        let (viewer_bar, photo_stop, background) = central.inner;
        let central = central.response.rect;
        run.extend(background);
        // The Tools panel parts from the photo by a separator, as the bars do: its edge,
        // which resizes it, over the photo and the panel both; the Browser's likewise.
        if let Some(action) = edge.show(ui, tools_panel.response.rect) {
            self.shell.resize_panel(action);
        }
        if let Some(action) = browser_edge.show(ui, browser) {
            self.shell.resize_browser(action);
        }
        // While customising, the window below the Toolbar dims and takes no input.
        self.shell.scrim(&ctx, toolbar.response.rect);
        // A task inside the main window over the dimmed view below the Toolbar, the job it
        // starts noted as it asks, before any drain of events could hold its `Added`.
        let jobs = &mut self.mirror.jobs;
        self.shell.show_inside(&ctx, toolbar.response.rect, jobs);
        self.shell.about.show(&ctx);
        run.extend(self.shell.popups(&ctx));

        // F6 goes through the regions in reading order, the photo after the viewer bar while
        // it is zoomed past Fit.
        let regions: Vec<egui::Rect> = [
            Some(toolbar.response.rect),
            Some(viewer_bar),
            photo_stop,
            Some(tools_panel.response.rect),
            Some(browser),
        ]
        .into_iter()
        .flatten()
        .collect();
        // The keys first, which zoom about the pointer over the photo; then what was
        // clicked or chosen in a menu, which zooms about the view's centre.
        self.run_actions(keyed, &ctx, &regions);
        let pointed = self.shell.pointed.take();
        self.run_actions(run, &ctx, &regions);
        self.shell.pointed = pointed;
        self.follow_chosen_cursor(&ctx);
        // A picker whose tool another's opening closed this frame turns off, as its own
        // close turns it off.
        if let Some(why) = self.shell.closed_picker(self.mirror.pickers.active()) {
            self.picker_off(why, &ctx);
        }
        // The scopes count what the section now shows: its tab, whether it is open, the
        // graph.
        if let Some(command) = self.mirror.scopes.ask(self.shell.scopes_wanted()) {
            self.session.send(command);
        }
        self.finish_frame(&ctx, frame, central.union(browser), window);
        // Who has the keys for the next frame's Escape, last: once everything that may
        // have taken them this frame has drawn, a found tool's picker on the photo or a
        // popup, and the frame's actions have run, F6 moving the focus among them.
        self.shell.find_keys(&ctx, tools_panel.response.rect);
        self.time_frame_end(&ctx);
    }

    /// What was chosen in the menus runs here, at once: eframe calls this before each frame,
    /// and alone while the window is minimised or hidden, when it runs no frame, so a choice
    /// such as Quit never waits for the window to show.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // The start marker goes once a frame has been drawn into the window (decision 82).
        self.marker.frame(ctx);
        // Finder's files, taken here since `logic` runs while the window is minimised too,
        // which then comes back and to the front to show them. macOS has no hand-off, so
        // they never wait behind one: a look under way gives way to them, as a drop's does.
        if let Some(files) = apertrust_display::take_opened_files() {
            self.opened.look(files, ctx);
            self.reveal(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // What second starts handed over, and the command line's paths once the window has
        // shown, taken here since `logic` runs while the window is minimised too.
        self.take_hand_offs(ctx, frame.winit_window().map(|window| &**window));
        // A picker turned on since the last look, seen before what the engine reported, so
        // one it refuses before its first reading is seen to turn on and off, and its
        // turn-off, the text the frame then draws, is said (decision 104).
        self.shell.follow_picker(&self.mirror, &translator(ctx));
        // The jobs a task window started, before what the engine reported, so a job's
        // `Added` never comes first and the jobs window and Quit's wait follow it.
        for number in self.dialogs.started() {
            self.shell.note_started(number, &mut self.mirror.jobs);
        }
        // What the engine reported first, so the actions and the frame see it.
        self.drain(ctx);
        // The photo left's values, held while the next opens, drawn disabled once the open
        // takes `HELD_PLAIN`, and given way to no photo once it is slow.
        if let Some(wait) = self.mirror.let_go(Instant::now()) {
            ctx.request_repaint_after(wait);
        }
        // The picker on as the cursors' well follows it, observed before any frame, the
        // start window's after File › Close included (decision 104).
        self.shell.follow_picker(&self.mirror, &translator(ctx));
        // The recents checked again as the window gains the focus, a folder that came back
        // no longer shown missing; what their checks have found, without waiting.
        // The start window closed on the Mac comes back with a click on the Dock icon.
        if apertrust_display::take_reopened() {
            self.reveal(ctx);
        }
        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused {
            self.shell.recents.check();
        }
        self.focused = focused;
        if self.shell.recents.take() {
            ctx.request_repaint();
        }
        // A reference's photo asked after again as each photo opens; the answers drawn as they
        // come (decision 88).
        if self.shell.references.photo_opened(self.mirror.photo.open()) {
            for path in self.shell.tool_settings.texts() {
                self.shell.references.check(path.to_owned(), ctx);
            }
        }
        if self.shell.references.take() {
            ctx.request_repaint();
        }
        // An alert answered, before anything else it may have held.
        if let Some((purpose, answer)) = self.alerts.answered(&mut self.dialogs) {
            self.alert_answered(purpose, answer, ctx);
        }
        // A close asked of the window sends the Metadata tool's drafts first, as Quit does
        // (decision 110), so their write holds it below.
        if ctx.input(|i| i.viewport().close_requested()) {
            self.send_drafts(ctx);
        }
        // The main window's close button, held while a job the user started runs or the edit
        // is not on disk, for Quit to wait or ask.
        let edit = quit_edit(&self.mirror.saving);
        let holds = self.quit.holds_close(self.mirror.jobs.running(), edit);
        let jobs_hold = hold_close_for_jobs(ctx, holds);
        // Before the frame, so it shows what Settings' window changed.
        let state = self.state(ctx);
        let taken = take_dialogs(&mut self.shell, &mut self.dialogs, &state, ctx);
        apply_settings(&taken.settings, &mut self.shell, &mut self.keeper, ctx);
        if !taken.settings.is_empty() {
            keep_log(&self.kept, &self.shell.log);
            self.follow_cache_limit();
            self.follow_raw_thumbnails();
        }
        for asked in taken.storage {
            self.storage_asked(asked);
        }
        for (task, asked) in taken.tasks {
            self.shell.task_asked(task, asked, &mut self.mirror.jobs);
        }
        // The menus' choices after what Settings' window changed is applied, so File ›
        // Import opens Import as Open Import now says.
        let chosen = self.menus.as_ref().map(menus::NativeMenus::chosen);
        let chosen = chosen.unwrap_or_default();
        // A choice in the menus with the start window closed shows it again for what it
        // opens there, but for those that open no dialog over it.
        if reveals_for(&chosen) {
            self.reveal(ctx);
        }
        // No F6 among them: the menus hold no action that moves the focus.
        self.run_actions(chosen, ctx, &[]);
        // A card newly in with new photos opens Import by itself where When a card is
        // connected says so: after what a dialog closing changed is applied, so Import opens
        // with the settings last chosen and never after Do nothing.
        let came = self.mirror.cards.take_came();
        if came.is_some() {
            self.open_import_for(came, ctx);
        }
        self.show_storage();
        for action in taken.jobs {
            self.jobs_action(action, ctx);
        }
        for asked in taken.log {
            self.log_asked(asked, ctx);
        }
        for asked in taken.presets {
            self.preset_named(asked);
        }
        for (from, file, to, copy) in taken.renamed {
            if copy {
                self.copy_style((&from, &file), &to, ctx);
                continue;
            }
            self.rename_style((&from, &file), &to, ctx);
        }
        for asked in taken.styles {
            self.create_style(asked, ctx);
        }
        self.log_saved(ctx);
        // The app's keys pressed in a dialog's own window, Quit among them.
        self.run_actions(taken.actions, ctx, &[]);
        // The start window's close, asked by its button, Escape, Close Window or, on the
        // Mac, its red button; the main window's red button, which closes what is open.
        self.close_start(ctx);
        if std::mem::take(&mut self.start.close_main) {
            self.run_actions([ActionId::CLOSE], ctx, &[]);
        }
        let size = ctx.input(|i| i.viewport_rect().size()) * ctx.zoom_factor();
        let placed = self.start.keeps_placement(size);
        settle(taken.quit, placed, &mut self.shell, &mut self.keeper, ctx);
        // Quit again: a dialog it closed has gone, the person said yes to the quit alert, the
        // jobs that were left to finish have, or the write it waited for is confirmed or
        // has failed.
        let finished = self.quit.confirmed() && self.mirror.jobs.running().none();
        let written = self.quit.waits_for_write() && !self.mirror.saving.writing();
        if taken.quit || jobs_hold || std::mem::take(&mut self.quit_again) || finished || written {
            self.run_actions([ActionId::QUIT], ctx, &[]);
        }
        // What Undo and Redo would do, in the language Settings may just have changed, for
        // the menus this frame builds or brings up to date.
        // Named only while the photo takes edits, as Undo and Redo run only then.
        let history = (self.mirror.history.as_ref()).filter(|_| self.mirror.takes_edits());
        let tools = self.mirror.tools();
        let mut steps = history::steps(history, tools, &translator(ctx));
        // And the person's notes, which the rating's and the labels' items carry.
        steps.notes = apertrust_ui::components::rating_notes(ctx);
        self.shell.steps = steps;
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // A modal dialog keeps the main window's input from it, as X11 and Wayland leave
        // to the client, and as macOS does for a sheet's clicks but not its pointer.
        // An alert is a sheet on the window too.
        let modal = self.dialogs.shown().is_some_and(|shown| shown.modal());
        // A click on the main window, or its taking the focus, under a modal window brings
        // the dialog forward, as a system's modal window does; where the platform keeps it
        // in front already, a sheet or a window Windows' owner holds, nothing moves.
        let alert = self.alerts.pending().is_some();
        if raises_under_modal(modal, alert, ctx.os()) && reaches_under_modal(raw_input) {
            self.dialogs.raise();
        }
        if modal || self.alerts.pending().is_some() {
            under_modal(raw_input);
        }
        if std::mem::take(&mut self.handed_off) {
            release_after_drag(ctx, raw_input);
        }
        // A drag under way ends as the open photo changes, before the frame begins.
        let customising = self.shell.customising.is_some();
        let_go_on_switch(
            ctx,
            self.mirror.photo.open(),
            &mut self.open_seen,
            customising,
        );
        // What Undo or Redo, chosen from a menu, hand the focused text field.
        raw_input.events.append(&mut self.shell.field_keys);
        // The start window is never resized.
        if let Some(band) = self.shell.resize_band().filter(|_| !self.start.shown) {
            self.resize = resize_press(ctx, raw_input, band);
        }
        // Closing the window with a task inside it closes the task first, unless a modal
        // dialog or an alert is up, which holds the close (decision 114).
        close_inside_first(&mut self.shell, raw_input, modal || alert, ctx);
        // On the Mac the close button closes the start window, the app running on, and on
        // the main window with something open does what Close does, so eframe never sees
        // that close; the close Quit asks for still ends the app.
        if raw_input.viewport().close_requested() {
            let quitting = std::mem::take(&mut self.shell.leaving);
            // The customise mode holds no close: it cancels, then the close runs as at rest.
            self.shell.finish_customising(false, ctx);
            // The main window's own state, whichever window has the focus, as AppKit checks
            // a window's buttons against that window.
            let state = self.state_in_window(ctx);
            let closes = close_window_runs(ctx.os(), &state) == ActionId::CLOSE;
            let button = close_button(ctx.os(), quitting, self.start.shown, state.modal, closes);
            if button != CloseButton::Quit
                && let Some(viewport) = raw_input.viewports.get_mut(&raw_input.viewport_id)
            {
                viewport.events.retain(|e| *e != egui::ViewportEvent::Close);
            }
            match button {
                CloseButton::Rest | CloseButton::Quit => {}
                CloseButton::HideStart => self.start.close = true,
                CloseButton::Close => self.start.close_main = true,
            }
        }
    }

    fn on_exit(&mut self) {
        // No second start is taken from here on: one that comes while the app writes what
        // it keeps is refused as quitting, never answered Taken and lost (decision 89). One
        // taken since the last frame's look can no longer open, and is said so.
        if let Some(inbox) = &self.hand_offs {
            for arrival in inbox.close() {
                if let instance::Arrival::Open { paths, .. } = arrival
                    && !paths.is_empty()
                {
                    tracing::warn!(target: "control", "a second start's paths came as the app quit, and do not open: {paths:?}");
                }
            }
        }
        // What Wayland's activation and the window's shadow keep over winit's display,
        // while it is connected.
        apertrust_display::instance::end_activation();
        apertrust_display::end_window_shadow();
        self.keeper.flush();
        // The moves made since the workspace's file was last written (decision 96).
        self.shell.workspace_files.flush();
        // What was open last, with the folder and photo active in it, for the next start;
        // as it was while it still reopens.
        keep_at_exit(
            &mut self.shell.recents,
            self.reopening.as_ref(),
            self.remembered.waiting.as_ref(),
            &self.mirror,
        );
        self.shell.recents.flush();
        // Restart now's: what is open, for the new start to open again, and whether the
        // graphics card or API changed this run, which `--safe-mode` gives way to.
        let alone = self.mirror.folder.alone_paths();
        let active = self.mirror.folder.alone_active().map(|(photo, _)| photo);
        let last = self.shell.recents.last().map(|last| last.path.as_path());
        let open = restart::Open::of(self.mirror.folder.root(), alone, active, last);
        let started = &self.hardware.started;
        let changed = recovery::graphics()
            .into_iter()
            .any(|setting| started.differs(setting.id(), self.keeper.value(setting).as_ref()));
        self.restart.ended(open, changed);
        self.marker.finish();
    }
}

/// What an open dialog's answer, or a drop, opens.
#[derive(Debug, PartialEq)]
enum Opens {
    /// Photos alone, together, the first active.
    Photos(Vec<PathBuf>),
    Folder(PathBuf),
}

/// The selected photos an export takes or leaves out besides the photo open
/// ([`selection::exported`]), which the Export tool counts: none with one selected.
fn export_others(mirror: &Mirror) -> export::Others {
    let exported = selection::exported(mirror);
    let open = match &mirror.photo {
        PhotoState::Open(photo) => Some(photo),
        _ => None,
    };
    // The tool counts the photo open itself where the export takes it, and leaves it out
    // where it is open for viewing only: the rest are the others. One the export passes
    // over, the listing lacking it, it neither counts nor checks (`skips_open`).
    let ready = open.is_some_and(|open| open.view_only.is_none());
    let pending = mirror.selection_pending();
    let taken = open.is_some_and(|open| exported.photos.contains(&open.path));
    let skips_open = !pending && ready && !taken;
    export::Others {
        taken: (exported.photos.len()).saturating_sub(usize::from(taken)),
        left_out: (exported.left_out).saturating_sub(usize::from(exported.open_left_out)),
        pending,
        skips_open,
    }
}

/// The Browser's cell of the photo at `at` in `folder`'s listing, unselected, its thumbnail
/// at `size` pixels: the picture `textures` made of it, or No preview yet where it came with
/// none (`GridCell::no_preview`), for a folder's photos and photos opened alone alike.
fn cell_thumb<'a>(
    folder: &'a folder::FolderState,
    textures: &thumbnails::Textures,
    at: usize,
    size: u32,
) -> Thumb<'a> {
    let photo = &folder.photos()[at];
    let key = folder.key(at);
    Thumb {
        name: &photo.name,
        edited: matches!(photo.edit, EditState::Edited),
        status: folder::status(&photo.edit),
        selected: false,
        picture: textures.picture(&key, size),
        no_preview: (folder.thumbnail(&key, size)).is_some_and(|kept| kept.image.is_none()),
        rating: Some(rating::cell(photo.rating)),
    }
}

/// What the browser bar counts (`Browser::count`): the photos selected, as the cells mark
/// them, and the photos the Browser shows, as many as its cells.
fn browser_count(mirror: &Mirror) -> (usize, usize) {
    (mirror.selected_count(), mirror.folder.order().len())
}

/// Sends a command to the session, returning its number: the app's session, or a test's
/// list.
type SendCommand<'a> = dyn FnMut(Command) -> u64 + 'a;

/// Opens the photos at `paths` alone, together, the first active (`docs/library.md`, One
/// photo), by any route: File › Open…, a drop, Open With, a double-click, the command line.
/// No folder is listed, nothing enters the recents or what was open last, and the
/// Browser holds just them; nothing is written but their edits, once something in one
/// changes. The session is told them, `Source::Photos`, so they are its collection for the
/// selection; that closes a folder open, the one the photos came from among them, so
/// folder mode ends. The first photo opens in place of the photo open, the session saving
/// that one's edit as it saves any photo it leaves, at Fit, a way in ([`fit_view`]). No
/// path, nothing.
fn open_alone(
    paths: Vec<PathBuf>,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let Some(first) = paths.first().cloned() else {
        return;
    };
    let source = Source::Photos(paths.clone());
    let alone = send(Command::Library(LibraryCommand::Open(source)));
    mirror.folder.alone(alone, paths);
    fit_view(zoom, send);
    let open = send(Command::Open(first.clone()));
    mirror.opening(first, open, Instant::now());
}

/// Opens the raw at `path`, one of the Browser's, in place of the photo open, as a click
/// in the Browser does: the folder, or the photos alone, stay as they are, and so does the
/// zoom, which the session keeps for the new photo (decision 99). The session saves the
/// open photo's edit first, if anything in it is not on disk yet, and reads the new
/// photo's from beside it.
fn open_listed(path: PathBuf, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    let open = send(Command::Open(path.clone()));
    mirror.opening(path, open, Instant::now());
}

/// Opens the folder at `path` in the library, its photos going into the Browser, a way in:
/// it becomes Collections' root and, once open, the first of the recents. The photo open
/// stays open (`docs/events.md`, The library's events).
fn open_folder(path: PathBuf, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    // Absolute, from the folder the app started in, so the tree's folders are inside it for
    // the library, which lists no relative path; no disk is asked.
    let path = std::path::absolute(&path).unwrap_or(path);
    let source = Source::Folder(path.clone());
    let open = send(Command::Library(LibraryCommand::Open(source)));
    mirror.folder.opening(path, open);
}

/// Shows the folder at `path`, chosen in Collections' tree, in the Browser: the library
/// opens it, and the tree's root, what it has listed and the recents stay as they were
/// (`docs/gui.md`, Collections).
fn choose_folder(path: PathBuf, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    let source = Source::Folder(path.clone());
    let open = send(Command::Library(LibraryCommand::Open(source)));
    mirror.folder.choosing(path, open);
}

/// File › Close: the photo open closed, its edit saved as the session saves any photo it
/// leaves, and the folder open closed, so the Viewer shows where to start; the
/// photos `remembered` this run are forgotten, as what was open last is. Nothing that is
/// not open is closed. Whatever opens next is a way in, at Fit ([`fit_view`]).
fn close(remembered: &mut Remembered, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    *remembered = Remembered::default();
    close_photo(mirror, send);
    if !matches!(mirror.folder.folder, folder::Folder::None) {
        let close = send(Command::Library(LibraryCommand::Close));
        mirror.folder.closing(close);
    }
}

/// The zoom of a way in, Fit, the whole photo centred (`docs/gui.md`, When the room or the
/// photo changes), told to the session before the `Open` of any photo the way in opens,
/// so the session, which takes its commands in order, holds it before that photo can go
/// live and its first frame is fitted whenever its decode ends: the session keeps the view
/// across photos until it is sent another (decision 99), as darktable keeps its zoom from
/// one image to the next and fits as the darkroom is entered (`_dev_change_image`,
/// `enter`). The way in fits whether its photo opens or not: it leaves the collection the
/// zoom was carried in.
fn fit_view(zoom: &mut zoom::Zoomed, send: &mut SendCommand<'_>) {
    *zoom = zoom::Zoomed::FIT;
    send(Command::View(zoom.view()));
}

/// The photo open, or opening, closed with the folder left open: the session saves its
/// edit as it saves any photo it leaves and frees it, and the Tools panel shows no photo.
/// With none, nothing.
fn close_photo(mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    if !matches!(mirror.photo, PhotoState::None) {
        send(Command::Close);
        mirror.closing();
    }
}

/// A click on the Browser's empty space leaves no photo active, so the photo waited for
/// opens no more: what was open last, at the start ([`reopened`]), or the one last active
/// in a folder chosen again ([`Remembered::restore`]). A folder still to be chosen on the
/// way back is chosen all the same.
fn stay_closed(reopening: &mut Option<Reopening>, remembered: &mut Remembered) {
    if let Some(reopening) = reopening {
        reopening.photo = None;
    }
    remembered.waiting = None;
}

/// The photo last active in each folder this run, by the folder's path, kept in memory
/// alone, and the one the folder changed to waits to open once its listing holds it
/// ([`change_folder`]).
#[derive(Debug, Default)]
struct Remembered {
    photos: HashMap<PathBuf, PathBuf>,
    waiting: Option<Waiting>,
}

/// A remembered photo to open once the folder the library command numbered `open` lists
/// it, and how many of that folder's photos have been looked through for it.
#[derive(Debug, PartialEq)]
struct Waiting {
    open: u64,
    photo: PathBuf,
    looked: usize,
}

impl Remembered {
    /// Takes in the photo active now, opening or open, as the last active in the folder
    /// shown where it is one of that folder's.
    fn remember(&mut self, mirror: &Mirror) {
        let (Some(photo), Some(folder)) = (mirror.photo.asked(), mirror.folder.shown()) else {
            return;
        };
        if photo.parent() == Some(folder)
            && self.photos.get(folder).map(PathBuf::as_path) != Some(photo)
        {
            self.photos.insert(folder.to_owned(), photo.to_owned());
        }
    }

    /// Opens the photo waited for once the folder chosen lists it, as a click in the
    /// Browser opens one, unless a photo was asked for meanwhile or another folder is; a
    /// listing that ends without it, or a folder that could not be read, ends the wait.
    fn restore(&mut self, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        let asked = !matches!(mirror.photo, PhotoState::None);
        if mirror.folder.latest() != waiting.open || asked {
            self.waiting = None;
            return;
        }
        match &mirror.folder.folder {
            folder::Folder::Opening { .. } => {}
            folder::Folder::Open(listing) => {
                let name = waiting.photo.file_name();
                if listed_since(listing, &mut waiting.looked, name) {
                    let photo = waiting.photo.clone();
                    let open = send(Command::Open(photo.clone()));
                    mirror.opening(photo, open, Instant::now());
                    self.waiting = None;
                } else if listing.done {
                    self.waiting = None;
                }
            }
            _ => self.waiting = None,
        }
    }
}

/// Whether the photos `listing` has listed since the first `looked` hold the one named
/// `name`, `looked` moved past them: a photo waited for is looked for once in each chunk.
fn listed_since(listing: &folder::Listing, looked: &mut usize, name: Option<&OsStr>) -> bool {
    let new = listing.photos.get(*looked..).unwrap_or_default();
    *looked = listing.photos.len();
    new.iter()
        .any(|photo| Some(OsStr::new(&photo.name)) == name)
}

/// How the active folder changes ([`change_folder`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FolderChange {
    /// A way in ([`open_folder`]): the folder becomes Collections' root.
    WayIn,
    /// A folder chosen in Collections' tree ([`choose_folder`]): the root stays.
    Choose,
}

/// The active folder changes to `path` by `change`, as the person asked: the one place the
/// rule that the photo shown is always one of the active folder's is kept (`docs/gui.md`,
/// Collections). The photo open is closed unless it is one of that folder's; then the photo
/// last active there this run, `remembered`, or else the one what was open last, `last`,
/// records for that folder, opens once the folder lists it, at Fit, a way in
/// ([`fit_view`]). With none, or one gone from it, none is shown. A photo that stays keeps
/// its zoom. File › Open… of a raw and the start's reopening open a photo of their own,
/// and go round it.
fn change_folder(
    path: PathBuf,
    change: FolderChange,
    last: Option<&recents::Last>,
    remembered: &mut Remembered,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    // As the library is asked for it, so it compares with the photo's folder.
    let path = std::path::absolute(&path).unwrap_or(path);
    remembered.remember(mirror);
    let photo = mirror.photo.asked();
    let stays = photo.is_some_and(|photo| photo.parent() == Some(path.as_path()));
    if !stays {
        close_photo(mirror, send);
    }
    let kept = last
        .filter(|last| last.folder.as_deref().unwrap_or(&last.path) == path)
        .and_then(|last| last.photo.as_deref())
        .map(|name| path.join(name));
    let photo = remembered.photos.get(&path).cloned().or(kept);
    match change {
        FolderChange::WayIn => open_folder(path, mirror, send),
        FolderChange::Choose => choose_folder(path, mirror, send),
    }
    remembered.waiting = photo.filter(|_| !stays).map(|photo| Waiting {
        open: mirror.folder.latest(),
        photo,
        looked: 0,
    });
    if !stays {
        fit_view(zoom, send);
    }
}

/// Opens the destination of an import that ended having landed the copies `landed`,
/// whether it finished, stopped or was cancelled, as Collections opens a folder: a way in
/// and a recent, the photo open closed, which saves its edit, and none opened, whatever was
/// last active there. Returns the root and the subfolder to choose once it has opened,
/// over several subfolders, the folders of several days taken; nothing opens where none
/// landed.
fn open_destination(
    landed: &[PathBuf],
    last: Option<&recents::Last>,
    remembered: &mut Remembered,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) -> Option<(PathBuf, PathBuf)> {
    let (root, first) = destination(landed)?;
    close_photo(mirror, send);
    let way_in = FolderChange::WayIn;
    change_folder(root.clone(), way_in, last, remembered, zoom, mirror, send);
    // The new photos' folder: no photo opens there, even one active there this run.
    remembered.waiting = None;
    first.map(|first| (root, first))
}

/// Whether `command`, a job the jobs window starts, lands photos whose destination opens
/// as it ends: Try again on an import.
fn lands(command: &Command, jobs: &jobs::Mirror) -> bool {
    matches!(command, Command::RetryJob { job } if jobs.is_import(*job))
}

/// The subfolder to choose now that the destination `pending` waits for has opened, its
/// root a way in, with its `Opened` and recent of its own; none while it opens, and none
/// for good where something else is open or its opening failed.
fn destination_opened(
    pending: &mut Option<(PathBuf, PathBuf)>,
    mirror: &Mirror,
) -> Option<PathBuf> {
    let (root, _) = pending.as_ref()?;
    match &mirror.folder.folder {
        folder::Folder::Opening { path } if path == root => None,
        folder::Folder::Open(listing) if listing.path == *root => {
            pending.take().map(|(_, first)| first)
        }
        _ => {
            *pending = None;
            None
        }
    }
}

/// Chooses `first`, the first day of an import's destination now open
/// ([`destination_opened`]), as Collections' tree chooses a folder, where no photo opens
/// either, even one active there this run.
fn choose_first_day(
    first: PathBuf,
    last: Option<&recents::Last>,
    remembered: &mut Remembered,
    zoom: &mut zoom::Zoomed,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) {
    let choose = FolderChange::Choose;
    change_folder(first, choose, last, remembered, zoom, mirror, send);
    remembered.waiting = None;
}

/// The folder an import opens as it ends having landed the copies `landed`, and the folder
/// its tree then chooses: their one folder, or over several, their deepest common folder
/// with the first of them chosen. None where none landed.
fn destination(landed: &[PathBuf]) -> Option<(PathBuf, Option<PathBuf>)> {
    let mut folders: Vec<&Path> = landed.iter().filter_map(|copy| copy.parent()).collect();
    folders.sort_unstable();
    folders.dedup();
    let common = import::common(folders.iter().copied())?;
    let chosen = match folders.as_slice() {
        [first, _, ..] if *first != common => Some(first.to_path_buf()),
        _ => None,
    };
    Some((common, chosen))
}

/// Whether each of `paths`, Open Recent's as a menu shows them, can be opened, by place:
/// all but one a check of `recents` found gone. One whose opening failed this run can,
/// which tries again.
fn recent_states(recents: &Recents, paths: &[PathBuf]) -> [Option<bool>; recents::MOST] {
    let mut states = [None; recents::MOST];
    for (state, path) in states.iter_mut().zip(paths) {
        *state = Some(!recents.missing(recents::OpenKind::Folder, path));
    }
    states
}

/// Forgets what was open last where `closed`, the root of the folder File › Close closed,
/// is it: nothing else, so closing a photo opened alone, which has no root, leaves it.
fn forget_last(recents: &mut Recents, closed: Option<&Path>) {
    if closed.is_some() && recents.last().map(|last| last.path.as_path()) == closed {
        recents.set_last(None);
        recents.save();
    }
}

/// The open folder's names, by recent, to tell each from the others: its own name, then
/// the folders it is in, nearest first, as many as it takes for no other recent to have
/// the same, or all it has. A path with no name, a root, is named whole.
fn told_apart(paths: &[&Path]) -> Vec<Vec<String>> {
    let names: Vec<Vec<String>> = paths
        .iter()
        .map(|path| {
            let names: Vec<String> = path
                .components()
                .rev()
                .filter_map(|part| match part {
                    std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect();
            if names.is_empty() {
                vec![path.display().to_string()]
            } else {
                names
            }
        })
        .collect();
    let first = |names: &[String], n: usize| names[..n.min(names.len())].to_vec();
    names
        .iter()
        .enumerate()
        .map(|(i, own)| {
            let shared = |n: usize| {
                names
                    .iter()
                    .enumerate()
                    .any(|(j, other)| j != i && first(other, n) == first(own, n))
            };
            let n = (1..=own.len()).find(|n| !shared(*n)).unwrap_or(own.len());
            first(own, n)
        })
        .collect()
}

/// What was open last, reopening at the start: the library command followed, its root, the
/// folder of its tree to choose once the root has opened, the photo to open once its folder
/// lists it, and how many of that folder's photos have been looked through for it.
#[derive(Debug, PartialEq)]
struct Reopening {
    open: u64,
    root: PathBuf,
    folder: Option<PathBuf>,
    photo: Option<PathBuf>,
    looked: usize,
}

/// What the start opens with no path on the command line and no file from the system:
/// where `on` (`library.reopen_last`), what was open last, `last`: its root at once in
/// folder mode, a way in, the folder of its tree once the root has opened, chosen there as
/// a click in the tree chooses it, and its photo once that folder lists it ([`reopened`]).
/// Nothing is asked of the disk here: a folder that is gone fails as its reading does,
/// and one on a slow share says it is being read.
fn reopen(
    last: Option<&recents::Last>,
    on: bool,
    mirror: &mut Mirror,
    send: &mut SendCommand<'_>,
) -> Option<Reopening> {
    let last = last.filter(|_| on)?;
    match last.kind {
        recents::OpenKind::Folder => open_folder(last.path.clone(), mirror, send),
    }
    let folder = last.folder.clone().filter(|folder| *folder != last.path);
    let active = folder.as_deref().unwrap_or(&last.path);
    Some(Reopening {
        open: mirror.folder.latest(),
        root: last.path.clone(),
        photo: last.photo.as_ref().map(|name| active.join(name)),
        folder,
        looked: 0,
    })
}

/// Follows what was open last as it reopens, after the events of a frame. Once the root
/// has opened, the folder of its tree is chosen; once the folder followed lists the photo,
/// it opens, if no photo has been asked for meanwhile. A root that could not be read, or
/// whose reading was cancelled, is closed, so the Viewer says nothing is open, its
/// recent marked; a folder of its tree that could not be is left for the root, chosen
/// again. It ends there, and as another folder is asked for, or the listing ends without
/// the photo.
fn reopened(reopening: &mut Option<Reopening>, mirror: &mut Mirror, send: &mut SendCommand<'_>) {
    let Some(asked) = reopening else {
        return;
    };
    if mirror.folder.latest() != asked.open {
        *reopening = None;
        return;
    }
    match &mirror.folder.folder {
        folder::Folder::Opening { .. } => {}
        folder::Folder::Open(_) if asked.folder.is_some() => {
            let folder = asked.folder.take().unwrap_or_default();
            choose_folder(folder, mirror, send);
            asked.open = mirror.folder.latest();
            asked.looked = 0;
        }
        folder::Folder::Open(listing) => {
            let none_asked = matches!(mirror.photo, PhotoState::None);
            let name = asked.photo.as_deref().and_then(Path::file_name);
            let listed = listed_since(listing, &mut asked.looked, name);
            let waits = name.is_some() && !listing.done;
            match asked.photo.take() {
                // Opened as it is, in the folder shown: no way in, so the tree keeps its root.
                Some(photo) if listed && none_asked => {
                    let open = send(Command::Open(photo.clone()));
                    mirror.opening(photo, open, Instant::now());
                    *reopening = None;
                }
                photo if none_asked && waits => asked.photo = photo,
                _ => *reopening = None,
            }
        }
        folder::Folder::Failed { path, .. } if *path != asked.root => {
            let root = asked.root.clone();
            choose_folder(root, mirror, send);
            *reopening = None;
        }
        folder::Folder::Failed { .. } => {
            let close = send(Command::Library(LibraryCommand::Close));
            mirror.folder.closing(close);
            *reopening = None;
        }
        folder::Folder::None | folder::Folder::Alone { .. } => *reopening = None,
    }
}

/// What was open last, as the app ends with `mirror` and the photo `waiting` for its
/// folder's listing ([`at_exit`]); while it still reopens, `reopening`, as it was, so
/// quitting early drops none of it.
fn keep_at_exit(
    recents: &mut Recents,
    reopening: Option<&Reopening>,
    waiting: Option<&Waiting>,
    mirror: &Mirror,
) {
    if reopening.is_none()
        && let Some(last) = recents.last().cloned()
    {
        recents.set_last(Some(at_exit(last, waiting, mirror)));
    }
}

/// What was open last, `last`, as the app ends with `mirror`: where its root is still the
/// tree's, the folder active in it where that is another, and the photo active there,
/// opening or open but never one whose open failed, or else the one `waiting` for that
/// folder's listing; else `last` as it was, so a photo opened alone, or another folder,
/// leaves it.
fn at_exit(last: recents::Last, waiting: Option<&Waiting>, mirror: &Mirror) -> recents::Last {
    if mirror.folder.root() != Some(last.path.as_path()) {
        return last;
    }
    let active = mirror.folder.shown().map(Path::to_owned);
    let waited = waiting
        .filter(|waiting| waiting.open == mirror.folder.latest())
        .map(|waiting| waiting.photo.as_path());
    let photo = mirror.photo.asked().or(waited);
    let photo = photo.filter(|photo| photo.parent() == active.as_deref());
    let name = photo.and_then(Path::file_name);
    recents::Last {
        folder: active.filter(|active| *active != last.path),
        photo: name.map(|name| name.to_string_lossy().into_owned()),
        ..last
    }
}

/// What an open dialog's answer or a drop opens, or the path it refuses and why.
type Opening = Result<Opens, (PathBuf, dropped::Refusal)>;

/// What `chosen`, an open dialog's answer, opens: for Open…, what a drop of the files
/// chosen would, told by their names (`dropped::chosen`), so a library's file or another
/// typed into the dialog is refused as a drop of it is; the folder chosen; for Locate…,
/// the folder chosen, which the missing recent now points to. None for an answer with no
/// path.
fn answered(shell: &mut Shell, chosen: dialogs::Chosen) -> Option<Opening> {
    let dialogs::Chosen { pick, paths } = chosen;
    match pick {
        // The Export tool's, which opens nothing ([`App::export_destination`]).
        dialogs::Pick::Destination(_) | dialogs::Pick::ImportFolder => None,
        dialogs::Pick::Files => dropped::chosen(&paths).map(dropped_opens),
        dialogs::Pick::Folder => paths.into_iter().next().map(|p| Ok(Opens::Folder(p))),
        dialogs::Pick::Locate(from) => {
            let to = paths.into_iter().next()?;
            Some(Ok(Opens::Folder(shell.located(&from, to))))
        }
    }
}

/// What a drop opens: the folder, or the raws alone, together, the first active; or the
/// first path, with why nothing opens.
fn dropped_opens(dropped: dropped::Dropped) -> Opening {
    match dropped {
        dropped::Dropped::Folder(path) => Ok(Opens::Folder(path)),
        dropped::Dropped::Raws { first, others } => Ok(Opens::Photos(
            std::iter::once(first).chain(others).collect(),
        )),
        dropped::Dropped::Refused { path, why } => Err((path, why)),
    }
}

/// Runs `id` if it can run where it is in `state`, with the dialogs as the app has them,
/// and returns its command for the session. Close Window closes the key window: a dialog's
/// own, Settings' on the Mac, else the main window. Quit, and Close Window on the main
/// window, close the dialog open first, as its Cancel, and leave once it has gone
/// ([`take_dialogs`]). Settings asked for goes to the dialog host, which opens it in its
/// platform's form, or brings its modeless window to the front. View ›
/// Jobs opens the jobs window with `jobs`, the rows as they stand, or brings it to the
/// front, as the spinner's click does.
#[allow(clippy::too_many_arguments)]
fn run_action(
    shell: &mut Shell,
    dialogs: &mut dialog_host::AppDialogs,
    keeper: &Keeper,
    jobs: &[apertrust_ui::components::Job],
    shown: (&storage::View, &hardware::Running),
    id: ActionId,
    state: &State,
    ctx: &egui::Context,
    regions: &[egui::Rect],
    may_leave: &mut dyn FnMut() -> bool,
) -> Option<Command> {
    let enabled = actions::action(id).is_some_and(|a| a.enabled(state));
    // Under an alert the host draws, Close Window does nothing, as Quit does
    // (`AppDialogs::quit`): the alert is the person's to answer, and a dialog under it stays.
    if id == ActionId::CLOSE_WINDOW && dialogs.alert_shown() {
        return None;
    }
    // A dialog's own window with the focus closes, a task window's among them; else a task
    // inside the main window does, as the shell runs it (decision 114).
    let inside = shell.inside.is_some();
    let dialog_focused = dialogs.shown().is_some_and(|shown| shown.focused);
    if id == ActionId::CLOSE_WINDOW && enabled && state.dialog_window && (dialog_focused || !inside)
    {
        dialogs.close();
        return None;
    }
    let leaves = id == ActionId::QUIT || (id == ActionId::CLOSE_WINDOW && !inside);
    // The customise mode cancelled before anything may hold the leaving, so a refused Quit
    // leaves no draft for Done to write.
    if leaves && enabled {
        shell.finish_customising(false, ctx);
    }
    if leaves && enabled && !dialogs.quit() {
        return None;
    }
    // With a job the user started running, leaving asks first (`alerts::Guard`).
    if leaves && enabled && !may_leave() {
        return None;
    }
    let command = shell.run(id, state, ctx, regions);
    if std::mem::take(&mut shell.settings) {
        let close = ctx.os() != OperatingSystem::Mac;
        let (storage, hardware) = shown;
        let settings = settings_dialog::Settings::new(keeper, close)
            .with_storage(storage.clone())
            .with_hardware(hardware.clone());
        dialogs.open(settings, shell.settings_window.position, ctx);
    }
    if std::mem::take(&mut shell.show_jobs) {
        let (show, place) = (jobs::Show::Front, shell.jobs_window.position);
        jobs::refresh(jobs, Vec::new(), dialogs, show, place, ctx);
    }
    command
}

/// What the dialogs bring before each of the main window's frames, `ctx`'s, as
/// `App::logic` takes it: what the user changed in Settings, for the keeper to keep and
/// the shell to show (`Taken::settings`), and where Settings' window was left, kept for
/// next time; the app's keys pressed in a dialog's own window, the actions
/// they ask for that can run in `state`, the app's with the dialog open (`Taken::actions`);
/// what a task window asked (`Taken::tasks`); the main window's close, from its close
/// button, held for the dialog open ([`hold_close`]); and the focus back from a dialog gone.
fn take_dialogs(
    shell: &mut Shell,
    dialogs: &mut dialog_host::AppDialogs,
    state: &State,
    ctx: &egui::Context,
) -> Taken {
    let mut jobs = Vec::new();
    let mut log = Vec::new();
    let mut actions = Vec::new();
    let mut settings = Vec::new();
    let mut storage = Vec::new();
    let mut presets = Vec::new();
    let mut styles = Vec::new();
    let mut renamed = Vec::new();
    let mut tasks = Vec::new();
    for output in dialogs.outputs() {
        match output {
            dialog_host::Output::Keys(keys) => actions.extend(actions::read_from_dialog(
                &keys.events,
                keys.focus,
                keys.os,
                &shell.keymap,
                state,
            )),
            dialog_host::Output::Settings(change) => settings.push(change),
            dialog_host::Output::Storage(asked) => storage.push(asked),
            // Settings' Restart now: the registry's action, run as the keys' are.
            dialog_host::Output::Restart => actions.push(ActionId::RESTART),
            dialog_host::Output::Placed(place) => shell.settings_window.position = Some(place),
            dialog_host::Output::JobsPlaced(place) => shell.jobs_window.position = Some(place),
            dialog_host::Output::Jobs(action) => jobs.push(action),
            dialog_host::Output::LogPlaced(place) => shell.log.window.position = Some(place),
            // Kept in whole points, as the schema has it.
            dialog_host::Output::LogSized(size) => {
                shell.log.window.size = Some([size.x.round(), size.y.round()]);
            }
            dialog_host::Output::Log(asked) => log.push(asked),
            dialog_host::Output::Preset(asked) => presets.push(asked),
            dialog_host::Output::Style(asked) => styles.push(asked),
            dialog_host::Output::StyleRename {
                from,
                file,
                to,
                copy,
            } => renamed.push((from, file, to, copy)),
            dialog_host::Output::Task(task, asked) => tasks.push((task, asked)),
        }
    }
    let held = hold_close(ctx, dialogs);
    // A dialog closed as a task opens inside the main window, the Mac's Settings, gives no
    // focus back: the task keeps it.
    let gone = dialogs.frame(ctx, shell.inside.is_none());
    Taken {
        quit: held || gone,
        settings,
        storage,
        jobs,
        log,
        presets,
        styles,
        renamed,
        tasks,
        actions,
    }
}

/// Before Quit runs: hands the shell's settings to `keeper`, which `on_exit` flushes. The
/// windows closed for Quit report where they were left only as they go, so their places
/// (Settings', the jobs window's) are in the shell by now and in the file only if the
/// keeper has them before the app leaves, whether or not a frame still follows.
/// The window's size and place are kept only where they are the main window's own
/// (`placed`), as [`keep`] keeps them.
fn settle(quit: bool, placed: bool, shell: &mut Shell, keeper: &mut Keeper, ctx: &egui::Context) {
    if quit {
        keep(shell, keeper, ctx, placed);
    }
}

/// What the dialogs brought before a frame ([`take_dialogs`]).
struct Taken {
    /// Whether Quit is to run now: to close the dialog before the main window, or because
    /// the dialog Quit was held for has gone.
    quit: bool,
    /// What the user changed in Settings, in order, for the keeper to keep and the shell
    /// to show ([`apply_settings`]).
    settings: Vec<settings_dialog::Change>,
    /// What Settings › Storage asked, in order, after the settings changed with it.
    storage: Vec<storage::Asked>,
    /// What was pressed in the jobs window, in order.
    jobs: Vec<apertrust_ui::components::ActivityAction>,
    /// What the log window asked, in order.
    log: Vec<log_window::Asked>,
    /// What Save as Preset… and Rename… asked, in order.
    presets: Vec<presets::Asked>,
    /// What Create a Style… asked, in order.
    styles: Vec<styles::Asked>,
    /// What Rename Style… and Copy to Custom Styles… asked, each style's name, its file, its
    /// new name and whether it was copied, in order.
    renamed: Vec<(String, String, String, bool)>,
    /// What each task window asked, by the task's id, in order (decision 113).
    tasks: Vec<(&'static str, task::Asked)>,
    /// The actions the app's keys asked for in a dialog's own window, in order.
    actions: Vec<ActionId>,
}

/// The action that runs for `id`: for Restart (decision 82), Quit, the restart noted in
/// `restart`, so it goes through the app's own quit path, the dialog open closed as its
/// Cancel and the quit alert asked where a job runs, and Quit's own runs of itself later on
/// that path, once the dialog has gone or the jobs have ended, keep it; `main` starts the
/// app again once it has ended. Where the app to start cannot be found, nothing runs, and
/// the error says why. Any other as it is.
fn quit_to_restart(id: ActionId, restart: &mut restart::Restart) -> std::io::Result<ActionId> {
    if id != ActionId::RESTART {
        return Ok(id);
    }
    restart.ask(true)?;
    Ok(ActionId::QUIT)
}

/// Whether `id` runs now, while the open dialog asks (`asking`) or not: every action but
/// Quit, which waits for its answer (`held`). AppKit's open panel hangs on the main window as
/// a sheet does, and a Quit under it, checked by hand on the M4, took the panel away and
/// left the window open, the app running on; the panel's answer is the person's to give.
fn hold_for_panel(id: ActionId, asking: bool, held: &mut bool) -> bool {
    if id == ActionId::QUIT && asking {
        *held = true;
        return false;
    }
    true
}

/// The actions' availability in `state`, the shell's, with the dialogs beside it: the open
/// dialog while it asks (`asking`), modal to the main window as AppKit's open panel is, a
/// sheet on it; and the host's dialog, `shown`. A modal one rests every action that opens
/// a dialog and the view's keys; a window of its own with the focus, modeless or modal but
/// no sheet, rests the view's keys and the items that act on the main window, and Close
/// Window closes it: Settings' on the Mac, a task window's (decision 113).
fn with_dialogs(mut state: State, asking: bool, shown: Option<dialog_host::Shown>) -> State {
    state.modal |= asking;
    if let Some(shown) = shown {
        state.modal |= shown.modal();
        state.dialog |= shown.modal() || shown.focused;
        state.dialog_window |= shown.focused && shown.form != dialog_host::Form::Sheet;
    }
    state
}

/// Whether Import may open by itself for a card newly in (decision 85): where Import… can
/// run in `state`, no dialog, alert or task up, and no dialog's window `shown`, Settings'
/// on the Mac among them, so it never takes the place of a window the person works in.
/// The jobs and the log windows, beside which Import… opens too, and the start window are
/// no reason: Import opens in a window of its own from it.
fn import_free(state: &State, shown: Option<dialog_host::Shown>) -> bool {
    let import = actions::action(ActionId::IMPORT).is_some_and(|a| a.enabled(state));
    import && shown.is_none()
}

/// What Close Window runs on the main window, where it has the focus, in `state`
/// (`docs/gui.md`, File): on the Mac with something open, Close, the start window taking the
/// main window's place, as the Mac's apps close a document's window and stay; else itself,
/// which ends the app, as Quit does. A dialog's own window with the focus leaves Close
/// disabled, so Close Window closes that window.
fn close_window_runs(os: OperatingSystem, state: &State) -> ActionId {
    let close = actions::action(ActionId::CLOSE).is_some_and(|a| a.enabled(state));
    if os == OperatingSystem::Mac && close {
        ActionId::CLOSE
    } else {
        ActionId::CLOSE_WINDOW
    }
}

/// Hides `ui` and all it holds from screen readers where `hidden`: the Tools panel, the
/// Viewer and the Browser under a task inside the main window, which a reader would
/// otherwise reach under the scrim (decision 114).
fn hide_from_readers(ui: &egui::Ui, hidden: bool) {
    if hidden {
        (ui.ctx()).accesskit_node_builder(ui.unique_id(), |node| node.set_hidden());
    }
}

/// Closes the task inside the main window for a close asked of the window in `input`,
/// taking the close from it (decision 114), but not the close Quit asks for, which still
/// ends the app, nor under a modal dialog or an alert (`held`), which hold the close for
/// Quit to close them first.
fn close_inside_first(
    shell: &mut Shell,
    input: &mut egui::RawInput,
    held: bool,
    ctx: &egui::Context,
) {
    if input.viewport().close_requested()
        && !shell.leaving
        && !held
        && shell.close_inside(ctx)
        && let Some(viewport) = input.viewports.get_mut(&input.viewport_id)
    {
        viewport.events.retain(|e| *e != egui::ViewportEvent::Close);
    }
}

/// What the main window's close button does (`docs/gui.md`, File): on the Mac, nothing under
/// a modal dialog or alert (`modal`), as Close Window rests there; closes the start window
/// where it is `shown`; does what Close does where Close Window would (`closes`); else, and
/// on Windows and Linux, and for the close Quit asked for (`quitting`), it ends the app.
fn close_button(
    os: OperatingSystem,
    quitting: bool,
    shown: bool,
    modal: bool,
    closes: bool,
) -> CloseButton {
    if os != OperatingSystem::Mac || quitting {
        CloseButton::Quit
    } else if modal {
        CloseButton::Rest
    } else if shown {
        CloseButton::HideStart
    } else if closes {
        CloseButton::Close
    } else {
        CloseButton::Quit
    }
}

/// What the main window's close button does ([`close_button`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloseButton {
    Rest,
    HideStart,
    Close,
    Quit,
}

/// What closing the start window does on `os`: on the Mac it hides, the app running on with
/// its menu bar; elsewhere the app leaves, as Quit does.
fn start_closes(os: OperatingSystem) -> StartCloses {
    if os == OperatingSystem::Mac {
        StartCloses::Hide
    } else {
        StartCloses::Quit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartCloses {
    Hide,
    Quit,
}

/// Whether `chosen`, from the Mac's menus with the start window hidden, shows it again: any
/// but those in [`OVER_NO_WINDOW`]. Quit's alert shows it itself, should Quit ask.
fn reveals_for(chosen: &[ActionId]) -> bool {
    chosen.iter().any(|id| !OVER_NO_WINDOW.contains(id))
}

/// What the window does this frame as the start window `shown` (`wanted`), as it is to take
/// the start window's place (`reshape`) or the scale has `changed`: leave full screen, then
/// its maximised state, then take the start window's size, centred where the main window
/// was only as it becomes the start window; nothing otherwise.
fn start_shape(
    wanted: bool,
    reshape: bool,
    changed: bool,
    full_screen: bool,
    maximised: bool,
) -> StartShape {
    if !wanted || !(reshape || changed) {
        StartShape::Keep
    } else if full_screen {
        StartShape::LeaveFullScreen
    } else if maximised {
        StartShape::Unmaximise
    } else {
        StartShape::Resize { centred: reshape }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartShape {
    Keep,
    LeaveFullScreen,
    Unmaximise,
    Resize { centred: bool },
}

/// What a choice in the Mac's menus runs with the start window closed, its window hidden,
/// without showing it again: what opens a window of its own, or leaves, or changes only the
/// recents; and Close Window, the start window being closed already.
const OVER_NO_WINDOW: [ActionId; 6] = [
    ActionId::QUIT,
    ActionId::CLOSE_WINDOW,
    ActionId::SETTINGS,
    ActionId::SHOW_LOG,
    ActionId::SHOW_JOBS,
    ActionId::CLEAR_RECENT,
];

/// The actions' availability, `state`, with the main window as the start window
/// (`docs/gui.md`, The start window): as with a modeless dialog's window with the focus, the
/// view's keys rest and so do the items that act on the main window or its photo, and Close
/// Window closes it, but under a modal dialog or alert over it.
fn in_start(mut state: State) -> State {
    state.dialog = true;
    state.dialog_window |= !state.modal;
    state
}

/// Whether anything is open in `mirror`, a folder or a photo, opening, open or failed.
fn opened(mirror: &Mirror) -> bool {
    !matches!(mirror.folder.folder, folder::Folder::None)
        || !matches!(mirror.photo, PhotoState::None)
}

/// Whether the main window is the start window (`docs/gui.md`, The start window): never
/// while anything is `opened`; with nothing, it stays so once `shown`, and becomes so but
/// while what the system or a drop handed the app is still `looking`, or a modal dialog or
/// alert is over the main window (`modal`), as the refusal of what was handed over is. The
/// main window then shows with nothing open until it is answered: the one time it does.
fn shows_start(opened: bool, looking: bool, modal: bool, shown: bool) -> bool {
    !opened && (shown || !(looking || modal))
}

/// The open photo's edit as Quit finds it: a write under way, which it waits for, or the last
/// write failed, the open photo's or the photo left's, which it asks about.
fn quit_edit(saving: &mirror::Saving) -> alerts::Edit<'_> {
    match saving.failed() {
        _ if saving.writing() => alerts::Edit::Writing,
        Some(why) => alerts::Edit::Failed(why),
        None => alerts::Edit::Saved,
    }
}

/// Whether the main window's close, asked by its close button this frame, is held because a
/// job the user started runs or the edit is not on disk (`holds`): then it is cancelled,
/// for Quit to wait or to ask.
fn hold_close_for_jobs(ctx: &egui::Context, holds: bool) -> bool {
    let held = holds && ctx.input(|i| i.viewport().close_requested());
    if held {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    }
    held
}

/// Whether the main window's close, asked by its close button this frame, is held for the
/// dialog open: then it is cancelled, for Quit to close the dialog first and the window
/// once it has gone, as decision 41 has it.
fn hold_close(ctx: &egui::Context, dialogs: &dialog_host::AppDialogs) -> bool {
    let asked = ctx.input(|i| i.viewport().close_requested());
    let held = asked && dialogs.shown().is_some();
    if held {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    }
    held
}

/// What the tab shown's sections asked for this frame ([`edit_tab`]).
#[derive(Debug, Default)]
struct EditTab {
    /// Scopes', its header's toggle among them.
    scopes: Vec<scopes::Change>,
    /// The processing tools', their headers' among them, and the page drawer's rows of the
    /// utilities' pages.
    changes: Vec<Change>,
    /// History's list's: a tool opened, a step's menu and the rocker's toggle, which is in
    /// `changes` too.
    history: Vec<history::Action>,
    /// What the utilities' headers asked for beyond their own: History's toggle, and the
    /// registry actions ↺ and ⋯ run.
    pressed: Vec<tools::Pressed>,
    /// The commands the utilities sent, History's `GoTo`.
    commands: Vec<Command>,
}

/// Draws the tools of the tab shown that need the app's own state, Collections and Export,
/// in their place among the tab's tools ([`App::tools_panel`], [`photos_tool`]); the tests
/// that draw no such tool pass one that draws nothing.
type Others<'o> = dyn FnMut(&mut egui::Ui, &'static str, &mut utility::Context<'_>) + 'o;

/// The tab shown's sections as the mirror's photo has them (`docs/gui.md`, The Tools
/// panel), the workspace's layout giving the tools and their order (decision 96): the open
/// photo's values and Scopes; from the moment another is asked for until its values
/// arrive, the photo left's values and Scopes with no graph; within `mirror::HELD_PLAIN`
/// of a switch, the values shown, the photo left's or the next photo's before it is live,
/// drawn as a live photo's, each processing tool's section taking no input, then
/// disabled; with no photo, every tool at its defaults and Scopes with no graph, all drawn
/// disabled and each open or closed as it was, never a blank panel. Only the open photo's
/// sections send the session anything ([`Mirror::takes_edits`], which [`App::change`]
/// asks); every section opens, closes and changes tab whatever it shows, but a processing
/// tool's within `mirror::HELD_PLAIN` of a switch. History alone in
/// its tab keeps its header at the tab's top, drawn from the mirror's history, Original
/// alone and disabled while it has none. The utilities are drawn through their
/// `UtilityTool`s with `settings`, every header from its declaration, its buttons and ⋯'s
/// items enabled as `state` says (decision 93); Collections and Export by `others`.
#[expect(
    clippy::too_many_arguments,
    reason = "the app's own state for the Tools panel, each part apart"
)]
fn edit_tab(
    ui: &mut egui::Ui,
    shell: &Shell,
    mirror: &Mirror,
    settings: &Settings,
    state: &State,
    panels: &Panels,
    peek: bool,
    others: &mut Others<'_>,
) -> EditTab {
    let shown = mirror.shown();
    // Every control of a photo opening says why it is disabled.
    let words = translator(ui.ctx());
    let mut tab = EditTab::default();
    let mut cx = utility::Context {
        mirror: Some(mirror),
        settings,
        words: &words,
        commands: &mut tab.commands,
    };
    // History alone in its tab, its header staying at the tab's top; found alone by Find
    // Tool…, it is listed as any tool found is.
    if shell.find.is_none() && shell.shown_tab().is_some_and(history_alone) {
        let mut history = history::HistoryTool { alone: true };
        let definition = &history::declared().tool;
        let head = shell.head(ui.ctx(), definition, state, peek);
        let head = tools::Head {
            // ⋯ opens while there is a history, or the layout's items are in it.
            enabled: mirror.history.is_some() || head.layout.is_some(),
            photo: mirror.photo.open(),
            ..head
        };
        let resettable = utility::resettable(definition, state);
        let rows = |ui: &mut egui::Ui| utility::rows(ui, &mut history, &mut cx);
        let below = |ui: &mut egui::Ui| space_menu(ui, shell);
        let (pressed, (changes, actions)) = history::tab(ui, head, resettable, rows, below);
        tab.pressed = pressed;
        tab.changes = changes;
        tab.history = actions;
        tab.changes.extend(rocker_toggles(&tab.history));
        return tab;
    }
    // The values shown just after a switch: drawn as a live photo's, saying nothing new,
    // each processing tool taking no input ([`panel_body`]).
    let inert = mirror.inert();
    let shown = inert.unwrap_or(shown);
    let opening = controls_opening(mirror, &words).filter(|_| inert.is_none());
    // A tool's picker is pressed only on the open photo once live, and never on one
    // open for viewing only, whose notice says why.
    let view_only = view_only_words(mirror, &words);
    let gone = |path: &str| shell.references.gone(path);
    let pickers = tools::Pickers {
        drawn: tools::PICKING,
        on: mirror.pickers.active(),
        enabled: shown.editable(),
        why: opening.as_deref().or(view_only.as_deref()),
        settings: &shell.tool_settings,
        picked: &mirror.picked,
        photo: mirror.photo.asked(),
        gone: &gone,
    };
    let drawn = panel_body(
        ui,
        shell,
        &mut cx,
        state,
        panels,
        peek,
        shown.editable(),
        opening.as_deref(),
        &pickers,
        others,
    );
    (tab.scopes, tab.changes, tab.pressed, tab.history) = drawn;
    tab.changes.extend(rocker_toggles(&tab.history));
    tab
}

/// The History tab's rocker's toggles among `actions` (decision 115), each the change its
/// tool's rocker makes, `Enable`, so [`App::change`] sends it, shows it at once and says it
/// as it does the rocker's.
fn rocker_toggles(actions: &[history::Action]) -> impl Iterator<Item = Change> + '_ {
    actions.iter().filter_map(|action| match *action {
        history::Action::Enable { tool, on } => Some(Change::Enable { tool, on }),
        _ => None,
    })
}

/// Over a processing tool's `section`, drawn after it so it is on top: what takes
/// every press, drag and hover there, so no control shows it would act; and a control
/// in it with the keyboard's focus loses it, as a disabled one does, so no key reaches it
/// from the next frame on, and a drag begun in it before the switch ends, so it never goes
/// on into the next photo. It takes no focus, and screen readers have no node for it.
fn inert_over(ui: &mut egui::Ui, section: &egui::Response) {
    let area = section.rect;
    let_go_of_input(ui, area);
    let sense = egui::Sense::CLICK | egui::Sense::DRAG;
    ui.interact(
        area.intersect(ui.clip_rect()),
        section.id.with("inert"),
        sense,
    );
}

/// A control in `area` that has the keyboard's focus loses it, what a value field holds
/// typed dropped as Escape drops it, and one dragged stops.
fn let_go_of_input(ui: &egui::Ui, area: egui::Rect) {
    let ctx = ui.ctx();
    let inside = |id| {
        let inside = |response: egui::Response| {
            response.layer_id == ui.layer_id() && area.intersects(response.rect)
        };
        ctx.read_response(id).is_some_and(inside)
    };
    if let Some(focused) = ctx.memory(|memory| memory.focused())
        && inside(focused)
    {
        components::ValueField::forget(ctx, focused);
        ctx.memory_mut(|memory| memory.surrender_focus(focused));
    }
    if ctx.dragged_id().is_some_and(inside) {
        ctx.stop_dragging();
    }
}

/// A drag under way ends where the open photo's number, `open`, is not the one the last
/// frame saw, `seen`, which it then becomes. The plain phase ends a drag in a processing
/// tool's section ([`inert_over`]), but where the next photo is live in the drain after
/// the switch no frame draws that phase, and the rest of the gesture would set its control
/// on the next photo. Called between frames, from [`eframe::App::raw_input_hook`]: egui
/// reports a drag stopped during a frame as `drag_stopped` in it, on which a slider sets
/// the value under the pointer, as for a drag let go. While the Toolbar is customised,
/// whose drags edit no photo, a drag is left to end as it would (`customising`).
fn let_go_on_switch(
    ctx: &egui::Context,
    open: Option<u64>,
    seen: &mut Option<u64>,
    customising: bool,
) {
    if std::mem::replace(seen, open) != open && !customising {
        ctx.stop_dragging();
    }
}

/// What every control of a photo still opening says it waits for: "Opening IMG_2041…".
pub(crate) fn controls_opening(mirror: &Mirror, words: &Translator) -> Option<String> {
    mirror.opening_name().map(|name| {
        let mut args = apertrust_ui::i18n::Args::new();
        args.set(
            "name",
            Path::new(&name)
                .file_stem()
                .map_or(name.clone(), |stem| stem.to_string_lossy().into_owned()),
        );
        words.text_with("controls-opening", Some(&args))
    })
}

/// Why the photo open takes no edit, where it is open for viewing only: its notice.
fn view_only_words(mirror: &Mirror, words: &Translator) -> Option<String> {
    match &mirror.photo {
        PhotoState::Open(photo) => (photo.view_only.as_ref()).map(|v| view_only_notice(words, v)),
        _ => None,
    }
}

/// The name `tab` shows, in the interface's language: a tab a build knows by its message,
/// one of a person's own as its file writes it.
fn tab_name(ctx: &egui::Context, tab: &layout::Tab) -> String {
    match &tab.title {
        layout::Title::Message(message) => tr(ctx, message),
        layout::Title::Own(title) => title.clone(),
    }
}

/// What the dot on the Tools panel's ⋮ says while the hidden processing tools `changing`
/// change the photo, in the interface's language: "Hidden tools change this photo:
/// Exposure, Vignetting" (decision 96).
fn hidden_change(ctx: &egui::Context, changing: &[&'static str]) -> String {
    let words = translator(ctx);
    let names: Vec<String> = changing
        .iter()
        .map(|tool| words.text(&apertrust_tools::messages::title(tool)))
        .collect();
    let mut args = apertrust_ui::i18n::Args::new();
    // A comma between the names, as each of the four languages writes a list.
    args.set("tools", names.join(", "));
    words.text_with("tools-panel-hidden-change", Some(&args))
}

/// Whether something other than Find Tool…'s field has the keys this frame, so Escape is
/// its own (decision 96): an open list or menu, a text field below the field, a value
/// field in a tool found, or a widget outside the Tools panel, `panel`, as a tool found's
/// picker on the photo, so the search stays open while that tool is used.
fn inner_keys(ctx: &egui::Context, panel: egui::Rect) -> bool {
    let field = components::FindBar::field_id();
    let focused = ctx.memory(|m| m.focused());
    let outside = focused
        .filter(|id| *id != field)
        .and_then(|id| ctx.read_response(id))
        .is_some_and(|widget| !panel.contains_rect(widget.rect));
    let text = ctx.text_edit_focused() && focused != Some(field);
    popup::any_open(ctx) || text || outside
}

/// Whether `tab` holds History alone, which draws its header at the tab's top
/// ([`history::tab`]), as the Default workspace's History tab does.
fn history_alone(tab: &layout::Tab) -> bool {
    only_history(&tab.pinned, &tab.order)
}

/// Whether a tab's two lists hold History and nothing else, pinned or not.
fn only_history(pinned: &[&str], order: &[&str]) -> bool {
    let mut tools = pinned.iter().chain(order);
    tools.next().is_some_and(|id| *id == history::ID) && tools.next().is_none()
}

/// How the Photos tab shows the Export tool: its header, the shell's, what the tool is
/// told each frame, and whether Export… asked for it to be scrolled into view.
#[derive(Debug)]
struct ExportShown {
    head: tools::Head,
    shown: export::Shown,
    reveal: bool,
}

/// What the shell gives the Photos tab's own tools ([`photos_tool`]): Collections' place in
/// the workspace's layout, the rest of its header its own, and the Export tool, taken as
/// it is drawn.
#[derive(Debug, Default)]
struct PhotosShown {
    /// What the layout gives Collections' header, where it is and ⋯'s layout items
    /// (`Shell::layout_head`), the rest of its header its own.
    collections: tools::Head,
    /// The Styles tool's header, where the tab shown holds it.
    styles: Option<tools::Head>,
    /// The Metadata tool's header, where the tab shown holds it.
    metadata: Option<tools::Head>,
    /// The Info tool's, where the tab shown holds it.
    info: Option<tools::Head>,
    export: Option<ExportShown>,
}

/// The Photos tab's utilities [`photos_tool`] draws, as the frame gives them.
struct PhotosTools<'t, 'a> {
    collections: &'t mut library::Collections<'a>,
    styles: &'t mut styles::tool::StylesTool<'a>,
    metadata: &'t mut metadata::Metadata,
    export: &'t mut export::Export,
}

/// The actions that change the photos the Metadata tool describes, or leave them with the
/// window, before which a field's draft is sent to the photos it began on; Open Recent's
/// too.
const LEAVES_PHOTOS: [ActionId; 10] = [
    ActionId::QUIT,
    ActionId::CLOSE_WINDOW,
    ActionId::NEXT_PHOTO,
    ActionId::PREVIOUS_PHOTO,
    ActionId::SELECT_ALL,
    ActionId::SELECT_NONE,
    ActionId::INVERT_SELECTION,
    ActionId::SELECT_UNEDITED,
    ActionId::PREVIOUS_SELECTION,
    ActionId::CLOSE,
];

/// What Collections and Export asked for, drawn in the tab shown ([`photos_tool`]).
#[derive(Debug, Default)]
struct PhotosDrawn {
    /// Collections' own.
    actions: Vec<library::Action>,
    /// The registry actions Collections' header ran.
    run: Vec<ActionId>,
    /// The page drawer's rows of Collections' page.
    changes: Vec<Change>,
    /// Export's.
    export: export::Drawn,
    /// Whether Export was drawn.
    exported: bool,
    /// Where Collections lives while Find Tool… lists it, which its header says.
    found: Option<tools::Found>,
    /// What the Styles tool asked for, its page's and its header's own.
    styles: Vec<styles::tool::Action>,
    /// Whether the Styles tool's header was toggled.
    styles_toggle: bool,
    /// Whether the Metadata tool's header was toggled, the item of its presets chosen, and
    /// the text one of its own ⋯ items copies.
    metadata_toggle: bool,
    metadata_preset: Option<presets::Item>,
    copied: Option<String>,
    /// Whether the Metadata tool's Clear Metadata Fields… was chosen.
    metadata_clear: bool,
    /// Whether the Metadata tool was drawn, which asks for several photos' summary.
    metadata_drawn: bool,
    /// Whether the Info tool's header was toggled, and its Show in Metadata chosen; what
    /// its Copy Information copies goes into `copied`.
    info_toggle: bool,
    show_metadata: bool,
}

/// Routes the change of a utility's setting row, `key` in full set to `value` (decision
/// 93): to the utility that keeps it, and from it to the shell's settings, which the store
/// keeps, never to the tools' settings or the session, which takes them with the command
/// that uses them, as Export's with an export. A key `--conf` gives for this run
/// (`overridden`) is refused, so the tool and its export keep the store's value. Export's
/// alone keeps settings yet: another utility's change is a bug, dropped.
fn utility_setting(
    tool: &str,
    key: &str,
    value: &ControlValue,
    export: &mut export::Export,
    shell: &mut export::Values,
    overridden: impl Fn(&str) -> bool,
) {
    if tool != export::ID {
        debug_assert!(false, "{tool} keeps no setting of its own yet: {key}");
        tracing::warn!(target: "settings", "{tool}: {key} dropped, the utility keeps none");
        return;
    }
    if overridden(key) {
        tracing::debug!(target: "settings", "{key}: given by --conf for this run, kept as it is");
        return;
    }
    export.set(key, value);
    *shell = export.values().clone();
}

/// Draws `id`, Collections or the Export tool, where the tab shown holds it: Collections
/// through its `UtilityTool`, its header from its declaration with its own ⋯ items, placed
/// in the layout as `shown` says, and Export as `shown` has it, taken as it is drawn,
/// scrolled into view and its button focused where Export… asked. What either asked for goes into `out`.
fn photos_tool(
    ui: &mut egui::Ui,
    id: &str,
    cx: &mut utility::Context<'_>,
    tools: PhotosTools<'_, '_>,
    shown: &mut PhotosShown,
    out: &mut PhotosDrawn,
) {
    let PhotosTools {
        collections,
        styles,
        metadata,
        export,
    } = tools;
    if id == metadata::ID
        && let Some(head) = shown.metadata.take()
    {
        metadata_section(ui, metadata, cx, head, out);
    } else if id == info::ID
        && let Some(head) = shown.info.take()
    {
        info_section(ui, cx, head, out);
    } else if id == styles::tool::ID
        && let Some(head) = shown.styles.take()
    {
        let section = utility::section(ui, styles, cx, head, false);
        for pressed in &section.pressed {
            match pressed {
                tools::Pressed::Run(id) => out.run.push(*id),
                tools::Pressed::Toggle => out.styles_toggle = true,
                pressed => out.styles.extend(styles::tool::pressed(pressed)),
            }
        }
        out.styles.extend(section.actions);
        out.changes.extend(section.changes);
    } else if id == library::ID {
        // The active photo's open, so a ⋯ choice made before another photo opened is
        // dropped, never run on the new photo's folder.
        let layout = std::mem::take(&mut shown.collections);
        let head = tools::Head {
            photo: cx.mirror().photo.open(),
            found: out.found.clone(),
            ..library::head(ui, collections)
        }
        .with_layout(layout);
        let section = utility::section(ui, collections, cx, head, false);
        for pressed in &section.pressed {
            match pressed {
                tools::Pressed::Run(id) => out.run.push(*id),
                pressed => out.actions.extend(library::pressed(collections, pressed)),
            }
        }
        out.actions.extend(section.actions);
        out.changes.extend(section.changes);
    } else if id == export::ID
        && let Some(shown) = shown.export.take()
    {
        // Export… revealed it: its button takes the focus, which Esc gives back.
        if shown.reveal {
            export.reveal(ui.ctx());
        }
        let tool = ui.push_id(export::ID, |ui| {
            export.show(ui, shown.head, &shown.shown, cx)
        });
        // The section Export… asked for, its header at the top.
        if shown.reveal {
            ui.scroll_to_rect(tool.response.rect, Some(egui::Align::TOP));
        }
        out.export = tool.inner;
        out.exported = true;
    }
}

/// Draws the Metadata tool's section with `head`, what it asked for going into `out`: its
/// header's registry actions, its toggle, the preset chosen, the text ⋯ copies, and Open
/// This Folder's action.
fn metadata_section(
    ui: &mut egui::Ui,
    metadata: &mut metadata::Metadata,
    cx: &mut utility::Context<'_>,
    head: tools::Head,
    out: &mut PhotosDrawn,
) {
    out.metadata_drawn = true;
    // Closed with a field still being edited, as a reveal of another tool in its tab
    // closes it (`Shell::reveal_in`), the field is no longer drawn to see its focus leave:
    // its draft goes to its photos as that would send it (decision 110).
    if !head.open {
        cx.commands.extend(metadata.drafts(ui.ctx(), cx.words));
    }
    let section = utility::section(ui, metadata, cx, head, false);
    for pressed in &section.pressed {
        match pressed {
            tools::Pressed::Run(id) => out.run.push(*id),
            tools::Pressed::Toggle => out.metadata_toggle = true,
            tools::Pressed::Preset(id) => out.metadata_preset = presets::Item::of(id),
            tools::Pressed::Own(id) if id == metadata::CLEAR_FIELDS => out.metadata_clear = true,
            tools::Pressed::Own(id) => out.copied = metadata.copied(id, cx),
            _ => {}
        }
    }
    out.actions.extend(section.actions);
    out.changes.extend(section.changes);
    // Rating's stars and the labels' dots run the rating's actions, as the keys do.
    out.run.extend(metadata.take_ran());
}

/// Draws the Info tool's section with `head`, what it asked for going into `out`: its
/// header's registry actions, its toggle, what Copy Information copies and Show in Metadata.
fn info_section(
    ui: &mut egui::Ui,
    cx: &mut utility::Context<'_>,
    head: tools::Head,
    out: &mut PhotosDrawn,
) {
    let section = utility::section(ui, &mut info::Info, cx, head, false);
    for pressed in &section.pressed {
        match pressed {
            tools::Pressed::Run(id) => out.run.push(*id),
            tools::Pressed::Toggle => out.info_toggle = true,
            tools::Pressed::Own(id) if id == info::COPY_INFORMATION => {
                let photo = metadata::active_photo(cx.mirror());
                out.copied = photo.map(|photo| info::Card::of(photo, cx.words).copied);
            }
            tools::Pressed::Own(id) if id == info::SHOW_IN_METADATA => out.show_metadata = true,
            _ => {}
        }
    }
    out.changes.extend(section.changes);
}

/// What the tab shown's sections asked for, as [`panel_body`] returns it: Scopes', the
/// tools' and the page drawer's rows', the utilities' headers' beyond their own, and
/// History's list's.
type Body = (
    Vec<scopes::Change>,
    Vec<Change>,
    Vec<tools::Pressed>,
    Vec<history::Action>,
);

/// `id`'s declaration, a processing tool's or a utility's.
fn declaration(id: &str) -> Option<&'static ToolDefinition> {
    let processing = (apertrust_tools::TOOLS.iter()).map(|tool| &tool.definition().tool);
    let utilities = (apertrust_tools::utility::UTILITIES.iter()).map(|utility| &utility.tool);
    processing.chain(utilities).find(|tool| tool.id == id)
}

/// The Tools panel's sections under its tab bar, the tab shown's tools as the workspace
/// lays them out (decision 96): its pinned tools over the band, then the rest, each drawn
/// by its id: Scopes through its `UtilityTool`, its graph from what `cx`'s mirror
/// measured, drawn disabled unless a photo is shown; History as a section; Collections and
/// Export by `others`; and the processing tools among the mirror's, drawn from their
/// definitions with the mirror's values. Each section open as the shell keeps it, peeking
/// while `peek` holds, its header's buttons and ⋯ enabled as `state` says, its reset
/// disabled unless `editable`, and its colour pickers as `pickers` says; the section a
/// History line opened scrolled to, and the header a move handed the focus to.
#[expect(
    clippy::too_many_arguments,
    reason = "the app's own state for the Tools panel, each part apart"
)]
fn panel_body(
    ui: &mut egui::Ui,
    shell: &Shell,
    cx: &mut utility::Context<'_>,
    state: &State,
    panels: &Panels,
    peek: bool,
    editable: bool,
    opening: Option<&str>,
    pickers: &tools::Pickers,
    others: &mut Others<'_>,
) -> Body {
    let Some(tab) = shell.shown_tab() else {
        return Body::default();
    };
    let mirror = cx.mirror();
    let (tools, values) = (mirror.tools(), &mirror.values);
    let ctx = ui.ctx().clone();
    // What each section asked for, in the order they are drawn, the pinned first.
    let drawn = std::cell::RefCell::new((cx, others, Body::default()));
    let draw = |ui: &mut egui::Ui, id: &'static str| {
        let mut drawn = drawn.borrow_mut();
        let (cx, others, (scopes_asked, changes, pressed, history_asked)) = &mut *drawn;
        let top = ui.cursor().top();
        match id {
            scopes::ID => {
                let mut scopes = scopes::ScopesTool;
                let definition = &scopes.definition().tool;
                let head = shell.head(&ctx, definition, state, peek);
                let drawn = utility::section(ui, &mut scopes, cx, head, false);
                scopes_asked.extend(drawn.actions);
                changes.extend(drawn.changes);
                for header in drawn.pressed {
                    match header {
                        tools::Pressed::Toggle => scopes_asked.push(scopes::Change::Toggle),
                        other => pressed.push(other),
                    }
                }
            }
            history::ID => {
                // Sharing its tab, its end never scrolls the tab ([`history::HistoryTool`]).
                let mut history = history::HistoryTool { alone: false };
                let definition = &history::declared().tool;
                let head = shell.head(&ctx, definition, state, peek);
                let head = tools::Head {
                    // ⋯ opens while there is a history, or the layout's items are in it.
                    enabled: mirror.history.is_some() || head.layout.is_some(),
                    photo: mirror.photo.open(),
                    ..head
                };
                let resettable = utility::resettable(definition, state);
                let drawn = utility::section(ui, &mut history, cx, head, resettable);
                pressed.extend(drawn.pressed);
                changes.extend(drawn.changes);
                history_asked.extend(drawn.actions);
            }
            library::ID | export::ID | styles::tool::ID | metadata::ID | info::ID => {
                others(ui, id, cx);
            }
            _ => {
                let tool = tools.iter().find(|tool| tool.definition().tool.id == id);
                let state_of = values.tools.iter().find(|state| state.tool == id);
                if let (Some(tool), Some(tool_state)) = (tool, state_of) {
                    let head = tools::Head {
                        enabled: true,
                        photo: mirror.photo.open(),
                        ..shell.head(&ctx, &tool.definition().tool, state, peek)
                    };
                    let groups = |group: &str| shell.group_open(id, group);
                    // Each section's widgets in an id of their own, the tool's: two tools'
                    // sliders of one name, as Vignetting's and Soften's Brightness, never
                    // share one.
                    let drawn = ui.push_id(id, |ui| {
                        tools::section(
                            ui, *tool, tool_state, head, panels, &groups, editable, opening,
                            pickers,
                        )
                    });
                    // Just after a switch, drawn as live but taking nothing ([`edit_tab`]),
                    // a header focused before it included.
                    if mirror.inert().is_some() {
                        inert_over(ui, &drawn.response);
                    } else {
                        changes.extend(drawn.inner);
                    }
                }
            }
        }
        // The section revealed, by a History line, View › Collections or Add Tool ▸, its
        // header at the top; Export scrolls itself ([`photos_tool`]).
        if id != export::ID && shell.revealing() && shell.reveal == Some(id) {
            let x = ui.max_rect().x_range();
            let section = egui::Rect::from_x_y_ranges(x, top..=ui.cursor().top());
            ui.scroll_to_rect(section, Some(egui::Align::TOP));
        }
    };
    // The header a move handed the focus to, drawn in `list`, scrolled into view in its
    // list's scroll area, at once, as a screen reader's Scroll Into View is
    // ([`Shell::reveal_header`]).
    let reveal = |ui: &egui::Ui, list: &[&'static str]| {
        let Some((tool, header)) = shell.reveal_header else {
            return;
        };
        if list.contains(&tool)
            && let Some(response) = ui.ctx().read_response(header)
        {
            response.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
    };
    let mut body = PanelBody::new();
    // The tools found scroll apart, so the tab keeps its place for when the search closes.
    if shell.find.is_some() {
        body = body.scroll_id(find::FOUND);
    }
    if !tab.pinned.is_empty() {
        body = body.pinned(|ui| {
            for id in &tab.pinned {
                draw(ui, id);
            }
            reveal(ui, &tab.pinned);
        });
    }
    body.show(ui, |ui| {
        match &shell.find {
            // Nothing listed until something is typed, then what matched, or that nothing did.
            Some(search) if !search.typed() => {
                centred_note(ui, &tr(ui.ctx(), "find-tool-hint"), true);
            }
            Some(search) if tab.order.is_empty() => {
                let mut args = apertrust_ui::i18n::Args::new();
                args.set("text", search.text.trim());
                let says = translator(ui.ctx()).text_with("find-tool-none", Some(&args));
                centred_note(ui, &says, true);
            }
            Some(_) => {}
            None if tab.id == layout::HIDDEN && tab.order.is_empty() => {
                centred_note(ui, &tr(ui.ctx(), "tools-panel-no-hidden"), false);
            }
            None => {}
        }
        for id in &tab.order {
            draw(ui, id);
        }
        reveal(ui, &tab.order);
        space_menu(ui, shell);
    });
    drawn.into_inner().2
}

/// The empty space under the tab's last tool, the rest of `ui`, opening the tab bar's menu
/// for the tab shown on a right-click (decision 96); never Find Tool…'s list's.
fn space_menu(ui: &mut egui::Ui, shell: &Shell) {
    let space = ui.scope_id().with("space below");
    if shell.find.is_none()
        && let Some(at) = components::space_below(ui, space)
    {
        shell.open_tab_menu(ui.ctx(), None, at, None);
    }
}

/// What a tab's body says in place of its tools, centred in `text_secondary` (decision 96):
/// the Hidden tab's where the workspace hides nothing, "No hidden tools in this
/// workspace.", near its top; and Find Tool…'s while nothing is typed or nothing matches,
/// in the `middle` of the body, as the wireframe draws them.
fn centred_note(ui: &mut egui::Ui, says: &str, middle: bool) {
    let t = theme(ui.ctx());
    let text = egui::RichText::new(says)
        .color(t.colors.text_secondary)
        .size(t.text.body);
    let above = if middle {
        // The body's scroll area clips at its viewport, which the note is centred in.
        let font = egui::FontId::proportional(t.text.body);
        let colour = t.colors.text_secondary;
        let width = ui.available_width();
        let height = ui
            .painter()
            .layout(says.to_owned(), font, colour, width)
            .size()
            .y;
        let room = ui.clip_rect().bottom() - ui.cursor().top();
        ((room - height) / 2.0).max(t.spacing.l)
    } else {
        t.spacing.l
    };
    ui.add_space(above);
    ui.vertical_centered(|ui| ui.label(text));
}

/// Prepares `ctx` for the shell before its first frame: its theme, its language and
/// `scale`, with the registry owning every key. The scale is set in egui's options, not
/// with `set_zoom_factor`, which would only apply from the second frame, so the first
/// would be laid out at the wrong scale.
fn prepare(ctx: &egui::Context, shell: &Shell, scale: f32) {
    apertrust_ui::install(ctx, shell.look());
    apertrust_ui::components::set_marker(ctx, shell.marker);
    apertrust_ui::components::set_wheel_scrolls_panel(ctx, shell.wheel_scrolls_panel);
    apertrust_ui::components::set_rating_notes(ctx, shell.rating_notes.clone());
    registry_keys_only(ctx);
    apertrust_ui::set_locale(ctx, shell.locale);
    ctx.options_mut(|o| o.zoom_factor = scale);
}

/// Hands the frame's settings to `keeper`, which writes them once they have stood still,
/// as the workspace's file is once its layout has, and asks for a frame then, should
/// nothing else bring one; keeps the window's size and
/// place, and maximises it once it shows, if it was, only where they are the main window's
/// own (`placed`), never the start window's.
fn keep(shell: &mut Shell, keeper: &mut Keeper, ctx: &egui::Context, placed: bool) {
    if placed {
        shell.maximise(ctx);
        shell.track_window(ctx);
    }
    if let Some(wait) = keeper.frame(Instant::now(), &shell.to_settings(ctx)) {
        ctx.request_repaint_after(wait);
    }
    // The workspace's file, once its layout has stood still, and what its writer found
    // (decision 96).
    shell.follow_files(ctx);
    if let Some(wait) = shell.workspace_files.poll(Instant::now()) {
        ctx.request_repaint_after(wait);
    }
}

/// How long the window must keep its size before the photo is rendered for it again.
const RESIZE_SETTLED: std::time::Duration = std::time::Duration::from_millis(150);

/// The photo area's size for the engine, held while the window resizes. AppKit resizes it
/// step by step through a zoom's animation or a live resize, and eframe draws each step;
/// the engine could not render each step in time, and nobody would see most of them, so
/// the last frame is shown scaled to the coming size until the window has kept its size
/// for [`RESIZE_SETTLED`]. The Tools panel's edge, dragged or held under a key, resizes the
/// photo the same way and is held the same way.
#[derive(Debug, Default)]
struct Bounds {
    /// The size last sent, in physical pixels.
    sent: (u32, u32),
    /// A size held while the window resizes.
    held: Option<(u32, u32)>,
    /// When the window last changed size.
    resized: Option<Instant>,
}

impl Bounds {
    /// The size to send the engine now, if any: `bounds` at once, unless the window has
    /// changed size (`resized`, this frame) within [`RESIZE_SETTLED`] and a size has been
    /// sent before, when it waits.
    fn update(&mut self, bounds: (u32, u32), resized: bool, now: Instant) -> Option<(u32, u32)> {
        if resized {
            self.resized = Some(now);
        }
        if bounds.0 == 0 || bounds.1 == 0 || bounds == self.sent {
            self.held = None;
            return None;
        }
        let settled = self
            .resized
            .is_none_or(|at| now.duration_since(at) >= RESIZE_SETTLED);
        if !settled && self.sent != (0, 0) {
            self.held = Some(bounds);
            return None;
        }
        self.held = None;
        self.sent = bounds;
        Some(bounds)
    }

    /// How long until a held size is due, for a frame then.
    fn wait(&self, now: Instant) -> Option<std::time::Duration> {
        let at = self.resized?;
        self.held
            .map(|_| RESIZE_SETTLED.saturating_sub(now.duration_since(at)))
    }
}

/// Turns off the keys egui handles itself, at the end of each frame, for whatever the
/// registry left: Ctrl+=, Ctrl+− and Ctrl+0, and Ctrl+Q, which it matches with any Shift
/// or Alt, so Ctrl+Shift+Q would close the window. The registry owns every key.
fn registry_keys_only(ctx: &egui::Context) {
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
        o.quit_shortcuts.clear();
    });
}

/// The widgets drawn this frame that can take focus, in the order egui met them.
fn focusable(ctx: &egui::Context) -> Vec<(egui::Id, egui::Rect)> {
    ctx.viewport(|viewport| {
        viewport
            .this_pass
            .widgets
            .get_layer(egui::LayerId::background())
            .filter(|w| w.enabled && w.visible && w.sense.is_focusable())
            .map(|w| (w.id, w.rect))
            .collect()
    })
}

/// The photo as a focus stop while it overflows the photo area `area`, zoomed in too far
/// to show whole (`docs/gui.md`, The zoom by keyboard and to screen readers): a group
/// named `name`, its value `value`, focusable but taking no clicks. It keeps no keys of its own: Alt with the
/// arrows reach the registry as anywhere ([`Focus::of`]), and egui never moves the focus
/// off it with an arrow. With no `area` the view fits, and a stop that had the focus gives
/// it back to the stop before it, the zoom's button, and is gone from the next frame.
fn photo_stop(
    ui: &egui::Ui,
    area: Option<egui::Rect>,
    name: &str,
    value: &str,
) -> Option<egui::Response> {
    let id = zoom::photo_view_id();
    let ctx = ui.ctx();
    let sense = egui::Sense::focusable_noninteractive();
    let Some(area) = area else {
        if ctx.memory(|m| m.focused()) == Some(id) {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::Previous));
            let nowhere = egui::Rect::from_min_size(ui.max_rect().min, egui::Vec2::ZERO);
            ui.interact(nowhere, id, sense);
            // It moves at the next frame's start.
            ctx.request_repaint();
        }
        return None;
    };
    let response = ui.interact(area, id, sense);
    // Given the focus by F6 after the last frame, it had no filter yet as this frame's
    // input was read, so an arrow in it would move egui's focus off the photo at the
    // frame's end: that move is cancelled. Tab's moves are made by now.
    if response.has_focus() {
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Group, true, name));
    ctx.accesskit_node_builder(id, |node| node.set_value(value));
    let keeps = egui::EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ctx.memory_mut(|m| m.set_focus_lock_filter(id, keeps));
    Some(response)
}

/// The zoomed photo's name and value to screen readers, the photo `file` shown at the scale
/// `scale` where `placement` places it: "Photo, IMG_2041.ARW", and "100%, 31 to 58%
/// across, 20 to 45% down", the part shown in whole percentages in the language's numbers.
fn photo_view_words(
    words: &Translator,
    file: &str,
    scale: &str,
    placement: &Placement,
) -> (String, String) {
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("name", file);
    let name = words.text_with("photo-view", Some(&args));
    let percent = |share: f32| words.format_number(f64::from((share * 100.0).round()), 0, false);
    let [across, down] = zoom::visible(placement);
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("scale", scale);
    args.set("left", percent(across.min));
    args.set("right", percent(across.max));
    args.set("top", percent(down.min));
    args.set("bottom", percent(down.max));
    (name, words.text_with("photo-view-value", Some(&args)))
}

/// The zoom's polite live region at `at`, taking no room (`docs/gui.md`, The zoom by
/// keyboard and to screen readers): screen readers hear `said`, the new scale, as it
/// changes.
fn zoom_live_region(ui: &egui::Ui, at: egui::Pos2, said: &str) {
    let at = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
    let response = ui.interact(at, ui.scope_id().with("zoom said"), egui::Sense::hover());
    let role = egui::accesskit::Role::Status;
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, said));
    (ui.ctx()).accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

/// How strongly the position marks show this frame (`docs/gui.md`, Where the view is), the
/// zoom `zoom` taken into `marks`: from a zoom or a move, while the photo `overflows` the
/// room, until a second after the last, a repaint asked for then; fading in and out over
/// the theme's `motion.open_ms`, or at once where `still`, the system asking for reduced
/// motion.
fn marks_opacity(
    ctx: &egui::Context,
    marks: &mut zoom::Marks,
    zoom: zoom::Zoomed,
    overflows: bool,
    still: bool,
) -> f32 {
    let now = ctx.input(|i| i.time);
    let left = marks.update(zoom, now);
    if let Some(left) = left {
        ctx.request_repaint_after(Duration::from_secs_f64(left));
    }
    let fade = if still {
        0.0
    } else {
        theme(ctx).motion.open_ms / 1000.0
    };
    let id = egui::Id::unique("view marks");
    ctx.animate_bool_with_time(id, overflows && left.is_some(), fade)
}

/// How long a status message shows over the photo, in seconds: darktable's
/// `DT_CTL_LOG_TIMEOUT`, its log message's.
const STATUS_FOR: f64 = 5.0;

/// What the Viewer says over the photo, `said`, each apart: on a raised plate at its
/// centre, and to screen readers as a polite status, which they hear as it changes, as a
/// failed save's words or another program's change to the history.
fn central_words(ui: &mut egui::Ui, slot: egui::Rect, said: &[&str]) {
    if said.is_empty() {
        return;
    }
    let t = theme(ui.ctx());
    let words = said.join("\n\n");
    let painter = ui.painter_at(slot);
    let galley = painter.layout(
        words.clone(),
        egui::FontId::proportional(t.text.body),
        t.colors.text,
        (slot.width() - 2.0 * t.spacing.xl).max(t.spacing.xl),
    );
    let text = egui::Rect::from_center_size(slot.center(), galley.size());
    painter.rect_filled(text.expand(t.spacing.m), t.shape.radius, t.colors.raised);
    painter.galley(text.min, galley, t.colors.text);
    let status = ui.interact(
        text,
        ui.scope_id().with("central words"),
        egui::Sense::hover(),
    );
    status.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, &words));
    (ui.ctx()).accesskit_node_builder(status.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

/// Why the session could not write an edit over another program's file
/// (`SessionError::NotSaved`), as `edit-not-saved` and the save state say it: that file now
/// opens for viewing only, or it cannot be read.
fn not_saved_words(words: &Translator, error: &SessionError) -> String {
    match error {
        SessionError::ViewOnly(_) => words.text("edit-not-saved-view-only"),
        SessionError::StillChanging => words.text("edit-not-saved-still-changing"),
        _ => words.text("edit-not-saved-unreadable"),
    }
}

/// What the line under the photo says of a photo open for viewing only: that part of its
/// edit's history cannot be read, or the newer version that wrote it, where the edit records
/// one; and that it is open for viewing only.
pub(crate) fn view_only_notice(words: &Translator, view_only: &ViewOnly) -> String {
    match &view_only.reason {
        Reason::Unreadable(apertrust_engine::sidecar::Problem::UnknownField { .. }) => {
            return words.text("photo-view-only-unkept");
        }
        Reason::Unreadable(_) => return words.text("photo-view-only-unreadable"),
        Reason::Newer(_) => {}
    }
    match &view_only.build {
        Some(build) => {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("version", build.as_str());
            words.text_with("photo-view-only", Some(&args))
        }
        None => words.text("photo-view-only-unknown"),
    }
}

/// What the History section's ⋯ and Edit › Discard History… can do for the mirror's photo
/// (`history::options`): Compress and Truncate while it takes edits, Discard History also
/// on one open for viewing only because part of its history cannot be read, once live, as
/// the session refuses it before (decision 77). Where `os` shows no alert and Discard
/// History would ask, with `question` on or on an unreadable edit, it cannot run, and says
/// why ([`alerts::discard_runs`]).
fn history_options(
    mirror: &Mirror,
    question: alerts::Question,
    os: OperatingSystem,
) -> history::Options {
    let unreadable = unreadable(&mirror.photo) && mirror.live();
    let options = history::options(mirror.history.as_ref(), mirror.takes_edits(), unreadable);
    let alerts = dialog_host::platform::shows_alerts(os);
    let no_alert = options.discard && !alerts::discard_runs(question, unreadable, alerts);
    history::Options {
        discard: options.discard && !no_alert,
        no_alert,
        ..options
    }
}

/// Whether `photo` is open for viewing only because part of its edit's history cannot be
/// read, a `sidecar::Problem`, which Discard History starts afresh (decision 78); never
/// for one a newer Apertrust wrote.
fn unreadable(photo: &PhotoState) -> bool {
    match photo {
        PhotoState::Open(photo) => (photo.view_only.as_ref())
            .is_some_and(|view_only| matches!(view_only.reason, Reason::Unreadable(_))),
        _ => false,
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
