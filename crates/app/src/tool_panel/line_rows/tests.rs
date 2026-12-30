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

use super::{action_writes, published};
use crate::mirror::pending::values;
use crate::testing::actions::registry;
use crate::testing::tool_panel::{THEMES, Toned, panel, set, toned, untouched};
use crate::tool_panel::header::Head;
use crate::tool_panel::picker_rows::Pickers;
use crate::tool_panel::processing::section;
use crate::tool_panel::*;
use apertrust_engine::session::{PhotoModeRef, ReadoutState, ToolState};
use apertrust_operations::OPERATIONS;
use apertrust_plugin::ImageContext;
use apertrust_tools::pick::Readout;
use apertrust_tools::processing::dynamic_range::DynamicRange;
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::tone_equalizer::{self, ToneEqualizer};
use apertrust_tools::testing;
use apertrust_tools::{ProcessingDefinition, ProcessingTool, PublishedValues};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme, theme};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A button's writes, one change: the one control it writes, or each of several; none
/// on a photo open for viewing only, nor for a tool or action there is not.
#[test]
fn a_button_s_writes_are_one_change() {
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
    let values = Orientation.defaults(&image, &Base::new(OPERATIONS, &image));
    let orientation: &[&dyn ProcessingTool] = &[&Orientation];
    let writes = |tools, tool, action, view_only| {
        action_writes(tools, &[], tool, action, &values, &image, view_only)
    };
    let rotated = writes(orientation, "orientation", "rotate_90_clockwise", false);
    let [(tool, rotated)] = &rotated[..] else {
        panic!("{rotated:?}");
    };
    assert_eq!(*tool, "orientation");
    assert_eq!(
        rotated.iter().collect::<Vec<_>>(),
        [("transform", &ControlValue::Choice(6))]
    );
    assert!(writes(orientation, "orientation", "rotate_90_clockwise", true).is_empty());
    assert!(writes(orientation, "orientation", "spin", false).is_empty());
    assert!(writes(orientation, "exposure", "rotate_90_clockwise", false).is_empty());
    let twice = writes(&[&Twice], "orientation", "rotate_90_clockwise", false);
    let written: Vec<&str> = twice[0].1.iter().map(|(control, _)| control).collect();
    assert_eq!(written, ["first", "second"]);
}

/// Orientation's page as darktable draws it, less its guides widget: the transform label
/// with darktable's four buttons inline, each named. A button reports its action on the
/// values shown, which the tool turns as darktable's `do_rotate` does; a double-click on
/// the label, or Delete on it focused, resets.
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
    assert!(harness.query_by_label("Show guides").is_none());

    harness.get_by_label("Rotate 90° clockwise").click();
    harness.run();
    let changes = std::mem::take(&mut harness.state_mut().changes);
    let [
        Change::Action {
            tool: "orientation",
            action: "rotate_90_clockwise",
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
        .action("rotate_90_clockwise", values, &read, &image)
        .unwrap();
    assert_eq!(
        writes.get("transform"),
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
        tool: "orientation",
        control: "transform",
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

/// Set from above's writes as the app sends them: every control it writes, in one
/// `SetControls`, one change and one history step.
#[test]
fn copy_from_before_is_sent_as_one_change() {
    let mut values = values(&untouched(&DynamicRange));
    values.set("agx_red_fade", ControlValue::Number(20.0));
    let image = testing::image();
    let writes = action_writes(
        &[&DynamicRange],
        &[],
        "dynamic_range",
        "agx_copy_from_before",
        &values,
        &image,
        false,
    );
    let [("dynamic_range", writes)] = &writes[..] else {
        panic!("{writes:?}");
    };
    assert_eq!(writes.iter().count(), 8);
    assert_eq!(
        writes.get("agx_red_restore"),
        Some(&ControlValue::Number(20.0))
    );
    // Nothing on a photo open for viewing only.
    let viewing = action_writes(
        &[&DynamicRange],
        &[],
        "dynamic_range",
        "agx_copy_from_before",
        &values,
        &image,
        true,
    );
    assert!(viewing.is_empty());
}

/// AgX's Colours tab in `which`, its changes shown as the app's mirror
/// shows them.
fn primaried(which: Builtin) -> Harness<'static, Toned> {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 1000.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, toned: &mut Toned| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                let mut panels = Panels::default();
                panels.apply(&Change::Tab {
                    tool: "dynamic_range",
                    tab: 1,
                });
                let changes = section(
                    ui,
                    registry(),
                    &DynamicRange,
                    &untouched(&DynamicRange),
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &panels,
                    &|_: &str| true,
                    apertrust_ui::components::ShownAs::Sliders,
                    true,
                    None,
                    &Pickers::NONE,
                    &crate::readouts::Readouts::default(),
                    apertrust_ui::components::Scale::Linear,
                    &ImageContext::full(8, 8),
                    None,
                );
                toned.changes.extend(changes);
            },
            Toned {
                on: None,
                changes: Vec::new(),
                state: untouched(&DynamicRange),
            },
        );
    harness.run();
    harness
}

