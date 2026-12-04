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
const PLATFORMS: [(&str, &str); 4] = [
    ("windows", "Windows"),
    ("macos", "Mac"),
    ("linux", "Linux"),
    ("android", "Android"),
];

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
mod tests;
