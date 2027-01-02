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

//! A geometry drag's placement of the last frame (decision 181; `docs/engine.md`, Drags):
//! where the last frame the session sent lies in a step's geometry ([`Moved`]), so a client
//! draws it moved at once while the step's exact frame renders.
//!
//! - **The corners:** each corner of the frame is taken back through the geometries of its
//!   edit, from the last to the first whose parameters differ in the step's, and forward
//!   through the step's, unclamped ([`placement`]). Only where every geometry from there on
//!   is projective ([`apertrust_plugin::Geometry::projective`]), and no parameter but a
//!   geometry's differs, so the four corners define the map; and only where they make a
//!   convex quad. The two edits' instances are matched by identity ([`matched`]): one that
//!   only one of them plans is the identity map at the other, as where a drag's first step
//!   turns on its tool, which was off, and so adds the tool's operation.
//! - **When:** at the start of the turn that applies a step, before its render, and between
//!   that render's chunks, where the engine thread reads the drag's waiting steps from its
//!   inbox ([`Inlet`]) and applies each to a copy of the edit ([`Reading`]). Nothing is
//!   written on the GPU, and the steps are applied at the next turn, coalesced, as any
//!   command is (decision 112). A `View` of the view the session holds is passed over;
//!   any other command stops the reading until the next turn.
//! - **The frame published meanwhile** carries the newest step's placement of itself
//!   (`Frame::moved`).
//!
//! The placements name the frame the client was sent last: the turn's frames go out as it
//! ends, so a frame made in a turn is the one placements name from the next turn on
//! ([`Moving::sent`]).

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError, Weak, mpsc};
use std::time::Instant;

use apertrust_plugin::{ImageContext, Operation};
use apertrust_tools::photo_modes::Mark;
use apertrust_tools::{Base, ControlValue, ProcessingTool};

use super::photo_mode::{self, AdjustOn, Drag, Photo};
use super::{
    Command, Engine, Event, Frame, Inbox, Outbox, Working, history, set_control, set_together,
    shown, view,
};
use crate::edit::{self, Edit, EditError, FellBack, Held};
use crate::picker::{PhotoGesture, PhotoModeCommand};
use crate::pipeline::{self, InFlight, Instance, Map};
use crate::view::{FramePlace, Moved, View};

/// The engine thread's inbox: the channel, and what reached the thread and waits for the
/// next turn, in the order it came, which the turn takes first: a listing's chunk sent
/// after a command of the batch, what arrived while a zoomed round ran (decision 99), and
/// what a geometry drag's reading took between a frame's chunks.
pub(crate) struct Inlet {
    pub(super) received: mpsc::Receiver<Inbox>,
    pub(super) carried: VecDeque<Inbox>,
}

impl Inlet {
    pub(crate) fn new(received: mpsc::Receiver<Inbox>) -> Self {
        Self {
            received,
            carried: VecDeque::new(),
        }
    }

    /// Takes the next item still in the channel ahead, carried for the next turn: whether
    /// there was one.
    fn read_ahead(&mut self) -> bool {
        let Ok(item) = self.received.try_recv() else {
            return false;
        };
        self.carried.push_back(item);
        true
    }
}

/// An edit as the live frame plans it: the instances its tools bind, over the image
/// context the viewport plans them with, the Adjust photo mode's view among it (decision
/// 124).
#[derive(Clone)]
struct Bound {
    instances: Vec<Instance<'static>>,
    image: ImageContext,
}

impl Bound {
    /// `shown`, an edit as the live frame shows it, bound on `photo`.
    fn of(shown: &Edit, photo: &Photo) -> Self {
        let bound =
            edit::instances_over(shown, photo.operations, photo.tools, photo.live, photo.base);
        Self {
            instances: bound.instances,
            image: photo.live.clone(),
        }
    }
}

/// A frame the session published, as a placement moves it: its number, where it lies in
/// its output image at full resolution, and the edit it shows, bound when a placement first
/// needs it.
pub(super) struct Shown {
    through: u64,
    corners: [[f64; 2]; 4],
    /// The whole photo's corners, where the frame is a zoomed view's detail.
    overview: Option<[[f64; 2]; 4]>,
    shown: Edit,
    live: ImageContext,
    bound: OnceLock<Bound>,
}

impl Shown {
    /// `frame`, rendered from `shown`, the edit as the live frame shows it, on `live`.
    fn of(frame: &Frame, shown: Edit, live: ImageContext) -> Self {
        let (corners, overview) = corners(&frame.place, [frame.width, frame.height]);
        Self {
            through: frame.through,
            corners,
            overview,
            shown,
            live,
            bound: OnceLock::new(),
        }
    }

