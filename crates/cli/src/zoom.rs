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

//! `preview --zoom`: the zoomed view (decision 99) through an in-process session, as the
//! app sends it: a `Resize` to the bounds, then a `View`. It times entering the zoom, pans
//! (`--pans`), each inside the rendered region's margin rendering nothing, a pinch's steps
//! of the zoom (`--pinch`), each rendering the detail at its scale, and an exposure drag
//! there, the detail's frame first and the fitted frame after it, each timed apart, or
//! where a change would rerun a whole-image round the fitted frame alone, the detail
//! pending until the drag's end, whose round's tiles, each in chunks of its own, and
//! detail are timed, or with `--change` a drag of a tool's number control, its release
//! timed too. A change that reruns a round outside a drag brings an interim frame first,
//! its exact frame after it, each timed from the command (decision 99); with
//! `--pan-after` a pan one view across follows each at once, timed to its exact frame.
//! `--idle` then sends nothing for a while, so a round run area by area can finish its
//! rest. It writes the zoomed frame with `--png`, never a pending one, its detail's or an
//! operation's setup's (decision 179). The photo is opened through a link in a folder of
//! its own, so its edit is never written beside it.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use apertrust_engine::session::{
    Command, Event, Frame, Session, SessionError, Values, View, ViewScale,
};
use apertrust_engine::settings as engine;
use apertrust_engine::sidecar;
use apertrust_export::{Format, png};
use apertrust_plugin::ImageContext;
use apertrust_tools::{ControlValue, check};

use crate::preview::{EXPOSURE, write_file};
use crate::{OPERATIONS, TOOLS, beside, drag, notes};

/// What `preview --zoom` runs.
pub(crate) struct Options {
    /// The viewport's bounds, as `Command::Resize` gives them.
    pub bounds: (u32, u32),
    /// The zoom, 1 being 100%.
    pub factor: f32,
    /// The point shown at the bounds' centre, in the photo's coordinates.
    pub centre: [f32; 2],
    /// The Exposure tool's Exposure to start from; the saved edit's when `None`.
    pub exposure: Option<f32>,
    /// The pans to time once zoomed, each a tenth of the view across.
    pub pans: u32,
    /// The steps of 2% to time after the pans, as a pinch sends them.
    pub pinch: u32,
    /// The exposure changes to time once zoomed, or the drag's steps before its release.
    pub changes: u32,
    /// A drag of a tool's number control to time in place of the exposure changes.
    pub drag: Option<Drag>,
    /// Whether each change is sent done, as a slider's release, each running the
    /// detail's rounds, rather than as a drag's steps.
    pub done: bool,
    /// Whether a pan one view across follows each done change's exact frame at once.
    pub pan_after: bool,
    /// How long to send nothing after the changes, for the work of idle turns.
    pub idle: Duration,
    /// The tool to turn off and on again `toggles` times after the changes.
    pub toggle: Option<String>,
    pub toggles: u32,
    /// Where to write the zoomed frame, as export writes a PNG.
    pub png: Option<PathBuf>,
}

impl Options {
    /// The options `args` give, with `--zoom`; an error where `--change` names no number
    /// control of a tool, or a value it refuses.
    pub(crate) fn of(args: crate::preview::Args) -> Result<Options> {
        let drag = match args.drag.as_slice() {
            [] => None,
            [change] => {
                Some(Drag::of(change).with_context(|| format!("--change {}", change.target))?)
            }
            _ => bail!("--change: one with --zoom"),
        };
        Ok(Options {
            bounds: (args.width, args.height),
            factor: args.zoom.expect("--zoom"),
            centre: args.at.unwrap_or([0.5, 0.5]),
            exposure: args.exposure,
            pans: args.pans,
            pinch: args.pinch,
            changes: args.changes,
            drag,
            done: args.done,
            pan_after: args.pan_after,
            idle: Duration::try_from_secs_f64(args.idle).context("--idle: seconds, 0 or more")?,
            toggle: args.toggle,
            toggles: args.toggles,
            png: args.png,
        })
    }
}

/// `--change`'s drag with `--zoom`: a tool's number control, as the app's slider drags it:
/// the tool that owns the parameter it was read as, and the one number control whose change
/// moves it ([`check::drivers`]), whatever the control's id. FROM and TO are the control's
/// values, as the slider shows them, not the parameter's: Rotate and Perspective's Rotation
/// is the parameter's negation.
pub(crate) struct Drag {
    tool: String,
    control: String,
    change: drag::Change,
}

