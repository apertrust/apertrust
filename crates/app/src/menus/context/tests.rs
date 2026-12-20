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

use apertrust_tools::{
    MenuEntry, MenuItem, Place as Open, ProcessingDefinition, Reset, Section, ToolDefinition,
    utility::UtilityDefinition,
};
use apertrust_ui::{Locale, popup, translator};
use eframe::egui::{self, Rect, os::OperatingSystem};

use super::*;
use crate::actions::{self, ActionId, Keymap, State};
use crate::menus::bar::{BACKGROUND, Lists, Steps, drawn};
use crate::menus::chosen;
use crate::testing::actions::{bound, registry, without};
use crate::testing::menus::{PLATFORMS, everything, items, lines, placed, placed_in};

/// The item naming `action` at `place`, in the section `section` at `order`.
const fn at(place: Open, section: u32, order: u32, action: &'static str) -> MenuItem {
    MenuItem {
        place,
        section: Section(section),
        order,
        entry: MenuEntry::Action(action),
    }
}

/// Every built-in tool's definition.
fn definitions() -> Vec<&'static ProcessingDefinition> {
    let tools = apertrust_tools::TOOLS.iter();
    tools.map(|tool| tool.definition()).collect()
}

fn leak(items: &[MenuItem]) -> &'static [MenuItem] {
    Box::leak(items.to_vec().into_boxed_slice())
}

