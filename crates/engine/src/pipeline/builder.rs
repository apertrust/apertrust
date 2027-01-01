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

//! A plan as it is built ([`build`]): the ordered instances prepared one by one, each
//! writing a buffer of the region it makes, with the viewport's downscale, an export's
//! resample at a size, a viewport's tiles and each pass's row strips (decision 14), and
//! the keys of its cache points and whole-image results (decisions 12 and 15).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use apertrust_plugin::{
    Binding, Format, ImageContext, ImageDesc, Kernel, Manifest, NotPorted, Operation, ParamValues,
    Pass, PassKind, PipeKind, Prepared, ReadoutPass, Resource, Slot, Stage, Strips,
};

use super::*;
use crate::resample::{AxisPlan, input_length};

/// What [`build`] plans: the ordered instances, the image, the pipe's input and the pipe,
/// within the limits, with geometry where `regions` say, and a detail below 1 as its
/// region does ([`plan_as`]).
pub(super) struct Planning<'a> {
    pub(super) ordered: &'a [&'a Instance<'a>],
    pub(super) image: &'a ImageContext,
    pub(super) input: ImageDesc,
    pub(super) pipe: Pipe,
    pub(super) limits: &'a Limits,
    pub(super) regions: Option<&'a Regions>,
    pub(super) as_region: Option<AsRegion>,
    /// Whether a geometry drag holds the fitted viewport's or the detail's scale, padding
    /// its first region and giving the buffers after its start headroom (decision 16).
    pub(super) held: bool,
}

/// Plans the ordered instances, the viewport's in tiles if `tiling` says, with the lines
/// to log, each with whether it is detail.
#[expect(
    clippy::too_many_lines,
    reason = "planning in one pass over the ordered instances"
)]
pub(super) fn build(
    at: &Planning,
    tiling: Option<&Tiling>,
) -> Result<(Plan, Vec<String>), PlanError> {
    let Planning {
        ordered,
        image,
        input,
        pipe,
        limits,
        regions,
        ..
    } = *at;
    // The stage the operations after the raw stage start in, at full resolution.
    let stage = match regions {
        Some(regions) => regions.start.full,
        // A tile's RGBA input after a split past a geometry lies in that geometry's
        // stage, though no operation of the tile's own moves pixels (decision 16).
        None if input.format == Format::Rgba && !input.extent.contains(&0) => input.extent,
        None => [image.width, image.height],
    };
    let at_size = match regions.and_then(|regions| regions.at_size.clone()) {
        Some(at_size) => Some(at_size),
        None => AtSize::of(pipe, ordered, image, &input, stage)?,
    };
    // The part of the developed image at full resolution the raw stage makes: the
    // whole image, or a tile's region, or with geometry the region the operations after
    // it read (decision 16), or at a size the region a tile's resample reads (decision
    // 56). The viewport's demosaic always makes the whole image.
    let region = match (pipe, regions) {
        (Pipe::Viewport { .. }, _) | (Pipe::Export | Pipe::Resampled(_), None) => None,
        (Pipe::Tile { region, .. }, None) => Some(
            at_size
                .as_ref()
                .map_or(region, |at_size| at_size.input_region()),
        ),
        (Pipe::Detail { region, .. }, None) => Some(region),
        (Pipe::Export | Pipe::Resampled(_) | Pipe::Tile { .. }, Some(regions)) => {
            Some(regions.region)
        }
        // A detail's start writes the first region padded through a geometry drag, which
        // the engine's `region` copy then cuts (decision 16).
        (Pipe::Detail { .. }, Some(regions)) => Some(regions.first),
    };
    // Below 1, a detail's region is at its scale, and the raw stage, or the copy from
    // demosaic's image, makes the region at full resolution its footprints cover
    // (decision 99).
    let detail = match (pipe, region) {
        (Pipe::Detail { scale, .. }, Some(scaled)) if scale < 1.0 => {
            // With geometry, the scale `regions` worked out; without, the output is the
            // developed image's stage. Both from `detail_fitted` and `detail_scale`.
            let (whole, context_scale) = match regions {
                Some(regions) => (regions.start.scaled, regions.start.scale),
                None => (
                    at_scale(stage, detail_fitted(stage, scale, at.as_region)),
                    detail_scale(stage, scale, at.as_region),
                ),
            };
            if !within(scaled, whole) {
                return Err(PlanError::Detail {
                    operation: "the detail",
                    what: "its region is empty or not inside its input",
                });
            }
            Some(DetailStart {
                region: scaled,
                whole,
                scale: context_scale,
            })
        }
        _ => None,
    };
    let region = match detail {
        Some(start) => Some(footprints(start.region, stage, start.whole)),
        None => region,
    };
    let mut builder = Builder {
        plan: Plan {
            pipe,
            image: image.clone(),
            input,
            operations: Vec::new(),
            work: Vec::new(),
            work_used: Vec::new(),
            scratch: Vec::new(),
            scratch_used: Vec::new(),
            cached: Vec::new(),
            edit_cache: None,
            edit_used: None,
            tiled: None,
            resample: None,
            fitting: None,
            left_out_notes: Vec::new(),
            deferred: Vec::new(),
        },
        reserved: Vec::new(),
        limits: *limits,
        current: Buffer::Input,
        current_desc: input,
        key: {
            let mut hasher = DefaultHasher::new();
            hash_desc(&input, &mut hasher);
            hasher.finish()
        },
        context: match region {
            Some(region) => ImageContext {
                region,
                ..image.clone()
            },
            None => image.clone(),
        },
        downscaled: false,
        tiling: tiling.cloned(),
        slot: None,
        slots: Slots::default(),
        sizing: false,
        lines: Vec::new(),
        regions: regions.cloned(),
        stage,
        scaled: None,
        full_resolution: None,
        scaled_origin: None,
        at_size,
        detail,
        offers_full_resolution: at.as_region.is_none_or(|region| region.full_resolution),
    };
    // A tile past its export's resample starts at the export's scale.
    if let Some(at_size) = builder.at_size.as_ref().filter(|at| !at.pending) {
        let [x, y, ..] = at_size.region;
        builder.context.scale = at_size.resample.scale;
        builder.scaled = Some(at_size.resample.output);
        builder.scaled_origin = Some([x, y]);
        builder.plan.resample = Some(0..0);
    }
    // A detail's region lies inside its input, which its copy cuts it from whole: from
    // demosaic's image, with no reach to grow it by, the copy is the region itself, which
    // one past the image's edge would leave clipped or one before the input's corner
    // shifted; from a mosaic, the developed image the raw stage makes of it (decision 99).
    if let (Pipe::Detail { .. }, Some([x, y, width, height])) = (pipe, region) {
        let ([left, top], size) = match input.format {
            Format::Rgba => (input.origin, [input.width, input.height]),
            Format::Mosaic | Format::Mosaic16 => ([0, 0], [image.width, image.height]),
        };
        let inside = |start: u32, length: u32, from: u32, size: u32| {
            let end = start.checked_add(length);
            length > 0 && start >= from && end.is_some_and(|end| end - from <= size)
        };
        if !(inside(x, width, left, size[0]) && inside(y, height, top, size[1])) {
            return Err(PlanError::Detail {
                operation: "the detail",
                what: "its region is empty or not inside its input",
            });
        }
    }
    // Below 1, a detail's downscale reads demosaic's image in place, copying nothing, and
    // in tiles each tile copies its own part.
    let copies = detail.is_none() || (input.format.is_mosaic() && tiling.is_none());
    if let (Pipe::Tile { .. } | Pipe::Detail { .. }, Some(region), true) = (pipe, region, copies) {
        // The tile's operations need the region grown by their radii.
        let border: u32 = ordered
            .iter()
            .map(|instance| instance.operation.manifest().radius)
            .sum();
        // A detail's copy holds the pattern at any phase, so a pan updates its plan in place.
        let phases = matches!(pipe, Pipe::Detail { .. });
        builder.tile_input(region, border, phases)?;
    }
    // A detail's start from demosaic's image: its copy of its region at 1, its downscale
    // below; from a mosaic, after demosaic, below, its copy a cache point too.
    if let Pipe::Detail { .. } = pipe {
        if input.format == Format::Rgba {
            builder.detail_start()?;
        } else {
            builder.cache_current();
        }
    }
    // The raw-stage instances the viewport's tiles run, from the tiling's split on.
    let mut tiled = Vec::new();
    let mut started = false;
    for (index, &instance) in ordered.iter().enumerate() {
        let stage = instance.slot().stage;
        if stage != Stage::Raw {
            builder.viewport(&tiled)?;
            builder.detail_start()?;
            if !started {
                started = true;
                builder.start()?;
            }
        } else if tiling.is_some_and(|tiling| index >= tiling.split) {
            tiled.push(instance);
            continue;
        }
        builder.resample(index)?;
        let staged = regions.and_then(|regions| regions.staged[index]);
        // A round's area is told to its operation alone, the plan's last (decision 99).
        builder.add(instance, staged, index + 1 == ordered.len())?;
    }
    if builder.current_desc.format == Format::Rgba || !tiled.is_empty() {
        builder.viewport(&tiled)?;
        builder.detail_start()?;
    }
    builder.resample(ordered.len())?;
    let mut plan = builder.plan;
    if let (Pipe::Viewport { .. } | Pipe::Detail { .. }, Some(regions)) = (pipe, regions) {
        plan.fitting = Some(Fitting {
            scale: regions.fitted,
            region: regions.first,
            held: at.held,
        });
    }
    if at.held {
        headroom(&mut plan);
    }
    Ok((plan, builder.lines))
}

