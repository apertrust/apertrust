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

//! `edit`: a change of the edit saved beside a raw, `FILE.apxmp`, added to its history, a
//! step of each tool it writes, then the edit shown (`docs/history.md`, The CLI).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::history::{
    Change, Clock, Defaults, Entry, Log, MachineId, Note, StepSource, Wrote, advance, latest,
};
use apertrust_engine::{session, sidecar};
use apertrust_plugin::{ImageContext, Operation};
use apertrust_tools::processing::dynamic_range::Method;
use apertrust_tools::{Base, Mark, ProcessingTool, ToolValues};

use crate::set_flags::{ControlSet, SetFlags, read_sets, set_controls, set_params, tell_fell_back};
use crate::sidecar_edit::{clamp_read, image_of, refuse_on_card, saved, stamp, write_history};

/// `edit FILE` and the changes its flags make.
#[derive(Debug, clap::Args)]
pub struct Args {
    pub file: PathBuf,
    #[command(flatten)]
    pub flags: SetFlags,
    /// The change's note, in your own words, stored as written: `history` lists it
    /// beside each step the change makes. Not used where nothing changes.
    #[arg(long, value_name = "TEXT", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub note: Option<String>,
    /// Return a control to its default for the image, no longer kept; repeat for
    /// more.
    #[arg(long = "reset", value_name = "TOOL.CONTROL")]
    pub resets: Vec<String>,
    /// Return a parameter `--param` sets to its default for the image; repeat for
    /// more.
    #[arg(long = "reset-param", value_name = "OPERATION.PARAMETER")]
    pub param_resets: Vec<String>,
    /// Turn a tool on, with the values it kept and its defaults for the rest, as its
    /// header's rocker in the app does; repeat for more. A tool always on, as
    /// demosaic, is refused.
    #[arg(long = "enable", value_name = "TOOL")]
    pub enables: Vec<String>,
    /// Turn a tool off, keeping its values for when it is turned on again; repeat for
    /// more. A tool always on, as demosaic, is refused.
    #[arg(long = "disable", value_name = "TOOL")]
    pub disables: Vec<String>,
    /// Start from a new photo's edit, nothing set but Dynamic Range's method, the
    /// Default tone mapper's. The saved edit is still read first, and one
    /// this build cannot read, or a newer Apertrust's, is refused and left as it is;
    /// delete `FILE.apxmp` to start over.
    #[arg(long)]
    pub clear: bool,
}

/// `--reset TOOL.CONTROL`, on the photo `image`, with its tool's follow writes, as a
/// change to the default, then bringing back inside its range a number the reset's move of
/// a range leaves outside (decision 30), as the session's `ResetControl` does, its tool
/// handed the stage it reads as the session hands it (`session::for_tool`).
fn reset_control(
    edit: &mut Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    reset: &str,
    (image, base): (&ImageContext, &Base),
) -> Result<()> {
    let (id, name) = reset.split_once('.').context("expected TOOL.CONTROL")?;
    let tool = edit::tool(tools, id)?;
    let before = edit.clone();
    let staged = &session::for_tool(tool, edit, tools, operations, image, base);
    edit.reset_control(tool, name)?;
    let fell = edit.follow(&before, tool, edit::written(tool, name), staged, base)?;
    tell_fell_back(edit, tool, &fell);
    edit.clamp(&before, tools, image, base)?;
    Ok(())
}

/// `--reset-param OPERATION.PARAMETER`.
fn reset_param(
    edit: &mut Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    reset: &str,
) -> Result<()> {
    let (id, name) = reset
        .split_once('.')
        .context("expected OPERATION.PARAMETER")?;
    edit.reset_param(operations, tools, id, name)?;
    Ok(())
}

