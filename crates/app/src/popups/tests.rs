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

use super::*;
use apertrust_ui::popup::{Item, Submenu};
use eframe::egui::{Rect, pos2, vec2};

/// On a screen of 2 pixels a point.
fn look(scale: f32) -> Look {
    Look {
        scale,
        pixels_per_point: 2.0 * scale,
        appearance: Appearance::Dark,
        space: "Space".to_owned(),
        icon: 16.0,
    }
}

fn keys(key: &str, command: bool, shift: bool, option: bool, control: bool) -> KeyEquivalent {
    KeyEquivalent {
        key: key.to_owned(),
        command,
        shift,
        option,
        control,
    }
}

/// A list whose items have a second line, a path row's ⌄ (decision 86), is drawn: AppKit's
/// menus have no place for the line.
#[test]
fn a_list_with_second_lines_stays_drawn() {
    let anchor = Rect::from_min_size(pos2(100.0, 40.0), vec2(18.0, 18.0));
    let plain = vec![Item::new("by-day", "By day").radio(true).into()];
    let native = Native::default();
    assert!(native.takes(&Request::pull_down(anchor, "Subfolders", plain)));
    let detailed = vec![
        Item::new("by-day", "By day")
            .radio(true)
            .detail("$(YEAR)$(MONTH)$(DAY)")
            .into(),
    ];
    assert!(!native.takes(&Request::pull_down(anchor, "Subfolders", detailed)));
}

/// A list that takes typed text (`Request::typed`) is drawn: AppKit's has no field to
/// type in.
#[test]
fn a_list_that_takes_typed_text_stays_drawn() {
    let anchor = Rect::from_min_size(pos2(100.0, 40.0), vec2(80.0, 18.0));
    let items = vec![Item::new("0", "Freehand"), Item::new("1", "Square")];
    let native = Native::default();
    let plain = Request::dropdown(anchor, "Aspect", items);
    assert!(native.takes(&plain));
    assert!(!native.takes(&plain.typed()));
}

/// An item's icon is its native item's image, so its list stays native: white for AppKit
/// to tint, the drawn popup's side in the window's points, at the screen's pixels.
#[test]
fn an_item_s_icon_is_its_image_and_its_list_stays_native() {
    let anchor = Rect::from_min_size(pos2(100.0, 40.0), vec2(11.0, 26.0));
    let request = Request::pull_down(
        anchor,
        "Grid",
        vec![
            Item::new("grid", "Grid").icon(Icon::Grid).into(),
            Item::new("names", "Show names").checked(true).into(),
            Item::new("white_balance", "White Balance picker")
                .icon(Icon::PickWhiteBalance)
                .into(),
        ],
    );
    assert!(Native::default().takes(&request));
    let menu = menu(&request, &look(1.5));
    let [
        MenuEntry::Item(with),
        MenuEntry::Item(without),
        MenuEntry::Item(marked),
    ] = &menu.entries[..]
    else {
        panic!("three items: {:?}", menu.entries);
    };
    let image = with.image.as_ref().expect("the icon's image");
    // 16 of egui's points at 1.5 are 24 of the window's, 48 pixels at 2 a point.
    assert_eq!(image.points, [24.0, 24.0]);
    assert_eq!(image.pixels, [48, 48]);
    assert_eq!(image.rgba.len(), 48 * 48 * 4);
    let drawn: Vec<&[u8]> = image.rgba.chunks(4).filter(|p| p[3] > 0).collect();
    assert!(drawn.iter().any(|p| p[3] == 255));
    assert!(drawn.iter().all(|p| p[..3] == [255, 255, 255]));
    assert_eq!(without.image, None);
    // A picker's mark, past its icon's box, is drawn inside the square it declares.
    let image = marked.image.as_ref().expect("the marked icon's image");
    assert_eq!(image.pixels, [48, 48]);
    assert_eq!(image.rgba.len(), 48 * 48 * 4);
    let column = |x: usize| (0..48).any(|y| image.rgba[(y * 48 + x) * 4 + 3] > 0);
    assert!((40..48).any(column), "the mark at the end of the square");
}

