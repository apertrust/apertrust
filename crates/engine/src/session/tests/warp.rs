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

//! The warp interpolator setting in the session (decision 123): the client's choice in
//! every plan's image context, from the session's start and each
//! `Command::WarpInterpolator`, a change rendering the frame again.

use apertrust_base::settings::Choice;

use super::*;

/// The open photo's viewport plan.
fn plan(driven: &Driven) -> &crate::pipeline::Plan {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport.pipeline.as_ref().expect("a pipeline").plan()
}

/// The open photo's viewport plan's image context and its operations' keys.
fn planned(driven: &Driven) -> (WarpInterpolator, Vec<u64>) {
    let plan = plan(driven);
    let keys = plan.operations.iter().map(|op| op.key).collect();
    (plan.image.warp_interpolator, keys)
}

/// The open photo's viewport plan's operations, each with its key.
fn keyed(driven: &Driven) -> Vec<(&'static str, u64)> {
    let operations = plan(driven).operations.iter();
    operations.map(|op| (op.id, op.key)).collect()
}

#[test]
fn each_choice_the_session_starts_with_reaches_the_viewport_s_context() {
    let path = scratch("warp-start");
    for &(choice, _) in WarpInterpolator::OPTIONS {
        let view = ViewOptions {
            warp_interpolator: choice,
            ..ViewOptions::default()
        };
        let mut driven = Driven::with(&[&Sample], view);
        let events = driven.open(&path);
        let opened = events.iter().find_map(|event| match event {
            Event::Opened(photo) => Some(photo.image.warp_interpolator),
            _ => None,
        });
        assert_eq!(opened, Some(choice));
        assert_eq!(planned(&driven).0, choice);
    }
    remove(&path);
}

#[test]
fn a_change_re_plans_the_viewport_and_a_plan_with_no_warp_keeps_its_keys() {
    let path = scratch("warp-change");
    let mut driven = Driven::new(&[&Sample]);
    let events = driven.open(&path);
    let before = frame(&driven.gpu, &events);
    let (bicubic, keys) = planned(&driven);
    assert_eq!(bicubic, WarpInterpolator::Bicubic);

    for &(choice, _) in WarpInterpolator::OPTIONS {
        let events = driven.run([Command::WarpInterpolator(choice)]);
        // The same choice renders nothing; another renders the frame, re-planned.
        let rendered = events.iter().any(|e| matches!(e, Event::Frame(_)));
        assert_eq!(rendered, choice != bicubic, "{choice:?}: {events:?}");
        if rendered {
            // No operation of the session warps, so the frame and every key stay.
            assert!(frame(&driven.gpu, &events) == before, "{choice:?}");
        }
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_eq!(planned(&driven), (choice, keys.clone()));
        driven.run([Command::WarpInterpolator(bicubic)]);
    }
    remove(&path);
}

/// With a warp in the plan, Rotate and perspective's rotation, a change moves the keys
/// from the warp on, the operations before it keeping theirs.
#[test]
fn a_change_moves_the_keys_of_a_warp_and_the_operations_after_it_alone() {
    use apertrust_tools::processing::rotate_and_perspective::{ASHIFT, RotateAndPerspective};
    static WARPING: &[&dyn ProcessingTool] = &[&RotateAndPerspective];
    let path = scratch("warp-keys");
    let mut driven = Driven::new(WARPING);
    driven.open(&path);
    let rotate = Command::SetControl {
        tool: ASHIFT.to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(3.0),
        done: true,
    };
    assert!(failures(&driven.run([rotate])).is_empty());
    let bicubic = keyed(&driven);
    let at = bicubic.iter().position(|(id, _)| *id == ASHIFT);
    let at = at.expect("the rotation warps");

    let events = driven.run([Command::WarpInterpolator(WarpInterpolator::Lanczos3)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let lanczos3 = keyed(&driven);
    // The same operations; those before the warp keep their keys, the rest move.
    assert_eq!(lanczos3.len(), bicubic.len());
    assert_eq!(lanczos3[..at], bicubic[..at]);
    for ((id, after), (was, before)) in lanczos3[at..].iter().zip(&bicubic[at..]) {
        assert_eq!(id, was);
        assert_ne!(after, before, "{id}");
    }
    remove(&path);
}

#[test]
fn a_photo_opened_after_a_change_takes_it() {
    let path = scratch("warp-next");
    let mut driven = Driven::new(&[&Sample]);
    // With no photo open, nothing renders; the next photo takes it.
    let events = driven.run([Command::WarpInterpolator(WarpInterpolator::Lanczos3)]);
    assert!(events.is_empty(), "{events:?}");
    driven.open(&path);
    assert_eq!(planned(&driven).0, WarpInterpolator::Lanczos3);
    remove(&path);
}
