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

//! A collapsible group (decision 29): darktable's collapsible section, a row inside a
//! tool that shows or hides the controls under it (`docs/gui.md`, Tool panels from
//! definitions).
//!
//! - Its row is darktable's form, not a section header's: the title in a plain group's
//!   type ([`PlainGroup`]), a `divider` hairline from just after it to a chevron at the row's end, on the
//!   value fields' end edge, pointing to the end while closed and down while open. While
//!   closed, a dot after the title says controls in it are set, as the caller counts them.
//! - The whole row is the target and one focus stop, with the hover band across it under
//!   the pointer and the focus ring after a key; Enter or Space toggles it. A closed
//!   group's rows are not drawn, so Tab passes them by.
//! - To screen readers it is a button with its open state, named by the title and
//!   described as "N set" while N controls in it are set. While it is open, its rows are
//!   the children of a group named by the title.
//! - Whether it is open is the caller's, kept in settings, never in the edit: the group
//!   reports a toggle and keeps nothing.
//! - The row is a panel line (`sizes.panel_line`, 26 points) with 4 points above it, none
//!   where it is the first row of its container, a tool's body, a tab or a group
//!   ([`CollapsibleGroup::first`], decision 100), and while the group is open 4 points follow
//!   its last row.
//! - A group with nothing behind it yet, AgX's Show curve before its graph, is drawn
//!   disabled, as a tab with no rows is ([`CollapsibleGroup::disabled`]): its title and
//!   chevron dimmed, closed whatever the caller keeps, its tooltip saying it is to come,
//!   reporting no toggle, and to screen readers a disabled button.
//! - An options group, a tool's own settings (decision 100), carries a mark
//!   before its title ([`CollapsibleGroup::options`]): at the header's icon buttons' size,
//!   3 points from it, in the title's colour, part of the row, so a press on it opens or
//!   closes the group as a press on the title does. To screen readers the button is named
//!   "title, options" and a tooltip starts "Options: ".
//! - A tooltip on its title, as the Metadata tool's name the standard each group follows
//!   ([`CollapsibleGroup::tip`], decision 110), which screen readers hear as the description
//!   of its rows' group.
//! - A warning button before the chevron, for a problem that covers the whole group, as the
//!   Metadata tool's view-only photos among those selected (decision 110, a small extension
//!   of decision 100): in `warning`, its name its tooltip, its menu the caller's
//!   ([`CollapsibleGroup::end_warning`], [`CollapsibleGroup::show_with`]). It is a focus stop
//!   of its own after the row's, and a click on it opens its menu, never the group.
//! - Buttons at the header's right end, before the chevron and after the warning button, as
//!   a line's end items are ([`CollapsibleGroup::ends`], decisions 100 and 107): a wand that
//!   fits the group's options to the photo, an eye that shows what they act on. Each is an
//!   [`EndItem`] drawn as a line draws it, a button of its own with its own focus stop,
//!   accessible name and tooltip, after the row's in Tab order; a press on one is reported
//!   as [`GroupOutput::end`] and never opens or closes the group, as one on the warning
//!   button's does not, even a disabled one's.
//! - A summary after the title while closed, in the small text and `text_secondary`, as
//!   the Import tool's Source says "Card: EOS_DIGITAL" ([`CollapsibleGroup::summary`]): cut
//!   at its end before the hairline's shortest, and to screen readers part of its
//!   description.
//!
//! [`PlainGroup`]: super::PlainGroup

use egui::{Align, Layout, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2};

use super::group::{described_group, group_label_text};
use super::line_row::{EndAction, EndItem, end_width, show_end};
use super::{focus_ring, pull_down};
use crate::Tip as _;
use crate::i18n::Args;
use crate::popup::Entry;
use crate::touch;
use crate::{Icon, theme, translator};

/// The dot after the title of a closed group with controls set.
const DOT_RADIUS: f32 = 2.5;

/// The space between an options group's mark and its title.
const MARK_GAP: f32 = 3.0;

