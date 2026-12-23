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

//! Task windows (decision 113; `docs/gui.md`, Task windows): the dialog host's resizable
//! modal windows for a place to work, Import's first.
//!
//! **A task** is a [`Content`]: the design system's `Sheet` drawn as its window's whole
//! content (`Sheet::in_window`), its heading the window's title, sending the session what
//! it asks through `send`, taking in the library's events the app hands it and saying what
//! it sends as it closes. **Its window** is a [`TaskWindow`], which implements the host's
//! `Dialog` once for every task: modal to the main window, resized by the person from the
//! content's least, opening at [`opening_size`], its commands sent through a sender of its
//! own, numbered on the session's one counter, and what the content asks of the app
//! turned into `dialog_host::Output::Task` ([`Asked`]). The app hands it what it hands
//! the dialog open ([`Handed`], through `Dialogs::hand`), and the host tells it once as
//! its window goes, however it goes, when it sends what its content sends as it closes,
//! Import's `CancelListing`.
//!
//! **Or inside the main window** (decision 114), where `import.window` says so, and always
//! in Touch mode ([`presentation`]): an [`Inside`], drawn by the app over the dimmed view below the
//! Toolbar on a panel [`inset`] by a margin that gives way first, the sheet drawn as over the
//! main window. It takes the same content, sender and hand-offs, and asks the same through
//! [`asked`]; the app holds the main window as a modal dialog would while it is open.
//!
//! The content is drawn with the settings as the window opened ([`Given`]), which nothing
//! changes while a modal window is up, and with no mirror: a task's tool reads nothing of
//! the open photo. The footer's buttons come in the platform's order, and on KDE by role,
//! Close last, the desktop read once at start ([`order`]).

use std::path::{Path, PathBuf};

use apertrust_engine::session::{Command, LibraryEvent};
use apertrust_tools::help::Topic;
use apertrust_ui::Mode;
use apertrust_ui::components::{ButtonOrder, ImportWindow, PanelEdgeAction};
use eframe::egui;
use eframe::egui::os::OperatingSystem;

use crate::SendCommand;
use crate::dialog_host::{Asks, Dialog, Form, Handed, Keys, Look, Output, Resize};
use crate::settings::Settings;

