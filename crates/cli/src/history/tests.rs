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

use std::borrow::Cow;
use std::path::PathBuf;

use apertrust_engine::history::{ControlChange, Entry, StepId, ToolChange};
use apertrust_library::sidecar as text;

use apertrust_tools::processing::dynamic_range::Method;

use super::*;
use crate::edit::{EditArgs, FlagOrder};
use crate::set_flags::SetFlags;
use crate::{OPERATIONS, TOOLS};
use apertrust_tools::Base;

/// A folder of a test's own holding a photo, `IMG.ARW`, which is no raw, removed when the
/// test ends.
struct Photo(PathBuf);

impl Photo {
    fn new(name: &str) -> Photo {
        let folder = std::env::temp_dir().join(format!(
            "apertrust-cli-history-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("IMG.ARW"), b"not read").unwrap();
        Photo(folder)
    }

    fn path(&self) -> PathBuf {
        self.0.join("IMG.ARW")
    }

    fn sidecar(&self) -> PathBuf {
        sidecar::path_for(&self.path())
    }

    /// The sidecar's bytes.
    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.sidecar()).unwrap()
    }

    /// The log the sidecar holds, as the engine reads it.
    fn log(&self) -> Log {
        (crate::sidecar_edit::saved(&self.path(), OPERATIONS, TOOLS).unwrap())
            .expect("a sidecar")
            .log
    }

    /// The sidecar as the text layer reads it.
    fn edits(&self) -> sidecar::Edits {
        text::read_edits(&self.sidecar()).unwrap()
    }

    /// `edit FILE --set …`, with `--note TEXT` where given.
    fn edit(&self, sets: &[&str], note: Option<&str>) {
        crate::edit::edit(
            &self.path(),
            EditArgs {
                flags: &SetFlags {
                    sets: sets.iter().map(|set| (*set).to_owned()).collect(),
                    params: Vec::new(),
                },
                note,
                resets: &[],
                param_resets: &[],
                enables: &[],
                disables: &[],
                clear: false,
                order: FlagOrder::default(),
                tone_mapper: Method::Agx,
            },
            OPERATIONS,
            TOOLS,
        )
        .unwrap();
    }

    /// The photo after three changes by `edit`: Exposure, which gives it its default steps
    /// first, Colour Balance and AgX as one, noted, and Exposure again; 13 steps, the
    /// end after the last.
    fn edited(name: &str) -> Photo {
        let photo = Photo::new(name);
        photo.edit(&["exposure.exposure=1"], None);
        let both = [
            "colour_balance.contrast=20",
            "dynamic_range.agx_subject_exposure=-1",
        ];
        photo.edit(&both, Some("Warmer look"));
        photo.edit(&["exposure.exposure=0.5"], None);
        photo
    }
}

impl Drop for Photo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// This machine's clock in the copy's clock vector.
fn mine(edits: &sidecar::Edits) -> Clock {
    let clocks = &edits.copies[0].clocks;
    *(clocks.iter())
        .find(|clock| clock.machine == MachineId::current())
        .expect("this machine's clock")
}

/// The tools and operations of `log`'s steps' entries, in order.
fn tools_of(log: &Log) -> Vec<&str> {
    (log.steps().iter())
        .flat_map(|step| step.change.entries())
        .map(|entry| match entry {
            Entry::Tool { tool, .. } => tool.as_str(),
            Entry::Operation { operation, .. } => operation.as_str(),
        })
        .collect()
}

