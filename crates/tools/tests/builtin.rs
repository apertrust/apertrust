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

//! The built-in tools against the built-in operations and the interface's messages
//! (decision 28): each definition holds together, no operation parameter has two owners,
//! every parameter a tool owns exists, its binding sets nothing at its defaults and
//! only what it owns, within the schema, across every control's range, its preset rows'
//! options hold their controls' ranges and read back, its choices list options for each
//! photo that hold together (decision 30), its lossless views are given and their
//! coordinates' ranges keep their controls in theirs, its pickers are darktable's, its
//! picker cursors are the ones `docs/cursors.md` names, every action it follows is one
//! its tool runs, every tool it shows is another built one, and every message its definition implies is in `crates/ui/locales`.

use std::collections::BTreeSet;

use apertrust_operations::OPERATIONS;
use apertrust_plugin::{
    Camera, CatSource, DngCorrection, ImageContext, LensCorrection, Pattern, PlaceStats,
    SonyCorrection, WhiteBalancePreset,
};
use apertrust_tools::photo_modes::{PlaceRead, Placed};
use apertrust_tools::processing::lens_correction::{Ungated, lensfun};
use apertrust_tools::processing::white_balance::CAMERA_PRESET_NAMES;
use apertrust_tools::utility::UTILITIES;
use apertrust_tools::{
    Base, Control, ControlKind, ControlValue, Controls, CursorDoes, CursorGroup, End, Face,
    LineStart, Owned, ProcessingDefinition, ProcessingTool, Row, Setting, Slider, TOOLS, Tab,
    ToolDefinition, ToolValues, Unit, check, messages,
};
use apertrust_ui::icons::Icon;

/// Image contexts the bindings are swept over: an image that is not a raw, a Bayer raw,
/// an X-Trans raw with an exposure bias, a Bayer4 raw, a monochrome one, a DNG with
/// its own matrix and two Bayer raws whose cameras list darktable's white balance presets,
/// the first half of the names on one and the rest on the other, since a camera lists 50
/// at most.
fn images() -> Vec<ImageContext> {
    let camera = |cfa: Pattern<u32>, exposure_bias| Camera {
        make: String::new(),
        model: String::new(),
        alias: String::new(),
        width: 6048,
        height: 4024,
        cfa: Some(cfa),
        black: Pattern {
            width: 1,
            height: 1,
            values: vec![512.0],
        },
        white: 16383.0,
        white_balance: Some(vec![2.1, 1.0, 1.6]),
        xyz_to_camera: Some([[0.7, -0.2, -0.05], [-0.4, 1.2, 0.2], [-0.05, 0.15, 0.6]]),
        embedded_matrix: false,
        crop: [0, 0, 6048, 4024],
        declared: [12, 8, 6000, 4000],
        exposure_bias,
        iso: 0.0,
        linear_response_limit: 1.0,
        user_crop: None,
        lens_correction: None,
        highlight_preservation: 0.0,
        focal_length: 0.0,
        crop_factor: 0.0,
        exif_lens: Default::default(),
        shading_compensation: false,
        white_balance_presets: [].into(),
        orientation: 0,
    };
    let bayer = Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    };
    let x_trans = Pattern {
        width: 6,
        height: 6,
        values: vec![
            1, 1, 0, 1, 1, 2, 1, 1, 2, 1, 1, 0, 2, 0, 1, 0, 2, 1, 1, 1, 2, 1, 1, 0, 1, 1, 0, 1, 1,
            2, 0, 2, 1, 2, 0, 1,
        ],
    };
    let four_colours = Pattern {
        values: vec![0, 1, 3, 2],
        ..bayer.clone()
    };
    let raw = |camera| ImageContext {
        camera: Some(camera),
        ..ImageContext::full(6000, 4000)
    };
    vec![
        ImageContext::full(6000, 4000),
        raw(camera(bayer.clone(), 0.0)),
        raw(camera(x_trans, -0.7)),
        // darktable's Bayer4, four colours in a 2×2 pattern, and a raw with no colour
        // filters, which Demosaic takes as darktable's monochrome sraw though a linear raw
        // has none either: kinds of photo Demosaic lists methods of their own for
        // (decision 30).
        raw(camera(four_colours, 0.0)),
        raw(Camera {
            cfa: None,
            ..camera(bayer.clone(), 0.0)
        }),
        // A DNG whose image context holds its own matrix, darktable's embedded matrix,
        // which Input Colour Profile lists in the camera table's place (decision 30).
        raw(Camera {
            embedded_matrix: true,
            ..camera(bayer.clone(), 0.0)
        }),
        // Raws that carry lens corrections, which Lens Correction lists Embedded metadata
        // for: Sony's, and a DNG's warp alone, whose fine-tunes it draws disabled by what
        // the file records (decision 30).
        raw(Camera {
            lens_correction: Some(LensCorrection::Sony(SonyCorrection {
                nc: 2,
                ..SonyCorrection::default()
            })),
            ..camera(bayer.clone(), 0.0)
        }),
        raw(Camera {
            lens_correction: Some(LensCorrection::Dng(DngCorrection {
                has_warp: true,
                ..DngCorrection::default()
            })),
            ..camera(bayer.clone(), 0.0)
        }),
        raw(Camera {
            white_balance_presets: camera_presets(&CAMERA_PRESET_NAMES[..45]),
            ..camera(bayer.clone(), 0.0)
        }),
        raw(Camera {
            white_balance_presets: camera_presets(&CAMERA_PRESET_NAMES[45..]),
            ..camera(bayer, 0.0)
        }),
    ]
}

/// A camera's white balance presets, one entry at a tuning of 0 for each name.
fn camera_presets(names: &[&str]) -> std::sync::Arc<[WhiteBalancePreset]> {
    (names.iter().enumerate())
        .map(|(i, name)| WhiteBalancePreset {
            name: (*name).to_owned(),
            tuning: 0,
            channels: [1.5 + i as f64 / 100.0, 1.0, 1.8, 0.0],
        })
        .collect()
}

/// Every fact an action reads is one a built tool publishes (decision 107), and every
/// fact published is given by its tool on a photo.
#[test]
fn every_fact_an_action_reads_is_a_built_tool_s() {
    let image = ImageContext::full(6000, 4000);
    let mut read = Vec::new();
    for tool in TOOLS {
        let definition = tool.definition();
        for end in definition.action_ends() {
            for fact in end.reads {
                let publisher = TOOLS
                    .iter()
                    .find(|found| found.definition().tool.id == fact.tool);
                let publisher = publisher.unwrap_or_else(|| panic!("{fact:?}: no such tool"));
                assert!(
                    publisher.definition().publishes.contains(&fact.id),
                    "{fact:?}: not published"
                );
                read.push((definition.tool.id, end.id, fact.tool, fact.id));
            }
        }
        for id in definition.publishes {
            let values = tool.defaults(&image, &Base::new(OPERATIONS, &image));
            assert!(tool.publish(id, &values, &image).is_some(), "{id}");
        }
    }
    assert_eq!(
        read,
        [(
            "dynamic_range",
            "agx_match_exposure",
            "exposure",
            "effective_exposure"
        )]
    );
}