/// Where among `ordered` an export at a size resamples (decisions 15 and 56): the index
/// of the first instance after it. With high quality resampling, or above a scale of 1, at
/// finalscale's place, every operation before it at full resolution. Without, after the
/// last instance whose whole-image results are computed at full resolution
/// ([`Operation::whole_image_at_full_resolution`], haze removal's, decision 15), so that
/// it runs as in the full-size export, and after the raw stage while none is planned.
pub(super) fn resample_place(
    ordered: &[&Instance],
    image: &ImageContext,
    finalscale: bool,
) -> Result<usize, PlanError> {
    let slot = |instance: &&Instance| instance.slot();
    let first = |past: &dyn Fn(Slot) -> bool| {
        ordered
            .iter()
            .position(|instance| past(slot(instance)))
            .unwrap_or(ordered.len())
    };
    if finalscale {
        return Ok(first(&|slot| slot.pipeline_order(&FINALSCALE).is_gt()));
    }
    let mut place = first(&|slot| slot.stage != Stage::Raw);
    for (index, instance) in ordered.iter().enumerate() {
        let params = resolve(instance, image)?;
        if instance.operation.whole_image_at_full_resolution(&params) {
            place = place.max(index + 1);
        }
    }
    Ok(place)
}

/// An export at a size, as a plan of it meets it (decision 56).
#[derive(Debug, Clone)]
pub(super) struct AtSize {
    pub(super) resample: Resample,
    /// The plan's output region at the export's scale: the whole output, or a tile.
    pub(super) region: [u32; 4],
    /// Whether the plan has the resample still to run: not once it has, nor where the
    /// plan's input is past it.
    pub(super) pending: bool,
    /// Where it resamples: before the instance of the plan at this index, or at the end.
    pub(super) place: usize,
    /// The resample's plans across and down, of the region the untiled plan resamples;
    /// `None` at a scale of 1, where darktable copies the output's part of the image
    /// (`copymode`).
    pub(super) plans: Option<[AxisAt; 2]>,
}

/// One axis of the export's resample of the region of its stage the untiled plan makes,
/// as darktable resamples a region of interest (`dt_interpolation_resample_roi`): its
/// plan from the region's first pixel at the export's scale, `output`, and from the
/// input pixel at full resolution its input starts at, `input`, the region's start over
/// the scale truncated, as darktable's demosaic and finalscale take it back
/// (`modify_roi_in`). The whole stage's, from 0, without geometry.
#[derive(Debug, Clone)]
pub(super) struct AxisAt {
    pub(super) plan: AxisPlan,
    pub(super) output: u32,
    pub(super) input: u32,
}

impl AxisAt {
    /// The plan of `length` pixels at the export's scale from `start` on, in a stage
    /// `image` pixels long at full resolution: its input from `start / scale`, truncated,
    /// as long as darktable's pipe gives it ([`input_length`]), within the stage.
    pub(super) fn new(start: u32, length: u32, resample: &Resample, image: u32) -> Self {
        let input = ((start as f32 / resample.scale) as u32).min(image - 1);
        let span =
            input_length(length, resample.scale, image, resample.finalscale).min(image - input);
        Self {
            plan: AxisPlan::new(span, length, resample.scale),
            output: start,
            input,
        }
    }

    /// The input pixels at full resolution the output pixels `range` of the stage at the
    /// export's scale read.
    pub(super) fn input_span(&self, range: Range<u32>) -> Range<u32> {
        let span = (self.plan).input_span(range.start - self.output..range.end - self.output);
        span.start + self.input..span.end + self.input
    }

    /// The plan of the output pixels `range` of the stage alone, each tap's input pixel
    /// counted from `base`, at or after the plan's input, in the stage at full resolution.
    fn slice(&self, range: Range<u32>, base: u32) -> AxisPlan {
        (self.plan).slice(
            range.start - self.output..range.end - self.output,
            base - self.input,
        )
    }
}

impl AtSize {
    /// What `pipe` asks of a plan of `ordered` from `input` in a stage of `stage` at full
    /// resolution: a whole export at a size always resamples; a tile of one does unless
    /// its input is an RGBA image past the resample's place, one whose operations all
    /// come after it ([`resample_place`]).
    fn of(
        pipe: Pipe,
        ordered: &[&Instance],
        image: &ImageContext,
        input: &ImageDesc,
        stage: [u32; 2],
    ) -> Result<Option<Self>, PlanError> {
        let (resample, region) = match pipe {
            Pipe::Resampled(resample) => (resample, [0, 0, resample.output[0], resample.output[1]]),
            Pipe::Tile {
                region,
                resample: Some(resample),
            } => (resample, region),
            Pipe::Export
            | Pipe::Viewport { .. }
            | Pipe::Tile { resample: None, .. }
            | Pipe::Detail { .. } => {
                return Ok(None);
            }
        };
        let place = resample_place(ordered, image, resample.finalscale)?;
        let past = matches!(pipe, Pipe::Tile { .. }) && input.format == Format::Rgba && place == 0;
        let plans = (!past && resample.scale != 1.0).then(|| {
            [0, 1].map(|axis| {
                let output = resample.output[axis];
                AxisAt::new(0, output, &resample, stage[axis])
            })
        });
        Ok(Some(Self {
            resample,
            region,
            pending: !past,
            place,
            plans,
        }))
    }

    /// The region at full resolution the plan's resample reads, its output region walked
    /// back through its plans; the output region itself where the plan's input is past
    /// it, or at a scale of 1.
    pub(super) fn input_region(&self) -> [u32; 4] {
        let Some([across, down]) = self.plans.as_ref().filter(|_| self.pending) else {
            return self.region;
        };
        let [x, y, width, height] = self.region;
        let columns = across.input_span(x..x + width);
        let rows = down.input_span(y..y + height);
        [
            columns.start,
            rows.start,
            columns.len() as u32,
            rows.len() as u32,
        ]
    }
}

/// A plan as it is built: where the image is so far and what produced it.
struct Builder {
    plan: Plan,
    /// Working buffers no later operation may write: the cache points'.
    reserved: Vec<bool>,
    limits: Limits,
    current: Buffer,
    current_desc: ImageDesc,
    /// The key of what `current` holds.
    key: u64,
    /// The image context the next operation sees, at its scale.
    context: ImageContext,
    downscaled: bool,
    /// The viewport's tiles, when it has them.
    tiling: Option<Tiling>,
    /// Inside a viewport tile, the place of the next operation in it, whose buffers it
    /// shares with the same operation in every other tile.
    slot: Option<usize>,
    slots: Slots,
    /// While a tile sizes the tiles' buffers, its operations are dropped afterwards.
    sizing: bool,
    /// Each operation's lines, for trace level: only the plan `plan` returns logs them.
    lines: Vec<String>,
    /// Where geometry takes the image, when an operation moves pixels (decision 16).
    regions: Option<Regions>,
    /// The stage the next operation writes, at full resolution: the developed image, an
    /// RGBA input's own, or the last geometry's output.
    stage: [u32; 2],
    /// That stage at the pipe's scale once the pipe has left full resolution (decision
    /// 15): after the viewport's downscale its fitted size, with geometry each stage's
    /// at the viewport's scale, and after an export's resample its output. `None` before
    /// them, where it is `stage`.
    scaled: Option<[u32; 2]>,
    /// In an untiled viewport without geometry, the full-resolution image its downscale
    /// read, for an operation that computes its whole-image results at full resolution
    /// (decision 15).
    full_resolution: Option<FullImage>,
    /// In an export at a size, after its resample, the corner of the plan's output region
    /// at the export's scale, where every later operation's output lies (decision 56).
    scaled_origin: Option<[u32; 2]>,
    /// The export's size and its resample, in an export at a size.
    at_size: Option<AtSize>,
    /// A detail's start below 1 (decision 99).
    detail: Option<DetailStart>,
    /// Whether a detail below 1 may offer demosaic's image at full resolution
    /// ([`plan_as`]).
    offers_full_resolution: bool,
}

/// Where a detail below 1 starts (decision 99): its region and the whole of the stage it
/// starts in at its scale, the developed image's or, with geometry, the region the
/// operations after the raw stage read, and the scale its operations run at, from
/// [`detail_scale`], which its downscale and its tiles take.
#[derive(Debug, Clone, Copy)]
pub(super) struct DetailStart {
    region: [u32; 4],
    whole: [u32; 2],
    scale: f32,
}

/// The full-resolution image the viewport's downscale read (decision 15): the buffer
/// that holds it, a cache point or the input, what it is, and its key.
#[derive(Debug, Clone, Copy)]
struct FullImage {
    buffer: Buffer,
    desc: ImageDesc,
    key: u64,
}

/// The buffers the operations of a viewport's tiles write, by their place in a tile:
/// each working buffer as large as the largest tile's image, each scratch buffer as the
/// largest tile's.
#[derive(Default)]
struct Slots {
    outputs: Vec<usize>,
    scratch: Vec<Vec<usize>>,
}

