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

//! The Customise Workspace window (decision 96; `docs/gui.md`, Customise Workspace): the
//! workspace's tabs and tools arranged in one place, from View › Workspace › Customise
//! Workspace… or the Tools panel's ⋮. A [`Dialog`] (decision 41), a modal window drawn from
//! the design system's own parts as the Settings dialog is: its group titles, combos, text
//! field, footer hairline, and the Button and IconButton; the tab and tool lists are the
//! app's tree rows. It is [`WIDTH`] wide and as tall as Settings' window, its lists taking
//! the room and scrolling past it.
//!
//! - **The left column** chooses the workspace to arrange, lists its tabs, each with its
//!   icon and the number of its tools, and the Hidden tab after them with the tools in no
//!   tab, and ends in Add Tab, drawn disabled at the most tabs a workspace shows.
//! - **The right column** is the tab chosen: its name, and its tools, a row each with a pin
//!   and a remove button, then Add Tool's choice and button. A tool in another tab too says
//!   where. Hidden shows the tools in no tab, each with a button that shows it in the tab
//!   it would go to.
//! - A tab or a tool is moved by its grip, dragged up or down inside its list, or Alt+↑ and
//!   Alt+↓ on its row.
//! - **The footer** has Restore Defaults at its start and Cancel and Done at its end.
//!
//! Every edit changes a [`Draft`] and nothing else: Done sends it as [`Output::Workspace`],
//! and Cancel, Escape and closing the window drop it.

use apertrust_ui::components::settings::Segmented;
use apertrust_ui::components::settings::{Combo, Text};
use apertrust_ui::components::{BrowserPosition, Button, IconButton, ToolsPanelPosition, reorder};
use apertrust_ui::{Icon, Theme, Tip, theme, tr, translator};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{self, Ui, vec2};

use crate::customise_workspace::{Chosen, Draft};
use crate::dialog_host::{Asks, Dialog, Form, Keys, Look, Output};
use crate::settings_dialog::{group_title, hairline, height};
use crate::shell::tab_name;
use crate::tool_panel::tool_title;
use crate::tree_row::{TreeRow, count};
use crate::workspaces::{EXPORT, Move, Tab, Title, tab_message};

/// The window's width, in points, fixed.
const WIDTH: f32 = 700.0;
/// How wide the left column is, the right one taking the rest of the window's width.
const LEFT: f32 = 240.0;

/// The window.
#[derive(Debug)]
pub struct CustomiseWorkspace {
    draft: Draft,
    /// The name the Name field shows, which follows each edit as it is typed, and the
    /// workspace and tab it was last made for.
    name: String,
    named: Option<(String, String)>,
    /// The tool Add Tool's choice has chosen.
    adding: Option<&'static str>,
    /// The Tools panel's position, and the Browser's, where `--conf` sets it for this run:
    /// their rows show it, drawn disabled, saying why.
    given: (Option<ToolsPanelPosition>, Option<BrowserPosition>),
}

