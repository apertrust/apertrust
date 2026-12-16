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

//! The View through the app's frame (decision 107, rule 6): Esc, Select's key, turns the
//! one on off.

use apertrust_engine::session::ViewRef;
use apertrust_plugin::Checkerboard;
use apertrust_ui::{Theme, set_theme};

use super::*;
use crate::tool_views::checkerboard;

/// The bench with the photo open and live, the Tone equalizer's View `zones` on where
/// `zones` says, what the app sent so far looked at.
fn viewing(zones: bool) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|t| t.tool == "tone_equalizer");
    values.tools[at.expect("the Tone equalizer among the tools")].view = zones.then_some("zones");
    harness.state().queue(Event::Values(values));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// Esc sends `ShowView(None)` while a view is on, and nothing of a view while none is.
#[test]
fn esc_turns_the_view_on_off() {
    for zones in [true, false] {
        let mut harness = viewing(zones);
        harness.key_press(Key::Escape);
        harness.run();
        let views: Vec<Command> = (harness.state().commands().into_iter())
            .filter(|command| matches!(command, Command::ShowView(_)))
            .collect();
        let expected = if zones {
            vec![Command::ShowView(None)]
        } else {
            Vec::new()
        };
        assert_eq!(views, expected, "zones on: {zones}");
    }
}

/// The bench with Colour balance's View `shadows` turned on through the app, as its eye
/// does, and the session reporting it on; what the app sent so far looked at.
fn eye_on() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|t| t.tool == "colour_balance");
    values.tools[at.expect("Colour balance among the tools")].view = Some("shadows");
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .at_frame_end(move |app| app.show_view("colour_balance", Some("shadows"), &ctx));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The views the app sent on since the test last looked.
fn views_sent(harness: &mut Harness<'_, Bench>) -> Vec<ViewRef> {
    (harness.state_mut().take_commands().into_iter())
        .filter_map(|command| {
            let Command::ShowView(view) = command else {
                return None;
            };
            view
        })
        .collect()
}

/// The checkerboards the app sent with the view on since the test last looked.
fn checkerboards_sent(harness: &mut Harness<'_, Bench>) -> Vec<Checkerboard> {
    (views_sent(harness).into_iter())
        .map(|view| view.checkerboard)
        .collect()
}

/// A theme whose checkerboard differs from the default's.
fn another_checkerboard() -> Theme {
    let mut look = Theme::default();
    look.colors.checkerboard_light = egui::Color32::from_rgb(10, 20, 30);
    look
}

/// A change of theme or of the screen's scale while an eye is on sends the view again
/// with the new checkerboard; a frame with no change sends nothing.
#[test]
fn the_view_on_follows_the_checkerboard() {
    let mut harness = eye_on();
    harness.run();
    assert_eq!(checkerboards_sent(&mut harness), Vec::new(), "no change");

    let ctx = harness.ctx.clone();
    set_theme(&ctx, another_checkerboard());
    harness.run();
    let after_theme = checkerboards_sent(&mut harness);
    assert_eq!(after_theme.len(), 1, "the theme's change");
    assert_eq!(after_theme[0].light, [10, 20, 30]);

    harness.run();
    assert_eq!(
        checkerboards_sent(&mut harness),
        Vec::new(),
        "no change again"
    );

    let before = checkerboard(&ctx).size;
    ctx.options_mut(|o| o.zoom_factor = 2.0);
    harness.run();
    let after_scale = checkerboards_sent(&mut harness);
    assert_eq!(after_scale.len(), 1, "the scale's change");
    assert_eq!(after_scale[0].size, before * 2);
}

/// Esc turns the view off; a change of theme before the session reports it off sends no
/// view on again.
#[test]
fn a_checkerboard_change_after_esc_sends_no_view_on() {
    let mut harness = eye_on();
    harness.key_press(Key::Escape);
    harness.run();
    let ctx = harness.ctx.clone();
    set_theme(&ctx, another_checkerboard());
    harness.run();
    let views: Vec<Command> = (harness.state_mut().take_commands().into_iter())
        .filter(|command| matches!(command, Command::ShowView(_)))
        .collect();
    assert_eq!(views, vec![Command::ShowView(None)]);
}

/// An eye pressed while another is on and reported, a change of theme before the session
/// reports the switch sends the eye pressed again, never the one the mirror still shows.
#[test]
fn a_checkerboard_change_before_an_eye_switch_is_reported_sends_the_new_eye() {
    let mut harness = eye_on();
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .at_frame_end(move |app| app.show_view("colour_balance", Some("highlights"), &ctx));
    harness.run();
    harness.state_mut().forget_sent();
    let ctx = harness.ctx.clone();
    set_theme(&ctx, another_checkerboard());
    harness.run();
    let views = views_sent(&mut harness);
    let eyes: Vec<_> = views.iter().map(|view| view.view.as_str()).collect();
    assert_eq!(eyes, ["highlights"], "the mirror still shows shadows");
    assert_eq!(views[0].checkerboard.light, [10, 20, 30]);
}

/// Another photo asked for while an eye is on and the session's values are still the
/// photo left's: a change of theme sends no view, since the new photo would take it.
#[test]
fn a_checkerboard_change_while_another_photo_opens_sends_no_view() {
    let mut harness = eye_on();
    harness
        .state_mut()
        .mirror
        .opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    harness.run();
    harness.state_mut().forget_sent();
    let ctx = harness.ctx.clone();
    set_theme(&ctx, another_checkerboard());
    harness.run();
    assert_eq!(views_sent(&mut harness), Vec::new());
}
