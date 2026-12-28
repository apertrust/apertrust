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

//! Edits as they are sent: the pending display and the steps it makes.

use super::*;
use apertrust_operations::OPERATIONS;
use apertrust_tools::Base;

/// What the Viewer says over the photo, as another program's change to the
/// history, is a status screen readers hear, its words the panel's.
#[test]
fn the_viewer_s_words_are_a_status_screen_readers_hear() {
    use apertrust_ui::testing::harness;
    use egui_kittest::kittest::Queryable as _;
    let said = "Another program changed the history of IMG.ARW";
    let harness = harness()
        .with_size(egui::vec2(400.0, 300.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(|ui| {
            let slot = ui.max_rect();
            viewer_words(ui, slot, &[said]);
        });
    harness.get_by_role_and_label(egui::accesskit::Role::Status, said);
}

/// A section's changes of several commands, the tone equalizer's release of its bands and
/// its reset of them, go as one `Step { source: You }`, one history step, each change
/// shown as it would be alone.
#[test]
fn changes_of_several_commands_are_sent_as_one_step() {
    let set = |control, value| Change::Set {
        tool: "tone_equalizer",
        control,
        value: ControlValue::Number(value),
        done: true,
    };
    let reset = |control| Change::Reset {
        tool: "tone_equalizer",
        control,
    };
    let changes = vec![
        set("ev_minus_4", 0.5),
        set("ev_minus_5", 0.25),
        reset("ev_minus_8"),
    ];
    let alone: Vec<_> = changes.iter().cloned().map(|c| sent(c).unwrap()).collect();
    let (command, shown) = sent(Change::Step(changes)).unwrap();
    let (commands, each): (Vec<_>, Vec<_>) = alone.into_iter().unzip();
    assert!(matches!(commands[2], Command::ResetControl { .. }));
    assert_eq!(
        command,
        Command::Step {
            source: StepSource::You,
            note: None,
            commands,
        }
    );
    assert_eq!(shown, each.concat());
    assert_eq!(shown.len(), 3);
    // It completes a change, which the save state waits for; a `Step` of a gesture's
    // changes alone does not, as the engine says.
    assert!(completes(&command));
    let dragged = Change::Set {
        tool: "tone_equalizer",
        control: "ev_minus_4",
        value: ControlValue::Number(0.5),
        done: false,
    };
    let (gesture, _) = sent(Change::Step(vec![dragged])).unwrap();
    assert!(!completes(&gesture));
}

/// A change to Twin in [`changes_shown_as_they_are_sent_show_what_the_session_s_edit_will_report`],
/// through a control's row or a coordinate's.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Set(&'static str, f32),
    Reset(&'static str),
    Keep(&'static str, bool),
    ResetTool,
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the session's report built from the edit, then a table of steps, each held to it"
)]
fn changes_shown_as_they_are_sent_show_what_the_session_s_edit_will_report() {
    use apertrust_engine::edit::{self, Edit, Held};
    use apertrust_engine::session::{ControlState, CoordinateState, ToolState};
    use apertrust_tools::testing::{self, Twin};

    let image = testing::image();
    let base = Base::new(OPERATIONS, &image);
    let tools: &[&dyn ProcessingTool] = &[&Twin];
    let definition = Twin.definition();
    let coordinate = |id| definition.coordinate(id).is_some();
    // What the session reports of Twin with `edit` and `held`: each control's value
    // over its default and its mark, each view's coordinates, held or the tool's
    // view of the values, with the mark its controls share.
    let report = |edit: &Edit, held: &Held| {
        let set = edit.tool("twin");
        let defaults = Twin.defaults(&image, &base);
        let controls: Vec<ControlState> = definition
            .controls
            .iter()
            .map(|control| {
                let default = defaults.get(control.id).unwrap().clone();
                let value = set.and_then(|v| v.get(control.id)).cloned();
                ControlState {
                    control: control.id,
                    value: value.unwrap_or_else(|| default.clone()),
                    default,
                    mark: set.and_then(|v| v.mark(control.id)),
                    available: true,
                    options: Vec::new(),
                    range: None,
                    visible: true,
                    label_value: None,
                }
            })
            .collect();
        let mut views = Vec::new();
        for view in definition.views {
            let values = edit.coordinates(held, &Twin, view, &image, &base).unwrap();
            let defaults = edit::default_coordinates(&Twin, view, &image, &base).unwrap();
            let marks: Vec<_> = view
                .controls
                .iter()
                .map(|c| set.and_then(|v| v.mark(c)))
                .collect();
            let mark = marks[0].filter(|_| marks.iter().all(|m| *m == marks[0]));
            let each = view.coordinates.iter().zip(values).zip(defaults);
            views.extend(each.map(|((c, value), default)| CoordinateState {
                view: view.id,
                coordinate: c.id,
                value,
                default,
                mark,
                available: true,
            }));
        }
        let edited = controls.iter().any(|c| c.value != c.default);
        Values {
            tools: vec![ToolState {
                tool: "twin",
                always_on: false,
                off: false,
                enabled: true,
                edited,
                hidden: false,
                view: None,
                controls,
                presets: Vec::new(),
                views,
                computed: Vec::new(),
                readouts: Vec::new(),
                actions: Vec::new(),
                warnings: Vec::new(),
                turned: false,
                stage: None,
                worked: Vec::new(),
                unavailable: Vec::new(),
                notes: Vec::new(),
            }],
            settings: Vec::new(),
            edited,
            through: 0,
            extent: [84, 62],
            live: true,
            styles: Vec::new(),
        }
    };
    // The step on the session's edit, its holds then pruned as after every change.
    let apply = |edit: &mut Edit, held: &mut Held, step: Step| {
        let number = ControlValue::Number;
        let done = match step {
            Step::Set(id, v) if coordinate(id) => {
                edit.set_coordinate(held, &Twin, id, number(v), &image, &base)
            }
            Step::Set(id, v) => edit.set_control(&Twin, id, number(v), &image, &base),
            Step::Reset(id) if coordinate(id) => {
                edit.reset_coordinate(held, &Twin, id, &image, &base)
            }
            Step::Reset(id) => edit.reset_control(&Twin, id),
            Step::Keep(id, kept) if coordinate(id) => edit.keep_coordinate(&Twin, id, kept),
            Step::Keep(id, kept) => edit.keep(&Twin, id, kept),
            Step::ResetTool => {
                edit.reset_tool(&Twin);
                Ok(())
            }
        };
        done.unwrap();
        held.prune(edit);
    };
    // The step as the app sends it.
    let pending = |step: Step| {
        let tool = "twin";
        match step {
            Step::Set(control, v) => Pending::Control {
                tool,
                control,
                value: ControlValue::Number(v),
            },
            Step::Reset(control) => Pending::Reset { tool, control },
            Step::Keep(control, kept) => Pending::Keep {
                tool,
                control,
                kept,
            },
            Step::ResetTool => Pending::ResetTool { tool },
        }
    };
    // x through its own row, then the pair, then the mix, which moves the pair, and
    // back: a coordinate reset with the other held, released and kept, x reset, both
    // of the pair's back, which resets x and y and moves the mix, then the tool.
    let steps = [
        Step::Set("x", 30.0),
        Step::Set("sum", 110.0),
        Step::Set("sum", 111.0),
        Step::Set("u", 200.0),
        Step::Set("v", 12.0),
        Step::Reset("difference"),
        Step::Keep("sum", false),
        Step::Keep("u", true),
        Step::Reset("x"),
        Step::Reset("sum"),
        Step::Reset("difference"),
        Step::Set("u", 150.0),
        Step::ResetTool,
    ];
    let (mut edit, mut held) = (Edit::default(), Held::default());
    // As `App::pend` shows each change once over the values as they are; and as it
    // did before, showing every pending change again over values that held them.
    let mut sent = report(&edit, &held);
    let (mut again, mut every) = (sent.clone(), Vec::new());
    let mut wrong = None;
    for (number, step) in (1..).zip(steps) {
        apply(&mut edit, &mut held, step);
        let expected = report(&edit, &held);
        let change = pending(step);
        show(&mut sent, &change, tools, &image);
        assert_eq!(sent.tools, expected.tools, "after {step:?}");
        every.push((number, change));
        again = reported(again, &mut every, tools, &image);
        if wrong.is_none() && again.tools != expected.tools {
            wrong = Some(step);
        }
    }
    // Showing them again starts the second step of the sum from where showing x
    // again moved the pair.
    assert_eq!(wrong, Some(Step::Set("sum", 111.0)));
}

/// White Balance's temperature and tint read the camera's matrix (decision 27): a
/// drag shows the coefficients the session will write, through the image context the
/// session's `Photo` carries, not the sRGB matrix a photo's size alone would give.
#[test]
fn a_temperature_dragged_shows_the_coefficients_the_camera_s_matrix_gives() {
    use apertrust_engine::session::{ControlState, CoordinateState, ToolState};
    use apertrust_tools::processing::white_balance::{COEFFICIENTS, WhiteBalance};
    use apertrust_tools::testing;

    // The synthetic raw with a Canon EOS 40D's matrix, far from sRGB's.
    let mut image = testing::image();
    let matrix = [
        [6071.0, -747.0, -856.0],
        [-7653.0, 15365.0, 2441.0],
        [-2025.0, 2553.0, 7315.0],
    ];
    image.camera.as_mut().unwrap().xyz_to_camera =
        Some(matrix.map(|row: [f32; 3]| row.map(|v| v / 10000.0)));
    let photo = PhotoState::Open(Box::new(Photo {
        path: PathBuf::from("40D.CR2"),
        open: 1,
        camera: String::new(),
        width: 84,
        height: 62,
        view_only: None,
        exposure_time: None,
        aperture: None,
        focal_length: None,
        exif: Box::default(),
        format: "ARW".to_owned(),
        file_size: 0,
        sensor: [0, 0],
        image: Box::new(image.clone()),
    }));
    assert_eq!(photo.image(), image);

    // White Balance at its defaults, as the session reports it.
    let definition = WhiteBalance.definition();
    let defaults = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    let view = &definition.views[0];
    let viewed = WhiteBalance.view(view.id, &defaults, &image).unwrap();
    let report = Values {
        tools: vec![ToolState {
            tool: definition.tool.id,
            always_on: definition.always_on,
            off: false,
            enabled: true,
            edited: false,
            hidden: false,
            view: None,
            controls: definition
                .controls
                .iter()
                .map(|control| {
                    let value = defaults.get(control.id).unwrap().clone();
                    ControlState {
                        control: control.id,
                        value: value.clone(),
                        default: value,
                        mark: None,
                        available: true,
                        options: Vec::new(),
                        range: None,
                        visible: true,
                        label_value: None,
                    }
                })
                .collect(),
            presets: Vec::new(),
            views: view
                .coordinates
                .iter()
                .zip(&viewed)
                .map(|(coordinate, &value)| CoordinateState {
                    view: view.id,
                    coordinate: coordinate.id,
                    value,
                    default: value,
                    mark: None,
                    available: true,
                })
                .collect(),
            computed: Vec::new(),
            readouts: Vec::new(),
            actions: Vec::new(),
            warnings: Vec::new(),
            turned: false,
            stage: None,
            worked: Vec::new(),
            unavailable: Vec::new(),
            notes: Vec::new(),
        }],
        settings: Vec::new(),
        edited: false,
        through: 0,
        extent: [84, 62],
        live: true,
        styles: Vec::new(),
    };
    let tools: &[&dyn ProcessingTool] = &[&WhiteBalance];
    let drag = Pending::Control {
        tool: definition.tool.id,
        control: "temperature",
        value: ControlValue::Number(5000.0),
    };
    let shown = |image: &ImageContext| {
        let mut values = report.clone();
        show(&mut values, &drag, tools, image);
        let controls = &values.tools[0].controls;
        COEFFICIENTS.map(|id| {
            let shown = controls.iter().find(|c| c.control == id).unwrap();
            (shown.value.clone(), shown.mark)
        })
    };
    let expected = WhiteBalance
        .unview(view.id, &[5000.0, viewed[1]], &image)
        .unwrap();
    let through_the_camera = shown(&photo.image());
    for (id, (value, mark)) in COEFFICIENTS.iter().zip(&through_the_camera) {
        assert_eq!((Some(value), *mark), (expected.get(id), Some(Mark::Kept)));
    }
    // The photo's size alone reads the coefficients through sRGB's matrix instead.
    assert_ne!(through_the_camera, shown(&ImageContext::full(84, 62)));
}