#[test]
fn a_dropdown_puts_its_checked_option_over_the_control() {
    let anchor = Rect::from_min_size(pos2(100.0, 40.0), vec2(80.0, 18.0));
    let request = Request::dropdown(
        anchor,
        "Illuminant",
        vec![
            Item::new("0", "Daylight").checked(false),
            Item::new("1", "Black body").checked(true),
            Item::new("2", "Fluorescent")
                .checked(false)
                .enabled(false)
                .tip("Coming in a later version"),
        ],
    );
    let menu = menu(&request, &look(1.5));
    assert_eq!(menu.over, Some(1));
    // In the window's points: egui's times the interface's scale.
    assert_eq!(menu.anchor, [150.0, 60.0, 120.0, 27.0]);
    assert_eq!(menu.scale, 1.5);
    assert_eq!(
        menu.entries,
        vec![
            MenuEntry::Item(MenuItem {
                id: "0".to_owned(),
                title: "Daylight".to_owned(),
                image: None,
                enabled: true,
                on: false,
                tip: None,
                keys: None,
                alternate: None,
                indent: 0,
            }),
            MenuEntry::Item(MenuItem {
                id: "1".to_owned(),
                title: "Black body".to_owned(),
                image: None,
                enabled: true,
                on: true,
                tip: None,
                keys: None,
                alternate: None,
                indent: 0,
            }),
            MenuEntry::Item(MenuItem {
                id: "2".to_owned(),
                title: "Fluorescent".to_owned(),
                image: None,
                enabled: false,
                on: false,
                tip: Some("Coming in a later version".to_owned()),
                keys: None,
                alternate: None,
                indent: 0,
            }),
        ]
    );
    // Custom, a preset row's text that is no option: nothing over the control, the
    // list under it.
    let custom = Request::dropdown(anchor, "Settings", vec![Item::new("0", "As shot")]);
    assert_eq!(super::menu(&custom, &look(1.0)).over, None);
}

#[test]
fn a_pull_down_keeps_its_lines_separators_and_submenus_and_opens_under_its_button() {
    let request = Request::pull_down(
        Rect::from_min_size(pos2(10.0, 0.0), vec2(24.0, 24.0)),
        "Menu",
        vec![
            Submenu::new(
                "file",
                "&File",
                vec![
                    Item::new("open", "Open…").shortcut("Cmd+O").into(),
                    Entry::Separator,
                    Submenu::new("recent", "Open &Recent", vec![]).into(),
                ],
            )
            .into(),
            Item::new("names", "Show tab names").checked(true).into(),
            Item::new("compress", "Compress History")
                .alternate(Item::new("truncate", "Truncate History").tip("Drops"))
                .into(),
        ],
    );
    let menu = menu(&request, &look(1.0));
    assert_eq!(menu.over, None);
    assert_eq!(
        menu.entries,
        vec![
            MenuEntry::Submenu {
                // The access key's & taken out at the top, kept below it.
                title: "File".to_owned(),
                indent: 0,
                entries: vec![
                    MenuEntry::Item(MenuItem {
                        id: "open".to_owned(),
                        title: "Open…".to_owned(),
                        image: None,
                        enabled: true,
                        on: false,
                        tip: None,
                        keys: Some(keys("o", true, false, false, false)),
                        alternate: None,
                        indent: 0,
                    }),
                    MenuEntry::Separator,
                    MenuEntry::Submenu {
                        title: "Open &Recent".to_owned(),
                        indent: 0,
                        entries: vec![],
                    },
                ],
            },
            MenuEntry::Item(MenuItem {
                id: "names".to_owned(),
                title: "Show tab names".to_owned(),
                image: None,
                enabled: true,
                on: true,
                tip: None,
                keys: None,
                alternate: None,
                indent: 0,
            }),
            // Its alternate goes with it, for AppKit to show while Option is held.
            MenuEntry::Item(MenuItem {
                id: "compress".to_owned(),
                title: "Compress History".to_owned(),
                image: None,
                enabled: true,
                on: false,
                tip: None,
                keys: None,
                alternate: Some(Box::new(MenuItem {
                    id: "truncate".to_owned(),
                    title: "Truncate History".to_owned(),
                    image: None,
                    enabled: true,
                    on: false,
                    tip: Some("Drops".to_owned()),
                    keys: None,
                    alternate: None,
                    indent: 0,
                })),
                indent: 0,
            }),
        ]
    );
}

