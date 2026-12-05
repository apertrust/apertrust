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

use apertrust_ui::Theme;
use apertrust_ui::testing::harness;
use eframe::egui::os::OperatingSystem;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use apertrust_ui::components::{JobMessage, JobPhase};

use super::*;
use crate::dialog_host::{Asks, Keys, Look};
use eframe::egui::accesskit::Role;

/// A dialog that shows a line and asks for what it is given, once.
#[derive(Debug)]
struct Plain {
    id: &'static str,
    asks: Vec<Output>,
}

impl Plain {
    fn new(id: &'static str) -> Box<Plain> {
        Box::new(Plain {
            id,
            asks: Vec::new(),
        })
    }
}

impl Dialog for Plain {
    fn id(&self) -> &'static str {
        self.id
    }
    fn title(&self, _: &egui::Context) -> String {
        self.id.to_owned()
    }
    fn form(&self, _: OperatingSystem) -> Form {
        Form::Modal
    }
    fn look(&self, t: &apertrust_ui::Theme) -> Look {
        Look::spaced(t)
    }
    fn keys(&self, _: OperatingSystem) -> Keys {
        Keys::ALL
    }
    fn show(&mut self, ui: &mut egui::Ui) -> Asks {
        ui.label(self.id);
        Asks {
            outputs: std::mem::take(&mut self.asks),
            ..Asks::default()
        }
    }
}

/// A dialog laid out at least this large, as Settings' is wider than a tablet in portrait
/// and taller than one in landscape.
#[derive(Debug)]
struct Large(egui::Vec2);

impl Dialog for Large {
    fn id(&self) -> &'static str {
        "large"
    }
    fn title(&self, _: &egui::Context) -> String {
        "large".to_owned()
    }
    fn form(&self, _: OperatingSystem) -> Form {
        Form::Modal
    }
    fn look(&self, t: &apertrust_ui::Theme) -> Look {
        Look::spaced(t)
    }
    fn keys(&self, _: OperatingSystem) -> Keys {
        Keys::ALL
    }
    fn show(&mut self, ui: &mut egui::Ui) -> Asks {
        ui.set_min_size(self.0);
        ui.label("large");
        Asks::default()
    }
}

/// The Toolbar's height in the windows the tests draw, which the cards are drawn below.
const TOOLBAR: f32 = 64.0;

/// The window of `ctx` below its Toolbar.
fn below(ctx: &egui::Context) -> egui::Rect {
    let mut below = ctx.content_rect();
    below.min.y += TOOLBAR;
    below
}

/// The main window as Android has it, the cards drawn over it below its Toolbar each frame.
fn window() -> Harness<'static, Inside> {
    window_of(egui::vec2(800.0, 600.0))
}

fn window_of(size: egui::Vec2) -> Harness<'static, Inside> {
    harness()
        .with_size(size)
        .with_os(OperatingSystem::Android)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, inside: &mut Inside| inside.draw(ui.ctx(), below(ui.ctx()), None),
            Inside::default(),
        )
}

fn open(harness: &mut Harness<'static, Inside>, dialog: Box<dyn Dialog>) {
    let ctx = harness.ctx.clone();
    harness.state_mut().open(dialog, None, &ctx);
    harness.run();
}

fn shown_id(harness: &Harness<'static, Inside>) -> Option<&'static str> {
    harness.state().open[DIALOG]
        .as_ref()
        .map(|open| open.dialog.id())
}

#[test]
fn an_alert_over_a_dialog_takes_escape_and_the_dialog_stays() {
    let mut harness = window();
    open(&mut harness, Plain::new("settings"));
    let request = alert::Request::new("Discard?", "The history goes.")
        .button("Discard", alert::Role::Destructive)
        .button("Cancel", alert::Role::Cancel);
    let ctx = harness.ctx.clone();
    assert_eq!(harness.state_mut().ask(&request, &ctx), Ask::Shown);
    harness.run();
    assert!(harness.state().alert_shown());

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().alert_shown());
    assert_eq!(harness.state_mut().answer(), Some(Answer::Pressed(1)));
    assert_eq!(shown_id(&harness), Some("settings"));

    // With the alert gone, Escape is the dialog's.
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(shown_id(&harness), None);
}

