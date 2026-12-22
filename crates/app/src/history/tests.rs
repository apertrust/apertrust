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

use std::sync::Arc;

use apertrust_engine::history::{Clock, MachineId};
use apertrust_engine::session::{BatchId, StepId, StepSource, ToolChange};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::{Role as AccessRole, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::testing::actions::{bound, registry};
use crate::testing::history::{history, step};

/// `steps`, one change's of several tools, sharing the batch `batch`.
fn batched(batch: u64, steps: Vec<Arc<HistoryStep>>) -> Vec<Arc<HistoryStep>> {
    (steps.into_iter())
        .map(|step| {
            Arc::new(HistoryStep {
                batch: Some(BatchId(batch)),
                ..(*step).clone()
            })
        })
        .collect()
}

/// Undo or Redo moving the `count` steps from the step `first` on.
fn moving(first: u64, count: usize) -> Move {
    Move::Steps {
        first: StepId(first),
        count,
        photos: 1,
    }
}

fn words(history: Option<&History>, locale: Locale) -> Steps {
    let tr = Translator::new(locale);
    steps(history, apertrust_tools::TOOLS, &tr)
}

#[test]
fn undo_and_redo_name_the_steps_as_history_does() {
    let style = || Some(Note::Text("Style".to_owned()));
    let mut steps = vec![step(1, &["exposure"], None)];
    steps.extend(batched(
        9,
        vec![
            step(2, &["exposure"], None),
            step(3, &["colour_balance"], None),
            step(4, &["dynamic_range"], None),
        ],
    ));
    steps.push(step(5, &["exposure", "dynamic_range"], Some(Note::reset())));
    steps.extend(batched(
        8,
        vec![
            step(6, &["exposure"], style()),
            step(7, &["dynamic_range"], style()),
        ],
    ));
    steps.push(step(
        8,
        &["exposure"],
        Some(Note::Text("Brighter".to_owned())),
    ));
    // An operation's unowned parameters, which no tool's title names: bilat's here,
    // a state made for the test, since every operation an unedited photo runs has its
    // tool now and no edit could hold one.
    steps.push(step(9, &["bilat"], None));
    steps.push(step(10, &[], None));
    steps.extend(batched(
        7,
        vec![
            step(11, &["bilat"], None),
            step(12, &["exposure"], None),
            step(13, &["bilat"], None),
            step(14, &["dynamic_range"], None),
        ],
    ));
    let named = |undo, redo| {
        let history = history(15, steps.clone(), undo, redo);
        words(Some(&history), Locale::EnGb)
    };
    let undo = |first, count| named(Some(moving(first, count)), None).undo;
    assert_eq!(undo(1, 1).as_deref(), Some("Exposure"));
    // A batch: its first tool and how many more; the part `GoTo` left of one alike.
    assert_eq!(undo(2, 3).as_deref(), Some("Exposure and 2 more"));
    assert_eq!(undo(3, 2).as_deref(), Some("Colour balance and 1 more"));
    assert_eq!(undo(5, 1).as_deref(), Some("Reset"));
    // A batch with a note: its note.
    assert_eq!(undo(6, 2).as_deref(), Some("Style"));
    // A batch on several photos: how many it moves (decision 109).
    let on_photos = Move::Steps {
        first: StepId(6),
        count: 2,
        photos: 12,
    };
    let across = named(Some(on_photos), None).undo;
    assert_eq!(across.as_deref(), Some("Style on 12 Photos"));
    assert_eq!(undo(8, 1).as_deref(), Some("Brighter"));
    // A batch of steps the app does not all know: the first it knows, and how many more
    // it knows.
    assert_eq!(undo(11, 4).as_deref(), Some("Exposure and 1 more"));
    assert_eq!(undo(11, 2).as_deref(), Some("Exposure"));
    // Nothing the app can name, or steps not in the log: Undo reads Undo alone.
    assert_eq!(undo(9, 1), None);
    assert_eq!(undo(10, 1), None);
    assert_eq!(undo(13, 1), None);
    assert_eq!(undo(14, 2), None);
    assert_eq!(undo(15, 1), None);
    let go_to = named(Some(moving(1, 1)), Some(Move::GoTo));
    assert_eq!(go_to.redo.as_deref(), Some("Go to Step"));
    // No history, or nothing to do.
    assert_eq!(words(None, Locale::EnGb), Steps::default());
    assert_eq!(named(None, None), Steps::default());
}

/// Redo after an Undo that took a change's steps out of the log names them from the steps
/// the fact holds for it, and a batch's on several photos with how many (decision 109).
#[test]
fn redo_names_the_steps_it_puts_back_from_outside_the_log() {
    let log = vec![step(1, &["exposure"], None)];
    let redo = |held, first, count, photos| {
        let moved = Move::Steps {
            first: StepId(first),
            count,
            photos,
        };
        let history = History {
            held,
            ..history(3, log.clone(), Some(moving(1, 1)), Some(moved))
        };
        words(Some(&history), Locale::EnGb).redo
    };
    let one = vec![step(2, &["colour_balance"], None)];
    assert_eq!(redo(one, 2, 1, 1).as_deref(), Some("Colour balance"));
    let style = || Some(Note::Text("Warm film".to_owned()));
    let batch = batched(
        9,
        vec![
            step(2, &["exposure"], style()),
            step(3, &["dynamic_range"], style()),
        ],
    );
    assert_eq!(redo(batch.clone(), 2, 2, 1).as_deref(), Some("Warm film"));
    let across = redo(batch, 2, 2, 12);
    assert_eq!(across.as_deref(), Some("Warm film on 12 Photos"));
    // Steps neither in the log nor held: Redo alone.
    assert_eq!(redo(Vec::new(), 2, 1, 1), None);
}

#[test]
fn a_step_is_named_in_the_interface_s_language() {
    let mut steps = vec![step(1, &["exposure"], None)];
    steps.extend(batched(
        9,
        vec![
            step(2, &["exposure"], None),
            step(3, &["colour_balance"], None),
            step(4, &["dynamic_range"], None),
        ],
    ));
    let undo = |first, count, locale| {
        let history = history(3, steps.clone(), Some(moving(first, count)), None);
        words(Some(&history), locale).undo
    };
    assert_eq!(undo(1, 1, Locale::Uk).as_deref(), Some("Експозиція"));
    assert_eq!(undo(1, 1, Locale::Pl).as_deref(), Some("Ekspozycja"));
    assert_eq!(
        undo(2, 3, Locale::Uk).as_deref(),
        Some("Експозиція та ще 2 інструменти")
    );
    assert_eq!(
        undo(2, 3, Locale::Pl).as_deref(),
        Some("Ekspozycja i jeszcze 2 narzędzia")
    );
}

/// 21 October 2026, 17:52 on the local clock, the wireframe's, in milliseconds since
/// 1970 in UTC: the tooltips read the same whatever the machine's zone.
fn wireframe_s_time() -> u64 {
    use chrono::TimeZone as _;
    let local = (chrono::Local.with_ymd_and_hms(2026, 10, 21, 17, 52, 0))
        .single()
        .expect("a time the local clock has");
    u64::try_from(local.timestamp_millis()).expect("after 1970")
}

fn number(control: &'static str, before: f32, after: f32) -> ControlChange {
    ControlChange {
        control,
        before: ControlValue::Number(before),
        after: ControlValue::Number(after),
        mark: [None, Some(Mark::Kept)],
    }
}

/// A step of `source` with `note`, its `changes` each a tool's.
fn made(
    id: u64,
    source: StepSource,
    note: Option<Note>,
    changes: Vec<ToolChange>,
) -> Arc<HistoryStep> {
    Arc::new(HistoryStep {
        id: StepId(id),
        clock: Clock::at(wireframe_s_time(), None, MachineId::UNKNOWN),
        source,
        note,
        batch: None,
        changes,
    })
}

fn change(
    tool: &'static str,
    enabled: Option<[bool; 2]>,
    controls: Vec<ControlChange>,
) -> ToolChange {
    ToolChange {
        tool: tool.into(),
        enabled,
        controls,
    }
}

fn change_of(tool: &'static str, controls: Vec<ControlChange>) -> ToolChange {
    ToolChange {
        tool: tool.into(),
        enabled: None,
        controls,
    }
}

/// A photo's history of five steps, one tool each, the end at the third, so the last
/// two are greyed: Exposure, Grain turned on, an Auto step of Exposure, a reset of both,
/// and an assistant's step of Exposure with its note. [`with_defaults`] gives it a new
/// photo's default steps under them.
fn photo_s(end: usize) -> History {
    let exposure =
        |before, after| change("exposure", None, vec![number("exposure", before, after)]);
    let steps = vec![
        made(0xa1, StepSource::You, None, vec![exposure(0.7, 1.2)]),
        made(
            0xa2,
            StepSource::You,
            None,
            vec![change(
                "grain",
                Some([false, true]),
                vec![number("strength", 25.0, 30.0)],
            )],
        ),
        made(0xa3, StepSource::Auto, None, vec![exposure(1.2, 0.95)]),
        made(
            0xa4,
            StepSource::You,
            Some(Note::reset()),
            vec![
                exposure(0.95, 0.7),
                change(
                    "grain",
                    Some([true, false]),
                    vec![number("strength", 30.0, 25.0)],
                ),
            ],
        ),
        made(
            0xa5,
            StepSource::Assistant,
            Some(Note::Text("Brighter shadows".to_owned())),
            vec![change(
                "exposure",
                None,
                vec![
                    number("exposure", 0.7, 1.5),
                    number("black_level_correction", 0.0, 0.01),
                ],
            )],
        ),
    ];
    History {
        through: 12,
        steps,
        end,
        undo: None,
        redo: None,
        held: Vec::new(),
    }
}

/// How many default steps a new photo is given, of the tools the app runs.
const DEFAULT_STEPS: usize = 10;

/// `history`'s steps after a new photo's default steps, one of each of darktable's
/// default tools, numbered 1 to [`DEFAULT_STEPS`], the end at `end`.
fn with_defaults(history: History, end: usize) -> History {
    let defaults = apertrust_engine::history::default_tools(
        apertrust_tools::TOOLS,
        apertrust_operations::OPERATIONS,
    );
    assert_eq!(defaults.len(), DEFAULT_STEPS);
    let mut steps: Vec<_> = (defaults.iter().enumerate())
        .map(|(index, tool)| {
            made(
                0xd0 + index as u64,
                StepSource::Default,
                None,
                vec![change(tool, None, Vec::new())],
            )
        })
        .collect();
    steps.extend(history.steps.iter().cloned());
    History {
        steps,
        end,
        ..history
    }
}

/// The local calendar's day of [`wireframe_s_time`], today as the tests have it.
fn today() -> i32 {
    local_day(wireframe_s_time()).expect("a day the local clock has")
}

/// Nothing beyond the steps: no tool's state, so no tool's own summary.
fn nothing_now() -> Now<'static> {
    Now {
        tools: &[],
        image: apertrust_plugin::ImageContext::full(0, 0),
    }
}

fn listed_in(history: Option<&History>, locale: Locale) -> Listed {
    listed(
        history,
        apertrust_tools::TOOLS,
        &nothing_now(),
        &Translator::new(locale),
        today(),
    )
}

/// Every line, a group's and those it holds, open or closed.
fn lines_in(history: Option<&History>, locale: Locale) -> Vec<Line> {
    listed_in(history, locale).lines().cloned().collect()
}

#[test]
fn the_lines_are_the_steps_newest_first_then_original() {
    let history = photo_s(3);
    let lines = lines_in(Some(&history), Locale::EnGb);
    let shown: Vec<(Option<usize>, &str, Option<&str>)> = (lines.iter())
        .map(|line| (line.number(), line.name.as_str(), line.tag.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            // A note leaves the line its tool's name, as darktable's; the source
            // only where it is not the person's own.
            (Some(5), "Exposure", Some("Assistant")),
            (Some(4), "Reset", None),
            (Some(3), "Exposure", Some("Auto")),
            (Some(2), "Grain", None),
            (Some(1), "Exposure", None),
            (Some(0), "Original", None),
        ]
    );
    // The end at the third step: it is chosen, the two after it greyed.
    let state: Vec<(bool, bool)> = (lines.iter())
        .map(|line| (line.end(), line.greyed()))
        .collect();
    assert_eq!(
        state,
        [
            (false, true),
            (false, true),
            (true, false),
            (false, false),
            (false, false),
            (false, false)
        ]
    );
    // Each opens its first tool the app knows; Original none.
    assert_eq!(lines[2].tool, Some("exposure"));
    assert_eq!(lines[3].tool, Some("grain"));
    assert_eq!(lines[5].tool, None);
    // At end 0 every step is greyed, and Original is chosen.
    let lines = lines_in(Some(&photo_s(0)), Locale::EnGb);
    let chosen: Vec<&str> = (lines.iter())
        .filter(|line| line.end())
        .map(|line| line.name.as_str())
        .collect();
    assert_eq!(chosen, ["Original"]);
    assert!(lines[..5].iter().all(Line::greyed));
    // No history: Original alone.
    let alone = lines_in(None, Locale::EnGb);
    assert_eq!(alone.len(), 1);
    assert_eq!(listed_in(None, Locale::EnGb).entries.len(), 1);
    assert_eq!(
        alone[0].place,
        Place::Original {
            end: true,
            there: true
        }
    );
}

