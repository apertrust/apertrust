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

//! The dialog host (decision 41; `docs/gui.md`, Dialogs and alerts): dialogs as native
//! windows of their own beside eframe's, on every platform, one at a time, and the jobs
//! window beside them.
//!
//! **A dialog** is a type implementing [`Dialog`], once: its id and translated title, the
//! form it asks for ([`Form`]: a sheet, a modal window or a modeless one), its look
//! ([`Look`]), its keys ([`Keys`]: what Escape, Cmd+W and Cmd+. do) and its content,
//! [`Dialog::show`], a function of `&mut Ui`. The host knows nothing else of it: it draws
//! any dialog the same way ([`draw`]), which the tests do in a harness of their own, and
//! each platform's part of each form is in one place, [`platform`]: which form a dialog
//! gets ([`platform::form`]: a sheet is AppKit's on the Mac and a modal window centred on
//! the main window elsewhere) and what its window is made with.
//!
//! eframe 0.38 hands the app no egui viewport's window and gives a viewport no AccessKit
//! adapter (egui pull request #8810 would add it), so the host makes each window itself, from `Gated`,
//! which runs eframe on the app's own event loop: a winit window, made hidden and kept out
//! of other windows' tabs, with an egui-winit `State` and its AccessKit adapter made before
//! it first shows, an egui `Context` of its own with the main window's theme, language and
//! interface scale, and an egui-wgpu painter on the engine's one device, from eframe's
//! render state. `Gated` routes the window's events, its AccessKit requests and its
//! repaints, asked under [`viewport`], to the host, never to eframe, all while it holds the
//! engine's submit gate, so every configure of the dialog's surface runs while the engine
//! cannot submit (decision 18), waiting, as every configure does, for what the engine has
//! submitted. The window takes its content's size at the interface's scale, measured as it
//! is drawn, but for one the person resizes, the log window's and a task window's
//! ([`Dialog::resize`]), whose content takes the window's size; a modeless window opens
//! where it was last left, which the app keeps in settings, or centred on the main window,
//! and a modal one centred on it.
//!
//! The jobs window (`docs/gui.md`, The jobs window) is a second, modeless window beside the
//! dialog's: it has a slot of its own ([`Slot`]), so it stays open while Settings
//! opens, closes alone and keeps its own place. The log window (`docs/gui.md`, The log
//! window) is a third, in a slot of its own the same way. On Linux the drawn alert is a
//! fourth, modal over the window it rises from. At most one dialog, one jobs window, one
//! log window and one alert are open at a time.
//!
//! A modeless window ([`Form::Modeless`]: Settings on the Mac, and the jobs window) leaves
//! both windows taking input, and a second request brings it to the front. A modal one
//! ([`Form::Modal`]: Settings on Windows and Linux, a sheet there, and Customise Workspace
//! and a task window everywhere, a task window on the Mac opening in the main window's
//! full-screen Space) keeps the main
//! window's input from it until it goes, as the app's `raw_input_hook` does, a click on the
//! main window bringing it forward ([`Dialogs::raise`]). A sheet ([`Form::Sheet`]: the
//! name dialogs) is the Mac's, through `apertrust-display`, where
//! AppKit puts it, centred, the window dimmed behind it, the main window taking no input
//! until it goes. AppKit animates a sheet in and out for about 200 ms in a run loop of
//! its own, so `apertrust-display` starts both from the run loop, outside the gated
//! callbacks, and the host keeps the sheet's window until AppKit's `endSheet:` has
//! returned, reporting the dialog gone only then: winit's callbacks run while AppKit
//! animates, and Quit, which waits for the dialog to go, must not close the main window
//! with the sheet still on it. The app reaches the host through [`Dialogs`], with
//! [`AppDialogs`] over it.
//!
//! What the app hands the dialog open or asked for, a task window's library events and
//! folder, Settings' Storage view and Hardware acceleration group, it takes in
//! [`Dialog::hand`], through [`Dialogs::hand`]. A task window (decision 113; `docs/gui.md`,
//! Task windows; `task::TaskWindow`) is a dialog with two more hooks, each doing nothing
//! for any other: its being told once that its window goes ([`Dialog::closing`]), and what
//! it asks of the app ([`Output::Task`]), the jobs it started taken before the rest
//! ([`AppDialogs::started`]). The system's choosers rise from the modal dialog's window
//! while one is open ([`AppDialogs::parent`]).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, Weak};
use std::task::{Wake, Waker};
use std::time::Instant;

use apertrust_display::ColorSpace;
use apertrust_engine::session::LibraryEvent;
use apertrust_ui::alert;
use apertrust_ui::components::{ActivityAction, Button, Job, caption_button};
use apertrust_ui::icons::Icon;
use apertrust_ui::theme;
use apertrust_ui::touch::{self, Secondary};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{self, Key, Modifiers, UiBuilder, ViewportId, WidgetInfo, accesskit::Role};
use eframe::egui_wgpu::{self, RenderState, WgpuSetup, WgpuSetupExisting};
use egui_winit::winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use egui_winit::winit::event::WindowEvent;
use egui_winit::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use egui_winit::winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use egui_winit::winit::window::{Window, WindowButtons, WindowId};

use crate::actions::Focus;
use crate::jobs;
use crate::log_window;
use crate::platform::dialog_host as platform;
use crate::settings::Position;
use crate::settings_dialog;
use crate::task;
use crate::workspaces::{Op, Ticket};

mod alert_dialog;
mod default_button;
mod inside;
pub use inside::jobs_layer;

/// The viewport id the dialogs' repaints are asked under, which `Gated` routes to the
/// host. Each dialog's context has its own root viewport; this one names it to eframe's
/// loop, where eframe's own root would be taken for the main window.
pub fn viewport() -> ViewportId {
    ViewportId::from_hash_of("apertrust dialog host")
}

/// The viewport id the jobs window's repaints are asked under, apart from the dialog's, so
/// the host knows which of its windows to draw.
fn jobs_viewport() -> ViewportId {
    ViewportId::from_hash_of("apertrust dialog host jobs window")
}

/// The viewport id the log window's repaints are asked under, as the jobs window's are.
fn log_viewport() -> ViewportId {
    ViewportId::from_hash_of("apertrust dialog host log window")
}

/// The viewport id a drawn alert's repaints are asked under.
fn alert_viewport() -> ViewportId {
    ViewportId::from_hash_of("apertrust dialog host alert window")
}

/// Which of the host's windows: the dialog, a drawn alert, or the jobs or log window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Dialog,
    Jobs,
    Log,
    Alert,
}

/// How many windows the host may have open at once, one per [`Slot`].
const SLOTS: usize = 4;

impl Slot {
    const ALL: [Slot; SLOTS] = [Slot::Dialog, Slot::Jobs, Slot::Log, Slot::Alert];

    fn index(self) -> usize {
        self as usize
    }

    /// The viewport id its context's repaints are asked under.
    fn viewport(self) -> ViewportId {
        match self {
            Slot::Dialog => viewport(),
            Slot::Jobs => jobs_viewport(),
            Slot::Log => log_viewport(),
            Slot::Alert => alert_viewport(),
        }
    }

    /// The window a repaint asked under `id` is for, if it is the host's.
    fn of_viewport(id: ViewportId) -> Option<Slot> {
        Slot::ALL.into_iter().find(|slot| slot.viewport() == id)
    }
}

/// How a dialog shows (decision 41). A dialog asks for one ([`Dialog::form`]); the
/// platform gives it the one it can ([`platform::form`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Attached to the main window, which takes no input until it goes: AppKit's sheet on
    /// the Mac, a modal window elsewhere: a name dialog (`presets::Sheet`), Save as Preset…'s
    /// and Create a Style…'s.
    Sheet,
    /// A window of its own, centred on the main window, which takes no input until it
    /// goes: Settings' on Windows and Linux, Customise Workspace's and a task window's
    /// everywhere.
    Modal,
    /// A window of its own beside the main window, both taking input, opening where it was
    /// last left: Settings' on the Mac, the jobs window's.
    Modeless,
}

impl Form {
    /// Whether it keeps the main window's input from it.
    pub fn modal(self) -> bool {
        self != Form::Modeless
    }

    /// Its name in the log.
    fn name(self) -> &'static str {
        match self {
            Form::Sheet => "sheet",
            Form::Modal => "modal window",
            Form::Modeless => "window",
        }
    }
}

/// How a dialog's window looks round its content. Every dialog's window takes its
/// content's size, measured as it is drawn, and the person never resizes it (decision
/// 41) but where the dialog says ([`Dialog::resize`]), so the look holds no size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// What its window is cleared to.
    pub background: egui::Color32,
    /// The margin round its content, in points: none for a content that draws its own.
    pub margin: f32,
}

impl Look {
    /// The panel's colour and a large margin: an alert's and a name dialog's.
    pub fn spaced(t: &apertrust_ui::Theme) -> Look {
        Look {
            background: t.colors.panel,
            margin: t.spacing.l,
        }
    }
}

/// What a dialog's keys do in its own window: each closes it as its Cancel. A key it
/// leaves alone may be a menu item's, as Close Window takes Cmd+W on the Mac for a
/// modeless window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    /// Escape, once no field or list of the dialog's has it: a field typed in as the last
    /// frame ended keeps it ([`typing`]), and so does a list the dialog says it holds
    /// ([`Asks::keeps_escape`]); an open popup takes it before the dialog sees it.
    pub escape: bool,
    /// Cmd+W, Ctrl+W elsewhere.
    pub close_window: bool,
    /// Cmd+., the Mac's cancel, Ctrl+. elsewhere.
    pub cancel: bool,
}

impl Keys {
    /// Escape, Close Window and Cancel's keys each close it: an alert's and a name
    /// dialog's.
    pub const ALL: Keys = Keys {
        escape: true,
        close_window: true,
        cancel: true,
    };
}

/// What one frame of a dialog's content asks of the host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asks {
    /// What it asks of the app, in order.
    pub outputs: Vec<Output>,
    /// It asked to close: its Close button, or its work done.
    pub close: bool,
    /// It keeps this frame's Escape: a list of its own was open as the frame began, which
    /// Escape closes first, or, in Settings, the key is a held Escape's repeat.
    pub keeps_escape: bool,
    /// The field that had the keyboard as the last frame ended keeps no Escape this frame,
    /// which is the dialog's then, by its binding, as from no field: Settings' Find a
    /// setting while it is empty.
    pub gives_escape: bool,
    /// The field that had the keyboard as the last frame ended keeps no Return this frame,
    /// which is the default button's then ([`Dialog::press_default`]), as from no control:
    /// a name dialog's Name, where Return in it confirms.
    pub gives_return: bool,
}

/// A dialog the host shows (decision 41; `docs/gui.md`, Dialogs and alerts): every fact
/// the host needs of it, declared once by the dialog's own type, the same on every
/// platform but where a method is given the platform.
pub trait Dialog: Any + std::fmt::Debug {
    /// Its stable name, which tells one dialog from another and names it in the log, never
    /// translated.
    fn id(&self) -> &'static str;
    /// Its title, which its window takes and screen readers read, in `ctx`'s language. It
    /// belongs to the window's frame, the system's or the host's on Linux, which shows it;
    /// the content draws it only where the frame has none, in the Mac's sheet.
    fn title(&self, ctx: &egui::Context) -> String;
    /// The form it asks for on `os`, which [`platform::form`] turns into the one the
    /// platform gives.
    fn form(&self, os: OperatingSystem) -> Form;
    /// Its look in the theme `t`.
    fn look(&self, t: &apertrust_ui::Theme) -> Look;
    /// The colour the frame strip the host draws ([`platform::draws_frame`]) shares with
    /// the top of its content, which the dialog paints itself, in the theme `t`. None, the
    /// default: the strip in the dialog's background. The Mac's title bar is the system's.
    fn title_bar(&self, t: &apertrust_ui::Theme) -> Option<egui::Color32> {
        let _ = t;
        None
    }
    /// The role of its window's node for screen readers, named by its title: a dialog, or
    /// an alert dialog for an alert the host draws.
    fn role(&self) -> Role {
        Role::Dialog
    }
    /// What its keys do on `os`.
    fn keys(&self, os: OperatingSystem) -> Keys;
    /// Draws one frame of its content in `ui` and says what it asked for.
    fn show(&mut self, ui: &mut egui::Ui) -> Asks;
    /// Its default button, named once: what pressing it asks of the host, or none where it
    /// has no default button or the button is disabled now. The host calls it on a Return
    /// no control took ([`draw`]): none had the focus, or a field that [`Asks::gives_return`],
    /// and nothing of the dialog's own, an open list's or a button's, read the key first.
    /// The button's click is the content's own.
    fn press_default(&mut self, _ctx: &egui::Context) -> Option<Asks> {
        None
    }
    /// Draws what it keeps at the end of its window's frame strip, where the host draws one
    /// ([`framed`]): in `room`, the strip left of the close button, a [`FRAME`] high, after
    /// the content in the focus order. Returns how much of the room's end it took, so the
    /// title keeps clear of it; nothing for a dialog with no part there, or `0.0` for one
    /// that drew none.
    fn in_frame(&mut self, ui: &mut egui::Ui, room: egui::Rect) -> f32 {
        let _ = (ui, room);
        0.0
    }
    /// What the app is to keep of where its modeless window was left, `at`, as it closed,
    /// for it to open there next time; nothing for a dialog whose place is not kept.
    fn placed(&self, at: Position) -> Option<Output> {
        let _ = at;
        None
    }
    /// Takes `waker`, which asks for its window's next frame from any thread, as its window
    /// is made: for a dialog whose content changes off the UI thread, the log window's as
    /// lines come; nothing for any other.
    fn wake_with(&mut self, waker: Waker) {
        let _ = waker;
    }
    /// How the person resizes its window, if they do: the log window's and a task
    /// window's. None for a window that takes its content's size, as every other dialog's
    /// does (decision 41).
    fn resize(&self) -> Option<Resize> {
        None
    }
    /// What the app is to keep of the size a window the person resized was left at, in
    /// points, as it closed; nothing for a dialog whose size is not kept.
    fn sized(&self, size: egui::Vec2) -> Option<Output> {
        let _ = size;
        None
    }
    /// Takes what the app hands the dialog open or asked for ([`Dialogs::hand`]): a task
    /// window's library events and the folder chooser's answer, Settings' Storage view,
    /// Hardware acceleration group and what the main window changed of its rows, Save as
    /// Preset…'s reason for a file not written; nothing for any other. Says whether it took
    /// it, so its window is drawn again.
    fn hand(&mut self, handed: Handed) -> bool {
        let _ = handed;
        false
    }
    /// Called once by the host as its window goes, however it goes: its own Close, Escape,
    /// the host's strip's close, Close Window or Quit. For a task window to send what it
    /// must as it closes; nothing for any other.
    fn closing(&mut self) {}
}

