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

//! A render's notes through the planner (decision 171): what `prepare` gives reaches the
//! plan's operation, or the plan where it leaves the instance out, and [`Plan::notes`]
//! gives each instance's once, however many tiles prepare it.

use apertrust_plugin::{Format, ImageContext, ImageDesc, Note, NoteKind, Stage};

use super::{RGBA, fake, image, instance, plan, tiled_chain};
use crate::pipeline::{Instance, Limits, Pipe, Plan};

/// A note of `kind`, its id and its text both `id`.
fn note(id: &'static str, kind: NoteKind) -> Note {
    Note {
        id,
        kind,
        text: id.to_owned(),
    }
}

/// Each note of `plan` as its operation, its instance's number and its id.
fn noted(plan: &Plan) -> Vec<(&'static str, u32, &'static str)> {
    (plan.notes().into_iter())
        .map(|(operation, instance, note)| (operation, instance, note.id))
        .collect()
}

#[test]
fn a_note_prepare_gives_reaches_the_plan_once_for_each_instance() {
    let mut exposure = fake("exposure", Stage::CameraRgb, 21.0);
    exposure.notes = vec![
        note("not_applied", NoteKind::NotApplied),
        note("warning", NoteKind::Warning),
    ];
    let tone = fake("tone", Stage::WorkingSpace, 45.0);
    let mut colour = fake("colour", Stage::WorkingSpace, 28.5);
    colour.notes = vec![note("unavailable", NoteKind::Unavailable)];
    // A second instance of exposure, whose notes are its own.
    let second = Instance {
        number: 1,
        ..instance(&exposure)
    };
    let instances = [
        instance(&tone),
        instance(&exposure),
        instance(&colour),
        second,
    ];
    let plan = plan(&instances, &image(), RGBA, Pipe::Export).unwrap();
    // Each in pipeline order, with its operation's planned notes as `prepare` gave them.
    assert_eq!(
        noted(&plan),
        [
            ("exposure", 0, "not_applied"),
            ("exposure", 0, "warning"),
            ("exposure", 1, "not_applied"),
            ("exposure", 1, "warning"),
            ("colour", 0, "unavailable"),
        ]
    );
    let planned = |id, number| {
        let op = (plan.operations.iter())
            .find(|op| op.id == id && op.instance == number)
            .unwrap();
        op.notes.clone()
    };
    assert_eq!(planned("exposure", 0), exposure.notes);
    assert_eq!(planned("colour", 0), colour.notes);
    assert!(planned("tone", 0).is_empty());
}

#[test]
fn a_tiled_plan_gives_each_instance_s_notes_once() {
    let mut chain = tiled_chain();
    // Demosaic runs once a tile, exposure once after the tiles.
    chain[1].notes = vec![note("demosaic_note", NoteKind::Warning)];
    chain[2].notes = vec![note("exposure_note", NoteKind::NotApplied)];
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let image = ImageContext::full(1000, 700);
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let pipe = Pipe::Viewport {
        width: 300,
        height: 200,
    };
    // Demosaic's whole image, 11 MB, binds more than 2 MiB, so it runs in tiles.
    let limits = Limits {
        binding: 2 << 20,
        ..Limits::NONE
    };
    let tiled = super::super::plan(&instances, &image, sensor, pipe, &limits).unwrap();
    let tiles = tiled.tiled.clone().expect("tiled");
    let demosaics = tiled.operations[tiles]
        .iter()
        .filter(|op| op.id == "demosaic")
        .inspect(|op| assert_eq!(op.notes, chain[1].notes))
        .count();
    assert!(demosaics > 1, "{demosaics} tiles");
    let once = [
        ("demosaic", 0, "demosaic_note"),
        ("exposure", 0, "exposure_note"),
    ];
    assert_eq!(noted(&tiled), once);
    // As the untiled plan gives them.
    let untiled = super::super::plan(&instances, &image, sensor, pipe, &Limits::NONE).unwrap();
    assert!(untiled.tiled.is_none());
    assert_eq!(noted(&untiled), once);
}

#[test]
fn an_instance_left_out_of_the_plan_keeps_its_notes() {
    let mut first = fake("first", Stage::CameraRgb, 21.0);
    first.notes = vec![note("first_note", NoteKind::Warning)];
    // It runs no pass and keeps its input, so the plan leaves it out, as the Lensfun
    // method that finds no lens does.
    let mut copies = fake("copies", Stage::WorkingSpace, 28.5);
    copies.copies = true;
    copies.notes = vec![note("not_found", NoteKind::NotApplied)];
    let mut last = fake("last", Stage::WorkingSpace, 45.0);
    last.notes = vec![note("last_note", NoteKind::Warning)];
    let instances = [instance(&first), instance(&copies), instance(&last)];
    let plan = plan(&instances, &image(), RGBA, Pipe::Export).unwrap();
    assert!(plan.operations.iter().all(|op| op.id != "copies"));
    assert_eq!(
        noted(&plan),
        [
            ("first", 0, "first_note"),
            ("copies", 0, "not_found"),
            ("last", 0, "last_note"),
        ]
    );
}

#[test]
fn an_operation_with_no_notes_gives_none() {
    let chain = tiled_chain();
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let image = ImageContext::full(1000, 700);
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let plan = plan(&instances, &image, sensor, Pipe::Export).unwrap();
    assert!(!plan.operations.is_empty());
    assert!(plan.operations.iter().all(|op| op.notes.is_empty()));
    assert!(plan.left_out_notes.is_empty());
    assert!(plan.notes().is_empty());
}