/// The edit as lines to show: each tool it touches, then each operation it sets a
/// parameter of. A switched tool on with no control to show reads `<tool>: on`
/// (decision 32); a tool turned off reads `<tool>: off`, the values it keeps after it, and
/// one on by default turned off at its defaults `<tool>: off` alone (decision 115).
fn describe(
    edit: &Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Vec<String> {
    let mut lines = Vec::new();
    for tool in tools {
        let definition = tool.definition();
        let Some(values) = edit.tool(definition.tool.id) else {
            continue;
        };
        let controls: Vec<String> = definition
            .controls
            .iter()
            .filter_map(|control| {
                let mark = match values.mark(control.id) {
                    Some(Mark::Kept) => " (kept)",
                    Some(Mark::Auto) => " (Auto)",
                    None => "",
                };
                let value = match values.get(control.id) {
                    Some(value) => control.text(value),
                    None if !mark.is_empty() => "at its default".to_owned(),
                    None => return None,
                };
                Some(format!("{} {value}{mark}", control.id))
            })
            .collect();
        let shown = match (values.is_on(definition), controls.is_empty()) {
            (true, false) => Some(controls.join(", ")),
            (false, false) => Some(format!("off, {}", controls.join(", "))),
            (true, true) => definition.switched.then(|| "on".to_owned()),
            (false, true) => (!definition.switched).then(|| "off".to_owned()),
        };
        if let Some(shown) = shown {
            lines.push(format!("{}: {shown}", definition.tool.id));
        }
    }
    for operation in operations {
        let manifest = operation.manifest();
        let Some(params) = edit.params(manifest.id) else {
            continue;
        };
        let schema = operation.schema();
        let settings: Vec<String> = params
            .iter()
            .map(|(name, value)| {
                let text = schema
                    .param(name)
                    .map_or_else(|| value.to_string(), |p| p.text(value));
                format!("{name} {text}")
            })
            .collect();
        if !settings.is_empty() {
            lines.push(format!("{}: {}", manifest.id, settings.join(", ")));
        }
    }
    lines
}

/// What `edit` asks of the edit saved beside the photo.
pub(crate) struct EditArgs<'a> {
    pub flags: &'a SetFlags,
    /// The change's note, `--note`'s words.
    pub note: Option<&'a str>,
    pub resets: &'a [String],
    pub param_resets: &'a [String],
    /// The tools `--enable` turns on and `--disable` turns off.
    pub enables: &'a [String],
    pub disables: &'a [String],
    pub clear: bool,
    /// Where each flag came on the command line, which orders the change's steps.
    pub order: FlagOrder,
    /// The method a photo with no edit starts on, the Default tone mapper's,
    /// `engine.tone_mapper` (decision 142), which its default steps record.
    pub tone_mapper: Method,
}

impl EditArgs<'_> {
    /// Each tool `--enable` or `--disable` names, with whether it turns it on, in the order
    /// they came on the command line, else `--enable`'s first.
    fn toggles(&self) -> Vec<(&str, bool)> {
        let mut placed: Vec<(usize, &str, bool)> = Vec::new();
        for (at, named, on) in [
            (&self.order.enables, self.enables, true),
            (&self.order.disables, self.disables, false),
        ] {
            for (index, tool) in named.iter().enumerate() {
                let at = at
                    .get(index)
                    .copied()
                    .unwrap_or(usize::MAX / 2 + placed.len());
                placed.push((at, tool, on));
            }
        }
        placed.sort_by_key(|(at, ..)| *at);
        placed.into_iter().map(|(_, tool, on)| (tool, on)).collect()
    }
}

/// Where each of `edit`'s flags came on the command line, clap's index of each value, which
/// orders the change's steps; empty where it is not known, as in a test, and then the flags
/// are taken kind by kind: resets, parameter resets, sets, parameters, then `--enable` and
/// `--disable`.
#[derive(Debug, Default)]
pub(crate) struct FlagOrder {
    pub resets: Vec<usize>,
    pub param_resets: Vec<usize>,
    pub sets: Vec<usize>,
    pub params: Vec<usize>,
    pub enables: Vec<usize>,
    pub disables: Vec<usize>,
}

