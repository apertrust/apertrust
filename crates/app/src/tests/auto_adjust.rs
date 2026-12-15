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

//! Exposure's and Tone mapping's wands through the app's frame (decision 120; decision 143,
//! `docs/gui.md`, A section's header): the auto adjust, a picker read once over its default
//! area, sent as `Command::AutoAdjust`, and drawn disabled with why where it cannot run;
//! and the Toolbar's list, which checks one of White balance and Colour calibration at
//! most and runs Tone mapping after Exposure.

use std::sync::Arc;

use apertrust_engine::session::{AutoAdjustTool, Move, StepId};

use super::*;

const EXPOSURE: &str = "exposure";

const TONE_MAPPING: &str = "tone_mapping";

/// Exposure's and Tone mapping's wands, by their names.
const WAND: &str = "Auto adjust Exposure";
const TONE_MAPPING_WAND: &str = "Auto adjust Tone mapping";

/// The bench with the photo open and live, its values as `edit` leaves them, `tool` shown,
/// what the app sent so far looked at.
fn revealed(tool: &'static str, edit: impl FnOnce(&mut Values)) -> Harness<'static, Bench> {
    revealed_with(tool, edit, &Settings::default())
}

/// [`revealed`] with the shell as `settings` leave it.
fn revealed_with(
    tool: &'static str,
    edit: impl FnOnce(&mut Values),
    settings: &Settings,
) -> Harness<'static, Bench> {
    let mut harness = bench_with(OperatingSystem::Nix, settings);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let mut values = photo_values(0.0, harness.state().record.count());
    edit(&mut values);
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(tool, &ctx);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// `tool`'s control `id` set to `value` in `values`, the tool edited.
fn set_in(values: &mut Values, tool: &str, id: &str, value: ControlValue) {
    let state = (values.tools.iter_mut()).find(|state| state.tool == tool);
    let state = state.unwrap_or_else(|| panic!("{tool}'s values"));
    let control = (state.controls.iter_mut()).find(|control| control.control == id);
    control.unwrap_or_else(|| panic!("{tool}.{id}")).value = value;
    state.edited = true;
}

/// The bench with Exposure shown, in automatic mode where `automatic`.
fn wand_bench(automatic: bool) -> Harness<'static, Bench> {
    revealed(EXPOSURE, |values| {
        if automatic {
            set_in(values, EXPOSURE, "mode", ControlValue::Choice(1));
        }
    })
}

/// The wand's tooltip, and whether it is enabled.
fn wand(harness: &Harness<'_, Bench>) -> (String, bool) {
    wand_named(harness, WAND)
}

/// The wand called `name`: its tooltip, and whether it is enabled.
fn wand_named(harness: &Harness<'_, Bench>, name: &str) -> (String, bool) {
    let wand = harness.get_by_role_and_label(Role::Button, name);
    let node = wand.accesskit_node();
    let tip = node.description().unwrap_or_default().to_owned();
    (tip, !node.is_disabled())
}

/// The auto adjusts the app sent.
fn auto_adjusts(harness: &mut Harness<'_, Bench>) -> Vec<Vec<AutoAdjustTool>> {
    (harness.state_mut().take_commands().into_iter())
        .filter_map(|command| match command {
            Command::AutoAdjust { tools } => Some(tools),
            _ => None,
        })
        .collect()
}

/// Exposure's header shows the wand, its tooltip what it sets. In automatic mode it is
/// drawn disabled, its tooltip "Automatic mode already sets the exposure", and toward
/// Reference with none set with its picker's reason; a click then sends nothing.
#[test]
fn exposure_s_wand_is_disabled_in_automatic_mode_and_toward_no_reference_with_why() {
    let harness = wand_bench(false);
    assert_eq!(
        wand(&harness),
        ("Set the exposure from the photo".into(), true)
    );

    let mut automatic = wand_bench(true);
    let why = "Automatic mode already sets the exposure";
    assert_eq!(wand(&automatic), (why.into(), false));
    (automatic.get_by_role_and_label(Role::Button, WAND)).click();
    automatic.run();
    assert_eq!(auto_adjusts(&mut automatic), Vec::<Vec<_>>::new());

    let mut no_reference = wand_bench(false);
    let settings = &mut no_reference.state_mut().shell.tool_settings;
    settings.set(EXPOSURE, "picker_target", ControlValue::Choice(2));
    no_reference.run();
    let why = "Set a reference first, with the picker on the Reference row";
    assert_eq!(wand(&no_reference), (why.into(), false));
    (no_reference.get_by_role_and_label(Role::Button, WAND)).click();
    no_reference.run();
    assert_eq!(auto_adjusts(&mut no_reference), Vec::<Vec<_>>::new());
}

