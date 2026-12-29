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

use super::{Page, label_value, section, slider_row};
use crate::mirror::pending::{Pending, control, control_mut, values};
use crate::testing::actions::registry;
use crate::testing::tool_panel::{
    GRAPH, LOCAL_CONTRAST, LocalContrast, METHOD, MIDTONES, Panel, THEMES, VIGNETTING, along,
    camera_photo, on_photo, panel, perspective, report_availability, set, shape, toned, twin_views,
    untouched, vignetting,
};
use crate::tool_panel::header::Head;
use crate::tool_panel::picker_rows::Pickers;
use crate::tool_panel::*;
use apertrust_engine::session::{PhotoModeRef, ToolState};
use apertrust_operations::OPERATIONS;
use apertrust_plugin::ImageContext;
use apertrust_tools::Base;
use apertrust_tools::processing::colour_balance::ColourBalance;
use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::processing::curves::Curves;
use apertrust_tools::processing::demosaic::Demosaic;
use apertrust_tools::processing::dynamic_range::DynamicRange;
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::highlight_reconstruction::HighlightReconstruction;
use apertrust_tools::processing::input_colour_profile::InputColourProfile;
use apertrust_tools::processing::output_colour_profile::OutputColourProfile;
use apertrust_tools::processing::primaries::Primaries;
use apertrust_tools::processing::tone_equalizer::ToneEqualizer;
use apertrust_tools::processing::vignetting::Vignetting;
use apertrust_tools::processing::white_balance::WhiteBalance;
use apertrust_tools::testing::{self, Sample, Twin};
use apertrust_tools::{ControlKind, ProcessingDefinition, ProcessingTool, Row, Slider};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme, Translator, theme, translator};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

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

/// Types `text` into the slider `name`'s value field as the keyboard does: typed on its
/// focused track it opens the field holding it, then Enter sets it.
fn type_into(harness: &mut Harness<'_, Panel>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::Slider, name).focus();
    harness.run();
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// Colour Balance's Show eyes, `View` end items on its Tonal ranges' three sliders, drawn
/// as their quads (decision 138): disabled while the tool is off, each pressed asking for
/// its view, and pressed again while on for none; on a photo open for viewing only too,
/// since a view edits nothing.
#[test]
fn colour_balance_s_eyes_ask_for_their_views_and_again_for_none() {
    let press_on = |mut state: ToolState, eye: &str, editable: bool| {
        // A photo open for viewing only: every control reported unavailable.
        for control in state.controls.iter_mut().filter(|_| !editable) {
            control.available = false;
        }
        let mut harness = panel(&ColourBalance, state);
        harness.state_mut().editable = editable;
        harness.set_size(egui::vec2(400.0, 900.0));
        harness.run();
        harness.state_mut().groups.insert("tonal_ranges", true);
        harness.run();
        harness.run();
        harness.state_mut().changes.clear();
        let show = harness.get_by_label(eye);
        let disabled = show.accesskit_node().is_disabled();
        show.click();
        harness.run();
        (disabled, harness.state().changes.clone())
    };
    let press = |state: ToolState, eye: &str| press_on(state, eye, true);
    let off = untouched(&ColourBalance);
    let on = ToolState {
        enabled: true,
        off: false,
        ..off.clone()
    };
    let asked = |view| Change::View {
        tool: "colour_balance",
        view,
    };
    for (eye, view) in [
        ("Show shadows", "shadows"),
        ("Show mid-tones", "mid_tones"),
        ("Show highlights", "highlights"),
    ] {
        assert_eq!(press(off.clone(), eye), (true, Vec::new()), "{eye}");
        assert_eq!(
            press(on.clone(), eye),
            (false, vec![asked(Some(view))]),
            "{eye}"
        );
        let shown = ToolState {
            view: Some(view),
            ..on.clone()
        };
        assert_eq!(press(shown, eye), (false, vec![asked(None)]), "{eye}");
        assert_eq!(
            press_on(on.clone(), eye, false),
            (false, vec![asked(Some(view))]),
            "{eye} on a photo open for viewing only"
        );
    }
}

#[test]
fn a_track_spans_darktable_s_soft_range_and_a_typed_value_reaches_the_range() {
    // Vibrance holds ±100 % and its track spans darktable's ±50 %.
    let name = "Vibrance";
    let mut harness = panel(&ColourBalance, untouched(&ColourBalance));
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
            tool: "colour_balance",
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
            tool: "colour_balance",
            control: "vibrance",
            value: percent(100.0),
            done: true,
        })
    );
}

/// White Balance's coefficients hold what temperature and tint give past their sliders'
/// 0 to 8, as darktable's parameters do: such a red shows as itself, the handle at the
/// track's end, while a drag, a typed value and screen readers keep to darktable's 0 to 8
/// (`Slider::hard`).
#[test]
fn a_coefficient_past_its_slider_shows_as_itself_and_its_slider_keeps_to_0_to_8() {
    let name = "Red multiplier";
    let past = || {
        let mut state = untouched(&WhiteBalance);
        set(
            &mut state,
            "red",
            ControlValue::Number(10.815),
            Some(Mark::Kept),
        );
        let mut harness = panel(&WhiteBalance, state);
        harness.set_size(egui::vec2(400.0, 900.0));
        harness.state_mut().groups.insert("raw_multipliers", true);
        harness.run();
        harness
    };
    let mut harness = past();
    let node = harness.get_by_role_and_label(Role::Slider, name);
    let node = node.accesskit_node();
    assert_eq!(node.value().as_deref(), Some("10.815"));
    assert_eq!(
        (node.min_numeric_value(), node.max_numeric_value()),
        (Some(0.0), Some(8.0))
    );
    let red = |value| Change::Set {
        tool: "white_balance",
        control: "red",
        value: ControlValue::Number(value),
        done: true,
    };
    assert_eq!(drag_to(&mut harness, name, 1.0), ControlValue::Number(8.0));
    let mut harness = past();
    type_into(&mut harness, name, "12");
    assert_eq!(harness.state().changes.last(), Some(&red(8.0)));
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

#[test]
fn a_key_steps_colour_calibration_s_temperature_by_1_mired() {
    // darktable master's `dt_bauhaus_slider_set_step_reciprocal(g->temperature, 1e-6f)`:
    // from 5000 K, 1 / 5000 − 1e-6 is 5025.13 K, then 5025 rounded to the row's whole
    // kelvin; a step of 1 K would send 5001.
    let mut state = untouched(&ColourCalibration);
    let d = ColourCalibration
        .definition()
        .control("light")
        .unwrap()
        .parse("daylight")
        .unwrap();
    set(&mut state, "light", d, None);
    set(
        &mut state,
        "temperature",
        ControlValue::Number(5000.0),
        None,
    );
    let mut harness = panel(&ColourCalibration, state);
    harness.run();
    harness
        .get_by_role_and_label(Role::Slider, "Light temperature")
        .focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set {
            tool: "colour_calibration",
            control: "temperature",
            value: ControlValue::Number(5025.0),
            done: true,
        }]
    );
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

/// A choice row has the kept marker a slider row has (decision 42): Highlight
/// reconstruction's Method, kept once set, released by a click on its marker and kept
/// again by another, the marker following at once as the session will.
#[test]
fn a_choice_row_s_marker_releases_and_keeps_its_control() {
    let mut kept = untouched(&HighlightReconstruction);
    set(
        &mut kept,
        "method",
        ControlValue::Choice(0),
        Some(Mark::Kept),
    );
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
        tool: "highlight_reconstruction",
        control: "method",
        kept,
    };
    assert_eq!(harness.state().changes, [keep(false), keep(true)]);
    // Still the combo box it was, which a click on its marker never opens.
    harness.get_by_role_and_label(Role::ComboBox, "Method");
    assert!(harness.query_by_label("Clip highlights").is_none());
}

#[test]
fn switching_tabs_shows_the_other_tab_s_rows() {
    let mut harness = panel(&ColourCalibration, untouched(&ColourCalibration));
    harness.run();
    harness.get_by_role_and_label(Role::ComboBox, "Method");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Green")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Tab, "Mixer").click();
    harness.run();
    // Mixer is the second of the two tabs, after Adaptation.
    assert_eq!(
        harness.state().changes,
        [Change::Tab {
            tool: "colour_calibration",
            tab: 1
        }]
    );
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Method")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, "Green");
    // Back to Adaptation.
    harness
        .get_by_role_and_label(Role::Tab, "Adaptation")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::ComboBox, "Method");
}

#[test]
fn exposure_is_the_board_s_page_on_one_tab() {
    let mut state = untouched(&Exposure);
    on_photo(&Exposure, &mut state, &camera_photo());
    let mut harness = panel(&Exposure, state);
    harness.run();
    assert!(harness.query_by_role(Role::Tab).is_none());
    // The Picker group, last and closed at first, holds Target out of sight.
    harness.get_by_role_and_label(Role::Button, "Picker");
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Picker target")
            .is_none()
    );
    harness.state_mut().groups.insert("picker", true);
    harness.run();
    // Mode is a Manual | Automatic switch (decision 88), both live on a raw.
    harness.get_by_role_and_label(Role::RadioGroup, "Mode");
    for option in ["Manual", "Automatic"] {
        let node = harness.get_by_role_and_label(Role::RadioButton, option);
        assert!(!node.accesskit_node().is_disabled(), "{option}");
    }
    // The camera's rows, with their values on the photo, heard after their names
    // (decision 88).
    for name in [
        "Undo exposure compensation −⅔ EV",
        "Undo highlight protection +1.0 EV",
    ] {
        harness.get_by_role_and_label(Role::Switch, name);
    }
    for name in ["Exposure", "Black level correction"] {
        harness.get_by_role_and_label(Role::Slider, name);
    }
    // Target, a combo box in the Picker group, in place of the area exposure mapping, and
    // Lightness hidden while Middle grey, the default, is chosen (decision 88).
    let target = harness.get_by_role_and_label(Role::ComboBox, "Picker target");
    assert_eq!(
        target.accesskit_node().value().as_deref(),
        Some("Middle grey")
    );
    for gone in ["Area exposure mapping", "Area mode", "Target lightness"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone}");
    }
    // The camera's rows first, as darktable's stack has them, then Exposure, with Black
    // level correction and the Picker group after it.
    let top = |role, name| harness.get_by_role_and_label(role, name).rect().top();
    assert!(top(Role::Switch, "Undo highlight protection +1.0 EV") < top(Role::Slider, "Exposure"));
    assert!(top(Role::Slider, "Exposure") < top(Role::Slider, "Black level correction"));
    assert!(top(Role::Slider, "Black level correction") < top(Role::ComboBox, "Picker target"));
    // Automatic's rows, which manual hides, and Contrast and its pivot, which left
    // Exposure for Colour Balance (decision 2).
    for hidden in ["Meter at", "Place at", "Contrast", "Contrast pivot"] {
        assert!(harness.query_by_label(hidden).is_none(), "{hidden}");
    }
    assert!(
        harness
            .query_by_label_contains("Exposure applied")
            .is_none()
    );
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
    for name in ["Meter at", "Place at", "Black level correction"] {
        harness.get_by_role_and_label(Role::Slider, name);
    }
    // Manual's rows hidden, the computed value after Place at, darktable's
    // "computed EC: −1.23 EV" as Exposure applied.
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Exposure")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Label, "Exposure applied −1.23 EV");
    // None yet: the label alone.
    harness.state_mut().state.computed[0].value = None;
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Exposure applied");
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
    for name in ["Undo exposure compensation", "Undo highlight protection"] {
        assert!(harness.query_by_label_contains(name).is_none(), "{name}");
    }
    harness.get_by_role_and_label(Role::Slider, "Exposure");
    // One the photo gives something to do shows, with its value: here the bias alone.
    let mut image = testing::image();
    image.camera.as_mut().unwrap().exposure_bias = 4.0 / 3.0;
    on_photo(&Exposure, &mut harness.state_mut().state, &image);
    harness.run();
    harness.get_by_role_and_label(Role::Switch, "Undo exposure compensation +1⅓ EV");
    assert!(
        harness
            .query_by_label_contains("Undo highlight protection")
            .is_none()
    );
}

