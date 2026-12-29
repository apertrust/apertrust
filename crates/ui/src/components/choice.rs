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

//! The dropdown row, always one line (`docs/gui.md`, How the rows are laid out), in one of
//! two styles (decision 42, `docs/gui.md`, Choice rows: two styles). Either way the label
//! is at the start, the row's quad just before the option and its end items after it, at
//! the row's end, with a point of the row over and under them. End items are controls of
//! their own: the list's plate, its target, band and focus ring, ends a group's gap
//! (`spacing.m`) before them, as a toggle row's does, and the option at the plate's end.
//!
//! - **Boxed**, the default, everywhere but tool panels: the box at the end, its end edge
//!   on the value fields', a field high and styled as a value field, its text followed by
//!   ⌄. It is as wide as its widest option and never narrower than a value field, so a
//!   choice never changes it.
//! - **Blended**, darktable's combobox, in tool panels: no box, the option right-aligned
//!   in the small text and followed by ⌄ in the secondary text, whose stroke ends where
//!   slider values end, and the focus ring round the whole row. Its place is as wide as
//!   its widest option, with no minimum, so a choice never changes it either.
//! - A row given a mark has the kept marker after its label, as a slider row's: ● while
//!   kept, ○ under the pointer or focus, and a click keeps or releases it. Its place is the
//!   row's whether kept or not, so keeping moves nothing. Where it is drawn its target
//!   starts, at least a target each way ([`crate::theme::Sizes::target_of`]), before the quad.
//! - The whole row opens the list, the label, the gap and the option but not the marker or
//!   the quad, and a neutral band runs across it under the pointer, a Blended row's under
//!   its marker and quad too. The list opens under the option, its end edge on the
//!   option's.
//! - It is a combo box to screen readers, named by the control's full name, the chosen
//!   option its value, and a focus stop before its marker and quad. Space, Enter or ↓
//!   opens the list.
//! - A row given a [`Wheel`] takes the scroll wheel as darktable's combobox does
//!   (`_combobox_next_sensitive`): a notch down the next option that can be chosen, up the
//!   one before, stopping at the ends, whatever modifier is held beyond the one the wheel
//!   needs, and the focus with it ([`super::wheel`]); not while the list is open.
//! - The list is the popup service's dropdown, [`popup::Kind::Dropdown`] (decision 42),
//!   opened and answered by the row itself, which calls [`popup::show`] while it is open:
//!   under the option, its end edge on the option's, the chosen option checked and
//!   highlighted, with darktable's type-to-filter (`popup/filter.rs`). A click on the row
//!   again closes it.
//! - When the label, a 12-point gap, the marker, the quad and the option at its widest
//!   don't fit, the label and the option share what the gap, the marker and the quad leave
//!   in proportion to their widths, as darktable's combo boxes do, neither below its first
//!   two characters and … ([`super::shrink`]), and each is cut at its end with …. The
//!   widest option decides, so a choice never changes the layout. The
//!   tooltip shows whatever is cut whole, and screen readers hear the whole label and
//!   option.
//! - An option that cannot be chosen, as one darktable lists that its operation does not
//!   port (decision 29), is listed disabled, with a tooltip that says why.
//! - An option chosen that the photo does not list, from another photo's edit (decision
//!   30), is listed last, chosen and disabled, with a tooltip that says so. While it is
//!   chosen, that tooltip is a line of the row's own and describes it to screen readers.
//! - A separator may set the options after it apart, as Settings' CPU after the graphics
//!   cards; the keys and the filter pass over it.
//! - A heading may name the options after it, as darktable's combobox section does the
//!   camera's presets: its words in the caption's size at the list's start, never chosen,
//!   skipped by the keys and the pointer, read as a label by screen readers.
//! - With no option chosen, the row shows a text of its own the list never offers: a
//!   preset row's Custom while its controls hold none of its options (decision 2). It
//!   counts towards the option's width, so the row keeps its layout whether it shows or
//!   not.

use egui::{
    Align, Color32, FontId, Key, Layout, Modifiers, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo,
    pos2, vec2,
};

use super::line_row::{EndAction, EndItem, end_width, show_end};
use super::shrink::{Shrinkable, shares, width_of};
use super::wheel::notches;
use super::{
    IconButton, Mark, Quad, Wheel, dragging_other, field_inset, focus_ring, focus_ring_centred,
    paint_keep_marker, truncated, under_pointer,
};
use crate::Tip as _;
use crate::popup::{self, Answer, Entry, Item, Request};
use crate::touch;
use crate::{Icon, Theme, theme, translator};

/// How a dropdown row looks (decision 42). Not the definitions'
/// `apertrust_tools::ChoiceStyle`, a list or segments: a tool panel draws a list in
/// this row's Blended style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChoiceStyle {
    /// The sunken box at the row's end: the Settings dialog, the other panels and utility
    /// sections, Customise Workspace.
    #[default]
    Boxed,
    /// darktable's combobox, in tool panels: the option at the row's end with no box,
    /// ending where slider values end.
    Blended,
}