/// What the app hands the dialog open (`Dialog::hand`): a task window's, or Settings'.
#[derive(Clone, Debug, PartialEq)]
pub enum Handed {
    /// One of the library's events for the task's commands (`Reaction::Import` today).
    Library(LibraryEvent),
    /// The folder the system's folder chooser answered with, which the task asked for
    /// ([`task::Asked::ChooseFolder`]).
    Folder(PathBuf),
    /// What Settings › Storage shows, as it changes.
    Storage(crate::storage::View),
    /// Settings' Hardware acceleration group again, `running`, and the changes the app made
    /// to its settings meanwhile, as the start notice's Keep (decision 82).
    Hardware {
        running: crate::hardware::Running,
        changes: Vec<crate::settings_dialog::Change>,
    },
    /// Why `settings.toml` cannot be written, None while it can, as it changes: Settings
    /// says it in a line at its top.
    Unsaved(Option<apertrust_base::settings::Unsaved>),
    /// What the main window changed of the settings Settings' rows show, as View › Touch
    /// Mode and View › Toolbar Labels do, each as the settings keep it now.
    Settings(Vec<crate::settings_dialog::Change>),
    /// Why Save as Preset…'s file could not be written, in the write's own words: the
    /// dialog stays open and says it under the name.
    PresetNotSaved(String),
    /// The workspace operation the person asked, made, copied, renamed or, confirmed,
    /// deleted, once its file is done, which Customise Workspace shows as the app has done
    /// it.
    Workspace { ticket: Ticket, op: Op },
    /// A workspace operation whose file could not be made, moved or removed, `why` in the
    /// file system's words: the app changed nothing, and Customise Workspace says why, under
    /// the name for a name asked, else beside the Workspace choice.
    WorkspaceNotDone { ticket: Ticket, op: Op, why: String },
    /// A workspace file imported, which Customise Workspace shows as the app has made it:
    /// the addition, and the ids of the tools it names that this build lacks.
    WorkspaceImported {
        ticket: Ticket,
        op: Op,
        left_out: Vec<String>,
    },
}

/// What a dialog asked of the app, which takes it before its next frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    /// A setting changed in Settings, for the shell to keep and the main window to show.
    Settings(settings_dialog::Change),
    /// What Settings › Storage asked of the app: the sizes, a Clear, a folder shown.
    Storage(crate::storage::Asked),
    /// Settings' Restart now was pressed, for the app to run its `restart` action.
    Restart,
    /// A dialog's Help was pressed: the Apertrust Guide's page of this topic, Settings' of
    /// the page it shows (decision 97).
    Help(apertrust_tools::help::Topic),
    /// Where a modeless window, `dialog`, was left as it closed, for it to open there next
    /// time ([`Dialog::placed`]).
    Placed { dialog: KeptWindow, at: Position },
    /// The size a window the person resized, `dialog`, was left at as it closed, in points
    /// without the host's frame, which it opens at next time ([`Dialog::sized`]).
    Sized {
        dialog: KeptWindow,
        size: egui::Vec2,
    },
    /// What the user pressed in the jobs window, for the app to do.
    Jobs(ActivityAction),
    /// What the log window asked of the app: Settings, or its lines saved.
    Log(log_window::Asked),
    /// Key presses a dialog's window left alone, for the app's keymap to read, as Quit's.
    Keys(Unread),
    /// What Save as Preset… asked as its button was pressed.
    Preset(crate::presets::Asked),
    /// What Create a Style… asked as Create was pressed.
    Style(crate::styles::Asked),
    /// What Rename Style… asked as Rename was pressed: the style `from`, in `file`
    /// (`styles::tool::Listed::file`), named `to`; or, `copy`, what Copy to Custom Styles…
    /// asked as Copy was pressed: the built-in style shown as `from` copied as `to`.
    StyleRename {
        from: String,
        file: String,
        to: String,
        copy: bool,
    },
    /// What a task window asked of the app, with the task's id (decision 113).
    Task(&'static str, task::Asked),
    /// What Customise Workspace's Done wrote: the workspace arranged (decision 96).
    Workspace(crate::customise_workspace::Written),
    /// A workspace of the person's own Customise Workspace's ⋯ made, copied or renamed,
    /// asked of the files at once, apart from what Done writes, with the window's `ticket`:
    /// the window shows it once the file is done ([`Handed::Workspace`]), or why not
    /// ([`Handed::WorkspaceNotDone`]).
    WorkspaceOp { ticket: Ticket, op: Op },
    /// Customise Workspace's Delete…: the person's own workspace `id`, named `name`, to be
    /// asked about, then deleted ([`Handed::Workspace`]).
    DeleteWorkspace { id: String, name: String },
    /// Customise Workspace's Import Workspace…: the system's open dialog for a workspace
    /// file ([`Handed::WorkspaceImported`] answers, with `ticket`).
    ImportWorkspace { ticket: Ticket },
    /// Customise Workspace's Export Workspace…: the system's save dialog, offering `file`,
    /// for the workspace's file `text` to be written to.
    ExportWorkspace { file: String, text: String },
}

/// A window whose place, or size, the app keeps in settings for it to open there next
/// time ([`Output::Placed`], [`Output::Sized`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptWindow {
    /// Settings' own window, on the Mac.
    Settings,
    /// The jobs window.
    Jobs,
    /// The log window, its size too.
    Log,
}

/// The key presses a dialog's window left alone in a frame: none of Escape, Cmd+W and
/// Cmd+. where its keys take them, nor what its content consumed. Its window has no keymap,
/// so the app reads them with its own (`actions::read_from_dialog`), which leaves the
/// focused widget its keys and the availability rules to decide what rests.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    /// Each press, with the text it typed right after it, as egui-winit hands them over.
    pub events: Vec<egui::Event>,
    /// What had the focus in the dialog as the frame began.
    pub focus: Focus,
    /// The platform, whose spelling of the keys the keymap's matching follows.
    pub os: OperatingSystem,
}

/// The presses among `events`, each with the text that follows it.
fn presses(events: &[egui::Event]) -> Vec<egui::Event> {
    let mut kept = Vec::new();
    for (i, event) in events.iter().enumerate() {
        if let egui::Event::Key { pressed: true, .. } = event {
            kept.push(event.clone());
            if let Some(text @ egui::Event::Text(_)) = events.get(i + 1) {
                kept.push(text.clone());
            }
        }
    }
    kept
}

/// What a frame of a dialog's content asked for, and its size, in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// What it asked of the app, in order.
    pub outputs: Vec<Output>,
    /// It asked to close, itself or by its keys.
    pub close: bool,
    pub size: egui::Vec2,
    /// The key presses it left alone, if any.
    pub unread: Option<Unread>,
    /// What a press on the frame the host draws asks of its window, if one did.
    pub gesture: Option<Gesture>,
}

/// One frame's [`Drawn`], `pass` the last of its passes and `earlier` what the passes
/// before it gave, where egui ran the frame again ([`egui::Context::request_discard`]).
/// Only the first pass has the frame's input (egui hands a later pass none), so what any
/// pass asked for is kept, in order, with the keys it left alone and a press on the frame,
/// and the size is the last pass's, which is the one drawn.
fn gathered(earlier: Option<Drawn>, pass: Drawn) -> Drawn {
    let Some(earlier) = earlier else {
        return pass;
    };
    let mut outputs = earlier.outputs;
    outputs.extend(pass.outputs);
    Drawn {
        outputs,
        close: earlier.close || pass.close,
        size: pass.size,
        unread: earlier.unread.or(pass.unread),
        gesture: earlier.gesture.or(pass.gesture),
    }
}

/// What a press on the frame the host draws (`platform::draws_frame`) asks of the
/// dialog's window: a drag on its empty strip moves it, through the compositor or the
/// window manager; a right-click there opens the system's window menu, at that point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Move,
    Menu(egui::Pos2),
}

/// The height of the strip at a dialog window's top where the host draws its frame, in
/// points: its close button, the window's title and the space a drag moves the window from.
pub(crate) const FRAME: f32 = 32.0;

/// The transparent margin round a shadowed dialog's card ([`platform::shadowed`]), in
/// points, on each side, where its shadow is drawn.
pub(crate) const MARGIN: f32 = 12.0;

/// The drop shadow of a shadowed dialog's card in theme `t`, drawn in its [`MARGIN`], and of
/// the main window on Wayland where the app draws its frame (decision 39).
pub(crate) fn card_shadow(t: &theme::Theme) -> egui::Shadow {
    egui::Shadow {
        offset: [0, 2],
        blur: 12,
        spread: 1,
        color: t.colors.scrim.gamma_multiply(0.6),
    }
}

/// Where a dialog's context keeps whether the host draws its frame strip.
fn framed_id() -> egui::Id {
    egui::Id::unique("dialog host framed")
}

/// Whether the host draws the frame strip of the dialog drawn in `ctx`, a [`FRAME`] high at
/// the top of its window with its title and its close ([`platform::draws_frame`]; inside the
/// main window on every platform), as it decided as it drew the frame; none where nothing
/// set it, as in a test that draws a dialog's content alone. A dialog that keeps a part in
/// the strip ([`Dialog::in_frame`]) draws it elsewhere where there is none.
pub(crate) fn framed(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(framed_id())).unwrap_or(false)
}

/// Where a dialog's context keeps whether its window is shadowed.
fn shadow_id() -> egui::Id {
    egui::Id::unique("dialog host shadowed")
}

/// Whether the dialog drawn in `ctx` has the border and drop shadow the host draws
/// ([`platform::shadowed`]), as the host decided it from the main window as it made the
/// dialog's ([`set_shadow`]); none where nothing set it, as in a test's harness.
fn shadow(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(shadow_id())).unwrap_or(false)
}

/// Says whether the dialog drawn in `ctx` is shadowed ([`shadow`]).
fn set_shadow(ctx: &egui::Context, shadowed: bool) {
    ctx.data_mut(|d| d.insert_temp(shadow_id(), shadowed));
}

/// How far a dialog's card sits inside its window drawn in `ctx`, in points, on each side:
/// a shadowed one's margin and its border, a hairline of the theme's; none elsewhere.
fn card_inset(ctx: &egui::Context) -> f32 {
    if shadow(ctx) {
        MARGIN + theme(ctx).shape.hairline
    } else {
        0.0
    }
}

/// The room a dialog's window drawn in `ctx` takes beyond its content, in points: the frame
/// the host draws above it ([`platform::draws_frame`]), and on each side the card's inset
/// ([`card_inset`]). A window the person resizes holds its content's least and kept sizes
/// ([`Resize`]) with this room added.
fn chrome(ctx: &egui::Context) -> egui::Vec2 {
    let frame = if platform::draws_frame(ctx.os()) {
        FRAME
    } else {
        0.0
    };
    egui::vec2(0.0, frame) + egui::Vec2::splat(2.0 * card_inset(ctx))
}

/// The width of the bands a window the person resizes resizes from, in points, from the
/// window's edge: through the card's inset ([`card_inset`]) and the main window's band
/// inside the card's edge, so the person resizes from the card they see.
fn resize_band(ctx: &egui::Context) -> f32 {
    card_inset(ctx) + crate::window::RESIZE_BAND
}

/// egui's way to resize a window as winit's.
fn resize_direction(way: egui::ResizeDirection) -> egui_winit::winit::window::ResizeDirection {
    use egui::ResizeDirection as From;
    use egui_winit::winit::window::ResizeDirection as To;
    match way {
        From::North => To::North,
        From::South => To::South,
        From::East => To::East,
        From::West => To::West,
        From::NorthEast => To::NorthEast,
        From::SouthEast => To::SouthEast,
        From::NorthWest => To::NorthWest,
        From::SouthWest => To::SouthWest,
    }
}

/// How a window the person resizes is sized ([`Dialog::resize`]), in points, without the
/// frame the host draws: never smaller than `least`, and opened at `size`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resize {
    pub least: egui::Vec2,
    pub size: egui::Vec2,
}

/// Where [`draw`] keeps whether a field had the keyboard as the last frame ended.
fn typing_id() -> egui::Id {
    egui::Id::unique("dialog host typing")
}

/// Whether a field of the dialog drawn in `ctx` had the keyboard as its last frame ended:
/// Escape and Return are then the field's.
pub fn typing(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(typing_id())).unwrap_or(false)
}

