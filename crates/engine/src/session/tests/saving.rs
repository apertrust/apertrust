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
use crate::session::writer::{Job, Order, SLOW_STAMPS, written_stamp};

/// A write whose file's metadata could not be read after its rename records the file's
/// stamp as it is now, so the next save compares with this write's file and is never
/// taken for another program's change and skipped.
#[test]
fn a_write_with_no_metadata_records_the_file_as_it_is() {
    let raw = scratch("no-metadata");
    let edit = raw.with_file_name("synthetic.ARW.apxmp");
    std::fs::write(&edit, b"<x:xmpmeta>one</x:xmpmeta>").unwrap();
    let before = Stamp::of(&edit);
    std::fs::write(&edit, b"<x:xmpmeta>one, longer</x:xmpmeta>").unwrap();
    let now = Stamp::of(&edit);
    assert!(now.is_some() && now != before);
    assert_eq!(written_stamp(&edit, None), now);
    assert_eq!(written_stamp(&edit, before), before);
    remove(&raw);
}

/// The writer looks at a file it wrote for its stamp before it takes the lock the
/// engine takes too, so a slow mount never holds the engine up; what it finds is still
/// what the next write compares.
#[test]
fn a_written_file_s_stamp_is_read_outside_the_lock() {
    let photo = scratch("stamp-unlocked");
    let path = sidecar::path_for(&photo);
    // Holding the bytes already, the write reads no metadata, and looks at the file.
    std::fs::write(&path, XML).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    let base = crate::session::history::Base::default;
    writer.watch(Some((&path, Stamp::of(&path), base())));
    let (looking, writer_looks) = mpsc::channel();
    let (go, writer_goes) = mpsc::channel();
    let slow = (path.clone(), looking, writer_goes);
    SLOW_STAMPS.lock().unwrap().push(slow);
    writer.write(path.clone(), XML.to_owned(), 1, false, base());
    writer_looks
        .recv_timeout(Duration::from_secs(10))
        .expect("the writer looks at the file");
    assert!(writer.files.try_lock().is_ok(), "looked at under the lock");
    drop(go);
    writer.flush(Some(&path));
    let known = writer.files().known.clone();
    assert_eq!(known, Some((path.clone(), Stamp::of(&path))));
    remove(&photo);
}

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
    let handed = driven.engine.handed;
    driven.run([set("brightness", ControlValue::Number(1.0), true)]);
    driven.run([reset("brightness")]);
    assert_eq!(driven.engine.handed - handed, 2);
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

/// What the writer tests write: the writer writes whatever it is given.
const XML: &str = "<x:xmpmeta/>";

fn job(path: &Path, through: u64, held: bool) -> Job {
    Job {
        path: path.to_owned(),
        xml: XML.to_owned(),
        through,
        held,
        generation: 0,
        base: Arc::default(),
    }
}

/// A write handed over before the live photo's newer sidecar was taken in, or another
/// photo watched, is dropped unwritten: here held up by the writer's knowledge of the
/// file, which the test holds while the file is taken.
#[test]
fn a_write_handed_over_before_a_newer_file_was_taken_is_dropped() {
    let photo = scratch("stale-generation");
    let path = sidecar::path_for(&photo);
    std::fs::write(&path, b"another program's").unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((
        &path,
        Stamp::of(&path),
        crate::session::history::Base::default(),
    )));
    let jobs = writer.jobs.as_ref().expect("the writer runs");
    {
        let mut files = writer.files();
        writer.lock().pending.insert(path.clone(), 1);
        let stale = Job {
            generation: files.generation(&path),
            ..job(&path, 1, false)
        };
        jobs.send(Order::Write(stale)).unwrap();
        // Taken in before the writer reaches the write.
        files.raise(&path);
    }
    writer.flush(Some(&path));
    assert_eq!(std::fs::read(&path).unwrap(), b"another program's");
    assert!(!writer.failed(&path));
    remove(&photo);
}

/// A photo that is not live is written over its sidecar as read, by its size, modified
/// time and hash, as `apertrust-cli edit` writes (decision 109): never over a file
/// another program wrote since, one that kept the size and set the time back among
/// them, nor over one that cannot be read.
#[test]
fn a_write_over_the_file_as_read_is_made_only_over_that_file() {
    let photo = scratch("write-over");
    let path = sidecar::path_for(&photo);
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    // As the job reads it, through the writer after the writes handed over before.
    let read = |writer: &Writer| {
        let mut read = writer.read(vec![path.clone()]).recv_timeout(TEST_WAIT);
        read.as_mut().unwrap().remove(0).file_stamp()
    };
    // No file as read and none since: written.
    let stamp = read(&writer);
    assert_eq!(stamp, None);
    let over = writer.write_over(path.clone(), "<ours/>".to_owned(), stamp);
    assert!(matches!(answered(over), Over::Written));
    assert_eq!(std::fs::read(&path).unwrap(), b"<ours/>");
    // As read: written.
    let stamp = read(&writer);
    let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
    assert!(matches!(answered(over), Over::Written));
    assert_eq!(std::fs::read(&path).unwrap(), XML.as_bytes());
    // Another program's bytes of the same size, the modified time set back as it was.
    std::fs::write(&path, b"<ours/>").unwrap();
    let stamp = read(&writer);
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::write(&path, b"<them/>").unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
    assert!(matches!(answered(over), Over::Changed));
    assert_eq!(std::fs::read(&path).unwrap(), b"<them/>");
    // No file as read, one written since.
    std::fs::remove_file(&path).unwrap();
    let stamp = read(&writer);
    std::fs::write(&path, b"<them/>").unwrap();
    let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
    assert!(matches!(answered(over), Over::Changed));
    assert_eq!(std::fs::read(&path).unwrap(), b"<them/>");
    // A folder in its place, which cannot be read: nothing written over it.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let over = writer.write_over(path.clone(), XML.to_owned(), None);
    assert!(matches!(answered(over), Over::Failed(_)));
    assert!(path.is_dir());
    remove(&photo);
}

