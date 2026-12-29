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

//! The workspace shown in the Tools panel (decision 96; `docs/gui.md`, Workspaces): opening
//! and switching it, its tabs and the Hidden tab, Find Tool…, the moves of its sections and
//! the live region that says where each went, the sections' and their groups' open state,
//! and what the shell gives each section's header. The workspaces' files and layouts are
//! [`crate::workspaces`]'s.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Instant;

use apertrust_engine::session::PhotoModeRef;
use apertrust_tools::ToolDefinition;
use apertrust_ui::components::{
    BrowserPosition, FindBar, FindBarAction, PanelTab, TabBar, TabBarAction, ToolsPanelPosition,
};
use apertrust_ui::{Translator, components, popup, theme, tr, translator};
use eframe::egui;

use crate::actions::{ActionId, Emit, Intent, SectionMove, State};
use crate::settings::Settings;
use crate::tool_panel::Change;
use crate::{
    Shell, actions, cursors, customise_workspace, declaration, export, find, help, menus, pickers,
    platform, tool_panel, workspaces, zoom,
};

/// The workspace as the Tools panel shows it (decision 96; `docs/gui.md`, Workspaces): the
/// workspaces read and the one shown, its tab and the Hidden tab, Find Tool…, the sections
/// open, the headers a move hands the focus to, and the live region that says where each
/// went. Part of it is kept in settings.
pub(crate) struct WorkspaceView {
    /// The workspaces read as the app started, which View › Workspace lists (decision 96).
    pub(crate) workspaces: workspaces::Workspaces,
    /// The workspace the Tools panel shows, its layout worked out as it was read
    /// (decision 96).
    pub(crate) shown: workspaces::Workspace,
    /// The workspace settings keep, `workspace`, as read: one with no workspace stays
    /// until another is chosen.
    pub(crate) kept: String,
    /// The workspaces' files: each move written once the layout has stood still, at once
    /// on a switch and on exit (decision 96).
    pub(crate) files: workspaces::Files,
    /// The headers the last frame drew, by their tools: the one with the focus as an
    /// action runs is the one the layout's actions act on (decisions 83 and 96,
    /// [`Shell::focused_section`]).
    pub(crate) headers: Vec<(&'static str, egui::Id)>,
    /// What the last move says to screen readers ("Exposure pinned in Adjust").
    pub(crate) announced: String,
    /// What the polite live region in the Tools panel says now, and what it says next, a
    /// message a frame, so two moves in one frame are each heard ([`Shell::announce`]).
    pub(crate) said: String,
    pub(crate) to_say: VecDeque<String>,
    /// The workspaces whose file a write found a newer build's while another was shown:
    /// said as each is shown again (decision 96).
    pub(crate) newer_found: BTreeSet<String>,
    /// Whether the workspace shown keeps no change, its file a newer build's, is to be said
    /// at the next frame, the first time this run ([`Shell::warn_newer`]): one of those just
    /// shown again, or one a move was made in; never once another is shown.
    pub(crate) newer_shown: bool,
    /// The tab whose icon takes the focus at the next frame: where a section went.
    pub(crate) focus_tab: Option<usize>,
    /// The tool whose header takes the focus once drawn: the one after a hidden tool's in
    /// its tab, else the one before it; or a tool pinned or unpinned, in its new list.
    pub(crate) focus_section: Option<&'static str>,
    /// The header a move handed the focus to, by its tool, scrolled into view as the next
    /// frame draws it: its list may have it out of sight, as an unpinned tool's at the top
    /// of a list scrolled down.
    pub(crate) reveal_header: Option<(&'static str, egui::Id)>,
    /// The workspaces whose file a newer Apertrust wrote that a move has warned of this run,
    /// once each.
    pub(crate) newer_warned: BTreeSet<String>,
    /// Whether the Tools panel says the workspace shown keeps no change, its file a newer
    /// Apertrust's: from the first move in it this run until another is shown.
    pub(crate) newer_warning: bool,
    /// Whether `--conf` sets `workspace` for this run, so View › Workspace's items are
    /// disabled, saying why, as the settings store refuses the change (decision 43).
    pub(crate) given: bool,
    /// Whether `--conf` sets `tools_panel.show_hidden` for this run, so Show Hidden Tools
    /// is disabled, saying why, as the settings store refuses the change (decision 43).
    pub(crate) show_hidden_given: bool,
    /// The tab shown, by its place among the workspace's; while the Hidden tab is chosen,
    /// the tab shown before it, shown again as it goes.
    pub(crate) panel_tab: usize,
    /// Whether the Hidden tab is the tab shown, while it shows (decision 96).
    pub(crate) hidden_chosen: bool,
    /// Show Hidden Tools: the Hidden tab shown last, kept app-wide
    /// (`tools_panel.show_hidden`).
    pub(crate) show_hidden: bool,
    /// Whether the Hidden tab shows for the moment while Show Hidden Tools is off, where
    /// something revealed a hidden tool there; until another tab is chosen.
    pub(crate) hidden_for_now: bool,
    /// Find Tool…'s search while it is open (decision 96): its field in the tab bar's
    /// place and the tools found in the tab shown's, which stays as it was beneath.
    pub(crate) find: Option<find::Search>,
    pub(crate) tab_names: bool,
    /// Whether a processing tool's On rocker has its paddle in the accent
    /// (`accent_colour_on_rockers`).
    pub(crate) accent_on_rockers: bool,
    /// Whether opening a processing tool's section closes the tab shown's other processing
    /// tools' sections, Open one processing tool at a time ([`Shell::open_section`]).
    pub(crate) single_tool: bool,
    /// The sections another's opening, or a reveal, closed since the app last looked
    /// ([`Shell::closed_picker`]), for their pickers to turn off as their own close does.
    pub(crate) closed: Vec<&'static str>,
    /// The sections the user opened or closed in Edit, by id.
    pub(crate) sections: BTreeMap<String, bool>,
    /// The tool whose section a History line opened, scrolled to as its tab next shows
    /// ([`Shell::reveal`]).
    pub(crate) reveal: Option<&'static str>,
    /// Whether a widget had the keys as the last frame ended, whose Escape this frame's is
    /// ([`Shell::find_keys`]).
    pub(crate) escape_kept: bool,
    /// Whether a widget but the photo's and a frame's on it had the keys as the last frame
    /// ended, whose Enter this frame's is, so it leaves no photo mode
    /// ([`crate::photo_modes::adjust::leaves`]; [`Shell::find_keys`]).
    pub(crate) enter_kept: bool,
    /// Whether the tab shown changed since the app last looked ([`Shell::take_tab_left`]):
    /// the Metadata tool's fields in the tab left are drawn no more to see their focus
    /// leave (decision 110).
    pub(crate) tab_left: bool,
}

impl WorkspaceView {
    /// The view as `settings` left it, showing the Complete workspace as built, on the tab
    /// it opens on, until the app opens the one settings name ([`Shell::open_workspace`]).
    pub(crate) fn new(settings: &Settings) -> WorkspaceView {
        let shown = workspaces::Workspace::builtin_complete();
        let panel_tab = shown.opening();
        WorkspaceView {
            workspaces: workspaces::Workspaces::builtin(),
            shown,
            kept: settings.workspace.clone(),
            files: workspaces::Files::nowhere(),
            headers: Vec::new(),
            announced: String::new(),
            said: String::new(),
            to_say: VecDeque::new(),
            newer_found: BTreeSet::new(),
            newer_shown: false,
            focus_tab: None,
            focus_section: None,
            reveal_header: None,
            newer_warned: BTreeSet::new(),
            newer_warning: false,
            given: false,
            show_hidden_given: false,
            panel_tab,
            hidden_chosen: false,
            show_hidden: settings.show_hidden,
            hidden_for_now: false,
            find: None,
            tab_names: settings.tab_names,
            accent_on_rockers: settings.accent_on_rockers,
            single_tool: settings.single_tool,
            closed: Vec::new(),
            sections: settings.edit.sections.clone(),
            reveal: None,
            escape_kept: false,
            enter_kept: false,
            tab_left: false,
        }
    }
}

impl Shell {
    /// Shows `workspace`, on the tab last shown in it, as `state.toml` keeps it in
    /// [`Shell::recents`], or the one it opens on where none is kept, or the one kept is
    /// not there, as an older build's (darktable's `base`), or cannot be chosen yet
    /// (decision 38), with a warning: that id stays in `state.toml` until the user chooses
    /// a tab.
    pub(crate) fn open_workspace(&mut self, workspace: workspaces::Workspace) {
        // Nothing of the workspace left, as on leaving a tab, and no tab to focus, so a
        // layout action in the same frame acts on nothing of it.
        self.left_tab();
        self.workspace.focus_tab = None;
        let kept = self.recents.tab(&workspace.id);
        // The Hidden tab, last shown while Show Hidden Tools was on, opens again while it is.
        let hidden = kept == Some(workspaces::HIDDEN);
        self.workspace.hidden_chosen = hidden && self.workspace.show_hidden;
        self.workspace.hidden_for_now = false;
        self.workspace.newer_warning = false;
        // A write found its file a newer build's while another was shown: said now.
        self.workspace.newer_shown = self.workspace.newer_found.remove(&workspace.id);
        let place = kept.and_then(|id| workspace.position(id));
        let enabled = workspace.enabled();
        let id = &workspace.id;
        match (kept, place) {
            (Some(_), None) if hidden => {}
            (Some(tab), None) => {
                tracing::warn!(target: "settings", "state.toml: tab.{id}: no tab {tab}, the first shown");
            }
            (Some(tab), Some(place)) if !enabled[place] => {
                tracing::warn!(target: "settings", "state.toml: tab.{id}: {tab} cannot be chosen yet, the first shown");
            }
            _ => {}
        }
        let place = place.filter(|place| enabled[*place]);
        self.workspace.panel_tab = place.unwrap_or_else(|| workspace.opening());
        self.workspace.shown = workspace;
        self.place_panels();
    }

    /// Lays the Tools panel and the Browser out where the workspace shown puts them, its
    /// `[layout]`'s keys, the app-wide settings where it leaves one out, a position
    /// `--conf` sets staying over every workspace (decision 96, The panels' positions).
    /// Their sizes are the app's, and stay.
    pub(crate) fn place_panels(&mut self) {
        let app = self.workspace.workspaces.app_wide();
        let at = self.workspace.shown.positions(app);
        if !self.panel_position_given {
            self.panel_position = at.tools_panel;
        }
        if !self.browser_position_given {
            self.browser.position = at.browser;
        }
    }

    /// Puts the Tools panel on `side`, kept in the workspace shown, never in the app-wide
    /// settings; nothing where `--conf` sets it.
    pub(crate) fn put_tools_panel(&mut self, side: ToolsPanelPosition) {
        if !self.panel_position_given && side != self.panel_position {
            self.panel_position = side;
            self.keep_in_workspace(workspaces::Move::ToolsPanel(side));
        }
    }

    /// Puts the Browser at `place`, kept in the workspace shown, never in the app-wide
    /// settings; nothing where `--conf` sets it.
    pub(crate) fn put_browser(&mut self, place: BrowserPosition) {
        if !self.browser_position_given && place != self.browser.position {
            self.browser.position = place;
            self.keep_in_workspace(workspaces::Move::Browser(place));
        }
    }

    /// Applies `change` to the workspace shown and has its file written once the layout
    /// has stood still, as a move of the Tools panel's ⋯ is (decision 96); a newer build's
    /// file says it keeps no change.
    fn keep_in_workspace(&mut self, change: workspaces::Move) {
        if !self.workspace.shown.apply(&change) {
            return;
        }
        self.workspace.workspaces.keep(&self.workspace.shown);
        self.workspace.newer_shown |= self.workspace.shown.newer;
        let now = Instant::now();
        self.workspace
            .files
            .moved(&self.workspace.shown, change, now);
    }

    /// Shows the workspace `id`, chosen by the person (decision 96, Switching): kept in
    /// settings as `workspace`, its layout worked out from what was read as the app
    /// started, with no file read now, on the tab last shown in it, else the tab it opens
    /// on ([`Shell::open_workspace`]). Chosen again, it is shown already, and nothing
    /// changes. An id of no workspace read shows Complete, with a warning. The moves made in
    /// the workspace it leaves are written at once.
    pub(crate) fn switch_workspace(&mut self, id: &str) {
        if self.workspace.shown.id == id && self.workspace.kept == id {
            return;
        }
        self.workspace.files.write_now();
        let (workspace, warnings) = self.workspace.workspaces.open(id);
        for warning in warnings {
            tracing::warn!(target: "settings", "{warning}");
        }
        self.workspace.kept = workspace.id.clone();
        self.open_workspace(workspace);
    }

    /// The tab shown that `tool`'s layout actions act in: the tab shown where it holds it,
    /// else the first tab shown that does; none for a hidden tool.
    fn acting_tab(&self, tool: &str) -> Option<usize> {
        let shown = self.workspace.shown.tab(self.workspace.panel_tab);
        let hidden_chosen = self.workspace.hidden_chosen && self.hidden_shown();
        if !hidden_chosen && shown.is_some_and(|tab| tab.holds(tool)) {
            return Some(self.workspace.panel_tab);
        }
        self.workspace.shown.holding(tool)
    }

    /// Where `tool` is, as the layout's actions see it ([`State::section`]): hidden, or in
    /// the tab they act in ([`Shell::acting_tab`]); none for no tool of the Tools panel.
    pub(crate) fn placing(&self, tool: &'static str) -> Option<actions::Placing> {
        let hidden = self.workspace.shown.hides(tool);
        let place = self.acting_tab(tool);
        let place = place.and_then(|tab| self.workspace.shown.place(tool, tab));
        if !hidden && place.is_none() {
            return None;
        }
        let receiving = self.workspace.shown.receiving();
        let tabs = std::array::from_fn(|i| {
            let holds = self
                .workspace
                .shown
                .tab(i)
                .is_some_and(|tab| tab.holds(tool));
            receiving[i] && !holds
        });
        Some(actions::Placing {
            hidden,
            pinned: place.is_some_and(|place| place.pinned),
            up: place.is_some_and(|place| place.up),
            down: place.is_some_and(|place| place.down),
            removable: tool != export::ID,
            tabs,
            show: hidden && self.workspace.shown.show_in(tool).is_some(),
        })
    }

    /// The polite live region that says where each move took a tool, taking no room at the
    /// top of the Tools panel's sections: screen readers hear it as it changes, one message
    /// a frame, in the order the moves came. Under it, from the first move in a workspace
    /// whose file a newer Apertrust wrote, or as one a write found so is shown, until
    /// another is shown, the one line saying its changes will not be kept (decision 96),
    /// said with the frame's message, never queued, so a switch after it says it no more.
    pub(crate) fn announce(&mut self, ui: &mut egui::Ui) {
        let warning = std::mem::take(&mut self.workspace.newer_shown)
            .then(|| self.warn_newer(ui.ctx()))
            .flatten();
        let mut said = self.workspace.to_say.pop_front();
        if let Some(warning) = warning {
            let words = match said {
                Some(next) => format!("{next}\n{warning}"),
                None => warning,
            };
            self.workspace.announced.clone_from(&words);
            said = Some(words);
        }
        if let Some(said) = said {
            self.workspace.said = said;
            ui.ctx().request_repaint();
        }
        if self.workspace.newer_warning {
            let t = theme(ui.ctx());
            let margin = apertrust_ui::components::Section::body_margin(&t);
            let (text, tip) = (
                tr(ui.ctx(), "tools-panel-newer"),
                tr(ui.ctx(), "tools-panel-newer-tip"),
            );
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(margin as i8, t.spacing.xs as i8))
                .show(ui, |ui| {
                    components::WarningRow::new(&text).tip(&tip).show(ui)
                });
        }
        let id = ui.scope_id().with("layout moved");
        components::announce(ui, id, ui.cursor().min, &self.workspace.said);
    }

    /// Carries out what the headers drawn this frame asked of the layout
    /// ([`tool_panel::header::layout_asked`]), each on its own section, and keeps the headers drawn, for
    /// the registry's layout actions to find the one with the focus.
    pub(crate) fn layout_asked(&mut self, state: &State, ctx: &egui::Context) {
        let asked = tool_panel::header::layout_asked(ctx);
        self.workspace.headers = asked.headers;
        // The header a move asked the focus for, drawn this frame where the move put it:
        // the one after a hidden tool's, or a tool's pinned or unpinned. A move this frame
        // asks for its header as the next frame draws it, which scrolls it into view.
        self.workspace.reveal_header = None;
        if let Some(tool) = self.workspace.focus_section.take() {
            let header = self.workspace.headers.iter().find(|(t, _)| *t == tool);
            if let Some((_, id)) = header {
                ctx.memory_mut(|memory| memory.request_focus(*id));
                self.workspace.reveal_header = Some((tool, *id));
            }
        }
        for (tool, id) in asked.run {
            self.run_on_section(tool, id, state, ctx);
        }
    }

    /// The tool whose header has the focus now, which the registry's layout actions act on:
    /// read as each runs, so one after a key that moved the focus, F6 say, acts on where
    /// the focus went, none where it left the headers.
    pub(crate) fn focused_section(&self, ctx: &egui::Context) -> Option<&'static str> {
        let focused = ctx.memory(|memory| memory.focused())?;
        let header = self.workspace.headers.iter().find(|(_, id)| *id == focused);
        header.map(|(tool, _)| *tool)
    }

