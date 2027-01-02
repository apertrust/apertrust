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

//! A tool's header, every tool's alike (decision 93; `docs/gui.md`, One tool model): the
//! design system's section drawn from the tool's declaration ([`header`]), what it asked
//! for this frame ([`pressed`]) and of the workspace's layout ([`layout_asked`]), its
//! title, its ↺'s name and its tooltip; and a processing tool's rocker (decision 115).

use apertrust_engine::session::ToolState;
use apertrust_tools::about::WorksOn;
use apertrust_tools::{Reset, ToolDefinition, ToolbarItem, messages};
use apertrust_ui::components::{self as parts, Rocker, RockerForm, Section, SectionAction};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Icon, Translator, popup, translator};
use eframe::egui;
use eframe::egui::accesskit::{Action as AccessAction, ActionData, CustomAction};

use crate::actions::{ActionId, Placing, Registry};

/// What the shell gives a tool's header each frame (decision 93; `docs/gui.md`, One tool
/// model): its section open or closed, the peek keys, and its ⋯. What the header shows
/// besides follows from the tool's declaration ([`header`]).
#[derive(Debug, Default)]
pub struct Head {
    pub open: bool,
    /// Whether the keys that peek are held (`Section::peek`).
    pub peek: bool,
    /// ⋯'s entries: the app's editing items and those the tool declares at
    /// `Place::Options`, as [`crate::menus::options`] builds them, then, until they are
    /// declared, Collections' own; then the layout's ([`Head::with_layout`]).
    pub options: Vec<popup::Entry>,
    /// The header buttons the tool declares (`ToolDefinition::header`), as
    /// [`crate::menus::header_buttons`] builds them: each its action's item, enabled and tipped
    /// as ⋯'s is. One the tool declares and this lacks is drawn disabled.
    pub buttons: Vec<popup::Item>,
    /// Whether ⋯ opens while it holds anything: History's only while the photo has a
    /// history.
    pub enabled: bool,
    /// The open of the photo ⋯'s items act on: another since the last frame closes ⋯, and
    /// a choice from it is dropped, never run on the photo after ([`pressed`]).
    pub photo: Option<u64>,
    /// Where the section is in the workspace's layout, for one of the Tools panel's tabs
    /// (decisions 83 and 96): Alt+↑ and Alt+↓ on its focused header move it where it is in
    /// a tab, and screen readers' actions on the header are the layout's ([`pressed`]).
    /// None for a section that does not move.
    pub layout: Option<Placing>,
    /// Where the tool lives, while Find Tool… lists it among the tools found (decision 96).
    pub found: Option<Found>,
    /// A tool's presets, a processing tool's or a utility's, where the app has a folder for
    /// them (decision 106): its presets button opens their pull-down, else it is drawn
    /// disabled.
    pub presets: Option<crate::presets::Menu>,
    /// Why a processing tool's auto adjust cannot run, as [`crate::auto_adjust::unready`]
    /// says, its wand then drawn disabled (decision 143); none where it can, or the tool has
    /// none.
    pub unready: Option<Option<&'static str>>,
    /// Whether a processing tool's On rocker has its paddle in the accent, as
    /// `accent_colour_on_rockers` says.
    pub accent_rocker: bool,
    /// Where a temperature sits along its slider's track, `edit.temperature_scale`, for a
    /// processing tool's sliders that follow it ([`apertrust_tools::Curve::Temperature`]).
    pub temperature_scale: apertrust_tools::TemperatureScale,
}

impl Head {
    /// This header placed in the layout as `layout` says, `Shell::layout_head`'s: where it
    /// is, and ⋯'s layout items after its own, a line between them.
    pub fn with_layout(mut self, layout: Head) -> Head {
        if !self.options.is_empty() && !layout.options.is_empty() {
            self.options.push(popup::Entry::Separator);
        }
        self.options.extend(layout.options);
        self.layout = layout.layout;
        self
    }
}

/// Where a tool Find Tool… found lives, said after its title (`Section::found`): its tab's
/// name, translated, or Hidden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub place: String,
    pub hidden: bool,
}

/// What a tool's header asked for this frame (decision 93).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pressed {
    /// Open the section, or close it.
    Toggle,
    /// Another of its tabs.
    Tab(usize),
    /// ↺ where it is the tool's own: a processing tool's `ResetTool`, a utility's
    /// `UtilityTool::reset`.
    Reset,
    /// A processing tool's wand: its auto adjust (decision 143).
    AutoAdjust,
    /// A registry action: ↺'s where it runs one, as History's Reset Edit, or an item of ⋯; the
    /// Help of a tool drawn with no registry, from its tooltip's link ([`pressed`]).
    Run(ActionId),
    /// An item of ⋯ the tool has not declared yet, by its id: Collections'.
    Own(String),
    /// An item of a tool's presets, by its id ([`crate::presets::Item::of`]).
    Preset(String),
}

