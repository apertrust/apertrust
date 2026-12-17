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

//! Where a plan's operations run on the image: the sizes and scales of a pipe, the region
//! of its stage each operation makes with geometry (decision 16; `docs/engine.md`,
//! Geometry), and the tiles a viewport, a detail or an export runs in when the whole
//! image does not fit (decisions 13 to 15).

use apertrust_plugin::{Extent, Format, ImageContext, ImageDesc, Pass, PassKind, Resource, Stage};

use super::*;

/// A detail below 1 from a mosaic whose plan `whole` does not bind, planned again with
/// its start in tiles, as the viewport's (decisions 14 and 99): each tile copies the
/// photosites under its footprints, grown by demosaic's reach, demosaics them and
/// downscales them into its part of the region, the largest tiles, halving from 8192
/// pixels of the image, whose plan binds and whose own buffers stay within the budget,
/// or the smallest tried otherwise. Where what does not bind lies outside the tiles, as
/// a whole-image operation's scratch at the detail's scale, no tile size helps it: the
/// largest tiles that bind themselves are taken, and the pipeline or the detail's
/// results refuse that binding.
/// `None` for any other plan, which `whole` is.
pub(super) fn detail_tiles(at: &Planning, whole: &Plan) -> Result<Option<Plan>, PlanError> {
    let (input, limits, regions) = (at.input, at.limits, at.regions);
    let Pipe::Detail { region, scale } = at.pipe else {
        return Ok(None);
    };
    if scale >= 1.0 || !input.format.is_mosaic() || whole.binds_within(limits) {
        return Ok(None);
    }
    // Demosaic's image of the footprints, and so the whole of it at full resolution.
    let Some(made) = (whole.operations.iter()).find(|op| op.output_desc.format == Format::Rgba)
    else {
        return Ok(None);
    };
    let made = made.output_desc;
    let full = ImageDesc {
        width: made.extent[0],
        height: made.extent[1],
        sensor_origin: [
            made.sensor_origin[0] - made.origin[0],
            made.sensor_origin[1] - made.origin[1],
        ],
        origin: [0, 0],
        ..made
    };
    // With geometry, the region its start writes, padded through a geometry drag.
    let (start, output) = match regions {
        Some(regions) => (regions.first, regions.start.scaled),
        None => {
            let fitted = detail_fitted(made.extent, scale, at.as_region);
            (region, at_scale(made.extent, fitted))
        }
    };
    let source = [full.width, full.height];
    let mut edge = 8192;
    loop {
        let tiling = Tiling {
            split: 0,
            full,
            output,
            tiles: region_tiles(source, output, start, edge),
            region: Some(start),
        };
        let (plan, lines) = build(at, Some(&tiling))?;
        if edge <= SMALLEST_TILE
            || (plan.oversized_outside_tiles(limits).is_some() && plan.tiles_bind(limits))
            || (plan.binds_within(limits) && plan.tile_bytes() <= limits.budget)
        {
            log(&plan, &lines);
            tracing::debug!(
                target: "pipe",
                "detail: demosaic in {} tiles, {edge} pixels a side at most",
                tiling.tiles.len()
            );
            return Ok(Some(plan));
        }
        edge /= 2;
    }
}

/// The smallest square tiles, in pixels of the image at full resolution, a viewport or
/// an export tries before it gives up.
pub(crate) const SMALLEST_TILE: u32 = 64;

/// Where the operations that need the whole image end: after the last one with a
/// whole-image pass that cannot take a first round of an export's tiles, every one in
/// the raw stage among them (highlight reconstruction's), and after the 16-bit mosaic,
/// which a tile cannot copy from (decisions 13 and 14). Whole-image passes after
/// demosaic that can take one, the tone equalizer's, do instead (decision 15; [`runs`]).
pub(crate) fn split(operations: &[PlannedOperation]) -> usize {
    let whole_image = operations
        .iter()
        .rposition(|op| {
            has_whole_image_passes(op)
                && (op.output_desc.format.is_mosaic() || !takes_a_first_round(op))
        })
        .map_or(0, |index| index + 1);
    let unpacked = operations
        .iter()
        .position(|op| op.output_desc.format != Format::Mosaic16)
        .map_or(operations.len(), |index| index + 1);
    whole_image.max(unpacked).min(operations.len())
}

fn has_whole_image_passes(op: &PlannedOperation) -> bool {
    op.passes
        .iter()
        .any(|pass| pass.kind == PassKind::Reduction)
}

