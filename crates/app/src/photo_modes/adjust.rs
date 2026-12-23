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

//! An Adjust photo mode on the photo (decision 124; `docs/cursors.md`, Photo modes): a
//! press on the photo, or the Viewer round it, sent as the gestures its declaration takes,
//! `PhotoModeCommand::Gesture`, which the session applies through its tool. The app runs
//! no code of the tool's: what a press does is the declaration's
//! ([`AdjustDef::takes`]).
//!
//! - **A drag,** past the picker's 6 points ([`pickers::dragging`]), is sent at each move,
//!   `done: false`, from the press to the pointer, and once more at its release, `done:
//!   true`, each with the keys held at the press, Shift and Cmd or Ctrl (`Keys`), whatever
//!   they do after; a press let go within them sends nothing.
//! - **The secondary press** is the right press, Control and the press on the Mac, and in
//!   Touch mode a finger's long press then a drag (decision 94), sent with `secondary`;
//!   while the photo mode takes one the photo's menu does not open (decision 91), since
//!   its press is this area's. A line it draws ([`AdjustDef::draws_line`]) shorter than
//!   [`LEAST_LINE`] on the screen is let go as a drag of no length, changing nothing.
//! - **A pinch, or A held,** ends a drag where it was, as it ends a picker's.
//! - **Its marks,** its tool's controls on the photo as the session's `PhotoMode` fact
//!   gives them, drawn with the on-photo overlay by their style ([`paint`]), the move
//!   pointer over one a press grabs and while it is dragged. Over a frame that grabs, what
//!   a press would grab, [`frame_grab`] within [`BORDER`] points, as its tool's drag reads
//!   it: a resize pointer over a corner or an edge, the move pointer inside, the arrow
//!   outside; and while one of its corners or edges is dragged, that handle drawn held.
//! - **To screen readers** each mark a node named by its style, "Crop area", "Crop frame"
//!   or "Line",
//!   its value where it lies in percent of the photo ([`name_marks`]); and a polite live
//!   region saying what a gesture changed once its release is reported, "Rotation +3.40°"
//!   ([`Said`]).

use apertrust_engine::session::photo_modes::{
    FrameGrab, Keys, LEAST_LINE, Mark, MarkLabel, PhotoGesture, Shape, Style, frame_grab,
};
use apertrust_engine::session::{ControlValue, PhotoModeRef, Values};
use apertrust_plugin::ImageContext;
use apertrust_tools::{AdjustDef, ProcessingTool, Row};
use apertrust_ui::Icon;
use apertrust_ui::components::keep_keys;
use apertrust_ui::i18n::Args;
use apertrust_ui::overlay::{self, Grip, Overlay, Weight};
use apertrust_ui::pointer::{self, Pointer, Resize};
use apertrust_ui::touch::{self, Secondary};
use apertrust_ui::{Mode, Translator};
use eframe::egui::{self, Key, PointerButton, Pos2, Rect, Response, Sense, pos2};
use egui::accesskit::{Action, Role};

use crate::pickers;

/// Whether `adjust` takes a drag of the press, the secondary one where `secondary` says.
pub fn takes(adjust: &AdjustDef, secondary: bool) -> bool {
    adjust.takes(&PhotoGesture::Drag {
        from: [0.0; 2],
        to: [0.0; 2],
        secondary,
        keys: Keys::default(),
        border: [0.0; 2],
    })
}

/// Whether `adjust` takes any press on the photo, which then is its.
pub fn takes_any(adjust: &AdjustDef) -> bool {
    takes(adjust, false) || takes(adjust, true)
}

/// The id of the area that takes the photo mode's presses.
pub fn id() -> egui::Id {
    egui::Id::unique("adjust on the photo")
}

/// Where a press under way is kept between frames.
fn press_key() -> egui::Id {
    id().with("press")
}

/// Forgets a press under way, as the open photo changes, so its drag never reaches the
/// next photo (`let_go_on_switch`).
pub fn let_go(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Press>(press_key()));
}