/// The design system's section for `tool`'s header (decision 93), titled `title`, as `head`
/// has it: ↺ where the declaration's `reset` is not none, presets where its `presets`
/// holds, and ⋯ always, holding `head.options`, drawn disabled while it holds nothing. A
/// processing tool's are an editing tool's three (`Section::edits`); a utility's ↺ is named
/// `reset_name`, and its presets button, where it has one, `presets`. The presets are drawn
/// disabled until [`section`](super::processing::section), or `utility::section`, gives
/// them their pull-down (decision 106). ↺, and ⋯'s Reset with it, is drawn disabled unless
/// `resettable`. Its tooltip says `about`, where the tool says anything, and after its
/// title it says where it lives while Find Tool… lists it (`head.found`).
pub fn header<'a>(
    tool: &ToolDefinition,
    title: &'a str,
    reset_name: &'a str,
    presets: &'a str,
    resettable: bool,
    about: Option<parts::About>,
    mut head: Head,
) -> Section<'a> {
    // ⋯'s Reset is ↺, enabled as it is (decision 91).
    for entry in &mut head.options {
        if let popup::Entry::Item(item) = entry
            && item.id == ActionId::SECTION_RESET.0
        {
            item.enabled = resettable;
        }
    }
    let movable = head.layout.is_some_and(|placing| !placing.hidden);
    let mut section = Section::new(title, head.open)
        .peek(head.peek)
        .movable(movable);
    if let Some(about) = about {
        section = section.about(about);
    }
    if let Some(found) = head.found {
        section = section.found(found.place, found.hidden);
    }
    section = section.buttons(buttons(tool, &head.buttons));
    section = match tool.reset {
        Reset::Tool => section.edits().reset(resettable).presets(false),
        Reset::Action(_) | Reset::Own => section.utility_reset(reset_name).reset(resettable),
        Reset::None => section,
    };
    if tool.presets && tool.reset != Reset::Tool {
        section = section.utility_presets(presets).presets(false);
    }
    if head.options.is_empty() {
        section.options(false)
    } else {
        section.options(head.enabled).options_menu(head.options)
    }
}

/// The buttons `tool` declares for its header with an icon the design system has, each with
/// its declaration: the order [`header`] draws them in and [`pressed`] reads a click by.
fn declared(tool: &ToolDefinition) -> impl Iterator<Item = (&'static ToolbarItem, Icon)> {
    let icon = |item: &'static ToolbarItem| Some((item, crate::toolbar::named(item.icon?)?));
    tool.header.iter().filter_map(icon)
}

/// `tool`'s header buttons for the design system: each its action's item in `items`, enabled
/// as the registry says; one the app gives no item for is drawn disabled, named by its
/// action.
fn buttons(tool: &ToolDefinition, items: &[popup::Item]) -> Vec<parts::HeaderButton> {
    declared(tool)
        .map(|(declared, icon)| {
            let own = crate::actions::tool_action(tool.id, declared.action).0;
            let item = (items.iter()).find(|item| item.id == declared.action || item.id == own);
            parts::HeaderButton {
                icon,
                name: item.map_or_else(|| declared.action.to_owned(), |item| item.text.clone()),
                tip: item.and_then(|item| item.tip.clone()),
                enabled: item.is_some_and(|item| item.enabled),
            }
        })
        .collect()
}

