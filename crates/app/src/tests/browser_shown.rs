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

//! The Browser hidden and shown again (decision 37; `docs/gui.md`, The Browser): the
//! Toolbar's Browser, View › Panels › Browser and Ctrl+Shift+B, the `browser` action.

use super::*;
use apertrust_ui::Icon;
use apertrust_ui::components::ThumbnailSize;

/// One way the person hides or shows the Browser.
#[derive(Clone, Copy, Debug)]
enum Way {
    Button,
    Menu,
    Key,
}

/// The bench on Linux, whose menus the app draws, with the Browser where `settings` put it
/// and the photo open alone in it.
fn browsing(settings: &Settings) -> Harness<'static, Bench> {
    let mut harness = bench_with(OperatingSystem::Nix, settings);
    harness.run();
    harness
}

/// The Browser hidden or shown `way`.
fn toggle(harness: &mut Harness<'_, Bench>, way: Way) {
    match way {
        Way::Button => {
            toolbar_browser(harness).click();
        }
        Way::Menu => {
            harness.key_press(Key::F10);
            harness.run();
            harness
                .get_by_role_and_label(Role::MenuItem, "View")
                .click();
            harness.run();
            harness
                .get_by_role_and_label(Role::MenuItem, "Panels")
                .click();
            harness.run();
            (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Browser")).click();
        }
        Way::Key => {
            let modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
            harness.key_press_modifiers(modifiers, Key::B);
        }
    }
    harness.run();
}

/// Whether the Browser and its browser bar are drawn.
fn browser_drawn(harness: &Harness<'_, Bench>) -> bool {
    let list = harness.query_by_role_and_label(Role::List, "Browser");
    let bar = harness.query_by_role_and_label(Role::Toolbar, "Browser bar");
    assert_eq!(list.is_some(), bar.is_some(), "the Browser with its bar");
    list.is_some()
}

/// The Browser's panel as the last frame laid it out, kept by egui under its id.
fn browser_panel(harness: &Harness<'_, Bench>) -> egui::Rect {
    let salt = egui::IdSalt::new("browser");
    let id = (harness.ctx).root_ui(|ui| ui.scope_id().with_salt(salt));
    let panel = egui::containers::panel::PanelState::load(&harness.ctx, id);
    panel.expect("the Browser laid out").outer_rect
}

/// The room the Viewer leaves the photo, in pixels, one a point.
fn photo_room(harness: &Harness<'_, Bench>) -> egui::Vec2 {
    let room = harness.state().shell.zoom.room.expect("the photo live");
    egui::vec2(room.bounds.0 as f32, room.bounds.1 as f32)
}

/// Decision 37: the Toolbar's Browser, View › Panels › Browser and Ctrl+Shift+B each hide
/// the Browser with its browser bar, the Viewer growing by its width at a side or its
/// height at the bottom, and show it again, the Viewer as it was; the button and the item
/// say whether it is shown.
#[test]
fn the_button_the_menu_item_and_ctrl_shift_b_each_hide_and_show_the_browser() {
    for position in BrowserPosition::ALL {
        for way in [Way::Button, Way::Menu, Way::Key] {
            let case = format!("{position:?}, {way:?}");
            let settings = Settings {
                browser: settings::BrowserSettings {
                    position,
                    ..settings::BrowserSettings::default()
                },
                ..Settings::default()
            };
            let mut harness = browsing(&settings);
            assert!(browser_drawn(&harness), "{case}");
            let (panel, room) = (browser_panel(&harness), photo_room(&harness));
            toggle(&mut harness, way);
            assert!(!browser_drawn(&harness), "{case}");
            assert!(!harness.state().shell.browser.shown, "{case}");
            let grown = photo_room(&harness) - room;
            let expected = if position.is_column() {
                egui::vec2(panel.width(), 0.0)
            } else {
                egui::vec2(0.0, panel.height())
            };
            assert!((grown - expected).length() <= 1.0, "{case}: {grown:?}");
            // The button and the item, off.
            let button = toolbar_browser(&harness);
            assert_eq!(button.accesskit_node().toggled(), Some(Toggled::False));
            assert_eq!(
                button.accesskit_node().description().as_deref(),
                Some("Show the Browser"),
                "{case}"
            );
            toggle(&mut harness, way);
            if matches!(way, Way::Menu) {
                assert!(!menu_open(&harness, "Menu"), "{case}");
            }
            assert!(browser_drawn(&harness), "{case}");
            assert_eq!(photo_room(&harness), room, "{case}");
            assert_eq!(browser_panel(&harness), panel, "{case}");
        }
    }
}

/// The Toolbar's Browser, found in the last frame.
fn toolbar_browser<'a>(harness: &'a Harness<'_, Bench>) -> egui_kittest::Node<'a> {
    let bar = toolbar(harness);
    (harness.query_all_by_role_and_label(Role::Button, "Browser"))
        .find(|node| bar.contains(node.rect().center()))
        .expect("the Toolbar's Browser")
}

/// The icons the last frame painted inside `rect`, by their textures' names, as
/// `apertrust-ui` names an icon's texture: "icon <file> <pixels>px".
fn icons_in(harness: &Harness<'_, Bench>, rect: egui::Rect) -> Vec<String> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if rect.contains_rect(mesh.calc_bounds()) => {
                textures.meta(mesh.texture_id).map(|meta| meta.name.clone())
            }
            _ => None,
        })
        .filter_map(|name| Some(name.strip_prefix("icon ")?.split(' ').next()?.to_owned()))
        .collect()
}

