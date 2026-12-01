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

//! The recent folders as the shell keeps them (decision 46; `docs/gui.md`, File › Open
//! Recent): a folder opened as a way in remembered, Collections' tree opened or closed for
//! the run, a recent forgotten or located, and Open Recent's items, each with whether it
//! can be opened, asking nothing of the disk. The list and its file are
//! [`crate::recents`]'s.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use apertrust_ui::translator;
use eframe::egui;

use crate::actions::ActionId;
use crate::opening::{recent_states, told_apart};
use crate::{Shell, collections, menus, recents};

/// Collections' state as the shell keeps it for the run (decision 46): whether it was
/// shown, the folders opened or closed in its tree, and the recent folders it and Open
/// Recent list that could not be opened. None of it is kept in settings.
#[derive(Default)]
pub(crate) struct CollectionsView {
    /// Whether Collections was shown at the last frame, so the recents are checked again as
    /// it comes into sight.
    pub(crate) shown: bool,
    /// The folders the user opened (true) or closed (false) in Collections' tree, for this
    /// run: neither a folder chosen in the tree nor a way in changes them.
    pub(crate) tree: BTreeMap<PathBuf, bool>,
    /// The recent folders that could not be opened when tried this run, and why.
    pub(crate) missing: BTreeMap<PathBuf, String>,
}

impl Shell {
    /// A folder opened as a way in: first among the recents, once, at most ten, and no
    /// longer missing, since it opened, and what was open last, with no folder chosen or
    /// photo active yet, unless it is that already, whose folder and photo stay, so a reopen
    /// under way keeps them; written on the recents' own thread. A photo opened alone is
    /// never a folder opened.
    pub(crate) fn remember_folder(&mut self, path: PathBuf) {
        self.collections.missing.remove(&path);
        if self.recents.last().is_none_or(|last| last.path != path) {
            self.recents.set_last(Some(recents::Last {
                kind: recents::OpenKind::Folder,
                path: path.clone(),
                folder: None,
                photo: None,
            }));
        }
        self.recents.opened(recents::OpenKind::Folder, path);
        self.recents.save();
    }

    /// Opens or closes `folder` in Collections' tree, for the run; `root` says it is the
    /// tree's root, which starts open, the others closed. Returns whether it is open now.
    pub(crate) fn toggle_tree(&mut self, folder: &Path, root: bool) -> bool {
        let now = !self.collections.tree.get(folder).copied().unwrap_or(root);
        self.collections.tree.insert(folder.to_owned(), now);
        now
    }

    /// Remove from the List: `path` taken out of the recents, and its failure this run
    /// forgotten.
    pub(crate) fn forget_recent(&mut self, path: &Path) {
        self.collections.missing.remove(path);
        self.recents.remove(recents::OpenKind::Folder, path);
        self.recents.save();
    }

    /// Locate…'s answer: the missing recent `from` points to `to`, keeping its place, and
    /// is asked about again. Returns `to`, the folder to open.
    pub(crate) fn located(&mut self, from: &Path, to: PathBuf) -> PathBuf {
        self.collections.missing.remove(from);
        self.recents
            .repoint(recents::OpenKind::Folder, from, to.clone());
        self.recents.save();
        self.recents.check();
        to
    }

    /// The recent folders, each with why it cannot be opened, if it cannot: its opening
    /// failed this run, or the recents' check found it gone. Nothing is asked of the disk as
    /// the list is drawn: a share can be slow, and the interface never waits for one.
    pub(crate) fn recent_folders(&self) -> Vec<collections::Recent<'_>> {
        let folders = self.recents.entries();
        folders
            .filter(|entry| entry.kind == recents::OpenKind::Folder)
            .map(|entry| {
                let path = entry.path.as_path();
                let failed = self
                    .collections
                    .missing
                    .get(path)
                    .map(|why| collections::Missing::Failed(why));
                let gone = self.recents.missing(entry.kind, path);
                collections::Recent {
                    kind: entry.kind,
                    path,
                    missing: failed.or(gone.then_some(collections::Missing::Gone)),
                }
            })
            .collect()
    }

    /// Open Recent's items, newest first, from the recents as they are: each folder's
    /// label ([`recents::OpenKind::label`]), its name with the folders it is in, the nearest
    /// first, as far up as it takes to tell it from another recent ([`told_apart`]), and its
    /// path in the tip, after why it cannot be opened where it cannot. Nothing is asked of
    /// the disk.
    pub(crate) fn recent_items(&self, ctx: &egui::Context) -> Vec<menus::Recent> {
        let tr = translator(ctx);
        let recents = self.recent_folders();
        let paths: Vec<&Path> = recents.iter().map(|recent| recent.path).collect();
        recents
            .iter()
            .zip(told_apart(&paths))
            .map(|(recent, names)| {
                let mut names = names.into_iter();
                let first = names.next().unwrap_or_default();
                let name = names.fold(first, |words, parent| {
                    let mut args = apertrust_ui::i18n::Args::new();
                    args.set("name", words);
                    args.set("parent", parent);
                    tr.text_with("menu-recent-in", Some(&args))
                });
                let words = recent.kind.label(&tr, &name);
                let path = recent.path.display().to_string();
                let tip = match recent.missing {
                    Some(missing) => {
                        format!("{}\n{path}", collections::missing_words(&tr, missing))
                    }
                    None => path,
                };
                let path = recent.path.to_owned();
                menus::Recent { words, tip, path }
            })
            .collect()
    }

    /// Open Recent's items as a menu shows them from now ([`Shell::recent_items`]), their
    /// paths kept for its choices: as the menu button's menu is built, and as each frame
    /// fills the Mac's bar.
    pub(crate) fn show_recents(&mut self, ctx: &egui::Context) -> Vec<menus::Recent> {
        let items = self.recent_items(ctx);
        self.menu_recents = items.iter().map(|item| item.path.clone()).collect();
        items
    }

    /// Whether each of Open Recent's items as last shown can be opened ([`recent_states`]).
    pub(crate) fn recent_states(&self) -> [Option<bool>; recents::MOST] {
        recent_states(&self.recents, &self.menu_recents)
    }

    /// The keys that open a folder and a raw, as the platform writes them.
    pub(crate) fn open_keys(&self, ctx: &egui::Context) -> collections::Keys {
        let words = translator(ctx);
        let os = ctx.os();
        collections::Keys {
            folder: self.keymap.tip(ActionId::OPEN_FOLDER, os, &words),
            files: self.keymap.tip(ActionId::OPEN, os, &words),
            import: self.keymap.tip(ActionId::IMPORT, os, &words),
        }
    }
}
