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

//! `docs/tools/darktable-mapping.md`, which records how each processing tool's controls
//! map to darktable's module parameters (decision 51), generated from the real bindings:
//! each control is set alone, off its default, on a colour raw, and the operation
//! parameters `bind` then sets are read back. The test fails when the file differs;
//! `APERTRUST_BLESS=1` rewrites it, and the review reads the diff:
//!
//! ```sh
//! APERTRUST_BLESS=1 cargo test -p apertrust-tools --test darktable_mapping
//! ```

#[expect(
    dead_code,
    reason = "the mapping reads only the colour raw's image context"
)]
mod common;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use apertrust_operations::OPERATIONS;
use apertrust_operations::lens::LENSFUN;
use apertrust_plugin::{FujifilmCorrection, ImageContext, Kind, LensCorrection, Value};
use apertrust_tools::processing::lens_correction::{Ungated, lensfun};
use apertrust_tools::{
    Base, Control, ControlKind, ControlValue, Owned, ProcessingTool, Row, Setting, TOOLS,
    ToolValues, messages,
};
use apertrust_ui::{Locale, Translator};

/// An operation parameter of one instance, `(operation, parameter, instance)` (decision
/// 140).
type Key = (&'static str, &'static str, u32);

/// A control set alone to one value, and what each parameter it moves then holds.
struct Probe {
    value: ControlValue,
    /// In the order of [`Mapping::params`].
    params: Vec<Option<Value>>,
}

/// What probing one control found: the parameters it moves and what they hold at each
/// value tried.
struct Mapping {
    id: &'static str,
    params: Vec<Key>,
    probes: Vec<Probe>,
}

/// One tool probed: its controls' mappings, the parameters it fixes and those it owns that
/// no control moved.
struct Probed {
    controls: Vec<Mapping>,
    fixed: Vec<Key>,
    unmoved: Vec<Key>,
}

/// The values a number is probed at: a fifth, a half and four fifths of its range, to two
/// significant figures, those off its default.
fn number_probes(min: f32, max: f32, default: f32) -> Vec<f32> {
    let mut probes: Vec<f32> = Vec::new();
    for share in [0.2, 0.5, 0.8] {
        let value = min + (max - min) * share;
        let value = if value == 0.0 {
            value
        } else {
            let magnitude = 10f32.powi(value.abs().log10().floor() as i32 - 1);
            ((value / magnitude).round() * magnitude).clamp(min, max)
        };
        if value != default && !probes.contains(&value) {
            probes.push(value);
        }
    }
    probes
}

/// The values `control` is probed at, a choice's default option and a toggle's both
/// states included, since its mapping lists each; none for a control not ported.
fn values_of(control: &Control) -> Vec<ControlValue> {
    if control.unported {
        return Vec::new();
    }
    match control.kind {
        ControlKind::Number {
            min, max, default, ..
        } => (number_probes(min, max, default).into_iter())
            .map(ControlValue::Number)
            .collect(),
        ControlKind::Choice {
            options, unported, ..
        } => (0..options.len() as u32)
            .filter(|&i| !unported.contains(&options[i as usize]))
            .map(ControlValue::Choice)
            .collect(),
        ControlKind::Bool { .. } => vec![ControlValue::Bool(false), ControlValue::Bool(true)],
        ControlKind::Points { .. } => vec![ControlValue::Points(vec![
            [0.0, 0.0],
            [0.5, 0.75],
            [1.0, 1.0],
        ])],
        // A name off the default, which none of the tools' text controls holds.
        ControlKind::Text { default, .. } => {
            let name = "Apertrust";
            debug_assert_ne!(default, name);
            vec![ControlValue::Text(name.to_owned())]
        }
    }
}

/// Whether `control` is one of Lens Correction's that acts only under its Lensfun method,
/// which is probed against that method's own untouched state, not the photo's default.
fn lensfun_only(tool: &dyn ProcessingTool, control: &str) -> bool {
    tool.definition().tool.id == "lens_correction" && lensfun::LENSFUN_ONLY.contains(&control)
}

