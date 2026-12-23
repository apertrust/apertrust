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

//! An action run by the shell (`docs/gui.md`, Keyboard and actions): its intent applied,
//! or its command handed back for the session, where it can run as the frame finds it;
//! and Tab's move through the regions, which F6's shares.

use apertrust_engine::session::Command;
use apertrust_ui::components::BrowserBarAction;
use apertrust_ui::{popup, tr};
use eframe::egui;

use crate::actions::{self, ActionId, Emit, Intent, State, focusable};
use crate::shell::Ask;
use crate::{Shell, collections, cursors, export, help, zoom};

impl Shell {
    /// Runs `id` if it can run where it is in `state`: applies its intent, or returns its
    /// command for the session. Keys, clicks and the menu button's menu's choices arrive
    /// here after the frame, the Mac's menus' choices before it (`App::logic`); `regions`
    /// are the frame's Toolbar, viewer bar, Tools panel and Browser, for F6. Undo and Redo
    /// act on a text field with the focus, handing it its own keys for the next frame
    /// (decision 39).
    pub(crate) fn run(
        &mut self,
        id: ActionId,
        state: &State,
        ctx: &egui::Context,
        regions: &[egui::Rect],
    ) -> Option<Command> {
        // A layout action's availability depends on where its section is as it runs, so
        // two in one frame each see the other's move (decision 83); a section's Help's on
        // there being one.
        let placed;
        let state = if self.registry.acts_on_section(id) {
            let section = self
                .focused_section(ctx)
                .and_then(|tool| self.placing(tool));
            placed = State { section, ..*state };
            &placed
        } else {
            state
        };
        let action = self.registry.action(id).filter(|a| a.enabled(state))?;
        let emits = action.emits.clone();
        if state.text
            && let Some(keys) = actions::field_keys(id, ctx.os())
        {
            self.field_keys.extend(keys);
            ctx.request_repaint();
            return None;
        }
        match emits {
            Emit::Command(command) => Some(command),
            Emit::Intent(intent) => {
                self.apply(intent, ctx, regions);
                None
            }
            Emit::Later => None,
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per Intent, each the shell's own change for it"
    )]
    pub(crate) fn apply(&mut self, intent: Intent, ctx: &egui::Context, regions: &[egui::Rect]) {
        match intent {
            Intent::About => self.about.open(ctx),
            Intent::CheckForUpdates => self.ask(Ask::CheckForUpdates),
            Intent::Help(topic) => self.ask(Ask::Help(topic)),
            Intent::Feedback(form) => self.ask(Ask::Feedback(form)),
            Intent::Learn => self.flip_learn(ctx),
            Intent::GetSamples => self.ask(Ask::GetSamples),
            Intent::Welcome => self.ask(Ask::Welcome),
            Intent::ShowLog => self.ask(Ask::ShowLog),
            Intent::ShowJobs => self.ask(Ask::ShowJobs),
            Intent::Settings => self.ask(Ask::Settings),
            Intent::CustomiseWorkspace => self.ask(Ask::CustomiseWorkspace),
            Intent::Open => self.ask(Ask::Open),
            Intent::OpenFolder => self.ask(Ask::OpenFolder),
            // The folder its item showed, though the list has changed since.
            Intent::OpenRecent(place) => {
                if let Some(path) = self.menu_recents.get(place) {
                    self.ask(Ask::OpenRecent(path.clone()));
                }
            }
            Intent::ClearRecent => {
                self.recents.clear();
                self.recents.save();
            }
            Intent::Close => self.ask(Ask::Close),
            // The tool's tab, the Photos tab in the Complete workspace: chosen, opened, and
            // scrolled to.
            Intent::Import => self.open_import(),
            Intent::Export => self.reveal(export::ID, ctx),
            Intent::ExportAgain => self.ask(Ask::ExportAgain),
            Intent::Step { next } => self.ask(Ask::Step(next)),
            Intent::Rate(rate) => self.ask(Ask::Rate(rate)),
            Intent::DiscardHistory => self.ask(Ask::DiscardHistory),
            Intent::CompressHistory => self.ask(Ask::CompressHistory),
            Intent::CreateStyle => self.ask(Ask::CreateStyle),
            Intent::CopyEdit => self.ask(Ask::CopyEdit),
            Intent::ApplyEdit => self.ask(Ask::ApplyEdit),
            Intent::ToolAction { tool, action } => self.ask(Ask::ToolAction { tool, action }),
            Intent::Enable(tool) => self.ask(Ask::Enable(tool)),
            Intent::AutoAdjust(tool) => self.ask(Ask::AutoAdjust(tool)),
            Intent::AutoAdjustChecked => self.ask(Ask::AutoAdjustChecked),
            Intent::ShowAs(tool) => self.toggle_shown_as(tool),
            Intent::TemperatureScale(scale) => self.temperature_scale = scale,
            Intent::Menu => self.menu = true,
            // While customising, the draft's (decision 92).
            Intent::ToolbarLabels => match &mut self.customising.draft {
                Some(draft) => {
                    draft.flip_labels();
                    let on = if draft.labels() {
                        "toolbar-customise-labels-on"
                    } else {
                        "toolbar-customise-labels-off"
                    };
                    self.say(tr(ctx, on));
                }
                None => self.toolbar_labels = !self.toolbar_labels,
            },
            Intent::CustomiseToolbar => self.start_customising(None, ctx),
            Intent::ToolbarMoveLeft | Intent::ToolbarMoveRight => {
                let at = self
                    .customising
                    .draft
                    .as_ref()
                    .and_then(|draft| draft.selected());
                if let Some(at) = at {
                    let to = if intent == Intent::ToolbarMoveLeft {
                        at.checked_sub(1)
                    } else {
                        Some(at + 1)
                    };
                    if let Some(to) = to {
                        self.move_item(at, to, ctx);
                    }
                }
            }
            Intent::ToolbarRemove => {
                let at = self
                    .customising
                    .draft
                    .as_ref()
                    .and_then(|draft| draft.selected());
                if let Some(at) = at {
                    self.remove_item(at, ctx);
                }
            }
            Intent::ToolbarDone => self.finish_customising(true, ctx),
            // Run on its item by the toolbar menu alone ([`Shell::toolbar_menu`]): with no
            // item it never runs from here.
            // The customise mode's alone: the draft made the default.
            Intent::ResetToolbar => {
                if let Some(draft) = &mut self.customising.draft {
                    draft.reset();
                    self.say(tr(ctx, "toolbar-customise-reset"));
                }
            }
            Intent::View(view) => self.view = view,
            // A tab bar's menu lists tools under the tab shown as it opened.
            Intent::PanelTab(tab) => {
                popup::dismiss(ctx, Self::tab_menu_id());
                self.choose_tab(tab);
            }
            Intent::HiddenTab => {
                popup::dismiss(ctx, Self::tab_menu_id());
                if self.hidden_shown() {
                    self.choose_hidden();
                }
            }
            Intent::ShowHiddenTools => self.toggle_show_hidden(),
            Intent::ExpandAllTools => self.open_all_sections(None, true),
            Intent::CollapseAllTools => self.open_all_sections(None, false),
            // The hidden Tools panel shown first, its search opened: hiding it closed the
            // search.
            Intent::FindTool => {
                self.show_panel(ctx);
                self.toggle_find();
            }
            Intent::Workspace(id) => {
                // A tab bar's menu open on the workspace left lists its tabs' places.
                popup::dismiss(ctx, Self::tab_menu_id());
                self.switch_workspace(id);
            }
            Intent::Section(change) => {
                if let Some(tool) = self.focused_section(ctx) {
                    self.move_section(tool, change, ctx);
                }
            }
            // In a place's menu, run on the place by the menu ([`Shell::place_help`]); from
            // here, on the tool whose header has the focus, as a section's Help is.
            Intent::SectionHelp => {
                if let Some(tool) = self.focused_section(ctx) {
                    self.help_on_tool(tool);
                }
            }
            // By a key, a tool's header's Help, else the Viewer's while it has the focus.
            Intent::HelpHere => {
                if let Some(tool) = self.focused_section(ctx) {
                    self.help_on_tool(tool);
                } else if actions::viewer_focused(ctx) {
                    self.help_on(help::Place::Viewer);
                }
            }
            // Run on its step by the step's menu alone ([`Shell::step_menu`]): with no step
            // it never runs from here.
            Intent::HistoryStep(_) => {}
            // Run on its job by the jobs window's row menu alone (`jobs::Window`): with no
            // job it never runs from here.
            Intent::Job(_) => {}
            // Revealed as any tool is, in the first tab holding it, else in the Hidden tab
            // (decision 96): opened, scrolled to and the only section open there, Find
            // Tool…'s search, which would hide it, closed first.
            Intent::ShowCollections => self.reveal(collections::ID, ctx),
            Intent::ScaleUp | Intent::ScaleDown => {
                let up = intent == Intent::ScaleUp;
                ctx.set_zoom_factor(actions::step_scale(ctx.zoom_factor(), up));
            }
            Intent::ScaleReset => ctx.set_zoom_factor(1.0),
            Intent::TouchMode => self.set_mode(self.mode.toggled(), ctx),
            Intent::NextRegion | Intent::PreviousRegion => {
                let forward = intent == Intent::NextRegion;
                let focused = ctx.memory(|m| m.focused());
                if let Some(id) = actions::next_region(regions, &focusable(ctx), focused, forward) {
                    self.give_focus(ctx, id);
                }
            }
            Intent::FullScreen => {
                let on = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!on));
            }
            Intent::GuideLayout => self.guide_layout(),
            // The main window, the app's one: a dialog's own is the app's to close. A close
            // the app leaves by, never the start window's own. Restart is Quit by now
            // (`App::run_actions`).
            // Closing the window with a task inside it closes the task first (decision 114).
            Intent::CloseWindow if self.inside.is_some() => {
                self.close_inside(ctx);
            }
            Intent::CloseWindow | Intent::Quit | Intent::Restart => {
                // A task inside the main window closed as Close closes it, sending what it
                // sends as it goes; the customise mode cancelled: its draft is never written.
                self.close_inside(ctx);
                self.finish_customising(false, ctx);
                self.leaving = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            // Read while held, by the sections.
            Intent::Peek | Intent::PanHeld => {}
            Intent::Cursor(cursor) => {
                // Esc, Select's key, turns the View on off too (decision 107).
                if cursor == cursors::Cursor::SELECT {
                    self.ask(Ask::ViewOff);
                }
                self.choose_cursor(cursor, ctx);
            }
            Intent::BrowserBar(BrowserBarAction::Position(place)) => self.put_browser(place),
            Intent::BrowserBar(chosen) => self.browser.apply(chosen),
            // Hidden or shown again as it was: its place, lines, sort and size are kept.
            Intent::Browser => self.flip_browser(),
            // On, the Browser covers the Viewer, shown where it was hidden; off, both come
            // back as they were (`docs/gui.md`, Grid).
            Intent::BrowserGrid => self.set_grid(!self.grid.on),
            // Hidden or shown again as it was: its tab, sections, width and side are kept.
            Intent::ToolsPanel => self.flip_panel(),
            Intent::ToolsPanelPosition(position) => self.put_tools_panel(position),
            Intent::Background(background) => {
                self.viewer.background = Some(background);
                apertrust_ui::set_theme(ctx, self.look());
            }
            Intent::Guides => self.guides = !self.guides,
            Intent::Clipping(which) => self.warn_clipping(which),
            Intent::ScopesClippingMarks => self.toggle_clipping_marks(),
            // A type chosen is a type to see: the guides turn on with it.
            Intent::GuideType(kind) => {
                self.guide.kind = kind;
                self.guides = true;
            }
            Intent::GuideFlip(flip) => self.guide.flip = flip,
            // About the pointer where it is over the photo, else the view's centre.
            Intent::Zoom(step) => {
                let pointer = ctx.pointer_hover_pos();
                let about = (self.zoom.pointed.zip(pointer))
                    .filter(|(area, at)| area.contains(*at))
                    .map_or(egui::Vec2::ZERO, |(area, at)| {
                        (at - area.center()) * ctx.pixels_per_point()
                    });
                let before = self.zoom.zoomed;
                self.zoom_to(step, about);
                if self.zoom.zoomed != before {
                    self.say_zoom(ctx);
                }
            }
            Intent::Pan { direction, page } => {
                if let Some(room) = self.zoom.room {
                    let fraction = if page { 1.0 } else { zoom::PAN_STEP };
                    self.zoom.zoomed = self.zoom.zoomed.stepped(direction, fraction, &room);
                }
            }
        }
        ctx.request_repaint();
    }

    /// Moves the focus as this frame's Tab or Shift+Tab asked ([`actions::tab`]): through
    /// `regions`, the frame's, as F6 goes through them ([`actions::next_widget`]).
    pub(crate) fn tab(&mut self, ctx: &egui::Context, regions: &[egui::Rect], forward: bool) {
        let focused = ctx.memory(|m| m.focused());
        if let Some(id) = actions::next_widget(regions, &focusable(ctx), focused, forward) {
            self.give_focus(ctx, id);
        }
    }

    /// Gives `id` the focus for F6 or Tab, the focus a move asked for earlier in the frame
    /// giving way to it.
    fn give_focus(&mut self, ctx: &egui::Context, id: egui::Id) {
        ctx.memory_mut(|m| m.request_focus(id));
        self.workspace.focus_section = None;
        self.workspace.reveal_header = None;
        self.workspace.focus_tab = None;
    }
}