/// Whether an operation's whole-image passes can take a first round of an export's
/// tiles (decision 15): it says its passes that read the input write only what each
/// tile owns ([`Operation::tiles_whole_image_passes`]), and they are one run, those
/// passes first, then those that read only scratch, then the rest, so every tile runs
/// the first, the last tile the second, and the last round the rest. Otherwise it runs
/// over the whole image, with every operation before it.
///
/// [`Operation::tiles_whole_image_passes`]: apertrust_plugin::Operation::tiles_whole_image_passes
pub(crate) fn takes_a_first_round(op: &PlannedOperation) -> bool {
    let order = |pass: &Pass| match pass.kind {
        PassKind::Reduction if reads_the_whole_image(pass) => 0,
        PassKind::Reduction => 1,
        _ => 2,
    };
    op.tiles_whole_image_passes
        && op.passes.first().is_some_and(reads_the_whole_image)
        && op
            .passes
            .windows(2)
            .all(|pair| order(&pair[0]) <= order(&pair[1]))
}

/// The operations from `split` on with whole-image passes, which an export's tiles meet
/// after demosaic: each takes a first round of tiles of its own before the last round
/// (decision 15). The export holds each one's scratch by its ID, so each must be the
/// only instance of its operation in the tiles.
pub(crate) fn runs(operations: &[PlannedOperation], split: usize) -> Vec<&'static str> {
    let tiles = &operations[split..];
    let runs: Vec<&'static str> = tiles
        .iter()
        .filter(|op| has_whole_image_passes(op))
        .map(|op| op.id)
        .collect();
    for id in &runs {
        let instances = tiles.iter().filter(|op| op.id == *id).count();
        assert_eq!(
            instances, 1,
            "{id}: {instances} instances in an export's tiles, but its first round holds \
             its scratch by operation ID; several instances would need it held \
             by instance"
        );
    }
    runs
}

/// Whether a pass is one of its operation's whole-image passes that read its input, the
/// part of a run each tile of a first round runs.
pub(crate) fn reads_the_whole_image(pass: &Pass) -> bool {
    pass.kind == PassKind::Reduction
        && pass
            .bindings
            .iter()
            .any(|binding| binding.resource == Resource::Input)
}

/// The memory a zoomed view's detail plan takes of its own (decision 99): its buffers but
/// its input, the fitted pipeline's image it reads in place, and its pair of display
/// buffers.
pub(crate) fn detail_bytes(detail: &Plan) -> u64 {
    let (_, output) = detail.output();
    detail.bytes() - detail.input.buffer_size() + 2 * output.buffer_size()
}

/// The limits a zoomed view's detail, planned as `detail`, is held within beside the
/// fitted plan `fitted` through a geometry drag (decision 16): what the budget leaves it
/// beside `fitted`, so both holds' headroom counts in decision 99's one budget, counted as
/// [`Plan::bytes`] counts a plan: its input, the fitted pipeline's image it reads in place,
/// added back, and its pair of display buffers, of `detail`'s output, which a held one
/// shares, taken off.
pub(crate) fn detail_within(fitted: &Plan, detail: &Plan, limits: &Limits) -> Limits {
    let (_, output) = detail.output();
    let budget = (limits.budget + detail.input.buffer_size())
        .saturating_sub(fitted.bytes() + 2 * output.buffer_size());
    Limits { budget, ..*limits }
}

/// The limits an untiled fitted viewport's plan, `fitted`, is planned again within beside
/// a detail taking `detail` bytes of its own (decision 99): where the detail is what takes
/// them past the budget, the budget less the detail and every buffer of `fitted` but
/// demosaic's full-resolution image, so that image gives way first and the viewport tiles,
/// its tiles within what is left (decision 12), never less than [`tiles_floor`] gives. `None` where both fit; where `fitted` alone
/// passes the budget, as it then does at Fit, its tiling decided by demosaic's image
/// alone (decision 14), and keeps its plan; where it tiles already; and where an
/// operation keeps a whole-image result at full resolution, which a tiled viewport
/// estimates at its own scale (decision 15), so that the fitted frame, and
/// the scopes and pickers reading it, would change with the zoom.
pub(crate) fn fitted_beside(fitted: &Plan, detail: u64, limits: &Limits) -> Option<Limits> {
    let over = fitted.bytes() <= limits.budget && fitted.bytes() + detail > limits.budget;
    let full_resolution = fitted
        .operations
        .iter()
        .any(|op| op.full_resolution.is_some());
    if !over || fitted.tiled.is_some() || full_resolution {
        return None;
    }
    let &first = fitted.cached.first()?;
    let full = fitted.operations[first].output_desc;
    if full.format != Format::Rgba {
        return None;
    }
    let others = fitted.bytes() - full.buffer_size();
    let budget = limits.budget.saturating_sub(detail + others);
    Some(Limits {
        budget: tiles_floor(budget, full.buffer_size()),
        ..*limits
    })
}

