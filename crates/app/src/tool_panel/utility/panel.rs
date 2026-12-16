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

//! The utilities as the Tools panel draws them (decision 93; `docs/gui.md`, One tool
//! model): each through its [`UtilityTool`], so the frame draws a tab's utilities in one
//! loop, naming none.
//!
//! - **[`PanelTool`]** is a utility whatever its custom rows ask for, every
//!   `UtilityTool` being one: the frame holds the tab's utilities as a list of them, and
//!   the app reaches the presets of those it holds through it.
//! - **[`Asked`]** is what the utilities drawn asked the app for this frame, one value for
//!   them all, which the app carries out once the Tools panel is drawn: what every utility
//!   may ask, and each [`Request`] only the app can carry out.
//! - **[`panel`]** draws a utility's section and takes what it asked for into `Asked`, as
//!   [`UtilityTool::panel`] does unless the utility draws its own, as Export does.

use std::path::Path;

use apertrust_tools::ToolDefinition;
use apertrust_ui::popup::Entry as MenuEntry;
use eframe::egui;

use super::{Context, UtilityTool, section};
use crate::actions::ActionId;
use crate::presets;
use crate::tool_panel::Change;
use crate::tool_panel::header::{Head, Pressed};
use crate::{collections, export, styles};

/// What the utilities of the tab shown asked the app for this frame (decision 93): each
/// utility's header and rows into one value, which the app carries out once the Tools
/// panel is drawn.
#[derive(Debug, Default)]
pub struct Asked {
    /// The registry actions their headers ran, and those a utility's rows ran, as the
    /// Metadata tool's stars and labels run the rating's.
    pub run: Vec<ActionId>,
    /// What the page drawer's rows asked for, a collapsible group opened or closed; a
    /// setting changed is routed to its utility as it is drawn ([`route_settings`]).
    pub changes: Vec<Change>,
    /// The sections whose header was pressed: open each, or close it.
    pub toggled: Vec<&'static ToolDefinition>,
    /// The items chosen in the utilities' presets, each with its utility's id.
    pub presets: Vec<(&'static str, presets::Item)>,
    /// The text an item of ⋯ copies, as Copy Information's.
    pub copied: Option<String>,
    /// The tool an item of ⋯ shows in its tab, as the Info tool's Show in Metadata.
    pub reveal: Option<&'static str>,
    /// A group a utility draws itself, not one of its page's, opened or closed: kept by the
    /// shell as `(tool, group, open)` says, as Export's Summary, open at first.
    pub groups: Vec<(&'static str, &'static str, bool)>,
    /// What each utility asked that only the app can carry out, in the order asked.
    pub requests: Vec<Request>,
}

/// What a utility asked of the app that only the app can carry out, with its session, its
/// dialogs, its mirror or the shell's state (decision 93): one kind for each utility that
/// asks, which `App::utility_asked` carries out.
#[derive(Debug)]
pub enum Request {
    /// Collections' action, its header's own items among them, and the Metadata tool's Show
    /// in Folder, carried out as Collections' are.
    Collections(collections::Asked),
    /// The Styles tool's, its header's own items among them.
    Styles(styles::tool::Pressed),
    /// The Metadata tool's Clear Metadata Fields…: its alert first.
    ClearMetadata,
    /// Export's, each frame it is drawn: the settings changed, Export pressed and the
    /// folder button's.
    Export(export::Asked),
}

/// A utility as the Tools panel draws it, whatever its custom rows ask for, and as the app
/// reaches its presets (decision 93): every [`UtilityTool`] is one, through it.
pub trait PanelTool {
    /// Its declaration.
    fn declared(&self) -> &'static ToolDefinition;

    /// Draws its section, its header `head`, the shell's for its declaration, with ⋯ its
    /// items as the utility gives them ([`UtilityTool::options`]), then `layout`'s, the
    /// layout's, and the photo `cx`'s mirror has open, which its items act on; revealed
    /// first where `reveal` says a menu, a key or a History line asked for it
    /// ([`UtilityTool::reveal`]). What it asked for goes into `out`.
    fn draw(
        &mut self,
        ui: &mut egui::Ui,
        cx: &mut Context<'_>,
        head: Head,
        layout: Head,
        reveal: bool,
        out: &mut Asked,
    );

    /// [`UtilityTool::preset_settings`].
    fn preset_settings(&self) -> Option<presets::Settings>;