/// Every built tool's well items hold together (decision 161): each names a preset row or
/// a two-state action of its tool, no entry twice, only in Crop or Geometry where its tool
/// has a cursor, in orders 100 apart and none twice in a group. Crop's are the only ones,
/// Orientation's turns being cursors of their own.
#[test]
fn every_built_tool_s_well_items_hold_together() {
    let mut items = Vec::new();
    for tool in TOOLS {
        let definition = tool.definition();
        assert_eq!(definition.check(), Ok(()), "{}", definition.tool.id);
        let mut places = Vec::new();
        for item in definition.tool.well {
            assert_eq!(item.order % 100, 0, "{}: {item:?}", definition.tool.id);
            assert!(item.order > 0, "{}: {item:?}", definition.tool.id);
            assert!(
                !places.contains(&(item.group, item.order)),
                "{}: {item:?}",
                definition.tool.id
            );
            places.push((item.group, item.order));
            items.push((definition.tool.id, item.group, item.entry.name()));
        }
    }
    items.sort();
    assert_eq!(
        items,
        [
            ("crop", CursorGroup::Crop, "aspect_ratio"),
            ("crop", CursorGroup::Crop, "flip"),
        ]
    );
}

/// Show Tool shows a built tool other than its own (decision 27).
#[test]
fn every_tool_a_show_tool_shows_is_another_built_tool() {
    for tool in TOOLS {
        let definition = tool.definition();
        let own = definition.tool.id;
        for shown in definition.rows().flat_map(Row::end).filter_map(End::show) {
            let built = TOOLS.iter().any(|t| t.definition().tool.id == shown);
            assert!(built && shown != own, "{own} shows {shown}");
        }
    }
}

/// Every action a tool follows is one its tool runs (decision 27): Crop's, Orientation's
/// four turns, the only ones.
#[test]
fn every_followed_action_exists() {
    let mut followed = Vec::new();
    for tool in TOOLS {
        let definition = tool.definition();
        for found in definition.follows_actions {
            let acting = TOOLS
                .iter()
                .find(|acting| acting.definition().tool.id == found.tool);
            let acting = acting.unwrap_or_else(|| panic!("{found:?}: no such tool"));
            let runs = acting.definition().own_actions();
            assert!(
                runs.iter()
                    .any(|(id, unported)| *id == found.action && !unported),
                "{found:?}: no action its tool runs"
            );
            followed.push((definition.tool.id, found.tool, found.action));
        }
    }
    assert_eq!(
        followed,
        [
            ("crop", "orientation", "rotate_90_anticlockwise"),
            ("crop", "orientation", "rotate_90_clockwise"),
            ("crop", "orientation", "flip_horizontally"),
            ("crop", "orientation", "flip_vertically"),
        ]
    );
}

#[test]
fn every_built_in_tool_is_accepted() {
    let (accepted, rejected) = check::accept(TOOLS, OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), TOOLS.len());
}

/// Decision 107's line row changed no page: each built tool's rows, groups' and modes'
/// included, keep their order and their kinds, as the rows they replaced had them, a
/// line by its shape (`pickers`, `buttons`, `action`, `warning`) and a slider by whether a picker
/// ends it.
#[test]
fn every_built_in_tool_s_rows_keep_their_kinds() {
    const KINDS: &[(&str, &str)] = &[
        (
            "raw_black_white_point",
            "slider slider slider slider slider choice",
        ),
        (
            "highlight_reconstruction",
            "choice slider when slider slider choice when slider slider when slider \
             slider slider choice",
        ),
        (
            "demosaic",
            "choice when slider when slider when choice when choice when choice when \
             toggle when group slider slider slider slider slider",
        ),
        ("input_colour_profile", "choice choice choice"),
        (
            "dynamic_range",
            "choice custom pickers slider slider+picker slider+picker slider slider group \
             slider slider slider slider slider group slider+picker slider+picker slider \
             slider slider slider toggle when slider slider preset toggle when group slider \
             slider slider slider slider slider group toggle when slider slider slider slider \
             slider slider slider slider choice custom slider slider group slider slider \
             choice when slider slider slider slider slider slider slider slider choice",
        ),
        ("output_colour_profile", "choice"),
        (
            "white_balance",
            "preset slider slider warning group slider slider slider toggle",
        ),
        (
            "lens_correction",
            "choice when choice warning when group slider slider slider slider slider when lens_list lens_list warning fields choice slider choice toggle when slider slider group slider slider slider",
        ),
        (
            "rotate_and_perspective",
            "slider choice pickers group slider slider slider choice when slider slider slider",
        ),
        ("orientation", "buttons"),
        (
            "exposure",
            "choice when toggle toggle slider+picker pick_warnings when slider slider computed \
             slider when group setting when_setting setting when_setting reference",
        ),
        (
            "colour_calibration",
            "when choice warning pickers when choice when choice when slider when slider \
             slider choice slider toggle group setting when_setting setting setting setting \
             when_setting reference setting group setting setting setting group slider \
             slider slider toggle group slider \
             slider slider toggle group slider slider slider toggle group slider slider slider \
             toggle group slider slider slider toggle group slider slider slider toggle",
        ),
        (
            "tone_equalizer",
            "slider slider slider slider slider slider slider slider slider custom when_view \
             pickers when_view pickers slider group when_view custom slider when slider choice when slider slider choice \
             when slider slider",
        ),
        (
            "colour_balance",
            "slider slider slider slider group group slider slider slider group slider \
             slider slider group slider slider slider group slider slider custom group slider \
             slider+picker slider group slider slider+picker slider group slider \
             slider+picker slider group slider slider+picker slider group choice custom \
             slider slider slider group slider+picker slider+picker",
        ),
        (
            "colour_equalizer",
            "slider slider slider slider slider slider slider slider custom slider slider slider slider slider slider slider slider custom slider slider slider slider slider slider slider slider custom slider group slider+picker when_tab slider toggle \
             when slider slider slider slider",
        ),
        (
            "curves",
            "custom custom custom custom custom pickers group choice when_tab choice toggle when_tab choice \
             toggle when_tab choice toggle when_tab choice toggle when_tab choice toggle",
        ),
        (
            "levels",
            "custom custom custom custom pickers pickers group choice",
        ),
        ("haze_removal", "slider slider"),
        (
            "primaries",
            "slider slider slider slider slider slider slider slider",
        ),
        ("grain", "slider slider slider"),
        ("soften", "slider slider slider slider"),
        (
            "vignetting",
            "slider slider slider slider group slider slider slider toggle slider choice",
        ),
        (
            "crop",
            "preset fields setting group slider slider slider slider",
        ),
        ("tones", "slider slider slider slider"),
    ];
    let kind = |row: &Row| match row {
        Row::Slider(Slider {
            end: Some(End::Picker(_)),
            ..
        }) => "slider+picker",
        Row::Slider(_) => "slider",
        Row::Choice { .. } => "choice",
        Row::LensList { .. } => "lens_list",
        Row::Toggle { .. } | Row::InvertedToggle { .. } => "toggle",
        Row::Group(_) => "group",
        Row::When { .. } => "when",
        Row::WhenSetting { .. } => "when_setting",
        Row::WhenTab { .. } => "when_tab",
        Row::WhenView { .. } => "when_view",
        Row::Custom { .. } => "custom",
        Row::Preset { .. } => "preset",
        Row::Setting(_) => "setting",
        Row::Fields(_) => "fields",
        Row::Line {
            start: LineStart::Control(_),
            ..
        } => "buttons",
        Row::Line {
            start: LineStart::Warning(_),
            ..
        } => "warning",
        Row::Line {
            end: [End::Action(_)],
            ..
        } => "action",
        Row::Line { .. } => "pickers",
        Row::Computed(_) => "computed",
        Row::Reference { .. } => "reference",
        Row::PickWarnings { .. } => "pick_warnings",
        Row::Fact(_) => "fact",
        Row::Field(_) => "field",
    };
    let built: Vec<(&str, String)> = TOOLS
        .iter()
        .map(|tool| tool.definition())
        .map(|definition| {
            let kinds: Vec<&str> = definition.rows().map(kind).collect();
            (definition.tool.id, kinds.join(" "))
        })
        .collect();
    let recorded: Vec<(&str, String)> = KINDS
        .iter()
        .map(|(tool, kinds)| (*tool, (*kinds).to_owned()))
        .collect();
    assert_eq!(built, recorded);
}