/// Colour style is a list on Colours, darktable's Reset primaries items in its order, its
/// row naming the option the values hold; choosing Smooth sends it as one change, one
/// history step, for the session to write.
#[test]
fn colour_style_lists_the_three_options_and_choosing_one_sends_it() {
    let mut harness = primaried(Builtin::Dark);
    // At the defaults it shows Default.
    let row = harness.get_by_role_and_label(Role::ComboBox, "Colour style");
    assert_eq!(
        row.accesskit_node().value().as_deref(),
        Some("Blender-like")
    );
    row.click();
    harness.run();
    let items: Vec<String> = harness
        .get_all_by_role(Role::MenuItemCheckBox)
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(items, ["Blender-like", "Smooth", "Unmodified"]);
    harness.get_by_label("Smooth").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ApplyPreset {
            tool: "dynamic_range",
            preset: "agx_colour_style",
            option: "smooth".to_owned()
        }]
    );
}

/// AgX's Colours tab, Colour style and Copy from before at Reverse all's end, in each
/// theme, and Colour style's list open in the dark one.
#[test]
fn agx_s_colours() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, theme) in THEMES {
        let mut harness = primaried(which);
        harness.snapshot(format!("agx-colours-{theme}"));
        results.extend_harness(&mut harness);
    }
    let mut harness = primaried(Builtin::Dark);
    harness
        .get_by_role_and_label(Role::ComboBox, "Colour style")
        .click();
    harness.run();
    harness.snapshot("agx-colours-style-dark");
    results.extend_harness(&mut harness);
}

/// Match Exposure reads Exposure's effective exposure as the panel shows Exposure, and
/// sets the range from it as darktable's read exposure does: with Exposure at +1 EV and
/// Compensate camera exposure on, on a photo whose camera biased it +0.7 EV, from 0.3 EV,
/// one change. It has no button on the page: it is run from ⋯.
#[test]
fn match_exposure_sets_the_range_from_exposure_s_effective_exposure() {
    let mut image = testing::image();
    let camera = image.camera.as_mut().unwrap();
    camera.exposure_bias = 0.7;
    camera.highlight_preservation = 0.0;
    let mut exposure = untouched(&Exposure);
    set(&mut exposure, "exposure", ControlValue::Number(1.0), None);
    set(
        &mut exposure,
        "undo_exposure_compensation",
        ControlValue::Bool(true),
        None,
    );
    let states = [untouched(&DynamicRange), exposure];
    let tools: &[&dyn ProcessingTool] = &[&DynamicRange, &Exposure];
    let read = published(
        tools,
        &states,
        "dynamic_range",
        "agx_match_exposure",
        &image,
    );
    let fact = apertrust_tools::Published {
        tool: "exposure",
        id: "effective_exposure",
    };
    let e = read.get(&fact).unwrap();
    assert!((e - 0.3).abs() < 1e-6, "{e}");
    let values = values(&states[0]);
    let writes = action_writes(
        tools,
        &states,
        "dynamic_range",
        "agx_match_exposure",
        &values,
        &image,
        false,
    );
    let scaling = 1.0 + values.number("agx_fit_margin") / 100.0;
    let black = (-8.0 + 0.5 * e) * scaling;
    let white = ((4.0 + 0.8 * f64::from(e)) * f64::from(scaling)) as f32;
    let mut expected = apertrust_tools::Controls::new();
    expected.set("agx_black_point", ControlValue::Number(black));
    expected.set("agx_white_point", ControlValue::Number(white));
    assert_eq!(writes, [("dynamic_range", expected)]);
    // Only what an action declares it reads: nothing for Copy from before.
    let none = published(
        tools,
        &states,
        "dynamic_range",
        "agx_copy_from_before",
        &image,
    );
    assert_eq!(none, PublishedValues::new());

    let harness = toned(Builtin::Dark);
    assert!(harness.query_by_label("Match Exposure").is_none());
}

