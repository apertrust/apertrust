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

use apertrust_engine::session::{ControlState, CoordinateState, PickerRef, PresetState, ToolState};
use apertrust_plugin::ImageContext;
use apertrust_tools::processing::agx::Agx;
use apertrust_tools::processing::colour_balance_rgb::ColourBalanceRgb;
use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::processing::colour_equalizer::ColourEqualizer;
use apertrust_tools::processing::demosaic::Demosaic;
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::highlight_reconstruction::HighlightReconstruction;
use apertrust_tools::processing::input_colour_profile::InputColourProfile;
use apertrust_tools::processing::output_colour_profile::OutputColourProfile;
use apertrust_tools::processing::rgb_primaries::RgbPrimaries;
use apertrust_tools::processing::tone_curve::{self, ToneCurve};
use apertrust_tools::processing::tone_equalizer::{self, ToneEqualizer};
use apertrust_tools::processing::vignetting::Vignetting;
use apertrust_tools::processing::white_balance::WhiteBalance;
use apertrust_tools::testing::{self, Sample, Twin};
use apertrust_tools::{
    ChoiceStyle, ControlKind, Group, GroupKind, Moment, PickerKind, ProcessingDefinition,
    ProcessingTool, PublishedValues, Reset, Row, Slider, ToolDefinition, check, messages,
};
use apertrust_ui::components::Marker;
use apertrust_ui::i18n::Args;
use apertrust_ui::{Builtin, Locale, Theme, Translator, popup, theme, translator};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::curves::equalizer_curve;
use super::header::{Head, about, enable_said};
use super::line_rows::{action_writes, published};
use super::page::draw_row;
use super::picker_rows::{PICKING, Pickers};
use super::processing::{Page, label_value, section, slider_row};
use super::*;
use crate::actions;
use crate::mirror::pending::{Pending, control, control_mut, values};

use crate::pickers::Picked;
use crate::settings::ToolSettings;
use apertrust_engine::session::{ActionState, WarningState};

/// The point `at` of the way along a slider's `track`, as the marker travels it: short of
/// each end by the marker's stop (decision 75).
fn along(track: egui::Rect, at: f32) -> egui::Pos2 {
    let travel = Marker::default().travel(track.x_range());
    pos2(travel.min + travel.span() * at, track.center().y)
}

/// A tool's controls at their definition's defaults, as the session reports them
/// for an untouched photo, the sample photo.
fn untouched(tool: &dyn ProcessingTool) -> ToolState {
    let definition = tool.definition();
    let mut state = ToolState {
        tool: definition.tool.id,
        always_on: definition.always_on,
        off: definition.switched,
        enabled: !definition.switched,
        edited: false,
        hidden: false,
        controls: definition
            .controls
            .iter()
            .map(|control| ControlState {
                control: control.id,
                value: control.default(),
                default: control.default(),
                mark: None,
                available: true,
                options: tool.options(control.id, &testing::image()),
                range: tool.range(control.id, &definition.defaults()),
                visible: tool.visible(control.id, &testing::image()),
                label_value: tool.label_value(control.id, &testing::image()),
            })
            .collect(),
        presets: Vec::new(),
        views: views(tool),
        computed: Vec::new(),
        readouts: Vec::new(),
        actions: Vec::new(),
        warnings: Vec::new(),
    };
    state.presets = presets(tool, &state);
    report_availability(tool, &mut state);
    report_readouts(tool, &mut state);
    state
}

/// Each readout of the tool's lines of pickers as the session reports it for the values
/// `state` shows on the sample photo.
fn report_readouts(tool: &dyn ProcessingTool, state: &mut ToolState) {
    let (image, values) = (testing::image(), values(state));
    state.readouts = (tool.definition().readouts())
        .map(|readout| apertrust_engine::session::ReadoutState {
            id: readout.id,
            readout: tool.readout(readout.id, &values, &image),
        })
        .collect();
}

/// Each control's availability as the session reports it for the values `state`
/// shows on the sample photo: what the tool says, never for a control not ported.
fn report_availability(tool: &dyn ProcessingTool, state: &mut ToolState) {
    let (image, values) = (testing::image(), values(state));
    for (control, shown) in tool.definition().controls.iter().zip(&mut state.controls) {
        shown.available = !control.unported && tool.available(control.id, &values, &image);
    }
    state.warnings = (tool.definition().warnings().into_iter())
        .map(|id| WarningState {
            id,
            on: tool.warning(id, &values, &image),
        })
        .collect();
    state.actions = (tool.definition().action_ids().into_iter())
        .map(|(id, unported)| ActionState {
            id,
            available: !unported && tool.available(id, &values, &image),
        })
        .collect();
}

/// A header's tooltip: a utility edits nothing and says what it measures, whatever
/// facts it is given; darktable's tool has its rows; a tool that is not darktable's
/// has its sentence alone.
#[test]
fn a_header_s_tooltip_tells_utilities_darktable_s_tools_and_others_apart() {
    let words = Translator::new(apertrust_ui::Locale::EnGb);
    let scopes = about(&words, "scopes", None);
    assert_eq!(scopes.kind.as_deref(), Some("Edits nothing of its own"));
    assert_eq!(
        scopes.place,
        Some(parts::Place::Measures("The finished picture".to_owned()))
    );
    assert_eq!(scopes.facts, None);
    let history = about(&words, "history", Exposure.definition().facts.as_ref());
    assert_eq!(history.kind.as_deref(), Some("Edits nothing of its own"));
    assert_eq!((history.place, history.facts), (None, None));

    let exposure = about(&words, "exposure", Exposure.definition().facts.as_ref());
    assert_eq!(
        exposure.kind.as_deref(),
        Some("Fixes a problem and shapes the look")
    );
    assert_eq!(
        exposure.place,
        Some(parts::Place::WorksOn("The light as captured".to_owned()))
    );
    assert_eq!(
        exposure.facts.map(|lines| lines[1].clone()).as_deref(),
        Some("linear, RGB")
    );

    let sample = about(&words, "sample", Sample.definition().facts.as_ref());
    assert_eq!(sample.description, words.text("tool-sample-description"));
    assert_eq!(
        (sample.kind, sample.place, sample.facts),
        (None, None, None)
    );
}

/// The tool's views' coordinates at its defaults, as the session reports them for
/// an untouched photo.
fn views(tool: &dyn ProcessingTool) -> Vec<CoordinateState> {
    let image = testing::image();
    let defaults = tool.defaults(&image);
    let mut views = Vec::new();
    for view in tool.definition().views {
        let coordinates = tool.view(view.id, &defaults, &image).unwrap();
        for (coordinate, value) in view.coordinates.iter().zip(coordinates) {
            views.push(CoordinateState {
                view: view.id,
                coordinate: coordinate.id,
                value,
                default: value,
                mark: None,
                available: true,
            });
        }
    }
    views
}

/// What the app shows of a change it sends until a report includes it, if anything.
fn pending(change: &Change) -> Option<Pending> {
    Some(match *change {
        Change::Set {
            tool,
            control,
            ref value,
            ..
        } => Pending::Control {
            tool,
            control,
            value: value.clone(),
        },
        Change::Reset { tool, control } => Pending::Reset { tool, control },
        Change::Keep {
            tool,
            control,
            kept,
        } => Pending::Keep {
            tool,
            control,
            kept,
        },
        Change::ResetTool { tool } => Pending::ResetTool { tool },
        Change::Enable { tool, on } => Pending::Enable { tool, on },
        _ => return None,
    })
}

/// The tool's preset rows while its controls hold what `state` shows, as the
/// session reports them for the sample photo, which records no exposure bias.
fn presets(tool: &dyn ProcessingTool, state: &ToolState) -> Vec<PresetState> {
    let image = testing::image();
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    tool.definition()
        .preset_rows
        .iter()
        .map(|row| PresetState {
            preset: row.id,
            matching: tool.matching(row.id, &values, &image),
            // As the session lists them: an option that turns a picker on among them,
            // and one the tool's memory as the photo opens gives.
            available: row
                .options
                .iter()
                .copied()
                .filter(|option| {
                    let memory = tool.remember(Moment::Opened, &Controls::new(), &values, &image);
                    row.pickers.iter().any(|(id, _)| id == option)
                        || tool.preset(row.id, option, &image).is_some()
                        || tool.recall(row.id, option, &memory, &image).is_some()
                })
                .collect(),
        })
        .collect()
}

/// The sample photo with a camera bias of −⅔ EV and 1 EV held back by a
/// highlight-preserving mode, which Exposure's camera rows act on (decision 88).
fn camera_photo() -> ImageContext {
    let mut image = testing::image();
    let camera = image.camera.as_mut().expect("a raw's");
    camera.exposure_bias = -2.0 / 3.0;
    camera.highlight_preservation = 1.0;
    image
}

/// `state` as the session reports it on `image`: each row shown or hidden, the values
/// after their labels, and what each can change, as the tool says for that photo.
fn on_photo(tool: &dyn ProcessingTool, state: &mut ToolState, image: &ImageContext) {
    let values = values(state);
    for (definition, control) in tool.definition().controls.iter().zip(&mut state.controls) {
        control.visible = tool.visible(control.control, image);
        control.label_value = tool.label_value(control.control, image);
        control.options = tool.options(control.control, image);
        // As the session reports it: a choice the photo lists only the held option of
        // is unavailable too (decision 30).
        control.available = !definition.unported
            && tool.available(control.control, &values, image)
            && !check::lists_only(definition, &control.options, &control.value);
    }
}

fn set(state: &mut ToolState, id: &str, value: ControlValue, mark: Option<Mark>) {
    let shown = state.controls.iter_mut().find(|c| c.control == id).unwrap();
    shown.value = value;
    shown.mark = mark;
    state.edited = state.controls.iter().any(|c| c.value != c.default);
}

/// One tool's section and what it reported, its values changed as the app's mirror
/// shows them before the engine reports ([`Pending::show`]), an option of a preset row
/// applied and its preset rows reported each frame as the session would, its groups
/// opened and closed as the app's shell keeps them.
struct Panel {
    tool: &'static dyn ProcessingTool,
    state: ToolState,
    open: bool,
    panels: Panels,
    groups: BTreeMap<&'static str, bool>,
    changes: Vec<Change>,
    /// The picker on, and why the pickers cannot be pressed.
    on: Option<PickerRef>,
    why: Option<&'static str>,
    /// ⋯'s entries, as the shell gives them; none by default.
    options: Vec<popup::Entry>,
    /// Whether the photo takes edits; true by default.
    editable: bool,
}

fn panel(tool: &'static dyn ProcessingTool, state: ToolState) -> Harness<'static, Panel> {
    Harness::builder()
        .with_size(egui::vec2(400.0, 300.0))
        // Frames a sixtieth of a second apart, so two clicks make a double-click.
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, panel: &mut Panel| {
                panel.state.presets = presets(panel.tool, &panel.state);
                let groups = |group: &str| panel.groups.get(group).copied().unwrap_or(GROUP_OPEN);
                // Sample's pickers, and White balance's, which Settings turns on.
                let pickers = Pickers {
                    drawn: &["sample", "temperature"],
                    on: panel.on,
                    enabled: panel.why.is_none(),
                    why: panel.why,
                    ..Pickers::NONE
                };
                let changes = section(
                    ui,
                    panel.tool,
                    &panel.state,
                    Head {
                        open: panel.open,
                        options: panel.options.clone(),
                        enabled: true,
                        ..Head::default()
                    },
                    &panel.panels,
                    &groups,
                    panel.editable,
                    None,
                    &pickers,
                );
                for change in &changes {
                    panel.panels.apply(change);
                    if matches!(change, Change::Toggle { .. }) {
                        panel.open = !panel.open;
                    }
                    let shown: Vec<Pending> = match change {
                        Change::Step(changes) => changes.iter().filter_map(pending).collect(),
                        change => pending(change).into_iter().collect(),
                    };
                    for pending in shown {
                        pending.show(panel.tool, &mut panel.state, &testing::image());
                    }
                    match change {
                        Change::Group { group, .. } => {
                            let open = panel.groups.entry(group).or_insert(GROUP_OPEN);
                            *open = !*open;
                        }
                        Change::ApplyPreset { preset, option, .. } => {
                            let image = testing::image();
                            let tool = panel.tool;
                            let memory = tool.remember(
                                Moment::Opened,
                                &Controls::new(),
                                &values(&panel.state),
                                &image,
                            );
                            let values = (tool.preset(preset, option, &image))
                                .or_else(|| tool.recall(preset, option, &memory, &image))
                                .unwrap();
                            let row = panel.tool.definition().preset(preset).unwrap();
                            for control in row.controls {
                                let value = values.get(control).unwrap().clone();
                                set(&mut panel.state, control, value, Some(Mark::Kept));
                            }
                        }
                        _ => {}
                    }
                }
                panel.changes.extend(changes);
            },
            Panel {
                tool,
                state,
                // Opened, as the person would, to show its page: every processing
                // tool is closed at first (`ToolDefinition::open_at_first`).
                open: true,
                panels: Panels::default(),
                groups: BTreeMap::new(),
                changes: Vec::new(),
                on: None,
                why: None,
                options: Vec::new(),
                editable: true,
            },
        )
}

#[test]
fn dragging_a_slider_sets_its_control_and_its_release_is_done() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.run();
    let track = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect();
    // The track spans darktable's soft range, −3 to +4 EV.
    let at = along(track, 0.75);
    harness.drag_at(at);
    harness.run();
    harness.drop_at(at);
    harness.run();
    let set = |done| Change::Set {
        tool: "exposure",
        control: "exposure",
        value: ControlValue::Number(2.25),
        done,
    };
    assert_eq!(harness.state().changes, [set(false), set(true)]);
    // Screen readers hear the value with its unit.
    let node = harness.get_by_role_and_label(Role::Slider, "Exposure");
    assert_eq!(node.accesskit_node().value().as_deref(), Some("+2.250 EV"));
}

/// Drags `name`'s track at `at`, a fraction of its width, and returns the value it
/// sent on release.
fn drag_to(harness: &mut Harness<'static, Panel>, name: &str, at: f32) -> ControlValue {
    let track = harness.get_by_role_and_label(Role::Slider, name).rect();
    let at = along(track, at);
    harness.drag_at(at);
    harness.run();
    harness.drop_at(at);
    harness.run();
    match harness.state().changes.last() {
        Some(Change::Set {
            value, done: true, ..
        }) => value.clone(),
        other => panic!("{other:?}"),
    }
}

/// Types `text` into the slider `name`'s value field as the keyboard does: Enter on its
/// focused track opens the field, its number selected, then Enter sets it.
fn type_into(harness: &mut Harness<'_, Panel>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::Slider, name).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

#[test]
fn a_track_spans_darktable_s_soft_range_and_a_typed_value_reaches_the_range() {
    // Global vibrance holds ±100 % and its track spans darktable's ±50 %.
    let name = "Global vibrance";
    let mut harness = panel(&ColourBalanceRgb, untouched(&ColourBalanceRgb));
    harness.run();
    let percent = |value| ControlValue::Number(value);
    assert_eq!(drag_to(&mut harness, name, 1.0), percent(50.0));
    assert_eq!(drag_to(&mut harness, name, 0.75), percent(25.0));
    // Screen readers are told the range a value may hold.
    let node = harness.get_by_role_and_label(Role::Slider, name);
    let node = node.accesskit_node();
    assert_eq!(
        (node.min_numeric_value(), node.max_numeric_value()),
        (Some(-100.0), Some(100.0))
    );
    // A typed value beyond the soft range reaches the range, and the track widens to
    // show it: from −50 % to 80 %, so three quarters of it is 47.5 %.
    type_into(&mut harness, name, "80");
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Set {
            tool: "colorbalancergb",
            control: "vibrance",
            value: percent(80.0),
            done: true,
        })
    );
    assert_eq!(drag_to(&mut harness, name, 0.75), percent(47.5));
    // It keeps that span, as darktable's does, until the row is reset.
    assert_eq!(drag_to(&mut harness, name, 1.0), percent(80.0));
    harness.get_by_role_and_label(Role::Slider, name).focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(drag_to(&mut harness, name, 1.0), percent(50.0));
    // Typed beyond the range, it stops at the range's end.
    type_into(&mut harness, name, "150");
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Set {
            tool: "colorbalancergb",
            control: "vibrance",
            value: percent(100.0),
            done: true,
        })
    );
}

#[test]
fn delete_or_a_double_click_resets_a_control() {
    let mut state = untouched(&Exposure);
    set(
        &mut state,
        "exposure",
        ControlValue::Number(1.0),
        Some(Mark::Kept),
    );
    let mut harness = panel(&Exposure, state);
    harness.run();
    harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    let reset = Change::Reset {
        tool: "exposure",
        control: "exposure",
    };
    assert_eq!(harness.state().changes, std::slice::from_ref(&reset));

    // Set again, then two clicks on the track a frame apart.
    set(
        &mut harness.state_mut().state,
        "exposure",
        ControlValue::Number(1.0),
        Some(Mark::Kept),
    );
    harness.state_mut().changes.clear();
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::Slider, "Exposure")
            .click();
        harness.step();
    }
    harness.run();
    assert_eq!(harness.state().changes.last(), Some(&reset));
}

#[test]
fn a_key_step_finer_than_the_row_shows_moves_by_its_last_decimal() {
    // Sample's brightness steps by 0.01 and shows two decimals; Sample has no
    // messages, so its words are its message ids.
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    harness
        .get_by_role_and_label(Role::Slider, "tool-sample-control-brightness-full")
        .focus();
    harness.run();
    // Ctrl steps a tenth of 0.01, under the two decimals the row shows: it moves by
    // 0.01, darktable's `min_visible`, rather than by nothing that would show.
    harness.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, Key::ArrowRight);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    harness.run();
    let set = |value| Change::Set {
        tool: "sample",
        control: "brightness",
        value: ControlValue::Number(value),
        done: true,
    };
    assert_eq!(harness.state().changes, [set(0.01), set(0.11)]);
    // A value is still rounded to the decimals shown before it is sent.
    assert_eq!(shown_as(0.0004, 3, -0.1, 0.1), 0.0);
    assert_eq!(shown_as(0.0126, 2, -4.0, 4.0), 0.01);
    assert_eq!(shown_as(9.0, 2, -4.0, 4.0), 4.0);
}

/// A run of notches over a tool's slider, Ctrl with the wheel while it scrolls the Tools
/// panel, is completed changes of one control, as its keys' are, which the session's
/// history merges into one step (decision 78; the engine's
/// `quick_changes_to_one_control_merge_into_one_step`); a plain scroll changes nothing.
#[test]
fn a_run_of_notches_is_completed_changes_of_one_control() {
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    harness
        .get_by_role_and_label(Role::Slider, "tool-sample-control-brightness-full")
        .hover();
    harness.run();
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    for held in [Modifiers::NONE, ctrl, ctrl, ctrl] {
        let event = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: held,
        };
        harness.event_modifiers(event, held);
        harness.run_steps(4);
    }
    let set = |value| Change::Set {
        tool: "sample",
        control: "brightness",
        value: ControlValue::Number(value),
        done: true,
    };
    assert_eq!(harness.state().changes, [set(0.01), set(0.02), set(0.03)]);
}

#[test]
fn the_marker_keeps_and_the_header_resets_the_tool() {
    // The black level moved, so ↺ has the person's changes to undo (decision 115).
    let mut state = untouched(&Exposure);
    set(&mut state, "black_level", ControlValue::Number(0.01), None);
    let mut harness = panel(&Exposure, state);
    harness.run();
    harness.get_by_label("Keep Exposure").click();
    harness.run();
    harness.get_by_label("Reset Exposure").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [
            Change::Keep {
                tool: "exposure",
                control: "exposure",
                kept: true
            },
            Change::ResetTool { tool: "exposure" }
        ]
    );
}

/// A click on the header opens or closes the section, and says whether Shift was held,
/// which does the opposite of Open one processing tool at a time; Shift+Return or Shift+Space
/// on the focused header as Shift-click.
#[test]
fn the_header_s_toggle_says_whether_shift_was_held() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .click();
    harness.run();
    (harness.get_by_role_and_label(Role::Button, "Exposure"))
        .click_modifiers(egui::Modifiers::SHIFT);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
    harness.run();
    let toggle = |shift| Change::Toggle {
        tool: "exposure",
        shift,
    };
    assert_eq!(
        harness.state().changes,
        [toggle(false), toggle(true), toggle(true)]
    );
}

/// A choice row has the kept marker a slider row has (decision 42): Highlight
/// reconstruction's Method, kept once set, released by a click on its marker and kept
/// again by another, the marker following at once as the session will.
#[test]
fn a_choice_row_s_marker_releases_and_keeps_its_control() {
    let mut kept = untouched(&HighlightReconstruction);
    set(&mut kept, "mode", ControlValue::Choice(0), Some(Mark::Kept));
    let mut harness = panel(&HighlightReconstruction, kept);
    harness.run();
    let marked = |harness: &Harness<'_, Panel>| {
        let marker = harness.get_by_role_and_label(Role::Button, "Keep Method");
        marker.accesskit_node().toggled()
    };
    assert_eq!(marked(&harness), Some(Toggled::True));
    harness.get_by_label("Keep Method").click();
    harness.run();
    assert_eq!(marked(&harness), Some(Toggled::False));
    harness.get_by_label("Keep Method").click();
    harness.run();
    let keep = |kept| Change::Keep {
        tool: "highlights",
        control: "mode",
        kept,
    };
    assert_eq!(harness.state().changes, [keep(false), keep(true)]);
    // Still the combo box it was, which a click on its marker never opens.
    harness.get_by_role_and_label(Role::ComboBox, "Method");
    assert!(harness.query_by_label("Clip highlights").is_none());
}

/// With no presets folder given and no ⋯ entries, as with no user data folder, the
/// presets and options buttons are drawn disabled and do nothing; there is no Auto.
#[test]
fn without_a_presets_folder_or_options_both_are_disabled_and_there_is_no_auto() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.run();
    for name in ["Exposure presets", "Exposure options"] {
        let button = harness.get_by_label(name);
        assert!(button.accesskit_node().is_disabled(), "{name}");
        button.click();
        harness.run();
    }
    assert!(harness.state().changes.is_empty());
    // A tool's header draws no Auto yet.
    assert!(harness.query_by_label("Auto").is_none());
}

/// `tool`'s section with ⋯ holding what the shell gives it (`menus::options`), the
/// actions all able to run, and ⋯ opened.
fn options_opened(tool: &'static dyn ProcessingTool, state: ToolState) -> Harness<'static, Panel> {
    let mut harness = panel(tool, state);
    let ctx = harness.ctx.clone();
    let keymap = actions::Keymap::defaults(ctx.os());
    let id = tool.definition().tool.id;
    let state = crate::testing::actions::everything();
    harness.state_mut().options = crate::menus::options(&ctx, id, &keymap, &state);
    harness.run();
    let title = translator(&ctx).text(&messages::title(id));
    (harness.get_by_role_and_label(Role::Button, &format!("{title} options"))).click();
    harness.run();
    harness
}

/// A processing tool's ⋯ (decision 91): the app's Reset first, enabled as ↺ is and
/// running as it does, then Copy Settings and Paste Settings, drawn disabled with
/// their tip until they are built.
#[test]
fn a_tool_s_options_hold_reset_then_copy_and_paste_settings() {
    let mut edited = untouched(&Exposure);
    set(&mut edited, "exposure", ControlValue::Number(1.0), None);
    let mut harness = options_opened(&Exposure, edited);
    let top = |h: &Harness<'_, Panel>, words: &str| {
        h.get_by_role_and_label(Role::MenuItem, words).rect().top()
    };
    assert!(top(&harness, "Reset") < top(&harness, "Copy Settings"));
    assert!(top(&harness, "Copy Settings") < top(&harness, "Paste Settings"));
    for words in ["Copy Settings", "Paste Settings"] {
        let item = harness.get_by_role_and_label(Role::MenuItem, words);
        assert!(item.accesskit_node().is_disabled(), "{words}");
        item.hover();
        // Past the tooltip's delay, at a sixtieth of a second a frame.
        harness.run_steps(60);
        harness.get_by_label("Coming in a later version");
        harness.get_by_role_and_label(Role::MenuItem, words).click();
        harness.run();
    }
    assert!(harness.state().changes.is_empty());
    let reset = harness.get_by_role_and_label(Role::MenuItem, "Reset");
    assert!(!reset.accesskit_node().is_disabled());
    reset.click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ResetTool { tool: "exposure" }]
    );
    // A tool holding none of the person's changes has nothing to reset (decision 115),
    // a switched one off or one on by default at its defaults: ⋯'s Reset is disabled,
    // as ↺ is.
    let harness = options_opened(&Exposure, untouched(&Exposure));
    let reset = harness.get_by_role_and_label(Role::MenuItem, "Reset");
    assert!(reset.accesskit_node().is_disabled());
    let mut harness = options_opened(&Vignetting, untouched(&Vignetting));
    let header = harness.get_by_role_and_label(Role::Button, "Reset Vignetting");
    assert!(header.accesskit_node().is_disabled());
    let reset = harness.get_by_role_and_label(Role::MenuItem, "Reset");
    assert!(reset.accesskit_node().is_disabled());
    reset.click();
    harness.run();
    assert!(harness.state().changes.is_empty());
}

#[test]
fn switching_tabs_shows_the_other_tab_s_rows() {
    let mut harness = panel(&ColourCalibration, untouched(&ColourCalibration));
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Green, input R")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Tab, "G").click();
    harness.run();
    // G is the third of darktable's tabs, after CAT and R.
    assert_eq!(
        harness.state().changes,
        [Change::Tab {
            tool: "channelmixerrgb",
            tab: 2
        }]
    );
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Red, input R")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Slider, "Green, input R");
    harness.get_by_role_and_label(Role::Switch, "Green, normalise channels");
}

#[test]
fn exposure_is_the_board_s_page_on_one_tab() {
    let mut state = untouched(&Exposure);
    on_photo(&Exposure, &mut state, &camera_photo());
    let mut harness = panel(&Exposure, state);
    harness.run();
    assert!(harness.query_by_role(Role::Tab).is_none());
    // Mode is a Manual | Automatic switch (decision 88), both live on a raw.
    harness.get_by_role_and_label(Role::RadioGroup, "Mode");
    for option in ["Manual", "Automatic"] {
        let node = harness.get_by_role_and_label(Role::RadioButton, option);
        assert!(!node.accesskit_node().is_disabled(), "{option}");
    }
    // The camera's rows, with their values on the photo, heard after their names
    // (decision 88).
    for name in [
        "Compensate camera exposure −⅔ EV",
        "Highlight preservation mode +1.0 EV",
    ] {
        harness.get_by_role_and_label(Role::Switch, name);
    }
    for name in ["Exposure", "Black level correction"] {
        harness.get_by_role_and_label(Role::Slider, name);
    }
    // Picker target, a combo box, in place of the area exposure mapping, and
    // Lightness hidden while Middle grey, the default, is chosen (decision 88).
    let target = harness.get_by_role_and_label(Role::ComboBox, "Picker target");
    assert_eq!(
        target.accesskit_node().value().as_deref(),
        Some("Middle grey")
    );
    for gone in ["Area exposure mapping", "Area mode", "Target lightness"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone}");
    }
    // The camera's rows first, as darktable's stack has them, then Exposure and
    // Picker target right under it.
    let top = |role, name| harness.get_by_role_and_label(role, name).rect().top();
    assert!(
        top(Role::Switch, "Highlight preservation mode +1.0 EV") < top(Role::Slider, "Exposure")
    );
    assert!(top(Role::Slider, "Exposure") < top(Role::ComboBox, "Picker target"));
    // Automatic's rows, which manual hides, and Contrast and its pivot, which left
    // Exposure for Colour balance RGB (decision 2).
    for hidden in ["Measure at", "Place it at", "Contrast", "Contrast pivot"] {
        assert!(harness.query_by_label(hidden).is_none(), "{hidden}");
    }
    assert!(harness.query_by_label_contains("This photo").is_none());
}