/// darktable's pickers on the built tools' sliders, each named by its quad (decision
/// 79; `docs/pickers.md`, The first pass's pickers). Colour Calibration's is on its
/// readout row, AgX's Auto tune levels' on its line of pickers; Exposure's and Colour
/// calibration's reference pickers are on their reference rows (decision 88), White
/// balance's at the end of Light, its ◎ (decision 27), and Colour Balance's Fit white
/// point, White point's declared one-shot, on Tonal ranges' header (decision 138). Curves'
/// Point and Area, the two modes of darktable's show colour picker, are on the line under
/// its curve (decision 105).
#[test]
fn the_built_in_tools_declare_darktable_s_pickers_on_their_sliders() {
    let pickers: Vec<(&str, Vec<&str>)> = TOOLS
        .iter()
        .map(|tool| tool.definition())
        .filter(|definition| !definition.pickers.is_empty())
        .map(|definition| {
            (
                definition.tool.id,
                definition.pickers.iter().map(|p| p.id).collect(),
            )
        })
        .collect();
    assert_eq!(
        pickers,
        [
            (
                "dynamic_range",
                vec![
                    "agx_white_point",
                    "agx_black_point",
                    "agx_fit_to_photo",
                    "agx_subject_exposure",
                    "agx_subject_brightness"
                ]
            ),
            ("white_balance", vec!["spot"]),
            ("exposure", vec!["exposure", "reference"]),
            ("colour_calibration", vec!["light", "reference"]),
            (
                "colour_balance",
                vec![
                    "global_hue",
                    "shadows_hue",
                    "mid_tones_hue",
                    "highlights_hue",
                    "white_point",
                    "contrast_pivot",
                    "fit_white_point",
                ]
            ),
            ("colour_equalizer", vec!["white_point"]),
            ("curves", vec!["point", "area"]),
            (
                "levels",
                vec!["black", "grey", "white", "fit_area", "whole_photo"]
            ),
        ]
    );
    // Every slider's end item picks, which `ProcessingDefinition::check` holds them to;
    // which picker each names, and that each picker is in one row, are the tools' tables
    // and the check.
}

/// The built tools' cursors (decisions 104, 124, 139 and 161; `docs/cursors.md`, The
/// API): White Balance's `spot` and Crop's frame on K and C, and with no key Exposure's
/// `exposure` and `reference`, Colour Calibration's `light`, Colour Balance's four hue
/// pickers', its advanced fulcrum pickers having none, Rotate and Perspective's Freehand
/// rotation and Straighten, which comes later, and the Tone Equalizer's Adjust on the
/// photo, each turning on its tool's photo mode of the same id, Straighten's not built;
/// and Orientation's four turns, each running its action of the same id; each declaring
/// no gestures, each icon one `apertrust-ui` has, Colour Balance's four each its own, and
/// no key on two.
#[test]
fn the_built_in_tools_declare_their_picker_cursors() {
    let cursors: Vec<(&str, &str, CursorDoes, Option<&str>)> = TOOLS
        .iter()
        .map(|tool| tool.definition())
        .flat_map(|definition| {
            definition.tool.cursors.iter().map(|declared| {
                let cursor = &declared.cursor;
                (definition.tool.id, cursor.id, declared.does, cursor.key)
            })
        })
        .collect();
    let mode = CursorDoes::Mode;
    let turn = |action| ("orientation", action, CursorDoes::Action(action), None);
    assert_eq!(
        cursors,
        [
            ("white_balance", "spot", mode("spot"), Some("K")),
            (
                "rotate_and_perspective",
                "freehand_rotation",
                mode("freehand_rotation"),
                None
            ),
            (
                "rotate_and_perspective",
                "straighten",
                mode("straighten"),
                None
            ),
            turn("rotate_90_anticlockwise"),
            turn("rotate_90_clockwise"),
            turn("flip_horizontally"),
            turn("flip_vertically"),
            ("exposure", "exposure", mode("exposure"), None),
            ("exposure", "reference", mode("reference"), None),
            ("colour_calibration", "light", mode("light"), None),
            (
                "tone_equalizer",
                "adjust_on_the_photo",
                mode("adjust_on_the_photo"),
                None
            ),
            ("colour_balance", "global_hue", mode("global_hue"), None),
            ("colour_balance", "shadows_hue", mode("shadows_hue"), None),
            (
                "colour_balance",
                "mid_tones_hue",
                mode("mid_tones_hue"),
                None
            ),
            (
                "colour_balance",
                "highlights_hue",
                mode("highlights_hue"),
                None
            ),
            ("crop", "crop", mode("crop"), Some("C")),
        ]
    );
    let balance = TOOLS
        .iter()
        .find(|tool| tool.definition().tool.id == "colour_balance")
        .unwrap();
    let icons: Vec<(&str, &str)> = (balance.definition().tool.cursors.iter())
        .map(|declared| (declared.cursor.id, declared.cursor.icon))
        .collect();
    assert_eq!(
        icons,
        [
            ("global_hue", "pick-colour-balance-global"),
            ("shadows_hue", "pick-colour-balance-shadows"),
            ("mid_tones_hue", "pick-colour-balance-mid-tones"),
            ("highlights_hue", "pick-colour-balance-highlights"),
        ]
    );
    let all = || TOOLS.iter().flat_map(|tool| tool.definition().tool.cursors);
    for declared in all() {
        assert!(
            declared.cursor.gestures.is_empty(),
            "{}",
            declared.cursor.id
        );
        let icon = declared.cursor.icon;
        assert!(
            Icon::ALL.iter().any(|known| known.name() == icon),
            "{}: no icon {icon}",
            declared.cursor.id
        );
    }
    let keys: Vec<&str> = all().filter_map(|declared| declared.cursor.key).collect();
    let once: BTreeSet<&str> = keys.iter().copied().collect();
    assert_eq!(once.len(), keys.len(), "a key on two cursors: {keys:?}");
}

