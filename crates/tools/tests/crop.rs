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

//! Crop's invariants (`docs/tools/crop.md`, Invariants), one test per row, each named
//! after its row: a switched tool's (decision 32), X0 off, X1 the first step, X2 moved
//! and reset, X3 the order, X4 the darktable match, X6 identity margins, X7 on at
//! darktable's defaults; then X8 to X15, the flip, the margins' ranges, Size, the Aspect
//! options, a typed ratio, the flip's button, a DNG's user crop and Orientation's turns. X5, on a layer, comes with layers; X13's
//! key and X12's field in its error state are the app's
//! (`crates/app/src/tests/crop.rs`). The small raw and the synthetic sweep run on CI's
//! software GPUs, the rest on the CPU. The raw.pixls.us corpus runs locally, with
//! `APERTRUST_RAW_CORPUS` naming it:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test crop -- --ignored --nocapture
//! ```

#[expect(
    dead_code,
    reason = "Crop's rows read neither the ramps nor a luminance"
)]
mod common;
mod corpus;
#[expect(
    dead_code,
    reason = "its rows use switched::Rows' off, moved and order rows alone"
)]
mod switched;

use apertrust_color::crop::{reduce_aligners, window};
use apertrust_engine::edit::{self, Edit, EditError};
use apertrust_engine::pipeline::{self, Pipe};
use apertrust_engine::session::for_tool;
use apertrust_engine::sidecar;
use apertrust_operations::OPERATIONS;
use apertrust_operations::crop::{Crop as CropOperation, CropGeometry};
use apertrust_plugin::{Geometry, ImageContext, Operation, ParamValues, PipeKind, Value};
use apertrust_tools::Base;
use apertrust_tools::photo_modes::FrameGrab;
use apertrust_tools::processing::crop::frame::{
    PAIR, POSITIVE, aspect, aspect_apply, commit_box, frame_of,
};
use apertrust_tools::processing::crop::{
    ASPECT, ASPECTS, CROP, Crop, FLIP, HEIGHT, RATIO_D, RATIO_N, WHOLE, WIDTH, edges, exported,
};
use apertrust_tools::processing::orientation::{self, Orientation, TRANSFORM};
use apertrust_tools::{ControlValue, Controls, ProcessingTool, PublishedValues, TOOLS, check};

use common::{Bench, exact, small_raw, sweep};
use switched::{Frame, Rows};

const TOOL: &Crop = &Crop;

const ROWS: Rows = Rows {
    tool: TOOL,
    letter: "X",
};

/// A colour raw's context of `width` × `height`, as a 24 MP raw develops, its crop input
/// the developed image, as the session hands the tool with no Orientation turn.
fn photo(width: u32, height: u32) -> ImageContext {
    let mut image = common::photo();
    image.width = width;
    image.height = height;
    image.region = [0, 0, width, height];
    image.stage = Some([width, height]);
    image
}

/// Every control of the tool in `edit`, its defaults where the edit holds none.
fn every(edit: &Edit, image: &ImageContext) -> Controls {
    let mut values = TOOL.defaults(image, &Base::new(OPERATIONS, image));
    if let Some(held) = edit.tool(CROP) {
        for control in TOOL.definition().controls {
            if let Some(value) = held.get(control.id) {
                values.set(control.id, value.clone());
            }
        }
    }
    values
}

/// `values` set as one change, as the session takes a `SetControls`: written together,
/// then the follow writes once over them.
fn set_together(edit: &mut Edit, values: &Controls, image: &ImageContext) {
    let before = edit.clone();
    let values: Vec<(String, ControlValue)> = values
        .iter()
        .map(|(control, value)| (control.to_owned(), value.clone()))
        .collect();
    edit.set_controls(TOOL, &values, image, &Base::new(OPERATIONS, image))
        .unwrap();
    let set: Vec<&str> = values.iter().map(|(control, _)| control.as_str()).collect();
    edit.follow_together(&before, TOOL, &set, image, &Base::new(OPERATIONS, image))
        .unwrap();
}

/// `control` set to `value` with its follow writes, as the session sets one.
fn set_following(edit: &mut Edit, control: &str, value: f32, image: &ImageContext) {
    let before = edit.clone();
    (edit.set_control(
        TOOL,
        control,
        ControlValue::Number(value),
        image,
        &Base::new(OPERATIONS, image),
    ))
    .unwrap();
    edit.follow(
        &before,
        TOOL,
        edit::written(TOOL, control),
        image,
        &Base::new(OPERATIONS, image),
    )
    .unwrap();
}

/// The edges the edit's margins hold, left, top, right and bottom.
fn frame(edit: &Edit, image: &ImageContext) -> [f32; 4] {
    edges(&every(edit, image))
}

/// The parameters `edit` binds to `crop` on `image`, resolved by its schema, `None` where
/// it is not planned.
fn bound(edit: &Edit, image: &ImageContext) -> Option<ParamValues> {
    let params = switched::bound(edit, CROP, image)?;
    Some(CropOperation.schema().resolve(&params).unwrap())
}

fn close(actual: [f32; 4], expected: [f32; 4], what: &str) {
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() < 1e-6,
            "{what}: {actual:?}, expected {expected:?}"
        );
    }
}

/// An Aspect option's terms, by its id.
fn terms(option: &str) -> [i32; 2] {
    ASPECTS.iter().find(|(id, _)| *id == option).unwrap().1
}

