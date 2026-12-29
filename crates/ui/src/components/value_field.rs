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

//! A field for typing an exact value. It shows the value in the language's number format
//! and no unit; typing accepts the language's decimal separator or the point, and a unit.
//! Enter or leaving the field commits; Escape cancels. Focus arriving from the keyboard, or
//! from a slider's value, selects the number, so what is typed replaces it, in the frame
//! the focus arrives in too.
//!
//! A slider's field takes a number only (`number_only`), for now (decision 42): digits, a
//! minus at its start, `-` or `−`, and one decimal separator, the point or the language's
//! own. Any other character is ignored as it is typed, and a character the number refuses
//! where it lands, a second separator or a minus past the start, is too. A paste, or a
//! value a screen reader sets, is taken whole or not at all: its text, less the spaces
//! round it, only where the field takes every character of it, so "1e-5" is never 15. The
//! field never holds text that is no number; with no digit in it, or a number past an f64's
//! range, it sets nothing.
//!
//! It is a field high, in the small text, right-aligned 5 points from its end, typing
//! included, as the wireframe draws it. It is `sizes.value_column` wide, or as wide as its
//! number with 5 points at each end needs (`width`), so a number is never cut (decision
//! 42). Nothing in it turns the accent: the text stays in the text colour, the selection is
//! `field_selection` and the cursor the text colour. Under the pointer it shows the hover
//! border every text input does ([`super::InputHover`]).
//!
//! A field that offers a list of values ([`ValueField::chevron`]) draws ⌄ at its end, as a
//! dropdown's box does, and keeps room for it whether or not the list has values yet, so
//! the field's width never follows the list. A press on ⌄ is reported by
//! [`ValueField::show_listing`]; the list is the caller's, opened through the popup
//! service, as is Alt+↓ in the field, which the field leaves to it.

use std::ops::{Range, RangeInclusive};

use egui::text::{CCursor, CCursorRange, CharIndex};
use egui::widgets::text_edit::TextEditState;
use egui::{
    Event, FontId, Frame, Id, ImeEvent, Key, Margin, Rect, Response, Sense, Stroke, StrokeKind,
    TextBuffer, TextEdit, Ui, UiBuilder, pos2, vec2,
};

use super::choice::CHEVRON_END;
use super::{FieldLook, InputHover, field_inset, focus_tab, keep_keys};
use crate::{Icon, Theme, Translator, theme, translator};

/// The ⌄ a field that offers a list of values draws at its end ([`ValueField::chevron`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chevron {
    /// The room for ⌄ and no ⌄: the field has no values to offer for now, as a lens list
    /// with no lens found.
    Reserved,
    /// ⌄, which opens the list.
    Closed,
    /// ⌄, in the text colour, while the list is open.
    Open,
}

pub struct ValueField<'a> {
    id: Id,
    name: &'a str,
    unit: Option<&'a str>,
    /// Words drawn after the number at the field's end, its unit where a row shows none.
    suffix: Option<&'a str>,
    value: f64,
    decimals: usize,
    number_only: bool,
    range: RangeInclusive<f64>,
    step: f64,
    look: Option<FieldLook>,
    /// Whether it is drawn in its error state, its number in `error`.
    refused: bool,
    /// Whether it is drawn in its warning state, its number in `warning`.
    warned: bool,
    /// The value it takes only above: what is typed at or below it is refused.
    above: Option<f64>,
    /// Whether its decimals are the most it shows, trailing zeros dropped.
    trimmed: bool,
    /// The ⌄ at its end, where it offers a list of values.
    chevron: Option<Chevron>,
}

impl<'a> ValueField<'a> {
    /// `id` must be stable across frames; `name` is the control's full name.
    pub fn new(id: Id, name: &'a str, value: f64, range: RangeInclusive<f64>) -> Self {
        ValueField {
            id,
            name,
            unit: None,
            suffix: None,
            value,
            decimals: 0,
            number_only: false,
            range,
            step: 0.0,
            look: None,
            refused: false,
            warned: false,
            above: None,
            trimmed: false,
            chevron: None,
        }
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// The unit the number is in, translated, as `unit-ev` writes it: the field holds the
    /// number alone, so screen readers hear the unit in its name, "Exposure, in EV".
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = Some(unit);
        self
    }

