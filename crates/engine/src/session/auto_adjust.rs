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

//! Auto adjust (decision 143; `docs/gui.md`, Auto adjust): [`Command::AutoAdjust`] runs
//! each named tool's own measure of the photo in the pipeline's order, each on the render
//! with the earlier ones' writes, what they write one change of source Auto.
//!
//! A tool's auto adjust that picks, [`AutoAdjust::Pick`], is its picker read once over
//! its default area, [`DEFAULT_AREA`], as [`PhotoModeCommand::Once`] reads it, so it
//! writes what the picker turned on there writes: the run starts each tool's one-shot pick
//! as the one before it is handled, and holds back the step each would make, so the run's
//! end makes one step per tool it wrote, sharing a batch, which Undo takes back whole.
//!
//! A tool's auto adjust that computes, [`AutoAdjust::Compute`], is its compute run over
//! its readouts (decision 147), measured on the render with the earlier tools' writes, in
//! the pipeline's order by the tool's own operation (decision 156): the tool is turned on
//! as a pick turns it on, its readouts are asked for the run, whether or not the client
//! asked for them, and once each reading is current the tool's [`ProcessingTool::apply`]
//! writes what it works out, held for the run's step. A tool that works out nothing is
//! left as it was, turned off again where the run turned it on. The run waits for the
//! readings across turns, as they arrive from the GPU. A tool is asked whether it is
//! ready with the readings current as its turn comes, none where none is.
//!
//! A tool the run leaves as it was, because it gives a reason it is not ready or because
//! its compute works out nothing or its reading never comes, is told to the client as an
//! [`Event::Notice`] ([`AUTO_ADJUST_SKIPPED`]), with the tool's reason in its words
//! ([`ProcessingTool::auto_adjust_ready`] gives it for the readings the compute had), so a
//! run that adjusts the other tools never leaves one unsaid. That holds for a tool whose
//! readouts the client does not ask for, as Colour calibration's with its section closed,
//! which the app holds no reading of.
//!
//! A tool whose picker, or compute, is unavailable for the reason a hand-back of its ends
//! ([`ProcessingDefinition::hand_back`]) first has the other tool's control set as
//! [`Command::SetControl`] sets it, with that tool's follow writes, held for the run's
//! step: White balance's in the handed-over state sets Colour calibration's Light to From
//! White balance, then writes its own, one change. A pick's is set before the pick, a
//! compute's once the compute has worked something out, and not where it works out
//! nothing (decision 156). A command naming two tools whose auto adjusts exclude each
//! other runs both, in the pipeline's order, as any other.
//!
//! [`Command::AutoAdjust`]: super::Command::AutoAdjust
//! [`Command::SetControl`]: super::Command::SetControl
//! [`ProcessingDefinition::hand_back`]: apertrust_tools::ProcessingDefinition::hand_back
//! [`PhotoModeCommand::Once`]: crate::picker::PhotoModeCommand::Once

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_plugin::ReadoutValue;
use apertrust_tools::messages::{AUTO_ADJUST_NOTHING, AUTO_ADJUST_SKIPPED};
use apertrust_tools::{AutoAdjust, ControlValue, NoReading, ProcessingTool, Reason};

use crate::edit::{self, ToolState, panic_message};
use crate::history::StepSource;
use crate::picker::{DEFAULT_AREA, PhotoModeRef, PickKeys};

use super::pickers::{PickerEffect, Start, check_settings};
use super::readouts::Readings;
use super::{AutoAdjustTool, Command, Engine, Event, SessionError, values};
use crate::jobs::Message;

/// The drag a run's owed answer waits for ([`super::pickers::Pickers::owed`]): none
/// completes it, so only the run's end answers the command.
pub(super) const RUN_END: u64 = u64::MAX;

/// The notice a run tells of `tool` left as it was, for the reason with message id `why`.
fn skipped(tool: &str, why: &str) -> Event {
    Event::Notice {
        message: Message::new(AUTO_ADJUST_SKIPPED)
            .with("tool", tool)
            .with("why", why),
    }
}

