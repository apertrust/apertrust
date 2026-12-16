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

//! The thumbnail identity's tests: its key, slot and stamp, the fingerprints read once,
//! the rendered versions and darktable's raw-thumbnail rule.

use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::*;
use crate::sidecar;
use crate::testing::{before_1970, folder};

/// The identity of the raw at `path` as it is now, through `fingerprints`.
fn identity(path: &Path, fingerprints: &Fingerprints) -> Option<Identity> {
    Identity::read(path, raw_state(path)?, fingerprints)
}

/// A thumbnail's key: its slot the photo's fingerprint, copy and size, its version the
/// file's size and modified time and the reading, so a file changed reads again. The
/// copy is the sidecar's first, a version 1 file's [`sidecar::FIRST_COPY`], none with
/// no sidecar or one that cannot be read; no identity for a file that is not there.
#[test]
fn a_thumbnail_s_key_follows_the_photo_its_size_and_its_file() {
    let dir = folder();
    let path = dir.path().join("A.RAF");
    let fingerprints = Fingerprints::default();
    let photo = identity(&path, &fingerprints).expect("an identity");
    assert_eq!(photo.copy, None, "no sidecar, no copy");
    let key = thumbnail_key(&photo, 256);
    assert_eq!(key, thumbnail_key(&photo, 256));
    assert_eq!(key.slot, thumbnail_slot(&photo.fingerprint, None, 256));
    let larger = thumbnail_key(&photo, 512);
    assert_ne!(larger.slot, key.slot);
    assert_eq!(larger.version, key.version);
    let version = String::from_utf8_lossy(&key.version).into_owned();
    assert!(
        version.contains(apertrust_raw::PREVIEW_VERSION),
        "{version}"
    );

    fs::write(&path, b"another file, longer").unwrap();
    let changed = thumbnail_key(&identity(&path, &fingerprints).expect("an identity"), 256);
    assert_ne!(changed.slot, key.slot, "other bytes, another fingerprint");
    assert_ne!(changed.version, key.version);

    let copy = |raw: &str| identity(&dir.path().join(raw), &fingerprints).map(|p| p.copy);
    assert_eq!(copy("B.CR3"), Some(Some(sidecar::FIRST_COPY.to_owned())));
    assert_eq!(copy("D.ARW"), Some(None), "a sidecar that cannot be read");
    assert_eq!(copy("gone.ARW"), None);
}

/// Two sizes, three copies and two fingerprints: each a slot of its own, laid out as
/// `thumbnail`, the fingerprint, the copy and the size, a zero byte between each.
#[test]
fn a_thumbnail_slot_is_the_fingerprint_copy_and_size() {
    let a = sidecar::fingerprint(4, b"head", b"tail");
    let b = sidecar::fingerprint(4, b"head", b"other");
    let mut slots = std::collections::HashSet::new();
    for fingerprint in [&a, &b] {
        for copy in [None, Some(sidecar::FIRST_COPY), Some("1a2b3c4d")] {
            for size in [256, 512] {
                slots.insert(thumbnail_slot(fingerprint, copy, size));
            }
        }
    }
    assert_eq!(slots.len(), 12);
    let expected = [
        b"thumbnail\0".as_slice(),
        a.as_bytes(),
        b"\0",
        b"1a2b3c4d",
        b"\0",
        &256u32.to_le_bytes(),
    ]
    .concat();
    assert_eq!(thumbnail_slot(&a, Some("1a2b3c4d"), 256), expected);
    let none = [
        b"thumbnail\0".as_slice(),
        a.as_bytes(),
        b"\0\0",
        &256u32.to_le_bytes(),
    ];
    assert_eq!(thumbnail_slot(&a, None, 256), none.concat());
}

/// How many times [`counted`] has read a fingerprint.
static FINGERPRINT_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// [`sidecar::read_fingerprint`], counted.
fn counted(path: &Path) -> std::io::Result<String> {
    FINGERPRINT_READS.fetch_add(1, Ordering::SeqCst);
    sidecar::read_fingerprint(path)
}

