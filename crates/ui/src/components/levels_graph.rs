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

//! The levels graph: darktable's rgb levels widget (`src/iop/rgblevels.c`) in Apertrust's
//! theme, a plot about 96 points tall with a vertical line for each of the black, grey and
//! white levels and a handle under it for each, drawn in its tone.
//!
//! It knows nothing of how the levels keep to one another. It is given the three levels,
//! 0 to 1, and reports where a handle was moved to ([`LevelsAction::Move`]), with where grey
//! sat between black and white when the move began, which darktable's rule for moving black
//! or white takes (`_rgblevels_move_handle`, `drag_start_percentage`): the caller works out
//! the levels that come of it and shows them.
//!
//! - **Pointer:** pressing on the graph chooses the handle nearest the press, as darktable's
//!   graph does, and dragging moves it to the pointer, keeping where a press on the handle
//!   itself took hold of it. A double-click puts the levels back ([`LevelsAction::Reset`]).
//! - **Keys:** each handle is a stop of its own in the focus order, Tab choosing one. The
//!   arrow keys move it by a step of the graph's width (Shift ten steps, Ctrl a tenth,
//!   Option on the Mac), each press with the modifiers it came with; other keys with Ctrl
//!   and the arrows with another of the app's modifiers are left to the app.
//! - **The chosen handle,** the one dragged or with the focus, is drawn larger and edged in
//!   the accent, its line brighter, and its value stands at the graph's top right.
//! - **A histogram** behind the grid and the lines, faint, where the caller gives one
//!   ([`LevelsGraph::histogram`]): the input of the tab's channel, in its colour, or
//!   luminance in grey, as bars on the scale and against the peak the caller gives, as the
//!   curve's are.
//!
//! A drag reports every change and once more, marked done, on release, so history merges
//! it into one step; a key press is done.

use egui::accesskit::{Action, ActionData};
use egui::os::OperatingSystem;
use egui::{
    Align2, Color32, EventFilter, FontId, Id, Key, Rect, Role, Sense, Shape, Stroke, StrokeKind,
    Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use super::HistogramInk;
use super::histogram::{Scale, bars};
use super::steps::take_presses;
use super::wheel::key_scale;
use super::{focus_ring, keep_keys, percent, under_pointer};
use crate::i18n::Args;
use crate::touch;
use crate::{theme, translator};

/// How tall the plot is, darktable's graph about as tall as it is wide in a narrow panel:
/// 96 points.
const PLOT_HEIGHT: f32 = 96.0;
/// One key press, unless the caller sets it: a fiftieth of the graph's width, darktable's
/// shortcut step.
const STEP: f32 = 0.02;
/// How far from a handle a press still takes it as held where it is, and the least width
/// of a handle's reach.
const HIT: f32 = 8.0;
/// The ground between the plot and the handles' tips, and how much larger the chosen
/// handle is drawn.
const HANDLE_GAP: f32 = 1.0;
const CHOSEN_SCALE: f32 = 1.25;
/// The width of a handle's outline, as the slider marker's.
const OUTLINE: f32 = 1.5;
/// The tones of the three handles, black, grey and white: colours that are data, not
/// tokens, as darktable draws them.
const TONES: [Color32; 3] = [Color32::BLACK, Color32::from_gray(128), Color32::WHITE];
/// The levels as darktable's `init` sets them, which a value that is not a number is read
/// as.
const DEFAULTS: [f32; 3] = [0.0, 0.5, 1.0];

/// What the user did to the graph this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LevelsAction {
    /// Handle `handle`, 0 black, 1 grey and 2 white, is asked to move to `to`, from 0 to 1;
    /// `share` is where grey sat between black and white as the move began, 0 at black and 1
    /// at white (a half where they coincide). `done` on the last change of a drag and on a
    /// key.
    Move {
        handle: usize,
        to: f32,
        share: f32,
        done: bool,
    },
    /// The levels back to their defaults, which the caller knows.
    Reset,
}

