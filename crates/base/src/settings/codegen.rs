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

//! The settings generator (decision 43): reads the settings schema, refuses what is wrong
//! in it, naming the line, and writes one owner's settings as typed statics, which the
//! owner's build script puts in `OUT_DIR` and its code includes. Behind the `codegen`
//! feature, which only build-dependencies turn on.
//!
//! toml_edit reads the schema: it keeps the file's order, where each key is and the
//! comment above each header. The code is plain text: a static per setting, its doc
//! comment the setting's note and its line; a choice's default looked up among its type's
//! options as the static is evaluated, so a default that is none of them stops the build
//! there; and for each choice type, a check that its ids differ.

use std::fmt::{self, Write as _};
use std::ops::Range;

use toml_edit::{Document, InlineTable, Item, Key, Table, TableLike, Value};

/// The schema, in the top-level `data/` (decision 45), embedded, so that a change to it
/// rebuilds this crate and so reruns every owner's build script. The workspace publishes
/// no crate, so the path may leave this crate's folder.
pub const SCHEMA: &str = include_str!("../../../../data/settings.schema.toml");

/// The schema's path from the workspace's root, as errors and the generated docs name it.
pub const SCHEMA_PATH: &str = "data/settings.schema.toml";

/// Where generated code finds this module's types.
const BASE: &str = "::apertrust_base::settings";

/// The name of the list of every setting an owner's code holds, for its store
/// (`Store::open`), which no setting's static may take.
const REGISTRY: &str = "ALL";

/// The registries whose ids may key a table.
const REGISTRIES: [&str; 4] = ["actions", "sections", "tools", "groups"];

/// `applies`' values, each with its `Applies` variant.
const APPLIES: [(&str, &str); 3] = [
    ("at-once", "AtOnce"),
    ("next-photo", "NextPhoto"),
    ("after-restart", "AfterRestart"),
];

/// The Settings dialog's pages, each with its `Page` variant, in the dialog's order: a
/// `page` must be one of them.
const PAGES: [(&str, &str); 9] = [
    ("general", "General"),
    ("import", "Import"),
    ("photos", "Photos"),
    ("editing", "Editing"),
    ("processing", "Processing"),
    ("storage", "Storage"),
    ("shortcuts", "Shortcuts"),
    ("presets", "Presets"),
    ("ai", "Ai"),
];

/// The platforms a `platforms` may name, each with its `Platform` variant: Rust's
/// `std::env::consts::OS` for each.
const PLATFORMS: [(&str, &str); 3] = [("windows", "Windows"), ("macos", "Mac"), ("linux", "Linux")];

/// The controls a `control` may name, each with its `Control` variant and the kind it is
/// for: a choice's segmented well, a number's box with − and +, a text's area, folder or
/// pattern.
const CONTROLS: [(&str, &str, &str); 5] = [
    ("segmented", "Segmented", "choice"),
    ("number", "Number", "number"),
    ("area", "Area", "text"),
    ("folder", "Folder", "text"),
    ("pattern", "Pattern", "text"),
];

/// For an owner's build script: writes the settings `owner` reads (`app`, `engine`,
/// `export`, `import` or `tool:<id>`) into `OUT_DIR/settings.rs`, or fails the build with each error in the
/// schema, naming its line.
pub fn build(owner: &str) {
    build_all(&[owner]);
}

/// For a build script whose crate holds several owners, as `apertrust-tools` holds every
/// tool: writes the settings each of `owners` reads into `OUT_DIR/settings.rs`, one
/// registry of them all in the schema's order, as [`build`] does for one.
pub fn build_all(owners: &[&str]) {
    match parse(SCHEMA, SCHEMA_PATH) {
        Ok(schema) => {
            let out = std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
            let file = std::path::Path::new(&out).join("settings.rs");
            std::fs::write(&file, schema.generate_all(owners))
                .unwrap_or_else(|e| panic!("cannot write {}: {e}", file.display()));
        }
        Err(errors) => {
            for error in errors {
                println!("cargo::error={SCHEMA_PATH}:{error}");
            }
        }
    }
}

/// Something wrong in a schema: its line, from 1, and why.
#[derive(Debug, PartialEq)]
pub struct Error {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.line, self.message)
    }
}

/// A schema read and checked: each setting's static, in the file's order.
pub struct Schema {
    settings: Vec<Static>,
    path: String,
}

