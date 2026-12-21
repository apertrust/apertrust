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

//! A tool's controls through the session: on and off, refused values, presets, coordinates,
//! actions and follow writes.

use super::*;

/// A switched tool (decision 32): off and unedited on a new photo; a write at its
/// default turns it on, rendering darktable's new instance, the edit edited but the tool
/// not, no control off its default (decision 115); a cancelled gesture and its reset each
/// put it back off, the second rendering the untouched frame.
#[test]
fn a_switched_tool_reports_on_from_a_write_until_its_reset() {
    use apertrust_tools::processing::grain::Grain;
    let path = scratch("switched");
    let mut driven = Driven::new(&[&Grain]);
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    let state = |events: &[Event]| values(events).tools[0].clone();
    let grain = state(&opened);
    assert!(!grain.enabled && !grain.edited && !values(&opened).edited);
    let strength = |done| Command::SetControl {
        tool: "grain".to_owned(),
        control: "strength".to_owned(),
        value: ControlValue::Number(25.0),
        done,
    };
    let events = driven.run([strength(false)]);
    let grain = state(&events);
    assert!(!grain.always_on && grain.enabled && !grain.edited && values(&events).edited);
    assert!(grain.controls.iter().all(|c| c.value == c.default));
    assert!(frame(&driven.gpu, &events) != untouched);
    let events = driven.run([Command::CancelGesture {
        tool: "grain".to_owned(),
    }]);
    assert!(!state(&events).enabled);

    driven.run([strength(true)]);
    let events = driven.run([Command::ResetControl {
        tool: "grain".to_owned(),
        control: "strength".to_owned(),
    }]);
    assert!(state(&events).enabled, "a control's reset leaves it on");
    let events = driven.run([Command::ResetTool {
        tool: "grain".to_owned(),
    }]);
    let grain = state(&events);
    assert!(!grain.enabled && !grain.edited && !values(&events).edited);
    assert!(frame(&driven.gpu, &events) == untouched);
    remove(&path);
}

