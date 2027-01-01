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

//! Thumbnails rendered from the edit and kept in the disk cache, through the session.

use super::*;
use crate::jobs::{GpuTask, Step};
use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
use apertrust_base::settings::Choice;
use apertrust_tools::processing::dynamic_range::{DynamicRange, Method};
use apertrust_tools::processing::haze_removal::HazeRemoval;
use thumbnail::rendered::{THUMBNAIL_SETTLE, ThumbnailPlan};

fn cached(name: &str) -> (Driven, Arc<Cache>, PathBuf) {
    cached_with(name, &[&Sample])
}

fn with_cache(driven: &mut Driven, folder: &Path) -> Arc<Cache> {
    let cache = Arc::new(Cache::create(folder.join("cache")).unwrap());
    driven.engine.cache = Some(Upkeep::start(
        CacheOptions {
            cache: cache.clone(),
            limit: Limit::Unlimited,
        },
        &driven.engine.jobs.control,
        Arc::new(|| {}),
        Arc::new(AtomicBool::new(false)),
    ));
    cache
}

/// The synthetic photo `embedded.ARW`, whose raw holds an embedded picture of 64 by
/// 48, opened with a cache.
fn cached_embedded(name: &str) -> (Driven, Arc<Cache>, PathBuf) {
    cached_embedded_in(name, Driven::new(&[&Sample]))
}

/// [`cached_embedded`] in `driven`.
fn cached_embedded_in(name: &str, mut driven: Driven) -> (Driven, Arc<Cache>, PathBuf) {
    let path = scratch(name).with_file_name("embedded.ARW");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    driven.settle();
    (driven, cache, path)
}

/// Steps the jobs until each slot holds no render, the camera's picture or none.
fn embedded_only(driven: &mut Driven, cache: &Cache, path: &Path) {
    let deadline = Instant::now() + TEST_WAIT;
    let rendered = |slot: &Option<Vec<u8>>| {
        slot.as_ref()
            .is_some_and(|version| version.starts_with(library::RENDERED))
    };
    while slots(cache, path).iter().any(rendered) || driven.engine.jobs.control.pending() > 0 {
        step(driven);
        assert!(Instant::now() < deadline);
    }
}

fn cached_with(
    name: &str,
    tools: &'static [&'static dyn ProcessingTool],
) -> (Driven, Arc<Cache>, PathBuf) {
    let path = scratch(name);
    std::fs::write(&path, b"synthetic raw").unwrap();
    let mut driven = Driven::new(tools);
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.open(&path);
    (driven, cache, path)
}

/// The large synthetic photo beside `path`, opened at 512 pixels with haze removal,
/// whose full-resolution part a still reads in place, saved.
fn large_with_haze(driven: &mut Driven, path: &Path) -> PathBuf {
    let large = path.with_file_name("thumbnail-large.ARW");
    std::fs::write(&large, b"synthetic raw, large").unwrap();
    driven.run([
        Command::Open(large.clone()),
        Command::Resize {
            width: 512,
            height: 512,
        },
    ]);
    let events = driven.settle();
    assert!(failures(&events).is_empty());
    driven.run([haze(0.3, true)]);
    driven.engine.writer.flush(None);
    large
}

fn haze(value: f32, done: bool) -> Command {
    Command::SetControl {
        tool: "haze_removal".into(),
        control: "strength".into(),
        value: ControlValue::Number(value),
        done,
    }
}

fn step(driven: &mut Driven) {
    for item in driven.inbox.try_iter() {
        if let Inbox::Task(waiting) = item {
            driven.engine.jobs.background.add(waiting);
        }
    }
    driven.engine.jobs.step(&driven.gpu);
    std::thread::sleep(Duration::from_millis(1));
}

/// Steps the jobs until none is left.
fn finish(driven: &mut Driven) {
    let deadline = Instant::now() + TEST_WAIT;
    while driven.engine.jobs.control.pending() > 0 {
        step(driven);
        assert!(Instant::now() < deadline);
    }
}

/// Puts the photo's last save at `at`.
fn saved_at(driven: &mut Driven, path: &Path, at: Instant) {
    let sidecar = sidecar::path_for(path);
    let mut writes = driven.engine.writer.lock();
    writes.saved.get_mut(&sidecar).unwrap().1 = at;
}

/// Ages the photo's last save past the settle.
fn settled(driven: &mut Driven, path: &Path) {
    saved_at(driven, path, Instant::now() - Duration::from_secs(2));
}

fn slots(cache: &Cache, path: &Path) -> Vec<Option<Vec<u8>>> {
    (library::THUMBNAIL_SIZES.iter())
        .map(|&size| cache.version(THUMBNAILS, &slot_of(path, size)))
        .map(Result::unwrap)
        .collect()
}

fn written(driven: &mut Driven, cache: &Cache, path: &Path, hash: &[u8; 32]) -> Vec<Event> {
    let deadline = Instant::now() + TEST_WAIT;
    loop {
        step(driven);
        // A photo with no edit's render records its raw's facts and the Default tone
        // mapper's method, made from the live photo.
        let stamp = library::raw_stamp(path).expect("the raw's stamp");
        let method = driven.engine.tone_mapper.id();
        let current = |version: &Vec<u8>| match *hash == library::UNALTERED {
            true => matches!(
                library::unaltered_facts(version, &stamp, method),
                Some((_, library::Origin::Opened))
            ),
            false => library::rendered_matches(version, hash),
        };
        if slots(cache, path)
            .iter()
            .all(|slot| slot.as_ref().is_some_and(current))
        {
            break;
        }
        assert!(Instant::now() < deadline, "all thumbnail slots written");
    }
    driven.saved.events()
}

fn library_hash(path: &Path) -> [u8; 32] {
    library::edit_hash(&std::fs::read(path).unwrap())
}

/// Zoomed past Fit, a saved edit's thumbnail waits: no still, no wake, however long
/// it has settled, as the detail's rounds hold most of the budget; back at Fit, by a
/// factor below it too, it is due at once, and rendered.
#[test]
fn a_saved_edit_zoomed_past_fit_waits_for_fit() {
    let (mut driven, cache, path) = cached("rendered-zoomed");
    let view = |scale| {
        Command::View(crate::view::View {
            scale,
            centre: [0.5, 0.5],
        })
    };
    let events = driven.run([view(ViewScale::Factor(1.0))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .viewport
            .detail
            .is_some(),
        "zoomed"
    );
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let hash = library_hash(&sidecar::path_for(&path));
    settled(&mut driven, &path);
    assert_eq!(driven.engine.thumbnail_wait(), None);
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.jobs.control.pending(), 0);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 0);
    driven.run([view(ViewScale::Factor(0.01))]);
    assert!(
        driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .viewport
            .detail
            .is_some(),
        "kept at Fit"
    );
    assert_eq!(driven.engine.thumbnail_wait(), Some(Duration::ZERO));
    driven.engine.thumbnail_tick(false);
    written(&mut driven, &cache, &path, &hash);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    drop(driven);
    remove(&path);
}

/// A saved edit's thumbnail waits for the setup work its plan left out (decision 179): no
/// still while that work's job is held, however long the edit has settled; once the job
/// ends it is due at once, and rendered from the plan with the work done.
#[test]
fn a_thumbnail_waits_for_its_operations_setup() {
    use crate::session::testing::Deferring;
    let deferring = Deferring::new();
    let path = scratch("rendered-setup");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let operations = deferring.among(OPERATIONS);
    let mut driven = Driven::among(gpu(), operations, &[&Sample], ViewOptions::default());
    // After the session, so it drops first should the test fail.
    let holding = deferring.hold();
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let hash = library_hash(&sidecar::path_for(&path));
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 0);
    holding.release();
    driven.pump(|_, events| {
        (events.iter()).any(|e| matches!(e, Event::Frame(frame) if !frame.setup_pending))
    });
    written(&mut driven, &cache, &path, &hash);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    assert_eq!(deferring.runs(), 1);
    drop(driven);
    remove(&path);
}

#[test]
fn a_saved_edit_settles_once_and_updates_the_requested_cell() {
    let (mut driven, cache, path) = cached("rendered-settle");
    driven
        .engine
        .thumbnails
        .rendered
        .asked(19, path.parent().unwrap(), "synthetic.ARW", 256);
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let hash = library_hash(&sidecar::path_for(&path));
    // Saved a minute ahead, so no stall of the test's thread passes the settle: it
    // waits for the settle, then wakes for it.
    let at = Instant::now() + Duration::from_secs(60);
    saved_at(&mut driven, &path, at);
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.jobs.control.pending(), 0);
    let asked = Instant::now();
    let wait = driven
        .engine
        .thumbnail_wait()
        .expect("a wake for the settle");
    let (answered, due) = (Instant::now(), at + THUMBNAIL_SETTLE);
    assert!(
        wait > Duration::ZERO && asked + wait <= due && due <= answered + wait,
        "{wait:?}"
    );
    settled(&mut driven, &path);
    assert_eq!(driven.engine.thumbnail_wait(), Some(Duration::ZERO));
    driven.engine.thumbnail_tick(false);
    let events = written(&mut driven, &cache, &path, &hash);
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Library(LibraryEvent::Thumbnail {
            open: 19,
            size: 256,
            image: Some(_),
            ..
        })
    )));
    // Every size has a version of exactly the sidecar bytes, and an upright JPEG.
    for size in library::THUMBNAIL_SIZES {
        let (version, jpeg) = cache
            .read_any(THUMBNAILS, &slot_of(&path, size))
            .unwrap()
            .unwrap();
        assert!(library::rendered_matches(&version, &hash));
        let image = apertrust_raw::read_jpeg(&jpeg).unwrap();
        assert!(image.width.max(image.height) <= size);
    }
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnail_wait(), None);
    // No second render for the same saved edit, idle or leaving.
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.jobs.control.pending(), 0);
    driven.engine.thumbnail_tick(true);
    assert_eq!(driven.engine.jobs.control.pending(), 0);
    drop(driven);
    remove(&path);
}

/// Asks for the thumbnails of the photos alone at `paths` at 256.
fn alone(paths: &[&PathBuf]) -> Command {
    Command::Library(LibraryCommand::PhotoThumbnails {
        paths: paths.iter().map(|&path| path.clone()).collect(),
        size: 256,
    })
}

