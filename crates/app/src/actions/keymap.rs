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

//! The keymap, each action's keys, and the rules that match a press with a shortcut.

use std::collections::BTreeMap;

use apertrust_ui::Translator;
use eframe::egui::{Key, Modifiers, os::OperatingSystem};

use super::{ActionId, Registry, Scope, Shortcut};

/// The operating systems a default key is checked on, each of which has its own matching
/// rules ([`conflict`]): the Mac, Windows and the rest.
pub const PLATFORMS: [OperatingSystem; 3] = [
    OperatingSystem::Mac,
    OperatingSystem::Windows,
    OperatingSystem::Nix,
];

/// Each action's keys: the platform's defaults, with the user's own from settings in
/// their place.
#[derive(Clone, Debug)]
pub struct Keymap {
    os: OperatingSystem,
    keys: Vec<(ActionId, Vec<Shortcut>)>,
    /// What settings keep of the keys: each action's that differ from the defaults, in
    /// [`Shortcut::text`]'s form, and every override [`Keymap::load`] refused, as it was
    /// read.
    overrides: BTreeMap<String, Vec<String>>,
}

/// The registry's actions with the keymap's keys bound to them, the pair what shows an
/// action with its key, or reads a key into its action, is lent together: the menus and the
/// keys read each frame.
#[derive(Clone, Copy)]
pub struct Bound<'a> {
    pub registry: &'a Registry,
    pub keymap: &'a Keymap,
}

impl Keymap {
    /// The default keys on `os` of `registry`'s actions.
    pub fn defaults(registry: &Registry, os: OperatingSystem) -> Keymap {
        Keymap {
            os,
            keys: (registry.all())
                .map(|a| {
                    let keys = a.keys.iter().filter(|b| b.applies(os));
                    (a.id, keys.map(|b| b.shortcut).collect())
                })
                .collect(),
            overrides: BTreeMap::new(),
        }
    }

    /// The defaults on `os` of `registry`'s actions with the keys settings keep in their
    /// place, by action id, and why any was refused. An override is refused when it names
    /// no action or a hidden one, whose keys are fixed (`Action::hidden`), holds text that
    /// is no key, holds a key egui keeps for the clipboard
    /// ([`clipboard`]) or one that opens the menu button's menu (F10, or Alt with a letter:
    /// [`opens_menu`]), or holds a key that one press can be with another action's where
    /// both work: in one scope, or in a view and the app ([`conflict`]). Two overrides that
    /// clash are both refused; a clash the defaults already have stays, as Ctrl++ with
    /// Ctrl+1 on a Czech keyboard. A refused override leaves its action its default keys.
    /// Every override stays in
    /// [`Keymap::overrides`] as it was read, so that a file another platform or version
    /// wrote keeps it until the user changes the action.
    pub fn load(
        registry: &Registry,
        os: OperatingSystem,
        overrides: &BTreeMap<String, Vec<String>>,
    ) -> (Keymap, Vec<String>) {
        let defaults = Keymap::defaults(registry, os);
        let mut warnings = Vec::new();
        let mut refused = BTreeMap::new();
        let mut wanted: Vec<(ActionId, Vec<Shortcut>)> = Vec::new();
        for (name, texts) in overrides {
            let Some(action) = registry.named(name) else {
                warnings.push(format!("keys.{name}: no action has this id; kept, unused"));
                refused.insert(name.clone(), texts.clone());
                continue;
            };
            if action.hidden() {
                warnings.push(format!(
                    "keys.{name}: its keys are fixed; default keys kept"
                ));
                refused.insert(name.clone(), texts.clone());
                continue;
            }
            match texts
                .iter()
                .map(|text| Shortcut::parse(text).ok_or(text))
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(keys) => match keys
                    .iter()
                    .find_map(|k| kept(&defaults, action.id, *k).map(|why| (k, why)))
                {
                    None => wanted.push((action.id, keys)),
                    Some((key, why)) => {
                        warnings.push(format!(
                            "keys.{name}: {} {why}; default keys kept",
                            key.text(os)
                        ));
                        refused.insert(name.clone(), texts.clone());
                    }
                },
                Err(text) => {
                    warnings.push(format!(
                        "keys.{name}: \"{text}\" is no key; default keys kept"
                    ));
                    refused.insert(name.clone(), texts.clone());
                }
            }
        }
        // Refusing one override gives its action back its defaults, which may clash with
        // another override: refuse until nothing clashes.
        loop {
            let mut keymap = defaults.clone();
            for (id, keys) in &wanted {
                keymap.set(registry, *id, keys.clone());
            }
            let clashes: Vec<(usize, ActionId, Shortcut)> = wanted
                .iter()
                .enumerate()
                .filter_map(|(i, (id, keys))| {
                    clash(registry, &keymap, &defaults, *id, keys)
                        .map(|(other, key)| (i, other, key))
                })
                .collect();
            if clashes.is_empty() {
                // As read, not in this platform's reading: a Mac's Ctrl+Meta+F read on
                // Linux stays so until the user changes it.
                for (id, _) in &wanted {
                    keymap
                        .overrides
                        .insert(id.0.to_owned(), overrides[id.0].clone());
                }
                keymap.overrides.extend(refused);
                return (keymap, warnings);
            }
            for (i, other, key) in clashes.into_iter().rev() {
                let (id, _) = wanted.remove(i);
                warnings.push(format!(
                    "keys.{}: {} clashes with {}; default keys kept",
                    id.0,
                    key.text(os),
                    other.0,
                ));
                refused.insert(id.0.to_owned(), overrides[id.0].clone());
            }
        }
    }

    pub fn keys(&self, id: ActionId) -> &[Shortcut] {
        self.keys
            .iter()
            .find(|(a, _)| *a == id)
            .map_or(&[], |(_, keys)| keys.as_slice())
    }

    /// Gives `id` `keys` in place of the ones it has, `registry`'s defaults saying whether
    /// settings keep them; none leaves it without a key. It checks nothing: [`conflict`]
    /// says whether another action has one of them.
    pub fn set(&mut self, registry: &Registry, id: ActionId, keys: Vec<Shortcut>) {
        let os = self.os;
        let Some((_, own)) = self.keys.iter_mut().find(|(a, _)| *a == id) else {
            return;
        };
        let texts = |keys: &[Shortcut]| keys.iter().map(|k| k.text(os)).collect::<Vec<_>>();
        if texts(&keys) == texts(Keymap::defaults(registry, os).keys(id)) {
            self.overrides.remove(id.0);
        } else {
            self.overrides.insert(id.0.to_owned(), texts(&keys));
        }
        *own = keys;
    }

    /// What settings keep of the keys: each action's that differ from the defaults, and
    /// every override [`Keymap::load`] refused, as it was read.
    pub fn overrides(&self) -> &BTreeMap<String, Vec<String>> {
        &self.overrides
    }

    /// The first of `id`'s keys, as `os` writes them, for its tooltip.
    pub fn tip(&self, id: ActionId, os: OperatingSystem, tr: &Translator) -> Option<String> {
        self.keys(id).first().map(|s| s.spell(os, tr))
    }
}