/// `Enable` (decision 115): a switched tool turned off keeps its values and marks,
/// rendering the untouched frame, not `always_on`, not `enabled`, and `edited`; turned
/// on again, it renders what it rendered before. A tool already so is left as it is,
/// and an always-on tool is refused, as is a tool the session lacks.
#[test]
fn enable_turns_a_switched_tool_off_keeping_its_values_and_on_again() {
    use apertrust_tools::processing::output_colour_profile::OutputColourProfile;
    use apertrust_tools::processing::soften::Soften;
    let path = scratch("enable");
    let mut driven = Driven::new(&[&OutputColourProfile, &Soften]);
    let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    let state = |events: &[Event]| values(events).tools[1].clone();
    let enable = |tool: &str, on| Command::Enable {
        tool: tool.to_owned(),
        on,
    };
    let amount = Command::SetControl {
        tool: "soften".to_owned(),
        control: "mix".to_owned(),
        value: ControlValue::Number(40.0),
        done: true,
    };
    let on = driven.run([amount]);
    let softened = frame(&driven.gpu, &on);
    assert!(softened != untouched);
    let kept = edit(&driven).tool("soften").cloned().unwrap();

    let events = driven.run([enable("soften", false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let soften = state(&events);
    assert!(!soften.always_on && !soften.enabled && soften.edited);
    assert!(values(&events).edited);
    assert_eq!(
        control(values(&events), "soften", "mix").value,
        ControlValue::Number(40.0)
    );
    assert!(frame(&driven.gpu, &events) == untouched);
    let mut off = kept.clone();
    off.set_enabled(false);
    assert_eq!(edit(&driven).tool("soften"), Some(&off));
    // Off already: nothing changes.
    let again = driven.run([enable("soften", false)]);
    assert!(failures(&again).is_empty(), "{again:?}");
    assert_eq!(edit(&driven).tool("soften"), Some(&off));

    let events = driven.run([enable("soften", true)]);
    let soften = state(&events);
    assert!(soften.enabled && soften.edited);
    assert_eq!(edit(&driven).tool("soften"), Some(&kept));
    assert!(frame(&driven.gpu, &events) == softened);

    // Output colour profile is always on, and there is no tool `nothing`: both refused.
    let events = driven.run([
        enable("output_colour_profile", false),
        enable("nothing", true),
    ]);
    assert!(
        matches!(
            failures(&events)[..],
            [
                SessionError::Edit(EditError::AlwaysOn("output_colour_profile")),
                SessionError::Edit(EditError::UnknownTool(_)),
            ]
        ),
        "{events:?}"
    );
    let colorout = values(&events).tools[0].clone();
    assert!(colorout.always_on && colorout.enabled);
    assert!(state(&events).enabled);
    remove(&path);
}

/// `Enable` on a tool on by default (decision 115): off, it keeps its values and marks
/// and leaves its operations out of the plan, rendering as off at its defaults does,
/// not `always_on`, not `enabled`, and `edited`; on again, it renders as before; its
/// reset turns it on at its defaults, the untouched frame; off at its defaults, the
/// edit is edited, the tool not.
#[test]
fn enable_turns_a_tool_on_by_default_off_keeping_its_values_and_on_again() {
    let path = scratch("enable-on-by-default");
    let mut driven = Driven::new(&[&Sample]);
    let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
    let planned = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        let bound = edit::instances(&open.edit, OPERATIONS, &[&Sample], &open.image);
        (bound.instances.iter())
            .map(|instance| instance.operation.manifest().id)
            .collect::<Vec<_>>()
    };
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    let every = planned(&driven);
    assert!(every.contains(&"exposure"));
    let state = |events: &[Event]| values(events).tools[0].clone();
    let enable = |on| Command::Enable {
        tool: "sample".to_owned(),
        on,
    };
    let brightness = Command::SetControl {
        tool: "sample".to_owned(),
        control: "brightness".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    let events = driven.run([brightness]);
    let moved = frame(&driven.gpu, &events);
    assert!(moved != untouched);
    let kept = edit(&driven).tool("sample").cloned().unwrap();

    let events = driven.run([enable(false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let sample = state(&events);
    assert!(!sample.always_on && !sample.enabled && sample.edited);
    assert!(values(&events).edited);
    let without: Vec<&str> = (every.iter().copied())
        .filter(|id| *id != "exposure")
        .collect();
    assert_eq!(planned(&driven), without);
    let off = frame(&driven.gpu, &events);
    assert!(off != untouched && off != moved);
    let mut kept_off = kept.clone();
    kept_off.set_disabled(true);
    assert_eq!(edit(&driven).tool("sample"), Some(&kept_off));
    // Off already: nothing changes.
    driven.run([enable(false)]);
    assert_eq!(edit(&driven).tool("sample"), Some(&kept_off));

    let events = driven.run([enable(true)]);
    assert!(state(&events).enabled);
    assert_eq!(edit(&driven).tool("sample"), Some(&kept));
    assert!(frame(&driven.gpu, &events) == moved);

    // Its reset, off or on, turns it on at its defaults.
    driven.run([enable(false)]);
    let events = driven.run([Command::ResetTool {
        tool: "sample".to_owned(),
    }]);
    let sample = state(&events);
    assert!(sample.enabled && !sample.edited && !values(&events).edited);
    assert!(frame(&driven.gpu, &events) == untouched);
    assert_eq!(planned(&driven), every);

    // Off at its defaults: the edit is edited, the tool not, rendering as off with
    // values does, whatever they were.
    let events = driven.run([enable(false)]);
    let sample = state(&events);
    assert!(!sample.enabled && !sample.edited && values(&events).edited);
    assert!(frame(&driven.gpu, &events) == off);
    // Reset turns it on.
    let events = driven.run([Command::Reset]);
    assert!(state(&events).enabled && !values(&events).edited);
    assert!(frame(&driven.gpu, &events) == untouched);
    remove(&path);
}

/// `Enable` in a `Step`, applied with the step's other commands; one on an always-on
/// tool refuses the whole step.
#[test]
fn enable_in_a_step() {
    use apertrust_tools::processing::output_colour_profile::OutputColourProfile;
    use apertrust_tools::processing::soften::Soften;
    let path = scratch("enable-step");
    let mut driven = Driven::new(&[&OutputColourProfile, &Soften]);
    let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
    driven.open(&path);
    let step = |commands| Command::Step {
        source: StepSource::Assistant,
        note: None,
        commands,
    };
    let enable = |tool: &str, on| Command::Enable {
        tool: tool.to_owned(),
        on,
    };
    let amount = Command::SetControl {
        tool: "soften".to_owned(),
        control: "mix".to_owned(),
        value: ControlValue::Number(40.0),
        done: true,
    };
    let events = driven.run([step(vec![amount, enable("soften", false)])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let soften = edit(&driven).tool("soften").cloned().unwrap();
    assert!(!soften.enabled());
    assert_eq!(soften.number("mix"), Some(40.0));
    // The plan as it was: the untouched frame shown stays, nothing rendered.
    assert!(!framed(&events), "{events:?}");

    let events = driven.run([step(vec![
        enable("soften", true),
        enable("output_colour_profile", true),
    ])]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::InStep { index: 1, error }]
                if matches!(**error, SessionError::Edit(EditError::AlwaysOn("output_colour_profile")))
        ),
        "{events:?}"
    );
    assert!(!edit(&driven).tool("soften").unwrap().enabled());
    let events = driven.run([step(vec![enable("soften", true)])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(edit(&driven).tool("soften").unwrap().enabled());
    remove(&path);
}

#[test]
fn values_out_of_range_and_unknown_controls_are_refused() {
    let path = scratch("refused");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(1.0), true)]);
    let events = driven.run([
        set("brightness", ControlValue::Number(9.0), true),
        set("size", ControlValue::Number(1.0), true),
        set("method", ControlValue::Choice(2), true),
        set("contrast", ControlValue::Number(1.0), true),
        Command::Keep {
            tool: "exposure".to_owned(),
            control: "exposure".to_owned(),
            kept: true,
        },
    ]);
    let failures = failures(&events);
    assert!(
        matches!(
            failures[..],
            [
                SessionError::Edit(EditError::Control {
                    source: ControlError::OutOfRange { .. },
                    ..
                }),
                SessionError::Edit(EditError::Control {
                    source: ControlError::WrongKind { .. },
                    ..
                }),
                // An option darktable lists that the tool does not port.
                SessionError::Edit(EditError::Control {
                    source: ControlError::Unported { option: "film", .. },
                    ..
                }),
                SessionError::Edit(EditError::UnknownControl { .. }),
                SessionError::Edit(EditError::UnknownTool(_)),
            ]
        ),
        "{failures:?}"
    );
    // The values that follow keep the old one.
    let values = values(&events);
    assert_eq!(
        control(values, "sample", "brightness").value,
        ControlValue::Number(1.0)
    );
    assert_eq!(values.through, driven.engine.applied);
    remove(&path);
}

#[test]
fn a_preset_s_option_sets_its_controls_as_one_change_each_kept_and_leaves_the_rest() {
    let path = scratch("preset");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    // The synthetic raw records no exposure bias, so it cannot have the camera's look.
    let state = look(values(&opened));
    assert_eq!(state.matching.as_deref(), Some("untouched"));
    assert_eq!(state.available, ["untouched", "grainy"]);

    // Controls the look does not write: one set, one released.
    driven.run([
        set("method", ControlValue::Choice(1), false),
        set("bias", ControlValue::Number(30.0), true),
        Command::Keep {
            tool: "sample".to_owned(),
            control: "bias".to_owned(),
            kept: false,
        },
    ]);
    driven.writes();
    let events = driven.run([apply("grainy")]);
    let applied = values(&events);
    for (id, value) in [
        ("brightness", ControlValue::Number(0.0)),
        ("grain", ControlValue::Number(50.0)),
        ("size", ControlValue::Choice(2)),
    ] {
        let shown = control(applied, "sample", id);
        assert_eq!(
            (&shown.value, shown.mark),
            (&value, Some(Mark::Kept)),
            "{id}"
        );
    }
    let method = control(applied, "sample", "method");
    assert_eq!(
        (&method.value, method.mark),
        (&ControlValue::Choice(1), Some(Mark::Kept))
    );
    let bias = control(applied, "sample", "bias");
    assert_eq!(
        (&bias.value, bias.mark),
        (&ControlValue::Number(30.0), None)
    );
    assert_eq!(look(applied).matching.as_deref(), Some("grainy"));
    // One change: it renders what its bindings derive, and saves once.
    let scale = Base::new(OPERATIONS, &testing::image()).float("grain", "scale");
    let grain = [
        ("grain", "strength", Value::Float(50.0)),
        ("grain", "scale", Value::Float(2.0 * scale)),
        ("grain", "midtones_bias", Value::Float(30.0)),
    ];
    assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &["grain"], &grain));
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);

    // A control it writes, moved off the option's value, is Custom.
    let events = driven.run([set("grain", ControlValue::Number(49.0), true)]);
    assert_eq!(look(values(&events)).matching, None);
    driven.run([apply("grainy")]);
    driven.writes();
    // The option the controls already hold changes nothing, so renders and writes
    // nothing.
    let events = driven.run([apply("grainy")]);
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(driven.writes().is_empty());
    // Back to the defaults, kept: the photo as first shown.
    let events = driven.run([apply("untouched")]);
    assert!(frame(&driven.gpu, &events) == untouched);
    assert_eq!(look(values(&events)).matching.as_deref(), Some("untouched"));
    remove(&path);
}

#[test]
fn a_preset_s_option_the_photo_cannot_have_or_the_row_lacks_is_refused() {
    let path = scratch("preset-refused");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("grain", ControlValue::Number(20.0), true)]);
    driven.writes();
    let other = |tool: &str, preset: &str| Command::ApplyPreset {
        tool: tool.to_owned(),
        preset: preset.to_owned(),
        option: "grainy".to_owned(),
    };
    let events = driven.run([
        apply("camera"),
        apply("film"),
        other("sample", "tone"),
        other("exposure", "look"),
    ]);
    let failures = failures(&events);
    assert!(
        matches!(
            failures[..],
            [
                SessionError::Edit(EditError::Unavailable { option, .. }),
                // The look lists options per photo: one neither its own nor listed.
                SessionError::Edit(EditError::NotListed { option: film, .. }),
                SessionError::Edit(EditError::UnknownPreset { .. }),
                SessionError::Edit(EditError::UnknownTool(_)),
            ] if option == "camera" && film == "film"
        ),
        "{failures:?}"
    );
    // Nothing changed: no frame, no write, the values as they were.
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(driven.writes().is_empty());
    let values = values(&events);
    assert_eq!(
        control(values, "sample", "grain").value,
        ControlValue::Number(20.0)
    );
    assert_eq!(look(values).matching, None);
    remove(&path);
}