#[test]
fn automatic_mode_shows_its_rows_and_the_computed_exposure() {
    let mut state = untouched(&Exposure);
    for control in &mut state.controls {
        if control.control == "mode" {
            control.value = ControlValue::Choice(1);
        }
    }
    state.computed = vec![apertrust_engine::session::ComputedState {
        id: "computed_exposure",
        value: Some(-1.234),
    }];
    let mut harness = panel(&Exposure, state);
    harness.run();
    // Percentile and Target level under the redesign's labels (decision 88).
    for name in ["Measure at", "Place it at", "Black level correction"] {
        harness.get_by_role_and_label(Role::Slider, name);
    }
    // Manual's rows hidden, the computed value after Place it at, darktable's
    // "computed EC: −1.23 EV" as This photo.
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Exposure")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Label, "This photo −1.23 EV");
    // None yet: the label alone.
    harness.state_mut().state.computed[0].value = None;
    harness.run();
    harness.get_by_role_and_label(Role::Label, "This photo");
}

/// Exposure as the session reports it on an image that is not a raw, its Mode
/// holding `mode`: the photo lists manual alone (decision 88).
fn not_a_raw(mode: u32) -> ToolState {
    let mut state = untouched(&Exposure);
    set(&mut state, "mode", ControlValue::Choice(mode), None);
    on_photo(&Exposure, &mut state, &ImageContext::full(8, 8));
    state
}

/// On an image that is not a raw, the switch draws Automatic disabled, saying why
/// (decision 88). Holding Manual there it has nothing else to offer: Manual is drawn
/// as chosen, not disabled, and nothing else can be chosen; an edit pasted there
/// holding Automatic shows it chosen and disabled, and Manual can be chosen.
#[test]
fn mode_s_automatic_is_disabled_on_an_image_that_is_not_a_raw() {
    let why = "Automatic needs a raw photo's histogram";
    let mut harness = panel(&Exposure, not_a_raw(0));
    harness.run();
    let group = harness.get_by_role_and_label(Role::RadioGroup, "Mode");
    assert!(!group.accesskit_node().is_disabled());
    let manual = harness.get_by_role_and_label(Role::RadioButton, "Manual");
    assert!(!manual.accesskit_node().is_disabled());
    assert_eq!(manual.accesskit_node().toggled(), Some(Toggled::True));
    let automatic = harness.get_by_role_and_label(Role::RadioButton, "Automatic");
    assert!(automatic.accesskit_node().is_disabled());
    assert_eq!(
        automatic.accesskit_node().description().as_deref(),
        Some(why)
    );
    automatic.click();
    harness
        .get_by_role_and_label(Role::RadioButton, "Manual")
        .click();
    harness.run();
    assert!(harness.state().changes.is_empty());

    // Pasted as Automatic: chosen, disabled, rendering as manual mode; Manual live.
    harness.state_mut().state = not_a_raw(1);
    harness.run();
    let group = harness.get_by_role_and_label(Role::RadioGroup, "Mode");
    assert!(!group.accesskit_node().is_disabled());
    let automatic = harness.get_by_role_and_label(Role::RadioButton, "Automatic");
    assert!(automatic.accesskit_node().is_disabled());
    assert_eq!(automatic.accesskit_node().toggled(), Some(Toggled::True));
    harness
        .get_by_role_and_label(Role::RadioButton, "Manual")
        .click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set {
            tool: "exposure",
            control: "mode",
            value: ControlValue::Choice(0),
            done: true
        }]
    );
}

/// On a photo that gives them nothing to do, Exposure's camera rows are not drawn
/// and screen readers find no node for them; the other rows stay (decision 88).
#[test]
fn rows_the_photo_hides_are_not_drawn() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.run();
    for name in ["Compensate camera exposure", "Highlight preservation mode"] {
        assert!(harness.query_by_label_contains(name).is_none(), "{name}");
    }
    harness.get_by_role_and_label(Role::Slider, "Exposure");
    // One the photo gives something to do shows, with its value: here the bias alone.
    let mut image = testing::image();
    image.camera.as_mut().unwrap().exposure_bias = 4.0 / 3.0;
    on_photo(&Exposure, &mut harness.state_mut().state, &image);
    harness.run();
    harness.get_by_role_and_label(Role::Switch, "Compensate camera exposure +1⅓ EV");
    assert!(
        harness
            .query_by_label_contains("Highlight preservation mode")
            .is_none()
    );
}

/// The value after a label is written in the language's numbers: Ukrainian's comma.
#[test]
fn a_label_s_value_is_written_in_the_language_s_numbers() {
    let words = Translator::new(apertrust_ui::i18n::Locale::Uk);
    let given_back = Exposure
        .label_value("compensate_hilite_pres", &camera_photo())
        .unwrap();
    assert_eq!(
        label_value(&words, "exposure", "compensate_hilite_pres", &given_back),
        "+1,0 EV"
    );
    let bias = Exposure
        .label_value("camera_bias", &camera_photo())
        .unwrap();
    assert_eq!(
        label_value(&words, "exposure", "camera_bias", &bias),
        "−⅔ EV"
    );
}

#[test]
fn a_control_that_cannot_change_the_photo_is_disabled() {
    let mut state = untouched(&Exposure);
    on_photo(&Exposure, &mut state, &camera_photo());
    for control in &mut state.controls {
        control.available = control.control != "camera_bias";
    }
    let mut harness = panel(&Exposure, state);
    harness.run();
    let name = "Compensate camera exposure −⅔ EV";
    let toggle = harness.get_by_role_and_label(Role::Switch, name);
    assert!(toggle.accesskit_node().is_disabled());
    toggle.click();
    harness.run();
    assert!(harness.state().changes.is_empty());
    // Where it can change the photo, it sets its control.
    for control in &mut harness.state_mut().state.controls {
        control.available = true;
    }
    harness.run();
    harness.get_by_role_and_label(Role::Switch, name).click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set {
            tool: "exposure",
            control: "camera_bias",
            value: ControlValue::Bool(false),
            done: true
        }]
    );
}

/// Sample's coarseness, which acts only on coarse grain (decision 30), by its full
/// name. Sample has no messages, so its words are its message ids.
const COARSENESS: &str = "tool-sample-control-coarseness-full";

/// Sample's coarseness reaches up to 100 % plus the bias (decision 30): a pending bias
/// moves its range at once and shows it pushed inside, kept, as the session will store
/// it; its row then spans the moved range, which screen readers are told and a drag to
/// the track's end reaches.
#[test]
fn a_pending_change_moves_a_range_that_follows_it_and_shows_its_clamp() {
    let mut state = untouched(&Sample);
    set(&mut state, "coarseness", ControlValue::Number(150.0), None);
    let pending = Pending::Control {
        tool: "sample",
        control: "bias",
        value: ControlValue::Number(20.0),
    };
    pending.show(&Sample, &mut state, &testing::image());
    let shown = control(&state, "coarseness").unwrap();
    assert_eq!(
        (shown.value.clone(), shown.mark),
        (ControlValue::Number(120.0), Some(Mark::Kept))
    );
    assert_eq!(
        shown.range.map(|range| (range.max, range.soft)),
        Some((120.0, (50.0, 120.0)))
    );
    // Live, as on coarse grain that is on, so it takes a drag.
    control_mut(&mut state, "coarseness").unwrap().available = true;
    let mut harness = panel(&Sample, state);
    harness.run();
    let node = harness.get_by_role_and_label(Role::Slider, COARSENESS);
    let node = node.accesskit_node();
    assert_eq!(
        (node.min_numeric_value(), node.max_numeric_value()),
        (Some(50.0), Some(120.0))
    );
    assert_eq!(
        drag_to(&mut harness, COARSENESS, 1.0),
        ControlValue::Number(120.0)
    );
    assert_eq!(
        drag_to(&mut harness, COARSENESS, 0.5),
        ControlValue::Number(85.0)
    );
}

/// Whether Sample's coarseness slider is drawn disabled, what screen readers hear of
/// its value, and the value the panel shows.
fn coarseness(harness: &Harness<'_, Panel>) -> (bool, Option<String>, ControlValue) {
    let row = harness.get_by_role_and_label(Role::Slider, COARSENESS);
    let shown = control(&harness.state().state, "coarseness").unwrap();
    (
        row.accesskit_node().is_disabled(),
        heard(harness, COARSENESS),
        shown.value.clone(),
    )
}

#[test]
fn a_control_another_s_value_disables_is_drawn_disabled_while_pending_and_reported() {
    // Grain at 50 % and coarseness at 150 %, with `size` as given, as the session
    // reports them.
    let at = ControlValue::Number(150.0);
    let reported = |size: u32| {
        let mut state = untouched(&Sample);
        set(
            &mut state,
            "grain",
            ControlValue::Number(50.0),
            Some(Mark::Kept),
        );
        let mark = (size != 1).then_some(Mark::Kept);
        set(&mut state, "size", ControlValue::Choice(size), mark);
        set(&mut state, "coarseness", at.clone(), Some(Mark::Kept));
        report_availability(&Sample, &mut state);
        state
    };
    let choose = |harness: &mut Harness<'static, Panel>, option: &str| {
        let name = format!("tool-sample-control-size-option-{option}");
        harness.get_by_label(&name).click();
        harness.run();
    };
    // Medium grain: disabled.
    let mut harness = panel(&Sample, reported(1));
    harness.run();
    let (disabled, heard, value) = coarseness(&harness);
    assert!(disabled);
    assert_eq!(value, at);
    // Coarse grain chosen: while the change is pending, it is live at once, through
    // the tool's own availability, and so after the session's report.
    choose(&mut harness, "coarse");
    assert_eq!(coarseness(&harness), (false, heard.clone(), at.clone()));
    harness.state_mut().state = reported(2);
    harness.run();
    assert_eq!(coarseness(&harness), (false, heard.clone(), at.clone()));
    // Fine grain chosen: disabled at once, its value kept, and so after the report.
    choose(&mut harness, "fine");
    let size = |choice| Change::Set {
        tool: "sample",
        control: "size",
        value: ControlValue::Choice(choice),
        done: true,
    };
    assert_eq!(harness.state().changes, [size(2), size(0)]);
    assert_eq!(coarseness(&harness), (true, heard.clone(), at.clone()));
    harness.state_mut().state = reported(0);
    harness.run();
    assert_eq!(coarseness(&harness), (true, heard, at));
    // Disabled, it takes no change.
    drag(&mut harness, COARSENESS, 0.75);
    harness
        .get_by_role_and_label(Role::Slider, COARSENESS)
        .focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(harness.state().changes.len(), 2);
}

#[test]
fn a_choice_row_sets_its_control() {
    // Sample's size, segments in a plain group. Sample has no messages, so its
    // words are its message ids.
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    harness.get_by_label("tool-sample-group-grain");
    harness
        .get_by_label("tool-sample-control-size-option-fine")
        .click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set {
            tool: "sample",
            control: "size",
            value: ControlValue::Choice(0),
            done: true
        }]
    );
}

/// Sample's section open on its Shape tab, where its Midtones group is.
fn shape(state: ToolState) -> Harness<'static, Panel> {
    let mut harness = panel(&Sample, state);
    harness.state_mut().panels.apply(&Change::Tab {
        tool: "sample",
        tab: 1,
    });
    harness.run();
    harness
}

/// Every collapsible group keeps the id the app keeps its open state by
/// (`edit.groups`), so one opened stays open (decision 100): each tool's and utility's,
/// in its page's order, and none of its plain groups among them.
#[test]
fn every_collapsible_group_keeps_its_id() {
    let definitions = apertrust_tools::TOOLS
        .iter()
        .map(|tool| &tool.definition().tool)
        .chain(apertrust_tools::utility::UTILITIES.iter().map(|u| &u.tool));
    let mut kept = Vec::new();
    for tool in definitions {
        let mut rows: Vec<&Row> = Vec::new();
        fn walk<'r>(list: &'r [Row], into: &mut Vec<&'r Row>) {
            for row in list {
                into.push(row);
                walk(row.rows(), into);
            }
        }
        for tab in tool.tabs {
            walk(tab.rows, &mut rows);
        }
        walk(tool.before, &mut rows);
        walk(tool.after, &mut rows);
        kept.extend(rows.into_iter().filter_map(|row| match row {
            Row::Group(Group {
                id,
                kind: GroupKind::Collapsible,
                ..
            }) => Some((tool.id, *id)),
            _ => None,
        }));
    }
    kept.sort_unstable();
    assert_eq!(
        kept,
        [
            ("agx", "advanced_curve_parameters"),
            ("agx", "look"),
            ("agx", "show_curve"),
            ("channelmixerrgb", "area_colour_mapping"),
            ("channelmixerrgb", "colour_checker"),
            ("colorequal", "options"),
            ("demosaic", "capture_sharpen_controls"),
            ("export", "global"),
            ("export", "metadata"),
            ("import", "after_import"),
            ("import", "destination"),
            ("import", "filters"),
            ("import", "metadata"),
            ("import", "naming"),
            ("import", "source"),
            ("metadata", "basic"),
            ("metadata", "camera"),
            ("metadata", "content"),
            ("metadata", "creator"),
            ("metadata", "exposure"),
            ("metadata", "gps"),
            ("metadata", "lens"),
            ("metadata", "location"),
            ("metadata", "rights"),
            ("metadata", "status"),
            ("temperature", "channel_coefficients"),
        ]
    );
}

/// Sample's Midtones group's row. Sample has no messages, so its words are its
/// message ids.
const MIDTONES: &str = "tool-sample-collapsible-midtones";

/// The method's list, and Sample's bias slider while it shows.
const METHOD: &str = "tool-sample-control-method-full";
const BIAS: &str = "tool-sample-control-bias-full";

#[test]
fn a_collapsible_group_starts_closed_and_opens_and_closes() {
    let mut harness = shape(untouched(&Sample));
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(group.accesskit_node().data().is_expanded(), Some(false));
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, METHOD)
            .is_none()
    );
    group.click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Group {
            tool: "sample",
            group: "midtones"
        }]
    );
    harness.run();
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(group.accesskit_node().data().is_expanded(), Some(true));
    harness.get_by_role_and_label(Role::ComboBox, METHOD);
    // Enter closes it again from the keyboard.
    group.focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, METHOD)
            .is_none()
    );
    assert_eq!(harness.state().changes.len(), 2);
}

#[test]
fn a_closed_group_says_how_many_of_its_controls_are_set() {
    let mut state = untouched(&Sample);
    set(
        &mut state,
        "method",
        ControlValue::Choice(1),
        Some(Mark::Kept),
    );
    set(
        &mut state,
        "bias",
        ControlValue::Number(40.0),
        Some(Mark::Kept),
    );
    let mut harness = shape(state);
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(
        group.accesskit_node().description().as_deref(),
        Some("2 set")
    );
    // Its tooltip, while what is set is out of sight, as the wireframe's "Margins: 1 set".
    let tip = format!("{MIDTONES}: 2 set");
    group.hover();
    harness.run();
    assert!(harness.query_by_label(&tip).is_some(), "{tip}");
    // A control in a row its mode hides is not counted: back to even, the bias set
    // is out of the count, and so is the tooltip.
    set(
        &mut harness.state_mut().state,
        "method",
        ControlValue::Choice(0),
        Some(Mark::Kept),
    );
    harness.run();
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(group.accesskit_node().description(), None);
    assert!(harness.query_by_label(&tip).is_none());
    // Hovering reports nothing.
    assert!(harness.state().changes.is_empty());
}

#[test]
fn a_row_following_a_mode_shows_only_in_that_mode() {
    let mut harness = shape(untouched(&Sample));
    harness
        .get_by_role_and_label(Role::Button, MIDTONES)
        .click();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, BIAS)
            .is_none()
    );
    // Biased, as the list chooses it: the bias row shows.
    harness
        .get_by_role_and_label(Role::ComboBox, METHOD)
        .click();
    harness.run();
    harness
        .get_by_label("tool-sample-control-method-option-biased")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, BIAS);
    // Even again: it hides.
    harness
        .get_by_role_and_label(Role::ComboBox, METHOD)
        .click();
    harness.run();
    harness
        .get_by_label("tool-sample-control-method-option-even")
        .click();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, BIAS)
            .is_none()
    );
    let method = |option| Change::Set {
        tool: "sample",
        control: "method",
        value: ControlValue::Choice(option),
        done: true,
    };
    assert_eq!(harness.state().changes[1..], [method(1), method(0)]);
}

#[test]
fn an_option_not_ported_is_listed_but_cannot_be_chosen_and_the_session_refuses_it() {
    let mut harness = shape(untouched(&Sample));
    harness
        .get_by_role_and_label(Role::Button, MIDTONES)
        .click();
    harness.run();
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, METHOD)
        .click();
    harness.run();
    let film = harness.get_by_label("tool-sample-control-method-option-film");
    assert!(film.accesskit_node().is_disabled());
    film.click();
    harness.run();
    assert!(
        !harness
            .state()
            .changes
            .iter()
            .any(|change| matches!(change, Change::Set { .. })),
        "{:?}",
        harness.state().changes
    );
    // Sent anyway, as a script might, the session's edit refuses it.
    let mut edit = apertrust_engine::edit::Edit::default();
    let refused = edit.set_control(
        &Sample,
        "method",
        ControlValue::Choice(2),
        &testing::image(),
    );
    assert!(
        matches!(
            refused,
            Err(apertrust_engine::edit::EditError::Control {
                source: apertrust_tools::ControlError::Unported { option: "film", .. },
                ..
            })
        ),
        "{refused:?}"
    );
    assert!(edit.is_empty());
}

/// A choice lists the options the session reports the photo lists (decision 30):
/// Sample's method lists camera only on a photo that records a bias, which the sample
/// photo does not, so camera is not drawn. An edit from another photo holding it shows
/// it last, chosen and disabled, the box described as not available for this photo,
/// until another option is chosen.
#[test]
fn a_choice_lists_the_photo_s_options_and_one_from_another_photo_last_and_disabled() {
    const CAMERA: &str = "tool-sample-control-method-option-camera";
    const FILM: &str = "tool-sample-control-method-option-film";
    const EVEN: &str = "tool-sample-control-method-option-even";
    const UNAVAILABLE: &str = "Not available for this photo";
    let open_group = |harness: &mut Harness<'static, Panel>| {
        harness
            .get_by_role_and_label(Role::Button, MIDTONES)
            .click();
        harness.run();
        harness.run();
    };
    let open_list = |harness: &mut Harness<'static, Panel>| {
        harness
            .get_by_role_and_label(Role::ComboBox, METHOD)
            .click();
        harness.run();
    };
    let mut harness = shape(untouched(&Sample));
    open_group(&mut harness);
    open_list(&mut harness);
    harness.get_by_label(EVEN);
    assert!(harness.query_by_label(CAMERA).is_none());
    let method = harness.get_by_role_and_label(Role::ComboBox, METHOD);
    let said = method.accesskit_node().description().unwrap_or_default();
    assert!(!said.contains(UNAVAILABLE), "{said}");

    let mut state = untouched(&Sample);
    set(
        &mut state,
        "method",
        ControlValue::Choice(3),
        Some(Mark::Kept),
    );
    let mut harness = shape(state);
    open_group(&mut harness);
    let method = harness.get_by_role_and_label(Role::ComboBox, METHOD);
    let node = method.accesskit_node();
    assert_eq!(node.value().as_deref(), Some(CAMERA));
    assert_eq!(node.description().as_deref(), Some(UNAVAILABLE));
    assert!(!node.is_disabled());
    open_list(&mut harness);
    let camera = harness.get_by_label(CAMERA);
    assert!(camera.accesskit_node().is_disabled());
    assert!(camera.rect().top() > harness.get_by_label(FILM).rect().top());
    // The group's toggle is the only change so far, and choosing camera sends none.
    let sets = |harness: &Harness<'static, Panel>| -> Vec<Change> {
        let changes = harness.state().changes.iter();
        let set = changes.filter(|change| matches!(change, Change::Set { .. }));
        set.cloned().collect()
    };
    camera.click();
    harness.run();
    assert!(sets(&harness).is_empty());
    // Another option chosen, camera leaves the list.
    if harness.query_by_label(EVEN).is_none() {
        open_list(&mut harness);
    }
    harness.get_by_label(EVEN).click();
    harness.run();
    assert_eq!(
        sets(&harness),
        [Change::Set {
            tool: "sample",
            control: "method",
            value: ControlValue::Choice(0),
            done: true,
        }]
    );
    harness.run();
    open_list(&mut harness);
    assert!(harness.query_by_label(CAMERA).is_none());
    let method = harness.get_by_role_and_label(Role::ComboBox, METHOD);
    let said = method.accesskit_node().description().unwrap_or_default();
    assert!(!said.contains(UNAVAILABLE), "{said}");
}

/// A choice whose photo lists one option, holding another from another photo's edit,
/// is live; once that one option is chosen it is unavailable at once, before the
/// session reports it so (decision 30).
#[test]
fn a_choice_left_with_its_photo_s_one_option_is_disabled_at_once() {
    let mut state = untouched(&Sample);
    set(
        &mut state,
        "method",
        ControlValue::Choice(1),
        Some(Mark::Kept),
    );
    let method = state
        .controls
        .iter_mut()
        .find(|c| c.control == "method")
        .unwrap();
    method.options = vec!["even"];
    let mut harness = shape(state);
    harness
        .get_by_role_and_label(Role::Button, MIDTONES)
        .click();
    harness.run();
    harness.run();
    let disabled = |harness: &Harness<'static, Panel>| {
        let row = harness.get_by_role_and_label(Role::ComboBox, METHOD);
        row.accesskit_node().is_disabled()
    };
    assert!(!disabled(&harness));
    harness
        .get_by_role_and_label(Role::ComboBox, METHOD)
        .click();
    harness.run();
    harness
        .get_by_label("tool-sample-control-method-option-even")
        .click();
    harness.run();
    harness.run();
    assert!(disabled(&harness));
}

#[test]
fn a_row_before_every_tab_s_shows_whichever_tab_is_open() {
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    let brightness = "tool-sample-control-brightness-full";
    harness.get_by_role_and_label(Role::Slider, brightness);
    harness
        .get_by_role_and_label(Role::Tab, "tool-sample-tab-shape")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, brightness);
    harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert!(
        harness
            .query_by_label("tool-sample-control-size-option-fine")
            .is_none()
    );
}

/// Sample's look, a preset row, and its options. Sample has no messages, so its words
/// are its message ids; Custom is everyone's.
const LOOK: &str = "tool-sample-preset-look-full";
const UNTOUCHED: &str = "tool-sample-preset-look-option-untouched";
const GRAINY: &str = "tool-sample-preset-look-option-grainy";
const CAMERA: &str = "tool-sample-preset-look-option-camera";

/// What the look's box shows, as screen readers hear it.
fn look(harness: &Harness<'_, Panel>) -> Option<String> {
    let row = harness.get_by_role_and_label(Role::ComboBox, LOOK);
    row.accesskit_node().value().as_deref().map(str::to_owned)
}

/// Sample's controls holding its look's grainy option, kept.
fn grainy() -> ToolState {
    let mut state = untouched(&Sample);
    set(
        &mut state,
        "grain",
        ControlValue::Number(50.0),
        Some(Mark::Kept),
    );
    set(
        &mut state,
        "size",
        ControlValue::Choice(2),
        Some(Mark::Kept),
    );
    state
}

#[test]
fn a_preset_row_shows_the_option_its_controls_hold() {
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    assert_eq!(look(&harness).as_deref(), Some(UNTOUCHED));
    // It stores nothing, so it has no marker.
    assert!(harness.query_by_label(&format!("Keep {LOOK}")).is_none());
    harness.state_mut().state = grainy();
    harness.run();
    assert_eq!(look(&harness).as_deref(), Some(GRAINY));
    assert!(harness.state().changes.is_empty());
}

#[test]
fn a_preset_row_shows_custom_once_a_control_moves_off_its_option() {
    let mut harness = panel(&Sample, grainy());
    harness.run();
    assert_eq!(look(&harness).as_deref(), Some(GRAINY));
    let brightness = "tool-sample-control-brightness-full";
    harness
        .get_by_role_and_label(Role::Slider, brightness)
        .focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set {
            tool: "sample",
            control: "brightness",
            value: ControlValue::Number(0.01),
            done: true
        }]
    );
    assert_eq!(look(&harness).as_deref(), Some("Custom"));
    // Custom is what the box shows, never an option to choose.
    harness.get_by_role_and_label(Role::ComboBox, LOOK).click();
    harness.run();
    harness.get_by_label(GRAINY);
    assert!(harness.query_by_label("Custom").is_none());
}

#[test]
fn choosing_an_option_of_a_preset_row_applies_it() {
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    harness.get_by_role_and_label(Role::ComboBox, LOOK).click();
    harness.run();
    harness.get_by_label(GRAINY).click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ApplyPreset {
            tool: "sample",
            preset: "look",
            option: "grainy"
        }]
    );
    // Once the session reports the controls it wrote, the box shows it.
    harness.run();
    assert_eq!(look(&harness).as_deref(), Some(GRAINY));
}

#[test]
fn an_option_the_photo_cannot_have_is_drawn_disabled_and_cannot_be_chosen() {
    // The sample photo records no exposure bias, which the look's camera option sets.
    let mut harness = panel(&Sample, grainy());
    harness.run();
    harness.get_by_role_and_label(Role::ComboBox, LOOK).click();
    harness.run();
    let camera = harness.get_by_label(CAMERA);
    assert!(camera.accesskit_node().is_disabled());
    camera.click();
    harness.run();
    assert!(harness.state().changes.is_empty());
    assert_eq!(look(&harness).as_deref(), Some(GRAINY));
    // The list stays open past the click, and the others are chosen as ever.
    harness.get_by_label(UNTOUCHED).click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ApplyPreset {
            tool: "sample",
            preset: "look",
            option: "untouched"
        }]
    );
}

/// White balance's Settings and its From image area, by their words.
const WHITE_BALANCE_SETTINGS: &str = "White balance settings";
const FROM_IMAGE_AREA: &str = "From image area";
const SPOT: PickerRef = PickerRef::Tool {
    tool: "temperature",
    picker: "spot",
};

/// What choosing From image area in White balance's Settings sends, with the picker
/// `on` and the pickers pressable unless `why` says why not.
fn from_image_area(on: Option<PickerRef>, why: Option<&'static str>) -> Vec<Change> {
    let mut harness = panel(&WhiteBalance, untouched(&WhiteBalance));
    harness.state_mut().on = on;
    harness.state_mut().why = why;
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, WHITE_BALANCE_SETTINGS)
        .click();
    harness.run();
    let option = harness.get_by_label(FROM_IMAGE_AREA);
    assert_eq!(option.accesskit_node().is_disabled(), why.is_some());
    option.click();
    harness.run();
    harness.state().changes.clone()
}

/// White balance's User modified is offered and sent as any option is: the session
/// writes back the coefficients it remembers (decision 27).
#[test]
fn user_modified_is_offered_and_applied() {
    // The photo's defaults, as shot to reference, so User modified is another option.
    let mut state = untouched(&WhiteBalance);
    for (control, value) in WhiteBalance.defaults(&testing::image()).iter() {
        set(&mut state, control, value.clone(), None);
    }
    let mut harness = panel(&WhiteBalance, state);
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, WHITE_BALANCE_SETTINGS)
        .click();
    harness.run();
    let option = harness.get_by_label("User modified");
    assert!(!option.accesskit_node().is_disabled());
    option.click();
    harness.run();
    assert!(
        harness.state().changes.contains(&Change::ApplyPreset {
            tool: "temperature",
            preset: "settings",
            option: "user",
        }),
        "{:?}",
        harness.state().changes
    );
}

/// Settings' From image area turns White balance's picker on as an area, as darktable's
/// `_preset_tune_callback` presses its button (`temperature.c:1816-1822`), never
/// applying the option; again while the picker is on, nothing, as darktable presses it
/// only when it is not active; and it is disabled where the pickers cannot be pressed,
/// as on a photo open for viewing only.
#[test]
fn from_image_area_turns_white_balance_s_picker_on() {
    let changes = from_image_area(None, None);
    assert!(
        matches!(
            changes[..],
            [Change::Picker {
                tool: "temperature",
                picker: "spot",
                action: PickerAction::On { area: true },
                ..
            }]
        ),
        "{changes:?}"
    );
    assert_eq!(from_image_area(Some(SPOT), None), []);
    assert_eq!(from_image_area(None, Some("Open for viewing only")), []);
}

/// Sample's pair's rows and grain's and bias's own, by their full names. Sample has no
/// messages, so its words are its message ids.
const SUM: &str = "tool-sample-control-sum-full";
const DIFFERENCE: &str = "tool-sample-control-difference-full";
const GRAIN: &str = "tool-sample-control-grain-full";

