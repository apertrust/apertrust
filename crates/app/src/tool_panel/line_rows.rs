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

//! Line rows (decision 107): darktable's widgets packed in a box, a start and its end
//! items, pickers and actions; a control's line of icon buttons and a text action alone;
//! and what a tool's action at a row's end sends, run on the values shown.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_engine::session::{PhotoModeRef, ToolState};
use apertrust_plugin::ImageContext;
use apertrust_tools::{
    ActionEnd, ButtonIcon, ComputeEnd, Controls, End, Face, LineStart, ModeEnd,
    ProcessingDefinition, ProcessingTool, PublishedValues, ReadoutDef, Row, ViewEnd, messages,
};
use apertrust_ui::components::{
    self as parts, ActionRow, ButtonsAction, ButtonsRow, EndAction, EndItem, LineAction, LineRow,
    PickerAction,
};
use apertrust_ui::i18n::{Args, decimals};
use apertrust_ui::{Translator, popup};
use eframe::egui;

use crate::mirror::pending::{control, values};

use super::Change;
use super::picker_rows::{PickerWords, ReadoutWords, readout_words};
use super::processing::{Page, words_of};

/// A control's line of darktable's buttons, orientation's transform: the control's label,
/// a double-click resetting it, and its icon actions, by id and icon, each run on the
/// values shown.
pub(super) fn buttons_row(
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
            let values = values(state);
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
/// defaults included, and the computed values the session reported with them, on `image`
/// (decision 107): what the action is given of the rest of the edit, and nothing else. A fact
/// whose tool is not built, is off or gives none is left out, and so is one whose tool's
/// code panics: a tool that is off changes no other tool's result (decision 32), and the
/// tool's code never takes the UI thread down. An action reads a fact left out as darktable
/// does, Match Exposure Exposure's as 0.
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
        if !state.always_on && !state.enabled {
            continue;
        }
        let shown = values(state);
        let computed: Vec<(&str, f32)> = (state.computed.iter())
            .filter_map(|computed| Some((computed.id, computed.value?)))
            .collect();
        let value = catch_unwind(AssertUnwindSafe(|| {
            publisher.publish(fact.id, &computed, &shown, image)
        }));
        if let Ok(Some(value)) = value {
            read.set(*fact, value);
        }
    }
    read
}

/// What a button's action sends, as one change: each control `tool`'s action writes on
/// `values`, the values shown, and the facts it reads ([`published`]), one `SetControls`,
/// so several writes are one history step, the tool's follow writes run once over them
/// all; then the writes of each tool that follows the action
/// ([`apertrust_tools::ProcessingDefinition::follows_actions`]; decision 27), from the
/// values `states` show for it before the action, each tool's in a `SetControls` of its
/// own, in the same change. Each tool runs on `photo` with its own stage. A tool that is
/// off follows nothing, since its write would turn it on, and so does one whose code
/// panics: the tool's code never takes the UI thread down. Nothing on a photo open for
/// viewing only, nor for a tool or action the tools do not have.
pub fn action_writes(
    tools: &[&dyn ProcessingTool],
    states: &[ToolState],
    tool: &str,
    action: &str,
    values: &Controls,
    photo: &ImageContext,
    view_only: bool,
) -> Vec<(&'static str, Controls)> {
    if view_only {
        return Vec::new();
    }
    let image_of = |id: &str| {
        let state = states.iter().find(|state| state.tool == id);
        photo
            .with_stage(state.and_then(|state| state.stage))
            .into_owned()
    };
    let found = tools
        .iter()
        .find(|found| found.definition().tool.id == tool);
    let Some(found) = found else {
        return Vec::new();
    };
    let read = published(tools, states, tool, action, photo);
    let Some(own) = found.action(action, values, &read, &image_of(tool)) else {
        return Vec::new();
    };
    let mut writes = vec![(found.definition().tool.id, own)];
    for follower in tools {
        let definition = follower.definition();
        let follows = (definition.follows_actions.iter())
            .any(|found| found.tool == tool && found.action == action);
        let state = states.iter().find(|state| state.tool == definition.tool.id);
        let Some(state) = state.filter(|state| follows && state.enabled) else {
            continue;
        };
        let shown = crate::mirror::pending::values(state);
        let image = image_of(definition.tool.id);
        let after = catch_unwind(AssertUnwindSafe(|| {
            follower.after_action(tool, action, &shown, &image)
        }));
        if let Ok(Some(after)) = after
            && !after.is_empty()
        {
            writes.push((definition.tool.id, after));
        }
    }
    writes
}

