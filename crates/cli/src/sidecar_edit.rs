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

//! The edit saved beside a photo, `FILE.apxmp`, as several commands share it: read as far
//! as this build can, its numbers brought inside the photo's ranges, the instances it
//! renders, and written back only over the file as it was read.

use std::path::Path;

use anyhow::{Context, Result, bail};
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::history::{Clock, Log, MachineId, advance, latest};
use apertrust_engine::pipeline::Instance;
use apertrust_engine::{raw, sidecar};
use apertrust_plugin::{ImageContext, Operation};
use apertrust_tools::processing::dynamic_range::Method;
use apertrust_tools::{Base, ProcessingTool};

use crate::{OPERATIONS, TOOLS};

/// The edit saved beside the photo (`sidecar`), read as far as this build can (a newer
/// Apertrust's too, decision 43), or none.
pub(crate) fn saved(
    photo: &Path,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Result<Option<sidecar::Loaded>> {
    let path = sidecar::path_for(photo);
    if !path.exists() {
        return Ok(None);
    }
    let loaded = sidecar::read(&path, operations, tools, apertrust_tools::RETIRED)
        .with_context(|| format!("reading {}", path.display()))?;
    tracing::debug!(target: "pipe", "read {}", apertrust_base::fs::file_name(&path));
    Ok(Some(loaded))
}

/// Refuses a change of the edit beside `photo`, writing nothing, where the photo is on a
/// camera card, which opens for viewing only whatever its edit holds (decision 85).
pub(crate) fn refuse_on_card(photo: &Path) -> Result<()> {
    match sidecar::ViewOnly::on_card(photo) {
        Some(card) => Err(card).with_context(|| format!("not changing {}", photo.display())),
        None => Ok(()),
    }
}

/// The edit `export` and `preview` render: what this build reads of the one saved beside
/// the photo, the warnings logged, or, with none or one holding no step, a photo only
/// rated, a photo with no edit's, on `method`, the Default tone mapper's
/// ([`sidecar::starting_edit`], decision 142); and whether a newer Apertrust wrote it,
/// which is rendered as it was (decision 43).
pub(crate) fn saved_edit(
    photo: &Path,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    method: Method,
) -> Result<(Edit, bool)> {
    let loaded = saved(photo, operations, tools)?;
    let newer = (loaded.as_ref()).is_some_and(|loaded| loaded.view_only().is_some());
    Ok((sidecar::starting_edit(loaded.as_ref(), method), newer))
}

/// The photo's image context, which a control's default, a choice's options and a tool's
/// follow writes read, from its metadata alone, as the session reads it as the photo
/// opens, in milliseconds.
pub(crate) fn image_of(photo: &Path) -> Result<ImageContext, apertrust_raw::Error> {
    let (raw, _) = apertrust_raw::RawFile::open(photo)?.metadata()?;
    Ok(raw::image_context(&raw))
}

/// Brings a saved edit's numbers inside the ranges its tools' values give on `image`, its
/// operations' defaults `base` (decision 30), each with a warning. Never for an edit a
/// newer Apertrust wrote, which is rendered as it was, as the session shows it (decision 43).
pub(crate) fn clamp_read(
    edit: &mut Edit,
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
    base: &Base,
) {
    for warning in edit.clamp_read(tools, image, base) {
        tracing::warn!(target: "pipe", "{warning}");
    }
}

/// The instances `edit` renders on `image` over `base` (`edit::instances_over`), less those
/// left out.
pub(crate) fn instances(
    edit: &Edit,
    (image, base): (&ImageContext, &Base),
    skips: &[String],
) -> Result<Vec<Instance<'static>>> {
    for id in skips {
        if apertrust_operations::operation(id).is_none() {
            bail!("no operation {id}");
        }
    }
    // A tool whose binding fails is an error here: an export renders the edit as it
    // is, or not at all.
    let mut instances = edit::instances_over(edit, OPERATIONS, TOOLS, image, base).all()?;
    instances.retain(|instance| {
        !skips
            .iter()
            .any(|id| id == instance.operation.manifest().id)
    });
    Ok(instances)
}

/// A file's size, modified time and the BLAKE3 hash of its bytes, `None` where there is none:
/// what tells `edit` another program wrote it after it was read, one that kept the size and
/// set the time back among them ([`sidecar::FileStamp`]).
pub(crate) type Stamp = Option<sidecar::FileStamp>;

pub(crate) fn stamp(path: &Path) -> Result<Stamp> {
    // No file is a stamp of its own; one that is there but cannot be read stops `edit`,
    // which never writes over what it could not read.
    sidecar::FileStamp::read(path).with_context(|| format!("reading {}", path.display()))
}

/// Writes `bytes` to the file at `path` through the safe write where it still has the stamp
/// `read`, as it was read, and again just before the rename
/// ([`apertrust_base::fs::write_if`]): whether it wrote, `false` where another program
/// changed the file meanwhile, and an error, writing nothing, where a file is there that
/// cannot be read.
fn write_if_unchanged(path: &Path, read: Stamp, bytes: &[u8]) -> Result<bool> {
    if stamp(path)? != read {
        return Ok(false);
    }
    let still = || -> std::io::Result<bool> { Ok(sidecar::FileStamp::read(path)? == read) };
    let written = apertrust_base::fs::write_if(path, bytes, still)
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(written.is_some())
}

/// Writes `log`, with its copy's clock vector `clocks`, into `file`, the sidecar beside
/// `photo` as read, with the photo's name and fingerprint, as version 2, where the sidecar
/// still has the stamp `read`: whether it wrote, as [`write_if_unchanged`]. darktable's
/// fields copied into a first sidecar take a clock of their own, after the log's, as the
/// session's first write gives them (decision 51).
pub(crate) fn write_history(
    photo: &Path,
    read: Stamp,
    mut file: sidecar::Edits,
    (log, clocks): (&Log, &[Clock]),
    (operations, tools): (&[&dyn Operation], &[&dyn ProcessingTool]),
) -> Result<bool> {
    let path = sidecar::path_for(photo);
    file.photo = Some(apertrust_base::fs::file_name(photo).into_owned());
    if let Ok(fingerprint) = sidecar::read_fingerprint(photo) {
        file.fingerprint = Some(fingerprint);
    }
    let mut clocks = clocks.to_vec();
    let machine = MachineId::current();
    let last = latest(
        (log.steps().iter().map(|step| &step.clock)).chain(&clocks),
        machine,
    );
    apertrust_library::darktable::stamp_darktable(&mut file, || {
        let clock = Clock::now(last.as_ref(), machine);
        advance(&mut clocks, clock);
        clock
    });
    let build = apertrust_base::program!().version;
    let xml = sidecar::log_xml(&file, log, &clocks, (operations, tools), build);
    write_if_unchanged(&path, read, xml.as_bytes())
}

#[cfg(test)]
mod tests;
