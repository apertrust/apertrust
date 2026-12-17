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

//! A tool's values as the session reports them: choices, rows, availability, ranges, and
//! tools that fail.

use apertrust_tools::check::ToolError;

use super::*;

/// Owns exposure's exposure too, which [`Sample`] has.
struct Rival;

static RIVAL: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "rival",
        tabs: &[Tab {
            id: None,
            rows: &[Row::Slider(Slider::new("amount"))],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        shortcuts: &[],
        lives: apertrust_tools::Lives::ToolsPanel,
    },
    version: 1,
    layers: true,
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
    controls: &[Control {
        id: "amount",
        kind: ControlKind::Number {
            min: 0.0,
            max: 1.0,
            step: 0.01,
            default: 0.0,
        },
        unit: None,
        unported: false,
    }],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

static RIVAL_OWNS: [Owned; 1] = [Owned::new("exposure", "exposure")];

impl ProcessingTool for Rival {
    fn definition(&self) -> &'static ProcessingDefinition {
        &RIVAL
    }

    fn owns(&self) -> &'static [Owned] {
        &RIVAL_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

#[test]
fn a_faulty_tool_is_reported_and_left_out() {
    let gpu = gpu();
    let (session, wakes) = start(&gpu, &[&Sample, &Rival]);
    let events = until(&session, &wakes, |e| matches!(e, Event::Failed(_)));
    assert!(
        matches!(
            events[..],
            [Event::Failed(SessionError::Tool {
                tool: "rival",
                source: ToolError::OwnedTwice {
                    owner: "sample",
                    ..
                }
            })]
        ),
        "{events:?}"
    );

    // Left out: its commands are refused, and the values have no place for it.
    let mut driven = Driven::new(&[&Sample, &Rival]);
    driven.open(&scratch("rival"));
    let events = driven.run([Command::SetControl {
        tool: "rival".to_owned(),
        control: "amount".to_owned(),
        value: ControlValue::Number(0.5),
        done: true,
    }]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::UnknownTool(_))]
        ),
        "{events:?}"
    );
    let tools: Vec<&str> = values(&events).tools.iter().map(|m| m.tool).collect();
    assert_eq!(tools, ["sample"]);
}

thread_local! {
    /// How many times [`Lists`] has been asked for its `counted` list on this thread: a
    /// `Driven` engine runs on its test's, so each test counts only its own asks.
    static COUNTED_ASKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times [`Lists`] has been asked for its `counted` list on this thread.
fn counted_asked() -> u64 {
    COUNTED_ASKED.with(std::cell::Cell::get)
}

/// A tool with two choices for the session's lists (decision 30): `mode`, which
/// every photo lists only at its default, one, as darktable lists a monochrome
/// sensor's one demosaic method; and `counted`, whose list panics, counting the times
/// it is asked. It owns and binds nothing.
struct Lists;

static LISTS: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "lists",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Choice {
                    control: "mode",
                    style: ChoiceStyle::List,
                    end: &[],
                },
                Row::Choice {
                    control: "counted",
                    style: ChoiceStyle::List,
                    end: &[],
                },
            ],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        shortcuts: &[],
        lives: apertrust_tools::Lives::ToolsPanel,
    },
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
            id: "mode",
            kind: ControlKind::Choice {
                options: &["one", "two"],
                default: 0,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
        Control {
            id: "counted",
            kind: ControlKind::Choice {
                options: &["a", "b"],
                default: 0,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
    ],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for Lists {
    fn definition(&self) -> &'static ProcessingDefinition {
        &LISTS
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn options(&self, control: &str, _: &ImageContext) -> Vec<&'static str> {
        if control == "counted" {
            COUNTED_ASKED.with(|asked| asked.set(asked.get() + 1));
            panic!("no list for counted");
        }
        vec!["one"]
    }
}

fn method(option: u32) -> Command {
    set("method", ControlValue::Choice(option), true)
}

#[test]
fn a_choice_reports_the_options_its_photo_lists_and_refuses_any_other() {
    let path = scratch("listed");
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.open(&path);
    let reported = values(&events);
    let method = control(reported, "sample", "method");
    assert_eq!(method.options, ["even", "biased", "film"]);
    assert!(method.available);
    assert_eq!(control(reported, "sample", "size").options.len(), 3);
    assert!(control(reported, "sample", "grain").options.is_empty());
    // Camera is refused, the edit as it was.
    let events = driven.run([self::method(CAMERA)]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::NotListed {
                tool: "sample",
                control: "method",
                option,
            })] if option == "camera"
        ),
        "{events:?}"
    );
    assert!(driven.engine.open.as_ref().unwrap().edit.is_empty());
    // On a photo that records a bias, it is listed and taken.
    let biased = path.with_file_name("bias.ARW");
    let events = driven.open(&biased);
    let method = control(values(&events), "sample", "method");
    assert_eq!(method.options, ["even", "biased", "film", "camera"]);
    let events = driven.run([self::method(CAMERA)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let method = control(values(&events), "sample", "method");
    assert_eq!(method.value, ControlValue::Choice(CAMERA));
    driven.writes();
    remove(&path);
}

#[test]
fn an_option_from_another_photo_s_edit_is_kept_rendered_and_saved_as_it_is() {
    let path = scratch("unlisted");
    let mut edit = Edit::default();
    let mut biased = testing::image();
    if let Some(camera) = &mut biased.camera {
        camera.exposure_bias = -0.7;
    }
    let camera = ControlValue::Choice(CAMERA);
    edit.set_control(&Sample, "method", camera.clone(), &biased)
        .unwrap();
    let xml = sidecar::to_xml(&edit, OPERATIONS, &[&Sample], BUILD);
    std::fs::write(sidecar::path_for(&path), &xml).unwrap();
    // Opened on a photo that records no bias, which does not list camera: kept, the
    // photo editable, its frame rendered with nothing failing.
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.open(&path);
    assert!(
        matches!(events.first(), Some(Event::Opened(photo)) if photo.view_only.is_none()),
        "{events:?}"
    );
    assert!(failures(&events).is_empty(), "{events:?}");
    frame(&driven.gpu, &events);
    let method = control(values(&events), "sample", "method");
    assert_eq!(method.value, camera);
    assert_eq!(method.options, ["even", "biased", "film"]);
    assert!(method.available);
    // Saved as it is after another change.
    driven.run([set("grain", ControlValue::Number(20.0), true)]);
    let sidecar = sidecar::path_for(&path);
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    let saved = std::fs::read_to_string(&sidecar).unwrap();
    assert!(saved.contains(r#"control:method="camera""#), "{saved}");
    // Choosing another option leaves it, and it cannot come back.
    driven.run([self::method(0)]);
    let events = driven.run([self::method(CAMERA)]);
    assert_eq!(failures(&events).len(), 1, "{events:?}");
    driven.writes();
    remove(&path);
}

#[test]
fn a_choice_whose_photo_lists_only_the_option_it_holds_is_unavailable() {
    let path = scratch("alone");
    let mut driven = Driven::new(&[&Sample, &Lists]);
    let events = driven.open(&path);
    let values = values(&events);
    let mode = control(values, "lists", "mode");
    assert_eq!(
        (mode.options.as_slice(), mode.available),
        (&["one"][..], false)
    );
    // A list with unported options beside the one held stays live, as Exposure's Mode.
    assert!(control(values, "sample", "method").available);
    let events = driven.run([Command::SetControl {
        tool: "lists".to_owned(),
        control: "mode".to_owned(),
        value: ControlValue::Choice(1),
        done: true,
    }]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::NotListed { option, .. })] if option == "two"
        ),
        "{events:?}"
    );
    remove(&path);
}

