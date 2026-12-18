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

//! A person's own workspaces, made, copied, imported, renamed and deleted (decision 96;
//! `docs/gui.md`, Customise Workspace): each [`Op`] is asked of the files
//! ([`super::Files::operate`]) at once, apart from the moves a workspace's arrangement
//! writes, and applied to the list the app keeps ([`Workspaces::apply`]) once the file is
//! done ([`super::Files::operated`]), never before.
//!
//! - **A name** is offered where the person has not typed one ([`free_name`]) and refused
//!   by the window where it is empty or another workspace's.
//! - **An id** is made from the name by [`valid_id`]'s rules, never one a workspace or a
//!   file of the folder has ([`Workspaces::unused_id`]).
//! - **A new workspace** ([`Layout::started`]) keeps Collections, pinned, and Export in a
//!   Photos tab, has one empty tab, and hides every other tool; a copy ([`Workspace::copied`])
//!   holds the workspace as the window arranges it now, edits not yet done included.

use std::cmp::Ordering;
use std::sync::atomic::{self, AtomicU64};

use super::{
    COMPLETE, Layout, Listed, Panels, TabEntry, Title, VERSION, Workspace, Workspaces, defaults_of,
    known, resolve, valid_id,
};
use apertrust_ui::Icon;

/// The most characters an imported workspace's name keeps, and the most bytes an id made from
/// a name has: a file's name is never past a file system's limit.
pub(super) const NAME_MAX: usize = 64;

/// The id the first tab of a new workspace takes, and the icon: "New tab", as Add Tab's.
const FIRST_TAB: &str = "tab-1";

/// The tool a new workspace's Photos tab pins.
const COLLECTIONS: &str = "collections";

/// A change to a person's own workspaces, with the ids it takes already made, so the app,
/// the window and the files all do the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// A workspace of the person's own, new, copied or imported: its id and the layout its file
    /// holds.
    Add { id: String, layout: Layout },
    /// The workspace `from` named `name`, its file moved to the id `to`.
    Rename {
        from: String,
        to: String,
        name: String,
    },
    /// The workspace `id` and its file gone.
    Delete { id: String },
}

/// Names one request to the workspaces' files, made by whoever asks, which the writer echoes
/// back with its answer ([`Files::operated`](super::Files::operated)): an answer goes only to
/// the window and request that asked, even where two requests are equal as [`Op`]s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

impl Ticket {
    /// A ticket no other is equal to.
    pub fn next() -> Ticket {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Ticket(NEXT.fetch_add(1, atomic::Ordering::Relaxed))
    }
}

/// `base`, or where `taken` has it, `base 2`, `base 3` and on, the first not taken.
pub fn free_name(base: &str, taken: &[String]) -> String {
    let free = |name: &String| !taken.contains(name);
    let numbered = (2..).map(|n| format!("{base} {n}"));
    std::iter::once(base.to_owned())
        .chain(numbered)
        .find(free)
        .expect("a free name")
}

/// What an id made from `name` starts as: its lower-case letters and digits as they are,
/// any run of other characters one hyphen, none at either end; `workspace` where nothing
/// is left, as a name in a script with no letters of the ids' alphabet; at most [`NAME_MAX`]
/// bytes.
fn id_from(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    id.truncate(NAME_MAX);
    let id = id.trim_end_matches('-');
    match id.is_empty() {
        true => "workspace".to_owned(),
        false => id.to_owned(),
    }
}

/// How the list orders a person's own workspaces: by the name shown, lower-case, then id.
pub(super) fn by_name(a: &Listed, b: &Listed) -> Ordering {
    let shown = |listed: &Listed| match listed.name() {
        Title::Message(name) | Title::Own(name) => name.to_lowercase(),
    };
    shown(a).cmp(&shown(b)).then_with(|| a.id.cmp(&b.id))
}

