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

//! The Settings dialog's list: every page's section one under the other in one scrolling
//! column, each under its title and parted from the last by a border, with the tab chosen
//! the section in view (`docs/gui.md`, The Settings dialog). A tab scrolls to its section;
//! scrolling the list chooses the tab of the section at its top; and the section chosen
//! stays where it is as the sections above it grow or shrink, as a listing or Storage's
//! sizes come in.

use apertrust_base::settings::Page;
use apertrust_ui::Theme;
use eframe::egui::{self, Rangef, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use toml::Value;

use super::{Change, GROUP_GAP};
use crate::settings;

/// The frames after a scroll to a section settles in which a move of the list is still its
/// landing, which egui applies a frame or two after it is asked for, not a hand's.
const LANDING: u8 = 3;

/// Where the list is: what it is to scroll to, and what it saw last frame.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct List {
    /// The section the list is to scroll to, from a tab or the page last shown.
    scroll_to: Option<Page>,
    /// Where the list was scrolled to last frame, and how many frames it has been scrolling
    /// to `scroll_to`, so the tab chosen is not taken from the sections it passes.
    scrolled: f32,
    settling: u8,
    /// What Find a setting held last frame: the list goes back to the chosen page's section
    /// as it changes, since the sections it holds change.
    found: String,
    /// The page the list was last arranged for: a page set to another is scrolled to.
    at: Page,
    /// The section that was in view last frame, so the tab follows it as it changes.
    viewed: Option<Page>,
    /// The chosen page's top in the content last frame.
    anchor: Option<(Page, f32)>,
    /// Whether the person has scrolled since a section was last scrolled to: the chosen
    /// section is then no longer kept in place, so a listing coming in leaves the list be.
    by_hand: bool,
    /// Frames left in which a move is a scroll's landing (`LANDING`).
    landing: u8,
    /// Whether Processing's section was in view, and whether its tab was chosen, last frame.
    on_processing: (bool, bool),
}

impl List {
    /// A list that has scrolled nowhere: its first frame scrolls to the page the dialog
    /// opens on, where that is not General.
    pub fn new() -> List {
        List {
            scroll_to: None,
            by_hand: false,
            landing: 0,
            scrolled: 0.0,
            settling: 0,
            found: String::new(),
            at: Page::General,
            viewed: None,
            anchor: None,
            on_processing: (false, false),
        }
    }

    /// A tab or the keys chose `page`: the list scrolls to its section.
    pub fn choose(&mut self, page: Page) {
        self.scroll_to = Some(page);
        self.by_hand = false;
    }

    /// The section to scroll to this frame, if any: `page`'s, chosen or set, or the one
    /// chosen again as what Find a setting holds (`query`) changes the sections.
    pub fn aim(&mut self, page: Page, query: &str) -> Option<Page> {
        if self.found != query {
            query.clone_into(&mut self.found);
            self.scroll_to = Some(page);
            self.by_hand = false;
        }
        if page != self.at {
            self.scroll_to = Some(page);
            self.by_hand = false;
        }
        self.scroll_to
    }

    /// The tab chosen, `page`, follows the section in view as the list is scrolled to
    /// `offset`, but not while it scrolls to one a tab chose, which stays chosen where the
    /// list cannot reach it (a short last section, or none while Find a setting holds
    /// something), nor at rest. At rest, the section chosen is kept where it was as those
    /// above it change. `changes` takes the page kept as a tab's choice is, so that the
    /// window opens on it again.
    pub fn follow(
        &mut self,
        ctx: &egui::Context,
        page: &mut Page,
        seen: Seen<'_>,
        changes: &mut Vec<Change>,
    ) {
        let Seen {
            sections,
            view,
            offset,
            end,
        } = seen;
        let last = std::mem::replace(&mut self.scrolled, offset);
        let delta = (offset - last).abs();
        // The furthest the content lets the list scroll: egui clamps an offset past it as
        // the content shrinks, a move nobody made.
        let furthest = end - (view.min - offset) - view.span();
        let clamped = last > furthest + 0.5;
        // Any other change of the offset is a scroll to follow; the list is at rest once it
        // moves a tenth of a point or less, the jitter of a layout settling.
        let (moved, at_rest) = (delta > 0.0 && !clamped, delta <= 0.1);
        let landed = self.landing;
        self.landing = landed.saturating_sub(1);
        let in_view = sections.at(view, end);
        let before = std::mem::replace(&mut self.viewed, in_view);
        let top = (sections.top_of(*page)).map(|y| y - (view.min - offset));
        let anchor = std::mem::replace(&mut self.anchor, top.map(|top| (*page, top)));
        if let Some(target) = self.scroll_to {
            self.settling = self.settling.saturating_add(1);
            if at_rest && self.settling >= 2 {
                self.landing = LANDING;
                (self.scroll_to, self.settling, *page) = (None, 0, target);
            } else {
                ctx.request_repaint();
            }
        } else if moved {
            // More than a layout's jitter, once the scroll to a section has landed, is a hand.
            self.by_hand |= !at_rest && landed == 0;
            if let Some(next) = in_view.filter(|next| Some(*next) != before && *next != *page) {
                *page = next;
                changes.push(remember(next));
            }
        } else if let (Some((was, then)), Some(now)) = (anchor, top)
            && !self.by_hand
            && was == *page
            && (now - then).abs() > 0.5
        {
            self.scroll_to = Some(*page);
            ctx.request_repaint();
        }
    }

