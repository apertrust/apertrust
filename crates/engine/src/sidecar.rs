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

//! Edits saved beside the photo (`docs/library.md`, Sidecars): `IMG.ARW.apxmp`,
//! an XMP file. Version 2 (decisions 47 and 78), which the engine writes, holds the edit's
//! history ([`crate::history`]): its virtual copies, the first the one a photo opens, each
//! with its clock vector, its log of steps and its end, each step one tool's whole state
//! after it written as version 1 writes a tool. The edit is the log's fold. Version 1
//! (decision 28) held the [`Edit`] alone: each tool it touches, in the tools' order,
//! with its version, the controls set and its marks, then the operation parameters no
//! tool owns, only of operations an unedited photo runs, each operation with its schema
//! version as version 0 had them (decision 48). It reads as one copy, a step of each of
//! its entries sharing a batch, and is written as version 2 at the next change.
//!
//! The file's text layer, its XMP, structure, versions and build record, is
//! `apertrust_library::sidecar`'s (decision 54), which knows no tool or operation: this
//! module is the typed reading and writing on top of it. It turns the entries of the
//! first copy's steps ([`Edits`]), which hold their values as text, into the steps of a
//! [`Log`] with the tool definitions, and a log into entries. See that crate for the
//! file's layout.
//!
//! Numbers are written in their shortest exact form, choices by option id, points as
//! `x,y` pairs separated by spaces, and the marks (`apertrust:kept`, `apertrust:auto`)
//! as lists of control ids. An untouched control is left out. A switched tool that is on
//! has `apertrust:enabled="true"`; one off that holds a value off its defaults, kept for
//! when it is turned on again, has `apertrust:enabled="false"`; one off with none writes
//! no `enabled` (decisions 32 and 115). A tool on by default that is off has
//! `apertrust:enabled="false"`, whatever its values; on, it writes no `enabled`, and one
//! without it reads as on (decision 115).
//!
//! A saved edit always opens (decision 21): a tool, control, operation or parameter
//! the engine does not know, or a value it cannot read, is left out, a number outside
//! its range is clamped, an older tool version is migrated, and a newer tool or
//! another schema version is read by name, each with a warning, in every entry of every
//! step. A parameter a tool owns, or one of an operation an unedited photo does not
//! run, is left out with a warning too, and a step left with no entry is left out. Version
//! 0, which held only operation parameters, still opens that way.
//!
//! The file records the build that wrote it, in `x:xmptk` (decision 44's version, which
//! the binaries hand the engine). An edit a newer Apertrust wrote is told by what it holds
//! ([`Newer`], decision 43): a file version above [`COPIES_VERSION`], read as this version
//! lays it out, a tool version above its definition's or no whole number, or a tool
//! this build neither has nor has retired (`apertrust_tools::RETIRED`), whose values a
//! save would lose, or an always-on tool turned on or off (decision 115). So is one of
//! whose history the text layer cannot read part ([`Problem`]). Such an
//! edit opens for viewing only ([`ViewOnly`]); a retired tool's values are left out with a
//! warning, as an older build wrote them. A switched tool that holds a value off its
//! defaults with no `enabled`, which no build writes, is read as on, with a warning.

use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use apertrust_library::clock::{Clock, MachineId};
use apertrust_plugin::{Operation, ParamValues};
use apertrust_tools::{
    ControlValue, Mark, ProcessingDefinition, ProcessingTool, ToolValues, check,
};
use thiserror::Error;

pub(crate) use apertrust_base::fs::file_name;
pub(crate) use apertrust_library::sidecar::writer;
use apertrust_library::sidecar::{self as text, Document, FIRST_COPY, VirtualCopy};
pub use apertrust_library::sidecar::{
    CONTROL_NAMESPACE, COPIES_VERSION, Edits, Entry, NAMESPACE, Newer, PARAM_NAMESPACE, Problem,
    Reason, SidecarError, ViewOnly, path_for, photo_for, read_fingerprint, write_xml,
};

use crate::edit::Edit;
use crate::history::{
    self, AppliedStyle, BatchId, Change, Log, Note, Step, StepId, StepSource, StyleTool,
};

/// An edit read back: its log and the edit it folds to, the version it was saved as, the
/// build that wrote it, what could not be used, and the file as text, which a write keeps.
pub struct Loaded {
    /// The log's fold, each tool's last entry up to the end.
    pub edit: Edit,
    /// The first virtual copy's history: a version 1 file's a step of each entry.
    pub log: Log,
    pub version: u32,
    /// The build that wrote it, as its `x:xmptk` records it; `None` for a file that
    /// records no Apertrust build.
    pub build: Option<String>,
    /// The first thing it holds that tells a newer Apertrust wrote it, or `None` where a
    /// save would keep everything it holds.
    pub newer: Option<Newer>,
    /// What of its history the text layer could not read as written ([`Edits::problems`]).
    pub problems: Vec<Problem>,
    pub warnings: Vec<String>,
    /// The file as text: the photo's name and fingerprint, and its copies, the first the
    /// log's, with its id, number, name and clock vector, which [`log_xml`] writes the log
    /// into, the others kept as read.
    pub file: Edits,
}

impl Loaded {
    /// The edit as one this build opens for viewing only, a newer Apertrust's first, then
    /// one with a problem; or `None` where this build may save it.
    pub fn view_only(&self) -> Option<ViewOnly> {
        let reason = match (&self.newer, self.problems.first()) {
            (Some(newer), _) => Reason::Newer(newer.clone()),
            (None, Some(problem)) => Reason::Unreadable(problem.clone()),
            (None, None) => return None,
        };
        Some(ViewOnly {
            build: self.build.clone(),
            reason,
        })
    }

    /// The log's copy's clock vector: the latest clock of each machine that changed it.
    pub fn clocks(&self) -> &[Clock] {
        self.file.copies.first().map_or(&[], |copy| &copy.clocks)
    }
}

/// Writes `edit` to `path` as `build` writes version 1 ([`to_xml`], [`write_xml`]): a file
/// every build reads, as tests and fixtures make one; the engine saves with [`write_log`].
pub fn write(
    path: &Path,
    edit: &Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    build: &str,
) -> io::Result<()> {
    write_xml(path, &to_xml(edit, operations, tools, build))
}

/// Writes `log` to `path` as `build` writes it ([`log_xml`], [`write_xml`]), through the
/// safe write, so a write cut off midway leaves the file as it was.
pub fn write_log(
    path: &Path,
    file: &Edits,
    log: &Log,
    clocks: &[Clock],
    (operations, tools): (&[&dyn Operation], &[&dyn ProcessingTool]),
    build: &str,
) -> io::Result<()> {
    write_xml(
        path,
        &log_xml(file, log, clocks, (operations, tools), build),
    )
}

/// Reads the edit at `path` for `operations` and `tools`, with `retired` the ids of the
/// tools Apertrust has retired ([`from_xml_at`]), its modified time naming a version 1
/// file's steps, logging what is left out.
pub fn read(
    path: &Path,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    retired: &[&str],
) -> Result<Loaded, SidecarError> {
    let loaded = from_edits(text::read_edits(path)?, operations, tools, retired);
    for warning in &loaded.warnings {
        tracing::warn!(target: "pipe", "{}: {warning}", path.display());
    }
    Ok(loaded)
}

/// A file's size and modified time, which tell the edit writer that a sidecar changed since
/// the session last read or wrote it (`docs/history.md`, Behaviour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub len: u64,
    pub modified: Option<SystemTime>,
}

impl Stamp {
    /// The file at `path`'s, `None` where there is none, it is no file, as a folder in its
    /// place, or it cannot be looked at.
    pub(crate) fn of(path: &Path) -> Option<Stamp> {
        let metadata = std::fs::metadata(path)
            .ok()
            .filter(std::fs::Metadata::is_file)?;
        Some(Stamp::from_metadata(&metadata))
    }

    /// A file's, from `metadata` read of it.
    pub(crate) fn from_metadata(metadata: &std::fs::Metadata) -> Stamp {
        Stamp {
            len: metadata.len(),
            modified: metadata.modified().ok(),
        }
    }
}

/// A file's size, modified time and the BLAKE3 hash of its bytes: what tells a write over
/// the file as read that another program wrote it after it was read, one that kept the size
/// and set the time back among them (decision 109), as `apertrust-cli edit` stamps a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub len: u64,
    pub modified: Option<SystemTime>,
    pub hash: [u8; 32],
}

impl FileStamp {
    /// The file at `path`'s, from the one file opened, `None` where there is none; an error
    /// where one is there that cannot be read, as a folder in its place, so nothing is
    /// written over what could not be read.
    pub fn read(path: &Path) -> io::Result<Option<FileStamp>> {
        use std::io::Read;
        let mut file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let metadata = file.metadata()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(Some(FileStamp::of(&metadata, &bytes)))
    }

    /// A file's, from `metadata` and the `bytes` read of it.
    pub fn of(metadata: &std::fs::Metadata, bytes: &[u8]) -> FileStamp {
        FileStamp {
            len: metadata.len(),
            modified: metadata.modified().ok(),
            hash: apertrust_library::index::hash(bytes),
        }
    }
}

/// The XMP of an edit as `build` writes version 1, the build recorded in `x:xmptk`: every
/// tool it touches in the order of `tools`, then every operation it sets a parameter
/// of in the order of `operations`. Every build reads it; the engine writes version 2
/// ([`log_xml`]).
pub fn to_xml(
    edit: &Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    build: &str,
) -> String {
    let mut document = Document::new(build);
    for tool in tools {
        let definition = tool.definition();
        if let Some(values) = edit.tools.get(definition.tool.id).filter(|v| !v.is_empty()) {
            document.entries.push(tool_entry(definition, values));
        }
    }
    for operation in operations {
        let manifest = operation.manifest();
        if let Some(params) = (edit.params.get(manifest.id)).filter(|p| p.iter().next().is_some()) {
            document.entries.push(operation_entry(*operation, params));
        }
    }
    document.to_xml()
}

/// The XMP of `log` as `build` writes it, version 2, the build recorded in `x:xmptk`:
/// `file`'s photo, fingerprint and copies as read, its first copy's fields and name among them, but
/// the first copy's log, end and clock vector, which are `log`'s and `clocks`; for a file with no copy, the first copy,
/// [`FIRST_COPY`]. Each step's entries in its order, each written as version 1 writes it.
pub fn log_xml(
    file: &Edits,
    log: &Log,
    clocks: &[Clock],
    (operations, tools): (&[&dyn Operation], &[&dyn ProcessingTool]),
    build: &str,
) -> String {
    let first = file.copies.first();
    let copy = VirtualCopy {
        id: first.map_or_else(|| FIRST_COPY.to_owned(), |copy| copy.id.clone()),
        number: first.map_or_else(|| "0".to_owned(), |copy| copy.number.clone()),
        name: first.map(|copy| copy.name.clone()).unwrap_or_default(),
        name_clock: first.and_then(|copy| copy.name_clock),
        end: (log.steps()[..log.end()].last()).map_or_else(String::new, |step| step.id.to_string()),
        clocks: clocks.to_vec(),
        fields: first.map(|copy| copy.fields.clone()).unwrap_or_default(),
        history: (log.steps().iter())
            .map(|step| step_text(step, operations, tools))
            .collect(),
    };
    let others = file.copies.iter().skip(1).cloned();
    Edits {
        version: COPIES_VERSION,
        build: Some(build.to_owned()),
        photo: file.photo.clone(),
        fingerprint: file.fingerprint.clone(),
        copies: std::iter::once(copy).chain(others).collect(),
        other: file.other.clone(),
        problems: Vec::new(),
    }
    .to_xml()
}

/// Reads an edit's XMP for `operations` and `tools` ([`from_xml_at`]), as a file with no
/// modified time.
pub fn from_xml(
    xml: &str,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    retired: &[&str],
) -> Result<Loaded, SidecarError> {
    from_xml_at(xml, None, operations, tools, retired)
}

