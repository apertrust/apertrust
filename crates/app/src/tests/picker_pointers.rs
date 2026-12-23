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

//! The pointer over the photo of each picker cursor, through the app's frame (decision 130,
//! `docs/pickers.md`, On the photo): while a picker is on, its own icon is the whole
//! pointer, its hotspot just past the pipette's tip; the crosshair alone while a new area is
//! drawn; the corner's diagonal resize pointer over a corner a press would take and while it
//! is dragged; the hands with A held; one table over the picker cursors and the states.

use apertrust_engine::picker::Region;
use apertrust_engine::session::PickerReading;
use apertrust_ui::Icon;
use apertrust_ui::pointer::Pointer;
use egui::{CursorIcon, PointerButton};

use super::geometry_pointers::{badge_near, drawn};
use super::*;

/// A picker cursor, or the picker with none, and the icon its pointer is.
struct Case {
    name: &'static str,
    mode: PhotoModeRef,
    icon: Icon,
}

const fn case(name: &'static str, tool: &'static str, mode: &'static str, icon: Icon) -> Case {
    Case {
        name,
        mode: PhotoModeRef::Tool { tool, mode },
        icon,
    }
}

/// Every picker cursor of the Pick group's well, and Curves' area picker, which has none and
/// so takes the plain pipette.
const CASES: [Case; 9] = [
    case(
        "White Balance",
        "white_balance",
        "spot",
        Icon::PickWhiteBalance,
    ),
    case("Exposure", "exposure", "exposure", Icon::PickExposure),
    case(
        "Exposure, Reference",
        "exposure",
        "reference",
        Icon::PickExposureReference,
    ),
    case(
        "Colour Calibration",
        "colour_calibration",
        "light",
        Icon::PickColourCalibration,
    ),
    case(
        "Colour Balance, Global hue",
        "colour_balance",
        "global_hue",
        Icon::PickColourBalanceGlobal,
    ),
    case(
        "Colour Balance, Shadows hue",
        "colour_balance",
        "shadows_hue",
        Icon::PickColourBalanceShadows,
    ),
    case(
        "Colour Balance, Mid-tones hue",
        "colour_balance",
        "mid_tones_hue",
        Icon::PickColourBalanceMidTones,
    ),
    case(
        "Colour Balance, Highlights hue",
        "colour_balance",
        "highlights_hue",
        Icon::PickColourBalanceHighlights,
    ),
    case("Curves, Area", "curves", "area", Icon::Pick),
];

/// The area the picker is on at, in the photo's shares: its corners are 25 % in.
const AREA: [f32; 4] = [0.25, 0.25, 0.75, 0.75];

/// Which pointer's art egui was given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Art {
    None,
    /// The picker's icon pointer.
    Icon,
    /// The crosshair alone.
    Crosshair,
    /// Some other image.
    Other,
}

/// What the frame shows over the photo: egui's shape, the art handed to the system with it,
/// and whether the overlay drew the picker's icon as a badge by the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Look {
    shape: CursorIcon,
    art: Art,
    badge: bool,
}

const fn look(shape: CursorIcon, art: Art, badge: bool) -> Look {
    Look { shape, art, badge }
}

/// The bench on Linux with `given` for the run, a photo open and live and `case`'s picker on
/// at [`AREA`], read, the pointer over nothing yet.
fn picking(case: &Case, given: &[&str]) -> Harness<'static, Bench> {
    let mut harness = bench_given(OperatingSystem::Nix, given);
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    harness.run();
    let through = harness.state().record.count();
    let reading = PickerReading {
        through,
        mode: case.mode,
        region: Region::Area(AREA),
        tool: None,
        frame: None,
    };
    harness.state().queue(Event::Picker {
        through,
        reading: Some(reading),
    });
    harness.run();
    harness
}

/// The photo's screen rectangle with `case`'s picker on, which its node covers at Fit.
fn area(harness: &Harness<'_, Bench>) -> egui::Rect {
    harness
        .get_by(|node| node.role() == Role::Group && node.value().is_some())
        .rect()
}

