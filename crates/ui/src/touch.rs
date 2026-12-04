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

//! A finger's presses in Touch mode (decision 94; `docs/gui.md`, Touch mode's gestures and
//! Touch mode's tooltips). A long press is the secondary press, by one ordered rule
//! ([`LongPress::of`]): the place's context menu where it has one, otherwise the control's
//! own secondary gesture, otherwise its tooltip. A tap on a disabled control shows its
//! tooltip and does nothing else. A tooltip so asked for is held, shown above the finger
//! until the next touch ([`crate::Tip`]).
//!
//! A place or a control reads its secondary press with [`secondary_clicked`], which takes
//! a long press for its menu or its own gesture; a control's tooltip offers itself
//! (`offer`), and a control the design system draws disabled in an enabled ui says so
//! (`disabled`); at each pass's end a long press nothing took, or a tap on a disabled
//! control, holds the tooltip of the control under the finger. Standard keeps egui's own:
//! a long touch is a right-click (`Response::secondary_clicked`), and tooltips follow the
//! pointer.

use egui::{Context, Event, Id, PointerButton, Pos2, Response};

use crate::Mode;

/// What a long press does where it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LongPress {
    /// Opens the place's context menu, the one a right-click there opens.
    Menu,
    /// The control's own secondary gesture, a right-click's: a picker button's start as
    /// an area.
    Own,
    /// Shows the control's tooltip, held above the finger until the next touch.
    Tip,
}

impl LongPress {
    /// Decision 94's ordered rule, where the place has a context menu (`menu`) and the
    /// control a secondary gesture of its own (`own`): the menu first, then the gesture,
    /// then the tooltip.
    pub fn of(menu: bool, own: bool) -> LongPress {
        if menu {
            LongPress::Menu
        } else if own {
            LongPress::Own
        } else {
            LongPress::Tip
        }
    }
}

/// What a secondary press opens where it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secondary {
    /// The place's context menu.
    Menu,
    /// The control's own secondary gesture.
    Own,
}

/// Whether `response` was pressed this frame for its secondary press, which opens `what`:
/// right-clicked, or long-pressed with a finger, as egui's `Response::secondary_clicked`
/// says in either mode. In Touch mode the long press is then `what`'s, and holds no
/// tooltip.
pub fn secondary_clicked(response: &Response, what: Secondary) -> bool {
    if response.long_touched() {
        take(&response.ctx, what);
    }
    response.secondary_clicked()
}

/// Where a finger's long press landed this frame in Touch mode, for a place that reads the
/// pointer rather than a control's response, the Toolbar's menu, which [`take`]s it as it
/// opens.
pub fn long_press(ctx: &Context) -> Option<Pos2> {
    (crate::mode(ctx) == Mode::Touch)
        .then(|| presses(ctx, |p| p.pass.long))
        .flatten()
}

/// Takes this frame's long press for `what`, a place's menu or a control's own gesture,
/// so it holds no tooltip.
pub fn take(ctx: &Context, what: Secondary) {
    if crate::mode(ctx) == Mode::Touch {
        presses_mut(ctx, |p| match what {
            Secondary::Menu => p.pass.menu = true,
            Secondary::Own => p.pass.own = true,
        });
    }
}

/// A tooltip's kind, by which a control's tooltip for its disabled state outranks its
/// other one while it is disabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Rank {
    /// The control's tooltip.
    Tip,
    /// Its tooltip while disabled, its reason.
    Disabled,
}

/// Offers `response`'s tooltip of kind `rank` in Touch mode: the one held for this frame's
/// long press, or for its tap where the control is disabled, where the finger is on it.
/// Returns where the tooltip shows, the point the finger pressed, while it is the one held.
pub(crate) fn offer(response: &Response, rank: Rank) -> Option<Pos2> {
    let ctx = &response.ctx;
    if crate::mode(ctx) != Mode::Touch {
        return None;
    }
    presses_mut(ctx, |p| {
        if response.contains_pointer() {
            if p.pass.long.is_some() {
                let touched = response.long_touched();
                let better = match p.pass.offered {
                    None => true,
                    Some(o) if o.id == response.id => rank > o.rank,
                    // egui's long touch names the control pressed; else the first offered,
                    // the innermost, as egui's tooltips are.
                    Some(o) => touched && !o.touched,
                };
                if better {
                    p.pass.offered = Some(Offered {
                        id: response.id,
                        rank,
                        touched,
                    });
                }
            }
            if p.pass.tap.is_some() {
                p.pass.tapped.push(Tapped {
                    id: response.id,
                    rank,
                    off: !response.enabled(),
                });
            }
        }
        p.held
            .filter(|held| held.id == response.id && held.rank == rank)
            .map(|held| held.at)
    })
}

/// Says that `response`'s control is drawn `disabled` in an enabled ui, as the design
/// system draws a control that takes no press, sensing hover alone (egui's disabled ones
/// need no word): in Touch mode a tap on it shows its tooltip, as on egui's.
pub(crate) fn disabled(response: &Response, disabled: bool) {
    let ctx = &response.ctx;
    if disabled && crate::mode(ctx) == Mode::Touch {
        presses_mut(ctx, |p| {
            if p.pass.tap.is_some() {
                p.pass.disabled.push(response.id);
            }
        });
    }
}

/// The plugin that follows a finger's presses, made by [`crate::install`].
#[derive(Debug, Default)]
pub(crate) struct Presses;