/// What the user did to the row this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChoiceAction {
    /// Another option, by its index.
    Set(usize),
    /// Keep the control, or release it: the marker was pressed.
    ToggleKeep,
    /// The quad was pressed.
    Quad,
    /// One of its end items ([`Choice::end`]), by its index, as it reports it.
    End(usize, EndAction),
    /// Text that is no enabled option's words was typed in a list that takes it
    /// ([`Choice::typed`]) and Enter pressed, for the caller to read.
    Typed(String),
    /// An item of the list the caller gave ([`Choice::list_of`]) was chosen, by its id.
    Picked(String),
}

pub struct Choice<'a> {
    label: &'a str,
    name: &'a str,
    promise: Option<&'a str>,
    options: &'a [&'a str],
    selected: Option<usize>,
    /// What the row shows while no option is chosen.
    none_chosen: Option<&'a str>,
    style: ChoiceStyle,
    /// The kept marker's state, on a row that has one.
    mark: Option<Mark>,
    quad: Option<Quad<'a>>,
    enabled: bool,
    /// Options that cannot be chosen, by index, and their tooltip.
    disabled_options: (&'a [usize], &'a str),
    /// Options that cannot be chosen, each with its own reason.
    disabled_reasons: &'a [(usize, &'a str)],
    /// Each option's own tooltip in the list, by index; none for those past its end.
    option_tips: &'a [&'a str],
    /// An option the photo does not list, by index, and what it says of it.
    unlisted: Option<(usize, &'a str)>,
    /// The option the list draws a separator before, by index.
    separator: Option<usize>,
    /// The option the list draws a heading before, by index, and its words.
    heading: Option<(usize, &'a str)>,
    /// What screen readers hear of the row besides its name and value.
    description: Option<&'a str>,
    /// The Boxed box's least width, so boxes in a column share one.
    min_box: f32,
    wheel: Wheel,
    /// Whether its list takes typed text ([`Choice::typed`]).
    typed: bool,
    /// Why the caller refused the text last typed, shown while the row has the focus.
    refused: Option<&'a str>,
    /// Its end items, after the option ([`Choice::end`]).
    end: Vec<EndItem<'a>>,
    /// The list the caller builds as the row opens, in place of one of its options
    /// ([`Choice::list_of`]).
    list_of: Option<ListOf<'a>>,
    /// Whether the list is the caller's, whose items are reported by their ids.
    picks: bool,
    /// Whether the not-kept marker shows at rest ([`Choice::hollow`]).
    hollow: bool,
}

/// What builds a list the caller gives a [`Choice`]: given the option's place, the request
/// to open.
type ListOf<'a> = Box<dyn FnOnce(Rect) -> Request + 'a>;

impl<'a> Choice<'a> {
    /// `label` is the short, translated label; the full name defaults to it. The options
    /// are translated. `selected` is the chosen option's index, or `None` while none is
    /// ([`Choice::none_chosen`]).
    pub fn new(label: &'a str, options: &'a [&'a str], selected: impl Into<Option<usize>>) -> Self {
        Choice {
            label,
            name: label,
            promise: None,
            options,
            selected: selected.into(),
            none_chosen: None,
            style: ChoiceStyle::Boxed,
            mark: None,
            quad: None,
            enabled: true,
            disabled_options: (&[], ""),
            disabled_reasons: &[],
            option_tips: &[],
            unlisted: None,
            separator: None,
            heading: None,
            description: None,
            min_box: 0.0,
            wheel: Wheel::Off,
            typed: false,
            refused: None,
            end: Vec::new(),
            list_of: None,
            picks: false,
            hollow: false,
        }
    }

    /// The control's full name, unique in its tool: what screen readers say, and the
    /// row's id.
    pub fn name(mut self, full: &'a str) -> Self {
        self.name = full;
        self
    }

    /// The control's promise, in the tooltip.
    pub fn promise(mut self, text: &'a str) -> Self {
        self.promise = Some(text);
        self
    }

    /// The row's look: Boxed unless given, Blended in tool panels.
    pub fn style(mut self, style: ChoiceStyle) -> Self {
        self.style = style;
        self
    }

    /// The kept marker after the label, as a slider row's ([`super::SliderRow::mark`]): ●
    /// while kept, ○ under the pointer or focus, a click reporting
    /// [`ChoiceAction::ToggleKeep`]. A row given none has no marker: a preset row, which
    /// stores nothing.
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = Some(mark);
        self
    }

    /// An action just before the option, such as White Balance Mode's picker.
    pub fn quad(mut self, quad: Quad<'a>) -> Self {
        self.quad = Some(quad);
        self
    }

    /// A disabled row is dimmed and ignores input: a control that can change nothing on
    /// the photo.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Options that cannot be chosen, by index: listed disabled, with `tip`, translated,
    /// as their tooltip.
    pub fn disabled_options(mut self, options: &'a [usize], tip: &'a str) -> Self {
        self.disabled_options = (options, tip);
        self
    }

    /// Options that cannot be chosen, by index, each with its own reason, translated, as
    /// its tooltip: listed disabled as [`Self::disabled_options`]' are, which keep theirs
    /// where an option is in both.
    pub fn disabled_reasons(mut self, reasons: &'a [(usize, &'a str)]) -> Self {
        self.disabled_reasons = reasons;
        self
    }

    /// What each option does, translated, by index: its tooltip in the list, as Exposure's
    /// Picker target says what a pick makes of the area for each (decision 88). An option
    /// disabled or unlisted has its reason as its tooltip instead, and one past the end of
    /// `tips` has none.
    pub fn option_tips(mut self, tips: &'a [&'a str]) -> Self {
        self.option_tips = tips;
        self
    }

    /// An option the photo does not list, by index, that an edit from another photo holds
    /// (decision 30): listed disabled with `tip`, translated, as its tooltip, and while it
    /// is chosen, `tip` is a line of the row's tooltip and its description to screen
    /// readers.
    pub fn unlisted(mut self, option: usize, tip: &'a str) -> Self {
        self.unlisted = Some((option, tip));
        self
    }

    /// What the row shows, translated, while no option is chosen: a preset row's Custom.
    /// The list never offers it, and the option's place is as wide as it too, so the row
    /// keeps its layout whether it shows or not.
    /// The Boxed box at least `width` points wide, as wide as the other controls of a
    /// column it shares; it is still as wide as its widest option where that is wider.
    pub fn min_box_width(mut self, width: f32) -> Self {
        self.min_box = width;
        self
    }

    pub fn none_chosen(mut self, text: &'a str) -> Self {
        self.none_chosen = Some(text);
        self
    }

    /// A separator in the list before the option `option`, by index, setting the options
    /// after it apart: Settings' CPU after the graphics cards.
    pub fn separator_before(mut self, option: usize) -> Self {
        self.separator = Some(option);
        self
    }

    /// A heading in the list before the option `option`, by index, over the options after
    /// it, as darktable's combobox section: White Balance's Light puts the camera's
    /// maker and model over the camera's presets. `text` is shown as given. It is never
    /// chosen, the keys and the pointer skip it, and screen readers read it as a label
    /// ([`popup::Entry::Heading`]). One a row; before a separator's option it follows it.
    pub fn heading_before(mut self, option: usize, text: &'a str) -> Self {
        self.heading = Some((option, text));
        self
    }

    /// What screen readers hear of the row besides its name and value, translated: what is
    /// said under a Settings row, heard as the box gets the focus. It takes the place of an
    /// unlisted option's.
    pub fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    /// End items after the option, at the row's end, as a line row's (decision 107):
    /// Crop's Aspect's frame's way up. A press on one is reported as
    /// [`ChoiceAction::End`]. Not with a quad.
    pub fn end(mut self, items: Vec<EndItem<'a>>) -> Self {
        self.end = items;
        self
    }

    /// Its list takes typed text, as darktable's editable combobox: every character typed
    /// but a space before any is kept and filters the options, and Enter with an enabled
    /// option's words, whatever the case, chooses it and with other text answers it
    /// ([`ChoiceAction::Typed`]). `refused`, why
    /// the caller refused the text last typed, draws the row's value in its error state
    /// with the words as its tooltip while the row has the focus, which comes back to it
    /// as the list closes.
    pub fn typed(mut self, refused: Option<&'a str>) -> Self {
        self.typed = true;
        self.refused = refused;
        self
    }

    /// Opens `list` as the row's list, in place of one of its options: the caller builds it
    /// as the row opens, given the option's place, and every item chosen is reported by its
    /// id ([`ChoiceAction::Picked`]). The lens list's, whose entries are those of a long
    /// list the row's options could not hold ([`super::LensList`]).
    pub fn list_of(mut self, list: impl FnOnce(Rect) -> Request + 'a) -> Self {
        self.list_of = Some(Box::new(list));
        self.picks = true;
        self
    }

    /// The marker is drawn hollow, as under the pointer, at rest too: the value is not one
    /// the list holds ([`super::LensList`]). Only a row given a mark has one.
    pub fn hollow(mut self, hollow: bool) -> Self {
        self.hollow = hollow;
        self
    }

    /// Where the row takes the scroll wheel, a notch an option ([`Wheel`]): nowhere unless
    /// given, as in the Settings dialog.
    pub fn wheel(mut self, wheel: Wheel) -> Self {
        self.wheel = wheel;
        self
    }

    /// The option `count` notches of the wheel reach from `from`, up positive and back,
    /// passing over those that cannot be chosen and stopping at the ends, as darktable's
    /// `_combobox_next_sensitive`; from none chosen the first that can be going down and
    /// the last going up. `from` where none can be reached.
    fn stepped(&self, from: Option<usize>, count: i32) -> Option<usize> {
        let n = self.options.len();
        let down = count < 0;
        let mut left = count.unsigned_abs();
        let mut at = from.filter(|i| *i < n);
        let first = match at {
            Some(i) if down => Some(i + 1),
            Some(i) => i.checked_sub(1),
            None if down => Some(0),
            None => n.checked_sub(1),
        };
        let Some(mut cur) = first else {
            return at;
        };
        while left > 0 && cur < n {
            if !self.disabled_now(cur) {
                at = Some(cur);
                left -= 1;
            }
            cur = if down {
                cur + 1
            } else {
                match cur.checked_sub(1) {
                    Some(before) => before,
                    None => break,
                }
            };
        }
        at
    }

    /// The list under `anchor`, each option an item whose id is its index: the chosen one
    /// checked, the others the photo cannot use or the tool does not port disabled, with
    /// their tooltips, the rest with their own where given, and a separator where the row
    /// has one.
    /// Whether option `i` is drawn disabled: unlisted, disabled or given a reason.
    pub(crate) fn disabled_now(&self, i: usize) -> bool {
        self.unlisted.is_some_and(|(unlisted, _)| unlisted == i)
            || self.disabled_options.0.contains(&i)
            || self.disabled_reasons.iter().any(|(at, _)| *at == i)
    }

    pub(crate) fn list(&self, anchor: Rect) -> Request {
        let (disabled, disabled_tip) = self.disabled_options;
        let items = self
            .options
            .iter()
            .enumerate()
            .map(|(i, option)| {
                let item = Item::new(i.to_string(), *option).checked(self.selected == Some(i));
                if let Some((_, tip)) = self.unlisted.filter(|(unlisted, _)| *unlisted == i) {
                    item.enabled(false).tip(tip)
                } else if disabled.contains(&i) {
                    item.enabled(false).tip(disabled_tip)
                } else if let Some((_, why)) = self.disabled_reasons.iter().find(|(at, _)| *at == i)
                {
                    item.enabled(false).tip(*why)
                } else if let Some(tip) = self.option_tips.get(i) {
                    item.tip(*tip)
                } else {
                    item
                }
            })
            .collect();
        let mut request = Request::dropdown(anchor, self.name, items);
        if self.typed {
            request = request.typed();
        }
        // Each goes in before its option's own line, found by its id, so one at an option
        // after the other's keeps its place: at one option, the separator then the heading.
        let place = |request: &Request, option: usize| {
            let id = option.to_string();
            (request.entries.iter())
                .position(|entry| matches!(entry, Entry::Item(item) if item.id == id))
        };
        if let Some(at) = self.separator.and_then(|option| place(&request, option)) {
            request.entries.insert(at, Entry::Separator);
        }
        if let Some((at, text)) = self.heading
            && let Some(at) = place(&request, at)
        {
            request.entries.insert(at, Entry::Heading(text.to_owned()));
        }
        request
    }

    /// How wide its box is in the Boxed style: as wide as its widest option, never narrower
    /// than a value field, as [`super::ValueField::width`] tells a field's. A row of the
    /// Settings dialog lays its box out with it, after the gap the row keeps before it.
    pub fn box_width(&self, ui: &Ui) -> f32 {
        let t = theme(ui.ctx());
        let small = FontId::proportional(t.text.small);
        let widest = self
            .options
            .iter()
            .chain(&self.none_chosen)
            .map(|option| width_of(ui.painter(), option, &small))
            .fold(0.0, f32::max);
        (widest.ceil() + box_padding(&t)).max(t.sizes.value_column)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one widget's drawing and its input, in the order egui needs them"
    )]
    pub fn show(mut self, ui: &mut Ui) -> Option<ChoiceAction> {
        let end = std::mem::take(&mut self.end);
        let t = theme(ui.ctx());
        let id = ui.make_persistent_id(("choice", self.name));
        let (text, secondary) = if self.enabled {
            (t.colors.text, t.colors.text_secondary)
        } else {
            (t.colors.text_disabled, t.colors.text_disabled)
        };
        let small = FontId::proportional(t.text.small);
        let body = FontId::proportional(t.text.body);
        // The widest option, and the most any option keeps when cut, so that whichever is
        // chosen keeps its first two characters.
        let (widest, least) = self
            .options
            .iter()
            .chain(&self.none_chosen)
            .map(|option| Shrinkable::of(ui.painter(), option, &small))
            .fold((0.0_f32, 0.0_f32), |(widest, least), option| {
                (widest.max(option.width), least.max(option.least))
            });
        // The option's place at its widest option: Boxed, the box, never narrower than a
        // value field; Blended, the text and its chevron alone.
        let blended = self.style == ChoiceStyle::Blended;
        let padding = if blended {
            blended_padding(&t)
        } else {
            box_padding(&t)
        };
        let option = widest.ceil() + padding;
        let option = if blended {
            option
        } else {
            option.max(t.sizes.value_column).max(self.min_box)
        };
        let option = Shrinkable {
            width: option,
            least: (least.ceil() + padding).min(option),
        };
        let label_fit = Shrinkable::of(ui.painter(), self.label, &body);
        // A Blended row is a tool panel's one-line row, `panel_line` high; a Boxed one
        // keeps the option with a point of the row over and under it.
        let height = if blended {
            t.sizes.panel_line
        } else {
            t.sizes.field + t.spacing.xxs
        };
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // The end items after the option, or the quad before it.
        let buttons = if !end.is_empty() {
            Buttons::End(end_width(ui, &end))
        } else if self.quad.is_some() {
            Buttons::Quad(t.sizes.target_of(t.sizes.field))
        } else {
            Buttons::None
        };
        let places = Places::across(row, &t, label_fit, option, self.mark.is_some(), buttons);

        // The row opens the list; the marker and the quad, on top of it, do not.
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        // The list's own part of the row: the whole row, or what is left before its end
        // items, which are controls of their own.
        let plate = places.plate;
        let response = ui.interact(plate, id, sense);
        // Text the caller refused draws the value in its error state while the row has the
        // focus ([`Choice::typed`]).
        let refused = self.refused.filter(|_| response.has_focus());
        let value_colour = if refused.is_some() {
            t.colors.error
        } else {
            text
        };
        touch::disabled(&response, !self.enabled);
        let current = match self.selected {
            Some(i) => self.options.get(i).copied(),
            None => self.none_chosen,
        }
        .unwrap_or_default();
        let room = places.option.width() - padding;
        let label_cut = label_fit.width > places.label.width();
        let current_cut = width_of(ui.painter(), current, &small) > room;
        let label =
            ui.painter()
                .layout_job(truncated(self.label, body, places.label.width(), text));
        // The marker follows the label as drawn, cut or not.
        let (marker_at, marker_target) =
            Places::marker(row, &t, places.label.left() + label.size().x);
        if ui.is_rect_visible(plate) {
            let painter = ui.painter();
            // A Blended row's band stays under its marker and quad, as the row's. A Boxed
            // row has none: its box is the control, and hovering it changes nothing.
            let over = response.contains_pointer() && !dragging_other(ui.ctx(), Some(id));
            if self.enabled && blended && over {
                painter.rect_filled(
                    plate.expand2(vec2(t.spacing.xs, 0.0)),
                    t.shape.radius,
                    t.colors.hover,
                );
            }
            painter.galley(
                pos2(
                    places.label.left(),
                    places.label.center().y - label.size().y / 2.0,
                ),
                label,
                text,
            );

            let option = places.option;
            let chosen = painter.layout_job(truncated(current, small, room, value_colour));
            let chevron = Icon::ChevronDown.size();
            if blended {
                // The option ends a gap before ⌄, whose stroke ends where slider values do.
                let end = option.right() - padding;
                painter.galley(
                    pos2(
                        end - chosen.size().x,
                        option.center().y - chosen.size().y / 2.0,
                    ),
                    chosen,
                    value_colour,
                );
                Icon::ChevronDown.paint(
                    painter,
                    Rect::from_min_size(
                        pos2(end + t.spacing.xs, option.center().y - chevron / 2.0),
                        vec2(chevron, chevron),
                    ),
                    secondary,
                );
                // Round the plate, as far out as its band, as a slider row's.
                if response.has_focus() {
                    focus_ring_centred(painter, plate.expand2(vec2(t.spacing.xs, 0.0)), &t);
                }
            } else {
                let colours = (value_colour, secondary);
                paint_box(
                    painter,
                    &t,
                    option,
                    chosen,
                    None,
                    colours,
                    response.has_focus(),
                );
            }
        }
        let name = self.name;
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, self.enabled, name);
            info.current_text_value = Some(current.to_owned());
            info
        });
        // The chosen option the photo does not list, said of the row.
        let unlisted = self
            .unlisted
            .filter(|(option, _)| self.selected == Some(*option))
            .map(|(_, tip)| tip);
        if let Some(said) = self.description.or(unlisted) {
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_description(said));
        }

        let mut action = None;
        // The marker, as a slider row's: a button of its own, after the row in the focus
        // order and over it for the pointer.
        if let Some(mark) = self.mark {
            let tr = translator(ui.ctx());
            let marker = ui.interact(
                marker_target,
                id.with("marker"),
                if self.enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            touch::disabled(&marker, !self.enabled);
            if self.enabled && marker.clicked() {
                action = Some(ChoiceAction::ToggleKeep);
            }
            let kept = mark == Mark::Kept;
            let mut args = crate::i18n::Args::new();
            args.set("control", self.name);
            let keep_name = tr.text_with("marker-keep", Some(&args));
            marker
                .widget_info(|| WidgetInfo::selected(Role::Button, self.enabled, kept, &keep_name));
            if ui.is_rect_visible(marker_at) {
                let near = under_pointer(ui, plate, Some(id))
                    || response.has_focus()
                    || marker.has_focus()
                    || self.hollow;
                let fade = |c: Color32| {
                    if self.enabled {
                        c
                    } else {
                        c.gamma_multiply(0.6)
                    }
                };
                let painter = ui.painter();
                let hinted = near && self.enabled;
                paint_keep_marker(painter, marker_at.center(), kept, hinted, &t, fade);
                if marker.has_focus() {
                    focus_ring(painter, marker_at, &t);
                }
            }
            let tip = if kept { "slider-kept" } else { "slider-keep" };
            marker.tip(tr.text(tip));
        }
        if let Some(quad) = self.quad {
            let mut button = IconButton::in_row(quad.icon, quad.name, &t);
            if let Some(tip) = quad.tip {
                button = button.tip_line(tip);
            }
            let pressed = button
                .toggled(quad.active)
                .enabled(quad.usable(self.enabled))
                .show(&mut ui.new_child(UiBuilder::new().max_rect(places.buttons)))
                .clicked();
            if pressed {
                action = Some(ChoiceAction::Quad);
            }
        }
        if !end.is_empty() {
            let mut inside = ui.new_child(
                UiBuilder::new()
                    .max_rect(places.buttons)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if let Some((index, pressed)) = show_end(&mut inside, end, false) {
                action = Some(ChoiceAction::End(index, pressed));
            }
        }
        // The list is the popup service's dropdown (decision 42): the row, Space, Enter
        // or ↓ opens it, and the row closes it again. ↓ is consumed, so egui's focus doesn't
        // also move down into the list.
        let list = id.with("list");
        let open = popup::is_open(ui.ctx(), list);
        // The wheel over the row, as darktable's combobox takes it: an option a notch.
        if let Some(turned) = notches(ui, id, plate, self.wheel, self.enabled && !open) {
            // Each run of notches in the order it came, so notches in one frame reach the
            // option the same notches in frames of their own would.
            let reached = (turned.steps.iter())
                .fold(self.selected, |at, &(notches, _)| self.stepped(at, notches));
            if let Some(i) = reached.filter(|i| Some(*i) != self.selected) {
                action = Some(ChoiceAction::Set(i));
            }
            ui.memory_mut(|m| m.request_focus(id));
        }
        let down = self.enabled
            && response.has_focus()
            && !open
            && ui.input_mut(|i| {
                i.modifiers.is_none() && i.consume_key(Modifiers::NONE, Key::ArrowDown)
            });
        if self.enabled && (response.clicked() || down) {
            if open {
                popup::close(ui.ctx(), list);
            } else {
                let request = match self.list_of.take() {
                    Some(list_of) => list_of(places.option),
                    None => self.list(places.option),
                };
                popup::open(ui.ctx(), list, request.inside(plate).opened_by(id));
            }
        }
        // Drawn and answered in the frame it opens in, where the app does not draw it
        // before the row.
        if popup::is_open(ui.ctx(), list) {
            popup::show(ui.ctx());
        }
        // An option disabled since the list opened, or the whole row, is refused: the answer
        // is consumed and nothing is set.
        let can = self.enabled && ui.is_enabled();
        match popup::answer(ui.ctx(), list) {
            Some(Answer::Chosen(chosen)) if self.picks => {
                if can {
                    action = Some(ChoiceAction::Picked(chosen));
                }
            }
            Some(Answer::Chosen(chosen)) => {
                if let Ok(i) = chosen.parse::<usize>()
                    && self.selected != Some(i)
                    && can
                    && !self.disabled_now(i)
                {
                    action = Some(ChoiceAction::Set(i));
                }
            }
            Some(Answer::Typed(text)) if self.typed && can => {
                action = Some(ChoiceAction::Typed(text));
            }
            Some(
                Answer::Typed(_)
                | Answer::Dismissed
                | Answer::Live(_)
                | Answer::Set(_)
                | Answer::Cancelled,
            )
            | None => {}
        }
        // Whatever is cut shows whole in the tooltip, before the promise.
        let tip: Vec<&str> = [
            label_cut.then_some(self.label),
            current_cut.then_some(current),
            unlisted,
            refused,
            self.promise,
        ]
        .into_iter()
        .flatten()
        .collect();
        if !tip.is_empty() {
            let tip = tip.join("\n");
            response.tip(tip.clone()).disabled_tip(tip);
        }
        action
    }
}

