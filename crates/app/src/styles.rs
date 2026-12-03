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

//! Create a Style… (decision 106; `docs/gui.md`, Creating a style): the active photo's
//! edit, or chosen tools of it, saved as `<user data>/styles/<Name>.apstyle`.
//!
//! - **Two doors,** History › ⋯ › Create a Style… (`create-style`) and Edit › Save Edit as
//!   Style… (`save-style`), each enabled while the photo open takes edits and its edit
//!   touches a tool ([`can_create`]).
//! - **The dialog** ([`StyleDialog`]), the host's, a sheet on the Mac: Name and Description,
//!   as Save as Preset…'s (`presets::name_rows`), then a check box for each tool the edit
//!   touches, in pipeline order ([`lines`]), checked where the tool makes a look,
//!   `ProcessingDefinition::in_styles`, as darktable's create-style dialog checks the
//!   modules flagged `IOP_FLAGS_INCLUDE_IN_STYLES` (`src/gui/styles_dialog.c`, 810 to 820),
//!   each other one saying in its tooltip that it usually belongs to one photo.
//! - **Create** writes one entry per tool checked, its values now as a preset saves them
//!   ([`create`]), and the Viewer says "Style "…" created" ([`CREATED`]). No history step:
//!   no photo changes.
//!
//! - **Copy Edit and Apply Edit** (decisions 106 and 109; `docs/gui.md`, Selection and the
//!   active photo): the active photo's edit, its tools safe to copy, kept unnamed in the
//!   app's memory for the run ([`Copied`]), the Viewer saying "Edit copied: 5 tools"; then
//!   applied in Append mode to the active photo, or to every selected photo as one batch,
//!   `Command::ApplyEdit` ([`can_copy`], [`can_apply`]).
//!
//! The Styles tool, which lists, applies and clears styles, is [`tool`]; its Rename Style…
//! and Copy to Custom Styles… are [`RenameDialog`], over [`rename`] and [`copy`]. A name a
//! person's style takes is refused where another of the person's styles, or a built-in
//! style as shown, has it ([`refused`]).

use std::path::{Path, PathBuf};

use apertrust_engine::session::{StyleState, ToolState, tool_entry};
use apertrust_library::presets::{self as files, Kind, PresetError, Stored};
use apertrust_tools::{ProcessingTool, ToolValues, messages};
use apertrust_ui::Tip as _;
use apertrust_ui::components::Checkbox;
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, theme, tr};
use eframe::egui::{self, Label, RichText};

use crate::dialog_host::Output;
use crate::mirror::{Mirror, PhotoState, Shown};
use crate::presets::{SheetContent, current, description_rows, name_rows, refusal};

pub mod tool;

/// The message id of the status message a style created gives, its name as `name`.
pub const CREATED: &str = "style-created";
/// The message id of the status message a style not written gives, its name as `name`
/// and why as `error`.
pub const NOT_CREATED: &str = "style-not-created";

/// The messages that say why a name cannot be taken: empty, and another style's.
const REFUSED: (&str, &str) = ("styles-name-empty", "styles-name-taken");

/// Why a dialog refuses the name typed, `name`, as it would be written ([`tidy`]), in
/// `words`: empty, or one of `taken`; none where it can take it.
fn refused_name(name: &str, taken: &[String], words: &Translator) -> Option<String> {
    refusal(&tidy(name), taken, REFUSED, &Args::new(), words)
}

/// Whether the edit holds `state`'s tool, of `tools` (decision 106): a value off its
/// default (`ToolState::edited`), a switched tool on, a tool on by default turned off
/// (`ToolState::off`, decision 115; not one the history leaves not applied), or a mark.
pub fn touches(tools: &[&dyn ProcessingTool], state: &ToolState) -> bool {
    let definition = tools.iter().map(|tool| tool.definition());
    let toggled = match definition.into_iter().find(|d| d.tool.id == state.tool) {
        Some(definition) if definition.switched => !state.off,
        Some(definition) => definition.on_by_default() && state.off,
        None => false,
    };
    toggled || state.edited || state.controls.iter().any(|control| control.mark.is_some())
}