/// A new photo's default steps are one closed group, Defaults, over Original: its
/// numbers' range 1 to n, how many tools, and inside it the default steps numbered,
/// with no tag, each opening its tool; the photo's own steps numbered after them.
#[test]
fn the_default_steps_are_the_defaults_group_numbered_from_1() {
    let n = DEFAULT_STEPS;
    let history = with_defaults(photo_s(5), n + 3);
    let tr = Translator::new(Locale::EnGb);
    let listed = listed_in(Some(&history), Locale::EnGb);
    let (line, lines) = (listed.entries.iter())
        .find_map(|entry| match entry {
            Entry::Group {
                key: GroupKey::Defaults,
                line,
                lines,
                ..
            } => Some((line, lines)),
            _ => None,
        })
        .expect("the Defaults group");
    assert_eq!(line.name, "Defaults");
    assert_eq!(line.numbers(&tr).as_deref(), Some("1\u{2013}10"));
    assert_eq!(line.change.as_deref(), Some("10 tools every photo runs"));
    assert!(line.group() && !line.greyed());
    let shown: Vec<(Option<usize>, &str, Option<&str>)> = (lines.iter())
        .map(|line| (line.number(), line.name.as_str(), line.tag.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            (Some(10), "Dynamic range", None),
            (Some(9), "Colour calibration", None),
            (Some(8), "Exposure", None),
            (Some(7), "Orientation", None),
            (Some(6), "Highlight reconstruction", None),
            (Some(5), "White balance", None),
            (Some(4), "Output colour profile", None),
            (Some(3), "Input colour profile", None),
            (Some(2), "Demosaic", None),
            (Some(1), "Raw black/white point", None),
        ]
    );
    assert_eq!(lines[0].tool, Some("dynamic_range"));
    let all = lines_in(Some(&history), Locale::EnGb);
    assert_eq!(all[0].number(), Some(n + 5));
    // At end 0 the group is undone, greyed, and Original chosen; with the end inside it
    // the group holds the end.
    let at_0 = lines_in(Some(&with_defaults(photo_s(5), 0)), Locale::EnGb);
    let defaults = (at_0.iter()).find(|line| line.name == "Defaults").unwrap();
    assert!(defaults.greyed() && !defaults.end());
    assert!(at_0.last().is_some_and(Line::end));
    let inside = listed_in(Some(&with_defaults(photo_s(5), 4)), Locale::EnGb);
    assert!(inside.entries.iter().any(|entry| matches!(
        entry,
        Entry::Group {
            key: GroupKey::Defaults,
            holds_end: true,
            ..
        }
    )));
}

fn value(label: &str, before: &str, after: &str) -> TipRow {
    TipRow::Value {
        label: label.to_owned(),
        before: before.to_owned(),
        after: after.to_owned(),
    }
}

/// A step that turns its tool on or off has a row of its own, before its controls', the
/// tool's on state before and after (decision 115): an `Enable` step, which changes no
/// value, off to on and on to off; none where the state stayed, nor on a control's step.
#[test]
fn a_step_turning_its_tool_on_or_off_has_a_row_of_its_own() {
    let tr = Translator::new(Locale::EnGb);
    let rows = |enabled: Option<[bool; 2]>, controls: Vec<ControlChange>| -> Vec<TipRow> {
        let step = made(
            1,
            StepSource::You,
            None,
            vec![change("grain", enabled, controls)],
        );
        match super::tip(&step, apertrust_tools::TOOLS, &tr) {
            Tip::Changes { tools, .. } => tools.into_iter().flat_map(|t| t.rows).collect(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        rows(Some([false, true]), Vec::new()),
        [value("Applied", "Off", "On")]
    );
    assert_eq!(
        rows(Some([true, false]), Vec::new()),
        [value("Applied", "On", "Off")]
    );
    assert!(rows(Some([true, true]), Vec::new()).is_empty());
    assert_eq!(
        rows(None, vec![number("strength", 25.0, 30.0)]),
        [value("Strength", "25.00%", "30.00%")]
    );
}

/// A batch's tooltip gives each tool's on state the same row its step's would: a step in
/// the batch turning its tool on shows Applied Off to On under the tool's heading, before
/// its controls, and screen readers hear it.
#[test]
fn a_batch_s_tooltip_has_the_on_off_row_of_a_tool_it_turns_on() {
    let steps = batched(
        7,
        vec![
            made(
                0xe1,
                StepSource::You,
                None,
                vec![change_of("exposure", vec![number("exposure", 0.0, 0.7)])],
            ),
            made(
                0xe2,
                StepSource::You,
                None,
                vec![change(
                    "grain",
                    Some([false, true]),
                    vec![number("strength", 25.0, 30.0)],
                )],
            ),
        ],
    );
    let history = history(2, steps, None, None);
    let lines = lines_in(Some(&history), Locale::EnGb);
    let batch = (lines.iter())
        .find(|line| matches!(line.place, Place::Batch { .. }))
        .expect("the batch's line");
    let Tip::Changes { tools, .. } = &batch.tip else {
        panic!("{:?}", batch.tip)
    };
    assert_eq!(
        tools,
        &[
            Changed {
                heading: Some("Exposure".to_owned()),
                rows: vec![value("Exposure", "+0.000 EV", "+0.700 EV")],
            },
            Changed {
                heading: Some("Grain".to_owned()),
                rows: vec![
                    value("Applied", "Off", "On"),
                    value("Strength", "25.00%", "30.00%"),
                ],
            },
        ]
    );
    let said = batch.tip.said(&Translator::new(Locale::EnGb));
    assert!(
        said.contains("Grain; Applied, Off to On; Strength"),
        "{said}"
    );
}

#[test]
fn a_step_s_tooltip_has_a_row_a_control_then_who_and_when() {
    let history = photo_s(3);
    let tip = |locale, number: usize| {
        let lines = lines_in(Some(&history), locale);
        let line = (lines.into_iter())
            .find(|line| matches!(line.place, Place::Step { number: n, .. } if n == number))
            .expect("the step's line");
        line.tip
    };
    let when = || "21/10/2026, 17:52".to_owned();
    // One tool: its rows with no heading, the line naming it.
    assert_eq!(
        tip(Locale::EnGb, 2),
        Tip::Changes {
            tools: vec![Changed {
                heading: None,
                rows: vec![
                    value("Applied", "Off", "On"),
                    value("Strength", "25.00%", "30.00%"),
                ],
            }],
            by: vec!["You".to_owned(), when()],
        }
    );
    // A note beside who and when, the line keeping its tool's name.
    assert_eq!(
        tip(Locale::EnGb, 5),
        Tip::Changes {
            tools: vec![Changed {
                heading: None,
                rows: vec![
                    value("Exposure", "+0.700 EV", "+1.500 EV"),
                    value("Black level correction", "+0.0000", "+0.0100"),
                ],
            }],
            by: vec![
                "Brighter shadows".to_owned(),
                "Assistant".to_owned(),
                when()
            ],
        }
    );
    // Reset, the one step of several tools: each tool's rows under its title, its
    // note its line's name.
    assert_eq!(
        tip(Locale::EnGb, 4),
        Tip::Changes {
            tools: vec![
                Changed {
                    heading: Some("Exposure".to_owned()),
                    rows: vec![value("Exposure", "+0.950 EV", "+0.700 EV")],
                },
                Changed {
                    heading: Some("Grain".to_owned()),
                    rows: vec![
                        value("Applied", "On", "Off"),
                        value("Strength", "30.00%", "25.00%"),
                    ],
                },
            ],
            by: vec!["You".to_owned(), when()],
        }
    );
    // A default step: who and when alone.
    let applied = made(
        12,
        StepSource::Default,
        None,
        vec![change("exposure", None, vec![number("exposure", 0.0, 0.7)])],
    );
    let tr = Translator::new(Locale::EnGb);
    assert_eq!(
        super::tip(&applied, apertrust_tools::TOOLS, &tr),
        Tip::Changes {
            tools: Vec::new(),
            by: vec!["Default".to_owned(), when()],
        }
    );
    // For screen readers, plain text in the same order, in each language.
    let said = |locale, number| tip(locale, number).said(&Translator::new(locale));
    assert_eq!(
        said(Locale::EnGb, 1),
        "Exposure, +0.700 EV to +1.200 EV; You, 21/10/2026, 17:52"
    );
    assert_eq!(
        said(Locale::EnGb, 4),
        "Exposure; Exposure, +0.950 EV to +0.700 EV; Grain; Applied, On to Off; \
         Strength, 30.00% to 25.00%; You, 21/10/2026, 17:52"
    );
    assert_eq!(
        said(Locale::EnGb, 5),
        "Exposure, +0.700 EV to +1.500 EV; Black level correction, +0.0000 to +0.0100; \
         Brighter shadows, Assistant, 21/10/2026, 17:52"
    );
    assert_eq!(
        said(Locale::EnUs, 1),
        "Exposure, +0.700 EV to +1.200 EV; You, 10/21/2026, 5:52\u{202f}PM"
    );
    assert_eq!(
        said(Locale::Uk, 1),
        "Експозиція, з +0,700 EV на +1,200 EV; Ви, 21.10.2026, 17:52"
    );
    assert_eq!(
        said(Locale::Pl, 2),
        "Zastosowano, z Wył. na Wł.; Siła, z 25,00% na 30,00%; Ty, 21.10.2026, 17:52"
    );
}

#[test]
fn a_value_reads_as_its_row_writes_it_and_a_tool_this_build_lacks_by_its_name() {
    let tr = Translator::new(Locale::EnGb);
    let exposure = definition(apertrust_tools::TOOLS, "exposure");
    let words = |change: &ControlChange| control_change(exposure, change, &tr);
    let choice = ControlChange {
        control: "mode",
        before: ControlValue::Choice(1),
        after: ControlValue::Choice(0),
        mark: [None, None],
    };
    assert_eq!(words(&choice), value("Mode", "Automatic", "Manual"));
    let flag = ControlChange {
        control: "undo_exposure_compensation",
        before: ControlValue::Bool(true),
        after: ControlValue::Bool(false),
        mark: [None, None],
    };
    assert_eq!(
        words(&flag),
        value("Undo exposure compensation", "On", "Off")
    );
    let mut kept = number("exposure", 0.7, 0.7);
    assert_eq!(words(&kept), TipRow::Said("Exposure kept".to_owned()));
    kept.mark = [Some(Mark::Kept), None];
    assert_eq!(words(&kept), TipRow::Said("Exposure released".to_owned()));
    // A parameter no tool owns, by its name, with the decimals it needs.
    let black = ControlChange {
        control: "black",
        before: ControlValue::Number(0.0),
        after: ControlValue::Number(0.0125),
        mark: [None, None],
    };
    assert_eq!(
        control_change(None, &black, &tr),
        value("black", "0", "0.0125")
    );
    // A tool a newer build wrote: its stored name, nothing to describe.
    let newer = made(
        9,
        StepSource::You,
        None,
        vec![change("lens_2030", None, Vec::new())],
    );
    let history = History {
        end: 1,
        ..photo_s(0)
    };
    let history = History {
        steps: vec![newer],
        ..history
    };
    let lines = lines_in(Some(&history), Locale::EnGb);
    assert_eq!(lines[0].name, "lens_2030");
    assert_eq!(lines[0].tool, None);
    assert_eq!(lines[0].tip.said(&tr), "You, 21/10/2026, 17:52");
    // Beside a known tool, its title alone, with nothing after it.
    let both = made(
        10,
        StepSource::You,
        None,
        vec![
            change("exposure", None, vec![number("exposure", 0.7, 1.2)]),
            change("lens_2030", None, Vec::new()),
        ],
    );
    assert_eq!(
        tip(&both, apertrust_tools::TOOLS, &tr).said(&tr),
        "Exposure; Exposure, +0.700 EV to +1.200 EV; lens_2030; You, 21/10/2026, 17:52"
    );
    // A step that names nothing reads its source, never an empty line.
    let bare = made(11, StepSource::Auto, None, Vec::new());
    assert_eq!(line_name(&bare, apertrust_tools::TOOLS, &tr), "Auto");
}

/// A switch of Dynamic range's method is one step of the tool, its line "Dynamic range,
/// Method", its tooltip Method from AgX to Sigmoid (decision 142).
#[test]
fn a_switch_of_method_reads_dynamic_range_agx_to_sigmoid() {
    let tr = Translator::new(Locale::EnGb);
    let method = ControlChange {
        control: "method",
        before: ControlValue::Choice(1),
        after: ControlValue::Choice(0),
        mark: [None, Some(Mark::Kept)],
    };
    let switch = made(
        1,
        StepSource::You,
        None,
        vec![change("dynamic_range", None, vec![method])],
    );
    assert_eq!(
        line_name(&switch, apertrust_tools::TOOLS, &tr),
        "Dynamic range"
    );
    assert_eq!(
        tip(&switch, apertrust_tools::TOOLS, &tr).said(&tr),
        "Method, AgX to Sigmoid; You, 21/10/2026, 17:52"
    );
}

/// The History section drawn from a history the test holds, as the Tools panel draws
/// it, its header from its declaration and its ⋯'s items as the menu builder lists
/// them, and what it reported.
struct Scene {
    history: Option<History>,
    editable: bool,
    resettable: bool,
    /// What the ⋯ items can do, as the actions' state carries it.
    options: Options,
    /// The number of the photo's open.
    photo: Option<u64>,
    /// The tools that are not always on, each as its header's rocker shows it, from the
    /// mirror's values: every one on at its defaults at first.
    toggleable: Vec<(&'static str, Applied)>,
    actions: Vec<Pressed>,
    /// What its header asked for.
    pressed: Vec<header::Pressed>,
    /// The Tools panel's width; the theme's where none.
    panel: Option<f32>,
    /// Whether History is alone in its tab ([`HistoryTool::alone`]).
    alone: bool,
}

fn scene(look: Theme, size: egui::Vec2, history: Option<History>) -> Harness<'static, Scene> {
    scene_on(look, size, history, None)
}

/// [`scene`] on the platform `os`, where given.
fn scene_on(
    look: Theme,
    size: egui::Vec2,
    history: Option<History>,
    os: Option<egui::os::OperatingSystem>,
) -> Harness<'static, Scene> {
    let builder = harness().with_size(size);
    let builder = match os {
        Some(os) => builder.with_os(os),
        None => builder,
    };
    builder
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, look.clone());
            apertrust_ui::set_locale(ctx, Locale::EnGb);
        })
        .build_ui_state(
            |ui, scene: &mut Scene| {
                // The Tools panel at its usual width at the window's end, the photo's
                // surround before it, where a tooltip too wide for the panel goes.
                let t = theme(ui.ctx());
                let window = ui.max_rect();
                let side = egui::Rect::from_min_max(
                    pos2(
                        window.right() - scene.panel.unwrap_or(t.sizes.tools_panel),
                        window.top(),
                    ),
                    window.max,
                );
                ui.painter()
                    .rect_filled(window, 0.0, t.colors.photo_surround);
                ui.painter().rect_filled(side, 0.0, t.colors.panel);
                let history = scene.history.as_ref();
                let o = scene.options;
                let mut state = crate::actions::State {
                    unreadable: o.unreadable,
                    discard_why: discard_why(o),
                    ..crate::testing::actions::everything()
                };
                state.can.extend(o.can());
                let keymap = crate::actions::Keymap::defaults(registry(), ui.ctx().os());
                let head = Head {
                    open: true,
                    options: crate::menus::options(ui.ctx(), ID, bound(&keymap), &state),
                    enabled: history.is_some(),
                    photo: scene.photo,
                    ..Head::default()
                };
                let tools = apertrust_tools::TOOLS;
                let (mut pressed, mut actions) = (Vec::new(), Vec::new());
                ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let (toggleable, editable) = (&scene.toggleable, scene.editable);
                    let page = |ui: &mut egui::Ui| {
                        list(
                            ui,
                            history,
                            tools,
                            &nothing_now(),
                            toggleable,
                            editable,
                            today(),
                            scene.alone,
                        )
                    };
                    (pressed, actions) = tab(ui, registry(), head, scene.resettable, page, |_| {});
                });
                scene.actions.extend(actions);
                scene.pressed.extend(pressed);
            },
            Scene {
                options: options(history.as_ref(), true, false),
                photo: None,
                history,
                editable: true,
                resettable: true,
                toggleable: (apertrust_tools::TOOLS.iter())
                    .map(|tool| tool.definition())
                    .filter(|definition| !definition.always_on)
                    .map(|definition| (definition.tool.id, Applied::AtDefaults))
                    .collect(),
                actions: Vec::new(),
                pressed: Vec::new(),
                panel: None,
                alone: true,
            },
        )
}

