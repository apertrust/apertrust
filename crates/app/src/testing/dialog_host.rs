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

//! The fake of the dialog host, `Dialogs`, for the app's tests: it holds what the app asks
//! of it, and a test answers as a person or the platform would.

use eframe::egui::{self, os::OperatingSystem};
use egui_winit::winit::raw_window_handle as rwh;

use crate::{dialog_host, jobs, log_window, platform, settings, settings_dialog};

/// A dialog host the tests answer as a person would: what it shows, in the form its
/// platform gives it where the test names one (`os`), else in the form it is given (a
/// modeless window, as Settings is on the Mac, unless a test asks for a sheet), the
/// Settings it opened with and where, how often an open one came to the front, what
/// its window changed, what went, and whether it was asked to close the dialog open.
#[derive(Default)]
pub(crate) struct Hosted {
    os: Option<OperatingSystem>,
    pub(crate) form: Option<dialog_host::Form>,
    pub(crate) shown: Option<dialog_host::Shown>,
    pub(crate) settings: Vec<(settings_dialog::Settings, Option<settings::Position>)>,
    pub(crate) fronted: usize,
    pub(crate) outputs: Vec<dialog_host::Output>,
    pub(crate) closed: Option<dialog_host::Closed>,
    pub(crate) closing: bool,
    /// The jobs window, if open, and each time it was asked for open: its place and
    /// whether it took the focus.
    pub(crate) jobs: Option<dialog_host::Shown>,
    pub(crate) jobs_opened: Vec<(Option<settings::Position>, bool)>,
    pub(crate) jobs_fronted: usize,
    /// The window open, as the host holds it: a later open goes to it (`again`).
    pub(crate) jobs_window: Option<jobs::Window>,
    /// The jobs the window was last given, and whether it was asked to close.
    pub(crate) jobs_shown: Vec<apertrust_ui::components::Job>,
    pub(crate) jobs_closing: bool,
    /// How often the log window was asked for.
    pub(crate) logs: usize,
    /// Each alert asked, and whether the platform shows alerts (`false` by default
    /// is the platform's: a test turns it on).
    pub(crate) alerts: Vec<apertrust_ui::alert::Request>,
    pub(crate) native_alerts: bool,
    /// What asking an alert comes to instead, when a test says so.
    pub(crate) alert_result: Option<dialog_host::Ask>,
    /// The answer a person gave to the alert up, until the app takes it.
    pub(crate) answer: Option<dialog_host::Answer>,
    /// Whether the host draws its alerts, as on Linux: each alert asked is then a modal
    /// window of its own, `alert`, shown over the dialog until it is answered or closed,
    /// and brought forward `alert_fronted` times.
    pub(crate) drawn_alerts: bool,
    pub(crate) alert: Option<dialog_host::Shown>,
    pub(crate) alert_fronted: usize,
    /// The dialog open, as the host holds it: handed what the app hands it, told it
    /// closes as it goes ([`FakeHost::gone`]); and the frames `hand` asked of its window.
    pub(crate) dialog: Option<Box<dyn dialog_host::Dialog>>,
    pub(crate) frames: usize,
    /// A dialog asked while the one open was asked to close, as a modal one over a
    /// modeless window: opened once that has gone.
    pub(crate) queued: Option<(Box<dyn dialog_host::Dialog>, Option<settings::Position>)>,
    /// The window a modal dialog open stands in for, the choosers' parent.
    pub(crate) window: Option<std::sync::Arc<dyn dialog_host::Parent>>,
    /// The context of the window the dialog open is drawn in, where a test draws it
    /// ([`FakeHost::draw`]).
    drawn: Option<egui::Context>,
    /// What that window has queued and no frame has drawn yet, as winit's state holds it
    /// for the host, which takes it as the window goes ([`FakeHost::unread`]).
    unread: egui::RawInput,
}

/// A window that is no window, for the choosers' parent: it has no handles.
pub(crate) struct NoWindow;

impl rwh::HasWindowHandle for NoWindow {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        Err(rwh::HandleError::Unavailable)
    }
}

impl rwh::HasDisplayHandle for NoWindow {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        Err(rwh::HandleError::Unavailable)
    }
}