/// What a frame of the window asks, applied to the draft once it is drawn.
#[derive(Debug)]
enum Edit {
    Choose(Chosen),
    Workspace(usize),
    AddTab,
    Rename(String),
    MoveTab(usize, usize),
    Tool(Move),
    MoveTool(&'static str, usize),
    PickTool(&'static str),
    AddTool(&'static str),
    ToolsPanel(ToolsPanelPosition),
    Browser(BrowserPosition),
    Restore,
}

/// How the person ended the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ended {
    Done,
    Cancel,
}

impl CustomiseWorkspace {
    /// The window over `draft`.
    pub fn new(draft: Draft) -> CustomiseWorkspace {
        CustomiseWorkspace {
            draft,
            name: String::new(),
            named: None,
            adding: None,
            given: (None, None),
        }
    }

    /// The window with the Tools panel's position, and the Browser's, set by `--conf` for
    /// this run to the positions given, their rows showing those, disabled.
    pub fn given(
        mut self,
        tools_panel: Option<ToolsPanelPosition>,
        browser: Option<BrowserPosition>,
    ) -> CustomiseWorkspace {
        self.given = (tools_panel, browser);
        self
    }

    /// The draft, as the edits left it.
    #[cfg(test)]
    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// Takes in what a frame asked.
    fn take(&mut self, edit: Edit, ctx: &egui::Context) {
        match edit {
            Edit::Choose(chosen) => self.draft.choose(chosen),
            Edit::Workspace(at) => {
                let id = self.draft.listed().get(at).map(|listed| listed.id.clone());
                if let Some(id) = id {
                    self.draft.open(&id);
                }
            }
            Edit::AddTab => {
                self.draft.add_tab(&tr(ctx, "customise-workspace-new-tab"));
            }
            Edit::Rename(title) => {
                if let Chosen::Tab(at) = self.draft.chosen() {
                    let built_in = self
                        .draft
                        .tabs()
                        .get(at)
                        .and_then(|tab| tab_message(&tab.id));
                    let built_in = built_in.map(|message| tr(ctx, &message));
                    self.draft.rename_tab(at, &title, built_in.as_deref());
                }
                self.name = title;
            }
            Edit::MoveTab(from, to) => {
                self.draft.move_tab(from, to);
            }
            Edit::Tool(change) => {
                self.draft.apply(&change);
            }
            Edit::MoveTool(tool, to) => {
                if let Chosen::Tab(at) = self.draft.chosen() {
                    self.draft.move_tool(at, tool, to);
                }
            }
            Edit::PickTool(tool) => self.adding = Some(tool),
            Edit::AddTool(tool) => {
                if let Some(tab) = self.draft.tab().map(|tab| tab.id.clone()) {
                    self.draft.apply(&Move::Add { tool, tab });
                }
                self.adding = None;
            }
            Edit::ToolsPanel(side) => {
                self.draft.set_tools_panel(side);
            }
            Edit::Browser(place) => {
                self.draft.set_browser(place);
            }
            Edit::Restore => {
                self.draft.restore_defaults();
                // The tab chosen may be another, or named as it was: the Name field reads
                // it again.
                self.named = None;
            }
        }
    }

    /// Makes the Name field show the tab chosen, as it stands, where another is chosen.
    fn sync_name(&mut self, ctx: &egui::Context) {
        let now = self
            .draft
            .tab()
            .map(|tab| (self.draft.workspace().id.clone(), tab.id.clone()));
        if self.named != now {
            self.name = self
                .draft
                .tab()
                .map(|tab| tab_name(ctx, tab))
                .unwrap_or_default();
            self.named = now;
        }
    }
}

impl Dialog for CustomiseWorkspace {
    fn id(&self) -> &'static str {
        "customise-workspace"
    }

    fn title(&self, ctx: &egui::Context) -> String {
        tr(ctx, "customise-workspace-title")
    }

    /// A modal window of its own everywhere, on the Mac with its title bar as Settings'
    /// has rather than a sheet (decision 41).
    fn form(&self, _os: OperatingSystem) -> Form {
        Form::Modal
    }

    /// The panel's colour to its edges: the content draws its own margin.
    fn look(&self, t: &Theme) -> Look {
        Look {
            background: t.colors.panel,
            margin: 0.0,
        }
    }

    /// The header's, as Settings': the frame strip a shade darker than the page.
    fn title_bar(&self, t: &Theme) -> Option<egui::Color32> {
        Some(t.colors.dialog_header)
    }

    fn keys(&self, _os: OperatingSystem) -> Keys {
        Keys::ALL
    }

    fn show(&mut self, ui: &mut Ui) -> Asks {
        let t = theme(ui.ctx());
        self.sync_name(ui.ctx());
        let mut edits = Vec::new();
        let mut ended = None;
        ui.set_width(WIDTH);
        // The columns take the height Settings' window has, less the footer, so the window
        // is as tall as Settings' and never resizes as a tab is chosen; the lists take the
        // room and scroll past it.
        let rows = ui.spacing().item_spacing;
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let body = height(ui.ctx()) - footer_height(&t) - 2.0 * t.spacing.l;
        egui::Frame::NONE
            .inner_margin(egui::Margin::same(t.spacing.l as i8))
            .show(ui, |ui| {
                let inner = WIDTH - 2.0 * t.spacing.l;
                ui.set_width(inner);
                let gap = 2.0 * t.spacing.l;
                let right = inner - LEFT - gap;
                ui.horizontal_top(|ui| {
                    let top_down = egui::Layout::top_down(egui::Align::Min);
                    ui.allocate_ui_with_layout(vec2(LEFT, body), top_down, |ui| {
                        ui.spacing_mut().item_spacing = rows;
                        ui.set_width(LEFT);
                        ui.set_min_height(body);
                        self.left(ui, &t, &mut edits);
                    });
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(vec2(right, body), top_down, |ui| {
                        ui.spacing_mut().item_spacing = rows;
                        ui.set_width(right);
                        ui.set_min_height(body);
                        self.right(ui, &t, &mut edits);
                    });
                });
            });
        ended = self.footer(ui, &t, &mut edits).or(ended);
        let ctx = ui.ctx().clone();
        for edit in edits {
            self.take(edit, &ctx);
        }
        let output = (ended == Some(Ended::Done))
            .then(|| self.draft.written())
            .flatten()
            .map(Output::Workspace);
        Asks {
            outputs: output.into_iter().collect(),
            close: ended.is_some(),
            ..Asks::default()
        }
    }
}

impl CustomiseWorkspace {
    /// The left column: the workspace, its tabs, Hidden and Add Tab.
    fn left(&self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let width = ui.available_width();
        group_title(ui, t, &words.text("customise-workspace-workspace"), width);
        let names: Vec<String> = self
            .draft
            .listed()
            .iter()
            .map(|listed| {
                // As the message takes it as a variable, which the pseudo-locale lengthens.
                let name = match listed.name() {
                    Title::Message(id) => words.text_plain(&id),
                    Title::Own(name) => name,
                };
                match listed.builtin {
                    true => {
                        let mut args = apertrust_ui::i18n::Args::new();
                        args.set("name", name);
                        words.text_with("customise-workspace-built-in", Some(&args))
                    }
                    false => name,
                }
            })
            .collect();
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        let at = self
            .draft
            .listed()
            .iter()
            .position(|listed| listed.id == self.draft.workspace().id);
        let label = words.text("customise-workspace-workspace");
        if let Some(chosen) = Combo::new(&label, &options, at).show(ui) {
            edits.push(Edit::Workspace(chosen));
        }
        group_title(ui, t, &words.text("customise-workspace-tabs"), width);
        // Add Tab and the panels' rows stay at the bottom: the list takes the room above
        // them.
        let rows = 3.0 * t.sizes.setting_control + 3.0 * t.spacing.s;
        let list = ui.available_height() - rows;
        egui::ScrollArea::vertical()
            .id_salt("customise workspace tabs")
            .max_height(list)
            .auto_shrink([false, false])
            .show(ui, |ui| self.tab_rows(ui, t, edits));
        ui.add_space(t.spacing.s);
        let tip = words.text("customise-workspace-most-tabs");
        let add_tab = words.text("customise-workspace-add-tab");
        let add = Button::new(&add_tab)
            .width(width)
            .height(t.sizes.setting_control)
            .enabled(self.draft.can_add_tab());
        let add = if self.draft.can_add_tab() {
            add
        } else {
            add.tip(&tip)
        };
        if add.show(ui).clicked() {
            edits.push(Edit::AddTab);
        }
        self.panel_rows(ui, t, edits);
    }

