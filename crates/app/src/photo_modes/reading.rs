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

//! An Adjust photo mode that reads, on the photo (decision 139; `docs/cursors.md`, Photo
//! modes), the Tone equalizer's Adjust on the photo first: what the pointer, the scroll and
//! the keys over the photo send to it, and how its marks are drawn. The app runs no code
//! of the tool's; the session keeps the places and reads them, the tool writes.
//!
//! - **The pointer** over the photo is sent as `PhotoModeCommand::Pointer`, once a frame at
//!   most and only as it moves, and `None` as it leaves the photo or the Viewer.
//! - **A press** fixes a place, as a picker that takes both kinds does: a click a point
//!   ([`PhotoModeCommand::Point`]), a drag past the click's 6 points an area, from the press
//!   to the pointer, at each move and once more, done, at the release
//!   ([`PhotoModeCommand::Area`]). A drag that starts inside the area already fixed moves
//!   it, at its size and inside the photo. The focus goes to the fixed place's mark.
//! - **The scroll** over the photo, plain and with Shift, is the mode's, in notches as the
//!   Tools panel's rows count them ([`take_scroll`]); Ctrl+scroll (Cmd on the Mac) and
//!   the pinch still zoom, and A held pans.
//! - **↑ ↓** on the fixed place's mark, while it has the focus, are the same scroll with
//!   no place ([`keys`]), as are a screen reader's increase and decrease.
//! - **Its marks** are drawn with the overlay by their style ([`paint`]), the system
//!   pointer hidden where the cursor is drawn ([`cursor_drawn`]).

use apertrust_engine::session::photo_modes::{Mark, MarkLabel, PhotoGesture, Shape, Style};
use apertrust_engine::session::{ModeReading, PhotoModeCommand, PickKeys, Region, StepSize};
use apertrust_ui::components::{in_notches, key_scale};
use apertrust_ui::overlay::{Overlay, Tones, Weight};
use apertrust_ui::{Translator, popup};
use eframe::egui::{self, Event, Key, Modifiers, Pos2, Rect, Response, TouchPhase, Vec2};
use egui::accesskit::Action;

use super::adjust::{self, label_lines};
use crate::pickers;

/// The id of the node that is the fixed place's mark, which takes the focus and the arrows.
pub fn fixed_id() -> egui::Id {
    adjust::id().with("fixed")
}

/// Where a press under way is kept between frames.
fn press_key() -> egui::Id {
    adjust::id().with("reading press")
}

/// Where what was last sent of the pointer is kept between frames.
fn pointer_key() -> egui::Id {
    adjust::id().with("reading pointer")
}

/// Where what is left of a notch is kept between frames.
fn left_key() -> egui::Id {
    adjust::id().with("reading left")
}

/// Where the wish to focus the fixed place's mark as it next shows is kept.
fn focus_key() -> egui::Id {
    adjust::id().with("reading focus")
}

/// Forgets what the mode kept of the photo it was on, as the mode ends or the open photo
/// changes: the press, so its drag never reaches the next photo, and the pointer last sent,
/// which the session forgets with it.
pub fn let_go(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<Press>(press_key());
        d.remove::<Option<[f32; 2]>>(pointer_key());
        d.remove::<f32>(left_key());
        d.remove::<bool>(focus_key());
    });
}

/// Gives the focus to the fixed place's mark, whose node `response` is, where a click or a
/// drag has just fixed the place: the arrows are then its own.
pub fn focus_fixed(ctx: &egui::Context, response: &Response) {
    if ctx.data_mut(|d| d.remove_temp::<bool>(focus_key())) == Some(true) {
        response.request_focus();
    }
}

/// A reading Adjust photo mode on, as its presses and marks read it.
pub struct Reading<'a> {
    /// The part of the photo shown, which takes the pointer.
    pub area: Rect,
    /// The whole photo's rectangle on the screen at the zoom, which a place is mapped over.
    pub photo: Rect,
    /// The whole photo's size in pixels of the frame's scale: an area is at least a pixel.
    pub pixels: [u32; 2],
    /// What the session's latest fact read at its places; none until it tells one.
    pub reading: Option<&'a ModeReading>,
    /// Its tool's marks, the fixed range's among them, which a press inside moves.
    pub marks: &'a [Mark],
    /// A held: the pan takes the pointer, and a drag under way ends where it was.
    pub panning: bool,
}