/// The value after a label is written in the language's numbers: Ukrainian's comma.
#[test]
fn a_label_s_value_is_written_in_the_language_s_numbers() {
    let words = Translator::new(apertrust_ui::i18n::Locale::Uk);
    let given_back = Exposure
        .label_value("undo_highlight_protection", &camera_photo())
        .unwrap();
    assert_eq!(
        label_value(&words, "exposure", "undo_highlight_protection", &given_back),
        "+1,0 EV"
    );
    let bias = Exposure
        .label_value("undo_exposure_compensation", &camera_photo())
        .unwrap();
    assert_eq!(
        label_value(&words, "exposure", "undo_exposure_compensation", &bias),
        "−⅔ EV"
    );
}

#[test]
fn a_control_that_cannot_change_the_photo_is_disabled() {
    let mut state = untouched(&Exposure);
    on_photo(&Exposure, &mut state, &camera_photo());
    for control in &mut state.controls {
        control.available = control.control != "undo_exposure_compensation";
    }
    let mut harness = panel(&Exposure, state);
    harness.run();
    let name = "Undo exposure compensation −⅔ EV";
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
            control: "undo_exposure_compensation",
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
        &Base::new(OPERATIONS, &testing::image()),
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
            option: "grainy".to_owned()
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
            option: "untouched".to_owned()
        }]
    );
}

/// The look's automatic entry's words, which no locale file holds, as the panel's
/// translator is given them: a message with a number.
const FOUND_ISO: &str = "tool-sample-preset-look-listed-iso = Found ISO { $iso }\n";

/// The look's two profiles, by the names Sample gives them.
const FINE: &str = "Fine (ISO 400)";

const COARSE: &str = "Coarse (ISO 3200)";

/// Sample's section with its controls holding `state`, on a photo of ISO 12800, which
/// lists the look's automatic entry and two profiles after its own options (decision 27),
/// its words in `locale` with the automatic entry's.
fn listing(state: ToolState, locale: Locale) -> Harness<'static, Panel> {
    let mut harness = panel(&Sample, state);
    let camera = harness.state_mut().image.camera.as_mut();
    camera.expect("a raw's").iso = 12800.0;
    apertrust_ui::testing::set_messages(&harness.ctx, locale, FOUND_ISO);
    harness.run();
    harness
}

/// The look's list, opened.
fn open_look(harness: &mut Harness<'static, Panel>) {
    harness.get_by_role_and_label(Role::ComboBox, LOOK).click();
    harness.run();
}

#[test]
fn a_preset_row_draws_its_listed_entries_after_its_own() {
    let mut harness = listing(untouched(&Sample), Locale::EnGb);
    open_look(&mut harness);
    let order = [UNTOUCHED, GRAINY, CAMERA, "Found ISO 12,800", FINE, COARSE];
    let tops: Vec<f32> = (order.iter())
        .map(|words| harness.get_by_label(words).rect().top())
        .collect();
    assert!(tops.is_sorted_by(|a, b| a < b), "{order:?} at {tops:?}");
    // Each listed entry can be chosen, the photo taking edits.
    assert!(!harness.get_by_label(FINE).accesskit_node().is_disabled());
}

/// The photo's listed entries come under the heading the session reports for them, the
/// camera's maker and model, after the row's own options: it is no option, and choosing
/// an entry under it sends the entry's id as ever.
#[test]
fn a_preset_row_draws_the_heading_over_its_listed_entries() {
    let mut harness = panel(&Sample, untouched(&Sample));
    let camera = harness.state_mut().image.camera.as_mut().expect("a raw's");
    camera.iso = 12800.0;
    camera.make = "Fujifilm".to_owned();
    camera.model = "X-T5".to_owned();
    apertrust_ui::testing::set_messages(&harness.ctx, Locale::EnGb, FOUND_ISO);
    harness.run();
    open_look(&mut harness);
    let heading = harness.get_by_label("Fujifilm X-T5");
    assert_eq!(heading.accesskit_node().role(), Role::Label);
    let own = harness.get_by_label(CAMERA).rect();
    let first = harness.get_by_label("Found ISO 12,800").rect();
    let heading = harness.get_by_label("Fujifilm X-T5").rect();
    assert!(own.bottom() <= heading.top() + 0.5);
    assert!(heading.bottom() <= first.top() + 0.5);
    // A click on it chooses nothing; an entry under it applies as ever.
    harness.get_by_label("Fujifilm X-T5").click();
    harness.run();
    assert!(harness.state().changes.is_empty());
    harness.get_by_label(COARSE).click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ApplyPreset {
            tool: "sample",
            preset: "look",
            option: "profile-1".to_owned()
        }]
    );
}

/// A photo that lists nothing has no heading either, whatever its camera.
#[test]
fn a_row_that_lists_nothing_draws_no_heading() {
    let mut harness = panel(&Sample, untouched(&Sample));
    let camera = harness.state_mut().image.camera.as_mut().expect("a raw's");
    camera.make = "Fujifilm".to_owned();
    camera.model = "X-T5".to_owned();
    harness.run();
    open_look(&mut harness);
    harness.get_by_label(GRAINY);
    assert!(harness.query_by_label("Fujifilm X-T5").is_none());
}

#[test]
fn a_message_label_takes_its_number_in_the_languages_format() {
    for (locale, words) in [
        (Locale::EnGb, "Found ISO 12,800"),
        (Locale::Uk, "Found ISO 12\u{a0}800"),
        (Locale::Pl, "Found ISO 12\u{a0}800"),
    ] {
        let mut harness = listing(untouched(&Sample), locale);
        open_look(&mut harness);
        assert!(harness.query_by_label(words).is_some(), "{locale:?}");
    }
}

#[test]
fn a_text_label_is_drawn_as_given() {
    let mut harness = listing(untouched(&Sample), Locale::Uk);
    open_look(&mut harness);
    harness.get_by_label(FINE);
    harness.get_by_label(COARSE);
}

#[test]
fn choosing_a_listed_entry_sends_apply_preset_with_its_id() {
    let mut harness = listing(untouched(&Sample), Locale::EnGb);
    open_look(&mut harness);
    harness.get_by_label(COARSE).click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ApplyPreset {
            tool: "sample",
            preset: "look",
            option: "profile-1".to_owned()
        }]
    );
    // Once the session reports the controls it wrote, the box shows the entry.
    harness.run();
    assert_eq!(look(&harness).as_deref(), Some(COARSE));
}

#[test]
fn values_matching_no_option_show_custom() {
    // Grain at 100 is what the automatic entry writes on this photo, the ISO over 100
    // held to the grain's range.
    let mut state = untouched(&Sample);
    set(
        &mut state,
        "grain",
        ControlValue::Number(100.0),
        Some(Mark::Kept),
    );
    let mut harness = listing(state, Locale::EnGb);
    assert_eq!(look(&harness).as_deref(), Some("Found ISO 12,800"));
    set(
        &mut harness.state_mut().state,
        "grain",
        ControlValue::Number(99.0),
        Some(Mark::Kept),
    );
    harness.run();
    assert_eq!(look(&harness).as_deref(), Some("Custom"));
    // Custom is what the box shows, never an entry of the list.
    open_look(&mut harness);
    harness.get_by_label(COARSE);
    assert!(harness.query_by_label("Custom").is_none());
}

/// White Balance's Light and its Pick an area…, by their words.
const WHITE_BALANCE_SETTINGS: &str = "Light";

const PICK_AN_AREA: &str = "Pick an area…";

const SPOT: PhotoModeRef = PhotoModeRef::Tool {
    tool: "white_balance",
    mode: "spot",
};

/// What choosing Pick an area… in White Balance's Light sends, with the picker
/// `on` and the pickers pressable unless `why` says why not, which its tooltip says.
fn pick_an_area(on: Option<PhotoModeRef>, why: Option<&'static str>) -> Vec<Change> {
    let mut harness = panel(&WhiteBalance, untouched(&WhiteBalance));
    harness.state_mut().on = on;
    harness.state_mut().why = why;
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, WHITE_BALANCE_SETTINGS)
        .click();
    harness.run();
    let option = harness.get_by_label(PICK_AN_AREA);
    assert_eq!(option.accesskit_node().is_disabled(), why.is_some());
    if why.is_some() {
        assert_eq!(option.accesskit_node().description().as_deref(), why);
    }
    option.click();
    harness.run();
    harness.state().changes.clone()
}