pub struct CollapsibleGroup<'a> {
    title: &'a str,
    open: bool,
    set: usize,
    /// The tooltip of a group with nothing behind it yet, drawn disabled.
    disabled: Option<&'a str>,
    first: bool,
    /// Its title's tooltip, where it has one.
    tip: Option<&'a str>,
    /// The warning button before the chevron: its name and its menu.
    warning: Option<(&'a str, Vec<Entry>)>,
    /// What it says after its title while closed.
    summary: Option<&'a str>,
    /// Whether it is an options group, which draws a mark before its title.
    options: bool,
    /// The buttons at the header's right end.
    ends: Vec<EndItem<'a>>,
}

/// What a frame of the group did.
#[derive(Debug, Default)]
pub struct GroupOutput {
    /// The user opened or closed it.
    pub toggled: bool,
    /// The item chosen this frame in its warning button's menu.
    pub chosen: Option<String>,
    /// The end item pressed this frame: its index among [`CollapsibleGroup::ends`] and how
    /// it reports it.
    pub end: Option<(usize, EndAction)>,
}

impl<'a> CollapsibleGroup<'a> {
    /// `title` is translated: darktable's label for the section. `open` is the caller's.
    pub fn new(title: &'a str, open: bool) -> Self {
        CollapsibleGroup {
            title,
            open,
            set: 0,
            disabled: None,
            first: false,
            tip: None,
            warning: None,
            summary: None,
            options: false,
            ends: Vec::new(),
        }
    }

    /// Buttons at the header's right end, left to right, before the chevron and after the
    /// warning button (decisions 100 and 107): each its own button with its tooltip, never
    /// opening or closing the group. The item pressed comes back as [`GroupOutput::end`]. A
    /// group drawn disabled draws none.
    pub fn ends(mut self, items: Vec<EndItem<'a>>) -> Self {
        self.ends = items;
        self
    }

    /// Marks the group as an options group when `on` (decision 100): the mark before its
    /// title, "options" said after its name and "Options:" before its tooltip. Nothing else
    /// of the row changes.
    pub fn options(mut self, on: bool) -> Self {
        self.options = on;
        self
    }

    /// What it says after its title while closed, translated, as the Import tool's Source
    /// says "Card: EOS_DIGITAL"; none for nothing.
    pub fn summary(mut self, summary: Option<&'a str>) -> Self {
        self.summary = summary.filter(|summary| !summary.is_empty());
        self
    }

    /// A warning button before the chevron, named `name`, translated, its tooltip and what
    /// screen readers call it, opening `menu`, whose item chosen comes back as
    /// [`GroupOutput::chosen`]: a problem that covers the whole group, as the Metadata
    /// tool's "3 of 12 photos are view-only and keep their fields".
    pub fn end_warning(mut self, name: &'a str, menu: Vec<Entry>) -> Self {
        self.warning = Some((name, menu));
        self
    }