/// Reads an edit's XMP for `operations` and `tools`, its file last modified at
/// `modified`, which a version 1 file's steps take as their time. A tool none of them
/// is, but one of `retired`, the ids of the tools Apertrust has retired, is an older
/// build's: left out with a warning, as any unknown tool is, but not [`Newer`].
pub fn from_xml_at(
    xml: &str,
    modified: Option<SystemTime>,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    retired: &[&str],
) -> Result<Loaded, SidecarError> {
    let modified = (modified.and_then(|modified| modified.duration_since(UNIX_EPOCH).ok()))
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        });
    let file = Edits::parse(xml, modified)?;
    Ok(from_edits(file, operations, tools, retired))
}

/// The log the first copy of `file` holds, and the edit it folds to, for `operations` and
/// `tools`: every entry of every step read as version 1's entry is, a step none of whose
/// entries this build keeps left out, its place in the end with it.
fn from_edits(
    file: Edits,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    retired: &[&str],
) -> Loaded {
    let mut newer = file.newer();
    let mut warnings = Vec::new();
    if newer.is_some() {
        let version = file.version;
        warnings.push(format!(
            "file version {version}, newer than this build's {COPIES_VERSION}; read as version {COPIES_VERSION}"
        ));
    }
    let (mut steps, mut end) = (Vec::new(), 0);
    if let Some(copy) = file.copies.first() {
        let applied = copy.applied();
        for (at, step) in copy.history.iter().enumerate() {
            let mut entries = Vec::new();
            for entry in &step.entries {
                let (read, found) =
                    read_entry(entry.clone(), &mut warnings, (operations, tools), retired);
                newer = newer.or(found);
                entries.extend(read);
            }
            let styles = (step.styles.as_ref()).map(|list| {
                read_styles(
                    list,
                    &mut warnings,
                    &mut newer,
                    (operations, tools),
                    retired,
                )
            });
            // A step left with no entry is left out, but one holding the styles applied.
            if entries.is_empty() && !step.entries.is_empty() && styles.is_none() {
                continue;
            }
            end += usize::from(at < applied);
            steps.push(typed_step(step, entries, styles));
        }
    }
    // A warning once, however many steps hold the same entry.
    let mut seen = HashSet::new();
    warnings.retain(|warning| seen.insert(warning.clone()));
    let log = Log::from_steps(steps, end);
    Loaded {
        edit: log.fold(),
        log,
        version: file.version,
        build: file.build.clone(),
        newer,
        problems: file.problems.clone(),
        warnings,
        file,
    }
}

/// A step of the text layer's with `entries`, its entries read, and `styles`, its list of
/// styles applied read: Reset's where it is noted `history-reset`; its one tool's where it
/// holds one entry; no tool's where it holds none and a list (decision 106), a list-only
/// step; else Reset's, as one of no entry and no list is. What cannot be read, which the
/// text layer told as a [`Problem`], is read as nothing: an id or a batch as 0, a source as
/// You, a clock as the unknown machine's at 1970.
fn typed_step(
    step: &text::Step,
    mut entries: Vec<history::Entry>,
    styles: Option<Vec<AppliedStyle>>,
) -> Step {
    let hex = |text: &str| u64::from_str_radix(text, 16).unwrap_or(0);
    let note = step.note.clone().map(|note| match note {
        text::Note::Message { id, args } => Note::Message { id, args },
        text::Note::Text(words) => Note::Text(words),
    });
    let reset = matches!(&note, Some(Note::Message { id, .. }) if id == Note::RESET);
    let change = match entries.len() {
        1 if !reset => Change::Entry(entries.remove(0)),
        0 if !reset && styles.is_some() => Change::None,
        _ => Change::Reset(entries),
    };
    Step {
        id: StepId(hex(&step.id)),
        clock: (step.clock).unwrap_or_else(|| Clock::at(0, None, MachineId::UNKNOWN)),
        source: StepSource::from_name(&step.source).unwrap_or(StepSource::You),
        note,
        batch: step.batch.as_deref().map(|batch| BatchId(hex(batch))),
        change,
        styles,
    }
}

/// A step's list of styles applied read (decision 106): each style's tools, its entries
/// before and after it read as every step's entries are, migrated or clamped with a
/// warning, what tells a newer Apertrust wrote them told in `newer` where nothing has yet;
/// a tool this build keeps none of, a retired tool, left out of both.
fn read_styles(
    list: &[text::AppliedStyle],
    warnings: &mut Vec<String>,
    newer: &mut Option<Newer>,
    (operations, tools): (&[&dyn Operation], &[&dyn ProcessingTool]),
    retired: &[&str],
) -> Vec<AppliedStyle> {
    let mut read = |entry: &Entry| {
        let (read, found) = read_entry(entry.clone(), warnings, (operations, tools), retired);
        *newer = newer.take().or(found);
        match read {
            Some(history::Entry::Tool { tool, values }) => Some((tool, values)),
            _ => None,
        }
    };
    (list.iter())
        .map(|style| AppliedStyle {
            name: style.name.clone(),
            file: style.file.clone(),
            tools: (style.before.iter().zip(&style.after))
                .filter_map(|(before, after)| {
                    let (before, after) = (read(before), read(after));
                    let ((tool, before), (_, after)) = (before?, after?);
                    Some(StyleTool {
                        tool,
                        before,
                        after,
                    })
                })
                .collect(),
        })
        .collect()
}

/// One entry of a step read for `operations` and `tools`: a tool's whole state, or an
/// operation's unowned parameters; a newer build's tool, which this build does not have,
/// by its stored name with no value, so the History tab lists it in an edit open for
/// viewing only, never written; or nothing where this build keeps none of it, a retired
/// tool or an operation it does not run unedited. And what in it tells a newer Apertrust
/// wrote it, if anything does.
fn read_entry(
    entry: Entry,
    warnings: &mut Vec<String>,
    (operations, tools): (&[&dyn Operation], &[&dyn ProcessingTool]),
    retired: &[&str],
) -> (Option<history::Entry>, Option<Newer>) {
    let mut read = Edit::default();
    match entry {
        Entry::Tool {
            tool,
            version,
            kept,
            auto,
            enabled,
            controls,
        } => {
            let newer = read_tool(
                &mut read,
                warnings,
                (tools, retired),
                (&tool, version.as_deref()),
                [(kept, Mark::Kept), (auto, Mark::Auto)],
                (enabled, controls),
            );
            let known = tools.iter().any(|m| m.definition().tool.id == tool);
            let entry = (known || newer.is_some()).then(|| history::Entry::Tool {
                values: read.tools.remove(&tool).unwrap_or_default(),
                tool,
            });
            (entry, newer)
        }
        Entry::Operation {
            operation,
            schema,
            params,
        } => {
            let kept = operations
                .iter()
                .any(|op| op.manifest().id == operation && op.manifest().default_enabled);
            let newer = read_operation(
                &mut read,
                warnings,
                operations,
                tools,
                (&operation, schema),
                params,
            );
            let entry = (kept || newer.is_some()).then(|| history::Entry::Operation {
                params: read.params.remove(&operation).unwrap_or_default(),
                operation,
            });
            (entry, newer)
        }
    }
}

/// Why a file's tool entry is not used (decision 106): a preset or a style holding it is
/// listed but cannot be applied, and is never rewritten.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Parked {
    /// A newer Apertrust's version of the tool: a `toolVersion` above this build's, or
    /// none that is a whole number, as written, or, at this build's version, a control,
    /// mark or `enabled` this build cannot keep or a value out of range or unreadable
    /// ([`Newer::Control`], [`Newer::Enabled`]), as the edit's reading makes such an edit
    /// view-only.
    #[error("made by a newer Apertrust's version of the tool, {version:?}")]
    NewerTool { version: String },
    /// A tool this build neither has nor has retired: a newer Apertrust's.
    #[error("made by a newer Apertrust: a tool this build does not have")]
    UnknownTool,
    /// A tool Apertrust has retired (`apertrust_tools::RETIRED`), an older build's.
    #[error("a tool Apertrust has retired")]
    Retired,
    /// An operation's entry, which only an edit holds, never a tool's values.
    #[error("an operation's parameters, not a tool's values")]
    NotATool,
}

/// A file's tool entry as a tool's values (decision 106), the tool's id with them: read as
/// an edit's entry is ([`from_xml_at`]), with the same parse, the migration of an older
/// tool version (`ProcessingTool::migrate`), its migrated values clamped to each control's
/// range, and a switched tool's on or off, each warning logged; a current version's value
/// out of range parks the entry. `tools` are the tools this build has,
/// `retired` the ids of those it has retired (`apertrust_tools::RETIRED`). A preset or a
/// style holds such entries, which [`crate::session::Command::SetTool`] applies.
pub fn tool_values(
    entry: &Entry,
    tools: &[&dyn ProcessingTool],
    retired: &[&str],
) -> Result<(String, ToolValues), Parked> {
    let Entry::Tool {
        tool,
        version,
        kept,
        auto,
        enabled,
        controls,
    } = entry
    else {
        return Err(Parked::NotATool);
    };
    let (mut read, mut warnings) = (Edit::default(), Vec::new());
    let newer = read_tool(
        &mut read,
        &mut warnings,
        (tools, retired),
        (tool, version.as_deref()),
        [(kept.clone(), Mark::Kept), (auto.clone(), Mark::Auto)],
        (enabled.clone(), controls.clone()),
    );
    for warning in &warnings {
        tracing::warn!(target: "settings", "{warning}");
    }
    let known = tools.iter().any(|m| m.definition().tool.id == tool);
    match newer {
        Some(Newer::Tool(_)) => Err(Parked::UnknownTool),
        Some(Newer::ToolVersion { version, .. }) => Err(Parked::NewerTool { version }),
        Some(_) => Err(Parked::NewerTool {
            version: version.clone().unwrap_or_default(),
        }),
        None if !known => Err(Parked::Retired),
        None => Ok((tool.clone(), read.tools.remove(tool).unwrap_or_default())),
    }
}

