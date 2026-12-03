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

//! Version 2 of the `.apxmp` as text (decisions 47 and 78, `docs/history.md`, In the
//! sidecar): the photo's identity and its virtual copies, each with its clock vector, its
//! history as a log of steps and its end. Every value is the text the file holds, but the
//! clocks, which [`Clock`] reads; the entries are version 1's, so this module, like the
//! rest of the text layer, never sees a tool's meaning. What cannot be read as written,
//! a clock or a note, is a [`Problem`] the reader is told of, the rest of the file read.
//!
//! ```xml
//! <rdf:Description rdf:about="" apertrust:version="2"
//!   apertrust:photo="DSCF0001.RAF" apertrust:fingerprint="30482117:9f2c…">
//!  <apertrust:copies>
//!   <rdf:Seq>
//!    <rdf:li>
//!     <rdf:Description apertrust:id="7c0e9a14" apertrust:number="0"
//!       apertrust:name="Black and white" apertrust:end="a1b2c3d4e5f60718">
//!      <apertrust:clocks>
//!       <rdf:Bag>
//!        <rdf:li>
//!         <rdf:Description apertrust:when="2026-03-14T14:02:11.120Z"
//!           apertrust:counter="0" apertrust:machine="5e1f22c9"/>
//!        </rdf:li>
//!       </rdf:Bag>
//!      </apertrust:clocks>
//!      <apertrust:nameClock>
//!       <rdf:Description apertrust:when="2026-03-14T14:05:40.002Z"
//!         apertrust:counter="0" apertrust:machine="5e1f22c9"/>
//!      </apertrust:nameClock>
//!      <apertrust:fields> … </apertrust:fields>
//!      <apertrust:history>
//!       <rdf:Seq>
//!        <rdf:li>
//!         <rdf:Description apertrust:id="a1b2c3d4e5f60718"
//!           apertrust:when="2026-03-14T14:02:11.120Z" apertrust:counter="0"
//!           apertrust:machine="5e1f22c9" apertrust:source="style"
//!           apertrust:noteMessage="history-style" apertrust:batch="0f1e2d3c4b5a6978">
//!          <apertrust:noteArgs>
//!           <rdf:Description arg:style="Film grain"/>
//!          </apertrust:noteArgs>
//!          <apertrust:entries>
//!           <rdf:Seq>
//!            <rdf:li>
//!             <rdf:Description apertrust:tool="exposure" … control:exposure="1.2"/>
//! ```
//!
//! A step's note is `apertrust:note`, an assistant's or a script's own words, or
//! `apertrust:noteMessage`, a message id, with its arguments in `apertrust:noteArgs`, a
//! struct of fields in [`ARG_NAMESPACE`] by their names: nested, so an argument named as a
//! step's field, `id` or `when`, is never read as one by tools that name a struct's fields
//! by their local names alone, as ExifTool does. Its entries, tools' and operations'
//! alike, are one `rdf:Seq` in the step's order, each written as version 1 writes it. The
//! clock vector is written in the order of its machine ids, so two machines writing the
//! same copy write the same bytes (decision 52).
//!
//! A step that changed the styles applied to the photo, or is a style's application's last
//! step, holds the whole list after it in `apertrust:styles`, after its entries, newest
//! first, closed at once where it emptied it (decision 106): each item a struct of
//! `apertrust:name`, `apertrust:file`, and `apertrust:before` and `apertrust:after`, each an
//! `rdf:Seq` of tool entries as version 1 writes them, the same tools in the same order. A
//! step holding the list alone writes its `apertrust:entries` empty.
//!
//! A version 1 or 0 file reads as one virtual copy ([`Edits::parse`]): its history a step
//! of each of the file's entries, or none, end empty, for a file holding nothing.

use std::path::Path;
use std::time::UNIX_EPOCH;

use apertrust_base::wire::Id;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::clock::{self, Clock, ClockError, MachineId};
use crate::fields::{self, FieldEntry};
use crate::xmp::{ArrayKind, Name, Namespace, Node, Property, Value, Xmp};

use super::{
    CONTROL_NAMESPACE, Document, Entry, NAMESPACE, Newer, PARAM_NAMESPACE, SidecarError, build,
    entry_list, own, own_field, read_entries, version, xmp,
};

/// The version whose layout holds the photo's identity and its virtual copies, which
/// [`Edits`] reads and writes.
pub const COPIES_VERSION: u32 = 2;
/// The namespace of a step's note's arguments, by their names.
pub const ARG_NAMESPACE: &str = "https://apertrust.org/ns/xmp/arg/";
/// The id of the virtual copy a version 1 file reads as, the same on every machine, so two
/// machines that read the same photo's version 1 file and change it compare the one copy
/// (decision 52). A new copy's random id is never this one (decision 47).
pub const FIRST_COPY: &str = "00000000";
/// What a version 1 file's step's source is: the person's.
const YOU: &str = "you";
/// Every step source by its name, as `apertrust:source` holds it (decision 78).
pub const SOURCES: [&str; 5] = [YOU, "auto", "style", "assistant", "default"];
/// The namespace of `xmpMM:PreservedFileName` ([`Edits::preserved_file_name`]).
const MEDIA_MANAGEMENT: &str = "http://ns.adobe.com/xap/1.0/mm/";

/// A photo's `.apxmp` of version 2 as text: the photo it belongs to and its virtual copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edits {
    /// The file's `apertrust:version`: [`COPIES_VERSION`] for one made to be written, or
    /// above it for a newer build's, read as this version lays it out; below it for a
    /// version 1 or 0 file read as one virtual copy, which [`Edits::to_xml`] writes as
    /// [`COPIES_VERSION`].
    pub version: u32,
    /// The build that wrote it, as its `x:xmptk` records it.
    pub build: Option<String>,
    /// `apertrust:photo`, the photo's file name.
    pub photo: Option<String>,
    /// `apertrust:fingerprint`, as [`super::fingerprint`] writes it.
    pub fingerprint: Option<String>,
    /// `apertrust:copies`, in the file's order.
    pub copies: Vec<VirtualCopy>,
    /// The top-level properties of other namespaces, as other tools write them beside an
    /// edit (ExifTool's `dc:subject` or `xmp:Rating`), kept as read in the file's order and
    /// written back after Apertrust's own, so a save drops nothing of theirs.
    pub other: Vec<Property>,
    /// What [`Edits::parse`] could not read as written, in the file's order; none for a
    /// file made to be written. An edit with any is opened for viewing only, so nothing is
    /// written over what was not read (`docs/history.md`).
    pub problems: Vec<Problem>,
}