    /// [`UtilityTool::apply_preset`].
    fn apply_preset(&mut self, folder: &Path, item: &presets::Item) -> Option<String>;

    /// [`UtilityTool::presets_written`].
    fn presets_written(&mut self, folder: &Path);
}

impl<T: UtilityTool> PanelTool for T {
    fn declared(&self) -> &'static ToolDefinition {
        &self.definition().tool
    }

    fn draw(
        &mut self,
        ui: &mut egui::Ui,
        cx: &mut Context<'_>,
        head: Head,
        layout: Head,
        reveal: bool,
        out: &mut Asked,
    ) {
        let head = Head {
            options: self.options(head.options, cx),
            photo: cx.mirror().photo.open(),
            ..head
        }
        .with_layout(layout);
        if reveal {
            self.reveal(ui.ctx());
        }
        self.panel(ui, cx, head, out);
    }

    fn preset_settings(&self) -> Option<presets::Settings> {
        UtilityTool::preset_settings(self)
    }

    fn apply_preset(&mut self, folder: &Path, item: &presets::Item) -> Option<String> {
        UtilityTool::apply_preset(self, folder, item)
    }

    fn presets_written(&mut self, folder: &Path) {
        UtilityTool::presets_written(self, folder);
    }
}

/// Draws `tool`'s section with `head` ([`section`]), what it asked for going into `out`:
/// each press of its header as [`UtilityTool::pressed`] takes it, its rows' changes, and
/// what its custom rows asked for as [`UtilityTool::rows_asked`] takes it. What
/// [`UtilityTool::panel`] does unless the utility says otherwise.
pub fn panel<T: UtilityTool>(
    ui: &mut egui::Ui,
    tool: &mut T,
    cx: &mut Context<'_>,
    head: Head,
    out: &mut Asked,
) {
    let resettable = tool.resettable();
    let drawn = section(ui, tool, cx, head, resettable);
    for pressed in drawn.pressed {
        tool.pressed(pressed, cx, out);
    }
    let (changes, _) = route_settings(tool, drawn.changes, ui.ctx());
    out.changes.extend(changes);
    tool.rows_asked(drawn.actions, out);
}

/// Routes the changes of `tool`'s setting rows among `changes`, each by its key in full, to
/// the utility, which keeps them (decision 93): through [`UtilityTool::set`], from it to the
/// shell's settings, which the store keeps, never to the tools' settings or the session,
/// which takes them with the command that uses them, as Export's with an export. A key
/// `--conf` gives for this run ([`UtilityTool::given`]) is refused, so the tool and its
/// export keep the store's value. Returns the other changes, and whether a setting was set.
pub fn route_settings<T: UtilityTool>(
    tool: &mut T,
    changes: Vec<Change>,
    ctx: &egui::Context,
) -> (Vec<Change>, bool) {
    let mut set = false;
    let mut others = Vec::new();
    for change in changes {
        let Change::Setting { setting, value, .. } = &change else {
            others.push(change);
            continue;
        };
        if tool.given(setting) {
            tracing::debug!(target: "settings", "{setting}: given by --conf for this run, kept as it is");
        } else {
            tool.set(setting, value);
            set = true;
        }
        ctx.request_repaint();
    }
    (others, set)
}

/// A press of `definition`'s header as the app takes it into `out`: a registry action
/// run, its section opened or closed, and an item of its presets. ↺ is carried out by
/// [`section`], a utility has no tabs nor wand, and an item of its own is the utility's to take
/// ([`UtilityTool::pressed`]).
pub fn pressed(definition: &'static ToolDefinition, pressed: Pressed, out: &mut Asked) {
    match pressed {
        Pressed::Run(id) => out.run.push(id),
        Pressed::Toggle => out.toggled.push(definition),
        Pressed::Preset(id) => {
            let item = presets::Item::of(&id);
            out.presets.extend(item.map(|item| (definition.id, item)));
        }
        Pressed::Reset | Pressed::AutoAdjust | Pressed::Tab(_) | Pressed::Own(_) => {}
    }
}

/// A utility's ⋯ with its own items `own` first, then `declared`, those its declaration
/// gives, a separator between them where there are both.
pub fn own_first(mut own: Vec<MenuEntry>, declared: Vec<MenuEntry>) -> Vec<MenuEntry> {
    if !own.is_empty() && !declared.is_empty() {
        own.push(MenuEntry::Separator);
    }
    own.extend(declared);
    own
}