#[test]
fn a_second_dialog_is_refused_while_one_is_open() {
    let mut harness = window();
    open(&mut harness, Plain::new("settings"));
    open(&mut harness, Plain::new("export"));
    assert_eq!(shown_id(&harness), Some("settings"));
    let ctx = harness.ctx.clone();
    let alert = alert::Request::new("One", "").button("OK", alert::Role::Default);
    assert_eq!(harness.state_mut().ask(&alert, &ctx), Ask::Shown);
    assert_eq!(harness.state_mut().ask(&alert, &ctx), Ask::Busy);
}

#[test]
fn a_dialog_closes_the_log_and_is_the_card_on_top() {
    let mut harness = window();
    let ctx = harness.ctx.clone();
    harness.state_mut().put(LOG, Plain::new("log"), &ctx);
    harness.run();
    open(&mut harness, Plain::new("settings"));
    assert!(harness.state().log_shown().is_none());
    assert_eq!(shown_id(&harness), Some("settings"));

    // The keys are the dialog's: Escape closes it.
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(shown_id(&harness), None);
}

#[test]
fn a_close_gives_the_focus_back_to_what_had_it() {
    let mut harness = window();
    let field = egui::Id::unique("a field of the main window");
    harness.ctx.memory_mut(|m| m.request_focus(field));
    open(&mut harness, Plain::new("settings"));
    harness.state_mut().close();
    assert_eq!(
        harness.state_mut().closed(),
        Some(Closed {
            opener: Some(field)
        })
    );
    assert_eq!(harness.state_mut().closed(), None);
}

#[test]
fn what_a_card_asks_comes_through_in_order() {
    let mut harness = window();
    let mut dialog = Plain::new("settings");
    dialog.asks = vec![Output::Restart];
    open(&mut harness, dialog);
    assert_eq!(harness.state_mut().outputs(), [Output::Restart]);
    assert!(harness.state_mut().outputs().is_empty());
}

/// Asserts that the dialog's card, as drawn, lies within the window below the Toolbar, 24
/// points round it: the corner its content starts at, and its close, at its frame's other
/// top end. The content itself runs past it, scrolling.
fn card_inside(harness: &Harness<'static, Inside>) {
    let corner = harness
        .get_by_role_and_label(Role::Dialog, "large")
        .rect()
        .min;
    let close = harness.get_by_role_and_label(Role::Button, "Close").rect();
    let room = below(&harness.ctx).shrink(24.0);
    assert!(room.contains(corner), "{corner:?} is past {room:?}");
    assert!(room.contains_rect(close), "{close:?} is past {room:?}");
}

#[test]
fn a_dialog_wider_than_the_window_stays_inside_it() {
    let mut harness = window_of(egui::vec2(600.0, 900.0));
    open(&mut harness, Box::new(Large(egui::vec2(960.0, 0.0))));
    card_inside(&harness);
}

#[test]
fn a_dialog_taller_than_the_window_stays_inside_it() {
    let mut harness = window_of(egui::vec2(900.0, 600.0));
    open(&mut harness, Box::new(Large(egui::vec2(0.0, 900.0))));
    card_inside(&harness);
}

/// Decision 114: a dialog smaller than the room is centred in the window below the
/// Toolbar, at its content's size, its title and close in the host's frame at its top on
/// the Mac too.
#[test]
fn a_dialog_is_centred_below_the_toolbar_at_its_size_with_its_frame() {
    let mut harness = harness()
        .with_size(egui::vec2(800.0, 600.0))
        .with_os(OperatingSystem::Mac)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, inside: &mut Inside| inside.draw(ui.ctx(), below(ui.ctx()), None),
            Inside::default(),
        );
    open(&mut harness, Box::new(Large(egui::vec2(300.0, 200.0))));
    let card = harness.get_by_role_and_label(Role::Dialog, "large").rect();
    let centre = below(&harness.ctx).center();
    assert!((card.center() - centre).length() < 1.0, "{card:?}");
    assert!(card.width() < 400.0 && card.height() < 300.0, "{card:?}");
    harness.get_by_role_and_label(Role::Button, "Close").click();
    harness.run();
    assert_eq!(shown_id(&harness), None);
}

