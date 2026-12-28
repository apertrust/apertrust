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

//! A button that is only an icon: a section's header buttons, the Toolbar's actions, a
//! slider's quad. Its name is its tooltip and what screen readers say; the keys that run
//! it, given by the app's actions registry, follow the name in the tooltip and are
//! reported to screen readers as its shortcut.
//!
//! An icon button draws no plate in any state (decision 81; `docs/gui.md`, Checkboxes,
//! text buttons and icon buttons): its icon in `text_secondary` at rest, `text_strong`
//! under the pointer, `accent_text` while held down, and its filled form while on: in
//! `accent_text` for a toggle that is on, under the pointer too, and in `text_strong` for a
//! button whose menu is open and for the Toolbar's toggles (`IconButton::neutral`); the
//! focus ring after a key; high contrast's 1-point `button_edge` round it under the
//! pointer. A word on a bar,
//! [`ToolButton`], keeps the quiet plate: none at rest, `button` under the pointer,
//! `button_pressed` while pressed.
//!
//! A button may carry a dot, `accent` and 6 points across at its icon's top end, saying
//! something wants a look behind it: the Tools panel's ⋮ while a hidden tool changes the
//! photo (decision 96), and the Toolbar's Import… while a card with new photos is in
//! (decision 85).

use egui::{
    Color32, Painter, Popup, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};

use super::plate::{ButtonState, Plate, Touch, paint_focus, paint_plate, undimmed_painter};
use super::{icon_colour, report_shortcut};
use crate::Tip as _;
use crate::{Icon, Theme, popup, theme};

pub struct IconButton<'a> {
    icon: Icon,
    name: &'a str,
    toggled: Option<bool>,
    enabled: bool,
    shortcut: Option<&'a str>,
    size: Option<f32>,
    icon_size: Option<f32>,
    stroke: Option<f32>,
    width: Option<f32>,
    beside_chevron: Option<f32>,
    tip: Option<&'a str>,
    line: Option<&'a str>,
    state: Option<ButtonState>,
    open: bool,
    neutral: bool,
    dot: bool,
    tab_stop: bool,
}

/// The dot's diameter, in points (decisions 85 and 96).
const DOT: f32 = 6.0;

/// The dot, `accent` and [`DOT`] across, centred on `at`: an icon's top end corner, or a
/// text button's.
pub(super) fn paint_dot(painter: &Painter, at: Pos2, t: &Theme) {
    painter.circle_filled(at, DOT / 2.0, t.colors.accent);
}

/// Whether an icon-only button is on, and how it shows it (decision 81): both draw its
/// filled form, in different colours.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum On {
    Off,
    /// A toggle that is on, in `accent_text`.
    Toggle,
    /// On with no accent, in `text_strong`: a button whose menu is open, which is no toggle,
    /// the menu hanging from it showing it; and a Toolbar toggle that is on, the Toolbar
    /// always in view and its Browser on by default (decision 92).
    Neutral,
}

/// The colour of an icon-only button's icon (decision 81): `text_secondary` at rest and
/// focused, `text_strong` under the pointer and while on with no accent, `accent_text`
/// while a toggle is on, under the pointer too, and while held down, as feedback, and
/// `text_disabled` disabled.
pub(super) fn colour(t: &Theme, touch: Touch, on: On) -> Color32 {
    let c = &t.colors;
    if !touch.enabled {
        c.text_disabled
    } else if touch.pressed || on == On::Toggle {
        c.accent_text
    } else if on == On::Neutral || touch.hovered {
        c.text_strong
    } else {
        c.text_secondary
    }
}

/// Where an icon `side` across stands in a face `rect`: with a chevron after it, `Some(inset)`,
/// against the face's end, `inset` points short of it, when the face is narrower than it is
/// high, so the icon and the chevron stand close; centred in a face as wide as it is high,
/// as Touch mode's, or with no chevron, `None`.
pub(super) fn icon_rect(rect: Rect, side: f32, beside_chevron: Option<f32>) -> Rect {
    match beside_chevron {
        Some(inset) if rect.width() < rect.height() => Rect::from_min_size(
            pos2(rect.right() - inset - side, rect.center().y - side / 2.0),
            vec2(side, side),
        ),
        _ => Rect::from_center_size(rect.center(), vec2(side, side)),
    }
}

impl<'a> IconButton<'a> {
    /// `name` is translated: it is the tooltip and the button's accessible name.
    pub fn new(icon: Icon, name: &'a str) -> Self {
        IconButton {
            icon,
            name,
            toggled: None,
            enabled: true,
            shortcut: None,
            size: None,
            icon_size: None,
            stroke: None,
            width: None,
            beside_chevron: None,
            tip: None,
            line: None,
            state: None,
            open: false,
            neutral: false,
            dot: false,
            tab_stop: true,
        }
    }