/// Draws `dialog` in `ui`, its window's whole area, as the host does each frame: inside its
/// margin, under a node of its role ([`Dialog::role`]) named by its title, since egui's root node has none
/// (egui issue #8785), then its keys as `ui`'s platform has them ([`Dialog::keys`]).
/// Returns what it asked for, and the size it took with its margin, which its window is
/// given.
pub fn draw(ui: &mut egui::Ui, dialog: &mut dyn Dialog) -> Drawn {
    let framed = platform::draws_frame(ui.ctx().os());
    draw_in(ui, dialog, framed)
}

/// Draws `dialog` in `ui` as [`draw`] does, with the host's frame where `framed`, as inside
/// the main window on every platform (`inside`).
fn draw_in(ui: &mut egui::Ui, dialog: &mut dyn Dialog, framed: bool) -> Drawn {
    let ctx = ui.ctx().clone();
    ctx.data_mut(|d| d.insert_temp(framed_id(), framed));
    let title = dialog.title(&ctx);
    let role = dialog.role();
    let t = theme(&ctx);
    let look = dialog.look(&t);
    let header = dialog.title_bar(&t);
    let (typing, held) = (typing(&ctx), ctx.memory(|m| m.focused()).is_some());
    let focus = Focus::of(&ctx);
    let mut asks = Asks::default();
    let shadowed = shadow(&ctx);
    let margin = if shadowed { MARGIN } else { 0.0 };
    let mut card = egui::Frame::NONE;
    if shadowed {
        card = card
            .fill(look.background)
            .stroke(egui::Stroke::new(t.shape.hairline, t.colors.border))
            .shadow(card_shadow(&t));
    }
    let (mut gesture, mut closed) = (None, false);
    let max_rect = ui.available_rect_before_wrap().shrink(margin);
    let scope = ui.scope_builder(UiBuilder::new().max_rect(max_rect), |ui| {
        card.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let top = ui.cursor().min;
            if framed {
                ui.add_space(FRAME);
            }
            let content = egui::Frame::NONE
                .inner_margin(look.margin)
                .show(ui, |ui| asks = dialog.show(ui));
            if framed {
                // As wide as the content, but never past the window's edge, so its close is
                // always there to press, a window not at its size yet included.
                let width = content
                    .response
                    .rect
                    .width()
                    .min(ui.clip_rect().right() - top.x);
                let strip = egui::Rect::from_min_size(top, egui::vec2(width, FRAME));
                if let Some(colour) = header {
                    ui.painter().rect_filled(strip, 0.0, colour);
                }
                // A dialog's title is its window's frame's; an alert's body starts with its
                // own, as every platform's alerts do.
                let shown = (role != Role::AlertDialog).then_some(title.as_str());
                (gesture, closed) = frame(ui, strip, shown, &mut *dialog);
            }
        });
    });
    scope
        .response
        .widget_info(|| WidgetInfo::labeled(role, true, &title));
    // After the content, so a field or a list of its own has seen the key first.
    default_button::press(&ctx, dialog, (held, typing), &mut asks);
    let keys = dialog.keys(ctx.os());
    let pressed = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
    let escape = keys.escape && pressed(Modifiers::NONE, Key::Escape);
    let free = !typing || asks.gives_escape;
    let mut close = closed || asks.close || escape && free && !asks.keeps_escape;
    close |= keys.cancel && pressed(Modifiers::COMMAND, Key::Period);
    close |= keys.close_window && pressed(Modifiers::COMMAND, Key::W);
    // A text field, not any control with the focus: a choice a list gave the focus back to
    // leaves Escape the dialog's.
    let now = ctx.text_edit_focused();
    ctx.data_mut(|d| d.insert_temp(typing_id(), now));
    let events = ctx.input(|i| presses(&i.events));
    Drawn {
        outputs: asks.outputs,
        close,
        size: scope.response.rect.size() + egui::Vec2::splat(2.0 * margin),
        unread: (!events.is_empty()).then(|| Unread {
            events,
            focus,
            os: ctx.os(),
        }),
        gesture,
    }
}

/// Settles `dialog` in its context `ctx` as its window goes, where a field had the keyboard
/// as the last frame ended ([`typing`]), unseen: a frame of the input its window has queued
/// and not yet drawn, `queued`, where it holds any events, so the field takes the keys typed
/// last; then a frame with the keyboard taken from the field, the window's focus as
/// `queued` has it, which commits what it holds as leaving it does, as Return would, a
/// value it refuses dropped with no error, nothing being left to show one. Returns what
/// those frames asked of the app; nothing, drawing no frame, where no field had the
/// keyboard.
pub fn settle(ctx: &egui::Context, dialog: &mut dyn Dialog, queued: egui::RawInput) -> Vec<Output> {
    if !typing(ctx) {
        return Vec::new();
    }
    let mut outputs = Vec::new();
    let mut frame = |input| {
        let mut drawn = None;
        let _ = ctx.run_ui(input, |ui| {
            drawn = Some(gathered(drawn.take(), draw(ui, &mut *dialog)));
        });
        outputs.extend(drawn.map(|drawn| drawn.outputs).unwrap_or_default());
    };
    let focused = queued.focused;
    if !queued.events.is_empty() {
        frame(queued);
    }
    ctx.memory_mut(|m| {
        if let Some(field) = m.focused() {
            m.surrender_focus(field);
        }
    });
    // No events: the field's commit needs none, and egui keeps the window's size. Whether
    // the window has the focus stays as it was, so Storage sees no window coming back.
    frame(egui::RawInput {
        focused,
        ..egui::RawInput::default()
    });
    outputs
}

/// The frame the host draws at the top of a dialog's window (`platform::draws_frame`),
/// in `strip`: the close button at its end, in the main window's caption style
/// ([`platform::caption_style`]), which closes the dialog as its Cancel, what the dialog
/// keeps before it ([`Dialog::in_frame`]) and `title`, if given, centred ([`frame_title`]);
/// a drag on the rest, the title included, moves the window, and a right-click opens the
/// window's menu. The button comes after the content in the focus order.
fn frame(
    ui: &mut egui::Ui,
    strip: egui::Rect,
    title: Option<&str>,
    dialog: &mut dyn Dialog,
) -> (Option<Gesture>, bool) {
    let ctx = ui.ctx().clone();
    let t = theme(&ctx);
    // First, so the button over it takes its own presses.
    let empty = ui.interact(
        strip,
        ui.scope_id().with("dialog frame"),
        egui::Sense::click_and_drag(),
    );
    let mut end = ui.new_child(
        UiBuilder::new()
            .max_rect(strip)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let style = platform::caption_style(ctx.os());
    end.add_space(style.end_margin());
    let name = apertrust_ui::tr(&ctx, "window-close");
    let close = caption_button(&mut end, Icon::Close, &name, true, style, &t);
    // Over the empty strip too, so its own presses are its own.
    let room = egui::Rect::from_min_max(strip.min, egui::pos2(close.rect.left(), strip.max.y));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(room));
    let taken = dialog.in_frame(&mut inside, room);
    if let Some(title) = title {
        frame_title(
            ui,
            strip,
            close.rect.with_min_x(close.rect.left() - taken),
            title,
        );
    }
    let gesture = if empty.drag_started_by(egui::PointerButton::Primary) {
        Some(Gesture::Move)
    } else if touch::secondary_clicked(&empty, Secondary::Menu) {
        empty.interact_pointer_pos().map(Gesture::Menu)
    } else {
        None
    };
    (gesture, close.clicked())
}

/// Draws a dialog's `title` in its frame's `strip`, as GNOME's own windows show theirs: on
/// one line in the body's size, Medium and `text_strong`, centred on the strip but kept
/// clear of its close button, at `close`, by a gap at each side, moved towards the start
/// where it would reach the button and cut with … where the room is too short. Only painted:
/// it takes no press, so a drag on it moves the window, and it adds no node, since the
/// window is named by its title already.
fn frame_title(ui: &egui::Ui, strip: egui::Rect, close: egui::Rect, title: &str) {
    let t = theme(ui.ctx());
    let gap = t.spacing.l;
    let (start, end) = (strip.left() + gap, close.left() - gap);
    if end <= start {
        return;
    }
    let font = egui::FontId::new(
        t.text.body,
        egui::FontFamily::Name(apertrust_ui::fonts::MEDIUM.into()),
    );
    let mut job =
        egui::text::LayoutJob::simple_singleline(title.to_owned(), font, t.colors.text_strong);
    job.wrap = egui::text::TextWrapping::truncate_at_width(end - start);
    let galley = ui.painter().layout_job(job);
    let width = galley.size().x;
    let left = (strip.center().x - width / 2.0).clamp(start, (end - width).max(start));
    let top = strip.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(left, top), galley, t.colors.text_strong);
}

/// Draws a dialog's buttons at the end of a row, in the order given, which is to be the
/// platform's: on the Mac the default button last, as Cancel, then Export. They are added
/// in that order, from the row's start, so screen readers and Tab meet them in the order
/// they are seen, where a row laid out from its end, as egui's right-to-left layout is,
/// would meet them backwards. Each is a target high at least, 44 in Touch mode. Returns
/// which was clicked, if one was. Their width is the last pass's, and a pass that finds it
/// changed is drawn again.
pub fn buttons(ui: &mut egui::Ui, words: &[&str]) -> Option<usize> {
    let id = ui.make_persistent_id("dialog buttons");
    let width: Option<f32> = ui.data(|d| d.get_temp(id));
    let mut clicked = None;
    let row = ui.horizontal(|ui| {
        ui.add_space((ui.available_width() - width.unwrap_or(0.0)).max(0.0));
        let start = ui.cursor().min.x;
        // A target high at least, 44 in Touch mode.
        let t = theme(ui.ctx());
        let high = t.sizes.target_of(t.sizes.control);
        for (i, words) in words.iter().enumerate() {
            if Button::new(words).height(high).show(ui).clicked() {
                clicked = Some(i);
            }
        }
        ui.min_rect().max.x - start
    });
    if width != Some(row.inner) {
        ui.data_mut(|d| d.insert_temp(id, row.inner));
        ui.ctx().request_discard("a dialog's buttons measured");
    }
    clicked
}

/// What came of asking for an alert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// It is up.
    Shown,
    /// Another alert is up already: nothing was asked.
    Busy,
    /// The platform has no alert to show.
    NoAlerts,
    /// It could not be shown; the cause is logged.
    Failed,
}

/// How an alert ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The button at this index of the request was pressed, by a click or a key.
    Pressed(usize),
    /// The same, with the request's suppression box ticked.
    Ticked(usize),
    /// It ended without one: the system took it away.
    Dismissed,
    /// It was shown, but its window could not be made, as Linux's drawn alert's may not
    /// be: as an alert that could not be shown ([`Ask::Failed`]); the cause is logged.
    Failed,
}

impl Answer {
    /// How the platform's answer ended: the button pressed, if one, and whether the
    /// suppression box was ticked. An alert taken away is dismissed whatever the box held.
    fn of(pressed: Option<usize>, ticked: bool) -> Answer {
        match pressed {
            Some(i) if ticked => Answer::Ticked(i),
            Some(i) => Answer::Pressed(i),
            None => Answer::Dismissed,
        }
    }

    /// Whether the person said yes: the first button of a request, the default, which is
    /// the one that goes ahead.
    pub fn confirmed(self) -> bool {
        matches!(self, Answer::Pressed(0) | Answer::Ticked(0))
    }

    /// Whether the suppression box was ticked, whatever button was pressed.
    pub fn ticked(self) -> bool {
        matches!(self, Answer::Ticked(_))
    }
}

/// The dialog open, as the app sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub form: Form,
    /// Whether its window has the focus.
    pub focused: bool,
}

impl Shown {
    /// Whether it keeps the main window's input from it.
    pub fn modal(&self) -> bool {
        self.form.modal()
    }
}

/// A dialog gone, with the control of the main window that had the focus when it was
/// asked for, which takes it back: after a modal dialog always, and after a modeless window
/// only where the main window's focus has not moved since, as the main window takes input
/// beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub opener: Option<egui::Id>,
}

/// A window the system's file and folder choosers rise from ([`AppDialogs::parent`]): a
/// modal dialog's, the main window's, or a test's.
pub trait Parent: HasWindowHandle + HasDisplayHandle {}

impl<T: HasWindowHandle + HasDisplayHandle + ?Sized> Parent for T {}

