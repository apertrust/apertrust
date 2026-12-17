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

//! The readouts through the session (decision 19): counted only while asked and their key
//! changes, read back never waited for, `None` while their operation is not planned.

use apertrust_plugin::ReadoutValue;
use apertrust_tools::processing::curves::{self, Curves};
use apertrust_tools::processing::dynamic_range::DynamicRange;
use apertrust_tools::processing::tone_equalizer::ToneEqualizer;

use super::*;

static TOOLS: [&dyn ProcessingTool; 3] = [&Sample, &ToneEqualizer, &DynamicRange];

/// The tone equalizer's mask histogram.
fn mask_histogram() -> Command {
    Command::Readouts(vec![ReadoutId {
        tool: "tone_equalizer".to_owned(),
        readout: "mask_histogram".to_owned(),
        channel: None,
    }])
}

/// A tone equalizer's control set, done or a drag's step.
fn equalize(control: &str, value: ControlValue, done: bool) -> Command {
    Command::SetControl {
        tool: "tone_equalizer".into(),
        control: control.into(),
        value,
        done,
    }
}

/// The readouts' readings in `events`.
fn read(events: &[Event]) -> Vec<&ReadoutReading> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Readout(reading) => Some(reading),
            _ => None,
        })
        .collect()
}

impl Driven {
    /// The readouts' readings still on their way, picked up as the thread picks them up.
    fn readout_readings(&mut self) -> Vec<ReadoutReading> {
        let start = Instant::now();
        let mut readings = Vec::new();
        loop {
            for event in self.engine.readout_readings() {
                match event {
                    Event::Readout(reading) => readings.push(reading),
                    event => panic!("{event:?}"),
                }
            }
            if !self.engine.readouts.reading() {
                return readings;
            }
            assert!(start.elapsed() < TEST_WAIT, "no reading");
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

/// The frame's pixels in `events`, as the histogram counts the tone equalizer's input at
/// the viewport's size, which its output keeps.
fn frame_size(events: &[Event]) -> u64 {
    let frame = last_frame(events);
    u64::from(frame.width) * u64::from(frame.height)
}

#[test]
fn none_while_its_tool_is_untouched_and_nothing_counted_until_asked() {
    let path = scratch("readouts-untouched");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    // The tool untouched: its operation is not planned, so the reading is none, at once.
    let events = driven.run([mask_histogram()]);
    let [reading] = &read(&events)[..] else {
        panic!("{events:?}");
    };
    assert_eq!(reading.value, None);
    assert!(!driven.engine.readouts.reading() && !framed(&events));
    // Turned on while not asked: nothing counted.
    driven.run([Command::Readouts(Vec::new())]);
    let events = driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
    assert!(framed(&events) && read(&events).is_empty(), "{events:?}");
    assert!(!driven.engine.readouts.reading());
    remove(&path);
}

const BAND: &str = "ev_minus_4";

/// Dynamic range's histogram of what AgX's curve reads, on a photo started on AgX: asked
/// with the tool untouched, counted at once, the frame's pixels in its 256 bins, three counts a
/// pixel.
#[test]
fn dynamic_range_s_histogram_counts_the_frame_with_the_tool_untouched() {
    let path = scratch("readouts-dynamic-range");
    let mut driven = Driven::on_agx(&TOOLS);
    let events = driven.open(&path);
    let pixels = frame_size(&events);
    driven.run([Command::Readouts(vec![ReadoutId {
        tool: "dynamic_range".to_owned(),
        readout: "input_histogram".to_owned(),
        channel: None,
    }])]);
    let readings = driven.readout_readings();
    let [reading] = &readings[..] else {
        panic!("{readings:?}");
    };
    let Some(ReadoutValue::Histogram(histogram)) = &reading.value else {
        panic!("{reading:?}");
    };
    assert_eq!(histogram.pixels, pixels);
    let bins = &histogram.channels[0];
    assert_eq!(bins.len(), 256);
    let counted: u64 = bins.iter().map(|&count| u64::from(count)).sum();
    assert_eq!(counted, 3 * pixels);
    remove(&path);
}

/// Two operations' readouts asked together with no count at their keys: each counted in
/// that turn, with no frame, the later operation's too.
#[test]
fn two_operations_readouts_asked_together_are_both_counted() {
    let path = scratch("readouts-two");
    let mut driven = Driven::on_agx(&TOOLS);
    driven.open(&path);
    driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
    let events = driven.run([Command::Readouts(vec![
        ReadoutId {
            tool: "tone_equalizer".to_owned(),
            readout: "mask_histogram".to_owned(),
            channel: None,
        },
        ReadoutId {
            tool: "dynamic_range".to_owned(),
            readout: "input_histogram".to_owned(),
            channel: None,
        },
    ])]);
    assert!(
        !framed(&events) && failures(&events).is_empty(),
        "{events:?}"
    );
    let readings = driven.readout_readings();
    let mut read: Vec<_> = (readings.iter())
        .map(|reading| (reading.tool.as_str(), reading.value.is_some()))
        .collect();
    read.sort_unstable();
    assert_eq!(read, [("dynamic_range", true), ("tone_equalizer", true)]);
    remove(&path);
}

#[test]
fn asked_it_counts_the_mask_once_and_again_only_as_its_key_changes() {
    let path = scratch("readouts-counted");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let events = driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
    let pixels = frame_size(&events);
    let through = frame_through(&events);
    // Asked with no count at its key: a render from the cache point before it, no frame.
    let events = driven.run([mask_histogram()]);
    assert!(
        !framed(&events) && failures(&events).is_empty(),
        "{events:?}"
    );
    let readings = driven.readout_readings();
    let [reading] = &readings[..] else {
        panic!("{readings:?}");
    };
    assert_eq!(reading.through, through);
    let Some(ReadoutValue::Histogram(histogram)) = &reading.value else {
        panic!("{reading:?}");
    };
    assert_eq!(histogram.pixels, pixels);
    let graph = &histogram.channels[0];
    assert_eq!(graph.len(), 256);
    assert_eq!(
        graph.iter().map(|&count| u64::from(count)).sum::<u64>(),
        pixels
    );
    let [first, last] = [0.05, 0.95].map(|share| histogram.percentile(share).unwrap());
    assert!(
        (-10.0..=6.0).contains(&first) && first <= last,
        "{first}, {last}"
    );

    // A band drag leaves its key: nothing counted.
    for value in [1.5, 2.0] {
        let events = driven.run([equalize(BAND, ControlValue::Number(value), false)]);
        assert!(framed(&events), "{events:?}");
        assert!(!driven.engine.readouts.reading());
    }
    driven.run([equalize(BAND, ControlValue::Number(2.0), true)]);
    assert!(driven.readout_readings().is_empty());

    // Asked again while current: its reading again, with no count.
    driven.run([Command::Readouts(Vec::new())]);
    let events = driven.run([mask_histogram()]);
    assert!(!driven.engine.readouts.reading());
    assert!(
        matches!(&read(&events)[..], [again] if again.value == reading.value),
        "{events:?}"
    );

    // A zones setting moves the mask: it counts again, with its frame.
    let events = driven.run([equalize("zone_shift", ControlValue::Number(1.0), true)]);
    let through = frame_through(&events);
    let shifted = driven.readout_readings();
    let [shifted] = &shifted[..] else {
        panic!("{shifted:?}");
    };
    assert!(
        shifted.through == through && shifted.value != reading.value,
        "{shifted:?}"
    );

    // A change upstream counts again, with its frame.
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    let through = frame_through(&events);
    let readings = driven.readout_readings();
    assert!(
        matches!(&readings[..], [r] if r.through == through && r.value != shifted.value),
        "{readings:?}"
    );

    // Its reset leaves it out of the plan: none.
    let events = driven.run([Command::ResetTool {
        tool: "tone_equalizer".into(),
    }]);
    assert!(
        matches!(&read(&events)[..], [r] if r.value.is_none()),
        "{events:?}"
    );
    remove(&path);
}

/// Counting changes no pixel of the frame: the same edit with the readout asked and not.
#[test]
fn the_frame_is_the_same_with_the_readout_asked() {
    let frames = [false, true].map(|asked| {
        let path = scratch(if asked {
            "readouts-asked"
        } else {
            "readouts-not"
        });
        let mut driven = Driven::new(&TOOLS);
        driven.open(&path);
        if asked {
            driven.run([mask_histogram()]);
        }
        driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
        let events = driven.run([set("brightness", ControlValue::Number(0.4), true)]);
        assert_eq!(driven.engine.readouts.reading(), asked);
        let frame = frame(&driven.gpu, &events);
        remove(&path);
        frame
    });
    assert!(frames[0] == frames[1], "the frames differ");
}

/// A render failing only with a readout's count in its submission is rendered again
/// without it: the frame shown, `SessionError::Readouts` reported once and the readouts off
/// for the session, the next renders with no count and no failure.
#[test]
fn a_gpu_error_with_a_count_renders_again_without_readouts_and_fails_them_once() {
    let path = scratch("readouts-retry");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
    driven.run([mask_histogram()]);
    assert!(matches!(&driven.readout_readings()[..], [_]));
    // A change upstream counts again with its frame, which fails only with the count.
    driven.engine.seams.poison = Some(Poison::WithCount);
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Readouts(_)]),
        "{events:?}"
    );
    assert!(framed(&events) && read(&events).is_empty(), "{events:?}");
    assert!(driven.readout_readings().is_empty());
    // Off for the session: the next render has no count to fail with.
    let events = driven.run([set("brightness", ControlValue::Number(0.6), true)]);
    assert!(
        framed(&events) && failures(&events).is_empty() && read(&events).is_empty(),
        "{events:?}"
    );
    assert!(driven.readout_readings().is_empty());
    remove(&path);
}

