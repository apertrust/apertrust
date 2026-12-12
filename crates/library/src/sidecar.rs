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

//! The `.apxmp` sidecar's text layer (decisions 28, 43, 47, 48, 54 and 78, layer 1 of the
//! library's API): `IMG.ARW.apxmp`, an XMP file beside the photo, as bytes in and values
//! out, and back. It knows the file's structure and nothing of what the values mean, so it
//! depends on no engine, GPU, tool or operation crate.
//!
//! A [`Document`] is the file as text: its version, the build that wrote it (`x:xmptk`) and
//! its entries, each a tool's or an operation's attributes as strings, in the order the
//! file has them. [`Document::parse`] reads one and [`Document::to_xml`] writes one, in a
//! layout that never varies, so a file read and written back is the same bytes. The engine
//! turns the entries into an edit's values, and an edit into entries, with the tool
//! definitions; this module never sees a number, a choice or a parameter's range.
//!
//! ```xml
//! <rdf:Description rdf:about="" apertrust:version="1">
//!  <apertrust:tools>
//!   <rdf:Seq>
//!    <rdf:li>
//!     <rdf:Description apertrust:tool="exposure" apertrust:toolVersion="1"
//!       apertrust:kept="exposure black_level"
//!       control:exposure="0.5" control:black_level="0.01"/>
//!    </rdf:li>
//!    <rdf:li>
//!     <rdf:Description apertrust:tool="grain" apertrust:toolVersion="2"
//!       apertrust:enabled="true"/>
//!    </rdf:li>
//!   </rdf:Seq>
//!  </apertrust:tools>
//!  <apertrust:operations>
//!   <rdf:Seq>
//!    <rdf:li>
//!     <rdf:Description apertrust:operation="highlights" apertrust:schema="1"
//!       param:clip="0.9"/>
//!    </rdf:li>
//! ```
//!
//! A switched tool that is on (decision 32) has `apertrust:enabled="true"`; absent, it
//! is off. An operation's entry may name the instance its parameters are of,
//! `apertrust:instance`, absent its first, 0 (decision 140). The text layer keeps whatever
//! these attributes hold, so the engine can tell a value it does not know.
//!
//! Version 2 (decisions 47 and 78) is [`Edits`]: the photo's name and [`fingerprint`], and
//! its virtual copies, each with its clock vector, its history of steps, each step's
//! entries written as version 1 writes them, and its end. [`Edits::parse`] reads version 1
//! and 0 as one virtual copy whose history is a step of each entry, or none. The engine
//! writes version 2, [`COPIES_VERSION`]; [`Document`] is version 1's layout, which every
//! build still reads.
//!
//! What the text layer tells of an edit a newer Apertrust wrote (decision 43), from the
//! file alone, is a file version above [`COPIES_VERSION`] ([`Edits::newer`]). [`Newer`]
//! also names the three things only the tool definitions can tell, a tool version above
//! its definition's, a tool the build neither has nor has retired, and a tool turned on
//! that the build does not switch, which the engine finds. [`ViewOnly`] is the error an
//! edit opened for viewing only carries, its [`Reason`] what a newer build wrote, a
//! [`Problem`], what of a version 2 file cannot be read, or the camera card the photo is on.
//!
//! The namespaces are on `apertrust.org` (decision 48).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::xmp::{self, ArrayKind, Name, Namespace, Node, Property, Xmp};

/// Version 1's layout, [`Document`]'s, which every build reads; the engine writes
/// [`COPIES_VERSION`], and a file above that opens for viewing only.
const DOCUMENT_VERSION: u32 = 1;
/// The namespace of Apertrust's own properties, on the project's domain (decision 48).
pub const NAMESPACE: &str = "https://apertrust.org/ns/xmp/";
/// The namespace of tool controls, by their ids.
pub const CONTROL_NAMESPACE: &str = "https://apertrust.org/ns/xmp/control/";
/// The namespace of operation parameters, by their schema names.
pub const PARAM_NAMESPACE: &str = "https://apertrust.org/ns/xmp/param/";
/// The namespace of RDF, whose `Description` holds the entries.
pub const RDF_NAMESPACE: &str = xmp::RDF;

