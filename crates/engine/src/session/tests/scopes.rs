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

//! The scopes' readings through the session: counted only when asked, never waited for.

use super::*;

fn scopes(events: &[Event]) -> Vec<&Reading> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Scopes(reading) => Some(reading),
            _ => None,
        })
        .collect()
}

/// Whether `reading` counts `pixels` as the kernel does, but for luminance, whose
/// power functions round the CPU's own way: the totals, and each colour channel's
/// histogram where there is one.
fn counts(reading: &Reading, pixels: &[[f32; 4]]) -> bool {
    let bin = |v: f32| (v * 256.0).clamp(0.0, 255.0) as usize;
    let mut totals = crate::scopes::Totals::default();
    let mut bins = [[0u32; 256]; 3];
    for pixel in pixels {
        totals.pixels += 1;
        totals.shadows += u32::from(pixel[..3].iter().all(|&v| v <= 0.0));
        totals.highlights += u32::from(pixel[..3].iter().any(|&v| v >= 1.0));
        for c in 0..3 {
            bins[c][bin(pixel[c])] += 1;
        }
    }
    reading.totals == totals
        && reading.histogram.as_ref().is_none_or(|histogram| {
            [&histogram.red, &histogram.green, &histogram.blue]
                .iter()
                .zip(&bins)
                .all(|(read, counted)| read[..] == counted[..])
                && histogram.luminance.iter().sum::<u32>() == totals.pixels
        })
}

/// Whether the reading of the frame `through` names is still to arrive, as it is when
/// the frame was published without waiting for it.
fn awaits(driven: &mut Driven, through: u64) -> bool {
    driven
        .engine
        .scopes
        .meter
        .as_mut()
        .is_some_and(|meter| meter.awaits(through))
}

#[test]
fn nothing_is_counted_until_asked_then_every_frame_as_asked() {
    let path = scratch("scopes");
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.open(&path);
    assert!(driven.engine.scopes.meter.is_none() && !driven.engine.scopes.reading());
    let (pixels, through) = frame_pixels(&driven.gpu, &events);

    // Asking counts the frame shown at once, rendering nothing.
    let events = driven.run([Command::Scopes(Some(Graphs::default()))]);
    assert!(events.is_empty(), "{events:?}");
    let readings = driven.readings();
    let [reading] = &readings[..] else {
        panic!("{readings:?}");
    };
    assert_eq!(
        (reading.through, reading.width, reading.height),
        (through, 40, 30)
    );
    assert!(reading.histogram.is_none() && reading.waveform.is_none());
    assert!(counts(reading, &pixels), "{reading:?}");

    // So does asking for the histogram, which the frame shown was not counted for.
    let histogram = Graphs {
        histogram: true,
        waveform: false,
        vectorscope: false,
    };
    let events = driven.run([Command::Scopes(Some(histogram))]);
    assert!(events.is_empty(), "{events:?}");
    let readings = driven.readings();
    let [reading] = &readings[..] else {
        panic!("{readings:?}");
    };
    assert_eq!(reading.through, through);
    assert!(reading.histogram.is_some() && counts(reading, &pixels));

    // From then on every frame brings it, published before its reading arrives: before
    // anything else looks at the GPU, its mapping has not completed.
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(awaits(&mut driven, frame_through(&events)));
    let (pixels, through) = frame_pixels(&driven.gpu, &events);
    let readings = driven.readings();
    assert!(
        matches!(&readings[..], [r] if r.through == through && r.histogram.is_some() && counts(r, &pixels)),
        "{readings:?}"
    );

    // Back to the totals alone, which counts nothing again; then nothing at all.
    driven.run([Command::Scopes(Some(Graphs::default()))]);
    assert!(!driven.engine.scopes.reading());
    let events = driven.run([set("brightness", ControlValue::Number(0.2), true)]);
    let (pixels, through) = frame_pixels(&driven.gpu, &events);
    let readings = driven.readings();
    assert!(
        matches!(&readings[..], [r] if r.through == through && r.histogram.is_none() && counts(r, &pixels)),
        "{readings:?}"
    );
    driven.run([Command::Scopes(None)]);
    let events = driven.run([set("brightness", ControlValue::Number(0.3), true)]);
    frame_pixels(&driven.gpu, &events);
    assert!(!driven.engine.scopes.reading());
    remove(&path);
}