    /// Runs the action on a section `id` on `tool`'s section, a layout action or Help, as its
    /// ⋯ or a screen reader's action on its header asks, if it can run there in `state`.
    pub(crate) fn run_on_section(
        &mut self,
        tool: &'static str,
        id: ActionId,
        state: &State,
        ctx: &egui::Context,
    ) {
        let state = State {
            section: self.placing(tool),
            ..*state
        };
        let action = self
            .registry
            .action(id)
            .filter(|action| action.enabled(&state));
        let emits = action.map(|a| &a.emits);
        if let Some(&Emit::Intent(Intent::Section(change))) = emits {
            self.move_section(tool, change, ctx);
        } else if let Some(Emit::Intent(Intent::SectionHelp)) = emits {
            self.help_on_tool(tool);
        }
    }

    /// Moves `tool`'s section as `change` asks (decisions 83 and 96): display order only,
    /// sending nothing to the session, so the edit, its history and its file never change.
    /// The workspace's file is written once the layout has stood still, and screen readers
    /// hear where it went. A move that changes nothing, as one at an end, does nothing.
    pub(crate) fn move_section(
        &mut self,
        tool: &'static str,
        change: SectionMove,
        ctx: &egui::Context,
    ) {
        let Some(placing) = self.placing(tool) else {
            return;
        };
        let tab_id = |at: usize| self.workspace.shown.tab(at).map(|tab| tab.id.clone());
        let at = self.acting_tab(tool).and_then(tab_id);
        let change = match (change, at) {
            (SectionMove::Pin, Some(tab)) if placing.pinned => {
                workspaces::Move::Unpin { tool, tab }
            }
            (SectionMove::Pin, Some(tab)) => workspaces::Move::Pin { tool, tab },
            (SectionMove::Up, Some(tab)) => workspaces::Move::Up { tool, tab },
            (SectionMove::Down, Some(tab)) => workspaces::Move::Down { tool, tab },
            (SectionMove::ToTab(to), from) => match tab_id(to) {
                Some(to) => workspaces::Move::ToTab { tool, from, to },
                None => return,
            },
            (SectionMove::Hide, _) => workspaces::Move::Hide { tool },
            (SectionMove::Show, None) => {
                match self.workspace.shown.show_in(tool).and_then(tab_id) {
                    Some(to) => workspaces::Move::ToTab {
                        tool,
                        from: None,
                        to,
                    },
                    None => return,
                }
            }
            _ => return,
        };
        // The tab shown's tools as they were, for the focus where the tool leaves it.
        let shown = self.shown_tab();
        let was: Vec<&'static str> = shown.map(|tab| tab.tools().collect()).unwrap_or_default();
        if !self.workspace.shown.apply(&change) {
            return;
        }
        self.workspace.workspaces.keep(&self.workspace.shown);
        self.say(self.announcement(&change, ctx));
        // A newer build's workspace says it keeps no change with the move, as the next
        // frame shows it: a switch in the same frame drops it, never said in another.
        self.workspace.newer_shown |= self.workspace.shown.newer;
        let left = self.shown_tab().is_none_or(|tab| !tab.holds(tool));
        if let Some(at) = was.iter().position(|t| *t == tool).filter(|_| left) {
            self.focus_left(&change, &was, at);
            // Its header gone, it no longer counts as the one with the focus, so a layout
            // action later in the frame acts on nothing.
            self.workspace.headers.retain(|(t, _)| *t != tool);
        }
        // Pinned or unpinned, its header is drawn in the other list, under another id: the
        // focus follows it there, as it follows a tool to another tab.
        if let workspaces::Move::Pin { .. } | workspaces::Move::Unpin { .. } = change {
            self.workspace.focus_section = Some(tool);
        }
        self.workspace
            .files
            .moved(&self.workspace.shown, change, Instant::now());
        ctx.request_repaint();
    }