impl Drag {
    fn of(change: &drag::Change) -> Result<Drag> {
        let drag::Target::Param { operation, param } = change.target;
        let id = operation.manifest().id;
        let tool = (TOOLS.iter())
            .find(|tool| {
                (tool.owns().iter()).any(|owned| owned.operation == id && owned.param == param)
            })
            .with_context(|| format!("{id}.{param}: no tool owns it"))?;
        // A photo's own facts are unknown here; the bindings' parameters do not depend on them.
        let image = ImageContext::full(6000, 4000);
        let drivers = check::drivers(*tool, OPERATIONS, &image, id, param);
        let tool = tool.definition();
        let control = match drivers.as_slice() {
            [control] => *control,
            [] => bail!(
                "{id}.{param}: no number control of {} sets it",
                tool.tool.id
            ),
            several => bail!(
                "{id}.{param}: {} controls of {} set it ({})",
                several.len(),
                tool.tool.id,
                several
                    .iter()
                    .map(|control| control.id)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        for value in [change.from, change.to] {
            control.check(&ControlValue::Number(value))?;
        }
        // Steps that change nothing answer with no frame to time.
        if change.from == change.to {
            bail!("FROM and TO are the same");
        }
        Ok(Drag {
            tool: tool.tool.id.to_owned(),
            control: control.id.to_owned(),
            change: change.clone(),
        })
    }
}

/// Where the frames that answer a command must render, as the view says.
#[derive(Clone, Copy)]
enum Zoomed {
    /// The scale the detail renders at, worked out once from the fitted extent, `None`
    /// where the view stays at Fit: for a command that leaves the extent as it is.
    At(Option<f64>),
    /// Worked out from each frame's own extent, as a geometry drag moves it, so a drag that
    /// crosses Fit expects the fitted frame, or the detail, from where it does.
    Of { bounds: (u32, u32), view: View },
}

impl Zoomed {
    /// The scale `frame` must render at where it answers a zoomed view: `None` where the
    /// view stays at Fit.
    fn render(self, frame: &Frame) -> Option<f64> {
        match self {
            Zoomed::At(render) => render,
            Zoomed::Of { bounds, view } => render_at(frame.place.extent, bounds, &view),
        }
    }
}

/// The scale the detail renders `view` of the photo whose output image is `extent` at,
/// `None` where the view stays at Fit.
fn render_at(extent: [u32; 2], bounds: (u32, u32), view: &View) -> Option<f64> {
    apertrust_engine::view::zoomed(extent, bounds, view).map(|zoomed| zoomed.render)
}

impl From<Option<f64>> for Zoomed {
    fn from(render: Option<f64>) -> Zoomed {
        Zoomed::At(render)
    }
}

/// The session, as this harness drives it.
struct Client {
    session: Session,
    wakes: mpsc::Receiver<()>,
    /// The latest frame, and when it arrived.
    frame: Option<(Frame, Instant)>,
    /// Every frame since this was last emptied, in order, and when each arrived.
    frames: Vec<(Frame, Instant)>,
    /// The Exposure tool's Exposure as the session last reported it.
    exposure: Option<f32>,
    /// The dragged control, `tool` and `control`, and its value as the session last
    /// reported it.
    dragged: Option<(String, String, Option<f32>)>,
    /// Whether each tool renders, as the session last reported it.
    enabled: std::collections::HashMap<String, bool>,
    opened: bool,
    /// Whether the photo opened for viewing only: a newer Apertrust wrote its edit, and
    /// the session refuses every change.
    view_only: bool,
    /// The commands the latest view fact includes.
    viewed: u64,
    /// The last command a frame or the values include ([`beside::told`]).
    told: u64,
    /// The raw the run was asked for, which its notes name.
    file: PathBuf,
    /// The notes said on stderr (decision 171), each once however many values report it.
    warned: notes::Warned,
}

impl Client {
    /// Takes what has arrived, waiting at most `timeout` for the first.
    fn pump(&mut self, timeout: Duration) -> Result<()> {
        let _ = self.wakes.recv_timeout(timeout);
        for event in self.session.events() {
            self.told = self.told.max(beside::told(&event));
            match event {
                Event::Opened(photo) => {
                    self.opened = true;
                    self.view_only = photo.view_only.is_some();
                }
                Event::View(state) => self.viewed = state.through,
                Event::Frame(frame) => {
                    let at = Instant::now();
                    self.frames.push((frame.clone(), at));
                    self.frame = Some((frame, at));
                }
                Event::Values(values) => {
                    self.warned
                        .warn(&mut std::io::stderr(), &self.file, values.notes());
                    for tool in &values.tools {
                        self.enabled.insert(tool.tool.to_string(), tool.enabled);
                    }
                    if let Some(ev) = number(&values, EXPOSURE.0, EXPOSURE.1) {
                        self.exposure = Some(ev);
                    }
                    if let Some((tool, name, value)) = &mut self.dragged
                        && let Some(current) = number(&values, tool, name)
                    {
                        *value = Some(current);
                    }
                }
                Event::Failed(SessionError::Stopped) => bail!("the engine stopped"),
                Event::Failed(error) => bail!("{error}"),
                _ => {}
            }
        }
        Ok(())
    }

    /// The frame shown once the command numbered `sent` is applied, waiting two minutes at
    /// most: the one that includes it, or the latest where its turn published none.
    fn frame(&mut self, sent: u64) -> Result<(Frame, Instant)> {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some((frame, at)) = &self.frame
                && self.opened
                && (frame.through >= sent || self.told >= sent)
            {
                return Ok((frame.clone(), *at));
            }
            if Instant::now() > deadline {
                bail!("no frame within two minutes");
            }
            self.pump(Duration::from_millis(50))?;
        }
    }

    /// The exact frame that follows an interim answering the command numbered `sent`
    /// (decision 99), among those arrived since [`Self::frames`] was last emptied, waiting
    /// two minutes at most: the first that includes it and is not pending.
    fn exact(&mut self, sent: u64) -> Result<Frame> {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some((frame, _)) = (self.frames.iter())
                .find(|(frame, _)| frame.through >= sent && !frame.detail_pending)
            {
                return Ok(frame.clone());
            }
            if Instant::now() > deadline {
                bail!("no exact frame after the interim within two minutes");
            }
            self.pump(Duration::from_millis(50))?;
        }
    }

