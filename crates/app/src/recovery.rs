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

//! A start that did not finish, and `--safe-mode` (decision 82): the way back from a
//! graphics card or API that stops the app, since Settings, where they are chosen, is out
//! of reach once it cannot start.
//!
//! - **The marker** ([`Marker`]): before the app opens its graphics device it opens
//!   `starting.toml` in the user data folder and holds an exclusive lock on it for the
//!   whole start, naming in it the card and the API it tries ([`Tried`]): the settings'
//!   before anything loads a driver, then what the engine's settings resolve them to. Once
//!   a frame has been drawn into its window it empties and removes it ([`Pending`]). A run
//!   that opens no window (`--version`, `--help`, `--list-adapters`, `--list-help-topics`, a command line
//!   refused) writes none, and a normal quit leaves none. Where the user data folder cannot be
//!   written, there is no marker, logged under `settings`.
//! - **The instance lock comes first** (decision 89, `instance`): a second start on the
//!   folder hands off to the running app before it reaches the marker, so only the
//!   instance writes one. **A marker another start holds locked** is then a start under
//!   way beside this one where neither could take the instance lock, as on a file system
//!   without locks: it is neither read nor written, and this start keeps none.
//! - **A marker unlocked with something in it** is a start that did not finish, having
//!   crashed, hung or been closed with a black window ([`decide`]): this run opens
//!   Automatic instead, the settings kept in the file, and says so in the window
//!   ([`Notice`]), with Keep Automatic, which resets the two settings, and Try again, which
//!   restarts with them. Where the marker names Automatic itself, it opens the CPU, with
//!   Keep CPU and Try again; where the API has no CPU adapter, wgpu's choice opens again,
//!   and the notice says so. The API the marker names is left out where Automatic loads
//!   another, as on Windows, so a driver that crashed as it loaded is not loaded again:
//!   Automatic opens on the API left, and the CPU on Direct3D 12 alone, and Keep keeps
//!   that API.
//! - **`--safe-mode`** opens Automatic for this run with nothing said, as darktable's
//!   `--disable-opencl` does for OpenCL, whatever a marker says.
//!
//! The notice is drawn in the window, over its top, under the Toolbar or the start
//! window's strip, on every platform: Windows shows no alert yet (`docs/gui.md`, The
//! alerts), and the notice asks for nothing, the app running meanwhile.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use apertrust_base::settings::{CONF_FLAG, Choice as _, Declared};
use apertrust_engine::gpu::{self, AdapterChoice, Backend};
use apertrust_engine::settings::{BACKEND_VARIABLE, Options, Source};
use apertrust_ui::components::Button;
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, theme};
use eframe::egui::{self, os::OperatingSystem};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, wgpu};
use toml::Value;

use crate::settings::Keeper;
use crate::settings_dialog::Change;

/// Why a run opens Automatic or the CPU in place of the settings, as `-d settings` says.
pub const UNFINISHED: &str = "a start that did not finish";

/// The graphics card and API settings, which such a run and `--safe-mode` set aside.
pub fn graphics() -> [&'static dyn Declared; 2] {
    use apertrust_engine::settings::registry::{ENGINE_ADAPTER, ENGINE_BACKEND};
    [&ENGINE_ADAPTER, &ENGINE_BACKEND]
}

/// Whether `--conf` sets the graphics card or API for this run in `keeper`: Keep then
/// changes nothing, the store refusing a change to either, so the notice stays, saying
/// why, and the file keeps what fails without it.
pub fn held(keeper: &Keeper) -> bool {
    graphics()
        .into_iter()
        .any(|setting| keeper.overridden(setting))
}

/// The graphics card and API a start tries: the card as `engine.adapter` writes it (empty
/// for Automatic, `cpu` for the CPU), the API as `engine.backend` chooses it, and
/// `WGPU_BACKEND`'s text where that chose the API in its place, and whether the API is the
/// one left after another did not start.
#[derive(Clone, Debug, PartialEq)]
pub struct Tried {
    pub adapter: String,
    pub backend: Backend,
    pub variable: Option<String>,
    /// Whether this start is one after a start that did not finish, on the API left once
    /// that one's was left out ([`Run::Automatic`]): one that does not finish either goes
    /// to the CPU, never back to the API first left out.
    pub alternate: bool,
}

