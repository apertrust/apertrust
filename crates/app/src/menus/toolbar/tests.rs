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

use apertrust_ui::{Locale, Translator, popup};
use eframe::egui::{self, Rect, os::OperatingSystem};

use super::*;
use crate::actions::{ActionId, Keymap, State};
use crate::menus::context::{Place, Target, context};
use crate::testing::actions::{bound, registry, without};
use crate::testing::menus::{PLATFORMS, everything, guide_lines, placed};

/// Each line of `menu` as (id, words, enabled, checked, tip), a line between groups as
/// `-`; none may show its keys.
#[allow(
    clippy::type_complexity,
    reason = "a line's parts, as the test reads them"
)]
fn toolbar_lines(
    menu: &popup::Request,
) -> Vec<(String, String, bool, Option<bool>, Option<String>)> {
    (menu.entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => {
                assert!(item.shortcut.is_none(), "{} shows its keys", item.id);
                let (id, text) = (item.id.clone(), item.text.clone());
                (id, text, item.enabled, item.checked, item.tip.clone())
            }
            popup::Entry::Separator => ("-".into(), String::new(), false, None, None),
            other => panic!("not a toolbar menu's: {other:?}"),
        })
        .collect()
}

/// The toolbar menu opened on `item`, with `state` on `os`, in British English.
fn toolbar_menu(item: Option<&'static str>, state: &State, os: OperatingSystem) -> popup::Request {
    let ctx = egui::Context::default();
    ctx.set_os(os);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), os);
    let target = Target::Toolbar { item };
    context(
        &ctx,
        Place::Toolbar,
        &target,
        bound(&keymap),
        state,
        Rect::NOTHING,
    )
}

/// Decision 92: on Guides, as on any item and the empty areas, the toolbar menu is the
/// toolbar menu alone, named Toolbar: Toolbar Labels, Customise Toolbar…, a line, Help;
/// none shows its keys, and none of Guides' types is in it.
#[test]
fn guides_opens_the_toolbar_menu_alone() {
    let state = everything();
    for os in PLATFORMS {
        for item in [Some("guides"), Some("undo"), None] {
            let menu = toolbar_menu(item, &state, os);
            assert_eq!(menu.name, "Toolbar", "{os:?} {item:?}");
            let lines = guide_lines(&menu.entries);
            let words: Vec<&str> = lines.iter().map(|line| line.0.as_str()).collect();
            let expected = ["Toolbar Labels", "Customise Toolbar…", "—", "Help"];
            assert_eq!(words, expected, "{os:?} {item:?}");
            assert!(lines.iter().all(|line| line.3.is_none()), "keys shown");
        }
    }
}

/// Decision 92: Guides' list holds darktable's ten types, the one in use checked, a line,
/// then Flip ▸ with its four, disabled while the type takes none; » holds the action
/// itself first, checked while on, then the same, as View › Guides ▸ does.
#[test]
fn guides_list_holds_the_types_then_flip() {
    use apertrust_ui::guides::{Guide, GuideFlip};
    let types = [
        "Grid",
        "Rules of Thirds",
        "Metering",
        "Perspective",
        "Diagonal Method",
        "Harmonious Triangles",
        "Golden Sections",
        "Golden Spiral",
        "Golden Spiral Sections",
        "Golden Mean (All Guides)",
    ];
    let tr = Translator::new(Locale::EnGb);
    for os in PLATFORMS {
        let keymap = Keymap::defaults(registry(), os);
        for (guide, flips) in [(Guide::Perspective, false), (Guide::GoldenSpiral, true)] {
            let mut state = everything();
            state.guide = guide;
            state.guide_flip = GuideFlip::Both;
            let (entries, ids) = guides_list(os, bound(&keymap), &state, &tr);
            let lines = guide_lines(&entries);
            let words: Vec<&str> = lines.iter().map(|line| line.0.as_str()).collect();
            let mut expected = types.to_vec();
            expected.extend(["—", "Flip"]);
            assert_eq!(words, expected, "{os:?}");
            let checked: Vec<&str> = (lines.iter())
                .filter(|line| line.2 == Some(true))
                .map(|line| line.0.as_str())
                .collect();
            let in_use = types[ActionId::GUIDE_TYPES
                .iter()
                .position(|id| registry().action(*id).and_then(|a| a.checked(&state)) == Some(true))
                .expect("a type in use")];
            assert_eq!(checked, [in_use], "{os:?}");
            let popup::Entry::Submenu(flip) = entries.last().expect("Flip ▸") else {
                panic!("no Flip ▸");
            };
            let flip_lines = guide_lines(&flip.entries);
            assert_eq!(flip_lines.len(), 4);
            assert!(flip_lines.iter().all(|line| line.1 == flips), "{guide:?}");
            // Its ids: the ten types and the four flips, no more.
            let held: Vec<&str> = ActionId::GUIDE_TYPES
                .iter()
                .chain(&ActionId::GUIDE_FLIPS)
                .map(|id| id.0)
                .collect();
            assert_eq!(ids, held);
            // Under »: Guides first, a line, the types, a line, Flip ▸.
            let (folded, folded_ids) = guides_folded(os, bound(&keymap), &state, &tr);
            let lines = guide_lines(&folded);
            let words: Vec<&str> = lines.iter().map(|line| line.0.as_str()).collect();
            let mut expected = vec!["Guides", "—"];
            expected.extend(types);
            expected.extend(["—", "Flip"]);
            assert_eq!(words, expected, "{os:?}");
            assert_eq!(folded_ids.first(), Some(&"guides"));
            assert_eq!(folded_ids[1..], ids[..]);
        }
    }
}