/// A tool with nothing but `id` and the items it adds to context menus.
fn tool(id: &'static str, menus: &[MenuItem]) -> &'static ProcessingDefinition {
    let menus = leak(menus);
    Box::leak(Box::new(ProcessingDefinition {
        tool: ToolDefinition {
            id,
            tabs: &[],
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus,
            toolbar: &[],
            cursors: &[],
            shortcuts: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        version: 1,
        layers: false,
        auto_adjust: None,
        auto_adjust_excludes: &[],
        switched: false,
        always_on: false,
        reads_stage: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        adjust: &[],
        followed: &[],
        kept: &[],
        mapping: &[],
        follows_actions: &[],
        show_as: &[],
        readouts: &[],
        controls: &[],
        preset_rows: &[],
        views: &[],
        pickers: &[],
        facts: None,
    }))
}

/// Decision 91: every utility's items are within a tool's limits, each a registry
/// action, and those of the photo's and a thumbnail's menus in the menu bar on every
/// platform, so none is reached by a right-click alone; ⋯'s are reached in ⋯
/// (decision 93). Every tool's names its action in the registry.
#[test]
fn every_utility_s_item_is_within_the_limits_and_in_the_menu_bar() {
    let in_menus = |action: &str| {
        chosen(registry(), action)
            .is_some_and(|id| PLATFORMS.iter().all(|os| placed(*os).contains(&id)))
    };
    // What the check refuses: an action in no menu, one the registry lacks.
    assert!(in_menus(ActionId::RESET.0));
    assert!(!in_menus(ActionId::RESTART.0));
    assert!(!in_menus("no-such-action"));
    for utility in apertrust_tools::utility::UTILITIES {
        assert_eq!(
            apertrust_tools::check_menus(utility.tool.menus),
            Ok(()),
            "{}",
            utility.tool.id
        );
        for item in utility.tool.menus {
            for action in item.entry.actions() {
                let id = utility.tool.id;
                assert!(
                    chosen(registry(), action).is_some(),
                    "{id}: {action} is no registry action"
                );
                let reached = item.place == Open::Options || in_menus(action);
                assert!(reached, "{id}: {action}");
            }
            // A tool's sections, History's Reset alone first in Edit's.
            let reset = (utility.tool.id, item.section, item.order, item.entry)
                == ("history", Section::EDIT, 100, MenuEntry::Action("reset"));
            if !reset {
                let placed = apertrust_tools::check_section(item);
                assert_eq!(placed, Ok(()), "{}: {item:?}", utility.tool.id);
            }
        }
    }
    // History adds Reset alone to the photo's and a thumbnail's menus, and its ⋯ holds
    // its four.
    let history = apertrust_tools::utility::utility("history").unwrap();
    let at = |place| {
        (history.tool.menus.iter())
            .filter(|item| item.place == place)
            .map(|item| item.entry)
            .collect::<Vec<_>>()
    };
    for place in [Open::Photo, Open::Thumbnail] {
        assert_eq!(
            at(place),
            [MenuEntry::Action(ActionId::RESET.0)],
            "{place:?}"
        );
    }
    let options = [
        ActionId::COMPRESS_HISTORY,
        ActionId::TRUNCATE_HISTORY,
        ActionId::CREATE_STYLE,
        ActionId::DISCARD_HISTORY,
    ];
    assert_eq!(at(Open::Options), options.map(|id| MenuEntry::Action(id.0)));
    assert_eq!(history.tool.menus.len(), 6);
    for tool in definitions() {
        for action in tool.tool.menus.iter().flat_map(|item| item.entry.actions()) {
            let id = actions::tool_action(tool.tool.id, action).0;
            assert!(
                chosen(registry(), id).is_some(),
                "{id} is no registry action"
            );
        }
    }
}

/// What tools and utilities add to a place: each item there with its section and
/// order, the tools' as their registry actions; in ⋯ only its own tool's.
#[test]
fn tools_and_utilities_add_their_items_at_their_places() {
    let first = tool(
        "first",
        &[
            at(Open::Photo, 1000, 200, "auto"),
            at(Open::Options, 1000, 100, "auto"),
            at(Open::Photo, 5000, 100, "pick"),
        ],
    );
    let second = tool("second", &[at(Open::Thumbnail, 2000, 200, "level")]);
    let utilities = [UtilityDefinition {
        tool: ToolDefinition {
            id: "history",
            tabs: &[],
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::None,
            presets: false,
            open_at_first: false,
            menus: leak(&[
                at(Open::Photo, 1000, 100, "reset"),
                at(Open::Options, 4000, 100, "reset"),
            ]),
            toolbar: &[],
            cursors: &[],
            shortcuts: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        icon: "grid",
        measures: None,
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    }];
    let tools = [first, tool("none", &[]), second];
    let ids = |place, target: Target| -> Vec<(u32, u32, String)> {
        let added = added(place, &target, &tools, &utilities).into_iter();
        added
            .map(|item| (item.section.0, item.order, item.actions.join(",")))
            .collect()
    };
    let id = |section, order, action: &str| (section, order, action.to_string());
    assert_eq!(
        ids(Open::Photo, Target::Photo { point: None }),
        [
            id(1000, 200, "tool-first-auto"),
            id(5000, 100, "tool-first-pick"),
            id(1000, 100, "reset"),
        ]
    );
    assert_eq!(
        ids(Open::Thumbnail, Target::Selection),
        [id(2000, 200, "tool-second-level")]
    );
    assert_eq!(
        ids(Open::Options, Target::Tool("first")),
        [id(1000, 100, "tool-first-auto")]
    );
    assert_eq!(
        ids(Open::Options, Target::Tool("history")),
        [id(4000, 100, "reset")]
    );
    assert!(ids(Open::Options, Target::Tool("second")).is_empty());
}

/// Decision 91: the app's items in ⋯ sit in Edit's section below order 200, where a
/// tool's own may start, so no tool's item there falls between them or clashes with
/// one. 200 is where `check_section` lets a tool's item in Edit's section start.
#[test]
fn the_app_s_options_items_sit_in_edit_below_a_tool_s() {
    let tool_s = |order| apertrust_tools::check_section(&at(Open::Options, 1000, order, "a"));
    assert!(tool_s(200).is_ok());
    assert!(tool_s(199).is_err());
    let below = |item: &MenuItem| item.section == Section::EDIT && item.order < 200;
    let options = APP_ITEMS.iter().filter(|item| item.place == Open::Options);
    let ids: Vec<&str> = options
        .clone()
        .flat_map(|item| item.entry.actions().iter().copied())
        .collect();
    assert_eq!(
        ids,
        [
            ActionId::SECTION_RESET.0,
            ActionId::SECTION_COPY_SETTINGS.0,
            ActionId::SECTION_PASTE_SETTINGS.0
        ]
    );
    for item in options {
        assert!(below(item), "{item:?}");
    }
}

/// The menu lists the app's items and the added ones together by section, then order,
/// a line wherever the section changes: a tool's item may sit between two of the
/// app's sections, or before them all.
#[test]
fn a_menu_sorts_its_items_by_section_and_order_with_a_line_between_sections() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let added = |section, order, action: &str| Added {
        section: Section(section),
        order,
        title: None,
        actions: vec![action.into()],
    };
    let menu = built(
        Place::Open(Open::Photo),
        &Target::Photo { point: None },
        &[
            added(5000, 100, "undo"),
            added(1000, 200, "redo"),
            added(1000, 100, "reset"),
            added(2500, 100, "show-log"),
        ],
        bound(&Keymap::defaults(registry(), OperatingSystem::Nix)),
        &State {
            photos: 1,
            ..everything()
        },
        &Steps::default(),
        (OperatingSystem::Nix, &translator(&ctx)),
        Rect::NOTHING,
    );
    let ids: Vec<String> = lines(&menu).into_iter().map(|(id, ..)| id).collect();
    assert_eq!(
        ids,
        [
            "reset",
            "menu-rating",
            "menu-colour-label",
            "redo",
            "-",
            "export",
            "-",
            "show-log",
            "-",
            "menu-background",
            "-",
            "undo"
        ]
    );
}

/// Every item's section and order at a place, the app's and those `tools` and
/// `utilities` add, that another item there has too.
fn clashes(
    place: Open,
    target: Target,
    tools: &[&ProcessingDefinition],
    utilities: &[UtilityDefinition],
) -> Vec<(Section, u32)> {
    let app = (APP_ITEMS.iter())
        .filter(|item| item.place == place)
        .map(|item| (item.section, item.order));
    let added = added(place, &target, tools, utilities).into_iter();
    let mut keys: Vec<_> = app
        .chain(added.map(|item| (item.section, item.order)))
        .collect();
    keys.sort();
    let twice = keys.windows(2).filter(|pair| pair[0] == pair[1]);
    twice.map(|pair| pair[0]).collect()
}

/// Decision 91: no two items in one place share a section and an order, the app's and
/// every tool's and utility's together, so their order is never left to chance; in ⋯
/// each tool's own with the app's.
#[test]
fn no_two_items_in_a_place_share_a_section_and_an_order() {
    let tools = definitions();
    let utilities = apertrust_tools::utility::UTILITIES;
    let mut targets = vec![
        (Open::Photo, Target::Photo { point: None }),
        (Open::Thumbnail, Target::Selection),
    ];
    let ids = (tools.iter().map(|definition| definition.tool.id))
        .chain(utilities.iter().map(|u| u.tool.id));
    targets.extend(ids.map(|id| (Open::Options, Target::Tool(id))));
    for (place, target) in targets {
        let clashes = clashes(place, target, &tools, utilities);
        assert!(clashes.is_empty(), "{place:?} {target:?}: {clashes:?}");
    }
    // What the check refuses: a tool's item where the app's Export… is.
    let export = tool("export", &[at(Open::Photo, 2000, 100, "send")]);
    assert_eq!(
        clashes(Open::Photo, Target::Photo { point: None }, &[export], &[]),
        [(Section::EXPORT, 100)]
    );
}

/// `groups`, each a group of actions' ids, as the context menu at `place` on `target`
/// shows them with `state`, on Linux in British English: each a section of its own,
/// after the app's.
fn context_menu(place: Open, target: Target, groups: &[&[&str]], state: &State) -> popup::Request {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let mut added = Vec::new();
    for (section, group) in (5000..).step_by(1000).zip(groups) {
        for (order, id) in (100..).step_by(100).zip(group.iter()) {
            added.push(Added {
                section: Section(section),
                order,
                title: None,
                actions: vec![id.to_string()],
            });
        }
    }
    built(
        Place::Open(place),
        &target,
        &added,
        bound(&Keymap::defaults(registry(), OperatingSystem::Nix)),
        state,
        &Steps::default(),
        (OperatingSystem::Nix, &translator(&ctx)),
        Rect::NOTHING,
    )
}

/// Decision 91: in the photo's and a thumbnail's menus, the app's items with them, an item
/// that cannot run is hidden, and its group with it, unless the photo is not yet live,
/// when it is shown disabled, but for one something else stops, its tip saying why
/// (`actions::why_unavailable`; Discard History…'s missing alert stands in, though no
/// tool adds it here); no item shows its key. ⋯ draws one disabled, with its tip, and
/// keys.
#[test]
fn the_photo_s_menu_hides_what_cannot_run_shows_what_waits_disabled_and_no_keys() {
    let groups: &[&[&str]] = &[&["undo", "redo"], &["discard-history"]];
    let line = |id: &str, enabled| (id.to_string(), enabled, false);
    let sep = || line("-", true);
    let bg = || line("menu-background", true);
    // No rating, so its submenus show only while the photo opens, their items disabled.
    let one = State {
        photos: 1,
        rating: None,
        ..everything()
    };
    let cannot = State {
        discard_why: Some("history-discard-no-alert"),
        ..without(
            one,
            &[
                ActionId::RESET,
                ActionId::UNDO,
                ActionId::REDO,
                ActionId::DISCARD_HISTORY,
            ],
        )
    };
    // While the photo just made active opens, which no export takes yet.
    let waiting = State {
        photo: false,
        waiting: true,
        exportable: false,
        ..cannot
    };
    let none = State {
        waiting: false,
        ..waiting
    };
    let photo = Target::Photo { point: None };
    let cases = [
        (
            Open::Photo,
            photo,
            &one,
            vec![
                line("export", true),
                sep(),
                bg(),
                sep(),
                line("undo", true),
                line("redo", true),
                sep(),
                line("discard-history", true),
            ],
        ),
        (
            Open::Photo,
            photo,
            &cannot,
            vec![line("export", true), sep(), bg()],
        ),
        (
            Open::Photo,
            photo,
            &waiting,
            vec![
                line("menu-rating", true),
                line("menu-colour-label", true),
                sep(),
                line("export", false),
                sep(),
                bg(),
                sep(),
                line("undo", false),
                line("redo", false),
            ],
        ),
        (Open::Photo, photo, &none, vec![bg()]),
        (
            Open::Thumbnail,
            Target::Selection,
            &one,
            vec![
                line("export", true),
                sep(),
                line("undo", true),
                line("redo", true),
                sep(),
                line("discard-history", true),
            ],
        ),
        (
            Open::Thumbnail,
            Target::Selection,
            &cannot,
            vec![line("export", true)],
        ),
        (
            Open::Thumbnail,
            Target::Selection,
            &waiting,
            vec![
                line("menu-rating", true),
                line("menu-colour-label", true),
                sep(),
                line("export", false),
                sep(),
                line("undo", false),
                line("redo", false),
            ],
        ),
        (Open::Thumbnail, Target::Selection, &none, vec![]),
    ];
    for (place, target, state, expected) in cases {
        let menu = context_menu(place, target, groups, state);
        assert_eq!(lines(&menu), expected, "{place:?} {state:?}");
    }
    let groups: &[&[&str]] = &[&["undo", "redo"], &["reset"], &["discard-history"]];
    let options = State {
        discard_why: Some("history-discard-no-alert"),
        ..without(everything(), &[ActionId::REDO, ActionId::DISCARD_HISTORY])
    };
    let menu = context_menu(Open::Options, Target::Tool("history"), groups, &options);
    let keyed = |id: &str, enabled, key| (id.to_string(), enabled, key);
    // Reset first, the app's, enabled by the header as its ↺ is (`tool_panel::header::header`).
    assert_eq!(
        lines(&menu),
        [
            keyed("section-reset", false, false),
            sep(),
            keyed("undo", true, true),
            keyed("redo", false, true),
            sep(),
            keyed("reset", true, false),
            sep(),
            keyed("discard-history", false, false),
        ]
    );
    let discard = items(&menu.entries)
        .into_iter()
        .find(|item| item.id == "discard-history")
        .unwrap();
    assert!(discard.tip.is_some());
    assert_eq!(menu.name, "History options");
}

/// A thumbnail's menu opened on one photo, chosen once several are selected, runs no
/// item that acts on one photo alone; the rest run, and Reset with one selected.
#[test]
fn a_stale_reset_from_a_thumbnail_s_menu_runs_not_once_several_are_selected() {
    assert_eq!(chosen_on_thumbnail(ActionId::RESET, 3), None);
    assert_eq!(
        chosen_on_thumbnail(ActionId::RESET, 1),
        Some(ActionId::RESET)
    );
    assert_eq!(
        chosen_on_thumbnail(ActionId::EXPORT, 3),
        Some(ActionId::EXPORT)
    );
}

/// The photo's and a thumbnail's menus as the app opens them (decision 91), by section:
/// History's Reset in Edit's, the app's Export… in Export's and, on the photo,
/// Background ▸ in View's. Reset is hidden from a thumbnail's while several photos are
/// selected, since it acts on one photo alone.
#[test]
fn the_photo_s_and_a_thumbnail_s_menus_hold_reset_export_and_background_in_order() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let open = |place, target: Target, state: &State| {
        let place = Place::Open(place);
        context(&ctx, place, &target, bound(&keymap), state, Rect::NOTHING)
    };
    let words = |menu: &popup::Request| -> Vec<String> {
        let line = |entry: &popup::Entry| match entry {
            popup::Entry::Item(item) => item.text.clone(),
            popup::Entry::Submenu(submenu) => format!("{} ▸", submenu.text),
            popup::Entry::Heading(text) | popup::Entry::Group(text) => text.clone(),
            popup::Entry::Separator => "-".into(),
        };
        menu.entries.iter().map(line).collect()
    };
    let one = State {
        photos: 1,
        exported: 1,
        ..everything()
    };
    let photo = Target::Photo {
        point: Some([0.5, 0.5]),
    };
    let menu = open(Open::Photo, photo, &one);
    assert_eq!(menu.name, "Photo");
    assert_eq!(
        words(&menu),
        [
            "Reset",
            "Rating ▸",
            "Colour Label ▸",
            "-",
            "Export…",
            "-",
            "Background ▸",
            "Orientation ▸"
        ]
    );
    // Orientation's buttons, in their order, as its submenu.
    let orientation = match menu.entries.last() {
        Some(popup::Entry::Submenu(submenu)) => submenu,
        other => panic!("not Orientation ▸: {other:?}"),
    };
    let buttons: Vec<&str> = (orientation.entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => item.id.as_str(),
            other => panic!("not a button's: {other:?}"),
        })
        .collect();
    assert_eq!(
        buttons,
        [
            "tool-orientation-rotate_90_anticlockwise",
            "tool-orientation-rotate_90_clockwise",
            "tool-orientation-flip_horizontally",
            "tool-orientation-flip_vertically"
        ]
    );
    // On a photo open for viewing only, neither Reset, the rating nor Orientation's
    // buttons can run, and they go, their submenus with them.
    let viewing = State {
        editable: false,
        view_only: true,
        rating: None,
        ..one
    };
    let menu = open(Open::Photo, photo, &viewing);
    assert_eq!(words(&menu), ["Export…", "-", "Background ▸"]);
    // Nor while it loads: what waits for it to go live would never run there.
    let loading = State {
        waiting: true,
        ..viewing
    };
    let menu = open(Open::Photo, photo, &loading);
    assert_eq!(words(&menu), ["Export…", "-", "Background ▸"]);
    let menu = open(Open::Thumbnail, Target::Selection, &one);
    assert_eq!(menu.name, "Thumbnail");
    assert_eq!(
        words(&menu),
        ["Reset", "Rating ▸", "Colour Label ▸", "-", "Export…"]
    );
    // Several selected: a thumbnail's acts on them, and Reset on one alone; the photo's
    // on the active photo, as Edit › Reset does.
    let several = State {
        photos: 2,
        exported: 2,
        ..one
    };
    let menu = open(Open::Thumbnail, Target::Selection, &several);
    assert_eq!(
        words(&menu),
        ["Rating ▸", "Colour Label ▸", "-", "Export 2 Photos…"]
    );
    let menu = open(Open::Photo, photo, &several);
    assert_eq!(words(&menu)[0], "Reset");
    // Nothing to reset: hidden.
    let unedited = without(one, &[ActionId::RESET]);
    let menu = open(Open::Photo, photo, &unedited);
    let rating = ["Rating ▸", "Colour Label ▸", "-"];
    let rest = ["Export…", "-", "Background ▸", "Orientation ▸"];
    assert_eq!(words(&menu), [&rating[..], &rest[..]].concat());
}

