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

//! The open photo's values (decision 28), what [`Event::Values`] tells of each tool: its
//! controls with their ranges and the options the photo lists (decision 30), its rows on
//! the photo (decision 88), what an operation computes from it (decision 87), its preset
//! rows, readouts, actions and warnings (decision 107), the values its lines of fields
//! work out, its lossless views and its notes (decision 171, [`super::notes`]).
//!
//! [`Event::Values`]: super::Event::Values

use std::any::Any;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use apertrust_plugin::{ImageContext, ImageDesc, Operation, ParamValues};
use apertrust_tools::check;
use apertrust_tools::{
    Base, ControlKind, Controls, Mark, ProcessingDefinition, ProcessingTool, Row, Setting,
    ToolValues,
};

use super::{
    ActionState, ComputedState, ControlState, CoordinateState, Open, PresetState, ReadoutState,
    StyleState, ToolState, UnavailableState, Values, WarningState, WorkedState, notes, photo_mode,
};
use crate::edit::{self, Edit, panic_message};
use crate::pipeline::{self, Limits, Pipe, Plan};

/// The tools whose code failed as the open photo's values were reported, each warned of
/// once for the photo, by what failed.
#[derive(Default)]
pub(super) struct Failed {
    /// The tools whose preset rows panicked.
    pub(super) presets: BTreeSet<&'static str>,
    /// The tools whose readouts panicked.
    pub(super) readouts: BTreeSet<&'static str>,
    /// The tools whose worked fields panicked.
    pub(super) worked: BTreeSet<&'static str>,
    /// The tools whose actions' availability panicked (decision 107).
    pub(super) actions: BTreeSet<&'static str>,
    /// The tools whose warnings' check panicked (decision 107).
    pub(super) warnings: BTreeSet<&'static str>,
    /// The tools whose availability panicked (decision 30).
    pub(super) available: BTreeSet<&'static str>,
    /// The tools whose reasons for what is unavailable panicked (decision 27).
    pub(super) unavailable: BTreeSet<&'static str>,
    /// The tools whose ranges failed (decision 30).
    pub(super) ranges: BTreeSet<&'static str>,
    /// The tools whose views failed.
    pub(super) views: BTreeSet<&'static str>,
}

impl Failed {
    /// A warning that the tool `id`'s readouts, of its state or of a photo mode's reading,
    /// read none as its code panicked with `panic`, the first time for the photo.
    pub(super) fn readouts_panicked(&mut self, id: &'static str, panic: &(dyn Any + Send)) {
        if self.readouts.insert(id) {
            let message = panic_message(panic);
            tracing::warn!(target: "pipe", "tool {id}'s readouts read none: {message}");
        }
    }
}

/// The export plans of one values report, each of the edit's instances up to an
/// operation, so what an operation computes (decision 87) and the notes of the instances
/// up to it (decision 171) share one. Made for each report, never kept.
pub(super) struct UpTo<'a, 'o> {
    pub(super) instances: &'a [pipeline::Instance<'o>],
    pub(super) image: &'a ImageContext,
    sensor: ImageDesc,
    /// Each plan made, by the operation it is planned up to; `None` where it failed.
    planned: Vec<(&'static str, Option<Plan>)>,
}

impl<'a, 'o> UpTo<'a, 'o> {
    pub(super) fn new(
        instances: &'a [pipeline::Instance<'o>],
        image: &'a ImageContext,
        sensor: ImageDesc,
    ) -> Self {
        UpTo {
            instances,
            image,
            sensor,
            planned: Vec::new(),
        }
    }

    /// The first of the instances of `operation`.
    pub(super) fn instance(&self, operation: &str) -> Option<&'a pipeline::Instance<'o>> {
        let instances = self.instances;
        (instances.iter()).find(|instance| instance.operation.manifest().id == operation)
    }

    /// The plan of the instances up to `operation`'s, at its slot, as an export plans them,
    /// so on the levels rawprepare leaves, planned once a report. `None` where the edit plans
    /// no instance of the operation, or the plan fails.
    pub(super) fn plan(&mut self, operation: &str) -> Option<&Plan> {
        if let Some(at) = (self.planned.iter()).position(|(id, _)| *id == operation) {
            return self.planned[at].1.as_ref();
        }
        let target = self.instance(operation)?;
        let slot = target.slot();
        let before: Vec<pipeline::Instance> = (self.instances.iter())
            .filter(|instance| instance.slot().pipeline_order(&slot).is_le())
            .cloned()
            .collect();
        let start = Instant::now();
        let plan = pipeline::plan(
            &before,
            self.image,
            self.sensor,
            Pipe::Export,
            &Limits::NONE,
        );
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let id = target.operation.manifest().id;
        tracing::trace!(target: "perf", "values: planned to {id} in {ms:.3} ms");
        self.planned.push((id, plan.ok()));
        self.planned.last()?.1.as_ref()
    }
}