/// The id of the popup of the list of the row of `ui` named `name` (`Choice::name`), which
/// the row opens, so a component built on it can find its list open ([`popup::is_open`]).
pub(super) fn list_id(ui: &Ui, name: &str) -> egui::Id {
    ui.make_persistent_id(("choice", name)).with("list")
}

/// A Boxed choice's box alone, as wide as the caller gives it, which the caller hangs a
/// list of its own from with [`pull_down`](super::pull_down): Collections' top line, whose
/// list holds submenus a [`Choice`]'s cannot. It looks as the Boxed row's box does: the
/// sunken field, its text in the small size after an icon where it has one, ⌄ at its end,
/// the focus ring round it, and no band under the pointer; to screen readers a combo box
/// with its name and value.
pub struct ChoiceBox<'a> {
    name: &'a str,
    value: &'a str,
    icon: Option<Icon>,
    enabled: bool,
}

impl<'a> ChoiceBox<'a> {
    /// `name` is what screen readers call it, `value` what it says whole, translated.
    pub fn new(name: &'a str, value: &'a str) -> Self {
        ChoiceBox {
            name,
            value,
            icon: None,
            enabled: true,
        }
    }

    /// An icon before its text, in `text_secondary`.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether it can be opened, as it can by default: drawn disabled where it cannot, as
    /// a disabled `Choice`'s box is, reporting no click.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws it `width` wide, a field high in a target at least as high, its text what `fit`
    /// makes of the value for the room left in the small font, the value whole in its
    /// tooltip where `fit` cut it.
    pub fn show(
        self,
        ui: &mut Ui,
        width: f32,
        fit: impl FnOnce(&egui::Painter, &FontId, f32) -> String,
    ) -> egui::Response {
        let t = theme(ui.ctx());
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        // A target high at least, the box a field high in its middle.
        let high = t.sizes.target_of(t.sizes.field);
        let (target, response) = ui.allocate_exact_size(vec2(width, high), sense);
        let rect = Rect::from_center_size(target.center(), vec2(width, t.sizes.field));
        touch::disabled(&response, !self.enabled);
        let small = FontId::proportional(t.text.small);
        let icon_room = self.icon.map_or(0.0, |_| icon_side(&t) + t.spacing.xs);
        let room = (rect.width() - box_padding(&t) - icon_room).max(0.0);
        let shown = fit(ui.painter(), &small, room);
        let colours = if self.enabled {
            (t.colors.text, t.colors.text_secondary)
        } else {
            (t.colors.text_disabled, t.colors.text_disabled)
        };
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let galley = painter.layout_no_wrap(shown.clone(), small, colours.0);
            paint_box(
                painter,
                &t,
                rect,
                galley,
                self.icon,
                colours,
                response.has_focus(),
            );
        }
        let (name, value, enabled) = (self.name, self.value, self.enabled);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, name);
            info.current_text_value = Some(value.to_owned());
            info
        });
        if shown != value {
            response.tip(value).disabled_tip(value)
        } else {
            response
        }
    }
}

