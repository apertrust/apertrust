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

use std::cell::RefCell;
use std::rc::Rc;

use apertrust_engine::session::LibraryCommand;
use apertrust_ui::Theme;
use apertrust_ui::testing::harness;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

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
fn drawn(os: OperatingSystem, window: TaskWindow) -> Harness<'static, (TaskWindow, Vec<Drawn>)> {
    let mut harness = harness()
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
        add_place: false,
        started: Some(3),
        help: Some(Topic::new("import")),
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
        Asked::Help(Topic::new("import")),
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

/// Decision 114: from the start window Import opens in its window whatever the
/// setting; else Touch mode opens it inside whatever the setting, and else the setting
/// says.
#[test]
fn where_import_opens_follows_the_setting_touch_mode_and_the_start_window() {
    use ImportWindow::{Inside, Separate};
    use apertrust_ui::Mode::{Standard, Touch};
    // (chosen, mode, start, opens)
    let cases = [
        (Separate, Standard, false, Presentation::Window),
        (Inside, Standard, false, Presentation::Inside),
        (Separate, Touch, false, Presentation::Inside),
        (Inside, Touch, false, Presentation::Inside),
        (Separate, Standard, true, Presentation::Window),
        (Inside, Standard, true, Presentation::Window),
        (Separate, Touch, true, Presentation::Window),
        (Inside, Touch, true, Presentation::Window),
    ];
    for (chosen, mode, start, expected) in cases {
        let opens = presentation(chosen, mode, start);
        assert_eq!(opens, expected, "{chosen:?}, {mode:?}, {start}");
    }
}

/// Decision 114's panels inside the main window, below a Toolbar of 62 points with its
/// labels on, 44 with them off: the margin, at most 24, gives way first on each axis.
#[test]
fn a_task_inside_is_inset_by_a_margin_that_gives_way_first() {
    let v = egui::vec2;
    let import = v(440.0 + 520.0, 560.0);
    // (main window, Toolbar, needed, the panel's size, its margin across and down)
    let cases = [
        (
            v(1440.0, 900.0),
            62.0,
            import,
            v(1392.0, 790.0),
            v(24.0, 24.0),
        ),
        (
            v(1280.0, 720.0),
            62.0,
            import,
            v(1232.0, 610.0),
            v(24.0, 24.0),
        ),
        (
            v(1024.0, 640.0),
            62.0,
            import,
            v(976.0, 560.0),
            v(24.0, 9.0),
        ),
        (v(960.0, 600.0), 62.0, import, v(960.0, 538.0), v(0.0, 0.0)),
        // The labels off.
        (
            v(1024.0, 640.0),
            44.0,
            import,
            v(976.0, 560.0),
            v(24.0, 18.0),
        ),
        (v(960.0, 600.0), 44.0, import, v(960.0, 556.0), v(0.0, 0.0)),
        // A column kept at 520: 1040 needed across.
        (
            v(1280.0, 720.0),
            62.0,
            v(1040.0, 560.0),
            v(1232.0, 610.0),
            v(24.0, 24.0),
        ),
        (
            v(1060.0, 720.0),
            62.0,
            v(1040.0, 560.0),
            v(1040.0, 610.0),
            v(10.0, 24.0),
        ),
        // A room smaller than the least: the room.
        (v(800.0, 500.0), 62.0, import, v(800.0, 438.0), v(0.0, 0.0)),
    ];
    for (window, toolbar, needed, size, margin) in cases {
        let below = egui::Rect::from_min_max(egui::pos2(0.0, toolbar), window.to_pos2());
        let panel = inset(below, needed);
        let expected = egui::Rect::from_min_size(below.min + margin, size);
        let near = (panel.min - expected.min).length() + (panel.max - expected.max).length();
        assert!(near < 0.01, "{window:?}, {toolbar}, {needed:?}: {panel:?}");
    }
}

/// A task inside the main window for a probe answering `first`, its sender recording in
/// the probe's `Seen`, numbering from 1, opened in `ctx`.
fn inside(first: Shown, ctx: &egui::Context) -> (Inside, Rc<RefCell<Seen>>) {
    let (window, seen) = window(first);
    let TaskWindow {
        content,
        send,
        settings,
        place,
        ..
    } = window;
    (Inside::new(content, send, settings, place, true, ctx), seen)
}

/// Decision 114: inside the main window the content is drawn on the panel inset below
/// the Toolbar, asks what it asks in a window, the column's width as kept, but never its
/// size, and closes as it closes; what it sends goes through its sender as it draws.
#[test]
fn a_task_inside_draws_on_its_inset_panel_and_asks_what_it_asks_in_a_window() {
    let first = Shown {
        closed: true,
        column: Some(PanelEdgeAction::Resize(450.0)),
        settings: vec![("import.job_code", "Wedding".to_owned())],
        groups: vec![("naming", false)],
        choose_folder: true,
        folder_start: None,
        add_place: false,
        started: Some(3),
        help: Some(Topic::new("import")),
    };
    let ctx = egui::Context::default();
    let (inside, seen) = inside(first, &ctx);
    let below = egui::Rect::from_min_max(egui::pos2(0.0, 62.0), egui::pos2(1024.0, 720.0));
    let mut harness = harness()
        .with_size(egui::vec2(1024.0, 720.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (inside, shown): &mut (Inside, Vec<(Vec<Asked>, bool)>)| {
                shown.push(inside.show(ui.ctx(), below));
            },
            (inside, Vec::new()),
        );
    harness.run();
    let label = harness.get_by_label("Import").rect();
    assert!(inset(below, egui::vec2(500.0, 560.0)).contains_rect(label));
    let (asked, closed) = harness.state().1[0].clone();
    let expected = [
        Asked::Settings(vec![("import.job_code", "Wedding".to_owned())]),
        Asked::Groups(vec![("naming", false)]),
        Asked::Column(450.0),
        Asked::Started(3),
        Asked::ChooseFolder(None),
        Asked::Help(Topic::new("import")),
    ];
    assert_eq!(asked, expected);
    assert!(closed);
    assert!(
        harness.state().1[1..]
            .iter()
            .all(|(a, c)| a.is_empty() && !c)
    );
    assert_eq!(seen.borrow().sent, [Command::Close], "sent once, as drawn");
    assert_eq!(harness.state().0.place.column, 450.0, "drawn at it next");
}

/// Decision 114: the app's events and the folder chosen reach its content; closed, it
/// sends what its content sends as it closes, once, clears its open flag and gives the
/// focus back to what had it as it opened.
#[test]
fn a_task_inside_hands_its_content_what_the_app_hands_and_closes_once() {
    let ctx = egui::Context::default();
    let opener = egui::Id::unique("Import…");
    ctx.memory_mut(|m| m.request_focus(opener));
    let (mut inside, seen) = inside(Shown::default(), &ctx);
    let closed = LibraryEvent::Closed { open: 4 };
    inside.hand(Handed::Library(closed.clone()));
    let folder = PathBuf::from("/Volumes/CARD/DCIM");
    inside.hand(Handed::Folder(folder.clone()));
    assert_eq!(seen.borrow().received, [closed]);
    assert_eq!(seen.borrow().chosen, [folder]);
    assert!(seen.borrow().sent.is_empty());
    let open = inside.open();
    assert!(open.get());
    ctx.memory_mut(|m| m.surrender_focus(opener));
    inside.close(&ctx);
    let cancel = Command::Library(LibraryCommand::CancelListing { listing: 1 });
    assert_eq!(seen.borrow().sent, [cancel]);
    assert!(!open.get());
    assert_eq!(ctx.memory(|m| m.focused()), Some(opener));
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
