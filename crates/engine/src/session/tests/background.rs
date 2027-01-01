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

//! The rest of a zoomed round run area by area (decision 99; `docs/engine.md`, The zoomed
//! view), with the Colour Equalizer, the first operation that declares a whole-image
//! reach, in areas small enough that the test photos take several. A change gives the
//! interim, then the exact frame from the part's areas; the rest runs at idle turns,
//! giving way to a command, dropped by a newer change, held through a drag and kept
//! through the tool turned off and on. Once complete, a pan anywhere runs no round, its
//! frame a session's whose round ran whole, bit for bit, so every value held is the whole
//! round's.

use super::interim::{
    CENTRE, Case, Tiles, brightness, cases, detail, one_frame, photo_in, reference, rounds,
    session, settle,
};
use super::view::{frame_bytes, kinds, with_overview, zoom};
use super::*;
use crate::session::DetailPending;
use crate::view::ViewScale;

/// The longest side of an area: the photos at 100% take a few a side.
const EDGE: u32 = 16;

/// Where a pan moves the view, past the margin and the part's areas.
const PANNED: [f32; 2] = [0.85, 0.15];

/// The most areas a photo's rest can take.
const MOST: usize = 64;

/// Every photo at 100%, 57% and 50%, upright and turned: the interim's cases in rounds of
/// one tile.
fn table() -> Vec<Case> {
    (cases().into_iter())
        .filter(|case| case.tiles == Tiles::One)
        .collect()
}

/// Each photo at 100%, upright.
fn at_100() -> Vec<Case> {
    (table().into_iter())
        .filter(|case| case.scale == 1.0 && !case.turned)
        .collect()
}

/// A session of `case` at `path`, as the interim's tests make it, whose rounds from here
/// on run in areas of [`EDGE`].
fn by_areas(case: &Case, path: &Path) -> Driven {
    let mut driven = session(case, path, false, None);
    driven.engine.seams.areas.edge = Some(EDGE);
    driven
}

/// A pan of `case`'s view to `centre`.
fn pan(case: &Case, centre: [f32; 2]) -> Command {
    zoom(ViewScale::Factor(case.scale), centre)
}

/// One idle turn's area of the rest, giving way where `waiting` says a command waits.
fn background(driven: &mut Driven, mut waiting: impl FnMut() -> bool) {
    driven.engine.background_round(&mut waiting);
}

/// The rest run at idle turns, nothing waiting, until none is due: how many areas ran.
fn complete(driven: &mut Driven, name: &str) -> usize {
    let start = driven.engine.seams.areas.ran;
    while driven.engine.background_due() {
        background(driven, || false);
        let ran = driven.engine.seams.areas.ran - start;
        assert!(ran <= MOST, "{name}: the rest never ends");
    }
    driven.engine.seams.areas.ran - start
}

/// `change`, done: its interim, then at the next idle turn its exact frame, whose bytes it
/// returns, its part's areas run.
fn exact_after(driven: &mut Driven, change: Command, name: &str) -> Vec<u8> {
    let events = driven.run([change]);
    assert!(failures(&events).is_empty(), "{name}: {events:?}");
    assert!(
        one_frame(&events, name).detail_pending,
        "{name}: the interim"
    );
    assert!(
        !driven.engine.background_due(),
        "{name}: the exact frame first"
    );
    let events = driven.idle_turn();
    let exact = one_frame(&events, name);
    assert!(!exact.detail_pending, "{name}: the exact frame");
    frame_bytes(&driven.gpu, exact)
}

/// [`exact_after`], some areas left to the background.
fn exact_with_rest(driven: &mut Driven, change: Command, name: &str) {
    exact_after(driven, change, name);
    assert!(driven.engine.background_due(), "{name}: the rest left");
}