/// A point of the photo at `share` of its width and height.
fn at(rect: egui::Rect, share: [f32; 2]) -> egui::Pos2 {
    rect.min + rect.size() * egui::vec2(share[0], share[1])
}

/// What the last frame showed with the pointer at `held`, for the picker with `icon`.
fn seen(harness: &Harness<'_, Bench>, icon: Icon, held: egui::Pos2) -> Look {
    let platform = &harness.output().platform_output;
    let art = match &platform.cursor_image {
        None => Art::None,
        Some(image) => {
            let is = |pointer| {
                drawn(harness, pointer).is_some_and(|made| {
                    (&*made.rgba, made.size, made.hotspot)
                        == (&*image.rgba, image.size, image.hotspot)
                })
            };
            if is(Pointer::Picker(icon)) {
                Art::Icon
            } else if is(Pointer::Precise { badge: None }) {
                Art::Crosshair
            } else {
                Art::Other
            }
        }
    };
    Look {
        shape: platform.cursor_icon,
        art,
        badge: badge_near(harness, icon.name(), held),
    }
}

fn button(harness: &mut Harness<'_, Bench>, pos: egui::Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// Moves the held pointer to `to`, in a frame.
fn moved(harness: &mut Harness<'_, Bench>, to: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(to));
    harness.run();
}

/// The pointer over the photo of each picker cursor in each state of the pointer there, on
/// Linux with the art drawn: over the photo, its icon alone, hotspot past the pipette's tip,
/// the overlay's badge none; a press that has not moved past 6 points, still the icon, a
/// click; a new area drawn, the crosshair alone, no badge; each corner of the area, its
/// diagonal resize pointer, the system's, with the overlay's badge beside it as it was by
/// the move pointer, and while it is dragged, even past the corner held, the pointer of the
/// corner then moving, no badge; A held, the open hand and no badge.
#[test]
fn over_the_photo_each_picker_s_pointer_is_its_icon() {
    for case in &CASES {
        let icon = case.icon;
        let check = |harness: &Harness<'_, Bench>, state: &str, held, expected| {
            assert_eq!(
                seen(harness, icon, held),
                expected,
                "{}: {state}",
                case.name
            );
        };
        let icon_pointer = look(CursorIcon::Crosshair, Art::Icon, false);
        let resizing = |shape| look(shape, Art::None, false);

        // Before a press, over the photo: the picker's icon pointer, the whole pointer, a
        // box the size of the system's arrow, its hotspot near the box's bottom left.
        let mut harness = picking(case, &[]);
        let photo = area(&harness);
        let centre = photo.center();
        pointer_at(&mut harness, centre);
        check(&harness, "over", centre, icon_pointer);
        let image = harness.output().platform_output.cursor_image.clone();
        let image = image.expect("the icon pointer");
        assert_eq!(image.size, [24, 24], "{}", case.name);
        assert_eq!(image.hotspot, [1, 22], "{}", case.name);

        // Pressed, not moved: a click so far. Past 6 points, a new area drawn: the
        // crosshair alone. Let go, and away from the new area's corners: the icon again.
        button(&mut harness, centre, true);
        check(&harness, "pressed", centre, icon_pointer);
        let to = centre + egui::vec2(60.0, 40.0);
        moved(&mut harness, to);
        let crosshair = look(CursorIcon::Crosshair, Art::Crosshair, false);
        check(&harness, "drawing", to, crosshair);
        button(&mut harness, to, false);
        let away = centre + egui::vec2(-20.0, 0.0);
        pointer_at(&mut harness, away);
        check(&harness, "released", away, icon_pointer);

        // Over each corner a press would take, two points inside it.
        let corners = [
            ([0.25, 0.25], CursorIcon::ResizeNorthWest),
            ([0.75, 0.25], CursorIcon::ResizeNorthEast),
            ([0.75, 0.75], CursorIcon::ResizeSouthEast),
            ([0.25, 0.75], CursorIcon::ResizeSouthWest),
        ];
        let mut harness = picking(case, &[]);
        for (share, shape) in corners {
            let inward = |at: f32| if at < 0.5 { 2.0 } else { -2.0 };
            let corner = at(photo, share) + egui::vec2(inward(share[0]), inward(share[1]));
            pointer_at(&mut harness, corner);
            check(
                &harness,
                "over a corner",
                corner,
                look(shape, Art::None, true),
            );
        }

        // A corner dragged: its pointer from the press, and across the corner held, the
        // one of the corner then moving.
        let mut harness = picking(case, &[]);
        let north_west = at(photo, [0.25, 0.25]) + egui::vec2(2.0, 2.0);
        pointer_at(&mut harness, north_west);
        button(&mut harness, north_west, true);
        let shape = CursorIcon::ResizeNorthWest;
        check(&harness, "corner pressed", north_west, resizing(shape));
        let inside = north_west + egui::vec2(30.0, 20.0);
        moved(&mut harness, inside);
        check(&harness, "corner dragged", inside, resizing(shape));
        let past = at(photo, [0.75, 0.75]) + egui::vec2(20.0, 20.0);
        moved(&mut harness, past);
        let shape = CursorIcon::ResizeSouthEast;
        check(&harness, "corner dragged past", past, resizing(shape));
        button(&mut harness, past, false);

        // A held over the photo at 100 %, where it can move: the hands, no badge.
        let mut harness = picking(case, &[]);
        harness.state_mut().shell.zoom.zoomed = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
        pointer_at(&mut harness, centre);
        harness.key_down(egui::Key::A);
        harness.run();
        harness.run();
        check(&harness, "A held", centre, resizing(CursorIcon::Grab));
    }
}