#[test]
fn a_coordinate_s_drag_writes_its_view_s_controls_as_one_change_holding_the_others() {
    let path = scratch("view");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    // Untouched, grain 0 and bias 100: their sum 100, their difference −100.
    assert_eq!(
        pair(values(&opened)),
        [(100.0, 100.0, None), (-100.0, -100.0, None)]
    );

    // The difference, the sum held at 100; then a drag of the sum, the difference held.
    driven.run([set("difference", ControlValue::Number(-40.3), false)]);
    for sum in [101.7, 103.1, 104.9] {
        let events = driven.run([set("sum", ControlValue::Number(sum), false)]);
        assert_eq!(coordinate(values(&events), "difference").value, -40.3);
    }
    assert!(driven.writes().is_empty(), "nothing saved until done");
    let events = driven.run([set("sum", ControlValue::Number(110.1), true)]);
    let shown = values(&events);
    // Grain and bias are what the tool's inverse gives the sum and the difference
    // held, each kept, as though the drag had been one step.
    let [grain, bias] = unviewed([110.1, -40.3]);
    let kept = Some(Mark::Kept);
    assert_eq!(grain_and_bias(shown), [(grain.clone(), kept), (bias, kept)]);
    assert_eq!(pair(shown), [(110.1, 100.0, kept), (-40.3, -100.0, kept)]);
    // The tool's view of them gives the difference back only to a rounding: the
    // session's hold is what keeps it exact.
    assert_ne!(viewed(&grain_and_bias(shown))[1], -40.3);
    // One change, saved once, rendering what the binding derives.
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    let ControlValue::Number(strength) = grain else {
        unreachable!()
    };
    let grain = [("grain", "strength", Value::Float(strength))];
    assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &["grain"], &grain));
    remove(&path);
}

#[test]
fn another_change_to_a_view_s_controls_drops_its_held_coordinates() {
    let path = scratch("view-dropped");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    for other in [
        set("grain", ControlValue::Number(30.0), true),
        apply("grainy"),
        reset("bias"),
    ] {
        driven.run([
            Command::Reset,
            set("difference", ControlValue::Number(-40.3), true),
        ]);
        // A change to grain or bias but through the pair: the coordinates are the
        // tool's view of the values again, ...
        let events = driven.run([other.clone()]);
        let viewed = viewed(&grain_and_bias(values(&events)));
        let shown = pair(values(&events)).map(|(value, ..)| value);
        assert_eq!(shown[..], viewed[..], "{other:?}");
        assert_ne!(shown[1], -40.3, "{other:?}");
        // ... and the next coordinate set starts from them.
        let events = driven.run([set("sum", ControlValue::Number(101.7), true)]);
        let [grain, bias] = unviewed([101.7, viewed[1]]);
        let kept = Some(Mark::Kept);
        assert_eq!(
            grain_and_bias(values(&events)),
            [(grain, kept), (bias, kept)],
            "{other:?}"
        );
    }
    // The last change saved before the folder goes.
    driven.writes();
    remove(&path);
}