/// What `tool`'s header, drawn as `out` reports, asked for this frame: its ↺ as the
/// declaration's `reset` says, and the item chosen in ⋯, one of `registry`'s actions or
/// one of its own, its Reset as ↺, unless the photo ⋯ acts on is no longer `photo`, the
/// open of the photo now: ⋯, opened for the photo before, then closes, and its choice is
/// dropped. An item chosen in a tool's presets comes as [`Pressed::Preset`]; an empty ⋯
/// is drawn disabled, nothing behind it yet.
///
/// What it asks of the layout, where `layout` places it in the workspace, goes to the
/// shell apart, by the tool's id ([`layout_asked`]): Alt+↑ and Alt+↓ on its focused
/// header, a layout item of ⋯ or its Help, and screen readers' actions on its header, which it gives
/// them here; and whether its header has the focus. A task window's tool is drawn with no
/// registry, its ⋯ holding none of its actions and its header no place in the layout.
pub fn pressed(
    ui: &egui::Ui,
    registry: Option<&Registry>,
    tool: &ToolDefinition,
    out: &parts::SectionOutput,
    photo: Option<u64>,
    layout: Option<Placing>,
) -> Vec<Pressed> {
    if let (Some(registry), Some(placing)) = (registry, layout) {
        moves(ui, registry, tool.id, out, placing);
    }
    let chosen = |id: &str| registry.and_then(|registry| crate::menus::chosen(registry, id));
    let on_section = |id| registry.is_some_and(|registry| registry.acts_on_section(id));
    let photo_id = ui.make_persistent_id(("options photo", tool.id));
    let before = ui.data(|d| d.get_temp::<Option<u64>>(photo_id));
    ui.data_mut(|d| d.insert_temp(photo_id, photo));
    let replaced = before.is_some_and(|before| before != photo);
    let reset = match tool.reset {
        Reset::Tool | Reset::Own => Some(Pressed::Reset),
        Reset::Action(id) => chosen(id).map(Pressed::Run),
        Reset::None => None,
    };
    let mut pressed: Vec<Pressed> = (out.actions.iter())
        .filter_map(|action| match action {
            SectionAction::Toggle => Some(Pressed::Toggle),
            SectionAction::Tab(tab) => Some(Pressed::Tab(*tab)),
            SectionAction::Reset => reset.clone(),
            SectionAction::AutoAdjust => Some(Pressed::AutoAdjust),
            // The tooltip's link opens the tool's page in the Guide as ⋯'s Help does, run on
            // this tool by the shell, where the tool has a header in the layout. A tool drawn
            // with no registry has none to run it: its window takes the press as ⋯'s Help
            // and opens the page itself.
            SectionAction::Guide => {
                if registry.is_some() {
                    ask_layout(ui.ctx(), |asked| {
                        asked.run.push((tool.id, ActionId::SECTION_HELP));
                    });
                    None
                } else {
                    Some(Pressed::Run(ActionId::SECTION_HELP))
                }
            }
            // A declared button runs its action as ⋯'s item does.
            SectionAction::Button(at) => declared(tool)
                .nth(*at)
                .and_then(|(item, _)| {
                    registry.and_then(|r| crate::menus::declared_action(r, tool.id, item))
                })
                .map(Pressed::Run),
            // A processing tool's rocker is its own ([`section`]); a utility has none.
            SectionAction::Rocker
            | SectionAction::Presets
            | SectionAction::Options
            | SectionAction::MoveUp
            | SectionAction::MoveDown => None,
        })
        .collect();
    if replaced {
        for button in [out.options, out.presets].into_iter().flatten() {
            popup::close(ui.ctx(), popup::button_menu(button));
        }
    } else if let Some(id) = &out.preset {
        pressed.push(Pressed::Preset(id.clone()));
    } else if let Some(id) = out.chosen.as_deref() {
        match chosen(id) {
            // The layout's and Help, on this tool, whatever photo is open.
            Some(action) if on_section(action) => {
                ask_layout(ui.ctx(), |asked| asked.run.push((tool.id, action)));
            }
            // Reset, as ↺ is pressed.
            Some(ActionId::SECTION_RESET) => pressed.extend(reset),
            Some(action) => pressed.push(Pressed::Run(action)),
            None => pressed.push(Pressed::Own(id.to_owned())),
        }
    }
    pressed
}