/// Something of a version 2 file that could not be read as written: the rest is read,
/// and the step it is in is kept.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Problem {
    /// A step's clock that cannot be read: the step is kept with no clock.
    #[error("the clock of step {step} of copy {copy} cannot be read: {error}")]
    StepClock {
        copy: String,
        step: String,
        error: ClockError,
    },
    /// A clock of a copy's vector that cannot be read: it is left out.
    #[error("a clock of copy {copy}'s vector cannot be read and is left out: {error}")]
    VectorClock { copy: String, error: ClockError },
    /// A step with both `apertrust:note` and `apertrust:noteMessage`: the message is read.
    #[error("step {step} of copy {copy} has both a note and a message: the message is read")]
    TwoNotes { copy: String, step: String },
    /// A step with `apertrust:noteArgs` but no `apertrust:noteMessage`: the arguments are
    /// left out.
    #[error("step {step} of copy {copy} has a message's arguments but no message: left out")]
    ArgumentsWithoutMessage { copy: String, step: String },
    /// `apertrust:noteArgs` holding what is not a text argument: a field of another
    /// namespace, an argument that is no plain text, or `noteArgs` that is no struct. The
    /// text arguments are read; the rest is left out.
    #[error("step {step} of copy {copy} has note arguments that cannot be read: left out")]
    NoteArguments { copy: String, step: String },
    /// `apertrust:note` or `apertrust:noteMessage`, by its local name `field`, that is no
    /// plain text: a struct, an array, a resource or a text with qualifiers. It is left
    /// out.
    #[error("the {field} of step {step} of copy {copy} is not plain text: left out")]
    UnreadableNote {
        copy: String,
        step: String,
        field: String,
    },
    /// A step's `apertrust:id`, as written, that is not 16 lowercase hex digits.
    #[error("step {step} of copy {copy} has an id that is not 16 hex digits")]
    StepId { copy: String, step: String },
    /// A step's `apertrust:batch`, as written, that is not 16 lowercase hex digits.
    #[error("step {step} of copy {copy} has a batch {batch} that is not 16 hex digits")]
    Batch {
        copy: String,
        step: String,
        batch: String,
    },
    /// A step's `apertrust:source` that names none of [`SOURCES`].
    #[error("step {step} of copy {copy} has a source {name} this build does not know")]
    Source {
        copy: String,
        step: String,
        name: String,
    },
    /// A copy's `apertrust:end` that names none of its steps: every step is taken as applied.
    #[error("copy {copy}'s end {end} names none of its steps")]
    End { copy: String, end: String },
    /// A field a save would drop: one of Apertrust's own at the file's top level that this
    /// build does not know, or any field in a copy or a step that it does not write.
    #[error("{place} has a field {field} this build does not know")]
    UnknownField { place: String, field: String },
    /// A step whose id another step of its copy has too: the end, and the steps after it,
    /// could not be told apart.
    #[error("copy {copy} holds step {step} more than once")]
    DuplicateStep { copy: String, step: String },
    /// A step whose clock is past its machine's clock in its copy's vector, or of a machine
    /// the vector lacks: the vector would say the file holds nothing past a clock that one
    /// of its steps is past, and a save could be taken for holding all the file does.
    #[error("the clock of step {step} of copy {copy} is past its copy's clock vector")]
    ClockPastVector { copy: String, step: String },
    /// An entry of a copy's `apertrust:fields` that cannot be read as written, as `what`
    /// says, of the field `field`, empty where it names none (decision 110): it is left out;
    /// or one whose clock is past its copy's clock vector, or of a machine the vector lacks,
    /// as a step's in [`Problem::ClockPastVector`], whose value is still read to be shown.
    #[error("copy {copy} holds {what} among its fields ({field})")]
    Field {
        copy: String,
        field: String,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        what: Id,
    },
    /// A step's `apertrust:styles` holding what cannot be read as a style applied
    /// (decision 106), as `what` says: an item that is no struct, one lacking its name or
    /// file, or its before or after, a before and an after that are not the same tools'
    /// entries, or the same style twice in the list ([`same_style`]).
    #[error("step {step} of copy {copy} holds {what} among its styles applied")]
    AppliedStyle {
        copy: String,
        step: String,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        what: Id,
    },
}

/// Whether `text` is an id or a batch as Apertrust writes one: 16 lowercase hex digits.
fn is_hex_id(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// One virtual copy (decision 47): its id, place and name, its clock vector, its history
/// and its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualCopy {
    /// `apertrust:id`, 8 hex digits.
    pub id: String,
    /// `apertrust:number`, its place, darktable's version number: `0` for the first.
    pub number: String,
    /// `apertrust:name`, darktable's version name; empty for none.
    pub name: String,
    /// `apertrust:nameClock`, the clock of the name's last change, a struct of a clock's
    /// three fields after the clock vector, written where the name was set (decision 110):
    /// two copies' names combine as a field's values do ([`crate::fields::join_name`]).
    /// `None` for a name never set, or darktable's version name not yet written, which
    /// takes the clock of the write that copies it in.
    pub name_clock: Option<Clock>,
    /// `apertrust:end`, the id of the last step applied; empty for Original.
    pub end: String,
    /// `apertrust:clocks`, an `rdf:Bag` of the latest clock of each machine that changed
    /// it: read in the file's order, written in the order of their machine ids.
    pub clocks: Vec<Clock>,
    /// `apertrust:fields`, its values beside the edit, each with the clock of its last
    /// change ([`crate::fields`], decision 110); written only where it holds any.
    pub fields: Vec<FieldEntry>,
    /// `apertrust:history`, its steps oldest first, those after the end among them.
    pub history: Vec<Step>,
}

