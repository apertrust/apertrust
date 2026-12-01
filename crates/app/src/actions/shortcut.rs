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

//! A shortcut, the keys an action has by default, and their text forms.

use apertrust_ui::Translator;
use eframe::egui::{Key, Modifiers, os::OperatingSystem};

/// One key with its modifiers. Ctrl here is [`Modifiers::COMMAND`], Cmd on macOS. A Mac's
/// Control key is [`Modifiers::CTRL`], so Control+Cmd, as in Control+Cmd+F, is `CTRL` with
/// [`Modifiers::MAC_CMD`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: Key,
}

/// A default key, on every platform or on some.
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub(super) shortcut: Shortcut,
    pub(super) on: Platforms,
}

/// The platforms a default key, or a menu's item, belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platforms {
    All,
    Mac,
    /// Windows and Linux.
    NotMac,
    Windows,
    /// Linux and every other platform but the Mac and Windows.
    Linux,
}

impl Platforms {
    pub fn includes(self, os: OperatingSystem) -> bool {
        let mac = os == OperatingSystem::Mac;
        let windows = os == OperatingSystem::Windows;
        match self {
            Platforms::All => true,
            Platforms::Mac => mac,
            Platforms::NotMac => !mac,
            Platforms::Windows => windows,
            Platforms::Linux => !mac && !windows,
        }
    }
}

pub(super) const fn bind(modifiers: Modifiers, key: Key) -> Binding {
    Binding {
        shortcut: Shortcut { modifiers, key },
        on: Platforms::All,
    }
}

pub(super) const fn plain(key: Key) -> Binding {
    bind(Modifiers::NONE, key)
}

pub(super) const fn command(key: Key) -> Binding {
    bind(Modifiers::COMMAND, key)
}

pub(super) const fn command_shift(key: Key) -> Binding {
    bind(Modifiers::COMMAND.plus(Modifiers::SHIFT), key)
}

impl Binding {
    pub(super) const fn only(mut self, on: Platforms) -> Binding {
        self.on = on;
        self
    }

    pub(super) fn applies(&self, os: OperatingSystem) -> bool {
        self.on.includes(os)
    }
}

impl Shortcut {
    /// The keys as settings keep them, the same on every platform: `Ctrl+Shift+Z`. Ctrl is
    /// the platform's command key, Cmd on macOS, and Meta a Mac's Control key, as in Qt's
    /// portable form; they come in the order Ctrl, Meta, Alt, Shift, then the key by
    /// egui's name (`Comma`, `Plus`, `F6`, `Up`), so a + never stands for a key. `os` says
    /// what the modifiers mean: off a Mac, egui reports Ctrl as both `ctrl` and `command`.
    pub fn text(self, os: OperatingSystem) -> String {
        let m = self.modifiers;
        let mac = os == OperatingSystem::Mac;
        let names = [
            (m.command || m.mac_cmd || (m.ctrl && !mac), "Ctrl"),
            (m.ctrl && mac, "Meta"),
            (m.alt, "Alt"),
            (m.shift, "Shift"),
        ];
        let mut parts: Vec<&str> = names
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, name)| *name)
            .collect();
        parts.push(self.key.name());
        parts.join("+")
    }

    /// Reads [`Shortcut::text`]'s form, forgiving what a person types: the modifiers in
    /// any order and case, Cmd for Ctrl and Option for Alt, spaces around the +, the key
    /// by its name in any case or by its symbol (`Ctrl+,`, `Ctrl++`). None when it is not
    /// one key with modifiers egui knows.
    pub fn parse(text: &str) -> Option<Shortcut> {
        let text = text.trim();
        // The key is what follows the last +, or + itself after another (`Ctrl + +`).
        let (names, key) = match text.strip_suffix('+').map(str::trim_end) {
            Some("") => ("", "+"),
            Some(names) if names.ends_with('+') => (&names[..names.len() - 1], "+"),
            _ => text.rsplit_once('+').unwrap_or(("", text)),
        };
        let mut modifiers = Modifiers::NONE;
        for name in names.split('+').map(str::trim).filter(|n| !n.is_empty()) {
            match name.to_ascii_lowercase().as_str() {
                "ctrl" | "cmd" | "command" => modifiers.command = true,
                "meta" => modifiers.ctrl = true,
                "alt" | "option" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                _ => return None,
            }
        }
        let key = key.trim();
        let key = Key::from_name(key).or_else(|| {
            Key::ALL
                .iter()
                .copied()
                .find(|k| k.name().eq_ignore_ascii_case(key))
        })?;
        Some(Shortcut { modifiers, key })
    }

    /// The keys as the platform writes them: `Ctrl+Shift+Z`, and on macOS `Shift+Cmd+Z`,
    /// with the modifiers in Apple's order. Modifiers are spelt out on macOS too, since
    /// IBM Plex Sans has no ⌘, ⇧, ⌥ or ⌃. Names printed on the keys stay as printed;
    /// Space, printed nowhere, is translated.
    pub fn spell(self, os: OperatingSystem, tr: &Translator) -> String {
        let m = self.modifiers;
        let mac = os == OperatingSystem::Mac;
        let mut parts: Vec<String> = Vec::new();
        let mut add = |on: bool, name: &str| {
            if on {
                parts.push(name.to_owned());
            }
        };
        if mac {
            add(m.ctrl, "Ctrl");
            add(m.alt, "Option");
            add(m.shift, "Shift");
            add(m.command || m.mac_cmd, "Cmd");
        } else {
            add(m.ctrl || m.command, "Ctrl");
            add(m.alt, "Alt");
            add(m.shift, "Shift");
        }
        parts.push(match self.key {
            Key::Space => tr.text("key-space"),
            // As darktable and the keys print it.
            Key::Escape => "Esc".to_owned(),
            Key::Backspace if mac => "Delete".to_owned(),
            Key::Delete if mac => "Forward Delete".to_owned(),
            Key::Enter if mac => "Return".to_owned(),
            // egui's own arrows are symbols IBM Plex Sans lacks.
            Key::ArrowLeft => "←".to_owned(),
            Key::ArrowRight => "→".to_owned(),
            Key::ArrowUp => "↑".to_owned(),
            Key::ArrowDown => "↓".to_owned(),
            key => key.symbol_or_name().to_owned(),
        });
        parts.join("+")
    }
}

#[cfg(test)]
mod tests;