#[test]
fn a_coordinate_resets_holding_the_others_and_all_back_leave_the_tool_untouched() {
    let path = scratch("view-reset");
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    // Untouched, a reset changes nothing: no frame, no file.
    let events = driven.run([reset("sum"), reset("difference")]);
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(driven.writes().is_empty());

    let moved = [
        set("difference", ControlValue::Number(-40.0), false),
        set("sum", ControlValue::Number(120.0), true),
    ];
    let kept = Some(Mark::Kept);
    driven.run(moved.clone());
    // The sum back to its default, the difference held: grain and bias written, kept.
    let events = driven.run([reset("sum")]);
    let shown = values(&events);
    assert_eq!(pair(shown), [(100.0, 100.0, kept), (-40.0, -100.0, kept)]);
    let [grain, bias] = unviewed([100.0, -40.0]);
    assert_eq!(grain_and_bias(shown), [(grain, kept), (bias, kept)]);
    // The difference back too: grain and bias are untouched again, values and marks.
    let events = driven.run([reset("difference")]);
    let edit = |driven: &Driven| driven.engine.open.as_ref().unwrap().edit.clone();
    assert_eq!(edit(&driven), Edit::default());
    assert!(frame(&driven.gpu, &events) == untouched);
    assert!(!values(&events).edited);
    assert_eq!(
        pair(values(&events)),
        [(100.0, 100.0, None), (-100.0, -100.0, None)]
    );

    // Both in one batch, then the tool's own reset: the same.
    driven.run(moved.clone());
    let events = driven.run([reset("sum"), reset("difference")]);
    assert_eq!(edit(&driven), Edit::default());
    assert!(frame(&driven.gpu, &events) == untouched);
    driven.run(moved);
    let events = driven.run([Command::ResetTool {
        tool: "sample".to_owned(),
    }]);
    assert_eq!(edit(&driven), Edit::default());
    assert_eq!(
        pair(values(&events)),
        [(100.0, 100.0, None), (-100.0, -100.0, None)]
    );
    // The last change saved before the folder goes.
    driven.writes();
    remove(&path);
}

#[test]
fn a_coordinate_outside_its_range_or_putting_a_control_outside_its_own_is_refused() {
    let path = scratch("view-refused");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    // Grain 40, bias 80.
    driven.run([
        set("difference", ControlValue::Number(-40.0), false),
        set("sum", ControlValue::Number(120.0), true),
    ]);
    driven.writes();
    let events = driven.run([
        set("sum", ControlValue::Number(250.0), true),
        set("sum", ControlValue::Bool(true), true),
        // Bias at 115 %.
        set("sum", ControlValue::Number(190.0), true),
        // The difference back to its default while the sum is off its own: bias at
        // 110 %.
        reset("difference"),
        set("ratio", ControlValue::Number(1.0), true),
    ]);
    let failures = failures(&events);
    assert!(
        matches!(
            failures[..],
            [
                SessionError::Edit(EditError::Control {
                    source: ControlError::OutOfRange { control: "sum", .. },
                    ..
                }),
                SessionError::Edit(EditError::Control {
                    source: ControlError::WrongKind { control: "sum", .. },
                    ..
                }),
                SessionError::Edit(EditError::Coordinate {
                    coordinate: "sum",
                    source: ControlError::OutOfRange {
                        control: "bias",
                        ..
                    },
                    ..
                }),
                SessionError::Edit(EditError::Coordinate {
                    coordinate: "difference",
                    source: ControlError::OutOfRange {
                        control: "bias",
                        ..
                    },
                    ..
                }),
                SessionError::Edit(EditError::UnknownControl { .. }),
            ]
        ),
        "{failures:?}"
    );
    // Nothing changed: no frame, no write, the values as they were.
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(driven.writes().is_empty());
    let kept = Some(Mark::Kept);
    let shown = values(&events);
    assert_eq!(pair(shown), [(120.0, 100.0, kept), (-40.0, -100.0, kept)]);
    let [grain, bias] = unviewed([120.0, -40.0]);
    assert_eq!(grain_and_bias(shown), [(grain, kept), (bias, kept)]);
    remove(&path);
}

#[test]
fn keeping_a_coordinate_keeps_its_view_s_controls() {
    let path = scratch("view-kept");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let keep = |control: &str, kept| Command::Keep {
        tool: "sample".to_owned(),
        control: control.to_owned(),
        kept,
    };
    let events = driven.run([keep("sum", true)]);
    let kept = Some(Mark::Kept);
    // Held at their defaults, grain 0 and bias 100.
    assert_eq!(
        grain_and_bias(values(&events)),
        [
            (ControlValue::Number(0.0), kept),
            (ControlValue::Number(100.0), kept)
        ]
    );
    assert_eq!(
        pair(values(&events)),
        [(100.0, 100.0, kept), (-100.0, -100.0, kept)]
    );
    // A mark changes no pixel, and saves.
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert_eq!(written(&driven.writes()).len(), 1);
    let events = driven.run([keep("difference", false)]);
    assert_eq!(pair(values(&events))[0].2, None);
    assert_eq!(driven.engine.open.as_ref().unwrap().edit, Edit::default());
    // Set to the value it has, a coordinate writes no value but keeps the controls,
    // as setting a control keeps it.
    driven.run([set("sum", ControlValue::Number(100.0), true)]);
    let values_of = driven
        .engine
        .open
        .as_ref()
        .unwrap()
        .edit
        .tool("sample")
        .cloned();
    let values_of = values_of.expect("the pair's controls kept");
    assert_eq!(
        (values_of.get("grain"), values_of.mark("grain")),
        (None, kept)
    );
    assert_eq!(
        (values_of.get("bias"), values_of.mark("bias")),
        (None, kept)
    );
    // One of its controls kept, the other released: the pair's mark is none.
    let events = driven.run([keep("bias", false)]);
    assert_eq!(pair(values(&events))[1].2, None);
    // The last change saved before the folder goes.
    driven.writes();
    remove(&path);
}

/// A tool whose availability rule and warning check panic, as a tool's bug may make
/// them, with an action at a line's end and a warning at its slider's (decision 107).
struct Unruly;

static UNRULY: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "unruly",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("amount").end(apertrust_tools::End::Warning("odd"))),
                Row::Line {
                    start: apertrust_tools::LineStart::None,
                    readouts: &[],
                    end: &[apertrust_tools::End::Action(apertrust_tools::ActionEnd {
                        id: "act",
                        face: apertrust_tools::Face::Text,
                        menu: &[],
                        reads: &[],
                        unported: false,
                    })],
                },
            ],
        }],
        ..BRITTLE.tool
    },
    preset_rows: &[],
    views: &[],
    ..BRITTLE
};

impl ProcessingTool for Unruly {
    fn definition(&self) -> &'static ProcessingDefinition {
        &UNRULY
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn available(&self, _: &str, _: &Controls, _: &ImageContext) -> bool {
        panic!("a bug in the rule");
    }

    fn warning(&self, _: &str, _: &Controls, _: &ImageContext) -> bool {
        panic!("a bug in the check");
    }
}

