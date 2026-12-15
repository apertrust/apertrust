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

//! The focus's walk through the window's regions (`docs/gui.md`, Keyboard and actions):
//! the widgets that can take focus, and where F6 and Tab move the focus among them. Tab
//! is read before anything is drawn, egui's own move cancelled ([`tab`]); the moves are
//! made after the panels, among the regions the frame drew.

use apertrust_ui::components::focus_tab;
use eframe::egui;

use super::State;

/// Whether this frame's Tab moves the focus through the window's regions, as F6 does
/// ([`next_widget`]): forward for a plain Tab, back for Shift+Tab, with the focus on none
/// of a dialog's, a sheet's or a popup's widgets, so on none or on a widget the last pass
/// drew on the window itself or a notice over it ([`window_layer`]). egui's own
/// move, through the widgets in the order it met them, is cancelled before any widget
/// takes its turn, the move made after the frame instead. No control of the window's
/// regions keeps Tab for itself; the customise mode's line does, under `state.dialog`.
/// Called before anything is drawn.
pub fn tab(ctx: &egui::Context, state: &State) -> Option<bool> {
    let forward = ctx.input(|i| i.events.iter().rev().find_map(focus_tab))?;
    let focused = ctx.memory(|m| m.focused());
    let on_window = ctx.viewport(|viewport| {
        focused.is_none_or(|id| {
            (viewport.prev_pass.widgets.get(id)).is_some_and(|w| window_layer(w.layer_id))
        })
    });
    if state.dialog || !on_window {
        return None;
    }
    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    Some(forward)
}

/// `widgets`, the focusable widgets in the order egui met them with the part of each in
/// sight, in the order F6 and Tab go through them, each with its region: region by region
/// in `regions`' order, each region's in egui's. A widget's region holds the centre of its
/// part in sight; one outside every region, or with none in sight, scrolled out of its
/// list, goes with the widget before it, as a picker's point on the photo at Fit goes with
/// the viewer bar, and one before any region's is left out.
fn by_region(regions: &[egui::Rect], widgets: &[(egui::Id, egui::Rect)]) -> Vec<(usize, egui::Id)> {
    let mut before = None;
    let mut order: Vec<(usize, egui::Id)> = widgets
        .iter()
        .filter_map(|(id, rect)| {
            let held = |r: &egui::Rect| rect.is_positive() && r.contains(rect.center());
            let region = regions.iter().position(held).or(before);
            before = region;
            Some((region?, *id))
        })
        .collect();
    order.sort_by_key(|(region, _)| *region);
    order
}

/// Whether `layer` is the main window's own, for F6 and Tab: the window's, or a notice's
/// over it, the batch's or the start notice, or the jobs card, modal to nothing; never a
/// popup's, a tooltip's or a dialog's.
fn window_layer(layer: egui::LayerId) -> bool {
    layer == egui::LayerId::background()
        || layer == crate::batch_notice::layer()
        || layer == crate::recovery::notice_layer()
        || layer == crate::dialog_host::jobs_layer()
}

/// Keeps `viewer_bar`, the viewer bar's rectangle this frame, for [`focusable`]: a notice
/// over the photo's slot that lies over no focusable widget goes after the bar's last
/// control.
pub fn set_viewer_bar(ctx: &egui::Context, viewer_bar: egui::Rect) {
    ctx.data_mut(|d| d.insert_temp(viewer_bar_id(), viewer_bar));
}

fn viewer_bar_id() -> egui::Id {
    egui::Id::unique("focus viewer bar")
}

/// Whether the Viewer has the focus: the photo's focus stop, or a widget in the viewer bar
/// ([`set_viewer_bar`]), by where the widget was last drawn on the window's own layers
/// ([`window_layer`]), never a popup's or a dialog's that lies over it.
pub fn viewer_focused(ctx: &egui::Context) -> bool {
    let Some(focused) = ctx.memory(|m| m.focused()) else {
        return false;
    };
    if focused == crate::zoom::photo_view_id() {
        return true;
    }
    let bar: Option<egui::Rect> = ctx.data(|d| d.get_temp(viewer_bar_id()));
    let drawn = ctx.viewport(|viewport| {
        let (this, last) = (&viewport.this_pass.widgets, &viewport.prev_pass.widgets);
        this.get(focused)
            .or_else(|| last.get(focused))
            .filter(|w| window_layer(w.layer_id))
            .map(|w| w.interact_rect)
    });
    bar.zip(drawn)
        .is_some_and(|(bar, rect)| bar.contains(rect.center()))
}