#[test]
fn a_list_that_panics_lists_every_option_asked_once_as_the_photo_opens() {
    let path = scratch("panicking-list");
    let mut driven = Driven::new(&[&Sample, &Lists]);
    let before = counted_asked();
    let events = driven.open(&path);
    let counted = control(values(&events), "lists", "counted");
    assert_eq!(
        (counted.options.as_slice(), counted.available),
        (&["a", "b"][..], true)
    );
    assert_eq!(counted_asked(), before + 1);
    // Reported again after a change, it is not asked again.
    let events = driven.run([set("grain", ControlValue::Number(20.0), true)]);
    assert_eq!(
        control(values(&events), "lists", "counted").options,
        ["a", "b"]
    );
    assert_eq!(counted_asked(), before + 1);
    driven.writes();
    remove(&path);
}

#[test]
fn a_control_that_cannot_act_on_the_photo_is_reported_unavailable() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("available");
    let mut driven = Driven::new(&[&Exposure]);
    let events = driven.open(&path);
    let values = values(&events);
    // The synthetic raw records no exposure bias, so there is none to undo.
    assert!(!control(values, "exposure", "undo_exposure_compensation").available);
    assert!(control(values, "exposure", "exposure").available);
    assert!(control(values, "exposure", "black_level_correction").available);
    // Nor does its camera hold exposure back in a highlight-preserving mode.
    assert!(!control(values, "exposure", "undo_highlight_protection").available);
    // Automatic mode's controls act on a raw.
    assert!(control(values, "exposure", "mode").available);
    assert!(control(values, "exposure", "meter_at").available);
    remove(&path);
}

/// Exposure's two camera rows are hidden on a photo that gives them nothing to do,
/// and shown with the photo's value after their labels on one that does (decision 88);
/// every other row shows, with no value.
#[test]
fn the_photo_says_which_rows_show_and_the_values_after_their_labels() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("camera-rows");
    let mut driven = Driven::new(&[&Exposure]);
    let events = driven.open(&path);
    let camera = ["undo_exposure_compensation", "undo_highlight_protection"];
    for state in &values(&events).tools[0].controls {
        assert_eq!(state.visible, !camera.contains(&state.control), "{state:?}");
        assert_eq!(state.label_value, None, "{state:?}");
    }
    let held = path.with_file_name("held.ARW");
    let events = driven.open(&held);
    let report = values(&events);
    for state in &report.tools[0].controls {
        assert!(state.visible, "{state:?}");
    }
    let bias = control(report, "exposure", "undo_exposure_compensation").label_value;
    let given_back = control(report, "exposure", "undo_highlight_protection").label_value;
    assert_eq!(
        bias,
        Some(LabelValue {
            value: -2.0 / 3.0,
            unit: apertrust_tools::Unit::Ev,
            format: ValueFormat::Thirds,
        })
    );
    assert_eq!(
        given_back,
        Some(LabelValue {
            value: 1.0,
            unit: apertrust_tools::Unit::Ev,
            format: ValueFormat::Decimals(1),
        })
    );
    // Read once as the photo opened, they stay through a change.
    let events = driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "undo_exposure_compensation".to_owned(),
        value: ControlValue::Bool(false),
        done: true,
    }]);
    let state = control(values(&events), "exposure", "undo_exposure_compensation");
    assert!(state.visible);
    assert_eq!(state.label_value, bias);
    // And through an undo and a move to the history's start.
    for command in [Command::Undo, Command::GoTo { step: None }] {
        let events = driven.run([command]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let state = control(values(&events), "exposure", "undo_exposure_compensation");
        assert_eq!(state.value, ControlValue::Bool(true));
        assert!(state.visible);
        assert_eq!(state.label_value, bias);
    }
    driven.writes();
    remove(&path);
}