impl Tried {
    /// Automatic, both settings at their defaults.
    pub fn automatic() -> Tried {
        Tried::of(String::new(), Backend::Auto)
    }

    /// `adapter` with `backend`, as the settings name them.
    pub fn of(adapter: String, backend: Backend) -> Tried {
        Tried {
            adapter,
            backend,
            variable: None,
            alternate: false,
        }
    }

    /// What `options`, the engine's settings read, open: the card they name after their
    /// fallbacks, and the API, `WGPU_BACKEND`'s where it came first.
    pub fn opened(options: &Options) -> Tried {
        let adapter = match &options.gpu.adapter {
            AdapterChoice::Any => String::new(),
            AdapterChoice::Named(name) | AdapterChoice::Preferred(name) => name.clone(),
        };
        let variable = matches!(options.sources[2], Source::Variable(_))
            .then(|| std::env::var(BACKEND_VARIABLE).ok())
            .flatten();
        Tried {
            adapter,
            backend: options.gpu.backend,
            variable,
            alternate: false,
        }
    }

    fn is_automatic(&self) -> bool {
        *self == Tried::automatic()
    }

    /// The marker's text.
    fn text(&self) -> String {
        let mut table = toml::Table::new();
        table.insert("adapter".into(), Value::String(self.adapter.clone()));
        table.insert("backend".into(), Value::String(self.backend.name().into()));
        if let Some(variable) = &self.variable {
            table.insert("variable".into(), Value::String(variable.clone()));
        }
        if self.alternate {
            table.insert("alternate".into(), Value::Boolean(true));
        }
        format!(
            "# Apertrust is opening its graphics device with these; it removes this file once \
             its window has drawn.\n{table}"
        )
    }

    /// What a marker's `text` names; none for a text that is no marker.
    fn read(text: &str) -> Option<Tried> {
        let table: toml::Table = text.parse().ok()?;
        let adapter = table.get("adapter")?.as_str()?.to_owned();
        let backend = Backend::from_id(table.get("backend")?.as_str()?)?;
        let variable = table
            .get("variable")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let alternate = table.get("alternate").and_then(Value::as_bool);
        Some(Tried {
            adapter,
            backend,
            variable,
            alternate: alternate.unwrap_or(false),
        })
    }
}

/// This start's marker, `starting.toml` in the user data folder (`Folders::starting`),
/// open and locked for it until it is removed or the process ends.
#[derive(Debug)]
pub struct Marker {
    path: PathBuf,
    file: File,
}

/// What opening the marker found.
#[derive(Debug)]
pub enum Opened {
    /// This start's, locked: with what the last start tried, where it did not finish.
    Mine(Marker, Option<Tried>),
    /// Another start holds it, under way at the same moment: neither read nor written.
    Busy,
    /// None can be kept: the user data folder cannot be written.
    Nothing,
}