/// `edit` gives a photo with no history its default steps before its first change, as the
/// app's first change does, at a clock before the change's, so Original leaves out the
/// tools darktable's workflow applies; a later change adds none, and one that changes
/// nothing, a note alone among them, writes nothing.
#[test]
fn edit_gives_a_photo_with_no_history_its_default_steps_first() {
    let photo = Photo::new("defaults");
    photo.edit(&["exposure.exposure=1"], None);
    let log = photo.log();
    let defaults = default_tools(TOOLS, OPERATIONS);
    let mut tools = defaults.clone();
    tools.push("exposure");
    assert_eq!(tools_of(&log), tools);
    assert_eq!((log.end(), log.defaults()), (11, 10));
    assert!(log.steps()[9].clock < log.steps()[10].clock);
    let unapplied: Vec<String> = log.unapplied(0).into_iter().collect();
    assert_eq!(
        unapplied,
        ["colour_calibration", "dynamic_range", "exposure"]
    );
    assert_eq!(mine(&photo.edits()), log.steps()[10].clock);
    photo.edit(&["exposure.exposure=2"], None);
    assert_eq!(photo.log().steps().len(), 12);
    let bytes = photo.bytes();
    photo.edit(&["exposure.exposure=2"], Some("Same again"));
    photo.edit(&[], Some("Nothing"));
    assert_eq!(photo.bytes(), bytes);
}

/// The listing counts the steps after the end the next edit keeps as the log keeps them
/// (`Log::kept_after_end`), an operation's parameters of a module on by default among them.
#[test]
fn the_listing_counts_the_steps_the_next_edit_keeps_as_the_log_does() {
    let mut log = Log::default();
    let clock = Clock::at(1, None, MachineId::UNKNOWN);
    log.add_defaults(&default_tools(TOOLS, OPERATIONS), clock);
    log.add(apertrust_engine::history::Step {
        id: StepId(1),
        clock,
        source: StepSource::You,
        note: None,
        batch: None,
        change: apertrust_engine::history::Change::Entry(Entry::Operation {
            operation: "flip".to_owned(),
            params: apertrust_plugin::ParamValues::default(),
        }),
        styles: None,
    });
    log.set_end(0);
    let kept = log.kept_after_end().count();
    let count = log.steps().len();
    assert_eq!((count, kept), (11, 8));
    let steps = Described::default().steps(
        &log,
        TOOLS,
        OPERATIONS,
        &ImageContext::full(0, 0),
        &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
    );
    let listed = listing("IMG.ARW", &steps, 0);
    let said = format!(
        "{count} undone: the next edit drops {} and keeps {kept}",
        count - kept
    );
    assert!(listed.contains(&said), "{listed}");
}

/// `edit --clear` with the end at Original moves no value, but applies the tools not
/// applied there, as the session's Reset does: one Reset step of each, the default steps of
/// tools on by default kept and moved below it, the rest after the end dropped.
#[test]
fn clear_at_original_applies_the_tools_not_applied() {
    let photo = Photo::edited("clear");
    make(&photo.path(), Move::GoTo(0), OPERATIONS, TOOLS).unwrap();
    crate::edit::edit(
        &photo.path(),
        EditArgs {
            flags: &SetFlags::default(),
            note: None,
            resets: &[],
            param_resets: &[],
            enables: &[],
            disables: &[],
            clear: true,
            order: FlagOrder::default(),
            tone_mapper: Method::Agx,
        },
        OPERATIONS,
        TOOLS,
    )
    .unwrap();
    let log = photo.log();
    let defaults = default_tools(TOOLS, OPERATIONS);
    assert_eq!((log.steps().len(), log.end()), (8, 8));
    assert_eq!(tools_of(&log)[..7], defaults[..7]);
    let reset = &log.steps()[7];
    assert_eq!(reset.note, Some(Note::reset()));
    assert_eq!(
        tools_of(&Log::from_steps(vec![reset.clone()], 1)),
        ["colour_calibration", "dynamic_range", "exposure"]
    );
    assert!(log.unapplied(log.end()).is_empty());
}

/// `EditArgs` of `--set` `flags`, `--enable` `enables` and `--disable` `disables` alone.
fn toggling<'a>(
    flags: &'a SetFlags,
    enables: &'a [String],
    disables: &'a [String],
) -> EditArgs<'a> {
    EditArgs {
        flags,
        note: None,
        resets: &[],
        param_resets: &[],
        enables,
        disables,
        clear: false,
        order: FlagOrder::default(),
        tone_mapper: Method::Agx,
    }
}

