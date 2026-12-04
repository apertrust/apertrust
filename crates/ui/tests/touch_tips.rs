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

//! A finger's long press and tap in Touch mode (decision 94; `docs/gui.md`, Touch mode's
//! gestures and Touch mode's tooltips): a long press opens a control's menu where it has
//! one, else shows its tooltip, held above the finger until the next touch; a tap on a
//! disabled control shows its tooltip, its reason first, and does nothing else. Standard
//! keeps egui's own.

use apertrust_ui::components::{
    CaptionTips, CellAction, CellRating, ColourLabels, PhotoCaption, SliderAction, SliderRow,
    Toolbar, ToolbarAction, ToolbarButton, ToolbarEntry, ViewerBar, ViewerBarAction, Zoom,
    context_menu,
};
use apertrust_ui::popup::{Entry, Item};
use apertrust_ui::testing::{harness, long_press, tap, touch};
use apertrust_ui::{Icon, Mode, Theme, Tip as _};
use egui::accesskit::Role;
use egui::{Pos2, Rect, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// What the controls reported.
#[derive(Default)]
struct Pressed {
    clicked: usize,
    chosen: Vec<String>,
}

/// Three controls in `mode`, side by side: Plain, with a tooltip and no menu; Menu, with a
/// tooltip and a context menu; Off, disabled, with a tooltip and its reason.
fn controls(mode: Mode) -> Harness<'static, Pressed> {
    harness()
        .with_size(vec2(400.0, 200.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, mode);
        })
        .build_ui_state(
            |ui, pressed: &mut Pressed| {
                let at = |x: f32| Rect::from_min_size(pos2(x, 120.0), vec2(80.0, 44.0));
                let plain = ui.put(at(20.0), egui::Button::new("Plain"));
                if plain.tip("What Plain does").clicked() {
                    pressed.clicked += 1;
                }
                let menu = ui.put(at(150.0), egui::Button::new("Menu"));
                let menu = menu.tip("What Menu does");
                let chosen = context_menu(ui, &menu, "Menu's menu", || {
                    vec![Entry::Item(Item::new("one", "One"))]
                });
                pressed.chosen.extend(chosen);
                let off =
                    ui.add_enabled_ui(false, |ui| ui.put(at(280.0), egui::Button::new("Off")));
                let off = off
                    .inner
                    .tip("What Off does")
                    .disabled_tip("Why Off is off");
                if off.clicked() {
                    pressed.clicked += 1;
                }
            },
            Pressed::default(),
        )
}

fn centre(harness: &Harness<'_, Pressed>, name: &str) -> Pos2 {
    harness
        .get_by_role_and_label(Role::Button, name)
        .rect()
        .center()
}

/// The tooltip's words where shown, by their rectangle.
fn shown(harness: &Harness<'_, Pressed>, words: &str) -> Option<Rect> {
    let label = harness.query_by_role_and_label(Role::Label, words)?;
    Some(label.rect())
}

/// A long press on a control with no menu holds its tooltip above the finger, after the
/// finger lifts too, until the next touch; it clicks nothing.
#[test]
fn a_long_press_holds_the_tooltip_above_the_finger_until_the_next_touch() {
    let mut harness = controls(Mode::Touch);
    harness.run();
    let at = centre(&harness, "Plain");
    long_press(&mut harness, at);
    let tip = shown(&harness, "What Plain does").expect("shown on the long press");
    assert!(tip.bottom() < at.y, "above the finger: {tip:?} {at:?}");
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    assert!(
        shown(&harness, "What Plain does").is_some(),
        "kept after lifting"
    );
    assert_eq!(harness.state().clicked, 0);
    touch(&mut harness, TouchPhase::Start, pos2(200.0, 20.0));
    harness.run();
    assert!(
        shown(&harness, "What Plain does").is_none(),
        "the next touch"
    );
}

/// A long press on a control with a context menu opens the menu, as a right-click does,
/// and shows no tooltip.
#[test]
fn a_long_press_on_a_control_with_a_menu_opens_it_and_no_tooltip() {
    let mut harness = controls(Mode::Touch);
    harness.run();
    let at = centre(&harness, "Menu");
    long_press(&mut harness, at);
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Menu's menu")
            .is_some()
    );
    assert!(shown(&harness, "What Menu does").is_none());
}

/// A tap on a disabled control shows its tooltip for its disabled state, its reason, above
/// the finger, and clicks nothing; a tap on an enabled one shows none.
#[test]
fn a_tap_on_a_disabled_control_shows_its_reason_alone() {
    let mut harness = controls(Mode::Touch);
    harness.run();
    let off = centre(&harness, "Off");
    tap(&mut harness, off);
    let tip = shown(&harness, "Why Off is off").expect("shown on the tap");
    assert!(tip.bottom() < off.y);
    assert!(
        shown(&harness, "What Off does").is_none(),
        "its reason's alone"
    );
    let plain = centre(&harness, "Plain");
    tap(&mut harness, plain);
    assert_eq!(harness.state().clicked, 1, "Plain's click");
    assert!(
        shown(&harness, "Why Off is off").is_none(),
        "the next touch"
    );
    assert!(shown(&harness, "What Plain does").is_none());
}