/// In Automatic mode Match Exposure reads the exposure automatic mode computed, as the
/// session reports it with Exposure's values, darktable 5.8.0's (commit fbb22cc0c8): 0
/// while none is reported, whatever Exposure holds, then the one reported, and the range
/// set from it, through the path a press of the action takes.
#[test]
fn in_automatic_mode_match_exposure_reads_the_exposure_computed() {
    use apertrust_engine::session::ComputedState;
    let image = testing::image();
    let tools: &[&dyn ProcessingTool] = &[&DynamicRange, &Exposure];
    let fact = apertrust_tools::Published {
        tool: "exposure",
        id: "effective_exposure",
    };
    let cases = [(None, 0.0), (Some(1.25), 1.25), (Some(-2.5), -2.5)];
    for (reported, expected) in cases {
        let mut exposure = untouched(&Exposure);
        set(&mut exposure, "mode", ControlValue::Choice(1), None);
        set(&mut exposure, "exposure", ControlValue::Number(1.0), None);
        exposure.computed = vec![ComputedState {
            id: "computed_exposure",
            value: reported,
        }];
        let states = [untouched(&DynamicRange), exposure];
        let read = published(
            tools,
            &states,
            "dynamic_range",
            "agx_match_exposure",
            &image,
        );
        assert_eq!(read.get(&fact), Some(expected), "{reported:?}");
        let values = values(&states[0]);
        let writes = action_writes(
            tools,
            &states,
            "dynamic_range",
            "agx_match_exposure",
            &values,
            &image,
            false,
        );
        let scaling = 1.0 + values.number("agx_fit_margin") / 100.0;
        let black = (-8.0 + 0.5 * expected) * scaling;
        let white = ((4.0 + 0.8 * f64::from(expected)) * f64::from(scaling)) as f32;
        let mut written = apertrust_tools::Controls::new();
        written.set("agx_black_point", ControlValue::Number(black));
        written.set("agx_white_point", ControlValue::Number(white));
        assert_eq!(writes, [("dynamic_range", written)], "{reported:?}");
    }
}