/// A change at Original keeps the person's step turning White Balance off, a tool on by
/// default with no step up to the end, moved below it, as darktable keeps such an item:
/// the edit `edit` shows is the log's fold, White Balance off.
#[test]
fn a_change_at_original_shows_the_kept_step_of_a_tool_on_by_default() {
    let photo = Photo::new("kept");
    let temperature = ["white_balance".to_owned()];
    let none = SetFlags::default();
    let off = toggling(&none, &[], &temperature);
    crate::edit::edit_once(&photo.path(), &off, OPERATIONS, TOOLS)
        .unwrap()
        .unwrap();
    make(&photo.path(), Move::GoTo(0), OPERATIONS, TOOLS).unwrap();
    let exposure = SetFlags {
        sets: vec!["exposure.exposure=1".to_owned()],
        params: Vec::new(),
    };
    let set = toggling(&exposure, &[], &[]);
    let shown = crate::edit::edit_once(&photo.path(), &set, OPERATIONS, TOOLS)
        .unwrap()
        .unwrap();
    let log = photo.log();
    assert_eq!(shown, log.fold());
    assert!(shown.tool("white_balance").unwrap().disabled());
    let last = log.steps().len() - 2;
    assert_eq!(tools_of(&log)[last..], ["white_balance", "exposure"]);
}

/// `edit --clear` at Original resets the step it keeps too: White Balance, turned off after
/// the end, is on again at its defaults, the edit shown the log's fold.
#[test]
fn clear_at_original_resets_the_kept_step_of_a_tool_on_by_default() {
    let photo = Photo::new("clear-kept");
    let temperature = ["white_balance".to_owned()];
    let none = SetFlags::default();
    let off = toggling(&none, &[], &temperature);
    crate::edit::edit_once(&photo.path(), &off, OPERATIONS, TOOLS)
        .unwrap()
        .unwrap();
    make(&photo.path(), Move::GoTo(0), OPERATIONS, TOOLS).unwrap();
    let clear = EditArgs {
        clear: true,
        ..toggling(&none, &[], &[])
    };
    let shown = crate::edit::edit_once(&photo.path(), &clear, OPERATIONS, TOOLS)
        .unwrap()
        .unwrap();
    let log = photo.log();
    assert_eq!(shown, log.fold());
    assert!(shown.tool("white_balance").is_none());
    assert_eq!(log.steps().last().unwrap().note, Some(Note::reset()));
}

/// The step `--enable` makes of a tool the saved end leaves not applied, though no value
/// of it moves, goes at its flag's place on the command line: `--enable exposure --set
/// grain.strength=10` at Original is Exposure's step, then Grain's.
#[test]
fn enable_s_step_goes_at_its_place_on_the_command_line() {
    let photo = Photo::edited("enable-order");
    make(&photo.path(), Move::GoTo(0), OPERATIONS, TOOLS).unwrap();
    let grain = SetFlags {
        sets: vec!["grain.strength=10".to_owned()],
        params: Vec::new(),
    };
    let exposure = ["exposure".to_owned()];
    let args = EditArgs {
        order: FlagOrder {
            enables: vec![1],
            sets: vec![3],
            ..FlagOrder::default()
        },
        ..toggling(&grain, &exposure, &[])
    };
    crate::edit::edit_once(&photo.path(), &args, OPERATIONS, TOOLS)
        .unwrap()
        .unwrap();
    let log = photo.log();
    let last = log.steps().len() - 2;
    assert_eq!(tools_of(&log)[last..], ["exposure", "grain"]);
}

