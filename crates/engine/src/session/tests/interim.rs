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

//! The zoomed view's interim frame (decision 99; `docs/engine.md`, The zoomed view), with
//! the Colour Equalizer, the first operation that declares one, over a table of cases: the
//! Bayer and the X-Trans photo, at 100%, 57% and 50%, upright and with a quarter turn,
//! with rounds of one tile and of several. A change upstream of its round gives the
//! interim, then at the next idle turn the exact frame, bit for bit the frame of a session
//! that never makes one; the interim's ΔE2000 against it is held to the bound its port
//! spec records; and the interim is left out where its conditions fail, as an edit taken
//! after it, a drag's step and a pan say.

use apertrust_tools::processing::colour_equalizer::ColourEqualizer;
use apertrust_tools::processing::haze_removal::HazeRemoval;
use apertrust_tools::processing::highlight_reconstruction::HighlightReconstruction;
use apertrust_tools::processing::orientation::{ORIENTATION, Orientation, TRANSFORM, turn};
use apertrust_tools::processing::tone_equalizer::ToneEqualizer;

use super::view::{
    cut, exported_region, frame_bytes, haze_removal, kinds, overview, tone_equalizer, whole,
    with_overview, zoom,
};
use super::*;
use crate::session::{Detail, DetailPending};
use crate::view::ViewScale;

/// Sample, whose brightness drives Exposure, before the Colour Equalizer; the Colour
/// Equalizer; and Orientation, which turns the photo.
pub(super) static TOOLS: [&dyn ProcessingTool; 3] = [&Sample, &ColourEqualizer, &Orientation];

/// The Colour Equalizer's operation.
const COLOREQUAL: &str = "colorequal";

/// The photos of the table: Bayer and X-Trans.
const PHOTOS: [&str; 2] = ["synthetic.ARW", "xtrans.ARW"];

/// Where the view is centred, off the middle on both axes.
pub(super) const CENTRE: [f32; 2] = [0.4, 0.6];

/// The most the interim's ΔE2000 may reach against the exact frame on the table's photos,
/// its mean and its largest: a quarter over the largest measured, 0.49 and 4.79, both on
/// the X-Trans photo (docs/ports/colorequal.md, The zoomed interim).
const BOUND: [f64; 2] = [0.6, 6.0];

/// How many tiles a case's round takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tiles {
    One,
    Several,
}

/// One case of the table.
#[derive(Debug, Clone, Copy)]
pub(super) struct Case {
    pub(super) photo: &'static str,
    pub(super) scale: f32,
    pub(super) turned: bool,
    pub(super) tiles: Tiles,
}

impl Case {
    pub(super) fn view(&self) -> Command {
        zoom(ViewScale::Factor(self.scale), CENTRE)
    }

    pub(super) fn name(&self) -> String {
        format!("{self:?}")
    }
}

/// Every photo at 100%, 57% and 50%, upright and turned, in rounds of one tile; and each
/// photo at 100%, upright and turned, in rounds of several, the representative subset of
/// their product. A round cut into tiles comes only from a GPU's free memory, and the one
/// that cuts it at 100% cannot hold the detail at 57%.
pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for photo in PHOTOS {
        for scale in [1.0, 0.57, 0.5] {
            for turned in [false, true] {
                let tiles = Tiles::One;
                cases.push(Case {
                    photo,
                    scale,
                    turned,
                    tiles,
                });
            }
        }
        for turned in [false, true] {
            let (scale, tiles) = (1.0, Tiles::Several);
            cases.push(Case {
                photo,
                scale,
                turned,
                tiles,
            });
        }
    }
    cases
}

/// Each photo at 100% and 57%, upright, in rounds of one tile.
fn fewer() -> Vec<Case> {
    (cases().into_iter())
        .filter(|case| case.scale != 0.5 && !case.turned && case.tiles == Tiles::One)
        .collect()
}

/// A control of the Colour Equalizer's, a change done.
pub(super) fn colour_equalizer(control: &str, value: f32) -> Command {
    Command::SetControl {
        tool: "colour_equalizer".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    }
}

