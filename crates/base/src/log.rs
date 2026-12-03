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

//! Apertrust's diagnostics, the way darktable has them (architecture decision 44):
//! silent but for warnings and errors, unless a domain is switched on with `-d`, as in
//! darktable's `-d perf`. Every line is the seconds since start, the domain in
//! brackets and a short phrase, the fact first and its details as `key: value`, within
//! [`WIDTH`] columns in the common case (decision 44):
//!
//! ```text
//!     0.1301 [perf] decoded DSC0042.ARW in 93 ms
//!     0.4430 [pipe] plan: export, 8 ops, 22 passes, 9600×6376 RGBA
//!     0.6200 [gpu] warning: software adapter: llvmpipe, rendering is slow
//! ```
//!
//! Library crates log with `tracing`, naming the domain as the target: `debug!` for a
//! domain's lines, `trace!` for the detail `-d verbose` adds, and `warn!` and `error!`,
//! which always show. Other crates' lines, rawler's through the `log` crate, are
//! condensed to the width unless `verbose` is on ([`condense`]), an error kept whole on
//! [`one_line`], and a line repeated is written once with how often it repeated.
//! rawler's lens lookups are the raw domain's: Apertrust does not use the lens yet.
//! arboard's fallback to the X11 clipboard on Wayland shows only with `verbose`, and so do
//! sctk-adwaita's button-layout warnings, of the frame it draws on GNOME's Wayland.
//! Binaries call [`init`] with their `-d` switches, keeping the [`Logging`] it returns,
//! then [`starting`] with the [`Program`] that [`program!`](crate::program) names, which
//! prints the [`banner()`] when a domain is on.
//!
//! The app also keeps the session's lines in memory for its log window while the
//! `log.keep` setting is on ([`Kept`]): the same lines, for the domains `log.domains`
//! names and those `-d` turned on, warnings and errors always.

mod banner;
mod kept;

pub use banner::{
    Item, Program, REPOSITORY, about, accesskit, banner, command_line, egui, full_version,
    given_command_line, kernels, languages, onnx_runtime, print_version, rawler, starting,
    version_asked, wgpu,
};
pub use kept::{CAPACITY, Cursor, Kept, Line, Read, Severity};

use std::fmt;
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tracing::level_filters::LevelFilter;
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_log::NormalizeEvent;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::layer::{Context, Filter, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

/// A kind of diagnostics that `-d` switches on.
///
/// It is also the type of the options of the `log.domains` setting (decision 43; [`Kept`]):
/// the domains the app keeps a log of, then [`Domain::VERBOSE`], which is no domain of
/// [`DOMAINS`] but the detail `-d verbose` adds. `golden` is none of them: it is the
/// harness's alone, and the app writes no line of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Domain {
    pub name: &'static str,
    pub about: &'static str,
}

impl Domain {
    pub const GPU: Domain = Domain {
        name: "gpu",
        about: "the adapter in use, its limits and wgpu's own messages",
    };
    pub const RAW: Domain = Domain {
        name: "raw",
        about: "decoding: the camera, sensor, levels and white balance",
    };
    pub const PIPE: Domain = Domain {
        name: "pipe",
        about: "the plan: operations in order, their images and passes",
    };
    pub const PERF: Domain = Domain {
        name: "perf",
        about: "timings: decoding, uploading, compiling, each pass, writing",
    };
    pub const MEMORY: Domain = Domain {
        name: "memory",
        about: "GPU buffers: what is allocated, and how much",
    };
    pub const GOLDEN: Domain = Domain {
        name: "golden",
        about: "the harness: darktable-cli runs and cached references",
    };
    pub const SETTINGS: Domain = Domain {
        name: "settings",
        about: "the user data folder, how it was chosen, and each read and write of settings",
    };
    pub const CONTROL: Domain = Domain {
        name: "control",
        about: "background jobs: each added, run, discarded or cancelled, its queue and priority",
    };
    pub const EVENT: Domain = Domain {
        name: "event",
        about: "the session's events: each sent, with its numbers, and each drain; signal too",
    };
    /// `-d verbose`'s detail for the domains on, `trace!`'s lines: an option of
    /// `log.domains`, never one of [`DOMAINS`].
    pub const VERBOSE: Domain = Domain {
        name: "verbose",
        about: "detail for the domains on: each parameter, each buffer, each pass",
    };
}