/// A raw is fingerprinted once while its size and modified time hold; touched, it is
/// read again. One that cannot be read is tried again each time; a cloud file not on
/// the disk is refused, known or not, and read nothing.
#[test]
fn a_raw_is_fingerprinted_once_while_its_stamp_holds() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("A.ARW");
    fs::write(&path, b"a raw").unwrap();
    let fingerprints = Fingerprints::reading(counted);
    let reads = || FINGERPRINT_READS.load(Ordering::SeqCst);
    let state = raw_state(&path).unwrap();
    let first = fingerprints.get(&path, &state).expect("a fingerprint");
    assert_eq!(first, sidecar::read_fingerprint(&path).unwrap());
    assert_eq!(fingerprints.get(&path, &state), Some(first.clone()));
    assert_eq!(reads(), 1);

    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(10))
        .unwrap();
    drop(file);
    let touched = raw_state(&path).unwrap();
    assert_ne!(touched, state);
    assert_eq!(fingerprints.get(&path, &touched), Some(first.clone()));
    assert_eq!(reads(), 2, "touched, read again");
    assert_eq!(fingerprints.get(&path, &touched), Some(first));
    assert_eq!(reads(), 2);

    let gone = dir.path().join("gone.ARW");
    assert_eq!(fingerprints.get(&gone, &state), None);
    assert_eq!(fingerprints.get(&gone, &state), None);
    assert_eq!(reads(), 4, "what cannot be read is not kept");

    let not_local = |state: RawState| RawState {
        local: false,
        ..state
    };
    assert_eq!(fingerprints.get(&path, &not_local(touched)), None);
    let other = dir.path().join("B.ARW");
    fs::write(&other, b"another raw").unwrap();
    let other_state = not_local(raw_state(&other).unwrap());
    assert_eq!(fingerprints.get(&other, &other_state), None);
    assert_eq!(reads(), 4, "nothing read of a file not on the disk");
}

/// A raw's state is its stamp and whether it is on the disk, read with no read of the
/// file: a file just written is, one the test hook evicts is not until it is restored,
/// and one that is not there has none. One modified before 1970 has no stamp, and is
/// still told not on the disk when it is not.
#[test]
fn a_raw_s_state_is_its_stamp_and_whether_it_is_on_the_disk() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("A.ARW");
    fs::write(&path, b"a raw").unwrap();
    let stamp = raw_stamp(&path);
    assert!(stamp.is_some());
    let state = |local| Some(RawState { stamp, local });
    assert_eq!(raw_state(&path), state(true));
    crate::testing::evict(&path);
    assert_eq!(raw_state(&path), state(false));
    crate::testing::restore(&path);
    assert_eq!(raw_state(&path), state(true));
    assert_eq!(raw_state(&dir.path().join("gone.ARW")), None);

    let old = dir.path().join("B.ARW");
    fs::write(&old, b"an old raw").unwrap();
    before_1970(&old);
    assert_eq!(raw_stamp(&old), None);
    let unstamped = |local| Some(RawState { stamp: None, local });
    assert_eq!(raw_state(&old), unstamped(true));
    crate::testing::evict(&old);
    assert_eq!(raw_state(&old), unstamped(false));
    crate::testing::restore(&old);
}

/// A rating changes no thumbnail: the edit's hash leaves a copy's fields out, and a file
/// holding fields alone is a photo with no edit (decision 110).
#[test]
fn the_edit_s_hash_leaves_the_fields_out() {
    use crate::clock::{Clock, MachineId};
    use crate::fields::{self, FieldValue};
    use crate::sidecar::{Edits, FIRST_COPY, Step, VirtualCopy};

    let mut edits = Edits::new("test");
    edits.copies.push(VirtualCopy {
        id: FIRST_COPY.to_owned(),
        number: "0".to_owned(),
        name: String::new(),
        name_clock: None,
        end: String::new(),
        clocks: Vec::new(),
        fields: Vec::new(),
        history: Vec::new(),
    });
    let clock = Clock::at(1, None, MachineId::UNKNOWN);
    let rate = |edits: &mut Edits| {
        let stars = Some(FieldValue::Stars(2));
        fields::set(&mut edits.copies[0].fields, fields::RATING, stars, clock);
    };
    // No step, rated or not: unedited alike.
    assert_eq!(edit_hash(edits.to_xml().as_bytes()), UNALTERED);
    let mut rated = edits.clone();
    rate(&mut rated);
    assert_eq!(edit_hash(rated.to_xml().as_bytes()), UNALTERED);
    edits.copies[0].history.push(Step {
        id: "00000000000000a1".to_owned(),
        clock: Some(clock),
        source: "you".to_owned(),
        note: None,
        batch: None,
        entries: Vec::new(),
        styles: None,
    });
    let plain = edits.to_xml();
    assert_ne!(edit_hash(plain.as_bytes()), UNALTERED);
    assert_eq!(edit_hash(b"no apxmp"), crate::index::hash(b"no apxmp"));
    // A rating changes the fields and the clock vector, neither of which counts, nor
    // does a title or the copy's name.
    rate(&mut edits);
    let copy = &mut edits.copies[0];
    copy.clocks.push(Clock::at(2, None, MachineId::UNKNOWN));
    let title = Some(FieldValue::Text("Warm".to_owned()));
    fields::set_in(copy, fields::COPY_NAME, title.clone(), clock);
    fields::set_in(copy, "apertrust:notes", title, clock);
    assert_eq!(
        edit_hash(edits.to_xml().as_bytes()),
        edit_hash(plain.as_bytes())
    );
}

