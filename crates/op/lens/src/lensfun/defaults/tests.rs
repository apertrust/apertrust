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

use apertrust_lensfun::{Database, Search};
use apertrust_plugin::{ExifLens, ImageContext, LensCorrection, Operation, Value};

use super::*;
use crate::testing::{X_T3_SIZE, photo, x_t3};
use crate::{
    EMBEDDED_METADATA, LENSFUN, LENSFUN_AUTOSCALE, LENSFUN_MAX_FOCAL, LENSFUN_MIN_APERTURE,
    LENSFUN_MIN_FOCAL, Lens, SCHEMA,
};

/// lensfun 0.3.4's answers to `defaults.tsv`, written by `tools/lensfun-dump/`.
const FIXTURE: &str = include_str!("../../../tests/fixtures/defaults.txt");

fn database() -> &'static Database {
    crate::lensfun::database().expect("the repository's data/lensfun/")
}

#[test]
fn sanitize_cuts_before_the_first_or_or_parenthesis_unless_at_the_start() {
    for (name, sanitized) in [
        ("Canon EF 50mm f/1.8 II", "Canon EF 50mm f/1.8 II"),
        ("", ""),
        ("EF 100mm or Sigma 105mm", "EF 100mm"),
        ("EF 50mm (65535)", "EF 50mm"),
        // The first of the two, whichever it is.
        ("A (x) or y", "A"),
        ("A or b (c)", "A"),
        // At the very start, the name is kept whole, even with another later.
        (" (65535)", " (65535)"),
        (" or Canon EF 50mm", " or Canon EF 50mm"),
        (" or x (y)", " or x (y)"),
        (" (x) or y", " (x) or y"),
        // Only with the spaces darktable searches for.
        ("A(B)", "A(B)"),
        ("Aor B", "Aor B"),
        ("A or", "A or"),
        ("A (", "A"),
    ] {
        assert_eq!(sanitize(name), sanitized, "{name:?}");
    }
}

#[test]
fn a_name_keeps_at_most_127_bytes_on_a_character_s_boundary() {
    let ascii = "a".repeat(200);
    for (text, kept) in [
        (String::new(), String::new()),
        ("a".repeat(127), "a".repeat(127)),
        (ascii.clone(), "a".repeat(127)),
        // Two-byte characters: the 64th would end at byte 128.
        ("é".repeat(64), "é".repeat(63)),
        // A three-byte one straddling byte 127 is left out whole.
        (format!("{}€", "a".repeat(125)), "a".repeat(125)),
        (
            format!("{}€", "a".repeat(124)),
            format!("{}€", "a".repeat(124)),
        ),
        // A four-byte one.
        (format!("{}😀", "a".repeat(126)), "a".repeat(126)),
        // Ended before a control character, as darktable's string ends at a NUL.
        ("EF 50mm\0(65535)".to_owned(), "EF 50mm".to_owned()),
        ("EF 50mm\tf/1.8".to_owned(), "EF 50mm".to_owned()),
        ("\n".to_owned(), String::new()),
        (format!("{}\u{85}", "a".repeat(130)), "a".repeat(127)),
    ] {
        let fixed = fixed(&text);
        assert!(fixed.len() <= NAME_BYTES, "{text:?}");
        assert_eq!(fixed, kept, "{text:?}");
    }
}

/// One query of the fixture and lensfun's answers.
struct Query {
    fields: Vec<String>,
    camera: Option<Vec<String>>,
    scaled_by: Option<Vec<String>>,
    answers: Vec<(String, Vec<String>)>,
}

/// The fixture's escapes undone: `\t`, `\n`, `\\` and `\xHH`.
fn unescape(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut chars = text.bytes();
    while let Some(byte) = chars.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match chars.next() {
            Some(b't') => bytes.push(b'\t'),
            Some(b'n') => bytes.push(b'\n'),
            Some(b'x') => {
                let hex: Vec<u8> = chars.by_ref().take(2).collect();
                let hex = std::str::from_utf8(&hex).unwrap();
                bytes.push(u8::from_str_radix(hex, 16).unwrap());
            }
            Some(other) => bytes.push(other),
            None => bytes.push(b'\\'),
        }
    }
    String::from_utf8(bytes).unwrap()
}

