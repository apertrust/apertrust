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

//! The queue's tests, each with the clock it hands [`Notices::tick`].

use super::*;

/// A notice of `kind`, keyed by `name` and saying it.
fn notice(kind: NoticeKind, name: &str) -> Notice {
    Notice {
        kind,
        key: key(name),
        message: Message::new(name),
        action: None,
        source: NoticeSource::App,
        photo: None,
    }
}

fn result(name: &str) -> Notice {
    notice(NoticeKind::Result, name)
}

fn problem(name: &str) -> Notice {
    notice(NoticeKind::Problem, name)
}

fn key(name: &str) -> NoticeKey {
    NoticeKey::Keyed {
        source: NoticeSource::App,
        topic: "test",
        subject: name.into(),
    }
}

/// `notice` posted, its words its message's id.
fn show(notices: &mut Notices, notice: Notice) {
    notices.post(Post::Show(notice), &Registry::new(), |message| {
        message.id.clone()
    });
}

/// The words of the plates shown, the upper first.
fn shown(notices: &Notices) -> Vec<String> {
    (notices.plates().iter())
        .map(|plate| plate.notice.message.id.clone())
        .collect()
}

/// The id of the plate saying `name`.
fn id(notices: &Notices, name: &str) -> NoticeId {
    let plates = notices.plates();
    let plate = plates.iter().find(|plate| plate.notice.message.id == name);
    plate.expect("shown").id
}

#[test]
fn a_result_stays_5_s_and_1_s_for_each_40_characters_of_its_words() {
    // Two bytes a character, so a length in bytes gives other times.
    for (length, seconds) in [(0, 5.0), (39, 5.0), (40, 6.0), (85, 7.0)] {
        let mut notices = Notices::default();
        let words = "ї".repeat(length);
        notices.post(Post::Show(result("r")), &Registry::new(), |_| words);
        // The clock starts at the first tick, whatever the time was when it was posted.
        assert_eq!(notices.tick(1000.0, true), Some(seconds), "{length}");
        notices.tick(1000.0 + seconds - 0.5, true);
        assert_eq!(shown(&notices), ["r"], "{length}");
        assert_eq!(notices.tick(1000.0 + seconds, true), None, "{length}");
        assert!(shown(&notices).is_empty(), "{length}");
    }
}

#[test]
fn the_clock_stops_while_unseen_and_resumes_with_the_rest() {
    let mut notices = Notices::default();
    show(&mut notices, result("r"));
    notices.tick(0.0, true);
    // The 2 s up to here were seen.
    assert_eq!(notices.tick(2.0, false), None);
    assert_eq!(notices.tick(100.0, true), Some(3.0));
    assert_eq!(notices.tick(102.0, true), Some(1.0));
    notices.tick(103.0, true);
    assert!(shown(&notices).is_empty());
}

#[test]
fn the_clock_stops_while_the_pointer_or_the_focus_is_on_the_plate() {
    for focused in [false, true] {
        let mut notices = Notices::default();
        show(&mut notices, result("r"));
        show(&mut notices, result("other"));
        notices.tick(0.0, true);
        let on = Some(id(&notices, "r"));
        let (hover, focus) = if focused { (None, on) } else { (on, None) };
        notices.attend(hover, focus);
        notices.tick(2.0, true);
        notices.tick(100.0, true);
        // The one attended stays; the other's clock ran.
        assert_eq!(shown(&notices), ["r"], "focused: {focused}");
        notices.attend(None, None);
        assert_eq!(notices.tick(200.0, true), Some(3.0), "focused: {focused}");
        notices.tick(203.0, true);
        assert!(shown(&notices).is_empty(), "focused: {focused}");
    }
}

#[test]
fn a_notice_of_the_same_key_replaces_in_place_and_starts_its_time_again() {
    let mut notices = Notices::default();
    show(&mut notices, result("a"));
    show(&mut notices, result("b"));
    notices.tick(0.0, true);
    notices.tick(4.0, true);
    let before = id(&notices, "a");
    let revision = |notices: &Notices, name: &str| {
        let plates = notices.plates();
        let plate = plates.iter().find(|plate| plate.notice.message.id == name);
        plate.expect("shown").revision
    };

    // The same words: not heard again.
    show(&mut notices, result("a"));
    assert_eq!(revision(&notices, "a"), 0);
    assert_eq!(id(&notices, "a"), before);

    let mut other_words = result("a");
    other_words.message = Message::new("a again");
    show(&mut notices, other_words);
    // Said anew, it is the newest, nearest the photo's edge.
    assert_eq!(shown(&notices), ["b", "a again"]);
    assert_eq!(id(&notices, "a again"), before);
    assert_eq!(revision(&notices, "a again"), 1);

    notices.tick(4.0, true);
    notices.tick(5.0, true);
    assert_eq!(shown(&notices), ["a again"], "b's time was up, a's new");
    notices.tick(9.0, true);
    assert!(shown(&notices).is_empty());
}