/// White Balance's Custom is offered and sent as any option is: the session
/// writes back the coefficients it remembers (decision 27).
#[test]
fn custom_is_offered_and_applied() {
    // The photo's defaults, as shot, so Custom is another option.
    let mut state = untouched(&WhiteBalance);
    for (control, value) in WhiteBalance
        .defaults(&testing::image(), &Base::new(OPERATIONS, &testing::image()))
        .iter()
    {
        set(&mut state, control, value.clone(), None);
    }
    let mut harness = panel(&WhiteBalance, state);
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, WHITE_BALANCE_SETTINGS)
        .click();
    harness.run();
    let option = harness.get_by_label("Custom");
    assert!(!option.accesskit_node().is_disabled());
    option.click();
    harness.run();
    assert!(
        harness.state().changes.contains(&Change::ApplyPreset {
            tool: "white_balance",
            preset: "light_presets",
            option: "custom".to_owned(),
        }),
        "{:?}",
        harness.state().changes
    );
}

/// Light's Pick an area… turns White Balance's picker on as an area, as darktable's
/// `_preset_tune_callback` presses its button (`temperature.c:1921-1924` at the commit
/// decision 27 names), never applying the option; again while the picker is on, nothing,
/// as darktable presses it only when it is not active; and it is disabled where the
/// pickers cannot be pressed, as on a photo open for viewing only.
#[test]
fn pick_an_area_turns_white_balance_s_picker_on() {
    let changes = pick_an_area(None, None);
    assert!(
        matches!(
            changes[..],
            [Change::PhotoMode {
                tool: "white_balance",
                picker: "spot",
                action: PickerAction::On { area: true },
                ..
            }]
        ),
        "{changes:?}"
    );
    assert_eq!(pick_an_area(Some(SPOT), None), []);
    assert_eq!(pick_an_area(None, Some("Open for viewing only")), []);
}

/// White Balance's Tint track is painted and runs the row's full width, as Temperature's
/// does: no letters at its ends take any of it.
#[test]
fn white_balance_s_tint_track_runs_as_wide_as_temperature_s() {
    let mut harness = panel(&WhiteBalance, untouched(&WhiteBalance));
    harness.set_size(egui::vec2(400.0, 700.0));
    harness.run();
    let tint = harness.get_by_role_and_label(Role::Slider, "Light tint");
    let temperature = harness.get_by_role_and_label(Role::Slider, "Light temperature");
    assert_eq!(tint.rect().x_range(), temperature.rect().x_range());
}

/// The tooltip of the widget `name`, the description its accessibility node carries.
fn tooltip_of(harness: &Harness<'static, Panel>, role: Role, name: &str) -> String {
    let node = harness.get_by_role_and_label(role, name);
    node.accesskit_node().description().unwrap_or_default()
}

/// Temperature's and Tint's tooltips end with the photo's own value, As shot, as the row
/// writes its value: "As shot: 5139 K", and the tint in the shown scale, signed.
#[test]
fn white_balance_s_temperature_and_tint_tooltips_end_with_the_as_shot_value() {
    let state = untouched(&WhiteBalance);
    let default = |id: &str| {
        let shown = state.views.iter().find(|c| c.coordinate == id);
        shown.unwrap().default
    };
    let (kelvin, tint) = (default("temperature"), default("tint"));
    let mut harness = panel(&WhiteBalance, state.clone());
    harness.set_size(egui::vec2(400.0, 700.0));
    harness.run();
    let name = "Light temperature";
    let tip = tooltip_of(&harness, Role::Slider, name);
    let want = format!("As shot: {} K", kelvin.round());
    assert!(tip.trim_end().ends_with(&want), "{tip:?} for {want:?}");
    let tip = tooltip_of(&harness, Role::Slider, "Light tint");
    let sign = if tint < 0.0 { "−" } else { "+" };
    let want = format!("As shot: {sign}{}", tint.abs().round());
    assert!(tip.trim_end().ends_with(&want), "{tip:?} for {want:?}");
}

/// Light says what it is for, with its option's tooltips, and the picker's promise, the
/// tooltip of its button and its cursor, says a pick makes the area neutral: each one
/// tooltip, in the tool's words.
#[test]
fn white_balance_s_light_tooltip_and_picker_promise_say_what_they_do() {
    let mut harness = panel(&WhiteBalance, untouched(&WhiteBalance));
    harness.set_size(egui::vec2(400.0, 700.0));
    harness.run();
    let tip = tooltip_of(&harness, Role::ComboBox, WHITE_BALANCE_SETTINGS);
    assert_eq!(
        tip,
        "The light the photo was taken in. Pick an area that should be neutral, or drag Temperature and Tint."
    );
    let words = Translator::new(apertrust_ui::i18n::Locale::EnGb);
    let promise = messages::picker(WhiteBalance.definition().tool.id, "spot")[2].clone();
    assert_eq!(
        words.text(&promise),
        "Make an area neutral: drag over something white or grey"
    );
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
    let values = values(state);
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
/// and bias's while the method is biased, in a window tall enough to show them all.
fn midtones(state: ToolState) -> Harness<'static, Panel> {
    let mut harness = shape(state);
    harness.set_size(egui::vec2(400.0, 400.0));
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

/// Twin's view `view` of the values `state` shows: the tool's own.
fn twin_viewed(state: &ToolState, view: &str) -> [f32; 2] {
    let values = values(state);
    let viewed = Twin.view(view, &values, &testing::image()).unwrap();
    [viewed[0], viewed[1]]
}

#[test]
fn a_coordinate_moves_another_view_of_the_same_controls_at_once() {
    // Twin's mix, u = x + 2y, stepped twice by a key: x and y are its inverse's, and
    // its own coordinates stay exactly as stepped, while the pair, a second view of x
    // and y as hue and chroma are of White Balance's light, shows its view of them.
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
fn curves_draws_a_curve_on_each_of_its_five_tabs_and_no_row_for_preserve_colours() {
    let mut harness = panel(&Curves, untouched(&Curves));
    harness.run();
    harness.get_by_role_and_label(Role::ListBox, "Curves, Luma");
    for (tab, name) in ["RGB", "Red", "Green", "Blue"].into_iter().enumerate() {
        let node = harness.get_by_role_and_label(Role::Tab, name);
        assert!(!node.accesskit_node().is_disabled(), "{name}");
        node.click();
        harness.run();
        assert_eq!(
            harness.state().changes.last(),
            Some(&Change::Tab {
                tool: "curves",
                tab: tab + 1
            })
        );
        harness.run();
        harness.get_by_role_and_label(Role::ListBox, &format!("Curves, {name}"));
    }
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Preserve colours in the Luma curve")
            .is_none()
    );
}

/// The dot on a tab is the tool's to say, from the values shown: Curves' on each tab
/// whose curve is off the straight line, the others' none.
#[test]
fn a_tab_whose_curve_is_bent_shows_its_dot() {
    let mut state = untouched(&Curves);
    let bent = ControlValue::Points(vec![[0.0, 0.0], [0.5, 0.7], [1.0, 1.0]]);
    set(&mut state, "green", bent, Some(Mark::Kept));
    let diagonal = ControlValue::Points(vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]);
    set(&mut state, "rgb", diagonal, Some(Mark::Kept));
    let mut harness = panel(&Curves, state);
    harness.run();
    for name in ["Luma", "RGB", "Red", "Green", "Blue"] {
        let tab = harness.get_by_role_and_label(Role::Tab, name);
        let said = tab
            .accesskit_node()
            .description()
            .map(|said| said.to_string());
        let expected = (name == "Green").then(|| "Set".to_owned());
        assert_eq!(said, expected, "{name}");
    }
}

#[test]
fn colour_balance_draws_its_two_tabs_and_tonal_ranges_under_both() {
    let tool: &'static dyn ProcessingTool = &ColourBalance;
    let mut harness = panel(tool, untouched(tool));
    // Tall enough for By tone open above the next group's header.
    harness.set_size(egui::vec2(400.0, 1000.0));
    harness.run();
    assert_eq!(harness.query_all_by_role(Role::Tab).count(), 2);
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Zones")
            .is_none()
    );
    for name in ["Master", "Colour grading"] {
        let tab = harness.get_by_role_and_label(Role::Tab, name);
        assert!(!tab.accesskit_node().is_disabled(), "{name}");
    }
    // Master first: Vibrance, Chroma, Saturation and Brightness. Fit white point, the wand
    // on Tonal ranges' header, is a picker's button this panel draws none of
    // (`tests/one_shot_pickers.rs` draws it).
    for name in ["Vibrance", "Chroma", "Saturation", "Brightness"] {
        harness.get_by_role_and_label(Role::Slider, name);
    }
    // By tone and Hue shift and contrast are closed at first, their rows out of sight.
    for group in ["By tone", "Hue shift and contrast"] {
        let node = harness.get_by_role_and_label(Role::Button, group);
        assert_eq!(node.accesskit_node().data().is_expanded(), Some(false));
    }
    for hidden in ["Chroma in shadows", "Hue shift", "Contrast"] {
        assert!(
            harness
                .query_by_role_and_label(Role::Slider, hidden)
                .is_none(),
            "{hidden} while its group is closed"
        );
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Global luminance")
            .is_none()
    );
    // By tone opens on its three plain groups, each Shadows, Mid-tones and Highlights.
    harness
        .get_by_role_and_label(Role::Button, "By tone")
        .click();
    harness.run();
    harness.run();
    for group in ["Chroma", "Saturation", "Brightness"] {
        // The group's own title, beside a Master slider of the same name.
        assert!(harness.query_all_by_label(group).count() >= 1, "{group}");
        for tone in ["Shadows", "Mid-tones", "Highlights"] {
            let name = format!("{group} in {}", tone.to_lowercase());
            harness.get_by_role_and_label(Role::Slider, &name);
        }
    }
    harness
        .get_by_role_and_label(Role::Button, "Hue shift and contrast")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, "Hue shift");
    harness.get_by_role_and_label(Role::Slider, "Contrast");

    // Colour grading: the four wheels as plain groups of three sliders, in tone order.
    harness
        .get_by_role_and_label(Role::Tab, "Colour grading")
        .click();
    harness.run();
    harness.run();
    for wheel in ["Global", "Shadows", "Mid-tones", "Highlights"] {
        harness.get_by_label(wheel);
        for row in ["luminance", "hue", "chroma"] {
            harness.get_by_role_and_label(Role::Slider, &format!("{wheel} {row}"));
        }
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Vibrance")
            .is_none()
    );

    // Tonal ranges, an options group last under both tabs, closed at first, its rows out of
    // sight; opened under Colour grading, it stays open and the same under Master.
    fn tonal<'h>(harness: &'h Harness<'_, Panel>) -> egui_kittest::Node<'h> {
        harness.get_by_role_and_label(Role::Button, "Tonal ranges, options")
    }
    assert_eq!(
        tonal(&harness).accesskit_node().data().is_expanded(),
        Some(false)
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Saturation formula")
            .is_none()
    );
    tonal(&harness).click();
    harness.run();
    harness.run();
    let check_rows = |harness: &Harness<'_, Panel>| {
        let formula = harness.get_by_role_and_label(Role::ComboBox, "Saturation formula");
        assert_eq!(formula.accesskit_node().value().as_deref(), Some("UCS 22"));
        for name in [
            "Shadows fall-off",
            "Mid-tones centre",
            "Highlights fall-off",
        ] {
            harness.get_by_role_and_label(Role::Slider, name);
        }
        // Each with its eye, drawn disabled while the tool is off.
        for eye in ["Show shadows", "Show mid-tones", "Show highlights"] {
            assert!(
                harness.get_by_label(eye).accesskit_node().is_disabled(),
                "{eye}"
            );
        }
        harness.get_by_role_and_label(Role::Slider, "White point");
        let pivot = harness.get_by_role_and_label(Role::Slider, "Contrast pivot");
        assert_eq!(pivot.accesskit_node().value().as_deref(), Some("18.45%"));
    };
    check_rows(&harness);
    harness.get_by_role_and_label(Role::Tab, "Master").click();
    harness.run();
    harness.run();
    check_rows(&harness);
    harness.get_by_role_and_label(Role::Slider, "Vibrance");
    let tool = "colour_balance";
    assert_eq!(
        harness.state().changes,
        [
            Change::Group {
                tool,
                group: "by_tone"
            },
            Change::Group {
                tool,
                group: "hue_shift_and_contrast"
            },
            Change::Tab { tool, tab: 1 },
            Change::Group {
                tool,
                group: "tonal_ranges"
            },
            Change::Tab { tool, tab: 0 },
        ]
    );
}