    /// [`Self::frame`], past a pending frame: the one that is not, as a headless client
    /// that keeps a view's frame waits for it, whether its detail (decision 99) or an
    /// operation's setup (decision 179) was pending.
    fn settled(&mut self, sent: u64) -> Result<(Frame, Instant)> {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let (frame, at) = self.frame(sent)?;
            if !frame.detail_pending && !frame.setup_pending {
                return Ok((frame, at));
            }
            if Instant::now() > deadline {
                bail!(
                    "no frame that is not pending within two minutes: {}",
                    pending(&frame)
                );
            }
            self.pump(Duration::from_millis(50))?;
        }
    }

    /// [`Self::answered`] for a command that renders: an error where its turn published no
    /// frame.
    fn answers(&mut self, sent: u64, zoomed: impl Into<Zoomed>) -> Result<(Frame, Option<Frame>)> {
        self.answered(sent, zoomed)?
            .context("no frame: the command left the photo as shown")
    }

    /// The frames that answer the command numbered `sent`, among those arrived since
    /// [`Self::frames`] was last emptied, waiting two minutes at most: the first to include
    /// it, and zoomed, the detail rendering at the scale `zoomed` gives for that frame,
    /// where that one is the detail's alone, the fitted frame that follows it, its
    /// overview; none follows a fitted frame standing in for a pending detail (decision
    /// 99). `None` where its turn told its values and published no frame, its plan the one
    /// shown, as a tool turned on at its defaults may leave it. An error where the frame
    /// stayed at Fit, the detail unable to render the edit, which no later frame changes.
    fn answered(
        &mut self,
        sent: u64,
        zoomed: impl Into<Zoomed>,
    ) -> Result<Option<(Frame, Option<Frame>)>> {
        let zoomed = zoomed.into();
        let deadline = Instant::now() + Duration::from_secs(120);
        // Whether the values that include `sent` came with no frame after the last look:
        // a turn's frame follows its values, so one more look takes it in where its events
        // were still arriving.
        let mut unanswered = false;
        loop {
            let mut answering = (self.frames.iter()).filter(|(frame, _)| frame.through >= sent);
            if let Some((first, _)) = answering.next() {
                let render = zoomed.render(first);
                if render.is_some_and(|render| render != first.place.scale) && !first.detail_pending
                {
                    bail!(
                        "the frame stayed at Fit: the zoomed view cannot render the edit (-d pipe says why)"
                    );
                }
                if render.is_none() || first.overview.is_some() || first.detail_pending {
                    return Ok(Some((first.clone(), None)));
                }
                if let Some((fitted, _)) = answering.find(|(frame, _)| frame.overview.is_some()) {
                    return Ok(Some((first.clone(), Some(fitted.clone()))));
                }
            } else if unanswered {
                return Ok(None);
            } else {
                unanswered = self.told >= sent;
            }
            if Instant::now() > deadline {
                bail!("no frame within two minutes");
            }
            self.pump(Duration::from_millis(50))?;
        }
    }

    /// Waits for the view fact that includes the command numbered `sent`, two minutes at
    /// most.
    fn view(&mut self, sent: u64) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(120);
        while self.viewed < sent {
            if Instant::now() > deadline {
                bail!("no view within two minutes");
            }
            self.pump(Duration::from_millis(50))?;
        }
        Ok(())
    }

    /// The Exposure tool's Exposure set to `ev`, as a drag sends it.
    /// Turns `tool` on or off, as its rocker does.
    fn enable(&self, tool: &str, on: bool) -> u64 {
        self.session.send(Command::Enable {
            tool: tool.to_owned(),
            on,
        })
    }

    /// A tool's number control set to `value`, as a slider's drag sends it, `done` at its
    /// release: Exposure's, or the drag's.
    fn set(&self, (tool, control): (&str, &str), value: f32, done: bool) -> u64 {
        self.session.send(Command::SetControl {
            tool: tool.to_owned(),
            control: control.to_owned(),
            value: ControlValue::Number(value),
            done,
        })
    }
}

/// The value of `tool`'s number control `control` in `values`, `None` where the session
/// reports no such control or it is no number.
fn number(values: &Values, tool: &str, control: &str) -> Option<f32> {
    let control = (values.tools.iter())
        .filter(|state| state.tool == tool)
        .flat_map(|state| &state.controls)
        .find(|state| state.control == control)?;
    match control.value {
        ControlValue::Number(number) => Some(number),
        _ => None,
    }
}

