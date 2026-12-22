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

//! Exposure's and Dynamic range's wands through the app's frame (decision 120; decision 143,
//! `docs/gui.md`, A section's header): the auto adjust, a picker read once over its default
//! area, sent as `Command::AutoAdjust`, and drawn disabled with why where it cannot run;
//! and the Toolbar's list, which checks one of White balance and Colour calibration at
//! most and runs Dynamic range after Exposure.

use std::sync::Arc;

use apertrust_engine::session::{AutoAdjustTool, Move, StepId};

use crate::actions::SectionMove;

use super::*;

const EXPOSURE: &str = "exposure";

const DYNAMIC_RANGE: &str = "dynamic_range";

/// Exposure's and Dynamic range's wands, by their names.
const WAND: &str = "Auto adjust Exposure";
const DYNAMIC_RANGE_WAND: &str = "Auto adjust Dynamic range";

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

/// Dynamic range's header shows the wand, its tooltip what it sets, and a click sends
/// `Command::AutoAdjust` with Dynamic range alone and no settings, its picker having none.
/// With a method other than AgX chosen, Sigmoid, it is drawn disabled, its tooltip the
/// reason, and a click sends nothing.
#[test]
fn dynamic_range_s_wand_sets_the_ends_and_is_disabled_for_a_method_other_than_agx() {
    let mut harness = revealed(DYNAMIC_RANGE, |_| {});
    let fit = "Fit the White point and Black point to the photo";
    assert_eq!(wand_named(&harness, DYNAMIC_RANGE_WAND), (fit.into(), true));
    (harness.get_by_role_and_label(Role::Button, DYNAMIC_RANGE_WAND)).click();
    harness.run();
    let sent = vec![AutoAdjustTool {
        tool: DYNAMIC_RANGE,
        settings: Vec::new(),
    }];
    assert_eq!(auto_adjusts(&mut harness), [sent]);

    let mut other = revealed(DYNAMIC_RANGE, |values| {
        set_in(values, DYNAMIC_RANGE, "method", ControlValue::Choice(0));
    });
    let why = "Only AgX can fit itself to the photo";
    assert_eq!(wand_named(&other, DYNAMIC_RANGE_WAND), (why.into(), false));
    (other.get_by_role_and_label(Role::Button, DYNAMIC_RANGE_WAND)).click();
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

/// Colour calibration's wand, by its name.
const COLOUR_CALIBRATION_WAND: &str = "Auto adjust Colour calibration";

/// The bench with Colour calibration shown on a raw with a colour matrix, its adaptation
/// `method`.
fn colour_calibration_bench(method: u32) -> Harness<'static, Bench> {
    light_bench("colour_calibration", |values| {
        set_in(
            values,
            "colour_calibration",
            "method",
            ControlValue::Choice(method),
        );
    })
}

/// The bench with `tool`, White balance or Colour calibration, shown on a raw with a
/// colour matrix, its values as `edit` sets them.
fn light_bench(tool: &'static str, edit: impl FnOnce(&mut Values)) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    let photo = Photo {
        image: Box::new(crate::testing::tool_panel::preset_photo()),
        ..photo_at(OPEN_PHOTO)
    };
    harness.state().queue(Event::Opened(photo));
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

/// White balance's wand, by its name.
const WHITE_BALANCE_WAND: &str = "Auto adjust White balance";

/// White balance's wand is disabled, with why, where the session says its `chroma_grid`
/// reading cannot come as the photo's mosaic is larger than one storage binding of the
/// graphics card (decision 156), a click sending nothing; and ready where it cannot come
/// as White balance is off, since its run turns it on.
#[test]
fn white_balance_s_wand_is_disabled_on_a_photo_too_large_to_measure() {
    use apertrust_engine::session::ReadoutReading;
    use apertrust_tools::processing::white_balance::CHROMA_GRID;
    const SETS: &str = "Set the white balance from the photo";
    const TOO_LARGE: &str = "No light measured: the photo is too large for the graphics card";
    let mut harness = light_bench("white_balance", |_| {});
    let wand = |harness: &Harness<'_, Bench>| wand_named(harness, WHITE_BALANCE_WAND);
    assert_eq!(wand(&harness), (SETS.into(), true));
    let absent = |too_large| {
        Event::Readout(ReadoutReading {
            tool: "white_balance".to_owned(),
            readout: CHROMA_GRID.to_owned(),
            through: 1,
            value: None,
            too_large,
        })
    };
    // White balance off: its operation not planned.
    harness.state().queue(absent(false));
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (SETS.into(), true));
    // Its mosaic over one binding.
    harness.state().queue(absent(true));
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (TOO_LARGE.into(), false));
    harness
        .get_by_role_and_label(Role::Button, WHITE_BALANCE_WAND)
        .click();
    harness.run();
    assert!(auto_adjusts(&mut harness).is_empty());
}