fn queries() -> Vec<Query> {
    let mut queries: Vec<Query> = Vec::new();
    for line in FIXTURE.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<String> = line.split('\t').map(unescape).collect();
        let (key, rest) = fields.split_first().unwrap();
        if key == "defaults" {
            queries.push(Query {
                fields: rest.to_vec(),
                camera: None,
                scaled_by: None,
                answers: Vec::new(),
            });
            continue;
        }
        let query = queries.last_mut().unwrap();
        let entry = (rest != ["-"]).then(|| rest.to_vec());
        match key.as_str() {
            "camera" => query.camera = entry,
            "scaled_by" => query.scaled_by = entry,
            _ => query.answers.push((key.clone(), rest.to_vec())),
        }
    }
    queries
}

fn number(text: &str) -> f32 {
    text.parse().unwrap()
}

/// The photo a query describes: a raw of its size whose EXIF holds its names and numbers.
fn image_of(fields: &[String]) -> ImageContext {
    let [
        maker,
        model,
        lens,
        focal,
        aperture,
        distance,
        crop,
        mono,
        width,
        height,
    ] = fields
    else {
        panic!("a query of ten fields: {fields:?}");
    };
    let mut image = photo(
        [number(width) as u32, number(height) as u32],
        None,
        mono == "1",
    );
    let camera = image.camera.as_mut().unwrap();
    camera.exif_lens = ExifLens {
        maker: maker.clone(),
        model: model.clone(),
        lens: lens.clone(),
        aperture: number(aperture),
        focus_distance: number(distance),
    };
    camera.focal_length = number(focal);
    camera.crop_factor = number(crop);
    image
}

/// The first field of the answer `key`.
fn answer<'a>(query: &'a Query, key: &str) -> &'a str {
    &answers(query, key)[0]
}

fn answers<'a>(query: &'a Query, key: &str) -> &'a [String] {
    let found = query.answers.iter().find(|(each, _)| each == key);
    &found
        .unwrap_or_else(|| panic!("no {key} for {:?}", query.fields))
        .1
}

/// darktable's modflag bits as the fixture prints them, as the option of `MODIFY_FLAGS`.
fn option_of(bits: &str) -> u32 {
    crate::modify_flags_of(bits.parse().unwrap())
}