/// darktable's aspects in its order, 5.8's 1.91:1 among them, freehand and the original
/// image first, the rest by their ratio; each option after Square reads its ratio first,
/// the longer term first, "3:2" or "1.85:1", √2 and φ by their symbols, within 0.01 of
/// its terms', then a name after a comma where it has one, and no ratio as a decimal
/// after it.
#[test]
fn the_aspect_list_is_darktables() {
    let ids: Vec<&str> = ASPECTS.iter().map(|(id, _)| *id).collect();
    let row = TOOL
        .definition()
        .preset_rows
        .iter()
        .find(|row| row.id == ASPECT);
    assert_eq!(row.unwrap().options, &ids[..]);
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let term = |text: &str| match text {
        "√2" => std::f64::consts::SQRT_2,
        "φ" => (1.0 + 5f64.sqrt()) / 2.0,
        text => text.parse().unwrap_or(f64::NAN),
    };
    for (id, [d, n]) in &ASPECTS[3..] {
        let ratio = (*d).max(*n) as f64 / (*d).min(*n) as f64;
        let text = words.text(&apertrust_tools::messages::preset_option(CROP, ASPECT, id));
        let shown = text.split(", ").next().unwrap_or_default();
        let (long, short) = shown.split_once(':').expect(&text);
        let (long, short) = (term(long), term(short));
        assert!(long >= short, "{id}: {text}");
        assert!((long / short - ratio).abs() < 0.01, "{id}: {text}");
        assert!(!text.contains("  "), "{id}: {text}");
    }
}

// X0: off.

#[test]
fn x0_off_renders_as_no_edit() {
    ROWS.off_renders_as_no_edit(sweep(-0.67));
}

#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn x0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

// X1: the first step, which keeps `crop` out of the plan.

/// The tool on at darktable's defaults, a margin written at 0, a new instance's whole
/// frame at −1:−1: no window, so the frame is no edit's, on the small raw through the
/// export and the viewport.
#[test]
fn x1_on_at_its_defaults_the_frame_is_no_edit_s() {
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let (mosaic, image) = small_raw(-0.67);
        let mut bench = Bench::mosaic(&mosaic, image.clone(), pipe);
        let none = bench.edit(&Edit::default(), Frame);
        let on = switched::on_at_defaults(TOOL, &image);
        assert!(on.is_on(TOOL));
        assert!(exact(&none, &bench.edit(&on, Frame)), "X1 on {pipe:?}");
    }
}

// X2: each control moved, then reset.

/// Each margin at 10 %; 3:2, 16:9, a typed 7:5 and 3:2 flipped, each with a margin, as no
/// aspect changes a whole frame the sweep's size aligns already.
const MOVES: [&[(&str, f32)]; 8] = [
    &[("left", 10.0)],
    &[("right", 10.0)],
    &[("top", 10.0)],
    &[("bottom", 10.0)],
    &[(RATIO_D, 3.0), (RATIO_N, 2.0), ("left", 10.0)],
    &[(RATIO_D, 16.0), (RATIO_N, 9.0), ("top", 10.0)],
    &[(RATIO_D, 7.0), (RATIO_N, 5.0), ("right", 10.0)],
    &[(RATIO_D, -3.0), (RATIO_N, 2.0), ("bottom", 10.0)],
];

#[test]
fn x2_a_control_moved_and_reset_renders_as_on_and_the_tool_reset_as_no_edit() {
    ROWS.moved_and_reset(&MOVES, sweep(-0.67));
}

#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn x2_and_x3_on_the_90d() {
    ROWS.moved_and_order_on_the_corpus(&MOVES, &PAIRS);
}

// X3: the order controls were set in.

/// Two margins each, in Freehand, where nothing follows.
const PAIRS: [[(&str, f32); 2]; 2] = [
    [("left", 10.0), ("top", 20.0)],
    [("right", 15.0), ("bottom", 5.0)],
];

#[test]
fn x3_two_margins_render_the_same_whichever_came_first() {
    ROWS.order(&PAIRS, sweep(-0.67));
}

// X4: the darktable match.

/// The margin, as its slider shows it, that binds `edge`, from its own edge or, `far`,
/// from the opposite one: darktable's value as the slider shows it, or the f32 beside it
/// nearest that binds `edge` exactly, else the one that binds nearest it.
fn shown_for(edge: f32, far: bool) -> f32 {
    let bind = |margin: f32| {
        let margin = f64::from(margin);
        (if far {
            (100.0 - margin) / 100.0
        } else {
            margin / 100.0
        }) as f32
    };
    let edge64 = f64::from(edge) * 100.0;
    let shown = (if far { 100.0 - edge64 } else { edge64 }) as f32;
    (-4..=4_i32)
        .map(|step| f32::from_bits(shown.to_bits().saturating_add_signed(step)))
        .filter(|&margin| margin >= 0.0)
        .min_by_key(|&margin| {
            (
                bind(margin).to_bits().abs_diff(edge.to_bits()),
                margin.to_bits(),
            )
        })
        .unwrap()
}

/// The golden case `name`'s crop parameters, as the harness reads them from its sidecar.
fn darktable_s(name: &str) -> ParamValues {
    let case = golden::cases::find(name).unwrap();
    let theirs = golden::ports::plan_values(case).unwrap().unwrap();
    CropOperation.schema().resolve(&theirs).unwrap()
}

