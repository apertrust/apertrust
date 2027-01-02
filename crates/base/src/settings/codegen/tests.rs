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

use super::*;

#[test]
fn interleaved_namespaces_keep_the_source_order() {
    let schema = accepted(
        "[a.first]\nowner = 'app'\nkind = 'boolean'\ndefault = false\napplies = 'at-once'\n[b]\nowner = 'app'\nkind = 'boolean'\ndefault = false\napplies = 'at-once'\n[a.second]\nowner = 'app'\nkind = 'boolean'\ndefault = false\napplies = 'at-once'\n",
    );
    assert_eq!(
        schema
            .settings
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        ["a.first", "b", "a.second"]
    );
    for (place, setting) in schema.settings.iter().enumerate() {
        assert!(setting.code.contains(&format!("place: {place},")));
    }
}

#[test]
fn numeric_checks_use_the_generated_precision() {
    for declaration in [
        "above = 1\ndefault = 1.00000001",
        "step = 1e-50\ndefault = 2",
        "factor = 1e-50\ndefault = 2",
    ] {
        assert!(
            parse(
                &format!(
                    "[x]\nowner = 'app'\nkind = 'number'\napplies = 'at-once'\n{declaration}\n"
                ),
                "test"
            )
            .is_err()
        );
    }
}

/// The errors a schema gives.
fn refused(schema: &str) -> Vec<String> {
    match parse(schema, "test.toml") {
        Ok(_) => panic!("accepted:\n{schema}"),
        Err(errors) => errors.iter().map(Error::to_string).collect(),
    }
}

fn accepted(schema: &str) -> Schema {
    parse(schema, "test.toml").unwrap_or_else(|errors| {
        let errors: Vec<String> = errors.iter().map(Error::to_string).collect();
        panic!("{}", errors.join("\n"))
    })
}

/// Each case's one error: `(kind, fields, error)`, the setting's header at line 2 and
/// its fields from line 5.
fn each_refused(cases: &[(&str, &str, &str)]) {
    for (kind, fields, error) in cases {
        let schema = format!(
            "# A note.\n[scale]\nowner = \"app\"\nkind = \"{kind}\"\n{fields}applies = \"at-once\"\n"
        );
        assert_eq!(refused(&schema), [*error], "{schema}");
    }
}

/// Each setting's id, in the order the generated code has them.
fn ids(code: &str) -> Vec<&str> {
    let ids = code
        .lines()
        .filter_map(|line| line.strip_prefix("    id: \""));
    ids.map(|id| id.trim_end_matches("\",")).collect()
}

