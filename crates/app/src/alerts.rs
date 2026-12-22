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

//! The app's confirmations (`docs/gui.md`, Dialogs and alerts; decision 41): the system's
//! alerts, asked through the dialog host and answered on a later frame. Fifteen so far:
//!
//! - **Export's overwrite question** ([`Purpose::Overwrite`]): Export asks before it
//!   replaces files, as darktable does, from the Export tool or Export Again.
//! - **The quit alert** ([`Purpose::Quit`]): Quit or Close Window while a job the user
//!   started runs, or after the edit's last write failed. The decision is [`Guard`], a
//!   small machine the tests drive: it waits for a write of the edit under way, asks once,
//!   lets the app leave when nothing runs and the edit is saved, and after a yes waits for
//!   the jobs that cannot be stopped.
//! - **Why the edit is not saved** ([`Purpose::Save`]): the Toolbar's save warning
//!   pressed, with Try Again.
//! - **Why a drop opens nothing** ([`Purpose::Refused`]): what was dropped onto the window
//!   is neither a folder nor a raw, or is an edit whose photo is not beside it.
//! - **Discard History** ([`Purpose::Discard`]): Edit › Discard History… and the History
//!   section's ⋯ ask before the edit's history is cleared, as darktable does
//!   (`ask_before_discard`).
//! - **Compress the history** ([`Purpose::Compress`]): Compress History asks first
//!   whenever the History end is not at the last step, since it then removes the steps
//!   after it, all of them at Original; a step's Compress up to Here asks first whenever
//!   steps follow the step.
//! - **Already running** ([`Purpose::Running`]): a second start on the user data folder
//!   with flags for one run is refused (decision 89), and the instance's window, brought
//!   forward, says to quit it first.
//! - **Update a tool's preset** ([`Purpose::UpdatePreset`]): darktable's "update preset?"
//!   (decision 106; `presets.rs`), and **why it was not written** ([`Purpose::PresetFailed`]).
//! - **Delete a style** ([`Purpose::DeleteStyle`]): the Styles tool's Delete Style… asks
//!   first (decision 106).
//! - **Delete a workspace** ([`Purpose::DeleteWorkspace`]): Customise Workspace's Delete…
//!   asks first (decision 96).
//! - **A workspace file not imported** ([`Purpose::WorkspaceNotImported`]): Customise
//!   Workspace's Import Workspace… says why the file chosen is no workspace, could not be
//!   read, or the workspace could not be saved, and adds nothing (decision 96).
//! - **Clear Metadata Fields** ([`Purpose::ClearMetadata`]): the Metadata tool's ⋯ asks
//!   before it clears the fields of the photos described, with their count (decision 110).
//! - **Open the Apertrust Guide?** ([`Purpose::Help`]): Help asks before it first opens
//!   the Guide at its address, and again once the address changes (decision 97; `help`).
//! - **Get the sample photos?** ([`Purpose::Samples`]): Help › Get Sample Photos… asks
//!   before it downloads them, naming their size and folder, and **why they were not got**
//!   ([`Purpose::SamplesFailed`]) once their job fails (decision 129; `samples`). Where
//!   their folder is there already it asks **Get the sample photos again?**
//!   ([`Purpose::SamplesAgain`]): Open Folder, Get Again or Cancel.
//! - **Check for Updates…'s answer** ([`Purpose::Update`], [`Purpose::UpdateTold`]): a newer
//!   version, with buttons that open its notes and the download page where that is the way
//!   to get it, Later, which hides the Toolbar's Update button, and Close, or, once an
//!   update is in place and the quit after it declined, that it is installed, with Restart
//!   and Later; or that no newer version is, or why no check could be made (decision 149;
//!   `update`).
//!
//! One alert is up at a time ([`Alerts`]); the words are Fluent messages handed over as
//! text.

use std::path::Path;

use apertrust_ui::alert::{Request, Role};
use apertrust_ui::i18n::Args;
use apertrust_ui::{tr, translator};
use eframe::egui;

use apertrust_engine::jobs::JobId;
use apertrust_engine::session::StepId;
use apertrust_engine::sidecar;

use crate::dialog_host::{Answer, AppDialogs, Ask};
use crate::dropped::Refusal;
use crate::history::Drops;
use crate::jobs::{Mirror, Running};

