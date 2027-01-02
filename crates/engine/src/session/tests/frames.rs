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

//! Frames: what a session renders, at what size and which way up, and its turns with the
//! submit gate.

use super::*;
use crate::session::render::{STALE_FRAME_RETRY, STALE_FRAME_TRIES, StepCpu, frame_line};

#[test]
fn a_live_frame_s_line_gives_its_times_its_scale_what_it_freezes_and_its_submissions() {
    let timings = Timings {
        passes: vec![("demosaic", 30.0), ("colorequal", 48.3)],
        wall_ms: 80.0,
    };
    let submissions = Submissions {
        count: 2,
        waited: Duration::from_micros(4100),
    };
    let wall = Duration::from_micros(85_040);
    let none = StepCpu::default();
    assert_eq!(
        frame_line(wall, 92.34, 0.0417, None, &[], none, &timings, submissions),
        "live frame in 85.0 ms, latency 92.3 ms, scale 0.0417, GPU: 78.3 ms, 2 submissions, gate wait: 4.1 ms"
    );
    // A slider drag's lowered frame says so (decision 132).
    assert_eq!(
        frame_line(
            wall,
            92.34,
            0.0104,
            Some(0.25),
            &[],
            none,
            &timings,
            submissions
        ),
        "live frame in 85.0 ms, latency 92.3 ms, scale 0.0104, lowered to 1/4 of the fitted, GPU: 78.3 ms, 2 submissions, gate wait: 4.1 ms"
    );
    // A frozen step names the operations it freezes, at the fitted scale or lowered
    // (decision 176).
    assert_eq!(
        frame_line(
            wall,
            92.34,
            0.0417,
            None,
            &["colorequal"],
            none,
            &timings,
            submissions
        ),
        "live frame in 85.0 ms, latency 92.3 ms, scale 0.0417, frozen: colorequal, GPU: 78.3 ms, 2 submissions, gate wait: 4.1 ms"
    );
    assert_eq!(
        frame_line(
            wall,
            92.34,
            0.0208,
            Some(0.5),
            &["toneequal", "colorequal"],
            none,
            &timings,
            submissions
        ),
        "live frame in 85.0 ms, latency 92.3 ms, scale 0.0208, lowered to 1/2 of the fitted, frozen: toneequal, colorequal, GPU: 78.3 ms, 2 submissions, gate wait: 4.1 ms"
    );
    // A batch's frame gives its CPU work before its submissions (#1868), each part it did.
    let ms = |us| Some(Duration::from_micros(us));
    let cpu = StepCpu {
        applying: ms(610),
        events: ms(1190),
        planning: ms(1130),
        taking: ms(70),
    };
    assert_eq!(
        frame_line(wall, 92.34, 0.0417, None, &[], cpu, &timings, submissions),
        "live frame in 85.0 ms, latency 92.3 ms, scale 0.0417, CPU: applying 0.61 ms, events 1.19 ms, planning 1.13 ms, taking the plan 0.07 ms, GPU: 78.3 ms, 2 submissions, gate wait: 4.1 ms"
    );
    let planned = StepCpu {
        planning: ms(1130),
        taking: ms(70),
        ..none
    };
    assert_eq!(
        frame_line(
            wall,
            92.34,
            0.0417,
            None,
            &[],
            planned,
            &timings,
            submissions
        ),
        "live frame in 85.0 ms, latency 92.3 ms, scale 0.0417, CPU: planning 1.13 ms, taking the plan 0.07 ms, GPU: 78.3 ms, 2 submissions, gate wait: 4.1 ms"
    );
    // Without timestamp queries the GPU time is left out.
    let untimed = Timings {
        passes: vec![("demosaic", f64::NAN)],
        wall_ms: 80.0,
    };
    let one = Submissions {
        count: 1,
        waited: Duration::ZERO,
    };
    assert_eq!(
        frame_line(wall, 85.0, 0.0417, None, &[], none, &untimed, one),
        "live frame in 85.0 ms, latency 85.0 ms, scale 0.0417, 1 submission, gate wait: 0.0 ms"
    );
}

