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

//! The popup service's native side on the Mac (decision 40; `docs/gui.md`, Popups): every
//! plain list a component asks for, a dropdown or a pull-down, is AppKit's menu, through
//! `apertrust-display`. Elsewhere nothing is installed and the design system draws them.
//!
//! The service, [`Native`], takes a request inside the frame and only keeps it: the frame
//! has the window, which [`show`] is given once the frame ends, and AppKit's menu runs
//! later still, from the run loop outside winit's handler (`apertrust_display::pop_up_menu`).
//! Its answer comes back through `popup::answered` once the menu has closed, so a component
//! reads it with `popup::answer` on the next frame, as it reads a drawn popup's. The window
//! keeps the keyboard focus while the menu is open, and the service gives the focus back to
//! the control that opened it, chosen or not.

use std::sync::{Arc, Mutex, PoisonError};

use apertrust_display::{Appearance, KeyEquivalent, MenuEntry, MenuImage, MenuItem, PopUpMenu};
use apertrust_ui::Icon;
use apertrust_ui::popup::{self, Answer, Entry, Kind, Request, Service};
use eframe::egui::{self, Id};
use egui_winit::winit::raw_window_handle::HasWindowHandle;

use crate::platform;

/// The service the app installs on the Mac: it takes every plain list and holds it for
/// [`show`].
#[derive(Clone, Default)]
pub(crate) struct Native {
    asked: Arc<Mutex<Vec<(Id, Request)>>>,
}

impl Native {
    fn asked(&self) -> std::sync::MutexGuard<'_, Vec<(Id, Request)>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Service for Native {
    /// Both kinds today are plain lists; a kind that holds controls, as the slider popup
    /// will, stays drawn, and so does a list that takes typed text or searches, which
    /// AppKit's has no field for, and one whose items have a second line or an accessible name of their
    /// own, which AppKit's menus have no place for. An item's icon is AppKit's item image,
    /// so a list with icons is native.
    fn takes(&self, request: &Request) -> bool {
        matches!(request.kind, Kind::PullDown | Kind::Dropdown)
            && !request.typed
            && request.search.is_none()
            && !request.has_details()
            && !request.has_accessible_names()
    }

    fn open(&self, id: Id, request: Request) {
        let mut asked = self.asked();
        asked.retain(|(open, _)| *open != id);
        asked.push((id, request));
    }

    fn close(&self, id: Id) {
        self.asked().retain(|(open, _)| *open != id);
    }
}

/// Where `ctx` keeps its service, for [`show`].
fn key() -> Id {
    Id::unique("apertrust native popups")
}

/// Installs the native service in `ctx` where the platform has one
/// ([`NATIVE_POPUPS`](crate::platform::NATIVE_POPUPS)), for the window `ctx` draws;
/// elsewhere does nothing, and every popup stays drawn.
pub fn install(ctx: &egui::Context) {
    if !platform::NATIVE_POPUPS {
        return;
    }
    let native = Native::default();
    ctx.data_mut(|d| d.insert_temp(key(), native.clone()));
    popup::install(ctx, Arc::new(native));
}

/// After the frame: hands the menus asked for during it to AppKit, shown in `window`, the
/// one `ctx` draws. Each answers on a later frame; one that cannot be shown is dismissed.
pub fn show(ctx: &egui::Context, window: &impl HasWindowHandle) {
    let Some(native) = ctx.data(|d| d.get_temp::<Native>(key())) else {
        return;
    };
    let asked = std::mem::take(&mut *native.asked());
    if asked.is_empty() {
        return;
    }
    let look = Look::of(ctx);
    for (id, request) in asked {
        let answering = ctx.clone();
        let shown = apertrust_display::pop_up_menu(window, menu(&request, &look), move |chosen| {
            let answer = chosen.map_or(Answer::Dismissed, Answer::Chosen);
            popup::answered(&answering, id, answer);
        });
        match shown {
            Ok(true) => {}
            Ok(false) => popup::answered(ctx, id, Answer::Dismissed),
            Err(e) => {
                tracing::warn!(target: "gpu", "popup menu not shown: {e}");
                popup::answered(ctx, id, Answer::Dismissed);
            }
        }
    }
}

/// What a menu takes from the interface.
struct Look {
    /// egui's points to the window's: the interface's scale.
    scale: f32,
    /// egui's points to the screen's pixels: the interface's scale times the screen's.
    pixels_per_point: f32,
    appearance: Appearance,
    /// Space as the keymap spells it, translated.
    space: String,
    /// An item's icon's side in egui's points, as the drawn popup draws it.
    icon: f32,
}

impl Look {
    /// Light for the light theme, dark for the dark, grey and high-contrast ones
    /// (`docs/gui.md`, Popups: Appearance).
    fn of(ctx: &egui::Context) -> Look {
        let theme = apertrust_ui::theme(ctx);
        Look {
            scale: ctx.zoom_factor(),
            pixels_per_point: ctx.pixels_per_point(),
            appearance: if theme.dark {
                Appearance::Dark
            } else {
                Appearance::Light
            },
            space: apertrust_ui::translator(ctx).text("key-space"),
            icon: theme.sizes.icon_large,
        }
    }
}

