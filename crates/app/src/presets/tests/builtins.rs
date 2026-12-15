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

//! The processing tools' built-in presets, darktable's (decision 106): each file written
//! by its tool's own tables from darktable's preset, every control held to darktable's
//! parameter, its name in the four languages, and a preset applied over an edit setting the
//! whole tool.

use apertrust_engine::edit::Edit;
use apertrust_tools::{ControlKind, TOOLS};

use super::*;
use crate::presets::groups;
use crate::testing::darktable::{self, Preset};

/// The processing tools that have presets built in, in the library's order.
const TOOLS_WITH_BUILTINS: &[&str] = &[
    "exposure",
    "vignette",
    "colour_balance",
    "colour_calibration",
    "colour_equalizer",
    "tone_equalizer",
    "curves",
    "dynamic_range",
];

/// The controls a built-in preset of `tool` with `values` holds: every control of the
/// tool, but a Dynamic range preset holds its method's and Method alone, setting the method
/// as darktable's preset of its module does (decision 142).
fn held(tool: &dyn ProcessingTool, values: &ToolValues) -> Vec<&'static apertrust_tools::Control> {
    use apertrust_tools::processing::dynamic_range::{self, METHOD, METHODS};
    let definition = tool.definition();
    let all = definition.controls.iter();
    if definition.tool.id != "dynamic_range" {
        return all.collect();
    }
    let Some(ControlValue::Choice(index)) = values.get(METHOD) else {
        panic!("a Dynamic range preset holds its method");
    };
    let method = METHODS[*index as usize];
    all.filter(|c| dynamic_range::of_method(c.id, method))
        .collect()
}

/// Every processing tool's built-in preset, each by its tool's id and its own, with its file
/// read, in the library's order.
fn stored() -> Vec<(&'static str, &'static str, Stored)> {
    (TOOLS_WITH_BUILTINS.iter())
        .flat_map(|tool| (files::builtins(tool).into_iter()).map(|(id, s)| (*tool, id, s)))
        .collect()
}

/// How far f32's rounding may take a control's `number` from darktable's parameter
/// `param` scaled: `ulps` units of the larger of the number and what scaling it took off
/// ([`darktable::offset`]), at least 1.
fn noise(tool: &str, param: &str, number: f32, ulps: f32) -> f32 {
    let size = number.abs() + darktable::offset(tool, param).abs();
    ulps * f32::EPSILON * size.max(1.0)
}

/// `preset`'s values as its file holds them: every control at darktable's parameter as the
/// tool's tables show it, in f32 as they compute it, so a preset's values are those an
/// import of darktable's preset gives and those a preset row writes for the same values
/// (AgX's Colour style, its primaries); a number within f32's rounding of the control's default is the
/// default, as the tool holds it (Colour balance's fulcrums' 18.45 %). On where the tool is
/// switched, as darktable's preset turns its module on.
fn values_of(preset: &Preset) -> ToolValues {
    let definition = darktable::tool(preset.tool).definition();
    let mut values = ToolValues::new();
    for (param, control, value) in darktable::controls(preset) {
        let value = match (value, definition.control(control).map(|c| c.default())) {
            (ControlValue::Number(number), Some(ControlValue::Number(default)))
                if (default - number).abs() <= noise(preset.tool, param, number, 4.0) =>
            {
                ControlValue::Number(default)
            }
            (value, _) => value,
        };
        values.set(control, value);
    }
    values.set_on(definition, true);
    values
}

/// `preset`'s file as its tool's tables write it, its British English name its own.
fn file_of(preset: &Preset) -> String {
    let words = Translator::new(Locale::EnGb);
    let definition = darktable::tool(preset.tool).definition();
    let mut stored = Stored::new(Kind::Preset, &builtin_name(preset.tool, preset.id, &words));
    stored.entries = vec![tool_entry(definition, &values_of(preset))];
    stored.to_xml("0.1.0")
}

