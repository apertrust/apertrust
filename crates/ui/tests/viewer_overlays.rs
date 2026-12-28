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

//! The viewer bar's Overlays split button (`ViewerBar::overlays`, decision 133; `docs/gui.md`,
//! Overlays), as the app draws it: its face a toggle, on while any overlay shows, reporting
//! its click; its chevron opening the list of each overlay with its type, flip or parts
//! indented under it, by the pointer, the keys and a tap in Touch mode, a choice reported
//! as the item's id; both disabled until a photo is live; two focus stops with their names
//! for screen readers; the bar photographed with the list closed and open, at twice the
//! size in the dark and the light theme. Accepted with `UPDATE_SNAPSHOTS=1 cargo test -p
//! apertrust-ui --test viewer_overlays`, reviewed like a golden image.

use apertrust_ui::components::{Toggle, ViewerBar, ViewerBarAction, Zoom};
use apertrust_ui::gallery::overlays_button;
use apertrust_ui::testing::{harness, press_at, tap, themed};
use apertrust_ui::{Builtin, Mode, Theme, translator};
use egui::accesskit::{HasPopup, Role, Toggled};
use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

const FACE: &str = "Overlays";
const CHEVRON: &str = "Overlays options";

/// What the bar is drawn from, and what it reported.
struct Bench {
    /// Guides, the highlight clipping warning, the shadow one and the out of gamut one.
    on: [bool; 4],
    /// Whether a photo is live.
    enabled: bool,
    reported: Vec<ViewerBarAction>,
}

impl Bench {
    fn new(on: [bool; 4]) -> Self {
        Bench {
            on,
            enabled: true,
            reported: Vec::new(),
        }
    }
}

/// The viewer bar drawn from `bench`, in theme `which` and `mode`, `width` points wide, at
/// `scale` pixels a point, on `os`.
fn bar(
    bench: Bench,
    which: Builtin,
    mode: Mode,
    width: f32,
    scale: f32,
    os: egui::os::OperatingSystem,
) -> Harness<'static, Bench> {
    themed(which, mode, egui::vec2(width, 420.0), scale, os).build_ui_state(
        |ui, bench: &mut Bench| {
            let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            let words = translator(ui.ctx());
            let overlays = overlays_button(&words, bench.on, bench.enabled);
            let action = (ViewerBar::new("Image", Zoom::Fit))
                .toggles(Toggle::new(false, true), Toggle::new(false, bench.enabled))
                .overlays(overlays)
                .zoom_enabled(true)
                .show(ui);
            bench.reported.extend(action);
        },
        bench,
    )
}

/// [`bar`] in the dark theme, Standard, as on Linux, 600 points wide.
fn standard(bench: Bench) -> Harness<'static, Bench> {
    bar(
        bench,
        Builtin::Dark,
        Mode::Standard,
        600.0,
        1.0,
        egui::os::OperatingSystem::Nix,
    )
}

fn toggled(harness: &Harness<'_, Bench>, name: &str) -> Option<Toggled> {
    let node = harness.get_by_role_and_label(Role::Button, name);
    node.accesskit_node().toggled()
}

fn open_list(harness: &mut Harness<'_, Bench>) {
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
}

fn list_open(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::Menu, CHEVRON)
        .is_some()
}

/// The list's lines, while no submenu is open, with their roles and checks as screen readers
/// meet them, the list's name being the chevron's.
fn lines(harness: &Harness<'_, Bench>) -> Vec<(String, Role, Option<Toggled>)> {
    let list = harness.get_by_role_and_label(Role::Menu, CHEVRON);
    (list.query_all_by(|node| matches!(node.role(), Role::MenuItem | Role::MenuItemCheckBox)))
        .map(|node| {
            let node = node.accesskit_node();
            (
                node.label().unwrap_or_default(),
                node.role(),
                node.toggled(),
            )
        })
        .collect()
}