/// Decision 92: every toolbar item a built-in tool offers, by its tool, action and icon,
/// and offered by no other tool: Orientation's two rotations, each a button's that takes
/// its button's icon, History's six edit actions, Collections and Export's two. Each icon
/// named is one `apertrust-ui` has.
#[test]
fn the_built_in_tools_offer_their_toolbar_items() {
    let expected: [(&str, &str, Option<&str>); 11] = [
        ("orientation", "rotate_90_anticlockwise", None),
        ("orientation", "rotate_90_clockwise", None),
        ("history", "reset", Some("reset")),
        ("history", "undo", Some("undo")),
        ("history", "redo", Some("redo")),
        ("history", "copy-edit", Some("copy")),
        ("history", "apply-edit", Some("apply")),
        ("history", "copy-apply-parts", Some("copy")),
        ("collections", "show-collections", Some("library")),
        ("export", "export", Some("export")),
        ("export", "export-again", Some("export")),
    ];
    let processing = TOOLS.iter().map(|tool| tool.definition());
    let buttons = |definition: &ProcessingDefinition| -> Vec<&str> {
        let rows = definition.rows().filter_map(|row| match row {
            Row::Line { end, .. } => Some(end.iter().filter_map(End::action)),
            _ => None,
        });
        let icons = rows
            .flatten()
            .filter(|action| matches!(action.face, Face::Icon(_)));
        icons.map(|action| action.id).collect()
    };
    for definition in processing.clone() {
        for item in definition
            .tool
            .toolbar
            .iter()
            .filter(|item| item.icon.is_none())
        {
            let tool = definition.tool.id;
            assert!(
                buttons(definition).contains(&item.action),
                "{tool}'s {}: no icon and no button",
                item.action
            );
        }
    }
    let offered: Vec<(&str, &str, Option<&str>)> = processing
        .map(|definition| &definition.tool)
        .chain(UTILITIES.iter().map(|utility| &utility.tool))
        .flat_map(|tool| (tool.toolbar.iter()).map(|item| (tool.id, item.action, item.icon)))
        .collect();
    assert_eq!(offered, expected);
    for (tool, action, icon) in expected {
        let Some(icon) = icon else { continue };
        assert!(
            Icon::ALL.iter().any(|known| known.name() == icon),
            "{tool}'s {action}: no icon {icon}"
        );
    }
}

/// Each built-in tool carries its darktable module's flags at the reference release
/// (decision 106): `copy_safe` false where the module has `IOP_FLAGS_UNSAFE_COPY`,
/// `in_styles` true where it has `IOP_FLAGS_INCLUDE_IN_STYLES`. A tool of Apertrust's own,
/// Tones, has no module to read them from and is held as a module with neither flag:
/// copy-safe and not in styles (`docs/tools/tones.md`).
#[test]
fn the_built_in_tools_carry_darktable_s_copy_and_style_flags() {
    let unsafe_to_copy = [
        "lens_correction",
        "orientation",
        "raw_black_white_point",
        "white_balance",
    ];
    let in_styles = [
        "dynamic_range",
        "colour_calibration",
        "colour_balance",
        "colour_equalizer",
        "tone_equalizer",
        "haze_removal",
        "primaries",
        "grain",
        "soften",
        "vignetting",
    ];
    for tool in TOOLS {
        let definition = tool.definition();
        let id = definition.tool.id;
        assert_eq!(
            definition.copy_safe,
            !unsafe_to_copy.contains(&id),
            "{id}'s copy_safe"
        );
        assert_eq!(
            definition.in_styles,
            in_styles.contains(&id),
            "{id}'s in_styles"
        );
    }
    let ids: Vec<&str> = TOOLS.iter().map(|tool| tool.definition().tool.id).collect();
    for id in unsafe_to_copy.iter().chain(&in_styles) {
        assert!(ids.contains(id), "{id} is no built-in tool");
    }
}

/// What a tool fixes, with no control, is among what it owns, so the refusal that names
/// it names its owner.
#[test]
fn every_fixed_parameter_is_one_its_tool_owns() {
    for tool in TOOLS {
        for fixed in tool.fixed() {
            assert!(
                tool.owns().contains(fixed),
                "{}: {}.{}",
                tool.definition().tool.id,
                fixed.operation,
                fixed.param
            );
        }
    }
}

/// Rotate and Perspective's lens shifts read other words on a turned photo, so its state
/// reports the turn (`ToolState::turned`); no other built-in tool's sliders follow it.
#[test]
fn only_rotate_and_perspective_s_sliders_follow_the_turn() {
    for tool in TOOLS {
        let definition = tool.definition();
        assert_eq!(
            definition.follows_turn(),
            definition.tool.id == "rotate_and_perspective",
            "{}",
            definition.tool.id
        );
    }
}

/// The switched tools (decision 32): those darktable leaves off on a new photo, no
/// `default_enabled` and no auto-applied preset, each over operations an unedited photo
/// does not run; Curves, darktable's rgbcurve, among them; and Tones, a tool over
/// an operation of Apertrust's own, switched by decision 131.
const SWITCHED: [&str; 14] = [
    "lens_correction",
    "rotate_and_perspective",
    "tone_equalizer",
    "colour_balance",
    "colour_equalizer",
    "curves",
    "levels",
    "haze_removal",
    "primaries",
    "grain",
    "soften",
    "vignetting",
    "crop",
    "tones",
];

/// The always-on tools (decision 115): the modules darktable sets `hide_enable_button` on
/// for a colour raw, rawprepare, demosaic, colorin and colorout.
const ALWAYS_ON: [&str; 4] = [
    "raw_black_white_point",
    "demosaic",
    "input_colour_profile",
    "output_colour_profile",
];

/// The tools on by default (decision 115): the modules darktable has `default_enabled` on
/// a raw, temperature, highlights and flip, and those its scene-referred workflow's
/// auto-applied presets turn on, exposure, channelmixerrgb and the tone mapper.
const ON_BY_DEFAULT: [&str; 6] = [
    "white_balance",
    "highlight_reconstruction",
    "orientation",
    "exposure",
    "colour_calibration",
    "dynamic_range",
];

/// Each tool is of darktable's kind for its module (decision 115): always on where it has
/// no on/off button, switched where it is off on a new photo, and on by default where it
/// is on there with a button; every built-in tool is one of the three.
#[test]
fn every_tool_is_of_its_darktable_module_s_kind() {
    let kind = |pick: fn(&ProcessingDefinition) -> bool| -> BTreeSet<&str> {
        (TOOLS.iter().map(|tool| tool.definition()))
            .filter(|definition| pick(definition))
            .map(|definition| definition.tool.id)
            .collect()
    };
    assert_eq!(kind(|d| d.always_on), ALWAYS_ON.into_iter().collect());
    assert_eq!(kind(|d| d.switched), SWITCHED.into_iter().collect());
    assert_eq!(
        kind(ProcessingDefinition::on_by_default),
        ON_BY_DEFAULT.into_iter().collect()
    );
    assert_eq!(
        ALWAYS_ON.len() + SWITCHED.len() + ON_BY_DEFAULT.len(),
        TOOLS.len()
    );
}

