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

//! Gestures and their cancel, and white balance's memory of the coefficients it wrote.

use super::*;

/// `testing::image`'s photo with no colour matrix, as a camera darktable lacks one for.
fn synthetic_without_a_matrix(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    let (mut metadata, mosaic) = synthetic(path)?;
    if let Some(camera) = metadata.image.camera.as_mut() {
        camera.xyz_to_camera = None;
    }
    Ok((metadata, mosaic))
}

/// White balance (decision 27): the photo carries its image context; a coefficient set
/// writes user modified, kept, in the same change, as darktable's `gui_changed`; a
/// Settings option writes its values as they are, with no follow writes, as
/// `_preset_tune_callback`; and temperature and tint are unavailable on a camera with no
/// colour matrix, where Colour calibration's default light hands White balance's over.
#[test]
fn a_white_balance_coefficient_writes_user_modified_and_a_setting_writes_none() {
    use apertrust_tools::processing::white_balance::{self, WhiteBalance};
    let path = scratch("white-balance");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&WhiteBalance]);
    let opened = driven.open(&path);
    assert!(
        matches!(opened.first(), Some(Event::Opened(photo)) if *photo.image == testing::image())
    );
    let settings = |values: &Values| {
        let tool = &values.tools[0];
        let row = tool.presets.iter().find(|p| p.preset == "light_presets");
        // White balance's matches are its own options, `SETTINGS`'.
        let matching = row.unwrap().matching.as_deref();
        (
            matching.and_then(|m| white_balance::SETTINGS.iter().copied().find(|o| *o == m)),
            control(values, "white_balance", "light").value.clone(),
            control(values, "white_balance", "light").mark,
        )
    };
    let preset = |option| {
        let index = white_balance::SETTINGS.iter().position(|o| *o == option);
        ControlValue::Choice(index.unwrap() as u32)
    };
    assert_eq!(
        settings(values(&opened)),
        (Some("as_shot"), preset("as_shot"), None)
    );
    let views = &values(&opened).tools[0].views;
    assert!(
        views.len() == 2 && views.iter().all(|c| c.available),
        "{views:?}"
    );

    let events = driven.run([Command::SetControl {
        tool: "white_balance".to_owned(),
        control: "red".to_owned(),
        value: ControlValue::Number(2.5),
        done: true,
    }]);
    assert_eq!(
        settings(values(&events)),
        (Some("custom"), preset("custom"), Some(Mark::Kept))
    );
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);

    // Camera reference writes the camera's D65 coefficients, which a follow write
    // would have turned into user modified.
    let events = driven.run([Command::ApplyPreset {
        tool: "white_balance".to_owned(),
        preset: "light_presets".to_owned(),
        option: "calibration_reference".to_owned(),
    }]);
    assert_eq!(
        settings(values(&events)),
        (
            Some("calibration_reference"),
            preset("calibration_reference"),
            Some(Mark::Kept)
        )
    );
    driven.writes();
    remove(&path);

    let path = scratch("white-balance-no-matrix");
    driven.engine.load = loading(synthetic_without_a_matrix);
    let opened = driven.open(&path);
    let values = values(&opened);
    // Colour calibration's defaults there adapt from a light of their own, darktable's
    // custom light, From White balance being listed only with a matrix: White balance is
    // handed over, as darktable 5.8 locks it, its Light as shot still.
    let row = (values.tools[0].presets.iter()).find(|p| p.preset == "light_presets");
    let matching = row.and_then(|row| row.matching.as_deref());
    assert_eq!(matching, Some("from_colour_calibration"));
    assert_eq!(settings(values), (None, preset("as_shot"), None));
    let views = &values.tools[0].views;
    assert!(
        views.len() == 2 && views.iter().all(|c| !c.available),
        "{views:?}"
    );
    assert!(!control(values, "white_balance", "red").available);
    driven.writes();
    remove(&path);
}