#[test]
fn the_schema_is_read_and_its_ids_are_unique() {
    let schema = parse(SCHEMA, SCHEMA_PATH).unwrap_or_else(|errors| panic!("{errors:?}"));
    let owned = |owner: &str| schema.settings.iter().filter(|s| s.owner == owner).count();
    // Four tools have settings, generated together as the tools' crate generates them:
    // Exposure's Picker target, Lightness and reference, Colour calibration's Picker group,
    // mapping, the Metadata tool's rows shown and groups open, and Crop's last aspect and
    // Show guides.
    let tools = [
        "tool:exposure",
        "tool:colour_calibration",
        "tool:metadata",
        "tool:crop",
    ];
    assert_eq!(
        owned("app")
            + owned("engine")
            + owned("export")
            + owned("import")
            + tools.map(owned).iter().sum::<usize>(),
        schema.settings.len()
    );
    let (app, engine) = (schema.generate("app"), schema.generate("engine"));
    let (export, tool) = (schema.generate("export"), schema.generate_all(&tools));
    let import = schema.generate("import");
    assert_eq!(
        ids(&tool),
        [
            "metadata.shown",
            "metadata.hidden",
            "metadata.open",
            "tools.exposure.picker_target",
            "tools.exposure.lightness",
            "tools.exposure.reference_lightness",
            "tools.exposure.reference_photo",
            "tools.colour_calibration.picker_target",
            "tools.colour_calibration.include_the_mixer",
            "tools.colour_calibration.target_lightness",
            "tools.colour_calibration.target_hue",
            "tools.colour_calibration.target_chroma",
            "tools.colour_calibration.reference_lightness",
            "tools.colour_calibration.reference_hue",
            "tools.colour_calibration.reference_chroma",
            "tools.colour_calibration.reference_photo",
            "tools.crop.aspect_first_term",
            "tools.crop.aspect_second_term",
            "tools.crop.show_guides",
        ]
    );
    // One owner's alone, and both in the one registry.
    assert_eq!(ids(&schema.generate(tools[0])).len(), 4);
    assert_eq!(tool.matches("pub static ALL").count(), 1, "{tool}");
    let mut every = [
        ids(&app),
        ids(&engine),
        ids(&export),
        ids(&import),
        ids(&tool),
    ]
    .concat();
    assert_eq!(
        (every.first(), every.len()),
        (Some(&"theme"), schema.settings.len())
    );
    every.sort();
    every.dedup();
    assert_eq!(every.len(), schema.settings.len());
    // The engine's are its own, and none of the app's.
    assert_eq!(
        ids(&engine),
        [
            "viewer.anticipate_move",
            "library.raw_thumbnails_from",
            "engine.adapter",
            "engine.backend",
            "engine.memory_budget",
            "processing.warp_interpolator",
            "engine.lower_slow_drags",
            "engine.move_geometry_drags",
            "engine.freeze_slow_drags",
            "engine.tone_mapper",
            "cache.limited",
            "cache.limit",
            "cache.unused_after"
        ]
    );
    assert!(!app.contains("ENGINE_"), "{app}");
    // The export's are under `export.`, and the others' never (decision 56).
    assert!(ids(&export).iter().all(|id| id.starts_with("export.")));
    assert!(export.contains("Owner::Export,"), "{export}");
    assert!(!app.contains("EXPORT_") && !engine.contains("EXPORT_"));
    // Import's are under `import.`, its first slice's four (decision 85).
    assert_eq!(
        ids(&import),
        [
            "import.base_folder",
            "import.default_folder",
            "import.subfolder",
            "import.job_code"
        ]
    );
    assert!(import.contains("Owner::Import,"), "{import}");
}

#[test]
fn a_setting_becomes_a_typed_static_that_names_its_line() {
    let schema = accepted(
        "# Settings.\n\n\
         # The interface's size, as `[scale]` keeps it.\n# Its <unit> is none.\n\
         [scale]\nowner = \"app\"\nkind = \"number\"\nmin = 0.5\nmax = 3\nstep = 0.1\n\
         decimals = 2\ndefault = 1\napplies = \"at-once\"\n\n\
         [theme]\nowner = \"app\"\nkind = \"choice\"\ntype = \"apertrust_ui::Builtin\"\n\
         default = \"dark\"\napplies = \"at-once\"\n\n\
         [window.position]\nowner = \"app\"\nkind = \"list\"\n\
         of = { kind = \"number\", decimals = 0 }\nlength = 2\noptional = true\n\
         applies = \"at-once\"\n\n\
         [tools_panel.width]\nowner = \"app\"\nkind = \"number\"\ndefault = \"computed\"\n\
         applies = \"after-restart\"\n\n\
         [keys]\nowner = \"app\"\nkind = \"table\"\nby = \"actions\"\n\
         of = { kind = \"list\", of = \"text\" }\ndefault = { undo = [\"Ctrl+Z\"] }\n\
         applies = \"at-once\"\n\n\
         [engine.memory_budget]\nowner = \"engine\"\nkind = \"number\"\nmin = 256\n\
         default = 2048\napplies = \"next-photo\"\n",
    );
    let code = schema.generate("app");
    let s = "::apertrust_base::settings";
    #[rustfmt::skip]
    let expect = [
        format!("/// The interface's size, as `[scale]` keeps it.\n/// Its \\<unit\\> is none.\n///\n/// `[scale]`, declared at line 5 of `test.toml`.\npub static SCALE: {s}::Setting<f32> = "),
        format!("kind: {s}::Kind::Number({s}::Number {{ min: Some(0.5), max: Some(3.0), above: None, step: Some(0.1), decimals: Some(2), unit: None, factor: None }}),\n    default: {s}::DefaultValue::Value(1.0),\n    applies: {s}::Applies::AtOnce,\n    page: None,\n    group: None,\n    requires: None,\n    platforms: None,\n    control: None,\n    place: 0,\n    line: 5,"),
        format!("Value({s}::option::<apertrust_ui::Builtin>(\"dark\", \"test.toml:15: [theme]: \\\"dark\\\" is none of apertrust_ui::Builtin's options\"))"),
        format!("pub static WINDOW_POSITION: {s}::Setting<Option<[f32; 2]>> = "),
        format!("default: {s}::DefaultValue::Value(None),"),
        format!("default: {s}::DefaultValue::Computed(computed::tools_panel_width),"),
        format!("applies: {s}::Applies::AfterRestart,"),
        format!("pub static KEYS: {s}::Setting<{s}::Table<&'static [&'static str]>> = "),
        "Value(&[(\"undo\", &[\"Ctrl+Z\"])])".to_owned(),
        format!("kind: {s}::Kind::Table {{ by: \"actions\", of: &{s}::Kind::List {{ of: &{s}::Kind::Text, length: None }} }},"),
        format!("const _: () = assert!(\n    {s}::distinct::<apertrust_ui::Builtin>(),"),
        format!("pub static ALL: &[&dyn {s}::Declared] = &[\n    &SCALE,\n    &THEME,\n    &WINDOW_POSITION,\n    &TOOLS_PANEL_WIDTH,\n    &KEYS,\n];\n"),
    ];
    for part in expect {
        assert!(code.contains(&part), "{part}\nin:\n{code}");
    }
    assert!(!code.contains("MEMORY_BUDGET"), "{code}");
    let engine = schema.generate("engine");
    assert!(
        engine.contains("place: 5,")
            && !engine.contains("SCALE")
            && engine.contains("= &[\n    &ENGINE_MEMORY_BUDGET,\n];"),
        "{engine}"
    );
}