/// What an alert is asked for, which says what its answer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Export would replace files already there: yes sends the export.
    Overwrite,
    /// A job the user started runs, or the edit's last write failed: yes stops the jobs
    /// that can be stopped and quits once the others have finished.
    Quit,
    /// The edit's last write failed: yes writes it again.
    Save,
    /// A drop opened nothing: the alert only says why.
    Refused,
    /// Discard History was asked for: yes sends it.
    Discard,
    /// Compress History was asked for with the History end before the last step, or
    /// Compress up to Here with steps after its step: yes sends it.
    Compress,
    /// A second start with flags for one run was refused: the alert only says so.
    Running,
    /// A tool's preset is to be updated with its values now: yes writes it.
    UpdatePreset,
    /// A tool's preset could not be written: the alert only says why.
    PresetFailed,
    /// A style is to be deleted: yes removes its file.
    DeleteStyle,
    /// A workspace of the person's own is to be deleted: yes removes its file.
    DeleteWorkspace,
    /// A workspace file could not be imported: the alert only says why.
    WorkspaceNotImported,
    /// The Metadata tool's fields are to be cleared: yes clears them.
    ClearMetadata,
    /// Help is to open the Apertrust Guide at an address not agreed to yet: yes opens it
    /// and keeps the address.
    Help,
    /// The sample photos are to be downloaded: yes gets them.
    Samples,
    /// The sample photos could not be got: the alert only says why.
    SamplesFailed,
    /// The sample photos' folder is there already: the first button opens it, the second
    /// gets them again over it.
    SamplesAgain,
    /// Check for Updates… found a newer version: each button before Close opens a link, its
    /// notes or the download page (`update::links`).
    Update,
    /// Check for Updates… found no newer version, or could not check: the alert only says
    /// so.
    UpdateTold,
}

/// The open photo's edit as Quit finds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edit<'a> {
    /// On disk, or nothing to save.
    #[default]
    Saved,
    /// A write the session was handed is not yet confirmed: Quit waits for it.
    Writing,
    /// The last write failed, for this reason: Quit asks.
    Failed(&'a str),
}

/// The alert asked and not yet answered, if one.
#[derive(Debug, Default)]
pub struct Alerts {
    pending: Option<Purpose>,
}

impl Alerts {
    /// What the alert up is for, if one is.
    pub fn pending(&self) -> Option<Purpose> {
        self.pending
    }

    /// Asks `request` for `purpose` through `dialogs`, over the window of the main
    /// context `ctx`, and says what came of it: [`Ask::Busy`] while another alert is up,
    /// nothing asked then; [`Ask::Failed`] for a request that cannot be shown. Only
    /// [`Ask::Shown`] leaves an alert up.
    pub fn ask(
        &mut self,
        dialogs: &mut AppDialogs,
        purpose: Purpose,
        request: &Request,
        ctx: &egui::Context,
    ) -> Ask {
        if self.pending.is_some() {
            return Ask::Busy;
        }
        if let Err(why) = request.check() {
            tracing::error!(target: "gpu", "alert not shown: {why:?}");
            return Ask::Failed;
        }
        let asked = dialogs.ask(request, ctx);
        if asked == Ask::Shown {
            self.pending = Some(purpose);
        }
        asked
    }

    /// The alert's answer, with what it was asked for, once it has gone.
    pub fn answered(&mut self, dialogs: &mut AppDialogs) -> Option<(Purpose, Answer)> {
        let answer = dialogs.answer()?;
        Some((self.pending.take()?, answer))
    }
}

/// "Export in overwrite mode?": Overwrite, which destroys and has no key, or Cancel, the
/// default, which Return and Escape both press, and Don't ask again. The answers are
/// Overwrite's index 0 (the yes) and Cancel's 1. With the setting `held` by `--conf`
/// ([`Question::held`]) there is no box, since ticking it would do nothing.
pub fn overwrite_request(ctx: &egui::Context, held: bool) -> Request {
    let request = Request::new(
        tr(ctx, "alert-overwrite-title"),
        tr(ctx, "alert-overwrite-message"),
    )
    .button(tr(ctx, "alert-overwrite-button"), Role::Destructive)
    .button(tr(ctx, "alert-cancel"), Role::Cancel)
    .default_button(1);
    if held {
        request
    } else {
        request.suppression(tr(ctx, "alert-overwrite-suppress"))
    }
}