/// White balance's user modified writes back the coefficients the session remembers
/// for the photo, darktable's `mod_coeff` (decision 27): a move's, past another option;
/// the photo's as it opens with user-modified coefficients; and after Undo past a move,
/// the coefficients the redraw reads, as darktable's `gui_update` sets the memory once
/// it is set.
#[test]
fn white_balance_s_user_modified_writes_back_the_coefficients_the_session_remembers() {
    use apertrust_tools::processing::white_balance::{SETTINGS, WhiteBalance};
    let path = scratch("white-balance-user");
    let mut driven = Driven::new(&[&WhiteBalance]);
    let opened = driven.open(&path);
    let as_shot =
        ["red", "blue"].map(|id| control(values(&opened), "white_balance", id).value.clone());
    let user = ControlValue::Choice(SETTINGS.iter().position(|o| *o == "custom").unwrap() as u32);
    let settings = |values: &Values| {
        let row = values.tools[0]
            .presets
            .iter()
            .find(|p| p.preset == "light_presets");
        row.unwrap().clone()
    };
    assert!(settings(values(&opened)).available.contains(&"custom"));
    let set = |id: &str, value: f32| Command::SetControl {
        tool: "white_balance".to_owned(),
        control: id.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    };
    let apply = |option: &str| Command::ApplyPreset {
        tool: "white_balance".to_owned(),
        preset: "light_presets".to_owned(),
        option: option.to_owned(),
    };
    let coefficients = |events: &[Event]| {
        ["red", "blue"].map(|id| control(values(events), "white_balance", id).value.clone())
    };
    let number = ControlValue::Number;

    // A move, then as shot, then user modified: the move's coefficients back.
    driven.run([set("red", 2.5)]);
    driven.run([apply("as_shot")]);
    let events = driven.run([apply("custom")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);
    assert_eq!(
        control(values(&events), "white_balance", "light").value,
        user
    );
    assert_eq!(
        settings(values(&events)).matching.as_deref(),
        Some("custom")
    );

    // Reopened with those coefficients, user modified gives them, the photo's own.
    driven.open(&scratch("white-balance-user-other"));
    driven.writes();
    driven.open(&path);
    driven.run([apply("as_shot")]);
    let events = driven.run([apply("custom")]);
    assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);

    // Undo past a move: the redraw sets the memory to what the edit holds then.
    driven.run([set("blue", 2.0)]);
    let undone = driven.run([Command::Undo]);
    assert_eq!(coefficients(&undone), [number(2.5), as_shot[1].clone()]);
    driven.run([apply("as_shot")]);
    let events = driven.run([apply("custom")]);
    assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);

    // A refused `Step` and a cancelled gesture leave the memory as it was.
    let refused = driven.run([Command::Step {
        source: crate::history::StepSource::You,
        note: None,
        commands: vec![set("red", 3.0), set("nothing", 1.0)],
    }]);
    assert_eq!(failures(&refused).len(), 1, "{refused:?}");
    driven.run([Command::SetControl {
        tool: "white_balance".to_owned(),
        control: "red".to_owned(),
        value: number(4.0),
        done: false,
    }]);
    driven.run([Command::CancelGesture {
        tool: "white_balance".to_owned(),
    }]);
    driven.run([apply("as_shot")]);
    let events = driven.run([apply("custom")]);
    assert_eq!(coefficients(&events), [number(2.5), as_shot[1].clone()]);
    driven.writes();
    remove(&path);
}