fn photo_scene(end: usize) -> Harness<'static, Scene> {
    scene(
        Theme::default(),
        egui::vec2(320.0, 520.0),
        Some(photo_s(end)),
    )
}

/// The list's line named `name`, or "`name`, what changed".
fn item<'a>(harness: &'a Harness<'_, Scene>, name: &'a str) -> egui_kittest::Node<'a> {
    let named = |node: &egui_kittest::Node<'_>| {
        let label = node.accesskit_node().label().unwrap_or_default();
        label == name || label.starts_with(&format!("{name}, "))
    };
    (harness.query_all_by_role(AccessRole::TreeItem))
        .find(named)
        .unwrap_or_else(|| panic!("no line {name}"))
}

/// Whether a line named `name` is shown.
fn shows(harness: &Harness<'_, Scene>, name: &str) -> bool {
    (harness.query_all_by_role(AccessRole::TreeItem)).any(|node| {
        let label = node.accesskit_node().label().unwrap_or_default();
        label == name || label.starts_with(&format!("{name}, "))
    })
}

/// Opens or closes the group named `name` with a click on its chevron.
fn chevron(harness: &mut Harness<'_, Scene>, name: &str) {
    let line = item(harness, name).rect();
    let at = pos2(line.left() + 56.0, line.center().y);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

#[test]
fn a_click_goes_to_a_step_and_shift_click_opens_its_tool() {
    let mut harness = photo_scene(3);
    harness.run();
    item(&harness, "Step 1: Exposure").click();
    harness.run();
    item(&harness, "Step 5: Exposure").click();
    harness.run();
    item(&harness, "Original").click();
    harness.run();
    // The end where it is: nothing, as darktable's click on its active item.
    item(&harness, "Step 3: Exposure").click();
    harness.run();
    assert_eq!(
        harness.state().actions,
        [
            Pressed::GoTo(Some(StepId(0xa1))),
            Pressed::GoTo(Some(StepId(0xa5))),
            Pressed::GoTo(None),
        ]
    );
    harness.state_mut().actions.clear();
    // Shift-click opens the tool, of a step, the end's too; Original has none.
    let shift_click = |harness: &mut Harness<'_, Scene>, name: &str| {
        item(harness, name).click_modifiers(egui::Modifiers::SHIFT);
        harness.run();
    };
    shift_click(&mut harness, "Step 2: Grain");
    shift_click(&mut harness, "Step 3: Exposure");
    shift_click(&mut harness, "Original");
    assert_eq!(
        harness.state().actions,
        [Pressed::Open("grain"), Pressed::Open("exposure")]
    );
    // On a photo that takes no edit, a click goes nowhere; Shift-click still opens.
    harness.state_mut().actions.clear();
    harness.state_mut().editable = false;
    harness.run();
    item(&harness, "Step 1: Exposure").click();
    harness.run();
    item(&harness, "Step 2: Grain").click();
    harness.run();
    shift_click(&mut harness, "Step 2: Grain");
    assert_eq!(harness.state().actions, [Pressed::Open("grain")]);
}

/// The rocker named `name`, if drawn: its pressed state, a toggle's.
fn rocker(harness: &Harness<'_, Scene>, name: &str) -> Option<Option<Toggled>> {
    (harness.query_by_role_and_label(AccessRole::Button, name))
        .map(|node| node.accesskit_node().toggled())
}

/// Whether any rocker is drawn.
fn any_rocker(harness: &Harness<'_, Scene>) -> bool {
    (harness.query_all_by_role(AccessRole::Button)).any(|node| {
        let label = node.accesskit_node().label().unwrap_or_default();
        label.starts_with("Apply ")
    })
}

/// Sets whether `tool`, not always on, is on, as the mirror's values would report it.
fn turned(harness: &mut Harness<'_, Scene>, tool: &str, on: bool) {
    let toggleable = &mut harness.state_mut().toggleable;
    let at = toggleable.iter().position(|(id, _)| *id == tool).unwrap();
    toggleable[at].1 = if on {
        Applied::AtDefaults
    } else {
        Applied::Off
    };
    harness.run();
}

/// The rocker's toggle of `tool`, turning it on where `on`.
fn enable(tool: &'static str, on: bool) -> Pressed {
    Pressed::Enable { tool, on }
}

/// The primary button pressed or let go at `at`.
fn button(harness: &mut Harness<'_, Scene>, at: egui::Pos2, pressed: bool) {
    harness.event(egui::Event::PointerMoved(at));
    harness.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
}

/// Whether the line named `name` has its name struck through: a level line across its
/// name's middle.
fn struck(harness: &Harness<'_, Scene>, name: &str) -> bool {
    fn level(shape: &egui::Shape, within: egui::Rect) -> bool {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| level(shape, within)),
            egui::Shape::LineSegment { points: [a, b], .. } => {
                a.y == b.y && (b.x - a.x).abs() > 8.0 && within.contains(*a)
            }
            _ => false,
        }
    }
    let line = item(harness, name).rect();
    let middle = egui::Rect::from_center_size(line.center(), vec2(line.width(), 6.0));
    (harness.output().shapes.iter()).any(|clipped| level(&clipped.shape, middle))
}

/// The rocker at the end of a step's line of a switched tool (decision 115): none at rest,
/// the tool on or off; under the pointer, the header's rocker, named as it is, pressed
/// while the tool is on and described by the tool's state; a click turning the tool off,
/// then on, and going to no step. With the line's focus, and with its own after Tab,
/// where Space and Enter toggle it. On a photo that takes no edits it shows the state
/// and takes no click.
#[test]
fn the_rocker_toggles_its_switched_tool() {
    const GRAIN: &str = "Apply Grain";
    let mut harness = photo_scene(3);
    harness.run();
    assert!(!any_rocker(&harness));
    // Off, no crossed-out rocker at rest either: its lines struck through say so.
    turned(&mut harness, "grain", false);
    assert!(!any_rocker(&harness));
    turned(&mut harness, "grain", true);
    item(&harness, "Step 2: Grain").hover();
    harness.run();
    assert_eq!(rocker(&harness, GRAIN), Some(Some(Toggled::True)));
    // Described as the header's rocker is.
    let said = |harness: &Harness<'_, Scene>| {
        let node = harness.get_by_role_and_label(AccessRole::Button, GRAIN);
        node.accesskit_node().description().unwrap_or_default()
    };
    assert_eq!(said(&harness), "Applied at its defaults");
    harness
        .get_by_role_and_label(AccessRole::Button, GRAIN)
        .click();
    harness.run();
    assert_eq!(harness.state().actions, [enable("grain", false)]);
    // Off: not pressed, and a click turns it on.
    harness.state_mut().actions.clear();
    turned(&mut harness, "grain", false);
    assert_eq!(rocker(&harness, GRAIN), Some(Some(Toggled::False)));
    assert_eq!(said(&harness), "Not applied");
    harness
        .get_by_role_and_label(AccessRole::Button, GRAIN)
        .click();
    harness.run();
    assert_eq!(harness.state().actions, [enable("grain", true)]);
    // The keys: the line's focus shows it, Tab moves the focus onto it, and Space and
    // Enter there toggle it.
    harness.state_mut().actions.clear();
    turned(&mut harness, "grain", true);
    harness.remove_cursor();
    harness.run();
    assert!(!any_rocker(&harness));
    item(&harness, "Step 2: Grain").focus();
    harness.run();
    assert!(rocker(&harness, GRAIN).is_some());
    harness.key_press(Key::Tab);
    harness.run();
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(AccessRole::Button, GRAIN)
            .is_focused()
    );
    for key in [Key::Space, Key::Enter] {
        harness.key_press(key);
        harness.run();
    }
    assert_eq!(
        harness.state().actions,
        [enable("grain", false), enable("grain", false)]
    );
    assert!(
        harness
            .get_by_role_and_label(AccessRole::Button, GRAIN)
            .is_focused()
    );
    // A photo that takes no edits: the state shown, no click taken.
    harness.state_mut().actions.clear();
    harness.state_mut().editable = false;
    turned(&mut harness, "grain", false);
    item(&harness, "Step 2: Grain").hover();
    harness.run();
    let node = harness.get_by_role_and_label(AccessRole::Button, GRAIN);
    assert_eq!(node.accesskit_node().toggled(), Some(Toggled::False));
    assert!(node.accesskit_node().is_disabled());
    let at = node.rect().center();
    button(&mut harness, at, true);
    button(&mut harness, at, false);
    harness.run();
    assert!(harness.state().actions.is_empty());
    assert!(struck(&harness, "Step 2: Grain"));
}

/// The rocker on a step of a tool on by default, Exposure (decision 115): under the pointer
/// alone, a click turning it off, then on, as on a switched tool's. At Original, every
/// step after the end, none.
#[test]
fn the_rocker_toggles_a_tool_on_by_default() {
    const EXPOSURE: &str = "Apply Exposure";
    let mut harness = photo_scene(3);
    harness.remove_cursor();
    harness.run();
    assert!(!any_rocker(&harness));
    item(&harness, "Step 3: Exposure").hover();
    harness.run();
    assert_eq!(rocker(&harness, EXPOSURE), Some(Some(Toggled::True)));
    harness
        .get_by_role_and_label(AccessRole::Button, EXPOSURE)
        .click();
    harness.run();
    assert_eq!(harness.state().actions, [enable("exposure", false)]);
    turned(&mut harness, "exposure", false);
    assert_eq!(rocker(&harness, EXPOSURE), Some(Some(Toggled::False)));
    harness
        .get_by_role_and_label(AccessRole::Button, EXPOSURE)
        .click();
    harness.run();
    assert_eq!(
        harness.state().actions,
        [enable("exposure", false), enable("exposure", true)]
    );
    // At Original every step is after the end: no rocker.
    let mut harness = photo_scene(0);
    turned(&mut harness, "exposure", false);
    item(&harness, "Step 1: Exposure").hover();
    harness.run();
    assert!(!any_rocker(&harness));
}

/// The rocker is on a step up to the history's end alone, the end's own among them: none
/// on a step after it, which does not apply.
#[test]
fn the_rocker_is_on_a_step_up_to_the_end_alone() {
    let mut harness = photo_scene(2);
    harness.run();
    item(&harness, "Step 3: Exposure").hover();
    harness.run();
    assert!(!any_rocker(&harness));
    item(&harness, "Step 2: Grain").hover();
    harness.run();
    assert!(rocker(&harness, "Apply Grain").is_some());
    item(&harness, "Step 1: Exposure").hover();
    harness.run();
    assert!(rocker(&harness, "Apply Exposure").is_some());
}

/// While a switched tool is off its name is struck through on its lines, and only on
/// its own: not on another tool's, nor on Reset's, which names several; its lines'
/// descriptions say first that it is not applied.
#[test]
fn a_tool_s_lines_are_struck_through_while_it_is_off() {
    let steps = (1..=4)
        .map(|n| step(n, &[if n % 2 == 0 { "grain" } else { "vignetting" }], None))
        .collect();
    let mut harness = scene(
        Theme::default(),
        egui::vec2(320.0, 400.0),
        Some(history(4, steps, None, None)),
    );
    harness.remove_cursor();
    harness.run();
    let lines = [
        "Step 1: Vignetting",
        "Step 2: Grain",
        "Step 3: Vignetting",
        "Step 4: Grain",
    ];
    let struck_lines = |harness: &Harness<'_, Scene>| {
        (lines.iter().copied())
            .filter(|line| struck(harness, line))
            .collect::<Vec<_>>()
    };
    assert!(struck_lines(&harness).is_empty());
    turned(&mut harness, "grain", false);
    assert_eq!(struck_lines(&harness), ["Step 2: Grain", "Step 4: Grain"]);
    turned(&mut harness, "grain", true);
    assert!(struck_lines(&harness).is_empty());
    let mut harness = photo_scene(3);
    harness.remove_cursor();
    let said = |harness: &Harness<'_, Scene>, name| {
        let node = item(harness, name).accesskit_node();
        node.description().unwrap_or_default().to_owned()
    };
    assert!(!said(&harness, "Step 2: Grain").starts_with("Not applied"));
    turned(&mut harness, "grain", false);
    assert!(struck(&harness, "Step 2: Grain"));
    assert!(!struck(&harness, "Step 4: Reset"));
    assert!(!struck(&harness, "Step 3: Exposure"));
    // Screen readers hear it too, as a later step's: "Not applied" first.
    assert!(said(&harness, "Step 2: Grain").starts_with("Not applied\n"));
    assert!(!said(&harness, "Step 3: Exposure").starts_with("Not applied"));
}