    /// Its edit as bound on `photo`'s tools and operations with its own live context.
    fn bound(&self, photo: &Photo) -> &Bound {
        let photo = Photo {
            live: &self.live,
            ..*photo
        };
        self.bound.get_or_init(|| Bound::of(&self.shown, &photo))
    }
}

/// The corners of a frame of `size` pixels placed at `place`, in its output image at full
/// resolution, top left first and clockwise; and, where it is a detail of that image, the
/// whole image's too.
fn corners(place: &FramePlace, size: [u32; 2]) -> ([[f64; 2]; 4], Option<[[f64; 2]; 4]>) {
    let whole = rectangle([0.0, 0.0], place.extent.map(f64::from));
    // A frame of the whole photo, at Fit, held or lowered, lies on its corners.
    if place.origin == [0, 0] && pipeline::at_scale(place.extent, place.scale) == size {
        return (whole, None);
    }
    let scale = place.scale.max(f64::MIN_POSITIVE);
    let [x, y] = place.origin.map(|at| f64::from(at) / scale);
    let [width, height] = size.map(|side| f64::from(side) / scale);
    (rectangle([x, y], [x + width, y + height]), Some(whole))
}

/// The rectangle from `[left, top]` to `[right, bottom]`, top left first and clockwise.
pub(super) fn rectangle([left, top]: [f64; 2], [right, bottom]: [f64; 2]) -> [[f64; 2]; 4] {
    [[left, top], [right, top], [right, bottom], [left, bottom]]
}

/// Where `from`'s frame lies in `to`, a step's edit as bound, the step the `through`th
/// command (decision 181): [`projective`]'s change between the two edits, then
/// [`Projective::place`]. With no parameter differing, the frame where it is.
fn placement(
    from: &Shown,
    from_bound: &Bound,
    to: &Bound,
    through: u64,
    marks: Vec<Mark>,
) -> Option<Moved> {
    projective(from_bound, to)?.place(from, through, marks)
}

/// A step's change of the geometries, where it is projective: both edits' maps, each with
/// the place of its instance among the two edits' matched instances ([`matched`]), and the
/// first of those that differs.
struct Projective {
    before: Vec<(usize, Map)>,
    after: Vec<(usize, Map)>,
    first: usize,
    /// The developed image at full resolution, the maps' first input.
    developed: [u32; 2],
}

/// The change from `from_bound`, an edit as bound, to `to`: `None` where the two plan other
/// instances than [`matched`] allows or other image contexts, a parameter but a geometry's
/// differs, or a geometry from the first instance that differs on is not projective. An
/// instance only one of the two plans differs, and is the identity map at the other.
fn projective(from_bound: &Bound, to: &Bound) -> Option<Projective> {
    let (old, new) = (&from_bound.instances, &to.instances);
    let matched = matched(old, new)?;
    let developed = [from_bound.image.width, from_bound.image.height];
    if from_bound.image != to.image {
        return None;
    }
    let before = pipeline::instance_geometries(old, &from_bound.image, developed).ok()?;
    let after = pipeline::instance_geometries(new, &to.image, developed).ok()?;
    let (before, after) = (
        at_matched(&matched, 0, before),
        at_matched(&matched, 1, after),
    );
    let geometric: BTreeSet<usize> = (before.iter().chain(&after)).map(|(at, _)| *at).collect();
    let differ: Vec<usize> = (matched.iter().enumerate())
        .filter(|(_, pair)| match **pair {
            [Some(a), Some(b)] => old[a].params != new[b].params,
            _ => true,
        })
        .map(|(at, _)| at)
        .collect();
    // A parameter of an operation that moves no pixel at either edit, or such an operation
    // planned at one edit alone.
    if differ.iter().any(|at| !geometric.contains(at)) {
        return None;
    }
    let first = differ.first().copied().unwrap_or(matched.len());
    let mut changed = chain(&before, first)
        .into_iter()
        .chain(chain(&after, first));
    if !changed.all(|(_, g)| g.projective()) {
        return None;
    }
    Some(Projective {
        before,
        after,
        first,
        developed,
    })
}

impl Projective {
    /// Where `from`'s frame lies after the change, the step the `through`th command: each
    /// corner taken back through the maps before it, from the last to the first that
    /// differs, then forward through those after it, unclamped. `None` where a point has no
    /// place or the corners make no convex quad. The overview's corners the same way, where
    /// `from`'s frame is a detail.
    fn place(&self, from: &Shown, through: u64, marks: Vec<Mark>) -> Option<Moved> {
        let (back, forward) = (
            chain(&self.before, self.first),
            chain(&self.after, self.first),
        );
        let extent = (self.after.last()).map_or(self.developed, |(_, (input, g))| g.extent(*input));
        // From the input of the first geometry that differs, whose maps before it the two
        // edits share, to the step's output.
        let into = onto(&forward, extent)?;
        let place = |corners: [[f64; 2]; 4]| -> Option<[[f64; 2]; 4]> {
            let mut placed = [[0.0; 2]; 4];
            for (to, corner) in placed.iter_mut().zip(corners) {
                *to = project(&into, backward(&back, corner)?)?;
            }
            convex(&placed).then_some(placed)
        };
        Some(Moved {
            through,
            frame: from.through,
            extent,
            corners: place(from.corners)?,
            overview: match from.overview {
                Some(whole) => Some(place(whole)?),
                None => None,
            },
            outline: self.outline(extent)?,
            marks,
        })
    }

