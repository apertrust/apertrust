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

//! The session's tests' harness, `Driven`, a session started on the synthetic photo, and the
//! helpers several of the tests' files use.

use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::grain::Grain;
use apertrust_tools::processing::soften::Soften;
use apertrust_tools::processing::vignetting::Vignetting;
use apertrust_tools::processing::white_balance::WhiteBalance;

use super::*;
use crate::history::{AppliedStyle, StyleTool};
use crate::session::outbox::Drain;
use crate::session::view::viewport_limits;

pub(super) use crate::testing::gpu;

/// The build the tests' sessions record in the edits they write.
pub(super) const BUILD: &str = "0.4.0+12~g1a2b3c4";

/// `testing::image`'s photo, whatever the path; one called `bias.ARW` records an
/// exposure bias of −0.7 EV, one called `held.ARW` a bias of −⅔ EV and 1 EV held back
/// by a highlight-preserving mode, one called `iso.ARW` records ISO 1600, which
/// [`Sample`]'s look lists options for, one called `xtrans.ARW` has an X-Trans filter, one
/// called `wide.ARW` is 1100 photosites wide, its image 1088 × 62, one called
/// `wide-xtrans.ARW` is both, one called `portrait-xtrans.ARW` has an X-Trans filter and
/// is taken upright, as `portrait.ARW` below, and one called `shaded.ARW` records that the
/// camera applied its own shading compensation.
pub(super) fn synthetic(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    let mut image = testing::image();
    let x_trans = ["xtrans.ARW", "wide-xtrans.ARW", "portrait-xtrans.ARW"]
        .iter()
        .any(|name| path.ends_with(name));
    if let (true, Some(camera)) = (x_trans, &mut image.camera) {
        #[rustfmt::skip]
        let values = vec![
            1, 1, 0, 1, 1, 2,
            1, 1, 2, 1, 1, 0,
            2, 0, 1, 0, 2, 1,
            1, 1, 2, 1, 1, 0,
            1, 1, 0, 1, 1, 2,
            0, 2, 1, 2, 0, 1,
        ];
        camera.cfa = Some(apertrust_plugin::Pattern {
            width: 6,
            height: 6,
            values,
        });
    }
    if path.ends_with("wide.ARW")
        || path.ends_with("wide-xtrans.ARW")
        || path.ends_with("thumbnail-large.ARW")
    {
        let [width, height] = if path.ends_with("thumbnail-large.ARW") {
            [3104, 2064]
        } else {
            [1100, 72]
        };
        let mut camera = image.camera.expect("a raw's");
        camera.width = width;
        camera.height = height;
        camera.crop = [2, 2, width - 4, height - 4];
        camera.declared = [6, 4, width - 12, height - 10];
        let image = ImageContext {
            camera: Some(camera),
            ..ImageContext::full(width - 12, height - 10)
        };
        let mosaic = vec![2000; (width * height) as usize];
        return Ok(open::testing::photo(image, [width, height], mosaic));
    }
    if let (true, Some(camera)) = (path.ends_with("bias.ARW"), &mut image.camera) {
        camera.exposure_bias = -0.7;
    }
    if let (true, Some(camera)) = (path.ends_with("iso.ARW"), &mut image.camera) {
        camera.iso = 1600.0;
    }
    if let (true, Some(camera)) = (path.ends_with("shaded.ARW"), &mut image.camera) {
        camera.shading_compensation = true;
    }
    if let (true, Some(camera)) = (path.ends_with("held.ARW"), &mut image.camera) {
        camera.exposure_bias = -2.0 / 3.0;
        camera.highlight_preservation = 1.0;
    }
    // A photo taken upright, its EXIF orientation rotate 270° clockwise, darktable's
    // rotate 90° anticlockwise.
    let portrait = path.ends_with("portrait.ARW") || path.ends_with("portrait-xtrans.ARW");
    if let (true, Some(camera)) = (portrait, &mut image.camera) {
        camera.orientation = 6;
    }
    Ok(open::testing::photo(image, [96, 72], testing::mosaic()))
}

/// The synthetic photo, its EXIF naming a Fujifilm X-T5 and its XF18mmF2 R.
pub(super) fn synthetic_on_an_x_t5(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    let (mut metadata, mosaic) = synthetic(path)?;
    if let Some(camera) = metadata.image.camera.as_mut() {
        camera.exif_lens.maker = "FUJIFILM".to_owned();
        camera.exif_lens.model = "X-T5".to_owned();
        camera.exif_lens.lens = "XF18mmF2 R".to_owned();
    }
    Ok((metadata, mosaic))
}

/// A session opening the synthetic photos `develop` gives.
pub(super) fn start_with(
    gpu: &GpuContext,
    tools: &'static [&'static dyn ProcessingTool],
    develop: open::testing::Develop,
) -> (Session, Receiver<()>) {
    spawned(gpu, tools, None, loading(develop))
}

