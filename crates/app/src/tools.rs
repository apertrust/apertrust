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

//! The tool panel renderer (`docs/gui.md`, Tool panels from definitions; decision 28):
//! any tool's section, drawn from its definition and the session mirror's values, with
//! no code of the tool's own.
//!
//! - The section is `Section::edits()`: its rocker at its header's start (decision 115),
//!   its title, its tabs when it has more than one, Auto drawn disabled until Auto runs,
//!   presets opening the tool's presets' pull-down (`presets.rs`, decision 106), and
//!   options holding the app's items, the tool's and the layout's. Closed, it shows its
//!   header alone. A click on the rocker, or Space on it, turns the tool on or off
//!   ([`Change::Enable`]) and never opens or closes it.
//! - Each row is a design-system component: a slider is a `SliderRow`, its track over
//!   darktable's soft range where the definition gives one, a choice a `Choice` in its
//!   Blended style, darktable's combobox, with its kept marker (decision 42), or
//!   `Segmented`, every option drawn and those the photo does not list disabled with
//!   their reasons (decision 88), a toggle a `ToggleRow`, a plain group a `PlainGroup`, a
//!   collapsible group a `CollapsibleGroup` (decision 100), a group first in its container,
//!   a tool's body, a tab or a group, drawing no space above it, a curve of points a
//!   `Curve`, drawn through
//!   the curve the tool says it renders, and the tone equalizer's graph of its bands an
//!   `Equalizer`, drawn through the curve the tool says it renders through them. The
//!   closed registry's other painted widgets join with the tools that use them.
//! - A preset row (decision 2) is a Blended `Choice`, with no marker, showing the option
//!   the session reports the controls hold, or Custom, which is no option; the options this
//!   photo cannot have are listed disabled, and choosing one applies it as one change.
//! - A slider row naming a lossless view's coordinate (decision 2) shows it as the
//!   session reports it, and sets, resets and keeps it as a control. While a change is
//!   pending, [`Pending::show`] moves the view's controls and its coordinates as the
//!   session will, through the tool's own `view` and `unview`, so a drag follows at once.
//! - The page is darktable's (decision 29): the rows before every tab's, the
//!   open tab's, then those after; rows that follow another control's mode only while it
//!   holds one of their values; a choice's options its operation does not port listed
//!   disabled. A row the session reports hidden on the photo is not drawn, Exposure's
//!   two camera rows where the photo gives them nothing to do, and a toggle the photo
//!   gives a value shows it after its label, "Compensate camera exposure −⅔ EV"
//!   (decision 88). A collapsible group's open state is the app's, kept in settings,
//!   and its "N set" counts the controls it shows that are off their defaults.
//!   darktable's own settings for a tool, which no edit stores, are drawn disabled until
//!   what uses them is built.
//! - A tab with no rows is drawn disabled: nothing is behind it yet.
//! - A colour picker (decision 79; `docs/pickers.md`, The picker button) is the design
//!   system's `PickerButton`: on a slider's quad in its quad mode, and in a line of pickers
//!   as toggle buttons at the row's end, each on while its picker is the active one, and
//!   disabled with the reason on a photo not yet live or open for viewing only. A press
//!   comes back as [`Change::Picker`]. Only the tools whose pick is built draw theirs
//!   ([`PICKING`]): a quad with nothing behind it is not drawn.
//! - Values, defaults and marks come from the mirror, a control that can change nothing
//!   on the photo, or that another control's value disables (decision 30), is drawn
//!   disabled as the mirror reports it, keeping its value, and everything the user does
//!   comes back as a [`Change`]: the session's commands, which the app sends through its
//!   pending values so a slider never jumps back, and the section's own state, which the
//!   app keeps. While a change is pending, [`Pending::show`] moves availability with the
//!   values, through the tool's own `available`.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_base::settings::Kind;
use apertrust_engine::session::{
    ControlState, ControlValue, CoordinateState, LabelValue, Mark, PickKeys, PickerRef, ToolState,
};
use apertrust_plugin::ImageContext;
use apertrust_tools::about::{self, Facts};
use apertrust_tools::utility;
use apertrust_tools::{
    ActionEnd, ButtonIcon, ChoiceStyle, Computed, ControlKind, Controls, End, Face, Fact, Fields,
    Group, GroupKind, LineStart, MAX_POINTS, PickerKind, ProcessingDefinition, ProcessingTool,
    PublishedValues, ReadoutDef, Reset, Row, SettingRow, Slider, ToolDefinition, Track, Unit, View,
    Widget, Word, check, messages,
};
use apertrust_ui::components::{
    self as parts, ActionRow, ButtonState, ButtonsAction, ButtonsRow, Choice, ChoiceAction,
    CollapsibleGroup, Curve, CurveAction, EndAction, EndItem, Equalizer, EqualizerAction, HueCurve,
    HueCurveAction, IconButton, LineAction, LineRow, PickerAction, PickerButton, PlainGroup,
    ReadoutRow, Reference, ReferenceAction, ReferenceRow, Rocker, RockerForm, Section,
    SectionAction, Segmented, SliderAction, SliderRow, Slot, ToggleRow, WarningRow, Wheel,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, popup, translator};
use eframe::egui;
use eframe::egui::accesskit::{Action as AccessAction, ActionData, CustomAction};

use crate::actions::{self, ActionId, Placing};
use crate::pickers::Picked;
use crate::settings::ToolSettings;

