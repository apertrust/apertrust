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

//! The visual editor for workspaces' draft (decision 96; `docs/gui.md`, Customise
//! Workspace): the workspace as the person arranges it in the dialog, a copy of the one
//! chosen, plain data with no egui. Every edit changes the copy, through the moves of
//! [`crate::workspaces`] ([`Move::Up`], [`Move::Pin`], [`Move::Add`], [`Move::ToTab`] and
//! the rest), as the Tools panel's ⋯ changes the workspace shown, so the rules of where a
//! tool may go are the layout's alone; the tabs' own edits, a new tab, a name and the order,
//! are one [`Move::Arrange`] of the tabs as they now stand, which also holds where the
//! workspace puts its two panels ([`Move::ToolsPanel`], [`Move::Browser`]) and its switch, Main
//! controls first ([`Move::MainControlsFirst`]). Nothing is written until Done,
//! which writes the workspace once ([`Draft::written`]); Cancel, Esc and closing the window
//! drop it. Choosing another workspace in the dialog drops the edits not yet done.

use crate::workspaces::{
    Arranged, COMPLETE, HIDDEN, Layout, Listed, MOST_TABS, Move, Op, Panels, Positions, Tab,
    TabEntry, Workspace, Workspaces,
};
use apertrust_ui::Icon;
use apertrust_ui::components::{BrowserPosition, ToolsPanelPosition};

/// What the right column shows: a tab by its place among those shown, or the Hidden tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    Tab(usize),
    Hidden,
}

/// What the window's ⋯ asks a name for (decision 96): a workspace new, a copy of the one
/// arranged, or the one arranged under another name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    New,
    Duplicate,
    Rename,
}

/// What Done writes ([`Draft::written`]): the workspace `workspace`, its moves in order,
/// never none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub workspace: String,
    pub moves: Vec<Move>,
}

/// The draft the dialog arranges.
#[derive(Clone, Debug)]
pub struct Draft {
    /// The workspaces as the dialog opened, which the Workspace choice lists and an edit's
    /// other choice opens from.
    workspaces: Workspaces,
    /// The workspace being arranged: a copy of the one chosen, the edits applied to it.
    work: Workspace,
    /// How it stood when it was chosen, or after Restore Defaults how its bundled file has
    /// it, which Done compares the copy with and which the tab icons' baseline is.
    started: Arranged,
    chosen: Chosen,
    /// Whether Restore Defaults was pressed since it was chosen: Done then sends
    /// [`Move::Restore`] first, which deletes the built-in workspace's file and puts back
    /// its Toolbar, then the arrangement an edit since left, if any.
    restored: bool,
}

/// `workspace` as the editor leaves it: the tabs shown as the file lists them, in order,
/// and the layout they show.
fn arranged(workspace: &Workspace) -> Arranged {
    let listed = &workspace.layout.tabs;
    let entry = |tab: &Tab| {
        let found = listed.iter().find(|entry| entry.id == tab.id);
        found.cloned().unwrap_or_else(|| TabEntry {
            id: tab.id.clone(),
            title: None,
            icon: None,
        })
    };
    Arranged {
        tabs: workspace.shown.tabs.iter().map(entry).collect(),
        shown: workspace.shown.clone(),
        dropped: Vec::new(),
        main_controls_first: workspace.layout.main_controls_first,
        panels: workspace.layout.panels,
    }
}

impl Draft {
    /// The draft of the workspace `id` among `workspaces`, Complete where there is none, on
    /// its first tab that can be chosen.
    pub fn new(workspaces: Workspaces, id: &str) -> Draft {
        let (work, _) = workspaces.open(id);
        let started = arranged(&work);
        let chosen = Chosen::Tab(work.opening());
        Draft {
            workspaces,
            work,
            started,
            chosen,
            restored: false,
        }
    }

    /// The workspace being arranged, as the edits left it.
    pub fn workspace(&self) -> &Workspace {
        &self.work
    }

    /// Every workspace the Workspace choice lists, built in first.
    pub fn listed(&self) -> &[Listed] {
        self.workspaces.listed()
    }

    /// Chooses another workspace to arrange, dropping the edits not yet done, as Cancel
    /// does. Where `id` is the one being arranged, nothing changes.
    pub fn open(&mut self, id: &str) {
        if self.work.id != id && self.workspaces.listed().iter().any(|w| w.id == id) {
            *self = Draft::new(self.workspaces.clone(), id);
        }
    }

    /// Whether the workspace being arranged can be renamed or deleted: one of the person's
    /// own whose file is not a newer build's, which is never moved or removed.
    pub fn can_change(&self) -> bool {
        !self.work.builtin && !self.work.newer
    }