/// A session opening the raws `load` gives, keeping `cache`.
pub(super) fn spawned(
    gpu: &GpuContext,
    tools: &'static [&'static dyn ProcessingTool],
    cache: Option<CacheOptions>,
    load: Load,
) -> (Session, Receiver<()>) {
    let (woken, wakes) = mpsc::channel();
    let wake = move || {
        let _ = woken.send(());
    };
    let session = Session::spawn(
        gpu.clone(),
        OPERATIONS,
        tools,
        BUILD,
        ViewOptions::default(),
        cache,
        Arc::new(wake),
        load,
    );
    (session, wakes)
}

/// A session opening the raws on disk.
pub(super) fn start(
    gpu: &GpuContext,
    tools: &'static [&'static dyn ProcessingTool],
) -> (Session, Receiver<()>) {
    spawned(gpu, tools, None, open::files())
}

/// Whether `event` is the values of a photo gone live.
pub(super) fn live(event: &Event) -> bool {
    matches!(event, Event::Values(values) if values.live)
}

/// Opens `path` and waits until it is live, its events returned.
pub(super) fn open_live(session: &Session, wakes: &Receiver<()>, path: &Path) -> Vec<Event> {
    session.send(Command::Open(path.to_owned()));
    until(session, wakes, live)
}

/// The events up to the first that `last` accepts, waiting at most [`TEST_WAIT`] for
/// each wake.
pub(super) fn until(
    session: &Session,
    wakes: &Receiver<()>,
    last: impl Fn(&Event) -> bool,
) -> Vec<Event> {
    let mut events = Vec::new();
    loop {
        wakes
            .recv_timeout(TEST_WAIT)
            .expect("the session answers in time");
        events.extend(session.events());
        if events.iter().any(&last) {
            return events;
        }
    }
}

/// A session's engine, driven directly, its photos the synthetic one, with the
/// writer's events in `saved`.
pub(super) struct Driven {
    pub(super) gpu: GpuContext,
    /// The engine thread's inbox, which its jobs hand their tasks to: dropped before the
    /// engine, so a job waiting on it after a failed assertion hears it gone rather than
    /// hold the writer's join.
    pub(super) inbox: Receiver<Inbox>,
    pub(super) engine: Engine,
    pub(super) saved: Drain,
}