/// What the user did to a tool's section this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A control's new value, `done` on the last change of a gesture: `SetControl`. A
    /// lossless view's coordinate is set, reset and kept as a control (decision 2).
    Set {
        tool: &'static str,
        control: &'static str,
        value: ControlValue,
        done: bool,
    },
    /// A control back to its default, by a double-click or Delete: `ResetControl`.
    Reset {
        tool: &'static str,
        control: &'static str,
    },
    /// The marker, keeping or releasing a control, or a coordinate's view's controls: `Keep`.
    Keep {
        tool: &'static str,
        control: &'static str,
        kept: bool,
    },
    /// The header's reset: `ResetTool`.
    ResetTool { tool: &'static str },
    /// The header's rocker (decision 115): a tool that is not always on turned on with the
    /// values it kept, or off keeping them, `Enable`.
    Enable { tool: &'static str, on: bool },
    /// Several of these changes as one history step, `Step { source: You }` (decision 78):
    /// the tone equalizer's release of the bands a drag moved, and its reset of the bands.
    Step(Vec<Change>),
    /// One of darktable's buttons at a row's end, run on the values shown: the app sends
    /// each control the tool's `action` writes as `SetControl`, one change.
    Action {
        tool: &'static str,
        action: &'static str,
        values: Controls,
    },
    /// An option of a preset row, setting the controls it writes: `ApplyPreset`.
    ApplyPreset {
        tool: &'static str,
        preset: &'static str,
        option: &'static str,
    },
    /// The section opened or closed: the app's own state; `shift`, Shift held on the
    /// header, does the opposite of Open one processing tool at a time.
    Toggle { tool: &'static str, shift: bool },
    /// Another of the section's tabs: the app's own state.
    Tab { tool: &'static str, tab: usize },
    /// One of its collapsible groups opened or closed: the app's own state, kept in
    /// settings by tool and group, never in the edit.
    Group {
        tool: &'static str,
        group: &'static str,
    },
    /// A colour picker's button pressed, with the keys held: `PickerCommand::On`, or `Off`
    /// for the picker on, since `On` for it would start it again (`docs/pickers.md`,
    /// Against darktable).
    Picker {
        tool: &'static str,
        picker: &'static str,
        action: PickerAction,
        keys: PickKeys,
    },
    /// One of the tool's settings, kept by the app in its settings, never in the edit
    /// (decision 29): `done` on the last change of a gesture, when the app sends the
    /// tool's settings as `PickerCommand::Settings`.
    Setting {
        tool: &'static str,
        setting: &'static str,
        value: ControlValue,
        done: bool,
    },
    /// A reference cleared, ⋯ › Clear Reference (decision 88): both its settings gone from
    /// the app's, which sends the tool's settings as `PickerCommand::Settings`.
    ClearReference {
        tool: &'static str,
        lightness: &'static str,
        photo: &'static str,
    },
    /// An item of the tool's ⋯ chosen (decision 93): its registry action, which the app
    /// runs as its keys run it.
    Run(ActionId),
    /// An item of the tool's presets chosen (decision 106): a preset or Default settings
    /// applied, or one of the items that manage them.
    Preset {
        tool: &'static str,
        item: crate::presets::Item,
    },
}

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
    /// A registry action: ↺'s where it runs one, as History's Reset Edit, or an item of ⋯.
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
/// disabled until [`section`], or `utility::section`, gives them their pull-down (decision
/// 106). ↺, and ⋯'s Reset with it, is drawn disabled unless `resettable`. Its tooltip
/// says `about`, where the tool says anything, and after its title it says where it lives
/// while Find Tool… lists it (`head.found`).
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

/// What `tool`'s header, drawn as `out` reports, asked for this frame: its ↺ as the
/// declaration's `reset` says, and the item chosen in ⋯, a registry action or one of its
/// own, its Reset as ↺, unless the photo ⋯ acts on is no longer `photo`, the open of the
/// photo now: ⋯, opened for the photo before, then closes, and its choice is dropped.
/// An item chosen in a tool's presets comes as [`Pressed::Preset`]; an empty ⋯
/// is drawn disabled, nothing behind it yet.
///
/// What it asks of the layout, where `layout` places it in the workspace, goes to the
/// shell apart, by the tool's id ([`layout_asked`]): Alt+↑ and Alt+↓ on its focused
/// header, a layout item of ⋯, and screen readers' actions on its header, which it gives
/// them here; and whether its header has the focus.
pub fn pressed(
    ui: &egui::Ui,
    tool: &ToolDefinition,
    out: &parts::SectionOutput,
    photo: Option<u64>,
    layout: Option<Placing>,
) -> Vec<Pressed> {
    if let Some(placing) = layout {
        moves(ui, tool.id, out, placing);
    }
    let photo_id = ui.make_persistent_id(("options photo", tool.id));
    let before = ui.data(|d| d.get_temp::<Option<u64>>(photo_id));
    ui.data_mut(|d| d.insert_temp(photo_id, photo));
    let replaced = before.is_some_and(|before| before != photo);
    let reset = match tool.reset {
        Reset::Tool | Reset::Own => Some(Pressed::Reset),
        Reset::Action(id) => crate::menus::chosen(id).map(Pressed::Run),
        Reset::None => None,
    };
    let mut pressed: Vec<Pressed> = (out.actions.iter())
        .filter_map(|action| match action {
            SectionAction::Toggle => Some(Pressed::Toggle),
            SectionAction::Tab(tab) => Some(Pressed::Tab(*tab)),
            SectionAction::Reset => reset.clone(),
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
        match crate::menus::chosen(id) {
            // The layout's, on this tool, whatever photo is open.
            Some(action) if actions::moves_section(action) => {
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
    /// The layout's actions to run, each on its tool's section.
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
/// it is: Alt+↑ and Alt+↓ on its focused header and screen readers' actions on it, each
/// asked of the shell ([`layout_asked`]), and its header named. Its
/// actions are those that can do something where it is: Move Tool Up and Move Tool Down
/// away from its list's ends, Pin Tool or Unpin Tool and Remove Tool, but Export's, in a
/// tab, Show Tool in Tab hidden.
fn moves(ui: &egui::Ui, tool: &'static str, out: &parts::SectionOutput, placing: Placing) {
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
                description: words.text(actions::section_words(*action, placing)),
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

/// The title of the tool or utility `id`, in `words`: a utility's `section-<id>`, a
/// processing tool's its own message.
pub fn title(words: &Translator, id: &str) -> String {
    match utility::utility(id) {
        Some(_) => words.text(&format!("section-{id}")),
        None => words.text(&messages::title(id)),
    }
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

/// The tools whose pickers the panel draws: those whose pick is built, each joining with
/// it (`docs/pickers.md`, The plan): Exposure's, White balance's, turned on from Settings,
/// Colour calibration's, on its readout row, Colour balance RGB's six quads, and AgX's
/// four quads and Auto tune levels' row. Until then a tool's quad, its picker rows'
/// buttons and its patches' input are not drawn, as a quad with nothing behind it is not,
/// and a preset option that turns its picker on is drawn disabled.
pub const PICKING: &[&str] = &[
    "exposure",
    "temperature",
    "channelmixerrgb",
    "colorbalancergb",
    "agx",
];

/// The colour pickers as a section draws them.
#[derive(Clone, Copy)]
pub struct Pickers<'a> {
    /// The tools whose pickers are drawn ([`PICKING`]).
    pub drawn: &'a [&'a str],
    /// The picker on, as the app shows it.
    pub on: Option<PickerRef>,
    /// Whether they can be pressed: the photo live and not open for viewing only.
    pub enabled: bool,
    /// Why not, where there is a reason to tell: the photo opening, or open for viewing
    /// only.
    pub why: Option<&'a str>,
    /// The tools' settings as the app keeps them: a setting kept there is drawn live,
    /// any other disabled at its default until what uses it is built.
    pub settings: &'a ToolSettings,
    /// What the tools' picks showed on the photo, for their patches.
    pub picked: &'a Picked,
    /// The photo open or opening, which a reference measured on it names as this photo.
    pub photo: Option<&'a std::path::Path>,
    /// Whether the photo at a path a reference keeps was found gone (decision 88).
    pub gone: &'a dyn Fn(&str) -> bool,
}

/// No photo found gone, as before any is asked after.
#[cfg(test)]
pub fn none_gone(_: &str) -> bool {
    false
}

/// No tool setting kept and nothing picked.
#[cfg(test)]
static NO_SETTINGS: ToolSettings = ToolSettings::new();
#[cfg(test)]
static NOTHING_PICKED: Picked = Picked::new();

#[cfg(test)]
impl Pickers<'static> {
    /// No tool's pickers drawn.
    pub const NONE: Self = Pickers {
        drawn: &[],
        on: None,
        enabled: true,
        why: None,
        settings: &NO_SETTINGS,
        picked: &NOTHING_PICKED,
        photo: None,
        gone: &none_gone,
    };

    /// The pickers of [`PICKING`]'s tools drawn, none on.
    pub const DRAWN: Self = Pickers {
        drawn: PICKING,
        ..Self::NONE
    };
}

/// Whether a collapsible group is open when settings have not kept it otherwise: closed,
/// as darktable's start (decision 29).
pub const GROUP_OPEN: bool = false;

/// The tab each tool's section shows, the first by default (`docs/gui.md`, A frame).
/// Whether a section is open is the shell's, which settings keep (`Shell::section_open`,
/// by the tool's id), else as the tool declares it at first
/// ([`apertrust_tools::ToolDefinition::open_at_first`]); the tab lasts for the run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panels {
    tabs: BTreeMap<&'static str, usize>,
}

impl Panels {
    pub fn tab(&self, tool: &str) -> usize {
        self.tabs.get(tool).copied().unwrap_or_default()
    }

    /// Applies a change of tab; the others are the app's.
    pub fn apply(&mut self, change: &Change) {
        if let Change::Tab { tool, tab } = *change {
            self.tabs.insert(tool, tab);
        }
    }
}

/// A change the app has sent the session and no values report includes yet, which the app
/// shows in its mirror until one does, so a slider never jumps back (decision 17).
#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    /// A control's new value, or a lossless view's coordinate's (`Command::SetControl`).
    Control {
        tool: &'static str,
        control: &'static str,
        value: ControlValue,
    },
    /// A control or a coordinate back to its default (`Command::ResetControl`).
    Reset {
        tool: &'static str,
        control: &'static str,
    },
    /// A control kept or released, its value as it is, or a coordinate's view's controls
    /// (`Command::Keep`).
    Keep {
        tool: &'static str,
        control: &'static str,
        kept: bool,
    },
    /// Every control of a tool back to its default (`Command::ResetTool`).
    ResetTool { tool: &'static str },
    /// A tool that is not always on turned on or off, its values kept (`Command::Enable`,
    /// decision 115).
    Enable { tool: &'static str, on: bool },
}

impl Pending {
    /// The tool it changes.
    pub fn tool(&self) -> &'static str {
        match *self {
            Pending::Control { tool, .. }
            | Pending::Reset { tool, .. }
            | Pending::Keep { tool, .. }
            | Pending::ResetTool { tool }
            | Pending::Enable { tool, .. } => tool,
        }
    }

    /// Shows the change in `state`, `tool`'s values as the app shows them, as the session
    /// will report it: a control set shows its value, kept, as the session keeps it, and
    /// one reset its default, released.
    ///
    /// A lossless view (decision 2) moves as the session's edit moves it, through the
    /// tool's pure `view` and `unview` on `image`. A coordinate set or reset writes
    /// `unview` of the view's coordinates as shown, that one replaced, into the view's
    /// controls, each kept, and leaves the other coordinates exactly as shown; a change
    /// that moves one of those controls to another value, through its own row or another
    /// view over it, shows the tool's `view` of the values shown, and so does a reset
    /// of one, which takes its value out of the edit. The coordinates shown stand in for
    /// the session's held ones (`edit::Held`): a report carries those it holds through a
    /// gesture, else its view of the stored values, and it holds them while the view's
    /// controls keep the values it wrote, which is when the coordinates shown stay here. What
    /// the session would refuse, a coordinate outside its range or a control `unview` puts
    /// outside its own, shows nothing, and so does a view the tool does not give, or
    /// whose `view` or `unview` panics: the tool's code never takes the UI thread down.
    ///
    /// Availability follows the values shown as the session's next report will (decision
    /// 30), through the tool's pure `available`, so a control another's value disables
    /// is drawn disabled at once, its value kept ([`follow_availability`]); and so does a
    /// number's range, through the tool's pure `range`, a value the moved range leaves
    /// outside shown clamped, as the session will store it (decision 30,
    /// [`follow_ranges`]).
    pub fn show(&self, tool: &dyn ProcessingTool, state: &mut ToolState, image: &ImageContext) {
        let definition = tool.definition();
        let before = values(state);
        match *self {
            Pending::Control {
                control, ref value, ..
            } => match definition.coordinate(control) {
                Some((view, at)) => {
                    if let Ok(value) = view.coordinates[at].check(value) {
                        set_coordinate(tool, state, view, at, value, image);
                        // Any write turns a tool that is off on (decisions 32 and 115).
                        (state.enabled, state.off) = (true, false);
                    }
                }
                None => {
                    if control_mut(state, control).is_some() {
                        (state.enabled, state.off) = (true, false);
                    }
                    if put(state, control, value.clone(), Some(Mark::Kept)) {
                        follow(tool, state, &[control], None, image);
                    }
                }
            },
            Pending::Reset { control, .. } => match definition.coordinate(control) {
                Some((view, at)) => reset_coordinate(tool, state, view, at, image),
                None => {
                    // A reset takes the control's value out of the edit, which ends every
                    // hold over it however the value shows.
                    let default = self::control(state, control).map(|c| c.default.clone());
                    if let Some(default) = default {
                        put(state, control, default, None);
                        follow(tool, state, &[control], None, image);
                    }
                }
            },
            Pending::Keep { control, kept, .. } => {
                // A view's marks are its controls'.
                let controls = definition
                    .coordinate(control)
                    .map_or(std::slice::from_ref(&control), |(view, _)| view.controls);
                for id in controls {
                    if let Some(shown) = control_mut(state, id) {
                        shown.mark = kept.then_some(Mark::Kept);
                    }
                }
            }
            Pending::ResetTool { .. } => {
                for shown in &mut state.controls {
                    shown.value = shown.default.clone();
                    shown.mark = None;
                }
                for shown in &mut state.views {
                    shown.value = shown.default;
                }
                // The reset turns a switched tool off and one on by default on (decisions
                // 32 and 115).
                (state.enabled, state.off) = (!definition.switched, definition.switched);
            }
            // On with the values it kept, or off keeping them: its controls stay as shown.
            Pending::Enable { on, .. } => {
                if !state.always_on {
                    (state.enabled, state.off) = (on, !on);
                }
            }
        }
        follow_ranges(tool, state, &before);
        coordinate_marks(definition, state);
        follow_availability(tool, state, &before, image);
        follow_warnings(tool, state, &before, image);
        state.edited = edited(state);
    }
}

/// Whether a control differs from its default for the photo, as the session reports it
/// (`ToolState::edited`, decision 115), the tool on or off.
pub fn edited(state: &ToolState) -> bool {
    state.controls.iter().any(|c| c.value != c.default)
}

/// Shows each number's range as the session will report it now that the values `state`
/// shows have moved from `before` (decision 30): first a number a moved range leaves
/// outside, clamped through the function the edit clamps with ([`check::clamp`]), kept, or
/// released at its default; then, where the tool's `range` answers otherwise for the
/// values shown than for `before`, the new range, held to the definition's
/// (`edit::range`). Every other range shows what the session reported. A tool whose
/// `range` panics leaves the values and ranges as reported, as `available` panicking does.
fn follow_ranges(tool: &dyn ProcessingTool, state: &mut ToolState, before: &Controls) {
    let after = values(state);
    if after == *before {
        return;
    }
    let Ok(writes) = catch_unwind(AssertUnwindSafe(|| check::clamp(tool, &after))) else {
        return;
    };
    for (id, value) in writes.iter() {
        let default = control(state, id).map(|shown| shown.default.clone());
        let mark = (default.as_ref() != Some(value)).then_some(Mark::Kept);
        put(state, id, value.clone(), mark);
    }
    let after = values(state);
    for found in tool.definition().controls {
        let id = found.id;
        let moved = catch_unwind(AssertUnwindSafe(|| {
            tool.range(id, &after) != tool.range(id, before)
        }));
        if matches!(moved, Ok(true))
            && let Some(shown) = control_mut(state, id)
        {
            shown.range = apertrust_engine::edit::range(tool, id, &after).map(|(range, _)| range);
        }
    }
}

/// Every control's value as `state` shows it: what the tool's pure functions read.
fn values(state: &ToolState) -> Controls {
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    values
}

/// Shows each control's availability, and each action's at a row's end, as the session
/// will report it now that the values `state` shows have moved from `before`: where the
/// tool's `available` answers otherwise for them than for `before`, the control or the
/// action shows the new answer, never available for one not ported; every other control shows what the session
/// reported, on the same image context (`PhotoState::image`, the session's `Photo`'s). A
/// tool whose `available` panics leaves every control as reported, as `view` and
/// `unview` panicking leave the values. Either way a choice whose photo lists only the
/// option it now shows, by the options the session reported, is unavailable, as the
/// session will report it (decision 30).
fn follow_availability(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    before: &Controls,
    image: &ImageContext,
) {
    let after = values(state);
    if after == *before {
        return;
    }
    let controls = tool.definition().controls;
    let moved = catch_unwind(AssertUnwindSafe(|| {
        let moved = controls.iter().filter_map(|control| {
            let now = tool.available(control.id, &after, image);
            (now != tool.available(control.id, before, image))
                .then_some((control.id, now && !control.unported))
        });
        moved.collect::<Vec<_>>()
    }));
    if let Ok(moved) = moved {
        for (id, available) in moved {
            if let Some(shown) = control_mut(state, id) {
                shown.available = available;
            }
        }
    }
    // An action at a row's end, or a menu's, follows the same rule by its id (decision 107).
    let ids = tool.definition().action_ids();
    let moved = catch_unwind(AssertUnwindSafe(|| {
        let moved = ids.iter().filter_map(|&(id, unported)| {
            let now = tool.available(id, &after, image);
            (now != tool.available(id, before, image)).then_some((id, now && !unported))
        });
        moved.collect::<Vec<_>>()
    }));
    if let Ok(moved) = moved {
        for (id, available) in moved {
            if let Some(shown) = state.actions.iter_mut().find(|shown| shown.id == id) {
                shown.available = available;
            }
        }
    }
    for control in controls {
        if let Some(shown) = control_mut(state, control.id)
            && check::lists_only(control, &shown.options, &shown.value)
        {
            shown.available = false;
        }
    }
}

/// Shows each warning at a slider's end as the session will report it now that the values
/// `state` shows have moved from `before` (decision 107): where the tool's `warning` check
/// answers otherwise for them than for `before`, the new answer; every other warning as
/// the session reported it. A tool whose check panics leaves them as reported.
fn follow_warnings(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    before: &Controls,
    image: &ImageContext,
) {
    let after = values(state);
    if after == *before {
        return;
    }
    let ids = tool.definition().warnings();
    let moved = catch_unwind(AssertUnwindSafe(|| {
        let moved = ids.iter().filter_map(|&id| {
            let now = tool.warning(id, &after, image);
            (now != tool.warning(id, before, image)).then_some((id, now))
        });
        moved.collect::<Vec<_>>()
    }));
    if let Ok(moved) = moved {
        for (id, on) in moved {
            if let Some(shown) = state.warnings.iter_mut().find(|shown| shown.id == id) {
                shown.on = on;
            }
        }
    }
}

fn control_mut<'s>(state: &'s mut ToolState, id: &str) -> Option<&'s mut ControlState> {
    state
        .controls
        .iter_mut()
        .find(|control| control.control == id)
}

/// Shows `value` and `mark` for the control `id`; whether its value moved.
fn put(state: &mut ToolState, id: &str, value: ControlValue, mark: Option<Mark>) -> bool {
    let Some(shown) = control_mut(state, id) else {
        return false;
    };
    shown.mark = mark;
    let moved = shown.value != value;
    shown.value = value;
    moved
}

/// What `of` reads of each of the view's coordinates as shown, in the view's order; `None`
/// where the session reports none, as for a view the tool failed to give.
fn coordinates(
    state: &ToolState,
    view: &View,
    of: fn(&CoordinateState) -> f32,
) -> Option<Vec<f32>> {
    view.coordinates
        .iter()
        .map(|coordinate| {
            state
                .views
                .iter()
                .find(|shown| shown.view == view.id && shown.coordinate == coordinate.id)
                .map(of)
        })
        .collect()
}

/// Shows `values` as the view's coordinates.
fn show_coordinates(state: &mut ToolState, view: &View, values: &[f32]) {
    for (coordinate, &value) in view.coordinates.iter().zip(values) {
        let shown = state
            .views
            .iter_mut()
            .find(|shown| shown.view == view.id && shown.coordinate == coordinate.id);
        if let Some(shown) = shown {
            shown.value = value;
        }
    }
}

/// The view's coordinate `at` set to `value`, in its range, the others held as shown.
fn set_coordinate(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    view: &View,
    at: usize,
    value: f32,
    image: &ImageContext,
) {
    let Some(mut shown) = coordinates(state, view, |c| c.value) else {
        return;
    };
    if shown[at] == value {
        // As a control set to the value it has: kept, its values as they are.
        for id in view.controls {
            if let Some(control) = control_mut(state, id) {
                control.mark = Some(Mark::Kept);
            }
        }
        return;
    }
    shown[at] = value;
    write(tool, state, view, &shown, image);
}

/// The view's coordinate `at` back to its default, the others held as shown; once every
/// coordinate is at its default, the view's controls are back at theirs, released.
fn reset_coordinate(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    view: &View,
    at: usize,
    image: &ImageContext,
) {
    let shown = coordinates(state, view, |c| c.value);
    let (Some(mut shown), Some(defaults)) = (shown, coordinates(state, view, |c| c.default)) else {
        return;
    };
    let unchanged = shown[at] == defaults[at];
    shown[at] = defaults[at];
    if shown == defaults {
        for id in view.controls {
            if let Some(control) = control_mut(state, id) {
                control.value = control.default.clone();
                control.mark = None;
            }
        }
        show_coordinates(state, view, &defaults);
        // Their values are out of the edit, which ends every other view's hold over them.
        follow(tool, state, view.controls, Some(view.id), image);
    } else if !unchanged {
        write(tool, state, view, &shown, image);
    }
}

/// Shows the tool's `unview` of `values` in the view's controls, each kept, and `values`
/// as its coordinates, once each control can take what it is given; nothing where one
/// cannot, as the session refuses it. Every other view over a control whose value moved
/// shows the tool's view of the values, as the session's next report will, since the
/// change ends that view's hold.
fn write(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    view: &View,
    values: &[f32],
    image: &ImageContext,
) {
    let definition = tool.definition();
    // A tool's code may panic, as the session guards against: nothing shows, as the
    // session refuses the change, and the UI thread goes on.
    let given = catch_unwind(AssertUnwindSafe(|| tool.unview(view.id, values, image)));
    let Ok(Some(given)) = given else {
        return;
    };
    let mut wrote = Vec::with_capacity(view.controls.len());
    for &id in view.controls {
        match (definition.control(id), given.get(id)) {
            // Also refuses NaN and infinities, which no range contains.
            (Some(control), Some(value)) if control.check(value).is_ok() => {
                wrote.push(value.clone());
            }
            _ => return,
        }
    }
    let mut moved = Vec::with_capacity(view.controls.len());
    for (&id, value) in view.controls.iter().zip(wrote) {
        if put(state, id, value, Some(Mark::Kept)) {
            moved.push(id);
        }
    }
    show_coordinates(state, view, values);
    follow(tool, state, &moved, Some(view.id), image);
}

/// Each view covering one of `moved`, controls whose values have just moved or been reset,
/// but the view `except` they were written through, shows the tool's view of the values
/// shown, as the session reports once such a change has ended the view's hold. A view the
/// report leaves out, as one whose tool failed, is left as it is, its tool not called;
/// so is one the tool does not give, or whose `view` panics.
fn follow(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    moved: &[&'static str],
    except: Option<&str>,
    image: &ImageContext,
) {
    let views: Vec<&View> = tool
        .definition()
        .views
        .iter()
        .filter(|view| Some(view.id) != except)
        .filter(|view| view.controls.iter().any(|id| moved.contains(id)))
        .filter(|view| coordinates(state, view, |c| c.value).is_some())
        .collect();
    if views.is_empty() {
        return;
    }
    let values = values(state);
    for view in views {
        // A panic, as in `write`, leaves the coordinates reported.
        let viewed = catch_unwind(AssertUnwindSafe(|| tool.view(view.id, &values, image)));
        if let Ok(Some(viewed)) = viewed
            && viewed.len() == view.coordinates.len()
        {
            show_coordinates(state, view, &viewed);
        }
    }
}

/// Shows each coordinate with the mark its view's controls share, `None` where they
/// differ, as the session reports it.
fn coordinate_marks(definition: &ProcessingDefinition, state: &mut ToolState) {
    let marks: Vec<Option<Mark>> = state
        .views
        .iter()
        .map(|shown| {
            let controls = definition
                .view(shown.view)
                .map_or(&[][..], |view| view.controls);
            let mut marks = controls
                .iter()
                .map(|id| control(state, id).and_then(|c| c.mark));
            let first = marks.next().flatten();
            first.filter(|_| marks.all(|mark| mark == first))
        })
        .collect();
    for (shown, mark) in state.views.iter_mut().zip(marks) {
        shown.mark = mark;
    }
}

/// The curve a band graph draws through the bands from `start` EV to +0 EV, sampled: the
/// tool's curve for `values`, `None` where it says no curve fits them, and an error
/// where its code panicked. A switched tool that is off, not `enabled`, corrects
/// nothing, so its curve is drawn flat (decision 32); on, it is the curve the operation
/// renders, darktable's ripple at the defaults.
fn equalizer_curve(
    tool: &dyn ProcessingTool,
    enabled: bool,
    first: &str,
    values: &Controls,
    start: f32,
) -> std::thread::Result<Option<Vec<f32>>> {
    catch_unwind(AssertUnwindSafe(|| {
        if !enabled {
            return Some(vec![0.0; EQUALIZER_SAMPLES]);
        }
        let curve = tool.curve(first, values)?;
        Some(
            (0..EQUALIZER_SAMPLES)
                .map(|k| curve(start * (1.0 - k as f32 / (EQUALIZER_SAMPLES - 1) as f32)))
                .collect::<Vec<f32>>(),
        )
    }))
}

/// Draws `tool`'s section from its definition, with the values `state` mirrors, its header
/// as `head` has it ([`header`]), each of its collapsible groups open as `groups` says by
/// the group's id, its rocker at its header's start ([`rocker`]). Its rocker takes no click
/// and its reset is drawn disabled unless `editable`, as on a photo open for viewing only,
/// whose controls the session reports unavailable, and its reset unless the tool holds the
/// person's changes (`ToolState::edited`, decision 115). While
/// `opening` holds the tooltip of a photo opening, read-only until it is live (decision
/// 77), hovering its rows says why. Its colour pickers are drawn as `pickers` says. Its
/// presets button opens the pull-down of `head.presets`, the folder read as it opens, while
/// `editable`, and is drawn disabled otherwise. Returns what the user did.
#[expect(
    clippy::too_many_arguments,
    reason = "the app's own state for the section, each part apart"
)]
pub fn section(
    ui: &mut egui::Ui,
    tool: &dyn ProcessingTool,
    state: &ToolState,
    head: Head,
    panels: &Panels,
    groups: &dyn Fn(&str) -> bool,
    editable: bool,
    opening: Option<&str>,
    pickers: &Pickers,
) -> Vec<Change> {
    let definition = tool.definition();
    let id = definition.tool.id;
    let words = translator(ui.ctx());
    let title = words.text(&messages::title(id));
    let tabs: Vec<String> = definition
        .tool
        .tabs
        .iter()
        .filter_map(|tab| tab.id)
        .map(|tab| words.text(&messages::tab(id, tab)))
        .collect();
    let tabs: Vec<&str> = tabs.iter().map(String::as_str).collect();
    let selected = panels
        .tab(id)
        .min(definition.tool.tabs.len().saturating_sub(1));
    let later: Vec<usize> = (0..definition.tool.tabs.len())
        .filter(|&i| definition.tool.tabs[i].rows.is_empty())
        .collect();
    let later_tip = words.text("section-tab-later");

    // ↺ only while the tool holds the person's changes, on or off (decision 115): never on
    // one at its defaults, which its rocker turns off, on one on by default turned off at
    // its defaults, which its rocker turns on, nor on an untouched always-on tool.
    let resettable = state.edited;
    let about = about(&words, id, definition.facts.as_ref());
    let (photo, layout) = (head.photo, head.layout);
    let reset = editable && resettable;
    let presets = head.presets.clone().filter(|_| editable);
    let applied = Applied::of(state);
    let mut args = Args::new();
    args.set("section", title.as_str());
    let rocker_name = words.text_with("section-rocker", Some(&args));
    let rocker = rocker(applied, &rocker_name).enabled(editable);
    // The rocker says whether the tool is applied; the header says it only where the
    // rocker is no button, an always-on tool the photo does not run.
    let mut section = header(&definition.tool, &title, "", "", reset, Some(about), head)
        .slot(Slot::Rocker(rocker))
        .not_applied(applied == Applied::Unapplied);
    if let Some(menu) = presets {
        let words = std::sync::Arc::clone(&words);
        section = section.presets(true).presets_menu(move || {
            let listed = crate::presets::read(&menu.folder, tool);
            crate::presets::entries(tool, state, &listed, &menu, &words)
        });
    }
    if tabs.len() > 1 {
        section = section
            .tabs(&tabs, selected)
            .disabled_tabs(&later, &later_tip);
    }
    let mut changes = Vec::new();
    let page = Page {
        words: &words,
        tool,
        state,
        editable,
        groups,
        pickers,
        controls: Default::default(),
    };
    let out = section.show(ui, |ui| {
        // While the photo opens, the tip over each row of controls on the edit, where they
        // were drawn last frame, asked before theirs: egui shows one tooltip a layer, the
        // first asked, so hovering a disabled control says why rather than what it does,
        // and the rows that stay usable keep their own. Screen readers hear it as each
        // row's description.
        let rows_id = ui.scope_id().with("opening rows");
        let drawn = ui
            .ctx()
            .data(|data| data.get_temp::<Vec<egui::Rect>>(rows_id));
        if let (Some(tip), Some(drawn)) = (opening, drawn) {
            for (i, rect) in drawn.into_iter().enumerate() {
                let id = rows_id.with(i);
                let row = ui.interact(rect, id, egui::Sense::hover());
                ui.ctx().accesskit_node_builder(id, |node| {
                    node.set_role(egui::accesskit::Role::Group);
                    node.set_description(tip.to_owned());
                });
                row.on_hover_text_at_pointer(tip);
            }
        }
        self::page(ui, &page, selected, &mut changes);
        let rows = page.controls.take();
        ui.ctx().data_mut(|data| data.insert_temp(rows_id, rows));
    });
    applied.say(ui.ctx(), &out, &words);
    if out.actions.contains(&SectionAction::Rocker) {
        changes.push(Change::Enable {
            tool: id,
            on: !state.enabled,
        });
    }
    for pressed in pressed(ui, &definition.tool, &out, photo, layout) {
        changes.push(match pressed {
            Pressed::Toggle => Change::Toggle {
                tool: id,
                shift: crate::history::shift_clicked(ui),
            },
            Pressed::Tab(tab) => Change::Tab { tool: id, tab },
            Pressed::Reset => Change::ResetTool { tool: id },
            Pressed::Run(action) => Change::Run(action),
            Pressed::Preset(chosen) => match crate::presets::Item::of(&chosen) {
                Some(item) => Change::Preset { tool: id, item },
                None => continue,
            },
            // A processing tool's ⋯ holds its declared items alone.
            Pressed::Own(_) => continue,
        });
    }
    changes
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
    fn say(self, ctx: &egui::Context, out: &parts::SectionOutput, words: &Translator) {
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
/// always-on tool, and Off, no button, for one the photo does not run.
pub fn rocker(applied: Applied, name: &str) -> Rocker<'_> {
    Rocker::new(applied.form(), name).button(applied.button())
}

/// What the header's tooltip of the tool or utility `id` says (`docs/gui.md`, The header's
/// tooltip), in `words`: its sentence; for a utility ([`apertrust_tools::utility::UTILITIES`]),
/// that it edits nothing and what it measures; for a tool with darktable's `facts`, its
/// kind and what it works on in plain words and darktable's lines word for word; for a tool
/// that is not darktable's, its sentence alone.
pub fn about(words: &Translator, id: &str, facts: Option<&Facts>) -> parts::About {
    let description = words.text(&messages::description(id));
    if let Some(utility) = utility::utility(id) {
        // A utility's own Kind line where its words hold one, as the Metadata tool's, which
        // writes the photos' metadata (decision 110); else that it edits nothing.
        let own = format!("tool-{id}-kind");
        let kind = if words.has(&own) {
            words.text(&own)
        } else {
            words.text(about::Kind::EditsNothing.message())
        };
        return parts::About {
            description,
            kind: Some(kind),
            place: utility
                .measures
                .map(|place| parts::Place::Measures(words.text(place.message()))),
            facts: None,
        };
    }
    let Some(facts) = facts else {
        return parts::About {
            description,
            ..Default::default()
        };
    };
    parts::About {
        description,
        kind: Some(words.text(facts.kind().message())),
        place: facts
            .works_on()
            .map(|place| parts::Place::WorksOn(words.text(place.message()))),
        facts: Some(
            [facts.input, facts.process, facts.output].map(|fact| words.text(&fact.message())),
        ),
    }
}

fn control<'s>(state: &'s ToolState, id: &str) -> Option<&'s ControlState> {
    state.controls.iter().find(|control| control.control == id)
}

/// What the one page drawer ([`page`]) asks of a tool's page (decision 93; `docs/gui.md`,
/// One tool model): a processing tool's ([`section`]) or a utility's
/// ([`crate::utility::section`]). The drawer draws the rows any tool may hold itself,
/// labels, collapsible groups, rows following a value, settings and actions; its kind
/// draws the rest ([`Rows::own`]): a processing tool's controls, pickers and computed
/// values, and every custom row, a utility's by its `UtilityTool::body`.
pub trait Rows {
    fn words(&self) -> &Translator;

    fn definition(&self) -> &ToolDefinition;

    /// Whether its collapsible group `group` is open, as the app keeps it.
    fn group_open(&self, group: &str) -> bool;

    /// The tools' settings, as the app keeps them (decision 29).
    fn settings(&self) -> &ToolSettings;

    /// Whether a picker's words follow its setting `setting` (decision 88).
    fn words_by(&self, _setting: &str) -> bool {
        false
    }

    /// Whether the photo hides `row` (decision 88).
    fn hidden(&self, _row: &Row) -> bool {
        false
    }

    /// How many controls `rows` show now, those inside them included, are off their
    /// defaults for the photo: a collapsible group's "N set".
    fn set_in(&self, _rows: &[Row]) -> usize {
        0
    }

    /// Whether rows following its control `control` show: whether its value is one of
    /// `is` (`Row::When`).
    fn follows(&self, _control: &str, _is: &[&str]) -> bool {
        false
    }

    /// Keeps `rect`, where a row of controls on the edit was drawn, which a photo opening
    /// says over (decision 77).
    fn on_edit(&self, _rect: egui::Rect) {}

    /// Where its slider and choice rows take the scroll wheel: under the pointer, as a
    /// tool's, unless a utility says otherwise, as Export's only while focused (decision
    /// 90; `docs/gui.md`, The scroll wheel over a row).
    fn wheel(&self) -> Wheel {
        Wheel::Pointer
    }

    /// Draws `row`, one of the rows its kind draws.
    fn own(&self, ui: &mut egui::Ui, row: &Row, changes: &mut Vec<Change>);

    /// Draws `facts`, a run of a utility's facts the page shows together, as one list
    /// (decision 110); a processing tool has none.
    fn facts(&self, _ui: &mut egui::Ui, _facts: &[&Fact], _changes: &mut Vec<Change>) {}

    /// The tooltip of its group `id`'s title, where it gives one, as the Metadata tool's
    /// name the standard each group follows (decision 110).
    fn group_tip(&self, _id: &str) -> Option<String> {
        None
    }

    /// The warning button at the end of its group `id`'s title row, where a problem covers
    /// the whole group, as the Metadata tool's view-only photos among those selected
    /// (decision 110): its name and its menu.
    fn group_warning(&self, _id: &str) -> Option<(String, Vec<popup::Entry>)> {
        None
    }

    /// The item `chosen` in the menu of its group `id`'s warning button.
    fn group_warned(&self, _id: &str, _chosen: &str) {}

    /// Why its collapsible group `id`, rows and all, is drawn disabled and closed, where
    /// what it holds is not built yet, as Export's Metadata group.
    fn group_later(&self, _id: &str) -> Option<String> {
        None
    }

    /// What its collapsible group `id` says after its title while closed, where it says
    /// something, as the Import tool's Source says "Card: EOS_DIGITAL".
    fn group_summary(&self, _id: &str) -> Option<String> {
        None
    }

    /// The title of its group `id` of the kind `kind`: the one its id and kind imply,
    /// unless a utility declares its own (decision 93).
    fn title(&self, id: &str, kind: GroupKind) -> String {
        let tool = self.definition().id;
        self.words().text(&messages::group_title(tool, id, kind))
    }

    /// The value its setting row `row` shows, and whether it can be changed: the tools'
    /// settings as the app keeps them, one `--conf` gives keeping its value for the run,
    /// its row disabled as the Settings dialog draws an overridden row (decision 43); none
    /// for a setting not kept yet, drawn disabled at its default.
    fn setting(&self, row: &SettingRow) -> Option<(ControlValue, bool)> {
        tool_setting(self.settings(), self.definition().id, row)
    }

    /// The options of its choice setting `row` that cannot be chosen now, by index, and
    /// why: a utility's, as Export's Overwrite where the platform cannot ask first
    /// (decision 93).
    fn disabled(&self, _row: &SettingRow) -> Option<(Vec<usize>, String)> {
        None
    }

    /// What `row`'s tooltip says now in place of its promise, and its description: a
    /// utility's, as Export's Set size from the session's preview (decision 93).
    fn tip(&self, _row: &Row) -> Option<String> {
        None
    }

    /// The note under `row`, as a utility gives the problem that stops its work under the
    /// row it is about (decision 93).
    fn note(&self, _row: &Row) -> Option<Note> {
        None
    }

    /// The fix of the note under `row` was pressed.
    fn fixed(&self, _row: &Row) {}
}

/// `tool`'s setting row `row` as `settings` keep it, and whether it can be changed: one
/// `--conf` gives keeps its value for the run, its row disabled ([`Rows::setting`]).
pub(crate) fn tool_setting(
    settings: &ToolSettings,
    tool: &str,
    row: &SettingRow,
) -> Option<(ControlValue, bool)> {
    let kept = settings.get(tool, row.id)?;
    Some((kept.clone(), !settings.overridden(tool, row.id)))
}

/// A note under a row, which a utility gives (decision 93): a problem that stops its
/// work, in `error`, the one line a row keeps, and the button of the fix it offers, by its
/// words, where it offers one, as Export's "Use $(FILE_NAME)" under its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub fix: Option<String>,
}

/// The one page drawer (decision 93): draws the page of `rows`' tool, the rows before its
/// tabs', its tab `tab`'s, then those after, every tool's alike, one container, the tool's
/// body. Returns what the user did in `changes`.
pub fn page(ui: &mut egui::Ui, rows: &dyn Rows, tab: usize, changes: &mut Vec<Change>) {
    let definition = rows.definition();
    let tab = definition.tabs.get(tab).map_or(&[][..], |tab| tab.rows);
    let top = ui.cursor().top();
    for list in [definition.before, tab, definition.after] {
        draw_list(ui, rows, list, top, changes);
    }
}

/// Draws `list`, the rows of one container, a group's, from where `ui` is now.
fn draw_rows(ui: &mut egui::Ui, rows: &dyn Rows, list: &[Row], changes: &mut Vec<Change>) {
    let top = ui.cursor().top();
    draw_list(ui, rows, list, top, changes);
}

/// Draws `list`'s rows in its container, whose first row starts at `top`: each run of
/// facts the page shows together as one list ([`Rows::facts`], decision 110), every other
/// row by itself.
fn draw_list(
    ui: &mut egui::Ui,
    rows: &dyn Rows,
    list: &[Row],
    top: f32,
    changes: &mut Vec<Change>,
) {
    let mut at = 0;
    while at < list.len() {
        let run: Vec<&Fact> = list[at..]
            .iter()
            .map_while(|row| match row {
                Row::Fact(fact) => Some(fact),
                _ => None,
            })
            .collect();
        if run.is_empty() {
            draw_row(ui, rows, &list[at], top, changes);
            at += 1;
            continue;
        }
        at += run.len();
        let shown: Vec<&Fact> = (run.into_iter())
            .filter(|fact| !rows.hidden(&Row::Fact(**fact)))
            .collect();
        if !shown.is_empty() {
            rows.facts(ui, &shown, changes);
        }
    }
}

/// What a processing tool's rows are drawn from: the words, the tool, the values the
/// mirror shows, and whether each collapsible group is open, by its id.
struct Page<'a> {
    words: &'a Translator,
    tool: &'a dyn ProcessingTool,
    state: &'a ToolState,
    /// Whether the photo takes edits, which its actions need.
    editable: bool,
    groups: &'a dyn Fn(&str) -> bool,
    pickers: &'a Pickers<'a>,
    /// Where each row of controls on the edit was drawn, which a photo opening says over
    /// (decision 77): not a group's header, a tool's setting nor the guides, which stay
    /// usable and keep their own tips.
    controls: std::cell::RefCell<Vec<egui::Rect>>,
}

