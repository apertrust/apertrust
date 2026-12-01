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

//! The Mac's menu bar ([`NativeMenus`]): [`super::bar::MENUS`] built with muda once the
//! window exists, updated each frame only where something changed, and its choices sent
//! down a channel to run in `App::logic` (decision 39).

use std::str::FromStr;
use std::sync::{Arc, mpsc};

use apertrust_ui::{Locale, Translator, translator};
use eframe::egui::{self, Key, os::OperatingSystem};
use muda::accelerator::{Key as Logical, KeyAccelerator, Modifiers as Held, NamedKey};
use muda::{CheckMenuItem, IsMenuItem, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};

use super::bar::{
    Entry, Listed, Lists, Role, Shown, Steps, System, groups, listed, lists, menus, names_a_step,
    runs, shown, words,
};
use crate::actions::{ActionId, Focus, Keymap, Registry, Shortcut, State};

/// The Mac's menu bar, built from [`super::bar::MENUS`] once the window exists, on the main
/// thread, and handed to AppKit in place of winit's default menu.
pub struct NativeMenus {
    /// Kept: dropping it would take the menu bar from AppKit.
    bar: muda::Menu,
    /// Each action's item, with what it shows now.
    items: Vec<Placed>,
    /// The menus whose items follow what the app hands in, Open Recent and View ›
    /// Workspace, each built afresh as what it shows changes.
    listing: Vec<Listing>,
    /// The menus' titles and the system's items, by their message ids.
    titles: Vec<(&'static str, Titled)>,
    /// The language the words are in.
    locale: Locale,
    /// The ids of the items chosen, from muda's event handler, each with whether a
    /// key's repeat chose it.
    chosen: mpsc::Receiver<(MenuId, bool)>,
    /// Whether a key muda refused has been reported.
    refused: bool,
}

/// An action's item, where it sits and what it shows.
struct Placed {
    id: ActionId,
    item: ActionItem,
    menu: Submenu,
    position: usize,
    shown: Shown,
    words: String,
}

enum Titled {
    Menu(Submenu),
    System(PredefinedMenuItem),
}

enum ActionItem {
    Plain(MenuItem),
    Checked(CheckMenuItem),
}

impl ActionItem {
    fn as_item(&self) -> &dyn IsMenuItem {
        match self {
            Self::Plain(item) => item,
            Self::Checked(item) => item,
        }
    }

    fn set_text(&self, text: &str) {
        match self {
            Self::Plain(item) => item.set_text(text),
            Self::Checked(item) => item.set_text(text),
        }
    }

    fn set_enabled(&self, enabled: bool) {
        match self {
            Self::Plain(item) => item.set_enabled(enabled),
            Self::Checked(item) => item.set_enabled(enabled),
        }
    }

    fn set_key_accelerator(&self, key: Option<KeyAccelerator>) -> muda::Result<()> {
        match self {
            Self::Plain(item) => item.set_key_accelerator(key),
            Self::Checked(item) => item.set_key_accelerator(key),
        }
    }
}

/// A menu whose items follow what the app hands in, with what it shows now, none until
/// it is first filled.
struct Listing {
    menu: &'static super::bar::Menu,
    submenu: Submenu,
    shown: Option<Vec<Listed>>,
    /// Its check items, each with whether it is checked now: muda toggles one as it is
    /// chosen, before the app hears of it, so each update puts every check back, as
    /// [`Placed`]'s are, a choice of the workspace shown changing nothing else.
    checks: Vec<(CheckMenuItem, bool)>,
}

impl Listing {
    /// Puts `listed` in place of its items: the actions', the recents' and the
    /// workspaces' items, by their actions' ids, one with a check mark as a check
    /// item, and the lines. A key muda cannot set is left out.
    fn fill(&mut self, listed: &[Listed]) -> muda::Result<()> {
        while self.submenu.remove_at(0).is_some() {}
        self.checks.clear();
        for listed in listed {
            match listed {
                Listed::Item {
                    id,
                    words,
                    shown,
                    checked,
                    ..
                } => {
                    let key = shown.key.and_then(key_equivalent);
                    let (enabled, id) = (shown.enabled, id.0);
                    if let Some(checked) = checked {
                        let item = CheckMenuItem::with_id(id, words, enabled, *checked, None);
                        if key.is_some() {
                            item.set_key_accelerator(key)?;
                        }
                        self.submenu.append(&item)?;
                        self.checks.push((item, *checked));
                    } else {
                        let item = MenuItem::with_id(id, words, enabled, None);
                        if key.is_some() {
                            item.set_key_accelerator(key)?;
                        }
                        self.submenu.append(&item)?;
                    }
                }
                Listed::Separator => {
                    self.submenu.append(&PredefinedMenuItem::separator())?;
                }
            }
        }
        Ok(())
    }