impl Driven {
    pub(super) fn new(tools: &'static [&'static dyn ProcessingTool]) -> Self {
        Driven::within(tools, pipeline::BUDGET)
    }

    /// An engine that plans within `budget` bytes.
    pub(super) fn within(tools: &'static [&'static dyn ProcessingTool], budget: u64) -> Self {
        let view = ViewOptions {
            budget,
            ..ViewOptions::default()
        };
        Driven::with(tools, view)
    }

    /// An engine whose photos with no edit start on AgX, not the Default tone mapper's
    /// default, Sigmoid (decision 142), for the tests of AgX's rows on such a photo.
    pub(super) fn on_agx(tools: &'static [&'static dyn ProcessingTool]) -> Self {
        let view = ViewOptions {
            tone_mapper: apertrust_tools::processing::dynamic_range::Method::Agx,
            ..ViewOptions::default()
        };
        Driven::with(tools, view)
    }

    /// An engine that renders as `view` says.
    pub(super) fn with(tools: &'static [&'static dyn ProcessingTool], view: ViewOptions) -> Self {
        Driven::on(gpu(), tools, view)
    }

    /// An engine on `gpu` that renders as `view` says.
    pub(super) fn on(
        gpu: GpuContext,
        tools: &'static [&'static dyn ProcessingTool],
        view: ViewOptions,
    ) -> Self {
        Driven::among(gpu, OPERATIONS, tools, view)
    }

    /// An engine on `gpu` with `operations` in place of every operation's, rendering as
    /// `view` says.
    pub(super) fn among(
        gpu: GpuContext,
        operations: &'static [&'static dyn Operation],
        tools: &'static [&'static dyn ProcessingTool],
        view: ViewOptions,
    ) -> Self {
        let (sent, saved) = outbox::channel(Arc::new(|| {}));
        let (tasks, inbox) = mpsc::channel();
        let (mut engine, _) = Engine::new(
            gpu.clone(),
            operations,
            tools,
            BUILD.to_owned(),
            view,
            Writer::start(sent.clone()),
            Jobs::start(sent, tasks),
        );
        engine.load = loading(synthetic);
        Driven {
            gpu,
            engine,
            saved,
            inbox,
        }
    }

    /// Opens the synthetic photo as `path`, as a client does, and sizes the viewport,
    /// taking in what the open's job hands the engine until the photo is live.
    pub(super) fn open(&mut self, path: &Path) -> Vec<Event> {
        let mut events = self.run([
            Command::Open(path.to_owned()),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        events.extend(self.settle());
        // The open's events start with its `Opened`; a batch whose job ends meanwhile,
        // and the batches it lets start, may tell theirs first, with the History fact
        // they change and a rating batch's `Rated`; and an Adjust photo mode on, its marks
        // leaving with the photo before.
        let opened = events.iter().position(|e| matches!(e, Event::Opened(_)));
        let (before, from) = events.split_at(opened.unwrap_or(events.len()));
        assert!(
            before.iter().all(|e| matches!(
                e,
                Event::Batch(_) | Event::History(_) | Event::Rated { .. } | Event::PhotoMode { .. }
            )) && matches!(from.first(), Some(Event::Opened(photo)) if (photo.width, photo.height) == (84, 62)),
            "{events:?}"
        );
        events
    }

    pub(super) fn run(&mut self, commands: impl IntoIterator<Item = Command>) -> Vec<Event> {
        self.engine.seams.published_at = None;
        let batch = commands.into_iter().map(|c| (Instant::now(), c)).collect();
        self.engine.apply(batch)
    }

    /// [`Self::run`], the commands sent at `at` and the frame published at `at`.
    pub(super) fn run_at(
        &mut self,
        at: Instant,
        commands: impl IntoIterator<Item = Command>,
    ) -> Vec<Event> {
        self.engine.seams.published_at = Some(at);
        let batch = commands.into_iter().map(|c| (at, c)).collect();
        self.engine.apply(batch)
    }

    /// Takes in what reaches the engine thread, as its loop does, until the open under
    /// way is live or has failed.
    pub(super) fn settle(&mut self) -> Vec<Event> {
        self.pump(|engine, _| engine.opening.is_none())
    }

    /// Takes in what reaches the engine thread, as its loop does, until `done` holds of
    /// the engine and the events so far, waiting at most [`TEST_WAIT`] for each.
    pub(super) fn pump(&mut self, done: impl Fn(&Engine, &[Event]) -> bool) -> Vec<Event> {
        let mut events = Vec::new();
        while !done(&self.engine, &events) {
            match self
                .inbox
                .recv_timeout(TEST_WAIT)
                .expect("the open goes on")
            {
                Inbox::Open(stage) => events.extend(self.engine.stage(*stage)),
                Inbox::Task(waiting) => self.engine.jobs.background.add(waiting),
                Inbox::Route(route) => {
                    self.engine.batches.routes.push(*route);
                    events.extend(self.engine.take_routes());
                }
                Inbox::BatchEnded => events.extend(self.engine.start_batches()),
                Inbox::SetupDone => events.extend(self.setup_done()),
                Inbox::Command(..)
                | Inbox::Evict
                | Inbox::Saved
                | Inbox::Newer
                | Inbox::Listing(_)
                | Inbox::Classified { .. }
                | Inbox::Facts { .. }
                | Inbox::Stop => {}
                Inbox::Fields { photo, fields } => {
                    self.engine.selection.set_fields(&photo, fields);
                }
                Inbox::Cards { watch, changes } => {
                    self.engine.cards_changed(watch, changes);
                }
            }
        }
        events
    }

    /// A setup job's end taken in, as the engine thread's loop takes it, and the turn
    /// that follows it, with no command (decision 179).
    pub(super) fn setup_done(&mut self) -> Vec<Event> {
        self.engine.setup_ended();
        self.engine.turn(Vec::new(), None, &mut || false)
    }

    /// Takes in what reaches the engine thread, as its loop does, for `time`.
    pub(super) fn pump_for(&mut self, time: Duration) -> Vec<Event> {
        let until = Instant::now() + time;
        let left = || until.saturating_duration_since(Instant::now());
        self.pump_until(|_, _| left().is_zero(), left)
    }

    /// [`Self::pump`], each wait at most `wait` long.
    pub(super) fn pump_until(
        &mut self,
        done: impl Fn(&Engine, &[Event]) -> bool,
        wait: impl Fn() -> Duration,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        while !done(&self.engine, &events) {
            match self.inbox.recv_timeout(wait()) {
                Ok(Inbox::Open(stage)) => events.extend(self.engine.stage(*stage)),
                Ok(Inbox::Task(waiting)) => self.engine.jobs.background.add(waiting),
                Ok(Inbox::Route(route)) => {
                    self.engine.batches.routes.push(*route);
                    events.extend(self.engine.take_routes());
                }
                Ok(Inbox::BatchEnded) => events.extend(self.engine.start_batches()),
                Ok(Inbox::SetupDone) => events.extend(self.setup_done()),
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        events
    }

    /// What the writer has reported since, once it is done: the open's pictures, which
    /// come through the same outbox, left out.
    pub(super) fn writes(&self) -> Vec<Event> {
        self.engine.writer.flush(None);
        let mut events = self.saved.events();
        events.retain(|event| !matches!(event, Event::OpenPreview(_)));
        events
    }
}

pub(super) fn set(control: &str, value: ControlValue, done: bool) -> Command {
    Command::SetControl {
        tool: "sample".to_owned(),
        control: control.to_owned(),
        value,
        done,
    }
}

pub(super) fn reset(control: &str) -> Command {
    Command::ResetControl {
        tool: "sample".to_owned(),
        control: control.to_owned(),
    }
}

/// Whether `events` hold a frame.
pub(super) fn framed(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::Frame(_)))
}

pub(super) fn frame(gpu: &GpuContext, events: &[Event]) -> Vec<u8> {
    let frame = events
        .iter()
        .find_map(|e| match e {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a frame in {events:?}"));
    read_buffer(gpu, &frame.buffer, frame.buffer.size()).expect("it reads back")
}

pub(super) fn values(events: &[Event]) -> &Values {
    events
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::Values(values) => Some(values),
            _ => None,
        })
        .unwrap_or_else(|| panic!("values in {events:?}"))
}

pub(super) fn failures(events: &[Event]) -> Vec<&SessionError> {
    events
        .iter()
        .filter_map(|e| match e {
            // A refused command's error, as the command was refused.
            Event::Failed(SessionError::Refused { error, .. }) => Some(&**error),
            Event::Failed(error) => Some(error),
            _ => None,
        })
        .collect()
}

/// The last frame's place in `events`.
pub(super) fn placed(events: &[Event]) -> FramePlace {
    last_frame(events).place
}

/// The last frame in `events`.
pub(super) fn last_frame(events: &[Event]) -> &Frame {
    (events.iter().rev())
        .find_map(|e| match e {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a frame in {events:?}"))
}

/// The scale the photo of the last frame in `events` fits `bounds` at.
pub(super) fn fitted(events: &[Event], bounds: (u32, u32)) -> f64 {
    FramePlace::fitted(placed(events).extent, bounds).scale
}

/// What the open photo's pipelines take of the budget (decision 99): the fitted plan's
/// buffers, the detail's own, if any, and the colour pickers' reserve.
pub(super) fn taken(driven: &Driven) -> (u64, Option<u64>, u64) {
    let open = driven.engine.open.as_ref().expect("a photo open");
    let fitted = (open.viewport.pipeline.as_ref())
        .expect("the fitted pipeline")
        .plan();
    let detail = (open.viewport.detail.as_ref()).map(|d| pipeline::detail_bytes(d.pipeline.plan()));
    let size = driven.engine.size.expect("bounds");
    let viewport = viewport_limits(&driven.engine.limits, [size.0, size.1], &open.raw.sensor);
    let reserved = driven.engine.limits.budget - viewport.budget;
    (fitted.bytes(), detail, reserved)
}

/// The files each write in `writes` saved, or failed to.
pub(super) fn written(writes: &[Event]) -> Vec<(&Path, bool)> {
    writes
        .iter()
        .filter_map(|e| match e {
            Event::Saved { path, .. } => Some((path.as_path(), true)),
            Event::Failed(SessionError::Save { path, .. }) => Some((path.as_path(), false)),
            _ => None,
        })
        .collect()
}

pub(super) fn control<'v>(values: &'v Values, tool: &str, control: &str) -> &'v ControlState {
    values
        .tools
        .iter()
        .find(|m| m.tool == tool)
        .and_then(|m| m.controls.iter().find(|c| c.control == control))
        .unwrap()
}

/// The viewport pipe's render of the synthetic photo through the operations an
/// unedited photo runs, decision 22's eight and colour calibration (decision 27),
/// named here rather than taken from an edit, and `extra`, with `settings`: as the
/// engine rendered before tools.
pub(super) fn direct(
    gpu: &GpuContext,
    extra: &[&str],
    settings: &[(&str, &str, Value)],
) -> Vec<u8> {
    let ids = [
        "rawprepare",
        "temperature",
        "highlights",
        "demosaic",
        "exposure",
        "colorin",
        "channelmixerrgb",
        "agx",
        "colorout",
    ];
    let instances: Vec<Instance> = ids
        .iter()
        .chain(extra)
        .map(|id| {
            let operation = apertrust_operations::operation(id).expect("an operation");
            let mut params = ParamValues::new();
            for &(op, name, ref value) in settings {
                if op == *id {
                    params.set(name, value.clone());
                }
            }
            Instance {
                operation,
                params,
                number: 0,
                second_slot: false,
            }
        })
        .collect();
    let input = GpuImage::upload_mosaic(gpu, 96, 72, &testing::mosaic()).unwrap();
    let pipe = Pipe::Viewport {
        width: 40,
        height: 40,
    };
    let plan = pipeline::plan(
        &instances,
        &testing::image(),
        input.desc(),
        pipe,
        &Limits::of(gpu),
    )
    .expect("a plan");
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
    // In one submission, against which a session's frames in chunks are checked.
    pipeline.set_chunking(pipeline::Chunking::Whole);
    pipeline.render(gpu).expect("it renders");
    bytemuck::cast_slice(&pipeline.output().download(gpu).expect("it reads back")).to_vec()
}

/// The cache's slot of the thumbnail at `size` of the raw at `path` as it is now: its
/// fingerprint and its sidecar's first copy (decision 53).
pub(super) fn slot_of(path: &Path, size: u32) -> Vec<u8> {
    let fingerprint = sidecar::read_fingerprint(path).expect("the raw's fingerprint");
    library::thumbnail_slot(&fingerprint, library::thumbnail_copy(path).as_deref(), size)
}

/// Sample's method lists camera only on a photo that records an exposure bias.
pub(super) const CAMERA: u32 = 3;

/// Applies `option` of [`Sample`]'s look.
pub(super) fn apply(option: &str) -> Command {
    Command::ApplyPreset {
        tool: "sample".to_owned(),
        preset: "look".to_owned(),
        option: option.to_owned(),
    }
}

/// The state of [`Sample`]'s look.
pub(super) fn look(values: &Values) -> &PresetState {
    values
        .tools
        .iter()
        .find(|m| m.tool == "sample")
        .and_then(|m| m.presets.iter().find(|p| p.preset == "look"))
        .unwrap()
}

/// The state of the coordinate `id` of [`Sample`]'s pair.
pub(super) fn coordinate<'v>(values: &'v Values, id: &str) -> &'v CoordinateState {
    values
        .tools
        .iter()
        .find(|m| m.tool == "sample")
        .and_then(|m| m.views.iter().find(|c| c.coordinate == id))
        .unwrap()
}