/// Another of `registry`'s actions whose keys in `keymap` one press can share with one of
/// `keys`, `id`'s, where both actions work at once, and that key. A clash the defaults
/// already have does not count.
fn clash(
    registry: &Registry,
    keymap: &Keymap,
    defaults: &Keymap,
    id: ActionId,
    keys: &[Shortcut],
) -> Option<(ActionId, Shortcut)> {
    let os = keymap.os;
    let scope = registry.action(id)?.scope;
    let default = |a: ActionId, key: Shortcut| {
        let text = key.text(os);
        defaults.keys(a).iter().any(|d| d.text(os) == text)
    };
    (registry.all())
        .filter(|other| other.id != id && together(scope, other.scope))
        .find_map(|other| {
            keys.iter().find_map(|&key| {
                keymap
                    .keys(other.id)
                    .iter()
                    .any(|&theirs| {
                        conflict(key, theirs, os)
                            && !(default(id, key) && default(other.id, theirs))
                    })
                    .then_some((other.id, key))
            })
        })
}

/// Whether keys of the two scopes work at once: the same scope, or the app and a view,
/// where the view's key would hide the app's.
fn together(a: Scope, b: Scope) -> bool {
    a == b || a == Scope::App || b == Scope::App
}

/// Whether egui-winit turns a press of `key` into a clipboard event on `os`, so that no
/// action ever sees it: the command key alone with C, X or V, the Copy, Cut and Paste
/// keys, and on Windows Ctrl+Insert, Shift+Insert and Shift+Delete with any other keys.
pub fn clipboard(key: Shortcut, os: OperatingSystem) -> bool {
    let m = held(key.modifiers, os == OperatingSystem::Mac);
    let command_only = m.command && !m.alt && !m.shift;
    let windows = os == OperatingSystem::Windows;
    matches!(key.key, Key::Copy | Key::Cut | Key::Paste)
        || (command_only && matches!(key.key, Key::C | Key::X | Key::V))
        || (windows && m.ctrl && key.key == Key::Insert)
        || (windows && m.shift && matches!(key.key, Key::Insert | Key::Delete))
}

/// Whether a press of `key` opens the menu button's menu at a top-level menu on `os`, and
/// so is kept from every action: on Windows and Linux, Alt alone with a letter, which is a
/// top-level menu's access key or may be one in another language (decision 39).
pub fn opens_menu(key: Shortcut, os: OperatingSystem) -> bool {
    os != OperatingSystem::Mac && alt_only(key.modifiers) && is_letter(key.key)
}

