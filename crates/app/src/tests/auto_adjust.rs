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

//! Exposure's wand through the app's frame (decision 120; decision 143, `docs/gui.md`, A
//! section's header): its auto adjust, its picker read once over its default area, sent
//! as `Command::AutoAdjust`, and drawn disabled with why where it cannot run.

use std::sync::Arc;

use apertrust_engine::session::{AutoAdjustTool, Move, StepId};

use super::*;

const EXPOSURE: &str = "exposure";

/// Exposure's wand, by its name.
const WAND: &str = "Auto adjust Exposure";

/// The bench with the photo open and live, Exposure in automatic mode where `automatic`
/// and shown, what the app sent so far looked at.
fn wand_bench(automatic: bool) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let mut values = photo_values(0.0, harness.state().record.count());
    if automatic {
        let state = (values.tools.iter_mut()).find(|state| state.tool == EXPOSURE);
        let state = state.expect("Exposure's values");
        let mode = (state.controls.iter_mut()).find(|control| control.control == "mode");
        mode.expect("its mode").value = ControlValue::Choice(1);
        state.edited = true;
    }
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(EXPOSURE, &ctx);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The wand's tooltip, and whether it is enabled.
fn wand(harness: &Harness<'_, Bench>) -> (String, bool) {
    let wand = harness.get_by_role_and_label(Role::Button, WAND);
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
