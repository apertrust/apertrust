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

//! A Toolbar button with a list beside it (`ToolbarButton::list`; `docs/gui.md`, An
//! action's own list), as the app draws Clipping warnings: its face a toggle,
//! pressed while both overlays are on, and its chevron opening its list of each overlay
//! alone, by the pointer, the keys and a tap in Touch mode; both disabled where the
//! action cannot run; two focus stops with their names for screen readers; and the end of
//! the default Toolbar photographed with the list closed and open, at twice the size in the
//! dark and the light theme. Accepted with `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui
//! --test toolbar_list`, reviewed like a golden image.

use apertrust_ui::components::{Toolbar, ToolbarAction, ToolbarButton, ToolbarEntry};
use apertrust_ui::gallery::{clipping, toolbar_entries};
use apertrust_ui::testing::{harness, tap};
use apertrust_ui::{Builtin, Icon, Mode, Theme, translator};
use egui::accesskit::{HasPopup, Role, Toggled};
use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

const FACE: &str = "Clipping warnings";
const CHEVRON: &str = "Clipping warnings options";

/// What the Toolbar is drawn from, and what it reported.
struct Bench {
    /// The highlight and the shadow overlays.
    on: [bool; 2],
    /// Whether Clipping warnings can run: a photo live.
    enabled: bool,
    reported: Vec<ToolbarAction>,
}

impl Bench {
    fn new(on: [bool; 2]) -> Self {
        Bench {
            on,
            enabled: true,
            reported: Vec::new(),
        }
    }
}

/// The default Toolbar's end, Guides, Clipping warnings, a space, Copy edit and Apply edit,
/// with labels, Clipping warnings drawn from `bench`, in theme `which` and `mode`, `width`
/// points wide, at `scale` pixels a point, on `os`.
fn bar(
    bench: Bench,
    which: Builtin,
    mode: Mode,
    width: f32,
    scale: f32,
    os: egui::os::OperatingSystem,
) -> Harness<'static, Bench> {
    harness()
        .with_size(egui::vec2(width, 150.0))
        .with_pixels_per_point(scale)
        .with_os(os)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_mode(ctx, mode);
        })
        .build_ui_state(
            |ui, bench: &mut Bench| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let words = translator(ui.ctx());
                let mut entries = toolbar_entries(ui.ctx(), &[]);
                let end = (entries.iter())
                    .rposition(|entry| *entry == ToolbarEntry::FlexibleSpace)
                    .expect("a flexible space");
                entries.drain(..=end);
                for entry in &mut entries {
                    if let ToolbarEntry::Button(button) = entry
                        && button.id() == "clipping"
                    {
                        let face = ToolbarButton::new("clipping", Icon::ClipWarnings, FACE)
                            .label(words.attribute("action-clipping", "toolbar").unwrap())
                            .enabled(bench.enabled);
                        *button = clipping(face, &words, bench.on);
                    }
                }
                let bar = Toolbar::new().entries(entries).labels(true);
                bench.reported.extend(bar.show(ui));
            },
            bench,
        )
}

/// [`bar`] in the dark theme, Standard, as on Linux, 400 points wide.
fn standard(bench: Bench) -> Harness<'static, Bench> {
    bar(
        bench,
        Builtin::Dark,
        Mode::Standard,
        400.0,
        1.0,
        egui::os::OperatingSystem::Nix,
    )
}

/// A press of the pointer's `button` at `at` with `modifiers` held, and its release.
fn press_at(
    harness: &mut Harness<'_, Bench>,
    at: egui::Pos2,
    button: PointerButton,
    modifiers: Modifiers,
) {
    harness.run_steps(30);
    harness.hover_at(at);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers,
        });
    }
    harness.run();
}

fn toggled(harness: &Harness<'_, Bench>, name: &str) -> Option<Toggled> {
    let node = harness.get_by_role_and_label(Role::Button, name);
    node.accesskit_node().toggled()
}

fn list_open(harness: &Harness<'_, Bench>) -> bool {
    harness.query_by_role(Role::Menu).is_some()
}