/// A tool's actions and warnings are reported with its state; where its rule panics,
/// each ported action reads available while the photo takes edits, where its check
/// panics each warning reads off, and the log says so once for the photo, though the
/// values are reported again.
#[test]
fn an_action_whose_tool_s_rule_panics_reads_available_and_is_warned_of_once() {
    let path = scratch("unruly");
    let mut driven = Driven::new(&[&Sample, &Unruly]);
    let events = driven.open(&path);
    let unruly = &values(&events).tools[1];
    let act = ActionState {
        id: "act",
        available: true,
        on: None,
    };
    assert_eq!(unruly.actions, std::slice::from_ref(&act));
    let events = driven.run([set("grain", ControlValue::Number(20.0), true)]);
    assert_eq!(values(&events).tools[1].actions, [act]);
    let off = WarningState {
        id: "odd",
        on: false,
    };
    assert_eq!(values(&events).tools[1].warnings, [off]);
    let open = driven.engine.open.as_ref().expect("the photo is open");
    assert_eq!(open.failed.actions, BTreeSet::from(["unruly"]));
    assert_eq!(open.failed.warnings, BTreeSet::from(["unruly"]));
    remove(&path);
}

/// AgX's actions are reported with its state on a photo, each by its rule, and follow
/// a `SetControl` of Reverse all: Set from above can run only while it is off.
#[test]
fn agx_s_actions_follow_reverse_all() {
    use apertrust_tools::processing::dynamic_range::DynamicRange;
    let path = scratch("agx-actions");
    let mut driven = Driven::on_agx(&[&DynamicRange]);
    let available = |values: &Values, id: &str| -> bool {
        let found = (values.tools[0].actions.iter()).find(|action| action.id == id);
        found.unwrap_or_else(|| panic!("{id}")).available
    };
    let events = driven.open(&path);
    // On the photo, each action ported can run, Set from above among them.
    for end in DynamicRange.definition().action_ends() {
        let (id, unported) = (end.id, end.unported);
        assert_eq!(available(values(&events), id), !unported, "{id}");
    }
    let reverse = |on| Command::SetControl {
        tool: "dynamic_range".to_owned(),
        control: "agx_reverse_all".to_owned(),
        value: ControlValue::Bool(on),
        done: true,
    };
    let events = driven.run([reverse(true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!available(values(&events), "agx_copy_from_before"));
    let events = driven.run([reverse(false)]);
    assert!(available(values(&events), "agx_copy_from_before"));
    // The toe's and the shoulder's warnings, off at the defaults, on as Contrast falls.
    let warned = |values: &Values| -> Vec<(&'static str, bool)> {
        (values.tools[0].warnings.iter())
            .map(|warning| (warning.id, warning.on))
            .collect()
    };
    assert_eq!(
        warned(values(&events)),
        [
            ("agx_highlight_roll_off", false),
            ("agx_shadow_roll_off", false)
        ]
    );
    let events = driven.run([Command::SetControl {
        tool: "dynamic_range".to_owned(),
        control: "agx_contrast".to_owned(),
        value: ControlValue::Number(0.5),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut contrast = DynamicRange.definition().defaults();
    contrast.set("agx_contrast", ControlValue::Number(0.5));
    let image = &driven.engine.open.as_ref().unwrap().image;
    let expected: Vec<(&str, bool)> = ["agx_highlight_roll_off", "agx_shadow_roll_off"]
        .map(|id| (id, DynamicRange.warning(id, &contrast, image)))
        .to_vec();
    assert_eq!(warned(values(&events)), expected);
    assert!(expected.iter().any(|(_, on)| *on));
    remove(&path);
}

/// A preset row whose options panic, and a lossless view whose coordinates do, as a
/// tool's bug may make them.
struct Brittle;

static BRITTLE: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "brittle",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Preset {
                    preset: "look",
                    style: ChoiceStyle::List,
                    end: &[],
                },
                Row::Slider(Slider::new("amount")),
                Row::Slider(Slider::new("percent")),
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
    preset_rows: &[PresetRow {
        id: "look",
        options: &["full"],
        controls: &["amount"],
        pickers: &[],
        follows: false,
        typed: &[],
        custom: false,
        listed: false,
        layout: apertrust_tools::PresetLayout::PLAIN,
    }],
    views: &[View {
        id: "scaled",
        controls: &["amount"],
        coordinates: &[Coordinate {
            id: "percent",
            min: 0.0,
            max: 100.0,
            step: 1.0,
            unit: None,
        }],
    }],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for Brittle {
    fn definition(&self) -> &'static ProcessingDefinition {
        &BRITTLE
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn preset(&self, _: &str, _: &str, _: &ImageContext) -> Option<Controls> {
        panic!("a bug in the look");
    }

    fn view(&self, _: &str, _: &Controls, _: &ImageContext) -> Option<Vec<f32>> {
        panic!("a bug in the view");
    }
}

#[test]
fn a_preset_row_whose_tool_panics_reads_custom_and_refuses_its_options() {
    let path = scratch("brittle");
    let mut driven = Driven::new(&[&Sample, &Brittle]);
    let events = driven.open(&path);
    let brittle = &values(&events).tools[1];
    let state = PresetState {
        preset: "look",
        matching: None,
        available: Vec::new(),
        listed: Vec::new(),
        custom: None,
        heading: None,
        listed_unavailable: Vec::new(),
    };
    assert_eq!(brittle.presets, [state]);
    let events = driven.run([
        Command::ApplyPreset {
            tool: "brittle".to_owned(),
            preset: "look".to_owned(),
            option: "full".to_owned(),
        },
        set("grain", ControlValue::Number(20.0), true),
    ]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::PresetFailed {
                tool: "brittle",
                preset: "look",
                option,
                message,
            })] if option == "full" && message == "a bug in the look"
        ),
        "{events:?}"
    );
    // The photo stays open, and the rest of the edit renders.
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    // Warned of once for the photo, though the values were reported twice.
    let open = driven.engine.open.as_ref().expect("the photo is open");
    assert_eq!(open.failed.presets, BTreeSet::from(["brittle"]));
    remove(&path);
}

#[test]
fn a_view_whose_tool_panics_is_left_out_and_refuses_its_coordinates() {
    let path = scratch("brittle-view");
    let mut driven = Driven::new(&[&Sample, &Brittle]);
    let events = driven.open(&path);
    let tools = &values(&events).tools;
    assert!(tools[1].views.is_empty());
    assert_eq!(tools[0].views.len(), 2, "Sample's pair still shows");
    let events = driven.run([
        Command::SetControl {
            tool: "brittle".to_owned(),
            control: "percent".to_owned(),
            value: ControlValue::Number(50.0),
            done: true,
        },
        set("grain", ControlValue::Number(20.0), true),
    ]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::ViewFailed {
                tool: "brittle",
                view: "scaled",
                message,
            })] if message == "a bug in the view"
        ),
        "{events:?}"
    );
    // The photo stays open, the rest of the edit renders, and the warning came once.
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    let open = driven.engine.open.as_ref().expect("the photo is open");
    assert_eq!(open.failed.views, BTreeSet::from(["brittle"]));
    // The last change saved before the folder goes.
    driven.writes();
    remove(&path);
}