impl Hosted {
    /// Shows `dialog`, asked at `place`, as the host makes it.
    pub(crate) fn show(
        &mut self,
        dialog: Box<dyn dialog_host::Dialog>,
        place: Option<settings::Position>,
    ) {
        // As the platform gives it, where the test names the platform.
        let given = self
            .os
            .map(|os| platform::dialog_host::form(dialog.form(os), os));
        let any = dialog.as_ref() as &dyn std::any::Any;
        if let Some(settings) = any.downcast_ref::<settings_dialog::Settings>() {
            self.settings.push((settings.clone(), place));
        }
        let form = given.or(self.form).unwrap_or(dialog_host::Form::Modeless);
        let focused = true;
        self.shown = Some(dialog_host::Shown { form, focused });
        self.dialog = Some(dialog);
        self.window = form
            .modal()
            .then(|| std::sync::Arc::new(NoWindow) as std::sync::Arc<dyn dialog_host::Parent>);
    }
}

#[derive(Clone, Default)]
pub(crate) struct FakeHost(pub(crate) std::rc::Rc<std::cell::RefCell<Hosted>>);

impl dialog_host::Dialogs for FakeHost {
    fn open(
        &mut self,
        dialog: Box<dyn dialog_host::Dialog>,
        place: Option<settings::Position>,
        main: &egui::Context,
    ) {
        // As the main window draws again when a window of the host's takes its focus.
        main.request_repaint();
        let mut hosted = self.0.borrow_mut();
        // As the host: asked while the one open closes, it opens once that has gone.
        if hosted.shown.is_some() && hosted.closing {
            hosted.queued = Some((dialog, place));
            return;
        }
        match &mut hosted.shown {
            // As the host: a modeless window comes to the front, with the focus.
            Some(shown) if shown.form == dialog_host::Form::Modeless => {
                shown.focused = true;
                hosted.fronted += 1;
            }
            Some(_) => {}
            None => hosted.show(dialog, place),
        }
    }

    fn shown(&self) -> Option<dialog_host::Shown> {
        let hosted = self.0.borrow();
        hosted.alert.or(hosted.shown)
    }

    fn alert_shown(&self) -> bool {
        self.0.borrow().alert.is_some()
    }

    fn raise(&mut self) {
        let mut hosted = self.0.borrow_mut();
        if let Some(alert) = &mut hosted.alert {
            alert.focused = true;
            hosted.alert_fronted += 1;
        } else if let Some(shown) = &mut hosted.shown
            && shown.form == dialog_host::Form::Modal
        {
            shown.focused = true;
        }
    }

    fn closed(&mut self) -> Option<dialog_host::Closed> {
        self.0.borrow_mut().closed.take()
    }

    fn outputs(&mut self) -> Vec<dialog_host::Output> {
        std::mem::take(&mut self.0.borrow_mut().outputs)
    }

    fn close(&mut self) {
        let mut hosted = self.0.borrow_mut();
        // As the host: an alert it draws closes first, dismissed, the dialog staying.
        if hosted.alert.take().is_some() {
            hosted.answer = Some(dialog_host::Answer::Dismissed);
        } else {
            hosted.closing = true;
        }
    }

    fn hand(&mut self, handed: dialog_host::Handed) {
        let mut hosted = self.0.borrow_mut();
        if let Some(dialog) = &mut hosted.dialog
            && dialog.hand(handed)
        {
            hosted.frames += 1;
        }
    }

    fn parent(&self) -> Option<std::sync::Arc<dyn dialog_host::Parent>> {
        self.0.borrow().window.clone()
    }

    fn open_jobs(
        &mut self,
        window: jobs::Window,
        place: Option<settings::Position>,
        _main: &egui::Context,
        focus: bool,
    ) {
        let mut hosted = self.0.borrow_mut();
        match &mut hosted.jobs {
            Some(shown) => {
                if focus {
                    shown.focused = true;
                    hosted.jobs_fronted += 1;
                }
                if let Some(open) = &mut hosted.jobs_window {
                    open.again(window, focus);
                }
            }
            None => {
                hosted.jobs_opened.push((place, focus));
                hosted.jobs_shown = window.jobs().to_vec();
                hosted.jobs_window = Some(window);
                let form = dialog_host::Form::Modeless;
                hosted.jobs = Some(dialog_host::Shown {
                    form,
                    focused: focus,
                });
            }
        }
    }

    fn jobs_shown(&self) -> Option<dialog_host::Shown> {
        self.0.borrow().jobs
    }

    fn set_jobs(&mut self, jobs: Vec<apertrust_ui::components::Job>) {
        let mut hosted = self.0.borrow_mut();
        if hosted.jobs.is_some() {
            if let Some(open) = &mut hosted.jobs_window {
                open.set(jobs.clone());
            }
            hosted.jobs_shown = jobs;
        }
    }

    fn jobs_menu(&mut self, job: u64, request: apertrust_ui::popup::Request) {
        let mut hosted = self.0.borrow_mut();
        if hosted.jobs.is_some()
            && let Some(open) = &mut hosted.jobs_window
        {
            open.open_menu(job, request);
        }
    }