#[test]
fn the_defaults_are_reload_defaults_with_lensfun_s_answers() {
    let database = database();
    let queries = queries();
    assert_eq!(queries.len(), 25);
    for query in &queries {
        let image = image_of(&query.fields);
        let defaults = reload_defaults(Some(database), &image);
        let at = &query.fields;
        // The camera darktable chooses, its first, and its crop factor.
        let exif = &image.camera.as_ref().unwrap().exif_lens;
        let searched = !exif.maker.is_empty() || !exif.model.is_empty();
        let cameras = if searched {
            database.find_cameras_ext(Some(&exif.maker), Some(&exif.model), Search::DEFAULT)
        } else {
            Vec::new()
        };
        let chosen = cameras.first().map(|found| {
            let camera = found.entry;
            let text = |name: Option<&apertrust_lensfun::MlStr>| {
                name.map_or(String::new(), |name| name.as_str().to_owned())
            };
            vec![
                found.score.to_string(),
                text(camera.maker.as_ref()),
                text(camera.model.as_ref()),
                text(camera.variant.as_ref()),
                camera.mount.clone().unwrap_or_default(),
                format!("{:.9}", camera.crop_factor),
            ]
        });
        let expected = query.camera.as_ref().map(|camera| {
            let mut camera = camera.clone();
            camera[5] = format!("{:.9}", number(&camera[5]));
            camera
        });
        assert_eq!(chosen, expected, "camera, {at:?}");
        assert_eq!(defaults.camera, exif.model, "{at:?}");
        assert_eq!(defaults.lens, answer(query, "lens"), "lens, {at:?}");
        assert_eq!(
            defaults.lens.len().to_string(),
            answers(query, "lens")[1],
            "{at:?}"
        );
        assert_eq!(
            defaults.target_geom,
            answer(query, "target").parse::<u32>().unwrap(),
            "target, {at:?}"
        );
        assert_eq!(defaults.crop, number(answer(query, "crop")), "crop, {at:?}");
        assert_eq!(
            defaults.modify_flags,
            option_of(answer(query, "flags")),
            "flags, {at:?}"
        );
        assert_eq!(
            defaults.distance,
            number(answer(query, "distance")),
            "{at:?}"
        );
        assert_eq!(defaults.focal, number(&at[3]), "{at:?}");
        assert_eq!(defaults.aperture, number(&at[4]), "{at:?}");
        // The lens the automatic scale is computed for, and the scale, bit for bit.
        let scaled_by = query.scaled_by.as_ref().map(|lens| lens[1].clone());
        let found = (!defaults.lens.is_empty() && query.camera.is_some()).then(|| {
            let camera = cameras.first().map(|found| found.entry);
            let lenses = database.find_lenses(camera, None, Some(&defaults.lens), Search::DEFAULT);
            lenses
                .first()
                .map(|found| found.entry.model.as_ref().unwrap().as_str().to_owned())
        });
        assert_eq!(found.flatten(), scaled_by, "scaled by, {at:?}");
        assert_eq!(
            defaults.scale.to_bits(),
            number(answer(query, "scale")).to_bits(),
            "scale {} for {}, {at:?}",
            defaults.scale,
            answer(query, "scale")
        );
    }
}

/// The table covers what the brief of `reload_defaults` asks: each of its paths at least
/// once, so a fixture written again without one fails here.
#[test]
fn the_table_reaches_every_path_of_reload_defaults() {
    let queries = queries();
    let any = |test: &dyn Fn(&Query) -> bool| queries.iter().any(test);
    let fixed_lens = |query: &Query| {
        query
            .camera
            .as_ref()
            .is_some_and(|camera| camera[4].starts_with(|c: char| c.is_ascii_lowercase()))
    };
    let lens = |query: &Query| query.fields[2].clone();
    // An interchangeable-lens camera with and without a lens's name.
    assert!(any(&|q| q.camera.is_some()
        && !fixed_lens(q)
        && q.scaled_by.is_some()));
    assert!(any(&|q| q.camera.is_some()
        && !fixed_lens(q)
        && lens(q).is_empty()));
    // A fixed-lens camera whose name finds none, with none, and whose name finds its lens.
    assert!(any(&|q| fixed_lens(q)
        && !lens(q).is_empty()
        && answer(q, "lens") != lens(q)));
    assert!(any(&|q| fixed_lens(q) && lens(q).is_empty()));
    assert!(any(&|q| fixed_lens(q)
        && !lens(q).is_empty()
        && answer(q, "lens") == lens(q)));
    // The shortest name's tie.
    assert!(any(
        &|q| answer(q, "lens") == "Caplio GX & compatibles (Standard)"
    ));
    // No camera; monochrome; no distance; a target geometry other than rectilinear.
    assert!(any(&|q| q.camera.is_none()));
    assert!(any(&|q| q.fields[7] == "1"));
    assert!(any(
        &|q| q.fields[5] == "0" && answer(q, "distance") == "1000"
    ));
    assert!(any(&|q| answer(q, "target") != "1"));
}