/// What the headers asked of the workspace's layout this frame (decisions 83 and 96), for
/// the shell to carry out after the frame ([`layout_asked`]).
#[derive(Clone, Debug, Default)]
pub struct LayoutAsked {
    /// The actions on a section to run, the layout's and Help, each on its tool's.
    pub run: Vec<(&'static str, ActionId)>,
    /// Each header drawn, by its tool: the one with the focus is the one the registry's
    /// layout actions act on, and the focus may go to one.
    pub headers: Vec<(&'static str, egui::Id)>,
}

/// Where the frame's [`LayoutAsked`] waits in the context's memory.
fn layout_asked_id() -> egui::Id {
    egui::Id::unique("tools layout asked")
}

/// Adds to what the headers asked of the layout this frame.
fn ask_layout(ctx: &egui::Context, ask: impl FnOnce(&mut LayoutAsked)) {
    ctx.data_mut(|d| ask(d.get_temp_mut_or_default::<LayoutAsked>(layout_asked_id())));
}

/// What the headers drawn this frame asked of the layout ([`pressed`]), taken: drawn again,
/// they ask afresh.
pub fn layout_asked(ctx: &egui::Context) -> LayoutAsked {
    ctx.data_mut(|d| d.remove_temp::<LayoutAsked>(layout_asked_id()))
        .unwrap_or_default()
}

/// Screen readers' actions on a header (decisions 83 and 96), AccessKit's custom actions by
/// these ids, each the layout action of the same words.
const MOVES: [(i32, ActionId); 5] = [
    (1, ActionId::SECTION_MOVE_UP),
    (2, ActionId::SECTION_MOVE_DOWN),
    (3, ActionId::SECTION_PIN),
    (4, ActionId::SECTION_HIDE),
    (5, ActionId::SECTION_SHOW),
];

/// The layout's side of the header of `tool`, drawn as `out` reports, where `placing` says
/// it is, its actions `registry`'s: Alt+↑ and Alt+↓ on its focused header and screen
/// readers' actions on it, each asked of the shell ([`layout_asked`]), and its header
/// named. Its actions are those that can do something where it is: Move Tool Up and Move
/// Tool Down away from its list's ends, Pin Tool or Unpin Tool and Remove Tool, but
/// Export's, in a tab, Show Tool in Tab hidden.
fn moves(
    ui: &egui::Ui,
    registry: &Registry,
    tool: &'static str,
    out: &parts::SectionOutput,
    placing: Placing,
) {
    let ctx = ui.ctx();
    let keys = out.actions.iter().filter_map(|action| match action {
        SectionAction::MoveUp => Some(ActionId::SECTION_MOVE_UP),
        SectionAction::MoveDown => Some(ActionId::SECTION_MOVE_DOWN),
        _ => None,
    });
    let mut run: Vec<ActionId> = keys.collect();
    if let Some(header) = out.header {
        let offered = |action: ActionId| match action {
            ActionId::SECTION_MOVE_UP => !placing.hidden && placing.up,
            ActionId::SECTION_MOVE_DOWN => !placing.hidden && placing.down,
            ActionId::SECTION_PIN => !placing.hidden,
            ActionId::SECTION_HIDE => !placing.hidden && placing.removable,
            _ => placing.hidden && placing.show,
        };
        let words = translator(ctx);
        let custom = MOVES.iter().filter(|(_, action)| offered(*action));
        let custom: Vec<CustomAction> = custom
            .map(|(id, action)| CustomAction {
                id: *id,
                description: words.text(registry.section_words(*action, placing)),
            })
            .collect();
        ctx.accesskit_node_builder(header, |node| node.set_custom_actions(custom));
        let requested = ui.input(|i| {
            let requests = i.accesskit_action_requests(header, AccessAction::CustomAction);
            let requests = requests.filter_map(|request| match request.data {
                Some(ActionData::CustomAction(which)) => Some(which),
                _ => None,
            });
            requests.collect::<Vec<i32>>()
        });
        let by_id = |which: i32| MOVES.iter().find(|(id, _)| *id == which);
        run.extend(requested.into_iter().filter_map(by_id).map(|(_, a)| *a));
    }
    ask_layout(ctx, |asked| {
        asked
            .run
            .extend(run.into_iter().map(|action| (tool, action)));
        asked
            .headers
            .extend(out.header.map(|header| (tool, header)));
    });
}

/// What a utility's ↺ is called, `title` its title: for what it resets, "Reset edit" for
/// the one that runs Reset Edit, History's; its own, `<id>-reset`, for a utility whose ↺ is
/// its own, as Export's; otherwise "Reset" and its title.
pub fn reset_name(words: &Translator, tool: &ToolDefinition, title: &str) -> String {
    match tool.reset {
        Reset::Action(id) if id == ActionId::RESET.0 => words.text("history-reset-edit"),
        Reset::Own => words.text(&messages::utility_reset(tool.id)),
        _ => {
            let mut args = Args::new();
            args.set("section", title);
            words.text_with("section-reset", Some(&args))
        }
    }
}

/// Whether a processing tool is applied, as its rocker shows it (decision 115), from what
/// the session reports of it, the changes pending shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    /// A tool that is not always on, on at its defaults.
    AtDefaults,
    /// A tool that is not always on, on holding the person's changes.
    WithChanges,
    /// A tool that is not always on, off with no control off its default: a switched one
    /// untouched, one turned off at its defaults, or one on by default the history's end
    /// leaves not applied (decision 78).
    Off,
    /// A tool that is not always on, off keeping the person's changes.
    Kept,
    /// An always-on tool: always applied.
    Always,
    /// An always-on tool the photo does not run (decision 111).
    Unapplied,
}

impl Applied {
    /// As `state` says: whether the tool is always on for the photo, whether it renders and
    /// whether it holds a control off its default.
    pub fn of(state: &ToolState) -> Applied {
        match (state.always_on, state.enabled, state.edited) {
            (false, true, false) => Applied::AtDefaults,
            (false, true, true) => Applied::WithChanges,
            (false, false, false) => Applied::Off,
            (false, false, true) => Applied::Kept,
            (true, true, _) => Applied::Always,
            (true, false, _) => Applied::Unapplied,
        }
    }

