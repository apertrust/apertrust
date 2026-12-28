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

//! The Default tone mapper in the session (decision 142): a photo with no edit starts on
//! the method the session was given, as it starts and by each `Command::ToneMapper`, its
//! default steps recording it, so an edit made keeps its method whatever the setting says
//! later; an edit holding no method stays AgX's, and a reset of the whole edit goes back to
//! the method the session was given. A photo view-only only for its camera card
//! starts on the method too, given no default steps; one whose file is view-only keeps what
//! it read.

use apertrust_tools::processing::dynamic_range::{DYNAMIC_RANGE, DynamicRange, METHOD, chosen};
use apertrust_tools::processing::exposure::Exposure;

use super::batch::{ended, until_ended};
use super::*;
use crate::history;

/// Exposure, to change, and Dynamic range.
const BOTH: &[&dyn ProcessingTool] = &[&Exposure, &DynamicRange];

/// The open photo's method, by its operation's id.
fn method(driven: &Driven) -> &'static str {
    method_of(&edit(driven))
}

/// `edit`'s method, by its operation's id.
fn method_of(edit: &Edit) -> &'static str {
    chosen(
        edit.tool(DYNAMIC_RANGE)
            .and_then(|values| values.choice(METHOD)),
    )
}

/// The operations the open photo's edit plans, in order.
fn planned(driven: &Driven) -> Vec<&'static str> {
    let open = driven.engine.open.as_ref().unwrap();
    let bound = crate::edit::instances(&open.edit, OPERATIONS, BOTH, &open.image);
    (bound.instances.iter())
        .map(|instance| instance.operation.manifest().id)
        .collect()
}

/// A completed change of Exposure, which writes the edit.
fn brighter() -> Command {
    Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    }
}

/// A session given Sigmoid opens a photo with no edit on it, its default step of Dynamic
/// range holding it, and plans `sigmoid`, not `agx`. Its edit, written with the first
/// change, keeps Sigmoid once the setting is back on AgX, reopened too; another photo with
/// no edit then starts on AgX.
#[test]
fn a_new_photo_starts_on_the_setting_s_method_and_its_edit_keeps_it() {
    let path = scratch("tone-mapper-new");
    let other = scratch("tone-mapper-other");
    let view = ViewOptions {
        tone_mapper: Method::Sigmoid,
        ..ViewOptions::default()
    };
    let mut driven = Driven::with(BOTH, view);
    let opened = driven.open(&path);
    assert_eq!(method(&driven), "sigmoid");
    let steps = &history(&opened).steps;
    assert!(steps.iter().all(|step| step.source == StepSource::Default));
    let open = driven.engine.open.as_ref().unwrap();
    let held = open.history.log().steps().iter().find_map(|step| {
        (step.change.entries().iter()).find_map(|entry| match entry {
            history::Entry::Tool { tool, values } if tool == DYNAMIC_RANGE => Some(values.clone()),
            history::Entry::Tool { .. } | history::Entry::Operation { .. } => None,
        })
    });
    assert_eq!(held, Some(Method::Sigmoid.values()));
    let operations = planned(&driven);
    assert!(operations.contains(&"sigmoid"), "{operations:?}");
    assert!(!operations.contains(&"agx"), "{operations:?}");

    driven.run([brighter()]);
    driven.writes();
    driven.run([Command::ToneMapper(Method::Agx)]);
    assert_eq!(
        method(&driven),
        "sigmoid",
        "the photo open keeps its method"
    );
    driven.open(&other);
    assert_eq!(method(&driven), "agx");
    driven.open(&path);
    assert_eq!(method(&driven), "sigmoid");
    assert!(planned(&driven).contains(&"sigmoid"));
    remove(&path);
    remove(&other);
}

/// An edit holding no method, written while the setting chose AgX, stays AgX's in a session
/// given Sigmoid.
#[test]
fn an_edit_holding_no_method_stays_agx_s() {
    let path = scratch("tone-mapper-existing");
    let mut driven = Driven::on_agx(BOTH);
    driven.open(&path);
    driven.run([brighter()]);
    driven.writes();
    assert!(edit(&driven).tool(DYNAMIC_RANGE).is_none());

    let view = ViewOptions {
        tone_mapper: Method::Sigmoid,
        ..ViewOptions::default()
    };
    let mut sigmoid = Driven::with(BOTH, view);
    sigmoid.open(&path);
    assert_eq!(method(&sigmoid), "agx");
    let operations = planned(&sigmoid);
    assert!(operations.contains(&"agx"), "{operations:?}");
    assert!(!operations.contains(&"sigmoid"), "{operations:?}");
    remove(&path);
}

