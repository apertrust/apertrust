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

//! The Toolbar's Update button (decision 149; `docs/gui.md`, The Toolbar): shown while an
//! update waits, at the panel's end after the last item, fixed and no item of the list.
//! Unlike the Toolbar's other buttons, which have no border, it has a rounded border in the
//! accent colour, Lucide's `circle-arrow-down` and its word, both in the accent colour, the
//! word shown whether Toolbar labels is on or not. The app says whether it shows and what
//! its tooltip says ([`Toolbar::update`](super::Toolbar::update)); the Toolbar draws it,
//! folds it into » last and reports a press as [`ToolbarAction::Update`](super::ToolbarAction).
//!
//! Its tooltip is four lines ([`UpdateTip`]): the full logo, small, with Nightly after it on
//! a development build; the version installed; the version available; and Release Notes, a
//! link, which a press reports as [`ToolbarAction::UpdateNotes`](super::ToolbarAction). It
//! is the one tooltip that takes a press: egui keeps a tooltip holding something that can be
//! pressed open while the pointer moves onto it, and closes it once the pointer has left
//! both. Without a pointer the button's own press, which the app answers with the alert that
//! has the link too, is the way to the notes.

use egui::{
    FontId, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::{ACTION, ACTION_STROKE};
use crate::Tip as _;
use crate::components::focus_ring_centred;
use crate::components::plate::{ButtonState, Touch, paint_focus, undimmed_painter};
use crate::i18n::Args;
use crate::{Icon, Picture, theme, tr, translator};

/// The item's id under », which the Toolbar reports as [`ToolbarAction::Update`](super::ToolbarAction).
pub(super) const ID: &str = "update";

/// The side the icon is drawn at, in points.
const ICON: f32 = 18.0;

/// The width the tooltip draws the logo at, in points: About's is 260 and Welcome's 144.
const LOGO_WIDTH: f32 = 120.0;

/// What the update button's tooltip draws, and says to screen readers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateTip {
    sentence: String,
    logo: Picture,
    nightly: Option<String>,
    installed: String,
    available: String,
    notes: Option<String>,
}

impl UpdateTip {
    /// A tooltip of the full logo `logo`, then the versions `installed` and `available`
    /// (`toolbar-update-installed` and `-available`), `sentence`, "Apertrust 0.2.0 is
    /// available. You have 0.1.0.", what screen readers hear and the item under » says.
    pub fn new(
        sentence: impl Into<String>,
        logo: Picture,
        installed: impl Into<String>,
        available: impl Into<String>,
    ) -> Self {
        UpdateTip {
            sentence: sentence.into(),
            logo,
            nightly: None,
            installed: installed.into(),
            available: available.into(),
            notes: None,
        }
    }

    /// `word` after the logo, on its line, in the caption's style: a development build's
    /// Nightly, which the logo alone does not say.
    pub fn nightly(mut self, word: impl Into<String>) -> Self {
        self.nightly = Some(word.into());
        self
    }

    /// A last line, a link `label`, which a press reports as
    /// [`ToolbarAction::UpdateNotes`](super::ToolbarAction).
    pub fn notes(mut self, label: impl Into<String>) -> Self {
        self.notes = Some(label.into());
        self
    }
}

/// What the app says of the button when an update waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateButton {
    tip: UpdateTip,
    at_rest: bool,
}

impl UpdateButton {
    /// A button whose tooltip is `tip`.
    pub fn new(tip: UpdateTip) -> Self {
        UpdateButton {
            tip,
            at_rest: false,
        }
    }

    /// Drawn at rest whatever the pointer does, as the Toolbar's other buttons are under a
    /// task inside the main window ([`Toolbar::at_rest`](super::Toolbar::at_rest)).
    pub fn at_rest(mut self, at_rest: bool) -> Self {
        self.at_rest = at_rest;
        self
    }

    /// The sentence the button's tooltip comes down to, for screen readers and for the item
    /// under » too.
    pub(super) fn tip(&self) -> &str {
        &self.tip.sentence
    }
}

/// The word of the button, "Update".
pub(super) fn word(ctx: &egui::Context) -> String {
    tr(ctx, "toolbar-update")
}

/// The button's width: its padding, icon, a gap and its word.
pub(super) fn width(ui: &Ui) -> f32 {
    let t = theme(ui.ctx());
    let font = FontId::proportional(t.text.body);
    let word = ui
        .painter()
        .layout_no_wrap(word(ui.ctx()), font, egui::Color32::PLACEHOLDER);
    2.0 * t.spacing.m + ICON + t.spacing.s + word.size().x
}