/// What the presses and the keys did this frame, in order.
#[derive(Debug, Default, PartialEq)]
pub struct Done {
    /// The pointer's and the places' commands.
    pub commands: Vec<PhotoModeCommand>,
    /// The scrolls the keys and screen readers made, each a gesture.
    pub scrolls: Vec<PhotoGesture>,
}

/// A press on the photo, between its press and its release.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    /// Where it went down, on the screen.
    origin: Pos2,
    /// Where it went down on the photo, mapped once.
    from: [f32; 2],
    /// The fixed area it went down inside, which its drag moves: left, top, right, bottom.
    moving: Option<[f32; 4]>,
    /// Where its drag was sent to last, once past the click's 6 points, as the area's two
    /// corners.
    last: Option<([f32; 2], [f32; 2])>,
}

/// `at`, in the photo's coordinates, held inside the photo.
fn held(at: [f32; 2]) -> [f32; 2] {
    at.map(|share| share.clamp(0.0, 1.0))
}

/// The area the fixed place is, if it is one.
fn fixed_area(reading: Option<&ModeReading>) -> Option<[f32; 4]> {
    match reading?.fixed?.region {
        Region::Area(area) => Some(area),
        Region::Point(_) => None,
    }
}

/// What the pointer and the presses over the photo sent this frame, `response` the area
/// [`adjust::press_area`] registered, and what its marks' node did: the arrows.
pub fn on_photo(ui: &egui::Ui, response: &Response, on: &Reading<'_>) -> Done {
    let ctx = ui.ctx();
    let mut done = Done::default();
    let (pos, origin, pressed, down, released, multi) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.press_origin(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.multi_touch().is_some(),
        )
    });

    // The pointer over the photo, when it moves.
    let over = pos.filter(|pos| response.hovered() && on.area.contains(*pos));
    let at = over.map(|pos| held(crate::viewer::photo_point(on.photo, pos)));
    let sent: Option<[f32; 2]> = ctx.data(|d| d.get_temp(pointer_key())).flatten();
    if at != sent {
        done.commands.push(PhotoModeCommand::Pointer { at });
        ctx.data_mut(|d| d.insert_temp(pointer_key(), at));
    }

    // A press fixes a place. A pinch or A held ends a drag where it was.
    let pinching = on.panning || multi;
    let mut press: Option<Press> = ctx.data(|d| d.get_temp(press_key()));
    // One whose release this never saw, as the mode turned off under it, is over.
    press = press.filter(|_| down || released || pinching);
    if press.is_none()
        && pressed
        && !pinching
        && response.hovered()
        && let Some(origin) = origin.or(pos).filter(|origin| on.area.contains(*origin))
    {
        let from = held(crate::viewer::photo_point(on.photo, origin));
        press = Some(Press {
            origin,
            from,
            moving: fixed_area(on.reading).filter(|_| moves(on, Some(origin))),
            last: None,
        });
    }
    if let Some(mut p) = press {
        let pixel = [0, 1].map(|axis| 1.0 / on.pixels[axis].max(1) as f32);
        let past =
            pos.filter(|pos| !pinching && (p.last.is_some() || pickers::dragging(p.origin, *pos)));
        let now = past
            .map(|pos| place(&p, held(crate::viewer::photo_point(on.photo, pos)), pixel))
            .or(p.last);
        let ended = released || pinching;
        let keys = PickKeys::default();
        if ended {
            // A click is a point, though not one a pinch cut short.
            let command = match now {
                Some((from, to)) => Some(PhotoModeCommand::Area {
                    from,
                    to,
                    done: true,
                    keys,
                }),
                None if released && !pinching => Some(PhotoModeCommand::Point {
                    at: p.from,
                    done: true,
                    keys,
                }),
                None => None,
            };
            if let Some(command) = command {
                done.commands.push(command);
                ctx.data_mut(|d| d.insert_temp(focus_key(), true));
            }
        } else if let (Some((from, to)), true) = (now, now != p.last) {
            done.commands.push(PhotoModeCommand::Area {
                from,
                to,
                done: false,
                keys,
            });
            p.last = now;
        }
        press = (!ended).then_some(p);
    }
    ctx.data_mut(|d| match press {
        Some(p) => {
            d.insert_temp(press_key(), p);
        }
        None => d.remove::<Press>(press_key()),
    });

    done.scrolls = keys(ui);
    done
}