#[test]
fn a_frame_has_the_size_its_photo_gives_for_the_bounds_it_was_rendered_for() {
    let gpu = gpu();
    // A photo the right way up, then one its orientation turns upright.
    for (file, extent, small, large) in [
        ("photo.ARW", [84, 62], (40, 30), (84, 62)),
        ("portrait.ARW", [62, 84], (30, 40), (62, 84)),
    ] {
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        session.send(Command::Open(PathBuf::from(file)));
        let mut values = None;
        // Smaller than the photo, then larger.
        for bounds in [(40, 40), (300, 200)] {
            let sent = session.send(Command::Resize {
                width: bounds.0,
                height: bounds.1,
            });
            let events = until(
                &session,
                &wakes,
                |e| matches!(e, Event::Frame(frame) if frame.through >= sent),
            );
            values = events
                .iter()
                .rev()
                .find_map(|e| match e {
                    Event::Values(values) => Some(values.clone()),
                    _ => None,
                })
                .or(values);
            let values = values.as_ref().expect("the photo's values");
            let frame = events
                .iter()
                .rev()
                .find_map(|e| match e {
                    Event::Frame(frame) => Some(frame),
                    _ => None,
                })
                .expect("a frame");
            assert_eq!((frame.width, frame.height), values.viewport_size(bounds));
        }
        let values = values.expect("the photo's values");
        assert_eq!(values.extent, extent, "{file}");
        assert_eq!(values.viewport_size((40, 40)), small, "{file}");
        assert_eq!(values.viewport_size((300, 200)), large, "{file}");
    }
}

/// Bounds of another fitted scale that give a frame of the same size publish its new place.
#[test]
fn a_resize_that_keeps_the_frame_s_size_publishes_its_new_place() {
    use crate::pipeline::{at_scale, fit_scale};
    let path = scratch("resize-place");
    let mut driven = Driven::new(&[&Sample]);
    let extent = values(&driven.open(&path)).extent;
    // A pixel more of height that makes the width limit the fit: a scale of its own, the
    // frame's size as it was.
    let image = (extent[0], extent[1]);
    let size = |bounds| at_scale(extent, fit_scale(image, bounds));
    let (from, to) = (1..extent[0])
        .rev()
        .flat_map(|width| (1..extent[1]).map(move |height| (width, height)))
        .map(|(width, height)| ((width, height), (width, height + 1)))
        .find(|&(from, to)| {
            fit_scale(image, from) != fit_scale(image, to) && size(from) == size(to)
        })
        .expect("such bounds");
    let resize = |(width, height)| Command::Resize { width, height };
    let events = driven.run([resize(from)]);
    assert!(framed(&events), "{events:?}");
    let events = driven.run([resize(to)]);
    let frame = (events.iter()).find_map(|e| match e {
        Event::Frame(frame) => Some(frame),
        _ => None,
    });
    let frame = frame.unwrap_or_else(|| panic!("a frame for {to:?}: {events:?}"));
    assert_eq!(frame.place, FramePlace::fitted(extent, to));
    remove(&path);
}