    /// Where the photo's own edges land in the step's output, `extent` at full resolution:
    /// the input of the first geometry of the step's last run of projective ones, mapped
    /// through that run, unclamped. So with Lens correction before Rotate and Perspective,
    /// its output is the photo's edge. `None` where the run's maps make no homography.
    fn outline(&self, extent: [u32; 2]) -> Option<[[f64; 2]; 4]> {
        let run = (self.after.iter().rev())
            .take_while(|(_, (_, g))| g.projective())
            .count();
        let maps: Vec<&Map> = self.after[self.after.len() - run..]
            .iter()
            .map(|(_, map)| map)
            .collect();
        let input = maps.first().map_or(extent, |(input, _)| *input);
        let photo = rectangle([0.0, 0.0], input.map(f64::from));
        let through = onto(&maps, extent)?;
        let mut outline = [[0.0; 2]; 4];
        for (to, corner) in outline.iter_mut().zip(photo) {
            *to = project(&through, corner)?;
        }
        Some(outline)
    }
}

/// The homography from the input of `maps`, a chain of projective geometries, to its
/// output, `extent` at full resolution: the output's corners taken back through the chain,
/// fitted to them. The identity for no map.
fn onto(maps: &[&Map], extent: [u32; 2]) -> Option<Matrix> {
    let output = rectangle([0.0, 0.0], extent.map(f64::from));
    let taken_back = output.map(|corner| backward(maps, corner));
    homography(fitted(taken_back)?, output)
}

/// The two edits' instances side by side, matched by operation, instance number and slot:
/// each pair their places among `old`'s and `new`'s. Either the same instances in the same
/// order, or the same but for one instance that only one of the two plans. An operation is
/// left out while its tool is off, as on a photo not yet edited, so a geometry drag's first
/// step, which turns its tool on, adds it; an instance the step's edit leaves out, which
/// the same match handles, counts the same way. `None` for any other difference: a
/// reorder, or more than one instance planned at one edit alone.
fn matched(old: &[Instance], new: &[Instance]) -> Option<Vec<[Option<usize>; 2]>> {
    let same = |a: &Instance, b: &Instance| {
        a.operation.manifest().id == b.operation.manifest().id
            && a.number == b.number
            && a.second_slot == b.second_slot
    };
    let adds = old.len() <= new.len();
    let (short, long) = if adds { (old, new) } else { (new, old) };
    if long.len() - short.len() > 1 {
        return None;
    }
    // The place among `long`'s of the instance `short` leaves out, if any: the first that
    // differs, the rest then matched one place on.
    let left_out = (long.len() > short.len()).then(|| {
        (short.iter().zip(long))
            .position(|(a, b)| !same(a, b))
            .unwrap_or(short.len())
    });
    let mut pairs = Vec::with_capacity(long.len());
    for (at, instance) in long.iter().enumerate() {
        let in_short = match left_out {
            Some(out) if at == out => None,
            Some(out) if at > out => Some(at - 1),
            _ => Some(at),
        };
        if in_short.is_some_and(|place| !same(&short[place], instance)) {
            return None;
        }
        pairs.push(if adds {
            [in_short, Some(at)]
        } else {
            [Some(at), in_short]
        });
    }
    Some(pairs)
}

/// `maps`, of one edit's instances, `side` 0 the old edit's and 1 the new's, each with its
/// instance's place among `matched`'s pairs in place of its place among the edit's.
fn at_matched(
    matched: &[[Option<usize>; 2]],
    side: usize,
    maps: Vec<(usize, Map)>,
) -> Vec<(usize, Map)> {
    (maps.into_iter())
        .filter_map(|(at, map)| {
            let pair = matched.iter().position(|pair| pair[side] == Some(at))?;
            Some((pair, map))
        })
        .collect()
}

/// The maps of `maps`' instances from the `first`th on.
fn chain(maps: &[(usize, Map)], first: usize) -> Vec<&Map> {
    (maps.iter())
        .filter(|(at, _)| *at >= first)
        .map(|(_, map)| map)
        .collect()
}