/// With no database, darktable's defaults where no camera is found: the EXIF's names and
/// numbers, scale 1, rectilinear, for every photo of the table.
#[test]
fn without_a_database_the_defaults_are_the_exif_s() {
    for query in queries() {
        let image = image_of(&query.fields);
        let exif = image.camera.as_ref().unwrap().exif_lens.clone();
        let at = &query.fields;
        let defaults = reload_defaults(None, &image);
        let distance = if exif.focus_distance == 0.0 {
            1000.0
        } else {
            exif.focus_distance
        };
        let mono = at[7] == "1";
        assert_eq!(
            defaults,
            Defaults {
                camera: exif.model.clone(),
                lens: sanitize(&exif.lens).to_owned(),
                crop: number(&at[6]),
                focal: number(&at[3]),
                aperture: exif.aperture,
                distance,
                scale: 1.0,
                target_geom: RECTILINEAR,
                modify_flags: if mono { DISTORTION_VIGNETTING } else { ALL },
            },
            "{at:?}"
        );
    }
}

/// A photo that is not a raw has no EXIF of a camera: the defaults of an empty EXIF.
#[test]
fn an_image_that_is_not_a_raw_has_the_empty_exif_s_defaults() {
    let image = ImageContext::full(640, 480);
    for database in [Some(database()), None] {
        assert_eq!(
            reload_defaults(database, &image),
            Defaults {
                camera: String::new(),
                lens: String::new(),
                crop: 0.0,
                focal: 0.0,
                aperture: 0.0,
                distance: 1000.0,
                scale: 1.0,
                target_geom: RECTILINEAR,
                modify_flags: ALL,
            }
        );
    }
}

/// The operation's defaults carry the Lensfun fields for every photo of the table, each in
/// the schema's range, and take embedded metadata where the raw carries corrections, the
/// Lensfun fields computed all the same, as darktable's `reload_defaults` does.
#[test]
fn the_operation_s_defaults_hold_them_and_choose_the_method() {
    for query in queries() {
        let image = image_of(&query.fields);
        let lensfun = reload_defaults(Some(database()), &image);
        let mut corrected = image.clone();
        corrected.camera.as_mut().unwrap().lens_correction = Some(LensCorrection::Fujifilm(x_t3()));
        for (image, method) in [(&image, LENSFUN), (&corrected, EMBEDDED_METADATA)] {
            let values = crate::defaults(image);
            let values = SCHEMA.resolve(&values).expect("the defaults in range");
            assert_eq!(values.choice("method"), method);
            assert_eq!(values.choice("modify_flags"), lensfun.modify_flags);
            assert_eq!(values.choice("inverse"), crate::CORRECT);
            assert_eq!(values.choice("target_geom"), lensfun.target_geom);
            assert_eq!(values.text("camera"), lensfun.camera, "{:?}", query.fields);
            assert_eq!(values.text("lens"), lensfun.lens, "{:?}", query.fields);
            assert!(!values.flag("tca_override"));
            for (name, value) in [
                ("scale", lensfun.scale),
                ("crop", lensfun.crop),
                ("focal", lensfun.focal),
                ("aperture", lensfun.aperture),
                ("distance", lensfun.distance),
                ("tca_r", 1.0),
                ("tca_b", 1.0),
            ] {
                assert_eq!(values.float(name), value, "{name}, {:?}", query.fields);
            }
        }
    }
}

/// The tool's automatic scale is the defaults' at the defaults' values, and follows the
/// values it is asked with: fewer corrections, distort mode; nothing for another id.
#[test]
fn the_computed_automatic_scale_follows_the_values() {
    let query = queries()
        .into_iter()
        .find(|query| {
            query.fields[2] == "Canon EF 100mm f/2.8 Macro USM" && query.fields[5] == "3.32"
        })
        .unwrap();
    let image = image_of(&query.fields);
    let input = apertrust_plugin::ImageDesc::rgba(image.width, image.height);
    let defaults = SCHEMA.resolve(&crate::defaults(&image)).unwrap();
    let computed = |values: &apertrust_plugin::ParamValues| {
        Lens.computed(LENSFUN_AUTOSCALE, values, &image, &input)
    };
    assert_eq!(computed(&defaults), Some(defaults.float("scale")));
    assert_eq!(defaults.float("scale"), 1.003_467_3);
    assert_eq!(
        Lens.computed("computed_exposure", &defaults, &image, &input),
        None
    );
    let mut only_distortion = defaults.clone();
    only_distortion.set(
        "modify_flags",
        Value::Choice(crate::modify_flags_of(DISTORTION)),
    );
    let mut distort = defaults.clone();
    distort.set("inverse", Value::Choice(crate::DISTORT));
    let mut none = defaults.clone();
    none.set("modify_flags", Value::Choice(0));
    let [all, only_distortion, distort, none] =
        [&defaults, &only_distortion, &distort, &none].map(|values| computed(values).unwrap());
    // The lens has TCA calibrations: without TCA the 0.1 % more goes.
    assert!(only_distortion < all, "{only_distortion} {all}");
    // Distort mode inverts the scale.
    assert!(distort < 1.0, "{distort}");
    // No correction leaves only the scale, which is 1: no coordinate map.
    assert_eq!(none, 1.0);
}