/// A first copy, [`FIRST_COPY`], with nothing in it, as the engine's `sidecar::log_xml`
/// makes one for a file with none.
pub fn new_copy() -> VirtualCopy {
    VirtualCopy {
        id: FIRST_COPY.to_owned(),
        number: "0".to_owned(),
        name: String::new(),
        name_clock: None,
        end: String::new(),
        clocks: Vec::new(),
        fields: Vec::new(),
        history: Vec::new(),
    }
}

/// `file`'s first copy, the one the session opens, made where the file has none, as the
/// engine's `sidecar::log_xml` would make it.
pub fn copy_mut(file: &mut Edits) -> &mut VirtualCopy {
    if file.copies.is_empty() {
        file.copies.push(new_copy());
    }
    &mut file.copies[0]
}

/// One step of a virtual copy's history (decision 78).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// `apertrust:id`, 16 hex digits.
    pub id: String,
    /// `apertrust:when`, `apertrust:counter` and `apertrust:machine`; `None` where they
    /// cannot be read ([`Problem::StepClock`]), and then none is written.
    pub clock: Option<Clock>,
    /// `apertrust:source` by name: `you`, `auto`, `style`, `assistant` or `default`.
    pub source: String,
    pub note: Option<Note>,
    /// `apertrust:batch`, 16 hex digits.
    pub batch: Option<String>,
    /// `apertrust:entries`: each tool and operation it touched, with its whole state
    /// after it, in the step's order; none for a step holding the styles applied alone.
    pub entries: Vec<Entry>,
    /// `apertrust:styles`: the whole list of styles applied after it, newest first, where it
    /// changed the list or is a style's application's last step, empty where it emptied it;
    /// `None` where it left the list as it was and applied no style (decision 106).
    pub styles: Option<Vec<AppliedStyle>>,
}

/// What the styles applied record as a built-in style's file, before its id
/// (`builtin:lomo`): no file name of the person's holds a `:`, so it is never one
/// (decision 106).
pub const BUILT_IN_FILE: &str = "builtin:";

/// Whether the style applied `name` from `file` is the one applied `other` from
/// `other_file` (decisions 106 and 109): by file where either file is a built-in's,
/// `builtin:<id>`, the same style only where both files are the same, so a built-in applied
/// in another language is found and a person's style named as a built-in is never taken for
/// it; by name where neither is.
pub fn same_style((name, file): (&str, &str), (other, other_file): (&str, &str)) -> bool {
    if file.starts_with(BUILT_IN_FILE) || other_file.starts_with(BUILT_IN_FILE) {
        file == other_file
    } else {
        name == other
    }
}

/// A style applied to the photo, an item of a step's list (decision 106): its name as
/// applied, its file name in the styles folder then, and each tool it set, with that
/// tool's whole state before it and after it, as version 1 writes a tool's entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedStyle {
    /// `apertrust:name`.
    pub name: String,
    /// `apertrust:file`, a file name, never a path, since the folder differs from one
    /// computer to another.
    pub file: String,
    /// `apertrust:before`: each tool's state before the style, an entry with no values its
    /// reset state.
    pub before: Vec<Entry>,
    /// `apertrust:after`: each tool's state the style left, the same tools in the same
    /// order as `before`.
    pub after: Vec<Entry>,
}

/// What a step says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// `apertrust:noteMessage`, a message id, with its arguments by name and text, the
    /// fields of `apertrust:noteArgs` in [`ARG_NAMESPACE`], in the file's order.
    Message {
        id: String,
        args: Vec<(String, String)>,
    },
    /// `apertrust:note`, an assistant's or a script's own words.
    Text(String),
}

impl VirtualCopy {
    /// How many of its steps apply: up to the step its end names, none for an empty end,
    /// every step for an end that names none ([`Problem::End`]).
    pub fn applied(&self) -> usize {
        if self.end.is_empty() {
            return 0;
        }
        (self.history.iter())
            .position(|step| step.id == self.end)
            .map_or(self.history.len(), |at| at + 1)
    }

    /// Whether its edit holds anything, folded as text (`docs/history.md`, In the sidecar):
    /// some tool's or operation's last entry among the steps up to the end is not empty.
    pub fn edited(&self) -> bool {
        let mut last = std::collections::BTreeMap::new();
        for entry in self.history[..self.applied()]
            .iter()
            .flat_map(|step| &step.entries)
        {
            last.insert(entry.key(), entry.is_empty());
        }
        last.values().any(|empty| !empty)
    }
}

impl Edits {
    /// An empty file of version [`COPIES_VERSION`] for `build` to write.
    pub fn new(build: &str) -> Self {
        Edits {
            version: COPIES_VERSION,
            build: Some(build.to_owned()),
            photo: None,
            fingerprint: None,
            copies: Vec::new(),
            other: Vec::new(),
            problems: Vec::new(),
        }
    }

    /// A version above [`COPIES_VERSION`], which a newer Apertrust wrote: read as version 2
    /// lays it out, for viewing only (decision 43).
    pub fn newer(&self) -> Option<Newer> {
        (self.version > COPIES_VERSION).then_some(Newer::Version(self.version))
    }

    /// Whether any virtual copy's edit holds anything ([`VirtualCopy::edited`]), as the
    /// index counts a photo edited.
    pub fn edited(&self) -> bool {
        self.copies.iter().any(VirtualCopy::edited)
    }

    /// Its `xmpMM:PreservedFileName`, the camera name a copy Import named otherwise keeps,
    /// as darktable writes it (decision 85), where it holds one.
    pub fn preserved_file_name(&self) -> Option<String> {
        (self.other.iter())
            .find(|property| property.name.is(MEDIA_MANAGEMENT, "PreservedFileName"))
            .and_then(|property| property.node.as_str())
            .map(str::to_owned)
    }

