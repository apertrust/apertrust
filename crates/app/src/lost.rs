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

//! A lost graphics device ends the app with a message (decision 145; `docs/gui.md`, The
//! alerts). The window shares the engine's device (decision 17), so once the driver has
//! lost it nothing the window draws can show, and egui-wgpu's renderer panics on it. The
//! engine ends its own work cleanly; this is the window's part: say so in the system's own
//! alert, which asks no GPU, and leave, the edit being saved.
//!
//! [`Ending::end`] is the one function that does it: what the caller still has to save,
//! the message once, worded by whether the save is known to have landed ([`Saved`]), then
//! [`EXIT_STATUS`]. Three places call it:
//!
//! 1. each frame, before anything is drawn on the device (`App::end_if_lost`, the top of
//!    `logic`), where [`GpuContext::lost`] says the device is lost;
//! 2. the panic hook ([`install_hook`]), for a loss that lands between that check and the
//!    window's paint, which panics inside egui-wgpu: a panic of the main thread while the
//!    device is lost ([`Ending::after_panic`]), which wakes the session and waits for its
//!    save through [`Saves`], the frame's mirror out of reach;
//! 3. the session's own word of it, `SessionError::DeviceLost`, should it arrive first
//!    (`Reaction::DeviceLost`).
//!
//! Nothing reopens the device or starts the app again. The next start says nothing, the
//! edit being saved.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use apertrust_engine::gpu::GpuContext;
use apertrust_engine::session::{Command, LossSaved, Sender, Session};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Locale, Translator};

use crate::platform;

/// The status the app ends with after a lost device: neither a crash, which no signal or
/// panic reports, nor a normal quit's 0, since the person did not ask for it. 1 and 2 are
/// the start's refusals (`launch::run`).
pub(crate) const EXIT_STATUS: i32 = 3;

/// How long the end waits for the session's word of the loss and for the edit's write, the
/// session saving the edit on a thread of its own as it finds the device lost, before it
/// says the last change may not be saved. A write is a small file's: well inside it where the
/// session answers at all, and short enough that a session that cannot is not waited on long.
pub(crate) const SAVE_WAIT: Duration = Duration::from_secs(2);

/// How often the end looks for the session's word while it waits.
const LOOK_EVERY: Duration = Duration::from_millis(10);

/// Whether the edit is known to be on disk once the end has waited for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Saved {
    /// The session told the loss and its write of the edit, if any, is confirmed.
    Yes,
    /// Not confirmed: the session did not answer in time, its write failed, a change was
    /// left unconfirmed (refused for the loss) or a Metadata field's draft unsent, or, after
    /// a panic, which reads none of that, always.
    Unconfirmed,
}

/// What the alert says, in the app's language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Message {
    pub(crate) title: String,
    /// That the edits are saved, or that the last change may not be, and the app must be
    /// opened again.
    pub(crate) body: String,
    /// The driver's own reason, in English.
    pub(crate) detail: String,
    /// The alert's one button.
    pub(crate) button: String,
}

/// What ending asks of the world, which a test stands in for: the system's alert, and
/// the end of the process.
pub(crate) trait Ends: Send + Sync {
    /// Shows `message` in the system's alert, returning once it is closed.
    fn alert(&self, message: &Message);

    /// Ends the process with `status`; a test's returns.
    fn leave(&self, status: i32);
}

/// The system's alert, and the process's exit.
pub(crate) struct System;

impl Ends for System {
    fn alert(&self, message: &Message) {
        let text = format!("{}\n\n{}", message.body, message.detail);
        // In the log first, where the alert shows nothing (Linux without zenity).
        tracing::error!(target: "gpu", "alert: {}: {text}", message.title);
        platform::native_alert(&message.title, &text, &message.button);
    }

    fn leave(&self, status: i32) {
        std::process::exit(status)
    }
}

/// The session as the end after a panic reaches it, from the panicking main thread: that
/// thread may hold the window's locks and can no longer drain the session's events into
/// the mirror, so neither is touched, and nothing here waits on a lock it may hold.
pub(crate) trait Saves: Send + Sync {
    /// Wakes the session, whose next turn, the device being lost, saves the edit.
    fn wake(&self);

    /// Whether that turn has run, the edit handed to the writer and its write waited for.
    fn done(&self) -> bool;
}

/// The engine's session as [`Saves`] reaches it: a [`Sender`] of its own, whose lock
/// nothing panics under, so a panicking thread never holds it, and whose inbox never
/// blocks; and the session's own word of its save ([`LossSaved`]), an atomic.
pub(crate) struct SessionSaves {
    sender: Sender,
    saved: LossSaved,
}

