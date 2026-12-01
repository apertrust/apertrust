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

use crate::definition::{
    ActionEnd, DefinitionError, End, Face, LineStart, MOST_ON_TOOLBAR, MenuEntry, MenuItem, Place,
    ProcessingDefinition, Row, Section, ToolDefinition, ToolbarItem, check_menus, check_section,
};
use crate::testing::definition::{action_line, button, page, with_mode};

/// [`page`] with a line of buttons and action lines, five actions in all, adding
/// `menus` to context menus.
fn with_menus(menus: &[MenuItem]) -> ProcessingDefinition {
    let rows = [
        Row::Line {
            start: LineStart::Control("contrast"),
            readout: None,
            end: Box::leak(Box::new([button("rotate")])),
        },
        action_line!("auto_tune"),
        action_line!("set_from_above"),
        action_line!("pick"),
        action_line!("clear"),
    ];
    ProcessingDefinition {
        tool: ToolDefinition {
            menus: Box::leak(menus.to_vec().into_boxed_slice()),
            ..page(with_mode(&rows)).tool
        },
        ..page(with_mode(&rows))
    }
}

/// The item naming `action` at `place`, in View's section.
const fn item(place: Place, action: &'static str) -> MenuItem {
    MenuItem {
        place,
        section: Section::VIEW,
        order: 100,
        entry: MenuEntry::Action(action),
    }
}

/// The submenu `title` of `actions` at `place`, in View's section.
fn submenu(place: Place, title: &'static str, actions: &[&'static str]) -> MenuItem {
    MenuItem {
        entry: MenuEntry::Submenu {
            title,
            actions: Box::leak(actions.to_vec().into_boxed_slice()),
        },
        ..item(place, "")
    }
}

/// Decision 91: a tool's context menu items name its own actions, a row's or a
/// button's, each once in its place though in several places, and at most two in the
/// photo's and a thumbnail's menus and four in ⋯.
#[test]
fn a_tool_s_menu_items_name_its_actions_once_each_within_each_place_s_limit() {
    assert_eq!(with_menus(&[]).check(), Ok(()));
    let each = with_menus(&[
        item(Place::Photo, "auto_tune"),
        item(Place::Photo, "rotate"),
        item(Place::Thumbnail, "auto_tune"),
        item(Place::Options, "auto_tune"),
    ]);
    assert_eq!(each.check(), Ok(()));
    // An item naming none of its actions, as one naming a registry action of the app's.
    let unknown = with_menus(&[item(Place::Photo, "reset")]);
    assert_eq!(
        unknown.check(),
        Err(DefinitionError::UnknownMenuAction("reset"))
    );
    let twice = with_menus(&[
        item(Place::Options, "rotate"),
        item(Place::Options, "rotate"),
    ]);
    assert_eq!(
        twice.check(),
        Err(DefinitionError::DuplicateMenuItem("rotate"))
    );
    // The same action at the same place is listed twice whatever its order or section.
    let moved = |section, order| MenuItem {
        section,
        order,
        ..item(Place::Photo, "rotate")
    };
    for other in [moved(Section::VIEW, 200), moved(Section::EXPORT, 100)] {
        let twice = [moved(Section::VIEW, 100), other];
        assert_eq!(
            check_menus(&twice),
            Err(DefinitionError::DuplicateMenuItem("rotate")),
            "{other:?}"
        );
    }
    // Up to each place's limit, and one more.
    let actions = ["auto_tune", "rotate", "set_from_above", "pick", "clear"];
    for (place, most) in [
        (Place::Photo, 2),
        (Place::Thumbnail, 2),
        (Place::Options, 4),
    ] {
        assert_eq!(place.most(), most);
        let items: Vec<MenuItem> = actions.iter().map(|a| item(place, a)).collect();
        assert_eq!(with_menus(&items[..most]).check(), Ok(()), "{place:?}");
        assert_eq!(
            with_menus(&items[..=most]).check(),
            Err(DefinitionError::MenuItems(place))
        );
    }
    // The same limits hold a utility's items, which name the registry's actions.
    let history = [
        item(Place::Photo, "reset"),
        item(Place::Thumbnail, "reset"),
        item(Place::Options, "reset"),
    ];
    assert_eq!(check_menus(&history), Ok(()));
    let crowded = [
        item(Place::Photo, "reset"),
        item(Place::Photo, "undo"),
        item(Place::Photo, "redo"),
    ];
    assert_eq!(
        check_menus(&crowded),
        Err(DefinitionError::MenuItems(Place::Photo))
    );
}