    /// Draws `text`, translated, after the number at the field's end in `text_secondary`,
    /// as the Settings dialog draws a number's unit ("100 %"), so fields of one width end
    /// together. It is not part of what is typed. A field without one is drawn as before.
    pub fn suffix(mut self, text: &'a str) -> Self {
        self.suffix = Some(text);
        self
    }

    /// Takes a number only, as a slider's field does: digits, a minus at its start and one
    /// decimal separator, the point or the language's own; a paste taken whole or refused.
    pub fn number_only(mut self) -> Self {
        self.number_only = true;
        self
    }

    /// Drawn in its error state, its number in `error`, as where the caller refused the
    /// value last typed in it; what is typed is taken as ever.
    pub fn refused(mut self) -> Self {
        self.refused = true;
        self
    }

    /// Drawn in its warning state, its number in `warning`, as where the value it holds is
    /// one the caller says to replace; typing is taken as ever.
    pub fn warned(mut self) -> Self {
        self.warned = true;
        self
    }

    /// Takes only a value above `bound`: a number typed at or below it, or rounding to it at
    /// the decimals shown, commits nothing, and is drawn in the error state
    /// ([`ValueField::refused`]) while it is typed ([`ValueField::refusing`]), the value put
    /// back when the focus leaves.
    pub fn above(mut self, bound: f64) -> Self {
        self.above = Some(bound);
        self
    }

    /// Its decimals are the most it shows: trailing zeros are dropped, so 5.60 is written
    /// "5.6" and 8.00 "8", and the width it asks is that of the number as it is written.
    pub fn trimmed(mut self) -> Self {
        self.trimmed = true;
        self
    }

    /// Offers a list of values: ⌄ at its end as `chevron` says, with its room kept in every
    /// state, and the number ending before it. Typing is taken as ever.
    pub fn chevron(mut self, chevron: Chevron) -> Self {
        self.chevron = Some(chevron);
        self
    }

    /// A typed value snaps to multiples of `step`.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Drawn as `look` says in place of a tool's field: a Settings control's, a box high
    /// in the body text, typing taken as a tool's field takes it.
    pub(crate) fn look(mut self, look: FieldLook) -> Self {
        self.look = Some(look);
        self
    }

    /// Its look: the caller's, or a tool's field's, a field high in the small text on
    /// `sunken`.
    fn looks(&self, t: &Theme) -> FieldLook {
        self.look.clone().unwrap_or_else(|| FieldLook {
            height: t.sizes.field,
            font: FontId::proportional(t.text.small),
            colour: t.colors.text,
            fill: Some(t.colors.sunken),
            frame: None,
            lead: 0.0,
        })
    }

    /// How wide the field is: `sizes.value_column`, or as wide as its number with 5
    /// points at each end needs, so the whole number is in view as typing starts.
    pub fn width(&self, ui: &Ui) -> f32 {
        let t = theme(ui.ctx());
        let number = self.written(&translator(ui.ctx()));
        let galley = ui
            .painter()
            .layout_no_wrap(number, self.looks(&t).font, t.colors.text);
        (galley.size().x + field_inset(&t) + self.end_room(ui, &t))
            .ceil()
            .max(t.sizes.value_column)
    }

    /// What its end keeps free of the number: the inset, or with ⌄ its room, and the suffix's.
    fn end_room(&self, ui: &Ui, t: &Theme) -> f32 {
        let end = if self.chevron.is_some() {
            chevron_room(t)
        } else {
            field_inset(t)
        };
        end + self.suffix_room(ui)
    }