#[test]
#[rustfmt::skip]
fn a_number_above_a_bound_is_more_than_it() {
    let schema = accepted(
        "[window.size]\nowner = \"app\"\nkind = \"list\"\n\
         of = { kind = \"number\", decimals = 0, above = 0 }\nlength = 2\n\
         default = [1600, 1000]\napplies = \"at-once\"\n",
    );
    let s = "::apertrust_base::settings";
    let code = schema.generate("app");
    let kind = format!("of: &{s}::Kind::Number({s}::Number {{ min: None, max: None, above: Some(0.0), step: None, decimals: Some(0), unit: None, factor: None }})");
    assert!(code.contains(&kind), "{code}");
    each_refused(&[
        ("number", "above = 0\ndefault = 0\n", "6: [scale]: default: 0 is not above 0"),
        ("number", "min = 0\nabove = 0\ndefault = 1\n", "6: [scale]: min and above are both minimums: give one"),
        ("number", "max = 1\nabove = 1\ndefault = 1\n", "6: [scale]: above, 1, is not under max, 1"),
    ]);
}

#[test]
#[rustfmt::skip]
fn a_setting_shown_in_the_dialog_names_its_page_and_group_and_its_unit() {
    let schema = accepted(
        "[engine.memory_budget]\nowner = \"engine\"\nkind = \"number\"\nmin = 256\n\
         decimals = 0\nunit = \"mib\"\nfactor = 1\ndefault = 2048\napplies = \"after-restart\"\n\
         page = \"processing\"\ngroup = \"gpu\"\n",
    );
    let s = "::apertrust_base::settings";
    let code = schema.generate("engine");
    let expect = [
        "decimals: Some(0), unit: Some(\"mib\"), factor: Some(1.0) }),".to_owned(),
        format!("applies: {s}::Applies::AfterRestart,\n    page: Some({s}::Page::Processing),\n    group: Some(\"gpu\"),\n    requires: None,\n    platforms: None,\n    control: None,\n    place: 0,"),
    ];
    for part in expect {
        assert!(code.contains(&part), "{part}\nin:\n{code}");
    }
}