/// A mixer row's full name: "Red, from red" in the Red, Green and Blue groups,
/// "Colourfulness, red" in the others.
fn mixer_row(group: &str, input: &str) -> String {
    if ["Red", "Green", "Blue"].contains(&group) {
        format!("{group}, from {input}")
    } else {
        format!("{group}, {input}")
    }
}

#[test]
fn colour_calibration_draws_its_two_tabs_and_the_colour_checker_on_adaptation_only() {
    let mut harness = panel(&ColourCalibration, untouched(&ColourCalibration));
    harness.run();
    const CHECKER: &str = "Calibrate with a colour checker";
    // Two tabs, Adaptation first and open: darktable's CAT page at the definition's
    // defaults, daylight under CAT16: the method, the light, the temperature daylight
    // reads, gamut compression, clipping, the Picker group, closed, and the colour
    // checker last.
    assert_eq!(harness.state().panels.tab("colour_calibration"), 0);
    assert_eq!(harness.query_all_by_role(Role::Tab).count(), 2);
    harness.get_by_role_and_label(Role::Tab, "Adaptation");
    harness.get_by_role_and_label(Role::Tab, "Mixer");
    let adaptation = harness.get_by_role_and_label(Role::ComboBox, "Method");
    assert_eq!(
        adaptation.accesskit_node().value().as_deref(),
        Some("Best (CAT16)")
    );
    let light = harness.get_by_role_and_label(Role::ComboBox, "Light");
    assert_eq!(light.accesskit_node().value().as_deref(), Some("Daylight"));
    harness.get_by_role_and_label(Role::Slider, "Light temperature");
    for hidden in ["Light hue", "Light chroma"] {
        assert!(
            harness
                .query_by_role_and_label(Role::Slider, hidden)
                .is_none(),
            "{hidden} with daylight"
        );
    }
    harness.get_by_role_and_label(Role::Slider, "Gamut compression");
    harness.get_by_role_and_label(Role::Switch, "Clip out-of-range colours");
    let mapping = harness.get_by_role_and_label(Role::Button, "Picker");
    assert_eq!(mapping.accesskit_node().data().is_expanded(), Some(false));
    harness.get_by_role_and_label(Role::Button, CHECKER);
    // The Mixer tab: darktable's six mixer tabs as groups, in its order, closed at first,
    // the mixer's rows behind them and the Adaptation's out of sight.
    harness.get_by_role_and_label(Role::Tab, "Mixer").click();
    harness.run();
    harness.run();
    assert_eq!(harness.state().panels.tab("colour_calibration"), 1);
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Method")
            .is_none(),
        "the Adaptation tab's rows under Mixer"
    );
    let groups = [
        "Red",
        "Green",
        "Blue",
        "Colourfulness",
        "Brightness",
        "Black & white",
    ];
    for group in groups {
        let node = harness.get_by_role_and_label(Role::Button, group);
        assert_eq!(
            node.accesskit_node().data().is_expanded(),
            Some(false),
            "{group}"
        );
        for input in ["red", "green", "blue"] {
            let slider = mixer_row(group, input);
            assert!(
                harness
                    .query_by_role_and_label(Role::Slider, &slider)
                    .is_none(),
                "{slider} while {group} is closed"
            );
        }
    }
    // Each opens on its own rows, darktable's page: three inputs, then Balanced, and closes.
    for group in groups {
        harness.get_by_role_and_label(Role::Button, group).click();
        harness.run();
        harness.run();
        let node = harness.get_by_role_and_label(Role::Button, group);
        assert_eq!(
            node.accesskit_node().data().is_expanded(),
            Some(true),
            "{group}"
        );
        for input in ["red", "green", "blue"] {
            let slider = mixer_row(group, input);
            harness.get_by_role_and_label(Role::Slider, &slider);
        }
        harness.get_by_role_and_label(Role::Switch, &format!("{group}, balanced"));
        // Closed again, so the next one is where it was.
        harness.get_by_role_and_label(Role::Button, group).click();
        harness.run();
        harness.run();
    }
    // The colour checker is the Adaptation tab's alone.
    assert!(
        harness
            .query_by_role_and_label(Role::Button, CHECKER)
            .is_none(),
        "the colour checker under Mixer"
    );
    // Only a tab chosen and groups opened: no control was written.
    assert!(
        harness
            .state()
            .changes
            .iter()
            .all(|change| matches!(change, Change::Tab { .. } | Change::Group { .. })),
        "{:?}",
        harness.state().changes
    );
}

#[test]
fn primaries_draws_darktable_s_eight_sliders_in_order() {
    let tool: &'static dyn ProcessingTool = &Primaries;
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

/// Primaries' tracks are painted as darktable paints them (`_paint_hue_slider`,
/// `_paint_purity_slider`): each hue in the colours its primary turns through, the tint's
/// in red's, each purity from white to its primary at the hue set, so green's, with
/// Green hue at +90°, ends in another colour than blue's at 0°.
#[test]
fn primaries_paints_its_tracks_and_a_purity_follows_its_hue() {
    let tool: &'static dyn ProcessingTool = &Primaries;
    let mut state = untouched(tool);
    set(
        &mut state,
        "green_hue",
        ControlValue::Number(90.0),
        Some(Mark::Kept),
    );
    let mut harness = panel(tool, state);
    harness.set_size(egui::vec2(400.0, 640.0));
    harness.run();
    harness.snapshot("primaries-painted-tracks");

    // A purity's track is the same row's with another hue: the stops differ only past the
    // first, whose colour is white either way.
    let purity = apertrust_tools::Track::PrimaryPurity {
        primary: apertrust_tools::painted::Primary::Green,
        hue: "green_hue",
    };
    let range = (-99.0, 400.0);
    let at = |hue: f32| crate::tool_panel::track(purity, range, (-50.0, 50.0), |_| Some(hue));
    assert_ne!(at(0.0), at(90.0));
    assert_eq!(at(90.0), at(90.0));
}

/// AgX's per-colour tracks are fixed gradients of darktable's 20 stops, a soft range
/// showing the whole ramp over its span (`_paint_slider_gradient`), and no control moves
/// them.
#[test]
fn agx_paints_its_per_colour_tracks_whole_over_the_span_in_view() {
    use apertrust_tools::Track;
    use apertrust_tools::painted::Primary;
    let tracks = [
        Track::AgxPurity {
            primary: Primary::Green,
            attenuate: false,
        },
        Track::AgxHue {
            primary: Primary::Blue,
            reverse: true,
        },
    ];
    for painted in tracks {
        let hard = (0.0, 99.0);
        // The stops over the span in view, the soft range the track rests on.
        let over = |span: (f32, f32)| {
            let span = (f64::from(span.0), f64::from(span.1));
            let track =
                crate::tool_panel::track(painted, hard, (span.0 as f32, span.1 as f32), |_| {
                    Some(90.0)
                });
            track.stops(span, span)
        };
        let (whole, soft) = (over(hard), over((20.0, 80.0)));
        // The same colours at the same places, to the rounding of the rescale.
        assert_eq!(whole.len(), 20);
        assert_eq!(soft.len(), 20);
        for ((place, colour), (soft_place, soft_colour)) in whole.iter().zip(&soft) {
            assert!((place - soft_place).abs() < 1e-5);
            assert_eq!(colour, soft_colour);
        }
        let stops = whole;
        assert_eq!(stops[0].0, 0.0);
        assert_eq!(stops[19].0, 1.0);
    }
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
    assert_eq!(heard(&harness, "Size").as_deref(), Some("80.00%"));
    assert_eq!(heard(&harness, "Feather").as_deref(), Some("50.00%"));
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
        set(
            &mut state,
            "width_height_ratio",
            at.clone(),
            Some(Mark::Kept),
        );
        let mark = autoratio.then_some(Mark::Kept);
        set(
            &mut state,
            "automatic_ratio",
            ControlValue::Bool(autoratio),
            mark,
        );
        report_availability(&Vignetting, &mut state);
        state
    };
    let ratio = |harness: &Harness<'_, Panel>| {
        let row = harness.get_by_role_and_label(Role::Slider, RATIO);
        let shown = control(&harness.state().state, "width_height_ratio")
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
        tool: "vignetting",
        control: "automatic_ratio",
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
        let defaults = Demosaic.defaults(photo, &Base::new(OPERATIONS, photo));
        let shown = state
            .controls
            .iter_mut()
            .find(|c| c.control == "method")
            .unwrap();
        // The photo's method and options, as the session reports them.
        shown.value = defaults.get("method").unwrap().clone();
        shown.default = shown.value.clone();
        shown.options = Demosaic.options("method", photo);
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
        .find(|c| c.control == "method")
        .unwrap();
    let markesteijn = Demosaic.defaults(&x_trans, &Base::new(OPERATIONS, &x_trans));
    shown.value = markesteijn.get("method").unwrap().clone();
    shown.options = Demosaic.options("method", &bayer);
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

/// Output Colour Profile's page as darktable's `gui_init` draws it: Export profile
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

/// Input Colour Profile's page as darktable's `gui_init` draws it: Input profile,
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
        .position(|&p| p == "linear_rec709_rgb")
        .unwrap();
    let chosen = Change::Set {
        tool: "input_colour_profile",
        control: "input_profile",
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
        tool: "input_colour_profile",
        control: "gamut_clipping",
        value: ControlValue::Choice(2),
        done: true,
    };
    assert_eq!(harness.state().changes, [chosen, clipped]);
}