/// A press on a line's rocker before the rocker is drawn, the pointer arriving and pressing in
/// one frame, as a tap does, is the rocker's: its release toggles the tool and goes to no
/// step.
#[test]
fn a_press_on_a_rocker_not_yet_drawn_toggles_its_tool() {
    let mut harness = photo_scene(3);
    harness.remove_cursor();
    harness.run();
    assert!(!any_rocker(&harness));
    let line = item(&harness, "Step 2: Grain").rect();
    let at = egui::pos2(
        line.right() - rocker_slot(&Theme::default()).x / 2.0,
        line.center().y,
    );
    harness.state_mut().actions.clear();
    // Both in one frame: the harness gives each event it queues a frame of its own.
    let events = &mut harness.input_mut().events;
    events.push(egui::Event::PointerMoved(at));
    events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    assert!(harness.state().actions.is_empty());
    button(&mut harness, at, false);
    harness.run();
    assert_eq!(harness.state().actions, [enable("grain", false)]);
}

/// A press on the rocker's place on a step after the end, where no rocker is offered, is
/// no rocker's, though the end moves past that step before it is let go: its release
/// toggles nothing.
#[test]
fn a_press_where_no_rocker_is_offered_toggles_nothing_when_the_end_moves() {
    let mut harness = photo_scene(1);
    harness.remove_cursor();
    harness.run();
    let line = item(&harness, "Step 2: Grain").rect();
    let at = egui::pos2(
        line.right() - rocker_slot(&Theme::default()).x / 2.0,
        line.center().y,
    );
    harness.state_mut().actions.clear();
    let events = &mut harness.input_mut().events;
    events.push(egui::Event::PointerMoved(at));
    events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    assert!(!any_rocker(&harness));
    // The end moves past the step while the button is down.
    harness.state_mut().history = Some(photo_s(3));
    harness.step();
    button(&mut harness, at, false);
    harness.run();
    let actions = &harness.state().actions;
    assert!(
        !actions.iter().any(|a| matches!(a, Pressed::Enable { .. })),
        "{actions:?}"
    );
}

/// A tap on a line's rocker, the pointer arriving, pressing and letting go in one frame,
/// toggles the tool and goes to no step.
#[test]
fn a_tap_on_a_rocker_toggles_its_tool() {
    let mut harness = photo_scene(3);
    harness.remove_cursor();
    harness.run();
    let line = item(&harness, "Step 2: Grain").rect();
    let at = egui::pos2(
        line.right() - rocker_slot(&Theme::default()).x / 2.0,
        line.center().y,
    );
    harness.state_mut().actions.clear();
    // All in one frame: the harness gives each event it queues a frame of its own.
    let events = &mut harness.input_mut().events;
    events.push(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();
    assert_eq!(harness.state().actions, [enable("grain", false)]);
}

/// A context click on the rocker is the line's: a Control-click on the Mac, and a
/// right-click, open the step's menu, as on the rest of the line, and never toggle the
/// tool.
#[test]
fn a_context_click_on_the_rocker_opens_the_step_s_menu_and_never_toggles() {
    let control = egui::Modifiers {
        ctrl: true,
        ..egui::Modifiers::NONE
    };
    for (os, button, modifiers) in [
        (
            egui::os::OperatingSystem::Mac,
            egui::PointerButton::Primary,
            control,
        ),
        (
            egui::os::OperatingSystem::Nix,
            egui::PointerButton::Secondary,
            egui::Modifiers::NONE,
        ),
    ] {
        let size = egui::vec2(320.0, 520.0);
        let mut harness = scene_on(Theme::default(), size, Some(photo_s(3)), Some(os));
        harness.run();
        item(&harness, "Step 2: Grain").hover();
        harness.run();
        let at = harness
            .get_by_role_and_label(AccessRole::Button, "Apply Grain")
            .rect()
            .center();
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers,
            });
            harness.run();
        }
        let actions = &harness.state().actions;
        assert!(
            !actions.iter().any(|a| matches!(a, Pressed::Enable { .. })),
            "{os:?}: {actions:?}"
        );
        assert!(
            matches!(
                actions[..],
                [Pressed::Menu(StepMenu {
                    step: StepId(0xa2),
                    number: 2,
                    ..
                })]
            ),
            "{os:?}: {actions:?}"
        );
    }
}

/// The rocker as the board draws it: the pointer on Grain's rocker, lit, no tooltip shown;
/// then Grain turned off, the rocker Off and Grain's name struck through.
#[test]
fn the_rocker_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    let mut harness = scene(
        Theme::builtin(Builtin::Dark),
        egui::vec2(640.0, 480.0),
        Some(photo_s(3)),
    );
    harness.run();
    item(&harness, "Step 2: Grain").hover();
    harness.run();
    let at = harness
        .get_by_role_and_label(AccessRole::Button, "Apply Grain")
        .rect()
        .center();
    harness.event(egui::Event::PointerMoved(at));
    harness.run();
    harness.snapshot("history-tab-rocker");
    results.extend(harness.take_snapshot_results());
    turned(&mut harness, "grain", false);
    harness.snapshot("history-tab-rocker-off");
    results.extend(harness.take_snapshot_results());
}

/// The rocker is on a step of a tool that is not always on alone, switched or on by
/// default: none on a step of an always-on tool, the default steps' among them, on
/// Reset's line, a group's or the Defaults', nor on Original.
#[test]
fn the_rocker_is_on_a_step_of_a_tool_not_always_on_alone() {
    let mut harness = photo_scene(3);
    harness.run();
    for name in ["Step 4: Reset", "Original"] {
        item(&harness, name).hover();
        harness.run();
        assert!(!any_rocker(&harness), "{name}");
    }
    for (name, rocker_name) in [
        ("Step 2: Grain", "Apply Grain"),
        ("Step 3: Exposure", "Apply Exposure"),
    ] {
        item(&harness, name).hover();
        harness.run();
        assert!(rocker(&harness, rocker_name).is_some(), "{name}");
    }
    let mut harness = scene(
        Theme::default(),
        egui::vec2(320.0, 900.0),
        Some(with_defaults(styled(6), 4)),
    );
    harness.run();
    for name in [
        "Steps 13 to 15: Warm film",
        "Steps 1 to 10: Defaults",
        "Step 1: Raw black/white point",
    ] {
        item(&harness, name).hover();
        harness.run();
        assert!(!any_rocker(&harness), "{name}");
    }
}

/// The default steps are inside the Defaults' group, closed at first: a click on the
/// group goes to its last step, as a batch's does, a click on one inside it to it, and
/// Shift-click opens its tool.
#[test]
fn a_click_on_the_defaults_goes_to_their_last_step() {
    let mut harness = scene(
        Theme::default(),
        egui::vec2(320.0, 640.0),
        Some(with_defaults(photo_s(5), DEFAULT_STEPS + 3)),
    );
    harness.run();
    let group = "Steps 1 to 10: Defaults";
    assert!(!shows(&harness, "Step 1: Raw black/white point"));
    item(&harness, group).click();
    harness.run();
    chevron(&mut harness, group);
    item(&harness, "Step 1: Raw black/white point").click();
    harness.run();
    item(&harness, "Step 2: Demosaic").click_modifiers(egui::Modifiers::SHIFT);
    harness.run();
    assert_eq!(
        harness.state().actions,
        [
            Pressed::GoTo(Some(StepId(0xd9))),
            Pressed::GoTo(Some(StepId(0xd0))),
            Pressed::Open("demosaic"),
        ]
    );
}

/// A line's hover band says it takes a click or a Shift-click: a step always, its
/// Shift-click opening its tool; Original only while a click on it goes somewhere,
/// not at end 0 nor on a photo that takes no edit.
#[test]
fn the_hover_band_marks_a_line_that_takes_a_click_or_a_shift_click() {
    let lines = |end| lines_in(Some(&photo_s(end)), Locale::EnGb);
    let named = |lines: &[Line], name: &str| {
        (lines.iter().find(|line| line.name == name).cloned()).expect(name)
    };
    let at_0 = lines(0);
    assert!(!named(&at_0, "Original").takes(true));
    assert!(named(&at_0, "Grain").takes(true));
    assert!(named(&at_0, "Grain").takes(false));
    let at_3 = lines(3);
    assert!(named(&at_3, "Original").takes(true));
    assert!(!named(&at_3, "Original").takes(false));
    assert!(named(&at_3, "Grain").takes(false));
}

/// At end 0, a click on Original changes nothing: the end is there already, Original
/// chosen, the default steps' group undone with the photo's steps.
#[test]
fn at_end_0_a_click_on_original_goes_nowhere() {
    let mut harness = scene(
        Theme::default(),
        egui::vec2(320.0, 640.0),
        Some(with_defaults(photo_s(5), 0)),
    );
    harness.run();
    let selected =
        |harness: &Harness<'_, Scene>, name| item(harness, name).accesskit_node().is_selected();
    assert_eq!(selected(&harness, "Original"), Some(true));
    assert_eq!(selected(&harness, "Steps 1 to 10: Defaults"), Some(false));
    item(&harness, "Original").click();
    harness.run();
    assert!(harness.state().actions.is_empty());
    item(&harness, "Step 11: Exposure").click();
    harness.run();
    assert_eq!(harness.state().actions, [Pressed::GoTo(Some(StepId(0xa1)))]);
}

/// What the options offer, from what `History` tells: Compress where a step follows the
/// end or is not a default one, Truncate where one lies after the end, a default one
/// among them, Discard where the history is not a new photo's; none where the photo
/// takes no edits, Discard alone where its history cannot be read.
#[test]
fn the_options_offer_only_what_the_history_shows_they_can_do() {
    let options = |history: &History, takes, unreadable| {
        let o = options(Some(history), takes, unreadable);
        (o.compress, o.truncate, o.discard)
    };
    let steps = photo_s(3);
    let last = steps.steps.len();
    assert_eq!(options(&steps, true, false), (true, true, true));
    // At the last step, nothing after the end to drop.
    let at_last = History {
        end: last,
        ..steps.clone()
    };
    assert_eq!(options(&at_last, true, false), (true, false, true));
    // At Original every step is after the end.
    assert_eq!(
        options(&with_defaults(photo_s(0), 0), true, false),
        (true, true, true)
    );
    // A new photo's default steps alone, the end after them: nothing to do. The end
    // among them: Compress and Truncate drop the later ones, and Discard applies them
    // all again.
    let defaults = |end| History {
        steps: with_defaults(photo_s(0), 0).steps[..DEFAULT_STEPS].to_vec(),
        end,
        ..photo_s(0)
    };
    assert_eq!(
        options(&defaults(DEFAULT_STEPS), true, false),
        (false, false, false)
    );
    assert_eq!(options(&defaults(4), true, false), (true, true, true));
    // Not live, or open for viewing only: nothing, but Discard on an unreadable one.
    assert_eq!(options(&steps, false, false), (false, false, false));
    assert_eq!(options(&steps, false, true), (false, false, true));
    let none = super::options(None, false, true);
    assert_eq!(
        (none.compress, none.truncate, none.discard),
        (false, false, true)
    );
    assert_eq!(super::options(None, true, false), Options::default());
}

/// What a step's menu's items can do on a step (decision 91): Go to Step anywhere but
/// the end; Truncate after Here where a step lies after it, a default step alone among
/// them; nothing on a step the history no longer holds.
#[test]
fn a_step_s_menu_offers_what_its_step_can_do() {
    let history = with_defaults(photo_s(0), DEFAULT_STEPS + 3);
    let at = |id, tool| stepping(Some(&history), StepId(id), tool);
    let stepped = |end, tool, truncate| {
        Some(Stepping {
            end,
            tool,
            truncate,
        })
    };
    // The end, the person's third step, with two after it.
    assert_eq!(at(0xa3, true), stepped(true, true, true));
    // The last: nothing after it to drop.
    assert_eq!(at(0xa5, false), stepped(false, false, false));
    // A default step, the person's steps after it.
    assert_eq!(at(0xd0, true), stepped(false, true, true));
    // Default steps alone after it, which it drops too.
    let defaults = History {
        steps: history.steps[..DEFAULT_STEPS].to_vec(),
        end: 2,
        ..history.clone()
    };
    let first = stepping(Some(&defaults), StepId(0xd0), true);
    assert_eq!(first, stepped(false, true, true));
    assert_eq!(at(0xff, true), None);
    assert_eq!(stepping(None, StepId(0xa1), true), None);
}

/// Opens the header's options, ⋯.
fn open_options(harness: &mut Harness<'_, Scene>) {
    harness
        .get_by_role_and_label(AccessRole::Button, "History options")
        .click();
    harness.run();
}

/// The registry action `id`, as History's header runs it.
fn run(id: crate::actions::ActionId) -> header::Pressed {
    header::Pressed::Run(id)
}

