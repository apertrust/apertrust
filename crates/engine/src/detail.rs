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

//! The zoomed view's whole-image results (decision 99; `docs/engine.md`, The zoomed view):
//! a detail renders a region, but an operation's whole-image passes cover the whole image
//! at the detail's scale, never the region (decision 15). Its plan leaves them out and
//! binds their result, which [`Results`] holds across the detail's renders under the key
//! the untiled plan at that scale gives it, with no region in it, so a pan, an edit after
//! the operation or a change of only its later passes runs nothing of them.
//!
//! Where the key changed, a first round over the whole image computes the result, as an
//! export's (`docs/engine.md`, Tiling): an operation that opts in
//! (`Operation::tiles_whole_image_passes`) in tiles from the detail's source, demosaic's
//! image, or in a tiled viewport the raw stage's output, each tile then demosaicing its
//! part as an export's first round does, the others (local contrast, filmic rgb's
//! reconstruction) whole with every operation before them. Haze removal's estimate, computed at full resolution by the
//! fitted pipeline, is borrowed from it by its key and read in place, never estimated
//! twice; where that pipeline holds none, with geometry after it, the detail estimates in
//! a round of its own. Every result of a fitted pipeline at scale 1, a photo no larger
//! than the bounds, is borrowed the same way. Between Fit and 100% the estimate is
//! borrowed alone, and the detail's round runs only the passes after it, haze removal's
//! `plane_downscale`, to the whole image at its scale.
//!
//! At 1, the 100% view, each round's tiles are an export's; between Fit and 100% they are
//! details at the scale, each downscaling its footprints from the source as the fitted
//! viewport at that scale does, so the result is that viewport's, and a change of scale
//! takes a round of its own.
//!
//! An operation that declares a whole-image reach (`Operation::whole_image_reach`) runs
//! its round area by area (`detail::areas`): the areas the region reads in the frame, the rest
//! at the engine thread's idle turns, nearest the view first ([`Results::background`]),
//! each area's values the whole stage's bit for bit.

pub(crate) mod areas;
#[cfg(any(test, feature = "testing"))]
pub mod box_sum;
pub(crate) mod interim;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

use apertrust_plugin::{ImageContext, ImageDesc, PassKind};

use self::areas::{Areas, Coverage};
use crate::compute::{ComputeError, GpuImage, Timings};
use crate::export::{self, ExportError, Round};
use crate::gpu::GpuContext;
use crate::pipeline::{
    self, AsRegion, Chunking, Deferred, Instance, Kernels, Limits, Pipe, Pipeline, Plan, PlanError,
    PlannedOperation, Reuse, SMALLEST_TILE, Spare, bound_scratch, scratch_buffer, scratch_size,
    takes_a_first_round,
};

/// The whole-image results of a detail's operations, held across its renders (decision
/// 99), and the kernels its pipelines compiled: built empty, filled by [`Self::plan`],
/// bound by [`Self::pipeline`] and computed by [`Self::run`].
#[derive(Default)]
pub struct Results {
    /// Per operation with whole-image passes, in the plan's order.
    held: Vec<Held>,
    /// The results of operations the plan no longer runs, as a tool turned off leaves its
    /// own, with their buffers and keys, made at the scale `parked_at`: taken back where
    /// the operation runs again at that scale, so a tool turned on again with the same
    /// values runs no round. Let go where the scale changes, where they would take the
    /// detail past what the fitted pipeline leaves, as a round runs, whose tiles need the
    /// room more, and at Fit before the detail itself.
    parked: Vec<Held>,
    parked_at: f64,
    /// What the fitted pipeline last counted the detail at with nothing parked, every tool
    /// on, and its scale (`Self::count_beside`): at least which it counts the detail while
    /// results are parked at that scale (`Self::counted_beside`).
    beside: Option<(f64, u64)>,
    /// The last round's own buffers, its tiles' working and scratch buffers but the results
    /// they bind, at the scale it ran at: the next round there takes each of the size it
    /// makes at the same place, or for a round area by area at least that size
    /// (`Pipeline::holding_spare`), so a round after an edit
    /// upstream makes none of them again, 2,090 MiB at 57% and up to 3,929 MiB at 100% on a
    /// 61 MP photo with the Colour equalizer. Kept only where they fit beside the detail's
    /// own buffers and the parked results, within what the fitted pipeline and the GPU's
    /// free memory leave; let go first where the budget needs the room, before the parked
    /// results, and where the scale changes.
    spare: Option<(f64, Spare)>,
    /// The kernels the detail's pipeline and its rounds compiled, which each new one takes.
    kernels: Kernels,
    /// The interim's kernel, compiled at its first interim frame ([`Self::interim`]).
    compiled: Option<interim::Compiled>,
    /// The tile search's outcomes, by what decides them ([`Tiles::plan`]): which budget the
    /// round's tiles fit and their edge, or none where no tile fits. A node dragged in the
    /// Colour equalizer at 100% on a 61 MP photo changes none of it, and searched again
    /// each change cost 240 ms.
    searched: Searched,
    /// What a round run area by area plans its areas from, kept from the last plan for
    /// the areas the background pass runs ([`Self::background`]); `None` where no round
    /// runs so.
    planning: Option<Planning>,
    /// The longest side of a round's area, `areas::EDGE` unless a test or a measurement
    /// sets another ([`Self::with_area_edge`]).
    area_edge: Option<u32>,
    /// The background pass under way since its first area ran, for its line under
    /// `-d perf`; `None` before, and again once complete or a newer change starts another.
    pass: Option<Pass>,
    /// For a test: the submissions the round tiles of the last [`Self::run`] took.
    #[cfg(test)]
    submitted: usize,
}

/// A background pass so far: when its first area ran, the areas it ran and their GPU time.
#[derive(Debug, Clone, Copy)]
struct Pass {
    started: Instant,
    areas: usize,
    gpu_ms: f64,
}

/// The tile search's outcomes kept, the newest; enough for a few operations' rounds.
const SEARCHES: usize = 16;

/// Each tile search's key and its outcome: the index of the budget its tiles fit and
/// their edge, or `None` where none fits.
type Searched = std::cell::RefCell<Vec<(u64, Option<(usize, u32)>)>>;

/// One operation's whole-image result.
struct Held {
    id: &'static str,
    /// What its buffers hold: the key the untiled plan at the detail's scale gives its
    /// whole-image passes, or the key of the fitted pipeline's full-resolution part where
    /// borrowed; `None` until its round has run.
    key: Option<u64>,
    /// Per scratch buffer of the operation, in its order, the bytes of each one its passes
    /// after the whole-image ones bind; `None` for the rest, which take no memory.
    sizes: Vec<Option<u64>>,
    /// Those buffers, once made or borrowed.
    buffers: Vec<Option<wgpu::Buffer>>,
    /// Whether the buffers are the fitted pipeline's.
    borrowed: bool,
    /// What the zoomed interim takes for its buffers at the detail's scale, as the untiled
    /// plan there declares it; nothing where borrowed.
    interim: interim::Declared,
    /// Per buffer, whether it is the fitted pipeline's, lent for the part of the result
    /// it holds at full resolution while the rest is the detail's own (decision 15):
    /// bound by the round that brings it to the detail's scale, never written.
    lent: Vec<bool>,
    /// Where its round runs area by area and some areas are not done, those done and what
    /// each area's plan takes (decision 99); `None` for a whole round, and once every area
    /// is done, `key` then holding the result's key.
    by_area: Option<ByArea>,
}