/// The side of an icon before a box's text: the small text's size and a little.
fn icon_side(t: &Theme) -> f32 {
    t.text.small + t.spacing.xxs
}

/// A Boxed choice's box in `rect`, as `Choice` and [`ChoiceBox`] draw it: the sunken field,
/// `shown` after `icon` where there is one, ⌄ at its end, `CHEVRON_END` in, and the focus
/// ring round it while `focused`; its text in `colours.0`, its icon and ⌄ in `colours.1`,
/// which say whether it is enabled.
fn paint_box(
    painter: &egui::Painter,
    t: &Theme,
    rect: Rect,
    shown: std::sync::Arc<egui::Galley>,
    icon: Option<Icon>,
    colours: (Color32, Color32),
    focused: bool,
) {
    let (text, secondary) = colours;
    painter.rect_filled(rect, t.shape.radius_small, t.colors.sunken);
    let middle = rect.center().y;
    let mut x = rect.left() + field_inset(t);
    if let Some(icon) = icon {
        let side = icon_side(t);
        let at = Rect::from_min_size(pos2(x, middle - side / 2.0), vec2(side, side));
        icon.paint(painter, at, secondary);
        x += side + t.spacing.xs;
    }
    painter.galley(pos2(x, middle - shown.size().y / 2.0), shown, text);
    let chevron = Icon::ChevronDown.size();
    Icon::ChevronDown.paint(
        painter,
        Rect::from_center_size(
            pos2(rect.right() - CHEVRON_END - chevron / 2.0, middle),
            vec2(chevron, chevron),
        ),
        secondary,
    );
    if focused {
        focus_ring(painter, rect, t);
    }
}

