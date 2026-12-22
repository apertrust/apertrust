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

//! The fixtures the tests of the Tools panel's files share: a processing tool's section
//! drawn as the app draws it, its values changed as the mirror shows them, and its
//! state as the session reports it on the sample photo; and Exposure's picker reading,
//! which the pickers' tests share with them.

use crate::mirror::pending::{Pending, values};
use crate::testing::actions::registry;
use crate::tool_panel::header::Head;
use crate::tool_panel::picker_rows::{PICKING, Pickers};
use crate::tool_panel::processing::section;
use crate::tool_panel::{Change, GROUP_OPEN, Panels};
use apertrust_engine::session::{
    ActionState, ControlState, ControlValue, CoordinateState, Mark, PhotoModeRef, PresetState,
    ToolState, UnavailableState, WarningState,
};
use apertrust_plugin::ImageContext;
use apertrust_tools::Controls;
use apertrust_tools::processing::dynamic_range::DynamicRange;
use apertrust_tools::processing::vignetting::Vignetting;
use apertrust_tools::testing::{self, Sample};
use apertrust_tools::{
    ChoiceStyle, ControlKind, Moment, ProcessingDefinition, ProcessingTool, Row, Slider,
    ToolDefinition, check,
};
use apertrust_ui::components::Marker;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme, popup, theme};
use eframe::egui;
use egui::accesskit::Role;
use egui::pos2;
use egui_kittest::Harness;
use std::collections::BTreeMap;

/// The point `at` of the way along a slider's `track`, as the marker travels it: short of
/// each end by the marker's stop in Standard's sizes (decision 75).
pub(crate) fn along(track: egui::Rect, at: f32) -> egui::Pos2 {
    let travel = Marker::default().travel(track.x_range(), &Theme::default().sizes);
    pos2(travel.min + travel.span() * at, track.center().y)
}

/// A tool's controls at their definition's defaults, as the session reports them
/// for an untouched photo, the sample photo.
pub(crate) fn untouched(tool: &dyn ProcessingTool) -> ToolState {
    let definition = tool.definition();
    let mut state = ToolState {
        tool: definition.tool.id,
        always_on: definition.always_on,
        off: definition.switched,
        enabled: !definition.switched,
        edited: false,
        hidden: false,
        view: None,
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
        turned: false,
        stage: None,
        worked: Vec::new(),
        unavailable: Vec::new(),
    };
    state.presets = presets(tool, &state, &testing::image());
    report_availability(tool, &mut state);
    report_readouts(tool, &mut state);
    report_worked(tool, &mut state);
    state
}

/// Each value the tool's lines of fields work out as the session reports it for the
/// values `state` shows on the sample photo.
pub(crate) fn report_worked(tool: &dyn ProcessingTool, state: &mut ToolState) {
    let (image, values) = (testing::image(), values(state));
    state.worked = (tool.definition().worked())
        .map(|id| apertrust_engine::session::WorkedState {
            id,
            value: tool.worked(id, &values, &image),
        })
        .collect();
}

/// Each readout of the tool's lines as the session reports it with its state for the
/// values `state` shows on the sample photo: none of a photo mode's reading.
pub(crate) fn report_readouts(tool: &dyn ProcessingTool, state: &mut ToolState) {
    let (image, values) = (testing::image(), values(state));
    state.readouts = (tool.definition().value_readouts())
        .map(|readout| apertrust_engine::session::ReadoutState {
            id: readout.id,
            readout: tool.readout(readout.id, &values, &image, None),
        })
        .collect();
}

/// Each control's availability as the session reports it for the values `state`
/// shows on the sample photo: what the tool says, never for a control not ported.
pub(crate) fn report_availability(tool: &dyn ProcessingTool, state: &mut ToolState) {
    let (image, values) = (testing::image(), values(state));
    for (control, shown) in tool.definition().controls.iter().zip(&mut state.controls) {
        shown.available = !control.unported && tool.available(control.id, &values, &image);
    }
    state.warnings = warnings(tool, &values, &image);
    state.actions = actions(tool, &values, &image);
}

