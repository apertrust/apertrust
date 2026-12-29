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

//! `Command::AutoAdjust` (decision 143): each tool's auto adjust in the pipeline's order,
//! one change of source Auto.

use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::processing::dynamic_range::{BLACK, DynamicRange, SCALING, WHITE};
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::white_balance::WhiteBalance;
use apertrust_tools::testing::{Leveling, Lifting, METERED, METERED_ENOUGH, Metering};

use super::*;
use crate::history::{BatchId, Change, Entry, StepSource};
use crate::picker::{DEFAULT_AREA, PhotoModeCommand, PhotoModeRef, PickKeys, Region};

static BOTH: [&dyn ProcessingTool; 2] = [&Lifting, &Leveling];
static LIFTING_THEN_METERING: [&dyn ProcessingTool; 2] = [&Lifting, &Metering];
static METERING: [&dyn ProcessingTool; 1] = [&Metering];
static EXPOSURE: [&dyn ProcessingTool; 1] = [&Exposure];
static DYNAMIC_RANGE: [&dyn ProcessingTool; 1] = [&DynamicRange];
static EXPOSURE_THEN_DYNAMIC_RANGE: [&dyn ProcessingTool; 2] = [&Exposure, &DynamicRange];

/// `Command::AutoAdjust` for `tools`, each with no settings.
fn auto_adjust(tools: &[&'static str]) -> Command {
    let tools = (tools.iter())
        .map(|&tool| AutoAdjustTool {
            tool,
            settings: Vec::new(),
        })
        .collect();
    Command::AutoAdjust { tools }
}

/// The steps of the open photo's log after its first `from`: each one's source, tool and
/// batch.
fn steps_after(driven: &Driven, from: usize) -> Vec<(StepSource, String, Option<BatchId>)> {
    let open = driven.engine.open.as_ref().unwrap();
    (open.history.log().steps()[from..].iter())
        .map(|step| {
            let tool = match &step.change {
                Change::Entry(Entry::Tool { tool, .. }) => tool.clone(),
                other => format!("{other:?}"),
            };
            (step.source, tool, step.batch)
        })
        .collect()
}

fn steps(driven: &Driven) -> usize {
    let open = driven.engine.open.as_ref().unwrap();
    open.history.log().steps().len()
}

fn number(values: &Values, tool: &str, id: &str) -> f32 {
    match control(values, tool, id).value {
        ControlValue::Number(number) => number,
        ref other => panic!("{other:?}"),
    }
}

fn enabled(values: &Values, tool: &str) -> bool {
    (values.tools.iter()).any(|state| state.tool == tool && state.enabled)
}

/// The newest command a `Saved` in `writes` is through.
fn saved_through(writes: &[Event]) -> Option<u64> {
    (writes.iter())
        .filter_map(|e| match e {
            Event::Saved { through, .. } => Some(*through),
            _ => None,
        })
        .max()
}

/// `tools`' auto adjust run on a fresh photo at `path` to its end: the values after it.
fn adjusted(path: &Path, tools: &[&[&'static str]]) -> Values {
    let mut driven = Driven::new(&BOTH);
    let mut last = driven.open(path);
    for run in tools {
        let events = driven.run([auto_adjust(run)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        last = driven.picked();
    }
    values(&last).clone()
}

/// One tool's auto adjust: its picker read once over its default area, what it writes one
/// step of its tool of source Auto, the command answered by its save, nothing left on.
#[test]
fn an_auto_adjust_is_one_step_of_auto_answered_by_its_save() {
    let path = scratch("auto-adjust-one");
    let mut driven = Driven::new(&[&Lifting]);
    driven.open(&path);
    driven.writes();
    let before = steps(&driven);
    let events = driven.run([auto_adjust(&["lifting"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let command = driven.engine.applied;
    let picked = driven.picked();
    let output = (picked.iter())
        .find_map(|e| match e {
            Event::Picker {
                reading: Some(reading),
                ..
            } => reading.tool.as_ref()?.output,
            _ => None,
        })
        .expect("its output read");
    let grey = (output.mean[0] + output.mean[1] + output.mean[2]) / 3.0;
    let brightness = number(values(&picked), "lifting", "brightness");
    let expected = (0.18 / grey).log2();
    assert!(
        (brightness - expected).abs() < 1e-6,
        "{brightness} against {expected}"
    );
    assert!(picked.iter().any(|e| matches!(e, Event::History(_))));
    assert_eq!(
        steps_after(&driven, before),
        [(StepSource::Auto, "lifting".to_owned(), None)]
    );
    assert!(!driven.engine.pickers.on());
    assert!(driven.engine.pickers.owed.is_empty());
    assert!(driven.engine.pickers.auto_adjust.is_none());
    let writes = driven.writes();
    assert_eq!(written(&writes).len(), 1, "{writes:?}");
    assert!(saved_through(&writes).is_some_and(|t| t >= command));
    remove(&path);
}

/// Two tools' auto adjust, named out of the pipeline's order: run in its order, Leveling
/// on grain measured after Lifting on exposure wrote, as two runs one after the other
/// give, never as Leveling's alone; one change, a step of each tool sharing a batch, which
/// one Undo takes back whole, Leveling off again.
#[test]
fn two_tools_auto_adjust_in_the_pipeline_s_order_as_one_change() {
    let path = scratch("auto-adjust-two");
    let mut driven = Driven::new(&BOTH);
    let opened = driven.open(&path);
    assert!(!enabled(values(&opened), "leveling"));
    let before = steps(&driven);
    let events = driven.run([auto_adjust(&["leveling", "lifting"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    let both = values(&picked).clone();
    assert!(enabled(&both, "leveling"));
    let made = steps_after(&driven, before);
    let tools: BTreeSet<&str> = made.iter().map(|(_, tool, _)| tool.as_str()).collect();
    assert_eq!(tools, BTreeSet::from(["leveling", "lifting"]), "{made:?}");
    assert!(made.iter().all(|(source, ..)| *source == StepSource::Auto));
    assert!(made[0].2.is_some() && made.iter().all(|step| step.2 == made[0].2));
    assert!(!driven.engine.pickers.on());
    // One Undo takes both back.
    let undone = driven.run([Command::Undo]);
    assert!(failures(&undone).is_empty(), "{undone:?}");
    let undone = values(&undone);
    assert_eq!(number(undone, "lifting", "brightness"), 0.0);
    assert!(!enabled(undone, "leveling"));
    remove(&path);

    let level = |values: &Values| number(values, "leveling", "level");
    let alone = scratch("auto-adjust-alone");
    let one_then_other = scratch("auto-adjust-one-then-other");
    let alone_level = level(&adjusted(&alone, &[&["leveling"]]));
    let sequential = adjusted(&one_then_other, &[&["lifting"], &["leveling"]]);
    let lifted = number(&both, "lifting", "brightness");
    assert!((lifted - number(&sequential, "lifting", "brightness")).abs() < 1e-6);
    assert!(
        (level(&both) - level(&sequential)).abs() < 1e-5,
        "{} against {}",
        level(&both),
        level(&sequential)
    );
    assert!(
        (level(&both) - alone_level).abs() > 1e-3,
        "{} against {alone_level}",
        level(&both)
    );
    remove(&alone);
    remove(&one_then_other);
}

/// A tool whose auto adjust is not ready is skipped, its values as they were; with none
/// ready the command is answered all the same, no step made.
#[test]
fn a_tool_not_ready_is_skipped_and_none_ready_still_answers() {
    let path = scratch("auto-adjust-not-ready");
    let mut driven = Driven::new(&BOTH);
    driven.open(&path);
    let bright = Command::SetControl {
        tool: "lifting".to_owned(),
        control: "brightness".to_owned(),
        value: ControlValue::Number(2.5),
        done: true,
    };
    let events = driven.run([bright]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.writes();
    let before = steps(&driven);
    // Lifting alone, not ready: nothing written, answered.
    let events = driven.run([auto_adjust(&["lifting"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    // Told, with the tool's reason.
    assert_eq!(
        skipped(&events, "lifting"),
        [apertrust_tools::testing::LIFTING_BRIGHT]
    );
    let command = driven.engine.applied;
    assert!(!driven.engine.pickers.on());
    assert_eq!(steps(&driven), before);
    let writes = driven.writes();
    assert!(
        saved_through(&writes).is_some_and(|t| t >= command),
        "{writes:?}"
    );
    assert!(driven.engine.pickers.owed.is_empty());
    // With Leveling, Leveling's alone.
    driven.run([auto_adjust(&["lifting", "leveling"])]);
    let picked = driven.picked();
    assert_eq!(number(values(&picked), "lifting", "brightness"), 2.5);
    assert_eq!(
        steps_after(&driven, before),
        [(StepSource::Auto, "leveling".to_owned(), None)]
    );
    remove(&path);
}

/// Refused before a photo is live, for a tool the session lacks, for a setting none of a
/// tool's pickers reads, while a tool is hidden and once the pickers have failed.
#[test]
fn an_auto_adjust_is_refused_as_a_one_shot_pick_is() {
    let mut driven = Driven::new(&BOTH);
    let events = driven.run([auto_adjust(&["lifting"])]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NotLive]),
        "{events:?}"
    );
    let path = scratch("auto-adjust-refused");
    driven.open(&path);
    let events = driven.run([auto_adjust(&["nothing"])]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Edit(EditError::UnknownTool(_))]
        ),
        "{events:?}"
    );
    let unread = Command::AutoAdjust {
        tools: vec![AutoAdjustTool {
            tool: "lifting",
            settings: vec![("gain", ControlValue::Number(1.0))],
        }],
    };
    let events = driven.run([unread]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::UnknownSetting("gain")]
        ),
        "{events:?}"
    );
    let events = driven.run([hide("lifting", true), auto_adjust(&["lifting"])]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Hidden]),
        "{events:?}"
    );
    driven.run([hide("lifting", false)]);
    let mut failed = Vec::new();
    (driven.engine).pickers_fail("refused".to_owned(), &mut failed);
    let events = driven.run([auto_adjust(&["lifting"])]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Pickers(_)]),
        "{events:?}"
    );
    assert!(!driven.engine.pickers.on());
    assert!(driven.engine.pickers.auto_adjust.is_none());
    remove(&path);
}

/// Refused on a photo open for viewing only, its file untouched.
#[test]
fn an_auto_adjust_is_refused_on_a_photo_open_for_viewing_only() {
    let path = scratch("auto-adjust-view-only");
    let newer =
        brightened_log("0.9.0").replace(r#"apertrust:version="2""#, r#"apertrust:version="3""#);
    std::fs::write(sidecar::path_for(&path), &newer).unwrap();
    let mut driven = Driven::new(&BOTH);
    driven.open(&path);
    let events = driven.run([auto_adjust(&["lifting"])]);
    assert!(
        matches!(failures(&events)[..], [SessionError::ViewOnly(_)]),
        "{events:?}"
    );
    assert!(!driven.engine.pickers.on());
    assert!(driven.engine.pickers.owed.is_empty());
    assert_eq!(
        std::fs::read_to_string(sidecar::path_for(&path)).unwrap(),
        newer
    );
    remove(&path);
}

/// A tool whose auto adjust writes the values already there makes no step, its command
/// answered all the same.
#[test]
fn an_auto_adjust_writing_what_is_there_makes_no_step() {
    let path = scratch("auto-adjust-unchanged");
    let mut driven = Driven::new(&BOTH);
    driven.open(&path);
    driven.run([auto_adjust(&["leveling"])]);
    let first = driven.picked();
    assert!(failures(&first).is_empty(), "{first:?}");
    let level = number(values(&first), "leveling", "level");
    driven.writes();
    let before = steps(&driven);
    // Leveling reads grain's input, which its own write leaves as it was.
    let events = driven.run([auto_adjust(&["leveling"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let command = driven.engine.applied;
    let again = driven.picked();
    assert!(failures(&again).is_empty(), "{again:?}");
    assert_eq!(number(values(&again), "leveling", "level"), level);
    assert_eq!(steps(&driven), before);
    assert!(driven.engine.pickers.owed.is_empty());
    let writes = driven.writes();
    assert!(
        saved_through(&writes).is_some_and(|t| t >= command),
        "{writes:?}"
    );
    remove(&path);
}

/// An Undo before the run's reading arrives ends it: the Undo takes back the step before
/// it, no run and no answer owed are left, and the reading writes nothing.
#[test]
fn an_undo_ends_an_auto_adjust_under_way() {
    let path = scratch("auto-adjust-undo");
    let mut driven = Driven::new(&BOTH);
    driven.open(&path);
    let bright = Command::SetControl {
        tool: "lifting".to_owned(),
        control: "brightness".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    driven.run([bright]);
    let events = driven.run([auto_adjust(&["lifting", "leveling"]), Command::Undo]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    assert!(driven.engine.pickers.auto_adjust.is_none());
    assert!(driven.engine.pickers.owed.is_empty());
    assert!(!driven.engine.pickers.on());
    let open = driven.engine.open.as_mut().unwrap();
    let values = open.values(driven.engine.operations, &driven.engine.tools, 0);
    assert_eq!(number(&values, "lifting", "brightness"), 0.0);
    assert!(!enabled(&values, "leveling"));
    remove(&path);
}

/// A picker turned off before the run's reading arrives ends it, nothing written and no
/// step made, its command answered.
#[test]
fn a_picker_off_ends_an_auto_adjust_under_way() {
    let path = scratch("auto-adjust-off");
    let mut driven = Driven::new(&BOTH);
    driven.open(&path);
    driven.writes();
    let before = steps(&driven);
    let events = driven.run([
        auto_adjust(&["lifting", "leveling"]),
        Command::PhotoMode(PhotoModeCommand::Off),
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let command = driven.engine.applied;
    driven.picked();
    assert!(driven.engine.pickers.auto_adjust.is_none());
    assert!(!driven.engine.pickers.on());
    assert!(driven.engine.pickers.owed.is_empty());
    assert_eq!(steps(&driven), before);
    let writes = driven.writes();
    assert!(
        saved_through(&writes).is_some_and(|t| t >= command - 1),
        "{writes:?}"
    );
    remove(&path);
}

/// A slider's gesture under way ends as a step of its own source before the run, so the
/// run never takes it in, though no tool it names is ready.
#[test]
fn a_gesture_under_way_is_a_step_of_its_own_before_an_auto_adjust() {
    let path = scratch("auto-adjust-gesture");
    let mut driven = Driven::new(&BOTH);
    driven.open(&path);
    let before = steps(&driven);
    let dragging = Command::SetControl {
        tool: "lifting".to_owned(),
        control: "brightness".to_owned(),
        value: ControlValue::Number(2.5),
        done: false,
    };
    let events = driven.run([dragging, auto_adjust(&["lifting"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        steps_after(&driven, before),
        [(StepSource::You, "lifting".to_owned(), None)]
    );
    remove(&path);
}

/// The whole photo, which an auto adjust does not read: E55's photo picks otherwise there.
const WHOLE: Region = Region::Area([0.0, 0.0, 1.0, 1.0]);

/// Exposure's Picker target: Middle grey, Lightness at 70 % and Reference at L 62 %
/// (decision 88), as the app keeps them.
fn exposure_targets() -> [Vec<(&'static str, ControlValue)>; 3] {
    [
        vec![("picker_target", ControlValue::Choice(0))],
        vec![
            ("picker_target", ControlValue::Choice(1)),
            ("lightness", ControlValue::Number(70.0)),
        ],
        vec![
            ("picker_target", ControlValue::Choice(2)),
            ("reference_lightness", ControlValue::Number(62.0)),
        ],
    ]
}

/// Exposure's `picker` read once over `region` with `settings`.
fn exposure_once(
    picker: &'static str,
    region: Region,
    settings: Vec<(&'static str, ControlValue)>,
) -> Command {
    Command::PhotoMode(PhotoModeCommand::Once {
        mode: PhotoModeRef::Tool {
            tool: "exposure",
            mode: picker,
        },
        region,
        keys: PickKeys::default(),
        settings,
        channel: None,
    })
}

/// Exposure's `exposure` picker on a fresh synthetic raw at `path`, turned on as an area
/// with `settings`, so at its default area, or read once over `region`: the exposure its
/// first reading writes.
fn exposure_picked(
    path: &Path,
    region: Option<Region>,
    settings: Vec<(&'static str, ControlValue)>,
) -> f32 {
    let mut driven = Driven::new(&EXPOSURE);
    driven.open(path);
    let command = match region {
        Some(region) => exposure_once("exposure", region, settings),
        None => Command::PhotoMode(PhotoModeCommand::On {
            mode: PhotoModeRef::Tool {
                tool: "exposure",
                mode: "exposure",
            },
            area: true,
            keys: PickKeys::default(),
            settings,
            channel: None,
        }),
    };
    let events = driven.run([command]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    number(values(&picked), "exposure", "exposure")
}

/// Exposure on a fresh synthetic raw at `path`, its auto adjust run with `settings`: the
/// exposure written.
fn exposure_adjusted(path: &Path, settings: Vec<(&'static str, ControlValue)>) -> f32 {
    let mut driven = Driven::new(&EXPOSURE);
    driven.open(path);
    let tools = vec![AutoAdjustTool {
        tool: "exposure",
        settings,
    }];
    let events = driven.run([Command::AutoAdjust { tools }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    number(values(&picked), "exposure", "exposure")
}

/// Exposure's auto adjust (decision 143) on the synthetic raw: the mean over the picker's
/// default area, as Exposure's reference picker measures it there at the exposure written,
/// lands at Middle grey's L 50 within the picker's own 0.01 EV (E50), one step of Exposure
/// of source Auto.
#[test]
fn exposure_s_auto_adjust_lands_the_picker_s_default_area_at_middle_grey_as_one_step() {
    let path = scratch("auto-adjust-exposure");
    let mut driven = Driven::new(&EXPOSURE);
    let opened = driven.open(&path);
    let before = steps(&driven);
    let tools = vec![AutoAdjustTool {
        tool: "exposure",
        settings: Vec::new(),
    }];
    let events = driven.run([Command::AutoAdjust { tools }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    let exposure = number(values(&picked), "exposure", "exposure");
    assert_ne!(exposure, number(values(&opened), "exposure", "exposure"));
    assert_eq!(
        steps_after(&driven, before),
        [(StepSource::Auto, "exposure".to_owned(), None)]
    );
    assert!(!driven.engine.pickers.on());
    // The default area measured at the exposure written, a reading that writes nothing.
    driven.run([exposure_once("reference", DEFAULT_AREA, Vec::new())]);
    let measured = driven.picked();
    let lightness = (measured.iter().rev())
        .find_map(|e| match e {
            Event::Picker {
                reading: Some(reading),
                ..
            } => (reading.tool.as_ref()?.picked.as_ref()?.settings.iter())
                .find(|(id, _)| *id == "reference_lightness")
                .map(|(_, value)| value.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the default area measured in {measured:?}"));
    let ControlValue::Number(lightness) = lightness else {
        panic!("{lightness:?}")
    };
    let y = |l: f32| apertrust_color::lab_to_xyz_d50([l, 0.0, 0.0])[1];
    let off = (y(lightness) / y(50.0)).log2().abs();
    assert!(off <= 0.01, "L {lightness}: {off} EV from middle grey");
    assert_eq!(steps(&driven), before + 1);
    remove(&path);
}

/// E55: Exposure's auto adjust writes exactly the Exposure its `exposure` picker turned on
/// at its default area writes with the same settings, toward Middle grey, Lightness and
/// Reference, each target its own. A pick of the whole photo writes another on this photo,
/// so the area the two read is what they agree on.
#[test]
fn e55_exposure_s_auto_adjust_writes_what_its_picker_at_its_default_area_writes() {
    let mut written = Vec::new();
    for (at, settings) in exposure_targets().into_iter().enumerate() {
        let adjusting = scratch(&format!("auto-adjust-exposure-{at}"));
        let adjusted = exposure_adjusted(&adjusting, settings.clone());
        let picking = scratch(&format!("auto-adjust-exposure-picker-{at}"));
        let picked = exposure_picked(&picking, None, settings.clone());
        assert_eq!(adjusted, picked, "E55: target {at}");
        let whole = scratch(&format!("auto-adjust-exposure-whole-{at}"));
        assert_ne!(
            adjusted,
            exposure_picked(&whole, Some(WHOLE), settings),
            "E55: target {at}, the whole photo"
        );
        written.push(adjusted);
        remove(&adjusting);
        remove(&picking);
        remove(&whole);
    }
    assert!(
        written[0] != written[1] && written[1] != written[2],
        "{written:?}"
    );
}

/// The value of `tool`'s choice `id`.
fn choice(values: &Values, tool: &str, id: &str) -> u32 {
    match control(values, tool, id).value {
        ControlValue::Choice(at) => at,
        ref other => panic!("{other:?}"),
    }
}

/// Colour calibration's Light at `option`, a step of its own.
fn light(option: &str) -> Command {
    use apertrust_tools::processing::colour_calibration::ILLUMINANTS;
    let at = ILLUMINANTS.iter().position(|o| *o == option).unwrap();
    Command::SetControl {
        tool: "colour_calibration".to_owned(),
        control: "light".to_owned(),
        value: ControlValue::Choice(at as u32),
        done: true,
    }
}

/// Whether White balance's Light reads From Colour calibration: the handed-over state.
fn handed_over(values: &Values) -> bool {
    let state = (values.tools.iter()).find(|state| state.tool == "white_balance");
    let rows = state
        .map(|state| state.presets.iter())
        .into_iter()
        .flatten();
    (rows.filter(|row| row.preset == "light_presets"))
        .any(|row| row.matching.as_deref() == Some("from_colour_calibration"))
}

/// The light every cell of `grey.ARW` ([`lit`]) is grey under, in K.
const GREY_LIGHT: f64 = 4500.0;

/// A photo of 256 × 192 photosites with `testing::image`'s camera, 11,844 Bayer cells
/// counted, past the estimator's least: `grey.ARW` every cell grey under [`GREY_LIGHT`]
/// through the camera's matrix, its red and blue its green over that light's coefficients;
/// `grey-as-shot.ARW` the same, its as-shot multipliers that light's coefficients; any
/// other every cell a strong green, which no light searched makes grey.
fn lit(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    use apertrust_color::white_balance::Matrices;
    let [width, height] = [256, 192];
    let mut camera = testing::image().camera.expect("a raw's");
    camera.width = width;
    camera.height = height;
    camera.crop = [2, 2, width - 4, height - 4];
    camera.declared = [6, 4, width - 12, height - 10];
    let matrices = Matrices::camera(&camera.xyz_to_camera.expect("a matrix"));
    let grey = path.ends_with("grey.ARW") || path.ends_with("grey-as-shot.ARW");
    if path.ends_with("grey-as-shot.ARW") {
        let [r, _, b] = matrices.coefficients(GREY_LIGHT, 1.0);
        camera.white_balance = Some(vec![r as f32, 1.0, b as f32]);
    }
    let rgb = if grey {
        let [r, _, b] = matrices.coefficients(GREY_LIGHT, 1.0);
        [0.4 / r, 0.4, 0.4 / b]
    } else {
        [0.1, 0.5, 0.1]
    };
    let white = f64::from(camera.white);
    let mosaic = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let c = [0, 1, 1, 2][((y % 2) * 2 + x % 2) as usize];
            (rgb[c] * white).round() as u16
        })
        .collect();
    let image = ImageContext {
        camera: Some(camera),
        ..ImageContext::full(width - 12, height - 10)
    };
    Ok(open::testing::photo(image, [width, height], mosaic))
}

/// White balance, Exposure and Colour calibration on `name` of [`lit`]'s, in a folder of
/// `test`'s own, opened.
fn open_lit(test: &str, name: &str) -> (Driven, PathBuf) {
    let path = scratch(test).with_file_name(name);
    let mut driven = Driven::new(DEFAULTS);
    driven.engine.load = loading(lit);
    let events = driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.settle();
    (driven, path)
}

/// White balance's auto adjust run to its end: the edit's values after it, which no event
/// tells where it changed nothing.
fn white_balanced(driven: &mut Driven) -> Values {
    let mut events = driven.run([auto_adjust(&["white_balance"])]);
    events.extend(driven.computed());
    assert!(failures(&events).is_empty(), "{events:?}");
    let open = driven.engine.open.as_mut().unwrap();
    open.values(driven.engine.operations, &driven.engine.tools, 0)
}

/// What `tool`'s `light_from_photo`, White balance's or Colour calibration's, works out of
/// its `chroma_grid` as a client reads it now, over the edit as it stands.
fn light_from_photo(driven: &mut Driven, tool: &dyn ProcessingTool) -> Option<Controls> {
    use apertrust_tools::processing::white_balance::{CHROMA_GRID, LIGHT_FROM_PHOTO};
    let mut events = driven.run([Command::Readouts(vec![ReadoutId {
        tool: tool.definition().tool.id.to_owned(),
        readout: CHROMA_GRID.to_owned(),
    }])]);
    let start = Instant::now();
    let value = loop {
        let read = events.drain(..).find_map(|event| match event {
            Event::Readout(read) => read.value,
            _ => None,
        });
        if let Some(value) = read {
            break value;
        }
        events = driven.engine.readout_readings();
        assert!(start.elapsed() < TEST_WAIT, "no reading");
        std::thread::sleep(POLL_INTERVAL);
    };
    driven.run([Command::Readouts(Vec::new())]);
    let engine = &driven.engine;
    let open = engine.open.as_ref().unwrap();
    let image = crate::session::for_tool(
        tool,
        &open.edit,
        &engine.tools,
        engine.operations,
        &open.image,
        &Base::new(OPERATIONS, &open.image),
    );
    let values = open
        .edit
        .every(tool, &image, &Base::new(OPERATIONS, &image));
    tool.apply(
        LIGHT_FROM_PHOTO,
        &[(CHROMA_GRID, &value)],
        &[],
        &values,
        &image,
    )
}

/// W17: White balance's auto adjust (decision 156) writes the coefficients its compute
/// works out of `chroma_grid`'s reading, Light following as Custom, one step of source
/// Auto; a second run writes the same and makes no step; and at another White balance,
/// Colour calibration and Exposure it writes the same again, the reading not moving with
/// them.
#[test]
fn w17_white_balance_s_auto_adjust_writes_what_its_compute_gives_from_the_reading() {
    let (mut driven, path) = open_lit("auto-adjust-light-from-photo", "grey.ARW");
    let expected = light_from_photo(&mut driven, &WhiteBalance).expect("a light found");
    let before = steps(&driven);
    let after = white_balanced(&mut driven);
    for id in ["red", "green", "blue"] {
        assert_eq!(
            Some(&control(&after, "white_balance", id).value),
            expected.get(id),
            "{id}"
        );
    }
    let custom = 2;
    assert_eq!(choice(&after, "white_balance", "light"), custom);
    // The light it was lit by, within a mired.
    let shown = (after.tools.iter())
        .find(|state| state.tool == "white_balance")
        .and_then(|state| state.views.iter().find(|c| c.coordinate == "temperature"))
        .expect("its temperature")
        .value;
    let mired = |kelvin: f64| 1e6 / kelvin;
    assert!(
        (mired(f64::from(shown)) - mired(GREY_LIGHT)).abs() <= 1.0,
        "{shown} K"
    );
    assert_eq!(
        steps_after(&driven, before)
            .iter()
            .map(|(source, tool, _)| (*source, tool.as_str()))
            .collect::<Vec<_>>(),
        [(StepSource::Auto, "white_balance")]
    );
    assert!(driven.engine.pickers.owed.is_empty());
    assert!(driven.engine.readouts.counting().is_empty());
    // Again: the same, no step.
    let again = white_balanced(&mut driven);
    let coefficients =
        |values: &Values| ["red", "green", "blue"].map(|id| number(values, "white_balance", id));
    assert_eq!(coefficients(&again), coefficients(&after));
    assert_eq!(steps(&driven), before + 1);
    // At another White balance, Colour calibration and Exposure, the same.
    let elsewhere = [
        Command::SetControl {
            tool: "white_balance".to_owned(),
            control: "temperature".to_owned(),
            value: ControlValue::Number(3000.0),
            done: true,
        },
        Command::SetControl {
            tool: "exposure".to_owned(),
            control: "exposure".to_owned(),
            value: ControlValue::Number(1.5),
            done: true,
        },
        Command::SetControl {
            tool: "colour_calibration".to_owned(),
            control: "colourfulness_red".to_owned(),
            value: ControlValue::Number(0.5),
            done: true,
        },
    ];
    let events = driven.run(elsewhere);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_ne!(coefficients(values(&events)), coefficients(&after));
    let moved = white_balanced(&mut driven);
    assert_eq!(coefficients(&moved), coefficients(&after));
    driven.writes();
    remove(&path);
}

/// W17: on a photo with no grey, White balance's auto adjust writes nothing and makes no
/// step, and from the handed-over state hands nothing back. No reading is in before the
/// run, so the wand is ready and the run measures, its compute working out nothing.
#[test]
fn w17_white_balance_s_auto_adjust_writes_nothing_where_the_photo_holds_no_grey() {
    let (mut driven, path) = open_lit("auto-adjust-no-grey", "green.ARW");
    let events = driven.run([light("daylight")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = values(&events).clone();
    assert!(handed_over(&before));
    let steps_before = steps(&driven);
    let after = white_balanced(&mut driven);
    assert!(handed_over(&after));
    for (tool, id) in [
        ("colour_calibration", "light"),
        ("white_balance", "light"),
        ("white_balance", "red"),
        ("white_balance", "blue"),
    ] {
        assert_eq!(
            control(&after, tool, id).value,
            control(&before, tool, id).value,
            "{tool}.{id}"
        );
    }
    assert_eq!(steps(&driven), steps_before);
    assert!(driven.engine.pickers.owed.is_empty());
    // What the run measured holds no grey.
    assert_eq!(light_from_photo(&mut driven, &WhiteBalance), None);
    driven.writes();
    remove(&path);
}

/// W17: White balance's auto adjust with the tool off turns it on and measures: on a photo
/// with grey it ends on with the coefficients its compute works out, one step of source
/// Auto; on one with none it ends off again, with no step.
#[test]
fn w17_white_balance_s_auto_adjust_with_the_tool_off_turns_it_on_only_where_it_writes() {
    let off = || Command::Enable {
        tool: "white_balance".to_owned(),
        on: false,
    };
    let (mut driven, path) = open_lit("auto-adjust-off-grey", "grey.ARW");
    let expected = light_from_photo(&mut driven, &WhiteBalance).expect("a light found");
    let events = driven.run([off()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!enabled(values(&events), "white_balance"));
    let before = steps(&driven);
    let after = white_balanced(&mut driven);
    assert!(enabled(&after, "white_balance"));
    for id in ["red", "green", "blue"] {
        assert_eq!(
            Some(&control(&after, "white_balance", id).value),
            expected.get(id),
            "{id}"
        );
    }
    assert_eq!(
        steps_after(&driven, before)
            .iter()
            .map(|(source, tool, _)| (*source, tool.as_str()))
            .collect::<Vec<_>>(),
        [(StepSource::Auto, "white_balance")]
    );
    driven.writes();
    remove(&path);

    let (mut driven, path) = open_lit("auto-adjust-off-no-grey", "green.ARW");
    let events = driven.run([off()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = steps(&driven);
    let after = white_balanced(&mut driven);
    assert!(!enabled(&after, "white_balance"));
    assert_eq!(steps(&driven), before);
    assert!(driven.engine.pickers.owed.is_empty());
    driven.writes();
    remove(&path);
}

/// W17: White balance's auto adjust while Colour calibration holds a light of its own, the
/// handed-over state its ◎ is locked in, measures the photo, then hands the light back with
/// its own writes: Colour calibration's Light ends From White balance, White balance holds
/// what its compute works out, one step of each tool of source Auto in one batch, and one
/// Undo takes back both.
#[test]
fn w17_white_balance_s_auto_adjust_hands_the_light_back_with_its_writes_as_one_change() {
    let (mut driven, path) = open_lit("auto-adjust-hand-back", "grey.ARW");
    let expected = light_from_photo(&mut driven, &WhiteBalance).expect("a light found");
    let events = driven.run([light("daylight")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = values(&events).clone();
    assert!(handed_over(&before));
    let steps_before = steps(&driven);
    let after = white_balanced(&mut driven);
    assert!(!handed_over(&after));
    let from_white_balance = 9;
    assert_eq!(
        choice(&after, "colour_calibration", "light"),
        from_white_balance
    );
    let custom = 2;
    assert_eq!(choice(&after, "white_balance", "light"), custom);
    for id in ["red", "green", "blue"] {
        assert_eq!(
            Some(&control(&after, "white_balance", id).value),
            expected.get(id),
            "{id}"
        );
    }
    let made = steps_after(&driven, steps_before);
    let tools: BTreeSet<&str> = made.iter().map(|(_, tool, _)| tool.as_str()).collect();
    assert_eq!(
        tools,
        BTreeSet::from(["colour_calibration", "white_balance"]),
        "{made:?}"
    );
    assert!(made.iter().all(|(source, ..)| *source == StepSource::Auto));
    assert!(made[0].2.is_some() && made.iter().all(|step| step.2 == made[0].2));
    assert!(!driven.engine.pickers.on());
    assert!(driven.engine.pickers.owed.is_empty());
    let undone = driven.run([Command::Undo]);
    assert!(failures(&undone).is_empty(), "{undone:?}");
    let undone = values(&undone);
    assert!(handed_over(undone));
    for (tool, id) in [
        ("colour_calibration", "light"),
        ("white_balance", "light"),
        ("white_balance", "red"),
        ("white_balance", "blue"),
    ] {
        assert_eq!(
            control(undone, tool, id).value,
            control(&before, tool, id).value,
            "{tool}.{id}"
        );
    }
    driven.writes();
    remove(&path);
}

/// Colour calibration's auto adjust run to its end: the edit's values after it, and what
/// the run told.
fn colour_calibrated_told(driven: &mut Driven) -> (Values, Vec<Event>) {
    let mut events = driven.run([auto_adjust(&["colour_calibration"])]);
    events.extend(driven.computed());
    assert!(failures(&events).is_empty(), "{events:?}");
    let open = driven.engine.open.as_mut().unwrap();
    let values = open.values(driven.engine.operations, &driven.engine.tools, 0);
    (values, events)
}

/// Colour calibration's auto adjust run to its end: the edit's values after it.
fn colour_calibrated(driven: &mut Driven) -> Values {
    colour_calibrated_told(driven).0
}

/// The notices of `events` telling `tool` was left as it was, each as its `why`'s message
/// id (decision 143).
fn skipped(events: &[Event], tool: &str) -> Vec<String> {
    use crate::jobs::Argument;
    let text = |message: &crate::jobs::Message, name: &str| match message.argument(name) {
        Some(Argument::Text(text)) => text.clone(),
        other => panic!("{name}: {other:?}"),
    };
    (events.iter())
        .filter_map(|event| {
            let Event::Notice { message } = event else {
                return None;
            };
            (message.id == apertrust_tools::messages::AUTO_ADJUST_SKIPPED).then_some(message)
        })
        .filter(|message| text(message, "tool") == tool)
        .map(|message| text(message, "why"))
        .collect()
}

/// Colour calibration's controls its auto adjust writes (decision 156).
const ILLUMINANT: [&str; 4] = ["light", "x", "y", "temperature"];

/// Whether `values` hold Colour calibration's illuminant as `expected` writes it.
fn holds_light(values: &Values, expected: &Controls) -> bool {
    (ILLUMINANT.iter())
        .all(|id| expected.get(id) == Some(&control(values, "colour_calibration", id).value))
}

/// C9: Colour calibration's auto adjust (decision 156) writes the light its compute works
/// out of `chroma_grid`'s reading as one step of source Auto, taking the light, so White balance is handed over; a second run writes the
/// same and makes no step; at another Exposure it writes the same again; at another White
/// balance it writes what the reading then gives.
#[test]
fn c9_colour_calibration_s_auto_adjust_writes_what_its_compute_gives_from_the_reading() {
    let (mut driven, path) = open_lit("auto-adjust-cc-light-from-photo", "grey.ARW");
    let expected = light_from_photo(&mut driven, &ColourCalibration).expect("a light found");
    let before = steps(&driven);
    let after = colour_calibrated(&mut driven);
    assert!(holds_light(&after, &expected), "{expected:?}");
    assert_eq!(
        steps_after(&driven, before)
            .iter()
            .map(|(source, tool, _)| (*source, tool.as_str()))
            .collect::<Vec<_>>(),
        [(StepSource::Auto, "colour_calibration")]
    );
    assert!(handed_over(&after));
    assert!(driven.engine.pickers.owed.is_empty());
    assert!(driven.engine.readouts.counting().is_empty());
    // Again: the same, no step.
    let again = colour_calibrated(&mut driven);
    assert!(holds_light(&again, &expected));
    assert_eq!(steps(&driven), before + 1);
    // At another Exposure, the same.
    let events = driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(1.5),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let exposed = colour_calibrated(&mut driven);
    assert!(holds_light(&exposed, &expected));
    // At another White balance, what the reading then gives.
    let events = driven.run([Command::SetControl {
        tool: "white_balance".to_owned(),
        control: "temperature".to_owned(),
        value: ControlValue::Number(3000.0),
        done: true,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let expected = light_from_photo(&mut driven, &ColourCalibration).expect("a light found");
    let moved = colour_calibrated(&mut driven);
    assert!(holds_light(&moved, &expected), "{expected:?}");
    driven.writes();
    remove(&path);
}

/// C9: on a photo with no grey, Colour calibration's auto adjust writes nothing and makes
/// no step, its light left as it was.
#[test]
fn c9_colour_calibration_s_auto_adjust_writes_nothing_where_the_photo_holds_no_grey() {
    let (mut driven, path) = open_lit("auto-adjust-cc-no-grey", "green.ARW");
    let events = driven.run([light("daylight")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = values(&events).clone();
    let steps_before = steps(&driven);
    let (after, told) = colour_calibrated_told(&mut driven);
    for id in ILLUMINANT {
        assert_eq!(
            control(&after, "colour_calibration", id).value,
            control(&before, "colour_calibration", id).value,
            "{id}"
        );
    }
    assert_eq!(steps(&driven), steps_before);
    // Said, with the tool's own reason, though the client asked for no readout.
    assert_eq!(
        skipped(&told, "colour_calibration"),
        [apertrust_tools::processing::colour_calibration::AUTO_ADJUST_NO_NEUTRAL]
    );
    assert!(driven.engine.pickers.owed.is_empty());
    assert_eq!(light_from_photo(&mut driven, &ColourCalibration), None);
    driven.writes();
    remove(&path);
}

/// C9: with White balance off, `temperature` is not planned, so its `chroma_grid` is not
/// counted (its hosting at temperature's place planned): Colour calibration's auto adjust
/// reads nothing, writes nothing and makes no step, and White balance stays off.
#[test]
fn c9_colour_calibration_s_auto_adjust_with_white_balance_off_writes_nothing() {
    let (mut driven, path) = open_lit("auto-adjust-cc-white-balance-off", "grey.ARW");
    let events = driven.run([Command::Enable {
        tool: "white_balance".to_owned(),
        on: false,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let before = values(&events).clone();
    let steps_before = steps(&driven);
    let (after, told) = colour_calibrated_told(&mut driven);
    for id in ILLUMINANT {
        assert_eq!(
            control(&after, "colour_calibration", id).value,
            control(&before, "colour_calibration", id).value,
            "{id}"
        );
    }
    // Said, with the tool's own reason, though the client asked for no readout.
    assert_eq!(
        skipped(&told, "colour_calibration"),
        [apertrust_tools::processing::colour_calibration::AUTO_ADJUST_NO_READING]
    );
    assert!(!enabled(&after, "white_balance"));
    assert_eq!(steps(&driven), steps_before);
    driven.writes();
    remove(&path);
}

/// A binding under [`lit`]'s mosaic, 244 × 182 photosites of 4 bytes, and over the
/// fitted viewport's images.
const UNDER_THE_MOSAIC: u64 = 128 << 10;

/// The session tells a client that White balance's `chroma_grid` reading cannot come as
/// the mosaic is larger than one binding (decision 14), apart from one that cannot come as
/// `temperature` is not planned, White balance off: each told as it starts, and told again
/// where the client asks again.
#[test]
fn a_reading_over_one_binding_is_told_too_large() {
    use apertrust_tools::processing::white_balance::CHROMA_GRID;
    let path = scratch("auto-adjust-wb-too-large").with_file_name("grey.ARW");
    let mut driven = Driven::new(DEFAULTS);
    driven.engine.load = loading(lit);
    driven.engine.limits.binding = UNDER_THE_MOSAIC;
    let events = driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.settle();
    let told = |events: &[Event]| -> Vec<(bool, bool)> {
        (events.iter())
            .filter_map(|event| {
                let Event::Readout(reading) = event else {
                    return None;
                };
                Some((reading.value.is_some(), reading.too_large))
            })
            .collect()
    };
    let asked = |on: bool| {
        let readouts = on.then(|| ReadoutId {
            tool: "white_balance".to_owned(),
            readout: CHROMA_GRID.to_owned(),
        });
        Command::Readouts(readouts.into_iter().collect())
    };
    let white_balance = |on| Command::Enable {
        tool: "white_balance".to_owned(),
        on,
    };
    let events = driven.run([asked(true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(told(&events), [(false, true)], "{events:?}");
    let events = driven.run([white_balance(false)]);
    assert_eq!(told(&events), [(false, false)], "{events:?}");
    let events = driven.run([white_balance(true)]);
    assert_eq!(told(&events), [(false, true)], "{events:?}");
    driven.run([asked(false)]);
    let events = driven.run([asked(true)]);
    assert_eq!(told(&events), [(false, true)], "{events:?}");
    remove(&path);
}

/// White balance's auto adjust with White balance off, on a mosaic larger than one
/// binding: ready, as its run turns the tool on, but its `chroma_grid` reading never
/// comes, so the run leaves the tool as it was and says the photo is too large, never
/// that it worked out nothing.
#[test]
fn a_white_balance_run_over_one_binding_says_the_photo_is_too_large() {
    use apertrust_tools::processing::white_balance::AUTO_ADJUST_TOO_LARGE;
    let path = scratch("auto-adjust-wb-run-too-large").with_file_name("grey.ARW");
    let mut driven = Driven::new(DEFAULTS);
    driven.engine.load = loading(lit);
    driven.engine.limits.binding = UNDER_THE_MOSAIC;
    let events = driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.settle();
    let events = driven.run([Command::Enable {
        tool: "white_balance".to_owned(),
        on: false,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut told = driven.run([auto_adjust(&["white_balance"])]);
    told.extend(driven.computed());
    assert!(failures(&told).is_empty(), "{told:?}");
    assert_eq!(
        skipped(&told, "white_balance"),
        [AUTO_ADJUST_TOO_LARGE],
        "{told:?}"
    );
    remove(&path);
}

/// C9: the light Colour calibration's auto adjust works out of a photo is the light As
/// shot in camera takes from a camera that recorded the light the grey was lit by: on
/// [`lit`]'s `grey-as-shot.ARW`, Light at As shot in camera and the auto adjust agree
/// within 0.002 in darktable's UCS, what the estimate's bins leave.
#[test]
fn c9_colour_calibration_s_auto_adjust_finds_the_light_as_shot_in_camera_names() {
    use apertrust_color::illuminants::xy_to_uv;
    let (mut driven, path) = open_lit("auto-adjust-cc-as-shot", "grey-as-shot.ARW");
    let events = driven.run([light("as_shot")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let xy = |values: &Values| ["x", "y"].map(|id| number(values, "colour_calibration", id));
    let as_shot = xy(values(&events));
    remove(&path);
    let (mut driven, path) = open_lit("auto-adjust-cc-as-shot-adjusted", "grey-as-shot.ARW");
    let calibrated = colour_calibrated(&mut driven);
    remove(&path);
    let found = xy(&calibrated);
    let ([u, v], [au, av]) = (xy_to_uv(found), xy_to_uv(as_shot));

    assert!(
        (u - au).hypot(v - av) <= 0.002,
        "{found:?} against {as_shot:?}"
    );
}

/// C9: the two tools agree (decision 156): on one photo White balance's auto adjust, then
/// Colour calibration's Light chosen again at From White balance, so its follow writes that
/// light's x and y; on another Colour calibration's auto adjust; within 1e-4 in x and y
/// where it wrote Custom, else within the snap's 0.005 in darktable's UCS.
#[test]
fn c9_colour_calibration_s_auto_adjust_agrees_with_white_balance_s() {
    use apertrust_color::illuminants::xy_to_uv;
    let xy = |values: &Values| ["x", "y"].map(|id| number(values, "colour_calibration", id));
    let (mut driven, path) = open_lit("auto-adjust-cc-agrees-wb", "grey.ARW");
    white_balanced(&mut driven);
    let events = driven.run([light("custom"), light("from_white_balance")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let from_white_balance = xy(values(&events));
    remove(&path);
    let (mut driven, path) = open_lit("auto-adjust-cc-agrees-cc", "grey.ARW");
    let calibrated = colour_calibrated(&mut driven);
    remove(&path);
    let found = xy(&calibrated);
    let custom = 7;
    if choice(&calibrated, "colour_calibration", "light") == custom {
        let near = (0..2).all(|c| (found[c] - from_white_balance[c]).abs() <= 1e-4);
        assert!(near, "{found:?} against {from_white_balance:?}");
    } else {
        let ([u, v], [wu, wv]) = (xy_to_uv(found), xy_to_uv(from_white_balance));
        let distance = (u - wu).hypot(v - wv);
        assert!(
            distance <= 0.005,
            "{found:?} against {from_white_balance:?}"
        );
    }
}

/// A client asking for White balance's `chroma_grid` while Colour calibration's auto
/// adjust counts its own: the one count reaches both, so the run writes and the client is
/// sent its reading.
#[test]
fn colour_calibration_s_auto_adjust_and_white_balance_s_readout_share_one_count() {
    use apertrust_tools::processing::white_balance::CHROMA_GRID;
    let (mut driven, path) = open_lit("auto-adjust-cc-shared-count", "grey.ARW");
    driven.run([Command::Readouts(vec![ReadoutId {
        tool: "white_balance".to_owned(),
        readout: CHROMA_GRID.to_owned(),
    }])]);
    driven.engine.readout_readings();
    let before = steps(&driven);
    let mut events = driven.run([auto_adjust(&["colour_calibration"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    events.extend(driven.computed());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        (events.iter()).any(|event| matches!(
            event,
            Event::Readout(reading) if reading.tool == "white_balance" && reading.value.is_some()
        )),
        "the asked reading was not sent: {events:?}"
    );
    assert_eq!(steps(&driven), before + 1);
    remove(&path);
}

/// A command naming both White balance and Colour calibration, whose auto adjusts exclude
/// each other, runs both in the pipeline's order, refusing nothing: White balance first,
/// then Colour calibration, whose compute ends holding the light.
#[test]
fn naming_both_lights_runs_both_and_colour_calibration_ends_holding_the_light() {
    let (mut driven, path) = open_lit("auto-adjust-both-lights", "grey.ARW");
    let before = steps(&driven);
    let mut events = driven.run([auto_adjust(&["colour_calibration", "white_balance"])]);
    events.extend(driven.computed());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(handed_over(values(&events)));
    let made = steps_after(&driven, before);
    let tools: BTreeSet<&str> = made.iter().map(|(_, tool, _)| tool.as_str()).collect();
    assert_eq!(
        tools,
        BTreeSet::from(["colour_calibration", "white_balance"]),
        "{made:?}"
    );
    remove(&path);
}

/// Dynamic range's Fit margin: its default, 10 %, and 40 %.
const FIT_MARGINS: [Option<f32>; 2] = [None, Some(40.0)];

/// Dynamic range's `agx_fit_to_photo` picker read once over `region`, or turned on as an
/// area, so at its default area.
fn fit_to_photo(region: Option<Region>) -> Command {
    let mode = PhotoModeRef::Tool {
        tool: "dynamic_range",
        mode: "agx_fit_to_photo",
    };
    match region {
        Some(region) => Command::PhotoMode(PhotoModeCommand::Once {
            mode,
            region,
            keys: PickKeys::default(),
            settings: Vec::new(),
            channel: None,
        }),
        None => Command::PhotoMode(PhotoModeCommand::On {
            mode,
            area: true,
            keys: PickKeys::default(),
            settings: Vec::new(),
            channel: None,
        }),
    }
}

/// Dynamic range, on AgX, on a fresh synthetic raw at `path`, its Fit margin moved to `margin` where
/// given, then its auto adjust run, or `reading` its picker as `fit_to_photo` says: the
/// values after the first reading.
fn fit_read(path: &Path, margin: Option<f32>, reading: Option<Option<Region>>) -> Values {
    let mut driven = Driven::on_agx(&DYNAMIC_RANGE);
    driven.open(path);
    if let Some(margin) = margin {
        let events = driven.run([Command::SetControl {
            tool: "dynamic_range".to_owned(),
            control: SCALING.to_owned(),
            value: ControlValue::Number(margin),
            done: true,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    let command = match reading {
        Some(region) => fit_to_photo(region),
        None => auto_adjust(&["dynamic_range"]),
    };
    let events = driven.run([command]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    values(&picked).clone()
}

/// A11: Dynamic range's auto adjust (decision 143) writes exactly the White point and Black
/// point (and the subject the picker keeps in their range) that its `agx_fit_to_photo`
/// picker turned on at its default area writes, at Fit margin's default and moved, each
/// margin its own. A pick of the whole photo writes other values on this photo, so the
/// area the two read is what they agree on; and the values are Fit to photo's, not the
/// defaults.
#[test]
fn a11_dynamic_range_s_auto_adjust_writes_what_fit_to_photo_at_its_default_area_writes() {
    let writes = DynamicRange
        .definition()
        .picker("agx_fit_to_photo")
        .unwrap()
        .writes;
    assert!(writes.contains(&WHITE) && writes.contains(&BLACK));
    let mut whites = Vec::new();
    for (at, margin) in FIT_MARGINS.into_iter().enumerate() {
        let adjusting = scratch(&format!("auto-adjust-fit-{at}"));
        let adjusted = fit_read(&adjusting, margin, None);
        let picking = scratch(&format!("auto-adjust-fit-picker-{at}"));
        let picked = fit_read(&picking, margin, Some(None));
        for id in writes {
            assert_eq!(
                control(&adjusted, "dynamic_range", id).value,
                control(&picked, "dynamic_range", id).value,
                "A11: margin {margin:?}, {id}"
            );
        }
        let whole = scratch(&format!("auto-adjust-fit-whole-{at}"));
        let whole = fit_read(&whole, margin, Some(Some(WHOLE)));
        let (white, black) = (
            number(&adjusted, "dynamic_range", WHITE),
            number(&adjusted, "dynamic_range", BLACK),
        );
        assert_ne!(
            white,
            number(&whole, "dynamic_range", WHITE),
            "A11: {margin:?}"
        );
        assert_ne!((white, black), (6.5, -10.0), "A11: margin {margin:?}");
        println!(
            "A11: margin {margin:?}: White point {white} EV, Black point {black} EV, whole photo's \
             White point {} EV",
            number(&whole, "dynamic_range", WHITE)
        );
        whites.push(white);
        remove(&adjusting);
        remove(&picking);
    }
    // The margin scales what the picker reads.
    assert_ne!(whites[0], whites[1], "{whites:?}");
}

/// A12: a Toolbar run of Exposure and Dynamic range, named out of the pipeline's order, is
/// one change, a step of each tool of source Auto in one batch that one Undo takes back
/// whole, and Dynamic range reads the photo after Exposure's write: the values are those
/// of Exposure's auto adjust and then Dynamic range's, two runs one after the other, not
/// Dynamic range's alone.
#[test]
fn a12_exposure_and_dynamic_range_auto_adjust_as_one_change_reading_after_exposure() {
    let path = scratch("auto-adjust-exposure-dynamic-range");
    let mut driven = Driven::on_agx(&EXPOSURE_THEN_DYNAMIC_RANGE);
    let opened = driven.open(&path);
    let before = steps(&driven);
    let events = driven.run([auto_adjust(&["dynamic_range", "exposure"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    assert!(failures(&picked).is_empty(), "{picked:?}");
    let both = values(&picked).clone();
    let made = steps_after(&driven, before);
    let mut tools: Vec<&str> = made.iter().map(|(_, tool, _)| tool.as_str()).collect();
    tools.sort_unstable();
    assert_eq!(tools, ["dynamic_range", "exposure"], "{made:?}");
    assert!(made.iter().all(|(source, ..)| *source == StepSource::Auto));
    assert!(made[0].2.is_some() && made.iter().all(|step| step.2 == made[0].2));
    assert!(!driven.engine.pickers.on());
    // One Undo takes both back.
    let undone = driven.run([Command::Undo]);
    assert!(failures(&undone).is_empty(), "{undone:?}");
    for (tool, id) in [
        ("exposure", "exposure"),
        ("dynamic_range", WHITE),
        ("dynamic_range", BLACK),
    ] {
        assert_eq!(
            control(values(&undone), tool, id).value,
            control(values(&opened), tool, id).value,
            "{tool}.{id}"
        );
    }
    remove(&path);

    let one_then_other = scratch("auto-adjust-exposure-then-dynamic-range");
    let mut driven = Driven::on_agx(&EXPOSURE_THEN_DYNAMIC_RANGE);
    driven.open(&one_then_other);
    let mut last = Vec::new();
    for tool in ["exposure", "dynamic_range"] {
        let events = driven.run([auto_adjust(&[tool])]);
        assert!(failures(&events).is_empty(), "{events:?}");
        last = driven.picked();
    }
    let sequential = values(&last);
    for (tool, id) in [
        ("exposure", "exposure"),
        ("dynamic_range", WHITE),
        ("dynamic_range", BLACK),
    ] {
        assert_eq!(
            control(&both, tool, id).value,
            control(sequential, tool, id).value,
            "{tool}.{id}"
        );
    }
    remove(&one_then_other);
    println!(
        "A12: Dynamic range after Exposure's write: White point {} EV, Black point {} EV",
        number(&both, "dynamic_range", WHITE),
        number(&both, "dynamic_range", BLACK)
    );

    // Dynamic range's alone, without Exposure's write before it, reads another photo.
    let alone = scratch("auto-adjust-dynamic-range-alone");
    let alone = fit_read(&alone, None, None);
    println!(
        "A12: alone: White point {} EV, Black point {} EV",
        number(&alone, "dynamic_range", WHITE),
        number(&alone, "dynamic_range", BLACK)
    );
    assert_ne!(
        number(&both, "dynamic_range", WHITE),
        number(&alone, "dynamic_range", WHITE)
    );
}

impl Driven {
    /// A run's compute's readings, taken in as the thread takes them in between commands,
    /// until no auto adjust is under way: the events they gave.
    fn computed(&mut self) -> Vec<Event> {
        let start = Instant::now();
        let mut events = Vec::new();
        loop {
            events.extend(self.engine.readout_readings());
            events.extend(self.engine.picked());
            self.engine.auto_adjust_computed(&mut events);
            if !self.engine.auto_adjusting() && !self.engine.pickers.pending() {
                return events;
            }
            assert!(start.elapsed() < TEST_WAIT, "no reading");
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

/// Metering's histogram, as a client asks for it.
fn metered() -> Command {
    Command::Readouts(vec![ReadoutId {
        tool: "metering".to_owned(),
        readout: METERED.to_owned(),
    }])
}

/// What Metering works out of the histogram the client asks for now, over the edit as it
/// stands: the level a compute would write.
fn metered_level(driven: &mut Driven) -> f32 {
    // Asked where its reading is current, it is sent again at once; else it comes counted.
    let mut events = driven.run([metered()]);
    let mut reading = None;
    let start = Instant::now();
    while reading.is_none() {
        for event in events.drain(..) {
            if let Event::Readout(read) = event {
                reading = read.value;
            }
        }
        if reading.is_some() {
            break;
        }
        events = driven.engine.readout_readings();
        assert!(start.elapsed() < TEST_WAIT, "no reading");
        std::thread::sleep(POLL_INTERVAL);
    }
    let value = reading.unwrap();
    let readings = [(METERED, &value)];
    let mut values = Controls::new();
    values.set("level", ControlValue::Number(0.0));
    let writes = Metering.apply("meter", &readings, &[], &values, &testing::image());
    writes.expect("it works out a level").number("level")
}

/// A compute's auto adjust (decision 147): the tool turned on, its readout counted though
/// the client asked for none, what it works out written as one step of source Auto, the
/// client's own asks as they were, and one Undo takes it all back.
#[test]
fn a_compute_auto_adjust_reads_its_tool_s_readouts_unasked_and_writes_one_step() {
    let path = scratch("auto-adjust-compute");
    let mut driven = Driven::new(&METERING);
    driven.open(&path);
    driven.writes();
    let before = steps(&driven);
    let events = driven.run([auto_adjust(&["metering"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut events = events;
    events.extend(driven.computed());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        !events.iter().any(|e| matches!(e, Event::Readout(_))),
        "a reading the client did not ask for was sent"
    );
    let after = (events.iter().rev())
        .find_map(|e| matches!(e, Event::Values(_)).then(|| values(std::slice::from_ref(e))))
        .expect("the values");
    assert!(enabled(after, "metering"));
    assert_eq!(
        steps_after(&driven, before)
            .iter()
            .map(|(source, tool, _)| (*source, tool.as_str()))
            .collect::<Vec<_>>(),
        [(StepSource::Auto, "metering")]
    );
    assert!(driven.engine.pickers.owed.is_empty());
    assert!(driven.engine.readouts.counting().is_empty());
    let level = number(after, "metering", "level");
    assert!(level > 0.0, "{level}");
    // The level is what the compute works out of the histogram the render counts.
    let expected = metered_level(&mut driven);
    assert!(
        (level - expected).abs() < 1e-5,
        "{level} against {expected}"
    );
    assert!(saved_through(&driven.writes()).is_some());
    // One Undo takes the tool and its level back whole.
    let undone = driven.run([Command::Undo]);
    let undone = values(&undone);
    assert!(!enabled(undone, "metering"));
    assert_eq!(number(undone, "metering", "level"), 0.0);
    remove(&path);
}

/// A tool already on, whose readout the client asks for: the run writes what its compute
/// works out as one step of its tool, the client's ask stays through it, and the client is
/// sent the reading it asked for, counted again after the pick before it wrote.
#[test]
fn a_compute_auto_adjust_leaves_the_client_s_readouts_asked_and_told() {
    let path = scratch("auto-adjust-compute-asked");
    let mut driven = Driven::new(&LIFTING_THEN_METERING);
    driven.open(&path);
    driven.run([Command::Enable {
        tool: "metering".into(),
        on: true,
    }]);
    driven.run([metered()]);
    driven.engine.readout_readings();
    let before = steps(&driven);
    let mut events = driven.run([auto_adjust(&["lifting", "metering"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    events.extend(driven.computed());
    let told: Vec<_> = (events.iter())
        .filter_map(|event| match event {
            Event::Readout(reading) if reading.tool == "metering" => Some(reading),
            _ => None,
        })
        .collect();
    assert!(
        told.iter().any(|reading| reading.value.is_some()),
        "the asked reading was not sent: {told:?}"
    );
    assert_eq!(driven.engine.readouts.counting().len(), 1);
    assert!(driven.engine.pickers.auto_adjust.is_none());
    let made: Vec<_> = steps_after(&driven, before)
        .into_iter()
        .map(|(source, tool, _)| (source, tool))
        .collect();
    assert_eq!(
        made,
        [
            (StepSource::Auto, "lifting".to_owned()),
            (StepSource::Auto, "metering".to_owned())
        ]
    );
    remove(&path);
}

/// A client that stopped asking for a readout is not sent the run's readings of it.
#[test]
fn a_compute_auto_adjust_sends_nothing_to_a_client_that_stopped_asking() {
    let path = scratch("auto-adjust-compute-stopped");
    let mut driven = Driven::new(&METERING);
    driven.open(&path);
    driven.run([metered()]);
    driven.engine.readout_readings();
    driven.run([Command::Readouts(Vec::new())]);
    let mut events = driven.run([auto_adjust(&["metering"])]);
    events.extend(driven.computed());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        !events.iter().any(|e| matches!(e, Event::Readout(_))),
        "{events:?}"
    );
    remove(&path);
}

/// Readings that never come, the readouts having failed: the tool the run turned on is off
/// again, nothing in the log, and the run over.
#[test]
fn a_compute_whose_readings_never_come_leaves_its_tool_as_it_was() {
    let path = scratch("auto-adjust-compute-failed");
    let mut driven = Driven::new(&METERING);
    driven.open(&path);
    driven
        .engine
        .readouts
        .fail("a test's".to_owned(), &mut Vec::new());
    let before = steps(&driven);
    let events = driven.run([auto_adjust(&["metering"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.computed();
    assert!(!driven.engine.auto_adjusting());
    assert_eq!(steps(&driven), before);
    let open = driven.engine.open.as_mut().unwrap();
    let values = open.values(driven.engine.operations, &driven.engine.tools, 0);
    assert!(!enabled(&values, "metering"));
    remove(&path);
}

/// A compute after a pick reads the render with the pick's write, not the photo as it was:
/// the level equals two runs one after the other, and differs from the compute's alone.
#[test]
fn a_compute_after_a_pick_reads_the_render_with_the_pick_s_write() {
    let level = |runs: &[&[&'static str]]| {
        let path = scratch("auto-adjust-compute-after");
        let mut driven = Driven::new(&LIFTING_THEN_METERING);
        driven.open(&path);
        for run in runs {
            let events = driven.run([auto_adjust(run)]);
            assert!(failures(&events).is_empty(), "{events:?}");
            driven.picked();
            driven.computed();
        }
        remove(&path);
        let open = driven.engine.open.as_mut().unwrap();
        let values = open.values(driven.engine.operations, &driven.engine.tools, 0);
        number(&values, "metering", "level")
    };
    let together = level(&[&["metering", "lifting"]]);
    let sequential = level(&[&["lifting"], &["metering"]]);
    let alone = level(&[&["metering"]]);
    assert!(
        (together - sequential).abs() < 1e-5,
        "{together} against {sequential}"
    );
    assert!(
        (together - alone).abs() > 1e-3,
        "{together} against {alone}"
    );
}

/// A tool that works out nothing is left as it was: on and unchanged where it was on, off
/// again with no step where the run turned it on.
#[test]
fn a_compute_that_works_out_nothing_leaves_its_tool_as_it_was() {
    let path = scratch("auto-adjust-compute-nothing");
    let mut driven = Driven::new(&METERING);
    driven.open(&path);
    let high = Command::SetControl {
        tool: "metering".into(),
        control: "level".into(),
        value: ControlValue::Number(METERED_ENOUGH + 1.0),
        done: true,
    };
    let on = Command::Enable {
        tool: "metering".into(),
        on: true,
    };
    // On, its level high: left on, as it was.
    driven.run([on, high.clone()]);
    let before = steps(&driven);
    let events = driven.run([auto_adjust(&["metering"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.computed();
    assert_eq!(steps(&driven), before);
    remove(&path);

    // Off, its level high: turned on for the readings, then off again, nothing in the log.
    let path = scratch("auto-adjust-compute-nothing-off");
    let mut driven = Driven::new(&METERING);
    driven.open(&path);
    driven.run([high]);
    driven.run([Command::Enable {
        tool: "metering".into(),
        on: false,
    }]);
    let before = steps(&driven);
    let events = driven.run([auto_adjust(&["metering"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.computed();
    let open = driven.engine.open.as_mut().unwrap();
    let values = open.values(driven.engine.operations, &driven.engine.tools, 0);
    assert!(!enabled(&values, "metering"));
    assert_eq!(steps(&driven), before);
    assert!(driven.engine.readouts.counting().is_empty());
    remove(&path);
}

/// A command on the edit before the readings arrive ends the run: the tool turned on for
/// it is off again, the run's readouts dropped, and the readings that come write nothing.
#[test]
fn a_command_on_the_edit_ends_a_compute_waiting_for_its_readings() {
    let path = scratch("auto-adjust-compute-ended");
    let mut driven = Driven::new(&LIFTING_THEN_METERING);
    driven.open(&path);
    let events = driven.run([auto_adjust(&["metering"])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.auto_adjusting());
    let bright = Command::SetControl {
        tool: "lifting".into(),
        control: "brightness".into(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    let events = driven.run([bright]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(!driven.engine.auto_adjusting());
    assert!(driven.engine.readouts.counting().is_empty());
    let late = driven.computed();
    assert!(
        !late.iter().any(|e| matches!(e, Event::Readout(_))),
        "{late:?}"
    );
    let open = driven.engine.open.as_mut().unwrap();
    let values = open.values(driven.engine.operations, &driven.engine.tools, 0);
    assert!(!enabled(&values, "metering"));
    assert_eq!(number(&values, "metering", "level"), 0.0);
    assert_eq!(number(&values, "lifting", "brightness"), 1.0);
    remove(&path);
}