/// Input Colour Profile's page, then its Input profile list open, in the dark theme.
#[test]
fn input_colour_profile_in_the_dark_theme() {
    let mut results = egui_kittest::SnapshotResults::new();
    let state = untouched(&InputColourProfile);
    let mut harness = harness()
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
                registry(),
                &InputColourProfile,
                &state,
                Head {
                    open: true,
                    ..Head::default()
                },
                &Panels::default(),
                &groups,
                apertrust_ui::components::ShownAs::Sliders,
                true,
                None,
                &Pickers::NONE,
                &crate::readouts::Readouts::default(),
                apertrust_ui::components::Scale::Linear,
                &ImageContext::full(8, 8),
                None,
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

/// AgX's page (decision 141): on Tones, Fit to photo's picker and no button for Match
/// Exposure, White point and Black point live, and Look and Curve closed, Curve showing
/// Curve gamma only while Keep S-shape is off; on Colours, Colour adjustments drawn on
/// where darktable's disable adjustments is off, while it is on
/// the colours before the curve, Reverse all with Copy from before at its end,
/// which runs on the values shown and is disabled at once as Reverse all turns on, and
/// while Reverse all is off the restores after it.
#[test]
fn agx_draws_tones_and_colours_its_actions_disabled() {
    let mut harness = panel(&DynamicRange, untouched(&DynamicRange));
    harness.set_size(egui::vec2(400.0, 1600.0));
    harness.run();
    let tabs: Vec<String> = harness
        .get_all_by_role(Role::Tab)
        .map(|tab| tab.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(tabs, ["Tones", "Colours"]);
    let disabled = |harness: &Harness<'_, Panel>, role, label: &str| {
        harness
            .get_by_role_and_label(role, label)
            .accesskit_node()
            .is_disabled()
    };
    // Match Exposure has no button: it is run from the tool's ⋯.
    assert!(harness.query_by_label("Match Exposure").is_none());
    assert!(!disabled(&harness, Role::Slider, "White point"));
    assert!(!disabled(&harness, Role::Slider, "Black point"));
    for group in ["Look", "Curve"] {
        assert!(!disabled(&harness, Role::Button, group), "{group}");
    }
    assert!(harness.query_by_label("Curve gamma").is_none());

    // Opened by the shell, Curve shows its rows.
    harness.state_mut().groups.insert("agx_curve", true);
    harness.run();
    assert!(!disabled(&harness, Role::Slider, "Subject exposure"));
    assert!(!disabled(&harness, Role::Slider, "Fit margin"));
    assert!(harness.query_by_label("Curve gamma").is_some());
    set(
        &mut harness.state_mut().state,
        "agx_keep_s_shape",
        ControlValue::Bool(true),
        None,
    );
    harness.run();
    assert!(harness.query_by_label("Curve gamma").is_none());

    harness.state_mut().panels.apply(&Change::Tab {
        tool: "dynamic_range",
        tab: 1,
    });
    harness.run();
    assert!(!disabled(&harness, Role::ComboBox, "Colour style"));
    assert!(!disabled(&harness, Role::Button, "Copy from before"));
    assert!(harness.query_by_label("Red fade").is_some());
    assert!(harness.query_by_label("Red restore").is_some());
    harness
        .get_by_role_and_label(Role::Button, "Copy from before")
        .click();
    harness.run();
    let pressed = harness.state().changes.last();
    assert!(
        matches!(
            pressed,
            Some(Change::Action {
                tool: "dynamic_range",
                action: "agx_copy_from_before",
                ..
            })
        ),
        "{pressed:?}"
    );
    // Reverse all on: Copy from before is disabled at once, on the change pending.
    harness
        .get_by_role_and_label(Role::Switch, "Reverse all")
        .click();
    harness.run();
    assert!(harness.query_by_label("Red restore").is_none());
    assert!(disabled(&harness, Role::Button, "Copy from before"));
    let state = &harness.state().state;
    let shown = state
        .actions
        .iter()
        .find(|a| a.id == "agx_copy_from_before");
    assert_eq!(shown.map(|a| a.available), Some(false));
    // So is its registry action, as the mirror shows the change pending.
    let mirrored = crate::actions::tool_action_bits(std::slice::from_ref(state));
    let at = (crate::actions::tool_actions().iter())
        .position(|a| a.id.0 == "tool-dynamic_range-agx_copy_from_before")
        .unwrap();
    assert_eq!(mirrored & (1 << at), 0);
    // Colour adjustments is drawn on, its stored value off; a press stores it on, and the
    // rows it showed go, Base primaries staying.
    let switch = harness.get_by_role_and_label(Role::Switch, "Colour adjustments");
    assert_eq!(
        switch.accesskit_node().data().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    harness
        .get_by_role_and_label(Role::Switch, "Colour adjustments")
        .click();
    harness.run();
    let pressed = harness.state().changes.last();
    assert!(
        matches!(
            pressed,
            Some(Change::Set {
                tool: "dynamic_range",
                control: "agx_colour_adjustments",
                value: ControlValue::Bool(true),
                ..
            })
        ),
        "{pressed:?}"
    );
    for gone in ["Red fade", "Copy from before"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone}");
    }
    assert!(harness.query_by_label("Base primaries").is_some());
    assert!(harness.state().changes.iter().all(|change| matches!(
        change,
        Change::Tab { .. } | Change::Group { .. } | Change::Action { .. } | Change::Set { .. }
    )));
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
            let mut harness = harness()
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
                            panels: &crate::tool_panel::Panels::default(),
                            view: None,
                            tab: None,
                            more: None,
                            temperature_scale: Default::default(),
                            drawn: tool.definition().tool,
                            graph: &[],
                            beside: &[],
                            controls: Default::default(),
                            curve_at: Default::default(),
                            readouts: &crate::readouts::Readouts::default(),
                            scale: apertrust_ui::components::Scale::Linear,
                            image: &ImageContext::full(8, 8),
                            zone_at: Default::default(),
                        };
                        // Each slider under its control's id: two methods' pages, never
                        // drawn together, share labels, as AgX's and Sigmoid's Red fade.
                        ui.push_id(definition.tool.id, |ui| {
                            for slider in sliders(definition) {
                                let mut changes = Vec::new();
                                ui.push_id(slider.control, |ui| {
                                    slider_row(ui, &page, slider, &mut changes);
                                });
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

/// The bands' sliders, in the order of the page.
const BAND_ROWS: [&str; 9] = [
    "−8 EV, blacks",
    "−7 EV, deep shadows",
    "−6 EV, shadows",
    "−5 EV, light shadows",
    "−4 EV, mid-tones",
    "−3 EV, dark highlights",
    "−2 EV, highlights",
    "−1 EV, whites",
    "+0 EV, speculars",
];

/// Zone shift, and what shows with a filter, in the page's order.
const ZONES_ROWS: [&str; 5] = [
    "Zone shift",
    "Smoothing size",
    "Follow edges",
    "Smoothing passes",
    "Zone steps",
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

fn drawn(harness: &Harness<'_, Panel>, name: &str) -> bool {
    harness
        .query_by_role_and_label(Role::Slider, name)
        .is_some()
}

/// Opens the Tone Equalizer's Zones group, closed at first.
fn open_zones(harness: &mut Harness<'_, Panel>) {
    // Tall enough for the whole page with the group open.
    harness.set_size(egui::vec2(400.0, 900.0));
    harness.state_mut().groups.insert("zones", true);
    harness.run();
    harness.run();
}

#[test]
fn the_tone_equalizer_draws_one_page_the_bands_then_the_zones_group() {
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.run();
    // No tab: the bands as sliders, Curve smoothing after them, then Zones, closed, its
    // wand and eye on its header and its rows not drawn.
    assert!(harness.query_by_role(Role::Tab).is_none());
    let tones: Vec<&str> = BAND_ROWS.into_iter().chain(["Curve smoothing"]).collect();
    let tops_of_tones = tops(&harness, &tones);
    assert!(tops_of_tones.is_sorted(), "{tops_of_tones:?}");
    assert!(
        harness
            .query_by_role_and_label(Role::Group, GRAPH)
            .is_none()
    );
    let smoothing = tops_of_tones[tones.len() - 1];
    let zones = harness.get_by_role_and_label(Role::Button, "Zones, options");
    assert_eq!(zones.accesskit_node().data().is_expanded(), Some(false));
    let header = zones.rect();
    assert!(header.top() > smoothing);
    for name in ["Fit zones", "Show zones"] {
        let node = harness.get_by_label(name);
        assert!(node.rect().top() >= header.top() - 1.0, "{name}");
        assert!(node.rect().bottom() <= header.bottom() + 1.0, "{name}");
    }
    assert!(!drawn(&harness, "Zone shift"));
    open_zones(&mut harness);
    // Preserve details at Full, darktable's default: every row shows, in the page's order,
    // Zone spread after Zone shift and the two choices among the rest.
    let tops_of_zones = tops(&harness, &ZONES_ROWS);
    let spread = tops(&harness, &["Zone spread"])[0];
    assert!(tops_of_zones[0] < spread);
    assert!(tops_of_zones.is_sorted(), "{tops_of_zones:?}");
    let choice = |name: &str| {
        harness
            .get_by_role_and_label(Role::ComboBox, name)
            .rect()
            .top()
    };
    assert!(choice("Preserve details") > spread);
    assert!(choice("Preserve details") < tops_of_zones[1]);
    assert!(choice("Brightness from") > tops_of_zones[2]);
    assert!(choice("Brightness from") < tops_of_zones[3]);
    // The bands stay above the group, and darktable's mask display is on its header only.
    for name in tones {
        assert!(drawn(&harness, name), "{name} with Zones open");
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Switch, "Display exposure mask")
            .is_none()
    );
    // Fit zones and Show zones, on the group's header, drawn disabled: Fit zones until the
    // zones' reading comes, Show zones while the tool is off.
    let fit = harness.get_by_label("Fit zones");
    let show = harness.get_by_label("Show zones");
    for node in [&fit, &show] {
        assert!(node.accesskit_node().is_disabled());
        assert!(node.rect().top() < tops_of_zones[0]);
    }
    // Each value as darktable's slider shows it: with its unit, or a number alone.
    for (name, value) in [("Smoothing size", "5.00%"), ("Zone steps", "0.00 EV")] {
        let row = harness.get_by_role_and_label(Role::Slider, name);
        assert_eq!(
            row.accesskit_node().value().as_deref(),
            Some(value),
            "{name}"
        );
    }
    for (name, value) in [
        ("Brightness from", "RGB euclidean norm"),
        ("Preserve details", "Full"),
    ] {
        let row = harness.get_by_role_and_label(Role::ComboBox, name);
        assert_eq!(
            row.accesskit_node().value().as_deref(),
            Some(value),
            "{name}"
        );
    }
    assert_eq!(harness.state().changes, []);
}

#[test]
fn the_tone_equalizer_s_bands_show_as_a_graph_once_the_switch_says_so() {
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.run();
    let sliders = harness.get_by_role_and_label(Role::RadioButton, "Show as Sliders");
    assert!(!sliders.accesskit_node().is_disabled());
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .click();
    harness.run();
    harness.run();
    assert!(matches!(
        harness.state().changes.last(),
        Some(Change::ShowAs {
            tool: "tone_equalizer",
            shown: apertrust_ui::components::ShownAs::Graph
        })
    ));
    // The graph draws in place of the nine rows, Curve smoothing under it; its nodes are
    // sliders for screen readers, but only the rows have their Keep buttons.
    let graph = harness.get_by_role_and_label(Role::Group, GRAPH).rect();
    for name in BAND_ROWS {
        let keep = format!("Keep {name}");
        assert!(
            harness
                .query_by_role_and_label(Role::Button, &keep)
                .is_none(),
            "{name} under the graph"
        );
    }
    let smoothing = tops(&harness, &["Curve smoothing"])[0];
    assert!(graph.bottom() <= smoothing);
    // The switch comes back to the sliders.
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
        .click();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Group, GRAPH)
            .is_none()
    );
    let tops_of_bands = tops(&harness, &BAND_ROWS);
    assert!(tops_of_bands.is_sorted(), "{tops_of_bands:?}");
    // The page has no tab, so the switch is never disabled, with Zones open or not.
    open_zones(&mut harness);
    for view in ["Show as Sliders", "Show as Graph"] {
        let button = harness.get_by_role_and_label(Role::RadioButton, view);
        assert!(!button.accesskit_node().is_disabled(), "{view}");
    }
}

/// What `show_guiding_controls` shows of Zones' rows by Preserve details' option: Zone
/// shift always, the filter's rows with any filter, Zone spread with the Full ones.
const SHOWN_WITH: [(&str, &[&str]); 5] = [
    ("Off", &["Zone shift"]),
    ("Half", &HALF),
    ("Full", &FULL),
    ("Half, guided", &HALF),
    ("Full, guided", &FULL),
];

const HALF: [&str; 5] = [
    "Zone shift",
    "Smoothing size",
    "Follow edges",
    "Smoothing passes",
    "Zone steps",
];

const FULL: [&str; 6] = [
    "Zone shift",
    "Zone spread",
    "Smoothing size",
    "Follow edges",
    "Smoothing passes",
    "Zone steps",
];

#[test]
fn the_tone_equalizer_s_filter_rows_follow_preserve_details() {
    for (option, shown) in SHOWN_WITH {
        let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
        harness.run();
        open_zones(&mut harness);
        // Zone shift and the two choices are there whatever the filter.
        harness.get_by_role_and_label(Role::ComboBox, "Brightness from");
        harness
            .get_by_role_and_label(Role::ComboBox, "Preserve details")
            .click();
        harness.run();
        let node = harness.get_by_label(option);
        // The guided filters are listed but not ported, so drawn disabled and not chosen:
        // the rows stay as they are at Full.
        if node.accesskit_node().is_disabled() {
            assert!(option.ends_with("guided"), "{option}");
            continue;
        }
        node.click();
        harness.run();
        harness.run();
        for name in ZONES_ROWS.into_iter().chain(["Zone spread"]) {
            assert_eq!(
                drawn(&harness, name),
                shown.contains(&name),
                "{option}: {name}"
            );
        }
    }
}

#[test]
fn the_tone_equalizer_s_guided_filters_are_listed_and_refused() {
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.run();
    open_zones(&mut harness);
    harness
        .get_by_role_and_label(Role::ComboBox, "Preserve details")
        .click();
    harness.run();
    for option in ["Half, guided", "Full, guided"] {
        assert!(
            harness.get_by_label(option).accesskit_node().is_disabled(),
            "{option}"
        );
    }
    harness.get_by_label("Half").click();
    harness.run();
    harness.run();
    let sets: Vec<&Change> = harness
        .state()
        .changes
        .iter()
        .filter(|change| matches!(change, Change::Set { .. }))
        .collect();
    assert_eq!(
        sets,
        [&Change::Set {
            tool: "tone_equalizer",
            control: "preserve_details",
            value: ControlValue::Choice(1),
            done: true,
        }]
    );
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
        "black_level_correction",
        ControlValue::Number(0.01),
        Some(Mark::Kept),
    );
    on_photo(&Exposure, &mut black, &testing::image());
    let panels = [Panels::default(), Panels::default(), Panels::default()];

    let states = [kept.clone(), black, kept];
    let mut harness = harness()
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
                        registry(),
                        &Exposure,
                        state,
                        Head {
                            open,
                            ..Head::default()
                        },
                        panels,
                        &groups,
                        apertrust_ui::components::ShownAs::Sliders,
                        true,
                        None,
                        &Pickers::NONE,
                        &crate::readouts::Readouts::default(),
                        apertrust_ui::components::Scale::Linear,
                        &ImageContext::full(8, 8),
                        None,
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
/// Automatic, pasted, chosen and disabled with Manual live. The wand is disabled where
/// Automatic is chosen (decision 143).
fn photograph_automatic(which: Builtin, name: &str) {
    let mut raw = untouched(&Exposure);
    set(&mut raw, "mode", ControlValue::Choice(1), Some(Mark::Kept));
    raw.computed = vec![apertrust_engine::session::ComputedState {
        id: "computed_exposure",
        value: Some(0.514),
    }];
    let states = [raw, not_a_raw(0), not_a_raw(1)];
    let mut harness = harness()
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
                        registry(),
                        &Exposure,
                        state,
                        Head {
                            open: true,
                            unready: crate::auto_adjust::unready(
                                &Exposure,
                                &values(state),
                                &ImageContext::full(1, 1),
                                &[],
                                &[],
                            ),
                            ..Head::default()
                        },
                        &Panels::default(),
                        &|_: &str| false,
                        apertrust_ui::components::ShownAs::Sliders,
                        true,
                        None,
                        &Pickers::DRAWN,
                        &crate::readouts::Readouts::default(),
                        apertrust_ui::components::Scale::Linear,
                        &ImageContext::full(8, 8),
                        None,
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

/// The colours painted along slider `name`'s track, left to right: its band's top edge.
fn track_colours(harness: &Harness<'_, Panel>, name: &str) -> Vec<egui::Color32> {
    let row = harness.get_by_role_and_label(Role::Slider, name).rect();
    let band = (harness.output().shapes.iter())
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if row.contains_rect(mesh.calc_bounds()) => Some(mesh.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name}'s track is plain"));
    band.vertices.iter().step_by(2).map(|v| v.color).collect()
}

/// darktable's encoded sRGB `rgb` as the panel paints it.
fn painted(rgb: [f32; 3]) -> egui::Color32 {
    let [r, g, b] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    egui::Color32::from_rgb(r, g, b)
}

/// Colour Balance's wheels paint Luminance's greys over the parameters' whole ranges, as
/// darktable's do, the part over each soft range drawn: black to white over Shadows'
/// whole range and middle greys over Global's ±5 %. Every Chroma runs from white to its
/// wheel's full hue over its slider's span, Global's 0 to 1 % as Shadows' 0 to 50 %. A
/// change pending of the Hue recolours its Chroma's track at once, as darktable's
/// `gui_changed` repaints it, and no other wheel's.
#[test]
fn colour_balance_paints_its_wheels_tracks_each_chroma_in_its_wheel_s_hue() {
    use apertrust_color::colour_balance::{TRACK_STOPS, chroma_track};
    let tool: &'static dyn ProcessingTool = &ColourBalance;
    let mut harness = panel(tool, untouched(tool));
    harness.state_mut().panels.apply(&Change::Tab {
        tool: "colour_balance",
        tab: 1,
    });
    harness.set_size(egui::vec2(400.0, 1000.0));
    harness.run();
    let ends = |harness: &Harness<'_, Panel>, name: &str| {
        let colours = track_colours(harness, name);
        (colours[0], *colours.last().unwrap())
    };
    let grey = |v: u8| egui::Color32::from_rgb(v, v, v);
    assert_eq!(ends(&harness, "Shadows luminance"), (grey(0), grey(255)));
    // −5 % to +5 % of −100 % to 100 %: from 0.475 to 0.525.
    assert_eq!(ends(&harness, "Global luminance"), (grey(121), grey(134)));
    // Each chroma, every hue at its default 0°, from white to the full hue over its span.
    let shadows = |hue| {
        let stops = chroma_track(hue);
        (painted(stops[0]), painted(stops[TRACK_STOPS - 1]))
    };
    for name in [
        "Global chroma",
        "Shadows chroma",
        "Mid-tones chroma",
        "Highlights chroma",
    ] {
        assert_eq!(ends(&harness, name), shadows(0.0), "{name}");
    }
    let red = ends(&harness, "Shadows chroma");
    assert_eq!(red, shadows(0.0));
    assert!(red.1.r() > red.1.g() && red.1.r() > red.1.b(), "{red:?}");
    let highlights = track_colours(&harness, "Highlights chroma");

    Pending::Control {
        tool: "colour_balance",
        control: "shadows_hue",
        value: ControlValue::Number(240.0),
    }
    .show(tool, &mut harness.state_mut().state, &testing::image());
    harness.run();
    let blue = ends(&harness, "Shadows chroma");
    assert_eq!(blue, shadows(240.0));
    assert!(
        blue.1.b() > blue.1.r() && blue.1.b() > blue.1.g(),
        "{blue:?}"
    );
    assert_eq!(track_colours(&harness, "Highlights chroma"), highlights);
}

/// Colour Balance's four Hue rows paint darktable's hue track (`paint_hue_sliders`), its 20
/// stops evenly over 0° to 360°, not an even sRGB hue circle: each stop is `hue_track`'s,
/// its ends the one red, and all four rows paint the same.
#[test]
fn colour_balance_paints_its_hue_rows_on_darktable_s_hue_track() {
    use apertrust_color::colour_balance::{TRACK_STOPS, hue_track};
    use apertrust_tools::Track;
    let want = hue_track();
    let stops = crate::tool_panel::track(Track::YrgHue, (0.0, 360.0), (0.0, 360.0), |_| None)
        .stops((0.0, 360.0), (0.0, 360.0));
    assert_eq!(stops.len(), TRACK_STOPS);
    for (i, ((at, colour), want)) in stops.into_iter().zip(want).enumerate() {
        assert!(
            (at - i as f32 / (TRACK_STOPS - 1) as f32).abs() < 1e-6,
            "{i}: {at}"
        );
        assert_eq!(colour, painted(want), "stop {i}");
    }
    let tool: &'static dyn ProcessingTool = &ColourBalance;
    let mut harness = panel(tool, untouched(tool));
    harness.state_mut().panels.apply(&Change::Tab {
        tool: "colour_balance",
        tab: 1,
    });
    harness.set_size(egui::vec2(400.0, 1000.0));
    harness.run();
    for name in [
        "Global hue",
        "Shadows hue",
        "Mid-tones hue",
        "Highlights hue",
    ] {
        let colours = track_colours(&harness, name);
        assert_eq!(colours[0], painted(want[0]), "{name}");
        assert_eq!(
            *colours.last().unwrap(),
            painted(want[TRACK_STOPS - 1]),
            "{name}"
        );
    }
}

/// Colour Calibration's Hue row, shown while Light is Custom, paints darktable's track of
/// the illuminant's hue (`_update_xy_color`), its 20 stops evenly over 0° to 360°, not an
/// even sRGB hue circle: each stop is `painted::stops`', and the row shows its first,
/// middle and last.
#[test]
fn colour_calibration_paints_its_hue_row_on_darktable_s_illuminant_track() {
    use apertrust_tools::Track;
    use apertrust_tools::painted::{STOPS as TRACK_STOPS, stops as painted_stops};
    let want = painted_stops(Track::IlluminantHue, (0.0, 360.0), 0.0).unwrap();
    let stops =
        crate::tool_panel::track(Track::IlluminantHue, (0.0, 360.0), (0.0, 360.0), |_| None)
            .stops((0.0, 360.0), (0.0, 360.0));
    assert_eq!(stops.len(), TRACK_STOPS);
    for (i, ((at, colour), want)) in stops.into_iter().zip(want).enumerate() {
        assert!(
            (at - i as f32 / (TRACK_STOPS - 1) as f32).abs() < 1e-6,
            "{i}: {at}"
        );
        assert_eq!(colour, painted(want), "stop {i}");
    }
    let mut state = untouched(&ColourCalibration);
    let custom = (ColourCalibration.definition().control("light").unwrap())
        .parse("custom")
        .unwrap();
    set(&mut state, "light", custom, None);
    let mut harness = panel(&ColourCalibration, state);
    harness.set_size(egui::vec2(400.0, 1000.0));
    harness.run();
    let colours = track_colours(&harness, "Light hue");
    assert_eq!(colours[0], painted(want[0]));
    assert_eq!(*colours.last().unwrap(), painted(want[TRACK_STOPS - 1]));
    assert!(colours.contains(&painted(want[TRACK_STOPS / 2])));
}

/// A value past a soft range widens the track and the colours follow: Colour Balance's
/// Global Luminance, typed to 50 %, runs on from darktable's grey at +5 % to the grey of
/// 50 % at its end, and Global Chroma, typed to 100 %, shows the wheel's full hue there, its
/// ramp from white held over the first 1 % of the track's 100 %.
#[test]
fn a_value_past_the_soft_range_widens_the_painted_track_to_the_colour_of_its_end() {
    use apertrust_color::colour_balance::{TRACK_STOPS, chroma_track};
    let tool: &'static dyn ProcessingTool = &ColourBalance;
    let mut harness = panel(tool, untouched(tool));
    harness.state_mut().panels.apply(&Change::Tab {
        tool: "colour_balance",
        tab: 1,
    });
    harness.set_size(egui::vec2(400.0, 1000.0));
    harness.run();
    for (control, value) in [("global_luminance", 50.0), ("global_chroma", 100.0)] {
        Pending::Control {
            tool: "colour_balance",
            control,
            value: ControlValue::Number(value),
        }
        .show(tool, &mut harness.state_mut().state, &testing::image());
    }
    harness.run();
    harness.run();
    let ends = |name: &str| {
        let colours = track_colours(&harness, name);
        (colours[0], *colours.last().unwrap())
    };
    // −5 % to 50 % of −100 % to 100 %: from 0.475 to 0.75.
    let (first, last) = ends("Global luminance");
    assert_eq!(first, egui::Color32::from_rgb(121, 121, 121));
    assert!(
        last.r().abs_diff(191) <= 1 && last.r() == last.g(),
        "{last:?}"
    );
    let hue = painted(chroma_track(0.0)[TRACK_STOPS - 1]);
    let white = painted(chroma_track(0.0)[0]);
    assert_eq!(ends("Global chroma"), (white, hue));
    // The ramp is white to the full hue over 1 % of the 100 %: all its stops are in the
    // first of the track, and the full hue is held from the last of them to the end.
    let chroma = track_colours(&harness, "Global chroma");
    let n = chroma.len();
    assert_eq!((chroma[0], chroma[n - 2], chroma[n - 1]), (white, hue, hue));
    assert_ne!(chroma[1], hue);
}

/// Each painted track kind, at rest and widened: at rest the colours are what the soft
/// span shows of the track's stops, and widened to a span past it the far end shows the
/// colour of its value, or, where the track is a fixed gradient or a ramp over the soft
/// range, holds the colour of its last stop.
#[test]
fn every_painted_track_kind_shows_the_colour_of_a_widened_span_s_end() {
    use apertrust_color::colour_balance::{TRACK_STOPS, chroma_track};
    use apertrust_tools::Track;
    use apertrust_tools::painted::Primary;
    let grey =
        |lightness: f32| painted(apertrust_tools::pick::Patch::of_lch([lightness, 0.0, 0.0]).srgb);
    let stops = |painted: apertrust_ui::components::Track, rest: (f64, f64), shown: (f64, f64)| {
        let stops = painted.stops(rest, shown);
        assert!(!stops.is_empty(), "plain");
        assert_eq!((stops[0].0, stops[stops.len() - 1].0), (0.0, 1.0));
        (stops[0].1, stops[stops.len() - 1].1)
    };
    let track = |kind, range, soft| crate::tool_panel::track(kind, range, soft, |_| Some(0.0));
    // The lightness ramp: its range 0 to 100, its soft range 20 to 80.
    let (range, soft) = ((0.0, 100.0), (20.0, 80.0));
    let lightness = || track(Track::Lightness, range, soft);
    let at_rest = stops(lightness(), (20.0, 80.0), (20.0, 80.0));
    assert!(at_rest.0.r().abs_diff(grey(20.0).r()) <= 1, "{at_rest:?}");
    assert!(at_rest.1.r().abs_diff(grey(80.0).r()) <= 1, "{at_rest:?}");
    let widened = stops(lightness(), (20.0, 80.0), (0.0, 100.0));
    assert_eq!(widened, (grey(0.0), grey(100.0)));
    // The luminance ramp, −1 to 1 in darktable's greys, soft −5 % to 5 %.
    let luminance = || track(Track::Luminance, (-1.0, 1.0), (-0.05, 0.05));
    assert_eq!(
        stops(luminance(), (-0.05, 0.05), (-1.0, 1.0)),
        (painted([0.0; 3]), painted([1.0; 3]))
    );
    // The chroma ramp, white at 0 and the wheel's full hue at its soft range's end, held
    // past it.
    let hue = painted(chroma_track(0.0)[TRACK_STOPS - 1]);
    let chroma = || track(Track::Chroma { hue: "h" }, (0.0, 100.0), (0.0, 1.0));
    assert_eq!(stops(chroma(), (0.0, 1.0), (0.0, 1.0)).1, hue);
    assert_eq!(stops(chroma(), (0.0, 1.0), (0.0, 100.0)).1, hue);
    // A purity: near white over the first of its range, and past it the colour of the
    // value at the widened end, the primary's.
    let purity = Track::PrimaryPurity {
        primary: Primary::Green,
        hue: "hue",
    };
    let (range, soft) = ((-99.0, 400.0), (-99.0, -60.0));
    let at = |shown: (f64, f64)| stops(track(purity, range, soft), (-99.0, -60.0), shown);
    let (rest, widened) = (at((-99.0, -60.0)), at((-99.0, 400.0)));
    let green = apertrust_tools::painted::stops(purity, range, 0.0).unwrap()[19];
    assert_eq!(rest.0, widened.0);
    assert_ne!(rest.1, widened.1);
    assert_eq!(widened.1, painted(green));
    // A fixed gradient keeps its stops where their values sit and holds its end colour.
    let tint = || track(Track::Tint, (-1.0, 1.0), (-1.0, 1.0));
    let (at_rest, widened) = (
        tint().stops((-1.0, 1.0), (-1.0, 1.0)),
        tint().stops((-1.0, 1.0), (-1.0, 3.0)),
    );
    assert_eq!(at_rest.len(), 3);
    assert_eq!(widened.len(), 4, "{widened:?}");
    assert_eq!(widened[3], (1.0, at_rest[2].1));
    assert_eq!(widened[1].1, at_rest[1].1, "neutral stays where 0 is");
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

/// Shadow roll-off's warning shows at once on a change pending that makes the curve fall
/// back, its message darktable's under the page's names, heard as the slider's
/// description, and Highlight roll-off's value stays where it was drawn without it; the
/// Tones tab with the shadows' warning on, in each theme.
#[test]
fn shadow_roll_off_s_warning_follows_a_pending_change() {
    let mut harness = panel(&DynamicRange, untouched(&DynamicRange));
    harness.set_size(egui::vec2(400.0, 700.0));
    harness.run();
    let slider = harness.get_by_role_and_label(Role::Slider, "Shadow roll-off");
    let promise = slider.accesskit_node().description().unwrap_or_default();
    assert!(promise.starts_with("How the shadows ease"), "{promise}");
    let (toe, shoulder) = (value_x(&harness, "1.50"), value_x(&harness, "3.30"));
    let state = &mut harness.state_mut().state;
    Pending::Control {
        tool: "dynamic_range",
        control: "agx_black_point",
        value: ControlValue::Number(-2.0),
    }
    .show(&DynamicRange, state, &testing::image());
    let warned = |id| state.warnings.iter().any(|w| w.id == id && w.on);
    assert!(warned("agx_shadow_roll_off") && !warned("agx_highlight_roll_off"));
    harness.run();
    let slider = harness.get_by_role_and_label(Role::Slider, "Shadow roll-off");
    let message = slider.accesskit_node().description().unwrap_or_default();
    assert!(
        message.starts_with("Shadow roll-off cannot be applied"),
        "{message}"
    );
    assert_eq!(value_x(&harness, "1.50"), toe);
    assert_eq!(value_x(&harness, "3.30"), shoulder);

    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = toned(which);
        Pending::Control {
            tool: "dynamic_range",
            control: "agx_black_point",
            value: ControlValue::Number(-2.0),
        }
        .show(
            &DynamicRange,
            &mut harness.state_mut().state,
            &testing::image(),
        );
        harness.run();
        harness.snapshot(format!("agx-tones-line-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// Rotate and Perspective's section twice, as the Tools panel at its narrowest draws it:
/// Manual perspective closed on the generic model, then open on the specific one, in
/// `which` and `locale`.
fn photograph_perspective(which: Builtin, locale: apertrust_ui::Locale, name: &str) {
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    let states = [perspective(false), perspective(true)];
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 560.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, locale);
        })
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, state) in states.iter().enumerate() {
                let open = i == 1;
                let groups = |_: &str| open;
                ui.push_id(i, |ui| {
                    section(
                        ui,
                        registry(),
                        &RotateAndPerspective,
                        state,
                        Head {
                            open: true,
                            ..Head::default()
                        },
                        &Panels::default(),
                        &groups,
                        apertrust_ui::components::ShownAs::Sliders,
                        true,
                        None,
                        &Pickers::NONE,
                        &crate::readouts::Readouts::default(),
                        apertrust_ui::components::Scale::Linear,
                        &ImageContext::full(8, 8),
                        None,
                    )
                });
            }
        });
    harness.run();
    harness.snapshot(name);
}