/// A press on the scrim, beside the card, reaches nothing under it and closes nothing.
#[test]
fn a_press_on_the_scrim_closes_nothing() {
    let mut harness = window();
    open(&mut harness, Plain::new("settings"));
    let corner = below(&harness.ctx).min + egui::vec2(4.0, 4.0);
    harness.event(egui::Event::PointerMoved(corner));
    harness.event(egui::Event::PointerButton {
        pos: corner,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos: corner,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert_eq!(shown_id(&harness), Some("settings"));
}

/// The main window as Android has it, with a button under the cards where the photo would
/// be, below its centre, counting its presses; drawn every half second.
struct Main {
    inside: Inside,
    pressed: usize,
}

/// Where the Toolbar's jobs spinner stands in [`with_photo`]'s window.
const SPINNER: egui::Rect = egui::Rect {
    min: egui::pos2(560.0, 10.0),
    max: egui::pos2(604.0, 54.0),
};

fn with_photo() -> Harness<'static, Main> {
    harness()
        .with_size(egui::vec2(800.0, 600.0))
        .with_os(OperatingSystem::Android)
        .with_step_dt(0.5)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, main: &mut Main| {
                let photo = egui::Rect::from_center_size(
                    below(ui.ctx()).center() + egui::vec2(0.0, 150.0),
                    egui::vec2(120.0, 40.0),
                );
                if ui.put(photo, egui::Button::new("photo")).clicked() {
                    main.pressed += 1;
                }
                main.inside.draw(ui.ctx(), below(ui.ctx()), Some(SPINNER));
            },
            Main {
                inside: Inside::default(),
                pressed: 0,
            },
        )
}

/// Job 1, in `phase`.
fn job_in(phase: JobPhase) -> Job {
    Job::new(1, phase, JobMessage::new("job-thumbnails"))
}

/// Opens the jobs card with job 1 running, as it opens by itself: no key asked for it, so
/// it leaves the focus where it is.
fn open_jobs(harness: &mut Harness<'static, Main>) {
    let ctx = harness.ctx.clone();
    let window = jobs::Window::new(vec![job_in(JobPhase::Running)]);
    harness
        .state_mut()
        .inside
        .open_jobs(window, None, &ctx, false);
    harness.run();
}

/// Decision 94: the jobs card hangs under the jobs spinner, its end on the spinner's, with
/// no scrim: a press on the photo beside it reaches the photo and leaves it open, and it is
/// modeless, opened by itself leaving the focus where it is, and holds none of the main
/// window's actions.
#[test]
fn the_jobs_card_hangs_under_the_spinner_modal_to_nothing() {
    let mut harness = with_photo();
    harness.run();
    harness.get_by_label("photo").focus();
    harness.run();
    open_jobs(&mut harness);
    let card = harness.get_by_role_and_label(Role::Dialog, "Jobs").rect();
    let below = below(&harness.ctx);
    assert!(
        card.top() >= below.top() && card.top() - below.top() < 8.0,
        "{card:?}"
    );
    assert!((card.right() - SPINNER.right()).abs() < 1.0, "{card:?}");
    let shown = harness.state().inside.jobs_shown().expect("open");
    assert_eq!(shown.form, Form::Modeless);
    assert!(!shown.focused);
    assert!(harness.get_by_label("photo").is_focused());

    harness.get_by_label("photo").click();
    harness.run();
    assert_eq!(harness.state().pressed, 1);
    assert!(harness.state().inside.jobs_shown().is_some());
    assert_eq!(harness.state().inside.top(), None);
}