/// Decision 92 (and 91): every item of Guides' list, and of what » holds for it, is
/// reachable without the chevron, in the menu bar on every platform.
#[test]
fn every_item_of_guides_list_is_in_the_menu_bar() {
    for os in PLATFORMS {
        let placed = placed(os);
        let list = held(&GUIDES_LIST);
        assert!(!list.is_empty());
        for id in list.iter().chain(&held(&GUIDES)) {
            assert!(placed.contains(id), "{os:?}: {} is in no menu", id.0);
        }
        assert_eq!(held(&GUIDES).first(), Some(&ActionId::GUIDES));
        assert!(!list.contains(&ActionId::GUIDES));
    }
}

/// Out of gamut, the third of the clipping overlays, is the last item of Clipping warnings'
/// Toolbar list and of the viewer bar's Overlays list, after Highlights and Shadows, with no
/// key; its tip, in each language, says what it marks and what brings those colours in, and
/// the other two have none.
#[test]
fn out_of_gamut_is_listed_after_shadows_with_its_tip() {
    let os = OperatingSystem::Mac;
    let keymap = Keymap::defaults(registry(), os);
    let state = everything();
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let tr = Translator::new(locale);
        let list = action_list(ActionId::CLIPPING.0).expect("Clipping warnings' list");
        let toolbar = list_entries(list, os, bound(&keymap), &state, &tr);
        let (overlays, _) = overlays_list(bound(&keymap), &state, os, &tr);
        for entries in [toolbar, overlays] {
            let items: Vec<&popup::Item> = (entries.iter())
                .filter_map(|entry| match entry {
                    popup::Entry::Item(item) if item.id.starts_with("clipping-") => Some(item),
                    _ => None,
                })
                .collect();
            let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
            let expected = ["clipping-highlights", "clipping-shadows", "clipping-gamut"];
            assert_eq!(ids, expected, "{}", locale.id());
            assert!(items.iter().all(|item| item.shortcut.is_none()));
            let tips: Vec<Option<&str>> = items.iter().map(|item| item.tip.as_deref()).collect();
            assert_eq!(
                tips,
                [
                    None,
                    None,
                    Some(tr.text("action-clipping-gamut-tip").as_str())
                ],
                "{}",
                locale.id()
            );
        }
        assert!(tr.has("action-clipping-gamut-tip"), "{}", locale.id());
        assert!(tr.has("action-clipping-gamut"), "{}", locale.id());
        assert!(tr.has("overlays-name-gamut"), "{}", locale.id());
        assert!(tr.has("overlays-and-four"), "{}", locale.id());
    }
    let words = |locale| Translator::new(locale).text("action-clipping-gamut-tip");
    assert!(words(Locale::EnGb).contains("Colours the export’s profile can’t hold"));
    assert!(words(Locale::EnUs).contains("Colors the export’s profile can’t hold"));
    assert!(words(Locale::EnUs).contains("Color Calibration’s gamut compression"));
}

/// The ids of `entries`, a line `-`, a submenu its own id.
fn ids(entries: &[popup::Entry]) -> Vec<String> {
    (entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => item.id.clone(),
            popup::Entry::Submenu(submenu) => submenu.id.clone(),
            _ => "-".to_owned(),
        })
        .collect()
}

