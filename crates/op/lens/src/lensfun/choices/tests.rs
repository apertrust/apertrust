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

use apertrust_base::settings::Platform;
use apertrust_plugin::{ExifLens, ImageContext, Operation, ParamValues, TextChoice, Value};

use super::*;
use crate::testing::photo;
use crate::{ALL, CORRECT, Lens as LensOperation, RECTILINEAR};

/// lensfun 0.3.4's answers to `choices.tsv`, written by `tools/lensfun-dump/`.
const FIXTURE: &str = include_str!("../../../tests/fixtures/choices.txt");

fn database() -> &'static Database {
    crate::lensfun::database().expect("the repository's data/lensfun/")
}

/// One query of the fixture, its fields after its key, and lensfun's answers.
struct Query {
    key: String,
    fields: Vec<String>,
    answers: Vec<(String, Vec<String>)>,
}

impl Query {
    /// The answers `key` gives, each its fields.
    fn answers(&self, key: &str) -> Vec<&[String]> {
        (self.answers.iter())
            .filter(|(each, _)| each == key)
            .map(|(_, fields)| fields.as_slice())
            .collect()
    }

    /// The one answer `key` gives, `None` for "-".
    fn answer(&self, key: &str) -> Option<f32> {
        let answers = self.answers(key);
        let [answer] = answers[..] else {
            panic!("one {key} for {:?}", self.fields);
        };
        (answer[0] != "-").then(|| number(&answer[0]))
    }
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

/// Each query with its fields, the empty ones a line's end leaves out put back.
fn queries() -> Vec<Query> {
    let mut queries: Vec<Query> = Vec::new();
    for line in FIXTURE.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<String> = line.split('\t').map(unescape).collect();
        let (key, rest) = fields.split_first().unwrap();
        let count = match key.as_str() {
            "cameras" => 2,
            "every_camera" => 0,
            "lenses" => 5,
            "chosen_camera" => 1,
            "chosen_lens" => 8,
            _ => {
                let query = queries.last_mut().unwrap();
                query.answers.push((key.clone(), rest.to_vec()));
                continue;
            }
        };
        let mut rest = rest.to_vec();
        rest.resize(count, String::new());
        queries.push(Query {
            key: key.clone(),
            fields: rest,
            answers: Vec::new(),
        });
    }
    queries
}

fn queries_of<'a>(queries: &'a [Query], key: &str) -> Vec<&'a Query> {
    queries.iter().filter(|query| query.key == key).collect()
}

fn number(text: &str) -> f32 {
    text.parse().unwrap()
}

/// A photo of `size` whose EXIF names `maker`, `model` and `lens`.
fn image_of(maker: &str, model: &str, lens: &str, size: [u32; 2]) -> ImageContext {
    let mut image = photo(size, None, false);
    image.camera.as_mut().unwrap().exif_lens = ExifLens {
        maker: maker.to_owned(),
        model: model.to_owned(),
        lens: lens.to_owned(),
        ..ExifLens::default()
    };
    image
}

/// The photo's defaults with the stored camera `camera`.
fn params_with(image: &ImageContext, camera: &str) -> ParamValues {
    let mut params = crate::defaults(image);
    params.set("camera", Value::Text(camera.to_owned()));
    params
}

fn detail<'a>(choice: &'a TextChoice, id: &str) -> &'a str {
    let found = choice.details.iter().find(|detail| detail.id == id);
    &found
        .unwrap_or_else(|| panic!("no {id} in {choice:?}"))
        .value
}

/// A camera's choice is the camera lensfun lists, `MAKER MODEL VARIANT MOUNT CROP`.
fn assert_camera(choice: &TextChoice, listed: &[String], at: &str) {
    let [maker, model, variant, mount, crop] = listed else {
        panic!("a camera of five fields: {listed:?}");
    };
    assert_eq!(choice.value, *model, "{at}");
    assert_eq!(choice.group, *maker, "{at}");
    let label = if variant.is_empty() {
        model.clone()
    } else {
        format!("{model} ({variant})")
    };
    assert_eq!(choice.label, label, "{at}");
    assert_eq!(detail(choice, "mount"), mount, "{at}");
    assert_eq!(
        detail(choice, "crop_factor"),
        number(crop).to_string(),
        "{at}"
    );
}