/// Sample's brightness, Exposure's, upstream of the Colour Equalizer's round.
pub(super) fn brightness(value: f32, done: bool) -> Command {
    set("brightness", ControlValue::Number(value), done)
}

/// A quarter turn clockwise, as Orientation's button turns the photo.
fn quarter_turn() -> Command {
    let bits = turn("rotate_90_clockwise", 0).expect("a turn");
    Command::SetControl {
        tool: ORIENTATION.to_owned(),
        control: TRANSFORM.to_owned(),
        value: ControlValue::Choice(u32::from(bits) + 1),
        done: true,
    }
}

/// The idle turns after a frame, until one renders nothing: the exact frame after an
/// interim, the fitted frame after a detail.
pub(super) fn settle(driven: &mut Driven) {
    for _ in 0..4 {
        if !kinds(&driven.idle_turn()).contains(&"frame") {
            return;
        }
    }
    panic!("frames keep coming");
}

/// A session of `case`, a never-interim one where `no_interim`, its renders cut as small
/// as they go or in one submission where `no_interim`, its GPU's free memory `ceiling`:
/// the photo `path` opened with the Colour Equalizer on and moved off its defaults, turned
/// where the case turns it, zoomed to its view, every frame rendered.
pub(super) fn session(case: &Case, path: &Path, no_interim: bool, ceiling: Option<u64>) -> Driven {
    let view = ViewOptions {
        ceiling,
        ..ViewOptions::default()
    };
    let driven = Driven::with(&TOOLS, view);
    let mut driven = if no_interim {
        whole(driven)
    } else {
        cut(driven)
    };
    driven.engine.seams.no_interim = no_interim;
    driven.open(path);
    let mut edit = vec![
        Command::Enable {
            tool: "colour_equalizer".to_owned(),
            on: true,
        },
        colour_equalizer("white_point", 1.5),
        colour_equalizer("green_hue", 30.0),
        colour_equalizer("blue_saturation", 40.0),
        colour_equalizer("red_saturation", -50.0),
    ];
    if case.turned {
        edit.push(quarter_turn());
    }
    let events = driven.run(edit);
    assert!(failures(&events).is_empty(), "{}: {events:?}", case.name());
    settle(&mut driven);
    let events = driven.run([case.view()]);
    assert!(failures(&events).is_empty(), "{}: {events:?}", case.name());
    settle(&mut driven);
    driven
}

/// `photo`'s path in a folder of its own for the session `what` of a test: each session
/// opens it fresh, never with an edit another left beside it.
pub(super) fn photo_in(what: &str, photo: &str) -> PathBuf {
    scratch(&format!("interim-{what}-{photo}")).with_file_name(photo)
}

/// The ceiling that cuts `case`'s round into several tiles beside both pipelines: a
/// tenth less than its one tile takes; none for a round of one. `what` names the test.
fn ceiling(case: &Case, what: &str) -> Option<u64> {
    if case.tiles == Tiles::One {
        return None;
    }
    let path = photo_in(&format!("{what}-ceiling"), case.photo);
    let mut driven = session(case, &path, true, None);
    driven.run([brightness(0.8, true)]);
    let round = *driven.engine.seams.round_bytes.last().expect("a round");
    let (fitted, detail, _) = taken(&driven);
    drop(driven);
    remove(&path);
    Some(fitted + detail.expect("a detail") + round * 9 / 10)
}

/// What a never-interim session of `case` renders after `changes`, each done: the
/// detail's frame, its bytes and those of the fitted frame beside it. `what` names the
/// test.
pub(super) fn reference(
    case: &Case,
    what: &str,
    ceiling: Option<u64>,
    changes: &[Command],
) -> (Frame, Vec<u8>, Vec<u8>) {
    let path = photo_in(&format!("{what}-reference"), case.photo);
    let mut driven = session(case, &path, true, ceiling);
    let mut frames = None;
    for change in changes {
        let events = driven.run([change.clone()]);
        assert!(failures(&events).is_empty(), "{}: {events:?}", case.name());
        frames = Some(with_overview(&mut driven, &events));
    }
    let (detail, fitted) = frames.expect("a change");
    assert!(!detail.detail_pending, "{}", case.name());
    let bytes = (
        frame_bytes(&driven.gpu, &detail),
        overview(&driven.gpu, &fitted),
    );
    remove(&path);
    (detail, bytes.0, bytes.1)
}