/// What the off tools' field lists are cut to, read as if each tool were on
/// ([`lists_read`]), kept on the open photo from one values report to the next while the
/// tool's own values stay as they were. The edit built with the tool on and planned up to
/// the read's operation costs up to about a millisecond on the M4, which every drag step
/// of another tool would pay again for the same answer. Made afresh with the photo, and
/// where its decode's context replaces the metadata's, as the tool's defaults and its
/// operation's read both.
///
/// The key assumes a list reads only its tool's parameters, which its own values set over
/// the photo's defaults: Lens correction's range reads only the camera and the lens it
/// names. Another tool's values reach the read only through the plan up to its operation,
/// which leaves those parameters as they are: at most they make that plan fail or succeed
/// again, where a read afresh and the kept one differ, none against the lens's range
/// either way, until the tool's own values change. A later change of the
/// context, a raw's histogram counted or another warp interpolator, feeds none of them.
#[derive(Default)]
pub(super) struct OffLists {
    /// The last report's reads, a tool each.
    kept: Vec<OffList>,
    /// How many times the edit was built with a tool on for its lists.
    #[cfg(test)]
    pub(super) built: usize,
}

/// One off tool's list reads as a values report made them.
struct OffList {
    tool: &'static str,
    /// The tool's own values in the edit then.
    own: Option<ToolValues>,
    /// Each list's computed value by the row of the tool's computed values.
    reads: Vec<(usize, Option<f32>)>,
}

impl OffLists {
    /// The reads kept for `tool` while its own values are still `own` and its lists read
    /// the same `rows`, taken out of the last report's.
    fn take(&mut self, tool: &str, own: Option<&ToolValues>, rows: &[usize]) -> Option<OffList> {
        let at = self.kept.iter().position(|kept| {
            kept.tool == tool
                && kept.own.as_ref() == own
                && kept
                    .reads
                    .iter()
                    .map(|&(row, _)| row)
                    .eq(rows.iter().copied())
        })?;
        Some(self.kept.swap_remove(at))
    }
}

/// What `operation` computes as `id` from the photo as `plans`' instances render it
/// (`Operation::computed`, decision 87): its parameters over its defaults on its input as
/// an export plans the operations up to it, so on the levels rawprepare leaves, or on the
/// plan's output where the plan leaves it out as having nothing to do. `None` where the
/// edit plans no instance of the operation, or the plan fails.
pub(super) fn computed(plans: &mut UpTo, id: &str, operation: &str) -> Option<f32> {
    let target = plans.instance(operation)?;
    let image = plans.image;
    let plan = plans.plan(operation)?;
    let at = (plan.operations.iter()).position(|planned| planned.id == operation);
    let input = match at {
        Some(0) => plan.input,
        Some(at) => plan.operations[at - 1].output_desc,
        None => plan.output().1,
    };
    let params = resolved(target, image)?;
    target.operation.computed(id, &params, image, &input)
}

/// `instance`'s parameters over its operation's defaults for `image`; `None` where they do
/// not resolve, as the plan then fails.
pub(super) fn resolved(instance: &pipeline::Instance, image: &ImageContext) -> Option<ParamValues> {
    let operation = instance.operation;
    let defaults = operation.defaults(image);
    operation
        .schema()
        .resolve_over(&defaults, &instance.params)
        .ok()
}

/// Whether `id` is a value one of `definition`'s field lists is cut to
/// ([`apertrust_tools::FieldList::reads`]): the only computed values the values report
/// reads as if the tool were on while it is off.
fn lists_read(definition: &ProcessingDefinition, id: &str) -> bool {
    let lists = (definition.rows()).flat_map(|row| match row {
        Row::Fields(fields) => fields.fields,
        _ => &[],
    });
    let mut reads = lists
        .filter_map(|field| field.of.list())
        .flat_map(|list| list.reads);
    reads.any(|read| read.id == id)
}

/// The options each choice of `tools` lists on `image`, by tool and control
/// (decision 30): [`edit::listed`], every option where a tool's code panics or gives a
/// list that does not hold together, warned of once for the photo.
pub(super) fn listed_options(
    tools: &[&'static dyn ProcessingTool],
    image: &ImageContext,
    base: &Base,
) -> BTreeMap<(&'static str, &'static str), Vec<&'static str>> {
    let mut lists = BTreeMap::new();
    for &tool in tools {
        let id = tool.definition().tool.id;
        let choices = tool.definition().controls.iter();
        for control in choices.filter(|c| matches!(c.kind, ControlKind::Choice { .. })) {
            let (listed, failed) = edit::listed(tool, control, image, base);
            if let Some(message) = failed {
                let control = control.id;
                tracing::warn!(target: "pipe", "tool {id}'s {control} lists every option: {message}");
            }
            lists.insert((id, control.id), listed);
        }
    }
    lists
}