/// A result said anew is the newest: given the one plate a problem leaves, and kept
/// where a third result pushes the oldest out.
#[test]
fn a_result_said_anew_is_the_newest() {
    let mut notices = Notices::default();
    show(&mut notices, problem("p"));
    show(&mut notices, result("a"));
    show(&mut notices, result("b"));
    assert_eq!(shown(&notices), ["p", "b"]);
    show(&mut notices, result("a"));
    assert_eq!(shown(&notices), ["p", "a"]);
    notices.close(id(&notices, "p"));
    show(&mut notices, result("c"));
    assert_eq!(
        shown(&notices),
        ["a", "c"],
        "b, the oldest said, is pushed out"
    );
}

/// `tick` gives the time left of the result whose time is up first, for the app's next
/// frame.
#[test]
fn a_tick_gives_the_time_until_the_first_result_s_time_is_up() {
    let mut notices = Notices::default();
    show(&mut notices, result("a"));
    notices.tick(0.0, true);
    notices.tick(2.0, true);
    show(&mut notices, result("b"));
    assert_eq!(
        notices.tick(2.0, true),
        Some(3.0),
        "a's 5 s less the 2 s gone"
    );
    assert_eq!(notices.tick(4.0, true), Some(1.0));
    assert_eq!(notices.tick(5.0, true), Some(2.0), "a's gone, b's left");
}

#[test]
fn a_key_taken_by_the_other_kind_is_a_new_notice() {
    let mut notices = Notices::default();
    show(&mut notices, result("a"));
    let before = id(&notices, "a");
    show(&mut notices, problem("a"));
    assert_eq!(shown(&notices), ["a"]);
    assert_ne!(id(&notices, "a"), before);
    assert_eq!(notices.tick(0.0, true), None, "a problem has no clock");
}

#[test]
fn an_unkeyed_notice_replaces_none_and_none_withdraws_it() {
    let mut notices = Notices::default();
    for name in ["a", "b"] {
        let mut unkeyed = result(name);
        unkeyed.key = NoticeKey::Unkeyed;
        show(&mut notices, unkeyed);
    }
    notices.withdraw(&NoticeKey::Unkeyed);
    assert_eq!(shown(&notices), ["a", "b"]);
}

#[test]
fn two_sources_of_one_topic_and_subject_have_keys_of_their_own() {
    let mut notices = Notices::default();
    for source in [
        NoticeSource::Tool("crop"),
        NoticeSource::Session,
        NoticeSource::Library,
    ] {
        let mut from = problem("a");
        from.key = NoticeKey::Keyed {
            source,
            topic: "test",
            subject: "a".into(),
        };
        show(&mut notices, from);
    }
    assert_eq!(notices.plates().len(), 2);
    assert_eq!(notices.plates()[0].more, 1);
}

#[test]
fn a_third_result_pushes_the_oldest_out() {
    let mut notices = Notices::default();
    for name in ["a", "b", "c"] {
        show(&mut notices, result(name));
    }
    assert_eq!(shown(&notices), ["b", "c"]);
    assert_eq!(notices.plates()[0].more, 0, "a is gone, not waiting");
}

#[test]
fn a_problem_is_never_pushed_out_or_timed_out() {
    let mut notices = Notices::default();
    show(&mut notices, problem("p"));
    for name in ["a", "b", "c"] {
        show(&mut notices, result(name));
    }
    notices.tick(0.0, true);
    notices.tick(1e9, true);
    assert_eq!(
        shown(&notices),
        ["p", "b"],
        "b waited, and has its time yet"
    );
    notices.tick(2e9, true);
    assert_eq!(shown(&notices), ["p"]);
}