/// Decision 94: the batch bar holds a thumbnail's items as for several photos, Reset left
/// out with one selected, and an item that cannot run drawn disabled where the menu hides
/// it, so the bar's buttons stay put.
#[test]
fn the_batch_bar_holds_a_thumbnail_s_items_for_several_photos_disabled_where_they_cannot_run() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    // Each entry's words and whether it can run, a submenu's while any of its items can.
    let shown = |state: &State| -> Vec<(String, bool)> {
        let line = |entry: &popup::Entry| match entry {
            popup::Entry::Item(item) => (item.text.clone(), item.enabled),
            popup::Entry::Submenu(submenu) => {
                let runs = submenu.entries.iter().any(|entry| match entry {
                    popup::Entry::Item(item) => item.enabled,
                    _ => false,
                });
                (format!("{} ▸", submenu.text), runs)
            }
            popup::Entry::Heading(text) | popup::Entry::Group(text) => (text.clone(), false),
            popup::Entry::Separator => ("-".into(), true),
        };
        batch(&ctx, bound(&keymap), state)
            .iter()
            .map(line)
            .collect()
    };
    let entry = |words: &str, runs: bool| (words.to_owned(), runs);
    let one = State {
        photos: 1,
        exported: 1,
        ..everything()
    };
    assert_eq!(
        shown(&one),
        [
            entry("Rating ▸", true),
            entry("Colour Label ▸", true),
            entry("-", true),
            entry("Export…", true)
        ]
    );
    // No rating to change: its submenus stay, resting.
    let unrated = State {
        rating: None,
        ..one
    };
    assert_eq!(
        shown(&unrated),
        [
            entry("Rating ▸", false),
            entry("Colour Label ▸", false),
            entry("-", true),
            entry("Export…", true)
        ]
    );
}