/// Why `id` may not have `key` on the platform of `defaults`, its default keys, if it is
/// kept from it: the clipboard's keys, and the keys that open the menu button's menu, Alt
/// with a letter and the menu action's own, F10 on Linux, whatever keys that action is
/// given.
fn kept(defaults: &Keymap, id: ActionId, key: Shortcut) -> Option<&'static str> {
    let os = defaults.os;
    let menu_key = || {
        id != ActionId::MENU
            && defaults
                .keys(ActionId::MENU)
                .iter()
                .any(|m| conflict(*m, key, os))
    };
    if clipboard(key, os) {
        Some("is the clipboard's")
    } else if opens_menu(key, os) || menu_key() {
        Some("opens the menus")
    } else {
        None
    }
}

fn alt_only(m: Modifiers) -> bool {
    m.alt && !m.shift && !m.ctrl && !m.command && !m.mac_cmd
}

impl Shortcut {
    /// Whether a key pressed with `pressed` held is this shortcut. Alt and Shift must
    /// match, except that an extra Shift is allowed on keys whose symbol needs it on many
    /// layouts (+ is Shift and = on a US keyboard). On macOS Cmd and Control are told
    /// apart; elsewhere egui reports Ctrl as both `ctrl` and `command`.
    pub(super) fn matches(self, key: Key, pressed: Modifiers, mac: bool) -> bool {
        self.key == key && same_modifiers(pressed, self.modifiers, key, mac)
    }

    /// Whether a key pressed on `physical` with `pressed` held is this shortcut with Shift
    /// exactly as it names it, + typed with Shift being the = key with Shift, as on a US
    /// keyboard, where Ctrl++ is Ctrl+Shift+=. Such a shortcut wins over one the extra
    /// Shift allows.
    pub(super) fn matches_exactly(
        self,
        key: Key,
        physical: Option<Key>,
        pressed: Modifiers,
        mac: bool,
    ) -> bool {
        let keys = [key, under_plus(key, physical, pressed)];
        keys.iter().any(|&key| self.matches(key, pressed, mac))
            && pressed.shift == self.modifiers.shift
    }
}

/// The key a press of `key` on `physical` with `pressed` held was made on, for a shortcut
/// naming Shift exactly: the = key, where `key` is a + typed with Shift, as on the layouts
/// where it needs Shift, the US, Dvorak and AZERTY among them; else `key` itself. The
/// keypad's +, a key of its own that egui reports as the physical +, stays +.
fn under_plus(key: Key, physical: Option<Key>, pressed: Modifiers) -> Key {
    if key == Key::Plus && pressed.shift && physical != Some(Key::Plus) {
        Key::Equals
    } else {
        key
    }
}

pub(super) fn same_modifiers(pressed: Modifiers, wanted: Modifiers, key: Key, mac: bool) -> bool {
    const SHIFTED: [Key; 7] = [
        Key::Plus,
        Key::Colon,
        Key::Questionmark,
        Key::Exclamationmark,
        Key::Pipe,
        Key::OpenCurlyBracket,
        Key::CloseCurlyBracket,
    ];
    let shift = pressed.shift == wanted.shift || (pressed.shift && SHIFTED.contains(&key));
    // The platform's command key, and a Mac's Control key.
    let commands = |m: Modifiers| {
        if mac {
            (m.command || m.mac_cmd, m.ctrl)
        } else {
            (m.command || m.mac_cmd || m.ctrl, false)
        }
    };
    shift && pressed.alt == wanted.alt && commands(pressed) == commands(wanted)
}

pub(super) fn is_function_key(key: Key) -> bool {
    matches!(key.name().as_bytes(), [b'F', b'1'..=b'9', ..])
}

pub(super) fn is_letter(key: Key) -> bool {
    matches!(key.name().as_bytes(), [b'A'..=b'Z'])
}

pub(super) fn is_digit(key: Key) -> bool {
    matches!(key.name().as_bytes(), [b'0'..=b'9'])
}

fn is_symbol(key: Key) -> bool {
    matches!(
        key,
        Key::Colon
            | Key::Comma
            | Key::Minus
            | Key::Period
            | Key::Plus
            | Key::Equals
            | Key::Semicolon
            | Key::Backslash
            | Key::Slash
            | Key::Pipe
            | Key::Questionmark
            | Key::Exclamationmark
            | Key::OpenBracket
            | Key::CloseBracket
            | Key::OpenCurlyBracket
            | Key::CloseCurlyBracket
            | Key::Backtick
            | Key::Quote
    )
}

