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
//! the room and scrolling past it, each with its Add button right after its visible end.
//!
//! - **The left column** chooses the workspace to arrange, with a ⋯ beside it for New,
//!   Duplicate, Rename, Delete, Import and Export (the name asked for in the choice's place,
//!   Return accepting and Escape cancelling; Delete asks in an alert; Import and Export ask
//!   the app for the system's file dialogs), and, after an import that left tools out, a
//!   warning button naming them, then the Main controls first row (decision 152: a label and a
//!   switch, disabled for a built-in workspace, saying why), lists its tabs, each with its
//!   icon and the number of its tools, and the Hidden tab after them with the tools in no
//!   tab, then Add Tab right under that last row, drawn disabled at the most tabs a
//!   workspace shows, and, at the column's foot, the Tools panel's and the Browser's rows: a
//!   label at the start and a switch of icons at the end, each item [`SWITCH_ITEM`] big.
//! - **The right column** is the tab chosen: its name and, at the row's end, its icon, a picker of the 40 of
//!   [`TAB_ICONS`] opening a grid under it, and its tools, a row each with a pin
//!   and a remove button, then, right under the last of them, Add Tool's choice and button. A tool in another tab too says
//!   where. Hidden shows the tools in no tab, their names alone: a hidden tool is shown
//!   again by adding it to a tab with Add Tool.
//! - A tab or a tool is moved by its grip, dragged up or down inside its list, or Alt+↑ and
//!   Alt+↓ on its row.
//! - **The footer** has Restore Defaults at its start and Cancel and Done at its end.
//!
//! Every edit changes a [`Draft`] and nothing else: Done sends it as [`Output::Workspace`],
//! and Cancel, Escape and closing the window drop it. The ⋯'s items are the one exception:
//! they act on the workspaces' files at once, sent as [`Output::WorkspaceOp`] and
//! [`Output::DeleteWorkspace`], apart from the draft, which changes only once the app hands
//! back that the file is done ([`Handed::Workspace`]): where it could not be, the name field
//! stays open and says why under the name, a deletion's reason beside the Workspace choice
//! ([`Handed::WorkspaceNotDone`]). Import and Export are sent as
//! [`Output::ImportWorkspace`] and [`Output::ExportWorkspace`], the workspace imported coming
//! back as [`Handed::WorkspaceImported`].
//!
//! While a name asked is awaiting its file the window takes no other input but Cancel: its
//! columns and Restore Defaults and Done are drawn disabled, so Done never writes under an id
//! the file has left and the draft is never replaced under an edit. An answer is taken in
//! only by the window that asked, by the [`Ticket`] it asked with, so one that reaches a window
//! opened since is left to the app, even where it equals a request that window made.

use apertrust_ui::components::settings::Segmented;
use apertrust_ui::components::settings::{Combo, IconChoice, Switch, Text};
use apertrust_ui::components::{
    BrowserPosition, Button, IconButton, Problem, ToolsPanelPosition, WarningButton, reorder,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::popup::{self, Answer, Entry, Item};
use apertrust_ui::{Icon, Theme, Tip, Translator, theme, tr, translator};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{self, Ui, vec2};

use crate::customise_workspace::{Chosen, Draft, Naming};
use crate::dialog_host::{Asks, Dialog, Form, Handed, Keys, Look, Output};
use crate::presets::refusal;
use crate::settings_dialog::{group_title, hairline, height};
use crate::shell::tab_name;
use crate::tool_panel::tool_title;
use crate::tree_row::{TreeRow, count};
use crate::workspaces::share::{file_name, tool_name};
use crate::workspaces::{
    EXPORT, Listed, Move, Op, TAB_ICONS, Tab, Ticket, Title, free_name, tab_icon_message,
    tab_message,
};

/// The window's width, in points, fixed.
const WIDTH: f32 = 700.0;
/// How wide the left column is, the right one taking the rest of the window's width.
const LEFT: f32 = 240.0;

/// The size of each item of the position switches, in points, its icon centred.
const SWITCH_ITEM: egui::Vec2 = vec2(32.0, 26.0);

/// How many icons the tab icon picker lays out to a row.
const ICON_COLUMNS: usize = 8;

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
    /// The name being asked for in the Workspace choice's place, after one of the ⋯'s items.
    naming: Option<Active>,
    /// What the ⋯'s items asked of the app, handed over as the frame ends.
    asked: Vec<Output>,
    /// The workspace the last Import Workspace… added and the ids of the tools its file
    /// names that this build lacks, which the warning button beside the Workspace choice
    /// names until the window closes; none where the file had none.
    left_out: Option<(String, Vec<String>)>,
    /// Why the last deletion asked could not be done, which the warning button beside the
    /// Workspace choice says until another item of the ⋯ is chosen.
    not_deleted: Option<String>,
    /// The tickets of the imports this window asked and has no answer to yet: an imported
    /// workspace is taken in only by the window whose ticket it carries. An import whose
    /// pick was cancelled, or whose file was refused, never answers, so its ticket stays
    /// until the window closes, matching nothing.
    importing: Vec<Ticket>,
}

