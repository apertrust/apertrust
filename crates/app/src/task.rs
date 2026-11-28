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
//! The content is drawn with the settings as the window opened ([`Given`]), which nothing
//! changes while a modal window is up, and with no mirror: a task's tool reads nothing of
//! the open photo. The footer's buttons come in the platform's order, and on KDE by role,
//! Close last, the desktop read once at start ([`order`]).

use std::path::{Path, PathBuf};

use apertrust_engine::session::{Command, LibraryEvent};
use apertrust_ui::components::{ButtonOrder, PanelEdgeAction};
use eframe::egui;
use eframe::egui::os::OperatingSystem;

use crate::SendCommand;
use crate::dialog_host::{Asks, Dialog, Form, Keys, Look, Output, Resize};
use crate::settings::Settings;

/// What the app hands the dialog open (`Dialog::hand`).
#[derive(Clone, Debug, PartialEq)]
pub enum Handed {
    /// One of the library's events for the task's commands (`Reaction::Import` today).
    Library(LibraryEvent),
    /// The folder the system's folder chooser answered with, which the task asked for
    /// ([`Asked::ChooseFolder`]).
    Folder(PathBuf),
}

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
    /// The size its window was left at, in points without the host's frame, to open at
    /// next (`<task>.window_size`).
    Sized(egui::Vec2),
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
    /// The job it started this frame, by its command's number, as Import's primary button
    /// sends `Import`: quitting waits for it, and its destination opens as it ends.
    pub started: Option<u64>,
}