/// Whether a question with Don't ask again is asked: Export's and Export Again's overwrite
/// question, darktable's "ask before exporting in overwrite mode"
/// (`export.ask_before_overwrite`), and Discard History's, darktable's "ask before
/// discarding history" (`history.ask_before_discard`), each on at first. A yes with Don't
/// ask again ticked turns it off, for good, as it is kept in the settings, unless `--conf`
/// holds the setting for the run: then the store would refuse the write, so the run goes
/// on asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question {
    purpose: Purpose,
    ask: bool,
    held: bool,
}

impl Question {
    /// The overwrite question as the settings have it, `held` being whether `--conf` sets
    /// it for this run.
    pub fn overwrite(ask: bool, held: bool) -> Question {
        Question {
            purpose: Purpose::Overwrite,
            ask,
            held,
        }
    }

    /// Discard History's question, as [`Question::overwrite`].
    pub fn discard(ask: bool, held: bool) -> Question {
        Question {
            purpose: Purpose::Discard,
            ask,
            held,
        }
    }

    /// Whether `--conf` sets the setting for this run, so that ticking the box would do
    /// nothing and the alert shows none.
    pub fn held(self) -> bool {
        self.held
    }

    /// Whether a question the alert would ask is asked.
    pub fn asks(self) -> bool {
        self.ask
    }

    /// The answer to an alert asked for `purpose`: a yes to this question with its box
    /// ticked stops the asking. A no with the box ticked changes nothing: the person did
    /// not go ahead. Another question's answer changes nothing.
    pub fn answered(&mut self, purpose: Purpose, answer: Answer) {
        if purpose == self.purpose && answer.confirmed() && answer.ticked() && !self.held {
            self.ask = false;
        }
    }
}

/// The photo Discard History… acts on: the number of its open, and whether it is open for
/// viewing only because part of its edit's history cannot be read, which asks in words of
/// its own and starts the history afresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Discarding {
    pub open: u64,
    pub unreadable: bool,
}

/// What Discard History… does now ([`discard`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discard {
    /// Ask first, answered on a later frame.
    Ask(Discarding),
    /// Send it at once: the question is off.
    Send(Discarding),
    /// Nothing: no photo is open, or the question would be asked where the platform shows
    /// no alert, which leaves the items disabled ([`discard_runs`]).
    Nothing,
}

/// Whether Discard History asks first on a photo: while `question` is on, and always on
/// an `unreadable` edit, since nothing takes back starting it afresh.
pub fn discard_asks(question: Question, unreadable: bool) -> bool {
    unreadable || question.asks()
}

/// Whether Discard History… can run where the history gives it something to do: where the
/// platform shows alerts (`alerts`), and where it shows none only where nothing would be
/// asked. Its items are drawn disabled otherwise, saying why, as Export's On conflict ›
/// Overwrite is.
pub fn discard_runs(question: Question, unreadable: bool, alerts: bool) -> bool {
    alerts || !discard_asks(question, unreadable)
}

/// What Discard History… does on `photo`, the one open, if any, with `question` as the
/// settings have it and `alerts` whether the platform shows alerts.
pub fn discard(photo: Option<Discarding>, question: Question, alerts: bool) -> Discard {
    match photo {
        None => Discard::Nothing,
        Some(photo) if !discard_asks(question, photo.unreadable) => Discard::Send(photo),
        Some(photo) if alerts => Discard::Ask(photo),
        Some(_) => Discard::Nothing,
    }
}

/// The photo Compress History, or a step's Compress up to Here, acts on and what it was to
/// remove when asked: the number of its open, the step it compresses up to (none for
/// Compress History, which goes to the End), and the steps dropped, as the question said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compressing {
    pub open: u64,
    pub up_to: Option<StepId>,
    pub drops: Drops,
}

/// What Compress History does now ([`compress`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compress {
    /// Ask first, answered on a later frame.
    Ask(Compressing),
    /// Send it at once, up to this step if one: the End, or the step, is the last, so
    /// nothing is removed.
    Send(Option<StepId>),
    /// Nothing: no photo is open, or the question would be asked where the platform shows
    /// no alert, which leaves the items disabled ([`compress_runs`]).
    Nothing,
}

/// Whether Compress History… can run where the history gives it something to do: where the
/// platform shows alerts (`alerts`), and where it shows none only with the End at the last
/// step, where nothing is asked (`drops` is none). Its items are drawn disabled otherwise,
/// saying why, as Discard History's are.
pub fn compress_runs(drops: Option<Drops>, alerts: bool) -> bool {
    alerts || drops.is_none()
}