/// A sample-only render, counting a readout asked with no count at its key, that fails: no
/// frame, `SessionError::Readouts` reported once and the readouts off for the session, the
/// viewport's pipeline let go, so the next frame is rendered from scratch, with no count
/// and no failure.
#[test]
fn a_gpu_error_in_a_sample_only_count_fails_the_readouts_once() {
    let path = scratch("readouts-sample-fails");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
    driven.engine.seams.poison = Some(Poison::WithCount);
    let events = driven.run([mask_histogram()]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Readouts(_)]),
        "{events:?}"
    );
    assert!(!framed(&events) && read(&events).is_empty(), "{events:?}");
    assert!(driven.readout_readings().is_empty());
    let open = driven.engine.open.as_ref().expect("the photo open");
    assert!(open.viewport.pipeline.is_none(), "the pipeline let go");
    // Off for the session: the next frame has no count to fail with, nor does the readout
    // asked again.
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(
        framed(&events) && failures(&events).is_empty() && read(&events).is_empty(),
        "{events:?}"
    );
    driven.run([Command::Readouts(Vec::new())]);
    let events = driven.run([mask_histogram()]);
    assert!(
        failures(&events).is_empty() && read(&events).is_empty(),
        "{events:?}"
    );
    assert!(driven.readout_readings().is_empty());
    remove(&path);
}