/// The writer's generation is kept by file (decision 109): while a write over the
/// sidecar of a photo that is not live waits, the live photo's newer file taken in and
/// another photo opened drop none of it, and only its own photo's open drops its write.
#[test]
fn another_file_s_generation_drops_no_write_over_a_file_as_read() {
    let photo = scratch("write-over-generations");
    let live = sidecar::path_for(&photo);
    let other = photo.with_file_name("other.ARW.apxmp");
    let opened = photo.with_file_name("opened.ARW.apxmp");
    let base = crate::session::history::Base::default;
    std::fs::write(&live, XML).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((&live, Stamp::of(&live), base())));
    // Another program writes the live photo's sidecar, which a write finds.
    std::fs::write(&live, b"another program's, longer").unwrap();
    writer.write(live.clone(), XML.to_owned(), 1, false, base());
    writer.flush(None);
    let permit = writer.hold();
    let to_other = writer.write_over(other.clone(), XML.to_owned(), None);
    let to_opened = writer.write_over(opened.clone(), XML.to_owned(), None);
    // While they wait: the newer file taken in, then another photo opened.
    assert!(writer.take_newer(&live).is_some());
    writer.watch(Some((&opened, None, base())));
    drop(permit);
    assert!(matches!(answered(to_other), Over::Written));
    assert_eq!(std::fs::read(&other).unwrap(), XML.as_bytes());
    assert!(matches!(answered(to_opened), Over::Dropped));
    assert!(!opened.exists());
    writer.flush(None);
    assert!(writer.lock().pending.is_empty());
    remove(&photo);
}

/// A held write, as a cancel's (decision 42), is compared with the file too: one another
/// program changed is left for the engine, never taken as the file the writer knows.
#[test]
fn a_held_write_finds_another_program_s_file() {
    let photo = scratch("held-newer");
    let path = sidecar::path_for(&photo);
    std::fs::write(&path, XML).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((
        &path,
        Stamp::of(&path),
        crate::session::history::Base::default(),
    )));
    std::fs::write(&path, b"another program's, longer").unwrap();
    writer.write(
        path.clone(),
        XML.to_owned(),
        1,
        true,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert!(writer.take_newer(&path).is_some());
    // Still compared with what the session read, so the next write finds it again.
    writer.write(
        path.clone(),
        XML.to_owned(),
        2,
        false,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert_eq!(std::fs::read(&path).unwrap(), b"another program's, longer");
    assert!(writer.take_newer(&path).is_some());
    remove(&photo);
}

/// An edit the file is to hold already, as a cancel hands over (decision 42), is
/// written after the file's last write failed.
#[test]
fn a_held_edit_is_written_after_a_failed_write() {
    let folder = scratch("held-failed").with_file_name("not yet");
    let path = folder.join("synthetic.ARW.apxmp");
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.write(
        path.clone(),
        XML.to_owned(),
        1,
        false,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert!(writer.failed(&path));
    std::fs::create_dir_all(&folder).unwrap();
    writer.write(
        path.clone(),
        XML.to_owned(),
        2,
        true,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert!(path.exists());
    assert!(!writer.failed(&path));
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_held_save_hashes_the_preserved_packet_instead_of_new_serialisation() {
    let photo = scratch("held-thumbnail-hash");
    let path = sidecar::path_for(&photo);
    let original = b"<x:xmpmeta>packet from an older build</x:xmpmeta>";
    std::fs::write(&path, original).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((
        &path,
        Stamp::of(&path),
        crate::session::history::Base::default(),
    )));
    writer.write(
        path.clone(),
        XML.to_owned(),
        1,
        true,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(
        writer.lock().saved.get(&path).map(|(hash, _, _)| *hash),
        Some(library::edit_hash(original))
    );
    remove(&photo);
}

/// The writer writes only the latest of a file's edits waiting, and a held one in place
/// of one still to write is written (decision 42). Held up in another file's write by
/// its state, which the test holds, the writer finds both of `p`'s waiting together.
#[test]
fn a_held_edit_in_place_of_one_still_to_write_is_written() {
    let photo = scratch("held-merged");
    let (q, p) = (
        photo.with_file_name("q.apxmp"),
        photo.with_file_name("p.apxmp"),
    );
    let (woken, wakes) = mpsc::channel();
    let (sent, _saved) = outbox::channel(Arc::new(move || {
        let _ = woken.send(());
    }));
    let writer = Writer::start(sent);
    let jobs = writer.jobs.as_ref().expect("the writer runs");
    {
        let mut state = writer.lock();
        state.pending.insert(p.clone(), 2);
        jobs.send(Order::Write(job(&q, 1, false))).unwrap();
        // Told of q's write, the writer waits for its state.
        wakes.recv_timeout(TEST_WAIT).expect("q is written");
        jobs.send(Order::Write(job(&p, 2, false))).unwrap();
        jobs.send(Order::Write(job(&p, 3, true))).unwrap();
    }
    writer.flush(Some(&p));
    assert!(p.exists());
    remove(&photo);
}