    fn close_jobs(&mut self) {
        self.0.borrow_mut().jobs_closing = true;
    }

    /// The log window is drawn in its own tests (`log_window::tests`); the host counts it.
    fn open_log(
        &mut self,
        _: log_window::Window,
        _: Option<settings::Position>,
        _: &egui::Context,
    ) {
        self.0.borrow_mut().logs += 1;
    }

    fn log_shown(&self) -> Option<dialog_host::Shown> {
        None
    }

    fn close_log(&mut self) {}

    fn ask(
        &mut self,
        request: &apertrust_ui::alert::Request,
        _main: &egui::Context,
    ) -> dialog_host::Ask {
        let mut hosted = self.0.borrow_mut();
        match hosted.alert_result {
            Some(result) => result,
            None if hosted.native_alerts => {
                hosted.alerts.push(request.clone());
                if hosted.drawn_alerts {
                    let (form, focused) = (dialog_host::Form::Modal, true);
                    hosted.alert = Some(dialog_host::Shown { form, focused });
                }
                dialog_host::Ask::Shown
            }
            None => dialog_host::Ask::NoAlerts,
        }
    }

    fn answer(&mut self) -> Option<dialog_host::Answer> {
        self.0.borrow_mut().answer.take()
    }
}

impl FakeHost {
    /// A host that shows each dialog in the form `os` gives it.
    pub(crate) fn on(os: OperatingSystem) -> FakeHost {
        let host = FakeHost::default();
        host.0.borrow_mut().os = Some(os);
        host
    }

    /// A host that shows its dialogs as sheets.
    pub(crate) fn sheets() -> FakeHost {
        let host = FakeHost::default();
        host.0.borrow_mut().form = Some(dialog_host::Form::Sheet);
        host
    }

    /// The dialog goes, as the host closes it after a callback, a sheet once AppKit has
    /// animated it away, settling it where it is drawn with what its window holds unread
    /// ([`dialog_host::settle`]) and telling it so, the focus going back to `opener`; a
    /// dialog asked meanwhile then opens.
    pub(crate) fn gone(&self, opener: Option<egui::Id>) {
        let mut hosted = self.0.borrow_mut();
        let drawn = hosted.drawn.take();
        let unread = std::mem::take(&mut hosted.unread);
        if let Some(mut dialog) = hosted.dialog.take() {
            if let Some(ctx) = drawn {
                let settled = dialog_host::settle(&ctx, dialog.as_mut(), unread);
                hosted.outputs.extend(settled);
            }
            dialog.closing();
        }
        hosted.shown = None;
        hosted.window = None;
        hosted.closing = false;
        hosted.closed = Some(dialog_host::Closed { opener });
        if let Some((dialog, place)) = hosted.queued.take() {
            hosted.show(dialog, place);
        }
    }

    /// `input` reaches the dialog's window and waits for its next frame, as winit queues it
    /// for the host: what a test queued for its window's next frame, taken from it.
    pub(crate) fn unread(&self, input: egui::RawInput) {
        self.0.borrow_mut().unread.append(input);
    }

    /// The dialog open drawn in a window of its own on `os`, as the host draws it: what each
    /// frame asks goes to the app as the host's outputs, and it is settled as it goes
    /// ([`FakeHost::gone`]).
    pub(crate) fn draw(&self, os: OperatingSystem) -> egui_kittest::Harness<'static> {
        let host = self.clone();
        let mut harness = apertrust_ui::testing::harness()
            .with_size(egui::vec2(1000.0, 760.0))
            .with_os(os)
            .with_context_setup(|ctx| {
                apertrust_ui::install(ctx, apertrust_ui::Theme::default());
            })
            .build_ui(move |ui| {
                let mut hosted = host.0.borrow_mut();
                let Hosted {
                    dialog,
                    outputs,
                    closing,
                    ..
                } = &mut *hosted;
                if let Some(dialog) = dialog {
                    let drawn = dialog_host::draw(ui, dialog.as_mut());
                    outputs.extend(drawn.outputs);
                    // Asked to close, by its keys or its content, the host closes it.
                    *closing |= drawn.close;
                    // The keys it left alone reach the app as the host hands them over.
                    outputs.extend(drawn.unread.map(dialog_host::Output::Keys));
                }
            });
        self.0.borrow_mut().drawn = Some(harness.ctx.clone());
        harness.run();
        harness
    }

    /// The dialog's window takes the focus, or gives it to the main window.
    pub(crate) fn focus(&self, focused: bool) {
        if let Some(shown) = &mut self.0.borrow_mut().shown {
            shown.focused = focused;
        }
    }
}