/// A name being typed for a workspace to make, copy or rename.
#[derive(Debug)]
struct Active {
    naming: Naming,
    text: String,
    /// Whether the field has been given the focus.
    focused: bool,
    /// The ticket of the operation asked of the app for this name, whose file the app has not
    /// yet said is done: while it is, the window takes no other input, and only the answer
    /// carrying it is taken in.
    pending: Option<Ticket>,
    /// Why the file could not be made or moved, until the name is typed again.
    failed: Option<String>,
}

/// The ids of the ⋯'s items, which its popup answers with.
mod item {
    pub const NEW: &str = "new";
    pub const DUPLICATE: &str = "duplicate";
    pub const RENAME: &str = "rename";
    pub const DELETE: &str = "delete";
    pub const IMPORT: &str = "import";
    pub const EXPORT: &str = "export";
}

/// The messages that say why a name cannot be taken: empty, and another workspace's.
const REFUSED: (&str, &str) = (
    "customise-workspace-name-empty",
    "customise-workspace-name-taken",
);

/// "The workspace's file could not be changed: …", `why` in the file system's words.
fn not_done_text(words: &Translator, why: &str) -> String {
    let mut args = Args::new();
    args.set("why", why);
    words.text_with("customise-workspace-not-done", Some(&args))
}