#[test]
fn a_rendered_version_names_the_exact_saved_edit_and_renderer() {
    let hash = crate::index::hash(b"saved sidecar bytes");
    let version = rendered_version(&hash);
    assert_eq!(&version[..RENDERED.len()], RENDERED);
    assert_eq!(&version[RENDERED.len()..RENDERED.len() + 32], &hash);
    assert_eq!(
        &version[RENDERED.len() + 32..],
        &THUMBNAIL_RENDER_VERSION.to_le_bytes()
    );
    assert!(rendered_matches(&version, &hash));
    assert!(!rendered_matches(
        &version,
        &crate::index::hash(b"another edit")
    ));
    let mut older = version.clone();
    *older.last_mut().unwrap() ^= 1;
    assert!(!rendered_matches(&older, &hash));
    assert!(!rendered_matches(RENDERED, &hash));
    assert!(!rendered_unaltered(&version));
    assert!(rendered_unaltered(&rendered_version(&UNALTERED)));
    assert!(rendered_unaltered(&[RENDERED, &UNALTERED, b"old"].concat()));
    assert!(!rendered_unaltered(&[EMBEDDED, &UNALTERED].concat()));
}

/// A photo with no edit's render records the facts darktable's rule read, each read
/// back as written for the raw it read; none for a raw since replaced, a version that
/// records none or another edit's, and none of them matches as an edit's render does.
#[test]
fn an_unaltered_render_records_the_raws_facts() {
    let stamp = [7; 24];
    for facts in [
        RawFacts {
            embedded: Some((1616, 1080)),
            raw: (9504, 6336),
            phase_one: false,
        },
        RawFacts {
            embedded: None,
            raw: (6048, 4024),
            phase_one: true,
        },
    ] {
        let version = unaltered_version(&facts, &stamp, Origin::Rule, "agx");
        assert!(rendered_unaltered(&version));
        assert!(!rendered_matches(&version, &UNALTERED));
        assert_eq!(
            unaltered_facts(&version, &stamp, "agx"),
            Some((facts, Origin::Rule))
        );
        let mut replaced = stamp;
        replaced[0] ^= 1;
        assert_eq!(unaltered_facts(&version, &replaced, "agx"), None);
    }
    let plain = rendered_version(&UNALTERED);
    assert_eq!(unaltered_facts(&plain, &stamp, "agx"), None);
    assert!(!rendered_matches(&plain, &UNALTERED));
    let hash = crate::index::hash(b"saved sidecar bytes");
    assert_eq!(
        unaltered_facts(&rendered_version(&hash), &stamp, "agx"),
        None
    );
    let facts = RawFacts {
        embedded: None,
        raw: (1, 1),
        phase_one: false,
    };
    let mut longer = unaltered_version(&facts, &stamp, Origin::Rule, "agx");
    longer.push(0);
    assert_eq!(unaltered_facts(&longer, &stamp, "agx"), None);
}

/// A photo with no edit's render records where it came from, read back with its facts,
/// for the raw it read alone; a byte that names no origin reads as no version.
#[test]
fn an_unaltered_version_records_its_origin() {
    let stamp = [3; 24];
    let facts = RawFacts {
        embedded: Some((1616, 1080)),
        raw: (6048, 4024),
        phase_one: false,
    };
    for origin in [Origin::Opened, Origin::Rule] {
        let version = unaltered_version(&facts, &stamp, origin, "agx");
        assert!(rendered_unaltered(&version));
        assert!(!rendered_matches(&version, &UNALTERED));
        let read = unaltered_facts(&version, &stamp, "agx");
        assert_eq!(read, Some((facts, origin)));
        let mut replaced = stamp;
        replaced[23] ^= 1;
        let read = unaltered_facts(&version, &replaced, "agx");
        assert_eq!(read, None, "{origin:?}");
    }
    let mut unknown = unaltered_version(&facts, &stamp, Origin::Opened, "agx");
    let at = unknown.len() - stamp.len() - "agx".len() - 1;
    unknown[at] = 2;
    assert_eq!(unaltered_facts(&unknown, &stamp, "agx"), None);
}