/// The library's events the jobs send, until `count` thumbnails of photos alone
/// have come.
fn alone_told(driven: &mut Driven, count: usize) -> Vec<LibraryEvent> {
    let deadline = Instant::now() + TEST_WAIT;
    let mut told = Vec::new();
    loop {
        told.extend(
            driven
                .saved
                .events()
                .into_iter()
                .filter_map(|event| match event {
                    Event::Library(event) => Some(event),
                    _ => None,
                }),
        );
        let alone = |e: &&LibraryEvent| matches!(e, LibraryEvent::PhotoThumbnail { .. });
        if told.iter().filter(alone).count() >= count {
            return told;
        }
        assert!(Instant::now() < deadline, "{count} thumbnails: {told:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Photos opened alone (`docs/library.md`, One photo) get their thumbnails as a
/// folder's photos do, from the cache where it holds them, else read from their own
/// file, each by its path in the number of the latest open or close; nothing of
/// their folder is listed.
#[test]
fn photos_alone_s_thumbnails_come_by_path_from_the_cache_or_their_own_file() {
    let x = scratch("alone-thumbnails").with_file_name("x.ARW");
    let folder = x.parent().unwrap().to_owned();
    let y = folder.join("y.ARW");
    for raw in [&x, &y] {
        std::fs::write(raw, format!("no raw: {}", raw.display())).unwrap();
    }
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, &folder);
    // X's embedded picture is in the cache at its file's version; y's is read.
    let state = library::raw_state(&x).expect("x's state");
    let fingerprints = library::Fingerprints::default();
    let x_now = library::Identity::read(&x, state, &fingerprints).expect("x's identity");
    let key = library::thumbnail_key(&x_now, 256);
    let picture = library::Thumbnail {
        width: 4,
        height: 3,
        pixels: vec![200; 48].into(),
    };
    let jpeg = thumbnail::encode(&picture).expect("a JPEG");
    cache
        .write(THUMBNAILS, &key.slot, &key.version, &jpeg)
        .unwrap();

    assert!(driven.run([alone(&[&x, &y])]).is_empty());
    let told = alone_told(&mut driven, 2);
    let of = |path: &PathBuf| {
        (told.iter()).find_map(|event| match event {
            LibraryEvent::PhotoThumbnail {
                open: 0,
                path: at,
                size: 256,
                image,
            } if at == path => Some(image.clone()),
            _ => None,
        })
    };
    let cached = of(&x).expect("x's").expect("x's picture");
    assert_eq!((cached.width, cached.height), (4, 3));
    assert_eq!(of(&y), Some(None));
    // Nothing listed, opened or walked: only the two thumbnails.
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        cache
            .version(THUMBNAILS, &slot_of(&y, 256))
            .unwrap()
            .is_none()
    );

    // After a close, they name it.
    let closed = driven.run([Command::Library(LibraryCommand::Close)]);
    let [Event::Library(LibraryEvent::Closed { open: close })] = closed[..] else {
        panic!("not closed: {closed:?}");
    };
    driven.run([alone(&[&y])]);
    let told = alone_told(&mut driven, 1);
    assert!(
        matches!(&told[..], [LibraryEvent::PhotoThumbnail { open, path, .. }] if *open == close && *path == y),
        "{told:?}"
    );
    finish(&mut driven);
    drop(driven);
    remove(&x);
}

/// A cloud file not on the disk, as the library's test hook marks it, is never read
/// in the background (decision 53): its thumbnail is none though the cache holds
/// one for its fingerprint, nothing of it is read, its fingerprint, embedded picture
/// or EXIF, nothing is written, and its capture time is none; the raw beside it on
/// the disk is read as before.
#[test]
fn a_file_not_on_the_disk_gets_no_thumbnail_and_nothing_is_read() {
    use apertrust_library::testing;
    let cloud = scratch("not-on-the-disk").with_file_name("cloud.ARW");
    let folder = cloud.parent().unwrap().to_owned();
    let local = folder.join("local.ARW");
    for raw in [&cloud, &local] {
        std::fs::write(raw, format!("no raw: {}", raw.display())).unwrap();
    }
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, &folder);
    // The cloud file's embedded picture in the cache from when it was on the disk.
    let state = library::raw_state(&cloud).expect("its state");
    let fingerprints = library::Fingerprints::default();
    let identity = library::Identity::read(&cloud, state, &fingerprints).unwrap();
    let key = library::thumbnail_key(&identity, 256);
    let picture = library::Thumbnail {
        width: 4,
        height: 3,
        pixels: vec![200; 48].into(),
    };
    let jpeg = thumbnail::encode(&picture).expect("a JPEG");
    (cache.write(THUMBNAILS, &key.slot, &key.version, &jpeg)).unwrap();
    assert_eq!(testing::reads(&cloud), 1, "its fingerprint, then");
    testing::evict(&cloud);

    let open = Command::Library(LibraryCommand::Open(library::Source::Folder(
        folder.clone(),
    )));
    let ask = Command::Library(LibraryCommand::Thumbnails {
        photos: vec!["cloud.ARW".to_owned(), "local.ARW".to_owned()],
        size: 256,
    });
    driven.run([open, ask]);
    let deadline = Instant::now() + TEST_WAIT;
    let mut told = Vec::new();
    let (mut images, mut times) = (Vec::new(), None);
    while images.len() < 2 || times.is_none() {
        assert!(Instant::now() < deadline, "{told:?}");
        std::thread::sleep(Duration::from_millis(5));
        for event in driven.saved.events() {
            match event {
                Event::Library(LibraryEvent::Thumbnail { photo, image, .. }) => {
                    images.push((photo, image));
                }
                Event::Library(LibraryEvent::Taken { times: taken, .. }) => {
                    times = Some(taken);
                }
                event => told.push(event),
            }
        }
    }
    finish(&mut driven);
    images.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        images,
        [
            ("cloud.ARW".to_owned(), None),
            ("local.ARW".to_owned(), None)
        ]
    );
    assert_eq!(times, Some(vec![None, None]), "cloud.ARW, local.ARW");
    assert_eq!(
        testing::reads(&cloud),
        1,
        "nothing read of the cloud file since"
    );
    // The local raw's fingerprint, embedded picture and EXIF.
    assert_eq!(testing::reads(&local), 3);
    // Nothing written: the cloud file's entry as it was, and no other.
    assert_eq!(
        cache.version(THUMBNAILS, &key.slot).unwrap(),
        Some(key.version)
    );
    let walked = cache.walk(&|| false).unwrap().unwrap();
    assert_eq!(walked.of(THUMBNAILS).entries, 1);
    testing::restore(&cloud);
    drop(driven);
    remove(&cloud);
}

/// The live photo opened alone, its thumbnail asked for by its path, gets its
/// render by that path once its saved edit settles, as a folder's photo does by
/// name.
#[test]
fn the_live_photo_alone_s_render_comes_by_its_path() {
    let (mut driven, cache, path) = cached("rendered-alone");
    driven.run([alone(&[&path])]);
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let hash = library_hash(&sidecar::path_for(&path));
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    let events = written(&mut driven, &cache, &path, &hash);
    let rendered = |event: &Event| {
        matches!(
            event,
            Event::Library(LibraryEvent::PhotoThumbnail {
                open: 0,
                path: at,
                size: 256,
                image: Some(_),
            }) if *at == path
        )
    };
    assert!(events.iter().any(rendered), "{events:?}");
    let by_name = |e: &Event| matches!(e, Event::Library(LibraryEvent::Thumbnail { .. }));
    assert!(!events.iter().any(by_name), "{events:?}");
    finish(&mut driven);
    drop(driven);
    remove(&path);
}

/// The same saved edit is not rendered again in a later session: its render in the
/// cache is found by its version, with no job.
#[test]
fn a_render_in_the_cache_is_not_made_again_by_the_next_session() {
    let (mut driven, cache, path) = cached("rendered-next-session");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    written(
        &mut driven,
        &cache,
        &path,
        &library_hash(&sidecar::path_for(&path)),
    );
    finish(&mut driven);
    drop(driven);
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.open(&path);
    driven.engine.thumbnail_tick(true);
    assert_eq!(driven.engine.jobs.control.pending(), 0);
    assert_eq!(driven.engine.thumbnail_wait(), None);
    drop((driven, cache));
    remove(&path);
}

/// Automatic mode set in the batch that closes the photo, which reports no values,
/// is counted for its thumbnail before the photo leaves, and rendered (decision 87).
#[test]
fn leaving_in_automatic_mode_counts_the_histogram_and_renders_the_thumbnail() {
    use apertrust_tools::processing::exposure::Exposure;
    let (mut driven, cache, path) = cached_with("rendered-automatic", &[&Exposure]);
    driven.run([
        Command::SetControl {
            tool: "exposure".to_owned(),
            control: "mode".to_owned(),
            value: ControlValue::Choice(1),
            done: true,
        },
        Command::Close,
    ]);
    driven.engine.writer.flush(None);
    assert!(driven.engine.open.is_none());
    let hash = library_hash(&sidecar::path_for(&path));
    written(&mut driven, &cache, &path, &hash);
    finish(&mut driven);
    drop(driven);
    remove(&path);
}

/// A frame published in a turn before its thumbnail's tick counts the raw's
/// histogram, after a failed count, is no proof of it: the turn publishes the frame
/// again with the computed exposure (decision 87).
#[test]
fn a_frame_before_the_tick_counts_is_rendered_again_in_the_same_turn() {
    use apertrust_tools::processing::exposure::Exposure;
    let (mut driven, _cache, path) = cached_with("rendered-stale", &[&Exposure]);
    driven.engine.seams.fail_histogram = true;
    let events = driven.run([Command::SetControl {
        tool: "exposure".to_owned(),
        control: "mode".to_owned(),
        value: ControlValue::Choice(1),
        done: true,
    }]);
    assert!(matches!(failures(&events)[..], [SessionError::Compute(_)]));
    assert!(
        driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .image
            .raw_histogram
            .is_none()
    );
    driven.engine.writer.flush(None);
    settled(&mut driven, &path);
    driven.engine.seams.fail_histogram = false;
    // A resize renders a frame and reports no values, so nothing counts before the
    // tick, which counts for the thumbnail.
    let resize = (
        Instant::now(),
        Command::Resize {
            width: 30,
            height: 20,
        },
    );
    let events = driven.engine.turn(vec![resize], None, &mut || false);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .image
            .raw_histogram
            .is_some()
    );
    let frames = events
        .iter()
        .filter(|e| matches!(e, Event::Frame(_)))
        .count();
    assert_eq!(frames, 2, "{events:?}");
    let computed = values(&events).tools[0].computed[0].value;
    assert!(computed.is_some(), "{events:?}");
    assert!(!driven.engine.stale());
    finish(&mut driven);
    drop(driven);
    remove(&path);
}

#[test]
fn leaving_saves_the_last_gesture_and_renders_without_a_second_decode() {
    let (mut driven, cache, path) = cached("rendered-leave");
    driven.run([set("brightness", ControlValue::Number(1.1), false)]);
    driven.run([Command::Close]);
    driven.engine.writer.flush(None);
    assert!(driven.engine.open.is_none());
    let hash = library_hash(&sidecar::path_for(&path));
    written(&mut driven, &cache, &path, &hash);
    assert_eq!(driven.engine.seams.uploaded.len(), 1);
    // The writer keeps no saved hash of a photo no longer open.
    finish(&mut driven);
    assert!(driven.engine.writer.lock().saved.is_empty());
    drop(driven);
    remove(&path);
}

