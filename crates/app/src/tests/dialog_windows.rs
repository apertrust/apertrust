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

//! The jobs window, task windows and Settings' window beside the main window.

use apertrust_ui::components::ThumbnailShape;
use apertrust_ui::testing::harness;

use super::*;
use crate::testing::actions::registry;
use crate::window::{APP_NAME, window};

/// The jobs the events say, and the jobs as the window then draws them.
fn jobs_after(
    mirror: &mut jobs::Mirror,
    events: &[Event],
) -> (jobs::Show, Vec<apertrust_ui::components::Job>) {
    let show = events
        .iter()
        .map(|event| mirror.apply(event))
        .max()
        .unwrap_or(jobs::Show::Nothing);
    (show, mirror.view(&Translator::new(Locale::EnGb)))
}

#[test]
fn a_job_the_user_started_opens_the_jobs_window_beside_a_dialog_and_a_system_job_never_does() {
    use apertrust_engine::jobs::Queue;
    let host = FakeHost::sheets();
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    let mut mirror = jobs::Mirror::new(None);
    let ids = crate::testing::jobs::ids(3);

    // A system job turns the spinner and shows in the window, if it is open; it opens
    // nothing.
    let thumbnails = crate::testing::jobs::added(ids[0], Queue::SystemBackground, None);
    let (show, view) = jobs_after(&mut mirror, &[thumbnails]);
    jobs::refresh(&view, Vec::new(), &mut dialogs, show, None, &ctx);
    assert_eq!(view.len(), 1);
    assert!(host.0.borrow().jobs.is_none() && host.0.borrow().jobs_opened.is_empty());

    // The export of the user opens it, with a sheet still sliding away, and without
    // taking the focus from the window the user is working in.
    host.0.borrow_mut().shown = Some(dialog_host::Shown {
        form: dialog_host::Form::Sheet,
        focused: true,
    });
    let export = crate::testing::jobs::added(ids[1], Queue::UserExport, Some(1));
    let (show, view) = jobs_after(&mut mirror, &[export]);
    jobs::refresh(&view, Vec::new(), &mut dialogs, show, None, &ctx);
    let hosted = host.0.borrow();
    assert_eq!(hosted.jobs_opened, [(None, false)]);
    assert_eq!(hosted.jobs_shown.len(), 2, "every job is listed");
    assert!(hosted.shown.is_some_and(|s| s.modal()), "the sheet stays");
    drop(hosted);

    // Another system job while it is open shows in it, and does not bring it forward.
    let later = crate::testing::jobs::added(ids[2], Queue::SystemForeground, None);
    let (show, view) = jobs_after(&mut mirror, &[later]);
    jobs::refresh(&view, Vec::new(), &mut dialogs, show, None, &ctx);
    let hosted = host.0.borrow();
    assert_eq!(hosted.jobs_opened.len(), 1);
    assert_eq!(hosted.jobs_shown.len(), 3);
    assert_eq!(hosted.jobs_fronted, 0);
}

#[test]
fn the_spinner_opens_the_jobs_window_or_brings_it_to_the_front() {
    use apertrust_engine::jobs::Queue;
    let host = FakeHost::default();
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    let mut mirror = jobs::Mirror::new(None);
    let id = crate::testing::jobs::ids(1)[0];
    let thumbnails = crate::testing::jobs::added(id, Queue::SystemBackground, None);
    let (_, view) = jobs_after(&mut mirror, &[thumbnails]);

    // Closed: a click opens it and it takes the focus.
    jobs::refresh(
        &view,
        Vec::new(),
        &mut dialogs,
        jobs::Show::Front,
        None,
        &ctx,
    );
    assert_eq!(host.0.borrow().jobs_opened, [(None, true)]);
    // Open but behind the main window: a click brings it forward.
    host.0.borrow_mut().jobs = Some(dialog_host::Shown {
        form: dialog_host::Form::Modeless,
        focused: false,
    });
    jobs::refresh(
        &view,
        Vec::new(),
        &mut dialogs,
        jobs::Show::Front,
        None,
        &ctx,
    );
    let hosted = host.0.borrow();
    assert_eq!(hosted.jobs_opened.len(), 1, "not opened twice");
    assert_eq!(hosted.jobs_fronted, 1);
    assert!(hosted.jobs.is_some_and(|s| s.focused));
}

/// Whether `window` closes itself, drawn as the host draws it every half second for
/// five seconds, on the Mac without the focus and with no pointer over it, so nothing
/// the person does keeps it open.
fn closes_itself(window: jobs::Window) -> bool {
    let mut harness = harness()
        .with_os(OperatingSystem::Mac)
        .with_step_dt(0.5)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (window, closed): &mut (jobs::Window, bool)| {
                *closed |= dialog_host::draw(ui, window).close;
            },
            (jobs::Window::new(Vec::new()), false),
        );
    harness.run();
    harness.input_mut().focused = false;
    harness.input_mut().events.push(egui::Event::PointerGone);
    harness.state_mut().0 = window;
    harness.run_steps(10);
    harness.state().1
}