/// The photo's Background ▸ is View › Background's items, in its order, so the two
/// never differ.
#[test]
fn the_photo_s_background_submenu_is_view_background_s_items() {
    let background = APP_ITEMS.iter().find_map(|item| match item.entry {
        MenuEntry::Submenu { title, actions } if title == BACKGROUND.title => Some(actions),
        _ => None,
    });
    let mut menu_bar = Vec::new();
    placed_in(&BACKGROUND, OperatingSystem::Nix, &mut menu_bar);
    let menu_bar: Vec<&str> = menu_bar.iter().map(|id| id.0).collect();
    assert_eq!(background, Some(&menu_bar[..]));
}

/// A line or a submenu left with nothing by hidden items goes with them, and every
/// key with them.
#[test]
fn a_context_menu_drops_the_lines_and_submenus_its_hidden_items_leave() {
    let item = |id: &str, enabled| {
        popup::Entry::from(popup::Item::new(id, id).enabled(enabled).shortcut("Ctrl+K"))
    };
    let submenu = |entries| popup::Entry::from(popup::Submenu::new("sub", "Sub", entries));
    let entries = vec![
        popup::Entry::Separator,
        item("gone", false),
        popup::Entry::Separator,
        submenu(vec![item("gone-too", false), popup::Entry::Separator]),
        popup::Entry::Separator,
        item("kept", true),
        popup::Entry::Separator,
        submenu(vec![item("inner", true)]),
        popup::Entry::Separator,
    ];
    let kept = pared(entries.clone(), false);
    assert_eq!(
        kept,
        [
            popup::Item::new("kept", "kept").into(),
            popup::Entry::Separator,
            submenu(vec![popup::Item::new("inner", "inner").into()]),
        ]
    );
    // Waiting, the disabled items stay, still without keys.
    let waiting = pared(entries, true);
    assert_eq!(items(&waiting).len(), 4);
    assert!(items(&waiting).iter().all(|item| item.shortcut.is_none()));
}