/// The dialog host as the app sees it: the host itself, or a test's.
pub trait Dialogs {
    /// Opens `dialog` over the main window, whose context is `main`, in the form its
    /// platform gives it ([`platform::form`]): a modeless window at `place`, where it was
    /// last left, if that is on a screen still, else centred on the main window, as a modal
    /// one always is. Where the same dialog is open as a modeless window already, its
    /// window comes to the front; while any other is open, nothing opens, one dialog at a
    /// time, unless it was asked to close ([`Dialogs::close`]), when this one opens once it
    /// has gone.
    fn open(&mut self, dialog: Box<dyn Dialog>, place: Option<Position>, main: &egui::Context);
    /// The dialog open, if one is: a sheet until AppKit has animated it away. An alert the
    /// host draws ([`platform::draws_alerts`]) comes first while it is open, a modal window
    /// over the dialog or the main window; the system's alerts are not the host's.
    fn shown(&self) -> Option<Shown>;
    /// Whether an alert the host draws is open or asked; never the system's.
    fn alert_shown(&self) -> bool;
    /// Brings the alert the host draws to the front with the focus, if one is open, else
    /// the dialog open if it is a modal window, as a click on the main window does under a
    /// system's modal window; AppKit keeps a sheet's itself, and a modeless window stays
    /// behind the window clicked.
    fn raise(&mut self);
    /// The last dialog gone, once.
    fn closed(&mut self) -> Option<Closed>;
    /// What the dialog open asked of the app since the last call, in order.
    fn outputs(&mut self) -> Vec<Output>;
    /// Closes the dialog open as its Cancel would, as Close Window does: a window at once, a
    /// sheet once AppKit has animated it away. While an alert the host draws is open or
    /// asked, that alert closes instead, answering dismissed, and the dialog under it stays.
    fn close(&mut self);
    /// Hands `handed` to the dialog open ([`Dialog::hand`]), and to one asked for and not
    /// yet made, and asks the open one's window for a frame where it took it; nothing while
    /// none is open or asked.
    fn hand(&mut self, handed: Handed);
    /// The modal dialog's window, a sheet or a modal window shown, if one is open.
    fn parent(&self) -> Option<Arc<dyn Parent>>;
    /// Opens the jobs window, a window of its own beside any dialog, at `place`, where it
    /// was last left, if that is on a screen still, else centred on the main window, whose
    /// context is `main`. Where it is open already, its window comes to the front if `focus`
    /// asks, and nothing changes otherwise. It takes the focus as it opens only if `focus`.
    fn open_jobs(
        &mut self,
        window: jobs::Window,
        place: Option<Position>,
        main: &egui::Context,
        focus: bool,
    );
    /// The jobs window, if open.
    fn jobs_shown(&self) -> Option<Shown>;
    /// Gives the jobs window open the jobs it shows, in the order the app holds them.
    fn set_jobs(&mut self, jobs: Vec<Job>);
    /// Hands the jobs window open the menu the app built for job `job`'s row, which it
    /// opens as it is next drawn ([`jobs::Window::open_menu`]); nothing while it is not open.
    fn jobs_menu(&mut self, job: u64, request: apertrust_ui::popup::Request);
    /// Closes the jobs window open, which stops no job.
    fn close_jobs(&mut self);
    /// Opens the log window, a window of its own beside any dialog and the jobs window, at
    /// `place` as the jobs window opens, with the focus; where it is open already, its
    /// window comes to the front.
    fn open_log(
        &mut self,
        window: log_window::Window,
        place: Option<Position>,
        main: &egui::Context,
    );
    /// The log window, if open.
    fn log_shown(&self) -> Option<Shown>;
    /// Closes the log window open.
    fn close_log(&mut self);
    /// Asks `request` as the system's alert, on the dialog's window if a modal one is shown
    /// (a sheet or a modal window), else on the main window, whose context is `main`, and
    /// returns at
    /// once; the answer comes through [`Dialogs::answer`], and `main` is asked for a frame
    /// when it does. Says whether it was shown, the platform has no alert, or showing it
    /// failed; nothing was asked unless it was shown. One alert at a time: the caller asks
    /// again only after the answer.
    fn ask(&mut self, request: &alert::Request, main: &egui::Context) -> Ask;
    /// The answer to the alert asked, once, when it has gone.
    fn answer(&mut self) -> Option<Answer>;
}

/// Whether a dialog given the form `asked` is to close the dialog `open` first: a modal one
/// over a modeless window, as Settings' is on the Mac, which holds the host's one dialog
/// slot. Elsewhere Settings is modal, and the actions that open a dialog rest under it.
fn closes_first(open: Option<Shown>, asked: Form) -> bool {
    asked.modal() && open.is_some_and(|open| !open.modal())
}

/// The app's side of its dialogs, over the host behind [`Dialogs`] and the dialogs drawn
/// inside the main window (`inside::Inside`): which of the two a dialog opens in, the
/// focus given back as a dialog closes, and Quit held while one is open.
pub struct AppDialogs {
    host: Box<dyn Dialogs>,
    /// The dialogs drawn inside the main window: in Touch mode, and on Android every one.
    inside: inside::Inside,
    /// Whether the host makes windows: not on Android, which gives an app one window
    /// (decision 122), where everything is drawn inside it and the host is never asked.
    windows: bool,
    /// Whether Quit waits for the dialog it closed to go.
    quitting: bool,
    /// What the windows asked that [`AppDialogs::started`] left for [`AppDialogs::outputs`].
    held: Vec<Output>,
}

impl AppDialogs {
    /// The platform's: the host's windows, or on Android the dialogs drawn inside the main
    /// window, the host then making none.
    pub fn of(host: Host) -> AppDialogs {
        AppDialogs {
            windows: !crate::platform::DIALOGS_INSIDE,
            ..AppDialogs::new(host)
        }
    }

    pub fn new(host: impl Dialogs + 'static) -> AppDialogs {
        AppDialogs {
            host: Box::new(host),
            inside: inside::Inside::default(),
            windows: true,
            quitting: false,
            held: Vec::new(),
        }
    }

    /// The host and the dialogs drawn inside the main window, in that order: a dialog, an
    /// alert or a window open is in one of them.
    fn both(&self) -> [&dyn Dialogs; 2] {
        [self.host.as_ref(), &self.inside]
    }

    fn both_mut(&mut self) -> [&mut dyn Dialogs; 2] {
        [self.host.as_mut(), &mut self.inside]
    }

    /// Where the alerts open: the host's windows, or inside the main window where the host
    /// makes none.
    fn windows(&mut self) -> &mut dyn Dialogs {
        if self.windows {
            self.host.as_mut()
        } else {
            &mut self.inside
        }
    }

    /// Whether a dialog, the jobs window or the log window asked over `main` opens inside
    /// it: always in Touch mode ([`task::always_inside`]), and where the host makes no
    /// window. A task window (`task`) never in Touch mode: Import's presentation has chosen
    /// its window already, from the start window, whose room is too small for it inside.
    fn opens_inside(&self, main: &egui::Context, task: bool) -> bool {
        !self.windows || (task::always_inside(apertrust_ui::mode(main)) && !task)
    }

    /// Whether the jobs or the log window, open in the host as `host` says and inside the
    /// main window as `inside` does, is asked for inside the main window, `main`'s: where it
    /// is open already, so it stays where it opened as the mode changes, else as a dialog
    /// opens ([`AppDialogs::opens_inside`]).
    fn stays_inside(
        &self,
        host: Option<Shown>,
        inside: Option<Shown>,
        main: &egui::Context,
    ) -> bool {
        match (host, inside) {
            (_, Some(_)) => true,
            (Some(_), None) => false,
            (None, None) => self.opens_inside(main, false),
        }
    }

    /// Opens `dialog` over the main window, `main`'s: inside it in Touch mode, modal there
    /// whatever its form (decision 114), else in the host, a modeless window at `place`
    /// where it is on a screen ([`Dialogs::open`]). One dialog at a time: a modal one asked
    /// while a modeless window holds the host's place, Settings' on the Mac, closes that
    /// first, every change it made kept as it was made, and opens once it has gone
    /// ([`closes_first`]); no modal dialog asked is dropped. A dialog open stays where it
    /// opened as the mode changes, until it closes.
    pub fn open(&mut self, dialog: impl Dialog, place: Option<Position>, main: &egui::Context) {
        let os = main.os();
        let task = (&dialog as &dyn Any).is::<task::TaskWindow>();
        let inside = self.opens_inside(main, task);
        let form = if inside {
            Form::Modal
        } else {
            platform::form(dialog.form(os), os)
        };
        if closes_first(self.host.shown(), form) {
            self.host.close();
        }
        if inside {
            self.inside.open(Box::new(dialog), place, main);
        } else {
            self.host.open(Box::new(dialog), place, main);
        }
    }

    /// Closes the modeless window that holds the dialog's place, Settings' on the Mac, as a
    /// modal dialog opening would ([`closes_first`]): what opens inside the main window
    /// instead, a task's (decision 114), is modal too.
    pub fn close_modeless(&mut self) {
        if closes_first(self.host.shown(), Form::Modal) {
            self.host.close();
        }
    }

    /// Hands `handed` to the dialog open or asked for, a task window's or Settings'
    /// ([`Dialogs::hand`]).
    pub fn hand(&mut self, handed: Handed) {
        for dialogs in self.both_mut() {
            dialogs.hand(handed.clone());
        }
    }

    /// The window the system's file and folder choosers rise from where it is not the main
    /// window: the open modal dialog's, if one is open ([`Dialogs::parent`]); none for a
    /// dialog inside the main window.
    pub fn parent(&self) -> Option<Arc<dyn Parent>> {
        self.host.parent()
    }

    /// Brings a modal dialog's window forward, as a click on the main window under it asks
    /// ([`Dialogs::raise`]).
    pub fn raise(&mut self) {
        self.host.raise();
    }

    /// The dialog open, if one is, the jobs and the log windows left out: an alert first.
    pub fn dialog_shown(&self) -> Option<Shown> {
        self.both().into_iter().find_map(|dialogs| dialogs.shown())
    }

    /// Whether a modal window of the host's is open, a sheet or a modal window, which keeps
    /// the main window's input from it; a dialog inside the main window is drawn from it.
    pub fn window_modal(&self) -> bool {
        self.host.shown().is_some_and(|shown| shown.modal())
    }

    /// Whether a dialog, the log window, or on Android an alert, is drawn inside the main
    /// window: the main window is held as under a task inside it, its Toolbar at rest
    /// (decision 114). The jobs card holds nothing, modal to nothing.
    pub fn inside_shown(&self) -> bool {
        let inside = &self.inside as &dyn Dialogs;
        inside.shown().is_some() || inside.log_shown().is_some()
    }

    /// The jobs card inside the main window as it was drawn, if it is open: F6's region
    /// after the Toolbar, whose spinner it hangs from.
    pub fn jobs_card(&self) -> Option<egui::Rect> {
        self.inside.jobs_panel()
    }

    /// Keeps this frame's Tab among the stops of what is on top inside the main window,
    /// before anything is drawn ([`inside::Inside::keep_tab`]).
    pub fn keep_tab(&self, main: &egui::Context) {
        self.inside.keep_tab(main);
    }

    /// The windows open, as one: the first modal one's form, else the dialog's, which is
    /// what keeps the main window's input, and the focus if any window has it. The jobs and
    /// the log window are modeless but inside the main window, where the log is modal.
    pub fn shown(&self) -> Option<Shown> {
        let mut windows = vec![self.dialog_shown()];
        for dialogs in self.both() {
            windows.extend([dialogs.jobs_shown(), dialogs.log_shown()]);
        }
        let windows: Vec<Shown> = windows.into_iter().flatten().collect();
        let focused = windows.iter().any(|shown| shown.focused);
        let form = windows
            .iter()
            .find(|shown| shown.modal())
            .or(windows.first())?;
        Some(Shown { focused, ..*form })
    }

    /// What the windows open asked of the app since the last call.
    pub fn outputs(&mut self) -> Vec<Output> {
        let mut outputs = std::mem::take(&mut self.held);
        for dialogs in self.both_mut() {
            outputs.extend(dialogs.outputs());
        }
        outputs
    }

    /// The jobs the task windows started since the last call, by their commands' numbers
    /// (`task::Asked::Started`), taken before the frame's events are drained, so a job's
    /// `Added` is never read before the app knows it for its own (decision 113). What else
    /// they asked waits for [`AppDialogs::outputs`], in order.
    pub fn started(&mut self) -> Vec<u64> {
        let mut started = Vec::new();
        let mut outputs = Vec::new();
        for dialogs in self.both_mut() {
            outputs.extend(dialogs.outputs());
        }
        for output in outputs {
            match output {
                Output::Task(_, task::Asked::Started(number)) => started.push(number),
                output => self.held.push(output),
            }
        }
        started
    }

    /// Opens the jobs window, or brings it forward ([`Dialogs::open_jobs`]): where it is
    /// open already, else in Touch mode a card inside the main window, hung under the jobs
    /// spinner and modal to nothing (decision 94), else in the host.
    pub fn open_jobs(
        &mut self,
        window: jobs::Window,
        place: Option<Position>,
        main: &egui::Context,
        focus: bool,
    ) {
        if self.stays_inside(self.host.jobs_shown(), self.inside.jobs_shown(), main) {
            self.inside.open_jobs(window, place, main, focus);
        } else {
            self.host.open_jobs(window, place, main, focus);
        }
    }

    /// Whether the jobs window is a card inside the main window and open, which the
    /// spinner closes (`jobs::spinner`).
    pub fn jobs_card_shown(&self) -> bool {
        self.inside.jobs_shown().is_some()
    }

    /// Whether the jobs card is open, where the spinner opens and closes one (`jobs::spinner`):
    /// where the jobs window stays inside the main window, `main`'s, as
    /// [`AppDialogs::open_jobs`] has it; none where the spinner opens the host's window.
    pub fn spinner_expanded(&self, main: &egui::Context) -> Option<bool> {
        let (host, inside) = (self.host.jobs_shown(), self.inside.jobs_shown());
        self.stays_inside(host, inside, main)
            .then_some(inside.is_some())
    }

    /// Closes the jobs card inside the main window, if it is open.
    pub fn close_jobs_card(&mut self) {
        self.inside.close_jobs();
    }

    /// Where the jobs window is: inside the main window where its card is open, else the
    /// host's, open, asked for or neither.
    fn jobs(&mut self) -> &mut dyn Dialogs {
        if self.inside.jobs_shown().is_some() {
            &mut self.inside
        } else {
            self.host.as_mut()
        }
    }