/// What a task asks of the app, with its id, as `dialog_host::Output::Task`.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// Each text setting by its key in full, as the store keeps it, written at once with no
    /// history step.
    Settings(Vec<(&'static str, String)>),
    /// Each of its tool's collapsible groups by id, opened or closed, kept in `edit.groups`
    /// under the tool's id.
    Groups(Vec<(&'static str, bool)>),
    /// Its column's width, in points, to keep (`import.column_width` for Import).
    Column(f32),
    /// The job it started, by its command's number: the jobs window opens for it and Quit
    /// waits for it.
    Started(u64),
    /// The system's folder chooser on the task's window, at this folder where given, its
    /// answer handed back as [`Handed::Folder`].
    ChooseFolder(Option<PathBuf>),
    /// The system's folder chooser for a place of the person's own, Import's Places' ＋,
    /// as [`Asked::ChooseFolder`] is otherwise.
    AddPlace(Option<PathBuf>),
    /// The size its window was left at, in points without the host's frame, to open at
    /// next (`<task>.window_size`).
    Sized(egui::Vec2),
    /// The Apertrust Guide's page of this topic, its footer's Help pressed (decision 97).
    Help(Topic),
}

/// Where a task's tool column is: its kept width, and whether it is at the window's
/// start, as the Tools panel is; and the order of the footer's buttons on this desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub column: f32,
    pub at_start: bool,
    pub order: ButtonOrder,
}

/// What a frame of a task's content came to, for its window: whether it closed, what was
/// done to its column's edge, the settings its tool changed, written at once with no
/// history step, its tool's groups opened or closed, and whether it asks for the folder
/// chooser.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub closed: bool,
    pub column: Option<PanelEdgeAction>,
    /// Each a text setting by its key in full, as the store keeps it.
    pub settings: Vec<(&'static str, String)>,
    /// Each of its tool's collapsible groups by id, opened or closed, kept in `edit.groups`
    /// under the tool's id.
    pub groups: Vec<(&'static str, bool)>,
    /// The system's folder chooser, whose answer comes back as [`Content::folder_chosen`],
    /// starting at `folder_start` where it is given and there, else its nearest folder.
    pub choose_folder: bool,
    pub folder_start: Option<PathBuf>,
    /// The same chooser, for a place of the person's own, Import's Places' ＋, starting at
    /// `folder_start` too.
    pub add_place: bool,
    /// The job it started this frame, by its command's number, as Import's primary button
    /// sends `Import`: quitting waits for it, and its destination opens as it ends.
    pub started: Option<u64>,
    /// The Guide's page its footer's Help asked for this frame, Import's `import`.
    pub help: Option<Topic>,
}

/// What a task's form gives its content each frame: the settings as it opened, which its
/// tool's page is drawn with; whether it is a window's whole content (`Sheet::in_window`)
/// or drawn inside the main window; and its corners' radius, 0 in a window.
pub struct Given<'a> {
    pub settings: &'a Settings,
    pub in_window: bool,
    pub radius: f32,
}

/// A task's content: draws the design system's `Sheet` as its window's content, acting on
/// what it reports and sending the session what it asks through `send`; takes in the
/// library's events the app hands it, and says what it sends as it closes.
pub trait Content {
    /// Its stable name, its window's and its tool's, never translated: `import`.
    fn id(&self) -> &'static str;

    /// Its heading, its window's title, in `ctx`'s language: "Import · EOS_DIGITAL".
    fn title(&self, ctx: &egui::Context) -> String;

    /// The least its window's content is resized to, in points: Import's 500 by 560.
    fn least(&self) -> egui::Vec2;

    /// What it needs inside the main window before its margin gives way, its column at
    /// `place` (decision 114): its least by default.
    fn needed(&self, _place: &Place) -> egui::Vec2 {
        self.least()
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        place: Place,
        given: &Given<'_>,
        send: &mut SendCommand<'_>,
    ) -> Shown;

    /// Takes in one of the library's events, Import's or a thumbnail of no folder open
    /// (`Reaction::Import`): the content keeps those of its own commands' numbers.
    fn receive(&mut self, _event: &LibraryEvent) {}

    /// What it sends as it closes, however it closes.
    fn closing(&mut self) -> Vec<Command> {
        Vec::new()
    }

    /// The folder the system's folder chooser answered with, which it asked for.
    fn folder_chosen(&mut self, _folder: &Path) {}
}

/// A task by its id, as the shell's ask for it prints ([`crate::shell::Ask::Task`]).
impl std::fmt::Debug for dyn Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Content").field(&self.id()).finish()
    }
}

/// Sends a command to the session from a task's window and returns its number: the
/// session's own sender (`Session::sender`), or a test's list.
pub type Sender = Box<dyn Fn(Command) -> u64>;

/// A task's window (decision 113): one [`Content`] in a modal window of the dialog host
/// that the person resizes, sending through `send`, drawn with the settings as it opened
/// at `place`, opening at `size`.
pub struct TaskWindow {
    content: Box<dyn Content>,
    send: Sender,
    settings: Settings,
    place: Place,
    size: egui::Vec2,
    /// True while the window is open, false once it has gone: what it asked for, as its
    /// folder chooser, answers it alone ([`TaskWindow::open`]).
    open: std::rc::Rc<std::cell::Cell<bool>>,
}

impl TaskWindow {
    pub fn new(
        content: Box<dyn Content>,
        send: Sender,
        settings: Settings,
        place: Place,
        size: egui::Vec2,
    ) -> TaskWindow {
        TaskWindow {
            content,
            send,
            settings,
            place,
            size,
            open: std::rc::Rc::new(std::cell::Cell::new(true)),
        }
    }

    /// The window's open flag, which its closing clears: what the app keeps beside what the
    /// window asked for, so an answer that comes after it has gone goes nowhere, nor to a
    /// window opened since.
    pub fn open(&self) -> std::rc::Rc<std::cell::Cell<bool>> {
        std::rc::Rc::clone(&self.open)
    }
}