/// What a frame of the window asks, applied to the draft once it is drawn.
#[derive(Debug)]
enum Edit {
    Choose(Chosen),
    Workspace(usize),
    AddTab,
    Rename(String),
    /// The icon chosen for the tab, by its place in [`TAB_ICONS`].
    Icon(usize),
    MoveTab(usize, usize),
    Tool(Move),
    MoveTool(&'static str, usize),
    PickTool(&'static str),
    AddTool(&'static str),
    ToolsPanel(ToolsPanelPosition),
    Browser(BrowserPosition),
    /// The switch Main controls first, to the state given.
    MainControlsFirst(bool),
    Restore,
    /// The ⋯'s item, by its id ([`item`]).
    Menu(String),
    /// Return in the name field.
    Accept,
    /// Escape while a name is asked for.
    CancelName,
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
            naming: None,
            asked: Vec::new(),
            left_out: None,
            not_deleted: None,
            importing: Vec::new(),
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
        // A name awaiting its file holds every other edit, whatever drew it.
        if self.busy() && !matches!(edit, Edit::CancelName) {
            return;
        }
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
            Edit::Icon(place) => {
                if let (Chosen::Tab(at), Some(icon)) = (self.draft.chosen(), TAB_ICONS.get(place)) {
                    self.draft.set_tab_icon(at, *icon);
                }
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
            Edit::MainControlsFirst(on) => {
                self.draft.set_main_controls_first(on);
            }
            Edit::ToolsPanel(side) => {
                self.draft.set_tools_panel(side);
            }
            Edit::Browser(place) => {
                self.draft.set_browser(place);
            }
            Edit::Menu(id) => self.menu_chosen(&id, ctx),
            Edit::Accept => self.accept(ctx),
            // A name already asked for is answered by the app; Cancel waits for it.
            Edit::CancelName => {
                if !self.busy() {
                    self.naming = None;
                }
            }
            Edit::Restore => {
                self.draft.restore_defaults();
                // The tab chosen may be another, or named as it was: the Name field reads
                // it again.
                self.named = None;
            }
        }
    }

    /// Whether a name is awaiting its file, the app not yet having said it is done or not.
    fn busy(&self) -> bool {
        (self.naming.as_ref()).is_some_and(|active| active.pending.is_some())
    }

    /// The name of the workspace being arranged, as the Workspace choice shows it.
    fn current_name(&self, words: &Translator) -> String {
        let listed = self.draft.listed().iter();
        let found = listed.clone().find(|w| w.id == self.draft.workspace().id);
        found
            .map(|listed| workspace_name(words, listed))
            .unwrap_or_default()
    }

    /// The names a workspace cannot be given: every one's, but the workspace being renamed's
    /// own.
    fn taken(&self, words: &Translator, naming: Naming) -> Vec<String> {
        let id = self.draft.workspace().id.as_str();
        let listed = self.draft.listed().iter();
        let others = listed.filter(|w| naming != Naming::Rename || w.id != id);
        others.map(|listed| workspace_name(words, listed)).collect()
    }

    /// Takes in the ⋯'s item `id`: a name asked for, offered as free as it can be, or the
    /// deletion asked of the app, which asks first.
    fn menu_chosen(&mut self, id: &str, ctx: &egui::Context) {
        self.not_deleted = None;
        let words = translator(ctx);
        let current = self.current_name(&words);
        let (naming, taken) = match id {
            item::NEW => (Naming::New, self.taken(&words, Naming::New)),
            item::DUPLICATE => (Naming::Duplicate, self.taken(&words, Naming::Duplicate)),
            item::RENAME if self.draft.can_change() => {
                (Naming::Rename, self.taken(&words, Naming::Rename))
            }
            item::DELETE if self.draft.can_change() => {
                self.asked.push(Output::DeleteWorkspace {
                    id: self.draft.workspace().id.clone(),
                    name: current,
                });
                return;
            }
            item::IMPORT => {
                self.import();
                return;
            }
            item::EXPORT => {
                self.export(&words);
                return;
            }
            _ => return,
        };
        let mut args = Args::new();
        args.set("name", current.clone());
        let text = match naming {
            Naming::New => free_name(&words.text("customise-workspace-name-new"), &taken),
            Naming::Duplicate => {
                let copy = words.text_with("customise-workspace-name-copy", Some(&args));
                free_name(&copy, &taken)
            }
            Naming::Rename => current,
        };
        self.naming = Some(Active {
            naming,
            text,
            focused: false,
            pending: None,
            failed: None,
        });
    }

    /// Return in the name field: the workspace made, copied or renamed asked of the app at
    /// once, the field staying open until the app says the file is done; where the name is
    /// refused the field stays too, and where a rename keeps the name, nothing is done.
    fn accept(&mut self, ctx: &egui::Context) {
        let words = translator(ctx);
        let Some(naming) = self.naming.as_ref().map(|active| active.naming) else {
            return;
        };
        let taken = self.taken(&words, naming);
        let current = self.current_name(&words);
        let new_tab = tr(ctx, "customise-workspace-new-tab");
        let Some(active) = (self.naming.as_mut()).filter(|active| active.pending.is_none()) else {
            return;
        };
        let name = active.text.trim().to_owned();
        if refusal(&name, &taken, REFUSED, &Args::new(), &words).is_some() {
            active.focused = false;
            return;
        }
        if naming == Naming::Rename && name == current {
            self.naming = None;
            return;
        }
        active.failed = None;
        let op = self.draft.op(naming, &name, &new_tab);
        let ticket = Ticket::next();
        active.pending = Some(ticket);
        self.asked.push(Output::WorkspaceOp { ticket, op });
    }

    /// Whether the answer to `op`, asked with `ticket`, is for this window: the name it is
    /// awaiting asked it with that ticket, or it is a deletion, which changes the list
    /// whichever window asked, and which a window opened since lists as it was before. A
    /// window opened since never takes in an addition or a rename another window asked, nor
    /// the failure of one, even one equal to its own.
    fn asked_by_it(&self, ticket: Ticket, op: &Op) -> bool {
        match op {
            Op::Delete { .. } => true,
            Op::Add { .. } | Op::Rename { .. } => self
                .naming
                .as_ref()
                .is_some_and(|active| active.pending == Some(ticket)),
        }
    }

    /// Takes in what the app did, as the person asked it: a workspace made, copied,
    /// renamed or, confirmed, deleted, its file done. A name asked for closes, but for one
    /// awaiting another operation's file.
    fn done(&mut self, ticket: Ticket, op: &Op) {
        self.draft.operate(op);
        let waiting = (self.naming.as_ref()).and_then(|active| active.pending);
        if waiting.is_none_or(|pending| pending == ticket) {
            self.naming = None;
        }
        self.not_deleted = None;
    }

    /// Takes in a workspace operation whose file could not be done, for `why`, the app
    /// having changed nothing: the name field says it where one was asked for, and a
    /// deletion's is said beside the Workspace choice.
    fn not_done(&mut self, op: &Op, why: String) {
        match op {
            Op::Add { .. } | Op::Rename { .. } => {
                if let Some(active) = self.naming.as_mut() {
                    active.pending = None;
                    active.focused = false;
                    active.failed = Some(why);
                }
            }
            Op::Delete { .. } => self.not_deleted = Some(why),
        }
    }

    /// Takes in a workspace file the app imported: the workspace added, shown, and the tools
    /// it left out named by the warning button.
    fn imported(&mut self, ticket: Ticket, op: &Op, left_out: Vec<String>) {
        self.done(ticket, op);
        let named = match op {
            Op::Add { layout, .. } => layout.name.clone(),
            Op::Rename { .. } | Op::Delete { .. } => None,
        };
        self.left_out = named
            .filter(|_| !left_out.is_empty())
            .map(|n| (n, left_out));
    }

    /// The words of the warning button beside the Workspace choice: the workspace imported
    /// and the tools of its file this version lacks, by name.
    fn left_out_text(&self, words: &Translator) -> Option<String> {
        let (workspace, ids) = self.left_out.as_ref()?;
        let mut names: Vec<String> = ids.iter().map(|id| tool_name(id)).collect();
        let tools = match names.pop() {
            Some(last) if !names.is_empty() => {
                let mut args = Args::new();
                args.set("others", names.join(", "));
                args.set("last", last);
                words.text_with("customise-workspace-tools-and", Some(&args))
            }
            Some(last) => last,
            None => return None,
        };
        let mut args = Args::new();
        args.set("workspace", workspace.as_str());
        args.set("count", ids.len() as f64);
        args.set("tools", tools);
        Some(words.text_with("customise-workspace-left-out", Some(&args)))
    }

    /// Import Workspace…: the system's open dialog asked of the app.
    fn import(&mut self) {
        let ticket = Ticket::next();
        self.importing.push(ticket);
        self.asked.push(Output::ImportWorkspace { ticket });
    }

    /// Export Workspace…: the workspace as it is arranged now, edits not yet done included,
    /// handed to the app for the system's save dialog to put in a file, offered as
    /// `<name>.toml`.
    fn export(&mut self, words: &Translator) {
        let name = self.current_name(words);
        let text = self.draft.workspace().exported(&name);
        self.asked.push(Output::ExportWorkspace {
            file: file_name(&name),
            text,
        });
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

    fn hand(&mut self, handed: Handed) -> bool {
        match handed {
            Handed::Workspace { ticket, op } => {
                if self.asked_by_it(ticket, &op) {
                    self.done(ticket, &op);
                    true
                } else if matches!(op, Op::Rename { .. }) {
                    // Another window's rename still moves this draft with its workspace,
                    // so Done never writes under the id the rename left.
                    self.draft.operate(&op);
                    true
                } else {
                    false
                }
            }
            Handed::WorkspaceNotDone { ticket, op, why } => {
                let took = self.asked_by_it(ticket, &op);
                if took {
                    self.not_done(&op, why);
                }
                took
            }
            Handed::WorkspaceImported {
                ticket,
                op,
                left_out,
            } => {
                let asked = self.importing.iter().position(|t| *t == ticket);
                if let Some(at) = asked {
                    self.importing.remove(at);
                    self.imported(ticket, &op, left_out);
                }
                asked.is_some()
            }
            Handed::Library(_)
            | Handed::Folder(_)
            | Handed::Storage(_)
            | Handed::Hardware { .. }
            | Handed::Unsaved(_)
            | Handed::Settings(_)
            | Handed::PresetNotSaved(_) => false,
        }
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
        let enabled = !self.busy();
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
                        ui.add_enabled_ui(enabled, |ui| self.left(ui, &t, &mut edits));
                    });
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(vec2(right, body), top_down, |ui| {
                        ui.spacing_mut().item_spacing = rows;
                        ui.set_width(right);
                        ui.set_min_height(body);
                        ui.add_enabled_ui(enabled, |ui| self.right(ui, &t, &mut edits));
                    });
                });
            });
        ended = self.footer(ui, &t, &mut edits).or(ended);
        let ctx = ui.ctx().clone();
        for edit in edits {
            self.take(edit, &ctx);
        }
        let done = (ended == Some(Ended::Done))
            .then(|| self.press_default(&ctx))
            .flatten();
        // What the ⋯ asked first, so a rename reaches the app before the arrangement of the
        // workspace under its new id.
        let mut outputs = std::mem::take(&mut self.asked);
        outputs.extend(done.into_iter().flat_map(|done| done.outputs));
        Asks {
            outputs,
            close: ended.is_some(),
            ..Asks::default()
        }
    }

    /// Done, as its button's: the draft written, the window closed, unless a name is asked
    /// of the app still, which disables it.
    fn press_default(&mut self, _ctx: &egui::Context) -> Option<Asks> {
        (!self.busy()).then(|| Asks {
            outputs: self
                .draft
                .written()
                .map(Output::Workspace)
                .into_iter()
                .collect(),
            close: true,
            ..Asks::default()
        })
    }
}