/// Each built-in preset's file is what its tool's tables write from darktable's preset:
/// `APERTRUST_BLESS=1` writes them, to be reviewed as a change of values.
#[test]
fn each_built_in_preset_is_written_by_its_tool_s_tables() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/presets");
    let bless = std::env::var_os("APERTRUST_BLESS").is_some();
    for preset in darktable::builtins() {
        let path = data
            .join(preset.tool)
            .join(format!("{}.appreset", preset.id));
        let written = file_of(&preset);
        if bless {
            fs::write(&path, &written).unwrap();
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, written, "{}", path.display());
    }
}

/// Each built-in preset holds every control of its tool at darktable's parameter as the
/// control shows it, read through the engine as a person's preset is, and its tool on where
/// it is switched; the list is the library's, and each name its file's in British English.
#[test]
fn each_built_in_preset_reads_back_to_its_darktable_preset_control_by_control() {
    use apertrust_tools::ControlValue::Number;
    let words = Translator::new(Locale::EnGb);
    let presets = darktable::builtins();
    let stored = stored();
    let ids: Vec<(&str, &str)> = stored.iter().map(|(tool, id, _)| (*tool, *id)).collect();
    let expected: Vec<(&str, &str)> = presets.iter().map(|p| (p.tool, p.id)).collect();
    assert_eq!(ids, expected);
    for (preset, (tool, id, file)) in presets.iter().zip(&stored) {
        assert_eq!(builtin_name(tool, id, &words), file.name, "{id}");
        let [entry] = file.entries.as_slice() else {
            panic!("{id}: one entry");
        };
        let (of, values) = tool_values(entry, TOOLS, apertrust_tools::RETIRED).unwrap();
        assert_eq!(of, *tool, "{id}");
        let definition = darktable::tool(tool).definition();
        assert!(values.is_on(definition), "{id}");
        for control in held(darktable::tool(tool), &values) {
            let read = values.get(control.id);
            // A field darktable's setup never reads, simple tone curve's blending, is
            // skipped: `controls` gives its control's default, which the file holds.
            let want = (darktable::controls(preset).into_iter())
                .find(|(_, c, _)| *c == control.id)
                .map(|(param, _, v)| (param, v));
            match (read, want) {
                (Some(Number(read)), Some((param, Number(want)))) => {
                    let near = (read - want).abs() <= noise(tool, param, want, 4.0);
                    assert!(near, "{id}: {} is {read}, darktable's {want}", control.id);
                }
                (Some(read), Some((_, want))) => assert_eq!(*read, want, "{id}: {}", control.id),
                (read, want) => panic!("{id}: {} is {read:?}, darktable's {want:?}", control.id),
            }
        }
    }
}

/// Each built-in preset has its own name in every language, never its message's id.
#[test]
fn each_built_in_preset_has_a_name_in_every_language() {
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let words = Translator::new(locale);
        for (tool, id, _) in stored() {
            let name = builtin_name(tool, id, &words);
            assert_ne!(name, format!("preset-{tool}-{id}"), "{locale:?}");
        }
    }
}