/// The face is a toggle button named Overlays, pressed while any overlay shows, its
/// description saying what a click does; the chevron a button named Overlays options that
/// opens a menu, expanded only while the list is open.
#[test]
fn the_face_is_pressed_while_any_overlay_shows() {
    for (on, pressed) in [
        ([false; 4], Toggled::False),
        ([true, false, false, false], Toggled::True),
        ([false, true, false, false], Toggled::True),
        ([false, false, true, false], Toggled::True),
        ([false, false, false, true], Toggled::True),
        ([true; 4], Toggled::True),
    ] {
        let mut harness = standard(Bench::new(on));
        harness.run();
        assert_eq!(toggled(&harness, FACE), Some(pressed), "{on:?}");
        let face = harness.get_by_role_and_label(Role::Button, FACE);
        assert_eq!(
            face.accesskit_node().data().description(),
            Some("A click hides every overlay, or brings back those hidden"),
            "{on:?}"
        );
        let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
        let node = chevron.accesskit_node();
        assert_eq!(node.has_popup(), Some(HasPopup::Menu), "{on:?}");
        assert_eq!(node.data().is_expanded(), Some(false), "{on:?}");
        assert_eq!(node.toggled(), None, "{on:?}: the chevron is no toggle");
    }
}

/// A press on the face reports `Overlays` and opens no list.
#[test]
fn the_face_reports_its_click_and_opens_no_list() {
    let mut harness = standard(Bench::new([true, false, false, false]));
    harness.run();
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert_eq!(harness.state().reported, [ViewerBarAction::Overlays]);
    assert!(!list_open(&harness));
}

/// The list holds each overlay as a checked item, its parts under it: Guides with its type
/// and flip, a line, Clipping warnings, checked while all three warnings are on, with
/// Highlights, Shadows and Out of gamut, each checked while its own is.
#[test]
fn the_list_holds_each_overlay_with_its_parts_under_it() {
    let check = |on: bool| Some(if on { Toggled::True } else { Toggled::False });
    for on in [
        [false; 4],
        [true, true, true, false],
        [false, false, true, true],
        [false, true, true, true],
        [true; 4],
    ] {
        let mut harness = standard(Bench::new(on));
        harness.run();
        open_list(&mut harness);
        assert!(list_open(&harness), "{on:?}");
        let expanded = harness.get_by_role_and_label(Role::Button, CHEVRON);
        assert_eq!(expanded.accesskit_node().data().is_expanded(), Some(true));
        let all = on[1] && on[2] && on[3];
        assert_eq!(
            lines(&harness),
            [
                ("Guides".to_owned(), Role::MenuItemCheckBox, check(on[0])),
                ("Type: Rules of thirds".to_owned(), Role::MenuItem, None),
                ("Flip: None".to_owned(), Role::MenuItem, None),
                (
                    "Clipping warnings".to_owned(),
                    Role::MenuItemCheckBox,
                    check(all)
                ),
                (
                    "Highlights".to_owned(),
                    Role::MenuItemCheckBox,
                    check(on[1])
                ),
                ("Shadows".to_owned(), Role::MenuItemCheckBox, check(on[2])),
                (
                    "Out of gamut".to_owned(),
                    Role::MenuItemCheckBox,
                    check(on[3])
                ),
            ],
            "{on:?}"
        );
        // Each shows its keys where it has them.
        let keys = |name: &str| {
            let node = harness.get_by_role_and_label(Role::MenuItemCheckBox, name);
            node.accesskit_node()
                .data()
                .keyboard_shortcut()
                .map(str::to_owned)
        };
        assert_eq!(keys("Guides").as_deref(), Some("G"), "{on:?}");
        assert_eq!(keys("Clipping warnings").as_deref(), Some("J"), "{on:?}");
        assert_eq!(keys("Highlights"), None, "{on:?}");
        assert_eq!(keys("Out of gamut"), None, "{on:?}");
    }
}