/// Where an operation's output lies, for the pass header's origin.
#[derive(Clone, Copy)]
enum Place {
    /// On the sensor, as the raw stage's images place themselves: the origin is 0.
    Sensor,
    /// In the developed image, at the pipe's region's corner and scale.
    Region,
    /// At this corner of the image at the pipe's scale.
    At([u32; 2]),
}

impl Builder {
    /// Prepares an instance for the current image, and adds it; with geometry, at the
    /// place `staged` gives it (decision 16).
    fn add(
        &mut self,
        instance: &Instance,
        staged: Option<Staged>,
        last: bool,
    ) -> Result<(), PlanError> {
        let operation = instance.operation;
        let manifest = operation.manifest();
        let id = manifest.id;
        // The raw stage reads mosaics; every later stage reads RGBA.
        if self.current_desc.format.is_mosaic() != (manifest.slot.stage == Stage::Raw) {
            return Err(PlanError::Format {
                operation: id,
                stage: manifest.slot.stage,
                format: self.current_desc.format,
            });
        }
        let params = resolve(instance, &self.context)?;
        let head = format!("{} params:", named(id, instance.number));
        let lines = pack(&head, &describe(operation.schema(), &params));
        self.lines.extend(lines);
        let full_resolution = self.full_resolution_for(id, operation, &params);
        // A geometry is told its output region and, on its input, its bounds; every other
        // operation no output region, and its input's own region as its bounds (decision
        // 25). Every one is told the window the whole output needs of its stage, where
        // that is less than the stage, a first round's worked back from the one its
        // caller gives; a plan without geometry keeps that one (decision 16).
        let geometry = staged.filter(|staged| staged.geometry);
        let context = ImageContext {
            full_resolution: full_resolution.map(|full| full.desc),
            output_region: geometry.map(|staged| staged.region),
            window: staged.map_or(self.context.window, |staged| staged.window),
            round_area: self.context.round_area.filter(|_| last),
            ..self.context.clone()
        };
        let input = ImageDesc {
            bounds: geometry
                .and_then(|staged| staged.bounds)
                .unwrap_or(self.current_desc.region()),
            ..self.current_desc
        };
        let mut prepared = operation.prepare(&params, &context, &input)?;
        // The setup work it left out stays with the plan, once however many tiles prepare
        // it, whether it runs or has nothing to do (decision 179).
        for work in std::mem::take(&mut prepared.deferred) {
            let deferred = Deferred {
                operation: id,
                work,
            };
            if !self.plan.deferred.contains(&deferred) {
                self.plan.deferred.push(deferred);
            }
        }
        // An operation that moves no pixel and runs no pass, keeping its input as it is,
        // has nothing to do with these parameters: it leaves the plan, as darktable's
        // `commit_params` disables its piece (orientation at no rotation, decision 16).
        if staged.is_none_or(|staged| !staged.geometry)
            && manifest.slot.stage != Stage::Raw
            && prepared.passes.is_empty()
            && prepared.scratch.is_empty()
            && prepared.output == input
        {
            tracing::debug!(target: "pipe", "{id}: nothing to do, left out of the plan");
            // What it tells of this render stays with the plan (decision 171).
            if !prepared.notes.is_empty() {
                let after = self.plan.operations.len();
                (self.plan.left_out_notes).push((after, id, instance.number, prepared.notes));
            }
            return Ok(());
        }
        for pass in &prepared.passes {
            // Spatial passes cover the whole image until regions arrive (step 5), as
            // reductions always do: their partial results and the statistic stay in
            // the operation's scratch buffers for its later passes (decision 15).
            for binding in &pass.bindings {
                let valid = match binding.resource {
                    Resource::Table(index) => index < pass.tables.len(),
                    Resource::Scratch(index) => index < prepared.scratch.len(),
                    Resource::FullResolution => full_resolution.is_some(),
                    Resource::Input | Resource::Output | Resource::Uniforms => true,
                    // A readout's counts and places, bound by its own pass alone
                    // (decisions 19 and 139).
                    Resource::Readout | Resource::ReadoutPlaces => false,
                };
                if !valid {
                    return Err(PlanError::Binding {
                        operation: id,
                        resource: binding.resource,
                    });
                }
            }
        }
        // A drag may freeze only what the whole-image passes compute (decision 176).
        drag_freeze::refuse_misplaced(id, &prepared.passes)?;
        let place = match staged {
            _ if manifest.slot.stage == Stage::Raw => Place::Sensor,
            Some(staged) => {
                let covers = operation.whole_image_covers_window(&params);
                self.place(id, staged, covers, &mut prepared)?;
                Place::At([staged.region[0], staged.region[1]])
            }
            None => Place::Region,
        };
        // Demosaic's image lies at the corner of the region the raw stage makes, every
        // later one where its header's origin says (decision 16).
        if prepared.output.format == Format::Rgba && staged.is_none() {
            let [x, y, ..] = self.context.region;
            prepared.output.origin = match place {
                Place::Sensor => [x, y],
                Place::Region | Place::At(_) => self.origin(place),
            };
        }
        // A geometry that is a translation of its input region runs no pass: its output
        // is its input's buffer, the origin moved.
        let in_place = staged.is_some_and(|staged| staged.geometry) && prepared.passes.is_empty();
        // The edit cache may keep this input: it is sized for the largest image after
        // its start, which after a geometry need not be the first (decision 16).
        if let Some(edit) = &mut self.plan.edit_cache
            && self.current_desc.buffer_size() > edit.buffer_size()
        {
            *edit = self.current_desc;
        }
        let scratch: Vec<u64> = prepared.scratch.iter().map(|s| s.bytes).collect();
        let input_key = self.key;
        let input_desc = self.current_desc;
        self.push(
            (id, instance.number),
            manifest.version,
            operation.kernel(),
            &instance.slot().to_string(),
            place,
            prepared.output,
            prepared.passes,
            scratch.clone(),
            in_place,
        )?;
        let planned = self.plan.operations.last_mut().expect("just pushed");
        planned.tiles_whole_image_passes = operation.tiles_whole_image_passes(&params);
        planned.first_round_overlap = operation.first_round_overlap(&params, &context, &input);
        // Asked only of an operation whose first round is in tiles (decision 99).
        planned.whole_image_reach = (planned.tiles_whole_image_passes)
            .then(|| operation.whole_image_reach(&params, &context))
            .flatten();
        planned.window = context.window;
        planned.full_resolution = full_resolution.map(|full| full.buffer);
        planned.notes = std::mem::take(&mut prepared.notes);
        planned.interim = prepared.scratch.iter().map(|s| s.interim).collect();
        if let (Some(full), Some(whole)) = (full_resolution, &mut planned.whole_image) {
            whole.full_resolution = full_resolution_part(
                full.key,
                id,
                manifest.version,
                &planned.passes[..whole.passes],
                &scratch,
            );
        }
        // Its readouts, in the fitted viewport alone, outside its tiles (decision 19).
        if matches!(self.plan.pipe, Pipe::Viewport { .. }) && self.slot.is_none() {
            let readouts = std::mem::take(&mut prepared.readouts);
            let of = Of {
                manifest,
                kernel: operation.kernel(),
                instance: instance.number,
                own: true,
            };
            // A readout's pass binds its input whole, so over one binding, as a 61 MP
            // mosaic on lavapipe, it reads nothing (decision 14).
            let binds = input_desc.buffer_size() <= self.limits.binding;
            planned.readouts_too_large = !binds && !readouts.is_empty();
            planned.readouts = (readouts.into_iter())
                .filter(|_| binds)
                .map(|readout| planned_readout(input_key, &of, planned, readout))
                .collect::<Result<_, _>>()?;
        }
        if let Some(staged) = staged.filter(|staged| staged.geometry) {
            // What its output depends on that its prepared bytes need not hold, a
            // translation having none: the region it reads and the stage it makes.
            let mut hasher = DefaultHasher::new();
            (planned.key, staged.input, staged.extent).hash(&mut hasher);
            planned.key = hasher.finish();
            self.key = planned.key;
        }
        Ok(())
    }

    /// The full-resolution image, and its buffer, that `operation` with `params` may
    /// compute its whole-image results from in the viewport (decision 15): where it
    /// opts in, and comes straight after the untiled viewport's downscale, so that image
    /// is its input at full resolution. Elsewhere it estimates at the pipe's scale, as
    /// every operation does, logged: in a tiled viewport, whose full resolution exists
    /// a tile at a time, after another operation at the viewport's scale, which the
    /// first operation ported between demosaic and it, denoise, will need to run at full
    /// resolution first. A detail below 100% (decision 99) follows the viewport, its full
    /// resolution in tiles where it starts from a tiled viewport's mosaic.
    fn full_resolution_for(
        &self,
        id: &'static str,
        operation: &dyn Operation,
        params: &ParamValues,
    ) -> Option<FullImage> {
        if !operation.whole_image_at_full_resolution(params)
            || self.context.pipe != PipeKind::Viewport
        {
            return None;
        }
        let after_downscale = self
            .plan
            .operations
            .last()
            .is_some_and(|op| op.id == DOWNSCALE.name);
        let full = self.full_resolution.filter(|_| after_downscale);
        if full.is_none() && self.downscaled {
            // A detail from a tiled viewport's mosaic holds its full resolution a region or
            // a tile at a time.
            let detail = matches!(self.plan.pipe, Pipe::Detail { .. });
            let tiled = match detail {
                true => self.plan.input.format.is_mosaic(),
                false => self.plan.tiled.is_some(),
            };
            let pipe = if detail { "detail" } else { "viewport" };
            let why = if tiled {
                "is in tiles"
            } else {
                "is not its input"
            };
            tracing::debug!(
                target: "pipe",
                "{id}: whole-image results at the {pipe}'s scale, as its full resolution {why}"
            );
        }
        full
    }