/// A photo whose edit settled and rendered, closed and opened again, shows that
/// render first, from the slot of 1024.
#[test]
fn a_reopened_photo_shows_its_render_first() {
    let (mut driven, cache, path) = cached_with("rendered-reopen", &[&Sample, &HazeRemoval]);
    let large = large_with_haze(&mut driven, &path);
    settled(&mut driven, &large);
    driven.engine.thumbnail_tick(false);
    written(
        &mut driven,
        &cache,
        &large,
        &library_hash(&sidecar::path_for(&large)),
    );
    finish(&mut driven);
    driven.run([Command::Close]);
    driven.saved.events();
    driven.run([Command::Open(large.clone())]);
    driven.settle();
    let previews: Vec<OpenPreview> = (driven.saved.events().into_iter())
        .filter_map(|event| match event {
            Event::OpenPreview(preview) => Some(preview),
            _ => None,
        })
        .collect();
    let [preview] = previews.as_slice() else {
        panic!("one picture: {previews:?}");
    };
    assert_eq!(preview.source, PreviewSource::Rendered);
    let picture = preview.picture.as_ref().unwrap();
    assert_eq!(picture.width.max(picture.height), 1024);
    drop(driven);
    remove(&path);
}

/// Under never, a photo with no edit whose raw holds an embedded picture is rendered
/// once opened, as its defaults, and explicit default parameters render as no edit
/// does: its render stands, made already, with no second still. On either Default tone
/// mapper, the defaults Dynamic range's on its method (decision 142).
#[test]
fn explicit_defaults_keep_the_render_of_the_defaults() {
    for method in [Method::Agx, Method::Sigmoid] {
        explicit_defaults_on(method);
    }
}

fn explicit_defaults_on(method: Method) {
    let view = ViewOptions {
        tone_mapper: method,
        ..ViewOptions::default()
    };
    let driven = Driven::with(&[&Sample, &DynamicRange], view);
    let name = format!("rendered-defaults-{method:?}");
    let (mut driven, cache, path) = cached_embedded_in(&name, driven);
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    driven.run([
        Command::Set {
            operation: "colorout".into(),
            param: "intent".into(),
            value: Value::Choice(0),
            instance: 0,
        },
        Command::RetrySave,
    ]);
    driven.engine.writer.flush(None);
    shown(&mut driven);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    drop(driven);
    remove(&path);
}

/// The camera's picture of a raw replaced since the open, written in place of a
/// refused still of the photo with no edit, is another raw's: never kept under the
/// open raw's slots, which keep it while the raw is unchanged.
#[test]
fn an_embedded_picture_of_a_raw_replaced_since_the_open_is_not_kept() {
    for replaced in [false, true] {
        let name = format!("rendered-replaced-{replaced}");
        let (mut driven, cache, path) = cached_embedded(&name);
        let opened = library::THUMBNAIL_SIZES.map(|size| slot_of(&path, size));
        if replaced {
            std::fs::write(&path, b"another synthetic raw").unwrap();
        }
        driven.engine.limits.budget = 1;
        shown(&mut driven);
        finish(&mut driven);
        for slot in &opened {
            let version = cache.version(THUMBNAILS, slot).unwrap();
            let embedded = version.is_some_and(|v| v.starts_with(library::EMBEDDED));
            assert_eq!(embedded, !replaced, "replaced {replaced}");
        }
        drop(driven);
        remove(&path);
    }
}

/// The still made from the tick's own plan equals the live frame at its size, byte
/// for byte before the JPEG, reading the live pipe's cached image and, with haze
/// removal, its whole-image result in place, while a live frame of another size
/// renders between its turns; and with its downscale in bands, each starting at
/// its own row.
#[test]
fn the_still_equals_the_live_frame_at_the_same_size_before_jpeg() {
    for (haze, banded) in [(false, false), (true, false), (false, true)] {
        let band = banded.then_some(96 << 10);
        pipeline::TEST_BAND_BYTES.set(band);
        let mut driven = Driven::new(&[&Sample, &HazeRemoval]);
        let path = scratch(if haze {
            "rendered-equality-haze"
        } else {
            "rendered-equality"
        });
        let path = path.with_file_name("wide.ARW");
        driven.run([
            Command::Open(path.clone()),
            Command::Resize {
                width: 512,
                height: 512,
            },
        ]);
        driven.settle();
        driven.run([set("brightness", ControlValue::Number(0.7), true)]);
        if haze {
            driven.run([self::haze(0.3, true)]);
        }
        let events = driven.run([Command::Resize {
            width: 1024,
            height: 1024,
        }]);
        let expected = frame(&driven.gpu, &events);
        driven.run([Command::Resize {
            width: if haze { 512 } else { 2400 },
            height: if haze { 512 } else { 1600 },
        }]);
        let open = driven.engine.open.as_ref().unwrap();
        let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
            panic!("a still's plan");
        };
        let budget = driven.engine.limits.budget;
        let pipeline = driven
            .engine
            .open
            .as_mut()
            .unwrap()
            .viewport
            .pipeline
            .as_mut()
            .unwrap();
        let (mut still, sources) =
            pollster::block_on(pipeline.still(&driven.gpu, *plan, budget)).unwrap();
        if haze {
            assert!(
                still.reused_results > 0,
                "the equality case must reuse the full-resolution result"
            );
        }
        if banded {
            assert!(still.bands > 4, "a downscale in bands: {}", still.bands);
        } else {
            assert_eq!(still.bands, 1);
        }
        let deadline = Instant::now() + TEST_WAIT;
        let mut turns = 0;
        let pixels = loop {
            match still.step(&driven.gpu).unwrap() {
                Step::Done((_, pixels)) => break pixels,
                Step::Again => {
                    driven.gpu.wait().unwrap();
                }
                Step::Wait(_) => unreachable!("a still that yields to nothing"),
            }
            // A live frame of another size, between the still's turns, writes
            // nothing it reads.
            if turns == 1 {
                driven.run([Command::Resize {
                    width: 700,
                    height: 700,
                }]);
                let open = driven.engine.open.as_ref().unwrap();
                let live = open.viewport.pipeline.as_ref();
                assert!(!live.unwrap().writes(&sources));
            }
            turns += 1;
            assert!(Instant::now() < deadline);
        };
        pipeline::TEST_BAND_BYTES.set(None);
        assert_eq!(
            bytemuck::cast_slice::<[f32; 4], u8>(&pixels),
            &expected,
            "haze={haze}, banded={banded}"
        );
        drop(driven);
        remove(&path);
    }
}

#[test]
fn quitting_saves_the_edit_without_starting_a_thumbnail() {
    let (mut driven, cache, path) = cached("rendered-quit");
    driven.run([set("brightness", ControlValue::Number(0.9), false)]);
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    assert!(sidecar::path_for(&path).is_file());
    assert_eq!(slots(&cache, &path), [None, None, None, None]);
    remove(&path);
}

/// A render under way as the session ends is cancelled, never waited for to its end.
#[test]
fn quitting_cancels_a_render_under_way() {
    let (mut driven, cache, path) = cached_with("rendered-quit-running", &[&Sample, &HazeRemoval]);
    let large = large_with_haze(&mut driven, &path);
    settled(&mut driven, &large);
    driven.engine.thumbnail_tick(false);
    let job = driven
        .engine
        .thumbnails
        .rendered
        .job(&large)
        .expect("a render");
    // Under way.
    let deadline = Instant::now() + TEST_WAIT;
    while driven.engine.jobs.control.state(job) != Some(State::Running) {
        step(&mut driven);
        assert!(Instant::now() < deadline);
    }
    let Driven { engine, inbox, .. } = driven;
    let quitting = Instant::now();
    engine.finish(inbox);
    assert!(
        quitting.elapsed() < Duration::from_secs(5),
        "{:?}",
        quitting.elapsed()
    );
    assert_eq!(slots(&cache, &large), [None, None, None, None]);
    remove(&path);
}

#[test]
fn a_cancel_keeps_an_older_builds_exact_sidecar_hash() {
    let (mut driven, cache, path) = cached("rendered-held-bytes");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let sidecar = sidecar::path_for(&path);
    let xml = std::fs::read_to_string(&sidecar)
        .unwrap()
        .replace(BUILD, "0.1.0");
    std::fs::write(&sidecar, &xml).unwrap();
    driven.run([Command::Open(path.clone())]);
    driven.settle();
    driven.run([set("brightness", ControlValue::Number(1.3), false)]);
    driven.run([Command::CancelGesture {
        tool: "sample".into(),
    }]);
    driven.engine.writer.flush(None);
    assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml);
    driven.engine.thumbnail_tick(true);
    written(
        &mut driven,
        &cache,
        &path,
        &library::edit_hash(xml.as_bytes()),
    );
    drop(driven);
    remove(&path);
}

/// A held save writes nothing: the render of a sidecar read with no virtual copy, a
/// gesture cancelled on it, is keyed by no copy, as the file on the disk is, and a
/// grid read finds it.
#[test]
fn a_held_save_keys_its_render_by_the_copy_on_the_disk() {
    let (mut driven, cache, path) = cached("rendered-held-no-copy");
    let sidecar = sidecar::path_for(&path);
    let mut file = sidecar::Edits::new(BUILD);
    file.photo = Some("synthetic.ARW".to_owned());
    let xml = file.to_xml();
    std::fs::write(&sidecar, &xml).unwrap();
    driven.run([Command::Open(path.clone())]);
    driven.settle();
    driven.run([set("brightness", ControlValue::Number(1.3), false)]);
    driven.run([Command::CancelGesture {
        tool: "sample".into(),
    }]);
    driven.engine.writer.flush(None);
    assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml, "held");
    assert_eq!(library::thumbnail_copy(&path), None);
    // At the defaults and never edited, it is rendered once shown past its dwell.
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    drop(driven);
    remove(&path);
}

/// A still that cannot be made, its buffers past the budget or a binding past the
/// GPU's, is refused once: no job, nothing to wait for, until the edit changes.
#[test]
fn a_refused_thumbnail_is_not_tried_again_for_the_same_edit() {
    for name in ["budget", "binding"] {
        let (mut driven, cache, path) = cached(&format!("rendered-refused-{name}"));
        driven.run([set("brightness", ControlValue::Number(0.8), true)]);
        driven.engine.writer.flush(None);
        settled(&mut driven, &path);
        match name {
            "budget" => driven.engine.limits.budget = 1,
            _ => driven.engine.limits.binding = 1,
        }
        driven.engine.thumbnail_tick(false);
        assert_eq!(driven.engine.jobs.control.pending(), 0, "{name}");
        assert_eq!(driven.engine.thumbnail_wait(), None, "{name}");
        driven.engine.thumbnail_tick(true);
        assert_eq!(driven.engine.jobs.control.pending(), 0, "{name}");
        assert_eq!(slots(&cache, &path), [None, None, None, None]);
        drop(driven);
        remove(&path);
    }
}