/// What `tool`'s binding sets with `control` alone at a value, as the session binds it:
/// the tool on, only controls off their defaults, a Dynamic Range control's method
/// chosen, which its binding binds alone (decision 142), and Lens Correction's Lensfun
/// method for a control that acts only under it ([`lensfun_only`]).
fn bound(
    tool: &dyn ProcessingTool,
    control: Option<(&str, &ControlValue)>,
    image: &ImageContext,
    base: &Base,
) -> Result<Vec<Setting>, String> {
    // Lens Correction's Lensfun method binds only with its gate lifted; the page records
    // what it will bind (`lens_correction::Ungated`).
    let lensfun = ControlValue::Choice(LENSFUN);
    let tool: &dyn ProcessingTool = match control {
        Some((id, value))
            if lensfun_only(tool, id)
                || (tool.definition().tool.id == "lens_correction"
                    && id == "method"
                    && *value == lensfun) =>
        {
            &Ungated
        }
        _ => tool,
    };
    let definition = tool.definition();
    let mut values = ToolValues::new();
    values.set_on(definition, true);
    if let Some((id, value)) = control {
        if definition.tool.id == "dynamic_range" {
            use apertrust_tools::processing::dynamic_range::{METHOD, METHODS, of_method};
            let method = (0..)
                .zip(METHODS)
                .find(|(_, m)| id != METHOD && of_method(id, m));
            if let Some((index, _)) = method {
                values.set(METHOD, ControlValue::Choice(index));
            }
        }
        if lensfun_only(tool, id) {
            values.set("method", ControlValue::Choice(LENSFUN));
        }
        values.set(id, value.clone());
    }
    let values = values.off_defaults(&tool.defaults(image, &Base::new(OPERATIONS, image)));
    catch_unwind(AssertUnwindSafe(|| tool.bind(&values, image, base)))
        .map_err(|_| format!("`{}`'s binding panicked", definition.tool.id))
}

/// The parameter `key` as `settings` leave it: set, or the operation's own for the photo.
fn held(settings: &[Setting], key: Key, base: &Base) -> Option<Value> {
    (settings.iter())
        .find(|set| (set.operation, set.param, set.instance) == key)
        .map(|set| set.value.clone())
        .or_else(|| base.get(key.0, key.1))
}

/// Probes every control of `tool` on `image`, one at a time: the parameters whose value
/// differs from the tool's untouched state at some probed value are the ones the control
/// moves.
///
/// This records today's bindings. Once each tool declares its mapping as a table
/// (decision 51), [`document`] reads [`Probed`] from the tables instead, and this
/// function goes.
fn probe(tool: &dyn ProcessingTool, image: &ImageContext, base: &Base) -> Result<Probed, String> {
    let untouched = bound(tool, None, image, base)?;
    let mut controls = Vec::new();
    for control in tool.definition().controls {
        let untouched = if lensfun_only(tool, control.id) {
            let lensfun = ControlValue::Choice(LENSFUN);
            bound(tool, Some(("method", &lensfun)), image, base)?
        } else {
            untouched.clone()
        };
        let mut tried = Vec::new();
        for value in values_of(control) {
            let settings = bound(tool, Some((control.id, &value)), image, base)?;
            tried.push((value, settings));
        }
        let keys: BTreeSet<Key> = (tried.iter().map(|(_, settings)| settings))
            .chain([&untouched])
            .flatten()
            .map(|set| (set.operation, set.param, set.instance))
            .collect();
        let params: Vec<Key> = keys
            .into_iter()
            .filter(|&key| {
                let before = held(&untouched, key, base);
                (tried.iter()).any(|(_, settings)| held(settings, key, base) != before)
            })
            .collect();
        let probes = (tried.iter())
            .map(|(value, settings)| Probe {
                value: value.clone(),
                params: params
                    .iter()
                    .map(|&key| held(settings, key, base))
                    .collect(),
            })
            .collect();
        controls.push(Mapping {
            id: control.id,
            params,
            probes,
        });
    }
    let moved: BTreeSet<Key> = controls.iter().flat_map(|c| c.params.clone()).collect();
    let key = |owned: &Owned| (owned.operation, owned.param, owned.instance);
    let fixed: Vec<Key> = tool.fixed().iter().map(key).collect();
    let unmoved = (tool.owns().iter().map(key))
        .filter(|owned| !moved.contains(owned) && !fixed.contains(owned))
        .collect();
    Ok(Probed {
        controls,
        fixed,
        unmoved,
    })
}