    /// With geometry, checks that an operation after the raw stage got the region of its
    /// input it reads and made its output region, and places its output there: the
    /// planner works regions backward through geometries alone, so every other
    /// operation must keep the size it is given (decision 16).
    fn place(
        &mut self,
        id: &'static str,
        staged: Staged,
        covers_window: bool,
        prepared: &mut Prepared,
    ) -> Result<(), PlanError> {
        // A whole-image pass covers its stage at the pipe's scale (decision 16), or, before
        // a geometry that keeps part of that stage, as crop's window, that part alone,
        // `ImageContext::window`, where its operation covers it, as haze removal's and
        // the tone equalizer's do.
        if staged.window.is_some()
            && !covers_window
            && prepared
                .passes
                .iter()
                .any(|pass| pass.kind == PassKind::Reduction)
        {
            return Err(PlanError::Geometry {
                operation: id,
                what: "whole-image passes before a geometry that keeps part of their stage \
                       are not planned yet",
            });
        }
        // A warp's input rows vary from strip to strip, and a quarter turn reads every
        // input row for any output row (decision 16).
        if staged.geometry && prepared.passes.iter().any(|pass| pass.strips.is_some()) {
            return Err(PlanError::Geometry {
                operation: id,
                what: "its passes take no row strips",
            });
        }
        let got = self.current_desc;
        if got.region() != staged.input {
            return Err(PlanError::Region {
                operation: id,
                made: false,
                desc: Box::new(got),
                region: staged.input,
            });
        }
        let made = prepared.output;
        let [.., width, height] = staged.region;
        if made.format != Format::Rgba || [made.width, made.height] != [width, height] {
            return Err(PlanError::Region {
                operation: id,
                made: true,
                desc: Box::new(made),
                region: staged.region,
            });
        }
        let translation = [got.width, got.height] == [width, height];
        if staged.geometry
            && prepared.passes.is_empty()
            && !(translation && prepared.scratch.is_empty())
        {
            return Err(PlanError::Geometry {
                operation: id,
                what: "it runs no pass, but does not keep its input region's size",
            });
        }
        prepared.output.origin = [staged.region[0], staged.region[1]];
        self.stage = staged.extent;
        self.scaled = Some(staged.scaled);
        Ok(())
    }

    /// The pass header's origin of an output at `place`.
    fn origin(&self, place: Place) -> [u32; 2] {
        let scale = self.context.scale;
        match place {
            Place::Sensor => [0, 0],
            // After an export's resample, at its output region's corner at its scale.
            Place::Region if self.scaled_origin.is_some() => {
                self.scaled_origin.expect("just checked")
            }
            // Images after the raw stage lie in the developed image, a tile's at its
            // corner.
            Place::Region => {
                let [x, y, ..] = self.context.region;
                [(x as f32 * scale) as u32, (y as f32 * scale) as u32]
            }
            Place::At(origin) => origin,
        }
    }

