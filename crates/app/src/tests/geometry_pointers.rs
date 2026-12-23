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

//! The pointer over the photo of each Geometry cursor, through the app's frame (decisions 130
//! and 161; `docs/gui.md`, Pointers): while one is on, its own icon is the whole pointer,
//! drawn in the system pointer's colours, with no crosshair and no arrow; one table over
//! the six cursors and the states the photo can be in.

use apertrust_engine::session::photo_modes::{Mark, Shape, Style};
use apertrust_tools::processing::orientation::{ACTIONS, ORIENTATION};
use apertrust_tools::processing::rotate_and_perspective::ROTATE_AND_PERSPECTIVE;
use apertrust_ui::Icon;
use apertrust_ui::pointer::{self as api, Pointer};
use egui::PointerButton;

use super::*;

/// A Geometry cursor of the well and what its pointer is made of.
struct Case {
    name: &'static str,
    cursor: cursors::Cursor,
    /// Its Toolbar icon, which its pointer draws, and the icon's file name, which the
    /// overlay's badge's texture is named by.
    icon: (Icon, &'static str),
    kind: Kind,
}

/// What the cursor does, which decides the states its pointer has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// One of Orientation's four turns.
    Turn,
    /// Freehand rotation: a photo mode, its drag rotating.
    Freehand,
    /// Straighten, which cannot be chosen until it is built.
    Straighten,
}

const fn turn(name: &'static str, action: &'static str, icon: (Icon, &'static str)) -> Case {
    Case {
        name,
        cursor: cursors::Cursor {
            owner: cursors::Owner::Tool(ORIENTATION),
            id: action,
        },
        icon,
        kind: Kind::Turn,
    }
}

const fn rotation(name: &'static str, id: &'static str, icon: (Icon, &'static str)) -> Case {
    let kind = if id.len() == "straighten".len() {
        Kind::Straighten
    } else {
        Kind::Freehand
    };
    Case {
        name,
        cursor: cursors::Cursor {
            owner: cursors::Owner::Tool(ROTATE_AND_PERSPECTIVE),
            id,
        },
        icon,
        kind,
    }
}

/// The six cursors of the Geometry group, in the well's order.
const CASES: [Case; 6] = [
    rotation(
        "Freehand rotation",
        "freehand_rotation",
        (Icon::FreehandRotation, "freehand-rotation"),
    ),
    rotation("Straighten", "straighten", (Icon::Straighten, "straighten")),
    turn(
        "Rotate 90° anticlockwise",
        ACTIONS[0],
        (Icon::RotateLeft, "rotate-left"),
    ),
    turn(
        "Rotate 90° clockwise",
        ACTIONS[1],
        (Icon::RotateRight, "rotate-right"),
    ),
    turn(
        "Flip horizontally",
        ACTIONS[2],
        (Icon::FlipHorizontal, "flip-horizontal"),
    ),
    turn(
        "Flip vertically",
        ACTIONS[3],
        (Icon::FlipVertical, "flip-vertical"),
    ),
];

/// The states the photo and the cursor are in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// Select chosen: the cursor is not on.
    NotOn,
    /// The cursor is on and can act, the pointer over the photo.
    On,
    /// On, with `interface.system_pointers` on: no art is drawn.
    SystemPointers,
    /// On, the photo open for viewing only.
    ViewOnly,
    /// On, Orientation hidden from the view.
    OrientationHidden,
    /// On, in Touch mode.
    Touch,
    /// On, over a crop area that can move (Original format).
    CropArea,
    /// On, a right-drag drawing a line to level.
    RightDrag,
    /// On, the primary button held on the photo, not yet moved.
    Pressed,
}

const STATES: [Stage; 9] = [
    Stage::NotOn,
    Stage::On,
    Stage::SystemPointers,
    Stage::ViewOnly,
    Stage::OrientationHidden,
    Stage::Touch,
    Stage::CropArea,
    Stage::RightDrag,
    Stage::Pressed,
];

/// What the frame shows over the photo: egui's shape, the art handed to the system with it,
/// and whether the overlay drew the cursor's icon as a badge by the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Look {
    shape: egui::CursorIcon,
    art: Art,
    badge: bool,
}

/// Which pointer's art egui was given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Art {
    None,
    /// The cursor's icon pointer.
    Icon,
    /// The crosshair alone.
    Crosshair,
    /// Some other image.
    Other,
}