/// Where the decode reads a bias the metadata missed, the photo's rows are read again
/// from the decode's context as it goes live, as its options are.
#[test]
fn the_decode_s_context_says_which_rows_show() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("rebias").with_file_name("rebias.ARW");
    let mut driven = Driven::new(&[&Exposure]);
    let events = driven.open(&path);
    let reports: Vec<&Values> = events
        .iter()
        .filter_map(|event| match event {
            Event::Values(values) => Some(values),
            _ => None,
        })
        .collect();
    // The metadata's values first, with no bias: hidden.
    let first = control(reports[0], "exposure", "undo_exposure_compensation");
    assert!(!first.visible && first.label_value.is_none(), "{first:?}");
    let live = control(
        reports[reports.len() - 1],
        "exposure",
        "undo_exposure_compensation",
    );
    assert!(live.visible, "{live:?}");
    assert_eq!(live.label_value.map(|label| label.value), Some(-2.0 / 3.0));
    let revised = events
        .iter()
        .rposition(|event| matches!(event, Event::Opened(_)))
        .unwrap();
    let Event::Opened(photo) = &events[revised] else {
        unreachable!()
    };
    assert_eq!(
        photo.image.as_ref(),
        &driven.engine.open.as_ref().unwrap().image
    );
    assert!(
        revised
            < events
                .iter()
                .rposition(|event| matches!(event, Event::Values(_)))
                .unwrap()
    );
    remove(&path);
}

/// A tool whose `visible` and `label_value` panic, as a tool's bug may make them.
struct Hiding;

impl ProcessingTool for Hiding {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn visible(&self, _: &str, _: &ImageContext) -> bool {
        panic!("a bug in visibility")
    }

    fn label_value(&self, _: &str, _: &ImageContext) -> Option<LabelValue> {
        panic!("a bug in a label's value")
    }
}

#[test]
fn rows_whose_tool_panics_all_show_with_no_value() {
    let path = scratch("hiding");
    let mut driven = Driven::new(&[&Hiding]);
    let events = driven.open(&path);
    assert!(failures(&events).is_empty(), "{events:?}");
    let controls = &values(&events).tools[0].controls;
    assert!(!controls.is_empty());
    for state in controls {
        assert!(state.visible, "{state:?}");
        assert_eq!(state.label_value, None, "{state:?}");
    }
    remove(&path);
}

