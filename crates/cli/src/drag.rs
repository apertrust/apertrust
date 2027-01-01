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
//! holding the fitted viewport's scale through a geometry drag (decision 16), and as a slow
//! drag chose once its passes had times, frozen, lowered or both (decisions 132 and 176),
//! a lower scale on trial until a steady step at it has times, the release at the fitted
//! scale; takes the plan, rebuilt or in place, and renders, as `preview`'s exposure changes
//! do. Each step's time to the frame, the re-plan's apart, its GPU time, the cost its
//! passes' last times predict, its scale, what it freezes and what it did to the trial are
//! printed, then the steps' median, 95th percentile and worst, the release's apart, and
//! the ΔE2000 between the last step's frame and the release's. Before the steps, the cost
//! of the first by the start's times, the scale it gives, and the gesture's choice with its
//! frozen cost. With `--drags`, the drag is made again from its start, each later one
//! taking what the trials before it found, as the session's next drags of a tool do.

use std::cell::Cell;
use std::path::Path;
use std::time::Instant;

use anyhow::Result;
use apertrust_engine::compute::Timings;
use apertrust_engine::gpu::GpuContext;
use apertrust_engine::pipeline::{
    self, DRAG_BUDGET, DRAG_TARGET, DragChoice, DragChosen, DragCost, DragJudge, DragMemory, Hold,
    Holding, Instance, Limits, Lowering, Pipe, Pipeline, PlanError, drag_scale, scale_name,
};
use apertrust_plugin::{ImageContext, ImageDesc, Kind, Operation, ParamValues, Value};
use golden::delta_e::{self, Tolerance};
use golden::pfm::Image;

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
/// `pipe`, within `limits`, whether a slow drag is lowered (`engine.lower_slow_drags`), and
/// whether it may freeze (`engine.freeze_slow_drags`).
pub(crate) struct Planner<'a> {
    image: &'a ImageContext,
    /// `image` as a frozen step's plan takes it, `ImageContext::drag_freeze` set (decision
    /// 176).
    frozen: ImageContext,
    sensor: ImageDesc,
    pipe: Pipe,
    limits: Limits,
    lowers: bool,
    freezes: bool,
}

impl<'a> Planner<'a> {
    pub(crate) fn new(
        image: &'a ImageContext,
        sensor: ImageDesc,
        pipe: Pipe,
        limits: Limits,
        [lowers, freezes]: [bool; 2],
    ) -> Self {
        let frozen = ImageContext {
            drag_freeze: true,
            ..image.clone()
        };
        Self {
            image,
            frozen,
            sensor,
            pipe,
            limits,
            lowers,
            freezes,
        }
    }

    /// The photo as a plan takes it, in the frozen layout where `frozen`.
    fn image(&self, frozen: bool) -> &ImageContext {
        if frozen { &self.frozen } else { self.image }
    }

    /// The plan of `instances` as the viewport fits it.
    fn fitted(&self, instances: &[Instance]) -> Result<pipeline::Plan, PlanError> {
        pipeline::plan(instances, self.image, self.sensor, self.pipe, &self.limits)
    }

    /// The plan of `instances` for `pipe`, the viewport's or a lowered drag's, in the frozen
    /// layout where `frozen`, at a geometry drag's `hold` (decision 16).
    fn held(
        &self,
        instances: &[Instance],
        pipe: Pipe,
        frozen: bool,
        hold: Hold,
    ) -> Result<pipeline::Plan, PlanError> {
        let image = self.image(frozen);
        pipeline::plan_held(instances, image, self.sensor, pipe, &self.limits, hold)
    }