/// A readout no tool declares is refused, the others counted.
#[test]
fn a_readout_no_tool_declares_is_refused() {
    let path = scratch("readouts-unknown");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let events = driven.run([Command::Readouts(vec![ReadoutId {
        tool: "tone_equalizer".to_owned(),
        readout: "input_histogram".to_owned(),
        channel: None,
    }])]);
    let refused = |event: &Event| match event {
        Event::Failed(SessionError::Refused { error, .. }) => {
            matches!(**error, SessionError::UnknownReadout { .. })
        }
        _ => false,
    };
    assert!(
        matches!(&events[..], [event] if refused(event)),
        "{events:?}"
    );
    remove(&path);
}

/// The tone equalizer's Fit zones (decision 107).
fn fit_zones() -> Command {
    compute("fit_zones")
}

/// One of the tone equalizer's computes, `compute`: Fit zones, or the wand of one slider.
fn compute(compute: &str) -> Command {
    Command::Compute {
        tool: "tone_equalizer".to_owned(),
        compute: compute.to_owned(),
    }
}

/// Fit zones writes what the tool works out from the current reading, Zone shift and Zone
/// spread in one change and one history step; it is refused with no reading, while the
/// reading is not current, and for a compute the tool does not declare.
#[test]
fn fit_zones_writes_what_the_tool_works_out_from_the_current_reading() {
    let path = scratch("readouts-fit");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let events = driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
    let steps = history(&events).steps.len();
    let not_computed =
        |events: &[Event]| matches!(failures(events)[..], [SessionError::NotComputed { .. }]);
    // Not asked yet: nothing to work from.
    let events = driven.run([fit_zones()]);
    assert!(not_computed(&events), "{events:?}");
    driven.run([mask_histogram()]);
    let readings = driven.readout_readings();
    let [
        ReadoutReading {
            value: Some(value), ..
        },
    ] = &readings[..]
    else {
        panic!("{readings:?}");
    };
    // What the tool works out from it, at the values shown.
    let mut shown = ToneEqualizer.definition().defaults();
    shown.set(BAND, ControlValue::Number(1.0));
    let expected = ToneEqualizer
        .apply("fit_zones", &[("mask_histogram", value)], &shown)
        .unwrap();
    let events = driven.run([fit_zones()]);
    assert!(
        failures(&events).is_empty() && framed(&events),
        "{events:?}"
    );
    // One step, of both controls.
    let made = history(&events);
    assert_eq!(made.steps.len(), steps + 1, "one step");
    let changed: Vec<_> = (made.steps.last().unwrap().changes.iter())
        .flat_map(|change| change.controls.iter().map(|c| c.control))
        .collect();
    assert_eq!(changed, ["zone_shift", "zone_spread"]);
    let values = values(&events);
    for id in ["zone_shift", "zone_spread"] {
        let shown = &control(values, "tone_equalizer", id).value;
        assert_eq!(Some(shown), expected.get(id), "{id}");
    }
    // Its writes change the mask, so the reading on its way is not current yet.
    let events = driven.run([fit_zones()]);
    assert!(not_computed(&events), "{events:?}");
    let events = driven.run([Command::Compute {
        tool: "tone_equalizer".to_owned(),
        compute: "show_zones".to_owned(),
    }]);
    assert!(
        matches!(failures(&events)[..], [SessionError::UnknownCompute { .. }]),
        "{events:?}"
    );
    remove(&path);
}

