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

//! A text button (`docs/gui.md`, Checkboxes, text buttons and icon buttons): its words on
//! a plate, `button`, a control high with a spacing step at each end. A dialog's one
//! primary button is amber. A quiet one, a plate only while touched, is the bars'
//! `ToolButton`. Its words are its name for screen readers.
//!
//! A button given a width draws its words at the start, or centred ([`Button::centred`]),
//! as the Export tool's fills its section. One that cannot act yet but stays a stop for the
//! keyboard, with the reason as its tooltip and its description, is [`Button::held_off`]:
//! drawn disabled, said disabled to screen readers, its presses the caller's to ignore.
//!
//! One whose words mark an access key ([`Button::access_key`]), as a sheet's footer
//! buttons' do, underlines it while Alt is held on Windows and Linux and tells screen
//! readers; the caller reads Alt with it, as the sheet does before its widgets see the
//! press ([`crate::access_key::pressed`]). The Mac shows no `&` and has none.
//!
//! One may carry the dot an icon button does ([`Button::dot`]), at its top end corner:
//! Collections' Import… while a card with new photos is in (decision 85).

use egui::os::OperatingSystem;
use egui::{Color32, FontId, Response, Role, Ui, WidgetInfo, pos2, vec2};

use super::icon_button::paint_dot;
use super::plate::{
    ButtonState, Plate, Touch, allocate, paint_focus, paint_plate, undimmed_painter, words_colour,
};
use super::report_shortcut;
use crate::Tip as _;
use crate::access_key::{underlined, words};
use crate::theme;

pub struct Button<'a> {
    text: &'a str,
    primary: bool,
    enabled: bool,
    tip: Option<&'a str>,
    keys: Option<&'a str>,
    width: f32,
    state: Option<ButtonState>,
    centred: bool,
    held_off: bool,
    height: Option<f32>,
    access_key: bool,
    dot: bool,
}

impl<'a> Button<'a> {
    /// `text` is translated.
    pub fn new(text: &'a str) -> Self {
        Button {
            text,
            primary: false,
            enabled: true,
            tip: None,
            keys: None,
            width: 0.0,
            state: None,
            centred: false,
            held_off: false,
            height: None,
            access_key: false,
            dot: false,
        }
    }

