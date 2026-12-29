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

//! The fields row (decision 107; `docs/gui.md`, Line rows and end items): two or three
//! compact value fields on one line, sharing its width, as Export's `[w] × [h] px`, with no
//! label of the line's own, or its words at its start where it is [`FieldsRow::labelled`],
//! as Crop's Size.
//!
//! - **One line,** `panel_line` high: its words first where it is labelled, in the body
//!   text, then each field a [`ValueField`] taking a number only, a separator before it
//!   and a unit after it in the small text in `text_secondary`, `spacing.s` between the
//!   parts, the last unit's ink ending 5 points from the row's end ([`field_inset`]).
//!   Fields side by side that share a unit draw it once, after the last of them. The
//!   fields share what the separators, units and gaps leave, in equal parts; labelled,
//!   each is as wide as the widest needs, at the row's end, the words taking the rest.
//! - **Folded,** below its least width ([`FieldsRow::least_width`]), the widest field's at
//!   either end of its range or the value it [`RowField::fits`], with its decimals and
//!   sign, for each field, and its words where it is labelled: one labelled row per
//!   field, the line's own words not drawn, its name at the start, cut at its end where
//!   it is longer than the room, and its field at the end, `value_column` wide, its unit
//!   after it, and no separator; the fields end together, whatever their units' widths, a
//!   field with no unit leaving the room the widest takes. The fold follows the row's
//!   width alone, never the values, so typing never folds it.
//! - **A field's tooltip** is its own (`RowField::tip`). A disabled field, one whose
//!   setting `--conf` gives, takes no typing, and its reason is its tooltip and its
//!   description to screen readers. A field whose value last typed the caller refused
//!   (`RowField::refused`) draws its number in `error`, the refusal first in its tooltip.
//! - **A field that takes a value above a bound only** (`RowField::above`) refuses what is
//!   typed at or below it: its number is in `error` while it is typed, the reason first in
//!   its tooltip and its description, and leaving the field puts the value it held back.
//!   One holding a value the caller says to replace (`RowField::warning`) draws its number
//!   in `warning`, its words first in its tooltip, after a refusal's. A field that is
//!   `trimmed` writes its decimals as the most it shows: 5.6 and 8, not 5.60 and 8.00.
//! - **A field with a list of values** (`RowField::list`) draws ⌄ at its end and offers the
//!   values from it or from Alt+↓ with the focus in the field, as the popup service's
//!   dropdown ([`crate::popup::Request::dropdown`]) hung from the field, the value it holds
//!   checked: typing filters it, the arrows move, Enter or a press chooses and Esc closes
//!   with nothing chosen. A value chosen is reported as the number typed is, by its field's
//!   place. The room for ⌄ is kept whether or not the list has entries, so the fold never
//!   follows them; with none, no ⌄ is drawn and Alt+↓ does nothing. A disabled field offers
//!   none.
//! - **To screen readers** the row is a group named by its words, folded or not, each
//!   field named by its own name with its unit, "Width, in px". Tab goes left to right,
//!   then top to bottom when folded.

use std::ops::RangeInclusive;

use egui::{Align, FontId, Id, Key, Label, Layout, Modifiers, Response, RichText, Ui, vec2};

use super::{Chevron, ValueField, field_inset};
use crate::Tip as _;
use crate::popup::{self, Answer, Item, Request};
use crate::{Theme, theme};

/// One field of a fields row: what it shows, the words round it, and whether it takes
/// typing.
pub struct RowField<'a> {
    name: &'a str,
    value: f64,
    range: RangeInclusive<f64>,
    decimals: usize,
    before: Option<&'a str>,
    unit: Option<&'a str>,
    disabled: Option<&'a str>,
    tip: Option<&'a str>,
    refused: Option<&'a str>,
    fits: Option<f64>,
    above: Option<(f64, &'a str)>,
    warning: Option<&'a str>,
    trimmed: bool,
    /// The values it offers, each with the words that list it; `None` for a field that
    /// offers no list, which keeps no room for ⌄.
    list: Option<&'a [(f64, String)]>,
}