    /// What its rocker shows.
    pub fn form(self) -> RockerForm {
        match self {
            Applied::AtDefaults | Applied::WithChanges => RockerForm::On,
            Applied::Off | Applied::Kept | Applied::Unapplied => RockerForm::Off,
            Applied::Always => RockerForm::Fixed,
        }
    }

    /// Whether its rocker is a button: every tool's but an always-on one's.
    pub fn button(self) -> bool {
        !matches!(self, Applied::Always | Applied::Unapplied)
    }

    /// What screen readers hear of it: its rocker's description, and the header's of an
    /// always-on tool, whose rocker is no button, "Always applied"; the header says "Not
    /// applied" itself for one the photo does not run (`Section::not_applied`).
    pub(crate) fn words(self) -> Option<&'static str> {
        match self {
            Applied::AtDefaults => Some("section-rocker-at-defaults"),
            Applied::WithChanges => Some("section-rocker-with-changes"),
            Applied::Off => Some("section-rocker-off"),
            Applied::Kept => Some("section-rocker-kept"),
            Applied::Always => Some("section-always-applied"),
            Applied::Unapplied => None,
        }
    }

    /// Gives screen readers its words, in `words`, on the section `out` reports: on its
    /// rocker where that is a button, else first in its header's description.
    pub(super) fn say(self, ctx: &egui::Context, out: &parts::SectionOutput, words: &Translator) {
        let Some(message) = self.words() else {
            return;
        };
        let said = words.text(message);
        if let Some(rocker) = out.rocker {
            ctx.accesskit_node_builder(rocker, |node| node.set_description(said));
        } else if let Some(header) = out.header {
            ctx.accesskit_node_builder(header, |node| {
                let said = match node.description() {
                    Some(tip) => format!("{said}\n{tip}"),
                    None => said,
                };
                node.set_description(said);
            });
        }
    }
}

/// What screen readers hear, politely, as a rocker turns `tool` on or off (decision 115),
/// in `words`: "Vignetting applied", "Vignetting turned off".
pub fn enable_said(words: &Translator, tool: &str, on: bool) -> String {
    let title = words.text(&messages::title(tool));
    let mut args = Args::new();
    args.set("section", title.as_str());
    let said = if on {
        "section-rocker-turned-on"
    } else {
        "section-rocker-turned-off"
    };
    words.text_with(said, Some(&args))
}

/// A processing tool's rocker (decision 115), as `applied` says, named `name`, the same
/// whatever its state: On or Off for a tool that is not always on, a button; Fixed for an
/// always-on tool, and Off, no button, for one the photo does not run. On has its paddle
/// in the accent while `accent` is set (`accent_colour_on_rockers`).
pub fn rocker(applied: Applied, name: &str, accent: bool) -> Rocker<'_> {
    Rocker::new(applied.form(), name)
        .button(applied.button())
        .accent(accent)
}

/// What the header's tooltip of the tool or utility `id` says (`docs/gui.md`, The header's
/// tooltip), in `words`: what it does and when to reach for it, one line each
/// (`messages::description` and `messages::when`), the tag for where it works, `works_on`,
/// which a processing tool's facts give but where its Works on chooses
/// (`ProcessingTool::works_on`, decision 151), and whether it has a page in the Guide, which
/// the tooltip's link opens, and its photo where it has one (`tool_photos`). A utility, which
/// works on nothing, has no tag and no photo.
pub fn about(words: &Translator, id: &str, works_on: Option<WorksOn>) -> parts::About {
    parts::About {
        what: words.text(&messages::description(id)),
        when: words.text(&messages::when(id)),
        tag: works_on.map(|place| parts::AboutTag {
            text: words.text(place.tag_message()),
            tint: match place {
                WorksOn::Raw => parts::Tint::Raw,
                WorksOn::Scene => parts::Tint::Scene,
                WorksOn::SceneToDisplay => parts::Tint::SceneToDisplay,
                WorksOn::Display => parts::Tint::Display,
            },
        }),
        guide: apertrust_tools::help::tool(id).is_some(),
        photo: apertrust_ui::tool_photos::of(id),
    }
}

#[cfg(test)]
mod tests;