/// The automatic scale searches by the stored names, not the photo's: another lens's name
/// finds that lens, a camera on another mount finds none of the lens, and a name nothing
/// matches, or none, scales by 1.
#[test]
fn the_computed_automatic_scale_searches_by_the_stored_names() {
    let query = queries()
        .into_iter()
        .find(|query| {
            query.fields[2] == "Canon EF 100mm f/2.8 Macro USM" && query.fields[5] == "3.32"
        })
        .unwrap();
    let image = image_of(&query.fields);
    let input = apertrust_plugin::ImageDesc::rgba(image.width, image.height);
    let defaults = SCHEMA.resolve(&crate::defaults(&image)).unwrap();
    assert_eq!(defaults.text("camera"), "Canon EOS 40D");
    assert_eq!(defaults.text("lens"), "Canon EF 100mm f/2.8 Macro USM");
    let scale = |names: &[(&str, &str)]| {
        let mut values = defaults.clone();
        for &(name, text) in names {
            values.set(name, Value::Text(text.to_owned()));
        }
        Lens.computed(LENSFUN_AUTOSCALE, &values, &image, &input)
            .unwrap()
    };
    let photo_s = scale(&[]);
    assert_eq!(photo_s, 1.003_467_3);
    let other_lens = scale(&[("lens", "Canon EF 50mm f/1.8 II")]);
    assert_ne!(other_lens, photo_s);
    assert_ne!(other_lens, 1.0);
    // The photo's names stored as they are give the photo's scale.
    assert_eq!(
        scale(&[
            ("camera", "Canon EOS 40D"),
            ("lens", "Canon EF 100mm f/2.8 Macro USM")
        ]),
        photo_s
    );
    assert_eq!(scale(&[("camera", "X-T3")]), 1.0);
    assert_eq!(scale(&[("lens", "No such lens 1234mm")]), 1.0);
    assert_eq!(scale(&[("lens", "")]), 1.0);
}

/// The tool's lists of focal length, aperture and distance are cut to the lens the stored
/// names find: a zoom's range and its widest aperture, a prime's one focal length, none for
/// a name nothing matches, no name, or a camera on another mount than the lens.
#[test]
fn the_computed_lens_range_is_the_found_lens_s() {
    let query = queries()
        .into_iter()
        .find(|query| {
            query.fields[2] == "Canon EF 100mm f/2.8 Macro USM" && query.fields[5] == "3.32"
        })
        .unwrap();
    let image = image_of(&query.fields);
    let input = apertrust_plugin::ImageDesc::rgba(image.width, image.height);
    let defaults = SCHEMA.resolve(&crate::defaults(&image)).unwrap();
    let range = |names: &[(&str, &str)]| {
        let mut values = defaults.clone();
        for &(name, text) in names {
            values.set(name, Value::Text(text.to_owned()));
        }
        [LENSFUN_MIN_FOCAL, LENSFUN_MAX_FOCAL, LENSFUN_MIN_APERTURE]
            .map(|id| Lens.computed(id, &values, &image, &input))
    };
    // The photo's own lens, a prime: one focal length.
    assert_eq!(range(&[]), [Some(100.0), Some(100.0), Some(2.8)]);
    // A zoom, on its own mount's camera and, with no camera named, on every mount.
    for camera in ["X-T3", ""] {
        assert_eq!(
            range(&[("camera", camera), ("lens", "XF16-55mmF2.8 R LM WR")]),
            // Its file gives no aperture, which lensfun cannot guess either.
            [Some(16.0), Some(55.0), Some(0.0)],
            "{camera:?}"
        );
    }
    assert_eq!(
        range(&[("lens", "Canon EF 24-70mm f/2.8L USM")]),
        [Some(24.0), Some(70.0), Some(2.8)]
    );
    // The camera's name alone finds its camera, whose mount holds back the lenses of
    // another: the photo's prime, on a Fujifilm X body, is none.
    assert_eq!(range(&[("camera", "X-T3")]), [None; 3]);
    assert_eq!(range(&[("lens", "No such lens 1234mm")]), [None; 3]);
    assert_eq!(range(&[("lens", "")]), [None; 3]);
}