impl Page<'_> {
    /// The controls `rows` show now, each once, into `into`.
    fn shown(&self, rows: &[Row], into: &mut Vec<&'static str>) {
        for row in rows {
            if let Row::When { control, is, .. } = row
                && !self.follows(control, is)
            {
                continue;
            }
            if let Row::WhenSetting { setting, is, .. } = row
                && !follows_setting(self, setting, is)
            {
                continue;
            }
            if self.hidden(row) {
                continue;
            }
            for &id in row.controls() {
                if !into.contains(&id) {
                    into.push(id);
                }
            }
            self.shown(row.rows(), into);
        }
    }
}

impl Rows for Page<'_> {
    fn words(&self) -> &Translator {
        self.words
    }

    fn definition(&self) -> &ToolDefinition {
        &self.tool.definition().tool
    }

    fn group_open(&self, group: &str) -> bool {
        (self.groups)(group)
    }

    fn settings(&self) -> &ToolSettings {
        self.pickers.settings
    }

    /// Its title, with "(active)" after it while the tool says its settings, as the app
    /// keeps them, make what the group holds act (`ProcessingTool::group_active`), as
    /// darktable's "area colour mapping (active)".
    fn title(&self, id: &str, kind: GroupKind) -> String {
        let tool = self.tool.definition().tool.id;
        let title = self.words.text(&messages::group_title(tool, id, kind));
        let settings = self.pickers.settings.of(tool);
        let active = kind == GroupKind::Collapsible
            && catch_unwind(AssertUnwindSafe(|| self.tool.group_active(id, &settings)))
                .unwrap_or(false);
        if !active {
            return title;
        }
        let mut args = Args::new();
        args.set("group", title);
        self.words.text_with(messages::GROUP_ACTIVE, Some(&args))
    }

    fn words_by(&self, setting: &str) -> bool {
        (self.tool.definition().pickers.iter()).any(|picker| picker.words_by == Some(setting))
    }

    /// Whether the photo hides `row` (decision 88): it names controls, and the mirror
    /// reports every one of them hidden on this photo (`ControlState::visible`).
    fn hidden(&self, row: &Row) -> bool {
        let controls = row.controls();
        !controls.is_empty()
            && controls
                .iter()
                .all(|id| control(self.state, id).is_some_and(|shown| !shown.visible))
    }

    fn set_in(&self, rows: &[Row]) -> usize {
        let mut shown = Vec::new();
        self.shown(rows, &mut shown);
        shown
            .into_iter()
            .filter(|id| control(self.state, id).is_some_and(|c| c.value != c.default))
            .count()
    }

    /// Whether its value in the mirror is one of `is`.
    fn follows(&self, control: &str, is: &[&str]) -> bool {
        let found = self.tool.definition().control(control);
        match (found, self::control(self.state, control)) {
            (Some(found), Some(shown)) => found.is_one_of(&shown.value, is),
            _ => false,
        }
    }

    fn on_edit(&self, rect: egui::Rect) {
        self.controls.borrow_mut().push(rect);
    }

    fn own(&self, ui: &mut egui::Ui, row: &Row, changes: &mut Vec<Change>) {
        let (words, tool, state) = (self.words, self.tool, self.state);
        let definition = tool.definition();
        match row {
            Row::Slider(slider) => slider_row(ui, self, slider, changes),
            Row::Choice { control, style, .. } => {
                choice_row(ui, words, definition, control, *style, state, changes);
            }
            Row::Toggle { control, end } => toggle_row(ui, self, control, end, changes),
            Row::Custom {
                widget: Widget::Curve,
                controls: [points, ..],
            } => curve_row(ui, words, tool, points, state, changes),
            Row::Custom {
                widget: Widget::Equalizer,
                controls,
            } => equalizer_row(ui, words, tool, controls, state, changes),
            Row::Custom {
                widget: Widget::HueCurve,
                controls,
            } => hue_curve_row(ui, words, tool, controls, state, self.wheel(), changes),
            // The closed registry's other painted widgets (the colour wheels, the
            // swatches) join the renderer with the first tool that uses each.
            Row::Custom { .. } => {}
            // A list whatever its style: `ProcessingDefinition::check` refuses segments,
            // which cannot draw Custom or an option disabled yet.
            Row::Preset { preset, .. } => preset_row(ui, self, preset, changes),
            Row::Patches { picker, target } => patches_row(ui, self, picker, target),
            Row::Computed(computed) => {
                computed_row(ui, words, definition.tool.id, computed, state);
            }
            Row::Reference {
                picker,
                lightness,
                photo,
            } => reference_row(ui, self, picker, lightness, photo, changes),
            Row::LastPick { picker } => last_pick_row(ui, self, picker),
            // The three shapes the rows before decision 107 drew keep their own drawing,
            // and so their pixels: icon actions that run after a control, each allowed by
            // the tool's rule, as the button row draws them with the control's
            // availability; one text action alone, drawn at the line's start; or pickers
            // after no start, a label or a readout. Every other line is a line row.
            Row::Line {
                start: LineStart::Control(control),
                readout: None,
                end,
            } if end.iter().all(runs_with_icon)
                && end
                    .iter()
                    .filter_map(End::action)
                    .all(|a| self.allowed(a.id)) =>
            {
                let buttons: Vec<(&'static str, ButtonIcon)> = (end.iter())
                    .filter_map(|item| match item {
                        End::Action(ActionEnd {
                            id,
                            face: Face::Icon(icon),
                            ..
                        }) => Some((*id, *icon)),
                        _ => None,
                    })
                    .collect();
                buttons_row(ui, words, definition, control, &buttons, state, changes);
            }
            Row::Line {
                start: LineStart::None,
                readout: None,
                end:
                    [
                        End::Action(
                            action @ ActionEnd {
                                face: Face::Text, ..
                            },
                        ),
                    ],
            } => action_row(ui, self, action, changes),
            Row::Line {
                start: start @ (LineStart::None | LineStart::Label(_)),
                readout,
                end,
            } if end.iter().all(|item| item.picker().is_some()) => {
                let label = match start {
                    LineStart::Label(id) => Some(*id),
                    _ => None,
                };
                let pickers: Vec<&'static str> = end.iter().filter_map(End::picker).collect();
                pickers_row(ui, self, label, readout.as_ref(), &pickers, changes);
            }
            Row::Line {
                start,
                readout,
                end,
            } => line_row(ui, self, start, readout.as_ref(), end, changes),
            Row::Guides => guides_row(ui, words),
            // The page drawer's own.
            Row::Group(_)
            | Row::When { .. }
            | Row::WhenSetting { .. }
            | Row::Setting(_)
            | Row::Fields(_)
            | Row::Fact(_)
            | Row::Field(_) => {}
        }
    }
}