/// How far ⌄ sits from the box's end: the wireframe's 3 points of padding inside its
/// 1-point border, as the browser draws it.
pub(super) const CHEVRON_END: f32 = 4.0;

/// The box's room besides its text: the text's start padding, the gap before ⌄, ⌄ and its
/// end padding.
fn box_padding(t: &Theme) -> f32 {
    field_inset(t) + t.spacing.xs + Icon::ChevronDown.size() + CHEVRON_END
}

/// How far ⌄'s stroke ends inside its 10-point box: `chevron-down.svg`'s path ends at 8,
/// with a round cap half its 1.4-point stroke wide.
const CHEVRON_STROKE_INSET: f32 = 1.3;

/// A Blended option's room besides its text: the gap before ⌄, ⌄, and what is left after
/// it, so that its stroke ends a value field's inset from the row's end, where slider
/// values end (`SliderRow`).
fn blended_padding(t: &Theme) -> f32 {
    t.spacing.xs + Icon::ChevronDown.size() + field_inset(t) - CHEVRON_STROKE_INSET
}

/// The buttons a row has besides its option, each kind as wide as it says.
#[derive(Clone, Copy)]
enum Buttons {
    None,
    /// The quad, before the option, as darktable's.
    Quad(f32),
    /// End items, after the option, at the row's end, as a line row's (decision 107).
    End(f32),
}