mod copies;
#[cfg(test)]
mod tests;

pub(crate) use copies::entry_problems;
pub use copies::{
    ARG_NAMESPACE, AppliedStyle, BUILT_IN_FILE, COPIES_VERSION, Edits, FIRST_COPY, Note, Problem,
    SOURCES, Step, VirtualCopy, copy_mut, new_copy, preserving, read_edits, same_style,
};

/// What `x:xmptk` says before the build.
pub(crate) const TOOLKIT: &str = "Apertrust ";

#[derive(Debug, Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum SidecarError {
    #[error(transparent)]
    #[serde(with = "apertrust_base::wire::io_error")]
    Io(#[from] io::Error),
    #[error("not XMP: {0}")]
    Xml(#[from] xmp::Error),
    #[error("not an Apertrust edit: no apertrust:version")]
    NotAnEdit,
    /// A version that is no whole number, so no layout this build knows.
    #[error("an edit of version {0}, which this Apertrust cannot read")]
    Version(String),
}

/// What tells an edit a newer Apertrust wrote (decision 43): something it holds that
/// this build would lose by saving it. Never a comparison of builds' versions, which
/// development builds on different branches do not order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Newer {
    /// A file version above [`COPIES_VERSION`], read as [`COPIES_VERSION`] lays it out.
    Version(u32),
    /// A layout this build supports through Edits, but the legacy Document would lose.
    DocumentLayout(u32),
    /// A preset's or style's format version above this build's, [`presets::FORMAT_VERSION`]
    /// (decision 106).
    ///
    /// [`presets::FORMAT_VERSION`]: crate::presets::FORMAT_VERSION
    FormatVersion { version: u32, has: u32 },
    /// A field of Apertrust's own in a preset or style that this build does not know, or
    /// does not read as written, so a write would drop it (decision 106).
    Field(Problem),
    /// A tool version above its definition's, or one that is no whole number, as
    /// written; its controls read by name.
    ToolVersion {
        tool: String,
        version: String,
        has: u32,
    },
    /// A tool this build neither has nor has retired, left out.
    Tool(String),
    /// A tool whose `apertrust:enabled` this build cannot keep (decisions 32 and 115): one
    /// it does not switch, or a value other than `true` or `false`, whose state a save would
    /// lose.
    Enabled(String),
    /// A current-version control or mark this build cannot retain unchanged.
    Control { tool: String, control: String },
    /// An operation this build does not have.
    Operation(String),
    /// An operation schema above the one this build implements.
    OperationSchema {
        operation: String,
        version: u32,
        has: u32,
    },
    /// An unowned operation parameter this build cannot retain unchanged.
    Parameter {
        operation: String,
        parameter: String,
    },
    /// An operation's entry of an instance other than its first, 0, as written, whose
    /// parameters no edit of this build sets (decision 140).
    Instance { operation: String, instance: String },
}

impl fmt::Display for Newer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Newer::Version(version) => {
                write!(
                    f,
                    "is version {version}, newer than this build's {COPIES_VERSION}"
                )
            }
            Newer::DocumentLayout(version) => write!(
                f,
                "uses version {version}, which the legacy document reader cannot preserve"
            ),
            Newer::FormatVersion { version, has } => {
                write!(f, "is version {version}, newer than this build's {has}")
            }
            Newer::Field(problem) => write!(f, "holds what this build cannot keep ({problem})"),
            Newer::ToolVersion { tool, version, has } => write!(
                f,
                "holds {tool} version {version}, newer than this build's {has}"
            ),
            Newer::Tool(tool) => {
                write!(f, "holds the tool {tool}, which this build does not have")
            }
            Newer::Enabled(tool) => {
                write!(
                    f,
                    "turns the tool {tool} on, which this build does not switch"
                )
            }
            Newer::Control { tool, control } => {
                write!(f, "holds {tool}.{control}, which this build cannot keep")
            }
            Newer::Operation(operation) => write!(
                f,
                "holds the operation {operation}, which this build does not have"
            ),
            Newer::OperationSchema {
                operation,
                version,
                has,
            } => write!(
                f,
                "holds {operation} schema {version}, newer than this build's {has}"
            ),
            Newer::Parameter {
                operation,
                parameter,
            } => write!(
                f,
                "holds {operation}.{parameter}, which this build cannot keep"
            ),
            Newer::Instance {
                operation,
                instance,
            } => write!(
                f,
                "holds {operation}'s instance {instance}, which this build cannot keep"
            ),
        }
    }
}