/// One setting's static in generated code.
struct Static {
    id: String,
    /// Whether it is a boolean with a value always, which another setting may require.
    boolean: bool,
    /// Whether it is on a page, so the Settings dialog draws its row.
    shown: bool,
    /// The setting it requires, and the line that says so, which [`parse`] checks names a
    /// boolean on a page.
    requires: Option<(String, usize)>,
    owner: String,
    /// Its name in Rust, the id in capitals: `TOOLS_PANEL_WIDTH`.
    name: String,
    code: String,
    /// The choice types in it, whose ids the generated code checks.
    types: Vec<String>,
}

/// A kind as declared: what its values are checked against, and its Rust.
struct Spec {
    check: Check,
    /// The type of its values in generated code.
    ty: String,
    /// Its `Kind` in generated code.
    kind: String,
    /// The choice types in it.
    types: Vec<String>,
}

/// What a kind's values are checked against.
enum Check {
    Boolean,
    Number {
        min: Option<f64>,
        max: Option<f64>,
        above: Option<f64>,
    },
    /// The type's path.
    Choice(String),
    Text,
    List {
        of: Box<Spec>,
        length: Option<i64>,
    },
    Table(Box<Spec>),
}

/// Reads and checks a schema; `path` names it in the generated code.
pub fn parse(text: &str, path: &str) -> Result<Schema, Vec<Error>> {
    let reader = Reader { text, path };
    let document = Document::parse(text).map_err(|e| {
        let (line, message) = (
            reader.line(e.span(), 1),
            e.message().lines().collect::<Vec<_>>(),
        );
        vec![Error {
            line,
            message: message.join(": "),
        }]
    })?;
    let (mut settings, mut errors) = (Vec::new(), Vec::new());
    reader.walk(document.as_table(), "", &mut settings, &mut errors);
    for setting in &settings {
        let Some((required, line)) = &setting.requires else {
            continue;
        };
        let target = settings
            .iter()
            .find(|other| &other.id == required && other.boolean && other.id != setting.id);
        let why = match target {
            None => format!("requires names no other boolean setting: {required}"),
            // The dialog draws no row for it, so the requiring row would never be enabled.
            Some(target) if !target.shown => {
                format!("requires names a setting on no page, whose row is never drawn: {required}")
            }
            Some(_) => continue,
        };
        errors.push(Error {
            line: *line,
            message: format!("[{}]: {why}", setting.id),
        });
    }
    let path = path.to_owned();
    if errors.is_empty() {
        Ok(Schema { settings, path })
    } else {
        Err(errors)
    }
}

/// Reads the schema's text.
struct Reader<'a> {
    text: &'a str,
    path: &'a str,
}