/// An end item's promise followed by why it is drawn disabled: what it runs comes in a
/// later version (decision 107).
pub(crate) fn later(words: &apertrust_ui::Translator, promise: &str) -> String {
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("promise", promise);
    words.text_with("end-item-later", Some(&args))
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
        ButtonIcon::FreehandRotation => apertrust_ui::Icon::FreehandRotation,
        ButtonIcon::Straighten => apertrust_ui::Icon::Straighten,
        ButtonIcon::StructureVertical => apertrust_ui::Icon::StructureVertical,
        ButtonIcon::StructureHorizontal => apertrust_ui::Icon::StructureHorizontal,
        ButtonIcon::StructureRectangle => apertrust_ui::Icon::StructureRectangle,
        ButtonIcon::Landscape => apertrust_ui::Icon::Landscape,
        ButtonIcon::Portrait => apertrust_ui::Icon::Portrait,
        ButtonIcon::Crop => apertrust_ui::Icon::Crop,
        ButtonIcon::Wand => apertrust_ui::Icon::WandSparkles,
        ButtonIcon::Eye => apertrust_ui::Icon::Eye,
        ButtonIcon::PickToneEqualizer => apertrust_ui::Icon::PickToneEqualizer,
        ButtonIcon::PickArea => apertrust_ui::Icon::PickArea,
    }
}