/// The area that takes the Adjust photo mode's presses: the Viewer's `slot`, the photo and
/// round it, registered under what is drawn over the photo after it, the caption among it.
/// While A held pans (`panning`) it takes none, the pan having the drag. Clicks and drags
/// alone, no focus, as the Viewer's background: it is no stop of its own (#1056).
pub fn press_area(ui: &mut egui::Ui, slot: Rect, panning: bool) -> Response {
    let sense = if panning {
        Sense::hover()
    } else {
        Sense::CLICK | Sense::DRAG
    };
    ui.interact(slot, id(), sense)
}

/// The radius of the circle at each end of a line, in points: darktable's 3 at the ends of
/// rotate and perspective's line (`ashift.c:4277-4282`).
const LINE_END: f32 = 3.0;

/// How near a line, in points, a press grabs it: half a square handle's 10.
const NEAR_LINE: f32 = 5.0;

/// How near a frame's corner or edge, in points, a press grabs it: darktable's 30
/// (`crop.c:1688`, `1914`).
pub const BORDER: f32 = 30.0;

/// The Adjust photo mode on, as its presses read it.
pub struct Adjusting<'a> {
    pub adjust: &'static AdjustDef,
    /// The whole photo's rectangle on the screen, at the zoom: a gesture's points are 0 to
    /// 1 across it, past them over the Viewer round it, and so are its marks'.
    pub photo: Rect,
    /// Its marks, as the session's latest fact gives them.
    pub marks: &'a [Mark],
    /// A held: the pan takes the pointer.
    pub panning: bool,
    /// Where a drag rotates the photo, the pointer's icon; none for a mode whose drag does
    /// not.
    pub rotates: Option<Rotates<'a>>,
}

/// What the pointer over the photo is where a drag of the photo mode rotates it, Freehand
/// rotation's (`docs/cursors.md`, Photo modes): the icon of its cursor, drawn as the
/// pointer itself (`Pointer::Cursor`), and where no image carries it, as the overlay's
/// badge by the pointer. A drag turns the photo about its pivot, so the pointer's hotspot
/// is the icon's centre and not where the drag started.
#[derive(Clone, Copy)]
pub struct Rotates<'a> {
    pub icon: Icon,
    /// The overlay the badge is drawn on, over `area`, the part of the photo on screen.
    pub overlay: &'a Overlay<'a>,
    pub area: Rect,
}

/// A press on the area, between its press and its release.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    /// Where it went down, on the screen.
    origin: Pos2,
    /// Where it went down on the photo, mapped once: a drag's steps may change the photo's
    /// extent and so its rectangle, and the session knows a step's drag by this point.
    from: [f32; 2],
    /// The button held: the primary for Control and the press on the Mac, and for a
    /// finger.
    button: PointerButton,
    secondary: bool,
    /// The keys held as it went down, its drag's for the whole of it.
    keys: Keys,
    /// [`BORDER`] in the photo's shares at the zoom it went down at.
    border: [f32; 2],
    /// Whether it went down on a mark a press grabs.
    grabbed: bool,
    /// What it grabbed of a frame that grabs, where it went down on one.
    frame: Option<FrameGrab>,
    /// Where the drag was sent to last, once past the click's 6 points.
    last: Option<Pos2>,
}

/// A gesture of a press, to be sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub gesture: PhotoGesture,
    /// Whether it is its press's first, which begins a new gesture whatever became of the
    /// one before: a press dropped with no release, as the open photo changes
    /// ([`let_go`]) or the photo mode ends under it, sends none.
    pub first: bool,
    /// Whether it is the release.
    pub done: bool,
    /// Whether its press went down on what a frame's drag takes, a corner, an edge or
    /// inside it, as the arrows' nudge always does, or is the secondary press, whose
    /// reset takes the frame wherever it went down: a new crop's first such gesture
    /// starts from the last aspect chosen, one elsewhere writes nothing.
    pub framed: bool,
}