impl Marker {
    /// Opens the marker at `path`, making it where there is none, and locks it for this
    /// start: what is in it is a start that did not finish; one another start has locked
    /// is that start's, under way.
    pub fn open(path: PathBuf) -> Opened {
        let name = apertrust_base::fs::file_name(&path);
        let opened = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path);
        let mut file = match opened {
            Ok(file) => file,
            Err(error) => {
                tracing::debug!(target: "settings", "{name}: not opened, no start marker: {error}");
                return Opened::Nothing;
            }
        };
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                tracing::debug!(target: "settings", "{name}: another start holds it; none for this one");
                return Opened::Busy;
            }
            Err(TryLockError::Error(error)) => {
                tracing::debug!(target: "settings", "{name}: not locked, no start marker: {error}");
                return Opened::Nothing;
            }
        }
        let mut text = String::new();
        let _ = file.read_to_string(&mut text);
        let found = (!text.trim().is_empty())
            .then(|| Tried::read(&text))
            .flatten();
        if found.is_none() && !text.trim().is_empty() {
            tracing::warn!(target: "settings", "{name}: not a start marker; replaced");
        }
        if let Some(tried) = &found {
            let (card, api) = (&tried.adapter, tried.backend.name());
            tracing::debug!(target: "settings", "{name}: the last start did not finish: {card:?} on {api}");
        }
        Opened::Mine(Marker { path, file }, found)
    }

    /// Names `tried` in it, in place of what it named; returns whether it could.
    pub fn write(&mut self, tried: &Tried) -> bool {
        let file = &mut self.file;
        let written = file
            .set_len(0)
            .and_then(|()| file.seek(SeekFrom::Start(0)))
            .and_then(|_| file.write_all(tried.text().as_bytes()))
            .and_then(|()| file.sync_data());
        let name = apertrust_base::fs::file_name(&self.path);
        match written {
            Ok(()) => {
                let (card, api) = (&tried.adapter, tried.backend.name());
                tracing::debug!(target: "settings", "{name}: tries {card:?} on {api}");
                true
            }
            Err(error) => {
                tracing::debug!(target: "settings", "{name}: not written: {error}");
                false
            }
        }
    }

    /// Empties it and removes it, its lock held until it has gone, so a start that opened
    /// it meanwhile finds nothing to take for a start that did not finish.
    pub fn remove(self) {
        let name = apertrust_base::fs::file_name(&self.path);
        let _ = self.file.set_len(0);
        match std::fs::remove_file(&self.path) {
            Ok(()) => tracing::debug!(target: "settings", "{name}: removed, the window drew"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::debug!(target: "settings", "{name}: emptied, not removed: {e}"),
        }
        drop(self.file);
    }
}

/// What this run opens its graphics device with.
#[derive(Clone, Debug, PartialEq)]
pub enum Run {
    /// As the settings say.
    Settings,
    /// Automatic, by `--safe-mode`, saying nothing.
    SafeMode,
    /// Automatic, the start that tried this having not finished, on the API given: what
    /// Automatic loads but the one it tried, where another is left ([`Backend::without`]).
    Automatic(Tried, Backend),
    /// The CPU, the start that tried Automatic having not finished, on the API given, the
    /// software adapter's alone where Automatic loads another ([`Backend::software`]).
    Cpu(Backend),
}

/// As the app starts, before anything loads a graphics driver: what this run opens, by the
/// marker at `path` and `safe_mode` ([`decide`]), and this start's marker, locked and
/// naming what it tries, the settings' `graphics` where they decide; none where there is
/// no user data folder, it cannot be written or another start holds it.
pub fn begin(path: Option<PathBuf>, safe_mode: bool, graphics: Tried) -> (Run, Option<Marker>) {
    let (marker, found) = match path.map(Marker::open) {
        Some(Opened::Mine(marker, found)) => (Some(marker), found),
        _ => (None, None),
    };
    let run = decide(found, safe_mode);
    let tries = run.tries(graphics);
    let marker = marker.and_then(|mut marker| marker.write(&tries).then_some(marker));
    (run, marker)
}

/// What this run opens, the last start's marker `found` or none, `safe_mode` given or not,
/// in this build ([`decide_in`]).
pub fn decide(found: Option<Tried>, safe_mode: bool) -> Run {
    decide_in(found, safe_mode, wgpu::Instance::enabled_backend_features())
}

/// What this run opens, the last start's marker `found` or none, `safe_mode` given or not,
/// in a build of wgpu with `built`: `--safe-mode` first, as it means Automatic already;
/// then a marker, as it says what failed, Automatic failing too giving the CPU. The API the
/// marker names is left out where Automatic loads another, so a driver that crashed as it
/// loaded is not loaded again, and where `WGPU_BACKEND` chose the API in its place, nothing;
/// a start on the API so left that did not finish either gives the CPU, so two APIs that
/// both fail are never tried in turn.
pub fn decide_in(found: Option<Tried>, safe_mode: bool, built: wgpu::Backends) -> Run {
    match found {
        _ if safe_mode => Run::SafeMode,
        Some(tried) if tried.is_automatic() || tried.alternate => {
            Run::Cpu(Backend::software_in(built))
        }
        Some(tried) => {
            let api = match tried.variable {
                Some(_) => Backend::Auto,
                None => tried.backend.without_in(built),
            };
            Run::Automatic(tried, api)
        }
        None => Run::Settings,
    }
}