/// A photo whose EXIF orientation turns it shows upright: at full size, its frame is
/// the frame of the same photo the right way up, turned 90° anticlockwise, pixel
/// for pixel, as darktable's flip turns its buffer.
#[test]
fn a_portrait_photo_shows_upright() {
    let gpu = gpu();
    let frame_of = |file: &str| {
        let (session, wakes) = start_with(&gpu, &[], synthetic);
        session.send(Command::Open(PathBuf::from(file)));
        let sent = session.send(Command::Resize {
            width: 300,
            height: 300,
        });
        let events = until(
            &session,
            &wakes,
            |e| matches!(e, Event::Frame(frame) if frame.through >= sent),
        );
        let frame = events
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::Frame(frame) => Some(frame),
                _ => None,
            })
            .expect("a frame");
        let bytes = read_buffer(&gpu, &frame.buffer, frame.buffer.size()).expect("it reads");
        let pixels: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&bytes);
        ((frame.width, frame.height), pixels)
    };
    let ((width, height), level) = frame_of("photo.ARW");
    let (turned_size, turned) = frame_of("portrait.ARW");
    assert_eq!((width, height), (84, 62));
    assert_eq!(turned_size, (height, width));
    let pixel = |frame: &[[f32; 4]], width: u32, x: u32, y: u32| {
        frame[(y * width + x) as usize].map(f32::to_bits)
    };
    // Anticlockwise: input pixel (x, y) lands at (y, width - 1 - x).
    for y in 0..height {
        for x in 0..width {
            assert_eq!(
                pixel(&turned, height, y, width - 1 - x),
                pixel(&level, width, x, y),
                "pixel ({x}, {y})"
            );
        }
    }
}

/// A window's toolkit holds the submit gate in its callbacks, inside which the app
/// drops its session, while the engine may be blocked on the gate in a submission.
#[test]
fn a_session_ends_while_the_thread_dropping_it_holds_the_submit_gate() {
    let gpu = gpu();
    let (session, _wakes) = start_with(&gpu, &[], synthetic);
    let (ended, done) = mpsc::channel();
    let gate = gpu.gate.clone();
    std::thread::spawn(move || {
        let _held = gate.hold();
        session.send(Command::Resize {
            width: 64,
            height: 48,
        });
        session.send(Command::Open(PathBuf::from("photo.ARW")));
        // Long enough for the engine to reach a submission and wait at the gate.
        std::thread::sleep(Duration::from_millis(500));
        drop(session);
        let _ = ended.send(());
    });
    done.recv_timeout(TEST_WAIT)
        .expect("the session ends with the gate held by the thread dropping it");
}

/// While a window resizes, its toolkit holds the submit gate in callback after
/// callback with no pause between them. Each of a frame's turns at the gate, one a
/// chunk (decision 112), waits for the callback under way and gets in before the next,
/// so the frame comes, in as many holds as it has turns. A frame whose passes the
/// last frame timed within the bound is one turn. The test's thread is the toolkit,
/// holding the gate from one change to the next (order, not time).
#[test]
fn a_frame_waits_for_one_hold_of_the_submit_gate_at_most_while_it_is_held_again_and_again() {
    let gpu = gpu();
    let path = scratch("gate");
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 64,
        height: 48,
    });
    // The first frame opens the photo and compiles the kernels, the gate free.
    open_live(&session, &wakes, &path);
    let frame = |sent: u64| move |e: &Event| matches!(e, Event::Frame(f) if f.through >= sent);
    let the_frame = |events: &[Event], sent: u64| {
        (events.iter()).find_map(|event| match event {
            Event::Frame(f) if f.through >= sent => Some(f.timings.clone()),
            _ => None,
        })
    };
    let sent = session.send(set("brightness", ControlValue::Number(0.5), false));
    let mut last = the_frame(&until(&session, &wakes, frame(sent)), sent).expect("a frame");
    let timestamps = (gpu.device.features()).contains(wgpu::Features::TIMESTAMP_QUERY);
    let mut held = gpu.gate.hold();
    for value in [-0.5, 1.0, -1.0, 0.25, -0.25, 0.75, -0.75] {
        let sent = session.send(set("brightness", ControlValue::Number(value), false));
        let mut events = Vec::new();
        let mut turns = 0;
        let timings = loop {
            // The callback under way, and the frame's next turn waiting at the gate;
            // or, its last turn taken, the frame.
            let deadline = Instant::now() + TEST_WAIT;
            events.extend(session.events());
            while gpu.gate.asked() < 2 && the_frame(&events, sent).is_none() {
                assert!(Instant::now() < deadline, "neither a turn nor the frame");
                std::thread::sleep(Duration::from_micros(100));
                events.extend(session.events());
            }
            // A turn asked after the frame went out, a job's, finds it here.
            events.extend(session.events());
            if let Some(timings) = the_frame(&events, sent) {
                break timings;
            }
            assert_eq!(gpu.gate.asked(), 2, "turns asked at the gate");
            // The next callback asks at once, after the frame's turn: a gate that let
            // the toolkit in first would hold the frame back for ever.
            drop(held);
            held = gpu.gate.hold();
            turns += 1;
        };
        // A turn a chunk, each chunk a pass at least; one where the last frame timed
        // every pass and they fit the bound.
        let within = (last.passes.iter()).all(|(_, ms)| ms.is_finite())
            && last.passes.iter().map(|(_, ms)| ms).sum::<f64>() <= pipeline::CHUNK_BOUND;
        let case = format!("timestamp queries: {timestamps}, last frame: {last:?}");
        assert!(
            (1..=timings.passes.len()).contains(&turns),
            "{turns} turns, {case}"
        );
        if within {
            assert_eq!(turns, 1, "{case}");
        }
        last = timings;
    }
    drop(held);
    drop(session);
    remove(&path);
}