/// A photo on a camera card with no edit opens on the setting's method, AgX's or Sigmoid's,
/// as its export of the open photo and of its file take it: given no default steps, nothing
/// written on the card (decisions 85 and 142).
#[test]
fn a_card_photo_with_no_edit_starts_on_the_setting_s_method() {
    for (setting, id) in [(Method::Agx, "agx"), (Method::Sigmoid, "sigmoid")] {
        let card = Card::new(&format!("tone-mapper-card-{id}"));
        let before = card.files();
        let view = ViewOptions {
            tone_mapper: setting,
            ..ViewOptions::default()
        };
        let mut driven = Driven::with(BOTH, view);
        let opened = driven.open(&card.photo);
        assert!(driven.engine.open.as_ref().unwrap().view_only.is_some());
        assert_eq!(method(&driven), id);
        assert!(planned(&driven).contains(&id), "{:?}", planned(&driven));
        assert!(history(&opened).steps.is_empty(), "{opened:?}");
        let photos = std::slice::from_ref(&card.photo);
        let live = driven.engine.live_among(photos).expect("live");
        assert_eq!(method_of(&live.edit), id);
        assert_eq!(method_of(&sidecar::starting_edit(None, setting)), id);
        driven.run([Command::Close]);
        driven.settle();
        assert_eq!(card.files(), before, "{id}");
    }
}