/// What the slider `name` shows, as screen readers hear it.
fn heard(harness: &Harness<'_, Panel>, name: &str) -> Option<String> {
    let row = harness.get_by_role_and_label(Role::Slider, name);
    row.accesskit_node().value().as_deref().map(str::to_owned)
}

/// Grain and bias for the pair's `coordinates`: the tool's inverse of its view.
fn unviewed(coordinates: [f32; 2]) -> [f32; 2] {
    let values = Sample
        .unview("pair", &coordinates, &testing::image())
        .unwrap();
    ["grain", "bias"].map(|id| values.number(id))
}

/// The pair's coordinates for the values `state` shows: the tool's view of them.
fn viewed(state: &ToolState) -> Vec<f32> {
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    Sample.view("pair", &values, &testing::image()).unwrap()
}

/// The pair's coordinates as `state` shows them, with their mark.
fn pair(state: &ToolState) -> [(f32, Option<Mark>); 2] {
    ["sum", "difference"].map(|id| {
        let shown = state.views.iter().find(|c| c.coordinate == id).unwrap();
        (shown.value, shown.mark)
    })
}

/// Grain and bias as `state` shows them, with their marks.
fn grain_and_bias(state: &ToolState) -> [(ControlValue, Option<Mark>); 2] {
    ["grain", "bias"].map(|id| {
        let shown = control(state, id).unwrap();
        (shown.value.clone(), shown.mark)
    })
}

/// Sample's values as the session reports them holding the pair at `coordinates`, as
/// after a script set them or through a gesture: grain and bias what the tool's
/// inverse gives them, kept, the coordinates exactly, and the method biased, so bias's
/// own row shows.
fn paired(coordinates: [f32; 2]) -> ToolState {
    let mut state = untouched(&Sample);
    for (id, value) in ["grain", "bias"].into_iter().zip(unviewed(coordinates)) {
        set(
            &mut state,
            id,
            ControlValue::Number(value),
            Some(Mark::Kept),
        );
    }
    let biased = ControlValue::Choice(1);
    set(&mut state, "method", biased, Some(Mark::Kept));
    for (shown, value) in state.views.iter_mut().zip(coordinates) {
        shown.value = value;
        shown.mark = Some(Mark::Kept);
    }
    state
}

/// Sample's section on its Shape tab with the Midtones group open: the pair's rows,
/// and bias's while the method is biased.
fn midtones(state: ToolState) -> Harness<'static, Panel> {
    let mut harness = shape(state);
    harness.state_mut().groups.insert("midtones", true);
    harness.run();
    harness
}

/// Drags the slider `name` to `at` of its track's width and lets go.
fn drag(harness: &mut Harness<'_, Panel>, name: &str, at: f32) {
    let track = harness.get_by_role_and_label(Role::Slider, name).rect();
    let at = along(track, at);
    harness.drag_at(at);
    harness.run();
    harness.drop_at(at);
    harness.run();
}

#[test]
fn a_view_s_rows_show_the_coordinates_the_session_reports_in_their_words() {
    // Untouched, grain 0 and bias 100: their sum 100 %, their difference −100 %. Screen
    // readers hear each by its full name with its unit, and its promise is its tooltip.
    let mut harness = midtones(untouched(&Sample));
    assert_eq!(heard(&harness, SUM).as_deref(), Some("100%"));
    assert_eq!(heard(&harness, DIFFERENCE).as_deref(), Some("−100%"));
    let (keep_sum, keep_difference) = (format!("Keep {SUM}"), format!("Keep {DIFFERENCE}"));
    let keep = harness.get_by_label(&keep_sum);
    assert_eq!(keep.accesskit_node().toggled(), Some(Toggled::False));
    harness.get_by_role_and_label(Role::Slider, SUM).hover();
    // A second's frames, past egui's tooltip delay.
    for _ in 0..60 {
        harness.step();
    }
    assert!(
        harness
            .query_by_label("tool-sample-control-sum-promise")
            .is_some()
    );
    // Held where the session holds them, kept as their controls are.
    harness.state_mut().state = paired([110.0, -40.3]);
    harness.run();
    assert_eq!(heard(&harness, SUM).as_deref(), Some("110%"));
    assert_eq!(heard(&harness, DIFFERENCE).as_deref(), Some("−40%"));
    let keep = harness.get_by_label(&keep_difference);
    assert_eq!(keep.accesskit_node().toggled(), Some(Toggled::True));
    assert!(harness.state().changes.is_empty());
}

#[test]
fn dragging_a_coordinate_sets_it_and_shows_the_others_exactly_as_held() {
    let mut harness = midtones(paired([100.0, -40.3]));
    // Three quarters along the sum's track, which spans its soft range, 50 to 150 %.
    drag(&mut harness, SUM, 0.75);
    let set = |done| Change::Set {
        tool: "sample",
        control: "sum",
        value: ControlValue::Number(125.0),
        done,
    };
    assert_eq!(harness.state().changes, [set(false), set(true)]);
    // While it is pending, the difference stays exactly where the session holds it,
    // and grain and bias are what the tool's inverse gives the two, kept ...
    let state = &harness.state().state;
    let kept = Some(Mark::Kept);
    assert_eq!(pair(state), [(125.0, kept), (-40.3, kept)]);
    let [grain, bias] = unviewed([125.0, -40.3]);
    let number = ControlValue::Number;
    assert_eq!(
        grain_and_bias(state),
        [(number(grain), kept), (number(bias), kept)]
    );
    // ... where the tool's view of them gives the difference back only to a rounding.
    assert_ne!(viewed(state)[1], -40.3);
    // Their own rows follow at once: bias's here, grain's on its tab.
    assert_eq!(
        heard(&harness, "tool-sample-control-bias-full").as_deref(),
        Some("83%")
    );
    harness
        .get_by_role_and_label(Role::Tab, "tool-sample-tab-grain")
        .click();
    harness.run();
    harness.run();
    assert_eq!(heard(&harness, GRAIN).as_deref(), Some("42%"));
}

#[test]
fn a_key_steps_a_coordinate_by_its_step_holding_the_others() {
    let mut harness = midtones(paired([100.0, -40.3]));
    harness.get_by_role_and_label(Role::Slider, SUM).focus();
    harness.run();
    // The coordinate's step, 1 %, and ten of them with Shift.
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    harness.run();
    let set = |value| Change::Set {
        tool: "sample",
        control: "sum",
        value: ControlValue::Number(value),
        done: true,
    };
    assert_eq!(harness.state().changes, [set(101.0), set(111.0)]);
    let kept = Some(Mark::Kept);
    assert_eq!(pair(&harness.state().state), [(111.0, kept), (-40.3, kept)]);
}

#[test]
fn a_view_s_rows_are_disabled_on_a_photo_open_for_viewing_only() {
    // The session reports no control available on such a photo, so none the pair's
    // rows move can change it.
    let mut state = paired([100.0, -40.3]);
    for control in &mut state.controls {
        control.available = false;
    }
    let mut harness = midtones(state);
    for name in [SUM, DIFFERENCE] {
        let row = harness.get_by_role_and_label(Role::Slider, name);
        assert!(row.accesskit_node().is_disabled(), "{name}");
    }
    drag(&mut harness, SUM, 0.75);
    harness.get_by_role_and_label(Role::Slider, SUM).focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
    // One control that can is enough, since moving a coordinate moves them all.
    harness.state_mut().state.controls[1].available = true;
    harness.run();
    let row = harness.get_by_role_and_label(Role::Slider, SUM);
    assert!(!row.accesskit_node().is_disabled());
}

/// Twin's coordinates as `state` shows them, by view: its pair's, then its mix's.
fn twin_views(state: &ToolState) -> [[f32; 2]; 2] {
    let of = |view: &str| {
        let shown: Vec<f32> = state
            .views
            .iter()
            .filter(|c| c.view == view)
            .map(|c| c.value)
            .collect();
        [shown[0], shown[1]]
    };
    [of("pair"), of("mix")]
}

/// Twin's view `view` of the values `state` shows: the tool's own.
fn twin_viewed(state: &ToolState, view: &str) -> [f32; 2] {
    let mut values = Controls::new();
    for shown in &state.controls {
        values.set(shown.control, shown.value.clone());
    }
    let viewed = Twin.view(view, &values, &testing::image()).unwrap();
    [viewed[0], viewed[1]]
}

#[test]
fn a_coordinate_moves_another_view_of_the_same_controls_at_once() {
    // Twin's mix, u = x + 2y, stepped twice by a key: x and y are its inverse's, and
    // its own coordinates stay exactly as stepped, while the pair, a second view of x
    // and y as hue and chroma are of White balance's light, shows its view of them.
    let mut harness = panel(&Twin, untouched(&Twin));
    harness.run();
    assert_eq!(
        twin_views(&harness.state().state),
        [[80.0, -40.0], [140.0, -20.0]]
    );
    harness
        .get_by_role_and_label(Role::Slider, "tool-twin-control-u-full")
        .focus();
    harness.run();
    for _ in 0..2 {
        harness.key_press(Key::ArrowRight);
        harness.run();
    }
    let state = &harness.state().state;
    let [pair, mix] = twin_views(state);
    assert_eq!(mix, [142.0, -20.0]);
    assert_eq!(pair, twin_viewed(state, "pair"));
    assert_ne!(pair, [80.0, -40.0]);
    let kept = Some(Mark::Kept);
    assert!(
        state.views.iter().all(|c| c.mark == kept),
        "{:?}",
        state.views
    );
}

/// Twin's definition with an `unview` that panics, as a tool's code may, and a `view`
/// and an `available` that panic too or are Twin's; it counts the panics.
struct Panicking {
    view_panics: bool,
    available_panics: bool,
    panics: std::sync::atomic::AtomicUsize,
}

impl Panicking {
    fn new(view_panics: bool) -> Self {
        Self {
            view_panics,
            available_panics: false,
            panics: Default::default(),
        }
    }

    fn panics(&self) -> usize {
        self.panics.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn panic(&self, what: &str) -> ! {
        self.panics
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        panic!("{what} that panics")
    }
}

impl ProcessingTool for Panicking {
    fn definition(&self) -> &'static ProcessingDefinition {
        Twin.definition()
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        &[]
    }

    fn bind(
        &self,
        _: &apertrust_tools::ToolValues,
        _: &apertrust_plugin::ImageContext,
        _: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        Vec::new()
    }

    fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
        if self.view_panics {
            self.panic("a view")
        }
        Twin.view(view, values, image)
    }

    fn unview(&self, _: &str, _: &[f32], _: &ImageContext) -> Option<Controls> {
        self.panic("an unview")
    }

    fn available(&self, control: &str, values: &Controls, image: &ImageContext) -> bool {
        if self.available_panics {
            self.panic("an available")
        }
        Twin.available(control, values, image)
    }
}

/// Twin's `x` set to 30 and its pair's sum to 110, as the app sends them.
fn twin_changes() -> [Pending; 2] {
    [("x", 30.0), ("sum", 110.0)].map(|(control, value)| Pending::Control {
        tool: "twin",
        control,
        value: ControlValue::Number(value),
    })
}

#[test]
fn a_view_the_report_leaves_out_is_never_asked_for() {
    // The session leaves out a view whose tool panics: a change to its controls, or
    // to one of its coordinates, shows without calling it.
    let mut state = untouched(&Twin);
    state.views.clear();
    let (tool, image) = (Panicking::new(true), testing::image());
    for change in twin_changes() {
        change.show(&tool, &mut state, &image);
    }
    Pending::Reset {
        tool: "twin",
        control: "x",
    }
    .show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 0);
    assert_eq!(
        control(&state, "y").unwrap().value,
        ControlValue::Number(60.0)
    );
    assert!(state.views.is_empty());
}

#[test]
fn a_view_or_unview_that_panics_on_pending_values_shows_nothing() {
    // Reported, as a view that works on the session's values is: a coordinate set
    // through an `unview` that panics shows nothing, as the session refuses it ...
    let image = testing::image();
    let untouched = untouched(&Twin);
    let tool = Panicking::new(false);
    let mut state = untouched.clone();
    let [_, sum] = twin_changes();
    sum.show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 1);
    assert_eq!(state, untouched);
    // ... and a control set through its own row shows, its views as reported where
    // their `view` panics.
    let tool = Panicking::new(true);
    let [x, _] = twin_changes();
    x.show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 2, "one for each view");
    assert_eq!(
        control(&state, "x").unwrap().value,
        ControlValue::Number(30.0)
    );
    assert_eq!(state.views, untouched.views);
}

#[test]
fn an_availability_that_panics_on_pending_values_leaves_it_as_reported() {
    let image = testing::image();
    let mut state = untouched(&Twin);
    control_mut(&mut state, "y").unwrap().available = false;
    let tool = Panicking {
        available_panics: true,
        ..Panicking::new(false)
    };
    let [x, _] = twin_changes();
    x.show(&tool, &mut state, &image);
    assert_eq!(tool.panics(), 1);
    // The value shows, and each control's availability as the session reported it.
    let shown = |id| control(&state, id).unwrap();
    assert_eq!(shown("x").value, ControlValue::Number(30.0));
    assert!(shown("x").available);
    assert!(!shown("y").available);
}

/// Twin with x and y at their defaults, kept, as a write through a view can leave them,
/// and its views' coordinates `pair` and `mix`, kept: held where they are off the
/// tool's view of x and y.
fn twin_held(pair: [f32; 2], mix: [f32; 2]) -> ToolState {
    let mut state = untouched(&Twin);
    for (id, value) in [("x", 20.0), ("y", 60.0)] {
        set(
            &mut state,
            id,
            ControlValue::Number(value),
            Some(Mark::Kept),
        );
    }
    let shown = pair.into_iter().chain(mix);
    for (coordinate, value) in state.views.iter_mut().zip(shown) {
        coordinate.value = value;
        coordinate.mark = Some(Mark::Kept);
    }
    state
}

#[test]
fn a_reset_ends_every_hold_over_a_control_whose_value_shows_the_same() {
    // The mix held a rounding off its view of x and y at their defaults.
    let image = testing::image();
    let off = [140f32.next_up(), -20.0];
    // x reset: its value shows the same, but out of the edit it holds nothing, so the
    // mix is its view of x and y again, as the session reports.
    let mut state = twin_held([80.0, -40.0], off);
    Pending::Reset {
        tool: "twin",
        control: "x",
    }
    .show(&Twin, &mut state, &image);
    assert_eq!(twin_views(&state), [[80.0, -40.0], [140.0, -20.0]]);
    // The pair's difference reset, a rounding off its default: both of its
    // coordinates are back, so x and y are out of the edit, their values the same, and
    // the mix is its view of them again too.
    let mut state = twin_held([80.0, (-40f32).next_up()], off);
    Pending::Reset {
        tool: "twin",
        control: "difference",
    }
    .show(&Twin, &mut state, &image);
    assert_eq!(twin_views(&state), [[80.0, -40.0], [140.0, -20.0]]);
    assert!(state.controls.iter().all(|c| c.mark.is_none()));
}

#[test]
fn the_header_s_reset_takes_every_coordinate_back_to_its_default() {
    let mut harness = midtones(paired([150.0, -40.3]));
    harness.get_by_label("Reset tool-sample-title").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ResetTool { tool: "sample" }]
    );
    let state = &harness.state().state;
    assert_eq!(pair(state), [(100.0, None), (-100.0, None)]);
    let number = ControlValue::Number;
    assert_eq!(
        grain_and_bias(state),
        [(number(0.0), None), (number(100.0), None)]
    );
}

#[test]
fn the_marker_of_a_kept_coordinate_releases_its_view_s_controls() {
    let mut harness = midtones(paired([150.0, -40.3]));
    harness.get_by_label(&format!("Keep {DIFFERENCE}")).click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Keep {
            tool: "sample",
            control: "difference",
            kept: false
        }]
    );
    // Released, its values as they are: the controls' marks, and so the coordinates'.
    let state = &harness.state().state;
    assert_eq!(pair(state), [(150.0, None), (-40.3, None)]);
    let [grain, bias] = unviewed([150.0, -40.3]);
    let number = ControlValue::Number;
    assert_eq!(
        grain_and_bias(state),
        [(number(grain), None), (number(bias), None)]
    );
}

#[test]
fn a_control_s_own_row_moves_the_coordinates_of_its_view() {
    // Grain's row, on its tab, while the session holds the pair: the coordinates are
    // the tool's view of the values again, as the session reports once grain moves.
    let mut harness = panel(&Sample, paired([100.0, -40.3]));
    harness.run();
    drag(&mut harness, GRAIN, 0.75);
    let state = &harness.state().state;
    assert_eq!(
        control(state, "grain").unwrap().value,
        ControlValue::Number(75.0)
    );
    let shown = pair(state).map(|(value, _)| value);
    assert_eq!(shown[..], viewed(state)[..]);
    assert_ne!(shown[1], -40.3);
    // The pair's rows show them.
    harness.state_mut().panels.apply(&Change::Tab {
        tool: "sample",
        tab: 1,
    });
    harness.state_mut().groups.insert("midtones", true);
    harness.run();
    assert_eq!(heard(&harness, SUM).as_deref(), Some("145%"));
    assert_eq!(heard(&harness, DIFFERENCE).as_deref(), Some("+5%"));
}

#[test]
fn a_coordinate_resets_and_keeps_as_a_control() {
    let mut harness = midtones(paired([150.0, -40.3]));
    // Delete takes the sum back to its default, holding the difference ...
    harness.get_by_role_and_label(Role::Slider, SUM).focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    let kept = Some(Mark::Kept);
    assert_eq!(pair(&harness.state().state), [(100.0, kept), (-40.3, kept)]);
    // ... and the difference's too leaves grain and bias untouched, released.
    harness
        .get_by_role_and_label(Role::Slider, DIFFERENCE)
        .focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    let state = &harness.state().state;
    assert_eq!(pair(state), [(100.0, None), (-100.0, None)]);
    let number = ControlValue::Number;
    assert_eq!(
        grain_and_bias(state),
        [(number(0.0), None), (number(100.0), None)]
    );
    // The marker keeps the view's controls, which the coordinates' marks show.
    harness.get_by_label(&format!("Keep {SUM}")).click();
    harness.run();
    let state = &harness.state().state;
    assert_eq!(pair(state), [(100.0, kept), (-100.0, kept)]);
    assert_eq!(
        grain_and_bias(state),
        [(number(0.0), kept), (number(100.0), kept)]
    );
    let tool = "sample";
    assert_eq!(
        harness.state().changes,
        [
            Change::Reset {
                tool,
                control: "sum"
            },
            Change::Reset {
                tool,
                control: "difference"
            },
            Change::Keep {
                tool,
                control: "sum",
                kept: true
            },
        ]
    );
}

/// A page as local contrast draws one, for the paths no built tool takes yet:
/// `sigma_r` under its own label with the bilateral grid and under Highlights with the
/// local Laplacian filter, and the mask display after every tab's rows. It binds
/// nothing; its words are its message ids.
struct LocalContrast;

static LOCAL_CONTRAST: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "bilat",
        tabs: &[
            apertrust_tools::Tab {
                id: Some("main"),
                rows: &[
                    Row::Choice {
                        control: "mode",
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                    Row::When {
                        control: "mode",
                        is: &["bilateral"],
                        rows: &[Row::Slider(Slider::new("sigma_r"))],
                    },
                    Row::When {
                        control: "mode",
                        is: &["laplacian"],
                        rows: &[Row::Slider(Slider::new("sigma_r").label("highlights"))],
                    },
                ],
            },
            apertrust_tools::Tab {
                id: Some("detail"),
                rows: &[Row::Slider(Slider::new("detail"))],
            },
        ],
        before: &[],
        after: &[Row::Toggle {
            control: "mask",
            end: &[],
        }],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        lives: apertrust_tools::Lives::ToolsPanel,
    },
    version: 1,
    layers: true,
    auto: false,
    switched: false,
    always_on: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    controls: &[
        apertrust_tools::Control {
            id: "mode",
            kind: ControlKind::Choice {
                options: &["bilateral", "laplacian"],
                default: 0,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
        apertrust_tools::Control {
            id: "sigma_r",
            kind: ControlKind::Number {
                min: 0.0,
                max: 1.0,
                step: 0.01,
                default: 0.5,
            },
            unit: None,
            unported: false,
        },
        apertrust_tools::Control {
            id: "detail",
            kind: ControlKind::Number {
                min: 0.0,
                max: 1.0,
                step: 0.01,
                default: 0.0,
            },
            unit: None,
            unported: false,
        },
        apertrust_tools::Control {
            id: "mask",
            kind: ControlKind::Bool { default: false },
            unit: None,
            unported: false,
        },
    ],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for LocalContrast {
    fn definition(&self) -> &'static ProcessingDefinition {
        &LOCAL_CONTRAST
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        &[]
    }

    fn bind(
        &self,
        _: &apertrust_tools::ToolValues,
        _: &apertrust_plugin::ImageContext,
        _: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        Vec::new()
    }
}

#[test]
fn a_control_under_another_label_in_each_mode_shows_each_mode_s_words() {
    LOCAL_CONTRAST.check().unwrap();
    let mut harness = panel(&LocalContrast, untouched(&LocalContrast));
    harness.run();
    let (own, highlights) = (
        "tool-bilat-control-sigma_r-full",
        "tool-bilat-control-sigma_r-as-highlights-full",
    );
    harness.get_by_role_and_label(Role::Slider, own);
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, highlights)
            .is_none()
    );
    // The local Laplacian filter: the same control under its other label, one row at a
    // time, and a drag still sets the control.
    set(
        &mut harness.state_mut().state,
        "mode",
        ControlValue::Choice(1),
        Some(Mark::Kept),
    );
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Slider, own).is_none());
    let track = harness
        .get_by_role_and_label(Role::Slider, highlights)
        .rect();
    let at = along(track, 0.75);
    harness.drag_at(at);
    harness.run();
    harness.drop_at(at);
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Set {
            tool: "bilat",
            control: "sigma_r",
            value: ControlValue::Number(0.75),
            done: true,
        })
    );
}

#[test]
fn a_row_after_every_tab_s_shows_whichever_tab_is_open() {
    let mut harness = panel(&LocalContrast, untouched(&LocalContrast));
    harness.run();
    let mask = "tool-bilat-control-mask-full";
    harness.get_by_role_and_label(Role::Switch, mask);
    harness
        .get_by_role_and_label(Role::Tab, "tool-bilat-tab-detail")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, "tool-bilat-control-detail-full");
    // After the tab's rows, as the tone equalizer's mask display.
    let detail = harness
        .get_by_role_and_label(Role::Slider, "tool-bilat-control-detail-full")
        .rect();
    let below = harness.get_by_role_and_label(Role::Switch, mask).rect();
    assert!(below.top() >= detail.bottom(), "{below:?} after {detail:?}");
}

/// The Luma curve's plot, less the inset that keeps its points inside it, and where a
/// value pair lies on it.
fn plot(harness: &Harness<'_, Panel>) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::ListBox, "Tone curve, Luma")
        .rect()
        .shrink(Theme::default().spacing.s)
}

fn on(plot: egui::Rect, x: f32, y: f32) -> egui::Pos2 {
    pos2(
        plot.left() + x * plot.width(),
        plot.bottom() - y * plot.height(),
    )
}

/// The points a change sets on the Luma curve, and whether it ends its gesture.
fn luma_set(change: &Change) -> (&[[f32; 2]], bool) {
    match change {
        Change::Set {
            tool: "tone_curve",
            control: "luma_points",
            value: ControlValue::Points(points),
            done,
        } => (points, *done),
        other => panic!("not the Luma curve's points: {other:?}"),
    }
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}

#[test]
fn pressing_on_the_curve_adds_a_point_and_dragging_moves_it() {
    let mut harness = panel(&ToneCurve, untouched(&ToneCurve));
    harness.run();
    let plot = plot(&harness);
    // A press away from the diagonal adds a point there, kept between the ends.
    let (from, to) = (on(plot, 0.25, 0.45), on(plot, 0.3, 0.6));
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
    let changes = &harness.state().changes;
    // The control holds the points between the ends, which it does not store.
    let (added, done) = luma_set(&changes[0]);
    assert!(done, "adding is a step of its own");
    assert_eq!(added.len(), 1);
    assert!(near(added[0], [0.25, 0.45]), "{added:?}");
    // Dragging it on, the same press, moves the new point; its release ends the step.
    let (moved, done) = luma_set(changes.last().unwrap());
    assert!(done);
    assert!(near(moved[0], [0.3, 0.6]), "{moved:?}");
    assert!(changes[1..changes.len() - 1].iter().all(|c| !luma_set(c).1));
    // Screen readers hear the points, the ends among them.
    harness.get_by(|node| {
        node.role() == Role::ListBoxOption
            && node
                .label()
                .is_some_and(|label| label.starts_with("Point 3:"))
    });
}

#[test]
fn the_curve_s_ends_stay_where_they_are() {
    let mut harness = panel(&ToneCurve, untouched(&ToneCurve));
    harness.run();
    let plot = plot(&harness);
    // Dragged, with the pointer, and moved, with the keys: nothing is sent. While the
    // button is down the curve keeps asking to move the end, so the frames are stepped.
    for (from, to) in [((0.0, 0.0), (0.2, 0.3)), ((1.0, 1.0), (0.8, 0.6))] {
        let (from, to) = (on(plot, from.0, from.1), on(plot, to.0, to.1));
        harness.hover_at(from);
        harness.run();
        harness.drag_at(from);
        harness.step();
        harness.hover_at(to);
        harness.step();
        harness.drop_at(to);
        harness.run();
    }
    harness
        .get_by_role_and_label(Role::ListBox, "Tone curve, Luma")
        .focus();
    harness.run();
    for key in [Key::Home, Key::End] {
        harness.key_press(key);
        harness.run();
        harness.key_press(Key::ArrowLeft);
        harness.run();
        harness.key_press(Key::ArrowDown);
        harness.run();
        harness.key_press(Key::Delete);
        harness.run();
    }
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
}

#[test]
fn a_point_on_the_straight_curve_keeps_it_straight() {
    let mut harness = panel(&ToneCurve, untouched(&ToneCurve));
    harness.run();
    harness
        .get_by_role_and_label(Role::ListBox, "Tone curve, Luma")
        .focus();
    harness.run();
    // Insert adds a point midway, on the curve drawn: the diagonal itself.
    harness.key_press(Key::Insert);
    harness.run();
    let (added, _) = luma_set(&harness.state().changes[0]);
    assert_eq!(added.len(), 1);
    assert!(tone_curve::straight(added), "{added:?}");
}

#[test]
fn resetting_the_curve_straightens_it() {
    let mut state = untouched(&ToneCurve);
    let bent = ControlValue::Points(vec![[0.25, 0.35]]);
    set(&mut state, "luma_points", bent.clone(), Some(Mark::Kept));
    let mut harness = panel(&ToneCurve, state);
    harness.run();
    harness
        .get_by_role_and_label(Role::ListBox, "Tone curve, Luma")
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Delete);
    harness.run();
    let reset = Change::Reset {
        tool: "tone_curve",
        control: "luma_points",
    };
    assert_eq!(harness.state().changes, std::slice::from_ref(&reset));
    assert_eq!(
        control(&harness.state().state, "luma_points")
            .unwrap()
            .value,
        ControlValue::Points(Vec::new())
    );
    // The header's reset resets the tool, the curve with it.
    set(
        &mut harness.state_mut().state,
        "luma_points",
        bent,
        Some(Mark::Kept),
    );
    harness.state_mut().changes.clear();
    harness.run();
    harness.get_by_label("Reset Tone curve").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ResetTool { tool: "tone_curve" }]
    );
}

#[test]
fn the_tabs_to_come_are_disabled_and_advanced_holds_preserve_colours() {
    let mut harness = panel(&ToneCurve, untouched(&ToneCurve));
    harness.run();
    for name in ["RGB", "Red", "Green", "Blue"] {
        let tab = harness.get_by_role_and_label(Role::Tab, name);
        assert!(tab.accesskit_node().is_disabled(), "{name}");
        tab.click();
        harness.run();
    }
    assert!(harness.state().changes.is_empty());
    harness.get_by_role_and_label(Role::Tab, "Advanced").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Tab {
            tool: "tone_curve",
            tab: 5
        }]
    );
    harness.run();
    let preserve =
        harness.get_by_role_and_label(Role::ComboBox, "Preserve colours in the Luma curve");
    assert_eq!(
        preserve.accesskit_node().value().as_deref(),
        Some("Luminance")
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Tone curve, Luma")
            .is_none()
    );
}