/// Decision 92: the customise menu on an item holds Move Left, Move Right and Remove
/// from Toolbar, a line, Add ▸, a line, Reset Toolbar, Toolbar Labels, a line and Done;
/// on empty space the first three are left out. Move Left rests on the first item and
/// Move Right on the last. No item shows its keys.
#[test]
fn the_customise_menu_holds_its_items_in_order() {
    let tr = Translator::new(Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let anchor = Rect::NOTHING;
    let placed = ["import", "undo"];
    let state = |place| State {
        customising: true,
        modal: true,
        dialog: true,
        toolbar_place: place,
        ..everything()
    };
    let on = |place| {
        let request = customise(
            bound(&keymap),
            &state(place),
            OperatingSystem::Nix,
            &tr,
            &placed,
            anchor,
        );
        request.entries
    };
    let item = on(Some((0, 2)));
    assert_eq!(
        ids(&item),
        [
            "toolbar-move-left",
            "toolbar-move-right",
            "toolbar-remove",
            "-",
            TOOLBAR_ADD,
            "-",
            "reset-toolbar",
            "toolbar-labels",
            "-",
            "toolbar-done",
        ]
    );
    let enabled = |entries: &[popup::Entry], id: &str| {
        entries
            .iter()
            .any(|entry| matches!(entry, popup::Entry::Item(item) if item.id == id && item.enabled))
    };
    assert!(!enabled(&item, "toolbar-move-left"));
    assert!(enabled(&item, "toolbar-move-right"));
    assert!(enabled(&item, "toolbar-remove"));
    assert!(enabled(&item, "toolbar-done"));
    assert!(enabled(&item, "toolbar-labels"));
    let last = on(Some((1, 2)));
    assert!(enabled(&last, "toolbar-move-left"));
    assert!(!enabled(&last, "toolbar-move-right"));
    let empty = on(None);
    assert_eq!(
        ids(&empty),
        [
            TOOLBAR_ADD,
            "-",
            "reset-toolbar",
            "toolbar-labels",
            "-",
            "toolbar-done"
        ]
    );
    let keyless = (item.iter()).all(|entry| match entry {
        popup::Entry::Item(item) => item.shortcut.is_none(),
        _ => true,
    });
    assert!(keyless);
    // Reset rests under `--conf workspace`, saying why; Done still runs.
    let given = State {
        workspace_given: true,
        ..state(None)
    };
    let request = customise(
        bound(&keymap),
        &given,
        OperatingSystem::Nix,
        &tr,
        &placed,
        anchor,
    );
    assert!(!enabled(&request.entries, "reset-toolbar"));
    assert!(enabled(&request.entries, "toolbar-done"));
}

/// Decision 92: Add ▸ lists what is not placed in the set's order, the parts, the app's
/// actions, a submenu per tool with items left, then the two spacings, always; what is
/// placed is left out, and a group left empty with its line, so with everything placed
/// it holds the spacings alone. No platform lists a menu button.
#[test]
fn add_lists_what_is_not_placed() {
    let tr = Translator::new(Locale::EnGb);
    let entries = |placed: &[&str]| match add_entry(&tr, placed) {
        popup::Entry::Submenu(submenu) => submenu.entries,
        other => panic!("{other:?}"),
    };
    let added = |entries: &[popup::Entry]| -> Vec<&'static str> {
        let mut found = Vec::new();
        for entry in entries {
            match entry {
                popup::Entry::Item(item) => found.extend(toolbar_added(&item.id)),
                popup::Entry::Submenu(submenu) => {
                    let inner = submenu.entries.iter().filter_map(|entry| match entry {
                        popup::Entry::Item(item) => toolbar_added(&item.id),
                        _ => None,
                    });
                    found.extend(inner);
                }
                _ => {}
            }
        }
        found
    };
    let set: Vec<&'static str> = crate::toolbar::set().iter().map(|p| p.id).collect();
    let nothing = entries(&[]);
    assert_eq!(added(&nothing), set, "everything, in the set's order");
    assert!(!added(&nothing).contains(&"menu-button"));
    let placed = [
        "undo",
        "jobs",
        "import",
        "tool-orientation-rotate_90_clockwise",
        "space",
    ];
    let some = added(&entries(&placed));
    for id in [
        "undo",
        "jobs",
        "import",
        "tool-orientation-rotate_90_clockwise",
    ] {
        assert!(!some.contains(&id), "{id} is placed");
    }
    assert!(some.contains(&"space") && some.contains(&"flexible-space"));
    assert!(
        some.contains(&"tool-orientation-rotate_90_anticlockwise"),
        "Orientation keeps its submenu"
    );
    let everything: Vec<&str> = set.clone();
    let all = entries(&everything);
    assert_eq!(
        ids(&all),
        ["toolbar-add/space", "toolbar-add/flexible-space"]
    );
    // Every tool's submenu holds that tool's items and no other.
    for entry in &nothing {
        if let popup::Entry::Submenu(submenu) = entry {
            let tool = submenu.id.trim_start_matches("toolbar-add/tool-");
            for entry in &submenu.entries {
                let popup::Entry::Item(item) = entry else {
                    continue;
                };
                let id = toolbar_added(&item.id).expect("an item of the set");
                let placed = crate::toolbar::set().iter().find(|p| p.id == id).unwrap();
                let of = matches!(placed.kind, crate::toolbar::Kind::Tool(t) if t == tool);
                assert!(of, "{id} is not {tool}'s");
            }
        }
    }
    assert_eq!(toolbar_added("toolbar-add/menu-button"), None);
    assert_eq!(toolbar_added("toolbar-add/undo"), Some("undo"));
}

