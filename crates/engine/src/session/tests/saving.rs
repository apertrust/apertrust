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

//! Saving: the edit written to its sidecar and when, a failed write tried again, and a file
//! another program wrote.

use super::*;

#[test]
fn done_saves_the_edit_and_it_reads_back() {
    let path = scratch("saved");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    // A drag saves nothing until it is done, then once, saying how far it got.
    driven.run([set("grain", ControlValue::Number(10.0), false)]);
    driven.run([set("grain", ControlValue::Number(20.0), false)]);
    assert!(driven.writes().is_empty());
    let edited = driven.run([set("grain", ControlValue::Number(30.0), true)]);
    let writes = driven.writes();
    let through = driven.engine.applied;
    assert!(
        matches!(&writes[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through),
        "{writes:?}"
    );
    let xml = std::fs::read_to_string(&sidecar).unwrap();
    assert!(xml.contains(r#"control:grain="30""#), "{xml}");
    // It records the build the client handed the session.
    assert!(
        xml.contains(&format!(r#"x:xmptk="Apertrust {BUILD}""#)),
        "{xml}"
    );
    // A keep saves.
    driven.run([Command::Keep {
        tool: "sample".to_owned(),
        control: "size".to_owned(),
        kept: true,
    }]);
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);

    // Opened again, the photo has its edit back, and renders as it did.
    let mut again = Driven::new(&[&Sample]);
    let events = again.open(&path);
    assert!(frame(&again.gpu, &events) == frame(&driven.gpu, &edited));
    let values = values(&events);
    let grain = control(values, "sample", "grain");
    assert_eq!(
        (&grain.value, grain.mark),
        (&ControlValue::Number(30.0), Some(Mark::Kept))
    );
    assert_eq!(control(values, "sample", "size").mark, Some(Mark::Kept));
    remove(&path);
}

/// File › Close: a change never completed is saved, the photo is dropped, and nothing
/// more is said of it; a resize then renders nothing, and a second close does nothing.
#[test]
fn close_saves_what_the_edit_still_needs_and_drops_the_photo() {
    let path = scratch("closed");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("grain", ControlValue::Number(20.0), false)]);
    assert!(driven.writes().is_empty());
    let events = driven.run([Command::Close]);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    let xml = std::fs::read_to_string(&sidecar).unwrap();
    assert!(xml.contains(r#"control:grain="20""#), "{xml}");
    assert!(driven.engine.open.is_none() && driven.engine.display.is_none());
    let resize = Command::Resize {
        width: 50,
        height: 50,
    };
    let events = driven.run([resize, Command::Close]);
    assert!(events.is_empty(), "{events:?}");
    assert!(driven.writes().is_empty());
    remove(&path);
}

/// `xml` with a tool entry for `lens`, which no build here has, before the others.
fn with_lens(xml: &str) -> String {
    xml.replacen(
        "<rdf:Seq>\n",
        "<rdf:Seq>\n<rdf:li><rdf:Description apertrust:tool=\"lens\" apertrust:toolVersion=\"1\" control:amount=\"1\"/></rdf:li>\n",
        1,
    )
}

/// Every command that changes an edit, each refused on a photo open for viewing only.
fn every_edit() -> Vec<Command> {
    vec![
        set("brightness", ControlValue::Number(1.0), true),
        set("grain", ControlValue::Number(20.0), false),
        reset("brightness"),
        Command::ResetTool {
            tool: "sample".to_owned(),
        },
        Command::Keep {
            tool: "sample".to_owned(),
            control: "size".to_owned(),
            kept: true,
        },
        apply("grainy"),
        Command::SetTool {
            tool: "sample".to_owned(),
            values: ToolValues::new(),
        },
        Command::Set {
            operation: "exposure".to_owned(),
            param: "black".to_owned(),
            value: Value::Float(0.01),
            instance: 0,
        },
        Command::Enable {
            tool: "sample".to_owned(),
            on: false,
        },
        Command::Reset,
        cancel(),
    ]
}

#[test]
fn a_newer_apertrust_s_edit_opens_for_viewing_only_and_is_never_written() {
    let brightened_by = brightened("0.9.0");
    let cases = [
        (
            "file",
            brightened_log("0.9.0").replace(r#"apertrust:version="2""#, r#"apertrust:version="3""#),
            sidecar::Newer::Version(3),
        ),
        (
            "tool",
            brightened_by.replace(
                r#"apertrust:toolVersion="1""#,
                r#"apertrust:toolVersion="2""#,
            ),
            sidecar::Newer::ToolVersion {
                tool: "sample".to_owned(),
                version: "2".to_owned(),
                has: 1,
            },
        ),
        (
            "unreadable",
            brightened_by.replace(
                r#"apertrust:toolVersion="1""#,
                r#"apertrust:toolVersion="2.0""#,
            ),
            sidecar::Newer::ToolVersion {
                tool: "sample".to_owned(),
                version: "2.0".to_owned(),
                has: 1,
            },
        ),
        (
            "unknown",
            with_lens(&brightened_by),
            sidecar::Newer::Tool("lens".to_owned()),
        ),
    ];
    for (name, xml, newer) in cases {
        let path = scratch(&format!("newer-{name}"));
        let sidecar = sidecar::path_for(&path);
        std::fs::write(&sidecar, &xml).unwrap();
        let mut driven = Driven::new(&[&Sample]);
        let opened = driven.open(&path);
        let Some(Event::Opened(photo)) = opened.first() else {
            unreachable!()
        };
        assert_eq!(
            photo.view_only,
            Some(ViewOnly {
                build: Some("0.9.0".to_owned()),
                reason: sidecar::Reason::Newer(newer),
            }),
            "{name}"
        );
        // What this build reads renders, and no control can change it.
        let exposure = ("exposure", "exposure", Value::Float(0.7 + 0.5));
        assert!(frame(&driven.gpu, &opened) == direct(&driven.gpu, &[], &[exposure]));
        let values = values(&opened);
        let brightness = control(values, "sample", "brightness");
        assert_eq!(brightness.value, ControlValue::Number(0.5), "{name}");
        let sample = &values.tools[0];
        assert!(sample.controls.iter().all(|c| !c.available), "{name}");
        assert!(look(values).available.is_empty(), "{name}");

        // Every change refused, nothing written, then nothing as the photo closes,
        // nor as the session ends.
        let events = driven.run(every_edit());
        let failures = failures(&events);
        assert_eq!(failures.len(), every_edit().len(), "{name}: {events:?}");
        assert!(
            failures.iter().all(
                |f| matches!(f, SessionError::ViewOnly(v) if v.build.as_deref() == Some("0.9.0"))
            ),
            "{name}: {failures:?}"
        );
        assert!(driven.writes().is_empty(), "{name}");
        assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml, "{name}");
        let other = scratch(&format!("newer-{name}-other"));
        driven.open(&other);
        assert!(driven.writes().is_empty(), "{name}");
        driven.open(&path);
        let Driven {
            engine,
            saved,
            inbox,
            ..
        } = driven;
        engine.finish(inbox);
        // Nothing but the last open's picture and the end of the session's threads.
        let ended = |e: &Event| {
            matches!(
                e,
                Event::Failed(SessionError::Stopped) | Event::OpenPreview(_)
            )
        };
        assert!(saved.events().iter().all(ended), "{name}");
        assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml, "{name}");
        remove(&path);
        remove(&other);
    }
}

#[test]
fn a_retired_tool_is_left_out_and_the_photo_stays_editable() {
    let path = scratch("retired");
    let sidecar = sidecar::path_for(&path);
    std::fs::write(&sidecar, with_lens(&brightened("0.3.0"))).unwrap();
    let mut driven = Driven::new(&[&Sample]);
    driven.engine.retired = &["lens"];
    let opened = driven.open(&path);
    let Some(Event::Opened(photo)) = opened.first() else {
        unreachable!()
    };
    assert_eq!(photo.view_only, None);
    assert!(control(values(&opened), "sample", "grain").available);
    driven.run([set("grain", ControlValue::Number(30.0), true)]);
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    // Saved as this build writes it, without the retired tool's values.
    let xml = std::fs::read_to_string(&sidecar).unwrap();
    assert!(!xml.contains("lens"), "{xml}");
    assert!(xml.contains(r#"control:brightness="0.5""#), "{xml}");
    assert!(xml.contains(BUILD), "{xml}");
    remove(&path);
}

#[test]
fn a_reset_writes_and_a_change_that_changes_nothing_does_not() {
    let path = scratch("resets");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    // Resetting what is untouched leaves no file beside a photo never edited.
    driven.run([
        Command::ResetTool {
            tool: "sample".to_owned(),
        },
        reset("grain"),
        Command::Reset,
    ]);
    assert!(driven.writes().is_empty());
    assert!(!sidecar.exists());

    driven.run([set("grain", ControlValue::Number(30.0), true)]);
    // The same value again, done, changes nothing, so nothing is written.
    driven.run([set("grain", ControlValue::Number(30.0), true)]);
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    // A reset writes.
    driven.run([Command::Reset]);
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    // The log kept, its Reset last: the edit it folds to holds nothing.
    let read = sidecar::read(&sidecar, OPERATIONS, &[&Sample], &[]).unwrap();
    assert!(read.edit.is_empty());
    assert_eq!(read.log.steps().len(), 2);
    // Counted as handed to the writer, which writes the two as one where the second comes
    // before it has taken the first.
    let handed = driven.engine.seams.handed;
    driven.run([set("brightness", ControlValue::Number(1.0), true)]);
    driven.run([reset("brightness")]);
    assert_eq!(driven.engine.seams.handed - handed, 2);
    let writes = driven.writes();
    assert!(
        matches!(written(&writes)[..], [(_, true)] | [(_, true), (_, true)]),
        "{writes:?}"
    );
    remove(&path);
}

#[test]
fn a_change_never_done_is_saved_when_another_photo_opens_or_the_session_ends() {
    let first = scratch("unsaved-first");
    let second = scratch("unsaved-second");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&first);
    driven.run([set("brightness", ControlValue::Number(0.3), false)]);
    driven.open(&second);
    let writes = driven.writes();
    assert_eq!(
        written(&writes),
        [(sidecar::path_for(&first).as_path(), true)]
    );
    driven.run([Command::Set {
        operation: "exposure".to_owned(),
        param: "black".to_owned(),
        value: Value::Float(0.01),
        instance: 0,
    }]);
    assert!(driven.writes().is_empty());
    let Driven {
        engine,
        saved,
        inbox,
        ..
    } = driven;
    engine.finish(inbox);
    let writes: Vec<Event> = saved.events();
    assert_eq!(
        written(&writes),
        [(sidecar::path_for(&second).as_path(), true)]
    );
    assert!(
        std::fs::read_to_string(sidecar::path_for(&second))
            .unwrap()
            .contains(r#"param:black="0.01""#)
    );
    remove(&first);
    remove(&second);
}

/// A rating, a Metadata field and the copy's name sent just before the handle drops
/// are set and saved as an edit's change is.
#[test]
fn fields_sent_as_the_client_drops_its_handle_are_saved() {
    let path = scratch("dropped-fields");
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    open_live(&session, &wakes, &path);
    let (told, mut heard) = Heard::start();
    let (long, permit) = Synthetic::new("long", Queue::UserBackground, 1, &told).gated(1);
    session.send(Command::Test(TestCommand::Synthetic(long)));
    heard.until(&Told::Began("long", 1));
    session.send(Command::SetMetadata {
        photos: Vec::new(),
        values: Vec::new(),
        fields: vec![("dc:title".to_owned(), Some("Morning market".to_owned()))],
    });
    session.send(Command::RenameCopy {
        name: "Black and white".to_owned(),
    });
    session.send(Command::Rate {
        photos: Vec::new(),
        change: RatingChange::Stars(4),
    });
    let letting_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(permit);
    });
    drop(session);
    drop(wakes);
    letting_go.join().unwrap();
    let xml = std::fs::read_to_string(sidecar::path_for(&path)).expect("written");
    let saved = sidecar::Edits::parse(&xml, 0).unwrap();
    let copy = &saved.copies[0];
    let title = apertrust_library::fields::value(&copy.fields, "dc:title");
    assert_eq!(
        title.map(|value| value.shown()).as_deref(),
        Some("Morning market")
    );
    assert_eq!(copy.name, "Black and white");
    assert_eq!(Rating::of(&copy.fields).stars, 4);
    remove(&path);
}

/// A title and a rating on three photos, the open one among them, sent just before the
/// handle drops, as the app sends a Metadata draft as it quits: the session's end carries
/// both batches out, every photo's sidecar holding them, the open photo's and the others'
/// (decision 110).
#[test]
fn batches_sent_as_the_client_drops_its_handle_reach_every_photo() {
    let path = scratch("dropped-batches");
    let others: Vec<PathBuf> = ["other0.ARW", "other1.ARW"]
        .iter()
        .map(|name| {
            let photo = path.with_file_name(name);
            std::fs::write(&photo, b"a raw").unwrap();
            photo
        })
        .collect();
    let photos = [vec![path.clone()], others.clone()].concat();
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    open_live(&session, &wakes, &path);
    let (told, mut heard) = Heard::start();
    let (long, permit) = Synthetic::new("long", Queue::UserBackground, 1, &told).gated(1);
    session.send(Command::Test(TestCommand::Synthetic(long)));
    heard.until(&Told::Began("long", 1));
    session.send(Command::SetMetadata {
        photos: photos.clone(),
        values: Vec::new(),
        fields: vec![("dc:title".to_owned(), Some("Morning market".to_owned()))],
    });
    session.send(Command::Rate {
        photos: photos.clone(),
        change: RatingChange::Stars(3),
    });
    let letting_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(permit);
    });
    drop(session);
    drop(wakes);
    letting_go.join().unwrap();
    for photo in &photos {
        let xml = std::fs::read_to_string(sidecar::path_for(photo));
        let xml = xml.unwrap_or_else(|_| panic!("{} written", photo.display()));
        let saved = sidecar::Edits::parse(&xml, 0).unwrap();
        let copy = &saved.copies[0];
        let title = apertrust_library::fields::value(&copy.fields, "dc:title");
        assert_eq!(
            title.map(|value| value.shown()).as_deref(),
            Some("Morning market"),
            "{}",
            photo.display()
        );
        let stars = Rating::of(&copy.fields).stars;
        assert_eq!(stars, 3, "{}", photo.display());
    }
    remove(&path);
}

#[test]
fn commands_queued_when_the_client_drops_its_handle_are_saved() {
    let path = scratch("dropped");
    let other = scratch("dropped-other");
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    open_live(&session, &wakes, &path);
    // A GPU task's step holds the engine thread while the rest queues behind it and
    // the handle drops, the step let go a moment after.
    let (told, mut heard) = Heard::start();
    let (long, permit) = Synthetic::new("long", Queue::UserBackground, 1, &told).gated(1);
    session.send(Command::Test(TestCommand::Synthetic(long)));
    heard.until(&Told::Began("long", 1));
    session.send(set("grain", ControlValue::Number(25.0), false));
    session.send(set("brightness", ControlValue::Number(0.5), true));
    // A photo opened after the drop never opens, and nothing after it applies.
    session.send(Command::Open(other.clone()));
    session.send(set("brightness", ControlValue::Number(-1.0), true));
    let letting_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(permit);
    });
    drop(session);
    drop(wakes);
    letting_go.join().unwrap();
    let saved = sidecar::read(&sidecar::path_for(&path), OPERATIONS, &[&Sample], &[])
        .expect("the edit was saved")
        .edit;
    let values = saved.tool("sample").expect("the tool's values");
    assert_eq!(values.number("grain"), Some(25.0));
    assert_eq!(values.number("brightness"), Some(0.5));
    assert!(!sidecar::path_for(&other).exists());
    remove(&path);
    remove(&other);
}