#[test]
fn colour_balance_rgb_draws_darktable_s_three_tabs() {
    let tool: &'static dyn ProcessingTool = &ColourBalanceRgb;
    let mut harness = panel(tool, untouched(tool));
    harness.run();
    for name in ["Master", "4 ways", "Masks"] {
        let tab = harness.get_by_role_and_label(Role::Tab, name);
        assert!(!tab.accesskit_node().is_disabled(), "{name}");
    }
    // Master first, its sliders in darktable's plain groups.
    harness.get_by_role_and_label(Role::Slider, "Hue shift");
    harness.get_by_role_and_label(Role::Slider, "Contrast");
    harness.get_by_label("Linear chroma grading");
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Global offset luminance")
            .is_none()
    );

    harness.get_by_role_and_label(Role::Tab, "4 ways").click();
    harness.run();
    harness.run();
    harness.get_by_label("Global offset");
    harness.get_by_role_and_label(Role::Slider, "Global offset hue");
    harness.get_by_role_and_label(Role::Slider, "Shadows lift chroma");
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Contrast")
            .is_none()
    );

    harness.get_by_role_and_label(Role::Tab, "Masks").click();
    harness.run();
    harness.run();
    let formula = harness.get_by_role_and_label(Role::ComboBox, "Saturation formula");
    assert_eq!(
        formula.accesskit_node().value().as_deref(),
        Some("UCS (2022)")
    );
    let fulcrum = harness.get_by_role_and_label(Role::Slider, "Contrast grey fulcrum");
    assert_eq!(fulcrum.accesskit_node().value().as_deref(), Some("18.45%"));
    let tool = "colorbalancergb";
    assert_eq!(
        harness.state().changes,
        [Change::Tab { tool, tab: 1 }, Change::Tab { tool, tab: 2 }]
    );
}

#[test]
fn colour_calibration_draws_its_seven_tabs_and_the_colour_checker_under_each() {
    let mut harness = panel(&ColourCalibration, untouched(&ColourCalibration));
    harness.run();
    const CHECKER: &str = "Calibrate with a colour checker";
    // The CAT tab first and open, darktable's page at the definition's defaults,
    // daylight under CAT16: the adaptation, the illuminant, the temperature daylight
    // reads, gamut compression, clipping and the area colour mapping, closed.
    assert_eq!(harness.state().panels.tab("channelmixerrgb"), 0);
    let adaptation = harness.get_by_role_and_label(Role::ComboBox, "Adaptation");
    assert_eq!(
        adaptation.accesskit_node().value().as_deref(),
        Some("CAT16 (CIECAM16)")
    );
    let illuminant = harness.get_by_role_and_label(Role::ComboBox, "Illuminant");
    assert_eq!(
        illuminant.accesskit_node().value().as_deref(),
        Some("D (daylight)")
    );
    harness.get_by_role_and_label(Role::Slider, "Illuminant temperature");
    for hidden in ["Illuminant hue", "Illuminant chroma"] {
        assert!(
            harness
                .query_by_role_and_label(Role::Slider, hidden)
                .is_none(),
            "{hidden} with daylight"
        );
    }
    harness.get_by_role_and_label(Role::Slider, "Gamut compression");
    harness.get_by_role_and_label(Role::Switch, "Clip negative RGB from gamut");
    let mapping = harness.get_by_role_and_label(Role::Button, "Area colour mapping");
    assert_eq!(mapping.accesskit_node().data().is_expanded(), Some(false));
    harness.get_by_role_and_label(Role::Button, CHECKER);
    let tabs = [
        ("R", "Red"),
        ("G", "Green"),
        ("B", "Blue"),
        ("Colourfulness", "Colourfulness"),
        ("Brightness", "Brightness"),
        ("Grey", "Grey"),
    ];
    for (i, (tab, rows)) in tabs.into_iter().enumerate() {
        let node = harness.get_by_role_and_label(Role::Tab, tab);
        assert!(!node.accesskit_node().is_disabled(), "{tab}");
        node.click();
        harness.run();
        harness.run();
        assert_eq!(
            harness.state().panels.tab("channelmixerrgb"),
            i + 1,
            "{tab}"
        );
        assert!(
            harness
                .query_by_role_and_label(Role::ComboBox, "Adaptation")
                .is_none(),
            "the CAT tab's rows under {tab}"
        );
        // Its own rows, darktable's page: Input R, G and B, then Normalise channels.
        for input in ["R", "G", "B"] {
            let slider = format!("{rows}, input {input}");
            harness.get_by_role_and_label(Role::Slider, &slider);
        }
        let normalise = format!("{rows}, normalise channels");
        harness.get_by_role_and_label(Role::Switch, &normalise);
        // Every other tab's rows are out of sight.
        for (_, other) in tabs.iter().filter(|(_, other)| *other != rows) {
            let slider = format!("{other}, input R");
            assert!(
                harness
                    .query_by_role_and_label(Role::Slider, &slider)
                    .is_none(),
                "{slider} under {tab}"
            );
        }
        // The colour checker under it, closed at first, as darktable's section.
        let group = harness.get_by_role_and_label(Role::Button, CHECKER);
        assert_eq!(group.accesskit_node().data().is_expanded(), Some(false));
    }
    assert!(
        harness
            .state()
            .changes
            .iter()
            .all(|change| matches!(change, Change::Tab { .. })),
        "{:?}",
        harness.state().changes
    );
}

#[test]
fn the_colour_checker_s_settings_are_drawn_disabled_and_set_nothing() {
    let mut harness = panel(&ColourCalibration, untouched(&ColourCalibration));
    // Tall enough for the CAT tab, its readout row too, with the group under it.
    harness.set_size(egui::vec2(400.0, 600.0));
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Calibrate with a colour checker")
        .click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Group {
            tool: "channelmixerrgb",
            group: "colour_checker"
        }]
    );
    harness.run();
    // darktable's settings for its colour checker, at darktable's defaults.
    let chart = harness.get_by_role_and_label(Role::ComboBox, "Colour checker chart");
    assert_eq!(
        chart.accesskit_node().value().as_deref(),
        Some("Xrite ColorChecker 24 pre-2014")
    );
    let optimise =
        harness.get_by_role_and_label(Role::ComboBox, "Colours the colour checker favours");
    assert_eq!(optimise.accesskit_node().value().as_deref(), Some("None"));
    let patches = harness.get_by_role_and_label(Role::Slider, "Colour checker patch scale");
    for node in [&chart, &optimise, &patches] {
        assert!(node.accesskit_node().is_disabled());
    }
    chart.click();
    patches.click();
    harness.run();
    harness.run();
    assert_eq!(harness.state().changes.len(), 1);
    assert!(
        harness
            .query_by_label("Datacolor SpyderCheckr Photo")
            .is_none()
    );
}

#[test]
fn rgb_primaries_draws_darktable_s_eight_sliders_in_order() {
    let tool: &'static dyn ProcessingTool = &RgbPrimaries;
    let mut state = untouched(tool);
    set(
        &mut state,
        "red_hue",
        ControlValue::Number(9.5),
        Some(Mark::Kept),
    );
    let purity = ControlValue::Number(-15.7);
    set(&mut state, "red_purity", purity, Some(Mark::Kept));
    let mut harness = panel(tool, state);
    harness.run();
    // One untitled tab, so no tab strip.
    assert!(harness.query_by_role(Role::Tab).is_none());
    let names = [
        "Red hue",
        "Red purity",
        "Green hue",
        "Green purity",
        "Blue hue",
        "Blue purity",
        "Tint hue",
        "Tint purity",
    ];
    let tops: Vec<f32> = names
        .iter()
        .map(|name| {
            harness
                .get_by_role_and_label(Role::Slider, name)
                .rect()
                .top()
        })
        .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    // Each value as darktable's slider shows it: one decimal, a primary's purity less
    // 100, signed while its range spans zero, zero as "+0.0", as the tint's purity's,
    // from 0, does not.
    for (name, value) in [
        ("Red hue", "+9.5°"),
        ("Red purity", "−15.7%"),
        ("Green purity", "+0.0%"),
        ("Tint hue", "+0.0°"),
        ("Tint purity", "0.0%"),
    ] {
        let row = harness.get_by_role_and_label(Role::Slider, name);
        assert_eq!(
            row.accesskit_node().value().as_deref(),
            Some(value),
            "{name}"
        );
    }
    assert!(harness.state().changes.is_empty());
}

/// The rows of Vignetting's page that hold a value, by their full names and roles, in
/// darktable's order.
const VIGNETTING: [(&str, Role); 10] = [
    ("Fall-off start", Role::Slider),
    ("Fall-off radius", Role::Slider),
    ("Brightness", Role::Slider),
    ("Saturation", Role::Slider),
    ("Horizontal centre", Role::Slider),
    ("Vertical centre", Role::Slider),
    ("Shape", Role::Slider),
    ("Automatic ratio", Role::Switch),
    ("Width/height ratio", Role::Slider),
    ("Dithering", Role::ComboBox),
];

/// Vignetting's section, tall enough for its whole page.
fn vignetting(state: ToolState) -> Harness<'static, Panel> {
    let mut harness = panel(&Vignetting, state);
    harness.set_size(egui::vec2(400.0, 640.0));
    harness
}

/// What screen readers hear of the rocker named `name`: its pressed state and its
/// description.
fn rocker_said(harness: &Harness<'_, Panel>, name: &str) -> (Option<Toggled>, String) {
    let node = harness.get_by_role_and_label(Role::Button, name);
    let node = node.accesskit_node();
    (node.toggled(), node.description().unwrap_or_default())
}

/// What screen readers hear of the header named `name`.
fn header_said(harness: &Harness<'_, Panel>, name: &str) -> String {
    let node = harness.get_by_role_and_label(Role::Button, name);
    node.accesskit_node().description().unwrap_or_default()
}

/// Whether the reset named `name` is drawn disabled.
fn reset_disabled(harness: &Harness<'_, Panel>, name: &str) -> bool {
    harness.get_by_label(name).accesskit_node().is_disabled()
}

/// Clicks at `at` with the pointer, as a person would where no node is.
fn click_at(harness: &mut Harness<'_, Panel>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

/// A switched tool off (decision 32) draws as it would on, at darktable's defaults,
/// but for its reset, unavailable, and its rocker, off, which screen readers hear as
/// "Not applied", the header no longer saying it (decision 115); a control's change
/// turns it on at once, the reset available, and the reset turns it off again.
#[test]
fn a_switched_tool_off_has_no_reset_and_its_rocker_says_not_applied() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.run();
    let reset = |harness: &Harness<'_, Panel>| reset_disabled(harness, "Reset Vignetting");
    let off = (Some(Toggled::False), "Not applied".to_owned());
    assert!(reset(&harness));
    assert_eq!(rocker_said(&harness, "Apply Vignetting"), off);
    assert!(!header_said(&harness, "Vignetting").starts_with("Not applied"));
    // Nothing else is drawn disabled.
    for (name, role) in VIGNETTING {
        let node = harness.get_by_role_and_label(role, name);
        assert!(!node.accesskit_node().is_disabled(), "{name}");
    }

    harness.get_by_label("Automatic ratio").click();
    harness.run();
    assert!(harness.state().state.enabled && harness.state().state.edited);
    assert!(!reset(&harness));
    assert_eq!(
        rocker_said(&harness, "Apply Vignetting"),
        (Some(Toggled::True), "Applied with your changes".to_owned())
    );

    harness.get_by_label("Reset Vignetting").click();
    harness.run();
    assert!(!harness.state().state.enabled);
    assert!(reset(&harness));
    assert_eq!(rocker_said(&harness, "Apply Vignetting"), off);
}

/// A click on the rocker (decision 115) turns the tool on, then off, as one `Enable`
/// each, shown at once, and never opens or closes its section; turned off, the tool
/// keeps its values, which its reset still clears.
#[test]
fn a_click_on_the_rocker_turns_the_tool_on_and_off_and_never_opens_it() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.state_mut().open = false;
    harness.run();
    let at = |harness: &Harness<'_, Panel>| {
        let rocker = harness.get_by_role_and_label(Role::Button, "Apply Vignetting");
        rocker.rect().center()
    };
    let enable = |on| Change::Enable {
        tool: "vignette",
        on,
    };
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(true)]);
    assert!(!harness.state().open);
    assert!(harness.state().state.enabled);
    assert_eq!(
        rocker_said(&harness, "Apply Vignetting"),
        (Some(Toggled::True), "Applied at its defaults".to_owned())
    );
    // On at its defaults: nothing for ↺ to undo, the rocker turning it off.
    assert!(reset_disabled(&harness, "Reset Vignetting"));

    let brightness = ControlValue::Number(-0.2);
    set(
        &mut harness.state_mut().state,
        "brightness",
        brightness.clone(),
        Some(Mark::Kept),
    );
    harness.state_mut().changes.clear();
    harness.run();
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(false)]);
    assert!(!harness.state().open);
    let state = &harness.state().state;
    assert!(!state.enabled && state.edited);
    assert_eq!(control(state, "brightness").unwrap().value, brightness);
    assert_eq!(
        rocker_said(&harness, "Apply Vignetting"),
        (
            Some(Toggled::False),
            "Turned off; your changes are kept".to_owned()
        )
    );
    assert!(!reset_disabled(&harness, "Reset Vignetting"));
}

/// A click on the header but its rocker and buttons opens the tool, and never turns it
/// on (decision 115).
#[test]
fn a_click_on_the_header_opens_the_tool_and_never_turns_it_on() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.state_mut().open = false;
    harness.run();
    let title = harness.get_by_role_and_label(Role::Button, "Vignetting");
    let title = title.rect().center();
    click_at(&mut harness, title);
    assert_eq!(
        harness.state().changes,
        [Change::Toggle {
            tool: "vignette",
            shift: false
        }]
    );
    assert!(harness.state().open && !harness.state().state.enabled);
}

/// Space on the focused rocker turns the tool on, as a click does, its section left
/// as it is.
#[test]
fn space_on_the_focused_rocker_turns_the_tool_on() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.state_mut().open = false;
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Enable {
            tool: "vignette",
            on: true
        }]
    );
    assert!(!harness.state().open);
}

/// Screen readers hear the rocker as a toggle button named "Apply <Tool>" whatever its
/// state, pressed while the tool is on, described by it (decision 115), in every
/// language, and ↺ is enabled exactly while the tool holds the person's changes.
#[test]
fn the_rocker_is_named_once_and_described_and_reset_follows_the_changes() {
    let mut harness = vignetting(untouched(&Vignetting));
    let cases = [
        (false, false, Toggled::False, "Not applied", true),
        (true, false, Toggled::True, "Applied at its defaults", true),
        (
            true,
            true,
            Toggled::True,
            "Applied with your changes",
            false,
        ),
        (
            false,
            true,
            Toggled::False,
            "Turned off; your changes are kept",
            false,
        ),
    ];
    for (enabled, edited, toggled, said, reset) in cases {
        let mut state = untouched(&Vignetting);
        state.enabled = enabled;
        if edited {
            set(&mut state, "brightness", ControlValue::Number(-0.2), None);
        }
        harness.state_mut().state = state;
        harness.run();
        assert_eq!(
            rocker_said(&harness, "Apply Vignetting"),
            (Some(toggled), said.to_owned()),
            "{said}"
        );
        assert_eq!(
            reset_disabled(&harness, "Reset Vignetting"),
            reset,
            "{said}"
        );
        assert!(!header_said(&harness, "Vignetting").starts_with("Not applied"));
    }
    for (locale, name) in [
        (Locale::EnGb, "Apply Vignetting"),
        (Locale::Uk, "Застосувати: Віньєтування"),
        (Locale::Pl, "Zastosuj: Winietowanie"),
    ] {
        apertrust_ui::set_locale(&harness.ctx, locale);
        harness.run();
        harness.get_by_role_and_label(Role::Button, name);
    }
}

/// An always-on tool has a fixed rocker (decision 115): no button, out of the tree and
/// taking no click, a click on it opening the section as the header's; the header says
/// "Always applied". Where the photo does not run it, its rocker is off and still no
/// button, the header saying "Not applied". ↺ follows its values.
#[test]
fn an_always_on_tool_has_a_fixed_rocker_that_takes_no_click() {
    let mut harness = panel(&InputColourProfile, untouched(&InputColourProfile));
    harness.state_mut().open = false;
    harness.run();
    let (name, rocker, reset) = (
        "Input colour profile",
        "Apply Input colour profile",
        "Reset Input colour profile",
    );
    assert!(harness.query_by_label(rocker).is_none());
    assert!(header_said(&harness, name).starts_with("Always applied\n"));
    assert!(reset_disabled(&harness, reset));
    // The slot's middle, 16 points from the section's edge, under the header's toggle.
    let header = harness.get_by_role_and_label(Role::Button, name).rect();
    click_at(&mut harness, pos2(header.left() + 14.0, header.center().y));
    assert_eq!(
        harness.state().changes,
        [Change::Toggle {
            tool: "colorin",
            shift: false
        }]
    );

    harness.state_mut().state.edited = true;
    harness.run();
    assert!(!reset_disabled(&harness, reset));

    harness.state_mut().state.enabled = false;
    harness.run();
    assert!(harness.query_by_label(rocker).is_none());
    assert!(header_said(&harness, name).starts_with("Not applied\n"));
}

/// A tool on by default (decision 115) has a rocker like a switched tool's: On at
/// first, a click turning it off with its values kept, and on again; ↺ disabled while
/// it is off at its defaults. Where the history's end leaves it not applied (decision
/// 78), not `enabled` but not `off`, its rocker is Off and a button, a click turning it
/// on.
#[test]
fn exposure_s_rocker_turns_it_off_and_on() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.state_mut().open = false;
    harness.run();
    assert!(!header_said(&harness, "Exposure").starts_with("Always applied"));
    assert_eq!(
        rocker_said(&harness, "Apply Exposure"),
        (Some(Toggled::True), "Applied at its defaults".to_owned())
    );
    let enable = |on| Change::Enable {
        tool: "exposure",
        on,
    };
    let at = |harness: &Harness<'_, Panel>| {
        let rocker = harness.get_by_role_and_label(Role::Button, "Apply Exposure");
        rocker.rect().center()
    };
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(false)]);
    assert!(!harness.state().open);
    let state = &harness.state().state;
    assert!(!state.enabled && state.off && !state.edited);
    assert_eq!(
        rocker_said(&harness, "Apply Exposure"),
        (Some(Toggled::False), "Not applied".to_owned())
    );
    assert!(reset_disabled(&harness, "Reset Exposure"));
    harness.state_mut().changes.clear();
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(true)]);
    let state = &harness.state().state;
    assert!(state.enabled && !state.off);

    // The history's end before its default step.
    let mut state = untouched(&Exposure);
    (state.enabled, state.off) = (false, false);
    let mut harness = panel(&Exposure, state);
    harness.run();
    assert_eq!(
        rocker_said(&harness, "Apply Exposure"),
        (Some(Toggled::False), "Not applied".to_owned())
    );
    assert!(!header_said(&harness, "Exposure").starts_with("Not applied"));
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(true)]);
    assert!(harness.state().state.enabled);
}

/// While the photo takes no edits the rocker shows its state and takes no click.
#[test]
fn the_rocker_takes_no_click_while_the_photo_takes_no_edits() {
    let mut state = untouched(&Vignetting);
    state.enabled = true;
    let mut harness = vignetting(state);
    harness.state_mut().editable = false;
    harness.run();
    let rocker = harness.get_by_role_and_label(Role::Button, "Apply Vignetting");
    assert!(rocker.accesskit_node().is_disabled());
    assert_eq!(rocker.accesskit_node().toggled(), Some(Toggled::True));
    let rocker = rocker.rect().center();
    click_at(&mut harness, rocker);
    assert!(harness.state().changes.is_empty());
    assert!(harness.state().state.enabled);
}

/// A rocker's click is said politely, the tool named.
#[test]
fn a_rocker_s_click_is_said_with_its_tool() {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let words = translator(&ctx);
    assert_eq!(enable_said(&words, "vignette", true), "Vignetting applied");
    assert_eq!(
        enable_said(&words, "vignette", false),
        "Vignetting turned off"
    );
}

#[test]
fn vignetting_draws_darktable_s_page_in_order() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.run();
    // One untitled tab, so no tab strip.
    assert!(harness.query_by_role(Role::Tab).is_none());
    let top = |name: &str, role: Role| harness.get_by_role_and_label(role, name).rect().top();
    let tops: Vec<f32> = VIGNETTING
        .iter()
        .map(|&(name, role)| top(name, role))
        .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    // darktable's "position / form" after the strengths, a plain group holding the rest.
    let group = harness.get_by_role_and_label(Role::Group, "Position / form");
    let label = group.rect().top();
    assert!(tops[3] < label && label < tops[4], "{label} among {tops:?}");
    group.get_by_role_and_label(Role::ComboBox, "Dithering");
    // Each value as darktable's slider writes it, with its digits, in the page's
    // order; brightness and saturation at darktable's −0.5, signed as their ranges span
    // zero, as the centres' do. The radii are in percent, the rest numbers.
    let mut values: Vec<(f32, String)> = harness
        .get_all_by_role(Role::Slider)
        .map(|node| {
            let value = node.accesskit_node().value().unwrap_or_default();
            (node.rect().top(), value)
        })
        .collect();
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let values: Vec<&str> = values.iter().map(|(_, value)| value.as_str()).collect();
    assert_eq!(
        values,
        [
            "80.00%", "50.00%", "−0.500", "−0.500", "+0.000", "+0.000", "1.00", "1.000"
        ]
    );
    assert_eq!(heard(&harness, "Fall-off start").as_deref(), Some("80.00%"));
    assert_eq!(
        heard(&harness, "Fall-off radius").as_deref(),
        Some("50.00%")
    );
    let dithering = harness.get_by_role_and_label(Role::ComboBox, "Dithering");
    assert_eq!(dithering.accesskit_node().value().as_deref(), Some("Off"));
    assert!(harness.state().changes.is_empty());
}

#[test]
fn vignetting_s_ratio_is_drawn_disabled_while_automatic_ratio_is_on() {
    const RATIO: &str = "Width/height ratio";
    let at = ControlValue::Number(1.5);
    let reported = |autoratio: bool| {
        let mut state = untouched(&Vignetting);
        set(&mut state, "whratio", at.clone(), Some(Mark::Kept));
        let mark = autoratio.then_some(Mark::Kept);
        set(&mut state, "autoratio", ControlValue::Bool(autoratio), mark);
        report_availability(&Vignetting, &mut state);
        state
    };
    let ratio = |harness: &Harness<'_, Panel>| {
        let row = harness.get_by_role_and_label(Role::Slider, RATIO);
        let shown = control(&harness.state().state, "whratio")
            .unwrap()
            .value
            .clone();
        let node = row.accesskit_node();
        (node.is_disabled(), node.numeric_value(), shown)
    };
    let toggle = |harness: &mut Harness<'static, Panel>| {
        harness
            .get_by_role_and_label(Role::Switch, "Automatic ratio")
            .click();
        harness.run();
    };
    let mut harness = vignetting(reported(false));
    harness.run();
    assert_eq!(ratio(&harness), (false, Some(1.5), at.clone()));
    // Automatic ratio on: while the change is pending, the ratio is disabled at once,
    // keeping its value, and so after the session's report.
    toggle(&mut harness);
    let autoratio = |on| Change::Set {
        tool: "vignette",
        control: "autoratio",
        value: ControlValue::Bool(on),
        done: true,
    };
    assert_eq!(harness.state().changes, [autoratio(true)]);
    assert_eq!(ratio(&harness), (true, Some(1.5), at.clone()));
    harness.state_mut().state = reported(true);
    harness.run();
    assert_eq!(ratio(&harness), (true, Some(1.5), at.clone()));
    // Disabled, it takes no change.
    drag(&mut harness, RATIO, 0.25);
    harness.get_by_role_and_label(Role::Slider, RATIO).focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(harness.state().changes.len(), 1);
    // Off again: live at once, its value as it was.
    toggle(&mut harness);
    assert_eq!(harness.state().changes, [autoratio(true), autoratio(false)]);
    assert_eq!(ratio(&harness), (false, Some(1.5), at));
}

