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
    Panel, THEMES, Toned, along, camera_photo, exposure_reading, on_photo, panel, report_readouts,
    set, toned, untouched,
};
use crate::tool_panel::header::Head;
use crate::tool_panel::page::draw_row;
use crate::tool_panel::processing::{Page, section};
use crate::tool_panel::*;
use apertrust_engine::session::PhotoModeRef;
use apertrust_tools::processing::colour_balance::ColourBalance;
use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::testing::Sample;
use apertrust_tools::{PickerKind, ProcessingTool};
use apertrust_ui::i18n::Args;
use apertrust_ui::testing::harness;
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

    const BRIGHTNESS: PhotoModeRef = PhotoModeRef::Tool {
        tool: "sample",
        mode: "brightness",
    };
    let state = untouched(&Sample);
    let mut harness = harness()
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
                panels: &crate::tool_panel::Panels::default(),
                view: None,
                tab: None,
                more: None,
                temperature_scale: Default::default(),
                drawn: Sample.definition().tool,
                graph: &[],
                beside: &[],
                controls: Default::default(),
                curve_at: Default::default(),
                readouts: &crate::readouts::Readouts::default(),
                scale: apertrust_ui::components::Scale::Linear,
                image: &apertrust_plugin::ImageContext::full(8, 8),
                zone_at: Default::default(),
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
    on: Option<PhotoModeRef>,
    photo: Option<std::path::PathBuf>,
    gone: bool,
    /// Exposure as the session reports it, where it is not its default.
    exposure: Option<f32>,
    /// A colour raw with a camera bias and a highlight-preserving mode, whose camera
    /// rows show, and Mode set to Manual as chosen.
    camera: bool,
    mode_set: bool,
    /// Its Picker group closed, as it is at first.
    closed: bool,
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
    let mut harness = harness()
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
                    readouts: &[],
                    reading: None,
                    enabled: true,
                    why: None,
                    settings: &targeted.settings,
                    picked: &targeted.picked,
                    photo: targeted.photo.as_deref(),
                    gone: &gone,
                };
                let closed = targeted.closed;
                let groups = move |_: &str| !closed;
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
                    apertrust_ui::components::ShownAs::Sliders,
                    true,
                    None,
                    &pickers,
                    &crate::readouts::Readouts::default(),
                    apertrust_ui::components::Scale::Linear,
                    &apertrust_plugin::ImageContext::full(8, 8),
                    None,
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
                            values,
                            photo,
                        } => {
                            (targeted.settings).clear_reference(tool, (values, photo));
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
                closed: false,
            },
        );
    harness.run();
    harness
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
    harness.state_mut().on = Some(PhotoModeRef::Tool {
        tool: "exposure",
        mode: "exposure",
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
    harness.get_by_label(
        "The picked area is matched to the brightness of an area measured on another photo, to \
         even out a series",
    );
    harness.get_by_label("Lightness").hover();
    harness.run();
    harness.get_by_label("The picked area becomes the brightness you set");
    harness.get_by_label("Lightness").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Setting {
            tool: "exposure",
            setting: "picker_target",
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
    assert!(quad_tip(
        &mut harness,
        "Set the exposure so an area reaches a lightness of L 25 %"
    ));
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

/// A tool setting `--conf` gives is drawn disabled, keeping its value for the run; the
/// others stay live, and its rows follow the value it gives.
#[test]
fn a_tool_setting_conf_gives_is_drawn_disabled() {
    let given = vec!["tools.exposure.picker_target=lightness".to_owned()];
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

/// Exposure's picker, which the board's B states turn on.
const EXPOSURE_PICKER: PhotoModeRef = PhotoModeRef::Tool {
    tool: "exposure",
    mode: "exposure",
};

/// Exposure's manual page on a colour raw with a camera bias and a held-back exposure,
/// its picker drawn and Picker target holding `target`, in each theme (the board's B1
/// to B4): Middle grey alone, or Lightness with its slider under it at `lightness`,
/// on darktable's grey ramp. `on` turns the picker on; `after_pick` shows a pick that went
/// well.
fn photograph_target(target: u32, lightness: f32, on: bool, after_pick: bool, name: &str) {
    let mut settings = ToolSettings::default();
    settings.set("exposure", "picker_target", ControlValue::Choice(target));
    settings.set("exposure", "lightness", ControlValue::Number(lightness));
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let picked = if after_pick {
            a_pick(false, false, false)
        } else {
            Picked::default()
        };
        let mut harness = targeted_with(picked, which, settings.clone());
        let state = harness.state_mut();
        state.camera = true;
        state.exposure = after_pick.then_some(0.55);
        state.on = on.then_some(EXPOSURE_PICKER);
        harness.run();
        harness.snapshot(format!("{name}-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// Colour Calibration's Adaptation tab as a section draws it, its pickers drawn, with the
/// tool settings and picks the app keeps.
struct Calibrated {
    settings: ToolSettings,
    picked: Picked,
    changes: Vec<Change>,
    /// Its adaptation, where it is not CAT16.
    adaptation: Option<u32>,
    /// Its collapsible groups closed, as they are at first.
    closed: bool,
    /// The picker on, and the photo open.
    on: Option<PhotoModeRef>,
    photo: Option<std::path::PathBuf>,
}

/// The Adaptation tab in `which` with these tool settings and picks, its groups open.
fn calibrated(
    picked: Picked,
    which: Builtin,
    settings: ToolSettings,
) -> Harness<'static, Calibrated> {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 900.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, calibrated: &mut Calibrated| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let gone = |_: &str| false;
                let pickers = Pickers {
                    drawn: PICKING,
                    on: calibrated.on,
                    enabled: true,
                    settings: &calibrated.settings,
                    picked: &calibrated.picked,
                    photo: calibrated.photo.as_deref(),
                    gone: &gone,
                    ..Pickers::NONE
                };
                let mut state = untouched(&ColourCalibration);
                if let Some(adaptation) = calibrated.adaptation {
                    set(&mut state, "method", ControlValue::Choice(adaptation), None);
                }
                report_readouts(&ColourCalibration, &mut state);
                let closed = calibrated.closed;
                let groups = move |_: &str| !closed;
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
                    apertrust_ui::components::ShownAs::Sliders,
                    true,
                    None,
                    &pickers,
                    &crate::readouts::Readouts::default(),
                    apertrust_ui::components::Scale::Linear,
                    &apertrust_plugin::ImageContext::full(8, 8),
                    None,
                );
                // Kept as the app keeps them.
                for change in changes {
                    match change {
                        Change::Setting {
                            tool,
                            setting,
                            ref value,
                            ..
                        } => calibrated.settings.set(tool, setting, value.clone()),
                        Change::ClearReference {
                            tool,
                            values,
                            photo,
                        } => {
                            (calibrated.settings).clear_reference(tool, (values, photo));
                        }
                        _ => {}
                    }
                    calibrated.changes.push(change);
                }
            },
            Calibrated {
                settings,
                picked,
                changes: Vec::new(),
                adaptation: None,
                closed: false,
                on: None,
                photo: None,
            },
        );
    harness.run();
    harness
}

/// Colour Calibration's settings with Target set to `target` (0 Neutral, 1 Colour, 2
/// Reference).
fn aimed(target: u32) -> ToolSettings {
    let mut settings = ToolSettings::default();
    settings.set(
        "colour_calibration",
        "picker_target",
        ControlValue::Choice(target),
    );
    settings
}

/// A reference set as the app keeps one: its L, h and c and its photo.
fn calibration_reference(settings: &mut ToolSettings, lch: [f32; 3]) {
    for (setting, value) in [
        ("reference_lightness", lch[0]),
        ("reference_hue", lch[1]),
        ("reference_chroma", lch[2]),
    ] {
        settings.set("colour_calibration", setting, ControlValue::Number(value));
    }
    settings.set_text(
        "colour_calibration",
        "reference_photo",
        REFERENCE_PHOTO.to_owned(),
    );
}

/// A reading of Colour Calibration's `reference` picker whose pick measured an area at
/// L 45.2, h 62 and c 18.4, handed back as the reference's settings.
fn reference_reading() -> apertrust_engine::session::PickerReading {
    use apertrust_tools::pick::{Shown, Stats};
    let stats = Stats {
        mean: [0.2, 0.15, 0.1, 1.0],
        min: [0.2, 0.15, 0.1, 1.0],
        max: [0.2, 0.15, 0.1, 1.0],
    };
    apertrust_engine::session::PickerReading {
        through: 3,
        mode: PhotoModeRef::Tool {
            tool: "colour_calibration",
            mode: "reference",
        },
        region: apertrust_engine::session::Region::Area([0.2, 0.2, 0.4, 0.4]),
        tool: Some(apertrust_engine::session::ToolReading {
            input: Some(stats),
            output: None,
            picked: Some(Shown {
                settings: vec![
                    ("reference_lightness", ControlValue::Number(45.2)),
                    ("reference_hue", ControlValue::Number(62.0)),
                    ("reference_chroma", ControlValue::Number(18.4)),
                ],
                ..Shown::default()
            }),
        }),
        frame: None,
    }
}

/// The Adaptation tab's readout row under Light: the light's colour as a square, the CCT the
/// values give with its tooltip, and the picker at the row's end; hidden with the adaptation
/// none, as darktable's `_update_illuminants` hides all three.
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
    let text = words.text_with("tool-colour_calibration-readout-cct-daylight", Some(&args));
    let cct = harness.get_by_label(&text);
    let swatch = "This is the colour of the scene light before chromatic adaptation. \
                  This colour will be turned into pure white by the adaptation.";
    let colour = harness.get_by_role_and_label(Role::Image, swatch);
    let picker = harness.get_by_role_and_label(Role::Button, "Make an area neutral");
    // One line: the swatch, a square, then the text, the picker at its end, under Light
    // and above Method.
    let (cct, colour, picker) = (cct.rect(), colour.rect(), picker.rect());
    assert!(colour.right() <= cct.left() && cct.right() <= picker.left());
    assert!(
        (colour.width() - colour.height()).abs() < 0.01,
        "{colour:?}"
    );
    let light = harness.get_by_role_and_label(Role::ComboBox, "Light");
    assert!(light.rect().bottom() <= picker.top());
    let method = harness.get_by_role_and_label(Role::ComboBox, "Method");
    assert!(picker.bottom() <= method.rect().top());
    // Its tooltip, the one for daylight.
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness.get_by_label(&text).hover();
    harness.run();
    harness.get_by_label(&words.text("tool-colour_calibration-readout-cct-daylight-promise"));
    // With no adaptation, none of it.
    harness.state_mut().adaptation = Some(4);
    harness.run();
    assert!(harness.query_by_label(&text).is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::Image, swatch)
            .is_none()
    );
    let picker = "Make an area neutral";
    assert!(
        harness
            .query_by_role_and_label(Role::Button, picker)
            .is_none()
    );
}

/// The Picker group sits after Clip out-of-range colours and before Calibrate with a
/// colour checker, closed at first, with no area mode, no patches and no channel-mixing
/// row of darktable's; Target is its first row and Include the Mixer its last, and at
/// Neutral nothing sits between them.
#[test]
fn colour_calibration_s_picker_group_has_its_place_and_its_rows() {
    let mut harness = calibrated(Picked::default(), Builtin::Dark, ToolSettings::default());
    let group = |harness: &Harness<'_, Calibrated>, name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .rect()
            .top()
    };
    let picker = group(&harness, "Picker");
    let checker = group(&harness, "Calibrate with a colour checker");
    let clip = harness
        .get_by_label("Clip out-of-range colours")
        .rect()
        .top();
    assert!(
        clip < picker && picker < checker,
        "{clip} {picker} {checker}"
    );
    let target = harness.get_by_role_and_label(Role::ComboBox, "Picker target");
    assert_eq!(target.accesskit_node().value().as_deref(), Some("Neutral"));
    assert!(!target.accesskit_node().is_disabled());
    let (target, mixer) = (
        target.rect().top(),
        harness.get_by_label("Include the Mixer").rect(),
    );
    assert!(picker < target && target < mixer.top() && mixer.bottom() < checker);
    // Neutral shows no slider, and darktable's own rows are gone.
    assert!(harness.query_by_label("Target lightness").is_none());
    for name in [
        "Area mode",
        "Take channel mixing into account",
        "Area colour mapping",
    ] {
        assert!(harness.query_by_label(name).is_none(), "{name}");
    }
    assert!(harness.query_by_label("Reference none").is_none());
    // Closed at first, as the panel opens it.
    harness.state_mut().closed = true;
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Picker target")
            .is_none()
    );
}