/// The list's items and whether each is checked, as screen readers meet them.
fn items(harness: &Harness<'_, Bench>) -> Vec<(String, Option<Toggled>)> {
    (harness.query_all_by_role(Role::MenuItemCheckBox))
        .map(|node| {
            let node = node.accesskit_node();
            (node.label().unwrap_or_default(), node.toggled())
        })
        .collect()
}

/// The face is a toggle pressed only while both overlays are on, one alone leaving it
/// unpressed; to screen readers a button named Clipping warnings, its chevron a button named
/// Clipping warnings options that opens a menu.
#[test]
fn the_face_is_pressed_only_with_both_overlays_on() {
    for (on, pressed) in [
        ([false, false], Toggled::False),
        ([true, false], Toggled::False),
        ([false, true], Toggled::False),
        ([true, true], Toggled::True),
    ] {
        let mut harness = standard(Bench::new(on));
        harness.run();
        assert_eq!(toggled(&harness, FACE), Some(pressed), "{on:?}");
        let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
        let node = chevron.accesskit_node();
        assert_eq!(node.has_popup(), Some(HasPopup::Menu), "{on:?}");
        assert_eq!(node.data().is_expanded(), Some(false), "{on:?}");
        assert_eq!(node.toggled(), None, "{on:?}: the chevron is no toggle");
    }
    // Pressed, it reports its own action.
    let mut harness = standard(Bench::new([false; 2]));
    harness.run();
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert_eq!(
        harness.state().reported,
        [ToolbarAction::Button("clipping")]
    );
    assert!(!list_open(&harness), "the face opens no list");
}

/// The chevron's list holds Highlights and Shadows, each checked by its overlay, and a
/// choice reports that overlay's own action.
#[test]
fn the_chevron_s_list_checks_each_overlay_and_sets_it() {
    for (on, chosen, id) in [
        ([true, false], "Shadows", "clipping-shadows"),
        ([false, true], "Highlights", "clipping-highlights"),
    ] {
        let mut harness = standard(Bench::new(on));
        harness.run();
        harness.get_by_role_and_label(Role::Button, CHEVRON).click();
        harness.run();
        assert!(list_open(&harness), "{on:?}");
        let expanded = harness.get_by_role_and_label(Role::Button, CHEVRON);
        assert_eq!(expanded.accesskit_node().data().is_expanded(), Some(true));
        let check = |on: bool| Some(if on { Toggled::True } else { Toggled::False });
        assert_eq!(
            items(&harness),
            [
                ("Highlights".to_owned(), check(on[0])),
                ("Shadows".to_owned(), check(on[1])),
            ],
            "{on:?}"
        );
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, chosen)
            .click();
        harness.run();
        assert_eq!(harness.state().reported, [ToolbarAction::Button(id)]);
        assert!(!list_open(&harness), "{on:?}: closed as it chose");
    }
}