/// `edit --enable` of a tool the saved end leaves not applied, at Original, is one step of
/// it though it moves no value, as the session's `Enable` there: the later steps dropped
/// but the default steps of tools on by default, moved below it, so Colour Calibration and
/// AgX stay not applied.
#[test]
fn enable_at_original_is_one_step_of_its_tool() {
    let photo = Photo::edited("enable");
    make(&photo.path(), Move::GoTo(0), OPERATIONS, TOOLS).unwrap();
    let exposure = ["exposure".to_owned()];
    crate::edit::edit(
        &photo.path(),
        EditArgs {
            flags: &SetFlags::default(),
            note: None,
            resets: &[],
            param_resets: &[],
            enables: &exposure,
            disables: &[],
            clear: false,
            order: FlagOrder::default(),
            tone_mapper: Method::Agx,
        },
        OPERATIONS,
        TOOLS,
    )
    .unwrap();
    let log = photo.log();
    let defaults = default_tools(TOOLS, OPERATIONS);
    assert_eq!((log.steps().len(), log.end()), (8, 8));
    assert_eq!(tools_of(&log)[..7], defaults[..7]);
    let step = &log.steps()[7];
    assert_eq!(
        tools_of(&Log::from_steps(vec![step.clone()], 1)),
        ["exposure"]
    );
    assert!(step.change.entries().iter().all(Entry::is_empty));
    let unapplied: Vec<String> = log.unapplied(log.end()).into_iter().collect();
    assert_eq!(unapplied, ["colour_calibration", "dynamic_range"]);
    // Listed with its on/off row's change, Exposure off before it, on after.
    let steps = Described::default().steps(
        &log,
        TOOLS,
        OPERATIONS,
        &ImageContext::full(0, 0),
        &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
    );
    assert_eq!(steps[7].changes[0].enabled, Some([false, true]));
}

/// `--note`'s words are each step's of the change, stored as written, and listed with them.
#[test]
fn edit_s_note_is_stored_as_written_and_listed() {
    let photo = Photo::edited("note");
    let edits = photo.edits();
    let noted: Vec<Option<&text::Note>> = (edits.copies[0].history.iter())
        .map(|step| step.note.as_ref())
        .collect();
    let warmer = text::Note::Text("Warmer look".to_owned());
    assert_eq!(noted[10..], [None, Some(&warmer), Some(&warmer), None]);
    let log = photo.log();
    let steps = Described::default().steps(
        &log,
        TOOLS,
        OPERATIONS,
        &ImageContext::full(0, 0),
        &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
    );
    let listed = listing("IMG.ARW", &steps, log.end());
    assert!(
        listed.contains("12–13  2 steps · \"Warmer look\"\n"),
        "{listed}"
    );
}

/// Each move writes the log the engine's own functions make of the log read, the copy's
/// clock vector advanced with a clock of its own; one that would change nothing writes
/// nothing.
#[test]
fn each_move_writes_what_the_engine_s_log_functions_make() {
    /// The log a move should leave of the log read, `None` where it changes nothing.
    type Expected = fn(&Log) -> Option<Log>;
    fn at(log: &Log, end: usize) -> Log {
        let mut moved = log.clone();
        moved.set_end(end);
        moved
    }
    let photo = Photo::edited("moves");
    let expect: [(Move, Expected); 10] = [
        (Move::Undo, |log| log.undo_end().map(|end| at(log, end))),
        // Over the batch whole, Colour Balance and AgX.
        (Move::Undo, |log| log.undo_end().map(|end| at(log, end))),
        (Move::Redo, |log| log.redo_end().map(|end| at(log, end))),
        (Move::GoTo(11), |log| Some(at(log, 11))),
        (Move::Truncate, |log| Some(log.truncated())),
        (Move::Undo, |log| log.undo_end().map(|end| at(log, end))),
        // Never over a default step.
        (Move::Undo, |_| None),
        (Move::GoTo(3), |log| Some(at(log, 3))),
        // No style applied: Compress writes no step of its own, so its clock is not read.
        (Move::Compress, |log| {
            Some(log.compressed(Clock::at(0, None, MachineId::UNKNOWN)))
        }),
        (Move::Discard, |_| Some(Log::default())),
    ];
    for (chosen, expected) in expect {
        let (before, bytes, clock) = (photo.log(), photo.bytes(), mine(&photo.edits()));
        let made = make(&photo.path(), chosen, OPERATIONS, TOOLS).unwrap();
        match expected(&before) {
            Some(expected) => {
                assert!(made.written, "{chosen:?}");
                assert_eq!(made.log, expected, "{chosen:?}");
                assert_eq!(photo.log(), expected, "{chosen:?}");
                // The text layer's: its steps by id, its end the last applied's id.
                let edits = photo.edits();
                let copy = &edits.copies[0];
                let ids: Vec<String> = (copy.history.iter()).map(|s| s.id.clone()).collect();
                let wanted: Vec<String> = (expected.steps().iter())
                    .map(|s| s.id.to_string())
                    .collect();
                assert_eq!(ids, wanted, "{chosen:?}");
                assert_eq!(copy.applied(), expected.end(), "{chosen:?}");
                assert!(mine(&edits) > clock, "{chosen:?}");
            }
            None => {
                assert!(!made.written, "{chosen:?}");
                assert_eq!(photo.bytes(), bytes, "{chosen:?}");
            }
        }
    }
    // Discard left no step: the end empty, nothing to discard, compress or undo.
    assert_eq!(photo.edits().copies[0].end, "");
    for chosen in [Move::Discard, Move::Compress, Move::Truncate, Move::Undo] {
        let made = make(&photo.path(), chosen, OPERATIONS, TOOLS).unwrap();
        assert!(!made.written, "{chosen:?}");
    }
}