/// Colour shows its Lightness, Hue and Chroma, live as the app keeps them; the picker's
/// tooltip says the colour it makes.
#[test]
fn colour_calibration_s_colour_target_shows_its_three_sliders() {
    let mut harness = calibrated(Picked::default(), Builtin::Dark, ToolSettings::default());
    let target = harness.get_by_role_and_label(Role::ComboBox, "Picker target");
    target.click();
    harness.run();
    harness.get_by_label("Colour").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Setting {
            tool: "colour_calibration",
            setting: "picker_target",
            value: ControlValue::Choice(1),
            done: true,
        })
    );
    harness.run();
    for name in ["Target lightness", "Target hue", "Target chroma"] {
        harness.get_by_role_and_label(Role::Slider, name);
    }
    harness.get_by_role_and_label(Role::Button, "Give an area hue 0°, chroma 0");
    // Another colour, kept as the app keeps it, is the picker's words.
    let mut settings = aimed(1);
    for (setting, value) in [
        ("target_lightness", 60.0),
        ("target_hue", 40.0),
        ("target_chroma", 20.0),
    ] {
        settings.set("colour_calibration", setting, ControlValue::Number(value));
    }
    let harness = calibrated(Picked::default(), Builtin::Dark, settings);
    harness.get_by_role_and_label(Role::Button, "Give an area hue 40°, chroma 20");
}