#[test]
fn a_drag_never_waits_for_its_counts_and_the_last_reading_arrives() {
    let path = scratch("scopes-drag");
    let mut driven = Driven::new(&[&Sample]);
    driven.run([Command::Scopes(Some(Graphs {
        histogram: true,
        waveform: true,
        vectorscope: false,
    }))]);
    let opened = driven.open(&path);
    let mut frames = vec![frame_pixels(&driven.gpu, &opened)];
    // A drag, each frame published before its reading arrives and while the readings
    // of those before it are still to be picked up: the first two take the staging
    // buffers, and the counts of the others wait in the counts buffer, each replacing
    // the last.
    for i in 1..=4 {
        let events = driven.run([set(
            "brightness",
            ControlValue::Number(0.1 * i as f32),
            false,
        )]);
        assert!(awaits(&mut driven, frame_through(&events)), "frame {i}");
        frames.push(frame_pixels(&driven.gpu, &events));
    }
    let readings = driven.readings();
    let through: Vec<u64> = readings.iter().map(|r| r.through).collect();
    let shown: Vec<u64> = frames.iter().map(|(_, through)| *through).collect();
    assert_eq!(through, [shown[0], shown[1], shown[4]]);
    for reading in &readings {
        let (pixels, _) = frames
            .iter()
            .find(|(_, through)| *through == reading.through)
            .unwrap();
        assert!(
            counts(reading, pixels) && reading.waveform.is_some(),
            "{reading:?}"
        );
    }

    // Opening another photo drops the readings of the last one's frames.
    driven.run([set("brightness", ControlValue::Number(1.0), true)]);
    let events = driven.open(&scratch("scopes-other"));
    let (_, through) = frame_pixels(&driven.gpu, &events);
    let readings = driven.readings();
    assert!(
        matches!(&readings[..], [r] if r.through == through),
        "{readings:?}"
    );
    remove(&path);
    remove(&scratch("scopes-other"));
}

#[test]
fn a_failure_of_the_scopes_is_reported_once_and_the_frames_go_on() {
    let path = scratch("scopes-failed");
    let mut driven = Driven::new(&[&Sample]);
    driven.run([Command::Scopes(Some(Graphs::default()))]);
    driven.open(&path);
    driven.readings();
    // A count the GPU refuses: a frame larger than its buffer.
    let small = driven.gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let mut events = Vec::new();
    driven.engine.count(&small, [40, 30], 0, &mut events);
    assert!(
        matches!(failures(&events)[..], [SessionError::Scopes(_)]),
        "{events:?}"
    );
    // The frames go on, counted no more, with nothing more reported.
    for value in [0.4, 0.6] {
        let events = driven.run([set("brightness", ControlValue::Number(value), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        frame_pixels(&driven.gpu, &events);
        assert!(driven.engine.scopes.meter.is_none() && !driven.engine.scopes.reading());
    }
    remove(&path);
}

#[test]
fn a_session_sends_a_reading_with_no_command_after_its_frame() {
    let path = scratch("scopes-session");
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Scopes(Some(Graphs::default())));
    session.send(Command::Open(path.clone()));
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    // No command follows the frame: the thread looks for its reading by itself.
    let events = until(&session, &wakes, |e| matches!(e, Event::Scopes(_)));
    let Some(Event::Frame(frame)) = events.iter().find(|e| matches!(e, Event::Frame(_))) else {
        panic!("{events:?}");
    };
    let readings = scopes(&events);
    assert!(
        matches!(readings[..], [r] if r.through == frame.through && r.totals.pixels == frame.width * frame.height && r.histogram.is_none()),
        "{events:?}"
    );
    drop(session);
    remove(&path);
}