#[test]
fn view_jobs_opens_the_jobs_window_or_brings_it_forward_and_it_never_closes_itself() {
    use apertrust_engine::jobs::{Queue, State};
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let ids = crate::testing::jobs::ids(2);
    // An export that has finished: its row waits in the window, which is closed.
    let mirror = &mut harness.state_mut().mirror.jobs;
    mirror.apply(&crate::testing::jobs::added(
        ids[0],
        Queue::UserExport,
        Some(1),
    ));
    mirror.apply(&crate::testing::jobs::ended(ids[0], State::Finished, None));

    // Closed: View › Jobs opens it with the focus, the finished row in it.
    press_action(&mut harness, ActionId::SHOW_JOBS);
    let opened = host.0.borrow().jobs_window.clone().expect("opened");
    {
        let hosted = host.0.borrow();
        assert_eq!(hosted.jobs_opened, [(None, true)]);
        assert_eq!(hosted.jobs_shown.len(), 1);
        let finished = apertrust_ui::components::JobPhase::Finished;
        assert_eq!(hosted.jobs_shown[0].phase, finished);
    }
    // Its jobs have all ended, and still it stays: the person opened it.
    assert!(!closes_itself(opened));

    // Open but behind the main window: it comes to the front, not opened twice.
    host.0.borrow_mut().jobs.as_mut().expect("open").focused = false;
    press_action(&mut harness, ActionId::SHOW_JOBS);
    {
        let hosted = host.0.borrow();
        assert_eq!(hosted.jobs_opened.len(), 1);
        assert_eq!(hosted.jobs_fronted, 1);
        assert!(hosted.jobs.is_some_and(|s| s.focused));
    }

    // Closed again, a new export opens it by itself, to close once that export ends...
    host.0.borrow_mut().jobs = None;
    let mirror = &mut harness.state_mut().mirror.jobs;
    let show = mirror.apply(&crate::testing::jobs::added(
        ids[1],
        Queue::UserExport,
        Some(2),
    ));
    assert_eq!(show, jobs::Show::Open);
    let view = mirror.view(&Translator::new(Locale::EnGb));
    let opened = mirror.opened();
    let dialogs = &mut harness.state_mut().dialogs;
    jobs::refresh(&view, opened, dialogs, show, None, &ctx);
    let mirror = &mut harness.state_mut().mirror.jobs;
    mirror.apply(&crate::testing::jobs::ended(ids[1], State::Finished, None));
    let view = mirror.view(&Translator::new(Locale::EnGb));
    let dialogs = &mut harness.state_mut().dialogs;
    jobs::refresh(&view, Vec::new(), dialogs, jobs::Show::Update, None, &ctx);
    let by_itself = host.0.borrow().jobs_window.clone().expect("opened");
    assert!(closes_itself(by_itself));
    // ...but brought to the front by View › Jobs, it stays.
    press_action(&mut harness, ActionId::SHOW_JOBS);
    let fronted = host.0.borrow().jobs_window.clone().expect("open");
    assert!(!closes_itself(fronted));
}

#[test]
fn closing_the_jobs_window_stops_no_job_and_a_later_user_job_opens_it_again() {
    use apertrust_engine::jobs::Queue;
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let mut mirror = jobs::Mirror::new(None);
    let ids = crate::testing::jobs::ids(2);
    let export = crate::testing::jobs::added(ids[0], Queue::UserExport, Some(1));
    let (show, view) = jobs_after(&mut mirror, &[export]);
    jobs::refresh(
        &view,
        Vec::new(),
        &mut harness.state_mut().dialogs,
        show,
        None,
        &ctx,
    );
    assert!(host.0.borrow().jobs.is_some());

    // The user closes the window: the host reports it gone.
    host.0.borrow_mut().jobs = None;
    let state = &mut harness.state_mut().app;
    let app = state.shell.state(&ctx, true, true);
    let taken = take_dialogs(&mut state.shell, &mut state.dialogs, &app, &ctx);
    // Nothing was asked of any job, and the job and its row are as they were.
    assert!(taken.jobs.is_empty() && !taken.quit);
    let view = mirror.view(&Translator::new(Locale::EnGb));
    assert_eq!(view.len(), 1);
    assert!(view[0].phase.active() && view[0].cancellable);

    // The job goes on, and the next user job opens the window once more.
    let progress = Event::Job {
        event: apertrust_engine::session::JobEvent::Progress {
            job: ids[0],
            done: 1,
            total: Some(2),
        },
        command: None,
    };
    assert_eq!(mirror.apply(&progress), jobs::Show::Update);
    let import = crate::testing::jobs::added(ids[1], Queue::UserForeground, Some(2));
    let (show, view) = jobs_after(&mut mirror, &[import]);
    jobs::refresh(
        &view,
        Vec::new(),
        &mut harness.state_mut().dialogs,
        show,
        None,
        &ctx,
    );
    assert_eq!(host.0.borrow().jobs_opened.len(), 2);
}

#[test]
fn the_jobs_window_opens_where_the_user_left_it_kept_in_settings() {
    use apertrust_engine::jobs::Queue;
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let left = settings::Position {
        pixels: [1200.0, 160.0],
        scale_factor: 2.0,
    };
    // The host reports the place as the window goes.
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Placed {
        dialog: dialog_host::KeptWindow::Jobs,
        at: left,
    }];
    harness.step();
    let shell = &harness.state().shell;
    assert_eq!(shell.jobs_window.position, Some(left));
    assert_eq!(shell.to_settings(&ctx).jobs_window.position, Some(left));
    assert_eq!(shell.to_settings(&ctx).settings_window.position, None);

    // Opened again, there; the host keeps it on a screen or centres it.
    let mut mirror = jobs::Mirror::new(None);
    let id = crate::testing::jobs::ids(1)[0];
    let export = crate::testing::jobs::added(id, Queue::UserExport, Some(1));
    let (show, view) = jobs_after(&mut mirror, &[export]);
    let place = harness.state().shell.jobs_window.position;
    jobs::refresh(
        &view,
        Vec::new(),
        &mut harness.state_mut().dialogs,
        show,
        place,
        &ctx,
    );
    assert_eq!(host.0.borrow().jobs_opened, [(Some(left), false)]);

    // And on the next start, from the settings.
    let kept = Settings {
        jobs_window: settings::WindowPlace {
            position: Some(left),
            size: None,
        },
        ..Settings::default()
    };
    let shell = Shell::new(&kept, Locale::EnGb, OperatingSystem::Mac);
    assert_eq!(shell.jobs_window.position, Some(left));
}