/// The gestures the presses on `response`, the area [`press_area`] registered, made this
/// frame, in order.
pub fn gestures(ui: &egui::Ui, response: &Response, on: &Adjusting<'_>) -> Vec<Step> {
    let ctx = ui.ctx();
    let key = press_key();
    let mut press: Option<Press> = ctx.data(|d| d.get_temp(key));
    let (pos, origin, modifiers, primary, secondary) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.press_origin(),
            i.modifiers,
            i.pointer.button_pressed(PointerButton::Primary),
            i.pointer.button_pressed(PointerButton::Secondary),
        )
    });
    let touch = apertrust_ui::mode(ctx) == Mode::Touch;
    // A pinch zooms and A held pans: a drag under way ends where it was.
    let pinching = on.panning || ui.input(|i| i.multi_touch().is_some());
    let held = |button| ui.input(|i| i.pointer.button_down(button));
    let let_go = |button| ui.input(|i| i.pointer.button_released(button));
    // A press whose release this never saw, as the photo mode turned off under it, is over.
    press = press.filter(|p| held(p.button) || let_go(p.button));
    let released = press.is_some_and(|p| let_go(p.button) || pinching);
    // A press on the area, not on what is drawn over it: a secondary one where the photo
    // mode takes it, a primary one where it takes that, or in Touch mode where a long press
    // may yet make it secondary.
    if press.is_none()
        && !pinching
        && (primary || secondary)
        && response.hovered()
        && let Some(origin) = origin.or(pos)
    {
        let mac = ctx.os() == egui::os::OperatingSystem::Mac;
        let button = if secondary {
            PointerButton::Secondary
        } else {
            PointerButton::Primary
        };
        let secondary = secondary || pickers::mac_right_click(modifiers, mac);
        let taken = takes(on.adjust, secondary) || (touch && takes(on.adjust, true));
        let border = border(on.photo);
        let from = crate::viewer::photo_point(on.photo, origin);
        press = taken.then_some(Press {
            origin,
            from,
            button,
            secondary,
            keys: Keys {
                shift: modifiers.shift,
                command: modifiers.command,
            },
            border,
            grabbed: grabs(on.marks, on.photo, origin),
            frame: framed(on.marks, from, border).filter(|grab| *grab != FrameGrab::NONE),
            last: None,
        });
    }
    // In Touch mode a finger held still is the secondary press, the right-click's.
    if touch
        && response.long_touched()
        && let Some(p) = press.as_mut()
        && p.last.is_none()
        && takes(on.adjust, true)
    {
        p.secondary = true;
        touch::take(ctx, Secondary::Own);
    }
    let at = |pos: Pos2| crate::viewer::photo_point(on.photo, pos);
    let drag = |p: &Press, to: [f32; 2]| PhotoGesture::Drag {
        from: p.from,
        to,
        secondary: p.secondary,
        keys: p.keys,
        border: p.border,
    };
    let mut sent = Vec::new();
    if let Some(p) = press
        && released
    {
        press = None;
        let to = pos.filter(|_| !pinching).or(p.last).unwrap_or(p.origin);
        let dragged = p.last.is_some() || pickers::dragging(p.origin, to);
        // A line too short to straighten changes nothing.
        let short = on.adjust.draws_line(p.secondary) && p.origin.distance(to) < LEAST_LINE;
        let to = if short { p.from } else { at(to) };
        // A secondary press that draws no line is a click of its own, as Crop's
        // right-click resetting its frame: sent at its release as a drag of no length.
        let clicked = p.secondary && !on.adjust.draws_line(true);
        let to = if clicked && !dragged { p.from } else { to };
        if (dragged || clicked) && takes(on.adjust, p.secondary) {
            sent.push(Step {
                gesture: drag(&p, to),
                first: p.last.is_none(),
                done: true,
                framed: p.frame.is_some() || p.secondary,
            });
        }
    } else if let (Some(p), Some(pos)) = (press.as_mut(), pos)
        && (p.last.is_some() || pickers::dragging(p.origin, pos))
        && p.last != Some(pos)
    {
        if takes(on.adjust, p.secondary) {
            sent.push(Step {
                gesture: drag(p, at(pos)),
                first: p.last.is_none(),
                done: false,
                framed: p.frame.is_some() || p.secondary,
            });
            p.last = Some(pos);
        } else {
            // A finger's primary drag the photo mode does not take.
            press = None;
        }
    }
    // The crosshair while a line is drawn, as darktable's; a frame's pointer for what a
    // press grabs of it, and while it is dragged; the move pointer over a mark a press
    // grabs and while it is dragged.
    let hovered = pos.filter(|_| response.hovered());
    let over = hovered.is_some_and(|pos| grabs(on.marks, on.photo, pos));
    let over_frame = hovered.and_then(|pos| {
        framed(
            on.marks,
            crate::viewer::photo_point(on.photo, pos),
            border(on.photo),
        )
    });
    match press {
        Some(p) if p.last.is_some() && on.adjust.draws_line(p.secondary) => {
            pointer::request(ctx, Pointer::Precise { badge: None });
        }
        Some(Press {
            frame: Some(grab),
            secondary: false,
            ..
        }) => {
            pointer::request(ctx, frame_pointer(grab));
        }
        Some(p) if p.grabbed && !p.secondary => {
            pointer::request(ctx, Pointer::Move);
        }
        None if on.panning => {}
        None if over_frame.is_some() => {
            pointer::request(ctx, over_frame.map_or(Pointer::Arrow, frame_pointer));
        }
        None if over => {
            pointer::request(ctx, Pointer::Move);
        }
        // The icon where a drag rotates: over the photo, and while a press that may rotate
        // is held, moved or not.
        Some(p) if !p.secondary => rotating(ctx, on, pos, touch),
        None => rotating(
            ctx,
            on,
            hovered.filter(|pos| on.photo.contains(*pos)),
            touch,
        ),
        Some(_) => {}
    }
    ctx.data_mut(|d| match press {
        Some(p) => {
            d.insert_temp(key, p);
        }
        None => d.remove::<Press>(key),
    });
    sent
}