/// A move is refused, the file left as it is: on an edit a newer Apertrust wrote, Discard
/// too; on one part of whose history cannot be read, but for Discard, which starts its log
/// afresh from the edit as read; and to a step the log does not have.
#[test]
fn refused_moves_leave_the_file_as_it_is() {
    let all = [
        Move::Undo,
        Move::Redo,
        Move::GoTo(0),
        Move::Compress,
        Move::Truncate,
        Move::Discard,
    ];
    // A newer Apertrust's: a tool this build lacks.
    let photo = Photo::edited("newer");
    let xml = String::from_utf8(photo.bytes()).unwrap().replacen(
        "apertrust:tool=\"raw_black_white_point\"",
        "apertrust:tool=\"lens2\"",
        1,
    );
    assert!(xml.contains("lens2"));
    std::fs::write(photo.sidecar(), &xml).unwrap();
    for chosen in all {
        let refused = make(&photo.path(), chosen, OPERATIONS, TOOLS).unwrap_err();
        let view_only = (refused.downcast_ref::<ViewOnly>()).expect("a newer Apertrust's");
        assert!(matches!(view_only.reason, Reason::Newer(_)), "{chosen:?}");
        assert_eq!(photo.bytes(), xml.as_bytes(), "{chosen:?}");
    }

    // One with a step of a source this build does not know.
    let photo = Photo::edited("problem");
    let xml = String::from_utf8(photo.bytes()).unwrap().replacen(
        "apertrust:source=\"you\"",
        "apertrust:source=\"robot\"",
        1,
    );
    std::fs::write(photo.sidecar(), &xml).unwrap();
    let read = crate::sidecar_edit::saved(&photo.path(), OPERATIONS, TOOLS)
        .unwrap()
        .unwrap();
    assert!(matches!(
        read.view_only().map(|v| v.reason),
        Some(Reason::Unreadable(_))
    ));
    for chosen in &all[..5] {
        let refused = make(&photo.path(), *chosen, OPERATIONS, TOOLS).unwrap_err();
        let said = format!("{refused:#}");
        assert!(said.contains("only --discard"), "{chosen:?}: {said}");
        assert_eq!(photo.bytes(), xml.as_bytes(), "{chosen:?}");
    }
    let made = make(&photo.path(), Move::Discard, OPERATIONS, TOOLS).unwrap();
    assert!(made.written);
    // Afresh: the default steps, then a step of each tool the edit holds as read, in a
    // batch, noted `history-discard`, the end the last; nothing left that cannot be read.
    let edits = photo.edits();
    assert!(edits.problems.is_empty(), "{:?}", edits.problems);
    let log = photo.log();
    assert_eq!(log, made.log);
    let defaults = default_tools(TOOLS, OPERATIONS);
    assert_eq!(tools_of(&log)[..defaults.len()], defaults[..]);
    let fresh = &log.steps()[defaults.len()..];
    assert_eq!(
        tools_of(&Log::from_steps(fresh.to_vec(), 0)),
        ["colour_balance", "dynamic_range", "exposure"]
    );
    assert!(fresh.iter().all(|step| step.note == Some(Note::discard())));
    assert!(fresh[0].batch.is_some() && fresh.iter().all(|s| s.batch == fresh[0].batch));
    assert_eq!(log.end(), log.steps().len());
    assert_eq!(log.fold(), read.edit);

    // A step the log does not have.
    let photo = Photo::edited("unknown");
    let bytes = photo.bytes();
    let refused = make(&photo.path(), Move::GoTo(15), OPERATIONS, TOOLS).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "no step 15: the history has 14 steps; 0 is Original"
    );
    assert_eq!(photo.bytes(), bytes);
}