/// The area a drag of `press` has made with the pointer at `to`, in the photo's coordinates:
/// the area it went down inside moved with the pointer, at its size and held inside the
/// photo; else one from the press to the pointer, at least a frame pixel `pixel` each way.
fn place(press: &Press, to: [f32; 2], pixel: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let Some([left, top, right, bottom]) = press.moving else {
        let to = pickers::at_least_a_pixel(press.from, to, pixel);
        return (press.from, to);
    };
    // `max` then `min`, never `clamp`: an area kept from before a tighter crop may be
    // wider than the photo, its bounds then crossed.
    let dx = (to[0] - press.from[0]).max(-left).min(1.0 - right);
    let dy = (to[1] - press.from[1]).max(-top).min(1.0 - bottom);
    ([left + dx, top + dy], [right + dx, bottom + dy])
}

/// The scroll the keys and screen readers make while the fixed place's mark has the focus:
/// ↑ raising the tones there and ↓ lowering them, a notch each, Shift the coarse step and
/// the sliders' fine key the fine one, with no place, the fixed one; a screen reader's
/// increase and decrease the same, plain. Other arrows are left to the app.
fn keys(ui: &egui::Ui) -> Vec<PhotoGesture> {
    let ctx = ui.ctx();
    if !ctx.memory(|m| m.has_focus(fixed_id())) {
        return Vec::new();
    }
    let os = ctx.os();
    let mut scrolls = Vec::new();
    let mut scroll = |steps: i32, size: StepSize| {
        scrolls.push(PhotoGesture::Scroll {
            at: None,
            steps,
            size,
        });
    };
    ui.input(|i| {
        for event in &i.events {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            let steps = match key {
                Key::ArrowUp => 1,
                Key::ArrowDown => -1,
                _ => continue,
            };
            if let Some(size) = key_size(os, *modifiers) {
                scroll(steps, size);
            }
        }
        let along = |action| i.num_accesskit_action_requests(fixed_id(), action);
        for (action, steps) in [(Action::Increment, 1), (Action::Decrement, -1)] {
            for _ in 0..along(action) {
                scroll(steps, StepSize::Normal);
            }
        }
    });
    scrolls
}

/// The step `modifiers` ask of a key, `os`: Shift's the coarse one, the finer modifier's
/// (Ctrl, Option on the Mac) the fine one, as the sliders' keys take them; none where they
/// leave the key to the app.
fn key_size(os: egui::os::OperatingSystem, modifiers: Modifiers) -> Option<StepSize> {
    match key_scale(os, modifiers)? {
        scale if scale > 1.0 => Some(StepSize::Coarse),
        scale if scale < 1.0 => Some(StepSize::Fine),
        _ => Some(StepSize::Normal),
    }
}

/// The scroll over the photo area `area` this frame, taken from the input so nothing else
/// pans or scrolls with it (`docs/cursors.md`, On the photo): each run of notches of one
/// size a `PhotoGesture::Scroll` at the pointer, `photo` the whole photo's rectangle. The
/// wheel's lines are notches, a trackpad's points are made notches as the Tools panel's
/// rows make them (darktable's `_scroll_attenuate`, 0.06 × points^0.7) and add up from one
/// scroll's events to the next until they make a whole one, Shift's sideways scroll
/// counting as much; the system's momentum after the fingers lift counts for nothing.
/// Ctrl+scroll (Cmd on the Mac) is left for the zoom, and the plain scroll's sideways half
/// is let go. Nothing while the pointer is not over the photo, which pans as ever, or a
/// popup is open.
pub fn take_scroll(ui: &egui::Ui, area: Rect, photo: Rect) -> Vec<PhotoGesture> {
    let ctx = ui.ctx();
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let Some(pointer) = pointer.filter(|_| ui.rect_contains_pointer(area) && !popup::any_open(ctx))
    else {
        ctx.data_mut(|d| d.remove::<f32>(left_key()));
        return Vec::new();
    };
    let at = held(crate::viewer::photo_point(photo, pointer));
    let mut left: f32 = ctx.data(|d| d.get_temp(left_key())).unwrap_or_default();
    let mut runs: Vec<(i32, StepSize)> = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|event| {
            let Event::MouseWheel {
                unit,
                delta,
                phase,
                source,
                modifiers,
            } = event
            else {
                return true;
            };
            if modifiers.command {
                return true;
            }
            if *source == egui::MouseWheelSource::Momentum {
                return false;
            }
            // A new gesture starts from nothing.
            if *phase == TouchPhase::Start {
                left = 0.0;
            }
            let along = if modifiers.shift {
                *delta
            } else {
                Vec2::new(0.0, delta.y)
            };
            let total = left + in_notches(*unit, along);
            let whole = total.trunc();
            left = total - whole;
            let size = if modifiers.shift {
                StepSize::Coarse
            } else {
                StepSize::Normal
            };
            match runs.last_mut() {
                Some((steps, last)) if *last == size => *steps += whole as i32,
                _ if whole != 0.0 => runs.push((whole as i32, size)),
                _ => {}
            }
            false
        });
        // Whatever the scroll was, it pans nothing here.
        i.smooth_scroll_delta = Vec2::ZERO;
    });
    ctx.data_mut(|d| d.insert_temp(left_key(), left));
    (runs.into_iter())
        .filter(|(steps, _)| *steps != 0)
        .map(|(steps, size)| PhotoGesture::Scroll {
            at: Some(at),
            steps,
            size,
        })
        .collect()
}