/// A lens's choice is the lens lensfun lists, `MAKER MODEL MOUNTS MINF MAXF MINA MAXA CROP
/// TYPE`.
fn assert_lens(choice: &TextChoice, listed: &[String], at: &str) {
    let [maker, model, mounts, min_f, max_f, min_a, max_a, crop, kind] = listed else {
        panic!("a lens of nine fields: {listed:?}");
    };
    assert_eq!(choice.value, *model, "{at}");
    assert_eq!(choice.label, *model, "{at}");
    assert_eq!(choice.group, *maker, "{at}");
    let range = |min: &str, max: &str| {
        let [min, max] = [number(min), number(max)];
        if min < max {
            format!("{min}-{max}")
        } else {
            min.to_string()
        }
    };
    assert_eq!(detail(choice, "focal_range"), range(min_f, max_f), "{at}");
    assert_eq!(detail(choice, "aperture"), range(min_a, max_a), "{at}");
    assert_eq!(
        detail(choice, "crop_factor"),
        number(crop).to_string(),
        "{at}"
    );
    let kind: usize = kind.parse().unwrap();
    assert_eq!(detail(choice, "type"), TARGET_GEOMS[kind], "{at}");
    assert_eq!(detail(choice, "mounts"), mounts, "{at}");
}

/// Each list entry for entry, in lensfun's order.
fn assert_list(
    choices: &[TextChoice],
    listed: &[&[String]],
    each: fn(&TextChoice, &[String], &str),
    at: &str,
) {
    assert_eq!(choices.len(), listed.len(), "{at}");
    for (index, (choice, listed)) in choices.iter().zip(listed).enumerate() {
        each(choice, listed, &format!("{at}, entry {index}"));
    }
}

fn typed(text: &str) -> Option<&str> {
    (!text.is_empty()).then_some(text)
}

/// The camera lists are darktable's: its find camera for the photo's model, by the model
/// alone, and every camera, or those a typed model finds, over Bayer and X-Trans bodies,
/// interchangeable lenses and fixed ones, models several cameras share, an unknown one,
/// none, and names with white space before them or of white space alone.
#[test]
fn the_camera_lists_are_lensfun_s() {
    let database = database();
    let queries = queries();
    let every = queries_of(&queries, "every_camera");
    let [every] = every[..] else {
        panic!("one every_camera");
    };
    let every = every.answers("all");
    assert_eq!(every.len(), database.cameras().len());
    let cameras = queries_of(&queries, "cameras");
    assert_eq!(cameras.len(), 19);
    for query in cameras {
        let [model, typed_name] = &query.fields[..] else {
            unreachable!()
        };
        let at = format!("{:?}", query.fields);
        let image = image_of("", model, "", [6000, 4000]);
        let choices = text_choices_with(
            Ok(database),
            "camera",
            &params_with(&image, ""),
            &image,
            typed(typed_name),
        )
        .unwrap()
        .expect("the camera's choices");
        assert_list(
            &choices.matches,
            &query.answers("match"),
            assert_camera,
            &at,
        );
        let all = if typed_name.trim().is_empty() {
            every.clone()
        } else {
            query.answers("all")
        };
        assert_list(&choices.all, &all, assert_camera, &at);
    }
}

/// The lens lists are darktable's: its find lens for the photo's lens, or a fixed-lens
/// compact's, on the stored camera, and its lens menu, every lens for that camera, on
/// several mounts and their compatible ones, or none for an unknown camera; and a typed
/// name's lenses on every mount, a name that finds none among them.
#[test]
fn the_lens_lists_are_lensfun_s() {
    let database = database();
    let queries = queries();
    let lenses = queries_of(&queries, "lenses");
    assert_eq!(lenses.len(), 18);
    for query in lenses {
        let [maker, model, lens, camera, typed_name] = &query.fields[..] else {
            unreachable!()
        };
        let at = format!("{:?}", query.fields);
        let image = image_of(maker, model, lens, [6000, 4000]);
        let choices = text_choices_with(
            Ok(database),
            "lens",
            &params_with(&image, camera),
            &image,
            typed(typed_name),
        )
        .unwrap()
        .expect("the lens's choices");
        assert_list(&choices.matches, &query.answers("match"), assert_lens, &at);
        assert_list(&choices.all, &query.answers("all"), assert_lens, &at);
    }
}