/// `--undo` never moves the end back over a default step after the person's: one an edit
/// started afresh leaves after the end, which `--redo` applies, listed as a default step.
#[test]
fn undo_stops_above_a_default_step_redo_applied() {
    let photo = Photo::new("afresh");
    // An edit as read with AgX not applied: its end before AgX's default step, the last.
    let defaults = default_tools(TOOLS, OPERATIONS);
    assert_eq!(defaults.last(), Some(&"dynamic_range"));
    let clock = Clock::now(None, MachineId::current());
    let mut read = Log::default();
    read.add_defaults(&defaults, clock);
    read.set_end(defaults.len() - 1);
    let mut edit = read.fold();
    let exposure = apertrust_engine::edit::tool(TOOLS, "exposure").unwrap();
    let number = ControlValue::Number(1.0);
    (edit.set_control(
        exposure,
        "exposure",
        number,
        &ImageContext::full(0, 0),
        &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
    ))
    .unwrap();
    let log = Log::afresh(&edit, &defaults, clock);
    let (steps, end) = (log.steps().len(), log.end());
    let file = sidecar::Edits::new("test");
    let tools = (OPERATIONS, TOOLS);
    sidecar::write_log(&photo.sidecar(), &file, &log, &[clock], tools, "test").unwrap();
    let made = make(&photo.path(), Move::Redo, OPERATIONS, TOOLS).unwrap();
    assert_eq!(made.log.end(), end + 1);
    assert_eq!(made.log.end(), steps);
    let made = make(&photo.path(), Move::Undo, OPERATIONS, TOOLS).unwrap();
    assert_eq!(
        (made.written, made.said.as_str()),
        (false, "Nothing to undo")
    );
    let described = Described::default().steps(
        &made.log,
        TOOLS,
        OPERATIONS,
        &ImageContext::full(0, 0),
        &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
    );
    let listed = listing("IMG.ARW", &described, made.log.end());
    // The end's line, past the Defaults group, tagged as a default step.
    let line = (listed.lines())
        .find(|line| line.contains("dynamic_range · default"))
        .unwrap_or_default();
    assert!(line.starts_with('>'), "{listed}");
    assert!(
        line.contains(&format!(" {steps}  dynamic_range · default  ")),
        "{listed}"
    );
}