impl std::fmt::Debug for TaskWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskWindow")
            .field("id", &self.content.id())
            .field("place", &self.place)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Dialog for TaskWindow {
    fn id(&self) -> &'static str {
        self.content.id()
    }

    fn title(&self, ctx: &egui::Context) -> String {
        self.content.title(ctx)
    }

    /// Decision 41's modal window on every platform: on the Mac a window of its own, opening
    /// in the main window's full-screen Space.
    fn form(&self, _os: OperatingSystem) -> Form {
        Form::Modal
    }

    /// On `panel` with no margin: the sheet draws its own regions to the window's edges.
    fn look(&self, t: &apertrust_ui::Theme) -> Look {
        Look {
            background: t.colors.panel,
            margin: 0.0,
        }
    }

    /// Cmd+W (Ctrl+W) the host's; Esc and Cmd+. the sheet's, which closes the innermost
    /// thing first, then the window.
    fn keys(&self, _os: OperatingSystem) -> Keys {
        Keys {
            close_window: true,
            ..Keys::default()
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) -> Asks {
        let given = Given {
            settings: &self.settings,
            in_window: true,
            radius: 0.0,
        };
        let send = &self.send;
        let shown = (self.content).show(ui, self.place, &given, &mut |command| send(command));
        let id = self.content.id();
        let close = shown.closed;
        let asked = asked(shown, &mut self.place);
        Asks {
            outputs: asked.into_iter().map(|a| Output::Task(id, a)).collect(),
            close,
            ..Asks::default()
        }
    }

    fn resize(&self) -> Option<Resize> {
        Some(Resize {
            least: self.content.least(),
            size: self.size,
        })
    }

    fn sized(&self, size: egui::Vec2) -> Option<Output> {
        Some(Output::Task(self.content.id(), Asked::Sized(size)))
    }

    fn hand(&mut self, handed: Handed) -> bool {
        match handed {
            Handed::Library(event) => self.content.receive(&event),
            Handed::Folder(folder) => self.content.folder_chosen(&folder),
            Handed::Storage(_)
            | Handed::Hardware { .. }
            | Handed::Unsaved(_)
            | Handed::Settings(_)
            | Handed::PresetNotSaved(_)
            | Handed::Workspace { .. }
            | Handed::WorkspaceNotDone { .. }
            | Handed::WorkspaceImported { .. } => return false,
        }
        true
    }

    fn closing(&mut self) {
        self.open.set(false);
        for command in self.content.closing() {
            (self.send)(command);
        }
    }
}

/// What a frame of a task's content, `shown`, asks of the app, in this order, in either
/// form: its settings, its groups, its column's width, kept in `place` to draw it at next,
/// the job it started and the folder chooser.
pub fn asked(shown: Shown, place: &mut Place) -> Vec<Asked> {
    let mut asked = Vec::new();
    if !shown.settings.is_empty() {
        asked.push(Asked::Settings(shown.settings));
    }
    if !shown.groups.is_empty() {
        asked.push(Asked::Groups(shown.groups));
    }
    if let Some(action) = shown.column {
        place.column = resized(action);
        asked.push(Asked::Column(place.column));
    }
    if let Some(number) = shown.started {
        asked.push(Asked::Started(number));
    }
    if shown.choose_folder {
        asked.push(Asked::ChooseFolder(shown.folder_start));
    } else if shown.add_place {
        asked.push(Asked::AddPlace(shown.folder_start));
    }
    if let Some(topic) = shown.help {
        asked.push(Asked::Help(topic));
    }
    asked
}

/// Where a task opens (decision 114): in a task window of its own, or inside the main
/// window, over the dimmed view below the Toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Window,
    Inside,
}

/// Where Import opens: in its window from the start window (`start`), which is smaller
/// than what Import needs inside it and draws no task, whatever the setting; else inside
/// the main window where `mode` says so ([`always_inside`]) whatever the setting, else
/// where `import.window`, `chosen`, says.
pub fn presentation(chosen: ImportWindow, mode: Mode, start: bool) -> Presentation {
    match chosen {
        _ if start => Presentation::Window,
        _ if always_inside(mode) => Presentation::Inside,
        ImportWindow::Separate => Presentation::Window,
        ImportWindow::Inside => Presentation::Inside,
    }
}

/// Whether `mode` opens Import inside the main window whatever `import.window` says:
/// Touch mode does (decisions 94 and 114), so Settings draws Open Import disabled in it.
pub fn always_inside(mode: Mode) -> bool {
    mode == Mode::Touch
}

/// The main window of `ctx` below its Toolbar, `toolbar`: the room a task or a dialog
/// inside the main window is drawn over (decision 114).
pub fn below(ctx: &egui::Context, toolbar: egui::Rect) -> egui::Rect {
    let window = ctx.content_rect();
    egui::Rect::from_min_max(egui::pos2(window.left(), toolbar.bottom()), window.max)
}

/// The most margin round a task inside the main window, on each axis, in points.
const INSET: f32 = 24.0;