/// Whether an end item is an icon action that runs, as a button row draws them.
pub(super) fn runs_with_icon(item: &End) -> bool {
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
pub(super) fn action_row(
    ui: &mut egui::Ui,
    page: &Page,
    action: &ActionEnd,
    changes: &mut Vec<Change>,
) {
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

/// A line of a one-shot picker's text button alone (`Picker::once`), drawn at the line's
/// start as a text action alone is, an `ActionRow`: never lit, since its picker is never
/// left on, and drawn disabled while the picker cannot start. A press reads the whole photo
/// once.
pub(super) fn once_row(
    ui: &mut egui::Ui,
    page: &Page,
    picker: &'static str,
    changes: &mut Vec<Change>,
) {
    let Some(EndWords::Once {
        label,
        full,
        promise,
        enabled,
        ..
    }) = page.once_words(picker)
    else {
        return;
    };
    let pressed = ActionRow::new(&label)
        .name(&full)
        .promise(&promise)
        .enabled(enabled)
        .show(ui);
    if pressed {
        changes.push(page.once_pressed(ui, picker));
    }
}

/// An end item as the panel draws it: a picker's button with its words, or an action's
/// words and whether it can run, and a menu button's items, each an action with its short
/// label and whether it can run; or a mode or a compute not built yet, drawn disabled with
/// its words, its tooltip saying it comes later.
pub(crate) enum EndWords {
    Picker(&'static str, PickerWords),
    /// A one-shot picker's button (`Picker::once`): its face, words, and whether it can
    /// start, never lit.
    Once {
        picker: &'static str,
        face: Face,
        label: String,
        full: String,
        promise: String,
        enabled: bool,
    },
    Mode(ModeWords),
    Later {
        face: Face,
        label: String,
        full: String,
        promise: String,
    },
    /// A built `Compute` end item (decision 107).
    Compute {
        compute: ComputeEnd,
        label: String,
        full: String,
        promise: String,
        enabled: bool,
    },
    Action {
        action: ActionEnd,
        label: String,
        full: String,
        promise: String,
        enabled: bool,
        items: Vec<(&'static str, String, bool)>,
        /// For an action drawn with an icon of each of two states, each state's words and
        /// the state the values are in, as the session reports it (`ActionState::on`);
        /// empty words and none otherwise.
        states: [String; 2],
        on: Option<bool>,
    },
    /// Show Tool, showing `tool` (decision 27).
    Show {
        tool: &'static str,
        label: String,
        full: String,
        promise: String,
    },
    /// A `View` end item (decision 107): an eye lit while the session reports its view on
    /// (`ToolState::view`), enabled while its tool renders, as the session takes it.
    View {
        view: ViewEnd,
        full: String,
        promise: String,
        on: bool,
        enabled: bool,
    },
}

/// An Adjust photo mode's button at a row's end (decision 124), a slider's quad or a line
/// row's end item: its cursor's name, its tip how to use it, or why it is drawn disabled;
/// lit while its photo mode is on, whichever door turned it on, and enabled while the
/// photo takes picks and gestures, as a picker's button is; drawn disabled until its photo
/// mode is built (decision 107).
pub(crate) struct ModeWords {
    pub(super) mode: ModeEnd,
    pub(super) name: String,
    pub(super) tip: String,
    pub(super) on: bool,
    pub(super) enabled: bool,
}

impl<'a> Page<'a> {
    /// The button of `mode`, an Adjust photo mode's end item, as it is drawn now, its tip
    /// its cursor's ([`crate::cursors::tool_how`]).
    pub(super) fn mode_words(&self, ctx: &egui::Context, mode: ModeEnd) -> ModeWords {
        let tool = self.tool.definition().tool.id;
        let how = crate::cursors::tool_how(self.words, tool, mode.id, ctx.os());
        let enabled = !mode.unported && self.pickers.enabled;
        let tip = match self.pickers.why {
            _ if mode.unported => later(self.words, &how),
            Some(why) if !enabled => why.to_owned(),
            _ => how,
        };
        let on = self.pickers.on
            == Some(PhotoModeRef::Tool {
                tool,
                mode: mode.id,
            });
        ModeWords {
            mode,
            name: self.words.text(&messages::cursor(tool, mode.id)),
            tip,
            on,
            enabled,
        }
    }

    /// The button of the one-shot picker `id` (`Picker::once`), if it is one and its tool
    /// draws its pickers: its picker's words, its tooltip why it cannot start where the
    /// photo or the tool's settings say, and whether it can, as a picker's button.
    pub(super) fn once_words(&self, id: &'static str) -> Option<EndWords> {
        let definition = self.tool.definition();
        let tool = definition.tool.id;
        let face = definition.picker(id)?.once?;
        if !self.pickers.drawn.contains(&tool) {
            return None;
        }
        let [label, full, promise, _, _] =
            messages::picker(tool, id).map(|id| self.words.text(&id));
        let blocked = self.picker_blocked(id);
        Some(EndWords::Once {
            picker: id,
            face,
            label,
            full,
            enabled: blocked.is_none(),
            promise: blocked.flatten().unwrap_or(promise),
        })
    }

    /// What pressing the one-shot picker `picker`'s button asks, with the keys held: one
    /// reading of the whole photo.
    pub(super) fn once_pressed(&self, ui: &egui::Ui, picker: &'static str) -> Change {
        Change::Once {
            tool: self.tool.definition().tool.id,
            picker,
            keys: crate::pickers::pick_keys(ui.input(|i| i.modifiers)),
        }
    }

    /// What pressing the button `mode` asks: its photo mode on, or off where it is on.
    pub(super) fn mode_pressed(&self, ui: &egui::Ui, mode: &ModeWords) -> Change {
        let action = if mode.on {
            PickerAction::Off
        } else {
            PickerAction::On { area: false }
        };
        self.pressed(ui, mode.mode.id, action)
    }

    /// Whether the action can run now: the photo takes edits, it is ported, and the tool's
    /// rule allows it on the values shown, as the session reports it with the tool's state
    /// and the pending display follows it (decision 107).
    pub(super) fn runs(&self, action: &ActionEnd) -> bool {
        self.runs_id(action.id, action.unported)
    }

    /// Whether the action `id`, a menu's item among them, can run now, as [`Self::runs`].
    pub(super) fn runs_id(&self, id: &str, unported: bool) -> bool {
        self.editable && !unported && self.allowed(id)
    }

    /// Whether the tool's rule allows the action `id` on the values shown, as the session
    /// reports it with the tool's state and the pending display follows it.
    pub(super) fn allowed(&self, id: &str) -> bool {
        let reported = (self.state.actions.iter()).find(|state| state.id == id);
        reported.is_none_or(|state| state.available)
    }

    /// Whether the compute `id` can run now: the photo takes edits, the tool is on, its rule
    /// allows it, and a reading of each of the tool's readouts has come, newer than any
    /// compute of the tool pressed, whose writes the session counts again (decision 107).
    pub(super) fn computes(&self, id: &str) -> bool {
        let definition = self.tool.definition();
        let read = (definition.readouts.iter())
            .all(|readout| self.readouts.reading(definition.tool.id, readout.id));
        let fresh = !self.readouts.waiting(definition.tool.id);
        self.editable && self.state.enabled && self.allowed(id) && read && fresh
    }

    /// What pressing the action `id` asks: the tool's action on the values shown.
    pub(super) fn run(&self, id: &'static str) -> Change {
        Change::Action {
            tool: self.tool.definition().tool.id,
            action: id,
            values: values(self.state),
        }
    }

    /// The end items `end` as the panel draws them, each with its words; a picker's only
    /// where its tool draws its pickers.
    pub(super) fn end_words(&self, ctx: &egui::Context, end: &[End]) -> Vec<EndWords> {
        let tool = self.tool.definition().tool.id;
        end.iter()
            // An action with no button is run from the tool's ⋯, never drawn.
            .filter(|item| !matches!(item.action(), Some(action) if action.face == Face::Hidden))
            .filter_map(|item| match *item {
                End::Picker(id) => self.once_words(id).or_else(|| {
                    self.button(ctx, id)
                        .map(|(id, words)| EndWords::Picker(id, words))
                }),
                // A slider's alone, which its row draws in the quad's place.
                End::Warning(_) => None,
                End::Mode(mode) => Some(EndWords::Mode(self.mode_words(ctx, mode))),
                End::Show(shown) => {
                    let [label, full, promise] =
                        messages::show(tool, shown).map(|id| self.words.text(&id));
                    Some(EndWords::Show {
                        tool: shown,
                        label,
                        full,
                        promise,
                    })
                }
                End::View(view) => {
                    let [_, full, promise, _] =
                        messages::view(tool, view.id).map(|id| self.words.text(&id));
                    Some(EndWords::View {
                        view,
                        full,
                        promise,
                        on: self.state.view == Some(view.id),
                        enabled: self.state.enabled && !self.state.hidden,
                    })
                }
                End::Compute(compute) => {
                    let [label, full, promise] =
                        messages::action(tool, compute.id).map(|id| self.words.text(&id));
                    Some(if compute.unported {
                        EndWords::Later {
                            face: compute.face,
                            label,
                            full,
                            promise: later(self.words, &promise),
                        }
                    } else {
                        EndWords::Compute {
                            compute,
                            label,
                            full,
                            promise,
                            enabled: self.computes(compute.id),
                        }
                    })
                }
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
                    let states = match action.face {
                        Face::Either(..) => {
                            messages::action_states(tool, action.id).map(|id| self.words.text(&id))
                        }
                        Face::Icon(_) | Face::Text | Face::Hidden => [String::new(), String::new()],
                    };
                    let on = (self.state.actions.iter())
                        .find(|state| state.id == action.id)
                        .and_then(|state| state.on);
                    Some(EndWords::Action {
                        action,
                        label,
                        full,
                        promise,
                        enabled: self.runs(&action),
                        items,
                        states,
                        on,
                    })
                }
            })
            .collect()
    }

    /// What pressing the end item `words[index]` asks, as `pressed` says.
    pub(super) fn end_change(
        &self,
        ui: &egui::Ui,
        words: &[EndWords],
        (index, pressed): (usize, EndAction),
    ) -> Option<Change> {
        match (words.get(index)?, pressed) {
            (EndWords::Picker(picker, _), EndAction::Picker(action)) => {
                Some(self.pressed(ui, picker, action))
            }
            (EndWords::Once { picker, .. }, EndAction::Pressed) => {
                Some(self.once_pressed(ui, picker))
            }
            (EndWords::Mode(mode), EndAction::Pressed) => Some(self.mode_pressed(ui, mode)),
            (EndWords::Action { action, .. }, EndAction::Pressed) => Some(self.run(action.id)),
            (EndWords::Show { tool, .. }, EndAction::Pressed) => Some(Change::Show { tool }),
            // Pressed again, it turns off.
            (EndWords::View { view, on, .. }, EndAction::Pressed) => Some(Change::View {
                tool: self.tool.definition().tool.id,
                view: (!on).then_some(view.id),
            }),
            (EndWords::Compute { compute, .. }, EndAction::Pressed) => Some(Change::Compute {
                tool: self.tool.definition().tool.id,
                compute: compute.id,
            }),
            // A menu's item, one of its own actions.
            (EndWords::Action { items, .. }, EndAction::Chosen(chosen)) => items
                .iter()
                .find(|(item, _, runs)| *item == chosen && *runs)
                .map(|(item, _, _)| self.run(item)),
            _ => None,
        }
    }
}

/// A button of `face` with no menu and no states: a text button of `label`, or an icon
/// button. An icon of each of two states comes only with an action
/// (`ProcessingDefinition::check`): its first, should another declare one.
fn face_item<'w>(
    face: Face,
    label: &'w str,
    name: &'w str,
    promise: &'w str,
    enabled: bool,
) -> EndItem<'w> {
    match face {
        // A hidden action has no end item: `end_words` leaves it out.
        Face::Text | Face::Hidden => EndItem::Text {
            label,
            name,
            promise: Some(promise),
            enabled,
        },
        Face::Icon(face) | Face::Either(face, _) => EndItem::Icon {
            icon: icon(face),
            name,
            promise: Some(promise),
            enabled,
        },
    }
}

/// A slider row's quad for its end item `words`: a view's eye, lit while its view is on, or a
/// compute's icon, drawn disabled while its compute is not built or cannot run; none for
/// any other end item, which a slider draws otherwise or not at all.
pub(super) fn slider_quad(words: &EndWords) -> Option<apertrust_ui::components::Quad<'_>> {
    let (icon, name, tip, active, enabled, shows) = match words {
        EndWords::View {
            full,
            promise,
            on,
            enabled,
            ..
        } => (icon(ButtonIcon::Eye), full, promise, *on, *enabled, true),
        EndWords::Compute {
            compute,
            full,
            promise,
            enabled,
            ..
        } => (
            face_icon(compute.face)?,
            full,
            promise,
            false,
            *enabled,
            false,
        ),
        EndWords::Later {
            face,
            full,
            promise,
            ..
        } => (face_icon(*face)?, full, promise, false, false, false),
        _ => return None,
    };
    Some(apertrust_ui::components::Quad {
        icon,
        name,
        active,
        enabled,
        tip: Some(tip),
        shows,
    })
}