/// A crop parameter `params` holds, a margin's fraction.
fn edge_of(params: &ParamValues, name: &str) -> f32 {
    match params.get(name) {
        Some(Value::Float(edge)) => edge,
        other => panic!("{name}: {other:?}"),
    }
}

/// The controls, as the sliders show them, that bind `theirs` ([`shown_for`]).
fn shown_controls(theirs: &ParamValues) -> Vec<(String, ControlValue)> {
    let edge = |name: &str| edge_of(theirs, name);
    let term = |name: &str| match theirs.get(name) {
        Some(Value::Int(term)) => term as f32,
        other => panic!("{name}: {other:?}"),
    };
    [
        ("left", shown_for(edge("cx"), false)),
        ("right", shown_for(edge("cw"), true)),
        ("top", shown_for(edge("cy"), false)),
        ("bottom", shown_for(edge("ch"), true)),
        (RATIO_D, term("ratio_d")),
        (RATIO_N, term("ratio_n")),
    ]
    .map(|(control, value)| (control.to_owned(), ControlValue::Number(value)))
    .into()
}

/// The golden cases' crops, set through the tool as the sliders show them, unrounded, bind
/// the parameters the harness reads from their sidecars: bit for bit, but an edge no f32
/// margin reaches, one f32 step off, as AgX's A4 allows.
#[test]
fn x4_the_golden_cases_values_bind_to_darktable_s_parameters() {
    let image = photo(3908, 2602);
    for name in ["crop-3-2", "crop-freehand", "crop-square-0094"] {
        let theirs = darktable_s(name);
        let edge = |name: &str| edge_of(&theirs, name);
        let pairs = shown_controls(&theirs);
        let mut edit = Edit::default();
        edit.set_controls(TOOL, &pairs, &image, &Base::new(OPERATIONS, &image))
            .unwrap();
        let ours = bound(&edit, &image).expect("planned");
        for param in ["ratio_d", "ratio_n"] {
            assert_eq!(ours.get(param), theirs.get(param), "{name}: {param}");
        }
        for param in ["cx", "cy", "cw", "ch"] {
            let Some(Value::Float(bound)) = ours.get(param) else {
                panic!("{name}: {param}");
            };
            let steps = bound.to_bits().abs_diff(edge(param).to_bits());
            assert!(
                steps <= 1,
                "{name}: {param} {bound}, darktable's {}",
                edge(param)
            );
            if steps == 1 {
                println!("X4 {name}: {param} one f32 step from darktable's, no margin reaches it");
            }
        }
    }
}

// X6: identity margins.

/// The whole frame at each aspect: in the viewport no window at any; in an export none in
/// Freehand, at the original image and at an aspect whose aligners are not exact, and at
/// an exact one the alignment's trim alone, at most 15 pixels a side, as
/// `modify_roi_out` trims it: mire1 at 3:2 exports 3906 × 2602, placed at x 1 by
/// `modify_roi_out` and read from x 0, `modify_roi_in`'s unaligned corner.
#[test]
fn x6_identity_margins_are_a_no_op_but_for_the_export_s_alignment() {
    let export = photo(3908, 2602);
    let viewport = ImageContext {
        pipe: PipeKind::Viewport,
        ..export.clone()
    };
    for (option, [d, n]) in ASPECTS {
        // The terms alone, as a sidecar or darktable's history holds them: an option
        // chosen would hold the frame at its aspect (X11).
        let mut edit = Edit::default();
        let pairs = [
            (RATIO_D.to_owned(), ControlValue::Number(d as f32)),
            (RATIO_N.to_owned(), ControlValue::Number(n as f32)),
        ];
        edit.set_controls(TOOL, &pairs, &export, &Base::new(OPERATIONS, &export))
            .unwrap();
        assert_eq!(frame(&edit, &export), [0.0, 0.0, 1.0, 1.0], "{option}");
        let params = bound(&edit, &export).expect("planned");
        assert!(CropGeometry::of(&params, &viewport).is_none(), "{option}");
        let aligns = d != 0 && n != 0 && reduce_aligners(d, n).1;
        match CropGeometry::of(&params, &export) {
            None => assert!(!aligns, "{option}"),
            Some(geometry) => {
                assert!(aligns, "{option}");
                let [x, y, width, height] =
                    window([3908, 2602], [0.0, 0.0, 1.0, 1.0], [d, n], true);
                assert_eq!(geometry.extent([3908, 2602]), [width, height]);
                assert!(3908 - width <= 15 && 2602 - height <= 15, "{option}");
                assert!(x <= 7 && y <= 7, "{option}");
            }
        }
    }
    assert_eq!(
        window([3908, 2602], [0.0, 0.0, 1.0, 1.0], terms("ratio_3_2"), true),
        [1, 0, 3906, 2602]
    );
}

// X7: on at its defaults.

#[test]
fn x7_on_at_darktable_s_defaults_binds_the_operation_s_defaults() {
    switched::on_at_defaults_holds(TOOL, CROP);
}

// X8: the flip twice.