/// An auto adjust under way: the tools still to measure.
pub(super) struct Run {
    /// The command that asked for it: a refused pick names it, and no write before the
    /// run's end answers it.
    command: u64,
    /// The tools still to measure, in the pipeline's order, with their pickers' settings.
    queue: VecDeque<Entry>,
    /// The compute the run waits on the readings of, while it does.
    computing: Option<Computing>,
}

/// A tool's compute a run waits on.
struct Computing {
    tool: &'static dyn ProcessingTool,
    compute: &'static str,
    /// Its pickers' settings, which its readiness reads.
    settings: Vec<(&'static str, ControlValue)>,
    /// The tool as the edit held it before it was turned on for the compute, put back where
    /// it works out nothing or the run ends first: its own state alone, so what else the
    /// edit took in meanwhile, as a newer sidecar's, stays.
    before: ToolState,
}

/// A tool a run is to measure, with its pickers' settings.
type Entry = (
    &'static dyn ProcessingTool,
    Vec<(&'static str, ControlValue)>,
);

impl Engine {
    /// [`super::Command::AutoAdjust`]: refused as a one-shot pick is, then the first tool
    /// that can start started; with none, the command answered at once, nothing written.
    pub(super) fn auto_adjust(
        &mut self,
        tools: Vec<AutoAdjustTool>,
        events: &mut Vec<Event>,
    ) -> Result<PickerEffect, SessionError> {
        self.pickers_usable()?;
        self.edit_pickable()?;
        let mut queue = Vec::new();
        for AutoAdjustTool { tool, settings } in tools {
            let tool = edit::tool(&self.tools, tool)?;
            check_settings(tool.definition().pickers, &settings)?;
            queue.push((tool, settings));
        }
        // In the pipeline's order, each measured with what those before it wrote; a tool
        // with no auto adjust skipped.
        let at = |tool: &dyn ProcessingTool| {
            let definition = tool.definition();
            let operation = definition.auto_adjust?.operation(tool.owns())?;
            (self.operations.iter()).position(|op| op.manifest().id == operation)
        };
        queue.retain(|(tool, _)| at(*tool).is_some());
        queue.sort_by_key(|(tool, _)| at(*tool));
        // A picker on, or a run under way, ends first, and a slider's gesture under way as
        // a step of its own source, so the run's step holds only what the run writes.
        self.picker_off(events);
        self.end_gesture();
        let run = Run {
            command: self.applied,
            queue: queue.into(),
            computing: None,
        };
        // Owed an answer until the run ends, whatever its tools' picks write meanwhile.
        self.pickers.owed.push((run.command, RUN_END));
        match self.auto_adjust_next(run, events) {
            Some(effect) => Ok(effect),
            // Answered here, the edit reported held.
            None => {
                self.auto_adjust_over();
                Ok(PickerEffect::default())
            }
        }
    }

    /// Starts the run's next tool that can start, the run kept while it measures; `None`
    /// where none can.
    fn auto_adjust_next(&mut self, mut run: Run, events: &mut Vec<Event>) -> Option<PickerEffect> {
        while let Some((tool, settings)) = run.queue.pop_front() {
            if !self.auto_adjust_ready(tool, &settings, events) {
                continue;
            }
            let picker = match tool.definition().auto_adjust {
                Some(AutoAdjust::Pick(picker)) => picker,
                Some(AutoAdjust::Compute(compute)) => {
                    match self.auto_adjust_compute(tool, compute, settings) {
                        Ok((computing, effect)) => {
                            run.computing = Some(computing);
                            self.pickers.auto_adjust = Some(run);
                            return Some(effect);
                        }
                        Err(error) => {
                            let id = tool.definition().tool.id;
                            tracing::info!(target: "pipe", "auto adjust skips {id}: {error}");
                            continue;
                        }
                    }
                }
                None => continue,
            };
            let handed = match self.auto_adjust_hand_back(tool, picker.id) {
                Ok(handed) => handed,
                Err(error) => {
                    let id = tool.definition().tool.id;
                    tracing::info!(target: "pipe", "auto adjust skips {id}: {error}");
                    continue;
                }
            };
            let mode = PhotoModeRef::Tool {
                tool: tool.definition().tool.id,
                mode: picker.id,
            };
            let start = Start::Once(DEFAULT_AREA);
            let keys = PickKeys::default();
            match self.picker_on(mode, start, run.command, keys, settings, None, events) {
                Ok(mut effect) => {
                    effect.values |= handed;
                    effect.render |= handed;
                    self.pickers.auto_adjust = Some(run);
                    return Some(effect);
                }
                Err(error) => {
                    let id = tool.definition().tool.id;
                    tracing::info!(target: "pipe", "auto adjust skips {id}: {error}");
                }
            }
        }
        None
    }

    /// Starts `tool`'s compute: the tool turned on, its change held for the run's step, and
    /// its readouts asked for the run, the render to follow counting them.
    fn auto_adjust_compute(
        &mut self,
        tool: &'static dyn ProcessingTool,
        compute: &'static str,
        settings: Vec<(&'static str, ControlValue)>,
    ) -> Result<(Computing, PickerEffect), SessionError> {
        let id = tool.definition().tool.id;
        let before = (self.open.as_ref())
            .ok_or(SessionError::NotReady)?
            .edit
            .tool_state(id);
        let changed = self.turn_tool_on(tool, true)?;
        self.readouts.ask_run(tool);
        let computing = Computing {
            tool,
            compute,
            settings,
            before,
        };
        // Rendered even where the tool was on, so what the earlier tools wrote is counted.
        let effect = PickerEffect {
            values: changed,
            render: true,
            ..PickerEffect::default()
        };
        Ok((computing, effect))
    }

    /// Whether `tool`'s auto adjust can start over the edit as it stands, with the readings
    /// of its readouts current now ([`ProcessingTool::auto_adjust_ready`]), each with its
    /// value: one that cannot come is left to the run, which plans the edit it starts and
    /// leaves the tool as it was where the reading is absent then; a tool that panics
    /// there is not ready. A tool that gives a reason is told as [`AUTO_ADJUST_SKIPPED`] says.
    fn auto_adjust_ready(
        &self,
        tool: &dyn ProcessingTool,
        settings: &[(&'static str, ControlValue)],
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(open) = &self.open else {
            return false;
        };
        let definition = tool.definition();
        let readings: Vec<_> = (open.viewport.pipeline.as_ref().into_iter())
            .flat_map(|pipeline| {
                (definition.readouts.iter()).filter_map(|declared| {
                    let value = self
                        .readouts
                        .current(definition.tool.id, declared, pipeline)?;
                    Some((declared.id, Ok(value)))
                })
            })
            .collect();
        let id = tool.definition().tool.id;
        match self.auto_adjust_asked(tool, settings, &readings) {
            Some(Ok(())) => true,
            Some(Err(reason)) => {
                tracing::info!(target: "pipe", "auto adjust skips {id}: {}", reason.0);
                events.push(skipped(id, reason.0));
                false
            }
            None => false,
        }
    }

    /// `tool`'s [`ProcessingTool::auto_adjust_ready`] for `readings` over the edit as it
    /// stands; `None` where the tool panics, logged.
    fn auto_adjust_asked(
        &self,
        tool: &dyn ProcessingTool,
        settings: &[(&'static str, ControlValue)],
        readings: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> Option<Result<(), Reason>> {
        let open = self.open.as_ref()?;
        let asked = catch_unwind(AssertUnwindSafe(|| {
            let image = values::for_tool(
                tool,
                &open.edit,
                &self.tools,
                self.operations,
                &open.image,
                &open.base,
            );
            let values = open.edit.every(tool, &image, &open.base);
            tool.auto_adjust_ready(&values, &image, settings, readings)
        }));
        match asked {
            Ok(asked) => Some(asked),
            Err(panic) => {
                let id = tool.definition().tool.id;
                let message = panic_message(&*panic);
                tracing::warn!(target: "pipe", "tool {id}'s auto adjust not ready: {message}");
                None
            }
        }
    }

    /// Why a compute of `tool` that worked out nothing did, as the message id of its reason:
    /// the one `tool` gives for the readings it had, `readings`, each of its readouts'
    /// value or, where one never came, why it cannot come; else [`AUTO_ADJUST_NOTHING`].
    fn auto_adjust_why(
        &self,
        tool: &dyn ProcessingTool,
        settings: &[(&'static str, ControlValue)],
        readings: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> &'static str {
        match self.auto_adjust_asked(tool, settings, readings) {
            Some(Err(reason)) => reason.0,
            Some(Ok(())) | None => AUTO_ADJUST_NOTHING,
        }
    }

    /// What `tool`'s auto adjust hands back before it writes, where its picker or compute
    /// `id` is unavailable on the edit as it stands for the reason the hand-back ends
    /// ([`apertrust_tools::ProcessingDefinition::hand_back`]): the other tool's control
    /// set as [`Command::SetControl`] sets it, through that tool's own rules and follow
    /// writes, its step held for the run's end. Whether the edit changed; a tool that
    /// panics there hands nothing back.
    fn auto_adjust_hand_back(
        &mut self,
        tool: &dyn ProcessingTool,
        id: &str,
    ) -> Result<bool, SessionError> {
        let Some(open) = &self.open else {
            return Ok(false);
        };
        let why = catch_unwind(AssertUnwindSafe(|| {
            let image = values::for_tool(
                tool,
                &open.edit,
                &self.tools,
                self.operations,
                &open.image,
                &open.base,
            );
            let values = open.edit.every(tool, &image, &open.base);
            tool.unavailable(id, &values, &image)
        }))
        .unwrap_or(None);
        let Some((other, back)) = tool.definition().hand_back(why) else {
            return Ok(false);
        };
        let control = (edit::tool(&self.tools, other)?.definition())
            .control(back.control)
            .ok_or_else(|| edit::EditError::UnknownControl {
                tool: other,
                control: back.control.to_owned(),
            })?;
        let value = control
            .parse(back.option)
            .map_err(|source| edit::EditError::Control {
                tool: other,
                source,
            })?;
        let command = Command::SetControl {
            tool: other.to_owned(),
            control: back.control.to_owned(),
            value,
            done: true,
        };
        Ok(self.apply_command(command)?.render)
    }

    /// A run's one-shot pick handled: the next tool started, the picker off first with
    /// nothing saved; with none left, the run's end. Whether a run was under way.
    pub(super) fn auto_adjust_picked(&mut self, events: &mut Vec<Event>) -> bool {
        let Some(run) = self.pickers.auto_adjust.take() else {
            return false;
        };
        self.pickers.gesture = None;
        self.picker_off(events);
        match self.auto_adjust_next(run, events) {
            Some(effect) => self.auto_adjust_started(&effect, events),
            None => {
                self.auto_adjust_over();
                events.extend(self.history_event());
            }
        }
        true
    }

    /// What a tool started changed, told: the values, the frame, a picker's measure, and
    /// for a compute the readouts no render counted.
    fn auto_adjust_started(&mut self, effect: &PickerEffect, events: &mut Vec<Event>) {
        if effect.values
            && let Some(open) = &mut self.open
        {
            let values = open.values(self.operations, &self.tools, self.applied);
            events.push(Event::Values(values));
        }
        if effect.render {
            match self.render(std::time::Instant::now(), false, events) {
                Ok(Some(frame)) => events.push(Event::Frame(frame)),
                Ok(None) => {}
                Err(error) => events.push(Event::Failed(error)),
            }
        }
        self.probe_alone(events);
        if (self.pickers.auto_adjust.as_ref()).is_some_and(|run| run.computing.is_some()) {
            self.read_out_alone(events);
        }
    }

    /// Where a run waits for a compute's readings, handles them once each is current: the
    /// tool's writes set as [`Command::SetControls`] sets them, held for the run's step,
    /// or, where a reading never comes or the tool works out nothing, the tool left as it
    /// was; then the run's next tool started, or its end. Called every turn, as the readings
    /// arrive from the GPU.
    pub(super) fn auto_adjust_computed(&mut self, events: &mut Vec<Event>) {
        let mut dirty = false;
        while let Some(computing) =
            (self.pickers.auto_adjust.as_ref()).and_then(|run| run.computing.as_ref())
        {
            let (tool, compute) = (computing.tool, computing.compute);
            let id = tool.definition().tool.id;
            let Some(pipeline) = (self.open.as_ref())
                .and_then(|open| open.viewport.pipeline.as_ref())
                .filter(|pipeline| pipeline.rendered())
            else {
                return;
            };
            self.readouts.resolve(pipeline.plan());
            let readouts = tool.definition().readouts;
            let settings = &computing.settings;
            let (worked, why) = match self.readouts.readings(id, readouts, pipeline) {
                Readings::Pending => return,
                Readings::Absent(readings) => {
                    (None, Some(self.auto_adjust_why(tool, settings, &readings)))
                }
                Readings::Current(readings) => {
                    let worked = self.apply_compute(tool, compute, &readings);
                    let why = worked.is_none().then(|| {
                        let read: Vec<_> = (readings.iter())
                            .map(|&(id, value)| (id, Ok(value)))
                            .collect();
                        self.auto_adjust_why(tool, settings, &read)
                    });
                    (worked, why)
                }
            };
            if let Some(why) = why {
                tracing::info!(target: "pipe", "auto adjust leaves {id} as it was: {why}");
                events.push(skipped(id, why));
            }
            let Some(mut run) = self.pickers.auto_adjust.take() else {
                return;
            };
            let Some(computing) = run.computing.take() else {
                return;
            };
            self.readouts.drop_run();
            // Handed back only where it works something out (decision 156).
            let wrote = worked.map(|values| {
                dirty |= self.auto_adjust_hand_back(tool, compute)?;
                let command = Command::SetControls {
                    tool: id.to_owned(),
                    values,
                };
                self.apply_command(command)
            });
            match wrote {
                Some(Ok(effect)) => dirty |= effect.render,
                other => {
                    if let Some(Err(error)) = other {
                        tracing::info!(target: "pipe", "auto adjust skips {id}: {error}");
                    }
                    dirty |= self.auto_adjust_revert(id, computing.before);
                }
            }
            match self.auto_adjust_next(run, events) {
                Some(effect) => {
                    let effect = PickerEffect {
                        values: effect.values || dirty,
                        render: effect.render || dirty,
                        ..effect
                    };
                    dirty = false;
                    self.auto_adjust_started(&effect, events);
                }
                None => {
                    let effect = PickerEffect {
                        values: dirty,
                        render: dirty,
                        ..PickerEffect::default()
                    };
                    self.auto_adjust_started(&effect, events);
                    self.auto_adjust_over();
                    events.extend(self.history_event());
                    return;
                }
            }
        }
    }

    /// Puts back the tool `id` a compute turned on as it was. Whether the edit changed.
    fn auto_adjust_revert(&mut self, id: &str, before: ToolState) -> bool {
        let put_back = self.change(|edit, _, _, _, _| {
            edit.put_back(id, before);
            Ok(())
        });
        put_back.unwrap_or(false)
    }

    /// Ends a run under way, as a picker turning off, a command on the edit, a move
    /// through the history or the pickers' failure ends it: what it wrote so far its
    /// change, its step sent by the caller. Whether one was under way.
    pub(super) fn auto_adjust_end(&mut self) -> bool {
        let Some(run) = self.pickers.auto_adjust.take() else {
            return false;
        };
        // A tool turned on for a compute not yet worked out is left as it was.
        if let Some(computing) = run.computing {
            let id = computing.tool.definition().tool.id;
            self.auto_adjust_revert(id, computing.before);
        }
        self.pickers.gesture = None;
        self.auto_adjust_over();
        true
    }

    /// A run's end: what its tools wrote one step of source Auto, a step of each tool, and
    /// its command answered, by that step's save or, where it wrote nothing, by the edit
    /// reported held.
    fn auto_adjust_over(&mut self) {
        self.readouts.drop_run();
        self.pickers.owed.retain(|&(_, drag)| drag != RUN_END);
        self.step(StepSource::Auto, None);
        if self.needs_save() {
            self.save();
        } else if !self.unsaved() {
            self.save_held();
        }
    }

    /// Whether an auto adjust is under way: its steps wait for its end.
    pub(super) fn auto_adjusting(&self) -> bool {
        self.pickers.auto_adjust.is_some()
    }
}