/// The frames among `events`.
fn frames(events: &[Event]) -> Vec<&Frame> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .collect()
}

/// The one frame among `events`.
pub(super) fn one_frame<'a>(events: &'a [Event], case: &str) -> &'a Frame {
    match frames(events)[..] {
        [frame] => frame,
        ref other => panic!("{case}: one frame, not {}: {events:?}", other.len()),
    }
}

/// The rounds the session has run so far.
pub(super) fn rounds(driven: &Driven) -> usize {
    driven.engine.seams.rounds_ran.len()
}

/// The open photo's detail.
pub(super) fn detail(driven: &mut Driven) -> &mut Detail {
    let open = driven.engine.open.as_mut().expect("a photo open");
    open.viewport.detail.as_mut().expect("the detail")
}

#[test]
fn a_change_upstream_of_a_round_gives_the_interim_then_the_exact_frame() {
    // Two frames and nothing after: the interim, pending, at the detail's place, its
    // overview a never-interim session's fitted frame and its pixels the detail rendered
    // again from the buffers it wrote, bit for bit, no round run; then at the next idle
    // turn the exact frame, its round run once, not pending, with the same overview again,
    // that session's detail bit for bit and at 100% the export's region.
    for case in cases() {
        let name = case.name();
        let path = photo_in("change", case.photo);
        let ceiling = ceiling(&case, "change");
        let change = brightness(0.8, true);
        let (expected, detail_bytes, fitted_bytes) =
            reference(&case, "change", ceiling, std::slice::from_ref(&change));
        let mut driven = session(&case, &path, false, ceiling);
        let ran = rounds(&driven);
        let events = driven.run([change]);
        assert!(failures(&events).is_empty(), "{name}: {events:?}");
        let interim = one_frame(&events, &name).clone();
        assert!(interim.detail_pending, "{name}: the interim");
        assert_eq!(interim.place, expected.place, "{name}");
        assert!(overview(&driven.gpu, &interim) == fitted_bytes, "{name}");
        assert_eq!(rounds(&driven), ran, "{name}: no round before the interim");
        let pending = detail(&mut driven).pending;
        assert_eq!(pending, Some(DetailPending::Interim), "{name}");
        // The interim's detail forgot its render, which had the exact frame's keys; rendered
        // again, from the buffers the interim wrote, then forgotten as it was.
        let gpu = driven.gpu.clone();
        let pipeline = &mut detail(&mut driven).pipeline;
        assert!(!pipeline.rendered(), "{name}: the render forgotten");
        pipeline.render(&gpu).expect("the detail renders");
        let output = pipeline.output().download(&gpu).expect("it reads back");
        pipeline.forget_from(&[COLOREQUAL]);
        let again: Vec<u8> = bytemuck::cast_slice(&output).to_vec();
        assert!(
            again == frame_bytes(&gpu, &interim),
            "{name}: from its buffers"
        );
        // The exact frame at the idle turn.
        let events = driven.idle_turn();
        let exact = one_frame(&events, &name);
        assert!(!exact.detail_pending, "{name}");
        assert_eq!(exact.through, interim.through, "{name}");
        assert_eq!(exact.place, expected.place, "{name}");
        let buffer = |frame: &Frame| (frame.overview.as_ref()).map(|o| o.buffer.clone());
        assert!(
            buffer(exact) == buffer(&interim),
            "{name}: the overview again"
        );
        assert_eq!(rounds(&driven), ran + 1, "{name}: the round once");
        if case.tiles == Tiles::Several {
            let tiles = driven.engine.seams.round_tiles.last().expect("a round");
            assert!(tiles.iter().all(|&tiles| tiles > 1), "{name}: {tiles:?}");
        }
        assert!(frame_bytes(&driven.gpu, exact) == detail_bytes, "{name}");
        if case.scale == 1.0 {
            let exported = exported_region(&driven, exact);
            assert!(
                frame_bytes(&driven.gpu, exact) == exported,
                "{name}: the export"
            );
        }
        assert_eq!(detail(&mut driven).pending, None, "{name}");
        assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{name}");
        remove(&path);
    }
}