#[test]
fn the_jobs_window_s_place_reaches_the_file_when_quit_closes_it() {
    let folder = crate::testing::settings::Folder::new("jobs-window-quit");
    let (mut keeper, kept) = Keeper::open(folder.storage());
    let mut shell = Shell::new(&kept, Locale::EnGb, OperatingSystem::Mac);
    let host = FakeHost::default();
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    // The jobs window is open; Quit closes it and waits for it to go.
    host.0.borrow_mut().jobs = Some(dialog_host::Shown {
        form: dialog_host::Form::Modeless,
        focused: false,
    });
    assert!(!dialogs.quit());
    assert!(host.0.borrow().jobs_closing);
    // It goes, reporting where it was left, as the host does only as it closes.
    let left = settings::Position {
        pixels: [1200.0, 160.0],
        scale_factor: 2.0,
    };
    host.0.borrow_mut().jobs = None;
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Placed {
        dialog: dialog_host::KeptWindow::Jobs,
        at: left,
    }];
    let app = shell.state(&ctx, true, true);
    let taken = take_dialogs(&mut shell, &mut dialogs, &app, &ctx);
    assert!(taken.quit);
    settle(taken.quit, true, &mut shell, &mut keeper, &ctx);
    keeper.flush();
    assert!(folder.text().contains("[jobs_window]"), "{}", folder.text());
    let (_, read) = Keeper::open(folder.storage());
    assert_eq!(read.jobs_window.position, Some(left));
}

#[test]
fn close_window_closes_the_jobs_window_with_the_focus_and_quit_closes_it_too() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    // Settings and the jobs window open together, the jobs window with the focus.
    press_action(&mut harness, ActionId::SETTINGS);
    host.0.borrow_mut().jobs = Some(dialog_host::Shown {
        form: dialog_host::Form::Modeless,
        focused: true,
    });
    host.focus(false);
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    assert!(host.0.borrow().jobs_closing);
    assert!(!host.0.borrow().closing, "Settings stays");
    host.0.borrow_mut().jobs_closing = false;

    // Settings with the focus: it closes, the jobs window stays.
    host.0.borrow_mut().jobs = Some(dialog_host::Shown {
        form: dialog_host::Form::Modeless,
        focused: false,
    });
    host.focus(true);
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    assert!(host.0.borrow().closing);
    assert!(!host.0.borrow().jobs_closing);
    host.gone(None);
    harness.step();

    // Quit with only the jobs window open closes it, and the app leaves once it has gone.
    press_action(&mut harness, ActionId::QUIT);
    assert!(host.0.borrow().jobs_closing);
    assert!(!closing(&harness), "not while the jobs window is open");
    host.0.borrow_mut().jobs = None;
    harness.step();
    assert!(closing(&harness));
}

/// A task window's stand-in (decision 113): a modal dialog that keeps what it is
/// handed, counts the times it is told it closes and asks what a test gives it as it is
/// drawn.
#[derive(Debug, Default)]
struct Task {
    handed: std::rc::Rc<std::cell::RefCell<Vec<dialog_host::Handed>>>,
    closings: std::rc::Rc<std::cell::Cell<usize>>,
    asks: Vec<task::Asked>,
}

impl dialog_host::Dialog for Task {
    fn id(&self) -> &'static str {
        "import"
    }
    fn title(&self, _: &egui::Context) -> String {
        "Import".to_owned()
    }
    fn form(&self, _: OperatingSystem) -> dialog_host::Form {
        dialog_host::Form::Modal
    }
    fn look(&self, t: &Theme) -> dialog_host::Look {
        dialog_host::Look::spaced(t)
    }
    fn keys(&self, _: OperatingSystem) -> dialog_host::Keys {
        dialog_host::Keys::ALL
    }
    fn show(&mut self, ui: &mut egui::Ui) -> dialog_host::Asks {
        ui.label("Import");
        let id = self.id();
        let outputs = (self.asks.drain(..))
            .map(|asked| dialog_host::Output::Task(id, asked))
            .collect();
        dialog_host::Asks {
            outputs,
            ..Default::default()
        }
    }
    fn hand(&mut self, handed: dialog_host::Handed) -> bool {
        self.handed.borrow_mut().push(handed);
        true
    }
    fn closing(&mut self) {
        self.closings.set(self.closings.get() + 1);
    }
}

/// `task` drawn as the host draws it each frame on `os`, with what each frame asked.
fn task_window(
    os: OperatingSystem,
    task: Task,
) -> Harness<'static, (Task, Vec<dialog_host::Drawn>)> {
    let mut harness = harness()
        .with_size(egui::vec2(480.0, 240.0))
        .with_os(os)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (task, drawn): &mut (Task, Vec<dialog_host::Drawn>)| {
                drawn.push(dialog_host::draw(ui, task));
            },
            (task, Vec::new()),
        );
    harness.run();
    harness
}