/// A row may be drawn on some platforms only, which its static names; anything but a
/// list of the platforms, each once, on a setting with a page, is refused.
#[test]
#[rustfmt::skip]
fn a_setting_shown_on_some_platforms_names_them() {
    let backend = |platforms: &str| {
        format!(
            "[engine.backend]\nowner = \"engine\"\nkind = \"text\"\ndefault = \"auto\"\n\
             applies = \"after-restart\"\npage = \"processing\"\ngroup = \"x\"\n{platforms}"
        )
    };
    use super::super::Platform;
    let ids = [Platform::Windows.id(), Platform::Mac.id(), Platform::Linux.id(), Platform::Android.id()];
    assert_eq!(PLATFORMS.map(|(id, _)| id), ids);
    let s = "::apertrust_base::settings";
    let code = accepted(&backend("platforms = [\"windows\"]\n")).generate("engine");
    let windows = format!("requires: None,\n    platforms: Some(&[{s}::Platform::Windows]),\n    control: None,\n    place: 0,");
    assert!(code.contains(&windows), "{code}");
    let code = accepted(&backend("platforms = [\"linux\", \"macos\"]\n")).generate("engine");
    let two = format!("platforms: Some(&[{s}::Platform::Linux, {s}::Platform::Mac]),");
    assert!(code.contains(&two), "{code}");
    let why = "8: [engine.backend]: platforms is a list of windows, macos, linux, android, each once";
    for wrong in ["\"windows\"", "[]", "[\"win32\"]", "[\"linux\", \"linux\"]"] {
        assert_eq!(refused(&backend(&format!("platforms = {wrong}\n"))), [why], "{wrong}");
    }
    each_refused(&[
        ("boolean", "default = true\nplatforms = [\"windows\"]\n", "6: [scale]: platforms says where its row is drawn: give its page and group"),
    ]);
}

/// A row may name the control it is drawn with, where its kind has a choice of them,
/// which its static names; a control its kind does not have, or one on a setting with
/// no page, is refused.
#[test]
#[rustfmt::skip]
fn a_setting_may_name_its_control() {
    let shown = |kind: &str, control: &str| {
        format!(
            "[sliders.marker]\nowner = \"app\"\n{kind}\napplies = \"at-once\"\n\
             page = \"general\"\ngroup = \"interface\"\ncontrol = \"{control}\"\n"
        )
    };
    let s = "::apertrust_base::settings";
    let choice = "kind = \"choice\"\ntype = \"Marker\"\ndefault = \"square\"";
    let number = "kind = \"number\"\nmin = 1\nmax = 2\ndecimals = 0\ndefault = 1";
    let text = "kind = \"text\"\ndefault = \"\"";
    for (kind, control, variant) in [
        (choice, "segmented", "Segmented"),
        (number, "number", "Number"),
        (text, "area", "Area"),
        (text, "folder", "Folder"),
        (text, "pattern", "Pattern"),
    ] {
        let code = accepted(&shown(kind, control)).generate("app");
        let named = format!("platforms: None,\n    control: Some({s}::Control::{variant}),\n");
        assert!(code.contains(&named), "{code}");
    }
    use super::super::Control;
    let ids = [Control::Segmented, Control::Number, Control::Area, Control::Folder, Control::Pattern].map(Control::id);
    assert_eq!(CONTROLS.map(|(id, ..)| id), ids);
    let why = "[sliders.marker]: control is segmented for a choice, number for a number, area for a text, folder for a text, pattern for a text";
    for (kind, control) in [(choice, "number"), (number, "segmented"), (text, "slider"), ("kind = \"boolean\"\ndefault = true", "segmented")] {
        // The header, owner, the kind's lines, applies, page and group come before it.
        let line = 6 + kind.lines().count();
        assert_eq!(refused(&shown(kind, control)), [format!("{line}: {why}")], "{kind} {control}");
    }
    each_refused(&[
        ("text", "default = \"\"\ncontrol = \"area\"\n", "6: [scale]: control says how its row is drawn: give its page and group"),
    ]);
}