#[test]
fn rotate_and_perspective_in_the_dark_theme() {
    photograph_perspective(
        Builtin::Dark,
        apertrust_ui::Locale::EnGb,
        "rotate-and-perspective-dark",
    );
}

#[test]
fn rotate_and_perspective_in_the_light_theme() {
    photograph_perspective(
        Builtin::Light,
        apertrust_ui::Locale::EnGb,
        "rotate-and-perspective-light",
    );
}

#[test]
fn rotate_and_perspective_in_the_pseudo_locale() {
    photograph_perspective(
        Builtin::Dark,
        apertrust_ui::Locale::Pseudo,
        "rotate-and-perspective-pseudo",
    );
}

/// Crop at 3:2, 10 % from each edge of a 6000 × 4000 photo, its page in `which`, at rest
/// or with Margins `open`: the Aspect list with the frame's way up at its end, Size on one
/// line, Show guides, then the Margins group, its four sliders when open.
fn photograph_crop(
    results: &mut egui_kittest::SnapshotResults,
    which: Builtin,
    open: bool,
    name: &str,
) {
    use apertrust_tools::processing::crop::Crop;
    let state = crate::testing::tool_panel::crop(&[
        ("aspect_first_term", 3.0),
        ("aspect_second_term", 2.0),
        ("left", 10.0),
        ("right", 10.0),
        ("top", 10.0),
        ("bottom", 10.0),
    ]);
    let height = if open { 260.0 } else { 160.0 };
    let mut harness = harness()
        .with_size(egui::vec2(320.0, height))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            let groups = |group: &str| open && group == "margins";
            section(
                ui,
                registry(),
                &Crop,
                &state,
                Head {
                    open: true,
                    ..Head::default()
                },
                &Panels::default(),
                &groups,
                apertrust_ui::components::ShownAs::Sliders,
                true,
                None,
                &Pickers::NONE,
                &crate::readouts::Readouts::default(),
                apertrust_ui::components::Scale::Linear,
                &ImageContext::full(8, 8),
                None,
            );
        });
    harness.run();
    harness.snapshot(name);
    results.extend_harness(&mut harness);
}

