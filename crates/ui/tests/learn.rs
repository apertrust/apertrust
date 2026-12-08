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

//! Learn's panel (decision 97; `docs/gui.md`, Learn): where it hangs, its keys, what a
//! press does, what screen readers hear, and how it looks in each theme and in Touch
//! mode. The images are in `tests/snapshots`, accepted with `UPDATE_SNAPSHOTS=1 cargo test
//! -p apertrust-ui --test learn`.

use apertrust_ui::components::Learn;
use apertrust_ui::gallery::learn_panel;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Mode, Theme};
use egui::accesskit::Role;
use egui::{Key, Modifiers, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// Where Learn's button stands: near the window's top end, as on the Toolbar.
fn anchor() -> Rect {
    Rect::from_min_size(pos2(600.0, 8.0), vec2(48.0, 44.0))
}

/// The panel opened in the theme `which`, in `mode`, hung from [`anchor`] in a window as
/// wide as the Toolbar's end; the ids of the links chosen, in order.
fn opened(which: Builtin, mode: Mode) -> Harness<'static, Vec<String>> {
    let mut harness = harness()
        .with_size(vec2(660.0, if mode == Mode::Touch { 700.0 } else { 480.0 }))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_mode(ctx, mode);
            Learn::open(ctx);
        })
        .build_ui_state(
            |ui, chosen: &mut Vec<String>| {
                let ctx = ui.ctx().clone();
                let t = apertrust_ui::theme(&ctx);
                ui.painter()
                    .rect_filled(ctx.content_rect(), 0.0, t.colors.surface);
                chosen.extend(learn_panel(&ctx).show(&ctx, anchor()));
            },
            Vec::new(),
        );
    harness.run();
    harness
}

/// The link named `name`.
fn link<'a>(harness: &'a Harness<'_, Vec<String>>, name: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Link, name)
}

/// Whether the link named `name` has the focus.
fn focused(harness: &Harness<'_, Vec<String>>, name: &str) -> bool {
    link(harness, name).accesskit_node().is_focused()
}

#[test]
fn the_panel_in_every_theme_and_in_touch_mode() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, mode, name) in [
        (Builtin::Dark, Mode::Standard, "learn-dark"),
        (Builtin::Grey, Mode::Standard, "learn-grey"),
        (Builtin::Light, Mode::Standard, "learn-light"),
        (Builtin::HighContrast, Mode::Standard, "learn-high-contrast"),
        (Builtin::Dark, Mode::Touch, "learn-touch"),
    ] {
        let mut harness = opened(which, mode);
        harness.run();
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

/// About 600 points wide, under the button with its end edge on the button's.
#[test]
fn it_hangs_under_its_button_its_end_on_the_button_s() {
    let harness = opened(Builtin::Dark, Mode::Standard);
    // The links' extent: the panel's, but for its frame's margin.
    let links = (harness.query_all_by_role(Role::Link))
        .map(|link| link.rect())
        .reduce(Rect::union)
        .expect("links");
    let end = anchor().right();
    assert!(
        links.right() <= end && links.right() >= end - 16.0,
        "{links:?}"
    );
    assert!(links.top() >= anchor().bottom(), "{links:?}");
    assert!(
        (570.0..=600.0).contains(&links.width()),
        "{}",
        links.width()
    );
}

/// Screen readers hear a dialog named as Learn's action, its groups' titles as headings,
/// each link by its words, a second line as its description, and the footer's note.
#[test]
fn screen_readers_hear_its_groups_links_and_note() {
    let harness = opened(Builtin::Dark, Mode::Standard);
    harness.get_by_role_and_label(Role::Dialog, "Learn: the Apertrust Guide");
    for heading in ["Start", "Common tasks", "The app", "Concepts"] {
        harness.get_by_role_and_label(Role::Heading, heading);
    }
    let first = link(&harness, "Your first edit");
    assert_eq!(
        first.accesskit_node().description().as_deref(),
        Some("From a raw to a finished photo")
    );
    assert_eq!(harness.query_all_by_role(Role::Link).count(), 22);
    harness.get_by_label("Opens in your browser");
    let shortcuts = link(&harness, "Keyboard shortcuts");
    assert!(shortcuts.accesskit_node().is_disabled());
    assert_eq!(
        shortcuts.accesskit_node().description().as_deref(),
        Some("Coming in a later version")
    );
}

/// It opens with its first link focused; the arrows walk the left column, then the
/// window, the tiles as a grid and the concepts, and the footer; Tab goes to the next
/// column; Enter opens the link focused, which closes it.
#[test]
fn the_keys_walk_its_links_and_enter_opens_one() {
    let mut harness = opened(Builtin::Dark, Mode::Standard);
    assert!(focused(&harness, "Your first edit"));
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert!(focused(&harness, "Make a photo brighter"));
    harness.key_press_modifiers(Modifiers::NONE, Key::Tab);
    harness.run();
    assert!(focused(&harness, "The window at a glance"));
    for key in [Key::ArrowDown, Key::ArrowRight, Key::ArrowDown] {
        harness.key_press(key);
        harness.run();
    }
    assert!(focused(&harness, "Export"));
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert!(focused(&harness, "Scene-referred editing"));
    harness.key_press(Key::Tab);
    harness.run();
    assert!(focused(&harness, "Apertrust Guide"));
    // The disabled link is passed by.
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert!(focused(&harness, "Apertrust Guide"));
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(focused(&harness, "The window at a glance"));
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), ["learn-window"]);
    assert!(!Learn::is_open(&harness.ctx));
    assert!(harness.query_by_role(Role::Dialog).is_none());
}

/// Esc closes it, choosing nothing.
#[test]
fn escape_closes_it() {
    let mut harness = opened(Builtin::Dark, Mode::Standard);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!Learn::is_open(&harness.ctx));
    assert!(harness.query_by_role(Role::Dialog).is_none());
    assert!(harness.state().is_empty());
}

/// A click on a link opens it and closes the panel; a click outside closes it, choosing
/// nothing, and a click on its button is its button's.
#[test]
fn a_click_on_a_link_opens_it_and_one_outside_closes_it() {
    let mut harness = opened(Builtin::Dark, Mode::Standard);
    link(&harness, "Settings").click();
    harness.run();
    assert_eq!(*harness.state(), ["learn-settings"]);
    assert!(!Learn::is_open(&harness.ctx));

    let mut harness = opened(Builtin::Dark, Mode::Standard);
    harness.hover_at(anchor().center());
    harness.run();
    harness.event(egui::Event::PointerButton {
        pos: anchor().center(),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert!(
        Learn::is_open(&harness.ctx),
        "its button's press is the app's"
    );
    harness.event(egui::Event::PointerButton {
        pos: anchor().center(),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let outside = pos2(20.0, 20.0);
    harness.hover_at(outside);
    harness.run();
    harness.event(egui::Event::PointerButton {
        pos: outside,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert!(!Learn::is_open(&harness.ctx));
    assert!(harness.state().is_empty());
}

/// A frame that does not draw it closes it, so it never holds the keys unseen.
#[test]
fn a_frame_that_does_not_draw_it_closes_it() {
    let mut harness = harness()
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
            Learn::open(ctx);
        })
        .build_ui(|_| {});
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!Learn::is_open(&harness.ctx));
}