/// A number on a page declares the decimals it is kept with, and its `min`, `max`,
/// `step`, `above` and default each lie on their grid, distinct ones distinct as `f32`s,
/// so the dialog keeps those declared values as the store does; one that does not is
/// refused. A number on no page is not drawn, so it has no grid to keep to.
#[test]
#[rustfmt::skip]
fn a_number_on_a_page_lies_on_its_decimals_grid() {
    let shown = |fields: &str| {
        format!(
            "[scale]\nowner = \"app\"\nkind = \"number\"\n{fields}applies = \"at-once\"\n\
             page = \"general\"\ngroup = \"interface\"\n"
        )
    };
    accepted(&shown("min = 0.5\nmax = 3\nstep = 0.1\ndecimals = 2\ndefault = 1.25\n"));
    accepted(&shown("above = 0\ndecimals = 1\ndefault = 0.4\n"));
    accepted(&shown("min = 256\nmax = 65536\nstep = 256\ndecimals = 0\ndefault = 2048\n"));
    accepted(&shown("min = 0\nmax = 2000\ndecimals = 9\ndefault = 1000.000001\n"));
    accepted(&shown("min = 0.5\nmax = 3\ndecimals = 1.0\ndefault = 1\n"));
    accepted("[scale]\nowner = \"app\"\nkind = \"number\"\nmin = 0.26\ndecimals = 1\ndefault = 1\napplies = \"at-once\"\n");
    let decimals = "[scale]: a number on a page declares the decimals it is kept with";
    for (fields, why) in [
        ("min = 0.5\nmax = 3\ndefault = 1\n", decimals.to_owned()),
        ("min = 0.26\nmax = 1.2\ndecimals = 1\ndefault = 1\n", "[scale]: min, 0.26, is no whole number of 0.1, its decimals' step".to_owned()),
        ("min = 0.2\nmax = 1.24\ndecimals = 1\ndefault = 1\n", "[scale]: max, 1.24, is no whole number of 0.1, its decimals' step".to_owned()),
        ("min = 0\nmax = 1\nstep = 0.05\ndecimals = 1\ndefault = 1\n", "[scale]: step, 0.05, is no whole number of 0.1, its decimals' step".to_owned()),
        ("above = 0.5\ndecimals = 0\ndefault = 1\n", "[scale]: above, 0.5, is no whole number of 1, its decimals' step".to_owned()),
        ("min = 0\nmax = 1\ndecimals = 1\ndefault = 0.25\n", "[scale]: default, 0.25, is no whole number of 0.1, its decimals' step".to_owned()),
        ("min = 1000000.25\nmax = 1000010\ndecimals = 0\ndefault = 1000001\n", "[scale]: min, 1000000.25, is no whole number of 1, its decimals' step".to_owned()),
        ("min = 0\nmax = 1\nstep = 0.00001\ndecimals = 1\ndefault = 0.5\n", "[scale]: step, 0.00001, is no whole number of 0.1, its decimals' step".to_owned()),
        ("min = 1000.000001\nmax = 1000.000002\ndecimals = 6\ndefault = 1000.000001\n", "[scale]: min, 1000.000001, and max, 1000.000002, are one f32: 1000".to_owned()),
    ] {
        let errors = refused(&shown(fields));
        assert_eq!(errors.len(), 1, "{fields}: {errors:?}");
        assert!(errors[0].ends_with(&why), "{fields}: {errors:?}");
    }
}

/// A page the dialog does not have fails the build, and so does a group without its
/// page or a page without its group, and a unit or a factor that is none.
#[test]
#[rustfmt::skip]
fn a_page_the_dialog_does_not_have_or_a_group_off_a_page_is_refused() {
    each_refused(&[
        ("boolean", "default = true\npage = \"darkroom\"\ngroup = \"x\"\n", "6: [scale]: page is one of the dialog's: general, import, photos, editing, processing, storage, shortcuts, presets, ai"),
        ("boolean", "default = true\ngroup = \"interface\"\n", "6: [scale]: a group is on a page: give its page too"),
        ("boolean", "default = true\npage = \"general\"\n", "6: [scale]: a page holds its rows in groups: give its group too"),
        ("boolean", "default = true\npage = \"general\"\ngroup = \"Inter face\"\n", "7: [scale]: group is snake_case: a to z, 0 to 9 and _, a letter first"),
        ("number", "unit = \"MiB\"\ndefault = 1\n", "5: [scale]: unit is the id of its words: a to z, 0 to 9 and -"),
        ("number", "factor = 0\ndefault = 1\n", "5: [scale]: factor is more than 0"),
        ("boolean", "unit = \"mib\"\ndefault = true\n", "5: [scale]: unknown field unit"),
    ]);
}