#[test]
fn a_problem_takes_a_results_plate_and_its_clock_stops_meanwhile() {
    let mut notices = Notices::default();
    show(&mut notices, result("a"));
    show(&mut notices, result("b"));
    notices.tick(0.0, true);
    show(&mut notices, problem("p"));
    // The newest result keeps the room left, under the problem.
    assert_eq!(shown(&notices), ["p", "b"]);
    assert_eq!(notices.plates()[0].more, 1);
    assert_eq!(notices.plates()[1].more, 0);
    notices.tick(1.0, true);
    // `b`'s time is up, and `a` is back with what it had left as it lost its plate.
    assert_eq!(notices.tick(100.0, true), Some(4.0));
    assert_eq!(shown(&notices), ["p", "a"]);
    notices.tick(104.0, true);
    assert_eq!(shown(&notices), ["p"]);
}

#[test]
fn six_problems_show_two_and_each_is_reached_in_turn() {
    let mut notices = Notices::default();
    let names = ["1", "2", "3", "4", "5", "6"];
    for name in names {
        show(&mut notices, problem(name));
    }
    assert_eq!(shown(&notices), ["1", "2"]);
    assert_eq!(notices.plates()[0].more, 4);
    assert_eq!(notices.plates()[1].more, 0);

    show(&mut notices, result("r"));
    assert_eq!(shown(&notices), ["1", "2"]);
    assert_eq!(notices.plates()[0].more, 5);
    assert_eq!(notices.tick(0.0, true), None);
    notices.tick(1000.0, true);

    for (closed, next) in [("1", "3"), ("2", "4"), ("3", "5"), ("4", "6")] {
        notices.close(id(&notices, closed));
        assert_eq!(shown(&notices)[1], next);
    }
    // The room the last but one leaves is the result's, its time whole.
    notices.close(id(&notices, "5"));
    assert_eq!(shown(&notices), ["6", "r"]);
    assert_eq!(notices.plates()[0].more, 0);
    assert_eq!(notices.tick(2000.0, true), Some(5.0));
}

#[test]
fn closing_the_lower_plate_shows_the_next_problem_there() {
    let mut notices = Notices::default();
    for name in ["1", "2", "3"] {
        show(&mut notices, problem(name));
    }
    notices.close(id(&notices, "2"));
    assert_eq!(shown(&notices), ["1", "3"]);
    assert_eq!(notices.plates()[0].more, 0);
}

#[test]
fn withdraw_takes_out_a_problem_shown_or_waiting() {
    let mut notices = Notices::default();
    for name in ["1", "2", "3"] {
        show(&mut notices, problem(name));
    }
    notices.post(Post::Withdraw(key("3")), &Registry::new(), |_| {
        unreachable!("nothing to word")
    });
    assert_eq!(notices.plates()[0].more, 0);
    notices.withdraw(&key("1"));
    assert_eq!(shown(&notices), ["2"]);
}

/// A button whose second way is `elsewhere`.
fn action(elsewhere: ActionId) -> Option<NoticeAction> {
    Some(NoticeAction {
        words: "action-undo",
        run: Run::Command(Box::new(Command::RetrySave)),
        elsewhere,
    })
}

#[test]
fn the_checks_refuse_what_breaks_the_rules() {
    let registry = Registry::new();
    let none = ActionId("");
    let with = |kind, action| Notice {
        action,
        ..notice(kind, "n")
    };

    let good = with(NoticeKind::Result, action(ActionId::UNDO));
    assert_eq!(check(&good, &registry), Ok(()));
    assert_eq!(
        check(&with(NoticeKind::Result, action(none)), &registry),
        Err(Refused::UnknownAction(none))
    );
    let mut runs_none = good.clone();
    runs_none.action.as_mut().expect("a button").run = Run::Action(none);
    assert_eq!(
        check(&runs_none, &registry),
        Err(Refused::UnknownAction(none))
    );
    assert_eq!(
        check(&with(NoticeKind::Echo, action(ActionId::UNDO)), &registry),
        Err(Refused::EchoWithAction)
    );
    let mut unkeyed = problem("n");
    unkeyed.key = NoticeKey::Unkeyed;
    assert_eq!(check(&unkeyed, &registry), Err(Refused::UnkeyedProblem));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "UnkeyedProblem")]
fn posting_a_refused_notice_panics_in_debug() {
    let mut unkeyed = problem("n");
    unkeyed.key = NoticeKey::Unkeyed;
    show(&mut Notices::default(), unkeyed);
}