#[test]
fn what_the_app_hands_reaches_the_task_window_open_and_nothing_without_one() {
    let host = FakeHost::on(OperatingSystem::Nix);
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    let folder = PathBuf::from("/Volumes/CARD/DCIM");
    // None open: it goes nowhere, and no window is asked for a frame.
    dialogs.hand(dialog_host::Handed::Folder(folder.clone()));
    assert_eq!(host.0.borrow().frames, 0);
    let window = Task::default();
    let handed = std::rc::Rc::clone(&window.handed);
    dialogs.open(window, None, &ctx);
    let closed = LibraryEvent::Closed { open: 4 };
    dialogs.hand(dialog_host::Handed::Library(closed.clone()));
    dialogs.hand(dialog_host::Handed::Folder(folder.clone()));
    assert_eq!(
        *handed.borrow(),
        [
            dialog_host::Handed::Library(closed),
            dialog_host::Handed::Folder(folder.clone())
        ]
    );
    assert_eq!(host.0.borrow().frames, 2, "a frame asked for each");
    // Gone, it takes nothing more.
    dialogs.close();
    host.gone(None);
    dialogs.hand(dialog_host::Handed::Folder(folder));
    assert_eq!(handed.borrow().len(), 2);
    assert_eq!(host.0.borrow().frames, 2);
}

/// Its own Close, Escape, Close Window's Cmd+W, Cmd+. and the host's strip's close each
/// close it in its window, as the host draws it; the host then makes it go
/// ([`FakeHost::gone`]), as it does for the main window's close button and Quit, and
/// tells it so once.
#[test]
fn a_task_window_is_told_once_that_it_closes_however_it_goes() {
    // The ways its window asks to go, as the host draws it.
    let keys = [
        (Modifiers::NONE, Key::Escape),
        (Modifiers::COMMAND, Key::W),
        (Modifiers::COMMAND, Key::Period),
    ];
    for (modifiers, key) in keys {
        let mut harness = task_window(OperatingSystem::Nix, Task::default());
        harness.key_press_modifiers(modifiers, key);
        harness.run();
        assert!(harness.state().1.iter().any(|d| d.close), "{key:?}");
    }
    let mut harness = task_window(OperatingSystem::Nix, Task::default());
    harness.get_by_role_and_label(Role::Button, "Close").click();
    harness.run();
    assert!(
        harness.state().1.iter().any(|d| d.close),
        "the strip's close"
    );
    // Each way the app sees it go: the host's, once its window asked; the main window's
    // close button; and Quit, pressed again while it waits.
    for way in ["its window", "the main window's close", "quit"] {
        let host = FakeHost::on(OperatingSystem::Mac);
        let mut harness = dialogged(host.clone());
        harness.run();
        let window = Task::default();
        let closings = std::rc::Rc::clone(&window.closings);
        let ctx = harness.ctx.clone();
        harness.state_mut().dialogs.open(window, None, &ctx);
        harness.step();
        match way {
            "its window" => {}
            "the main window's close" => {
                let input = harness.input_mut();
                let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
                root.events.push(egui::ViewportEvent::Close);
                harness.step();
            }
            _ => {
                press_action(&mut harness, ActionId::QUIT);
                press_action(&mut harness, ActionId::QUIT);
            }
        }
        if way != "its window" {
            assert!(host.0.borrow().closing, "{way}");
        }
        assert_eq!(closings.get(), 0, "not before it goes: {way}");
        host.gone(None);
        harness.step();
        press_action(&mut harness, ActionId::QUIT);
        assert_eq!(closings.get(), 1, "{way}");
    }
}

#[test]
fn what_a_task_window_asks_reaches_the_app_with_the_task_s_id() {
    // Each thing a task asks, in the order asked.
    let asks = vec![
        task::Asked::Settings(vec![("import.folder", "/Pictures".to_owned())]),
        task::Asked::Groups(vec![("files", false)]),
        task::Asked::Column(320.0),
        task::Asked::Started(7),
        task::Asked::ChooseFolder(Some(PathBuf::from("/Pictures"))),
        task::Asked::Sized(egui::vec2(1224.0, 765.0)),
    ];
    let window = Task {
        asks: asks.clone(),
        ..Task::default()
    };
    let harness = task_window(OperatingSystem::Mac, window);
    let asked: Vec<dialog_host::Output> = (harness.state().1.iter())
        .flat_map(|d| d.outputs.clone())
        .collect();
    let host = FakeHost::default();
    host.0.borrow_mut().outputs = asked;
    let mut dialogs = dialog_host::AppDialogs::new(host);
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let ctx = egui::Context::default();
    let state = shell.state(&ctx, true, true);
    let taken = take_dialogs(&mut shell, &mut dialogs, &state, &ctx);
    let expected: Vec<_> = asks.into_iter().map(|asked| ("import", asked)).collect();
    assert_eq!(taken.tasks, expected);
}

#[test]
fn the_choosers_rise_from_the_modal_dialog_open_else_the_main_window() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Mac);
    assert!(dialogs.parent().is_none(), "the main window");
    // Settings' modeless window on the Mac is none of theirs.
    let keeper = Keeper::nowhere().0;
    dialogs.open(settings_dialog::Settings::new(&keeper, false), None, &ctx);
    assert!(dialogs.parent().is_none());
    dialogs.close();
    host.gone(None);
    dialogs.open(Task::default(), None, &ctx);
    let parent = dialogs.parent().expect("the task's window");
    let window = host.0.borrow().window.clone().expect("a modal window");
    assert!(std::sync::Arc::ptr_eq(&parent, &window));
    dialogs.close();
    host.gone(None);
    assert!(dialogs.parent().is_none());
}

