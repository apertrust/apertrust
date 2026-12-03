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
            |ui, inside: &mut Inside| inside.draw(ui.ctx(), below(ui.ctx())),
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
            |ui, inside: &mut Inside| inside.draw(ui.ctx(), below(ui.ctx())),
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
