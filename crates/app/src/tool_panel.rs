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
//! - A slider row naming a lossless view's coordinate (decision 2) shows it as the session
//!   reports it, and sets, resets and keeps it as a control. While a change is pending,
//!   [`Pending::show`](crate::mirror::pending::Pending::show) moves the view's controls and
//!   its coordinates as the session will, through the tool's own `view` and `unview`, so a
//!   drag follows at once.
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
//! - Values, defaults and marks come from the mirror, a control that can change nothing on
//!   the photo, or that another control's value disables (decision 30), is drawn disabled
//!   as the mirror reports it, keeping its value, and everything the user does comes back
//!   as a [`Change`]: the session's commands, which the app sends through its pending
//!   values so a slider never jumps back, and the section's own state, which the app keeps.
//!   While a change is pending, [`Pending::show`](crate::mirror::pending::Pending::show)
//!   moves availability with the values, through the tool's own `available`.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_engine::session::{ControlValue, LabelValue, Mark, PickKeys, PickerRef, ToolState};
use apertrust_plugin::ImageContext;
use apertrust_tools::{
    ActionEnd, ButtonIcon, ChoiceStyle, Computed, ControlKind, Controls, End, Face, GroupKind,
    LineStart, ProcessingDefinition, ProcessingTool, PublishedValues, ReadoutDef, Row, Slider,
    ToolDefinition, Track, Unit, Widget, check, messages,
};
use apertrust_ui::components::{
    self as parts, ActionRow, ButtonsAction, ButtonsRow, Choice, ChoiceAction, EndAction, EndItem,
    IconButton, LineAction, LineRow, PickerAction, ReadoutRow, SectionAction, Segmented,
    SliderAction, SliderRow, Slot, ToggleRow, Wheel,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, popup, translator};
use eframe::egui;

use crate::actions::ActionId;
use crate::mirror::pending::{control, values};
use crate::settings::ToolSettings;

pub mod header;
pub use header::{
    Applied, Found, Head, Pressed, about, enable_said, header, layout_asked, pressed, reset_name,
    rocker, title,
};

pub mod picker_rows;
pub use picker_rows::{PICKING, Pickers, reference_photo};
use picker_rows::{
    PickerWords, last_pick_row, patches_row, pickers_row, readout_words, reference_row,
};

mod curves;
use curves::{curve_row, equalizer_row, hue_curve_row};

pub mod page;
pub use page::{Note, Rows, page};
pub(crate) use page::{follows_setting, tool_setting};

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

/// A patch's sRGB, 0 to 1, as the screen shows it.
fn colour(srgb: [f32; 3]) -> egui::Color32 {
    let [r, g, b] = srgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    egui::Color32::from_rgb(r, g, b)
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