/// The header's ⋯, its declared items: Compress History, Truncate History, an item of
/// its own, Create a Style… and Discard History…, each with its tip, each running its
/// registry action; where one cannot run it is disabled and runs nothing.
#[test]
fn the_options_compress_truncate_and_discard_each_an_item_of_its_own() {
    use crate::actions::ActionId;
    let mut harness = photo_scene(3);
    harness.run();
    open_options(&mut harness);
    for name in [
        "Compress History",
        "Truncate History",
        "Create a Style…",
        "Discard History…",
    ] {
        let item = harness.get_by_role_and_label(AccessRole::MenuItem, name);
        assert!(!item.accesskit_node().is_disabled(), "{name}");
    }
    // ⋯ again closes it.
    open_options(&mut harness);
    for (name, id) in [
        ("Compress History", ActionId::COMPRESS_HISTORY),
        ("Truncate History", ActionId::TRUNCATE_HISTORY),
        ("Create a Style…", ActionId::CREATE_STYLE),
        ("Discard History…", ActionId::DISCARD_HISTORY),
    ] {
        harness.state_mut().pressed.clear();
        open_options(&mut harness);
        harness
            .get_by_role_and_label(AccessRole::MenuItem, name)
            .click();
        harness.run();
        assert_eq!(harness.state().pressed, [run(id)], "{name}");
    }
    assert!(harness.state().actions.is_empty());
    // With nothing after the end, Truncate History is disabled.
    harness.state_mut().pressed.clear();
    let last = photo_s(3).steps.len();
    harness.state_mut().options = options(Some(&photo_s(last)), true, false);
    open_options(&mut harness);
    let truncate = harness.get_by_role_and_label(AccessRole::MenuItem, "Truncate History");
    assert!(truncate.accesskit_node().is_disabled());
    truncate.click();
    harness.run();
    assert!(harness.state().pressed.is_empty());
    open_options(&mut harness);
    // Where nothing can run, each is disabled and a click runs nothing.
    harness.state_mut().options = Options::default();
    open_options(&mut harness);
    for name in ["Compress History", "Discard History…"] {
        let item = harness.get_by_role_and_label(AccessRole::MenuItem, name);
        assert!(item.accesskit_node().is_disabled(), "{name}");
        item.click();
        harness.run();
    }
    assert!(harness.state().pressed.is_empty());
}

/// History's ⋯, a utility's (decision 91): the app's Reset first, before its own items,
/// enabled as its ↺, Reset edit, is and running as it does; no Copy Settings or Paste
/// Settings, which are a processing tool's.
#[test]
fn the_options_begin_with_reset_as_the_header_s() {
    let mut harness = photo_scene(3);
    harness.run();
    open_options(&mut harness);
    let top = |h: &Harness<'_, Scene>, words: &str| {
        h.get_by_role_and_label(AccessRole::MenuItem, words)
            .rect()
            .top()
    };
    assert!(top(&harness, "Reset") < top(&harness, "Compress History"));
    assert!(harness.query_by_label("Copy Settings").is_none());
    assert!(harness.query_by_label("Paste Settings").is_none());
    harness
        .get_by_role_and_label(AccessRole::MenuItem, "Reset")
        .click();
    harness.run();
    assert_eq!(
        harness.state().pressed,
        [run(crate::actions::ActionId::RESET)]
    );
    harness.state_mut().pressed.clear();
    harness.state_mut().resettable = false;
    open_options(&mut harness);
    let reset = harness.get_by_role_and_label(AccessRole::MenuItem, "Reset");
    assert!(reset.accesskit_node().is_disabled());
    reset.click();
    harness.run();
    assert!(harness.state().pressed.is_empty());
}

/// A menu opened for one photo closes as another opens, and chooses nothing for it.
#[test]
fn the_options_menu_closes_as_another_photo_opens() {
    let mut harness = photo_scene(3);
    harness.state_mut().photo = Some(1);
    harness.run();
    open_options(&mut harness);
    assert!(harness.query_by_label("Compress History").is_some());
    harness.state_mut().photo = Some(2);
    harness.run();
    harness.run();
    assert!(harness.query_by_label("Compress History").is_none());
    assert!(harness.state().pressed.is_empty());
    // Opened for this photo, it chooses for it.
    open_options(&mut harness);
    harness
        .get_by_role_and_label(AccessRole::MenuItem, "Compress History")
        .click();
    harness.run();
    let compress = run(crate::actions::ActionId::COMPRESS_HISTORY);
    assert_eq!(harness.state().pressed, [compress]);
}

/// Discard History…'s tip where no alert can be shown: the setting's way out where the
/// edit reads whole, none where it cannot be read, which always asks.
#[test]
fn where_no_alert_can_be_shown_discard_says_why() {
    let blocked = |unreadable| Options {
        no_alert: true,
        unreadable,
        ..Options::default()
    };
    assert_eq!(discard_why(Options::default()), None);
    assert_eq!(
        discard_why(blocked(false)),
        Some("history-discard-no-alert")
    );
    assert_eq!(
        discard_why(blocked(true)),
        Some("history-discard-no-alert-unreadable")
    );
}

/// What Compress History drops that the person has not seen go: the steps after the End, all
/// of them at Original, none with the End at the last step.
#[test]
fn compress_drops_the_steps_after_the_end_which_it_asks_about() {
    let steps = photo_s(0);
    let total = steps.steps.len();
    assert!(total > 2, "{total}");
    let at = |end| History {
        end,
        ..steps.clone()
    };
    assert_eq!(compress_drops(&at(total)), None);
    assert_eq!(compress_drops(&at(total - 1)), Some(Drops::After(1)));
    assert_eq!(compress_drops(&at(1)), Some(Drops::After(total - 1)));
    assert_eq!(compress_drops(&at(0)), Some(Drops::All(total)));
    // An End past the last step, as a log shortened under it, drops nothing.
    assert_eq!(compress_drops(&at(total + 6)), None);
    // The default steps count, as the list numbers them.
    let defaults = with_defaults(photo_s(0), DEFAULT_STEPS + 3);
    let total = defaults.steps.len();
    assert_eq!(
        compress_drops(&History {
            end: 0,
            ..defaults.clone()
        }),
        Some(Drops::All(total))
    );
    assert_eq!(
        compress_drops(&History {
            end: total - 2,
            ..defaults
        }),
        Some(Drops::After(2))
    );
}

/// What Compress up to Here drops on a step: the steps after it, default ones among them,
/// none on the last step or on one the history no longer holds.
#[test]
fn compress_up_to_here_drops_the_steps_after_its_step() {
    let history = with_defaults(photo_s(0), 0);
    let total = history.steps.len();
    let ids: Vec<_> = history.steps.iter().map(|step| step.id).collect();
    assert_eq!(step_drops(&history, ids[total - 1]), None);
    assert_eq!(step_drops(&history, ids[total - 2]), Some(Drops::After(1)));
    // The first default step, with everything after it, the End where it is.
    assert_eq!(step_drops(&history, ids[0]), Some(Drops::After(total - 1)));
    assert_eq!(step_drops(&history, StepId(0xff)), None);
}

/// Compress History's reason where only the missing alert stops it; Compress up to Here
/// rests on the history alone.
#[test]
fn where_no_alert_can_be_shown_compress_says_why_and_rests() {
    assert_eq!(compress_why(Options::default()), None);
    let blocked = Options {
        compress: true,
        compress_no_alert: true,
        ..Options::default()
    };
    assert_eq!(compress_why(blocked), Some("history-compress-no-alert"));
    let can = |options: Options, id| {
        (options.can().into_iter())
            .find(|(action, _)| *action == id)
            .map(|(_, can)| can)
    };
    assert_eq!(can(blocked, ActionId::COMPRESS_HISTORY), Some(false));
    assert_eq!(can(blocked, ActionId::STEP_COMPRESS), Some(true));
    let free = Options {
        compress_no_alert: false,
        ..blocked
    };
    assert_eq!(can(free, ActionId::COMPRESS_HISTORY), Some(true));
}

/// The options as the board draws them, Truncate History an item of its own.
#[test]
fn the_options_are_photographed() {
    let mut harness = scene(
        Theme::builtin(Builtin::Dark),
        egui::vec2(480.0, 360.0),
        Some(photo_s(3)),
    );
    harness.run();
    open_options(&mut harness);
    harness.snapshot("history-tab-options");
}

#[test]
fn reset_in_the_header_runs_while_the_edit_holds_anything() {
    let mut harness = photo_scene(3);
    harness.run();
    harness
        .get_by_role_and_label(AccessRole::Button, "Reset edit")
        .click();
    harness.run();
    let reset = run(crate::actions::ActionId::RESET);
    assert_eq!(harness.state().pressed, [reset]);
    harness.state_mut().pressed.clear();
    harness.state_mut().resettable = false;
    harness.run();
    let reset = harness.get_by_role_and_label(AccessRole::Button, "Reset edit");
    assert!(reset.accesskit_node().is_disabled());
    reset.click();
    harness.run();
    assert!(harness.state().pressed.is_empty());
    // The header opens and closes the section, as every section's.
    harness
        .get_by_role_and_label(AccessRole::Button, "History")
        .click();
    harness.run();
    assert_eq!(harness.state().pressed, [header::Pressed::Toggle]);
}

#[test]
fn the_arrows_move_between_lines_and_enter_goes_to_the_step() {
    let mut harness = photo_scene(3);
    harness.run();
    item(&harness, "Step 3: Exposure").focus();
    harness.run();
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    assert!(
        item(&harness, "Step 2: Grain")
            .accesskit_node()
            .is_focused()
    );
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    harness.key_press(egui::Key::ArrowUp);
    harness.run();
    harness.key_press(egui::Key::ArrowUp);
    harness.run();
    assert!(
        item(&harness, "Step 3: Exposure")
            .accesskit_node()
            .is_focused()
    );
    harness.key_press(egui::Key::ArrowUp);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(harness.state().actions, [Pressed::GoTo(Some(StepId(0xa4)))]);
    // Home the newest line, End Original, and neither leaves the list.
    let focused = |harness: &Harness<'_, Scene>, name| item(harness, name).is_focused();
    harness.key_press(egui::Key::End);
    harness.run();
    assert!(focused(&harness, "Original"));
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    assert!(focused(&harness, "Original"));
    harness.key_press(egui::Key::Home);
    harness.run();
    assert!(focused(&harness, "Step 5: Exposure"));
    harness.key_press(egui::Key::ArrowUp);
    harness.run();
    assert!(focused(&harness, "Step 5: Exposure"));
    // → opens the Defaults, the default steps' group, and goes into them open; ← goes
    // back to their line and closes them.
    let mut harness = scene(
        Theme::default(),
        egui::vec2(320.0, 640.0),
        Some(with_defaults(photo_s(5), DEFAULT_STEPS + 5)),
    );
    harness.run();
    let group = "Steps 1 to 10: Defaults";
    item(&harness, "Step 15: Exposure").focus();
    harness.run();
    harness.key_press(egui::Key::End);
    harness.run();
    harness.key_press(egui::Key::ArrowUp);
    harness.run();
    assert!(focused(&harness, group));
    harness.key_press(egui::Key::ArrowRight);
    harness.run();
    assert!(shows(&harness, "Step 10: Dynamic range"));
    assert!(focused(&harness, group));
    harness.key_press(egui::Key::ArrowRight);
    harness.run();
    assert!(focused(&harness, "Step 10: Dynamic range"));
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    assert!(focused(&harness, "Step 9: Colour calibration"));
    // Shift+Enter opens the line's tool.
    harness.state_mut().actions.clear();
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().actions,
        [Pressed::Open("colour_calibration")]
    );
    harness.key_press(egui::Key::ArrowLeft);
    harness.run();
    assert!(focused(&harness, group));
    harness.key_press(egui::Key::ArrowLeft);
    harness.run();
    assert!(!shows(&harness, "Step 10: Dynamic range"));
    assert!(focused(&harness, group));
}

#[test]
fn screen_readers_hear_each_line_s_name_tooltip_and_the_end() {
    let mut harness = photo_scene(3);
    harness.run();
    let list = harness.get_by_role_and_label(AccessRole::Tree, "History");
    // Today's heading, the five steps, the undone mark under the two undone, and
    // Original.
    assert_eq!(list.children().count(), 8);
    harness.get_by_role_and_label(AccessRole::Heading, "Today");
    let end = item(&harness, "Step 3: Exposure");
    assert_eq!(end.accesskit_node().is_selected(), Some(true));
    let first = item(&harness, "Step 1: Exposure");
    assert_eq!(first.accesskit_node().is_selected(), Some(false));
    assert_eq!(
        first.accesskit_node().description().as_deref(),
        Some("Exposure, +0.700 EV to +1.200 EV; You, 21/10/2026, 17:52")
    );
    // A step after the end says first that it does not apply.
    let later = item(&harness, "Step 5: Exposure");
    let said = later.accesskit_node().description().unwrap_or_default();
    assert!(said.starts_with("Not applied\n"), "{said}");
    // The Defaults' line, the default steps' group: a top item, level 0, expanded or
    // not, its numbers, name and how many, its default steps a level down.
    let mut harness = scene(
        Theme::default(),
        egui::vec2(320.0, 640.0),
        Some(with_defaults(photo_s(5), DEFAULT_STEPS + 3)),
    );
    harness.run();
    let group = "Steps 1 to 10: Defaults";
    let defaults = item(
        &harness,
        "Steps 1 to 10: Defaults, 10 tools every photo runs",
    );
    assert_eq!(defaults.accesskit_node().level(), Some(0));
    assert_eq!(defaults.accesskit_node().data().is_expanded(), Some(false));
    assert_eq!(
        defaults.accesskit_node().description().as_deref(),
        Some("Default, 21/10/2026, 17:52")
    );
    chevron(&mut harness, group);
    let defaults = item(&harness, group);
    assert_eq!(defaults.accesskit_node().data().is_expanded(), Some(true));
    let default = item(&harness, "Step 8: Exposure");
    assert_eq!(default.accesskit_node().level(), Some(1));
    assert_eq!(
        default.accesskit_node().description().as_deref(),
        Some("Default, 21/10/2026, 17:52")
    );
}