/// A tool both switched and always on is refused (decision 115).
#[test]
fn a_tool_both_switched_and_always_on_is_refused() {
    struct Both(&'static ProcessingDefinition);
    impl ProcessingTool for Both {
        fn definition(&self) -> &'static ProcessingDefinition {
            self.0
        }
        fn owns(&self) -> &'static [Owned] {
            &[]
        }
        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }
    }
    let both = Box::leak(Box::new(ProcessingDefinition {
        switched: true,
        always_on: true,
        ..*apertrust_tools::processing::grain::Grain.definition()
    }));
    let (_, rejected) = check::accept(&[&Both(both)], OPERATIONS);
    assert!(
        matches!(
            rejected[..],
            [check::Rejected {
                error: check::ToolError::SwitchedAndAlwaysOn,
                ..
            }]
        ),
        "{rejected:?}"
    );
}

/// Exactly the tools darktable leaves off are switched, and each one's defaults, made
/// explicit, bind its operations' own defaults for every photo (`check::switched_defaults`),
/// so the tool on and untouched is darktable's new instance.
#[test]
fn every_switched_tool_s_defaults_bind_its_operations_defaults() {
    let switched: Vec<&str> = TOOLS
        .iter()
        .map(|tool| tool.definition())
        .filter(|definition| definition.switched)
        .map(|definition| definition.tool.id)
        .collect();
    assert_eq!(
        switched.iter().copied().collect::<BTreeSet<_>>(),
        SWITCHED.into_iter().collect::<BTreeSet<_>>()
    );
    for image in images() {
        for tool in TOOLS {
            let problems = check::switched_defaults(*tool, OPERATIONS, &image);
            assert!(
                problems.is_empty(),
                "{}: {problems:?}",
                tool.definition().tool.id
            );
        }
    }
}

/// A switched tool over an operation every photo runs is refused, since off it could not
/// leave that operation untouched.
#[test]
fn a_switched_tool_over_an_operation_every_photo_runs_is_refused() {
    struct Switched(&'static ProcessingDefinition);
    impl ProcessingTool for Switched {
        fn definition(&self) -> &'static ProcessingDefinition {
            self.0
        }
        fn owns(&self) -> &'static [Owned] {
            apertrust_tools::processing::exposure::Exposure.owns()
        }
        fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
            Vec::new()
        }
    }
    let over_exposure = Box::leak(Box::new(ProcessingDefinition {
        switched: true,
        always_on: false,
        ..*apertrust_tools::processing::exposure::Exposure.definition()
    }));
    let (_, rejected) = check::accept(&[&Switched(over_exposure)], OPERATIONS);
    assert!(
        matches!(
            rejected[..],
            [check::Rejected {
                error: check::ToolError::SwitchedOverBase { .. },
                ..
            }]
        ),
        "{rejected:?}"
    );
}

#[test]
fn every_built_in_binding_sets_only_what_it_owns_within_the_schema() {
    for image in images() {
        for tool in TOOLS {
            let problems = check::sweep(*tool, OPERATIONS, &image);
            assert!(problems.is_empty(), "{problems:?}");
        }
    }
}

/// The preset rows whose label reads the values but for one control, which records where
/// they came from: White Balance's Light, labelled by its coefficients alone as
/// darktable's `gui_update` labels it, so on an image whose as-shot and D65 coefficients
/// coincide, one that is not a raw, camera reference reads as shot, darktable's label.
const LABELLED_WITHOUT: &[(&str, &str)] = &[("white_balance.light_presets", "light")];

/// What is wrong with the tool's preset rows on `image` (`docs/engine.md`, Preset rows
/// and lossless views, Tests): a row with no option a colour raw can have, which a tool
/// that declares the row and leaves `ProcessingTool::preset` as provided has; an option
/// that writes nothing, writes a control its row does not name, or gives a value the
/// control cannot take; and an option `ProcessingTool::matching` does not give back, or
/// one with the same values, but for the control a row in [`LABELLED_WITHOUT`] names.
fn preset_problems(tool: &dyn ProcessingTool, image: &ImageContext) -> Vec<String> {
    let definition = tool.definition();
    let colour_raw = image.camera.as_ref().is_some_and(|c| c.cfa.is_some());
    let mut problems = Vec::new();
    for row in definition.preset_rows {
        let name = format!("{}.{}", definition.tool.id, row.id);
        let aside = LABELLED_WITHOUT
            .iter()
            .find(|(id, _)| *id == name)
            .map(|(_, control)| *control);
        let given: Vec<(&str, Controls)> = row
            .options
            .iter()
            .filter_map(|&option| Some((option, tool.preset(row.id, option, image)?)))
            .collect();
        if colour_raw && given.is_empty() {
            problems.push(format!("{name}: no option on a colour raw"));
        }
        for (option, values) in &given {
            let same = |other: &Controls| {
                row.controls
                    .iter()
                    .filter(|c| Some(**c) != aside)
                    .all(|c| other.get(c) == values.get(c))
            };
            let mut holding = tool.defaults(image, &Base::new(OPERATIONS, image));
            if values.is_empty() {
                problems.push(format!("{name}: {option} writes nothing"));
            }
            // Some or all of the row's controls, the others keeping their values.
            for (control, value) in values.iter() {
                if !row.controls.contains(&control) {
                    problems.push(format!("{name}: {option} writes {control}"));
                    continue;
                }
                if let Some(Err(error)) = definition.control(control).map(|c| c.check(value)) {
                    problems.push(format!("{name}: {option}: {error}"));
                }
                holding.set(control, value.clone());
            }
            let matching = tool.matching(row.id, &holding, image);
            let back = given
                .iter()
                .any(|(other, its)| matching.as_deref() == Some(*other) && same(its));
            if !back {
                problems.push(format!("{name}: {option} reads as {matching:?}"));
            }
        }
    }
    problems
}

#[test]
fn every_built_in_preset_row_has_options_a_photo_can_have_that_read_back() {
    for image in images() {
        for tool in TOOLS {
            let problems = preset_problems(*tool, &image);
            assert!(problems.is_empty(), "{problems:?}");
        }
    }
}

/// The one segmented choice listed per photo, Exposure's Mode, an exception to decision
/// 30's "a list, never segments" (decision 88): its switch draws every option, those the
/// photo does not list disabled with their reasons.
const SEGMENTS_PER_PHOTO: [(&str, &str); 1] = [("exposure", "mode")];