/// Whether Create a Style… can run on `mirror`'s photo: open, live, taking edits, and its
/// edit touching a tool.
pub fn can_create(mirror: &Mirror) -> bool {
    let touched = |state: &ToolState| touches(mirror.tools(), state);
    mirror.takes_edits() && mirror.live() && mirror.values.tools.iter().any(touched)
}

/// The styles the Styles tool marks applied: the open photo's, and while the next photo
/// opens the photo left's, as the Tools panel keeps its values (`Shown::Held`); none with
/// no photo.
pub fn applied(mirror: &Mirror) -> Option<&[StyleState]> {
    let photo = matches!(mirror.photo, PhotoState::Open(_)) || mirror.shown() == Shown::Held;
    photo.then_some(mirror.values.styles.as_slice())
}

/// What the Styles tool is drawn as able to do on `mirror`'s photo: whether one is open and
/// whether for viewing only, and whether it takes edits and batches. Within the plain time
/// of a switch, as the look the Tools panel keeps ([`Mirror::inert`]), so the tool does not
/// dim for it; a style chosen meanwhile is still applied only as the mirror takes it.
pub fn drawn_for(mirror: &Mirror) -> ((bool, bool), (bool, bool)) {
    if let Some(look) = mirror.inert() {
        let editable = look.editable();
        return ((true, !editable), (editable, true));
    }
    let open = match &mirror.photo {
        PhotoState::Open(photo) => (true, photo.view_only.is_some()),
        _ => (false, false),
    };
    (open, (mirror.takes_edits(), mirror.takes_batches()))
}

/// One tool the dialog lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub tool: &'static str,
    /// Its title, translated as the dialog opened.
    pub title: String,
    pub checked: bool,
    /// Its `ProcessingDefinition::in_styles`: checked at first, and no tooltip.
    pub in_styles: bool,
}

/// The tools of `states` the edit touches ([`touches`]), among `tools`, in pipeline order
/// (`workspaces::hidden_order`), each titled in `words` and checked where its `in_styles` is.
pub fn lines(tools: &[&dyn ProcessingTool], states: &[ToolState], words: &Translator) -> Vec<Line> {
    let mut lines: Vec<Line> = (states.iter().filter(|state| touches(tools, state)))
        .filter_map(|state| {
            let tool = tools
                .iter()
                .find(|t| t.definition().tool.id == state.tool)?;
            let in_styles = tool.definition().in_styles;
            Some(Line {
                tool: state.tool,
                title: words.text(&messages::title(state.tool)),
                checked: in_styles,
                in_styles,
            })
        })
        .collect();
    lines.sort_by_key(|line| crate::workspaces::hidden_order(line.tool));
    lines
}

/// The styles' names in `folder`, as the tree reads them ([`tidy`]), which a new style
/// cannot take; a file that cannot be read is left out with a warning under `-d settings`.
pub fn taken(folder: &Path) -> Vec<String> {
    (stored(folder).into_iter())
        .map(|stored| tidy(&stored.name))
        .collect()
}

/// A style's `name` as the tree reads it and a new one is written: each of its names between
/// `|` trimmed, as the tree's folders are, and the blank ones dropped, so `|Film|Cool`,
/// `Film||Cool` and `Film |Cool` are `Film|Cool`, one Film folder with `Film|Warm`'s.
pub fn tidy(name: &str) -> String {
    let parts: Vec<&str> = (name.split('|'))
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    parts.join("|")
}

/// The names a dialog refuses a person's style: those `folder`'s styles hold ([`taken`]),
/// then the built-in styles' as `words` show them (decision 106).
pub fn refused(folder: &Path, words: &Translator) -> Vec<String> {
    let builtins =
        (files::builtin_styles().into_iter()).map(|(id, _)| tool::builtin_name(id, words));
    taken(folder).into_iter().chain(builtins).collect()
}