/// Whether the drag already starts as the session shows it: its tool reported on and its
/// control reported at `from`. A tool that is off holds `from` without rendering it, and
/// the first timed step would turn it on.
fn starts_at_from(on: bool, value: Option<f32>, from: f32) -> bool {
    on && value == Some(from)
}

/// What `frame`, pending, waits for: its detail (decision 99), or an operation's setup
/// work, running as a job (decision 179).
fn pending(frame: &Frame) -> &'static str {
    if frame.setup_pending {
        "an operation's setup was still running"
    } else {
        "its detail was still pending"
    }
}

/// Whether `frame` is an interim: the detail, pending, with its overview, the exact frame
/// to follow (decision 99); a drag's pending frame has none.
fn interim(frame: &Frame) -> bool {
    frame.detail_pending && frame.overview.is_some()
}

/// What follows an answer's frame, `frame`, in a line: the interim's exact frame where it
/// is one, waited for, with its time from the command numbered `sent`.
fn exact_after(client: &mut Client, sent: u64, frame: &Frame) -> Result<Option<Frame>> {
    interim(frame).then(|| client.exact(sent)).transpose()
}

/// The GPU time of `frame`'s render, its passes' times added up, in milliseconds: where
/// the GPU runs two pipelines' passes side by side in one submission, each pass's time
/// takes in the other's work, and the sum counts it twice.
fn gpu_ms(frame: &Frame) -> f64 {
    frame.timings.passes.iter().map(|(_, ms)| ms).sum()
}

/// `--pans`: from `view`, whose frame is `entered`, the centre moved across by a tenth of
/// the view `options.pans` times, back from the photo's edge, each waited for: its view
/// fact, and its frame where the visible rectangle leaves the region the latest frame
/// holds, as a client draws it. Prints how many rendered and each render's time; stops
/// where the photo's width fits the bounds, which no pan across moves. The view it leaves.
fn pan(client: &mut Client, view: View, entered: &Frame, options: &Options) -> Result<View> {
    let place = entered.place;
    let mut region = [
        place.origin[0],
        place.origin[1],
        entered.width,
        entered.height,
    ];
    let placed = apertrust_engine::view::place(place.extent, options.bounds, &view);
    let step = placed.visible[2] / 10.0 / f64::from(placed.size[0]);
    let mut centre = placed.centre;
    let mut direction = 1.0;
    let mut renders = Vec::new();
    for pan in 1..=options.pans {
        let mut to = view;
        let mut placed = placed;
        for _ in 0..2 {
            to.centre = [(f64::from(centre[0]) + direction * step) as f32, centre[1]];
            placed = apertrust_engine::view::place(place.extent, options.bounds, &to);
            if placed.centre != centre {
                break;
            }
            // At the photo's edge: back the other way.
            direction = -direction;
        }
        // Where the photo's width fits the bounds, no pan across moves the view.
        if placed.centre == centre {
            println!("The photo's width fits the bounds: a pan across moves nothing");
            return Ok(View { centre, ..view });
        }
        // Only the latest frame is read here; the others hold their buffers.
        client.frames.clear();
        let sent = client.session.send(Command::View(to));
        centre = placed.centre;
        if apertrust_engine::view::covers(region, placed.visible) {
            client.view(sent)?;
        } else {
            client.frame(sent)?;
        }
        // A frame for the pan, expected or not, is a render.
        if let Some((frame, _)) = &client.frame
            && frame.through >= sent
        {
            let place = frame.place;
            region = [place.origin[0], place.origin[1], frame.width, frame.height];
            tracing::debug!(
                target: "perf",
                "zoom: pan {pan}: rendered {}×{} at {},{}: {:.2} ms to the frame, {:.2} ms GPU",
                frame.width,
                frame.height,
                place.origin[0],
                place.origin[1],
                frame.latency_ms,
                gpu_ms(frame)
            );
            renders.push((pan, frame.latency_ms, gpu_ms(frame)));
        }
    }
    println!(
        "Pans of a tenth of the view: {} of {} rendered",
        renders.len(),
        options.pans
    );
    for &(pan, latency, gpu) in &renders {
        println!("  pan {pan}: {latency:.2} ms to the frame, {gpu:.2} ms GPU");
    }
    if !renders.is_empty() {
        let latency: Vec<f64> = renders.iter().map(|&(_, latency, _)| latency).collect();
        let gpu: Vec<f64> = renders.iter().map(|&(_, _, gpu)| gpu).collect();
        println!(
            "Pans past the margin, to the frame: {}; GPU: {}",
            beside::stats(&latency),
            beside::stats(&gpu)
        );
    }
    Ok(View { centre, ..view })
}