/// What is wrong with the options the tool's choices list on `images` (decision 30):
/// on any of them a list that is empty, not the definition's options each once in its
/// order, or without the photo's default ([`check::listed`]); an option no image lists; a
/// choice drawn as segments that lists other options on another image; and a preset
/// option an image can have that writes an option the image does not list.
fn list_problems(tool: &dyn ProcessingTool, images: &[ImageContext]) -> Vec<String> {
    let definition = tool.definition();
    let id = definition.tool.id;
    let segmented: BTreeSet<&str> = definition
        .rows()
        .filter_map(|row| match row {
            Row::Choice {
                control,
                style: apertrust_tools::ChoiceStyle::Segmented,
                ..
            } => Some(*control),
            _ => None,
        })
        .collect();
    let mut problems = Vec::new();
    for control in definition.controls {
        let ControlKind::Choice { options, .. } = control.kind else {
            continue;
        };
        let lists: Vec<Vec<&str>> = images
            .iter()
            .map(|image| tool.options(control.id, image))
            .collect();
        for (image, listed) in images.iter().zip(&lists) {
            let default = tool
                .defaults(image, &Base::new(OPERATIONS, image))
                .get(control.id)
                .cloned();
            let default = default.unwrap_or_else(|| control.default());
            if let Some(problem) = check::listed(control, listed, &default) {
                problems.push(format!("{id}: {problem}"));
            }
        }
        for option in options {
            if !lists.iter().any(|listed| listed.contains(option)) {
                problems.push(format!("{id}.{}: no photo lists {option}", control.id));
            }
        }
        if segmented.contains(control.id)
            && !SEGMENTS_PER_PHOTO.contains(&(id, control.id))
            && lists.iter().any(|listed| *listed != lists[0])
        {
            problems.push(format!("{id}.{}: segments, listed per photo", control.id));
        }
    }
    for (image, row) in images
        .iter()
        .flat_map(|image| definition.preset_rows.iter().map(move |row| (image, row)))
    {
        for &option in row.options {
            let Some(values) = tool.preset(row.id, option, image) else {
                continue;
            };
            for &control in row.controls {
                let (Some(found), Some(ControlValue::Choice(i))) =
                    (definition.control(control), values.get(control))
                else {
                    continue;
                };
                let ControlKind::Choice { options, .. } = found.kind else {
                    continue;
                };
                let written = options.get(*i as usize).copied().unwrap_or_default();
                if !tool.options(control, image).contains(&written) {
                    problems.push(format!(
                        "{id}.{}: {option} writes {control} {written}, which a photo does not list",
                        row.id
                    ));
                }
            }
        }
    }
    problems
}

