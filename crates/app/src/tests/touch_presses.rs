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

//! A finger's long press and tap in Touch mode, through the app's frame (decision 94;
//! `docs/gui.md`, Touch mode's gestures and Touch mode's tooltips): a long press opens the
//! place's context menu where it has one, the photo's and a thumbnail's, else shows the
//! control's tooltip, held above the finger until the next touch; a tap on a disabled
//! Toolbar item shows its tooltip and sends nothing.

use apertrust_ui::Mode;
use apertrust_ui::testing::{long_press, tap, touch};
use egui::TouchPhase;

use super::*;

/// The bench in Touch mode.
fn touch_bench() -> Harness<'static, Bench> {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    bench_with(OperatingSystem::Nix, &settings)
}

/// A long press at `at`, the finger then lifted.
fn long_press_lifted(harness: &mut Harness<'_, Bench>, at: egui::Pos2) {
    long_press(harness, at);
    touch(harness, TouchPhase::End, at);
    harness.run();
}

fn menu_open(harness: &Harness<'_, Bench>, name: &str) -> bool {
    harness.query_by_role_and_label(Role::Menu, name).is_some()
}

/// Where the words `text` were drawn as a tooltip's, if they were.
fn tip_at(harness: &Harness<'_, Bench>, text: &str) -> Option<egui::Rect> {
    let label = harness.query_by_role_and_label(Role::Label, text)?;
    Some(label.rect())
}

/// Whether a tooltip is shown: an area on egui's tooltip layer.
fn tip_shown(harness: &Harness<'_, Bench>) -> bool {
    let layers = harness.ctx.memory(|m| m.areas().visible_layer_ids());
    layers
        .iter()
        .any(|layer| layer.order == egui::Order::Tooltip)
}

/// A long press on a thumbnail opens its menu, as a right-click does, and holds no
/// tooltip.
#[test]
fn a_long_press_on_a_thumbnail_opens_its_menu() {
    let mut harness = touch_bench();
    let names = ["a.ARW", "b.ARW", "c.ARW"];
    harness.state_mut().open_folder_at("/photos", &names);
    harness.run();
    let cell = harness
        .get_by_role_and_label(Role::ListItem, "b.ARW")
        .rect();
    long_press_lifted(&mut harness, cell.center());
    assert!(menu_open(&harness, "Thumbnail"));
    assert!(!tip_shown(&harness), "no tooltip held");
}

/// A long press on the photo, with the Select cursor, opens the photo's menu.
#[test]
fn a_long_press_on_the_photo_with_select_opens_its_menu() {
    let mut harness = touch_bench();
    harness.state().open_sized([6000, 4000]);
    harness.run();
    let viewer = harness
        .get_by_role_and_label(Role::Toolbar, "Viewer bar")
        .rect();
    let on_photo = egui::pos2(viewer.center().x, viewer.bottom() + 150.0);
    long_press_lifted(&mut harness, on_photo);
    assert!(menu_open(&harness, "Photo"));
}

/// A long press on a tool's header, which opens no context menu (decision 91), shows its
/// tooltip, what the tool is for, and neither opens nor closes the tool.
#[test]
fn a_long_press_on_a_tool_s_header_shows_its_tooltip_and_no_menu() {
    let mut harness = touch_bench();
    harness.state().open_sized([6000, 4000]);
    harness.state_mut().shell.workspace.panel_tab = ADJUST;
    harness.run();
    let header = harness.get_by_role_and_label(Role::Button, "Exposure");
    let (at, expanded) = (
        header.rect().center(),
        header.accesskit_node().data().is_expanded(),
    );
    long_press_lifted(&mut harness, at);
    assert!(harness.query_by_role(Role::Menu).is_none(), "no menu");
    let header = harness.get_by_role_and_label(Role::Button, "Exposure");
    assert_eq!(header.accesskit_node().data().is_expanded(), expanded);
    let words = apertrust_ui::translator(&harness.ctx);
    let description = words.text(&apertrust_tools::messages::description("exposure"));
    let drawn = |harness: &Harness<'_, Bench>| {
        harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text().contains(&description))
        })
    };
    assert!(drawn(&harness), "its tooltip, after lifting");
    touch(&mut harness, TouchPhase::Start, at);
    harness.run();
    assert!(!drawn(&harness), "gone at the next touch");
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
}

/// A long press on a control with neither a menu nor a gesture of its own, the viewer
/// bar's Before and after, shows its tooltip above the finger, kept after lifting until
/// the next touch.
#[test]
fn a_long_press_on_a_control_with_neither_holds_its_tooltip_above_the_finger() {
    let mut harness = touch_bench();
    let button = harness.get_by_role_and_label(Role::Button, "Before and after");
    let at = button.rect().center();
    long_press(&mut harness, at);
    let tip = tip_at(&harness, "Before and after").expect("shown on the long press");
    assert!(tip_shown(&harness));
    assert!(tip.bottom() < at.y, "above the finger: {tip:?} {at:?}");
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    assert!(
        tip_at(&harness, "Before and after").is_some(),
        "kept after lifting"
    );
    assert!(harness.query_by_role(Role::Menu).is_none());
    let away = egui::pos2(at.x, at.y + 200.0);
    touch(&mut harness, TouchPhase::Start, away);
    harness.run();
    assert!(
        tip_at(&harness, "Before and after").is_none(),
        "the next touch"
    );
    touch(&mut harness, TouchPhase::End, away);
    harness.run();
}

/// A tap on a disabled Toolbar item, Undo with nothing to undo, shows its tooltip and
/// sends nothing.
#[test]
fn a_tap_on_a_disabled_toolbar_item_shows_its_tooltip_and_sends_nothing() {
    let mut harness = touch_bench();
    let undo = harness.get_by_role_and_label(Role::Button, "Undo");
    assert!(undo.accesskit_node().is_disabled());
    let at = undo.rect().center();
    tap(&mut harness, at);
    let shown = harness.query_all_by_role(Role::Label).any(|label| {
        label
            .accesskit_node()
            .value()
            .is_some_and(|l| l.starts_with("Undo ("))
    });
    assert!(shown, "its tooltip");
    assert_eq!(harness.state().commands(), Vec::new());
}

/// A tap on a Toolbar item disabled for a reason, Import… while the open dialog asks, the
/// system's chooser and no card inside the main window, shows the reason, then its name
/// (`actions::why_unavailable`), and sends nothing.
#[test]
fn a_tap_on_a_toolbar_item_disabled_for_a_reason_shows_why_first() {
    let mut harness = touch_bench();
    press_action(&mut harness, ActionId::OPEN);
    harness.run();
    assert!(harness.state().stand.person().asking);
    let import = harness.get_by_role_and_label(Role::Button, "Import…");
    assert!(
        import.accesskit_node().is_disabled(),
        "while the open dialog asks"
    );
    let at = import.rect().center();
    let sent = harness.state().commands().len();
    tap(&mut harness, at);
    let why = "Close the open dialog or sheet first\nImport…";
    let shown = harness.query_all_by_role(Role::Label).any(|label| {
        label
            .accesskit_node()
            .value()
            .is_some_and(|l| l.starts_with(why))
    });
    assert!(shown, "its reason, then its name");
    // The view the frame sends on its own clock as the window settles is none of the tap's.
    let commands = harness.state().commands();
    let tapped: Vec<_> = (commands[sent..].iter())
        .filter(|command| !matches!(command, Command::View(_)))
        .collect();
    assert_eq!(tapped, Vec::<&Command>::new(), "sends nothing");
    assert!(harness.state().shell.inside.is_none(), "opens no Import");
}