/// An item chosen is reported by its id, the list closing as it chooses.
#[test]
fn a_choice_reports_the_item_s_id() {
    for (name, id) in [
        ("Guides", "guides"),
        ("Clipping warnings", "clipping"),
        ("Highlights", "clipping-highlights"),
        ("Shadows", "clipping-shadows"),
        ("Out of gamut", "clipping-gamut"),
    ] {
        let mut harness = standard(Bench::new([false; 4]));
        harness.run();
        open_list(&mut harness);
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, name)
            .click();
        harness.run();
        assert_eq!(
            harness.state().reported,
            [ViewerBarAction::OverlaysItem(id)],
            "{name}"
        );
        assert!(!list_open(&harness), "{name}: closed as it chose");
    }
}

/// Type and Flip each open their choices, the one in use checked, and a choice is reported by
/// its id.
#[test]
fn type_and_flip_open_their_choices() {
    for (line, menu, count, checked, chosen, id) in [
        (
            "Type: Rules of thirds",
            "Type: Rules of thirds",
            10,
            "Rules of thirds",
            "Golden mean (all guides)",
            "guides-golden-mean",
        ),
        (
            "Flip: None",
            "Flip: None",
            4,
            "None",
            "Both",
            "guides-flip-both",
        ),
    ] {
        let mut harness = standard(Bench::new([true, false, false, false]));
        harness.run();
        open_list(&mut harness);
        harness.get_by_role_and_label(Role::MenuItem, line).click();
        harness.run();
        let submenu = harness.get_by_role_and_label(Role::Menu, menu);
        let choices: Vec<_> = submenu
            .query_all_by_role(Role::MenuItemRadio)
            .map(|node| {
                let node = node.accesskit_node();
                (node.label().unwrap_or_default(), node.toggled())
            })
            .collect();
        assert_eq!(choices.len(), count, "{line}");
        for (name, toggled) in &choices {
            let on = if name == checked {
                Toggled::True
            } else {
                Toggled::False
            };
            assert_eq!(*toggled, Some(on), "{line}: {name}");
        }
        harness
            .get_by_role_and_label(Role::MenuItemRadio, chosen)
            .click();
        harness.run();
        assert_eq!(
            harness.state().reported,
            [ViewerBarAction::OverlaysItem(id)],
            "{line}"
        );
        assert!(!list_open(&harness), "{line}: closed as it chose");
    }
}

/// A line's words are indented one level under their overlay, so the list is as much wider
/// than its words as its deepest indent: an item's indentation is `spacing.l` a level.
#[test]
fn the_parts_are_indented_one_level() {
    use apertrust_ui::popup::{Entry, Item, Request};
    let width = |indent: u8| {
        let mut harness = harness()
            .with_size(egui::vec2(400.0, 200.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                move |ui, opened: &mut bool| {
                    let (rect, button) =
                        ui.allocate_exact_size(egui::vec2(60.0, 20.0), egui::Sense::click());
                    if !*opened {
                        *opened = true;
                        let entries = vec![Entry::from(
                            Item::new("part", "A long enough line of words").indented(indent),
                        )];
                        let request = Request::pull_down(rect, "List", entries);
                        apertrust_ui::popup::open(
                            ui.ctx(),
                            apertrust_ui::popup::button_menu(button.id),
                            request,
                        );
                    }
                    apertrust_ui::popup::show(ui.ctx());
                },
                false,
            );
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "A long enough line of words")
            .rect()
            .width()
    };
    assert_eq!(width(1) - width(0), 12.0);
    assert_eq!(width(2) - width(0), 24.0);
}

/// The face and the chevron are two focus stops, Tab going from Proof margin to the face to
/// the chevron; on the focused chevron ↓, Enter and Space each open the list.
#[test]
fn the_list_opens_from_the_keyboard() {
    for key in [Key::ArrowDown, Key::Enter, Key::Space] {
        let mut harness = standard(Bench::new([false; 4]));
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, "Proof margin")
            .focus();
        harness.run();
        harness.key_press(Key::Tab);
        harness.run();
        let face = harness.get_by_role_and_label(Role::Button, FACE);
        assert!(face.accesskit_node().is_focused(), "{key:?}");
        harness.key_press(Key::Tab);
        harness.run();
        let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
        assert!(chevron.accesskit_node().is_focused(), "{key:?}");
        harness.key_press(key);
        harness.run();
        assert!(list_open(&harness), "{key:?}");
        assert!(harness.state().reported.is_empty(), "{key:?}");
    }
}

