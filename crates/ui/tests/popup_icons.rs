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

//! An item's icon in the drawn popup (`popup::Item::icon`; `docs/gui.md`, Popups): drawn
//! before its words, the words of every item of its level starting after it, and no room
//! taken where no item has one.

use apertrust_ui::popup::{self, Entry, Item, Request};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Icon, Theme};
use egui::accesskit::Role;
use egui::{Id, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const NAME: &str = "Cursors";

/// A pull-down of `entries` open under a button, drawn in the theme `which`.
fn popup(which: Builtin, entries: Vec<Entry>) -> Harness<'static, Option<Vec<Entry>>> {
    let mut harness = harness()
        .with_size(vec2(260.0, 160.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, entries: &mut Option<Vec<Entry>>| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let ctx = ui.ctx().clone();
                if let Some(entries) = entries.take() {
                    let anchor = Rect::from_min_size(pos2(12.0, 4.0), vec2(24.0, 24.0));
                    let request = Request::pull_down(anchor, NAME, entries);
                    popup::open(&ctx, Id::unique("popup"), request);
                }
                popup::show(&ctx);
            },
            Some(entries),
        );
    harness.run();
    harness
}

/// The width of the open menu's lines: its widest words and the room before them.
fn width(entries: Vec<Entry>) -> f32 {
    let harness = popup(Builtin::Dark, entries);
    harness
        .get_by_role_and_label(Role::MenuItem, "Grid")
        .rect()
        .width()
}

fn lines(icons: [Option<Icon>; 2]) -> Vec<Entry> {
    let [first, second] = icons;
    let item = |id: &str, text: &str, icon: Option<Icon>| {
        let item = Item::new(id, text).shortcut("K");
        match icon {
            Some(icon) => item.icon(icon),
            None => item,
        }
    };
    vec![
        item("grid", "Grid", first).into(),
        item("pin", "Pin", second).into(),
    ]
}

#[test]
fn an_icon_takes_room_before_the_words_only_where_an_item_has_one() {
    let t = Theme::builtin(Builtin::Dark);
    let room = t.sizes.icon_large + t.spacing.s;
    let plain = width(lines([None, None]));
    // One item's icon moves every item's words, so they stay aligned.
    let one = width(lines([Some(Icon::Grid), None]));
    let both = width(lines([Some(Icon::Grid), Some(Icon::Pin)]));
    assert_eq!(one, plain + room);
    assert_eq!(both, one);
}

/// Items with icons and one without: the first lit, a disabled one dimmed with its words,
/// the words aligned after the icons' room, and the check marks' room before it.
#[test]
fn icons_are_drawn_in_their_words_colour() {
    let entries = vec![
        Item::new("grid", "Grid")
            .icon(Icon::Grid)
            .checked(true)
            .shortcut("G")
            .into(),
        Item::new("pin", "Pin")
            .icon(Icon::Pin)
            .checked(false)
            .into(),
        Item::new("star", "Star")
            .icon(Icon::Star)
            .checked(false)
            .enabled(false)
            .into(),
        Entry::Separator,
        Item::new("names", "Show names").checked(true).into(),
    ];
    let mut results = egui_kittest::SnapshotResults::new();
    for which in [Builtin::Dark, Builtin::Light] {
        let mut harness = popup(which, entries.clone());
        assert!(harness.query_by_role_and_label(Role::Menu, NAME).is_some());
        harness.snapshot(format!("popup-icons-{}", which.id()));
        results.extend(harness.take_snapshot_results());
    }
}