    /// The plan of `instances` as the viewport fits it, at `scale` of its bounds' sides for
    /// a lowered drag (decision 132), and in the frozen layout where `frozen` (decision 176).
    fn at(
        &self,
        instances: &[Instance],
        scale: Option<f64>,
        frozen: bool,
    ) -> Result<pipeline::Plan, PlanError> {
        let pipe = match scale {
            Some(scale) => {
                let bounds =
                    pipeline::viewport_bounds(self.pipe).expect("a drag plans the viewport pipe");
                let (width, height) = pipeline::lowered(bounds, scale);
                Pipe::Viewport { width, height }
            }
            None => self.pipe,
        };
        pipeline::plan(
            instances,
            self.image(frozen),
            self.sensor,
            pipe,
            &self.limits,
        )
    }

    /// The gesture's choice for a step of `changes` planned as `held` from `instances`, by
    /// `pipeline`'s last times, as the session makes it at Fit (decisions 132 and 176): a
    /// change that moves pixels never freezes, nor changes that move several operations,
    /// since an operation after the first that one moves would count as frozen; `None`
    /// while a pass it reruns has no time.
    fn choice(
        &self,
        pipeline: &Pipeline,
        held: &pipeline::Plan,
        instances: &[Instance],
        changes: &[Change],
    ) -> Option<DragChosen> {
        let from = moved_from(held, changes)?;
        let moves = (instances.iter()).any(|instance| {
            changed(changes, instance.operation.manifest().id)
                && pipeline::moves_pixels(instance, self.image)
        });
        let one = (held.operations.iter())
            .filter(|op| changed(changes, op.id))
            .count()
            == 1;
        let choice = DragChoice {
            zoomed: false,
            freezes: self.freezes && !moves && one,
            lowers: self.lowers,
            budget: Some([DRAG_BUDGET, DRAG_TARGET]),
            memory: self.limits.budget,
        };
        let frozen = || self.at(instances, None, true).ok();
        choice.of(Some(pipeline), held, from, || held.clone(), frozen)
    }
}

/// The drag `preview --change` times: its `changes`, and how many times it is made,
/// `drags`, each after the release of the one before.
pub(crate) struct Drag {
    pub changes: Vec<Change>,
    pub drags: u32,
}

