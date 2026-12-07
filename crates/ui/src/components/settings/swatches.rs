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

//! An opaque colour in a settings row, as the accent (`docs/gui.md`, The Settings dialog),
//! on two lines in the column:
//!
//! - **The swatches** offered, each a box high and square (`sizes.setting_control`, 44 in
//!   Touch mode), `spacing.xs` apart, its colour with no frame; the one chosen carries a
//!   check, in black or white, whichever reads more on it, so the choice shows by more than
//!   its colour. A click, or Space or Enter while it has the focus, chooses it at once; Tab
//!   moves from one to the next. Each one's tooltip is its name.
//! - **The default's swatch,** where the caller gives one ([`Swatches::with_default`]),
//!   first: the colour that stands while none is chosen, as a theme's own accent, checked
//!   then and asking for the default when chosen ([`Picked::Default`]). With it, a fixed
//!   swatch is checked only while a colour is chosen and is its colour; without it, whenever
//!   the colour shown is its colour.
//! - **The hex field,** the colour as `#RRGGBB` in a [`Text`](super::Text) field the
//!   column wide, a swatch of the colour at its start. A text typed is chosen as soon as it
//!   reads as an opaque colour, in either case ([`crate::theme::read_rgb`]), the default's
//!   own colour too while the default stands, which pins it in the default's place. While
//!   it does not, the colour stays as it was, and the warning button after the field
//!   ([`WarningButton`]) says why in its tooltip: at once where no more typing makes one of
//!   it, and once the field is left where it is only begun. Leaving the field writes a
//!   colour chosen by typing as the theme files do, upper case; Escape in it puts back the
//!   colour's own hex, and so do a swatch pressed, the one checked too, and a colour chosen
//!   or a reset meanwhile, though the colour is the same.
//!
//! To screen readers the swatches are a radio group named by the row's label, each a radio
//! button named by its name with its state, its hex its description; the field a text input
//! named by the label.

use std::hash::Hash;

use egui::{
    Align, Color32, Id, Key, Layout, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use super::super::setting_rows::{Problem, WarningButton};
use super::super::{TextField, field_inset};
use super::field_look;
use crate::theme::{contrast, read_rgb, write_rgb};
use crate::{Icon, Tip as _, theme, translator};

/// One colour offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swatch<'a> {
    pub colour: Color32,
    /// Its name, translated: its tooltip and what screen readers hear.
    pub name: &'a str,
}

/// What a frame of the swatches chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    /// A colour, by a swatch or typed.
    Colour(Color32),
    /// The default's swatch: the colour chosen is to go, the default standing again.
    Default,
}

/// What was typed in the hex field and not yet written back as the colour's own hex, and
/// the colour it was typed against, with whether the default stood then.
#[derive(Clone, Debug)]
struct Draft {
    text: String,
    from: Color32,
    standing: bool,
}

pub struct Swatches<'a> {
    id: Id,
    name: &'a str,
    colour: Color32,
    swatches: &'a [Swatch<'a>],
    /// The default's swatch, and whether the default stands, no colour chosen.
    default: Option<(Swatch<'a>, bool)>,
}