/// The pair's sum and difference as the values report them: value, default and mark.
pub(super) fn pair(values: &Values) -> [(f32, f32, Option<Mark>); 2] {
    ["sum", "difference"].map(|id| {
        let shown = coordinate(values, id);
        (shown.value, shown.default, shown.mark)
    })
}

/// Grain and bias as the values report them, with their marks.
pub(super) fn grain_and_bias(values: &Values) -> [(ControlValue, Option<Mark>); 2] {
    ["grain", "bias"].map(|id| {
        let shown = control(values, "sample", id);
        (shown.value.clone(), shown.mark)
    })
}

/// The pair's coordinates for grain and bias, the tool's view of them.
pub(super) fn viewed(grain_and_bias: &[(ControlValue, Option<Mark>); 2]) -> Vec<f32> {
    let mut values = Sample.defaults(&testing::image(), &Base::default());
    for (id, (value, _)) in ["grain", "bias"].into_iter().zip(grain_and_bias) {
        values.set(id, value.clone());
    }
    Sample.view("pair", &values, &testing::image()).unwrap()
}

/// Grain and bias for the pair's `coordinates`, the tool's inverse of its view.
pub(super) fn unviewed(coordinates: [f32; 2]) -> [ControlValue; 2] {
    let values = Sample
        .unview("pair", &coordinates, &testing::image())
        .unwrap();
    ["grain", "bias"].map(|id| values.get(id).unwrap().clone())
}