/// The face and the chevron are two focus stops, Tab going from one to the next; on the
/// focused chevron ↓, Enter and Space each open the list.
#[test]
fn the_list_opens_from_the_keyboard() {
    for key in [Key::ArrowDown, Key::Enter, Key::Space] {
        let mut harness = standard(Bench::new([false; 2]));
        harness.run();
        harness.get_by_role_and_label(Role::Button, FACE).focus();
        harness.run();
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

/// With labels the chevron stands inside the face's column at its icon's right, as high as
/// the icon, the icon centred over its word; in Touch mode, 44 points wide, after the face.
#[test]
fn with_labels_the_chevron_stands_at_the_icon_s_right() {
    for mode in [Mode::Standard, Mode::Touch] {
        let mut harness = bar(
            Bench::new([false; 2]),
            Builtin::Dark,
            mode,
            500.0,
            1.0,
            egui::os::OperatingSystem::Nix,
        );
        harness.run();
        let rect = |name| harness.get_by_role_and_label(Role::Button, name).rect();
        let (face, chevron) = (rect(FACE), rect(CHEVRON));
        if mode == Mode::Standard {
            // The icon, 22 points, centred on the face.
            assert_eq!(
                chevron.left(),
                face.center().x + 11.0,
                "{chevron:?}, {face:?}"
            );
            assert_eq!(chevron.height(), 22.0);
            assert!(face.contains_rect(chevron), "{chevron:?}, {face:?}");
        } else {
            assert_eq!(chevron.left(), face.right(), "{chevron:?}, {face:?}");
        }
    }
}

/// With the list open, a press of either button on the face's word under the chevron
/// closes the list, as a press anywhere else on the face does, leaving the chevron
/// unfocused; the primary runs the face.
#[test]
fn the_face_s_word_under_the_chevron_closes_the_list() {
    for button in [PointerButton::Primary, PointerButton::Secondary] {
        let mut harness = standard(Bench::new([false; 2]));
        harness.run();
        harness.get_by_role_and_label(Role::Button, CHEVRON).click();
        harness.run();
        assert!(list_open(&harness), "{button:?}");
        let face = harness.get_by_role_and_label(Role::Button, FACE).rect();
        let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
        let word = egui::pos2(chevron.rect().center().x, face.bottom() - 4.0);
        press_at(&mut harness, word, button, Modifiers::NONE);
        assert!(!list_open(&harness), "{button:?}: closed");
        let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
        assert!(!chevron.accesskit_node().is_focused(), "{button:?}");
        if button == PointerButton::Primary {
            assert_eq!(
                harness.state().reported,
                [ToolbarAction::Button("clipping")]
            );
        }
    }
}

/// In Touch mode a tap on the chevron opens the list.
#[test]
fn a_tap_opens_the_list_in_touch_mode() {
    let mut harness = bar(
        Bench::new([false; 2]),
        Builtin::Dark,
        Mode::Touch,
        500.0,
        1.0,
        egui::os::OperatingSystem::Nix,
    );
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Button, CHEVRON)
        .rect()
        .center();
    tap(&mut harness, at);
    assert!(list_open(&harness));
}

/// Until the action can run, no photo live, the face and the chevron are drawn disabled and
/// a press on the chevron opens nothing.
#[test]
fn both_are_disabled_until_the_action_can_run() {
    let mut harness = standard(Bench {
        enabled: false,
        ..Bench::new([false; 2])
    });
    harness.run();
    for name in [FACE, CHEVRON] {
        let node = harness.get_by_role_and_label(Role::Button, name);
        assert!(node.accesskit_node().is_disabled(), "{name}");
    }
    let at = harness
        .get_by_role_and_label(Role::Button, CHEVRON)
        .rect()
        .center();
    press_at(&mut harness, at, PointerButton::Primary, Modifiers::NONE);
    assert!(!list_open(&harness));
    assert!(harness.state().reported.is_empty());
}

/// No right-click of its own: a right-click on the chevron asks for the toolbar menu and
/// opens no list; on the Mac a Control-click is its own click, opening the list alone, as
/// on ».
#[test]
fn a_right_click_asks_for_the_toolbar_menu_a_control_click_opens_the_list() {
    let mut harness = bar(
        Bench::new([false; 2]),
        Builtin::Dark,
        Mode::Standard,
        400.0,
        1.0,
        egui::os::OperatingSystem::Mac,
    );
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Button, CHEVRON)
        .rect()
        .center();
    press_at(&mut harness, at, PointerButton::Secondary, Modifiers::NONE);
    assert!(!list_open(&harness));
    let asked = &harness.state().reported;
    assert!(
        matches!(asked.as_slice(), [ToolbarAction::ContextMenu(menu)] if menu.entry == Some(1)),
        "{asked:?}"
    );
    harness.state_mut().reported.clear();
    let control = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    press_at(&mut harness, at, PointerButton::Primary, control);
    assert!(list_open(&harness));
    assert!(harness.state().reported.is_empty());
}

/// The default Toolbar's end with Clipping warnings' highlights on alone, the face not
/// pressed, then its list open, at twice the size in the dark and the light theme.
#[test]
fn the_button_and_its_list_are_photographed() {
    let mut results = SnapshotResults::new();
    for (which, theme) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        let mut harness = bar(
            Bench::new([true, false]),
            which,
            Mode::Standard,
            360.0,
            2.0,
            egui::os::OperatingSystem::Nix,
        );
        harness.run();
        harness.snapshot(format!("toolbar-clipping-{theme}"));
        harness.get_by_role_and_label(Role::Button, CHEVRON).click();
        harness.run();
        // The pointer away, so it hides nothing.
        harness.remove_cursor();
        harness.run();
        harness.snapshot(format!("toolbar-clipping-list-{theme}"));
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}