impl Run {
    /// The card and the API it opens in place of the settings, and why: none where the
    /// settings decide.
    pub fn instead(&self) -> Option<(&'static str, Backend, &'static str)> {
        match self {
            Run::Settings => None,
            Run::SafeMode => Some(("", Backend::Auto, crate::restart::SAFE_MODE_FLAG)),
            Run::Automatic(_, api) => Some(("", *api, UNFINISHED)),
            Run::Cpu(api) => Some((gpu::CPU, *api, UNFINISHED)),
        }
    }

    /// What it tries before the engine's settings are read: the settings', `graphics`,
    /// where they decide.
    pub fn tries(&self, graphics: Tried) -> Tried {
        match self.instead() {
            None => graphics,
            Some((adapter, api, _)) => Tried {
                alternate: self.alternate(),
                ..Tried::of(adapter.to_owned(), api)
            },
        }
    }

    /// What it opens once the engine's settings are read, as `options`: what they resolve
    /// to, and whether that is the API left after another did not start.
    pub fn opened(&self, options: &Options) -> Tried {
        Tried {
            alternate: self.alternate(),
            ..Tried::opened(options)
        }
    }

    /// Whether it opens the API left after the one a start that did not finish tried.
    fn alternate(&self) -> bool {
        matches!(self, Run::Automatic(_, api) if *api != Backend::Auto)
    }

    /// What it says in the window, `software` whether what opened is the CPU: the CPU
    /// where it opened, else Automatic again, where the API has none.
    pub fn notice(&self, software: bool) -> Option<Notice> {
        match self {
            Run::Settings | Run::SafeMode => None,
            Run::Automatic(tried, api) => Some(Notice::Automatic(tried.clone(), *api)),
            Run::Cpu(api) if software => Some(Notice::Cpu(*api)),
            Run::Cpu(_) => Some(Notice::AutomaticAgain),
        }
    }
}

/// What the window says after a start that did not finish.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// This did not start: Automatic runs, on the API given, Automatic's or the one left.
    Automatic(Tried, Backend),
    /// Automatic did not start: the CPU runs, on the API given.
    Cpu(Backend),
    /// Automatic did not start, and the API has no CPU adapter: Automatic runs again.
    AutomaticAgain,
}

/// A notice's button pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Keep Automatic, or Keep CPU: the settings set to what runs.
    Keep,
    /// Try again: the app restarted with the settings.
    Retry,
    /// Close, where there is nothing to keep or try.
    Close,
}

impl Notice {
    /// Its words, the card and the APIs named as the Settings dialog names them on `os`:
    /// what did not start, then the API Automatic runs on where one was left out.
    pub fn words(&self, words: &Translator, os: OperatingSystem) -> String {
        let (tried, ran) = match self {
            Notice::Automatic(tried, ran) => (tried, *ran),
            Notice::Cpu(_) => return words.text("start-failed-automatic"),
            Notice::AutomaticAgain => return words.text("start-failed-automatic-again"),
        };
        let mut args = Args::new();
        let card = match tried.adapter.as_str() {
            "" => None,
            cpu if cpu.eq_ignore_ascii_case(gpu::CPU) => Some(words.text("settings-gpu-cpu-short")),
            name => Some(name.to_owned()),
        };
        let api = match (&tried.variable, tried.backend) {
            (Some(variable), _) => Some(format!("{BACKEND_VARIABLE}={variable}")),
            (None, Backend::Auto) => None,
            (None, backend) => Some(crate::hardware::api_words(words, backend, os)),
        };
        let id = match (card, api) {
            (Some(card), Some(api)) => {
                args.set("card", card);
                args.set("api", api);
                "start-failed"
            }
            (Some(card), None) => {
                args.set("card", card);
                "start-failed-card"
            }
            (None, api) => {
                args.set("api", api.unwrap_or_default());
                "start-failed-api"
            }
        };
        // An API left out names the one Automatic runs on; the card alone leaves none out.
        let id = match ran {
            Backend::Auto => id.to_owned(),
            _ if id == "start-failed-card" => id.to_owned(),
            ran => {
                args.set("other", crate::hardware::api_words(words, ran, os));
                format!("{id}-on")
            }
        };
        words.text_with(&id, Some(&args))
    }