/// With Reference chosen and none set, the readout row's picker is disabled saying why and
/// the Reference row offers its own picker, which asks for the `reference` picker; with one
/// set the readout picker is ready, saying what it will match, and Clear Reference takes
/// all four settings away.
#[test]
fn colour_calibration_s_reference_target_waits_for_a_reference() {
    let mut harness = calibrated(Picked::default(), Builtin::Dark, aimed(2));
    harness.get_by_role_and_label(Role::Label, "Reference none");
    let why = "Set a reference first, with the picker on the Reference row";
    let waiting = harness.get_by_role_and_label(Role::Button, why);
    assert!(waiting.accesskit_node().is_disabled());
    harness
        .get_by_role_and_label(Role::Button, "Set the reference from an area")
        .click();
    harness.run();
    assert!(matches!(
        harness.state().changes.last(),
        Some(Change::PhotoMode {
            tool: "colour_calibration",
            picker: "reference",
            action: PickerAction::On { .. },
            ..
        })
    ));
    // One set: its L, h, c and photo, and the readout picker ready.
    let mut settings = aimed(2);
    calibration_reference(&mut settings, [62.0, 40.0, 20.0]);
    let mut harness = calibrated(Picked::default(), Builtin::Dark, settings);
    harness.get_by_role_and_label(Role::Label, "Reference L 62 % · h 40° · c 20 · IMG_2041");
    let ready = harness.get_by_role_and_label(Role::Button, "Match an area to IMG_2041");
    assert!(!ready.accesskit_node().is_disabled());
    harness
        .get_by_role_and_label(Role::Button, "Reference options")
        .click();
    harness.run();
    harness.get_by_label("Clear Reference").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::ClearReference {
            tool: "colour_calibration",
            values: &["reference_lightness", "reference_hue", "reference_chroma"],
            photo: "reference_photo",
        })
    );
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Reference none");
}