/// The pointer where a drag rotates the photo, at `pos` if there is one: the icon of its
/// cursor ([`Rotates`]), with the overlay's badge where the pointer's image does not carry
/// it; in Touch mode, `touch`, nothing, a finger having no pointer to carry it.
fn rotating(ctx: &egui::Context, on: &Adjusting<'_>, pos: Option<Pos2>, touch: bool) {
    let (Some(rotates), Some(pos), false) = (on.rotates, pos, touch) else {
        return;
    };
    let shown = pointer::request(ctx, Pointer::Cursor(rotates.icon));
    if !shown.badge_in_pointer {
        let size = pointer::env(ctx).fallback_badge(ctx.pixels_per_point());
        (rotates.overlay).badge(rotates.icon, pos, rotates.area, size, size);
    }
}

/// Whether a drag under way has gone past the click's 6 points, its steps sent.
pub fn dragging(ctx: &egui::Context) -> bool {
    let press: Option<Press> = ctx.data(|d| d.get_temp(press_key()));
    press.is_some_and(|press| press.last.is_some())
}

/// Whether Esc gives up the drag under way this frame (`docs/cursors.md`, Photo modes):
/// its press forgotten, so its release sends nothing, for the session to put its tool back
/// as it stood (`Command::CancelGesture`), the photo mode staying on.
pub fn gives_up(ui: &egui::Ui) -> bool {
    let esc = ui.input(|i| i.key_pressed(Key::Escape) && i.modifiers.is_none());
    let gives_up = esc && dragging(ui.ctx());
    if gives_up {
        let_go(ui.ctx());
    }
    gives_up
}

/// Whether the person leaves a photo mode whose marks hold a frame, Crop's, this frame
/// (`docs/cursors.md`, Photo modes): Enter with nothing focused but the photo or the
/// frame's own node ([`name_marks`]), now or as the last frame ended, `enter_kept` false
/// ([`crate::Shell::find_keys`]), since a field typed in lets the focus go at its own
/// Enter, before the Viewer is drawn; or a double-click inside the frame on `response`,
/// the area [`press_area`] registered. Each drag was a step at its release: leaving
/// commits nothing.
pub fn leaves(ui: &egui::Ui, response: &Response, on: &Adjusting<'_>, enter_kept: bool) -> bool {
    if frame(on.marks).is_none() {
        return false;
    }
    let focused = ui.ctx().memory(|m| m.focused());
    let free = !enter_kept
        && focused.is_none_or(|id| id == frame_id() || id == crate::zoom::photo_view_id());
    let enter = free && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none());
    let inside = (response.interact_pointer_pos()).is_some_and(|pos| {
        let at = crate::viewer::photo_point(on.photo, pos);
        framed(on.marks, at, border(on.photo)).is_some_and(|grab| grab != FrameGrab::NONE)
    });
    enter || (response.double_clicked() && inside)
}