    /// Its buttons' words, each with what pressing it asks, on `os`.
    fn buttons(&self, words: &Translator, os: OperatingSystem) -> Vec<(String, Pressed)> {
        let retry = (words.text("start-failed-retry"), Pressed::Retry);
        match self {
            Notice::Automatic(_, Backend::Auto) => vec![
                (words.text("start-failed-keep-automatic"), Pressed::Keep),
                retry,
            ],
            Notice::Automatic(_, ran) => {
                let mut args = Args::new();
                args.set("api", crate::hardware::api_words(words, *ran, os));
                let keep = words.text_with("start-failed-keep-automatic-on", Some(&args));
                vec![(keep, Pressed::Keep), retry]
            }
            Notice::Cpu(_) => vec![(words.text("start-failed-keep-cpu"), Pressed::Keep), retry],
            Notice::AutomaticAgain => vec![(words.text("start-failed-close"), Pressed::Close)],
        }
    }

    /// What Keep sets: the card and the API to what runs, Automatic's or the CPU's, on the
    /// API it runs on: Automatic where none was left out, else the one left.
    pub fn kept(&self) -> Vec<Change> {
        use apertrust_engine::settings::registry::{ENGINE_ADAPTER, ENGINE_BACKEND};
        let (card, ran) = match self {
            Notice::Cpu(ran) => (
                Change::Set(ENGINE_ADAPTER.id, Value::String(gpu::CPU.into())),
                *ran,
            ),
            Notice::Automatic(_, ran) => (Change::Reset(ENGINE_ADAPTER.id), *ran),
            Notice::AutomaticAgain => (Change::Reset(ENGINE_ADAPTER.id), Backend::Auto),
        };
        let api = match ran {
            Backend::Auto => Change::Reset(ENGINE_BACKEND.id),
            ran => Change::Set(ENGINE_BACKEND.id, Value::String(ran.name().into())),
        };
        vec![card, api]
    }

    /// Draws it over the window's top, `top` points down, under its Toolbar or strip, in
    /// `ctx`: its words, announced once as they appear (a polite live region), then, where
    /// Keep was pressed while `--conf` `held` the card or the API, why nothing was kept, in
    /// the warning colour and announced too, then its buttons. Returns the button pressed.
    pub fn show(&self, ctx: &egui::Context, top: f32, held: bool) -> Option<Pressed> {
        let t = theme(ctx);
        let words = apertrust_ui::translator(ctx);
        let said = self.words(&words, ctx.os());
        let mut args = Args::new();
        args.set("flag", CONF_FLAG);
        let why = held.then(|| words.text_with("start-failed-overridden", Some(&args)));
        let buttons = self.buttons(&words, ctx.os());
        let mut pressed = None;
        egui::Area::new(notice_layer().id)
            .order(notice_layer().order)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, top + t.spacing.l))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(t.colors.raised)
                    .stroke(egui::Stroke::new(t.shape.separator_width, t.colors.divider))
                    .corner_radius(t.shape.radius)
                    .inner_margin(egui::Margin::same(t.spacing.l as i8))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(t.spacing.m, t.spacing.m);
                        let width = WIDTH.min(ctx.content_rect().width() - 4.0 * t.spacing.l);
                        ui.set_max_width(width.max(0.0));
                        let lines = [
                            Some((&said, t.colors.text)),
                            why.as_ref().map(|why| (why, t.colors.warning)),
                        ];
                        for (text, color) in lines.into_iter().flatten() {
                            let galley = ui.painter().layout(
                                text.clone(),
                                egui::FontId::proportional(t.text.body),
                                color,
                                width.max(0.0),
                            );
                            let (rect, label) =
                                ui.allocate_exact_size(galley.size(), egui::Sense::hover());
                            ui.painter().galley(rect.min, galley, color);
                            label.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Label, true, text)
                            });
                            let polite = egui::accesskit::Live::Polite;
                            ctx.accesskit_node_builder(label.id, |node| node.set_live(polite));
                        }
                        ui.horizontal(|ui| {
                            for (text, asks) in &buttons {
                                if Button::new(text).show(ui).clicked() {
                                    pressed = Some(*asks);
                                }
                            }
                        });
                    });
            });
        pressed
    }
}