/// What Compress History, or Compress up to Here on the step `up_to`, does on the photo
/// whose number of open is `open`, with `drops` what it would remove and `alerts` whether
/// the platform shows alerts: asks whenever it removes something, and sends at once
/// otherwise.
pub fn compress(
    open: Option<u64>,
    up_to: Option<StepId>,
    drops: Option<Drops>,
    alerts: bool,
) -> Compress {
    match (open, drops) {
        (None, _) => Compress::Nothing,
        (Some(_), None) => Compress::Send(up_to),
        (Some(open), Some(drops)) if alerts => Compress::Ask(Compressing { open, up_to, drops }),
        (Some(_), Some(_)) => Compress::Nothing,
    }
}

/// What a yes to the question asked for `asked` does now that the photo `photo` is open:
/// send it where the same photo's question is the same, ask again where it has changed
/// since, and drop it where another photo, or none, is open or the step it compresses up
/// to is another.
pub fn compress_confirmed(asked: Option<Compressing>, photo: Option<Compressing>) -> Compress {
    match (asked, photo) {
        (Some(asked), Some(photo)) if asked == photo => Compress::Send(asked.up_to),
        (Some(asked), Some(photo)) if (asked.open, asked.up_to) == (photo.open, photo.up_to) => {
            Compress::Ask(photo)
        }
        _ => Compress::Nothing,
    }
}

/// What a yes to the question asked for `asked` does now that `photo` is open: send it to
/// the same photo, opened the same way; ask again, in the other words, where that photo's
/// history has become unreadable or readable since; and drop it where another photo, or
/// none, is open.
pub fn discard_confirmed(asked: Option<Discarding>, photo: Option<Discarding>) -> Discard {
    match (asked, photo) {
        (Some(asked), Some(photo)) if asked == photo => Discard::Send(photo),
        (Some(asked), Some(photo)) if asked.open == photo.open => Discard::Ask(photo),
        _ => Discard::Nothing,
    }
}

/// "Discard this photo’s history?": Discard History, which destroys and has no key, or
/// Cancel, the default, which Return and Escape both press. The answers are Discard
/// History's index 0 (the yes) and Cancel's 1. Undo takes it back while the photo is open,
/// as the message says, and Don't ask again turns the question off, unless `held` by
/// `--conf`. For an edit open for viewing only because part of its history cannot be read,
/// `unreadable`, the message says that what could not be read goes with the old history
/// and that nothing takes it back, so a copy of the edit's file, `file`, is to be kept
/// first; it always asks there, so there is no box.
pub fn discard_request(ctx: &egui::Context, held: bool, unreadable: bool, file: &str) -> Request {
    let message = if unreadable {
        let mut args = Args::new();
        args.set("file", file);
        translator(ctx).text_with("alert-discard-unreadable-message", Some(&args))
    } else {
        tr(ctx, "alert-discard-message")
    };
    let request = Request::new(tr(ctx, "alert-discard-title"), message)
        .button(tr(ctx, "alert-discard-button"), Role::Destructive)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
        .default_button(1);
    if held || unreadable {
        request
    } else {
        request.suppression(tr(ctx, "alert-overwrite-suppress"))
    }
}

/// "Compress the history?": Compress, or Cancel, the default, which Return and Escape both
/// press. The message says what goes: the steps after the selected one, or at Original every
/// step, the photo then unedited. The answers are Compress's index 0 (the yes) and Cancel's
/// 1. There is no box: it asks whenever it removes a step.
pub fn compress_request(ctx: &egui::Context, drops: Drops) -> Request {
    let (id, count) = match drops {
        Drops::After(count) => ("alert-compress-after-message", count),
        Drops::All(count) => ("alert-compress-all-message", count),
    };
    let mut args = Args::new();
    args.set("count", count as f64);
    let message = translator(ctx).text_with(id, Some(&args));
    Request::new(tr(ctx, "alert-compress-title"), message)
        .button(tr(ctx, "alert-compress-button"), Role::Destructive)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
        .default_button(1)
}