/// Whether a press at `pos`, on the screen, moves the fixed area, which then shows the move
/// pointer: inside the range mark the tool gives it, which grabs.
pub fn moves(on: &Reading<'_>, pos: Option<Pos2>) -> bool {
    let at = |pos: Pos2| on.area.contains(pos) && adjust::grabs(on.marks, on.photo, pos);
    !on.panning && pos.is_some_and(at)
}

/// Whether the cursor is drawn at the pointer `pos`, hiding the system's: over the photo
/// area, with a `Tone` mark among its marks to draw, outside the fixed area, which shows the
/// move pointer.
pub fn cursor_drawn(on: &Reading<'_>, pos: Option<Pos2>) -> bool {
    let tone = on.marks.iter().any(|mark| mark.style == Style::Tone);
    let over = pos.is_some_and(|pos| on.area.contains(pos));
    tone && over && !on.panning && !moves(on, pos)
}

/// Draws `marks` with the on-photo overlay by their style, `photo` the whole photo's
/// rectangle on the screen: darktable's exposure cursor at the pointer `pointer`, where it is drawn ([`cursor_drawn`]), a fixed point's pin and a
/// fixed area's range with the focus ring while its node has the focus, `focused`, each
/// with its words in `words`, the range's label kept inside `shown`.
pub fn paint(
    overlay: &Overlay<'_>,
    photo: Rect,
    marks: &[Mark],
    pointer: Option<Pos2>,
    focused: bool,
    words: &Translator,
    shown: Rect,
) {
    let at = |[x, y]: [f32; 2]| egui::pos2(x, y);
    for mark in marks {
        let tones = (mark.tones).map(|tones| Tones {
            before: tones.before,
            after: tones.after,
        });
        let label = mark
            .label
            .as_ref()
            .map_or_else(String::new, |l| words_of(l, words));
        match (&mark.shape, mark.style) {
            (Shape::Pointer, Style::Tone) => {
                if let Some(pointer) = pointer {
                    let [x, y] = crate::viewer::photo_point(photo, pointer);
                    overlay.tone(at([x, y]), tones, &label);
                }
            }
            (Shape::Point(point), Style::Pin) => {
                overlay.pin(at(*point), tones, &label);
                if focused {
                    overlay.focus_circle(at(*point), PIN, Weight::Normal);
                }
            }
            (Shape::Outline(corners), Style::Range) => {
                let area = Rect::from_points(&corners.iter().map(|&c| at(c)).collect::<Vec<_>>());
                overlay.range(area, &label, shown);
                if focused {
                    overlay.focus_rect(area, Weight::Secondary);
                }
            }
            _ => {}
        }
    }
}

/// The radius of a pin's discs' ring, in points: the overlay's outer disc, 16.
const PIN: f32 = 16.0;

/// A mark's words in `words`, its lines on one.
fn words_of(label: &MarkLabel, words: &Translator) -> String {
    label_lines(label, words, false).join(" ")
}