/// The share of demosaic's full-resolution image a fitted viewport's tiles beside a
/// detail always get, a sixteenth: 70 tiles of about 950 pixels on a 61 MP photo, where
/// nothing left made 14,751 of 66 pixels, 191,821 passes a frame (#839). It adds at most
/// that to what the detail takes past the budget, which is logged.
const TILES_FLOOR_SHARE: u64 = 16;

/// `budget` for a fitted viewport's tiles beside a detail, of an image of `full` bytes:
/// at least [`TILES_FLOOR_SHARE`] of it, and under it, so that the viewport still tiles.
fn tiles_floor(budget: u64, full: u64) -> u64 {
    budget
        .max(full / TILES_FLOOR_SHARE)
        .min(full.saturating_sub(1))
}

/// Whether a viewport needs tiles (decision 14): when its full-resolution part needs a
/// binding or a buffer the GPU lacks, or demosaic's full-resolution image, its first
/// cache point, would take more than the budget, decision 12's. Then where the tiles
/// begin, and the full-resolution image they make between them.
pub(super) fn viewport_split(whole: &Plan, limits: &Limits) -> Option<(usize, ImageDesc)> {
    let &last = whole.cached.first()?;
    let full = whole.operations[last].output_desc;
    if full.format != Format::Rgba
        || (whole.binds_within(limits) && full.buffer_size() <= limits.budget)
    {
        return None;
    }
    // Only the raw stage's reductions matter: one after demosaic, at the viewport's
    // size, runs after the tiles.
    let split = split(&whole.operations[..=last]);
    (split <= last).then_some((split, full))
}

/// A viewport's tiles (decision 14): the raw-stage instances from `split` on run once per
/// tile, each tile then downscaled into the viewport image.
#[derive(Debug, Clone)]
pub(super) struct Tiling {
    /// The first instance, in pipeline order, the tiles run.
    pub(super) split: usize,
    /// The image the raw stage ends with at full resolution, as the untiled viewport's
    /// demosaic makes it.
    pub(super) full: ImageDesc,
    /// The viewport image's width and height: the whole output's, whose footprints the
    /// downscale takes.
    pub(super) output: [u32; 2],
    pub(super) tiles: Vec<ViewportTile>,
    /// The region of that output its image holds alone: a detail's below 1 (decision
    /// 99), or with geometry the viewport's first region (decision 16); `None` for a
    /// viewport without geometry, whose image is the whole output.
    pub(super) region: Option<[u32; 4]>,
}

/// One tile of the viewport: its part of the developed image at full resolution, and of
/// the viewport image, each x, y, width and height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ViewportTile {
    pub(super) source: [u32; 4],
    pub(super) output: [u32; 4],
}

/// The viewport image cut into tiles, rows by columns, each about `edge` pixels of the
/// image across and down, split evenly in the viewport. Output pixel `o` of `output`
/// pixels covers source pixels from `o × source / output` to `(o + 1) × source / output`,
/// as the downscale computes them, so the tile of output pixels from `a` to `b` covers
/// exactly the source pixels from `a × source / output` to `b × source / output`, and
/// the tiles' parts of the source cut it without overlapping.
pub(super) fn viewport_tiles(source: [u32; 2], output: [u32; 2], edge: u32) -> Vec<ViewportTile> {
    region_tiles(source, output, [0, 0, output[0], output[1]], edge)
}

/// [`viewport_tiles`] of `region` of the output alone, a detail's below 1 (decision 99)
/// or the viewport's first region with geometry (decision 16):
/// its output pixels cut into tiles of about `edge` pixels of the source the region's
/// footprints cover, each covering exactly its own footprints.
pub(super) fn region_tiles(
    source: [u32; 2],
    output: [u32; 2],
    region: [u32; 4],
    edge: u32,
) -> Vec<ViewportTile> {
    let bounds = |axis: usize| -> Vec<[u32; 2]> {
        let (whole, out) = (u64::from(source[axis]), u64::from(output[axis]));
        let (start, length) = (u64::from(region[axis]), u64::from(region[axis + 2]));
        let covered = (start + length) * whole / out.max(1) - start * whole / out.max(1);
        let tiles = covered
            .div_ceil(u64::from(edge.max(1)))
            .clamp(1, length.max(1));
        (0..=tiles)
            .map(|k| {
                let o = start + k * length / tiles;
                [o as u32, (o * whole / out.max(1)) as u32]
            })
            .collect()
    };
    let (columns, rows) = (bounds(0), bounds(1));
    let span = |a: [u32; 2], b: [u32; 2], i: usize| [a[i], b[i] - a[i]];
    rows.windows(2)
        .flat_map(|y| {
            columns.windows(2).map(move |x| {
                let ([sx, sw], [sy, sh]) = (span(x[0], x[1], 1), span(y[0], y[1], 1));
                let ([ox, ow], [oy, oh]) = (span(x[0], x[1], 0), span(y[0], y[1], 0));
                ViewportTile {
                    source: [sx, sy, sw, sh],
                    output: [ox, oy, ow, oh],
                }
            })
        })
        .collect()
}