/// With `interface.system_pointers` on, no art is drawn: over the photo the system's
/// crosshair and the overlay's badge; while an area is drawn the crosshair and no badge;
/// over a corner the system's diagonal resize pointer, as with art. In Touch mode, where a
/// finger has no pointer to carry the icon, the crosshair alone as its image and the
/// overlay's badge.
#[test]
fn without_art_or_in_touch_mode_the_overlay_draws_the_picker_s_badge() {
    for case in &CASES {
        let label = |state: &str| format!("{}: {state}", case.name);
        let icon = case.icon;
        let mut harness = picking(case, &["interface.system_pointers=true"]);
        let photo = area(&harness);
        let centre = photo.center();
        pointer_at(&mut harness, centre);
        let expected = look(CursorIcon::Crosshair, Art::None, true);
        assert_eq!(
            seen(&harness, icon, centre),
            expected,
            "{}",
            label("system")
        );
        button(&mut harness, centre, true);
        let to = centre + egui::vec2(60.0, 40.0);
        moved(&mut harness, to);
        let expected = look(CursorIcon::Crosshair, Art::None, false);
        assert_eq!(seen(&harness, icon, to), expected, "{}", label("drawing"));

        let mut harness = picking(case, &["interface.system_pointers=true"]);
        let corner = at(photo, [0.25, 0.25]) + egui::vec2(2.0, 2.0);
        pointer_at(&mut harness, corner);
        let expected = look(CursorIcon::ResizeNorthWest, Art::None, true);
        assert_eq!(
            seen(&harness, icon, corner),
            expected,
            "{}",
            label("corner")
        );

        let mut harness = picking(case, &["interface.mode=touch"]);
        let centre = area(&harness).center();
        pointer_at(&mut harness, centre);
        let expected = look(CursorIcon::Crosshair, Art::Crosshair, true);
        assert_eq!(seen(&harness, icon, centre), expected, "{}", label("touch"));
    }
}

/// Each picker's pointer is its own icon's, so no two of the nine are the same image, and
/// they differ from the precise pointer a picker had.
#[test]
fn the_picker_pointers_are_not_the_crosshair() {
    let harness = picking(&CASES[0], &[]);
    let mut images: Vec<_> = Vec::new();
    for case in &CASES {
        let made = drawn(&harness, Pointer::Picker(case.icon)).expect("an image");
        assert!(!images.contains(&made.rgba), "{}", case.name);
        images.push(made.rgba);
    }
    let precise = drawn(&harness, Pointer::Precise { badge: None }).expect("the crosshair");
    assert!(images.iter().all(|rgba| *rgba != precise.rgba));
}