pub const DOMAINS: &[Domain] = &[
    Domain::GPU,
    Domain::RAW,
    Domain::PIPE,
    Domain::PERF,
    Domain::MEMORY,
    Domain::GOLDEN,
    Domain::SETTINGS,
    Domain::CONTROL,
    Domain::EVENT,
];

/// The options of `log.domains`, kept by their names, in `-d`'s order: every domain but
/// `golden`, then `verbose`.
impl crate::settings::Choice for Domain {
    const OPTIONS: &'static [(Domain, &'static str)] = &[
        (Domain::GPU, Domain::GPU.name),
        (Domain::RAW, Domain::RAW.name),
        (Domain::PIPE, Domain::PIPE.name),
        (Domain::PERF, Domain::PERF.name),
        (Domain::MEMORY, Domain::MEMORY.name),
        (Domain::SETTINGS, Domain::SETTINGS.name),
        (Domain::CONTROL, Domain::CONTROL.name),
        (Domain::EVENT, Domain::EVENT.name),
        (Domain::VERBOSE, Domain::VERBOSE.name),
    ];
}

/// Other names of domains, as darktable's `-d signal` for its signals: each turns on the
/// domain it names (decision 59).
pub const ALIASES: &[(&str, &str)] = &[("signal", "event")];

/// Help text for a binary's `-d` option.
pub fn help() -> String {
    let mut text = String::from(
        "Switch on a debug domain, as darktable's -d; repeat for more. `all` switches on \
         every domain, `verbose` adds detail to those on. Domains:",
    );
    for domain in DOMAINS {
        text.push_str(&format!(" {} ({});", domain.name, domain.about));
    }
    text.pop();
    text.push('.');
    text
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no debug domain {0:?}; the domains are {list}, all and verbose", list = names())]
    UnknownDomain(String),
    #[error("logging is already set up")]
    AlreadySet,
}