/// A jobs card as wide as the room hangs across it, though the room's start plus its
/// width rounds a float's step past its end.
#[test]
fn a_jobs_card_as_wide_as_the_room_hangs_across_it() {
    // The room, 24 points in, from 1284.9833 to 3808.7747.
    let below = egui::Rect::from_x_y_ranges(1260.9833..=3832.7747, 0.0..=800.0);
    let room = task::inset(below, egui::Vec2::ZERO);
    assert!(room.left() + room.width() > room.right(), "{room:?}");
    let panel = hung(
        below,
        None,
        Some(egui::vec2(4000.0, 100.0)),
        &Theme::default(),
    );
    assert!(
        (panel.left() - room.left()).abs() < 0.01,
        "{panel:?} in {room:?}"
    );
    assert!(
        (panel.right() - room.right()).abs() < 0.01,
        "{panel:?} in {room:?}"
    );
}

/// A dialog opening over the jobs card leaves it open, over the dialog's scrim, the
/// dialog taking the keys; an alert is drawn over both.
#[test]
fn a_dialog_leaves_the_jobs_card_open_and_takes_the_keys() {
    let mut harness = with_photo();
    open_jobs(&mut harness);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .inside
        .open(Plain::new("settings"), None, &ctx);
    harness.run();
    assert!(harness.state().inside.jobs_shown().is_some());
    let order = |harness: &Harness<'static, Main>| {
        harness.ctx.memory(|m| {
            let layers: Vec<egui::Id> = m.layer_ids().map(|layer| layer.id).collect();
            let at = |id| layers.iter().position(|layer| *layer == id);
            (at(jobs_area_id()), at(area_id()))
        })
    };
    let (jobs, modal) = order(&harness);
    assert!(jobs > modal, "{jobs:?} {modal:?}");
    let alert = alert::Request::new("Discard?", "The history goes.")
        .button("Discard", alert::Role::Destructive)
        .button("Cancel", alert::Role::Cancel);
    assert_eq!(harness.state_mut().inside.ask(&alert, &ctx), Ask::Shown);
    harness.run();
    let (jobs, modal) = order(&harness);
    assert!(jobs < modal, "{jobs:?} {modal:?}");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().inside.alert_shown());
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().inside.top(), None);
    assert!(harness.state().inside.jobs_shown().is_some());
}

/// A jobs card that opened itself for job 1 closes about two seconds after it ends well,
/// though the photo beside it was pressed and typed at and the pointer rests on the photo:
/// only a press on its card touches it, which keeps it open.
#[test]
fn a_jobs_card_that_opened_itself_closes_though_the_photo_beside_it_is_used() {
    for on_card in [false, true] {
        let mut harness = with_photo();
        let ctx = harness.ctx.clone();
        let window = jobs::Window::new(vec![job_in(JobPhase::Running)]).opened_for(vec![1]);
        harness
            .state_mut()
            .inside
            .open_jobs(window, None, &ctx, false);
        harness.run();
        if on_card {
            let card = harness.get_by_role_and_label(Role::Dialog, "Jobs").rect();
            harness.hover_at(card.right_bottom() - egui::vec2(4.0, 4.0));
            let events = &mut harness.input_mut().events;
            for pressed in [true, false] {
                events.push(egui::Event::PointerButton {
                    pos: card.right_bottom() - egui::vec2(4.0, 4.0),
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
        } else {
            harness.get_by_label("photo").click();
            harness.step();
            harness.key_press(egui::Key::A);
        }
        harness.step();
        let photo = harness.get_by_label("photo").rect().center();
        harness.hover_at(photo);
        harness
            .state_mut()
            .inside
            .set_jobs(vec![job_in(JobPhase::Finished)]);
        harness.run_steps(10);
        let open = harness.state().inside.jobs_shown().is_some();
        assert_eq!(open, on_card, "{on_card}");
        assert_eq!(harness.state().pressed, usize::from(!on_card));
    }
}
