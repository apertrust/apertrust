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

//! `Command::FreeMemory` (decision 122): the open photo's detail dropped and its fitted
//! pipeline trimmed to its kernels and the raw stage's output, last in its turn, rendering
//! nothing and keeping the frame shown; the next render building them again, its frames
//! those of a session that never freed.

use apertrust_base::cache::{Cache, Limit, THUMBNAILS};

use crate::view::{View, ViewScale};

use super::*;

fn zoom(scale: ViewScale, centre: [f32; 2]) -> Command {
    Command::View(View { scale, centre })
}

/// One turn of the engine thread over `commands`, as its loop takes them.
fn turn(driven: &mut Driven, commands: impl IntoIterator<Item = Command>) -> Vec<Event> {
    let batch = (commands.into_iter())
        .map(|command| (Instant::now(), command))
        .collect();
    driven.engine.turn(batch, None, &mut || false)
}

/// The frames among `events`, by their buffers' bytes, an overview's after its frame's.
fn shown(gpu: &GpuContext, events: &[Event]) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let read = |buffer: &wgpu::Buffer| read_buffer(gpu, buffer, buffer.size()).expect("it reads");
    let frame = (events.iter().rev()).find_map(|event| match event {
        Event::Frame(frame) => Some(frame),
        _ => None,
    })?;
    let overview = (frame.overview.as_ref()).map(|overview| read(&overview.buffer));
    Some((read(&frame.buffer), overview))
}

/// The open photo's viewport: what it holds as its pipelines.
fn viewport(driven: &Driven) -> &render::Viewport {
    &driven.engine.open.as_ref().expect("a photo open").viewport
}