    /// The operation a name typed for `naming` asks, with `name` trimmed: a new workspace
    /// whose empty tab is called `new_tab`, a copy of the workspace as it is arranged now,
    /// edits not yet done included, or the workspace arranged renamed, its file moving to
    /// the id the name makes. Its id is one no workspace has.
    pub fn op(&self, naming: Naming, name: &str, new_tab: &str) -> Op {
        let name = name.trim();
        let renamed = (naming == Naming::Rename).then_some(self.work.id.as_str());
        let id = self.workspaces.unused_id(name, renamed);
        match naming {
            Naming::New => {
                let panels = self.positions();
                let panels = Panels {
                    tools_panel: Some(panels.tools_panel),
                    browser: Some(panels.browser),
                };
                let layout = Layout::started(name, new_tab, panels);
                Op::Add { id, layout }
            }
            Naming::Duplicate => Op::Add {
                id,
                layout: self.work.copied(name),
            },
            Naming::Rename => Op::Rename {
                from: self.work.id.clone(),
                to: id,
                name: name.to_owned(),
            },
        }
    }

    /// Takes in `op`, made by [`Draft::op`] or by the app, once the app has done the same to
    /// its own list and the file. A workspace made is chosen, as another is, dropping the
    /// edits not yet done; a rename of the workspace being arranged keeps them, under its
    /// new name; a deletion of it chooses the first built-in workspace.
    pub fn operate(&mut self, op: &Op) {
        if !self.workspaces.apply(op) {
            return;
        }
        match op {
            Op::Add { id, .. } => *self = Draft::new(self.workspaces.clone(), id),
            Op::Rename { from, to, name } if self.work.id == *from => {
                self.work.id.clone_from(to);
                self.work.layout.name = Some(name.clone());
            }
            Op::Rename { .. } => {}
            Op::Delete { id } if self.work.id == *id => {
                *self = Draft::new(self.workspaces.clone(), COMPLETE);
            }
            Op::Delete { .. } => {}
        }
    }

    /// The tabs shown.
    pub fn tabs(&self) -> &[Tab] {
        self.work.tabs()
    }

    /// What the right column shows.
    pub fn chosen(&self) -> Chosen {
        match self.chosen {
            Chosen::Tab(at) if at < self.tabs().len() => self.chosen,
            Chosen::Tab(_) => Chosen::Tab(self.tabs().len().saturating_sub(1)),
            Chosen::Hidden => Chosen::Hidden,
        }
    }

    /// The tab chosen, none while Hidden is.
    pub fn tab(&self) -> Option<&Tab> {
        match self.chosen() {
            Chosen::Tab(at) => self.tabs().get(at),
            Chosen::Hidden => None,
        }
    }

    pub fn choose(&mut self, chosen: Chosen) {
        self.chosen = chosen;
    }

    /// The tools in no tab, in the Hidden tab's order.
    pub fn hidden(&self) -> &[&'static str] {
        &self.work.shown.hidden
    }

    /// Where the draft puts the Tools panel and the Browser: its `[layout]`'s keys, the
    /// app-wide settings where it leaves one out (decision 96, The panels' positions).
    pub fn positions(&self) -> Positions {
        self.work.positions(self.workspaces.app_wide())
    }

    /// Puts the Tools panel on `side` in the draft: whether it changed anything.
    pub fn set_tools_panel(&mut self, side: ToolsPanelPosition) -> bool {
        self.work.apply(&Move::ToolsPanel(side))
    }

    /// Puts the Browser at `place` in the draft: whether it changed anything.
    pub fn set_browser(&mut self, place: BrowserPosition) -> bool {
        self.work.apply(&Move::Browser(place))
    }

    /// Sets Main controls first in the draft (decision 152): whether it changed anything,
    /// never for a built-in workspace, whose switch is fixed.
    pub fn set_main_controls_first(&mut self, on: bool) -> bool {
        self.work.apply(&Move::MainControlsFirst(on))
    }

    /// Whether the workspace can take one more tab: at most [`MOST_TABS`] show.
    pub fn can_add_tab(&self) -> bool {
        self.tabs().len() < MOST_TABS
    }

    /// The tabs as the file lists them, the first of each id shown.
    fn entries(&self) -> Vec<TabEntry> {
        arranged(&self.work).tabs
    }

    /// Takes in `tabs`, the tabs as arranged, and the layout they show.
    fn arrange(&mut self, tabs: Vec<TabEntry>) -> bool {
        let shown = self.work.shown.clone();
        let dropped = Vec::new();
        let panels = self.work.layout.panels;
        let main_controls_first = self.work.layout.main_controls_first;
        let change = Move::Arrange(Box::new(Arranged {
            tabs,
            shown,
            dropped,
            main_controls_first,
            panels,
        }));
        self.work.apply(&change)
    }

    /// Adds a tab named `title`, the words "New tab" in the interface's language, with the
    /// icon of Adjust, and chooses it; none at [`MOST_TABS`] tabs.
    pub fn add_tab(&mut self, title: &str) -> bool {
        if !self.can_add_tab() {
            return false;
        }
        let taken = |id: &str| self.work.layout.tabs.iter().any(|tab| tab.id == id);
        let id = (1..)
            .map(|n| format!("tab-{n}"))
            .find(|id| id != HIDDEN && !taken(id))
            .expect("an unused id");
        let mut tabs = self.entries();
        tabs.push(TabEntry {
            id,
            title: Some(title.to_owned()),
            icon: Some(Icon::Sliders.name().to_owned()),
        });
        let added = self.arrange(tabs);
        self.chosen = Chosen::Tab(self.tabs().len() - 1);
        added
    }