/// The style files in `folder`, each read; a file that cannot be read is left out with a
/// warning under `-d settings`.
pub fn stored(folder: &Path) -> Vec<Stored> {
    let listed = files::list(folder, Kind::Style);
    for (path, error) in &listed.failed {
        let path = path.display();
        tracing::warn!(target: "settings", "style {path} not read: {error}");
    }
    listed.files
}

/// What the dialog asked of the app as Create was pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// As it is written ([`tidy`]), never empty.
    pub name: String,
    pub description: Option<String>,
    /// The tools checked, in the dialog's order.
    pub tools: Vec<&'static str>,
}

/// Writes the style `asked` into `folder`: one entry per tool it names, of `tools`, with
/// its values now, `states` ([`unnamed`]), a switched tool off holding values written
/// `enabled="false"` with them (decision 115), one off holding none with no `enabled` and no
/// value; `build` recorded in it. Refuses a name a style in
/// the folder already holds, as the dialog does, should one have come since it opened.
/// Returns its path.
pub fn create(
    folder: &Path,
    tools: &[&dyn ProcessingTool],
    states: &[ToolState],
    asked: &Asked,
    build: &str,
) -> Result<PathBuf, PresetError> {
    let name = &tidy(&asked.name);
    if taken(folder).iter().any(|taken| taken == name) {
        return Err(PresetError::NameTaken(name.to_owned()));
    }
    let stored = Stored {
        name: name.to_owned(),
        description: asked.description.clone(),
        ..unnamed(tools, states, &asked.tools)
    };
    files::write(folder, &stored, build)
}

/// The unnamed style of the tools `ids`, of `tools`, in that order: one entry per tool, its
/// values now, `states`, as a preset saves them (`presets::current`), a switched tool off
/// holding no `enabled` and no value. What [`create`] writes, and what Copy Edit keeps
/// ([`Copied::new`]), so the two set the same.
fn unnamed(tools: &[&dyn ProcessingTool], states: &[ToolState], ids: &[&str]) -> Stored {
    let mut stored = Stored::new(Kind::Style, "");
    for id in ids {
        let tool = tools.iter().find(|t| t.definition().tool.id == *id);
        let state = states.iter().find(|state| state.tool == *id);
        if let (Some(tool), Some(state)) = (tool, state) {
            let definition = tool.definition();
            let values = current(definition, state);
            stored.entries.push(tool_entry(definition, &values));
        }
    }
    stored
}

/// The message id of the status message Copy Edit gives, how many tools it copied as
/// `count`.
pub const COPIED: &str = "edit-copied";

/// The edit Copy Edit copied (decision 106), kept in the app's memory for the run, never
/// on disk: the photo it came from, and its tools' values as Apply Edit sends them
/// (`Command::ApplyEdit`). A second Copy Edit replaces it; closing the photo keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Copied {
    pub from: PathBuf,
    pub tools: Vec<(String, ToolValues)>,
}

impl Copied {
    /// The edit of the photo `from`, its tools' states `states`: every tool of `tools` the
    /// edit touches ([`touches`]) but those not safe to copy
    /// (`ProcessingDefinition::copy_safe`), as darktable's copy leaves out the modules
    /// flagged `IOP_FLAGS_UNSAFE_COPY` (`src/common/history.h`, 107 to 110), in pipeline
    /// order. Read into values as the Styles tool reads a style (`tool::listed`), so Apply
    /// Edit sets what a style created from the same tools would.
    pub fn new(from: &Path, tools: &[&dyn ProcessingTool], states: &[ToolState]) -> Copied {
        let mut ids: Vec<&str> = (states.iter())
            .filter(|state| touches(tools, state) && copy_safe(tools, state.tool))
            .map(|state| state.tool)
            .collect();
        ids.sort_by_key(|id| crate::workspaces::hidden_order(id));
        let listed = tool::listed(&unnamed(tools, states, &ids), tools);
        Copied {
            from: from.to_owned(),
            tools: listed.tools.unwrap_or_default(),
        }
    }

