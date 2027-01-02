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

//! The blend of a slow control drag's frames in the Viewer (decision 177; `docs/gui.md`,
//! The Viewer's states).
//!
//! A drag's new frame is drawn at full strength, and the frame before it over it, its alpha
//! falling linearly from 1 to 0 over the time since that frame arrived, at most
//! [`LONGEST`]; the frame that settles the drag blends in the same way. Only those blend,
//! over a step's frame: a drag's first step but for the case below, an ordinary edit, a
//! frame whose place moves, a resize, a re-render with nothing new in it, a frame pending
//! on an operation's setup and the exact one after it (decision 179), a failed render and
//! another photo are cuts, and so are two frames less than [`SLOWER`] display frames
//! apart. A frame arriving during a blend starts a new one from the frame before it, the
//! outgoing frame of the one under way dropped. With the system's reduce-motion preference
//! on ([`apertrust_display::reduce_motion`]), or the theme's motion at zero (egui's
//! `animation_time`), as for the opening fade ([`crate::fade`]), every frame is a cut.
//!
//! What a frame is to the blend comes from what the app sent ([`Sent`]): each edit
//! command's kind by its number, a frame taking the kind of the run of them its `through`
//! lies in. The frame fading out is drawn from the Viewer's own copy of it
//! ([`viewport::Held`]), made as a step's frame is first drawn, so up to two copies are
//! kept while a drag blends. Outside a drag none is, but after a release that brings no
//! frame, at the last step's value: that step's copy stays until the next frame, and the
//! next drag's first step then blends over it, the frame already on screen. The app
//! repaints only while a blend runs.
//!
//! During a geometry drag the frames are moved by the session's placements (decision 181):
//! each is drawn through the matrix of its own placement to the newest step, so an exact
//! frame lands lined up with the moved one it blends over, whatever extent its step has.
//! The outgoing copy's matrix ([`Lie`]) is the older frame's placement for the step the new
//! frame is for, which the session no longer sends once the new frame is out, and each later
//! placement of the new frame moves the copy by the homography between the new frame's two
//! places, the two frames being images of one plane. Where the Viewer holds no placement of
//! the older frame for that step, the blend is a cut.

use std::collections::VecDeque;
use std::time::Duration;

use apertrust_engine::session::{Command, Frame};
use apertrust_engine::view::{FramePlace, Moved, Placement};
use eframe::egui;
use eframe::wgpu;

use crate::moved::Lie;
use crate::viewport::{self, Held};

/// The longest a frame takes to blend in, however long the frame before it stayed.
pub const LONGEST: Duration = Duration::from_millis(100);

/// How many display frames after the frame before it a new frame must come to blend in:
/// a fast tool's frames, a display frame apart give or take its jitter, stay cuts.
pub const SLOWER: f64 = 1.5;

/// What a frame is to the blend, by the latest edit it includes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A control drag's step: `SetControl { done: false }`, or a `Step` of them alone.
    Step,
    /// What ends the drag on its tool: the release, `SetControl { done: true }`, or its
    /// `CancelGesture`.
    Settle,
    /// Anything else, or nothing new: a cut.
    Other,
}

/// The kinds of the edit commands sent that a frame has not yet wholly included, each
/// run of one kind by its first and last number, and the tool a control drag is under way
/// on.
#[derive(Debug, Default)]
pub struct Sent {
    drag: Option<String>,
    runs: VecDeque<Run>,
}

/// A run of edits of one kind, numbered `first` to `last`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    first: u64,
    last: u64,
    kind: Kind,
}