/// Draws the button in `room`, centred up and down at [`ACTION`] high: its response, which
/// says whether it was pressed, and whether Release Notes in its tooltip was.
pub(super) fn show(ui: &mut Ui, button: &UpdateButton, room: Rect) -> (Response, bool) {
    let t = theme(ui.ctx());
    let name = word(ui.ctx());
    let rect = Rect::from_center_size(room.center(), vec2(room.width(), ACTION));
    let response = ui.allocate_rect(rect, Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = &undimmed_painter(ui);
        let rest = button.at_rest.then_some(ButtonState::Rest);
        let touch = Touch::of(ui.ctx(), &response, true, rest);
        let c = &t.colors;
        let fill = if touch.pressed {
            c.accent_pressed
        } else if touch.hovered {
            c.accent_hover
        } else {
            egui::Color32::TRANSPARENT
        };
        // Under the pointer the accent fills it and the word is the text on the accent.
        let ink = if touch.pressed || touch.hovered {
            c.text_on_accent
        } else {
            c.accent_text
        };
        painter.rect(
            rect,
            t.shape.radius,
            fill,
            Stroke::new(t.shape.hairline.max(1.0), c.accent),
            StrokeKind::Inside,
        );
        let icon = Rect::from_center_size(
            pos2(rect.left() + t.spacing.m + ICON / 2.0, rect.center().y),
            vec2(ICON, ICON),
        );
        Icon::Update.paint_stroked(painter, icon, ink, ACTION_STROKE);
        let font = FontId::proportional(t.text.body);
        let galley = painter.layout_no_wrap(name.clone(), font, ink);
        let at = pos2(
            icon.right() + t.spacing.s,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(at, galley, ink);
        paint_focus(painter, rect, t.shape.radius, touch, &t);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_description(button.tip());
    });
    let mut notes = false;
    let response = response.tip_ui(|ui| notes = tooltip(ui, &button.tip));
    (response, notes)
}

/// The tooltip's four lines, and whether Release Notes was pressed.
fn tooltip(ui: &mut Ui, tip: &UpdateTip) -> bool {
    let t = theme(ui.ctx());
    ui.spacing_mut().item_spacing.y = t.spacing.s;
    ui.horizontal(|ui| {
        tip.logo.show(ui, LOGO_WIDTH, &tr(ui.ctx(), "app-name"));
        if let Some(word) = &tip.nightly {
            let word = RichText::new(word)
                .size(t.text.caption)
                .color(t.colors.text_secondary);
            ui.label(word);
        }
    });
    let rows = [
        ("toolbar-update-installed", &tip.installed),
        ("toolbar-update-available", &tip.available),
    ];
    egui::Grid::new("versions")
        .num_columns(2)
        .spacing(vec2(t.spacing.m, t.spacing.xs))
        .show(ui, |ui| {
            for (id, version) in rows {
                ui.label(RichText::new(label(ui, id)).color(t.colors.text_secondary));
                ui.label(RichText::new(version).color(t.colors.text));
                ui.end_row();
            }
        });
    tip.notes.as_ref().is_some_and(|words| link(ui, words))
}

/// The words of the message `id` without its version: "Installed:". The version is drawn
/// beside them, in the colour of text, so the two versions line up.
fn label(ui: &Ui, id: &str) -> String {
    let mut args = Args::new();
    args.set("version", "");
    translator(ui.ctx())
        .text_with(id, Some(&args))
        .trim()
        .to_owned()
}

/// A link of `words`, in the accent, underlined under the pointer, and whether it was pressed.
fn link(ui: &mut Ui, words: &str) -> bool {
    let t = theme(ui.ctx());
    let font = FontId::proportional(t.text.body);
    let colour = t.colors.accent_text;
    let galley = ui.painter().layout_no_wrap(words.to_owned(), font, colour);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, words));
    let painter = ui.painter();
    if response.hovered() {
        let line = Stroke::new(t.shape.hairline.max(1.0), colour);
        painter.line_segment([rect.left_bottom(), rect.right_bottom()], line);
    }
    painter.galley(rect.min, galley, colour);
    if response.has_focus() {
        focus_ring_centred(painter, rect.expand(t.spacing.xs), &t);
    }
    response.clicked()
}