/// Whether rows following the setting `setting` of `rows`' tool show: whether the option
/// it holds, as the page shows it ([`Rows::setting`]), else its default, is one of `is`
/// (`Row::WhenSetting`).
pub(crate) fn follows_setting(rows: &dyn Rows, setting: &str, is: &[&str]) -> bool {
    let definition = rows.definition();
    let Some(row) = definition.setting(setting) else {
        return false;
    };
    let ControlKind::Choice { options, .. } = row.kind else {
        return false;
    };
    let kept = rows.setting(row).map(|(value, _)| value);
    match kept.unwrap_or_else(|| row.default()) {
        ControlValue::Choice(at) => options
            .get(at as usize)
            .is_some_and(|option| is.contains(option)),
        _ => false,
    }
}

/// Draws `row` of the container whose rows start at `top`: a group with nothing drawn
/// above it there is its first row (decision 100), whatever rows before it the photo hides
/// or a mode leaves out.
fn draw_row(ui: &mut egui::Ui, rows: &dyn Rows, row: &Row, top: f32, changes: &mut Vec<Change>) {
    // A row the photo gives nothing to do is not drawn, and screen readers find no node
    // for it (decision 88).
    if rows.hidden(row) {
        return;
    }
    // Where a row of controls on the edit is drawn, for a photo opening's tip: a line only
    // with a control at its start.
    let on_edit = !matches!(
        row,
        Row::Group(_)
            | Row::When { .. }
            | Row::WhenSetting { .. }
            | Row::Setting(_)
            | Row::Fields(_)
            | Row::Line {
                start: LineStart::None | LineStart::Label(_),
                ..
            }
            | Row::Patches { .. }
            | Row::Computed(_)
            | Row::Reference { .. }
            | Row::LastPick { .. }
            | Row::Guides
            | Row::Field(_)
    );
    let start = ui.cursor().top();
    draw_kind(ui, rows, row, top, changes);
    if on_edit {
        let bottom = ui.min_rect().bottom().max(start);
        rows.on_edit(egui::Rect::from_x_y_ranges(
            ui.max_rect().x_range(),
            start..=bottom,
        ));
    }
    if let Some(note) = rows.note(row) {
        note_row(ui, rows, row, &note);
    }
}

/// The note under `row` (decision 93): its text in `error`, in the small text, wrapped,
/// and the button of its fix, which tells the page when it is pressed.
fn note_row(ui: &mut egui::Ui, rows: &dyn Rows, row: &Row, note: &Note) {
    let t = apertrust_ui::theme(ui.ctx());
    let text = egui::RichText::new(&note.text)
        .size(t.text.small)
        .color(t.colors.error);
    ui.add(egui::Label::new(text).wrap());
    if let Some(fix) = &note.fix
        && parts::Button::new(fix).show(ui).clicked()
    {
        rows.fixed(row);
    }
}

/// Draws `row` of the container whose rows start at `top`: the rows any tool may hold
/// here, the others by `rows`' kind. A mode's rows are its container's.
fn draw_kind(ui: &mut egui::Ui, rows: &dyn Rows, row: &Row, top: f32, changes: &mut Vec<Change>) {
    match row {
        Row::Group(group) => {
            // Nothing drawn in its container yet: its first row.
            let first = ui.cursor().top() <= top;
            group_row(ui, rows, group, first, changes);
        }
        Row::When {
            control,
            is,
            rows: inside,
        } => {
            if rows.follows(control, is) {
                for row in *inside {
                    draw_row(ui, rows, row, top, changes);
                }
            }
        }
        Row::WhenSetting {
            setting,
            is,
            rows: inside,
        } => {
            if follows_setting(rows, setting, is) {
                for row in *inside {
                    draw_row(ui, rows, row, top, changes);
                }
            }
        }
        Row::Setting(setting) => setting_row(ui, rows, setting, changes),
        Row::Fields(fields) => fields_row(ui, rows, fields, changes),
        _ => rows.own(ui, row, changes),
    }
}

/// A control's line of darktable's buttons, orientation's transform: the control's label,
/// a double-click resetting it, and its icon actions, by id and icon, each run on the
/// values shown.
fn buttons_row(
    ui: &mut egui::Ui,
    words: &Translator,
    definition: &ProcessingDefinition,
    id: &'static str,
    buttons: &[(&'static str, ButtonIcon)],
    state: &ToolState,
    changes: &mut Vec<Change>,
) {
    let tool = definition.tool.id;
    let Some(shown) = control(state, id) else {
        return;
    };
    let [label, full, promise] = [
        messages::label(tool, id),
        messages::full(tool, id),
        messages::promise(tool, id),
    ]
    .map(|id| words.text(&id));
    let names: Vec<String> = buttons
        .iter()
        .map(|(action, _)| words.text(&messages::action(tool, action)[1]))
        .collect();
    let icons: Vec<(apertrust_ui::Icon, &str)> = buttons
        .iter()
        .zip(&names)
        .map(|((_, button), name)| (icon(*button), name.as_str()))
        .collect();
    let action = ButtonsRow::new(&label, &icons)
        .name(&full)
        .promise(&promise)
        .enabled(shown.available)
        .show(ui);
    match action {
        Some(ButtonsAction::Reset) => changes.push(Change::Reset { tool, control: id }),
        Some(ButtonsAction::Pressed(index)) => {
            let mut values = Controls::new();
            for shown in &state.controls {
                values.set(shown.control, shown.value.clone());
            }
            changes.push(Change::Action {
                tool,
                action: buttons[index].0,
                values,
            });
        }
        None => {}
    }
}

/// The facts `tool`'s action `action` reads ([`apertrust_tools::ActionEnd::reads`]), each
/// from its publishing tool's own `publish` on the values `states` show for that tool, its
/// defaults included, on `image` (decision 107): what the action is given of the rest of
/// the edit, and nothing else. A fact whose tool is not built or gives none is left out,
/// and so is one whose tool's code panics: the tool's code never takes the UI thread down.
pub fn published(
    tools: &[&dyn ProcessingTool],
    states: &[ToolState],
    tool: &str,
    action: &str,
    image: &ImageContext,
) -> PublishedValues {
    let mut read = PublishedValues::new();
    let found = tools
        .iter()
        .find(|found| found.definition().tool.id == tool);
    let reads = found.map_or(&[][..], |found| found.definition().reads(action));
    for fact in reads {
        let publisher = tools
            .iter()
            .find(|found| found.definition().tool.id == fact.tool);
        let state = states.iter().find(|state| state.tool == fact.tool);
        let (Some(publisher), Some(state)) = (publisher, state) else {
            continue;
        };
        let shown = values(state);
        let value = catch_unwind(AssertUnwindSafe(|| {
            publisher.publish(fact.id, &shown, image)
        }));
        if let Ok(Some(value)) = value {
            read.set(*fact, value);
        }
    }
    read
}

/// What a button's action sends, as `SetControl`s: each control `tool`'s action writes
/// on `values`, the values shown, and `read`, the facts it reads ([`published`]), every
/// write but the last `done: false` and the last
/// `done: true`, so several writes are one gesture, one change and one history step.
/// None on a photo open for viewing only, nor for a tool or action the tools do not
/// have.
pub fn action_writes(
    tools: &[&dyn ProcessingTool],
    tool: &str,
    action: &str,
    values: &Controls,
    read: &PublishedValues,
    image: &ImageContext,
    view_only: bool,
) -> Vec<(&'static str, ControlValue, bool)> {
    if view_only {
        return Vec::new();
    }
    let found = tools
        .iter()
        .find(|found| found.definition().tool.id == tool);
    let writes = found.and_then(|found| found.action(action, values, read, image));
    let writes: Vec<(&'static str, ControlValue)> = writes
        .iter()
        .flat_map(Controls::iter)
        .map(|(control, value)| (control, value.clone()))
        .collect();
    let last = writes.len().saturating_sub(1);
    writes
        .into_iter()
        .enumerate()
        .map(|(index, (control, value))| (control, value, index == last))
        .collect()
}

/// The design system's icon for a button's.
pub fn icon(icon: ButtonIcon) -> apertrust_ui::Icon {
    match icon {
        ButtonIcon::RotateLeft => apertrust_ui::Icon::RotateLeft,
        ButtonIcon::RotateRight => apertrust_ui::Icon::RotateRight,
        ButtonIcon::FlipHorizontal => apertrust_ui::Icon::FlipHorizontal,
        ButtonIcon::FlipVertical => apertrust_ui::Icon::FlipVertical,
        ButtonIcon::PrimariesMenu => apertrust_ui::Icon::PrimariesMenu,
        ButtonIcon::Camera => apertrust_ui::Icon::Camera,
    }
}

/// darktable's guides widget: show guides with the global guide settings button at its
/// end, drawn disabled, off, until the tool's guides come. It reports nothing.
fn guides_row(ui: &mut egui::Ui, words: &Translator) {
    let [label, full, promise, settings, settings_promise] =
        messages::GUIDES.map(|id| words.text(id));
    let settings = format!("{settings}. {settings_promise}");
    let t = apertrust_ui::theme(ui.ctx());
    ui.horizontal(|ui| {
        // The row takes the width it is given, so the button's room, and the gap before it,
        // are kept back first; the gap is the only space between them.
        ui.spacing_mut().item_spacing.x = 0.0;
        let button = IconButton::new(apertrust_ui::Icon::Grid, &settings).enabled(false);
        let room = (ui.available_width() - button.side(ui) - t.spacing.xs).max(0.0);
        ui.allocate_ui(egui::vec2(room, t.sizes.panel_line), |ui| {
            let _ = ToggleRow::new(&label, false)
                .name(&full)
                .promise(&promise)
                .enabled(false)
                .show(ui);
        });
        ui.add_space(t.spacing.xs);
        let _ = button.show(ui);
    });
}

/// Whether an end item is an icon action that runs, as a button row draws them.
fn runs_with_icon(item: &End) -> bool {
    matches!(
        item,
        End::Action(ActionEnd {
            face: Face::Icon(_),
            menu: [],
            unported: false,
            ..
        })
    )
}

/// A line of one of darktable's buttons alone, a text action that writes the tool's
/// controls: an `ActionRow`, its button at the line's start, its promise the tooltip,
/// drawn disabled while the photo takes no edits and until what it runs is built. A press
/// runs it on the values shown.
fn action_row(ui: &mut egui::Ui, page: &Page, action: &ActionEnd, changes: &mut Vec<Change>) {
    let tool = page.tool.definition().tool.id;
    let [label, full, promise] = messages::action(tool, action.id).map(|id| page.words.text(&id));
    let pressed = ActionRow::new(&label)
        .name(&full)
        .promise(&promise)
        .enabled(page.runs(action))
        .show(ui);
    if pressed {
        changes.push(page.run(action.id));
    }
}

/// An end item as the panel draws it: a picker's button with its words, or an action's
/// words and whether it can run, and a menu button's items, each an action with its short
/// label and whether it can run.
enum EndWords<'a> {
    Picker(&'static str, PickerWords<'a>),
    Action {
        action: ActionEnd,
        label: String,
        full: String,
        promise: String,
        enabled: bool,
        items: Vec<(&'static str, String, bool)>,
    },
}

impl<'a> Page<'a> {
    /// Whether the action can run now: the photo takes edits, it is ported, and the tool's
    /// rule allows it on the values shown, as the session reports it with the tool's state
    /// and the pending display follows it (decision 107).
    fn runs(&self, action: &ActionEnd) -> bool {
        self.runs_id(action.id, action.unported)
    }

    /// Whether the action `id`, a menu's item among them, can run now, as [`Self::runs`].
    fn runs_id(&self, id: &str, unported: bool) -> bool {
        self.editable && !unported && self.allowed(id)
    }

    /// Whether the tool's rule allows the action `id` on the values shown, as the session
    /// reports it with the tool's state and the pending display follows it.
    fn allowed(&self, id: &str) -> bool {
        let reported = (self.state.actions.iter()).find(|state| state.id == id);
        reported.is_none_or(|state| state.available)
    }

    /// What pressing the action `id` asks: the tool's action on the values shown.
    fn run(&self, id: &'static str) -> Change {
        Change::Action {
            tool: self.tool.definition().tool.id,
            action: id,
            values: values(self.state),
        }
    }

    /// The end items `end` as the panel draws them, each with its words; a picker's only
    /// where its tool draws its pickers.
    fn end_words(&self, ctx: &egui::Context, end: &[End]) -> Vec<EndWords<'a>> {
        let tool = self.tool.definition().tool.id;
        end.iter()
            .filter_map(|item| match *item {
                End::Picker(id) => self
                    .button(ctx, id)
                    .map(|(id, words)| EndWords::Picker(id, words)),
                // A slider's alone, which its row draws in the quad's place.
                End::Warning(_) => None,
                End::Action(action) => {
                    let [label, full, promise] =
                        messages::action(tool, action.id).map(|id| self.words.text(&id));
                    let items = (action.menu.iter())
                        .map(|&item| {
                            let [label, ..] = messages::action(tool, item);
                            let runs = self.runs_id(item, action.unported);
                            (item, self.words.text(&label), runs)
                        })
                        .collect();
                    Some(EndWords::Action {
                        action,
                        label,
                        full,
                        promise,
                        enabled: self.runs(&action),
                        items,
                    })
                }
            })
            .collect()
    }

    /// What pressing the end item `words[index]` asks, as `pressed` says.
    fn end_change(
        &self,
        ui: &egui::Ui,
        words: &[EndWords],
        (index, pressed): (usize, EndAction),
    ) -> Option<Change> {
        match (words.get(index)?, pressed) {
            (EndWords::Picker(picker, _), EndAction::Picker(action)) => {
                Some(self.pressed(ui, picker, action))
            }
            (EndWords::Action { action, .. }, EndAction::Pressed) => Some(self.run(action.id)),
            // A menu's item, one of its own actions.
            (EndWords::Action { items, .. }, EndAction::Chosen(chosen)) => items
                .iter()
                .find(|(item, _, runs)| *item == chosen && *runs)
                .map(|(item, _, _)| self.run(item)),
            _ => None,
        }
    }
}

/// The design system's end items for `words`, in order.
fn end_items<'w>(words: &'w [EndWords]) -> Vec<EndItem<'w>> {
    words
        .iter()
        .map(|words| match words {
            EndWords::Picker(_, button) => EndItem::Picker(button.button()),
            EndWords::Action {
                action,
                full,
                promise,
                enabled,
                items,
                ..
            } if !items.is_empty() => EndItem::Menu {
                icon: icon(match action.face {
                    Face::Icon(face) => face,
                    // A menu button is an icon's (`ProcessingDefinition::check`).
                    Face::Text => ButtonIcon::PrimariesMenu,
                }),
                name: full,
                promise: Some(promise),
                enabled: *enabled,
                entries: (items.iter())
                    .map(|(id, label, runs)| {
                        popup::Entry::Item(popup::Item::new(*id, label.clone()).enabled(*runs))
                    })
                    .collect(),
            },
            EndWords::Action {
                action,
                label,
                full,
                promise,
                enabled,
                ..
            } => match action.face {
                Face::Icon(face) => EndItem::Icon {
                    icon: icon(face),
                    name: full,
                    promise: Some(promise),
                    enabled: *enabled,
                },
                Face::Text => EndItem::Text {
                    label,
                    name: full,
                    promise: Some(promise),
                    enabled: *enabled,
                },
            },
        })
        .collect()
}