/// darktable's "update preset?": "Update the preset "…" with the tool's current
/// values?", with Update, the default, and Cancel.
pub fn update_preset_request(ctx: &egui::Context, name: &str) -> Request {
    let mut args = Args::new();
    args.set("name", name);
    let title = translator(ctx).text_with("alert-preset-update-title", Some(&args));
    Request::new(title, tr(ctx, "alert-preset-update-message"))
        .button(tr(ctx, "alert-preset-update-button"), Role::Default)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
}

/// "Can't update the preset "…"", saying why its file could not be written, `error`, with
/// one button, which Return and Escape both press.
pub fn preset_failed_request(ctx: &egui::Context, name: &str, error: &str) -> Request {
    let words = translator(ctx);
    let mut args = Args::new();
    args.set("name", name);
    let title = words.text_with("alert-preset-failed-title", Some(&args));
    args.set("error", error);
    let message = words.text_with("alert-preset-failed-message", Some(&args));
    Request::new(title, message).button(tr(ctx, "alert-preset-failed-button"), Role::Cancel)
}

/// "Delete the style "…"?", as the Styles tool's Delete Style… asks it of the style
/// `name`: Delete, destructive, and Cancel, the default.
pub fn delete_request(ctx: &egui::Context, name: &str) -> Request {
    let mut args = Args::new();
    args.set("name", name);
    let title = translator(ctx).text_with("alert-style-delete-title", Some(&args));
    Request::new(title, tr(ctx, "alert-style-delete-message"))
        .button(tr(ctx, "alert-preset-delete-button"), Role::Destructive)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
        .default_button(1)
}

/// "Delete the workspace "…"?", as Customise Workspace's Delete… asks it of the workspace
/// `name`: Delete, destructive, and Cancel, the default.
pub fn delete_workspace_request(ctx: &egui::Context, name: &str) -> Request {
    let mut args = Args::new();
    args.set("name", name);
    let title = translator(ctx).text_with("alert-workspace-delete-title", Some(&args));
    Request::new(title, tr(ctx, "alert-workspace-delete-message"))
        .button(tr(ctx, "alert-preset-delete-button"), Role::Destructive)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
        .default_button(1)
}

/// Why a workspace file is not imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotImported {
    /// The file could not be read, for this reason.
    Unread(String),
    /// It is not UTF-8 or not TOML, for this reason.
    Damaged(String),
    /// It lists no tab.
    NoTab,
    /// A newer version of Apertrust made it.
    Newer,
    /// The workspace could not be saved in the workspaces' folder, for this reason.
    NotWritten(String),
}

/// "Can't import "…"", for the file named `file`, saying why, with one button, which Return
/// and Escape both press.
pub fn workspace_not_imported_request(
    ctx: &egui::Context,
    file: &str,
    why: &NotImported,
) -> Request {
    let words = translator(ctx);
    let mut args = Args::new();
    args.set("file", file);
    let title = words.text_with("alert-workspace-import-title", Some(&args));
    let (message, reason) = match why {
        NotImported::Unread(why) => ("alert-workspace-import-unread", Some(why)),
        NotImported::Damaged(why) => ("alert-workspace-import-damaged", Some(why)),
        NotImported::NoTab => ("alert-workspace-import-no-tab", None),
        NotImported::Newer => ("alert-workspace-import-newer", None),
        NotImported::NotWritten(why) => ("alert-workspace-import-unwritten", Some(why)),
    };
    if let Some(reason) = reason {
        args.set("why", reason.as_str());
    }
    let message = words.text_with(message, Some(&args));
    Request::new(title, message).button(tr(ctx, "alert-workspace-import-button"), Role::Cancel)
}

/// "Clear the metadata fields of 12 photos?", or of the photo with one, with Clear, which
/// destroys and has no key, and Cancel, the default (decision 110).
pub fn clear_metadata_request(ctx: &egui::Context, count: usize) -> Request {
    let mut args = Args::new();
    args.set("count", count as f64);
    let title = translator(ctx).text_with("alert-clear-metadata-title", Some(&args));
    Request::new(title, tr(ctx, "alert-clear-metadata-message"))
        .button(tr(ctx, "alert-clear-metadata-button"), Role::Destructive)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
        .default_button(1)
}