/// `point` of a chain's output taken back through each of `maps`, last first, at full
/// resolution; `None` where a map gives it no place.
fn backward(maps: &[&Map], point: [f64; 2]) -> Option<[f64; 2]> {
    let mut at = point.map(|v| v as f32);
    for (input, geometry) in maps.iter().rev() {
        at = geometry.backward(*input, at)?;
    }
    Some(at.map(f64::from))
}

/// The four points `corners`, where every one has a place.
fn fitted(corners: [Option<[f64; 2]>; 4]) -> Option<[[f64; 2]; 4]> {
    let [a, b, c, d] = corners;
    Some([a?, b?, c?, d?])
}

/// A 3 × 3 matrix, rows of homogeneous coordinates.
type Matrix = [[f64; 3]; 3];

/// The homography that takes each of `from`'s four points to the same of `to`'s: the map
/// from the unit square to `to` after the inverse of the one to `from`, Heckbert's
/// four-point solve. `None` where three of either are in a line.
pub(super) fn homography(from: [[f64; 2]; 4], to: [[f64; 2]; 4]) -> Option<Matrix> {
    let inverse = inverted(&from_square(from)?)?;
    let onto = from_square(to)?;
    // Three of `to`'s in a line leave it singular, with no inverse.
    inverted(&onto)?;
    Some(product(&onto, &inverse))
}

