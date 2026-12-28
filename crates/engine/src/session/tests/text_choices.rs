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

//! A text control's names on request and the follow writes of a name chosen (decision
//! 171), through [`LensNames`], whose camera and lens are Lens correction's Lensfun
//! names: the lists lens gives for the edit as it stands, a choice's writes in the same
//! step, and the refusals.

use apertrust_operations::lens::{self, Lens};
use apertrust_plugin::TextChoices;
use apertrust_tools::processing::lens_correction::Ungated;
use apertrust_tools::testing::LensNames;

use super::*;

/// What [`LensNames`]' `control` chooses from, `typed` the name typed so far.
fn ask(control: &str, typed: Option<&str>) -> Command {
    Command::TextChoices {
        tool: "lens_names".to_owned(),
        control: control.to_owned(),
        typed: typed.map(str::to_owned),
    }
}

/// [`LensNames`]' `control` set to `name`, the change done.
fn choose(control: &str, name: &str) -> Command {
    Command::SetControl {
        tool: "lens_names".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Text(name.to_owned()),
        done: true,
    }
}

/// The one answer in `events`, to the command numbered `command`, for `control`.
fn answer<'e>(
    events: &'e [Event],
    command: u64,
    control: &str,
) -> &'e Result<TextChoices, apertrust_plugin::Unavailable> {
    let mut answers = events.iter().filter_map(|event| match event {
        Event::TextChoices {
            command: c,
            tool,
            control: of,
            choices,
        } if *c == command && tool == "lens_names" && of == control => Some(choices),
        _ => None,
    });
    let answer = answers
        .next()
        .unwrap_or_else(|| panic!("an answer in {events:?}"));
    assert!(answers.next().is_none(), "one answer in {events:?}");
    answer
}

/// lens's parameters on the open photo with `set` over its defaults for the photo.
fn lens_params(driven: &Driven, set: &[(&str, apertrust_plugin::Value)]) -> ParamValues {
    let image = &driven.engine.open.as_ref().unwrap().image;
    let mut params =
        (lens::SCHEMA.resolve_over(&Lens.defaults(image), &ParamValues::new())).unwrap();
    for (param, value) in set {
        params.set(param, value.clone());
    }
    params
}

/// What lens lists for `param` on the open photo with the Lensfun method on `camera`, the
/// camera's name the tool holds, its defaults for the photo for the rest.
fn listed(driven: &Driven, param: &str, camera: &str, typed: Option<&str>) -> TextChoices {
    let params = lens_params(
        driven,
        &[
            ("method", apertrust_plugin::Value::Choice(lens::LENSFUN)),
            ("camera", apertrust_plugin::Value::Text(camera.to_owned())),
        ],
    );
    let image = &driven.engine.open.as_ref().unwrap().image;
    Lens.text_choices(param, &params, image, typed)
        .unwrap()
        .unwrap()
}

/// The synthetic photo, its EXIF naming a Fujifilm X-T5 and its XF18mmF2 R.
fn synthetic_on_an_x_t5(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    let (mut metadata, mosaic) = synthetic(path)?;
    if let Some(camera) = metadata.image.camera.as_mut() {
        camera.exif_lens.maker = "FUJIFILM".to_owned();
        camera.exif_lens.model = "X-T5".to_owned();
        camera.exif_lens.lens = "XF18mmF2 R".to_owned();
    }
    Ok((metadata, mosaic))
}