#[test]
fn with_no_history_original_alone_is_drawn_disabled() {
    let mut harness = scene(Theme::default(), egui::vec2(320.0, 120.0), None);
    harness.state_mut().resettable = false;
    harness.run();
    let original = item(&harness, "Original");
    assert!(original.accesskit_node().is_disabled());
    original.click();
    harness.run();
    assert!(harness.state().actions.is_empty());
    assert_eq!(
        harness
            .get_by_role_and_label(AccessRole::Tree, "History")
            .children()
            .count(),
        1
    );
}

/// The lines are worded once for a history, a language and a day, and again when any
/// changes: the end moved, a step described anew, another language, another day.
#[test]
fn the_lines_are_worded_once_for_each_history_language_and_day() {
    let ctx = egui::Context::default();
    let tools = apertrust_tools::TOOLS;
    let (en, uk) = (Translator::new(Locale::EnGb), Translator::new(Locale::Uk));
    let history = photo_s(3);
    let kept_now = |history: &History, tr: &Translator| {
        kept(&ctx, Some(history), tools, &nothing_now(), tr, today())
    };
    let first = kept_now(&history, &en);
    assert!(Arc::ptr_eq(&first, &kept_now(&history, &en)));
    let moved = History {
        end: 2,
        ..history.clone()
    };
    let again = kept_now(&moved, &en);
    assert!(!Arc::ptr_eq(&first, &again));
    assert!(again.lines().nth(3).is_some_and(Line::end));
    let mut anew = moved.clone();
    anew.steps[0] = Arc::new((*anew.steps[0]).clone());
    let described = kept_now(&anew, &en);
    assert!(!Arc::ptr_eq(&again, &described));
    let ukrainian = kept_now(&anew, &uk);
    assert_eq!(
        ukrainian.lines().nth(4).map(|line| line.name.as_str()),
        Some("Експозиція")
    );
    // The next day, its heading says Yesterday.
    let tomorrow = kept(&ctx, Some(&anew), tools, &nothing_now(), &uk, today() + 1);
    assert!(!Arc::ptr_eq(&ukrainian, &tomorrow));
    assert_eq!(
        tomorrow.entries.first(),
        Some(&Entry::Day("Учора, 21 жовтня".to_owned()))
    );
}

/// The section as the board draws it: each line saying what changed, the rail, the
/// end mid-list with the undone mark under the two undone steps and the second step's
/// tooltip shown under it, in the dark and light themes; and at an older step, the
/// first, four undone over it.
#[test]
fn the_history_section_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name, end, hovered) in [
        (Builtin::Dark, "history-tab-dark", 3, true),
        (Builtin::Light, "history-tab-light", 3, true),
        (Builtin::Dark, "history-tab-older", 1, false),
    ] {
        let mut harness = scene(
            Theme::builtin(which),
            egui::vec2(640.0, 480.0),
            Some(photo_s(end)),
        );
        harness.run();
        if hovered {
            item(&harness, "Step 2: Grain").hover();
            harness.run();
        }
        harness.snapshot(name);
        results.extend(harness.take_snapshot_results());
    }
}

/// The numbers' column: wide enough for a two-digit range by default, wider once the
/// highest step's number needs it; each number centred in it, and the names starting
/// after the widest.
#[test]
fn the_numbers_are_centred_in_a_column_as_wide_as_the_widest() {
    let base = photo_s(0);
    let with = |count: usize| {
        let steps = (0..count)
            .map(|i| Arc::clone(&base.steps[i % base.steps.len()]))
            .collect();
        let history = History {
            steps,
            end: count,
            ..base.clone()
        };
        listed_in(Some(&history), Locale::EnGb)
    };
    // 104 steps, the last four a batch: its range, 101–104, is the widest.
    let batched_at = |count: usize| {
        // The steps cycled, as `with` does, with ids of their own.
        let steps: Vec<Arc<HistoryStep>> = (0..count)
            .map(|i| {
                let step = &base.steps[i % base.steps.len()];
                Arc::new(HistoryStep {
                    id: StepId(0x100 + i as u64),
                    batch: (i + 4 >= count).then_some(BatchId(0xb9)),
                    ..(**step).clone()
                })
            })
            .collect();
        let history = History {
            steps,
            end: count,
            ..base.clone()
        };
        listed_in(Some(&history), Locale::EnGb)
    };
    let lines = [with(9), with(99), with(150), with(12_345), batched_at(104)];
    let mut harness = harness()
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, measured: &mut Vec<(Columns, Vec<f32>)>| {
                if !measured.is_empty() {
                    return;
                }
                let t = theme(ui.ctx());
                let font = FontId::proportional(t.text.caption);
                let width_of = |text: &str| {
                    let galley =
                        ui.painter()
                            .layout_no_wrap(text.to_owned(), font.clone(), t.colors.text);
                    galley.size().x
                };
                let tr = Translator::new(Locale::EnGb);
                for listed in &lines {
                    let columns = Columns::of(ui.ctx(), listed, &tr);
                    let widths = ["9", "99", "150", "12345", "12\u{2013}16", "101\u{2013}104"]
                        .map(width_of)
                        .to_vec();
                    measured.push((columns, widths));
                }
            },
            Vec::new(),
        );
    harness.run();
    let measured = &harness.state()[..];
    let (default, widths) = (measured[0].0, &measured[0].1);
    // Up to 99, and here past it, the two-digit range sets the width.
    assert_eq!(default.width, widths[4]);
    assert_eq!(measured[1].0, default);
    assert_eq!(measured[2].0, default);
    // A number wider than it widens the column, and the names move by as much.
    let wide = measured[3].0;
    assert_eq!(wide.width, widths[3]);
    assert!(wide.name() - default.name() == wide.width - default.width);
    // A batch's range wider than the default widens it too.
    assert!(widths[5] > widths[4]);
    assert_eq!(measured[4].0.width, widths[5]);
    for (columns, widths) in [(default, &widths[..3]), (wide, &widths[..4])] {
        let centre = NUMBERS + columns.width / 2.0;
        for &width in widths {
            let start = columns.number_at(width);
            assert!(
                (start + width / 2.0 - centre).abs() < 1e-3,
                "{width} off centre"
            );
            assert!(start >= NUMBERS - 1e-3, "{width} starts before the column");
            assert!(start + width + NAME_GAP <= columns.name() + 1e-3);
        }
    }
}

/// What a line shows in a given room: the whole where it fits, else its longest start
/// with … after it, the space before the … dropped, and nothing where not even one
/// character and … fit, so a lone … never paints over the tag.
/// A name gets the room it needs where what changed fits beside it, or a third of the
/// room is left; else it is cut, leaving what changed up to a third of the room.
#[test]
fn a_name_cut_leaves_part_of_what_changed_in_sight() {
    // Both fit.
    assert_eq!(name_room(120.0, 60.0, Some(40.0)), 120.0);
    // What changed is cut, the name whole, a third of the room left to it.
    assert_eq!(name_room(120.0, 80.0, Some(60.0)), 120.0);
    // The name too long: cut to leave a third, or what changed whole where less.
    assert_eq!(name_room(120.0, 110.0, Some(60.0)), 80.0);
    assert_eq!(name_room(120.0, 110.0, Some(20.0)), 100.0);
    // Nothing changed to say: the name has the room.
    assert_eq!(name_room(120.0, 200.0, None), 120.0);
}

#[test]
fn a_line_is_cut_at_its_end_and_never_to_a_lone_ellipsis() {
    // A character a point.
    let width_of = |text: &str| text.chars().count() as f32;
    let shown = |text: &str, room: f32| fit(text, room, width_of);
    assert_eq!(shown("Strength ↑", 10.0).as_deref(), Some("Strength ↑"));
    assert_eq!(shown("Strength ↑", 9.0).as_deref(), Some("Strength…"));
    assert_eq!(shown("Strength ↑", 5.0).as_deref(), Some("Stre…"));
    assert_eq!(shown("Strength ↑", 2.0).as_deref(), Some("S…"));
    assert_eq!(shown("Strength ↑", 1.0), None);
    assert_eq!(shown("Strength ↑", 0.0), None);
    assert_eq!(shown("Strength ↑", -3.0), None);
    assert_eq!(shown("↑", 1.0).as_deref(), Some("↑"));
    assert_eq!(shown("↑", 0.5), None);
    // A space before the cut is dropped.
    assert_eq!(shown("Two controls", 5.0).as_deref(), Some("Two…"));
}

/// The section at the Tools panel's narrowest, 240 points: a line's change cut, the
/// undone mark cut with its whole words in its tooltip, and a tag kept whole.
#[test]
fn at_the_narrowest_tools_panel_the_lines_and_the_mark_are_cut() {
    let mut harness = scene(
        Theme::builtin(Builtin::Dark),
        egui::vec2(480.0, 480.0),
        Some(photo_s(3)),
    );
    harness.state_mut().panel = Some(240.0);
    harness.run();
    harness.snapshot("history-tab-narrow");
    let note = (harness.query_all_by_role(AccessRole::Note).next()).expect("the mark");
    assert_eq!(
        note.accesskit_node().label().as_deref(),
        Some("2 undone: your next edit replaces them")
    );
    note.hover();
    harness.run();
    harness.get_by_label("↑ 2 undone · your next edit replaces them");
}

/// A Crop step's line says the window's size after it, in place of its controls, worked
/// from Crop's values then: a later step's before where it changed a control after, the
/// values now for the rest, on Crop's stage.
#[test]
fn a_crop_step_says_its_size() {
    use apertrust_tools::processing::crop::{Crop, RATIO_D, RATIO_N};
    let mut state = crate::testing::presets::state_of(&Crop);
    state.stage = Some([6000, 4000]);
    for control in &mut state.controls {
        control.value = match control.control {
            "left" => ControlValue::Number(10.0),
            "top" => ControlValue::Number(5.0),
            // Freehand, so nothing is aligned to an aspect.
            RATIO_D | RATIO_N => ControlValue::Number(0.0),
            _ => continue,
        };
    }
    let crop = |id, control, after| {
        made(
            id,
            StepSource::You,
            None,
            vec![change_of("crop", vec![number(control, 0.0, after)])],
        )
    };
    let exposure = change_of("exposure", vec![number("exposure", 0.7, 1.2)]);
    let history = History {
        through: 3,
        steps: vec![
            crop(1, "left", 10.0),
            made(2, StepSource::You, None, vec![exposure]),
            crop(3, "top", 5.0),
        ],
        end: 3,
        undo: None,
        redo: None,
        held: Vec::new(),
    };
    let now = Now {
        tools: std::slice::from_ref(&state),
        image: apertrust_plugin::ImageContext::full(6000, 4000),
    };
    let tr = Translator::new(Locale::EnGb);
    let listed = listed(Some(&history), apertrust_tools::TOOLS, &now, &tr, today());
    let changes: Vec<_> = (listed.lines())
        .filter(|line| matches!(line.place, Place::Step { .. }))
        .map(|line| line.change.as_deref())
        .collect();
    assert_eq!(
        changes,
        [Some("5400 × 3800"), Some("↑"), Some("5400 × 4000")]
    );
    // With nothing known of Crop, its own words: the control.
    let unknown = listed_in(Some(&history), Locale::EnGb);
    let first = unknown
        .lines()
        .find(|line| matches!(line.place, Place::Step { number: 1, .. }));
    assert_eq!(
        first.and_then(|line| line.change.as_deref()),
        Some("Left ↑")
    );
}