/// `--discard` on an unreadable history of default steps alone, here a clock of the copy's
/// vector that cannot be read: with the end among them, the fresh log is written as it
/// is, so the tools not applied stay so as the photo reopens; with every one applied, as
/// no step, as a new photo's.
#[test]
fn discard_keeps_default_steps_not_applied_in_an_unreadable_history() {
    let defaults = default_tools(TOOLS, OPERATIONS);
    let exposure = defaults.iter().position(|id| *id == "exposure").unwrap();
    for end in [exposure, defaults.len()] {
        let photo = Photo::new(&format!("partial-{end}"));
        let clock = Clock::now(None, MachineId::current());
        let mut log = Log::default();
        log.add_defaults(&defaults, clock);
        log.set_end(end);
        let file = sidecar::Edits::new("test");
        let tools = (OPERATIONS, TOOLS);
        sidecar::write_log(&photo.sidecar(), &file, &log, &[clock], tools, "test").unwrap();
        // The vector's clock, after the steps', with a counter that is no number.
        let xml = String::from_utf8(photo.bytes()).unwrap();
        let (steps, vector) = xml.split_at(xml.find("<apertrust:clocks>").unwrap());
        let vector = vector.replacen("apertrust:counter=\"", "apertrust:counter=\"x", 1);
        std::fs::write(photo.sidecar(), format!("{steps}{vector}")).unwrap();
        let read = crate::sidecar_edit::saved(&photo.path(), OPERATIONS, TOOLS)
            .unwrap()
            .unwrap();
        assert!(matches!(
            read.view_only().map(|v| v.reason),
            Some(Reason::Unreadable(_))
        ));
        let made = make(&photo.path(), Move::Discard, OPERATIONS, TOOLS).unwrap();
        assert!(made.written);
        assert!(photo.edits().problems.is_empty());
        let written = photo.log();
        assert_eq!(written, made.log);
        if end < defaults.len() {
            assert_eq!(tools_of(&written), defaults);
            assert_eq!(written.end(), end);
            assert_eq!(written.fold(), read.edit);
            let unapplied: Vec<String> = written.unapplied(end).into_iter().collect();
            assert_eq!(
                unapplied,
                ["colour_calibration", "dynamic_range", "exposure"]
            );
        } else {
            assert!(written.steps().is_empty());
        }
    }
}

/// A file another program changed between the read and the write is refused, never
/// written over.
#[test]
fn a_file_changed_after_it_was_read_is_not_written_over() {
    let photo = Photo::edited("changed");
    let path = photo.path();
    let prepared = prepare(&path, Move::Undo, OPERATIONS, TOOLS).unwrap();
    // Another program's edit meanwhile.
    photo.edit(&["exposure.exposure=2"], None);
    let theirs = photo.bytes();
    let refused = prepared.write().unwrap_err();
    assert!(
        refused.to_string().contains("changed since it was read"),
        "{refused:#}"
    );
    assert_eq!(photo.bytes(), theirs);
    assert_eq!(photo.log().steps().len(), 15);
}

/// A step as a client is told it, at `minute` past 10:00 on 14 November 2026 UTC.
fn told(source: StepSource, minute: u64, changes: Vec<ToolChange>) -> Arc<HistoryStep> {
    Arc::new(HistoryStep {
        id: StepId(minute),
        clock: Clock::at(
            1_794_650_400_000 + minute * 60_000,
            None,
            MachineId::UNKNOWN,
        ),
        source,
        note: None,
        batch: None,
        changes,
    })
}

/// What a step changed of one tool: each of `controls`, a number from its first to its
/// second, or a choice where the two are none.
fn tool(id: &'static str, controls: &[(&'static str, Option<(f32, f32)>)]) -> ToolChange {
    ToolChange {
        tool: Cow::Borrowed(id),
        enabled: None,
        controls: (controls.iter())
            .map(|&(control, numbers)| {
                let (before, after) = match numbers {
                    Some((before, after)) => {
                        (ControlValue::Number(before), ControlValue::Number(after))
                    }
                    None => (ControlValue::Choice(0), ControlValue::Choice(1)),
                };
                ControlChange {
                    control,
                    before,
                    after,
                    mark: [None, None],
                }
            })
            .collect(),
    }
}