/// The built-in presets fall into the same families in every language as in British
/// English: two of a tool's presets share a group in one exactly where they share it in the
/// other, and one in no group is in none, so the families sit under a heading whichever
/// language the person reads; no name is still written with the `·` of the flat list.
#[test]
fn each_built_in_preset_groups_alike_in_every_language() {
    let english = Translator::new(Locale::EnGb);
    let groups_in = |words: &Translator| -> Vec<(&str, Option<String>)> {
        stored()
            .into_iter()
            .map(|(tool, id, _)| {
                let name = builtin_name(tool, id, words);
                let (group, own) = groups::split(&name);
                assert!(!own.is_empty() && !name.contains(" · "), "{id}: {name}");
                (tool, group.map(str::to_owned))
            })
            .collect()
    };
    // Whether presets `a` and `b` share a group: the same tool's, and one of a name.
    let shared =
        |of: &[(&str, Option<String>)], a: usize, b: usize| of[a].1.is_some() && of[a] == of[b];
    let in_english = groups_in(&english);
    for locale in [Locale::EnUs, Locale::Uk, Locale::Pl] {
        let there = groups_in(&Translator::new(locale));
        for a in 0..there.len() {
            let grouped = (there[a].1.is_some(), in_english[a].1.is_some());
            assert_eq!(
                grouped.0, grouped.1,
                "{locale:?}: preset {a}, {:?}",
                there[a]
            );
            for b in 0..there.len() {
                assert_eq!(
                    shared(&there, a, b),
                    shared(&in_english, a, b),
                    "{locale:?}: {:?} and {:?}",
                    there[a],
                    there[b]
                );
            }
        }
    }
    // The families of presets are the groups with more than one preset: each tool's.
    let mut groups: Vec<(&str, String)> = Vec::new();
    for (tool, id, _) in stored() {
        let name = builtin_name(tool, id, &english);
        if let Some(group) = groups::split(&name).0 {
            groups.push((tool, group.to_owned()));
        }
    }
    groups.dedup();
    let groups: Vec<String> = groups
        .into_iter()
        .map(|(tool, group)| format!("{tool}: {group}"))
        .collect();
    assert_eq!(
        groups,
        [
            "colour_calibration: Monochrome",
            "colour_calibration: Channel swap",
            "tone_equalizer: Compress shadows and highlights",
            "tone_equalizer: Contrast tone curve",
            "curves: Contrast",
            "curves: Non-contrast curve",
            "dynamic_range: AgX",
            "dynamic_range: AgX | Blender-like",
            "dynamic_range: AgX | Sigmoid-like",
            "dynamic_range: AgX",
            "dynamic_range: Sigmoid",
        ]
    );
}

/// A value of `control` other than `kept`, which the photo takes: a number a third of the
/// way along its range, past it where that is `kept`, an option not ported never, a curve
/// bent; `kept` itself where the control has no other.
fn other(control: &apertrust_tools::Control, kept: &ControlValue) -> ControlValue {
    match (control.kind, kept) {
        (ControlKind::Number { min, max, .. }, ControlValue::Number(kept)) => {
            let third = min + (max - min) / 3.0;
            let value = if third == *kept {
                third + (max - min) / 3.0
            } else {
                third
            };
            ControlValue::Number(value)
        }
        (
            ControlKind::Choice {
                options, unported, ..
            },
            ControlValue::Choice(kept),
        ) => (0..)
            .zip(options)
            .find(|(index, option)| *index != *kept && !unported.contains(*option))
            .map_or(ControlValue::Choice(*kept), |(index, _)| {
                ControlValue::Choice(index)
            }),
        (_, ControlValue::Bool(kept)) => ControlValue::Bool(!kept),
        (_, ControlValue::Points(kept)) => {
            let bent = vec![[0.0, 0.0], [0.5, 0.6], [1.0, 1.0]];
            let other = vec![[0.0, 0.0], [0.5, 0.4], [1.0, 1.0]];
            ControlValue::Points(if *kept == bent { other } else { bent })
        }
        (_, kept) => kept.clone(),
    }
}

/// A built-in preset applied over an edit setting every control elsewhere leaves no control
/// at its earlier value: the preset holds each, as `SetTool` makes the tool's values
/// exactly the preset's and darktable's preset copies its whole parameters.
#[test]
fn a_built_in_preset_applied_over_an_edit_sets_every_control() {
    let image = apertrust_tools::testing::image();
    for (tool, id, file) in stored() {
        let found = darktable::tool(tool);
        let definition = found.definition();
        let (_, values) = tool_values(&file.entries[0], TOOLS, apertrust_tools::RETIRED).unwrap();
        let mut earlier = ToolValues::new();
        for control in definition.controls {
            let kept = values.get(control.id).cloned();
            earlier.set(
                control.id,
                other(control, &kept.unwrap_or(control.default())),
            );
        }
        for control in held(found, &values) {
            assert!(
                values.get(control.id).is_some(),
                "{id}: {} held",
                control.id
            );
        }
        earlier.set_on(definition, true);
        let mut edit = Edit::default();
        edit.set_tool(found, &earlier, &image).unwrap();
        edit.set_tool(found, &values, &image).unwrap();
        edit.redraw(&[found], &image);
        let now = edit.tool(tool).expect("the tool's values");
        for control in definition.controls {
            assert_eq!(
                now.get(control.id),
                values.get(control.id),
                "{id}: {}",
                control.id
            );
        }
        assert!(edit.is_on(found), "{id}");
    }
}

