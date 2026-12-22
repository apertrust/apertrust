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

//! The Tools panel as the app draws it (`docs/gui.md`, The Tools panel): the tab bar and
//! the tab shown's sections, Scopes and History drawn with the app's own state, the other
//! utilities each through its `UtilityTool` (decision 93), the processing tools from their
//! definitions, then what they asked for carried out. The utilities the app holds from frame
//! to frame, the Metadata tool and Export, are found here by their id.

use apertrust_engine::session::Command;
use apertrust_ui::components::PanelBody;
use apertrust_ui::{components, theme, tr, translator};
use eframe::egui;

use crate::actions::{ActionId, State};
use crate::mirror::{Mirror, PhotoState};
use crate::settings::Settings;
use crate::tool_panel::utility::UtilityTool;
use crate::tool_panel::{Change, Panels};
use crate::{
    App, Shell, alerts, collections, controls_opening, crop, dialog_host, export, find, history,
    info, metadata, scopes, selection, styles, tool_panel, view_only_words, workspaces,
};

impl App {
    /// Has screen readers hear each warning line on (decision 27), once a photo, as its
    /// live values arrive: White balance's doubled state, which has no dismiss button.
    pub(crate) fn say_warnings(&mut self, ctx: &egui::Context) {
        let PhotoState::Open(photo) = &self.mirror.photo else {
            return;
        };
        if !self.mirror.live() || !self.panels.warn_once(photo.open) {
            return;
        }
        let words = translator(ctx);
        let tools = self.mirror.tools();
        for said in tool_panel::line_rows::warnings_said(tools, &self.mirror.values.tools, &words) {
            self.shell.say(said);
        }
    }

    /// The utility `id` among those the app holds from frame to frame, the Metadata tool
    /// and Export, whose presets are of their settings and outlive a frame (decision 93);
    /// none for the others, built each frame from the shell's state ([`App::tools_panel`]).
    pub(crate) fn held_utility(
        &mut self,
        id: &str,
    ) -> Option<&mut dyn tool_panel::utility::PanelTool> {
        let held: [&mut dyn tool_panel::utility::PanelTool; 2] =
            [&mut self.metadata, &mut self.export.tool];
        held.into_iter().find(|tool| tool.declared().id == id)
    }

    /// The settings of the utilities the app holds, as they stand, kept by the shell, which
    /// the store keeps: Export's here, after a preset; the Metadata tool's view each frame
    /// the Tools panel is drawn ([`App::tools_panel`]), which carries out its presets first.
    pub(crate) fn keep_utilities(&mut self) {
        self.shell.kept_export = self.export.tool.values().clone();
    }