    /// Puts each check item's mark back as last filled, whatever a choice of it did.
    fn recheck(&self) {
        for (item, checked) in &self.checks {
            item.set_checked(*checked);
        }
    }
}

impl NativeMenus {
    /// Builds the menu bar in the interface's language and hands it to AppKit, the
    /// Window and Help menus as such, each item named by `registry`'s action; None,
    /// with a warning, if muda fails. Its items rest, disabled and without keys, until
    /// the first [`NativeMenus::update`].
    pub fn install(ctx: &egui::Context, registry: &Registry) -> Option<NativeMenus> {
        let built = NativeMenus::build(ctx, registry);
        if let Err(e) = &built {
            tracing::warn!(target: "gpu", "menu bar not built: {e}");
        }
        built.ok()
    }

    fn build(ctx: &egui::Context, registry: &Registry) -> muda::Result<NativeMenus> {
        let tr = translator(ctx);
        let (sender, chosen) = mpsc::channel();
        let mut built = NativeMenus {
            bar: muda::Menu::new(),
            items: Vec::new(),
            listing: Vec::new(),
            titles: Vec::new(),
            locale: tr.locale(),
            chosen,
            refused: false,
        };
        let mut roles = Vec::new();
        for menu in menus(OperatingSystem::Mac) {
            let submenu = built.submenu(menu, registry, &tr)?;
            built.bar.append(&submenu)?;
            roles.push((menu.role, submenu));
        }
        built.bar.init_for_nsapp();
        // Once the bar is the app's: muda finds them in it.
        for (role, submenu) in &roles {
            match role {
                Role::Window => submenu.set_as_windows_menu_for_nsapp(),
                Role::Help => submenu.set_as_help_menu_for_nsapp(),
                Role::App | Role::Plain => {}
            }
        }
        // A choice wakes egui as an engine event does, and runs after the next frame.
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            // Now, while AppKit handles the key event the item answers, if any.
            let repeat = apertrust_display::handling_key_repeat();
            let _ = sender.send((event.id, repeat));
            ctx.request_repaint();
        })));
        Ok(built)
    }

    /// `menu` as a muda submenu, its entries in place, each named by `registry`'s action,
    /// recorded for updates.
    fn submenu(
        &mut self,
        menu: &'static super::bar::Menu,
        registry: &Registry,
        tr: &Translator,
    ) -> muda::Result<Submenu> {
        // muda leaves out the `&` of a top-level menu's access key on the Mac.
        let submenu = Submenu::new(tr.text(menu.title), true);
        // Filled by each update, as the lists change.
        if lists(menu) {
            self.listing.push(Listing {
                menu,
                submenu: submenu.clone(),
                shown: None,
                checks: Vec::new(),
            });
            self.titles
                .push((menu.title, Titled::Menu(submenu.clone())));
            return Ok(submenu);
        }
        for (i, group) in groups(menu, OperatingSystem::Mac).into_iter().enumerate() {
            if i > 0 {
                submenu.append(&PredefinedMenuItem::separator())?;
            }
            for entry in group {
                match entry {
                    Entry::Action(id, _) => {
                        let words = registry
                            .action(*id)
                            .map_or(String::new(), |a| tr.text(a.message));
                        let item = MenuItem::with_id(id.0, &words, false, None);
                        let position = submenu.items().len();
                        submenu.append(&item)?;
                        self.items.push(Placed {
                            id: *id,
                            item: ActionItem::Plain(item),
                            menu: submenu.clone(),
                            position,
                            shown: Shown {
                                enabled: false,
                                key: None,
                            },
                            words,
                        });
                    }
                    Entry::Submenu(inner) => {
                        let inner = self.submenu(inner, registry, tr)?;
                        submenu.append(&inner)?;
                    }
                    Entry::System(system) => {
                        let item = predefined(*system, &tr.text(system.message()));
                        submenu.append(&item)?;
                        self.titles.push((system.message(), Titled::System(item)));
                    }
                    // In menus of their own, filled by each update.
                    Entry::Recents | Entry::Workspaces => {}
                }
            }
        }
        self.titles
            .push((menu.title, Titled::Menu(submenu.clone())));
        Ok(submenu)
    }

    /// The actions chosen from the menus since the last call, in order, but for a
    /// press action chosen by a key's repeat ([`runs`]), each one of `registry`'s.
    /// `App::logic` runs them, each only if it can still run where it is (`Shell::run`).
    pub fn chosen(&self, registry: &Registry) -> Vec<ActionId> {
        self.chosen
            .try_iter()
            .filter_map(|(id, repeat)| {
                let action = registry.named(&id.0)?;
                runs(registry, action.id, repeat).then_some(action.id)
            })
            .collect()
    }

    /// Brings every item up to date with `keymap`, `state`, the focus and the
    /// language, calling muda only for what changed: a language chosen in Settings
    /// renames every menu, and while a widget has focus no item holds a key it keeps.
    /// Open Recent and View › Workspace list `lists`, each built afresh only when what
    /// it shows changes; Undo and Redo name `steps`.
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        registry: &Registry,
        keymap: &Keymap,
        state: &State,
        lists: Lists<'_>,
        steps: &Steps,
    ) {
        let tr = translator(ctx);
        let renamed = tr.locale() != self.locale;
        for placed in &mut self.items {
            if !(renamed || names_a_step(placed.id)) {
                continue;
            }
            let Some(action) = registry.action(placed.id) else {
                continue;
            };
            let now = words(action, steps, state, &tr);
            if now != placed.words {
                placed.item.set_text(&now);
                placed.words = now;
            }
        }
        if renamed {
            self.locale = tr.locale();
            for (message, titled) in &self.titles {
                match titled {
                    Titled::Menu(menu) => menu.set_text(tr.text(message)),
                    Titled::System(item) => item.set_text(tr.text(message)),
                }
            }
        }
        let focus = Focus::of(ctx);
        for placed in &mut self.items {
            let now = shown(placed.id, registry, keymap, state, focus);
            if let Some(checked) = registry
                .action(placed.id)
                .and_then(|action| action.checked(state))
                && let Err(error) = placed.set_checked(checked)
            {
                tracing::warn!(target: "gpu", "menu check for {} not set: {error}", placed.id.0);
            }
            if now.enabled != placed.shown.enabled {
                placed.item.set_enabled(now.enabled);
            }
            if now.key != placed.shown.key
                && let Err(e) = placed.set_key(now.key.and_then(key_equivalent))
                && !self.refused
            {
                tracing::warn!(target: "gpu", "menu key for {} not set: {e}", placed.id.0);
                self.refused = true;
            }
            placed.shown = now;
        }
        let mac = OperatingSystem::Mac;
        for listing in &mut self.listing {
            let now = listed(
                listing.menu,
                mac,
                registry,
                keymap,
                state,
                lists,
                &tr,
                focus,
            );
            if listing.shown.as_ref() == Some(&now) {
                listing.recheck();
                continue;
            }
            if let Err(e) = listing.fill(&now)
                && !self.refused
            {
                tracing::warn!(target: "gpu", "{} not filled: {e}", listing.menu.title);
                self.refused = true;
            }
            listing.shown = Some(now);
        }
    }
}