pub struct LevelsGraph<'a> {
    name: &'a str,
    levels: [f32; 3],
    labels: [&'a str; 3],
    names: [&'a str; 3],
    step: f32,
    enabled: bool,
    histogram: Option<(&'a [f32], HistogramInk, Scale, f32)>,
}

impl<'a> LevelsGraph<'a> {
    /// `name` is the graph's full, translated name, unique in its tool ("Levels, Luma"):
    /// what screen readers say, and its id. `levels` are black, grey and white, 0 to 1;
    /// `labels` are their short names, which the value at the top right starts with
    /// ("Grey 30.0%"), and `names` their full ones, unique in the tool ("Luma grey"), which
    /// screen readers say.
    pub fn new(name: &'a str, levels: [f32; 3], labels: [&'a str; 3], names: [&'a str; 3]) -> Self {
        LevelsGraph {
            name,
            levels,
            labels,
            names,
            step: STEP,
            enabled: true,
            histogram: None,
        }
    }

    /// A faint histogram behind the grid and the lines: `bins` at darktable's bins of the
    /// levels' axis, bin `k` of `n` from `k / n` to `(k + 1) / n`, so the last, what reaches
    /// 1, ends at the right edge, in `ink`, the tab's channel's colour or the grey of
    /// luminance, as bars on `scale` with a bin of `peak` reaching the top, as Curves draws
    /// its own ([`super::Curve::histograms`]). None drawn for a `peak` of 0.
    pub fn histogram(
        mut self,
        bins: &'a [f32],
        ink: HistogramInk,
        scale: Scale,
        peak: f32,
    ) -> Self {
        self.histogram = Some((bins, ink, scale, peak));
        self
    }

    /// How far one press of an arrow key moves a handle, as a share of the graph's width:
    /// a fiftieth unless set.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// A disabled graph is dimmed and ignores input.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one widget's drawing and its input, in the order egui needs them"
    )]
    pub fn show(self, ui: &mut Ui) -> Option<LevelsAction> {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let id = ui.make_persistent_id(("levels_graph", self.name));
        // A value that is not a number would draw nowhere: read it as its default.
        let levels: [f32; 3] = std::array::from_fn(|i| {
            if self.levels[i].is_finite() {
                self.levels[i]
            } else {
                DEFAULTS[i]
            }
        });
        let size = vec2(
            t.sizes.marker_triangle_width,
            t.sizes.marker_triangle_height,
        );
        let strip_height = HANDLE_GAP + size.y * CHOSEN_SCALE + 2.0 * OUTLINE;
        let (outer, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), PLOT_HEIGHT + strip_height),
            Sense::hover(),
        );
        let ground = Rect::from_min_size(outer.min, vec2(outer.width(), PLOT_HEIGHT));
        // The border runs inside `ground`, a hairline wide; the plot is its line's middle, so
        // a level at either end sits on it.
        let plot = ground.shrink(t.shape.hairline / 2.0);
        let x_at = |level: f32| plot.left() + level.clamp(0.0, 1.0) * plot.width();
        let fade = |c: Color32| {
            if self.enabled {
                c
            } else {
                c.gamma_multiply(0.6)
            }
        };
        let mut state: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let mut action = None;

        let sense = if self.enabled {
            Sense::CLICK | Sense::DRAG
        } else {
            Sense::hover()
        };
        let response = ui.interact(outer, id, sense);
        let handle_id = |i: usize| id.with(("handle", i));
        let nearest = |x: f32| {
            (0..3)
                .min_by(|&a, &b| {
                    (x_at(levels[a]) - x)
                        .abs()
                        .total_cmp(&(x_at(levels[b]) - x).abs())
                })
                .unwrap_or(0)
        };
        let down = response.is_pointer_button_down_on();
        let pressed = down && ui.input(|i| i.pointer.primary_pressed());

        // Pressing chooses the handle nearest the press, and holds it where the press is on
        // it. The focus follows, so the keys act on it and it is drawn chosen.
        let mut take_focus = None;
        if self.enabled
            && pressed
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            let handle = nearest(origin.x);
            let offset = x_at(levels[handle]) - origin.x;
            state.drag = Some(Drag {
                handle,
                grab: if offset.abs() <= HIT { offset } else { 0.0 },
                share: share(levels),
                moved: false,
            });
            take_focus = Some(handle);
        }

        // Dragging, and what the release does.
        if let Some(mut drag) = state.drag.filter(|_| self.enabled) {
            take_focus = Some(drag.handle);
            let to = response
                .interact_pointer_pos()
                .map(|p| ((p.x + drag.grab - plot.left()) / plot.width()).clamp(0.0, 1.0));
            if response.double_clicked() {
                action = Some(LevelsAction::Reset);
                state.drag = None;
            } else {
                if (response.dragged() || response.drag_stopped())
                    && let Some(to) = to
                {
                    let done = response.drag_stopped();
                    if to != levels[drag.handle] || (done && drag.moved) {
                        drag.moved = true;
                        action = Some(LevelsAction::Move {
                            handle: drag.handle,
                            to,
                            share: drag.share,
                            done,
                        });
                    }
                }
                state.drag = (down && !response.drag_stopped()).then_some(drag);
            }
        } else {
            state.drag = None;
        }

        // The handles, each a slider of its own for the keys and for screen readers, under
        // the group the graph is.
        let strip = Rect::from_min_max(pos2(outer.left(), ground.bottom()), outer.max);
        let reach = HIT.max(size.x / 2.0);
        response.widget_info(|| WidgetInfo::labeled(Role::Group, self.enabled, self.name));
        let keys = tr.text(if ui.ctx().os() == OperatingSystem::Mac {
            "levels-graph-keys-mac"
        } else {
            "levels-graph-keys"
        });
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_description(keys));
        let handles_ui = ui.new_child(UiBuilder::new().max_rect(outer).accessibility_parent(id));
        let mut focused = None;
        for (i, &level) in levels.iter().enumerate() {
            let rect =
                Rect::from_x_y_ranges(x_at(level) - reach..=x_at(level) + reach, strip.y_range());
            let sense = if self.enabled {
                Sense::FOCUSABLE
            } else {
                Sense::hover()
            };
            let handle = handles_ui.interact(rect, handle_id(i), sense);
            touch::disabled(&handle, !self.enabled);
            // In percent, to a hundredth, as a screen reader should say it.
            let heard = |v: f32| (f64::from(v) * 10_000.0).round() / 100.0;
            let name = self.names[i];
            handle.widget_info(|| WidgetInfo::slider(self.enabled, heard(level), name));
            ui.ctx().accesskit_node_builder(handle.id, |node| {
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(100.0);
                node.set_numeric_value_step(heard(self.step));
                node.add_action(Action::SetValue);
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
            });
            if !self.enabled {
                continue;
            }
            if handle.has_focus() {
                focused = Some((i, rect));
                if let Some(to) = self.keyed(ui, handle.id, level) {
                    action = Some(LevelsAction::Move {
                        handle: i,
                        to,
                        share: share(levels),
                        done: true,
                    });
                }
            }
            // A screen reader's steps, and a value in percent.
            let (more, less, typed) = ui.input(|input| {
                (
                    input.num_accesskit_action_requests(handle.id, Action::Increment),
                    input.num_accesskit_action_requests(handle.id, Action::Decrement),
                    input
                        .accesskit_action_requests(handle.id, Action::SetValue)
                        .filter_map(|request| match request.data {
                            Some(ActionData::NumericValue(v)) => Some(v),
                            _ => None,
                        })
                        .last(),
                )
            });
            let spoken = match typed {
                Some(percent) => Some(percent as f32 / 100.0),
                None if more != less => Some(level + (more as f32 - less as f32) * self.step),
                None => None,
            };
            if let Some(to) = spoken {
                action = Some(LevelsAction::Move {
                    handle: i,
                    to: to.clamp(0.0, 1.0),
                    share: share(levels),
                    done: true,
                });
            }
        }

        // After the handles are made: a press on the graph, and its release, are a click
        // elsewhere to each of them, which would take the focus back.
        if let Some(handle) = take_focus {
            ui.memory_mut(|m| m.request_focus(handle_id(handle)));
        }

        // The handle dragged, else the one with the focus, is the chosen one; the nearest
        // to the pointer, while it is over the graph, is lit, as darktable's.
        let dragged = state.drag.map(|d| d.handle);
        let chosen = dragged.or(focused.map(|(i, _)| i));
        let hovered = under_pointer(ui, outer, Some(id))
            .then(|| ui.input(|i| i.pointer.hover_pos()))
            .flatten()
            .filter(|_| self.enabled)
            .map(|p| nearest(p.x));

        if ui.is_rect_visible(outer) {
            let painter = ui.painter();
            painter.rect(
                ground,
                0.0,
                t.colors.sunken,
                Stroke::new(t.shape.hairline, t.colors.divider),
                StrokeKind::Inside,
            );
            let grid = Stroke::new(t.shape.hairline, t.colors.divider);
            let inside = painter.with_clip_rect(ground.intersect(painter.clip_rect()));
            if let Some((bins, ink, scale, peak)) = self.histogram
                && peak > 0.0
                && !bins.is_empty()
            {
                let width = 1.0 / bins.len() as f32;
                let colour = ink.colour(&t, fade);
                inside.add(bars(plot, x_at, bins, width, (scale, peak), colour));
            }
            for k in 1..4 {
                inside.vline(x_at(k as f32 / 4.0), plot.y_range(), grid);
            }
            for (i, &level) in levels.iter().enumerate() {
                let colour = if chosen == Some(i) || hovered == Some(i) {
                    t.colors.text
                } else {
                    t.colors.text_secondary
                };
                inside.vline(
                    x_at(level),
                    plot.y_range(),
                    Stroke::new(t.sizes.curve_line, fade(colour)),
                );
            }
            // darktable's arrows under the plot, their tips at it.
            for (i, &level) in levels.iter().enumerate() {
                let is_chosen = chosen == Some(i);
                let scale = if is_chosen { CHOSEN_SCALE } else { 1.0 };
                let edge = if is_chosen {
                    t.colors.accent
                } else {
                    t.colors.text_secondary
                };
                let (half, height) = (size.x * scale / 2.0, size.y * scale);
                let tip = pos2(x_at(level), strip.top() + HANDLE_GAP);
                painter.add(Shape::convex_polygon(
                    vec![tip, tip + vec2(half, height), tip + vec2(-half, height)],
                    fade(TONES[i]),
                    Stroke::new(OUTLINE, fade(edge)),
                ));
            }
            if let Some((_, rect)) = focused {
                focus_ring(painter, rect.shrink2(vec2(0.0, 1.0)), &t);
            }
            if let Some(i) = chosen {
                let mut args = Args::new();
                args.set("name", self.labels[i]);
                args.set("value", tr.format_number(percent(levels[i]), 1, false));
                painter.text(
                    pos2(plot.right() - t.spacing.xs, plot.top() + t.spacing.xs),
                    Align2::RIGHT_TOP,
                    tr.text_with("levels-graph-value", Some(&args)),
                    FontId::proportional(t.text.caption),
                    fade(t.colors.text),
                );
            }
        }

        if action.is_some() {
            // The caller applies what the graph reported; draw it on the next frame.
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(id, state));
        action
    }

    /// Where the arrow keys leave the focused handle `id`, at `level`, this frame: each press
    /// in order with its own modifiers, held within the graph before the next; none where no
    /// key moved it. A modifier of the app's leaves a press to it.
    fn keyed(&self, ui: &Ui, id: Id, level: f32) -> Option<f32> {
        keep_keys(
            ui.ctx(),
            id,
            EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
        let os = ui.ctx().os();
        let mut keyed: Option<f32> = None;
        let keys = [
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowLeft,
            Key::ArrowDown,
        ];
        ui.input_mut(|i| {
            take_presses(i, &keys, |key, modifiers| {
                let steps = match key {
                    Key::ArrowRight | Key::ArrowUp => 1.0,
                    _ => -1.0,
                };
                let Some(scale) = key_scale(os, modifiers) else {
                    return false;
                };
                let at = keyed.unwrap_or(level);
                keyed = Some((at + steps * scale as f32 * self.step).clamp(0.0, 1.0));
                true
            });
        });
        keyed
    }
}