/// The id of the node of a frame on the photo, which takes the focus and the arrows.
pub fn frame_id() -> egui::Id {
    id().with("frame")
}

/// The move the arrows ask of the frame among `marks` while its node has the focus, placed
/// over `photo`: a drag of its centre by a screen pixel, ten with Shift, sent as one
/// gesture with no keys of a drag's, so Shift locks no side. None while a press on the
/// photo is under way, whose drag's next step would start again from the moved frame.
pub fn nudge(ui: &egui::Ui, photo: Rect, marks: &[Mark]) -> Option<PhotoGesture> {
    let ctx = ui.ctx();
    let pressed = ctx.data(|d| d.get_temp::<Press>(press_key())).is_some();
    if pressed || !ctx.memory(|m| m.has_focus(frame_id())) {
        return None;
    }
    let frame = frame(marks)?;
    let (step, shift) = ui.input(|i| {
        let by = |key, step: [f32; 2]| i.key_pressed(key).then_some(step);
        let step = (by(Key::ArrowLeft, [-1.0, 0.0]))
            .or_else(|| by(Key::ArrowRight, [1.0, 0.0]))
            .or_else(|| by(Key::ArrowUp, [0.0, -1.0]))
            .or_else(|| by(Key::ArrowDown, [0.0, 1.0]));
        (step, i.modifiers.shift)
    });
    let [dx, dy] = step?;
    // A screen pixel in points, as the photo is drawn.
    let by = if shift { 10.0 } else { 1.0 } / ctx.pixels_per_point();
    let size = photo.size().max(egui::vec2(1.0, 1.0));
    let from = [frame.center().x, frame.center().y];
    let to = [from[0] + dx * by / size.x, from[1] + dy * by / size.y];
    Some(PhotoGesture::Drag {
        from,
        to,
        secondary: false,
        keys: Keys::default(),
        border: [0.0; 2],
    })
}

/// [`BORDER`] in the shares of the whole photo drawn at `photo`, across and down.
fn border(photo: Rect) -> [f32; 2] {
    [photo.width(), photo.height()].map(|side| if side > 0.0 { BORDER / side } else { 0.0 })
}

/// What a press at `at`, in the photo's shares, grabs of the first frame of `marks` that
/// grabs, `border` across and down from its corners and edges ([`frame_grab`]); none with
/// no such frame.
fn framed(marks: &[Mark], at: [f32; 2], border: [f32; 2]) -> Option<FrameGrab> {
    marks
        .iter()
        .find_map(|mark| match (&mark.shape, mark.style) {
            (Shape::Outline(corners), Style::Frame) if mark.grabs => {
                Some(frame_grab(corners, at, border))
            }
            _ => None,
        })
}

/// The pointer over what a press grabs of a frame, darktable's (`crop.c:1812-1840`): a
/// resize pointer over a corner or an edge, the move pointer inside, the arrow outside.
fn frame_pointer(grab: FrameGrab) -> Pointer {
    match grab {
        FrameGrab::LEFT => Pointer::Resize(Resize::West),
        FrameGrab::TOP => Pointer::Resize(Resize::North),
        FrameGrab::RIGHT => Pointer::Resize(Resize::East),
        FrameGrab::BOTTOM => Pointer::Resize(Resize::South),
        FrameGrab::TOP_LEFT => Pointer::Resize(Resize::NorthWest),
        FrameGrab::TOP_RIGHT => Pointer::Resize(Resize::NorthEast),
        FrameGrab::BOTTOM_RIGHT => Pointer::Resize(Resize::SouthEast),
        FrameGrab::BOTTOM_LEFT => Pointer::Resize(Resize::SouthWest),
        FrameGrab::NONE => Pointer::Arrow,
        _ => Pointer::Move,
    }
}

/// The handle of a frame a drag under way holds: the corner or edge its press grabbed,
/// once it moves past the click's 6 points; none for a move, a secondary press, a
/// right-click's or a long press's, or no drag.
pub fn held(ctx: &egui::Context) -> Option<Grip> {
    let press: Press = ctx.data(|d| d.get_temp(press_key()))?;
    if press.secondary {
        return None;
    }
    press.last?;
    Some(match press.frame? {
        FrameGrab::TOP_LEFT => Grip::TopLeft,
        FrameGrab::TOP => Grip::Top,
        FrameGrab::TOP_RIGHT => Grip::TopRight,
        FrameGrab::RIGHT => Grip::Right,
        FrameGrab::BOTTOM_RIGHT => Grip::BottomRight,
        FrameGrab::BOTTOM => Grip::Bottom,
        FrameGrab::BOTTOM_LEFT => Grip::BottomLeft,
        FrameGrab::LEFT => Grip::Left,
        _ => return None,
    })
}