    /// The list is arranged for `page`, with Processing's section in view or not (`shown`).
    /// Whether what an API change said goes: as the list scrolls away from Processing, a
    /// search takes it from the list, or another tab is chosen, however it was.
    pub fn arranged(&mut self, page: Page, shown: bool) -> bool {
        let chosen = page == Page::Processing;
        let (was_shown, was_chosen) = std::mem::replace(&mut self.on_processing, (shown, chosen));
        self.at = page;
        (was_shown && !shown) || (was_chosen && !chosen)
    }
}

/// What the list showed in a frame: where each section was, the part of the list in view,
/// where the list was scrolled to, and where its content ended.
#[derive(Clone, Copy)]
pub(super) struct Seen<'a> {
    pub sections: &'a Sections,
    pub view: Rangef,
    pub offset: f32,
    pub end: f32,
}

/// Each section's top and bottom as it was drawn, on the screen.
#[derive(Default)]
pub(super) struct Sections(Vec<(Page, Rangef)>);

impl Sections {
    pub fn push(&mut self, page: Page, top: f32, bottom: f32) {
        self.0.push((page, Rangef::new(top, bottom)));
    }

    fn top_of(&self, page: Page) -> Option<f32> {
        (self.0.iter().find(|(at, _)| *at == page)).map(|(_, span)| span.min)
    }

    /// Whether any of `page`'s section is in `view`.
    pub fn shown(&self, page: Page, view: Rangef) -> bool {
        (self.0.iter()).any(|(at, span)| *at == page && span.min < view.max && span.max > view.min)
    }

    /// The section at the top of `view`, or the last once the list's `end` is in view.
    fn at(&self, view: Rangef, end: f32) -> Option<Page> {
        if end <= view.max + 1.0 {
            return self.0.last().map(|(page, _)| *page);
        }
        (self.0.iter().rev())
            .find(|(_, span)| span.min <= view.min + 4.0)
            .map(|(page, _)| *page)
    }
}

/// The setting that keeps `page` as the one the window opens on.
pub(super) fn remember(page: Page) -> Change {
    Change::Set(
        settings::registry::SETTINGS_WINDOW_PAGE.id,
        Value::String(page.id().to_owned()),
    )
}

/// The span of the content across the window, `content` wide and the margin each side, so
/// a border or a band reaches the window's edges.
fn across(ui: &Ui, t: &Theme, content: f32) -> Rangef {
    let left = ui.cursor().min.x - t.spacing.xxl;
    Rangef::new(left, left + content + 2.0 * t.spacing.xxl)
}

/// The border between regions, as the window's panels have it (`separator_width`, in
/// `separator`'s colour), edge to edge, in a gap above: parts one page's section from the
/// next, where a group's hairline only parts its own.
pub(super) fn page_break(ui: &mut Ui, t: &Theme, content: f32) {
    ui.add_space(GROUP_GAP);
    let x = across(ui, t, content);
    let (line, _) = ui.allocate_exact_size(vec2(1.0, t.shape.separator_width), Sense::hover());
    let band = Rect::from_x_y_ranges(x, line.y_range());
    ui.painter().rect_filled(band, 0.0, t.colors.separator);
}

/// A page's title, `name`, in the heading size and the text colour on the list's own
/// ground, so it reads apart from the group titles under it, which are small capitals. A
/// heading to screen readers, which move between pages by it.
pub(super) fn page_title(ui: &mut Ui, t: &Theme, name: &str, content: f32) {
    let high = t.sizes.row.max(t.sizes.panel_line);
    let (line, response) = ui.allocate_exact_size(vec2(content, high), Sense::hover());
    let font = egui::FontId::new(
        t.text.heading,
        egui::FontFamily::Name(apertrust_ui::fonts::MEDIUM.into()),
    );
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font, t.colors.text);
    let at = pos2(line.left(), line.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, t.colors.text);
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_level(2);
    });
}

#[cfg(test)]
mod tests;