/// `--pan-after`: from `view`, whose latest frame is `shown`, the centre moved across by
/// one view in `direction`, back the other way at the photo's edge, sent at once: its time
/// to its exact frame, past an interim, and that frame's GPU time, the interim's with it;
/// `None` where the photo's width fits the bounds, which no pan across moves, or where the
/// region `shown` holds covers the visible rectangle, a pan that renders nothing, its view
/// fact waited for. Leaves `view` where it moved.
fn pan_after(
    client: &mut Client,
    view: &mut View,
    direction: f64,
    shown: &Frame,
    options: &Options,
) -> Result<Option<(f64, f64)>> {
    let extent = shown.place.extent;
    let placed = apertrust_engine::view::place(extent, options.bounds, view);
    let step = placed.visible[2] / f64::from(placed.size[0]);
    let mut to = *view;
    let moves = [direction, -direction].into_iter().any(|direction| {
        to.centre = [
            (f64::from(placed.centre[0]) + direction * step) as f32,
            placed.centre[1],
        ];
        apertrust_engine::view::place(extent, options.bounds, &to).centre != placed.centre
    });
    if !moves {
        return Ok(None);
    }
    client.frames.clear();
    let sent = client.session.send(Command::View(to));
    *view = to;
    let region = [
        shown.place.origin[0],
        shown.place.origin[1],
        shown.width,
        shown.height,
    ];
    let visible = apertrust_engine::view::place(extent, options.bounds, &to).visible;
    if apertrust_engine::view::covers(region, visible) {
        client.view(sent)?;
        return Ok(None);
    }
    let (frame, _) = client.frame(sent)?;
    let exact = exact_after(client, sent, &frame)?;
    Ok(Some(match exact {
        Some(exact) => (exact.latency_ms, gpu_ms(&frame) + gpu_ms(&exact)),
        None => (frame.latency_ms, gpu_ms(&frame)),
    }))
}

/// `--pinch`: from `view`, whose frame is `entered`, the zoom stepped by 2% `options.pinch`
/// times, towards 100% and back from it where a step would reach it, or from Fit where a
/// step would show the fitted frame, each waited for, as a pinch sends them: each new
/// scale renders the detail. Prints each step's time to its frame and GPU time, and their
/// median, 95th percentile and worst. Returns the view the last step left.
fn pinch(client: &mut Client, view: View, entered: &Frame, options: &Options) -> Result<View> {
    // Above 100% the engine renders at 1, so the scale a pinch steps is between Fit and 1.
    let ViewScale::Factor(mut factor) = view.scale else {
        return Ok(view);
    };
    if factor > 1.0 {
        println!("--pinch: no steps from above 100%, where every zoom renders at 1");
        return Ok(view);
    }
    let extent = entered.place.extent;
    let at = |factor| View {
        scale: ViewScale::Factor(factor),
        centre: view.centre,
    };
    let renders = |factor| apertrust_engine::view::zoomed(extent, options.bounds, &at(factor));
    let mut step = 1.02_f32;
    let (mut latency, mut gpu) = (Vec::new(), Vec::new());
    for n in 1..=options.pinch {
        let takes = |step: f32| factor * step < 1.0 && renders(factor * step).is_some();
        if !takes(step) {
            step = 1.0 / step;
        }
        // Where Fit and 100% are within a step of each other, no step renders the detail.
        if !takes(step) {
            println!("--pinch: Fit and 100% are within a step of 2%: no step renders the detail");
            break;
        }
        factor *= step;
        // Only the latest frame is read here; the others hold their buffers.
        client.frames.clear();
        let sent = client.session.send(Command::View(at(factor)));
        let (frame, _) = client.frame(sent)?;
        tracing::debug!(
            target: "perf",
            "zoom: pinch {n}: {:.1}%, {}×{}: {:.2} ms to the frame, GPU {:.2} ms",
            frame.place.scale * 100.0,
            frame.width,
            frame.height,
            frame.latency_ms,
            gpu_ms(&frame)
        );
        latency.push(frame.latency_ms);
        gpu.push(gpu_ms(&frame));
    }
    if !gpu.is_empty() {
        let line = format!(
            "zoom: {} pinch steps of 2%: to the frame {}; GPU {}",
            gpu.len(),
            beside::stats(&latency),
            beside::stats(&gpu)
        );
        tracing::debug!(target: "perf", "{line}");
        println!("{line}");
    }
    Ok(at(factor))
}