impl Reader<'_> {
    /// The line where `span` starts, or `or`.
    fn line(&self, span: Option<Range<usize>>, or: usize) -> usize {
        span.map_or(or, |span| self.text[..span.start].matches('\n').count() + 1)
    }

    /// An error at `field` in `table`, or at `line` when it is missing.
    fn fail(&self, table: &dyn TableLike, field: &str, line: usize, id: &str, why: &str) -> Error {
        let key = table.get_key_value(field).and_then(|(key, _)| key.span());
        Error {
            line: self.line(key, line),
            message: format!("[{id}]: {why}"),
        }
    }

    /// A value as the schema writes it.
    fn source(&self, span: Option<Range<usize>>) -> &str {
        span.map_or("", |span| self.text[span].trim())
    }

    /// Reads the settings under `table`, whose id is `prefix`.
    fn walk(&self, table: &Table, prefix: &str, out: &mut Vec<Static>, errors: &mut Vec<Error>) {
        fn collect<'a>(
            reader: &Reader<'_>,
            table: &'a Table,
            prefix: &str,
            found: &mut Vec<(String, &'a Table, usize)>,
            errors: &mut Vec<Error>,
        ) {
            for (name, item) in table.iter() {
                let id = if prefix.is_empty() {
                    name.to_owned()
                } else {
                    format!("{prefix}.{name}")
                };
                let line = reader.line(table.key(name).and_then(Key::span), 1);
                let fail = |message: String| Error { line, message };
                match item.as_table().filter(|inner| !inner.is_dotted()) {
                    _ if !is_snake(name) => errors.push(fail(format!(
                        "[{id}]: each part of an id is snake_case: a to z, 0 to 9 and _, a letter first"
                    ))),
                    Some(inner) if inner.contains_key("owner") || inner.contains_key("kind") => found.push((id, inner, line)),
                    Some(inner) if !inner.is_empty() => collect(reader, inner, &id, found, errors),
                    _ => errors.push(fail(format!("{id}: not a setting; each setting is a table under its own header, [{id}]"))),
                }
            }
        }
        let mut found = Vec::new();
        collect(self, table, prefix, &mut found, errors);
        found.sort_by_key(|(_, table, _)| table.position());
        for (id, table, line) in found {
            match self.setting(&id, table, line, out.len()) {
                Ok(setting) => out.push(setting),
                Err(error) => errors.push(error),
            }
        }
    }

    /// The setting `id`, at `place` in the file, as its static.
    fn setting(&self, id: &str, table: &Table, line: usize, place: usize) -> Result<Static, Error> {
        let fail = |field: &str, why: &str| self.fail(table, field, line, id, why);
        let string = |field| table.get(field).and_then(Item::as_str);
        let owner = string("owner")
            .filter(|owner| is_owner(owner))
            .ok_or_else(|| fail("owner", "owner is app, engine, export, import or tool:<id>"))?;
        let applies = APPLIES
            .into_iter()
            .find(|(name, _)| string("applies") == Some(name))
            .ok_or_else(|| fail("applies", "applies is at-once, next-photo or after-restart"))?
            .1;
        let spec = self.spec(
            id,
            table,
            line,
            &[
                "owner",
                "applies",
                "default",
                "optional",
                "page",
                "group",
                "requires",
                "platforms",
                "control",
            ],
        )?;
        let (page, group) = self.place_in_dialog(id, table, line)?;
        let platforms = self.platforms(id, table, line, page != "None")?;
        let control = self.control(id, table, line, page != "None", &spec)?;
        self.on_grid(id, table, line, page != "None")?;
        let optional = match table.get("optional") {
            None => false,
            Some(item) => item
                .as_bool()
                .ok_or_else(|| fail("optional", "optional is true or false"))?,
        };
        let requires = match table.get_key_value("requires") {
            None => None,
            Some((key, item)) => {
                let required = item.as_str().filter(|id| id.split('.').all(is_snake));
                let required = required
                    .ok_or_else(|| fail("requires", "requires is a boolean setting's id"))?;
                if page == "None" {
                    let why = "requires draws its row disabled: give its page and group";
                    return Err(fail("requires", why));
                }
                Some((required.to_owned(), self.line(key.span(), line)))
            }
        };
        let boolean = matches!(spec.check, Check::Boolean) && !optional;
        let name = id.replace('.', "_");
        let upper = name.to_uppercase();
        if upper == REGISTRY {
            let why = format!("{REGISTRY} names the list of every setting: choose another id");
            return Err(Error {
                line,
                message: format!("[{id}]: {why}"),
            });
        }
        let (ty, default) = match (table.get("default"), optional) {
            (Some(item), false) if item.as_str() == Some("computed") => {
                (spec.ty, format!("Computed(computed::{name})"))
            }
            (Some(item), false) => {
                let value = item
                    .as_value()
                    .ok_or_else(|| fail("default", "default is a value"))?;
                let at = format!("{}:{line}: [{id}]", self.path);
                let code = self.value(&spec, value, &at);
                let code = code.map_err(|why| fail("default", &format!("default: {why}")))?;
                (spec.ty, format!("Value({code})"))
            }
            (Some(_), true) => return Err(fail("default", "an optional setting has no default")),
            (None, true) => (format!("Option<{}>", spec.ty), "Value(None)".to_owned()),
            (None, false) => {
                let why = "has no default: give a value, \"computed\" or optional = true";
                return Err(fail("default", why));
            }
        };
        let owner_code = match owner.strip_prefix("tool:") {
            Some(tool) => format!("Tool({tool:?})"),
            None if owner == "engine" => "Engine".to_owned(),
            None if owner == "export" => "Export".to_owned(),
            None if owner == "import" => "Import".to_owned(),
            None => "App".to_owned(),
        };
        let mut code = self.notes(table);
        let _ = writeln!(
            code,
            "/// `[{id}]`, declared at line {line} of `{path}`.\n\
             pub static {upper}: {BASE}::Setting<{ty}> = {BASE}::Setting {{\n    \
             id: {id:?},\n    \
             owner: {BASE}::Owner::{owner_code},\n    \
             kind: {kind},\n    \
             default: {BASE}::DefaultValue::{default},\n    \
             applies: {BASE}::Applies::{applies},\n    \
             page: {page},\n    \
             group: {group},\n    \
             requires: {requires_code},\n    \
             platforms: {platforms},\n    \
             control: {control},\n    \
             place: {place},\n    \
             line: {line},\n\
             }};",
            path = self.path,
            kind = spec.kind,
            requires_code = match &requires {
                Some((required, _)) => format!("Some({required:?})"),
                None => "None".to_owned(),
            },
        );
        let (owner, types) = (owner.to_owned(), spec.types);
        Ok(Static {
            id: id.to_owned(),
            boolean,
            shown: page != "None",
            requires,
            owner,
            name: upper,
            code,
            types,
        })
    }

    /// Where the Settings dialog shows the setting `id`: its page's `Page` and its group, as
    /// code, `None` for each where it shows nowhere. A page is one of [`PAGES`] and holds
    /// its rows in groups, so each comes with the other.
    fn place_in_dialog(
        &self,
        id: &str,
        table: &Table,
        line: usize,
    ) -> Result<(String, String), Error> {
        let fail = |field: &str, why: &str| self.fail(table, field, line, id, why);
        let page = match table.get("page") {
            None => None,
            Some(item) => {
                let page = PAGES.iter().find(|(page, _)| item.as_str() == Some(page));
                let pages: Vec<&str> = PAGES.iter().map(|(page, _)| *page).collect();
                let why = format!("page is one of the dialog's: {}", pages.join(", "));
                Some(page.ok_or_else(|| fail("page", &why))?.1)
            }
        };
        let group =
            match table.get("group") {
                None => None,
                Some(item) => Some(item.as_str().filter(|group| is_snake(group)).ok_or_else(
                    || {
                        fail(
                            "group",
                            "group is snake_case: a to z, 0 to 9 and _, a letter first",
                        )
                    },
                )?),
            };
        match (page, group) {
            (Some(page), Some(group)) => Ok((
                format!("Some({BASE}::Page::{page})"),
                format!("Some({group:?})"),
            )),
            (None, None) => Ok(("None".to_owned(), "None".to_owned())),
            (None, Some(_)) => Err(fail("group", "a group is on a page: give its page too")),
            (Some(_), None) => Err(fail(
                "page",
                "a page holds its rows in groups: give its group too",
            )),
        }
    }

    /// The platforms the Settings dialog draws the row of the setting `id` on, as code:
    /// `None` for every one, else a list of [`PLATFORMS`], each once. Only a setting on a
    /// page, `shown`, has a row to leave out.
    fn platforms(
        &self,
        id: &str,
        table: &Table,
        line: usize,
        shown: bool,
    ) -> Result<String, Error> {
        let fail = |why: &str| self.fail(table, "platforms", line, id, why);
        let Some(item) = table.get("platforms") else {
            return Ok("None".to_owned());
        };
        if !shown {
            return Err(fail(
                "platforms says where its row is drawn: give its page and group",
            ));
        }
        let ids: Vec<&str> = PLATFORMS.iter().map(|(id, _)| *id).collect();
        let why = format!("platforms is a list of {}, each once", ids.join(", "));
        let items = item.as_array().filter(|items| !items.is_empty());
        let items = items.ok_or_else(|| fail(&why))?;
        let mut variants: Vec<&str> = Vec::new();
        for item in items {
            let found = PLATFORMS.iter().find(|(id, _)| item.as_str() == Some(id));
            match found {
                Some((_, variant)) if !variants.contains(variant) => variants.push(variant),
                _ => return Err(fail(&why)),
            }
        }
        let code: Vec<String> = variants
            .iter()
            .map(|variant| format!("{BASE}::Platform::{variant}"))
            .collect();
        Ok(format!("Some(&[{}])", code.join(", ")))
    }

    /// Refuses a number of the setting `id` shown on a page, `shown`, whose values are not
    /// all on one grid: it declares `decimals`, and its `min`, `max`, `step`, `above` and
    /// a `default` of a value are each a whole number of 10^-decimals, so the dialog's
    /// controls round every value, its ends included, as the store keeps it.
    fn on_grid(&self, id: &str, table: &Table, line: usize, shown: bool) -> Result<(), Error> {
        if !shown || table.get("kind").and_then(Item::as_str) != Some("number") {
            return Ok(());
        }
        // The decimals as the number's kind reads them, whole, written 1 or 1.0.
        let decimals = table
            .get("decimals")
            .and_then(Item::as_value)
            .and_then(number);
        let Some(decimals) = decimals.filter(|d| d.fract() == 0.0 && *d >= 0.0) else {
            let why = "a number on a page declares the decimals it is kept with";
            return Err(self.fail(table, "decimals", line, id, why));
        };
        let grid = 10f64.powi(-(decimals as i32));
        for field in ["min", "max", "step", "above", "default"] {
            let value = table.get(field).and_then(Item::as_value);
            let Some(n) = value.and_then(number) else {
                continue;
            };
            // Counted as the Settings dialog counts them, off the number as written.
            if f64::from(super::decimal_places(n)) > decimals {
                let why = format!("{field}, {n}, is no whole number of {grid}, its decimals' step");
                return Err(self.fail(table, field, line, id, &why));
            }
        }
        // Distinct values stay distinct as the `f32`s the setting is kept in.
        let values: Vec<(&str, f64)> = ["min", "max", "above", "default"]
            .into_iter()
            .filter_map(|field| {
                let n = table.get(field).and_then(Item::as_value).and_then(number)?;
                Some((field, n))
            })
            .collect();
        for (i, &(field, n)) in values.iter().enumerate() {
            for &(other, m) in &values[i + 1..] {
                if n != m && n as f32 == m as f32 {
                    let why = format!("{field}, {n}, and {other}, {m}, are one f32: {}", n as f32);
                    return Err(self.fail(table, other, line, id, &why));
                }
            }
        }
        Ok(())
    }

    /// The control the Settings dialog draws the row of the setting `id` with, as code:
    /// `None` for its kind's own, else one of [`CONTROLS`] its kind, `spec`, has. Only a
    /// setting on a page, `shown`, has a row to draw.
    fn control(
        &self,
        id: &str,
        table: &Table,
        line: usize,
        shown: bool,
        spec: &Spec,
    ) -> Result<String, Error> {
        let fail = |why: &str| self.fail(table, "control", line, id, why);
        let Some(item) = table.get("control") else {
            return Ok("None".to_owned());
        };
        if !shown {
            return Err(fail(
                "control says how its row is drawn: give its page and group",
            ));
        }
        let kind = match spec.check {
            Check::Choice(_) => "choice",
            Check::Number { .. } => "number",
            Check::Text => "text",
            _ => "",
        };
        let named = CONTROLS
            .iter()
            .find(|(control, ..)| item.as_str() == Some(control));
        match named {
            Some((_, variant, of)) if *of == kind => {
                Ok(format!("Some({BASE}::Control::{variant})"))
            }
            _ => {
                let each: Vec<String> = CONTROLS
                    .iter()
                    .map(|(control, _, of)| format!("{control} for a {of}"))
                    .collect();
                Err(fail(&format!("control is {}", each.join(", "))))
            }
        }
    }

    /// The kind `table` declares, with its fields; any other field but `common` is
    /// refused. `line` is where a missing field is reported.
    fn spec(
        &self,
        id: &str,
        table: &dyn TableLike,
        line: usize,
        common: &[&str],
    ) -> Result<Spec, Error> {
        let fail = |field: &str, why: &str| self.fail(table, field, line, id, why);
        let string = |field| table.get(field).and_then(Item::as_str);
        // A number, or a whole one up to `most`.
        let number = |field: &str, most: Option<i64>| match table.get(field) {
            None => Ok(None),
            Some(item) => match (item.as_value().and_then(number), most) {
                (Some(n), None) => Ok(Some(n)),
                (Some(n), Some(most)) if n.fract() == 0.0 && (0.0..=most as f64).contains(&n) => {
                    Ok(Some(n))
                }
                _ => {
                    let what =
                        most.map_or("a number".to_owned(), |most| format!("from 0 to {most}"));
                    Err(fail(
                        field,
                        &format!("{field} is {what}, not {}", self.source(item.span())),
                    ))
                }
            },
        };
        let some = |n: Option<f64>| n.map_or("None".to_owned(), |n| format!("Some({})", float(n)));
        let (check, ty, kind, fields): (Check, String, String, &[&str]) = match string("kind") {
            Some("boolean") => (Check::Boolean, "bool".into(), "Boolean".into(), &[]),
            Some("number") => {
                let (min, max, above, step) = (
                    number("min", None)?,
                    number("max", None)?,
                    number("above", None)?,
                    number("step", None)?,
                );
                let decimals = number("decimals", Some(9))?.map(|n| n as i64);
                let factor = number("factor", None)?;
                if factor.is_some_and(|factor| factor as f32 <= 0.0) {
                    return Err(fail("factor", "factor is more than 0"));
                }
                let unit = match table.get("unit") {
                    None => None,
                    Some(item) => {
                        Some(item.as_str().filter(|unit| is_unit(unit)).ok_or_else(|| {
                            fail("unit", "unit is the id of its words: a to z, 0 to 9 and -")
                        })?)
                    }
                };
                match (min, max, above, step) {
                    (Some(min), Some(max), _, _) if min > max => {
                        return Err(fail("min", &format!("min, {min}, is over max, {max}")));
                    }
                    (Some(_), _, Some(_), _) => {
                        return Err(fail("above", "min and above are both minimums: give one"));
                    }
                    (_, Some(max), Some(above), _) if above >= max => {
                        let why = format!("above, {above}, is not under max, {max}");
                        return Err(fail("above", &why));
                    }
                    (_, _, _, Some(step)) if step as f32 <= 0.0 => {
                        return Err(fail("step", "step is more than 0"));
                    }
                    _ => {}
                }
                let (min_, max_, above_, step) = (some(min), some(max), some(above), some(step));
                let factor = some(factor);
                let kind = format!(
                    "Number({BASE}::Number {{ min: {min_}, max: {max_}, above: {above_}, step: {step}, decimals: {decimals:?}, unit: {unit:?}, factor: {factor} }})"
                );
                (
                    Check::Number { min, max, above },
                    "f32".into(),
                    kind,
                    &["min", "max", "above", "step", "decimals", "unit", "factor"],
                )
            }
            // A path that is no `Choice` stops the build where its static compiles.
            Some("choice") => match string("type") {
                Some(path) if !path.is_empty() => (
                    Check::Choice(path.into()),
                    path.into(),
                    format!("Choice({path:?})"),
                    &["type"],
                ),
                _ => return Err(fail("type", "a choice names its Rust type: type = \"…\"")),
            },
            Some("text") => (Check::Text, "&'static str".into(), "Text".into(), &[]),
            Some("list") => {
                let of = self.of(id, table, line)?;
                let length = number("length", Some(4096))?.map(|n| n as i64);
                let ty = match length {
                    Some(n) => format!("[{}; {n}]", of.ty),
                    None => format!("&'static [{}]", of.ty),
                };
                let kind = format!("List {{ of: &{}, length: {length:?} }}", of.kind);
                (
                    Check::List {
                        of: Box::new(of),
                        length,
                    },
                    ty,
                    kind,
                    &["of", "length"],
                )
            }
            Some("table") => match string("by") {
                Some(by) if REGISTRIES.contains(&by) => {
                    let of = self.of(id, table, line)?;
                    let ty = format!("{BASE}::Table<{}>", of.ty);
                    let kind = format!("Table {{ by: {by:?}, of: &{} }}", of.kind);
                    (Check::Table(Box::new(of)), ty, kind, &["by", "of"])
                }
                _ => {
                    let by = REGISTRIES.join(", ");
                    return Err(fail("by", &format!("by names the ids that key it: {by}")));
                }
            },
            _ => {
                return Err(fail(
                    "kind",
                    "kind is boolean, number, choice, text, list or table",
                ));
            }
        };
        let known =
            |field: &str| field == "kind" || common.contains(&field) || fields.contains(&field);
        if let Some((field, _)) = table.iter().find(|(field, _)| !known(field)) {
            return Err(fail(field, &format!("unknown field {field}")));
        }
        let types = match &check {
            Check::Choice(path) => vec![path.clone()],
            Check::List { of, .. } | Check::Table(of) => of.types.clone(),
            _ => Vec::new(),
        };
        Ok(Spec {
            check,
            ty,
            kind: format!("{BASE}::Kind::{kind}"),
            types,
        })
    }

    /// The kind of a list's items or a table's values: a kind's name, or an inline table of
    /// `kind` and that kind's fields.
    fn of(&self, id: &str, table: &dyn TableLike, line: usize) -> Result<Spec, Error> {
        let why = "of is its items' kind, by name or as an inline table";
        let error = self.fail(table, "of", line, id, why);
        match table.get("of").and_then(Item::as_value) {
            Some(Value::String(kind)) => {
                let mut named = InlineTable::new();
                named.insert("kind", kind.value().as_str().into());
                self.spec(id, &named, error.line, &[])
            }
            Some(Value::InlineTable(inner)) => self.spec(id, inner, error.line, &[]),
            _ => Err(error),
        }
    }

    /// `value` as Rust code of `spec`'s values, or why it is none; `at` names the setting
    /// in a choice's message.
    fn value(&self, spec: &Spec, value: &Value, at: &str) -> Result<String, String> {
        let source = self.source(value.span());
        let not = |kind: &str| format!("{source} is not {kind}");
        match &spec.check {
            Check::Boolean => value
                .as_bool()
                .map(|b| b.to_string())
                .ok_or_else(|| not("a boolean")),
            Check::Number { min, max, above } => {
                let n = number(value).ok_or_else(|| not("a number"))?;
                match (*min, *max, *above) {
                    (Some(min), _, _) if (n as f32) < min as f32 => {
                        Err(format!("{n} is under its minimum, {min}"))
                    }
                    (_, Some(max), _) if (n as f32) > max as f32 => {
                        Err(format!("{n} is over its maximum, {max}"))
                    }
                    (_, _, Some(above)) if (n as f32) <= above as f32 => {
                        Err(format!("{n} is not above {above}"))
                    }
                    _ => Ok(float(n)),
                }
            }
            Check::Choice(path) => {
                let id = value.as_str().ok_or_else(|| not("a choice's id"))?;
                let why = format!("{at}: {id:?} is none of {path}'s options");
                Ok(format!("{BASE}::option::<{path}>({id:?}, {why:?})"))
            }
            Check::Text => value
                .as_str()
                .map(|text| format!("{text:?}"))
                .ok_or_else(|| not("a text")),
            Check::List { of, length } => {
                let items = value.as_array().ok_or_else(|| not("a list"))?;
                if let Some(n) = *length
                    && items.len() as i64 != n
                {
                    return Err(format!("{source} has not {n} items"));
                }
                let code: Vec<String> = items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        self.value(of, item, at)
                            .map_err(|why| format!("item {}: {why}", i + 1))
                    })
                    .collect::<Result<_, _>>()?;
                let code = code.join(", ");
                Ok(if length.is_some() {
                    format!("[{code}]")
                } else {
                    format!("&[{code}]")
                })
            }
            Check::Table(of) => {
                let entries = value
                    .as_inline_table()
                    .ok_or_else(|| not("an inline table"))?;
                let code: Vec<String> = entries
                    .iter()
                    .map(|(key, item)| match self.value(of, item, at) {
                        Ok(code) => Ok(format!("({key:?}, {code})")),
                        Err(why) => Err(format!("{key}: {why}")),
                    })
                    .collect::<Result<_, _>>()?;
                Ok(format!("&[{}]", code.join(", ")))
            }
        }
    }

    /// The comment right above `table`'s header as doc comments, without its `#`, then a
    /// blank one; nothing without a comment.
    fn notes(&self, table: &Table) -> String {
        let prefix = table.decor().prefix().and_then(|p| p.span());
        let lines = prefix
            .map_or("", |span| &self.text[span])
            .lines()
            .rev()
            .map(str::trim);
        let mut notes: Vec<&str> = lines.take_while(|line| line.starts_with('#')).collect();
        notes.reverse();
        let mut code = String::new();
        for note in &notes {
            let note = note.trim_start_matches('#');
            match escape(note.strip_prefix(' ').unwrap_or(note)).trim_end() {
                "" => code.push_str("///\n"),
                note => _ = writeln!(code, "/// {note}"),
            }
        }
        if !notes.is_empty() {
            code.push_str("///\n");
        }
        code
    }
}