    /// Takes in what Customise Workspace's Done wrote (decision 96): the workspace arranged,
    /// as a move of the Tools panel's ⋯ is taken in ([`Shell::move_section`]), its file
    /// written once the layout has stood still. A workspace other than the one shown is
    /// changed in the list the app keeps, its file written the same way. The tab shown stays
    /// the same tab where it is still there.
    pub(crate) fn workspace_customised(
        &mut self,
        written: customise_workspace::Written,
        ctx: &egui::Context,
    ) {
        let customise_workspace::Written { workspace, moves } = written;
        ctx.request_repaint();
        let now = Instant::now();
        if workspace != self.workspace.shown.id {
            let (mut other, _) = self.workspace.workspaces.open(&workspace);
            for change in moves {
                if other.apply(&change) {
                    self.workspace.workspaces.keep(&other);
                    self.workspace.files.moved(&other, change, now);
                }
            }
            return;
        }
        let shown = &mut self.workspace.shown;
        let tab = shown
            .tab(self.workspace.panel_tab)
            .map(|tab| tab.id.clone());
        let mut moved = false;
        for change in moves {
            if shown.apply(&change) {
                moved = true;
                self.workspace.files.moved(shown, change, now);
            }
        }
        if !moved {
            return;
        }
        let place = tab.and_then(|tab| shown.position(&tab));
        self.workspace.panel_tab = place.unwrap_or_else(|| shown.opening());
        self.place_panels();
        self.workspace.workspaces.keep(&self.workspace.shown);
        self.workspace.newer_shown |= self.workspace.shown.newer;
        // The tabs may be others now: nothing of the tab left counts as drawn.
        self.left_tab();
    }

    /// The one line saying the workspace shown keeps no change, its file a newer
    /// Apertrust's, the first time this run (decision 96): shown over the Tools panel's
    /// sections until another workspace is, and its words for screen readers to hear.
    fn warn_newer(&mut self, ctx: &egui::Context) -> Option<String> {
        if !self.workspace.shown.newer
            || !self
                .workspace
                .newer_warned
                .insert(self.workspace.shown.id.clone())
        {
            return None;
        }
        self.workspace.newer_warning = true;
        Some(tr(ctx, "tools-panel-newer"))
    }

    /// Takes in what the workspaces' writer found since the last frame: a workspace whose
    /// file a newer Apertrust wrote after this one read it is never written from now, and,
    /// shown, says so at once, its moves lasting for the session.
    pub(crate) fn follow_files(&mut self, ctx: &egui::Context) {
        for id in self.workspace.files.newer() {
            self.workspace.workspaces.mark_newer(&id);
            if self.workspace.shown.id == id {
                self.workspace.shown.newer = true;
                if let Some(warning) = self.warn_newer(ctx) {
                    self.say(warning);
                    ctx.request_repaint();
                }
            } else {
                // Said as it is shown again.
                self.workspace.newer_found.insert(id);
            }
        }
    }

    /// Has screen readers hear `words`, after what they are still to hear ([`Shell::announce`]).
    pub(crate) fn say(&mut self, words: String) {
        self.workspace.announced.clone_from(&words);
        self.workspace.to_say.push_back(words);
    }

    /// Has screen readers hear what a tool section's `change` did, where it says anything:
    /// a rocker's click, "Vignetting applied" (decision 115).
    pub(crate) fn say_change(&mut self, change: &Change, ctx: &egui::Context) {
        if let Change::Enable { tool, on } = *change {
            self.say(tool_panel::header::enable_said(&translator(ctx), tool, on));
        }
    }

