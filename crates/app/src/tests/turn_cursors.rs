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

//! Orientation's four turns as cursors of the well's Geometry group, through the app's frame
//! (decision 161; `docs/cursors.md`, The groups): chosen from Geometry's list, each click on
//! the photo runs the turn its button in the Tools panel runs, Crop's frame turning with it
//! in the same change; a drag runs nothing; Esc goes back to Select; and each is disabled
//! with its reason where its turn cannot run.

use apertrust_tools::CursorGroup;
use apertrust_tools::processing::crop::CROP;
use apertrust_tools::processing::orientation::{ACTIONS, ORIENTATION};
use egui::PointerButton;

use super::*;
use crate::testing::well_lists::{cursor_lines, line, open_list};

/// The turns' names, in Orientation's buttons' order, which are their cursors' names too.
const NAMES: [&str; 4] = [
    "Rotate 90° anticlockwise",
    "Rotate 90° clockwise",
    "Flip horizontally",
    "Flip vertically",
];

/// Crop at 3:2 off centre on a 6000 × 4000 photo: 3600 × 2400 from 600, 500.
const LANDSCAPE: [(&str, f32); 6] = [
    ("aspect_first_term", 3.0),
    ("aspect_second_term", 2.0),
    ("left", 10.0),
    ("right", 30.0),
    ("top", 12.5),
    ("bottom", 27.5),
];

/// Crop at 2:3 off centre on a 6000 × 4000 photo: 1600 × 2400 from 1200, 400.
const PORTRAIT: [(&str, f32); 6] = [
    ("aspect_first_term", 2.0),
    ("aspect_second_term", 3.0),
    ("left", 20.0),
    ("right", 53.333_332),
    ("top", 10.0),
    ("bottom", 30.0),
];

/// The crops each turn is tried with: off with its frame kept, and on, landscape and
/// portrait.
const CROPS: [(&str, Cropped); 3] = [
    ("Crop off", (&LANDSCAPE, false)),
    ("a landscape crop", (&LANDSCAPE, true)),
    ("a portrait crop", (&PORTRAIT, true)),
];

/// Crop's margins and terms, and whether it is on.
type Cropped = (&'static [(&'static str, f32)], bool);

/// The cursor of Orientation's action `action`.
fn turn(action: &'static str) -> cursors::Cursor {
    cursors::Cursor {
        owner: cursors::Owner::Tool(ORIENTATION),
        id: action,
    }
}

/// The bench on Linux with `photo` open and live, [`EXTENT`] large, and its frame shown;
/// Orientation's section open in the Geometry tab, its turns available where the photo
/// takes edits, Crop holding `set`, on or off, the values as `edit` leaves them; what the app sent so far looked at.
fn turning_on(
    mut harness: Harness<'static, Bench>,
    photo: Photo,
    (set, on): Cropped,
    edit: impl FnOnce(&mut Values),
) -> Harness<'static, Bench> {
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open(ORIENTATION, true);
    let photo = Photo {
        width: EXTENT[0],
        height: EXTENT[1],
        ..photo
    };
    let takes_edits = photo.view_only.is_none();
    harness.state().queue(Event::Opened(photo));
    let through = harness.state().record.count();
    let mut values = Values {
        extent: EXTENT,
        ..photo_values(0.0, through)
    };
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    let mut crop = crate::testing::tool_panel::crop(set);
    (crop.enabled, crop.off) = (on, !on);
    values.tools[at.expect("Crop among the tools")] = crop;
    // Orientation's buttons run on a photo that takes edits, as the session reports them.
    let orientation = values
        .tools
        .iter_mut()
        .find(|tool| tool.tool == ORIENTATION);
    for action in &mut orientation.expect("Orientation among the tools").actions {
        action.available = takes_edits;
    }
    edit(&mut values);
    harness.state().queue(Event::Values(values));
    harness.state().frame_shown(EXTENT);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// [`turning_on`] the bench with the photo at [`OPEN_PHOTO`], Crop as `crop` leaves it.
fn turning(crop: Cropped) -> Harness<'static, Bench> {
    turning_on(
        bench(OperatingSystem::Nix),
        photo_at(OPEN_PHOTO),
        crop,
        |_| {},
    )
}