/// Each line says what changed after its tool's name, the control with a direction:
/// a number's label and ↑ or ↓, the arrow alone where it is the tool's own control,
/// no arrow where it did not move; any other control its label; several how many;
/// Reset and a default step nothing. Screen readers hear the values
/// before and after in the step's name.
#[test]
fn a_line_says_what_changed_and_which_way() {
    let tr = Translator::new(Locale::EnGb);
    let said = |tool, controls| {
        let step = made(1, StepSource::You, None, vec![change_of(tool, controls)]);
        summary(
            std::slice::from_ref(&step),
            0,
            apertrust_tools::TOOLS,
            &Afters::of(std::slice::from_ref(&step), &nothing_now()),
            &tr,
        )
    };
    let shown = |text: &str| Some(text.to_owned());
    // The tool's own control: the arrow alone.
    assert_eq!(
        said("exposure", vec![number("exposure", 0.7, 1.2)]),
        shown("↑")
    );
    assert_eq!(
        said("exposure", vec![number("exposure", 1.2, 0.7)]),
        shown("↓")
    );
    assert_eq!(
        said("grain", vec![number("strength", 25.0, 12.0)]),
        shown("Strength ↓")
    );
    // Kept at its value: the label, no arrow; the tool's own, nothing.
    assert_eq!(
        said("grain", vec![number("strength", 25.0, 25.0)]),
        shown("Strength")
    );
    assert_eq!(said("exposure", vec![number("exposure", 0.7, 0.7)]), None);
    // A choice and a toggle: the label alone.
    let choice = ControlChange {
        control: "mode",
        before: ControlValue::Choice(1),
        after: ControlValue::Choice(0),
        mark: [None, None],
    };
    assert_eq!(said("exposure", vec![choice]), shown("Mode"));
    let curve = ControlChange {
        control: "luma",
        before: ControlValue::Points(vec![[0.0, 0.0], [1.0, 1.0]]),
        after: ControlValue::Points(vec![[0.0, 0.0], [0.5, 0.6], [1.0, 1.0]]),
        mark: [None, Some(Mark::Kept)],
    };
    let curved = said("curves", vec![curve]).expect("its label");
    assert!(!curved.contains(['↑', '↓']), "{curved}");
    // Several: how many, in each language.
    let two = vec![
        number("exposure", 0.7, 1.2),
        number("black_level_correction", 0.0, 0.01),
    ];
    assert_eq!(said("exposure", two.clone()), shown("2 controls"));
    let step = made(1, StepSource::You, None, vec![change_of("exposure", two)]);
    let pl = Translator::new(Locale::Pl);
    let uk = Translator::new(Locale::Uk);
    let tools = apertrust_tools::TOOLS;
    assert_eq!(
        summary(
            std::slice::from_ref(&step),
            0,
            tools,
            &Afters::of(std::slice::from_ref(&step), &nothing_now()),
            &pl
        )
        .as_deref(),
        Some("2 parametry")
    );
    assert_eq!(
        summary(
            std::slice::from_ref(&step),
            0,
            tools,
            &Afters::of(std::slice::from_ref(&step), &nothing_now()),
            &uk
        )
        .as_deref(),
        Some("2 параметри")
    );
    // Reset, a Default step and a newer build's tool: nothing.
    let reset = made(
        2,
        StepSource::You,
        Some(Note::reset()),
        vec![
            change_of("exposure", Vec::new()),
            change_of("grain", Vec::new()),
        ],
    );
    assert_eq!(
        summary(
            std::slice::from_ref(&reset),
            0,
            tools,
            &Afters::of(std::slice::from_ref(&reset), &nothing_now()),
            &tr
        ),
        None
    );
    let applied = made(
        3,
        StepSource::Default,
        None,
        vec![change_of("exposure", vec![number("exposure", 0.0, 0.7)])],
    );
    assert_eq!(
        summary(
            std::slice::from_ref(&applied),
            0,
            tools,
            &Afters::of(std::slice::from_ref(&applied), &nothing_now()),
            &tr
        ),
        None
    );
    assert_eq!(said("lens_2030", Vec::new()), None);
    // An operation's unowned parameter, with no definition: its name, as the tooltip's;
    // bilat's, a state made for the test, as no tool owns it yet.
    assert_eq!(
        said("bilat", vec![number("gamma", 1.0, 1.2)]),
        shown("gamma ↑")
    );
    let lines = lines_in(Some(&photo_s(3)), Locale::EnGb);
    assert!(
        (lines.iter()).all(|line| line.number().is_some() || line.group() || line.change.is_none())
    );
    // Screen readers: the values before and after in the step's name.
    let mut harness = photo_scene(3);
    harness.run();
    harness.get_by_role_and_label(
        AccessRole::TreeItem,
        "Step 1: Exposure, +0.700 EV to +1.200 EV",
    );
    harness.get_by_role_and_label(
        AccessRole::TreeItem,
        "Step 2: Grain, Strength, 25.00% to 30.00%",
    );
    harness.get_by_role_and_label(AccessRole::TreeItem, "Step 4: Reset");
}

/// The rail as the board draws it: a dot a step, the end a larger dot, Reset its glyph,
/// undone steps hollow on a dashed rail; and the undone mark, its words in each
/// language, under the last undone step.
#[test]
fn the_rail_and_the_undone_mark_show_where_the_edit_stands() {
    let n = DEFAULT_STEPS;
    let listed = listed_in(Some(&with_defaults(photo_s(5), n + 3)), Locale::EnGb);
    let closed = HashSet::new();
    let rows = drawn(&listed, &closed);
    let rails: Vec<Rail> = (rows.iter())
        .filter_map(|row| match row {
            Drawn::Line(shown) => Some(shown.rail),
            _ => None,
        })
        .collect();
    let nodes: Vec<RailNode> = rails.iter().map(|rail| rail.node).collect();
    let group = |end, undone| RailNode::Group { end, undone };
    assert_eq!(
        nodes,
        [
            RailNode::Undone,
            RailNode::Reset { end: false },
            RailNode::End,
            RailNode::Step,
            RailNode::Step,
            group(false, false),
            RailNode::Step,
        ]
    );
    assert_eq!(
        (rails[0].above, rails[0].below),
        (RailLine::None, RailLine::Dashed)
    );
    assert_eq!(rails[2].above, RailLine::Dashed);
    assert_eq!(rails[2].below, RailLine::Solid);
    assert_eq!(rails.last().map(|rail| rail.below), Some(RailLine::None));
    // Today's heading first, no rail over it; the mark under the second line, the
    // last undone; the gap over the Defaults, the rail solid through it.
    assert!(matches!(rows[0], Drawn::Day("Today")));
    assert_eq!(through(&rows, 0), RailLine::None);
    assert!(matches!(rows[3], Drawn::Undone));
    assert_eq!(listed.undone, 2);
    let gap = (rows.iter().position(|row| matches!(row, Drawn::Gap))).expect("the gap");
    assert_eq!(through(&rows, gap), RailLine::Solid);
    // At end 0 every step is undone, the default steps among them, and Original is
    // the end.
    let at_0 = listed_in(Some(&with_defaults(photo_s(5), 0)), Locale::EnGb);
    let node_of = |open: &HashSet<GroupKey>, name: &str| {
        (drawn(&at_0, open).into_iter())
            .find_map(|row| match row {
                Drawn::Line(shown) if shown.line.name == name => Some(shown.rail.node),
                _ => None,
            })
            .expect(name)
    };
    assert_eq!(node_of(&closed, "Defaults"), group(false, true));
    let defaults = HashSet::from([GroupKey::Defaults]);
    assert_eq!(node_of(&defaults, "Dynamic range"), RailNode::Undone);
    assert_eq!(node_of(&defaults, "Original"), RailNode::End);
    assert_eq!(at_0.undone, n + 5);
    let mut harness = photo_scene(3);
    harness.run();
    // To screen readers a note, its words with no arrow or dot.
    harness.get_by_role_and_label(AccessRole::Note, "2 undone: your next edit replaces them");
    let words = |locale, count: usize| {
        let mut args = Args::new();
        args.set("count", count);
        Translator::new(locale).text_with("history-undone", Some(&args))
    };
    assert_eq!(
        words(Locale::EnGb, 1),
        "↑ 1 undone · your next edit replaces it"
    );
    // Ukrainian's pronoun follows the number itself: "його" for 1 alone, not 21.
    assert!(words(Locale::Uk, 1).ends_with("його замінить"));
    assert!(words(Locale::Uk, 21).ends_with("їх замінить"));
    assert_eq!(
        words(Locale::Uk, 3),
        "↑ 3 скасовані · наступна зміна їх замінить"
    );
    assert_eq!(
        words(Locale::Pl, 5),
        "↑ 5 cofniętych · następna edycja je zastąpi"
    );
}

/// A day in milliseconds.
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// A step of `source` with `note` made `days` before [`wireframe_s_time`], its
/// `changes` each a tool's, in `batch` where there is one.
fn dated(
    id: u64,
    days: u64,
    batch: Option<u64>,
    source: StepSource,
    note: Option<Note>,
    changes: Vec<ToolChange>,
) -> Arc<HistoryStep> {
    Arc::new(HistoryStep {
        id: StepId(id),
        clock: Clock::at(wireframe_s_time() - days * DAY_MS, None, MachineId::UNKNOWN),
        source,
        note,
        batch: batch.map(BatchId),
        changes,
    })
}

/// A photo's history over two days, the end at `end`: yesterday Exposure and Grain;
/// today a style, Warm film, on Colour balance, Grain and Vignetting, one batch,
/// steps 3 to 5, then Exposure again.
fn styled(end: usize) -> History {
    let one =
        |tool, control, before, after| vec![change_of(tool, vec![number(control, before, after)])];
    let warm = || Some(Note::Text("Warm film".to_owned()));
    let steps = vec![
        dated(
            0xc1,
            1,
            None,
            StepSource::You,
            None,
            one("exposure", "exposure", 0.0, 0.7),
        ),
        dated(
            0xc2,
            1,
            None,
            StepSource::You,
            None,
            one("grain", "strength", 25.0, 12.0),
        ),
        dated(
            0xc3,
            0,
            Some(0xb1),
            StepSource::Style,
            warm(),
            vec![change_of(
                "colour_balance",
                vec![number("vibrance", 0.0, 0.2), number("contrast", 0.0, 0.1)],
            )],
        ),
        dated(
            0xc4,
            0,
            Some(0xb1),
            StepSource::Style,
            warm(),
            one("grain", "strength", 12.0, 30.0),
        ),
        dated(
            0xc5,
            0,
            Some(0xb1),
            StepSource::Style,
            warm(),
            one("vignetting", "brightness", 0.0, -0.2),
        ),
        dated(
            0xc6,
            0,
            None,
            StepSource::You,
            None,
            one("exposure", "exposure", 0.7, 0.9),
        ),
    ];
    History {
        through: 9,
        steps,
        end,
        undo: None,
        redo: None,
        held: Vec::new(),
    }
}

fn styled_scene(end: usize) -> Harness<'static, Scene> {
    scene(
        Theme::builtin(Builtin::Dark),
        egui::vec2(640.0, 480.0),
        Some(styled(end)),
    )
}

/// A batch is one closed line: its note, its numbers as a range, its tools' titles,
/// its source, a square on the rail, and its steps inside it, a level down.
#[test]
fn a_batch_is_one_closed_group_of_its_steps() {
    let listed = listed_in(Some(&styled(6)), Locale::EnGb);
    let tr = Translator::new(Locale::EnGb);
    let group = (listed.entries.iter())
        .find_map(|entry| match entry {
            Entry::Group {
                key: GroupKey::Batch(_),
                line,
                lines,
                holds_end,
                ..
            } => Some((line, lines, *holds_end)),
            _ => None,
        })
        .expect("the style's group");
    let (line, lines, holds_end) = group;
    assert_eq!(line.name, "Warm film");
    assert_eq!(line.numbers(&tr).as_deref(), Some("3\u{2013}5"));
    assert_eq!(
        line.change.as_deref(),
        Some("Colour balance, Grain, Vignetting")
    );
    assert_eq!(line.tag.as_deref(), Some("Style"));
    assert_eq!(
        line.node,
        RailNode::Group {
            end: false,
            undone: false
        }
    );
    assert!(!holds_end);
    let numbers: Vec<Option<usize>> = lines.iter().map(Line::number).collect();
    assert_eq!(numbers, [Some(5), Some(4), Some(3)]);
    // Its tooltip: each step's rows under its tool's title, then the note, who and
    // when.
    let Tip::Changes { tools, by } = &line.tip else {
        panic!("a group's tooltip has its changes")
    };
    let headings: Vec<Option<&str>> = (tools.iter())
        .map(|changed| changed.heading.as_deref())
        .collect();
    assert_eq!(
        headings,
        [Some("Colour balance"), Some("Grain"), Some("Vignetting")]
    );
    assert_eq!(by[..2], ["Warm film".to_owned(), "Style".to_owned()]);
    // A batch without a note: how many tools, in each language.
    let plain = History {
        steps: (styled(6).steps.into_iter())
            .map(|step| {
                Arc::new(HistoryStep {
                    note: None,
                    ..(*step).clone()
                })
            })
            .collect(),
        ..styled(6)
    };
    let named = |locale| {
        let listed = listed_in(Some(&plain), locale);
        (listed.lines())
            .find(|line| matches!(line.place, Place::Batch { .. }))
            .map(|line| line.name.clone())
    };
    assert_eq!(named(Locale::EnGb).as_deref(), Some("3 tools"));
    assert_eq!(named(Locale::Uk).as_deref(), Some("3 інструменти"));
    assert_eq!(named(Locale::Pl).as_deref(), Some("3 narzędzia"));
    let mut harness = styled_scene(6);
    harness.run();
    let header = item(&harness, "Steps 3 to 5: Warm film");
    assert_eq!(header.accesskit_node().level(), Some(0));
    assert!(!shows(&harness, "Step 4: Grain"));
}

/// An edit copied and applied is one batch named by its note (decisions 106 and 109),
/// "Applied from IMG_2041.ARW" in each language, with the Style tag.
#[test]
fn a_batch_applied_from_a_photo_is_named_by_its_note() {
    let applied = History {
        steps: (styled(6).steps.into_iter())
            .map(|step| {
                let note = (step.note.is_some()).then(|| Note::applied_from("IMG_2041.ARW"));
                Arc::new(HistoryStep {
                    note,
                    ..(*step).clone()
                })
            })
            .collect(),
        ..styled(6)
    };
    let line = |locale| {
        let listed = listed_in(Some(&applied), locale);
        let batch = (listed.lines()).find(|line| matches!(line.place, Place::Batch { .. }));
        batch.map(|line| (line.name.clone(), line.tag.clone()))
    };
    let style = Some("Style".to_owned());
    let en = ("Applied from IMG_2041.ARW".to_owned(), style);
    assert_eq!(line(Locale::EnGb), Some(en));
    for (locale, name) in [
        (Locale::Uk, "Застосовано з IMG_2041.ARW"),
        (Locale::Pl, "Zastosowano z IMG_2041.ARW"),
    ] {
        let named = line(locale).map(|(name, _)| name);
        assert_eq!(named.as_deref(), Some(name), "{locale:?}");
    }
}

/// A click on a batch's line goes to its last step, as Undo moves it whole; its
/// chevron, or →, opens it, its steps under it, and the end inside it shows there.
#[test]
fn a_group_opens_on_its_chevron_and_a_click_goes_to_its_last_step() {
    let mut harness = styled_scene(2);
    harness.run();
    item(&harness, "Steps 3 to 5: Warm film").click();
    harness.run();
    assert_eq!(harness.state().actions, [Pressed::GoTo(Some(StepId(0xc5)))]);
    harness.state_mut().actions.clear();
    chevron(&mut harness, "Steps 3 to 5: Warm film");
    assert!(harness.state().actions.is_empty());
    let inside = item(&harness, "Step 4: Grain");
    assert_eq!(inside.accesskit_node().level(), Some(1));
    let header = item(&harness, "Steps 3 to 5: Warm film");
    assert_eq!(header.accesskit_node().data().is_expanded(), Some(true));
    // A step inside goes to itself; ← on it goes to its group's line, ← there closes it.
    item(&harness, "Step 4: Grain").click();
    harness.run();
    assert_eq!(harness.state().actions, [Pressed::GoTo(Some(StepId(0xc4)))]);
    item(&harness, "Step 4: Grain").focus();
    harness.run();
    harness.key_press(egui::Key::ArrowLeft);
    harness.run();
    assert!(item(&harness, "Steps 3 to 5: Warm film").is_focused());
    harness.key_press(egui::Key::ArrowLeft);
    harness.run();
    assert!(!shows(&harness, "Step 4: Grain"));
    // At its last step, the closed line is the end, chosen.
    let mut harness = styled_scene(5);
    harness.run();
    let header = item(&harness, "Steps 3 to 5: Warm film");
    assert_eq!(header.accesskit_node().is_selected(), Some(true));
    assert!(!shows(&harness, "Step 5: Vignetting"));
}