    /// The two rows at the foot of the left column, where the workspace puts the Tools
    /// panel and the Browser (decision 96, The panels' positions): each a label and a
    /// choice of icons, whose words are the tooltip and the accessible name. A row `--conf`
    /// sets for this run shows that and is disabled, saying why.
    fn panel_rows(&self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) {
        let words = translator(ui.ctx());
        let at = self.draft.positions();
        let why = crate::tool_panel::utility::overridden(&words);
        let sides = ToolsPanelPosition::ALL;
        let places = BrowserPosition::ALL;
        let side_icons = sides.map(crate::actions::tools_panel_icon);
        let place_icons = places.map(crate::actions::browser_icon);
        let side_names = sides.map(|side| match side {
            ToolsPanelPosition::Left => words.text_plain("action-tools-panel-position-left"),
            ToolsPanelPosition::Right => words.text_plain("action-tools-panel-position-right"),
        });
        let place_names = places.map(|place| match place {
            BrowserPosition::Left => words.text_plain("action-browser-position-left"),
            BrowserPosition::Right => words.text_plain("action-browser-position-right"),
            BrowserPosition::Bottom => words.text_plain("action-browser-position-bottom"),
        });
        let side_names: Vec<&str> = side_names.iter().map(String::as_str).collect();
        let place_names: Vec<&str> = place_names.iter().map(String::as_str).collect();
        let tools_panel = words.text("customise-workspace-tools-panel");
        let browser = words.text("customise-workspace-browser");
        let side = self.given.0.unwrap_or(at.tools_panel);
        let place = self.given.1.unwrap_or(at.browser);
        let label = self.label_width(ui, t, [&tools_panel, &browser]);
        let chosen = Segmented::new(
            &tools_panel,
            &side_names,
            sides.iter().position(|s| *s == side),
        )
        .icons(&side_icons)
        .why_disabled(&why);
        if let Some(chosen) =
            self.panel_row(ui, t, (&tools_panel, label), chosen, self.given.0.is_some())
        {
            edits.push(Edit::ToolsPanel(sides[chosen]));
        }
        let chosen = Segmented::new(
            &browser,
            &place_names,
            places.iter().position(|p| *p == place),
        )
        .icons(&place_icons)
        .why_disabled(&why);
        if let Some(chosen) =
            self.panel_row(ui, t, (&browser, label), chosen, self.given.1.is_some())
        {
            edits.push(Edit::Browser(places[chosen]));
        }
    }