    /// Adds an operation reading the current image, its output in a working buffer.
    #[allow(
        clippy::too_many_arguments,
        reason = "one operation's whole description"
    )]
    fn push(
        &mut self,
        (id, instance): (&'static str, u32),
        version: u32,
        kernel: &'static Kernel,
        slot: &str,
        place: Place,
        mut output_desc: ImageDesc,
        passes: Vec<Pass>,
        scratch: Vec<u64>,
        in_place: bool,
    ) -> Result<(), PlanError> {
        if output_desc.width == 0 || output_desc.height == 0 {
            return Err(PlanError::Empty {
                operation: id,
                desc: Box::new(output_desc),
            });
        }
        // Every RGBA image is a region of its stage's (decision 16), which whole-image
        // passes cover at the pipe's scale (decision 15).
        if output_desc.format == Format::Rgba {
            output_desc.extent = self.stage;
            output_desc.scaled_extent = self.scaled.unwrap_or(self.stage);
        }
        // Its own region, whatever bounds the description it was made from held (decision
        // 25).
        output_desc.bounds = output_desc.region();
        let origin = self.origin(place);
        // A geometry's translation writes nothing: its output is its input's buffer.
        let output = if in_place {
            self.current
        } else {
            Buffer::Work(self.work_buffer(id, &output_desc)?)
        };
        let plan = &mut self.plan;
        let line = format!(
            "{} at {slot}: {} → {output_desc}, {}{}",
            named(id, instance),
            self.current_desc,
            count(passes.len(), "pass", "passes"),
            if scratch.is_empty() {
                String::new()
            } else {
                format!(", {} scratch", scratch.len())
            }
        );
        self.lines.push(line);
        let scale = self.context.scale;
        let key = key(
            self.key,
            (id, version, instance),
            scale,
            origin,
            &output_desc,
            &passes,
        );
        // Kept by key in the viewport, outside its tiles, whose operations share buffers.
        let keeps =
            matches!(plan.pipe, Pipe::Viewport { .. } | Pipe::Detail { .. }) && self.slot.is_none();
        let whole_image = keeps
            .then(|| {
                whole_image(
                    self.key,
                    id,
                    version,
                    scale,
                    &output_desc,
                    &passes,
                    &scratch,
                )
            })
            .flatten();
        // The fitted viewport's alone, never tiled: the detail never freezes, and a tiled
        // viewport freezes nothing, the raw stage it runs whole before its tiles included
        // (decision 176).
        let fitted = matches!(plan.pipe, Pipe::Viewport { .. })
            && plan.tiled.is_none()
            && self.tiling.is_none();
        let frozen = (fitted && self.slot.is_none() && self.context.drag_freeze)
            .then(|| drag_freeze::frozen((id, version, instance), scale, &output_desc, &passes))
            .flatten();
        let dispatches: Vec<Vec<Dispatch>> = passes
            .iter()
            .map(|pass| dispatches(pass, &self.current_desc, &output_desc, &self.limits))
            .collect();
        let scratch = match self.slot {
            Some(place) => match self.slots.scratch.get(place) {
                Some(indices) => {
                    if indices.len() != scratch.len() {
                        return Err(PlanError::TileShape {
                            operation: id,
                            what: "number of scratch buffers",
                        });
                    }
                    for (&index, bytes) in indices.iter().zip(scratch) {
                        plan.scratch[index] = plan.scratch[index].max(bytes);
                        if !self.sizing {
                            plan.scratch_used[index] = plan.scratch_used[index].max(bytes);
                        }
                    }
                    indices.clone()
                }
                None => {
                    let indices: Vec<usize> = scratch
                        .into_iter()
                        .map(|bytes| {
                            plan.scratch.push(bytes);
                            plan.scratch_used.push(if self.sizing { 0 } else { bytes });
                            plan.scratch.len() - 1
                        })
                        .collect();
                    self.slots.scratch.push(indices.clone());
                    indices
                }
            },
            None => scratch
                .into_iter()
                .map(|bytes| {
                    plan.scratch.push(bytes);
                    plan.scratch_used.push(bytes);
                    plan.scratch.len() - 1
                })
                .collect(),
        };
        plan.operations.push(PlannedOperation {
            id,
            instance,
            kernel,
            input: self.current,
            output,
            output_desc,
            passes,
            dispatches,
            scratch,
            interim: Vec::new(),
            scale,
            origin,
            extent: self.stage,
            key,
            tiles_whole_image_passes: false,
            first_round_overlap: 1,
            whole_image_reach: None,
            whole_image,
            frozen,
            full_resolution: None,
            window: None,
            readouts: Vec::new(),
            readouts_too_large: false,
            notes: Vec::new(),
        });
        (self.current, self.current_desc, self.key) = (output, output_desc, key);
        if let Some(place) = &mut self.slot {
            *place += 1;
        }
        Ok(())
    }

    /// The working buffer an operation writes `output_desc` to: in a viewport tile, the
    /// buffer of the operation at its place in every tile; otherwise one that fits and
    /// that nothing still needs, or a new one.
    fn work_buffer(
        &mut self,
        id: &'static str,
        output_desc: &ImageDesc,
    ) -> Result<usize, PlanError> {
        let plan = &mut self.plan;
        Ok(match self.slot {
            // In a viewport tile, the buffer of the operation at this place in every
            // tile, as large as the largest image it holds.
            Some(place) => {
                let index = match self.slots.outputs.get(place) {
                    Some(&index) => index,
                    None => {
                        // Grown below by the first image it holds.
                        let empty = ImageDesc {
                            width: 0,
                            height: 0,
                            ..*output_desc
                        };
                        plan.work.push(empty);
                        plan.work_used.push(empty);
                        self.reserved.push(false);
                        self.slots.outputs.push(plan.work.len() - 1);
                        plan.work.len() - 1
                    }
                };
                // A tile the size its buffers are made for counts towards their size
                // only, not towards what the plan uses.
                let mut grown = vec![&mut plan.work[index]];
                if !self.sizing {
                    grown.push(&mut plan.work_used[index]);
                }
                for held in grown {
                    if held.format != output_desc.format {
                        return Err(PlanError::TileShape {
                            operation: id,
                            what: "output's format",
                        });
                    }
                    if output_desc.buffer_size() > held.buffer_size() {
                        *held = *output_desc;
                    }
                }
                index
            }
            // Never a viewport tile's buffer: its size is what it was made for, not
            // what the plan uses of it.
            None => plan
                .work
                .iter()
                .enumerate()
                .position(|(index, desc)| {
                    desc.fits(output_desc)
                        && self.current != Buffer::Work(index)
                        && !self.reserved[index]
                        && !self.slots.outputs.contains(&index)
                })
                .unwrap_or_else(|| {
                    plan.work.push(*output_desc);
                    plan.work_used.push(*output_desc);
                    self.reserved.push(false);
                    plan.work.len() - 1
                }),
        })
    }

    /// In the viewport pipe, once, where the raw stage ends: makes the image the raw
    /// stage ends with a cache point, downscales it to fit the viewport, makes the
    /// downscale a cache point too, and has every later operation see the viewport's
    /// scale. With tiles, the raw-stage instances in `tiled` run tile by tile first. With
    /// geometry, the developed image is downscaled to the scale the output fits at, into
    /// the first region alone, which the operations after the raw stage read (decision
    /// 16).
    fn viewport(&mut self, tiled: &[&Instance]) -> Result<(), PlanError> {
        // A detail's start in tiles below 1, which then is its first cache point.
        if matches!(self.plan.pipe, Pipe::Detail { .. })
            && let Some(tiling) = self.tiling.take()
        {
            self.downscaled = true;
            return self.viewport_tiles(&tiling, tiled);
        }
        let Pipe::Viewport { width, height } = self.plan.pipe else {
            return Ok(());
        };
        if self.downscaled {
            return Ok(());
        }
        self.downscaled = true;
        self.cache_current();
        if let Some(tiling) = self.tiling.take() {
            return self.viewport_tiles(&tiling, tiled);
        }
        let full = self.current_desc;
        let ([fitted_width, fitted_height], scale) = match &self.regions {
            Some(regions) => (regions.start.scaled, regions.start.scale),
            None => {
                let (fitted_width, fitted_height) = fit((full.width, full.height), (width, height));
                (
                    [fitted_width, fitted_height],
                    fitted_width as f32 / full.width as f32,
                )
            }
        };
        if (fitted_width, fitted_height) != (full.width, full.height) {
            self.context.scale = scale;
            self.scaled = Some([fitted_width, fitted_height]);
            if self.regions.is_none() {
                self.full_resolution = Some(FullImage {
                    buffer: self.current,
                    desc: full,
                    key: self.key,
                });
            }
            let source = [full.width, full.height];
            let fitted = [fitted_width, fitted_height];
            // With geometry, only the first region, which the operations after the raw
            // stage read, at its corner, where that is less than the image (decision 16):
            // a tight window then keeps the viewport small. Otherwise the whole image, as
            // `main` makes it.
            let region = self.regions.as_ref().and_then(Regions::first_region);
            let pass = downscale_pass(source, fitted, [0, 0, full.width], region)?;
            let [x, y, width, height] = region.unwrap_or([0, 0, fitted_width, fitted_height]);
            let output = ImageDesc {
                width,
                height,
                origin: [x, y],
                ..full
            };
            let place = match region {
                Some(_) => {
                    self.scaled_origin = Some([x, y]);
                    Place::At([x, y])
                }
                None => Place::Region,
            };
            self.push(
                (DOWNSCALE.name, 0),
                1,
                &DOWNSCALE,
                "viewport scale",
                place,
                output,
                vec![pass],
                Vec::new(),
                false,
            )?;
            self.cache_current();
        }
        self.plan.edit_cache = Some(self.current_desc);
        Ok(())
    }

    /// In an export at a size, its resample (decision 56), when the plan still has it to
    /// run and `next`, the index of the next instance, or at the end their number, is at
    /// or past its place ([`resample_place`]), recording the operations it adds as
    /// [`Plan::resample`].
    fn resample(&mut self, next: usize) -> Result<(), PlanError> {
        if !self
            .at_size
            .as_ref()
            .is_some_and(|at_size| at_size.pending && next >= at_size.place)
        {
            return Ok(());
        }
        let start = self.plan.operations.len();
        self.resample_here()?;
        self.plan.resample = Some(start..self.plan.operations.len());
        Ok(())
    }

    /// The export's resample, here: it reads the current image, the region at full
    /// resolution its plans walk the output region back to, which the operations before
    /// it made, and makes the output region at the export's scale, which every later
    /// operation then runs at. Its two passes, across into scratch and then down, apply
    /// darktable's plans sliced to the region, bound as tables padded to darktable's most
    /// taps a pixel, so every tile of a size binds tables of one size.
    fn resample_here(&mut self) -> Result<(), PlanError> {
        let at_size = self.at_size.as_mut().expect("an export at a size");
        let input = self.current_desc;
        let region = at_size.input_region();
        at_size.pending = false;
        let plans = at_size.plans.take();
        let resample = at_size.resample;
        let [x, y, width, height] = at_size.region;
        let [left, top] = input.origin;
        let held = input.format == Format::Rgba
            && region[0] >= left
            && region[1] >= top
            && region[0] + region[2] <= left + input.width
            && region[1] + region[3] <= top + input.height;
        if !held {
            return Err(PlanError::Region {
                operation: RESAMPLE.name,
                made: false,
                desc: Box::new(input),
                region,
            });
        }
        self.context.scale = resample.scale;
        self.scaled = Some(resample.output);
        self.scaled_origin = Some([x, y]);
        let Some([across, down]) = plans else {
            // At a scale of 1, the output's part of the image, as darktable's resample
            // copies it, cut out where the image is more.
            if input.region() == region {
                return Ok(());
            }
            let params = [input.width, x - left, y - top, 4]
                .iter()
                .flat_map(|word| word.to_le_bytes())
                .collect();
            let output = ImageDesc {
                width,
                height,
                origin: [x, y],
                ..input
            };
            // The copy's header origin is its first row, 0.
            return self.push(
                (REGION.name, 0),
                1,
                &REGION,
                "the export's size",
                Place::Sensor,
                output,
                vec![Pass::per_pixel(params, Vec::new())],
                Vec::new(),
                false,
            );
        };
        // darktable's `maxtapsapixel`, with a tap to spare, as darktable's ceil can round
        // up an integer.
        let most = if resample.scale > 1.0 {
            6
        } else {
            (6.0 / resample.scale).ceil() as usize + 1
        };
        let tables = |plan: AxisAt, range: Range<u32>, base: u32| {
            let pixels = range.len();
            let mut slice = plan.slice(range, base);
            slice.index.resize(pixels * most, 0);
            slice.weight.resize(pixels * most, 0.0);
            slice.tables()
        };
        let rows = region[3];
        let params: Vec<u8> = [input.width, region[1] - top, width, 0]
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let bindings = |image: Binding| {
            vec![
                image,
                Binding::new(2, Resource::Uniforms),
                Binding::new(3, Resource::Table(0)),
                Binding::new(4, Resource::Table(1)),
                Binding::new(5, Resource::Table(2)),
                Binding::new(10, Resource::Scratch(0)),
            ]
        };
        let kind = PassKind::Spatial {
            radius: (3.0 / resample.scale.min(1.0)).ceil() as u32,
        };
        let across = Pass {
            entry_point: "across",
            kind,
            params: params.clone(),
            tables: tables(across, x..x + width, left),
            bindings: bindings(Binding::new(0, Resource::Input)),
            size: Some([width, rows]),
            strips: None,
            bands: false,
            frozen_in_drag: false,
        };
        let down = Pass {
            entry_point: "main",
            kind,
            params,
            tables: tables(down, y..y + height, region[1]),
            bindings: bindings(Binding::new(1, Resource::Output)),
            size: None,
            strips: None,
            bands: false,
            frozen_in_drag: false,
        };
        let output = ImageDesc {
            width,
            height,
            origin: [x, y],
            ..input
        };
        let scratch = u64::from(width) * u64::from(rows) * 16;
        self.push(
            (RESAMPLE.name, 0),
            1,
            &RESAMPLE,
            "the export's size",
            Place::At([x, y]),
            output,
            vec![across, down],
            vec![scratch],
            false,
        )
    }

    /// With geometry, where the operations after the raw stage start: the region the
    /// first of them reads, cut out by the engine's `region` copy when what the raw stage
    /// or a tile's copy made is more (decision 16). An export's demosaic, the viewport's
    /// downscale and a tile's copy make it exactly, so only a viewport at a scale of 1,
    /// which has no downscale, and an RGBA input cut.
    fn start(&mut self) -> Result<(), PlanError> {
        let Some(region) = self.regions.as_ref().map(|regions| regions.region) else {
            return Ok(());
        };
        let current = self.current_desc;
        if current.region() == region {
            return Ok(());
        }
        let [x, y, width, height] = region;
        let [left, top] = current.origin;
        let within_current = x
            .checked_sub(left)
            .zip(y.checked_sub(top))
            .filter(|&(dx, dy)| within([dx, dy, width, height], [current.width, current.height]));
        let Some((dx, dy)) = within_current.filter(|_| current.format == Format::Rgba) else {
            return Err(PlanError::Region {
                operation: REGION.name,
                made: false,
                desc: Box::new(current),
                region,
            });
        };
        let params = [current.width, dx, dy, 4]
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let output = ImageDesc {
            width,
            height,
            origin: [x, y],
            ..current
        };
        // The copy's header origin is its first row, 0.
        self.push(
            (REGION.name, 0),
            1,
            &REGION,
            "the first operation's region",
            Place::Sensor,
            output,
            vec![Pass::per_pixel(params, Vec::new())],
            Vec::new(),
            false,
        )?;
        if self.plan.edit_cache.is_some() {
            self.plan.edit_cache = Some(self.current_desc);
        }
        Ok(())
    }

    /// The viewport's tiles (decision 14): from the raw stage's output, a cache point,
    /// each tile copies its part with the border the `tiled` instances need, runs them,
    /// and downscales the part of the image they make into its part of the viewport
    /// image, which then is a cache point for every later operation, at the viewport's
    /// scale. A detail's tiles below 1 (decision 99) start from the mosaic, the plan's
    /// input, and downscale into its region alone, at its scale.
    fn viewport_tiles(&mut self, tiling: &Tiling, tiled: &[&Instance]) -> Result<(), PlanError> {
        let (source, source_desc) = (self.current, self.current_desc);
        let full = tiling.full;
        let [fitted_width, fitted_height] = tiling.output;
        let [x, y, width, height] = tiling.region.unwrap_or([0, 0, fitted_width, fitted_height]);
        let viewport = ImageDesc {
            width,
            height,
            origin: [x, y],
            ..full
        };
        // A detail's from its start, `detail_scale`'s; the viewport's from its fitted
        // size, as `viewport` takes it.
        let scale = match (&self.detail, &self.regions) {
            (Some(start), _) => start.scale,
            (None, Some(regions)) => regions.start.scale,
            (None, None) => fitted_width as f32 / full.width as f32,
        };
        let border: u32 = tiled
            .iter()
            .map(|instance| instance.operation.manifest().radius)
            .sum();
        let first = self.plan.operations.len();

        // Every tile's buffers hold the nominal tile, the image over the tiles across or
        // down, one footprint and one colour pattern larger: a tile of a viewport cut
        // into n tiles across is at most ⌈source / n⌉ + ⌈source / output⌉ wide, and its
        // copy starts up to a pattern early. The same tiles at a smaller viewport whose
        // footprint is no larger then always fit these buffers, and at one whose
        // footprint is larger they usually do; a larger viewport needs a larger
        // viewport image. A tile that large, its operations prepared and dropped, sizes them.
        let period = self
            .context
            .camera
            .as_ref()
            .and_then(|camera| camera.cfa.as_ref())
            .map_or([1, 1], |cfa| [cfa.width, cfa.height]);
        let image = [full.width, full.height];
        // The tiles across and down, and the source they cover between them: the whole
        // image, or a detail's footprints.
        let corner = tiling.tiles.first().map_or([0; 4], |tile| tile.output);
        let across = [1, 0].map(|axis: usize| {
            (tiling.tiles.iter())
                .filter(|tile| tile.output[axis] == corner[axis])
                .count() as u32
        });
        let covered: [u32; 2] = std::array::from_fn(|axis| {
            let ends = (tiling.tiles.iter()).map(|tile| tile.source[axis] + tile.source[axis + 2]);
            let starts = (tiling.tiles.iter()).map(|tile| tile.source[axis]);
            ends.max().unwrap_or(0) - starts.min().unwrap_or(0)
        });
        let probe: [u32; 2] = std::array::from_fn(|axis| {
            let nominal = covered[axis].div_ceil(across[axis].max(1));
            let footprint = image[axis].div_ceil(tiling.output[axis]);
            let largest = tiling.tiles.iter().map(|tile| tile.source[axis + 2]).max();
            (nominal + footprint + period[axis])
                .max(largest.unwrap_or(0))
                .min(image[axis])
        });
        let probe = [
            (image[0] - probe[0]) / 2,
            (image[1] - probe[1]) / 2,
            probe[0],
            probe[1],
        ];
        let (key, lines) = (self.key, self.lines.len());
        self.context = ImageContext {
            region: probe,
            ..self.plan.image.clone()
        };
        self.slot = Some(0);
        self.sizing = true;
        self.tile_input(probe, border, false)?;
        for instance in tiled {
            self.add(instance, None, false)?;
        }
        self.sizing = false;
        self.plan.operations.truncate(first);
        self.lines.truncate(lines);
        (self.current, self.current_desc, self.key) = (source, source_desc, key);

        for tile in &tiling.tiles {
            (self.current, self.current_desc) = (source, source_desc);
            self.context = ImageContext {
                region: tile.source,
                ..self.plan.image.clone()
            };
            self.scaled = None;
            self.slot = Some(0);
            self.tile_input(tile.source, border, false)?;
            for instance in tiled {
                self.add(instance, None, false)?;
            }
            // The tile's part of the image, exactly, or its downscale would read the
            // wrong pixels: demosaic writes all of its input when the region is not
            // inside it.
            let [x, y, width, height] = tile.source;
            let made = self.current_desc;
            let origin = [full.sensor_origin[0] + x, full.sensor_origin[1] + y];
            if (made.width, made.height, made.sensor_origin, made.format)
                != (width, height, origin, Format::Rgba)
            {
                return Err(PlanError::TileRegion {
                    operation: self.plan.operations.last().map_or("", |op| op.id),
                    desc: Box::new(made),
                    region: tile.source,
                });
            }
            let [x, y, width, _] = tile.source;
            let pass = downscale_pass(image, tiling.output, [x, y, width], tiling.region)?;
            let [ox, oy, ow, oh] = tile.output;
            self.context.scale = scale;
            self.scaled = Some(tiling.output);
            self.push(
                (DOWNSCALE.name, 0),
                1,
                &DOWNSCALE,
                "viewport scale",
                Place::At([ox, oy]),
                viewport,
                vec![Pass {
                    size: Some([ow, oh]),
                    ..pass
                }],
                Vec::new(),
                false,
            )?;
        }
        if let Some([x, y, ..]) = tiling.region {
            self.scaled_origin = Some([x, y]);
        }
        self.slot = None;
        self.plan.tiled = Some(first..self.plan.operations.len());
        self.cache_current();
        self.context = ImageContext {
            scale,
            ..self.plan.image.clone()
        };
        self.plan.edit_cache = Some(self.current_desc);
        Ok(())
    }

    /// Copies the part of the whole input a tile of `region` needs, `border` more on
    /// every side, into a buffer of its own: aligned to the colour pattern, so a mosaic
    /// keeps its pattern's phase, and clipped to the input, so the tile meets the image's
    /// real edges where it reaches them. With `phases`, as a zoomed view's detail copies its
    /// region (decision 99), it holds as many photosites as the region needs at any phase of
    /// the pattern, a pattern less one more past the region than it needs where it starts
    /// on one, so its size, and its demosaic's buffers, depend on the region's size alone, not
    /// on where it falls against the pattern, but at the input's edges.
    fn tile_input(&mut self, region: [u32; 4], border: u32, phases: bool) -> Result<(), PlanError> {
        let input = self.current_desc;
        let channels = match input.format {
            Format::Mosaic => 1,
            Format::Rgba => 4,
            format @ Format::Mosaic16 => return Err(PlanError::TileInput(format)),
        };
        let camera = self.context.camera.as_ref();
        let period = match (input.format, camera.and_then(|c| c.cfa.as_ref())) {
            (Format::Mosaic, Some(cfa)) => [cfa.width.max(1), cfa.height.max(1)],
            _ => [1, 1],
        };
        // The region in the input's own coordinates: a mosaic's from the readout, an RGBA
        // image's from where it starts in its stage, which need not be the developed
        // image's corner after a geometry (decision 16).
        let declared = camera.map_or([0, 0], |c| [c.declared[0], c.declared[1]]);
        let limit = [input.width, input.height];
        let mut start = [0; 2];
        let mut size = [0; 2];
        for axis in 0..2 {
            let local = match input.format {
                Format::Rgba => region[axis].saturating_sub(input.origin[axis]),
                Format::Mosaic | Format::Mosaic16 => {
                    (declared[axis] + region[axis]).saturating_sub(input.sensor_origin[axis])
                }
            };
            start[axis] = local.saturating_sub(border) / period[axis] * period[axis];
            let needed = local + region[axis + 2] + border;
            let end = match phases {
                true => needed.max(start[axis] + region[axis + 2] + 2 * border + period[axis] - 1),
                false => needed,
            }
            .min(limit[axis]);
            size[axis] = end.saturating_sub(start[axis]);
        }
        let output = ImageDesc {
            width: size[0],
            height: size[1],
            sensor_origin: [
                input.sensor_origin[0] + start[0],
                input.sensor_origin[1] + start[1],
            ],
            // An RGBA input's part lies where it starts in its stage (decision 16).
            origin: match input.format {
                Format::Rgba => [input.origin[0] + start[0], input.origin[1] + start[1]],
                Format::Mosaic | Format::Mosaic16 => input.origin,
            },
            ..input
        };
        let mut params = Vec::with_capacity(16);
        for word in [input.width, start[0], start[1], channels] {
            params.extend_from_slice(&word.to_le_bytes());
        }
        // A copy pixel by pixel, which binds only the rows of the whole image it reads
        // when that is larger than the GPU binds at once (decision 14).
        let copy = Pass {
            strips: Some(Strips::PER_PIXEL),
            ..Pass::per_pixel(params, Vec::new())
        };
        self.push(
            (REGION.name, 0),
            1,
            &REGION,
            "the tile's input",
            Place::Sensor,
            output,
            vec![copy],
            Vec::new(),
            false,
        )
    }

    /// A detail's start (decision 99), once the image of its region at full resolution is
    /// there: its copy of demosaic's image, or from a mosaic demosaic's image of it; or
    /// below 1, demosaic's image itself. At 1 that image, below 1 its downscale, is a cache
    /// point, so a change after demosaic restarts there, and the edit cache starts after
    /// it, as the viewport's after its downscale. Nothing in any other plan, nor twice.
    fn detail_start(&mut self) -> Result<(), PlanError> {
        if !matches!(self.plan.pipe, Pipe::Detail { .. })
            || self.current_desc.format != Format::Rgba
            || self.plan.edit_cache.is_some()
        {
            return Ok(());
        }
        if let Some(start) = self.detail {
            self.detail_downscale(start)?;
        }
        self.cache_current();
        self.plan.edit_cache = Some(self.current_desc);
        Ok(())
    }

    /// A detail's start below 1 (decision 99): the viewport's box downscale of the current
    /// image, which holds the footprints of `start`'s region at full resolution, into that
    /// region alone, with the footprints of the whole stage at its scale, so its pixels are
    /// the fitted viewport's at that scale; every later operation then runs at that scale.
    /// From demosaic's whole image, upright, the image an operation that computes its
    /// whole-image results at full resolution binds, as in the untiled viewport.
    fn detail_downscale(&mut self, start: DetailStart) -> Result<(), PlanError> {
        let full = self.current_desc;
        let [x, y, width, height] = start.region;
        let input = [full.origin[0], full.origin[1], full.width];
        let pass = downscale_pass(self.stage, start.whole, input, Some(start.region))?;
        self.context.scale = start.scale;
        self.scaled = Some(start.whole);
        self.scaled_origin = Some([x, y]);
        self.downscaled = true;
        // From demosaic's whole image, upright, the image an operation that computes its
        // whole-image results at full resolution binds, as the untiled viewport's is
        // (decision 15): the detail then holds the same results at its scale.
        if self.offers_full_resolution && self.regions.is_none() && self.current == Buffer::Input {
            self.full_resolution = Some(FullImage {
                buffer: self.current,
                desc: full,
                key: self.key,
            });
        }
        let output = ImageDesc {
            width,
            height,
            origin: [x, y],
            ..full
        };
        self.push(
            (DOWNSCALE.name, 0),
            1,
            &DOWNSCALE,
            "detail scale",
            Place::At([x, y]),
            output,
            vec![pass],
            Vec::new(),
            false,
        )
    }

    /// Makes the current image, unless it is the pipe's input, a cache point.
    fn cache_current(&mut self) {
        if let Buffer::Work(index) = self.current {
            self.reserved[index] = true;
            self.plan.cached.push(self.plan.operations.len() - 1);
        }
    }
}

