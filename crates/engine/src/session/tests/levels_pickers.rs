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

//! Levels' pickers through the session (decisions 79 and 150; `docs/tools/levels.md`, The
//! pickers): each reads the shown tab's channel at its instance's place although Levels
//! plans no instance at its defaults, and writes the tab's levels as one step.

use apertrust_color::WorkingProfile;
use apertrust_tools::processing::levels::{self, DEFAULTS, Levels};

use super::*;
use crate::history::{Change, Entry, StepSource};

const TOOLS: &[&dyn ProcessingTool] = &[&Levels];

fn mode(id: &'static str) -> PhotoModeRef {
    PhotoModeRef::Tool {
        tool: "levels",
        mode: id,
    }
}

/// `On` for Levels' picker `id` on the tab `tab`.
fn on(id: &'static str, tab: &'static str) -> Command {
    Command::PhotoMode(PhotoModeCommand::On {
        mode: mode(id),
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: Some(tab),
    })
}

/// `Once` for Levels' picker `id` over the whole photo on the tab `tab`.
fn once(id: &'static str, tab: &'static str) -> Command {
    Command::PhotoMode(PhotoModeCommand::Once {
        mode: mode(id),
        region: Region::Area([0.0, 0.0, 1.0, 1.0]),
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: Some(tab),
    })
}

/// The tab's levels in the open photo's edit.
fn levels_of(driven: &Driven, tab: &str) -> [f32; 3] {
    let open = driven.engine.open.as_ref().unwrap();
    let values = open.edit.tool("levels");
    let get = |point: &str| match values.and_then(|v| v.get(&format!("{tab}_{point}"))) {
        Some(ControlValue::Number(number)) => *number,
        _ => {
            DEFAULTS[["black", "grey", "white"]
                .iter()
                .position(|p| *p == point)
                .unwrap()]
        }
    };
    [get("black"), get("grey"), get("white")]
}

/// How many steps of Levels the open photo's log holds, each with its source.
fn steps(driven: &Driven) -> Vec<StepSource> {
    let open = driven.engine.open.as_ref().unwrap();
    (open.history.log().steps().iter())
        .filter(|step| matches!(&step.change, Change::Entry(Entry::Tool { tool, .. }) if tool == "levels"))
        .map(|step| step.source)
        .collect()
}

/// The tool part of the one reading in `events`: what the tab's channel read.
fn read(events: &[Event]) -> Stats {
    let parts: Vec<Stats> = (events.iter())
        .filter_map(|e| match e {
            Event::Picker {
                reading: Some(reading),
                ..
            } => reading.tool.as_ref()?.input,
            _ => None,
        })
        .collect();
    *parts
        .last()
        .unwrap_or_else(|| panic!("a reading in {events:?}"))
}

/// Levels plans no instance of `rgblevels` while every level is at its default, yet its
/// pickers turn on and read: Black on Luma reads luminance where instance 0 would run, and
/// writes Luma's black by darktable's rule as a step of Levels of source Auto, after the one
/// that turned the tool on.
#[test]
fn a_picker_reads_where_rgblevels_would_run_with_no_instance_planned() {
    let path = scratch("levels-pick-black");
    let mut driven = Driven::new(TOOLS);
    driven.open(&path);
    let open = driven.engine.open.as_ref().unwrap();
    let planned = crate::edit::instances(&open.edit, OPERATIONS, TOOLS, &open.image);
    assert!(
        !planned
            .instances
            .iter()
            .any(|i| i.operation.manifest().id == "rgblevels"),
        "no instance is planned at the defaults"
    );
    let events = driven.run([on("black", "luma")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    let input = read(&picked);
    let luminance = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1];
    let tone: f32 = (0..3).map(|c| luminance[c] * input.mean[c]).sum();
    assert!(
        (input.mean[3] - tone).abs() <= 1e-4 * tone.abs().max(1.0),
        "{input:?}: luminance {tone}"
    );
    // darktable's rule from the defaults, applied to the tone's mean.
    assert_eq!(
        levels_of(&driven, "luma"),
        levels::picked(DEFAULTS, 0, input.mean[3])
    );
    // Turning the tool on is one step, the first reading's pick another, both Auto's.
    assert_eq!(steps(&driven), [StepSource::Auto, StepSource::Auto]);
    remove(&path);
}

/// Whole photo, a one-shot pick over the photo on the Red tab, reads red at instance 1's
/// place and sets Red's black and white to its darkest and brightest and grey halfway, one
/// step; the other tabs stay as they are, and nothing is left on.
#[test]
fn whole_photo_fits_the_shown_tab_in_one_step_and_leaves_nothing_on() {
    let path = scratch("levels-whole-photo");
    let mut driven = Driven::new(TOOLS);
    driven.open(&path);
    let events = driven.run([once("whole_photo", "red")]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let picked = driven.picked();
    let input = read(&picked);
    let want = levels::fitted(input.min[0], input.max[0])
        .unwrap_or_else(|| panic!("the photo's red has a range: {input:?}"));
    assert_ne!(want, DEFAULTS, "the fit changes Red's levels: {input:?}");
    assert_eq!(levels_of(&driven, "red"), want, "{input:?}");
    assert_eq!(levels_of(&driven, "luma"), DEFAULTS);
    assert_eq!(levels_of(&driven, "green"), DEFAULTS);
    assert_eq!(steps(&driven).len(), 1);
    assert!(!driven.engine.pickers.probing());
    remove(&path);
}

/// The picker on Luma, read after it moved Luma's levels: Red's tab reads at instance 1's
/// place, after Luma's instance, which now runs, and its own channel's statistics differ.
#[test]
fn a_pick_on_luma_leaves_the_red_tab_reading_after_lumas_instance() {
    let path = scratch("levels-red-after-luma");
    let mut driven = Driven::new(TOOLS);
    driven.open(&path);
    driven.run([once("whole_photo", "luma")]);
    let luma = read(&driven.picked());
    driven.run([once("whole_photo", "red")]);
    let red = read(&driven.picked());
    // Luma's levels stretched the photo, so red's brightest after them is not what it was.
    let fitted = levels_of(&driven, "luma");
    assert_ne!(fitted, DEFAULTS, "the fit changes Luma's levels: {luma:?}");
    assert!(
        red.max[0] != luma.max[0] || red.min[0] != luma.min[0],
        "{red:?} {luma:?}"
    );
    remove(&path);
}
