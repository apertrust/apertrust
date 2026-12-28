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

//! The changes the app has sent the session and no values report includes yet
//! ([`Pending`]), shown in the mirror as the session will report them, through the tool's
//! own pure functions, so a slider never jumps back (decision 17). A pure model: nothing
//! here draws.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_engine::session::{ControlState, ControlValue, CoordinateState, Mark, ToolState};
use apertrust_plugin::ImageContext;
use apertrust_tools::{Controls, PresetRow, ProcessingDefinition, ProcessingTool, View, check};

/// A change the app has sent the session and no values report includes yet, which the app
/// shows in its mirror until one does, so a slider never jumps back (decision 17).
#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    /// A control's new value, or a lossless view's coordinate's (`Command::SetControl`,
    /// or a remembered term a new crop's first change starts with, `crop::starting`'s
    /// and `crop::before_gesture`'s).
    Control {
        tool: &'static str,
        control: &'static str,
        value: ControlValue,
    },
    /// Several of a tool's controls set by one command (`Command::SetControls`), shown
    /// together before the ranges follow, as the session applies them, so a write of
    /// Crop's left and right margins never shows one clamped by the other's old value.
    Controls {
        tool: &'static str,
        values: Vec<(&'static str, ControlValue)>,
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
    /// A tool back to what it was before the gesture a slider popup cancelled
    /// (`Command::CancelGesture`): the state shown then, in place of what the gesture's
    /// changes showed.
    Cancelled {
        tool: &'static str,
        before: Box<ToolState>,
    },
    /// Every control of a tool back to its default, but for those its reset keeps
    /// (`Command::ResetTool`, `ProcessingTool::reset_keeps`).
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
            | Pending::Controls { tool, .. }
            | Pending::Reset { tool, .. }
            | Pending::Keep { tool, .. }
            | Pending::Cancelled { tool, .. }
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
    /// [`follow_ranges`]); and so do each preset row's matching option and the options the
    /// photo lists, with their labels, through the tool's pure `matching` and `listed`
    /// (decision 27, [`follow_presets`]).
    pub fn show(&self, tool: &dyn ProcessingTool, state: &mut ToolState, image: &ImageContext) {
        // The stage the session reports for a tool that reads one, as it hands it.
        let image = &*image.with_stage(state.stage);
        let definition = tool.definition();
        let before = values(state);
        match *self {
            Pending::Control {
                control, ref value, ..
            } => show_set(tool, state, control, value, image),
            Pending::Controls { ref values, .. } => {
                for (control, value) in values {
                    show_set(tool, state, control, value, image);
                }
            }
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
            Pending::Cancelled { ref before, .. } => state.clone_from(before),
            Pending::ResetTool { .. } => {
                // A control the reset keeps keeps its value, as Dynamic Range's method.
                for shown in &mut state.controls {
                    if !tool.reset_keeps().contains(&shown.control) {
                        shown.value = shown.default.clone();
                    }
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
        follow_presets(tool, state, &before, image);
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
pub(crate) fn values(state: &ToolState) -> Controls {
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    values
}

/// Every control's default for the photo as the session reports it in `state`, the tool's
/// defaults over its operations' (decision 173), which the app cannot work out itself.
pub(crate) fn defaults(state: &ToolState) -> Controls {
    let mut defaults = Controls::new();
    for shown in &state.controls {
        defaults.set(shown.control, shown.default.clone());
    }
    defaults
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

/// Shows each preset row's matching option and the options the photo lists, with their
/// labels, as the session will report them now that the values `state` shows have moved
/// from `before` (decision 27): where the tool's `matching` or `listed` answers otherwise
/// for them than for `before`, the new answer, as a label following a control does, a
/// match that moves taking its row's own Custom words with it (`custom`), and Custom's
/// words following the values while no option matches; every other as the session
/// reported it. A tool whose `matching`, `listed` or `custom` panics leaves
/// its rows as reported.
fn follow_presets(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    before: &Controls,
    image: &ImageContext,
) {
    let after = values(state);
    if after == *before {
        return;
    }
    let listed = |row: &PresetRow, values: &Controls| {
        if row.listed {
            tool.listed(row.id, values, image)
        } else {
            Vec::new()
        }
    };
    let moved = catch_unwind(AssertUnwindSafe(|| {
        let rows = tool.definition().preset_rows.iter();
        let moved = rows.map(|row| {
            let matching = tool.matching(row.id, &after, image);
            let moved = matching != tool.matching(row.id, before, image);
            // A row that says its own Custom, where no option matches, as the session does.
            let custom = (row.custom && matching.is_none())
                .then(|| tool.custom(row.id, &after, image))
                .flatten()
                .map(|args| (args.into_iter()).map(|(name, value)| (name.to_owned(), value)));
            let custom = custom.map(Iterator::collect);
            let now = listed(row, &after);
            let relabelled = now != listed(row, before);
            // Custom's words follow the values while no option matches, though the match
            // stays Custom.
            let matched = (moved || matching.is_none()).then_some((matching, custom));
            (row.id, matched, relabelled.then_some(now))
        });
        moved.collect::<Vec<_>>()
    }));
    let Ok(moved) = moved else {
        return;
    };
    for (id, matching, listed) in moved {
        let Some(shown) = state.presets.iter_mut().find(|shown| shown.preset == id) else {
            continue;
        };
        if let Some((matching, custom)) = matching {
            shown.matching = matching;
            shown.custom = custom;
        }
        if let Some(listed) = listed {
            shown.listed = listed;
        }
    }
}

pub(crate) fn control_mut<'s>(state: &'s mut ToolState, id: &str) -> Option<&'s mut ControlState> {
    state
        .controls
        .iter_mut()
        .find(|control| control.control == id)
}

/// Shows `control` set to `value` in `state`: a lossless view's coordinate through the
/// tool's `unview`, else the control itself, kept, its follow writes after it; either
/// turns a tool that is off on.
fn show_set(
    tool: &dyn ProcessingTool,
    state: &mut ToolState,
    control: &'static str,
    value: &ControlValue,
    image: &ImageContext,
) {
    let definition = tool.definition();
    match definition.coordinate(control) {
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
    }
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

pub(crate) fn control<'s>(state: &'s ToolState, id: &str) -> Option<&'s ControlState> {
    state.controls.iter().find(|control| control.control == id)
}

#[cfg(test)]
mod tests;