/// `cursor` chosen, as its face, its line or its key chooses it.
fn choose(harness: &mut Harness<'static, Bench>, cursor: cursors::Cursor) {
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.choose_cursor(cursor, &ctx);
    harness.run();
}

/// A press on the photo's centre let go after moving `by` points.
fn press_photo(harness: &mut Harness<'static, Bench>, by: egui::Vec2) {
    let at = photo_rect().center();
    drag(
        harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [at, at + by],
        1,
    );
}

/// A click on the photo's centre.
fn click_photo(harness: &mut Harness<'static, Bench>) {
    press_photo(harness, egui::Vec2::ZERO);
}

/// What Orientation's button `name` in the Tools panel sends, pressed `times`, a press each.
fn the_button_sends(crop: Cropped, name: &str, times: usize) -> Vec<Vec<Command>> {
    let mut harness = turning(crop);
    (0..times)
        .map(|_| {
            harness.get_by_role_and_label(Role::Button, name).click();
            harness.run();
            harness.state_mut().take_commands()
        })
        .collect()
}

/// Whether the well's Geometry face shows `name` checked, its chosen cursor.
fn face_chosen(harness: &Harness<'static, Bench>, name: &str) -> bool {
    let face = harness.query_by_role_and_label(Role::RadioButton, name);
    face.is_some_and(|face| face.accesskit_node().toggled() == Some(Toggled::True))
}

/// Geometry's list holds only cursors: Freehand rotation, Straighten, which comes later,
/// then the four turns in Orientation's buttons' order, each enabled on a live photo, and
/// no item of any other kind; a turn's face, chosen, says how to use it.
#[test]
fn geometry_s_list_is_freehand_rotation_straighten_then_the_four_turns() {
    let mut harness = turning(CROPS[0].1);
    open_list(&mut harness, "Geometry");
    let expected: Vec<(String, bool)> = [("Freehand rotation", false), ("Straighten", true)]
        .into_iter()
        .chain(NAMES.map(|name| (name, false)))
        .map(|(name, disabled)| (name.to_owned(), disabled))
        .collect();
    assert_eq!(cursor_lines(&harness), expected);
    let list = harness.get_by_role(Role::Menu);
    assert_eq!(list.query_all_by_role(Role::MenuItem).count(), 0);
    assert_eq!(list.query_all_by_role(Role::MenuItemRadio).count(), 0);
    // Chosen, its face says how to use it under the pointer.
    harness.key_press(Key::Escape);
    harness.run();
    choose(&mut harness, turn("rotate_90_clockwise"));
    let face = harness.get_by_role_and_label(Role::RadioButton, "Rotate 90° clockwise");
    face.hover();
    harness.run();
    let how = "Click the photo to rotate it 90° clockwise.";
    assert!(harness.query_by_label_contains(how).is_some());
}

/// Choosing a turn from Geometry's list makes it the chosen cursor and the group's face and
/// sends nothing, whatever the crop; a click on the photo then sends exactly what its
/// button in the Tools panel sends, Crop's frame turning with the photo in the same change
/// where Crop is on, and a second click turns again, as a second press of the button does.
#[test]
fn a_turn_chosen_from_the_list_turns_the_photo_on_each_click_as_its_button_does() {
    for (crop, cropped) in CROPS {
        for (action, name) in ACTIONS.into_iter().zip(NAMES) {
            let case = format!("{name} with {crop}");
            let mut harness = turning(cropped);
            open_list(&mut harness, "Geometry");
            line(&harness, name).click();
            harness.run();
            let mode = &harness.state().shell.cursors.mode;
            assert_eq!(mode.chosen(), turn(action), "{case}");
            assert_eq!(
                mode.active(CursorGroup::Geometry),
                Some(turn(action)),
                "{case}"
            );
            assert!(face_chosen(&harness, name), "{case}");
            assert!(
                harness.query_by_role(Role::Menu).is_none(),
                "{case}: the list closed"
            );
            assert_eq!(harness.state_mut().take_commands(), [], "{case}");
            let pressed = the_button_sends(cropped, name, 2);
            for (click, button) in pressed.iter().enumerate() {
                assert!(!button.is_empty(), "{case}: the button's press {click}");
                click_photo(&mut harness);
                let sent = harness.state_mut().take_commands();
                assert_eq!(&sent, button, "{case}: click {click}");
            }
            // Where Crop is on, the turn's change writes both tools, as its button's does.
            let tools = |commands: &[Command]| {
                let mut tools = Vec::new();
                for command in commands {
                    let inner = match command {
                        Command::Step { commands, .. } => commands.as_slice(),
                        other => std::slice::from_ref(other),
                    };
                    for command in inner {
                        if let Command::SetControls { tool, .. } = command {
                            tools.push(tool.clone());
                        }
                    }
                }
                tools
            };
            let written = tools(&pressed[0]);
            assert_eq!(
                written.first().map(String::as_str),
                Some(ORIENTATION),
                "{case}"
            );
            assert_eq!(written.iter().any(|tool| tool == CROP), cropped.1, "{case}");
            assert_eq!(
                harness.state().shell.cursors.mode.chosen(),
                turn(action),
                "{case}"
            );
        }
    }
}