impl<'a> RowField<'a> {
    /// `name` is the field's full name, translated, and its folded row's label; `value`
    /// is within `range`.
    pub fn new(name: &'a str, value: f64, range: RangeInclusive<f64>) -> Self {
        RowField {
            name,
            value,
            range,
            decimals: 0,
            before: None,
            unit: None,
            disabled: None,
            tip: None,
            refused: None,
            fits: None,
            above: None,
            warning: None,
            trimmed: false,
            list: None,
        }
    }

    /// The decimals it shows.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// Drawn before it on one line, after the field before: "×", "@".
    pub fn before(mut self, text: &'a str) -> Self {
        self.before = Some(text);
        self
    }

    /// Its unit, translated: in its name to screen readers, and drawn after it.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = Some(unit);
        self
    }

    /// Drawn disabled, taking no typing, `why` its tooltip and its description.
    pub fn disabled(mut self, why: &'a str) -> Self {
        self.disabled = Some(why);
        self
    }

    /// Its tooltip while it takes typing; a disabled field's is its reason.
    pub fn tip(mut self, text: &'a str) -> Self {
        self.tip = Some(text);
        self
    }

    /// Drawn in its error state, `why`, the caller's refusal of the value last typed in
    /// it, first in its tooltip, as a typed choice's refusal is.
    pub fn refused(mut self, why: &'a str) -> Self {
        self.refused = Some(why);
        self
    }

    /// Sized for `value` rather than its range's ends, as a field whose range reaches far
    /// past what it shows, so a value it cannot take reaches the caller.
    pub fn fits(mut self, value: f64) -> Self {
        self.fits = Some(value);
        self
    }

    /// Takes only a value above `bound`: a number typed at or below it is refused, not
    /// set, the field drawn in its error state while it is typed, `why` first in its
    /// tooltip and its description, and the value it held put back when the focus leaves
    /// ([`ValueField::above`]). A value it holds is not refused: it may be 0, drawn in its
    /// warning state ([`RowField::warning`]).
    pub fn above(mut self, bound: f64, why: &'a str) -> Self {
        self.above = Some((bound, why));
        self
    }

    /// Drawn in its warning state, its number in `warning`, `why` first in its tooltip, after
    /// a refusal's, and its description to screen readers: it holds a value the person is
    /// to replace, as a focal length the photo records none of, 0.
    pub fn warning(mut self, why: &'a str) -> Self {
        self.warning = Some(why);
        self
    }

    /// Its decimals are the most it shows, the zeros after the last digit dropped
    /// ([`ValueField::trimmed`]).
    pub fn trimmed(mut self) -> Self {
        self.trimmed = true;
        self
    }

    /// Offers `entries`, each a value and the translated words that list it, from ⌄ and
    /// Alt+↓: the value it holds is checked where an entry is, to its decimals. Empty, it
    /// has no values to offer for now, and only keeps the room for ⌄.
    pub fn list(mut self, entries: &'a [(f64, String)]) -> Self {
        self.list = Some(entries);
        self
    }

    /// The width it needs: for the value it [`RowField::fits`], else the widest of its
    /// range's ends, with its decimals and sign.
    fn least_width(&self, ui: &Ui, id: Id) -> f32 {
        let ends = [*self.range.start(), *self.range.end()];
        (self.fits.map_or(ends, |value| [value; 2]).into_iter())
            .map(|value| self.field_of(id, value).width(ui))
            .fold(0.0, f32::max)
    }

    /// Its value field, the id `id`'s, its ⌄ as `chevron` says where it offers a list.
    fn field(&self, id: Id, chevron: Chevron) -> ValueField<'a> {
        let mut field = self.field_of(id, self.value).number_only();
        if self.list.is_some() {
            field = field.chevron(chevron);
        }
        if self.refused.is_some() {
            field = field.refused();
        }
        if self.warning.is_some() {
            field = field.warned();
        }
        if let Some((bound, _)) = self.above {
            field = field.above(bound);
        }
        match self.unit {
            Some(unit) => field.unit(unit),
            None => field,
        }
    }

    /// A field of the value `value` as it is written, the id `id`'s.
    fn field_of(&self, id: Id, value: f64) -> ValueField<'a> {
        let mut field =
            ValueField::new(id, self.name, value, self.range.clone()).decimals(self.decimals);
        if self.trimmed {
            field = field.trimmed();
        }
        // The room for ⌄, so what it is drawn as never changes the width.
        if self.list.is_some() {
            field = field.chevron(Chevron::Reserved);
        }
        field
    }

    /// Draws its field filling `ui`'s width, the id `id`'s; returns the value typed or
    /// chosen from its list.
    fn show(&self, ui: &mut Ui, id: Id) -> Option<f64> {
        let Some(why) = self.disabled else {
            let list_id = id.with("list");
            let entries = self.list.unwrap_or_default();
            // Alt+↓ in the field opens its list: taken before the field sees it.
            let alt_down = !entries.is_empty()
                && ui.memory(|m| m.has_focus(id))
                && ui.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowDown));
            let chevron = if entries.is_empty() {
                Chevron::Reserved
            } else if popup::is_open(ui.ctx(), list_id) {
                Chevron::Open
            } else {
                Chevron::Closed
            };
            let field = self.field(id, chevron);
            let refusing = field.refusing(ui.ctx());
            let (response, mut typed, pressed) = field.show_listing(ui);
            if (pressed || alt_down) && !entries.is_empty() {
                if popup::is_open(ui.ctx(), list_id) {
                    popup::close(ui.ctx(), list_id);
                } else {
                    let request = self.dropdown(response.rect, entries);
                    popup::open(ui.ctx(), list_id, request.opened_by(id));
                }
            }
            // Drawn and answered in the frame it opens in, where the app does not draw it
            // before the row.
            if popup::is_open(ui.ctx(), list_id) {
                popup::show(ui.ctx());
            }
            if let Some(Answer::Chosen(chosen)) = popup::answer(ui.ctx(), list_id)
                && let Some((value, _)) =
                    chosen.parse::<usize>().ok().and_then(|at| entries.get(at))
            {
                typed = Some(*value);
            }
            // The refusal of what is typed, then the caller's, then the warning.
            let reason = self.above.filter(|_| refusing).map(|(_, why)| why);
            let said: Vec<&str> = [reason, self.refused, self.warning]
                .into_iter()
                .flatten()
                .collect();
            if let Some(first) = said.first() {
                let first = (*first).to_owned();
                (response.ctx).accesskit_node_builder(response.id, |node| {
                    node.set_description(first);
                });
            }
            let tip: Vec<&str> = said.into_iter().chain(self.tip).collect();
            if !tip.is_empty() {
                drop(response.tip(tip.join("\n")));
            }
            return typed;
        };
        ui.add_enabled_ui(false, |ui| {
            let (response, _) = self.field(id, Chevron::Reserved).show(ui);
            described(response, why);
        });
        None
    }

    /// Its list as a dropdown hung from `rect`, each entry an item by its place, the one
    /// that is the value it holds checked, to its decimals.
    fn dropdown(&self, rect: egui::Rect, entries: &[(f64, String)]) -> Request {
        let scale = 10f64.powi(i32::from(u8::try_from(self.decimals).unwrap_or(u8::MAX)));
        let held = (self.value * scale).round();
        let items = (entries.iter().enumerate())
            .map(|(at, (value, words))| {
                let same = (value * scale).round() == held;
                Item::new(at.to_string(), words.as_str()).radio(same)
            })
            .collect();
        Request::dropdown(rect, self.name, items)
    }
}