/// A slider's wand, Fit zone shift or Fit zone spread, writes its own control alone from
/// the current reading, in one history step, and is refused while the reading is not
/// current, as Fit zones is.
#[test]
fn a_slider_s_wand_writes_its_own_control_alone() {
    for (wand, control_id) in [
        ("fit_zone_shift", "zone_shift"),
        ("fit_zone_spread", "zone_spread"),
    ] {
        let path = scratch(&format!("readouts-{wand}"));
        let mut driven = Driven::new(&TOOLS);
        driven.open(&path);
        let events = driven.run([equalize(BAND, ControlValue::Number(1.0), true)]);
        let steps = history(&events).steps.len();
        driven.run([mask_histogram()]);
        let readings = driven.readout_readings();
        let [
            ReadoutReading {
                value: Some(value), ..
            },
        ] = &readings[..]
        else {
            panic!("{readings:?}");
        };
        let mut shown = ToneEqualizer.definition().defaults();
        shown.set(BAND, ControlValue::Number(1.0));
        let expected = ToneEqualizer
            .apply(wand, &[("mask_histogram", value)], &shown)
            .unwrap();
        let events = driven.run([compute(wand)]);
        assert!(
            failures(&events).is_empty() && framed(&events),
            "{wand}: {events:?}"
        );
        let made = history(&events);
        assert_eq!(made.steps.len(), steps + 1, "{wand}: one step");
        let changed: Vec<_> = (made.steps.last().unwrap().changes.iter())
            .flat_map(|change| change.controls.iter().map(|c| c.control))
            .collect();
        assert_eq!(changed, [control_id], "{wand}");
        let shown = &control(values(&events), "tone_equalizer", control_id).value;
        assert_eq!(Some(shown), expected.get(control_id), "{wand}");
        // Its write changes the mask, so the reading on its way is not current yet.
        let events = driven.run([compute(wand)]);
        assert!(
            matches!(failures(&events)[..], [SessionError::NotComputed { .. }]),
            "{wand}: {events:?}"
        );
        remove(&path);
    }
}

/// A readout of a tool over several instances is counted at the instance its channel reads
/// at where it runs; else at the output of the last instance planned before it, through the
/// operation's readout of its output; nowhere where none runs before it (decision 140).
#[test]
fn a_readout_is_counted_at_its_instance_s_place_whether_or_not_it_runs() {
    use crate::session::readouts::{At, counted_at};
    let planned = [("colorin", 0), ("rgbcurve", 0), ("rgbcurve", 2), ("agx", 0)];
    let (input, output) = ("input_histogram", Some("output_histogram"));
    let at = |operation, number, output| {
        counted_at(planned.iter().copied(), operation, number, input, output)
    };
    let of = |instance, readout| Some(At { instance, readout });
    assert_eq!(at("rgbcurve", 0, output), of(0, input));
    assert_eq!(at("rgbcurve", 2, output), of(2, input));
    // Instance 1 does not run: Luma's output, its input.
    assert_eq!(at("rgbcurve", 1, output), of(0, "output_histogram"));
    assert_eq!(at("rgbcurve", 3, output), of(2, "output_histogram"));
    // With no readout of the output, nowhere.
    assert_eq!(at("rgbcurve", 1, None), None);
    // None before it: nowhere.
    let later = [("rgbcurve", 1), ("rgbcurve", 2)];
    let first = counted_at(later.iter().copied(), "rgbcurve", 0, input, output);
    assert_eq!(first, None);
    assert_eq!(at("exposure", 0, output), None);
}

