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

//! The Default tone mapper in the session (decision 142): a photo with no edit starts on
//! the method the session was given, as it starts and by each `Command::ToneMapper`, its
//! default steps recording it, so an edit made keeps its method whatever the setting says
//! later; an edit holding no method stays AgX's.

use apertrust_tools::processing::dynamic_range::{DYNAMIC_RANGE, DynamicRange, METHOD, chosen};
use apertrust_tools::processing::exposure::Exposure;

use super::*;
use crate::history;

/// Exposure, to change, and Dynamic range.
const BOTH: &[&dyn ProcessingTool] = &[&Exposure, &DynamicRange];

/// The open photo's method, by its operation's id.
fn method(driven: &Driven) -> &'static str {
    chosen(
        edit(driven)
            .tool(DYNAMIC_RANGE)
            .and_then(|values| values.choice(METHOD)),
    )
}

/// The operations the open photo's edit plans, in order.
fn planned(driven: &Driven) -> Vec<&'static str> {
    let open = driven.engine.open.as_ref().unwrap();
    let bound = crate::edit::instances(&open.edit, OPERATIONS, BOTH, &open.image);
    (bound.instances.iter())
        .map(|instance| instance.operation.manifest().id)
        .collect()
}

/// A completed change of Exposure, which writes the edit.
fn brighter() -> Command {
    Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    }
}

/// A session given Sigmoid opens a photo with no edit on it, its default step of Dynamic
/// range holding it, and plans `sigmoid`, not `agx`. Its edit, written with the first
/// change, keeps Sigmoid once the setting is back on AgX, reopened too; another photo with
/// no edit then starts on AgX.
#[test]
fn a_new_photo_starts_on_the_setting_s_method_and_its_edit_keeps_it() {
    let path = scratch("tone-mapper-new");
    let other = scratch("tone-mapper-other");
    let view = ViewOptions {
        tone_mapper: Method::Sigmoid,
        ..ViewOptions::default()
    };
    let mut driven = Driven::with(BOTH, view);
    let opened = driven.open(&path);
    assert_eq!(method(&driven), "sigmoid");
    let steps = &history(&opened).steps;
    assert!(steps.iter().all(|step| step.source == StepSource::Default));
    let open = driven.engine.open.as_ref().unwrap();
    let held = open.history.log().steps().iter().find_map(|step| {
        (step.change.entries().iter()).find_map(|entry| match entry {
            history::Entry::Tool { tool, values } if tool == DYNAMIC_RANGE => Some(values.clone()),
            history::Entry::Tool { .. } | history::Entry::Operation { .. } => None,
        })
    });
    assert_eq!(held, Some(Method::Sigmoid.values()));
    let operations = planned(&driven);
    assert!(operations.contains(&"sigmoid"), "{operations:?}");
    assert!(!operations.contains(&"agx"), "{operations:?}");

    driven.run([brighter()]);
    driven.writes();
    driven.run([Command::ToneMapper(Method::Agx)]);
    assert_eq!(
        method(&driven),
        "sigmoid",
        "the photo open keeps its method"
    );
    driven.open(&other);
    assert_eq!(method(&driven), "agx");
    driven.open(&path);
    assert_eq!(method(&driven), "sigmoid");
    assert!(planned(&driven).contains(&"sigmoid"));
    remove(&path);
    remove(&other);
}

/// An edit holding no method, written before the setting chose Sigmoid, stays AgX's in a
/// session given Sigmoid.
#[test]
fn an_edit_holding_no_method_stays_agx_s() {
    let path = scratch("tone-mapper-existing");
    let mut driven = Driven::new(BOTH);
    driven.open(&path);
    driven.run([brighter()]);
    driven.writes();
    assert!(edit(&driven).tool(DYNAMIC_RANGE).is_none());

    let view = ViewOptions {
        tone_mapper: Method::Sigmoid,
        ..ViewOptions::default()
    };
    let mut sigmoid = Driven::with(BOTH, view);
    sigmoid.open(&path);
    assert_eq!(method(&sigmoid), "agx");
    let operations = planned(&sigmoid);
    assert!(operations.contains(&"agx"), "{operations:?}");
    assert!(!operations.contains(&"sigmoid"), "{operations:?}");
    remove(&path);
}