/// The widgets drawn on the main window's own layers that can take focus
/// ([`window_layer`]), in the order egui met them, each with the part of it in sight. A
/// notice's, and the jobs card's, come as one after the last widget its first lies over,
/// else after the viewer bar's last control ([`set_viewer_bar`]), as at Fit, where nothing
/// focusable lies under the photo: the batch's and the card's as this frame drew them,
/// the start notice's as the last pass did, since it is drawn at the frame's end
/// (`App::finish_frame`). One whose centre lies under the jobs card, as this frame drew
/// it, is left out: the card hides it and takes its presses.
pub fn focusable(ctx: &egui::Context) -> Vec<(egui::Id, egui::Rect)> {
    let card_layer = crate::dialog_host::jobs_layer();
    let card = ctx.memory(|m| m.area_rect(card_layer.id));
    let bar: Option<egui::Rect> = ctx.data(|d| d.get_temp(viewer_bar_id()));
    ctx.viewport(|viewport| {
        let (this, last) = (&viewport.this_pass.widgets, &viewport.prev_pass.widgets);
        let card = card.filter(|_| this.get_layer(card_layer).next().is_some());
        let on = |widgets: &egui::WidgetRects, layer| -> Vec<(egui::Id, egui::Rect)> {
            let hidden = |rect: egui::Rect| {
                layer != card_layer && card.is_some_and(|card| card.contains(rect.center()))
            };
            (widgets.get_layer(layer))
                .filter(|w| w.enabled && w.visible && w.sense.is_focusable())
                .filter(|w| !hidden(w.interact_rect))
                .map(|w| (w.id, w.interact_rect))
                .collect()
        };
        let mut widgets = on(this, egui::LayerId::background());
        let notices = [
            on(this, crate::batch_notice::layer()),
            on(last, crate::recovery::notice_layer()),
            on(this, crate::dialog_host::jobs_layer()),
        ];
        for notice in notices {
            let Some((_, first)) = notice.first() else {
                continue;
            };
            let under = (widgets.iter())
                .rposition(|(_, rect)| rect.contains(first.center()))
                .or_else(|| {
                    let bar = bar?;
                    (widgets.iter()).rposition(|(_, rect)| bar.contains(rect.center()))
                });
            let at = under.map_or(widgets.len(), |at| at + 1);
            widgets.splice(at..at, notice);
        }
        widgets
    })
}

/// The widget F6 moves the focus to: the first that takes focus in the region after the
/// focused widget's, or before it going back, in `regions`' order (the Toolbar, the
/// viewer bar, the Tools panel, the Browser). With nothing focused, F6 starts at the
/// first region and Shift+F6 at the last. `widgets` are the focusable widgets in the order
/// egui met them.
pub fn next_region(
    regions: &[egui::Rect],
    widgets: &[(egui::Id, egui::Rect)],
    focused: Option<egui::Id>,
    forward: bool,
) -> Option<egui::Id> {
    let n = regions.len();
    let order = by_region(regions, widgets);
    let current = focused
        .and_then(|id| order.iter().find(|(_, w)| *w == id))
        .map(|(region, _)| *region);
    (1..=n)
        .map(|k| match (current, forward) {
            (Some(c), true) => (c + k) % n,
            (Some(c), false) => (c + n - k % n) % n,
            (None, true) => k - 1,
            (None, false) => n - k,
        })
        .find_map(|region| {
            (order.iter())
                .find(|(r, _)| *r == region)
                .map(|(_, id)| *id)
        })
}

/// The widget Tab moves the focus to, or Shift+Tab going back: the next in the focused
/// widget's region, past its last the first of the next region that has one, round to
/// the first region after the last, in the order F6 goes through them ([`next_region`]).
/// With nothing focused, or the focus on a widget neither reaches, Tab starts at the
/// first and Shift+Tab at the last.
pub fn next_widget(
    regions: &[egui::Rect],
    widgets: &[(egui::Id, egui::Rect)],
    focused: Option<egui::Id>,
    forward: bool,
) -> Option<egui::Id> {
    let order = by_region(regions, widgets);
    let n = order.len();
    let at = focused.and_then(|id| order.iter().position(|(_, w)| *w == id));
    let next = match (at, forward) {
        (Some(at), true) => (at + 1) % n,
        (Some(at), false) => (at + n - 1) % n,
        (None, true) => 0,
        (None, false) => n.checked_sub(1)?,
    };
    order.get(next).map(|(_, id)| *id)
}

#[cfg(test)]
mod tests;