/// A number to six decimals, as short as it goes.
fn number(value: f32) -> String {
    let rounded = (f64::from(value) * 1e6).round() / 1e6 + 0.0;
    rounded.to_string()
}

/// A parameter's value as darktable stores it, a choice by its enum's name where the
/// operation's schema has one, its number otherwise.
fn shown(key: Key, value: Option<Value>) -> String {
    match value {
        None => "none".to_owned(),
        Some(Value::Float(v)) => number(v),
        Some(Value::Int(v)) => v.to_string(),
        Some(Value::Bool(v)) => v.to_string(),
        Some(Value::Text(text)) => format!("{text:?}"),
        Some(Value::Choice(index)) => {
            let schema = (OPERATIONS.iter())
                .find(|operation| operation.manifest().id == key.0)
                .map(|operation| operation.schema());
            match (schema.and_then(|schema| schema.param(key.1))).map(|param| param.kind) {
                Some(Kind::Choice { choices, .. }) => choices
                    .get(index as usize)
                    .map_or(index.to_string(), |name| format!("`{name}`")),
                _ => index.to_string(),
            }
        }
    }
}

/// Whether the parameter holds exactly what the control does.
fn as_is(value: &ControlValue, param: Option<Value>) -> bool {
    match (value, param) {
        (ControlValue::Number(v), Some(Value::Float(p))) => {
            (p - v).abs() <= 1e-4 * v.abs().max(1.0)
        }
        (ControlValue::Number(v), Some(Value::Int(p))) => (p as f32 - v).abs() <= 1e-4,
        (ControlValue::Bool(v), Some(Value::Bool(p))) => *v == p,
        (ControlValue::Choice(v), Some(Value::Choice(p))) => *v == p,
        (ControlValue::Text(v), Some(Value::Text(p))) => *v == p,
        _ => false,
    }
}

/// A parameter as `operation.parameter`, its instance after it where it is not the first.
fn key_text(key: Key) -> String {
    match key.2 {
        0 => format!("`{}.{}`", key.0, key.1),
        instance => format!("`{}.{}` of instance {instance}", key.0, key.1),
    }
}

/// A control as the page names it, its English label and its id: `Exposure (`exposure`)`.
fn named(words: &Translator, tool: &str, control: &str) -> String {
    format!(
        "{} (`{control}`)",
        words.text(&messages::label(tool, control))
    )
}