/// A still past what the GPU's measured ceiling leaves beside the live pipeline, which
/// gives memory back as the detail goes or the photo leaves, is tried again, never
/// marked done: it waits for its retry, and as the photo leaves, with room again, it is
/// made and written.
#[test]
fn a_still_past_the_ceiling_is_tried_again() {
    let (mut driven, cache, path) = cached("rendered-past-ceiling");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let hash = library_hash(&sidecar::path_for(&path));
    settled(&mut driven, &path);
    let open = driven.engine.open.as_ref().unwrap();
    let live = open.viewport.pipeline.as_ref().unwrap().bytes();
    driven.engine.view.ceiling = Some(live);
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.jobs.control.pending(), 0);
    assert!(
        driven
            .engine
            .thumbnail_wait()
            .is_some_and(|wait| wait > Duration::ZERO),
        "waits for its retry"
    );
    driven.engine.view.ceiling = None;
    driven.engine.thumbnail_tick(true);
    written(&mut driven, &cache, &path, &hash);
    drop(driven);
    remove(&path);
}

/// No idle wake while the thumbnail waits for something else: a failed write, and
/// a write under way, which wakes the engine as it ends.
#[test]
fn a_thumbnail_waits_for_the_writer_without_waking() {
    let (mut driven, _cache, path) = cached("rendered-save-retry");
    let sidecar = sidecar::path_for(&path);
    std::fs::create_dir(&sidecar).unwrap();
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    assert!(driven.engine.writer.failed(&sidecar));
    assert_eq!(driven.engine.thumbnail_wait(), None);
    std::fs::remove_dir(&sidecar).unwrap();
    let (wake, woken) = mpsc::channel();
    driven.engine.writer.on_saved(Arc::new(move || {
        let _ = wake.send(());
    }));
    // Held, so the retried write is still under way as the engine asks, however long
    // the engine thread takes.
    let permit = driven.engine.writer.hold();
    driven.run([Command::RetrySave]);
    assert!(driven.engine.writer.lock().pending.contains_key(&sidecar));
    assert_eq!(driven.engine.thumbnail_wait(), None);
    drop(permit);
    driven.engine.writer.flush(None);
    // The writer calls back after releasing its lock, which `flush` may see first.
    woken
        .recv_timeout(Duration::from_secs(5))
        .expect("the writer wakes the engine as it saves");
    assert!(
        driven
            .engine
            .thumbnail_wait()
            .is_some_and(|wait| wait <= THUMBNAIL_SETTLE)
    );
    drop(driven);
    remove(&path);
}

/// A folder opened while the photo stays open saves nothing of a gesture under way
/// and makes no thumbnail: only leaving the photo does.
#[test]
fn a_folder_change_keeping_the_photo_neither_saves_nor_renders() {
    let (mut driven, _cache, path) = cached("rendered-folder");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    driven.run([set("brightness", ControlValue::Number(1.2), false)]);
    let before = std::fs::read(sidecar::path_for(&path)).unwrap();
    let folder = path.parent().unwrap().to_owned();
    driven.run([Command::Library(LibraryCommand::Open(
        library::Source::Folder(folder),
    ))]);
    driven.engine.writer.flush(None);
    assert!(driven.engine.open.as_ref().unwrap().sidecar.unsaved);
    assert_eq!(std::fs::read(sidecar::path_for(&path)).unwrap(), before);
    assert!(driven.engine.thumbnails.rendered.job(&path).is_none());
    drop(driven);
    remove(&path);
}

#[test]
fn departure_retains_a_kernel_first_used_by_its_thumbnail() {
    let (mut driven, cache, path) = cached_with("rendered-first-kernel", &[&Sample, &HazeRemoval]);
    let before = driven
        .engine
        .open
        .as_ref()
        .unwrap()
        .viewport
        .pipeline
        .as_ref()
        .unwrap()
        .kernels();
    driven.run([haze(0.3, false), Command::Close]);
    assert!(
        driven.engine.kernels.len() > before,
        "the departure's first-use kernel stays in the session cache"
    );
    driven.engine.writer.flush(None);
    written(
        &mut driven,
        &cache,
        &path,
        &library_hash(&sidecar::path_for(&path)),
    );
    drop(driven);
    remove(&path);
}

/// A still reading the live pipe in place goes on through a live frame of another
/// size, is cancelled before a frame that writes what it reads, is tried again once
/// the edit settles, and outlives its photo's departure.
#[test]
fn a_still_reading_the_live_pipe_stops_only_for_a_frame_that_writes_it() {
    let (mut driven, cache, path) =
        cached_with("rendered-source-lifetime", &[&Sample, &HazeRemoval]);
    let large = large_with_haze(&mut driven, &path);
    settled(&mut driven, &large);
    driven.engine.thumbnail_tick(false);
    let job = driven
        .engine
        .thumbnails
        .rendered
        .job(&large)
        .expect("a render");
    // Under way, reading the live raw stage.
    let deadline = Instant::now() + TEST_WAIT;
    while driven.engine.jobs.control.state(job) != Some(State::Running) {
        step(&mut driven);
        assert!(Instant::now() < deadline);
    }
    driven.gpu.wait().unwrap();
    driven.run([Command::Resize {
        width: 600,
        height: 600,
    }]);
    assert_eq!(
        driven.engine.jobs.control.state(job),
        Some(State::Running),
        "a resize writes nothing a still reads"
    );
    // A change to the raw stage writes its cache point: the still stops first.
    driven.run([
        // Camera reference: As shot applies the photo's own coefficients whatever the
        // stored ones, so a coefficient alone would change nothing.
        Command::Set {
            operation: "temperature".into(),
            param: "preset".into(),
            value: Value::Choice(apertrust_operations::temperature::D65),
            instance: 0,
        },
        set("brightness", ControlValue::Number(0.7), false),
    ]);
    assert!(
        matches!(
            driven.engine.jobs.control.state(job),
            None | Some(State::Cancelled)
        ),
        "cancelled jobs may already have left the control"
    );
    finish(&mut driven);
    assert_eq!(
        slots(&cache, &large),
        [None, None, None, None],
        "a still of mixed sources is never kept"
    );
    driven.run([set("brightness", ControlValue::Number(0.7), true)]);
    driven.engine.writer.flush(None);
    let hash = library_hash(&sidecar::path_for(&large));
    driven.engine.thumbnail_tick(true);
    let job = driven
        .engine
        .thumbnails
        .rendered
        .job(&large)
        .expect("a new render");
    let other = path.with_file_name("after.ARW");
    driven.run([Command::Open(other)]);
    assert!(
        driven.engine.thumbnails.rendered.hurried(&large),
        "a departed photo's still reads its buffers at once"
    );
    driven.settle();
    assert_ne!(
        driven.engine.jobs.control.state(job),
        Some(State::Cancelled),
        "another photo has its own buffers"
    );
    written(&mut driven, &cache, &large, &hash);
    drop(driven);
    remove(&path);
}

/// A still whose photo has left submits all it reads of the live pipe in its next
/// turn, its downscale's bands together, so the old buffers go when the GPU is done.
#[test]
fn a_departed_photo_s_still_reads_the_live_pipe_in_one_turn() {
    let (mut driven, _cache, path) = cached_with("rendered-hurry", &[&Sample, &HazeRemoval]);
    let large = large_with_haze(&mut driven, &path);
    pipeline::TEST_BAND_BYTES.set(Some(4 << 20));
    let open = driven.engine.open.as_ref().unwrap();
    let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
        panic!("a still's plan");
    };
    let budget = driven.engine.limits.budget;
    let pipeline = driven
        .engine
        .open
        .as_mut()
        .unwrap()
        .viewport
        .pipeline
        .as_mut()
        .unwrap();
    let (mut still, sources) =
        pollster::block_on(pipeline.still(&driven.gpu, *plan, budget)).unwrap();
    pipeline::TEST_BAND_BYTES.set(None);
    assert!(still.bands > 4, "{}", still.bands);
    assert!(!sources.released());
    sources.hurry();
    assert_eq!(still.step(&driven.gpu).unwrap(), Step::Again);
    assert!(sources.released(), "everything read in one turn");
    let deadline = Instant::now() + TEST_WAIT;
    while matches!(still.step(&driven.gpu).unwrap(), Step::Again) {
        driven.gpu.wait().unwrap();
        assert!(Instant::now() < deadline);
    }
    drop(driven);
    remove(&large);
}

/// A job that ends, its still run through or never run, as a cancelled one, is
/// forgotten: no later frame waits on what it read.
#[test]
fn an_ended_job_is_forgotten() {
    let (mut driven, _cache, path) = cached("rendered-forgotten");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    let job = driven
        .engine
        .thumbnails
        .rendered
        .job(&path)
        .expect("a render");
    driven.engine.jobs.control.cancel(job);
    finish(&mut driven);
    driven.engine.thumbnail_tick(false);
    assert_ne!(driven.engine.thumbnails.rendered.job(&path), Some(job));
    drop(driven);
    remove(&path);
}

/// A change to the live photo during a still postpones the still's next turn until
/// the photo has stood still for `EDITING_QUIET` after it.
#[test]
fn a_change_postpones_the_still_s_next_turn() {
    let (mut driven, _cache, path) = cached("rendered-yield");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    let open = driven.engine.open.as_ref().unwrap();
    let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
        panic!("a still's plan");
    };
    let budget = driven.engine.limits.budget;
    let pipeline = driven
        .engine
        .open
        .as_mut()
        .unwrap()
        .viewport
        .pipeline
        .as_mut()
        .unwrap();
    let (mut still, _) = pollster::block_on(pipeline.still(&driven.gpu, *plan, budget)).unwrap();
    still.yield_to(Arc::clone(&driven.engine.thumbnails.last_change));
    let changed = Instant::now();
    driven.run([set("brightness", ControlValue::Number(0.9), false)]);
    let left = still.left();
    assert!(left > 0);
    while changed.elapsed() < pipeline::EDITING_QUIET - Duration::from_millis(20) {
        let Step::Wait(until) = still.step(&driven.gpu).unwrap() else {
            panic!("a wait within the quiet");
        };
        assert!(until >= changed + pipeline::EDITING_QUIET);
        assert!(until <= Instant::now() + pipeline::EDITING_QUIET);
        assert_eq!(still.left(), left, "no turn within the quiet");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(pipeline::EDITING_QUIET);
    still.step(&driven.gpu).unwrap();
    assert_eq!(still.left(), left - 1, "a turn once the photo stood still");
    drop(driven);
    remove(&path);
}

