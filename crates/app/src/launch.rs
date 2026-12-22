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

//! How the app starts (decision 89; `docs/gui.md`, Instances and windows): the start
//! `main` runs, and what it reads, hands over and runs before and around the window.
//!
//! - **The start** ([`run`]), in order: `--version`, `--help` and Settings' adapter helper,
//!   the command line, the log, the folders, the hand-off, the settings, the recents and
//!   the workspaces, the graphics recovery's marker, the disk cache, the window's device,
//!   eframe's run, and a restart's new start once it has ended.
//! - **The command line** ([`Arguments`], [`arguments`], [`USAGE`]): the paths given, made
//!   absolute and never looked at here, the debug domains, the user data and cache
//!   folders, `--conf` and `--safe-mode`, and the flags a restart starts with again.
//! - **The hand-off** ([`hand_off`], [`hand_offs`], [`one_run`]): what a second start on
//!   the same user data folder hands the instance, and the instance's answer to it, its
//!   paths posted to the window and one with flags for one run refused; the window then
//!   comes forward with the latest token ([`keep_forward`]) and raises the refusals' alerts
//!   in turn ([`raise_in_turn`]).
//! - **What the start hands the app** ([`Launch`]), and eframe's winit application run with
//!   the engine's submit gate held ([`Gated`], decision 18).

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use apertrust_base::folders::{self, Folders, Given};
use apertrust_base::settings::CONF_FLAG;
use apertrust_engine::gpu::{self, SubmitGate};
use eframe::egui_wgpu::{self, WgpuSetup, WgpuSetupCreateNew};
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use egui_winit::winit::event_loop::ActiveEventLoop;
use egui_winit::winit::window::WindowId;

#[cfg(target_os = "android")]
use crate::android;
use crate::recents::Recents;
use crate::settings::{self, Keeper};
use crate::window::{APP_NAME, start_placement, window, window_title};
use crate::{
    App, build, dialog_host, export, hardware, help, instance, open_cache, presets, recovery,
    restart, storage, workspaces,
};

/// What the command line asks of the app: `apertrust [-d DOMAIN]... [--user-data-dir DIR]
/// [--cache-dir DIR] [--conf KEY=VALUE]... [--safe-mode] [FILE... | FOLDER]` ([`USAGE`]).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Arguments {
    /// What to open: every path given, absolute, from a terminal, Open With's and a
    /// double-click's on Windows and Linux (`docs/packaging.md`, Opening a raw from the
    /// system) or a restart, opened as a drop of them would open (decision 46), looked at
    /// off the interface's thread once the window is up, a refusal the alert in the window
    /// and its reason on stderr too. None given, as a desktop entry's `%F` gives none when
    /// the app is started from a menu, opens nothing given.
    pub(crate) paths: Vec<PathBuf>,
    /// darktable-style debug domains for stderr (`apertrust_base::log::DOMAINS`).
    pub(crate) domains: Vec<String>,
    /// The user data folder, where the settings are kept, in place of the platform's:
    /// `--user-data-dir DIR` or `--user-data-dir=DIR`, or `--config-dir` or darktable's
    /// `--configdir` the same way (`folders::FLAGS`); the last given; a leading `~` the home
    /// folder, which `apertrust_base::folders` expands. Until edits are kept
    /// in it, it separates settings only: edits are still written beside the photos.
    pub(crate) user_data: Option<Given>,
    /// The cache folder, in place of the variable's, the user data folder's or the
    /// platform's: `--cache-dir DIR` or `--cache-dir=DIR`, or darktable's `--cachedir` the
    /// same way (`folders::CACHE_FLAGS`), the last given.
    pub(crate) cache: Option<Given>,
    /// `--conf KEY=VALUE` or `--conf=KEY=VALUE`, darktable's, each a setting's value for
    /// this run, in the order given, which `settings::overrides` reads (decision 43).
    pub(crate) conf: Vec<String>,
    /// `--safe-mode`: the graphics card and API at Automatic for this run, the settings
    /// kept (decision 82, `recovery`).
    pub(crate) safe_mode: bool,
    /// The hidden `--reopen-last` a restart passes, true: what was open last reopens,
    /// whatever `library.reopen_last` says; or `--no-reopen-last`, false: the start window
    /// comes back (`restart`).
    pub(crate) reopen: Option<bool>,
    /// The flags as given, but `--safe-mode`, the two hidden ones, `--in-folder` and the paths,
    /// each with its value, a folder's made absolute: what a restart starts with again.
    pub(crate) flags: Vec<OsString>,
}