/// Curves' histograms asked on two tabs at once, Luma and RGB: none while the tool is
/// untouched; on, each counted at its tab's instance, RGB's, which does not run, at the
/// output of Luma's, so the two differ once Luma's curve bends (decision 140). Each reading
/// names its tab, every pixel in a bin of each of the four histograms.
#[test]
fn curves_histograms_are_counted_at_each_tab_s_instance() {
    static TOOLS: [&dyn ProcessingTool; 1] = [&Curves];
    let path = scratch("readouts-curves");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    let tabs = ["luma", "rgb"].map(|tab| ReadoutId {
        tool: "curves".to_owned(),
        readout: curves::HISTOGRAM.to_owned(),
        channel: Some(tab.to_owned()),
    });
    let events = driven.run([Command::Readouts(tabs.to_vec())]);
    let none: Vec<_> = (read(&events).iter())
        .map(|reading| (reading.channel.as_deref(), reading.value.is_none()))
        .collect();
    assert_eq!(none, [(Some("luma"), true), (Some("rgb"), true)]);
    let events = driven.run([Command::SetControl {
        tool: "curves".to_owned(),
        control: "luma".to_owned(),
        value: ControlValue::Points(vec![[0.0, 0.0], [0.25, 0.6], [1.0, 1.0]]),
        done: true,
    }]);
    let pixels = frame_size(&events);
    let mut readings = driven.readout_readings();
    readings.sort_by(|a, b| a.channel.cmp(&b.channel));
    let histograms: Vec<_> = (readings.iter())
        .map(
            |reading| match (reading.channel.as_deref(), &reading.value) {
                (Some(tab), Some(ReadoutValue::Histogram(histogram))) => (tab, histogram),
                _ => panic!("{reading:?}"),
            },
        )
        .collect();
    let [("luma", luma), ("rgb", rgb)] = histograms[..] else {
        panic!("{readings:?}");
    };
    for histogram in [luma, rgb] {
        assert_eq!(histogram.pixels, pixels);
        assert_eq!(histogram.channels.len(), 4);
        for bins in &histogram.channels {
            assert_eq!(bins.len(), 256);
            let counted: u64 = bins.iter().map(|&count| u64::from(count)).sum();
            assert_eq!(counted, pixels);
        }
    }
    assert!((0..4).all(|c| luma.channels[c] != rgb.channels[c]));
    remove(&path);
}

/// Curves' histogram asked on Red, then on Green alone: the two tabs share instance 2's
/// count, and only Green's reading is sent, Red's ask no longer standing.
#[test]
fn a_tab_no_longer_asked_gets_no_reading_from_a_shared_count() {
    static TOOLS: [&dyn ProcessingTool; 1] = [&Curves];
    let path = scratch("readouts-curves-red-green");
    let mut driven = Driven::new(&TOOLS);
    driven.open(&path);
    driven.run([Command::SetControl {
        tool: "curves".to_owned(),
        control: "red".to_owned(),
        value: ControlValue::Points(vec![[0.0, 0.0], [0.25, 0.6], [1.0, 1.0]]),
        done: true,
    }]);
    let on = |tab: &str| {
        Command::Readouts(vec![ReadoutId {
            tool: "curves".to_owned(),
            readout: curves::HISTOGRAM.to_owned(),
            channel: Some(tab.to_owned()),
        }])
    };
    let tabs = |driven: &mut Driven, command| {
        let events = driven.run([command]);
        let mut readings: Vec<_> = read(&events).into_iter().cloned().collect();
        readings.extend(driven.readout_readings());
        (readings.iter())
            .map(|reading| (reading.channel.clone(), reading.value.is_some()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tabs(&mut driven, on("red")),
        [(Some("red".to_owned()), true)]
    );
    assert_eq!(
        tabs(&mut driven, on("green")),
        [(Some("green".to_owned()), true)]
    );
    remove(&path);
}