/// A still yielding to a change leaves the engine thread nothing to poll: its task
/// sleeps out of the turns until the quiet ends, and the thread's wait is that long.
#[test]
fn a_yielding_still_leaves_nothing_to_poll() {
    let (mut driven, _cache, path) = cached("rendered-no-poll");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    let job = driven
        .engine
        .thumbnails
        .rendered
        .job(&path)
        .expect("a render");
    // Its task handed to the engine thread.
    let deadline = Instant::now() + TEST_WAIT;
    while !driven.engine.jobs.background.waiting() {
        for item in driven.inbox.try_iter() {
            if let Inbox::Task(waiting) = item {
                driven.engine.jobs.background.add(waiting);
            }
        }
        assert!(Instant::now() < deadline);
    }
    let edited = Instant::now();
    driven.run([set("brightness", ControlValue::Number(0.9), false)]);
    driven.gpu.wait().unwrap();
    // The edit's frame marks its change before it renders, which a slow runner may
    // finish past the quiet: the change moved to now, so the step falls within it.
    let last_change = &driven.engine.thumbnails.last_change;
    let marked = *last_change.lock().unwrap();
    assert!(marked.is_some_and(|at| at >= edited), "the edit's change");
    let changed = Instant::now();
    *last_change.lock().unwrap() = Some(changed);
    driven.engine.jobs.step(&driven.gpu);
    let background = &driven.engine.jobs.background;
    assert!(!background.waiting(), "nothing to poll while it waits");
    let wakes = background.wakes_at().expect("a wake");
    assert!(wakes >= changed + pipeline::EDITING_QUIET);
    assert!(wakes <= Instant::now() + pipeline::EDITING_QUIET);
    // Stepped again before then, it stays asleep.
    driven.engine.jobs.step(&driven.gpu);
    if Instant::now() < wakes {
        assert!(!driven.engine.jobs.background.waiting());
    }
    std::thread::sleep(wakes.saturating_duration_since(Instant::now()));
    driven.engine.jobs.step(&driven.gpu);
    assert!(
        driven.engine.jobs.background.waiting(),
        "a turn once it wakes"
    );
    assert_eq!(driven.engine.jobs.control.state(job), Some(State::Running));
    drop(driven);
    remove(&path);
}

/// A still asleep, yielding to editing, wakes as its photo leaves: the next step
/// submits its reads of the old pipe, with no wait for the quiet's end.
#[test]
fn a_departing_still_asleep_wakes_to_hurry() {
    let (mut driven, _cache, path) = cached("rendered-asleep-hurry");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    let deadline = Instant::now() + TEST_WAIT;
    while !driven.engine.jobs.background.waiting() {
        for item in driven.inbox.try_iter() {
            if let Inbox::Task(waiting) = item {
                driven.engine.jobs.background.add(waiting);
            }
        }
        assert!(Instant::now() < deadline);
    }
    // A frame just now, with the saved edit unchanged.
    *driven.engine.thumbnails.last_change.lock().unwrap() = Some(Instant::now());
    driven.engine.jobs.step(&driven.gpu);
    assert!(driven.engine.jobs.background.wakes_at().is_some(), "asleep");
    let thumbnails = &driven.engine.thumbnails.rendered;
    assert!(!thumbnails.released(&path), "it reads the live pipe");
    driven.run([Command::Close]);
    let background = &driven.engine.jobs.background;
    assert!(background.waiting(), "woken as its photo leaves");
    assert_eq!(background.wakes_at(), None);
    driven.engine.jobs.step(&driven.gpu);
    let thumbnails = &driven.engine.thumbnails.rendered;
    assert!(thumbnails.released(&path), "its reads submitted at once");
    drop(driven);
    remove(&path);
}

fn raw_thumbnails(driven: &mut Driven, raw: library::RawThumbnails) {
    driven.run([Command::Library(LibraryCommand::RawThumbnails(raw))]);
}

fn previews(driven: &mut Driven) -> Vec<OpenPreview> {
    (driven.saved.events().into_iter())
        .filter_map(|event| match event {
            Event::OpenPreview(preview) => Some(preview),
            _ => None,
        })
        .collect()
}

/// A photo never edited is rendered once shown past its settle, whatever the setting,
/// its version the defaults' own, made from the live photo: under never with no
/// embedded picture and with one; under always, made already, no second render, nor
/// back under never.
#[test]
fn an_unedited_photo_is_rendered_whatever_the_setting() {
    // No embedded picture: rendered under never.
    let (mut driven, cache, path) = cached("rendered-unedited");
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert!(!sidecar::path_for(&path).exists(), "no sidecar is written");
    drop(driven);
    remove(&path);
    // An embedded picture: rendered under never too.
    let (mut driven, cache, path) = cached_embedded("rendered-unedited-embedded");
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    // Made already: no second render under always, nor back under never.
    for raw in [
        library::RawThumbnails::Always,
        library::RawThumbnails::Never,
    ] {
        raw_thumbnails(&mut driven, raw);
        shown(&mut driven);
        assert_eq!(driven.engine.jobs.control.pending(), 0, "{raw:?}");
    }
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    drop(driven);
    remove(&path);
}

/// The photo at `path` in a session of its own on the cache beside it, under `raw`,
/// opened with the panel's size unknown and closed, its jobs done: how many stills
/// it prepared, and its first picture's source.
fn next_session(path: &Path, raw: library::RawThumbnails) -> (usize, PreviewSource) {
    let mut driven = Driven::new(&[&Sample]);
    with_cache(&mut driven, path.parent().unwrap());
    raw_thumbnails(&mut driven, raw);
    driven.run([Command::Open(path.to_owned())]);
    driven.settle();
    let first = previews(&mut driven)
        .first()
        .expect("a first picture")
        .source;
    driven.run([Command::Close]);
    finish(&mut driven);
    (driven.engine.thumbnails.rendered.stills, first)
}

/// A photo with no edit prepares one still once shown past its settle, whatever the
/// setting and whether its raw holds an embedded picture, and none once its render is made, read
/// in the next session from what the render records of the raw, which is that
/// session's first picture.
#[test]
fn a_photo_with_no_edit_prepares_one_still_then_none() {
    use library::RawThumbnails::{Auto, Never, P720};
    for (raw, embedded) in [(Never, true), (Never, false), (Auto, true), (P720, true)] {
        let name = format!("still-{raw:?}-{embedded}");
        let (mut driven, cache, path) = if embedded {
            cached_embedded(&name)
        } else {
            cached(&name)
        };
        raw_thumbnails(&mut driven, raw);
        shown(&mut driven);
        written(&mut driven, &cache, &path, &library::UNALTERED);
        finish(&mut driven);
        assert_eq!(driven.engine.thumbnails.rendered.stills, 1, "{raw:?}");
        drop(driven);
        let next = next_session(&path, raw);
        assert_eq!(next, (0, PreviewSource::Rendered), "{raw:?}, {embedded}");
        remove(&path);
    }
}

/// A render of a photo with no edit records no facts where its raw is gone or was
/// replaced since the open: its version is the defaults' alone, so a later read
/// looks at the raw again.
#[test]
fn a_render_of_a_raw_gone_or_replaced_records_no_facts() {
    for replaced in [false, true] {
        let (mut driven, cache, path) = cached(&format!("rendered-gone-{replaced}"));
        // The open's slot, of the raw it read.
        let slot = slot_of(&path, 1024);
        if replaced {
            std::fs::write(&path, b"another synthetic raw").unwrap();
        } else {
            std::fs::remove_file(&path).unwrap();
        }
        shown(&mut driven);
        finish(&mut driven);
        let version = cache.version(THUMBNAILS, &slot).unwrap();
        let plain = library::rendered_version(&library::UNALTERED);
        assert_eq!(version.as_ref(), Some(&plain), "replaced {replaced}");
        let stamp = library::raw_stamp(&path).unwrap_or_default();
        assert_eq!(library::unaltered_facts(&plain, &stamp, "agx"), None);
        drop(driven);
        remove(&path);
    }
}

/// The render of a photo with no edit is its first picture only where darktable's
/// rule shows one at the panel's size: under never, the embedded picture, but for a
/// raw that holds none; under auto, the render here, as the 64 by 48 embedded
/// picture is smaller than the level of the panel's 40 by 40.
#[test]
fn an_opening_photo_with_no_edit_shows_its_render_as_the_setting_says() {
    use library::RawThumbnails::{Always, Auto, Never};
    for (raw, embedded, rendered) in [
        (Never, true, false),
        (Never, false, true),
        (Always, true, true),
        (Auto, true, true),
    ] {
        let name = format!("rendered-first-{raw:?}-{embedded}");
        let (mut driven, cache, path) = if embedded {
            cached_embedded(&name)
        } else {
            cached(&name)
        };
        let slot = slot_of(&path, 1024);
        let picture = library::Thumbnail {
            width: 84,
            height: 62,
            pixels: vec![128; 84 * 62 * 4].into(),
        };
        let jpeg = thumbnail::encode(&picture).unwrap();
        let version = library::rendered_version(&library::UNALTERED);
        cache.write(THUMBNAILS, &slot, &version, &jpeg).unwrap();
        raw_thumbnails(&mut driven, raw);
        driven.run([Command::Close]);
        previews(&mut driven);
        driven.run([Command::Open(path.clone())]);
        driven.settle();
        let previews = previews(&mut driven);
        let [preview] = previews.as_slice() else {
            panic!("one picture: {previews:?}");
        };
        let source = if rendered {
            PreviewSource::Rendered
        } else {
            PreviewSource::Embedded
        };
        assert_eq!(preview.source, source, "{raw:?}, embedded {embedded}");
        drop(driven);
        remove(&path);
    }
}

/// Ages the open photo, never edited in this session, past its settle: the moment it
/// opened, and its first live frame where it opened with no edit.
fn settled_unedited(driven: &mut Driven) {
    let open = driven.engine.open.as_mut().expect("an open photo");
    let at = open.thumbnail.saved_at.expect("opened");
    open.thumbnail.saved_at = Some(at - Duration::from_secs(2));
    open.thumbnail.shown_at = (open.thumbnail.shown_at).map(|at| at - Duration::from_secs(2));
}

/// The open photo, never edited, shown past its settle, then its thumbnail's tick.
fn shown(driven: &mut Driven) {
    settled_unedited(driven);
    driven.engine.thumbnail_tick(false);
}

/// The size of the picture the cache holds in the slot of `path` at `size`.
fn kept_size(cache: &Cache, path: &Path, size: u32) -> (u32, u32) {
    let slot = slot_of(path, size);
    let (_, jpeg) = cache.read_any(THUMBNAILS, &slot).unwrap().unwrap();
    let image = apertrust_raw::read_jpeg(&jpeg).unwrap();
    (image.width, image.height)
}

/// The picture of `path` at 256 a grid read sends, asked for by its path.
fn grid_read(driven: &mut Driven, path: &Path) -> Option<(u32, u32)> {
    driven.run([alone(&[&path.to_owned()])]);
    let told = alone_told(driven, 1);
    let image = (told.iter()).find_map(|event| match event {
        LibraryEvent::PhotoThumbnail {
            path: at, image, ..
        } if at == path => Some(image.clone()),
        _ => None,
    });
    let image = image.expect("the photo's thumbnail");
    image.map(|image| (image.width, image.height))
}