fn names() -> String {
    DOMAINS
        .iter()
        .map(|domain| domain.name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Which domains are on, from `-d` switches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Switches {
    pub domains: Vec<&'static str>,
    pub verbose: bool,
}

impl Switches {
    pub fn parse<S: AsRef<str>>(switches: &[S]) -> Result<Self, Error> {
        let mut parsed = Self::default();
        for switch in switches {
            for name in switch.as_ref().split(',').map(str::trim) {
                match name {
                    "all" => parsed.domains = DOMAINS.iter().map(|d| d.name).collect(),
                    "verbose" => parsed.verbose = true,
                    _ => {
                        let name = ALIASES
                            .iter()
                            .find(|(alias, _)| *alias == name)
                            .map_or(name, |(_, domain)| domain);
                        let domain = DOMAINS
                            .iter()
                            .find(|d| d.name == name)
                            .ok_or_else(|| Error::UnknownDomain(name.to_owned()))?;
                        if !parsed.domains.contains(&domain.name) {
                            parsed.domains.push(domain.name);
                        }
                    }
                }
            }
        }
        Ok(parsed)
    }

    /// Whether a line shows: a warning or an error from anywhere; a domain's own line
    /// when the domain is on, its detail too when verbose; wgpu's messages only with
    /// `gpu` and `verbose`, since they are many. Targets match exactly, so the domain
    /// `raw` never lets rawler's own debug lines through.
    fn admits(&self, target: &str, level: Level) -> bool {
        if level <= Level::WARN {
            return true;
        }
        if self.domains.contains(&target) {
            return level <= Level::DEBUG || self.verbose;
        }
        let wgpu = target.starts_with("wgpu_core") || target.starts_with("wgpu_hal");
        wgpu && self.verbose && self.domains.contains(&"gpu") && level <= Level::INFO
    }

    /// rawler's lens lookups are the raw domain's lines, not warnings: Apertrust does not
    /// use the lens yet, so they show only with `raw` on. arboard's clipboard fallback is
    /// detail, shown only with `verbose` ([`is_clipboard_fallback`]), as are sctk-adwaita's
    /// button-layout warnings ([`is_button_layout`]).
    fn admits_event(&self, event: &Event<'_>) -> bool {
        let normalized = event.normalized_metadata();
        let metadata = normalized.as_ref().unwrap_or_else(|| event.metadata());
        let target = metadata.target();
        if target.starts_with("rawler") {
            return self.domains.contains(&"raw") || !is_lens(&message_of(event));
        }
        if target.starts_with("sctk_adwaita") {
            return self.verbose || !is_button_layout(&message_of(event));
        }
        !target.starts_with("arboard") || self.verbose || !is_clipboard_fallback(&message_of(event))
    }
}

impl<S> Filter<S> for Switches {
    fn enabled(&self, metadata: &Metadata<'_>, _: &Context<'_, S>) -> bool {
        self.admits(metadata.target(), *metadata.level())
    }

    fn event_enabled(&self, event: &Event<'_>, _: &Context<'_, S>) -> bool {
        self.admits_event(event)
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(match (self.domains.is_empty(), self.verbose) {
            (true, _) => LevelFilter::WARN,
            (false, false) => LevelFilter::DEBUG,
            (false, true) => LevelFilter::TRACE,
        })
    }
}

/// An event's message, as a crate wrote it.
fn message_of(event: &Event<'_>) -> String {
    struct Message(String);
    impl tracing::field::Visit for Message {
        fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
            if field.name() == "message" {
                self.0 = value.to_owned();
            }
        }
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
            if field.name() == "message" {
                self.0 = format!("{value:?}");
            }
        }
    }
    let mut message = Message(String::new());
    event.record(&mut message);
    message.0
}

/// Sends every log line to stderr from now on, wgpu's and rawler's `log` messages
/// included. `RUST_LOG`, when set, replaces the switches with its own filter. With a
/// domain on, or `RUST_LOG`, [`starting`] then prints the banner. Keep what it returns
/// until the program ends: dropped, it writes how often the last line repeated.
///
/// Beside stderr's it sets up the log the app keeps in memory ([`Kept`]), which keeps
/// nothing and costs nothing until [`Kept::keep`] turns it on.
pub fn init<S: AsRef<str>>(switches: &[S]) -> Result<Logging, Error> {
    let switches = Switches::parse(switches)?;
    let developer_filter = std::env::var("RUST_LOG")
        .ok()
        .and_then(|value| EnvFilter::try_new(value).ok());
    let shown = !switches.domains.is_empty() || developer_filter.is_some();
    let whole = switches.verbose || developer_filter.is_some();
    let start = Instant::now();
    let (lines, shared) = layer(start, whole, std::io::stderr);
    let (kept_lines, kept) = kept::layer(start, switches.clone());
    let registry = tracing_subscriber::registry().with(kept_lines);
    match developer_filter {
        Some(filter) => registry.with(lines.with_filter(filter)).try_init(),
        None => registry.with(lines.with_filter(switches)).try_init(),
    }
    .map_err(|_| Error::AlreadySet)?;
    banner::SHOWN.store(shown, Ordering::Relaxed);
    Ok(Logging { shared, kept })
}

/// The layer that writes the lines to `writer`, their seconds counted from `start`, other
/// crates' whole when `whole`, and the state they share.
fn layer<S, W>(start: Instant, whole: bool, writer: W) -> (impl Layer<S>, Arc<Shared>)
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let shared = Arc::new(Shared::new(start, whole));
    let lines = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .event_format(Lines(shared.clone()));
    (lines, shared)
}

/// Logging, set up by [`init`]: dropped, it writes how often the last line repeated.
#[must_use = "dropped, it ends the count of a repeated line"]
pub struct Logging {
    shared: Arc<Shared>,
    kept: Kept,
}

