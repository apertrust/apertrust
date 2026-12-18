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

//! The Settings dialog's toolbar (`docs/gui.md`, The Settings dialog), a Mac settings
//! window's: [`PageTabs`], one tab a page across the dialog's top, its icon above its name.
//!
//! - **A tab** is as wide as its name with [`SIDE`] points at each end, and [`LEAST`]
//!   points at least, one after another, the row centred in the strip; where it would
//!   reach the room kept at the strip's end ([`PageTabs::keep_end`]), as Find a setting's,
//!   it moves toward the start just enough to clear it, never past the start. A name
//!   wider than [`WRAP`] wraps at its spaces onto a second line, centred; one word wider
//!   than that stays whole and widens its tab: a name is never cut with … or clipped. Every
//!   tab is as high as the tallest, the icons on one line and the names under them.
//! - **The chosen tab's** icon and name are in `accent_text` on a `raised` plate; a tab that
//!   holds nothing yet is `text_disabled`, takes no click and says why in its tooltip; one
//!   that is only dimmed (nothing matches Find a setting) is `text_disabled` too, with no
//!   tooltip, and cannot be chosen either: the arrows and Home and End pass it by, and a
//!   click leaves things as they are. While the strip is not [lit](PageTabs::lit), none is: the chosen one
//!   draws as the others do, a click on it chooses it, and the tabs are all unselected to
//!   screen readers.
//! - **Keys:** the toolbar is one Tab stop, the chosen tab; ← and → on it move to the next
//!   tab that can be chosen, choosing it, the focus going with it, and stop at the ends;
//!   Home and End go to the first and the last that can be chosen. To screen readers a tab
//!   list, each tab a tab with whether it is chosen.

use egui::text::LayoutJob;
use egui::{
    Align, Color32, FontFamily, FontId, Id, Key, Modifiers, Rect, Role, Sense, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};

use super::super::focus_ring_centred;
use crate::Tip as _;
use crate::{Icon, fonts, theme, touch};

/// A tab's icon, a side in points, the artboard's.
const ICON: f32 = 22.0;
/// A tab's room above its icon and below its name.
const BREATH: f32 = 6.0;
/// Between a tab's icon and its name.
const ICON_GAP: f32 = 3.0;
/// Each tab's room at both ends of its name.
const SIDE: f32 = 10.0;
/// Between one tab and the next.
const GAP: f32 = 2.0;
/// The least a tab is wide.
pub const LEAST: f32 = 60.0;
/// How wide a name is before it wraps at its spaces, in points; a word wider than this
/// stays whole, and its tab is as wide as it.
pub const WRAP: f32 = 84.0;

/// One tab of the toolbar.
pub struct PageTab<'a> {
    /// The tab's id, stable across frames; the caller moves the focus to it.
    pub id: Id,
    /// Its name, translated.
    pub name: &'a str,
    pub icon: Icon,
    /// Whether it can be chosen: false for a page that holds nothing yet.
    pub enabled: bool,
    /// Whether nothing matches Find a setting on it: drawn in `text_disabled`, passed by the
    /// keys; the caller leaves a click on it be.
    pub dimmed: bool,
}

/// The toolbar of the Settings dialog: a tab per page, in as wide a strip as its `ui`
/// leaves, as high as its tallest tab.
pub struct PageTabs<'a> {
    name: &'a str,
    tabs: &'a [PageTab<'a>],
    selected: usize,
    lit: bool,
    later: &'a str,
    end: f32,
}