/// Whether every slot of `path` holds the camera's embedded picture.
fn all_embedded(cache: &Cache, path: &Path) -> bool {
    slots(cache, path).iter().all(|slot| {
        slot.as_ref()
            .is_some_and(|version| version.starts_with(library::EMBEDDED))
    })
}

/// Under never, a photo opened and looked at, never edited, gets Apertrust's render
/// at every size once it has been live a settle, made from the live photo, and a
/// grid read sends that render, not the 64 by 48 embedded picture.
#[test]
fn an_opened_photo_never_edited_gets_its_render() {
    use thumbnail::rendered::UNEDITED_SETTLE;
    let (mut driven, cache, path) = cached_embedded("opened-never-edited");
    // Live a moment ago: it waits for the settle.
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.thumbnails.rendered.job(&path), None);
    let wait = driven
        .engine
        .thumbnail_wait()
        .expect("a wake for the settle");
    assert!(wait <= UNEDITED_SETTLE, "{wait:?}");
    settled_unedited(&mut driven);
    driven.engine.thumbnail_tick(false);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    assert!(!sidecar::path_for(&path).exists(), "no sidecar is written");
    let rendered = kept_size(&cache, &path, 256);
    assert_ne!(rendered, (64, 48));
    assert_eq!(grid_read(&mut driven, &path), Some(rendered));
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    drop(driven);
    remove(&path);
}

/// A photo opened with an edit, nothing changed, its render not in the cache, is
/// rendered once live a settle: the render of its edit.
#[test]
fn an_opened_edited_photo_without_a_current_render_gets_one() {
    let path = scratch("opened-edited-no-render").with_file_name("embedded.ARW");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    drop(driven);
    let hash = library_hash(&sidecar::path_for(&path));
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.open(&path);
    assert_eq!(slots(&cache, &path), [None, None, None, None]);
    settled_unedited(&mut driven);
    driven.engine.thumbnail_tick(false);
    written(&mut driven, &cache, &path, &hash);
    finish(&mut driven);
    drop(driven);
    remove(&path);
}

/// Under never, an edit rendered, then `back` to the defaults: the render of the
/// defaults, made from the live photo, takes every slot, not the embedded picture.
fn back_to_the_defaults_keeps_their_render(name: &str, back: Command) {
    let (mut driven, cache, path) = cached_embedded(name);
    driven.run([set("brightness", ControlValue::Number(1.0), true)]);
    driven.engine.writer.flush(None);
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    let hash = library_hash(&sidecar::path_for(&path));
    written(&mut driven, &cache, &path, &hash);
    finish(&mut driven);
    let events = driven.run([back]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.engine.writer.flush(None);
    settled(&mut driven, &path);
    driven.engine.thumbnail_tick(false);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 2);
    assert_ne!(kept_size(&cache, &path, 256), (64, 48));
    drop(driven);
    remove(&path);
}

#[test]
fn a_reset_keeps_the_render_of_the_defaults() {
    back_to_the_defaults_keeps_their_render("reset-render", Command::Reset);
}

#[test]
fn discarding_history_keeps_the_render_of_the_defaults() {
    back_to_the_defaults_keeps_their_render("discard-render", Command::DiscardHistory);
}

#[test]
fn going_to_original_keeps_the_render_of_the_defaults() {
    back_to_the_defaults_keeps_their_render("original-render", Command::GoTo { step: None });
}

/// A photo never edited, left for another before its settle, starts no still and
/// writes nothing, so its slots keep what Raw thumbnails from shows.
#[test]
fn a_photo_never_edited_left_before_its_settle_keeps_what_the_rule_shows() {
    let (mut driven, cache, path) = cached_embedded("left-before-settle");
    let other = path.with_file_name("other.ARW");
    std::fs::write(&other, b"synthetic raw").unwrap();
    driven.run([Command::Open(other.clone())]);
    assert_eq!(driven.engine.thumbnails.rendered.job(&path), None);
    driven.settle();
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 0);
    assert_eq!(slots(&cache, &path), [None, None, None, None]);
    drop(driven);
    remove(&path);
}

/// A photo never edited waits `UNEDITED_SETTLE` after its first live frame, then gets
/// its render while shown; left with the still under way, the still is hurried and
/// finished.
#[test]
fn a_photo_never_edited_shown_past_its_settle_gets_its_render() {
    use thumbnail::rendered::UNEDITED_SETTLE;
    let (mut driven, cache, path) = cached_embedded("shown-past-settle");
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.thumbnails.rendered.job(&path), None);
    let wait = driven
        .engine
        .thumbnail_wait()
        .expect("a wake for the dwell");
    assert!(wait <= UNEDITED_SETTLE, "{wait:?}");
    shown(&mut driven);
    assert!(driven.engine.thumbnails.rendered.job(&path).is_some());
    let other = path.with_file_name("other.ARW");
    std::fs::write(&other, b"synthetic raw").unwrap();
    driven.run([Command::Open(other.clone())]);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    drop(driven);
    remove(&path);
}

/// A photo never edited opened before the viewport's size is known is live with no
/// frame drawn: no still is tried, nor a retry put off, until its first frame, after
/// a `Resize` 500 ms later; its render is then due `UNEDITED_SETTLE` after that frame.
#[test]
fn a_photo_never_edited_waits_for_its_first_frame_drawn() {
    use thumbnail::rendered::UNEDITED_SETTLE;
    let path = scratch("first-frame-drawn").with_file_name("embedded.ARW");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.run([Command::Open(path.clone())]);
    driven.settle();
    assert!(
        driven.engine.open.as_ref().unwrap().raw.input.is_some(),
        "live"
    );
    assert_eq!(driven.engine.thumbnail_wait(), None);
    std::thread::sleep(Duration::from_millis(500));
    settled_unedited(&mut driven);
    driven.engine.thumbnail_tick(false);
    assert_eq!(driven.engine.thumbnails.rendered.job(&path), None);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 0);
    let before = Instant::now();
    let events = driven.run([Command::Resize {
        width: 40,
        height: 40,
    }]);
    assert!(
        events.iter().any(|e| matches!(e, Event::Frame(_))),
        "{events:?}"
    );
    let wait = driven
        .engine
        .thumbnail_wait()
        .expect("a wake for the dwell");
    // The dwell runs from the first frame, drawn after `before`, not from the save half a
    // second earlier: its deadline lies at least the settle after `before`, however long
    // the test thread was held up.
    assert!(wait <= UNEDITED_SETTLE, "{wait:?}");
    assert!(
        Instant::now() + wait >= before + UNEDITED_SETTLE,
        "{wait:?}"
    );
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    drop(driven);
    remove(&path);
}

/// A frame dropped for a GPU error is no frame shown: the photo's dwell starts from
/// its first frame published.
#[test]
fn a_photo_is_shown_from_its_first_frame_published() {
    use thumbnail::rendered::UNEDITED_SETTLE;
    let path = scratch("first-frame-published").with_file_name("embedded.ARW");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.run([Command::Open(path.clone())]);
    driven.settle();
    driven.engine.seams.poison = Some(Poison::Always);
    let size = |width| Command::Resize { width, height: 40 };
    let events = driven.run([size(40)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Gpu(_)]),
        "{events:?}"
    );
    assert!(!events.iter().any(|e| matches!(e, Event::Frame(_))));
    assert_eq!(
        driven.engine.open.as_ref().unwrap().thumbnail.shown_at,
        None
    );
    assert_eq!(driven.engine.thumbnail_wait(), None);
    driven.engine.seams.poison = None;
    let events = driven.run([size(41)]);
    assert!(
        events.iter().any(|e| matches!(e, Event::Frame(_))),
        "{events:?}"
    );
    let first = driven.engine.open.as_ref().unwrap().thumbnail.shown_at;
    assert!(first.is_some());
    let wait = driven
        .engine
        .thumbnail_wait()
        .expect("a wake for the dwell");
    assert!(wait <= UNEDITED_SETTLE, "{wait:?}");
    // Later frames leave it as it was.
    driven.run([size(42)]);
    assert_eq!(
        driven.engine.open.as_ref().unwrap().thumbnail.shown_at,
        first
    );
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    drop(driven);
    remove(&path);
}

/// A gesture cancelled on a photo never edited hands the writer a held save that
/// finds no sidecar: the photo is still never edited, and gets its render once shown
/// past its dwell.
#[test]
fn a_gesture_cancelled_on_a_photo_never_edited_keeps_its_render_due() {
    let (mut driven, cache, path) = cached_embedded("cancelled-pristine");
    driven.run([set("brightness", ControlValue::Number(1.2), false)]);
    driven.run([Command::CancelGesture {
        tool: "sample".into(),
    }]);
    driven.engine.writer.flush(None);
    assert!(!sidecar::path_for(&path).exists(), "no sidecar is written");
    assert!(
        driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .thumbnail
            .through
            .is_some()
    );
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    drop(driven);
    remove(&path);
}

/// A gesture cancelled on a photo opened with a sidecar at the defaults hands the
/// writer a held save of the bytes it opened with: the photo is still never edited,
/// due `UNEDITED_SETTLE` after its first frame, and gets its render once shown past
/// it.
#[test]
fn a_gesture_cancelled_on_a_photo_opened_at_the_defaults_keeps_its_render_due() {
    use thumbnail::rendered::UNEDITED_SETTLE;
    let path = scratch("cancelled-defaults").with_file_name("embedded.ARW");
    std::fs::write(&path, b"synthetic raw").unwrap();
    // A sidecar at the defaults: an edit, then a reset.
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(1.2), true)]);
    driven.run([Command::Reset]);
    driven.engine.writer.flush(None);
    drop(driven);
    let sidecar = sidecar::path_for(&path);
    let bytes = std::fs::read(&sidecar).expect("a sidecar");
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, path.parent().unwrap());
    driven.open(&path);
    assert!(driven.engine.open.as_ref().unwrap().thumbnail.unedited);
    driven.run([set("brightness", ControlValue::Number(1.2), false)]);
    driven.run([Command::CancelGesture {
        tool: "sample".into(),
    }]);
    driven.engine.writer.flush(None);
    assert_eq!(std::fs::read(&sidecar).unwrap(), bytes);
    assert!(
        driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .thumbnail
            .through
            .is_some()
    );
    let wait = driven
        .engine
        .thumbnail_wait()
        .expect("a wake for the dwell");
    assert!(wait <= UNEDITED_SETTLE, "{wait:?}");
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    drop(driven);
    remove(&path);
}