impl Workspaces {
    /// The id for a workspace named `name`: [`id_from`]'s, with `-2`, `-3` and on added
    /// where a workspace has it, or a file of the folder that no workspace was read from;
    /// the id of the workspace `renamed`, which is giving it up, is free.
    pub fn unused_id(&self, name: &str, renamed: Option<&str>) -> String {
        let base = id_from(name);
        let taken = |id: &String| {
            let held = self.listed.iter().any(|listed| listed.id == *id);
            (held || self.claimed.contains(id)) && renamed != Some(id.as_str())
        };
        let numbered = (2..).map(|n| format!("{base}-{n}"));
        let id = std::iter::once(base.clone())
            .chain(numbered)
            .find(|id| !taken(id));
        let id = id.expect("an unused id");
        debug_assert!(valid_id(&id));
        id
    }

    /// Applies `op` to the list, a person's own workspaces only: whether anything changed.
    /// The list stays in order, the built-in ones first, then the person's own by name.
    pub fn apply(&mut self, op: &Op) -> bool {
        let own = |listed: &&mut Listed, id: &str| !listed.builtin && listed.id == id;
        let changed = match op {
            Op::Add { id, layout } => {
                let new = !self.listed.iter().any(|listed| listed.id == *id);
                if new {
                    self.listed.push(Listed {
                        id: id.clone(),
                        layout: layout.clone(),
                        builtin: false,
                        file: true,
                        newer: layout.version > VERSION,
                    });
                }
                new
            }
            Op::Rename { from, to, name } => {
                let free = !self.listed.iter().any(|listed| listed.id == *to);
                let found = self.listed.iter_mut().find(|listed| own(listed, from));
                match found {
                    Some(listed) if free || from == to => {
                        listed.id.clone_from(to);
                        listed.layout.name = Some(name.clone());
                        true
                    }
                    _ => false,
                }
            }
            Op::Delete { id } => {
                let before = self.listed.len();
                self.listed
                    .retain(|listed| listed.builtin || listed.id != *id);
                self.listed.len() != before
            }
        };
        if changed {
            let builtin = self
                .listed
                .iter()
                .take_while(|listed| listed.builtin)
                .count();
            self.listed[builtin..].sort_by(by_name);
        }
        changed
    }
}

impl Layout {
    /// A new workspace named `name`: a Photos tab holding Collections, pinned, and Export,
    /// then one empty tab named `new_tab`, with Adjust's icon as Add Tab gives, every other
    /// tool hidden, its panels where `panels` puts them, its Toolbar the default's and Main
    /// controls first off.
    pub fn started(name: &str, new_tab: &str, panels: Panels) -> Layout {
        let tab = |id: &str, title: Option<&str>, icon: Icon| TabEntry {
            id: id.to_owned(),
            title: title.map(str::to_owned),
            icon: Some(icon.name().to_owned()),
        };
        let photos = super::PHOTOS;
        let layout = Layout {
            version: VERSION,
            name: Some(name.to_owned()),
            tabs: vec![
                tab(photos, None, Icon::Photos),
                tab(FIRST_TAB, Some(new_tab), Icon::Sliders),
            ],
            pinned: [(photos.to_owned(), vec![COLLECTIONS.to_owned()])].into(),
            order: [(photos.to_owned(), vec![super::EXPORT.to_owned()])].into(),
            hidden: Vec::new(),
            // Every tool this build has is known, so none counts as new and lands in a tab.
            seen: known().iter().map(|tool| (*tool).to_owned()).collect(),
            toolbar: None,
            main_controls_first: false,
            panels,
        };
        layout.completed()
    }

    /// This layout of a person's own with the tools it shows in no tab listed as hidden, as
    /// a write leaves it.
    fn completed(&self) -> Layout {
        let known = known();
        let defaults = defaults_of(COMPLETE, false);
        let (shown, _) = resolve(self, &[&defaults], &known);
        self.settled(&shown, &known)
    }
}

impl Workspace {
    /// The layout of a copy of this workspace named `name`, as it is now, every list written
    /// out, so a built-in's bundled defaults are no more than what it shows.
    pub fn copied(&self, name: &str) -> Layout {
        let mut layout = self.layout.settled(&self.shown, &known());
        layout.version = VERSION;
        layout.name = Some(name.to_owned());
        layout
    }
}