/// A press let go within the click's 6 points turns the photo; one that moves past them is
/// a drag and turns nothing, nor does a drag across the photo.
#[test]
fn a_drag_on_the_photo_turns_nothing() {
    let mut harness = turning(CROPS[1].1);
    choose(&mut harness, turn("rotate_90_clockwise"));
    for (by, turns) in [
        (egui::vec2(5.0, 0.0), true),
        (egui::vec2(0.0, 6.0), true),
        (egui::vec2(7.0, 0.0), false),
        (egui::vec2(120.0, 40.0), false),
    ] {
        press_photo(&mut harness, by);
        let sent = harness.state_mut().take_commands();
        assert_eq!(!sent.is_empty(), turns, "moved {by:?}: {sent:?}");
    }
}

/// Esc goes back to Select, the turn no longer chosen, and a click on the photo then sends
/// nothing.
#[test]
fn esc_goes_back_to_select() {
    let mut harness = turning(CROPS[0].1);
    choose(&mut harness, turn("flip_horizontally"));
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        turn("flip_horizontally")
    );
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(
        harness.state().shell.cursors.mode.chosen(),
        cursors::Cursor::SELECT
    );
    assert!(!face_chosen(&harness, "Flip horizontally"));
    click_photo(&mut harness);
    assert_eq!(harness.state_mut().take_commands(), []);
}

/// A click on the photo that only closes a popup open over the well, Geometry's list or the
/// photo's right-click menu, is the popup's: it turns nothing and the turn stays chosen,
/// the next click turning as it does.
#[test]
fn a_click_that_only_closes_a_popup_turns_nothing() {
    let mut harness = turning(CROPS[1].1);
    choose(&mut harness, turn("rotate_90_clockwise"));
    // Geometry's list, opened from its chevron.
    open_list(&mut harness, "Geometry");
    assert!(popup::any_open(&harness.ctx), "the list is open");
    click_photo(&mut harness);
    assert!(!popup::any_open(&harness.ctx), "the click closed the list");
    assert_eq!(harness.state_mut().take_commands(), [], "the list's close");
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(
        chosen,
        turn("rotate_90_clockwise"),
        "after the list's close"
    );
    // The photo's right-click menu, opened at one corner and closed by a click at the other.
    let (near, far) = (photo_rect().min + egui::vec2(20.0, 20.0), photo_rect().max);
    right_click_at(&mut harness, near);
    assert!(popup::any_open(&harness.ctx), "the menu is open");
    harness.state_mut().forget_sent();
    let far = far - egui::vec2(20.0, 20.0);
    let primary = (PointerButton::Primary, Modifiers::NONE);
    drag(&mut harness, primary.0, primary.1, [far, far], 1);
    assert!(!popup::any_open(&harness.ctx), "the click closed the menu");
    assert_eq!(harness.state_mut().take_commands(), [], "the menu's close");
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(
        chosen,
        turn("rotate_90_clockwise"),
        "after the menu's close"
    );
    // With nothing open, the next click turns.
    click_photo(&mut harness);
    assert!(!harness.state_mut().take_commands().is_empty());
}