/// Demosaic's page as darktable's `gui_changed` shows it for the photo's method, each
/// row with its value, by its full name: on a Bayer raw, RCD, colour smoothing, match
/// greens and capture sharpen; on an X-Trans raw, Markesteijn 1-pass and the same but
/// match greens. The method is live and lists the sensor's methods alone, as the
/// session reports them (decision 30), the unported disabled: a Bayer raw's PPG, never
/// an X-Trans raw's VNG, and the reverse. Capture sharpen, not ported, is disabled,
/// and, off, hides its group.
#[test]
fn demosaic_draws_darktable_s_rows_for_the_photo_s_method() {
    let bayer = testing::image();
    let mut x_trans = testing::image();
    x_trans.camera.as_mut().unwrap().cfa = Some(apertrust_plugin::Pattern {
        width: 6,
        height: 6,
        values: vec![
            1, 1, 0, 1, 1, 2, 1, 1, 2, 1, 1, 0, 2, 0, 1, 0, 2, 1, 1, 1, 2, 1, 1, 0, 1, 1, 0, 1, 1,
            2, 0, 2, 1, 2, 0, 1,
        ],
    });
    let rows = |photo: &ImageContext, listed: &str, unlisted: &str| {
        let mut state = untouched(&Demosaic);
        let defaults = Demosaic.defaults(photo);
        let shown = state
            .controls
            .iter_mut()
            .find(|c| c.control == "demosaicing_method")
            .unwrap();
        // The photo's method and options, as the session reports them.
        shown.value = defaults.get("demosaicing_method").unwrap().clone();
        shown.default = shown.value.clone();
        shown.options = Demosaic.options("demosaicing_method", photo);
        let mut harness = panel(&Demosaic, state);
        harness.set_size(egui::vec2(400.0, 400.0));
        harness.run();
        assert!(harness.query_by_role(Role::Tab).is_none());
        assert!(harness.query_by_label("Capture sharpen controls").is_none());
        let mut rows: Vec<(f32, String, Option<String>, bool)> = harness
            .get_all_by_role(Role::ComboBox)
            .chain(harness.get_all_by_role(Role::Switch))
            .map(|node| {
                let n = node.accesskit_node();
                let name = n.label().unwrap_or_default();
                (node.rect().top(), name, n.value(), n.is_disabled())
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The list holds the sensor's methods, the unported disabled.
        harness
            .get_by_role_and_label(Role::ComboBox, "Demosaicing method")
            .click();
        harness.run();
        assert!(harness.get_by_label(listed).accesskit_node().is_disabled());
        assert!(harness.query_by_label(unlisted).is_none());
        assert!(harness.state().changes.is_empty());
        rows.into_iter()
            .map(|(_, name, value, disabled)| (name, value, disabled))
            .collect::<Vec<_>>()
    };
    let row = |name: &str, value: Option<&str>, disabled| {
        (name.to_owned(), value.map(str::to_owned), disabled)
    };
    let colour_smoothing = row("Colour smoothing", Some("Disabled"), false);
    let capture = row("Capture sharpen", None, true);
    assert_eq!(
        rows(&bayer, "PPG", "VNG"),
        [
            row("Demosaicing method", Some("RCD"), false),
            colour_smoothing.clone(),
            row("Match greens", Some("Disabled"), false),
            capture.clone(),
        ]
    );
    assert_eq!(
        rows(&x_trans, "VNG", "PPG"),
        [
            row("Demosaicing method", Some("Markesteijn 1-pass"), false),
            colour_smoothing,
            capture,
        ]
    );

    // A Bayer raw whose edit, from an X-Trans raw's, holds Markesteijn 1-pass: shown
    // chosen, described as not available for this photo, last in the list and
    // disabled, its rows following it as stored (decision 30; Gaps 2).
    let mut state = untouched(&Demosaic);
    let shown = state
        .controls
        .iter_mut()
        .find(|c| c.control == "demosaicing_method")
        .unwrap();
    let markesteijn = Demosaic.defaults(&x_trans);
    shown.value = markesteijn.get("demosaicing_method").unwrap().clone();
    shown.options = Demosaic.options("demosaicing_method", &bayer);
    let mut harness = panel(&Demosaic, state);
    harness.set_size(egui::vec2(400.0, 400.0));
    harness.run();
    let method = harness.get_by_role_and_label(Role::ComboBox, "Demosaicing method");
    let node = method.accesskit_node();
    assert_eq!(node.value().as_deref(), Some("Markesteijn 1-pass"));
    assert_eq!(
        node.description().as_deref(),
        Some("Not available for this photo")
    );
    assert!(harness.query_by_label("Match greens").is_none());
    harness
        .get_by_role_and_label(Role::ComboBox, "Demosaicing method")
        .click();
    harness.run();
    let stored = harness.get_by_label("Markesteijn 1-pass");
    assert!(stored.accesskit_node().is_disabled());
    let last = harness
        .get_by_label("Photosite colour (debug)")
        .rect()
        .top();
    assert!(stored.rect().top() > last);
}

/// A tool's pickers are drawn only where its pick is built: Exposure's quad is not
/// yet, Sample's are. On a photo opening or open for viewing only each is disabled,
/// saying why, and sends nothing.
#[test]
fn pickers_are_drawn_where_their_pick_is_built_and_disabled_saying_why() {
    let pickers = |harness: &Harness<'_, Panel>| {
        harness
            .query_all_by_role(Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .filter(|label| label.contains("-picker-"))
            .collect::<Vec<_>>()
    };
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.run();
    assert_eq!(pickers(&harness), Vec::<String>::new());

    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    assert_eq!(
        pickers(&harness),
        [
            "tool-sample-picker-brightness-full",
            "tool-sample-picker-spread-full",
            "tool-sample-picker-show-full"
        ]
    );
    // Each tooltip is its promise, a picker of both kinds ending with the area's hint.
    let quad = harness.get_by_role_and_label(Role::Button, "tool-sample-picker-brightness-full");
    assert_eq!(
        quad.accesskit_node().description().as_deref(),
        Some("tool-sample-picker-brightness-promise")
    );
    let spread = harness.get_by_role_and_label(Role::Button, "tool-sample-picker-spread-full");
    let tip = spread.accesskit_node().description().unwrap_or_default();
    assert!(
        tip.starts_with("tool-sample-picker-spread-promise\n"),
        "{tip}"
    );

    let why = "Opening IMG_2041…";
    harness.state_mut().why = Some(why);
    harness.run();
    let quad = harness.get_by_role_and_label(Role::Button, "tool-sample-picker-brightness-full");
    assert!(quad.accesskit_node().is_disabled());
    assert_eq!(quad.accesskit_node().description().as_deref(), Some(why));
    quad.click();
    harness.run();
    assert_eq!(harness.state().changes, []);
}

/// `testing::Sample`'s picker rows as the panel draws them, its brightness quad on,
/// beside a photo with the area's marks focused after a key, at twice the size: only the
/// rows with pickers, so the snapshot shows the pickers alone. Accepted with
/// `UPDATE_SNAPSHOTS=1`, reviewed like a golden image.
fn photograph_pickers(which: Builtin, name: &str) {
    use crate::pickers::{OnPhoto, label as picker_label, name as picker_name, on_photo};
    use apertrust_engine::session::Region;

    const BRIGHTNESS: PickerRef = PickerRef::Tool {
        tool: "sample",
        picker: "brightness",
    };
    let state = untouched(&Sample);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(720.0, 300.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui(move |ui| {
            let ctx = ui.ctx().clone();
            let t = theme(&ctx);
            let colours = &t.colors;
            (ui.painter()).rect_filled(ctx.content_rect(), 0.0, colours.photo_surround);
            let panel = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(300.0, 300.0));
            ui.painter().rect_filled(panel, 0.0, colours.panel);
            let words = translator(&ctx);
            let groups = |_: &str| GROUP_OPEN;
            let pickers = Pickers {
                drawn: &["sample"],
                on: Some(BRIGHTNESS),
                enabled: true,
                why: None,
                ..Pickers::NONE
            };
            let page = Page {
                words: &words,
                tool: &Sample,
                state: &state,
                editable: true,
                groups: &groups,
                pickers: &pickers,
                controls: Default::default(),
            };
            let inside = egui::UiBuilder::new().max_rect(panel.shrink(12.0));
            ui.scope_builder(inside, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let rows = Sample.definition().rows();
                let top = ui.cursor().top();
                for row in rows.filter(|row| row.pickers().next().is_some()) {
                    draw_row(ui, &page, row, top, &mut Vec::new());
                }
            });
            // A sky over a pale wall over earth, as the wireframe's photo.
            let photo = egui::Rect::from_min_size(pos2(330.0, 40.0), egui::vec2(360.0, 220.0));
            let bands = [(141, 162, 181), (217, 210, 196), (110, 91, 69)];
            for (i, (r, g, b)) in bands.into_iter().enumerate() {
                let third = photo.height() / 3.0;
                let band = egui::Rect::from_min_size(
                    photo.min + egui::vec2(0.0, i as f32 * third),
                    egui::vec2(photo.width(), third),
                );
                let colour = egui::Color32::from_rgb(r, g, b);
                ui.painter().rect_filled(band, 0.0, colour);
            }
            let name = picker_name(&words, Sample.definition(), "brightness");
            let on = OnPhoto {
                picker: BRIGHTNESS,
                kind: PickerKind::Area,
                area: photo,
                photo,
                fitted: photo.size(),
                pixels: [720, 440],
                region: Region::Area([0.2, 0.3, 0.7, 0.65]),
                switched: Region::Point([0.5, 0.5]),
                colour: egui::Color32::TRANSPARENT,
                name: &name,
                label: &picker_label(&words, Sample.definition(), "brightness"),
                badge: apertrust_ui::Icon::Pick,
                panning: false,
            };
            on_photo(ui, &on);
        });
    harness.run();
    // The focus ring shows after a key, as on any control.
    harness
        .get_by(|node| node.role() == Role::Group && node.value().is_some())
        .focus();
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.snapshot(name);
}

#[test]
fn pickers_in_the_dark_theme() {
    photograph_pickers(Builtin::Dark, "pickers-dark");
}

#[test]
fn pickers_in_the_light_theme() {
    photograph_pickers(Builtin::Light, "pickers-light");
}

/// A button's writes, one gesture: one write ends it at once; several are every one
/// but the last `done: false`; none on a photo open for viewing only, nor for a tool
/// or action there is not.
#[test]
fn a_button_s_writes_are_one_gesture() {
    use apertrust_tools::processing::orientation::Orientation;
    use apertrust_tools::{Base, Owned, Setting, ToolValues};

    /// Orientation, its rotate writing a second control too.
    struct Twice;
    impl ProcessingTool for Twice {
        fn definition(&self) -> &'static ProcessingDefinition {
            Orientation.definition()
        }
        fn owns(&self) -> &'static [Owned] {
            Orientation.owns()
        }
        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }
        fn action(
            &self,
            _: &str,
            _: &Controls,
            _: &PublishedValues,
            _: &ImageContext,
        ) -> Option<Controls> {
            let mut writes = Controls::new();
            writes.set("first", ControlValue::Choice(1));
            writes.set("second", ControlValue::Choice(2));
            Some(writes)
        }
    }

    let image = testing::image();
    let values = Orientation.defaults(&image);
    let orientation: &[&dyn ProcessingTool] = &[&Orientation];
    let read = PublishedValues::new();
    assert_eq!(
        action_writes(
            orientation,
            "flip",
            "rotate_cw",
            &values,
            &read,
            &image,
            false
        ),
        [("orientation", ControlValue::Choice(6), true)]
    );
    assert!(
        action_writes(
            orientation,
            "flip",
            "rotate_cw",
            &values,
            &read,
            &image,
            true
        )
        .is_empty()
    );
    assert!(action_writes(orientation, "flip", "spin", &values, &read, &image, false).is_empty());
    assert!(
        action_writes(
            orientation,
            "exposure",
            "rotate_cw",
            &values,
            &read,
            &image,
            false
        )
        .is_empty()
    );
    let twice: &[&dyn ProcessingTool] = &[&Twice];
    let dones: Vec<bool> = action_writes(twice, "flip", "rotate_cw", &values, &read, &image, false)
        .into_iter()
        .map(|(_, _, done)| done)
        .collect();
    assert_eq!(dones, [false, true]);
}

/// Orientation's page as darktable draws it: the transform label with darktable's
/// four buttons inline, each named, and show guides with the guide settings button
/// drawn disabled. A button reports its action on the values shown, which the tool
/// turns as darktable's `do_rotate` does; a double-click on the label, or Delete on it
/// focused, resets.
#[test]
fn orientation_draws_its_buttons_and_a_click_runs_one() {
    use apertrust_tools::processing::orientation::Orientation;
    let mut harness = panel(&Orientation, untouched(&Orientation));
    harness.run();
    let buttons: Vec<(String, bool)> = harness
        .get_all_by_role(Role::Button)
        .map(|node| {
            let n = node.accesskit_node();
            (n.label().unwrap_or_default(), n.is_disabled())
        })
        .filter(|(label, _)| label.starts_with("Rotate") || label.starts_with("Flip"))
        .collect();
    let names = [
        "Rotate 90° anticlockwise",
        "Rotate 90° clockwise",
        "Flip horizontally",
        "Flip vertically",
    ];
    assert_eq!(buttons, names.map(|name| (name.to_owned(), false)).to_vec());
    assert!(
        harness
            .get_by_label("Transform")
            .accesskit_node()
            .label()
            .is_some()
    );
    let guides = harness.get_by_label("Show guides");
    assert!(guides.accesskit_node().is_disabled());
    let settings = harness.get_by_label("Change global guide settings. These settings apply globally, to every tool that shows guide overlays.");
    assert!(settings.accesskit_node().is_disabled());

    harness.get_by_label("Rotate 90° clockwise").click();
    harness.run();
    let changes = std::mem::take(&mut harness.state_mut().changes);
    let [
        Change::Action {
            tool: "flip",
            action: "rotate_cw",
            values,
        },
    ] = &changes[..]
    else {
        panic!("{changes:?}");
    };
    // On auto, the photo's own orientation, none here: a quarter turn clockwise.
    let image = testing::image();
    let read = PublishedValues::new();
    let writes = Orientation
        .action("rotate_cw", values, &read, &image)
        .unwrap();
    assert_eq!(
        writes.get("orientation"),
        Some(&ControlValue::Choice(6)),
        "rotate_cw_90, darktable's 5"
    );

    // Half a second on, so the button's click makes no double-click; then two clicks
    // on the label a frame apart.
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness.get_by_label("Transform").click();
        harness.step();
    }
    harness.step();
    let reset = Change::Reset {
        tool: "flip",
        control: "orientation",
    };
    let changes = std::mem::take(&mut harness.state_mut().changes);
    assert!(changes.contains(&reset), "{changes:?}");

    // Delete on the focused label resets too, as a slider's does.
    harness.get_by_label("Transform").focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(harness.state().changes, std::slice::from_ref(&reset));
}

/// Output colour profile's page as darktable's `gui_init` draws it: Export profile
/// alone, by its full name, at sRGB (web-safe), with no tab strip. It is drawn
/// disabled, as sRGB is the only profile an edit can choose until the display path
/// converts from the edit's profile (decision 26).
#[test]
fn output_colour_profile_draws_export_profile_at_srgb_disabled() {
    let mut harness = panel(&OutputColourProfile, untouched(&OutputColourProfile));
    harness.run();
    assert!(harness.query_by_role(Role::Tab).is_none());
    let rows: Vec<(String, Option<String>, bool)> = harness
        .get_all_by_role(Role::ComboBox)
        .map(|node| {
            let n = node.accesskit_node();
            (n.label().unwrap_or_default(), n.value(), n.is_disabled())
        })
        .collect();
    assert_eq!(
        rows,
        [(
            "Export profile".to_owned(),
            Some("sRGB (web-safe)".to_owned()),
            true
        )]
    );
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    assert!(harness.state().changes.is_empty());
}

/// Input colour profile's page as darktable's `gui_init` draws it: Input profile,
/// Working profile and Gamut clipping, by their full names, with no tab strip, on a
/// colour raw at the standard colour matrix. Working profile, porting its default
/// alone, is drawn disabled; Input profile's list holds the photo's matrix and
/// darktable's fifteen built-in profiles, the thirteen not ported disabled, and
/// choosing a linear one sends it; Gamut clipping's five are all enabled, and choosing
/// one sends it.
#[test]
fn input_colour_profile_draws_darktable_s_three_lists() {
    let mut harness = panel(&InputColourProfile, untouched(&InputColourProfile));
    harness.set_size(egui::vec2(400.0, 700.0));
    harness.run();
    assert!(harness.query_by_role(Role::Tab).is_none());
    let rows: Vec<(String, Option<String>, bool)> = harness
        .get_all_by_role(Role::ComboBox)
        .map(|node| {
            let n = node.accesskit_node();
            (n.label().unwrap_or_default(), n.value(), n.is_disabled())
        })
        .collect();
    let row =
        |name: &str, value: &str, disabled| (name.to_owned(), Some(value.to_owned()), disabled);
    assert_eq!(
        rows,
        [
            row("Input profile", "Standard colour matrix", false),
            row("Working profile", "Linear Rec2020 RGB", true),
            row("Gamut clipping", "Off", false),
        ]
    );
    harness
        .get_by_role_and_label(Role::ComboBox, "Input profile")
        .click();
    harness.run();
    assert!(harness.query_by_label("Embedded matrix").is_none());
    for (option, disabled) in [
        ("sRGB", true),
        ("Linear XYZ", true),
        ("BRG (for testing)", true),
        ("Linear Rec709 RGB", false),
    ] {
        let node = harness.get_by_label(option);
        assert_eq!(node.accesskit_node().is_disabled(), disabled, "{option}");
    }
    assert!(harness.state().changes.is_empty());
    harness.get_by_label("Linear Rec709 RGB").click();
    harness.run();
    let lin_rec709 = apertrust_tools::processing::input_colour_profile::INPUT_PROFILES
        .iter()
        .position(|&p| p == "lin_rec709")
        .unwrap();
    let chosen = Change::Set {
        tool: "colorin",
        control: "type",
        value: ControlValue::Choice(lin_rec709 as u32),
        done: true,
    };
    assert_eq!(harness.state().changes, std::slice::from_ref(&chosen));
    // The disabled row sends nothing.
    harness
        .get_by_role_and_label(Role::ComboBox, "Working profile")
        .click();
    harness.run();
    assert_eq!(harness.state().changes, std::slice::from_ref(&chosen));
    harness
        .get_by_role_and_label(Role::ComboBox, "Gamut clipping")
        .click();
    harness.run();
    for option in [
        "sRGB",
        "Adobe RGB (compatible)",
        "Linear Rec709 RGB",
        "Linear Rec2020 RGB",
    ] {
        let node = harness.get_by_label(option);
        assert!(!node.accesskit_node().is_disabled(), "{option}");
    }
    harness.get_by_label("Adobe RGB (compatible)").click();
    harness.run();
    let clipped = Change::Set {
        tool: "colorin",
        control: "normalize",
        value: ControlValue::Choice(2),
        done: true,
    };
    assert_eq!(harness.state().changes, [chosen, clipped]);
}

/// Input colour profile's page, then its Input profile list open, in the dark theme.
#[test]
fn input_colour_profile_in_the_dark_theme() {
    let mut results = egui_kittest::SnapshotResults::new();
    let state = untouched(&InputColourProfile);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(320.0, 560.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            let groups = |_: &str| GROUP_OPEN;
            section(
                ui,
                &InputColourProfile,
                &state,
                Head {
                    open: true,
                    ..Head::default()
                },
                &Panels::default(),
                &groups,
                true,
                None,
                &Pickers::NONE,
            );
        });
    harness.run();
    harness.snapshot("input-colour-profile");
    harness
        .get_by_role_and_label(Role::ComboBox, "Input profile")
        .click();
    harness.run();
    harness.snapshot("input-colour-profile-list");
    results.extend_harness(&mut harness);
}

/// AgX's page as darktable draws it: on Settings, Read exposure drawn disabled until
/// what it runs is built, dynamic range scaling live, and the three collapsible groups, Show curve disabled, Advanced curve
/// parameters showing the gamma only while the pivot is not kept on the diagonal; on
/// Primaries, while adjustments are on, Reset primaries' menu button, and the primaries
/// before tone mapping, Reverse all with Set from above at its end, which runs on the
/// values shown and is disabled at once as Reverse all turns on, and while Reverse all
/// is off the purity boosts after it.
#[test]
fn agx_draws_darktable_s_page_its_actions_disabled() {
    let mut harness = panel(&Agx, untouched(&Agx));
    harness.set_size(egui::vec2(400.0, 1600.0));
    harness.run();
    let tabs: Vec<String> = harness
        .get_all_by_role(Role::Tab)
        .map(|tab| tab.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(tabs, ["Settings", "Primaries"]);
    let disabled = |harness: &Harness<'_, Panel>, role, label: &str| {
        harness
            .get_by_role_and_label(role, label)
            .accesskit_node()
            .is_disabled()
    };
    assert!(!disabled(&harness, Role::Button, "Read exposure"));
    assert!(!disabled(&harness, Role::Slider, "Dynamic range scaling"));
    assert!(!disabled(&harness, Role::Slider, "White relative exposure"));
    assert!(!disabled(&harness, Role::Slider, "Pivot relative exposure"));
    for group in ["Advanced curve parameters", "Look"] {
        assert!(!disabled(&harness, Role::Button, group), "{group}");
    }
    // Show curve has nothing behind it yet, so it is disabled, as a tab with no rows.
    assert!(disabled(&harness, Role::Button, "Show curve"));
    assert!(harness.query_by_label("Curve y gamma").is_none());

    // Kept open by the shell, Show curve stays closed; the advanced parameters open.
    for group in ["show_curve", "advanced_curve_parameters"] {
        harness.state_mut().groups.insert(group, true);
    }
    harness.run();
    let show_curve = harness.get_by_role_and_label(Role::Button, "Show curve");
    assert_eq!(
        show_curve.accesskit_node().data().is_expanded(),
        Some(false)
    );
    assert!(harness.query_by_label("Curve y gamma").is_some());
    set(
        &mut harness.state_mut().state,
        "auto_gamma",
        ControlValue::Bool(true),
        None,
    );
    harness.run();
    assert!(harness.query_by_label("Curve y gamma").is_none());

    harness.state_mut().panels.apply(&Change::Tab {
        tool: "agx",
        tab: 1,
    });
    harness.run();
    assert!(!disabled(&harness, Role::Button, "Reset primaries"));
    assert!(!disabled(&harness, Role::Button, "Set from above"));
    assert!(harness.query_by_label("Red attenuation").is_some());
    assert!(harness.query_by_label("Red purity boost").is_some());
    harness
        .get_by_role_and_label(Role::Button, "Set from above")
        .click();
    harness.run();
    let pressed = harness.state().changes.last();
    assert!(
        matches!(
            pressed,
            Some(Change::Action {
                tool: "agx",
                action: "set_from_above",
                ..
            })
        ),
        "{pressed:?}"
    );
    // Reverse all on: Set from above is disabled at once, on the change pending.
    harness
        .get_by_role_and_label(Role::Switch, "Reverse all")
        .click();
    harness.run();
    assert!(harness.query_by_label("Red purity boost").is_none());
    assert!(disabled(&harness, Role::Button, "Set from above"));
    let state = &harness.state().state;
    let shown = state.actions.iter().find(|a| a.id == "set_from_above");
    assert_eq!(shown.map(|a| a.available), Some(false));
    // So is its registry action, as the mirror shows the change pending.
    let mirrored = crate::actions::tool_action_bits(std::slice::from_ref(state));
    let at = (crate::actions::tool_actions().iter())
        .position(|a| a.id.0 == "tool-agx-set_from_above")
        .unwrap();
    assert_eq!(mirrored & (1 << at), 0);
    set(
        &mut harness.state_mut().state,
        "disable_primaries_adjustments",
        ControlValue::Bool(true),
        None,
    );
    harness.run();
    for gone in ["Red attenuation", "Reset primaries", "Set from above"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone}");
    }
    assert!(harness.state().changes.iter().all(|change| matches!(
        change,
        Change::Tab { .. } | Change::Group { .. } | Change::Action { .. } | Change::Set { .. }
    )));
}

/// Set from above's writes as the app sends them: one `SetControl` for each control it
/// writes, every one but the last `done: false`, so they are one gesture and one
/// history step.
#[test]
fn set_from_above_is_sent_as_one_gesture() {
    let mut values = values(&untouched(&Agx));
    values.set("red_inset", ControlValue::Number(20.0));
    let writes = action_writes(
        &[&Agx],
        "agx",
        "set_from_above",
        &values,
        &PublishedValues::new(),
        &testing::image(),
        false,
    );
    assert_eq!(writes.len(), 8);
    let done: Vec<bool> = writes.iter().map(|(_, _, done)| *done).collect();
    assert_eq!(
        done,
        [false, false, false, false, false, false, false, true]
    );
    assert!(writes.contains(&("red_outset", ControlValue::Number(20.0), false)));
    // Nothing on a photo open for viewing only.
    let viewing = action_writes(
        &[&Agx],
        "agx",
        "set_from_above",
        &values,
        &PublishedValues::new(),
        &testing::image(),
        true,
    );
    assert!(viewing.is_empty());
}

/// Every slider row of every built tool, at either end of its range, in each
/// language and the pseudo-locale, at the Tools panel's narrowest: its value is drawn
/// whole, with its unit, as darktable writes it and as screen readers hear it, 5 points
/// from the row's end, the widest, the tone equalizer's Edges refinement/feathering at
/// its top, "10000.00", included, never elided; the label, cut where the line has no
/// room for it, ends before it (decision 42: the label is cut, never the value). A
/// galley's text is the whole of it either way, so what was cut is its `elided`.
#[test]
fn every_row_s_value_is_drawn_whole_and_its_label_cut_before_it() {
    let t = Theme::default();
    let content = 240.0 - 2.0 * t.spacing.l;
    let end = t.spacing.xs + t.shape.hairline;
    for locale in [Locale::EnGb, Locale::Uk, Locale::Pl, Locale::Pseudo] {
        let mut cut = 0;
        for at_max in [false, true] {
            let states: Vec<(&'static dyn ProcessingTool, ToolState)> = apertrust_tools::TOOLS
                .iter()
                .map(|&tool| {
                    let mut state = untouched(tool);
                    for shown in &mut state.controls {
                        shown.available = true;
                    }
                    for control in tool.definition().controls {
                        if let ControlKind::Number { min, max, .. } = control.kind {
                            let value = if at_max { max } else { min };
                            set(&mut state, control.id, ControlValue::Number(value), None);
                        }
                    }
                    (tool, state)
                })
                .collect();
            let rows: usize = states
                .iter()
                .map(|(tool, _)| sliders(tool.definition()).len())
                .sum();
            let height = rows as f32 * t.sizes.slider_row + 40.0;
            let mut harness = Harness::builder()
                .with_size(egui::vec2(content, height))
                .with_context_setup(move |ctx| {
                    apertrust_ui::install(ctx, Theme::default());
                    apertrust_ui::set_locale(ctx, locale);
                })
                .build_ui(move |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let words = translator(ui.ctx());
                    for (tool, state) in &states {
                        let definition = tool.definition();
                        let groups = |_: &str| GROUP_OPEN;
                        let page = Page {
                            words: &words,
                            tool: *tool,
                            state,
                            editable: true,
                            groups: &groups,
                            pickers: &Pickers::NONE,
                            controls: Default::default(),
                        };
                        ui.push_id(definition.tool.id, |ui| {
                            for slider in sliders(definition) {
                                let mut changes = Vec::new();
                                slider_row(ui, &page, slider, &mut changes);
                            }
                        });
                    }
                });
            harness.run();
            let texts: Vec<(String, egui::Rect, bool)> = harness
                .output()
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(shape) => Some((
                        shape.galley.text().to_owned(),
                        shape.galley.rect.translate(shape.pos.to_vec2()),
                        shape.galley.elided,
                    )),
                    _ => None,
                })
                .collect();
            let tracks: Vec<(egui::Rect, String)> = harness
                .get_all_by_role(Role::Slider)
                .map(|node| {
                    let value = node.accesskit_node().value().unwrap_or_default();
                    (node.rect(), value)
                })
                .collect();
            assert_eq!(tracks.len(), rows, "{locale:?}: a track a row");
            for (strip, heard) in tracks {
                // The top line's texts, over the strip.
                let middle = strip.top() - t.sizes.field / 2.0;
                let line: Vec<&(String, egui::Rect, bool)> = texts
                    .iter()
                    .filter(|(_, rect, _)| {
                        (rect.center().y - middle).abs() < 2.0
                            && rect.left() >= strip.left() - 0.5
                            && rect.right() <= strip.right() + 0.5
                    })
                    .collect();
                let (value, at, elided) = line
                    .iter()
                    .max_by(|a, b| a.1.right().total_cmp(&b.1.right()))
                    .copied()
                    .unwrap_or_else(|| panic!("{locale:?}: {heard} is drawn"));
                assert_eq!(value, &heard, "{locale:?}: drawn as screen readers hear it");
                assert!(!elided, "{locale:?}: {value} cut");
                assert!(
                    (at.right() - (strip.right() - end)).abs() < 0.5,
                    "{locale:?}: {value} ends at {at:?} in {strip:?}"
                );
                for (label, rect, elided) in &line {
                    if rect.right() < at.right() {
                        assert!(
                            rect.right() <= at.left() + 0.5,
                            "{locale:?}: {label} runs into {value}"
                        );
                        cut += usize::from(*elided);
                    }
                }
            }
            // The widest value, whole.
            let top = match locale {
                Locale::EnGb | Locale::Pseudo => "10000.00",
                _ => "10000,00",
            };
            assert_eq!(
                at_max,
                texts.iter().any(|(text, _, _)| text == top),
                "{locale:?}"
            );
        }
        // At 240 points some labels give way, so the cut is seen, not assumed.
        assert!(cut > 0, "{locale:?}: no label cut");
    }
}

/// The slider rows a definition draws, each control once, in its tabs, groups and
/// modes.
fn sliders(definition: &ProcessingDefinition) -> Vec<&Slider> {
    let mut seen = Vec::new();
    definition
        .rows()
        .filter_map(|row| match row {
            Row::Slider(slider)
                if definition.control(slider.control).is_some()
                    && !seen.contains(&slider.control) =>
            {
                seen.push(slider.control);
                Some(slider)
            }
            _ => None,
        })
        .collect()
}

/// The tone equalizer's mask display, under every tab.
const MASK_DISPLAY: &str = "Display exposure mask";

/// The tone equalizer's graph of its bands, on its Advanced tab.
const GRAPH: &str = "Tone equalizer, curve";

/// The rows darktable shows only with a mask filter, in its order.
const FILTER_ROWS: [&str; 4] = [
    "Filter diffusion",
    "Smoothing diameter",
    "Edges refinement/feathering",
    "Mask quantisation",
];

/// The tops of the sliders named, which must all be drawn.
fn tops(harness: &Harness<'_, Panel>, names: &[&str]) -> Vec<f32> {
    names
        .iter()
        .map(|name| {
            harness
                .get_by_role_and_label(Role::Slider, name)
                .rect()
                .top()
        })
        .collect()
}