#[test]
fn crop_in_each_theme_at_rest_and_with_margins_open() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        photograph_crop(&mut results, which, false, &format!("crop-{theme}"));
        photograph_crop(&mut results, which, true, &format!("crop-margins-{theme}"));
    }
}

/// Rotate and Perspective's page in its own order: Rotation, Automatic cropping, the
/// Structure line, then Manual perspective, closed at first, its lens model's rows only
/// for the specific model. The Structure line's Vertical, Horizontal, Rectangle and Auto
/// are drawn disabled, each saying why, and a press on one sends nothing; Freehand rotation's
/// button, at Rotation's end, is built (decision 124): it turns Freehand rotation on, lit while
/// that is on, pressed again turning it off, and disabled while the photo takes no
/// gestures, saying why.
#[test]
fn rotate_and_perspective_draws_freehand_rotation_built_and_its_structure_line_disabled() {
    use apertrust_engine::session::PickKeys;
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    use apertrust_ui::components::PickerAction;
    let mut harness = panel(&RotateAndPerspective, perspective(false));
    harness.set_size(egui::vec2(400.0, 420.0));
    harness.run();
    let top = |harness: &Harness<'_, _>, role: Role, name: &str| {
        harness.get_by_role_and_label(role, name).rect().top()
    };
    let rotation = top(&harness, Role::Slider, "Rotation");
    let cropping = top(&harness, Role::ComboBox, "Automatic cropping");
    let vertical = top(&harness, Role::Button, "Vertical");
    assert!(rotation < cropping && cropping < vertical);
    // Closed at first: no lens shift shows.
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Lens shift (vertical)")
            .is_none()
    );
    for name in ["Vertical", "Horizontal", "Rectangle", "Auto"] {
        let item = harness.get_by_role_and_label(Role::Button, name);
        assert!(item.accesskit_node().is_disabled(), "{name}");
        let says = item.accesskit_node().description().unwrap_or_default();
        assert!(
            says.ends_with("Coming in a later version."),
            "{name}: {says}"
        );
        harness.get_by_role_and_label(Role::Button, name).click();
        harness.run();
    }
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
    // Freehand rotation: on, then, lit while on, off.
    let freehand_rotation = PhotoModeRef::Tool {
        tool: "rotate_and_perspective",
        mode: "freehand_rotation",
    };
    let lit = |harness: &Harness<'_, _>| {
        let button = harness.get_by_role_and_label(Role::Button, "Freehand rotation");
        let node = button.accesskit_node();
        assert!(!node.is_disabled());
        node.toggled() == Some(egui::accesskit::Toggled::True)
    };
    let pressed = |harness: &mut Harness<'_, Panel>| {
        harness.state_mut().changes.clear();
        harness
            .get_by_role_and_label(Role::Button, "Freehand rotation")
            .click();
        harness.run();
        harness.state().changes.clone()
    };
    let change = |action| Change::PhotoMode {
        tool: "rotate_and_perspective",
        picker: "freehand_rotation",
        action,
        keys: PickKeys::default(),
    };
    assert!(!lit(&harness));
    let on = change(PickerAction::On { area: false });
    assert_eq!(pressed(&mut harness), [on]);
    harness.state_mut().on = Some(freehand_rotation);
    harness.run();
    assert!(lit(&harness));
    assert_eq!(pressed(&mut harness), [change(PickerAction::Off)]);
    harness.state_mut().on = None;
    harness.state_mut().why = Some("Opening a…");
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, "Freehand rotation");
    assert!(button.accesskit_node().is_disabled());
    let says = button.accesskit_node().description().unwrap_or_default();
    assert_eq!(says, "Opening a…");
    harness.state_mut().why = None;
    harness.state_mut().changes.clear();
    // Opened on the specific model, the group shows every row in order.
    harness
        .get_by_role_and_label(Role::Button, "Manual perspective")
        .click();
    harness.run();
    harness.state_mut().state = perspective(true);
    harness.set_size(egui::vec2(400.0, 700.0));
    harness.run();
    let tops: Vec<f32> = [
        "Lens shift (vertical)",
        "Lens shift (horizontal)",
        "Shear",
        "Focal length",
        "Crop factor",
        "Aspect adjust",
    ]
    .iter()
    .map(|name| top(&harness, Role::Slider, name))
    .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    let model = top(&harness, Role::ComboBox, "Lens model");
    assert!(tops[2] < model && model < tops[3]);
}