pub(super) fn cancel() -> Command {
    Command::CancelGesture {
        tool: "sample".to_owned(),
    }
}

/// A tool whose `available` panics while its `trigger` is on, as a tool's bug may
/// make it, so a change reaches the bug (decision 30). Its `level` defaults to the
/// photo's width, which its preset row's one option writes, and `later` is not ported.
pub(super) struct Touchy;

static TOUCHY: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "touchy",
        &[Tab {
            id: None,
            rows: &[
                Row::Preset {
                    preset: "look",
                    style: ChoiceStyle::List,
                    end: &[],
                },
                Row::Slider(Slider::new("level")),
                Row::Toggle {
                    control: "trigger",
                    end: &[],
                },
                Row::Toggle {
                    control: "later",
                    end: &[],
                },
            ],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &[
        Control {
            id: "level",
            kind: ControlKind::Number {
                min: 0.0,
                max: 1000.0,
                step: 1.0,
                default: 0.0,
            },
            unit: None,
            unported: false,
        },
        Control {
            id: "trigger",
            kind: ControlKind::Bool { default: false },
            unit: None,
            unported: false,
        },
        Control {
            id: "later",
            kind: ControlKind::Bool { default: false },
            unit: None,
            unported: true,
        },
    ],
    preset_rows: &[PresetRow {
        id: "look",
        options: &["photo"],
        controls: &["level"],
        pickers: &[],
        follows: false,
        typed: &[],
        custom: false,
        listed: false,
        layout: apertrust_tools::PresetLayout::PLAIN,
    }],
    views: &[],
    pickers: &[],
    facts: None,
};

/// [`Touchy`]'s level for `image`: its width.
fn photo_level(image: &ImageContext) -> Controls {
    let mut values = Controls::new();
    values.set("level", ControlValue::Number(image.width as f32));
    values
}

impl ProcessingTool for Touchy {
    fn definition(&self) -> &'static ProcessingDefinition {
        &TOUCHY
    }

    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        let mut defaults = TOUCHY.defaults();
        defaults.set("level", photo_level(image).get("level").unwrap().clone());
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn preset(&self, _: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        (option == "photo").then(|| photo_level(image))
    }

    fn available(&self, _: &str, values: &Controls, _: &ImageContext) -> bool {
        assert!(!values.flag("trigger"), "a bug in availability");
        true
    }
}