#[test]
fn a_session_without_a_photo_renders_nothing_and_reports_what_fails() {
    let gpu = gpu();
    let (session, wakes) = start(&gpu, &[&Sample]);
    session.send(Command::Resize {
        width: 640,
        height: 480,
    });
    session.send(Command::SetControl {
        tool: "sample".to_owned(),
        control: "brightness".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    });
    let sent = session.send(Command::Open(PathBuf::from("no such raw.CR2")));
    let mut events = until(&session, &wakes, |e| matches!(e, Event::Failed(_)));
    // The photo asked for is the active one, selected, until its open fails.
    events.retain(|e| !matches!(e, Event::Selection(_)));
    assert!(
        matches!(&events[..], [Event::Failed(SessionError::Open { open, error })]
            if *open == sent && matches!(**error, SessionError::Decode(_))),
        "{events:?}"
    );
}

/// A frame left at manual mode by a failed count, the histogram counted later outside
/// a batch by a thumbnail's retry, is rendered again in that turn, a timer's with no
/// command, with values that report the computed exposure (decision 87); and a GPU
/// error rendering it is reported, the photo still open.
#[test]
fn a_stale_frame_is_rendered_again_in_a_turn_with_no_command() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("stale-frame");
    let mut driven = Driven::new(&[&Exposure]);
    driven.open(&path);
    driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "mode".to_owned(),
        value: ControlValue::Choice(1),
        done: true,
    }]);
    // Nothing stale, nothing sent.
    let events = driven.engine.turn(Vec::new(), None, &mut || false);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Values(_) | Event::Frame(_)))
    );
    driven.engine.open.as_mut().unwrap().histogram.stale_frame = true;
    let events = driven.engine.turn(Vec::new(), None, &mut || false);
    assert!(failures(&events).is_empty(), "{events:?}");
    let computed = values(&events).tools[0].computed[0].value;
    assert!(computed.is_some(), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    // Once.
    let events = driven.engine.turn(Vec::new(), None, &mut || false);
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    // A GPU error rendering it: reported, the photo open, the frame still stale; the
    // next turn, healthy, publishes it.
    driven.engine.seams.poison = Some(Poison::Always);
    driven.engine.open.as_mut().unwrap().histogram.stale_frame = true;
    let events = driven.engine.turn(Vec::new(), None, &mut || false);
    assert!(
        matches!(failures(&events)[..], [SessionError::Gpu(_)]),
        "{events:?}"
    );
    assert!(driven.engine.open.is_some());
    assert!(driven.engine.stale());
    driven.engine.seams.poison = None;
    let events = driven.engine.turn(Vec::new(), None, &mut || false);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(!driven.engine.stale());
    // A frame the turn published before its refresh, as a batch's, or a newer
    // sidecar's after it recovered the histogram, proves nothing: the refresh failing,
    // the frame stays stale, and the thread wakes to try again.
    driven.engine.open.as_mut().unwrap().histogram.stale_frame = true;
    assert_eq!(driven.engine.stale_wait(), Some(STALE_FRAME_RETRY));
    driven.engine.seams.poison_refresh = true;
    let batch = vec![(
        Instant::now(),
        Command::SetControl {
            tool: "exposure".to_owned(),
            control: "place_at".to_owned(),
            value: ControlValue::Number(-3.0),
            done: true,
        },
    )];
    let events = driven.engine.turn(batch, None, &mut || false);
    let frames = events
        .iter()
        .filter(|e| matches!(e, Event::Frame(_)))
        .count();
    assert_eq!(frames, 1, "the batch's: {events:?}");
    assert!(
        matches!(failures(&events)[..], [SessionError::Gpu(_)]),
        "{events:?}"
    );
    assert!(driven.engine.stale());
    driven.engine.seams.poison_refresh = false;
    let events = driven.engine.turn(Vec::new(), None, &mut || false);
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(!driven.engine.stale());
    assert_eq!(driven.engine.stale_wait(), None);
    // Failing every time: tried STALE_FRAME_TRIES turns, then left.
    driven.engine.seams.poison = Some(Poison::Always);
    driven.engine.open.as_mut().unwrap().histogram.stale_frame = true;
    for turn in 1..=STALE_FRAME_TRIES {
        let events = driven.engine.turn(Vec::new(), None, &mut || false);
        assert!(
            matches!(failures(&events)[..], [SessionError::Gpu(_)]),
            "{events:?}"
        );
        assert_eq!(
            driven.engine.stale(),
            turn < STALE_FRAME_TRIES,
            "turn {turn}"
        );
    }
    let events = driven.engine.turn(Vec::new(), None, &mut || false);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.engine.seams.poison = None;
    driven.writes();
    remove(&path);
}