/// The flip pressed twice gives `ratio_d` back exactly, and each press the frame
/// darktable's gives: `_event_key_swap`'s `_aspect_apply`, by the grab its swap picks,
/// then `_commit_box`, restated in `frame.rs`. darktable's two presses do not bring the
/// frame back: the first keeps the side across the photo's long side, the second the
/// other, so the frame grows, held at the photo's edge. The whole of a 6000 × 4000 photo
/// at 3:2, worked by hand from darktable's code: the first press keeps the width, 1.5 of
/// the photo's height, held to the photo, four ninths of its width at the right edge; the
/// second keeps that height, the width held at the right edge, 0.7222 of each side.
#[test]
fn x8_the_flip_twice_gives_the_terms_back_and_each_press_darktable_s_frame() {
    let published = PublishedValues::new();
    for (width, height) in [(6000, 4000), (4000, 6000)] {
        let image = photo(width, height);
        for (option, margin) in [("ratio_3_2", 0.0), ("ratio_16_9", 30.0), ("ratio_7_5", 5.0)] {
            let mut edit = sized(&image, Some(terms(option)), ("left", margin));
            let first = every(&edit, &image);
            let mut frames = Vec::new();
            for _ in 0..2 {
                let values = every(&edit, &image);
                let d = -terms(option)[0] * if frames.is_empty() { 1 } else { -1 };
                let ratio = [d, terms(option)[1]];
                let horizontal = (width >= height) == (d < 0);
                let grab = if horizontal {
                    FrameGrab::HORIZONTAL
                } else {
                    FrameGrab::VERTICAL
                };
                let stage = [width, height];
                let aspect = aspect(ratio, stage, stage);
                let applied = aspect_apply(frame_of(edges(&values)), grab, aspect, stage);
                let expected = commit_box(applied, ratio, stage);
                let writes = TOOL.action(FLIP, &values, &published, &image).unwrap();
                set_together(&mut edit, &writes, &image);
                let what = format!("{option} on {width}×{height}, press {}", frames.len() + 1);
                close(frame(&edit, &image), expected, &what);
                frames.push(frame(&edit, &image));
            }
            let again = every(&edit, &image);
            assert_eq!(again.number(RATIO_D), first.number(RATIO_D), "{option}");
            if option == "ratio_3_2" && width > height {
                for (got, by_hand) in frames.iter().zip([
                    [1.0 - 4000.0 / 1.5 / 6000.0, 0.0, 1.0, 1.0],
                    [1.0 - 0.7222, 1.0 - 0.7222, 1.0, 1.0],
                ]) {
                    for (a, b) in got.iter().zip(by_hand) {
                        assert!((a - b).abs() < 1e-3, "{frames:?}");
                    }
                }
            }
        }
    }
}

// X9: a margin never passes its opposite.

/// With Right at 30 %, Left's range ends at 69 %, darktable's 1 % short of the right
/// edge: a value past it is refused, as a script's is, and two a hand-written sidecar
/// holds past each other are each clamped to the range the other gives as they are read.
#[test]
fn x9_a_margin_never_passes_its_opposite() {
    let image = photo(6000, 4000);
    let mut edit = Edit::default();
    set_following(&mut edit, "right", 30.0, &image);
    let range = TOOL.range("left", &every(&edit, &image)).unwrap();
    assert_eq!((range.min, range.max), (0.0, 69.0));
    let refused = edit.set_control(
        TOOL,
        "left",
        ControlValue::Number(80.0),
        &image,
        &Base::new(OPERATIONS, &image),
    );
    assert!(
        matches!(refused, Err(EditError::Control { .. })),
        "{refused:?}"
    );
    set_following(&mut edit, "left", 69.0, &image);
    let [left, _, right, _] = frame(&edit, &image);
    assert!(right - left >= 0.01 - 1e-6, "{left} {right}");

    let xml = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
        <rdf:Description rdf:about="" xmlns:apertrust="{}" xmlns:c="{}" apertrust:version="1">
        <apertrust:tools><rdf:Seq><rdf:li>
        <rdf:Description apertrust:tool="crop" apertrust:toolVersion="1" apertrust:enabled="true" c:left="80" c:right="30"/>
        </rdf:li></rdf:Seq></apertrust:tools></rdf:Description></rdf:RDF></x:xmpmeta>"#,
        sidecar::NAMESPACE,
        sidecar::CONTROL_NAMESPACE,
    );
    let mut read = sidecar::from_xml(&xml, OPERATIONS, TOOLS, &[])
        .unwrap()
        .edit;
    let warnings = read.clamp_read(TOOLS, &image, &Base::new(OPERATIONS, &image));
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    let read = every(&read, &image);
    assert_eq!([read.number("left"), read.number("right")], [69.0, 19.0]);
}

// X10: Size.

/// An edit that sets `ratio`'s terms as one change, as an Aspect option or a typed ratio
/// does, then moves a margin, each as the session makes it.
fn sized(image: &ImageContext, ratio: Option<[i32; 2]>, margin: (&str, f32)) -> Edit {
    let mut edit = Edit::default();
    sized_on(&mut edit, image, ratio, margin);
    edit
}

/// [`sized`]'s changes on `edit`.
fn sized_on(edit: &mut Edit, image: &ImageContext, ratio: Option<[i32; 2]>, margin: (&str, f32)) {
    if let Some([d, n]) = ratio {
        let mut values = Controls::new();
        values.set(RATIO_D, ControlValue::Number(d as f32));
        values.set(RATIO_N, ControlValue::Number(n as f32));
        set_together(edit, &values, image);
    }
    set_following(edit, margin.0, margin.1, image);
}