/// A line of darktable's widgets packed in a box, of any shape the three rows before it
/// did not draw (decision 107): its start, a plain group's words, a control's reset label
/// or a readout, and its end items, pickers and actions, as a `LineRow`.
fn line_row(
    ui: &mut egui::Ui,
    page: &Page,
    start: &LineStart,
    readout: Option<&ReadoutDef>,
    end: &[End],
    changes: &mut Vec<Change>,
) {
    let tool = page.tool.definition().tool.id;
    let control_words = match start {
        LineStart::Control(id) => {
            let Some(shown) = control(page.state, id) else {
                return;
            };
            Some((words_of(page.words, tool, id, None), shown.available, *id))
        }
        _ => None,
    };
    let label = match start {
        LineStart::Label(id) => Some(page.words.text(&messages::group(tool, id))),
        _ => None,
    };
    let shown = readout.and_then(|def| readout_words(page, tool, def));
    let line_start = match (&control_words, &label, &shown) {
        (Some(([label, full, promise], enabled, _)), _, _) => parts::LineStart::Control {
            label,
            name: full,
            promise: Some(promise),
            enabled: *enabled,
        },
        (None, Some(label), _) => parts::LineStart::Label(label),
        (None, None, Some(shown)) => parts::LineStart::Readout {
            text: &shown.text,
            promise: &shown.promise,
            swatch: shown
                .swatch
                .as_ref()
                .map(|(colour, tip)| (*colour, tip.as_str())),
        },
        (None, None, None) => parts::LineStart::None,
    };
    let words = page.end_words(ui.ctx(), end);
    match LineRow::new(line_start, end_items(&words)).show(ui) {
        Some(LineAction::Reset) => {
            if let Some((_, _, control)) = control_words {
                changes.push(Change::Reset { tool, control });
            }
        }
        Some(LineAction::End(index, pressed)) => {
            changes.extend(page.end_change(ui, &words, (index, pressed)));
        }
        None => {}
    }
}

/// A computed value's row (`Row::Computed`, decision 87), the design system's readout
/// row: its label, and the value the session reports with the tool's state, signed as a
/// slider's over zero, with its unit; nothing at the end while its operation computes
/// none.
fn computed_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &str,
    computed: &Computed,
    state: &ToolState,
) {
    let [label, promise] = messages::computed(tool, computed.id).map(|id| words.text(&id));
    let value = state
        .computed
        .iter()
        .find(|shown| shown.id == computed.id)
        .and_then(|shown| shown.value);
    let unit = computed.unit.map(messages::unit_value);
    let mut row = ReadoutRow::new(&label, value.map(f64::from))
        .promise(&promise)
        .decimals(usize::from(computed.decimals))
        .signed(true);
    if let Some(unit) = &unit {
        row = row.unit(unit);
    }
    row.show(ui);
}

/// A preset row (decision 2), Blended as a tool's choice: it shows the option the
/// session reports the controls hold, or Custom, which the list never offers; the options
/// this photo cannot have are listed disabled. Choosing one applies it. It stores nothing,
/// so it has no marker and no reset of its own.
///
/// An option that turns a picker on (`PresetRow::pickers`), White balance's From image
/// area, asks for its picker as an area, as a press on its button would, and nothing while
/// that picker is on, as darktable presses the button only when it is not active
/// (`temperature.c:1816-1822`); it is disabled where its picker cannot be pressed.
fn preset_row(ui: &mut egui::Ui, page: &Page, id: &'static str, changes: &mut Vec<Change>) {
    let (words, definition, state) = (page.words, page.tool.definition(), page.state);
    let tool = definition.tool.id;
    let shown = state.presets.iter().find(|shown| shown.preset == id);
    let (Some(row), Some(shown)) = (definition.preset(id), shown) else {
        return;
    };
    let [label, full, promise] = messages::preset(tool, id).map(|message| words.text(&message));
    let names: Vec<String> = row
        .options
        .iter()
        .map(|option| words.text(&messages::preset_option(tool, id, option)))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let custom = words.text(messages::PRESET_CUSTOM);
    let picker_of = |option: &str| {
        (row.pickers.iter())
            .find(|(turning, _)| *turning == option)
            .map(|&(_, picker)| picker)
    };
    let pickers = page.pickers;
    let can_pick = pickers.enabled && pickers.drawn.contains(&tool);
    let unavailable: Vec<usize> = (0..row.options.len())
        .filter(|&i| {
            let option = row.options[i];
            !shown.available.contains(&option) || (picker_of(option).is_some() && !can_pick)
        })
        .collect();
    // An option that turns a picker on, disabled as its picker is, says why as its button
    // would: the photo opening, or open for viewing only.
    let picker_disabled = (row.options.iter())
        .any(|option| picker_of(option).is_some() && shown.available.contains(option) && !can_pick);
    let unavailable_tip = match pickers.why {
        Some(why) if picker_disabled => why.to_owned(),
        _ => words.text("preset-option-unavailable"),
    };
    let matching = shown
        .matching
        .and_then(|matching| row.options.iter().position(|&option| option == matching));
    let chosen = Choice::new(&label, &names, matching)
        .name(&full)
        .promise(&promise)
        .style(parts::ChoiceStyle::Blended)
        .wheel(page.wheel())
        .none_chosen(&custom)
        .disabled_options(&unavailable, &unavailable_tip)
        // A row with no option the photo can have can't run, so it is drawn disabled.
        .enabled(!shown.available.is_empty())
        .show(ui);
    if let Some(ChoiceAction::Set(chosen)) = chosen {
        let option = row.options[chosen];
        match picker_of(option) {
            Some(picker) => {
                let this = PickerRef::Tool { tool, picker };
                if pickers.on != Some(this) {
                    let on = PickerAction::On { area: true };
                    changes.push(page.pressed(ui, picker, on));
                }
            }
            // The box shows it once the session reports it: its values are the photo's,
            // which only the session knows.
            None => changes.push(Change::ApplyPreset {
                tool,
                preset: id,
                option,
            }),
        }
    }
}

/// A line of a utility's settings as fields (decision 107), Export's `[w] × [h] px`: each
/// field its setting's value as the page shows it, named by its words with its unit, its
/// tooltip a setting row's ([`setting_tips`]), and drawn disabled, that tooltip its reason,
/// where the page says it is not live, as where `--conf` gives it. A value typed is
/// reported as [`Change::Setting`] by its key, rounded to the decimals the field shows.
fn fields_row(ui: &mut egui::Ui, page: &dyn Rows, fields: &Fields, changes: &mut Vec<Change>) {
    /// What a field shows, owned for the row to borrow.
    struct Shown {
        name: String,
        unit: Option<String>,
        tip: Option<String>,
        live: bool,
        value: f64,
        range: (f32, f32),
    }
    let (words, tool) = (page.words(), page.definition().id);
    let shown: Vec<Shown> = (fields.fields.iter())
        .map(|field| {
            let setting = &field.setting;
            let [_, full, _] = messages::setting_row(tool, setting);
            let (value, live) = page
                .setting(setting)
                .unwrap_or_else(|| (setting.default(), false));
            Shown {
                name: full.map(|id| words.text(&id)).unwrap_or_default(),
                unit: field.unit.map(|unit| words.text(&messages::unit(unit))),
                tip: setting_tips(page, setting).0,
                live,
                value: match value {
                    ControlValue::Number(value) => widen(value),
                    _ => 0.0,
                },
                range: match setting.kind {
                    ControlKind::Number { min, max, .. } => (min, max),
                    _ => (0.0, 0.0),
                },
            }
        })
        .collect();
    let row: Vec<parts::RowField<'_>> = (fields.fields.iter().zip(&shown))
        .map(|(field, shown)| {
            let (min, max) = shown.range;
            let mut row = parts::RowField::new(&shown.name, shown.value, widen(min)..=widen(max))
                .decimals(usize::from(field.setting.decimals));
            if let Some(before) = field.before {
                row = row.before(before.text());
            }
            if let Some(unit) = &shown.unit {
                row = row.unit(unit);
            }
            match (&shown.tip, shown.live) {
                (tip, false) => row = row.disabled(tip.as_deref().unwrap_or_default()),
                (Some(tip), true) => row = row.tip(tip),
                (None, true) => {}
            }
            row
        })
        .collect();
    let name = words.text(fields.words);
    let id = egui::Id::unique(("fields row", tool, fields.id));
    if let Some((at, typed)) = parts::FieldsRow::new(id, &name, &row).show(ui) {
        let (setting, (min, max)) = (&fields.fields[at].setting, shown[at].range);
        changes.push(Change::Setting {
            tool,
            setting: setting.key.unwrap_or(setting.id),
            value: ControlValue::Number(shown_as(typed, setting.decimals, min, max)),
            done: true,
        });
    }
}

/// What a setting's row says over it, in the page's words: its tooltip, the page's for it
/// where the page gives one, else the setting's promise; and the page's alone, which is its
/// description too where the row shows one.
fn setting_tips(page: &dyn Rows, setting: &SettingRow) -> (Option<String>, Option<String>) {
    let (words, tool) = (page.words(), page.definition().id);
    let [_, _, promise] = messages::setting_row(tool, setting);
    let tip = page.tip(&Row::Setting(*setting));
    (tip.clone().or(promise.map(|id| words.text(&id))), tip)
}