/// One mapped control's rows: for a number or a toggle a row for each parameter it moves,
/// "same value" or the probed pairs; for a choice a row, then one for each option.
fn rows(words: &Translator, tool: &dyn ProcessingTool, mapping: &Mapping, out: &mut String) {
    let tool_id = tool.definition().tool.id;
    let control = (tool.definition().control(mapping.id)).expect("a control of the tool");
    let name = named(words, tool_id, mapping.id);
    let ControlKind::Choice {
        options, unported, ..
    } = control.kind
    else {
        // A toggle drawn the other way round stores the parameter as it is.
        let inverted = (tool.definition().rows()).any(
            |row| matches!(row, Row::InvertedToggle { control, .. } if *control == mapping.id),
        );
        for (i, &key) in mapping.params.iter().enumerate() {
            let mapped = if inverted {
                "same value, shown inverted".to_owned()
            } else if (mapping.probes.iter()).all(|p| as_is(&p.value, p.params[i].clone())) {
                "same value".to_owned()
            } else if matches!(control.kind, ControlKind::Points { .. }) {
                "from the points, see the tool's page".to_owned()
            } else {
                let pairs = (mapping.probes.iter()).map(|p| {
                    let value = match &p.value {
                        ControlValue::Number(v) => number(*v),
                        other => control.text(other),
                    };
                    format!("{value} → {}", shown(key, p.params[i].clone()))
                });
                pairs.collect::<Vec<_>>().join("; ")
            };
            writeln!(out, "| {name} | {} | {mapped} |", key_text(key)).unwrap();
        }
        return;
    };
    let params: Vec<String> = mapping.params.iter().map(|&key| key_text(key)).collect();
    writeln!(out, "| {name} | {} | one of: |", params.join(", ")).unwrap();
    // Each option's label with its id, and what its parameters take.
    let each: Vec<(String, String)> = (options.iter().enumerate())
        .map(|(index, option)| {
            let label = words.text(&messages::option(tool_id, mapping.id, option));
            let mapped = if unported.contains(option) {
                "not ported".to_owned()
            } else {
                let probe = (mapping.probes.iter())
                    .find(|p| p.value == ControlValue::Choice(index as u32))
                    .expect("a probe for each ported option");
                if let [key] = mapping.params[..] {
                    shown(key, probe.params[0].clone())
                } else {
                    (mapping.params.iter().zip(&probe.params))
                        .map(|(&key, value)| {
                            format!("{} = {}", key_text(key), shown(key, value.clone()))
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                }
            };
            (format!("{label} (`{option}`)"), mapped)
        })
        .collect();
    let camera = (tool_id, mapping.id) == ("white_balance", "light");
    let mut at = 0;
    while at < each.len() {
        let mapped = &each[at].1;
        let run = (each[at..].iter())
            .take_while(|(_, other)| other == mapped)
            .count();
        if run > MOST_OPTIONS_LISTED && mapped != "not ported" {
            // Many options that all take one value are one row.
            let (what, mapped) = if camera {
                (
                    "the camera's presets (darktable's `wb_presets.json`, by the photo's camera)"
                        .to_owned(),
                    "`camera`, with the preset's coefficients in `red`, `green`, `blue`",
                )
            } else {
                let (first, last) = (&each[at].0, &each[at + run - 1].0);
                (format!("{first} … {last} ({run} options)"), mapped.as_str())
            };
            writeln!(out, "| ↳ {what} | | {mapped} |").unwrap();
            at += run;
        } else {
            writeln!(out, "| ↳ {} | | {mapped} |", each[at].0).unwrap();
            at += 1;
        }
    }
}

/// The most options of a choice that take one value, one after another, still listed one
/// by one.
const MOST_OPTIONS_LISTED: usize = 10;

const INTRO: &str = "\
# How the tools' controls map to darktable's parameters

Each processing tool's controls against darktable's module parameters, for the import of darktable's edits (decision 51). A tool and its controls are named by their English labels and ids (decision 136); the operation parameters stay darktable's, written `operation.parameter`.

## How to read this

- A row is one control and the darktable parameter it sets. \"Same value\" means the parameter holds what the control shows; otherwise the row gives a few probed pairs, `ours → darktable's`, which show a transfer such as AgX's pivot in EV. \"Same value, shown inverted\" means the parameter holds what the control stores, but its toggle shows the opposite.
- A choice has a row for each option, with the value its parameter takes: darktable's enum name where the operation's schema has one, its number otherwise.
- Under each table: the controls that move no operation parameter when set alone, the controls with only their default ported, and the parameters the tool holds with no control.

This file is generated from the real bindings by `crates/tools/tests/darktable_mapping.rs`: each control is set alone, off its default, on a colour raw, and the parameters `bind` then sets are read back, so a control that only moves a parameter together with another is not seen. A change to a tool's page shows as a change here. When a binding changes on purpose, regenerate it and review the diff:

```sh
APERTRUST_BLESS=1 cargo test -p apertrust-tools --test darktable_mapping
```

## Tools
";

/// A heading's anchor, as GitHub makes it: lower case, spaces as hyphens, other
/// punctuation dropped.
fn anchor(heading: &str) -> String {
    (heading.chars())
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c.to_lowercase().next().unwrap_or(c)),
            _ => None,
        })
        .collect()
}

/// A tool's section heading: its label, its id and darktable's modules of its operations,
/// from their manifests' provenance.
fn heading(words: &Translator, tool: &dyn ProcessingTool) -> String {
    let id = tool.definition().tool.id;
    let mut modules: Vec<&str> = Vec::new();
    for owned in tool.owns() {
        let operation = OPERATIONS
            .iter()
            .find(|o| o.manifest().id == owned.operation);
        let module = (operation.and_then(|o| o.manifest().provenance)).map(|p| p.darktable_module);
        if let Some(module) = module.filter(|module| !modules.contains(module)) {
            modules.push(module);
        }
    }
    let darktable = if modules.is_empty() {
        "no darktable module".to_owned()
    } else {
        format!("darktable's {}", modules.join(", "))
    };
    format!(
        "{} (`{id}`) — {darktable}",
        words.text(&messages::title(id))
    )
}