    /// What the Viewer says once it is copied, in `words`: "Edit copied: 5 tools".
    pub fn said(&self, words: &Translator) -> String {
        let mut args = Args::new();
        args.set("count", self.tools.len() as f64);
        words.text_with(COPIED, Some(&args))
    }

    /// Apply Edit's line in the Toolbar button's tooltip, in `words`: "Copied from
    /// IMG_2041.ARW: 5 tools".
    pub fn tip(&self, words: &Translator) -> String {
        let mut args = Args::new();
        args.set("photo", apertrust_base::fs::file_name(&self.from));
        args.set("count", self.tools.len() as f64);
        words.text_with("apply-edit-copied", Some(&args))
    }
}

/// Whether the tool `id`, of `tools`, is one Copy Edit takes; not one it does not know.
fn copy_safe(tools: &[&dyn ProcessingTool], id: &str) -> bool {
    (tools.iter()).any(|tool| tool.definition().tool.id == id && tool.definition().copy_safe)
}

/// Whether Copy Edit can run on `mirror`'s photo: open, live, taking edits, and its edit
/// touching a tool safe to copy, the values reported through `sent`, the last command on
/// the edit the app sent, so an Apply Edit or an Undo just sent is in what it copies. It
/// needs no user data folder.
pub fn can_copy(mirror: &Mirror, sent: u64) -> bool {
    let tools = mirror.tools();
    let touched = |state: &ToolState| touches(tools, state) && copy_safe(tools, state.tool);
    let caught_up = mirror.values.through >= sent;
    caught_up && mirror.takes_edits() && mirror.live() && mirror.values.tools.iter().any(touched)
}

/// Whether Apply Edit can run with `copied` on `mirror`'s photos (decisions 106 and 109):
/// something copied, and no selection command waiting for its answer. With several photos
/// selected (`selection::batched`), while the mirror takes batches: a view-only active
/// photo, and the photo copied from, are among them, the one skipped and named, the other
/// changed only where it has changed since. With one, while the photo takes edits, is live
/// and is not the photo copied from, as darktable's paste is off for the image copied
/// from (`src/libs/copy_history.c`, 82 to 86).
pub fn can_apply(copied: Option<&Copied>, mirror: &Mirror) -> bool {
    let Some(copied) = copied else {
        return false;
    };
    if mirror.selection_pending() {
        return false;
    }
    if crate::selection::batched(mirror).len() > 1 {
        return mirror.takes_batches();
    }
    let source = mirror.photo.asked() == Some(copied.from.as_path());
    mirror.takes_edits() && mirror.live() && !source
}

/// What the Viewer says once the style `name` is written, or, with `error`, why it was
/// not, in `words`.
pub fn said(words: &Translator, name: &str, error: Option<&PresetError>) -> String {
    let mut args = Args::new();
    args.set("name", name);
    match error {
        None => words.text_with(CREATED, Some(&args)),
        Some(error) => {
            args.set("error", error.to_string());
            words.text_with(NOT_CREATED, Some(&args))
        }
    }
}

/// Create a Style…, a [`Sheet`](crate::presets::Sheet)'s content: Name, its first focus, empty, Description,
/// optional, and a check box for each tool the edit touches, above Create. An empty name
/// or one `taken` says why under the field, and no tool checked under the tools, each
/// disabling Create.
#[derive(Debug)]
pub struct StyleDialog {
    /// The names it cannot take, tidied ([`tidy`]).
    taken: Vec<String>,
    lines: Vec<Line>,
    name: String,
    description: String,
    /// Whether the name has had the focus, given as the dialog first draws.
    focused: bool,
}

impl StyleDialog {
    /// The dialog over the tools `lines` ([`lines`]), the names `taken` refused
    /// ([`taken`]).
    pub fn new(taken: Vec<String>, lines: Vec<Line>) -> Self {
        StyleDialog {
            taken,
            lines,
            name: String::new(),
            description: String::new(),
            focused: false,
        }
    }