/// The homography from the unit square, (0, 0), (1, 0), (1, 1) and (0, 1), to `quad`'s
/// corners in that order.
fn from_square(quad: [[f64; 2]; 4]) -> Option<Matrix> {
    let [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = quad;
    let (sx, sy) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
    let (dx1, dy1, dx2, dy2) = (x1 - x2, y1 - y2, x3 - x2, y3 - y2);
    let det = dx1 * dy2 - dx2 * dy1;
    if det.abs() < f64::EPSILON {
        return None;
    }
    let g = (sx * dy2 - dx2 * sy) / det;
    let h = (dx1 * sy - sx * dy1) / det;
    Some([
        [x1 - x0 + g * x1, x3 - x0 + h * x3, x0],
        [y1 - y0 + g * y1, y3 - y0 + h * y3, y0],
        [g, h, 1.0],
    ])
}

/// `m`'s inverse by its adjugate; `None` where it has none.
fn inverted(m: &Matrix) -> Option<Matrix> {
    let cofactor = |r: usize, c: usize| {
        let (r0, r1) = ((r + 1) % 3, (r + 2) % 3);
        let (c0, c1) = ((c + 1) % 3, (c + 2) % 3);
        m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
    };
    let det: f64 = (0..3).map(|c| m[0][c] * cofactor(0, c)).sum();
    if det.abs() < f64::EPSILON || !det.is_finite() {
        return None;
    }
    Some(std::array::from_fn(|r| {
        std::array::from_fn(|c| cofactor(c, r) / det)
    }))
}

/// The matrix product `a` times `b`.
fn product(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

/// `point` through `m`, divided by its third coordinate; `None` at or behind the horizon,
/// or where it is not a number.
pub(super) fn project(m: &Matrix, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
    let [u, v, w] = m.map(|row| row[0] * x + row[1] * y + row[2]);
    let point = [u / w, v / w];
    (w > 0.0 && point.iter().all(|v| v.is_finite())).then_some(point)
}

/// Whether `quad`'s corners, in order, make a convex quad: every turn from one edge to the
/// next the same way, none of them straight.
fn convex(quad: &[[f64; 2]; 4]) -> bool {
    let turn = |i: usize| {
        let [a, b, c] = [quad[i], quad[(i + 1) % 4], quad[(i + 2) % 4]];
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    let turns = [0, 1, 2, 3].map(turn);
    turns.iter().all(|t| t.is_finite())
        && (turns.iter().all(|&t| t > 0.0) || turns.iter().all(|&t| t < 0.0))
}

/// What the session keeps for the placements of a geometry drag's steps: the frames it
/// sent, the drag whose frames move, and the reading of the drag's waiting steps while a
/// frame renders, with the inbox it reads them from.
#[derive(Default)]
pub(super) struct Moving {
    /// The frame the client was sent last, which placements name.
    sent: Option<Arc<Shown>>,
    /// The frame made in the turn under way, sent as it ends.
    made: Option<Arc<Shown>>,
    /// The tool of the drag whose last step changed only projective geometries, whose
    /// frames move: never lowered (decision 132).
    placing: Option<String>,
    /// The drag's reading of its waiting steps between the chunks of the frame under way,
    /// while one renders.
    pub(super) reading: Option<Arc<Mutex<Reading>>>,
    /// The engine thread's inbox, which that reading takes the drag's steps from ahead of
    /// the next turn; none where the engine is driven with no thread, as in a test.
    pub(super) inlet: Weak<Mutex<Inlet>>,
}

impl Moving {
    /// The frame made in the turn before, sent as it ended, as the one placements name.
    pub(super) fn turn_begins(&mut self) {
        if let Some(made) = self.made.take() {
            self.sent = Some(made);
        }
    }

    /// Forgets the frames sent and the drag whose frames move, as the photo closes or the
    /// setting goes off; the inbox stays.
    pub(super) fn forget(&mut self) {
        self.sent = None;
        self.made = None;
        self.placing = None;
    }
}

/// What a drag's steps are, as a [`Stepper`] applies them: a slider's, changes of its tool's
/// controls, or the Adjust photo mode on's gesture's, mapped to its tool's controls from the
/// drag as its steps before leave it.
enum Steps {
    Slider,
    Gesture(Drag),
}

/// A drag's edit as its steps leave it, applied to a copy of the open photo's, with what
/// its change, its binding and its marks are worked out from.
struct Stepper {
    /// The drag's tool.
    tool: String,
    steps: Steps,
    edit: Edit,
    held: Held,
    /// Whether its release has been applied: nothing after it is the drag's.
    released: bool,
    tools: Vec<&'static dyn ProcessingTool>,
    operations: &'static [&'static dyn Operation],
    image: ImageContext,
    live: ImageContext,
    base: Base,
    hidden: BTreeSet<&'static str>,
    /// The Adjust photo mode on, whose marks a placement carries, with its drag under way
    /// as the steps leave it.
    adjust: Option<AdjustOn>,
}

/// What a [`Stepper`] starts from: the open photo's edit, held coordinates, image
/// contexts, defaults and hidden tools, and the session's tools and operations.
struct Start<'a> {
    edit: &'a Edit,
    held: &'a Held,
    photo: Photo<'a>,
    hidden: &'a BTreeSet<&'static str>,
    adjust: Option<AdjustOn>,
}

impl Stepper {
    /// A drag of `tool`, its steps `steps`, from `start`, the open photo as the turn leaves
    /// it.
    fn new(tool: &str, steps: Steps, start: &Start) -> Self {
        Self {
            tool: tool.to_owned(),
            steps,
            edit: start.edit.clone(),
            held: start.held.clone(),
            released: false,
            tools: start.photo.tools.to_vec(),
            operations: start.photo.operations,
            image: start.photo.image.clone(),
            live: start.photo.live.clone(),
            base: start.photo.base.clone(),
            hidden: start.hidden.clone(),
            adjust: start.adjust.clone(),
        }
    }

    fn photo(&self) -> Photo<'_> {
        Photo {
            tools: &self.tools,
            operations: self.operations,
            image: &self.image,
            live: &self.live,
            base: &self.base,
        }
    }

    /// Applies `command` where it is a step of the drag, its release included: `None` where
    /// it is not, or the drag has been released; else whether its change applied.
    fn take(&mut self, command: &Command) -> Option<Result<(), EditError>> {
        if self.released {
            return None;
        }
        match self.steps {
            Steps::Slider => self.slid(command),
            Steps::Gesture(_) => self.dragged(command),
        }
    }

    /// [`Self::take`] for a slider's drag: a change of its tool's control or a `Step` of
    /// them, each of a `Step`'s commands on its own.
    fn slid(&mut self, command: &Command) -> Option<Result<(), EditError>> {
        let (sets, done) = steps(command, &self.tool)?;
        let tool = self.tool.clone();
        let applied = (sets.into_iter()).try_for_each(|(control, value)| {
            let setting = (tool.as_str(), control, value.clone());
            self.change(|edit, held, working| set_control(edit, held, working, setting))
        });
        self.released = done;
        Some(applied)
    }

    /// [`Self::take`] for the Adjust photo mode's drag: a `Gesture` of it, taken as the
    /// session takes it and refused where the session refuses it, a tool hidden among it.
    /// Its writes mapped from the drag as the steps before it leave it
    /// ([`photo_mode::dragged`]) and set as the session sets them, together where
    /// [`history::written_together`] says so; the drag and its marks' gesture then as the
    /// step leaves them.
    fn dragged(&mut self, command: &Command) -> Option<Result<(), EditError>> {
        let Command::PhotoMode(PhotoModeCommand::Gesture { gesture, done }) = command else {
            return None;
        };
        let (Steps::Gesture(drag), Some(on)) = (&self.steps, &self.adjust) else {
            return None;
        };
        if !on.adjust.takes(gesture) || !self.hidden.is_empty() {
            return None;
        }
        let mode = (on.id, on.adjust);
        let edits = (&self.edit, &*shown(&self.edit, &self.hidden));
        let mapped = photo_mode::dragged(mode, Some(drag), (*gesture, *done), edits, &self.photo());
        let (writes, drag) = mapped.ok()?;
        let sets = photo_mode::written(writes.as_ref());
        if let Some(on) = &mut self.adjust {
            on.under_way = drag.as_ref().map(Drag::under_way);
        }
        if let Some(drag) = drag {
            self.steps = Steps::Gesture(drag);
        }
        self.released = *done;
        let tool = self.tool.clone();
        let controls: Vec<&str> = sets.iter().map(|(control, _)| *control).collect();
        if history::written_together(&tool, &controls, &self.tools) {
            let values: Vec<(String, ControlValue)> = (sets.into_iter())
                .map(|(control, value)| (control.to_owned(), value))
                .collect();
            return Some(
                self.change(|edit, _, working| set_together(edit, working, (&tool, &values))),
            );
        }
        let applied = (sets.into_iter()).try_for_each(|(control, value)| {
            let setting = (tool.as_str(), control, value);
            self.change(|edit, held, working| set_control(edit, held, working, setting))
        });
        Some(applied)
    }

    /// `change` applied to the edit, with its held coordinates, clamped and those pruned as
    /// the session's own change is (decision 30).
    fn change(
        &mut self,
        change: impl FnOnce(&mut Edit, &mut Held, Working<'_>) -> Result<FellBack, EditError>,
    ) -> Result<(), EditError> {
        let before = self.edit.clone();
        let working: Working<'_> = (&self.tools, self.operations, &self.image, &self.base);
        let applied = change(&mut self.edit, &mut self.held, working)
            .and_then(|_| (self.edit).clamp(&before, &self.tools, &self.image, &self.base));
        self.held.prune(&self.edit);
        applied
    }

    /// The edit as the steps leave it, bound as the live frame plans it.
    fn bound(&self) -> Bound {
        Bound::of(&shown(&self.edit, &self.hidden), &self.photo())
    }

    /// The Adjust photo mode's marks of the edit as the steps leave it; none with none on.
    fn marks(&self) -> Vec<Mark> {
        let Some(on) = &self.adjust else {
            return Vec::new();
        };
        photo_mode::marks(
            &self.edit,
            &shown(&self.edit, &self.hidden),
            &self.photo(),
            on,
        )
    }
}

/// The controls `command` sets where it is a step of a drag of `tool`, a `SetControl` on it
/// or a `Step` of them alone, and whether it is the drag's release; `None` for any other
/// command.
fn steps<'a>(command: &'a Command, tool: &str) -> Option<(Vec<(&'a str, &'a ControlValue)>, bool)> {
    let set = |command: &'a Command| {
        let Command::SetControl {
            tool: on,
            control,
            value,
            done,
        } = command
        else {
            return None;
        };
        (on == tool).then_some(((control.as_str(), value), *done))
    };
    // A `Step`'s commands, or the command itself.
    let commands = if let Command::Step { commands, .. } = command {
        commands.as_slice()
    } else {
        std::slice::from_ref(command)
    };
    let sets: Vec<_> = commands.iter().map(set).collect::<Option<_>>()?;
    let done = sets.iter().any(|(_, done)| *done);
    (!sets.is_empty()).then(|| (sets.into_iter().map(|(set, _)| set).collect(), done))
}