impl egui::plugin::Plugin for Presses {
    fn debug_name(&self) -> &'static str {
        "apertrust touch presses"
    }

    fn on_begin_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        if crate::mode(ctx) != Mode::Touch {
            presses_mut(ctx, |p| *p = State::default());
            return;
        }
        let (dist, duration) = ctx.options(|o| {
            let input = &o.input_options;
            (input.max_click_dist, input.max_click_duration)
        });
        let (events, time, touching) = ctx.input(|i| (i.events.clone(), i.time, i.any_touches()));
        presses_mut(ctx, |p| {
            p.pass = Pass::default();
            p.follow(&events, time, dist, duration, touching);
        });
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        let held = presses_mut(ctx, State::hold);
        if held {
            ctx.request_repaint();
        }
    }
}

/// A finger's presses, kept in the context.
#[derive(Clone, Debug, Default)]
struct State {
    /// The press down now.
    press: Option<Press>,
    /// This pass's.
    pass: Pass,
    /// The tooltip held until the next touch.
    held: Option<Held>,
}

impl State {
    /// Follows this pass's `events` at `time`: a press farther than `dist` from where it
    /// went down is no tap, one up within `duration` is, and one held still past it, by a
    /// finger (`touching`), is a long press, once, as egui's long touch.
    fn follow(&mut self, events: &[Event], time: f64, dist: f32, duration: f64, touching: bool) {
        for event in events {
            match *event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    // The next touch: the tooltip held goes.
                    self.held = None;
                    self.press = Some(Press {
                        origin: pos,
                        start: time,
                        far: false,
                        long: false,
                    });
                }
                Event::PointerMoved(pos) => {
                    if let Some(press) = &mut self.press
                        && !press.far
                        && press.origin.distance(pos) > dist
                    {
                        // A drag: the tooltip its long press held goes.
                        press.far = true;
                        self.held = None;
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    if let Some(press) = self.press.take()
                        && !press.far
                        && !press.long
                        && time - press.start <= duration
                    {
                        self.pass.tap = Some(pos);
                    }
                }
                _ => {}
            }
        }
        if let Some(press) = &mut self.press
            && touching
            && !press.far
            && !press.long
            && time - press.start > duration
        {
            press.long = true;
            self.pass.long = Some(press.origin);
        }
    }

    /// Holds the tooltip offered this pass where the rule gives a long press nothing took
    /// its control's tooltip, or a disabled control was tapped. Whether it held one.
    fn hold(&mut self) -> bool {
        let pass = &self.pass;
        let held = match (pass.long, pass.tap) {
            (Some(at), _) if LongPress::of(pass.menu, pass.own) == LongPress::Tip => {
                pass.offered.map(|o| Held {
                    id: o.id,
                    rank: o.rank,
                    at,
                })
            }
            (None, Some(at)) => pass.tapped_off().map(|(id, rank)| Held { id, rank, at }),
            _ => None,
        };
        self.held = held.or(self.held);
        held.is_some()
    }
}

/// A press down.
#[derive(Clone, Copy, Debug)]
struct Press {
    origin: Pos2,
    start: f64,
    /// Whether it has moved farther than a tap may.
    far: bool,
    /// Whether it was a long press.
    long: bool,
}

/// What a pass saw of the presses.
#[derive(Clone, Debug, Default)]
struct Pass {
    /// Where a long press landed.
    long: Option<Pos2>,
    /// Where a tap was let go.
    tap: Option<Pos2>,
    /// Whether a place took the long press for its menu.
    menu: bool,
    /// Whether a control took it for its own gesture.
    own: bool,
    /// The tooltip offered under the finger for a long press.
    offered: Option<Offered>,
    /// The tooltips offered under the finger for a tap, in the order offered.
    tapped: Vec<Tapped>,
    /// The controls drawn disabled in an enabled ui this pass, while a tap was let go.
    disabled: Vec<Id>,
}

impl Pass {
    /// The tooltip a tap holds: the first offered of a disabled control, its tooltip for
    /// its disabled state where it gave one.
    fn tapped_off(&self) -> Option<(Id, Rank)> {
        let off = |t: &&Tapped| t.off || self.disabled.contains(&t.id);
        let first = self.tapped.iter().find(off)?;
        let rank = (self.tapped.iter())
            .filter(|t| t.id == first.id)
            .map(|t| t.rank)
            .max()?;
        Some((first.id, rank))
    }
}

#[derive(Clone, Copy, Debug)]
struct Offered {
    id: Id,
    rank: Rank,
    /// Whether egui gave its control the long touch.
    touched: bool,
}

/// A tooltip offered under a tap.
#[derive(Clone, Copy, Debug)]
struct Tapped {
    id: Id,
    rank: Rank,
    /// Whether its control is disabled as egui's are.
    off: bool,
}

/// The tooltip held: its control's, of `rank`, shown above `at`.
#[derive(Clone, Copy, Debug)]
struct Held {
    id: Id,
    rank: Rank,
    at: Pos2,
}

fn presses<R>(ctx: &Context, read: impl FnOnce(&State) -> R) -> R {
    ctx.data(|d| read(&d.get_temp::<State>(state_id()).unwrap_or_default()))
}

fn presses_mut<R>(ctx: &Context, write: impl FnOnce(&mut State) -> R) -> R {
    ctx.data_mut(|d| write(d.get_temp_mut_or_default::<State>(state_id())))
}

fn state_id() -> Id {
    Id::unique("apertrust-ui touch presses")
}

#[cfg(test)]
mod tests;