/// Colour calibration's Adaptation tab (decision 27): choosing daylight writes the light it
/// describes into `x` and `y`, kept, in the same change, rendered and saved once, and
/// hue and chroma follow; the temperature it reads is the stored one.
#[test]
fn a_control_s_follow_writes_are_one_change_with_it() {
    use apertrust_color::illuminants::{self, Illuminant};
    use apertrust_tools::processing::colour_calibration::ColourCalibration;
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let path = scratch("follow");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&WhiteBalance, &ColourCalibration]);
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    let shown = |values: &Values, id: &str| {
        let state = control(values, "colour_calibration", id);
        (state.value.clone(), state.mark)
    };
    let number = |values: &Values, id: &str| match shown(values, id).0 {
        ControlValue::Number(value) => value,
        other => panic!("{id}: {other:?}"),
    };
    let temperature = number(values(&opened), "temperature");
    let events = driven.run([Command::SetControl {
        tool: "colour_calibration".to_owned(),
        control: "light".to_owned(),
        value: ControlValue::Choice(2),
        done: true,
    }]);
    let daylight = values(&events);
    let [x, y] = illuminants::illuminant_to_xy(Illuminant::D, temperature, 2, 4, None).unwrap();
    assert_eq!(
        shown(daylight, "x"),
        (ControlValue::Number(x), Some(Mark::Kept))
    );
    assert_eq!(
        shown(daylight, "y"),
        (ControlValue::Number(y), Some(Mark::Kept))
    );
    // Daylight reads the temperature, which it leaves as it was.
    assert_eq!(shown(daylight, "temperature").1, None);
    assert_eq!(number(daylight, "temperature"), temperature);
    // Hue and chroma, a view of x and y, follow.
    let state = daylight
        .tools
        .iter()
        .find(|t| t.tool == "colour_calibration");
    let views = &state.unwrap().views;
    let viewed = ColourCalibration.view(
        "hue_chroma",
        &{
            let mut values = ColourCalibration.defaults(&testing::image());
            values.set("x", ControlValue::Number(x));
            values.set("y", ControlValue::Number(y));
            values
        },
        &testing::image(),
    );
    let reported: Vec<f32> = views.iter().map(|c| c.value).collect();
    assert_eq!(Some(reported), viewed);
    // One change: one frame, the photo's daylight, and one write.
    assert!(frame(&driven.gpu, &events) != untouched);
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    // As shot in camera forces CAT16: the adaptation is reported unavailable while it is
    // chosen (decision 30), and available again once it is left.
    assert!(control(daylight, "colour_calibration", "method").available);
    let choose = |option| Command::SetControl {
        tool: "colour_calibration".to_owned(),
        control: "light".to_owned(),
        value: ControlValue::Choice(option),
        done: true,
    };
    let events = driven.run([choose(8)]);
    assert!(!control(values(&events), "colour_calibration", "method").available);
    let events = driven.run([choose(7)]);
    assert!(control(values(&events), "colour_calibration", "method").available);
    driven.writes();
    remove(&path);
}