    /// Where the focus goes when `change` took a tool out of the tab shown, where it was at
    /// `at` among the tools `was` lists, its header gone (decisions 83 and 96): moved to a
    /// tab, that tab's icon, or » where it is folded under it; hidden, the next header in
    /// the tab, else the one before, else the tab's own icon, or ⋮ where the tab, left
    /// empty, is drawn disabled (`TabBar::focus`).
    fn focus_left(&mut self, change: &workspaces::Move, was: &[&'static str], at: usize) {
        if let workspaces::Move::ToTab { to, .. } = change {
            self.workspace.focus_tab = self.workspace.shown.position(to);
            return;
        }
        let next = was.get(at + 1).or_else(|| was.get(at.checked_sub(1)?));
        match next {
            Some(tool) => self.workspace.focus_section = Some(tool),
            None if self.workspace.hidden_chosen && self.hidden_shown() => {
                self.workspace.focus_tab = Some(self.workspace.shown.tabs().len());
            }
            None => self.workspace.focus_tab = Some(self.workspace.panel_tab),
        }
    }

    /// What screen readers hear of `change`, made (decisions 83 and 96): "Exposure moved to
    /// 3 of 12 in Adjust", "Exposure pinned in Adjust", "Exposure moved to Raw", "Vignetting
    /// hidden", "Vignetting shown in Effects". Nothing for the Toolbar's list, which moves
    /// no tool.
    fn announcement(&self, change: &workspaces::Move, ctx: &egui::Context) -> String {
        let words = translator(ctx);
        let tool = change.tool().unwrap_or_default();
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("tool", tool_panel::tool_title(&words, tool));
        let at = |id: &str| self.workspace.shown.position(id);
        let tab = |id: &str| match at(id).and_then(|at| self.workspace.shown.tab(at)) {
            Some(tab) => tab_name(ctx, tab),
            None => id.to_owned(),
        };
        let message = match change {
            workspaces::Move::Up { tab: id, .. } | workspaces::Move::Down { tab: id, .. } => {
                let place = at(id).and_then(|at| self.workspace.shown.place(tool, at));
                args.set("tab", tab(id));
                args.set("at", place.map_or(0, |place| place.at));
                args.set("of", place.map_or(0, |place| place.of));
                "section-moved"
            }
            workspaces::Move::Pin { tab: id, .. } => {
                args.set("tab", tab(id));
                "section-pinned"
            }
            workspaces::Move::Unpin { tab: id, .. } => {
                args.set("tab", tab(id));
                "section-unpinned"
            }
            workspaces::Move::ToTab { from, to, .. } => {
                args.set("tab", tab(to));
                if from.is_some() {
                    "section-moved-to"
                } else {
                    "section-shown"
                }
            }
            workspaces::Move::Hide { .. } => "section-hidden",
            // Made in the Toolbar's customise mode or the editor's dialog, which say their own.
            workspaces::Move::Add { .. }
            | workspaces::Move::Remove { .. }
            | workspaces::Move::Arrange(_)
            | workspaces::Move::Toolbar(_)
            | workspaces::Move::ResetToolbar
            | workspaces::Move::ToolsPanel(_)
            | workspaces::Move::Browser(_)
            | workspaces::Move::MainControlsFirst(_)
            | workspaces::Move::Restore => return String::new(),
        };
        words.text_with(message, Some(&args))
    }

    /// View › Workspace's items: each workspace's action with its name in the interface's
    /// language, a built-in's its message, a person's own as its file names it; where
    /// `--conf` sets the workspace for this run, each says so, as a Settings row does.
    pub(crate) fn workspace_items(&self, ctx: &egui::Context) -> Vec<menus::WorkspaceItem> {
        let tr = translator(ctx);
        let tip = self
            .workspace
            .given
            .then(|| tool_panel::utility::overridden(&tr));
        let listed = self.workspace.workspaces.listed().iter();
        listed
            .map(|listed| menus::WorkspaceItem {
                id: actions::workspace(&listed.id),
                words: match listed.name() {
                    workspaces::Title::Message(message) => tr.text(&message),
                    workspaces::Title::Own(name) => name,
                },
                tip: tip.clone(),
            })
            .collect()
    }

    /// View › Tools Panel Tab's items: the name of each tab the workspace shown has, by
    /// place, in the interface's language ([`tab_name`]); not the Hidden tab, which the
    /// menu lists on its own.
    pub(crate) fn panel_tab_names(&self, ctx: &egui::Context) -> Vec<String> {
        let tabs = self.workspace.shown.tabs().iter();
        tabs.map(|tab| tab_name(ctx, tab)).collect()
    }

    /// The tab shown, with its tools: the tools Find Tool… found while it is open, the
    /// Hidden tab while it is chosen.
    pub(crate) fn shown_tab(&self) -> Option<&workspaces::Tab> {
        if let Some(search) = &self.workspace.find {
            return Some(search.found());
        }
        if self.workspace.hidden_chosen && self.hidden_shown() {
            return Some(self.workspace.shown.hidden_tab());
        }
        self.workspace.shown.tab(self.workspace.panel_tab)
    }

    /// Whether the Hidden tab shows, last in the tab bar: while Show Hidden Tools is on, or
    /// for the moment, where a hidden tool was revealed (decision 96).
    pub(crate) fn hidden_shown(&self) -> bool {
        self.workspace.show_hidden || self.workspace.hidden_for_now
    }

    /// Shows the Hidden tab and chooses it: for the moment where Show Hidden Tools is off,
    /// until another tab is chosen. Kept in `state.toml` as the tab last shown only while
    /// Show Hidden Tools is on, so a start opens on it only then.
    pub(crate) fn choose_hidden(&mut self) {
        if !self.workspace.hidden_chosen {
            self.left_tab();
        }
        self.workspace.hidden_for_now |= !self.workspace.show_hidden;
        self.workspace.hidden_chosen = true;
        if self.workspace.show_hidden {
            self.recents
                .set_tab(&self.workspace.shown.id, workspaces::HIDDEN);
            self.recents.save();
        }
    }

    /// Show Hidden Tools turned on, the Hidden tab shown and chosen, or off, the Hidden tab
    /// gone and, where it was shown, the tab shown before it shown again (decision 96).
    pub(crate) fn toggle_show_hidden(&mut self) {
        self.workspace.show_hidden = !self.workspace.show_hidden;
        self.workspace.hidden_for_now = false;
        if self.workspace.show_hidden {
            self.choose_hidden();
        } else if std::mem::take(&mut self.workspace.hidden_chosen) {
            self.left_tab();
            self.choose_tab(self.workspace.panel_tab);
        }
    }

    /// Find Tool… opened, its field taking the focus, or closed, the tab shown before it
    /// shown again as it was, which it never changed (decision 96). The headers drawn before
    /// no longer count, as on leaving a tab, so a layout action later in the frame acts on
    /// none of them.
    pub(crate) fn toggle_find(&mut self) {
        self.left_tab();
        self.workspace.find = match self.workspace.find {
            Some(_) => None,
            None => Some(find::Search::new()),
        };
    }

    /// The name of the tab `tool` lives in while Find Tool… lists it, the first tab shown
    /// that holds it, or Hidden: what its header says after its title (decision 96). None
    /// while the search is closed.
    pub(crate) fn found(
        &self,
        ctx: &egui::Context,
        tool: &str,
    ) -> Option<tool_panel::header::Found> {
        self.workspace.find.as_ref()?;
        Some(
            match self
                .workspace
                .shown
                .holding(tool)
                .and_then(|i| self.workspace.shown.tab(i))
            {
                Some(tab) => tool_panel::header::Found {
                    place: tab_name(ctx, tab),
                    hidden: false,
                },
                None => tool_panel::header::Found {
                    place: tr(ctx, "tab-hidden"),
                    hidden: true,
                },
            },
        )
    }

    /// The hidden processing tools that change the photo, `edited` naming those that do
    /// (`Mirror::edited`), in the Hidden tab's order, while the Hidden tab does not show:
    /// what the dot on ⋮ says, which Show Hidden Tools there answers (decision 96).
    /// Utilities never change it.
    pub(crate) fn hidden_changing(&self, edited: &[&'static str]) -> Vec<&'static str> {
        if self.hidden_shown() {
            return Vec::new();
        }
        let hidden = self.workspace.shown.shown.hidden.iter().copied();
        hidden.filter(|tool| edited.contains(tool)).collect()
    }

    /// The settings the Tools panel is drawn with: what settings keep, but while Find Tool…
    /// is open, the collapsible groups as the search left them, which a utility's page
    /// reads (decision 96). Never kept: the saved state is the tab's.
    pub(crate) fn drawn_settings(&self, ctx: &egui::Context) -> Settings {
        let mut settings = self.to_settings(ctx);
        if let Some(search) = &self.workspace.find {
            for ((tool, group), open) in &search.groups {
                let groups = settings.edit.groups.entry(tool.clone()).or_default();
                groups.insert(group.clone(), *open);
            }
        }
        settings
    }

    /// Whether `tool`'s section is open: as the person left it, kept in `[edit.sections]`,
    /// else as its declaration has it at first (`ToolDefinition::open_at_first`); while
    /// Find Tool… is open, whether it was opened in the search, every tool found closed at
    /// first.
    pub(crate) fn section_open(&self, tool: &ToolDefinition) -> bool {
        if let Some(search) = &self.workspace.find {
            return search.opened.contains(tool.id);
        }
        self.workspace
            .sections
            .get(tool.id)
            .copied()
            .unwrap_or(tool.open_at_first)
    }

    /// Opens `tool`'s section if it is closed, or closes it, for this run and the next;
    /// `shift`, Shift held on its header, doing the opposite of Open one processing tool at
    /// a time ([`Shell::open_section`]).
    pub(crate) fn toggle_section(&mut self, tool: &ToolDefinition, shift: bool) {
        let open = self.section_open(tool);
        self.open_section(tool.id, !open, shift);
    }

    /// Keeps the section `id` open or closed, as [`Shell::open_section`] does with no Shift.
    pub(crate) fn set_section_open(&mut self, id: &str, open: bool) {
        self.open_section(id, open, false);
    }

    /// Keeps the section `id` open or closed, for this run and the next. Opening a
    /// processing tool's closes the other processing tools' sections in the tab shown,
    /// where Open one processing tool at a time is on, or off with `shift`, as darktable's
    /// Shift-click on a header (`dt_iop_gui_set_expanded`): never a utility's, nor another
    /// tab's, and a section closed closes alone.
    fn open_section(&mut self, id: &str, open: bool, shift: bool) {
        if open && self.workspace.single_tool != shift && workspaces::processing(id) {
            let shown = self.shown_tab();
            let others: Vec<&'static str> = (apertrust_tools::TOOLS.iter())
                .map(|tool| &tool.definition().tool)
                .filter(|tool| tool.id != id && shown.is_some_and(|tab| tab.holds(tool.id)))
                .filter(|tool| self.section_open(tool))
                .map(|tool| tool.id)
                .collect();
            for other in others {
                self.keep_section_open(other, false);
                self.workspace.closed.push(other);
            }
        }
        self.keep_section_open(id, open);
    }

    /// The tab a menu is for (decision 96): `asked`, a tab's place among the tabs shown, a
    /// place past them the Hidden tab's while it shows; else the tab shown, the Hidden tab
    /// and Find Tool…'s list included. None for any other place.
    fn tab_asked(&self, asked: Option<usize>) -> Option<&workspaces::Tab> {
        let tabs = self.workspace.shown.tabs().len();
        match asked {
            Some(tab) if tab < tabs => self.workspace.shown.tab(tab),
            Some(tab) if tab == tabs && self.hidden_shown() => {
                Some(self.workspace.shown.hidden_tab())
            }
            Some(_) => None,
            None => self.shown_tab(),
        }
    }

    /// Whether every tool of the tab `asked` ([`Shell::tab_asked`]) has its section open, or
    /// closed: what Expand All Tools and Collapse All Tools have nothing to do with. Pinned
    /// tools count, and a tab with no tool is both.
    pub(crate) fn every_section(&self, asked: Option<usize>) -> menus::Every {
        let tab = self.tab_asked(asked).into_iter();
        let tools = tab.flat_map(workspaces::Tab::tools).filter_map(declaration);
        let mut every = menus::Every {
            open: true,
            closed: true,
        };
        for tool in tools {
            match self.section_open(tool) {
                true => every.closed = false,
                false => every.open = false,
            }
        }
        every
    }

    /// Opens, or closes, every tool's section in the tab `asked` ([`Shell::tab_asked`]),
    /// pinned tools and utilities too, as Expand All Tools and Collapse All Tools ask
    /// (decision 96): the one place they run, other tabs' sections keeping their state, and,
    /// while Find Tool… is open, the search's alone ([`Shell::keep_section_open`]). Open one
    /// processing tool at a time is not asked, since every section is to open; a section
    /// closed turns its tool's picker off, as its own close does ([`Shell::closed_picker`]).
    pub(crate) fn open_all_sections(&mut self, asked: Option<usize>, open: bool) {
        let tab = self.tab_asked(asked).into_iter();
        let tools: Vec<&'static ToolDefinition> = tab
            .flat_map(workspaces::Tab::tools)
            .filter_map(declaration)
            .collect();
        for tool in tools {
            if self.section_open(tool) == open {
                continue;
            }
            self.keep_section_open(tool.id, open);
            if !open {
                self.workspace.closed.push(tool.id);
            }
        }
    }

    /// Keeps the section `id` open or closed alone; while Find Tool… is open, for the search
    /// alone, so the tab comes back as it was (decision 96).
    fn keep_section_open(&mut self, id: &str, open: bool) {
        if let Some(search) = &mut self.workspace.find {
            match open {
                true => search.opened.insert(id.to_owned()),
                false => search.opened.remove(id),
            };
            return;
        }
        if self.workspace.sections.get(id) != Some(&open) {
            self.workspace.sections.insert(id.to_owned(), open);
        }
    }

    /// Why the picker `active` turns off, where another's opening closed its tool's section
    /// since the last call, by the rule its own header's close follows ([`cursors::closed`];
    /// decision 104): a header's toggle, a reveal or Find Tool…'s, whichever opened it; or
    /// a reveal that closed the tab's other sections ([`Shell::reveal_in`]).
    pub(crate) fn closed_picker(&mut self, active: Option<PhotoModeRef>) -> Option<cursors::Ended> {
        let closed = std::mem::take(&mut self.workspace.closed);
        closed.iter().find_map(|tool| cursors::closed(tool, active))
    }

    /// Opens `tool`'s section where a tab lists it, as Shift-click on a step's History
    /// line asks, after darktable's Shift-click on a history item,
    /// which switches to the tool's group and expands it: the first tab that lists it is
    /// chosen, the section opened, for this run and the next, and scrolled to as the tab
    /// shows. A hidden tool is revealed in the Hidden tab, shown for the moment where Show
    /// Hidden Tools is off (decision 96). Anything else, as an operation's unowned
    /// parameters, changes nothing.
    pub(crate) fn reveal(&mut self, tool: &'static str, ctx: &egui::Context) {
        self.reveal_in(tool, self.workspace.shown.holding(tool), ctx);
    }

    /// Opens `tool`'s section in the tab shown at `tab`, chosen, as [`Shell::reveal`] does in
    /// the first tab that lists it; a hidden tool's in the Hidden tab, where `tab` is none.
    /// Every other open section of that tab, pinned or scrolling, is closed, as its header
    /// would close it, so the tool is the only one open there; other tabs are left as they
    /// are, and nothing reopens them.
    fn reveal_in(&mut self, tool: &'static str, tab: Option<usize>, ctx: &egui::Context) {
        if tab.is_none() && !self.workspace.shown.hides(tool) {
            return;
        }
        // The Tools panel, hidden, shown first (`docs/gui.md`, Hiding the Tools panel).
        self.show_panel(ctx);
        // Shown in its tab, so Find Tool…'s search, which would hide it, closes; never
        // where nothing is revealed. The tools found are drawn no more, as a tab left.
        if self.workspace.find.take().is_some() {
            self.left_tab();
        }
        match tab {
            Some(tab) => self.choose_tab(tab),
            None => self.choose_hidden(),
        }
        let others: Vec<&'static str> = (self.shown_tab().into_iter())
            .flat_map(workspaces::Tab::tools)
            .filter(|&id| id != tool)
            .filter(|id| declaration(id).is_some_and(|other| self.section_open(other)))
            .collect();
        for other in others {
            self.keep_section_open(other, false);
            self.workspace.closed.push(other);
        }
        self.set_section_open(tool, true);
        self.workspace.reveal = Some(tool);
        // The header a move earlier asked the focus for, in this tab too, gives way: never
        // scrolled to after the section revealed.
        self.workspace.focus_section = None;
        self.workspace.reveal_header = None;
    }

    /// What `definition`'s header is given by the shell (decision 93): its own
    /// ([`Shell::declared_head`]), then the layout's items in ⋯ ([`Shell::layout_head`]).
    pub(crate) fn head(
        &self,
        ctx: &egui::Context,
        definition: &ToolDefinition,
        state: &State,
        peek: bool,
    ) -> tool_panel::header::Head {
        self.head_with(ctx, definition, state, peek, None)
    }

    /// [`Shell::head`], with `item`, a processing tool's Show All Controls where it has
    /// More (decision 152), after the header's own items and a line, before the layout's.
    pub(crate) fn head_with(
        &self,
        ctx: &egui::Context,
        definition: &ToolDefinition,
        state: &State,
        peek: bool,
        item: Option<popup::Entry>,
    ) -> tool_panel::header::Head {
        let mut head = self.declared_head(ctx, definition, state, peek);
        if let Some(item) = item {
            if !head.options.is_empty() {
                head.options.push(popup::Entry::Separator);
            }
            head.options.push(item);
        }
        head.with_layout(self.layout_head(ctx, definition.id, state))
    }

    /// What `definition`'s header is given by the shell before the layout's part: its
    /// section open as kept, or as declared at first, peeking while `peek` holds, ⋯
    /// holding its declared items as the menu builder lists them, with the keymap's keys,
    /// enabled as `state` says, while Find Tool… is open where the tool lives
    /// ([`Shell::found`]), and for a tool with presets their folder.
    pub(crate) fn declared_head(
        &self,
        ctx: &egui::Context,
        definition: &ToolDefinition,
        state: &State,
        peek: bool,
    ) -> tool_panel::header::Head {
        tool_panel::header::Head {
            open: self.section_open(definition),
            peek,
            options: menus::options(ctx, definition.id, self.bound(), state),
            buttons: menus::header_buttons(ctx, definition, self.bound(), state),
            enabled: true,
            photo: None,
            layout: None,
            found: self.found(ctx, definition.id),
            presets: (definition.presets)
                .then(|| {
                    let alerts = platform::dialog_host::shows_alerts(ctx.os());
                    self.presets.menu(definition.id, alerts)
                })
                .flatten(),
            unready: None,
            accent_rocker: self.workspace.accent_on_rockers,
            temperature_scale: self.temperature_scale,
        }
    }

    /// What the workspace's layout gives `tool`'s header (decisions 83 and 96): where it is,
    /// and ⋯'s layout items, enabled as `state` says, for ⋯ to end with
    /// ([`menus::layout_items`]), then, a line before it, its Help (`section-help`; decision
    /// 97); nothing while a modal dialog is open, so screen readers are offered no move
    /// either, and none of these where the tool has no place in the workspace.
    pub(crate) fn layout_head(
        &self,
        ctx: &egui::Context,
        tool: &'static str,
        state: &State,
    ) -> tool_panel::header::Head {
        let state = State {
            section: self.placing(tool).filter(|_| !state.modal),
            ..*state
        };
        let receiving = self.workspace.shown.receiving();
        let tabs: Vec<menus::TabItem> = (self.workspace.shown.tabs().iter().zip(receiving))
            .map(|(tab, receives)| menus::TabItem {
                name: tab_name(ctx, tab),
                enabled: receives,
            })
            .collect();
        let mut options = menus::layout_items(ctx, tool, self.bound(), &state, &tabs);
        if state.section.is_some() {
            let help = ActionId::SECTION_HELP;
            menus::add_help(&mut options, help, self.bound(), &state, &translator(ctx));
        }
        tool_panel::header::Head {
            options,
            layout: state.section,
            ..tool_panel::header::Head::default()
        }
    }

    /// Whether the tab shown lists the tool a History line opened, which its sections
    /// scroll to this frame ([`Shell::reveal`]).
    pub(crate) fn revealing(&self) -> bool {
        let shown = self.shown_tab();
        self.workspace
            .reveal
            .is_some_and(|tool| shown.is_some_and(|tab| tab.holds(tool)))
    }

    /// Whether `tool` is the one revealed, which its tab scrolls to this frame
    /// ([`Shell::revealing`]).
    pub(crate) fn revealed(&self, tool: &str) -> bool {
        self.revealing() && self.workspace.reveal == Some(tool)
    }

    /// Whether `tool`'s collapsible group `group` is open: as the user left it, or
    /// closed (decision 29), but a utility's its declaration opens at first, as Export's
    /// Global options (decision 90).
    pub(crate) fn group_open(&self, tool: &str, group: &str) -> bool {
        let first = tool_panel::GROUP_OPEN || apertrust_tools::utility::opens(tool, group);
        self.group_open_or(tool, group, first)
    }

    /// Whether `tool`'s collapsible group `group` is open: as the user left it, or
    /// `default`, as Collections' Folders, open in folder mode, where it is Collections
    /// alone; while Find Tool… is open, as the search left it first.
    pub(crate) fn group_open_or(&self, tool: &str, group: &str, default: bool) -> bool {
        let searched = (self.workspace.find.as_ref())
            .and_then(|search| search.groups.get(&(tool.to_owned(), group.to_owned())));
        let kept = self.groups.get(tool).and_then(|groups| groups.get(group));
        searched.or(kept).copied().unwrap_or(default)
    }

    /// Opens or closes `tool`'s collapsible group `group`, for this run and the next.
    /// Resetting the tool leaves it as it is.
    pub(crate) fn toggle_group(&mut self, tool: &str, group: &str) {
        let open = !self.group_open(tool, group);
        self.set_group_open(tool, group, open);
    }

    /// Keeps `tool`'s collapsible group `group` open or closed, for this run and the next;
    /// while Find Tool… is open, for the search alone.
    pub(crate) fn set_group_open(&mut self, tool: &str, group: &str, open: bool) {
        // While Find Tool… is open, for the search alone, so the tab comes back as it was.
        if let Some(search) = &mut self.workspace.find {
            search
                .groups
                .insert((tool.to_owned(), group.to_owned()), open);
            return;
        }
        let groups = self.groups.entry(tool.to_owned()).or_default();
        groups.insert(group.to_owned(), open);
    }

    /// What `tool` shows first for the values `state` holds on the photo `image`, where this
    /// workspace shows main controls first and the tool hides rows behind More (decision
    /// 152); More open as the app keeps it, per tool, for every workspace.
    pub(crate) fn more(
        &self,
        tool: &dyn apertrust_tools::ProcessingTool,
        state: &apertrust_engine::session::ToolState,
        image: &apertrust_plugin::ImageContext,
    ) -> Option<crate::more::More> {
        if !self.workspace.shown.main_controls_first() {
            return None;
        }
        let id = tool.definition().tool.id;
        let values = crate::mirror::pending::values(state);
        let defaults = crate::mirror::pending::defaults(state);
        let open = self.group_open_or(id, crate::more::OPEN, false);
        crate::more::More::of(tool, (&values, &defaults), image, open)
    }

    /// How `tool`'s tabs with two views show now: as the user left it, at first in the
    /// view Settings › Editing says, else the one the tool's definition opens them in,
    /// Colour Balance's Colour grading in its wheels, the Colour Equalizer's tabs in
    /// their graphs and the others in their sliders (`docs/gui.md`, Show as).
    pub(crate) fn shown_as(&self, tool: &str) -> components::ShownAs {
        let sliders = self.show_as_sliders.get(tool).copied().unwrap_or_else(|| {
            match self.two_views_open_in {
                components::TwoViewsOpenIn::Sliders => true,
                components::TwoViewsOpenIn::Graphs => false,
                components::TwoViewsOpenIn::ToolsDefault => (apertrust_tools::TOOLS.iter())
                    .map(|found| found.definition())
                    .find(|definition| definition.tool.id == tool)
                    .is_none_or(|definition| definition.opens_in_sliders()),
            }
        });
        if sliders {
            components::ShownAs::Sliders
        } else {
            components::ShownAs::Graph
        }
    }

    /// Keeps `tool`'s tabs with two views shown as `shown`, for this run and the next: view
    /// state, never part of the edit.
    pub(crate) fn set_shown_as(&mut self, tool: &str, shown: components::ShownAs) {
        let sliders = shown == components::ShownAs::Sliders;
        self.show_as_sliders.insert(tool.to_owned(), sliders);
    }

    /// [`State::shown_as_sliders`]: a bit for each tool with a tab of two views whose tabs
    /// show as sliders now.
    pub(crate) fn shown_as_bits(&self) -> u64 {
        let sliders = |tool: &&str| self.shown_as(tool) == components::ShownAs::Sliders;
        (actions::show_as_tools().enumerate())
            .filter(|(_, tool)| sliders(tool))
            .fold(0, |bits, (at, _)| bits | 1 << at)
    }

    /// Shows `tool`'s tabs with two views as the other view, as ⋯ › Show as Sliders does and
    /// a middle-click on their graph.
    pub(crate) fn toggle_shown_as(&mut self, tool: &str) {
        self.set_shown_as(tool, self.shown_as(tool).other());
    }

    /// Whether the tab bar shows the tabs' names: as `tools_panel.tab_names` says, and
    /// always in Touch mode (decision 94).
    pub(crate) fn tab_names_shown(&self) -> bool {
        self.mode.names_shown(self.workspace.tab_names)
    }

    /// The workspace shown's name in the interface's language.
    pub(crate) fn workspace_name(&self, ctx: &egui::Context) -> String {
        match self
            .workspace
            .workspaces
            .listed()
            .iter()
            .find(|w| w.id == self.workspace.shown.id)
        {
            Some(listed) => match listed.name() {
                workspaces::Title::Message(message) => tr(ctx, &message),
                workspaces::Title::Own(name) => name,
            },
            None => self.workspace.shown.id.clone(),
        }
    }

    /// The Tools panel's tab bar, each tab's tooltip with its keys, the tabs that cannot be
    /// chosen yet drawn disabled, the Hidden tab last while it shows (decision 96). Its ⋮
    /// holds Show Hidden Tools and Workspace ▸, enabled as `state` says, then the tab bar's
    /// own items ([`menus::tools_panel`]), and
    /// carries the dot while `changing`, the hidden tools that change the photo
    /// ([`Shell::hidden_changing`]), names any. Returns the action of the tab clicked or
    /// the item chosen.
    pub(crate) fn tab_bar(
        &mut self,
        ui: &mut egui::Ui,
        state: &State,
        changing: &[&'static str],
    ) -> Option<ActionId> {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        self.tab_menu(&ctx, state);
        if self.workspace.find.is_some() {
            self.find_bar(ui, &words);
            return None;
        }
        // A tab a build knows in the interface's language, one of a person's own as written,
        // then the Hidden tab while it shows.
        let hidden = self
            .hidden_shown()
            .then(|| self.workspace.shown.hidden_tab());
        let shown: Vec<&workspaces::Tab> =
            self.workspace.shown.tabs().iter().chain(hidden).collect();
        let names: Vec<String> = shown.iter().map(|tab| tab_name(&ctx, tab)).collect();
        // The Hidden tab is chosen by its own action, after the twelve, and can always be
        // chosen, with nothing hidden saying so in its body.
        let hidden_at = hidden.is_some().then(|| self.workspace.shown.tabs().len());
        let action = |i: usize| match hidden_at {
            Some(at) if i == at => Some(ActionId::PANEL_TAB_HIDDEN),
            _ => ActionId::PANEL_TABS.get(i).copied(),
        };
        let tabs: Vec<PanelTab> = shown
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(i, (tab, name))| PanelTab {
                icon: tab.icon,
                name,
                shortcut: action(i).and_then(|id| self.keymap.tip(id, ctx.os(), &words)),
                enabled: hidden_at == Some(i) || tab.enabled(),
            })
            .collect();
        let chosen = match hidden_at {
            Some(at) if self.workspace.hidden_chosen => at,
            _ => self.workspace.panel_tab,
        };
        let says = (!changing.is_empty()).then(|| hidden_change(&ctx, changing));
        // Where `--conf` sets Show Hidden Tools for this run, its item says so, as a
        // Settings row does, in place of the dot's words. Then Workspace ▸, as View ›
        // Workspace lists it.
        let given = self
            .workspace
            .show_hidden_given
            .then(|| tool_panel::utility::overridden(&words));
        let tip = given.as_deref().or(says.as_deref());
        let workspaces = self.workspace_items(&ctx);
        let add = (self.adding_to(None)).and_then(|tab| self.add_tool_entry(&ctx, tab));
        let items = menus::tools_panel(&ctx, self.bound(), state, tip, &workspaces, add);
        let mut last = Vec::new();
        menus::add_help(&mut last, ActionId::HELP, self.bound(), state, &words);
        match TabBar::new(&tabs, chosen, self.tab_names_shown())
            .items(items)
            .last(last)
            .dot(says.as_deref())
            .focus(self.workspace.focus_tab.take())
            .show(ui)
        {
            Some(TabBarAction::Select(i)) => action(i),
            Some(TabBarAction::ShowNames(on)) => {
                self.workspace.tab_names = on;
                None
            }
            Some(TabBarAction::Chosen(id)) => match menus::tool_added(&id) {
                Some((tab, tool)) => {
                    self.add_tool(tab, tool, state, &ctx);
                    None
                }
                None => {
                    let chosen = menus::chosen(&self.registry, &id);
                    self.place_help(chosen, help::Place::ToolsPanel)
                }
            },
            Some(TabBarAction::Menu(asked)) => {
                self.open_tab_menu(&ctx, state, asked.tab, asked.at, asked.opener);
                None
            }
            None => None,
        }
    }

    /// The tab Add Tool ▸ adds to (decision 96): `asked`, a tab's place among the tabs
    /// shown, else the tab shown; none for the Hidden tab, or past the tabs shown.
    fn adding_to(&self, asked: Option<usize>) -> Option<usize> {
        let hidden = self.workspace.hidden_chosen && self.hidden_shown();
        match asked {
            Some(tab) => (tab < self.workspace.shown.tabs().len()).then_some(tab),
            None => (!hidden).then_some(self.workspace.panel_tab),
        }
    }

    /// Add Tool ▸ for the tab shown at `tab` ([`menus::add_tool`]), listing the tools it
    /// does not hold as the workspace has them, each with where it is: its tab's name, or
    /// Hidden ([`workspaces::Workspace::addable`]); none for a tab that takes no tool.
    fn add_tool_entry(&self, ctx: &egui::Context, tab: usize) -> Option<popup::Entry> {
        let words = translator(ctx);
        let hidden = tab_name(ctx, self.workspace.shown.hidden_tab());
        // Each under the tab its move takes it from ([`Shell::acting_tab`]).
        let hidden_chosen = self.workspace.hidden_chosen && self.hidden_shown();
        let shown = (!hidden_chosen).then_some(self.workspace.panel_tab);
        let listed: Vec<menus::AddTool> = (self.workspace.shown.addable(tab, shown)?.into_iter())
            .map(|(tool, at)| menus::AddTool {
                tool,
                name: tool_panel::tool_title(&words, tool),
                place: match at.and_then(|at| self.workspace.shown.tab(at)) {
                    Some(holding) => tab_name(ctx, holding),
                    None => hidden.clone(),
                },
            })
            .collect();
        Some(menus::add_tool(ctx, tab, &listed))
    }

    /// The tab bar's menu's popup (decision 96; `menus::Place::TabBar`).
    pub(crate) fn tab_menu_id() -> egui::Id {
        egui::Id::unique("tab bar menu")
    }

    /// Opens the tab bar's menu, hung from `at`, for the tab `asked` on, by its place among
    /// the tabs shown, else for the tab shown ([`Shell::tab_asked`]): Add Tool ▸, where the
    /// tab takes a tool ([`Shell::adding_to`]), then Expand All Tools and Collapse All Tools.
    /// Nothing opens on a tab still to come. Asked from the keys, the focus goes back to
    /// `opener` as it closes.
    pub(crate) fn open_tab_menu(
        &self,
        ctx: &egui::Context,
        state: &State,
        asked: Option<usize>,
        at: egui::Pos2,
        opener: Option<egui::Id>,
    ) {
        if self.tab_asked(asked).is_none() {
            return;
        }
        let add = match self.adding_to(asked) {
            Some(tab) => match self.add_tool_entry(ctx, tab) {
                Some(add) => Some(add),
                None => return,
            },
            None => None,
        };
        let every = self.every_section(asked);
        let all = menus::all_tools(ctx, self.bound(), state, asked, every);
        let anchor = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
        let request = menus::tab_bar(ctx, add, all, anchor);
        let request = match opener {
            Some(opener) => request.opened_by(opener),
            None => request,
        };
        popup::open(ctx, Self::tab_menu_id(), request);
    }

    /// The tab bar's menu, drawn while open; a tool chosen in it is added to its tab
    /// ([`Shell::add_tool`]), and Expand All Tools or Collapse All Tools opens or closes every
    /// section of the tab it was opened on ([`Shell::open_all_sections`]).
    fn tab_menu(&mut self, ctx: &egui::Context, state: &State) {
        let id = Self::tab_menu_id();
        if popup::is_open(ctx, id) {
            popup::show(ctx);
        }
        let Some(popup::Answer::Chosen(chosen)) = popup::answer(ctx, id) else {
            return;
        };
        if let Some((tab, tool)) = menus::tool_added(&chosen) {
            self.add_tool(tab, tool, state, ctx);
        } else if let Some((open, tab)) = menus::tab_all(&chosen) {
            self.open_all_sections(tab, open);
        }
    }

    /// Adds `tool` to the tab shown at `tab`, as Add Tool ▸ asks (decision 96): from another
    /// tab, as its ⋯'s Move Tool to Tab ▸ moves it, or hidden, as Show Tool in Tab ▸ shows
    /// it, each `section-move-to-tab-<tab + 1>` on it ([`Shell::run_on_section`]); then that
    /// tab is shown with the tool's section open, scrolled to ([`Shell::reveal_in`]).
    fn add_tool(&mut self, tab: usize, tool: &'static str, state: &State, ctx: &egui::Context) {
        let Some(&id) = ActionId::SECTION_MOVE_TO_TAB.get(tab) else {
            return;
        };
        self.run_on_section(tool, id, state, ctx);
        if self
            .workspace
            .shown
            .tab(tab)
            .is_some_and(|added| added.holds(tool))
        {
            self.reveal_in(tool, Some(tab), ctx);
        }
    }

    /// Find Tool…'s field in the tab bar's place (decision 96), the tools the text finds
    /// worked out again in the interface's language, `words`, before the panel lists them:
    /// typing finds them at once, Return opens the first, and ✕ closes the search. Escape is
    /// [`Shell::find_escape`]'s.
    fn find_bar(&mut self, ui: &mut egui::Ui, words: &Translator) {
        let names = self.tab_names_shown();
        let Some(search) = &mut self.workspace.find else {
            return;
        };
        search.refresh(words);
        let count = search.typed().then(|| search.found().order.len());
        let focus = std::mem::take(&mut search.focus);
        let asked = FindBar::new(&search.text, names)
            .focus(focus)
            .count(count)
            .show(ui);
        match asked {
            Some(FindBarAction::Typed(text)) => {
                search.text = text;
                search.refresh(words);
            }
            Some(FindBarAction::OpenFirst { typed }) => {
                // What the frame typed first, so the first is the new text's.
                if let Some(text) = typed {
                    search.text = text;
                    search.refresh(words);
                }
                if let Some(first) = search.found().order.first().copied() {
                    self.set_section_open(first, true);
                }
            }
            Some(FindBarAction::Close) => self.workspace.find = None,
            None => {}
        }
    }

    /// Escape while Find Tool… is open, before the Tools panel is drawn (decision 96): it
    /// closes the search at once, the tab shown before it coming back as it was, unless an
    /// open list or a text field below the field had the keys as the last frame ended,
    /// which Escape closes alone ([`Shell::find_keys`]), or a dialog is open.
    pub(crate) fn find_escape(&mut self, ctx: &egui::Context, state: &State) {
        let Some(search) = &self.workspace.find else {
            return;
        };
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if escape && !search.inner && !state.dialog && !state.modal {
            self.workspace.find = None;
            ctx.request_repaint();
        }
    }

    /// Notes, as the frame's last step, once its Tools panel, `panel`, Browser, Viewer and
    /// popups have drawn and its actions have run, whether an open list, a text field below
    /// Find Tool…'s field or a widget outside the panel has the keys, for the next frame's
    /// Escape ([`Shell::find_escape`]); and whether any widget has the focus but the zoomed
    /// photo's stop, a list is open or Find Tool…'s search, whose Escape the next frame's is
    /// then, left in the input for them, never the Select cursor's (decision 104). While a
    /// tool's photo mode is on, a picker or an Adjust photo mode (decision 124), Esc ends it
    /// wherever the focus is: only a field being typed in, an open list, Find Tool…'s search,
    /// a picker's own place on the photo, whose Esc ends it there, and an Adjust photo
    /// mode's drag under way, which Esc gives up ([`adjust::gives_up`]), keep the first.
    /// Enter is kept the same way by any of those or a widget focused, but the photo's
    /// stop or a frame on it, so a field's Enter leaves no photo mode ([`adjust::leaves`]).
    ///
    /// First, while the Tools panel is not drawn, hidden outside Touch mode's portrait
    /// ([`Shell::panel_drawn`]), Find Tool…'s search closes, as Esc would, so a panel not
    /// drawn never keeps Escape.
    ///
    /// [`adjust::gives_up`]: crate::photo_modes::adjust::gives_up
    /// [`adjust::leaves`]: crate::photo_modes::adjust::leaves
    pub(crate) fn find_keys(&mut self, ctx: &egui::Context, panel: egui::Rect) {
        if !self.panel_drawn(ctx) {
            self.workspace.find = None;
        }
        if let Some(search) = &mut self.workspace.find {
            search.inner = inner_keys(ctx, panel);
        }
        let focused = ctx.memory(|m| m.focused());
        let focused = focused.filter(|id| *id != zoom::photo_view_id());
        let typing =
            ctx.text_edit_focused() || popup::any_open(ctx) || self.workspace.find.is_some();
        self.workspace.escape_kept = if self.cursors.mode.in_photo_mode() {
            let dragging = crate::photo_modes::adjust::dragging(ctx);
            typing || focused == Some(pickers::photo_id()) || dragging
        } else {
            focused.is_some() || typing
        };
        let frame = crate::photo_modes::adjust::frame_id();
        self.workspace.enter_kept = typing || focused.is_some_and(|id| id != frame);
    }

    /// Shows the Tools panel's tab `tab`, chosen by the user: kept in `state.toml` as the
    /// workspace's tab last shown, the one kept before forgotten, even if it was one this
    /// build does not have. The Hidden tab shown for the moment goes.
    pub(crate) fn choose_tab(&mut self, tab: usize) {
        let Some(chosen) = self.workspace.shown.tab(tab) else {
            return;
        };
        self.recents.set_tab(&self.workspace.shown.id, &chosen.id);
        self.recents.save();
        if tab != self.workspace.panel_tab || self.workspace.hidden_chosen {
            self.left_tab();
        }
        self.workspace.panel_tab = tab;
        self.workspace.hidden_chosen = false;
        self.workspace.hidden_for_now = false;
    }

    /// The tab shown changed: the headers drawn in the one left no longer count, so a layout
    /// action later in the frame acts on none of its tools, and none takes the focus or is
    /// scrolled to, a move's earlier in the frame included, or a reveal still waiting for a
    /// collapsed bottom sheet's page: the tab shown may draw a header of the same tool, as
    /// Scopes'. The app sends the Metadata tool's drafts of the tab left as it next looks
    /// ([`Shell::take_tab_left`]).
    fn left_tab(&mut self) {
        self.workspace.headers.clear();
        self.workspace.focus_section = None;
        self.workspace.reveal_header = None;
        self.workspace.reveal = None;
        self.workspace.tab_left = true;
    }

    /// Whether the tab shown changed since the app last asked, by a reveal, a tab chosen,
    /// the Hidden tab, Find Tool… or a workspace shown: the Metadata tool's fields in the
    /// tab left are drawn no more to see their focus leave, so the app sends their drafts
    /// (decision 110).
    pub(crate) fn take_tab_left(&mut self) -> bool {
        std::mem::take(&mut self.workspace.tab_left)
    }
}

/// The name `tab` shows, in the interface's language: a tab a build knows by its message,
/// one of a person's own as its file writes it.
pub(crate) fn tab_name(ctx: &egui::Context, tab: &workspaces::Tab) -> String {
    match &tab.title {
        workspaces::Title::Message(message) => tr(ctx, message),
        workspaces::Title::Own(title) => title.clone(),
    }
}

/// What the dot on the Tools panel's ⋮ says while the hidden processing tools `changing`
/// change the photo, in the interface's language: "Hidden tools change this photo:
/// Exposure, Vignetting" (decision 96).
pub(crate) fn hidden_change(ctx: &egui::Context, changing: &[&'static str]) -> String {
    let words = translator(ctx);
    let names: Vec<String> = changing
        .iter()
        .map(|tool| words.text(&apertrust_tools::messages::title(tool)))
        .collect();
    let mut args = apertrust_ui::i18n::Args::new();
    // A comma between the names, as each of the four languages writes a list.
    args.set("tools", names.join(", "));
    words.text_with("tools-panel-hidden-change", Some(&args))
}

/// Whether something other than Find Tool…'s field has the keys this frame, so Escape is
/// its own (decision 96): an open list or menu, a text field below the field, a value
/// field in a tool found, or a widget outside the Tools panel, `panel`, as a tool found's
/// picker on the photo, so the search stays open while that tool is used.
fn inner_keys(ctx: &egui::Context, panel: egui::Rect) -> bool {
    let field = components::FindBar::field_id();
    let focused = ctx.memory(|m| m.focused());
    let outside = focused
        .filter(|id| *id != field)
        .and_then(|id| ctx.read_response(id))
        .is_some_and(|widget| !panel.contains_rect(widget.rect));
    let text = ctx.text_edit_focused() && focused != Some(field);
    popup::any_open(ctx) || text || outside
}