/// Undo and Redo keep White balance's memory once set, as master's `gui_update` refills it
/// only where the label reads user modified or it is not set yet (decision 27): Temperature
/// to 3000 K, As shot, Undo, Redo, then user modified gives back the 3000 K coefficients.
#[test]
fn undo_and_redo_keep_white_balance_s_user_modified_coefficients() {
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let path = scratch("white-balance-user-undo-redo");
    let mut driven = Driven::new(&[&WhiteBalance]);
    driven.open(&path);
    let coefficients = |events: &[Event]| {
        ["red", "green", "blue"]
            .map(|id| control(values(events), "white_balance", id).value.clone())
    };
    let apply = |option: &str| Command::ApplyPreset {
        tool: "white_balance".to_owned(),
        preset: "light_presets".to_owned(),
        option: option.to_owned(),
    };
    let warm = driven.run([Command::SetControl {
        tool: "white_balance".to_owned(),
        control: "temperature".to_owned(),
        value: ControlValue::Number(3000.0),
        done: true,
    }]);
    assert!(failures(&warm).is_empty(), "{warm:?}");
    let as_shot = driven.run([apply("as_shot")]);
    assert_ne!(coefficients(&as_shot), coefficients(&warm));
    driven.run([Command::Undo]);
    let redone = driven.run([Command::Redo]);
    assert_eq!(coefficients(&redone), coefficients(&as_shot));
    let events = driven.run([apply("custom")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(coefficients(&events), coefficients(&warm));
    driven.writes();
    remove(&path);
}

/// darktable's reset of White balance runs its `gui_reset`, which forgets the memory, then
/// `gui_update`, which fills it from the defaults the reset leaves; a reset of the edit is
/// read as history is, darktable's `gui_update` alone, which keeps a memory set: user
/// modified then writes back the as-shot coefficients after the first and the move's
/// after the second.
#[test]
fn a_reset_of_white_balance_forgets_its_memory_and_one_of_the_edit_keeps_it() {
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let path = scratch("white-balance-user-reset");
    let mut driven = Driven::new(&[&WhiteBalance]);
    let opened = driven.open(&path);
    let red = |events: &[Event]| {
        control(values(events), "white_balance", "red")
            .value
            .clone()
    };
    let as_shot = red(&opened);
    let user = || Command::ApplyPreset {
        tool: "white_balance".to_owned(),
        preset: "light_presets".to_owned(),
        option: "custom".to_owned(),
    };
    let moved = ControlValue::Number(2.5);
    let resets = [
        (
            Command::ResetTool {
                tool: "white_balance".to_owned(),
            },
            &as_shot,
        ),
        (Command::Reset, &moved),
    ];
    for (reset, recalled) in resets {
        driven.run([Command::SetControl {
            tool: "white_balance".to_owned(),
            control: "red".to_owned(),
            value: moved.clone(),
            done: true,
        }]);
        let events = driven.run([reset.clone()]);
        assert_eq!(red(&events), as_shot, "{reset:?}");
        let events = driven.run([user()]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(&red(&events), recalled, "{reset:?}");
    }
    driven.writes();
    remove(&path);
}

/// A newer file taken in during a gesture on White balance rebases the edit the cancel
/// puts back, and the memory it puts back with it follows that edit, redrawn: blue
/// moved, so the memory is set; another program's red of 2.5 found by an Exposure
/// change's write and taken in during a drag of red; the drag cancelled, then user
/// modified gives the 2.5 the restored edit holds.
#[test]
fn a_cancel_after_a_take_in_puts_back_the_memory_of_the_rebased_edit() {
    use apertrust_tools::processing::exposure::Exposure;
    use apertrust_tools::processing::white_balance::WhiteBalance;

    use crate::history::{Change, StepSource};
    const TOOLS: &[&dyn ProcessingTool] = &[&WhiteBalance, &Exposure];
    let path = scratch("white-balance-user-cancel-newer");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(TOOLS);
    driven.open(&path);
    // A first change, so the file holds the history the newer one extends.
    let blue = |value: f32| Command::SetControl {
        tool: "white_balance".to_owned(),
        control: "blue".to_owned(),
        value: ControlValue::Number(value),
        done: true,
    };
    driven.run([blue(1.6)]);
    driven.writes();

    // Another program's step a minute on: red at 2.5.
    let open = driven.engine.open.as_ref().unwrap();
    let mut theirs = open.history.log().clone();
    let mut clocks = open.history.clocks().to_vec();
    let last = theirs.steps().last().unwrap().clock.when;
    let clock = Clock::at(last + 60_000, None, "00000000".parse().unwrap());
    let fold = theirs.fold();
    let mut newer = fold.clone();
    let red = ControlValue::Number(2.5);
    let image = testing::image();
    (newer.set_control(
        &WhiteBalance,
        "red",
        red.clone(),
        &image,
        &Base::new(OPERATIONS, &image),
    ))
    .unwrap();
    let changes = Change::between(&fold, &newer, &[]);
    theirs.add_change(changes, StepSource::You, None, None, clock);
    clocks.push(clock);
    let file = sidecar::Edits::new("");
    let tools = (OPERATIONS, TOOLS);
    sidecar::write_log(&sidecar, &file, &theirs, &clocks, tools, "cli").unwrap();

    // A change of Exposure, whose write finds that file, then a drag of red begun
    // before the file is taken in.
    driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(0.5),
        done: true,
    }]);
    driven.run([Command::SetControl {
        tool: "white_balance".to_owned(),
        control: "red".to_owned(),
        value: ControlValue::Number(3.0),
        done: false,
    }]);
    driven.writes();
    let taken = driven.engine.newer_file(false);
    assert!(failures(&taken).is_empty(), "{taken:?}");
    assert!(driven.engine.open.as_ref().unwrap().gesture.is_some());

    // The drag cancelled: the newer red, and user modified gives it back.
    let events = driven.run([Command::CancelGesture {
        tool: "white_balance".to_owned(),
    }]);
    assert_eq!(control(values(&events), "white_balance", "red").value, red);
    let apply = |option: &str| Command::ApplyPreset {
        tool: "white_balance".to_owned(),
        preset: "light_presets".to_owned(),
        option: option.to_owned(),
    };
    driven.run([apply("as_shot")]);
    let events = driven.run([apply("custom")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(control(values(&events), "white_balance", "red").value, red);
    driven.writes();
    remove(&path);
}

#[test]
fn a_follow_write_its_tool_gets_wrong_refuses_the_change() {
    use apertrust_tools::testing::{Follow, Following};
    let path = scratch("follow-wrong");
    let mut driven = Driven::new(&[&Following(Follow::OutOfRange)]);
    driven.open(&path);
    driven.writes();
    let events = driven.run([set("grain", ControlValue::Number(60.0), true)]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::FollowFailed {
                tool: "sample",
                control: "grain",
                ..
            })]
        ),
        "{events:?}"
    );
    // Nothing changed: no frame, no write, the grain as it was.
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert!(driven.writes().is_empty());
    let grain = control(values(&events), "sample", "grain");
    assert_eq!(
        (&grain.value, grain.mark),
        (&ControlValue::Number(0.0), None)
    );
    remove(&path);
}