/// A click on Exposure's wand sends `Command::AutoAdjust` with Exposure alone and its
/// pickers' settings as the app keeps them, Picker target at Lightness 70 % here. The
/// session's answer, Exposure written as one step of source Auto, shows on Exposure's
/// slider, and Undo names Exposure.
#[test]
fn a_click_on_exposure_s_wand_sends_its_auto_adjust_and_shows_its_one_step() {
    let mut harness = wand_bench(false);
    let settings = &mut harness.state_mut().shell.tool_settings;
    settings.set(EXPOSURE, "picker_target", ControlValue::Choice(1));
    settings.set(EXPOSURE, "lightness", ControlValue::Number(70.0));
    harness.run();
    harness.state_mut().forget_sent();
    assert_eq!(harness.state().shell.steps.undo, None);
    // The session's answer: Exposure at +1.25 EV, one step of source Auto.
    harness.state().record.answer(|command, through| {
        let Command::AutoAdjust { .. } = command else {
            return Vec::new();
        };
        let mut step = Arc::unwrap_or_clone(crate::testing::history::step(1, &[EXPOSURE], None));
        step.source = StepSource::Auto;
        let undo = Move::Steps {
            first: StepId(1),
            count: 1,
            photos: 1,
        };
        let history =
            crate::testing::history::history(through, vec![Arc::new(step)], Some(undo), None);
        vec![
            Event::Values(photo_values(1.25, through)),
            Event::History(history),
        ]
    });
    (harness.get_by_role_and_label(Role::Button, WAND)).click();
    harness.run();
    harness.run();
    let sent = vec![AutoAdjustTool {
        tool: EXPOSURE,
        settings: vec![
            ("lightness", ControlValue::Number(70.0)),
            ("picker_target", ControlValue::Choice(1)),
        ],
    }];
    assert_eq!(auto_adjusts(&mut harness), [sent]);
    assert_eq!(exposure_slider(&harness).0, "+1.250 EV");
    assert_eq!(
        harness.state().shell.steps.undo.as_deref(),
        Some("Exposure")
    );
}

/// Tone mapping's header shows the wand, its tooltip what it sets, and a click sends
/// `Command::AutoAdjust` with Tone mapping alone and no settings, its picker having none.
/// With a method other than AgX chosen it is drawn disabled, its tooltip the reason, and a
/// click sends nothing: the Method row offers only AgX as yet, so the value is the one
/// another method would hold, as the session's values give it.
#[test]
fn tone_mapping_s_wand_sets_the_ends_and_is_disabled_for_a_method_other_than_agx() {
    let mut harness = revealed(TONE_MAPPING, |_| {});
    let fit = "Fit the White point and Black point to the photo";
    assert_eq!(wand_named(&harness, TONE_MAPPING_WAND), (fit.into(), true));
    (harness.get_by_role_and_label(Role::Button, TONE_MAPPING_WAND)).click();
    harness.run();
    let sent = vec![AutoAdjustTool {
        tool: TONE_MAPPING,
        settings: Vec::new(),
    }];
    assert_eq!(auto_adjusts(&mut harness), [sent]);

    let mut other = revealed(TONE_MAPPING, |values| {
        set_in(values, TONE_MAPPING, "method", ControlValue::Choice(1));
    });
    let why = "Only AgX can fit itself to the photo";
    assert_eq!(wand_named(&other, TONE_MAPPING_WAND), (why.into(), false));
    (other.get_by_role_and_label(Role::Button, TONE_MAPPING_WAND)).click();
    other.run();
    assert_eq!(auto_adjusts(&mut other), Vec::<Vec<_>>::new());
}

/// The Toolbar's Auto adjust's face and chevron, as screen readers name them.
const FACE: &str = "Auto adjust";
const CHEVRON: &str = "Auto adjust options";