/// A reference measured is handed to the app once, as a pick's settings are, its L, h and c
/// together.
#[test]
fn colour_calibration_s_reference_pick_hands_its_three_values_back_once() {
    let mut picked = Picked::default();
    let reading = reference_reading();
    let handed = picked.apply(Some(&reading));
    assert_eq!(
        handed,
        Some((
            "colour_calibration",
            vec![
                ("reference_lightness", ControlValue::Number(45.2)),
                ("reference_hue", ControlValue::Number(62.0)),
                ("reference_chroma", ControlValue::Number(18.4)),
            ]
        ))
    );
    assert_eq!(picked.apply(Some(&reading)), None);
}

/// The closed group shows a dot, said to screen readers as "1 set", while Target is not
/// Neutral, and its tooltip then names what the picker does; at Neutral, none.
#[test]
fn colour_calibration_s_closed_picker_group_is_marked_while_target_is_not_neutral() {
    let marked = |settings: ToolSettings, closed: bool| {
        let mut harness = calibrated(Picked::default(), Builtin::Dark, settings);
        harness.state_mut().closed = closed;
        harness.run();
        let group = harness.get_by_role_and_label(Role::Button, "Picker");
        group.accesskit_node().description().as_deref() == Some("1 set")
    };
    assert!(!marked(aimed(0), true));
    assert!(marked(aimed(1), true));
    assert!(marked(aimed(2), true));
    // Its tooltip says what the picker does.
    let mut harness = calibrated(Picked::default(), Builtin::Dark, aimed(1));
    harness.state_mut().closed = true;
    harness.run();
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness
        .get_by_role_and_label(Role::Button, "Picker")
        .hover();
    harness.run();
    let tip = "Picker: 1 set · Give an area hue 0°, chroma 0";
    assert!(harness.query_all_by_label(tip).count() > 0);
}