    /// A tool row's button: a field high, at least a target ([`Sizes::target_of`]), its
    /// icon `icon`, 14 points, as a tool's header's, so every icon in the rows matches the
    /// headers: the end items, the quads, the pickers and the row buttons. A picker's mark
    /// is drawn past that box, its pipette as large as the plain one's.
    ///
    /// [`Sizes::target_of`]: crate::theme::Sizes::target_of
    pub fn in_row(icon: Icon, name: &'a str, t: &Theme) -> Self {
        IconButton::new(icon, name)
            .size(t.sizes.target_of(t.sizes.field))
            .icon_size(t.sizes.icon)
    }

    /// Its icon at its own size, as [`in_row`](Self::in_row) would not draw it: a group's
    /// header's end items, which keep their icons' sizes as a tool's header does.
    pub(crate) fn own_icon_size(mut self) -> Self {
        self.icon_size = None;
        self
    }

    /// Whether Tab stops on it, as on any button, which it does unless `on` is false: a
    /// click still presses it and screen readers still find it, but the keys reach what it
    /// stands for by another way, as Enter on a fact reaches the fact's end item.
    pub fn tab_stop(mut self, on: bool) -> Self {
        self.tab_stop = on;
        self
    }

    /// Draws it in `state` whatever the pointer and the keys do, as the gallery shows each
    /// state.
    pub fn state(mut self, state: ButtonState) -> Self {
        self.state = Some(state);
        self
    }

    /// While `on`, a dot, `accent` and 6 points across, centred on the icon's top end
    /// corner: the caller says why in its tooltip ([`tip`](Self::tip)) and to screen
    /// readers.
    pub fn dot(mut self, on: bool) -> Self {
        self.dot = on;
        self
    }

    /// The tooltip, translated, in place of the name: a button whose tooltip says more,
    /// as the browser bar's Sort names the order ("Sort: capture time, ascending").
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = Some(tip);
        self
    }

    /// A line of its tooltip's own, after its words and keys: what a right-click on a
    /// Toolbar action opens (decision 92).
    pub fn tip_line(mut self, line: &'a str) -> Self {
        self.line = Some(line);
        self
    }

    /// A toggle: while `on`, its filled icon in `accent_text`, with no plate. An icon with
    /// no filled form, one of lines and dots alone, shows on by its colour alone.
    pub fn toggled(mut self, on: bool) -> Self {
        self.toggled = Some(on);
        self
    }

    /// A toggle that is on draws its filled icon in `text_strong`, with no accent: the
    /// Toolbar's toggles (decision 92), the Toolbar always in view and its Browser on by
    /// default, so the accent stays for what the photo and the tools are doing.
    pub(super) fn neutral(mut self) -> Self {
        self.neutral = true;
        self
    }

    /// Drawn as a button whose menu is open while `open`, its icon in `text_strong`: for a
    /// menu it cannot find as its own, egui's popup or the popup service's button menu, as
    /// the Toolbar's ☰, hung from its anchor.
    pub(super) fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The keys that do the same, in the platform's spelling (`Ctrl+,`), shown in the
    /// tooltip.
    pub fn shortcut(mut self, keys: &'a str) -> Self {
        self.shortcut = Some(keys);
        self
    }

    /// The button's side, in points; by default the icon's size plus a margin.
    pub fn size(mut self, side: f32) -> Self {
        self.size = Some(side);
        self
    }

    /// The side of the square its icon is drawn in, in points, in place of the icon's own
    /// size: the Toolbar's actions at 22.
    pub fn icon_size(mut self, side: f32) -> Self {
        self.icon_size = Some(side);
        self
    }

    /// Its icon's lines `points` wide, in place of [`icons::STROKE`](crate::icons::STROKE):
    /// the Toolbar's actions, heavier.
    pub fn stroke(mut self, points: f32) -> Self {
        self.stroke = Some(points);
        self
    }

    /// The button's width alone, in points, its height staying its side: a section
    /// header's buttons, as narrow as their icon and a control high.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Its icon `inset` points short of the button's end when the button is narrower than it
    /// is high, next to a chevron that follows it as the cursors' well's does with no inset
    /// (`icon_rect`); centred otherwise.
    pub fn beside_chevron(mut self, inset: f32) -> Self {
        self.beside_chevron = Some(inset);
        self
    }

    /// Its height, and its width unless [`width`](Self::width) is given, as
    /// [`show`](Self::show) draws it: its size where given, else its icon and 4 points round
    /// it, at least a control's height.
    pub fn side(&self, ui: &Ui) -> f32 {
        let t = theme(ui.ctx());
        self.size.unwrap_or_else(|| {
            (self.icon_size.unwrap_or(self.icon.size()) + 8.0).max(t.sizes.control)
        })
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let t = theme(ui.ctx());
        let side = self.side(ui);
        let width = self.width.unwrap_or(side);
        let enabled = self.enabled && ui.is_enabled() && self.state != Some(ButtonState::Disabled);
        let sense = match (enabled, self.tab_stop) {
            (false, _) => Sense::hover(),
            (true, true) => Sense::click(),
            (true, false) => Sense::CLICK,
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, side), sense);
        if ui.is_rect_visible(rect) {
            let painter = &undimmed_painter(ui);
            let touch = Touch::of(ui.ctx(), &response, enabled, self.state);
            let open = self.open
                || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response))
                || popup::is_open(ui.ctx(), popup::button_menu(response.id));
            // On, a toggle that is on or a button whose menu is open: its filled icon, where
            // it has one; never a plate.
            let on = if self.toggled == Some(true) && !self.neutral {
                On::Toggle
            } else if self.toggled == Some(true) || (enabled && open) {
                On::Neutral
            } else {
                On::Off
            };
            // High contrast outlines the button under the pointer and held down, as its
            // other controls, with `button_edge`; the other themes' is transparent.
            if touch.enabled && (touch.hovered || touch.pressed) && t.colors.button_edge.a() > 0 {
                painter.rect_stroke(
                    rect,
                    t.shape.radius,
                    Stroke::new(t.shape.hairline, t.colors.button_edge),
                    StrokeKind::Inside,
                );
            }
            let size = self.icon_size.unwrap_or(self.icon.size());
            let icon = if on == On::Off {
                self.icon
            } else {
                self.icon.filled()
            };
            let icon_rect = icon_rect(rect, size, self.beside_chevron);
            let stroke = self.stroke.unwrap_or(crate::icons::STROKE);
            icon.paint_stroked(painter, icon_rect, colour(&t, touch, on), stroke);
            if self.dot {
                // On the icon's box's top end corner, clear of a narrow glyph as ⋮'s.
                paint_dot(painter, icon_rect.right_top(), &t);
            }
            paint_focus(painter, rect, t.shape.radius, touch, &t);
        }
        let (name, toggled) = (self.name, self.toggled);
        response.widget_info(|| match toggled {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, name),
            None => WidgetInfo::labeled(Role::Button, enabled, name),
        });
        let tip = self.tip.unwrap_or(name);
        let mut tip = match self.shortcut {
            Some(keys) => {
                report_shortcut(ui, response.id, keys);
                format!("{tip} ({keys})")
            }
            None => tip.to_owned(),
        };
        if let Some(line) = self.line {
            tip = format!("{tip}\n{line}");
        }
        response.tip(tip)
    }
}