/// A camera chosen writes its crop factor, and a lens chosen a prime's focal length and
/// the automatic scale at it, lensfun's as [`assert_scale`] compares it, within Scale's
/// range; nothing for a camera or lens the database lacks. The Sigma 10mm fisheye,
/// stored at 50 mm, has another scale at the stored focal length than at its own, so a
/// scale worked out at the stored one fails.
#[test]
fn a_choice_writes_what_darktable_s_gui_writes() {
    let database = database();
    let queries = queries();
    let cameras = queries_of(&queries, "chosen_camera");
    assert_eq!(cameras.len(), 5);
    for query in cameras {
        let image = image_of("", "", "", [6000, 4000]);
        let params = params_with(&image, &query.fields[0]);
        let writes = text_chosen_with(Ok(database), "camera", &params, &image);
        let expected: Vec<_> = (query.answer("crop").into_iter())
            .map(|crop| ("crop", Value::Float(crop)))
            .collect();
        assert_eq!(writes, expected, "{:?}", query.fields);
    }
    let lenses = queries_of(&queries, "chosen_lens");
    assert_eq!(lenses.len(), 10);
    for query in lenses {
        let [camera, lens, crop, focal, aperture, distance, width, height] = &query.fields[..]
        else {
            unreachable!()
        };
        let image = image_of("", "", "", [number(width) as u32, number(height) as u32]);
        let mut params = params_with(&image, camera);
        params.set("lens", Value::Text(lens.clone()));
        params.set("modify_flags", Value::Choice(ALL));
        params.set("inverse", Value::Choice(CORRECT));
        params.set("target_geom", Value::Choice(RECTILINEAR));
        for (name, value) in [
            ("crop", crop),
            ("focal", focal),
            ("aperture", aperture),
            ("distance", distance),
        ] {
            params.set(name, Value::Float(number(value)));
        }
        let writes = text_chosen_with(Ok(database), "lens", &params, &image);
        let at = format!("{:?}", query.fields);
        let Some(scale) = query.answer("scale") else {
            assert_eq!(writes, [], "{at}");
            continue;
        };
        let focal = query
            .answer("focal")
            .map(|focal| ("focal", Value::Float(focal)));
        let [rest @ .., ("scale", Value::Float(written))] = &writes[..] else {
            panic!("no scale written: {writes:?}, {at}");
        };
        assert_eq!(rest, Vec::from_iter(focal), "{at}");
        assert_scale(*written, scale.clamp(0.1, 2.0), &at);
    }
}

/// The automatic scale `written` is darktable's `expected` bit for bit on macOS, where
/// darktable's values were taken, and within 1e-4 of it elsewhere. Lensfun's Newton search
/// stops within 0.001 of the image's edge, and through a fisheye's projection its sines,
/// cosines and arc tangents come from the platform's maths library, whose last bits
/// differ between macOS and Linux and move where the search stops: by 2e-5 for the Sigma
/// 10mm fisheye. darktable's lensfun moves the same way; 1e-4 is a tenth of the 0.1 %
/// lensfun adds to the scale for its own accuracy.
fn assert_scale(written: f32, expected: f32, at: &str) {
    if Platform::THIS == Platform::Mac {
        assert_eq!(written, expected, "{at}");
    } else {
        let within = (written - expected).abs() <= 1e-4 * expected;
        assert!(within, "scale {written}, darktable's {expected}, {at}");
    }
}

/// Only the camera and the lens have choices; the operation answers for them through
/// its database, and nothing for every other parameter, with the database or without it.
#[test]
fn only_the_camera_and_the_lens_have_choices() {
    let image = image_of(
        "Canon",
        "Canon EOS 40D",
        "Canon EF 100mm f/2.8 Macro USM",
        [3888, 2592],
    );
    let params = params_with(&image, "Canon EOS 40D");
    let missing = Unavailable::Resources("no resources folder".to_owned());
    for param in ["method", "scale", "focal", "target_geom", "v_strength"] {
        assert_eq!(
            LensOperation.text_choices(param, &params, &image, None),
            Ok(None),
            "{param}"
        );
        assert_eq!(
            text_choices_with(Err(&missing), param, &params, &image, None),
            Ok(None)
        );
        assert!(
            LensOperation.text_chosen(param, &params, &image).is_empty(),
            "{param}"
        );
    }
    for param in ["camera", "lens"] {
        let choices = LensOperation.text_choices(param, &params, &image, None);
        assert!(
            choices.is_ok_and(|choices| choices.is_some_and(|choices| !choices.all.is_empty())),
            "{param}"
        );
    }
}

/// Without lensfun's database the lists are refused as unavailable, naming the method and
/// giving the database's reason, the note `database_unavailable`'s words, and a choice
/// writes nothing.
#[test]
fn without_the_database_the_lists_are_unavailable() {
    let image = image_of(
        "Canon",
        "Canon EOS 40D",
        "Canon EF 100mm f/2.8 Macro USM",
        [3888, 2592],
    );
    let params = params_with(&image, "Canon EOS 40D");
    let missing = Unavailable::Missing {
        file: "slr-canon.xml",
        folder: "/nowhere/lensfun".into(),
        reason: "No such file or directory (os error 2)".to_owned(),
    };
    for param in ["camera", "lens"] {
        let refused =
            text_choices_with(Err(&missing), param, &params, &image, Some("EF")).expect_err(param);
        assert_eq!(refused.operation, "lens");
        assert_eq!(refused.what, "the Lensfun method");
        assert_eq!(refused.why, missing.to_string());
        assert!(text_chosen_with(Err(&missing), param, &params, &image).is_empty());
    }
}
