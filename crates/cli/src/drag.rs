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

//! `preview --change`, spike G1's harness (decision 16): a drag in place of the exposure
//! changes, each `--change` moving a parameter from FROM to TO over `--changes` steps and
//! the release, as a slider sends them. Each step re-plans as the session does at Fit:
//! holding the fitted viewport's scale through a geometry drag (decision 16), and at the
//! lower scale a slow drag takes once its passes have times (decision 132), the release at
//! the fitted scale; takes the plan, rebuilt or in place, and renders, as `preview`'s
//! exposure changes do. Each step's time to the frame, the re-plan's apart, its GPU time,
//! the cost its passes' last times predict and its scale are printed, then the steps'
//! median, 95th percentile and worst, and the release's apart. Before the steps, the cost of
//! the first by the start's times and the scale it gives.

use std::path::Path;
use std::time::Instant;

use anyhow::Result;
use apertrust_engine::compute::Timings;
use apertrust_engine::gpu::GpuContext;
use apertrust_engine::pipeline::{
    self, DRAG_BUDGET, DragCost, Hold, Holding, Instance, Limits, Lowering, Pipe, Pipeline,
    PlanError, drag_scale, scale_name,
};
use apertrust_plugin::{ImageContext, ImageDesc, Kind, Operation, ParamValues, Value};

use crate::beside::stats;
use crate::preview::{gpu_times, rebuild};
use crate::{OPERATIONS, TOOLS, notes};

/// One `--change`: what it moves, from FROM to TO.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    pub target: Target,
    pub from: f32,
    pub to: f32,
}

/// What a `--change` moves: a number parameter of an operation, set on the operation's
/// instance as the golden harness's `--add` sets one, whatever tool owns it, the
/// operation joining the plan where the edit leaves it out, as a tool's first write adds
/// it (decision 28).
#[derive(Clone, Copy)]
pub(crate) enum Target {
    Param {
        operation: &'static dyn Operation,
        param: &'static str,
    },
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Target::Param { operation, param } => {
                write!(f, "{}.{param}", operation.manifest().id)
            }
        }
    }
}

impl Change {
    /// Its value `fraction` of the way from FROM to TO.
    pub(crate) fn at(&self, fraction: f32) -> f32 {
        self.from + (self.to - self.from) * fraction
    }
}

/// `--change`'s value against the built-in operations.
pub(crate) fn change(value: &str) -> Result<Change, String> {
    parse(value, OPERATIONS)
}

/// `OPERATION.PARAM=FROM:TO`: a number parameter of one of `operations`, and the two
/// values its schema takes.
pub(crate) fn parse(value: &str, operations: &[&'static dyn Operation]) -> Result<Change, String> {
    let (name, range) = value
        .split_once('=')
        .ok_or_else(|| format!("OPERATION.PARAM=FROM:TO, not '{value}'"))?;
    let (id, param) = name
        .split_once('.')
        .ok_or_else(|| format!("OPERATION.PARAM, not '{name}'"))?;
    let operation = (operations.iter().copied())
        .find(|operation| operation.manifest().id == id)
        .ok_or_else(|| format!("no operation {id}"))?;
    let param = (operation.schema().param(param))
        .ok_or_else(|| format!("{id} has no parameter {param}"))?;
    if !matches!(param.kind, Kind::Float { .. }) {
        return Err(format!("{name} is no number"));
    }
    let number = |text: &str| {
        let number = (text.trim().parse::<f32>().ok())
            .ok_or_else(|| format!("FROM:TO, two numbers, not '{range}'"))?;
        (param.check(&Value::Float(number)))
            .map(|()| number)
            .map_err(|error| error.to_string())
    };
    let (from, to) =
        (range.split_once(':')).ok_or_else(|| format!("FROM:TO, two numbers, not '{range}'"))?;
    Ok(Change {
        target: Target::Param {
            operation,
            param: param.name,
        },
        from: number(from)?,
        to: number(to)?,
    })
}

/// One step of a drag: how far along it is, and whether it is the release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Step {
    pub fraction: f32,
    pub done: bool,
}