    /// Gives the jobs window open the jobs it shows.
    pub fn set_jobs(&mut self, jobs: Vec<Job>) {
        self.jobs().set_jobs(jobs);
    }

    /// Hands the jobs window open a row's menu ([`Dialogs::jobs_menu`]).
    pub fn jobs_menu(&mut self, job: u64, request: apertrust_ui::popup::Request) {
        self.jobs().jobs_menu(job, request);
    }

    /// Opens the log window, or brings it forward ([`Dialogs::open_log`]): where it is
    /// open already, else inside the main window in Touch mode, as a dialog opens.
    pub fn open_log(
        &mut self,
        window: log_window::Window,
        place: Option<Position>,
        main: &egui::Context,
    ) {
        if self.stays_inside(self.host.log_shown(), self.inside.log_shown(), main) {
            self.inside.open_log(window, place, main);
        } else {
            self.host.open_log(window, place, main);
        }
    }

    /// Closes the log window where it is drawn inside the main window, modal there as every
    /// card but the jobs card is (decision 114), so the dialog it asks for, Settings, can
    /// open in its place.
    /// The log in its own window, modeless, stays.
    pub fn close_log_inside(&mut self) {
        Dialogs::close_log(&mut self.inside);
    }

    /// Closes the window with the focus, as Close Window does: the jobs or the log window
    /// if it has it, else the dialog, in its window or inside the main window.
    pub fn close(&mut self) {
        let focused = |shown: Option<Shown>| shown.is_some_and(|shown| shown.focused);
        let jobs = self.both().iter().any(|d| focused(d.jobs_shown()));
        let log = self.both().iter().any(|d| focused(d.log_shown()));
        let dialog = self.both().iter().any(|d| focused(d.shown()));
        let both = self.both_mut();
        if dialog || !(jobs || log) {
            let open = both.into_iter().find(|dialogs| dialogs.shown().is_some());
            if let Some(dialogs) = open {
                dialogs.close();
            }
        } else if jobs {
            both.into_iter().for_each(|dialogs| dialogs.close_jobs());
        } else {
            both.into_iter().for_each(|dialogs| dialogs.close_log());
        }
    }

    /// Asks `request` as the system's alert ([`Dialogs::ask`]).
    pub fn ask(&mut self, request: &alert::Request, main: &egui::Context) -> Ask {
        self.windows().ask(request, main)
    }

    /// Whether an alert the host draws is open or asked ([`Dialogs::alert_shown`]).
    pub fn alert_shown(&self) -> bool {
        self.both().iter().any(|dialogs| dialogs.alert_shown())
    }

    /// The answer to the alert asked, once, when it has gone.
    pub fn answer(&mut self) -> Option<Answer> {
        self.windows().answer()
    }

    /// Whether Quit, or a close of the main window, may run now. Not while a dialog is
    /// open: the dialog closes as its Cancel, and Quit waits for it to go
    /// ([`AppDialogs::frame`]), since AppKit closes no window a sheet hangs on. While an
    /// alert the host draws asks, nothing happens, as under the Mac's `NSAlert`: the alert
    /// is the person's to answer, and the dialog under it stays.
    pub fn quit(&mut self) -> bool {
        if self.alert_shown() {
            return false;
        }
        if self.shown().is_none() {
            return true;
        }
        for dialogs in self.both_mut() {
            dialogs.close();
            dialogs.close_jobs();
            dialogs.close_log();
        }
        self.quitting = true;
        false
    }

    /// Before each of the main window's frames, `main`'s: gives the focus back to the
    /// control that had it when the dialog that closed was asked for, unless `give_back`
    /// is false, a task open inside the main window keeping it; and says whether Quit, held
    /// for a dialog, may run now that it has gone.
    pub fn frame(&mut self, main: &egui::Context, give_back: bool) -> bool {
        for dialogs in self.both_mut() {
            if let Some(Closed { opener: Some(id) }) = dialogs.closed()
                && give_back
            {
                main.memory_mut(|m| m.request_focus(id));
            }
        }
        let quit = self.quitting && self.shown().is_none();
        if quit {
            self.quitting = false;
        }
        quit
    }

    /// Runs `draw`, which draws a task inside the main window, `main`, under what is open
    /// there ([`inside::Inside::under`]): without the keys while a dialog is over it.
    pub fn under<R>(&self, main: &egui::Context, draw: impl FnOnce() -> R) -> R {
        self.inside.under(main, draw)
    }

    /// Draws what is open inside the main window, whose context is `main`, below its
    /// Toolbar, `below`, once a frame, as a task inside it is drawn (decision 114), the jobs
    /// card hung under the Toolbar's jobs spinner, `spinner`, where it has one.
    pub fn draw(&mut self, main: &egui::Context, below: egui::Rect, spinner: Option<egui::Rect>) {
        self.inside.draw(main, below, spinner);
    }
}

/// The host, shared by the app, which asks for dialogs, and `Gated`, which runs them.
#[derive(Clone)]
pub struct Host(Rc<RefCell<Inner>>);

struct Inner {
    /// Sends the dialogs' repaints and AccessKit requests to the event loop.
    proxy: Arc<Mutex<EventLoopProxy<eframe::UserEvent>>>,
    /// The engine's device and eframe's window, once eframe has made them. The window is
    /// eframe's to drop: held here, it would never close, and eframe's loop would never
    /// end.
    render: Option<RenderState>,
    main: Weak<Window>,
    /// What each window is asked for, and the window open, by [`Slot`].
    asked: [Option<Asked>; SLOTS],
    open: [Option<Open>; SLOTS],
    closed: Option<Closed>,
    outputs: Vec<Output>,
    /// Whether each window open is to close as its Cancel would.
    close: [bool; SLOTS],
    /// How the alert asked ended, set from the run loop once its sheet has gone.
    answer: Rc<Cell<Option<Answer>>>,
}

/// A dialog asked for, made by the next callback.
struct Asked {
    dialog: Box<dyn Dialog>,
    /// Whether its window takes the focus as it shows.
    focus: bool,
    /// Where its window was last left.
    place: Option<Position>,
    main: egui::Context,
    at: Instant,
}

/// Where a dialog is in its life: a window's shows and goes at once, a sheet's comes and
/// goes in AppKit's animation, started from the run loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The sheet's presentation scheduled, AppKit's `beginSheet:` not returned yet; to end
    /// once it has, if a close was asked meanwhile.
    Beginning {
        close: bool,
    },
    Shown,
    /// The sheet's end scheduled: its window stays until AppKit's `endSheet:` returns.
    Ending,
}

/// What the host does next with a dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// It stays, in this phase.
    Stay(Phase),
    /// Its sheet's end is to be scheduled.
    EndSheet,
    /// It goes, its window with it.
    Gone,
}

/// The next step for a dialog in `phase`, shown as `form`, as a close is asked (`close`)
/// and once AppKit's call for its sheet has returned (`returned`): a window goes at once; a
/// sheet slides in before it can slide away, a close asked meanwhile waiting for it, and
/// goes once it has slid away, a close asked then changing nothing.
fn step(phase: Phase, form: Form, close: bool, returned: bool) -> Step {
    match phase {
        Phase::Beginning { close: asked } if returned => {
            if asked || close {
                Step::EndSheet
            } else {
                Step::Stay(Phase::Shown)
            }
        }
        Phase::Beginning { close: asked } => Step::Stay(Phase::Beginning {
            close: asked || close,
        }),
        Phase::Shown if close && form == Form::Sheet => Step::EndSheet,
        Phase::Shown if close => Step::Gone,
        Phase::Shown => Step::Stay(Phase::Shown),
        Phase::Ending if returned => Step::Gone,
        Phase::Ending => Step::Stay(Phase::Ending),
    }
}

/// The dialog open, in its window.
struct Open {
    slot: Slot,
    dialog: Box<dyn Dialog>,
    /// The form the platform gave it, a modal window where a sheet could not be presented.
    form: Form,
    phase: Phase,
    /// Set as AppKit's call for the sheet returns, from the run loop; the host moves the
    /// phase on at its next callback.
    returned: Rc<Cell<bool>>,
    /// Dropped before the window, as the surface draws into it.
    painter: egui_wgpu::winit::Painter,
    state: egui_winit::State,
    ctx: egui::Context,
    window: Arc<Window>,
    /// The window it was made over, its owner, disabled while a modal one is open on
    /// Windows ([`platform::owner_enabled`]); weak, as the host's own, so an open dialog
    /// never keeps the main window.
    parent: Weak<Window>,
    info: egui::ViewportInfo,
    /// The main window's context, whose interface scale the dialog follows.
    main: egui::Context,
    opener: Option<egui::Id>,
    focused: bool,
    /// The title the window was given, in the dialog's language.
    title: String,
    /// The size the content last took, and the one its window was given, in points.
    size: egui::Vec2,
    fitted: Option<egui::Vec2>,
    /// Whether it has drawn a frame.
    painted: bool,
    /// Whether its last frame handed a move to the system, which may keep the press's
    /// release from it.
    moved: bool,
    /// When the dialog's context asked to be drawn again, if it has.
    repaint: Option<Instant>,
    /// The main window's chosen theme as the window last followed it
    /// ([`Open::follow_look`]).
    theme: Option<Arc<apertrust_ui::Theme>>,
    /// Whether the person resizes it ([`Dialog::resize`]): then it never takes its
    /// content's size, which takes the window's.
    resizable: bool,
}

impl Host {
    /// The host, sending through `proxy`, the event loop's.
    pub fn new(proxy: EventLoopProxy<eframe::UserEvent>) -> Host {
        Host(Rc::new(RefCell::new(Inner {
            proxy: Arc::new(Mutex::new(proxy)),
            render: None,
            main: Weak::new(),
            asked: Default::default(),
            open: Default::default(),
            closed: None,
            outputs: Vec::new(),
            close: [false; SLOTS],
            answer: Rc::new(Cell::new(None)),
        })))
    }

    /// Gives the host the engine's device, from eframe's `render`, and eframe's window,
    /// `main`, once eframe has made them.
    pub fn attach(&self, render: RenderState, main: Option<Arc<Window>>) {
        let mut inner = self.0.borrow_mut();
        inner.render = Some(render);
        inner.main = main.as_ref().map_or_else(Weak::new, Arc::downgrade);
    }

    /// Whether `window` is one of the host's.
    pub fn owns(&self, window: WindowId) -> bool {
        self.0.borrow().slot_of(window).is_some()
    }

    /// Handles one of the host's windows' events.
    pub fn window_event(
        &self,
        event_loop: &ActiveEventLoop,
        window: WindowId,
        event: &WindowEvent,
    ) {
        let mut inner = self.0.borrow_mut();
        let Some(slot) = inner.slot_of(window) else {
            return;
        };
        // The window an alert rose from takes no input while it asks, and a press on it
        // brings the alert forward, as the main window does under a modal one.
        if inner.held_by_alert() == Some(slot) {
            let under = under_alert(event);
            if under.raises {
                inner.raise_alert();
            }
            if !under.handled {
                return;
            }
        }
        let Some(open) = inner.open[slot.index()].as_mut() else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => {
                // A sheet on its way out is not drawn again, nor asks for anything.
                if open.phase == Phase::Ending {
                    return;
                }
                let drawn = open.paint(event_loop);
                if open.fit() {
                    open.window.request_redraw();
                }
                for output in drawn.outputs {
                    inner.output(slot, output);
                }
                if let Some(unread) = drawn.unread {
                    inner.output(slot, Output::Keys(unread));
                }
                if drawn.close {
                    inner.advance(slot, true);
                }
                return;
            }
            WindowEvent::CloseRequested => return inner.advance(slot, true),
            WindowEvent::Resized(size) => {
                if let (Some(width), Some(height)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    open.painter
                        .on_window_resized(ViewportId::ROOT, width, height);
                }
                // Not the size it was given: on Wayland a size asked for before the
                // compositor's first configure is lost, the window kept at its first
                // guess. Asked again on the next frame, it holds.
                if !open.fits(*size) {
                    open.fitted = None;
                    open.window.request_redraw();
                }
            }
            WindowEvent::Focused(focused) => {
                open.focused = *focused;
                // The menus and the actions follow the focused window.
                open.main.request_repaint();
            }
            _ => {}
        }
        if open.state.on_window_event(&open.window, event).repaint {
            open.window.request_redraw();
        }
    }

    /// Takes a user event of the host's, a window's repaint or AccessKit request, and
    /// gives back any other, eframe's.
    pub fn user_event(&self, event: eframe::UserEvent) -> Option<eframe::UserEvent> {
        let mut inner = self.0.borrow_mut();
        match event {
            eframe::UserEvent::RequestRepaint {
                viewport_id, when, ..
            } if Slot::of_viewport(viewport_id).is_some() => {
                let slot = Slot::of_viewport(viewport_id)?;
                if let Some(open) = inner.open[slot.index()].as_mut() {
                    open.repaint = Some(open.repaint.map_or(when, |at| at.min(when)));
                }
                None
            }
            eframe::UserEvent::AccessKitActionRequest(request) => {
                let Some(slot) = inner.slot_of(request.window_id) else {
                    return Some(eframe::UserEvent::AccessKitActionRequest(request));
                };
                // A screen reader's actions are input too, which the window an alert rose
                // from takes none of.
                let held = inner.held_by_alert() == Some(slot);
                let open = inner.open[slot.index()].as_mut()?;
                use egui_winit::accesskit_winit::WindowEvent as Access;
                match request.window_event {
                    Access::InitialTreeRequested => open.ctx.enable_accesskit(),
                    Access::ActionRequested(_) if held => {}
                    Access::ActionRequested(request) => {
                        open.state.on_accesskit_action_request(request);
                    }
                    Access::AccessibilityDeactivated => open.ctx.disable_accesskit(),
                }
                open.window.request_redraw();
                None
            }
            event => Some(event),
        }
    }

    /// After each of eframe's callbacks: moves a sheet on once AppKit's call for it has
    /// returned, closes the windows asked to close, makes the ones asked for, follows the
    /// interface's scale, and asks for each window's frame once it is due.
    pub fn run(&self, event_loop: &ActiveEventLoop) {
        let mut inner = self.0.borrow_mut();
        let close = std::mem::take(&mut inner.close);
        for slot in Slot::ALL {
            inner.advance(slot, close[slot.index()]);
        }
        // A dialog asked while its slot's window closes waits for it to have gone: a sheet
        // until AppKit has animated it away.
        for slot in Slot::ALL {
            if inner.open[slot.index()].is_none()
                && let Some(asked) = inner.asked[slot.index()].take()
            {
                inner.make(event_loop, slot, asked);
            }
        }
        for open in inner.open.iter_mut().flatten() {
            open.follow_scale();
            open.follow_look();
            if open.repaint.is_some_and(|at| at <= Instant::now()) {
                open.repaint = None;
                open.window.request_redraw();
            }
        }
    }

    /// Before the loop waits: wakes it when a window's next frame is due, or eframe's,
    /// whichever comes first.
    pub fn wait(&self, event_loop: &ActiveEventLoop) {
        let inner = self.0.borrow();
        let due = inner.open.iter().flatten().filter_map(|open| open.repaint);
        let Some(at) = due.min() else {
            return;
        };
        match event_loop.control_flow() {
            ControlFlow::Poll => {}
            ControlFlow::Wait => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            ControlFlow::WaitUntil(eframe) => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(eframe.min(at)));
            }
        }
    }

    /// As the loop ends: lets the windows open go with it, with no animation, since the run
    /// loop runs no more, each dialog told it closes ([`Dialog::closing`]).
    pub fn exiting(&self) {
        let open = std::mem::take(&mut self.0.borrow_mut().open);
        for mut open in open.into_iter().flatten() {
            open.dialog.closing();
        }
    }
}