/// "Quit while a job is running?": its message says what a yes does to the `running` jobs.
/// Where the edit's last write failed, "Quit without your last changes?", saying why, then
/// what a yes does to any jobs running, with Quit Anyway and Cancel, the default.
pub fn quit_request(ctx: &egui::Context, running: Running, edit: Edit<'_>) -> Request {
    let words = translator(ctx);
    let mut args = Args::new();
    args.set("stoppable", running.stoppable as f64);
    args.set("waiting", running.waiting as f64);
    let jobs = words.text_with("alert-quit-message", Some(&args));
    let Edit::Failed(why) = edit else {
        return Request::new(tr(ctx, "alert-quit-title"), jobs)
            .button(tr(ctx, "alert-quit-button"), Role::Destructive)
            .button(tr(ctx, "alert-cancel"), Role::Cancel);
    };
    let mut args = Args::new();
    args.set("error", why);
    let mut message = words.text_with("alert-quit-save-message", Some(&args));
    if running.asks() {
        message = format!("{message}\n\n{jobs}");
    }
    Request::new(tr(ctx, "alert-quit-save-title"), message)
        .button(tr(ctx, "alert-quit-anyway"), Role::Destructive)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
        .default_button(1)
}

/// "The edit isn't saved": why the write of the edit of the photo named `name` failed,
/// with Try Again, the default, and Cancel.
pub fn save_request(ctx: &egui::Context, name: &str, why: &str) -> Request {
    let mut args = Args::new();
    args.set("name", name);
    args.set("error", why);
    let message = translator(ctx).text_with("alert-save-message", Some(&args));
    Request::new(tr(ctx, "alert-save-title"), message)
        .button(tr(ctx, "alert-save-button"), Role::Default)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
}

/// "Can't open notes.txt": a drop that opens nothing, the first thing dropped named `name`,
/// saying why, with one button, which Return and Escape both press. An edit's names its
/// photo, `name` without `.apxmp`.
pub fn refused_request(ctx: &egui::Context, name: &str, why: Refusal) -> Request {
    let mut args = Args::new();
    args.set("name", name);
    let title = translator(ctx).text_with("alert-refused-title", Some(&args));
    let message = match why {
        Refusal::NoPhoto => {
            let photo = sidecar::photo_for(Path::new(name));
            let photo = photo.as_deref().and_then(Path::to_str).unwrap_or(name);
            args.set("photo", photo);
            translator(ctx).text_with("alert-refused-no-photo", Some(&args))
        }
        Refusal::Unknown => tr(ctx, "alert-refused-unknown"),
    };
    Request::new(title, message).button(tr(ctx, "alert-refused-button"), Role::Cancel)
}

/// "Apertrust is already running with this folder": a second start on the user data
/// folder given `flags`, its flags for one run as one line, was refused, and is to quit
/// this one first, with one button, which Return and Escape both press.
pub fn running_request(ctx: &egui::Context, flags: &str) -> Request {
    let mut args = Args::new();
    args.set("flags", flags);
    let message = translator(ctx).text_with("alert-running-message", Some(&args));
    Request::new(tr(ctx, "alert-running-title"), message)
        .button(tr(ctx, "alert-running-button"), Role::Cancel)
}

/// One Quit or Close Window deciding whether the app leaves: `run_action` asks
/// [`Leave::may`] once no dialog is open, and the app asks the alert afterwards if
/// [`Leave::ask`] says so.
pub struct Leave<'a> {
    guard: &'a mut Guard,
    running: Running,
    edit: Edit<'a>,
    /// The quit alert is to be asked.
    pub ask: bool,
}

impl<'a> Leave<'a> {
    pub fn new(guard: &'a mut Guard, running: Running, edit: Edit<'a>) -> Leave<'a> {
        Leave {
            guard,
            running,
            edit,
            ask: false,
        }
    }

    /// Whether the app leaves now ([`Guard::attempt`]).
    pub fn may(&mut self) -> bool {
        match self.guard.attempt(self.running, self.edit) {
            Attempt::Leave => true,
            Attempt::Hold => false,
            Attempt::Ask => {
                self.ask = true;
                false
            }
        }
    }
}

/// Asks the quit alert for the `running` jobs and the `edit`. Returns whether to quit again
/// at once:
/// - where the platform shows no alert, quitting asks nothing from now on, as it did before
///   the alerts;
/// - where showing it failed, this one Quit leaves, and the next asks again;
/// - while another alert is up, this Quit does nothing.
pub fn ask_quit(
    alerts: &mut Alerts,
    dialogs: &mut AppDialogs,
    guard: &mut Guard,
    running: Running,
    edit: Edit<'_>,
    ctx: &egui::Context,
) -> bool {
    let request = quit_request(ctx, running, edit);
    match alerts.ask(dialogs, Purpose::Quit, &request, ctx) {
        Ask::Shown => false,
        Ask::Busy => {
            guard.answered(false);
            false
        }
        Ask::NoAlerts => {
            guard.skip();
            true
        }
        Ask::Failed => {
            guard.leave_once();
            true
        }
    }
}