/// `--in-folder`, which Open With's registrations passed before the files while Open With
/// opened the photo's folder: accepted and ignored, and left out of [`USAGE`], until the
/// first release is tagged, so a registration an earlier nightly build wrote still opens its
/// files (`docs/packaging.md`, Opening a raw from the system).
const IN_FOLDER_FLAG: &str = "--in-folder";

/// What `--help` prints: the app's command line. `--list-adapters`, `--list-help-topics`,
/// `--reopen-last` and `--no-reopen-last` are the app's own, for Settings' helper, the
/// Apertrust Guide's checks and a restart, and left out, as is `--in-folder`, which is
/// ignored.
pub(crate) const USAGE: &str = "\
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

/// The command line after the program's name: the process's, or on Android, where an
/// activity has none, the intent's `args` extra (decision 122, `android`).
pub(crate) fn command_line() -> Vec<OsString> {
    #[cfg(target_os = "android")]
    return crate::android::command_line_given();
    #[cfg(not(target_os = "android"))]
    std::env::args_os().skip(1).collect()
}

/// Whether `args`, the command line after the program's name, asks for [`USAGE`].
pub(crate) fn help_asked(mut args: impl Iterator<Item = OsString>) -> bool {
    args.any(|arg| arg == "--help" || arg == "-h")
}