impl SessionSaves {
    pub(crate) fn of(session: &Session) -> SessionSaves {
        SessionSaves {
            sender: session.sender(),
            saved: session.loss_saved(),
        }
    }
}

impl Saves for SessionSaves {
    fn wake(&self) {
        // Changes nothing, and is refused for the loss: only its turn is wanted, as the
        // frame's end has it (`App::finish_lost`).
        self.sender.send(Command::FreeMemory);
    }

    fn done(&self) -> bool {
        self.saved.saved()
    }
}

/// The end of the app for a lost device, shared by the frame and the panic hook.
pub(crate) struct Ending {
    /// The device whose loss it reads: the window's, which the engine shares. None in a
    /// test's app, which has no device.
    gpu: Option<GpuContext>,
    ends: Arc<dyn Ends>,
    /// The app's words as the last frame had them, for a panic to read without the
    /// window's context, which it may hold locked.
    words: Mutex<Option<Arc<Translator>>>,
    /// Whether it has begun: the message is asked once, and every later frame draws nothing.
    begun: AtomicBool,
    /// Whether the session has told the loss itself (`SessionError::DeviceLost`), which it
    /// does after saving the edit: the end waits for it where the window found the loss first.
    told: AtomicBool,
    /// How long the end waits for the session ([`SAVE_WAIT`]).
    wait: Duration,
    /// The session as the end after a panic reaches it; none in a test's app, whose
    /// session is the frame's alone.
    session: Option<Box<dyn Saves>>,
}

impl Ending {
    pub(crate) fn new(gpu: Option<GpuContext>, ends: Arc<dyn Ends>) -> Ending {
        Ending {
            gpu,
            ends,
            words: Mutex::new(None),
            begun: AtomicBool::new(false),
            told: AtomicBool::new(false),
            wait: SAVE_WAIT,
            session: None,
        }
    }

    /// The same, the end after a panic waking `session` and waiting for its save.
    pub(crate) fn saving_with(mut self, session: impl Saves + 'static) -> Ending {
        self.session = Some(Box::new(session));
        self
    }

    /// The same, waiting `wait` for the session, which a test shortens.
    #[cfg(test)]
    pub(crate) fn waiting(mut self, wait: Duration) -> Ending {
        self.wait = wait;
        self
    }

    /// Looks every [`LOOK_EVERY`] for the session's answer, which `look` gives once it has
    /// one, for no longer than the end waits ([`SAVE_WAIT`]): None where it never came.
    pub(crate) fn wait_for<T>(&self, mut look: impl FnMut() -> Option<T>) -> Option<T> {
        let until = Instant::now() + self.wait;
        loop {
            if let Some(answer) = look() {
                return Some(answer);
            }
            if Instant::now() >= until {
                return None;
            }
            std::thread::sleep(LOOK_EVERY);
        }
    }

    /// Runs `f` with the window's submit gate free where this thread holds it, as the
    /// window's callbacks do (`launch::Gated`): the session's turn under way may wait for the
    /// gate to submit before it reaches the turn that saves the edit, so the end waits with
    /// it free. The gate is held again after `f`, where `f` returns at all.
    pub(crate) fn released<R>(&self, f: impl FnOnce() -> R) -> R {
        match &self.gpu {
            Some(gpu) => gpu.gate.released(f),
            None => f(),
        }
    }

    /// The session has told the loss itself.
    pub(crate) fn session_told(&self) {
        self.told.store(true, Ordering::Release);
    }

    /// Whether the session has told the loss, its save of the edit then done.
    pub(crate) fn was_told(&self) -> bool {
        self.told.load(Ordering::Acquire)
    }

    /// Notes the app's words, which the message is said in.
    pub(crate) fn words(&self, words: Arc<Translator>) {
        *self.words.lock().unwrap_or_else(PoisonError::into_inner) = Some(words);
    }

    /// Why the device is lost, as the driver reported it, once it is.
    pub(crate) fn reason(&self) -> Option<String> {
        let gpu = self.gpu.as_ref()?;
        gpu.lost().map(str::to_owned)
    }

    /// Whether the end has begun, from which no frame draws anything.
    pub(crate) fn begun(&self) -> bool {
        self.begun.load(Ordering::Acquire)
    }

    /// The message for `reason`, in the words last noted (British English before any), the
    /// body saying the edits are saved where `saved` says so.
    pub(crate) fn message(&self, reason: &str, saved: Saved) -> Message {
        let noted = self.words.lock().unwrap_or_else(PoisonError::into_inner);
        let words = noted
            .clone()
            .unwrap_or_else(|| Arc::new(Translator::new(Locale::EnGb)));
        let mut args = Args::new();
        args.set("reason", reason);
        Message {
            title: words.text("alert-lost-title"),
            body: words.text(match saved {
                Saved::Yes => "alert-lost-message",
                Saved::Unconfirmed => "alert-lost-message-unsaved",
            }),
            detail: words.text_with("alert-lost-detail", Some(&args)),
            button: words.text("alert-lost-button"),
        }
    }