/// sRGB, encoded, clipped to 0 to 1, to CIELAB under D65, white at 1, as the golden
/// harness reads a frame (`crates/golden/src/delta_e.rs`).
fn lab(pixel: [f32; 4]) -> [f64; 3] {
    const TO_XYZ: [[f64; 3]; 3] = [
        [0.412_456_4, 0.357_576_1, 0.180_437_5],
        [0.212_672_9, 0.715_152_2, 0.072_175_0],
        [0.019_333_9, 0.119_192_0, 0.950_304_1],
    ];
    const DELTA: f64 = 6.0 / 29.0;
    let linear = |c: f32| {
        let c = f64::from(c.clamp(0.0, 1.0));
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let f = |t: f64| {
        if t > DELTA * DELTA * DELTA {
            t.cbrt()
        } else {
            t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
        }
    };
    let rgb = [0, 1, 2].map(|c| linear(pixel[c]));
    let xyz = TO_XYZ.map(|row| row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]);
    let white = TO_XYZ.map(|row| row[0] + row[1] + row[2]);
    let [fx, fy, fz] = [0, 1, 2].map(|i| f(xyz[i] / white[i]));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIEDE2000 with kL = kC = kH = 1 (Sharma, Wu and Dalal, 2005), as the golden harness
/// computes it (`crates/golden/src/delta_e.rs`).
fn ciede2000([l1, a1, b1]: [f64; 3], [l2, a2, b2]: [f64; 3]) -> f64 {
    let pow7 = |x: f64| x.powi(7);
    let c_bar = f64::midpoint(a1.hypot(b1), a2.hypot(b2));
    let g = 0.5 * (1.0 - (pow7(c_bar) / (pow7(c_bar) + pow7(25.0))).sqrt());
    let (a1p, a2p) = ((1.0 + g) * a1, (1.0 + g) * a2);
    let (c1p, c2p) = (a1p.hypot(b1), a2p.hypot(b2));
    let hue = |b: f64, a: f64| {
        if a == 0.0 && b == 0.0 {
            0.0
        } else {
            b.atan2(a).to_degrees().rem_euclid(360.0)
        }
    };
    let (h1p, h2p) = (hue(b1, a1p), hue(b2, a2p));
    let product = c1p * c2p;
    let dh = match h2p - h1p {
        _ if product == 0.0 => 0.0,
        d if d > 180.0 => d - 360.0,
        d if d < -180.0 => d + 360.0,
        d => d,
    };
    let dh_big = 2.0 * product.sqrt() * (dh / 2.0).to_radians().sin();
    let l_bar = f64::midpoint(l1, l2);
    let c_bar_p = f64::midpoint(c1p, c2p);
    let h_bar = if product == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        f64::midpoint(h1p, h2p)
    } else if h1p + h2p < 360.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p - 360.0) / 2.0
    };
    let cos = |d: f64| d.to_radians().cos();
    let t =
        1.0 - 0.17 * cos(h_bar - 30.0) + 0.24 * cos(2.0 * h_bar) + 0.32 * cos(3.0 * h_bar + 6.0)
            - 0.20 * cos(4.0 * h_bar - 63.0);
    let d_theta = 30.0 * (-((h_bar - 275.0) / 25.0).powi(2)).exp();
    let r_c = 2.0 * (pow7(c_bar_p) / (pow7(c_bar_p) + pow7(25.0))).sqrt();
    let l_offset = (l_bar - 50.0).powi(2);
    let s_l = 1.0 + 0.015 * l_offset / (20.0 + l_offset).sqrt();
    let s_c = 1.0 + 0.045 * c_bar_p;
    let s_h = 1.0 + 0.015 * c_bar_p * t;
    let r_t = -(2.0 * d_theta).to_radians().sin() * r_c;
    let (tl, tc, th) = ((l2 - l1) / s_l, (c2p - c1p) / s_c, dh_big / s_h);
    (tl * tl + tc * tc + th * th + r_t * tc * th).sqrt()
}

