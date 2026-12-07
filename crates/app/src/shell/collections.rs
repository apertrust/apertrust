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

//! Collections as the shell keeps it (decisions 46 and 101; `docs/gui.md`, Collections):
//! whether it and its Folders are open, the folders opened or closed in its tree, and the
//! keys its empty states and ＋ name. Its widgets are [`crate::collections`]'s, its recent
//! folders [`super::recents`]'.

use std::path::Path;

use apertrust_ui::translator;
use eframe::egui;

use crate::actions::ActionId;
use crate::{Shell, collections};

impl Shell {
    /// Whether Collections and its Folders are open, as the user left them.
    pub(crate) fn collections_open(&self) -> collections::Open {
        collections::Open {
            collections: self.section_open(&collections::declared().tool),
            folders: self.group_open_or(
                collections::ID,
                collections::FOLDERS,
                collections::FOLDERS_OPEN,
            ),
        }
    }

    /// Opens or closes Collections, or its Folders, as Collections' header or the Folders'
    /// row asked (`collections::Asked::Toggle`, `ToggleFolders`), for this run and the next.
    pub(crate) fn toggle_collections(&mut self, folders: bool) {
        let open = self.collections_open();
        if folders {
            self.set_group_open(collections::ID, collections::FOLDERS, !open.folders);
        } else {
            self.set_section_open(collections::ID, !open.collections);
        }
    }

    /// Opens or closes `folder` in Collections' tree, for the run; `root` says it is the
    /// tree's root, which starts open, the others closed. Returns whether it is open now.
    pub(crate) fn toggle_tree(&mut self, folder: &Path, root: bool) -> bool {
        let now = !self.collections.tree.get(folder).copied().unwrap_or(root);
        self.collections.tree.insert(folder.to_owned(), now);
        now
    }

    /// The keys that open a folder and a raw, and Import…'s, as the platform writes them.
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