    /// The tab bar and, where `page` holds, the tab's sections, as the mirror's photo has
    /// them, which peek while `peek` holds ([`edit_tab`]); a bottom sheet collapsed to its
    /// tab bar draws no page, so none of its controls takes the focus or has a node for
    /// screen readers, its scroll kept for when it is drawn again
    /// ([`PanelPlace::show_inside`](crate::PanelPlace::show_inside)). What the
    /// sections ask for is sent or applied once they are drawn. Returns the action of the
    /// tab clicked.
    #[expect(
        clippy::too_many_lines,
        reason = "the tab bar and its sections, drawn then applied in egui's order"
    )]
    pub(crate) fn tools_panel(
        &mut self,
        ui: &mut egui::Ui,
        peek: bool,
        page: bool,
    ) -> Option<ActionId> {
        // The tab shown changed since the panel was last drawn, or its page is not drawn: a
        // Metadata field still being edited there is drawn no more to see its focus leave,
        // so its draft goes to its photos now, before the tab shown is drawn and a reveal
        // there handled, as a closed section sends it (decision 110).
        if self.shell.take_tab_left() || !page {
            self.send_tab_drafts(ui.ctx());
        }
        let state = self.state_in_window(ui.ctx());
        self.shell.find_escape(ui.ctx(), &state);
        let changing = self.shell.hidden_changing(self.mirror.edited());
        let tab_clicked = self.shell.tab_bar(ui, &state, &changing);
        ui.spacing_mut().item_spacing.y = 0.0;
        self.shell.announce(ui);
        let holds = |tool: &str| self.shell.shown_tab().is_some_and(|tab| tab.holds(tool));
        let (collections, exporting) = (holds(collections::ID), holds(export::ID));
        let styling = holds(styles::tool::ID);
        // The styles are read as the tool first shows, and again after one is created,
        // copied, renamed or deleted, or the language changes: the built-ins whatever the
        // user data folder, the person's only with one.
        if styling && self.shell.styles.listed.is_none() {
            let folder = self.shell.presets.styles();
            let (tools, words) = (self.mirror.tools(), translator(ui.ctx()));
            let read = styles::tool::read(folder.as_deref(), tools, &words);
            self.shell.styles.listed = Some(read);
        }
        if collections && !self.shell.collections.shown {
            self.shell.recents.check();
        }
        self.shell.collections.shown = collections;
        if exporting {
            // A photo opened since the last frame has no answer of the earlier one's to draw.
            let photo = match &self.mirror.photo {
                PhotoState::Open(photo) => Some(photo.path.as_path()),
                _ => None,
            };
            self.export.tool.retire(&self.export.previews, photo);
            let shown = self.export_shown();
            self.export.tool.set_shown(&shown);
        }
        // A tool's section a History line asked for, or the Export tool a menu or Ctrl+E
        // asked for, is scrolled to once its tab shows.
        let revealed = self.shell.revealing();
        let (state, settings) = (
            self.state_in_window(ui.ctx()),
            self.shell.drawn_settings(ui.ctx()),
        );
        let recent = if collections {
            self.shell.recent_folders()
        } else {
            Vec::new()
        };
        let keys = self.shell.open_keys(ui.ctx());
        let card = (self.shell.import.card.as_ref()).map(|card| card.words(&translator(ui.ctx())));
        let mut library = collections::Collections {
            folder: &self.mirror.folder.folder,
            root: self.mirror.folder.root(),
            counts: self.mirror.folder.counts(),
            recent: &recent,
            open: self.shell.collections_open(),
            tree: &self.shell.collections.tree,
            inside: self.mirror.folder.inside(),
            keys: &keys,
            home: self.places.home.as_deref(),
            import: (self.shell.registry.action(ActionId::IMPORT))
                .is_some_and(|a| a.enabled(&state)),
            card: card.as_deref(),
        };
        let words = translator(ui.ctx());
        let titles = |id: &str| tool_panel::tool_title(&words, id);
        let ((photo_open, view_only), takes) = styles::drawn_for(&self.mirror);
        // With several selected, a style is applied to all of them, the active photo open
        // for viewing only among them skipped and named (decision 109).
        let styled = selection::batched(&self.mirror).len();
        let mut styles_tool = styles::tool::StylesTool {
            listed: self.shell.styles.listed.as_deref().unwrap_or_default(),
            applied: styles::applied(&self.mirror),
            kept: &self.shell.styles,
            unavailable: styles::tool::unavailable_on(
                (photo_open, view_only),
                takes,
                styled,
                &words,
            ),
            titles: &titles,
            alerts: dialog_host::platform::shows_alerts(ui.ctx().os()),
            photos: styled.max(1),
            clearable: styles::tool::unavailable(photo_open, view_only, takes.0, &words).is_none(),
            custom: self.shell.presets.styles().is_some(),
            mode: self.shell.style_mode,
            mode_given: self.shell.style_mode_given,
        };
        // The utilities the tab shown may hold beside Scopes and History, each drawn where
        // it holds it through its `UtilityTool`, in the tab's order (decision 93).
        let mut info = info::Info;
        let mut utilities: [&mut dyn tool_panel::utility::PanelTool; 5] = [
            &mut library,
            &mut styles_tool,
            &mut self.metadata,
            &mut info,
            &mut self.export.tool,
        ];
        let mut asked = tool_panel::utility::Asked::default();
        let shell = &self.shell;
        let mut others =
            |ui: &mut egui::Ui, id: &'static str, cx: &mut tool_panel::utility::Context<'_>| {
                utility_section(ui, id, cx, &mut utilities, shell, &state, &mut asked);
            };
        // A row's refusal of typed text ends as the focus leaves the row.
        (self.panels).forget_unfocused_refusal(ui.ctx().memory(|memory| memory.focused()));
        let (mirror, panels) = (&self.mirror, &self.panels);
        let tab = if page {
            edit_tab(
                ui,
                &self.shell,
                mirror,
                &settings,
                &state,
                panels,
                peek,
                &mut others,
            )
        } else {
            EditTab::default()
        };
        // A reveal waits for the page to be drawn, which scrolls to it.
        if revealed && page {
            self.shell.workspace.reveal = None;
        }
        for change in tab.scopes {
            self.shell.scopes_change(change);
        }
        // The tools', then the utilities' page's: the tools' settings and the groups opened
        // or closed; a utility's settings were routed to it as it was drawn.
        for change in tab.changes.into_iter().chain(asked.changes) {
            self.change(change, ui.ctx());
        }
        // The commands the utilities send: History's and the Metadata tool's, none of
        // Collections' and Export's yet.
        for command in tab.commands {
            let sent = command.clone();
            let number = self.send_edit(command, ui.ctx());
            self.metadata.command_sent(&sent, number);
        }
        // An item of a utility's presets (decision 106).
        for (tool, item) in asked.presets {
            self.preset(tool, item, ui.ctx());
        }
        for tool in asked.toggled {
            self.shell.toggle_section(tool, false);
        }
        for (tool, group, open) in asked.groups {
            self.shell.set_group_open(tool, group, open);
        }
        for request in asked.requests {
            self.utility_asked(request, ui.ctx());
        }
        if let Some(text) = asked.copied {
            ui.ctx().copy_text(text);
        }
        // Show in Metadata: the Metadata tool opened in its tab, as Add Tool ▸ shows a tool.
        if let Some(tool) = asked.reveal {
            self.shell.reveal(tool, ui.ctx());
            ui.ctx().request_repaint();
        }
        // ＋, a group opened or closed, or a preset applied, as the settings keep them.
        self.shell.kept_metadata = self.metadata.view().clone();
        // Several photos' summary, asked as the selection changes while the tool is shown
        // and open, its rows showing "…" if it has not come in 150 ms.
        let open = self.shell.section_open(&metadata::definition().tool);
        let drawn = self.metadata.take_drawn();
        if let Some(command) = self.metadata.ask(drawn && open, &self.mirror) {
            let number = self.session.send(command);
            self.metadata.sent(number);
        }
        if let Some(wait) = self.metadata.until_dotted() {
            ui.ctx().request_repaint_after(wait);
        }
        self.run_actions(asked.run, ui.ctx(), &[]);
        // The preview is the tool's feedback: asked while it is open and shown.
        let open = self.shell.section_open(&export::definition().tool);
        let drawn = self.export.tool.take_drawn();
        self.preview_export(drawn && open);
        let asked = self
            .shell
            .history_asked(tab.pressed, &tab.history, ui.ctx());
        let menu_state = self.state(ui.ctx());
        let history = self.mirror.history.as_ref();
        let photo = self.mirror.photo.asked();
        let step = (self.shell).step_menu(ui.ctx(), &tab.history, history, &menu_state, photo);
        match step {
            // Asks first where steps follow the step, as Compress History does.
            Some(Command::Compress { up_to: Some(step) }) => self.compress_up_to(step, ui.ctx()),
            Some(command) => {
                self.send_edit(command, ui.ctx());
            }
            None => {}
        }
        self.shell.layout_asked(&state, ui.ctx());
        asked.or(tab_clicked)
    }

    /// Carries out what a utility of the Tools panel asked that only the app can, `request`
    /// (decision 93): Collections' actions and the Metadata tool's Show in Folder, the
    /// Styles tool's, Clear Metadata Fields…' alert, and Export's.
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each utility's request carried out here by name (decision 119)"
    )]
    fn utility_asked(&mut self, request: tool_panel::utility::Request, ctx: &egui::Context) {
        match request {
            tool_panel::utility::Request::Collections(action) => self.carry_out(vec![action], ctx),
            tool_panel::utility::Request::Styles(action) => self.styles_asked(action, ctx),
            tool_panel::utility::Request::ClearMetadata => self.ask_clear_metadata(ctx),
            tool_panel::utility::Request::Export(asked) => self.export(asked, ctx),
        }
    }

    /// Clear Metadata Fields…: its alert first, with the count (decision 110), where it
    /// clears something.
    fn ask_clear_metadata(&mut self, ctx: &egui::Context) {
        if let Some(count) = self.metadata.ask_clear(&self.mirror) {
            let request = alerts::clear_metadata_request(ctx, count);
            let purpose = alerts::Purpose::ClearMetadata;
            self.alerts.ask(&mut self.dialogs, purpose, &request, ctx);
        }
    }
}