/// An edit [`Sample`]'s brightness at 0.5 sets, as `build` writes it.
pub(super) fn brightened(build: &str) -> String {
    let mut edit = Edit::default();
    edit.set_control(
        &Sample,
        "brightness",
        ControlValue::Number(0.5),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    sidecar::to_xml(&edit, OPERATIONS, &[&Sample], build)
}

/// [`brightened`] as version 2 writes it, a log of its one step.
pub(super) fn brightened_log(build: &str) -> String {
    let tools: &[&dyn ProcessingTool] = &[&Sample];
    let loaded = sidecar::from_xml(&brightened(build), OPERATIONS, tools, &[]).unwrap();
    let (log, clocks) = (&loaded.log, loaded.clocks());
    sidecar::log_xml(&loaded.file, log, clocks, (OPERATIONS, tools), build)
}

/// The commands the frame in `events` includes.
pub(super) fn frame_through(events: &[Event]) -> u64 {
    events
        .iter()
        .find_map(|e| match e {
            Event::Frame(frame) => Some(frame.through),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a frame in {events:?}"))
}

/// The frame in `events`, its pixels read back, which waits for the GPU, and the
/// commands it includes.
pub(super) fn frame_pixels(gpu: &GpuContext, events: &[Event]) -> (Vec<[f32; 4]>, u64) {
    let through = frame_through(events);
    (bytemuck::pod_collect_to_vec(&frame(gpu, events)), through)
}

impl Driven {
    /// A turn with no command, as the engine thread's loop takes one once nothing waits:
    /// the fitted frame a detail frame went out without, if any (decision 99).
    pub(super) fn idle_turn(&mut self) -> Vec<Event> {
        self.idle_turn_waiting(|| false)
    }

    /// [`Self::idle_turn`], a command waiting where `waiting` says so each time the turn
    /// asks, as the loop asks its inbox.
    pub(super) fn idle_turn_waiting(&mut self, mut waiting: impl FnMut() -> bool) -> Vec<Event> {
        self.engine.turn(Vec::new(), None, &mut waiting)
    }

    /// The scopes' readings still on their way, picked up as the thread picks them up,
    /// looking at the GPU between commands.
    pub(super) fn readings(&mut self) -> Vec<Reading> {
        let start = Instant::now();
        let mut readings = Vec::new();
        loop {
            for event in self.engine.scopes() {
                match event {
                    Event::Scopes(reading) => readings.push(reading),
                    event => panic!("{event:?}"),
                }
            }
            if !self.engine.scopes.reading() {
                return readings;
            }
            assert!(start.elapsed() < TEST_WAIT, "no reading");
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// The pickers' readings still on their way, picked up as the thread picks them up,
    /// looking at the GPU between commands.
    pub(super) fn picked(&mut self) -> Vec<Event> {
        let start = Instant::now();
        let mut events = Vec::new();
        loop {
            events.extend(self.engine.picked());
            if !self.engine.pickers.pending() {
                return events;
            }
            assert!(start.elapsed() < TEST_WAIT, "no reading");
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

/// The raw.pixls.us corpus's Canon EOS 5D Mark IV sample, where
/// `tools/fetch-raw-corpus.sh` puts it or under `APERTRUST_RAW_CORPUS`.
pub(super) fn corpus_raw() -> PathBuf {
    let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    );
    corpus.join("Canon/EOS 5D Mark IV/B13A0729.CR2")
}

pub(super) fn pixels(gpu: &GpuContext, frame: &Frame) -> Vec<u8> {
    read_buffer(gpu, &frame.buffer, frame.buffer.size()).expect("it reads back")
}

// The session's jobs (decision 57), their test caller a synthetic GPU job beside a
// viewport. Nothing here races on time: a step that must hold the engine thread waits
// for the test's permit, a body that must wait for its go waits through its context,
// and the test waits for what a job or the session tells it.

/// What synthetic jobs have told the test so far, waited for by what it needs.
pub(super) struct Heard {
    receiver: Receiver<Told>,
    pub(super) seen: Vec<Told>,
}

impl Heard {
    pub(super) fn start() -> (mpsc::Sender<Told>, Heard) {
        let (told, receiver) = mpsc::channel();
        let seen = Vec::new();
        (told, Heard { receiver, seen })
    }

    /// Waits until `told` has been heard.
    pub(super) fn until(&mut self, told: &Told) {
        while !self.seen.contains(told) {
            let next = self
                .receiver
                .recv_timeout(TEST_WAIT)
                .unwrap_or_else(|_| panic!("still waiting for {told:?}, heard {:?}", self.seen));
            self.seen.push(next);
        }
    }

    /// Every step begun so far, in order.
    pub(super) fn steps(&mut self) -> Vec<(&'static str, usize)> {
        self.seen.extend(self.receiver.try_iter());
        self.seen
            .iter()
            .filter_map(|told| match told {
                Told::Began(label, step) => Some((*label, *step)),
                _ => None,
            })
            .collect()
    }

    /// How many of `label`'s steps have begun so far.
    pub(super) fn began(&mut self, label: &str) -> usize {
        self.steps().iter().filter(|(own, _)| *own == label).count()
    }

    /// Waits for `count` ends of `label`'s tasks, and returns them in the order told.
    pub(super) fn ends(&mut self, label: &str, count: usize) -> Vec<Result<usize, TaskError>> {
        let ends = |seen: &[Told]| -> Vec<Result<usize, TaskError>> {
            seen.iter()
                .filter_map(|told| match told {
                    Told::Ended(own, end) if *own == label => Some(end.clone()),
                    _ => None,
                })
                .collect()
        };
        while ends(&self.seen).len() < count {
            let next = self
                .receiver
                .recv_timeout(TEST_WAIT)
                .unwrap_or_else(|_| panic!("still waiting for {label}, heard {:?}", self.seen));
            self.seen.push(next);
        }
        ends(&self.seen)
    }
}

pub(super) fn job_of(event: &JobEvent) -> JobId {
    event.job()
}

/// The job the command numbered `command` started, and its events so far, in order.
pub(super) fn of_job(events: &[Event], command: u64) -> Option<(JobId, Vec<JobEvent>)> {
    let job = events.iter().find_map(|e| match e {
        Event::Job {
            event: JobEvent::Added { job, .. },
            command: Some(started),
        } if *started == command => Some(*job),
        _ => None,
    })?;
    let own = events.iter().filter_map(|e| match e {
        Event::Job { event, .. } if job_of(event) == job => Some(event.clone()),
        _ => None,
    });
    Some((job, own.collect()))
}

/// Reads the session's events into `events` until the job the command numbered
/// `command` started has sent one that `last` accepts; that job and its events.
pub(super) fn follow(
    session: &Session,
    wakes: &Receiver<()>,
    events: &mut Vec<Event>,
    command: u64,
    last: impl Fn(&JobEvent) -> bool,
) -> (JobId, Vec<JobEvent>) {
    loop {
        if let Some((job, own)) = of_job(events, command)
            && own.iter().any(&last)
        {
            return (job, own);
        }
        wakes
            .recv_timeout(TEST_WAIT)
            .expect("the session answers in time");
        events.extend(session.events());
    }
}

pub(super) fn ended(event: &JobEvent) -> bool {
    matches!(event, JobEvent::Ended { .. })
}

pub(super) fn frame_after(sent: u64) -> impl Fn(&Event) -> bool {
    move |e: &Event| matches!(e, Event::Frame(frame) if frame.through >= sent)
}

/// A session with the synthetic photo open beside its jobs, its first frame shown.
pub(super) fn beside_a_viewport(gpu: &GpuContext, path: &Path) -> (Session, Receiver<()>) {
    let (session, wakes) = start_with(gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 64,
        height: 48,
    });
    open_live(&session, &wakes, path);
    let sent = session.send(set("brightness", ControlValue::Number(0.5), false));
    until(&session, &wakes, frame_after(sent));
    (session, wakes)
}

/// The error the command numbered `command` was refused with, among `events`.
pub(super) fn refusal(events: &[Event], command: u64) -> Option<&SessionError> {
    events.iter().find_map(|e| match e {
        Event::Failed(SessionError::Refused { command: c, error }) if *c == command => {
            Some(&**error)
        }
        _ => None,
    })
}

/// A folder of its own holding two raws and a subfolder, and a path in it, which
/// [`remove`] takes.
pub(super) fn photo_folder(name: &str) -> (PathBuf, PathBuf) {
    let path = scratch(name);
    let folder = path.parent().unwrap().to_owned();
    for raw in ["B.ARW", "A.ARW"] {
        std::fs::write(folder.join(raw), [0u8; 4]).unwrap();
    }
    std::fs::create_dir(folder.join("Day 1")).unwrap();
    (folder, path)
}

pub(super) fn open_folder(folder: &Path) -> Command {
    Command::Library(LibraryCommand::Open(library::Source::Folder(
        folder.to_owned(),
    )))
}

/// The library's events among `events` about the open numbered `open`.
pub(super) fn library_of(events: &[Event], open: u64) -> Vec<&LibraryEvent> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Library(event) if event.open() == open => Some(event),
            _ => None,
        })
        .collect()
}

/// The open photo's edit, as the session holds it.
pub(super) fn edit(driven: &Driven) -> Edit {
    driven.engine.open.as_ref().unwrap().edit.clone()
}

/// The one `History` among `events`.
pub(super) fn history(events: &[Event]) -> &History {
    let mut histories = events.iter().filter_map(|event| match event {
        Event::History(history) => Some(history),
        _ => None,
    });
    let history = histories.next().expect("a History");
    assert!(histories.next().is_none(), "one History in {events:?}");
    history
}

/// The photo's `.apxmp` as written, once the writer is done.
pub(super) fn file(driven: &Driven, path: &Path) -> sidecar::Edits {
    driven.writes();
    let xml = std::fs::read_to_string(sidecar::path_for(path)).unwrap();
    sidecar::Edits::parse(&xml, 0).unwrap()
}

/// What Undo would do, as the turn's `History` says.
pub(super) fn undo(events: &[Event]) -> Option<Move> {
    events.iter().rev().find_map(|event| match event {
        Event::History(history) => Some(history.undo),
        _ => None,
    })?
}

pub(super) fn rated(stars: u8, rejected: bool, labels: u8) -> Rating {
    Rating {
        stars,
        rejected,
        labels,
    }
}

/// A switched tool on, with `control` at `value`.
pub(super) fn on(control: &str, value: f32) -> ToolValues {
    let mut values = ToolValues::new();
    values.set(control, ControlValue::Number(value));
    values.set_enabled(true);
    values
}

/// What another program writes beside the session, as `apertrust-cli edit` would: Grain at
/// `strength` and, where `styled`, the style Other applied on Soften, as one change at a
/// clock a minute after the file's last, its sidecar read and written with `tools`.
pub(super) fn write_elsewhere(
    path: &Path,
    tools: &'static [&'static dyn ProcessingTool],
    (tool, values): (&dyn ProcessingTool, ToolValues),
    styled: bool,
) {
    let read = sidecar::read(&sidecar::path_for(path), OPERATIONS, tools, &[]).unwrap();
    let mut log = read.log.clone();
    let last = (log.steps().iter().map(|step| step.clock)).max();
    let clock = Clock::at(
        last.map_or(0, |last| last.when) + 60_000,
        None,
        "00000000".parse().unwrap(),
    );
    let mut edit = log.fold();
    let image = testing::image();
    (edit.set_tool(tool, &values, &image, &Base::new(OPERATIONS, &image))).unwrap();
    if styled {
        (edit.set_tool(
            &Soften,
            &on("mix", 20.0),
            &image,
            &Base::new(OPERATIONS, &image),
        ))
        .unwrap();
    }
    let changes = crate::history::Change::between(&log.fold(), &edit, &[]);
    log.add_change(
        changes,
        StepSource::Style,
        Some(Note::style("Other")),
        None,
        clock,
    );
    if styled {
        let other = AppliedStyle {
            name: "Other".to_owned(),
            file: "Other.apstyle".to_owned(),
            tools: vec![StyleTool {
                tool: "soften".to_owned(),
                before: ToolValues::new(),
                after: on("mix", 20.0),
            }],
        };
        let list = crate::history::on_top(log.styles(), other);
        log.hold_styles(list);
    }
    let mut clocks = read.clocks().to_vec();
    crate::history::advance(&mut clocks, clock);
    let path = sidecar::path_for(path);
    sidecar::write_log(&path, &read.file, &log, &clocks, (OPERATIONS, tools), "cli").unwrap();
}

/// The bits of a reading's statistics, compared exactly.
pub(super) fn bits(stats: &Stats) -> [[u32; 4]; 3] {
    [stats.mean, stats.min, stats.max].map(|v| v.map(f32::to_bits))
}

pub(super) fn hide(tool: &str, hidden: bool) -> Command {
    Command::Hide {
        tool: tool.to_owned(),
        hidden,
    }
}

/// White balance, Exposure and Colour calibration: darktable has the first on by default and
/// applies the other two to a new raw as its workflow's presets.
pub(super) const DEFAULTS: &[&dyn ProcessingTool] = &[&WhiteBalance, &Exposure, &ColourCalibration];

/// Grain, Soften and Vignetting, each switched, so a style turns it on.
pub(super) const TOOLS: &[&dyn ProcessingTool] = &[&Grain, &Soften, &Vignetting];

/// The photo the tests' copied edits come from, by its file name.
pub(super) const COPIED_FROM: &str = "IMG_2041.ARW";

/// A camera card of a test's own, `EOS_DIGITAL`, its folder taken for a volume's mount point
/// (`apertrust_library::testing::mount`), with `DCIM/100CANON`, where the synthetic photo
/// opens as `photo`. Removed, and taken for one no more, as it is dropped.
pub(super) struct Card {
    root: PathBuf,
    pub(super) photo: PathBuf,
}

impl Card {
    pub(super) fn new(name: &str) -> Card {
        let root = scratch(name).with_file_name("EOS_DIGITAL");
        let folder = root.join("DCIM/100CANON");
        std::fs::create_dir_all(&folder).unwrap();
        apertrust_library::testing::mount(&root);
        Card {
            root,
            photo: folder.join("synthetic.ARW"),
        }
    }

    /// The names of the files in the folder of photos, in order.
    pub(super) fn files(&self) -> Vec<String> {
        let folder = self.photo.parent().unwrap();
        let mut names: Vec<String> = (std::fs::read_dir(folder).unwrap())
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        apertrust_library::testing::unmount(&self.root);
        remove(&self.root);
    }
}