/// What is not a plain primary click on the photo turns nothing: a secondary press, a
/// primary press that went down just outside the photo and was let go on it, and a click
/// with A held, which pans; the turn stays chosen and the next plain click turns.
#[test]
fn a_press_that_is_no_plain_primary_click_on_the_photo_turns_nothing() {
    let photo = photo_rect();
    let centre = photo.center();
    // 2 points off the photo's left or top edge, let go 2 points on it: within the click's
    // threshold, so only where it began says it is no click.
    let left = photo.left_top() + egui::vec2(0.0, 40.0);
    let top = photo.left_top() + egui::vec2(40.0, 0.0);
    let cases = [
        (
            "a secondary click",
            centre,
            centre,
            PointerButton::Secondary,
            None,
        ),
        (
            "from outside, left",
            left - egui::vec2(2.0, 0.0),
            left + egui::vec2(2.0, 0.0),
            PointerButton::Primary,
            None,
        ),
        (
            "from outside, above",
            top - egui::vec2(0.0, 2.0),
            top + egui::vec2(0.0, 2.0),
            PointerButton::Primary,
            None,
        ),
        (
            "with A held",
            centre,
            centre,
            PointerButton::Primary,
            Some(Key::A),
        ),
    ];
    for (case, from, to, button, held) in cases {
        let mut harness = turning(CROPS[1].1);
        choose(&mut harness, turn("rotate_90_clockwise"));
        if let Some(key) = held {
            harness.key_down(key);
            harness.run();
        }
        drag(&mut harness, button, Modifiers::NONE, [from, to], 1);
        assert_eq!(harness.state_mut().take_commands(), [], "{case}");
        if let Some(key) = held {
            harness.key_up(key);
            harness.run();
        }
        let chosen = harness.state().shell.cursors.mode.chosen();
        assert_eq!(chosen, turn("rotate_90_clockwise"), "{case}");
        click_photo(&mut harness);
        assert!(!harness.state_mut().take_commands().is_empty(), "{case}");
    }
}

/// Orientation hidden from the view, in the values the session reports.
fn orientation_hidden(values: &mut Values) {
    let orientation = values
        .tools
        .iter_mut()
        .find(|tool| tool.tool == ORIENTATION);
    orientation.expect("Orientation among the tools").hidden = true;
}

/// A bench made for a case.
type Made = fn() -> Harness<'static, Bench>;

/// On a photo open for viewing only, and with Orientation hidden, each turn's line in
/// Geometry's list is disabled with the reason under the pointer, choosing it chooses
/// nothing, and a turn chosen before then turns nothing on a click.
#[test]
fn a_turn_that_cannot_run_is_disabled_with_its_reason_and_a_click_does_nothing() {
    let cases: [(&str, Made, &str); 2] = [
        (
            "viewing only",
            || {
                let photo = viewed_only(photo_at(OPEN_PHOTO));
                turning_on(bench(OperatingSystem::Nix), photo, CROPS[1].1, |_| {})
            },
            "open for viewing only",
        ),
        (
            "Orientation hidden",
            || {
                let photo = photo_at(OPEN_PHOTO);
                let bench = bench(OperatingSystem::Nix);
                turning_on(bench, photo, CROPS[1].1, orientation_hidden)
            },
            "Orientation hidden",
        ),
    ];
    for (case, make, why) in cases {
        let mut harness = make();
        open_list(&mut harness, "Geometry");
        let lines = cursor_lines(&harness);
        for name in NAMES {
            assert!(
                lines.contains(&(name.to_owned(), true)),
                "{case}: {name} in {lines:?}"
            );
            line(&harness, name).hover();
            harness.run();
            assert!(
                harness.query_by_label_contains(why).is_some(),
                "{case}: {name}"
            );
        }
        harness.key_press(Key::Escape);
        harness.run();
        for action in ACTIONS {
            choose(&mut harness, turn(action));
            let chosen = harness.state().shell.cursors.mode.chosen();
            assert_eq!(chosen, cursors::Cursor::SELECT, "{case}: {action}");
        }
        assert_eq!(harness.state_mut().take_commands(), [], "{case}");
    }
    // Chosen on a photo that takes edits, then the photo opened for viewing only, or
    // Orientation hidden: the turn stays chosen and a click turns nothing.
    for (case, edit) in [
        ("viewing only", None),
        (
            "Orientation hidden",
            Some(orientation_hidden as fn(&mut Values)),
        ),
    ] {
        let mut harness = turning(CROPS[1].1);
        choose(&mut harness, turn("rotate_90_clockwise"));
        let harness_after = match edit {
            None => {
                let photo = viewed_only(photo_at(OPEN_PHOTO));
                turning_on(harness, photo, CROPS[1].1, |_| {})
            }
            Some(edit) => turning_on(harness, photo_at(OPEN_PHOTO), CROPS[1].1, edit),
        };
        let mut harness = harness_after;
        let chosen = harness.state().shell.cursors.mode.chosen();
        assert_eq!(chosen, turn("rotate_90_clockwise"), "{case}");
        click_photo(&mut harness);
        assert_eq!(harness.state_mut().take_commands(), [], "{case}");
    }
}