#[test]
fn the_tone_equalizer_draws_darktable_s_three_tabs_and_the_mask_display_under_each() {
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.run();
    let tabs: [(&str, &[&str]); 3] = [
        (
            "Simple",
            &[
                "−8 EV, blacks",
                "−7 EV, deep shadows",
                "−6 EV, shadows",
                "−5 EV, light shadows",
                "−4 EV, mid-tones",
                "−3 EV, dark highlights",
                "−2 EV, highlights",
                "−1 EV, whites",
                "+0 EV, speculars",
            ],
        ),
        (
            "Advanced",
            &[
                "Curve smoothing",
                "Mask exposure compensation",
                "Mask contrast compensation",
            ],
        ),
        ("Masking", &FILTER_ROWS),
    ];
    for (i, (tab, sliders)) in tabs.into_iter().enumerate() {
        let node = harness.get_by_role_and_label(Role::Tab, tab);
        assert!(!node.accesskit_node().is_disabled(), "{tab}");
        node.click();
        harness.run();
        harness.run();
        assert_eq!(harness.state().panels.tab("toneequal"), i, "{tab}");
        // darktable's rows, in its order, and none of the other tabs'; but on Advanced,
        // its graph of the bands first, its nodes the bands.
        let tops = tops(&harness, sliders);
        assert!(tops.is_sorted(), "{tab}: {tops:?}");
        let graph = harness.query_by_role_and_label(Role::Group, GRAPH);
        assert_eq!(graph.is_some(), tab == "Advanced", "{tab}");
        if let Some(graph) = graph {
            assert!(graph.rect().bottom() <= tops[0], "{tab}");
        }
        for (other_tab, other) in tabs.iter().filter(|(other, _)| *other != tab) {
            if tab == "Advanced" && *other_tab == "Simple" {
                continue;
            }
            assert!(
                harness
                    .query_by_role_and_label(Role::Slider, other[0])
                    .is_none(),
                "{} under {tab}",
                other[0]
            );
        }
        // The mask's display after them, drawn disabled until the mask preview comes.
        let mask = harness.get_by_role_and_label(Role::Switch, MASK_DISPLAY);
        assert!(mask.accesskit_node().is_disabled(), "{tab}");
        let last = harness
            .get_by_role_and_label(Role::Slider, sliders[sliders.len() - 1])
            .rect();
        assert!(mask.rect().top() >= last.bottom(), "{tab}");
    }
    // Each value as darktable's slider shows it: with its unit, or a number alone.
    for (name, value) in [
        ("Filter diffusion", 1.0),
        ("Edges refinement/feathering", 1.0),
    ] {
        let row = harness.get_by_role_and_label(Role::Slider, name);
        assert_eq!(row.accesskit_node().numeric_value(), Some(value), "{name}");
    }
    for (name, value) in [
        ("Smoothing diameter", "5.00%"),
        ("Mask quantisation", "0.00 EV"),
    ] {
        let row = harness.get_by_role_and_label(Role::Slider, name);
        assert_eq!(
            row.accesskit_node().value().as_deref(),
            Some(value),
            "{name}"
        );
    }
    for (name, value) in [
        ("Luminance estimator", "RGB euclidean norm"),
        ("Preserve details", "EIGF"),
    ] {
        let row = harness.get_by_role_and_label(Role::ComboBox, name);
        assert_eq!(
            row.accesskit_node().value().as_deref(),
            Some(value),
            "{name}"
        );
    }
    assert!(
        harness
            .state()
            .changes
            .iter()
            .all(|change| matches!(change, Change::Tab { .. })),
        "{:?}",
        harness.state().changes
    );
}

#[test]
fn the_tone_equalizer_s_filter_rows_follow_preserve_details() {
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Masking").click();
    harness.run();
    harness.run();
    // EIGF, darktable's default: the filter's rows show.
    tops(&harness, &FILTER_ROWS);
    let choose = |harness: &mut Harness<'_, Panel>, option: &str| {
        harness
            .get_by_role_and_label(Role::ComboBox, "Preserve details")
            .click();
        harness.run();
        harness.get_by_label(option).click();
        harness.run();
        harness.run();
    };
    // No filter: they hide, as darktable hides them.
    choose(&mut harness, "No");
    for name in FILTER_ROWS {
        assert!(
            harness
                .query_by_role_and_label(Role::Slider, name)
                .is_none(),
            "{name} without a filter"
        );
    }
    harness.get_by_role_and_label(Role::Switch, MASK_DISPLAY);
    // The guided filters are listed but not ported, so drawn disabled; Averaged EIGF,
    // a filter, brings the rows back.
    harness
        .get_by_role_and_label(Role::ComboBox, "Preserve details")
        .click();
    harness.run();
    for option in ["Averaged guided filter", "Guided filter"] {
        let node = harness.get_by_label(option);
        assert!(node.accesskit_node().is_disabled(), "{option}");
    }
    harness.get_by_label("Averaged EIGF").click();
    harness.run();
    harness.run();
    tops(&harness, &FILTER_ROWS);
    // The Advanced tab's contrast compensation follows the filter too: shown with EIGF,
    // as at first, but not with its averaged form, as darktable shows it.
    harness.get_by_role_and_label(Role::Tab, "Advanced").click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, "Mask exposure compensation");
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Mask contrast compensation")
            .is_none()
    );
    let details = |option| Change::Set {
        tool: "toneequal",
        control: "details",
        value: ControlValue::Choice(option),
        done: true,
    };
    let sets: Vec<&Change> = harness
        .state()
        .changes
        .iter()
        .filter(|change| matches!(change, Change::Set { .. }))
        .collect();
    assert_eq!(sets, [&details(0), &details(3)]);
}

/// The tone equalizer's section open on its Advanced tab, its bands at `bands`, and
/// the graph's frame, less the room its nodes take round it.
fn advanced(bands: [f32; 9]) -> (Harness<'static, Panel>, egui::Rect) {
    let mut state = untouched(&ToneEqualizer);
    for (band, value) in tone_equalizer::BANDS.iter().zip(bands) {
        if value != 0.0 {
            set(
                &mut state,
                band,
                ControlValue::Number(value),
                Some(Mark::Kept),
            );
            // A band set turns the switched tool on, as the session reports it.
            (state.enabled, state.edited) = (true, true);
        }
    }
    let mut harness = panel(&ToneEqualizer, state);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Advanced").click();
    harness.run();
    harness.run();
    harness.state_mut().changes.clear();
    let graph = harness
        .get_by_role_and_label(Role::Group, GRAPH)
        .rect()
        .shrink(7.0);
    (harness, graph)
}

/// The bands' values the changes set, by band, and whether each set ended its gesture.
fn bands_set(changes: &[Change]) -> Vec<(&'static str, f32, bool)> {
    changes
        .iter()
        .map(|change| match change {
            Change::Set {
                tool: "toneequal",
                control,
                value: ControlValue::Number(value),
                done,
            } => (*control, *value, *done),
            other => panic!("not a band's value: {other:?}"),
        })
        .collect()
}

#[test]
fn dragging_the_tone_equalizer_s_graph_moves_the_bands_as_darktable_s_does() {
    let (mut harness, graph) = advanced([0.0; 9]);
    // From the −4 EV node up a quarter of the graph, 1 EV: at darktable's default
    // smoothing each band rises by e^(−d²/2) of it, d its distance in EV, then, as
    // darktable's do, settles on the curve those bands give, its correction at each
    // node, rounded to the two decimals its slider shows: 0.96 where the falloff gives
    // 1, 0.65 for 0.61, 0.09 for 0.14, 0.04 for 0.01, and the ends, 0.0003, −0.01,
    // where darktable's projection, restated in f64, gives −0.0098.
    let from = pos2(graph.center().x, graph.center().y);
    let to = pos2(from.x, from.y - graph.height() / 4.0);
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
    let falloff = [
        ("noise", -0.01),
        ("ultra_deep_blacks", 0.04),
        ("deep_blacks", 0.09),
        ("blacks", 0.65),
        ("shadows", 0.96),
        ("midtones", 0.65),
        ("highlights", 0.09),
        ("whites", 0.04),
        ("speculars", -0.01),
    ];
    let moved = |done| -> Vec<(&str, f32, bool)> {
        falloff
            .iter()
            .map(|&(band, value)| (band, value, done))
            .collect()
    };
    // Every change while it moves, then once more on release, the bands' releases sent
    // as one step, which takes in the drag (decision 31).
    let changes = &harness.state().changes;
    assert_eq!(bands_set(&changes[..9]), moved(false));
    let [Change::Step(released)] = &changes[9..] else {
        panic!("the release as one step: {changes:?}");
    };
    assert_eq!(bands_set(released), moved(true));
    // The mirror shows them at once, the slider rows of the Simple tab as well.
    let shown = control(&harness.state().state, "shadows").unwrap();
    assert_eq!(shown.value, ControlValue::Number(0.96));
    let node = harness.get_by_role_and_label(Role::Slider, "−4 EV, mid-tones");
    assert_eq!(
        node.accesskit_node().numeric_value(),
        Some(f64::from(0.96f32))
    );
}

#[test]
fn a_double_click_on_the_tone_equalizer_s_graph_resets_its_bands() {
    let (mut harness, _) = advanced([0.5, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.25]);
    // Half a second on, so the tab's click makes no double-click; then two clicks.
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness.get_by_role_and_label(Role::Group, GRAPH).click();
        harness.step();
    }
    harness.step();
    assert_eq!(harness.state().changes, [bands_reset()]);
    let values: Vec<ControlValue> = tone_equalizer::BANDS
        .iter()
        .map(|band| control(&harness.state().state, band).unwrap().value.clone())
        .collect();
    assert_eq!(values, vec![ControlValue::Number(0.0); 9]);
}

#[test]
fn the_tone_equalizer_s_graph_moves_and_resets_a_band_from_the_keys() {
    let (mut harness, _) = advanced([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5]);
    harness.get_by_role_and_label(Role::Group, GRAPH).focus();
    harness.run();
    // End chooses +0 EV; a step up is its slider's, 0.01 EV, ten with Shift.
    harness.key_press(Key::End);
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    harness.run();
    // Ctrl's tenth of a step, 0.001 EV, is finer than the two decimals the band's row
    // shows, so it moves by the last of them, as a slider row's does.
    harness.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, Key::ArrowDown);
    harness.run();
    assert_eq!(
        bands_set(&harness.state().changes),
        [
            ("speculars", 0.51, true),
            ("speculars", 0.61, true),
            ("speculars", 0.6, true)
        ]
    );
    // Delete resets it, Shift+Delete every band.
    harness.state_mut().changes.clear();
    harness.key_press(Key::Delete);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Delete);
    harness.run();
    let changes = &harness.state().changes;
    let reset = Change::Reset {
        tool: "toneequal",
        control: "speculars",
    };
    assert_eq!(changes, &[reset, bands_reset()]);
}

/// The nine bands' reset, as one step.
fn bands_reset() -> Change {
    let resets = tone_equalizer::BANDS.iter().map(|&control| Change::Reset {
        tool: "toneequal",
        control,
    });
    Change::Step(resets.collect())
}

/// The Tone equalizer, its curve or the curve's width panicking, as a tool's code may.
struct Shaky {
    curve: bool,
    width: bool,
}

impl ProcessingTool for Shaky {
    fn definition(&self) -> &'static ProcessingDefinition {
        ToneEqualizer.definition()
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        ToneEqualizer.owns()
    }

    fn bind(
        &self,
        values: &apertrust_tools::ToolValues,
        image: &ImageContext,
        base: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        ToneEqualizer.bind(values, image, base)
    }

    fn curve(&self, control: &str, values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        assert!(!self.curve, "the curve panics");
        ToneEqualizer.curve(control, values)
    }

    fn curve_width(&self, control: &str, values: &Controls) -> Option<f32> {
        assert!(!self.width, "the width panics");
        ToneEqualizer.curve_width(control, values)
    }
}

static CURVE_PANICS: Shaky = Shaky {
    curve: true,
    width: false,
};
static WIDTH_PANICS: Shaky = Shaky {
    curve: false,
    width: true,
};

/// Off, the tone equalizer corrects nothing and its graph is flat; on at its defaults
/// it is the curve the operation renders, darktable's ripple of up to 0.025 EV.
#[test]
fn the_band_graph_is_flat_while_off_and_the_ripple_on_at_the_defaults() {
    let values = ToneEqualizer.definition().defaults();
    let first = tone_equalizer::BANDS[0];
    let off = equalizer_curve(&ToneEqualizer, false, first, &values, -8.0)
        .unwrap()
        .unwrap();
    assert!(off.iter().all(|&ev| ev == 0.0));
    let on = equalizer_curve(&ToneEqualizer, true, first, &values, -8.0)
        .unwrap()
        .unwrap();
    let highest = on.iter().copied().fold(f32::MIN, f32::max);
    assert!((highest - 0.0253).abs() < 1e-3, "{highest}");
}

#[test]
fn a_graph_whose_tool_panics_draws_no_curve_and_moves_nothing() {
    for tool in [&CURVE_PANICS, &WIDTH_PANICS] {
        let mut state = untouched(tool);
        // On, so the drawing asks the tool for its curve, which panics.
        (state.enabled, state.edited) = (true, true);
        let mut harness = panel(tool, state);
        harness.run();
        harness.get_by_role_and_label(Role::Tab, "Advanced").click();
        harness.run();
        harness.run();
        harness.state_mut().changes.clear();
        let graph = harness
            .get_by_role_and_label(Role::Group, GRAPH)
            .rect()
            .shrink(7.0);
        let from = graph.center();
        let to = pos2(from.x, from.y - graph.height() / 4.0);
        harness.hover_at(from);
        harness.step();
        harness.drag_at(from);
        harness.step();
        harness.hover_at(to);
        harness.step();
        harness.drop_at(to);
        harness.step();
        assert!(
            harness.state().changes.is_empty(),
            "{:?}",
            harness.state().changes
        );
    }
}

#[test]
fn the_tone_equalizer_s_graph_is_disabled_on_a_photo_open_for_viewing_only() {
    let mut state = untouched(&ToneEqualizer);
    for shown in &mut state.controls {
        shown.available = false;
    }
    let mut harness = panel(&ToneEqualizer, state);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Advanced").click();
    harness.run();
    harness.run();
    let graph = harness.get_by_role_and_label(Role::Group, GRAPH);
    assert!(graph.accesskit_node().is_disabled());
    let rect = graph.rect();
    harness.hover_at(rect.center());
    harness.step();
    harness.drag_at(rect.center());
    harness.step();
    harness.hover_at(rect.center_top());
    harness.step();
    harness.drop_at(rect.center_top());
    harness.step();
    assert!(
        harness
            .state()
            .changes
            .iter()
            .all(|change| matches!(change, Change::Tab { .. })),
        "{:?}",
        harness.state().changes
    );
}

/// Tone curve's section with a curve drawn, on Luma, and open on Advanced, in every
/// theme and the pseudo-locale, as wide as the Tools panel at its narrowest, where its
/// six tabs are tightest.
fn photograph_tone_curve(which: Builtin, locale: Locale, name: &str) {
    let mut luma = untouched(&ToneCurve);
    set(
        &mut luma,
        "luma_points",
        ControlValue::Points(vec![[0.17, 0.11], [0.5, 0.5], [0.83, 0.89]]),
        Some(Mark::Kept),
    );
    // A switched tool, on once its curve moved, as the session reports it (decision 32).
    (luma.enabled, luma.off) = (true, false);
    let mut panels = [Panels::default(), Panels::default()];
    panels[1].apply(&Change::Tab {
        tool: "tone_curve",
        tab: 5,
    });
    let states = [luma.clone(), luma];
    let mut harness = Harness::builder()
        .with_size(egui::vec2(320.0, 520.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, locale);
        })
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (state, panels)) in states.iter().zip(&panels).enumerate() {
                let groups = |_: &str| GROUP_OPEN;
                ui.push_id(i, |ui| {
                    section(
                        ui,
                        &ToneCurve,
                        state,
                        Head {
                            open: true,
                            ..Head::default()
                        },
                        panels,
                        &groups,
                        true,
                        None,
                        &Pickers::NONE,
                    )
                });
            }
        });
    harness.run();
    harness.snapshot(name);
}

#[test]
fn tone_curve_in_the_dark_theme() {
    photograph_tone_curve(Builtin::Dark, Locale::EnGb, "tone-curve-dark");
}

#[test]
fn tone_curve_in_the_grey_theme() {
    photograph_tone_curve(Builtin::Grey, Locale::EnGb, "tone-curve-grey");
}

#[test]
fn tone_curve_in_the_light_theme() {
    photograph_tone_curve(Builtin::Light, Locale::EnGb, "tone-curve-light");
}

#[test]
fn tone_curve_in_the_high_contrast_theme() {
    photograph_tone_curve(
        Builtin::HighContrast,
        Locale::EnGb,
        "tone-curve-high-contrast",
    );
}

#[test]
fn tone_curve_in_the_pseudo_locale() {
    photograph_tone_curve(Builtin::Dark, Locale::Pseudo, "tone-curve-pseudo");
}

/// Exposure's section as a photographer meets it, in every theme and the
/// pseudo-locale: open with Exposure kept on a photo whose camera rows act, each with
/// its value after its label, open with Black level correction set on the sample
/// photo, which hides them, and closed. Picker target is drawn disabled at Middle
/// grey, its pick not drawn here. What is not ported is disabled, as the session
/// reports it.
fn photograph(which: Builtin, locale: Locale, name: &str) {
    let mut kept = untouched(&Exposure);
    on_photo(&Exposure, &mut kept, &camera_photo());
    set(
        &mut kept,
        "exposure",
        ControlValue::Number(0.42),
        Some(Mark::Kept),
    );
    let definition = Exposure.definition();
    for control in &mut kept.controls {
        control.available = definition
            .control(control.control)
            .is_some_and(|found| !found.unported);
    }
    let mut black = kept.clone();
    set(
        &mut black,
        "black_level",
        ControlValue::Number(0.01),
        Some(Mark::Kept),
    );
    on_photo(&Exposure, &mut black, &testing::image());
    let panels = [Panels::default(), Panels::default(), Panels::default()];

    let states = [kept.clone(), black, kept];
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 620.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, locale);
        })
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (state, panels)) in states.iter().zip(&panels).enumerate() {
                let open = i < 2;
                let groups = |_: &str| false;
                ui.push_id(i, |ui| {
                    section(
                        ui,
                        &Exposure,
                        state,
                        Head {
                            open,
                            ..Head::default()
                        },
                        panels,
                        &groups,
                        true,
                        None,
                        &Pickers::NONE,
                    )
                });
            }
        });
    harness.run();
    harness.snapshot(name);
}

#[test]
fn exposure_in_the_dark_theme() {
    photograph(Builtin::Dark, Locale::EnGb, "exposure-dark");
}

#[test]
fn exposure_in_the_grey_theme() {
    photograph(Builtin::Grey, Locale::EnGb, "exposure-grey");
}

#[test]
fn exposure_in_the_light_theme() {
    photograph(Builtin::Light, Locale::EnGb, "exposure-light");
}

#[test]
fn exposure_in_the_high_contrast_theme() {
    photograph(
        Builtin::HighContrast,
        Locale::EnGb,
        "exposure-high-contrast",
    );
}

#[test]
fn exposure_in_the_pseudo_locale() {
    photograph(Builtin::Dark, Locale::Pseudo, "exposure-pseudo");
}

/// Exposure's automatic mode as the board draws it (decision 88), open, one under
/// another: on a raw with the exposure it computed; on an image that is not a raw
/// holding Manual, Manual drawn as chosen and Automatic disabled; and there holding
/// Automatic, pasted, chosen and disabled with Manual live.
fn photograph_automatic(which: Builtin, name: &str) {
    let mut raw = untouched(&Exposure);
    set(&mut raw, "mode", ControlValue::Choice(1), Some(Mark::Kept));
    raw.computed = vec![apertrust_engine::session::ComputedState {
        id: "computed_exposure",
        value: Some(0.514),
    }];
    let states = [raw, not_a_raw(0), not_a_raw(1)];
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 740.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, state) in states.iter().enumerate() {
                ui.push_id(i, |ui| {
                    section(
                        ui,
                        &Exposure,
                        state,
                        Head {
                            open: true,
                            ..Head::default()
                        },
                        &Panels::default(),
                        &|_: &str| false,
                        true,
                        None,
                        &Pickers::DRAWN,
                    )
                });
            }
        });
    harness.run();
    harness.snapshot(name);
}

#[test]
fn exposure_s_automatic_mode_in_the_dark_theme() {
    photograph_automatic(Builtin::Dark, "exposure-automatic-dark");
}

#[test]
fn exposure_s_automatic_mode_in_the_light_theme() {
    photograph_automatic(Builtin::Light, "exposure-automatic-light");
}

/// Exposure as the app draws it once its pick is built, its Picker target and
/// Lightness live as the app keeps them (decision 88).
struct Targeted {
    settings: ToolSettings,
    picked: Picked,
    changes: Vec<Change>,
    /// The picker on, the photo open, and whether a reference's photo is gone.
    on: Option<PickerRef>,
    photo: Option<std::path::PathBuf>,
    gone: bool,
    /// Exposure as the session reports it, where it is not its default.
    exposure: Option<f32>,
    /// A colour raw with a camera bias and a highlight-preserving mode, whose camera
    /// rows show, and Mode set to Manual as chosen.
    camera: bool,
    mode_set: bool,
}

/// The section in the dark theme with the tool settings at their defaults.
fn targeted(picked: Picked) -> Harness<'static, Targeted> {
    targeted_with(picked, Builtin::Dark, ToolSettings::default())
}

/// The section in `which` with these tool settings, on its panel's colour.
fn targeted_with(
    picked: Picked,
    which: Builtin,
    settings: ToolSettings,
) -> Harness<'static, Targeted> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 600.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, targeted: &mut Targeted| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let gone = |_: &str| targeted.gone;
                let pickers = Pickers {
                    drawn: PICKING,
                    on: targeted.on,
                    enabled: true,
                    why: None,
                    settings: &targeted.settings,
                    picked: &targeted.picked,
                    photo: targeted.photo.as_deref(),
                    gone: &gone,
                };
                let groups = |_: &str| true;
                let mut state = untouched(&Exposure);
                if targeted.camera {
                    on_photo(&Exposure, &mut state, &camera_photo());
                }
                if targeted.mode_set {
                    set(&mut state, "mode", ControlValue::Choice(0), None);
                }
                if let Some(exposure) = targeted.exposure {
                    set(&mut state, "exposure", ControlValue::Number(exposure), None);
                }
                let changes = section(
                    ui,
                    &Exposure,
                    &state,
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &Panels::default(),
                    &groups,
                    true,
                    None,
                    &pickers,
                );
                // Kept as the app keeps them.
                for change in changes {
                    match change {
                        Change::Setting {
                            tool,
                            setting,
                            ref value,
                            ..
                        } => targeted.settings.set(tool, setting, value.clone()),
                        Change::ClearReference {
                            tool,
                            lightness,
                            photo,
                        } => {
                            (targeted.settings).clear_reference(tool, (lightness, photo));
                        }
                        _ => {}
                    }
                    targeted.changes.push(change);
                }
            },
            Targeted {
                settings,
                picked,
                changes: Vec::new(),
                on: None,
                photo: None,
                gone: false,
                exposure: None,
                camera: false,
                mode_set: false,
            },
        );
    harness.run();
    harness
}

/// The reading of Exposure's picker whose pick showed an input of L 45.2 and gave a
/// lightness of 61 back, as a picker that measures a setting does: the reference
/// picker's, to come (decision 88).
fn exposure_reading() -> apertrust_engine::session::PickerReading {
    use apertrust_tools::pick::{Patch, Shown, Stats};
    let stats = Stats {
        mean: [0.15; 4],
        min: [0.15; 4],
        max: [0.15; 4],
    };
    apertrust_engine::session::PickerReading {
        through: 3,
        picker: PickerRef::Tool {
            tool: "exposure",
            picker: "exposure",
        },
        region: apertrust_engine::session::Region::Area([0.2, 0.2, 0.4, 0.4]),
        tool: Some(apertrust_engine::session::ToolReading {
            input: Some(stats),
            output: None,
            picked: Some(Shown {
                patch: Some(Patch {
                    srgb: [0.42; 3],
                    lch: [45.2, 0.0, 0.0],
                }),
                settings: vec![("lightness", ControlValue::Number(61.0))],
                ..Shown::default()
            }),
        }),
        frame: None,
    }
}

/// Whether Exposure's quad, named by its action `tip`, shows it as its tooltip too with
/// the pointer resting on it: the button's name and the tooltip both say it.
fn quad_tip(harness: &mut Harness<'static, Targeted>, tip: &str) -> bool {
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness.get_by_role_and_label(Role::Button, tip).hover();
    harness.run();
    harness.query_all_by_label(tip).count() > 1
}

/// Picker target is live, Middle grey by default with Lightness hidden; Lightness chosen
/// shows its slider, live too, a drag a change of the setting, not the edit's, done on
/// its release; Reference is listed but cannot be chosen yet. The quad's tooltip says
/// what a pick will do by the target (decision 88).
#[test]
fn exposure_s_picker_target_and_lightness_are_live_and_say_what_a_pick_will_do() {
    let mut harness = targeted(Picked::default());
    let target = harness.get_by_role_and_label(Role::ComboBox, "Picker target");
    assert!(!target.accesskit_node().is_disabled());
    assert_eq!(
        target.accesskit_node().value().as_deref(),
        Some("Middle grey")
    );
    assert!(harness.query_by_label("Target lightness").is_none());
    assert!(quad_tip(&mut harness, "Make an area middle grey"));
    // A toggle button named by its action, pressed while the picker is on.
    let toggled = |harness: &Harness<'_, Targeted>| {
        harness
            .get_by_role_and_label(Role::Button, "Make an area middle grey")
            .accesskit_node()
            .toggled()
    };
    assert_eq!(toggled(&harness), Some(egui::accesskit::Toggled::False));
    harness.state_mut().on = Some(PickerRef::Tool {
        tool: "exposure",
        picker: "exposure",
    });
    harness.run();
    assert_eq!(toggled(&harness), Some(egui::accesskit::Toggled::True));
    harness.state_mut().on = None;
    harness.run();
    // Its list: each option with its own tooltip, each to be chosen.
    harness
        .get_by_role_and_label(Role::ComboBox, "Picker target")
        .click();
    harness.run();
    let reference = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Reference");
    assert!(!reference.accesskit_node().is_disabled());
    harness.get_by_label("Reference").hover();
    harness.run();
    harness.get_by_label("The picked area matches the one measured on another photo");
    harness.get_by_label("Lightness").hover();
    harness.run();
    harness.get_by_label("The picked area becomes the brightness you set");
    harness.get_by_label("Lightness").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Setting {
            tool: "exposure",
            setting: "target",
            value: ControlValue::Choice(1),
            done: true,
        })
    );
    harness.run();
    // Lightness under it, at darktable's 50 % in the percent the schema gives it.
    let lightness = harness.get_by_role_and_label(Role::Slider, "Target lightness");
    assert_eq!(lightness.accesskit_node().value().as_deref(), Some("50.0%"));
    let top = |harness: &Harness<'_, Targeted>, role, name| {
        harness.get_by_role_and_label(role, name).rect().top()
    };
    assert!(
        top(&harness, Role::ComboBox, "Picker target")
            < top(&harness, Role::Slider, "Target lightness")
    );
    harness.state_mut().changes.clear();
    let at = along(
        harness
            .get_by_role_and_label(Role::Slider, "Target lightness")
            .rect(),
        0.25,
    );
    harness.drag_at(at);
    harness.run();
    harness.drop_at(at);
    harness.run();
    let setting = |value, done| Change::Setting {
        tool: "exposure",
        setting: "lightness",
        value: ControlValue::Number(value),
        done,
    };
    let changes = &harness.state().changes;
    assert_eq!(changes.last(), Some(&setting(25.0, true)), "{changes:?}");
    assert!(
        changes
            .iter()
            .rev()
            .skip(1)
            .all(|c| *c == setting(25.0, false))
    );
    assert_eq!(
        harness.state().settings.get("exposure", "lightness"),
        Some(&ControlValue::Number(25.0))
    );
    assert!(quad_tip(&mut harness, "Make an area L 25 %"));
    // Its track is darktable's ramp of greys, black at its start.
    let track = harness
        .get_by_role_and_label(Role::Slider, "Target lightness")
        .rect();
    let shapes = harness.output().shapes.clone();
    let black = shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Mesh(mesh) => mesh
            .vertices
            .iter()
            .any(|v| track.contains(v.pos) && v.color.r() < 8 && v.color.r() == v.color.b()),
        _ => false,
    });
    assert!(black, "no ramp of greys on Lightness's track");
}

/// A pick that gives a setting back hands it to the app once: the readings after it
/// carry the same pick. Its input patch stays as the picker turns off.
#[test]
fn a_setting_a_pick_gives_back_is_handed_to_the_app_once() {
    let mut picked = Picked::default();
    let reading = exposure_reading();
    assert_eq!(
        picked.apply(Some(&reading)),
        Some(("exposure", vec![("lightness", ControlValue::Number(61.0))]))
    );
    assert_eq!(picked.apply(Some(&reading)), None);
    picked.apply(None);
    assert_eq!(picked.patch("exposure").map(|p| p.lch[0]), Some(45.2));
}