    /// Reads an `.apxmp` file's XMP through the XMP layer, `modified` its modified time in
    /// milliseconds since 1970. A file of version 2 or above is read as version 2 lays it
    /// out. A file of version 1 or 0 is read as one virtual copy, [`FIRST_COPY`], number
    /// `0` with no name, its history a step of each of the file's entries, as a history step
    /// is one tool's (decision 78): tools first, then operations, each in id order
    /// whatever the file's order, as the engine's own reading orders them. The first step's
    /// id is the first 16 hex digits of the BLAKE3 hash of `xml`'s bytes and each next one
    /// more, so every machine reading the same file gives the same steps; several share a
    /// batch, the hash's next 16 hex digits, so one Undo takes the edit read back whole.
    /// Their clock is `modified` with counter 0 and machine [`MachineId::UNKNOWN`], also the
    /// copy's clock vector; source `you`, no note; the end the last step. A version 1 or 0
    /// file holding no entry reads as a copy with no step, its end empty.
    ///
    /// What cannot be read as written, a clock or a note, is read as far as it can be and
    /// told in [`Edits::problems`] (decision 48); a value missing elsewhere reads as empty
    /// text. The properties of other namespaces are kept ([`Edits::other`]); a property or
    /// field of Apertrust's own that this build does not know, any field in a copy or a step
    /// that it does not write, or an attribute the XMP layer keeps nothing of
    /// ([`Xmp::dropped`]), is a [`Problem::UnknownField`].
    pub fn parse(xml: &str, modified: u64) -> Result<Edits, SidecarError> {
        let xmp = Xmp::parse(xml)?;
        let version = version(&xmp)?;
        let (other, mut problems) = top_level(&xmp, version);
        // An attribute the XMP layer keeps nothing of would go at the next save.
        problems.extend((xmp.dropped.iter()).map(|name| Problem::UnknownField {
            place: "the file".to_owned(),
            field: format!("{}:{}", name.prefix, name.local),
        }));
        if version < COPIES_VERSION {
            // Every list, each read as the document reads it, is checked as a step's entries
            // are, so a field this build does not write makes the file view-only rather than
            // going at the next save.
            for property in &xmp.properties {
                let list = property.name.local.as_str();
                if property.name.namespace != NAMESPACE || !matches!(list, "tools" | "operations") {
                    continue;
                }
                let place = format!("the file's {list}");
                let node = &property.node;
                if !matches!(node.value, Value::Array(ArrayKind::Seq, _))
                    || !node.qualifiers.is_empty()
                {
                    problems.push(Problem::UnknownField {
                        place: place.clone(),
                        field: field_name(property),
                    });
                }
                entry_problems(node, &place, &mut problems);
            }
            let document = Document::from_xmp(&xmp, version);
            let mut edits = Edits::from_version_1(document, xml.as_bytes(), modified);
            (edits.other, edits.problems) = (other, problems);
            return Ok(edits);
        }
        let mut copies = Vec::new();
        for item in array_items(
            xmp.get(NAMESPACE, "copies"),
            ArrayKind::Seq,
            "the file",
            "copies",
            &mut problems,
        ) {
            let fields = struct_fields(item, "the file's copies", "copy", &mut problems);
            copies.push(read_copy(fields, &mut problems));
        }
        let mut text = |local: &str| {
            let node = xmp.get(NAMESPACE, local)?;
            if let Value::Simple(text) = &node.value
                && node.qualifiers.is_empty()
            {
                Some(text.clone())
            } else {
                problems.push(Problem::UnknownField {
                    place: "the file".to_owned(),
                    field: format!("apertrust:{local}"),
                });
                None
            }
        };
        let photo = text("photo");
        let fingerprint = text("fingerprint");
        Ok(Edits {
            version,
            build: build(&xmp),
            photo,
            fingerprint,
            copies,
            other,
            problems,
        })
    }

    /// A version 1 or 0 document, of the file `bytes` modified at `modified`, as one
    /// virtual copy ([`Edits::parse`]).
    fn from_version_1(document: Document, bytes: &[u8], modified: u64) -> Edits {
        let mut copy = VirtualCopy {
            id: FIRST_COPY.to_owned(),
            number: "0".to_owned(),
            name: String::new(),
            name_clock: None,
            end: String::new(),
            clocks: Vec::new(),
            fields: Vec::new(),
            history: Vec::new(),
        };
        if !document.entries.is_empty() {
            // BLAKE3 itself, not the index's (layer 3), as the text layer calls nothing above
            // it (decision 54); the same hash as `index::hash`, which the engine's reading uses.
            let hash = *blake3::hash(bytes).as_bytes();
            let bits = |at: usize| u64::from_be_bytes(hash[at..at + 8].try_into().expect("8"));
            let clock = Clock::at(modified, None, MachineId::UNKNOWN);
            let mut entries = document.entries;
            // Stable, so a tool written twice keeps its order, the later one folding last.
            entries.sort_by(|a, b| a.key().cmp(&b.key()));
            let batch = (entries.len() > 1).then(|| format!("{:016x}", bits(8)));
            for (index, entry) in entries.into_iter().enumerate() {
                copy.history.push(Step {
                    id: format!("{:016x}", bits(0).wrapping_add(index as u64)),
                    clock: Some(clock),
                    source: YOU.to_owned(),
                    note: None,
                    batch: batch.clone(),
                    entries: vec![entry],
                    styles: None,
                });
            }
            copy.end = copy
                .history
                .last()
                .map(|step| step.id.clone())
                .unwrap_or_default();
            copy.clocks.push(clock);
        }
        Edits {
            version: document.version,
            build: document.build,
            photo: None,
            fingerprint: None,
            copies: vec![copy],
            other: Vec::new(),
            problems: Vec::new(),
        }
    }

    /// The file as XMP, in a layout that never varies, so a file read and written back is
    /// the same bytes: its version, at least [`COPIES_VERSION`], the photo's name and
    /// fingerprint where it has them, and its copies in their order, each step's fields in
    /// the order the module's documentation shows, each clock vector in the order of its
    /// machine ids. `x:xmptk` records [`Edits::build`], which a file read keeps as the
    /// build that wrote it: the caller sets its own before writing.
    pub fn to_xml(&self) -> String {
        let mut properties = vec![own(
            "version",
            &self.version.max(COPIES_VERSION).to_string(),
        )];
        for (local, text) in [("photo", &self.photo), ("fingerprint", &self.fingerprint)] {
            if let Some(text) = text {
                properties.push(own(local, text));
            }
        }
        properties.push(Property::new(
            Name::new("apertrust", NAMESPACE, "copies"),
            Node::array(ArrayKind::Seq, self.copies.iter().map(copy_node).collect()),
        ));
        properties.extend(self.other.iter().cloned());
        xmp(
            self.build.as_deref(),
            vec![Namespace::new("arg", ARG_NAMESPACE)],
            properties,
        )
        .to_xml()
    }
}