/// A row may require a boolean setting's row on, which its static names; anything
/// else is refused, naming the line.
#[test]
#[rustfmt::skip]
fn a_setting_may_require_another_boolean_one() {
    let on = "[cache.limited]\nowner = \"engine\"\nkind = \"boolean\"\ndefault = true\n\
              applies = \"at-once\"\npage = \"storage\"\ngroup = \"cache\"\n";
    let limit = |requires: &str| {
        format!(
            "{on}\n[cache.limit]\nowner = \"engine\"\nkind = \"number\"\ndecimals = 1\ndefault = 4\n\
             applies = \"at-once\"\npage = \"storage\"\ngroup = \"cache\"\n{requires}"
        )
    };
    let code = accepted(&limit("requires = \"cache.limited\"\n")).generate("engine");
    let s = "::apertrust_base::settings";
    assert!(code.contains("group: Some(\"cache\"),\n    requires: Some(\"cache.limited\"),\n    platforms: None,\n    control: None,\n    place: 1,"), "{code}");
    assert!(code.contains("requires: None,\n    platforms: None,\n    control: None,\n    place: 0,"), "{code}");
    assert!(code.contains(&format!("pub static CACHE_LIMIT: {s}::Setting<f32>")), "{code}");
    assert_eq!(refused(&limit("requires = \"cache.limt\"\n")), ["17: [cache.limit]: requires names no other boolean setting: cache.limt"]);
    assert_eq!(refused(&limit("requires = \"cache.limit\"\n")), ["17: [cache.limit]: requires names no other boolean setting: cache.limit"]);
    assert_eq!(refused(&limit("requires = true\n")), ["17: [cache.limit]: requires is a boolean setting's id"]);
    // A boolean on no page has no row to turn on, so the requiring row would stay
    // disabled.
    let hidden = limit("requires = \"cache.limited\"\n").replace("page = \"storage\"\ngroup = \"cache\"\n\n", "\n");
    assert_eq!(refused(&hidden), ["15: [cache.limit]: requires names a setting on no page, whose row is never drawn: cache.limited"]);
    each_refused(&[
        ("boolean", "default = true\nrequires = \"log.keep\"\n", "6: [scale]: requires draws its row disabled: give its page and group"),
    ]);
}

#[test]
fn the_registry_s_name_is_no_setting_s() {
    let all = "[all]\nowner = \"app\"\nkind = \"boolean\"\ndefault = true\napplies = \"at-once\"\n";
    assert_eq!(
        refused(all),
        ["1: [all]: ALL names the list of every setting: choose another id"]
    );
}

#[test]
#[rustfmt::skip]
fn an_unknown_field_or_a_wrong_kind_is_refused_at_its_line() {
    each_refused(&[
        ("number", "mni = 0.5\ndefault = 1\n", "5: [scale]: unknown field mni"),
        ("boolean", "min = 0\ndefault = true\n", "5: [scale]: unknown field min"),
        ("list", "of = { kind = \"text\", min = 1 }\noptional = true\n", "5: [scale]: unknown field min"),
        ("colour", "", "4: [scale]: kind is boolean, number, choice, text, list or table"),
        ("number", "min = \"low\"\n", "5: [scale]: min is a number, not \"low\""),
        ("number", "decimals = 1.5\n", "5: [scale]: decimals is from 0 to 9, not 1.5"),
        ("boolean", "default = \"yes\"\n", "5: [scale]: default: \"yes\" is not a boolean"),
        ("choice", "default = \"dark\"\n", "2: [scale]: a choice names its Rust type: type = \"…\""),
        ("table", "by = \"photos\"\nof = \"text\"\n", "5: [scale]: by names the ids that key it: actions, sections, tools, groups"),
        ("list", "of = 3\n", "5: [scale]: of is its items' kind, by name or as an inline table"),
        ("list", "of = \"choice\"\n", "5: [scale]: a choice names its Rust type: type = \"…\""),
    ]);
}

#[test]
#[rustfmt::skip]
fn a_default_out_of_its_range_is_refused() {
    each_refused(&[
        ("number", "min = 0.5\nmax = 3.0\ndefault = 3.5\n", "7: [scale]: default: 3.5 is over its maximum, 3"),
        ("number", "min = 256\ndefault = 128\n", "6: [scale]: default: 128 is under its minimum, 256"),
        ("number", "default = 1e39\n", "5: [scale]: default: 1e39 is not a number"),
        ("number", "min = 3\nmax = 1\ndefault = 2\n", "5: [scale]: min, 3, is over max, 1"),
        ("list", "of = { kind = \"number\", min = 1 }\nlength = 2\ndefault = [1600, 0]\n", "7: [scale]: default: item 2: 0 is under its minimum, 1"),
        ("list", "of = \"number\"\nlength = 2\ndefault = [1600]\n", "7: [scale]: default: [1600] has not 2 items"),
        ("table", "by = \"actions\"\nof = \"boolean\"\ndefault = { undo = 1 }\n", "7: [scale]: default: undo: 1 is not a boolean"),
    ]);
}