/// What `image` shows of each control's row of `tools`, by tool and control
/// (decision 88): [`edit::photo_rows`], every row shown with no value where a tool's code
/// panics, warned of once for the photo.
pub(super) fn photo_rows(
    tools: &[&'static dyn ProcessingTool],
    image: &ImageContext,
) -> BTreeMap<(&'static str, &'static str), edit::PhotoRow> {
    let mut shown = BTreeMap::new();
    for &tool in tools {
        let definition = tool.definition();
        let (rows, failed) = edit::photo_rows(tool, image);
        if let Some(message) = failed {
            let id = definition.tool.id;
            tracing::warn!(target: "pipe", "tool {id}'s rows all shown, no values: {message}");
        }
        for (control, row) in definition.controls.iter().zip(rows) {
            shown.insert((definition.tool.id, control.id), row);
        }
    }
    shown
}

/// Whether the photo is turned a quarter after `tool`'s operation, its first owned one, as
/// `instances` plan it on `image` ([`super::ToolState::turned`]): darktable's `isflipped`
/// (`ashift.c:3452-3476`), the vector from (0, 0) to the far corner of the operation's
/// input, mapped forward through every geometry after the operation, at 90° ± 45° to
/// itself. The photo's own quarter turn ([`turned_by_exif`]) where the geometries cannot be
/// worked out; false for a tool that owns no operation.
pub(super) fn turned(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    instances: &[pipeline::Instance],
    image: &ImageContext,
) -> bool {
    let Some((before, through)) = place(tool, operations, instances) else {
        return false;
    };
    let (Ok(all), Ok(upto), Ok(input)) = (
        pipeline::geometries(instances, image),
        pipeline::geometries(&instances[..through], image),
        pipeline::extent(&instances[..before], image),
    ) else {
        return turned_by_exif(image);
    };
    let corner = input.map(|side| side as f32);
    let mut points = [[0.0, 0.0], corner];
    for (input, geometry) in &all[upto.len()..] {
        points = points.map(|point| geometry.forward(*input, point).unwrap_or(point));
    }
    let output = [points[1][0] - points[0][0], points[1][1] - points[0][1]];
    let length = |v: [f32; 2]| v[0].hypot(v[1]);
    let cos = (corner[0] * output[0] + corner[1] * output[1]) / (length(corner) * length(output));
    let alpha = cos.clamp(-1.0, 1.0).acos();
    let pi = std::f32::consts::PI;
    ((alpha + pi) % pi - pi / 2.0).abs() < pi / 4.0
}

/// Where `tool`'s first owned operation falls among `instances`: how many come before it,
/// and how many up to it, itself among them; `None` for a tool that owns no operation. At
/// the slot its instance runs at where one is planned (decision 151), else its first.
fn place(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    instances: &[pipeline::Instance],
) -> Option<(usize, usize)> {
    let owned = tool.owns().first().map(|owned| owned.operation)?;
    let planned = (instances.iter()).find(|instance| instance.operation.manifest().id == owned);
    let slot = match planned {
        Some(instance) => instance.slot(),
        None => (operations.iter())
            .find(|operation| operation.manifest().id == owned)
            .map(|operation| operation.manifest().slot)?,
    };
    let order = |instance: &pipeline::Instance| instance.slot().pipeline_order(&slot);
    let before = instances.iter().filter(|i| order(i).is_lt()).count();
    let through = instances.iter().filter(|i| order(i).is_le()).count();
    Some((before, through))
}

/// The stage `tool`'s first owned operation reads, its size at full resolution, as
/// `instances` plan it on `image` ([`ImageContext::stage`]): crop's input, the developed
/// image as Orientation turns it. Only for a tool that reads it
/// (`ProcessingDefinition::reads_stage`); `None` for any other, and where the operations
/// before it cannot be worked out.
pub(super) fn stage(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    instances: &[pipeline::Instance],
    image: &ImageContext,
) -> Option<[u32; 2]> {
    if !tool.definition().reads_stage {
        return None;
    }
    let (before, _) = place(tool, operations, instances)?;
    pipeline::extent(&instances[..before], image).ok()
}

/// `image` for `tool`'s pure functions over `edit`, as the session hands them, and the
/// CLI's `edit` and `export` with it: with what White balance applies and the stage it
/// reads, as `edit`'s instances plan them over `base` (`with_white_balance`, `stage`).
pub fn for_tool<'a>(
    tool: &dyn ProcessingTool,
    edit: &Edit,
    tools: &[&dyn ProcessingTool],
    operations: &[&dyn Operation],
    image: &'a ImageContext,
    base: &Base,
) -> Cow<'a, ImageContext> {
    let instances = edit::instances_over(edit, operations, tools, image, base).instances;
    let image = with_white_balance(image, &instances);
    let stage = stage(tool, operations, &instances, &image);
    Cow::Owned(image.with_stage(stage).into_owned())
}

/// `image` for the tools, with what White balance applies in `instances`, as the
/// operations after it read it, and where Colour calibration takes its light in them
/// (decision 27): darktable's `pipe->wb`, which Colour calibration's follow writes,
/// readout and measure pick read, and its `_cat_source`, which White balance's page reads.
/// The photo's own where the instances cannot be planned.
pub(super) fn with_white_balance(
    image: &ImageContext,
    instances: &[pipeline::Instance],
) -> ImageContext {
    let applied = pipeline::applied_white_balance_in(instances, image);
    let cat_source = pipeline::cat_source_in(instances, image);
    ImageContext {
        applied_white_balance: applied.unwrap_or(image.applied_white_balance),
        cat_source: cat_source.unwrap_or(image.cat_source),
        ..image.clone()
    }
}