/// What the tab shown's sections asked for this frame ([`edit_tab`]).
#[derive(Debug, Default)]
pub(crate) struct EditTab {
    /// Scopes', its header's toggle among them.
    scopes: Vec<scopes::Change>,
    /// The processing tools', their headers' among them, and the page drawer's rows of the
    /// utilities' pages.
    pub(crate) changes: Vec<Change>,
    /// History's list's: a tool opened, a step's menu and the rocker's toggle, which is in
    /// `changes` too.
    pub(crate) history: Vec<history::Pressed>,
    /// What the utilities' headers asked for beyond their own: History's toggle, and the
    /// registry actions ↺ and ⋯ run.
    pressed: Vec<tool_panel::header::Pressed>,
    /// The commands the utilities sent, History's `GoTo`.
    pub(crate) commands: Vec<Command>,
}

/// Draws the utilities of the tab shown but Scopes and History, which need the app's own
/// state, in their place among the tab's tools, each through its `UtilityTool`
/// ([`App::tools_panel`], [`utility_section`]); the tests that draw no such tool pass one
/// that draws nothing.
type Others<'o> =
    dyn FnMut(&mut egui::Ui, &'static str, &mut tool_panel::utility::Context<'_>) + 'o;

/// The tab shown's sections as the mirror's photo has them (`docs/gui.md`, The Tools
/// panel), the workspace's layout giving the tools and their order (decision 96): the open
/// photo's values and Scopes; from the moment another is asked for until its values
/// arrive, the photo left's values and Scopes with no graph; within `mirror::HELD_PLAIN`
/// of a switch, the values shown, the photo left's or the next photo's before it is live,
/// drawn as a live photo's, each processing tool's section taking no input, then
/// disabled; with no photo, every tool at its defaults and Scopes with no graph, all drawn
/// disabled and each open or closed as it was, never a blank panel. Only the open photo's
/// sections send the session anything ([`Mirror::takes_edits`], which [`App::change`]
/// asks); every section opens, closes and changes tab whatever it shows, but a processing
/// tool's within `mirror::HELD_PLAIN` of a switch. History alone in
/// its tab keeps its header at the tab's top, drawn from the mirror's history, Original
/// alone and disabled while it has none. The utilities are drawn through their
/// `UtilityTool`s with `settings`, every header from its declaration, its buttons and ⋯'s
/// items enabled as `state` says (decision 93); all but Scopes and History by `others`.
#[expect(
    clippy::too_many_arguments,
    reason = "the app's own state for the Tools panel, each part apart"
)]
pub(crate) fn edit_tab(
    ui: &mut egui::Ui,
    shell: &Shell,
    mirror: &Mirror,
    settings: &Settings,
    state: &State,
    panels: &Panels,
    peek: bool,
    others: &mut Others<'_>,
) -> EditTab {
    let shown = mirror.shown();
    // Every control of a photo opening says why it is disabled.
    let words = translator(ui.ctx());
    let mut tab = EditTab::default();
    let mut cx = tool_panel::utility::Context {
        mirror: Some(mirror),
        registry: Some(&shell.registry),
        settings,
        words: &words,
        commands: &mut tab.commands,
    };
    // History alone in its tab, its header staying at the tab's top; found alone by Find
    // Tool…, it is listed as any tool found is.
    if shell.workspace.find.is_none() && shell.shown_tab().is_some_and(history_alone) {
        let mut history = history::HistoryTool { alone: true };
        let definition = &history::declared().tool;
        let head = shell.head(ui.ctx(), definition, state, peek);
        let head = tool_panel::header::Head {
            // ⋯ opens while there is a history, or the layout's items are in it.
            enabled: mirror.history.is_some() || head.layout.is_some(),
            photo: mirror.photo.open(),
            ..head
        };
        let resettable = tool_panel::utility::resettable(&shell.registry, definition, state);
        let rows = |ui: &mut egui::Ui| tool_panel::utility::rows(ui, &mut history, &mut cx);
        let below = |ui: &mut egui::Ui| space_menu(ui, shell, state);
        let registry = &shell.registry;
        let (pressed, (changes, actions)) =
            history::tab(ui, registry, head, resettable, rows, below);
        tab.pressed = pressed;
        tab.changes = changes;
        tab.history = actions;
        tab.changes.extend(rocker_toggles(&tab.history));
        return tab;
    }
    // The values shown just after a switch: drawn as a live photo's, saying nothing new,
    // each processing tool taking no input ([`panel_body`]).
    let inert = mirror.inert();
    let shown = inert.unwrap_or(shown);
    let opening = controls_opening(mirror, &words).filter(|_| inert.is_none());
    // A tool's picker is pressed only on the open photo once live, and never on one
    // open for viewing only, whose notice says why.
    let view_only = view_only_words(mirror, &words);
    let gone = |path: &str| shell.references.gone(path);
    let pickers = tool_panel::picker_rows::Pickers {
        drawn: tool_panel::picker_rows::PICKING,
        on: mirror.photo_modes.active(),
        readouts: mirror.photo_modes.readouts(),
        reading: mirror.photo_modes.zone(),
        enabled: shown.editable(),
        why: opening.as_deref().or(view_only.as_deref()),
        settings: &shell.tool_settings,
        picked: &mirror.picked,
        photo: mirror.photo.asked(),
        gone: &gone,
    };
    let drawn = panel_body(
        ui,
        shell,
        &mut cx,
        state,
        panels,
        peek,
        shown.editable(),
        opening.as_deref(),
        &pickers,
        others,
    );
    (tab.scopes, tab.changes, tab.pressed, tab.history) = drawn;
    tab.changes.extend(rocker_toggles(&tab.history));
    tab
}