/// Where an edit with geometry takes the image (decision 16): which part of its stage
/// each operation after the raw stage makes, at the pipe's scale.
#[derive(Debug, Clone)]
pub(super) struct Regions {
    /// The stage the operations after the raw stage start from: the developed image, or
    /// for an RGBA input, a tile's after a split, the input's stage.
    pub(super) start: Extent,
    /// The scale its stages are sized at, before an export's resample: the fitted
    /// viewport's or the detail's, or through a geometry drag the scale held (decision 16).
    pub(super) fitted: f64,
    /// The region of it the first of them reads: what demosaic makes, a tile copies, or
    /// the viewport's downscale is cut to.
    pub(super) region: [u32; 4],
    /// The region of it the viewport's downscale, or the detail's copy or downscale,
    /// writes: `region`, or through a geometry drag's hold that region padded
    /// ([`padded`]), from which the engine's `region` copy cuts `region` (decision 16).
    pub(super) first: [u32; 4],
    /// The pipe's output region at its scale: the whole output, a tile, or the
    /// viewport's frame.
    pub(super) output: [u32; 4],
    /// Per instance in pipeline order, its place; `None` in the raw stage.
    pub(super) staged: Vec<Option<Staged>>,
    /// In an export at a size, its resample in the stage its place gives, walked back
    /// through the geometries after it (decision 56).
    pub(super) at_size: Option<AtSize>,
}

impl Regions {
    /// In the viewport, the region of the developed image at its scale that its downscale
    /// writes alone, where that is less than all of it: where the first operation after
    /// the raw stage reads less, as before crop's window, or through a geometry drag the
    /// region it reads padded (decision 16); `None` where it is all of it, as after a
    /// quarter turn alone, whose downscale makes the whole image as without geometry.
    pub(super) fn first_region(&self) -> Option<[u32; 4]> {
        let [width, height] = self.start.scaled;
        (self.first != [0, 0, width, height]).then_some(self.first)
    }
}

/// An operation's place after the raw stage, with geometry (decision 16).
#[derive(Debug, Clone, Copy)]
pub(super) struct Staged {
    /// The stage it writes, at full resolution.
    pub(super) extent: [u32; 2],
    /// The stage it writes, at the pipe's scale (decision 15).
    pub(super) scaled: [u32; 2],
    /// Its output region at the pipe's scale.
    pub(super) region: [u32; 4],
    /// The region of its input stage it reads: `region`, but for a geometry's.
    pub(super) input: [u32; 4],
    pub(super) geometry: bool,
    /// For a geometry, the bounds its kernel clamps and mirrors at (decision 25):
    /// `input_region` of what the untiled plan of the same pipe and scale asks of its
    /// output, which untiled is `input`. `None` for every other operation.
    pub(super) bounds: Option<[u32; 4]>,
    /// The region of its input stage at the pipe's scale the pipe's whole output,
    /// untiled, needs, where that is less than the stage: before a geometry that keeps
    /// part of it, as crop's window, which its whole-image passes then cover (decision
    /// 16). `None` where the output needs all of it.
    pub(super) window: Option<[u32; 4]>,
}