/// What a task's window gives its content each frame: the settings as the window opened,
/// which its tool's page is drawn with.
pub struct Given<'a> {
    pub settings: &'a Settings,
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
        };
        let send = &self.send;
        let shown = (self.content).show(ui, self.place, &given, &mut |command| send(command));
        let id = self.content.id();
        let mut asked = Vec::new();
        if !shown.settings.is_empty() {
            asked.push(Asked::Settings(shown.settings));
        }
        if !shown.groups.is_empty() {
            asked.push(Asked::Groups(shown.groups));
        }
        if let Some(action) = shown.column {
            self.place.column = resized(action);
            asked.push(Asked::Column(self.place.column));
        }
        if let Some(number) = shown.started {
            asked.push(Asked::Started(number));
        }
        if shown.choose_folder {
            asked.push(Asked::ChooseFolder(shown.folder_start));
        }
        Asks {
            outputs: asked.into_iter().map(|a| Output::Task(id, a)).collect(),
            close: shown.closed,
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

    fn hand(&mut self, handed: Handed) {
        match handed {
            Handed::Library(event) => self.content.receive(&event),
            Handed::Folder(folder) => self.content.folder_chosen(&folder),
        }
    }

    fn closing(&mut self) {
        self.open.set(false);
        for command in self.content.closing() {
            (self.send)(command);
        }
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
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use apertrust_engine::session::LibraryCommand;
    use apertrust_ui::Theme;
    use egui_kittest::Harness;

    use super::*;
    use crate::dialog_host::{self, Drawn};

    /// What a probe was handed, and what it sent.
    #[derive(Default)]
    struct Seen {
        received: Vec<LibraryEvent>,
        chosen: Vec<PathBuf>,
        sent: Vec<Command>,
    }

    /// A task's content that answers its first frame with `first`, sending `Close` as it
    /// draws it, and `CancelListing` as it closes; what it is handed goes to `seen`.
    struct Probe {
        first: Option<Shown>,
        seen: Rc<RefCell<Seen>>,
    }

    impl Content for Probe {
        fn id(&self) -> &'static str {
            "import"
        }
        fn title(&self, _: &egui::Context) -> String {
            "Import · EOS_DIGITAL".to_owned()
        }
        fn least(&self) -> egui::Vec2 {
            egui::vec2(500.0, 560.0)
        }
        fn show(
            &mut self,
            ui: &mut egui::Ui,
            _: Place,
            _: &Given<'_>,
            send: &mut SendCommand<'_>,
        ) -> Shown {
            ui.label("Import");
            match self.first.take() {
                Some(first) => {
                    send(Command::Close);
                    first
                }
                None => Shown::default(),
            }
        }
        fn receive(&mut self, event: &LibraryEvent) {
            self.seen.borrow_mut().received.push(event.clone());
        }
        fn closing(&mut self) -> Vec<Command> {
            vec![Command::Library(LibraryCommand::CancelListing {
                listing: 1,
            })]
        }
        fn folder_chosen(&mut self, folder: &Path) {
            self.seen.borrow_mut().chosen.push(folder.to_owned());
        }
    }

    /// A task window for a probe answering `first`, its sender recording in the probe's
    /// `Seen`, numbering from 1.
    fn window(first: Shown) -> (TaskWindow, Rc<RefCell<Seen>>) {
        let seen = Rc::new(RefCell::new(Seen::default()));
        let recorded = Rc::clone(&seen);
        let send: Sender = Box::new(move |command| {
            let sent = &mut recorded.borrow_mut().sent;
            sent.push(command);
            sent.len() as u64
        });
        let place = Place {
            column: 440.0,
            at_start: false,
            order: ButtonOrder::platform(),
        };
        let probe = Probe {
            first: Some(first),
            seen: Rc::clone(&seen),
        };
        let size = egui::vec2(1224.0, 765.0);
        let window = TaskWindow::new(Box::new(probe), send, Settings::default(), place, size);
        (window, seen)
    }

    /// `window` drawn on `os` as the host draws it each frame, with what each frame asked.
    fn drawn(
        os: OperatingSystem,
        window: TaskWindow,
    ) -> Harness<'static, (TaskWindow, Vec<Drawn>)> {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1024.0, 720.0))
            .with_os(os)
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                |ui, (window, drawn): &mut (TaskWindow, Vec<Drawn>)| {
                    drawn.push(dialog_host::draw(ui, window));
                },
                (window, Vec::new()),
            );
        harness.run();
        harness
    }

    /// Decision 113: what its content asks comes back as `Output::Task` with its id, in the
    /// window's order, the column's width as kept; its close closes the window; what it
    /// sends goes through its sender as it draws.
    #[test]
    fn a_task_window_asks_what_its_content_asks_and_closes_as_it_closes() {
        let first = Shown {
            closed: true,
            column: Some(PanelEdgeAction::Resize(450.0)),
            settings: vec![("import.job_code", "Wedding".to_owned())],
            groups: vec![("naming", false)],
            choose_folder: true,
            folder_start: Some(PathBuf::from("/Users/anna/Pictures")),
            started: Some(3),
        };
        let (window, seen) = window(first);
        for os in [OperatingSystem::Mac, OperatingSystem::Nix] {
            let (window, seen) = self::window(Shown {
                closed: true,
                ..Shown::default()
            });
            let harness = drawn(os, window);
            assert!(harness.state().1.iter().any(|d| d.close), "{os:?}");
            assert_eq!(seen.borrow().sent, [Command::Close], "{os:?}");
        }
        let harness = drawn(OperatingSystem::Mac, window);
        let outputs: Vec<Output> = (harness.state().1.iter())
            .flat_map(|d| d.outputs.clone())
            .collect();
        let asked = [
            Asked::Settings(vec![("import.job_code", "Wedding".to_owned())]),
            Asked::Groups(vec![("naming", false)]),
            Asked::Column(450.0),
            Asked::Started(3),
            Asked::ChooseFolder(Some(PathBuf::from("/Users/anna/Pictures"))),
        ];
        let expected: Vec<Output> = asked
            .into_iter()
            .map(|a| Output::Task("import", a))
            .collect();
        assert_eq!(outputs, expected);
        assert!(harness.state().1.iter().any(|d| d.close));
        assert_eq!(seen.borrow().sent, [Command::Close], "sent once, as drawn");
        assert_eq!(harness.state().0.place.column, 450.0, "drawn at it next");
    }

    /// Decision 113: the app's events and the folder chosen reach its content; as it goes
    /// it sends what its content sends as it closes, through its sender, once called.
    #[test]
    fn a_task_window_hands_its_content_what_the_app_hands_and_sends_its_closing() {
        let (mut window, seen) = window(Shown::default());
        let closed = LibraryEvent::Closed { open: 4 };
        window.hand(Handed::Library(closed.clone()));
        let folder = PathBuf::from("/Volumes/CARD/DCIM");
        window.hand(Handed::Folder(folder.clone()));
        assert_eq!(seen.borrow().received, [closed]);
        assert_eq!(seen.borrow().chosen, [folder]);
        assert!(seen.borrow().sent.is_empty());
        // Its open flag, which the app keeps beside what it asked for, goes false as it
        // closes; a window opened later has a flag of its own.
        let open = window.open();
        assert!(open.get());
        window.closing();
        let cancel = Command::Library(LibraryCommand::CancelListing { listing: 1 });
        assert_eq!(seen.borrow().sent, [cancel]);
        assert!(!open.get());
        let (later, _) = self::window(Shown::default());
        assert!(later.open().get() && !open.get());
    }

    /// Decision 113: a modal window everywhere, its title the content's heading, on `panel`
    /// with no margin, Cmd+W the host's and Esc and Cmd+. the sheet's, resized from the
    /// content's least, opening at its size, and keeping the size it was left at.
    #[test]
    fn a_task_window_is_a_resizable_modal_window_titled_by_its_heading() {
        let (window, _) = window(Shown::default());
        for os in [
            OperatingSystem::Mac,
            OperatingSystem::Windows,
            OperatingSystem::Nix,
        ] {
            assert_eq!(window.form(os), Form::Modal, "{os:?}");
            let keys = Keys {
                close_window: true,
                ..Keys::default()
            };
            assert_eq!(window.keys(os), keys, "{os:?}");
        }
        assert_eq!(window.id(), "import");
        let ctx = egui::Context::default();
        assert_eq!(window.title(&ctx), "Import · EOS_DIGITAL");
        let theme = Theme::default();
        let look = window.look(&theme);
        assert_eq!((look.background, look.margin), (theme.colors.panel, 0.0));
        let resize = Resize {
            least: egui::vec2(500.0, 560.0),
            size: egui::vec2(1224.0, 765.0),
        };
        assert_eq!(window.resize(), Some(resize));
        let left = egui::vec2(1100.0, 700.0);
        assert_eq!(
            window.sized(left),
            Some(Output::Task("import", Asked::Sized(left)))
        );
    }

    #[test]
    fn kde_puts_the_primary_button_first_and_every_other_desktop_the_platform_s_way() {
        for desktop in ["KDE", "KDE:plasma"] {
            assert_eq!(order(Some(desktop)), ButtonOrder::CancelLast, "{desktop}");
        }
        for desktop in ["GNOME", "ubuntu:GNOME", "X-Cinnamon", "XFCE", "kde", ""] {
            assert_eq!(order(Some(desktop)), ButtonOrder::platform(), "{desktop}");
        }
        assert_eq!(order(None), ButtonOrder::platform());
    }

    /// Decision 113's sizes at opening, Import's least, 500 by 560, in each.
    #[test]
    fn a_task_window_opens_at_its_share_held_to_the_work_area_and_never_below_its_least() {
        let v = egui::vec2;
        let least = v(500.0, 560.0);
        let frame = crate::dialog_host::FRAME;
        // (main window, work area, kept, strip, opens at)
        let cases = [
            // 85% of a 1440 × 900 main window, the work area roomy: on the Mac, and with the
            // host's strip, which the cap alone takes in.
            (
                v(1440.0, 900.0),
                Some(v(1440.0, 875.0)),
                None,
                0.0,
                v(1224.0, 765.0),
            ),
            (
                v(1440.0, 900.0),
                Some(v(2560.0, 1415.0)),
                None,
                frame,
                v(1224.0, 765.0),
            ),
            // A small main window opens at 1024 by 720 where the screen has the room.
            (
                v(800.0, 600.0),
                Some(v(1920.0, 1055.0)),
                None,
                0.0,
                v(1024.0, 720.0),
            ),
            // A 1280 × 720 work area: the cap, 1152 by 648, wins over the 720, less the
            // strip.
            (
                v(1200.0, 700.0),
                Some(v(1280.0, 720.0)),
                None,
                0.0,
                v(1024.0, 648.0),
            ),
            (
                v(1200.0, 700.0),
                Some(v(1280.0, 720.0)),
                None,
                frame,
                v(1024.0, 616.0),
            ),
            // docs/gui.md's: a 1280 × 720 main window held to 90% of a 1280 × 672 one.
            (
                v(1280.0, 720.0),
                Some(v(1280.0, 672.0)),
                None,
                0.0,
                v(1088.0, 604.8),
            ),
            // A work area smaller than the least: the least wins.
            (v(1024.0, 600.0), Some(v(520.0, 580.0)), None, 0.0, least),
            (v(1024.0, 600.0), Some(v(400.0, 400.0)), None, frame, least),
            // The size it was left at opens again, with no 1024 by 720 floor, held as at
            // first.
            (
                v(1440.0, 900.0),
                Some(v(1440.0, 875.0)),
                Some(v(700.0, 600.0)),
                0.0,
                v(700.0, 600.0),
            ),
            (
                v(1440.0, 900.0),
                Some(v(1280.0, 720.0)),
                Some(v(1800.0, 1000.0)),
                frame,
                v(1152.0, 616.0),
            ),
            (
                v(1440.0, 900.0),
                Some(v(1440.0, 875.0)),
                Some(v(300.0, 200.0)),
                0.0,
                least,
            ),
            // No monitor known: no cap.
            (v(2000.0, 1200.0), None, None, frame, v(1700.0, 1020.0)),
        ];
        for (main, work_area, kept, strip, expected) in cases {
            let size = opening_size(main, work_area, kept, least, strip);
            let near = (size - expected).length() < 0.01;
            assert!(near, "{main:?} on {work_area:?}, kept {kept:?}: {size:?}");
        }
    }
}