impl Sent {
    /// The kind of `command`, about to be sent, following the drag it starts, continues
    /// or ends: none for a command that is no edit and leaves a drag under way, as the
    /// session's gesture does ([`Command::CancelGesture`]).
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each command classified by name (decision 119)"
    )]
    pub fn sending(&mut self, command: &Command) -> Option<Kind> {
        // The tool a gesture's change is on.
        fn dragged(command: &Command) -> Option<&String> {
            let Command::SetControl {
                tool, done: false, ..
            } = command
            else {
                return None;
            };
            Some(tool)
        }
        let on_drag = |tool: &str| self.drag.as_deref() == Some(tool);
        let kind = match command {
            Command::SetControl {
                tool, done: false, ..
            } => {
                self.drag = Some(tool.clone());
                return Some(Kind::Step);
            }
            Command::Step { commands, .. }
                if !commands.is_empty() && commands.iter().all(|c| dragged(c).is_some()) =>
            {
                self.drag = commands.first().and_then(dragged).cloned();
                return Some(Kind::Step);
            }
            Command::SetControl {
                tool, done: true, ..
            }
            | Command::CancelGesture { tool }
                if on_drag(tool) =>
            {
                Kind::Settle
            }
            // A cancel naming another tool leaves the drag under way, and changes nothing.
            Command::CancelGesture { .. } => return None,
            Command::SetControl { .. }
            | Command::Step { .. }
            | Command::Open(_)
            | Command::Close
            | Command::SetControls { .. }
            | Command::Compute { .. }
            | Command::ResetControl { .. }
            | Command::ResetTool { .. }
            | Command::SetTool { .. }
            | Command::Enable { .. }
            | Command::Keep { .. }
            | Command::ApplyPreset { .. }
            | Command::Set { .. }
            | Command::Reset
            | Command::Undo
            | Command::Redo
            | Command::GoTo { .. }
            | Command::Compress { .. }
            | Command::Truncate { .. }
            | Command::DiscardHistory
            | Command::ApplyStyle { .. }
            | Command::ApplyEdit { .. }
            | Command::ClearStyle { .. }
            | Command::UndoBatch { .. }
            | Command::Hide { .. }
            | Command::ShowView(_)
            | Command::WarpInterpolator(_)
            | Command::PhotoMode(_)
            | Command::AutoAdjust { .. } => Kind::Other,
            // No edit, and no frame of their own: the drag goes on.
            Command::Resize { .. }
            | Command::View(_)
            | Command::Rate { .. }
            | Command::SetMetadata { .. }
            | Command::RenameCopy { .. }
            | Command::RetrySave
            | Command::FreeMemory
            | Command::Scopes(_)
            | Command::Readouts(_)
            | Command::LowerSlowDrags(_)
            | Command::MoveGeometryDrags(_)
            | Command::ToneMapper(_)
            | Command::CancelJob { .. }
            | Command::RetryJob { .. }
            | Command::Export { .. }
            | Command::PreviewExport { .. }
            | Command::Summarise { .. }
            | Command::TextChoices { .. }
            | Command::DownloadUpdate { .. }
            | Command::Library(_)
            | Command::Selection(_)
            | Command::Cache(_)
            | Command::Test(_) => return None,
        };
        self.drag = None;
        Some(kind)
    }

    /// Records the command of `kind`, as [`Sent::sending`] gave it, sent as `number`.
    pub fn sent(&mut self, number: u64, kind: Option<Kind>) {
        let Some(kind) = kind else {
            return;
        };
        match self.runs.back_mut() {
            Some(run) if run.kind == kind => run.last = number,
            _ => self.runs.push_back(Run {
                first: number,
                last: number,
                kind,
            }),
        }
    }

    /// The kind of a frame including the commands `through`: the kind of the run
    /// `through` lies in, else [`Kind::Other`], as for a command the app sent past
    /// [`Sent::sent`]. Each run it includes whole is forgotten.
    pub fn included(&mut self, through: u64) -> Kind {
        while self.runs.front().is_some_and(|run| run.last < through) {
            self.runs.pop_front();
        }
        let Some(run) = self.runs.front().copied() else {
            return Kind::Other;
        };
        if run.first > through {
            return Kind::Other;
        }
        if run.last == through {
            self.runs.pop_front();
        }
        run.kind
    }
}