/// A Dynamic range preset laid on the tool's values now (decision 142): one of a method
/// sets that method and its controls, those it holds nothing of to their defaults, and
/// keeps the other method's values; a person's preset holding both methods' values sets
/// both. Another tool's preset is its values as they are.
#[test]
fn a_dynamic_range_preset_keeps_the_other_method_s_values() {
    let mut state = (crate::testing::mirror::mirror().values.tools.into_iter())
        .find(|state| state.tool == "dynamic_range")
        .expect("Dynamic range's values");
    for control in &mut state.controls {
        control.value = match control.control {
            "agx_white_point" => ControlValue::Number(8.0),
            "sigmoid_contrast" => ControlValue::Number(2.0),
            "sigmoid_restore" => ControlValue::Number(40.0),
            _ => continue,
        };
    }
    let definition = darktable::tool("dynamic_range").definition();
    let laid = |set: &[(&str, ControlValue)]| {
        let mut values = ToolValues::new();
        for (control, value) in set {
            values.set(control, value.clone());
        }
        laid_on(definition, Some(&state), values)
    };
    let sigmoid = ControlValue::Choice(0);
    let one = laid(&[
        ("method", sigmoid.clone()),
        ("sigmoid_contrast", ControlValue::Number(1.5)),
    ]);
    assert_eq!(one.get("method"), Some(&sigmoid));
    assert_eq!(
        one.get("sigmoid_contrast"),
        Some(&ControlValue::Number(1.5))
    );
    assert_eq!(one.get("sigmoid_restore"), None);
    assert_eq!(one.get("agx_white_point"), Some(&ControlValue::Number(8.0)));
    let both = laid(&[
        ("agx_white_point", ControlValue::Number(5.0)),
        ("sigmoid_contrast", ControlValue::Number(3.0)),
    ]);
    assert_eq!(
        both.get("agx_white_point"),
        Some(&ControlValue::Number(5.0))
    );
    assert_eq!(
        both.get("sigmoid_contrast"),
        Some(&ControlValue::Number(3.0))
    );
    let vignette = darktable::tool("vignette").definition();
    assert_eq!(
        laid_on(vignette, Some(&state), ToolValues::new()),
        ToolValues::new()
    );
}

/// Magic Lantern defaults bound on a colour raw gives the operation darktable's black, 0,
/// exactly: Black level correction holds the offset over the raw's own black.
#[test]
fn magic_lantern_defaults_binds_darktable_s_black_on_a_colour_raw() {
    use apertrust_plugin::Value;
    use apertrust_tools::Base;
    use apertrust_tools::processing::exposure::Exposure;
    let image = apertrust_tools::testing::image();
    let base = Base::new(apertrust_operations::OPERATIONS, &image);
    assert_eq!(base.float("exposure", "black"), darktable::COLOUR_RAW_BLACK);
    let (_, _, file) = (stored().into_iter())
        .find(|(tool, _, _)| *tool == "exposure")
        .unwrap();
    let (_, values) = tool_values(&file.entries[0], TOOLS, apertrust_tools::RETIRED).unwrap();
    let black = (Exposure.bind(&values, &image, &base).into_iter())
        .find(|setting| setting.param == "black")
        .map(|setting| setting.value);
    assert_eq!(black, Some(Value::Float(0.0)));
}

/// What Vignetting's pull-down holds with the person's preset `Soft` in `folder`, Soft
/// chosen last, as (item, words) each.
fn vignetting_items(folder: &Path, state: &ToolState) -> Vec<(Option<Item>, String)> {
    use apertrust_tools::processing::vignetting::Vignetting;
    let menu = Menu {
        folder: folder.to_owned(),
        chosen: Some("Soft".to_owned()),
        alerts: true,
    };
    let words = Translator::new(Locale::EnGb);
    let listed = read(folder, &Vignetting);
    let builtins = tool_builtins(&Vignetting);
    (entries(&Vignetting, state, (&builtins, &listed), &menu, &words).into_iter())
        .filter_map(|entry| match entry {
            MenuEntry::Item(item) => Some((Item::of(&item.id), item.text)),
            _ => None,
        })
        .collect()
}