/// One of darktable's own settings for a tool, or a utility's: no control, so nothing an
/// edit stores. One the app keeps in settings is drawn live with its value there, a change
/// reported as [`Change::Setting`] by its key in full where it names one, else by its id;
/// any other, the colour checker's chart, is drawn disabled at darktable's default until
/// what uses it is built. Its words are its own where it declares them (decision 93); a
/// tooltip the page supplies, as a utility's from the session, replaces its promise and
/// is its description too; options the page says cannot be chosen now are drawn disabled
/// with the page's reason; and a boolean whose words name No and Yes is darktable's choice
/// of the two (decision 90).
fn setting_row(
    ui: &mut egui::Ui,
    page: &dyn Rows,
    setting: &SettingRow,
    changes: &mut Vec<Change>,
) {
    let (words, tool) = (page.words(), page.definition().id);
    let [label, full, _] =
        messages::setting_row(tool, setting).map(|id| id.map(|id| words.text(&id)));
    let (label, full) = (label.unwrap_or_default(), full.unwrap_or_default());
    // The page's tooltip for it, its description too, else its promise.
    let (promise, tip) = setting_tips(page, setting);
    let (value, live) = page
        .setting(setting)
        .unwrap_or_else(|| (setting.default(), false));
    let id = setting.key.unwrap_or(setting.id);
    let mut set = |value: ControlValue, done: bool| {
        changes.push(Change::Setting {
            tool,
            setting: id,
            value,
            done,
        });
    };
    let options: Vec<String> = messages::setting_row_options(tool, setting)
        .into_iter()
        .map(|word| match word {
            Word::Message(id) => words.text(&id),
            Word::Name(name) => name,
        })
        .collect();
    let options: Vec<&str> = options.iter().map(String::as_str).collect();
    // A boolean drawn as darktable's choice of No and Yes, false the first.
    if let (true, ControlValue::Bool(on)) = (setting.no_or_yes(), &value) {
        let mut row = Choice::new(&label, &options, usize::from(*on))
            .name(&full)
            .style(parts::ChoiceStyle::Blended)
            .wheel(page.wheel())
            .enabled(live);
        if let Some(promise) = &promise {
            row = row.promise(promise);
        }
        if let Some(tip) = &tip {
            row = row.description(tip);
        }
        if let Some(ChoiceAction::Set(chosen)) = row.show(ui) {
            set(ControlValue::Bool(chosen == 1), true);
        }
        return;
    }
    match (setting.kind, value) {
        (
            ControlKind::Number {
                min,
                max,
                step,
                default,
            },
            ControlValue::Number(value),
        ) => {
            let mut row = SliderRow::new(&label, widen(value), widen(min)..=widen(max))
                .name(&full)
                .step(widen(step))
                .decimals(usize::from(setting.decimals))
                .wheel(page.wheel())
                .enabled(live);
            if let Some(promise) = &promise {
                row = row.promise(promise);
            }
            // The unit the settings schema declares for it, as a control's.
            let declared = apertrust_tools::settings::setting(tool, setting.id);
            let unit = declared.and_then(|declared| match declared.kind() {
                Kind::Number(number) => number.unit.map(|unit| format!("unit-{unit}-value")),
                _ => None,
            });
            if let Some(unit) = &unit {
                row = row.unit(unit);
            }
            row = row.track(track(setting.track, (min, max)));
            match row.show(ui) {
                Some(SliderAction::Set { value, done }) => {
                    let value = shown_as(value, setting.decimals, min, max);
                    set(ControlValue::Number(value), done);
                }
                Some(SliderAction::Reset) => set(ControlValue::Number(default), true),
                _ => {}
            }
        }
        (
            ControlKind::Choice {
                options: ids,
                unported,
                ..
            },
            ControlValue::Choice(chosen),
        ) => {
            // What each option makes a picker do, where a picker's words follow the setting
            // (decision 88).
            let tips: Vec<String> = if page.words_by(setting.id) {
                ids.iter()
                    .map(|o| words.text(&messages::setting_option_promise(tool, setting.id, o)))
                    .collect()
            } else {
                Vec::new()
            };
            let tips: Vec<&str> = tips.iter().map(String::as_str).collect();
            // The closed row's tooltip is the chosen option's own where the options have
            // tips, else the setting's.
            let closed = tips.get(chosen as usize).copied().or(promise.as_deref());
            // An option still to come is listed, as one darktable lists that is not ported,
            // and so is one the page says cannot be chosen now, each with its own reason.
            let later_tip = words.text("choice-option-later");
            let later: Vec<usize> = (ids.iter().enumerate())
                .filter(|(_, option)| unported.contains(option))
                .map(|(at, _)| at)
                .collect();
            let now = page.disabled(setting);
            let reasons: Vec<(usize, &str)> = now
                .iter()
                .flat_map(|(now, why)| now.iter().map(move |at| (*at, why.as_str())))
                .collect();
            let mut row = Choice::new(&label, &options, chosen as usize)
                .name(&full)
                .option_tips(&tips)
                .disabled_options(&later, &later_tip)
                .disabled_reasons(&reasons)
                .style(parts::ChoiceStyle::Blended)
                .wheel(page.wheel())
                .enabled(live);
            if let Some(closed) = closed {
                row = row.promise(closed);
            }
            if let Some(tip) = &tip {
                row = row.description(tip);
            }
            if let Some(ChoiceAction::Set(chosen)) = row.show(ui) {
                set(ControlValue::Choice(chosen as u32), true);
            }
        }
        (ControlKind::Bool { .. }, ControlValue::Bool(on)) => {
            let promise = promise.unwrap_or_default();
            let toggled = ToggleRow::new(&label, on)
                .name(&full)
                .promise(&promise)
                .enabled(live)
                .show(ui);
            if let Some(on) = toggled.filter(|_| live) {
                set(ControlValue::Bool(on), true);
            }
        }
        // No setting is curve points (`ProcessingDefinition::check`), and a kept value is
        // its kind's.
        _ => {}
    }
}

/// darktable's lightness track: the grey of each lightness from `min` to `max`, at its
/// slider's 20 stops (`DT_BAUHAUS_SLIDER_MAX_STOPS`), as `_paint_hue` sets them.
fn lightness_ramp(min: f32, max: f32) -> parts::Track {
    const STOPS: usize = 20;
    parts::Track::Gradient(
        (0..STOPS)
            .map(|i| {
                let stop = i as f32 / (STOPS - 1) as f32;
                let lightness = min + stop * (max - min);
                let patch = apertrust_tools::pick::Patch::of_lch([lightness, 0.0, 0.0]);
                (stop, colour(patch.srgb))
            })
            .collect(),
    )
}

/// A reference row (`Row::Reference`, decision 88), the design system's `ReferenceRow`:
/// its label the picker's, the reference as the app keeps it, its patch the grey of its L
/// and the name of the photo it was measured on, "this photo" where that is the photo
/// open, dimmed once found gone; "measuring…" while its picker is on, "none" with none
/// set. Its picker's button as the tool's other pickers' are, and ⋯ with Clear Reference,
/// both settings gone, and Set Reference from an Area, a press of its picker. Drawn only
/// where its tool draws its pickers.
fn reference_row(
    ui: &mut egui::Ui,
    page: &Page,
    picker: &'static str,
    lightness: &'static str,
    photo: &'static str,
    changes: &mut Vec<Change>,
) {
    let Some((_, button)) = page.button(ui.ctx(), picker) else {
        return;
    };
    let words = page.words;
    let tool = page.tool.definition().tool.id;
    let [label, _, promise, _] = messages::picker(tool, picker).map(|id| words.text(&id));
    let [
        value_id,
        photo_id,
        this_id,
        none,
        measuring,
        gone,
        more,
        clear,
        set,
    ] = messages::REFERENCE;
    let (none, measuring, gone) = (words.text(none), words.text(measuring), words.text(gone));
    let settings = page.pickers.settings;
    let path = settings.text(tool, photo);
    let reference = match settings.get(tool, lightness) {
        Some(ControlValue::Number(l)) => Some(*l),
        _ => None,
    };
    let value = reference.map(|l| {
        let mut args = Args::new();
        args.set("lightness", (f64::from(l) * 10.0).round() / 10.0);
        words.text_with(value_id, Some(&args))
    });
    // The photo it was measured on, where one is known: none for one `--conf` gives.
    let named = path.map(|path| {
        let open = page.pickers.photo;
        if open.is_some_and(|open| open == std::path::Path::new(path)) {
            words.text(this_id)
        } else {
            let mut args = Args::new();
            args.set("photo", crate::pickers::photo_name(path));
            words.text_with(photo_id, Some(&args))
        }
    });
    let measuring_now = page.pickers.on == Some(PickerRef::Tool { tool, picker });
    let shown = match reference {
        _ if measuring_now => Reference::Measuring(&measuring),
        Some(l) => Reference::Set {
            patch: colour(apertrust_tools::pick::Patch::of_lch([l, 0.0, 0.0]).srgb),
            value: value.as_deref().unwrap_or_default(),
            photo: named.as_deref(),
            gone: path
                .filter(|path| (page.pickers.gone)(path))
                .map(|_| gone.as_str()),
        },
        None => Reference::None(&none),
    };
    let (more, clear, set) = (words.text(more), words.text(clear), words.text(set));
    // A reference `--conf` gives, either half, keeps it for the run: the row disabled,
    // its picker and ⋯ with it, saying why, as the Settings dialog says of such a row
    // (decision 43).
    let given = (page.pickers.settings).overridden(tool, lightness)
        || (page.pickers.settings).overridden(tool, photo);
    let why = given.then(|| {
        let mut args = Args::new();
        args.set("flag", apertrust_base::settings::CONF_FLAG);
        words.text_with("settings-overridden", Some(&args))
    });
    let mut picker_button = button.button();
    if let Some(why) = &why {
        picker_button = picker_button.disabled(why);
    }
    let action = ReferenceRow::new(&label, shown, picker_button, (&more, &clear, &set))
        .promise(why.as_deref().unwrap_or(&promise))
        .enabled(page.pickers.enabled && !given)
        .show(ui);
    match action {
        Some(ReferenceAction::Picker(action)) => changes.push(page.pressed(ui, picker, action)),
        Some(ReferenceAction::Set) => {
            let on = PickerAction::On { area: true };
            changes.push(page.pressed(ui, picker, on));
        }
        Some(ReferenceAction::Clear) => changes.push(Change::ClearReference {
            tool,
            lightness,
            photo,
        }),
        None => {}
    }
}

/// What the last pick of `picker` did (`Row::LastPick`, decision 88): its warnings, one
/// line each in the warning colour, the clipped one first, then the readout with the area
/// before and after as a patch before each value, "■ L 41 % → ■ L 50 % · +0.55 EV".
/// Nothing before a pick,
/// nor where the tool's pickers are not drawn.
fn last_pick_row(ui: &mut egui::Ui, page: &Page, picker: &str) {
    let definition = page.tool.definition();
    let tool = definition.tool.id;
    if !page.pickers.drawn.contains(&tool) {
        return;
    }
    let Some(declared) = definition.picker(picker) else {
        return;
    };
    let Some((last, warnings)) = page.pickers.picked.last(tool) else {
        return;
    };
    let words = page.words;
    let Some(said) = crate::pickers::last_pick_words(words, definition, declared, last, warnings)
    else {
        return;
    };
    for (text, tip) in &said.warnings {
        WarningRow::new(text).tip(tip).show(ui);
    }
    let [before, after] = last.patches.map(|patch| colour(patch.srgb));
    ReadoutRow::new(&said.label, None)
        .text(&said.value)
        .patches(&[before, after])
        .promise(&said.promise)
        .show(ui);
}

/// The setting holding the photo of the reference whose L is `tool`'s setting `setting`,
/// if a reference row names it (decision 88): where the app keeps the open photo's path as
/// a pick hands the L back.
pub fn reference_photo(
    tools: &[&dyn ProcessingTool],
    tool: &str,
    setting: &str,
) -> Option<&'static str> {
    let found = tools.iter().find(|t| t.definition().tool.id == tool)?;
    found.definition().rows().find_map(|row| match row {
        Row::Reference {
            lightness, photo, ..
        } if *lightness == setting => Some(*photo),
        _ => None,
    })
}