/// The top-level properties of other namespaces, kept, and a problem for each of
/// Apertrust's own that a file of `version` does not hold.
fn top_level(xmp: &Xmp, version: u32) -> (Vec<Property>, Vec<Problem>) {
    let own: &[&str] = if version < COPIES_VERSION {
        &["version", "tools", "operations"]
    } else {
        &["version", "photo", "fingerprint", "copies"]
    };
    let mut other = Vec::new();
    let mut problems = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for property in &xmp.properties {
        if property.name.namespace != NAMESPACE {
            other.push(property.clone());
        } else if !own.contains(&property.name.local.as_str())
            || (version >= COPIES_VERSION && !seen.insert(property.name.local.as_str()))
        {
            problems.push(Problem::UnknownField {
                place: "the file".to_owned(),
                field: field_name(property),
            });
        }
    }
    plain_fields(&xmp.properties, &["version"], "the file", &mut problems);
    (other, problems)
}

/// A field's name as a problem tells it: its prefix and local name.
fn field_name(field: &Property) -> String {
    format!("{}:{}", field.name.prefix, field.name.local)
}

/// A problem for each of `fields` that is not one of Apertrust's own `known` fields, at
/// `place`: a save would drop it.
fn unknown_fields(
    fields: &[Property],
    known: &[&str],
    place: impl Fn() -> String,
    problems: &mut Vec<Problem>,
) {
    let mut seen = std::collections::HashSet::new();
    for field in fields {
        let own = field.name.namespace == NAMESPACE;
        if !own
            || !known.contains(&field.name.local.as_str())
            || !seen.insert(field.name.local.as_str())
        {
            problems.push(Problem::UnknownField {
                place: place(),
                field: field_name(field),
            });
        }
    }
}

/// Scalar fields must keep the exact plain-text shape this writer emits.
fn plain_fields(fields: &[Property], names: &[&str], place: &str, problems: &mut Vec<Problem>) {
    for field in fields {
        if field.name.namespace == NAMESPACE
            && names.contains(&field.name.local.as_str())
            && (!matches!(field.node.value, Value::Simple(_)) || !field.node.qualifiers.is_empty())
        {
            problems.push(Problem::UnknownField {
                place: place.to_owned(),
                field: field_name(field),
            });
        }
    }
}

/// The `.apxmp` of a copy Import names `photo`, otherwise than its source's camera name,
/// `camera` (decision 85): the source's, `xml`, with `xmpMM:PreservedFileName` holding
/// `camera`, as darktable writes it, where it holds none, its own kept where it does, and
/// its `apertrust:photo` naming `photo` where it holds one, everything else as the XMP layer
/// read it from its bytes, UTF-8 or UTF-16, the build that wrote it included; or,
/// where the source has none, a new one of version [`COPIES_VERSION`] by `build`, naming
/// `photo`, with no copy, holding the camera name alone. A source's that is no XMP is an
/// error, and its bytes are the caller's to keep. `None` where its `apertrust:photo` is no
/// plain text or it holds an attribute the XMP layer keeps nothing of ([`Xmp::dropped`]),
/// each of which opens the photo for viewing only, which a copy may neither drop nor
/// rename.
pub fn preserving(
    xml: Option<&[u8]>,
    camera: &str,
    photo: &str,
    build: &str,
) -> Result<Option<String>, crate::xmp::Error> {
    let preserved = Property::simple(
        Name::new("xmpMM", MEDIA_MANAGEMENT, "PreservedFileName"),
        camera,
    );
    let Some(xml) = xml else {
        let mut edits = Edits::new(build);
        edits.photo = Some(photo.to_owned());
        edits.other.push(preserved);
        return Ok(Some(edits.to_xml()));
    };
    let mut xmp = Xmp::parse_bytes(xml)?;
    if !xmp.dropped.is_empty() {
        return Ok(None);
    }
    if xmp.get(MEDIA_MANAGEMENT, "PreservedFileName").is_none() {
        xmp.set(preserved);
    }
    match xmp.get(NAMESPACE, "photo") {
        Some(node) if !matches!(node.value, Value::Simple(_)) || !node.qualifiers.is_empty() => {
            return Ok(None);
        }
        Some(_) => xmp.set(own("photo", photo)),
        None => {}
    }
    Ok(Some(xmp.to_xml()))
}

/// Reads the `.apxmp` at `path` as [`Edits`] ([`Edits::parse`]), with its modified time,
/// 0 where the system gives none.
pub fn read_edits(path: &Path) -> Result<Edits, SidecarError> {
    let xml = std::fs::read_to_string(path)?;
    let modified = std::fs::metadata(path)?
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        });
    Edits::parse(&xml, modified)
}

/// The node of the field `local` of Apertrust's namespace among `fields`.
fn own_node<'a>(fields: &'a [Property], local: &str) -> Option<&'a Node> {
    fields
        .iter()
        .find(|field| field.name.is(NAMESPACE, local))
        .map(|field| &field.node)
}

/// Checks the exact array shape this writer emits; unsupported data makes it view-only.
fn array_items<'a>(
    node: Option<&'a Node>,
    kind: ArrayKind,
    place: &str,
    field: &str,
    problems: &mut Vec<Problem>,
) -> &'a [Node] {
    let Some(node) = node else { return &[] };
    if !matches!(&node.value, Value::Array(found, _) if *found == kind)
        || !node.qualifiers.is_empty()
    {
        problems.push(Problem::UnknownField {
            place: place.to_owned(),
            field: format!("apertrust:{field}"),
        });
    }
    node.items().unwrap_or_default()
}

fn struct_fields<'a>(
    node: &'a Node,
    place: &str,
    field: &str,
    problems: &mut Vec<Problem>,
) -> &'a [Property] {
    if node.fields().is_none() || !node.qualifiers.is_empty() {
        problems.push(Problem::UnknownField {
            place: place.to_owned(),
            field: field.to_owned(),
        });
    }
    node.fields().unwrap_or_default()
}