    /// The suffix's room at the field's end, with the gap before it; none without one.
    fn suffix_room(&self, ui: &Ui) -> f32 {
        let t = theme(ui.ctx());
        self.suffix.map_or(0.0, |suffix| {
            let font = self.looks(&t).font;
            let galley =
                ui.painter()
                    .layout_no_wrap(suffix.to_owned(), font, t.colors.text_secondary);
            galley.size().x + t.spacing.xs
        })
    }

    /// Draws the field filling `ui`'s width; returns its response and, when the user
    /// commits a new number, the value, snapped and within the range.
    pub fn show(self, ui: &mut Ui) -> (Response, Option<f64>) {
        let (response, committed, _) = self.show_listing(ui);
        (response, committed)
    }

    /// [`ValueField::show`], and whether ⌄ was pressed ([`ValueField::chevron`]): the
    /// caller opens its list.
    #[expect(
        clippy::too_many_lines,
        reason = "one widget's drawing and its input, in the order egui needs them"
    )]
    pub fn show_listing(self, ui: &mut Ui) -> (Response, Option<f64>, bool) {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let draft_id = self.id.with("draft");
        let cancel_id = self.id.with("cancelled");
        let focused = ui.memory(|m| m.has_focus(self.id));
        // What was typed belongs to the focus that typed it. A field that lost the focus
        // while it was not drawn, its row hidden as a tab switched, never saw it go: its
        // draft goes now, so it never comes back. One losing it this frame or the last
        // still sets it.
        let losing = ui
            .ctx()
            .read_response(self.id)
            .is_some_and(|field| field.lost_focus());
        if !focused && !losing {
            ValueField::forget(ui.ctx(), self.id);
        }
        // Escape while typing cancels: the draft goes, and leaving the field commits
        // nothing, whichever frame egui reports the lost focus in.
        // egui drops the focus on Escape as the frame begins, so ask about the last frame.
        if ui.memory(|m| m.had_focus_last_frame(self.id))
            && ui.input(|i| i.key_pressed(Key::Escape))
        {
            ui.data_mut(|d| {
                d.remove::<String>(draft_id);
                d.insert_temp(cancel_id, true);
            });
        }
        let whole = self.written(&tr);
        let separator = tr.decimal_separator();
        // A Tab moves the focus after egui's field has taken the frame's keys: egui's own,
        // as in a dialog or a sheet, as its widgets take their turn; a window's that moves
        // it itself, after its panels, so the field it reaches has the focus from the next
        // pass. Either way what is typed after a Tab in the frame it is pressed in would go
        // to the field it leaves, and the field it reaches would not see it. So the field
        // it leaves keeps those keys from its own field and passes them on to the one that
        // next starts a pass with the focus (`carry`).
        let after_tab = if focused {
            ui.input_mut(|i| keys_after_tab(&mut i.events))
        } else {
            Vec::new()
        };
        let mut carried = if focused {
            take_carried(ui.ctx(), self.id)
        } else {
            Vec::new()
        };
        // A character no number has is dropped from what is typed or composed before egui's
        // field sees it, and a paste that is no number goes whole, so a key or a paste it
        // ignores leaves a selection as it was; where the rest may go, the text decides
        // (`Number`). A paste no empty field takes, none takes.
        if self.number_only && focused {
            ui.input_mut(|i| i.events.retain_mut(|event| number_event(event, separator)));
            carried.retain_mut(|event| number_event(event, separator));
        }
        // Keys carried from the field a Tab left come before this pass's, as they were
        // typed; egui's field alone sees them.
        let replayed = carried.len();
        if replayed > 0 {
            ui.input_mut(|i| {
                i.events.splice(0..0, carried);
            });
        }
        let draft = ui.data(|d| d.get_temp::<String>(draft_id));
        // Focus arriving with nothing typed yet, by Shift+Tab, a Tab a window moves itself,
        // a screen reader or from a slider's value, selects the number, so a character
        // typed in the same frame replaces it; a click places the caret instead, since
        // egui's field takes the click after this. egui's own Tab gives the focus later,
        // below.
        if focused && draft.is_none() {
            select_all(ui, self.id, &whole);
        }
        let editing = draft.is_some() || focused;
        let look = self.looks(&t);
        let (rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), look.height),
            egui::Sense::hover(),
        );
        let font = look.font.clone();
        let refusing = self.refuses(&tr, draft.as_deref());
        let mut text = draft.unwrap_or_else(|| whole.clone());
        let radius = if self.look.is_some() {
            t.shape.radius
        } else {
            t.shape.radius_small
        };
        let hover = InputHover::of(ui, self.id, rect, true);
        if let Some(fill) = look.fill {
            ui.painter().rect_filled(rect, radius, fill);
        }
        if let Some(frame) = look.frame {
            let stroke = Stroke::new(t.shape.hairline, frame);
            ui.painter()
                .rect_stroke(rect, radius, stroke, StrokeKind::Inside);
        }
        hover.border(ui.painter(), rect, radius, &t);
        // The padding is the frame's: egui drops `TextEdit::margin` once the caller gives a
        // frame, and its own frame would draw a stroke while focused.
        let suffix = self.suffix_room(ui);
        let end = if self.chevron.is_some() {
            chevron_room(&t)
        } else {
            field_inset(&t)
        };
        let padding = Margin {
            left: t.spacing.xxs as i8,
            right: (end + suffix).round() as i8,
            top: 0,
            bottom: 0,
        };
        if let Some(words) = self.suffix {
            let galley = ui.painter().layout_no_wrap(
                words.to_owned(),
                font.clone(),
                t.colors.text_secondary,
            );
            let at = egui::pos2(
                rect.right() - field_inset(&t) - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, t.colors.text_secondary);
        }
        let mut number;
        let buffer: &mut dyn TextBuffer = if self.number_only {
            number = Number {
                text: &mut text,
                separator,
                deleted: None,
            };
            &mut number
        } else {
            &mut text
        };
        let edit = TextEdit::singleline(buffer)
            .id(self.id)
            .frame(Frame::NONE.inner_margin(padding))
            .align(egui::Align2::RIGHT_CENTER)
            .font(font)
            .text_color(if self.refused || refusing {
                t.colors.error
            } else if self.warned {
                t.colors.warning
            } else {
                look.colour
            })
            .desired_width(rect.width());
        // egui makes a text field a control high at least, which would take the slider's
        // strip under it from the pointer; and its selection and cursor are the accent's
        // elsewhere, while here they stay neutral.
        let mut field = ui.new_child(UiBuilder::new().max_rect(rect));
        field.spacing_mut().interact_size.y = look.height;
        let visuals = field.visuals_mut();
        visuals.selection.bg_fill = t.colors.field_selection;
        visuals.text_cursor.stroke.color = t.colors.text;
        let keeps = edit.get_event_filter();
        let response = field.put(rect, edit);
        // ⌄ over the field's end, its press the caller's to answer; it takes the pointer
        // before the field does, whose number ends before it.
        let chevron = self.chevron.filter(|chevron| *chevron != Chevron::Reserved);
        let pressed = chevron.is_some_and(|chevron| self.paint_chevron(ui, &t, rect, chevron));
        keep_keys(ui.ctx(), self.id, keeps);
        if replayed > 0 {
            ui.input_mut(|i| {
                i.events.drain(..replayed);
            });
        }
        if !after_tab.is_empty() {
            carry(ui.ctx(), self.id, &after_tab);
            ui.input_mut(|i| i.events.extend(after_tab));
        }
        // Focus egui's own Tab gives arrives as egui's field takes its turn, after it has
        // taken the frame's keys; it selects the number for the keys of the passes after,
        // those carried to it among them. A click places the caret instead.
        if !focused && response.has_focus() && response.interact_pointer_pos().is_none() {
            select_all(ui, self.id, &text);
        }
        // A double-click selects the whole number, not the part of it between its signs.
        if response.double_clicked() {
            select_all(ui, self.id, &text);
            ui.ctx().request_repaint();
        }
        let mut committed = None;
        // egui reports focus lost only where it was held the pass before: focus that
        // arrived as this pass began, by Shift+Tab or from a slider's value, and left with
        // an Enter typed in that pass leaves here too.
        if response.lost_focus() || (focused && !response.has_focus()) {
            let cancelled = ui.data(|d| d.get_temp::<bool>(cancel_id)).unwrap_or(false);
            // Leaving the number as it was shown commits nothing, and nor does text that is
            // no number: empty, or a sign or a separator alone, which puts the value back.
            let unchanged = text.trim() == whole;
            if !cancelled
                && !unchanged
                && !self.refuses(&tr, Some(&text))
                && let Some(typed) = tr.parse_number(&text)
            {
                let value = self.settle(typed);
                // Nor does a number that settles where the value is.
                if value != self.value {
                    committed = Some(value);
                }
            }
            ui.data_mut(|d| {
                d.remove::<String>(draft_id);
                d.remove::<bool>(cancel_id);
            });
        } else if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(draft_id, text));
        }
        let mut args = crate::i18n::Args::new();
        args.set("control", self.name);
        let label = match self.unit {
            Some(unit) => {
                args.set("unit", unit);
                tr.text_with("field-value-in", Some(&args))
            }
            None => tr.text_with("field-value", Some(&args)),
        };
        let value = if editing { None } else { Some(whole) };
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_label(label);
            if let Some(value) = value {
                node.set_value(value);
            }
        });
        (response, committed, pressed)
    }

    /// Draws ⌄ at the field's end and reads its press: ⌄ in `text_secondary`, in the text
    /// colour while the pointer is on it or the list is open, a button named by the field to
    /// screen readers.
    fn paint_chevron(&self, ui: &mut Ui, t: &Theme, rect: Rect, chevron: Chevron) -> bool {
        let id = self.id.with("chevron");
        let hit = Rect::from_min_max(pos2(rect.right() - chevron_room(t), rect.top()), rect.max);
        let button = ui.interact(hit, id, Sense::click());
        let lit = chevron == Chevron::Open || button.hovered();
        let side = Icon::ChevronDown.size();
        let at = Rect::from_center_size(
            pos2(rect.right() - CHEVRON_END - side / 2.0, rect.center().y),
            vec2(side, side),
        );
        let colour = if lit {
            t.colors.text
        } else {
            t.colors.text_secondary
        };
        Icon::ChevronDown.paint(ui.painter(), at, colour);
        let mut args = crate::i18n::Args::new();
        args.set("control", self.name);
        let name = translator(ui.ctx()).text_with("field-list", Some(&args));
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(egui::accesskit::Role::Button);
            node.set_label(name);
        });
        button.clicked()
    }

    /// Forgets what was typed in the field `id`, and whether it was put back: a field
    /// opening afresh, or closing unseen, as a slider's does, or one whose focus the caller
    /// takes away, so leaving it commits nothing, as after Escape.
    pub fn forget(ctx: &egui::Context, id: Id) {
        ctx.data_mut(|d| {
            d.remove::<String>(id.with("draft"));
            d.remove::<bool>(id.with("cancelled"));
        });
    }

    /// Whether what is typed in it now is a number it refuses ([`ValueField::above`]), as of
    /// the frame before: text that differs from the number it shows and is at or below its
    /// bound.
    pub fn refusing(&self, ctx: &egui::Context) -> bool {
        let tr = translator(ctx);
        let draft = ctx.data(|d| d.get_temp::<String>(self.id.with("draft")));
        self.refuses(&tr, draft.as_deref())
    }

    /// Whether `draft`, the text typed, is a number [`ValueField::above`] refuses.
    fn refuses(&self, tr: &Translator, draft: Option<&str>) -> bool {
        let (Some(bound), Some(draft)) = (self.above, draft) else {
            return false;
        };
        // What rounds to the bound at the decimals it shows is refused too.
        let scale = 10f64.powi(i32::try_from(self.decimals).unwrap_or(i32::MAX));
        draft.trim() != self.written(tr)
            && tr
                .parse_number(draft)
                .is_some_and(|n| (n * scale).round() / scale <= bound)
    }

    /// The value as the field holds it before anything is typed: the number alone, with no
    /// `+`, which a field that takes a number only does not take; with the zeros it
    /// [`ValueField::trimmed`] of dropped.
    fn written(&self, tr: &Translator) -> String {
        let number = tr.format_number(self.value, self.decimals, false);
        let separator = tr.decimal_separator();
        if self.trimmed && number.contains(separator) {
            number
                .trim_end_matches('0')
                .trim_end_matches(separator)
                .to_owned()
        } else {
            number
        }
    }

    /// Snapped, within the range, and never −0, which "-0" and a small negative snapped to
    /// zero would otherwise send.
    fn settle(&self, value: f64) -> f64 {
        let snapped = if self.step > 0.0 {
            (value / self.step).round() * self.step
        } else {
            value
        };
        snapped.clamp(*self.range.start(), *self.range.end()) + 0.0
    }
}