/// A drag's steps, as a slider sends them: `n` of `done: false`, the kth a kth of the way
/// from FROM to TO, then the release at TO, `done: true`; `n + 1` in all.
pub(crate) fn steps(n: u32) -> Vec<Step> {
    let moved = (1..=n).map(|k| Step {
        fraction: k as f32 / n as f32,
        done: false,
    });
    let release = Step {
        fraction: 1.0,
        done: true,
    };
    moved.chain([release]).collect()
}

/// `base` with each of `changes` at `fraction` of its way.
pub(crate) fn instances(
    base: &[Instance<'static>],
    changes: &[Change],
    fraction: f32,
) -> Vec<Instance<'static>> {
    let mut instances = base.to_vec();
    for change in changes {
        let Target::Param { operation, param } = change.target;
        let id = operation.manifest().id;
        let index = match (instances.iter()).position(|i| i.operation.manifest().id == id) {
            Some(index) => index,
            None => {
                instances.push(Instance {
                    operation,
                    params: ParamValues::new(),
                    number: 0,
                    second_slot: false,
                });
                instances.len() - 1
            }
        };
        let value = Value::Float(change.at(fraction));
        instances[index].params.set(param, value);
    }
    instances
}

/// One step's times, in milliseconds.
struct Timed {
    plan_ms: f64,
    update_ms: f64,
    timings: Timings,
}

impl Timed {
    /// From the step's start to its frame done on the GPU.
    fn frame_ms(&self) -> f64 {
        self.plan_ms + self.update_ms + self.timings.wall_ms
    }

    /// Its passes' GPU times added up; NaN where the device times none.
    fn gpu_ms(&self) -> f64 {
        self.timings.passes.iter().map(|(_, ms)| ms).sum()
    }
}

/// How a drag plans each step: the photo `image`, its mosaic `sensor` and the viewport
/// `pipe`, within `limits`, and whether a slow drag is lowered (`engine.lower_slow_drags`).
pub(crate) struct Planner<'a> {
    image: &'a ImageContext,
    sensor: ImageDesc,
    pipe: Pipe,
    limits: Limits,
    lowers: bool,
}

impl<'a> Planner<'a> {
    pub(crate) fn new(
        image: &'a ImageContext,
        sensor: ImageDesc,
        pipe: Pipe,
        limits: Limits,
        lowers: bool,
    ) -> Self {
        Self {
            image,
            sensor,
            pipe,
            limits,
            lowers,
        }
    }

    /// The plan of `instances` as the viewport fits it.
    fn fitted(&self, instances: &[Instance]) -> Result<pipeline::Plan, PlanError> {
        pipeline::plan(instances, self.image, self.sensor, self.pipe, &self.limits)
    }

    /// The plan of `instances` for `pipe`, the viewport's or a lowered drag's, at a geometry
    /// drag's `hold` (decision 16).
    fn held(
        &self,
        instances: &[Instance],
        pipe: Pipe,
        hold: Hold,
    ) -> Result<pipeline::Plan, PlanError> {
        let Planner {
            image,
            sensor,
            limits,
            ..
        } = self;
        pipeline::plan_held(instances, image, *sensor, pipe, limits, hold)
    }

    /// The plan of `instances` as the viewport fits it at `scale` of its bounds' sides, a
    /// slow drag's (decision 132).
    fn lowered(&self, instances: &[Instance], scale: f64) -> Result<pipeline::Plan, PlanError> {
        let bounds = pipeline::viewport_bounds(self.pipe).expect("a drag plans the viewport pipe");
        let (width, height) = pipeline::lowered(bounds, scale);
        let pipe = Pipe::Viewport { width, height };
        pipeline::plan(instances, self.image, self.sensor, pipe, &self.limits)
    }
}