    /// The primary button, one in a dialog: amber, `accent_hover` under the pointer and
    /// `accent_pressed` pressed. While disabled it is drawn as any disabled button.
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// A disabled button keeps its plate, its words in `text_disabled`, and ignores input.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The tooltip, translated, shown whether it is enabled or not: a disabled button's
    /// says why.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = Some(tip);
        self
    }

    /// The keys that do the same, in the platform's spelling (`Ctrl+O`), shown at its end in
    /// `text_secondary` and told to screen readers as its shortcut.
    pub fn keys(mut self, keys: &'a str) -> Self {
        self.keys = Some(keys);
        self
    }

    /// At least `width` points wide, its words at its start and its keys at its end, as the
    /// Viewer's card's buttons fill its width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Its words centred in the width it is given, in place of at its start. A button with
    /// keys shown at its end keeps its words at the start, as the keys take the end.
    pub fn centred(mut self, centred: bool) -> Self {
        self.centred = centred;
        self
    }

    /// Drawn disabled and said disabled to screen readers, but still a stop for the
    /// keyboard and the pointer's tooltip, its [`Button::tip`] the reason, which screen
    /// readers hear as its description. It never acts: [`Button::show_pressed`] answers
    /// false while it is held off, so a person who tabs to it hears why it is off and a
    /// press does nothing.
    pub fn held_off(mut self, held_off: bool) -> Self {
        self.held_off = held_off;
        self
    }

    /// This tall, in place of a control's height: the Export tool's button is a row high.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Its words mark its access key with an `&`, the letter after it (`&Close`), `&&`
    /// being an ampersand shown; the `&` is never shown. Off the Mac the letter is
    /// underlined while Alt is held and is its access key to screen readers.
    pub fn access_key(mut self, on: bool) -> Self {
        self.access_key = on;
        self
    }

    /// While `on`, the dot, `accent` and 6 points across, centred on its top end corner,
    /// as on an icon button ([`IconButton::dot`](super::IconButton::dot)): the caller says
    /// why in its tooltip and to screen readers.
    pub fn dot(mut self, on: bool) -> Self {
        self.dot = on;
        self
    }

    /// Its words as shown, and its access key with the key's index among them, off the
    /// Mac: none where its words mark none.
    fn words(&self, ui: &Ui) -> (String, Option<(usize, char)>) {
        if !self.access_key {
            return (self.text.to_owned(), None);
        }
        let (shown, key) = words(self.text);
        (shown, key.filter(|_| ui.ctx().os() != OperatingSystem::Mac))
    }

    /// Draws it in `state` whatever the pointer and the keys do, as the gallery shows each
    /// state.
    pub fn state(mut self, state: ButtonState) -> Self {
        self.state = Some(state);
        self
    }

    /// Draws it as [`Button::show`] does and says whether it was pressed to some effect:
    /// false while it is held off, whatever the pointer or the keys did to it.
    pub fn show_pressed(self, ui: &mut Ui) -> bool {
        let held_off = self.held_off;
        let response = self.show(ui);
        response.clicked() && !held_off
    }

    /// How wide it is drawn at least: its words and its keys, a spacing step at each end.
    pub fn natural_width(&self, ui: &Ui) -> f32 {
        let t = theme(ui.ctx());
        let font = FontId::proportional(t.text.body);
        let measure = |text: &str| {
            let galley =
                ui.painter()
                    .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER);
            galley.size().x
        };
        let keys = self.keys.map_or(0.0, |keys| t.spacing.l + measure(keys));
        (measure(&self.words(ui).0) + keys + 2.0 * t.spacing.m).max(self.width)
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let t = theme(ui.ctx());
        let enabled = self.enabled
            && !self.held_off
            && ui.is_enabled()
            && self.state != Some(ButtonState::Disabled);
        let font = FontId::proportional(t.text.body);
        let (shown, access_key) = self.words(ui);
        // The access key underlined while Alt is held; the colour given as it is drawn.
        let underline = access_key.filter(|_| ui.input(|i| i.modifiers.alt));
        let galley =
            (ui.painter()).layout_job(underlined(&shown, underline, &t, Color32::PLACEHOLDER));
        let keys = self.keys.map(|keys| {
            ui.painter()
                .layout_no_wrap(keys.to_owned(), font, Color32::PLACEHOLDER)
        });
        let keys_width = keys.as_ref().map_or(0.0, |k| t.spacing.l + k.size().x);
        let width = galley.size().x + keys_width + 2.0 * t.spacing.m;
        let size = vec2(
            width.max(self.width),
            self.height.unwrap_or(t.sizes.control),
        );
        // A held-off button is allocated enabled, so it takes the focus, and drawn disabled;
        // only one that would be enabled but for that is, never one disabled in itself.
        let focusable = self.held_off
            && self.enabled
            && ui.is_enabled()
            && self.state != Some(ButtonState::Disabled);
        let (rect, response) = allocate(ui, size, enabled || focusable);
        if ui.is_rect_visible(rect) {
            let painter = &undimmed_painter(ui);
            let touch = Touch::of(ui.ctx(), &response, enabled, self.state);
            let plate = if self.primary {
                Plate::Primary
            } else {
                Plate::Default
            };
            paint_plate(painter, rect, plate, touch, &t);
            let left = if self.centred && keys_width == 0.0 {
                rect.center().x - galley.size().x / 2.0
            } else {
                rect.left() + t.spacing.m
            };
            let at = pos2(left, rect.center().y - galley.size().y / 2.0);
            painter.galley(at, galley, words_colour(&t, plate, touch));
            if let Some(keys) = keys {
                let colour = if touch.enabled {
                    t.colors.text_secondary
                } else {
                    t.colors.text_disabled
                };
                let at = pos2(
                    rect.right() - t.spacing.m - keys.size().x,
                    rect.center().y - keys.size().y / 2.0,
                );
                painter.galley(at, keys, colour);
            }
            if self.dot {
                paint_dot(painter, rect.right_top(), &t);
            }
            paint_focus(painter, rect, t.shape.radius, touch, &t);
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &shown));
        if let Some(keys) = self.keys {
            report_shortcut(ui, response.id, keys);
        }
        if let Some((_, key)) = access_key {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_access_key(key.to_string()));
        }
        if let (true, Some(tip)) = (self.held_off, self.tip) {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(tip));
        }
        match self.tip {
            Some(tip) => response.tip(tip).disabled_tip(tip),
            None => response,
        }
    }
}
