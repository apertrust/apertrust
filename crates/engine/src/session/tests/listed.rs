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

//! A preset row's options the photo lists (decision 27; `docs/engine.md`, A photo's
//! options), through [`Sample`]'s look: on a photo that records its ISO, `auto`, labelled
//! with the ISO the brightness makes of it, which writes grain alone, and two profiles by
//! their names.

use std::collections::BTreeSet;

use apertrust_tools::{Controls, Setting};

use super::*;

/// What [`Sample`]'s look lists on a photo of ISO `iso` at a brightness of `ev`.
fn sample_listed(iso: i64, ev: f32) -> Vec<Listed> {
    let made = (iso as f32 * ev.exp2()).round() as i64;
    vec![
        Listed {
            id: "auto".to_owned(),
            label: ListedLabel::Message {
                id: "iso",
                args: vec![("iso", made)],
            },
        },
        Listed {
            id: "profile-0".to_owned(),
            label: ListedLabel::Text("Fine (ISO 400)".to_owned()),
        },
        Listed {
            id: "profile-1".to_owned(),
            label: ListedLabel::Text("Coarse (ISO 3200)".to_owned()),
        },
    ]
}

/// The steps of the open photo's history.
fn steps(driven: &Driven) -> usize {
    let open = driven.engine.open.as_ref().expect("the photo is open");
    open.history.log().steps().len()
}

#[test]
fn preset_state_lists_the_photos_entries_as_it_opens() {
    let path = scratch("listed-open").with_file_name("iso.ARW");
    let mut driven = Driven::new(&[&Sample]);
    let opened = driven.open(&path);
    let look = look(values(&opened));
    assert_eq!(look.listed, sample_listed(1600, 0.0));
    // Over them, the heading the tool gives, which the photo's camera decides.
    let camera = &driven.engine.open.as_ref().expect("open").image.camera;
    let camera = camera.as_ref().expect("a raw's");
    assert_eq!(
        look.heading,
        Some(format!("{} {}", camera.make, camera.model))
    );
    // Its own options first, as ever.
    assert_eq!(look.available, ["untouched", "grainy"]);
    assert_eq!(look.matching.as_deref(), Some("untouched"));
    remove(&path);
    // A photo that records no ISO lists none.
    let path = scratch("listed-none");
    let opened = driven.open(&path);
    assert!(self::look(values(&opened)).listed.is_empty());
    assert_eq!(self::look(values(&opened)).heading, None);
    remove(&path);
}