impl Placed {
    fn set_checked(&mut self, checked: bool) -> muda::Result<()> {
        if let ActionItem::Checked(item) = &self.item {
            item.set_checked(checked);
            return Ok(());
        }
        let item =
            CheckMenuItem::with_id(self.id.0, &self.words, self.shown.enabled, checked, None);
        item.set_key_accelerator(self.shown.key.and_then(key_equivalent))?;
        self.menu.remove(self.item.as_item())?;
        if let Err(error) = self.menu.insert(&item, self.position) {
            let _ = self.menu.insert(self.item.as_item(), self.position);
            return Err(error);
        }
        self.item = ActionItem::Checked(item);
        Ok(())
    }

    /// Gives the item `key` as its key equivalent, or none. Given none, muda 0.22 keeps
    /// the key equivalent it had (muda 0.22 leaves it in place), so the item is then put
    /// back in its place, which builds it afresh without one. That relies on AppKit
    /// only appending its own items to a menu (Edit's dictation, Window's tiling), so
    /// muda's index of the item among its children is still its index in the NSMenu.
    fn set_key(&self, key: Option<KeyAccelerator>) -> muda::Result<()> {
        let none = key.is_none();
        self.item.set_key_accelerator(key)?;
        if none {
            self.menu.remove(self.item.as_item())?;
            self.menu.insert(self.item.as_item(), self.position)?;
        }
        Ok(())
    }
}