/// A photo with no edit's render records the Dynamic range method it was rendered on, read
/// back on that method alone: on another, it reads as no version, as one of another raw
/// does.
#[test]
fn an_unaltered_version_records_its_method() {
    let stamp = [4; 24];
    let facts = RawFacts {
        embedded: Some((1616, 1080)),
        raw: (6048, 4024),
        phase_one: false,
    };
    for (method, other) in [("agx", "sigmoid"), ("sigmoid", "agx")] {
        let version = unaltered_version(&facts, &stamp, Origin::Opened, method);
        let read = unaltered_facts(&version, &stamp, method);
        assert_eq!(read, Some((facts, Origin::Opened)), "{method}");
        assert_eq!(unaltered_facts(&version, &stamp, other), None, "{method}");
    }
}

/// A render written before renders recorded their method, the stamp last, reads as
/// rendered on AgX, whatever its origin: on AgX it reads as written, on Sigmoid as no
/// version.
#[test]
fn an_unaltered_version_without_a_method_reads_as_agx() {
    let stamp = [6; 24];
    let facts = RawFacts {
        embedded: Some((640, 480)),
        raw: (9504, 6336),
        phase_one: false,
    };
    for origin in [Origin::Opened, Origin::Rule] {
        let version = unaltered_version(&facts, &stamp, origin, "");
        assert!(version.ends_with(&stamp), "{origin:?}");
        let read = unaltered_facts(&version, &stamp, "agx");
        assert_eq!(read, Some((facts, origin)));
        let read = unaltered_facts(&version, &stamp, "sigmoid");
        assert_eq!(read, None, "{origin:?}");
    }
}

/// A render written before renders recorded their origin, its facts followed by the
/// stamp alone, reads as made by the rule, its facts as written.
#[test]
fn an_unaltered_version_without_an_origin_reads_as_rule() {
    let stamp = [5; 24];
    let facts = RawFacts {
        embedded: Some((640, 480)),
        raw: (9504, 6336),
        phase_one: false,
    };
    let mut earlier = rendered_version(&UNALTERED);
    earlier.push(1);
    for word in [640u32, 480, 9504, 6336] {
        earlier.extend_from_slice(&word.to_le_bytes());
    }
    earlier.push(0);
    earlier.extend_from_slice(&stamp);
    assert!(rendered_unaltered(&earlier));
    assert_eq!(
        unaltered_facts(&earlier, &stamp, "agx"),
        Some((facts, Origin::Rule))
    );
    let mut replaced = stamp;
    replaced[0] ^= 1;
    assert_eq!(unaltered_facts(&earlier, &replaced, "agx"), None);
}

/// A grid cell's size takes darktable's level whose picture holds it: 128 takes 360 by
/// 225, as 110 rows are too few; 1024 takes 1920 by 1200; past 7680 by 4320, the last.
#[test]
fn a_size_takes_darktable_s_first_level_that_holds_it() {
    assert_eq!(level((128, 128)), 1);
    assert_eq!(level((180, 110)), 0);
    assert_eq!(level((256, 256)), 2);
    assert_eq!(level((512, 512)), 3);
    assert_eq!(level((1024, 1024)), 4);
    assert_eq!(level((2400, 1600)), 5);
    assert_eq!(level((8000, 8000)), 10);
}

fn facts(embedded: Option<(u32, u32)>) -> RawFacts {
    RawFacts {
        embedded,
        raw: (6048, 4024),
        phase_one: false,
    }
}

/// darktable's `_init_8`, from the reference release: a 1024 cell is 1080p's level,
/// 1920 by 1200, so a 1620 by 1080 embedded picture is smaller than it and rendered at
/// or below that level, and shown under never or above it.
#[test]
fn a_1024_cell_compares_the_embedded_picture_with_its_level_s_size() {
    let embedded = facts(Some((1620, 1080)));
    let cell = (1024, 1024);
    assert!(!RawThumbnails::Never.shows_render(cell, &embedded));
    assert!(RawThumbnails::P1080.shows_render(cell, &embedded));
    assert!(RawThumbnails::Auto.shows_render(cell, &embedded));
    assert!(RawThumbnails::P720.shows_render(cell, &embedded));
    // At a level above it, as large as its level: the embedded picture.
    let full = facts(Some((6000, 4000)));
    assert!(!RawThumbnails::Auto.shows_render(cell, &full));
    assert!(!RawThumbnails::P1080.shows_render(cell, &full));
    assert!(RawThumbnails::P720.shows_render(cell, &full));
}