/// A task's panel inside the main window (decision 114): the room below the Toolbar,
/// `below`, less a margin on each axis that gives way first, (room − `needed`) / 2 held
/// to 0 to 24 points; where the room is smaller than what it needs, the room.
pub fn inset(below: egui::Rect, needed: egui::Vec2) -> egui::Rect {
    let margin = ((below.size() - needed) / 2.0).clamp(egui::Vec2::ZERO, egui::Vec2::splat(INSET));
    below.shrink2(margin)
}

/// The shadow of a panel inside the main window, a task's or a dialog's: the popups' own,
/// `faded` from none to all of it as the panel comes in.
pub fn panel_shadow(t: &apertrust_ui::Theme, faded: f32) -> egui::Shadow {
    egui::Shadow {
        offset: t.elevation.shadow_offset,
        blur: t.elevation.shadow_blur,
        spread: t.elevation.shadow_spread,
        color: t.colors.menu_shadow.gamma_multiply(faded),
    }
}

/// A task inside the main window (decision 114): one [`Content`] drawn by the app over the
/// dimmed view below the Toolbar ([`Inside::show`]), sending through `send`, drawn with the
/// settings as it opened at `place`. The app hands it what it would hand the window
/// ([`Inside::hand`]), and [`Inside::close`] sends what its content sends as it closes,
/// once, however it closes.
pub struct Inside {
    content: Box<dyn Content>,
    send: Sender,
    settings: Settings,
    place: Place,
    /// True while it is open, false once it has closed, as a window's is
    /// ([`TaskWindow::open`]).
    open: std::rc::Rc<std::cell::Cell<bool>>,
    /// When it opened, by its context's clock, for the scrim's fade.
    opened_at: f64,
    /// Whether the system asked for reduced motion as it opened: the scrim then comes at
    /// once.
    still: bool,
    /// What had the focus as it opened, which takes it back as it closes.
    opener: Option<egui::Id>,
}

impl Inside {
    /// `content` opening inside the main window of `ctx` now, `still` where the system asks
    /// for reduced motion.
    pub fn new(
        content: Box<dyn Content>,
        send: Sender,
        settings: Settings,
        place: Place,
        still: bool,
        ctx: &egui::Context,
    ) -> Inside {
        Inside {
            content,
            send,
            settings,
            place,
            open: std::rc::Rc::new(std::cell::Cell::new(true)),
            opened_at: ctx.input(|i| i.time),
            still,
            opener: ctx.memory(|m| m.focused()),
        }
    }

    /// Its open flag, which its closing clears, as a window's ([`TaskWindow::open`]).
    pub fn open(&self) -> std::rc::Rc<std::cell::Cell<bool>> {
        std::rc::Rc::clone(&self.open)
    }