/// Works out [`Regions`] for the ordered instances (decision 16), as darktable's pixel
/// pipe does: each stage's extent forward from the developed image at full resolution
/// through each geometry's `extent` (`dt_dev_pixelpipe_get_dimensions`), the pipe's
/// scale from the output's, the viewport's fitted to it, and each operation's output
/// region backward from the pipe's output region through each geometry's
/// `input_region` (`modify_roi_in`); every other operation reads the region it makes,
/// since none after the raw stage reaches past it yet. The whole output, untiled, is
/// worked back the same way, so each operation knows whether it needs all of its stage,
/// which whole-image passes cover, and each geometry its bounds, the input region of
/// that untiled requirement, from which it reads a tile's region by `tile_region`
/// (decision 25), refused where that leaves them; before an export's resample, a warp's
/// bounds are those of what the untiled resample reads, and the stages before it are
/// whole only where the resample makes its whole stage. Every stage's size at
/// the scale is its extent times the fitted scale, rounded as `fit` rounds the output, so
/// a quarter turn swaps the sides exactly; after an export's resample, the output's size,
/// `apertrust_export::size`'s, taken back through each geometry of whole pixels, and the
/// stage a geometry that interpolates or crops reads its extent at the export's scale,
/// rounded the same way (decision 16). `None` when no instance moves pixels: such a plan
/// is planned as before geometry, its every operation making the whole image or the
/// pipe's region.
#[expect(
    clippy::too_many_lines,
    reason = "darktable's regions, forward through each geometry then back, as its pixel pipe works them out"
)]
pub(super) fn regions(
    ordered: &[&Instance],
    image: &ImageContext,
    input: &ImageDesc,
    pipe: Pipe,
    as_region: Option<AsRegion>,
    hold: Option<Hold>,
) -> Result<Option<Regions>, PlanError> {
    let mut geometries = Vec::with_capacity(ordered.len());
    for instance in ordered {
        let operation = instance.operation;
        let manifest = operation.manifest();
        let params = operation
            .schema()
            .resolve_over(&operation.defaults(image), &instance.params)
            .map_err(|source| PlanError::Param {
                operation: manifest.id,
                source,
            })?;
        let geometry = operation.geometry(&params, image);
        if geometry.is_some() && manifest.slot.stage == Stage::Raw {
            return Err(PlanError::Geometry {
                operation: manifest.id,
                what: "it moves pixels in the raw stage",
            });
        }
        geometries.push(geometry);
    }
    if geometries.iter().all(Option::is_none) {
        return Ok(None);
    }
    // An export at a size: its resample and the pipe's output region at the export's
    // scale, in the output image (decision 56). It resamples in the stage its place gives,
    // as darktable's does, every geometry after it at the export's scale.
    let at_size = match pipe {
        Pipe::Resampled(resample) => {
            Some((resample, [0, 0, resample.output[0], resample.output[1]]))
        }
        Pipe::Tile {
            region,
            resample: Some(resample),
        } => Some((resample, region)),
        _ => None,
    };
    let start = match input.format {
        // An RGBA image made outside a plan from another's description, a mosaic's.
        Format::Rgba if input.extent.contains(&0) => {
            return Err(PlanError::Geometry {
                operation: "the input",
                what: "an RGBA image whose extent is not set",
            });
        }
        Format::Rgba => input.extent,
        Format::Mosaic | Format::Mosaic16 => [image.width, image.height],
    };
    let mut extent = start;
    // Each instance's input and output stage, at full resolution.
    let mut extents = Vec::with_capacity(ordered.len());
    for (instance, geometry) in ordered.iter().zip(&geometries) {
        if instance.operation.manifest().slot.stage == Stage::Raw {
            extents.push(None);
            continue;
        }
        let input = extent;
        if let Some(geometry) = geometry {
            extent = geometry.extent(input);
            if extent.contains(&0) {
                return Err(PlanError::Geometry {
                    operation: instance.operation.manifest().id,
                    what: "it leaves an empty image",
                });
            }
        }
        extents.push(Some((input, extent)));
    }
    let (fitted, scale, output) = match pipe {
        Pipe::Export => (1.0, 1.0, [0, 0, extent[0], extent[1]]),
        Pipe::Resampled(resample) => (
            1.0,
            resample.scale,
            [0, 0, resample.output[0], resample.output[1]],
        ),
        Pipe::Tile { region, resample } => (1.0, resample.map_or(1.0, |r| r.scale), region),
        // Every stage at the scale the fitted viewport of the detail's size has them,
        // where one has it (`detail_fitted`; decision 99); through a geometry drag, the
        // hold's, which the session gives as the zoom's own, so its start's key stays
        // (decision 16).
        Pipe::Detail { region, scale } => match hold {
            Some(hold) => (hold.scale, hold.scale as f32, region),
            None => {
                let operations = detail_scale(extent, scale, as_region);
                (detail_fitted(extent, scale, as_region), operations, region)
            }
        },
        // Through a geometry drag, the scale held, which its operations see as it is, so
        // the keys before the first geometry stay as the output's extent moves (decision
        // 16); otherwise the fitted scale, which they see as the output's width rounded.
        Pipe::Viewport { width, height } => {
            let fitted = (hold.map(|hold| hold.scale))
                .unwrap_or_else(|| fit_scale((extent[0], extent[1]), (width, height)));
            let [width, height] = at_scale(extent, fitted);
            let scale = match hold {
                Some(hold) => hold.scale as f32,
                None => width as f32 / extent[0] as f32,
            };
            (fitted, scale, [0, 0, width, height])
        }
    };
    // Before an export's resample, or with none, a stage at the pipe's scale. After it, at
    // the export's scale (decision 16): the output's size taken back through each
    // geometry of whole pixels, its extent its own inverse, and a geometry that
    // interpolates or crops reads a stage whose size is its `Extent::scaled`, the
    // planner's rounding, as the viewport's after its downscale.
    let at = |full: [u32; 2]| Extent {
        full,
        scaled: at_scale(full, fitted),
        scale: if at_size.is_some() { 1.0 } else { scale },
    };
    let place = match at_size {
        Some((resample, _)) => resample_place(ordered, image, resample.finalscale)?,
        None => 0,
    };
    // A tile whose RGBA input is past its export's resample: all its operations after it.
    let past = at_size.is_some()
        && matches!(pipe, Pipe::Tile { .. })
        && input.format == Format::Rgba
        && place == 0;
    let mut stage_scaled = at_size.map_or(at(extent).scaled, |(resample, _)| resample.output);
    let mut stage_full = extent;
    if !within(output, stage_scaled) {
        return Err(PlanError::Geometry {
            operation: "a tile",
            what: "its region lies outside the output image",
        });
    }
    let mut wanted = output;
    // What the whole output, untiled, needs of each stage: `wanted`, but in a tile. A
    // first round's plans, which leave out the geometries after their operation, start
    // from the window the whole plan needs of their last stage, which their caller gives
    // them (decision 16), so every operation in them, before a geometry they hold too,
    // covers its own part of it.
    let mut needed = (image.window).unwrap_or([0, 0, stage_scaled[0], stage_scaled[1]]);
    // Before the resample, up to the first geometry the walk meets there that is not of
    // whole pixels, what the untiled resample reads, taken back through any turn, which
    // is that geometry's bounds (decision 25). Where the resample makes its whole stage,
    // `needed` holds the whole stage at full resolution instead, which whole-image passes
    // cover though the resample's last row or column may go unread, and which the untiled
    // plan makes where every geometry before the resample can (decision 153).
    let mut asked = None;
    let mut staged = vec![None; ordered.len()];
    // The resample once the walk has crossed its place: the region it makes at the
    // export's scale in its own stage, and its plans from that stage at full resolution.
    let mut resampled: Option<AtSize> = None;
    // Whether every geometry before the resample can make its part of the whole stage: a
    // turn or a mirror, handed the whole stage after it, or a warp, which makes any
    // region of its output from its bounds (decision 153).
    let makes_whole = (geometries[..place].iter().zip(&extents)).all(|pair| match pair {
        (Some(geometry), Some((input, _))) => {
            geometry.whole_pixels() || geometry.makes_any_region(*input)
        }
        _ => true,
    });
    let cross = |wanted: &mut [u32; 4],
                 needed: &mut [u32; 4],
                 asked: &mut Option<[u32; 4]>,
                 stage_scaled: [u32; 2],
                 stage_full: [u32; 2]|
     -> Option<AtSize> {
        let (resample, _) = at_size?;
        let resample = Resample {
            output: stage_scaled,
            ..resample
        };
        // darktable resamples the region of interest it is asked for, the untiled
        // plan's, from its own corner (`dt_interpolation_resample_roi`): the whole stage
        // but before a geometry that reads part of it.
        let plans = (!past && resample.scale != 1.0).then(|| {
            [0, 1].map(|axis| {
                let [start, length] = [needed[axis], needed[axis + 2]];
                AxisAt::new(start, length, &resample, stage_full[axis])
            })
        });
        let mut at_size = AtSize {
            resample,
            region: *needed,
            pending: !past,
            place,
            plans,
        };
        if !past {
            let whole = *needed == [0, 0, stage_scaled[0], stage_scaled[1]];
            let whole_plan = *wanted == *needed;
            *asked = Some(at_size.input_region());
            *needed = match whole {
                true => [0, 0, stage_full[0], stage_full[1]],
                false => at_size.input_region(),
            };
            at_size.region = *wanted;
            // Where every geometry before it can, the untiled plan makes the whole stage
            // there, as without geometry, so the whole-image passes before the resample
            // cover what they are laid out as, and the resample reads its region of it. A
            // tile makes what its resample reads, and so does the untiled plan where crop,
            // whose output is only its input region moved, comes before the resample.
            *wanted = match whole && whole_plan && makes_whole {
                true => *needed,
                false => at_size.input_region(),
            };
        } else {
            at_size.region = *wanted;
        }
        Some(at_size)
    };
    for (index, geometry) in geometries.iter().enumerate().rev() {
        if resampled.is_none() && !past && index < place {
            resampled = cross(
                &mut wanted,
                &mut needed,
                &mut asked,
                stage_scaled,
                stage_full,
            );
        }
        let Some((input, extent)) = extents[index] else {
            continue;
        };
        let after = at_size.is_some() && resampled.is_none();
        let input = if after {
            Extent {
                full: input,
                scaled: match geometry {
                    Some(g) if g.whole_pixels() => g.extent(stage_scaled),
                    Some(_) => at_scale(input, f64::from(scale)),
                    None => stage_scaled,
                },
                scale,
            }
        } else {
            at(input)
        };
        let scaled = if after {
            stage_scaled
        } else {
            at(extent).scaled
        };
        let (read, need) = match geometry {
            Some(geometry) => {
                let operation = ordered[index].operation.manifest().id;
                // The bounds: what the untiled plan reads, the same in every tile. A turn
                // or a mirror hands what the resample reads on to the geometry before it.
                let untiled = if geometry.whole_pixels() {
                    asked = asked.map(|asked| geometry.input_region(&input, asked));
                    needed
                } else {
                    asked.take().unwrap_or(needed)
                };
                let bounds = geometry.input_region(&input, untiled);
                // The untiled plan reads the bounds, also where it makes the whole stage
                // before the resample, more than the resample asks for, so the stages
                // before it are all the passes there are laid out as (decision 153).
                let read = if wanted == untiled || wanted == needed {
                    bounds
                } else {
                    geometry.tile_region(&input, wanted, bounds)
                };
                if !within(read, input.scaled) || read[2] == 0 || read[3] == 0 {
                    return Err(PlanError::Geometry {
                        operation,
                        what: "it reads a region outside its input",
                    });
                }
                if !inside(read, bounds) {
                    return Err(PlanError::Geometry {
                        operation,
                        what: "its tile's region leaves its bounds",
                    });
                }
                (read, bounds)
            }
            None => (wanted, needed),
        };
        staged[index] = Some(Staged {
            extent,
            scaled,
            region: wanted,
            input: read,
            geometry: geometry.is_some(),
            bounds: geometry.is_some().then_some(need),
            window: (need != [0, 0, input.scaled[0], input.scaled[1]]).then_some(need),
        });
        (wanted, needed) = (read, need);
        (stage_scaled, stage_full) = (input.scaled, input.full);
    }
    if resampled.is_none() {
        resampled = cross(
            &mut wanted,
            &mut needed,
            &mut asked,
            stage_scaled,
            stage_full,
        );
    }
    // Through a geometry drag, the viewport's downscale, or the detail's copy or
    // downscale, writes the first region padded.
    let first = match (pipe, hold) {
        (Pipe::Viewport { .. } | Pipe::Detail { .. }, Some(hold)) => {
            padded(wanted, at(start).scaled, hold.region)
        }
        _ => wanted,
    };
    Ok(Some(Regions {
        start: at(start),
        fitted,
        region: wanted,
        first,
        output,
        staged,
        at_size: resampled,
    }))
}