/// An edit saved before the Lensfun fields, the embedded method's or Only manual vignette's, takes every
/// Lensfun field from the photo's defaults, and renders as before: the passes it prepares
/// read none of them, whatever they hold.
#[test]
fn an_edit_saved_before_the_lensfun_fields_takes_them_from_the_defaults_and_renders_as_before() {
    use crate::testing::{fine_tuned, only_vignette};
    let mut image = photo(X_T3_SIZE, Some(LensCorrection::Fujifilm(x_t3())), false);
    image.camera.as_mut().unwrap().exif_lens = ExifLens {
        maker: "FUJIFILM".to_owned(),
        model: "X-T3".to_owned(),
        lens: "XF16-55mmF2.8 R LM WR".to_owned(),
        aperture: 8.0,
        focus_distance: 0.0,
    };
    let input = apertrust_plugin::ImageDesc::rgba(X_T3_SIZE[0], X_T3_SIZE[1]);
    let before_lensfun = [
        "method",
        "modify_flags",
        "cor_dist_ft",
        "cor_vig_ft",
        "cor_ca_r_ft",
        "cor_ca_b_ft",
        "scale_md",
        "v_strength",
        "v_radius",
        "v_steepness",
    ];
    let defaults = crate::defaults(&image);
    for edit in [
        fine_tuned([1.2, 0.8, 1.1, 0.9], 1.05, crate::ALL),
        only_vignette([0.5, 0.3, 0.7]),
    ] {
        // What an edit saved before the Lensfun fields holds.
        let mut held = apertrust_plugin::ParamValues::new();
        for name in before_lensfun {
            held.set(name, edit.get(name).unwrap());
        }
        let migrated = SCHEMA.resolve_over(&defaults, &held).unwrap();
        for param in SCHEMA.params {
            let expected = if before_lensfun.contains(&param.name) {
                held.get(param.name)
            } else {
                defaults.get(param.name).or(Some(param.default()))
            };
            assert_eq!(migrated.get(param.name), expected, "{}", param.name);
        }
        // Any other Lensfun values render the same, names among them.
        let mut other = migrated.clone();
        for (name, value) in [
            ("camera", Value::Text("X-T4".to_owned())),
            ("lens", Value::Text("XF56mmF1.2 R".to_owned())),
            ("inverse", Value::Choice(crate::DISTORT)),
            ("scale", Value::Float(1.7)),
            ("crop", Value::Float(4.0)),
            ("focal", Value::Float(300.0)),
            ("aperture", Value::Float(22.0)),
            ("distance", Value::Float(0.5)),
            ("target_geom", Value::Choice(2)),
            ("tca_override", Value::Bool(true)),
            ("tca_r", Value::Float(1.005)),
            ("tca_b", Value::Float(0.995)),
        ] {
            other.set(name, value);
        }
        let render = |values| crate::prepare(values, &image, &input).unwrap();
        assert_eq!(
            format!("{:?}", render(&migrated)),
            format!("{:?}", render(&other))
        );
        assert_ne!(migrated.choice("method"), LENSFUN);
    }
}