/// A tool that is off publishes nothing, as darktable's `dt_dev_exposure_get_effective_exposure`
/// looks only at an exposure instance that is on: Match Exposure reads Exposure's exposure as
/// 0 and sets the range from 0 EV with Exposure off, in manual mode at +2 EV and in Automatic
/// mode with an exposure computed, and from the value with it on, through the path a press of
/// the action takes.
#[test]
fn match_exposure_reads_0_with_exposure_off() {
    use apertrust_engine::session::ComputedState;
    let image = testing::image();
    let tools: &[&dyn ProcessingTool] = &[&DynamicRange, &Exposure];
    let fact = apertrust_tools::Published {
        tool: "exposure",
        id: "effective_exposure",
    };
    // (Automatic, on, the exposure it publishes or None, the one Match Exposure reads)
    let cases = [
        (false, true, Some(2.0), 2.0),
        (false, false, None, 0.0),
        (true, true, Some(1.25), 1.25),
        (true, false, None, 0.0),
    ];
    for (automatic, on, published_as, read_as) in cases {
        let mut exposure = untouched(&Exposure);
        set(&mut exposure, "exposure", ControlValue::Number(2.0), None);
        if automatic {
            set(&mut exposure, "mode", ControlValue::Choice(1), None);
            exposure.computed = vec![ComputedState {
                id: "computed_exposure",
                value: Some(1.25),
            }];
        }
        exposure.enabled = on;
        let states = [untouched(&DynamicRange), exposure];
        let read = published(
            tools,
            &states,
            "dynamic_range",
            "agx_match_exposure",
            &image,
        );
        let label = format!("automatic {automatic}, on {on}");
        assert_eq!(read.get(&fact), published_as, "{label}");
        let values = values(&states[0]);
        let writes = action_writes(
            tools,
            &states,
            "dynamic_range",
            "agx_match_exposure",
            &values,
            &image,
            false,
        );
        let scaling = 1.0 + values.number("agx_fit_margin") / 100.0;
        let black = (-8.0 + 0.5 * read_as) * scaling;
        let white = ((4.0 + 0.8 * f64::from(read_as)) * f64::from(scaling)) as f32;
        let mut written = apertrust_tools::Controls::new();
        written.set("agx_black_point", ControlValue::Number(black));
        written.set("agx_white_point", ControlValue::Number(white));
        assert_eq!(writes, [("dynamic_range", written)], "{label}");
    }
}

/// On AgX's Tones tab, Tab meets Fit to photo's picker and no button for Match Exposure
/// after it: the next stop is Contrast's, the first slider under the line.
#[test]
fn tab_meets_fit_to_photo_s_picker_then_contrast() {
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
        .position(|label| label == "Fit to photo: pick from the photo")
        .unwrap_or_else(|| panic!("{met:?}"));
    assert!(met[at + 1].ends_with("contrast"), "{met:?}");
    assert!(
        !met.iter().any(|label| label == "Match Exposure"),
        "{met:?}"
    );
}

/// The Tone Equalizer's line under the bands (decision 139): Zone and Change as its
/// photo mode's reading reports them while Adjust on the photo is on, each at a fixed
/// place, so Change stays where it is as Zone's number changes; their dash while the mode
/// is off, whatever an earlier reading said, and while it is on and nothing is read; then
/// the mode's button, which the sliders' view shows alone.
#[test]
fn the_tone_equalizer_s_line_shows_zone_and_change_of_its_photo_mode() {
    let mode = PhotoModeRef::Tool {
        tool: "tone_equalizer",
        mode: tone_equalizer::ADJUST_ON_THE_PHOTO,
    };
    let ev = |value| {
        Some(Readout {
            text: "ev",
            value: Some(value),
            swatch: None,
        })
    };
    let reported = |zone, change| {
        vec![
            ReadoutState {
                id: tone_equalizer::ZONE,
                readout: ev(zone),
            },
            ReadoutState {
                id: tone_equalizer::CHANGE,
                readout: ev(change),
            },
        ]
    };
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.state_mut().shown = apertrust_ui::components::ShownAs::Graph;
    harness.run();
    let left = |harness: &Harness<'_, _>, label: &str| harness.get_by_label(label).rect();
    // Off: the dash, whatever readings the panel was handed.
    harness.state_mut().mode_readouts = reported(-6.3, 0.4);
    harness.run();
    let zone = left(&harness, "Zone –");
    let change = left(&harness, "Change –");
    assert!(zone.right() <= change.left(), "{zone:?} {change:?}");
    let button = harness.get_by_role_and_label(Role::Button, "Adjust on the photo");
    assert!(change.right() <= button.rect().left());
    // On, read: Zone and Change in the language's numbers, Change at the same place for
    // any Zone.
    harness.state_mut().on = Some(mode);
    harness.run();
    let placed = left(&harness, "Change +0.40 EV").left();
    harness.get_by_label("Zone −6.3 EV");
    harness.state_mut().mode_readouts = reported(-12.0, -1.25);
    harness.run();
    harness.get_by_label("Zone −12.0 EV");
    assert_eq!(left(&harness, "Change −1.25 EV").left(), placed);
    // A positive zone carries its sign, as darktable's "%+.1f EV".
    harness.state_mut().mode_readouts = reported(0.5, 0.0);
    harness.run();
    harness.get_by_label("Zone +0.5 EV");
    harness.get_by_label("Change +0.00 EV");
    // On with nothing read: the dash again.
    harness.state_mut().mode_readouts = vec![
        ReadoutState {
            id: tone_equalizer::ZONE,
            readout: None,
        },
        ReadoutState {
            id: tone_equalizer::CHANGE,
            readout: None,
        },
    ];
    harness.run();
    harness.get_by_label("Zone –");
    harness.get_by_label("Change –");
    // The sliders' view has the button alone.
    harness.state_mut().shown = apertrust_ui::components::ShownAs::Sliders;
    harness.run();
    assert!(harness.query_by_label("Zone –").is_none());
    assert!(harness.query_by_label("Change –").is_none());
    harness.get_by_role_and_label(Role::Button, "Adjust on the photo");
}