/// The session plans each photo within the budget its client hands it, the settings'
/// `engine.memory_budget`: one smaller than demosaic's full-resolution image tiles the
/// viewport's demosaic, to the same frame (decision 14).
#[test]
fn a_session_plans_within_the_budget_it_is_given() {
    let path = scratch("budget");
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.open(&path);
    let whole = frame(&driven.gpu, &events);
    let tiled = |driven: &Driven| {
        let open = driven.engine.open.as_ref().expect("a photo open");
        open.viewport
            .pipeline
            .as_ref()
            .expect("a pipeline")
            .plan()
            .tiled
            .is_some()
    };
    assert!(!tiled(&driven));
    // Demosaic's image of the 96×72 mosaic takes 108 KiB.
    let mut small = Driven::within(&[&Sample], 64 << 10);
    assert_eq!(small.engine.limits.budget, 64 << 10);
    let events = small.open(&path);
    assert!(tiled(&small));
    assert!(frame(&small.gpu, &events) == whole);
    remove(&path);
}

/// A budget demosaic's image fits but the untiled fitted plan's buffers, its scratch
/// among them, pass: the viewport tiles, taking less, to the untiled session's frame bit
/// for bit (decision 14), over Bayer and X-Trans photos, upright and turned by their
/// orientation, whose flip puts a geometry in the plan. On a photo this small the raw
/// stage's buffers and the viewport's alone can pass the budget.
#[test]
fn a_fitted_viewport_past_the_budget_tiles_to_the_same_frame() {
    let plan = |driven: &Driven| {
        let open = driven.engine.open.as_ref().expect("a photo open");
        let pipeline = open.viewport.pipeline.as_ref().expect("a pipeline");
        pipeline.plan().clone()
    };
    for name in [
        "photo.ARW",
        "xtrans.ARW",
        "portrait.ARW",
        "portrait-xtrans.ARW",
    ] {
        let path = scratch("fitted-past-the-budget").with_file_name(name);
        let mut whole = Driven::new(&[&Sample]);
        let events = whole.open(&path);
        let open = whole.engine.open.as_ref().expect("a photo open");
        let cfa = (open.image.camera.as_ref()).and_then(|camera| camera.cfa.as_ref());
        let x_trans = cfa.is_some_and(|pattern| pattern.width == 6);
        assert_eq!(x_trans, name.contains("xtrans"), "{name}");
        let expected = frame(&whole.gpu, &events);
        let untiled = plan(&whole);
        assert!(untiled.tiled.is_none(), "{name}");
        let (bytes, _, reserved) = taken(&whole);
        let image = (untiled.operations[untiled.cached[0]].output_desc).buffer_size();
        assert!(image < bytes, "{name}");
        // Past the budget by a byte, and by half of what demosaic's image leaves of it.
        for budget in [bytes - 1, image + (bytes - image) / 2] {
            let mut small = Driven::within(&[&Sample], reserved + budget);
            let events = small.open(&path);
            let tiled = plan(&small);
            assert!(tiled.tiled.is_some(), "{name} at {budget}");
            assert!(
                tiled.bytes() < bytes,
                "{name} at {budget}: {}",
                tiled.bytes()
            );
            assert!(frame(&small.gpu, &events) == expected, "{name} at {budget}");
        }
        remove(&path);
    }
}

