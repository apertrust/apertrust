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

//! Lens Correction's six warning lines (`docs/tools/lens-correction.md`, States; decision
//! 171), through the app's frame (decision 120): each note of the values report draws the
//! line of its id, under the row it is about, one line at a time, its words the row's
//! sign and words and its tooltip the reason, and screen readers hear a line as it begins
//! as an assertive live region of its own, once. The session is recorded, and reports the notes as
//! the real one does: each in the tool's state, turning on the warning of its id.

use apertrust_plugin::{Note, NoteKind};

use super::lens_bench::{lens_bench_of, values};
use super::*;

/// The six notes with the words of their line and its reason, in en-GB.
const LINES: [(&str, &str, &str); 6] = [
    (
        "database_unavailable",
        "Lens profiles aren’t available in this installation.",
        "Lensfun’s database can’t be read in this installation, so Lensfun database corrects nothing. The manual vignette correction still applies.",
    ),
    (
        "camera_not_detected",
        "Camera not detected: choose it from the list",
        "The photo’s metadata doesn’t name its camera. Choose it from Camera model’s list; nothing is corrected until then.",
    ),
    (
        "camera_not_found",
        "Camera not in the Lensfun database",
        "The photo’s camera isn’t in the Lensfun database. Choose your camera from Camera model’s list.",
    ),
    (
        "lens_not_detected",
        "Lens not detected: choose it from the list",
        "The photo’s metadata doesn’t name its lens. Choose it from Lens model’s list, then type its focal length and aperture.",
    ),
    (
        "lens_not_found",
        "Lens not in the Lensfun database",
        "The photo’s lens isn’t in the Lensfun database for this camera. Choose your lens from Lens model’s list.",
    ),
    (
        "shading_overcorrected",
        "Vignetting may be overcorrected",
        "The camera’s shading compensation already corrected vignetting in the raw data, and Lensfun corrects it again on top of that, possibly brightening the corners. Leave vignetting out of the corrections, or turn shading compensation off in the camera for future shots.",
    ),
];

/// What the session reports with `notes` among its kinds' own: each note in the tool's state
/// and the warning of its id on.
fn reported(through: u64, notes: &[&'static str]) -> Values {
    let mut values = values(through, "X-T3", "XF16-55mmF2.8 R LM WR", &[]);
    let state = &mut values.tools[0];
    for &id in notes {
        let kind = match id {
            "shading_overcorrected" => NoteKind::Warning,
            "database_unavailable" => NoteKind::Unavailable,
            _ => NoteKind::NotApplied,
        };
        state.notes.push(Note {
            id,
            kind,
            text: id.to_owned(),
        });
        for warning in state.warnings.iter_mut().filter(|w| w.id == id) {
            warning.on = true;
        }
    }
    values
}

/// The bench on the Lensfun method, the session reporting `notes`.
fn bench_with(notes: &'static [&'static str]) -> Harness<'static, Bench> {
    lens_bench_of(move |through| reported(through, notes))
}

/// The session reports `notes` anew, as it does after every change.
fn report(harness: &mut Harness<'static, Bench>, notes: &[&'static str]) {
    let through = harness.state().record.count();
    harness
        .state()
        .queue(Event::Values(reported(through, notes)));
    harness.run();
}

/// The warning lines drawn: the labels whose words are one of the six's.
fn drawn(harness: &Harness<'static, Bench>) -> Vec<&'static str> {
    LINES
        .iter()
        .filter(|(_, words, _)| {
            harness
                .query_by_role_and_label(Role::Label, words)
                .is_some()
        })
        .map(|(id, ..)| *id)
        .collect()
}

fn line<'a>(harness: &'a Harness<'static, Bench>, words: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Label, words)
}

/// The live regions that say a warning: the assertive labels, with their descriptions.
fn heard(harness: &Harness<'static, Bench>) -> Vec<(String, Option<String>)> {
    harness
        .query_all_by_role(Role::Label)
        .filter(|node| {
            node.accesskit_node().data().live() == Some(egui::accesskit::Live::Assertive)
        })
        .filter_map(|node| {
            Some((
                node.accesskit_node().value()?.to_string(),
                node.accesskit_node().description(),
            ))
        })
        .collect()
}

/// With no note, no line is drawn: the tool's page shows nothing of the six.
#[test]
fn no_line_is_drawn_while_no_note_is_on() {
    let harness = bench_with(&[]);
    assert_eq!(drawn(&harness), Vec::<&str>::new());
    assert_eq!(heard(&harness), []);
}