/// An edit this build opens for viewing only (decisions 43 and 48): one a newer Apertrust
/// wrote, or one part of whose history this build cannot read; or any photo on a camera
/// card (decision 85). It renders what it reads, refuses every change and never writes the
/// file, so nothing the file holds is lost and nothing is written on a card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewOnly {
    /// The build that wrote it, as the file records it; `None` where it records none, and
    /// for a photo on a card.
    pub build: Option<String>,
    pub reason: Reason,
}

impl ViewOnly {
    /// The photo at `photo` as one on a camera card opens, for viewing only whatever its
    /// edit holds, where it is on one ([`card`](crate::import::source::card)): a card, or
    /// any folder inside one, is never written to outside Import (decision 85). A blocking
    /// call: it reads the metadata of the photo's folders up to its volume's mount point.
    pub fn on_card(photo: &Path) -> Option<ViewOnly> {
        let card = crate::import::source::card(photo)?;
        Some(ViewOnly {
            build: None,
            reason: Reason::Card(card.name()),
        })
    }
}

impl fmt::Display for ViewOnly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.reason {
            Reason::Card(card) => write!(
                f,
                "{card} is a camera card: open for viewing only; import its photos to edit them"
            ),
            reason => write!(
                f,
                "the edit {} wrote {reason}: open for viewing only",
                writer(&self.build)
            ),
        }
    }
}

impl std::error::Error for ViewOnly {}

/// Why an edit opens for viewing only: the first thing that tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Reason {
    /// What a newer Apertrust wrote.
    Newer(Newer),
    /// What of a version 2 file cannot be read as written, so a save would change it: the
    /// first of [`Edits::problems`].
    Unreadable(Problem),
    /// The photo is on the camera card of this name ([`Card::name`]), which nothing but
    /// Import reads and nothing writes on (decision 85).
    ///
    /// [`Card::name`]: crate::import::source::Card::name
    Card(String),
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::Newer(newer) => newer.fmt(f),
            Reason::Unreadable(problem @ Problem::UnknownField { .. }) => {
                write!(f, "holds history this build cannot keep ({problem})")
            }
            Reason::Unreadable(problem) => {
                write!(f, "holds history this build cannot read ({problem})")
            }
            Reason::Card(card) => write!(f, "is on the camera card {card}"),
        }
    }
}

/// Who wrote an edit: `Apertrust` and its build, or a newer Apertrust where it names none.
pub fn writer(build: &Option<String>) -> String {
    build.as_ref().map_or_else(
        || "a newer Apertrust".to_owned(),
        |b| format!("Apertrust {b}"),
    )
}

/// What a sidecar's name adds to its photo's, in lower case as Apertrust writes it: a file
/// ending in `.APXMP` is another file.
pub const SUFFIX: &str = ".apxmp";

/// The sidecar beside `photo`: the photo's whole name, then `.apxmp`.
pub fn path_for(photo: &Path) -> PathBuf {
    let mut name = photo.as_os_str().to_owned();
    name.push(SUFFIX);
    PathBuf::from(name)
}

/// The photo the sidecar at `path` belongs to, [`path_for`]'s inverse: its name without
/// [`SUFFIX`], matched as the listing matches it. None for a name that does not end in
/// `.apxmp` in lower case, has nothing before it, or is not text.
pub fn photo_for(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let photo = name
        .strip_suffix(SUFFIX)
        .filter(|photo| !photo.is_empty())?;
    Some(path.with_file_name(photo))
}