/// How much of a field's end ⌄ takes: the room before it, ⌄ and its distance from the end,
/// as a dropdown's box keeps it.
fn chevron_room(t: &Theme) -> f32 {
    t.spacing.xs + Icon::ChevronDown.size() + CHEVRON_END
}

/// Whether `c` can be part of a number a field that takes a number only holds: a digit, a
/// minus, the point or the language's `separator`. Where it may go is `takes`'s.
pub(super) fn number_char(c: char, separator: char) -> bool {
    c.is_ascii_digit() || is_minus(c) || c == '.' || c == separator
}

fn is_minus(c: char) -> bool {
    matches!(c, '-' | '−')
}

/// Whether a field that takes a number only keeps `event`, less the characters no number
/// has: typing, composing and pastes, as the module's notes say; anything else is kept.
fn number_event(event: &mut Event, separator: char) -> bool {
    match event {
        Event::Text(text) => {
            text.retain(|c| number_char(c, separator));
            !text.is_empty()
        }
        Event::Paste(text) => {
            *text = text.trim().to_owned();
            takes("", text, "", separator)
        }
        // Left empty, egui ignores them while nothing is being composed.
        Event::Ime(ImeEvent::Commit(text)) => {
            text.retain(|c| number_char(c, separator));
            true
        }
        Event::Ime(ImeEvent::Preedit {
            text,
            active_range_chars,
        }) => {
            let whole = text.chars().count();
            text.retain(|c| number_char(c, separator));
            if text.chars().count() != whole {
                *active_range_chars = None;
            }
            true
        }
        _ => true,
    }
}