/// A round run area by area, while some of its areas are not done (decision 99): the
/// areas, which are done for the result's key, and what an area's plan takes.
struct ByArea {
    areas: Areas,
    coverage: Coverage,
    /// The operation's whole-image reach and its first round's overlap, which each area's
    /// window grows by.
    reach: u32,
    overlap: u32,
    /// The window the untiled plan told the operation, before a geometry that keeps part of
    /// its stage (decision 16).
    window: Option<[u32; 4]>,
    /// The operations before it whose results its areas bind.
    earlier: Vec<&'static str>,
    /// The bytes of its own result the detail keeps.
    kept: u64,
    /// The centre of the region the detail reads of the operation's output, in its stage,
    /// which the rest runs nearest first.
    centre: [f64; 2],
    /// Whether an interim wrote its buffers for this key, the areas not done holding its
    /// values: a pan to an area not done then shows them before its exact frame.
    interim: bool,
}

/// What a round's areas are planned from, as [`Tiles`] plans a round's tiles: the
/// detail's instances after its source, its image context, its source's image and the key
/// of its content, its scale, how its plans plan their operations as the region's do,
/// the limits, the budget an area's own buffers fit, and the room its own buffers are
/// kept in for the next area.
struct Planning {
    after: Vec<Instance<'static>>,
    image: ImageContext,
    source: ImageDesc,
    key: u64,
    scale: f64,
    as_region: Option<AsRegion>,
    limits: Limits,
    budget: u64,
    room: u64,
}

impl Planning {
    /// The bytes of the largest of `plans`' own buffers, areas of `by`'s round: refused, as
    /// a round's tiles are, where an area does not bind or its own buffers pass the budget,
    /// or what the ceiling leaves beside the detail. The areas' size is fixed, so no
    /// smaller one is tried.
    fn checked(&self, by: &ByArea, plans: &[Plan]) -> Result<u64, ExportError> {
        let own = |plan: &Plan| plan.bytes() - export::held_bytes(plan, &by.earlier) - by.kept;
        let biggest = plans.iter().map(own).max().unwrap_or(0);
        if biggest > self.budget || !plans.iter().all(|plan| plan.binds_within(&self.limits)) {
            return Err(ExportError::NoTiles {
                binding: self.limits.binding,
                budget: self.budget,
            });
        }
        Ok(biggest)
    }
}

/// What [`Results::background`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    /// No area was due, or none could run with the source as it is.
    Idle,
    /// An area ran; `complete` where it was the last.
    Ran { complete: bool },
    /// A command came before the area's next chunk: the area is left to run again.
    GaveWay,
}

/// The rounds a detail's frame runs before its region's passes, from [`Results::plan`]:
/// those whose result's key changed, in the plan's order.
#[derive(Default)]
pub struct Rounds {
    due: Vec<Due>,
    /// The largest round tile's buffers but the source it reads, made by its round or taken
    /// from the last round's.
    bytes: u64,
    /// Whether that tile takes the room the parked results hold, sized within the ceiling
    /// where none fits beside them, so the round lets them go first.
    pub(crate) takes_parked: bool,
    /// The room its tiles were sized in first, beside the detail's own buffers and the
    /// parked results, less the source they read, which the fitted pipeline holds: the
    /// round keeps its own buffers for the next where they fit it.
    room: u64,
    /// The detail's scale.
    scale: f64,
}

/// One round: the operation, the key its result will have, and its tiles' plans; for a
/// round area by area, the area each plan runs, and whether its buffers hold nothing of
/// that key yet, as a whole round's never do.
struct Due {
    id: &'static str,
    key: u64,
    plans: Vec<Plan>,
    areas: Option<Vec<usize>>,
    fresh: bool,
}

impl Rounds {
    /// Whether no round runs.
    pub fn is_empty(&self) -> bool {
        self.due.is_empty()
    }

    /// The setup work its tiles' plans left out (decision 179), with repeats.
    pub fn deferred(&self) -> impl Iterator<Item = &Deferred> {
        (self.due.iter()).flat_map(|due| due.plans.iter().flat_map(|plan| &plan.deferred))
    }

    /// The operations whose rounds run, in order.
    pub fn operations(&self) -> Vec<&'static str> {
        self.due.iter().map(|due| due.id).collect()
    }

    /// How many tiles each round takes, in order.
    pub fn tiles(&self) -> Vec<usize> {
        self.due.iter().map(|due| due.plans.len()).collect()
    }

    /// The memory its largest tile takes beside the source it reads, made by its round or
    /// taken from the last round's; 0 where no round runs.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

impl Results {
    /// Taking the kernels another pipeline over the photo compiled, the fitted one's.
    pub(crate) fn with_kernels(kernels: Kernels) -> Self {
        Self {
            kernels,
            ..Self::default()
        }
    }

    /// The kernels the detail's pipelines compiled, kept as the session frees memory
    /// (decision 122).
    pub(crate) fn kernels(&self) -> &Kernels {
        &self.kernels
    }

    /// Whether the results parked are kept for a detail at `scale`: made at that scale.
    fn parked_at(&self, scale: f64) -> bool {
        self.parked_at == scale
    }

    /// What the fitted pipeline counts the detail of the region plan `region`, as planned,
    /// at beside it: its bytes, with the results parked at its scale or about to be, those
    /// its plan no longer runs, and while there are any, at least what it counted with
    /// nothing parked, with their tools on. So turning a tool with whole-image passes off
    /// and on again leaves the fitted pipeline as it was, rendering nothing again from the
    /// raw stage, and its round the room it needs (#1106).
    pub(crate) fn counted_beside(&self, region: &Plan) -> u64 {
        let planned = pipeline::detail_bytes(region);
        let Pipe::Detail { scale, .. } = region.pipe else {
            return planned;
        };
        if !self.parked_at(scale) {
            return planned;
        }
        // Those whose operation runs again, its tool back on, are in `planned` already.
        let runs = pipeline::runs(&region.operations, 0);
        let leaving = (self.held.iter()).filter(|held| held.parks());
        let parking = (self.parked.iter())
            .chain(leaving)
            .filter(|held| !runs.contains(&held.id))
            .map(Held::bytes);
        let (count, parked) = parking.fold((0, 0), |(n, sum), bytes| (n + 1, sum + bytes));
        if count == 0 {
            return planned;
        }
        let on = (self.beside)
            .filter(|&(at, _)| at == scale)
            .map_or(0, |(_, on)| on);
        (planned + parked).max(on)
    }

    /// Keeps `counted`, what the fitted pipeline counted the detail at `scale` at, where
    /// the last plan left nothing parked: the bytes of the detail's plan over the untiled
    /// fitted plan's source, never the raw stage's output a tiled one leaves it.
    pub(crate) fn count_beside(&mut self, scale: f64, counted: u64) {
        if self.parked.is_empty() {
            self.beside = Some((scale, counted));
        }
    }

    /// Lets every parked result go, as the detail kept at Fit does first where the budget
    /// needs the room.
    pub(crate) fn let_parked_go(&mut self) {
        self.parked.clear();
    }

    /// The memory the parked results' buffers take, which the detail holds beside its plan's:
    /// each made at its size, as a round makes them.
    pub(crate) fn parked_bytes(&self) -> u64 {
        self.parked.iter().map(Held::bytes).sum()
    }

    /// The memory the last round's own buffers kept take, beside the detail's.
    pub(crate) fn spare_bytes(&self) -> u64 {
        self.spare.as_ref().map_or(0, |(_, spare)| spare.bytes())
    }