/// The icon of a button's `face`, none for a text button or a hidden one.
fn face_icon(face: Face) -> Option<apertrust_ui::Icon> {
    match face {
        Face::Icon(face) | Face::Either(face, _) => Some(icon(face)),
        Face::Text | Face::Hidden => None,
    }
}

/// The design system's end items for `words`, in order.
pub(super) fn end_items<'w>(words: &'w [EndWords]) -> Vec<EndItem<'w>> {
    words
        .iter()
        .map(|words| match words {
            EndWords::Picker(_, button) => EndItem::Picker(button.button()),
            EndWords::Once {
                face,
                label,
                full,
                promise,
                enabled,
                ..
            } => face_item(*face, label, full, promise, *enabled),
            // Showing a tool edits nothing, so it shows on a photo open for viewing only.
            EndWords::Show {
                label,
                full,
                promise,
                ..
            } => EndItem::Text {
                label,
                name: full,
                promise: Some(promise),
                enabled: true,
            },
            EndWords::Mode(mode) => EndItem::Mode {
                icon: icon(mode.mode.icon),
                name: &mode.name,
                tip: &mode.tip,
                on: mode.on,
                enabled: mode.enabled,
            },
            // Lit while it is on, as a mode's button; showing edits nothing, so it shows on a
            // photo open for viewing only.
            EndWords::View {
                full,
                promise,
                on,
                enabled,
                ..
            } => EndItem::Mode {
                icon: icon(ButtonIcon::Eye),
                name: full,
                tip: promise,
                on: *on,
                enabled: *enabled,
            },
            EndWords::Later {
                face,
                label,
                full,
                promise,
            } => face_item(*face, label, full, promise, false),
            EndWords::Compute {
                compute,
                label,
                full,
                promise,
                enabled,
            } => face_item(compute.face, label, full, promise, *enabled),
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
                    Face::Text | Face::Either(..) | Face::Hidden => ButtonIcon::PrimariesMenu,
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
                states,
                on,
                ..
            } => match action.face {
                Face::Either(first, second) => EndItem::Either {
                    icons: [icon(first), icon(second)],
                    states: [&states[0], &states[1]],
                    name: full,
                    promise: Some(promise),
                    on: *on,
                    enabled: *enabled,
                },
                Face::Icon(face) => EndItem::Icon {
                    icon: icon(face),
                    name: full,
                    promise: Some(promise),
                    enabled: *enabled,
                },
                Face::Text | Face::Hidden => EndItem::Text {
                    label,
                    name: full,
                    promise: Some(promise),
                    enabled: *enabled,
                },
            },
        })
        .collect()
}