/// Writes an edit's XMP to `path` as `apertrust_base::fs::write` does (decision 53): through a
/// hidden temporary flushed and renamed into place, so a failed write never leaves half an
/// edit nor a stray file, and not at all, the file untouched, when it already holds `xml`.
pub fn write_xml(path: &Path, xml: &str) -> io::Result<()> {
    apertrust_base::fs::write(path, xml.as_bytes()).map(|_| ())
}

/// Reads the sidecar at `path` ([`Document::parse`]).
pub fn read(path: &Path) -> Result<Document, SidecarError> {
    Document::parse(&std::fs::read_to_string(path)?)
}

/// How much of a photo's start, and of its end, its fingerprint hashes: 64 KiB.
pub const FINGERPRINT_SPAN: u64 = 64 * 1024;

/// A photo's fingerprint as `apertrust:fingerprint` holds it (decision 53): its size in
/// bytes, a colon and 64 hex digits, the BLAKE3 hash of `head`, its first
/// [`FINGERPRINT_SPAN`] bytes, then `tail`, its last, each the whole file where it is
/// shorter.
pub fn fingerprint(size: u64, head: &[u8], tail: &[u8]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(head);
    hasher.update(tail);
    format!("{size}:{}", hasher.finalize().to_hex())
}

/// The fingerprint of the photo at `path` ([`fingerprint`]), reading its first and last
/// [`FINGERPRINT_SPAN`] bytes alone.
pub fn read_fingerprint(path: &Path) -> io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    let span = size.min(FINGERPRINT_SPAN);
    let mut read = |from: u64| -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; usize::try_from(span).unwrap_or(usize::MAX)];
        file.seek(SeekFrom::Start(from))?;
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    };
    let head = read(0)?;
    let tail = read(size - span)?;
    Ok(fingerprint(size, &head, &tail))
}

/// One `rdf:Description` as the file has it: a tool's or an operation's, every value
/// as the text the file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Tool {
        tool: String,
        /// Its `apertrust:toolVersion` as written.
        version: Option<String>,
        /// The ids in `apertrust:kept`.
        kept: Vec<String>,
        /// The ids in `apertrust:auto`.
        auto: Vec<String>,
        /// Its `apertrust:enabled` as written, `None` where absent: `true` for a switched
        /// tool that is on.
        enabled: Option<String>,
        /// The `control:` attributes, by control id and text, in the file's order.
        controls: Vec<(String, String)>,
    },
    Operation {
        operation: String,
        /// Its `apertrust:instance` as written, `None` where absent: the operation's
        /// instance its parameters are of, absent its first, 0 (decision 140).
        instance: Option<String>,
        /// Its `apertrust:schema`, `None` where absent or no whole number.
        schema: Option<u32>,
        /// The `param:` attributes, by parameter name and text, in the file's order.
        params: Vec<(String, String)>,
    },
}

impl Entry {
    /// Whether it holds nothing, as the text says: no control, mark or `enabled` of a
    /// tool, no parameter of an operation; a step's empty entry, the reset state.
    pub fn is_empty(&self) -> bool {
        match self {
            Entry::Tool {
                kept,
                auto,
                enabled,
                controls,
                ..
            } => kept.is_empty() && auto.is_empty() && enabled.is_none() && controls.is_empty(),
            Entry::Operation { params, .. } => params.is_empty(),
        }
    }

    /// What it is of, which orders a version 1 file's entries as steps and folds a log as
    /// text: tools first, then operations, each by its id, then its instance as written.
    fn key(&self) -> (u8, &str, Option<&str>) {
        match self {
            Entry::Tool { tool, .. } => (0, tool, None),
            Entry::Operation {
                operation,
                instance,
                ..
            } => (1, operation, instance.as_deref()),
        }
    }
}

/// An `.apxmp` file as text: its version, the build that wrote it and its entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The file's `apertrust:version`; 1 for a document made to be written.
    pub version: u32,
    /// The build that wrote it, as its `x:xmptk` records it; `None` for a file that
    /// records no Apertrust build.
    pub build: Option<String>,
    /// Every entry in the file's order. [`Document::to_xml`] writes the tools' first and
    /// then the operations', each group in this order.
    pub entries: Vec<Entry>,
}