/// A processing tool's built-in presets come after Default settings and before the
/// person's, chosen by their ids; Rename… and Delete… act on the person's alone, and a
/// built-in's name is taken for a new preset.
#[test]
fn a_tool_s_built_in_presets_come_between_default_settings_and_the_person_s() {
    use apertrust_tools::processing::vignetting::Vignetting;
    let folder = scratch("builtins");
    let mut soft = state_of(&Vignetting);
    (soft.off, soft.enabled) = (false, true);
    save(&folder, &Vignetting, &soft, ("Soft", None), "0.1.0").unwrap();
    let items = vignetting_items(&folder, &soft);
    let builtin = Some(Item::Builtin("lomo".to_owned()));
    let soft_item = Some(Item::Apply("Soft".to_owned()));
    let order: Vec<&Option<Item>> = items.iter().take(3).map(|(item, _)| item).collect();
    assert_eq!(order, [&Some(Item::Default), &builtin, &soft_item]);
    assert_eq!(items[1].1, "Lomo");
    assert!(
        items
            .iter()
            .any(|(item, _)| *item == Some(Item::Rename("Soft".into())))
    );
    assert!(
        !items
            .iter()
            .any(|(item, _)| *item == Some(Item::Rename("Lomo".into())))
    );
    let words = Translator::new(Locale::EnGb);
    assert!(taken(&folder, &Vignetting, &words).contains(&"Lomo".to_owned()));
    let _ = fs::remove_dir_all(&folder);
}

/// Choosing a built-in preset is one step of `SetTool` with every control of the tool,
/// noted with its name in the language shown; an id the tool has none of sends nothing.
#[test]
fn a_built_in_preset_is_applied_as_one_step_with_every_control() {
    use apertrust_engine::session::Command;
    use apertrust_tools::processing::vignetting::Vignetting;
    let words = Translator::new(Locale::Uk);
    let Some(Command::Step { note, commands, .. }) = builtin(&Vignetting, "lomo", None, &words)
    else {
        panic!("a step");
    };
    let args = vec![("name".to_owned(), "Ломо".to_owned())];
    assert_eq!(
        note,
        Some(Note::Message {
            id: NOTE.to_owned(),
            args
        })
    );
    let [Command::SetTool { tool, values }] = commands.as_slice() else {
        panic!("one SetTool");
    };
    assert_eq!(tool, "vignette");
    for control in Vignetting.definition().controls {
        assert!(values.get(control.id).is_some(), "{}", control.id);
    }
    assert!(builtin(&Vignetting, "none", None, &words).is_none());
}

/// Each of Dynamic range's built-in presets reads, once applied, as the Colour style option
/// of its primaries: both write darktable's primaries, value for value.
#[test]
fn each_agx_built_in_preset_shows_its_primaries_colour_style_option() {
    let image = apertrust_tools::testing::image();
    let found = darktable::tool("dynamic_range");
    let agx = stored()
        .into_iter()
        .filter(|(tool, id, _)| *tool == "dynamic_range" && id.starts_with("agx-"));
    for (_, id, file) in agx {
        let (_, values) = tool_values(&file.entries[0], TOOLS, apertrust_tools::RETIRED).unwrap();
        let mut controls = found.definition().defaults();
        for control in held(found, &values) {
            let value = values.get(control.id).expect("every control held");
            controls.set(control.id, value.clone());
        }
        let option = match id {
            "agx-unmodified" => "unmodified",
            "agx-blender-like" | "agx-blender-like-punchy" | "agx-sigmoid-like" => "blender_like",
            _ => "smooth",
        };
        let shown = found.matching("agx_colour_style", &controls, &image);
        assert_eq!(shown.as_deref(), Some(option), "{id}");
    }
}