    /// Its stable name, its content's: `import`.
    pub fn id(&self) -> &'static str {
        self.content.id()
    }

    /// Draws it over `below`, the main window below the Toolbar, in one area of its own:
    /// the scrim over all of `below`, fading in over `open_ms`, at once with reduced
    /// motion, taking every press, which does nothing; and over it the panel, inset
    /// ([`inset`]) with the popups' shadow and radius, never more than its margin, the
    /// content's sheet drawn in it as over the main window. One area, so a press on the
    /// scrim never brings it over the panel, as a second area of the same order would be.
    /// Returns what it asked, and whether it closed.
    pub fn show(&mut self, ctx: &egui::Context, below: egui::Rect) -> (Vec<Asked>, bool) {
        let t = apertrust_ui::theme(ctx);
        let length = f64::from(t.motion.open_ms) / 1000.0;
        let since = ctx.input(|i| i.time) - self.opened_at;
        let faded = if self.still || length <= 0.0 {
            1.0
        } else {
            (since / length).clamp(0.0, 1.0) as f32
        };
        if faded < 1.0 {
            ctx.request_repaint();
        }
        let panel = inset(below, self.content.needed(&self.place));
        let margin = ((below.size() - panel.size()) / 2.0).min_elem();
        let radius = t.shape.popup_radius.min(margin);
        let given = Given {
            settings: &self.settings,
            in_window: false,
            radius,
        };
        let (content, place, send) = (&mut self.content, self.place, &self.send);
        let shown = egui::Area::new(egui::Id::unique("task inside"))
            .order(egui::Order::Middle)
            .fixed_pos(below.min)
            .interactable(true)
            .show(ctx, |ui| {
                // Taken in the area itself, so the area is as large as the room: nothing
                // under it takes the pointer, and the wheel reaches the sheet's scroll areas.
                let (scrim, _) = ui.allocate_exact_size(below.size(), egui::Sense::hover());
                ui.painter()
                    .rect_filled(scrim, 0.0, t.colors.scrim.gamma_multiply(faded));
                ui.painter()
                    .add(panel_shadow(&t, faded).as_shape(panel, radius));
                let mut room = ui.new_child(egui::UiBuilder::new().max_rect(panel));
                room.set_clip_rect(panel);
                content.show(&mut room, place, &given, &mut |command| send(command))
            })
            .inner;
        let closed = shown.closed;
        (asked(shown, &mut self.place), closed)
    }

    /// Hands its content what the app hands the task open, as a window's `hand` does.
    pub fn hand(&mut self, handed: Handed) {
        match handed {
            Handed::Library(event) => self.content.receive(&event),
            Handed::Folder(folder) => self.content.folder_chosen(&folder),
            Handed::Storage(_)
            | Handed::Hardware { .. }
            | Handed::Unsaved(_)
            | Handed::Settings(_)
            | Handed::PresetNotSaved(_)
            | Handed::Workspace { .. }
            | Handed::WorkspaceNotDone { .. }
            | Handed::WorkspaceImported { .. } => {}
        }
    }

    /// Closes it: clears its open flag, sends what its content sends as it closes through
    /// its sender, and gives the focus back to what had it as it opened, in `ctx`.
    pub fn close(mut self, ctx: &egui::Context) {
        self.open.set(false);
        for command in self.content.closing() {
            (self.send)(command);
        }
        if let Some(opener) = self.opener {
            ctx.memory_mut(|m| m.request_focus(opener));
        }
    }
}

impl std::fmt::Debug for Inside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inside")
            .field("id", &self.content.id())
            .field("place", &self.place)
            .finish_non_exhaustive()
    }
}

/// A task window's share of the main window's content area at first, on each axis.
const SHARE: f32 = 0.85;
/// The least a task window's content opens at, where the work area has the room.
const OPENING_LEAST: egui::Vec2 = egui::vec2(1024.0, 720.0);
/// The share of its monitor's work area the whole window fits.
const CAP: f32 = 0.9;

/// The size a task window's content opens at, in points (decision 113): `kept`, the size it
/// was left at, where it has one, else 85% of the main window's content area, `main`, on
/// each axis, at least 1024 by 720; held so the whole window, the host's strip above the
/// content, `strip`, on Windows and Linux included, fits 90% of its monitor's work area,
/// `work_area`, where it is known, this cap winning over the 1024 by 720; and never below
/// the content's least, `least`, which wins over the cap.
pub fn opening_size(
    main: egui::Vec2,
    work_area: Option<egui::Vec2>,
    kept: Option<egui::Vec2>,
    least: egui::Vec2,
    strip: f32,
) -> egui::Vec2 {
    let wanted = kept.unwrap_or_else(|| (main * SHARE).max(OPENING_LEAST));
    let cap = work_area.map_or(egui::Vec2::INFINITY, |area| {
        area * CAP - egui::vec2(0.0, strip)
    });
    wanted.min(cap).max(least)
}

/// The order of a task's footer buttons, and of an alert's the app draws, where Linux's
/// desktop is `desktop`, as `XDG_CURRENT_DESKTOP` names it, none elsewhere: on KDE by role,
/// as Qt's KDE layout, the cancel or Close last (`docs/gui.md`, The footer); on every other
/// desktop the platform's, GNOME's on Linux, the default last.
pub fn order(desktop: Option<&str>) -> ButtonOrder {
    if desktop.is_some_and(|desktop| desktop.contains("KDE")) {
        ButtonOrder::CancelLast
    } else {
        ButtonOrder::platform()
    }
}

/// The column's kept width after `action` on its edge: the width dragged to, or
/// `import.column_width`'s default.
pub fn resized(action: PanelEdgeAction) -> f32 {
    let setting = &crate::settings::registry::IMPORT_COLUMN_WIDTH;
    match action {
        PanelEdgeAction::Resize(width) => {
            width.clamp(*setting.range().start(), *setting.range().end())
        }
        PanelEdgeAction::Reset => setting.default(),
    }
}

#[cfg(test)]
mod tests;