    /// Whether Create can be pressed: a name it can take, and a tool checked.
    fn able(&self, words: &Translator) -> bool {
        let refused = refused_name(&self.name, &self.taken, words);
        refused.is_none() && self.lines.iter().any(|line| line.checked)
    }

    /// What Create asks.
    fn asked(&self) -> Asked {
        let description = self.description.trim();
        Asked {
            name: tidy(&self.name),
            description: (!description.is_empty()).then(|| description.to_owned()),
            tools: (self.lines.iter())
                .filter(|line| line.checked)
                .map(|line| line.tool)
                .collect(),
        }
    }
}

impl SheetContent for StyleDialog {
    fn id(&self) -> &'static str {
        "style-create"
    }

    fn title(&self, ctx: &egui::Context) -> String {
        tr(ctx, "styles-create-title")
    }

    fn rows(&mut self, ui: &mut egui::Ui, words: &Translator) -> bool {
        let t = theme(ui.ctx());
        let taken = &self.taken;
        let refused = |name: &str| refused_name(name, taken, words);
        let enter = name_rows(ui, &mut self.name, &mut self.focused, refused);
        description_rows(ui, &mut self.description);
        ui.add(Label::new(words.text("styles-tools")).selectable(false));
        let one_photo = words.text("styles-tool-one-photo");
        for line in &mut self.lines {
            let Line {
                title,
                checked,
                in_styles,
                ..
            } = line;
            let response = Checkbox::new(checked, title).show(ui);
            if !*in_styles {
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_description(one_photo.as_str());
                });
                drop(response.tip(&one_photo));
            }
        }
        if !self.lines.iter().any(|line| line.checked) {
            let why = RichText::new(words.text("styles-no-tool"))
                .size(t.text.small)
                .color(t.colors.error);
            ui.add(Label::new(why).selectable(false));
        }
        enter
    }

    fn button(&self, words: &Translator) -> (String, bool) {
        (words.text("styles-create-button"), self.able(words))
    }

    fn output(&self) -> Output {
        Output::Style(self.asked())
    }
}

/// Rename Style… or Copy to Custom Styles…, a [`Sheet`](crate::presets::Sheet)'s content:
/// Name, its first focus, holding the style's name, above Rename or Copy, which an empty
/// name or one refused disables, saying why under the field.
#[derive(Debug)]
pub struct RenameDialog {
    from: String,
    /// The style's file ([`tool::Listed::file`]), which two styles of one name do not share.
    file: String,
    /// Whether it copies the built-in style `from` into Custom Styles, rather than renaming
    /// the person's.
    copy: bool,
    /// The names it refuses, tidied ([`tidy`]).
    taken: Vec<String>,
    name: String,
    focused: bool,
}

impl RenameDialog {
    /// Rename Style… for the style `from` in `file`, `taken` every name refused
    /// ([`refused`]), its own among them, which it may keep.
    pub fn new(from: String, file: String, taken: Vec<String>) -> Self {
        let taken = taken.into_iter().filter(|name| *name != from).collect();
        RenameDialog {
            name: from.clone(),
            from,
            file,
            copy: false,
            taken,
            focused: false,
        }
    }

    /// Copy to Custom Styles… for the built-in style `from`, as shown, in `file`, `taken`
    /// every name refused ([`refused`]), the built-in's own among them; its name at first is
    /// the copy's ([`copy_name`]), which Copy takes at once.
    pub fn copy(from: String, file: String, taken: Vec<String>, words: &Translator) -> Self {
        RenameDialog {
            name: copy_name(&from, &taken, words),
            from,
            file,
            copy: true,
            taken,
            focused: false,
        }
    }

    /// Its id, its title's message and its button's: Rename Style…'s or Copy to Custom
    /// Styles…'s.
    fn words(&self) -> [&'static str; 3] {
        if self.copy {
            ["style-copy", "styles-copy-title", "styles-copy-button"]
        } else {
            [
                "style-rename",
                "styles-rename-title",
                "styles-rename-button",
            ]
        }
    }
}