/// Whether the photo's own orientation turns it a quarter, clockwise or anticlockwise: what
/// darktable's `reload_defaults` guesses `isflipped` from before its pipe runs
/// (`ashift.c:5674-5677`), darktable's `ORIENTATION_ROTATE_CW_90_DEG` and `_CCW_90_DEG`.
pub fn turned_by_exif(image: &ImageContext) -> bool {
    image
        .camera
        .as_ref()
        .is_some_and(|camera| matches!(camera.orientation, 5 | 6))
}

impl Open {
    #[expect(clippy::too_many_lines, reason = "every control's value, tool by tool")]
    pub(super) fn values(
        &mut self,
        operations: &[&dyn Operation],
        tools: &[&dyn ProcessingTool],
        through: u64,
    ) -> Values {
        let mut edited = false;
        // On a photo open for viewing only, no control can change anything.
        let editable = self.view_only.is_none();
        // The computed values shown, by tool and row, computed once the edit is bound.
        let mut shown_computed = Vec::new();
        // The edit's instances as the live frame shows them, every tool's that binds and
        // `Hide` does not hide, as the render plans them, with the Adjust photo mode on's
        // view (decision 124): its extent the frame's.
        let instances = {
            let live = photo_mode::live(&self.image, self.photo_mode.as_ref(), self.view.as_ref());
            edit::instances_over(&self.shown(), operations, tools, &live, &self.base).instances
        };
        // A tool's stage, and what White balance applies, are the edit's, as its commands'
        // follow writes read them, `Hide` hiding nothing of them, in an export, on the
        // photo's own context: the shown instances unless a tool is hidden.
        let unhidden = (!self.hidden.is_empty()).then(|| {
            edit::instances_over(&self.edit, operations, tools, &self.image, &self.base).instances
        });
        let staged_from = unhidden.as_deref().unwrap_or(&instances);
        // What White balance applies in them, for every tool (decision 27).
        let tools_image = with_white_balance(&self.image, staged_from);
        let mut tools_state: Vec<ToolState> = tools
            .iter()
            .enumerate()
            .map(|(at, tool)| {
                let definition = tool.definition();
                // The stage it reads, for a tool that reads one, set on its context.
                let stage = stage(*tool, operations, staged_from, &self.image);
                let image = tools_image.with_stage(stage);
                let set = self.edit.tools.get(definition.tool.id);
                // Every control's value: the edit's over its default for the photo.
                let over = |defaults: &Controls| {
                    let mut values = Controls::new();
                    for control in definition.controls {
                        let value = set
                            .and_then(|set| set.get(control.id))
                            .or_else(|| defaults.get(control.id))
                            .cloned()
                            .unwrap_or_else(|| control.default());
                        values.set(control.id, value);
                    }
                    values
                };
                // A tool's code may panic, as its binding is guarded against. Should
                // its defaults panic, its controls show the definition's, live; the
                // render, which asks for them too, leaves the tool out and reports it
                // while the edit holds values of it.
                let defaults = catch_unwind(AssertUnwindSafe(|| tool.defaults(&image, &self.base)))
                    .unwrap_or_else(|_| definition.defaults());
                let values = over(&defaults);
                // A control not ported can change nothing on any photo; the others, as
                // the tool says while the controls hold what they hold now, so a
                // control another's value disables follows it (decision 30).
                let ported = || definition.controls.iter().map(|control| !control.unported);
                let available = catch_unwind(AssertUnwindSafe(|| {
                    let available = definition.controls.iter().zip(ported()).map(
                        |(control, ported)| {
                            ported && tool.available(control.id, &values, &image)
                        },
                    );
                    available.collect::<Vec<bool>>()
                }));
                // Should it panic, which a change can reach, the photo's defaults stand,
                // as the render, which never asks, binds over them, and every control
                // ported shows live; a warning says so once for the photo.
                let available = available.unwrap_or_else(|panic| {
                    let id = definition.tool.id;
                    if self.failed.available.insert(id) {
                        let message = panic_message(panic.as_ref());
                        tracing::warn!(target: "pipe", "tool {id}'s controls all live: {message}");
                    }
                    ported().collect()
                });
                let controls: Vec<ControlState> = definition
                    .controls
                    .iter()
                    .zip(available)
                    .map(|(control, available)| {
                        let default = defaults
                            .get(control.id)
                            .cloned()
                            .unwrap_or_else(|| control.default());
                        let value = values
                            .get(control.id)
                            .cloned()
                            .unwrap_or_else(|| default.clone());
                        let options = self
                            .options
                            .get(&(definition.tool.id, control.id))
                            .cloned()
                            .unwrap_or_default();
                        // A choice whose photo lists only the option it holds can change
                        // nothing there (decision 30).
                        let alone = check::lists_only(control, &options, &value);
                        // A number's range for the values reported (decision 30).
                        let range = edit::range(*tool, control.id, &values).map(
                            |(range, failed)| {
                                let id = definition.tool.id;
                                if let Some(message) = failed
                                    && self.failed.ranges.insert(id)
                                {
                                    tracing::warn!(target: "pipe", "tool {id}'s ranges are its definition's: {message}");
                                }
                                range
                            },
                        );
                        let row = self
                            .rows
                            .get(&(definition.tool.id, control.id))
                            .copied()
                            .unwrap_or_default();
                        ControlState {
                            control: control.id,
                            value,
                            default,
                            mark: set.and_then(|set| set.mark(control.id)),
                            available: available && editable && !alone,
                            options,
                            range,
                            visible: row.visible,
                            label_value: row.label_value,
                        }
                    })
                    .collect();
                let enabled = self.edit.is_on(*tool);
                // The edit's own on state, apart from the history (decision 115).
                let off = !set.map_or_else(
                    || ToolValues::new().is_on(definition),
                    |set| set.is_on(definition),
                );
                // A control off its default, on or off; a switched tool on, and one on by
                // default turned off, at its defaults too (decision 115).
                let tool_edited = controls.iter().any(|c| c.value != c.default);
                let toggled = set.is_some_and(|set| set.enabled() || set.disabled());
                edited |= tool_edited || toggled;
                let presets = self.presets(*tool, &values, &image);
                let readouts = self.readouts(*tool, &values, &image);
                // An off tool does nothing (decision 32): its fields work out what its
                // defaults do, Crop's Size a DNG's user crop or else the whole stage.
                let worked = self.worked(*tool, if enabled { &values } else { &defaults }, stage);
                let actions = self.actions(*tool, &values, &image);
                let warnings = self.warnings(*tool, &values, &image);
                let views = self.views(*tool, &controls, &values, &image);
                let unavailable = self.unavailable(*tool, &controls, &views, &actions, &values, &image);
                let computed = definition.computed(&values);
                for (row, (value, shown)) in computed.iter().enumerate() {
                    if *shown {
                        // An off tool's field lists follow the photo as if it were on, as
                        // darktable fills Lens correction's with its module off.
                        let as_on = !enabled && lists_read(definition, value.id);
                        shown_computed.push((at, row, *value, as_on));
                    }
                }
                ToolState {
                    tool: definition.tool.id,
                    always_on: definition.always_on,
                    enabled,
                    off,
                    edited: tool_edited,
                    hidden: self.hidden.contains(definition.tool.id),
                    view: (self.view)
                        .filter(|on| on.tool == definition.tool.id)
                        .map(|on| on.view),
                    controls,
                    presets,
                    views,
                    computed: computed
                        .iter()
                        .map(|(value, _)| ComputedState {
                            id: value.id,
                            value: None,
                        })
                        .collect(),
                    readouts,
                    actions,
                    warnings,
                    turned: false,
                    stage,
                    worked,
                    unavailable,
                    // The plan's, once every tool's state is known.
                    notes: Vec::new(),
                }
            })
            .collect();
        let base = &self.base;
        let mut settings = Vec::new();
        for operation in operations {
            let manifest = operation.manifest();
            let (Some(defaults), true) = (base.params(manifest.id), manifest.default_enabled)
            else {
                continue;
            };
            let empty = ParamValues::new();
            let set = self.edit.params.get(manifest.id).unwrap_or(&empty);
            // Every value was checked when it was set or read.
            let Ok(resolved) = operation.schema().resolve_over(defaults, set) else {
                continue;
            };
            for param in operation.schema().params {
                if check::owner(tools, manifest.id, param.name, 0).is_some() {
                    continue;
                }
                if let Some(value) = resolved.get(param.name) {
                    edited |= defaults.get(param.name).as_ref() != Some(&value);
                    settings.push(Setting::new(manifest.id, param.name, value));
                }
            }
        }
        let live = photo_mode::live(&self.image, self.photo_mode.as_ref(), self.view.as_ref());
        let extent =
            pipeline::extent(&instances, &live).unwrap_or([self.image.width, self.image.height]);
        // Only a tool with a slider whose words follow the turn asks for it.
        for (state, tool) in tools_state.iter_mut().zip(tools) {
            state.turned =
                tool.definition().follows_turn() && turned(*tool, operations, &instances, &live);
        }
        self.placed.extent = extent;
        // One plan up to an operation serves its notes and what it computes.
        let mut plans = UpTo::new(&instances, &live, self.raw.sensor);
        let noted = notes::noted(&mut plans, tools);
        notes::report(&mut tools_state, noted, &mut self.noted);
        let (as_on, as_rendered): (Vec<_>, Vec<_>) =
            shown_computed.into_iter().partition(|(.., as_on)| *as_on);
        for (at, row, shown, _) in as_rendered {
            tools_state[at].computed[row].value = computed(&mut plans, shown.id, shown.operation);
        }
        // Each off tool's lists from its own plans, its instances made once a report, or
        // as the last report read them while the tool's own values are the same.
        let mut off_tools: Vec<usize> = as_on.iter().map(|&(at, ..)| at).collect();
        off_tools.dedup();
        let mut kept = Vec::with_capacity(off_tools.len());
        for at in off_tools {
            let tool = tools[at].definition().tool.id;
            let own = self.edit.tools.get(tool);
            let shown: Vec<_> = (as_on.iter())
                .filter(|&&(of, ..)| of == at)
                .map(|&(_, row, shown, _)| (row, shown))
                .collect();
            let rows: Vec<usize> = shown.iter().map(|&(row, _)| row).collect();
            let list = match self.off_lists.take(tool, own, &rows) {
                Some(list) => list,
                None => {
                    #[cfg(test)]
                    {
                        self.off_lists.built += 1;
                    }
                    let on = self.as_on(tools[at], operations, tools, &live);
                    let mut plans = UpTo::new(&on, &live, self.raw.sensor);
                    let reads = (shown.iter())
                        .map(|&(row, shown)| (row, computed(&mut plans, shown.id, shown.operation)))
                        .collect();
                    OffList {
                        tool,
                        own: own.cloned(),
                        reads,
                    }
                }
            };
            for &(row, value) in &list.reads {
                tools_state[at].computed[row].value = value;
            }
            kept.push(list);
        }
        // An off tool no longer read so, turned on or its lists hidden, keeps nothing.
        self.off_lists.kept = kept;
        Values {
            tools: tools_state,
            settings,
            edited,
            through,
            extent,
            live: self.raw.input.is_some(),
            styles: (self.history.styles().iter())
                .map(|style| StyleState {
                    name: style.name.clone(),
                    file: style.file.clone(),
                    tools: style.tools.iter().map(|tool| tool.tool.clone()).collect(),
                })
                .collect(),
        }
    }