#[test]
fn on_the_mac_a_modal_dialog_asked_over_settings_closes_it_first_and_elsewhere_rests() {
    for os in [
        OperatingSystem::Mac,
        OperatingSystem::Windows,
        OperatingSystem::Nix,
    ] {
        let host = FakeHost::on(os);
        let mut dialogs = dialog_host::AppDialogs::new(host.clone());
        let ctx = egui::Context::default();
        ctx.set_os(os);
        let keeper = Keeper::nowhere().0;
        let settings = settings_dialog::Settings::new(&keeper, os != OperatingSystem::Mac);
        dialogs.open(settings, None, &ctx);
        let id = |host: &FakeHost| host.0.borrow().dialog.as_ref().map(|d| d.id());
        dialogs.open(Task::default(), None, &ctx);
        let hosted = host.0.borrow();
        if os != OperatingSystem::Mac {
            // Settings is modal there, and stays; nothing is asked to wait.
            assert!(!hosted.closing && hosted.queued.is_none(), "{os:?}");
            drop(hosted);
            assert_eq!(id(&host), Some("settings"), "{os:?}");
            continue;
        }
        // Asked to close, Settings is still up until the host's callback, Import waiting.
        assert!(hosted.closing);
        assert!(hosted.shown.is_some_and(|shown| !shown.modal()));
        assert!(hosted.queued.is_some());
        drop(hosted);
        host.gone(None);
        assert_eq!(id(&host), Some("import"));
        assert!(host.0.borrow().shown.is_some_and(|shown| shown.modal()));
        // Settings asked again over its own window only brings it forward.
        let (host, ctx) = (FakeHost::on(os), egui::Context::default());
        ctx.set_os(os);
        let mut dialogs = dialog_host::AppDialogs::new(host.clone());
        dialogs.open(settings_dialog::Settings::new(&keeper, false), None, &ctx);
        dialogs.open(settings_dialog::Settings::new(&keeper, false), None, &ctx);
        assert!(!host.0.borrow().closing);
        assert_eq!(host.0.borrow().fronted, 1);
    }
}

#[test]
fn the_jobs_spinner_asks_for_the_window_and_is_there_only_while_there_are_jobs() {
    use apertrust_ui::components::{Job, JobMessage, JobPhase};
    let shown = |jobs: Vec<Job>| {
        let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
        let asked = std::cell::RefCell::new(Vec::new());
        let mut harness = harness()
            .with_size(egui::vec2(1200.0, 200.0))
            .with_os(OperatingSystem::Mac)
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui(|ui| {
                let state = shell.state(ui.ctx(), true, false);
                let top = shell.toolbar(ui, &state, SaveState::None, None, None, Jobs::new(&jobs));
                asked.borrow_mut().extend(top);
            });
        harness.run();
        let spinner = harness.query_by_label("Jobs").is_some();
        if spinner {
            harness.get_by_label("Jobs").click();
            harness.run();
        }
        drop(harness);
        (spinner, asked.into_inner())
    };
    let (spinner, asked) = shown(Vec::new());
    assert!(!spinner && asked.is_empty());
    let job = Job::new(1, JobPhase::Running, JobMessage::new("job-thumbnails"));
    let (spinner, asked) = shown(vec![job]);
    assert!(spinner);
    assert_eq!(asked, [FromToolbar::Jobs]);
}

#[test]
fn export_is_disabled_with_no_photo_open_on_every_platform() {
    let ctx = egui::Context::default();
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    // Export Again does what the tool's Export does, so it is available as it is.
    for id in [ActionId::EXPORT, ActionId::EXPORT_AGAIN] {
        let export = registry().action(id).expect("declared");
        for os in [
            OperatingSystem::Mac,
            OperatingSystem::Windows,
            OperatingSystem::Nix,
        ] {
            ctx.set_os(os);
            assert!(
                export.enabled(&shell.state(&ctx, true, false)),
                "{id:?} {os:?}"
            );
            assert!(
                !export.enabled(&shell.state(&ctx, false, false)),
                "{id:?} {os:?}"
            );
        }
    }
}

#[test]
fn settings_opens_in_a_window_of_its_own_and_comes_to_the_front_when_asked_again() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let d = &mut harness.state_mut().app;
    set_in_settings(&mut d.shell, &mut d.keeper, "theme", "light", &ctx);
    press_action(&mut harness, ActionId::SETTINGS);
    // The host opened it with the values kept, no Close button, as the Mac's Settings
    // windows have none, centred the first time, and nothing is drawn over the main window.
    let opened = host.0.borrow().settings.clone();
    assert_eq!(opened.len(), 1);
    let (settings, place) = opened[0].clone();
    let theme = settings.row("theme").expect("the theme's row");
    assert_eq!(theme.value, Some("light".into()));
    assert!(!settings.close_button);
    assert_eq!(place, None);
    let asked = &harness.state().shell.asked;
    assert!(!asked.iter().any(|ask| matches!(ask, Ask::Settings)));
    harness.run();
    assert!(harness.query_by_label("Close").is_none());
    // Asked again from the main window, the open one comes to the front: no second.
    host.focus(false);
    press_action(&mut harness, ActionId::SETTINGS);
    assert_eq!(host.0.borrow().settings.len(), 1);
    assert_eq!(host.0.borrow().fronted, 1);
    assert!(host.0.borrow().shown.is_some_and(|s| s.focused));
}