/// Decision 91's cap: the photo's and a thumbnail's menus, with every item every tool
/// and utility adds there shown, hold at most 16 items, a submenu one, its own children
/// held by `MOST_IN_SUBMENU`. An item past it needs a decision.
#[test]
fn the_photo_s_and_a_thumbnail_s_menus_hold_at_most_16_items() {
    for (place, target) in [
        (
            Open::Photo,
            Target::Photo {
                point: Some([0.5, 0.5]),
            },
        ),
        (Open::Thumbnail, Target::Selection),
    ] {
        let tools = definitions();
        let added = added(place, &target, &tools, apertrust_tools::utility::UTILITIES);
        // The app's own submenus within the submenu's cap, as a tool's are checked.
        let most = apertrust_tools::MOST_IN_SUBMENU;
        for item in app_items(place, &target) {
            assert!(item.actions.len() <= most, "{place:?}: {item:?}");
        }
        let all = app_items(place, &target).into_iter().chain(added);
        let count = all.count();
        assert!(count <= 16, "{place:?} holds {count} items");
    }
}

/// A History step's menu (decision 91), named by its step: Go to Step and Show Tool,
/// a line, then Compress up to Here and Truncate after Here, each with no key and its
/// tip, enabled from the step: none without one, as from the keys; Go to Step not on
/// the end, Truncate after Here not with nothing after it, and the three that change
/// the edit not while the photo takes none, Show Tool still opening the tool.
#[test]
fn a_step_s_menu_holds_its_four_items_enabled_from_the_step() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let target = Target::Step { number: 3 };
    let open = |state: &State| {
        context(
            &ctx,
            Place::Step,
            &target,
            bound(&keymap),
            state,
            Rect::NOTHING,
        )
    };
    let lines = |menu: &popup::Request| -> Vec<(String, bool)> {
        let line = |entry: &popup::Entry| match entry {
            popup::Entry::Item(item) => {
                assert!(item.shortcut.is_none() && item.tip.is_some(), "{item:?}");
                (item.text.clone(), item.enabled)
            }
            popup::Entry::Separator => ("-".into(), true),
            other => panic!("not a step's item: {other:?}"),
        };
        menu.entries.iter().map(line).collect()
    };
    let line = |words: &str, enabled| (words.to_owned(), enabled);
    let stepping = actions::Stepping {
        end: false,
        tool: true,
        truncate: true,
    };
    let on = State {
        step: Some(stepping),
        ..everything()
    };
    let menu = open(&on);
    assert_eq!(menu.name, "Step 3");
    assert_eq!(
        lines(&menu),
        [
            line("Go to Step", true),
            line("Show Tool", true),
            line("-", true),
            line("Compress up to Here", true),
            line("Truncate after Here", true),
        ]
    );
    let enabled = |state: &State| -> Vec<bool> {
        let menu = open(state);
        let items = lines(&menu).into_iter().filter(|(words, _)| words != "-");
        items.map(|(_, enabled)| enabled).collect()
    };
    let at_end = State {
        step: Some(actions::Stepping {
            end: true,
            truncate: false,
            ..stepping
        }),
        ..on
    };
    assert_eq!(enabled(&at_end), [false, true, true, false]);
    let no_tool = State {
        step: Some(actions::Stepping {
            tool: false,
            ..stepping
        }),
        ..on
    };
    assert_eq!(enabled(&no_tool), [true, false, true, true]);
    // Open for viewing only, or not yet live: no edit taken, so nothing compresses.
    let viewing = State {
        editable: false,
        view_only: true,
        ..without(
            on,
            &[
                ActionId::COMPRESS_HISTORY,
                ActionId::STEP_COMPRESS,
                ActionId::TRUNCATE_HISTORY,
            ],
        )
    };
    assert_eq!(enabled(&viewing), [false, true, false, false]);
    let modal = State { modal: true, ..on };
    assert_eq!(enabled(&modal), [false; 4]);
    assert_eq!(enabled(&everything()), [false; 4]);
}