/// A step as the text layer holds it: its id, clock, source, note and batch as text, and
/// its entries each as version 1 writes one.
fn step_text(
    step: &Step,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> text::Step {
    text::Step {
        id: step.id.to_string(),
        clock: Some(step.clock),
        source: step.source.name().to_owned(),
        note: step.note.clone().map(|note| match note {
            Note::Message { id, args } => text::Note::Message { id, args },
            Note::Text(words) => text::Note::Text(words),
        }),
        batch: step.batch.map(|batch| batch.to_string()),
        entries: (step.change.entries().iter())
            .map(|entry| entry_text(entry, operations, tools))
            .collect(),
        styles: (step.styles.as_ref()).map(|list| {
            (list.iter())
                .map(|style| style_text(style, operations, tools))
                .collect()
        }),
    }
}

/// A style applied as the text layer holds it: its name and file, and each tool's entry
/// before it and after it as version 1 writes one.
fn style_text(
    style: &AppliedStyle,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> text::AppliedStyle {
    let entries = |state: fn(&StyleTool) -> &ToolValues| {
        (style.tools.iter())
            .map(|tool| {
                let entry = history::Entry::Tool {
                    tool: tool.tool.clone(),
                    values: state(tool).clone(),
                };
                entry_text(&entry, operations, tools)
            })
            .collect()
    };
    text::AppliedStyle {
        name: style.name.clone(),
        file: style.file.clone(),
        before: entries(|tool| &tool.before),
        after: entries(|tool| &tool.after),
    }
}

/// An entry as version 1 writes it; one of a tool or an operation this build does not
/// have, which only an edit open for viewing only holds and which is never written, by its
/// id alone.
fn entry_text(
    entry: &history::Entry,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Entry {
    match entry {
        history::Entry::Tool { tool, values } => {
            match tools.iter().find(|m| m.definition().tool.id == tool) {
                Some(found) => tool_entry(found.definition(), values),
                None => Entry::Tool {
                    tool: tool.clone(),
                    version: None,
                    kept: Vec::new(),
                    auto: Vec::new(),
                    enabled: None,
                    controls: Vec::new(),
                },
            }
        }
        history::Entry::Operation { operation, params } => {
            match operations.iter().find(|op| op.manifest().id == operation) {
                Some(found) => operation_entry(*found, params),
                None => Entry::Operation {
                    operation: operation.clone(),
                    schema: None,
                    params: Vec::new(),
                },
            }
        }
    }
}

/// A tool's state as its entry, as an edit and a preset write it (decision 106): its
/// version, its marks, `enabled` where a switched tool is on, `"true"`, where it is off
/// holding a value off its definition's defaults, `"false"`, and where a tool on by default
/// is off, `"false"` (decision 115), and each control set, in the definition's order. The
/// inverse of [`tool_values`].
pub fn tool_entry(definition: &ProcessingDefinition, values: &ToolValues) -> Entry {
    let marked = |mark| {
        definition
            .controls
            .iter()
            .map(|control| control.id)
            .filter(|id| values.mark(id) == Some(mark))
            .map(str::to_owned)
            .collect()
    };
    Entry::Tool {
        tool: definition.tool.id.to_owned(),
        version: Some(definition.version.to_string()),
        kept: marked(Mark::Kept),
        auto: marked(Mark::Auto),
        enabled: enabled(definition, values).map(str::to_owned),
        controls: definition
            .controls
            .iter()
            .filter_map(|control| {
                let value = values.get(control.id)?;
                Some((control.id.to_owned(), control.text(value).to_owned()))
            })
            .collect(),
    }
}

/// A tool's `apertrust:enabled`: `true` for a switched tool on, `false` for one off
/// holding a value off its definition's defaults, which a file without it would read as
/// on ([`switch`]), and none for one off with none, as before decision 115; `false` for a
/// tool on by default that is off, at its defaults or not, and none for one on; none for
/// an always-on tool.
fn enabled(definition: &ProcessingDefinition, values: &ToolValues) -> Option<&'static str> {
    if definition.always_on {
        return None;
    }
    if definition.on_by_default() {
        return (!values.is_on(definition)).then_some("false");
    }
    if values.enabled() {
        return Some("true");
    }
    let holds = || {
        (values.off_defaults(&definition.defaults()).values())
            .next()
            .is_some()
    };
    (definition.switched && holds()).then_some("false")
}

/// An operation's unowned parameters as its entry, with its schema's version.
fn operation_entry(operation: &dyn Operation, params: &ParamValues) -> Entry {
    let schema = operation.schema();
    Entry::Operation {
        operation: operation.manifest().id.to_owned(),
        schema: Some(schema.version),
        params: params
            .iter()
            .map(|(name, value)| {
                let text = schema
                    .param(name)
                    .map_or_else(|| value.to_string(), |param| param.text(value));
                (name.to_owned(), text)
            })
            .collect(),
    }
}

/// Reads one tool's entry into `edit`, `enabled` its `apertrust:enabled` as written;
/// what in it tells a newer Apertrust wrote it, if anything does.
fn read_tool(
    edit: &mut Edit,
    warnings: &mut Vec<String>,
    (tools, retired): (&[&dyn ProcessingTool], &[&str]),
    (id, saved): (&str, Option<&str>),
    marks: [(Vec<String>, Mark); 2],
    (enabled, controls): (Option<String>, Vec<(String, String)>),
) -> Option<Newer> {
    let Some(tool) = tools.iter().find(|m| m.definition().tool.id == id) else {
        if retired.contains(&id) {
            warnings.push(format!("tool {id} is retired; left out"));
            return None;
        }
        warnings.push(format!("no tool {id}, a newer Apertrust's; left out"));
        return Some(Newer::Tool(id.to_owned()));
    };
    let definition = tool.definition();
    let has = definition.version;
    // The saved version as written, and as a number; one that is no whole number is no
    // version this build knows.
    let saved = saved.map(|text| (text.trim(), text.trim().parse::<u32>()));
    // A control an older version had and this one lacks goes to the migration, read by
    // the shape of its text.
    let older = matches!(saved, Some((_, Ok(saved))) if saved < has);
    // `true` and `false` are the values this build writes (decision 115); any other is a
    // newer build's, which a save would lose, so the tool reads as if it had none and the
    // photo is view-only.
    let (written, unknown) = match enabled.as_deref().map(str::trim) {
        None => (None, None),
        Some("true") => (Some(true), None),
        Some("false") => (Some(false), None),
        Some(other) => (None, Some(other.to_owned())),
    };
    let mut incompatible = None;
    let mut values = ToolValues::new();
    values.set_enabled(written == Some(true));
    for (name, text) in controls {
        match definition.control(&name) {
            Some(control) => match control.parse(&text) {
                Ok(value) => values.set(control.id, value),
                Err(error) => {
                    if !older {
                        incompatible.get_or_insert_with(|| Newer::Control {
                            tool: id.to_owned(),
                            control: name.clone(),
                        });
                    }
                    warnings.push(format!("{id}: {error}; left out"));
                }
            },
            None => match older.then(|| loose(&text)).flatten() {
                Some(value) => values.set(&name, value),
                None => {
                    if !older {
                        incompatible.get_or_insert_with(|| Newer::Control {
                            tool: id.to_owned(),
                            control: name.clone(),
                        });
                    }
                    warnings.push(format!("{id} has no control {name}; left out"));
                }
            },
        }
    }
    for (names, mark) in marks {
        for name in names {
            if older || definition.control(&name).is_some() {
                values.set_mark(&name, Some(mark));
            } else {
                incompatible.get_or_insert_with(|| Newer::Control {
                    tool: id.to_owned(),
                    control: name.clone(),
                });
                warnings.push(format!("{id} has no control {name} to mark; left out"));
            }
        }
    }
    let newer = match saved {
        Some((_, Ok(saved))) if saved < has => {
            values = tool.migrate(saved, values);
            None
        }
        Some((_, Ok(saved))) if saved == has => None,
        Some((saved, _)) => {
            warnings.push(format!(
                "{id}: tool version {saved}, newer than this build's {has}; controls read by name"
            ));
            Some(Newer::ToolVersion {
                tool: id.to_owned(),
                version: saved.to_owned(),
                has,
            })
        }
        None => {
            warnings.push(format!(
                "{id}: no tool version, this build has {has}; controls read by name"
            ));
            None
        }
    };
    // What a migration gave back, and what was read, held to this version's controls.
    let mut checked = ToolValues::new();
    for (name, value) in values.values() {
        let Some(control) = definition.control(name) else {
            warnings.push(format!("{id} has no control {name}; left out"));
            continue;
        };
        match control.clamp(value.clone()) {
            Ok(clamped) => {
                if &clamped != value {
                    if !older {
                        incompatible.get_or_insert_with(|| Newer::Control {
                            tool: id.to_owned(),
                            control: name.to_owned(),
                        });
                    }
                    warnings.push(format!(
                        "{id}.{name} is {}, out of range; set to {}",
                        control.text(value),
                        control.text(&clamped)
                    ));
                }
                checked.set(control.id, clamped);
            }
            Err(error) => {
                if !older {
                    incompatible.get_or_insert_with(|| Newer::Control {
                        tool: id.to_owned(),
                        control: name.to_owned(),
                    });
                }
                warnings.push(format!("{id}: {error}; left out"));
            }
        }
    }
    for (name, mark) in values.marks() {
        match definition.control(name) {
            Some(control) => checked.set_mark(control.id, Some(mark)),
            None => warnings.push(format!("{id} has no control {name} to mark; left out")),
        }
    }
    let mut enabled = switch(definition, (&values, written), &mut checked, warnings);
    if let Some(unknown) = unknown {
        warnings.push(format!("{id}: enabled is {unknown:?}, a newer Apertrust's"));
        enabled = enabled.or(Some(Newer::Enabled(id.to_owned())));
    }
    let newer = newer.or(incompatible).or(enabled);
    if !checked.is_empty() {
        edit.tools.insert(definition.tool.id.to_owned(), checked);
    }
    newer
}

/// A tool's on or off as read into `checked` from `values`, after its migration, and
/// `written`, its `apertrust:enabled` (decisions 32 and 115): a switched tool on as
/// `values` says, off where `false` is written, keeping its values, or, with no `enabled`,
/// on where a value is off its definition's defaults, which no build writes so, with a
/// warning, so it renders what it holds. A tool on by default is off where `false` is
/// written, keeping its values, and on with `true` or none, as every file before decision
/// 115 holds it. An always-on tool with `enabled` written is a newer build's.
///
/// The defaults compared are the definition's, not the tool's for the photo, as no
/// image context is known while the file is read: a switched tool whose defaults come
/// from the photo, as Lens correction's will, would take a value at its per-photo default
/// for one off it here, and read as on.
fn switch(
    definition: &ProcessingDefinition,
    (values, written): (&ToolValues, Option<bool>),
    checked: &mut ToolValues,
    warnings: &mut Vec<String>,
) -> Option<Newer> {
    let id = definition.tool.id;
    if definition.always_on {
        if values.enabled() || written.is_some() {
            warnings.push(format!("{id} is turned on or off, and it is always on"));
            return Some(Newer::Enabled(id.to_owned()));
        }
        return None;
    }
    if definition.on_by_default() {
        checked.set_on(definition, written != Some(false));
        return None;
    }
    let mut on = values.enabled();
    if !on
        && written.is_none()
        && checked
            .off_defaults(&definition.defaults())
            .values()
            .next()
            .is_some()
    {
        warnings.push(format!("{id} is off but holds values; read as on"));
        on = true;
    }
    checked.set_enabled(on);
    None
}

/// A control's value read without its control, by the shape of its text: a number,
/// `true` or `false`, or points. An option's id cannot be told from other text, so a
/// migration that renames an option needs more than this.
fn loose(text: &str) -> Option<ControlValue> {
    let text = text.trim();
    if let Ok(number) = text.parse() {
        return Some(ControlValue::Number(number));
    }
    if let Ok(flag) = text.parse() {
        return Some(ControlValue::Bool(flag));
    }
    text.split_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',')?;
            Some([x.parse().ok()?, y.parse().ok()?])
        })
        .collect::<Option<Vec<_>>>()
        .filter(|points| !points.is_empty())
        .map(ControlValue::Points)
}