/// The face is `cursor_face` wide and a bar button high and the chevron stands against it,
/// `cursor_chevron` wide and as high as the face, after Proof margin (the gap between the
/// icon and the chevron is `the_icon_stands_close_to_the_chevron`'s); in Touch mode the face
/// is 44 by 44 and the chevron 44 wide, in a bar 48 high, and a tap on the chevron opens the
/// list.
#[test]
fn the_split_button_has_the_toolbar_list_s_measures() {
    for (mode, width, side, chevron) in [
        (Mode::Standard, 22.0, 28.0, 11.0),
        (Mode::Touch, 44.0, 44.0, 44.0),
    ] {
        let mut harness = bar(
            Bench::new([false; 4]),
            Builtin::Dark,
            mode,
            600.0,
            1.0,
            egui::os::OperatingSystem::Nix,
        );
        harness.run();
        let rect = |name| harness.get_by_role_and_label(Role::Button, name).rect();
        let (proof, face, button) = (rect("Proof margin"), rect(FACE), rect(CHEVRON));
        assert_eq!(face.size(), egui::vec2(width, side), "{mode:?}");
        let sizes = apertrust_ui::Theme::builtin(Builtin::Dark)
            .in_mode(mode)
            .sizes;
        assert_eq!(face.width(), sizes.cursor_face, "{mode:?}");
        assert_eq!(button.size(), egui::vec2(chevron, side), "{mode:?}");
        assert_eq!(button.left(), face.right(), "{mode:?}");
        assert_eq!(button.top(), face.top(), "{mode:?}");
        assert!(face.left() > proof.right(), "{mode:?}: after Proof margin");
        if mode == Mode::Touch {
            let at = button.center();
            tap(&mut harness, at);
            assert!(list_open(&harness), "a tap opens it");
            assert!(harness.state().reported.is_empty());
        }
    }
}

/// The icon stands toward the face's end, so its lit pixels (more than 60 off the panel in
/// a channel) end 4 points from the chevron's, as the Toolbar's Clipping button's; centred
/// in the face they were 6.5.
#[test]
fn the_icon_stands_close_to_the_chevron() {
    const SCALE: f32 = 2.0;
    let mut harness = bar(
        Bench::new([false; 4]),
        Builtin::Dark,
        Mode::Standard,
        600.0,
        SCALE,
        egui::os::OperatingSystem::Nix,
    );
    harness.run();
    let rect = |name| harness.get_by_role_and_label(Role::Button, name).rect();
    let (face, chevron) = (rect(FACE), rect(CHEVRON));
    let image = harness.render().expect("rendered");
    let panel = apertrust_ui::theme(&harness.ctx).colors.panel;
    let panel = [panel.r(), panel.g(), panel.b()];
    let lit_off = |pixel: [u8; 4], panel: [u8; 3]| (0..3).any(|c| pixel[c].abs_diff(panel[c]) > 60);
    let (top, bottom) = ((face.top() * SCALE) as u32, (face.bottom() * SCALE) as u32);
    // The columns of `from` to `to` points, in pixels, that hold a pixel off the panel.
    let lit = |from: f32, to: f32| -> Vec<u32> {
        ((from * SCALE) as u32..(to * SCALE) as u32)
            .filter(|&x| (top..bottom).any(|y| lit_off(image.get_pixel(x, y).0, panel)))
            .collect()
    };
    let icon = lit(face.left(), face.right());
    let glyph = lit(chevron.left(), chevron.right());
    let gap = (glyph[0] - icon.last().unwrap() - 1) as f32 / SCALE;
    assert_eq!(gap, 4.0, "points between the icon and the chevron");
}