/// A job's row's menu (decision 91), named Job: Cancel, a line, then Show in Folder,
/// worded as the platform's file manager is, and Copy Error, each shown only where its
/// job allows it and with no key, whatever else the state says; none where it allows
/// nothing, as for a row with no menu.
#[test]
fn a_job_s_menu_holds_only_what_its_job_allows() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let tr = translator(&ctx);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let show = tr.text(crate::reveal::FILE_MANAGER.show_message());
    let open = |cancel, show, copy, state: &State| {
        let target = Target::Job(actions::JobItems { cancel, show, copy });
        context(
            &ctx,
            Place::Job,
            &target,
            bound(&keymap),
            state,
            Rect::NOTHING,
        )
    };
    let lines = |menu: &popup::Request| -> Vec<String> {
        let line = |entry: &popup::Entry| match entry {
            popup::Entry::Item(item) => {
                assert!(item.enabled && item.shortcut.is_none(), "{item:?}");
                item.text.clone()
            }
            popup::Entry::Separator => "-".into(),
            other => panic!("not a job's item: {other:?}"),
        };
        menu.entries.iter().map(line).collect()
    };
    let all = open(true, true, true, &everything());
    assert_eq!(all.name, "Job");
    assert_eq!(lines(&all), ["Cancel", "-", show.as_str(), "Copy Error"]);
    // The main window's state stops none of them: the jobs window is beside any dialog.
    let modal = State {
        modal: true,
        dialog: true,
        dialog_window: true,
        ..everything()
    };
    // What the job allows, Cancel, Show in Folder and Copy Error, and the menu.
    type Case<'a> = ((bool, bool, bool), &'a [&'a str]);
    let cases: [Case; 5] = [
        ((true, false, false), &["Cancel"]),
        ((true, true, false), &["Cancel", "-", show.as_str()]),
        ((false, true, false), &[show.as_str()]),
        ((false, false, true), &["Copy Error"]),
        ((false, true, true), &[show.as_str(), "Copy Error"]),
    ];
    for ((cancel, shows, copy), expected) in cases {
        for state in [everything(), modal] {
            let menu = open(cancel, shows, copy, &state);
            assert_eq!(lines(&menu), expected, "{cancel} {shows} {copy}");
        }
    }
    assert!(open(false, false, false, &everything()).entries.is_empty());
    // From anywhere else, with no job, none of them runs.
    for id in [
        ActionId::JOB_CANCEL,
        ActionId::JOB_SHOW_IN_FOLDER,
        ActionId::JOB_COPY_ERROR,
    ] {
        let action = registry().action(id).expect("declared");
        assert!(!action.enabled(&everything()), "{}", id.0);
        assert!(action.keys.is_empty(), "{}", id.0);
    }
}

