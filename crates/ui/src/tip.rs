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

//! The design system's tooltips: every control gives its tooltip through [`Tip`]. In
//! Standard it is egui's, shown on hover. In Touch mode no hover shows one (decision 94;
//! `docs/gui.md`, Touch mode's tooltips): a long press nothing else takes, or a tap on a
//! disabled control, holds it, shown above the finger until the next touch
//! ([`crate::touch`]). Screen readers hear it alike in either mode. While a popup is open,
//! only the popup's own items show their tooltips: under the pointer off it, none shows
//! ([`crate::popup::pointer_off_open`]). A tooltip takes no press, but for one that draws
//! a link through [`Tip::tip_ui`] in Standard, which egui keeps open while the pointer moves
//! onto it (the Toolbar's Update button's).

use egui::{Align2, Context, Id, Order, Pos2, Response, Ui, WidgetText, vec2};

use crate::Mode;
use crate::touch::{self, Rank};

/// A control's tooltip, given through the design system rather than egui's `on_hover_*`.
pub trait Tip: Sized {
    /// `text` as its tooltip while it is enabled: egui's `on_hover_text` in Standard,
    /// its words to screen readers too. In Touch mode it is held for a long press, and while
    /// the control is disabled for a tap too, where it has no tooltip of its own for that
    /// ([`Tip::disabled_tip`]).
    fn tip(self, text: impl Into<WidgetText>) -> Self;

    /// `text` as its tooltip while it is disabled, its reason first: egui's
    /// `on_disabled_hover_text` in Standard; in Touch mode held for a long press or a tap.
    fn disabled_tip(self, text: impl Into<WidgetText>) -> Self;

    /// Its tooltip drawn by `add`, as egui's `on_hover_ui`, for one more than words.
    fn tip_ui(self, add: impl FnOnce(&mut Ui)) -> Self;

    /// [`Tip::tip`] beside the pointer in Standard, as egui's `on_hover_text_at_pointer`:
    /// a large control's. In Touch mode as [`Tip::tip`].
    fn tip_at_pointer(self, text: impl Into<WidgetText>) -> Self;
}

#[expect(
    clippy::disallowed_methods,
    reason = "the one place egui's tooltips are shown, Standard's"
)]
impl Tip for Response {
    fn tip(self, text: impl Into<WidgetText>) -> Self {
        if quiet(&self) {
            describe(&self, text.into().text());
            return self;
        }
        if crate::mode(&self.ctx) == Mode::Standard {
            return self.on_hover_text(text);
        }
        let text = text.into();
        describe(&self, text.text());
        held(&self, Rank::Tip, |ui| words(ui, text));
        self
    }

    fn disabled_tip(self, text: impl Into<WidgetText>) -> Self {
        if quiet(&self) {
            return self;
        }
        if crate::mode(&self.ctx) == Mode::Standard {
            return self.on_disabled_hover_text(text);
        }
        if !self.enabled() {
            let text = text.into();
            held(&self, Rank::Disabled, |ui| words(ui, text));
        }
        self
    }

    fn tip_ui(self, add: impl FnOnce(&mut Ui)) -> Self {
        if quiet(&self) {
            return self;
        }
        if crate::mode(&self.ctx) == Mode::Standard {
            return self.on_hover_ui(add);
        }
        held(&self, Rank::Tip, add);
        self
    }

    fn tip_at_pointer(self, text: impl Into<WidgetText>) -> Self {
        if quiet(&self) {
            describe(&self, text.into().text());
            return self;
        }
        if crate::mode(&self.ctx) == Mode::Standard {
            return self.on_hover_text_at_pointer(text);
        }
        self.tip(text)
    }
}

/// Whether `response` shows no tooltip now, its words still its description: in Standard,
/// where a popup is open and the pointer is off it. In Touch mode no hover shows one.
fn quiet(response: &Response) -> bool {
    crate::mode(&response.ctx) == Mode::Standard && crate::popup::pointer_off_open(&response.ctx)
}

/// Offers `response`'s tooltip of `rank` and, while it is the one held, shows it above the
/// finger, drawn by `add`.
fn held(response: &Response, rank: Rank, add: impl FnOnce(&mut Ui)) {
    if let Some(at) = touch::offer(response, rank) {
        show_above(&response.ctx, response.id, at, add);
    }
}

/// The tooltip of the control `id`, drawn by `add` on the tooltip layer, centred over `at`,
/// the point a finger pressed, its foot half a target and a gap above it so the finger
/// leaves it in sight; under the point as far where the window's top leaves it no room, as
/// over the Toolbar. Kept inside the window, and not interactive: it takes no press.
pub(crate) fn show_above(ctx: &Context, id: Id, at: Pos2, add: impl FnOnce(&mut Ui)) {
    let t = crate::theme(ctx);
    let lift = t.sizes.target / 2.0 + t.spacing.m;
    let area = id.with("touch tip");
    // Its height as last drawn; an area new to egui is measured first, unseen.
    let height = ctx
        .memory(|m| m.area_rect(area))
        .map_or(0.0, |rect| rect.height());
    let (pivot, pos) = if at.y - lift - height >= ctx.content_rect().top() {
        (Align2::CENTER_BOTTOM, at - vec2(0.0, lift))
    } else {
        (Align2::CENTER_TOP, at + vec2(0.0, lift))
    };
    egui::Area::new(area)
        .order(Order::Tooltip)
        .pivot(pivot)
        .fixed_pos(pos)
        .constrain(true)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.style_mut().interaction.selectable_labels = false;
                ui.set_max_width(ui.spacing().tooltip_width);
                add(ui);
            });
        });
}

/// A tooltip's words, as egui's tooltips lay them out.
fn words(ui: &mut Ui, text: WidgetText) {
    ui.add(egui::Label::new(text));
}

/// Gives screen readers the tooltip's words as egui's `on_hover_text` does, where no hover
/// shows it: its control's description, and its name where it has none.
fn describe(response: &Response, text: &str) {
    let ctx = &response.ctx;
    if !ctx.has_accesskit_node(response.id) {
        return;
    }
    ctx.accesskit_node_builder(response.id, |node| {
        if node.description().is_none() {
            node.set_description(text);
        }
        if node.role() != egui::accesskit::Role::Label
            && node.labelled_by().is_empty()
            && node.label().is_none_or(str::is_empty)
        {
            node.set_label(text);
        }
    });
}