#[test]
fn an_untouched_tool_renders_what_the_engine_did_before_tools() {
    let path = scratch("untouched");
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.open(&path);
    let untouched = frame(&driven.gpu, &events);
    assert!(untouched == direct(&driven.gpu, &[], &[]));

    // Set to their defaults and kept, the controls change nothing: the plan as it was,
    // the untouched frame shown stays, nothing rendered.
    let events = driven.run([
        set("brightness", ControlValue::Number(0.0), true),
        set("grain", ControlValue::Number(0.0), true),
        set("size", ControlValue::Choice(1), true),
    ]);
    assert!(!framed(&events), "{events:?}");
    let values = values(&events);
    assert!(!values.edited && !values.tools[0].edited);
    let brightness = control(values, "sample", "brightness");
    assert_eq!(
        (&brightness.value, &brightness.default, brightness.mark),
        (
            &ControlValue::Number(0.0),
            &ControlValue::Number(0.0),
            Some(Mark::Kept)
        )
    );
    // Sample owns exposure's exposure, so it is no unowned setting; grain is optional.
    assert!(
        values
            .settings
            .iter()
            .any(|s| (s.operation, s.param) == ("exposure", "black"))
    );
    assert!(
        !values
            .settings
            .iter()
            .any(|s| (s.operation, s.param) == ("exposure", "exposure") || s.operation == "grain")
    );
    remove(&path);
}

#[test]
fn tool_commands_render_the_parameters_their_binding_derives() {
    let path = scratch("derived");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([set("brightness", ControlValue::Number(0.5), false)]);
    let exposure = ("exposure", "exposure", Value::Float(0.7 + 0.5));
    assert!(
        frame(&driven.gpu, &events) == direct(&driven.gpu, &[], std::slice::from_ref(&exposure))
    );
    assert!(values(&events).edited);

    // Grain joins the plan once its control leaves 0, at its own pipeline position.
    let events = driven.run([
        set("grain", ControlValue::Number(40.0), false),
        set("size", ControlValue::Choice(2), true),
    ]);
    let scale = Base::new(OPERATIONS, &testing::image()).float("grain", "scale");
    let grain = [
        exposure,
        ("grain", "strength", Value::Float(40.0)),
        ("grain", "scale", Value::Float(2.0 * scale)),
    ];
    assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &["grain"], &grain));
    remove(&path);
}