/// The whole file: the introduction, the contents, then a section for each processing tool
/// in [`TOOLS`], the session's order. Its one source of mappings is [`probe`]; the rest
/// only formats.
fn document() -> String {
    let words = Translator::new(Locale::EnGb);
    let mut image = common::photo();
    image.stage = Some([image.width, image.height]);
    // A raw that records corrections, so Lens Correction's embedded method applies: on one
    // that records none it binds nothing.
    image.camera.as_mut().unwrap().lens_correction =
        Some(LensCorrection::Fujifilm(FujifilmCorrection::default()));
    let base = Base::new(OPERATIONS, &image);
    let mut out = INTRO.to_owned();
    let headings: Vec<String> = TOOLS.iter().map(|tool| heading(&words, *tool)).collect();
    out.push('\n');
    for heading in &headings {
        writeln!(out, "- [{heading}](#{})", anchor(heading)).unwrap();
    }
    for (tool, heading) in TOOLS.iter().zip(&headings) {
        let id = tool.definition().tool.id;
        let mut operations: Vec<&str> = Vec::new();
        for owned in tool.owns() {
            if !operations.contains(&owned.operation) {
                operations.push(owned.operation);
            }
        }
        let list: Vec<String> = operations.iter().map(|id| format!("`{id}`")).collect();
        write!(out, "\n### {heading}\n\n").unwrap();
        writeln!(out, "Operations: {}.\n", list.join(", ")).unwrap();
        let probed = match probe(*tool, &image, &base) {
            Ok(probed) => probed,
            Err(reason) => {
                writeln!(out, "Probed: no, {reason}.").unwrap();
                continue;
            }
        };
        let (not_ported, rest): (Vec<&Mapping>, Vec<&Mapping>) = (probed.controls.iter())
            .partition(|mapping| {
                // A choice with one ported option has nothing to differ between.
                (tool.definition().control(mapping.id)).is_some_and(|control| {
                    control.unported
                        || (matches!(control.kind, ControlKind::Choice { .. })
                            && mapping.probes.len() < 2)
                })
            });
        let (outside, mapped): (Vec<&Mapping>, Vec<&Mapping>) =
            (rest.into_iter()).partition(|mapping| mapping.params.is_empty());
        out.push_str("| Control | darktable parameter | Value |\n| --- | --- | --- |\n");
        for mapping in mapped {
            rows(&words, *tool, mapping, &mut out);
        }
        let names = |mappings: &[&Mapping]| {
            let names: Vec<String> = (mappings.iter())
                .map(|mapping| named(&words, id, mapping.id))
                .collect();
            names.join(", ")
        };
        let views: Vec<String> = (tool.definition().views.iter())
            .map(|view| {
                let coordinates: Vec<String> = (view.coordinates.iter())
                    .map(|c| words.text(&messages::label(id, c.id)))
                    .collect();
                let controls: Vec<String> =
                    view.controls.iter().map(|c| format!("`{c}`")).collect();
                format!("{} (over {})", coordinates.join(", "), controls.join(", "))
            })
            .collect();
        if !views.is_empty() {
            let line = views.join("; ");
            write!(out, "\nViews, stored as the controls above: {line}.\n").unwrap();
        }
        if !outside.is_empty() {
            let line = names(&outside);
            write!(
                out,
                "\nMoving no operation parameter when set alone: {line}.\n"
            )
            .unwrap();
        }
        if !not_ported.is_empty() {
            let line = names(&not_ported);
            write!(out, "\nOnly their default ported: {line}.\n").unwrap();
        }
        for (what, keys) in [
            ("Fixed", &probed.fixed),
            ("Owned, moved by no control probed alone", &probed.unmoved),
        ] {
            if !keys.is_empty() {
                let list: Vec<String> = keys.iter().map(|&key| key_text(key)).collect();
                write!(out, "\n{what}: {}.\n", list.join(", ")).unwrap();
            }
        }
    }
    out
}

#[test]
fn the_darktable_mapping_is_the_bindings() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/tools/darktable-mapping.md");
    let generated = document();
    if std::env::var_os("APERTRUST_BLESS").is_some() {
        std::fs::write(&path, &generated).expect("write docs/tools/darktable-mapping.md");
        return;
    }
    let recorded = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        recorded == generated,
        "docs/tools/darktable-mapping.md differs from the bindings; regenerate it with \
         `APERTRUST_BLESS=1 cargo test -p apertrust-tools --test darktable_mapping` and \
         review the diff"
    );
}