/// Where the row's parts go, on one line: the label at the start, with room for the
/// marker's target after it, then the quad and the option, or the option and the end
/// items, at the end, each a field high, the buttons at least a target.
struct Places {
    /// The list's own part of the row, its target, band and ring: the whole row, or with
    /// end items what is left a group's gap before them.
    plate: Rect,
    label: Rect,
    /// The quad's, or the end items'; empty where the row has neither.
    buttons: Rect,
    /// The box, or a Blended row's option and ⌄.
    option: Rect,
}

impl Places {
    /// `label` is the label and `option` the option's place at its widest. When they don't
    /// both fit beside the gap, the marker and the quad or end items, they share the rest
    /// in proportion to their widths, as darktable's combo boxes do, neither below its
    /// least ([`super::shrink`]).
    fn across(
        row: Rect,
        t: &Theme,
        label: Shrinkable,
        option: Shrinkable,
        marker: bool,
        buttons: Buttons,
    ) -> Places {
        let s = &t.sizes;
        // The marker's target, at least a target wide.
        let marker = if marker {
            t.spacing.xs + s.target_of(s.marker_column)
        } else {
            0.0
        };
        // The quad or the end items a target high, a gap between them and the option.
        let side = s.target_of(s.field);
        let width = match buttons {
            Buttons::None => 0.0,
            Buttons::Quad(width) | Buttons::End(width) => width,
        };
        // End items are controls of their own, a group's gap after the list's plate.
        let gap = match buttons {
            Buttons::End(_) => t.spacing.m,
            Buttons::None | Buttons::Quad(_) => t.spacing.xs,
        };
        let taken = if width > 0.0 { width + gap } else { 0.0 };
        let room = (row.width() - t.spacing.l - marker - taken).max(0.0);
        let option = shares(&[label, option], room)[1];
        let across = |start: f32, end: f32, high: f32| {
            Rect::from_x_y_ranges(
                start..=end,
                row.center().y - high / 2.0..=row.center().y + high / 2.0,
            )
        };
        // The option, the quad or end items, where the label ends, and the list's plate.
        let (option, buttons, start, plate) = match buttons {
            Buttons::None => {
                let option = across(row.right() - option, row.right(), s.field);
                (option, Rect::NOTHING, option.left(), row)
            }
            Buttons::Quad(width) => {
                let option = across(row.right() - option, row.right(), s.field);
                let quad_end = option.left() - t.spacing.xs;
                let quad = across(quad_end - width, quad_end, side);
                (option, quad, quad.left(), row)
            }
            Buttons::End(width) => {
                let end = across(row.right() - width, row.right(), side);
                let option_end = end.left() - gap;
                let option = across(option_end - option, option_end, s.field);
                let plate = Rect::from_x_y_ranges(row.left()..=option_end, row.y_range());
                (option, end, option.left(), plate)
            }
        };
        let label_end = start - t.spacing.l - marker;
        Places {
            plate,
            label: Rect::from_x_y_ranges(row.left()..=label_end.max(row.left()), row.y_range()),
            buttons,
            option,
        }
    }