/// A View end item, the Tone Equalizer's Show zones, the eye on the Zones group's header,
/// closed: drawn disabled while its tool is off, pressed it asks for its view, and pressed
/// again while on it asks for none (decision 107), never opening or closing the group.
#[test]
fn show_zones_asks_for_its_view_and_again_for_none() {
    let press = |state: ToolState| {
        let mut harness = panel(&ToneEqualizer, state);
        // Tall enough for the whole page, the group's header at its foot.
        harness.set_size(egui::vec2(400.0, 900.0));
        harness.run();
        harness.run();
        harness.state_mut().changes.clear();
        let show = harness.get_by_label("Show zones");
        let disabled = show.accesskit_node().is_disabled();
        show.click();
        harness.run();
        (disabled, harness.state().changes.clone())
    };
    let off = untouched(&ToneEqualizer);
    assert_eq!(press(off.clone()), (true, Vec::new()));
    let on = ToolState {
        enabled: true,
        off: false,
        ..off
    };
    let asked = |view| Change::View {
        tool: "tone_equalizer",
        view,
    };
    assert_eq!(press(on.clone()), (false, vec![asked(Some("zones"))]));
    let shown = ToolState {
        view: Some("zones"),
        ..on
    };
    assert_eq!(press(shown), (false, vec![asked(None)]));
}

/// The Tone Equalizer's graph marks the zone its photo mode reads: a dashed line in the
/// accent across the graph, none while nothing is read.
#[test]
fn the_tone_equalizer_s_graph_marks_the_zone_its_photo_mode_reads() {
    let accent = apertrust_ui::Theme::default().colors.accent;
    let dashes = |harness: &Harness<'_, _>| {
        let mut dashes = 0;
        let mut count = |shape: &egui::Shape| {
            if matches!(shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == accent) {
                dashes += 1;
            }
        };
        for clipped in &harness.output().shapes {
            match &clipped.shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(&mut count),
                shape => count(shape),
            }
        }
        dashes
    };
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.state_mut().shown = apertrust_ui::components::ShownAs::Graph;
    harness.run();
    assert_eq!(dashes(&harness), 0);
    harness.state_mut().mode_reading =
        Some(apertrust_ui::components::EqualizerReading { zone: -3.5 });
    harness.run();
    assert!(dashes(&harness) > 0);
}