#[test]
fn a_heading_is_a_line_that_cannot_be_chosen() {
    let request = Request::pull_down(
        Rect::from_min_size(pos2(0.0, 0.0), vec2(24.0, 24.0)),
        "Menu",
        vec![Entry::Heading("A click applies".to_owned())],
    );
    assert_eq!(
        menu(&request, &look(1.0)).entries,
        vec![MenuEntry::Item(MenuItem {
            id: String::new(),
            title: "A click applies".to_owned(),
            image: None,
            enabled: false,
            on: false,
            tip: None,
            keys: None,
            alternate: None,
            indent: 0,
        })]
    );
}

#[test]
fn the_mac_s_spelling_of_keys_is_appkit_s_key_equivalent() {
    let space = "Пробіл";
    assert_eq!(
        key_equivalent("Shift+Cmd+Z", space),
        Some(keys("z", true, true, false, false))
    );
    assert_eq!(
        key_equivalent("Ctrl+Option+E", space),
        Some(keys("e", false, false, true, true))
    );
    assert_eq!(
        key_equivalent("Cmd+,", space),
        Some(keys(",", true, false, false, false))
    );
    assert_eq!(
        key_equivalent("Cmd++", space),
        Some(keys("+", true, false, false, false))
    );
    assert_eq!(
        key_equivalent("+", space),
        Some(keys("+", false, false, false, false))
    );
    assert_eq!(
        key_equivalent("Cmd+\u{2212}", space),
        Some(keys("-", true, false, false, false))
    );
    assert_eq!(
        key_equivalent("G", space),
        Some(keys("g", false, false, false, false))
    );
    assert_eq!(
        key_equivalent("Cmd+2", space),
        Some(keys("2", true, false, false, false))
    );
    assert_eq!(
        key_equivalent("Пробіл", space),
        Some(keys(" ", false, false, false, false))
    );
    assert_eq!(
        key_equivalent("Delete", space),
        Some(keys("\u{8}", false, false, false, false))
    );
    assert_eq!(
        key_equivalent("Cmd+Return", space),
        Some(keys("\r", true, false, false, false))
    );
    assert_eq!(
        key_equivalent("Shift+→", space),
        Some(keys("\u{f703}", false, true, false, false))
    );
    assert_eq!(
        key_equivalent("F6", space),
        Some(keys("\u{f709}", false, false, false, false))
    );
    // What AppKit could not be given shows no keys.
    assert_eq!(key_equivalent("Insert", space), None);
    assert_eq!(key_equivalent("Hyper+K", space), None);
}

#[test]
fn the_service_takes_plain_lists_and_holds_them_until_the_frame_ends() {
    let native = Native::default();
    let request = Request::pull_down(Rect::NOTHING, "More", vec![]);
    assert!(native.takes(&request));
    assert!(native.takes(&Request::dropdown(Rect::NOTHING, "Mode", vec![])));
    let (a, b) = (Id::unique("a"), Id::unique("b"));
    native.open(a, request.clone());
    native.open(b, request.clone());
    // Opened again in place of itself; closed before the frame ended, never shown.
    native.open(a, request.clone());
    native.close(b);
    assert_eq!(*native.asked(), vec![(a, request)]);
}