#[test]
fn settings_opens_where_it_was_last_left_kept_in_settings() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    // Closed where the user left it: the host reports the place as the window goes.
    let left = settings::Position {
        pixels: [960.0, 520.0],
        scale_factor: 2.0,
    };
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Placed {
        dialog: dialog_host::KeptWindow::Settings,
        at: left,
    }];
    host.gone(None);
    harness.step();
    let shell = &harness.state().shell;
    assert_eq!(shell.settings_window.position, Some(left));
    assert_eq!(
        shell.to_settings(&harness.ctx).settings_window.position,
        Some(left)
    );
    // Opened again, there; the host keeps it on a screen or centres it.
    press_action(&mut harness, ActionId::SETTINGS);
    assert_eq!(host.0.borrow().settings[1].1, Some(left));
    // And on the next start, from the settings.
    let kept = Settings {
        settings_window: settings::WindowPlace {
            position: Some(left),
            size: None,
        },
        ..Settings::default()
    };
    let shell = Shell::new(&kept, Locale::EnGb, OperatingSystem::Mac);
    assert_eq!(shell.settings_window.position, Some(left));
}

/// The theme, the language, the sliders' marker, the menu button and Toolbar Labels
/// reach the main window at once.
#[test]
fn what_the_settings_window_changes_reaches_the_shell_and_the_main_window() {
    use settings_dialog::Change;
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    host.0.borrow_mut().outputs = vec![
        dialog_host::Output::Settings(Change::Set("theme", "light".into())),
        dialog_host::Output::Settings(Change::Set("locale", "uk".into())),
        dialog_host::Output::Settings(Change::Set("sliders.marker", "circle".into())),
        dialog_host::Output::Settings(Change::Set("toolbar.menu_button", "menu".into())),
        dialog_host::Output::Settings(Change::Set("toolbar.labels", false.into())),
    ];
    assert!(harness.state().shell.toolbar_labels);
    harness.step();
    let shell = &harness.state().shell;
    assert_eq!(shell.theme, Builtin::Light);
    assert_eq!(shell.marker, Marker::Circle);
    assert_eq!(shell.menu_button, MenuButtonStyle::Menu);
    assert!(!shell.toolbar_labels);
    assert_eq!(
        apertrust_ui::components::marker(&harness.ctx),
        Marker::Circle
    );
    assert_eq!(
        (shell.locale, shell.kept_locale),
        (Locale::Uk, Some(Locale::Uk))
    );
    assert_eq!(
        theme(&harness.ctx).colors,
        Theme::builtin(Builtin::Light).colors
    );
    assert_eq!(translator(&harness.ctx).locale(), Locale::Uk);
}

/// Use the system's title bar turned on in Settings gives the window the system's
/// decorations at once, asked once, and turned off takes them away, on Windows and
/// Linux; the Mac, whose window keeps its frame, is asked nothing. It is kept, and the
/// next start's window is made with them from its first frame.
#[test]
fn turning_it_on_sends_decorations_once() {
    use settings_dialog::Change;
    let on = egui::ViewportCommand::Decorations(true);
    let off = egui::ViewportCommand::Decorations(false);
    for caption_buttons in [true, false] {
        let host = FakeHost::default();
        let mut harness = dialogged(host.clone());
        harness.state_mut().shell.caption_buttons = caption_buttons;
        harness.run();
        press_action(&mut harness, ActionId::SETTINGS);
        let set = |value: bool| {
            let change = Change::Set("window.system_title_bar", value.into());
            vec![dialog_host::Output::Settings(change)]
        };
        host.0.borrow_mut().outputs = set(true);
        harness.step();
        assert!(harness.state().shell.system_title_bar);
        assert_eq!(commanded(&harness, &on), caption_buttons);
        let ctx = harness.ctx.clone();
        assert!(harness.state().shell.to_settings(&ctx).system_title_bar);
        // Once: neither the next frames nor the same value again ask again.
        harness.step();
        assert!(!commanded(&harness, &on));
        host.0.borrow_mut().outputs = set(true);
        harness.step();
        assert!(!commanded(&harness, &on));
        host.0.borrow_mut().outputs = set(false);
        harness.step();
        assert_eq!(commanded(&harness, &off), caption_buttons);
        assert!(!harness.state().shell.system_title_bar);
    }
    // The next start's window, on Windows and Linux.
    let placement = settings::Window {
        size: None,
        position: None,
        maximized: false,
    };
    for system_title_bar in [true, false] {
        let built = window(&placement, false, APP_NAME, system_title_bar);
        let decorations = crate::platform::CAPTION_BUTTONS.then_some(system_title_bar);
        assert_eq!(built.decorations, decorations);
    }
}