impl CustomiseWorkspace {
    /// The left column: the workspace, its tabs, Hidden and Add Tab.
    fn left(&mut self, ui: &mut Ui, t: &Theme, edits: &mut Vec<Edit>) {
        let ctx = ui.ctx().clone();
        let words = translator(&ctx);
        let width = ui.available_width();
        group_title(ui, t, &words.text("customise-workspace-workspace"), width);
        match self.naming.is_some() {
            true => self.naming_row(ui, t, &words, edits),
            false => self.workspace_row(ui, t, &words, edits),
        }
        self.main_controls_row(ui, t, &words, edits);
        group_title(ui, t, &words.text("customise-workspace-tabs"), width);
        // Add Tab follows the list's last row, the Hidden tab's, and the panels' rows stay at
        // the column's bottom: the list takes the room above them, and shrinks to its rows
        // where they are fewer.
        let add_row = t.spacing.s + t.sizes.setting_control;
        let panels = 2.0 * (t.spacing.s + panel_row_height(t));
        let list = ui.available_height() - add_row - panels;
        egui::ScrollArea::vertical()
            .id_salt("customise workspace tabs")
            .max_height(list)
            .auto_shrink([false, true])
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
        ui.add_space((ui.available_height() - panels).max(0.0));
        self.panel_rows(ui, t, edits);
    }