/// The History tab's rocker's toggles among `actions` (decision 115), each the change its
/// tool's rocker makes, `Enable`, so [`App::change`] sends it, shows it at once and says it
/// as it does the rocker's.
fn rocker_toggles(actions: &[history::Pressed]) -> impl Iterator<Item = Change> + '_ {
    actions.iter().filter_map(|action| match *action {
        history::Pressed::Enable { tool, on } => Some(Change::Enable { tool, on }),
        _ => None,
    })
}

/// Over a processing tool's `section`, drawn after it so it is on top: what takes
/// every press, drag and hover there, so no control shows it would act; and a control
/// in it with the keyboard's focus loses it, as a disabled one does, so no key reaches it
/// from the next frame on, and a drag begun in it before the switch ends, so it never goes
/// on into the next photo. It takes no focus, and screen readers have no node for it.
fn inert_over(ui: &mut egui::Ui, section: &egui::Response) {
    let area = section.rect;
    let_go_of_input(ui, area);
    let sense = egui::Sense::CLICK | egui::Sense::DRAG;
    ui.interact(
        area.intersect(ui.clip_rect()),
        section.id.with("inert"),
        sense,
    );
}

/// A control in `area` that has the keyboard's focus loses it, what a value field holds
/// typed dropped as Escape drops it, and one dragged stops.
fn let_go_of_input(ui: &egui::Ui, area: egui::Rect) {
    let ctx = ui.ctx();
    let inside = |id| {
        let inside = |response: egui::Response| {
            response.layer_id == ui.layer_id() && area.intersects(response.rect)
        };
        ctx.read_response(id).is_some_and(inside)
    };
    if let Some(focused) = ctx.memory(|memory| memory.focused())
        && inside(focused)
    {
        components::ValueField::forget(ctx, focused);
        ctx.memory_mut(|memory| memory.surrender_focus(focused));
    }
    if ctx.dragged_id().is_some_and(inside) {
        ctx.stop_dragging();
    }
}