/// Whether `region` lies inside an image of `size`.
pub(super) fn within(region: [u32; 4], size: [u32; 2]) -> bool {
    let [x, y, width, height] = region.map(u64::from);
    x + width <= u64::from(size[0]) && y + height <= u64::from(size[1])
}

/// Whether `region` lies inside `bounds`, both x, y, width and height.
pub(super) fn inside(region: [u32; 4], bounds: [u32; 4]) -> bool {
    let [x, y, width, height] = region.map(u64::from);
    let [left, top, right, bottom] = [
        bounds[0],
        bounds[1],
        bounds[0] + bounds[2],
        bounds[1] + bounds[3],
    ]
    .map(u64::from);
    x >= left && y >= top && x + width <= right && y + height <= bottom
}

/// The region of `source` pixels at full resolution the footprints of `region` cover, in
/// an output of `output` pixels: output pixel o covers source pixels from
/// `o × source / output` up to `(o + 1) × source / output`, as the downscale computes them
/// ([`viewport_tiles`]). `region` lies inside `output`.
pub(super) fn footprints(region: [u32; 4], source: [u32; 2], output: [u32; 2]) -> [u32; 4] {
    let at = |o: u32, axis: usize| {
        let (source, output) = (u64::from(source[axis]), u64::from(output[axis].max(1)));
        (u64::from(o) * source / output) as u32
    };
    let [x, y, width, height] = region;
    let [left, top] = [at(x, 0), at(y, 1)];
    [left, top, at(x + width, 0) - left, at(y + height, 1) - top]
}