/// Size is the export's size before any resize, `pipeline::extent` of its plan, at 3:2,
/// 16:9, a typed 7:5 and in Freehand, on the photo and with Orientation turning it; the
/// History tab's summary of a step says it too.
#[test]
fn x10_size_is_the_export_s_size() {
    let photo = photo(6000, 4000);
    let typed = TOOL.typed(ASPECT, "7:5", &photo).unwrap();
    let typed = [typed.number(RATIO_D) as i32, typed.number(RATIO_N) as i32];
    for turned in [false, true] {
        for ratio in [
            Some(terms("ratio_3_2")),
            Some(terms("ratio_16_9")),
            Some(typed),
            None,
        ] {
            let mut edit = Edit::default();
            if turned {
                let six = ControlValue::Choice(6);
                edit.set_control(
                    &Orientation,
                    TRANSFORM,
                    six,
                    &photo,
                    &Base::new(OPERATIONS, &photo),
                )
                .unwrap();
            }
            let image = for_tool(
                TOOL,
                &edit,
                TOOLS,
                OPERATIONS,
                &photo,
                &Base::new(OPERATIONS, &photo),
            )
            .into_owned();
            assert_eq!(
                image.stage,
                Some(if turned { [4000, 6000] } else { [6000, 4000] })
            );
            sized_on(&mut edit, &image, ratio, ("left", 12.5));
            let instances = edit::instances(&edit, OPERATIONS, TOOLS, &photo)
                .all()
                .unwrap();
            let extent = pipeline::extent(&instances, &photo).unwrap();
            let values = every(&edit, &image);
            let size = [WIDTH, HEIGHT].map(|field| TOOL.worked(field, &values, &image).unwrap());
            assert_eq!(
                size,
                extent.map(|side| side as f32),
                "{ratio:?}, turned {turned}"
            );
            // The History tab's line says the same size.
            let [width, height] = size;
            assert_eq!(
                TOOL.summary(&values, &image),
                Some((
                    "tool-crop-summary",
                    vec![("width", width), ("height", height)]
                ))
            );
        }
    }
}

/// Typing 1920 at 16:9 gives 1920 × 1080 within darktable's alignment about the frame's
/// centre, every margin written; in Freehand a width keeps the height, Top and Bottom
/// not written; a size past the photo's is held to it; `0`, `-5` and `1.5` are refused.
#[test]
fn x10_a_size_typed_sets_the_window() {
    let image = photo(6000, 4000);
    let typed = |edit: &mut Edit, field: &str, value: f32| {
        let writes = TOOL.field(field, value, &every(edit, &image), &image)?;
        set_together(edit, &writes, &image);
        Ok::<_, apertrust_tools::Typed>(
            [WIDTH, HEIGHT].map(|field| TOOL.worked(field, &every(edit, &image), &image).unwrap()),
        )
    };
    let mut edit = sized(&image, Some(terms("ratio_16_9")), ("left", 0.0));
    let writes = TOOL.field(WIDTH, 1920.0, &every(&edit, &image), &image);
    let written: Vec<&str> = writes.unwrap().iter().map(|(margin, _)| margin).collect();
    assert_eq!(
        written,
        ["bottom", "left", "right", "top"],
        "at an aspect every margin"
    );
    let [width, height] = typed(&mut edit, WIDTH, 1920.0).unwrap();
    assert!((1904.0..=1920.0).contains(&width), "{width}");
    assert!((1071.0..=1080.0).contains(&height), "{height}");
    let [left, top, right, bottom] = frame(&edit, &image);
    assert!((left + right - 1.0).abs() < 2.0 / 6000.0, "{left} {right}");
    assert!((top + bottom - 1.0).abs() < 2.0 / 4000.0, "{top} {bottom}");

    let mut freehand = sized(&image, None, ("top", 10.0));
    let [_, before] = typed(&mut freehand, HEIGHT, 3200.0).unwrap();
    let writes = TOOL.field(WIDTH, 3000.0, &every(&freehand, &image), &image);
    let written: Vec<&str> = writes.unwrap().iter().map(|(margin, _)| margin).collect();
    assert_eq!(
        written,
        ["left", "right"],
        "a width writes Left and Right alone"
    );
    let [width, height] = typed(&mut freehand, WIDTH, 3000.0).unwrap();
    assert_eq!((width, height), (3000.0, before));

    let mut held = sized(&image, Some(terms("ratio_3_2")), ("left", 10.0));
    assert_eq!(typed(&mut held, WIDTH, 9000.0).unwrap(), [6000.0, 4000.0]);

    for refused in [0.0, -5.0, 1.5] {
        let values = every(&edit, &image);
        assert_eq!(
            TOOL.field(WIDTH, refused, &values, &image),
            Err(WHOLE),
            "{refused}"
        );
    }
}

// X11: an Aspect option.