impl Logging {
    /// The log kept in memory, off until the app turns it on.
    pub fn kept(&self) -> Kept {
        self.kept.clone()
    }
}

impl Drop for Logging {
    fn drop(&mut self) {
        if let Some(line) = self.shared.repeats() {
            let _ = std::io::stderr().lock().write_all(line.as_bytes());
        }
    }
}

/// The columns a line fits in the common case, its time and domain included; other
/// crates' lines are cut to it unless `verbose` is on.
pub const WIDTH: usize = 100;

/// What every line of one writer shares: stderr's, or the log kept in memory.
struct Shared {
    start: Instant,
    /// Whether other crates' lines show whole: under `verbose`, or `RUST_LOG`. Fixed for
    /// stderr; the kept log's follows its own switches.
    whole: AtomicBool,
    last: Mutex<Last>,
}

/// The last line another crate wrote, to count its repeats rather than write them.
#[derive(Default)]
struct Last {
    /// Its target, level and message as the crate wrote it; `None` after a line of ours.
    key: Option<(String, Level, String)>,
    /// What was written after the time, for the line that says how often it repeated.
    written: String,
    repeats: usize,
    /// The time of the last repeat.
    at: f64,
}

impl Shared {
    fn new(start: Instant, whole: bool) -> Shared {
        Shared {
            start,
            whole: AtomicBool::new(whole),
            last: Mutex::new(Last::default()),
        }
    }

    fn last(&self) -> std::sync::MutexGuard<'_, Last> {
        self.last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The line saying how often the last one repeated, if it did, and the count ended.
    fn repeats(&self) -> Option<String> {
        let mut last = self.last();
        let line = last.repeated();
        *last = Last::default();
        line
    }

    /// Writes the line for an event of `metadata`, whose fields `fields` writes, to
    /// `writer`, after the line saying how often the last one repeated where this one ends
    /// the count; nothing for another repeat of it. darktable's line: seconds since start,
    /// the domain, the message.
    fn write(
        &self,
        metadata: &Metadata<'_>,
        fields: &mut dyn FnMut(Writer<'_>) -> fmt::Result,
        mut writer: Writer<'_>,
    ) -> fmt::Result {
        let seconds = self.start.elapsed().as_secs_f64();
        let (target, level) = (metadata.target(), *metadata.level());
        let label = match level {
            Level::ERROR => "error: ",
            Level::WARN => "warning: ",
            _ => "",
        };
        let domain = domain_of(target);
        if DOMAINS.iter().any(|domain| domain.name == target) {
            if let Some(repeats) = self.repeats() {
                writer.write_str(&repeats)?;
            }
            write!(writer, "{seconds:10.4} [{domain}] {label}")?;
            fields(writer.by_ref())?;
            return writeln!(writer);
        }
        let mut message = String::new();
        fields(Writer::new(&mut message))?;
        let whole = self.whole.load(Ordering::Relaxed);
        // rawler's lens lookups, one line however often it says so for one lookup.
        // Its warnings come from more than one of rawler's modules.
        let lens = !whole && is_lens(&message);
        if lens {
            message = LENS.to_owned();
        }
        let from = if lens { domain } else { target };
        let key = Some((from.to_owned(), level, message.clone()));
        let mut last = self.last();
        if last.key == key {
            if !lens {
                last.repeats += 1;
                last.at = seconds;
            }
            // An empty write writes no line.
            return Ok(());
        }
        drop(last);
        if let Some(repeats) = self.repeats() {
            writer.write_str(&repeats)?;
        }
        let label = if lens { "" } else { label };
        let prefix = format!("{seconds:10.4} [{domain}] {label}");
        let text = if whole || lens {
            message
        } else if level == Level::ERROR {
            // An error whole, its cause last.
            one_line(&message)
        } else {
            condense(&message, WIDTH.saturating_sub(prefix.chars().count()))
        };
        let mut last = self.last();
        last.key = key;
        last.written = format!("[{domain}] {label}{text}");
        writeln!(writer, "{prefix}{text}")
    }
}

impl Last {
    /// The line saying how often it repeated, if it did.
    fn repeated(&self) -> Option<String> {
        (self.repeats > 0).then(|| {
            format!(
                "{:10.4} {} (repeated {}×)\n",
                self.at, self.written, self.repeats
            )
        })
    }
}

/// stderr's lines, as [`Shared::write`] writes them.
struct Lines(Arc<Shared>);

impl<S, N> FormatEvent<S, N> for Lines
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let normalized = event.normalized_metadata();
        let metadata = normalized.as_ref().unwrap_or_else(|| event.metadata());
        let mut fields = |writer: Writer<'_>| ctx.field_format().format_fields(writer, event);
        self.0.write(metadata, &mut fields, writer)
    }
}