/// Toward a Reference not yet set, the closed group's tooltip gives no words for the pick,
/// which the readout row's picker says to set first, never the reference's empty values.
#[test]
fn colour_calibration_s_closed_picker_group_names_no_unset_reference() {
    let mut harness = calibrated(Picked::default(), Builtin::Dark, aimed(2));
    harness.state_mut().closed = true;
    harness.run();
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness
        .get_by_role_and_label(Role::Button, "Picker")
        .hover();
    harness.run();
    assert!(harness.query_all_by_label("Picker: 1 set").count() > 0);
    assert_eq!(harness.query_all_by_label_contains("reference_").count(), 0);
}

/// Exposure's closed Picker group shows a dot, said to screen readers as "1 set", while
/// Target is not Middle grey, its tooltip then naming what a pick does; at Middle grey,
/// none (decision 88).
#[test]
fn exposure_s_closed_picker_group_is_marked_while_target_is_not_middle_grey() {
    let marked = |target: u32| {
        let mut settings = ToolSettings::default();
        settings.set("exposure", "picker_target", ControlValue::Choice(target));
        let mut harness = targeted_with(Picked::default(), Builtin::Dark, settings);
        harness.state_mut().closed = true;
        harness.run();
        let group = harness.get_by_role_and_label(Role::Button, "Picker");
        group.accesskit_node().description().as_deref() == Some("1 set")
    };
    assert!(!marked(0));
    assert!(marked(1));
    let mut settings = ToolSettings::default();
    settings.set("exposure", "picker_target", ControlValue::Choice(1));
    let mut harness = targeted_with(Picked::default(), Builtin::Dark, settings);
    harness.state_mut().closed = true;
    harness.run();
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness
        .get_by_role_and_label(Role::Button, "Picker")
        .hover();
    harness.run();
    assert!(
        harness
            .query_all_by_label(
                "Picker: 1 set · Set the exposure so an area reaches a lightness of L 50 %"
            )
            .count()
            > 0
    );
}

/// The Picker group open with Colour chosen and the target (60, 20, 40°), in each theme.
#[test]
fn colour_calibration_s_picker_group_with_a_colour_target() {
    let mut settings = aimed(1);
    for (setting, value) in [
        ("target_lightness", 60.0),
        ("target_hue", 40.0),
        ("target_chroma", 20.0),
    ] {
        settings.set("colour_calibration", setting, ControlValue::Number(value));
    }
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = calibrated(Picked::default(), which, settings.clone());
        harness.run();
        harness.snapshot(format!("colour-calibration-picker-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// The Picker group open with Reference chosen and a reference set, in each theme.
#[test]
fn colour_calibration_s_picker_group_with_a_reference() {
    let mut settings = aimed(2);
    calibration_reference(&mut settings, [62.0, 40.0, 20.0]);
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = calibrated(Picked::default(), which, settings.clone());
        harness.run();
        harness.snapshot(format!("colour-calibration-picker-reference-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// Colour Balance as a section draws it, its pickers drawn, on its tab `tab`, the
/// picker `on` on.
struct Balanced {
    tab: usize,
    on: Option<PhotoModeRef>,
    changes: Vec<Change>,
}

/// Colour Balance's section in `which` on its tab `tab`.
fn balanced(which: Builtin, tab: usize) -> Harness<'static, Balanced> {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 1150.0))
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
                    tool: "colour_balance",
                    tab: balanced.tab,
                });
                let changes = section(
                    ui,
                    registry(),
                    &ColourBalance,
                    &untouched(&ColourBalance),
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &panels,
                    &|group: &str| group == "tonal_ranges",
                    apertrust_ui::components::ShownAs::Sliders,
                    true,
                    None,
                    &pickers,
                    &crate::readouts::Readouts::default(),
                    apertrust_ui::components::Scale::Linear,
                    &apertrust_plugin::ImageContext::full(8, 8),
                    None,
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

/// Colour Balance's six quads, darktable's: the four hues' on the Colour grading tab and
/// the white point's and the contrast pivot's in Tonal ranges, open under it, each named by
/// its picker, its tooltip what picking does alone, as an area picker's has no line on
/// choosing an area; a press sends `On` with the keys held, Ctrl (Cmd on the Mac) for a
/// hue's own colour. Fit white point, the wand on Tonal ranges' header, sends `Once`.
#[test]
fn colour_balance_draws_its_six_pickers_and_a_press_sends_on_with_the_keys() {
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
            "Global hue: pick from the photo",
            "Shadows hue: pick from the photo",
            "Mid-tones hue: pick from the photo",
            "Highlights hue: pick from the photo",
            "White point: pick from the photo",
            "Contrast pivot: pick from the photo",
        ]
    );
    let quad = harness.get_by_role_and_label(Role::Button, "Global hue: pick from the photo");
    let tip = quad.accesskit_node().description().unwrap_or_default();
    assert_eq!(
        tip,
        "Sets the tint to the opposite of the picked area's colour, to cancel a cast. Ctrl-click, \
         Cmd-click on the Mac, takes the area's own colour."
    );
    quad.click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Mid-tones hue: pick from the photo")
        .click_modifiers(Modifiers::COMMAND);
    harness.run();
    let pressed = |picker, command| Change::PhotoMode {
        tool: "colour_balance",
        picker,
        action: PickerAction::On { area: command },
        keys: PickKeys {
            command,
            shift: false,
        },
    };
    assert_eq!(
        harness.state().changes,
        [pressed("global_hue", false), pressed("mid_tones_hue", true)]
    );
    harness.state_mut().changes.clear();
    let quad = harness.get_by_role_and_label(Role::Button, "White point: pick from the photo");
    let tip = quad.accesskit_node().description().unwrap_or_default();
    assert_eq!(
        tip,
        "Sets White point from the brightness of an area you pick."
    );
    // Fit white point is no quad: a wand on the group's header, a press of which reads the
    // whole photo once.
    let wand = harness.get_by_role_and_label(Role::Button, "Fit white point");
    assert_eq!(wand.accesskit_node().toggled(), None);
    wand.click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Once {
            tool: "colour_balance",
            picker: "fit_white_point",
            keys: PickKeys::default(),
        }]
    );
}

/// Colour Balance's Colour grading tab with its four quads and Tonal ranges under it, open,
/// with its two quads and the wand on its header, Global hue's quad on, in each theme.
#[test]
fn colour_balance_s_pickers() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = balanced(which, 1);
        harness.state_mut().on = Some(PhotoModeRef::Tool {
            tool: "colour_balance",
            mode: "global_hue",
        });
        harness.run();
        harness.snapshot(format!("colour-balance-pickers-{theme}"));
        results.extend_harness(&mut harness);
    }
}

