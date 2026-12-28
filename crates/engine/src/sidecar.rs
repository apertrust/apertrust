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
use apertrust_plugin::{Kind, Operation, ParamValues};
use apertrust_tools::processing::dynamic_range::Method;
use apertrust_tools::{
    ControlValue, Mark, ProcessingDefinition, ProcessingTool, ToolValues, check,
};
use thiserror::Error;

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

/// Whether a photo whose file's log is `log` starts as one never edited, on the Default
/// tone mapper's method (decision 142): the log holds no step, as a file holding fields
/// alone, a photo only rated or titled (decision 110), and nothing in its file makes it
/// view-only. `view_only` is why it opens for viewing only, its file's reason first: a
/// photo view-only only because it is on a camera card (decision 85) starts unedited too,
/// while a newer build's file or one with a [`Problem`] keeps what was read. The session's
/// open, an export and the CLI's `export` and `preview` all ask it.
pub fn starts_unedited(log: &Log, view_only: Option<&ViewOnly>) -> bool {
    log.steps().is_empty()
        && view_only.is_none_or(|view_only| matches!(view_only.reason, Reason::Card(_)))
}

/// The edit a photo starts on from its file as read, `None` for none (decision 142): one
/// never edited's, on `method`, the Default tone mapper's, where it [`starts_unedited`];
/// otherwise the edit its log folds to.
pub fn starting_edit(loaded: Option<&Loaded>, method: Method) -> Edit {
    match loaded {
        Some(loaded) if !starts_unedited(&loaded.log, loaded.view_only().as_ref()) => {
            loaded.edit.clone()
        }
        Some(_) | None => Edit::unedited(method),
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
            instance,
            schema,
            params,
        } => {
            // An edit sets parameters of an operation's first instance alone (decision
            // 140): another is a newer Apertrust's, which a save would lose.
            if let Some(instance) = instance.filter(|instance| instance.trim() != "0") {
                warnings.push(format!("{operation}: instance {instance}; left out"));
                return (
                    None,
                    Some(Newer::Instance {
                        operation,
                        instance,
                    }),
                );
            }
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
                    instance: None,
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

/// An operation's unowned parameters as its entry, with its schema's version, of its
/// first instance, which an entry names by naming none (decision 140).
fn operation_entry(operation: &dyn Operation, params: &ParamValues) -> Entry {
    let schema = operation.schema();
    Entry::Operation {
        operation: operation.manifest().id.to_owned(),
        instance: None,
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
                        .and_then(|value| {
                            param.clamp(value.clone()).map(|clamped| clamped == value)
                        })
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
        if let Some(owner) = check::owner(tools, manifest.id, param.name, 0) {
            warnings.push(format!(
                "{id}.{name}: the tool {} owns it now; left out",
                owner.definition().tool.id
            ));
            continue;
        }
        match param.parse(&text).and_then(|value| {
            let clamped = param.clamp(value.clone())?;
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
                    let shown = param.text(&clamped);
                    warnings.push(if let Kind::Text { max_bytes, .. } = param.kind {
                        format!(
                            "{id}.{name} is {} bytes, more than {max_bytes}; cut to {shown:?}",
                            text.len()
                        )
                    } else {
                        format!("{id}.{name} is {text}, out of range; set to {shown}")
                    });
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
mod tests;