/// The surround's menu is View › Background's items alone, as it was before the
/// places: each background checked as chosen, enabled, with no line, named Background.
#[test]
fn the_surround_s_menu_is_view_background_s_items() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let state = everything();
    let anchor = Rect::from_min_size(egui::pos2(30.0, 40.0), egui::Vec2::ZERO);
    let menu = context(
        &ctx,
        Place::Surround,
        &Target::App,
        bound(&keymap),
        &state,
        anchor,
    );
    let tr = translator(&ctx);
    let background = drawn(
        &BACKGROUND,
        OperatingSystem::Nix,
        bound(&keymap),
        &state,
        Lists::default(),
        &Steps::default(),
        &tr,
    );
    assert_eq!(
        menu,
        popup::Request::pull_down(anchor, "Background", background.entries)
    );
    let words: Vec<(&str, Option<bool>)> = menu
        .entries
        .iter()
        .map(|entry| match entry {
            popup::Entry::Item(item) if item.enabled && item.shortcut.is_none() => {
                (item.text.as_str(), item.checked)
            }
            other => panic!("not a background's item: {other:?}"),
        })
        .collect();
    assert_eq!(
        words,
        [
            ("Black", Some(false)),
            ("Very dark", Some(false)),
            ("Dark", Some(true)),
            ("Medium", Some(false)),
            ("Light", Some(false)),
            ("White", Some(false)),
        ]
    );
}