impl SheetContent for RenameDialog {
    fn id(&self) -> &'static str {
        self.words()[0]
    }

    fn title(&self, ctx: &egui::Context) -> String {
        tr(ctx, self.words()[1])
    }

    fn rows(&mut self, ui: &mut egui::Ui, words: &Translator) -> bool {
        let taken = &self.taken;
        let refused = |name: &str| refused_name(name, taken, words);
        name_rows(ui, &mut self.name, &mut self.focused, refused)
    }

    fn button(&self, words: &Translator) -> (String, bool) {
        let refused = refused_name(&self.name, &self.taken, words);
        (words.text(self.words()[2]), refused.is_none())
    }

    fn output(&self) -> Output {
        Output::StyleRename {
            from: self.from.clone(),
            file: self.file.clone(),
            to: tidy(&self.name),
            copy: self.copy,
        }
    }
}

/// The name a copy of the built-in style `from`, as shown, starts with: "Lomo copy", or
/// where that is `taken`, the first of it and a number, 2 and on, that is not ("Lomo copy
/// 2"), numbered as a new preset's name is ([`free_name`](crate::presets::free_name)).
pub fn copy_name(from: &str, taken: &[String], words: &Translator) -> String {
    let mut args = Args::new();
    args.set("name", from);
    let name = words.text_with("styles-copy-name", Some(&args));
    if taken.contains(&name) {
        crate::presets::free_name(&name, 2, taken, words)
    } else {
        name
    }
}

/// Renames the style in `file` in `folder` to `to` ([`tidy`]), its file named from its new
/// name, refusing a name another style holds (`apertrust_library::presets::rename`).
/// Returns its new path.
pub fn rename(folder: &Path, file: &str, to: &str) -> Result<PathBuf, PresetError> {
    files::rename(&path_of(folder, file)?, &tidy(to))
}

/// Copies the style built in as `id` into `folder` as `to` ([`tidy`]), its entries and
/// description as they are, `build` recorded in it, refusing a name a style in the folder
/// holds. Returns its path.
pub fn copy(folder: &Path, id: &str, to: &str, build: &str) -> Result<PathBuf, PresetError> {
    let to = &tidy(to);
    if taken(folder).iter().any(|taken| taken == to) {
        return Err(PresetError::NameTaken(to.to_owned()));
    }
    let (_, builtin) = (files::builtin_styles().into_iter())
        .find(|(builtin, _)| *builtin == id)
        .ok_or(PresetError::NotAPreset)?;
    let stored = Stored {
        name: to.to_owned(),
        ..builtin
    };
    files::write(folder, &stored, build)
}

/// Deletes the style in `file` in `folder`.
pub fn delete(folder: &Path, file: &str) -> Result<(), PresetError> {
    files::delete(&path_of(folder, file)?)
}

/// The path of the style in `file`, its file's name, in `folder`.
fn path_of(folder: &Path, file: &str) -> Result<PathBuf, PresetError> {
    (stored(folder).into_iter())
        .find(|stored| stored.path.file_name().is_some_and(|name| *name == *file))
        .map(|stored| stored.path)
        .ok_or(PresetError::NotAPreset)
}

/// The message ids of what the Viewer says where a style could not be renamed, deleted or
/// copied ([`not_changed`]).
pub const NOT_RENAMED: &str = "style-not-renamed";
pub const NOT_DELETED: &str = "style-not-deleted";
pub const NOT_COPIED: &str = "style-not-copied";

/// What the Viewer says, the message `id`, where the style `name` could not be renamed,
/// deleted or copied, in `words`, `error` why.
pub fn not_changed(words: &Translator, id: &str, name: &str, error: &PresetError) -> String {
    let mut args = Args::new();
    args.set("name", name);
    args.set("error", error.to_string());
    words.text_with(id, Some(&args))
}

#[cfg(test)]
mod tests;