impl<'a> Swatches<'a> {
    /// `id` names it, stable across frames; `name` is the row's label, translated;
    /// `colour` the colour shown, opaque, and `swatches` those offered.
    pub fn new(
        id: impl Hash + std::fmt::Debug,
        name: &'a str,
        colour: Color32,
        swatches: &'a [Swatch<'a>],
    ) -> Self {
        Swatches {
            id: Id::unique(("setting swatches", id)),
            name,
            colour,
            swatches,
            default: None,
        }
    }

    /// The default's swatch, `swatch`, first, checked while `standing`, no colour chosen.
    pub fn with_default(mut self, swatch: Swatch<'a>, standing: bool) -> Self {
        self.default = Some((swatch, standing));
        self
    }

    /// Whether the default stands, no colour chosen.
    fn standing(&self) -> bool {
        self.default.is_some_and(|(_, standing)| standing)
    }

    /// Draws it across `ui`'s width; returns what was chosen this frame, by a swatch or
    /// typed.
    pub fn show(self, ui: &mut Ui) -> Option<Picked> {
        let t = theme(ui.ctx());
        let draft_id = self.id.with("draft");
        // What was typed against another colour, or with the default standing or not as it
        // does now, is dropped: a colour chosen since, or a reset, though the colour is the
        // same.
        let standing = self.standing();
        let mut draft = ui
            .data(|d| d.get_temp::<Draft>(draft_id))
            .filter(|draft| draft.from == self.colour && draft.standing == standing);
        // A swatch pressed drops it too, the one checked included, which chooses nothing.
        let (pressed, mut chosen) = self.swatches(ui);
        if pressed {
            draft = None;
        }
        ui.add_space(t.spacing.s);
        let field_id = self.id.with("hex");
        let typing = ui.memory(|m| m.has_focus(field_id));
        let problem = draft
            .as_ref()
            .is_some_and(|draft| wrong(&draft.text, typing));
        let side = t.sizes.setting_control;
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
        let warning = WarningButton::side(&t);
        let width = if problem {
            (strip.width() - warning - t.spacing.xs).max(0.0)
        } else {
            strip.width()
        };
        let mut start = ui.new_child(
            UiBuilder::new().max_rect(Rect::from_min_size(strip.min, vec2(width, side))),
        );
        let swatch = t.sizes.icon;
        let look = super::super::FieldLook {
            lead: swatch + t.spacing.xs,
            ..field_look(&t, false)
        };
        let own = write_rgb(self.colour);
        let shown = draft.as_ref().map_or(own.as_str(), |draft| &draft.text);
        let (response, typed) = TextField::new(field_id, self.name, shown)
            .width(width)
            .look(look)
            .show(&mut start);
        let at = pos2(
            response.rect.left() + field_inset(&t),
            response.rect.center().y - swatch / 2.0,
        );
        ui.painter().rect_filled(
            Rect::from_min_size(at, vec2(swatch, swatch)),
            t.shape.radius_small,
            self.colour,
        );
        if let Some(text) = typed {
            let read = read_rgb(&text);
            let new = read.filter(|colour| *colour != self.colour || standing);
            chosen = chosen.or(new.map(Picked::Colour));
            // As the colour typed will stand, where it is chosen.
            draft = Some(Draft {
                text,
                from: read.unwrap_or(self.colour),
                standing: standing && new.is_none(),
            });
            ui.ctx().request_repaint();
        }
        if response.lost_focus() {
            let escaped = ui.input(|i| i.key_pressed(Key::Escape));
            let read = draft.as_ref().and_then(|draft| read_rgb(&draft.text));
            if escaped || read.is_some() {
                draft = None;
            }
            ui.ctx().request_repaint();
        }
        if problem {
            let rect = Rect::from_min_size(
                pos2(strip.right() - warning, strip.top()),
                vec2(warning, side),
            );
            let mut end = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let why = translator(ui.ctx()).text("settings-colour-invalid");
            WarningButton::new(self.id.with("warning"), Problem::new(&why)).show(&mut end);
        }
        ui.data_mut(|d| match draft {
            Some(draft) => {
                d.insert_temp(draft_id, draft);
            }
            None => d.remove::<Draft>(draft_id),
        });
        chosen
    }

    /// The swatches' line, the default's first where it has one; returns whether one was
    /// pressed, and the one chosen, none where the one pressed was checked already.
    fn swatches(&self, ui: &mut Ui) -> (bool, Option<Picked>) {
        let t = theme(ui.ctx());
        let enabled = ui.is_enabled();
        let side = t.sizes.setting_control;
        let (line, group) =
            ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
        group.widget_info(|| WidgetInfo::labeled(Role::RadioGroup, enabled, self.name));
        // The swatches are the group's, for screen readers.
        let inside = ui.new_child(
            UiBuilder::new()
                .max_rect(line)
                .accessibility_parent(group.id),
        );
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (mut pressed, mut chosen) = (false, None);
        let standing = self.standing();
        let default = self.default.map(|(swatch, _)| (swatch, Picked::Default));
        let fixed = (self.swatches.iter()).map(|swatch| (*swatch, Picked::Colour(swatch.colour)));
        for (i, (swatch, picked)) in default.into_iter().chain(fixed).enumerate() {
            let rect = Rect::from_min_size(
                pos2(line.left() + i as f32 * (side + t.spacing.xs), line.top()),
                vec2(side, side),
            );
            let response = inside.interact(rect, self.id.with(i), sense);
            let on = match picked {
                Picked::Default => standing,
                Picked::Colour(colour) => !standing && colour == self.colour,
            };
            let painter = ui.painter();
            painter.rect_filled(rect, t.shape.radius, swatch.colour);
            if on {
                let mark = if contrast(swatch.colour, Color32::WHITE)
                    >= contrast(swatch.colour, Color32::BLACK)
                {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                };
                let size = Icon::Check.size();
                Icon::Check.paint(
                    painter,
                    Rect::from_center_size(rect.center(), vec2(size, size)),
                    mark,
                );
            }
            if response.has_focus() {
                super::ring(painter, rect, &t);
            }
            response
                .widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, swatch.name));
            let hex = write_rgb(swatch.colour);
            (ui.ctx()).accesskit_node_builder(response.id, |node| node.set_description(hex));
            if response.tip(swatch.name).clicked() && enabled {
                pressed = true;
                chosen = (!on).then_some(picked);
            }
        }
        (pressed, chosen)
    }
}

/// Whether `text`, typed in the hex field, says it is no colour: one that reads as none
/// and, while it is `typing`, one no more letters make one of, as `#GG` or `#2F80ED0`.
fn wrong(text: &str, typing: bool) -> bool {
    if read_rgb(text).is_some() {
        return false;
    }
    let begun = match text.strip_prefix('#') {
        Some(digits) => digits.len() < 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()),
        None => text.is_empty(),
    };
    !(typing && begun)
}

#[cfg(test)]
mod tests {
    use super::wrong;

    #[test]
    fn a_hex_only_begun_is_wrong_once_the_field_is_left() {
        for text in ["", "#", "#2F", "#2f80e"] {
            assert!(!wrong(text, true), "{text}");
            assert!(wrong(text, false), "{text}");
        }
        for text in ["#GG", "2F80ED", "#2F80ED0", "teal"] {
            assert!(wrong(text, true), "{text}");
        }
        assert!(!wrong("#2f80ed", false));
    }
}