/// The newest step a [`Reading`] placed: its number and its edit as bound, with its marks.
struct Newest {
    through: u64,
    bound: Bound,
    marks: Vec<Mark>,
}

/// A drag's reading of its waiting steps between a frame's chunks (decision 181): each
/// step applied to a copy of the edit and answered with its placement of the frame the
/// client was sent last, at once.
pub(super) struct Reading {
    inlet: Weak<Mutex<Inlet>>,
    outbox: Outbox,
    /// The frame the placements move.
    from: Arc<Shown>,
    step: Stepper,
    /// The view the session holds, a `View` of which the reading passes over: it moves
    /// nothing, as a turn's batch takes it ([`view::repeats`]).
    view: View,
    /// How many commands the session will have applied once it takes those read.
    through: u64,
    /// How many of the inbox's carried items it has looked at, which the thread takes only
    /// after the render.
    looked: usize,
    /// Whether something that is no step of the drag, nor a `View` of the view held,
    /// stopped it.
    stopped: bool,
    newest: Option<Newest>,
}

impl Reading {
    /// A reading of the inbox `inlet` for the drag `step` under way, the session holding
    /// `view` and having applied `through` commands, its placements of `from` sent through
    /// `outbox`.
    fn new(
        inlet: Weak<Mutex<Inlet>>,
        outbox: Outbox,
        from: Arc<Shown>,
        step: Stepper,
        view: View,
        through: u64,
    ) -> Self {
        Self {
            inlet,
            outbox,
            from,
            step,
            view,
            through,
            looked: 0,
            stopped: false,
            newest: None,
        }
    }