#[test]
fn a_listed_option_applies_as_one_step() {
    let path = scratch("listed-apply").with_file_name("iso.ARW");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    let grain_before = control(values(&events), "sample", "grain").value.clone();
    let before = steps(&driven);
    // Both applied at one instant, within the merge window however slow the runner.
    let at = Instant::now();
    let events = driven.run_at(at, [apply("profile-1")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let applied = values(&events);
    for (id, value) in [
        ("grain", ControlValue::Number(40.0)),
        ("size", ControlValue::Choice(2)),
    ] {
        let shown = control(applied, "sample", id);
        assert_eq!(
            (&shown.value, shown.mark),
            (&value, Some(Mark::Kept)),
            "{id}"
        );
    }
    // A control the option does not write keeps its value.
    let brightness = control(applied, "sample", "brightness");
    assert_eq!(brightness.value, ControlValue::Number(0.5));
    assert_eq!(steps(&driven), before + 1);
    // `auto` writes grain alone, the ISO over 100: the size stays coarse.
    let events = driven.run_at(at, [apply("auto")]);
    let applied = values(&events);
    let grain = control(applied, "sample", "grain");
    assert_eq!(grain.value, ControlValue::Number(16.0));
    assert_eq!(
        control(applied, "sample", "size").value,
        ControlValue::Choice(2)
    );
    // Merged into the step before, the same row's (docs/history.md, Merging consecutive
    // changes), so one Undo takes both back, the brightness kept.
    assert_eq!(steps(&driven), before + 1);
    let events = driven.run([Command::Undo]);
    let undone = values(&events);
    assert_eq!(control(undone, "sample", "grain").value, grain_before);
    let brightness = control(undone, "sample", "brightness");
    assert_eq!(brightness.value, ControlValue::Number(0.5));
    driven.writes();
    remove(&path);
}

#[test]
fn an_option_the_photo_does_not_list_is_refused() {
    let path = scratch("listed-refused");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let before = edit(&driven);
    // A photo that records no ISO lists none; one that does, not `profile-2`.
    let events = driven.run([apply("profile-0")]);
    assert!(
        matches!(
            &failures(&events)[..],
            [SessionError::Edit(EditError::NotListed { tool: "sample", control: "look", option })]
                if option == "profile-0"
        ),
        "{events:?}"
    );
    assert_eq!(edit(&driven), before);
    remove(&path);
    let path = scratch("listed-refused-iso").with_file_name("iso.ARW");
    driven.open(&path);
    let before = edit(&driven);
    let events = driven.run([apply("profile-2")]);
    assert!(
        matches!(
            &failures(&events)[..],
            [SessionError::Edit(EditError::NotListed { option, .. })] if option == "profile-2"
        ),
        "{events:?}"
    );
    assert_eq!(edit(&driven), before);
    remove(&path);
}

#[test]
fn a_label_that_follows_a_control_is_listed_again_after_its_change() {
    let path = scratch("listed-relabelled").with_file_name("iso.ARW");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([set("brightness", ControlValue::Number(1.0), true)]);
    let listed = &look(values(&events)).listed;
    assert_eq!(*listed, sample_listed(1600, 1.0));
    // The ids are the same; only the automatic entry's ISO follows.
    let ids: Vec<&str> = listed.iter().map(|listed| listed.id.as_str()).collect();
    assert_eq!(ids, ["auto", "profile-0", "profile-1"]);
    driven.writes();
    remove(&path);
}

#[test]
fn matching_names_a_listed_option() {
    let path = scratch("listed-matching").with_file_name("iso.ARW");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let events = driven.run([apply("profile-0")]);
    assert_eq!(look(values(&events)).matching.as_deref(), Some("profile-0"));
    // `auto` matches on its grain alone, whatever the size.
    let events = driven.run([set("grain", ControlValue::Number(16.0), true)]);
    assert_eq!(look(values(&events)).matching.as_deref(), Some("auto"));
    // Off every option, Custom.
    let events = driven.run([set("grain", ControlValue::Number(17.0), true)]);
    assert_eq!(look(values(&events)).matching, None);
    driven.writes();
    remove(&path);
}

/// [`Sample`], but its listing panics.
struct Unlisting;

impl ProcessingTool for Unlisting {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        Sample.preset(preset, option, image)
    }

    fn listed(&self, _: &str, _: &Controls, _: &ImageContext) -> Vec<Listed> {
        panic!("a bug in the listing");
    }
}

#[test]
fn a_panicking_listed_lists_nothing_with_a_warning() {
    let path = scratch("listed-panics").with_file_name("iso.ARW");
    let mut driven = Driven::new(&[&Unlisting]);
    let opened = driven.open(&path);
    let state = PresetState {
        preset: "look",
        matching: None,
        available: Vec::new(),
        listed: Vec::new(),
        custom: None,
        heading: None,
        listed_unavailable: Vec::new(),
    };
    assert_eq!(*look(values(&opened)), state);
    let events = driven.run([
        apply("auto"),
        set("grain", ControlValue::Number(20.0), true),
    ]);
    assert!(
        matches!(
            &failures(&events)[..],
            [SessionError::Edit(EditError::PresetFailed { option, message, .. })]
                if option == "auto" && message == "a bug in the listing"
        ),
        "{events:?}"
    );
    // The photo stays open, and the rest of the edit renders.
    assert!(events.iter().any(|e| matches!(e, Event::Frame(_))));
    // Warned of once for the photo, though the values were reported twice.
    let open = driven.engine.open.as_ref().expect("the photo is open");
    assert_eq!(open.failed.presets, BTreeSet::from(["sample"]));
    driven.writes();
    remove(&path);
}