/// A photo never edited, rendered, closed, its raw given another stamp, its bytes and
/// so its slots the same, and opened again, is not done with: shown past its dwell, it
/// gets a new render recording the raw as it is now.
#[test]
fn a_raw_replaced_between_opens_gets_a_new_render() {
    use std::time::SystemTime;
    let (mut driven, cache, path) = cached_embedded("replaced-between-opens");
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    driven.run([Command::Close]);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .and_then(|file| file.set_modified(SystemTime::now() + Duration::from_secs(5)))
        .unwrap();
    driven.run([Command::Open(path.clone())]);
    driven.settle();
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 2);
    drop(driven);
    remove(&path);
}

/// A photo never edited, rendered on AgX, the Default tone mapper, and closed, is not
/// rendered again on AgX: its render is found in the cache. Under Sigmoid, opened again
/// and shown past its dwell, it gets a new render, recording Sigmoid (decision 142).
#[test]
fn an_unedited_photo_s_render_on_agx_is_made_again_on_sigmoid() {
    let view = ViewOptions {
        tone_mapper: Method::Agx,
        ..ViewOptions::default()
    };
    let driven = Driven::with(&[&Sample, &DynamicRange], view);
    let (mut driven, cache, path) = cached_embedded_in("unedited-other-method", driven);
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    let reopen = |driven: &mut Driven, method| {
        driven.run([Command::Close, Command::ToneMapper(method)]);
        driven.run([Command::Open(path.clone())]);
        driven.settle();
        shown(driven);
        finish(driven);
    };
    // On AgX again: its render stands, no still.
    reopen(&mut driven, Method::Agx);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    // On Sigmoid: rendered again, every slot recording Sigmoid; the still counted before
    // the wait for its slots, so a photo skipped fails here rather than at the wait's end.
    reopen(&mut driven, Method::Sigmoid);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 2);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    let stamp = library::raw_stamp(&path).unwrap();
    for version in slots(&cache, &path) {
        let version = version.expect("a render");
        let read = library::unaltered_facts(&version, &stamp, "sigmoid");
        assert!(matches!(read, Some((_, library::Origin::Opened))));
    }
    drop(driven);
    remove(&path);
}

/// A photo never edited, opened on AgX, the Default tone mapper changed to Sigmoid while
/// it is open: its thumbnail is its AgX edit's, done for that open alone. Closed and opened
/// again on Sigmoid, shown past its dwell, it gets a render recording Sigmoid.
#[test]
fn a_photo_opened_on_agx_then_reopened_on_sigmoid_gets_a_sigmoid_render() {
    let view = ViewOptions {
        tone_mapper: Method::Agx,
        ..ViewOptions::default()
    };
    let driven = Driven::with(&[&Sample, &DynamicRange], view);
    let (mut driven, cache, path) = cached_embedded_in("changed-while-open", driven);
    driven.run([Command::ToneMapper(Method::Sigmoid)]);
    shown(&mut driven);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    driven.run([Command::Close]);
    driven.run([Command::Open(path.clone())]);
    driven.settle();
    shown(&mut driven);
    finish(&mut driven);
    // Counted before the wait for its slots, so a photo skipped fails here.
    assert_eq!(driven.engine.thumbnails.rendered.stills, 2);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    let stamp = library::raw_stamp(&path).unwrap();
    for version in slots(&cache, &path) {
        let version = version.expect("a render");
        let read = library::unaltered_facts(&version, &stamp, "sigmoid");
        assert!(matches!(read, Some((_, library::Origin::Opened))));
    }
    drop(driven);
    remove(&path);
}

/// An edited photo left for another before its saved edit settles is rendered as it
/// leaves.
#[test]
fn an_edited_photo_left_before_its_settle_is_rendered_as_it_leaves() {
    let (mut driven, cache, path) = cached_embedded("edited-left-before-settle");
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let hash = library_hash(&sidecar::path_for(&path));
    let other = path.with_file_name("other.ARW");
    std::fs::write(&other, b"synthetic raw").unwrap();
    driven.run([Command::Open(other.clone())]);
    written(&mut driven, &cache, &path, &hash);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 1);
    drop(driven);
    remove(&path);
}

/// A photo left for another before its first live frame, its decode held, gets
/// nothing: no still, no slot written.
#[test]
fn a_photo_left_before_its_first_live_frame_gets_nothing() {
    let path = scratch("left-before-live").with_file_name("embedded.ARW");
    let other = path.with_file_name("other.ARW");
    for raw in [&path, &other] {
        std::fs::write(raw, b"synthetic raw").unwrap();
    }
    let mut driven = Driven::new(&[&Sample]);
    let cache = with_cache(&mut driven, path.parent().unwrap());
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([
        Command::Test(TestCommand::HoldDecode(hold)),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let first = driven.engine.applied + 1;
    driven.run([Command::Open(path.clone())]);
    driven.pump(|engine, _| engine.seams.decoding == [first]);
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the first's decode begins");
    driven.run([Command::Open(other.clone())]);
    permit.send(()).unwrap();
    driven.settle();
    driven.engine.thumbnail_tick(false);
    finish(&mut driven);
    assert_eq!(driven.engine.thumbnails.rendered.stills, 0);
    assert_eq!(slots(&cache, &path), [None, None, None, None]);
    drop(driven);
    remove(&path);
}

/// Under never, a photo with an embedded picture rendered while shown, then opened in
/// the next session, shows that render first, with no second still.
#[test]
fn an_opened_render_is_the_opening_picture_under_never() {
    let (mut driven, cache, path) = cached_embedded("opened-first-picture");
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    drop(driven);
    let next = next_session(&path, library::RawThumbnails::Never);
    assert_eq!(next, (0, PreviewSource::Rendered));
    remove(&path);
}

/// A render made from the live photo whose raw was replaced since, by another
/// stamp, is judged by the rule: under never, the next open's first picture is the
/// embedded one. A grid read's is `serve`'s test.
#[test]
fn an_opened_render_of_a_replaced_raw_follows_the_rule() {
    use std::time::SystemTime;
    let (mut driven, cache, path) = cached_embedded("opened-replaced");
    shown(&mut driven);
    written(&mut driven, &cache, &path, &library::UNALTERED);
    finish(&mut driven);
    drop(driven);
    let (_, first) = next_session(&path, library::RawThumbnails::Never);
    assert_eq!(first, PreviewSource::Rendered);
    // Another stamp, its bytes and so its slots the same.
    std::fs::File::options()
        .write(true)
        .open(&path)
        .and_then(|file| file.set_modified(SystemTime::now() + Duration::from_secs(5)))
        .unwrap();
    let (_, first) = next_session(&path, library::RawThumbnails::Never);
    assert_eq!(first, PreviewSource::Embedded);
    remove(&path);
}

/// A photo never edited whose still is refused, its buffers past the budget, gets
/// the camera's embedded picture at every size, versioned as the embedded picture,
/// or no slot where its raw holds none, and is not tried again for the same edit.
#[test]
fn a_refused_still_of_an_unedited_photo_writes_the_embedded_picture() {
    for embedded in [true, false] {
        let name = format!("unedited-refused-{embedded}");
        let (mut driven, cache, path) = if embedded {
            cached_embedded(&name)
        } else {
            cached(&name)
        };
        settled_unedited(&mut driven);
        driven.engine.limits.budget = 1;
        driven.engine.thumbnail_tick(false);
        embedded_only(&mut driven, &cache, &path);
        finish(&mut driven);
        if embedded {
            assert!(all_embedded(&cache, &path));
            assert_eq!(kept_size(&cache, &path, 256), (64, 48));
        } else {
            assert_eq!(slots(&cache, &path), [None, None, None, None]);
        }
        assert_eq!(driven.engine.thumbnail_wait(), None, "{embedded}");
        driven.engine.thumbnail_tick(false);
        assert_eq!(driven.engine.jobs.control.pending(), 0, "{embedded}");
        driven.engine.thumbnail_tick(true);
        assert_eq!(driven.engine.jobs.control.pending(), 0, "{embedded}");
        assert_eq!(driven.engine.thumbnails.rendered.stills, 1, "{embedded}");
        drop(driven);
        remove(&path);
    }
}

/// Times the still and its writes, and the live frame beside it, for docs/cache.md:
/// APERTRUST_THUMBNAIL_RAWS lists two raw paths, separated by the platform's
/// path-list separator, APERTRUST_THUMBNAIL_HAZE=1 adds haze removal, and
/// APERTRUST_THUMBNAIL_ROUNDS sets the runs of each, 3 by default. Hard links
/// keep the source raws and sidecars untouched.
#[test]
#[ignore = "needs 24 MP and 61 MP raws on the timing machine"]
#[expect(
    clippy::too_many_lines,
    reason = "one timing run, step by step; moves out with the tests by #871"
)]
fn time_rendered_thumbnails() {
    let haze = std::env::var_os("APERTRUST_THUMBNAIL_HAZE").is_some();
    let paths = std::env::split_paths(
        &std::env::var_os("APERTRUST_THUMBNAIL_RAWS").expect("two raw paths"),
    )
    .collect::<Vec<_>>();
    // Three runs of each, or as many as APERTRUST_THUMBNAIL_ROUNDS says.
    let rounds = std::env::var("APERTRUST_THUMBNAIL_ROUNDS")
        .ok()
        .and_then(|rounds| rounds.parse().ok())
        .unwrap_or(3);
    for (index, source) in paths.iter().enumerate() {
        for round in 0..rounds {
            let path = scratch(&format!("rendered-timing-{index}-{round}"));
            std::fs::hard_link(source, &path).unwrap();
            let mut driven = Driven::new(&[&Sample, &HazeRemoval]);
            driven.engine.load = open::files();
            driven.run([
                Command::Open(path.clone()),
                Command::Resize {
                    width: 2400,
                    height: 1600,
                },
            ]);
            let events = driven.settle();
            assert!(failures(&events).is_empty(), "{:?}", failures(&events));
            let change = |value| {
                if haze {
                    self::haze(value, true)
                } else {
                    set("brightness", ControlValue::Number(value), true)
                }
            };
            let latency = |events: &[Event]| {
                events
                    .iter()
                    .find_map(|event| match event {
                        Event::Frame(frame) => Some(frame.latency_ms),
                        _ => None,
                    })
                    .unwrap()
            };
            // The same change, settled, as the frames beside the still have it.
            if haze {
                driven.run([change(0.4)]);
            }
            // Alone, in the rhythm the still meets below: the photo still for
            // EDITING_QUIET, then four changes 20 ms apart, six times; the first of each
            // four after a pause apart, as the GPU slows while idle.
            let (mut alone_first, mut alone) = (Vec::new(), Vec::new());
            let mut passes = Vec::new();
            for turn in 0..24 {
                if turn % 4 == 0 {
                    std::thread::sleep(pipeline::EDITING_QUIET);
                }
                let events = driven.run([change(if turn % 2 == 0 { 0.6 } else { 0.5 })]);
                if turn % 4 == 0 {
                    alone_first.push(latency(&events));
                } else {
                    alone.push(latency(&events));
                }
                if let Some(Event::Frame(frame)) =
                    events.iter().find(|event| matches!(event, Event::Frame(_)))
                {
                    passes = frame.timings.passes.clone();
                }
                driven.gpu.wait().unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
            // The last frame alone's GPU time, and its three slowest passes.
            let gpu_ms: f64 = passes.iter().map(|(_, ms)| ms).sum();
            passes.sort_by(|a, b| b.1.total_cmp(&a.1));
            let slowest_passes = (passes.iter().take(3))
                .map(|(name, ms)| format!("{name} {ms:.2}"))
                .collect::<Vec<_>>()
                .join(", ");
            let open = driven.engine.open.as_ref().unwrap();
            let planning = Instant::now();
            let Ok(ThumbnailPlan { plan, .. }) = driven.engine.thumbnail_plan(open) else {
                panic!("a still's plan");
            };
            let plan_ms = planning.elapsed().as_secs_f64() * 1e3;
            let budget = driven.engine.limits.budget;
            let prepare = Instant::now();
            let (mut still, _) = pollster::block_on(
                driven
                    .engine
                    .open
                    .as_mut()
                    .unwrap()
                    .viewport
                    .pipeline
                    .as_mut()
                    .unwrap()
                    .still(&driven.gpu, (*plan).clone(), budget),
            )
            .unwrap();
            let prepare_ms = prepare.elapsed().as_secs_f64() * 1e3;
            // The GPU woken from the pause above, as a still meets it after an edit.
            driven.run([change(0.55)]);
            driven.gpu.wait().unwrap();
            let render = Instant::now();
            let mut slowest = 0.0f64;
            loop {
                let turn = Instant::now();
                if matches!(still.step(&driven.gpu).unwrap(), Step::Done(_)) {
                    break;
                }
                driven.gpu.wait().unwrap();
                slowest = slowest.max(turn.elapsed().as_secs_f64() * 1e3);
            }
            let render_ms = render.elapsed().as_secs_f64() * 1e3;
            // Beside the live frame, as a person editing would have it: the still takes
            // a turn once the photo has stood still, then the editing resumes, four
            // changes 20 ms apart, the still asked for a turn after each, as the engine
            // thread asks; then the photo stands still again.
            let (mut still, _) = pollster::block_on(
                driven
                    .engine
                    .open
                    .as_mut()
                    .unwrap()
                    .viewport
                    .pipeline
                    .as_mut()
                    .unwrap()
                    .still(&driven.gpu, *plan, budget),
            )
            .unwrap();
            still.yield_to(Arc::clone(&driven.engine.thumbnails.last_change));
            let (mut resumed, mut editing) = (Vec::new(), Vec::new());
            let mut turn = 0;
            let (size, pixels) = 'still: loop {
                std::thread::sleep(pipeline::EDITING_QUIET);
                if let Step::Done(picture) = still.step(&driven.gpu).unwrap() {
                    break 'still picture;
                }
                for change_at in 0..4 {
                    let events = driven.run([change(if turn % 2 == 0 { 0.6 } else { 0.5 })]);
                    turn += 1;
                    let ms = latency(&events);
                    if change_at == 0 {
                        resumed.push(ms);
                    } else {
                        editing.push(ms);
                    }
                    driven.gpu.wait().unwrap();
                    let left = still.left();
                    if let Step::Done(picture) = still.step(&driven.gpu).unwrap() {
                        break 'still picture;
                    }
                    assert_eq!(still.left(), left, "no turn while the photo changes");
                    std::thread::sleep(Duration::from_millis(20));
                }
            };
            let cache = Arc::new(Cache::create(path.parent().unwrap().join("cache")).unwrap());
            let upkeep = Upkeep::start(
                CacheOptions {
                    cache,
                    limit: Limit::Unlimited,
                },
                &driven.engine.jobs.control,
                Arc::new(|| {}),
                Arc::new(AtomicBool::new(false)),
            );
            let image = thumbnail::rendered::rgba(size, &pixels);
            let write = Instant::now();
            for size in library::THUMBNAIL_SIZES {
                let image = thumbnail::rendered::average(&image, size);
                assert!(thumbnail::write(
                    &upkeep,
                    &library::ThumbnailKey {
                        slot: slot_of(&path, size),
                        version: library::rendered_version(&[0; 32])
                    },
                    &image,
                    "timing"
                ));
            }
            let write_ms = write.elapsed().as_secs_f64() * 1e3;
            let spread = |times: &mut Vec<f64>| {
                times.sort_by(f64::total_cmp);
                (times[0], times[times.len() / 2], times[times.len() - 1])
            };
            let (alone_min, alone_median, alone_max) = spread(&mut alone);
            let (first_min, first_median, first_max) = spread(&mut alone_first);
            let over = |times: &[f64], max: f64| times.iter().filter(|&&ms| ms > max).count();
            let (editing_over, resumed_over) =
                (over(&editing, alone_max), over(&resumed, first_max));
            let (_, editing_median, editing_max) = spread(&mut editing);
            let (_, resumed_median, resumed_max) = spread(&mut resumed);
            eprintln!(
                "{}{} round {round}: prepare {prepare_ms:.2} ms, render {render_ms:.2} ms \
                 (slowest turn {slowest:.2} ms), JPEG writes {write_ms:.2} ms; frame \
                 alone {alone_min:.2} / {alone_median:.2} / {alone_max:.2} ms, its first \
                 after a pause {first_min:.2} / {first_median:.2} / {first_max:.2} ms; \
                 editing beside the still median {editing_median:.2}, worst \
                 {editing_max:.2} ms, {editing_over} of {} over the slowest alone; \
                 resumed after a turn median {resumed_median:.2}, worst {resumed_max:.2} \
                 ms, {resumed_over} of {} over the slowest first alone; frame alone on the GPU {gpu_ms:.2} ms, slowest passes \
                 {slowest_passes}; a plan {plan_ms:.2} ms",
                source.display(),
                if haze { " (haze)" } else { "" },
                editing.len(),
                resumed.len(),
            );
            drop(driven);
            remove(&path);
        }
    }
}