/// `command`'s frame, and the fitted one after it where it came alone: the detail's bytes.
fn frame_of(driven: &mut Driven, command: Command, name: &str) -> Vec<u8> {
    let events = driven.run([command]);
    assert!(failures(&events).is_empty(), "{name}: {events:?}");
    let (frame, _) = with_overview(driven, &events);
    assert!(!frame.detail_pending, "{name}");
    frame_bytes(&driven.gpu, &frame)
}

/// Once complete, a pan to [`PANNED`]: no round, its frame `expected`.
fn pans_with_no_round(driven: &mut Driven, case: &Case, expected: &[u8], name: &str) {
    assert!(!driven.engine.background_due(), "{name}: complete");
    let ran = rounds(driven);
    let panned = frame_of(driven, pan(case, PANNED), name);
    assert_eq!(
        rounds(driven),
        ran,
        "{name}: a pan once complete runs no round"
    );
    assert!(panned == expected, "{name}: the whole round's values");
}

#[test]
fn a_round_area_by_area_gives_the_exact_frame_and_its_rest_the_whole_rounds_values() {
    // Its exact frame a whole round's session's, bit for bit; its rest run at idle turns,
    // some areas left; then at 100% a pan past them runs no round, its frame that
    // session's too. Below 100% the region and its margin take nearly the whole stage, so
    // a pan renders nothing; there the held values are the engine's tests'
    // (tests/detail.rs).
    for case in table() {
        let name = case.name();
        let path = photo_in("background-rest", case.photo);
        let change = brightness(0.8, true);
        let (_, expected, _) = reference(
            &case,
            "background-rest",
            None,
            std::slice::from_ref(&change),
        );
        let mut driven = by_areas(&case, &path);
        let exact = exact_after(&mut driven, change.clone(), &name);
        assert!(exact == expected, "{name}: the exact frame");
        let areas = complete(&mut driven, &name);
        if case.scale == 1.0 {
            assert!(areas > 0, "{name}: areas left");
            let changes = [change, pan(&case, PANNED)];
            let (_, expected, _) = reference(&case, "background-rest-pan", None, &changes);
            pans_with_no_round(&mut driven, &case, &expected, &name);
        }
        remove(&path);
    }
}

#[test]
fn a_pan_past_the_areas_done_shows_the_interim_then_runs_their_part() {
    // Before the rest has run: the interim at the new region, its areas not done holding
    // the interim's values, then the exact frame there, a round of its part; and back at
    // the view, once complete, no round.
    for case in at_100() {
        let name = case.name();
        let path = photo_in("background-pan", case.photo);
        let change = brightness(0.8, true);
        let panned = [change.clone(), pan(&case, PANNED)];
        let (_, expected, _) = reference(&case, "background-pan", None, &panned);
        let mut driven = by_areas(&case, &path);
        exact_with_rest(&mut driven, change, &name);
        let ran = rounds(&driven);
        let events = driven.run([pan(&case, PANNED)]);
        assert!(
            one_frame(&events, &name).detail_pending,
            "{name}: the interim"
        );
        assert_eq!(rounds(&driven), ran, "{name}: no round before it");
        let events = driven.idle_turn();
        let exact = one_frame(&events, &name);
        assert!(!exact.detail_pending, "{name}");
        assert_eq!(rounds(&driven), ran + 1, "{name}: the part's round");
        assert!(frame_bytes(&driven.gpu, exact) == expected, "{name}");
        complete(&mut driven, &name);
        let mut back = panned.to_vec();
        back.push(pan(&case, CENTRE));
        let (_, expected_back, _) = reference(&case, "background-pan-back", None, &back);
        let ran = rounds(&driven);
        let frame = frame_of(&mut driven, pan(&case, CENTRE), &name);
        assert_eq!(rounds(&driven), ran, "{name}: back at the view, no round");
        assert!(frame == expected_back, "{name}: back at the view");
        remove(&path);
    }
}