/// How long a new frame of `kind` blends in over the frame before it, which arrived
/// `interval` seconds before it, at `display` seconds a display frame, where both lie
/// in the `same` place: none, a cut, for anything but a drag's step or its settle, a frame
/// elsewhere, or one less than [`SLOWER`] display frames after the one before; else the
/// interval, at most [`LONGEST`].
pub fn length(kind: Kind, interval: f64, display: f64, same: bool) -> Option<f64> {
    let blends = match kind {
        Kind::Step | Kind::Settle => true,
        Kind::Other => false,
    };
    let slow = interval > SLOWER * display;
    (blends && same && slow).then(|| interval.min(LONGEST.as_secs_f64()))
}

/// The alpha of the frame fading out `elapsed` seconds into a blend of `length`, falling
/// linearly from 1: none once it ends.
pub fn alpha(elapsed: f64, length: f64) -> Option<f32> {
    let t = elapsed / length;
    (t < 1.0).then(|| (1.0 - t.max(0.0)) as f32)
}

/// Where a frame is drawn, and what of the photo it holds: a frame blends only where it
/// is the open photo's, in the same photo area and view as the frame before it, of the
/// same extent and origin, and neither has an overview, nor is pending on an operation's
/// setup (decision 179) where the other is not. Its scale may differ, as a lowered
/// drag's. A frame pending on a setup is never copied, so nothing blends from it either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    open: u64,
    area: egui::Rect,
    placement: Placement,
    extent: [u32; 2],
    origin: [u32; 2],
    overview: bool,
    setup_pending: bool,
}

impl Place {
    /// The place of `frame` of the open photo numbered `open`, drawn in the photo area
    /// `area` in the view `placement` shows.
    pub fn of(open: u64, area: egui::Rect, placement: Placement, frame: &Frame) -> Place {
        Place {
            open,
            area,
            placement,
            extent: frame.place.extent,
            origin: frame.place.origin,
            overview: frame.overview.is_some(),
            setup_pending: frame.setup_pending,
        }
    }

    /// Whether a frame here may blend in over one at `before`.
    fn blends_over(&self, before: &Place) -> bool {
        self == before && !self.overview
    }

    /// Whether a frame here may blend in over one at `before`, both drawn through the
    /// placements of a geometry drag (decision 181): the photo area, the view and the extent
    /// follow the step, which the frames' matrices take into account, so only what they do
    /// not say has to agree.
    fn moves_with(&self, before: &Place) -> bool {
        self.open == before.open
            && !self.overview
            && !before.overview
            && self.origin == before.origin
            && self.setup_pending == before.setup_pending
    }
}

/// The frame the Viewer drew last, as it arrived: what the next frame replaces, and its
/// copy where it is a step's, which that frame may fade out from.
struct Shown {
    buffer: wgpu::Buffer,
    copy: Option<Held>,
    size: [u32; 2],
    frame: FramePlace,
    through: u64,
    place: Place,
    /// Where its pixels lie at the newest step it is placed for, else at its own.
    lie: Option<Lie>,
    /// Whether the session placed it for a step, so it is drawn through `lie`.
    placed: bool,
    /// When it was first drawn, in egui's time, seconds.
    arrived: f64,
}

/// The frame fading out over the one shown.
struct Fading {
    held: Held,
    size: [u32; 2],
    frame: FramePlace,
    /// Where its pixels lie at the newest step the frame over it is placed for, which it is
    /// drawn through; none where no geometry drag moves the frames, and it is drawn at its
    /// own place.
    lie: Option<Lie>,
    /// When the blend began, in egui's time, and how long it lasts, seconds.
    from: f64,
    length: f64,
}