/// A pick measured before a Clear Reference, still on its way, hands no reference back
/// over the clear, so the cleared reference is not restored; one measured after it
/// does (decision 88).
#[test]
fn a_pick_measured_before_a_clear_hands_no_setting_back() {
    let mut picked = Picked::default();
    picked.settings_cleared("exposure", 5);
    let before = apertrust_engine::session::PickerReading {
        through: 4,
        ..exposure_reading()
    };
    assert_eq!(picked.apply(Some(&before)), None);
    // Its patch still shows, as the clear takes no patch away.
    assert_eq!(picked.patch("exposure").map(|p| p.lch[0]), Some(45.2));
    let mut after = exposure_reading();
    after.through = 5;
    let shown = after.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings = vec![("lightness", ControlValue::Number(70.0))];
    assert_eq!(
        picked.apply(Some(&after)),
        Some(("exposure", vec![("lightness", ControlValue::Number(70.0))]))
    );
    // The same values measured after the clear, as another area may give: the refused
    // pick was not taken as seen, so they are handed back.
    let mut picked = Picked::default();
    picked.settings_cleared("exposure", 5);
    assert_eq!(picked.apply(Some(&before)), None);
    let same = apertrust_engine::session::PickerReading {
        through: 5,
        ..exposure_reading()
    };
    assert_eq!(
        picked.apply(Some(&same)),
        Some(("exposure", vec![("lightness", ControlValue::Number(61.0))]))
    );
}

/// A tool setting `--conf` gives is drawn disabled, keeping its value for the run; the
/// others stay live, and its rows follow the value it gives.
#[test]
fn a_tool_setting_conf_gives_is_drawn_disabled() {
    let given = vec!["tools.exposure.target=lightness".to_owned()];
    let overrides = crate::settings::overrides(&given).expect("read");
    let folder = crate::testing::settings::Folder::new("target-conf");
    let (_, settings) = crate::settings::Keeper::open_with(folder.storage(), &overrides);
    let harness = targeted_with(Picked::default(), Builtin::Dark, settings.tool_settings);
    let target = harness.get_by_role_and_label(Role::ComboBox, "Picker target");
    assert!(target.accesskit_node().is_disabled());
    assert_eq!(
        target.accesskit_node().value().as_deref(),
        Some("Lightness")
    );
    let lightness = harness.get_by_role_and_label(Role::Slider, "Target lightness");
    assert!(!lightness.accesskit_node().is_disabled());
}

/// The input patch goes as darktable's `gui_update` zeroes it (`exposure.c:707-710`):
/// at undo, redo, a move through history, the edit's reset, and Compress, Truncate and
/// Discard History, and at the tool's own reset, never another's, nor an edit of a
/// control.
#[test]
fn the_input_patch_goes_as_the_tool_s_values_change_from_outside_a_pick() {
    use apertrust_engine::session::{Command, StepId};
    let picked = || {
        let mut picked = Picked::default();
        picked.apply(Some(&exposure_reading()));
        picked
    };
    let tool = |tool: &str| Command::ResetTool {
        tool: tool.to_owned(),
    };
    let set = Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    for (command, kept) in [
        (Command::Undo, false),
        (Command::Redo, false),
        (
            Command::GoTo {
                step: Some(StepId(1)),
            },
            false,
        ),
        (Command::Reset, false),
        (Command::Compress { up_to: None }, false),
        (Command::Truncate { after: None }, false),
        (Command::DiscardHistory, false),
        (tool("exposure"), false),
        (tool("agx"), true),
        (set, true),
    ] {
        let mut picked = picked();
        picked.sent(5, Picked::clears(&command));
        assert_eq!(picked.patch("exposure").is_some(), kept, "{command:?}");
    }
}

/// The patch an undo took away stays away: the readings after it carry the same pick
/// again, and a pick measured before the undo, still on its way as it was sent, shows
/// none; the next pick measured after it does.
#[test]
fn a_patch_taken_away_is_not_brought_back_by_a_pick_from_before() {
    use apertrust_engine::session::Command;
    let mut picked = Picked::default();
    let first = exposure_reading();
    picked.apply(Some(&first));
    picked.sent(5, Picked::clears(&Command::Undo));
    // The same pick, carried by every reading after it.
    let again = apertrust_engine::session::PickerReading {
        through: 6,
        ..first.clone()
    };
    picked.apply(Some(&again));
    assert!(picked.patch("exposure").is_none());
    // Another pick, measured before the undo.
    let picked_as = |through: u64, lightness: f32| {
        let mut reading = first.clone();
        reading.through = through;
        let tool = reading.tool.as_mut().unwrap();
        let shown = tool.picked.as_mut().unwrap();
        shown.patch.as_mut().unwrap().lch[0] = lightness;
        reading
    };
    picked.apply(Some(&picked_as(4, 30.0)));
    assert!(picked.patch("exposure").is_none());
    // One measured after it.
    picked.apply(Some(&picked_as(7, 60.0)));
    assert_eq!(picked.patch("exposure").map(|p| p.lch[0]), Some(60.0));
    // A tool's reset takes only its own.
    picked.sent(
        8,
        Picked::clears(&Command::ResetTool {
            tool: "agx".to_owned(),
        }),
    );
    picked.apply(Some(&picked_as(7, 61.0)));
    assert_eq!(picked.patch("exposure").map(|p| p.lch[0]), Some(61.0));
    // A preset applied, inside its step, takes its own tool's away.
    let preset = crate::presets::apply("exposure", "Bright", Default::default());
    assert_eq!(Picked::clears(&preset), Some(Some("exposure".to_owned())));
    picked.sent(9, Picked::clears(&preset));
    assert!(picked.patch("exposure").is_none());
    // A step changing two tools takes every tool's, not the first's alone.
    let reset = |tool: &str| Command::ResetTool {
        tool: tool.to_owned(),
    };
    let step = |commands| Command::Step {
        source: apertrust_engine::session::StepSource::You,
        note: None,
        commands,
    };
    let two = step(vec![reset("agx"), reset("exposure"), reset("agx")]);
    assert_eq!(Picked::clears(&two), Some(None));
    let one = step(vec![reset("agx"), reset("agx")]);
    assert_eq!(Picked::clears(&one), Some(Some("agx".to_owned())));
    assert_eq!(Picked::clears(&step(Vec::new())), None);
}

/// `Settings` completes a change on the edit, whose write Quit waits for, whatever picker
/// is on or none; a tool picker's completing commands do, the Colour picker's never.
#[test]
fn settings_and_a_tool_pick_complete_a_change_on_the_edit() {
    use crate::pickers::completes_edit;
    use apertrust_engine::session::PickerCommand;
    let settings = PickerCommand::Settings {
        tool: "exposure",
        settings: Vec::new(),
    };
    let exposure = PickerRef::Tool {
        tool: "exposure",
        picker: "exposure",
    };
    for active in [None, Some(exposure), Some(PickerRef::ColourPicker)] {
        assert!(completes_edit(&settings, active), "{active:?}");
    }
    assert!(completes_edit(&PickerCommand::Reset, Some(exposure)));
    assert!(!completes_edit(
        &PickerCommand::Reset,
        Some(PickerRef::ColourPicker)
    ));
    assert!(!completes_edit(&PickerCommand::Reset, None));
    assert!(!completes_edit(&PickerCommand::Off, Some(exposure)));
}

/// The themes the board's B states are snapshotted in, with their names' endings.
const THEMES: [(Builtin, &str); 2] = [(Builtin::Dark, "dark"), (Builtin::Light, "light")];

/// Exposure's picker, which the board's B states turn on.
const EXPOSURE_PICKER: PickerRef = PickerRef::Tool {
    tool: "exposure",
    picker: "exposure",
};

/// Exposure's manual page on a colour raw with a camera bias and a held-back exposure,
/// its picker drawn and Picker target holding `target`, in each theme (the board's B1
/// to B4): Middle grey alone, or Lightness with its slider under it at `lightness`,
/// on darktable's grey ramp. `on` turns the picker on; `last` shows a Last pick.
fn photograph_target(target: u32, lightness: f32, on: bool, last: bool, name: &str) {
    let mut settings = ToolSettings::default();
    settings.set("exposure", "target", ControlValue::Choice(target));
    settings.set("exposure", "lightness", ControlValue::Number(lightness));
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let picked = if last {
            last_picked(false, false, false)
        } else {
            Picked::default()
        };
        let mut harness = targeted_with(picked, which, settings.clone());
        let state = harness.state_mut();
        state.camera = true;
        state.exposure = last.then_some(0.55);
        state.on = on.then_some(EXPOSURE_PICKER);
        harness.run();
        harness.snapshot(format!("{name}-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// Colour calibration's CAT tab as a section draws it, its pickers drawn, the area
/// colour mapping open, with the tool settings and picks the app keeps.
struct Calibrated {
    settings: ToolSettings,
    picked: Picked,
    changes: Vec<Change>,
    /// Its adaptation, where it is not CAT16.
    adaptation: Option<u32>,
}

/// The CAT tab in `which` with these tool settings and picks.
fn calibrated(
    picked: Picked,
    which: Builtin,
    settings: ToolSettings,
) -> Harness<'static, Calibrated> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 900.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, calibrated: &mut Calibrated| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let pickers = Pickers {
                    drawn: PICKING,
                    settings: &calibrated.settings,
                    picked: &calibrated.picked,
                    ..Pickers::NONE
                };
                let mut state = untouched(&ColourCalibration);
                if let Some(adaptation) = calibrated.adaptation {
                    set(
                        &mut state,
                        "adaptation",
                        ControlValue::Choice(adaptation),
                        None,
                    );
                }
                report_readouts(&ColourCalibration, &mut state);
                let groups = |_: &str| true;
                let changes = section(
                    ui,
                    &ColourCalibration,
                    &state,
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &Panels::default(),
                    &groups,
                    true,
                    None,
                    &pickers,
                );
                // Kept as the app keeps them.
                for change in changes {
                    if let Change::Setting {
                        tool,
                        setting,
                        ref value,
                        ..
                    } = change
                    {
                        calibrated.settings.set(tool, setting, value.clone());
                    }
                    calibrated.changes.push(change);
                }
            },
            Calibrated {
                settings,
                picked,
                changes: Vec::new(),
                adaptation: None,
            },
        );
    harness.run();
    harness
}

/// A reading of Colour calibration's picker whose pick showed a brown input patch and,
/// in measure mode, handed back the target it renders at.
fn illuminant_reading(measured: bool) -> apertrust_engine::session::PickerReading {
    use apertrust_tools::pick::{Patch, Shown, Stats};
    let stats = Stats {
        mean: [0.2, 0.15, 0.1, 1.0],
        min: [0.2, 0.15, 0.1, 1.0],
        max: [0.2, 0.15, 0.1, 1.0],
    };
    let settings = if measured {
        vec![
            ("target_lightness", ControlValue::Number(45.2)),
            ("target_chroma", ControlValue::Number(18.4)),
            ("target_hue", ControlValue::Number(62.0)),
        ]
    } else {
        Vec::new()
    };
    apertrust_engine::session::PickerReading {
        through: 3,
        picker: PickerRef::Tool {
            tool: "channelmixerrgb",
            picker: "illuminant",
        },
        region: apertrust_engine::session::Region::Area([0.2, 0.2, 0.4, 0.4]),
        tool: Some(apertrust_engine::session::ToolReading {
            input: Some(stats),
            output: None,
            picked: Some(Shown {
                patch: Some(Patch {
                    srgb: [0.52, 0.41, 0.32],
                    lch: [45.2, 18.4, 62.0],
                }),
                settings,
                ..Shown::default()
            }),
        }),
        frame: None,
    }
}

/// The CAT tab's readout row, darktable's: the CCT the values give, with its tooltip,
/// the light's colour, and the picker at the row's end; hidden with the adaptation
/// none, as darktable's
/// `_update_illuminants` hides all three.
#[test]
fn colour_calibration_s_readout_row_shows_the_cct_the_light_s_colour_and_its_picker() {
    let mut harness = calibrated(Picked::default(), Builtin::Dark, ToolSettings::default());
    let state = untouched(&ColourCalibration);
    let readout = state.readouts[0].readout.unwrap();
    assert_eq!(readout.text, "daylight");
    let words = translator(&harness.ctx);
    let mut args = Args::new();
    let value = f64::from(readout.value.unwrap());
    args.set("value", words.format_number(value, 0, false));
    let text = words.text_with("tool-channelmixerrgb-readout-cct-daylight", Some(&args));
    let cct = harness.get_by_label(&text);
    let swatch = "This is the colour of the scene illuminant before chromatic adaptation. \
                  This colour will be turned into pure white by the adaptation.";
    let colour = harness.get_by_role_and_label(Role::Image, swatch);
    let picker = harness.get_by_role_and_label(Role::Button, "Illuminant from an image area");
    // One line: the text, the swatch filling the row, the picker at its end, with the
    // illuminant under them.
    let (cct, colour, picker) = (cct.rect(), colour.rect(), picker.rect());
    assert!(cct.right() <= colour.left() && colour.right() <= picker.left());
    assert!(colour.width() >= 2.0 * colour.height(), "{colour:?}");
    let illuminant = harness.get_by_role_and_label(Role::ComboBox, "Illuminant");
    assert!(picker.bottom() <= illuminant.rect().top());
    // Its tooltip, darktable's for daylight.
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness.get_by_label(&text).hover();
    harness.run();
    harness.get_by_label(&words.text("tool-channelmixerrgb-readout-cct-daylight-promise"));
    // With no adaptation, none of it.
    harness.state_mut().adaptation = Some(4);
    harness.run();
    assert!(harness.query_by_label(&text).is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::Image, swatch)
            .is_none()
    );
    let picker = "Illuminant from an image area";
    assert!(
        harness
            .query_by_role_and_label(Role::Button, picker)
            .is_none()
    );
}

/// The area colour mapping is live: its settings kept and sent as a gesture ends, the
/// input patch with its L, h and c, "N/A" before a pick; a target measured is kept as the
/// user's own, once; and its title reads "(active)" as darktable's does, in correction
/// mode with the target off L 50 or chroma 0.
#[test]
fn colour_calibration_s_area_colour_mapping_is_live() {
    let mut harness = calibrated(Picked::default(), Builtin::Dark, ToolSettings::default());
    harness.get_by_role_and_label(Role::Button, "Area colour mapping");
    let mode = harness.get_by_role_and_label(Role::ComboBox, "Area mode");
    assert!(!mode.accesskit_node().is_disabled());
    for line in ["L: N/A", "h: N/A", "c: N/A"] {
        assert!(
            harness.query_all_by_label_contains(line).count() > 0,
            "{line}"
        );
    }
    // Measure chosen: sent as the tool's setting, kept.
    mode.click();
    harness.run();
    harness.get_by_label("Measure").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Setting {
            tool: "channelmixerrgb",
            setting: "area_mode",
            value: ControlValue::Choice(1),
            done: true,
        })
    );
    // A target measured, handed to the app once, as a pick's settings are.
    let mut picked = Picked::default();
    let reading = illuminant_reading(true);
    let handed = picked.apply(Some(&reading));
    assert_eq!(
        handed,
        Some((
            "channelmixerrgb",
            vec![
                ("target_lightness", ControlValue::Number(45.2)),
                ("target_chroma", ControlValue::Number(18.4)),
                ("target_hue", ControlValue::Number(62.0)),
            ]
        ))
    );
    assert_eq!(picked.apply(Some(&reading)), None);
    // The title: plain at middle grey, active toward a colour in correction mode only.
    let title = |harness: &Harness<'_, Calibrated>| {
        harness
            .query_by_role_and_label(Role::Button, "Area colour mapping (active)")
            .is_some()
    };
    let mut settings = ToolSettings::default();
    let harness = calibrated(Picked::default(), Builtin::Dark, settings.clone());
    assert!(!title(&harness));
    settings.set(
        "channelmixerrgb",
        "target_chroma",
        ControlValue::Number(18.4),
    );
    let harness = calibrated(Picked::default(), Builtin::Dark, settings.clone());
    assert!(title(&harness));
    settings.set("channelmixerrgb", "area_mode", ControlValue::Choice(1));
    let harness = calibrated(Picked::default(), Builtin::Dark, settings);
    assert!(!title(&harness));
    // After a pick, the input's L, h and c.
    let mut picked = Picked::default();
    picked.apply(Some(&illuminant_reading(false)));
    let harness = calibrated(picked, Builtin::Dark, ToolSettings::default());
    for line in ["L: 45.2%", "h: 62.0 °", "c: 18.4"] {
        assert!(
            harness.query_all_by_label_contains(line).count() > 0,
            "{line}"
        );
    }
}

/// The CAT tab after a pick toward (60, 20, 40°), its title active, in each theme.
#[test]
fn colour_calibration_s_cat_tab_after_a_pick() {
    let mut settings = ToolSettings::default();
    settings.set(
        "channelmixerrgb",
        "target_lightness",
        ControlValue::Number(60.0),
    );
    settings.set(
        "channelmixerrgb",
        "target_chroma",
        ControlValue::Number(20.0),
    );
    settings.set("channelmixerrgb", "target_hue", ControlValue::Number(40.0));
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut picked = Picked::default();
        picked.apply(Some(&illuminant_reading(false)));
        let mut harness = calibrated(picked, which, settings.clone());
        harness.run();
        harness.snapshot(format!("colour-calibration-mapping-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// Colour balance RGB as a section draws it, its pickers drawn, on its tab `tab`, the
/// picker `on` on.
struct Balanced {
    tab: usize,
    on: Option<PickerRef>,
    changes: Vec<Change>,
}

/// Colour balance RGB's section in `which` on its tab `tab`.
fn balanced(which: Builtin, tab: usize) -> Harness<'static, Balanced> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 670.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, balanced: &mut Balanced| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let pickers = Pickers {
                    drawn: PICKING,
                    on: balanced.on,
                    ..Pickers::NONE
                };
                let mut panels = Panels::default();
                panels.apply(&Change::Tab {
                    tool: "colorbalancergb",
                    tab: balanced.tab,
                });
                let changes = section(
                    ui,
                    &ColourBalanceRgb,
                    &untouched(&ColourBalanceRgb),
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &panels,
                    &|_: &str| GROUP_OPEN,
                    true,
                    None,
                    &pickers,
                );
                balanced.changes.extend(changes);
            },
            Balanced {
                tab,
                on: None,
                changes: Vec::new(),
            },
        );
    harness.run();
    harness
}

/// Colour balance RGB's six quads, darktable's: the four hues' on the 4 ways tab and
/// the two fulcrums' on the Masks tab, each named by its picker, its tooltip darktable's
/// words alone, as an area picker's has no line on choosing an area; a press sends `On`
/// with the keys held, Ctrl (Cmd on the Mac) for a hue's own colour.
#[test]
fn colour_balance_rgb_draws_its_six_pickers_and_a_press_sends_on_with_the_keys() {
    let quads = |harness: &Harness<'_, Balanced>| {
        harness
            .query_all_by_role(Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .filter(|label| label.ends_with(": pick from the photo"))
            .collect::<Vec<_>>()
    };
    let mut harness = balanced(Builtin::Dark, 1);
    assert_eq!(
        quads(&harness),
        [
            "Global offset hue: pick from the photo",
            "Shadows lift hue: pick from the photo",
            "Highlights gain hue: pick from the photo",
            "Power hue: pick from the photo",
        ]
    );
    let quad =
        harness.get_by_role_and_label(Role::Button, "Global offset hue: pick from the photo");
    let tip = quad.accesskit_node().description().unwrap_or_default();
    assert_eq!(
        tip,
        "Picks the colour opposite the selected area's. Ctrl-click, Cmd-click on the Mac, \
         picks the area's own."
    );
    quad.click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Power hue: pick from the photo")
        .click_modifiers(Modifiers::COMMAND);
    harness.run();
    let pressed = |picker, command| Change::Picker {
        tool: "colorbalancergb",
        picker,
        action: PickerAction::On { area: command },
        keys: PickKeys {
            command,
            shift: false,
        },
    };
    assert_eq!(
        harness.state().changes,
        [pressed("global_hue", false), pressed("midtones_hue", true)]
    );
    let harness = balanced(Builtin::Dark, 2);
    assert_eq!(
        quads(&harness),
        [
            "White fulcrum: pick from the photo",
            "Contrast grey fulcrum: pick from the photo",
        ]
    );
    let quad = harness.get_by_role_and_label(Role::Button, "White fulcrum: pick from the photo");
    let tip = quad.accesskit_node().description().unwrap_or_default();
    assert_eq!(tip, "Pick colour from the photo");
}

/// Colour balance RGB's 4 ways tab with its four quads, Global offset hue's on, in
/// each theme.
#[test]
fn colour_balance_rgb_s_pickers() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = balanced(which, 1);
        harness.state_mut().on = Some(PickerRef::Tool {
            tool: "colorbalancergb",
            picker: "global_hue",
        });
        harness.run();
        harness.snapshot(format!("colour-balance-rgb-pickers-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// AgX as a section draws it, its pickers drawn, on its Settings tab, the picker `on`
/// on.
struct Toned {
    on: Option<PickerRef>,
    changes: Vec<Change>,
    /// AgX's values as the panel shows them.
    state: ToolState,
}

/// AgX's section in `which`, open on Settings.
fn toned(which: Builtin) -> Harness<'static, Toned> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 620.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, toned: &mut Toned| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let pickers = Pickers {
                    drawn: PICKING,
                    on: toned.on,
                    ..Pickers::NONE
                };
                let changes = section(
                    ui,
                    &Agx,
                    &toned.state,
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &Panels::default(),
                    &|_: &str| GROUP_OPEN,
                    true,
                    None,
                    &pickers,
                );
                toned.changes.extend(changes);
            },
            Toned {
                on: None,
                changes: Vec::new(),
                state: untouched(&Agx),
            },
        );
    harness.run();
    harness
}

/// AgX's five pickers, darktable's: the quads on white and black relative exposure, on
/// the pivot and on its target output, and Auto tune levels' button at the end of its
/// labelled row, each named by its picker, its tooltip darktable's words; a press sends
/// `On` with the keys held. Dynamic range scaling, the pickers' margin, is live, and
/// Read exposure still drawn disabled.
#[test]
fn agx_draws_its_five_pickers_and_a_press_sends_on_with_the_keys() {
    let mut harness = toned(Builtin::Dark);
    let pickers: Vec<String> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .filter(|label| label.ends_with(": pick from the photo"))
        .collect();
    assert_eq!(
        pickers,
        [
            "White relative exposure: pick from the photo",
            "Black relative exposure: pick from the photo",
            "Auto tune levels: pick from the photo",
            "Pivot relative exposure: pick from the photo",
            "Pivot target output: pick from the photo",
        ]
    );
    let tip = |harness: &Harness<'_, Toned>, label: &str| {
        let node = harness.get_by_role_and_label(Role::Button, label);
        node.accesskit_node().description().unwrap_or_default()
    };
    assert_eq!(
        tip(&harness, "White relative exposure: pick from the photo"),
        "Picks the white point."
    );
    assert_eq!(
        tip(&harness, "Auto tune levels: pick from the photo"),
        "Sets black and white relative exposure using the selected area."
    );
    assert!(harness.query_by_label("Auto tune levels").is_some());
    let slider = harness.get_by_role_and_label(Role::Slider, "Dynamic range scaling");
    assert!(!slider.accesskit_node().is_disabled());
    let read = harness.get_by_role_and_label(Role::Button, "Read exposure");
    assert!(!read.accesskit_node().is_disabled());

    harness
        .get_by_role_and_label(Role::Button, "White relative exposure: pick from the photo")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Auto tune levels: pick from the photo")
        .click_modifiers(Modifiers::COMMAND);
    harness.run();
    let pressed = |picker, command| Change::Picker {
        tool: "agx",
        picker,
        action: PickerAction::On { area: command },
        keys: PickKeys {
            command,
            shift: false,
        },
    };
    assert_eq!(
        harness.state().changes,
        [pressed("white", false), pressed("range", true)]
    );
}

/// AgX's Primaries tab in `which`, its changes shown as the app's mirror shows them.
fn primaried(which: Builtin) -> Harness<'static, Toned> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 620.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, toned: &mut Toned| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let mut panels = Panels::default();
                panels.apply(&Change::Tab {
                    tool: "agx",
                    tab: 1,
                });
                let changes = section(
                    ui,
                    &Agx,
                    &untouched(&Agx),
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &panels,
                    &|_: &str| GROUP_OPEN,
                    true,
                    None,
                    &Pickers::NONE,
                );
                toned.changes.extend(changes);
            },
            Toned {
                on: None,
                changes: Vec::new(),
                state: untouched(&Agx),
            },
        );
    harness.run();
    harness
}

/// Reset primaries is a line: its label, then a menu button that opens a menu of
/// Blender-like, Smooth and Unmodified, reported expanded while open; choosing Smooth
/// runs its action on the values shown, sent as one gesture, one history step.
#[test]
fn reset_primaries_opens_its_menu_and_smooth_sends_its_writes() {
    let mut harness = primaried(Builtin::Dark);
    // Its label, then its button, named by the same words.
    assert_eq!(harness.query_all_by_label("Reset primaries").count(), 2);
    let button = harness.get_by_role_and_label(Role::Button, "Reset primaries");
    assert_eq!(button.accesskit_node().data().is_expanded(), Some(false));
    button.click();
    harness.run();
    let menu = harness.get_by_role_and_label(Role::Menu, "Reset primaries");
    let items: Vec<String> = menu
        .query_all_by_role(Role::MenuItem)
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(items, ["Blender-like", "Smooth", "Unmodified"]);
    harness
        .get_by_role_and_label(Role::MenuItem, "Smooth")
        .click();
    harness.run();
    let Some(Change::Action {
        tool: "agx",
        action: "primaries_smooth",
        values,
    }) = harness.state().changes.last().cloned()
    else {
        panic!("{:?}", harness.state().changes);
    };
    let writes = action_writes(
        &[&Agx],
        "agx",
        "primaries_smooth",
        &values,
        &PublishedValues::new(),
        &testing::image(),
        false,
    );
    let image = testing::image();
    let read = PublishedValues::new();
    let smooth = Agx
        .action("primaries_smooth", &values, &read, &image)
        .unwrap();
    assert_eq!(writes.len(), smooth.iter().count());
    assert!(writes[..writes.len() - 1].iter().all(|(_, _, done)| !done));
    assert!(writes.last().unwrap().2);
    for (control, value, _) in &writes {
        assert_eq!(smooth.get(control), Some(value), "{control}");
    }
}

/// AgX's Primaries tab, Reset primaries' menu button and Set from above at Reverse
/// all's end, in each theme, and the menu open in the dark one.
#[test]
fn agx_s_primaries() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = primaried(which);
        harness.snapshot(format!("agx-primaries-{theme}"));
        results.extend_harness(&mut harness);
    }
    let mut harness = primaried(Builtin::Dark);
    harness
        .get_by_role_and_label(Role::Button, "Reset primaries")
        .click();
    harness.run();
    harness.snapshot("agx-primaries-menu-dark");
    results.extend_harness(&mut harness);
}

/// Read exposure reads Exposure's effective exposure as the panel shows Exposure, and
/// sets the range from it as darktable does: with Exposure at +1 EV and Compensate
/// camera exposure on, on a photo whose camera biased it +0.7 EV, from 0.3 EV, one
/// gesture. A press on its button sends its action.
#[test]
fn read_exposure_sets_the_range_from_exposure_s_effective_exposure() {
    let mut image = testing::image();
    let camera = image.camera.as_mut().unwrap();
    camera.exposure_bias = 0.7;
    camera.highlight_preservation = 0.0;
    let mut exposure = untouched(&Exposure);
    set(&mut exposure, "exposure", ControlValue::Number(1.0), None);
    set(&mut exposure, "camera_bias", ControlValue::Bool(true), None);
    let states = [untouched(&Agx), exposure];
    let tools: &[&dyn ProcessingTool] = &[&Agx, &Exposure];
    let read = published(tools, &states, "agx", "read_exposure", &image);
    let fact = apertrust_tools::Published {
        tool: "exposure",
        id: "effective_exposure",
    };
    let e = read.get(&fact).unwrap();
    assert!((e - 0.3).abs() < 1e-6, "{e}");
    let values = values(&states[0]);
    let writes = action_writes(tools, "agx", "read_exposure", &values, &read, &image, false);
    let scaling = 1.0 + values.number("dynamic_range_scaling") / 100.0;
    let black = (-8.0 + 0.5 * e) * scaling;
    let white = ((4.0 + 0.8 * f64::from(e)) * f64::from(scaling)) as f32;
    assert_eq!(
        writes,
        [
            (
                "range_black_relative_ev",
                ControlValue::Number(black),
                false
            ),
            ("range_white_relative_ev", ControlValue::Number(white), true),
        ]
    );
    // Only what an action declares it reads: nothing for Set from above.
    let none = published(tools, &states, "agx", "set_from_above", &image);
    assert_eq!(none, PublishedValues::new());

    let mut harness = toned(Builtin::Dark);
    harness
        .get_by_role_and_label(Role::Button, "Read exposure")
        .click();
    harness.run();
    let pressed = harness.state().changes.last();
    assert!(
        matches!(
            pressed,
            Some(Change::Action {
                tool: "agx",
                action: "read_exposure",
                ..
            })
        ),
        "{pressed:?}"
    );
}