    /// Lets the last round's own buffers go, as the session does first where the fitted
    /// pipeline and the detail would pass the budget.
    pub(crate) fn let_spare_go(&mut self) {
        self.spare = None;
    }

    /// For the session's tests: the last round's own buffers kept, in order.
    #[cfg(test)]
    pub(crate) fn spare(&self) -> Vec<wgpu::Buffer> {
        self.spare
            .as_ref()
            .map_or_else(Vec::new, |(_, spare)| spare.buffers())
    }

    /// Lets the parked results go where a round's tile takes the room they hold
    /// (`Rounds::takes_parked`), before the round makes its tiles.
    fn make_room(&mut self, rounds: &Rounds) {
        if rounds.takes_parked {
            self.parked.clear();
        }
    }

    /// Sorts the results by the operations `runs` names, planned at `scale`: those it runs
    /// held, parked ones among them; the others' parked where their round has run with
    /// buffers of their own, none borrowed or lent by the fitted pipeline, at the scale the
    /// last plan had; the rest let go, as every result held or parked at another scale.
    fn park(&mut self, runs: &[&'static str], scale: f64) {
        let same = self.parked_at(scale);
        if !same {
            self.parked.clear();
            self.parked_at = scale;
        }
        let held = std::mem::take(&mut self.held);
        for entry in held.into_iter().chain(std::mem::take(&mut self.parked)) {
            if runs.contains(&entry.id) {
                self.held.push(entry);
            } else if same && entry.parks() {
                self.parked.push(entry);
            }
        }
    }

    /// Lets the parked results go where they and the detail's own buffers, `own`, would
    /// pass `left`, what the fitted pipeline leaves.
    fn park_within(&mut self, own: u64, left: u64) {
        if own + self.parked_bytes() > left {
            self.parked.clear();
        }
    }

    /// Lets the last round's own buffers go, before the parked results, where they would
    /// pass what `left` and `ceiling` leave ([`beside_parked`]) beside the detail's own
    /// buffers, `own`, the parked results and the source the fitted pipeline holds,
    /// `source`, which `left` counts as the detail's.
    fn spare_within(&mut self, own: u64, source: u64, left: u64, ceiling: Option<u64>) {
        let room = beside_parked(left, ceiling, own + source, self.parked_bytes());
        let spare = self.spare_bytes();
        if spare > room {
            tracing::debug!(
                target: "memory",
                "detail: the last round's {:.0} MiB of buffers let go: past the {:.0} MiB beside the detail",
                pipeline::mebibytes(spare),
                pipeline::mebibytes(room)
            );
            self.spare = None;
        }
    }

    /// For the session's tests: the submissions the round tiles of the last run took.
    #[cfg(test)]
    pub(crate) fn submitted(&self) -> usize {
        self.submitted
    }

    /// Each result held and its key, for the session's tests.
    #[cfg(test)]
    pub(crate) fn keys(&self) -> Vec<(&'static str, Option<u64>)> {
        self.held.iter().map(|held| (held.id, held.key)).collect()
    }

    /// The detail's plan and its rounds, from `region`, a plan of `instances` for
    /// `Pipe::Detail` over its source, demosaic's image or the raw stage's output
    /// ([`Pipeline::detail_source`]), whose content has the key `key`: its keys chained
    /// from that ([`Plan::keyed_on`]), and each operation's whole-image passes left out,
    /// its later passes binding the result held, of which only the scratch they bind takes
    /// memory. A result is borrowed from `fitted` where it holds it at full resolution
    /// (decision 15), or else, where its key changed, takes a round: tiles of its stage, or
    /// of the window of it the region's plan tells the operation before a geometry that
    /// keeps part of it (decision 16), within what both pipelines leave of the budget,
    /// `left`, what the fitted pipeline leaves, less the detail's own buffers with each
    /// result's scratch at the size the detail keeps, for an operation that opts in, or
    /// where none fit within `limits`' budget, or less where `ceiling`, what the GPU's free
    /// memory leaves beside the fitted pipeline, less the detail too, is less, logged
    /// (decision 99), never past `ceiling` either way, the whole of it for the others.
    /// The detail pipeline `made`, where it takes the plan in place, counts at the size of
    /// its buffers, not the plan's.
    /// Refused, as an export is, where a held result binds more than the GPU allows
    /// ([`ExportError::HeldScratch`]) or no tiles fit ([`ExportError::NoTiles`]).
    #[allow(
        clippy::too_many_arguments,
        reason = "the region, its source, the edit and the budgets it is planned within"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "one walk over the plan's operations, forward for the rounds and their areas, then back for the regions each part reads"
    )]
    pub fn plan(
        &mut self,
        region: Plan,
        key: u64,
        instances: &[Instance<'static>],
        image: &ImageContext,
        limits: &Limits,
        left: u64,
        ceiling: Option<u64>,
        fitted: Option<&Pipeline>,
        made: Option<&Pipeline>,
    ) -> Result<(Plan, Rounds), ExportError> {
        let mut plan = region.keyed_on(key);
        let runs = pipeline::runs(&plan.operations, 0);
        let Pipe::Detail { scale, .. } = plan.pipe else {
            panic!("a detail's plan, not {:?}", plan.pipe);
        };
        // A result whose operation the plan no longer runs, its tool turned off, is kept
        // for its tool turned on again; the last round's buffers, at its scale alone.
        self.park(&runs, scale);
        self.spare.take_if(|(at, _)| *at != scale);
        let source = plan.input.buffer_size();
        let Some(&last) = runs.last() else {
            let own = pipeline::detail_bytes(&plan);
            self.spare_within(own, source, left, ceiling);
            self.park_within(own, left);
            return Ok((plan, Rounds::default()));
        };
        // Every part planned with the detail's output profile, as an export's parts are
        // with the whole export's (decision 26), and with what White balance applied, which
        // a detail planned from demosaic's image no longer runs (decision 27).
        let image = &ImageContext {
            output_profile: plan.image.output_profile,
            applied_white_balance: plan.image.applied_white_balance,
            ..image.clone()
        };
        let after: Vec<Instance<'static>> = (pipeline::from_source(instances, &plan.input)
            .into_iter())
        .cloned()
        .collect();
        // The untiled plan at the detail's scale, through the last operation with
        // whole-image passes, whose keys hold no region: each result's key is its. Its
        // output is that operation's stage at the scale, whose whole-image passes cover
        // it, or before a geometry that keeps part of it, as crop's window, that part
        // alone, the window the region's plan tells the operation, which this plan,
        // leaving out the geometries after it, is told as an export's first round is
        // (decision 16).
        let last_op = operation(&plan, last);
        let [width, height] = last_op.output_desc.scaled_extent;
        let pipe = Pipe::Detail {
            region: [0, 0, width, height],
            scale,
        };
        let windowed = &ImageContext {
            window: last_op.window,
            ..image.clone()
        };
        let through = export::instances_through(&after, last);
        // Planned as the region's plan has its operations, with the full-resolution image
        // or not and at its operations' scale, which a geometry after the operation sets,
        // as it does in the fitted viewport.
        let as_region = Some(AsRegion::of(&plan));
        let whole = pipeline::plan_as(&through, windowed, plan.input, pipe, limits, as_region)?
            .keyed_on(key);
        export::held_scratch_binds(&whole, &runs, limits)?;
        // Each whole-image pass left out first, each result's scratch at the size the
        // detail keeps: the detail's own buffers then, which the rounds' tiles fit beside.
        // Its plan as given holds that scratch whole, 4981 MiB of a 1344 by 1280 region of
        // a 61 MP photo with the Colour equalizer, which the round counts again.
        let bound = (runs.iter())
            .map(|&run| bound_sizes(&mut plan, &whole, run))
            .collect::<Result<Vec<_>, _>>()?;
        // A detail pipeline `made` that takes this plan in place keeps its buffers, which a
        // smaller region at the same scale leaves larger than the plan needs: they are the
        // detail's own, counted as made (#913).
        let own = pipeline::detail_bytes(&plan);
        let own = made
            .filter(|made| made.accepts(&plan))
            .map_or(own, |made| own.max(made.detail_bytes_made(&plan)));
        // The parked results beside the detail's own buffers and the rounds' tiles, which
        // are sized first beside them, and where none fits there, within the ceiling, the
        // room they hold: a round sized into it lets them go before it makes its tiles
        // (`Self::run`).
        self.spare_within(own, source, left, ceiling);
        self.park_within(own, left);
        let parked = self.parked_bytes();
        let left = beside_parked(left, ceiling, own, parked);
        // Where no tile fits that, the budget, or what the ceiling leaves beside both
        // pipelines where it is less.
        let fallback = ceiling.map_or(limits.budget, |ceiling| ceiling.saturating_sub(own));
        let mut held: Vec<Held> = Vec::new();
        // Per result, its whole round where one is due; or for one run area by area, its
        // key and whether its coverage is new, its areas planned below, after every later
        // round, from what they and the region read of it.
        let mut due: Vec<Option<Due>> = Vec::new();
        let mut by_area: Vec<Option<(u64, bool)>> = Vec::new();
        let mut largest = 0;
        let edge = self.area_edge.unwrap_or(areas::EDGE);
        // What decides the rounds' memory but their budgets: the untiled plan's buffers.
        // No operation's tiles take memory by a parameter its whole-image buffers ignore:
        // each sizes its scratch from its parameters alike for a tile and the whole image,
        // and flip, the only geometry, reads a tile's own pixels turned. One that did would
        // need that parameter here, or a search would keep an outcome no longer true.
        let mut hasher = DefaultHasher::new();
        (
            &whole.scratch,
            whole
                .work
                .iter()
                .map(ImageDesc::buffer_size)
                .collect::<Vec<_>>(),
        )
            .hash(&mut hasher);
        let shape = hasher.finish();
        for (&run, sizes) in runs.iter().zip(bound) {
            let lent = fitted.and_then(|fitted| fitted.result_at_full_resolution(run));
            let borrowed =
                (lent.clone()).filter(|(_, buffers)| fits(&sizes, buffers.iter().map(Some)));
            if let Some((part, buffers)) = borrowed {
                held.push(Held::borrowed(run, part, sizes, buffers));
                due.push(None);
                by_area.push(None);
                continue;
            }
            let mut entry = self.take(run, sizes);
            let op = operation(&whole, run);
            entry.interim = interim::Declared::of(op);
            let mut result = op.whole_image.map_or(op.key, |whole| whole.key);
            // Below 1, the fitted pipeline's estimate at full resolution, where it holds
            // one in buffers of the sizes the detail's takes: the round runs only the
            // passes after it, and the result's key holds the estimate's.
            let part = lent.and_then(|lent| lend(&whole, op, lent));
            let skip = part.as_ref().map_or(0, |part| part.passes);
            if let Some(part) = &part {
                for (&index, buffer) in part.scratch.iter().zip(&part.buffers) {
                    entry.buffers[index] = Some(buffer.clone());
                    entry.lent[index] = true;
                }
                let mut hasher = DefaultHasher::new();
                (part.key, result).hash(&mut hasher);
                result = hasher.finish();
            }
            let mut round = None;
            if entry.key != Some(result) {
                entry.key = None;
                let earlier: Vec<&'static str> = held.iter().map(|held| held.id).collect();
                // What the detail keeps of it, or is lent.
                let kept = (entry.buffers.iter().zip(&entry.sizes).zip(&entry.lent))
                    .map(|((buffer, size), &lent)| match buffer {
                        Some(buffer) if lent => buffer.size(),
                        _ => size.unwrap_or(0),
                    })
                    .sum();
                // With a whole-image reach, its stage in areas where it is more than one
                // (decision 99), but where the fitted pipeline lends its first passes.
                let areas = (op.whole_image_reach.filter(|_| skip == 0))
                    .map(|reach| {
                        (
                            reach,
                            Areas::of(op.output_desc.scaled_extent, op.window, edge),
                        )
                    })
                    .filter(|(_, areas)| areas.len() > 1);
                if let Some((reach, areas)) = areas {
                    // The areas done for this key are kept; any other coverage starts again.
                    let kept_on = (entry.by_area.take()).filter(|by| {
                        by.coverage.key() == result && by.areas == areas && by.reach == reach
                    });
                    // Its buffers hold nothing of this key yet where no area is done.
                    let fresh = (kept_on.as_ref()).is_none_or(|by| by.coverage.untouched());
                    entry.by_area = Some(kept_on.unwrap_or_else(|| ByArea {
                        coverage: Coverage::new(result, areas.len()),
                        areas,
                        reach,
                        overlap: op.first_round_overlap,
                        window: op.window,
                        earlier,
                        kept,
                        centre: [0.0; 2],
                        interim: false,
                    }));
                    held.push(entry);
                    due.push(None);
                    by_area.push(Some((result, fresh)));
                    continue;
                }
                entry.by_area = None;
                let tiles = Tiles {
                    after: &after,
                    image,
                    source: plan.input,
                    scale,
                    as_region,
                    earlier: &earlier,
                    kept,
                    left,
                    fallback,
                    limits,
                    shape,
                    searched: &self.searched,
                };
                let (plans, own) = tiles.plan(op, skip)?;
                largest = largest.max(own);
                let (id, key) = (run, result);
                round = Some(Due {
                    id,
                    key,
                    plans,
                    areas: None,
                    fresh: true,
                });
            }
            held.push(entry);
            due.push(round);
            by_area.push(None);
        }
        // Each round area by area, the last first: the areas that meet what the detail
        // reads of the operation's output, the region its plan gives it, worked back through
        // any geometry, and what each later round's plans read of it, but those done.
        let planning = Planning {
            after: after.clone(),
            image: image.clone(),
            source: plan.input,
            key,
            scale,
            as_region,
            limits: *limits,
            budget: fallback.min(limits.budget),
            room: left.saturating_sub(source),
        };
        for at in (0..held.len()).rev() {
            let Some((result, fresh)) = by_area[at] else {
                continue;
            };
            let id = held[at].id;
            let later = due[at + 1..].iter().flatten().flat_map(|due| &due.plans);
            let regions: Vec<[u32; 4]> = (std::iter::once(&plan).chain(later))
                .filter_map(|planned| planned.operations.iter().find(|op| op.id == id))
                .map(|op| op.output_desc.region())
                .collect();
            let by = held[at].by_area.as_mut().expect("a round area by area");
            by.centre = areas::centre(regions[0]);
            let missing = by.coverage.missing(&by.areas.meeting(&regions));
            if missing.is_empty() {
                continue;
            }
            let plans = area_plans(&planning, id, by, &missing)?;
            largest = largest.max(planning.checked(by, &plans)?);
            due[at] = Some(Due {
                id,
                key: result,
                plans,
                areas: Some(missing),
                fresh,
            });
        }
        let due: Vec<Due> = due.into_iter().flatten().collect();
        self.planning = (held.iter().any(|held| held.by_area.is_some())).then_some(planning);
        // A newer change's areas start a pass of their own.
        if due.iter().any(|due| due.areas.is_some() && due.fresh) {
            self.pass = None;
        }
        self.held = held;
        // The held results, counted in the region's plan, beside its other buffers and
        // the largest round tile's, its source counted once, logged where they pass the
        // budget (decision 15).
        let results = export::held_bytes(&plan, &runs);
        let what = "the region and each round's tile";
        let bytes = largest.saturating_sub(source);
        let own = plan.bytes() - results + bytes;
        export::log_held("detail", results, own, &runs, what, limits);
        let takes_parked = parked > 0 && largest > left;
        Ok((
            plan,
            Rounds {
                due,
                bytes,
                takes_parked,
                room: left.saturating_sub(source),
                scale,
            },
        ))
    }

    /// The result held for `run` whose buffers have `sizes`, taken out to be held again,
    /// with its key, the buffers the fitted pipeline lent it given back; or a new one,
    /// holding nothing yet, its buffers made by [`Self::pipeline`].
    fn take(&mut self, run: &'static str, sizes: Vec<Option<u64>>) -> Held {
        let kept = (self.held.iter())
            .position(|held| held.id == run && !held.borrowed && held.sizes == sizes)
            .map(|at| self.held.swap_remove(at));
        let mut held = kept.unwrap_or_else(|| Held {
            id: run,
            key: None,
            buffers: vec![None; sizes.len()],
            lent: vec![false; sizes.len()],
            sizes,
            borrowed: false,
            interim: interim::Declared::default(),
            by_area: None,
        });
        for (buffer, lent) in held.buffers.iter_mut().zip(&mut held.lent) {
            if std::mem::take(lent) {
                *buffer = None;
            }
        }
        held
    }

    /// The detail's own pipeline for `plan`, from [`Self::plan`], over `source`, binding
    /// the results held, buffers made for those whose round has yet to run: `old` updated
    /// where it reads `source`, else one built afresh, taking the kernels compiled so far.
    pub async fn pipeline(
        &mut self,
        gpu: &GpuContext,
        plan: Plan,
        source: GpuImage,
        old: Option<Pipeline>,
    ) -> Result<Pipeline, ComputeError> {
        for held in &mut self.held {
            for (buffer, size) in held.buffers.iter_mut().zip(&held.sizes) {
                if let (None, Some(size)) = (&buffer, size) {
                    *buffer = Some(scratch_buffer(gpu, *size));
                }
            }
        }
        let held: Vec<(&'static str, Vec<Option<wgpu::Buffer>>)> = (self.held.iter())
            .map(|held| (held.id, held.bound()))
            .collect();
        let built = match old {
            Some(old) if old.reads(&source) => old.update_holding(gpu, plan, &held).await?,
            _ => {
                let kernels = self.kernels.clone();
                Pipeline::holding_with(gpu, plan, source, &held, kernels).await?
            }
        };
        // The region's kernels beside the rounds', which an update in place never saw.
        self.kernels.merge(&built.shared_kernels());
        Ok(built)
    }

    /// Runs `rounds` from `source`, the image the detail reads, each into the
    /// buffers held for its result, and their passes' timings. Each tile is rendered as
    /// `chunking` says, the live frame's bound in the session, and waited for before the
    /// next (decision 112), after the caller's submissions, which may write that image: a
    /// tile with a round's whole-image passes runs seconds on a 61 MP photo, past a
    /// driver's limit for one submission. Its result is kept under its key. Its tiles take
    /// the last round's own buffers where they are of the sizes they make, or for a round
    /// area by area at least those sizes, its areas' buffers growing to the largest an
    /// area needs and staying (decision 99), and its own are kept for the next round where
    /// they fit the room it was planned in (`Rounds::room`), else freed after it.
    pub async fn run(
        &mut self,
        gpu: &GpuContext,
        rounds: Rounds,
        source: &GpuImage,
        chunking: Chunking,
    ) -> Result<Timings, ComputeError> {
        let ran = self.run_with(gpu, rounds, source, chunking, None).await?;
        Ok(ran.0)
    }

    /// [`Self::run`], giving way before a tile's next chunk where `waiting` says a command
    /// waits (decision 99): `None` where it gave way, the tile left undone and the rounds
    /// after it with it, a whole round's result keyless, so the next plan runs it again.
    pub async fn run_giving_way(
        &mut self,
        gpu: &GpuContext,
        rounds: Rounds,
        source: &GpuImage,
        chunking: Chunking,
        waiting: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Timings>, ComputeError> {
        let (timings, gave_way) =
            (self.run_with(gpu, rounds, source, chunking, Some(waiting))).await?;
        Ok((!gave_way).then_some(timings))
    }

    /// [`Self::run`], each round area by area marking its areas done, its result's key
    /// kept once every one is; and where `waiting` is given, giving way before a tile's next
    /// chunk where it says a command waits, the tile left undone and the rest of the rounds
    /// with it: the timings, and whether it gave way.
    async fn run_with(
        &mut self,
        gpu: &GpuContext,
        rounds: Rounds,
        source: &GpuImage,
        chunking: Chunking,
        mut waiting: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<(Timings, bool), ComputeError> {
        let mut timings = Timings::default();
        let mut gave_way = false;
        #[cfg(test)]
        {
            self.submitted = 0;
        }
        self.make_room(&rounds);
        let mut spare = self
            .spare
            .take()
            .map(|(_, spare)| spare)
            .unwrap_or_default();
        let Rounds {
            due, room, scale, ..
        } = rounds;
        for Due {
            id,
            key,
            plans,
            areas,
            ..
        } in due
        {
            let at = (self.held.iter())
                .position(|held| held.id == id)
                .expect("a round's result is held");
            // The earlier results as the detail binds them, and this one whole, the buffers
            // the fitted pipeline lent it among them.
            let mut held: Vec<(&'static str, Vec<Option<wgpu::Buffer>>)> = self.held[..at]
                .iter()
                .map(|held| (held.id, held.bound()))
                .collect();
            let largest = export::largest(&plans).clone();
            // An area's plan may lay more scratch out than the whole stage's, its working
            // buffers beside the held ones, each at its index (decision 99).
            let mut own = self.held[at].buffers.clone();
            own.resize(own.len().max(operation(&largest, id).scratch.len()), None);
            held.push((id, own));
            // A round area by area keeps any buffer at least the size an area makes, so
            // its buffers grow to the largest an area needs and stay, where the grids'
            // windows make an area's a cell larger or smaller than the last's: 26 of 71
            // areas on a 61 MP photo with the Colour equalizer made buffers again.
            let reuse = if areas.is_some() {
                Reuse::Larger
            } else {
                Reuse::Same
            };
            let kernels = self.kernels.clone();
            let taken = std::mem::take(&mut spare);
            let input = source.clone();
            let built = Pipeline::holding_spare(gpu, largest, input, &held, kernels, taken, reuse);
            let mut tiles = built.await?;
            tiles.set_chunking(chunking);
            // Every scratch buffer of its own held across its tiles, as an export's; a round
            // area by area holds only its result's, its areas' working scratch each laid
            // out at a size of its own, kept where at least that size, made larger where an
            // area needs more (decision 99).
            if areas.is_none() {
                held[at].1 = tiles.scratch_of(id).into_iter().map(Some).collect();
            }
            let count = plans.len();
            for (tile, plan) in plans.into_iter().enumerate() {
                tiles = tiles.update_reusing(gpu, plan, &held, reuse).await?;
                let rendered = match waiting.as_deref_mut() {
                    Some(waiting) => tiles.render_giving_way(gpu, waiting)?,
                    None => Some(tiles.render(gpu)?),
                };
                let Some(rendered) = rendered else {
                    gave_way = true;
                    break;
                };
                log_tile(id, (tile, count), &rendered, tiles.chunks());
                if let (Some(areas), Some(by)) = (&areas, &mut self.held[at].by_area) {
                    by.coverage.mark(areas[tile]);
                }
                #[cfg(test)]
                {
                    self.submitted += tiles.chunks();
                }
                timings.passes.extend(rendered.passes);
                timings.wall_ms += rendered.wall_ms;
            }
            // Its own buffers, none of a result the detail holds.
            let results: Vec<(&'static str, Vec<Option<wgpu::Buffer>>)> = (self.held.iter())
                .map(|held| (held.id, held.buffers.clone()))
                .collect();
            let (kernels, own) = tiles.into_spare(&results);
            spare = own;
            self.kernels.merge(&kernels);
            // Its key once it covers its stage: a whole round once its every tile ran, a
            // round area by area once every area is done.
            let entry = &mut self.held[at];
            if entry
                .by_area
                .as_ref()
                .map_or(!gave_way, |by| by.coverage.complete())
            {
                entry.key = Some(key);
                entry.by_area = None;
            }
            if gave_way {
                break;
            }
        }
        if !self.held.iter().any(|held| held.by_area.is_some()) {
            self.planning = None;
        }
        let bytes = spare.bytes();
        if bytes > 0 && bytes <= room {
            tracing::debug!(
                target: "memory",
                "detail: the round's {:.0} MiB of buffers kept for the next",
                pipeline::mebibytes(bytes)
            );
            self.spare = Some((scale, spare));
        } else if bytes > 0 {
            tracing::debug!(
                target: "memory",
                "detail: the round's {:.0} MiB of buffers freed: past the {:.0} MiB beside the detail",
                pipeline::mebibytes(bytes),
                pipeline::mebibytes(room)
            );
        }
        Ok((timings, gave_way))
    }

    /// Takes `edge` as the longest side of a round's area (decision 99), for a test or a
    /// measurement, rather than `areas::EDGE`.
    pub fn with_area_edge(mut self, edge: u32) -> Self {
        self.area_edge = Some(edge);
        self
    }

    /// Whether a round run area by area has areas not done, which [`Self::background`]
    /// runs (decision 99).
    pub fn background_due(&self) -> bool {
        self.planning.is_some() && self.held.iter().any(|held| held.by_area.is_some())
    }

    /// The rest of the rounds run area by area, one area a call (decision 99): of the first
    /// result held with areas not done, the one nearest the centre of what the detail reads
    /// of it, from `source`, the image the detail reads, whose content has `key`, in chunks
    /// as `chunking` says, giving way before each where `waiting` says a command waits, the
    /// area then left to run again from its start. Nothing runs where `source` holds
    /// another content than the last plan's, which the next frame plans again. An area
    /// that cannot be planned, or whose plan does not bind or passes the budget the part's
    /// areas were checked against (`Planning::checked`), ends the pass, logged; the next
    /// plan starts it again.
    pub async fn background(
        &mut self,
        gpu: &GpuContext,
        source: &GpuImage,
        key: u64,
        chunking: Chunking,
        waiting: &mut dyn FnMut() -> bool,
    ) -> Result<Background, ComputeError> {
        let Some(planning) = self
            .planning
            .as_ref()
            .filter(|planning| planning.key == key)
        else {
            return Ok(Background::Idle);
        };
        let Some(entry) = self.held.iter().find(|held| held.by_area.is_some()) else {
            return Ok(Background::Idle);
        };
        let by = entry.by_area.as_ref().expect("a round area by area");
        let Some(&index) = by.areas.nearest(by.centre, &by.coverage).first() else {
            return Ok(Background::Idle);
        };
        let (id, result) = (entry.id, by.coverage.key());
        let planned = area_plans(planning, id, by, &[index]).map_err(ExportError::from);
        let checked = planned.and_then(|plans| planning.checked(by, &plans).map(|_| plans));
        let plans = match checked {
            Ok(plans) => plans,
            Err(error) => {
                tracing::error!(target: "pipe", "zoom: the rest of the round of {id} stops: its area {index}: {error}");
                self.planning = None;
                return Ok(Background::Idle);
            }
        };
        let rounds = Rounds {
            due: vec![Due {
                id,
                key: result,
                plans,
                areas: Some(vec![index]),
                fresh: false,
            }],
            bytes: 0,
            takes_parked: false,
            room: planning.room,
            scale: planning.scale,
        };
        let ran = self.run_with(gpu, rounds, source, chunking, Some(waiting));
        let (timings, gave_way) = match ran.await {
            Ok(ran) => ran,
            Err(error) => {
                // The next plan starts it again.
                self.planning = None;
                return Err(error);
            }
        };
        if gave_way {
            return Ok(Background::GaveWay);
        }
        let pass = self.pass.get_or_insert(Pass {
            started: Instant::now(),
            areas: 0,
            gpu_ms: 0.0,
        });
        pass.areas += 1;
        pass.gpu_ms += timings.passes.iter().map(|(_, ms)| ms).sum::<f64>();
        let complete = !self.background_due();
        if complete && let Some(pass) = self.pass.take() {
            tracing::debug!(
                target: "perf",
                "zoom: the rest of the round area by area: {} areas in {:.0} ms since the first, GPU {:.1} ms",
                pass.areas,
                pass.started.elapsed().as_secs_f64() * 1000.0,
                pass.gpu_ms
            );
        }
        Ok(Background::Ran { complete })
    }

    /// Ends the background pass, where it has nothing it can run: the next plan starts it
    /// again from the areas not done.
    pub fn end_background(&mut self) {
        self.planning = None;
    }

    /// Ends the background pass after a GPU error, letting go of what it may have written,
    /// as a frame's round failing drops the detail's results: every result of the detail's
    /// own, with its areas done, and the round's spare buffers. The next plan runs their
    /// rounds again.
    pub fn forget_own(&mut self) {
        self.planning = None;
        self.pass = None;
        self.spare = None;
        for held in self.held.iter_mut().filter(|held| !held.borrowed) {
            held.key = None;
            held.by_area = None;
        }
    }
}

/// Logs under `-d perf` a round tile's GPU time, its longest pass and the submissions it
/// took, `tile` of `count`, the measure a submission's bound is checked by (decision 112).
fn log_tile(id: &str, (tile, count): (usize, usize), rendered: &Timings, chunks: usize) {
    let gpu_ms: f64 = rendered.passes.iter().map(|(_, ms)| ms).sum();
    let longest = (rendered.passes.iter()).max_by(|a, b| a.1.total_cmp(&b.1));
    let (name, ms) = longest.copied().unwrap_or(("none", 0.0));
    tracing::debug!(
        target: "perf",
        "round of {id}: tile {} of {count}, GPU {gpu_ms:.1} ms, longest pass {name} {ms:.1} ms, {} passes in {chunks} submissions",
        tile + 1,
        rendered.passes.len()
    );
}

impl Held {
    /// Whether it is parked where its operation leaves the plan: its round has run, or some
    /// of its areas, with their coverage (decision 99), with buffers of its own, none
    /// borrowed or lent by the fitted pipeline.
    fn parks(&self) -> bool {
        (self.key.is_some() || self.by_area.is_some())
            && !self.borrowed
            && !self.lent.contains(&true)
    }

    /// The memory its buffers take, each made at its size, as a round makes them.
    fn bytes(&self) -> u64 {
        (self.sizes.iter().flatten())
            .map(|&size| scratch_size(size))
            .sum()
    }

    /// The fitted pipeline's result for `run`, its full-resolution part's, keyed `part`:
    /// of its scratch `buffers`, those `sizes` asks.
    fn borrowed(
        run: &'static str,
        part: u64,
        sizes: Vec<Option<u64>>,
        buffers: Vec<wgpu::Buffer>,
    ) -> Self {
        let buffers = (sizes.iter().zip(buffers))
            .map(|(size, buffer)| size.map(|_| buffer))
            .collect();
        Self {
            id: run,
            key: Some(part),
            lent: vec![false; sizes.len()],
            sizes,
            buffers,
            borrowed: true,
            interim: interim::Declared::default(),
            by_area: None,
        }
    }

    /// Its buffers the detail's passes after the whole-image ones bind, the rest `None`.
    fn bound(&self) -> Vec<Option<wgpu::Buffer>> {
        (self.buffers.iter().zip(&self.sizes))
            .map(|(buffer, size)| size.and(buffer.clone()))
            .collect()
    }
}

/// The fitted pipeline's estimate at full resolution an operation's result below 1
/// takes (decision 15): its key, how many of the operation's passes make it, and the
/// scratch buffers they bind, by index into the operation's own.
struct Lent {
    key: u64,
    passes: usize,
    scratch: Vec<usize>,
    buffers: Vec<wgpu::Buffer>,
}

/// What `op` of `whole`, the untiled plan at the detail's scale, takes of `lent`, the
/// fitted pipeline's result at full resolution, its key and its buffers: where `op` has a
/// part at full resolution of its own, every scratch buffer that part binds, each the
/// size the detail's plan asks; `None` otherwise, as at 100%, which borrows the whole.
fn lend(whole: &Plan, op: &PlannedOperation, lent: (u64, Vec<wgpu::Buffer>)) -> Option<Lent> {
    let part = op.whole_image?.full_resolution?;
    let (key, buffers) = lent;
    let scratch = bound_scratch(&op.passes[..part.passes]);
    let fits = (buffers.len() == op.scratch.len())
        && (scratch.iter())
            .all(|&own| buffers[own].size() == scratch_size(whole.scratch[op.scratch[own]]));
    if !fits {
        return None;
    }
    let buffers = scratch.iter().map(|&own| buffers[own].clone()).collect();
    Some(Lent {
        key,
        passes: part.passes,
        scratch,
        buffers,
    })
}

/// Leaves `run`'s whole-image passes out of `plan`, a detail's, and the scratch its later
/// passes do not bind; then the bytes of each scratch buffer of it they bind, `None` for
/// the rest. Refused where the region's plan sizes that scratch otherwise than `whole`,
/// the untiled plan, as an operation sized by its input rather than the whole image
/// would, or runs it at another scale or over another stage at it, the stage its
/// whole-image passes cover (`ImageDesc::scaled_extent`), or its window before a crop,
/// which every round's tiles cut.
fn bound_sizes(plan: &mut Plan, whole: &Plan, run: &str) -> Result<Vec<Option<u64>>, PlanError> {
    let scratch = |plan: &Plan| -> Vec<u64> {
        let op = operation(plan, run);
        op.scratch
            .iter()
            .map(|&index| plan.scratch[index])
            .collect()
    };
    let at = |plan: &Plan| {
        let op = operation(plan, run);
        (op.scale, op.output_desc.scaled_extent)
    };
    let all = scratch(plan);
    if all != scratch(whole) || at(plan) != at(whole) {
        return Err(PlanError::Detail {
            operation: operation(whole, run).id,
            what: "its whole-image passes are sized by the region",
        });
    }
    plan.retain_passes(run, |pass| pass.kind != PassKind::Reduction);
    let bound = plan.drop_unbound_scratch(run);
    let sizes = (all.iter().enumerate())
        .map(|(index, &bytes)| bound.contains(&index).then_some(bytes))
        .collect();
    Ok(sizes)
}

/// The room for a round's tiles beside the detail's own buffers, `own`, and the results
/// it keeps parked, `parked`: within `left`, what the fitted pipeline leaves, and the
/// `ceiling` the GPU's free memory sets beside the fitted pipeline, where there is one. A
/// tile past it takes the room the parked results hold, which its round lets go first.
fn beside_parked(left: u64, ceiling: Option<u64>, own: u64, parked: u64) -> u64 {
    let taken = own + parked;
    let beside = left.saturating_sub(taken);
    ceiling.map_or(beside, |ceiling| beside.min(ceiling.saturating_sub(taken)))
}

/// The plans of `run`'s round over the areas `indices` of `by`, from `planning`: each from
/// the source over its area's window ([`Areas::window`]), told the area
/// (`ImageContext::round_area`) and the window before a geometry, as one tile of a round
/// is, so it keeps every whole-image pass of `run`, the earlier results' unbound scratch
/// taking no memory (decision 99).
fn area_plans(
    planning: &Planning,
    run: &'static str,
    by: &ByArea,
    indices: &[usize],
) -> Result<Vec<Plan>, PlanError> {
    let through = export::instances_through(&planning.after, run);
    let [x, y, width, height] = by.areas.covered();
    let extent = [x + width, y + height];
    let area = |&index: &usize| {
        let regions = [by.areas.window(index, by.reach, by.overlap)];
        let round = Round {
            run,
            overlap: 0,
            extent,
            regions: &regions,
            resample: None,
            detail: (planning.scale < 1.0).then_some(planning.scale),
            as_region: planning.as_region,
        };
        let image = ImageContext {
            window: by.window,
            round_area: Some(by.areas.area(index)),
            ..planning.image.clone()
        };
        let plans = round.plans(
            &through,
            &image,
            planning.source,
            &by.earlier,
            &planning.limits,
        );
        let mut plan = plans?.pop().expect("a plan of one tile");
        for id in &by.earlier {
            plan.drop_unbound_scratch(id);
        }
        Ok(plan)
    };
    indices.iter().map(area).collect()
}

/// The operation `id` of `plan`.
fn operation<'a>(plan: &'a Plan, id: &str) -> &'a PlannedOperation {
    (plan.operations.iter())
        .find(|op| op.id == id)
        .expect("an operation of the plan")
}

/// Whether `buffers`, an operation's scratch buffers, are each the size `sizes` asks
/// where it asks one.
fn fits<'a>(
    sizes: &[Option<u64>],
    buffers: impl ExactSizeIterator<Item = Option<&'a wgpu::Buffer>>,
) -> bool {
    buffers.len() == sizes.len()
        && (sizes.iter().zip(buffers)).all(|(size, buffer)| match (size, buffer) {
            (Some(size), Some(buffer)) => buffer.size() == scratch_size(*size),
            (Some(_), None) => false,
            (None, _) => true,
        })
}

#[cfg(test)]
thread_local! {
    /// The round tiles [`Tiles::at`] has planned on this thread, which a test of the
    /// search counts.
    static PLANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What a round's tiles are planned from: the detail's instances after the raw stage,
/// its image context, its source's image, its scale, how its plans plan their operations
/// as the region's do ([`pipeline::plan_as`]), the operations whose results the
/// round binds, the bytes of the round's own result the detail keeps or is lent, the
/// budget its tiles take first, the one they take where none fits it, and the limits.
struct Tiles<'a> {
    after: &'a [Instance<'a>],
    image: &'a ImageContext,
    source: ImageDesc,
    scale: f64,
    as_region: Option<AsRegion>,
    earlier: &'a [&'a str],
    kept: u64,
    left: u64,
    fallback: u64,
    limits: &'a Limits,
    /// What decides the round's memory in the untiled plan: its buffers' sizes.
    shape: u64,
    /// The searches' outcomes, [`Results`]'.
    searched: &'a Searched,
}