/// What the app does once an alert for `purpose` is answered.
#[derive(Debug, PartialEq, Eq)]
pub enum Then {
    /// Nothing: the question was answered no, or the system took the alert away.
    Nothing,
    /// Send the export, and close the dialog it was pressed in.
    Export,
    /// Stop these jobs, and go on quitting: the app leaves once none runs.
    Stop(Vec<JobId>),
    /// Write the edit again.
    RetrySave,
    /// Send Discard History.
    Discard,
    /// Send Compress History, if what it removes is what was asked.
    Compress,
    /// Quit again at once, to leave: the quit alert could not be shown, so this one Quit
    /// leaves and the next asks again, as when asking it fails ([`ask_quit`]).
    Leave,
    /// Write the tool's values now over the preset asked about.
    UpdatePreset,
    /// Remove the style asked about.
    DeleteStyle,
    /// Remove the workspace asked about.
    DeleteWorkspace,
    /// Clear the Metadata tool's fields asked about.
    ClearMetadata,
    /// Open the Apertrust Guide's page asked about, and keep its address.
    Help,
    /// Get the sample photos.
    Samples,
    /// Open the sample photos' folder.
    SamplesFolder,
    /// Get the sample photos again, over the folder there.
    SamplesAgain,
    /// Open the link of the button at this place of the alert about a newer version.
    Update(usize),
    /// Nothing: the alert only said something, so no question waits on its answer.
    Told,
}

/// The decision an answer makes: only a yes (the first button, the default) does anything.
/// A yes to the quit alert is told to `guard`, which then waits for the jobs to end; any
/// other answer lets the next Quit ask again. A quit alert that could not be shown after
/// all ([`Answer::Failed`]) lets this Quit leave, as one that fails as it is asked does.
pub fn then(purpose: Purpose, answer: Answer, guard: &mut Guard, jobs: &Mirror) -> Then {
    let confirmed = answer.confirmed();
    match purpose {
        Purpose::Quit if answer == Answer::Failed => {
            guard.leave_once();
            Then::Leave
        }
        Purpose::Overwrite if confirmed => Then::Export,
        Purpose::Overwrite => Then::Nothing,
        Purpose::Quit => {
            guard.answered(confirmed);
            if confirmed {
                Then::Stop(jobs.stoppable())
            } else {
                Then::Nothing
            }
        }
        Purpose::Save if confirmed => Then::RetrySave,
        Purpose::Save => Then::Nothing,
        Purpose::Discard if confirmed => Then::Discard,
        Purpose::Compress if confirmed => Then::Compress,
        Purpose::UpdatePreset if confirmed => Then::UpdatePreset,
        Purpose::DeleteStyle if confirmed => Then::DeleteStyle,
        Purpose::DeleteWorkspace if confirmed => Then::DeleteWorkspace,
        Purpose::ClearMetadata if confirmed => Then::ClearMetadata,
        Purpose::Help if confirmed => Then::Help,
        Purpose::Samples if confirmed => Then::Samples,
        Purpose::SamplesAgain => match answer {
            Answer::Pressed(0) => Then::SamplesFolder,
            Answer::Pressed(1) => Then::SamplesAgain,
            _ => Then::Nothing,
        },
        Purpose::Update => match answer {
            Answer::Pressed(place) => Then::Update(place),
            Answer::Ticked(_) | Answer::Dismissed | Answer::Failed => Then::Nothing,
        },
        Purpose::Discard
        | Purpose::Compress
        | Purpose::UpdatePreset
        | Purpose::DeleteStyle
        | Purpose::DeleteWorkspace
        | Purpose::ClearMetadata
        | Purpose::Help
        | Purpose::Samples => Then::Nothing,
        Purpose::Refused
        | Purpose::Running
        | Purpose::PresetFailed
        | Purpose::SamplesFailed
        | Purpose::UpdateTold
        | Purpose::WorkspaceNotImported => Then::Told,
    }
}