/// Whether `at`, on the screen, is on a mark of `marks` a press grabs, placed over `photo`:
/// inside an outline, or within [`NEAR_LINE`] of a line.
pub(super) fn grabs(marks: &[Mark], photo: Rect, at: Pos2) -> bool {
    let screen = |[x, y]: [f32; 2]| overlay::to_screen(photo, pos2(x, y));
    let place = |points: &[[f32; 2]]| -> Vec<Pos2> { points.iter().map(|&p| screen(p)).collect() };
    (marks.iter())
        .filter(|mark| mark.grabs)
        .any(|mark| match &mark.shape {
            Shape::Outline(corners) => inside(&place(corners), at),
            Shape::Pointer | Shape::Point(_) => false,
            Shape::Line(ends) => {
                let [a, b] = ends.map(screen);
                let along = b - a;
                let t = ((at - a).dot(along) / along.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
                (a + along * t).distance(at) <= NEAR_LINE
            }
        })
}

/// Whether `at` is inside the outline through `corners`: an odd number of its sides cross
/// the line from `at` to the right.
fn inside(corners: &[Pos2], at: Pos2) -> bool {
    let n = corners.len();
    (0..n)
        .filter(|&i| {
            let (a, b) = (corners[i], corners[(i + 1) % n]);
            (a.y > at.y) != (b.y > at.y) && at.x < a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x)
        })
        .count()
        % 2
        == 1
}

/// Draws `marks` with the on-photo overlay, `overlay` placing them over the whole photo
/// (`docs/gui.md`, On-photo overlays): a crop area's and a frame's outside dimmed first,
/// then every mark in the overlay's line, a crop area, a frame and an outline as a closed
/// outline, a line with a circle at each end, as darktable draws rotate and perspective's
/// (`ashift.c:4178-4198`, `4269-4285`); then a frame's handles over it, `held` the one a
/// drag holds ([`held`]); then each outline's label, its lines in `words`, in its centre,
/// kept inside `shown`, the part of the photo on screen ([`Overlay::centred_label`]).
pub fn paint(
    overlay: &Overlay<'_>,
    marks: &[Mark],
    held: Option<Grip>,
    words: &Translator,
    shown: Rect,
) {
    let at = |[x, y]: [f32; 2]| pos2(x, y);
    for mark in marks {
        if let (Shape::Outline(corners), Style::Crop | Style::Frame) = (&mark.shape, mark.style) {
            overlay.dim_outside(&corners.iter().map(|&p| at(p)).collect::<Vec<_>>());
        }
    }
    for mark in marks {
        let drawn = overlay::Mark::new(Weight::Normal);
        let drawn = match &mark.shape {
            Shape::Outline(corners) => drawn.outline(corners.iter().map(|&p| at(p))),
            Shape::Line([from, to]) => drawn
                .line([at(*from), at(*to)])
                .circle(at(*from), LINE_END)
                .circle(at(*to), LINE_END),
            // A reading photo mode's cursor and pin, drawn by its own painter
            // ([`super::reading::paint`]).
            Shape::Pointer | Shape::Point(_) => continue,
        };
        overlay.stroke(&drawn);
    }
    for mark in marks {
        if let (Shape::Outline(corners), Style::Frame) = (&mark.shape, mark.style) {
            overlay.grips(bounds(corners), held);
        }
    }
    for mark in marks {
        if let (Shape::Outline(corners), Some(label)) = (&mark.shape, &mark.label) {
            let lines = label_lines(label, words, false);
            overlay.centred_label(bounds(corners), &lines, shown);
        }
    }
}

