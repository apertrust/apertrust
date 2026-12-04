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

use egui::{Modifiers, pos2};

use super::*;

const DIST: f32 = 6.0;
const DURATION: f64 = 0.8;

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// `state` after `events` at `time`, a finger on the screen while `touching`, its pass's
/// own first cleared, as each pass begins.
fn follow(state: &mut State, events: &[Event], time: f64, touching: bool) -> Pass {
    state.pass = Pass::default();
    state.follow(events, time, DIST, DURATION, touching);
    state.pass.clone()
}

/// Decision 94: the place's menu first, then the control's own gesture, then its tooltip.
#[test]
fn a_long_press_opens_the_menu_else_the_control_s_own_gesture_else_its_tooltip() {
    let cases = [
        (true, true, LongPress::Menu),
        (true, false, LongPress::Menu),
        (false, true, LongPress::Own),
        (false, false, LongPress::Tip),
    ];
    for (menu, own, expected) in cases {
        assert_eq!(LongPress::of(menu, own), expected, "{menu} {own}");
    }
}

/// A finger held still past egui's click duration is a long press once, where it went
/// down; held on, or let go after, no tap.
#[test]
fn a_finger_held_still_is_a_long_press_once() {
    let at = pos2(10.0, 10.0);
    let mut state = State::default();
    assert_eq!(
        follow(&mut state, &[button(at, true)], 0.0, true).long,
        None
    );
    assert_eq!(follow(&mut state, &[], 0.5, true).long, None);
    assert_eq!(follow(&mut state, &[], 0.9, true).long, Some(at));
    assert_eq!(follow(&mut state, &[], 1.2, true).long, None, "once");
    let up = follow(&mut state, &[button(at, false)], 1.3, false);
    assert_eq!((up.long, up.tap), (None, None));
}

/// A press that moves farther than a tap may, or a mouse's held with no finger on the
/// screen, is no long press.
#[test]
fn a_moved_press_or_a_mouse_s_is_no_long_press() {
    let at = pos2(10.0, 10.0);
    let mut state = State::default();
    let moved = [button(at, true), Event::PointerMoved(pos2(20.0, 10.0))];
    follow(&mut state, &moved, 0.0, true);
    assert_eq!(follow(&mut state, &[], 1.0, true).long, None);

    let mut state = State::default();
    follow(&mut state, &[button(at, true)], 0.0, false);
    assert_eq!(follow(&mut state, &[], 1.0, false).long, None);
}

/// A press let go within the click's duration and distance is a tap where it went up.
#[test]
fn a_quick_press_is_a_tap() {
    let at = pos2(10.0, 10.0);
    let mut state = State::default();
    follow(&mut state, &[button(at, true)], 0.0, true);
    assert_eq!(
        follow(&mut state, &[button(at, false)], 0.25, false).tap,
        Some(at)
    );
    follow(&mut state, &[button(at, true)], 1.0, true);
    let far = [Event::PointerMoved(pos2(30.0, 10.0)), button(at, false)];
    assert_eq!(follow(&mut state, &far, 1.25, false).tap, None, "moved");
}

/// The tooltip offered is held for a long press nothing took; a long press taken for a
/// menu or a control's own gesture holds none. The next press lets it go.
#[test]
fn a_long_press_nothing_took_holds_the_tooltip_until_the_next_press() {
    let at = pos2(10.0, 10.0);
    let offered = Some(Offered {
        id: Id::unique("control"),
        rank: Rank::Tip,
        touched: true,
    });
    for (menu, own, holds) in [
        (false, false, true),
        (true, false, false),
        (false, true, false),
    ] {
        let mut state = State {
            pass: Pass {
                long: Some(at),
                menu,
                own,
                offered,
                ..Pass::default()
            },
            ..State::default()
        };
        assert_eq!(state.hold(), holds, "{menu} {own}");
        assert_eq!(state.held.map(|held| held.at), holds.then_some(at));
    }
    let mut state = State {
        pass: Pass {
            long: Some(at),
            offered,
            ..Pass::default()
        },
        ..State::default()
    };
    assert!(state.hold());
    follow(&mut state, &[button(pos2(50.0, 50.0), true)], 2.0, true);
    assert!(state.held.is_none(), "the next touch lets it go");
}

/// A tap holds the tooltip of a disabled control alone, egui's or one the design system
/// draws disabled, its tooltip for its disabled state first; an enabled one's, as a
/// caption's under a star, holds none.
#[test]
fn a_tap_holds_a_disabled_control_s_tooltip_alone() {
    let at = pos2(10.0, 10.0);
    let (caption, star, off) = (Id::unique("caption"), Id::unique("star"), Id::unique("off"));
    let tapped = |id, rank, off| Tapped { id, rank, off };
    let tap = |tapped: Vec<Tapped>, disabled: Vec<Id>| {
        let mut state = State {
            pass: Pass {
                tap: Some(at),
                tapped,
                disabled,
                ..Pass::default()
            },
            ..State::default()
        };
        state.hold();
        state.held.map(|held| (held.id, held.rank))
    };
    let enabled = vec![
        tapped(star, Rank::Tip, false),
        tapped(caption, Rank::Tip, false),
    ];
    assert_eq!(tap(enabled, Vec::new()), None, "enabled");
    let egui_off = vec![
        tapped(caption, Rank::Tip, false),
        tapped(off, Rank::Tip, true),
        tapped(off, Rank::Disabled, true),
    ];
    assert_eq!(tap(egui_off, Vec::new()), Some((off, Rank::Disabled)));
    let drawn_off = vec![
        tapped(caption, Rank::Tip, false),
        tapped(off, Rank::Tip, false),
    ];
    assert_eq!(tap(drawn_off, vec![off]), Some((off, Rank::Tip)));
}

/// A finger that moves on after its long press held a tooltip is a drag: the tooltip goes.
#[test]
fn a_drag_after_a_long_press_lets_its_tooltip_go() {
    let at = pos2(10.0, 10.0);
    let mut state = State::default();
    follow(&mut state, &[button(at, true)], 0.0, true);
    follow(&mut state, &[], 0.9, true);
    state.pass.offered = Some(Offered {
        id: Id::unique("track"),
        rank: Rank::Tip,
        touched: true,
    });
    assert!(state.hold());
    follow(
        &mut state,
        &[Event::PointerMoved(pos2(12.0, 10.0))],
        1.0,
        true,
    );
    assert!(state.held.is_some(), "within a tap's distance");
    follow(
        &mut state,
        &[Event::PointerMoved(pos2(30.0, 10.0))],
        1.1,
        true,
    );
    assert!(state.held.is_none(), "a drag");
}