#[test]
#[rustfmt::skip]
fn what_every_setting_has_is_checked() {
    each_refused(&[
        ("text", "", "2: [scale]: has no default: give a value, \"computed\" or optional = true"),
        ("text", "default = \"\"\noptional = true\n", "5: [scale]: an optional setting has no default"),
        ("text", "optional = 1\n", "5: [scale]: optional is true or false"),
    ]);
    let me = "[s]\nowner = \"me\"\nkind = \"text\"\noptional = true\napplies = \"at-once\"\n";
    assert_eq!(
        refused(me),
        ["2: [s]: owner is app, engine, export, import or tool:<id>"]
    );
    let later = "[s]\nowner = \"app\"\nkind = \"text\"\noptional = true\napplies = \"later\"\n";
    assert_eq!(refused(later), ["5: [s]: applies is at-once, next-photo or after-restart"]);
}

/// The build refuses a choice's default that is none of its type's options where its
/// static is evaluated (`settings::option`); here, that the code asks for it by its id.
#[test]
fn a_choice_s_default_is_checked_against_its_type_s_ids_as_it_builds() {
    let schema = "[scale]\nowner = \"app\"\nkind = \"choice\"\ntype = \"apertrust_ui::Builtin\"\n\
                  default = \"solarized\"\napplies = \"at-once\"\n";
    let code = accepted(schema).generate("app");
    let call = "option::<apertrust_ui::Builtin>(\"solarized\", \"test.toml:1: [scale]: \
                \\\"solarized\\\" is none of apertrust_ui::Builtin's options\")";
    assert!(code.contains(call), "{code}");
}

#[test]
fn a_duplicate_id_or_an_id_out_of_place_is_refused() {
    let one =
        "[scale]\nowner = \"app\"\nkind = \"boolean\"\ndefault = true\napplies = \"at-once\"\n";
    // toml_edit's own words, which its features change: the line and what it found.
    let duplicate = refused(&format!("{one}\n{one}"));
    assert!(
        duplicate.len() == 1
            && duplicate[0].starts_with("7: ")
            && duplicate[0].contains("duplicate key"),
        "{duplicate:?}"
    );
    let errors = refused(
        "[window]\nsize = { owner = \"app\", kind = \"boolean\", applies = \"at-once\" }\n\
         top = 3\nmaximized.owner = \"app\"\n[Window2]\nowner = \"app\"\n[empty]\n",
    );
    let out = "not a setting; each setting is a table under its own header";
    #[rustfmt::skip]
    assert_eq!(errors, [
        format!("2: window.size: {out}, [window.size]"),
        format!("3: window.top: {out}, [window.top]"),
        format!("4: window.maximized: {out}, [window.maximized]"),
        "5: [Window2]: each part of an id is snake_case: a to z, 0 to 9 and _, a letter first".to_owned(),
        format!("7: empty: {out}, [empty]"),
    ]);
}

#[test]
fn the_settings_keep_the_file_s_order_their_lines_and_their_notes() {
    let text = |id: &str, default: &str| {
        format!(
            "[{id}]\nowner = \"app\"\nkind = \"text\"\ndefault = {default}\napplies = \"at-once\"\n"
        )
    };
    // A value over three lines first: the lines after it count them.
    let lines = text("b", "\"\"\"\nover\nlines\"\"\"");
    let schema = accepted(&format!(
        "{lines}\n# About a.c.\n#\n#   indented\n{}{}",
        text("a.c", "\"\""),
        text("a.a", "\"\"")
    ));
    let code = schema.generate("app");
    assert_eq!(ids(&code), ["b", "a.c", "a.a"]);
    #[rustfmt::skip]
    let expect = [
        "\n/// `[b]`, declared at line 1 of `test.toml`.\npub static B:",
        "\n/// About a.c.\n///\n///   indented\n///\n/// `[a.c]`, declared at line 12 of `test.toml`.\n",
        "\n/// `[a.a]`, declared at line 17 of `test.toml`.\npub static A_A:",
    ];
    for part in expect {
        assert!(code.contains(part), "{part}\nin:\n{code}");
    }
    let later = lines.replace("at-once", "later");
    assert_eq!(
        refused(&later),
        ["7: [b]: applies is at-once, next-photo or after-restart"]
    );
}
