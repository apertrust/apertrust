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

use apertrust_ui::{Locale, popup};
use eframe::egui::{self, Rect, os::OperatingSystem};

use super::*;
use crate::actions::Keymap;
use crate::testing::actions::{bound, registry};
use crate::testing::menus::{everything, items, lines};

/// A tool's ⋯ as the app builds it (decision 91): the app's editing items first, Reset
/// where its header has ↺ and Copy Settings and Paste Settings on a processing tool
/// alone, drawn disabled with their tip; then its own, History's four. Reset waits for
/// the header to enable it as ↺ is (`tool_panel::header::header`).
#[test]
fn a_tool_s_options_begin_with_the_app_s_items_that_apply_to_it() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let state = everything();
    let ids = |tool| {
        let entries = options(&ctx, tool, bound(&keymap), &state);
        let menu = popup::Request::pull_down(Rect::NOTHING, "", entries);
        lines(&menu)
            .into_iter()
            .map(|(id, ..)| id)
            .collect::<Vec<_>>()
    };
    let editing = [
        "section-reset",
        "section-copy-settings",
        "section-paste-settings",
    ];
    assert_eq!(ids("exposure"), editing);
    assert_eq!(
        ids("history"),
        [
            "section-reset",
            "-",
            "compress-history",
            "truncate-history",
            "create-style",
            "-",
            "discard-history"
        ]
    );
    assert_eq!(ids("export"), ["section-reset"]);
    assert!(ids("scopes").is_empty());
    assert!(ids("collections").is_empty());
    let entries = options(&ctx, "exposure", bound(&keymap), &state);
    for item in items(&entries).into_iter().skip(1) {
        assert!(!item.enabled, "{}", item.id);
        assert_eq!(
            item.tip.as_deref(),
            Some("Coming in a later version"),
            "{}",
            item.id
        );
    }
}

/// A tool that declares controls on the photo has Show on Photo in its ⋯, after the
/// app's editing items, its words without the tool's name and checked while its controls
/// are shown (decision 124); a tool that declares none has no such item.
#[test]
fn show_on_photo_is_in_its_tool_s_options_checked_while_shown() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let id = crate::actions::on_photo("ashift");
    for shown in [None, Some(id)] {
        let state = State {
            on_photo: shown,
            ..everything()
        };
        let entries = options(&ctx, "ashift", bound(&keymap), &state);
        let menu = popup::Request::pull_down(Rect::NOTHING, "", entries.clone());
        let ids: Vec<String> = lines(&menu).into_iter().map(|(id, ..)| id).collect();
        let at = ids.iter().position(|item| item == id.0).unwrap();
        assert_eq!(ids[..at].last().map(String::as_str), Some("-"), "{ids:?}");
        let item = items(&entries).into_iter().find(|item| item.id == id.0);
        let item = item.unwrap();
        assert_eq!(item.text, "Show on Photo");
        assert!(item.enabled);
        assert_eq!(item.checked, Some(shown.is_some()));
    }
    let entries = options(&ctx, "vignette", bound(&keymap), &everything());
    assert!(
        items(&entries)
            .iter()
            .all(|item| !item.id.contains("on-photo"))
    );
}