/// Takes out of `events` what a field would type after the first Tab that moves the focus,
/// with or without Shift, as egui's memory reads it: keys, text, pastes and composing. The
/// rest stays where it is.
fn keys_after_tab(events: &mut Vec<Event>) -> Vec<Event> {
    let tab = events.iter().position(|event| focus_tab(event).is_some());
    let Some(tab) = tab else {
        return Vec::new();
    };
    let (mut kept, mut after) = (Vec::new(), Vec::new());
    for (at, event) in events.drain(..).enumerate() {
        let typed = matches!(
            event,
            Event::Key { .. }
                | Event::Text(_)
                | Event::Paste(_)
                | Event::Copy
                | Event::Cut
                | Event::Ime(_)
        );
        if at > tab && typed {
            after.push(event);
        } else {
            kept.push(event);
        }
    }
    *events = kept;
    after
}

/// Where the keys typed after a Tab wait for the field it reaches: the pass they were
/// typed in, the field they left, and the keys.
fn carried_id() -> Id {
    Id::unique("value-field-carried")
}

/// Keeps `events`, typed after a Tab that leaves the field `from`, for the field that next
/// starts a pass with the focus.
fn carry(ctx: &egui::Context, from: Id, events: &[Event]) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(carried_id(), (pass, from, events.to_vec())));
}