/// A button with a word, and an icon before it where it has one, as the Export tool's
/// Show jobs after a failed export. Quiet, a plate only while touched, since plates in a row of words would make a
/// wall of boxes. The Toolbar's labelled items are no `ToolButton`: they are icon buttons
/// with their word under the icon, with no plate.
pub struct ToolButton<'a> {
    icon: Option<Icon>,
    text: &'a str,
    enabled: bool,
    tip: Option<&'a str>,
    shortcut: Option<&'a str>,
    state: Option<ButtonState>,
}

impl<'a> ToolButton<'a> {
    /// `text` is translated.
    pub fn new(text: &'a str) -> Self {
        ToolButton {
            icon: None,
            text,
            enabled: true,
            tip: None,
            shortcut: None,
            state: None,
        }
    }

    /// Draws it in `state` whatever the pointer and the keys do, as the gallery shows each
    /// state.
    pub fn state(mut self, state: ButtonState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = Some(tip);
        self
    }

    /// The keys that do the same, in the platform's spelling (`Ctrl+E`): the tooltip is the
    /// text or the tip, followed by them.
    pub fn shortcut(mut self, keys: &'a str) -> Self {
        self.shortcut = Some(keys);
        self
    }

    /// The width [`ToolButton::show`] takes: for a caller that fits its parts to its room.
    pub fn width(&self, ui: &Ui) -> f32 {
        let t = theme(ui.ctx());
        let galley = ui.painter().layout_no_wrap(
            self.text.to_owned(),
            egui::FontId::proportional(t.text.body),
            t.colors.text,
        );
        self.width_of(galley.size().x, &t)
    }