/// Colour calibration's wand follows its `chroma_grid` reading, which the app asks for
/// while its section is open (decision 156): enabled before one comes and on a grey,
/// disabled with why on a reading with no grey, and with its adaptation None, where a
/// click sends nothing.
#[test]
fn colour_calibration_s_wand_is_disabled_where_the_reading_holds_no_grey() {
    use apertrust_color::white_balance::Matrices;
    use apertrust_tools::processing::colour_calibration::ADAPTATIONS;
    const SETS: &str = "Set the light from the photo";
    const NO_NEUTRAL: &str = "No neutral area found in the photo; pick one with the picker";
    let at = |id: &str| ADAPTATIONS.iter().position(|a| *a == id).unwrap() as u32;
    let mut harness = colour_calibration_bench(at("best"));
    let wand = |harness: &Harness<'_, Bench>| wand_named(harness, COLOUR_CALIBRATION_WAND);
    assert_eq!(wand(&harness), (SETS.into(), true));
    // A grey under 5000 K through the camera's matrix.
    let camera = apertrust_tools::testing::image().camera.expect("a raw's");
    let matrices = Matrices::camera(&camera.xyz_to_camera.expect("a matrix"));
    let [r, _, b] = matrices.coefficients(5000.0, 1.0);
    let grey = chroma_grid_at("colour_calibration", r.ln() as f32, b.ln() as f32);
    harness.state().queue(grey);
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (SETS.into(), true));
    // A strong green, which no light makes grey.
    let green = chroma_grid_at("colour_calibration", 1.6, 1.6);
    harness.state().queue(green);
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (NO_NEUTRAL.into(), false));
    harness
        .get_by_role_and_label(Role::Button, COLOUR_CALIBRATION_WAND)
        .click();
    harness.run();
    assert!(auto_adjusts(&mut harness).is_empty());

    let mut none = colour_calibration_bench(at("none"));
    let why = "Choose a method other than None to set the light";
    assert_eq!(wand(&none), (why.into(), false));
    none.get_by_role_and_label(Role::Button, COLOUR_CALIBRATION_WAND)
        .click();
    none.run();
    assert!(auto_adjusts(&mut none).is_empty());
}

/// Colour calibration's wand is disabled, with why, where the session says its
/// `chroma_grid` reading cannot come, as with White balance off, which its run does not
/// turn on (decision 156): a click sends nothing, and a reading that comes, White balance
/// on again, enables it.
#[test]
fn colour_calibration_s_wand_is_disabled_where_its_reading_cannot_come() {
    use apertrust_color::white_balance::Matrices;
    use apertrust_engine::session::ReadoutReading;
    use apertrust_tools::processing::colour_calibration::ADAPTATIONS;
    use apertrust_tools::processing::white_balance::CHROMA_GRID;
    const SETS: &str = "Set the light from the photo";
    const NO_READING: &str =
        "No light measured: White balance is off, or the photo is too large for the graphics card";
    let best = ADAPTATIONS.iter().position(|a| *a == "best").unwrap() as u32;
    let mut harness = colour_calibration_bench(best);
    let wand = |harness: &Harness<'_, Bench>| wand_named(harness, COLOUR_CALIBRATION_WAND);
    assert_eq!(wand(&harness), (SETS.into(), true));
    let absent = Event::Readout(ReadoutReading {
        tool: "colour_calibration".to_owned(),
        readout: CHROMA_GRID.to_owned(),
        through: 1,
        value: None,
        too_large: false,
    });
    harness.state().queue(absent);
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (NO_READING.into(), false));
    harness
        .get_by_role_and_label(Role::Button, COLOUR_CALIBRATION_WAND)
        .click();
    harness.run();
    assert!(auto_adjusts(&mut harness).is_empty());
    // A grey under 5000 K through the camera's matrix.
    let camera = apertrust_tools::testing::image().camera.expect("a raw's");
    let matrices = Matrices::camera(&camera.xyz_to_camera.expect("a matrix"));
    let [r, _, b] = matrices.coefficients(5000.0, 1.0);
    let grey = chroma_grid_at("colour_calibration", r.ln() as f32, b.ln() as f32);
    harness.state().queue(grey);
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (SETS.into(), true));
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
/// sends the checked one alone, beside Exposure and, after them, Dynamic range, checked by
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
    // Dynamic range is checked and last, as the pipeline's order has it.
    let items = listed(&mut harness);
    assert_eq!(items.last(), Some(&("Dynamic range".to_owned(), true)));
    assert_eq!(
        face_runs(&mut harness),
        [["white_balance", EXPOSURE, DYNAMIC_RANGE]]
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
        [[EXPOSURE, "colour_calibration", DYNAMIC_RANGE]]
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

/// Hides or shows `tool`'s section in the current workspace, as its ⋯ does.
fn move_tool(harness: &mut Harness<'static, Bench>, tool: &'static str, change: SectionMove) {
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.move_section(tool, change, &ctx);
    harness.run();
}

/// A tool the workspace hides is left out of the Toolbar's run and its list, with its
/// check in `auto_adjust.skipped` untouched, and back in both, checked as it was, once it
/// is shown again; its own wand stays where it is shown.
#[test]
fn a_tool_the_workspace_hides_is_left_out_of_the_toolbar_s_auto_adjust() {
    let mut harness = wand_bench(false);
    let skipped = harness.state().shell.auto_adjust_skipped.clone();
    let whole = [["white_balance", EXPOSURE, DYNAMIC_RANGE]];
    assert_eq!(face_runs(&mut harness), whole);

    move_tool(&mut harness, DYNAMIC_RANGE, SectionMove::Hide);
    assert_eq!(face_runs(&mut harness), [["white_balance", EXPOSURE]]);
    let items = listed(&mut harness);
    assert_eq!(checked(&items, "Dynamic range"), None);
    assert_eq!(checked(&items, "Exposure"), Some(true));
    assert_eq!(harness.state().shell.auto_adjust_skipped, skipped);

    move_tool(&mut harness, DYNAMIC_RANGE, SectionMove::Show);
    let items = listed(&mut harness);
    assert_eq!(checked(&items, "Dynamic range"), Some(true));
    assert_eq!(face_runs(&mut harness), whole);
    assert_eq!(harness.state().shell.auto_adjust_skipped, skipped);
}