#[test]
fn a_failed_write_is_reported_and_written_again() {
    let folder = scratch("missing").with_file_name("not yet");
    let path = folder.join("synthetic.ARW");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([set("brightness", ControlValue::Number(0.4), true)]);
    let writes = driven.writes();
    assert!(
        matches!(&writes[..], [Event::Failed(SessionError::Save { through, .. })] if *through == driven.engine.applied),
        "{writes:?}"
    );
    // The edit is still there.
    assert_eq!(
        control(values(&events), "sample", "brightness").value,
        ControlValue::Number(0.4)
    );
    // Once the folder exists, closing the photo writes the edit again, changed or not.
    std::fs::create_dir_all(&folder).unwrap();
    driven.open(&scratch("missing-other"));
    assert_eq!(written(&driven.writes()), [(sidecar.as_path(), true)]);
    let saved = sidecar::read(&sidecar, OPERATIONS, &[&Sample], &[])
        .unwrap()
        .edit;
    assert_eq!(
        saved.tool("sample").and_then(|v| v.number("brightness")),
        Some(0.4)
    );
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    remove(&scratch("missing-other"));
}

/// Try again (`RetrySave`) writes the edit again after a failed write, and nothing
/// otherwise; a gesture under way goes on.
#[test]
fn retry_save_writes_again_only_after_a_failed_write() {
    let folder = scratch("retry").with_file_name("not yet");
    let path = folder.join("synthetic.ARW");
    let sidecar = sidecar::path_for(&path);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(0.4), true)]);
    assert!(matches!(
        &driven.writes()[..],
        [Event::Failed(SessionError::Save { .. })]
    ));
    // Still failing, it fails again; once the folder exists, it is written.
    driven.run([Command::RetrySave]);
    assert!(matches!(
        &driven.writes()[..],
        [Event::Failed(SessionError::Save { .. })]
    ));
    std::fs::create_dir_all(&folder).unwrap();
    driven.run([Command::RetrySave]);
    let through = driven.engine.applied;
    assert!(
        matches!(&driven.writes()[..], [Event::Saved { path, through: t }] if *path == sidecar && *t == through)
    );
    // Written, it writes nothing more, and leaves a gesture under way.
    driven.run([
        set("brightness", ControlValue::Number(0.6), false),
        Command::RetrySave,
    ]);
    assert!(driven.writes().is_empty());
    assert!(driven.engine.open.as_ref().unwrap().gesture.is_some());
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}