/// The thumbnails' shape, the Photos page's, and the Tools panel's tab names and what the
/// wheel does over it, the Editing page's, reach the shell at once; the engine's
/// settings are kept for its next start and the page shown for the dialog's next
/// opening.
#[test]
fn the_settings_window_s_other_rows_reach_the_grid_and_the_tools_panel_at_once() {
    use settings_dialog::Change;
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    let shape = |harness: &Harness<'_, Bench>| harness.state().shell.browser.thumbnail_shape;
    assert_eq!(shape(&harness), ThumbnailShape::FitInSquare);
    assert!(apertrust_ui::components::wheel_scrolls_panel(&harness.ctx));
    host.0.borrow_mut().outputs = vec![
        dialog_host::Output::Settings(Change::Set("settings_window.page", "photos".into())),
        dialog_host::Output::Settings(Change::Set("browser.thumbnail_shape", "fill_square".into())),
        dialog_host::Output::Settings(Change::Set("tools_panel.tab_names", false.into())),
        dialog_host::Output::Settings(Change::Set("tools_panel.wheel_scrolls_panel", false.into())),
        dialog_host::Output::Settings(Change::Set("tools_panel.single_tool", true.into())),
        dialog_host::Output::Settings(Change::Set("engine.adapter", "Radeon".into())),
    ];
    harness.step();
    let d = harness.state();
    assert_eq!(d.shell.browser.thumbnail_shape, ThumbnailShape::FillSquare);
    assert!(!d.shell.workspace.tab_names);
    assert!(!d.shell.wheel_scrolls_panel);
    assert!(d.shell.workspace.single_tool);
    assert!(!apertrust_ui::components::wheel_scrolls_panel(&harness.ctx));
    let radeon = apertrust_engine::gpu::AdapterChoice::Preferred("Radeon".to_owned());
    assert_eq!(d.keeper.engine().gpu.adapter, radeon);
    assert_eq!(d.keeper.page(), apertrust_base::settings::Page::Photos);
    // And back to its default.
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Settings(Change::Reset(
        "browser.thumbnail_shape",
    ))];
    harness.step();
    assert_eq!(shape(&harness), ThumbnailShape::FitInSquare);
}

/// The warp interpolator set in Settings reaches the session at once, once, as
/// `Command::WarpInterpolator`; the same choice again sends nothing, and its reset sends
/// bicubic (decision 123).
#[test]
fn the_warp_interpolator_set_in_settings_reaches_the_session_once() {
    use apertrust_plugin::WarpInterpolator;
    use settings_dialog::Change;
    const ID: &str = "processing.warp_interpolator";
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    harness.state_mut().forget_sent();
    let warps = |harness: &mut Harness<'_, Dialogged>| {
        let sent = harness.state_mut().take_commands().into_iter();
        let warps = sent.filter(|command| matches!(command, Command::WarpInterpolator(_)));
        warps.collect::<Vec<_>>()
    };
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Settings(Change::Set(
        ID,
        "lanczos3".into(),
    ))];
    harness.step();
    let lanczos3 = Command::WarpInterpolator(WarpInterpolator::Lanczos3);
    assert_eq!(warps(&mut harness), [lanczos3]);
    harness.step();
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Settings(Change::Set(
        ID,
        "lanczos3".into(),
    ))];
    harness.step();
    assert_eq!(warps(&mut harness), []);
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Settings(Change::Reset(ID))];
    harness.step();
    let bicubic = Command::WarpInterpolator(WarpInterpolator::Bicubic);
    assert_eq!(warps(&mut harness), [bicubic]);
}

/// Adaptive resolution while dragging, set in Settings, reaches the session at once, once,
/// as `Command::LowerSlowDrags`; its reset sends on again (decision 132).
#[test]
fn adaptive_resolution_set_in_settings_reaches_the_session_once() {
    use settings_dialog::Change;
    const ID: &str = "engine.lower_slow_drags";
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    harness.state_mut().forget_sent();
    let sent = |harness: &mut Harness<'_, Dialogged>| {
        let sent = harness.state_mut().take_commands().into_iter();
        let sent = sent.filter(|command| matches!(command, Command::LowerSlowDrags(_)));
        sent.collect::<Vec<_>>()
    };
    let off = || {
        let off = Change::Set(ID, toml::Value::Boolean(false));
        vec![dialog_host::Output::Settings(off)]
    };
    host.0.borrow_mut().outputs = off();
    harness.step();
    assert_eq!(sent(&mut harness), [Command::LowerSlowDrags(false)]);
    harness.step();
    host.0.borrow_mut().outputs = off();
    harness.step();
    assert_eq!(sent(&mut harness), []);
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Settings(Change::Reset(ID))];
    harness.step();
    assert_eq!(sent(&mut harness), [Command::LowerSlowDrags(true)]);
}

/// Instant geometry preview while dragging, set in Settings, reaches the session at once,
/// once, as `Command::MoveGeometryDrags`; its reset sends on again (decision 181).
#[test]
fn instant_geometry_preview_set_in_settings_reaches_the_session_once() {
    use settings_dialog::Change;
    const ID: &str = "engine.move_geometry_drags";
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    harness.state_mut().forget_sent();
    let sent = |harness: &mut Harness<'_, Dialogged>| {
        let sent = harness.state_mut().take_commands().into_iter();
        let sent = sent.filter(|command| matches!(command, Command::MoveGeometryDrags(_)));
        sent.collect::<Vec<_>>()
    };
    let off = || {
        let off = Change::Set(ID, toml::Value::Boolean(false));
        vec![dialog_host::Output::Settings(off)]
    };
    host.0.borrow_mut().outputs = off();
    harness.step();
    assert_eq!(sent(&mut harness), [Command::MoveGeometryDrags(false)]);
    harness.step();
    host.0.borrow_mut().outputs = off();
    harness.step();
    assert_eq!(sent(&mut harness), []);
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Settings(Change::Reset(ID))];
    harness.step();
    assert_eq!(sent(&mut harness), [Command::MoveGeometryDrags(true)]);
}