/// Each note draws its line, and only its line: the words with the warning sign, the reason
/// its description.
#[test]
fn each_note_draws_the_line_of_its_id_and_no_other() {
    for (id, words, reason) in LINES {
        let notes: &'static [&'static str] = Box::leak(vec![id].into_boxed_slice());
        let harness = bench_with(notes);
        assert_eq!(drawn(&harness), [id], "{id}");
        // Said as it begins, an assertive live label with the reason for its description.
        assert_eq!(
            heard(&harness),
            [(words.to_owned(), Some(reason.to_owned()))],
            "{id}"
        );
        assert_eq!(
            line(&harness, words)
                .accesskit_node()
                .description()
                .as_deref(),
            Some(reason),
            "{id}"
        );
    }
}

/// The lines about the camera and the lens, and that the database is unavailable, are under
/// Lens model, before the fields line; the shading warning is under Corrections, before
/// Camera model.
#[test]
fn the_lines_are_under_the_row_they_are_about() {
    let top = |harness: &Harness<'static, Bench>, name: &str, role| {
        harness.get_by_role_and_label(role, name).rect().min.y
    };
    for (id, words, _) in LINES {
        let notes: &'static [&'static str] = Box::leak(vec![id].into_boxed_slice());
        let harness = bench_with(notes);
        let at = line(&harness, words).rect().min.y;
        let corrections = top(&harness, "Corrections", Role::ComboBox);
        let camera = top(&harness, "Camera model", Role::ComboBox);
        let lens = top(&harness, "Lens model", Role::ComboBox);
        let fields = top(&harness, "Focal length, in mm", Role::TextInput);
        if id == "shading_overcorrected" {
            assert!(
                corrections < at && at < camera,
                "{id}: {corrections} {at} {camera}"
            );
        } else {
            assert!(lens < at && at < fields, "{id}: {lens} {at} {fields}");
        }
    }
}

/// One warning line shows at a time under Lens model: of notes that are on together, the
/// first of the line's order, the database's before the camera's and the camera's before the
/// lens'; the shading warning is a line of its own.
#[test]
fn one_line_shows_at_a_time_under_lens_model() {
    for (notes, shown) in [
        (
            &["lens_not_found", "camera_not_found"][..],
            &["camera_not_found"][..],
        ),
        (
            &["lens_not_detected", "lens_not_found"],
            &["lens_not_detected"],
        ),
        (
            &["camera_not_found", "database_unavailable"],
            &["database_unavailable"],
        ),
        (
            &["camera_not_detected", "camera_not_found"],
            &["camera_not_detected"],
        ),
        // The shading warning is the other line's, so both show with it.
        (
            &["lens_not_found", "shading_overcorrected"],
            &["shading_overcorrected", "lens_not_found"],
        ),
    ] {
        let notes: &'static [&'static str] = Box::leak(notes.to_vec().into_boxed_slice());
        let harness = bench_with(notes);
        let mut found = drawn(&harness);
        let mut expected = shown.to_vec();
        found.sort_unstable();
        expected.sort_unstable();
        assert_eq!(found, expected, "{notes:?}");
    }
}

/// A line is an assertive live region as it begins, its reason the description: the same
/// node while it stands, so it is said once; gone as the line goes, and a new node as it
/// begins again; another line beginning is its own.
#[test]
fn a_line_is_an_assertive_live_region_said_once_as_it_begins() {
    let mut harness = bench_with(&[]);
    assert_eq!(heard(&harness), []);
    let (_, camera, camera_reason) = LINES[2];
    let (_, lens, lens_reason) = LINES[4];
    report(&mut harness, &["camera_not_found"]);
    let said = |words: &str, reason: &str| (words.to_owned(), Some(reason.to_owned()));
    assert_eq!(heard(&harness), [said(camera, camera_reason)]);
    // It stands over more frames: the one node, so it is not said anew.
    let node = line(&harness, camera).accesskit_node().id();
    harness.run();
    harness.run();
    assert_eq!(heard(&harness), [said(camera, camera_reason)]);
    assert_eq!(line(&harness, camera).accesskit_node().id(), node);
    // The line goes: nothing is heard, nothing drawn.
    report(&mut harness, &[]);
    assert_eq!(heard(&harness), []);
    assert_eq!(drawn(&harness), Vec::<&str>::new());
    // It begins again: heard again. Another line replaces it: that one is heard.
    report(&mut harness, &["camera_not_found"]);
    assert_eq!(heard(&harness), [said(camera, camera_reason)]);
    report(&mut harness, &["lens_not_found"]);
    assert_eq!(heard(&harness), [said(lens, lens_reason)]);
}