#[test]
fn every_built_in_choice_lists_options_that_hold_on_every_photo() {
    for tool in TOOLS {
        let problems = list_problems(*tool, &images());
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// A tool whose lists break the rules, as a bug may: `tone`, a list, lists warm before
/// cool on a raw, and never its third option, sepia; `grid`, segments, lists fewer
/// options on a raw; and its preset row's `warm` option, which every photo can have,
/// writes the grid's three, which a raw does not list.
struct Listing;

static LISTING: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "listing",
        &[Tab {
            id: None,
            rows: &[
                Row::Preset {
                    preset: "style",
                    style: apertrust_tools::ChoiceStyle::List,
                    end: &[],
                },
                Row::Choice {
                    control: "tone",
                    style: apertrust_tools::ChoiceStyle::List,
                    end: &[],
                },
                Row::Choice {
                    control: "grid",
                    style: apertrust_tools::ChoiceStyle::Segmented,
                    end: &[],
                },
            ],
        }],
    ),
    version: 1,
    layers: false,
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
        Control {
            id: "tone",
            kind: ControlKind::Choice {
                options: &["cool", "warm", "sepia"],
                default: 0,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
        Control {
            id: "grid",
            kind: ControlKind::Choice {
                options: &["two", "three"],
                default: 0,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
    ],
    preset_rows: &[apertrust_tools::PresetRow {
        id: "style",
        options: &["warm"],
        controls: &["tone", "grid"],
        pickers: &[],
        follows: false,
        typed: &[],
        custom: false,
        listed: false,
        layout: apertrust_tools::PresetLayout::PLAIN,
    }],
    views: &[],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for Listing {
    fn definition(&self) -> &'static ProcessingDefinition {
        &LISTING
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        match (control, image.camera.is_some()) {
            ("tone", true) => vec!["warm", "cool"],
            ("tone", false) => vec!["cool", "warm"],
            ("grid", true) => vec!["two"],
            ("grid", false) => vec!["two", "three"],
            _ => Vec::new(),
        }
    }

    fn preset(&self, _: &str, _: &str, _: &ImageContext) -> Option<Controls> {
        let mut values = Controls::new();
        values.set("tone", ControlValue::Choice(1));
        values.set("grid", ControlValue::Choice(1));
        Some(values)
    }
}

#[test]
fn a_choice_s_lists_are_held_to_the_rules() {
    let images = images();
    assert_eq!(
        list_problems(&Listing, &images[..2]),
        [
            "listing: tone lists an option twice or out of order",
            "listing.tone: no photo lists sepia",
            "listing.grid: segments, listed per photo",
            "listing.style: warm writes grid three, which a photo does not list",
        ]
    );
}

/// What is wrong with the tool's lossless views on `image` (`docs/engine.md`, Preset
/// rows and lossless views, Tests): a view the tool does not give at its defaults, which
/// one that declares the view and leaves `ProcessingTool::view` as provided has, or whose
/// inverse gives nothing; a coordinate whose default lies outside its range; and
/// coordinates in their ranges that put a control outside its own, for a view
/// [`GRID_EXEMPT`] names only with `exempt`. With none of these, neither setting a
/// coordinate in its range nor resetting one is ever refused while the others are in
/// theirs. The ranges are tried on a grid, ends included, of about 10,000 points. A view
/// may read the camera (decision 27): the session's `Photo` carries the image context the
/// app's pending display reads.
fn view_problems(tool: &dyn ProcessingTool, image: &ImageContext, exempt: bool) -> Vec<String> {
    let definition = tool.definition();
    let mut problems = Vec::new();
    for view in definition.views {
        let name = format!("{}.{}", definition.tool.id, view.id);
        let n = view.coordinates.len();
        let defaults = tool.defaults(image, &Base::new(OPERATIONS, image));
        match tool.view(view.id, &defaults, image) {
            Some(defaults) if defaults.len() == n => {
                for (coordinate, value) in view.coordinates.iter().zip(&defaults) {
                    if !(coordinate.min..=coordinate.max).contains(value) {
                        let id = coordinate.id;
                        problems.push(format!("{name}: {id} is {value} at the defaults"));
                    }
                }
            }
            other => problems.push(format!("{name}: {other:?} at the defaults")),
        }
        let steps = (10_000f64.powf(1.0 / n as f64) as usize).max(2);
        for at in 0..steps.pow(n as u32) {
            let coordinates: Vec<f32> = (0..n)
                .map(|i| {
                    let (c, k) = (&view.coordinates[i], at / steps.pow(i as u32) % steps);
                    match k {
                        k if k == steps - 1 => c.max,
                        k => c.min + (c.max - c.min) * k as f32 / (steps - 1) as f32,
                    }
                })
                .collect();
            let Some(values) = tool.unview(view.id, &coordinates, image) else {
                problems.push(format!("{name}: nothing for {coordinates:?}"));
                continue;
            };
            if !exempt && GRID_EXEMPT.iter().any(|(id, _)| *id == name) {
                continue;
            }
            for &control in view.controls {
                // `check::accept` holds a view's controls to be the tool's.
                let found = definition.control(control).expect("the view's control");
                match values.get(control).map(|value| found.check(value)) {
                    Some(Ok(())) => {}
                    Some(Err(error)) => {
                        problems.push(format!("{name} at {coordinates:?}: {error}"))
                    }
                    None => problems.push(format!("{name} at {coordinates:?}: no {control}")),
                }
            }
        }
    }
    problems
}

/// The views exempt from the grid, each with the coordinate held to a narrower check in
/// its place: White Balance's temperature and tint, darktable's ranges, reach negative
/// coefficients on most cameras at extreme tints, and some past the operation's bound,
/// which the session refuses (`EditError::Coordinate`; on the corpus 0 to 20 % of the
/// grid, `crates/tools/tests/white_balance.rs`, `w_rows_on_the_corpus`), so every
/// temperature is held in range at a colour raw's as-shot tint instead, which holds on the
/// corpus. The whole grid is an ignored test while the coefficients' range holds no
/// negative one (decision 30).
const GRID_EXEMPT: &[(&str, &str)] = &[("white_balance.temperature_tint", "temperature")];

/// What is wrong with `tool`'s exempt views on `image`, a colour raw: a value of the
/// exempt coordinate over its range, ends included, by 1 % of it, the others at their
/// defaults for the photo, that puts a control the view covers outside its range. Not on
/// an image that is not a raw, which Apertrust does not open, where darktable reads the
/// coefficients through sRGB's matrix, its blue at 1901 K 4852.
fn exempt_problems(tool: &dyn ProcessingTool, image: &ImageContext) -> Vec<String> {
    let definition = tool.definition();
    let mut problems = Vec::new();
    if !image
        .camera
        .as_ref()
        .is_some_and(|camera| camera.cfa.is_some())
    {
        return problems;
    }
    for view in definition.views {
        let name = format!("{}.{}", definition.tool.id, view.id);
        let Some((_, swept)) = GRID_EXEMPT.iter().find(|(id, _)| *id == name) else {
            continue;
        };
        let at = view
            .coordinates
            .iter()
            .position(|c| c.id == *swept)
            .unwrap();
        let coordinate = &view.coordinates[at];
        let Some(defaults) = tool.view(
            view.id,
            &tool.defaults(image, &Base::new(OPERATIONS, image)),
            image,
        ) else {
            problems.push(format!("{name}: no view at the defaults"));
            continue;
        };
        for step in 0..=100 {
            let mut coordinates = defaults.clone();
            coordinates[at] =
                coordinate.min + (coordinate.max - coordinate.min) * step as f32 / 100.0;
            let Some(values) = tool.unview(view.id, &coordinates, image) else {
                problems.push(format!("{name}: nothing for {coordinates:?}"));
                continue;
            };
            for &control in view.controls {
                let value = values.get(control).unwrap();
                if let Err(error) = definition.control(control).unwrap().check(value) {
                    problems.push(format!("{name}: {coordinates:?}: {error}"));
                }
            }
        }
    }
    problems
}

#[test]
fn every_built_in_view_is_given_and_its_coordinates_ranges_keep_its_controls_in_theirs() {
    // Colour Calibration's hue and chroma, an exact view, reach darktable's chroma of 300
    // inside the operation's widened x and y (decision 27). White Balance's temperature
    // and tint, darktable's model of the coefficients, keep every temperature in range at
    // a colour raw's as-shot tint ([`GRID_EXEMPT`]).
    for image in images() {
        for tool in TOOLS {
            let mut problems = view_problems(*tool, &image, false);
            problems.extend(exempt_problems(*tool, &image));
            assert!(problems.is_empty(), "{problems:?}");
        }
    }
}

/// The grid over the views [`GRID_EXEMPT`] names: darktable's temperature and tint range
/// over lights whose coefficients are negative on most cameras (decision 30).
#[test]
#[ignore = "darktable's temperature and tint reach negative coefficients on most cameras (decision 30)"]
fn an_exempt_view_s_coordinates_keep_its_controls_in_their_ranges() {
    for image in images() {
        for tool in TOOLS {
            let problems = view_problems(*tool, &image, true);
            assert!(problems.is_empty(), "{} problems", problems.len());
        }
    }
}

/// Decision 88 hides Exposure's two camera rows and no other: every other control a
/// photo cannot use is drawn disabled, and hiding one needs a decision of its own.
#[test]
fn only_exposure_s_camera_rows_are_ever_hidden() {
    let hiding = [
        ("exposure", "undo_exposure_compensation"),
        ("exposure", "undo_highlight_protection"),
    ];
    for tool in TOOLS {
        let definition = tool.definition();
        for control in definition.controls {
            if hiding.contains(&(definition.tool.id, control.id)) {
                continue;
            }
            for image in images() {
                assert!(
                    tool.visible(control.id, &image),
                    "{}.{} hidden",
                    definition.tool.id,
                    control.id
                );
            }
        }
    }
}

#[test]
fn every_message_a_definition_implies_is_translated() {
    let known: BTreeSet<String> = apertrust_ui::i18n::message_ids().into_iter().collect();
    // The closed list of units is in ui.ftl, whether a tool uses each yet or not, with
    // the message that writes a value with each.
    let mut wanted: Vec<String> = Unit::ALL.map(messages::unit).into();
    wanted.extend(Unit::ALL.map(messages::unit_value));
    // The photos the label values are asked on: the sweep's, and one whose camera held
    // exposure back.
    let mut images = images();
    let mut held = images[1].clone();
    held.camera.as_mut().unwrap().highlight_preservation = 1.0;
    images.push(held);
    for tool in TOOLS {
        let definition = tool.definition();
        wanted.extend(messages::of(definition));
        // A label's value is the tool's code's, so each control that has one on some
        // photo needs its message.
        for control in definition.controls {
            if images
                .iter()
                .any(|image| tool.label_value(control.id, image).is_some())
            {
                wanted.push(messages::label_value(definition.tool.id, control.id));
            }
        }
        // A segmented choice draws an option a photo does not list disabled, with its
        // reason (decision 88), so each option some photo leaves out needs one.
        for row in definition.rows() {
            let Row::Choice {
                control,
                style: apertrust_tools::ChoiceStyle::Segmented,
                ..
            } = row
            else {
                continue;
            };
            let Some(ControlKind::Choice { options, .. }) =
                definition.control(control).map(|found| found.kind)
            else {
                continue;
            };
            for option in options {
                if images
                    .iter()
                    .any(|image| !tool.options(control, image).contains(option))
                {
                    wanted.push(messages::option_unavailable(
                        definition.tool.id,
                        control,
                        option,
                    ));
                }
            }
        }
        // A picker that is not ready is drawn disabled with its reason (decision 88), so
        // each picker some option of its words' setting leaves unready, with only the
        // settings that have a default, needs one.
        for picker in definition.pickers {
            let options = picker
                .words_by
                .and_then(|setting| Some((setting, definition.choice_setting(setting)?)));
            let tried: Vec<Vec<(&str, ControlValue)>> = match options {
                Some((setting, options)) => (0..options.len())
                    .map(|at| vec![(setting, ControlValue::Choice(at as u32))])
                    .collect(),
                None => vec![Vec::new()],
            };
            if tried
                .iter()
                .any(|settings| !tool.picker_ready(picker.id, settings))
            {
                wanted.push(messages::picker_unavailable(definition.tool.id, picker.id));
            }
        }
        // A step's summary in the History tab is the tool's code's, so each tool that
        // gives one needs its words.
        // So are a mark's words on the photo, a reading mode's with a place of each kind,
        // read and not.
        let stats = Some(PlaceStats { mean: -4.0 });
        let read = [
            (Placed::Point([0.5, 0.5]), stats),
            (Placed::Pointer, stats),
            (Placed::Pointer, None),
        ]
        .map(|(place, stats)| PlaceRead { place, stats });
        for image in &images {
            let defaults = tool.defaults(image, &Base::new(OPERATIONS, image));
            if let Some((id, _)) = tool.summary(&defaults, image) {
                wanted.push(id.to_owned());
            }
            for adjust in definition.adjust {
                for mark in tool.marks(adjust.id, Some(&defaults), None, &read, image) {
                    let lines = mark.label.into_iter().flat_map(|label| label.lines);
                    wanted.extend(lines.map(|line| line.id));
                }
            }
        }
    }
    let missing: Vec<&String> = wanted.iter().filter(|id| !known.contains(*id)).collect();
    assert!(missing.is_empty(), "no message for {missing:?}");
}

/// Every utility's labels, groups and settings have their words, as a processing tool's
/// rows do.
#[test]
fn every_message_a_utility_s_rows_imply_is_translated() {
    let known: BTreeSet<String> = apertrust_ui::i18n::message_ids().into_iter().collect();
    let wanted = UTILITIES.iter().flat_map(messages::of_utility);
    let missing: Vec<String> = wanted.filter(|id| !known.contains(id)).collect();
    assert!(missing.is_empty(), "no message for {missing:?}");
}

/// Every reason a tool gives for a disabled row has its words (`messages::unavailable`):
/// White Balance's, each in the state that gives it (decision 27).
#[test]
fn every_reason_a_tool_gives_for_a_disabled_row_is_translated() {
    let known: BTreeSet<String> = apertrust_ui::i18n::message_ids().into_iter().collect();
    let tool = &apertrust_tools::processing::white_balance::WhiteBalance;
    let raw = images().remove(1);
    let handed = ImageContext {
        cat_source: CatSource::OwnLight,
        ..raw.clone()
    };
    let mut camera = raw.camera.clone().expect("a raw");
    camera.xyz_to_camera = None;
    let no_matrix = ImageContext {
        camera: Some(camera.clone()),
        ..raw.clone()
    };
    camera.cfa = None;
    let monochrome = ImageContext {
        camera: Some(camera),
        ..raw.clone()
    };
    let mut reference = tool.defaults(&raw, &Base::new(OPERATIONS, &raw));
    reference.set("light", ControlValue::Choice(3));
    let states = [
        (&raw, &reference, "prepare_for_colour_calibration"),
        (
            &handed,
            &tool.defaults(&handed, &Base::new(OPERATIONS, &handed)),
            "temperature",
        ),
        (
            &handed,
            &tool.defaults(&handed, &Base::new(OPERATIONS, &handed)),
            "red",
        ),
        (
            &handed,
            &tool.defaults(&handed, &Base::new(OPERATIONS, &handed)),
            "spot",
        ),
        (
            &no_matrix,
            &tool.defaults(&no_matrix, &Base::new(OPERATIONS, &no_matrix)),
            "tint",
        ),
        (
            &monochrome,
            &tool.defaults(&monochrome, &Base::new(OPERATIONS, &monochrome)),
            "light",
        ),
    ];
    for (image, values, id) in states {
        assert!(!tool.available(id, values, image), "{id} available");
        let why = tool.unavailable(id, values, image).expect("a reason");
        let why = messages::unavailable("white_balance", why);
        assert!(known.contains(&why), "no message for {why}");
    }
}

/// [`check::drivers`] finds the one number control a parameter's binding moves: for every
/// row of every tool's mapping table that binds a number control to a parameter of the
/// operation's first instance, that control alone, whatever its id, on every photo.
#[test]
fn drivers_find_each_mapping_row_s_number_control() {
    let mut rows = 0;
    for image in &images() {
        for tool in TOOLS {
            let definition = tool.definition();
            for row in definition.mapping {
                let control = definition.control(row.control).unwrap();
                if !matches!(control.kind, ControlKind::Number { .. }) || row.param.instance != 0 {
                    continue;
                }
                // Lens Correction's Lensfun controls bind only with its gate lifted.
                let gated = definition.tool.id == "lens_correction"
                    && lensfun::LENSFUN_ONLY.contains(&row.control);
                let found = check::drivers(
                    if gated { &Ungated } else { *tool },
                    OPERATIONS,
                    image,
                    row.param.operation,
                    row.param.param,
                );
                let found: Vec<_> = found.iter().map(|control| control.id).collect();
                assert_eq!(
                    found,
                    [row.control],
                    "{}: {}.{}",
                    definition.tool.id,
                    row.param.operation,
                    row.param.param
                );
                rows += 1;
            }
        }
    }
    assert!(rows > 50, "{rows} rows");
}

/// Where a tool's table is its binding's own, or its control's id differs from the
/// parameter's, [`check::drivers`] still finds the control: Rotate and Perspective's lens
/// shift, Colour Equalizer's white point, AgX's white point; and it names every control
/// of a parameter several move, which a client refuses, or none where no number control
/// does, a choice's or a tool's other method's.
#[test]
fn drivers_find_a_control_whose_id_differs_from_the_parameter_s() {
    let image = ImageContext::full(6000, 4000);
    for (id, operation, param, controls) in [
        (
            "rotate_and_perspective",
            "ashift",
            "lensshift_v",
            &["lens_shift_vertical"][..],
        ),
        (
            "rotate_and_perspective",
            "ashift",
            "rotation",
            &["rotation"],
        ),
        (
            "colour_equalizer",
            "colorequal",
            "white_level",
            &["white_point"],
        ),
        (
            "dynamic_range",
            "agx",
            "range_white_relative_ev",
            &["agx_white_point"],
        ),
        (
            "dynamic_range",
            "agx",
            "curve_pivot_x",
            &["agx_black_point", "agx_white_point", "agx_subject_exposure"],
        ),
        ("exposure", "exposure", "mode", &[]),
        ("exposure", "exposure", "no_such_param", &[]),
    ] {
        let tool = TOOLS
            .iter()
            .find(|tool| tool.definition().tool.id == id)
            .unwrap();
        let mut found: Vec<_> = check::drivers(*tool, OPERATIONS, &image, operation, param)
            .iter()
            .map(|control| control.id)
            .collect();
        found.sort_unstable();
        let mut expected = controls.to_vec();
        expected.sort_unstable();
        assert_eq!(found, expected, "{operation}.{param}");
    }
}