/// A disabled field's reason, its tooltip and what screen readers hear of it.
fn described(response: Response, why: &str) {
    (response.ctx).accesskit_node_builder(response.id, |node| node.set_description(why));
    drop(response.disabled_tip(why));
}

pub struct FieldsRow<'a> {
    id: Id,
    name: &'a str,
    fields: &'a [RowField<'a>],
    labelled: bool,
}

impl<'a> FieldsRow<'a> {
    /// `id` must be stable across frames; `name` is the row's words, translated, the
    /// group's name to screen readers.
    pub fn new(id: Id, name: &'a str, fields: &'a [RowField<'a>]) -> Self {
        FieldsRow {
            id,
            name,
            fields,
            labelled: false,
        }
    }

    /// Draws its words at its start on one line, as a row's label, the fields sharing what
    /// is left; folded, each field's row carries its own name alone.
    pub fn labelled(mut self) -> Self {
        self.labelled = true;
        self
    }

    /// The width it needs on one line: as many times as it has fields, since they share
    /// the line alike, the widest a field needs at either end of its range, or for the value
    /// it [`RowField::fits`], with its decimals and sign, "100000" for Export's width
    /// ([`ValueField::width`]), with the separators, units and gaps, its words where it is
    /// labelled, and the inset after the last. Narrower, it folds.
    pub fn least_width(&self, ui: &Ui) -> f32 {
        let t = theme(ui.ctx());
        self.widest(ui) * self.fields.len() as f32 + self.fixed(ui, &t) + field_inset(&t)
    }

    /// The widest a field needs ([`RowField::least_width`]).
    fn widest(&self, ui: &Ui) -> f32 {
        (self.fields.iter())
            .map(|field| field.least_width(ui, self.id))
            .fold(0.0, f32::max)
    }

    /// Draws it, on one line or folded as its width decides; returns the field typed in,
    /// by its place, and the value set.
    pub fn show(self, ui: &mut Ui) -> Option<(usize, f64)> {
        let t = theme(ui.ctx());
        let folded = ui.available_width() < self.least_width(ui);
        let mut typed = None;
        let scope = ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.s;
            ui.set_min_height(t.sizes.panel_line);
            if folded {
                self.folded(ui, &t, &mut typed);
            } else {
                self.line(ui, &t, &mut typed);
            }
            // The row is a group named by its words, the fields inside it.
            let at = ui.min_rect();
            let name = self.name.to_owned();
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(egui::accesskit::Role::Group);
                node.set_label(name);
                node.set_bounds(egui::accesskit::Rect {
                    x0: f64::from(at.left()),
                    y0: f64::from(at.top()),
                    x1: f64::from(at.right()),
                    y1: f64::from(at.bottom()),
                });
            });
        });
        drop(scope);
        typed
    }

    /// The fields on one line, sharing what the words and the gaps leave.
    fn line(&self, ui: &mut Ui, t: &Theme, typed: &mut Option<(usize, f64)>) {
        ui.horizontal(|ui| {
            ui.set_min_height(t.sizes.panel_line);
            if self.labelled {
                let label = RichText::new(self.name)
                    .size(t.text.body)
                    .color(self.ink(t));
                ui.add(Label::new(label).selectable(false));
            }
            let room = ui.available_width() - field_inset(t) - self.fields_fixed(ui, t);
            let shared = (room / self.fields.len() as f32).floor().max(8.0);
            // Labelled, the fields are as wide as the widest needs, at the row's end.
            let each = if self.labelled {
                let each = self.widest(ui).min(shared);
                let rest = room - each * self.fields.len() as f32;
                ui.add_space(rest.max(0.0));
                each
            } else {
                shared
            };
            for (at, field) in self.fields.iter().enumerate() {
                if let Some(before) = field.before {
                    small(ui, t, before);
                }
                ui.allocate_ui(vec2(each, t.sizes.field), |ui| {
                    if let Some(value) = field.show(ui, self.id.with(at)) {
                        *typed = Some((at, value));
                    }
                });
                if let Some(unit) = self.unit_after(at) {
                    small(ui, t, unit);
                }
            }
        });
    }

    /// One labelled row per field, its unit after it and no separator.
    fn folded(&self, ui: &mut Ui, t: &Theme, typed: &mut Option<(usize, f64)>) {
        // The fields end together, a field with no unit leaving the room the widest unit
        // takes, as one with a shorter unit does.
        let units = (self.fields.iter())
            .filter_map(|field| field.unit)
            .map(|unit| wide(ui, t, unit))
            .fold(None, |most: Option<f32>, unit| {
                Some(most.map_or(unit, |m| m.max(unit)))
            });
        for (at, field) in self.fields.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.set_min_height(t.sizes.panel_line);
                let colour = ink(t, field.disabled.is_some());
                // The field's box ends with the row, or its unit's ink 5 points short of it;
                // the label takes the rest, cut at its end where it is longer.
                let unit = units.map_or(0.0, |unit| unit + t.spacing.s + field_inset(t));
                let width = t.sizes.value_column;
                let room = (ui.available_width() - width - unit - t.spacing.s).max(0.0);
                let layout = Layout::left_to_right(Align::Center);
                ui.allocate_ui_with_layout(vec2(room, t.sizes.panel_line), layout, |ui| {
                    ui.set_width(room);
                    let label = RichText::new(field.name).size(t.text.body).color(colour);
                    ui.add(Label::new(label).truncate());
                });
                ui.allocate_ui(vec2(width, t.sizes.field), |ui| {
                    if let Some(value) = field.show(ui, self.id.with(at)) {
                        *typed = Some((at, value));
                    }
                });
                if let Some(unit) = field.unit {
                    small(ui, t, unit);
                }
            });
        }
    }

    /// The unit drawn after the field at `at` on one line: its own, unless the next
    /// field shares it, which draws it after both.
    fn unit_after(&self, at: usize) -> Option<&'a str> {
        let unit = self.fields[at].unit?;
        let next = self.fields.get(at + 1).and_then(|next| next.unit);
        (next != Some(unit)).then_some(unit)
    }

    /// Its words' colour: disabled while every field is.
    fn ink(&self, t: &Theme) -> egui::Color32 {
        ink(t, self.fields.iter().all(|field| field.disabled.is_some()))
    }

    /// What the words and the gaps between the parts take on one line, its own words
    /// and their gap included where it is labelled.
    fn fixed(&self, ui: &Ui, t: &Theme) -> f32 {
        let label = if self.labelled {
            let font = FontId::proportional(t.text.body);
            let drawn = ui
                .painter()
                .layout_no_wrap(self.name.to_owned(), font, t.colors.text);
            drawn.size().x + t.spacing.s
        } else {
            0.0
        };
        label + self.fields_fixed(ui, t)
    }

    /// What the separators, units and the gaps between the fields' parts take on one line.
    fn fields_fixed(&self, ui: &Ui, t: &Theme) -> f32 {
        let mut words: Vec<&str> = Vec::new();
        for (at, field) in self.fields.iter().enumerate() {
            words.extend(field.before);
            words.extend(self.unit_after(at));
        }
        let parts = self.fields.len() + words.len();
        let drawn: f32 = words.iter().map(|text| wide(ui, t, text)).sum();
        drawn + (parts.saturating_sub(1)) as f32 * t.spacing.s
    }
}

/// A label's colour, `text_disabled` for a disabled one.
fn ink(t: &Theme, disabled: bool) -> egui::Color32 {
    if disabled {
        t.colors.text_disabled
    } else {
        t.colors.text
    }
}

/// How wide `text` is in the small text.
fn wide(ui: &Ui, t: &Theme, text: &str) -> f32 {
    let font = FontId::proportional(t.text.small);
    (ui.painter())
        .layout_no_wrap(text.to_owned(), font, t.colors.text_secondary)
        .size()
        .x
}

/// `text` in the small text in `text_secondary`, a separator or a unit.
fn small(ui: &mut Ui, t: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .size(t.text.small)
            .color(t.colors.text_secondary),
    );
}