/// `label`'s lines in `words`, each message with its numbers; `spoken`, for screen
/// readers, each by its `-spoken` message where the locale has one, "4179 by 2786
/// pixels" for "4179 × 2786 px".
pub(super) fn label_lines(label: &MarkLabel, words: &Translator, spoken: bool) -> Vec<String> {
    (label.lines.iter())
        .map(|line| {
            let mut args = Args::new();
            for (name, value) in &line.args {
                args.set(name.clone(), f64::from(*value));
            }
            let said = format!("{}-spoken", line.id);
            let id = if spoken && words.has(&said) {
                &said
            } else {
                &line.id
            };
            words.text_with(id, Some(&args))
        })
        .collect()
}

/// The box round the first `Frame` mark among `marks`, in the photo's coordinates: where
/// the guides go while its photo mode draws them there ([`crate::App::guides_in_frame`]).
pub fn frame(marks: &[Mark]) -> Option<Rect> {
    marks
        .iter()
        .find_map(|mark| match (&mark.shape, mark.style) {
            (Shape::Outline(corners), Style::Frame) if !corners.is_empty() => Some(bounds(corners)),
            _ => None,
        })
}

/// The box round `corners`, in the photo's coordinates.
fn bounds(corners: &[[f32; 2]]) -> Rect {
    Rect::from_points(&corners.iter().map(|&[x, y]| pos2(x, y)).collect::<Vec<_>>())
}

/// Names `marks` to screen readers, each a node over where it is drawn inside `area`, the
/// photo area shown, placed over `photo`, the whole photo: by its style, a crop area, a
/// frame, a fixed tone, a line or an outline, its value its label's
/// words where it has them, else where it lies in percent of the photo, a line's from its
/// start to its end, an outline's from its box's top left to its bottom right. A frame's
/// node takes the focus, after the photo's, and the arrows ([`nudge`]). A mark wholly out
/// of the part shown has none, and so has one at the pointer, which screen readers follow.
pub fn name_marks(ui: &mut egui::Ui, area: Rect, photo: Rect, marks: &[Mark]) {
    let words = apertrust_ui::translator(ui.ctx());
    let percent = |share: f32| words.format_number(f64::from((share * 100.0).round()), 0, false);
    for (i, mark) in marks.iter().enumerate() {
        let name = match (&mark.shape, mark.style) {
            // At the live pointer, which screen readers follow already.
            (Shape::Pointer, _) => continue,
            (_, Style::Crop) => "photo-mark-crop",
            (_, Style::Frame) => "photo-mark-frame",
            (_, Style::Tone | Style::Pin) | (Shape::Point(_), Style::Normal) => "photo-mark-tone",
            (Shape::Line(_), Style::Normal) => "photo-mark-line",
            (Shape::Outline(_), Style::Normal) => "photo-mark-outline",
        };
        let [start, end] = match &mark.shape {
            Shape::Pointer => continue,
            Shape::Point(point) => [*point, *point],
            Shape::Line(ends) => *ends,
            Shape::Outline(corners) if corners.is_empty() => continue,
            Shape::Outline(corners) => {
                let along = |axis: usize| corners.iter().map(move |p| p[axis]);
                let min = [0, 1].map(|axis| along(axis).fold(f32::INFINITY, f32::min));
                let max = [0, 1].map(|axis| along(axis).fold(f32::NEG_INFINITY, f32::max));
                [min, max]
            }
        };
        let [start_at, end_at] = [start, end].map(|[x, y]| overlay::to_screen(photo, pos2(x, y)));
        let drawn = Rect::from_two_pos(start_at, end_at);
        let rect = drawn.expand(NEAR_LINE).intersect(area);
        if !rect.is_positive() {
            continue;
        }
        // A frame's node takes the focus after the photo's, and the arrows ([`nudge`]).
        let response = if mark.style == Style::Frame {
            let keeps = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            keep_keys(ui.ctx(), frame_id(), keeps);
            ui.interact(rect, frame_id(), Sense::focusable_noninteractive())
        } else if mark.style == Style::Pin {
            // A reading mode's fixed point takes the focus after the photo's, and ↑ ↓
            // ([`super::reading::keys`]), where a click has just fixed it.
            let keeps = egui::EventFilter {
                vertical_arrows: true,
                ..Default::default()
            };
            keep_keys(ui.ctx(), super::reading::fixed_id(), keeps);
            let response = ui.interact(
                rect,
                super::reading::fixed_id(),
                Sense::focusable_noninteractive(),
            );
            super::reading::focus_fixed(ui.ctx(), &response);
            response
        } else {
            ui.interact(rect, id().with(("mark", i)), Sense::hover())
        };
        let mut args = Args::new();
        args.set("left", percent(start[0]));
        args.set("top", percent(start[1]));
        args.set("right", percent(end[0]));
        args.set("bottom", percent(end[1]));
        let label = words.text(name);
        // Its words spoken where it has them, "4179 by 2786 pixels, 3:2", else where it
        // lies.
        let value = match &mark.label {
            Some(said) => label_lines(said, &words, true).join(", "),
            None => words.text_with("photo-mark-at", Some(&args)),
        };
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Group, true, &label));
        let fixed = mark.style == Style::Pin;
        (ui.ctx()).accesskit_node_builder(response.id, |node| {
            node.set_value(value);
            // A fixed place's ↑ ↓, as a screen reader offers them ([`super::reading::keys`]).
            if fixed {
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
            }
        });
    }
}