/// `DownscaleParams` in the kernel: the whole `source` down to the whole `output`, from
/// an input whose first pixel lies at (x, y) of the source and whose rows are this wide.
/// The kernel multiplies each output position by the source's size in 32 bits.
fn downscale_params(
    source: [u32; 2],
    output: [u32; 2],
    input: [u32; 3],
) -> Result<Vec<u8>, PlanError> {
    if (0..2).any(|axis| u64::from(source[axis]) * u64::from(output[axis]) >= 1 << 32) {
        return Err(PlanError::NotPorted(NotPorted {
            operation: DOWNSCALE.name,
            what: "a viewport this large of an image this large",
        }));
    }
    // A larger output would give some pixels an empty footprint.
    if (0..2).any(|axis| output[axis] == 0 || output[axis] > source[axis]) {
        return Err(PlanError::NotPorted(NotPorted {
            operation: DOWNSCALE.name,
            what: "a viewport larger than its image",
        }));
    }
    let [x, y, width] = input;
    Ok([source[0], source[1], output[0], output[1], x, y, width, 0]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect())
}

/// The downscale's pass from the whole `source` down to the whole `output`, from an input
/// whose first pixel lies at (x, y) of the source and whose rows are this wide
/// ([`downscale_params`]): `main` into the whole output, or `main_region` into a buffer
/// that holds `region` of it alone (decision 99), its uniforms at a binding of their own.
fn downscale_pass(
    source: [u32; 2],
    output: [u32; 2],
    input: [u32; 3],
    region: Option<[u32; 4]>,
) -> Result<Pass, PlanError> {
    let mut params = downscale_params(source, output, input)?;
    // Its rows from the header, so a live render may cut it into bands (decision 112).
    let Some([x, y, width, _]) = region else {
        return Ok(Pass {
            bands: true,
            ..Pass::per_pixel(params, Vec::new())
        });
    };
    params.extend([x, y, width, 0].iter().flat_map(|word| word.to_le_bytes()));
    Ok(Pass {
        entry_point: "main_region",
        bindings: vec![
            Binding::new(0, Resource::Input),
            Binding::new(1, Resource::Output),
            Binding::new(3, Resource::Uniforms),
        ],
        bands: true,
        ..Pass::per_pixel(params, Vec::new())
    })
}