    /// Its title's tooltip, `tip`, translated, as the Metadata tool's name the standard each
    /// group follows (decision 110): before the "to come" of a disabled group, and to screen
    /// readers the description of its rows' group.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = Some(tip);
        self
    }

    /// Whether the group is the first row its container draws, a tool's body, a tab or a
    /// group: then no space comes above it (decision 100). The container says so, never
    /// the tool.
    pub fn first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }

    /// Draws the group disabled, with nothing behind it yet: dimmed, closed, `tip` its
    /// tooltip, as a tab with no rows says it is to come.
    pub fn disabled(mut self, tip: &'a str) -> Self {
        self.disabled = Some(tip);
        self
    }

    /// How many of its controls are set, off their defaults for the photo, as the caller
    /// reads them from the mirror: a dot after the title while closed, and "N set" to
    /// screen readers.
    pub fn set(mut self, controls: usize) -> Self {
        self.set = controls;
        self
    }

    /// Draws the group's row and, while it is open, `rows` under it, at the usual inset
    /// and with their usual spacing. Returns true when the user opened or closed it this
    /// frame; the caller keeps the new state.
    pub fn show(self, ui: &mut Ui, rows: impl FnOnce(&mut Ui)) -> bool {
        self.show_with(ui, rows).toggled
    }

    /// [`Self::show`], with the item chosen in its warning button's menu.
    pub fn show_with(mut self, ui: &mut Ui, rows: impl FnOnce(&mut Ui)) -> GroupOutput {
        let t = theme(ui.ctx());
        let warning = self.warning.take();
        let id = ui.make_persistent_id(("collapsible group", self.title));
        let enabled = self.disabled.is_none();
        let ends = std::mem::take(&mut self.ends);
        let ends = if enabled { ends } else { Vec::new() };
        let open = self.open && enabled;
        if !self.first {
            ui.add_space(t.spacing.xs);
        }
        let (row, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), t.sizes.panel_line),
            Sense::hover(),
        );
        let places = Places::of(
            ui,
            row,
            (!ends.is_empty()).then(|| end_width(ui, &ends)),
            warning.is_some(),
        );
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(row, id, sense);
        touch::disabled(&response, !enabled);

        let title = self.title;
        let name = self.options.then(|| {
            let mut args = Args::new();
            args.set("title", title);
            translator(ui.ctx()).text_with("group-options-name", Some(&args))
        });
        let name = name.as_deref().unwrap_or(title);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        let set = (self.set > 0).then(|| {
            let mut args = Args::new();
            args.set("count", self.set);
            translator(ui.ctx()).text_with("collapsible-group-set", Some(&args))
        });
        let summary = self.summary.filter(|_| !open);
        let described: Vec<&str> = [summary, set.as_deref()].into_iter().flatten().collect();
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_expanded(open);
            if !described.is_empty() {
                node.set_description(described.join(", "));
            }
        });

        if ui.is_rect_visible(row) {
            let painter = ui.painter();
            let band = row.expand2(vec2(t.spacing.xs, 0.0));
            if response.hovered() && enabled {
                painter.rect_filled(band, t.shape.radius, t.colors.hover);
            }
            let colour = if enabled {
                t.colors.text_secondary
            } else {
                t.colors.text_disabled
            };
            let middle = row.center().y;
            let gap = t.spacing.s;
            // At the row's end, its box on the value fields' end edge.
            let side = Icon::ChevronEnd.size();
            let chevron =
                Rect::from_center_size(pos2(row.right() - side / 2.0, middle), vec2(side, side));
            // The hairline ends before the warning button and the end items, where it has
            // them, which sit left of the chevron.
            let end = places.limit;
            let dot = !open && self.set > 0;
            let dot_room = if dot { 2.0 * DOT_RADIUS + gap } else { 0.0 };
            // An options group's mark, at its icon's size, then 3 points.
            let mark = self.options.then(|| Icon::OptionsGroup.size());
            let start = row.left() + mark.map_or(0.0, |side| side + MARK_GAP);
            // The title takes what the shortest hairline, the dot and the gaps leave.
            let room = end - gap - t.spacing.l - gap - dot_room - start;
            let galley = painter.layout_job(group_label_text(&t, title, room.max(0.0), colour));
            let mut x = start + galley.size().x + gap;
            if let Some(side) = mark {
                let at =
                    Rect::from_center_size(pos2(row.left() + side / 2.0, middle), vec2(side, side));
                Icon::OptionsGroup.paint(painter, at, colour);
            }
            painter.galley(pos2(start, middle - galley.size().y / 2.0), galley, colour);
            if dot {
                painter.circle_filled(pos2(x + DOT_RADIUS, middle), DOT_RADIUS, t.colors.text);
                x += 2.0 * DOT_RADIUS + gap;
            }
            // The summary, cut before the hairline's shortest.
            if let Some(summary) = summary {
                let room = end - gap - t.spacing.l - x;
                let font = egui::FontId::proportional(t.text.small);
                let shade = if enabled {
                    t.colors.text_secondary
                } else {
                    colour
                };
                let job = super::truncated(summary, font, room.max(0.0), shade);
                let galley = painter.layout_job(job);
                let width = galley.size().x;
                painter.galley(pos2(x, middle - galley.size().y / 2.0), galley, shade);
                x += width + gap;
            }
            painter.hline(
                x..=end - gap,
                painter.round_to_pixel_center(middle),
                Stroke::new(t.shape.hairline, t.colors.divider),
            );
            let icon = if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronEnd
            };
            icon.paint(painter, chevron, colour);
            if response.has_focus() {
                focus_ring(painter, band, &t);
            }
        }

        let tip = match (self.disabled, self.tip) {
            (Some(later), Some(tip)) => Some(format!("{tip}\n{later}")),
            (Some(tip), None) | (None, Some(tip)) => Some(tip.to_owned()),
            (None, None) => None,
        };
        if let Some(tip) = tip {
            // An options group's tooltip starts with the word that names its kind.
            let tip = match self.options {
                true => {
                    let mut args = Args::new();
                    args.set("tip", tip);
                    translator(ui.ctx()).text_with("group-options-tip", Some(&args))
                }
                false => tip,
            };
            // The row senses hover only, so its tooltip is a live one.
            drop(response.clone().tip(tip));
        }
        // Before the chevron, over the row, so a click on it opens its menu alone.
        let chosen = warning.and_then(|(name, menu)| {
            let button = places.warning?;
            warning_button(ui, id, button, name, menu)
        });
        // Then the end items, in reading and Tab order, each a button of its own.
        let end = places.show_ends(ui, ends);
        if open {
            described_group(ui, ("collapsible group rows", title), title, self.tip, rows);
            // The group's end shows: 4 points after its last row while it is open.
            ui.add_space(t.spacing.xs);
        }
        GroupOutput {
            toggled: enabled && response.clicked() && !places.pressed_on_ends(&response),
            chosen,
            end,
        }
    }
}