/// The passes `events`' frames ran, by their labels.
fn ran(events: &[Event]) -> Vec<&'static str> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Frame(frame) => Some(frame.timings.passes.iter().map(|(name, _)| *name)),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Zoomed past Fit, freeing drops the detail and trims the fitted pipeline to the raw
/// stage's output, demosaic's image, with its kernels; it renders nothing, sends nothing,
/// and the session keeps the frame shown in its display buffers.
#[test]
fn freeing_keeps_the_raw_stage_s_output_and_the_frame_shown() {
    let path = scratch("free-memory-kept");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    turn(&mut driven, [zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    turn(&mut driven, []);
    let (kernels, demosaiced) = {
        let fitted = viewport(&driven)
            .pipeline
            .as_ref()
            .expect("the fitted pipeline");
        let (image, _) = fitted.demosaiced().expect("demosaic's image");
        (fitted.kernels(), image.buffer().size())
    };
    assert!(viewport(&driven).detail.is_some());
    let shown = driven.engine.display.as_ref().map(|display| {
        let published = display.buffers[display.published].clone();
        (published, display.through)
    });
    let compiled = driven.engine.seams.compiled;

    let events = turn(&mut driven, [Command::FreeMemory]);
    assert!(events.is_empty(), "{events:?}");
    let freed = viewport(&driven);
    assert!(freed.pipeline.is_none() && freed.detail.is_none());
    let trimmed = freed.trimmed.as_ref().expect("what the pipeline kept");
    assert_eq!(trimmed.bytes(), demosaiced);
    // The fitted pipeline's kernels and the detail's.
    assert!(trimmed.kernels().len() > kernels);
    // The session's kernels are the photo's, for the next should this one close.
    assert_eq!(driven.engine.kernels.len(), trimmed.kernels().len());
    let kept = driven.engine.display.as_ref().map(|display| {
        let published = display.buffers[display.published].clone();
        (published, display.through)
    });
    assert!(kept == shown, "the display buffers kept");
    // Freeing again has nothing more to free.
    let events = turn(&mut driven, [Command::FreeMemory]);
    assert!(events.is_empty(), "{events:?}");
    assert!(viewport(&driven).trimmed.is_some());
    assert_eq!(driven.engine.seams.compiled, compiled);
    remove(&path);
}

/// After a free, a change renders again from the raw stage's output it kept, compiling
/// nothing the photo compiled before, and every frame, the detail's and the fitted one's, is a session's that never
/// freed, at 100% and at Fit.
#[test]
fn the_next_render_builds_again_from_the_raw_stage_s_output() {
    let path = scratch("free-memory-again");
    let other = scratch("free-memory-reference");
    let mut freed = Driven::new(&[&Sample]);
    let mut reference = Driven::new(&[&Sample]);
    // A pass of the raw stage, demosaic's by its entry points.
    let raw_stage = |pass: &str| {
        ["rawprepare", "temperature"].contains(&pass)
            || ["ppg_", "rcd_", "amaze_", "lmmse_"]
                .iter()
                .any(|entry| pass.starts_with(entry))
    };
    // The first frame runs the raw stage, demosaic among it.
    let first = ran(&freed.open(&path));
    assert!(
        first
            .iter()
            .any(|pass| raw_stage(pass) && pass.contains('_')),
        "{first:?}"
    );
    reference.open(&other);
    let steps = [
        vec![zoom(ViewScale::Factor(1.0), [0.6, 0.4])],
        vec![set("brightness", ControlValue::Number(0.5), true)],
        vec![zoom(ViewScale::Factor(1.0), [0.2, 0.6])],
        vec![zoom(ViewScale::Fit, [0.5, 0.5])],
        vec![set("brightness", ControlValue::Number(-0.25), true)],
    ];
    for commands in steps {
        turn(&mut freed, [Command::FreeMemory]);
        assert!(viewport(&freed).trimmed.is_some());
        let compiled = (freed.engine.seams.compiled, reference.engine.seams.compiled);
        let mut events = turn(&mut freed, commands.clone());
        events.extend(turn(&mut freed, []));
        let mut expected = turn(&mut reference, commands.clone());
        expected.extend(turn(&mut reference, []));
        let passes = ran(&events);
        assert!(!passes.is_empty(), "{commands:?} renders");
        // The raw stage's output kept: no pass of the raw stage runs again.
        assert!(!passes.iter().any(|pass| raw_stage(pass)), "{passes:?}");
        // Its kernels kept: it compiles only what the session that never freed does.
        assert_eq!(
            freed.engine.seams.compiled - compiled.0,
            reference.engine.seams.compiled - compiled.1,
            "{commands:?}"
        );
        // A pipeline built again renders the fitted frame with the detail's, where the
        // session that never freed renders it a turn later: the last frames are the same.
        let (got, want) = (shown(&freed.gpu, &events), shown(&reference.gpu, &expected));
        assert!(want.is_some() && got == want, "{commands:?}");
    }
    remove(&path);
    remove(&other);
}

/// A free in the batch of a change frees after the change's frame, and after the fitted
/// frame that follows the detail, rendered in the same turn: nothing is left owed to
/// render the pipeline again.
#[test]
fn freeing_comes_after_the_turn_s_frames() {
    let path = scratch("free-memory-last");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    turn(&mut driven, [zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    turn(&mut driven, []);
    let events = turn(
        &mut driven,
        [
            set("brightness", ControlValue::Number(0.5), true),
            Command::FreeMemory,
        ],
    );
    let frames: Vec<&Frame> = (events.iter())
        .filter_map(|event| match event {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .collect();
    assert_eq!(
        frames.len(),
        2,
        "the detail and the fitted frame: {events:?}"
    );
    assert!(frames[1].overview.is_some());
    assert!(driven.engine.view.overview_behind.is_none());
    assert!(viewport(&driven).pipeline.is_none() && viewport(&driven).trimmed.is_some());
    // Nothing is owed: the next turn renders nothing.
    let events = turn(&mut driven, []);
    assert!(ran(&events).is_empty(), "{events:?}");
    remove(&path);
}

/// A free is no command on the edit: a gesture under way stays under way, and its release
/// after completes it as one change.
#[test]
fn freeing_leaves_a_gesture_under_way() {
    let path = scratch("free-memory-gesture");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    turn(
        &mut driven,
        [set("brightness", ControlValue::Number(0.25), false)],
    );
    turn(&mut driven, [Command::FreeMemory]);
    assert!(
        driven
            .engine
            .open
            .as_ref()
            .is_some_and(|open| open.gesture.is_some())
    );
    let events = turn(
        &mut driven,
        [set("brightness", ControlValue::Number(0.5), true)],
    );
    assert!(failures(&events).is_empty(), "{events:?}");
    let history = (events.iter())
        .find_map(|event| match event {
            Event::History(history) => Some(history),
            _ => None,
        })
        .expect("the change's history");
    let defaults = history
        .steps
        .iter()
        .filter(|step| step.source == StepSource::Default);
    assert_eq!(history.steps.len() - defaults.count(), 1, "{history:?}");
    remove(&path);
}

/// After a free, a tool's picker turned on with no change to the edit still gets its
/// reading: the frame that builds the pipeline again measures it, and its pick is applied.
#[test]
fn a_picker_turned_on_after_a_free_gets_its_reading() {
    let path = scratch("free-memory-picker");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    turn(&mut driven, [Command::FreeMemory]);
    assert!(viewport(&driven).pipeline.is_none());
    let on = Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "sample",
            mode: "brightness",
        },
        area: true,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    });
    let mut events = turn(&mut driven, [on]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(viewport(&driven).pipeline.is_some(), "built again");
    let start = Instant::now();
    loop {
        events.extend(driven.engine.picked());
        if !driven.engine.pickers.pending() {
            break;
        }
        assert!(start.elapsed() < TEST_WAIT, "no reading");
        std::thread::sleep(POLL_INTERVAL);
    }
    let read = (events.iter()).any(|event| {
        matches!(event, Event::Picker { reading: Some(reading), .. } if reading.tool.is_some())
    });
    assert!(read, "{events:?}");
    // The pick applied: exposure's output under the area brought to middle grey.
    let applied = (events.iter().rev()).find_map(|event| match event {
        Event::Values(values) => Some(values),
        _ => None,
    });
    let brightness = applied.map(|values| &control(values, "sample", "brightness").value);
    assert!(
        matches!(brightness, Some(ControlValue::Number(value)) if *value != 0.0),
        "{events:?}"
    );
    remove(&path);
}

/// After a free, a reading Adjust photo mode's place moved with no change to the edit
/// still gets its reading (decision 139): the frame that builds the pipeline again counts
/// it at the place.
#[test]
fn a_place_moved_after_a_free_gets_its_reading() {
    use apertrust_tools::processing::tone_equalizer::ToneEqualizer;
    let path = scratch("free-memory-place");
    let mut driven = Driven::new(&[&ToneEqualizer]);
    driven.open(&path);
    let adjust = Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::Tool {
            tool: "tone_equalizer",
            mode: "adjust_on_the_photo",
        },
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    });
    let equalize = Command::SetControl {
        tool: "tone_equalizer".into(),
        control: "ev_minus_4".into(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    let events = driven.run([equalize, adjust]);
    assert!(failures(&events).is_empty(), "{events:?}");
    turn(&mut driven, [Command::FreeMemory]);
    assert!(viewport(&driven).pipeline.is_none());
    let pointer = Command::PhotoMode(PhotoModeCommand::Pointer {
        at: Some([0.5, 0.5]),
    });
    let mut events = turn(&mut driven, [pointer]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(viewport(&driven).pipeline.is_some(), "built again");
    let start = Instant::now();
    loop {
        events.extend(driven.engine.readout_readings());
        if !driven.engine.readouts.reading() {
            break;
        }
        assert!(start.elapsed() < TEST_WAIT, "no reading");
        std::thread::sleep(POLL_INTERVAL);
    }
    driven.engine.tell_photo_mode(&mut events);
    let read = (events.iter().rev()).find_map(|event| match event {
        Event::PhotoMode { on, .. } => Some(on.as_ref()?.reading.as_ref()?.pointer?.stats),
        _ => None,
    });
    assert!(matches!(read, Some(Some(_))), "{events:?}");
    remove(&path);
}

/// How long a test waits for a thumbnail's still, far less than [`TEST_WAIT`]: one that
/// never comes fails rather than hangs.
const STILL_WAIT: Duration = Duration::from_secs(30);

/// A change saved, then a free, then the photo closed: the thumbnail the change owes is
/// written with the edit, its still started as the pipeline is freed, before it goes.
#[test]
fn the_thumbnail_a_change_owes_is_made_through_a_free() {
    let path = scratch("free-memory-thumbnail");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let mut driven = Driven::new(&[&Sample]);
    let cache = Arc::new(Cache::create(path.parent().unwrap().join("cache")).unwrap());
    driven.engine.cache = Some(Upkeep::start(
        CacheOptions {
            cache: cache.clone(),
            limit: Limit::Unlimited,
        },
        &driven.engine.jobs.control,
        Arc::new(|| {}),
        Arc::new(AtomicBool::new(false)),
    ));
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(1.1), true)]);
    driven.engine.writer.flush(None);
    turn(&mut driven, [Command::FreeMemory]);
    assert!(viewport(&driven).pipeline.is_none());
    driven.run([Command::Close]);
    driven.engine.writer.flush(None);
    let hash = library::edit_hash(&std::fs::read(sidecar::path_for(&path)).unwrap());
    let written = |cache: &Cache| {
        (library::THUMBNAIL_SIZES.iter()).all(|&size| {
            let version = cache.version(THUMBNAILS, &slot_of(&path, size)).unwrap();
            version.is_some_and(|version| library::rendered_matches(&version, &hash))
        })
    };
    let deadline = Instant::now() + STILL_WAIT;
    while !written(&cache) {
        for item in driven.inbox.try_iter() {
            if let Inbox::Task(waiting) = item {
                driven.engine.jobs.background.add(waiting);
            }
        }
        driven.engine.jobs.step(&driven.gpu);
        assert!(Instant::now() < deadline, "the edit's thumbnail written");
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(driven);
    remove(&path);
}

/// Sample, Exposure's stand-in, before the tone equalizer, whose whole-image round a drag
/// of Sample's brightness at 100% leaves pending (decision 99).
static WITH_TONE_EQUALIZER: [&dyn ProcessingTool; 2] = [
    &Sample,
    &apertrust_tools::processing::tone_equalizer::ToneEqualizer,
];

/// A free is neutral to a gesture under way: alone, or with a change of the drag, it never
/// renders the detail the drag left pending, which it would drop at once.
#[test]
fn a_free_mid_drag_renders_no_pending_detail() {
    let path = scratch("free-memory-pending");
    let dragged = || dragged_at_100(&path);
    // Alone: nothing rendered, the gesture still under way.
    let mut driven = dragged();
    let events = turn(&mut driven, [Command::FreeMemory]);
    assert!(ran(&events).is_empty(), "{events:?}");
    let open = driven.engine.open.as_ref();
    assert!(open.is_some_and(|open| open.gesture.is_some()));
    drop(driven);
    // With a change of the drag: the fitted frame alone, as the drag's changes render.
    let mut driven = dragged();
    let events = turn(&mut driven, [brightness(0.7), Command::FreeMemory]);
    assert!(pending(&events), "{events:?}");
    remove(&path);
}

/// Sample's brightness, as a drag sends it.
fn brightness(value: f32) -> Command {
    set("brightness", ControlValue::Number(value), false)
}

/// Whether `events` hold a frame that leaves the detail pending.
fn pending(events: &[Event]) -> bool {
    (events.iter()).any(|e| matches!(e, Event::Frame(frame) if frame.detail_pending))
}

/// A session of the synthetic photo at `path`, zoomed to 100%, whose drag of Sample's
/// brightness, upstream of the tone equalizer, left the detail pending at 0.6.
fn dragged_at_100(path: &Path) -> Driven {
    let mut driven = Driven::new(&WITH_TONE_EQUALIZER);
    driven.open(path);
    let tone_equalizer = Command::SetControl {
        tool: "tone_equalizer".into(),
        control: "smoothing_size".into(),
        value: ControlValue::Number(10.0),
        done: true,
    };
    turn(&mut driven, [tone_equalizer]);
    turn(&mut driven, [zoom(ViewScale::Factor(1.0), [0.4, 0.6])]);
    turn(&mut driven, []);
    let events = turn(&mut driven, [brightness(0.6)]);
    assert!(pending(&events), "{events:?}");
    driven
}

/// A free mid-drag takes the pending detail, but not the render it owes: the drag's
/// release, at the value already set, so no change of the edit, renders the detail, as it
/// does with no free.
#[test]
fn a_detail_freed_while_pending_renders_at_the_drag_s_end() {
    let path = scratch("free-memory-pending-end");
    let mut driven = dragged_at_100(&path);
    turn(&mut driven, [Command::FreeMemory]);
    assert!(viewport(&driven).detail.is_none());
    let release = set("brightness", ControlValue::Number(0.6), true);
    let events = turn(&mut driven, [release]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frames: Vec<&Frame> = (events.iter())
        .filter_map(|event| match event {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .collect();
    // The detail's frame, at 100% and no longer pending.
    let detail = frames.iter().find(|frame| frame.place.scale == 1.0);
    assert!(
        detail.is_some_and(|frame| !frame.detail_pending),
        "{events:?}"
    );
    assert!(viewport(&driven).detail.is_some());
    // Nothing is owed after it.
    assert_eq!(driven.engine.detail_pending(), None);
    remove(&path);
}

/// A drag released as the app leaves the screen, its completing change in the batch of
/// the free that follows it: the writer reports the edit saved through that change, the
/// signal a client waits for before the system may end its process.
#[test]
fn a_change_completed_beside_a_free_is_reported_saved() {
    let path = scratch("free-memory-saved");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.writes();
    turn(
        &mut driven,
        [set("brightness", ControlValue::Number(0.25), false)],
    );
    let before = driven.engine.applied;
    turn(
        &mut driven,
        [
            set("brightness", ControlValue::Number(0.5), true),
            Command::FreeMemory,
        ],
    );
    let sidecar = sidecar::path_for(&path);
    let released = before + 1;
    let writes = driven.writes();
    let saved = (writes.iter()).any(|event| {
        matches!(event, Event::Saved { path, through } if *path == sidecar && *through >= released)
    });
    assert!(saved, "{writes:?}");
    assert!(viewport(&driven).trimmed.is_some());
    remove(&path);
}

/// With no photo open, a free does nothing.
#[test]
fn freeing_with_no_photo_does_nothing() {
    let mut driven = Driven::new(&[&Sample]);
    let events = turn(&mut driven, [Command::FreeMemory]);
    assert!(events.is_empty(), "{events:?}");
    assert!(driven.engine.open.is_none());
}

/// On Metal a measured budget, and its ceiling, are read again at each turn, before any
/// plan (decision 117); one given, with nothing to read again, stays as given. Elsewhere
/// nothing is measured to read again.
#[test]
fn a_turn_reads_a_metal_budget_again() {
    let gpu = gpu();
    let metal = gpu.adapter.get_info().backend == wgpu::Backend::Metal;
    let outside = crate::memory::measured(&gpu).reread;
    assert_eq!(outside.is_some(), metal);
    for (reread, again) in [(outside, metal), (None, false)] {
        let view = ViewOptions {
            budget: 64 << 10,
            reread,
            ..ViewOptions::default()
        };
        let mut driven = Driven::on(gpu.clone(), &[&Sample], view);
        turn(&mut driven, []);
        let read = (driven.engine.limits.budget, driven.engine.view.ceiling);
        assert_eq!(
            (read.0 != 64 << 10, read.1.is_some()),
            (again, again),
            "{reread:?}"
        );
    }
}

/// A budget read again within the dead band of the one in use leaves both it and the
/// ceiling, all the zoomed detail's tile search keys its memo by of the memory, as they
/// are; one that moves past it, either way, replaces both (decision 117).
#[test]
fn a_budget_read_again_within_the_dead_band_is_kept() {
    use crate::memory::{DEAD_BAND, Memory};
    const MIB: u64 = 1 << 20;
    let (budget, ceiling) = (5000 * MIB, Some(6000 * MIB));
    let view = ViewOptions {
        budget,
        ceiling,
        ..ViewOptions::default()
    };
    let mut driven = Driven::on(gpu(), &[&Sample], view);
    let read = |budget: u64| Memory {
        budget,
        ceiling: Some(budget + 1000 * MIB),
        reread: Some(0),
    };
    let in_use = |driven: &Driven| (driven.engine.limits.budget, driven.engine.view.ceiling);
    for kept in [budget + DEAD_BAND - 1, budget - DEAD_BAND + 1, budget + MIB] {
        driven.engine.take_memory(read(kept));
        assert_eq!(in_use(&driven), (budget, ceiling), "{kept}");
    }
    for taken in [budget + DEAD_BAND, budget - DEAD_BAND] {
        driven.engine.take_memory(read(taken));
        assert_eq!(in_use(&driven), (taken, Some(taken + 1000 * MIB)));
        driven.engine.take_memory(read(budget));
        assert_eq!(in_use(&driven), (budget, Some(budget + 1000 * MIB)));
    }
}

/// Where the GPU has no memory for the untiled fitted plan's buffers, demosaic's
/// full-resolution image goes first: the photo's plans are made from then on tiled, within
/// a byte less than them, and the frame renders, the untiled one's bit for bit, with no
/// failure; an edit keeps to that, and so does a smaller viewport, whose untiled plan
/// would be smaller (decision 14; `docs/engine.md`, Budget).
#[test]
fn a_fitted_build_out_of_memory_tiles_the_viewport() {
    for name in ["photo.ARW", "xtrans.ARW"] {
        let path = scratch("fitted-out-of-memory").with_file_name(name);
        let mut whole = Driven::new(&[&Sample]);
        let events = whole.open(&path);
        let expected = frame(&whole.gpu, &events);
        let (bytes, _, _) = taken(&whole);
        let mut driven = Driven::new(&[&Sample]);
        driven.engine.seams.fitted_out_of_memory = true;
        let events = driven.open(&path);
        assert!(failures(&events).is_empty(), "{name}: {events:?}");
        assert!(!driven.engine.seams.fitted_out_of_memory, "{name}");
        assert_eq!(viewport(&driven).short_of_memory, Some(bytes - 1), "{name}");
        let tiled = |driven: &Driven| {
            let pipeline = viewport(driven).pipeline.as_ref().expect("a pipeline");
            pipeline.plan().tiled.is_some()
        };
        assert!(tiled(&driven), "{name}");
        assert!(frame(&driven.gpu, &events) == expected, "{name}");
        let change = || set("brightness", ControlValue::Number(0.5), false);
        let (edited, again) = (whole.run([change()]), driven.run([change()]));
        assert!(failures(&again).is_empty(), "{name}: {again:?}");
        assert!(tiled(&driven), "{name}");
        assert!(
            frame(&driven.gpu, &again) == frame(&whole.gpu, &edited),
            "{name}"
        );
        let smaller = Command::Resize {
            width: 20,
            height: 20,
        };
        let again = driven.run([smaller]);
        assert!(failures(&again).is_empty(), "{name}: {again:?}");
        assert!(tiled(&driven), "{name}");
        remove(&path);
    }
}

/// Zoomed, the detail kept goes with the untiled fitted pipeline that found no memory,
/// since it reads demosaic's full-resolution image as its source: the tiled build after
/// it makes its buffers beside no detail, and the frame's detail is built again after it.
#[test]
fn a_fitted_build_out_of_memory_zoomed_drops_the_detail_first() {
    let path = scratch("fitted-out-of-memory-zoomed");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    turn(&mut driven, [zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    turn(&mut driven, []);
    assert!(viewport(&driven).detail.is_some());
    driven.engine.seams.fitted_beside_detail.clear();
    driven.engine.seams.fitted_out_of_memory = true;
    let events = driven.run([set("brightness", ControlValue::Number(0.5), false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let tiled = viewport(&driven).pipeline.as_ref().expect("a pipeline");
    assert!(tiled.plan().tiled.is_some());
    assert_eq!(driven.engine.seams.fitted_beside_detail, [true, false]);
    assert!(viewport(&driven).detail.is_some());
    remove(&path);
}