/// Decision 91: the Browser's own menu, on its empty space, is Select All and Select
/// None, a line, then the browser bar's options menu exactly as the browser bar builds
/// its own, both from `BrowserBarAction::OPTIONS`. Compared as each is built, the bar's
/// as its right-click hands it to the popup service, so neither can drift from the
/// other.
#[test]
fn the_browser_s_menu_is_select_all_select_none_then_the_browser_bar_s_options() {
    use std::sync::{Arc, Mutex};

    use apertrust_ui::Theme;
    use apertrust_ui::components::{Browser, BrowserPosition, Thumb};
    use apertrust_ui::testing::harness;
    use egui_kittest::kittest::Queryable as _;

    /// A popup service that takes every request, keeping them.
    struct Recording(Mutex<Vec<popup::Request>>);

    impl popup::Service for Recording {
        fn takes(&self, _: &popup::Request) -> bool {
            true
        }

        fn open(&self, _: egui::Id, request: popup::Request) {
            self.0.lock().unwrap().push(request);
        }
    }

    let state = State {
        browser: crate::settings::BrowserSettings {
            labels: false,
            position: BrowserPosition::Right,
            ..crate::settings::BrowserSettings::default()
        },
        ..everything()
    };
    let recording = Arc::new(Recording(Mutex::new(Vec::new())));
    let service = recording.clone();
    let browser = state.browser;
    let mut harness = harness()
        .with_size(egui::vec2(900.0, 360.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::default());
            popup::install(ctx, service.clone());
        })
        .build_ui(move |ui| {
            let thumb = |_| Thumb {
                name: "IMG_0001.ARW",
                edited: false,
                status: None,
                selected: false,
                picture: None,
                no_preview: false,
                rating: None,
            };
            Browser::new(3, None, thumb)
                .labels(browser.labels)
                .position(browser.position)
                .show(ui);
        });
    harness.run();
    let at = harness
        .get_by_role_and_label(egui::accesskit::Role::Toolbar, "Browser bar")
        .rect()
        .center();
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();
    let bar = recording.0.lock().unwrap().last().cloned();
    let bar = bar.expect("the browser bar's options menu");

    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let menu = context(
        &harness.ctx,
        Place::Browser,
        &Target::App,
        bound(&keymap),
        &state,
        Rect::NOTHING,
    );
    assert_eq!(menu.name, "Browser");
    let (select, options) = menu.entries.split_at(3);
    assert_eq!(options, bar.entries);
    // Each line's id, words, whether it is enabled and checked, and whether it shows
    // keys, a submenu's after it.
    fn flat(entries: &[popup::Entry]) -> Vec<(String, String, bool, Option<bool>, bool)> {
        let mut lines = Vec::new();
        for entry in entries {
            match entry {
                popup::Entry::Item(item) => lines.push((
                    item.id.clone(),
                    item.text.clone(),
                    item.enabled,
                    item.checked,
                    item.shortcut.is_some(),
                )),
                popup::Entry::Separator => {
                    lines.push(("-".into(), String::new(), false, None, false));
                }
                popup::Entry::Heading(text) | popup::Entry::Group(text) => {
                    lines.push(("#".into(), text.clone(), false, None, false));
                }
                popup::Entry::Submenu(submenu) => {
                    let (id, text) = (submenu.id.clone(), submenu.text.clone());
                    lines.push((id, text, true, None, false));
                    lines.extend(flat(&submenu.entries));
                }
            }
        }
        lines
    }
    let line = |id: &str, text: &str, checked| {
        let enabled = id != "-";
        (id.to_owned(), text.to_owned(), enabled, checked, false)
    };
    // Select's two, enabled as Select's items are, then Show Labels and Position ▸, as
    // they stand, and Help, a line before it, with no keys shown.
    assert_eq!(
        flat(select),
        [
            line("select-all", "Select all", None),
            line("select-none", "Select none", None),
            ("-".into(), String::new(), false, None, false),
        ]
    );
    assert_eq!(
        flat(options),
        [
            line("show-labels", "Show labels", Some(false)),
            line("browser-position", "Position", None),
            line("browser-position-left", "Left", Some(false)),
            line("browser-position-right", "Right", Some(true)),
            line("browser-position-bottom", "Bottom", Some(false)),
            ("-".into(), String::new(), false, None, false),
            line("help", "Help", None),
        ]
    );
}