/// The digit under a symbol a press typed on the number row, as AZERTY types `'` on the 4
/// key.
pub(super) fn digit_under(key: Key, physical: Option<Key>) -> Option<Key> {
    physical.filter(|p| is_digit(*p) && is_symbol(key))
}

/// Symbols that known layouts type on a digit key without Shift, with the digit: French
/// AZERTY's `'` on 4 and `-` on 6, Belgian AZERTY's `!` on 8, and Czech and Slovak `+` on 1.
/// A key bound to the symbol and one bound to the digit are then one press ([`conflict`]).
const ON_DIGITS: [(Key, Key); 4] = [
    (Key::Quote, Key::Num4),
    (Key::Minus, Key::Num6),
    (Key::Exclamationmark, Key::Num8),
    (Key::Plus, Key::Num1),
];

/// Symbols that known layouts type on a digit key with Shift, with the digit: German's `=`
/// on 0. A key bound to the symbol with Shift and one bound to the digit with Shift are then
/// one press ([`conflict`]), the digit winning.
const SHIFTED_ON_DIGITS: [(Key, Key); 1] = [(Key::Equals, Key::Num0)];

/// Whether `typed`, what a press of the letter `key` typed, is another key's: a Latin
/// letter not its own, as AltGr's ę, or no letter at all, as @ or €. A letter of another
/// alphabet is the layout's own letter on that key, as у on a Ukrainian keyboard.
pub(super) fn typed_elsewhere(key: Key, typed: &str) -> bool {
    if typed.to_lowercase() == key.name().to_lowercase() {
        return false;
    }
    !typed.chars().all(|c| c.is_alphabetic() && !is_latin(c))
}

/// Latin letters, accented or not, and the letters Unicode puts before Greek (µ, ª, º).
fn is_latin(c: char) -> bool {
    c < '\u{0370}'
        || matches!(
            c,
            '\u{1E00}'..='\u{1EFF}'
                | '\u{2C60}'..='\u{2C7F}'
                | '\u{A720}'..='\u{A7FF}'
                | '\u{AB30}'..='\u{AB6F}'
                | '\u{FF21}'..='\u{FF3A}'
                | '\u{FF41}'..='\u{FF5A}'
        )
}

/// The modifiers egui reports while `m` is held: off a Mac, Ctrl is both `ctrl` and
/// `command`; on one, Cmd is both `mac_cmd` and `command`.
pub(super) fn held(m: Modifiers, mac: bool) -> Modifiers {
    let command = m.command || m.mac_cmd || (!mac && m.ctrl);
    Modifiers {
        alt: m.alt,
        shift: m.shift,
        ctrl: if mac { m.ctrl } else { command },
        mac_cmd: mac && command,
        command,
    }
}

/// Whether one press can be both `a` and `b` on `os`, by the rules [`read`] matches with:
/// the same key with modifiers each accepts of the other (on Windows, Ctrl and Command of
/// one letter; Ctrl++ and Ctrl+Shift++), + with Shift as the = key with Shift (Ctrl++ and
/// Ctrl+Shift+= on a US keyboard, where the one naming Shift wins), or a symbol a known
/// layout types on the other's digit ([`ON_DIGITS`], and with Shift [`SHIFTED_ON_DIGITS`]),
/// where the digit wins. [`Keymap::load`] refuses an override with it, and rebinding in
/// Settings will warn with it.
///
/// [`read`]: super::read
pub fn conflict(a: Shortcut, b: Shortcut, os: OperatingSystem) -> bool {
    // The = key with Shift types + on the layouts where + needs Shift.
    let typed = |s: Shortcut| match s.key {
        Key::Equals if s.modifiers.shift => Shortcut {
            key: Key::Plus,
            ..s
        },
        _ => s,
    };
    one_press(a, b, os) || one_press(typed(a), b, os) || one_press(a, typed(b), os)
}

/// Whether one press can be both `a` and `b` on `os`, the keys as typed ([`conflict`]).
fn one_press(a: Shortcut, b: Shortcut, os: OperatingSystem) -> bool {
    let mac = os == OperatingSystem::Mac;
    let accepts = |pressed: Shortcut, wanted: Shortcut| {
        same_modifiers(
            held(pressed.modifiers, mac),
            wanted.modifiers,
            wanted.key,
            mac,
        )
    };
    let pair =
        |pairs: &[(Key, Key)]| pairs.contains(&(a.key, b.key)) || pairs.contains(&(b.key, a.key));
    let shifted = a.modifiers.shift && b.modifiers.shift;
    let keys = a.key == b.key || pair(&ON_DIGITS) || (shifted && pair(&SHIFTED_ON_DIGITS));
    keys && (accepts(a, b) || accepts(b, a))
}

#[cfg(test)]
mod tests;