    /// The instances of the edit as the live frame shows them on `live`, but with `tool`,
    /// which is off, bound as switched on with its own values: what its field lists are cut
    /// to while it is off ([`lists_read`]).
    fn as_on<'o>(
        &self,
        tool: &dyn ProcessingTool,
        operations: &[&'o dyn Operation],
        tools: &[&dyn ProcessingTool],
        live: &ImageContext,
    ) -> Vec<pipeline::Instance<'o>> {
        let id = tool.definition().tool.id;
        let mut edit = self.shown().into_owned();
        // A hidden tool's own values, which the shown edit leaves out.
        if let Some(own) = self.edit.tools.get(id) {
            edit.tools.insert(id.to_owned(), own.clone());
        }
        // Never refused: an always-on tool is never off.
        let _ = edit.enable(tool, true);
        edit::instances_over(&edit, operations, tools, live, &self.base).instances
    }

    /// Each of the tool's preset rows while its controls hold `values`, every control,
    /// the edit's over the defaults, on `image`, the tools' image context with the tool's
    /// stage: the option they match, the row's own options the photo can have, an option
    /// that turns a picker on among them while its picker can start, none while it is open
    /// for viewing only, and the options the photo lists after them, with their labels for
    /// these values and those it cannot have now (decision 27). Should the tool's code
    /// panic, every row reads Custom, with no option to apply and none listed, and a
    /// warning says so once for the photo.
    fn presets(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &Controls,
        image: &ImageContext,
    ) -> Vec<PresetState> {
        let rows = tool.definition().preset_rows;
        let editable = self.view_only.is_none();
        let states = catch_unwind(AssertUnwindSafe(|| {
            rows.iter()
                .map(|row| {
                    let matching = tool.matching(row.id, values, image);
                    let listed = row.listed.then(|| tool.listed(row.id, values, image));
                    let heading = (row.listed)
                        .then(|| tool.listed_heading(row.id, image))
                        .flatten()
                        .filter(|_| listed.as_ref().is_some_and(|listed| !listed.is_empty()));
                    // A row that says its own Custom, where no option matches.
                    let custom = (row.custom && matching.is_none())
                        .then(|| tool.custom(row.id, values, image))
                        .flatten()
                        .map(|args| {
                            (args.into_iter())
                                .map(|(name, value)| (name.to_owned(), value))
                                .collect()
                        });
                    let listed = listed.unwrap_or_default();
                    // A listed option the tool gives no values for now.
                    let listed_unavailable = (listed.iter())
                        .filter(|listed| tool.preset(row.id, &listed.id, image).is_none())
                        .map(|listed| listed.id.clone())
                        .collect();
                    PresetState {
                        preset: row.id,
                        matching,
                        listed,
                        listed_unavailable,
                        heading,
                        custom,
                        available: row
                            .options
                            .iter()
                            .copied()
                            // An option that turns a picker on, wherever its picker can
                            // start.
                            .filter(|option| {
                                let picks = (row.pickers.iter())
                                    .find(|(id, _)| id == option)
                                    .map(|&(_, picker)| tool.available(picker, values, image));
                                let memory = self.memories.get(tool.definition().tool.id);
                                let recalls = || {
                                    let memory = memory.cloned().unwrap_or_default();
                                    (tool.recall(row.id, option, &memory, image)).is_some()
                                };
                                editable
                                    && picks.unwrap_or_else(|| {
                                        tool.preset(row.id, option, image).is_some() || recalls()
                                    })
                            })
                            .collect(),
                    }
                })
                .collect()
        }));
        match states {
            Ok(states) => states,
            Err(panic) => {
                let id = tool.definition().tool.id;
                // The values are reported after every change: once is enough.
                if self.failed.presets.insert(id) {
                    let message = panic_message(panic.as_ref());
                    tracing::warn!(target: "pipe", "tool {id}'s presets read Custom: {message}");
                }
                rows.iter()
                    .map(|row| PresetState {
                        preset: row.id,
                        matching: None,
                        available: Vec::new(),
                        listed: Vec::new(),
                        listed_unavailable: Vec::new(),
                        heading: None,
                        custom: None,
                    })
                    .collect()
            }
        }
    }

    /// Each readout of the tool's lines while its controls hold `values`, every control, the
    /// edit's over the defaults, on `image`, the tools' image context with the tool's stage,
    /// but those of a photo mode's reading, which go out with its reading (decision 139).
    /// Should the tool's code panic, each reads none, and a warning says so once for the
    /// photo.
    fn readouts(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &Controls,
        image: &ImageContext,
    ) -> Vec<ReadoutState> {
        let definition = tool.definition();
        let read = catch_unwind(AssertUnwindSafe(|| {
            (definition.value_readouts())
                .map(|readout| ReadoutState {
                    id: readout.id,
                    readout: tool.readout(readout.id, values, image, None),
                })
                .collect()
        }));
        read.unwrap_or_else(|panic| {
            // The values are reported after every change: once is enough.
            self.failed
                .readouts_panicked(definition.tool.id, panic.as_ref());
            (definition.value_readouts())
                .map(|readout| ReadoutState {
                    id: readout.id,
                    readout: None,
                })
                .collect()
        })
    }

    /// Each value the tool's lines of fields work out while its controls hold `values`,
    /// every control, the edit's over the defaults, on the photo's image context with its
    /// stage. Should the tool's code panic, each reads none, and a warning says so once for
    /// the photo.
    fn worked(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &Controls,
        stage: Option<[u32; 2]>,
    ) -> Vec<WorkedState> {
        let image = self.image.with_stage(stage);
        let definition = tool.definition();
        let read = catch_unwind(AssertUnwindSafe(|| {
            (definition.worked())
                .map(|id| WorkedState {
                    id,
                    value: tool.worked(id, values, &image),
                })
                .collect()
        }));
        read.unwrap_or_else(|panic| {
            let id = definition.tool.id;
            // The values are reported after every change: once is enough.
            if self.failed.worked.insert(id) {
                let message = panic_message(panic.as_ref());
                tracing::warn!(target: "pipe", "tool {id}'s fields worked out none: {message}");
            }
            (definition.worked())
                .map(|id| WorkedState { id, value: None })
                .collect()
        })
    }

    /// Each action at the tool's rows' ends while its controls hold `values`, every
    /// control, the edit's over the defaults, on `image`, the tools' image context with
    /// the tool's stage: available where the tool's `available` rule holds for its id, the
    /// photo takes edits and it is ported (decision 107); then each of its pickers, by the
    /// same rule (decision 27). Should the tool's code panic, each ported one reads
    /// available while the photo takes edits, as a control's does, and a warning says so
    /// once for the photo.
    fn actions(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &Controls,
        image: &ImageContext,
    ) -> Vec<ActionState> {
        let definition = tool.definition();
        let editable = self.view_only.is_none();
        let mut ids = definition.action_ids();
        ids.extend(definition.pickers.iter().map(|picker| (picker.id, false)));
        let ends = || (ids.iter()).map(|&(id, unported)| (id, editable && !unported));
        let answered = catch_unwind(AssertUnwindSafe(|| {
            ends()
                .map(|(id, can)| ActionState {
                    id,
                    available: can && tool.available(id, values, image),
                    on: tool.action_on(id, values, image),
                })
                .collect()
        }));
        answered.unwrap_or_else(|panic| {
            let id = definition.tool.id;
            // The values are reported after every change: once is enough.
            if self.failed.actions.insert(id) {
                let message = panic_message(panic.as_ref());
                tracing::warn!(target: "pipe", "tool {id}'s actions all available: {message}");
            }
            ends()
                .map(|(id, available)| ActionState {
                    id,
                    available,
                    on: None,
                })
                .collect()
        })
    }

    /// Each warning at the tool's sliders' ends while its controls hold `values`, every
    /// control, the edit's over the defaults, on `image`, the tools' image context with
    /// the tool's stage: on where the tool's `warning` check reports it (decision 107).
    /// Should the tool's code panic, each reads off, and a warning in the log says so once
    /// for the photo.
    fn warnings(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &Controls,
        image: &ImageContext,
    ) -> Vec<WarningState> {
        let definition = tool.definition();
        let ids = definition.warnings();
        let checked = catch_unwind(AssertUnwindSafe(|| {
            (ids.iter())
                .map(|&id| WarningState {
                    id,
                    on: tool.warning(id, values, image),
                })
                .collect()
        }));
        checked.unwrap_or_else(|panic| {
            let id = definition.tool.id;
            // The values are reported after every change: once is enough.
            if self.failed.warnings.insert(id) {
                let message = panic_message(panic.as_ref());
                tracing::warn!(target: "pipe", "tool {id}'s warnings all off: {message}");
            }
            (ids.iter())
                .map(|&id| WarningState { id, on: false })
                .collect()
        })
    }

    /// Every coordinate of the tool's lossless views on `image`, the tools' image context
    /// with the tool's stage: the held coordinates through a gesture, else the tool's view
    /// of the values, each available while a control of `controls` it moves is and the
    /// tool's `available` holds for it on `values`. A view the tool fails to give, by a
    /// panic or with no coordinates, is left out, and a warning says so once for the photo.
    fn views(
        &mut self,
        tool: &dyn ProcessingTool,
        controls: &[ControlState],
        values: &Controls,
        image: &ImageContext,
    ) -> Vec<CoordinateState> {
        let id = tool.definition().tool.id;
        let mut states = Vec::new();
        for view in tool.definition().views {
            let viewed = self
                .edit
                .coordinates(&self.held, tool, view, image, &self.base)
                .and_then(|values| {
                    let defaults = edit::default_coordinates(tool, view, image, &self.base)?;
                    Ok((values, defaults))
                });
            let (viewed, defaults) = match viewed {
                Ok(viewed) => viewed,
                Err(error) => {
                    // The values are reported after every change: once is enough.
                    if self.failed.views.insert(id) {
                        tracing::warn!(target: "pipe", "tool {id}'s views left out: {error}");
                    }
                    continue;
                }
            };
            let set = self.edit.tool(id);
            let marks: Vec<Option<Mark>> = view
                .controls
                .iter()
                .map(|control| set.and_then(|values| values.mark(control)))
                .collect();
            let first = marks.first().copied().flatten();
            let mark = first.filter(|_| marks.iter().all(|m| *m == first));
            let moves = controls
                .iter()
                .any(|shown| shown.available && view.controls.contains(&shown.control));
            let coordinates = view.coordinates.iter().zip(viewed).zip(defaults);
            for ((coordinate, value), default) in coordinates {
                // A tool's code may panic, as its binding is guarded against: the
                // coordinate then follows its controls.
                let own = catch_unwind(AssertUnwindSafe(|| {
                    tool.available(coordinate.id, values, image)
                }))
                .unwrap_or(true);
                states.push(CoordinateState {
                    view: view.id,
                    coordinate: coordinate.id,
                    value,
                    default,
                    mark,
                    available: moves && own,
                });
            }
        }
        states
    }

    /// Why each of the tool's controls, coordinates and pickers reported unavailable in
    /// `controls`, `views` and `actions` can change nothing while its controls hold
    /// `values`, on `image`, where the tool says (`ProcessingTool::unavailable`, decision
    /// 27), in that order; none on a photo open for viewing only, whose own reason the
    /// panel says. Should the tool's code panic, none, and a warning says so once for the
    /// photo.
    fn unavailable(
        &mut self,
        tool: &dyn ProcessingTool,
        controls: &[ControlState],
        views: &[CoordinateState],
        actions: &[ActionState],
        values: &Controls,
        image: &ImageContext,
    ) -> Vec<UnavailableState> {
        if self.view_only.is_some() {
            return Vec::new();
        }
        let pickers = tool.definition().pickers;
        let ids = (controls.iter())
            .filter(|shown| !shown.available)
            .map(|shown| shown.control)
            .chain(
                (views.iter())
                    .filter(|s| !s.available)
                    .map(|s| s.coordinate),
            )
            .chain(
                (actions.iter())
                    .filter(|s| !s.available && pickers.iter().any(|p| p.id == s.id))
                    .map(|s| s.id),
            );
        let ids: Vec<&'static str> = ids.collect();
        let asked = catch_unwind(AssertUnwindSafe(|| {
            (ids.iter())
                .filter_map(|&id| {
                    let why = tool.unavailable(id, values, image)?;
                    Some(UnavailableState { id, why })
                })
                .collect()
        }));
        asked.unwrap_or_else(|panic| {
            let id = tool.definition().tool.id;
            // The values are reported after every change: once is enough.
            if self.failed.unavailable.insert(id) {
                let message = panic_message(panic.as_ref());
                tracing::warn!(target: "pipe", "tool {id}'s reasons left out: {message}");
            }
            Vec::new()
        })
    }
}