    /// The width of the rows' labels: the widest of `labels`, so none is cut in any
    /// language, as far as the choice beside it keeps room for its icons, where the rest is
    /// cut and its full text is the tooltip.
    fn label_width(&self, ui: &Ui, t: &Theme, labels: [&str; 2]) -> f32 {
        let widest = labels.iter().map(|label| label_size(ui, t, label));
        let widest = widest.fold(0.0, f32::max).ceil() + 1.0;
        // The choice keeps room for its widest set of icons.
        let choice = 3.0 * t.sizes.setting_control + t.spacing.m;
        widest.min((ui.available_width() - choice).floor())
    }

    /// One of the panels' rows: its label, in a column `label` points wide, at the start and
    /// the choice across the rest of the column, disabled where `--conf` `given` the
    /// position.
    fn panel_row(
        &self,
        ui: &mut Ui,
        t: &Theme,
        (label, room): (&str, f32),
        choice: Segmented<'_>,
        given: bool,
    ) -> Option<usize> {
        ui.add_space(t.spacing.s);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.m;
            let start = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(room, t.sizes.setting_control), start, |ui| {
                let words = egui::RichText::new(label)
                    .size(t.text.body)
                    .color(t.colors.text);
                let shown = ui.add(egui::Label::new(words).truncate());
                if label_size(ui, t, label) > room {
                    shown.tip(label);
                }
            });
            ui.add_enabled_ui(!given, |ui| choice.show(ui)).inner
        })
        .inner
    }

    /// One row a tab, then Hidden's.
    fn tab_rows(&self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) {
        let ctx = ui.ctx().clone();
        let tabs = self.draft.tabs();
        let chosen = self.draft.chosen();
        for (i, tab) in tabs.iter().enumerate() {
            let name = tab_name(&ctx, tab);
            let id = egui::Id::unique(("customise workspace tab", &tab.id));
            let row = TreeRow {
                id: Some(id),
                level: 1,
                name: &name,
                expanded: None,
                mark: Some((Icon::GripVertical, t.colors.text_secondary)),
                icon: Some(tab.icon),
                count: Some(count(&ctx, tab.tools().count())),
                chosen: chosen == Chosen::Tab(i),
                enabled: true,
                role: egui::Role::ListItem,
                label: None,
            };
            let (response, grip) = row.show(ui);
            if response.clicked() {
                edits.push(Edit::Choose(Chosen::Tab(i)));
            }
            let pitch = response.rect.height() + ui.spacing().item_spacing.y;
            let moved = reorder(ui, &response, grip, (i, tabs.len()), pitch);
            if let Some(to) = moved {
                edits.push(Edit::MoveTab(i, to));
            }
        }
        let name = tr(&ctx, "tab-hidden");
        let row = TreeRow {
            id: Some(egui::Id::unique("customise workspace hidden")),
            level: 1,
            name: &name,
            expanded: None,
            mark: None,
            icon: Some(Icon::EyeOff),
            count: Some(count(&ctx, self.draft.hidden().len())),
            chosen: chosen == Chosen::Hidden,
            enabled: true,
            role: egui::Role::ListItem,
            label: None,
        };
        if row.show(ui).0.clicked() {
            edits.push(Edit::Choose(Chosen::Hidden));
        }
    }

    /// The right column: the tab chosen, or Hidden.
    fn right(&self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let width = ui.available_width();
        match self.draft.tab() {
            Some(tab) => {
                if let Some(typed) = self.name_row(ui, t) {
                    edits.push(Edit::Rename(typed));
                }
                group_title(ui, t, &words.text("customise-workspace-tools"), width);
                // Add Tool stays at the bottom: the list takes the room above it.
                let list = ui.available_height() - t.sizes.setting_control - t.spacing.s;
                egui::ScrollArea::vertical()
                    .id_salt("customise workspace tools")
                    .max_height(list)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.tool_rows(ui, t, tab, edits));
                ui.add_space(t.spacing.s);
                self.add_tool(ui, t, edits);
            }
            None => {
                group_title(
                    ui,
                    t,
                    &words.text("customise-workspace-hidden-tools"),
                    width,
                );
                egui::ScrollArea::vertical()
                    .id_salt("customise workspace hidden")
                    .max_height(ui.available_height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.hidden_rows(ui, t, edits));
            }
        }
    }

    /// The tab's Name: its label at the start and the field across the rest of the column,
    /// which Settings' rows, whose control column is a fixed width, have no room for here.
    /// Returns the name as typed.
    fn name_row(&self, ui: &mut Ui, t: &Theme) -> Option<String> {
        let label = translator(ui.ctx()).text("customise-workspace-name");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.m;
            ui.spacing_mut().interact_size.y = t.sizes.setting_row;
            ui.label(
                egui::RichText::new(&label)
                    .size(t.text.body)
                    .color(t.colors.text),
            );
            Text::new("customise workspace name", &label, &self.name).show(ui)
        })
        .inner
    }

    /// A row a tool of `tab`, pinned first: its grip, name and where else it is, a pin and
    /// a remove button.
    fn tool_rows(&self, ui: &mut Ui, t: &Theme, tab: &Tab, edits: &mut Vec<Edit>) {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        if tab.tools().next().is_none() {
            let name = words.text("customise-workspace-no-tools");
            let row = TreeRow {
                id: None,
                level: 1,
                name: &name,
                expanded: None,
                mark: None,
                icon: None,
                count: None,
                chosen: false,
                enabled: false,
                role: egui::Role::ListItem,
                label: None,
            };
            row.show(ui);
            return;
        }
        for (list, pinned) in [(&tab.pinned, true), (&tab.order, false)] {
            for (i, tool) in list.iter().copied().enumerate() {
                self.tool_row(ui, t, (tab, tool), (i, list.len(), pinned), edits);
            }
        }
    }

    /// The row of `tool`, at `at` of `len` tools in its list, `pinned` or not.
    fn tool_row(
        &self,
        ui: &mut Ui,
        t: &Theme,
        (tab, tool): (&Tab, &'static str),
        (at, len, pinned): (usize, usize, bool),
        edits: &mut Vec<Edit>,
    ) {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let name = tool_title(&words, tool);
        let also: Vec<String> = self
            .draft
            .tabs()
            .iter()
            .filter(|other| other.id != tab.id && other.holds(tool))
            .map(|other| tab_name(&ctx, other))
            .collect();
        let also = (!also.is_empty()).then(|| {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("tabs", also.join(", "));
            words.text_with("customise-workspace-also-in", Some(&args))
        });
        let side = IconButton::new(Icon::Close, "").side(ui);
        let gap = t.spacing.xs;
        let row_width = ui.available_width();
        let line = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let id = egui::Id::unique(("customise workspace tool", &tab.id, tool));
            let (response, grip) = ui
                .allocate_ui_with_layout(
                    vec2(row_width - 2.0 * (side + gap), t.sizes.panel_line),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let row = TreeRow {
                            id: Some(id),
                            level: 1,
                            name: &name,
                            expanded: None,
                            mark: Some((Icon::GripVertical, t.colors.text_secondary)),
                            icon: None,
                            count: also,
                            chosen: false,
                            enabled: true,
                            role: egui::Role::ListItem,
                            label: Some(name.clone()),
                        };
                        row.show(ui)
                    },
                )
                .inner;
            let pin = words.text(if pinned {
                "action-section-unpin"
            } else {
                "action-section-pin"
            });
            if IconButton::new(Icon::Pin, &pin)
                .toggled(pinned)
                .tip(&pin)
                .show(ui)
                .clicked()
            {
                let tab = tab.id.clone();
                let change = if pinned {
                    Move::Unpin { tool, tab }
                } else {
                    Move::Pin { tool, tab }
                };
                edits.push(Edit::Tool(change));
            }
            let remove = words.text("customise-workspace-remove");
            let export = tool == EXPORT;
            let why = words.text("section-hide-export");
            let button = IconButton::new(Icon::Close, &remove)
                .enabled(!export)
                .tip(if export { &why } else { &remove });
            if button.show(ui).clicked() {
                let tab = tab.id.clone();
                edits.push(Edit::Tool(Move::Remove { tool, tab }));
            }
            (response, grip)
        });
        // The pitch is the line's, which holds the buttons: a row, and the gap to the next.
        let pitch = line.response.rect.height() + ui.spacing().item_spacing.y;
        let (response, grip) = line.inner;
        if let Some(to) = reorder(ui, &response, grip, (at, len), pitch) {
            edits.push(Edit::MoveTool(tool, to));
        }
    }

    /// Add Tool's choice, the tools the tab does not hold with the hidden ones marked, and
    /// its button.
    fn add_tool(&self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let at = self.draft.chosen();
        let Chosen::Tab(at) = at else {
            return;
        };
        let addable = self.draft.workspace().addable(at, None).unwrap_or_default();
        let names: Vec<String> = addable
            .iter()
            .map(|(tool, held)| {
                let name = tool_title(&words, tool);
                if held.is_some() {
                    return name;
                }
                let mut args = apertrust_ui::i18n::Args::new();
                args.set("tool", name);
                words.text_with("customise-workspace-hidden-suffix", Some(&args))
            })
            .collect();
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        // The first until another is chosen, as a choice always shows one.
        let chosen = self
            .adding
            .and_then(|chosen| addable.iter().position(|(tool, _)| *tool == chosen));
        let selected = chosen.or((!addable.is_empty()).then_some(0));
        let label = words.text("tab-add-tool");
        let button = words.text("tab-add-tool");
        let width = ui.available_width();
        let high = t.sizes.setting_control;
        let wide = Button::new(&button).height(high).natural_width(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.s;
            let choice = vec2(width - wide - t.spacing.s, high);
            let picked = ui
                .allocate_ui_with_layout(choice, egui::Layout::top_down(egui::Align::Min), |ui| {
                    Combo::new(&label, &options, selected)
                        .enabled(!options.is_empty())
                        .show(ui)
                })
                .inner;
            if let Some(picked) = picked {
                edits.push(Edit::PickTool(addable[picked].0));
            }
            let chosen = selected.map(|at| addable[at].0);
            let add = Button::new(&button)
                .height(high)
                .enabled(chosen.is_some())
                .show(ui);
            if let (true, Some(tool)) = (add.clicked(), chosen) {
                edits.push(Edit::AddTool(tool));
            }
        });
    }
}