/// Rotate and Perspective's lens shifts read each other's labels while the session reports
/// the photo turned a quarter after the tool, as darktable's `isflipped` swaps them; the
/// controls they set stay theirs.
#[test]
fn rotate_and_perspective_s_lens_shifts_swap_their_labels_on_a_turned_photo() {
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    let labels = |turned: bool| {
        let mut state = perspective(false);
        state.turned = turned;
        let mut harness = panel(&RotateAndPerspective, state);
        harness.set_size(egui::vec2(400.0, 600.0));
        harness
            .state_mut()
            .groups
            .insert("manual_perspective", true);
        harness.run();
        let mut shifts: Vec<(f32, String)> = harness
            .get_all_by_role(Role::Slider)
            .filter_map(|node| {
                let label = node.accesskit_node().label()?;
                label
                    .starts_with("Lens shift")
                    .then(|| (node.rect().top(), label))
            })
            .collect();
        shifts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let shifts: Vec<String> = shifts.into_iter().map(|(_, label)| label).collect();
        harness
            .get_by_role_and_label(Role::Slider, &shifts[0])
            .focus();
        harness.run();
        harness.key_press(Key::ArrowRight);
        harness.run();
        let moved = harness
            .state()
            .changes
            .iter()
            .find_map(|change| match change {
                Change::Set { control, .. } => Some(*control),
                _ => None,
            });
        (shifts, moved)
    };
    assert_eq!(
        labels(false),
        (
            vec![
                "Lens shift (vertical)".to_owned(),
                "Lens shift (horizontal)".to_owned()
            ],
            Some("lens_shift_vertical")
        )
    );
    assert_eq!(
        labels(true),
        (
            vec![
                "Lens shift (horizontal)".to_owned(),
                "Lens shift (vertical)".to_owned()
            ],
            Some("lens_shift_vertical")
        )
    );
}