/// Where grey sits between black and white, 0 at black and 1 at white: a half where they
/// coincide.
fn share([black, grey, white]: [f32; 3]) -> f32 {
    if white - black > f32::EPSILON {
        ((grey - black) / (white - black)).clamp(0.0, 1.0)
    } else {
        0.5
    }
}

/// What the graph keeps between frames, in egui's memory. Never a value the caller owns.
#[derive(Clone, Copy, Debug, Default)]
struct State {
    drag: Option<Drag>,
}

/// A handle being dragged.
#[derive(Clone, Copy, Debug)]
struct Drag {
    handle: usize,
    /// How far the handle sits from the pointer, in x, so a press on it never makes it jump.
    grab: f32,
    /// Where grey sat between black and white as the drag began.
    share: f32,
    /// Whether the drag has reported a move: a press and release with none report none.
    moved: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_s_share_is_its_place_between_black_and_white() {
        assert_eq!(share([0.0, 0.5, 1.0]), 0.5);
        assert!((share([0.2, 0.3, 0.6]) - 0.25).abs() < 1e-6);
        // Past an end, or where black and white coincide, it stays within 0 to 1.
        assert_eq!(share([0.4, 0.2, 0.8]), 0.0);
        assert_eq!(share([0.4, 0.9, 0.8]), 1.0);
        assert_eq!(share([0.5, 0.5, 0.5]), 0.5);
    }

    #[test]
    fn a_value_that_is_not_a_number_is_not_a_share() {
        assert_eq!(share([f32::NAN, 0.5, 1.0]), 0.5);
    }
}