/// The keys a Tab carried to the field `id`, which starts this pass with the focus: those
/// typed a pass ago, the Tab reaching a field after the one it left, or two, the Tab
/// coming round to a field before it, by another field. Older ones were for a widget other
/// than a field, and go.
fn take_carried(ctx: &egui::Context, id: Id) -> Vec<Event> {
    let pass = ctx.cumulative_pass_nr();
    let Some((typed, from, events)) = ctx.data_mut(|d| {
        let carried = d.get_temp::<(u64, Id, Vec<Event>)>(carried_id());
        d.remove::<(u64, Id, Vec<Event>)>(carried_id());
        carried
    }) else {
        return Vec::new();
    };
    if from != id && pass.saturating_sub(typed) <= 2 {
        events
    } else {
        Vec::new()
    }
}

/// Whether a number takes `typed`, whole, where it lands between `before` and `after`:
/// digits, a minus only at the number's start, and one decimal separator, the point or the
/// language's `separator`; nothing before a minus. A key is one character, so this is also
/// what typing takes.
pub(crate) fn takes(before: &str, typed: &str, after: &str, separator: char) -> bool {
    let is_separator = |c: char| c == '.' || c == separator;
    if typed.is_empty() || after.starts_with(is_minus) {
        return false;
    }
    let mut point = before.contains(is_separator) || after.contains(is_separator);
    typed.chars().enumerate().all(|(i, c)| {
        if is_minus(c) {
            before.is_empty() && i == 0
        } else if is_separator(c) {
            let first = !point;
            point = true;
            first
        } else {
            c.is_ascii_digit()
        }
    })
}