/// Where a header's buttons sit, right to left from its chevron, `spacing.s` apart: its end
/// items, then the warning button, and the x the title, summary and hairline must end before.
struct Places {
    ends: Option<Rect>,
    warning: Option<Rect>,
    limit: f32,
}

impl Places {
    /// The places in `row`, for end items `ends` wide and a warning button when `warning`.
    fn of(ui: &Ui, row: Rect, ends: Option<f32>, warning: bool) -> Self {
        let t = theme(ui.ctx());
        let one = t.sizes.target_of(t.sizes.field);
        let mut left = row.right() - Icon::ChevronEnd.size();
        let mut place = |width: f32| {
            left -= t.spacing.s + width;
            Rect::from_min_size(pos2(left, row.center().y - one / 2.0), vec2(width, one))
        };
        let ends = ends.map(&mut place);
        let warning = warning.then(|| place(one));
        Places {
            ends,
            warning,
            limit: left,
        }
    }

    /// Draws `items` in their place, if it has one; the one pressed.
    fn show_ends(&self, ui: &mut Ui, items: Vec<EndItem>) -> Option<(usize, EndAction)> {
        let at = self.ends?;
        let layout = Layout::left_to_right(Align::Center);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(at).layout(layout));
        show_end(&mut inside, items, true)
    }

    /// Whether the press that clicked `row` landed on the end items' place: a press on a
    /// disabled end item lands on the row under it, which it must not open.
    fn pressed_on_ends(&self, row: &egui::Response) -> bool {
        let pointer = row.interact_pointer_pos();
        pointer
            .zip(self.ends)
            .is_some_and(|(at, ends)| ends.contains(at))
    }
}

/// The warning button of the group `id` in `button`, named `name`, opening `menu`; the item
/// chosen in it.
fn warning_button(
    ui: &mut Ui,
    id: egui::Id,
    button: Rect,
    name: &str,
    menu: Vec<Entry>,
) -> Option<String> {
    let t = theme(ui.ctx());
    let response = ui.interact(button, id.with("warning"), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(button, t.shape.radius_small, t.colors.hover);
    }
    let response = response.tip(name);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let side = vec2(t.sizes.icon, t.sizes.icon);
    let at = Rect::from_center_size(button.center(), side);
    Icon::Warning.paint(ui.painter(), at, t.colors.warning);
    if response.has_focus() {
        focus_ring(ui.painter(), button, &t);
    }
    pull_down(ui, &response, name, || menu)
}