/// The ΔE2000 mean and largest between two frames' bytes.
fn delta_e(a: &[u8], b: &[u8]) -> [f64; 2] {
    let a: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(a);
    let b: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(b);
    assert_eq!(a.len(), b.len());
    let each: Vec<f64> = (a.iter().zip(&b))
        .map(|(a, b)| ciede2000(lab(*a), lab(*b)))
        .collect();
    let mean = each.iter().sum::<f64>() / each.len() as f64;
    [mean, each.iter().copied().fold(0.0, f64::max)]
}

#[test]
fn the_interim_stays_within_its_bound_of_the_exact_frame() {
    // The Colour Equalizer's interim, its prefiltered chromaticity and its guided filter's
    // corrections at the fitted scale, resampled, against the exact frame of the same
    // change: within its port's bound, and not the exact frame itself.
    let mut measured = Vec::new();
    for case in cases().into_iter().filter(|case| case.tiles == Tiles::One) {
        let name = case.name();
        let path = photo_in("delta-e", case.photo);
        let mut driven = session(&case, &path, false, None);
        let events = driven.run([brightness(0.8, true)]);
        let interim = frame_bytes(&driven.gpu, one_frame(&events, &name));
        let events = driven.idle_turn();
        let exact = frame_bytes(&driven.gpu, one_frame(&events, &name));
        let [mean, max] = delta_e(&interim, &exact);
        println!("{name}: ΔE2000 mean {mean:.4}, max {max:.3}");
        measured.push((name, mean, max));
        remove(&path);
    }
    for (name, mean, max) in measured {
        assert!(mean <= BOUND[0] && max <= BOUND[1], "{name}: {mean}, {max}");
        assert!(max > 0.0, "{name}: the interim is the exact frame");
    }
}

#[test]
fn the_scopes_count_the_interim_s_overview_once() {
    // The exact frame carries the interim's overview again, which the scopes counted
    // already: one reading for the change, whether it arrived by the idle turn, which
    // polls for it, as on a software GPU, or after it.
    for case in fewer() {
        let name = case.name();
        let path = photo_in("scopes", case.photo);
        let mut driven = session(&case, &path, false, None);
        driven.run([Command::Scopes(Some(Graphs::default()))]);
        settle(&mut driven);
        driven.readings();
        let events = driven.run([brightness(0.8, true)]);
        let through = one_frame(&events, &name).through;
        let exact = driven.idle_turn();
        assert!(!one_frame(&exact, &name).detail_pending, "{name}");
        let arrived = (events.into_iter().chain(exact)).filter_map(|event| match event {
            Event::Scopes(reading) => Some(reading),
            _ => None,
        });
        let counted = (arrived.chain(driven.readings()))
            .filter(|reading| reading.through == through)
            .count();
        assert_eq!(counted, 1, "{name}");
        remove(&path);
    }
}

/// Tools for the cases with no interim: the tone equalizer, which declares none, haze
/// removal, whose estimate a detail at 100% borrows whole, and highlight reconstruction,
/// in the raw stage before them.
static WITHOUT_AN_INTERIM: [&dyn ProcessingTool; 4] = [
    &Sample,
    &HighlightReconstruction,
    &ToneEqualizer,
    &HazeRemoval,
];

/// Highlight reconstruction's clipping threshold, in the raw stage, before every
/// whole-image operation.
fn clipping(value: f32) -> Command {
    Command::SetControl {
        tool: "highlight_reconstruction".into(),
        control: "clipping_threshold".into(),
        value: ControlValue::Number(value),
        done: true,
    }
}

/// Opens `path` in `driven` with `on` and zooms to `view`, every frame rendered.
fn opened(driven: &mut Driven, path: &Path, on: &[Command], view: Command) {
    driven.open(path);
    driven.run(on.iter().cloned());
    settle(driven);
    driven.run([view]);
    settle(driven);
}