/// Times the drag `changes` describe in `n` steps and the release, from the photo `base`
/// holds, the raw at `file`, rendered by `pipeline` as `plan` plans it. Its start, each
/// change at FROM, is rendered first, untimed but for its line, which compiles what joins,
/// and its operations' notes said on stderr (decision 171); each step then re-plans, held
/// and lowered as the session's are at Fit, the release at the fitted scale, takes the plan
/// and renders, every one timed and printed.
pub(crate) async fn time(
    gpu: &GpuContext,
    mut pipeline: Pipeline,
    base: &[Instance<'static>],
    plan: &Planner<'_>,
    changes: &[Change],
    n: u32,
    file: &Path,
) -> Result<()> {
    let ms = |since: Instant| since.elapsed().as_secs_f64() * 1e3;
    let named = |fraction: f32| {
        (changes.iter())
            .map(|change| format!("{} {:.3}", change.target, change.at(fraction)))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let kernels = pipeline.kernels();
    let start = Instant::now();
    pipeline = pipeline
        .update(gpu, plan.fitted(&instances(base, changes, 0.0))?)
        .await?;
    let rebuilt_ms = ms(start);
    let timings = pipeline.render(gpu)?;
    let compiled = pipeline.kernels() - kernels;
    println!(
        "The drag's start, {}: {}",
        named(0.0),
        rebuild(rebuilt_ms, compiled, &timings)
    );
    notes::warn_of_plan(&mut std::io::stderr(), file, pipeline.plan().notes(), TOOLS);

    let steps = steps(n);
    // The scale the drag's first step takes by the start's times (decision 132).
    let first = plan.fitted(&instances(base, changes, steps[0].fraction))?;
    println!(
        "The drag's step by its start's times: {}",
        cost_and_scale(step_cost(&pipeline, &first, changes), plan.lowers)
    );

    let mut timed = Vec::new();
    let mut holding = Holding::default();
    let mut lowering = Lowering::default();
    for (k, step) in steps.iter().enumerate() {
        let start = Instant::now();
        let stepped = instances(base, changes, step.fraction);
        let fitted = plan.fitted(&stepped)?;
        let previous = Some(pipeline.plan());
        let dragging = !step.done;
        let mut hold = |planned: pipeline::Plan| {
            let pipe = planned.pipe;
            let held_at = |hold| plan.held(&stepped, pipe, hold);
            holding.plan(dragging, previous, planned, &plan.limits, held_at)
        };
        // A step lowered as the session lowers it at Fit, the release at the fitted scale.
        let planned = if dragging {
            let at = |scale: Option<f64>, _frozen| match scale {
                Some(scale) => plan.lowered(&stepped, scale),
                None => plan.fitted(&stepped),
            };
            let choose = |held: &pipeline::Plan| {
                let cost = step_cost(&pipeline, held, changes)?;
                let scale = |cost| chosen(plan.lowers, cost);
                Some(Lowering::choose(cost, None, DRAG_BUDGET, scale))
            };
            lowering.plan(fitted, hold, at, choose)
        } else {
            lowering = Lowering::default();
            hold(fitted)
        };
        let plan_ms = ms(start);
        let held = (holding.scale()).map_or(String::new(), |scale| format!(", held at {scale:.4}"));
        let lowered = (lowering.scale()).map_or(String::new(), |scale| {
            format!(", lowered to {}", scale_name(scale))
        });
        let scale = format!("{lowered}{held}");
        let predicted = step_cost(&pipeline, &planned, changes).map(DragCost::total_ms);
        let in_place = pipeline.accepts(&planned);
        let start = Instant::now();
        pipeline = pipeline.update(gpu, planned).await?;
        let update_ms = ms(start);
        let step_timed = Timed {
            plan_ms,
            update_ms,
            timings: pipeline.render(gpu)?,
        };
        let from = (step_timed.timings.passes.first()).map_or("nothing", |(name, _)| name);
        println!(
            "{} {}: {:.2} ms to the frame: re-plan {plan_ms:.2} ms{scale}, {} in {update_ms:.2} ms, render {:.2} ms submit to done from {from}{}{}",
            if step.done {
                "Release,".to_owned()
            } else {
                format!("Step {} of {n},", k + 1)
            },
            named(step.fraction),
            step_timed.frame_ms(),
            if in_place {
                "taken in place"
            } else {
                "rebuilt"
            },
            step_timed.timings.wall_ms,
            on_gpu(step_timed.gpu_ms()),
            predicted.map_or(String::new(), |ms| format!(", predicted {ms:.2} ms")),
        );
        timed.push(step_timed);
    }

    // The steps that moved, apart from the release, which renders at the fitted scale.
    let release = timed.pop();
    let of = |f: fn(&Timed) -> f64| stats(&timed.iter().map(f).collect::<Vec<_>>());
    println!("Per step, {} of them:", timed.len());
    println!("  to the frame: {}", of(Timed::frame_ms));
    println!("  re-plan: {}", of(|t| t.plan_ms));
    println!("  taking the plan: {}", of(|t| t.update_ms));
    println!("  render, submit to done: {}", of(|t| t.timings.wall_ms));
    if timed.iter().all(|t| !t.gpu_ms().is_nan()) {
        println!("  on the GPU: {}", of(Timed::gpu_ms));
    }
    // The last step that moved, whose passes a step runs; the release may restart later.
    if let Some(last) = timed.last() {
        println!("Step {n}'s passes: {}", gpu_times(&last.timings));
    }
    if let Some(release) = release {
        println!(
            "Release: {:.2} ms to the frame{}",
            release.frame_ms(),
            on_gpu(release.gpu_ms())
        );
    }
    Ok(())
}

/// `, N ms on the GPU`, or nothing where the device times no passes.
fn on_gpu(ms: f64) -> String {
    if ms.is_nan() {
        String::new()
    } else {
        format!(", {ms:.2} ms on the GPU")
    }
}

/// What a step of the drag rendering `planned` costs on the GPU by `pipeline`'s last
/// times, from the first operation `changes` move (decision 132); `None` while a pass it
/// reruns has no time.
fn step_cost(
    pipeline: &Pipeline,
    planned: &pipeline::Plan,
    changes: &[Change],
) -> Option<DragCost> {
    let moves = |id: &str| {
        (changes.iter()).any(|change| {
            let Target::Param { operation, .. } = change.target;
            change.from != change.to && operation.manifest().id == id
        })
    };
    let first = (planned.operations.iter()).position(|op| moves(op.id))?;
    pipeline.drag_cost(planned, first, &[])
}

/// The scale a drag whose step costs `cost` takes: [`drag_scale`]'s, none where `lowers` is
/// off (`engine.lower_slow_drags`).
fn chosen(lowers: bool, cost: DragCost) -> Option<f64> {
    drag_scale(cost).filter(|_| lowers)
}

/// A step's cost, its parts at full resolution and at the viewport's scale, and the
/// scale [`drag_scale`] would choose for the drag with the cost it predicts there, the
/// fitted scale where `lowers` is off (`engine.lower_slow_drags`).
fn cost_and_scale(cost: Option<DragCost>, lowers: bool) -> String {
    let Some(cost) = cost else {
        return "no cost yet, a pass it reruns has no time".to_owned();
    };
    let scale = match chosen(lowers, cost) {
        None if !lowers => "the fitted scale, lowering is off".to_owned(),
        None => "the fitted scale".to_owned(),
        Some(scale) => format!(
            "{} of the fitted scale, predicted {:.2} ms",
            scale_name(scale),
            cost.at(scale)
        ),
    };
    format!(
        "{:.2} ms, {:.2} ms at full resolution and {:.2} ms at the viewport's scale: {scale}",
        cost.total_ms(),
        cost.full_ms,
        cost.scaled_ms
    )
}

#[cfg(test)]
mod tests;