/// Each warning of the tool, at a slider's end or on a warning line, with whether it is on
/// for `values` on `image`, as the session reports them (decisions 27 and 107).
fn warnings(
    tool: &dyn ProcessingTool,
    values: &Controls,
    image: &ImageContext,
) -> Vec<WarningState> {
    (tool.definition().warnings().into_iter())
        .map(|id| WarningState {
            id,
            on: tool.warning(id, values, image),
        })
        .collect()
}

/// Each action at the tool's rows' ends, then each of its pickers, with whether it can run
/// for `values` on `image`, as the session reports them (decisions 27 and 107).
fn actions(tool: &dyn ProcessingTool, values: &Controls, image: &ImageContext) -> Vec<ActionState> {
    let definition = tool.definition();
    let pickers = definition.pickers.iter().map(|picker| (picker.id, false));
    (definition.action_ids().into_iter().chain(pickers))
        .map(|(id, unported)| ActionState {
            id,
            available: !unported && tool.available(id, values, image),
            on: None,
        })
        .collect()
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
/// session reports them for `image`, by default the sample photo, which records no
/// exposure bias and no ISO.
fn presets(tool: &dyn ProcessingTool, state: &ToolState, image: &ImageContext) -> Vec<PresetState> {
    let image = image.clone();
    let values = values(state);
    tool.definition()
        .preset_rows
        .iter()
        .map(|row| {
            let listed = if row.listed {
                tool.listed(row.id, &values, &image)
            } else {
                Vec::new()
            };
            // As the session reports it: a heading only over options listed.
            let heading = (row.listed && !listed.is_empty())
                .then(|| tool.listed_heading(row.id, &image))
                .flatten();
            PresetState {
                preset: row.id,
                matching: tool.matching(row.id, &values, &image),
                // As the session lists them: an option that turns a picker on among them,
                // and one the tool's memory as the photo opens gives.
                available: row
                    .options
                    .iter()
                    .copied()
                    .filter(|option| {
                        let memory =
                            tool.remember(Moment::Opened, &Controls::new(), &values, &image);
                        let picks = (row.pickers.iter())
                            .find(|(id, _)| id == option)
                            .map(|&(_, picker)| tool.available(picker, &values, &image));
                        picks.unwrap_or_else(|| {
                            tool.preset(row.id, option, &image).is_some()
                                || tool.recall(row.id, option, &memory, &image).is_some()
                        })
                    })
                    .collect(),
                listed: listed.clone(),
                listed_unavailable: (listed.into_iter())
                    .filter(|listed| tool.preset(row.id, &listed.id, &image).is_none())
                    .map(|listed| listed.id)
                    .collect(),
                custom: None,
                heading,
            }
        })
        .collect()
}

/// The sample photo of a camera whose list of white balance presets holds a Daylight and a
/// Cloudy, each with an entry at the tuning 0.
pub(crate) fn preset_photo() -> ImageContext {
    use apertrust_plugin::WhiteBalancePreset;
    let mut image = testing::image();
    let camera = image.camera.as_mut().expect("a raw's");
    camera.make = "Sony".to_owned();
    camera.model = "ILCE-7RM5".to_owned();
    let preset = |name: &str, channels| WhiteBalancePreset {
        name: name.to_owned(),
        tuning: 0,
        channels,
    };
    camera.white_balance_presets = vec![
        preset("daylight", [2.1, 1.0, 1.6, 0.0]),
        preset("cloudy", [2.3, 1.0, 1.4, 0.0]),
    ]
    .into();
    image
}

/// White balance as the session reports it on `image`, as shot, its coefficients the
/// photo's own, with the controls of `set` changed: on [`preset_photo`] its Light lists
/// the camera's two presets; on a photo whose Colour calibration sets the light, it is
/// handed over (decision 27).
pub(crate) fn white_balance_on(image: &ImageContext, set: &[(&str, ControlValue)]) -> ToolState {
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let image = image.clone();
    let mut state = untouched(&WhiteBalance);
    for (control, value) in WhiteBalance.defaults(&image).iter() {
        self::set(&mut state, control, value.clone(), None);
    }
    for (control, value) in set {
        self::set(&mut state, control, value.clone(), None);
    }
    on_photo(&WhiteBalance, &mut state, &image);
    state.presets = presets(&WhiteBalance, &state, &image);
    state
}

/// AgX as the session reports it on the sample photo with the controls of `set` changed,
/// its Colour style row reading what they hold.
pub(crate) fn agx_holding(set: &[(&str, ControlValue)]) -> ToolState {
    let image = testing::image();
    let mut state = untouched(&DynamicRange);
    for (control, value) in set {
        self::set(&mut state, control, value.clone(), None);
    }
    state.presets = presets(&DynamicRange, &state, &image);
    state
}

/// The sample photo with a camera bias of −⅔ EV and 1 EV held back by a
/// highlight-preserving mode, which Exposure's camera rows act on (decision 88).
pub(crate) fn camera_photo() -> ImageContext {
    let mut image = testing::image();
    let camera = image.camera.as_mut().expect("a raw's");
    camera.exposure_bias = -2.0 / 3.0;
    camera.highlight_preservation = 1.0;
    image
}

/// `state` as the session reports it on `image`: each row shown or hidden, the values
/// after their labels, what each can change and the warnings on, as the tool says for
/// that photo.
pub(crate) fn on_photo(tool: &dyn ProcessingTool, state: &mut ToolState, image: &ImageContext) {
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
    for coordinate in &mut state.views {
        coordinate.available = tool.available(coordinate.coordinate, &values, image);
    }
    state.actions = actions(tool, &values, image);
    state.warnings = warnings(tool, &values, image);
    // Why each control, coordinate and picker that can change nothing cannot, where the
    // tool says (decision 27).
    let refused = (state.controls.iter())
        .filter(|shown| !shown.available)
        .map(|shown| shown.control)
        .chain(
            (state.views.iter())
                .filter(|s| !s.available)
                .map(|s| s.coordinate),
        )
        .chain(
            (state.actions.iter())
                .filter(|s| !s.available)
                .map(|s| s.id),
        );
    state.unavailable = refused
        .filter_map(|id| {
            let why = tool.unavailable(id, &values, image)?;
            Some(UnavailableState { id, why })
        })
        .collect();
}

pub(crate) fn set(state: &mut ToolState, id: &str, value: ControlValue, mark: Option<Mark>) {
    let shown = state.controls.iter_mut().find(|c| c.control == id).unwrap();
    shown.value = value;
    shown.mark = mark;
    state.edited = state.controls.iter().any(|c| c.value != c.default);
}

/// One tool's section and what it reported, its values changed as the app's mirror
/// shows them before the engine reports ([`Pending::show`]), an option of a preset row
/// applied and its preset rows reported each frame as the session would, its groups
/// opened and closed as the app's shell keeps them.
pub(crate) struct Panel {
    pub(crate) tool: &'static dyn ProcessingTool,
    pub(crate) state: ToolState,
    pub(crate) open: bool,
    pub(crate) panels: Panels,
    /// What the engine measured of the photo for the tool's page, as the mirror keeps it.
    pub(crate) readouts: crate::readouts::Readouts,
    pub(crate) groups: BTreeMap<&'static str, bool>,
    /// How its tabs with two views show, as the app's shell keeps it.
    pub(crate) shown: apertrust_ui::components::ShownAs,
    pub(crate) changes: Vec<Change>,
    /// The picker on, and why the pickers cannot be pressed.
    pub(crate) on: Option<PhotoModeRef>,
    /// The readouts of the reading of the photo mode on, as the session reports them.
    pub(crate) mode_readouts: Vec<apertrust_engine::session::ReadoutState>,
    /// The zone that reading shows at its place, which the graph marks.
    pub(crate) mode_reading: Option<apertrust_ui::components::EqualizerReading>,
    /// What the tools' picks showed, as the app keeps it.
    pub(crate) picked: crate::pickers::Picked,
    pub(crate) why: Option<&'static str>,
    /// ⋯'s entries, as the shell gives them; none by default.
    pub(crate) options: Vec<popup::Entry>,
    /// Whether the photo takes edits; true by default.
    pub(crate) editable: bool,
    /// The photo's image context, which the session reports the preset rows on and the
    /// pending display reads; the sample photo by default.
    pub(crate) image: ImageContext,
}

pub(crate) fn panel(
    tool: &'static dyn ProcessingTool,
    state: ToolState,
) -> Harness<'static, Panel> {
    harness()
        .with_size(egui::vec2(400.0, 300.0))
        // Frames a sixtieth of a second apart, so two clicks make a double-click.
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, panel: &mut Panel| {
                panel.state.presets = presets(panel.tool, &panel.state, &panel.image);
                let groups = |group: &str| panel.groups.get(group).copied().unwrap_or(GROUP_OPEN);
                // Sample's pickers, White balance's, at the end of Light, Curves' and Levels'.
                let pickers = Pickers {
                    drawn: &["sample", "white_balance", "curves", "levels"],
                    on: panel.on,
                    readouts: &panel.mode_readouts,
                    reading: panel.mode_reading,
                    enabled: panel.why.is_none(),
                    why: panel.why,
                    picked: &panel.picked,
                    ..Pickers::NONE
                };
                let changes = section(
                    ui,
                    registry(),
                    panel.tool,
                    &panel.state,
                    Head {
                        open: panel.open,
                        options: panel.options.clone(),
                        enabled: true,
                        unready: crate::auto_adjust::unready(
                            panel.tool,
                            &values(&panel.state),
                            &panel.image,
                            &[],
                            &panel.readouts.of(panel.tool.definition().tool.id),
                        ),
                        ..Head::default()
                    },
                    &panel.panels,
                    &groups,
                    panel.shown,
                    panel.editable,
                    None,
                    &pickers,
                    &panel.readouts,
                    apertrust_ui::components::Scale::Linear,
                    &panel.image,
                    None,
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
                        pending.show(panel.tool, &mut panel.state, &panel.image);
                    }
                    match change {
                        Change::Group { group, .. } => {
                            let open = panel.groups.entry(group).or_insert(GROUP_OPEN);
                            *open = !*open;
                        }
                        Change::ShowAs { shown, .. } => panel.shown = *shown,
                        Change::ApplyPreset { preset, option, .. } => {
                            let image = panel.image.clone();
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
                            // The controls the option writes, some or all of the row's.
                            for (control, value) in values.iter() {
                                set(&mut panel.state, control, value.clone(), Some(Mark::Kept));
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
                readouts: Default::default(),
                groups: BTreeMap::new(),
                shown: Default::default(),
                changes: Vec::new(),
                on: None,
                mode_readouts: Vec::new(),
                mode_reading: None,
                picked: crate::pickers::Picked::new(),
                why: None,
                options: Vec::new(),
                editable: true,
                image: testing::image(),
            },
        )
}

/// Sample's section open on its Shape tab, where its Midtones group is.
pub(crate) fn shape(state: ToolState) -> Harness<'static, Panel> {
    let mut harness = panel(&Sample, state);
    harness.state_mut().panels.apply(&Change::Tab {
        tool: "sample",
        tab: 1,
    });
    harness.run();
    harness
}

/// Sample's Midtones group's row. Sample has no messages, so its words are its
/// message ids.
pub(crate) const MIDTONES: &str = "tool-sample-collapsible-midtones";

/// The method's list, and Sample's bias slider while it shows.
pub(crate) const METHOD: &str = "tool-sample-control-method-full";

/// Twin's coordinates as `state` shows them, by view: its pair's, then its mix's.
pub(crate) fn twin_views(state: &ToolState) -> [[f32; 2]; 2] {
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

/// The rows of Vignetting's page that hold a value, by their full names and roles, in
/// darktable's order.
pub(crate) const VIGNETTING: [(&str, Role); 10] = [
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
pub(crate) fn vignetting(state: ToolState) -> Harness<'static, Panel> {
    let mut harness = panel(&Vignetting, state);
    harness.set_size(egui::vec2(400.0, 640.0));
    harness
}

/// The tone equalizer's graph of its bands, shown as a graph.
pub(crate) const GRAPH: &str = "Tone equalizer, curve";

/// The themes the board's B states are snapshotted in, with their names' endings.
pub(crate) const THEMES: [(Builtin, &str); 2] =
    [(Builtin::Dark, "dark"), (Builtin::Light, "light")];

/// AgX as a section draws it, its pickers drawn, on its Tones tab, the picker `on`
/// on.
pub(crate) struct Toned {
    pub(crate) on: Option<PhotoModeRef>,
    pub(crate) changes: Vec<Change>,
    /// AgX's values as the panel shows them.
    pub(crate) state: ToolState,
}

/// AgX's section in `which`, open on Tones, its groups open.
pub(crate) fn toned(which: Builtin) -> Harness<'static, Toned> {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 860.0))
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
                    registry(),
                    &DynamicRange,
                    &toned.state,
                    Head {
                        open: true,
                        ..Head::default()
                    },
                    &Panels::default(),
                    &|_: &str| true,
                    apertrust_ui::components::ShownAs::Sliders,
                    true,
                    None,
                    &pickers,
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

/// The reading of Exposure's picker whose pick gave a lightness of 61 back, as a picker that measures a setting does: the reference
/// picker's, to come (decision 88).
pub(crate) fn exposure_reading() -> apertrust_engine::session::PickerReading {
    use apertrust_tools::pick::{Shown, Stats};
    let stats = Stats {
        mean: [0.15; 4],
        min: [0.15; 4],
        max: [0.15; 4],
    };
    apertrust_engine::session::PickerReading {
        through: 3,
        mode: PhotoModeRef::Tool {
            tool: "exposure",
            mode: "exposure",
        },
        region: apertrust_engine::session::Region::Area([0.2, 0.2, 0.4, 0.4]),
        tool: Some(apertrust_engine::session::ToolReading {
            input: Some(stats),
            output: None,
            picked: Some(Shown {
                settings: vec![("lightness", ControlValue::Number(61.0))],
                ..Shown::default()
            }),
        }),
        frame: None,
    }
}

/// A page as local contrast draws one, for the paths no built tool takes yet:
/// `sigma_r` under its own label with the bilateral grid and under Highlights with the
/// local Laplacian filter, and the mask display after every tab's rows. It binds
/// nothing; its words are its message ids.
pub(crate) struct LocalContrast;

pub(crate) static LOCAL_CONTRAST: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        after: &[Row::Toggle {
            control: "mask",
            end: &[],
        }],
        ..ToolDefinition::processing(
            "bilat",
            &[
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
        )
    },
    version: 1,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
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

/// A page with an options group whose header carries a wand, a compute over a reading of
/// the photo, as a tool's own options will: `contrast` outside the group and `feather` in
/// it. It binds nothing; its words are its message ids.
pub(crate) struct Wanded;

/// The wand's id: the group's compute.
pub(crate) const FIT: &str = "fit_options";

/// The reading the wand works from.
pub(crate) const FIT_READING: &str = "fit_reading";

pub(crate) static WANDED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        presets: false,
        ..ToolDefinition::processing(
            "wanded",
            &[apertrust_tools::Tab {
                id: None,
                rows: &[
                    Row::Slider(Slider::new("contrast")),
                    Row::Group(apertrust_tools::Group {
                        id: "details",
                        kind: apertrust_tools::GroupKind::Options,
                        rows: &[Row::Slider(Slider::new("feather"))],
                        ends: &[apertrust_tools::End::Compute(apertrust_tools::ComputeEnd {
                            id: FIT,
                            face: apertrust_tools::Face::Icon(apertrust_tools::ButtonIcon::Wand),
                            unported: false,
                        })],
                    }),
                ],
            }],
        )
    },
    version: 1,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[apertrust_tools::OperationReadout {
        id: FIT_READING,
        operation: "toneequal",
    }],
    controls: &[
        apertrust_tools::Control {
            id: "contrast",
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
            id: "feather",
            kind: ControlKind::Number {
                min: 0.0,
                max: 1.0,
                step: 0.01,
                default: 0.0,
            },
            unit: None,
            unported: false,
        },
    ],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for Wanded {
    fn definition(&self) -> &'static ProcessingDefinition {
        &WANDED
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

/// Rotate and perspective's state as the session reports it: on, the generic or the
/// specific lens model.
pub(crate) fn perspective(specific: bool) -> ToolState {
    use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
    let mut state = untouched(&RotateAndPerspective);
    if specific {
        set(
            &mut state,
            "lens_model",
            ControlValue::Choice(1),
            Some(Mark::Kept),
        );
    }
    (state.enabled, state.off) = (true, false);
    state
}

/// A 6000 × 4000 photo, Crop's input as the session gives it with no Orientation turn.
pub(crate) fn crop_photo() -> ImageContext {
    let mut image = testing::image();
    (image.width, image.height) = (6000, 4000);
    image.region = [0, 0, 6000, 4000];
    image.stage = Some([6000, 4000]);
    image
}

/// Crop's frame as a portrait one: 2400 × 3200 on the 6000 × 4000 photo, at 3:2 turned.
pub(crate) const CROP_PORTRAIT: [(&str, f32); 6] = [
    ("aspect_first_term", -3.0),
    ("aspect_second_term", 2.0),
    ("left", 30.0),
    ("right", 30.0),
    ("top", 10.0),
    ("bottom", 10.0),
];

/// Crop's state as the session reports it on [`crop_photo`]: on, its controls `set`, each
/// kept, then its ranges, Aspect's option or Custom, the flip's availability and state and
/// Size worked out for them on that photo.
pub(crate) fn crop(set: &[(&str, f32)]) -> ToolState {
    use apertrust_tools::processing::crop::{ASPECT, Crop, FLIP};
    let image = crop_photo();
    let mut state = untouched(&Crop);
    for (control, value) in set {
        let value = ControlValue::Number(*value);
        self::set(&mut state, control, value, Some(Mark::Kept));
    }
    (state.enabled, state.off) = (true, false);
    let values = values(&state);
    for control in &mut state.controls {
        control.range = Crop.range(control.control, &values);
    }
    state.presets = presets(&Crop, &state, &image);
    let aspect = (state.presets.iter_mut()).find(|preset| preset.preset == ASPECT);
    let aspect = aspect.expect("Crop's Aspect row");
    aspect.matching = Crop.matching(ASPECT, &values, &image);
    aspect.custom = match aspect.matching {
        Some(_) => None,
        None => Crop.custom(ASPECT, &values, &image).map(|args| {
            let args = args
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value));
            args.collect()
        }),
    };
    for action in &mut state.actions {
        action.available = Crop.available(action.id, &values, &image);
        action.on = (action.id == FLIP)
            .then(|| Crop.action_on(FLIP, &values, &image))
            .flatten();
    }
    state.stage = image.stage;
    state.worked = (Crop.definition().worked())
        .map(|id| apertrust_engine::session::WorkedState {
            id,
            value: Crop.worked(id, &values, &image),
        })
        .collect();
    state
}