/// `request` as AppKit's menu: its anchor in the window's points, a dropdown's checked
/// option over the control, a pull-down under it.
fn menu(request: &Request, look: &Look) -> PopUpMenu {
    let anchor = request.anchor;
    let scale = f64::from(look.scale);
    let points = |v: f32| f64::from(v) * scale;
    PopUpMenu {
        entries: entries(&request.entries, true, look),
        anchor: [
            points(anchor.left()),
            points(anchor.top()),
            points(anchor.width()),
            points(anchor.height()),
        ],
        over: match request.kind {
            Kind::Dropdown => request.checked(),
            Kind::PullDown | Kind::Slider | Kind::Grid => None,
        },
        appearance: look.appearance,
        scale,
    }
}

/// The lines of a level, at the `top` or not: a submenu's `&` marks an access key only at
/// the top, where AppKit has none, so it is taken out there.
fn entries(lines: &[Entry], top: bool, look: &Look) -> Vec<MenuEntry> {
    lines
        .iter()
        .map(|entry| match entry {
            Entry::Item(item) => MenuEntry::Item(menu_item(item, look)),
            Entry::Separator => MenuEntry::Separator,
            // AppKit's way before its section headers: a line that cannot be chosen.
            Entry::Heading(text) | Entry::Group(text) => MenuEntry::Item(MenuItem {
                id: String::new(),
                title: text.clone(),
                image: None,
                enabled: false,
                on: false,
                tip: None,
                keys: None,
                alternate: None,
                indent: 0,
            }),
            Entry::Submenu(submenu) => MenuEntry::Submenu {
                title: if top {
                    submenu.shown()
                } else {
                    submenu.text.clone()
                },
                indent: submenu.indent,
                entries: entries(&submenu.entries, false, look),
            },
        })
        .collect()
}

/// An item as AppKit's, with its icon's image and its alternate, which AppKit shows in its
/// place while Option is held.
fn menu_item(item: &popup::Item, look: &Look) -> MenuItem {
    MenuItem {
        id: item.id.clone(),
        title: item.text.clone(),
        image: item.icon.and_then(|icon| image(icon, look)),
        enabled: item.enabled,
        on: item.checked == Some(true),
        tip: item.tip.clone(),
        keys: item
            .shortcut
            .as_deref()
            .and_then(|keys| key_equivalent(keys, &look.space)),
        alternate: (item.alternate.as_deref()).map(|other| Box::new(menu_item(other, look))),
        indent: item.indent,
    }
}

/// `icon` as AppKit's template image: white, the side the drawn popup gives it, in the
/// screen's pixels, so it is as sharp; AppKit tints it with the item's words. None where
/// it cannot be rendered, the item then shown with its words alone.
fn image(icon: Icon, look: &Look) -> Option<MenuImage> {
    let pixels = (look.icon * look.pixels_per_point).round().max(1.0) as u32;
    let rgba = icon.rgba(pixels, look.icon)?;
    let points = f64::from(look.icon * look.scale);
    Some(MenuImage {
        rgba,
        pixels: [pixels; 2],
        points: [points; 2],
    })
}

/// Keys as the Mac's keymap spells them (`Shift+Cmd+Z`, `actions::Shortcut::spell`) as
/// AppKit's key equivalent, which it shows in its glyphs; `space` is Space's translated
/// name. None for keys it cannot show, which the item then shows none for.
fn key_equivalent(spelt: &str, space: &str) -> Option<KeyEquivalent> {
    // The key follows the last +, or is + itself after another (`Cmd++`).
    let (names, key) = match spelt.strip_suffix('+') {
        Some("") => ("", "+"),
        Some(names) if names.ends_with('+') => (&names[..names.len() - 1], "+"),
        _ => spelt.rsplit_once('+').unwrap_or(("", spelt)),
    };
    let mut keys = KeyEquivalent {
        key: String::new(),
        command: false,
        shift: false,
        option: false,
        control: false,
    };
    for name in names.split('+').filter(|name| !name.is_empty()) {
        match name {
            "Cmd" => keys.command = true,
            "Shift" => keys.shift = true,
            "Option" => keys.option = true,
            "Ctrl" => keys.control = true,
            _ => return None,
        }
    }
    keys.key = match key {
        "Return" => KeyEquivalent::RETURN.to_owned(),
        "Tab" => KeyEquivalent::TAB.to_owned(),
        "Escape" => KeyEquivalent::ESCAPE.to_owned(),
        "Delete" => KeyEquivalent::BACKSPACE.to_owned(),
        "Forward Delete" => KeyEquivalent::DELETE.to_owned(),
        "↑" => KeyEquivalent::UP.to_owned(),
        "↓" => KeyEquivalent::DOWN.to_owned(),
        "←" => KeyEquivalent::LEFT.to_owned(),
        "→" => KeyEquivalent::RIGHT.to_owned(),
        "Home" => KeyEquivalent::HOME.to_owned(),
        "End" => KeyEquivalent::END.to_owned(),
        "PageUp" => KeyEquivalent::PAGE_UP.to_owned(),
        "PageDown" => KeyEquivalent::PAGE_DOWN.to_owned(),
        // egui spells Minus with the minus sign.
        "\u{2212}" => "-".to_owned(),
        _ if key == space => " ".to_owned(),
        _ => {
            let function = key
                .strip_prefix('F')
                .filter(|n| !n.is_empty())
                .and_then(|n| n.parse().ok())
                .and_then(KeyEquivalent::function);
            let mut chars = key.chars();
            match (function, chars.next(), chars.next()) {
                (Some(function), ..) => function,
                (None, Some(c), None) => c.to_lowercase().collect(),
                _ => return None,
            }
        }
    };
    Some(keys)
}

#[cfg(test)]
mod tests;