#[test]
fn the_rest_gives_way_to_a_command_and_runs_its_area_again() {
    // A command waiting before an area's first chunk, then one after its first: the area
    // left undone each time, so the rest takes as many areas as without, and its values
    // are the whole round's.
    for case in at_100() {
        let name = case.name();
        let path = photo_in("background-way", case.photo);
        let change = brightness(0.8, true);
        let changes = [change.clone(), pan(&case, PANNED)];
        let (_, expected, _) = reference(&case, "background-way", None, &changes);
        let mut alone = by_areas(&case, &path);
        exact_with_rest(&mut alone, change.clone(), &name);
        let areas = complete(&mut alone, &name);
        drop(alone);
        remove(&path);
        let mut driven = by_areas(&case, &path);
        exact_with_rest(&mut driven, change, &name);
        background(&mut driven, || true);
        let mut asked = 0;
        background(&mut driven, || {
            asked += 1;
            asked > 1
        });
        assert_eq!(driven.engine.seams.areas.gave_way, 2, "{name}");
        assert_eq!(driven.engine.seams.areas.ran, 0, "{name}: none done");
        assert!(driven.engine.background_due(), "{name}");
        assert_eq!(
            complete(&mut driven, &name),
            areas,
            "{name}: each area again"
        );
        pans_with_no_round(&mut driven, &case, &expected, &name);
        remove(&path);
    }
}

#[test]
fn a_newer_change_drops_the_unfinished_rest() {
    // An area of the first change's rest, then a second change: its own part and rest,
    // none of the first's areas counted done, so its values are the whole round's.
    for case in at_100() {
        let name = case.name();
        let path = photo_in("background-newer", case.photo);
        let (first, second) = (brightness(0.8, true), brightness(0.6, true));
        let changes = [first.clone(), second.clone(), pan(&case, PANNED)];
        let (_, expected, _) = reference(&case, "background-newer", None, &changes);
        let mut driven = by_areas(&case, &path);
        exact_with_rest(&mut driven, first, &name);
        background(&mut driven, || false);
        assert_eq!(driven.engine.seams.areas.ran, 1, "{name}");
        exact_after(&mut driven, second, &name);
        complete(&mut driven, &name);
        pans_with_no_round(&mut driven, &case, &expected, &name);
        remove(&path);
    }
}

#[test]
fn a_change_at_fit_holds_the_rest_until_the_next_zoom() {
    // The first change's rest left, then Fit: the detail kept, not shown, its pass due no
    // more, and a second change there leaves it so. Back at 100% the second change's own
    // round, its rest complete and its values the whole round's.
    for case in at_100() {
        let name = case.name();
        let path = photo_in("background-fit", case.photo);
        let (first, second) = (brightness(0.8, true), brightness(0.6, true));
        let fit = zoom(ViewScale::Fit, CENTRE);
        let back = pan(&case, CENTRE);
        // The same edit and view, reached without going to Fit.
        let changes = [first.clone(), second.clone(), pan(&case, PANNED)];
        let (_, expected, _) = reference(&case, "background-fit", None, &changes);
        let mut driven = by_areas(&case, &path);
        exact_with_rest(&mut driven, first, &name);
        for command in [fit, second] {
            let events = driven.run([command]);
            assert!(failures(&events).is_empty(), "{name}: {events:?}");
            settle(&mut driven);
            assert!(!driven.engine.background_due(), "{name}: at Fit");
        }
        let ran = driven.engine.seams.areas.ran;
        exact_after(&mut driven, back, &name);
        assert_eq!(
            driven.engine.seams.areas.ran, ran,
            "{name}: none ran at Fit"
        );
        complete(&mut driven, &name);
        pans_with_no_round(&mut driven, &case, &expected, &name);
        remove(&path);
    }
}