#[test]
fn no_interim_where_its_conditions_fail() {
    // An operation that declares none, haze removal's estimate borrowed whole at 100%, a
    // Colour Equalizer turned on again with its results parked, and a tiled fitted viewport:
    // one exact frame, as without an interim, nothing pending; a drag's step: the fitted
    // frame, the detail pending for the drag.
    let at_100 = zoom(ViewScale::Factor(1.0), CENTRE);
    let at_57 = zoom(ViewScale::Factor(0.57), CENTRE);
    for photo in PHOTOS {
        // The tone equalizer and haze removal, each changed upstream.
        let declared: [(&str, Command, Command, &Command); 3] = [
            (
                "the tone equalizer",
                tone_equalizer(),
                brightness(0.8, true),
                &at_57,
            ),
            (
                "the tone equalizer",
                tone_equalizer(),
                brightness(0.8, true),
                &at_100,
            ),
            ("haze removal", haze_removal(), clipping(0.6), &at_100),
        ];
        for (what, on, change, view) in declared {
            let name = format!("{photo}, {what}, {view:?}");
            let path = photo_in("none", photo);
            let mut driven = cut(Driven::new(&WITHOUT_AN_INTERIM));
            opened(&mut driven, &path, &[on], view.clone());
            let events = driven.run([change]);
            assert!(failures(&events).is_empty(), "{name}: {events:?}");
            let (frame, _) = with_overview(&mut driven, &events);
            assert!(!frame.detail_pending, "{name}");
            assert_eq!(detail(&mut driven).pending, None, "{name}");
            assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{name}");
            remove(&path);
        }
        let case = Case {
            photo,
            scale: 1.0,
            turned: false,
            tiles: Tiles::One,
        };
        // Turned off, then on again: its results parked, no round.
        let name = format!("{photo}, the Colour Equalizer on again");
        let path = photo_in("parked", photo);
        let mut driven = session(&case, &path, false, None);
        let enable = |on| Command::Enable {
            tool: "colour_equalizer".to_owned(),
            on,
        };
        driven.run([enable(false)]);
        settle(&mut driven);
        let ran = rounds(&driven);
        let events = driven.run([enable(true)]);
        let (frame, _) = with_overview(&mut driven, &events);
        assert!(!frame.detail_pending, "{name}");
        assert_eq!(rounds(&driven), ran, "{name}: parked");
        // A drag's step: the fitted frame, the detail pending for the drag.
        let name = format!("{photo}, a drag's step");
        let events = driven.run([brightness(0.7, false)]);
        let frame = one_frame(&events, &name);
        assert!(frame.detail_pending && frame.overview.is_none(), "{name}");
        let pending = detail(&mut driven).pending;
        assert_eq!(pending, Some(DetailPending::Drag), "{name}");
        assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{name}");
        remove(&path);
        // A tiled fitted viewport, its budget just under both pipelines' untiled buffers.
        let name = format!("{photo}, a tiled fitted viewport");
        let untiled_path = photo_in("untiled", photo);
        let untiled = session(&case, &untiled_path, false, None);
        let (fitted, Some(detail_bytes), reserved) = taken(&untiled) else {
            panic!("{name}: a detail");
        };
        drop(untiled);
        remove(&untiled_path);
        let path = photo_in("tiled", photo);
        let view = ViewOptions {
            budget: reserved + fitted + detail_bytes - 1,
            ..ViewOptions::default()
        };
        let mut driven = cut(Driven::with(&TOOLS, view));
        let on = [
            Command::Enable {
                tool: "colour_equalizer".to_owned(),
                on: true,
            },
            colour_equalizer("white_point", 1.5),
        ];
        opened(&mut driven, &path, &on, case.view());
        let open = driven.engine.open.as_ref().expect("a photo open");
        let fitted = open
            .viewport
            .pipeline
            .as_ref()
            .expect("the fitted pipeline");
        assert!(fitted.plan().tiled.is_some(), "{name}");
        let events = driven.run([brightness(0.8, true)]);
        assert!(failures(&events).is_empty(), "{name}: {events:?}");
        let (frame, _) = with_overview(&mut driven, &events);
        assert!(!frame.detail_pending, "{name}");
        remove(&path);
    }
}