/// How a pass of an operation that reads `input` and writes `output` dispatches under
/// `limits`: once over all of it, unless an image it binds is larger than the GPU binds at
/// once and it can run in row strips; then once per strip, binding the window of each image
/// the strip reads or writes (decision 14). A pass that would bind too much and cannot runs
/// whole, and the plan does not fit. A pass that binds only scratch and can run in strips
/// runs in bands of its rows wherever `output` is larger than the GPU binds, each as many
/// rows as a strip binding `output`'s rows has and binding no window, its scratch whole: so
/// a job's export, which plans strips of a step's size, cuts it into steps too.
fn dispatches(
    pass: &Pass,
    input: &ImageDesc,
    output: &ImageDesc,
    limits: &Limits,
) -> Vec<Dispatch> {
    let [_, height] = pass.size.unwrap_or([output.width, output.height]);
    let whole = vec![Dispatch {
        rows: [0, height],
        input: None,
        output: None,
    }];
    let binds = |resource| pass.bindings.iter().any(|b| b.resource == resource);
    let (reads, writes) = (binds(Resource::Input), binds(Resource::Output));
    // A pass of scratch alone is sized as if it wrote the output's rows.
    let covers_output = writes || !reads;
    let too_large = (reads && input.buffer_size() > limits.binding)
        || (covers_output && output.buffer_size() > limits.binding);
    let Some(strips) = pass.strips.filter(|_| too_large) else {
        return whole;
    };
    let Some(strip) = strip_height(&strips, input, output, reads, covers_output, limits) else {
        return whole;
    };
    let k = i64::from(strips.rows.max(1));
    let halo = i64::from(strips.halo);
    // The input's rows lie where the two images' places on the sensor put them.
    let shift = i64::from(output.sensor_origin[1]) - i64::from(input.sensor_origin[1]);
    let alignment = u64::from(limits.offset_alignment);
    (0..height)
        .step_by(strip as usize)
        .map(|first| {
            let end = (first + strip).min(height);
            let [a, b] = [i64::from(first) * k, i64::from(end) * k];
            Dispatch {
                rows: [first, end - first],
                input: reads
                    .then(|| window(input, [a - halo + shift, b + halo + shift], alignment)),
                output: writes.then(|| window(output, [a, b], alignment)),
            }
        })
        .collect()
}

/// The most rows of invocations a strip may have so that the windows it binds fit a
/// binding, a multiple of the pass's granularity; `None` if not even one granule fits.
fn strip_height(
    strips: &Strips,
    input: &ImageDesc,
    output: &ImageDesc,
    reads: bool,
    writes: bool,
    limits: &Limits,
) -> Option<u32> {
    let k = u64::from(strips.rows.max(1));
    let granularity = u64::from(strips.granularity.max(1));
    // A window starts up to an alignment early and ends up to a word late.
    let room = limits
        .binding
        .checked_sub(u64::from(limits.offset_alignment) + 4)?;
    let mut rows = u64::MAX;
    if reads {
        let input_rows = (room / row_bytes(input)).checked_sub(2 * u64::from(strips.halo))?;
        rows = rows.min(input_rows / k);
    }
    if writes {
        rows = rows.min(room / row_bytes(output) / k);
    }
    let rows = rows / granularity * granularity;
    (rows > 0).then(|| rows.min(u64::from(u32::MAX)) as u32)
}

/// Bytes in a row of the image, as its buffer packs it.
pub(super) fn row_bytes(image: &ImageDesc) -> u64 {
    let per_pixel = match image.format {
        Format::Mosaic16 => 2,
        Format::Mosaic => 4,
        Format::Rgba => 16,
    };
    u64::from(image.width.max(1)) * per_pixel
}