/// The chevron's list opened: its items and whether each is checked; the list closed again.
fn listed(harness: &mut Harness<'static, Bench>) -> Vec<(String, bool)> {
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    let items = (harness.query_all_by_role(Role::MenuItemCheckBox))
        .map(|node| {
            let node = node.accesskit_node();
            let on = node.toggled() == Some(egui::accesskit::Toggled::True);
            (node.label().unwrap_or_default(), on)
        })
        .collect();
    harness.key_press(egui::Key::Escape);
    harness.run();
    items
}

/// Whether the Toolbar's list, as [`listed`] gives it, checks the tool titled `title`.
fn checked(items: &[(String, bool)], title: &str) -> Option<bool> {
    (items.iter()).find(|(t, _)| t == title).map(|(_, on)| *on)
}

/// The tools of each run the Toolbar's face sends when clicked.
fn face_runs(harness: &mut Harness<'static, Bench>) -> Vec<Vec<&'static str>> {
    harness.state_mut().forget_sent();
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    let runs = auto_adjusts(harness);
    (runs.iter())
        .map(|run| run.iter().map(|entry| entry.tool).collect())
        .collect()
}

/// The Toolbar's list (decision 143): White balance checked and Colour calibration not by
/// default, the two excluding each other, so checking one unchecks the other and the face
/// sends the checked one alone, beside Exposure and, after them, Tone mapping, checked by
/// default and last in the pipeline's order, in one command.
#[test]
fn the_toolbar_s_list_checks_one_of_white_balance_and_colour_calibration() {
    let mut harness = wand_bench(false);
    let checks = |harness: &mut Harness<'static, Bench>| {
        let items = listed(harness);
        [
            checked(&items, "White balance"),
            checked(&items, "Colour calibration"),
        ]
    };
    assert_eq!(checks(&mut harness), [Some(true), Some(false)]);
    // Tone mapping is checked and last, as the pipeline's order has it.
    let items = listed(&mut harness);
    assert_eq!(items.last(), Some(&("Tone mapping".to_owned(), true)));
    assert_eq!(
        face_runs(&mut harness),
        [["white_balance", EXPOSURE, TONE_MAPPING]]
    );
    // Checking Colour calibration unchecks White balance.
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Colour calibration")).click();
    harness.run();
    assert_eq!(checks(&mut harness), [Some(false), Some(true)]);
    let skipped = &harness.state().shell.auto_adjust_skipped;
    assert_eq!(skipped, &["white_balance"]);
    assert_eq!(
        face_runs(&mut harness),
        [[EXPOSURE, "colour_calibration", TONE_MAPPING]]
    );
    // And back.
    harness.get_by_role_and_label(Role::Button, CHEVRON).click();
    harness.run();
    (harness.get_by_role_and_label(Role::MenuItemCheckBox, "White balance")).click();
    harness.run();
    assert_eq!(checks(&mut harness), [Some(true), Some(false)]);
}

/// A settings file written before Colour calibration was skipped by default keeps a list
/// without it: read, the list checks White balance, the first of the two in the
/// pipeline's order, and skips Colour calibration, so the face sends White balance alone
/// of the two, and the list the shell keeps for the next write holds Colour calibration.
#[test]
fn a_list_kept_before_the_exclusion_checks_one_of_white_balance_and_colour_calibration() {
    let settings = Settings {
        auto_adjust_skipped: vec![EXPOSURE.to_owned()],
        ..Settings::default()
    };
    let mut harness = revealed_with(EXPOSURE, |_| {}, &settings);
    let items = listed(&mut harness);
    assert_eq!(checked(&items, "White balance"), Some(true));
    assert_eq!(checked(&items, "Colour calibration"), Some(false));
    assert_eq!(checked(&items, "Exposure"), Some(false));
    let skipped = &harness.state().shell.auto_adjust_skipped;
    assert_eq!(skipped, &[EXPOSURE, "colour_calibration"]);
    let tools = face_runs(&mut harness);
    let [run] = tools.as_slice() else {
        panic!("one run: {tools:?}");
    };
    assert!(run.contains(&"white_balance"), "{run:?}");
    assert!(!run.contains(&"colour_calibration"), "{run:?}");
}