impl Document {
    /// An empty document of version 1 for `build` to write: a version 1 file, which every
    /// build reads, as tests and fixtures make one.
    pub fn new(build: &str) -> Self {
        Document {
            version: DOCUMENT_VERSION,
            build: Some(build.to_owned()),
            entries: Vec::new(),
        }
    }

    /// The first thing in the file itself that tells a newer Apertrust wrote it: a version
    /// above 1. Version 2 histories must be read through [`Edits`].
    pub fn newer(&self) -> Option<Newer> {
        if self.version > COPIES_VERSION {
            Some(Newer::Version(self.version))
        } else {
            (self.version > DOCUMENT_VERSION).then_some(Newer::DocumentLayout(self.version))
        }
    }

    /// Reads an `.apxmp` file's XMP through the XMP layer ([`Xmp::parse`]): the version, the
    /// build and every item of `apertrust:tools` and `apertrust:operations`, a tool with
    /// its version, marks and `control:` fields, an operation with its schema and its
    /// `param:` fields. An item that is neither is no entry.
    pub fn parse(xml: &str) -> Result<Document, SidecarError> {
        let xmp = Xmp::parse(xml)?;
        Ok(Document::from_xmp(&xmp, version(&xmp)?))
    }

    /// The document an `.apxmp` file's XMP holds, read as version 1 lays it out.
    fn from_xmp(xmp: &Xmp, version: u32) -> Document {
        let mut entries = Vec::new();
        for property in &xmp.properties {
            let listed = property.name.namespace == NAMESPACE
                && matches!(property.name.local.as_str(), "tools" | "operations");
            if listed {
                entries.extend(read_entries(&property.node));
            }
        }
        Document {
            version,
            build: build(xmp),
            entries,
        }
    }

    /// The document as XMP, the build recorded in `x:xmptk`: the tool entries in their
    /// order, then the operation entries in theirs.
    pub fn to_xml(&self) -> String {
        let (tools, operations): (Vec<&Entry>, Vec<&Entry>) = self
            .entries
            .iter()
            .partition(|entry| matches!(entry, Entry::Tool { .. }));
        let list = |local: &str, entries: Vec<&Entry>| {
            Property::new(
                Name::new("apertrust", NAMESPACE, local),
                entry_list(entries),
            )
        };
        xmp(
            self.build.as_deref(),
            Vec::new(),
            vec![
                own("version", &self.version.to_string()),
                list("tools", tools),
                list("operations", operations),
            ],
        )
        .to_xml()
    }
}

/// The file's `apertrust:version`, which every layout holds: [`SidecarError::NotAnEdit`]
/// where there is none, [`SidecarError::Version`] where it is no whole number.
fn version(xmp: &Xmp) -> Result<u32, SidecarError> {
    let text = xmp
        .properties
        .iter()
        .find(|p| p.name.local == "version" && p.name.namespace == NAMESPACE)
        .and_then(|p| p.node.as_str())
        .ok_or(SidecarError::NotAnEdit)?;
    text.trim()
        .parse()
        .map_err(|_| SidecarError::Version(text.to_owned()))
}

/// The build `x:xmptk` records, `None` where it records no Apertrust build.
fn build(xmp: &Xmp) -> Option<String> {
    xmp.toolkit
        .as_deref()
        .and_then(|toolkit| toolkit.strip_prefix(TOOLKIT))
        .map(str::trim)
        .filter(|build| !build.is_empty())
        .map(str::to_owned)
}

/// An `.apxmp` file's XMP: `build` recorded in `x:xmptk`, the namespaces every version
/// declares, then `more`, and `properties`.
fn xmp(build: Option<&str>, more: Vec<Namespace>, properties: Vec<Property>) -> Xmp {
    let mut namespaces = vec![
        Namespace::new("apertrust", NAMESPACE),
        Namespace::new("control", CONTROL_NAMESPACE),
        Namespace::new("param", PARAM_NAMESPACE),
    ];
    namespaces.extend(more);
    Xmp {
        toolkit: Some(format!("{TOOLKIT}{}", build.unwrap_or_default())),
        about: String::new(),
        namespaces,
        properties,
        dropped: Vec::new(),
    }
}

