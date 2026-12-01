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

use super::*;
use crate::testing::{WITH_SAMPLE, apply, apply_on, flags, refusal};
use crate::{OPERATIONS, TOOLS};

/// An override of a saved edit whose end lies before its default steps, as `--set`, is a
/// change: it applies the tools the end leaves not applied, as the
/// session's first change there does (decision 78), so `export --set` renders what
/// `edit --set` then `export` would.
#[test]
fn an_override_applies_the_tools_a_saved_end_leaves_out() {
    use apertrust_engine::history::{Clock, Log, MachineId};

    let image = apertrust_tools::testing::image();
    let planned = |edit: &Edit| {
        let bound = edit::instances(edit, OPERATIONS, TOOLS, &image);
        (bound.instances.iter()).any(|i| i.operation.manifest().id == "exposure")
    };
    let at_original = || {
        let mut log = Log::default();
        log.add_defaults(&["exposure"], Clock::at(1, None, MachineId::UNKNOWN));
        log.set_end(0);
        log.fold()
    };
    let mut edit = at_original();
    assert!(!planned(&edit));
    let set = flags(&["exposure.exposure=1"], &[]);
    apply_on(&mut edit, &set, OPERATIONS, TOOLS, &image).unwrap();
    assert!(planned(&edit));
}

/// `--set` refuses a choice's option the photo does not list, after reading every
/// flag, and takes it on a photo that lists it (decision 30): Sample's method lists
/// camera only on a photo that records an exposure bias.
#[test]
fn set_refuses_an_option_the_photo_does_not_list() {
    let camera = flags(&["sample.method=camera"], &[]);
    let mut edit = Edit::default();
    let said = refusal(apply(&mut edit, &camera, OPERATIONS, WITH_SAMPLE));
    assert!(said.contains("this photo does not list camera"), "{said}");
    assert!(edit.is_empty());
    // A flag that cannot be read is refused before any photo, here none.
    let unread = flags(&["sample.method=sepia"], &[]);
    assert!(read_sets(&unread.sets, WITH_SAMPLE).is_err());
    assert!(read_sets(&camera.sets, WITH_SAMPLE).is_ok_and(|s| s[0].is_choice()));
    let mut biased = apertrust_tools::testing::image();
    if let Some(camera) = &mut biased.camera {
        camera.exposure_bias = -0.7;
    }
    apply_on(&mut edit, &camera, OPERATIONS, WITH_SAMPLE, &biased).unwrap();
    assert_eq!(
        edit.tool("sample").unwrap().get("method"),
        Some(&ControlValue::Choice(3))
    );
}