    /// The width with a text `text` points wide.
    fn width_of(&self, text: f32, t: &crate::Theme) -> f32 {
        let icon = self.icon.map_or(0.0, |i| i.size() + t.spacing.s);
        text + icon + 2.0 * t.spacing.m
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let t = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled() && self.state != Some(ButtonState::Disabled);
        let colour = if enabled {
            t.colors.text
        } else {
            t.colors.text_disabled
        };
        let galley = ui.painter().layout_no_wrap(
            self.text.to_owned(),
            egui::FontId::proportional(t.text.body),
            colour,
        );
        let size = vec2(self.width_of(galley.size().x, &t), t.sizes.toolbar_button);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        if ui.is_rect_visible(rect) {
            let painter = &undimmed_painter(ui);
            let touch = Touch::of(ui.ctx(), &response, enabled, self.state);
            paint_plate(painter, rect, Plate::Quiet, touch, &t);
            let mut x = rect.left() + t.spacing.m;
            if let Some(icon) = self.icon {
                let s = icon.size();
                // Only the icon is a step quieter; the word keeps the text colour.
                icon.paint(
                    painter,
                    Rect::from_min_size(egui::pos2(x, rect.center().y - s / 2.0), vec2(s, s)),
                    icon_colour(&t, enabled, touch.lit()),
                );
                x += s + t.spacing.s;
            }
            painter.galley(
                egui::pos2(x, rect.center().y - galley.size().y / 2.0),
                galley,
                colour,
            );
            paint_focus(painter, rect, t.shape.radius, touch, &t);
        }
        let text = self.text;
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
        match (self.tip, self.shortcut) {
            (tip, Some(keys)) => {
                report_shortcut(ui, response.id, keys);
                response.tip(format!("{} ({keys})", tip.unwrap_or(text)))
            }
            (Some(tip), None) => response.tip(tip),
            (None, None) => response,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Builtin;

    /// With a chevron after it, an icon stands against the end of a face narrower than it is
    /// high, short of it by the inset; centred in one as wide, or with no chevron.
    #[test]
    fn an_icon_beside_a_chevron_stands_at_its_face_s_end() {
        let narrow = Rect::from_min_size(pos2(10.0, 4.0), vec2(22.0, 28.0));
        let at_end = icon_rect(narrow, 16.0, Some(0.0));
        assert_eq!(at_end.right(), narrow.right());
        assert_eq!(at_end.center().y, narrow.center().y);
        assert_eq!(at_end.size(), vec2(16.0, 16.0));
        assert_eq!(
            icon_rect(narrow, 16.0, Some(2.0)).right(),
            narrow.right() - 2.0
        );
        assert_eq!(icon_rect(narrow, 16.0, None).center(), narrow.center());
        let square = Rect::from_min_size(pos2(10.0, 4.0), vec2(44.0, 44.0));
        assert_eq!(icon_rect(square, 16.0, Some(2.0)).center(), square.center());
    }

    #[test]
    fn an_icon_button_s_colour_follows_decision_81() {
        let touch = |enabled, hovered, pressed, focused| Touch {
            enabled,
            hovered,
            pressed,
            focused,
        };
        // Every built-in theme, with its own accent and with one chosen.
        let blue = Some(Color32::from_rgb(0x4C, 0x94, 0xEC));
        let themes = Builtin::ALL.into_iter().flat_map(|which| {
            let t = Theme::builtin(which);
            [(which, t.clone()), (which, t.with_accent(blue))]
        });
        for (which, t) in themes {
            let c = &t.colors;
            let rest = touch(true, false, false, false);
            let hover = touch(true, true, false, false);
            let held = touch(true, true, true, false);
            let focus = touch(true, false, false, true);
            let off = touch(false, true, true, false);
            assert_eq!(colour(&t, rest, On::Off), c.text_secondary, "{which:?}");
            assert_eq!(colour(&t, hover, On::Off), c.text_strong, "{which:?}");
            assert_eq!(colour(&t, focus, On::Off), c.text_secondary, "{which:?}");
            // Held down is feedback: on or not, it is the accent.
            for on in [On::Off, On::Toggle, On::Neutral] {
                assert_eq!(colour(&t, held, on), c.accent_text, "{which:?} {on:?}");
                assert_eq!(colour(&t, off, on), c.text_disabled, "{which:?} {on:?}");
            }
            // A toggle that is on is the accent, under the pointer too.
            assert_eq!(colour(&t, rest, On::Toggle), c.accent_text, "{which:?}");
            assert_eq!(colour(&t, hover, On::Toggle), c.accent_text, "{which:?}");
            assert_eq!(colour(&t, focus, On::Toggle), c.accent_text, "{which:?}");
            // A button whose menu is open is not a toggle: `text_strong`, as under the
            // pointer.
            assert_eq!(colour(&t, rest, On::Neutral), c.text_strong, "{which:?}");
            assert_eq!(colour(&t, hover, On::Neutral), c.text_strong, "{which:?}");
            assert_ne!(c.accent_text, c.text_strong, "{which:?}");
        }
    }
}