/// One of Apertrust's own properties, simple, with its text.
pub(crate) fn own(local: &str, text: &str) -> Property {
    Property::simple(Name::new("apertrust", NAMESPACE, local), text)
}

/// The text of the simple field `local` of Apertrust's namespace among `fields`.
fn own_field<'a>(fields: &'a [Property], local: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|field| field.name.is(NAMESPACE, local))
        .and_then(|field| field.node.as_str())
}

/// The entries an `rdf:Seq` holds; an item that is neither a tool's nor an operation's
/// is no entry.
pub(crate) fn read_entries(node: &Node) -> Vec<Entry> {
    node.items()
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item.fields().and_then(entry))
        .collect()
}

/// `entries` as an `rdf:Seq` of structs, in their order.
pub(crate) fn entry_list<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> Node {
    Node::array(
        ArrayKind::Seq,
        entries.into_iter().map(entry_node).collect(),
    )
}

/// An entry as a struct: its id, version and marks in Apertrust's namespace, then its
/// `control:` or `param:` fields in its order.
fn entry_node(entry: &Entry) -> Node {
    let field = |prefix: &str, namespace: &str, local: &str, text: &str| {
        Property::simple(Name::new(prefix, namespace, local), text)
    };
    match entry {
        Entry::Tool {
            tool,
            version,
            kept,
            auto,
            enabled,
            controls,
        } => {
            let mut fields = vec![own("tool", tool)];
            if let Some(version) = version {
                fields.push(own("toolVersion", version));
            }
            if let Some(enabled) = enabled {
                fields.push(own("enabled", enabled));
            }
            for (id, ids) in [("kept", kept), ("auto", auto)] {
                if !ids.is_empty() {
                    fields.push(own(id, &ids.join(" ")));
                }
            }
            for (id, text) in controls {
                fields.push(field("control", CONTROL_NAMESPACE, id, text));
            }
            Node::structure(fields)
        }
        Entry::Operation {
            operation,
            instance,
            schema,
            params,
        } => {
            let mut fields = vec![own("operation", operation)];
            if let Some(instance) = instance {
                fields.push(own("instance", instance));
            }
            if let Some(schema) = schema {
                fields.push(own("schema", &schema.to_string()));
            }
            for (id, text) in params {
                fields.push(field("param", PARAM_NAMESPACE, id, text));
            }
            Node::structure(fields)
        }
    }
}

/// An entry from an item's fields: a tool's, an operation's, or none where it names
/// neither.
fn entry(fields: &[Property]) -> Option<Entry> {
    let (mut tool, mut operation) = (String::new(), String::new());
    let (mut version, mut schema, mut instance) = (None, None, None);
    let (mut kept, mut auto) = (Vec::new(), Vec::new());
    let mut enabled = None;
    let (mut controls, mut params) = (Vec::new(), Vec::new());
    for field in fields {
        let Some(value) = field.node.as_str().map(str::to_owned) else {
            continue;
        };
        let name = &field.name;
        let list = |value: &str| value.split_whitespace().map(str::to_owned).collect();
        let namespace = name.namespace.as_str();
        if namespace == NAMESPACE {
            match name.local.as_str() {
                "tool" => tool = value,
                "toolVersion" => version = Some(value),
                "kept" => kept = list(&value),
                "auto" => auto = list(&value),
                "enabled" => enabled = Some(value),
                "operation" => operation = value,
                "instance" => instance = Some(value),
                "schema" => schema = value.trim().parse().ok(),
                _ => {}
            }
        } else if namespace == CONTROL_NAMESPACE {
            controls.push((name.local.clone(), value));
        } else if namespace == PARAM_NAMESPACE {
            params.push((name.local.clone(), value));
        }
    }
    if !tool.is_empty() {
        Some(Entry::Tool {
            tool,
            version,
            kept,
            auto,
            enabled,
            controls,
        })
    } else if !operation.is_empty() {
        Some(Entry::Operation {
            operation,
            instance,
            schema,
            params,
        })
    } else {
        None
    }
}