/// A virtual copy from its struct's fields, what cannot be read added to `problems`.
fn read_copy(fields: &[Property], problems: &mut Vec<Problem>) -> VirtualCopy {
    let text = |local: &str| own_field(fields, local).unwrap_or_default().to_owned();
    let id = text("id");
    let known = [
        "id",
        "number",
        "name",
        "end",
        "clocks",
        "nameClock",
        "fields",
        "history",
    ];
    unknown_fields(fields, &known, || format!("copy {id}"), problems);
    let mut clocks = Vec::new();
    // Whether every clock of the vector reads, so the steps' clocks can be held to it.
    let mut whole = true;
    let place = format!("copy {id}");
    plain_fields(fields, &["id", "number", "name", "end"], &place, problems);
    for item in array_items(
        own_node(fields, "clocks"),
        ArrayKind::Bag,
        &place,
        "clocks",
        problems,
    ) {
        let fields = struct_fields(item, &place, "clock", problems);
        unknown_fields(
            fields,
            &[clock::WHEN, clock::COUNTER, clock::MACHINE],
            || place.clone(),
            problems,
        );
        plain_fields(
            fields,
            &[clock::WHEN, clock::COUNTER, clock::MACHINE],
            &place,
            problems,
        );
        match read_clock(fields) {
            Ok(clock) => clocks.push(clock),
            Err(error) => {
                whole = false;
                problems.push(Problem::VectorClock {
                    copy: id.clone(),
                    error,
                });
            }
        }
    }
    // The name's clock, a struct of a clock's three fields; one that cannot be read is the
    // name's problem, as a field's is, and the name is read with none.
    let name_clock = own_node(fields, "nameClock").and_then(|node| {
        let read = node
            .fields()
            .filter(|_| node.qualifiers.is_empty())
            .filter(|fields| {
                let mut odd = Vec::new();
                let three = [clock::WHEN, clock::COUNTER, clock::MACHINE];
                unknown_fields(fields, &three, String::new, &mut odd);
                plain_fields(fields, &three, "", &mut odd);
                odd.is_empty()
            })
            .and_then(|fields| read_clock(fields).ok());
        if read.is_none() {
            problems.push(Problem::Field {
                copy: id.clone(),
                field: fields::COPY_NAME.to_owned(),
                what: "a clock that cannot be read",
            });
        }
        read
    });
    let entries = (own_node(fields, "fields"))
        .map(|node| fields::read(node, &id, problems))
        .unwrap_or_default();
    let history = array_items(
        own_node(fields, "history"),
        ArrayKind::Seq,
        &place,
        "history",
        problems,
    )
    .iter()
    .map(|item| {
        let fields = struct_fields(item, &place, "step", problems);
        read_step(fields, &id, problems)
    })
    .collect();
    let copy = VirtualCopy {
        number: text("number"),
        name: text("name"),
        name_clock,
        end: text("end"),
        id,
        clocks,
        fields: entries,
        history,
    };
    if !copy.end.is_empty() && copy.history.iter().all(|step| step.id != copy.end) {
        problems.push(Problem::End {
            copy: copy.id.clone(),
            end: copy.end.clone(),
        });
    }
    let mut seen = std::collections::HashSet::new();
    let covered = |clock: &Clock| {
        (copy.clocks.iter()).any(|kept| kept.machine == clock.machine && kept >= clock)
    };
    for step in &copy.history {
        if !seen.insert(step.id.as_str()) {
            problems.push(Problem::DuplicateStep {
                copy: copy.id.clone(),
                step: step.id.clone(),
            });
        }
        if whole && step.clock.as_ref().is_some_and(|clock| !covered(clock)) {
            problems.push(Problem::ClockPastVector {
                copy: copy.id.clone(),
                step: step.id.clone(),
            });
        }
    }
    // A field's clock, and the name's, held to the vector as a step's is, its value still
    // read to be shown.
    let name = (fields::COPY_NAME, &copy.name_clock);
    let entries = copy
        .fields
        .iter()
        .map(|entry| (entry.field.as_str(), &entry.clock));
    for (field, clock) in std::iter::once(name).chain(entries) {
        if whole && clock.as_ref().is_some_and(|clock| !covered(clock)) {
            problems.push(Problem::Field {
                copy: copy.id.clone(),
                field: field.to_owned(),
                what: "a clock past its copy's clock vector",
            });
        }
    }
    copy
}

/// A clock from the three fields of a struct ([`Clock::from_fields`]).
fn read_clock(fields: &[Property]) -> Result<Clock, ClockError> {
    let text = |local: &str| own_field(fields, local).unwrap_or_default();
    Clock::from_fields(
        text(clock::WHEN),
        text(clock::COUNTER),
        text(clock::MACHINE),
    )
}