/// With the list open, a press on the face closes it and runs the face, as a press elsewhere
/// closes a popup.
#[test]
fn a_press_on_the_face_closes_the_list_and_runs_the_face() {
    let mut harness = standard(Bench::new([true, false, false, false]));
    harness.run();
    open_list(&mut harness);
    assert!(list_open(&harness));
    let at = harness
        .get_by_role_and_label(Role::Button, FACE)
        .rect()
        .center();
    press_at(&mut harness, at, PointerButton::Primary, Modifiers::NONE);
    assert!(!list_open(&harness));
    assert_eq!(harness.state().reported, [ViewerBarAction::Overlays]);
}

/// Until a photo is live the face and the chevron are drawn disabled, and a press on either
/// reports nothing and opens nothing.
#[test]
fn both_are_disabled_until_a_photo_is_live() {
    let mut harness = standard(Bench {
        enabled: false,
        ..Bench::new([false; 4])
    });
    harness.run();
    for name in [FACE, CHEVRON] {
        let node = harness.get_by_role_and_label(Role::Button, name);
        assert!(node.accesskit_node().is_disabled(), "{name}");
        let at = node.rect().center();
        press_at(&mut harness, at, PointerButton::Primary, Modifiers::NONE);
        assert!(!list_open(&harness), "{name}");
        assert!(harness.state().reported.is_empty(), "{name}");
    }
}

/// With a photo live, the list left open as the button is disabled closes.
#[test]
fn a_list_open_as_the_button_is_disabled_closes() {
    let mut harness = standard(Bench::new([true, false, false, false]));
    harness.run();
    open_list(&mut harness);
    assert!(list_open(&harness));
    harness.state_mut().enabled = false;
    harness.run();
    assert!(!list_open(&harness));
}

/// On the Mac a Control-click on the chevron is its own click, opening the list.
#[test]
fn a_control_click_on_the_chevron_opens_the_list_on_the_mac() {
    let mut harness = bar(
        Bench::new([false; 4]),
        Builtin::Dark,
        Mode::Standard,
        600.0,
        1.0,
        egui::os::OperatingSystem::Mac,
    );
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Button, CHEVRON)
        .rect()
        .center();
    let control = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    press_at(&mut harness, at, PointerButton::Primary, control);
    assert!(list_open(&harness));
    assert!(harness.state().reported.is_empty());
}

/// The face off, and both drawn disabled before a photo is live, in the dark theme.
#[test]
fn the_face_off_and_disabled_are_photographed() {
    let mut results = SnapshotResults::new();
    for (bench, state) in [
        (Bench::new([false; 4]), "off"),
        (
            Bench {
                enabled: false,
                ..Bench::new([false; 4])
            },
            "disabled",
        ),
    ] {
        let mut harness = bar(
            bench,
            Builtin::Dark,
            Mode::Standard,
            420.0,
            2.0,
            egui::os::OperatingSystem::Nix,
        );
        harness.run();
        harness.remove_cursor();
        harness.snapshot(format!("viewer-overlays-{state}-dark"));
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

/// The bar with Guides and the highlight warning on, the face on and its filled icon in the
/// accent, then the list open, at twice the size in the dark and the light theme.
#[test]
fn the_button_and_its_list_are_photographed() {
    let mut results = SnapshotResults::new();
    for (which, theme) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        let mut harness = bar(
            Bench::new([true, true, false, false]),
            which,
            Mode::Standard,
            420.0,
            2.0,
            egui::os::OperatingSystem::Nix,
        );
        harness.run();
        harness.snapshot(format!("viewer-overlays-{theme}"));
        open_list(&mut harness);
        // The pointer away, so it hides nothing.
        harness.remove_cursor();
        harness.run();
        harness.snapshot(format!("viewer-overlays-list-{theme}"));
        harness
            .get_by_role_and_label(Role::MenuItem, "Flip: None")
            .click();
        harness.run();
        harness.remove_cursor();
        harness.run();
        harness.snapshot(format!("viewer-overlays-flip-{theme}"));
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}