#[test]
fn a_drag_holds_the_rest_until_its_release() {
    // A drag's step: the fitted frame, the detail pending, no area run at its idle turns;
    // the release: its interim, its exact frame, then its rest.
    for case in at_100() {
        let name = case.name();
        let path = photo_in("background-drag", case.photo);
        let changes = [brightness(0.7, true), pan(&case, PANNED)];
        let (_, expected, _) = reference(&case, "background-drag", None, &changes);
        let mut driven = by_areas(&case, &path);
        exact_with_rest(&mut driven, brightness(0.8, true), &name);
        let events = driven.run([brightness(0.7, false)]);
        assert!(one_frame(&events, &name).detail_pending, "{name}: the step");
        assert_eq!(
            detail(&mut driven).pending,
            Some(DetailPending::Drag),
            "{name}"
        );
        assert!(!driven.engine.background_due(), "{name}: held in the drag");
        background(&mut driven, || false);
        assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{name}");
        assert_eq!(driven.engine.seams.areas.ran, 0, "{name}");
        exact_after(&mut driven, brightness(0.7, true), &name);
        complete(&mut driven, &name);
        pans_with_no_round(&mut driven, &case, &expected, &name);
        remove(&path);
    }
}

#[test]
fn turning_the_tool_off_and_on_keeps_the_areas_done() {
    // Off: nothing due. On again: its part done, no round, the exact frame at once; then
    // the rest, from the areas not done, the one done before the toggle among them, so it
    // takes one area fewer than without the toggle, its values the whole round's.
    for case in at_100() {
        let name = case.name();
        let path = photo_in("background-toggle", case.photo);
        let change = brightness(0.8, true);
        let changes = [change.clone(), pan(&case, PANNED)];
        let (_, expected, _) = reference(&case, "background-toggle", None, &changes);
        let mut alone = by_areas(&case, &path);
        exact_with_rest(&mut alone, change.clone(), &name);
        let areas = complete(&mut alone, &name);
        drop(alone);
        remove(&path);
        let mut driven = by_areas(&case, &path);
        exact_with_rest(&mut driven, change, &name);
        background(&mut driven, || false);
        let enable = |on| Command::Enable {
            tool: "colour_equalizer".to_owned(),
            on,
        };
        frame_of(&mut driven, enable(false), &name);
        settle(&mut driven);
        assert!(!driven.engine.background_due(), "{name}: off");
        let ran = rounds(&driven);
        frame_of(&mut driven, enable(true), &name);
        assert_eq!(rounds(&driven), ran, "{name}: its part parked");
        assert!(driven.engine.background_due(), "{name}: on, the rest left");
        assert_eq!(
            complete(&mut driven, &name),
            areas - 1,
            "{name}: the area done before the toggle kept"
        );
        pans_with_no_round(&mut driven, &case, &expected, &name);
        remove(&path);
    }
}

#[test]
fn a_scale_change_runs_a_round_of_its_own_and_drops_the_rest_before() {
    // An area of the rest at 100%, then 57%: a round of its own there, its interim then
    // its exact frame a whole round's session's, and a rest of as many areas as a session
    // at 57% from the start takes, none of 100%'s carried on. On these photos that is
    // none, the region and its margin at 57% taking every area.
    for case in at_100() {
        let name = case.name();
        let path = photo_in("background-scale", case.photo);
        let change = brightness(0.8, true);
        let at_57 = zoom(ViewScale::Factor(0.57), CENTRE);
        let changes = [change.clone(), at_57.clone()];
        let (_, expected, _) = reference(&case, "background-scale", None, &changes);
        let start = Case {
            scale: 0.57,
            ..case
        };
        let mut from_57 = by_areas(&start, &path);
        exact_after(&mut from_57, change.clone(), &name);
        let areas = complete(&mut from_57, &name);
        drop(from_57);
        remove(&path);
        let mut driven = by_areas(&case, &path);
        exact_with_rest(&mut driven, change, &name);
        background(&mut driven, || false);
        let ran = rounds(&driven);
        let exact = exact_after(&mut driven, at_57, &name);
        assert_eq!(rounds(&driven), ran + 1, "{name}: a round at 57%");
        assert!(exact == expected, "{name}: the exact frame");
        assert_eq!(
            complete(&mut driven, &name),
            areas,
            "{name}: a rest of its own"
        );
        remove(&path);
    }
}