/// A field's text while it takes a number only: whatever egui's field inserts, typed,
/// pasted, composed or set by a screen reader, goes in whole, less the spaces round it,
/// where `takes` takes it, or not at all, so the text is always a number or on its way to
/// one.
struct Number<'a> {
    text: &'a mut String,
    separator: char,
    /// What the last deletion took, and from where. egui deletes a selection before it
    /// inserts what replaces it, so an insertion refused puts the selection's text back,
    /// the caret at its start: a key or a paste refused leaves the text as it was.
    deleted: Option<(CharIndex, String)>,
}

impl Number<'_> {
    fn byte(&self, at: CharIndex) -> usize {
        self.byte_index_from_char_index(at).0
    }
}

impl TextBuffer for Number<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.text.as_str()
    }

    fn insert_text(&mut self, text: &str, at: CharIndex) -> usize {
        let byte = self.byte(at);
        let (before, after) = self.text.split_at(byte);
        let number = text.trim();
        let taken = takes(before, number, after, self.separator);
        let deleted = self.deleted.take();
        if !taken {
            // Nothing given is no refusal: a screen reader setting the value to nothing
            // clears the field.
            if let Some((from, deleted)) = deleted
                && from == at
                && !text.is_empty()
            {
                self.text.insert_str(byte, &deleted);
            }
            return 0;
        }
        self.text.insert_str(byte, number);
        number.chars().count()
    }

    fn delete_char_range(&mut self, range: Range<CharIndex>) {
        let bytes = self.byte(range.start)..self.byte(range.end);
        self.deleted = Some((range.start, self.text.drain(bytes).collect()));
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Number<'static>>()
    }
}

/// Selects all of `text` in the field `id`, from the next time egui's field reads its
/// state.
fn select_all(ui: &Ui, id: Id, text: &str) {
    let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
    let end = CCursor::new(CharIndex(text.chars().count()));
    state
        .cursor
        .set_char_range(Some(CCursorRange::two(CCursor::default(), end)));
    state.store(ui.ctx(), id);
}
