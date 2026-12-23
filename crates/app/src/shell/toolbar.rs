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

//! The Toolbar as the shell draws it (decision 92; `docs/gui.md`, The Toolbar): its items
//! from the workspace's list, the toolbar menu, and the customise mode, with its draft, its
//! menu and the scrim over the window below. What can be placed on it is
//! [`crate::toolbar`]'s.

use std::collections::HashSet;
use std::time::Instant;

use apertrust_ui::components::{
    Jobs, SaveState, Toolbar, ToolbarAction, ToolbarButton, ToolbarEdit, ToolbarEntry, ToolbarSpot,
};
use apertrust_ui::{Icon, popup, theme, translator};
use eframe::egui;

use crate::actions::{ActionId, State};
use crate::menus::{Opened, context_popup};
use crate::window::TitleBar;
use crate::{
    FromToolbar, Shell, ToolbarAsked, actions, auto_adjust, cursors, customise, help, menus,
    reveal, tool_panel, toolbar, workspaces,
};

/// The Toolbar's customise mode as the shell keeps it (decision 92): its draft while the
/// mode is on, where its menu adds an item, and what a screen reader may still reach.
#[derive(Default)]
pub(crate) struct CustomiseMode {
    /// The mode's draft, while the mode is on.
    pub(crate) draft: Option<customise::CustomiseToolbar>,
    /// Where the customise menu open adds an item, by its place in the draft.
    pub(crate) adding_at: usize,
    /// While the mode is on, the accessibility nodes of the Toolbar and of the popups open,
    /// as the last frame drew them ([`Shell::note_reachable`]): the only targets of a
    /// screen reader's requests the dimmed window below lets through
    /// ([`Shell::keep_reachable`]).
    pub(crate) reachable: HashSet<egui::accesskit::NodeId>,
    /// How the platform reads the system's preference for less motion
    /// (`Platform::motion`), read as the mode starts; none in a shell no app made, which
    /// never asks for less.
    pub(crate) reduce_motion: Option<fn() -> bool>,
}

/// The Toolbar's actions that go under » last as it narrows, after the status words; a
/// tool's items go first, the app's own after them (decision 92).
const TOOLBAR_LAST: [ActionId; 2] = [ActionId::UNDO, ActionId::REDO];

impl Shell {
    /// The toolbar menu (decision 92; `menus::Place::Toolbar`), opened where the Toolbar
    /// asked for it this frame, `asked`, drawn while open, its items enabled from `state`
    /// ([`context_popup`]). Hide takes the item it opened on out of the workspace's list
    /// here ([`Shell::move_toolbar`]); the action of any other item chosen is returned, to
    /// run as its menu bar item's.
    pub(crate) fn toolbar_menu(
        &mut self,
        ctx: &egui::Context,
        asked: Option<ToolbarAsked>,
        state: &State,
    ) -> Option<ActionId> {
        let id = egui::Id::unique("toolbar menu");
        let kept = id.with("asked");
        if let Some(asked) = asked {
            ctx.data_mut(|d| d.insert_temp(kept, asked));
        }
        let kept = ctx.data(|d| d.get_temp::<ToolbarAsked>(kept));
        let item = kept.and_then(|kept| kept.item);
        let opened = asked.map(|asked| Opened {
            place: menus::Place::Toolbar,
            target: menus::Target::Toolbar { item: asked.item },
            anchor: egui::Rect::from_min_size(asked.at, egui::Vec2::ZERO),
            opener: asked.opener,
        });
        let chosen = context_popup(ctx, id, opened, self.bound(), state, None)?;
        // Customise Toolbar… opened on an item starts with that item selected.
        if chosen == ActionId::CUSTOMISE_TOOLBAR {
            if self
                .registry
                .action(chosen)
                .is_some_and(|a| a.enabled(state))
            {
                self.start_customising(item, ctx);
            }
            return None;
        }
        self.place_help(Some(chosen), help::Place::Toolbar)
    }

    /// Applies `change` to the workspace's Toolbar (decision 92), the whole list as it now
    /// is, ids this build does not know in their places, or the list taken out by Reset
    /// Toolbar: shown at once, and written into the workspace's file as a tab move is, once
    /// the layout has stood still.
    fn move_toolbar(&mut self, change: workspaces::Move, ctx: &egui::Context) {
        if !self.workspace.shown.apply(&change) {
            return;
        }
        self.workspace.workspaces.keep(&self.workspace.shown);
        self.workspace.newer_shown |= self.workspace.shown.newer;
        self.workspace
            .files
            .moved(&self.workspace.shown, change, Instant::now());
        ctx.request_repaint();
    }