/// A photo whose file holds no step but opens for viewing only, a newer build's or one with
/// a problem, keeps the edit it read, AgX's, in a session given Sigmoid, on a card too.
#[test]
fn a_view_only_file_with_no_step_keeps_the_edit_it_read() {
    let empty = sidecar::to_xml(&Edit::default(), OPERATIONS, BOTH, "0.9.0");
    let newer = (empty.replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#))
        .replace("0.9.0", "9.0.0");
    let problem = empty.replace("apertrust:tools", "apertrust:modules");
    let view = ViewOptions {
        tone_mapper: Method::Sigmoid,
        ..ViewOptions::default()
    };
    for (name, xml, newer) in [("newer", newer, true), ("problem", problem, false)] {
        let path = scratch(&format!("tone-mapper-view-only-{name}"));
        let card = Card::new(&format!("tone-mapper-view-only-card-{name}"));
        let loaded = sidecar::from_xml(&xml, OPERATIONS, BOTH, &[]).unwrap();
        assert!(loaded.log.steps().is_empty(), "{name}");
        let reason = loaded.view_only().expect("for viewing only").reason;
        let told = match reason {
            sidecar::Reason::Newer(_) => true,
            sidecar::Reason::Unreadable(_) => false,
            sidecar::Reason::Card(_) => panic!("{name}: {reason:?}"),
        };
        assert_eq!(told, newer, "{name}: {reason:?}");
        let read = sidecar::starting_edit(Some(&loaded), Method::Sigmoid);
        assert_eq!(read, loaded.edit, "{name}");
        for photo in [&path, &card.photo] {
            std::fs::write(sidecar::path_for(photo), &xml).unwrap();
            let mut driven = Driven::with(BOTH, view);
            driven.open(photo);
            assert_eq!(method(&driven), "agx", "{name}: {}", photo.display());
            assert!(planned(&driven).contains(&"agx"), "{name}");
            driven.run([Command::Close]);
            driven.settle();
            assert_eq!(
                std::fs::read_to_string(sidecar::path_for(photo)).unwrap(),
                xml
            );
        }
        remove(&path);
    }
}

/// A style applied in Replace mode setting Exposure, named `name`.
fn replace(name: &str) -> Command {
    Command::ApplyStyle {
        name: name.to_owned(),
        file: format!("{name}.apstyle"),
        mode: StyleMode::Replace,
        tools: vec![("exposure".to_owned(), on("exposure", 0.5))],
        photos: Vec::new(),
    }
}

/// A reset of the whole edit, History's Reset or a style applied in Replace mode, on the
/// open photo or not, goes back to a new photo's edit on the setting's method, AgX's or
/// Sigmoid's, whatever method the edit held, as darktable's reset of the history applies
/// the workflow's defaults again; its step holds it, so the log folds to it.
#[test]
fn a_reset_of_the_whole_edit_starts_on_the_setting_s_method() {
    use crate::history::{Defaults, Log, MachineId};
    use crate::session::styles::{Applied, Batch, Style, style_log};
    use apertrust_library::clock::{Clock, wall_clock};
    let settings = [
        (Method::Agx, Method::Sigmoid, "agx"),
        (Method::Sigmoid, Method::Agx, "sigmoid"),
    ];
    for (setting, held, id) in settings {
        for (case, reset) in [("reset", Command::Reset), ("replace", replace("plain"))] {
            let path = scratch(&format!("tone-mapper-{case}-{id}"));
            let view = ViewOptions {
                tone_mapper: held,
                ..ViewOptions::default()
            };
            let mut driven = Driven::with(BOTH, view);
            driven.open(&path);
            driven.run([brighter(), Command::ToneMapper(setting)]);
            assert_ne!(
                method(&driven),
                id,
                "{case}: the edit holds the other method"
            );
            let events = driven.run([reset]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert_eq!(method(&driven), id, "{case}");
            assert!(
                planned(&driven).contains(&id),
                "{case}: {:?}",
                planned(&driven)
            );
            let log = driven.engine.open.as_ref().unwrap().history.log().fold();
            assert_eq!(method_of(&log), id, "{case}: the log");
            remove(&path);
        }

        // A photo not open, its log begun on the other method.
        let mut log = Log::default();
        let clock = Clock::now(None, MachineId::current());
        log.add_new(&Defaults::new(BOTH, OPERATIONS, held), clock);
        assert_ne!(method_of(&log.fold()), id);
        let applied = Applied::Style {
            name: "plain".to_owned(),
            file: "plain.apstyle".to_owned(),
            mode: StyleMode::Replace,
        };
        let tools = [("exposure".to_owned(), on("exposure", 0.5))];
        let style = Style {
            applied: &applied,
            tools: &tools,
        };
        let batch = Batch {
            id: history::BatchId(0x1922),
            wall: wall_clock(),
        };
        let defaults = Defaults::new(BOTH, OPERATIONS, setting);
        let image = ImageContext::full(0, 0);
        let (styled, ..) = style_log(
            (log, Vec::new()),
            &defaults,
            style,
            (BOTH, &image, &Base::new(OPERATIONS, &image)),
            batch,
        )
        .unwrap()
        .expect("a change");
        assert_eq!(method_of(&styled.fold()), id, "not open");
    }
}

/// Undo after a reset of the whole edit, History's Reset or a style applied in Replace mode,
/// brings back the method the edit held before it, AgX's or Sigmoid's, though the setting
/// names the other: the reset's steps, its Reset and Dynamic range's, share one batch.
#[test]
fn undo_after_a_reset_of_the_whole_edit_brings_back_the_earlier_method() {
    let settings = [
        (Method::Agx, Method::Sigmoid, "sigmoid"),
        (Method::Sigmoid, Method::Agx, "agx"),
    ];
    for (setting, held, held_id) in settings {
        for (case, reset) in [("reset", Command::Reset), ("replace", replace("plain"))] {
            let path = scratch(&format!("tone-mapper-undo-{case}-{held_id}"));
            let view = ViewOptions {
                tone_mapper: held,
                ..ViewOptions::default()
            };
            let mut driven = Driven::with(BOTH, view);
            driven.open(&path);
            driven.run([brighter(), Command::ToneMapper(setting)]);
            assert_eq!(method(&driven), held_id, "{case}");
            let events = driven.run([reset]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert_ne!(method(&driven), held_id, "{case}: reset");
            let events = driven.run([Command::Undo]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            assert_eq!(method(&driven), held_id, "{case}: undone");
            assert!(
                planned(&driven).contains(&held_id),
                "{case}: {:?}",
                planned(&driven)
            );
            let open = driven.engine.open.as_ref().unwrap();
            assert_eq!(
                method_of(&open.history.log().fold()),
                held_id,
                "{case}: the log"
            );
            assert!(open.history.log().styles().is_empty(), "{case}: the styles");
            assert!(edit(&driven).tool("exposure").is_some(), "{case}: Exposure");
            remove(&path);
        }
    }
}

/// A style applied in Replace mode setting Dynamic range on the other method, laid on a newer
/// file the session takes in: Dynamic range's state before it stays the edit of a new
/// photo's default steps, on the method of the setting it was applied under, AgX's or
/// Sigmoid's, as the style's own application recorded it, though the setting changed
/// before the take-in, so its Clear puts that method back.
#[test]
fn a_replace_laid_on_a_newer_file_keeps_the_method_it_was_applied_under() {
    let settings = [
        (Method::Sigmoid, "sigmoid", 1, "agx", Method::Agx),
        (Method::Agx, "agx", 0, "sigmoid", Method::Sigmoid),
    ];
    let cases = settings
        .into_iter()
        .flat_map(|(setting, id, other, other_id, changed)| {
            [(setting, "kept"), (changed, "changed")]
                .map(|(later, case)| (setting, id, other, other_id, later, case))
        });
    for (setting, id, other, other_id, later, case) in cases {
        let id_case = format!("{id}, the setting {case}");
        let path = scratch(&format!("tone-mapper-replace-newer-{id}-{case}"));
        let view = ViewOptions {
            tone_mapper: setting,
            ..ViewOptions::default()
        };
        let mut driven = Driven::with(BOTH, view);
        driven.open(&path);
        driven.run([brighter()]);
        driven.writes();
        // Another program's change of Exposure, a minute after the file's last step.
        write_elsewhere(&path, BOTH, (&Exposure, on("exposure", 2.0)), false);
        let mut method_row = ToolValues::new();
        method_row.set(METHOD, ControlValue::Choice(other));
        driven.run([Command::ApplyStyle {
            name: "plain".to_owned(),
            file: "plain.apstyle".to_owned(),
            mode: StyleMode::Replace,
            tools: vec![(DYNAMIC_RANGE.to_owned(), method_row)],
            photos: Vec::new(),
        }]);
        assert_eq!(method(&driven), other_id, "{id_case}");
        let before = |driven: &Driven| {
            let open = driven.engine.open.as_ref().unwrap();
            let style = &open.history.log().styles()[0];
            let kept = style.tools.iter().find(|kept| kept.tool == DYNAMIC_RANGE);
            kept.expect("Dynamic range").before.clone()
        };
        assert_eq!(before(&driven), setting.values(), "{id_case}: applied");
        driven.run([Command::ToneMapper(later)]);
        // The session's save finds the newer file first.
        assert!(driven.writes().is_empty(), "{id_case}");
        driven.engine.newer_file(false);
        assert_eq!(before(&driven), setting.values(), "{id_case}: taken in");
        driven.run([Command::ClearStyle {
            name: "plain".to_owned(),
            file: "plain.apstyle".to_owned(),
        }]);
        assert_eq!(method(&driven), id, "{id_case}: cleared");
        remove(&path);
    }
}

/// A style applied in Replace mode setting Dynamic range alone on the other method, then
/// History compressed before a save, laid on a newer file the session takes in: Compress
/// keeps the Replace's Reset and its Dynamic range step with no list and writes the list on
/// a step of its own, and Dynamic range's state before the style stays the method the
/// Replace began from, so its Clear puts that method back.
#[test]
fn a_compressed_replace_laid_on_a_newer_file_keeps_the_method_it_began_from() {
    let settings = [
        (Method::Sigmoid, "sigmoid", 1, "agx"),
        (Method::Agx, "agx", 0, "sigmoid"),
    ];
    for (setting, id, other, other_id) in settings {
        let path = scratch(&format!("tone-mapper-compressed-replace-newer-{id}"));
        let view = ViewOptions {
            tone_mapper: setting,
            ..ViewOptions::default()
        };
        let mut driven = Driven::with(BOTH, view);
        driven.open(&path);
        driven.run([brighter()]);
        driven.writes();
        // Another program's change of Exposure, a minute after the file's last step.
        write_elsewhere(&path, BOTH, (&Exposure, on("exposure", 2.0)), false);
        let mut method_row = ToolValues::new();
        method_row.set(METHOD, ControlValue::Choice(other));
        let events = driven.run([
            Command::ApplyStyle {
                name: "plain".to_owned(),
                file: "plain.apstyle".to_owned(),
                mode: StyleMode::Replace,
                tools: vec![(DYNAMIC_RANGE.to_owned(), method_row)],
                photos: Vec::new(),
            },
            Command::Compress { up_to: None },
        ]);
        assert!(failures(&events).is_empty(), "{id}: {events:?}");
        assert_eq!(method(&driven), other_id, "{id}");
        let open = driven.engine.open.as_ref().unwrap();
        let steps = open.history.log().steps();
        assert!(
            (steps.iter()).any(|step| matches!(step.change, history::Change::Reset(_))),
            "{id}: Compress keeps the Reset: {steps:?}"
        );
        // The session's save finds the newer file first.
        assert!(driven.writes().is_empty(), "{id}");
        driven.engine.newer_file(false);
        let open = driven.engine.open.as_ref().unwrap();
        let style = &open.history.log().styles()[0];
        let kept = style.tools.iter().find(|kept| kept.tool == DYNAMIC_RANGE);
        assert_eq!(
            kept.expect("Dynamic range").before,
            setting.values(),
            "{id}: taken in"
        );
        driven.run([Command::ClearStyle {
            name: "plain".to_owned(),
            file: "plain.apstyle".to_owned(),
        }]);
        assert_eq!(method(&driven), id, "{id}: cleared");
        remove(&path);
    }
}

/// The log the sidecar beside `photo` holds, read with Exposure and Dynamic range.
fn saved(photo: &Path) -> history::Log {
    (sidecar::read(&sidecar::path_for(photo), OPERATIONS, BOTH, &[]))
        .unwrap()
        .log
}

/// A style applied in Replace mode to several photos, the setting on Sigmoid, names in its
/// `Ended` each photo it changed whose method its reset moved there, from the method it held,
/// the open photo and those not open alike; none where it moved none, where the style sets
/// Dynamic range itself, or in Append mode, which resets nothing (decision 142).
#[test]
fn a_replace_on_several_photos_names_those_moved_to_the_setting_s_method() {
    use crate::session::MovedMethod;
    let sets_method = {
        let mut values = ToolValues::new();
        values.set(METHOD, ControlValue::Choice(1));
        values
    };
    let (agx, sigmoid) = (Method::Agx, Method::Sigmoid);
    // The methods the photos hold, the open one last; the style's mode and whether it sets
    // Dynamic range; the methods the photos moved from, those not open first.
    let cases = [
        (
            "mixed",
            [agx, sigmoid, agx],
            StyleMode::Replace,
            false,
            vec!["agx", "agx"],
        ),
        (
            "all-agx",
            [agx, agx, agx],
            StyleMode::Replace,
            false,
            vec!["agx", "agx", "agx"],
        ),
        (
            "none-moved",
            [sigmoid; 3],
            StyleMode::Replace,
            false,
            vec![],
        ),
        (
            "sets-the-method",
            [agx, sigmoid, agx],
            StyleMode::Replace,
            true,
            vec![],
        ),
        (
            "append",
            [agx, sigmoid, agx],
            StyleMode::Append,
            false,
            vec![],
        ),
    ];
    for (case, held, mode, sets, from) in cases {
        // Each a file on the disk, as a batch's job reaches it.
        let paths: Vec<PathBuf> = (0..3)
            .map(|n| {
                let path = scratch(&format!("tone-mapper-moved-{case}-{n}"));
                std::fs::write(&path, b"a raw").unwrap();
                path
            })
            .collect();
        let mut driven = Driven::with(BOTH, ViewOptions::default());
        // Each photo opened on its method, made an edit of and saved; the open one last.
        for (path, method) in paths.iter().zip(held) {
            driven.run([Command::ToneMapper(method)]);
            driven.open(path);
            driven.run([brighter()]);
            driven.writes();
        }
        driven.run([Command::ToneMapper(sigmoid)]);
        let mut tools = vec![("exposure".to_owned(), on("exposure", 0.5))];
        if sets {
            tools.push((DYNAMIC_RANGE.to_owned(), sets_method.clone()));
        }
        let style = Command::ApplyStyle {
            name: "plain".to_owned(),
            file: "plain.apstyle".to_owned(),
            mode,
            tools,
            photos: paths.clone(),
        };
        let events = driven.run([style]);
        assert!(failures(&events).is_empty(), "{case}: {events:?}");
        let heard = until_ended(&mut driven);
        let Some(BatchEvent::Ended { changed, moved, .. }) = ended(&heard) else {
            unreachable!()
        };
        assert_eq!(changed.len(), 3, "{case}: {:?}", ended(&heard));
        let moved: &[MovedMethod] = moved;
        assert!(
            moved
                .iter()
                .all(|moved| moved.to == "sigmoid" && changed.contains(&moved.photo)),
            "{case}: {moved:?}"
        );
        let mut origins: Vec<&str> = moved.iter().map(|moved| moved.from.as_str()).collect();
        origins.sort_unstable();
        assert_eq!(origins, from, "{case}");
        // Each photo named is on Sigmoid where the Replace left it, so the count is real:
        // the open one in the session, the others in their sidecars.
        driven.writes();
        if mode == StyleMode::Replace && !sets {
            let open = driven.engine.open.as_ref().unwrap();
            for photo in moved.iter().map(|moved| &moved.photo) {
                let edit = match *photo == paths[2] {
                    true => open.edit.clone(),
                    false => saved(photo).fold(),
                };
                assert_eq!(method_of(&edit), "sigmoid", "{case}: {}", photo.display());
            }
        }
        for path in &paths {
            remove(path);
        }
    }
}