/// The Toolbar's Browser is drawn with the icon of the place Browser Position puts the
/// Browser, filled while it is shown and in outline while it is hidden, and says what a
/// press does.
#[test]
fn the_toolbar_s_browser_shows_where_the_browser_is() {
    for (position, icon) in [
        (BrowserPosition::Left, Icon::BrowserLeft),
        (BrowserPosition::Right, Icon::BrowserRight),
        (BrowserPosition::Bottom, Icon::BrowserBottom),
    ] {
        let settings = Settings {
            browser: settings::BrowserSettings {
                position,
                ..settings::BrowserSettings::default()
            },
            ..Settings::default()
        };
        let mut harness = browsing(&settings);
        let button = toolbar_browser(&harness);
        assert_eq!(button.accesskit_node().toggled(), Some(Toggled::True));
        assert_eq!(
            button.accesskit_node().description().as_deref(),
            Some("Hide the Browser")
        );
        let drawn = icons_in(&harness, button.rect());
        assert_eq!(drawn, [icon.filled().name()], "{position:?}, shown");
        toggle(&mut harness, Way::Key);
        let drawn = icons_in(&harness, toolbar_browser(&harness).rect());
        assert_eq!(drawn, [icon.name()], "{position:?}, hidden");
    }
}

/// Shown again, the Browser comes back as it was: its place, its columns, its sort and its
/// thumbnails' size, none of which hiding it changes.
#[test]
fn shown_again_the_browser_keeps_its_place_lines_and_zoom() {
    let settings = Settings {
        browser: settings::BrowserSettings {
            position: BrowserPosition::Right,
            columns: 2,
            thumbnails: ThumbnailSize::Large,
            ..settings::BrowserSettings::default()
        },
        ..Settings::default()
    };
    let mut harness = browsing(&settings);
    let list = harness.get_by_role_and_label(Role::List, "Browser").rect();
    toggle(&mut harness, Way::Key);
    assert!(!browser_drawn(&harness));
    let hidden = harness.state().shell.browser;
    assert_eq!(
        hidden,
        settings::BrowserSettings {
            shown: false,
            ..settings.browser
        }
    );
    toggle(&mut harness, Way::Key);
    let shown = harness.get_by_role_and_label(Role::List, "Browser").rect();
    assert_eq!(shown, list);
    let width = harness.get_by_role_and_label(Role::Splitter, "Browser width");
    assert_eq!(width.accesskit_node().numeric_value(), Some(2.0));
    assert_eq!(harness.state().shell.browser, settings.browser);
}

/// Hidden, the Browser stays hidden at the next start: `browser.shown` is written, and read
/// back as the app starts, the Browser not drawn.
#[test]
fn a_hidden_browser_is_kept_for_the_next_start() {
    let folder = crate::testing::settings::Folder::new("browser-shown");
    let mut harness = kept_bench(&folder);
    harness.run();
    toggle(&mut harness, Way::Button);
    harness.state_mut().keeper.flush();
    assert!(folder.text().contains("[browser]\nshown = false"));
    let (_, kept) = Keeper::open(folder.storage());
    assert!(!kept.browser.shown);
    let again = browsing(&kept);
    assert!(!browser_drawn(&again));
}

/// Where `--conf` sets `browser.shown` for the run, the Browser can be neither hidden nor
/// shown, as the settings store refuses the change: the Toolbar's Browser and View › Panels
/// › Browser are disabled, saying why, as a Settings row does, and Ctrl+Shift+B changes
/// nothing (decision 43).
#[test]
fn a_browser_shown_given_by_conf_draws_its_item_and_button_disabled() {
    let mut harness = bench_given(OperatingSystem::Nix, &["browser.shown=false"]);
    harness.run();
    assert!(!browser_drawn(&harness));
    let why = Some("Set by --conf for this run".to_owned());
    let button = toolbar_browser(&harness);
    assert!(button.accesskit_node().is_disabled());
    assert_eq!(button.accesskit_node().description(), why);
    harness.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::B);
    harness.run();
    assert!(!browser_drawn(&harness));
    harness.key_press(Key::F10);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "View")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Panels")
        .click();
    harness.run();
    let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Browser");
    assert!(item.accesskit_node().is_disabled());
    assert_eq!(item.accesskit_node().description(), why);
}

/// The Toolbar's Browser fixed by `--conf` says why once, first in its tooltip, then its
/// name and keys, then what a press would do.
#[test]
fn a_browser_shown_given_by_conf_says_why_once_in_its_tooltip() {
    let mut harness = bench_given(OperatingSystem::Nix, &["browser.shown=false"]);
    harness.run();
    toolbar_browser(&harness).hover();
    harness.run();
    let tip = "Set by --conf for this run\nBrowser (Ctrl+Shift+B)\nShow the Browser";
    assert!(harness.query_by_label(tip).is_some(), "{tip}");
}

/// While the Browser is hidden, F6 goes from the Tools panel back to the Toolbar, its
/// region skipped.
#[test]
fn f6_skips_the_browser_while_it_is_hidden() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    toggle(&mut harness, Way::Key);
    assert!(!browser_drawn(&harness));
    // The Toolbar's menu button, the viewer bar's first, the Tools panel's tab bar, and
    // the Toolbar again.
    for name in ["Menu", "Proof margin", "Photos", "Menu"] {
        harness.key_press(Key::F6);
        harness.run();
        assert_eq!(focused_name(&harness), name);
    }
}
