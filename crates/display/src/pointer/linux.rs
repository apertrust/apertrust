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

//! Linux's system pointer: its size from the environment, the settings portal, KDE's
//! `kcminputrc` or, on X11, the X resources, and its colours from the theme's arrow
//! (`super`'s docs give the order). Safe Rust: X11 over a connection of x11rb's own, opened
//! for the read and dropped, and the portal over zbus on a thread of its own.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::connection::Connection as _;
use zbus::zvariant::{OwnedValue, Value};

use super::{
    Kde, Portal, Questions, SystemPointer, kcminputrc, sample, settings_size, unread, x11_size,
};

/// How long the portal's each call is waited for, on its own thread.
const PORTAL_TIMEOUT: Duration = Duration::from_millis(500);

/// The theme read where nothing names one.
const DEFAULT_THEME: &str = "default";

pub(super) fn system(window: &impl HasWindowHandle, scale: f32) -> SystemPointer {
    let on_x11 = matches!(
        window.window_handle().map(|handle| handle.as_raw()),
        Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_))
    );
    let (portal, pending) = portal();
    let kde = kde();
    let (size, source) = if on_x11 {
        let (size, source) = x11(env_size());
        (size as f32, source)
    } else {
        let (size, source) = settings_size(env_size(), portal.size, kde.size);
        (size as f32 * scale, source)
    };
    let theme = std::env::var("XCURSOR_THEME")
        .ok()
        .filter(|theme| !theme.is_empty())
        .or(portal.theme)
        .or(kde.theme)
        .unwrap_or_else(|| DEFAULT_THEME.to_owned());
    SystemPointer {
        size,
        colours: arrow(&theme, size),
        pending,
        ..unread(source)
    }
}

/// `XCURSOR_SIZE`, where it holds a size.
fn env_size() -> Option<u32> {
    std::env::var("XCURSOR_SIZE").ok()?.trim().parse().ok()
}

/// What `kcminputrc`, in the user's configuration folder, says, if it is there.
fn kde() -> Kde {
    let folder = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    folder
        .and_then(|folder| std::fs::read_to_string(folder.join("kcminputrc")).ok())
        .map(|text| kcminputrc(&text))
        .unwrap_or_default()
}

/// X11's size in physical pixels, `env` first, over a connection of its own to the display
/// winit opened; 24 where none can be made.
fn x11(env: Option<u32>) -> (u32, &'static str) {
    if let Some(env) = env.filter(|env| *env > 0) {
        return (env, "XCURSOR_SIZE");
    }
    let Ok((connection, screen)) = x11rb::connect(None) else {
        return settings_size(None, None, None);
    };
    let Some(root) = connection.setup().roots.get(screen) else {
        return settings_size(None, None, None);
    };
    let screen = [root.width_in_pixels, root.height_in_pixels];
    let resources = x11rb::resource_manager::new_from_default(&connection).ok();
    let value = |name: &str| {
        let resources = resources.as_ref()?;
        resources.get_value::<u32>(name, "").ok().flatten()
    };
    x11_size(None, value("Xcursor.size"), value("Xft.dpi"), screen)
}

/// The fill and outline of `theme`'s arrow, from its image nearest `size` pixels.
fn arrow(theme: &str, size: f32) -> Option<([u8; 4], [u8; 4])> {
    let theme = xcursor::CursorTheme::load(theme);
    let path = theme
        .load_icon("default")
        .or_else(|| theme.load_icon("left_ptr"))?;
    let images = xcursor::parser::parse_xcursor(&std::fs::read(path).ok()?)?;
    let image = images.iter().min_by(|a, b| {
        (a.size as f32 - size)
            .abs()
            .total_cmp(&(b.size as f32 - size).abs())
    })?;
    sample(&image.pixels_rgba, [image.width, image.height])
}

static QUESTIONS: Mutex<Questions> = Mutex::new(Questions::new());

/// The portal's last answer, none before the first, asking again on a thread of its own
/// where [`Questions::read`] says; and whether a question is under way.
fn portal() -> (Portal, bool) {
    let mut questions = QUESTIONS.lock().unwrap_or_else(PoisonError::into_inner);
    let (answer, ask) = questions.read();
    if ask {
        let started = std::thread::Builder::new()
            .name("pointer portal".into())
            .spawn(|| {
                let answer = read_portal();
                let mut questions = QUESTIONS.lock().unwrap_or_else(PoisonError::into_inner);
                questions.answered(answer);
            });
        if started.is_err() {
            questions.unasked();
        }
    }
    (answer, questions.asking)
}

/// The pointer's size and theme from the settings portal's `org.gnome.desktop.interface`,
/// none of either where the portal does not answer in time.
fn read_portal() -> Portal {
    async_io::block_on(async {
        let bus = match zbus::connection::Builder::session() {
            Ok(builder) => builder.method_timeout(PORTAL_TIMEOUT).build().await,
            Err(error) => Err(error),
        };
        let Ok(bus) = bus else {
            return Portal::default();
        };
        let size = read_one(&bus, "cursor-size").await;
        let theme = read_one(&bus, "cursor-theme").await;
        Portal {
            size: size.as_deref().and_then(portal_size),
            theme: theme.as_deref().and_then(portal_theme),
        }
    })
}

/// One of the settings portal's `org.gnome.desktop.interface` keys.
async fn read_one(bus: &zbus::Connection, key: &str) -> Option<OwnedValue> {
    bus.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Settings"),
        "ReadOne",
        &("org.gnome.desktop.interface", key),
    )
    .await
    .ok()?
    .body()
    .deserialize()
    .ok()
}

/// The value inside however many variants hold it.
fn inside<'a>(mut value: &'a Value<'a>) -> &'a Value<'a> {
    while let Value::Value(inner) = value {
        value = inner.as_ref();
    }
    value
}

/// The size in a portal's reply: GSettings' `cursor-size`, an `i`.
pub(super) fn portal_size(value: &Value<'_>) -> Option<u32> {
    match inside(value) {
        Value::I32(size) => u32::try_from(*size).ok().filter(|size| *size > 0),
        Value::U32(size) => Some(*size).filter(|size| *size > 0),
        _ => None,
    }
}

/// The theme in a portal's reply: GSettings' `cursor-theme`, an `s`.
pub(super) fn portal_theme(value: &Value<'_>) -> Option<String> {
    match inside(value) {
        Value::Str(theme) if !theme.is_empty() => Some(theme.to_string()),
        _ => None,
    }
}