    /// The device is lost, for `reason`: runs `save`, what the caller has to write and to
    /// wait for before the app goes, which says whether the edit is known to be saved; says
    /// so in the system's alert, once, worded by it; and leaves with [`EXIT_STATUS`]. A
    /// second call, from the window's step or the panic hook while the first is under way,
    /// does nothing.
    pub(crate) fn end(&self, reason: &str, save: impl FnOnce() -> Saved) {
        if self.begun.swap(true, Ordering::AcqRel) {
            return;
        }
        tracing::error!(target: "gpu", "ending for a lost graphics device: {reason}");
        let saved = save();
        self.ends.alert(&self.message(reason, saved));
        self.ends.leave(EXIT_STATUS);
    }

    /// A panic on a thread that is the main one (`on_main`): where the device is lost it
    /// is the window's renderer failing on it, so the app ends as a lost device does, and
    /// this says so, returning true; any other panic is not ours (false), and goes on as
    /// the panic hook before this one had it, a panic while the end is under way
    /// included.
    pub(crate) fn after_panic(&self, on_main: bool) -> bool {
        // Another thread's panic is that thread's: the engine's is caught by the session,
        // and ending from a thread that is not the main one would show an alert from it.
        if !on_main || self.begun() {
            return false;
        }
        let Some(gpu) = &self.gpu else {
            return false;
        };
        let Some(reason) = gpu.lost().map(str::to_owned) else {
            return false;
        };
        // The main thread holds the submit gate through each of the window's callbacks
        // (`launch::Gated`), and a turn of the session's under way may wait for it before
        // the turn that saves: the gate is free while the end runs, which leaves the
        // process before taking it again.
        gpu.gate
            .released(|| self.end(&reason, || self.save_after_panic()));
        true
    }

    /// What the end after a panic waits for: the session woken, as the frame's end wakes
    /// it, and its own word that it saved, bounded as the frame's end is ([`SAVE_WAIT`]).
    /// What the window had open is not written, a panic leaving nothing to write it with.
    /// The message says only that the edit may not be saved even when the session saved:
    /// whether its write failed, or it refused a change for the loss, reaches the mirror
    /// alone, which a panic leaves undrained.
    fn save_after_panic(&self) -> Saved {
        if let Some(session) = &self.session {
            if !session.done() {
                session.wake();
            }
            if self.wait_for(|| session.done().then_some(())).is_none() {
                let wait = self.wait;
                tracing::error!(target: "gpu", "the session did not save for the loss in {wait:?}");
            }
        }
        Saved::Unconfirmed
    }
}

/// Makes the end the panic hook's for the main thread's panics while the device is lost,
/// the hook there was before it left for every other. Called once, from the main thread,
/// where the app is made.
pub(crate) fn install_hook(ending: Arc<Ending>) {
    let main = std::thread::current().id();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if ending.after_panic(std::thread::current().id() == main) {
            tracing::error!(target: "gpu", "a panic after the device was lost: {info}");
        } else {
            before(info);
        }
    }));
}

/// The variable a debug build reads to rehearse the loss, in seconds: the device is
/// destroyed that long after the window opens, which wgpu reports lost as a driver's reset
/// is (`docs/gui.md`, The alerts).
#[cfg(debug_assertions)]
pub(crate) const REHEARSE: &str = "APERTRUST_LOSE_DEVICE";

/// A debug build with [`REHEARSE`] set destroys the window's device after that many
/// seconds, for a hand check of the message on a machine whose driver never resets.
#[cfg(debug_assertions)]
pub(crate) fn rehearse(gpu: &GpuContext, ctx: &eframe::egui::Context) {
    let Some(seconds) = std::env::var(REHEARSE)
        .ok()
        .and_then(|seconds| seconds.parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
    else {
        return;
    };
    tracing::warn!(target: "gpu", "{REHEARSE}: the graphics device is destroyed in {seconds} s");
    let (gpu, ctx) = (gpu.clone(), ctx.clone());
    let spawned = std::thread::Builder::new()
        .name("lose-device".to_owned())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
            gpu.device.destroy();
            // The driver's report reaches the context at the first poll after.
            let _ = gpu.poll(eframe::egui_wgpu::wgpu::PollType::Poll);
            ctx.request_repaint();
        });
    if let Err(e) = spawned {
        tracing::warn!(target: "gpu", "{REHEARSE} not run: {e}");
    }
}

#[cfg(test)]
mod tests;