/// Times `drag` in `n` steps and the release, from the photo `base` holds, the raw at
/// `file`, rendered by `pipeline` as `plan` plans it. Each drag's start, each change at
/// FROM, is rendered first, untimed but for its line, which compiles what joins, and the
/// first's operations' notes said on stderr (decision 171); each step then re-plans, held,
/// frozen and lowered as the session's are at Fit, the release at the fitted scale, takes
/// the plan and renders, every one timed and printed; then the last step's frame is
/// compared with the release's. A drag after the first takes what the trials before it
/// found, as the session's next drags of a tool do (decision 132).
pub(crate) async fn time(
    gpu: &GpuContext,
    mut pipeline: Pipeline,
    base: &[Instance<'static>],
    plan: &Planner<'_>,
    drag: &Drag,
    n: u32,
    file: &Path,
) -> Result<()> {
    // What the drags' trials find, as the session keeps it for the tool's next drags.
    let mut memory = DragMemory::default();
    for k in 1..=drag.drags {
        if drag.drags > 1 {
            println!("Drag {k} of {}:", drag.drags);
        }
        let kernels = pipeline.kernels();
        let start = Instant::now();
        let fitted = plan.fitted(&instances(base, &drag.changes, 0.0))?;
        pipeline = pipeline.update(gpu, fitted).await?;
        let rebuilt_ms = start.elapsed().as_secs_f64() * 1e3;
        let timings = pipeline.render(gpu)?;
        let compiled = pipeline.kernels() - kernels;
        println!(
            "The drag's start, {}: {}",
            named(&drag.changes, 0.0),
            rebuild(rebuilt_ms, compiled, &timings)
        );
        if k == 1 {
            notes::warn_of_plan(&mut std::io::stderr(), file, pipeline.plan().notes(), TOOLS);
        }
        pipeline = gesture(gpu, pipeline, base, plan, &drag.changes, n, &mut memory).await?;
    }
    Ok(())
}

/// Each of `changes` and its value `fraction` of its way.
fn named(changes: &[Change], fraction: f32) -> String {
    (changes.iter())
        .map(|change| format!("{} {:.3}", change.target, change.at(fraction)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a drag of `changes` keeps its trials' verdicts by in a [`DragMemory`], as the
/// session keeps them by the tool dragged: the parameters it moves.
fn dragged(changes: &[Change]) -> String {
    (changes.iter())
        .map(|change| change.target.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// One gesture of `changes` in `n` steps from its start, which `pipeline` has just
/// rendered: the cost and
/// the choice its start's times give, then each step and the release timed and printed,
/// what its trial finds added to `memory`, then the steps' times and the last step's frame
/// against the release's. The pipeline is handed back at the release.
async fn gesture(
    gpu: &GpuContext,
    mut pipeline: Pipeline,
    base: &[Instance<'static>],
    plan: &Planner<'_>,
    changes: &[Change],
    n: u32,
    memory: &mut DragMemory,
) -> Result<Pipeline> {
    let ms = |since: Instant| since.elapsed().as_secs_f64() * 1e3;
    let steps = steps(n);
    // The scale the drag's first step takes by the start's times (decision 132), and the
    // gesture's choice, frozen or not (decision 176).
    let stepped = instances(base, changes, steps[0].fraction);
    let first = plan.fitted(&stepped)?;
    println!(
        "The drag's step by its start's times: {}",
        cost_and_scale(step_cost(&pipeline, &first, changes), plan.lowers)
    );
    let chosen = plan.choice(&pipeline, &first, &stepped, changes);
    let freezing = (chosen.iter())
        .flat_map(|chosen| chosen.freezing.iter().map(|&at| first.operations[at].id))
        .collect::<Vec<_>>();
    println!(
        "The drag's choice by its start's times: {}",
        choice_line(chosen.as_ref(), &freezing, plan.freezes)
    );

    let mut timed = Vec::new();
    let mut holding = Holding::default();
    let mut lowering = Lowering::default();
    let tool = dragged(changes);
    // The last step's frame that moved, which the release's is compared with.
    let mut last_step = None;
    for (k, step) in steps.iter().enumerate() {
        let start = Instant::now();
        let stepped = instances(base, changes, step.fraction);
        let dragging = !step.done;
        // A lowered or frozen step plans at its own scale and in its layout alone, as the
        // session's does: the fitted plan only where it falls back to it.
        let keeps = dragging && lowering.approximate();
        let fitted = (!keeps).then(|| plan.fitted(&stepped)).transpose()?;
        if let Some(fitted) = &fitted {
            memory.within(fitted);
        }
        let fitted = || fitted.map_or_else(|| plan.fitted(&stepped), Ok);
        let previous = Some(pipeline.plan());
        let mut hold = |planned: pipeline::Plan| {
            // At the plan's own bounds, a lowered drag's too, in its layout.
            let pipe = planned.pipe;
            let frozen = !pipeline::frozen_operations(&planned).is_empty();
            let held_at = |hold| plan.held(&stepped, pipe, frozen, hold);
            holding.plan(dragging, previous, planned, &plan.limits, held_at)
        };
        // A step frozen and lowered as the session's are at Fit, the release at the fitted
        // scale in the ordinary layout.
        let before = lowering;
        // The choice the step's times gave, where it made one.
        let chose = Cell::new(None);
        let planned = if dragging {
            let at = |scale, frozen| plan.at(&stepped, scale, frozen);
            let choose = |held: &pipeline::Plan| {
                let chosen = plan.choice(&pipeline, held, &stepped, changes);
                chose.set(chosen.as_ref().map(|chosen| chosen.lowering));
                chosen
            };
            let cost = |held: &pipeline::Plan| step_cost(&pipeline, held, changes);
            let judge = DragJudge::new(cost, pipeline::pays, memory.of(&tool));
            lowering.plan(fitted, hold, at, choose, judge)?
        } else {
            lowering = Lowering::default();
            hold(fitted()?)
        };
        let plan_ms = ms(start);
        let held = (holding.scale()).map_or(String::new(), |scale| format!(", held at {scale:.4}"));
        let lowered = (lowering.scale()).map_or(String::new(), |scale| {
            format!(", lowered to {}", scale_name(scale))
        });
        let froze = pipeline::frozen_operations(&planned);
        let frozen = match froze.as_slice() {
            [] => String::new(),
            froze => format!(", frozen: {}", froze.join(", ")),
        };
        // An earlier drag's verdict, where the gesture's choice took it with no trial.
        let recalled = (before == Lowering::Undecided
            && !matches!(lowering, Lowering::Trying { .. }))
        .then(|| chose.get().and_then(|choice| memory.recall(&tool, choice)))
        .flatten();
        let trial = if dragging {
            trial(before, lowering, recalled)
        } else {
            String::new()
        };
        let scale = format!("{lowered}{held}{frozen}{trial}");
        let predicted = step_cost(&pipeline, &planned, changes).map(DragCost::total_ms);
        let in_place = pipeline.accepts(&planned);
        let start = Instant::now();
        // A step keeps the larger buffers the release wants again, as the session's does.
        pipeline = if step.done {
            pipeline.update(gpu, planned).await?
        } else {
            pipeline.update_for_drag(gpu, planned).await?
        };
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
            named(changes, step.fraction),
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
        // A held step's frame is not compared: its region is not the release's.
        if k + 2 == steps.len() {
            let unheld = holding.scale().is_none();
            last_step = Some(unheld.then(|| frame(gpu, &pipeline)).transpose()?);
        }
    }
    summary(gpu, &pipeline, timed, last_step, n)?;
    Ok(pipeline)
}

/// The times of a gesture of `n` steps, `timed` with the release last, and its last step's
/// frame against the release's, which `pipeline` has just rendered, where `last_step` holds
/// it: `None` where there was no step, `Some(None)` where the step was held.
fn summary(
    gpu: &GpuContext,
    pipeline: &Pipeline,
    mut timed: Vec<Timed>,
    last_step: Option<Option<Frame>>,
    n: u32,
) -> Result<()> {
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
    match last_step {
        Some(Some(last_step)) => println!(
            "Step {n}'s frame against the release's: {}",
            compared(&last_step, &frame(gpu, pipeline)?)?
        ),
        Some(None) => {
            println!("Step {n}'s frame against the release's: not compared, the step was held");
        }
        None => {}
    }
    Ok(())
}

/// What a step did to its gesture's trial (decision 132, A trial first), its choice
/// `before` it and `after`: `, on trial` while it lasts, then whether the step it was
/// judged on paid, and the choice the gesture keeps; or, where the choice took an earlier
/// drag's verdict, `recalled`, with no trial, whether that trial paid.
fn trial(before: Lowering, after: Lowering, recalled: Option<bool>) -> String {
    match recalled {
        Some(true) if after.approximate() => return ", its earlier trial paid".to_owned(),
        Some(false) => return format!(", its earlier trial did not pay: {}", after.name()),
        Some(true) | None => {}
    }
    if matches!(after, Lowering::Trying { .. }) {
        ", on trial".to_owned()
    } else if !matches!(before, Lowering::Trying { .. }) {
        String::new()
    } else if after == before.choice() {
        ", its trial paid".to_owned()
    } else {
        format!(", its trial did not pay: {}", after.name())
    }
}

/// A rendered frame: its size and its pixels, sRGB-encoded.
struct Frame {
    width: u32,
    height: u32,
    pixels: Vec<[f32; 4]>,
}

/// The frame `pipeline` rendered last.
fn frame(gpu: &GpuContext, pipeline: &Pipeline) -> Result<Frame> {
    let output = pipeline.output();
    let desc = output.desc();
    Ok(Frame {
        width: desc.width,
        height: desc.height,
        pixels: output.download(gpu)?,
    })
}

/// The ΔE2000 between a frozen step's frame, `step`, and the release's, `release`, as the
/// golden harness computes it for sRGB (decision 176): its mean, 95th percentile and
/// worst; not compared where the step was lowered, its frame smaller.
fn compared(step: &Frame, release: &Frame) -> Result<String> {
    if (step.width, step.height) != (release.width, release.height) {
        return Ok(format!(
            "not compared, {}×{} against {}×{}: the step was lowered",
            step.width, step.height, release.width, release.height
        ));
    }
    let image = |frame: &Frame| {
        let rgb = |pixel: &[f32; 4]| [0, 1, 2].map(|c| pixel[c].clamp(0.0, 1.0));
        let pixels = frame.pixels.iter().map(rgb).collect();
        Image::new(frame.width as usize, frame.height as usize, pixels)
    };
    let (release, step) = (image(release)?, image(step)?);
    let (_, stats) =
        delta_e::compare_with(&release, &step, Tolerance::DARKTABLE, delta_e::srgb_to_lab)?;
    Ok(format!(
        "ΔE2000 mean {:.4}, p95 {:.4}, worst {:.4}",
        stats.mean, stats.p95, stats.max
    ))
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
/// times, from the first operation `changes` move (decision 132), a frozen step's frozen
/// passes left out (decision 176), though the first frozen step runs them; `None` while a
/// pass it reruns has no time.
fn step_cost(
    pipeline: &Pipeline,
    planned: &pipeline::Plan,
    changes: &[Change],
) -> Option<DragCost> {
    let first = moved_from(planned, changes)?;
    pipeline.drag_cost(planned, first, &pipeline::frozen_after(planned, first))
}

/// Whether `changes` move a parameter of the operation `id`, from one value to another.
fn changed(changes: &[Change], id: &str) -> bool {
    (changes.iter()).any(|change| {
        let Target::Param { operation, .. } = change.target;
        change.from != change.to && operation.manifest().id == id
    })
}

/// The first of `planned`'s operations `changes` move, as an index into its operations, which
/// a step reruns from.
fn moved_from(planned: &pipeline::Plan, changes: &[Change]) -> Option<usize> {
    (planned.operations.iter()).position(|op| changed(changes, op.id))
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

/// The gesture's choice by the start's times, `chosen` (decisions 132 and 176), with its
/// frozen cost and the operations it freezes, `frozen`, or why nothing freezes, where
/// `freezes` says whether `engine.freeze_slow_drags` is on.
fn choice_line(chosen: Option<&DragChosen>, frozen: &[&str], freezes: bool) -> String {
    let Some(chosen) = chosen else {
        return "no choice yet, a pass it reruns has no time".to_owned();
    };
    let lowering = chosen.lowering;
    let cost = match chosen.frozen {
        None if !freezes => "freezing is off".to_owned(),
        None => "nothing freezes".to_owned(),
        // An exact step within the budget, which would have frozen past it, or a step
        // lowered alone, which freezing would lower no less.
        Some(cost) if !lowering.frozen() => format!(
            "{}, nothing frozen; {:.2} ms a step with {} frozen",
            match lowering {
                Lowering::Lowered(_) => "freezing would lower it no less",
                Lowering::Undecided
                | Lowering::Fitted
                | Lowering::Trying { .. }
                | Lowering::Frozen(_) => "within the budget",
            },
            cost.total_ms(),
            frozen.join(", ")
        ),
        Some(cost) => {
            let lowered = (lowering.scale()).map_or(String::new(), |scale| {
                format!(", predicted {:.2} ms", cost.at(scale))
            });
            format!(
                "{:.2} ms a step with {} frozen, {:.2} ms of it at full resolution{lowered}",
                cost.total_ms(),
                frozen.join(", "),
                cost.full_ms
            )
        }
    };
    format!("{}: {cost}", lowering.name())
}

#[cfg(test)]
mod tests;