/// `preview --zoom` of `path`, as [`Options`] says, from its saved edit: the raw linked
/// and its sidecar copied into a folder this run makes, so what the session saves never
/// reaches the photo's own.
pub(crate) fn run(path: &Path, options: Options, engine: engine::Options) -> Result<()> {
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let name = format!("apertrust-zoom-{}-{started}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    // Its own, and on Unix its owner's alone, as it holds a copy of the edit.
    let mut made = std::fs::DirBuilder::new();
    apertrust_base::fs::owner_only(&mut made);
    made.create(&folder)
        .with_context(|| format!("{}", folder.display()))?;
    let staged = beside::linked(path, &folder).and_then(|photo| {
        let saved = sidecar::path_for(path);
        if saved.is_file() {
            std::fs::copy(&saved, sidecar::path_for(&photo))
                .with_context(|| format!("{}", saved.display()))?;
        }
        Ok(photo)
    });
    let result = staged.and_then(|photo| zoom(path, &photo, &options, engine));
    let _ = std::fs::remove_dir_all(&folder);
    result
}

/// [`run`] on `photo`, the link to the raw at `path` in the run's own folder.
#[expect(
    clippy::too_many_lines,
    reason = "one timing run of the zoomed view, step by step: open, zoom, pans, changes, report"
)]
fn zoom(path: &Path, photo: &Path, options: &Options, engine: engine::Options) -> Result<()> {
    // The CLI writes no disk cache (decision 43).
    let (session, gpu, wakes) = Session::headless(
        &engine,
        OPERATIONS,
        TOOLS,
        apertrust_base::program!().version,
        None,
    )?;
    println!("GPU: {}", gpu.adapter.get_info().name);
    let mut client = Client {
        session,
        wakes,
        frame: None,
        frames: Vec::new(),
        exposure: None,
        dragged: (options.drag.as_ref())
            .map(|drag| (drag.tool.clone(), drag.control.clone(), None)),
        enabled: std::collections::HashMap::new(),
        opened: false,
        view_only: false,
        viewed: 0,
        told: 0,
        file: path.to_owned(),
        warned: notes::Warned::default(),
    };
    client.session.send(Command::Open(photo.to_owned()));
    let (width, height) = options.bounds;
    let resize = client.session.send(Command::Resize { width, height });
    let (mut fitted, _) = client.frame(resize)?;
    // A frame an operation's setup left pending said as such (decision 179).
    let setup = if fitted.setup_pending {
        ", an operation's setup pending"
    } else {
        ""
    };
    println!(
        "At Fit: {}×{}, {:.1} ms GPU{setup}",
        fitted.width,
        fitted.height,
        gpu_ms(&fitted)
    );
    // An --exposure the saved edit has already changes nothing, and renders no frame. A
    // photo open for viewing only takes no change.
    let saved = client.exposure.context("the Exposure tool's values")?;
    if client.view_only && options.exposure.is_some_and(|ev| ev != saved) {
        bail!(
            "--exposure: the photo is open for viewing only, as a newer Apertrust wrote its edit"
        );
    }
    let base = match options.exposure {
        Some(ev) if ev != saved => {
            let sent = client.set(EXPOSURE, ev, true);
            client.frame(sent)?;
            ev
        }
        Some(_) | None => saved,
    };
    // The drag's start, its control at FROM and its tool on, untimed, where the saved edit
    // has it otherwise: its frame the fitted one from then on, as FROM may move the extent.
    if let Some(drag) = &options.drag {
        if client.view_only {
            bail!(
                "--change: the photo is open for viewing only, as a newer Apertrust wrote its edit"
            );
        }
        let saved = client.dragged.as_ref().and_then(|(.., value)| *value);
        let on = client.enabled.get(&drag.tool).copied().unwrap_or(false);
        if !starts_at_from(on, saved, drag.change.from) {
            let sent = client.set((&drag.tool, &drag.control), drag.change.from, true);
            (fitted, _) = client.frame(sent)?;
        }
    }

    // Entering the zoom: the detail pipeline built and rendered beside the fitted frame.
    let view = View {
        scale: ViewScale::Factor(options.factor),
        centre: options.centre,
    };
    let sent_at = Instant::now();
    let viewed = client.session.send(Command::View(view));
    // Only a view the engine renders past Fit sends a frame.
    let placed = apertrust_engine::view::place(fitted.place.extent, options.bounds, &view);
    let zoomed = apertrust_engine::view::zoomed(fitted.place.extent, options.bounds, &view);
    // The view the pans and the pinch leave.
    let mut left = view;
    if zoomed.is_none() {
        client.view(viewed)?;
        println!(
            "The frame stays at Fit at {:.0}%: the view shows the fitted frame.",
            placed.shown * 100.0
        );
    } else {
        let (entered, arrived) = client.frame(viewed)?;
        let entered_ms = arrived.duration_since(sent_at).as_secs_f64() * 1e3;
        tracing::debug!(
            target: "perf",
            "zoom: entered in {entered_ms:.1} ms (GPU {:.1} ms)",
            gpu_ms(&entered)
        );
        let place = entered.place;
        // The factor as the session holds it, clamped to 16.
        println!(
            "Zoomed to {}: {}×{} at {},{} of {}×{}, scale {}; entered in {entered_ms:.1} ms ({:.1} ms GPU)",
            placed.shown,
            entered.width,
            entered.height,
            place.origin[0],
            place.origin[1],
            place.extent[0],
            place.extent[1],
            place.scale,
            gpu_ms(&entered)
        );
        // The pinch from where the pans left the view.
        if options.pans > 0 {
            left = pan(&mut client, view, &entered, options)?;
        }
        if options.pinch > 0 {
            left = pinch(&mut client, left, &entered, options)?;
        }
    }

    // The scale the detail renders at in the view the pans and the pinch left, zoomed past
    // Fit.
    let render = render_at(fitted.place.extent, options.bounds, &left);

    // --toggle's tool on, untimed, before the changes, which then run its rounds.
    let toggle = options.toggle.as_deref().filter(|_| !client.view_only);
    if client.view_only && options.toggle.is_some() {
        println!("No tool turned off and on: the photo is open for viewing only.");
    }
    if let Some(tool) = toggle
        && !client.enabled.get(tool).copied().unwrap_or(false)
    {
        client.frames.clear();
        let on = client.enable(tool, true);
        client.answered(on, render)?;
    }

    // Exposure changes, as a slider drag sends them, each waited for: zoomed, the detail
    // from exposure first and the fitted frame in a frame of its own after it, or both in
    // one where the detail reads what the fitted passes write, or the fitted frame alone
    // where the detail would rerun a whole-image round, the detail pending until the drag
    // ends (decision 99); at Fit, the fitted one.
    let step = if base + 0.01 > 4.0 { -0.01 } else { 0.01 };
    let (mut latency, mut times) = (Vec::new(), Vec::new());
    let (mut fitted_latency, mut fitted_times) = (Vec::new(), Vec::new());
    let (mut exact_latency, mut exact_times) = (Vec::new(), Vec::new());
    let mut pans_after = (Vec::new(), Vec::new());
    // The latest frame's: the zoomed one, or at Fit any.
    let mut last = if zoomed.is_some() { viewed } else { 0 };
    // The drag's last value, and whether its last frame stood in for a pending detail.
    let (mut dragged, mut pending) = (base, false);
    let changes = if client.view_only { 0 } else { options.changes };
    if client.view_only && options.changes > 0 {
        println!("No changes timed: the photo is open for viewing only.");
    }
    // A drag moves the extent, so each frame says what it must render at; Exposure's
    // changes leave it as it is.
    let expected = match &options.drag {
        Some(_) => Zoomed::Of {
            bounds: options.bounds,
            view: left,
        },
        None => Zoomed::At(render),
    };
    // Whether the latest step's frame is a zoomed one, to say where a drag crosses Fit.
    let mut shown_zoomed = render.is_some();
    for change in 1..=changes {
        let ev = base + if change % 2 == 1 { step } else { 0.0 };
        client.frames.clear();
        last = match &options.drag {
            Some(drag) => client.set(
                (&drag.tool, &drag.control),
                drag.change.at(change as f32 / changes as f32),
                options.done,
            ),
            None => client.set(EXPOSURE, ev, options.done),
        };
        let (frame, fitted) = client.answers(last, expected)?;
        let exact = exact_after(&mut client, last, &frame)?;
        (dragged, pending) = (ev, frame.detail_pending && exact.is_none());
        if options.drag.is_some() && expected.render(&frame).is_some() != shown_zoomed {
            shown_zoomed = !shown_zoomed;
            let line = format!(
                "zoom: change {change}: the drag crosses Fit: the view now shows {}",
                if shown_zoomed {
                    "a zoomed frame"
                } else {
                    "the fitted frame"
                }
            );
            tracing::debug!(target: "perf", "{line}");
            println!("{line}");
        }
        let after = match &fitted {
            Some(fitted) => format!(
                "; the fitted frame after it {:.2} ms to it, GPU {:.2} ms",
                fitted.latency_ms,
                gpu_ms(fitted)
            ),
            None => match &exact {
                Some(exact) => format!(
                    ", the interim; the exact frame {:.2} ms to it, GPU {:.2} ms",
                    exact.latency_ms,
                    gpu_ms(exact)
                ),
                None if frame.overview.is_some() => ", both pipelines".to_owned(),
                None if frame.detail_pending => ", the fitted frame, the detail pending".to_owned(),
                None => String::new(),
            },
        };
        // Its scale: at Fit a slow drag's lower one (decision 132).
        tracing::debug!(
            target: "perf",
            "zoom: change {change}: {:.2} ms to the frame, GPU {:.2} ms, {} passes, scale {:.4}{after}",
            frame.latency_ms,
            gpu_ms(&frame),
            frame.timings.passes.len(),
            frame.place.scale,
        );
        latency.push(frame.latency_ms);
        times.push(gpu_ms(&frame));
        if let Some(fitted) = fitted {
            fitted_latency.push(fitted.latency_ms);
            fitted_times.push(gpu_ms(&fitted));
        }
        if let Some(exact) = exact {
            exact_latency.push(exact.latency_ms);
            exact_times.push(gpu_ms(&exact));
        }
        let direction = if change % 2 == 1 { 1.0 } else { -1.0 };
        if options.pan_after
            && render.is_some()
            && let Some((latency, gpu)) =
                pan_after(&mut client, &mut left, direction, &frame, options)?
        {
            tracing::debug!(
                target: "perf",
                "zoom: change {change}: a pan right after it: {latency:.2} ms to its exact frame, GPU {gpu:.2} ms"
            );
            pans_after.0.push(latency);
            pans_after.1.push(gpu);
        }
    }
    if !times.is_empty() {
        let what = match &options.drag {
            Some(drag) => format!("steps of {}.{}", drag.tool, drag.control),
            None => "exposure changes".to_owned(),
        };
        let line = format!(
            "zoom: {} {what}{}: to the frame {}; GPU {}",
            times.len(),
            if options.done { ", each done" } else { "" },
            beside::stats(&latency),
            beside::stats(&times)
        );
        tracing::debug!(target: "perf", "{line}");
        println!("{line}");
    }
    if !fitted_times.is_empty() {
        let line = format!(
            "zoom: {} fitted frames after the detail's: to the frame {}; GPU {}",
            fitted_times.len(),
            beside::stats(&fitted_latency),
            beside::stats(&fitted_times)
        );
        tracing::debug!(target: "perf", "{line}");
        println!("{line}");
    }
    if !exact_times.is_empty() {
        let line = format!(
            "zoom: {} exact frames after their interims: to the frame {}; GPU {}",
            exact_times.len(),
            beside::stats(&exact_latency),
            beside::stats(&exact_times)
        );
        tracing::debug!(target: "perf", "{line}");
        println!("{line}");
    }
    if !pans_after.1.is_empty() {
        let line = format!(
            "zoom: {} pans right after a change: to the exact frame {}; GPU {}",
            pans_after.1.len(),
            beside::stats(&pans_after.0),
            beside::stats(&pans_after.1)
        );
        tracing::debug!(target: "perf", "{line}");
        println!("{line}");
    }
    // A control's drag's release at TO, as the app sends it: timed where it renders.
    if let Some(drag) = options.drag.as_ref().filter(|_| changes > 0) {
        client.frames.clear();
        last = client.set((&drag.tool, &drag.control), drag.change.to, true);
        let line = match client.answered(last, expected)? {
            Some((frame, fitted)) => {
                let exact = exact_after(&mut client, last, &frame)?;
                let after = match (fitted, exact) {
                    (Some(fitted), _) => format!(
                        "; the fitted frame after it {:.2} ms to it, GPU {:.2} ms",
                        fitted.latency_ms,
                        gpu_ms(&fitted)
                    ),
                    (None, Some(exact)) => format!(
                        ", the interim; the exact frame {:.2} ms to it, GPU {:.2} ms",
                        exact.latency_ms,
                        gpu_ms(&exact)
                    ),
                    (None, None) => String::new(),
                };
                format!(
                    "zoom: the release: {:.2} ms to the frame, GPU {:.2} ms{after}",
                    frame.latency_ms,
                    gpu_ms(&frame)
                )
            }
            None => "zoom: the release renders nothing: the frame shown is of its edit".to_owned(),
        };
        tracing::debug!(target: "perf", "{line}");
        println!("{line}");
    }
    // The drag's end, as the app sends it, its last value again: it renders the detail
    // the drag left pending, its rounds run first (decision 99); nothing otherwise.
    if changes > 0 && options.drag.is_none() {
        client.frames.clear();
        let end = client.set(EXPOSURE, dragged, true);
        if pending {
            last = end;
            let (frame, fitted) = client.answers(end, render)?;
            let exact = exact_after(&mut client, end, &frame)?;
            let after = match (fitted, exact) {
                (Some(fitted), _) => format!(
                    "; the fitted frame after it {:.2} ms to it",
                    fitted.latency_ms
                ),
                (None, Some(exact)) => format!(
                    ", the interim; the exact frame {:.2} ms to it, GPU {:.2} ms",
                    exact.latency_ms,
                    gpu_ms(&exact)
                ),
                (None, None) => String::new(),
            };
            let line = format!(
                "zoom: the drag's end: the detail {:.2} ms to the frame, GPU {:.2} ms{after}",
                frame.latency_ms,
                gpu_ms(&frame)
            );
            tracing::debug!(target: "perf", "{line}");
            println!("{line}");
        }
    }

    // --idle: nothing sent, the engine's idle turns at work.
    if !options.idle.is_zero() {
        std::thread::sleep(options.idle);
    }

    // --toggle: off and on again, each waited for, the tool on since before the changes.
    if let Some(tool) = toggle {
        let (mut off, mut on) = ((Vec::new(), Vec::new()), (Vec::new(), Vec::new()));
        for _ in 0..options.toggles {
            for (state, times) in [(false, &mut off), (true, &mut on)] {
                client.frames.clear();
                last = client.enable(tool, state);
                if let Some((frame, _)) = client.answered(last, render)? {
                    times.0.push(frame.latency_ms);
                    times.1.push(gpu_ms(&frame));
                }
            }
        }
        for (name, (latency, gpu)) in [("off", off), ("on", on)] {
            if gpu.is_empty() {
                if options.toggles > 0 {
                    println!("zoom: {tool} turned {name}: no frame, the photo as shown");
                }
                continue;
            }
            let line = format!(
                "zoom: {tool} turned {name} {} times: to the frame {}; GPU {}",
                gpu.len(),
                beside::stats(&latency),
                beside::stats(&gpu)
            );
            tracing::debug!(target: "perf", "{line}");
            println!("{line}");
        }
    }

    if let Some(png_path) = &options.png {
        // The frame shown at the exposure it started from: an odd number of changes left
        // it a step away.
        if changes % 2 == 1 {
            last = client.set(EXPOSURE, base, true);
        }
        let (frame, _) = client.settled(last)?;
        let pixels = frame.download(&gpu)?;
        write_file(
            png_path,
            &Format::Png(png::Options::default()),
            &pixels,
            frame.width,
            frame.height,
        )?;
        println!(
            "Wrote {}×{} to {}",
            frame.width,
            frame.height,
            png_path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