/// The overlay's badge for `icon`'s name in the last frame, near `pointer`: where it drew
/// the icon, none where it drew none there.
fn badge_near(harness: &Harness<'_, Bench>, icon: &str, pointer: egui::Pos2) -> bool {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    let near = egui::Rect::from_center_size(pointer, egui::vec2(100.0, 100.0));
    let prefix = format!("icon {icon} ");
    (harness.output().shapes.iter()).any(|clipped| match &clipped.shape {
        egui::Shape::Mesh(mesh) => {
            (textures.meta(mesh.texture_id)).is_some_and(|meta| meta.name.starts_with(&prefix))
                && near.contains_rect(mesh.calc_bounds())
        }
        _ => false,
    })
}

/// Over the photo, a turn's pointer is its icon, here, with the system's pointers alone and
/// no pointer art, the overlay's badge beside the system's arrow; where it cannot act, the
/// not-allowed pointer and no badge. The icon drawn as the pointer is in
/// `geometry_pointers.rs`.
#[test]
fn over_the_photo_a_turn_s_pointer_carries_its_icon() {
    let given = ["interface.system_pointers=true"];
    let at = photo_rect().center();
    let mut harness = turning_on(
        bench_given(OperatingSystem::Nix, &given),
        photo_at(OPEN_PHOTO),
        CROPS[0].1,
        |_| {},
    );
    assert_eq!(pointer_at(&mut harness, at), egui::CursorIcon::Default);
    assert!(!badge_near(&harness, "rotate-right", at));
    choose(&mut harness, turn("rotate_90_clockwise"));
    assert_eq!(pointer_at(&mut harness, at), egui::CursorIcon::Default);
    assert!(badge_near(&harness, "rotate-right", at));
    let mut hidden = turning_on(
        bench_given(OperatingSystem::Nix, &given),
        photo_at(OPEN_PHOTO),
        CROPS[0].1,
        |_| {},
    );
    choose(&mut hidden, turn("rotate_90_clockwise"));
    let hidden = turning_on(hidden, photo_at(OPEN_PHOTO), CROPS[0].1, orientation_hidden);
    let mut hidden = hidden;
    assert_eq!(pointer_at(&mut hidden, at), egui::CursorIcon::NotAllowed);
    assert!(!badge_near(&hidden, "rotate-right", at));
}

/// A press held on one photo through a switch to another is let go as the open photo
/// changes: its release on the next photo turns nothing, so a press on one photo never
/// edits another.
#[test]
fn a_press_held_through_a_switch_turns_nothing() {
    use crate::testing::mirror::photo;
    let mut harness = turning(CROPS[0].1);
    choose(&mut harness, turn("rotate_90_clockwise"));
    let at = photo_rect().center();
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(at);
    harness.run();
    harness.event(press(true));
    harness.run();
    // The next photo, open, live and taking turns, the button still held where it went
    // down.
    let next = Photo {
        path: rooted("/photos/b.ARW"),
        ..photo(2)
    };
    let mut harness = turning_on(harness, next, CROPS[0].1, |_| {});
    harness.event(press(false));
    harness.run();
    assert_eq!(harness.state_mut().take_commands(), []);
}