/// A step of the copy `copy` from its struct's fields, what cannot be read added to
/// `problems`.
fn read_step(fields: &[Property], copy: &str, problems: &mut Vec<Problem>) -> Step {
    let text = |local: &str| own_field(fields, local).map(str::to_owned);
    let id = text("id").unwrap_or_default();
    let (copy, step) = (copy.to_owned(), id.clone());
    let known = [
        "id",
        clock::WHEN,
        clock::COUNTER,
        clock::MACHINE,
        "source",
        "note",
        "noteMessage",
        "batch",
        "noteArgs",
        "entries",
        "styles",
    ];
    let place = format!("step {step} of copy {copy}");
    unknown_fields(fields, &known, || place.clone(), problems);
    plain_fields(
        fields,
        &[
            "id",
            "source",
            "batch",
            clock::WHEN,
            clock::COUNTER,
            clock::MACHINE,
        ],
        &place,
        problems,
    );
    let (source, batch) = (text("source").unwrap_or_default(), text("batch"));
    // What the engine reads as numbers and names, which it could not write back as read.
    if !is_hex_id(&id) {
        problems.push(Problem::StepId {
            copy: copy.clone(),
            step: step.clone(),
        });
    }
    if let Some(batch) = batch.as_ref().filter(|batch| !is_hex_id(batch)) {
        problems.push(Problem::Batch {
            copy: copy.clone(),
            step: step.clone(),
            batch: batch.clone(),
        });
    }
    if !SOURCES.contains(&source.as_str()) {
        problems.push(Problem::Source {
            copy: copy.clone(),
            step: step.clone(),
            name: source.clone(),
        });
    }
    // The text fields of `arg:`; anything else, which a save would drop, is a problem.
    let args = own_node(fields, "noteArgs").map(|node| {
        let mut args = Vec::new();
        let mut odd = node.fields().is_none() || !node.qualifiers.is_empty();
        for field in node.fields().unwrap_or_default() {
            match &field.node.value {
                Value::Simple(text)
                    if field.name.namespace == ARG_NAMESPACE
                        && field.node.qualifiers.is_empty() =>
                {
                    args.push((field.name.local.clone(), text.clone()));
                }
                _ => odd = true,
            }
        }
        if odd {
            problems.push(Problem::NoteArguments {
                copy: copy.clone(),
                step: step.clone(),
            });
        }
        args
    });
    let clock = match read_clock(fields) {
        Ok(clock) => Some(clock),
        Err(error) => {
            problems.push(Problem::StepClock {
                copy: copy.clone(),
                step: step.clone(),
                error,
            });
            None
        }
    };
    // A note's field as plain text; one that is not, a struct, an array, a resource or a
    // qualified text, which a save would change or drop, is a problem and read as absent.
    let mut note_text = |local: &str| {
        let node = own_node(fields, local)?;
        match &node.value {
            Value::Simple(text) if node.qualifiers.is_empty() => Some(text.clone()),
            _ => {
                problems.push(Problem::UnreadableNote {
                    copy: copy.clone(),
                    step: step.clone(),
                    field: local.to_owned(),
                });
                None
            }
        }
    };
    let (message, words) = (note_text("noteMessage"), note_text("note"));
    let styles = (own_node(fields, "styles"))
        .map(|node| read_styles(node, (copy.as_str(), step.as_str()), &place, problems));
    let note = match (message, words) {
        (Some(message), words) => {
            if words.is_some() {
                problems.push(Problem::TwoNotes { copy, step });
            }
            Some(Note::Message {
                id: message,
                args: args.unwrap_or_default(),
            })
        }
        (None, words) => {
            if args.is_some() {
                problems.push(Problem::ArgumentsWithoutMessage { copy, step });
            }
            words.map(Note::Text)
        }
    };
    Step {
        id,
        clock,
        source,
        note,
        batch,
        entries: own_node(fields, "entries")
            .map(|node| {
                // An `rdf:Seq` alone, as written: anything else, as text or a struct, reads as
                // no entry, which a save would drop.
                let seq = matches!(node.value, Value::Array(ArrayKind::Seq, _));
                if !seq || !node.qualifiers.is_empty() {
                    problems.push(Problem::UnknownField {
                        place: place.clone(),
                        field: "apertrust:entries".to_owned(),
                    });
                }
                entry_problems(node, &place, problems);
                read_entries(node)
            })
            .unwrap_or_default(),
        styles,
    }
}

/// The styles applied a step's `apertrust:styles` holds, `copy` and `step` naming the step
/// and `place` where it is, what cannot be read added to `problems` (decision 106): a list
/// that is no `rdf:Seq`, a field of an item a save would drop, and what in an entry it
/// would, as for `apertrust:entries`; and, as [`Problem::AppliedStyle`], an item that is no
/// struct, which is left out, one lacking its name or file, or its before or after, a
/// before and an after that are not the same tools' entries in the same order, and the same
/// style twice in the list, by name, or by file for a built-in ([`same_style`]).
fn read_styles(
    node: &Node,
    (copy, step): (&str, &str),
    place: &str,
    problems: &mut Vec<Problem>,
) -> Vec<AppliedStyle> {
    let problem = |what| Problem::AppliedStyle {
        copy: copy.to_owned(),
        step: step.to_owned(),
        what,
    };
    let place = format!("the styles of {place}");
    let mut list = Vec::new();
    for item in array_items(Some(node), ArrayKind::Seq, &place, "styles", problems) {
        let Some(fields) = item.fields().filter(|_| item.qualifiers.is_empty()) else {
            problems.push(problem("an item that is no struct"));
            continue;
        };
        let known = ["name", "file", "before", "after"];
        unknown_fields(fields, &known, || place.clone(), problems);
        plain_fields(fields, &["name", "file"], &place, problems);
        let mut entries = |local: &str| {
            let node = own_node(fields, local)?;
            array_items(Some(node), ArrayKind::Seq, &place, local, problems);
            entry_problems(node, &place, problems);
            Some(read_entries(node))
        };
        let (before, after) = (entries("before"), entries("after"));
        // Both written, empty or not: one missing a save would add.
        let missing = before.is_none() || after.is_none();
        let text = |local: &str| own_field(fields, local).unwrap_or_default().to_owned();
        let style = AppliedStyle {
            name: text("name"),
            file: text("file"),
            before: before.unwrap_or_default(),
            after: after.unwrap_or_default(),
        };
        if style.name.is_empty() || style.file.is_empty() {
            problems.push(problem("a style with no name or file"));
        }
        if missing {
            problems.push(problem("a style with no before or after"));
        }
        // Each entry a tool's, the same tools in the same order on both sides.
        let tools = |entries: &[Entry]| -> Option<Vec<String>> {
            (entries.iter())
                .map(|entry| match entry {
                    Entry::Tool { tool, .. } => Some(tool.clone()),
                    Entry::Operation { .. } => None,
                })
                .collect()
        };
        match (tools(&style.before), tools(&style.after)) {
            (Some(before), Some(after)) if before == after => {}
            _ => problems.push(problem("a before and an after that are not the same tools")),
        }
        let same =
            |kept: &AppliedStyle| same_style((&kept.name, &kept.file), (&style.name, &style.file));
        if list.iter().any(same) {
            problems.push(problem("a style twice"));
        }
        list.push(style);
    }
    list
}