/// Decisions 92 and 97: the toolbar menu, named Toolbar, holds Toolbar Labels, checked
/// while the labels are on, Customise Toolbar…, enabled, and Help, a line before it, the
/// same on an item, on the empty
/// areas and on the menu button: no Hide and no Reset Toolbar, since arranging and its
/// reset are the customise mode's alone. None shows keys.
#[test]
fn the_toolbar_menu_holds_its_items_as_their_states_say() {
    let line = |id: &str, text: &str, enabled, checked, tip: &Option<String>| {
        (
            id.to_owned(),
            text.to_owned(),
            enabled,
            checked,
            tip.clone(),
        )
    };
    let rest = |labels| {
        vec![
            line(
                "toolbar-labels",
                "Toolbar Labels",
                true,
                Some(labels),
                &None,
            ),
            line("customise-toolbar", "Customise Toolbar…", true, None, &None),
            line("-", "", false, None, &None),
            line("help", "Help", true, None, &None),
        ]
    };
    for labels in [true, false] {
        let mut state = everything();
        state.checked.set(ActionId::TOOLBAR_LABELS, labels);
        // On Undo, on Linux, and on the empty areas, as on the menu button: the two.
        let menu = toolbar_menu(Some("undo"), &state, OperatingSystem::Nix);
        assert_eq!(menu.name, "Toolbar");
        assert_eq!(toolbar_lines(&menu), rest(labels));
        let menu = toolbar_menu(None, &state, OperatingSystem::Windows);
        assert_eq!(toolbar_lines(&menu), rest(labels));
    }
    // On the Mac, on a tool's item and on the save state, the same two.
    let state = everything();
    for item in ["tool-orientation-rotate_90_clockwise", "save-state"] {
        let mac = toolbar_menu(Some(item), &state, OperatingSystem::Mac);
        let labels = state.checked.contains(ActionId::TOOLBAR_LABELS);
        assert_eq!(toolbar_lines(&mac), rest(labels), "{item}");
    }
    // Under a modal dialog nothing runs: Toolbar Labels and Help rest.
    let modal = State {
        modal: true,
        ..everything()
    };
    let lines = toolbar_lines(&toolbar_menu(Some("undo"), &modal, OperatingSystem::Nix));
    let ids: Vec<&str> = lines.iter().map(|(id, ..)| id.as_str()).collect();
    assert_eq!(ids, ["toolbar-labels", "customise-toolbar", "-", "help"]);
    assert!(
        lines.iter().all(|(_, _, enabled, ..)| !enabled),
        "{lines:?}"
    );
}

/// Decision 92: Reset Toolbar is the customise mode's alone: in its menu, enabled only
/// while the draft differs from the default or the workspace's file holds a list, and
/// disabled, saying why, while `--conf` sets the workspace, as Workspace ▸'s items are;
/// at rest it never runs.
#[test]
fn reset_toolbar_runs_only_while_customising_with_something_to_reset() {
    let tr = Translator::new(Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Mac);
    let reset = |state: &State| {
        let request = customise(
            bound(&keymap),
            state,
            OperatingSystem::Mac,
            &tr,
            &[],
            Rect::NOTHING,
        );
        let line = (request.entries.into_iter()).find_map(|entry| match entry {
            popup::Entry::Item(item) if item.id == "reset-toolbar" => Some(item),
            _ => None,
        });
        let item = line.expect("Reset Toolbar");
        (item.enabled, item.tip)
    };
    let customising = State {
        customising: true,
        modal: true,
        dialog: true,
        ..everything()
    };
    assert_eq!(reset(&customising), (true, None));
    let none = without(customising, &[ActionId::RESET_TOOLBAR]);
    assert_eq!(reset(&none), (false, None));
    let at_rest = registry().action(ActionId::RESET_TOOLBAR).unwrap();
    assert!(
        !at_rest.enabled(&everything()),
        "Reset Toolbar runs at rest"
    );
    for kept in [true, false] {
        let mut given = State {
            workspace_given: true,
            ..customising
        };
        given.can.set(ActionId::RESET_TOOLBAR, kept);
        let (enabled, tip) = reset(&given);
        assert!(!enabled, "kept {kept}");
        let tip = tip.expect("why");
        assert!(tip.contains("--conf"), "{tip}");
    }
}