/// The frame fading out as it is drawn now: its copy, its size, where it lies in the
/// photo, and its alpha.
pub struct Outgoing<'a> {
    pub held: &'a Held,
    pub size: [u32; 2],
    pub frame: &'a FramePlace,
    pub lie: Option<&'a Lie>,
    pub alpha: f32,
}

/// The blend's state: the edits sent, the frame drawn last, and the frame fading out
/// over it while a blend runs.
#[derive(Default)]
pub struct Blend {
    pub sent: Sent,
    /// Where the newest step of a geometry drag placed the frame before the one shown, as the
    /// session last gave it (`Mirror::replaced`), which the Viewer sets before each
    /// [`Blend::show`]: the window may not have drawn the frame before at that placement.
    pub replaced: Option<Moved>,
    shown: Option<Shown>,
    fading: Option<Fading>,
}

impl Blend {
    /// `frame` is drawn at `place` at `now`, in egui's time, at `display` seconds a
    /// display frame: a new frame begins a blend over the one shown before it where that
    /// has a copy, [`length`] gives one and motion is on, the theme's `animation_time`
    /// above zero and the system's reduce motion off, `reduce_motion` read only for a
    /// step's or a settle's frame; else it is a cut, ending any blend. A new step's frame
    /// is copied, with motion on, into the buffer a blend before it let go where it has
    /// one. A frame drawn again whose place moved ends the blend too.
    pub fn show(
        &mut self,
        frame: &Frame,
        place: Place,
        now: f64,
        display: f64,
        animation_time: f32,
        reduce_motion: impl FnOnce() -> bool,
    ) {
        if let Some(shown) = &mut self.shown
            && shown.buffer == frame.buffer
            && shown.through == frame.through
        {
            // A placement of the frame for a later step carries the outgoing copy along, or
            // cuts where it cannot.
            if let Some(moved) = &frame.moved
                && shown.lie.is_none_or(|lie| lie.step != moved.through)
            {
                let to = Lie::of(frame);
                let carried = match (&self.fading, &shown.lie, &to) {
                    (Some(fading), Some(from), Some(to)) => {
                        (fading.lie.as_ref()).and_then(|out| out.carried(from, to))
                    }
                    _ => None,
                };
                match (&mut self.fading, carried) {
                    (Some(fading), Some(lie)) => fading.lie = Some(lie),
                    _ => self.fading = None,
                }
                shown.lie = to;
                shown.placed = true;
            }
            if shown.place != place {
                let moves = shown.placed && place.moves_with(&shown.place);
                shown.place = place;
                if !moves {
                    self.fading = None;
                }
            }
            return;
        }
        let kind = self.sent.included(frame.through);
        let motion = match kind {
            Kind::Step | Kind::Settle => animation_time > 0.0 && !reduce_motion(),
            Kind::Other => false,
        };
        let mut spare = self.fading.take().map(|fading| fading.held);
        let incoming = Lie::of(frame);
        let placed = frame.moved.is_some();
        if let Some(before) = self.shown.take() {
            // The session wrote this frame where the one before it was: nothing to fade.
            let apart = before.buffer != frame.buffer;
            // The frame before at the newest placement the session gave it, which the
            // mirror kept, else the one a window frame drew it at.
            let told = (self.replaced.as_ref())
                .filter(|moved| moved.frame == before.through)
                .and_then(|moved| Lie::placed(moved, before.size));
            let lie = told.or(before.lie.filter(|_| before.placed));
            // During a geometry drag the frames are moved, and blend only through matrices
            // for the same step; else as where no placement is in play.
            let (same, lie) = if placed || lie.is_some() {
                let lie = (lie.zip(incoming.as_ref())).filter(|(out, new)| out.step == new.step);
                let same = apart && lie.is_some() && place.moves_with(&before.place);
                (same, lie.map(|(out, _)| out))
            } else {
                (apart && place.blends_over(&before.place), None)
            };
            let length = length(kind, now - before.arrived, display, same).filter(|_| motion);
            // Only a copy made: one still to make, its encoder dropped unsubmitted, would
            // be made from a buffer the session may have written since. That is a cut.
            match (before.copy, length) {
                (Some(held), Some(length)) if held.made() => {
                    self.fading = Some(Fading {
                        held,
                        size: before.size,
                        frame: before.frame,
                        lie,
                        from: now,
                        length,
                    });
                }
                (copy, _) => spare = spare.or(copy),
            }
        }
        let size = [frame.width, frame.height];
        // Copied as it is first drawn: the session writes its buffer again only after
        // publishing the next frame, which had not been at this window frame's drain, and
        // the window holds the submit gate from the drain through the copy's submission.
        let copied = motion && kind == Kind::Step && !place.overview && !place.setup_pending;
        let copy = copied.then(|| Held::of(&frame.buffer, size, spare));
        self.shown = Some(Shown {
            buffer: frame.buffer.clone(),
            copy,
            size,
            frame: frame.place,
            through: frame.through,
            place,
            lie: incoming,
            placed,
            arrived: now,
        });
    }