/// A problem for what in a step's `apertrust:entries`, at `place`, a save would drop, by the
/// kind of entry the text layer reads each as ([`Entry`]): an item that is no entry, with
/// no tool's or operation's name, or both; and in a tool's entry a field other than its
/// `tool`, `toolVersion`, `enabled`, `kept`, `auto` and `control:` fields, in an
/// operation's a field other than its `operation`, `schema` and `param:` fields, of
/// Apertrust's namespace or any other, as a newer build's, one that is no plain text, or
/// one of its own the entry holds twice.
pub(crate) fn entry_problems(node: &Node, place: &str, problems: &mut Vec<Problem>) {
    const TOOL: [&str; 5] = ["tool", "toolVersion", "enabled", "kept", "auto"];
    const OPERATION: [&str; 2] = ["operation", "schema"];
    let unknown = |field: &str| Problem::UnknownField {
        place: place.to_owned(),
        field: field.to_owned(),
    };
    for item in node.items().unwrap_or_default() {
        // A qualifier on the item reaches no entry, so a save would drop it.
        if !item.qualifiers.is_empty() {
            problems.push(unknown("an entry with a qualifier"));
            continue;
        }
        let Some(fields) = item.fields() else {
            problems.push(unknown("an item that is no entry"));
            continue;
        };
        let named = |local: &str| own_field(fields, local).is_some_and(|name| !name.is_empty());
        let (known, values): (&[&str], &str) = match (named("tool"), named("operation")) {
            (true, false) => (&TOOL, CONTROL_NAMESPACE),
            (false, true) => (&OPERATION, PARAM_NAMESPACE),
            (true, true) => {
                problems.push(unknown("an entry naming both a tool and an operation"));
                continue;
            }
            (false, false) => {
                problems.push(unknown("an item that is no entry"));
                continue;
            }
        };
        // Each of its own fields once, Apertrust's and its `control:` or `param:` values: the
        // reader keeps one of a repeated field's values and a save drops the rest. An
        // operation's schema is a whole number, or the reader drops it.
        let mut seen = Vec::new();
        for field in fields {
            let plain =
                matches!(field.node.value, Value::Simple(_)) && field.node.qualifiers.is_empty();
            let namespace = field.name.namespace.as_str();
            let local = field.name.local.as_str();
            let own = namespace == NAMESPACE && known.contains(&local);
            let kept = own || namespace == values;
            let repeated = kept && seen.contains(&(namespace, local));
            let schema = own
                && local == "schema"
                && field
                    .node
                    .as_str()
                    .is_none_or(|text| text.trim().parse::<u32>().is_err());
            if kept {
                seen.push((namespace, local));
            }
            if !plain || !kept || repeated || schema {
                problems.push(unknown(&field_name(field)));
            }
        }
    }
}

/// A clock's three fields, [`Clock::fields`], as properties of Apertrust's namespace.
fn clock_fields(clock: &Clock) -> impl Iterator<Item = Property> {
    clock
        .fields()
        .into_iter()
        .map(|(local, text)| own(local, &text))
}

/// A virtual copy as a struct: its id, number, name and end, its clock vector, its name's
/// clock where it has one, its fields where it has any, and its history.
fn copy_node(copy: &VirtualCopy) -> Node {
    let list = |local: &str, kind, items| {
        Property::new(
            Name::new("apertrust", NAMESPACE, local),
            Node::array(kind, items),
        )
    };
    let mut sorted: Vec<&Clock> = copy.clocks.iter().collect();
    sorted.sort_by_key(|clock| clock.machine);
    let clocks = sorted
        .into_iter()
        .map(|clock| Node::structure(clock_fields(clock).collect()))
        .collect();
    let mut fields = vec![
        own("id", &copy.id),
        own("number", &copy.number),
        own("name", &copy.name),
        own("end", &copy.end),
        list("clocks", ArrayKind::Bag, clocks),
    ];
    if let Some(clock) = &copy.name_clock {
        fields.push(Property::new(
            Name::new("apertrust", NAMESPACE, "nameClock"),
            Node::structure(clock_fields(clock).collect()),
        ));
    }
    if !copy.fields.is_empty() {
        fields.push(Property::new(
            Name::new("apertrust", NAMESPACE, "fields"),
            fields::node(&copy.fields),
        ));
    }
    fields.push(list(
        "history",
        ArrayKind::Seq,
        copy.history.iter().map(step_node).collect(),
    ));
    Node::structure(fields)
}

/// A step as a struct: its id, clock, source, note and batch, then its note's arguments
/// where it has any, then its entries, then the styles applied where it holds them.
fn step_node(step: &Step) -> Node {
    let mut fields = vec![own("id", &step.id)];
    fields.extend(step.clock.iter().flat_map(clock_fields));
    fields.push(own("source", &step.source));
    let mut args = None;
    match &step.note {
        Some(Note::Text(text)) => fields.push(own("note", text)),
        Some(Note::Message { id, args: given }) => {
            fields.push(own("noteMessage", id));
            args = (!given.is_empty()).then_some(given);
        }
        None => {}
    }
    if let Some(batch) = &step.batch {
        fields.push(own("batch", batch));
    }
    if let Some(args) = args {
        let args = args
            .iter()
            .map(|(name, text)| Property::simple(Name::new("arg", ARG_NAMESPACE, name), text))
            .collect();
        fields.push(Property::new(
            Name::new("apertrust", NAMESPACE, "noteArgs"),
            Node::structure(args),
        ));
    }
    fields.push(Property::new(
        Name::new("apertrust", NAMESPACE, "entries"),
        entry_list(&step.entries),
    ));
    if let Some(styles) = &step.styles {
        fields.push(Property::new(
            Name::new("apertrust", NAMESPACE, "styles"),
            Node::array(ArrayKind::Seq, styles.iter().map(style_node).collect()),
        ));
    }
    Node::structure(fields)
}

/// A style applied as a struct: its name and file, then its tools' entries before it and
/// after it.
fn style_node(style: &AppliedStyle) -> Node {
    let entries = |local: &str, entries: &[Entry]| {
        Property::new(
            Name::new("apertrust", NAMESPACE, local),
            entry_list(entries),
        )
    };
    Node::structure(vec![
        own("name", &style.name),
        own("file", &style.file),
        entries("before", &style.before),
        entries("after", &style.after),
    ])
}