    /// The Workspace choice, listing every workspace, with the ⋯ after it.
    fn workspace_row(&self, ui: &mut Ui, t: &Theme, words: &Translator, edits: &mut Vec<Edit>) {
        let names: Vec<String> = (self.draft.listed().iter())
            .map(|listed| {
                let name = workspace_name(words, listed);
                match listed.builtin {
                    true => {
                        let mut args = Args::new();
                        args.set("name", name);
                        words.text_with("customise-workspace-built-in", Some(&args))
                    }
                    false => name,
                }
            })
            .collect();
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        let at =
            (self.draft.listed().iter()).position(|listed| listed.id == self.draft.workspace().id);
        let label = words.text("customise-workspace-workspace");
        let name = words.text("customise-workspace-options");
        let side = IconButton::new(Icon::Options, &name).side(ui);
        let left_out = self.left_out_text(words);
        let not_deleted = (self.not_deleted.as_deref()).map(|why| not_done_text(words, why));
        // The warning buttons, where there are any, take their own side and gap from the
        // choice.
        let warning = [&left_out, &not_deleted]
            .into_iter()
            .flatten()
            .map(|_| WarningButton::side(t) + t.spacing.s)
            .sum::<f32>();
        let room = ui.available_width() - side - t.spacing.s - warning;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.s;
            let size = vec2(room, t.sizes.setting_control);
            let chosen = ui
                .allocate_ui(size, |ui| Combo::new(&label, &options, at).show(ui))
                .inner;
            if let Some(chosen) = chosen {
                edits.push(Edit::Workspace(chosen));
            }
            if let Some(text) = &left_out {
                let id = ui.scope_id().with("left out");
                WarningButton::new(id, Problem::new(text)).show(ui);
            }
            if let Some(text) = &not_deleted {
                let id = ui.scope_id().with("not deleted");
                WarningButton::new(id, Problem::new(text)).show(ui);
            }
            if let Some(item) = self.options(ui, words) {
                edits.push(Edit::Menu(item));
            }
        });
    }

    /// The Main controls first row under the Workspace choice (decision 152): its label, its
    /// tooltip the sentence saying what it does, and a switch at the end. A built-in
    /// workspace's is fixed: the row is drawn disabled, its tooltip saying why too.
    fn main_controls_row(&self, ui: &mut Ui, t: &Theme, words: &Translator, edits: &mut Vec<Edit>) {
        let label = words.text("customise-workspace-main-controls-first");
        let tip = words.text("customise-workspace-main-controls-first-tip");
        let fixed = self.draft.workspace().builtin;
        let tip = match fixed {
            true => format!(
                "{tip}\n{}",
                words.text("customise-workspace-main-controls-first-built-in")
            ),
            false => tip,
        };
        let mut on = self.draft.workspace().main_controls_first();
        let was = on;
        ui.add_space(t.spacing.s);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.m;
            let reach = t.sizes.target_of(t.sizes.setting_switch_width);
            let room = ui.available_width() - reach - t.spacing.m;
            ui.allocate_ui_with_layout(
                vec2(room, t.sizes.setting_control),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(room);
                    let colour = if fixed {
                        t.colors.text_disabled
                    } else {
                        t.colors.text
                    };
                    let words = egui::RichText::new(&label).size(t.text.body).color(colour);
                    let shown = ui.add(egui::Label::new(words).truncate());
                    shown.tip(&tip).disabled_tip(&tip);
                },
            );
            let response = ui
                .add_enabled_ui(!fixed, |ui| Switch::new(&mut on, &label).show(ui))
                .inner;
            response.tip(&tip).disabled_tip(&tip);
        });
        if on != was {
            edits.push(Edit::MainControlsFirst(on));
        }
    }

    /// The ⋯, no plate at rest, and its menu: New, Duplicate, Rename and Delete, a line,
    /// then Import and Export (decision 96), Export's tooltip saying that a built-in
    /// workspace's is a copy. Rename and Delete are disabled for a built-in workspace,
    /// saying why. Returns the item chosen, by its id.
    fn options(&self, ui: &mut Ui, words: &Translator) -> Option<String> {
        let name = words.text("customise-workspace-options");
        let tip = words.text("customise-workspace-options-tip");
        let response = IconButton::new(Icon::Options, &name).tip(&tip).show(ui);
        let menu = popup::button_menu(response.id);
        let ctx = ui.ctx().clone();
        if response.clicked() {
            if popup::is_open(&ctx, menu) {
                popup::close(&ctx, menu);
            } else {
                let why = self.why_unchanged(words);
                let entry = |id: &str, message: &str, enabled: bool, tip: Option<&String>| {
                    let item = Item::new(id, words.text(message)).enabled(enabled);
                    Entry::Item(match tip {
                        Some(tip) if !enabled => item.tip(tip.as_str()),
                        _ => item,
                    })
                };
                let can = self.draft.can_change();
                let (rename, delete) = (why.as_ref().map(|w| &w.0), why.as_ref().map(|w| &w.1));
                let entries = vec![
                    entry(item::NEW, "customise-workspace-new", true, None),
                    entry(item::DUPLICATE, "customise-workspace-duplicate", true, None),
                    entry(item::RENAME, "customise-workspace-rename", can, rename),
                    entry(item::DELETE, "customise-workspace-delete", can, delete),
                    Entry::Separator,
                    Entry::Item(
                        Item::new(item::IMPORT, words.text("customise-workspace-import"))
                            .tip(words.text("customise-workspace-import-tip")),
                    ),
                    Entry::Item(
                        Item::new(item::EXPORT, words.text("customise-workspace-export")).tip(
                            words.text(match self.draft.workspace().builtin {
                                true => "customise-workspace-export-built-in-tip",
                                false => "customise-workspace-export-tip",
                            }),
                        ),
                    ),
                ];
                let request = popup::Request::pull_down(response.rect, name, entries);
                popup::open(&ctx, menu, request.opened_by(response.id));
            }
        }
        if popup::is_open(&ctx, menu) {
            popup::show(&ctx);
        }
        match popup::answer(&ctx, menu) {
            Some(Answer::Chosen(item)) => Some(item),
            _ => None,
        }
    }

    /// Why Rename and Delete cannot run on the workspace being arranged, in that order,
    /// where they cannot: a built-in one keeps its name and stays, a newer build's file is
    /// left as it is.
    fn why_unchanged(&self, words: &Translator) -> Option<(String, String)> {
        if self.draft.can_change() {
            return None;
        }
        let newer = self.draft.workspace().newer && !self.draft.workspace().builtin;
        Some(match newer {
            true => {
                let why = words.text("customise-workspace-newer");
                (why.clone(), why)
            }
            false => (
                words.text("customise-workspace-rename-built-in"),
                words.text("customise-workspace-delete-built-in"),
            ),
        })
    }

    /// The name asked for, in the Workspace choice's place: its field, given the focus,
    /// and why a name typed is refused. Return accepts it and Escape cancels, which
    /// the window's own Escape never sees.
    fn naming_row(&mut self, ui: &mut Ui, t: &Theme, words: &Translator, edits: &mut Vec<Edit>) {
        let Some(naming) = self.naming.as_ref().map(|active| active.naming) else {
            return;
        };
        let taken = self.taken(words, naming);
        let Some(active) = self.naming.as_mut() else {
            return;
        };
        let refused = refusal(&active.text, &taken, REFUSED, &Args::new(), words);
        let label = words.text("customise-workspace-name");
        // As the tab's Name row: its label at the start and Settings' field across the
        // rest, in the error colour while the name is refused.
        let (field, typed) = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.spacing.m;
                ui.spacing_mut().interact_size.y = t.sizes.setting_row;
                ui.label(
                    egui::RichText::new(&label)
                        .size(t.text.body)
                        .color(t.colors.text),
                );
                Text::new("customise workspace naming", &label, &active.text)
                    .problem(
                        (refused.is_some() && !active.text.is_empty()) || active.failed.is_some(),
                    )
                    .show_with_response(ui)
            })
            .inner;
        if !active.focused {
            field.request_focus();
            active.focused = true;
        }
        if let Some(typed) = typed {
            active.text = typed;
            active.failed = None;
        }
        let failed = active
            .failed
            .as_deref()
            .map(|why| not_done_text(words, why));
        if let Some(why) = refused.or(failed) {
            let why = egui::RichText::new(why)
                .size(t.text.small)
                .color(t.colors.error);
            ui.add(egui::Label::new(why).selectable(false));
        }
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            edits.push(Edit::Accept);
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            edits.push(Edit::CancelName);
        }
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
        let chosen = Segmented::new(
            &tools_panel,
            &side_names,
            sides.iter().position(|s| *s == side),
        )
        .icons(&side_icons)
        .item_size(SWITCH_ITEM)
        .why_disabled(&why);
        if let Some(chosen) = self.panel_row(
            ui,
            t,
            &tools_panel,
            (chosen, sides.len()),
            self.given.0.is_some(),
        ) {
            edits.push(Edit::ToolsPanel(sides[chosen]));
        }
        let chosen = Segmented::new(
            &browser,
            &place_names,
            places.iter().position(|p| *p == place),
        )
        .icons(&place_icons)
        .item_size(SWITCH_ITEM)
        .why_disabled(&why);
        if let Some(chosen) = self.panel_row(
            ui,
            t,
            &browser,
            (chosen, places.len()),
            self.given.1.is_some(),
        ) {
            edits.push(Edit::Browser(places[chosen]));
        }
    }

    /// One of the panels' rows: its `label` at the start, in the room the choice leaves, and
    /// the `choice` of `count` options at the end, each [`SWITCH_ITEM`] big, disabled where
    /// `--conf` `given` the position.
    fn panel_row(
        &self,
        ui: &mut Ui,
        t: &Theme,
        label: &str,
        (choice, count): (Segmented<'_>, usize),
        given: bool,
    ) -> Option<usize> {
        ui.add_space(t.spacing.s);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.spacing.m;
            let switch = Segmented::width_of(t, SWITCH_ITEM, count);
            let room = ui.available_width() - switch - t.spacing.m;
            row_label_high(ui, t, (label, room), panel_row_height(t));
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
                self.name_and_icon(ui, t, tab, edits);
                group_title(ui, t, &words.text("customise-workspace-tools"), width);
                // Add Tool follows the last tool's row: the list takes the room above it,
                // and shrinks to its rows where they are fewer.
                let list = ui.available_height() - t.sizes.setting_control - t.spacing.s;
                egui::ScrollArea::vertical()
                    .id_salt("customise workspace tools")
                    .max_height(list)
                    .auto_shrink([false, true])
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
                    .show(ui, |ui| self.hidden_rows(ui));
            }
        }
    }

    /// The tab's Name and Icon in one row: the Name label at the start, its field across the
    /// room the rest leaves, which Settings' rows, whose control column is a fixed width, have
    /// no room for here, then the Icon label and its picker, a box as wide as its icon and
    /// chevron, at the row's end.
    fn name_and_icon(&self, ui: &mut Ui, t: &Theme, tab: &Tab, edits: &mut Vec<Edit>) {
        let words = translator(ui.ctx());
        let name = words.text("customise-workspace-name");
        let icon = words.text("customise-workspace-icon");
        let names: Vec<String> = TAB_ICONS
            .iter()
            .map(|icon| words.text_plain(&tab_icon_message(*icon)))
            .collect();
        let cells: Vec<(Icon, &str)> = TAB_ICONS
            .iter()
            .copied()
            .zip(names.iter().map(String::as_str))
            .collect();
        let at = TAB_ICONS.iter().position(|icon| *icon == tab.icon);
        let label = |label: &str| label_size(ui, t, label).ceil() + 1.0;
        let (name_room, icon_room) = (label(&name), label(&icon));
        let gaps = 3.0 * t.spacing.m;
        let field = ui.available_width() - name_room - icon_room - IconChoice::width(t) - gaps;
        let (typed, chosen) = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.spacing.m;
                ui.spacing_mut().interact_size.y = t.sizes.setting_row;
                row_label(ui, t, (&name, name_room));
                let size = vec2(field.max(0.0), t.sizes.setting_control);
                let layout = egui::Layout::top_down(egui::Align::Min);
                let typed = ui
                    .allocate_ui_with_layout(size, layout, |ui| {
                        Text::new("customise workspace name", &name, &self.name).show(ui)
                    })
                    .inner;
                row_label(ui, t, (&icon, icon_room));
                let chosen = IconChoice::new(&icon, &cells, ICON_COLUMNS, tab.icon, at).show(ui);
                (typed, chosen)
            })
            .inner;
        if let Some(typed) = typed {
            edits.push(Edit::Rename(typed));
        }
        if let Some(chosen) = chosen {
            edits.push(Edit::Icon(chosen));
        }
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
    /// A row each hidden tool: its name alone, in the order [`Draft::hidden`] has them.
    fn hidden_rows(&self, ui: &mut Ui) {
        let words = translator(ui.ctx());
        for tool in self.draft.hidden().iter().copied() {
            let name = tool_title(&words, tool);
            let row = TreeRow {
                id: Some(egui::Id::unique(("customise workspace hidden tool", tool))),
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
                        .enabled(self.draft.can_restore() && !self.busy());
                    if button.show(ui).clicked() {
                        edits.push(Edit::Restore);
                    }
                    let buttons = [(&*done, !self.busy()), (&*cancel, true)];
                    match crate::presets::buttons(ui, &buttons) {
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

/// How tall a row of the panels' positions is: the taller of its label and its switch.
fn panel_row_height(t: &Theme) -> f32 {
    t.sizes
        .setting_control
        .max(SWITCH_ITEM.y + 2.0 * t.spacing.xxs)
}

/// How tall the footer is, its hairline and its margins and buttons.
fn footer_height(t: &Theme) -> f32 {
    t.shape.hairline + 2.0 * t.spacing.l + t.sizes.target_of(t.sizes.control)
}

/// A row's label in a column `room` points wide, cut with its full text as its tooltip
/// where it does not fit.
fn row_label(ui: &mut Ui, t: &Theme, (label, room): (&str, f32)) {
    row_label_high(ui, t, (label, room), t.sizes.setting_control);
}

/// [`row_label`] in a row `high` points tall, the label centred in it.
fn row_label_high(ui: &mut Ui, t: &Theme, (label, room): (&str, f32), high: f32) {
    let start = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(vec2(room, high), start, |ui| {
        // The column keeps its width whatever the label's, so what follows lines up.
        ui.set_min_width(room);
        let words = egui::RichText::new(label)
            .size(t.text.body)
            .color(t.colors.text);
        let shown = ui.add(egui::Label::new(words).truncate());
        if label_size(ui, t, label) > room {
            shown.tip(label);
        }
    });
}

/// The width `label` takes in a row's label column, uncut.
fn label_size(ui: &Ui, t: &Theme, label: &str) -> f32 {
    let font = egui::FontId::proportional(t.text.body);
    let color = egui::Color32::PLACEHOLDER;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    galley.size().x
}

/// The name of `listed`, as the Workspace choice shows it, a built-in one's message in the
/// interface's language, taken as a message does as a variable, which the pseudo-locale
/// lengthens.
pub(crate) fn workspace_name(words: &Translator, listed: &Listed) -> String {
    match listed.name() {
        Title::Message(id) => words.text_plain(&id),
        Title::Own(name) => name,
    }
}

#[cfg(test)]
mod tests;