#[test]
fn a_control_moved_and_reset_renders_the_untouched_frame() {
    let path = scratch("reset");
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    let moved = driven.run([
        set("brightness", ControlValue::Number(-1.0), false),
        set("grain", ControlValue::Number(60.0), true),
    ]);
    assert!(frame(&driven.gpu, &moved) != untouched);
    let events = driven.run([reset("grain"), reset("brightness")]);
    assert!(frame(&driven.gpu, &events) == untouched);
    let values = values(&events);
    assert!(!values.edited);
    assert_eq!(control(values, "sample", "grain").mark, None);

    driven.run([set("grain", ControlValue::Number(60.0), true)]);
    let events = driven.run([Command::ResetTool {
        tool: "sample".to_owned(),
    }]);
    assert!(frame(&driven.gpu, &events) == untouched);
    driven.run([set("brightness", ControlValue::Number(2.0), true)]);
    let events = driven.run([Command::Reset]);
    assert!(frame(&driven.gpu, &events) == untouched);
    remove(&path);
}

/// The live frame marks in its fourth channel, 1 or 0, each colour outside the output
/// profile's gamut, sRGB's, whose curve clips a channel below 0 to 0, for the Viewer's out
/// of gamut overlay; the photo's own context, which thumbnails and stills plan with, does
/// not.
#[test]
fn the_live_frame_marks_the_colours_outside_the_gamut() {
    let path = scratch("gamut-marks");
    let mut driven = Driven::new(&[&Sample]);
    // The photo's colours, well inside sRGB's gamut, are marked as none.
    let events = driven.open(&path);
    let (pixels, _) = frame_pixels(&driven.gpu, &events);
    assert!(pixels.iter().all(|p| p[3] == 0.0), "{pixels:?}");
    // Red mixed far from green and blue, so its colours leave the gamut: each marked, its
    // channel below 0 clipped to 0 by sRGB's curve.
    let set = |param: &str, value| Command::Set {
        operation: "channelmixerrgb".to_owned(),
        param: param.to_owned(),
        value: Value::Float(value),
        instance: 0,
    };
    let events = driven.run([set("red_0", 2.0), set("red_1", -1.0), set("red_2", -1.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let (pixels, _) = frame_pixels(&driven.gpu, &events);
    assert!(pixels.iter().all(|p| p[3] == 1.0), "{pixels:?}");
    assert!(pixels.iter().all(|p| p[..3].contains(&0.0)), "{pixels:?}");
    // The photo's own context, which its thumbnails and stills plan with, marks nothing.
    let open = driven.engine.open.as_ref().expect("the photo open");
    assert!(open.live_image().marks_gamut && !open.image.marks_gamut);
    remove(&path);
}

/// What the viewport pipe renders for the raw at `exposure`, rendered directly.
fn rendered(gpu: &GpuContext, path: &Path, exposure: Option<f32>) -> Vec<u8> {
    let decoded = apertrust_raw::decode_file(path).expect("the raw decodes");
    let input = raw::upload(gpu, &decoded)
        .expect("a mosaic")
        .expect("it uploads");
    // As the live frame plans it, marking the colours outside the gamut.
    let image = ImageContext {
        marks_gamut: true,
        ..raw::image_context(&decoded)
    };
    let mut edit = Edit::default();
    if let Some(ev) = exposure {
        edit.set_param(
            OPERATIONS,
            &[],
            ("exposure", 0),
            "exposure",
            Value::Float(ev),
        )
        .unwrap();
    }
    let instances = edit::instances(&edit, OPERATIONS, &[], &image)
        .all()
        .unwrap();
    let pipe = Pipe::Viewport {
        width: 640,
        height: 480,
    };
    let plan =
        pipeline::plan(&instances, &image, input.desc(), pipe, &Limits::of(gpu)).expect("a plan");
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
    pipeline.render(gpu).expect("it renders");
    bytemuck::cast_slice(&pipeline.output().download(gpu).expect("it reads back")).to_vec()
}

#[test]
#[ignore = "needs the raw.pixls.us corpus: tools/fetch-raw-corpus.sh"]
fn a_session_renders_what_the_pipe_does_and_coalesces_a_drag() {
    // A link to the raw in a folder of the test's own, so the edit the session saves
    // at its end is not left beside the corpus's raw, nor one there read.
    let path = scratch("corpus").with_extension("CR2");
    std::fs::hard_link(corpus_raw(), &path)
        .or_else(|_| std::fs::copy(corpus_raw(), &path).map(|_| ()))
        .expect("the corpus raw");
    let gpu = gpu();
    // No tools, so exposure's exposure is unowned and `Set` drives it, as the app's
    // spike slider does.
    let (session, wakes) = start(&gpu, &[]);
    session.send(Command::Open(path.clone()));
    session.send(Command::Resize {
        width: 640,
        height: 480,
    });
    let events = until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
    // The picture first, from the job; then the engine thread's, `Opened` first.
    let mut events = events.into_iter().peekable();
    assert!(matches!(
        events.next_if(|e| matches!(e, Event::OpenPreview(_))),
        Some(Event::OpenPreview(OpenPreview {
            picture: Some(_),
            source: PreviewSource::Embedded,
            ..
        }))
    ));
    let events: Vec<Event> = events.collect();
    let Some(Event::Opened(photo)) = events.first() else {
        panic!("{events:?}");
    };
    assert_eq!(photo.camera, "Canon EOS 5D Mark IV");
    let Some(Event::Frame(frame)) = events.last() else {
        unreachable!()
    };
    assert!(frame.width <= 640 && frame.height <= 480);
    assert!(pixels(&gpu, frame) == rendered(&gpu, &path, None));

    // A drag: every value sent before the session wakes, so far fewer renders.
    let drag: Vec<f32> = (1..=30).map(|i| 0.7 + 0.05 * i as f32).collect();
    for &ev in &drag {
        session.send(Command::Set {
            operation: "exposure".to_owned(),
            param: "exposure".to_owned(),
            value: Value::Float(ev),
            instance: 0,
        });
    }
    let last = *drag.last().expect("a drag");
    let is_last = |e: &Event| match e {
        Event::Values(values) => values.settings.iter().any(|s| {
            (s.operation, s.param, &s.value) == ("exposure", "exposure", &Value::Float(last))
        }),
        _ => false,
    };
    let mut events = until(&session, &wakes, is_last);
    let at = events.iter().position(is_last).expect("the last value");
    if !events[at..].iter().any(|e| matches!(e, Event::Frame(_))) {
        events.extend(until(&session, &wakes, |e| matches!(e, Event::Frame(_))));
    }
    let frames: Vec<&Frame> = events
        .iter()
        .filter_map(|e| match e {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .collect();
    assert!(frames.len() < drag.len(), "{} renders", frames.len());
    let Some(Event::Values(values)) = events.iter().rfind(|e| matches!(e, Event::Values(_))) else {
        unreachable!()
    };
    assert!(values.edited);
    // Open, Resize and the drag.
    assert_eq!(values.through, 2 + drag.len() as u64);
    let frame = frames.last().expect("a frame");
    assert!(pixels(&gpu, frame) == rendered(&gpu, &path, Some(last)));

    // A value out of range is refused, and the values that follow keep the old one.
    let refused = session.send(Command::Set {
        operation: "exposure".to_owned(),
        param: "exposure".to_owned(),
        value: Value::Float(99.0),
        instance: 0,
    });
    let events = until(&session, &wakes, |e| matches!(e, Event::Values(_)));
    assert!(matches!(
        &events[0],
        Event::Failed(SessionError::Refused { command, error })
            if *command == refused && matches!(**error, SessionError::Edit(EditError::Param { .. }))
    ));
    let Some(Event::Values(values)) = events.last() else {
        unreachable!()
    };
    assert_eq!(values.through, refused);
    assert!(is_last(&events[1]));
    // Dropping the session saves the drag, which was never done.
    drop(session);
    assert!(sidecar::path_for(&path).exists());
    remove(&path);
}