/// The warning a warning line shows ([`LineStart::Warning`], decision 27): the first of
/// `ids` the session reports on with the tool's state (`ToolState::warnings`), none while
/// none is, the line then hidden.
pub(crate) fn shown_warning(state: &ToolState, ids: &[&'static str]) -> Option<&'static str> {
    (ids.iter().copied()).find(|id| (state.warnings.iter()).any(|w| w.id == *id && w.on))
}

/// The words of each warning line on in `states` (decision 27), each said once though
/// several tools show it, as White Balance and Colour Calibration both say White Balance
/// is applied twice: what screen readers hear as the photo opens. A line an operation's note
/// turns on ([`ProcessingTool::noted`]) is left out: it is a live region of its own, said as
/// it begins, whenever that is.
pub(crate) fn warnings_said(
    tools: &[&dyn ProcessingTool],
    states: &[ToolState],
    words: &Translator,
) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    for tool in tools {
        let definition = tool.definition();
        let id = definition.tool.id;
        let Some(state) = states.iter().find(|state| state.tool == id) else {
            continue;
        };
        for row in definition.rows() {
            let Row::Line {
                start: LineStart::Warning(ids),
                ..
            } = row
            else {
                continue;
            };
            // A warning a note turns on is a live region of its own, said as it appears.
            if let Some(on) = shown_warning(state, ids).filter(|on| !tool.noted().contains(on)) {
                let [text, _] = messages::line_warning(id, on);
                let text = words.text(&text);
                if !said.contains(&text) {
                    said.push(text);
                }
            }
        }
    }
    said
}

/// The Input and Output of `at`, the point at hand on the curve above, in percent to a
/// tenth, each a dash with none, each as wide as its widest so the labels never move
/// (`LineStart::CurveReadout`; `docs/tools/curves.md`, Under the curve).
fn curve_readout(words: &Translator, at: Option<(f32, f32)>) -> [ReadoutWords; 2] {
    let text = |id: &str, value: Option<f32>| match value {
        Some(value) => {
            let mut args = Args::new();
            args.set("value", decimals(parts::percent(value), 1));
            words.text_with(id, Some(&args))
        }
        None => words.text(&format!("{id}-none")),
    };
    let readout = |id: &str, value: Option<f32>| ReadoutWords {
        text: text(id, value),
        promise: words.text(&format!("{id}-promise")),
        swatch: None,
        widest: vec![text(id, Some(1.0)), text(id, None)],
    };
    [
        readout("curve-readout-input", at.map(|(x, _)| x)),
        readout("curve-readout-output", at.map(|(_, y)| y)),
    ]
}

/// A line of darktable's widgets packed in a box, of any shape the three rows before it
/// did not draw (decision 107): its start, a plain group's words, a control's reset label,
/// readouts, Curves' readout or a warning, and its end items, pickers, actions, a photo mode's button and
/// Show Tool, as a `LineRow`.
pub(super) fn line_row(
    ui: &mut egui::Ui,
    page: &Page,
    start: &LineStart,
    readouts: &[ReadoutDef],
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
    // A warning a note turns on is said as it appears (`ProcessingTool::noted`).
    let warning = match start {
        LineStart::Warning(ids) => shown_warning(page.state, ids).map(|id| {
            let live = page.tool.noted().contains(&id);
            (
                messages::line_warning(tool, id).map(|id| page.words.text(&id)),
                live,
            )
        }),
        _ => None,
    };
    let mut shown: Vec<ReadoutWords> = (readouts.iter())
        .filter_map(|def| readout_words(page, tool, def))
        .collect();
    if matches!(start, LineStart::CurveReadout) {
        shown.extend(curve_readout(page.words, page.curve_at.get()));
    }
    let shown = (!shown.is_empty()).then_some(shown);
    let words = page.end_words(ui.ctx(), end);
    // A spread line's pickers, each after its label.
    let spread: Option<Vec<String>> = matches!(start, LineStart::Spread).then(|| {
        (words.iter())
            .map(|item| match item {
                EndWords::Picker(id, _) => page.words.text(&messages::picker(tool, id)[0]),
                _ => String::new(),
            })
            .collect()
    });
    let line_start = match (&warning, &control_words, &label, &shown) {
        _ if spread.is_some() => {
            parts::LineStart::Spread((spread.iter().flatten()).map(String::as_str).collect())
        }
        (Some(([text, tip], live)), ..) => parts::LineStart::Warning {
            text,
            tip,
            live: *live,
        },
        (None, Some(([label, full, promise], enabled, _)), _, _) => parts::LineStart::Control {
            label,
            name: full,
            promise: Some(promise),
            enabled: *enabled,
        },
        (None, None, Some(label), _) => parts::LineStart::Label(label),
        (None, None, None, Some(shown)) => parts::LineStart::Readouts(
            (shown.iter())
                .map(|shown| parts::LineReadout {
                    text: &shown.text,
                    promise: &shown.promise,
                    swatch: (shown.swatch.as_ref()).map(|(colour, tip)| (*colour, tip.as_str())),
                    widest: &shown.widest,
                })
                .collect(),
        ),
        (None, None, None, None) => parts::LineStart::None,
    };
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

#[cfg(test)]
mod tests;