#[test]
fn a_command_waiting_after_an_interim_runs_one_round_its_own() {
    // A second change before the idle turn: its own interim, the earlier round never run;
    // then its exact frame, its round once, a never-interim session's frame of it.
    for case in fewer() {
        let name = case.name();
        let path = photo_in("waiting", case.photo);
        let changes = [brightness(0.8, true), brightness(0.6, true)];
        let (_, expected, _) = reference(&case, "waiting", None, &changes[1..]);
        let mut driven = session(&case, &path, false, None);
        let ran = rounds(&driven);
        for change in changes {
            let events = driven.run([change]);
            assert!(
                one_frame(&events, &name).detail_pending,
                "{name}: an interim"
            );
        }
        assert_eq!(rounds(&driven), ran, "{name}");
        let events = driven.idle_turn();
        let exact = one_frame(&events, &name);
        assert!(!exact.detail_pending, "{name}");
        assert_eq!(rounds(&driven), ran + 1, "{name}: one round");
        assert!(frame_bytes(&driven.gpu, exact) == expected, "{name}");
        remove(&path);
    }
}

#[test]
fn a_drag_after_an_interim_runs_no_round_until_its_release() {
    // A drag's step after an interim: the fitted frame, the detail pending for the drag,
    // no round, nothing at the idle turn; the release: the interim, then the exact frame,
    // its round once.
    for case in fewer() {
        let name = case.name();
        let path = photo_in("drag", case.photo);
        let (expected_frame, expected, _) =
            reference(&case, "drag", None, &[brightness(0.7, true)]);
        let mut driven = session(&case, &path, false, None);
        let ran = rounds(&driven);
        let events = driven.run([brightness(0.8, true)]);
        assert!(
            one_frame(&events, &name).detail_pending,
            "{name}: the interim"
        );
        let events = driven.run([brightness(0.7, false)]);
        let step = one_frame(&events, &name);
        assert!(step.detail_pending && step.overview.is_none(), "{name}");
        assert_ne!(step.place, expected_frame.place, "{name}: the fitted frame");
        assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{name}");
        assert_eq!(rounds(&driven), ran, "{name}: no round in the drag");
        let events = driven.run([brightness(0.7, true)]);
        let release = one_frame(&events, &name);
        assert!(release.detail_pending, "{name}: the release's interim");
        assert!(release.overview.is_some(), "{name}");
        assert_eq!(release.place, expected_frame.place, "{name}");
        let events = driven.idle_turn();
        let exact = one_frame(&events, &name);
        assert!(!exact.detail_pending, "{name}");
        assert_eq!(rounds(&driven), ran + 1, "{name}: one round");
        assert!(frame_bytes(&driven.gpu, exact) == expected, "{name}");
        remove(&path);
    }
}

#[test]
fn a_pan_while_an_interim_stands_in_renders_the_interim_at_the_new_region() {
    // A pan past the margin before the idle turn: the interim again at the new region,
    // from the fitted results, no round; then the exact frame there. At 100%, where the
    // pan leaves the region the detail rendered.
    for case in fewer().into_iter().filter(|case| case.scale == 1.0) {
        let name = case.name();
        let path = photo_in("pan", case.photo);
        let panned = zoom(ViewScale::Factor(case.scale), [0.85, 0.15]);
        let changes = [brightness(0.8, true), panned.clone()];
        let (expected_frame, expected, _) = reference(&case, "pan", None, &changes);
        let mut driven = session(&case, &path, false, None);
        let ran = rounds(&driven);
        let events = driven.run([brightness(0.8, true)]);
        let interim = one_frame(&events, &name).clone();
        assert!(interim.detail_pending, "{name}: the interim");
        let events = driven.run([panned]);
        let moved = one_frame(&events, &name);
        assert!(moved.detail_pending, "{name}: the interim again");
        assert_ne!(moved.place, interim.place, "{name}: a new region");
        assert_eq!(moved.place, expected_frame.place, "{name}");
        assert_eq!(rounds(&driven), ran, "{name}: no round");
        let events = driven.idle_turn();
        let exact = one_frame(&events, &name);
        assert!(!exact.detail_pending, "{name}");
        assert_eq!(exact.place, expected_frame.place, "{name}");
        assert!(frame_bytes(&driven.gpu, exact) == expected, "{name}");
        remove(&path);
    }
}