/// Where quitting is: not asked, asking, or asked and said yes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    /// Quit waits for a write of the edit under way, to know whether it failed, then for
    /// the batches of the Metadata drafts it sent.
    Writing,
    /// The alert is up.
    Asking,
    /// The person said yes: the jobs that can be stopped are cancelled, and the app leaves
    /// once none runs.
    Confirmed,
    /// The platform shows no alert: quitting asks nothing, as it did before the alerts.
    Skipped,
    /// The alert could not be shown this time: the next attempt leaves, then it is Idle.
    LeaveOnce,
}

/// Whether Quit waits without asking: for a write of the edit under way, to know whether it
/// failed, then, the edit saved, for the batches of the Metadata drafts it sent while no
/// other job runs.
fn waits(running: Running, edit: Edit<'_>) -> bool {
    edit == Edit::Writing || (edit == Edit::Saved && running.drafts > 0 && !running.asks())
}

/// What Quit or Close Window does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attempt {
    /// The app leaves.
    Leave,
    /// The alert is to be asked; the app stays meanwhile.
    Ask,
    /// The app stays: the alert is up, or the jobs have not ended.
    Hold,
}

/// The quit alert's decisions: when quitting asks, and what each answer does.
#[derive(Debug, Default)]
pub struct Guard {
    phase: Phase,
}

impl Guard {
    /// Quit, or Close Window on the main window, once no dialog is open: while a write of
    /// the edit is under way it waits for it; then with nothing running and the edit saved
    /// the app leaves, and with only its drafts' batches running it waits for them; with
    /// another job running or the last write failed it asks, once; after a yes it waits for
    /// the jobs to end, the drafts' among them; while the alert is up it waits for the
    /// answer.
    pub fn attempt(&mut self, running: Running, edit: Edit<'_>) -> Attempt {
        match self.phase {
            Phase::Skipped => Attempt::Leave,
            Phase::LeaveOnce => {
                self.phase = Phase::Idle;
                Attempt::Leave
            }
            Phase::Asking => Attempt::Hold,
            Phase::Confirmed if running.none() => Attempt::Leave,
            Phase::Confirmed => Attempt::Hold,
            Phase::Idle | Phase::Writing if waits(running, edit) => {
                self.phase = Phase::Writing;
                Attempt::Hold
            }
            Phase::Idle | Phase::Writing if running.none() && edit == Edit::Saved => {
                self.phase = Phase::Idle;
                Attempt::Leave
            }
            Phase::Idle | Phase::Writing => {
                self.phase = Phase::Asking;
                Attempt::Ask
            }
        }
    }

    /// Whether what Quit waited for without asking is over, for Quit to run again: the write
    /// of the edit is confirmed or has failed, and its drafts' batches have ended or another
    /// job runs, which it asks about.
    pub fn waited(&self, running: Running, edit: Edit<'_>) -> bool {
        self.phase == Phase::Writing && !waits(running, edit)
    }

    /// The alert's answer: yes keeps quitting, waiting for the jobs; anything else drops
    /// it, and the next Quit asks again.
    pub fn answered(&mut self, confirmed: bool) {
        self.phase = if confirmed {
            Phase::Confirmed
        } else {
            Phase::Idle
        };
    }

    /// The alert could not be shown: quitting asks nothing from now on.
    pub fn skip(&mut self) {
        self.phase = Phase::Skipped;
    }

    /// The alert could not be shown: the next attempt leaves, and the one after asks again.
    pub fn leave_once(&mut self) {
        self.phase = Phase::LeaveOnce;
    }

    /// Whether the person said yes and the app only waits for the jobs: when they have
    /// ended it is to leave without being asked again.
    pub fn confirmed(&self) -> bool {
        self.phase == Phase::Confirmed
    }

    /// Whether the alert is up or has been answered yes, so a quit is in progress: a job
    /// started now would not be among those the alert's yes counted.
    pub fn quitting(&self) -> bool {
        matches!(self.phase, Phase::Asking | Phase::Confirmed)
    }

    /// Whether the main window's close button is held, for Quit to decide: while a job
    /// runs or the edit is not on disk, unless the platform shows no alert.
    pub fn holds_close(&self, running: Running, edit: Edit<'_>) -> bool {
        !matches!(self.phase, Phase::Skipped | Phase::LeaveOnce)
            && (!running.none() || edit != Edit::Saved)
    }
}

#[cfg(test)]
mod tests;