/// The bench on Linux with a photo open and live, `given` for the run, Geometry's tab shown
/// with Orientation's section open.
fn geometry(given: &[&str]) -> Harness<'static, Bench> {
    let mut harness = bench_given(OperatingSystem::Nix, given);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open(ORIENTATION, true);
    open(&mut harness, false, false);
    harness
}

/// The photo opened as the session reports it, for viewing only where `view_only` says,
/// Orientation's turns available where the photo takes edits and Orientation not `hidden`;
/// what the app sent so far looked at.
fn open(harness: &mut Harness<'static, Bench>, view_only: bool, hidden: bool) {
    let photo = Photo {
        width: EXTENT[0],
        height: EXTENT[1],
        ..photo_at(OPEN_PHOTO)
    };
    let photo = if view_only { viewed_only(photo) } else { photo };
    harness.state().queue(Event::Opened(photo));
    let through = harness.state().record.count();
    let mut values = Values {
        extent: EXTENT,
        ..photo_values(0.0, through)
    };
    let orientation = (values.tools.iter_mut()).find(|tool| tool.tool == ORIENTATION);
    let orientation = orientation.expect("Orientation among the tools");
    orientation.hidden = hidden;
    for action in &mut orientation.actions {
        action.available = !view_only;
    }
    harness.state().queue(Event::Values(values));
    harness.state().frame_shown(EXTENT);
    harness.run();
    harness.state_mut().forget_sent();
}

/// A crop area `[left, top, right, bottom]` in the photo's shares that a press grabs.
fn crop_area([left, top, right, bottom]: [f32; 4]) -> Mark {
    Mark {
        shape: Shape::Outline(vec![
            [left, top],
            [right, top],
            [right, bottom],
            [left, bottom],
        ]),
        style: Style::Crop,
        grabs: true,
        label: None,
        tones: None,
    }
}

/// What the pointer would be drawn as, the art of `pointer` in `harness`'s environment, made
/// as the frame makes it, in a context of its own.
pub(super) fn drawn(harness: &Harness<'_, Bench>, pointer: Pointer) -> Option<api::PointerImage> {
    let ctx = egui::Context::default();
    api::set_env(&ctx, api::env(&harness.ctx));
    let mut image = None;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        api::request(ui.ctx(), pointer);
        image = api::finish(ui.ctx()).image;
    });
    output.textures_delta.clear();
    image
}

/// What the last frame showed with the pointer at `at`, for the cursor with `icon`.
fn look(harness: &Harness<'_, Bench>, icon: (Icon, &str), at: egui::Pos2) -> Look {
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
            if is(Pointer::Cursor(icon.0)) {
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
        badge: badge_near(harness, icon.1, at),
    }
}