/// The Default tone mapper set in Settings reaches the session at once, once, as
/// `Command::ToneMapper`; the same choice again sends nothing, and its reset sends Sigmoid,
/// its default (decisions 33 and 142).
#[test]
fn the_default_tone_mapper_set_in_settings_reaches_the_session_once() {
    use apertrust_tools::processing::dynamic_range::Method;
    use settings_dialog::Change;
    const ID: &str = "engine.tone_mapper";
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    harness.state_mut().forget_sent();
    let sent = |harness: &mut Harness<'_, Dialogged>| {
        let sent = harness.state_mut().take_commands().into_iter();
        let sent = sent.filter(|command| matches!(command, Command::ToneMapper(_)));
        sent.collect::<Vec<_>>()
    };
    let agx = || vec![dialog_host::Output::Settings(Change::Set(ID, "agx".into()))];
    host.0.borrow_mut().outputs = agx();
    harness.step();
    assert_eq!(sent(&mut harness), [Command::ToneMapper(Method::Agx)]);
    harness.step();
    host.0.borrow_mut().outputs = agx();
    harness.step();
    assert_eq!(sent(&mut harness), []);
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Settings(Change::Reset(ID))];
    harness.step();
    assert_eq!(sent(&mut harness), [Command::ToneMapper(Method::Sigmoid)]);
}

#[test]
fn close_window_closes_the_focused_dialog_s_window_or_else_the_main_window() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    // Settings' window has the focus: Cmd+W closes it, and the app goes on.
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    assert!(host.0.borrow().closing);
    host.gone(None);
    harness.step();
    harness.step();
    assert!(!closing(&harness));
    // Open again, the main window focused: on the Mac's main window with a photo open,
    // Close Window does what File › Close does, Settings staying open and the app on.
    press_action(&mut harness, ActionId::SETTINGS);
    host.focus(false);
    harness.state_mut().forget_sent();
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    assert!(!host.0.borrow().closing);
    assert!(!closing(&harness));
    assert_eq!(harness.state().commands(), [Command::Close]);
    // With no dialog, the same.
    let mut harness = dialogged(FakeHost::default());
    harness.run();
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    assert!(!closing(&harness));
    assert_eq!(harness.state().commands(), [Command::Close]);
}

#[test]
fn the_main_window_s_close_button_closes_the_dialog_first() {
    let close = |harness: &mut Harness<'_, Dialogged>| {
        let input = harness.input_mut();
        let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        root.events.push(egui::ViewportEvent::Close);
        harness.step();
    };
    let cancelled =
        |harness: &Harness<'_, Dialogged>| commanded(harness, &egui::ViewportCommand::CancelClose);
    // With no dialog, the window closes as eframe closes it.
    let mut harness = dialogged(FakeHost::default());
    harness.run();
    close(&mut harness);
    assert!(!cancelled(&harness));
    // With Settings open, its close waits for Settings to go, then comes again.
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    host.focus(false);
    close(&mut harness);
    assert!(cancelled(&harness));
    assert!(host.0.borrow().closing);
    harness.step();
    assert!(!closing(&harness));
    host.gone(None);
    harness.step();
    assert!(closing(&harness));
}

/// A value typed in Settings' window and left there, with no Return, Tab or click
/// elsewhere, is kept as the window goes, however it goes: by its own close button, the
/// host's alone, by Close Window and by Quit, which then leaves; one out of its range is
/// dropped, the setting keeping its value, with no alert; a key typed last that the window
/// has queued and not yet drawn when the close comes is kept with the rest. The window goes
/// through the fake host's `gone`, which settles as the real host's `Inner::gone` does;
/// that one call in the real host is not reached here, no window being made in a test.
#[test]
fn a_value_typed_in_settings_is_kept_as_its_window_goes_however_it_goes() {
    use apertrust_engine::settings::registry::CACHE_LIMIT;
    let field = "Cache limit, in GB";
    // Each case: what is typed and drawn, what is typed after it and not yet drawn, and the
    // value kept, if any.
    let cases = [
        ("8", "", Some(8.0)),
        ("2000", "", None),
        ("8", "0", Some(80.0)),
    ];
    for way in ["its close button", "close window", "quit"] {
        for (typed, unread, kept) in cases {
            let host = with_alerts();
            let mut harness = dialogged(host.clone());
            harness.run();
            let before = harness.state().keeper.value(&CACHE_LIMIT);
            press_action(&mut harness, ActionId::SETTINGS);
            let mut window = host.draw(OperatingSystem::Mac);
            window.get_by_role_and_label(Role::Tab, "Storage").click();
            window.run();
            window.get_by_role_and_label(Role::TextInput, field).focus();
            window.run();
            window
                .get_by_role_and_label(Role::TextInput, field)
                .type_text(typed);
            window.run();
            if !unread.is_empty() {
                let input = window.input_mut();
                input.events.push(egui::Event::Text(unread.to_owned()));
                host.unread(input.take());
            }
            harness.step();
            let said = format!("{typed}, then {unread:?} unread, by {way}");
            let value = harness.state().keeper.value(&CACHE_LIMIT);
            assert_eq!(value, before, "nothing yet: {said}");
            match way {
                "its close button" => {}
                "close window" => press_action(&mut harness, ActionId::CLOSE_WINDOW),
                _ => press_action(&mut harness, ActionId::QUIT),
            }
            let asked = way != "its close button";
            assert_eq!(host.0.borrow().closing, asked, "{said}");
            host.gone(None);
            harness.step();
            let value = harness.state().keeper.value(&CACHE_LIMIT);
            let expected = kept.map_or(before, |kept| Some(kept.into()));
            assert_eq!(value, expected, "{said}");
            assert_eq!(asked_alerts(&host), 0, "{said}");
            assert_eq!(closing(&harness), way == "quit", "{said}");
        }
    }
}