    /// The Toolbar, its list's items from what can be placed (decision 92, [`toolbar::set`]),
    /// each action from the registry: what can't run is drawn disabled, and each tooltip
    /// carries its keys. With `title_bar`, the room the window's buttons take at its start,
    /// it is the window's title bar; with `caption`, it draws the caption buttons at its
    /// end, Restore in place of Maximise where `caption` says the window is maximised.
    /// `jobs` are the spinner's, the platform's file manager named here. Returns what was
    /// asked for, to run after the frame.
    pub(crate) fn toolbar(
        &self,
        ui: &mut egui::Ui,
        state: &State,
        saved: SaveState<'_>,
        title_bar: Option<f32>,
        caption: Option<bool>,
        jobs: Jobs<'_>,
    ) -> Option<FromToolbar> {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        if let Some(draft) = &self.customising.draft {
            return self.customising_toolbar(ui, draft, saved, title_bar, caption, jobs);
        }
        // Under a task or a dialog inside the main window the actions rest, drawn as they
        // are without it, never greyed, and at rest under the pointer (decision 114): what
        // it alone holds them from is left out of their look.
        let resting = state.inside;
        let at_rest = State {
            dialog: false,
            modal: false,
            dialog_window: false,
            inside: false,
            ..*state
        };
        let state = if resting { &at_rest } else { state };
        // The photo's history alone for Undo and Redo: a click takes the focus from a text
        // field first.
        let can = |action: &actions::Action| match action.id {
            ActionId::UNDO | ActionId::REDO => {
                state.can.contains(action.id) && action.enabled(state)
            }
            _ => action.enabled(state),
        };
        // The workspace's list (decision 92), what this build lacks skipped.
        let listed = toolbar::listed(self.workspace.shown.toolbar().iter().map(String::as_str));
        let mut tips: Vec<(ToolbarAction, String)> = Vec::new();
        tips.extend(
            self.keymap
                .tip(ActionId::MENU, ctx.os(), &words)
                .map(|tip| (ToolbarAction::Menu, tip)),
        );
        let entries = listed.iter().filter_map(|placed| {
            let entry = match (placed.kind, placed.id) {
                (toolbar::Kind::Part, "jobs") => ToolbarEntry::Jobs,
                (toolbar::Kind::Part, "save-state") => ToolbarEntry::SaveState,
                (toolbar::Kind::Part, "cursors") => ToolbarEntry::Cursors,
                (toolbar::Kind::Spacing, "space") => ToolbarEntry::Space,
                (toolbar::Kind::Spacing, _) => ToolbarEntry::FlexibleSpace,
                (toolbar::Kind::Part, _) => return None,
                (toolbar::Kind::App | toolbar::Kind::Tool(_), id) => {
                    let action = self.registry.named(id)?;
                    let (name, word, menu) = self.button_words(action, placed, state, &words);
                    // Why it cannot run, as its menu item says (decision 94).
                    let why = actions::why_unavailable(action.id, state)
                        .map(|id| menus::tip_words(id, &words));
                    let icon = self.toolbar_icon(action.id, placed.icon)?;
                    let mut button = ToolbarButton::new(action.id.0, icon, name)
                        .menu_words(menu)
                        .label(word)
                        .enabled(can(action))
                        .why(why)
                        .at_rest(resting)
                        .folds_first(placed.folds_first())
                        .folds_last(TOOLBAR_LAST.contains(&action.id));
                    // On while what it turns on is, as its menu item's check mark says.
                    if let Some(on) = action.checked(state) {
                        button = button.toggled(on);
                    }
                    // The Browser's, Grid's and Tools' say what a press does; why they
                    // cannot is their `why`.
                    if let Some(tip) = actions::panel_tip(action.id, state) {
                        button = button.tip(Some(words.text(tip)));
                    }
                    // Import…'s dot while a card with new photos is in (decision 85).
                    if action.id == ActionId::IMPORT {
                        button =
                            button.dot(self.import.card.as_ref().map(|card| card.words(&words)));
                    }
                    // Apply edit's line, what it applies: "Copied from IMG_2041.ARW: 5 tools".
                    if action.id == ActionId::APPLY_EDIT {
                        button = button.tip(self.copied.as_ref().map(|copied| copied.tip(&words)));
                    }
                    // A list beside it, its chevron's: Clipping warnings' overlays each alone,
                    // Guides' types and flips, Auto adjust's tools.
                    button = self.own_list(button, action.id, ctx.os(), state, &words);
                    if let Some(tip) = self.keymap.tip(action.id, ctx.os(), &words) {
                        tips.push((ToolbarAction::Button(action.id.0), tip));
                    }
                    ToolbarEntry::Button(button)
                }
            };
            // Each entry's id, which Customise Toolbar… from its menu starts selected; none
            // for a spacing, listed any number of times.
            Some((
                entry,
                (placed.kind != toolbar::Kind::Spacing).then_some(placed.id),
            ))
        });
        let (entries, items): (Vec<ToolbarEntry>, Vec<Option<&'static str>>) = entries.unzip();
        let mut bar = Toolbar::new()
            .entries(entries)
            .labels(self.labels_shown())
            .menu_button(self.drawn_menus)
            .menu_button_style(self.menu_button)
            .jobs(jobs.file_manager(reveal::FILE_MANAGER))
            .saved(saved)
            .update(self.update.clone().map(|button| button.at_rest(resting)));
        if let Some(inset) = title_bar {
            bar = bar.title_bar(true).start_inset(inset);
        }
        if let Some(maximised) = caption {
            bar = bar
                .caption_buttons(Some(self.caption_style))
                .maximised(maximised);
        }
        for (button, keys) in &tips {
            bar = bar.shortcut(*button, keys);
        }
        // The cursors' well, between the actions and the end (decision 104).
        let well = self.well(&ctx, state.photo);
        // Under a task inside the main window » and the well open nothing, drawn at rest.
        let shown = well.with(|cursors| {
            (bar.cursors(cursors.at_rest(resting)))
                .at_rest(resting)
                .show(ui)
        });
        let window = |gesture| Some(FromToolbar::Window(gesture));
        // Under a task inside the main window only the jobs spinner, the save state, the
        // menu button and the window's own controls act; its drawn close closes the task
        // first.
        let shown = shown.filter(|shown| {
            !resting
                || !matches!(
                    shown,
                    ToolbarAction::Cursors(_)
                        | ToolbarAction::ContextMenu(_)
                        | ToolbarAction::Button(_)
                        | ToolbarAction::Update
                        | ToolbarAction::UpdateNotes
                )
        });
        match shown? {
            ToolbarAction::Cursors(action) => match well.answer(action)? {
                cursors::Answer::Choose(cursor) => Some(FromToolbar::Cursor(cursor)),
                cursors::Answer::Again(cursor) => Some(FromToolbar::CursorAgain(cursor)),
                cursors::Answer::Item(pressed) => Some(FromToolbar::WellItem(pressed)),
            },
            ToolbarAction::MoveWindow => window(TitleBar::Move),
            ToolbarAction::TitleBarDoubleClick => window(TitleBar::DoubleClick),
            ToolbarAction::WindowMenu => window(TitleBar::Menu),
            ToolbarAction::ContextMenu(menu) => Some(FromToolbar::Menu(ToolbarAsked {
                item: menu.entry.and_then(|at| items.get(at).copied().flatten()),
                at: menu.at,
                opener: menu.opener,
            })),
            ToolbarAction::Minimise => window(TitleBar::Minimise),
            ToolbarAction::MaximiseOrRestore => window(TitleBar::MaximiseOrRestore),
            // Closing the window quits, through the app's way out; with a task inside the
            // main window it closes the task first.
            ToolbarAction::Close if resting => Some(FromToolbar::Action(ActionId::CLOSE_WINDOW)),
            ToolbarAction::Close => Some(FromToolbar::Action(ActionId::QUIT)),
            ToolbarAction::Jobs => Some(FromToolbar::Jobs),
            ToolbarAction::NotSaved => Some(FromToolbar::NotSaved),
            ToolbarAction::Update => Some(FromToolbar::Update),
            ToolbarAction::UpdateNotes => Some(FromToolbar::UpdateNotes),
            ToolbarAction::Menu => Some(FromToolbar::Action(ActionId::MENU)),
            // The edit state's, drawn only while customising ([`Shell::customising_toolbar`]).
            ToolbarAction::Edit(_) => None,
            ToolbarAction::Button(id) => match self.registry.named(id) {
                Some(action) => Some(FromToolbar::Action(action.id)),
                // An item of Auto adjust's list, its tool's id.
                None => auto_adjust::listed()
                    .iter()
                    .map(|tool| tool.definition().tool.id)
                    .find(|tool| *tool == id)
                    .map(FromToolbar::AutoAdjustTool),
            },
        }
    }

    /// The words of the Toolbar's button for `action`, which `placed` words: its name, its
    /// word under its icon, and what its item says under » ([`ToolbarButton::menu_words`]),
    /// its menu's title case in English. Apply edit says how many photos it applies to, as
    /// its menu item does; alone it keeps the Toolbar's own words on the button.
    fn button_words(
        &self,
        action: &actions::Action,
        placed: &toolbar::Placeable,
        state: &State,
        words: &apertrust_ui::Translator,
    ) -> (String, String, String) {
        let (mut name, word, mut menu) = placed.words.map_or_default(|message| {
            (
                words.text(message),
                toolbar::word(words, message),
                words.menu_text(message),
            )
        });
        if action.id == ActionId::APPLY_EDIT && state.photos > 1 {
            name = menus::words(action, &self.steps, state, words);
            menu.clone_from(&name);
        }
        (name, word, menu)
    }

    /// `button` of the action `id` with the list beside it its chevron opens, where the
    /// action has one (decision 92): Clipping warnings' overlays each alone, Guides' types
    /// and flips ([`Shell::guides_list`]), or Auto adjust's tools
    /// ([`Shell::auto_adjust_list`]).
    fn own_list(
        &self,
        button: ToolbarButton,
        id: ActionId,
        os: egui::os::OperatingSystem,
        state: &State,
        words: &apertrust_ui::Translator,
    ) -> ToolbarButton {
        if id == ActionId::AUTO_ADJUST {
            return self.auto_adjust_list(button, os, state, words);
        }
        if id == ActionId::GUIDES {
            return self.guides_list(button, os, state, words);
        }
        let Some(list) = menus::action_list(id.0) else {
            return button;
        };
        let entries = menus::list_entries(list, os, self.bound(), state, words);
        let ids = list.items.iter().map(|id| id.0).collect();
        button.list(words.text(list.name), entries, ids)
    }

    /// Guides' list on `button` (decision 92; `docs/gui.md`, An action's own list): its
    /// chevron opens the ten guide types, the one in use checked, a line, then Flip ▸; under
    /// » the button is a submenu, the action itself, a line, the types, a line and Flip ▸, as
    /// View › Guides ▸.
    fn guides_list(
        &self,
        button: ToolbarButton,
        os: egui::os::OperatingSystem,
        state: &State,
        words: &apertrust_ui::Translator,
    ) -> ToolbarButton {
        let (entries, ids) = menus::guides_list(os, self.bound(), state, words);
        let (folded, folded_ids) = menus::guides_folded(os, self.bound(), state, words);
        let name = words.text("toolbar-guides-options");
        button.list(name, entries, ids).menu(folded, folded_ids)
    }

    /// Auto adjust's list of tools on `button` (decision 143; `docs/gui.md`, Auto adjust):
    /// its chevron opens a check item for each tool with an auto adjust the workspace shows,
    /// in the pipeline's order, while the face is disabled too, but not where no tool has one, there being
    /// nothing to open; under » the button is a submenu, the action itself, a line, then
    /// the items.
    fn auto_adjust_list(
        &self,
        button: ToolbarButton,
        os: egui::os::OperatingSystem,
        state: &State,
        words: &apertrust_ui::Translator,
    ) -> ToolbarButton {
        let tools = auto_adjust::shown(auto_adjust::listed(), |tool| {
            self.workspace.shown.hides(tool)
        });
        let (checks, ids) = menus::auto_adjust_checks(&tools, &self.auto_adjust_skipped, words);
        let folded = menus::auto_adjust_folded(&checks, os, self.bound(), state, words);
        let name = words.text("toolbar-auto-adjust-options");
        let button = button.list(name, checks, ids.clone()).menu(folded, ids);
        if tools.is_empty() {
            button
        } else {
            button.list_always()
        }
    }

    /// Checks `tool` in Auto adjust's list where it was unchecked, unchecking those its auto
    /// adjust excludes, and unchecks it where it was checked (decision 143), kept at once in
    /// `auto_adjust.skipped`.
    pub(crate) fn toggle_auto_adjust(&mut self, tool: &str) {
        let listed = auto_adjust::listed();
        let found = listed.iter().find(|t| t.definition().tool.id == tool);
        let excludes: Vec<&str> = (found.into_iter())
            .flat_map(|t| auto_adjust::excludes(*t))
            .collect();
        auto_adjust::toggle(&mut self.auto_adjust_skipped, tool, &excludes);
    }

    /// The Toolbar in its edit state, as the customise mode draws `draft` (decision 92;
    /// `docs/gui.md`, The customise mode): every item enabled and at rest, its words and
    /// tooltip, a part's guard on a line of its own, what a drag's release does at each gap,
    /// and Done's tooltip naming the workspace. What the person did comes back as
    /// [`FromToolbar::Edit`]; the caption buttons still act on the window.
    fn customising_toolbar(
        &self,
        ui: &mut egui::Ui,
        draft: &customise::CustomiseToolbar,
        saved: SaveState<'_>,
        title_bar: Option<f32>,
        caption: Option<bool>,
        jobs: Jobs<'_>,
    ) -> Option<FromToolbar> {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let how = words.text("toolbar-customise-tip");
        let mut entries = Vec::new();
        let mut names = Vec::new();
        let mut tips = Vec::new();
        for id in draft.list() {
            let Some(placed) = toolbar::set().iter().find(|placed| placed.id == *id) else {
                continue;
            };
            let (entry, name, guard) = match (placed.kind, placed.id) {
                (toolbar::Kind::Part, "jobs") => (
                    ToolbarEntry::Jobs,
                    words.text("jobs-name"),
                    Some("toolbar-guard-jobs"),
                ),
                (toolbar::Kind::Part, "save-state") => (
                    ToolbarEntry::SaveState,
                    words.text("toolbar-save-state"),
                    Some("toolbar-guard-save-state"),
                ),
                (toolbar::Kind::Part, _) => (
                    ToolbarEntry::Cursors,
                    words.text("cursor-well"),
                    Some("toolbar-guard-cursors"),
                ),
                (toolbar::Kind::Spacing, "space") => {
                    (ToolbarEntry::Space, words.text("toolbar-space"), None)
                }
                (toolbar::Kind::Spacing, _) => (
                    ToolbarEntry::FlexibleSpace,
                    words.text("toolbar-flexible-space"),
                    None,
                ),
                (toolbar::Kind::App | toolbar::Kind::Tool(_), id) => {
                    let Some(action) = self.registry.named(id) else {
                        continue;
                    };
                    let Some(icon) = self.toolbar_icon(action.id, placed.icon) else {
                        continue;
                    };
                    let (name, word) = placed.words.map_or_default(|message| {
                        (words.text(message), toolbar::word(&words, message))
                    });
                    // A tool's own action is prefixed by its tool's title, as its tooltip is.
                    let name = match placed.kind {
                        toolbar::Kind::Tool(tool) if id.starts_with("tool-") => {
                            format!("{}: {name}", tool_panel::tool_title(&words, tool))
                        }
                        _ => name,
                    };
                    // Folding as at rest, so the fold marks are the Toolbar's own.
                    let button = ToolbarButton::new(action.id.0, icon, name.clone())
                        .label(word)
                        .folds_first(placed.folds_first())
                        .folds_last(TOOLBAR_LAST.contains(&action.id));
                    (ToolbarEntry::Button(button), name, None)
                }
            };
            let tip = match guard {
                Some(guard) => format!("{name}\n{how}\n{}", words.text(guard)),
                None => format!("{name}\n{how}"),
            };
            entries.push(entry);
            names.push(name);
            tips.push(tip);
        }
        // What a release does at each gap: to the start, or after the item before it.
        let mut release = vec![words.text("toolbar-customise-release-start")];
        release.extend(names.iter().map(|name| {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("item", name.as_str());
            words.text_with("toolbar-customise-release", Some(&args))
        }));
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("workspace", self.workspace_name(&ctx));
        let mut done = words.text_with("toolbar-customise-done-tip", Some(&args));
        if self.workspace.shown.newer {
            done = format!("{done}\n{}", words.text("toolbar-customise-newer"));
        }
        let since = ctx.input(|i| i.time) - draft.started_at;
        let wiggle = f64::from(theme(&ctx).motion.wiggle_ms) / 1000.0;
        if !draft.still && since < wiggle {
            ctx.request_repaint();
        }
        let edit = apertrust_ui::components::Customising::new(names, tips)
            .selected(draft.selected())
            .marked(words.text("toolbar-customise-marked"))
            .release(release)
            .done(done, self.workspace.shown.newer)
            .since(since, draft.still)
            .keep_focus(true);
        let mut bar = Toolbar::new()
            .entries(entries)
            .labels(self.labels_shown())
            .menu_button(self.drawn_menus)
            .menu_button_style(self.menu_button)
            .jobs(jobs.file_manager(reveal::FILE_MANAGER))
            .saved(saved)
            .customising(edit);
        if let Some(inset) = title_bar {
            bar = bar.title_bar(true).start_inset(inset);
        }
        if let Some(maximised) = caption {
            bar = bar
                .caption_buttons(Some(self.caption_style))
                .maximised(maximised);
        }
        let well = self.well(&ctx, false);
        let window = |gesture| Some(FromToolbar::Window(gesture));
        match well.with(|cursors| bar.cursors(cursors).show(ui))? {
            ToolbarAction::Edit(edit) => Some(FromToolbar::Edit(edit)),
            ToolbarAction::Minimise => window(TitleBar::Minimise),
            ToolbarAction::MaximiseOrRestore => window(TitleBar::MaximiseOrRestore),
            // Closing the window cancels the mode, then quits, through the app's way out.
            ToolbarAction::Close => Some(FromToolbar::Action(ActionId::QUIT)),
            // The guards of a part the list leaves out, as at rest.
            ToolbarAction::Jobs => Some(FromToolbar::Jobs),
            ToolbarAction::NotSaved => Some(FromToolbar::NotSaved),
            _ => None,
        }
    }

    /// The icon the Toolbar draws the action `id` with, `placed` its own: the Browser's
    /// where Browser Position puts it ([`actions::browser_icon`]), Grid's and the Tools
    /// panel's where Tools Panel Position puts it ([`actions::grid_icon`],
    /// [`actions::tools_panel_icon`]).
    pub(crate) fn toolbar_icon(&self, id: ActionId, placed: Option<Icon>) -> Option<Icon> {
        match id {
            ActionId::BROWSER => Some(actions::browser_icon(self.browser.position)),
            ActionId::BROWSER_GRID => Some(actions::grid_icon(self.panel_position)),
            ActionId::TOOLS_PANEL => Some(actions::tools_panel_icon(self.panel_position)),
            _ => placed,
        }
    }

    /// The labels the Toolbar shows: the draft's while customising, else `toolbar.labels`;
    /// always in Touch mode, whatever either says (decision 94).
    pub(crate) fn labels_shown(&self) -> bool {
        let labels =
            (self.customising.draft.as_ref()).map_or(self.toolbar_labels, |draft| draft.labels());
        self.mode.names_shown(labels)
    }

    /// Puts the main window into the Toolbar's customise mode (decision 92), `item` the one
    /// the toolbar menu opened on selected, and says so.
    pub(crate) fn start_customising(&mut self, item: Option<&str>, ctx: &egui::Context) {
        if self.customising.draft.is_some() {
            return;
        }
        let draft = customise::CustomiseToolbar::new(
            self.workspace.shown.toolbar(),
            &self.workspace.shown.default_toolbar(),
            self.workspace.shown.keeps_toolbar(),
            self.toolbar_labels,
            item,
            ctx.input(|i| i.time),
            self.customising.reduce_motion.is_some_and(|read| read()),
        );
        let words = translator(ctx);
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("workspace", self.workspace_name(ctx));
        args.set("count", draft.list().len());
        self.say(words.text_with("toolbar-customise-entered", Some(&args)));
        self.customising.draft = Some(draft);
        ctx.request_repaint();
    }

    /// Leaves the customise mode: Done writes the draft once, the list through the
    /// workspace's file and the labels through the setting, only what changed; a cancel,
    /// from Esc, closing the window or Quit, writes nothing.
    pub(crate) fn finish_customising(&mut self, done: bool, ctx: &egui::Context) {
        let Some(draft) = self.customising.draft.take() else {
            return;
        };
        popup::dismiss(ctx, Self::customise_menu_id());
        let words = translator(ctx);
        if !done {
            self.say(words.text("toolbar-customise-unchanged"));
            return;
        }
        let written = draft.written();
        if let Some(change) = written.list {
            self.move_toolbar(change, ctx);
        }
        if let Some(labels) = written.labels {
            self.toolbar_labels = labels;
        }
        self.say(words.text("toolbar-customise-saved"));
        ctx.request_repaint();
    }

    /// The customise menu's popup (decision 92).
    fn customise_menu_id() -> egui::Id {
        egui::Id::unique("customise menu")
    }

    /// What the Toolbar's edit state reported this frame, `edit`, made into a change of the
    /// draft, and the customise menu, opened as it asks and drawn while open, `state` what
    /// its items can do: the actions chosen in it are returned, to run as any action, but
    /// Add ▸'s, which change the draft here.
    pub(crate) fn customise(
        &mut self,
        ctx: &egui::Context,
        edit: Option<ToolbarEdit>,
        state: &State,
    ) -> Vec<ActionId> {
        let mut run = Vec::new();
        match edit {
            Some(ToolbarEdit::Select(at)) => {
                if let Some(draft) = &mut self.customising.draft {
                    draft.select(Some(at));
                }
            }
            Some(ToolbarEdit::Move { from, to }) => self.move_item(from, to, ctx),
            Some(ToolbarEdit::Remove(at)) => self.remove_item(at, ctx),
            Some(ToolbarEdit::Done) => self.finish_customising(true, ctx),
            Some(ToolbarEdit::Cancel) => self.finish_customising(false, ctx),
            Some(ToolbarEdit::Menu(menu)) => self.open_customise_menu(ctx, menu, state),
            None => {}
        }
        let id = Self::customise_menu_id();
        if popup::is_open(ctx, id) {
            popup::show(ctx);
        }
        if let Some(popup::Answer::Chosen(chosen)) = popup::answer(ctx, id) {
            if let Some(item) = menus::toolbar_added(&chosen) {
                self.add_item(item, ctx);
            } else if let Some(action) = menus::chosen(&self.registry, &chosen) {
                run.push(action);
            }
        }
        run
    }

    /// Opens the customise menu where the edit state asked: on an item, which it selects,
    /// Add ▸ adding after it; in a gap, nothing selected, Add ▸ adding there.
    fn open_customise_menu(
        &mut self,
        ctx: &egui::Context,
        menu: apertrust_ui::components::EditMenu,
        state: &State,
    ) {
        let labels = self.labels_shown();
        let Some(draft) = &mut self.customising.draft else {
            return;
        };
        let at = match menu.at {
            ToolbarSpot::Entry(at) => {
                draft.select(Some(at));
                at + 1
            }
            ToolbarSpot::Gap(at) => {
                // From the keys with nothing selected, at the start.
                draft.select(None);
                at
            }
        };
        self.customising.adding_at = at;
        let mut state = State {
            toolbar_place: (draft.selected()).map(|at| (at, draft.list().len())),
            ..*state
        };
        state.can.set(ActionId::RESET_TOOLBAR, draft.resettable());
        state.checked.set(ActionId::TOOLBAR_LABELS, labels);
        let words = translator(ctx);
        let anchor = egui::Rect::from_min_size(menu.pos, egui::Vec2::ZERO);
        let bound = actions::Bound {
            registry: &self.registry,
            keymap: &self.keymap,
        };
        let request = menus::customise(bound, &state, ctx.os(), &words, draft.list(), anchor);
        let request = match menu.opener {
            Some(opener) => request.opened_by(opener),
            None => request,
        };
        popup::open(ctx, Self::customise_menu_id(), request);
    }

    /// Moves the draft's item at `from` to `to`, and says so: "Undo moved after Redo, 5 of
    /// 15".
    pub(crate) fn move_item(&mut self, from: usize, to: usize, ctx: &egui::Context) {
        let Some(draft) = &mut self.customising.draft else {
            return;
        };
        if !draft.move_item(from, to) {
            return;
        }
        let list = draft.list().to_vec();
        self.say(placed_words(ctx, "toolbar-customise-moved", &list, to));
    }

    /// Takes the draft's item at `at` out, and says so: "Undo removed".
    pub(crate) fn remove_item(&mut self, at: usize, ctx: &egui::Context) {
        let Some(draft) = &mut self.customising.draft else {
            return;
        };
        let Some(id) = draft.remove(at) else {
            return;
        };
        let words = translator(ctx);
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("item", menus::item_words(&words, id));
        self.say(words.text_with("toolbar-customise-removed", Some(&args)));
    }

    /// Adds `item` where the customise menu opened, and says so: "Open… added after Redo, 7
    /// of 16".
    fn add_item(&mut self, item: &'static str, ctx: &egui::Context) {
        let Some(draft) = &mut self.customising.draft else {
            return;
        };
        let Some(at) = draft.add(item, self.customising.adding_at) else {
            return;
        };
        let list = draft.list().to_vec();
        self.say(placed_words(ctx, "toolbar-customise-added", &list, at));
    }

    /// Records, once a frame while customising and after everything has drawn, the
    /// accessibility nodes a screen reader may still reach (decision 92): the widgets whose
    /// visible part is centred in the Toolbar's rect, `toolbar`, so a Tools panel control
    /// scrolled up out of its view is not among them, and every widget on a foreground layer
    /// or above, which are the open popups' and also the notices' (the batch bar's and the
    /// start window's), since the layer is all that tells them apart. Nothing is kept
    /// outside the mode.
    pub(crate) fn note_reachable(&mut self, ctx: &egui::Context, toolbar: egui::Rect) {
        let reachable = &mut self.customising.reachable;
        reachable.clear();
        if self.customising.draft.is_none() {
            return;
        }
        ctx.viewport(|viewport| {
            for (layer, widgets) in viewport.this_pass.widgets.layers() {
                let popup = layer.order >= egui::Order::Foreground;
                let inside =
                    |rect: egui::Rect| rect.is_positive() && toolbar.contains(rect.center());
                let ids = (widgets.iter()).filter(|w| popup || inside(w.interact_rect));
                reachable.extend(ids.map(|w| w.id.accesskit_id()));
            }
        });
    }

    /// Takes out of `events`, the next frame's, every request of a screen reader whose
    /// target the Toolbar and its popups do not hold, focus and scroll ones among them,
    /// while customising: the scrim takes the pointer, and the dimmed window below must
    /// take no input from any source (decision 92), which `set_modal` only hints at.
    pub(crate) fn keep_reachable(&self, events: &mut Vec<egui::Event>) {
        if self.customising.draft.is_none() {
            return;
        }
        events.retain(|event| match event {
            egui::Event::AccessKitActionRequest(request) => {
                self.customising.reachable.contains(&request.target_node)
            }
            _ => true,
        });
    }

    /// The scrim over the window below the Toolbar, `toolbar`, while customising (decision
    /// 92): an area of its own, never `egui::Modal`, which would block the Toolbar too,
    /// taking every press and drop there so the dimmed window takes no input, fading in over
    /// `open_ms`, at once with reduced motion.
    pub(crate) fn scrim(&self, ctx: &egui::Context, toolbar: egui::Rect) {
        let Some(draft) = &self.customising.draft else {
            return;
        };
        let t = theme(ctx);
        let window = ctx.content_rect();
        let below =
            egui::Rect::from_min_max(egui::pos2(window.left(), toolbar.bottom()), window.max);
        let length = f64::from(t.motion.open_ms) / 1000.0;
        let since = ctx.input(|i| i.time) - draft.started_at;
        let shown = if draft.still || length <= 0.0 {
            1.0
        } else {
            (since / length).clamp(0.0, 1.0) as f32
        };
        if shown < 1.0 {
            ctx.request_repaint();
        }
        egui::Area::new(egui::Id::unique("customise scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(below.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(below.size(), egui::Sense::click_and_drag());
                ui.painter()
                    .rect_filled(rect, 0.0, t.colors.scrim.gamma_multiply(shown));
            });
    }
}

/// What screen readers hear of an item of `list` added or moved to `at` (decision 92), the
/// message `message`: "Undo moved after Redo, 5 of 15", or to the start.
fn placed_words(ctx: &egui::Context, message: &str, list: &[&'static str], at: usize) -> String {
    let words = translator(ctx);
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("item", menus::item_words(&words, list[at]));
    args.set("at", at + 1);
    args.set("of", list.len());
    match at.checked_sub(1).map(|before| list[before]) {
        Some(before) => {
            args.set("after", menus::item_words(&words, before));
            words.text_with(message, Some(&args))
        }
        None => words.text_with(&format!("{message}-start"), Some(&args)),
    }
}