/// On AgX's Settings tab, Tab meets Auto tune levels' picker and then Read exposure, the
/// reading order of darktable's line.
#[test]
fn tab_meets_auto_tune_levels_then_read_exposure() {
    let mut harness = toned(Builtin::Dark);
    let mut met = Vec::new();
    for _ in 0..20 {
        harness.key_press(Key::Tab);
        harness.run();
        let focused = harness.get_by(|node| node.is_focused());
        met.push(focused.accesskit_node().label().unwrap_or_default());
    }
    let at = met
        .iter()
        .position(|label| label == "Auto tune levels: pick from the photo")
        .unwrap_or_else(|| panic!("{met:?}"));
    assert_eq!(met[at + 1], "Read exposure", "{met:?}");
}

/// Where a slider's value is drawn: the painted text `value`'s left edge.
fn value_x(harness: &Harness<'_, impl Sized>, value: &str) -> f32 {
    fn find(shape: &egui::Shape, value: &str) -> Option<f32> {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, value)),
            egui::Shape::Text(text) if text.galley.text() == value => Some(text.pos.x),
            _ => None,
        }
    }
    (harness.output().shapes.iter())
        .find_map(|clipped| find(&clipped.shape, value))
        .unwrap_or_else(|| panic!("no {value}"))
}

/// Toe power's warning shows at once on a change pending that makes the curve fall
/// back, its message darktable's, heard as the slider's description, and Shoulder
/// power's value stays where it was drawn without it; the Settings tab with the toe's
/// warning on, in each theme.
#[test]
fn toe_power_s_warning_follows_a_pending_change() {
    let mut harness = panel(&Agx, untouched(&Agx));
    harness.set_size(egui::vec2(400.0, 700.0));
    harness.run();
    let slider = harness.get_by_role_and_label(Role::Slider, "Toe power");
    let promise = slider.accesskit_node().description().unwrap_or_default();
    assert!(promise.starts_with("Contrast in shadows"), "{promise}");
    let (toe, shoulder) = (value_x(&harness, "1.50"), value_x(&harness, "3.30"));
    let state = &mut harness.state_mut().state;
    Pending::Control {
        tool: "agx",
        control: "range_black_relative_ev",
        value: ControlValue::Number(-2.0),
    }
    .show(&Agx, state, &testing::image());
    let warned = |id| state.warnings.iter().any(|w| w.id == id && w.on);
    assert!(warned("toe") && !warned("shoulder"));
    harness.run();
    let slider = harness.get_by_role_and_label(Role::Slider, "Toe power");
    let message = slider.accesskit_node().description().unwrap_or_default();
    assert!(
        message.starts_with("Toe power cannot be applied"),
        "{message}"
    );
    assert_eq!(value_x(&harness, "1.50"), toe);
    assert_eq!(value_x(&harness, "3.30"), shoulder);

    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = toned(which);
        Pending::Control {
            tool: "agx",
            control: "range_black_relative_ev",
            value: ControlValue::Number(-2.0),
        }
        .show(&Agx, &mut harness.state_mut().state, &testing::image());
        harness.run();
        harness.snapshot(format!("agx-settings-line-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// AgX's Settings tab with its pickers drawn, Auto tune levels' on, in each theme.
#[test]
fn agx_s_settings_with_its_pickers() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = toned(which);
        harness.state_mut().on = Some(PickerRef::Tool {
            tool: "agx",
            picker: "range",
        });
        harness.run();
        harness.snapshot(format!("agx-settings-pickers-{theme}"));
        results.extend_harness(&mut harness);
    }
}

#[test]
fn exposure_s_picker_target_at_middle_grey() {
    photograph_target(0, 50.0, false, false, "exposure-middle-grey");
}

#[test]
fn exposure_s_picker_target_at_lightness() {
    photograph_target(1, 92.0, false, false, "exposure-lightness");
}

/// The board's B4: Lightness chosen, a Last pick shown, the picker on.
#[test]
fn exposure_s_picker_on_at_lightness_after_a_pick() {
    photograph_target(1, 92.0, true, true, "exposure-lightness-last-pick");
}

/// The board's B1: Picker target's list open, its three options each with its tooltip.
#[test]
fn exposure_s_picker_target_list_open() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = targeted_with(Picked::default(), which, ToolSettings::default());
        harness.state_mut().camera = true;
        harness.run();
        harness
            .get_by_role_and_label(Role::ComboBox, "Picker target")
            .click();
        harness.run();
        harness.snapshot(format!("exposure-picker-target-open-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// The tool as the board's A1 and C2 draw it, on a colour raw with a camera bias and a
/// held-back exposure and its picker drawn: at its defaults, and with Mode set to
/// Manual.
#[test]
fn exposure_s_manual_page_with_its_picker_drawn() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = targeted_with(Picked::default(), which, ToolSettings::default());
        harness.state_mut().camera = true;
        harness.run();
        harness.snapshot(format!("exposure-pickers-{theme}"));
        results.extend_harness(&mut harness);
        harness.state_mut().mode_set = true;
        harness.run();
        harness.snapshot(format!("exposure-manual-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// Exposure's pick that read L 41 % and lands at 50 %, +0.55 EV, with these warnings.
fn last_picked(clipped: bool, short: bool, black: bool) -> Picked {
    use apertrust_tools::pick::{LastPick, Patch, PickWarnings, Short};
    let mut reading = exposure_reading();
    let shown = reading.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings.clear();
    let (before, after) = if short { (2.0, 12.0) } else { (41.0, 50.0) };
    shown.last = Some(LastPick {
        before,
        after,
        exposure: if short { 17.2 } else { 0.55 },
        patches: [before, after].map(|l| Patch::of_lch([l, 0.0, 0.0])),
    });
    shown.warnings = PickWarnings {
        clipped,
        short: short.then_some(Short {
            exposure: 18.0,
            reached: 12.0,
            target: 50.0,
            black,
        }),
    };
    let mut picked = Picked::default();
    picked.apply(Some(&reading));
    picked
}

/// Last pick (decision 88): nothing before a pick; after one, the readout with its
/// a patch before each value, "L 41 % → L 50 % · +0.55 EV", its tooltip its promise; each warning a
/// line of its own above it, the clipped one first, its tooltip saying why, the short
/// one's adding the black moved where the pick moved it.
#[test]
fn exposure_s_last_pick_shows_what_the_pick_did_and_its_warnings() {
    let harness = targeted(Picked::default());
    assert!(harness.query_by_label_contains("Last pick").is_none());
    let harness = targeted(last_picked(false, false, false));
    let row = harness.get_by_role_and_label(Role::Label, "Last pick L 41 % → L 50 % · +0.55 EV");
    assert!(
        harness
            .query_by_label("The area has clipped pixels")
            .is_none()
    );
    // Under Picker target, above the camera's rows and Black level correction.
    let target = harness.get_by_role_and_label(Role::ComboBox, "Picker target");
    let black = harness.get_by_role_and_label(Role::Slider, "Black level correction");
    assert!(target.rect().bottom() <= row.rect().top());
    assert!(row.rect().bottom() <= black.rect().top());
    let both = targeted(last_picked(true, true, true));
    let clipped = both.get_by_role_and_label(Role::Label, "The area has clipped pixels");
    let short = both.get_by_role_and_label(
        Role::Label,
        "Exposure at +18 EV: the area is L 12 %, not 50 %",
    );
    let last = both.get_by_role_and_label(Role::Label, "Last pick L 2 % → L 12 % · +17.20 EV");
    assert!(clipped.rect().top() < short.rect().top());
    assert!(short.rect().top() < last.rect().top());
    assert_eq!(
        short.accesskit_node().description().as_deref(),
        Some("Exposure reached its end of +18 EV\nBlack level was moved to keep black below white")
    );
    assert_eq!(
        clipped.accesskit_node().description().as_deref(),
        Some("Its lightness reads low: pick an area with no clipped highlights")
    );
    // Taken away as its patch is, by an undo.
    let mut picked = last_picked(false, false, false);
    picked.sent(9, Picked::clears(&apertrust_engine::session::Command::Undo));
    assert!(picked.last("exposure").is_none());
}

/// A new pick of the same picker with no Last pick of its own, as one toward L 0 that
/// writes nothing, takes the shown one and its warnings away; another picker's pick,
/// the reference's, leaves them (decision 88).
#[test]
fn a_pick_with_no_last_pick_takes_the_shown_one_away() {
    let mut picked = last_picked(true, true, false);
    assert!(picked.last("exposure").is_some());
    let mut reference = exposure_reading();
    reference.picker = PickerRef::Tool {
        tool: "exposure",
        picker: "reference",
    };
    reference.through = 4;
    let shown = reference.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings = vec![("reference_lightness", ControlValue::Number(40.0))];
    picked.apply(Some(&reference));
    assert!(picked.last("exposure").is_some());
    let mut none = exposure_reading();
    none.through = 5;
    let shown = none.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings.clear();
    shown.patch = Some(apertrust_tools::pick::Patch::of_lch([30.0, 0.0, 0.0]));
    picked.apply(Some(&none));
    assert!(picked.last("exposure").is_none());
}

/// Exposure's manual page after a pick, in each theme (the board's Last pick and
/// warning variants), on a colour raw with a camera bias and a held-back exposure and
/// the picker on: Last pick alone, with the clipped warning, short with the black
/// moved, and both.
fn photograph_last_pick(clipped: bool, short: bool, name: &str) {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = targeted_with(
            last_picked(clipped, short, short),
            which,
            ToolSettings::default(),
        );
        let state = harness.state_mut();
        state.camera = true;
        state.on = Some(EXPOSURE_PICKER);
        // Exposure where the pick put it: +18 EV held short, else 0.55 EV over 0.
        state.exposure = Some(if short { 18.0 } else { 0.55 });
        harness.run();
        harness.snapshot(format!("{name}-{theme}"));
        results.extend_harness(&mut harness);
    }
}

#[test]
fn exposure_s_last_pick() {
    photograph_last_pick(false, false, "exposure-last-pick");
}

#[test]
fn exposure_s_last_pick_of_clipped_pixels() {
    photograph_last_pick(true, false, "exposure-last-pick-clipped");
}

#[test]
fn exposure_s_last_pick_short() {
    photograph_last_pick(false, true, "exposure-last-pick-short");
}

#[test]
fn exposure_s_last_pick_clipped_and_short() {
    photograph_last_pick(true, true, "exposure-last-pick-both");
}

/// The settings with Picker target at Reference, and the reference at `lightness`
/// measured on `photo`, or none.
fn referenced(reference: Option<(f32, &str)>) -> ToolSettings {
    let mut settings = ToolSettings::default();
    settings.set("exposure", "target", ControlValue::Choice(2));
    if let Some((lightness, photo)) = reference {
        let lightness = ControlValue::Number(lightness);
        settings.set("exposure", "reference_lightness", lightness);
        settings.set_text("exposure", "reference_photo", photo.to_owned());
    }
    settings
}

const REFERENCE_PHOTO: &str = "/photos/IMG_2041.CR3";

/// With Reference chosen and none set (decision 88): the row says none, Exposure's
/// picker is disabled saying why, and ⋯'s Clear Reference waits for one; its own picker
/// and Set Reference from an Area ask for the reference picker.
#[test]
fn with_no_reference_exposure_s_picker_waits_and_the_row_offers_its_own() {
    let mut harness = targeted_with(Picked::default(), Builtin::Dark, referenced(None));
    harness.get_by_role_and_label(Role::Label, "Reference none");
    let why = "Set a reference first, with the picker on the Reference row";
    let exposure = harness.get_by_role_and_label(Role::Button, why);
    assert!(exposure.accesskit_node().is_disabled());
    assert!(quad_tip(
        &mut harness,
        "Set a reference first, with the picker on the Reference row"
    ));
    harness
        .get_by_role_and_label(Role::Button, "Set the reference from an area")
        .click();
    harness.run();
    let asked = |change: Option<&Change>| {
        matches!(
            change,
            Some(Change::Picker {
                tool: "exposure",
                picker: "reference",
                action: PickerAction::On { .. },
                ..
            })
        )
    };
    assert!(asked(harness.state().changes.last()));
    harness
        .get_by_role_and_label(Role::Button, "Reference options")
        .click();
    harness.run();
    assert!(
        harness
            .get_by_label("Clear Reference")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Set Reference from an Area").click();
    harness.run();
    assert!(asked(harness.state().changes.last()));
}

/// A reference `--conf` gives keeps it for the run: the row's picker and ⋯ are drawn
/// disabled, saying why, as the Settings dialog says of an overridden row.
#[test]
fn a_reference_conf_gives_is_drawn_disabled() {
    let given = vec!["tools.exposure.reference_lightness=60".to_owned()];
    let overrides = crate::settings::overrides(&given).expect("read");
    let folder = crate::testing::settings::Folder::new("reference-conf-row");
    let (_, settings) = crate::settings::Keeper::open_with(folder.storage(), &overrides);
    let mut settings = settings.tool_settings;
    settings.set("exposure", "target", ControlValue::Choice(2));
    let mut harness = targeted_with(Picked::default(), Builtin::Dark, settings);
    harness.get_by_role_and_label(Role::Label, "Reference L 60 %");
    for name in ["Set the reference from an area", "Reference options"] {
        let button = harness.get_by_role_and_label(Role::Button, name);
        assert!(button.accesskit_node().is_disabled(), "{name}");
    }
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness
        .get_by_role_and_label(Role::Button, "Set the reference from an area")
        .hover();
    harness.run();
    harness.get_by_label("Set by --conf for this run");
    harness
        .get_by_role_and_label(Role::Button, "Reference options")
        .click();
    harness.run();
    assert!(harness.query_by_label("Clear Reference").is_none());
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
}

/// A reference whose photo is not known shows its L alone, with no photo part, and
/// Exposure's picker says it will match that L.
#[test]
fn a_reference_with_no_photo_known_shows_its_l_alone() {
    // As `--conf tools.exposure.reference_lightness=60` gives one.
    let mut settings = referenced(None);
    settings.set(
        "exposure",
        "reference_lightness",
        ControlValue::Number(60.0),
    );
    let mut harness = targeted_with(Picked::default(), Builtin::Dark, settings);
    harness.get_by_role_and_label(Role::Label, "Reference L 60 %");
    assert!(quad_tip(&mut harness, "Match an area to L 60 %"));
}

/// A reference set shows its L and its photo, "this photo" on the photo it was
/// measured on, its name dimmed and said gone once the file is; Exposure's picker says
/// what it will match; Clear Reference takes both settings away.
#[test]
fn a_reference_shows_its_photo_and_is_cleared_whole() {
    let settings = referenced(Some((62.0, REFERENCE_PHOTO)));
    let mut harness = targeted_with(Picked::default(), Builtin::Dark, settings);
    harness.get_by_role_and_label(Role::Label, "Reference L 62 % · IMG_2041");
    let action = "Match an area to IMG_2041 (L 62 %)";
    let exposure = harness.get_by_role_and_label(Role::Button, action);
    assert!(!exposure.accesskit_node().is_disabled());
    assert!(quad_tip(&mut harness, action));
    harness.state_mut().photo = Some(REFERENCE_PHOTO.into());
    harness.run();
    // The reference measured on the open photo says so, the button's name and its tip.
    assert!(quad_tip(
        &mut harness,
        "Match an area to this photo (L 62 %)"
    ));
    harness.get_by_role_and_label(Role::Label, "Reference L 62 % · this photo");
    harness.state_mut().photo = None;
    harness.state_mut().gone = true;
    harness.run();
    let row = harness.get_by_role_and_label(Role::Label, "Reference L 62 % · IMG_2041");
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("The photo it was measured on is no longer there")
    );
    harness
        .get_by_role_and_label(Role::Button, "Reference options")
        .click();
    harness.run();
    harness.get_by_label("Clear Reference").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::ClearReference {
            tool: "exposure",
            lightness: "reference_lightness",
            photo: "reference_photo",
        })
    );
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Reference none");
}

/// Exposure's manual page with Picker target at Reference, in each theme, as the
/// board's reference variants, on a colour raw with a camera bias and a held-back
/// exposure: `reference` set or none, measuring while its picker is on, on the photo
/// open, or on a photo gone.
fn photograph_reference(
    reference: Option<(f32, &str)>,
    measuring: bool,
    this_photo: bool,
    gone: bool,
    name: &str,
) {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = targeted_with(Picked::default(), which, referenced(reference));
        let state = harness.state_mut();
        state.camera = true;
        state.on = measuring.then_some(PickerRef::Tool {
            tool: "exposure",
            picker: "reference",
        });
        state.photo = this_photo.then(|| REFERENCE_PHOTO.into());
        state.gone = gone;
        harness.run();
        harness.snapshot(format!("{name}-{theme}"));
        results.extend_harness(&mut harness);
    }
}

#[test]
fn exposure_s_reference_none() {
    photograph_reference(None, false, false, false, "exposure-reference-none");
}

/// The reference picker measuring, with a reference already set: the row says
/// measuring in place of its value.
#[test]
fn exposure_s_reference_measuring() {
    let reference = Some((62.0, REFERENCE_PHOTO));
    photograph_reference(
        reference,
        true,
        false,
        false,
        "exposure-reference-measuring",
    );
}

/// The board's B8: Exposure's picker on, matching the reference, a Last pick shown.
#[test]
fn exposure_s_picker_matching_a_reference() {
    let settings = referenced(Some((62.0, REFERENCE_PHOTO)));
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = targeted_with(last_picked(false, false, false), which, settings.clone());
        let state = harness.state_mut();
        state.camera = true;
        state.on = Some(EXPOSURE_PICKER);
        state.exposure = Some(0.55);
        harness.run();
        harness.snapshot(format!("exposure-reference-matching-{theme}"));
        results.extend_harness(&mut harness);
    }
}

#[test]
fn exposure_s_reference_on_this_photo() {
    let reference = Some((62.0, REFERENCE_PHOTO));
    photograph_reference(
        reference,
        false,
        true,
        false,
        "exposure-reference-this-photo",
    );
}

#[test]
fn exposure_s_reference_on_another_photo() {
    let reference = Some((62.0, REFERENCE_PHOTO));
    photograph_reference(reference, false, false, false, "exposure-reference");
}

#[test]
fn exposure_s_reference_on_a_photo_gone() {
    let reference = Some((62.0, REFERENCE_PHOTO));
    photograph_reference(reference, false, false, true, "exposure-reference-gone");
}

/// The reference row's ⋯ open, its two items, Clear Reference live with one set.
#[test]
fn exposure_s_reference_menu_in_the_dark_theme() {
    let settings = referenced(Some((62.0, REFERENCE_PHOTO)));
    let mut harness = targeted_with(Picked::default(), Builtin::Dark, settings);
    harness
        .get_by_role_and_label(Role::Button, "Reference options")
        .click();
    harness.run();
    harness.snapshot("exposure-reference-menu-dark");
}

const CURVE: &str = "Colour equalizer, curve";

/// The Colour equalizer's section open on `tab`, its controls as `set` says, and its
/// graph's frame.
fn colour_equalizer(
    tool: &'static dyn ProcessingTool,
    tab: &str,
    set_to: &[(&str, f32)],
) -> (Harness<'static, Panel>, egui::Rect) {
    let mut state = untouched(tool);
    for &(control, value) in set_to {
        set(
            &mut state,
            control,
            ControlValue::Number(value),
            Some(Mark::Kept),
        );
        // A control set turns the switched tool on, as the session reports it.
        (state.enabled, state.edited) = (true, true);
    }
    let mut harness = panel(tool, state);
    harness.run();
    if tab != "Hue" {
        harness.get_by_role_and_label(Role::Tab, tab).click();
        harness.run();
    }
    harness.run();
    // Half a second on, so no earlier click makes a double-click.
    for _ in 0..30 {
        harness.step();
    }
    harness.state_mut().changes.clear();
    let graph = harness.get_by_role_and_label(Role::Group, CURVE).rect();
    (harness, graph)
}

/// Where node `k` lies on `graph` at `value` of its range, `low` to `high`, with Node
/// placement `shift` in degrees.
fn on_graph(
    graph: egui::Rect,
    k: usize,
    shift: f32,
    value: f32,
    [low, high]: [f32; 2],
) -> egui::Pos2 {
    pos2(
        graph.left() + (k as f32 / 8.0 + shift / 360.0) * graph.width(),
        graph.top() + (high - value) / (high - low) * graph.height(),
    )
}

/// A press at `from` and a drag to `to`.
fn drag_from(harness: &mut Harness<'static, Panel>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
}

/// Two clicks at `at`, a double-click.
fn double_click_at(harness: &mut Harness<'static, Panel>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.step();
    for _ in 0..2 {
        harness.drag_at(at);
        harness.step();
        harness.drop_at(at);
        harness.step();
    }
    harness.step();
}

/// The values the changes set, by control, and whether each set ended its gesture.
fn nodes_set(changes: &[Change]) -> Vec<(&'static str, f32, bool)> {
    changes
        .iter()
        .map(|change| match change {
            Change::Set {
                tool: "colorequal",
                control,
                value: ControlValue::Number(value),
                done,
            } => (*control, *value, *done),
            other => panic!("not a node's value: {other:?}"),
        })
        .collect()
}

#[test]
fn the_colour_equalizer_draws_its_graph_on_each_tab() {
    let set = [
        ("hue_green", 40.0),
        ("hue_blue", -30.0),
        ("sat_orange", 50.0),
        ("sat_cyan", -60.0),
        ("bright_yellow", 30.0),
        ("bright_magenta", -40.0),
    ];
    let mut results = egui_kittest::SnapshotResults::new();
    for (tab, snapshot) in [
        ("Hue", "colour-equalizer-hue"),
        ("Saturation", "colour-equalizer-saturation"),
        ("Brightness", "colour-equalizer-brightness"),
    ] {
        let (mut harness, _) = colour_equalizer(&ColourEqualizer, tab, &set);
        // Each node a slider named by its node's full name, in the graph, its only row.
        let name = format!("{tab}: red");
        let red = harness
            .get_all_by_role_and_label(Role::Slider, &name)
            .count();
        assert_eq!(red, 1, "{name}");
        harness.snapshot(snapshot);
        results.extend_harness(&mut harness);
    }
}

#[test]
fn dragging_a_node_of_the_colour_equalizer_s_graph_sets_it() {
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Hue", &[]);
    // Green from its ground up a quarter of the graph: 90° of the 360° it spans.
    let from = on_graph(graph, 3, 0.0, 0.0, [-180.0, 180.0]);
    let to = on_graph(graph, 3, 0.0, 90.0, [-180.0, 180.0]);
    drag_from(&mut harness, from, to);
    let set = nodes_set(&harness.state().changes);
    assert!(
        set.iter().all(|&(control, ..)| control == "hue_green"),
        "{set:?}"
    );
    let &(_, value, done) = set.last().unwrap();
    assert!(done && (value - 90.0).abs() < 1.0, "{set:?}");
    assert!(set[..set.len() - 1].iter().all(|&(.., done)| !done));
    let shown = control(&harness.state().state, "hue_green").unwrap();
    assert_eq!(shown.value, ControlValue::Number(value));
}

#[test]
fn a_press_off_every_node_of_the_colour_equalizer_s_graph_moves_nothing() {
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Saturation", &[]);
    // Over green, a quarter of the graph above it.
    let from = on_graph(graph, 3, 0.0, 50.0, [-100.0, 100.0]);
    let to = on_graph(graph, 3, 0.0, 80.0, [-100.0, 100.0]);
    drag_from(&mut harness, from, to);
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
}

#[test]
fn a_double_click_on_the_colour_equalizer_s_graph_resets_a_node_or_all() {
    let set = [("bright_red", 20.0), ("bright_blue", -40.0)];
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Brightness", &set);
    let range = [-100.0, 100.0];
    double_click_at(&mut harness, on_graph(graph, 5, 0.0, -40.0, range));
    assert_eq!(
        harness.state().changes,
        [Change::Reset {
            tool: "colorequal",
            control: "bright_blue"
        }]
    );
    for _ in 0..30 {
        harness.step();
    }
    harness.state_mut().changes.clear();
    // Off every node, every node of the tab, as one step.
    double_click_at(&mut harness, on_graph(graph, 2, 0.0, 80.0, range));
    let resets = BRIGHTNESSES.iter().map(|&control| Change::Reset {
        tool: "colorequal",
        control,
    });
    assert_eq!(harness.state().changes, [Change::Step(resets.collect())]);
}

const BRIGHTNESSES: [&str; 8] = [
    "bright_red",
    "bright_orange",
    "bright_yellow",
    "bright_green",
    "bright_cyan",
    "bright_blue",
    "bright_lavender",
    "bright_magenta",
];

#[test]
fn the_colour_equalizer_s_graph_moves_and_resets_a_node_from_the_keys() {
    let (mut harness, _) = colour_equalizer(&ColourEqualizer, "Hue", &[]);
    harness.get_by_role_and_label(Role::Group, CURVE).focus();
    harness.run();
    // End chooses magenta; a step up is its slider's, 1°, ten with Shift.
    harness.key_press(Key::End);
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    harness.run();
    assert_eq!(
        nodes_set(&harness.state().changes),
        [("hue_magenta", 1.0, true), ("hue_magenta", 11.0, true)]
    );
    harness.state_mut().changes.clear();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Reset {
            tool: "colorequal",
            control: "hue_magenta"
        }]
    );
}

#[test]
fn node_placement_moves_the_colour_equalizer_s_nodes_along_the_hue() {
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Hue", &[("hue_shift", 22.5)]);
    // Red a sixteenth of the graph in, where it would be off the graph's start.
    let range = [-180.0, 180.0];
    let from = on_graph(graph, 0, 22.5, 0.0, range);
    let to = on_graph(graph, 0, 22.5, -45.0, range);
    drag_from(&mut harness, from, to);
    let set = nodes_set(&harness.state().changes);
    let &(control, value, done) = set.last().unwrap();
    assert!(
        control == "hue_red" && done && (value + 45.0).abs() < 1.0,
        "{set:?}"
    );
}

/// The Colour equalizer, its curve panicking, as a tool's code may.
struct ShakyColour;

impl ProcessingTool for ShakyColour {
    fn definition(&self) -> &'static ProcessingDefinition {
        ColourEqualizer.definition()
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        ColourEqualizer.owns()
    }

    fn bind(
        &self,
        values: &apertrust_tools::ToolValues,
        image: &ImageContext,
        base: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        ColourEqualizer.bind(values, image, base)
    }

    fn curve(&self, _: &str, _: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        panic!("the curve panics")
    }
}

#[test]
fn a_hue_curve_whose_tool_panics_draws_no_curve_and_moves_nothing() {
    let (mut harness, graph) = colour_equalizer(&ShakyColour, "Hue", &[("hue_red", 10.0)]);
    let range = [-180.0, 180.0];
    let from = on_graph(graph, 3, 0.0, 0.0, range);
    drag_from(&mut harness, from, on_graph(graph, 3, 0.0, 90.0, range));
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
}

#[test]
fn a_tool_s_title_is_its_own_message_a_utility_s_its_section_s() {
    let words = Translator::new(Locale::EnGb);
    assert_eq!(tool_title(&words, "exposure"), "Exposure");
    assert_eq!(tool_title(&words, "export"), "Export");
    assert_eq!(title_message("history"), "section-history");
}