    /// [`Blend::show`] of `frame` drawn at `place` in `ui`, by egui's clock, display frame
    /// and motion, or a cut where a failed render is said over it (`failed`); asks for the
    /// next frame while a blend runs.
    pub fn follow(
        &mut self,
        ui: &egui::Ui,
        frame: &Frame,
        place: Place,
        failed: bool,
        reduce_motion: impl FnOnce() -> bool,
    ) {
        let (now, display) = ui.input(|input| (input.time, f64::from(input.predicted_dt)));
        if failed {
            self.forget();
        } else {
            let motion = ui.ctx().global_style().animation_time;
            self.show(frame, place, now, display, motion, reduce_motion);
        }
        if self.runs(now) {
            ui.ctx().request_repaint();
        }
    }

    /// Ends the blend at `now` once it is over; whether it still runs, the app then
    /// repainting.
    pub fn runs(&mut self, now: f64) -> bool {
        let over = (self.fading.as_ref()).is_some_and(|f| alpha(now - f.from, f.length).is_none());
        if over {
            self.fading = None;
        }
        self.fading.is_some()
    }

    /// The frame fading out at `now`, while a blend runs.
    pub fn outgoing(&self, now: f64) -> Option<Outgoing<'_>> {
        let fading = self.fading.as_ref()?;
        Some(Outgoing {
            held: &fading.held,
            size: fading.size,
            frame: &fading.frame,
            lie: fading.lie.as_ref(),
            alpha: alpha(now - fading.from, fading.length)?,
        })
    }

    /// No frame is drawn, or a failed render is said over it: a cut, the frame shown
    /// forgotten with any blend.
    pub fn forget(&mut self) {
        self.shown = None;
        self.fading = None;
    }

    /// Draws the frame fading out at `now`, if any, over the frame drawn in the photo
    /// area `area` with `painter`, as the view `placement` shows it, clipping marked as
    /// `clipping` has it; and makes the copy of the frame drawn, if it is still to make.
    pub fn paint(
        &self,
        painter: &egui::Painter,
        area: egui::Rect,
        placement: &Placement,
        clipping: viewport::Clipping,
        now: f64,
    ) {
        if let Some(copy) = self.shown.as_ref().and_then(|shown| shown.copy.as_ref()) {
            viewport::keep(painter, area, copy);
        }
        let Some(out) = self.outgoing(now) else {
            return;
        };
        // Through its matrix where a geometry drag moves the frames, else at its own place.
        let shown = match out.lie {
            Some(lie) => lie.shown(placement),
            None => Some(viewport::frame_shown(out.frame, placement)),
        };
        let Some(shown) = shown else {
            return;
        };
        viewport::paint_held(
            painter, area, out.held, out.size, shown, clipping, out.alpha,
        );
    }
}

#[cfg(test)]
mod tests;