/// Whether `tab` holds History alone, which draws its header at the tab's top
/// ([`history::tab`]), as the Complete workspace's History tab does.
pub(crate) fn history_alone(tab: &workspaces::Tab) -> bool {
    only_history(&tab.pinned, &tab.order)
}

/// Whether a tab's two lists hold History and nothing else, pinned or not.
pub(crate) fn only_history(pinned: &[&str], order: &[&str]) -> bool {
    let mut tools = pinned.iter().chain(order);
    tools.next().is_some_and(|id| *id == history::ID) && tools.next().is_none()
}

/// Draws `id`'s section where it is one of `utilities`, the utilities the tab shown may
/// hold beside Scopes and History, through its `UtilityTool` (decision 93): its header the
/// shell's for its declaration, with no peek, since it edits nothing of the photo's, ⋯ its
/// items then the layout's, scrolled to by [`panel_body`] and revealed first where a
/// menu, a key or a History line asked for it. What it asked for goes into `out`.
pub(crate) fn utility_section(
    ui: &mut egui::Ui,
    id: &str,
    cx: &mut tool_panel::utility::Context<'_>,
    utilities: &mut [&mut dyn tool_panel::utility::PanelTool],
    shell: &Shell,
    state: &State,
    out: &mut tool_panel::utility::Asked,
) {
    let Some(tool) = utilities.iter_mut().find(|tool| tool.declared().id == id) else {
        return;
    };
    let (ctx, definition) = (ui.ctx().clone(), tool.declared());
    let head = shell.declared_head(&ctx, definition, state, false);
    let layout = shell.layout_head(&ctx, definition.id, state);
    let reveal = shell.revealed(definition.id);
    tool.draw(ui, cx, head, layout, reveal, out);
}