impl Tiles<'_> {
    /// The plans of the round of `op`, from the untiled plan, and the bytes of the largest
    /// one's buffers beside the results held: tiles of its stage at the detail's scale, or
    /// of the window of it the untiled plan told `op` (decision 16), the largest square
    /// ones, halving from 8192 to [`SMALLEST_TILE`], whose buffers, their source among them
    /// as an export's tiles count their input, fit the budget beside the results and bind,
    /// for an operation that opts in, or one of the whole stage or window for any other
    /// (decision 15). At 1 each tile is an export's; below 1 a detail's at the scale,
    /// downscaling its footprints (decision 99). The round's scratch the detail does not
    /// keep, haze removal's copy of the image among it, is the round's own. The first
    /// `skip` of `op`'s passes are left out, their result lent by the fitted pipeline. A
    /// round of one tile, the whole stage's or a lent one's, that does not bind is refused
    /// as one whose tiles never fit ([`ExportError::NoTiles`]); its bytes past the budget
    /// are only logged, as no tile size makes them fewer.
    fn plan(&self, op: &PlannedOperation, skip: usize) -> Result<(Vec<Plan>, u64), ExportError> {
        let own = |plan: &Plan| plan.bytes() - export::held_bytes(plan, self.earlier) - self.kept;
        let largest = |plans: &[Plan]| plans.iter().map(own).max().unwrap_or(0);
        let stage = op.output_desc.scaled_extent;
        // Its tiles cut the part of its stage the whole output needs, the window before a
        // geometry that keeps part of it, as an export's first round's do (decision 16),
        // and grow to that part's far edges, `end`.
        let (end, whole) = export::window_tiles(stage, op.window, stage);
        // With its first passes lent, the rest cover the whole image whatever the tile:
        // one of a pixel, every other operation's passes left out.
        let whole = match whole[..] {
            [[x, y, ..]] if skip > 0 => vec![[x, y, 1, 1]],
            _ => whole,
        };
        // Naming the most a tile was planned within: the budget, or less under a ceiling.
        let refused = || ExportError::NoTiles {
            binding: self.limits.binding,
            budget: self.fallback.min(self.limits.budget),
        };
        if skip > 0 || !takes_a_first_round(op) {
            let plans = self.at(op, end, &whole, skip)?;
            if !plans.iter().all(|plan| plan.binds_within(self.limits)) {
                return Err(refused());
            }
            let largest = largest(&plans);
            return Ok((plans, largest));
        }
        // Within what both pipelines leave first, then, where no tile fits it, the
        // fallback: the budget, or less where the GPU's free memory sets a ceiling
        // (decisions 99 and 117), which bounds the first too, as beside a fitted pipeline
        // past the budget alone, which leaves the whole budget.
        let first = self.left.min(self.fallback).min(self.limits.budget);
        let budgets = [first, self.fallback.min(self.limits.budget)];
        // A search whose outcome is known starts at the budget and edge it found, checked
        // again; one that found none is refused again.
        let mut hasher = DefaultHasher::new();
        let limits = (self.limits.binding, self.limits.buffer);
        (
            self.shape,
            op.id,
            skip,
            budgets,
            self.kept,
            self.earlier,
            limits,
        )
            .hash(&mut hasher);
        let key = hasher.finish();
        let known = (self.searched.borrow().iter())
            .find(|(searched, _)| *searched == key)
            .map(|&(_, outcome)| outcome);
        let (from, first_edge) = match known {
            Some(None) => return Err(refused()),
            Some(Some(found)) => found,
            None => (0, 8192),
        };
        let remember = |outcome| {
            let mut searched = self.searched.borrow_mut();
            searched.retain(|(searched, _)| *searched != key);
            if searched.len() == SEARCHES {
                searched.remove(0);
            }
            searched.push((key, outcome));
        };
        for (tried, &budget) in budgets.iter().enumerate().skip(from) {
            if tried > 0 && budget <= first {
                break;
            }
            let mut edge = if tried == from { first_edge } else { 8192 };
            while edge >= SMALLEST_TILE {
                let (_, regions) = export::window_tiles(stage, op.window, [edge, edge]);
                let fit = |plan: &Plan| own(plan) <= budget && plan.binds_within(self.limits);
                // One tile that does not fit rules its size out (issue 771). The first, a
                // whole tile and usually the largest, and the last, the one the round plans
                // with the operation's reductions, come first, as a round of two that plans
                // each as the whole round does: a size that cannot fit costs two plans, not
                // one a tile.
                let Some((last, rest)) = regions.split_last() else {
                    edge /= 2;
                    continue;
                };
                let probe: Vec<[u32; 4]> =
                    rest.first().into_iter().chain([last]).copied().collect();
                let probed = self.at(op, end, &probe, skip)?;
                if !probed.iter().all(fit) {
                    edge /= 2;
                    continue;
                }
                let plans = if regions.len() == probe.len() {
                    probed
                } else {
                    self.at(op, end, &regions, skip)?
                };
                if plans.iter().all(fit) {
                    let largest = largest(&plans);
                    if tried > 0 {
                        tracing::debug!(
                            target: "memory",
                            "detail: no round tile of {} fits the {:.0} MiB the fitted pipeline leaves; tiles of up to {edge} within {:.0} MiB, the budget or what the GPU's free memory leaves",
                            op.id,
                            pipeline::mebibytes(budgets[0]),
                            pipeline::mebibytes(budget)
                        );
                    }
                    remember(Some((tried, edge)));
                    return Ok((plans, largest));
                }
                edge /= 2;
            }
        }
        remember(None);
        Err(refused())
    }

    /// The plans of `op`'s round over `regions` of its stage, which grow to `end`, told the
    /// window the untiled plan told `op`, the earlier results' unbound scratch taking no
    /// memory, and `op`'s first `skip` passes left out, with every other operation's where
    /// there are some.
    fn at(
        &self,
        op: &PlannedOperation,
        end: [u32; 2],
        regions: &[[u32; 4]],
        skip: usize,
    ) -> Result<Vec<Plan>, PlanError> {
        #[cfg(test)]
        PLANNED.set(PLANNED.get() + regions.len());
        let round = Round {
            run: op.id,
            overlap: op.first_round_overlap,
            extent: end,
            regions,
            resample: None,
            detail: (self.scale < 1.0).then_some(self.scale),
            as_region: self.as_region,
        };
        let image = &ImageContext {
            window: op.window,
            ..self.image.clone()
        };
        let through = export::instances_through(self.after, op.id);
        let mut plans = round.plans(&through, image, self.source, self.earlier, self.limits)?;
        for plan in &mut plans {
            for id in self.earlier {
                plan.drop_unbound_scratch(id);
            }
            if skip == 0 {
                continue;
            }
            let others: Vec<&'static str> = (plan.operations.iter())
                .map(|planned| planned.id)
                .filter(|&id| id != op.id)
                .collect();
            for id in others {
                plan.retain_passes(id, |_| false);
            }
            let passes = std::cell::Cell::new(0);
            plan.retain_passes(op.id, |_| {
                passes.set(passes.get() + 1);
                passes.get() > skip
            });
        }
        Ok(plans)
    }
}

#[cfg(test)]
mod tests;