    /// The marker, a field high, after a label that ends at `label_end`, as a slider row's,
    /// and its target, which starts where it does and is at least a target each way.
    fn marker(row: Rect, t: &Theme, label_end: f32) -> (Rect, Rect) {
        let s = &t.sizes;
        let start = label_end + t.spacing.xs;
        let drawn = Rect::from_min_size(
            pos2(start, row.center().y - s.field / 2.0),
            vec2(s.marker_column, s.field),
        );
        let high = s.target_of(s.field);
        let target = Rect::from_min_size(
            pos2(start, row.center().y - high / 2.0),
            vec2(s.target_of(s.marker_column), high),
        );
        (drawn, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Builtin;

    /// A 360-point row with a 60-point label and an 80-point option, and `buttons`.
    fn places(buttons: Buttons) -> Places {
        let t = Theme::builtin(Builtin::Dark);
        let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(360.0, 24.0));
        let fit = |width| Shrinkable {
            width,
            least: width,
        };
        Places::across(row, &t, fit(60.0), fit(80.0), false, buttons)
    }

    /// End items go after the option, at the row's end, a group's gap after it and the
    /// list's plate, which ends with the option; a quad keeps its place before the option,
    /// which then ends the row and the plate is the whole row.
    #[test]
    fn end_items_follow_the_option_and_a_quad_comes_before_it() {
        let t = Theme::builtin(Builtin::Dark);
        let end = places(Buttons::End(30.0));
        assert_eq!(end.buttons.right(), 360.0);
        assert_eq!(end.buttons.left() - end.option.right(), t.spacing.m);
        assert_eq!(end.plate.right(), end.option.right());
        assert!(end.label.right() < end.option.left());
        let quad = places(Buttons::Quad(30.0));
        assert_eq!(quad.option.right(), 360.0);
        assert_eq!(quad.option.left() - quad.buttons.right(), t.spacing.xs);
        assert!(quad.label.right() < quad.buttons.left());
        assert_eq!(quad.plate.right(), 360.0);
    }
}