impl FlagOrder {
    /// The order of `edit`'s flags in its subcommand's `matches`.
    pub fn of(matches: &clap::ArgMatches) -> Self {
        let at = |id: &str| {
            (matches.indices_of(id))
                .map(Iterator::collect)
                .unwrap_or_default()
        };
        FlagOrder {
            resets: at("resets"),
            param_resets: at("param_resets"),
            sets: at("sets"),
            params: at("params"),
            enables: at("enables"),
            disables: at("disables"),
        }
    }
}

/// Changes the edit saved beside `photo`, then shows it. The change is a step of each tool
/// and operation it writes, in the order of the flags, `--clear` first, sharing a batch
/// where there are several, source You, added to the log after its end, as the session's
/// change is (`docs/history.md`, The CLI), with `--note`'s words as its note; a photo with
/// no history is given its default steps first, as the app's first change gives them. The
/// file is written as version 2. An edit open for viewing only, a newer Apertrust's or one part of
/// whose history cannot be read, is refused whatever the flags, `--clear` included, and
/// left as it is (decisions 43 and 48), as is any photo on a camera card (decision 85).
pub(crate) fn edit(
    photo: &Path,
    args: EditArgs,
    operations: &[&'static dyn Operation],
    tools: &[&'static dyn ProcessingTool],
) -> Result<()> {
    if !photo.is_file() {
        bail!("no file {}", photo.display());
    }
    refuse_on_card(photo)?;
    let path = sidecar::path_for(photo);
    // Another program's write between the read and the write, as the app's, is read again
    // and the change made on it, once; a second is refused.
    let edit = match edit_once(photo, &args, operations, tools)? {
        Some(edit) => edit,
        None => {
            tracing::debug!(target: "pipe", "{} changed while it was edited: read again", path.display());
            edit_once(photo, &args, operations, tools)?.with_context(|| {
                format!(
                    "{} changed while it was edited, twice: not written; run edit again",
                    path.display()
                )
            })?
        }
    };
    let lines = describe(&edit, operations, tools);
    if lines.is_empty() {
        println!("No settings: every tool and operation keeps its defaults for the image.");
    }
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// One try of [`edit`](fn@edit): the edit the change leaves, or `None` where the file
/// changed between its read and the write, which writes nothing.
pub(crate) fn edit_once(
    photo: &Path,
    args: &EditArgs,
    operations: &[&'static dyn Operation],
    tools: &[&'static dyn ProcessingTool],
) -> Result<Option<Edit>> {
    let path = sidecar::path_for(photo);
    let read_stamp = stamp(&path)?;
    let saved = saved(photo, operations, tools)?;
    if let Some(view_only) = saved.as_ref().and_then(sidecar::Loaded::view_only) {
        return Err(view_only).with_context(|| format!("not changing {}", path.display()));
    }
    let (file, mut log, mut clocks) = match saved {
        Some(loaded) => {
            let clocks = loaded.clocks().to_vec();
            (loaded.file, loaded.log, clocks)
        }
        // darktable's rating, labels, metadata fields and version name, while the photo has
        // no `.apxmp`, copied in at its first write (decisions 51 and 110).
        None => {
            let mut file = sidecar::Edits::new("");
            if let Err(error) = apertrust_library::darktable::copy_in(photo, &mut file) {
                let name = apertrust_library::darktable::path_for(photo);
                tracing::warn!(target: "pipe", "cannot read {}: {error}", name.display());
            }
            (file, Log::default(), Vec::new())
        }
    };
    let machine = MachineId::current();
    let defaults = Defaults::new(tools, operations, args.tone_mapper);
    // A photo with no history is given its default steps first, as the app's first change
    // gives them (decision 78), on the Default tone mapper's method (decision 142), so
    // Original leaves out the tools its workflow applies and the change starts from the
    // edit the app would show; written only with a change.
    let read = (log.steps().iter().map(|step| &step.clock)).chain(&clocks);
    let mut last = latest(read, machine);
    if log.steps().is_empty() {
        let made = Clock::now(last.as_ref(), machine);
        log.add_new(&defaults, made);
        advance(&mut clocks, made);
        last = Some(made);
    }
    let before = log.fold();
    // --clear goes back to the edit a new photo's default steps fold to, as Reset does.
    let mut edit = if args.clear {
        defaults.edit()
    } else {
        before.clone()
    };
    let sets = read_sets(&args.flags.sets, tools)?;
    // A set or a reset reads the photo, as the session's does, from its metadata alone: a
    // choice for the options it lists (decision 30), a tool's follow writes and the
    // defaults they compare with, as Rotate and Perspective's crop fit, for its size and
    // camera. A choice on a photo whose metadata cannot be read is refused; anything else
    // is set on an empty image then, with a warning, its follow writes running on no
    // photo: Rotate and Perspective's fit then fails, turning Automatic cropping off.
    let choice = sets.iter().any(ControlSet::is_choice);
    let image = match sets.is_empty() && args.resets.is_empty() {
        true => ImageContext::full(0, 0),
        false => match image_of(photo) {
            Ok(image) => image,
            Err(error) if choice => {
                return Err(error)
                    .with_context(|| format!("reading {} for its options", photo.display()));
            }
            Err(error) => {
                tracing::warn!(target: "raw", "{}: its metadata cannot be read, so the flags are set without it: {error}", photo.display());
                ImageContext::full(0, 0)
            }
        },
    };
    let base = Base::new(operations, &image);
    clamp_read(&mut edit, tools, &image, &base);
    for reset in args.resets.iter() {
        reset_control(&mut edit, operations, tools, reset, (&image, &base))
            .with_context(|| format!("--reset {reset}"))?;
    }
    for reset in args.param_resets.iter() {
        reset_param(&mut edit, operations, tools, reset)
            .with_context(|| format!("--reset-param {reset}"))?;
    }
    set_controls(&mut edit, &sets, operations, tools, (&image, &base))?;
    set_params(&mut edit, &args.flags.params, operations, tools)?;
    for (id, on) in args.toggles() {
        let flag = if on { "--enable" } else { "--disable" };
        enable(&mut edit, tools, id, on).with_context(|| format!("{flag} {id}"))?;
    }
    let asked = args.clear
        || !args.flags.is_empty()
        || !args.resets.is_empty()
        || !args.param_resets.is_empty()
        || !args.enables.is_empty()
        || !args.disables.is_empty();
    let wrote = wrote(args, &sets);
    let mut changes = match asked {
        true => Change::between(&before, &edit, &wrote),
        false => Vec::new(),
    };
    // A tool the saved end leaves not applied that the change applies, though no value of
    // it moves, as `--enable` or `--clear` there, is a step of it as the session's
    // (decision 78): in Reset's step for `--clear`, else at its flag's place.
    let moved: Vec<&str> = (changes.iter().flat_map(Change::entries))
        .filter_map(|entry| match entry {
            Entry::Tool { tool, .. } => Some(tool.as_str()),
            Entry::Operation { .. } => None,
        })
        .collect();
    let applied: Vec<Entry> = (log.unapplied(log.end()).into_iter())
        .filter(|tool| !edit.unapplied(tool) && !moved.contains(&tool.as_str()))
        .map(|tool| Entry::Tool {
            tool,
            values: ToolValues::new(),
        })
        .collect();
    if !applied.is_empty() {
        match changes.iter_mut().find(|c| matches!(c, Change::Reset(_))) {
            Some(Change::Reset(entries)) => entries.extend(applied),
            _ if args.clear => changes.insert(0, Change::Reset(applied)),
            _ => {
                for entry in applied {
                    let change = Change::Entry(entry);
                    let at = written_at(&wrote, &change);
                    let place = (changes.iter())
                        .position(|other| written_at(&wrote, other) > at)
                        .unwrap_or(changes.len());
                    changes.insert(place, change);
                }
            }
        }
    }
    // --clear records its Reset step, as the session's Reset does, though only Dynamic
    // range's method moves or only the styles applied are emptied.
    if args.clear && (!changes.is_empty() || !log.styles().is_empty()) {
        Change::with_reset(&mut changes);
    }
    if changes.is_empty() {
        if args.note.is_some() {
            println!("Nothing changed: the note was not used");
        }
        return Ok(Some(edit));
    }
    let clock = Clock::now(last.as_ref(), machine);
    let note = args.note.map(|words| Note::Text(words.to_owned()));
    log.add_change(changes, StepSource::You, note, None, clock);
    advance(&mut clocks, clock);
    let written = write_history(
        photo,
        read_stamp,
        file,
        (&log, &clocks),
        (operations, tools),
    )?;
    if !written {
        return Ok(None);
    }
    println!("Wrote {}", path.display());
    // The log's fold, which the file holds: a step after the end of a tool on by default
    // that the change kept, moved below it, applies too (decision 78).
    Ok(Some(log.fold()))
}

/// Where in `wrote` the first of `change`'s tools and operations was written, a Reset at
/// `--clear`'s place; past the end for one none wrote.
fn written_at(wrote: &[Wrote], change: &Change) -> usize {
    let at = |entry: &Entry| {
        wrote.iter().position(|wrote| match (wrote, entry) {
            (Wrote::Tool(written), Entry::Tool { tool, .. }) => written == tool,
            (Wrote::Operation(written), Entry::Operation { operation, .. }) => written == operation,
            _ => false,
        })
    };
    match change {
        Change::Reset(_) => wrote.iter().position(|wrote| *wrote == Wrote::All),
        Change::Entry(entry) => at(entry),
        Change::None => None,
    }
    .unwrap_or(usize::MAX)
}

/// `--enable TOOL` or `--disable TOOL`: the tool on or off, its values kept, as the
/// session's `Enable` (decision 115); a tool already so is left as it is, and an unknown
/// or an always-on one refused.
fn enable(edit: &mut Edit, tools: &[&dyn ProcessingTool], id: &str, on: bool) -> Result<()> {
    edit.enable(edit::tool(tools, id)?, on)?;
    Ok(())
}

/// What `edit`'s flags write, which orders its steps: `--clear`, every tool and operation,
/// first, as the change starts from no settings, then each reset, `--set`, `--param`,
/// `--enable` and `--disable` in the order it came on the command line ([`FlagOrder`]).
fn wrote(args: &EditArgs, sets: &[ControlSet]) -> Vec<Wrote> {
    let id = |flag: &str| flag.split('.').next().unwrap_or_default().to_owned();
    // Each flag at its place on the command line, else after every flag of the kinds
    // before its own.
    let mut placed: Vec<(usize, Wrote)> = Vec::new();
    let mut place = |at: &[usize], wrote: Vec<Wrote>| {
        let after = placed.len();
        for (index, wrote) in wrote.into_iter().enumerate() {
            let at = at
                .get(index)
                .copied()
                .unwrap_or(usize::MAX / 2 + after + index);
            placed.push((at, wrote));
        }
    };
    let order = &args.order;
    place(
        &order.resets,
        (args.resets.iter()).map(|r| Wrote::Tool(id(r))).collect(),
    );
    place(
        &order.param_resets,
        (args.param_resets.iter())
            .map(|r| Wrote::Operation(id(r)))
            .collect(),
    );
    let tools = sets
        .iter()
        .map(|set| Wrote::Tool(set.tool.definition().tool.id.to_owned()));
    place(&order.sets, tools.collect());
    place(
        &order.params,
        (args.flags.params.iter())
            .map(|p| Wrote::Operation(id(p)))
            .collect(),
    );
    place(
        &order.enables,
        (args.enables.iter())
            .map(|t| Wrote::Tool(t.clone()))
            .collect(),
    );
    place(
        &order.disables,
        (args.disables.iter())
            .map(|t| Wrote::Tool(t.clone()))
            .collect(),
    );
    // Stable, so flags of unknown place keep the kinds' order.
    placed.sort_by_key(|(at, _)| *at);
    let clear = args.clear.then_some(Wrote::All);
    clear
        .into_iter()
        .chain(placed.into_iter().map(|(_, wrote)| wrote))
        .collect()
}

#[cfg(test)]
mod tests;