fn read_operation(
    edit: &mut Edit,
    warnings: &mut Vec<String>,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    (id, saved): (&str, Option<u32>),
    params: Vec<(String, String)>,
) -> Option<Newer> {
    let Some(operation) = operations.iter().find(|op| op.manifest().id == id) else {
        warnings.push(format!("no operation {id}; left out"));
        return Some(Newer::Operation(id.to_owned()));
    };
    let manifest = operation.manifest();
    let schema = operation.schema();
    let older = saved.is_some_and(|saved| saved < schema.version);
    let mut incompatible = saved
        .filter(|saved| *saved > schema.version)
        .map(|version| Newer::OperationSchema {
            operation: id.to_owned(),
            version,
            has: schema.version,
        });
    if !manifest.default_enabled {
        // Known legacy values are deliberately left out, but data this schema cannot
        // represent must still protect the file from a lossy save.
        if !older {
            for (name, text) in &params {
                let supported = schema.param(name).is_some_and(|param| {
                    param
                        .parse(text)
                        .and_then(|value| param.clamp(value).map(|clamped| clamped == value))
                        .unwrap_or(false)
                });
                if !supported {
                    incompatible.get_or_insert_with(|| Newer::Parameter {
                        operation: id.to_owned(),
                        parameter: name.clone(),
                    });
                }
            }
        }
        warnings.push(format!("{id}: runs only while a tool sets it; left out"));
        return incompatible;
    }
    if saved != Some(schema.version) {
        warnings.push(format!(
            "{id}: schema version {}, this build has {}; read by name",
            saved.map_or("none".to_owned(), |v| v.to_string()),
            schema.version
        ));
    }
    for (name, text) in params {
        let Some(param) = schema.param(&name) else {
            if !older {
                incompatible.get_or_insert_with(|| Newer::Parameter {
                    operation: id.to_owned(),
                    parameter: name.clone(),
                });
            }
            warnings.push(format!("{id} has no parameter {name}; left out"));
            continue;
        };
        if let Some(owner) = check::owner(tools, manifest.id, param.name) {
            warnings.push(format!(
                "{id}.{name}: the tool {} owns it now; left out",
                owner.definition().tool.id
            ));
            continue;
        }
        match param.parse(&text).and_then(|value| {
            let clamped = param.clamp(value)?;
            Ok((value, clamped))
        }) {
            Ok((value, clamped)) => {
                if clamped != value {
                    if !older {
                        incompatible.get_or_insert_with(|| Newer::Parameter {
                            operation: id.to_owned(),
                            parameter: name.clone(),
                        });
                    }
                    warnings.push(format!(
                        "{id}.{name} is {text}, out of range; set to {}",
                        param.text(clamped)
                    ));
                }
                edit.params
                    .entry(manifest.id.to_owned())
                    .or_default()
                    .set(param.name, clamped);
            }
            Err(error) => {
                if !older {
                    incompatible.get_or_insert_with(|| Newer::Parameter {
                        operation: id.to_owned(),
                        parameter: name.clone(),
                    });
                }
                warnings.push(format!("{id}: {error}; left out"));
            }
        }
    }
    incompatible
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use apertrust_library::sidecar::RDF_NAMESPACE as RDF;
    use apertrust_plugin::{
        Domain, ImageContext, Kernel, Kind, Manifest, NotPorted, Param, ParamValues, Prepared,
        Schema, Slot, Stage, Value,
    };
    use apertrust_tools::{
        ChoiceStyle, Control, ControlKind, ControlValue, Owned, ProcessingDefinition, Reset, Row,
        Setting, Slider, Tab, ToolDefinition, Widget,
    };

    use super::*;

    /// An operation with one parameter of each kind, which an unedited photo runs.
    struct Fake;

    static MANIFEST: Manifest = Manifest {
        id: "fake",
        version: 1,
        slot: Slot {
            stage: Stage::CameraRgb,
            order: 21.0,
        },
        domain: Domain::Scene,
        layers: true,
        differentiable: false,
        radius: 0,
        default_enabled: true,
        provenance: None,
    };

    static SCHEMA: Schema = Schema {
        version: 2,
        params: &[
            Param {
                name: "amount",
                kind: Kind::Float {
                    default: 0.0,
                    min: -4.0,
                    max: 4.0,
                },
            },
            Param {
                name: "level",
                kind: Kind::Int {
                    default: 0,
                    min: 0,
                    max: 100,
                },
            },
            Param {
                name: "mode",
                kind: Kind::Choice {
                    default: 0,
                    choices: &["soft", "hard"],
                },
            },
            Param {
                name: "on",
                kind: Kind::Bool { default: true },
            },
            Param {
                name: "owned",
                kind: Kind::Float {
                    default: 0.0,
                    min: 0.0,
                    max: 1.0,
                },
            },
        ],
    };

    static KERNEL: Kernel = Kernel {
        name: "fake",
        wgsl: "",
        derivatives: false,
    };

    impl Operation for Fake {
        fn manifest(&self) -> &'static Manifest {
            &MANIFEST
        }

        fn schema(&self) -> &'static Schema {
            &SCHEMA
        }

        fn kernel(&self) -> &'static Kernel {
            &KERNEL
        }

        fn prepare(
            &self,
            _: &ParamValues,
            _: &apertrust_plugin::ImageContext,
            input: &apertrust_plugin::ImageDesc,
        ) -> Result<Prepared, NotPorted> {
            Ok(Prepared::per_pixel(input, Vec::new(), Vec::new()))
        }
    }

    /// The same, but run only while a tool sets it.
    struct Optional;

    static OPTIONAL: Manifest = Manifest {
        id: "optional",
        version: 1,
        slot: Slot {
            stage: Stage::CameraRgb,
            order: 22.0,
        },
        domain: Domain::Scene,
        layers: true,
        differentiable: false,
        radius: 0,
        default_enabled: false,
        provenance: None,
    };

    impl Operation for Optional {
        fn manifest(&self) -> &'static Manifest {
            &OPTIONAL
        }

        fn schema(&self) -> &'static Schema {
            &SCHEMA
        }

        fn kernel(&self) -> &'static Kernel {
            &KERNEL
        }

        fn prepare(
            &self,
            params: &ParamValues,
            image: &apertrust_plugin::ImageContext,
            input: &apertrust_plugin::ImageDesc,
        ) -> Result<Prepared, NotPorted> {
            Fake.prepare(params, image, input)
        }
    }

    /// An always-on tool with a control of each kind, owning `fake.owned`, at version 2;
    /// version 1 called `strength` `amount`.
    struct Look;

    static LOOK: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "look",
            tabs: &[Tab {
                id: None,
                rows: &[
                    Row::Slider(Slider::new("strength")),
                    Row::Choice {
                        control: "style",
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                    Row::Toggle {
                        control: "preserve",
                        end: &[],
                    },
                    Row::Custom {
                        widget: Widget::Curve,
                        controls: &["curve"],
                    },
                ],
            }],
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        version: 2,
        layers: true,
        auto: true,
        switched: false,
        always_on: true,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls: &[
            Control {
                id: "strength",
                kind: ControlKind::Number {
                    min: 0.0,
                    max: 1.0,
                    step: 0.01,
                    default: 0.0,
                },
                unit: None,
                unported: false,
            },
            Control {
                id: "style",
                kind: ControlKind::Choice {
                    options: &["soft", "hard"],
                    default: 0,
                    unported: &[],
                },
                unit: None,
                unported: false,
            },
            Control {
                id: "preserve",
                kind: ControlKind::Bool { default: true },
                unit: None,
                unported: false,
            },
            Control {
                id: "curve",
                kind: ControlKind::Points { default: &[] },
                unit: None,
                unported: false,
            },
        ],
        preset_rows: &[],
        views: &[],
        pickers: &[],
        facts: None,
    };

    impl ProcessingTool for Look {
        fn definition(&self) -> &'static ProcessingDefinition {
            &LOOK
        }

        fn owns(&self) -> &'static [Owned] {
            &[Owned {
                operation: "fake",
                param: "owned",
            }]
        }

        fn bind(
            &self,
            values: &ToolValues,
            _: &ImageContext,
            _: &apertrust_tools::Base,
        ) -> Vec<Setting> {
            values
                .number("strength")
                .map(|v| Setting::new("fake", "owned", Value::Float(v)))
                .into_iter()
                .collect()
        }

        fn migrate(&self, from: u32, mut values: ToolValues) -> ToolValues {
            if from < 2
                && let Some(amount) = values.remove("amount")
            {
                values.set("strength", amount);
            }
            values
        }
    }

    const OPERATIONS: &[&dyn Operation] = &[&Fake, &Optional];
    const TOOLS: &[&dyn ProcessingTool] = &[&Look];
    /// The build the tests' edits are written by, a development build's version.
    const BUILD: &str = "0.4.0+12~g1a2b3c4";

    fn edited() -> Edit {
        let mut edit = Edit::default();
        edit.set_control(
            &Look,
            "strength",
            ControlValue::Number(0.1 + 0.2),
            &apertrust_tools::testing::image(),
        )
        .unwrap();
        edit.set_control(
            &Look,
            "style",
            ControlValue::Choice(1),
            &apertrust_tools::testing::image(),
        )
        .unwrap();
        edit.set_control(
            &Look,
            "preserve",
            ControlValue::Bool(false),
            &apertrust_tools::testing::image(),
        )
        .unwrap();
        edit.set_control(
            &Look,
            "curve",
            ControlValue::Points(vec![[0.25, 0.2], [0.75, 0.8]]),
            &apertrust_tools::testing::image(),
        )
        .unwrap();
        // Released, keeping its value, so not every set control is kept.
        edit.keep(&Look, "preserve", false).unwrap();
        for (name, value) in [
            ("amount", Value::Float(0.1 + 0.2)),
            ("level", Value::Int(42)),
            ("mode", Value::Choice(1)),
            ("on", Value::Bool(false)),
        ] {
            edit.set_param(OPERATIONS, TOOLS, "fake", name, value)
                .unwrap();
        }
        edit
    }

    /// A version 0 file with the fake's entry, with these attributes.
    fn version_0(attributes: &str) -> String {
        format!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="{RDF}">
            <rdf:Description rdf:about="" xmlns:apertrust="{NAMESPACE}" xmlns:p="{PARAM_NAMESPACE}" apertrust:version="0">
            <apertrust:operations><rdf:Seq><rdf:li>
            <rdf:Description apertrust:operation="fake" apertrust:schema="2" {attributes}/>
            </rdf:li></rdf:Seq></apertrust:operations></rdf:Description></rdf:RDF></x:xmpmeta>"#
        )
    }

    /// A version 1 file with one tool entry, with these attributes.
    fn version_1(attributes: &str) -> String {
        format!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="{RDF}">
            <rdf:Description rdf:about="" xmlns:apertrust="{NAMESPACE}" xmlns:c="{CONTROL_NAMESPACE}" apertrust:version="1">
            <apertrust:tools><rdf:Seq><rdf:li>
            <rdf:Description {attributes}/>
            </rdf:li></rdf:Seq></apertrust:tools></rdf:Description></rdf:RDF></x:xmpmeta>"#
        )
    }

    #[test]
    fn an_edit_reads_back_exactly() {
        let xml = to_xml(&edited(), OPERATIONS, TOOLS, BUILD);
        for written in [
            r#"apertrust:version="1""#,
            r#"apertrust:tool="look""#,
            r#"apertrust:toolVersion="2""#,
            r#"apertrust:kept="strength style curve""#,
            r#"control:style="hard""#,
            r#"control:curve="0.25,0.2 0.75,0.8""#,
            r#"param:mode="hard""#,
        ] {
            assert!(xml.contains(written), "{written} in {xml}");
        }
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.edit, edited());
        assert_eq!(loaded.newer, None);
    }

    #[test]
    fn an_edit_records_the_build_that_wrote_it() {
        let xml = to_xml(&edited(), OPERATIONS, TOOLS, BUILD);
        assert!(
            xml.contains(r#"x:xmptk="Apertrust 0.4.0+12~g1a2b3c4""#),
            "{xml}"
        );
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.build.as_deref(), Some(BUILD));
        // A packager's version is written as given, escaped.
        let xml = to_xml(&edited(), OPERATIONS, TOOLS, "1.0 \"R&D\"");
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.build.as_deref(), Some("1.0 \"R&D\""));
        // A file that names no Apertrust build, as one another tool rewrote, or an empty
        // one.
        let loaded = from_xml(&version_1(""), OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.build, None);
        let xml = to_xml(&edited(), OPERATIONS, TOOLS, " ");
        assert!(xml.contains(r#"x:xmptk="Apertrust  ""#), "{xml}");
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.build, None);
    }

    #[test]
    fn a_curve_with_no_points_between_its_ends_reads_back() {
        let mut edit = Edit::default();
        edit.set_control(
            &Look,
            "curve",
            ControlValue::Points(Vec::new()),
            &apertrust_tools::testing::image(),
        )
        .unwrap();
        let xml = to_xml(&edit, OPERATIONS, TOOLS, BUILD);
        assert!(xml.contains(r#"control:curve="""#), "{xml}");
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.edit, edit);
    }

    #[test]
    fn an_empty_edit_is_written_and_reads_back_empty() {
        let xml = to_xml(&Edit::default(), OPERATIONS, TOOLS, BUILD);
        assert!(!xml.contains("apertrust:operation="), "{xml}");
        assert!(!xml.contains("apertrust:tool="), "{xml}");
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.edit.is_empty());
        assert!(loaded.warnings.is_empty());
    }

    #[test]
    fn a_kept_control_without_a_value_reads_back() {
        let mut edit = Edit::default();
        edit.keep(&Look, "strength", true).unwrap();
        let xml = to_xml(&edit, OPERATIONS, TOOLS, BUILD);
        assert!(!xml.contains("control:strength"), "{xml}");
        assert_eq!(from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap().edit, edit);
    }

    #[test]
    fn what_cannot_be_used_is_left_out_or_clamped_with_a_warning() {
        let xml =
            version_0(r#"p:amount="9" p:level="x" p:mode="medium" p:unknown="1" p:on="true""#);
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        let params = &loaded.edit.params["fake"];
        assert_eq!(params.get("amount"), Some(Value::Float(4.0)));
        assert_eq!(params.get("on"), Some(Value::Bool(true)));
        assert_eq!(params.get("level"), None);
        assert_eq!(params.get("mode"), None);
        assert_eq!(loaded.warnings.len(), 4, "{:?}", loaded.warnings);

        let xml = version_1(
            r#"apertrust:tool="look" apertrust:toolVersion="2" apertrust:kept="strength grain"
               c:strength="1.5" c:style="medium" c:grain="1" c:curve="0,0 0.5""#,
        );
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        let values = &loaded.edit.tools["look"];
        assert_eq!(values.number("strength"), Some(1.0));
        assert_eq!(values.mark("strength"), Some(Mark::Kept));
        assert_eq!(values.get("style"), None);
        assert_eq!(values.get("curve"), None);
        // strength clamped; style, grain, curve and the mark on grain left out.
        assert_eq!(loaded.warnings.len(), 5, "{:?}", loaded.warnings);
    }

    #[test]
    fn an_option_not_ported_is_left_out_with_a_warning() {
        use apertrust_tools::testing::Sample;
        let xml = version_1(
            r#"apertrust:tool="sample" apertrust:toolVersion="1" c:method="film" c:size="fine""#,
        );
        let loaded = from_xml(&xml, OPERATIONS, &[&Sample], &[]).unwrap();
        let values = &loaded.edit.tools["sample"];
        assert_eq!(values.get("method"), None);
        assert_eq!(values.choice("size"), Some(0));
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        assert!(
            loaded.warnings[0].contains("film is not ported"),
            "{:?}",
            loaded.warnings
        );
    }

    #[test]
    fn version_0_loses_owned_and_optional_parameters_with_a_warning() {
        let xml = version_0(r#"p:amount="1" p:owned="0.5""#).replace(
            "</rdf:li></rdf:Seq>",
            r#"</rdf:li><rdf:li><rdf:Description apertrust:operation="optional" apertrust:schema="2" p:amount="1"/></rdf:li></rdf:Seq>"#,
        );
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.version, 0);
        assert_eq!(loaded.edit.params.len(), 1);
        let params = &loaded.edit.params["fake"];
        assert_eq!(params.get("amount"), Some(Value::Float(1.0)));
        assert_eq!(params.get("owned"), None);
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        assert!(
            loaded.warnings[0].contains("tool look"),
            "{:?}",
            loaded.warnings
        );
        assert!(
            loaded.warnings[1].contains("optional"),
            "{:?}",
            loaded.warnings
        );
        // Saved again, it is version 1.
        let saved = to_xml(&loaded.edit, OPERATIONS, TOOLS, BUILD);
        assert!(saved.contains(r#"apertrust:version="1""#));
        assert_eq!(
            from_xml(&saved, OPERATIONS, TOOLS, &[]).unwrap().edit,
            loaded.edit
        );
    }

    #[test]
    fn an_older_tool_version_is_migrated_and_an_unknown_one_reported() {
        let older = version_1(
            r#"apertrust:tool="look" apertrust:toolVersion="1" apertrust:kept="strength" c:amount="0.25""#,
        );
        let loaded = from_xml(&older, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.edit.tools["look"].number("strength"), Some(0.25));
        assert_eq!(loaded.newer, None);
        let newer = older.replace(r#"toolVersion="1""#, r#"toolVersion="3""#);
        let loaded = from_xml(&newer, OPERATIONS, TOOLS, &[]).unwrap();
        // Read by name: amount is no control of version 2.
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        assert_eq!(
            loaded.newer,
            Some(Newer::ToolVersion {
                tool: "look".to_owned(),
                version: "3".to_owned(),
                has: 2
            })
        );
        // A version that is no whole number is none this build knows, and is kept as
        // written.
        let unreadable = older.replace(r#"toolVersion="1""#, r#"toolVersion="2.0""#);
        let loaded = from_xml(&unreadable, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(
            loaded.newer,
            Some(Newer::ToolVersion {
                tool: "look".to_owned(),
                version: "2.0".to_owned(),
                has: 2
            })
        );
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        let unknown = older.replace(r#"tool="look""#, r#"tool="lens""#);
        let loaded = from_xml(&unknown, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.edit.is_empty());
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        assert_eq!(loaded.newer, Some(Newer::Tool("lens".to_owned())));
    }

    /// A tool Apertrust has retired, as the Tone curve's `tone_curve` once RGB curve
    /// replaces it, was written by an older build: left out with a warning, never newer.
    #[test]
    fn a_retired_tool_is_left_out_with_a_warning_and_is_not_newer() {
        let xml = version_1(r#"apertrust:tool="lens" apertrust:toolVersion="4" c:amount="1""#)
            .replace(
                "</rdf:Seq></apertrust:tools>",
                r#"<rdf:li><rdf:Description apertrust:tool="look" apertrust:toolVersion="2" c:strength="0.5"/></rdf:li></rdf:Seq></apertrust:tools>"#,
            );
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &["lens"]).unwrap();
        assert_eq!(loaded.newer, None);
        assert!(
            matches!(&loaded.warnings[..], [w] if w.contains("lens is retired")),
            "{:?}",
            loaded.warnings
        );
        assert_eq!(loaded.edit.tools.len(), 1);
        assert_eq!(loaded.edit.tools["look"].number("strength"), Some(0.5));
        // A tool the build has wins over a retired id it took again.
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &["look", "lens"]).unwrap();
        assert_eq!(loaded.edit.tools["look"].number("strength"), Some(0.5));
    }

    /// A preset's or a style's tool entry (decision 106) is read as an edit's: an older
    /// version migrated and its numbers clamped; a newer version, a number out of range at
    /// this version, a tool this build does not have, a retired one and an operation's entry
    /// parked, each saying why.
    #[test]
    fn a_tool_entry_becomes_its_values_migrated_or_is_parked() {
        let entry = |tool: &str, version: &str, controls: &[(&str, &str)]| Entry::Tool {
            tool: tool.to_owned(),
            version: Some(version.to_owned()),
            kept: vec!["strength".to_owned()],
            auto: Vec::new(),
            enabled: None,
            controls: (controls.iter())
                .map(|(id, text)| ((*id).to_owned(), (*text).to_owned()))
                .collect(),
        };
        // Look's version 1 called strength amount; 1.5 is past its range's top.
        let older = entry("look", "1", &[("amount", "1.5"), ("style", "hard")]);
        let (tool, values) = tool_values(&older, TOOLS, &[]).unwrap();
        let mut migrated = ToolValues::new();
        migrated.set("strength", ControlValue::Number(1.0));
        migrated.set("style", ControlValue::Choice(1));
        migrated.set_mark("strength", Some(Mark::Kept));
        assert_eq!((tool.as_str(), values), ("look", migrated));
        let newer = entry("look", "3", &[("strength", "0.5")]);
        assert_eq!(
            tool_values(&newer, TOOLS, &[]),
            Err(Parked::NewerTool {
                version: "3".to_owned()
            })
        );
        // A number out of range at this version is a newer build's, as the edit's reading
        // makes it view-only: parked, not clamped.
        let out_of_range = entry("look", "2", &[("strength", "1.5")]);
        assert_eq!(
            tool_values(&out_of_range, TOOLS, &[]),
            Err(Parked::NewerTool {
                version: "2".to_owned()
            })
        );
        // A control this version lacks, at this version: a newer build's too.
        let unknown_control = entry("look", "2", &[("grain", "0.5")]);
        assert_eq!(
            tool_values(&unknown_control, TOOLS, &[]),
            Err(Parked::NewerTool {
                version: "2".to_owned()
            })
        );
        let lens = entry("lens", "1", &[("amount", "1")]);
        assert_eq!(tool_values(&lens, TOOLS, &[]), Err(Parked::UnknownTool));
        assert_eq!(tool_values(&lens, TOOLS, &["lens"]), Err(Parked::Retired));
        let operation = Entry::Operation {
            operation: "fake".to_owned(),
            schema: Some(2),
            params: vec![("amount".to_owned(), "1".to_owned())],
        };
        assert_eq!(tool_values(&operation, TOOLS, &[]), Err(Parked::NotATool));
    }

    /// An edit Exposure's version 1 saved, with the Contrast and Pivot it once had: its
    /// Exposure, in exact stops, is left out with a warning, its mark with it, and so are
    /// Contrast and Pivot, a warning each, and the rest reads. Colour balance RGB's
    /// Contrast is not set from them (decision 2: no released edit holds them).
    #[test]
    fn exposure_s_version_1_exposure_contrast_and_pivot_are_left_out_and_the_rest_reads() {
        let (operations, tools) = (apertrust_operations::OPERATIONS, apertrust_tools::TOOLS);
        let xml = version_1(
            r#"apertrust:tool="exposure" apertrust:toolVersion="1" apertrust:kept="exposure contrast black_level" c:exposure="0.5" c:contrast="12" c:pivot="25" c:black_level="0.01""#,
        );
        let loaded = from_xml(&xml, operations, tools, &[]).unwrap();
        assert_eq!(loaded.warnings.len(), 4, "{:?}", loaded.warnings);
        let exposure = &loaded.edit.tools["exposure"];
        assert_eq!(exposure.get("exposure"), None);
        assert_eq!(exposure.mark("exposure"), None);
        assert_eq!(exposure.number("black_level"), Some(0.01));
        assert_eq!(exposure.mark("black_level"), Some(Mark::Kept));
        assert_eq!(exposure.get("contrast"), None);
        assert_eq!(loaded.edit.tools.len(), 1);
    }

    #[test]
    fn an_unknown_operation_or_schema_version_is_reported() {
        let other = version_0("").replace(
            r#"apertrust:operation="fake""#,
            r#"apertrust:operation="lens""#,
        );
        let loaded = from_xml(&other, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        let older = version_0(r#"p:amount="1""#)
            .replace(r#"apertrust:schema="2""#, r#"apertrust:schema="1""#);
        let loaded = from_xml(&older, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(
            loaded.edit.params["fake"].get("amount"),
            Some(Value::Float(1.0))
        );
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
    }

    #[test]
    fn unsupported_current_tool_values_and_marks_are_view_only() {
        for controls in [
            r#"c:future="1""#,
            r#"c:strength="never""#,
            r#"c:strength="1.5""#,
            r#"apertrust:kept="future""#,
        ] {
            let xml = version_1(&format!(
                r#"apertrust:tool="look" apertrust:toolVersion="2" {controls}"#
            ));
            let read = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
            assert!(
                matches!(read.newer, Some(Newer::Control { .. })),
                "{controls}: {:?}",
                read.newer
            );
            assert!(read.view_only().is_some());
        }
    }

    #[test]
    fn unsupported_operation_schemas_and_parameters_are_view_only() {
        let newer = version_0(r#"p:amount="1""#)
            .replace(r#"apertrust:schema="2""#, r#"apertrust:schema="3""#);
        let read = from_xml(&newer, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(matches!(read.newer, Some(Newer::OperationSchema { .. })));
        assert!(read.view_only().is_some());
        let optional = newer.replace(
            r#"apertrust:operation="fake""#,
            r#"apertrust:operation="optional""#,
        );
        let read = from_xml(&optional, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(matches!(read.newer, Some(Newer::OperationSchema { .. })));
        assert!(read.view_only().is_some());
        let unreadable = version_0(r#"p:amount="1""#)
            .replace(r#"apertrust:schema="2""#, r#"apertrust:schema="2.0""#);
        let read = from_xml(&unreadable, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(
            read.view_only().is_some(),
            "text-layer problems already protect unreadable schemas"
        );
        for params in [r#"p:future="1""#, r#"p:amount="never""#, r#"p:amount="9""#] {
            let read = from_xml(&version_0(params), OPERATIONS, TOOLS, &[]).unwrap();
            assert!(
                matches!(read.newer, Some(Newer::Parameter { .. })),
                "{params}: {:?}",
                read.newer
            );
            assert!(read.view_only().is_some());
            let optional = version_0(params).replace(
                r#"apertrust:operation="fake""#,
                r#"apertrust:operation="optional""#,
            );
            let read = from_xml(&optional, OPERATIONS, TOOLS, &[]).unwrap();
            assert!(matches!(read.newer, Some(Newer::Parameter { .. })));
            assert!(read.view_only().is_some());
        }
    }

    /// The file round trip through the text layer, which `apertrust_library::sidecar` tests alone.
    #[test]
    fn an_edit_is_written_to_a_file_and_read_back() {
        let directory =
            std::env::temp_dir().join(format!("apertrust-sidecar-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = path_for(&directory.join("IMG.ARW"));
        write(&path, &edited(), OPERATIONS, TOOLS, BUILD).unwrap();
        let loaded = read(&path, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.edit, edited());
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        // A foreign or unreadable file is refused as the text layer says.
        std::fs::write(&path, "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>").unwrap();
        assert!(matches!(
            read(&path, OPERATIONS, TOOLS, &[]),
            Err(SidecarError::NotAnEdit)
        ));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// The fixture `apertrust_library::sidecar` holds byte for byte reads with no warning and the
    /// edit writes back as the same bytes.
    #[test]
    fn the_version_1_fixture_reads_with_no_warning_and_writes_back_byte_for_byte() {
        let fixture = include_str!("../../library/tests/fixtures/version-1.apxmp");
        let loaded = from_xml(fixture, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.edit, edited());
        assert_eq!(loaded.newer, None);
        assert_eq!(to_xml(&loaded.edit, OPERATIONS, TOOLS, BUILD), fixture);
    }

    /// Grain, a switched tool (decision 32), with the fake's tools.
    const WITH_GRAIN: &[&dyn ProcessingTool] = &[&Look, &apertrust_tools::processing::grain::Grain];

    /// A switched tool on writes `enabled`, with only its values off darktable's
    /// defaults, none at them; one off, only its marks, and nothing at all untouched.
    #[test]
    fn a_switched_tool_on_writes_enabled_and_one_off_no_values() {
        use apertrust_tools::processing::grain::Grain;
        let image = apertrust_tools::testing::image();
        let mut edit = Edit::default();
        edit.set_control(&Grain, "strength", ControlValue::Number(25.0), &image)
            .unwrap();
        edit.reset_control(&Grain, "strength").unwrap();
        let xml = to_xml(&edit, OPERATIONS, WITH_GRAIN, BUILD);
        for written in [
            r#"apertrust:tool="grain""#,
            r#"apertrust:toolVersion="2""#,
            r#"apertrust:enabled="true"/>"#,
        ] {
            assert!(xml.contains(written), "{written} in {xml}");
        }
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.edit, edit);
        assert!(loaded.edit.is_on(&Grain));

        let mut off = Edit::default();
        off.keep(&Grain, "scale", true).unwrap();
        let xml = to_xml(&off, OPERATIONS, WITH_GRAIN, BUILD);
        assert!(!xml.contains("apertrust:enabled"), "{xml}");
        assert!(!xml.contains("control:"), "{xml}");
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert_eq!(loaded.edit, off);
        assert!(!loaded.edit.is_on(&Grain));
        off.reset_tool(&Grain);
        let xml = to_xml(&off, OPERATIONS, WITH_GRAIN, BUILD);
        assert!(!xml.contains("grain"), "{xml}");
    }

    /// A version 1 entry of a tool that has since become switched migrates on where it
    /// rendered, with its values, and off, its values dropped, where it did not; it reads
    /// with no warning, and writes back as version 2.
    #[test]
    fn a_version_1_entry_of_a_switched_tool_reads_on_where_it_rendered() {
        use apertrust_tools::processing::grain::Grain;
        let xml = version_1(
            r#"apertrust:tool="grain" apertrust:toolVersion="1" apertrust:kept="strength" c:strength="37.3" c:scale="800""#,
        );
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert!(loaded.edit.is_on(&Grain));
        let values = loaded.edit.tool("grain").unwrap();
        assert_eq!(values.number("strength"), Some(37.3));
        assert_eq!(values.number("scale"), Some(800.0));
        let written = to_xml(&loaded.edit, OPERATIONS, WITH_GRAIN, BUILD);
        assert!(
            written.contains(r#"apertrust:toolVersion="2""#),
            "{written}"
        );
        assert!(written.contains(r#"apertrust:enabled="true""#), "{written}");

        let xml = version_1(r#"apertrust:tool="grain" apertrust:toolVersion="1" c:scale="3200""#);
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert!(loaded.edit.is_empty());
    }

    /// A switched tool off that holds a value off its defaults, which no build writes,
    /// reads as on with a warning; `enabled` on an always-on tool is a newer build's, so
    /// the photo opens for viewing only.
    #[test]
    fn enabled_is_repaired_or_read_as_a_newer_build_s() {
        use apertrust_tools::processing::grain::Grain;
        let xml = version_1(r#"apertrust:tool="grain" apertrust:toolVersion="2" c:strength="40""#);
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert!(loaded.edit.is_on(&Grain));
        assert_eq!(
            loaded.warnings,
            ["grain is off but holds values; read as on"]
        );
        assert_eq!(loaded.newer, None);

        let xml = version_1(
            r#"apertrust:tool="look" apertrust:toolVersion="2" apertrust:enabled="true" c:strength="0.5""#,
        );
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert_eq!(loaded.newer, Some(Newer::Enabled("look".to_owned())));
        assert!(loaded.view_only().is_some());
        assert!(!loaded.edit.tool("look").unwrap().enabled());
    }

    /// A switched tool turned off holding values writes `enabled="false"` with them, and
    /// reads back off with them, no warning (decision 115); the same tool off holding values
    /// only at its defaults writes no `enabled`, as before, and reads back so. `false` on an
    /// always-on tool is a newer build's.
    #[test]
    fn a_switched_tool_off_with_values_writes_enabled_false_and_reads_back() {
        use apertrust_tools::processing::grain::Grain;
        let image = apertrust_tools::testing::image();
        let mut edit = Edit::default();
        edit.set_control(&Grain, "strength", ControlValue::Number(40.0), &image)
            .unwrap();
        edit.enable(&Grain, false).unwrap();
        let xml = to_xml(&edit, OPERATIONS, WITH_GRAIN, BUILD);
        for written in [r#"apertrust:enabled="false""#, r#"control:strength="40""#] {
            assert!(xml.contains(written), "{written} in {xml}");
        }
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.newer, None);
        assert_eq!(loaded.edit, edit);
        assert!(!loaded.edit.is_on(&Grain));
        assert_eq!(to_xml(&loaded.edit, OPERATIONS, WITH_GRAIN, BUILD), xml);

        let mut at_defaults = Edit::default();
        at_defaults
            .set_control(&Grain, "strength", ControlValue::Number(25.0), &image)
            .unwrap();
        at_defaults.enable(&Grain, false).unwrap();
        let xml = to_xml(&at_defaults, OPERATIONS, WITH_GRAIN, BUILD);
        assert!(!xml.contains("apertrust:enabled"), "{xml}");
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.edit, at_defaults);

        let xml = version_1(
            r#"apertrust:tool="look" apertrust:toolVersion="2" apertrust:enabled="false" c:strength="0.5""#,
        );
        let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
        assert_eq!(loaded.newer, Some(Newer::Enabled("look".to_owned())));
    }

    /// Exposure, a tool on by default (decision 115), with the fake's tools.
    const WITH_EXPOSURE: &[&dyn ProcessingTool] =
        &[&Look, &apertrust_tools::processing::exposure::Exposure];

    /// A tool on by default turned off writes `enabled="false"`, at its defaults or holding
    /// values, and reads back off with them, no warning; on, it writes no `enabled`, and an
    /// entry without it, or with `true`, reads as on (decision 115).
    #[test]
    fn a_tool_on_by_default_off_writes_enabled_false_and_one_without_it_reads_on() {
        use apertrust_tools::processing::exposure::Exposure;
        let image = apertrust_tools::testing::image();
        let mut at_defaults = Edit::default();
        at_defaults.enable(&Exposure, false).unwrap();
        let mut held = Edit::default();
        held.set_control(&Exposure, "exposure", ControlValue::Number(1.5), &image)
            .unwrap();
        held.enable(&Exposure, false).unwrap();
        for edit in [at_defaults, held] {
            let xml = to_xml(&edit, OPERATIONS, WITH_EXPOSURE, BUILD);
            assert!(xml.contains(r#"apertrust:enabled="false""#), "{xml}");
            let loaded = from_xml(&xml, OPERATIONS, WITH_EXPOSURE, &[]).unwrap();
            assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
            assert_eq!(loaded.newer, None);
            assert_eq!(loaded.edit, edit);
            assert!(!loaded.edit.is_on(&Exposure));
            assert_eq!(to_xml(&loaded.edit, OPERATIONS, WITH_EXPOSURE, BUILD), xml);
        }

        let mut on = Edit::default();
        on.set_control(&Exposure, "exposure", ControlValue::Number(1.5), &image)
            .unwrap();
        let xml = to_xml(&on, OPERATIONS, WITH_EXPOSURE, BUILD);
        assert!(!xml.contains("apertrust:enabled"), "{xml}");
        for enabled in ["", r#" apertrust:enabled="true""#] {
            let xml = version_1(&format!(
                r#"apertrust:tool="exposure" apertrust:toolVersion="{}"{enabled} c:exposure="1.5""#,
                Exposure.definition().version
            ));
            let loaded = from_xml(&xml, OPERATIONS, WITH_EXPOSURE, &[]).unwrap();
            assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
            assert_eq!(loaded.newer, None);
            assert!(loaded.edit.is_on(&Exposure), "{enabled}");
            let values = loaded.edit.tool("exposure").unwrap();
            assert_eq!(values.number("exposure"), Some(1.5));
        }
    }

    /// `enabled` holding anything but `true` or `false` is a newer build's, which a save
    /// would lose: the photo opens for viewing only, the tool read as if it had none.
    #[test]
    fn enabled_other_than_true_or_false_is_a_newer_build_s() {
        use apertrust_tools::processing::grain::Grain;
        for text in ["off", "1"] {
            let xml = version_1(&format!(
                r#"apertrust:tool="grain" apertrust:toolVersion="2" apertrust:enabled="{text}""#
            ));
            let loaded = from_xml(&xml, OPERATIONS, WITH_GRAIN, &[]).unwrap();
            assert_eq!(
                loaded.newer,
                Some(Newer::Enabled("grain".to_owned())),
                "{text}"
            );
            assert!(loaded.view_only().is_some(), "{text}");
            assert!(!loaded.edit.is_on(&Grain), "{text}");
            assert_eq!(loaded.warnings.len(), 1, "{text}: {:?}", loaded.warnings);
        }
    }

    // -- Version 2: the log -------------------------------------------------------------------

    /// A clock of the machine `machine`, 8 hex digits, at `when`, with `counter`.
    fn clock(when: u64, counter: u32, machine: &str) -> Clock {
        Clock {
            when,
            counter,
            machine: machine.parse().unwrap(),
        }
    }

    /// 2026-03-14T14:02:11.120Z.
    const PI_DAY: u64 = 1_773_496_931_120;

    /// Look's values in `edit`.
    fn look(edit: &Edit) -> history::Entry {
        history::Entry::Tool {
            tool: "look".to_owned(),
            values: edit.tools["look"].clone(),
        }
    }

    /// A log of five steps, the end on the fourth: the person's Look; an assistant's batch
    /// of the fake's parameters and Look, in words; a style's Look, a message with an
    /// argument; and a Reset after the end. Each step's clock has a counter of its own, the
    /// vector's another.
    fn logged() -> (Log, Vec<Clock>) {
        let edit = edited();
        let mut softer = edit.clone();
        (softer.set_control(
            &Look,
            "strength",
            ControlValue::Number(0.75),
            &apertrust_tools::testing::image(),
        ))
        .unwrap();
        let step = |id: u64, counter: u32, change| Step {
            id: StepId(0xa0 + id),
            clock: clock(PI_DAY + id * 1_000, counter, "5e1f22c9"),
            source: StepSource::You,
            note: None,
            batch: None,
            change,
            styles: None,
        };
        let words = Some(Note::Text("warmer".to_owned()));
        let batch = Some(BatchId(0x0f1e_2d3c_4b5a_6978));
        let fake = history::Entry::Operation {
            operation: "fake".to_owned(),
            params: edit.params["fake"].clone(),
        };
        let steps = vec![
            step(1, 7, Change::Entry(look(&edit))),
            Step {
                source: StepSource::Assistant,
                note: words.clone(),
                batch,
                ..step(2, 2, Change::Entry(fake))
            },
            Step {
                source: StepSource::Assistant,
                note: words,
                batch,
                ..step(3, 3, Change::Entry(look(&softer)))
            },
            Step {
                source: StepSource::Style,
                note: Some(Note::Message {
                    id: "history-style".to_owned(),
                    args: vec![("style".to_owned(), "Film".to_owned())],
                }),
                ..step(4, 4, Change::Entry(look(&edit)))
            },
            Step {
                note: Some(Note::reset()),
                ..step(
                    5,
                    5,
                    Change::Reset(vec![
                        history::Entry::Tool {
                            tool: "look".to_owned(),
                            values: ToolValues::new(),
                        },
                        history::Entry::Operation {
                            operation: "fake".to_owned(),
                            params: ParamValues::new(),
                        },
                    ]),
                )
            },
        ];
        let clocks = vec![clock(PI_DAY + 9_000, 9, "5e1f22c9")];
        (Log::from_steps(steps, 4), clocks)
    }

    /// The file of [`logged`]'s log, with the photo's name.
    fn logged_xml() -> String {
        let (log, clocks) = logged();
        let mut file = Edits::new("");
        file.photo = Some("IMG.ARW".to_owned());
        log_xml(&file, &log, &clocks, (OPERATIONS, TOOLS), BUILD)
    }

    /// The styles applied a log holds (decision 106) read back as they were, a list-only
    /// step's as no tool's, not as an empty Reset; and a list-only step whose one entry is a
    /// retired tool's, left out as it is read, stays as no tool's, holding its list.
    #[test]
    fn the_styles_applied_read_back_and_a_list_only_step_is_no_reset() {
        let (mut log, clocks) = logged();
        let style = AppliedStyle {
            name: "Warm".to_owned(),
            file: "Warm.apstyle".to_owned(),
            tools: vec![StyleTool {
                tool: "look".to_owned(),
                before: ToolValues::new(),
                after: edited().tools["look"].clone(),
            }],
        };
        log.hold_styles(vec![style.clone()]);
        let at = clock(PI_DAY + 9_000, 0, "5e1f22c9");
        let note = Some(Note::clear_style("Warm"));
        log.add_change(vec![Change::None], StepSource::Style, note, None, at);
        log.hold_styles(Vec::new());
        let mut clocks = clocks;
        history::advance(&mut clocks, at);
        let xml = log_xml(&Edits::new(""), &log, &clocks, (OPERATIONS, TOOLS), BUILD);
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.view_only().is_none(), "{:?}", loaded.problems);
        assert_eq!(loaded.log, log);
        assert!(loaded.log.styles().is_empty());
        assert_eq!(loaded.log.styles_at(loaded.log.end() - 1), [style]);
        // The list-only step's entries, the last step's, hold a retired tool's.
        let entries = xml.rfind("<apertrust:entries>").unwrap();
        let empty = entries + xml[entries..].find("<rdf:Seq/>").unwrap();
        let retired = format!(
            r#"{}<rdf:Seq><rdf:li><rdf:Description apertrust:tool="lens"/></rdf:li></rdf:Seq>{}"#,
            &xml[..empty],
            &xml[empty + "<rdf:Seq/>".len()..]
        );
        let loaded = from_xml(&retired, OPERATIONS, TOOLS, &["lens"]).unwrap();
        assert!(loaded.view_only().is_none(), "{:?}", loaded.problems);
        assert_eq!(loaded.log, log);
    }

    /// A log written as version 2 reads back as it was, its steps, their ids, clocks,
    /// sources, notes, batch and entries, the end and the clock vector, and writes back as
    /// the same bytes; the edit is its fold up to the end.
    #[test]
    fn a_log_is_written_as_version_2_and_reads_back_exactly() {
        let (log, clocks) = logged();
        let xml = logged_xml();
        for written in [
            r#"apertrust:version="2""#,
            r#"apertrust:photo="IMG.ARW""#,
            r#"apertrust:id="00000000""#,
            r#"apertrust:end="00000000000000a4""#,
            r#"apertrust:source="assistant""#,
            r#"apertrust:batch="0f1e2d3c4b5a6978""#,
            r#"apertrust:noteMessage="history-reset""#,
            r#"arg:style="Film""#,
            r#"control:strength="0.75""#,
            r#"param:mode="hard""#,
        ] {
            assert!(xml.contains(written), "{written} in {xml}");
        }
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        assert_eq!(loaded.view_only(), None);
        assert_eq!(loaded.version, COPIES_VERSION);
        assert_eq!(loaded.build.as_deref(), Some(BUILD));
        assert_eq!(loaded.log, log);
        assert_eq!(loaded.clocks(), clocks);
        assert_eq!(loaded.edit, edited());
        assert_eq!(loaded.edit, log.fold());
        let again = log_xml(
            &loaded.file,
            &loaded.log,
            loaded.clocks(),
            (OPERATIONS, TOOLS),
            BUILD,
        );
        assert_eq!(again, xml);
        // At Original, the end empty.
        let mut original = log.clone();
        original.set_end(0);
        let xml = log_xml(&Edits::new(""), &original, &[], (OPERATIONS, TOOLS), BUILD);
        assert!(xml.contains(r#"apertrust:end="""#), "{xml}");
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!((loaded.log.end(), loaded.edit.is_empty()), (0, true));
    }

    /// A copy the file holds beside the first, and what other tools wrote beside the edit,
    /// as ExifTool's `xmp:Rating`, are written back as they were read: a save never drops
    /// what the file holds.
    #[test]
    fn another_virtual_copy_and_other_tools_properties_are_kept_as_read() {
        use apertrust_library::xmp::{Name, Property};
        let mut file = Edits::parse(&logged_xml(), 0).unwrap();
        let mut other = file.copies[0].clone();
        other.id = "7c0e9a14".to_owned();
        other.number = "1".to_owned();
        other.name = "Warm".to_owned();
        file.copies.push(other.clone());
        let rating = Name::new("xmp", "http://ns.adobe.com/xap/1.0/", "Rating");
        file.other.push(Property::simple(rating, "3"));
        let xml = file.to_xml();
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        let (mut log, clocks) = logged();
        log.set_end(1);
        let written = log_xml(&loaded.file, &log, &clocks, (OPERATIONS, TOOLS), BUILD);
        let read = Edits::parse(&written, 0).unwrap();
        assert_eq!(read.copies.len(), 2);
        assert_eq!(read.copies[0].end, "00000000000000a1");
        assert_eq!(read.copies[1], other);
        assert_eq!(read.other, file.other);
        assert!(read.problems.is_empty(), "{:?}", read.problems);
    }

    /// A newer file version is read as this version lays it out, for viewing only.
    #[test]
    fn a_newer_file_version_reads_as_this_one_and_is_newer() {
        let xml = logged_xml().replace(r#"apertrust:version="2""#, r#"apertrust:version="3""#);
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.version, 3);
        assert_eq!(loaded.edit, edited());
        assert_eq!(loaded.newer, Some(Newer::Version(3)));
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        let view_only = loaded.view_only().expect("viewing only");
        assert_eq!(view_only.build.as_deref(), Some(BUILD));
        assert_eq!(
            view_only.to_string(),
            format!(
                "the edit Apertrust {BUILD} wrote is version 3, newer than this build's 2: open for viewing only"
            )
        );
    }

    /// What each [`Problem`] is, by name: a new kind of problem fails to compile here, so it
    /// is added to [`every_problem_opens_the_edit_for_viewing_only`].
    pub(crate) fn kind(problem: &Problem) -> &'static str {
        match problem {
            Problem::StepClock { .. } => "step clock",
            Problem::VectorClock { .. } => "vector clock",
            Problem::TwoNotes { .. } => "two notes",
            Problem::ArgumentsWithoutMessage { .. } => "arguments without a message",
            Problem::NoteArguments { .. } => "note arguments",
            Problem::UnreadableNote { .. } => "unreadable note",
            Problem::StepId { .. } => "step id",
            Problem::Batch { .. } => "batch",
            Problem::Source { .. } => "source",
            Problem::End { .. } => "end",
            Problem::UnknownField { .. } => "unknown field",
            Problem::DuplicateStep { .. } => "duplicate step",
            Problem::ClockPastVector { .. } => "clock past vector",
            Problem::AppliedStyle { .. } => "applied style",
            Problem::Field { .. } => "field",
        }
    }

    /// [`logged_xml`] with each kind of [`Problem`], by its [`kind`].
    fn damaged() -> Vec<(&'static str, String)> {
        let xml = logged_xml();
        let replaced = |from: &str, to: &str| {
            let damaged = xml.replacen(from, to, 1);
            assert_ne!(damaged, xml, "{from}");
            damaged
        };
        // Step a2's note in words as a text with a language, an element of its own.
        let words = r#" apertrust:note="warmer""#;
        let without = xml.replacen(words, "", 1);
        let at = without.find(r#"apertrust:id="00000000000000a2""#).unwrap();
        let entries = at + without[at..].find("<apertrust:").unwrap();
        let qualified = format!(
            r#"{}<apertrust:note xml:lang="en">warmer</apertrust:note>{}"#,
            &without[..entries],
            &without[entries..]
        );
        let message = r#"apertrust:noteMessage="history-style""#;
        vec![
            (
                "step clock",
                replaced(r#"apertrust:counter="7""#, r#"apertrust:counter="x""#),
            ),
            (
                "vector clock",
                replaced(r#"apertrust:counter="9""#, r#"apertrust:counter="x""#),
            ),
            (
                "two notes",
                replaced(message, &format!(r#"apertrust:note="Words" {message}"#)),
            ),
            ("arguments without a message", replaced(message, "")),
            ("note arguments", replaced("arg:style=", "param:style=")),
            ("unreadable note", qualified),
            (
                "step id",
                replaced(
                    r#"apertrust:id="00000000000000a1""#,
                    r#"apertrust:id="00000000000000A1""#,
                ),
            ),
            (
                "batch",
                replaced(
                    r#"apertrust:batch="0f1e2d3c4b5a6978""#,
                    r#"apertrust:batch="0f1e""#,
                ),
            ),
            (
                "source",
                replaced(r#"apertrust:source="style""#, r#"apertrust:source="robot""#),
            ),
            (
                "end",
                replaced(
                    r#"apertrust:end="00000000000000a4""#,
                    r#"apertrust:end="00000000000000ff""#,
                ),
            ),
            (
                "unknown field",
                replaced(
                    r#"apertrust:id="00000000000000a1""#,
                    r#"apertrust:id="00000000000000a1" apertrust:rating="2""#,
                ),
            ),
            (
                "duplicate step",
                replaced(
                    r#"apertrust:id="00000000000000a2""#,
                    r#"apertrust:id="00000000000000a1""#,
                ),
            ),
            (
                "clock past vector",
                replaced(
                    r#"apertrust:when="2026-03-14T14:02:20.120Z""#,
                    r#"apertrust:when="2026-03-14T14:00:00.000Z""#,
                ),
            ),
            (
                "applied style",
                replaced(
                    "</apertrust:entries>",
                    "</apertrust:entries><apertrust:styles><rdf:Seq><rdf:li>Warm</rdf:li>\
                     </rdf:Seq></apertrust:styles>",
                ),
            ),
            (
                "field",
                replaced(
                    "<apertrust:history>",
                    "<apertrust:fields><rdf:Bag><rdf:li><rdf:Description \
                     apertrust:field=\"dc:title\"/></rdf:li></rdf:Bag></apertrust:fields>\
                     <apertrust:history>",
                ),
            ),
        ]
    }

    /// Every [`Problem`] the text layer tells opens the edit for viewing only, its reason
    /// that problem, not a newer build's; the rest of the log reads.
    #[test]
    fn every_problem_opens_the_edit_for_viewing_only() {
        let cases = damaged();
        assert_eq!(cases.len(), 15, "one case of each kind of problem");
        for (name, xml) in cases {
            let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
            assert_eq!(loaded.newer, None, "{name}");
            let view_only = loaded.view_only().unwrap_or_else(|| panic!("{name}"));
            let Reason::Unreadable(problem) = &view_only.reason else {
                panic!("{name}: {view_only:?}");
            };
            assert_eq!(kind(problem), name, "{name}: {problem}");
            // A field a save would drop is history this build cannot keep, the rest history
            // it cannot read.
            let said = if name == "unknown field" {
                "cannot keep"
            } else {
                "cannot read"
            };
            assert!(view_only.to_string().contains(said), "{name}");
            assert_eq!(loaded.log.steps().len(), 5, "{name}");
        }
    }

    /// A file that names its tools as nightly builds did before decision 4's rename,
    /// `apertrust:module` and `apertrust:moduleVersion` in version 2 or `apertrust:modules` in
    /// version 1, is read as any field this build does not write: for viewing only, its
    /// history one this build cannot keep, never read under the old names.
    #[test]
    fn a_file_with_the_old_names_opens_for_viewing_only() {
        let old = |xml: String| {
            let old = xml
                .replace("apertrust:tool=", "apertrust:module=")
                .replace("apertrust:toolVersion=", "apertrust:moduleVersion=")
                .replace("apertrust:tools>", "apertrust:modules>");
            assert_ne!(old, xml);
            old
        };
        let version_2 = old(logged_xml());
        let version_1 = old(version_1(
            r#"apertrust:tool="look" apertrust:toolVersion="2" c:strength="0.5""#,
        ));
        for (xml, place, field) in [
            (
                version_2,
                "step 00000000000000a1 of copy 00000000",
                "an item that is no entry",
            ),
            (version_1, "the file", "apertrust:modules"),
        ] {
            let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
            assert_eq!(loaded.newer, None, "{field}");
            let unknown = Problem::UnknownField {
                place: place.to_owned(),
                field: field.to_owned(),
            };
            assert_eq!(loaded.problems.first(), Some(&unknown), "{field}");
            let view_only = loaded.view_only().expect("viewing only");
            assert_eq!(view_only.reason, Reason::Unreadable(unknown), "{field}");
            assert!(view_only.to_string().contains("cannot keep"), "{field}");
        }
    }

    /// Every entry of every step follows decision 48: a newer tool version in an old step
    /// makes the edit view-only, an older one is migrated entry by entry, and a step whose
    /// only entry this build leaves out goes with its place in the end.
    #[test]
    fn every_entry_of_every_step_is_read_as_version_1_s() {
        let xml = logged_xml();
        let first = r#"apertrust:toolVersion="2""#;
        let newer = xml.replacen(first, r#"apertrust:toolVersion="3""#, 1);
        let loaded = from_xml(&newer, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(
            matches!(&loaded.newer, Some(Newer::ToolVersion { version, .. }) if version == "3"),
            "{:?}",
            loaded.newer
        );
        assert!(loaded.view_only().is_some());
        // Look's version 1 called strength amount: the first step's entry migrates.
        let older = xml
            .replacen(first, r#"apertrust:toolVersion="1""#, 1)
            .replacen("control:strength=", "control:amount=", 1);
        let loaded = from_xml(&older, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.view_only(), None);
        assert_eq!(loaded.log, logged().0);
        // An unknown operation remains named in the history for viewing only; its
        // parameters are not applied and no normal save may drop the stored data.
        let unknown = xml.replacen(
            r#"apertrust:operation="fake""#,
            r#"apertrust:operation="lens""#,
            1,
        );
        let loaded = from_xml(&unknown, OPERATIONS, TOOLS, &[]).unwrap();
        assert!(loaded.view_only().is_some());
        assert_eq!(loaded.newer, Some(Newer::Operation("lens".to_owned())));
        assert_eq!(loaded.warnings, ["no operation lens; left out"]);
        let ids: Vec<u64> = loaded.log.steps().iter().map(|step| step.id.0).collect();
        assert_eq!(ids, [0xa1, 0xa2, 0xa3, 0xa4, 0xa5]);
        assert_eq!(loaded.log.end(), 4);
    }

    /// A version 1 file reads as a step of each entry and is written as version 2, which
    /// reads back as the same log.
    #[test]
    fn a_version_1_file_is_written_back_as_version_2() {
        let xml = to_xml(&edited(), OPERATIONS, TOOLS, BUILD);
        let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.log.steps().len(), 2);
        let written = log_xml(
            &loaded.file,
            &loaded.log,
            loaded.clocks(),
            (OPERATIONS, TOOLS),
            BUILD,
        );
        assert!(written.contains(r#"apertrust:version="2""#), "{written}");
        let again = from_xml(&written, OPERATIONS, TOOLS, &[]).unwrap();
        assert_eq!(again.log, loaded.log);
        assert_eq!(again.edit, edited());
        assert_eq!(again.clocks(), loaded.clocks());
    }

    /// The environment variable that makes [`a_write_cut_off_midway_never_loses_the_previous_file`]
    /// the writer, killed midway, rather than the test.
    const CRASH_WRITER: &str = "APERTRUST_SIDECAR_CRASH_WRITER";

    /// Two logs of `steps` steps, Look's strength at a different value in each, and the
    /// edit each folds to.
    fn two_logs(steps: usize) -> [(String, Edit); 2] {
        [0.25, 0.75].map(|last| {
            let image = apertrust_tools::testing::image();
            let mut log = Log::default();
            let mut edit = Edit::default();
            for step in 0..steps {
                let before = edit.clone();
                let value = if step + 1 == steps {
                    last
                } else {
                    (step % 100) as f32 / 100.0
                };
                let value = ControlValue::Number(value);
                edit.set_control(&Look, "strength", value, &image).unwrap();
                let changes = Change::between(&before, &edit, &[]);
                let clock = clock(PI_DAY + step as u64, 0, "5e1f22c9");
                log.add_change(changes, StepSource::You, None, None, clock);
            }
            // Ids of their own, so the child's logs are the parent's, byte for byte.
            let steps = (log.steps().iter().enumerate())
                .map(|(at, step)| Step {
                    id: StepId(at as u64 + 1),
                    ..step.clone()
                })
                .collect();
            let log = Log::from_steps(steps, usize::MAX);
            let xml = log_xml(&Edits::new(""), &log, &[], (OPERATIONS, TOOLS), BUILD);
            (xml, edit)
        })
    }

    /// A crash test (`docs/history.md`, Tests): a child process writes two 1,000-step logs
    /// over the sidecar in turn through the safe write and is killed at once, after a
    /// while, many times; after each kill, the sidecar reads whole as one of the two, never
    /// half of one, so a write cut off midway never loses the previous file.
    #[test]
    fn a_write_cut_off_midway_never_loses_the_previous_file() {
        let logs = two_logs(1000);
        // The file beside the sidecar the child makes once it has written a log over it.
        let ready = |path: &Path| path.with_extension("ready");
        if let Some(path) = std::env::var_os(CRASH_WRITER) {
            let path = std::path::PathBuf::from(path);
            // The second log first, as the file holds the first; then each in turn, until
            // it is killed.
            for (turn, (xml, _)) in logs.iter().cycle().skip(1).enumerate() {
                write_xml(&path, xml).unwrap();
                if turn == 0 {
                    std::fs::write(ready(&path), b"").unwrap();
                }
            }
        }
        let folder = std::env::temp_dir().join(format!("apertrust-crash-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = path_for(&folder.join("IMG.ARW"));
        write_xml(&path, &logs[0].0).unwrap();
        let test = "sidecar::tests::a_write_cut_off_midway_never_loses_the_previous_file";
        let mut seen = [false; 2];
        for round in 0..24u64 {
            let _ = std::fs::remove_file(ready(&path));
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([test, "--exact", "--test-threads=1", "--nocapture"])
                .env(CRASH_WRITER, &path)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            // Once it has written, which in a debug build takes the longest, then after a
            // while longer each round, so the kills land at different points of a write.
            let began = std::time::Instant::now();
            while !ready(&path).exists() {
                assert!(began.elapsed() < Duration::from_secs(120), "round {round}");
                std::thread::sleep(Duration::from_millis(1));
            }
            std::thread::sleep(Duration::from_millis(round * 3));
            child.kill().unwrap();
            child.wait().unwrap();
            let xml = std::fs::read_to_string(&path).unwrap();
            let loaded = from_xml(&xml, OPERATIONS, TOOLS, &[])
                .unwrap_or_else(|error| panic!("round {round}: {error}"));
            let which = (logs.iter())
                .position(|(written, _)| *written == xml)
                .unwrap_or_else(|| panic!("round {round}: the file is neither log"));
            assert_eq!(loaded.edit, logs[which].1, "round {round}");
            seen[which] = true;
        }
        assert_eq!(seen, [true, true], "the kills fell on both logs");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The median of `runs` timings of `work`, in milliseconds.
    fn median_ms(runs: usize, mut work: impl FnMut()) -> f64 {
        let mut times: Vec<f64> = (0..runs)
            .map(|_| {
                let start = std::time::Instant::now();
                work();
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[runs / 2]
    }

    /// The 1,000-step measurements (`docs/history.md`, In the sidecar): a log of 1,000
    /// steps of Exposure, each two controls set and kept, read from a file on this machine's
    /// disk and written to it, within 20 ms and 50 ms. A measurement, run on its own:
    /// `cargo test --release -p apertrust-engine a_1000_step_log -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, run on its own in release"]
    fn a_1000_step_log_reads_within_20_ms_and_writes_within_50_ms() {
        use apertrust_tools::processing::exposure::Exposure;
        let (operations, tools) = (apertrust_operations::OPERATIONS, apertrust_tools::TOOLS);
        let image = apertrust_tools::testing::image();
        let mut log = Log::default();
        let mut edit = Edit::default();
        let mut clocks = Vec::new();
        let machine = MachineId::current();
        let mut last = None;
        for step in 0..1000 {
            let before = edit.clone();
            let ev = -2.0 + (step % 400) as f32 * 0.01;
            let black = (step % 50) as f32 * 0.001;
            (edit.set_control(&Exposure, "exposure", ControlValue::Number(ev), &image)).unwrap();
            let black = ControlValue::Number(black);
            (edit.set_control(&Exposure, "black_level", black, &image)).unwrap();
            let changes = Change::between(&before, &edit, &[]);
            let clock = Clock::now(last.as_ref(), machine);
            last = Some(clock);
            log.add_change(changes, StepSource::You, None, None, clock);
            history::advance(&mut clocks, clock);
        }
        let mut file = Edits::new("");
        file.photo = Some("DSCF0001.RAF".to_owned());
        file.fingerprint = Some(apertrust_library::sidecar::fingerprint(1, b"raw", b"raw"));
        let folder = std::env::temp_dir().join(format!("apertrust-1000-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = path_for(&folder.join("DSCF0001.RAF"));
        let xml = log_xml(&file, &log, &clocks, (operations, tools), BUILD);
        let serialise = median_ms(9, || {
            log_xml(&file, &log, &clocks, (operations, tools), BUILD);
        });
        // A write of new bytes each time, as each change makes, through the safe write.
        let mut turn = 0;
        let write = median_ms(9, || {
            turn += 1;
            let build = format!("{BUILD}.{turn}");
            write_log(&path, &file, &log, &clocks, (operations, tools), &build).unwrap();
        });
        let mut read_back = None;
        let read = median_ms(9, || {
            read_back = Some(super::read(&path, operations, tools, &[]).unwrap());
        });
        let loaded = read_back.unwrap();
        assert_eq!(loaded.log.steps().len(), 1000);
        assert_eq!(loaded.edit, edit);
        println!(
            "1,000 steps, {} kB: written in {write:.2} ms ({serialise:.2} ms of it the XML), read in {read:.2} ms",
            xml.len() / 1000
        );
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(read < 20.0, "read in {read:.2} ms, over 20 ms");
        assert!(write < 50.0, "written in {write:.2} ms, over 50 ms");
    }
}