/// [`Sample`] whose grain writes its size as [`testing::Following`]'s does: follow
/// writes, a range that clamps (coarseness up to 100 % plus the bias) and a lossless
/// view on one tool, for the tests of a gesture's cancel.
struct Followed;

impl ProcessingTool for Followed {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn available(&self, control: &str, values: &Controls, image: &ImageContext) -> bool {
        Sample.available(control, values, image)
    }

    fn range(&self, control: &str, values: &Controls) -> Option<Range> {
        Sample.range(control, values)
    }

    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        Sample.options(control, image)
    }

    fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        Sample.preset(preset, option, image)
    }

    fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
        Sample.view(view, values, image)
    }

    fn unview(&self, view: &str, coordinates: &[f32], image: &ImageContext) -> Option<Controls> {
        Sample.unview(view, coordinates, image)
    }

    fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
        testing::Following(testing::Follow::Size).follow(control, values, image)
    }
}

/// The values as reported, but for how many commands they include.
fn reported(values: &Values) -> Values {
    Values {
        through: 0,
        ..values.clone()
    }
}

/// The open photo's edit.
fn edit_of(driven: &Driven) -> Edit {
    driven
        .engine
        .open
        .as_ref()
        .expect("a photo open")
        .edit
        .clone()
}

/// A slider popup's cancel (decision 42): a drag of several `done: false` changes on
/// one tool, with a change to another of its controls, follow writes and a clamp, is
/// put back exactly, every value and mark and the coordinate the pair held, and the
/// frame before it renders again. It is no history step and leaves nothing to write:
/// the writer reports it saved with the cancel's number and writes nothing, neither
/// then nor as the photo closes.
#[test]
fn a_cancelled_gesture_puts_its_tool_back_as_it_was_and_writes_nothing() {
    let path = scratch("cancel");
    let other = scratch("cancel-other");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Followed]);
    driven.open(&path);
    // Coarseness at 150 %, then the difference at −40.3 %, the sum held at 100 %:
    // grain at 29.85 %, which makes the size fine, and bias at 70.15 %.
    driven.run([set("coarseness", ControlValue::Number(150.0), true)]);
    let events = driven.run([set("difference", ControlValue::Number(-40.3), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = values(&events).clone();
    assert_eq!(
        control(&before, "sample", "size").value,
        ControlValue::Choice(0)
    );
    let shown = frame(&driven.gpu, &events);
    let edit = edit_of(&driven);
    driven.writes();
    // The file's bytes and modified time show whether anything writes it again; taken
    // away, it would be another program's change, which the session takes in.
    let file = written_file(&sidecar);

    // Brightness, then the difference up, the sum held: grain over 50 %, which makes
    // the size coarse, and bias down to 35 %, which clamps coarseness to 135 %.
    let mut events = Vec::new();
    for step in [
        set("brightness", ControlValue::Number(0.5), false),
        set("difference", ControlValue::Number(-10.0), false),
        set("difference", ControlValue::Number(20.0), false),
        set("difference", ControlValue::Number(30.0), false),
    ] {
        events = driven.run([step]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    let dragged = values(&events);
    let shown_as = |values: &Values, id: &str| {
        let state = control(values, "sample", id);
        (state.value.clone(), state.mark)
    };
    let kept = Some(Mark::Kept);
    assert_eq!(shown_as(dragged, "size"), (ControlValue::Choice(2), kept));
    assert_eq!(
        shown_as(dragged, "coarseness"),
        (ControlValue::Number(135.0), kept)
    );
    assert_eq!(
        shown_as(dragged, "brightness"),
        (ControlValue::Number(0.5), kept)
    );

    let events = driven.run([cancel()]);
    let through = driven.engine.applied;
    assert!(failures(&events).is_empty(), "{events:?}");
    let cancelled = values(&events);
    assert_eq!(reported(cancelled), reported(&before));
    assert_eq!(cancelled.through, through);
    // The difference as the pair held it, where the tool's view of grain and bias
    // rounds it.
    assert_eq!(coordinate(cancelled, "difference").value, -40.3);
    assert_ne!(viewed(&grain_and_bias(cancelled))[1], -40.3);
    assert_eq!(edit_of(&driven), edit);
    assert!(frame(&driven.gpu, &events) == shown);
    let writes = driven.writes();
    assert!(
        matches!(&writes[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through),
        "{writes:?}"
    );
    assert_eq!(written_file(&sidecar), file, "the edit was written");
    driven.open(&other);
    assert!(driven.writes().is_empty());
    assert_eq!(
        written_file(&sidecar),
        file,
        "the edit was written as the photo closed"
    );
    remove(&path);
    remove(&other);
}

/// Where the batch that completed a change began the gesture too, the writer is handed
/// the log, which holds no change of the gesture, whether that completed change changed
/// the edit or not: the cancel puts back the edit the file holds, reported saved.
#[test]
fn a_cancel_writes_back_the_edit_where_the_writer_was_handed_part_of_its_gesture() {
    let path = scratch("cancel-handed");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let grain = |sidecar: &Path| {
        let read = sidecar::read(sidecar, OPERATIONS, &[&Sample], &[]).unwrap();
        read.edit.tool("sample").and_then(|v| v.number("grain"))
    };
    // Grain to 30 %, then again at 30 %, which changes nothing.
    for _ in 0..2 {
        driven.run([
            set("grain", ControlValue::Number(30.0), true),
            set("grain", ControlValue::Number(60.0), false),
        ]);
        driven.writes();
        assert_eq!(grain(&sidecar), Some(30.0));
        driven.run([cancel()]);
        assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
        assert_eq!(grain(&sidecar), Some(30.0));
    }
    remove(&path);
}

/// With no gesture under way on the tool it names, a cancel changes nothing: no
/// frame, no write, the values as they were, and the gesture under way on another
/// tool still under way. Like every cancel (decision 42), it is reported saved with
/// its number while the file holds the edit; while the file does not, as after a step
/// of a gesture or an unowned parameter's `Set`, it is not, and the edit is saved when
/// it would have been.
#[test]
fn a_cancel_with_no_gesture_under_way_on_its_tool_changes_nothing() {
    let path = scratch("cancel-nothing");
    let other = scratch("cancel-nothing-other");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    /// Runs `command`, which changes nothing, and gives what the writer reported.
    fn nothing(driven: &mut Driven, command: Command, before: &Values) -> Vec<Event> {
        let events = driven.run([command]);
        assert!(failures(&events).is_empty(), "{events:?}");
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert_eq!(reported(values(&events)), reported(before));
        driven.writes()
    }
    let saved = |driven: &Driven, writes: &[Event]| {
        let through = driven.engine.applied;
        matches!(writes, [Event::Saved { path, through: t }] if *path == sidecar && *t == through)
    };
    // A photo just opened, with no file beside it, then after a completed change, its
    // file taken away to show that nothing writes it again.
    let opened = driven.open(&path);
    let writes = nothing(&mut driven, cancel(), values(&opened));
    assert!(saved(&driven, &writes), "{writes:?}");
    assert!(!sidecar.exists());
    let events = driven.run([set("grain", ControlValue::Number(30.0), true)]);
    driven.writes();
    let file = written_file(&sidecar);
    let writes = nothing(&mut driven, cancel(), values(&events));
    assert!(saved(&driven, &writes), "{writes:?}");
    assert_eq!(written_file(&sidecar), file);
    // Another tool named, while a gesture is under way on this one.
    let events = driven.run([set("grain", ControlValue::Number(60.0), false)]);
    let elsewhere = Command::CancelGesture {
        tool: "other".to_owned(),
    };
    let writes = nothing(&mut driven, elsewhere, values(&events));
    assert!(writes.is_empty(), "{writes:?}");
    let events = driven.run([cancel()]);
    assert_eq!(
        control(values(&events), "sample", "grain").value,
        ControlValue::Number(30.0)
    );
    let writes = driven.writes();
    assert!(saved(&driven, &writes), "{writes:?}");
    assert_eq!(written_file(&sidecar), file);
    // After a `Set`, which only a completed change or the photo's closing saves.
    let events = driven.run([Command::Set {
        operation: "exposure".to_owned(),
        param: "black".to_owned(),
        value: Value::Float(0.01),
        instance: 0,
    }]);
    let writes = nothing(&mut driven, cancel(), values(&events));
    assert!(writes.is_empty(), "{writes:?}");
    driven.open(&other);
    driven.writes();
    let read = sidecar::read(&sidecar, OPERATIONS, &[&Sample], &[]).unwrap();
    let black = read.edit.params("exposure").and_then(|p| p.get("black"));
    assert_eq!(black, Some(Value::Float(0.01)));
    remove(&path);
    remove(&other);
}

/// A gesture that begins with a change no write includes yet, the end of a gesture on
/// another tool or an unowned parameter's `Set`, starts unsaved: its cancel writes
/// the log, which holds the other gesture's step but not the `Set`, a change not yet a
/// step; once another photo opens, the `Set` is a step, and the file holds both.
#[test]
fn a_cancel_writes_back_a_change_before_its_gesture_that_no_write_included() {
    let level = Command::SetControl {
        tool: "touchy".to_owned(),
        control: "level".to_owned(),
        value: ControlValue::Number(10.0),
        done: false,
    };
    let black = Command::Set {
        operation: "exposure".to_owned(),
        param: "black".to_owned(),
        value: Value::Float(0.01),
        instance: 0,
    };
    let held = |edit: &Edit| {
        let level = edit.tool("touchy").and_then(|v| v.number("level"));
        let black = edit.params("exposure").and_then(|p| p.get("black"));
        let grain = edit.tool("sample").and_then(|v| v.number("grain"));
        (level, black, grain)
    };
    let cases = [
        ("level", level, (Some(10.0), None, None), true),
        (
            "black",
            black,
            (None, Some(Value::Float(0.01)), None),
            false,
        ),
    ];
    for (name, first, expected, stepped) in cases {
        let path = scratch(&format!("cancel-unsaved-{name}"));
        let other = scratch(&format!("cancel-unsaved-{name}-other"));
        let sidecar = sidecar::path_for(&path);
        let read = || {
            let read = sidecar::read(&sidecar, OPERATIONS, &[&Sample, &Touchy], &[]);
            read.unwrap_or_else(|e| panic!("{name}: {e}")).edit
        };
        let mut driven = Driven::new(&[&Sample, &Touchy]);
        driven.open(&path);
        driven.run([first]);
        driven.run([set("grain", ControlValue::Number(20.0), false)]);
        driven.run([cancel()]);
        assert_eq!(held(&edit_of(&driven)), expected, "{name}");
        driven.writes();
        let written = if stepped {
            expected.clone()
        } else {
            (None, None, None)
        };
        assert_eq!(held(&read()), written, "{name}");
        driven.open(&other);
        driven.writes();
        assert_eq!(held(&read()), expected, "{name}");
        remove(&path);
        remove(&other);
    }
}

/// Any other change to the edit ends a gesture as completed (decision 42), so a cancel
/// after it changes nothing, and a gesture on another tool begins where the first
/// ended; a resize and the scopes, which change no edit, leave it under way.
#[test]
fn another_change_ends_a_gesture_as_completed_but_a_resize_does_not() {
    let path = scratch("cancel-ended");
    let mut driven = Driven::new(&[&Sample, &Touchy]);
    driven.open(&path);
    let level = Command::SetControl {
        tool: "touchy".to_owned(),
        control: "level".to_owned(),
        value: ControlValue::Number(10.0),
        done: false,
    };
    let size = |kept| Command::Keep {
        tool: "sample".to_owned(),
        control: "size".to_owned(),
        kept,
    };
    let others = [
        set("grain", ControlValue::Number(40.0), true),
        reset("size"),
        size(true),
        apply("grainy"),
        Command::ResetTool {
            tool: "sample".to_owned(),
        },
        Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(0.01),
            instance: 0,
        },
        Command::Reset,
        level,
    ];
    for other in others {
        // Brightness completed, then a gesture on grain.
        driven.run([
            Command::Reset,
            set("brightness", ControlValue::Number(1.0), true),
            set("grain", ControlValue::Number(20.0), false),
        ]);
        driven.run([other.clone()]);
        let ended = edit_of(&driven);
        let events = driven.run([cancel()]);
        assert!(failures(&events).is_empty(), "{other:?}: {events:?}");
        assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
        assert_eq!(edit_of(&driven), ended, "{other:?}");
    }
    // The gesture on Touchy's level began with grain at 20 %, which its cancel keeps.
    driven.run([Command::CancelGesture {
        tool: "touchy".to_owned(),
    }]);
    let edit = edit_of(&driven);
    let sample = edit.tool("sample").unwrap();
    assert_eq!(sample.number("grain"), Some(20.0));
    assert!(edit.tool("touchy").is_none_or(ToolValues::is_empty));

    driven.run([
        Command::Reset,
        set("brightness", ControlValue::Number(1.0), true),
    ]);
    let before = edit_of(&driven);
    driven.run([
        set("grain", ControlValue::Number(20.0), false),
        Command::Resize {
            width: 60,
            height: 60,
        },
        Command::Scopes(None),
    ]);
    driven.run([cancel()]);
    assert_eq!(edit_of(&driven), before);
    driven.writes();
    remove(&path);
}

/// A drag of White balance's temperature, a lossless view's coordinate (decisions 2
/// and 27), cancelled: the coefficients it moved, the user modified its follow writes
/// made Settings, their marks and the tint it held are as before, the untouched frame
/// renders again, and no file is written beside the untouched photo, though the writer
/// reports the cancel saved.
#[test]
fn a_cancelled_drag_of_white_balance_s_temperature_leaves_the_photo_untouched() {
    use apertrust_tools::processing::white_balance::{self, WhiteBalance};
    let path = scratch("cancel-white-balance");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&WhiteBalance]);
    let opened = driven.open(&path);
    let untouched = frame(&driven.gpu, &opened);
    let before = values(&opened).clone();
    let coordinate = |values: &Values, id: &str| {
        let views = &values.tools[0].views;
        views.iter().find(|c| c.coordinate == id).unwrap().value
    };
    let settings = |values: &Values| {
        let tool = &values.tools[0];
        let row = tool.presets.iter().find(|p| p.preset == "light_presets");
        let matching = row.unwrap().matching.as_deref();
        (
            matching.and_then(|m| white_balance::SETTINGS.iter().copied().find(|o| *o == m)),
            control(values, "white_balance", "light").mark,
        )
    };
    assert_eq!(settings(&before), (Some("as_shot"), None));
    let temperature = coordinate(&before, "temperature");
    let mut events = Vec::new();
    for step in [300.0, 600.0, 900.0] {
        events = driven.run([Command::SetControl {
            tool: "white_balance".to_owned(),
            control: "temperature".to_owned(),
            value: ControlValue::Number(temperature - step),
            done: false,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    let dragged = values(&events);
    assert_eq!(settings(dragged), (Some("custom"), Some(Mark::Kept)));
    assert_eq!(coordinate(dragged, "tint"), coordinate(&before, "tint"));

    let events = driven.run([Command::CancelGesture {
        tool: "white_balance".to_owned(),
    }]);
    let through = driven.engine.applied;
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(reported(values(&events)), reported(&before));
    // Nothing set. The tools darktable's workflow applies, which this session lacks
    // and so gave no default step, the log names not applied.
    assert!(edit_of(&driven).is_empty());
    assert!(frame(&driven.gpu, &events) == untouched);
    let writes = driven.writes();
    assert!(
        matches!(&writes[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through),
        "{writes:?}"
    );
    assert!(!sidecar.exists());
    remove(&path);
}

/// The file at `path`'s bytes and modified time, which tell whether it was written.
fn written_file(path: &Path) -> (Vec<u8>, std::time::SystemTime) {
    let metadata = std::fs::metadata(path).unwrap();
    (std::fs::read(path).unwrap(), metadata.modified().unwrap())
}