/// The rendered thumbnail renders the edit as its file holds it: with Exposure hidden
/// by `Hide`, so the frame shows manual mode, automatic mode set still
/// counts the raw's histogram, and the thumbnail's plan applies it (decision 87).
#[test]
fn automatic_mode_on_a_hidden_tool_still_counts_for_the_thumbnail() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("hidden-automatic");
    let mut driven = Driven::new(&[&Exposure]);
    driven.open(&path);
    let events = driven.run([Command::Hide {
        tool: "exposure".to_owned(),
        hidden: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let events = driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "mode".to_owned(),
        value: ControlValue::Choice(1),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let open = driven.engine.open.as_ref().unwrap();
    assert!(
        open.image.raw_histogram.is_some(),
        "counted for the saved edit"
    );
    assert!(driven.engine.thumbnail_plan(open).is_ok());
    driven.writes();
    remove(&path);
}

/// Exposure's automatic mode reports the exposure it computes from the raw's histogram
/// with the values that show it, before the frame that applies it (decision 87): none
/// in manual mode, where nothing is counted; a target level 2 EV higher puts it 2 EV
/// higher.
#[test]
fn automatic_mode_reports_the_exposure_it_computes_with_the_values() {
    use apertrust_tools::processing::exposure::Exposure;
    let path = scratch("computed");
    let mut driven = Driven::new(&[&Exposure]);
    let computed = |events: &[Event]| {
        let values = values(events);
        let [computed] = values.tools[0].computed.as_slice() else {
            panic!("one computed value: {values:?}");
        };
        assert_eq!(computed.id, "computed_exposure");
        computed.value
    };
    let opened = driven.open(&path);
    assert_eq!(computed(&opened), None);
    let set = |control: &str, value| Command::SetControl {
        tool: "exposure".to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    let events = driven.run([set("mode", ControlValue::Choice(1))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let values_at = (events.iter()).position(|e| matches!(e, Event::Values(_)));
    let frame_at = (events.iter()).position(|e| matches!(e, Event::Frame(_)));
    assert!(
        values_at.is_some() && frame_at.is_some() && values_at < frame_at,
        "{events:?}"
    );
    let first = computed(&events).expect("computed in automatic mode");
    assert!(first.is_finite());
    let events = driven.run([set("place_at", ControlValue::Number(-2.0))]);
    let second = computed(&events).expect("computed in automatic mode");
    assert!((second - first - 2.0).abs() < 1e-5, "{first} then {second}");
    // Back in manual mode the computed value is hidden, none.
    let events = driven.run([set("mode", ControlValue::Choice(0))]);
    assert_eq!(computed(&events), None);
    driven.writes();
    remove(&path);
}

/// Sample's coarseness acts only on coarse grain that is on, as darktable makes
/// vignetting's width/height ratio insensitive while automatic ratio is on (decision
/// 30): every kind of change moves it, a set, a reset, a preset's option, a view's
/// coordinate and a held gesture, and a keep leaves it.
#[test]
fn a_control_another_s_value_disables_follows_it_after_each_change_keeping_its_value() {
    let path = scratch("follows");
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    assert!(!control(values(&opened), "sample", "coarseness").available);
    // Each change's report: coarseness's availability and value, and the pair's
    // difference, with every other control available.
    let mut run = |command: Command| {
        let events = driven.run([command]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let values = values(&events);
        let sample = &values.tools[0];
        let mut others = sample.controls.iter().filter(|c| c.control != "coarseness");
        assert!(others.all(|c| c.available), "{sample:?}");
        let state = control(values, "sample", "coarseness");
        let ControlValue::Number(value) = state.value else {
            unreachable!()
        };
        (state.available, value, pair(values)[1].0)
    };
    let keep = |control: &str, kept| Command::Keep {
        tool: "sample".to_owned(),
        control: control.to_owned(),
        kept,
    };
    let (number, coarse) = (ControlValue::Number, ControlValue::Choice(2));
    // Unavailable, it still takes a value, and keeps it throughout.
    assert_eq!(
        run(set("coarseness", number(150.0), true)),
        (false, 150.0, -100.0)
    );
    assert_eq!(run(set("grain", number(20.0), true)), (false, 150.0, -80.0));
    // A set of size to coarse makes it available; a keep leaves it so.
    assert_eq!(run(set("size", coarse.clone(), true)), (true, 150.0, -80.0));
    assert_eq!(run(keep("size", false)), (true, 150.0, -80.0));
    assert_eq!(run(keep("grain", true)), (true, 150.0, -80.0));
    // A reset of size to medium takes that back.
    assert_eq!(run(reset("size")), (false, 150.0, -80.0));
    // So do a preset's options: grainy writes coarse grain on, untouched medium and off.
    assert_eq!(run(apply("grainy")), (true, 150.0, -50.0));
    assert_eq!(run(apply("untouched")), (false, 150.0, -100.0));
    // Coarse but off: the pair's sum moves grain on, then off again.
    assert_eq!(run(set("size", coarse, true)), (false, 150.0, -100.0));
    assert_eq!(run(set("bias", number(50.0), true)), (false, 150.0, -50.0));
    assert_eq!(run(set("sum", number(70.0), true)), (true, 150.0, -50.0));
    // A drag of the sum, the difference held at −50 %, follows each step.
    assert_eq!(run(set("sum", number(50.0), false)), (false, 150.0, -50.0));
    assert_eq!(run(set("sum", number(90.0), false)), (true, 150.0, -50.0));
    assert_eq!(run(set("sum", number(50.0), true)), (false, 150.0, -50.0));
    remove(&path);
}

/// Sample's coarseness reaches up to 100 % plus the bias (decision 30): the session
/// reports each number's range for the values it reports, refuses a value outside it,
/// and clamps one a change leaves outside in that change, saved once with it; an edit
/// read with one outside is clamped as the photo opens.
#[test]
fn a_range_that_follows_another_control_is_reported_and_its_clamp_is_one_change() {
    let path = scratch("ranges");
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let range = |values: &Values| control(values, "sample", "coarseness").range.unwrap();
    assert_eq!(range(values(&opened)).max, 200.0);
    assert_eq!(control(values(&opened), "sample", "size").range, None);
    let events = driven.run([set("coarseness", ControlValue::Number(150.0), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.writes();
    // A bias of 20 % moves the range to 50 to 120 %, and clamps coarseness with it.
    let events = driven.run([set("bias", ControlValue::Number(20.0), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let reported = values(&events);
    let coarseness = control(reported, "sample", "coarseness");
    assert_eq!(
        (coarseness.value.clone(), coarseness.mark),
        (ControlValue::Number(120.0), Some(Mark::Kept))
    );
    assert_eq!(
        (range(reported).max, range(reported).soft),
        (120.0, (50.0, 120.0))
    );
    assert_eq!(
        written(&driven.writes()),
        [(sidecar::path_for(&path).as_path(), true)],
        "the clamp saved with its change"
    );
    // A value outside the range the values give now is refused.
    let events = driven.run([set("coarseness", ControlValue::Number(150.0), true)]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::Control {
                source: ControlError::OutOfRange { .. },
                ..
            })]
        ),
        "{events:?}"
    );
    remove(&path);

    // An edit read with a number outside its range is clamped as the photo opens.
    let path = scratch("ranges-read");
    let mut edit = Edit::default();
    let image = testing::image();
    edit.set_control(&Sample, "coarseness", ControlValue::Number(150.0), &image)
        .unwrap();
    edit.set_control(&Sample, "bias", ControlValue::Number(20.0), &image)
        .unwrap();
    let xml = sidecar::to_xml(&edit, OPERATIONS, &[&Sample], "test");
    std::fs::write(sidecar::path_for(&path), xml).unwrap();
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let coarseness = control(values(&opened), "sample", "coarseness");
    assert_eq!(coarseness.value, ControlValue::Number(120.0));
    remove(&path);
}

/// Each change's clamp asks every tool (decision 30) and passes over one whose
/// defaults for the photo panic: another tool's changes apply with their clamps, and
/// the photo stays open and saves them.
#[test]
fn a_tool_whose_defaults_panic_leaves_the_others_changes_to_apply() {
    let path = scratch("defaultless");
    let mut driven = Driven::new(&[&Defaultless, &Sample]);
    driven.open(&path);
    // A bias of 20 % clamps coarseness to 120 %.
    for (id, value, coarseness) in [("coarseness", 150.0, 150.0), ("bias", 20.0, 120.0)] {
        let events = driven.run([set(id, ControlValue::Number(value), true)]);
        assert!(failures(&events).is_empty(), "{id}: {events:?}");
        assert_eq!(
            control(values(&events), "sample", "coarseness").value,
            ControlValue::Number(coarseness)
        );
    }
    assert!(!driven.writes().is_empty());
    let mut again = Driven::new(&[&Defaultless, &Sample]);
    let opened = again.open(&path);
    let coarseness = control(values(&opened), "sample", "coarseness");
    assert_eq!(coarseness.value, ControlValue::Number(120.0));
    remove(&path);
}

/// A drag of a view's coordinate whose move of a range clamps another control
/// (decision 30): each step clamps in the same change, and the coordinates it holds
/// survive the clamp, the difference held exactly where the tool's view of the
/// values would round it.
#[test]
fn a_coordinate_s_drag_clamps_what_its_range_leaves_outside_holding_the_others() {
    let path = scratch("view-clamp");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("coarseness", ControlValue::Number(180.0), true)]);
    // The difference up, the sum held at 100: a bias of 70.15 %, so coarseness reaches
    // only 170.15 % and is clamped there, kept.
    let events = driven.run([set("difference", ControlValue::Number(-40.3), false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let [_, ControlValue::Number(bias)] = unviewed([100.0, -40.3]) else {
        unreachable!()
    };
    let coarseness = control(values(&events), "sample", "coarseness");
    assert_eq!(
        (coarseness.value.clone(), coarseness.mark),
        (ControlValue::Number(100.0 + bias), Some(Mark::Kept))
    );
    // Then the sum down to 97, the difference held through the clamp: a bias of 68.65 %,
    // so coarseness is clamped again, to 168.65 %.
    let events = driven.run([set("sum", ControlValue::Number(97.0), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let shown = values(&events);
    assert_eq!(coordinate(shown, "difference").value, -40.3);
    let [_, ControlValue::Number(bias)] = unviewed([97.0, -40.3]) else {
        unreachable!()
    };
    let coarseness = control(shown, "sample", "coarseness");
    assert_eq!(coarseness.value, ControlValue::Number(100.0 + bias));
    assert!((100.0 + bias - 168.65).abs() < 1e-3, "{bias}");
    assert_ne!(viewed(&grain_and_bias(shown))[1], -40.3);
    driven.writes();
    remove(&path);
}

/// A drag step whose clamp would rewrite what the step itself wrote is the tool's
/// failure (decision 30): [`Pushing`]'s bias writes a coarseness of 190 % as it
/// moves, which a bias under 90 % leaves outside. The step is refused, the edit as the
/// step before left it, and the gesture's held coordinates dropped: the coordinates are
/// the tool's view of the values again.
#[test]
fn a_drag_step_whose_clamp_is_refused_changes_nothing_and_ends_the_gesture() {
    let path = scratch("view-clamp-refused");
    let mut driven = Driven::new(&[&Pushing]);
    driven.open(&path);
    // A bias of 95.15 %, then 96.7 %, coarseness written at 190 %, inside; then
    // coarseness set to 150 %, which leaves the pair's coordinates held.
    driven.run([set("difference", ControlValue::Number(-90.3), false)]);
    driven.run([set("sum", ControlValue::Number(103.1), false)]);
    let events = driven.run([set("coarseness", ControlValue::Number(150.0), false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let held = values(&events);
    assert_eq!(pair(held).map(|(value, ..)| value), [103.1, -90.3]);
    let stepped = grain_and_bias(held);
    // A bias of 86.7 % writes coarseness at 190 %, outside, and the clamp would
    // rewrite it.
    let events = driven.run([set("difference", ControlValue::Number(-70.3), false)]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::ClampFailed {
                tool: "sample",
                control: "coarseness"
            })]
        ),
        "{events:?}"
    );
    let refused = values(&events);
    assert_eq!(grain_and_bias(refused), stepped);
    assert_eq!(
        control(refused, "sample", "coarseness").value,
        ControlValue::Number(150.0)
    );
    let shown = pair(refused).map(|(value, ..)| value);
    assert_eq!(shown[..], viewed(&stepped)[..]);
    assert_ne!(shown[0], 103.1);
    driven.writes();
    remove(&path);
}

#[test]
fn an_availability_that_panics_keeps_the_photo_s_defaults_and_shows_the_controls_live() {
    let path = scratch("touchy");
    let mut driven = Driven::new(&[&Sample, &Touchy]);
    let touchy = |events: &[Event]| {
        assert!(failures(events).is_empty(), "{events:?}");
        values(events).tools[1].clone()
    };
    let untouched = touchy(&driven.open(&path));
    assert!(!untouched.edited);
    // Trigger on reaches the bug, and the values are reported twice while it is.
    let on = Command::SetControl {
        tool: "touchy".to_owned(),
        control: "trigger".to_owned(),
        value: ControlValue::Bool(true),
        done: true,
    };
    let reports = [
        touchy(&driven.run([on])),
        touchy(&driven.run([set("grain", ControlValue::Number(20.0), true)])),
    ];
    for tool in &reports {
        let state = |id| tool.controls.iter().find(|c| c.control == id).unwrap();
        // The photo's defaults stand: level at its width, its preset's option matched,
        // and nothing but the trigger edited.
        let level = state("level");
        assert_eq!(level.value, ControlValue::Number(84.0));
        assert_eq!(level.default, ControlValue::Number(84.0));
        assert_eq!(tool.presets[0].matching.as_deref(), Some("photo"));
        assert!(tool.edited);
        let edited: Vec<&str> = tool
            .controls
            .iter()
            .filter(|c| c.value != c.default)
            .map(|c| c.control)
            .collect();
        assert_eq!(edited, ["trigger"]);
        // Every control ported shows live, the one not ported does not.
        assert!(level.available && state("trigger").available);
        assert!(!state("later").available);
    }
    // Warned of once for the photo.
    let open = driven.engine.open.as_ref().expect("the photo is open");
    assert_eq!(open.failed.available, BTreeSet::from(["touchy"]));
    // Trigger off, it answers again, and nothing is edited.
    let off = Command::ResetControl {
        tool: "touchy".to_owned(),
        control: "trigger".to_owned(),
    };
    let tool = touchy(&driven.run([off]));
    assert_eq!(tool, untouched);
    driven.writes();
    remove(&path);
}

#[test]
fn set_takes_only_unowned_parameters_of_operations_an_unedited_photo_runs_at_instance_0() {
    let path = scratch("set");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let set_param = |(operation, instance): (&str, u32), param: &str, value| Command::Set {
        operation: operation.to_owned(),
        param: param.to_owned(),
        value,
        instance,
    };
    let events = driven.run([
        set_param(("exposure", 0), "exposure", Value::Float(1.0)),
        set_param(("grain", 0), "strength", Value::Float(10.0)),
        set_param(("exposure", 0), "black", Value::Float(0.01)),
        // An instance no tool binds (decision 140).
        set_param(("exposure", 1), "black", Value::Float(0.02)),
    ]);
    let failures = failures(&events);
    assert!(
        matches!(
            failures[..],
            [
                SessionError::Edit(EditError::Owned { tool: "sample", .. }),
                SessionError::Edit(EditError::Optional { operation: "grain" }),
                SessionError::Edit(EditError::Instance {
                    operation: "exposure",
                    instance: 1
                }),
            ]
        ),
        "{failures:?}"
    );
    let black = ("exposure", "black", Value::Float(0.01));
    assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &[], &[black]));
    let values = values(&events);
    assert!(values.edited);
    assert!(
        values
            .settings
            .contains(&Setting::new("exposure", "black", Value::Float(0.01)))
    );
    remove(&path);
}

#[test]
fn a_tool_whose_binding_fails_is_left_out_and_the_rest_renders() {
    let path = scratch("faulty");
    let mut driven = Driven::new(&[&Faulty, &Sample]);
    driven.open(&path);
    let faulty = |control: &str| Command::SetControl {
        tool: "faulty".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Bool(true),
        done: true,
    };
    let events = driven.run([faulty("panic")]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Tool {
                tool: "faulty",
                source: ToolError::Panicked(_)
            }]
        ),
        "{events:?}"
    );
    // The tool left out, the plan as it was: the untouched frame shown stays.
    assert!(!framed(&events), "{events:?}");
    // Reported once: the next change renders Sample's part, and says nothing more.
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let exposure = ("exposure", "exposure", Value::Float(0.7 + 0.5));
    assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &[], &[exposure]));
    let events = driven.run([faulty("stray")]);
    assert!(failures(&events).is_empty(), "{events:?}");

    // The saved edit still opens, the tool reported again, the rest rendered.
    driven.writes();
    let mut again = Driven::new(&[&Faulty, &Sample]);
    let events = again.open(&path);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Tool { tool: "faulty", .. }]
        ),
        "{events:?}"
    );
    assert!(frame(&again.gpu, &events) == direct(&again.gpu, &[], &[exposure]));
    remove(&path);
}

/// A photo whose saved edit holds Rotate and perspective's rotation opens with the
/// geometry's extent: the warp's output, larger than the photo, as the plan gives it,
/// never the photo's own size.
#[test]
fn a_rotated_photo_opens_with_its_geometry_s_extent() {
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    static ROTATING: &[&dyn ProcessingTool] = &[&RotateAndPerspective];
    let path = scratch("rotated-extent");
    let mut edit = Edit::default();
    let image = testing::image();
    edit.set_control(
        &RotateAndPerspective,
        "rotation",
        ControlValue::Number(2.0),
        &image,
    )
    .unwrap();
    let xml = sidecar::to_xml(&edit, OPERATIONS, ROTATING, BUILD);
    std::fs::write(sidecar::path_for(&path), xml).unwrap();
    let mut driven = Driven::new(ROTATING);
    let mut events = driven.open(&path);
    events.extend(driven.settle());
    let extent = values(&events).extent;
    let open = driven.engine.open.as_ref().expect("a photo open");
    let photo = [open.image.width, open.image.height];
    let instances = edit::instances(&open.edit, OPERATIONS, ROTATING, &open.image).instances;
    let rotated = crate::pipeline::extent(&instances, &open.image).unwrap();
    assert_eq!(extent, rotated);
    assert!(
        extent[0] > photo[0] && extent[1] > photo[1],
        "{extent:?} of {photo:?}"
    );
    remove(&path);
}

/// Whether the photo is turned a quarter after Rotate and perspective, darktable's
/// `isflipped` (`docs/tools/rotate-and-perspective.md`, J10): each of Orientation's eight
/// on a 3:2 photo and a 3:1 one, swapped exactly where darktable's test holds; and, where
/// the plan's geometries cannot be worked out, the photo's own quarter turn alone.
#[test]
fn the_lens_shifts_labels_swap_where_the_photo_is_turned_a_quarter_after_the_tool() {
    use apertrust_tools::processing::orientation::{ORIENTATIONS, Orientation};
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    static BOTH: &[&dyn ProcessingTool] = &[&RotateAndPerspective, &Orientation];
    let turned_on = |[width, height]: [u32; 2], orientation: &str| {
        let mut image = testing::image();
        (image.width, image.height) = (width, height);
        image.region = [0, 0, width, height];
        let mut edit = Edit::default();
        let index = ORIENTATIONS.iter().position(|o| *o == orientation).unwrap();
        edit.set_control(
            &Orientation,
            "transform",
            ControlValue::Choice(index as u32),
            &image,
        )
        .unwrap();
        let instances = edit::instances(&edit, OPERATIONS, BOTH, &image).instances;
        super::super::values::turned(&RotateAndPerspective, OPERATIONS, &instances, &image)
    };
    for (size, swapped) in [
        (
            [300, 200],
            &[
                "flip_vertically",
                "flip_horizontally",
                "rotate_minus_90",
                "rotate_90",
            ][..],
        ),
        (
            [300, 100],
            &["transpose", "rotate_minus_90", "rotate_90", "transverse"][..],
        ),
    ] {
        for orientation in &ORIENTATIONS[1..] {
            assert_eq!(
                turned_on(size, orientation),
                swapped.contains(orientation),
                "{orientation} on {size:?}"
            );
        }
    }
    // A tool that owns no operation is never turned.
    assert!(!super::super::values::turned(
        &Defaultless,
        OPERATIONS,
        &[],
        &testing::image()
    ));
    // The photo's own orientation, darktable's guess before its pipe runs: only a
    // quarter turn, never a mirror.
    for (orientation, quarter) in [
        (0, false),
        (1, false),
        (3, false),
        (4, false),
        (5, true),
        (6, true),
        (7, false),
    ] {
        let mut image = testing::image();
        if let Some(camera) = &mut image.camera {
            camera.orientation = orientation;
        }
        assert_eq!(super::turned_by_exif(&image), quarter, "{orientation}");
    }
}

/// The session reports the turn with each tool's state as it renders the edit: Rotate and
/// perspective, whose lens shifts' words follow it, is turned once Orientation turns the
/// photo a quarter, and back once it no longer does; a tool with no such slider never is,
/// Haze removal's even though its operation runs before Orientation's turn.
#[test]
fn the_values_report_the_turn_after_a_tool_that_asks_for_it() {
    use apertrust_tools::processing::haze_removal::HazeRemoval;
    use apertrust_tools::processing::orientation::{ORIENTATIONS, Orientation};
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    static THREE: &[&dyn ProcessingTool] = &[&HazeRemoval, &RotateAndPerspective, &Orientation];
    let path = scratch("turned-values");
    let mut driven = Driven::new(THREE);
    let opened = driven.open(&path);
    let turned = |events: &[Event], tool: &str| {
        let state = values(events).tools.iter().find(|t| t.tool == tool);
        state.expect("the tool's state").turned
    };
    assert!(!turned(&opened, "rotate_and_perspective"));
    let orientation = |option: &str| {
        let at = ORIENTATIONS.iter().position(|o| *o == option).unwrap();
        Command::SetControl {
            tool: "orientation".to_owned(),
            control: "transform".to_owned(),
            value: ControlValue::Choice(at as u32),
            done: true,
        }
    };
    let events = driven.run([orientation("rotate_minus_90")]);
    assert!(turned(&events, "rotate_and_perspective"));
    assert!(!turned(&events, "haze_removal"));
    assert!(!turned(&events, "orientation"));
    let events = driven.run([orientation("rotate_180")]);
    assert!(!turned(&events, "rotate_and_perspective"));
    remove(&path);
}

thread_local! {
    /// The stage [`Staged`]'s `follow` was last handed, on this thread: a `Driven` engine
    /// runs on its test's.
    static FOLLOWED_AT: std::cell::Cell<Option<[u32; 2]>> = const { std::cell::Cell::new(None) };
}

/// A tool that reads the stage its operation, vignetting, reads
/// (`ProcessingDefinition::reads_stage`): after Orientation, so its stage turns with the
/// photo. It binds nothing, and its `follow` records the stage it is handed.
struct Staged;

static STAGED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "staged",
        ..RIVAL.tool
    },
    reads_stage: true,
    ..RIVAL
};

static STAGED_OWNS: [Owned; 1] = [Owned::new("vignette", "scale")];

impl ProcessingTool for Staged {
    fn definition(&self) -> &'static ProcessingDefinition {
        &STAGED
    }

    fn owns(&self) -> &'static [Owned] {
        &STAGED_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn follow(&self, _: &str, _: &Controls, image: &ImageContext) -> Controls {
        FOLLOWED_AT.with(|at| at.set(image.stage));
        Controls::new()
    }
}

/// A tool that reads its stage is told it, as the edit leaves the developed image before its
/// operation: the photo's size, turned where its EXIF turns it; in its state, and on the
/// context its code is handed as a control changes. Another tool is told none.
#[test]
fn a_tool_that_reads_its_stage_is_told_it_as_orientation_turns_it() {
    for (file, stage) in [("synthetic.ARW", [84, 62]), ("portrait.ARW", [62, 84])] {
        let path = scratch("staged").with_file_name(file);
        let mut driven = Driven::new(&[&Sample, &Staged]);
        let mut events = driven.run([
            Command::Open(path.clone()),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{events:?}");
        let state = |events: &[Event], tool: &str| {
            let tools = &values(events).tools;
            (tools.iter().find(|state| state.tool == tool))
                .unwrap_or_else(|| panic!("{tool} in {tools:?}"))
                .stage
        };
        assert_eq!(state(&events, "staged"), Some(stage), "{file}");
        assert_eq!(state(&events, "sample"), None, "{file}");
        FOLLOWED_AT.with(|at| at.set(None));
        let events = driven.run([Command::SetControl {
            tool: "staged".to_owned(),
            control: "amount".to_owned(),
            value: ControlValue::Number(0.5),
            done: true,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(
            FOLLOWED_AT.with(std::cell::Cell::get),
            Some(stage),
            "{file}"
        );
        remove(&path);
    }
}

/// Sample, Orientation and [`Staged`].
static TURNING: [&dyn ProcessingTool; 3] = [
    &Sample,
    &apertrust_tools::processing::orientation::Orientation,
    &Staged,
];

/// A tool's stage is the edit's, as its commands read it, whatever `Hide` hides: the
/// photo the person turned with Orientation, then Orientation hidden, its stage still
/// turned.
#[test]
fn a_tool_s_stage_is_the_edit_s_while_orientation_is_hidden() {
    let path = scratch("staged-hidden");
    let mut driven = Driven::new(&TURNING);
    driven.open(&path);
    let stage = |events: &[Event]| {
        let tools = &values(events).tools;
        (tools.iter().find(|state| state.tool == "staged"))
            .unwrap()
            .stage
    };
    let events = driven.run([Command::SetControl {
        tool: "orientation".to_owned(),
        control: "transform".to_owned(),
        // rotate_cw_90, a quarter turn.
        value: ControlValue::Choice(6),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(stage(&events), Some([62, 84]));
    let events = driven.run([Command::Hide {
        tool: "orientation".to_owned(),
        hidden: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(stage(&events), Some([62, 84]));
    remove(&path);
}

/// Sample with Following's look (`Follow::Look`), whose Custom says the grain.
static LOOK: [&dyn ProcessingTool; 1] = [&apertrust_tools::testing::Following(
    apertrust_tools::testing::Follow::Look,
)];

/// A preset row that says its own Custom reports the words' arguments while no option
/// matches the values, and none while one does.
#[test]
fn a_preset_row_reports_its_own_custom_where_no_option_matches() {
    let path = scratch("custom");
    let mut driven = Driven::new(&LOOK);
    driven.open(&path);
    let look = |events: &[Event]| {
        let tools = &values(events).tools;
        let sample = tools.iter().find(|state| state.tool == "sample").unwrap();
        let look = sample.presets.iter().find(|row| row.preset == "look");
        look.unwrap().clone()
    };
    // Grain at 37 %: neither untouched nor coarse.
    let events = driven.run([Command::SetControl {
        tool: "sample".to_owned(),
        control: "grain".to_owned(),
        value: ControlValue::Number(37.0),
        done: true,
    }]);
    let row = look(&events);
    assert_eq!(row.matching, None);
    assert_eq!(row.custom, Some(vec![("grain".to_owned(), 37.0)]));
    let events = driven.run([Command::ApplyPreset {
        tool: "sample".to_owned(),
        preset: "look".to_owned(),
        option: "coarse".to_owned(),
    }]);
    let row = look(&events);
    assert_eq!(row.matching.as_deref(), Some("coarse"));
    assert_eq!(row.custom, None);
    remove(&path);
}

/// Rival's definition with its amount on a line ending with `flip`, drawn with an icon of
/// each of two states (`Face::Either`), in its second past one half
/// (`ProcessingTool::action_on`).
struct Flipping;

static FLIPPING: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "flipping",
        tabs: &[Tab {
            id: None,
            rows: &[Row::Line {
                start: apertrust_tools::LineStart::Control("amount"),
                readouts: &[],
                end: &[apertrust_tools::End::Action(apertrust_tools::ActionEnd {
                    id: "flip",
                    face: apertrust_tools::Face::Either(
                        apertrust_tools::ButtonIcon::Landscape,
                        apertrust_tools::ButtonIcon::Portrait,
                    ),
                    menu: &[],
                    reads: &[],
                    unported: false,
                })],
            }],
        }],
        ..RIVAL.tool
    },
    ..RIVAL
};

static FLIPPING_OWNS: [Owned; 1] = [Owned::new("vignette", "scale")];

impl ProcessingTool for Flipping {
    fn definition(&self) -> &'static ProcessingDefinition {
        &FLIPPING
    }

    fn owns(&self) -> &'static [Owned] {
        &FLIPPING_OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn action_on(&self, action: &str, values: &Controls, _: &ImageContext) -> Option<bool> {
        (action == "flip").then(|| values.number("amount") > 0.5)
    }
}

static WITH_FLIPPING: [&dyn ProcessingTool; 2] = [&Sample, &Flipping];

/// The session reports the state of an action drawn with an icon of each, as the tool's
/// `action_on` gives it on the values (`ActionState::on`), and none for any other action.
#[test]
fn an_action_s_state_is_reported_with_it() {
    let path = scratch("flipping");
    let mut driven = Driven::new(&WITH_FLIPPING);
    driven.open(&path);
    let on = |events: &[Event]| {
        let tools = &values(events).tools;
        let flipping = tools.iter().find(|state| state.tool == "flipping").unwrap();
        let flip = flipping.actions.iter().find(|action| action.id == "flip");
        flip.unwrap().on
    };
    let events = driven.run([Command::SetControl {
        tool: "flipping".to_owned(),
        control: "amount".to_owned(),
        value: ControlValue::Number(0.2),
        done: true,
    }]);
    assert_eq!(on(&events), Some(false));
    let events = driven.run([Command::SetControl {
        tool: "flipping".to_owned(),
        control: "amount".to_owned(),
        value: ControlValue::Number(0.8),
        done: true,
    }]);
    assert_eq!(on(&events), Some(true));
    remove(&path);
}

/// Sample with Following's line of fields it works out (`Follow::Worked`).
static WORKED: [&dyn ProcessingTool; 1] = [&apertrust_tools::testing::Following(
    apertrust_tools::testing::Follow::Worked,
)];

/// A tool's worked fields are reported with its state, in the page's order, as the tool
/// works them out from its values, and follow them as they move.
#[test]
fn a_tool_reports_the_values_its_fields_work_out_as_its_values_move() {
    let path = scratch("worked");
    let mut driven = Driven::new(&WORKED);
    driven.open(&path);
    let worked = |events: &[Event]| {
        let tools = &values(events).tools;
        let sample = tools.iter().find(|state| state.tool == "sample").unwrap();
        (sample.worked.iter())
            .map(|worked| (worked.id, worked.value))
            .collect::<Vec<_>>()
    };
    let set = |value| Command::SetControl {
        tool: "sample".to_owned(),
        control: "grain".to_owned(),
        value: ControlValue::Number(value),
        done: true,
    };
    // Grain at 30 % with the bias at its default, 100 %; then at 60 %.
    let events = driven.run([set(30.0)]);
    assert_eq!(
        worked(&events),
        [("total", Some(130.0)), ("left", Some(70.0))]
    );
    let events = driven.run([set(60.0)]);
    assert_eq!(
        worked(&events),
        [("total", Some(160.0)), ("left", Some(40.0))]
    );
    remove(&path);
}

/// A tool turned off does nothing (decision 32), so its fields work out what its defaults
/// do, whatever values it keeps: Crop's Size the whole stage.
#[test]
fn an_off_tool_s_fields_work_out_its_defaults() {
    let path = scratch("worked-off");
    let mut driven = Driven::new(&WORKED);
    driven.open(&path);
    let worked = |events: &[Event]| {
        let tools = &values(events).tools;
        let sample = tools.iter().find(|state| state.tool == "sample").unwrap();
        (sample.worked.iter())
            .map(|worked| (worked.id, worked.value))
            .collect::<Vec<_>>()
    };
    driven.run([Command::SetControl {
        tool: "sample".to_owned(),
        control: "grain".to_owned(),
        value: ControlValue::Number(30.0),
        done: true,
    }]);
    // Grain kept at 30 %, worked out at its default, 0, with the bias's, 100 %.
    let events = driven.run([Command::Enable {
        tool: "sample".to_owned(),
        on: false,
    }]);
    assert_eq!(
        worked(&events),
        [("total", Some(100.0)), ("left", Some(100.0))]
    );
    remove(&path);
}