    /// Reads what has arrived: each step of the drag applied and placed, its placement sent,
    /// a `View` of the view held passed over, until anything else, which stops the reading,
    /// is kept for the next turn. Each is counted as the session will count it.
    fn read(&mut self) {
        if self.stopped {
            return;
        }
        let Some(inlet) = self.inlet.upgrade() else {
            self.stopped = true;
            return;
        };
        let mut inlet = match inlet.try_lock() {
            Ok(inlet) => inlet,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        loop {
            // What is carried already first, a command a zoomed round gave way to among it,
            // then what is still in the channel.
            if self.looked == inlet.carried.len() && !inlet.read_ahead() {
                return;
            }
            let item = &inlet.carried[self.looked];
            self.looked += 1;
            let Inbox::Command(at, command) = item else {
                self.stopped = true;
                return;
            };
            let started = Instant::now();
            self.through += 1;
            // A client sends the view again where the photo's extent changed, once per exact
            // frame of a drag that changes it: it moves nothing, and the next turn applies it.
            if view::repeats(self.view, command) {
                continue;
            }
            if !matches!(self.step.take(command), Some(Ok(()))) {
                self.stopped = true;
                return;
            }
            let bound = self.step.bound();
            let marks = self.step.marks();
            let from = self.from.bound(&self.step.photo());
            let moved = placement(&self.from, from, &bound, self.through, marks.clone());
            if let Some(moved) = moved {
                log(&moved, *at, started, true);
                self.outbox.send(Event::Moved(moved));
            }
            self.newest = Some(Newest {
                through: self.through,
                bound,
                marks,
            });
        }
    }
}

/// A turn's batch as a geometry drag's step (decision 181): the drag's tool, where every
/// command that moves anything is a step of one drag, a slider's or the Adjust photo mode's,
/// and when the last reached the session.
#[derive(Default)]
pub(super) struct BatchStep {
    /// The drag's tool, and whether its steps are a slider's, or else the Adjust photo
    /// mode's gesture's.
    tool: Option<(String, bool)>,
    /// When the last step reached the session.
    at: Option<Instant>,
    /// Whether a command that is no step of it came in.
    other: bool,
}

impl BatchStep {
    /// Takes in `command`, which reached the session at `at`, the gesture `under_way` on
    /// that tool before it and the Adjust photo mode `mode` on, by its tool's id; `still`
    /// for a command that moves nothing, as a `View` of the view held.
    pub(super) fn take(
        &mut self,
        command: &Command,
        under_way: Option<&str>,
        mode: Option<&'static str>,
        still: bool,
        at: Instant,
    ) {
        if still {
            return;
        }
        let Some(step) = drag_step(command, under_way, mode) else {
            self.other = true;
            return;
        };
        if self.tool.as_ref().is_some_and(|tool| *tool != step) {
            self.other = true;
        }
        self.tool = Some(step);
        self.at = Some(at);
    }

    /// The drag's tool, whether it is a slider's, and when its last step came, where the
    /// batch is a step of one drag alone.
    fn drag(self) -> Option<(String, bool, Instant)> {
        let ((tool, slider), at) = self.tool.zip(self.at).filter(|_| !self.other)?;
        Some((tool, slider, at))
    }
}

/// The tool whose drag `command` steps, and whether that is a slider's: a change of one of
/// its controls or a `Step` of them, its release once the gesture `under_way` is on its
/// tool, or the drag of the Adjust photo mode `mode` on.
fn drag_step(
    command: &Command,
    under_way: Option<&str>,
    mode: Option<&'static str>,
) -> Option<(String, bool)> {
    if let Command::PhotoMode(PhotoModeCommand::Gesture {
        gesture: PhotoGesture::Drag { .. },
        ..
    }) = command
    {
        return mode.map(|mode| (mode.to_owned(), false));
    }
    let last = if let Command::Step { commands, .. } = command {
        commands.last()?
    } else {
        command
    };
    let Command::SetControl { tool, .. } = last else {
        return None;
    };
    let (_, done) = steps(command, tool)?;
    // A completed change that ends no drag of its tool is a click, no step.
    (!done || under_way == Some(tool.as_str())).then(|| (tool.clone(), true))
}

/// `shared`, locked: a panic that poisoned it left nothing half done a later take minds.
pub(crate) fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The chunks of a frame in flight, reading `reading`'s waiting steps between them where a
/// geometry drag's is on its way.
pub(super) fn in_flight(reading: Option<&Arc<Mutex<Reading>>>) -> InFlight {
    match reading {
        Some(reading) => {
            let reading = Arc::clone(reading);
            InFlight::between(Box::new(move || {
                locked(&reading).read();
            }))
        }
        None => InFlight::default(),
    }
}

/// Whether the drag of `tool` moves its frames, so none is lowered (decision 181): with
/// the setting `on`, its last step changing only projective geometries, placed or not.
pub(super) fn moves_frames(on: bool, moving: &Moving, tool: &str) -> bool {
    on && moving.placing.as_deref() == Some(tool)
}

impl Engine {
    /// Sets whether geometry drags move the last frame, from the client: the next step of
    /// a drag takes it.
    pub(super) fn set_move_geometry_drags(&mut self, on: bool) {
        self.move_geometry_drags = on;
        if !on {
            self.moving.forget();
        }
        tracing::debug!(target: "settings", "engine.move_geometry_drags: {on}, from the client");
    }