/// 3:2 and 16:9 chosen on a frame write darktable's `_aspect_apply(GRAB_HORIZONTAL)` then
/// `_commit_box`, restated in `frame.rs`, its rows checked against darktable's by hand;
/// the original image the photo's own aspect on a landscape and a portrait photo.
#[test]
fn x11_an_aspect_option_holds_the_frame_at_it() {
    for (width, height) in [(6000, 4000), (4000, 6000)] {
        let image = photo(width, height);
        for option in ["ratio_3_2", "ratio_16_9", "original_image", "square"] {
            let mut edit = Edit::default();
            set_following(&mut edit, "left", 20.0, &image);
            let was = frame(&edit, &image);
            edit.apply_preset(TOOL, ASPECT, option, &image, &Base::new(OPERATIONS, &image))
                .unwrap();
            let ratio = terms(option);
            let aspect = aspect(ratio, [width, height], [width, height]);
            let applied = aspect_apply(
                frame_of(was),
                FrameGrab::HORIZONTAL,
                aspect,
                [width, height],
            );
            let expected = commit_box(applied, ratio, [width, height]);
            close(frame(&edit, &image), expected, option);
            let values = every(&edit, &image);
            assert_eq!(
                [values.number(RATIO_D), values.number(RATIO_N)],
                ratio.map(|term| term as f32)
            );
            let [_, _, w, h] = window([width, height], expected, ratio, true);
            let [long, short] = if w >= h { [w, h] } else { [h, w] };
            let ratio = long as f32 / short as f32;
            let expected_ratio = match option {
                "original_image" => 1.5,
                "square" => 1.0,
                "ratio_3_2" => 1.5,
                _ => 16.0 / 9.0,
            };
            assert!((ratio - expected_ratio).abs() < 0.01, "{option}: {w}×{h}");
        }
    }
}

/// darktable 5.8's 1.91:1 frames a landscape and a portrait photo at 1080:566, the
/// photo's way up as chosen and the other after the flip, the list showing it both ways.
#[test]
fn x11_1_91_1_frames_the_photo_at_1080_566_both_ways_up() {
    for (width, height) in [(6000, 4000), (4000, 6000)] {
        let image = photo(width, height);
        let base = Base::new(OPERATIONS, &image);
        let mut edit = Edit::default();
        edit.apply_preset(TOOL, ASPECT, "ratio_1_91_1", &image, &base)
            .unwrap();
        let photo_is_tall = height > width;
        for tall in [photo_is_tall, !photo_is_tall] {
            let values = every(&edit, &image);
            let [w, h] = [WIDTH, HEIGHT].map(|side| TOOL.worked(side, &values, &image).unwrap());
            assert_eq!(h > w, tall, "{width}×{height}: {w}×{h}");
            let ratio = w.max(h) / w.min(h);
            assert!(
                (ratio - 1080.0 / 566.0).abs() < 0.002,
                "{width}×{height}: {w}×{h}"
            );
            assert_eq!(
                [values.number(RATIO_D).abs(), values.number(RATIO_N)],
                [1080.0, 566.0]
            );
            assert_eq!(
                TOOL.matching(ASPECT, &values, &image).as_deref(),
                Some("ratio_1_91_1")
            );
            let writes = TOOL
                .action(FLIP, &values, &PublishedValues::default(), &image)
                .unwrap();
            set_together(&mut edit, &writes, &image);
        }
    }
}

// X12: a typed ratio.

/// `7:5`, `5/7`, `1.4` and `1,4` give 7:5; `0:3` and `3:0` are refused as no pair of
/// numbers, `abc` and `3:` as no positive number.
#[test]
fn x12_a_typed_ratio_gives_its_terms_or_why_not() {
    let image = photo(6000, 4000);
    for text in ["7:5", "5/7", "1.4", "1,4"] {
        let values = TOOL.typed(ASPECT, text, &image).unwrap();
        assert_eq!(
            [values.number(RATIO_D), values.number(RATIO_N)],
            [7.0, 5.0],
            "{text}"
        );
    }
    for (text, why) in [
        ("0:3", PAIR),
        ("3:0", PAIR),
        ("abc", POSITIVE),
        ("3:", POSITIVE),
    ] {
        assert_eq!(TOOL.typed(ASPECT, text, &image), Err(why), "{text}");
    }
}

// X13: the flip's button.

/// Its state the frame's way up, turning with each press; not available in Freehand nor
/// at −1:−1; X its default key.
#[test]
fn x13_the_flip_s_button_shows_the_frame_s_way_up() {
    let image = photo(6000, 4000);
    let published = PublishedValues::new();
    let mut edit = sized(&image, Some(terms("ratio_3_2")), ("left", 10.0));
    for portrait in [false, true, false] {
        let values = every(&edit, &image);
        assert_eq!(TOOL.action_on(FLIP, &values, &image), Some(portrait));
        let writes = TOOL.action(FLIP, &values, &published, &image).unwrap();
        set_together(&mut edit, &writes, &image);
    }
    for ratio in [None, Some([-1, -1])] {
        let mut edit = Edit::default();
        if let Some([d, n]) = ratio {
            edit.set_controls(
                TOOL,
                &[
                    (RATIO_D.to_owned(), ControlValue::Number(d as f32)),
                    (RATIO_N.to_owned(), ControlValue::Number(n as f32)),
                ],
                &image,
                &Base::new(OPERATIONS, &image),
            )
            .unwrap();
        } else {
            edit.apply_preset(
                TOOL,
                ASPECT,
                "freehand",
                &image,
                &Base::new(OPERATIONS, &image),
            )
            .unwrap();
        }
        let values = every(&edit, &image);
        assert!(!TOOL.available(FLIP, &values, &image), "{ratio:?}");
        assert_eq!(TOOL.action(FLIP, &values, &published, &image), None);
    }
    let shortcuts = TOOL.definition().tool.shortcuts;
    assert!(shortcuts.iter().any(|s| s.action == FLIP && s.key == "X"));
}