fn predefined(system: System, words: &str) -> PredefinedMenuItem {
    let words = Some(words);
    match system {
        System::Services => PredefinedMenuItem::services(words),
        System::Hide => PredefinedMenuItem::hide(words),
        System::HideOthers => PredefinedMenuItem::hide_others(words),
        System::ShowAll => PredefinedMenuItem::show_all(words),
        System::Minimise => PredefinedMenuItem::minimize(words),
        System::Zoom => PredefinedMenuItem::zoom(words),
        System::BringAllToFront => PredefinedMenuItem::bring_all_to_front(words),
    }
}

/// `key` as an AppKit key equivalent: the logical key, which AppKit matches as the
/// registry does, with Cmd for the command key and Control for a Mac's Control key.
/// None for a key muda cannot express, or gets wrong, which then stays with the
/// registry alone and its item shows none (`docs/gui.md`, Who owns the keys): the
/// clipboard's and the browser's keys, and Forward Delete, which muda gives the Delete
/// key's character.
pub fn key_equivalent(key: Shortcut) -> Option<KeyAccelerator> {
    let m = key.modifiers;
    let mut held = Held::empty();
    for (on, modifier) in [
        (m.command || m.mac_cmd, Held::META),
        (m.ctrl, Held::CONTROL),
        (m.alt, Held::ALT),
        (m.shift, Held::SHIFT),
    ] {
        if on {
            held |= modifier;
        }
    }
    let character = |c: &str| Some(Logical::Character(c.to_owned()));
    let named = |n| Some(Logical::Named(n));
    let logical = match key.key {
        Key::ArrowDown => named(NamedKey::ArrowDown),
        Key::ArrowLeft => named(NamedKey::ArrowLeft),
        Key::ArrowRight => named(NamedKey::ArrowRight),
        Key::ArrowUp => named(NamedKey::ArrowUp),
        Key::Escape => named(NamedKey::Escape),
        Key::Tab => named(NamedKey::Tab),
        // The Mac's Delete key, which AppKit's menus write ⌫.
        Key::Backspace => named(NamedKey::Backspace),
        Key::Enter => named(NamedKey::Enter),
        Key::Insert => named(NamedKey::Insert),
        Key::Home => named(NamedKey::Home),
        Key::End => named(NamedKey::End),
        Key::PageUp => named(NamedKey::PageUp),
        Key::PageDown => named(NamedKey::PageDown),
        Key::Space => character(" "),
        Key::Colon => character(":"),
        Key::Comma => character(","),
        Key::Backslash => character("\\"),
        Key::Slash => character("/"),
        Key::Pipe => character("|"),
        Key::Questionmark => character("?"),
        Key::Exclamationmark => character("!"),
        Key::OpenBracket => character("["),
        Key::CloseBracket => character("]"),
        Key::OpenCurlyBracket => character("{"),
        Key::CloseCurlyBracket => character("}"),
        Key::Backtick => character("`"),
        Key::Minus => character("-"),
        Key::Period => character("."),
        Key::Plus => character("+"),
        Key::Equals => character("="),
        Key::Semicolon => character(";"),
        Key::Quote => character("'"),
        key => {
            let name = key.name();
            let first = name.chars().next()?;
            if name.len() == 1 && (first.is_ascii_uppercase() || first.is_ascii_digit()) {
                character(&name.to_ascii_lowercase())
            } else if first == 'F' && name[1..].bytes().all(|b| b.is_ascii_digit()) {
                NamedKey::from_str(name).ok().map(Logical::Named)
            } else {
                None
            }
        }
    }?;
    Some(KeyAccelerator::new(held, logical))
}