/// Standard is egui's: a long press is a right-click, opening a menu where there is one,
/// and nothing holds a tooltip once the finger lifts.
#[test]
fn standard_holds_no_tooltip() {
    let mut harness = controls(Mode::Standard);
    harness.run();
    let at = centre(&harness, "Plain");
    long_press(&mut harness, at);
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    assert!(shown(&harness, "What Plain does").is_none());
    let at = centre(&harness, "Menu");
    long_press(&mut harness, at);
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Menu's menu")
            .is_some()
    );
}

/// A disabled Toolbar item says why first: a tap shows its reason, then its name, under
/// the finger at the window's top, and runs nothing.
#[test]
fn a_tap_on_a_disabled_toolbar_item_shows_why_then_its_name() {
    let mut harness = harness()
        .with_size(vec2(600.0, 200.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, ran: &mut Vec<ToolbarAction>| {
                let import = ToolbarButton::new("import", Icon::Import, "Import…")
                    .label("Import")
                    .enabled(false)
                    .why(Some("Close the open dialog first".to_owned()));
                let action = Toolbar::new()
                    .entries(vec![ToolbarEntry::Button(import)])
                    .labels(true)
                    .show(ui);
                ran.extend(action);
            },
            Vec::new(),
        );
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Button, "Import…")
        .rect()
        .center();
    tap(&mut harness, at);
    let tip = harness.get_by_role_and_label(Role::Label, "Close the open dialog first\nImport…");
    // Under the finger, the window's top leaving no room above.
    assert!(tip.rect().top() > at.y, "{:?} {at:?}", tip.rect());
    assert!(harness.state().is_empty(), "{:?}", harness.state());
}

/// The viewer bar's layer button, drawn disabled while there are no layers, shows its
/// tooltip on a tap and runs nothing, as a control egui disables does.
#[test]
fn a_tap_on_the_disabled_layer_button_shows_its_tooltip() {
    let mut harness = harness()
        .with_size(vec2(760.0, 200.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, ran: &mut Vec<ViewerBarAction>| {
                ui.add_space(120.0);
                let action = ViewerBar::new("Image", Zoom::Fit)
                    .zoom_enabled(true)
                    .show(ui);
                ran.extend(action);
            },
            Vec::new(),
        );
    harness.run();
    let layer = |label: Option<String>| label.is_some_and(|l| l.contains("Change layer"));
    let at = harness
        .get_by(|node| node.role() == Role::Button && layer(node.label()))
        .rect()
        .center();
    tap(&mut harness, at);
    let tip = harness
        .get_by(|node| node.role() == Role::Label && layer(node.value()))
        .rect();
    assert!(tip.bottom() < at.y, "above the finger: {tip:?} {at:?}");
    assert!(harness.state().is_empty(), "{:?}", harness.state());
}

/// Whether a tooltip is shown: an area on egui's tooltip layer.
fn tip_shown<State>(harness: &Harness<'_, State>) -> bool {
    let layers = harness.ctx.memory(|m| m.areas().visible_layer_ids());
    layers
        .iter()
        .any(|layer| layer.order == egui::Order::Tooltip)
}

/// A tap on a star over the photo's caption, which has a tooltip of its own, sets the
/// rating and holds no tooltip: a tap shows one only on a disabled control.
#[test]
fn a_tap_on_a_star_over_the_caption_holds_no_tooltip() {
    let mut harness = harness()
        .with_size(vec2(600.0, 200.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, action: &mut Option<CellAction>| {
                let tips = CaptionTips::plain(ui.ctx());
                let rating = CellRating {
                    stars: 1,
                    rejected: false,
                    labels: ColourLabels::of([]),
                };
                let line = Rect::from_min_size(pos2(0.0, 120.0), vec2(600.0, 44.0));
                let shown = PhotoCaption::new("IMG_2041.ARW")
                    .rating(Some(rating))
                    .tips(&tips)
                    .show(ui, line);
                if shown.action.is_some() {
                    *action = shown.action;
                }
            },
            None,
        );
    harness.run();
    let star = harness
        .get_by_role_and_label(Role::RadioButton, "3 stars")
        .rect()
        .center();
    tap(&mut harness, star);
    assert_eq!(*harness.state(), Some(CellAction::Rate(3)));
    assert!(!tip_shown(&harness));
}

/// A tap on a slider's track, which a finger does not press, leaves the value and holds no
/// tooltip; a long press there holds it.
#[test]
fn a_tap_on_a_slider_s_track_holds_no_tooltip() {
    let mut harness = harness()
        .with_size(vec2(400.0, 200.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, last: &mut Option<SliderAction>| {
                ui.add_space(100.0);
                let action = SliderRow::new("Exposure", 0.0, -4.0..=4.0)
                    .promise("Brightens or darkens the photo")
                    .show(ui);
                *last = action.or(*last);
            },
            None,
        );
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect()
        .center();
    tap(&mut harness, at);
    assert_eq!(*harness.state(), None);
    assert!(!tip_shown(&harness), "a tap");
    long_press(&mut harness, at);
    assert!(tip_shown(&harness), "a long press");
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
}