    /// Where the batch `step` is a geometry drag's step, sends where the last frame the
    /// client was sent lies in its geometry, before the turn renders it, and returns the
    /// reading of the drag's steps that arrive meanwhile, a slider's drag or the Adjust
    /// photo mode's still under way (decision 181). A drag under way whose step changes
    /// only projective geometries moves its frames, placed or not, so it is never lowered.
    /// Nothing with the setting off.
    pub(super) fn place_step(&mut self, step: BatchStep) -> Option<Arc<Mutex<Reading>>> {
        let open = self.open.as_ref()?;
        let under_way = (open.gesture.as_ref()).map(|gesture| gesture.tool.as_str());
        if under_way.is_none() {
            self.moving.placing = None;
        }
        if !self.move_geometry_drags {
            return None;
        }
        let (tool, slider, at) = step.drag()?;
        let sent = self.moving.sent.clone()?;
        let started = Instant::now();
        let live = open.live_image();
        let photo = Photo::of(&self.tools, self.operations, open, &live);
        let shown = open.shown();
        let to = Bound::of(&shown, &photo);
        let change = projective(sent.bound(&photo), &to);
        // Its frames move, whether or not the corners place it.
        self.moving.placing = (change.is_some() && under_way.is_some()).then(|| tool.clone());
        let adjust = self.adjust_now();
        let marks = (adjust.as_ref())
            .map(|on| photo_mode::marks(&open.edit, &shown, &photo, on))
            .unwrap_or_default();
        let moved = change?.place(&sent, self.applied, marks)?;
        log(&moved, at, started, false);
        self.jobs.outbox.send(Event::Moved(moved));
        // A drag under way has its next steps read between the chunks: a slider's, or the
        // Adjust photo mode's from its drag as the turn leaves it.
        if under_way != Some(tool.as_str()) {
            return None;
        }
        let steps = if slider {
            Steps::Slider
        } else {
            Steps::Gesture(self.adjust_drag()?.clone())
        };
        let start = Start {
            edit: &open.edit,
            held: &open.held,
            photo,
            hidden: &open.hidden,
            adjust,
        };
        let step = Stepper::new(&tool, steps, &start);
        let reading = Reading::new(
            self.moving.inlet.clone(),
            self.jobs.outbox.clone(),
            Arc::clone(&sent),
            step,
            self.view.zoom,
            self.applied,
        );
        Some(Arc::new(Mutex::new(reading)))
    }

    /// Keeps `frame`, the live frame rendered, for the placements of a geometry drag's
    /// steps once it is sent, and places it at the newest step `reading` took while it
    /// rendered, where that is newer than the frame (`Frame::moved`, decision 181).
    pub(super) fn frame_made(&mut self, frame: &mut Frame, reading: Option<Arc<Mutex<Reading>>>) {
        let Some(open) = self.open.as_ref().filter(|_| self.move_geometry_drags) else {
            return;
        };
        let live = open.live_image();
        let made = Arc::new(Shown::of(frame, open.shown().into_owned(), live.clone()));
        let newest = reading.and_then(|reading| locked(&reading).newest.take());
        if let Some(newest) = newest.filter(|newest| newest.through > frame.through) {
            let photo = Photo::of(&self.tools, self.operations, open, &live);
            let from = made.bound(&photo);
            frame.moved = placement(&made, from, &newest.bound, newest.through, newest.marks);
        }
        self.moving.made = Some(made);
    }
}

/// The perf domain's line for `moved`, the placement of a step whose command reached the
/// session at `at`, worked out from `started`, between a frame's chunks or at a turn's
/// start: its latency from the command to its publication, and its own work.
fn log(moved: &Moved, at: Instant, started: Instant, between: bool) {
    tracing::debug!(
        target: "perf",
        "placement of frame {} at step {} in {:.2} ms, latency {:.2} ms, {}",
        moved.frame,
        moved.through,
        started.elapsed().as_secs_f64() * 1e3,
        at.elapsed().as_secs_f64() * 1e3,
        if between { "between chunks" } else { "at the turn" }
    );
}

#[cfg(test)]
mod tests;