/// A finite number that an `f32` holds, whole or not.
fn number(value: &Value) -> Option<f64> {
    let n = value
        .as_float()
        .or_else(|| value.as_integer().map(|i| i as f64))?;
    (n.is_finite() && n.abs() <= f64::from(f32::MAX)).then_some(n)
}

/// `a` to `z`, `0` to `9` and `_`, a letter first.
fn is_snake(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A unit's id, as its words' message names it (`unit-<unit>`): `a` to `z`, `0` to `9` and
/// `-`, a letter first.
fn is_unit(unit: &str) -> bool {
    unit.starts_with(|c: char| c.is_ascii_lowercase())
        && unit
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_owner(owner: &str) -> bool {
    match owner.strip_prefix("tool:") {
        Some(tool) => is_snake(tool),
        None => matches!(owner, "app" | "engine" | "export" | "import"),
    }
}

/// A number as an `f32` literal: `1.0`, never `1`.
fn float(n: f64) -> String {
    format!("{n:?}")
}

/// A note as a doc comment's Markdown: brackets and angle brackets outside code taken as
/// themselves, not as links or HTML.
fn escape(note: &str) -> String {
    let mut code = false;
    let mut escaped = String::with_capacity(note.len());
    for c in note.chars() {
        code ^= c == '`';
        if !code && matches!(c, '[' | ']' | '<' | '>') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

impl Schema {
    /// Every setting's id, whoever owns it, in the file's order: a test's way to the ids
    /// the schema declares without reading its text.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.settings.iter().map(|setting| setting.id.as_str())
    }

    /// The code of `owner`'s settings, for its build script to write.
    pub fn generate(&self, owner: &str) -> String {
        self.generate_all(&[owner])
    }

    /// The code of the settings each of `owners` owns, one registry of them all in the
    /// schema's order, for a build script whose crate holds several owners.
    pub fn generate_all(&self, owners: &[&str]) -> String {
        for owner in owners {
            assert!(
                is_owner(owner),
                "no owner {owner}: one is app, engine, export, import or tool:<id>"
            );
        }
        let owner = owners
            .iter()
            .map(|owner| format!("`{owner}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut code = format!(
            "// The settings {owner} owns, generated by apertrust-base's settings generator\n\
             // (decision 43) from {}. Never edit it: change the schema.\n",
            self.path
        );
        let mut types: Vec<&str> = Vec::new();
        let mut names = String::new();
        for setting in self
            .settings
            .iter()
            .filter(|setting| owners.contains(&setting.owner.as_str()))
        {
            code.push('\n');
            code.push_str(&setting.code);
            types.extend(setting.types.iter().map(String::as_str));
            let _ = write!(names, "\n    &{},", setting.name);
        }
        let end = if names.is_empty() { "" } else { "\n" };
        let _ = writeln!(
            code,
            "\n/// Every setting {owner} owns, in the schema's order: the registry its store reads \
             and writes\n/// (`Store::open`).\n\
             pub static {REGISTRY}: &[&dyn {BASE}::Declared] = &[{names}{end}];"
        );
        types.sort();
        types.dedup();
        for path in types {
            let _ = write!(
                code,
                "\nconst _: () = assert!(\n    {BASE}::distinct::<{path}>(),\n    \
                 \"{path}: two of its options share an id\"\n);\n"
            );
        }
        code
    }
}

#[cfg(test)]
mod tests {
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
        // Three tools have settings, generated together as the tools' crate generates them:
        // Exposure's Picker target, Lightness and reference, Colour calibration's area colour
        // mapping, and the Metadata tool's rows shown and groups open.
        let tools = ["tool:exposure", "tool:channelmixerrgb", "tool:metadata"];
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
                "tools.exposure.target",
                "tools.exposure.lightness",
                "tools.exposure.reference_lightness",
                "tools.exposure.reference_photo",
                "tools.channelmixerrgb.area_mode",
                "tools.channelmixerrgb.channel_mixing",
                "tools.channelmixerrgb.target_lightness",
                "tools.channelmixerrgb.target_hue",
                "tools.channelmixerrgb.target_chroma",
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
        let ids = [Platform::Windows.id(), Platform::Mac.id(), Platform::Linux.id()];
        assert_eq!(PLATFORMS.map(|(id, _)| id), ids);
        let s = "::apertrust_base::settings";
        let code = accepted(&backend("platforms = [\"windows\"]\n")).generate("engine");
        let windows = format!("requires: None,\n    platforms: Some(&[{s}::Platform::Windows]),\n    control: None,\n    place: 0,");
        assert!(code.contains(&windows), "{code}");
        let code = accepted(&backend("platforms = [\"linux\", \"macos\"]\n")).generate("engine");
        let two = format!("platforms: Some(&[{s}::Platform::Linux, {s}::Platform::Mac]),");
        assert!(code.contains(&two), "{code}");
        let why = "8: [engine.backend]: platforms is a list of windows, macos, linux, each once";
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
        let all =
            "[all]\nowner = \"app\"\nkind = \"boolean\"\ndefault = true\napplies = \"at-once\"\n";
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
}