/// Rotate and perspective's failed crop fit (decision 126): the change that falls back to
/// Automatic cropping off tells one notice, the tool's "Automatic cropping failed.", after
/// that command's own events and with the change made; a change after it, the crop mode
/// off, fits nothing and tells none, and choosing Largest area where the fit fails tells
/// it again, as darktable logs each failed fit.
#[test]
fn a_failed_crop_fit_tells_one_notice() {
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    let path = scratch("crop-fit-failed");
    let mut driven = Driven::new(&[&RotateAndPerspective]);
    driven.open(&path);
    let set = |control: &str, value| Command::SetControl {
        tool: "rotate_and_perspective".to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    let notices = |events: &[Event]| -> Vec<String> {
        (events.iter())
            .filter_map(|event| match event {
                Event::Notice { message } => Some(message.id.clone()),
                _ => None,
            })
            .collect()
    };
    let failed = ["tool-rotate_and_perspective-control-automatic_cropping-fallback"];
    let events = driven.run([
        set("lens_shift_horizontal", ControlValue::Number(2.0)),
        set("shear", ControlValue::Number(-0.5)),
    ]);
    assert_eq!(notices(&events), failed, "{events:?}");
    let off = control(
        values(&events),
        "rotate_and_perspective",
        "automatic_cropping",
    );
    assert_eq!(off.value, ControlValue::Choice(0));
    // Before the turn's facts, after the command's own events.
    let told = events
        .iter()
        .position(|e| matches!(e, Event::Notice { .. }));
    let valued = events.iter().position(|e| matches!(e, Event::Values(_)));
    assert!(told < valued, "{events:?}");
    let events = driven.run([set("rotation", ControlValue::Number(45.0))]);
    assert!(notices(&events).is_empty(), "{events:?}");
    let events = driven.run([set("automatic_cropping", ControlValue::Choice(1))]);
    assert_eq!(notices(&events), failed, "{events:?}");
    driven.writes();
    remove(&path);
}

/// Colour calibration's From White balance follows White balance (decision 27): choosing
/// it writes the light of what White balance applies, as darktable's `gui_changed` reads
/// it (`dt_dev_get_gui_wb`, `_illuminant_xy_from_wb_or_D50`), so after a White balance
/// move it writes another light, the one the render resolves.
#[test]
fn from_white_balance_writes_the_light_white_balance_applies() {
    use apertrust_operations::channelmixerrgb;
    let path = scratch("follow-white-balance");
    let mut driven = Driven::new(DEFAULTS);
    driven.open(&path);
    let set = |tool: &str, control: &str, value| Command::SetControl {
        tool: tool.to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    // Custom, then From White balance: the light it writes, and the one the render's
    // plan resolves from what White balance applied.
    let chosen = |driven: &mut Driven| {
        let illuminant = |option| set("colour_calibration", "light", ControlValue::Choice(option));
        let events = driven.run([illuminant(7), illuminant(9)]);
        let number = |id| match control(values(&events), "colour_calibration", id).value {
            ControlValue::Number(value) => value,
            ref other => panic!("{id}: {other:?}"),
        };
        let written = [number("x"), number("y")];
        let open = driven.engine.open.as_ref().expect("a photo open");
        let plan = open.viewport.pipeline.as_ref().expect("a pipeline").plan();
        let rendered = channelmixerrgb::camera_white(&plan.image)
            .and_then(|camera| camera.white_balance_xy())
            .expect("a light");
        (written, rendered)
    };
    let (before, rendered) = chosen(&mut driven);
    assert_eq!(before, rendered);
    driven.run([set("white_balance", "red", ControlValue::Number(2.6))]);
    let (after, rendered) = chosen(&mut driven);
    assert_eq!(after, rendered);
    assert!(after != before, "{after:?}");
    driven.writes();
    remove(&path);
}

/// Colour calibration adapting from a light of its own hands White balance's light over
/// (decision 27, darktable 5.8's `dt_dev_cat_overrides_wb`): the session finds it in the
/// edit's instances and reports White balance's Light as From Colour calibration, its
/// coefficients, Temperature, Tint and picker unavailable with the reason, and its camera
/// presets as ones it cannot apply; From White balance there hands it back.
#[test]
fn colour_calibration_s_own_light_hands_white_balance_s_light_over() {
    let path = scratch("handed-over");
    let mut driven = Driven::new(DEFAULTS);
    let opened = driven.open(&path);
    let light = |option| Command::SetControl {
        tool: "colour_calibration".to_owned(),
        control: "light".to_owned(),
        value: ControlValue::Choice(option),
        done: true,
    };
    let white_balance = |values: &Values| {
        (values.tools.iter())
            .find(|tool| tool.tool == "white_balance")
            .cloned()
            .expect("White balance")
    };
    let handed = |state: &ToolState| {
        let row = (state.presets.iter()).find(|row| row.preset == "light_presets");
        let matching = row.and_then(|row| row.matching.as_deref());
        let red = state.controls.iter().find(|c| c.control == "red").unwrap();
        let spot = state.actions.iter().find(|a| a.id == "spot").unwrap();
        let reasons: Vec<(&str, &str)> = (state.unavailable.iter())
            .map(|reason| (reason.id, reason.why))
            .collect();
        (
            matching == Some("from_colour_calibration"),
            red.available,
            spot.available,
            reasons,
        )
    };
    let (from, red, spot, reasons) = handed(&white_balance(values(&opened)));
    assert!(!from && red && spot, "{reasons:?}");
    // Daylight, a light of its own.
    let events = driven.run([light(2)]);
    let (from, red, spot, reasons) = handed(&white_balance(values(&events)));
    assert!(from && !red && !spot);
    for id in ["temperature", "tint", "red", "green", "blue", "spot"] {
        assert!(reasons.contains(&(id, "handed_over")), "{id}: {reasons:?}");
    }
    // From White balance hands it back.
    let events = driven.run([light(9)]);
    let (from, red, spot, reasons) = handed(&white_balance(values(&events)));
    assert!(!from && red && spot && reasons.is_empty(), "{reasons:?}");
    driven.writes();
    remove(&path);
}

/// The doubled state's warnings (decision 27): with Prepare for Colour calibration
/// unchecked, White balance applied twice while Colour calibration adapts from a light of
/// its own, on both tools' warning lines, and not prepared for Colour calibration while it
/// follows White balance, on White balance's alone; checking it, as Fix does, ends either.
#[test]
fn prepare_unchecked_warns_white_balance_applied_twice_or_not_prepared() {
    let path = scratch("doubled");
    let mut driven = Driven::new(DEFAULTS);
    driven.open(&path);
    let set = |tool: &str, control: &str, value| Command::SetControl {
        tool: tool.to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    let light = |option| set("colour_calibration", "light", ControlValue::Choice(option));
    let prepare = |on| {
        set(
            "white_balance",
            "prepare_for_colour_calibration",
            ControlValue::Bool(on),
        )
    };
    // Each tool's warnings on, by tool.
    let on = |events: &[Event]| {
        let mut on: Vec<(&str, &str)> = Vec::new();
        for tool in &values(events).tools {
            let warned = tool.warnings.iter().filter(|warning| warning.on);
            on.extend(warned.map(|warning| (tool.tool, warning.id)));
        }
        on
    };
    // Daylight, a light of its own, then Prepare unchecked.
    driven.run([light(2)]);
    let events = driven.run([prepare(false)]);
    assert_eq!(
        on(&events),
        [
            ("white_balance", "white_balance_applied_twice"),
            ("colour_calibration", "white_balance_applied_twice"),
        ]
    );
    let events = driven.run([prepare(true)]);
    assert!(on(&events).is_empty(), "{:?}", on(&events));
    // From White balance, Prepare unchecked.
    driven.run([light(9)]);
    let events = driven.run([prepare(false)]);
    assert_eq!(
        on(&events),
        [("white_balance", "not_prepared_for_colour_calibration")]
    );
    let events = driven.run([prepare(true)]);
    assert!(on(&events).is_empty(), "{:?}", on(&events));
    driven.writes();
    remove(&path);
}

/// `SetControls` on `sample`, each of `values` by its id.
fn set_together(values: &[(&str, ControlValue)]) -> Command {
    Command::SetControls {
        tool: "sample".to_owned(),
        values: (values.iter())
            .map(|(control, value)| ((*control).to_owned(), value.clone()))
            .collect(),
    }
}

/// `SetControls`: several controls as one change and one step, each kept, with their
/// follow writes, a control the change set keeping its own value against them.
#[test]
fn several_controls_set_together_are_one_step_each_kept() {
    use apertrust_tools::testing::{Follow, Following};
    let path = scratch("set-controls");
    let mut driven = Driven::new(&[&Following(Follow::Size)]);
    let opened = driven.open(&path);
    let steps = history(&opened).steps.len();
    driven.writes();
    let state = |events: &[Event], id: &str| {
        let found = control(values(events), "sample", id);
        (found.value.clone(), found.mark)
    };
    // A grain of 60 % writes size coarse, with the bias set beside it.
    let events = driven.run([set_together(&[
        ("grain", ControlValue::Number(60.0)),
        ("bias", ControlValue::Number(40.0)),
    ])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        state(&events, "grain"),
        (ControlValue::Number(60.0), Some(Mark::Kept))
    );
    assert_eq!(
        state(&events, "bias"),
        (ControlValue::Number(40.0), Some(Mark::Kept))
    );
    assert_eq!(
        state(&events, "size"),
        (ControlValue::Choice(2), Some(Mark::Kept)),
        "grain's follow write"
    );
    assert_eq!(history(&events).steps.len(), steps + 1, "one step");
    assert_eq!(
        written(&driven.writes()),
        [(sidecar::path_for(&path).as_path(), true)],
        "a completed change, saved"
    );
    // A grain of 30 % writes size fine, where the change sets medium: medium stands.
    let events = driven.run([set_together(&[
        ("size", ControlValue::Choice(1)),
        ("grain", ControlValue::Number(30.0)),
    ])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(state(&events, "grain").0, ControlValue::Number(30.0));
    assert_eq!(state(&events, "size").0, ControlValue::Choice(1));
    remove(&path);
}

/// `SetControls`' follow writes read every value the change sets: a grain of 60 % set with
/// a bias of 40 % is above the bias, so size is coarse, where a follow pass run after grain
/// alone would read the bias of 100 % before it and leave size fine.
#[test]
fn several_controls_set_together_follow_their_values_together() {
    use apertrust_tools::testing::{Follow, Following};
    let path = scratch("set-controls-together");
    let mut driven = Driven::new(&[&Following(Follow::AboveBias)]);
    driven.open(&path);
    let events = driven.run([set_together(&[
        ("grain", ControlValue::Number(60.0)),
        ("bias", ControlValue::Number(40.0)),
    ])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let size = control(values(&events), "sample", "size").value.clone();
    assert_eq!(size, ControlValue::Choice(2), "coarse");
    remove(&path);
}

/// `SetControls` checks each number against the range the values give once all are
/// written, so a coarseness the bias set with it allows is taken where alone it is
/// refused; a value out of that range, or a control the tool lacks, refuses the whole.
#[test]
fn several_controls_set_together_take_the_ranges_they_give_together() {
    let path = scratch("set-controls-ranges");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("bias", ControlValue::Number(20.0), true)]);
    let number = |events: &[Event], id: &str| control(values(events), "sample", id).value.clone();
    // Alone, coarseness 150 % is past the 120 % a bias of 20 % allows.
    let events = driven.run([set("coarseness", ControlValue::Number(150.0), true)]);
    assert_eq!(failures(&events).len(), 1, "{events:?}");
    let events = driven.run([set_together(&[
        ("coarseness", ControlValue::Number(150.0)),
        ("bias", ControlValue::Number(60.0)),
    ])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(number(&events, "coarseness"), ControlValue::Number(150.0));
    assert_eq!(number(&events, "bias"), ControlValue::Number(60.0));
    for refused in [
        set_together(&[
            ("bias", ControlValue::Number(10.0)),
            ("coarseness", ControlValue::Number(190.0)),
        ]),
        set_together(&[
            ("bias", ControlValue::Number(10.0)),
            ("contrast", ControlValue::Number(1.0)),
        ]),
    ] {
        let events = driven.run([refused]);
        assert_eq!(failures(&events).len(), 1, "{events:?}");
        assert_eq!(number(&events, "bias"), ControlValue::Number(60.0));
        assert_eq!(number(&events, "coarseness"), ControlValue::Number(150.0));
    }
    remove(&path);
}

/// Crop's Aspect option, a typed ratio and its flip are each one change and one step, on
/// the photo's own stage: the option's terms and the frame its follow writes hold at
/// them, the typed terms the same, and the flip's term with every margin, which the
/// follow writes after it leave as they are.
#[test]
fn crop_s_option_typed_ratio_and_flip_are_each_one_step() {
    use apertrust_tools::processing::crop::{ASPECT, Crop, FLIP};
    use apertrust_tools::{Controls, PublishedValues};
    let path = scratch("crop-steps");
    let mut driven = Driven::new(&[&Crop]);
    let opened = driven.open(&path);
    let mut steps = history(&opened).steps.len();
    let mut one_step = |events: &[Event], what: &str| {
        assert!(failures(events).is_empty(), "{what}: {events:?}");
        assert_eq!(history(events).steps.len(), steps + 1, "{what}");
        steps += 1;
    };
    let option = Command::ApplyPreset {
        tool: "crop".to_owned(),
        preset: ASPECT.to_owned(),
        option: "ratio_16_9".to_owned(),
    };
    let events = driven.run([option]);
    one_step(&events, "16:9");
    let typed = Crop
        .typed(ASPECT, "7:5", &ImageContext::full(1, 1))
        .unwrap();
    let typed = Command::SetControls {
        tool: "crop".to_owned(),
        values: (typed.iter())
            .map(|(control, value)| (control.to_owned(), value.clone()))
            .collect(),
    };
    let events = driven.run([typed]);
    one_step(&events, "7:5");
    let crop = values(&events).tools[0].clone();
    let mut shown = Controls::new();
    for control in &crop.controls {
        shown.set(control.control, control.value.clone());
    }
    let [width, height] = crop.stage.expect("crop reads its stage");
    let image = ImageContext {
        stage: crop.stage,
        ..ImageContext::full(width, height)
    };
    let flip = Crop.action(FLIP, &shown, &PublishedValues::new(), &image);
    let flip = Command::SetControls {
        tool: "crop".to_owned(),
        values: (flip.expect("available at 7:5").iter())
            .map(|(control, value)| (control.to_owned(), value.clone()))
            .collect(),
    };
    let events = driven.run([flip]);
    one_step(&events, "the flip");
    let ratio_d = control(values(&events), "crop", "aspect_first_term")
        .value
        .clone();
    assert_eq!(ratio_d, ControlValue::Number(-7.0));
    remove(&path);
}