/// AgX's five pickers, darktable's: Fit to photo's button at the end of its labelled row,
/// the quads on White point and Black point, on Subject exposure and on Subject
/// brightness, each named by its picker, its tooltip what picking does; a press sends `On` with the keys held. Fit margin, the pickers' margin, is live,
/// and Match Exposure, run from ⋯, has no button.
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
            "Fit to photo: pick from the photo",
            "White point: pick from the photo",
            "Black point: pick from the photo",
            "Subject exposure: pick from the photo",
            "Subject brightness: pick from the photo",
        ]
    );
    let tip = |harness: &Harness<'_, Toned>, label: &str| {
        let node = harness.get_by_role_and_label(Role::Button, label);
        node.accesskit_node().description().unwrap_or_default()
    };
    assert_eq!(
        tip(&harness, "White point: pick from the photo"),
        "Picks the white point from the selected area."
    );
    assert_eq!(
        tip(&harness, "Fit to photo: pick from the photo"),
        "Sets White point and Black point from the area you pick."
    );
    assert!(harness.query_by_label("Fit to photo").is_some());
    let slider = harness.get_by_role_and_label(Role::Slider, "Fit margin");
    assert!(!slider.accesskit_node().is_disabled());
    assert!(harness.query_by_label("Match Exposure").is_none());

    harness
        .get_by_role_and_label(Role::Button, "White point: pick from the photo")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Fit to photo: pick from the photo")
        .click_modifiers(Modifiers::COMMAND);
    harness.run();
    let pressed = |picker, command| Change::PhotoMode {
        tool: "dynamic_range",
        picker,
        action: PickerAction::On { area: command },
        keys: PickKeys {
            command,
            shift: false,
        },
    };
    assert_eq!(
        harness.state().changes,
        [
            pressed("agx_white_point", false),
            pressed("agx_fit_to_photo", true)
        ]
    );
}

/// AgX's Tones tab with its pickers drawn, Fit to photo's on, in each theme.
#[test]
fn agx_s_tones_with_its_pickers() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = toned(which);
        harness.state_mut().on = Some(PhotoModeRef::Tool {
            tool: "dynamic_range",
            mode: "agx_fit_to_photo",
        });
        harness.run();
        harness.snapshot(format!("agx-tones-pickers-{theme}"));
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