/// A picker's input and target patches (`Row::Patches`), darktable's: the input the area
/// its tool's last pick showed on the photo, with its L readout, or for a target of L, C
/// and h its L, h and c, "N/A" before one; the target the colour of its settings, L then
/// C and h, as the app keeps them or at their defaults. Drawn disabled while the tool's
/// pickers are not drawn.
fn patches_row(ui: &mut egui::Ui, page: &Page, picker: &str, target: &[&'static str]) {
    let (words, definition) = (page.words, page.tool.definition());
    let tool = definition.tool.id;
    let enabled = page.pickers.drawn.contains(&tool) && definition.picker(picker).is_some();
    let lch: Vec<f32> = target
        .iter()
        .map(|id| {
            let row = definition.rows().find_map(|row| match row {
                Row::Setting(setting) if setting.id == *id => Some(setting),
                _ => None,
            });
            let value = page.pickers.settings.get(tool, id).cloned();
            match value.or_else(|| row.map(SettingRow::default)) {
                Some(ControlValue::Number(value)) => value,
                _ => 0.0,
            }
        })
        .collect();
    let target_colour = apertrust_tools::pick::Patch::of_lch([
        lch.first().copied().unwrap_or_default(),
        lch.get(1).copied().unwrap_or_default(),
        lch.get(2).copied().unwrap_or_default(),
    ]);
    let input = page.pickers.picked.patch(tool).filter(|_| enabled);
    // darktable's readout: L, then with a target of L, C and h, h and c, a line each
    // (`channelmixerrgb.c:4182-4191`), "N/A" for each before a pick.
    let lines: &[(usize, &str, &str)] = if target.len() == 3 {
        &[
            (0, "picker-patch-lightness", "picker-patch-none"),
            (2, "picker-patch-hue", "picker-patch-hue-none"),
            (1, "picker-patch-chroma", "picker-patch-chroma-none"),
        ]
    } else {
        &[(0, "picker-patch-lightness", "picker-patch-none")]
    };
    let readout: Vec<String> = lines
        .iter()
        .map(|&(at, value, none)| match input {
            Some(patch) => {
                let mut args = Args::new();
                args.set(
                    "value",
                    words.format_number(f64::from(patch.lch[at]), 1, false),
                );
                words.text_with(value, Some(&args))
            }
            None => words.text(none),
        })
        .collect();
    let readout = readout.join("\n");
    let [input_heading, input_tip, target_heading, lch_tip, ..] =
        messages::PATCHES.map(|id| words.text(id));
    let target_tip = target
        .first()
        .map(|id| words.text(&messages::setting(tool, id)[2]))
        .unwrap_or_default();
    parts::Patches::new(
        parts::Patch {
            heading: &input_heading,
            colour: input.map(|patch| colour(patch.srgb)),
            tip: &input_tip,
            readout: Some((&readout, &lch_tip)),
        },
        parts::Patch {
            heading: &target_heading,
            colour: Some(colour(target_colour.srgb)),
            tip: &target_tip,
            readout: None,
        },
    )
    .enabled(enabled)
    .show(ui);
}

/// A patch's sRGB, 0 to 1, as the screen shows it.
fn colour(srgb: [f32; 3]) -> egui::Color32 {
    let [r, g, b] = srgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    egui::Color32::from_rgb(r, g, b)
}

/// A collapsible group: its title, closed or open as the app keeps it, and its rows while
/// open. While closed with controls or settings set, a dot says so, and its tooltip how
/// many, as the wireframe's "Margins: 1 set".
fn group_row(
    ui: &mut egui::Ui,
    page: &dyn Rows,
    group: &Group,
    first: bool,
    changes: &mut Vec<Change>,
) {
    let tool = page.definition().id;
    let Group { id, kind, rows } = *group;
    let title = page.title(id, kind);
    if kind == GroupKind::Plain {
        PlainGroup::new(&title)
            .first(first)
            .show(ui, |ui| draw_rows(ui, page, rows, changes));
        return;
    }
    // A group with no rows has nothing behind it yet: drawn disabled, as a tab with none;
    // so is one whose rows the page says are not built yet.
    let tip = page.group_tip(id);
    let later = page.group_later(id);
    let summary = page.group_summary(id);
    if rows.is_empty() || later.is_some() {
        let later = later.unwrap_or_else(|| page.words().text("section-tab-later"));
        let mut group = CollapsibleGroup::new(&title, false)
            .first(first)
            .summary(summary.as_deref())
            .disabled(&later);
        if let Some(tip) = &tip {
            group = group.tip(tip);
        }
        group.show(ui, |_| {});
        return;
    }
    let open = page.group_open(id);
    let set = page.set_in(rows);
    // A scope, whose response is the group's row while it is closed, carries the tooltip.
    let warning = page.group_warning(id);
    let group = ui.scope(|ui| {
        let mut group = CollapsibleGroup::new(&title, open)
            .first(first)
            .set(set)
            .summary(summary.as_deref());
        if let Some(tip) = &tip {
            group = group.tip(tip);
        }
        if let Some((name, menu)) = &warning {
            group = group.end_warning(name, menu.clone());
        }
        group.show_with(ui, |ui| draw_rows(ui, page, rows, changes))
    });
    if !open && set > 0 {
        let mut args = Args::new();
        args.set("group", title.as_str());
        args.set("count", set);
        let tip = page.words().text_with("collapsible-group-tip", Some(&args));
        group.response.on_hover_text(tip);
    }
    if let Some(chosen) = &group.inner.chosen {
        page.group_warned(id, chosen);
    }
    if group.inner.toggled {
        changes.push(Change::Group { tool, group: id });
    }
}

/// A control's words: its short label, its full name and its promise, or the row's own
/// where darktable labels the control otherwise in the row's mode ([`Slider::label`]).
fn words_of(words: &Translator, tool: &str, control: &str, own: Option<&str>) -> [String; 3] {
    match own {
        Some(own) => messages::row_words(tool, control, own),
        None => [
            messages::label(tool, control),
            messages::full(tool, control),
            messages::promise(tool, control),
        ],
    }
    .map(|id| words.text(&id))
}

/// What a slider row shows: a number control as the mirror shows it, or a lossless view's
/// coordinate as the session reports it (decision 2), with its range, step and unit.
struct Shown {
    min: f32,
    max: f32,
    step: f32,
    /// The soft range the session reports, where the tool's range has moved off the
    /// definition's (decision 30); `None` for the row's own.
    soft: Option<(f32, f32)>,
    unit: Option<Unit>,
    value: f32,
    mark: Option<Mark>,
    available: bool,
}

impl Shown {
    /// The number `id` names: one of the tool's controls, or else a coordinate of one of
    /// its views. A coordinate's mark is the one its view's controls share, and it can
    /// change the photo while one of them can.
    fn of(definition: &ProcessingDefinition, state: &ToolState, id: &str) -> Option<Self> {
        if let Some(found) = definition.control(id) {
            let shown = control(state, id)?;
            let (ControlKind::Number { min, max, step, .. }, ControlValue::Number(value)) =
                (found.kind, &shown.value)
            else {
                return None;
            };
            // The range the session reports for the tool's values (decision 30); while
            // it is the definition's, the row's own soft range stands.
            let (min, max, step, soft) = match shown.range {
                Some(range) if Some(range) != definition.range(id) => {
                    (range.min, range.max, range.step, Some(range.soft))
                }
                _ => (min, max, step, None),
            };
            return Some(Self {
                min,
                max,
                step,
                soft,
                unit: found.unit,
                value: *value,
                mark: shown.mark,
                available: shown.available,
            });
        }
        let (view, at) = definition.coordinate(id)?;
        let found = &view.coordinates[at];
        let shown = state.views.iter().find(|shown| shown.coordinate == id)?;
        Some(Self {
            min: found.min,
            max: found.max,
            step: found.step,
            soft: None,
            unit: found.unit,
            value: shown.value,
            mark: shown.mark,
            // The session's answer for the coordinate itself, while a control it moves is
            // shown available, as a pending change may make one.
            available: shown.available
                && view
                    .controls
                    .iter()
                    .any(|id| control(state, id).is_some_and(|c| c.available)),
        })
    }
}

fn slider_row(ui: &mut egui::Ui, page: &Page, slider: &Slider, changes: &mut Vec<Change>) {
    let (words, state) = (page.words, page.state);
    let definition = page.tool.definition();
    let (tool, id) = (definition.tool.id, slider.control);
    let Some(shown) = Shown::of(definition, state, id) else {
        return;
    };
    let (min, max) = (shown.min, shown.max);
    // A coordinate's words are a control's.
    let [label, full, promise] = words_of(words, tool, id, slider.label);
    let unit = shown.unit.map(messages::unit_value);
    // A value outside the range, where a view's controls put it, shows as the value, the
    // track at its end.
    let mut row = SliderRow::new(&label, widen(shown.value), widen(min)..=widen(max))
        .name(&full)
        .promise(&promise)
        .step(widen(shown.step))
        .decimals(usize::from(slider.decimals))
        .mark(mark(shown.mark))
        .track(track(
            slider.track,
            shown.soft.or(slider.soft).unwrap_or((min, max)),
        ))
        .wheel(page.wheel())
        .enabled(shown.available);
    if !slider.fill {
        row = row.no_fill();
    }
    // darktable's soft range: the track spans it, and the control's range stays what a
    // typed value, a script or a preset may reach. A range that follows other controls
    // spans the one the session reports (decision 30).
    if let Some((low, high)) = shown.soft.or(slider.soft) {
        row = row.soft_range(widen(low)..=widen(high));
    }
    if let Some(unit) = &unit {
        row = row.unit(unit);
    }
    // A picker at the row's end, where its tool's pick is built; the other end items
    // come with decision 107's next steps, `ProcessingDefinition::check` refusing them
    // until then, rather than one with nothing behind it.
    let picker = match slider.end {
        Some(End::Picker(picker)) => page.button(ui.ctx(), picker),
        _ => None,
    };
    if let Some((_, button)) = &picker {
        row = row.picker(button.button());
    }
    // A warning at the row's end, its place kept while it is off (decision 107).
    let warning = match slider.end {
        Some(End::Warning(id)) => {
            let on = (page.state.warnings.iter()).any(|state| state.id == id && state.on);
            Some(on.then(|| page.words.text(&messages::warning(tool, id))))
        }
        _ => None,
    };
    if let Some(message) = &warning {
        row = row.warning(message.as_deref());
    }
    let control = id;
    match row.show(ui) {
        Some(SliderAction::Set { value, done }) => changes.push(Change::Set {
            tool,
            control,
            value: ControlValue::Number(shown_as(value, slider.decimals, min, max)),
            done,
        }),
        Some(SliderAction::Reset) => changes.push(Change::Reset { tool, control }),
        Some(SliderAction::ToggleKeep) => changes.push(Change::Keep {
            tool,
            control,
            kept: shown.mark != Some(Mark::Kept),
        }),
        Some(SliderAction::Picker(action)) => {
            if let Some((picker, _)) = picker {
                changes.push(page.pressed(ui, picker, action));
            }
        }
        Some(SliderAction::Quad) | None => {}
    }
}

/// A picker's button as the panel draws it: its words and its state.
struct PickerWords<'a> {
    full: String,
    promise: String,
    on: bool,
    both: bool,
    focus: bool,
    enabled: bool,
    why: Option<&'a str>,
    /// Why it cannot start with the tool's settings (`ProcessingTool::picker_ready`,
    /// decision 88).
    unready: Option<String>,
}

impl PickerWords<'_> {
    fn button(&self) -> PickerButton<'_> {
        let mut button = PickerButton::new(&self.full, self.on)
            .tip(&self.promise)
            .point_or_area(self.both)
            .focus(self.focus);
        if !self.enabled {
            button = match self.why {
                Some(why) => button.disabled(why),
                None => button.state(ButtonState::Disabled),
            };
        } else if let Some(why) = &self.unready {
            button = button.disabled(why);
        }
        button
    }
}

impl<'a> Page<'a> {
    /// The button of the tool's picker `id`, if its tool draws its pickers: its
    /// words and whether it is on, enabled, and taking the focus back from the photo.
    fn button(
        &self,
        ctx: &egui::Context,
        id: &'static str,
    ) -> Option<(&'static str, PickerWords<'a>)> {
        let definition = self.tool.definition();
        let tool = definition.tool.id;
        if !self.pickers.drawn.contains(&tool) {
            return None;
        }
        let picker = definition.picker(id)?;
        let [_, full, promise, _] = messages::picker(tool, id);
        // What a pick will do, where the picker's words follow a setting (decision 88).
        let settings = self.pickers.settings;
        let action = crate::pickers::by_setting(
            self.words,
            definition,
            picker,
            settings,
            self.pickers.photo,
            "promise",
        );
        let this = PickerRef::Tool { tool, picker: id };
        let ready = self.tool.picker_ready(id, &settings.of(tool));
        let unready = (!ready).then(|| self.words.text(&messages::picker_unavailable(tool, id)));
        // The button is named by its action: where its words follow a setting, what a pick
        // will do; one that cannot start, why not.
        let full = match (&unready, &action) {
            (Some(why), _) => why.clone(),
            (None, Some(action)) => action.clone(),
            (None, None) => self.words.text(&full),
        };
        let promise = action.unwrap_or_else(|| self.words.text(&promise));
        Some((
            id,
            PickerWords {
                full,
                promise,
                on: self.pickers.on == Some(this),
                both: picker.kind == PickerKind::PointArea,
                focus: crate::pickers::takes_back(ctx, this),
                enabled: self.pickers.enabled,
                why: self.pickers.why,
                unready,
            },
        ))
    }

    /// What a press on `picker`'s button asks, with the keys held.
    fn pressed(&self, ui: &egui::Ui, picker: &'static str, action: PickerAction) -> Change {
        let keys = crate::pickers::pick_keys(ui.input(|i| i.modifiers));
        Change::Picker {
            tool: self.tool.definition().tool.id,
            picker,
            action,
            keys,
        }
    }
}

/// A line of pickers, darktable's toggle buttons packed in a box: its label at the start,
/// where it has one, or its readout's text, with its tooltip, and swatch, filling the row
/// up to the buttons, as the session reports them (`ToolState::readouts`), and the buttons
/// at the row's end, in order, where its tool draws its pickers.
fn pickers_row(
    ui: &mut egui::Ui,
    page: &Page,
    label: Option<&str>,
    readout: Option<&ReadoutDef>,
    ids: &[&'static str],
    changes: &mut Vec<Change>,
) {
    let buttons: Vec<(&'static str, PickerWords)> = ids
        .iter()
        .filter_map(|&id| page.button(ui.ctx(), id))
        .collect();
    let tool = page.tool.definition().tool.id;
    let shown = readout.and_then(|def| readout_words(page, tool, def));
    if buttons.is_empty() && shown.is_none() {
        return;
    }
    let label = label.map(|id| page.words.text(&messages::group(tool, id)));
    let t = apertrust_ui::theme(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(t.sizes.panel_line);
        if let Some(label) = &label {
            ui.add(egui::Label::new(label.as_str()).selectable(false));
        }
        // At the row's end, left to right, so readers and Tab meet them in order.
        let count = buttons.len() as f32;
        let gap = ui.spacing().item_spacing.x;
        let width = (count * t.sizes.field + (count - 1.0) * gap).max(0.0);
        let after = if count > 0.0 { gap } else { 0.0 };
        if let Some(shown) = &shown {
            // The text truncates in what the buttons and the swatch's two quads leave, so
            // a long language's text never pushes the pickers off the panel.
            let swatch = if shown.swatch.is_some() {
                2.0 * t.sizes.field + gap
            } else {
                0.0
            };
            let room = (ui.available_width() - width - after - swatch).max(0.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(
                    egui::Label::new(shown.text.as_str())
                        .selectable(false)
                        .truncate(),
                )
            })
            .inner
            .on_hover_text(&shown.promise);
            if let Some((colour, tip)) = &shown.swatch {
                let room = ui.available_width() - width - after;
                parts::ColourSwatch::new(*colour, tip).width(room).show(ui);
            }
        }
        ui.add_space((ui.available_width() - width).max(0.0));
        for (picker, words) in &buttons {
            let (_, pressed) = words.button().show(ui);
            if let Some(action) = pressed {
                let picker: &'static str = picker;
                changes.push(page.pressed(ui, picker, action));
            }
        }
    });
}

/// What a readout at a line of pickers' start shows, in words.
struct ReadoutWords {
    text: String,
    promise: String,
    /// The swatch's colour, as the screen shows it, and its tooltip.
    swatch: Option<(egui::Color32, String)>,
}

/// The readout `def` of `tool` as the session reports it (`ToolState::readouts`): its text,
/// its number in the language's numbers to its decimals, its tooltip, and its swatch,
/// whose colour is handed to the screen as it is, as cairo paints darktable's. None before
/// the session reports one.
fn readout_words(page: &Page, tool: &str, def: &ReadoutDef) -> Option<ReadoutWords> {
    let state = page
        .state
        .readouts
        .iter()
        .find(|state| state.id == def.id)?;
    let readout = state.readout?;
    let [text, promise] = messages::readout(tool, def.id, readout.text);
    let mut args = Args::new();
    if let Some(value) = readout.value {
        let decimals = usize::from(def.decimals);
        args.set(
            "value",
            page.words.format_number(f64::from(value), decimals, false),
        );
    }
    let tip = page.words.text(&messages::readout_swatch(tool, def.id));
    Some(ReadoutWords {
        text: page.words.text_with(&text, Some(&args)),
        promise: page.words.text(&promise),
        swatch: readout.swatch.map(|rgb| (colour(rgb), tip)),
    })
}