impl CustomiseWorkspace {
    /// A row each hidden tool, with a button that shows it in the tab it would go to.
    fn hidden_rows(&self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let side = IconButton::new(Icon::Eye, "").side(ui);
        let gap = t.spacing.xs;
        let row_width = ui.available_width();
        let work = self.draft.workspace();
        for tool in self.draft.hidden().iter().copied() {
            let name = tool_title(&words, tool);
            let to = work.show_in(tool).and_then(|at| work.tab(at));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let id = egui::Id::unique(("customise workspace hidden tool", tool));
                ui.allocate_ui_with_layout(
                    vec2(row_width - side - gap, t.sizes.panel_line),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let row = TreeRow {
                            id: Some(id),
                            level: 1,
                            name: &name,
                            expanded: None,
                            mark: None,
                            icon: None,
                            count: None,
                            chosen: false,
                            enabled: true,
                            role: egui::Role::ListItem,
                            label: None,
                        };
                        row.show(ui);
                    },
                );
                let tab = to.map(|tab| tab_name(&ctx, tab));
                let show = match &tab {
                    Some(tab) => {
                        let mut args = apertrust_ui::i18n::Args::new();
                        args.set("tab", tab.as_str());
                        words.text_with("customise-workspace-show-in", Some(&args))
                    }
                    None => words.text("customise-workspace-show-nowhere"),
                };
                let button = IconButton::new(Icon::Eye, &show)
                    .enabled(to.is_some())
                    .tip(&show)
                    .show(ui);
                if let (true, Some(to)) = (button.clicked(), to) {
                    let to = to.id.clone();
                    edits.push(Edit::Tool(Move::ToTab {
                        tool,
                        from: None,
                        to,
                    }));
                }
            });
        }
    }

    /// The footer: Restore Defaults at the start, Cancel and Done at the end.
    fn footer(&self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) -> Option<Ended> {
        let words = translator(ui.ctx());
        hairline(ui, t, WIDTH);
        let restore = words.text("customise-workspace-restore");
        let (done, cancel) = (
            words.text("customise-workspace-done"),
            words.text("customise-workspace-cancel"),
        );
        egui::Frame::NONE
            .inner_margin(egui::Margin::same(t.spacing.l as i8))
            .show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * t.spacing.l);
                ui.horizontal(|ui| {
                    let high = t.sizes.target_of(t.sizes.control);
                    ui.spacing_mut().interact_size.y = high;
                    let button = Button::new(&restore)
                        .height(high)
                        .enabled(self.draft.can_restore());
                    if button.show(ui).clicked() {
                        edits.push(Edit::Restore);
                    }
                    match crate::presets::buttons(ui, &[(&done, true), (&cancel, true)]) {
                        Some(0) => Some(Ended::Done),
                        Some(_) => Some(Ended::Cancel),
                        None => None,
                    }
                })
                .inner
            })
            .inner
    }
}

/// How tall the footer is, its hairline and its margins and buttons.
fn footer_height(t: &Theme) -> f32 {
    t.shape.hairline + 2.0 * t.spacing.l + t.sizes.target_of(t.sizes.control)
}

/// The width `label` takes in a row's label column, uncut.
fn label_size(ui: &Ui, t: &Theme, label: &str) -> f32 {
    let font = egui::FontId::proportional(t.text.body);
    let color = egui::Color32::PLACEHOLDER;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    galley.size().x
}

#[cfg(test)]
mod tests;