/// rawler's lens lookups, as one line: it cannot tell the lens, either because its
/// database lacks it, which it says up to three times for one lookup, each asking for an
/// issue at dnglab's, or because the raw carries no lens data.
const LENS: &str = "lens: not identified by rawler";

fn is_lens(message: &str) -> bool {
    [
        "Found multiple (",
        "No lens definition found in database",
        "Lens resolver found no matching lens",
        // rawler 0.8's decoders, when a raw carries no lens to look up: Panasonic's
        // (rw2.rs), Olympus's (orf.rs), Canon's and Olympus's makernote (cr2.rs, orf.rs)
        // and Nikon's (nef.rs).
        "No lens data available",
        "No lens data found",
        "Camera settings in makernote not found, no lens data available",
        "Failed to read lens information",
    ]
    .iter()
    .any(|start| message.starts_with(start))
}

/// sctk-adwaita's warnings about the desktop's button layout, as it reads it for the frame
/// it draws with the system's title bar on GNOME's Wayland: GNOME's default layout,
/// `:minimize,maximize,close`, has an empty side, which it warns of at every start as a
/// button it does not know. The frame is drawn all the same.
fn is_button_layout(message: &str) -> bool {
    ["Ignoring unknown button type", "No valid buttons found"]
        .iter()
        .any(|start| message.starts_with(start))
}

/// arboard's warning that it falls back to the X11 clipboard, on a Wayland compositor
/// without the data-control protocol, as GNOME's: egui's other clipboard,
/// smithay-clipboard, carries copy and paste on Wayland, so it reports nothing a person
/// needs.
fn is_clipboard_fallback(message: &str) -> bool {
    message.starts_with("Tried to initialize the wayland data control protocol clipboard")
}

/// Text over several lines on one, as wgpu's errors are written: "Validation Error",
/// "Caused by:", then each cause, the innermost last.
pub fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Another crate's line as a person reads it at a glance, within `room` characters:
/// rawler's request to report an issue left out, on [`one_line`], cut with "…" where it
/// is longer, its innermost cause kept. `-d verbose` shows them whole.
pub fn condense(message: &str, room: usize) -> String {
    const ISSUE: &str = "Please open an issue at https://github.com/dnglab/dnglab/issues";
    let message = message.split(ISSUE).next().unwrap_or(message);
    let line = one_line(message);
    let room = room.max(20);
    let width = |text: &str| text.chars().count();
    if width(&line) <= room {
        return line;
    }
    let lines: Vec<&str> = message
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    match lines.split_last() {
        Some((cause, rest)) if !rest.is_empty() && width(cause) + 20 <= room => {
            let head = cut(&rest.join(" "), room - width(cause) - 1);
            format!("{head} {cause}")
        }
        _ => cut(&line, room),
    }
}

/// `text` within `room` characters, ending in "…" when it is cut.
fn cut(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(room.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('…');
    cut
}

/// The domain a target belongs to: a domain's own name, or the crate that logged.
fn domain_of(target: &str) -> &str {
    let krate = target.split("::").next().unwrap_or(target);
    match krate {
        "wgpu" | "wgpu_core" | "wgpu_hal" | "wgpu_types" | "naga" => "gpu",
        "rawler" => "raw",
        _ => krate,
    }
}

#[cfg(test)]
mod tests;