/// The window of the image's buffer holding its rows `rows`, clipped to the image and at
/// least one row: its start aligned down to `alignment`, its end up to a whole word, as
/// the 16-bit mosaic's rows may end inside one.
fn window(image: &ImageDesc, rows: [i64; 2], alignment: u64) -> Window {
    let height = i64::from(image.height.max(1));
    let first = rows[0].clamp(0, height - 1) as u64;
    let end = (rows[1].clamp(0, height) as u64).max(first + 1);
    let row = row_bytes(image);
    let offset = first * row / alignment * alignment;
    let end = (end * row).next_multiple_of(4).min(image.buffer_size());
    Window {
        offset,
        size: end - offset,
    }
}

/// An operation's key: the previous key, the operation's ID, version and instance number
/// (decision 140), and everything its output depends on that `prepare` decided. The first
/// instance's number is left out, so a plan of first instances keeps the keys it had
/// before instances.
fn key(
    previous: u64,
    (id, version, instance): (&str, u32, u32),
    scale: f32,
    origin: [u32; 2],
    output: &ImageDesc,
    passes: &[Pass],
) -> u64 {
    let mut hasher = DefaultHasher::new();
    (previous, id, version, scale.to_bits(), origin).hash(&mut hasher);
    if instance > 0 {
        instance.hash(&mut hasher);
    }
    hash_desc(output, &mut hasher);
    for pass in passes {
        (pass.entry_point, pass.size, &pass.params, &pass.tables).hash(&mut hasher);
    }
    hasher.finish()
}

/// An operation's name in the plan's lines: its ID, and its instance number past 0
/// (decision 140).
fn named(id: &str, instance: u32) -> String {
    match instance {
        0 => id.to_owned(),
        _ => format!("{id} instance {instance}"),
    }
}

/// Whose a readout is: its operation, by its manifest and kernel, and its instance's
/// number, and whether that instance is the operation planned it is counted after, whose
/// scratch buffers and whole-image result it may read, which one counted where its
/// operation does not run, after the operation planned next, never reads (decision 150).
pub(super) struct Of<'a> {
    pub(super) manifest: &'a Manifest,
    pub(super) kernel: &'static Kernel,
    pub(super) instance: u32,
    pub(super) own: bool,
}

/// A readout of `of`, counted after the operation `planned`, whose input has the key
/// `input`, planned in the fitted viewport (decision 19): one of its manifest's, its pass
/// binding what its operation's passes bind but their tables, its counts and, for a readout of places, its
/// places (decision 139), never the output or the full-resolution image, and its key, a
/// whole-image result's, which its places join as it is asked.
pub(super) fn planned_readout(
    input: u64,
    of: &Of,
    planned: &PlannedOperation,
    readout: ReadoutPass,
) -> Result<PlannedReadout, PlanError> {
    let manifest = of.manifest;
    let id = manifest.id;
    let Some(declared) = manifest.readout(readout.id) else {
        return Err(PlanError::Readout {
            operation: id,
            readout: readout.id,
        });
    };
    let pass = &readout.pass;
    for binding in &pass.bindings {
        let valid = match binding.resource {
            Resource::Scratch(index) => of.own && index < planned.scratch.len(),
            Resource::Input | Resource::Uniforms | Resource::Readout => true,
            // Its places, where it reads any (decision 139).
            Resource::ReadoutPlaces => declared.places > 0,
            // A readout's pass binds no table of its own.
            Resource::Table(_) | Resource::Output | Resource::FullResolution => false,
        };
        if !valid {
            return Err(PlanError::Binding {
                operation: id,
                resource: binding.resource,
            });
        }
    }
    let mut hasher = DefaultHasher::new();
    let whole = (planned.whole_image)
        .filter(|_| of.own)
        .map(|whole| whole.key);
    (
        input,
        id,
        manifest.version,
        planned.scale.to_bits(),
        planned.origin,
        whole,
    )
        .hash(&mut hasher);
    (readout.id, readout.words).hash(&mut hasher);
    hash_passes(std::slice::from_ref(pass), &mut hasher);
    Ok(PlannedReadout {
        id: readout.id,
        operation: id,
        instance: of.instance,
        kernel: of.kernel,
        pass: readout.pass,
        words: readout.words,
        places: declared.places,
        key: hasher.finish(),
    })
}

/// How many of `passes`, from the first, are the operation's whole-image passes (decision
/// 15): those up to and including its last [`PassKind::Reduction`], any between them
/// included; 0 without one.
pub(super) fn whole_image_passes(passes: &[Pass]) -> usize {
    (passes.iter())
        .rposition(|pass| pass.kind == PassKind::Reduction)
        .map_or(0, |last| last + 1)
}

/// The whole-image passes of an operation whose input has the key `input`, and their
/// result's key (decision 15): its passes up to its last whole-image one, those in
/// between included, since they feed it. `None` without one, or when one of them writes
/// the output, which a render skipping them would leave as an earlier operation wrote it.
fn whole_image(
    input: u64,
    id: &str,
    version: u32,
    scale: f32,
    output: &ImageDesc,
    passes: &[Pass],
    scratch: &[u64],
) -> Option<WholeImage> {
    let count = whole_image_passes(passes);
    if count == 0 {
        return None;
    }
    let passes = &passes[..count];
    let writes_output = passes
        .iter()
        .flat_map(|pass| &pass.bindings)
        .any(|binding| binding.resource == Resource::Output);
    if writes_output {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    (input, id, version, scale.to_bits(), count, scratch).hash(&mut hasher);
    hash_desc(output, &mut hasher);
    hash_passes(passes, &mut hasher);
    Some(WholeImage {
        passes: count,
        key: hasher.finish(),
        full_resolution: None,
    })
}

/// The full-resolution part of an operation's whole-image passes `passes` in the
/// viewport, and its key (decision 15): its passes up to the last that binds
/// [`Resource::FullResolution`], keyed on that image's key `image`, the operation's ID
/// and version, scale 1, those passes' bytes and the sizes of the scratch buffers they
/// bind, of the operation's `scratch`. `None`, the operation keeping one part, where
/// none binds that image, or where the part depends on the viewport's size: a pass of
/// it binds the input or the output, the viewport's images, or covers the output,
/// having no size of its own.
pub(super) fn full_resolution_part(
    image: u64,
    id: &str,
    version: u32,
    passes: &[Pass],
    scratch: &[u64],
) -> Option<FullResolutionPart> {
    let count = passes
        .iter()
        .rposition(|pass| binds(pass, Resource::FullResolution))?
        + 1;
    let passes = &passes[..count];
    let viewport = passes.iter().any(|pass| {
        pass.size.is_none() || binds(pass, Resource::Input) || binds(pass, Resource::Output)
    });
    if viewport {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    (image, id, version, 1.0f32.to_bits(), count).hash(&mut hasher);
    for index in bound_scratch(passes) {
        (index, scratch[index]).hash(&mut hasher);
    }
    hash_passes(passes, &mut hasher);
    Some(FullResolutionPart {
        passes: count,
        key: hasher.finish(),
    })
}

/// Whether `pass` binds `resource`.
fn binds(pass: &Pass, resource: Resource) -> bool {
    pass.bindings
        .iter()
        .any(|binding| binding.resource == resource)
}

/// The operation's scratch buffers that `passes` bind, as indices into its own, in
/// order.
pub(crate) fn bound_scratch(passes: &[Pass]) -> Vec<usize> {
    let mut bound: Vec<usize> = passes
        .iter()
        .flat_map(|pass| &pass.bindings)
        .filter_map(|binding| match binding.resource {
            Resource::Scratch(index) => Some(index),
            _ => None,
        })
        .collect();
    bound.sort_unstable();
    bound.dedup();
    bound
}

/// Hashes what whole-image passes compute: their entry points, kinds, uniforms, tables,
/// bindings and sizes, never their row strips or bands, which change only how they
/// dispatch (decisions 14 and 112), nor whether a drag may freeze them, which changes only
/// which render runs them (decision 176).
pub(super) fn hash_passes(passes: &[Pass], hasher: &mut DefaultHasher) {
    for pass in passes {
        let Pass {
            entry_point,
            kind,
            params,
            tables,
            bindings,
            size,
            strips: _,
            bands: _,
            frozen_in_drag: _,
        } = pass;
        (entry_point, kind, params, tables, bindings, size).hash(hasher);
    }
}

/// Hashes what an image is, but for its place in its stage, `extent`, `scaled_extent`
/// and `origin` (decisions 15 and 16), which keys hash where they vary: an operation's
/// key its origin, a geometry's its regions and extent, which every later key chains,
/// and a whole-image operation's the passes and scratch it prepares from its stage at the
/// pipe's scale. So a plan with no geometry and no resample keeps its keys.
fn hash_desc(desc: &ImageDesc, hasher: &mut DefaultHasher) {
    let format = format_code(desc.format);
    (desc.width, desc.height, format, desc.sensor_origin).hash(hasher);
    for value in desc.maximum.iter().chain(&desc.white_balance) {
        value.to_bits().hash(hasher);
    }
}

/// A number for each format, which keys hash.
pub(super) fn format_code(format: Format) -> u8 {
    match format {
        Format::Mosaic16 => 0,
        Format::Mosaic => 1,
        Format::Rgba => 2,
    }
}