/// An f32 as the decimal it was written as: a definition's 0.01 is f32's 0.0099999998,
/// and a slider snapping to that step in f64 would land beside the values it shows.
fn widen(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

/// A value a slider reports, rounded to the decimals its row shows and kept in the
/// control's range: a key step with Ctrl moves a tenth of a step, and a control set to
/// 0.1 while its row shows "0" would change the image while it reads as untouched.
fn shown_as(value: f64, decimals: u8, min: f32, max: f32) -> f32 {
    let scale = 10f64.powi(i32::from(decimals));
    let rounded = ((value * scale).round() / scale) as f32;
    rounded.clamp(min, max)
}

fn choice_row(
    ui: &mut egui::Ui,
    words: &Translator,
    definition: &ProcessingDefinition,
    id: &'static str,
    style: ChoiceStyle,
    state: &ToolState,
    changes: &mut Vec<Change>,
) {
    let tool = definition.tool.id;
    let (Some(control), Some(shown)) = (definition.control(id), control(state, id)) else {
        return;
    };
    let (
        ControlKind::Choice {
            options, unported, ..
        },
        ControlValue::Choice(index),
    ) = (control.kind, &shown.value)
    else {
        return;
    };
    let [label, full, promise] = words_of(words, tool, id, None);
    let index = *index as usize;
    // Whether the photo lists the option `i`: a report that lists none lists them all.
    let lists = |i: usize| shown.options.is_empty() || shown.options.contains(&options[i]);
    let chosen = match style {
        // darktable's combobox, its kept marker the mirror's, as a slider row's. What a
        // quad runs comes with the first tool whose quad runs, as on a slider row.
        ChoiceStyle::List => {
            // The options the session reports the photo lists, in the definition's order,
            // then, while the edit holds one the photo does not list, from another photo's
            // edit, that one, chosen and disabled (decision 30).
            let mut listed: Vec<usize> = (0..options.len()).filter(|&i| lists(i)).collect();
            let stored = (!listed.contains(&index)).then(|| {
                listed.push(index);
                listed.len() - 1
            });
            let names: Vec<String> = listed
                .iter()
                .map(|&i| words.text(&messages::option(tool, id, options[i])))
                .collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            // darktable's options its operation does not port: listed, never chosen.
            let later: Vec<usize> = (0..listed.len())
                .filter(|&at| Some(at) != stored && unported.contains(&options[listed[at]]))
                .collect();
            let later_tip = words.text("choice-option-later");
            let unlisted_tip = words.text("choice-option-unavailable");
            let at = listed.iter().position(|&i| i == index).unwrap_or_default();
            let mut row = Choice::new(&label, &names, at)
                .name(&full)
                .promise(&promise)
                .style(parts::ChoiceStyle::Blended)
                .mark(mark(shown.mark))
                .wheel(Wheel::Pointer)
                .enabled(shown.available)
                .disabled_options(&later, &later_tip);
            if let Some(stored) = stored {
                row = row.unlisted(stored, &unlisted_tip);
            }
            match row.show(ui) {
                Some(ChoiceAction::Set(chosen)) => listed.get(chosen).copied(),
                Some(ChoiceAction::ToggleKeep) => {
                    changes.push(Change::Keep {
                        tool,
                        control: id,
                        kept: shown.mark != Some(Mark::Kept),
                    });
                    None
                }
                Some(ChoiceAction::Quad) | None => None,
            }
        }
        // Every option, in the definition's order: those the photo does not list drawn
        // disabled with their reasons, so the one an edit from another photo holds is
        // shown chosen and disabled, and with nothing else to choose the chosen one is drawn
        // as anywhere, the others disabled (decision 88). A segmented row has no unported
        // option.
        ChoiceStyle::Segmented => {
            let all: Vec<String> = options
                .iter()
                .map(|option| words.text(&messages::option(tool, id, option)))
                .collect();
            let all: Vec<&str> = all.iter().map(String::as_str).collect();
            let reasons: Vec<(usize, String)> = (0..options.len())
                .filter(|&i| !lists(i))
                .map(|i| {
                    let why = messages::option_unavailable(tool, id, options[i]);
                    (i, words.text(&why))
                })
                .collect();
            let reasons: Vec<(usize, &str)> =
                reasons.iter().map(|(i, why)| (*i, why.as_str())).collect();
            // Unavailable only because the photo lists just the option it holds (decision
            // 30's rule for a list), the switch says so option by option instead: the held
            // one drawn as anywhere, the others disabled with their reasons (decision 88).
            let only = check::lists_only(control, &shown.options, &shown.value);
            Segmented::new(&full, &all, index)
                .full_width()
                .promise(&promise)
                .enabled(shown.available || only)
                .disabled_options(&reasons)
                .show(ui)
        }
    };
    if let Some(chosen) = chosen {
        changes.push(Change::Set {
            tool,
            control: id,
            value: ControlValue::Choice(chosen as u32),
            done: true,
        });
    }
}

/// A boolean's row, with its end items after its switch (decision 107).
fn toggle_row(
    ui: &mut egui::Ui,
    page: &Page,
    id: &'static str,
    end: &[End],
    changes: &mut Vec<Change>,
) {
    let (words, state) = (page.words, page.state);
    let tool = page.tool.definition().tool.id;
    let Some(shown) = control(state, id) else {
        return;
    };
    let ControlValue::Bool(value) = shown.value else {
        return;
    };
    let [label, full, promise] = words_of(words, tool, id, None);
    let after = shown
        .label_value
        .map(|value| label_value(words, tool, id, &value));
    let mut row = ToggleRow::new(&label, value)
        .name(&full)
        .promise(&promise)
        .enabled(shown.available);
    if let Some(after) = &after {
        row = row.value(after);
    }
    let ends = page.end_words(ui.ctx(), end);
    let (changed, pressed) = row.end(end_items(&ends)).show_with_end(ui);
    if let Some(pressed) = pressed {
        changes.extend(page.end_change(ui, &ends, pressed));
    }
    if let Some(on) = changed {
        changes.push(Change::Set {
            tool,
            control: id,
            value: ControlValue::Bool(on),
            done: true,
        });
    }
}

/// What a row shows after its label of the photo's value (decision 88):
/// `tool-<tool>-control-<control>-label-value`, its `$value` the number in the
/// language's format, as its `ValueFormat` writes it, with its unit, "−⅔ EV".
fn label_value(words: &Translator, tool: &str, control: &str, value: &LabelValue) -> String {
    let number =
        value.write(|number, decimals, signed| words.format_number(number, decimals, signed));
    let mut args = Args::new();
    args.set("value", number);
    let with_unit = words.text_with(&messages::unit_value(value.unit), Some(&args));
    let mut args = Args::new();
    args.set("value", with_unit);
    words.text_with(&messages::label_value(tool, control), Some(&args))
}

/// A curve of points: the points from the mirror between the curve's ends, (0, 0) and
/// (1, 1), drawn through the curve the tool says it renders (`ProcessingTool::curve`),
/// straight lines if it says none. Moving, adding and removing a point set the whole list,
/// which holds the points between the ends; the ends stay where they are, so moving one
/// sends nothing. Resetting the curve resets its control.
fn curve_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &dyn ProcessingTool,
    id: &'static str,
    state: &ToolState,
    changes: &mut Vec<Change>,
) {
    let definition = tool.definition();
    let Some(shown) = control(state, id) else {
        return;
    };
    let ControlValue::Points(points) = &shown.value else {
        return;
    };
    let full = words.text(&messages::full(definition.tool.id, id));
    // The widget's points are the ends with the control's between them: its point i is
    // the control's i − 1.
    let pairs: Vec<(f32, f32)> = std::iter::once((0.0, 0.0))
        .chain(points.iter().map(|&[x, y]| (x, y)))
        .chain(std::iter::once((1.0, 1.0)))
        .collect();
    let between = |index: usize| (1..=points.len()).contains(&index).then(|| index - 1);
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    let drawn = tool.curve(id, &values);
    let mut curve = Curve::new(&full, &pairs)
        .max_points(MAX_POINTS + 2)
        .enabled(shown.available);
    if let Some(drawn) = &drawn {
        curve = curve.function(drawn.as_ref());
    }
    let tool = definition.tool.id;
    let mut points = points.clone();
    // The handles come with the controls they set; this curve draws none.
    let done = match curve.show(ui) {
        Some(CurveAction::Move { index, x, y, done }) => {
            let Some(i) = between(index) else {
                return;
            };
            points[i] = [x, y];
            done
        }
        Some(CurveAction::Add { x, y }) => {
            points.insert(points.partition_point(|p| p[0] < x), [x, y]);
            true
        }
        Some(CurveAction::Remove(index)) => {
            let Some(i) = between(index) else {
                return;
            };
            points.remove(i);
            true
        }
        Some(CurveAction::Reset) => {
            return changes.push(Change::Reset { tool, control: id });
        }
        _ => return,
    };
    changes.push(Change::Set {
        tool,
        control: id,
        value: ControlValue::Points(points),
        done,
    });
}

/// How many points darktable samples its tone equalizer's graph at (`UI_SAMPLES`).
const EQUALIZER_SAMPLES: usize = 256;

/// darktable's graph of a tone equalizer's bands (`Widget::Equalizer`): the bands from the
/// mirror, each node named by its band, the curve the tool says the operation renders
/// through them (`ProcessingTool::curve` of the first) sampled as darktable samples its
/// graph, in the warning colour where the tool says none fits, and a drag reaching as far
/// as the tool says the curve is wide (`ProcessingTool::curve_width`), each step of it
/// settling the bands on the curve the tool says they give, as darktable's does. It draws
/// no histogram until the engine measures the mask (decision 19). Moving the bands sets
/// each band whose value, rounded to the decimals of the band's own row, changes, no key
/// moving one by less than the last of them, and the release ends the gesture on each band
/// it moved, as one history step with the drag; a reset resets the bands, one or all, all
/// as one step. The tool's code runs on the UI thread, so a panic in it draws no curve and
/// moves nothing, as a pending change's `view` and `unview` are guarded.
fn equalizer_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &dyn ProcessingTool,
    controls: &[&'static str],
    state: &ToolState,
    changes: &mut Vec<Change>,
) {
    let definition = tool.definition();
    let id = definition.tool.id;
    // Each band as the mirror shows it, with its range, its row's decimals and its step.
    let shown: Option<Vec<Band>> = controls
        .iter()
        .map(|&band| Band::of(definition, state, band))
        .collect();
    let (Some(shown), Some(&first)) = (shown, controls.first()) else {
        return;
    };
    let bands: Vec<f32> = shown.iter().map(|band| band.value).collect();
    let names: Vec<String> = controls
        .iter()
        .map(|band| words.text(&messages::full(id, band)))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    // The bands lie 1 EV apart up to +0 EV.
    let start = -(bands.len().saturating_sub(1) as f32);
    let drawn = equalizer_curve(tool, state.enabled, first, &values, start);
    let width = catch_unwind(AssertUnwindSafe(|| tool.curve_width(first, &values)));
    let mut args = Args::new();
    args.set("tool", words.text(&messages::title(id)));
    let name = words.text_with("equalizer-name", Some(&args));
    let mut graph = Equalizer::new(&name, &bands, &names)
        .step(shown[0].step)
        .decimals(usize::from(shown[0].decimals))
        .enabled(shown.iter().any(|band| band.available));
    graph = match &drawn {
        Ok(Some(samples)) => graph.curve(samples),
        Ok(None) => graph.failed(true),
        Err(_) => graph.no_curve(),
    };
    if let Ok(Some(width)) = width {
        graph = graph.smoothing(width);
    }
    // As darktable's drag, each step settles the bands on the curve they give, its
    // correction at each node; none where the tool says no curve fits them, or where its
    // code panics, so a drag then moves nothing.
    let guarded = drawn.is_ok() && width.is_ok();
    let settle = |moved: &[f32]| -> Option<Vec<f32>> {
        if !guarded {
            return None;
        }
        let mut values = values.clone();
        for (&control, &value) in controls.iter().zip(moved) {
            values.set(control, ControlValue::Number(value));
        }
        catch_unwind(AssertUnwindSafe(|| {
            let curve = tool.curve(first, &values)?;
            Some((0..moved.len()).map(|i| curve(start + i as f32)).collect())
        }))
        .ok()
        .flatten()
    };
    graph = graph.settle(&settle);
    match graph.show(ui) {
        Some(EqualizerAction::Move { from, to, done }) => {
            let mut moved = Vec::new();
            for ((band, &control), (&from, &to)) in
                shown.iter().zip(controls).zip(from.iter().zip(&to))
            {
                let value = band.rounded(to);
                // While dragged, what moves; on release, everything the gesture moved.
                if value != band.value || (done && value != band.rounded(from)) {
                    moved.push(Change::Set {
                        tool: id,
                        control,
                        value: ControlValue::Number(value),
                        done,
                    });
                }
            }
            // The release, one step with the drag (decision 31).
            if done {
                changes.extend(one_step(moved));
            } else {
                changes.extend(moved);
            }
        }
        Some(EqualizerAction::ResetBand(i)) => {
            if let Some(&control) = controls.get(i) {
                changes.push(Change::Reset { tool: id, control });
            }
        }
        Some(EqualizerAction::Reset) => {
            let resets = controls
                .iter()
                .map(|&control| Change::Reset { tool: id, control });
            changes.extend(one_step(resets.collect()));
        }
        None => {}
    }
}

/// How many points darktable samples its colour equalizer's graph at, one a degree.
const HUE_CURVE_SAMPLES: usize = 361;

/// darktable's graph of one of a colour equalizer's curves (`Widget::HueCurve`): the
/// nodes from the mirror, each named by its node, around the hue circle from where the
/// tool says the first sits (`ProcessingTool::curve_offset`), the curve the tool says the
/// operation renders through them (`ProcessingTool::curve` of the first) sampled as
/// darktable samples its graph, and the colours the tool paints (`ProcessingTool::curve_paint`).
/// A node moved sets its control, rounded to the decimals of its own row, the release
/// ending the gesture; a reset resets one node or all, all as one step. The tool's code
/// runs on the UI thread, so a panic in it draws no curve and moves nothing.
fn hue_curve_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &dyn ProcessingTool,
    controls: &[&'static str],
    state: &ToolState,
    wheel: Wheel,
    changes: &mut Vec<Change>,
) {
    let definition = tool.definition();
    let id = definition.tool.id;
    let shown: Option<Vec<Band>> = controls
        .iter()
        .map(|&node| Band::of(definition, state, node))
        .collect();
    let (Some(shown), Some(&first)) = (shown, controls.first()) else {
        return;
    };
    let nodes: Vec<f32> = shown.iter().map(|node| node.value).collect();
    let names: Vec<String> = controls
        .iter()
        .map(|node| words.text(&messages::full(id, node)))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    // While the tool is off it draws its defaults, flat, as the equalizer does.
    let default = match definition.control(first).map(|c| c.kind) {
        Some(ControlKind::Number { default, .. }) => default,
        _ => 0.0,
    };
    let drawn = catch_unwind(AssertUnwindSafe(|| {
        if !state.enabled {
            return Some(vec![default; HUE_CURVE_SAMPLES]);
        }
        let curve = tool.curve(first, &values)?;
        let last = (HUE_CURVE_SAMPLES - 1) as f32;
        Some(
            (0..HUE_CURVE_SAMPLES)
                .map(|k| curve(360.0 * k as f32 / last))
                .collect::<Vec<f32>>(),
        )
    }));
    let offset = catch_unwind(AssertUnwindSafe(|| tool.curve_offset(first, &values)));
    let paint = catch_unwind(AssertUnwindSafe(|| tool.curve_paint(first, &values)))
        .ok()
        .flatten();
    let colour = |[r, g, b]: [f32; 3]| {
        let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        egui::Color32::from_rgb(byte(r), byte(g), byte(b))
    };
    let strip: Vec<egui::Color32> = paint
        .iter()
        .flat_map(|paint| paint.strip.iter().copied().map(colour))
        .collect();
    let background: Vec<egui::Color32> = paint
        .iter()
        .flat_map(|paint| paint.background.iter().copied().map(colour))
        .collect();
    let mut args = Args::new();
    args.set("tool", words.text(&messages::title(id)));
    let name = words.text_with("equalizer-name", Some(&args));
    let unit = definition
        .control(first)
        .and_then(|c| c.unit)
        .map(messages::unit_value);
    let mut graph = HueCurve::new(&name, &nodes, &names, [shown[0].min, shown[0].max])
        .step(shown[0].step)
        .decimals(usize::from(shown[0].decimals))
        .wheel(wheel)
        .strip(&strip)
        .enabled(shown.iter().any(|node| node.available));
    if let Some(paint) = &paint {
        graph = graph.background(&background, paint.columns);
    }
    if let Some(unit) = &unit {
        graph = graph.unit(unit);
    }
    if let Ok(Some(offset)) = offset {
        graph = graph.offset(offset);
    }
    let guarded = drawn.is_ok() && offset.is_ok();
    graph = match &drawn {
        Ok(Some(samples)) => graph.curve(samples),
        Ok(None) => graph,
        Err(_) => graph.no_curve(),
    };
    if !guarded {
        graph = graph.enabled(false);
    }
    match graph.show(ui) {
        Some(HueCurveAction::Move { node, value, done }) => {
            let (Some(band), Some(&control)) = (shown.get(node), controls.get(node)) else {
                return;
            };
            let value = band.rounded(value);
            // While dragged, what moves; on release, the value the gesture ends at.
            if value != band.value || done {
                changes.push(Change::Set {
                    tool: id,
                    control,
                    value: ControlValue::Number(value),
                    done,
                });
            }
        }
        Some(HueCurveAction::ResetNode(i)) => {
            if let Some(&control) = controls.get(i) {
                changes.push(Change::Reset { tool: id, control });
            }
        }
        Some(HueCurveAction::Reset) => {
            let resets = controls
                .iter()
                .map(|&control| Change::Reset { tool: id, control });
            changes.extend(one_step(resets.collect()));
        }
        None => {}
    }
}

/// `changes` as one history step: the change itself where there is one, else
/// [`Change::Step`].
fn one_step(mut changes: Vec<Change>) -> Option<Change> {
    match changes.len() {
        0 => None,
        1 => changes.pop(),
        _ => Some(Change::Step(changes)),
    }
}

/// One band of a band graph as the mirror shows it, with what its own row would round a
/// value to.
struct Band {
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    decimals: u8,
    available: bool,
}

impl Band {
    /// The number control `id`, its decimals those of its own slider row.
    fn of(definition: &ProcessingDefinition, state: &ToolState, id: &'static str) -> Option<Self> {
        let shown = control(state, id)?;
        let (Some(ControlKind::Number { min, max, step, .. }), ControlValue::Number(value)) =
            (definition.control(id).map(|c| c.kind), &shown.value)
        else {
            return None;
        };
        let decimals = definition
            .rows()
            .find_map(|row| match row {
                Row::Slider(slider) if slider.control == id => Some(slider.decimals),
                _ => None,
            })
            .unwrap_or(Slider::new(id).decimals);
        Some(Self {
            value: *value,
            min,
            max,
            step,
            decimals,
            available: shown.available,
        })
    }

    /// `value` as the band's row shows it, in its range.
    fn rounded(&self, value: f32) -> f32 {
        shown_as(f64::from(value), self.decimals, self.min, self.max)
    }
}

fn mark(mark: Option<Mark>) -> parts::Mark {
    match mark {
        Some(Mark::Kept) => parts::Mark::Kept,
        Some(Mark::Auto) => parts::Mark::Auto,
        None => parts::Mark::None,
    }
}

/// The design system's track for a definition's, over `span`, what the track spans in the
/// row's units: the lightness ramp's greys follow it. Saturation and luminance bands are
/// not drawn yet, so those tracks are plain (`docs/gui.md`, the renderer's gaps).
fn track(track: Track, (min, max): (f32, f32)) -> parts::Track {
    match track {
        Track::Temperature => parts::Track::temperature(),
        Track::Tint => parts::Track::tint(),
        Track::Hue => parts::Track::hue(),
        Track::Lightness => lightness_ramp(min, max),
        Track::Plain | Track::Saturation | Track::Luminance => parts::Track::Plain,
    }
}

#[cfg(test)]
mod tests;