/// The notice's widest, in points.
const WIDTH: f32 = 480.0;

/// The start notice's layer over the main window, which Tab reaches as the window's own
/// (`actions::focus::window_layer`).
pub fn notice_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("start notice"))
}

/// A paint callback that draws nothing and sets its flag as egui's renderer runs it, which
/// it does only in a render pass into the window's surface texture, once it has one (or a
/// screenshot's, which the app never takes): a frame it skips, the surface lost or out of
/// date, never sets it.
struct Drawn(Arc<AtomicBool>);

impl CallbackTrait for Drawn {
    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        _pass: &mut egui_wgpu::wgpu::RenderPass<'static>,
        _resources: &CallbackResources,
    ) {
        self.0.store(true, Ordering::Release);
    }
}

/// This run's marker until a frame has reached the window, then its removal.
#[derive(Debug, Default)]
pub struct Pending {
    marker: Option<Marker>,
    /// Set as the renderer draws a frame into the window's surface ([`Drawn`]).
    drawn: Arc<AtomicBool>,
    removing: Option<JoinHandle<()>>,
}

impl Pending {
    /// `marker`, written as this run started, or none.
    pub fn new(marker: Option<Marker>) -> Pending {
        Pending {
            marker,
            drawn: Arc::default(),
            removing: None,
        }
    }

    /// Before each frame in `ctx`: once one has reached the window ([`Pending::mark`]), the
    /// marker is removed, on a thread of its own, as no file is written on the interface's
    /// thread; until then a frame is asked for, so another follows one the renderer
    /// skipped, as it does where the window's surface was lost.
    pub fn frame(&mut self, ctx: &egui::Context) {
        if self.marker.is_none() {
            return;
        }
        if !self.drawn.load(Ordering::Acquire) {
            ctx.request_repaint();
            return;
        }
        let Some(marker) = self.marker.take() else {
            return;
        };
        let removing = std::thread::Builder::new()
            .name("start marker".into())
            .spawn(move || marker.remove());
        match removing {
            Ok(handle) => self.removing = Some(handle),
            Err(error) => tracing::warn!(target: "settings", "start marker not removed: {error}"),
        }
    }

    /// In each frame's drawing in `ctx` while the marker waits: [`Drawn`] at the window's
    /// corner, a physical pixel's paint callback that draws nothing and says when the renderer has
    /// drawn the frame into the window's surface. egui's `cumulative_frame_nr` counts a
    /// frame the renderer skipped, finding no surface to draw into, as drawn.
    pub fn mark(&self, ctx: &egui::Context) {
        if self.marker.is_none() || self.drawn.load(Ordering::Acquire) {
            return;
        }
        // A physical pixel, so the renderer, which skips one rounded to no pixel, runs it at
        // any scale.
        let pixel = egui::Vec2::splat(1.0 / ctx.pixels_per_point());
        let corner = egui::Rect::from_min_size(ctx.content_rect().min, pixel);
        let drawn = Drawn(Arc::clone(&self.drawn));
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.add(egui_wgpu::Callback::new_paint_callback(corner, drawn));
    }

    /// The start ends before its window could open for a reason that is not the graphics
    /// device's, as its event loop failing to start: the marker goes at once.
    pub fn abandon(&mut self) {
        if let Some(marker) = self.marker.take() {
            marker.remove();
        }
    }

    /// As the app ends: the removal under way finished, so a quit soon after the start
    /// never leaves the marker behind.
    pub fn finish(&mut self) {
        if self.drawn.load(Ordering::Acquire) {
            self.abandon();
        }
        if let Some(handle) = self.removing.take() {
            let _ = handle.join();
        }
    }

    /// Whether the marker waits for a frame drawn into the window.
    #[cfg(test)]
    pub fn waiting(&self) -> bool {
        self.marker.is_some()
    }
}

#[cfg(test)]
mod tests;