/// Times flipping through photos never edited, as the Viewer's → does, for
/// docs/engine.md: APERTRUST_FLIP_RAWS lists raw paths, separated by the platform's
/// path-list separator, each hard-linked APERTRUST_FLIP_PHOTOS times, 20 by default,
/// into a temporary folder of its own, which must be on the raws' file system, each
/// link with a sidecar never edited naming a first copy of its own, so that it has
/// its own thumbnail slots, with a cache, under the default setting, never, through a session of its own with the
/// built-in tools. Each is opened APERTRUST_FLIP_DWELL_MS after the one before went
/// live, 0 by default; APERTRUST_FLIP_NO_CACHE leaves the cache out, for the same
/// flip with no thumbnail work. Prints, for each raw, how many photos have a render
/// at every size, and the median and the slowest time from each `Open` to its
/// photo's first live frame (`Frame::latency_ms`), the first photo left out, as it
/// compiles the kernels.
#[test]
#[ignore = "needs raws on the timing machine"]
fn time_flipping_photos() {
    let paths = std::env::split_paths(&std::env::var_os("APERTRUST_FLIP_RAWS").expect("raw paths"))
        .collect::<Vec<_>>();
    let photos: usize = std::env::var("APERTRUST_FLIP_PHOTOS")
        .ok()
        .and_then(|photos| photos.parse().ok())
        .unwrap_or(20);
    // The first is left out of the times, so one is timed only from the second.
    assert!(photos >= 2, "APERTRUST_FLIP_PHOTOS of at least 2");
    let dwell = Duration::from_millis(
        std::env::var("APERTRUST_FLIP_DWELL_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .unwrap_or(0),
    );
    let gpu = gpu();
    for (index, source) in paths.iter().enumerate() {
        let first = scratch(&format!("flip-timing-{index}"));
        let folder = first.parent().unwrap().to_owned();
        let extension = source.extension().unwrap_or_default();
        let links: Vec<PathBuf> = (0..photos)
            .map(|photo| {
                let link = folder.join(format!("{photo:02}")).with_extension(extension);
                std::fs::hard_link(source, &link).unwrap();
                // Links share the raw's fingerprint: a sidecar never edited, its
                // first copy's id the link's own, gives each its own slots.
                let mut file = sidecar::Edits::new(BUILD);
                file.photo = Some(link.file_name().unwrap().to_string_lossy().into());
                file.copies.push(apertrust_library::sidecar::VirtualCopy {
                    id: format!("{photo:08x}"),
                    number: "0".to_owned(),
                    name: String::new(),
                    name_clock: None,
                    end: String::new(),
                    fields: Vec::new(),
                    clocks: Vec::new(),
                    history: Vec::new(),
                });
                std::fs::write(sidecar::path_for(&link), file.to_xml()).unwrap();
                link
            })
            .collect();
        let cache = Arc::new(Cache::create(folder.join("cache")).unwrap());
        let options = CacheOptions {
            cache: Arc::clone(&cache),
            limit: Limit::Unlimited,
        };
        // With no cache, the same flip with no thumbnail work.
        let options = (std::env::var_os("APERTRUST_FLIP_NO_CACHE").is_none()).then_some(options);
        let tools = apertrust_tools::TOOLS;
        let (session, wakes) = spawned(&gpu, tools, options, open::files());
        session.send(Command::Resize {
            width: 2400,
            height: 1600,
        });
        let frame = |event: &Event| matches!(event, Event::Frame(_));
        let mut times = Vec::new();
        for link in &links {
            let mut events = open_live(&session, &wakes, link);
            if !events.iter().any(frame) {
                events.extend(until(&session, &wakes, frame));
            }
            assert!(failures(&events).is_empty(), "{:?}", failures(&events));
            let latency = (events.iter())
                .find_map(|event| match event {
                    Event::Frame(frame) => Some(frame.latency_ms),
                    _ => None,
                })
                .unwrap();
            times.push(latency);
            std::thread::sleep(dwell);
        }
        drop(session);
        // The photos with a render at every size: none flicked past within
        // `UNEDITED_SETTLE`.
        let rendered = (links.iter())
            .filter(|link| {
                library::THUMBNAIL_SIZES.iter().all(|&size| {
                    let slot = slot_of(link, size);
                    (cache.version(THUMBNAILS, &slot).ok().flatten())
                        .is_some_and(|version| version.starts_with(library::RENDERED))
                })
            })
            .count();
        let mut later = times[1..].to_vec();
        later.sort_by(f64::total_cmp);
        let (median, slowest) = (later[later.len() / 2], later[later.len() - 1]);
        let each = (times.iter())
            .map(|ms| format!("{ms:.0}"))
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!(
            "{}: {photos} photos, each shown {dwell:?}, {rendered} rendered, from the \
             Open to the first live frame, the first left out: median {median:.1} ms, \
             slowest {slowest:.1} ms; each: {each}",
            source.display(),
        );
        remove(&first);
    }
}