/// The board's B4: Lightness chosen, a pick made, the picker on: no warning shows.
#[test]
fn exposure_s_picker_on_at_lightness_after_a_pick() {
    photograph_target(1, 92.0, true, true, "exposure-lightness-picked");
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

/// Exposure's pick with these warnings.
fn a_pick(clipped: bool, short: bool, black: bool) -> Picked {
    use apertrust_tools::pick::{PickWarnings, Short};
    let mut reading = exposure_reading();
    let shown = reading.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings.clear();
    shown.warnings = PickWarnings {
        clipped,
        short: short.then_some(Short {
            exposure: 18.0,
            reached: 12.0,
            target: 50.0,
            black,
        }),
        declined: None,
    };
    let mut picked = Picked::default();
    picked.apply(Some(&reading));
    picked
}

/// The pick warnings (decision 88): nothing before a pick nor after one that went well;
/// each warning a line of its own, the clipped one first, its tooltip saying why, the
/// short one's adding the black moved where the pick moved it.
#[test]
fn exposure_s_pick_shows_its_warnings() {
    let harness = targeted(Picked::default());
    assert!(harness.query_by_label_contains("clipped").is_none());
    let harness = targeted(a_pick(false, false, false));
    assert!(harness.query_by_label_contains("clipped").is_none());
    assert!(harness.query_by_label_contains("Exposure at").is_none());
    let only = targeted(a_pick(true, false, false));
    let row = only.get_by_role_and_label(Role::Label, "The area has clipped pixels");
    // Under Exposure, above Black level correction and the Picker group.
    let exposure = only.get_by_role_and_label(Role::Slider, "Exposure");
    let black = only.get_by_role_and_label(Role::Slider, "Black level correction");
    assert!(exposure.rect().bottom() <= row.rect().top());
    assert!(row.rect().bottom() <= black.rect().top());
    let both = targeted(a_pick(true, true, true));
    let clipped = both.get_by_role_and_label(Role::Label, "The area has clipped pixels");
    let short = both.get_by_role_and_label(
        Role::Label,
        "Exposure at +18 EV: the area is L 12 %, not 50 %",
    );
    assert!(clipped.rect().top() < short.rect().top());
    assert_eq!(
        short.accesskit_node().description().as_deref(),
        Some("Exposure reached its end of +18 EV\nBlack level was moved to keep black below white")
    );
    assert_eq!(
        clipped.accesskit_node().description().as_deref(),
        Some("Its lightness reads low: pick an area with no clipped highlights")
    );
    // Taken away by an undo, as darktable's `gui_update` zeroes what a pick showed.
    let mut picked = a_pick(true, true, false);
    picked.sent(9, Picked::clears(&apertrust_engine::session::Command::Undo));
    assert!(picked.warnings("exposure").is_none());
}

/// A declined pick (darktable 5.8.0's near-black guard) says why on a line of its own,
/// naming the control it left, its tooltip what to do: the area too dark, or the target
/// black.
#[test]
fn exposure_s_declined_pick_says_why() {
    use apertrust_tools::pick::{Declined, PickWarnings};
    let cases = [
        (
            Declined::DarkArea,
            "The area is too dark: Exposure is unchanged",
            "Pick an area that is not black",
        ),
        (
            Declined::BlackTarget,
            "The target is black: Exposure is unchanged",
            "Choose a target lighter than L 0 %",
        ),
    ];
    for (declined, text, tip) in cases {
        let mut reading = exposure_reading();
        let shown = reading.tool.as_mut().unwrap().picked.as_mut().unwrap();
        shown.settings.clear();
        shown.warnings = PickWarnings {
            declined: Some(declined),
            ..PickWarnings::default()
        };
        let mut picked = Picked::default();
        picked.apply(Some(&reading));
        let harness = targeted(picked);
        let row = harness.get_by_role_and_label(Role::Label, text);
        assert_eq!(
            row.accesskit_node().description().as_deref(),
            Some(tip),
            "{declined:?}"
        );
        assert!(harness.query_by_label_contains("clipped").is_none());
    }
}

/// A new pick of the same picker with no warnings takes the shown ones away; another picker's
/// pick, the reference's, leaves them (decision 88).
#[test]
fn a_pick_with_no_warnings_takes_the_shown_ones_away() {
    let mut picked = a_pick(true, true, false);
    assert!(picked.warnings("exposure").is_some());
    let mut reference = exposure_reading();
    reference.mode = PhotoModeRef::Tool {
        tool: "exposure",
        mode: "reference",
    };
    reference.through = 4;
    let shown = reference.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings = vec![("reference_lightness", ControlValue::Number(40.0))];
    picked.apply(Some(&reference));
    assert!(picked.warnings("exposure").is_some());
    let mut none = exposure_reading();
    none.through = 5;
    let shown = none.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings.clear();
    picked.apply(Some(&none));
    assert!(picked.warnings("exposure").is_none());
}

/// Exposure's manual page after a pick, in each theme (the board's warning variants), on a
/// colour raw with a camera bias and a held-back exposure and the picker on: with the
/// clipped warning, short with the black moved, and both.
fn photograph_pick_warnings(clipped: bool, short: bool, name: &str) {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = targeted_with(
            a_pick(clipped, short, short),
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
fn exposure_s_pick_warning_of_clipped_pixels() {
    photograph_pick_warnings(true, false, "exposure-pick-warning-clipped");
}

#[test]
fn exposure_s_pick_warning_short() {
    photograph_pick_warnings(false, true, "exposure-pick-warning-short");
}

#[test]
fn exposure_s_pick_warnings_clipped_and_short() {
    photograph_pick_warnings(true, true, "exposure-pick-warning-both");
}

/// The settings with Picker target at Reference, and the reference at `lightness`
/// measured on `photo`, or none.
fn referenced(reference: Option<(f32, &str)>) -> ToolSettings {
    let mut settings = ToolSettings::default();
    settings.set("exposure", "picker_target", ControlValue::Choice(2));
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
            Some(Change::PhotoMode {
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
    settings.set("exposure", "picker_target", ControlValue::Choice(2));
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
            values: &["reference_lightness"],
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
        state.on = measuring.then_some(PhotoModeRef::Tool {
            tool: "exposure",
            mode: "reference",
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

/// The board's B8: Exposure's picker on, matching the reference, a pick made.
#[test]
fn exposure_s_picker_matching_a_reference() {
    let settings = referenced(Some((62.0, REFERENCE_PHOTO)));
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = targeted_with(a_pick(false, false, false), which, settings.clone());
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

/// A picker's button shows the icon of its cursor in the well where the picker has a cursor,
/// its own where it declares one (`Picker::icon`), else the pipette: the button and the
/// cursor are two doors to one picker (decision 104).
#[test]
fn a_picker_s_button_shows_its_cursor_s_icon_else_the_pipette() {
    use apertrust_tools::processing::levels::{FIT_AREA, Levels};
    use apertrust_tools::processing::white_balance::WhiteBalance;
    use apertrust_ui::Icon;

    let cases: [(&dyn ProcessingTool, &'static str, Icon); 11] = [
        (&WhiteBalance, "spot", Icon::PickWhiteBalance),
        (&Exposure, "exposure", Icon::PickExposure),
        (&Exposure, "reference", Icon::PickExposureReference),
        (&ColourCalibration, "light", Icon::PickColourCalibration),
        (&ColourBalance, "global_hue", Icon::PickColourBalanceGlobal),
        (
            &ColourBalance,
            "shadows_hue",
            Icon::PickColourBalanceShadows,
        ),
        (
            &ColourBalance,
            "mid_tones_hue",
            Icon::PickColourBalanceMidTones,
        ),
        (
            &ColourBalance,
            "highlights_hue",
            Icon::PickColourBalanceHighlights,
        ),
        // No cursor: the pipette.
        (&ColourBalance, "white_point", Icon::Pick),
        (&Sample, "brightness", Icon::Pick),
        // Its own icon, and no cursor.
        (&Levels, FIT_AREA, Icon::PickArea),
    ];
    let mut harness = harness().build_ui_state(
        move |ui, shown: &mut Vec<Icon>| {
            let ctx = ui.ctx().clone();
            let words = translator(&ctx);
            let groups = |_: &str| GROUP_OPEN;
            shown.clear();
            for (tool, id, _) in cases {
                let state = untouched(tool);
                let pickers = Pickers {
                    drawn: &["sample", "exposure", "white_balance", "colour_calibration"]
                        .into_iter()
                        .chain(["colour_balance", "levels"])
                        .collect::<Vec<_>>(),
                    ..Pickers::NONE
                };
                let page = Page {
                    words: &words,
                    tool,
                    state: &state,
                    editable: true,
                    groups: &groups,
                    pickers: &pickers,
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
                    image: &apertrust_plugin::ImageContext::full(8, 8),
                    zone_at: Default::default(),
                };
                let (_, button) = page.button(&ctx, id).expect("the picker is drawn");
                shown.push(button.icon);
            }
        },
        Vec::new(),
    );
    harness.run();
    let expected: Vec<Icon> = cases.iter().map(|case| case.2).collect();
    assert_eq!(harness.state(), &expected);
}