impl Dialogs for Host {
    fn open(&mut self, dialog: Box<dyn Dialog>, place: Option<Position>, main: &egui::Context) {
        let mut inner = self.0.borrow_mut();
        let slot = Slot::Dialog.index();
        let ask = match &inner.open[slot] {
            Some(open) if open.form == Form::Modeless && open.dialog.id() == dialog.id() => {
                platform::activate(&open.window);
                false
            }
            // Asked to close, as a modal dialog asked over a modeless window closes it
            // (`AppDialogs::open`): made once it has gone ([`Host::run`]).
            Some(_) => inner.close[slot],
            None => true,
        };
        if ask {
            inner.asked[slot] = Some(Asked {
                dialog,
                focus: true,
                place,
                main: main.clone(),
                at: Instant::now(),
            });
        }
    }

    fn shown(&self) -> Option<Shown> {
        let inner = self.0.borrow();
        inner.open[Slot::Alert.index()]
            .as_ref()
            .or(inner.open[Slot::Dialog.index()].as_ref())
            .map(|open| Shown {
                form: open.form,
                focused: open.focused,
            })
    }

    fn alert_shown(&self) -> bool {
        let inner = self.0.borrow();
        let alert = Slot::Alert.index();
        inner.open[alert].is_some() || inner.asked[alert].is_some()
    }

    fn raise(&mut self) {
        let inner = self.0.borrow();
        let open = inner.open[Slot::Alert.index()]
            .as_ref()
            .or(inner.open[Slot::Dialog.index()].as_ref());
        if let Some(open) = open
            && open.form == Form::Modal
            && !open.focused
        {
            platform::activate(&open.window);
        }
    }

    fn closed(&mut self) -> Option<Closed> {
        self.0.borrow_mut().closed.take()
    }

    fn outputs(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.0.borrow_mut().outputs)
    }

    fn close(&mut self) {
        let mut inner = self.0.borrow_mut();
        let alert = Slot::Alert.index();
        if inner.open[alert].is_some() || inner.asked[alert].is_some() {
            inner.asked[alert] = None;
            inner.close[alert] = true;
        } else {
            inner.close[Slot::Dialog.index()] = true;
        }
    }

    fn hand(&mut self, handed: Handed) {
        let mut inner = self.0.borrow_mut();
        let slot = Slot::Dialog.index();
        // Asked for and not yet made, it takes it too, as the jobs window its rows.
        if let Some(asked) = inner.asked[slot].as_mut() {
            asked.dialog.hand(handed.clone());
        }
        if let Some(open) = inner.open[slot].as_mut()
            && open.dialog.hand(handed)
        {
            open.window.request_redraw();
        }
    }

    fn parent(&self) -> Option<Arc<dyn Parent>> {
        let parent = self.0.borrow().alert_parent()?;
        Some(parent)
    }

    fn open_jobs(
        &mut self,
        window: jobs::Window,
        place: Option<Position>,
        main: &egui::Context,
        focus: bool,
    ) {
        let mut inner = self.0.borrow_mut();
        let slot = Slot::Jobs.index();
        // Open, or asked twice before it is made: the window takes the new ask
        // (`jobs::Window::again`), a click keeping it open and an automatic open adding the
        // jobs it waits for to close itself; the stronger focus stays, so a click's is never
        // lost to an automatic open after it.
        if let Some(open) = inner.open[slot].as_mut() {
            if let Some(shown) = dialog_mut::<jobs::Window>(&mut open.dialog) {
                shown.again(window, focus);
            }
            if focus {
                platform::activate(&open.window);
            }
        } else if let Some(asked) = inner.asked[slot].as_mut() {
            if let Some(shown) = dialog_mut::<jobs::Window>(&mut asked.dialog) {
                shown.again(window, focus);
            }
            asked.focus |= focus;
        } else {
            inner.asked[slot] = Some(Asked {
                dialog: Box::new(window),
                focus,
                place,
                main: main.clone(),
                at: Instant::now(),
            });
        }
    }

    fn jobs_shown(&self) -> Option<Shown> {
        let inner = self.0.borrow();
        inner.open[Slot::Jobs.index()].as_ref().map(|open| Shown {
            form: open.form,
            focused: open.focused,
        })
    }

    fn set_jobs(&mut self, jobs: Vec<Job>) {
        let mut inner = self.0.borrow_mut();
        let slot = Slot::Jobs.index();
        if let Some(open) = inner.open[slot].as_mut() {
            if dialog_mut::<jobs::Window>(&mut open.dialog).is_some_and(|window| window.set(jobs)) {
                open.window.request_redraw();
            }
        } else if let Some(asked) = inner.asked[slot].as_mut()
            && let Some(window) = dialog_mut::<jobs::Window>(&mut asked.dialog)
        {
            window.set(jobs);
        }
    }

    fn jobs_menu(&mut self, job: u64, request: apertrust_ui::popup::Request) {
        let mut inner = self.0.borrow_mut();
        if let Some(open) = inner.open[Slot::Jobs.index()].as_mut()
            && let Some(window) = dialog_mut::<jobs::Window>(&mut open.dialog)
        {
            window.open_menu(job, request);
            open.window.request_redraw();
        }
    }

    fn close_jobs(&mut self) {
        self.0.borrow_mut().close[Slot::Jobs.index()] = true;
    }

    fn open_log(
        &mut self,
        window: log_window::Window,
        place: Option<Position>,
        main: &egui::Context,
    ) {
        let mut inner = self.0.borrow_mut();
        let slot = Slot::Log.index();
        match &inner.open[slot] {
            Some(open) => platform::activate(&open.window),
            None => {
                inner.asked[slot] = Some(Asked {
                    dialog: Box::new(window),
                    focus: true,
                    place,
                    main: main.clone(),
                    at: Instant::now(),
                });
            }
        }
    }

    fn log_shown(&self) -> Option<Shown> {
        let inner = self.0.borrow();
        inner.open[Slot::Log.index()].as_ref().map(|open| Shown {
            form: open.form,
            focused: open.focused,
        })
    }

    fn close_log(&mut self) {
        self.0.borrow_mut().close[Slot::Log.index()] = true;
    }

    fn ask(&mut self, request: &alert::Request, main: &egui::Context) -> Ask {
        let mut inner = self.0.borrow_mut();
        if platform::draws_alerts(main.os()) {
            let Inner {
                asked,
                open,
                answer,
                ..
            } = &mut *inner;
            let slot = Slot::Alert.index();
            return ask_drawn(
                &mut asked[slot],
                open[slot].is_some(),
                request,
                answer,
                main,
            );
        }
        // The modal dialog's window if one is up, else the main window: a window with a
        // sheet already would queue the alert behind it, and the main window takes no
        // input under a modal one.
        let sheet = inner.open[Slot::Dialog.index()]
            .as_ref()
            .filter(|open| open.form.modal() && open.phase == Phase::Shown)
            .map(|open| open.window.clone());
        let Some(parent) = sheet.or_else(|| inner.main.upgrade()) else {
            tracing::warn!(target: "gpu", "alert not shown: the main window is not up yet");
            return Ask::Failed;
        };
        let buttons: Vec<apertrust_display::AlertButton<'_>> = request
            .buttons
            .iter()
            .enumerate()
            .map(|(i, button)| apertrust_display::AlertButton {
                default: i == request.default,
                title: &button.label,
                role: match button.role {
                    alert::Role::Default => apertrust_display::ButtonRole::Default,
                    alert::Role::Cancel => apertrust_display::ButtonRole::Cancel,
                    alert::Role::Destructive => apertrust_display::ButtonRole::Destructive,
                },
            })
            .collect();
        let (answer, wake) = (Rc::clone(&inner.answer), main.clone());
        let answered = move |pressed: Option<usize>, ticked: bool| {
            answer.set(Some(Answer::of(pressed, ticked)));
            wake.request_repaint();
        };
        match apertrust_display::begin_alert(
            &*parent,
            &request.title,
            &request.message,
            &buttons,
            request.suppression.as_deref(),
            answered,
        ) {
            Ok(true) => Ask::Shown,
            Ok(false) => Ask::NoAlerts,
            Err(e) => {
                tracing::warn!(target: "gpu", "alert not shown: {e}");
                Ask::Failed
            }
        }
    }

    fn answer(&mut self) -> Option<Answer> {
        self.0.borrow().answer.take()
    }
}

impl Inner {
    /// The window of the host's with the id `window`, if it is one's.
    fn slot_of(&self, window: WindowId) -> Option<Slot> {
        Slot::ALL.into_iter().find(|slot| {
            self.open[slot.index()]
                .as_ref()
                .is_some_and(|open| open.window.id() == window)
        })
    }

    /// The window of the host's an alert or a chooser rises from, the modal dialog's while
    /// it is shown; none, for the main window.
    fn alert_parent(&self) -> Option<Arc<Window>> {
        self.open[Slot::Dialog.index()]
            .as_ref()
            .filter(|open| open.form.modal() && open.phase == Phase::Shown)
            .map(|open| open.window.clone())
    }

    /// The host's window an alert open or asked rose from ([`Inner::alert_parent`]), which
    /// takes no input while it asks; none where it rose from the main window, which the
    /// app's `raw_input_hook` holds, or where no alert asks.
    fn held_by_alert(&self) -> Option<Slot> {
        let alert = Slot::Alert.index();
        let asks = self.open[alert].is_some() || self.asked[alert].is_some();
        (asks && self.alert_parent().is_some()).then_some(Slot::Dialog)
    }

    /// Brings the alert open forward, as a press on the window it rose from asks.
    fn raise_alert(&self) {
        if let Some(open) = &self.open[Slot::Alert.index()] {
            platform::activate(&open.window);
        }
    }

    /// Makes the window `asked` for in `slot` ([`Inner::make_window`]). An alert whose window
    /// cannot be made answers [`Answer::Failed`], as the system's alert that cannot be shown
    /// does, rather than seem dismissed by the person.
    fn make(&mut self, event_loop: &ActiveEventLoop, slot: Slot, asked: Asked) {
        let main = asked.main.clone();
        if !self.make_window(event_loop, slot, asked) && slot == Slot::Alert {
            // Whenever the alert's dialog was dropped, before or after this: its drop
            // answers dismissed only where no answer is set, and this one is set over it.
            self.answer.set(Some(Answer::Failed));
            main.request_repaint();
        }
    }