/// Whether the overlay drew the icon named `icon` near `pointer` in the last frame.
pub(super) fn badge_near(harness: &Harness<'_, Bench>, icon: &str, pointer: egui::Pos2) -> bool {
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

/// The bench for `case` in `state`, the cursor on where the state says, and the point
/// over the photo to look at.
fn made(case: &Case, state: Stage) -> (Harness<'static, Bench>, egui::Pos2) {
    let at = photo_rect().center();
    let given: &[&str] = match state {
        Stage::SystemPointers => &["interface.system_pointers=true"],
        Stage::Touch => &["interface.mode=touch"],
        Stage::NotOn
        | Stage::On
        | Stage::ViewOnly
        | Stage::OrientationHidden
        | Stage::CropArea
        | Stage::RightDrag
        | Stage::Pressed => &[],
    };
    let mut harness = geometry(given);
    if state == Stage::NotOn {
        return (harness, at);
    }
    match case.kind {
        Kind::Turn | Kind::Straighten => {
            let ctx = harness.ctx.clone();
            harness.state_mut().shell.choose_cursor(case.cursor, &ctx);
            harness.run();
        }
        Kind::Freehand => {
            let on = Some((FREEHAND_ROTATION, PhotoModeKind::Adjust));
            let area = [0.25, 0.25, 0.75, 0.75];
            let marks = (state == Stage::CropArea).then(|| crop_area(area));
            told_marks(&mut harness, on, marks.into_iter().collect());
        }
    }
    // A turn chosen on a photo that took edits, which then opens for viewing only or with
    // Orientation hidden: it stays chosen, and cannot act.
    match state {
        Stage::ViewOnly => open(&mut harness, true, false),
        Stage::OrientationHidden => open(&mut harness, false, true),
        _ => {}
    }
    (harness, at)
}

/// What the pointer over the photo is, for each cursor in each state the photo can be in:
/// its icon, drawn in the system pointer's colours, where it can act, with no crosshair and
/// no arrow; the overlay's badge by the system's arrow where no art is drawn; the system's
/// not-allowed pointer where a turn cannot run; Freehand rotation's move pointer over a
/// crop area that can move and its crosshair while a right-drag draws its line; in Touch
/// mode no pointer of the icon's; and none for Straighten, which cannot be chosen.
#[test]
fn over_the_photo_each_geometry_cursor_s_pointer_is_its_icon() {
    use egui::CursorIcon::{Crosshair, Default, Move, NotAllowed};
    for case in &CASES {
        for state in STATES {
            let (mut harness, at) = made(case, state);
            let label = format!("{} {state:?}", case.name);
            let on = case.kind != Kind::Straighten;
            // `Some` where the state applies to the cursor.
            let want = |shape, art, badge| Some(Look { shape, art, badge });
            let expected = match (case.kind, state) {
                // Select is chosen, or the cursor cannot be: the arrow, nothing drawn.
                (_, Stage::NotOn) | (Kind::Straighten, _) => want(Default, Art::None, false),
                (Kind::Turn | Kind::Freehand, Stage::On | Stage::Pressed) => {
                    want(Default, Art::Icon, false)
                }
                (Kind::Turn | Kind::Freehand, Stage::SystemPointers) => {
                    want(Default, Art::None, true)
                }
                (Kind::Turn, Stage::ViewOnly | Stage::OrientationHidden) => {
                    want(NotAllowed, Art::None, false)
                }
                (Kind::Turn, Stage::Touch) => want(Crosshair, Art::Crosshair, true),
                (Kind::Freehand, Stage::Touch) => want(Default, Art::None, false),
                (Kind::Freehand, Stage::CropArea) => want(Move, Art::None, false),
                (Kind::Freehand, Stage::RightDrag) => want(Crosshair, Art::Crosshair, false),
                // A turn has no crop area to move nor a line to draw, and Freehand
                // rotation's photo is neither viewed only nor without Orientation.
                (Kind::Turn, Stage::CropArea | Stage::RightDrag)
                | (Kind::Freehand, Stage::ViewOnly | Stage::OrientationHidden) => None,
            };
            let Some(expected) = expected else {
                continue;
            };
            // Where the pointer is held when it is looked at.
            let held = if state == Stage::RightDrag {
                let to = at + egui::vec2(60.0, 0.0);
                harness.hover_at(at);
                harness.run();
                let press = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                harness.event(press(true));
                harness.run();
                harness.event(egui::Event::PointerMoved(to));
                harness.run();
                to
            } else if state == Stage::Pressed {
                harness.hover_at(at);
                harness.run();
                harness.event(egui::Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                });
                harness.run();
                at
            } else {
                pointer_at(&mut harness, at);
                at
            };
            let seen = look(&harness, case.icon, held);
            assert_eq!(seen, expected, "{label}");
            // The icon pointer is the whole pointer: a box the size of the system's
            // arrow, its hotspot at its centre.
            if on && expected.art == Art::Icon {
                let image = harness.output().platform_output.cursor_image.clone();
                let image = image.expect("the icon pointer");
                assert_eq!(image.size, [24, 24], "{label}");
                assert_eq!(image.hotspot, [12, 12], "{label}");
            }
        }
    }
}

/// Each icon pointer is its own cursor's, so no two of the six are the same image, and the
/// turns' pointers differ from the crosshair.
#[test]
fn the_six_icon_pointers_are_six_images() {
    let harness = geometry(&[]);
    let images: Vec<_> = CASES
        .iter()
        .map(|case| drawn(&harness, Pointer::Cursor(case.icon.0)).expect("an image"))
        .collect();
    for (a, first) in images.iter().enumerate() {
        for second in &images[a + 1..] {
            assert_ne!(first.rgba, second.rgba);
        }
    }
    let precise = drawn(&harness, Pointer::Precise { badge: None }).expect("the crosshair");
    assert!(images.iter().all(|image| image.rgba != precise.rgba));
}