/// What the tab shown's sections asked for, as [`panel_body`] returns it: Scopes', the
/// tools' and the page drawer's rows', the utilities' headers' beyond their own, and
/// History's list's.
type Body = (
    Vec<scopes::Change>,
    Vec<Change>,
    Vec<tool_panel::header::Pressed>,
    Vec<history::Pressed>,
);

/// Scrolls the section drawn last, from `top` to `ui`'s cursor, its header to the top of
/// its scroll area, as a reveal does.
fn scroll_to_section(ui: &egui::Ui, top: f32) {
    let x = ui.max_rect().x_range();
    let section = egui::Rect::from_x_y_ranges(x, top..=ui.cursor().top());
    ui.scroll_to_rect(section, Some(egui::Align::TOP));
}

/// The Tools panel's sections under its tab bar, the tab shown's tools as the workspace
/// lays them out (decision 96): its pinned tools over the band, then the rest, each drawn
/// by its id: Scopes through its `UtilityTool`, its graph from what `cx`'s mirror
/// measured, drawn disabled unless a photo is shown; History as a section; the other
/// utilities by `others`; and the processing tools among the mirror's, drawn from their
/// definitions with the mirror's values. Each section open as the shell keeps it, peeking
/// while `peek` holds, its header's buttons and ⋯ enabled as `state` says, its reset
/// disabled unless `editable`, and its colour pickers as `pickers` says; the section a
/// History line opened scrolled to, and the header a move handed the focus to.
#[expect(
    clippy::too_many_arguments,
    reason = "the app's own state for the Tools panel, each part apart"
)]
fn panel_body(
    ui: &mut egui::Ui,
    shell: &Shell,
    cx: &mut tool_panel::utility::Context<'_>,
    state: &State,
    panels: &Panels,
    peek: bool,
    editable: bool,
    opening: Option<&str>,
    pickers: &tool_panel::picker_rows::Pickers,
    others: &mut Others<'_>,
) -> Body {
    let Some(tab) = shell.shown_tab() else {
        return Body::default();
    };
    let mirror = cx.mirror();
    let (tools, values) = (mirror.tools(), &mirror.values);
    let ctx = ui.ctx().clone();
    // What each section asked for, in the order they are drawn, the pinned first.
    let drawn = std::cell::RefCell::new((cx, others, Body::default()));
    let draw = |ui: &mut egui::Ui, id: &'static str| {
        let mut drawn = drawn.borrow_mut();
        let (cx, others, (scopes_asked, changes, pressed, history_asked)) = &mut *drawn;
        let top = ui.cursor().top();
        match id {
            scopes::ID => {
                let mut scopes = scopes::ScopesTool;
                let definition = &scopes.definition().tool;
                let head = shell.head(&ctx, definition, state, peek);
                let drawn = tool_panel::utility::section(ui, &mut scopes, cx, head, false);
                scopes_asked.extend(drawn.actions);
                changes.extend(drawn.changes);
                for header in drawn.pressed {
                    match header {
                        tool_panel::header::Pressed::Toggle => {
                            scopes_asked.push(scopes::Change::Toggle)
                        }
                        other => pressed.push(other),
                    }
                }
            }
            history::ID => {
                // Sharing its tab, its end never scrolls the tab ([`history::HistoryTool`]).
                let mut history = history::HistoryTool { alone: false };
                let definition = &history::declared().tool;
                let head = shell.head(&ctx, definition, state, peek);
                let head = tool_panel::header::Head {
                    // ⋯ opens while there is a history, or the layout's items are in it.
                    enabled: mirror.history.is_some() || head.layout.is_some(),
                    photo: mirror.photo.open(),
                    ..head
                };
                let resettable =
                    tool_panel::utility::resettable(&shell.registry, definition, state);
                let drawn = tool_panel::utility::section(ui, &mut history, cx, head, resettable);
                pressed.extend(drawn.pressed);
                changes.extend(drawn.changes);
                history_asked.extend(drawn.actions);
            }
            // The other utilities, each through its `UtilityTool` ([`utility_section`]).
            _ if apertrust_tools::utility::utility(id).is_some() => others(ui, id, cx),
            _ => {
                let tool = tools.iter().find(|tool| tool.definition().tool.id == id);
                let state_of = values.tools.iter().find(|state| state.tool == id);
                if let (Some(tool), Some(tool_state)) = (tool, state_of) {
                    // A new crop at the last aspect chosen ([`crop::shown`]).
                    let image = mirror.tool_image(id);
                    let tool_state = &*crop::shown(tool_state, &shell.tool_settings, &image);
                    // Its wand's reason, for the values shown (decision 143).
                    let unready = (tool.definition().auto_adjust.is_some())
                        .then(|| {
                            let values = crate::mirror::pending::values(tool_state);
                            let settings = shell.tool_settings.of(id);
                            let readings = mirror.readouts.of(id);
                            crate::auto_adjust::unready(
                                *tool, &values, &image, &settings, &readings,
                            )
                        })
                        .flatten();
                    // What it shows first where the workspace shows main controls first
                    // (decision 152), and Show All Controls in ⋯, which works on a closed tool.
                    let more = shell.more(*tool, tool_state, &image);
                    let item = more.as_ref().map(|more| more.menu_item(&translator(&ctx)));
                    let head = tool_panel::header::Head {
                        enabled: true,
                        photo: mirror.photo.open(),
                        unready,
                        ..shell.head_with(&ctx, &tool.definition().tool, state, peek, item)
                    };
                    let groups = |group: &str| shell.group_open(id, group);
                    // Each section's widgets in an id of their own, the tool's: two tools'
                    // sliders of one name, as Vignetting's and Soften's Brightness, never
                    // share one.
                    let drawn = ui.push_id(id, |ui| {
                        tool_panel::processing::section(
                            ui,
                            &shell.registry,
                            *tool,
                            tool_state,
                            head,
                            panels,
                            &groups,
                            shell.shown_as(id),
                            editable,
                            opening,
                            pickers,
                            &mirror.readouts,
                            shell.scopes.scale,
                            &image,
                            more.as_ref(),
                        )
                    });
                    // Just after a switch, drawn as live but taking nothing ([`edit_tab`]),
                    // a header focused before it included.
                    if mirror.inert().is_some() {
                        inert_over(ui, &drawn.response);
                    } else {
                        changes.extend(drawn.inner);
                    }
                }
            }
        }
        // The section revealed, by a History line, View › Collections, Add Tool ▸ or
        // Export…, its header at the top.
        if shell.revealed(id) {
            scroll_to_section(ui, top);
        }
    };
    // The header a move handed the focus to, drawn in `list`, scrolled into view in its
    // list's scroll area, at once, as a screen reader's Scroll Into View is
    // ([`WorkspaceView::reveal_header`]).
    let reveal = |ui: &egui::Ui, list: &[&'static str]| {
        let Some((tool, header)) = shell.workspace.reveal_header else {
            return;
        };
        if list.contains(&tool)
            && let Some(response) = ui.ctx().read_response(header)
        {
            response.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
    };
    let mut body = PanelBody::new();
    // The tools found scroll apart, so the tab keeps its place for when the search closes.
    if shell.workspace.find.is_some() {
        body = body.scroll_id(find::FOUND);
    }
    if !tab.pinned.is_empty() {
        body = body.pinned(|ui| {
            for id in &tab.pinned {
                draw(ui, id);
            }
            reveal(ui, &tab.pinned);
        });
    }
    body.show(ui, |ui| {
        match &shell.workspace.find {
            // Nothing listed until something is typed, then what matched, or that nothing did.
            Some(search) if !search.typed() => {
                centred_note(ui, &tr(ui.ctx(), "find-tool-hint"), true);
            }
            Some(search) if tab.order.is_empty() => {
                let mut args = apertrust_ui::i18n::Args::new();
                args.set("text", search.text.trim());
                let says = translator(ui.ctx()).text_with("find-tool-none", Some(&args));
                centred_note(ui, &says, true);
            }
            Some(_) => {}
            None if tab.id == workspaces::HIDDEN && tab.order.is_empty() => {
                centred_note(ui, &tr(ui.ctx(), "tools-panel-no-hidden"), false);
            }
            None => {}
        }
        for id in &tab.order {
            draw(ui, id);
        }
        reveal(ui, &tab.order);
        space_menu(ui, shell, state);
    });
    drawn.into_inner().2
}