/// The largest size with `image`'s aspect that fits in `bounds`, never larger than the
/// image itself.
pub(crate) fn fit(image: (u32, u32), bounds: (u32, u32)) -> (u32, u32) {
    let [width, height] = at_scale([image.0, image.1], fit_scale(image, bounds));
    (width, height)
}

/// The scale at which `image` fits in `bounds`, at most 1.
pub(crate) fn fit_scale(image: (u32, u32), bounds: (u32, u32)) -> f64 {
    (bounds.0 as f64 / image.0 as f64)
        .min(bounds.1 as f64 / image.1 as f64)
        .min(1.0)
}

/// An image of `extent` at `scale`, each side rounded and at least a pixel: the viewport
/// [`fit`] makes, and with geometry every stage at the viewport's scale (decision 16).
pub(crate) fn at_scale(extent: [u32; 2], scale: f64) -> [u32; 2] {
    extent.map(|side| ((side as f64 * scale).round() as u32).max(1))
}

/// The scale a detail at `scale` of an output image `extent` at full resolution sizes its
/// stages at (decision 99), worked out from its output's size, `at_scale(extent, scale)`,
/// where the view places the detail's region, so every scale of one size sizes them
/// alike and keeps their keys:
///
/// - **a fitted viewport's of that size where one has it,** as [`Pipe::Viewport`] fits
///   it: a viewport fits the output by the ratio of one of its sides after rounding, so
///   the smaller ratio, a viewport's within bounds of that size, then the larger, one's
///   within bounds limiting only that side (6048 × 4024 at 0.5234 is 3166 × 2106, whose
///   height ratio gives a pixel less across); at 50% of an odd side neither is quite
///   `scale`, so a geometry reads a stage of the viewport's size;
/// - **otherwise the middle of the scales that give that size,** where neither ratio
///   does (0.94 of 6048 × 4024 is 5685 × 3783, and each ratio puts the other side a pixel
///   off): no viewport's stages to match there, and the middle is the one scale the size
///   alone gives that stays clear of either side's rounding edge.
///
/// A detail's whole-image plan and its rounds, planned without the geometries after the
/// operation whose results they are, take their region's (`as_region`).
pub(super) fn detail_fitted(extent: [u32; 2], scale: f64, as_region: Option<AsRegion>) -> f64 {
    if let Some(region) = as_region {
        return region.fitted;
    }
    let size = at_scale(extent, scale);
    let image = (extent[0], extent[1]);
    let by_width = fit_scale(image, (size[0], extent[1]));
    let by_height = fit_scale(image, (extent[0], size[1]));
    let ratios = [by_width.min(by_height), by_width.max(by_height)];
    match ratios
        .into_iter()
        .find(|&ratio| at_scale(extent, ratio) == size)
    {
        Some(fitted) => fitted,
        None => {
            // Each side rounds to its size from half a pixel below it up to half a
            // pixel above it.
            let edge = |half: f64| {
                [0, 1].map(|axis| (f64::from(size[axis]) + half) / f64::from(extent[axis]))
            };
            let ([low_x, low_y], [high_x, high_y]) = (edge(-0.5), edge(0.5));
            (low_x.max(low_y) + high_x.min(high_y)) / 2.0
        }
    }
}

/// The scale a detail at `scale` of an output image `extent` at full resolution runs its
/// operations at, [`ImageContext::scale`]: the output's width at `scale` over its width
/// at full resolution, as the fitted viewport of that width takes its own, so the two
/// scale their lengths alike (decisions 15 and 99). The one place it is worked out: a
/// detail's whole-image plan and its rounds, planned without the geometries after the
/// operation whose results they are, take their region's (`as_region`), whose output
/// is after them all; `regions` gives it every stage, a detail's start and its tiles
/// take it from there ([`DetailStart::scale`]).
///
/// [`DetailStart::scale`]: super::builder::DetailStart::scale
pub(super) fn detail_scale(extent: [u32; 2], scale: f64, as_region: Option<AsRegion>) -> f32 {
    match as_region {
        Some(region) => region.scale,
        None => at_scale(extent, scale)[0] as f32 / extent[0] as f32,
    }
}

#[cfg(test)]
mod tests;