impl<'a> PageTabs<'a> {
    /// `name` is the strip's name for screen readers; `later` is the tooltip of a tab that
    /// cannot be chosen yet. Both translated.
    pub fn new(name: &'a str, tabs: &'a [PageTab<'a>], selected: usize, later: &'a str) -> Self {
        PageTabs {
            name,
            tabs,
            selected,
            lit: true,
            later,
            end: 0.0,
        }
    }

    /// Whether the chosen tab shows as chosen, true unless the caller has none to show:
    /// the focus stop stays on it, and a click on it still chooses it.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    /// Keeps `width` points at the strip's end free of tabs, for what the caller draws there.
    pub fn keep_end(mut self, width: f32) -> Self {
        self.end = width;
        self
    }

    /// Returns the tab the user chose this frame, by a click, or by ← and →, Home and End
    /// on the one with the focus, which moves to it.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let font = FontId::new(t.text.small, FontFamily::Name(fonts::MEDIUM.into()));
        // Each name as it wraps at its spaces, its lines centred; the tab takes the widest
        // line, and every tab the tallest name.
        let names: Vec<_> = (self.tabs.iter())
            .map(|tab| {
                // egui breaks a word wider than the line anywhere, so the line is at least
                // as wide as the widest word.
                let word = |word: &str| {
                    let colour = Color32::PLACEHOLDER;
                    let galley = ui
                        .painter()
                        .layout_no_wrap(word.to_owned(), font.clone(), colour);
                    galley.size().x
                };
                let widest = tab.name.split_whitespace().map(word).fold(0.0, f32::max);
                let wrap = WRAP.max(widest.ceil());
                let (name, font) = (tab.name.to_owned(), font.clone());
                let mut job = LayoutJob::simple(name, font, Color32::PLACEHOLDER, wrap);
                job.halign = Align::Center;
                ui.painter().layout_job(job)
            })
            .collect();
        let lines = names.iter().map(|name| name.size().y).fold(0.0, f32::max);
        let high = t.sizes.target_of(2.0 * BREATH + ICON + ICON_GAP + lines);
        let (strip, list) =
            ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        list.widget_info(|| WidgetInfo::labeled(Role::TabList, true, self.name));
        // The tabs are the list's, for screen readers.
        let inside = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .accessibility_parent(list.id),
        );
        let painter = ui.painter();
        let widths: Vec<f32> = (names.iter())
            .map(|name| (name.size().x + 2.0 * SIDE).max(LEAST))
            .collect();
        let row = widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32;
        let centred = strip.center().x - row / 2.0;
        let mut left = centred
            .min(strip.right() - self.end - row)
            .max(strip.left());
        let mut chosen = None;
        let mut moved = None;
        for (i, ((tab, name), width)) in self.tabs.iter().zip(names).zip(widths).enumerate() {
            let rect = Rect::from_min_size(pos2(left, strip.top()), vec2(width, high));
            left += width + GAP;
            let stop = i == self.selected;
            let shown = stop && self.lit;
            // One Tab stop: the chosen tab alone takes the focus from Tab, the others only
            // a click or the arrows.
            let sense = match (tab.enabled, stop) {
                (false, _) => Sense::hover(),
                (true, true) => Sense::click(),
                (true, false) => Sense::CLICK,
            };
            let response = inside.interact(rect, tab.id, sense);
            touch::disabled(&response, !tab.enabled);
            let colour = if !tab.enabled || tab.dimmed {
                t.colors.text_disabled
            } else if shown {
                t.colors.accent_text
            } else {
                t.colors.text
            };
            if shown {
                painter.rect_filled(rect, t.shape.radius_small, t.colors.raised);
            }
            let top = rect.center().y - (ICON + ICON_GAP + lines) / 2.0;
            let icon =
                Rect::from_min_size(pos2(rect.center().x - ICON / 2.0, top), vec2(ICON, ICON));
            tab.icon.paint(painter, icon, colour);
            let at = pos2(
                rect.center().x - name.rect.center().x,
                icon.bottom() + ICON_GAP,
            );
            painter.galley(at, name, colour);
            response.widget_info(|| WidgetInfo::selected(Role::Tab, tab.enabled, shown, tab.name));
            if response.has_focus() {
                focus_ring_centred(painter, rect, &t);
                keep_arrows(&ctx, response.id);
                if let Some(to) = step(
                    &ctx,
                    i,
                    |at| self.tabs[at].enabled && !self.tabs[at].dimmed,
                    self.tabs.len(),
                ) {
                    moved = Some(to);
                }
            }
            let response = if tab.enabled {
                response
            } else {
                response.tip(self.later)
            };
            // A click on the chosen tab too: the list is scrolled back to its section.
            if response.clicked() {
                chosen = Some(i);
            }
        }
        if let Some(to) = moved {
            ctx.memory_mut(|m| m.request_focus(self.tabs[to].id));
            chosen = Some(to).filter(|to| *to != self.selected || !self.lit);
        } else if let Some(tab) = self.tabs.get(self.selected) {
            // The focus left on a tab no longer chosen, as Ctrl+Tab leaves it, goes to the
            // chosen one, the toolbar's one stop, rather than out of the window.
            let stray = self.tabs.iter().enumerate().any(|(i, other)| {
                i != self.selected
                    && ctx.memory(|m| m.has_focus(other.id) || m.had_focus_last_frame(other.id))
            });
            if stray {
                ctx.memory_mut(|m| m.request_focus(tab.id));
            }
        }
        chosen
    }
}

/// Keeps ← and → for the tab with the focus, so egui's own move of the focus by the arrows,
/// to the nearest widget, leaves them be.
fn keep_arrows(ctx: &egui::Context, id: Id) {
    let filter = egui::EventFilter {
        horizontal_arrows: true,
        ..Default::default()
    };
    ctx.memory_mut(|m| m.set_focus_lock_filter(id, filter));
}

/// The tab a key asks for from tab `from` of `count`, if one was pressed: → and ← the next
/// one after or before it that `enabled`, none at an end; Home and End the first and the
/// last that is. The key is taken, so egui's own move of the focus leaves it be.
fn step(
    ctx: &egui::Context,
    from: usize,
    enabled: impl Fn(usize) -> bool,
    count: usize,
) -> Option<usize> {
    let press = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    let (start, by): (isize, isize) = if press(Key::ArrowRight) {
        (from as isize + 1, 1)
    } else if press(Key::ArrowLeft) {
        (from as isize - 1, -1)
    } else if press(Key::Home) {
        (0, 1)
    } else if press(Key::End) {
        (count as isize - 1, -1)
    } else {
        return None;
    };
    let mut at = start;
    while (0..count as isize).contains(&at) {
        if enabled(at as usize) {
            return Some(at as usize);
        }
        at += by;
    }
    None
}