// X14: a DNG's user crop.

/// A DNG's context of 6000 × 4000 whose DefaultUserCrop keeps 0.1, 0.05, 0.9, 0.95, top,
/// left, bottom and right, as `apertrust-raw` reads it after darktable's checks.
fn dng() -> ImageContext {
    let mut image = photo(6000, 4000);
    image.camera.as_mut().unwrap().user_crop = Some([0.1, 0.05, 0.9, 0.95]);
    image
}

/// The user crop's edges, left, top, right and bottom.
const USER_CROP: [f32; 4] = [0.05, 0.1, 0.95, 0.9];

/// Off, untouched or turned off, crop is not planned, so the photo renders whole, as
/// darktable's does with its module off; the tool's defaults, made explicit, bind the
/// operation's own, the user crop.
#[test]
fn x14_off_a_dng_with_a_user_crop_renders_whole() {
    let image = dng();
    assert_eq!(bound(&Edit::default(), &image), None);
    let mut edit = Edit::default();
    set_following(&mut edit, "left", 20.0, &image);
    edit.enable(TOOL, false).unwrap();
    assert_eq!(bound(&edit, &image), None);
    let problems = check::switched_defaults(TOOL, OPERATIONS, &image);
    assert!(problems.is_empty(), "{problems:?}");
    let defaults = CropOperation.defaults(&image);
    close(
        ["cx", "cy", "cw", "ch"].map(|name| defaults.float(name)),
        USER_CROP,
        "the operation's defaults",
    );
}

/// Turned on by its first write, the remembered terms as the app writes them, the frame
/// starts at the user crop: whole in Freehand, its margins unwritten so the operation
/// keeps its own exactly; fitted to 3:2 by the follow writes, as darktable's `gui_update`
/// and `_commit_box` fit it, restated in `frame.rs`.
#[test]
fn x14_turned_on_the_frame_starts_at_a_dng_s_user_crop() {
    let image = dng();
    let mut freehand = Edit::default();
    let mut terms = Controls::new();
    terms.set(RATIO_D, ControlValue::Number(0.0));
    terms.set(RATIO_N, ControlValue::Number(0.0));
    set_together(&mut freehand, &terms, &image);
    assert!(freehand.is_on(TOOL));
    close(frame(&freehand, &image), USER_CROP, "Freehand");
    // The planner's parameters: what the binding sets over the operation's defaults.
    let set = switched::bound(&freehand, CROP, &image).unwrap();
    let schema = CropOperation.schema();
    let params = schema.resolve_over(&CropOperation.defaults(&image), &set);
    assert_eq!(
        apertrust_operations::crop::frame(&params.unwrap()),
        USER_CROP
    );

    let mut at_3_2 = Edit::default();
    terms.set(RATIO_D, ControlValue::Number(3.0));
    terms.set(RATIO_N, ControlValue::Number(2.0));
    set_together(&mut at_3_2, &terms, &image);
    let stage = [6000, 4000];
    let aspect = aspect([3, 2], stage, stage);
    let applied = aspect_apply(frame_of(USER_CROP), FrameGrab::HORIZONTAL, aspect, stage);
    let expected = commit_box(applied, [3, 2], stage);
    assert_ne!(expected, USER_CROP);
    close(frame(&at_3_2, &image), expected, "3:2");
}

/// The tool's reset brings the margins back to the user crop and turns it off, as a reset
/// to darktable's defaults does.
#[test]
fn x14_the_reset_brings_a_dng_s_user_crop_back_and_turns_the_tool_off() {
    let image = dng();
    let mut edit = Edit::default();
    set_following(&mut edit, "left", 20.0, &image);
    set_following(&mut edit, "bottom", 30.0, &image);
    assert_ne!(frame(&edit, &image), USER_CROP);
    edit.reset_tool(TOOL);
    assert!(!edit.is_on(TOOL));
    close(frame(&edit, &image), USER_CROP, "reset");
    assert_eq!(bound(&edit, &image), None);
}

// X15: Orientation's turns.

/// `window`, x, y, width and height on the input `turned` gives after Orientation's
/// `action`, mapped back onto the input before it, `stage` wide and high.
fn turned_back([x, y, w, h]: [u32; 4], action: &str, [width, height]: [u32; 2]) -> [u32; 4] {
    match action {
        "flip_horizontally" => [width - x - w, y, w, h],
        "flip_vertically" => [x, height - y - h, w, h],
        // A point (u, v) turns to (height − v, u).
        "rotate_90_clockwise" => [y, height - x - w, h, w],
        // A point (u, v) turns to (v, width − u).
        "rotate_90_anticlockwise" => [width - y - h, x, h, w],
        _ => unreachable!("{action}"),
    }
}