    /// Makes the window `asked` for in `slot` and shows it once its first frame is drawn at
    /// its content's size, logging under `perf` how long that took. Returns whether it was
    /// made; why not is logged.
    fn make_window(&mut self, event_loop: &ActiveEventLoop, slot: Slot, asked: Asked) -> bool {
        let (Some(render), Some(main)) = (self.render.clone(), self.main.upgrade()) else {
            tracing::warn!(target: "gpu", "dialog not shown: the main window is not up yet");
            return false;
        };
        let Asked {
            dialog,
            focus,
            place,
            main: from,
            at,
        } = asked;
        let zoom = from.zoom_factor();
        let ctx = context(&from, &self.proxy, slot.viewport());
        // Its colours converted as the main window's (decision 26).
        crate::display_colour::install_like(&ctx, &from, format!("{slot:?}").to_lowercase());
        let title = dialog.title(&from);
        let os = from.os();
        // Decided once, from the main window: X11 or Wayland is known only at run time.
        let shadowed = platform::shadowed(os, platform::wayland(&main));
        set_shadow(&ctx, shadowed);
        let form = platform::form(dialog.form(os), os);
        let parent = match slot {
            Slot::Alert => self.alert_parent().unwrap_or_else(|| main.clone()),
            _ => main.clone(),
        };
        // A first guess, which the first frame corrects before the window shows.
        let guess = egui::vec2(400.0, 300.0) * zoom;
        let logical = |size: egui::Vec2| LogicalSize::new(f64::from(size.x), f64::from(size.y));
        let attributes = Window::default_attributes()
            .with_title(&title)
            .with_inner_size(logical(guess))
            .with_resizable(false)
            .with_enabled_buttons(WindowButtons::CLOSE)
            .with_visible(false)
            .with_transparent(shadowed);
        // One the person resizes opens at its size, never smaller than its least, the
        // frame the host draws on top of both.
        let resize = dialog.resize();
        let attributes = match resize {
            Some(resize) => {
                let frame = chrome(&ctx);
                attributes
                    .with_resizable(true)
                    .with_inner_size(logical((resize.size + frame) * zoom))
                    .with_min_inner_size(logical((resize.least + frame) * zoom))
            }
            None => attributes,
        };
        let attributes = platform::attributes(attributes, form, &parent);
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                tracing::error!(target: "gpu", "dialog not shown: {e}");
                return false;
            }
        };
        if let Err(e) = apertrust_display::keep_out_of_tabs(&*window) {
            tracing::warn!(target: "gpu", "dialog may open as a tab: {e}");
        }
        platform::made(&window, form, &parent);
        let mut state = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(render.device.limits().max_texture_dimension_2d as usize),
        );
        // Before the window first shows, as accesskit_winit asks.
        let proxy = self
            .proxy
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        // A proxy of the waker's own, so no lock another holds keeps a line waiting.
        let mut dialog = dialog;
        dialog.wake_with(Waker::from(Arc::new(Wakes {
            proxy: Mutex::new(proxy.clone()),
            viewport: slot.viewport(),
        })));
        state.init_accesskit(event_loop, &window, proxy);
        let configuration = egui_wgpu::WgpuConfiguration {
            wgpu_setup: WgpuSetup::Existing(WgpuSetupExisting {
                instance: render.instance.clone(),
                adapter: render.adapter.clone(),
                device: render.device.clone(),
                queue: render.queue.clone(),
            }),
            ..Default::default()
        };
        let options = egui_wgpu::RendererOptions::default();
        let painter = ready(egui_wgpu::winit::Painter::new(
            ctx.clone(),
            configuration,
            shadowed,
            options,
        ));
        let Some(mut painter) = painter else {
            tracing::error!(target: "gpu", "dialog not shown: its painter waited");
            return false;
        };
        // The surface, configured on the engine's device: this waits for what the engine
        // has submitted to finish.
        match ready(painter.set_window(ViewportId::ROOT, Some(window.clone()))) {
            Some(Ok(())) => {}
            Some(Err(e)) => {
                let e = apertrust_base::log::one_line(&e.to_string());
                tracing::error!(target: "gpu", "dialog not shown: {e}");
                return false;
            }
            None => {
                tracing::error!(target: "gpu", "dialog not shown: its surface waited");
                return false;
            }
        }
        let opener = from.memory(|m| m.focused());
        let mut open = Open {
            slot,
            dialog,
            form,
            phase: Phase::Shown,
            returned: Rc::new(Cell::new(false)),
            painter,
            state,
            ctx,
            window,
            parent: Arc::downgrade(&parent),
            info: egui::ViewportInfo::default(),
            main: from,
            opener,
            focused: false,
            title,
            size: egui::Vec2::ZERO,
            fitted: None,
            painted: false,
            moved: false,
            repaint: None,
            theme: None,
            resizable: resize.is_some(),
        };
        // Drawn before it shows ([`first_frames`]): AppKit draws no hidden window, so these
        // frames are drawn here rather than on a redraw.
        let ctx = open.ctx.clone();
        let drawn = first_frames(&mut open, &ctx, |open| open.paint(event_loop), Open::fit);
        open.show(&parent, place, &self.proxy, focus);
        let ms = at.elapsed().as_secs_f64() * 1000.0;
        let (name, form) = (open.dialog.id(), open.form.name());
        tracing::debug!(target: "perf", "dialog {name}: {form}, first frame in {ms:.1} ms");
        self.open[slot.index()] = Some(open);
        for output in drawn.outputs {
            self.output(slot, output);
        }
        if drawn.close {
            self.advance(slot, true);
        }
        true
    }

    /// Keeps what the dialog's content asked of the app, and wakes the main window to
    /// take it.
    fn output(&mut self, slot: Slot, output: Output) {
        self.outputs.push(output);
        if let Some(open) = &self.open[slot.index()] {
            open.main.request_repaint();
        }
    }

    /// Moves the window open in `slot` on ([`step`]), as a close is asked (`close`) and once
    /// AppKit's call for its sheet has returned: a window goes at once; a sheet slides away
    /// from the run loop once it has slid in, its window kept until it has gone.
    fn advance(&mut self, slot: Slot, close: bool) {
        let Some(open) = self.open[slot.index()].as_mut() else {
            return;
        };
        let returned = open.returned.replace(false);
        match step(open.phase, open.form, close, returned) {
            Step::Stay(phase) => open.phase = phase,
            Step::EndSheet => {
                let ending = self.main.upgrade().map(|parent| {
                    let done = open.returned_then_wake(&self.proxy);
                    apertrust_display::end_sheet(&*parent, &*open.window, done)
                });
                match ending {
                    Some(Ok(true)) => open.phase = Phase::Ending,
                    Some(Err(e)) => {
                        tracing::warn!(target: "gpu", "dialog sheet not ended: {e}");
                        self.gone(slot);
                    }
                    Some(Ok(false)) | None => self.gone(slot),
                }
            }
            Step::Gone => self.gone(slot),
        }
    }

    /// The window open in `slot` goes, with its window, the place of a modeless one kept
    /// for the next time where its dialog keeps it ([`Dialog::placed`]), and the main window
    /// is asked for a frame, for the app to give the focus back where it should go back
    /// ([`Closed`]).
    fn gone(&mut self, slot: Slot) {
        let Some(mut open) = self.open[slot.index()].take() else {
            return;
        };
        // What winit has queued for the window and no frame has drawn yet, as a close
        // arrives before the redraw of the keys typed last.
        let queued = open.input();
        let Open {
            mut dialog,
            form,
            painter,
            state,
            window,
            parent: owner,
            main,
            opener,
            ctx,
            resizable,
            ..
        } = open;
        // The one place a window goes, however it was closed, but for the loop's end
        // ([`Host::exiting`]): what a field typed in holds is kept first ([`settle`]).
        self.outputs.extend(settle(&ctx, dialog.as_mut(), queued));
        dialog.closing();
        if form == Form::Modeless
            && let Ok(at) = window.outer_position()
        {
            let place = Position {
                pixels: [at.x as f32, at.y as f32],
                scale_factor: window.scale_factor() as f32,
            };
            self.outputs.extend(dialog.placed(place));
        }
        // A window the person resized: its size in points, the host's frame left out.
        if resizable {
            let logical = window.inner_size().to_logical::<f32>(window.scale_factor());
            let points = egui::vec2(logical.width, logical.height) / ctx.zoom_factor();
            self.outputs.extend(dialog.sized(points - chrome(&ctx)));
        }
        drop(painter);
        drop(state);
        // Enabled before the window goes, so Windows gives the activation back to it, not
        // to another app's window.
        if let Some(owner) = owner.upgrade() {
            platform::owner_enabled(&owner, form, true);
        }
        drop(window);
        let opener = given_back(form, opener, main.memory(|m| m.focused()));
        // A modal window's parent takes the focus back where the system may not give it:
        // for an alert, that is the dialog it rose from, else the main window.
        let parent = match slot {
            Slot::Alert => self.alert_parent().or_else(|| self.main.upgrade()),
            _ => self.main.upgrade(),
        };
        if form == Form::Modal
            && !platform::disables_owner(form, OperatingSystem::from_target_os())
            && let Some(window) = parent
        {
            window.focus_window();
        }
        let (name, form) = (dialog.id(), form.name());
        tracing::debug!(target: "gpu", "dialog {name}: {form} closed");
        if slot != Slot::Alert {
            self.closed = Some(Closed { opener });
        }
        main.request_repaint();
    }
}

impl Open {
    /// Draws one frame of the dialog and returns what its content asked for, keeping its
    /// size; the window's title follows its language.
    fn paint(&mut self, event_loop: &ActiveEventLoop) -> Drawn {
        // wgpu leaves the surface untagged, and macOS then shows it without colour
        // management; tagged again each frame, as it clears the tag as it configures.
        if let Err(e) = apertrust_display::tag_window(&*self.window, ColorSpace::Srgb) {
            tracing::warn!(target: "gpu", "dialog colour space untagged: {e}");
        }
        let mut input = self.input();
        // Where the host draws the frame, a window the person resizes resizes from the
        // bands inside its edges, as the main window does there.
        let banded = self.resizable && platform::draws_frame(self.ctx.os());
        let band = resize_band(&self.ctx);
        if banded && let Some(way) = crate::window::resize_press(&self.ctx, &mut input, band) {
            match self.window.drag_resize_window(resize_direction(way)) {
                Ok(()) => self.moved = true,
                Err(e) => tracing::warn!(target: "gpu", "dialog not resized: {e}"),
            }
        }
        let mut drawn = None;
        let dialog = self.dialog.as_mut();
        let output = self.ctx.run_ui(input, |ui| {
            drawn = Some(gathered(drawn.take(), draw(ui, dialog)));
            if banded {
                crate::window::resize_hover(ui.ctx(), band);
            }
            // The system's pointer read by the main window alone; no dialog asks for art,
            // so the Mac's route has nothing to set here.
            let _ = crate::pointers::finish(ui.ctx(), None);
        });
        crate::popups::show(&self.ctx, &*self.window);
        self.info.events.clear();
        self.state.handle_platform_output_with_event_loop(
            &self.window,
            event_loop,
            output.platform_output,
        );
        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let t = theme(&self.ctx);
        let background = if shadow(&self.ctx) {
            egui::Color32::TRANSPARENT
        } else {
            self.dialog.look(&t).background
        };
        let clear = crate::display_colour::clear(&self.ctx, background.to_normalized_gamma_f32());
        let mut textures = output.textures_delta;
        self.painter.paint_and_update_textures(
            ViewportId::ROOT,
            output.pixels_per_point,
            clear,
            &primitives,
            &mut textures,
            Vec::new(),
            &self.window,
        );
        let title = self.dialog.title(&self.ctx);
        if title != self.title {
            self.window.set_title(&title);
            self.title = title;
        }
        let drawn = drawn.unwrap_or(Drawn {
            outputs: Vec::new(),
            close: false,
            size: self.size,
            unread: None,
            gesture: None,
        });
        self.size = drawn.size;
        self.gesture(drawn.gesture, output.pixels_per_point);
        drawn
    }