/// The end landing inside a group opens it, and the step there is chosen; the group
/// stays as the person leaves it until the end moves again.
#[test]
fn a_group_opens_itself_when_the_end_lands_inside_it() {
    let mut harness = styled_scene(6);
    harness.run();
    assert!(!shows(&harness, "Step 4: Grain"));
    harness.state_mut().history = Some(styled(4));
    harness.run();
    let end = item(&harness, "Step 4: Grain");
    assert_eq!(end.accesskit_node().is_selected(), Some(true));
    assert_eq!(
        item(&harness, "Steps 3 to 5: Warm film")
            .accesskit_node()
            .is_selected(),
        Some(false)
    );
    chevron(&mut harness, "Steps 3 to 5: Warm film");
    assert!(!shows(&harness, "Step 4: Grain"));
    harness.run();
    assert!(!shows(&harness, "Step 4: Grain"));
    // Closed with the end inside, its line is the end's, chosen, its square the end's,
    // and the undone mark under it counts the steps out of sight with those over it.
    let header = item(&harness, "Steps 3 to 5: Warm film");
    assert_eq!(header.accesskit_node().is_selected(), Some(true));
    let line = header.rect();
    let note =
        harness.get_by_role_and_label(AccessRole::Note, "2 undone: your next edit replaces them");
    assert!(note.rect().top() >= line.bottom() - 0.5);
    let listed = listed_in(Some(&styled(4)), Locale::EnGb);
    let closed = HashSet::new();
    let node = (drawn(&listed, &closed).into_iter())
        .find_map(|row| match row {
            Drawn::Line(shown) if shown.line.name == "Warm film" => Some(shown.rail.node),
            _ => None,
        })
        .expect("the group's line");
    assert_eq!(
        node,
        RailNode::Group {
            end: true,
            undone: false
        }
    );
    // A click on it still goes to its last step.
    item(&harness, "Steps 3 to 5: Warm film").click();
    harness.run();
    assert_eq!(harness.state().actions, [Pressed::GoTo(Some(StepId(0xc5)))]);
}

/// Sends a screen reader's `action` to the line named `name`.
fn act(harness: &Harness<'_, Scene>, name: &str, action: egui::accesskit::Action) {
    let line = item(harness, name);
    let (target_node, target_tree) = line.accesskit_node().locate();
    harness.event(egui::Event::AccessKitActionRequest(
        egui::accesskit::ActionRequest {
            target_node,
            target_tree,
            action,
            data: None,
        },
    ));
}

/// Screen readers open a group with Expand and close it with Collapse, which it offers
/// by its state; their Click goes to its last step, as a click on the line does, and
/// opens nothing.
#[test]
fn screen_readers_open_and_close_a_group_by_its_own_actions() {
    use egui::accesskit::Action as Ask;
    let mut harness = styled_scene(6);
    harness.run();
    let group = "Steps 3 to 5: Warm film";
    let offers = |harness: &Harness<'_, Scene>, ask| {
        item(harness, group)
            .accesskit_node()
            .data()
            .supports_action(ask)
    };
    assert!(offers(&harness, Ask::Expand));
    assert!(!offers(&harness, Ask::Collapse));
    act(&harness, group, Ask::Expand);
    harness.run();
    assert!(shows(&harness, "Step 4: Grain"));
    assert!(offers(&harness, Ask::Collapse));
    assert!(harness.state().actions.is_empty());
    item(&harness, group).click_accesskit();
    harness.run();
    assert_eq!(harness.state().actions, [Pressed::GoTo(Some(StepId(0xc5)))]);
    assert!(shows(&harness, "Step 4: Grain"));
    act(&harness, group, Ask::Collapse);
    harness.run();
    assert!(!shows(&harness, "Step 4: Grain"));
    // A step's line offers neither.
    let step = item(&harness, "Step 6: Exposure");
    assert!(!step.accesskit_node().data().supports_action(Ask::Expand));
}

/// The keys that have nothing to do keep the focus where it is: → on a line with
/// nothing inside, ← on a top line, ← on a closed group.
#[test]
fn the_arrows_with_nothing_to_do_keep_the_focus() {
    let mut harness = styled_scene(6);
    harness.run();
    let focused = |harness: &Harness<'_, Scene>, name| item(harness, name).is_focused();
    item(&harness, "Step 6: Exposure").focus();
    harness.run();
    for key in [egui::Key::ArrowRight, egui::Key::ArrowLeft] {
        harness.key_press(key);
        harness.run();
        assert!(focused(&harness, "Step 6: Exposure"), "{key:?}");
    }
    let group = "Steps 3 to 5: Warm film";
    item(&harness, group).focus();
    harness.run();
    harness.key_press(egui::Key::ArrowLeft);
    harness.run();
    assert!(focused(&harness, group));
    assert!(!shows(&harness, "Step 4: Grain"));
    assert!(harness.state().actions.is_empty());
}

/// Screen readers say where a line is among its level's, "2 of 6", a group's lines
/// among their group's, the headings, the gap and the mark not counted.
#[test]
fn each_line_says_where_it_is_among_its_level_s() {
    let mut harness = styled_scene(6);
    harness.run();
    chevron(&mut harness, "Steps 3 to 5: Warm film");
    let tree = harness.get_by_role_and_label(AccessRole::Tree, "History");
    // Step 6, the batch, steps 2 and 1, and Original.
    assert_eq!(tree.accesskit_node().data().size_of_set(), Some(5));
    let position = |name| {
        item(&harness, name)
            .accesskit_node()
            .data()
            .position_in_set()
    };
    assert_eq!(position("Step 6: Exposure"), Some(0));
    assert_eq!(position("Steps 3 to 5: Warm film"), Some(1));
    assert_eq!(position("Step 2: Grain"), Some(2));
    assert_eq!(position("Original"), Some(4));
    // The batch's three lines, in a group of their own.
    let group = harness.get_by_role(AccessRole::Group);
    assert_eq!(group.accesskit_node().data().size_of_set(), Some(3));
    assert_eq!(group.children().count(), 3);
    assert_eq!(position("Step 5: Vignetting"), Some(0));
    assert_eq!(position("Step 3: Colour balance"), Some(2));
}

/// A heading over each day's steps: Today, Yesterday with its date, then the date
/// alone, with its year where it is another year's; named for screen readers, never
/// focused.
#[test]
fn a_heading_names_each_day_the_edit_was_worked_on() {
    let listed = listed_in(Some(&styled(6)), Locale::EnGb);
    let days: Vec<&str> = (listed.entries.iter())
        .filter_map(|entry| match entry {
            Entry::Day(day) => Some(day.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(days, ["Today", "Yesterday, 20 October"]);
    let tr = Translator::new(Locale::EnGb);
    let day = today();
    assert_eq!(heading(day - 6, day, &tr), "15 October");
    assert_eq!(heading(day - 300, day, &tr), "25 December 2025");
    let uk = Translator::new(Locale::Uk);
    assert_eq!(heading(day, day, &uk), "Сьогодні");
    assert_eq!(heading(day - 1, day, &uk), "Учора, 20 жовтня");
    let pl = Translator::new(Locale::Pl);
    assert_eq!(heading(day - 1, day, &pl), "Wczoraj, 20 października");
    // A step whose time is unknown, a version 1 edit's, has none over it.
    let unknown = listed_in(
        Some(&history(1, vec![step(1, &["exposure"], None)], None, None)),
        Locale::EnGb,
    );
    assert!(!unknown.entries.iter().any(|e| matches!(e, Entry::Day(_))));
    // Under a day's steps, steps of unknown time have a heading of their own, never
    // the newer day's.
    let mixed = History {
        steps: vec![
            dated(0xd1, 1, None, StepSource::You, None, Vec::new()),
            step(0xd2, &["exposure"], None),
            dated(0xd3, 0, None, StepSource::You, None, Vec::new()),
        ],
        end: 3,
        ..styled(6)
    };
    let days: Vec<String> = (listed_in(Some(&mixed), Locale::EnGb).entries.into_iter())
        .filter_map(|entry| match entry {
            Entry::Day(day) => Some(day),
            _ => None,
        })
        .collect();
    assert_eq!(days, ["Today", "No date", "Yesterday, 20 October"]);
    let mut harness = styled_scene(6);
    harness.run();
    harness.get_by_role_and_label(AccessRole::Heading, "Yesterday, 20 October");
}

/// A batch, closed and open, under today's heading and over yesterday's, and the
/// Defaults open with the end on the fourth default step, as the board draws them.
#[test]
fn the_groups_and_the_days_are_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    let mut harness = styled_scene(6);
    harness.run();
    harness.snapshot("history-tab-group");
    results.extend(harness.take_snapshot_results());
    chevron(&mut harness, "Steps 3 to 5: Warm film");
    harness.remove_cursor();
    harness.run();
    harness.snapshot("history-tab-group-open");
    results.extend(harness.take_snapshot_results());
    let mut harness = scene(
        Theme::builtin(Builtin::Dark),
        egui::vec2(640.0, 504.0),
        Some(with_defaults(styled(6), 5)),
    );
    harness.run();
    // Open of itself, the end inside it, at White balance.
    harness.remove_cursor();
    harness.run();
    harness.snapshot("history-tab-defaults");
    results.extend(harness.take_snapshot_results());
}

/// The end, Original at the list's foot, is scrolled into sight as it moves where
/// History is alone in its tab, and never where it shares one, whose scroll belongs to
/// the tool being edited or the section Export… revealed.
#[test]
fn the_end_is_scrolled_into_sight_only_where_history_is_alone() {
    for alone in [true, false] {
        let mut long = styled(6);
        let base = long.steps.clone();
        long.steps = (0..30)
            .map(|i| {
                let step = &base[i % base.len()];
                Arc::new(HistoryStep {
                    id: StepId(0x1000 + i as u64),
                    batch: step
                        .batch
                        .map(|batch| BatchId(batch.0 + (i / base.len()) as u64)),
                    clock: Clock::at(wireframe_s_time(), None, MachineId::UNKNOWN),
                    ..(**step).clone()
                })
            })
            .collect();
        long.end = 30;
        let mut harness = scene(
            Theme::builtin(Builtin::Dark),
            egui::vec2(640.0, 240.0),
            Some(long.clone()),
        );
        harness.run();
        // Between History's header and the window's foot, the list's viewport.
        let header = harness.get_by_role_and_label(AccessRole::Button, "History");
        let (top, foot) = (header.rect().bottom(), 240.0);
        let in_sight = |harness: &Harness<'_, Scene>| {
            let original = item(harness, "Original").rect();
            (original.top() >= top && original.bottom() <= foot, original)
        };
        let first_row =
            |harness: &Harness<'_, Scene>| item(harness, "Step 30: Exposure").rect().top();
        let first = first_row(&harness);
        let (seen, before) = in_sight(&harness);
        assert!(
            !seen && before.top() >= foot,
            "Original starts below: {before:?}"
        );
        // The end moves to Original, at the list's foot.
        harness.state_mut().alone = alone;
        harness.state_mut().history = Some(History { end: 0, ..long });
        harness.run();
        let (seen, after) = in_sight(&harness);
        if alone {
            assert!(seen, "alone: Original scrolled into sight, {after:?}");
        } else {
            // Sharing its tab, History never scrolls it: the list's first row, which
            // nothing above it moves, stays where it was. (Original itself moves down
            // as the undone steps' note opens above it.)
            assert_eq!(first_row(&harness), first, "shared: the tab scrolled");
        }
    }
}

/// A history longer than the panel scrolled to its end: History's header stays at the
/// top, the list under it, with a hairline and a shadow under the header.
#[test]
fn the_header_stays_at_the_top_as_a_long_history_scrolls() {
    let mut long = styled(6);
    let base = long.steps.clone();
    long.steps = (0..30)
        .map(|i| {
            let step = &base[i % base.len()];
            Arc::new(HistoryStep {
                id: StepId(0x1000 + i as u64),
                batch: step
                    .batch
                    .map(|batch| BatchId(batch.0 + (i / base.len()) as u64)),
                clock: Clock::at(wireframe_s_time(), None, MachineId::UNKNOWN),
                ..(**step).clone()
            })
        })
        .collect();
    long.end = 30;
    let mut harness = scene(
        Theme::builtin(Builtin::Dark),
        egui::vec2(640.0, 480.0),
        Some(long),
    );
    harness.run();
    let top = |harness: &Harness<'_, Scene>| {
        (harness.get_by_role_and_label(AccessRole::Button, "History"))
            .rect()
            .top()
    };
    let before = top(&harness);
    // The end, at the top, is in sight; End goes to Original, scrolled into sight.
    item(&harness, "Step 30: Exposure").focus();
    harness.run();
    harness.key_press(egui::Key::End);
    harness.run();
    assert!(item(&harness, "Original").is_focused());
    harness.remove_cursor();
    harness.run();
    harness.snapshot("history-tab-scrolled");
    assert_eq!(top(&harness), before);
    let first = item(&harness, "Step 30: Exposure").rect();
    assert!(first.top() < before, "{first:?} scrolled under the header");
}