/// The lists come on request, as lens gives them for the edit as it stands, in the
/// command's number: every camera, the synthetic photo naming none; the lenses for the
/// camera chosen; a typed name's lenses on every mount; with the tool off on a photo
/// naming its camera, lens's defaults for the photo, that camera's matches and its
/// lenses, not the tool's empty names. Asking changes nothing.
#[test]
fn a_text_control_s_names_come_on_request_for_the_edit_as_it_stands() {
    let path = scratch("text-choices");
    let mut driven = Driven::new(&[&LensNames]);
    driven.open(&path);
    let before = driven.engine.applied;
    let events = driven.run([ask("camera", None)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Values(_) | Event::History(_)))
    );
    let cameras = answer(&events, before + 1, "camera").as_ref().unwrap();
    assert!(cameras.matches.is_empty(), "{:?}", cameras.matches);
    assert_eq!(cameras, &listed(&driven, "camera", "", None));
    assert!(cameras.all.len() > 1000, "{}", cameras.all.len());

    // With no camera chosen, the photo naming none, no lens is listed but a typed one.
    let events = driven.run([ask("lens", None), ask("lens", Some("XF18mm"))]);
    let none = answer(&events, before + 2, "lens").as_ref().unwrap();
    assert_eq!(none, &TextChoices::default());
    let typed = answer(&events, before + 3, "lens").as_ref().unwrap();
    assert_eq!(typed, &listed(&driven, "lens", "", Some("XF18mm")));
    assert!(
        typed.all.iter().any(|lens| lens.value == "XF18mmF2 R"),
        "{typed:?}"
    );

    // The camera chosen, its lenses.
    let events = driven.run([choose("camera", "X-T5"), ask("lens", None)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let lenses = answer(&events, before + 5, "lens").as_ref().unwrap();
    assert_eq!(lenses, &listed(&driven, "lens", "X-T5", None));
    assert!(
        lenses.all.iter().any(|lens| lens.value == "XF18mmF2 R"),
        "{lenses:?}"
    );
    assert!(lenses.all.len() < cameras.all.len(), "{}", lenses.all.len());
    driven.writes();
    remove(&path);

    // The tool off on a photo naming its camera and lens: lens's defaults for the photo.
    let path = scratch("text-choices-x-t5");
    driven.engine.load = loading(synthetic_on_an_x_t5);
    driven.open(&path);
    let before = driven.engine.applied;
    let events = driven.run([ask("camera", None), ask("lens", None)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let cameras = answer(&events, before + 1, "camera").as_ref().unwrap();
    assert!(
        cameras.matches.iter().any(|camera| camera.value == "X-T5"),
        "{:?}",
        cameras.matches
    );
    assert_eq!(cameras, &listed(&driven, "camera", "X-T5", None));
    let lenses = answer(&events, before + 2, "lens").as_ref().unwrap();
    assert!(
        lenses.matches.iter().any(|lens| lens.value == "XF18mmF2 R"),
        "{:?}",
        lenses.matches
    );
    assert_eq!(lenses, &listed(&driven, "lens", "X-T5", None));
    driven.writes();
    remove(&path);
}

/// A name chosen writes what lens gives for it, as the controls that own those
/// parameters, in the same change: one step, which one Undo takes back whole.
#[test]
fn a_name_chosen_writes_its_follow_writes_in_the_same_step() {
    let path = scratch("text-chosen");
    let mut driven = Driven::new(&[&LensNames]);
    driven.open(&path);
    let number = |events: &[Event], id: &str| match control(values(events), "lens_names", id) {
        ControlState {
            value: ControlValue::Number(value),
            ..
        } => *value,
        state => panic!("{state:?}"),
    };
    // A camera, its crop factor (`tools/lensfun-dump`'s `chosen_camera X-T5`).
    let events = driven.run([choose("camera", "X-T5")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(number(&events, "crop"), 1.534);
    assert_eq!(history(&events).steps.len(), 1);

    // A prime, its focal length and the automatic scale at it, on this photo's size.
    let events = driven.run([choose("lens", "XF18mmF2 R")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let params = lens_params(
        &driven,
        &[
            ("method", apertrust_plugin::Value::Choice(lens::LENSFUN)),
            ("camera", apertrust_plugin::Value::Text("X-T5".to_owned())),
            (
                "lens",
                apertrust_plugin::Value::Text("XF18mmF2 R".to_owned()),
            ),
            ("crop", apertrust_plugin::Value::Float(1.534)),
        ],
    );
    let image = &driven.engine.open.as_ref().unwrap().image;
    let chosen = Lens.text_chosen("lens", &params, image);
    let scale = chosen.iter().find(|(param, _)| *param == "scale");
    let Some((_, apertrust_plugin::Value::Float(scale))) = scale else {
        panic!("{chosen:?}")
    };
    assert_eq!(number(&events, "focal"), 18.0);
    assert_eq!(number(&events, "scale"), *scale);
    assert_eq!(history(&events).steps.len(), 2);

    // Undo takes the lens back with its writes, the camera's standing.
    let events = driven.run([Command::Undo]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(number(&events, "focal"), 0.0);
    assert_eq!(number(&events, "scale"), 1.0);
    assert_eq!(number(&events, "crop"), 1.534);
    let lens = control(values(&events), "lens_names", "lens");
    assert_eq!(lens.value, ControlValue::Text(String::new()));
    // And then the camera with its crop factor.
    let events = driven.run([Command::Undo]);
    assert_eq!(number(&events, "crop"), 0.0);
    let camera = control(values(&events), "lens_names", "camera");
    assert_eq!(camera.value, ControlValue::Text(String::new()));
    driven.writes();
    remove(&path);
}

/// Lens correction's own Camera model and Lens model, the controls its lens list rows
/// write, give the same follow writes as [`LensNames`]' in the same step: the camera's
/// crop factor, then a prime's focal length and the automatic scale.
#[test]
fn lens_correction_s_camera_and_lens_rows_write_their_follow_writes() {
    let path = scratch("text-chosen-lens-correction");
    let mut driven = Driven::new(&[&Ungated]);
    driven.open(&path);
    let set = |control: &str, value: ControlValue| Command::SetControl {
        tool: "lens_correction".to_owned(),
        control: control.to_owned(),
        value,
        done: true,
    };
    let number = |events: &[Event], id: &str| match control(values(events), "lens_correction", id) {
        ControlState {
            value: ControlValue::Number(value),
            ..
        } => *value,
        state => panic!("{state:?}"),
    };
    // The photo's own method is Lensfun database, as a raw with no corrections' is.
    let events = driven.run([set("camera_model", ControlValue::Text("X-T5".to_owned()))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(number(&events, "crop_factor"), 1.534);
    let events = driven.run([set(
        "lens_model",
        ControlValue::Text("XF18mmF2 R".to_owned()),
    )]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(number(&events, "focal_length"), 18.0);
    assert_ne!(number(&events, "scale"), 0.0);
    // The lens takes its writes back with it, the camera's crop factor standing.
    let events = driven.run([Command::Undo]);
    assert_eq!(number(&events, "focal_length"), 0.0);
    assert_eq!(number(&events, "crop_factor"), 1.534);
    driven.writes();
    remove(&path);
}

/// A control with no choices is refused, as are a control or a tool the session lacks and
/// a request with no photo open.
#[test]
fn a_control_with_no_choices_is_refused() {
    let mut driven = Driven::new(&[&LensNames]);
    let events = driven.run([ask("camera", None)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::NoPhoto]),
        "{events:?}"
    );
    let path = scratch("no-text-choices");
    driven.open(&path);
    let other = Command::TextChoices {
        tool: "nonesuch".to_owned(),
        control: "camera".to_owned(),
        typed: None,
    };
    let events = driven.run([ask("crop", None), ask("aperture", None), other]);
    assert!(
        matches!(
            failures(&events)[..],
            [
                SessionError::NoTextChoices { tool, control },
                SessionError::Edit(EditError::UnknownControl { .. }),
                SessionError::Edit(EditError::UnknownTool(_)),
            ] if tool == "lens_names" && control == "crop"
        ),
        "{events:?}"
    );
    driven.writes();
    remove(&path);
}