/// After each of Orientation's four actions, run as the app runs it, the turn's change
/// with Crop's writes after it, the frame covers the same part of the photo as before:
/// the export's window on the turned input, mapped back, is the window before, within the
/// window's truncation to whole pixels and an exact aspect's alignment. The writes are
/// every margin, so the follow writes leave them as `_crop_handle_flip` gives them.
#[test]
fn x15_orientation_s_turns_keep_the_frame_on_the_same_part_of_the_photo() {
    for stage in [[6000, 4000], [4000, 6000]] {
        let image = photo(stage[0], stage[1]);
        for (ratio, margin) in [
            (Some(terms("ratio_3_2")), ("left", 12.0)),
            (Some(terms("ratio_16_9")), ("top", 7.0)),
            (Some(terms("freehand")), ("right", 23.0)),
            (None, ("bottom", 31.0)),
        ] {
            let mut edit = sized(&image, ratio, margin);
            set_following(&mut edit, "left", 4.0, &image);
            let values = every(&edit, &image);
            let before = exported(&values, &image);
            let (aligners, exact) = match ratio {
                Some([d, n]) => reduce_aligners(d, n),
                None => ([1, 1], false),
            };
            let slack = 1 + if exact {
                aligners[0].max(aligners[1]) as u32
            } else {
                0
            };
            for action in orientation::ACTIONS {
                let quarter = action.starts_with("rotate");
                let after_stage = if quarter { [stage[1], stage[0]] } else { stage };
                let turned_image = photo(after_stage[0], after_stage[1]);
                // None where the frame comes back as it was, a mirror of a centred one.
                let writes = (TOOL.after_action(orientation::ORIENTATION, action, &values, &image))
                    .unwrap_or_default();
                let mut turned = edit.clone();
                if !writes.is_empty() {
                    set_together(&mut turned, &writes, &turned_image);
                }
                assert_eq!(every(&turned, &turned_image), {
                    let mut expected = values.clone();
                    for (control, value) in writes.iter() {
                        expected.set(control, value.clone());
                    }
                    expected
                });
                let after = exported(&every(&turned, &turned_image), &turned_image);
                let back = turned_back(after, action, stage);
                for (a, b) in back.iter().zip(before) {
                    assert!(
                        a.abs_diff(b) <= slack,
                        "{ratio:?} {margin:?} on {stage:?}, {action}: {back:?}, before {before:?}"
                    );
                }
            }
        }
    }
}

/// On a DNG, Crop turned on at its user crop and left there turns from those margins, its
/// defaults (X14), as `_crop_handle_flip` moves darktable's parameters, which start at it:
/// a quarter turn clockwise gives Left Bottom's, Right Top's, Top Left's and Bottom Right's.
#[test]
fn x15_a_turn_moves_a_dng_s_user_crop_with_the_photo() {
    let image = dng();
    let mut edit = Edit::default();
    let mut freehand = Controls::new();
    freehand.set(RATIO_D, ControlValue::Number(0.0));
    freehand.set(RATIO_N, ControlValue::Number(0.0));
    set_together(&mut edit, &freehand, &image);
    close(frame(&edit, &image), USER_CROP, "before");
    let values = every(&edit, &image);
    let writes = TOOL.after_action(
        orientation::ORIENTATION,
        "rotate_90_clockwise",
        &values,
        &image,
    );
    let mut turned_image = photo(4000, 6000);
    turned_image.camera = image.camera.clone();
    set_together(&mut edit, &writes.unwrap(), &turned_image);
    close(frame(&edit, &turned_image), [0.1, 0.05, 0.9, 0.95], "after");
}

/// Rotate clockwise then flip horizontally on `crop-freehand`'s frame, run as the app runs
/// them, bind the parameters darktable's GUI stored after the same two button presses on
/// it, `crop-turned`'s sidecar: three bit for bit, and Left two f32 steps from ours,
/// darktable's f32 `1 − (1 − x)` over the two turns where the tool swaps the shown margins
/// exactly.
#[test]
fn x15_two_turns_bind_what_darktable_s_buttons_stored() {
    let mut image = photo(3908, 2602);
    let mut edit = Edit::default();
    edit.set_controls(
        TOOL,
        &shown_controls(&darktable_s("crop-freehand")),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    for action in ["rotate_90_clockwise", "flip_horizontally"] {
        let values = every(&edit, &image);
        let writes = TOOL.after_action(orientation::ORIENTATION, action, &values, &image);
        image = photo(2602, 3908);
        set_together(&mut edit, &writes.expect(action), &image);
    }
    let ours = bound(&edit, &image).expect("planned");
    let theirs = darktable_s("crop-turned");
    for param in ["ratio_d", "ratio_n"] {
        assert_eq!(ours.get(param), theirs.get(param), "{param}");
    }
    for (param, most) in [("cx", 2), ("cy", 0), ("cw", 0), ("ch", 0)] {
        let (bound, edge) = (edge_of(&ours, param), edge_of(&theirs, param));
        let steps = bound.to_bits().abs_diff(edge.to_bits());
        assert!(steps <= most, "{param} {bound}, darktable's {edge}");
    }
}

/// With Crop's frame whole, untouched or reset, Orientation's turns write nothing, so it
/// stays off.
#[test]
fn x15_a_whole_frame_turns_with_no_write() {
    let image = photo(6000, 4000);
    let mut reset = sized(&image, Some(terms("ratio_3_2")), ("left", 10.0));
    reset.reset_tool(TOOL);
    for edit in [Edit::default(), reset] {
        assert!(!edit.is_on(TOOL));
        let values = every(&edit, &image);
        for action in orientation::ACTIONS {
            let writes = TOOL.after_action(orientation::ORIENTATION, action, &values, &image);
            assert_eq!(writes, None, "{action}");
        }
    }
}