/// Decision 91: a tool's submenu holds its own actions, one to eight, each once and
/// none listed beside it in its place too, and counts as one item towards the limit.
#[test]
fn a_tool_s_submenu_holds_one_to_eight_of_its_own_actions_and_counts_as_one() {
    let turn = |actions: &[&'static str]| submenu(Place::Photo, "tool-page-title", actions);
    let both = with_menus(&[
        turn(&["rotate", "auto_tune", "pick", "clear"]),
        item(Place::Photo, "set_from_above"),
    ]);
    assert_eq!(both.check(), Ok(()));
    let unknown = with_menus(&[turn(&["rotate", "spin"])]);
    assert_eq!(
        unknown.check(),
        Err(DefinitionError::UnknownMenuAction("spin"))
    );
    let empty = with_menus(&[turn(&[])]);
    assert_eq!(
        empty.check(),
        Err(DefinitionError::SubmenuItems("tool-page-title"))
    );
    let nine = [&["rotate"; 1][..], &["clear"; 8]].concat();
    assert_eq!(
        check_menus(&[turn(&nine)]),
        Err(DefinitionError::SubmenuItems("tool-page-title"))
    );
    let inside = with_menus(&[turn(&["rotate", "pick", "rotate"])]);
    assert_eq!(
        inside.check(),
        Err(DefinitionError::DuplicateMenuItem("rotate"))
    );
    let beside = with_menus(&[turn(&["rotate", "pick"]), item(Place::Photo, "pick")]);
    assert_eq!(
        beside.check(),
        Err(DefinitionError::DuplicateMenuItem("pick"))
    );
    // Beside it in another place, as on a thumbnail.
    let elsewhere = with_menus(&[turn(&["rotate"]), item(Place::Thumbnail, "rotate")]);
    assert_eq!(elsewhere.check(), Ok(()));
    let crowded = with_menus(&[
        turn(&["rotate"]),
        item(Place::Photo, "pick"),
        item(Place::Photo, "clear"),
    ]);
    assert_eq!(
        crowded.check(),
        Err(DefinitionError::MenuItems(Place::Photo))
    );
}

/// [`with_menus`]'s page, its five actions offering `items` for the Toolbar.
fn with_toolbar(items: &[ToolbarItem]) -> ProcessingDefinition {
    let page = with_menus(&[]);
    ProcessingDefinition {
        tool: ToolDefinition {
            toolbar: Box::leak(items.to_vec().into_boxed_slice()),
            ..page.tool
        },
        ..page
    }
}

/// The toolbar item offering `action`, with no icon of its own.
const fn offered(action: &'static str) -> ToolbarItem {
    ToolbarItem { action, icon: None }
}

/// Decision 92: a processing tool's toolbar items name its own actions, a row's or a
/// button's, each once, with an icon unless a button's, two at most; an empty action,
/// one of the app's, a repeat, an action row's with no icon and a third item are
/// refused.
#[test]
fn a_tool_s_toolbar_items_name_its_actions_once_each_two_at_most() {
    assert_eq!(with_toolbar(&[]).check(), Ok(()));
    let with_icon = |action| ToolbarItem {
        icon: Some("wand"),
        ..offered(action)
    };
    let both = [offered("rotate"), with_icon("auto_tune")];
    assert_eq!(with_toolbar(&both).check(), Ok(()));
    assert_eq!(with_toolbar(&[with_icon("rotate")]).check(), Ok(()));
    for (items, why) in [
        (
            vec![offered("spin")],
            DefinitionError::UnknownToolbarAction("spin"),
        ),
        // A registry action of the app's, which only a utility names.
        (
            vec![offered("undo")],
            DefinitionError::UnknownToolbarAction("undo"),
        ),
        (vec![offered("")], DefinitionError::UnknownToolbarAction("")),
        (
            vec![offered("rotate"), with_icon("rotate")],
            DefinitionError::DuplicateToolbarItem("rotate"),
        ),
        // An action row's, which has no button to take an icon from.
        (
            vec![offered("auto_tune")],
            DefinitionError::ToolbarIcon("auto_tune"),
        ),
        (
            vec![offered("rotate"), with_icon("pick"), with_icon("clear")],
            DefinitionError::ToolbarItems,
        ),
    ] {
        assert_eq!(with_toolbar(&items).check(), Err(why), "{items:?}");
    }
    assert_eq!(MOST_ON_TOOLBAR, 2);
}

/// Decision 91: a tool's item stands from Edit's section up to, not including, the
/// layout's, and in Edit's after Reset, at order 200 or more.
#[test]
fn a_tool_s_item_stands_between_edit_and_layout_after_reset() {
    let at = |section, order| MenuItem {
        section: Section(section),
        order,
        ..item(Place::Photo, "pick")
    };
    for fine in [at(1000, 200), at(2000, 100), at(4500, 100), at(8999, 100)] {
        assert_eq!(with_menus(&[fine]).check(), Ok(()), "{fine:?}");
    }
    for (outside, why) in [
        (at(999, 100), DefinitionError::MenuSection("pick")),
        (at(0, 100), DefinitionError::MenuSection("pick")),
        (at(9000, 100), DefinitionError::MenuSection("pick")),
        (at(1000, 100), DefinitionError::MenuOrder("pick")),
        (at(1000, 199), DefinitionError::MenuOrder("pick")),
    ] {
        assert_eq!(
            with_menus(&[outside]).check(),
            Err(why.clone()),
            "{outside:?}"
        );
        assert_eq!(check_section(&outside), Err(why));
    }
    // A submenu is named by its title.
    let turn = MenuItem {
        section: Section::LAYOUT,
        ..submenu(Place::Photo, "tool-page-title", &["pick"])
    };
    assert_eq!(
        check_section(&turn),
        Err(DefinitionError::MenuSection("tool-page-title"))
    );
}