    /// The input winit has queued for the window since its last frame, for its next: taken,
    /// with the window's facts, and a release a move through the system kept from it.
    fn input(&mut self) -> egui::RawInput {
        let first = !std::mem::replace(&mut self.painted, true);
        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &self.window, first);
        let mut input = self.state.take_egui_input(&self.window);
        if std::mem::take(&mut self.moved) {
            crate::window::release_after_drag(&self.ctx, &mut input);
        }
        input.viewports = std::iter::once((ViewportId::ROOT, self.info.clone())).collect();
        input
    }

    /// Does what a press on the frame the host draws asked of the window: a move through
    /// the system, or its window menu at the press, `pixels_per_point` turning points into
    /// the window's pixels.
    fn gesture(&mut self, gesture: Option<Gesture>, pixels_per_point: f32) {
        match gesture {
            Some(Gesture::Move) => match self.window.drag_window() {
                Ok(()) => self.moved = true,
                Err(e) => tracing::warn!(target: "gpu", "dialog not moved: {e}"),
            },
            Some(Gesture::Menu(at)) => {
                let at = at * pixels_per_point;
                platform::window_menu(
                    &self.window,
                    PhysicalPosition::new(f64::from(at.x), f64::from(at.y)),
                );
            }
            None => {}
        }
    }

    /// Whether a window of `size` has the size the host last gave it, to the pixel, or was
    /// given none yet.
    fn fits(&self, size: PhysicalSize<u32>) -> bool {
        let Some(fitted) = self.fitted else {
            return true;
        };
        let logical = fitted * self.ctx.zoom_factor();
        let wanted: PhysicalSize<u32> =
            LogicalSize::new(f64::from(logical.x), f64::from(logical.y))
                .to_physical(self.window.scale_factor());
        wanted.width.abs_diff(size.width) <= 1 && wanted.height.abs_diff(size.height) <= 1
    }

    /// Gives the window its content's size at the interface's scale, in whole points, as
    /// its last frame measured it, its top edge staying where it is; a window the person
    /// resizes keeps its own. Returns whether it changed, for the frame to be drawn
    /// again.
    fn fit(&mut self) -> bool {
        let size = self.size.ceil();
        if self.resizable || self.fitted == Some(size) || size.min_elem() <= 0.0 {
            return false;
        }
        let shown_before = self.fitted.is_some();
        self.fitted = Some(size);
        let logical = size * self.ctx.zoom_factor();
        let logical = LogicalSize::new(f64::from(logical.x), f64::from(logical.y));
        // AppKit resizes it at once, though winit says nothing until its resize event: the
        // surface follows now, so a hidden window is drawn again at its size before it
        // shows. Where the platform resizes it later, its resize event brings the surface.
        let before = self.window.inner_size();
        // A window already shown keeps its top edge where it is as its height follows its
        // content: where the platform moves it with the resize, it is put back. Not a
        // sheet, which hangs from its parent's title bar, nor where the platform tells no
        // position, as Wayland.
        let top = (self.form != Form::Sheet && shown_before)
            .then(|| self.window.outer_position().ok())
            .flatten();
        // A window the person cannot resize is held at its size by its minimum and its
        // maximum, which Wayland's winit sets to the first guess as the window is made: they
        // move with it, or the compositor keeps the guess.
        self.window.set_min_inner_size(None::<LogicalSize<f64>>);
        self.window.set_max_inner_size(None::<LogicalSize<f64>>);
        let _ = self.window.request_inner_size(logical);
        self.window.set_min_inner_size(Some(logical));
        self.window.set_max_inner_size(Some(logical));
        if let Some(top) = top
            && self.window.outer_position().is_ok_and(|now| now != top)
        {
            self.window.set_outer_position(top);
        }
        let now = self.window.inner_size();
        if now != before
            && let (Some(width), Some(height)) =
                (NonZeroU32::new(now.width), NonZeroU32::new(now.height))
        {
            self.painter
                .on_window_resized(ViewportId::ROOT, width, height);
        }
        true
    }

    /// Shows the window, its first frame drawn: as a sheet on `main`, presented from the
    /// run loop; or, modeless, at `place`, where it was last left, if that is on a screen
    /// still; else centred on `main`, as a modal window always is and a sheet becomes where
    /// it cannot be presented ([`platform::unsheeted`]).
    fn show(
        &mut self,
        main: &Window,
        place: Option<Position>,
        proxy: &Arc<Mutex<EventLoopProxy<eframe::UserEvent>>>,
        focus: bool,
    ) {
        if self.form == Form::Sheet {
            let begun = self.returned_then_wake(proxy);
            match apertrust_display::begin_sheet(main, &*self.window, begun) {
                Ok(true) => {
                    self.phase = Phase::Beginning { close: false };
                    return;
                }
                Ok(false) => {
                    tracing::warn!(target: "gpu", "dialog sheet: no sheets here, a modal window");
                }
                Err(e) => {
                    tracing::warn!(target: "gpu", "dialog sheet: a modal window instead: {e}");
                }
            }
            // Still modal, as the app is told: the main window takes no input meanwhile.
            self.form = platform::unsheeted(self.form);
        }
        let size = self
            .window
            .inner_size()
            .to_logical::<f32>(self.window.scale_factor());
        let monitors = crate::window::monitors(&self.window);
        let points = crate::platform::PLACED_IN_POINTS;
        let place = place.filter(|_| self.form == Form::Modeless);
        let kept = place.and_then(|at| {
            crate::window::on_screen(&at, [size.width, size.height], &monitors, points)
        });
        if let Some(spot) = kept {
            crate::window::move_to(&self.window, spot);
        } else if let Ok(at) = main.outer_position() {
            let (main_size, size) = (main.outer_size(), self.window.outer_size());
            let x = f64::from(at.x) + (f64::from(main_size.width) - f64::from(size.width)) / 2.0;
            let y = f64::from(at.y) + (f64::from(main_size.height) - f64::from(size.height)) / 2.0;
            self.window
                .set_outer_position(PhysicalPosition::new(x.round(), y.round()));
        }
        // Its owner disabled once it is drawn and about to show, so a window that fails to
        // be made never leaves the owner disabled; `Inner::gone` enables it again.
        platform::owner_enabled(main, self.form, false);
        // A window the person did not ask for is put in front without being made the key
        // window, which winit's `set_visible` does on macOS; elsewhere it shows as usual.
        let quietly = !focus
            && matches!(
                apertrust_display::show_without_focus(&*self.window),
                Ok(true)
            );
        if !quietly {
            self.window.set_visible(true);
        }
        if focus {
            self.window.focus_window();
        }
    }

    /// What AppKit's call for the sheet runs once it has returned: marks it returned, and
    /// wakes the loop, which may be waiting, so that the host's next callback moves on.
    fn returned_then_wake(
        &self,
        proxy: &Arc<Mutex<EventLoopProxy<eframe::UserEvent>>>,
    ) -> impl FnOnce() + 'static {
        let returned = Rc::clone(&self.returned);
        let proxy = Arc::clone(proxy);
        let viewport = self.slot.viewport();
        move || {
            returned.set(true);
            wake(&proxy, viewport);
        }
    }

    /// Follows the main window's interface scale, which the dialog's points are scaled by:
    /// its context's zoom, and its window's size from the next frame.
    fn follow_scale(&mut self) {
        let zoom = self.main.zoom_factor();
        if zoom == self.ctx.zoom_factor() {
            return;
        }
        self.ctx.options_mut(|o| o.zoom_factor = zoom);
        self.fitted = None;
        self.window.request_redraw();
    }
}

/// What the window an alert rose from does with an event while the alert asks
/// ([`under_alert`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UnderAlert {
    /// It handles it as usual.
    handled: bool,
    /// It brings the alert forward.
    raises: bool,
}

/// What the window an alert rose from does with `event` while the alert asks: it is drawn,
/// sized, scaled and themed, and keeps its focus, the modifiers held and the pointer's
/// leaving as usual, but takes no pointer or keyboard input, nor files dropped on it. A
/// press on it, its taking the focus or a close asked of it, which it ignores, brings the
/// alert forward.
fn under_alert(event: &WindowEvent) -> UnderAlert {
    use egui_winit::winit::event::{ElementState, TouchPhase};
    let handled = matches!(
        event,
        WindowEvent::RedrawRequested
            | WindowEvent::Resized(_)
            | WindowEvent::Moved(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::ThemeChanged(_)
            | WindowEvent::Occluded(_)
            | WindowEvent::Destroyed
            | WindowEvent::Focused(_)
            | WindowEvent::ModifiersChanged(_)
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::ActivationTokenDone { .. }
    );
    let raises = match event {
        WindowEvent::Focused(true) | WindowEvent::CloseRequested => true,
        WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
        WindowEvent::Touch(touch) => touch.phase == TouchPhase::Started,
        _ => false,
    };
    UnderAlert { handled, raises }
}

/// Asks for `request` as an alert the host draws ([`platform::draws_alerts`]), made by the
/// next callback in the alert's slot, `asked`, its answer kept in `answer` and `main` asked
/// for a frame as it goes. One at a time: while one is asked or `open`, nothing is asked.
fn ask_drawn(
    asked: &mut Option<Asked>,
    open: bool,
    request: &alert::Request,
    answer: &Rc<Cell<Option<Answer>>>,
    main: &egui::Context,
) -> Ask {
    if open || asked.is_some() {
        return Ask::Busy;
    }
    *asked = Some(Asked {
        dialog: Box::new(alert_dialog::AlertDialog::new(
            request,
            Rc::clone(answer),
            main,
        )),
        focus: true,
        place: None,
        main: main.clone(),
        at: Instant::now(),
    });
    Ask::Shown
}

impl Open {
    /// Follows the main window's theme, mode and language, for the windows that stay open
    /// while Settings or View › Touch Mode changes them (the jobs and the log window); a
    /// dialog's own context is changed by the dialog itself, which the main window then
    /// follows, so it is left alone. Whether Apertrust's own pointers are allowed follows
    /// for every window.
    fn follow_look(&mut self) {
        crate::pointers::follow_art(&self.ctx, &self.main);
        if self.slot == Slot::Dialog {
            return;
        }
        // The theme chosen, never the one shown, which holds the main window's mode's sizes
        // and would stay this window's whatever its own mode.
        let theme = apertrust_ui::chosen_theme(&self.main);
        if !self
            .theme
            .as_ref()
            .is_some_and(|seen| Arc::ptr_eq(seen, &theme))
        {
            if *theme != *apertrust_ui::chosen_theme(&self.ctx) {
                apertrust_ui::set_theme(&self.ctx, (*theme).clone());
                self.window.request_redraw();
            }
            self.theme = Some(theme);
        }
        let mode = apertrust_ui::mode(&self.main);
        if mode != apertrust_ui::mode(&self.ctx) {
            apertrust_ui::set_mode(&self.ctx, mode);
            self.window.request_redraw();
        }
        let locale = apertrust_ui::translator(&self.main).locale();
        if locale != apertrust_ui::translator(&self.ctx).locale() {
            apertrust_ui::set_locale(&self.ctx, locale);
            self.window.request_redraw();
        }
    }
}

/// The control of the main window the focus goes back to as a dialog shown as `form` goes,
/// where `opener` had the focus as the dialog was asked for and `now` has it: after a
/// modal dialog, the opener; after a modeless window, beside which the main window takes
/// input, the opener only where the focus has not moved since, so a control the user chose
/// keeps it.
fn given_back(form: Form, opener: Option<egui::Id>, now: Option<egui::Id>) -> Option<egui::Id> {
    if form.modal() {
        opener
    } else {
        opener.filter(|_| now == opener)
    }
}

/// `dialog` as the dialog type `T` it is, if it is: the jobs window in its own slot, for
/// its rows and a row's menu.
fn dialog_mut<T: Dialog>(dialog: &mut Box<dyn Dialog>) -> Option<&mut T> {
    (dialog.as_mut() as &mut dyn Any).downcast_mut()
}

/// The waker a dialog is handed ([`Dialog::wake_with`]): it asks for its window's frame
/// from any thread, as its context's repaint does, through a proxy of its own.
struct Wakes {
    proxy: Mutex<EventLoopProxy<eframe::UserEvent>>,
    viewport: ViewportId,
}

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        wake(&self.proxy, self.viewport);
    }

    fn wake_by_ref(self: &Arc<Self>) {
        wake(&self.proxy, self.viewport);
    }
}

/// Wakes the event loop for the host's next callback, as a window's repaint does.
fn wake(proxy: &Mutex<EventLoopProxy<eframe::UserEvent>>, viewport: ViewportId) {
    let repaint = eframe::UserEvent::RequestRepaint {
        viewport_id: viewport,
        when: Instant::now(),
        cumulative_pass_nr: 0,
    };
    let proxy = proxy
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = proxy.send_event(repaint);
}

/// The most frames a dialog's window draws before it shows ([`first_frames`]).
const FIRST_FRAMES: usize = 4;

/// Draws a dialog's window's frames before it shows, `ctx` its context: `paint` draws one
/// at the window's size, `fit` gives the window the size it measured, saying whether that
/// changed ([`Open::paint`], [`Open::fit`]). Drawn at its content's size, so it never shows
/// empty or stretched, and with egui's animations finished at once, so it shows as it
/// settles rather than settling after: a scroll bar its content needs, which egui slides
/// in over the window's first frames, narrowing what it holds, is there in full. Drawn again
/// while the window takes a new size, up to [`FIRST_FRAMES`]; returns the last frame's
/// [`Drawn`].
fn first_frames<W>(
    window: &mut W,
    ctx: &egui::Context,
    paint: impl Fn(&mut W) -> Drawn,
    fit: impl Fn(&mut W) -> bool,
) -> Drawn {
    let animation = ctx.global_style().animation_time;
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let mut drawn = paint(window);
    for _ in 1..FIRST_FRAMES {
        if !fit(window) {
            break;
        }
        drawn = paint(window);
    }
    ctx.all_styles_mut(|style| style.animation_time = animation);
    drawn
}

/// A dialog's egui context, as the main window's, `from`: its fonts, theme, mode, language
/// and interface scale, the registry's keys left alone as the main window leaves them, its
/// popups the Mac's menus over its own window, and its repaints asked under `viewport`
/// through `proxy`.
fn context(
    from: &egui::Context,
    proxy: &Arc<Mutex<EventLoopProxy<eframe::UserEvent>>>,
    viewport: ViewportId,
) -> egui::Context {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, (*apertrust_ui::chosen_theme(from)).clone());
    apertrust_ui::set_mode(&ctx, apertrust_ui::mode(from));
    apertrust_ui::components::set_marker(&ctx, apertrust_ui::components::marker(from));
    apertrust_ui::set_locale(&ctx, apertrust_ui::translator(from).locale());
    crate::pointers::inherit(&ctx, from);
    ctx.options_mut(|o| {
        o.zoom_factor = from.zoom_factor();
        o.zoom_with_keyboard = false;
        o.quit_shortcuts.clear();
    });
    crate::popups::install(&ctx);
    let proxy = Arc::clone(proxy);
    ctx.set_request_repaint_callback(move |info| {
        let repaint = eframe::UserEvent::RequestRepaint {
            viewport_id: viewport,
            when: Instant::now() + info.delay,
            cumulative_pass_nr: info.current_cumulative_pass_nr,
        };
        let proxy = proxy
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = proxy.send_event(repaint);
    });
    ctx
}

/// What `future` gives, if it is ready at once, as egui-wgpu's painter is on a device it
/// is handed: it waits for nothing, so the UI thread never blocks on it.
fn ready<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut future = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(value) => Some(value),
        std::task::Poll::Pending => None,
    }
}

/// Every text a frame painted, from `output`, with where it was painted: what screen readers
/// never meet, as the frame's title.
#[cfg(test)]
pub(crate) fn painted(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                let at = text.galley.rect.translate(text.pos.to_vec2());
                out.push((text.galley.text().to_owned(), at));
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        texts(&clipped.shape, &mut out);
    }
    out
}

#[cfg(test)]
mod tests;
