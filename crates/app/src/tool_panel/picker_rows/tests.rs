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

use super::{PICKING, Pickers};
use crate::pickers::Picked;
use crate::settings::ToolSettings;
use crate::testing::actions::registry;
use crate::testing::tool_panel::{
    Panel, THEMES, Toned, along, camera_photo, on_photo, panel, report_readouts, set, toned,
    untouched,
};
use crate::tool_panel::header::Head;
use crate::tool_panel::page::draw_row;
use crate::tool_panel::processing::{Page, section};
use crate::tool_panel::*;
use apertrust_engine::session::PickerRef;
use apertrust_tools::processing::colour_balance_rgb::ColourBalanceRgb;
use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::testing::Sample;
use apertrust_tools::{PickerKind, ProcessingTool};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Builtin, Theme, theme, translator};
use egui::accesskit::Role;
use egui::{Key, Modifiers, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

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
                    registry(),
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
                    registry(),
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
                    registry(),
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
