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

use super::*;
use crate::dialog_host::{Asks, Keys, Look};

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

/// The main window as Android has it, the cards drawn over it each frame.
fn window() -> Harness<'static, Inside> {
    window_of(egui::vec2(800.0, 600.0))
}

fn window_of(size: egui::Vec2) -> Harness<'static, Inside> {
    harness()
        .with_size(size)
        .with_os(OperatingSystem::Android)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, inside: &mut Inside| inside.draw(ui.ctx()),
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

/// Asserts that the dialog's card lies within the window.
fn card_inside(harness: &Harness<'static, Inside>) {
    let card = harness
        .ctx
        .memory(|m| m.area_rect(card_id(DIALOG)))
        .expect("the card is drawn");
    assert!(
        harness.ctx.content_rect().contains_rect(card),
        "{card:?} is past the window's edge"
    );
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