/// Reads `args`, the command line after the program's name, its paths made absolute, the
/// disk never asked here: what they are is looked at once the window is up, as a drop's
/// is. `--in-folder` is ignored wherever it comes. A flag of the user data folder or the
/// cache folder without one is an error, so that another is never used in its place, as is
/// `--conf` without its setting.
pub(crate) fn arguments(args: impl IntoIterator<Item = OsString>) -> Result<Arguments, String> {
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

/// Raises the alerts `waiting`, oldest first, each with `ask`, until one finds an alert up
/// already ([`dialog_host::Ask::Busy`]): it and those after it wait for the next call. One
/// that is shown, or cannot be, is done.
pub(crate) fn raise_in_turn<T>(
    waiting: &mut VecDeque<T>,
    mut ask: impl FnMut(&T) -> dialog_host::Ask,
) {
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
pub(crate) fn keep_forward(kept: &mut Option<instance::Token>, token: instance::Token) {
    if kept.is_none() || token != instance::Token::default() {
        *kept = Some(token);
    }
}

/// The flags for one run among the command line's, as they were typed but `-d`'s long
/// form: `--safe-mode`, each `-d DOMAIN` and each `--conf KEY=VALUE`. The cache folder's is
/// handed over as the folder it names ([`hand_off`]).
pub(crate) fn one_run(domains: &[String], conf: &[String], safe_mode: bool) -> Vec<OsString> {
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
pub(crate) fn handed(flags: &[OsString], safe_mode: bool, paths: &[PathBuf]) -> Vec<OsString> {
    let safe = safe_mode.then(|| OsString::from(restart::SAFE_MODE_FLAG));
    let paths = paths.iter().map(|path| path.clone().into_os_string());
    flags.iter().cloned().chain(safe).chain(paths).collect()
}

/// What this start hands an instance already running on its user data folder: its command
/// line, `arguments`, its paths absolute ([`handed`]), its working folder and activation
/// token, its flags for one run, and the cache folder its `--cache-dir` names.
pub(crate) fn hand_off(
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
pub(crate) fn hand_offs(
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
pub(crate) fn carried(folders: Option<&Folders>) -> Vec<OsString> {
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

/// What [`run`] hands the app of how it starts: whether it reopens what was open last, its
/// restart, what it opens its graphics device with, which decides what the window says
/// (decision 82), and the second starts' hand-offs (decision 89).
pub(crate) struct Launch {
    pub(crate) reopen_last: bool,
    pub(crate) restart: restart::Restart,
    pub(crate) run: recovery::Run,
    pub(crate) marker: recovery::Pending,
    /// What second starts hand the instance, none where this start holds no instance lock
    /// (decision 89).
    pub(crate) hand_offs: Option<instance::Inbox>,
    /// When this start began, which its own command line's paths count as arriving at.
    pub(crate) began: Instant,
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
///
/// On Android, as winit reports the app suspended, a gesture under way ends, what the app
/// keeps is written and the session frees memory, with the gate held; then, without it, so
/// the engine can render the change the gesture completed, the app waits a moment for the
/// session to report it saved, before eframe drops the window; and as winit warns of low
/// memory the session frees it too (`pausing`); as it reports the app resumed, All files
/// access is read again, and as Android's configuration changes, Font size (decision 122).
pub(crate) struct Gated<'a> {
    pub(crate) app: eframe::EframeWinitApplication<'a>,
    pub(crate) gate: SubmitGate,
    pub(crate) host: dialog_host::Host,
    #[cfg(target_os = "android")]
    pub(crate) pausing: crate::android::Pausing,
}

impl ApplicationHandler<eframe::UserEvent> for Gated<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let _held = self.gate.hold();
        // Back from the system's screen for All files access, say (decision 122).
        #[cfg(target_os = "android")]
        crate::android::files::check();
        self.app.resumed(event_loop);
        self.host.run(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let _held = self.gate.hold();
        // Android's configuration changed, which winit 0.30 reports only as this: Font size
        // read again (decision 122). winit sends it on every `ConfigChanged` because it compares
        // the scale factor with itself; a winit update needs this checked again.
        #[cfg(target_os = "android")]
        if matches!(event, WindowEvent::ScaleFactorChanged { .. }) {
            crate::android::font_size::changed();
        }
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
        // The soft keyboard's text, which winit drops, asks for a frame itself.
        #[cfg(target_os = "android")]
        crate::android::text::changed();
        self.app.about_to_wait(event_loop);
        self.host.run(event_loop);
        // eframe has set when the loop wakes for its windows; the dialog's may come first.
        self.host.wait(event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "android")]
        {
            let held = self.gate.hold();
            self.pausing.pause(&mut self.app, event_loop);
            drop(held);
            // Without the gate, which the engine takes to render the completed change.
            self.pausing.wait_saved();
        }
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
        #[cfg(target_os = "android")]
        self.pausing.low_memory();
        self.app.memory_warning(event_loop);
    }
}

/// The app's start, which `main` runs, on Android too (`android_main`): from the flags
/// that print and end to the window's run, then the restart Restart now asked for.
#[expect(
    clippy::too_many_lines,
    reason = "the app's start in order, its parts beside it and in window.rs"
)]
pub(crate) fn run() -> eframe::Result {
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
    if help_asked(command_line().into_iter()) {
        print!("{USAGE}");
        return Ok(());
    }
    // The helper Settings runs to list a graphics API's adapters (decision 82): it prints
    // them and ends, never opening a window, so a driver that crashes as it loads ends it
    // and not the app.
    if let Some(backend) = hardware::helper_asked(command_line().into_iter()) {
        hardware::print_listed(backend);
        return Ok(());
    }
    // Every topic Help opens, for the Apertrust Guide's checks (decision 97): printed, one
    // a line, with no window.
    if help::topics_asked(command_line().into_iter()) {
        print!("{}", help::topic_lines());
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
    } = match arguments(command_line()) {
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
    // (decision 43). On Android the app's own, `android_main` refusing a flag naming one
    // (decision 122).
    #[cfg(target_os = "android")]
    let found = {
        let _ = (user_data, cache);
        Ok::<_, apertrust_base::folders::Error>(android::folders())
    };
    #[cfg(not(target_os = "android"))]
    let found = Folders::find(user_data, cache, apertrust_base::program!().dev);
    let folders = match found {
        Ok(folders) => folders,
        Err(error) => {
            eprintln!("apertrust: {error}");
            std::process::exit(1);
        }
    };
    // On Android the machine id is worked out from `ANDROID_ID` and the files folder, before
    // the engine's first clock (decision 122).
    #[cfg(target_os = "android")]
    android::give_machine_id(folders.as_ref().map(Folders::user_data));
    // The hand-off, before the settings, the GPU or a window are touched (decision 89): a
    // start that finds the app running on its user data folder hands it its command line
    // and ends, on Windows and Linux, saying on stderr why where it is not taken; on macOS
    // it ends refused. The instance's thread posts what it takes to the window, which
    // opens it once it shows. Android gives an app one process, so it takes no lock and
    // serves no hand-off there (decision 122).
    let (post, inbox) = instance::mailbox();
    let locked = folders.as_ref().filter(|_| !cfg!(target_os = "android"));
    let instance = match locked {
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
    // What an interrupted update left, beside the macOS app's bundle or the Windows
    // installer's download, removed off this thread once this start is the instance
    // (decision 149).
    crate::update::clean_at_start();
    // A folder an environment variable chose is a flag for a restart, which the Mac's
    // `open` starts without this process's environment (`restart`).
    let mut flags = flags;
    flags.extend(carried(folders.as_ref()));
    // Whether the folder was used before, for Welcome (decision 155): asked before the
    // settings are opened.
    let settings_found = folders.as_ref().is_some_and(|f| f.settings().exists());
    // Before the window opens, since it opens where it was.
    let (keeper, settings) = Keeper::open_in(folders.as_ref(), &overrides);
    // The recents, from `state.toml` beside the settings, the old setting's moved into it
    // where it has none yet; kept nowhere without a user data folder.
    let mut recents = match folders.as_ref() {
        Some(folders) => {
            let file = folders.state();
            let (mut recents, warnings) =
                Recents::open(file.clone(), || keeper.old_recent_folders());
            for warning in warnings {
                tracing::warn!(target: "settings", "{}: {warning}", file.display());
            }
            // The tab an earlier build kept in settings, as the Complete workspace's.
            recents.move_tab(workspaces::COMPLETE, || keeper.old_tab());
            recents
        }
        None => Recents::nowhere(),
    };
    // The workspaces, read once, here, each with its action made as the shell's registry
    // is, before the keys settings keep are loaded, and the one settings name, its layout
    // worked out (decision 96).
    let folder = folders.as_ref().map(Folders::workspaces);
    let (workspaces, mut warnings) = workspaces::Workspaces::read(folder.as_deref());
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
    // Welcome shows only on a new folder; what the command line or Finder opens ends it
    // once open (`App::follow_welcome`), and the start window waits for it meanwhile.
    recents.decide_welcome(settings_found, crate::welcome::Page::FIRST.id());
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
    // On Android, the activity android-activity started the app with (decision 122).
    #[cfg(target_os = "android")]
    android::with_android_app(&mut builder);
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
    // The app as the event loop's handler reaches it when winit reports `Suspended` on
    // Android (decision 122).
    #[cfg(target_os = "android")]
    let pausing = android::Pausing::default();
    #[cfg(target_os = "android")]
    let app_pausing = pausing.clone();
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
                #[cfg(target_os = "android")]
                android::install(&cc.egui_ctx);
                let app = App::new(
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
                );
                #[cfg(target_os = "android")]
                return Ok(app_pausing.share(app, &cc.egui_ctx));
                #[cfg(not(target_os = "android"))]
                Ok(Box::new(app))
            }),
            &event_loop,
        )
    };
    event_loop.run_app(&mut Gated {
        app,
        gate,
        host,
        #[cfg(target_os = "android")]
        pausing,
    })?;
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

#[cfg(test)]
mod tests;