    /// Names the tab at `at` `title`, the one the person typed, none where it is empty or
    /// the name `built_in`, the tab's message in the interface's language, gives a tab a
    /// build knows, which then keeps following the language; a tab of a person's own with
    /// no title has its id.
    pub fn rename_tab(&mut self, at: usize, title: &str, built_in: Option<&str>) -> bool {
        let mut tabs = self.entries();
        let Some(tab) = tabs.get_mut(at) else {
            return false;
        };
        let title = title.trim();
        let follows = !title.is_empty() && built_in == Some(title);
        tab.title = (!title.is_empty() && !follows).then(|| title.to_owned());
        self.arrange(tabs)
    }

    /// Gives the tab at `at` the icon `icon`. A tab whose file named none, the icon a build
    /// gives the tab's id then shown, is left naming none where the icon chosen is that one,
    /// so putting it back writes nothing.
    pub fn set_tab_icon(&mut self, at: usize, icon: Icon) -> bool {
        let mut tabs = self.entries();
        let Some(tab) = tabs.get_mut(at) else {
            return false;
        };
        let named = (self.started.tabs.iter())
            .find(|entry| entry.id == tab.id)
            .is_none_or(|entry| entry.icon.is_some());
        let given = crate::workspaces::default_tab_icon(&tab.id) == Some(icon);
        tab.icon = (named || !given).then(|| icon.name().to_owned());
        self.arrange(tabs)
    }

    /// Moves the tab at `from` so it stands at `to`, and chooses it.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        let mut tabs = self.entries();
        if from >= tabs.len() || to >= tabs.len() || from == to {
            return false;
        }
        let tab = tabs.remove(from);
        tabs.insert(to, tab);
        let moved = self.arrange(tabs);
        self.chosen = Chosen::Tab(to);
        moved
    }

    /// Applies a tool's move, which the layout's rules allow or refuse ([`Move`]): whether
    /// it changed anything.
    pub fn apply(&mut self, change: &Move) -> bool {
        self.work.apply(change)
    }

    /// Moves `tool` within its list in the tab at `at`, pinned or not, so it stands at
    /// `to` there, one place at a time as Move Tool Up and Move Tool Down do.
    pub fn move_tool(&mut self, at: usize, tool: &'static str, to: usize) -> bool {
        let Some(tab) = self.work.tab(at) else {
            return false;
        };
        let list = if tab.pinned.contains(&tool) {
            &tab.pinned
        } else {
            &tab.order
        };
        let Some(from) = list.iter().position(|t| *t == tool) else {
            return false;
        };
        let id = tab.id.clone();
        let mut moved = false;
        for _ in 0..from.abs_diff(to) {
            let tab = id.clone();
            let step = if to < from {
                Move::Up { tool, tab }
            } else {
                Move::Down { tool, tab }
            };
            moved |= self.work.apply(&step);
        }
        moved
    }

    /// Whether Restore Defaults can run: the workspace is built in, which has defaults to
    /// put back, it has a file to delete, as it has once a change was made, and the file
    /// is not a newer build's, which is never deleted (decision 96).
    pub fn can_restore(&self) -> bool {
        self.work.builtin && self.work.file && !self.work.newer
    }

    /// The built-in workspace being arranged as its bundled file has it.
    fn defaults(&self) -> Workspace {
        Workspaces::builtin().open(&self.work.id).0
    }

    /// Puts back a built-in workspace's tabs and tools; one of a person's own has none. What
    /// the draft is compared with from then on is its bundled file, the tab icons' baseline
    /// too.
    pub fn restore_defaults(&mut self) {
        if self.work.builtin {
            self.work = self.defaults();
            self.started = arranged(&self.work);
            self.chosen = Chosen::Tab(self.work.opening());
            self.restored = true;
        }
    }

    /// What Done writes: nothing where the arrangement is as it was when chosen. Where
    /// Restore Defaults was pressed, [`Move::Restore`] first, which deletes the built-in
    /// workspace's file and brings its Toolbar and panels back, even where nothing else
    /// changed. Then, where the arrangement is other than it was (than its bundled file
    /// after a restore), the one move [`Move::Arrange`], its tabs and what they show,
    /// naming the tabs taken away since, so they do not come back from the file.
    pub fn written(&self) -> Option<Written> {
        let mut now = arranged(&self.work);
        let mut moves = Vec::new();
        if self.restored {
            moves.push(Move::Restore);
        }
        if now != self.started {
            let dropped = self.started.tabs.iter().map(|tab| &tab.id);
            now.dropped = dropped
                .filter(|id| !now.tabs.iter().any(|tab| &tab.id == *id))
                .cloned()
                .collect();
            moves.push(Move::Arrange(Box::new(now)));
        }
        (!moves.is_empty()).then(|| Written {
            workspace: self.work.id.clone(),
            moves,
        })
    }
}

#[cfg(test)]
mod tests;