/// The listing of a small history, newest first: the end marked, the step after it
/// counted, a batch under its range with its source and note, the default steps under
/// theirs, what each step changed, a version 1 step's unknown time, and Original.
#[test]
fn the_listing_says_what_each_step_changed_newest_first() {
    let defaults = ["raw_black_white_point", "demosaic", "exposure"]
        .map(|id| told(StepSource::Default, 0, vec![tool(id, &[])]));
    let mut batch = [
        told(
            StepSource::Assistant,
            2,
            vec![tool(
                "colour_balance",
                &[("contrast", Some((0.0, 0.2))), ("saturation", None)],
            )],
        ),
        told(
            StepSource::Assistant,
            2,
            vec![tool(
                "dynamic_range",
                &[("agx_subject_exposure", Some((0.0, -1.0)))],
            )],
        ),
    ];
    for step in &mut batch {
        let step = Arc::make_mut(step);
        step.batch = Some(apertrust_engine::history::BatchId(7));
        step.note = Some(Note::Text("Warmer look".to_owned()));
    }
    let mut reset = told(StepSource::You, 5, vec![tool("exposure", &[])]);
    Arc::make_mut(&mut reset).note = Some(Note::reset());
    let mut unknown = told(
        StepSource::You,
        0,
        vec![tool("sigmoid", &[("contrast", None)])],
    );
    Arc::make_mut(&mut unknown).clock = Clock::at(0, None, MachineId::UNKNOWN);
    let steps: Vec<Arc<HistoryStep>> = (defaults.into_iter())
        .chain([told(
            StepSource::You,
            1,
            vec![tool("exposure", &[("exposure", Some((0.7, 1.2)))])],
        )])
        .chain(batch)
        .chain([
            unknown,
            told(StepSource::Auto, 4, vec![tool("white_balance", &[])]),
            reset,
        ])
        .collect();
    assert_eq!(
        listing("IMG.ARW", &steps, 8),
        "IMG.ARW: 9 steps, the end at step 8; times in UTC
    9  Reset                                   2026-11-14 10:05
       1 undone: the next edit drops it
>   8  white_balance · auto                    2026-11-14 10:04
    7  sigmoid contrast                        no date
  5–6  2 steps · assistant · \"Warmer look\"
    6    dynamic_range agx_subject_exposure ↓  2026-11-14 10:02
    5    colour_balance 2 controls             2026-11-14 10:02
    4  exposure ↑                              2026-11-14 10:01
  1–3  defaults: 3 tools every photo runs
    3    exposure                              2026-11-14 10:00
    2    demosaic                              2026-11-14 10:00
    1    raw_black_white_point                 2026-11-14 10:00
    0  Original
"
    );
    // Within the default steps, those the next edit keeps counted apart: White Balance's
    // Auto step, of a tool darktable has on by default with no step up to the end; with no
    // step, Original alone, marked.
    let listed = listing("IMG.ARW", &steps, 2);
    assert!(
        listed.contains(
            "  1–3  defaults: 3 tools every photo runs\n    3    exposure                              \
             2026-11-14 10:00\n         7 undone: the next edit drops 6 and keeps 1 below it, \
             of tools on by default\n>   2    demosaic"
        ),
        "{listed}"
    );
    assert_eq!(
        listing("IMG.ARW", &[], 0),
        "IMG.ARW: no history\n> 0  Original\n"
    );
}

/// A photo on a camera card takes no move, `--discard` among them, saying so, and nothing
/// is written beside it; its listing says why (decision 85).
#[test]
fn a_move_on_a_photo_on_a_camera_card_is_refused() {
    let card = crate::testing::Card::new("history");
    let before = card.files();
    for chosen in [Move::Undo, Move::Discard, Move::Compress] {
        let Err(refused) = prepare(&card.photo(), chosen, OPERATIONS, TOOLS) else {
            panic!("{chosen:?} refused");
        };
        assert!(
            format!("{refused:#}").contains("EOS_DIGITAL is a camera card"),
            "{refused:#}"
        );
    }
    assert_eq!(card.files(), before);
    let view_only = ViewOnly::on_card(&card.photo()).expect("on a card");
    assert_eq!(
        viewing_only(&view_only),
        "EOS_DIGITAL is a camera card: open for viewing only; import its photos to edit them"
    );
}