/// A 128 cell is small's level, 360 by 225: a 320 by 240 embedded picture is not
/// smaller on both sides, so it is shown; one of 160 by 120 is not.
#[test]
fn a_128_cell_shows_an_embedded_picture_as_large_as_its_level() {
    let cell = (128, 128);
    assert!(!RawThumbnails::Auto.shows_render(cell, &facts(Some((320, 240)))));
    assert!(!RawThumbnails::Small.shows_render(cell, &facts(Some((320, 240)))));
    assert!(RawThumbnails::Auto.shows_render(cell, &facts(Some((160, 120)))));
    assert!(RawThumbnails::Always.shows_render(cell, &facts(Some((320, 240)))));
}

/// An embedded picture within 4 pixels of the raw's own size is shown, however small
/// beside the level.
#[test]
fn an_embedded_picture_the_raw_s_size_is_shown() {
    let small_raw = RawFacts {
        embedded: Some((640, 480)),
        raw: (644, 484),
        phase_one: false,
    };
    assert!(!RawThumbnails::Auto.shows_render((1024, 1024), &small_raw));
    let larger_raw = RawFacts {
        raw: (645, 485),
        ..small_raw
    };
    assert!(RawThumbnails::Auto.shows_render((1024, 1024), &larger_raw));
}

/// With no embedded picture, or one that cannot be read, and for a Phase One raw, a
/// render is shown under every choice, never included.
#[test]
fn no_embedded_picture_or_phase_one_is_rendered_even_under_never() {
    let phase_one = RawFacts {
        phase_one: true,
        ..facts(Some((6000, 4000)))
    };
    for raw in [RawThumbnails::Never, RawThumbnails::Auto, RawThumbnails::K8] {
        assert!(raw.shows_render((256, 256), &facts(None)), "{raw:?}");
        assert!(
            raw.shows_render((256, 256), &RawFacts::UNREADABLE),
            "{raw:?}"
        );
        assert!(raw.shows_render((256, 256), &phase_one), "{raw:?}");
    }
    assert!(RawFacts::phase_one("Phase One A/S"));
    assert!(!RawFacts::phase_one("Hasselblad"));
}

/// The last level holds any size, as darktable's `mipsizes[10]` of 999999999 does: an
/// embedded picture is smaller than it however large.
#[test]
fn darktable_s_choices_and_ids() {
    use apertrust_base::settings::Choice;
    let central = (2400, 1600);
    assert_eq!(level((10_000, 8_000)), 10);
    assert!(RawThumbnails::Auto.shows_render((10_000, 8_000), &facts(Some((6000, 4000)))));
    assert!(!RawThumbnails::Auto.shows_render((5000, 3000), &facts(Some((6000, 4000)))));
    // Larger than the size asked at the last level, still smaller than it.
    let large = RawFacts {
        embedded: Some((11_000, 8_500)),
        raw: (12_000, 9_000),
        phase_one: false,
    };
    assert!(RawThumbnails::Auto.shows_render((10_000, 8_000), &large));
    // The Viewer is WQXGA's level, 2560 by 1600.
    assert!(!RawThumbnails::Wqxga.shows_render(central, &facts(Some((6000, 4000)))));
    assert!(RawThumbnails::Wqxga.shows_render(central, &facts(Some((1620, 1080)))));
    assert!(RawThumbnails::P1080.renders_at(central));
    assert!(!RawThumbnails::Wqxga.renders_at(central));
    assert!(!RawThumbnails::Never.renders_at((128, 128)));
    assert!(RawThumbnails::Always.renders_at((128, 128)));
    let ids: Vec<&str> = RawThumbnails::OPTIONS.iter().map(|(_, id)| *id).collect();
    assert_eq!(
        ids,
        [
            "always", "small", "VGA", "720p", "1080p", "WQXGA", "4K", "5K", "6K", "8K", "never",
            "auto"
        ]
    );
    assert_eq!(RawThumbnails::default(), RawThumbnails::Never);
}