/// What the polite live region says of the Adjust photo mode's gestures: once a gesture's
/// release is reported, each of its tool's sliders it changed, with its value, "Rotation
/// +3.40°", as a pick is said ([`pickers::changed_words`]).
#[derive(Debug, Default)]
pub struct Said {
    /// The photo mode and its tool's values as the gesture began, until its release is
    /// reported, the next gesture begins or the photo mode ends.
    before: Option<(PhotoModeRef, Vec<(&'static str, ControlValue)>)>,
    /// The release's command, once sent.
    done: Option<u64>,
    text: String,
}

impl Said {
    /// Whether an Adjust photo mode is on, `on`: none forgets the gesture waiting and what
    /// was said, as one the photo mode ended under never sends its release.
    pub fn follow(&mut self, on: bool) {
        if !on {
            *self = Self::default();
        }
    }

    /// The command numbered `number`, `step` of a gesture of `mode`, sent, with `values`
    /// shown: the first of a gesture keeps the values it begins from, so each compares
    /// against its own start, though the one before was dropped with no release.
    pub fn sent(&mut self, number: u64, step: &Step, mode: PhotoModeRef, values: &Values) {
        if step.first || self.before.is_none() {
            self.before = Some((mode, pickers::tool_values(mode, values)));
            self.done = None;
        }
        if step.done {
            self.done = Some(number);
        }
    }

    /// Says what the gesture let go changed, once `values` include its release, of its
    /// tool among `tools`: its title and its summary where the tool sums up its values on
    /// `image`, the photo's, "Crop 4179 × 2786", as its History line does; else its
    /// sliders changed.
    pub fn update(
        &mut self,
        values: &Values,
        tools: &[&dyn ProcessingTool],
        image: &ImageContext,
        words: &Translator,
    ) {
        if self.done.is_none_or(|done| values.through < done) {
            return;
        }
        self.done = None;
        let Some((mode, before)) = self.before.take() else {
            return;
        };
        let PhotoModeRef::Tool { tool, .. } = mode else {
            return;
        };
        let Some(found) = tools.iter().find(|t| t.definition().tool.id == tool) else {
            return;
        };
        let definition = found.definition();
        let state = values.tools.iter().find(|state| state.tool == tool);
        let summary = state.and_then(|state| {
            let image = image.with_stage(state.stage);
            found.summary(&crate::mirror::pending::values(state), &image)
        });
        if let Some((id, numbers)) = summary {
            let mut args = Args::new();
            for (name, value) in numbers {
                args.set(name, f64::from(value));
            }
            let title = words.text(&apertrust_tools::messages::title(tool));
            self.text = format!("{title} {}", words.text_with(id, Some(&args)));
            return;
        }
        let sliders = definition.rows().filter_map(|row| match row {
            Row::Slider(slider) => Some(slider.control),
            _ => None,
        });
        let now = pickers::tool_values(mode, values);
        self.text = pickers::changed_words(words, definition, sliders, &before, &now).join(", ");
    }

    /// What it says now.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The polite live region at `at`, saying `text`: a status that takes no room.
pub fn live_region(ui: &mut egui::Ui, at: Pos2, text: &str) {
    apertrust_ui::components::announce(ui, id().with("said"), at, text);
}