/// The empty space under the tab's last tool, the rest of `ui`, opening the tab bar's menu
/// for the tab shown on a right-click (decision 96); never Find Tool…'s list's.
fn space_menu(ui: &mut egui::Ui, shell: &Shell, state: &State) {
    let space = ui.scope_id().with("space below");
    if shell.workspace.find.is_none()
        && let Some(at) = components::space_below(ui, space)
    {
        shell.open_tab_menu(ui.ctx(), state, None, at, None);
    }
}

/// What a tab's body says in place of its tools, centred in `text_secondary` (decision 96):
/// the Hidden tab's where the workspace hides nothing, "No hidden tools in this
/// workspace.", near its top; and Find Tool…'s while nothing is typed or nothing matches,
/// in the `middle` of the body, as the wireframe draws them.
fn centred_note(ui: &mut egui::Ui, says: &str, middle: bool) {
    let t = theme(ui.ctx());
    let text = egui::RichText::new(says)
        .color(t.colors.text_secondary)
        .size(t.text.body);
    let above = if middle {
        // The body's scroll area clips at its viewport, which the note is centred in.
        let font = egui::FontId::proportional(t.text.body);
        let colour = t.colors.text_secondary;
        let width = ui.available_width();
        let height = ui
            .painter()
            .layout(says.to_owned(), font, colour, width)
            .size()
            .y;
        let room = ui.clip_rect().bottom() - ui.cursor().top();
        ((room - height) / 2.0).max(t.spacing.l)
    } else {
        t.spacing.l
    };
    ui.add_space(above);
    ui.vertical_centered(|ui| ui.label(text));
}
