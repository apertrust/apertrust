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

//! The notices over the photo (decision 118): where the plates stand, what their ✕, their
//! action and the pointer report, how long words are cut, what screen readers hear and
//! how the plates fade.

use apertrust_ui::components::{NoticeKind, NoticeLanes, NoticeOutput, NoticePlate};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::{Live, Role};
use egui::epaint::Shape;
use egui::{Id, Key, Pos2, Rect, Sense, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const SAVED: &str = "Not saved: the disk is full";
const COPIED: &str = "Edit copied: 5 tools";
const APPLIED: &str = "Warm film applied to 12 photos";
const LONG: &str = "Style \u{201c}Warm film\u{201d} not deleted: the folder of styles is on a \
                    disk that can only be read, so nothing in it can be removed";

struct Plate {
    id: u32,
    kind: NoticeKind,
    words: String,
    action: Option<&'static str>,
    closable: bool,
    more: usize,
}

fn result(id: u32, words: &str) -> Plate {
    Plate {
        id,
        kind: NoticeKind::Result,
        words: words.to_owned(),
        action: None,
        closable: true,
        more: 0,
    }
}

fn problem(id: u32, words: &str) -> Plate {
    Plate {
        kind: NoticeKind::Problem,
        ..result(id, words)
    }
}

#[derive(Default)]
struct Lanes {
    plates: Vec<Plate>,
    still: bool,
    outputs: Vec<NoticeOutput<u32>>,
    /// Presses that reached the photo under the lanes.
    photo_pressed: usize,
}

/// A photo area `width` points wide in a window, the lanes over it in the dark theme
/// changed by `theme`, stepped `dt` seconds a frame.
fn lanes_in(
    width: f32,
    dt: f32,
    theme: impl FnOnce(&mut Theme) + 'static,
    state: Lanes,
) -> Harness<'static, Lanes> {
    let mut harness = harness()
        .with_size(vec2(width + 40.0, 340.0))
        .with_step_dt(dt)
        .with_context_setup(move |ctx| {
            let mut t = Theme::builtin(Builtin::Dark);
            theme(&mut t);
            apertrust_ui::install(ctx, t);
            apertrust_ui::set_locale(ctx, Locale::EnGb);
        })
        .build_ui_state(
            move |ui, state: &mut Lanes| {
                let area = area(width);
                let photo = ui.interact(area, Id::unique("photo"), Sense::CLICK | Sense::DRAG);
                state.photo_pressed += usize::from(photo.clicked());
                let plates: Vec<NoticePlate<'_, u32>> = state
                    .plates
                    .iter()
                    .map(|plate| NoticePlate {
                        id: plate.id,
                        kind: plate.kind,
                        words: &plate.words,
                        action_words: plate.action,
                        closable: plate.closable,
                        more: plate.more,
                    })
                    .collect();
                let outputs = NoticeLanes::new(area)
                    .bottom(&plates)
                    .still(state.still)
                    .show(ui);
                state.outputs.extend(outputs);
            },
            state,
        );
    harness.run();
    harness
}

fn lanes(state: Lanes) -> Harness<'static, Lanes> {
    lanes_in(700.0, 0.25, |_| {}, state)
}

fn area(width: f32) -> Rect {
    Rect::from_min_size(pos2(20.0, 20.0), vec2(width, 300.0))
}

fn showing(plates: impl IntoIterator<Item = Plate>) -> Lanes {
    Lanes {
        plates: plates.into_iter().collect(),
        ..Lanes::default()
    }
}

fn plate_rect(harness: &Harness<'_, Lanes>, words: &str) -> Rect {
    harness.get_by_role_and_label(Role::Group, words).rect()
}

/// What the live region that is `live` says now.
fn said(harness: &Harness<'_, Lanes>, live: Live) -> String {
    let regions: Vec<String> = harness
        .query_all_by_role(Role::Status)
        .filter(|node| node.accesskit_node().live() == live)
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(regions.len(), 1, "one {live:?} region: {regions:?}");
    regions.into_iter().next().unwrap()
}

/// How many nodes named `words` there are, the live regions' aside.
fn named(harness: &Harness<'_, Lanes>, words: &str) -> usize {
    harness
        .query_all_by_label(words)
        .filter(|node| node.accesskit_node().role() != Role::Status)
        .count()
}

/// Calls `each` with every shape the last frame painted.
fn painted(harness: &Harness<'_, Lanes>, mut each: impl FnMut(&Shape)) {
    fn walk(shape: &Shape, each: &mut impl FnMut(&Shape)) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, each)),
            shape => each(shape),
        }
    }
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, &mut each);
    }
}

/// The alpha of the plate painted at `rect`, its fill `raised`; none where none is.
fn plate_alpha(harness: &Harness<'_, Lanes>, rect: Rect) -> Option<u8> {
    let mut alpha = None;
    painted(harness, |shape| {
        if let Shape::Rect(shape) = shape
            && shape.stroke.width > 0.0
            && (shape.rect.min - rect.min).length() < 0.5
            && (shape.rect.max - rect.max).length() < 0.5
        {
            alpha = Some(shape.fill.a());
        }
    });
    alpha
}

/// Every text painted as `words`: where it stands, and whether it was cut short.
fn texts(harness: &Harness<'_, Lanes>, words: &str) -> Vec<(Rect, bool)> {
    let mut texts = Vec::new();
    painted(harness, |shape| {
        if let Shape::Text(text) = shape
            && text.galley.job.text == words
        {
            let at = text.galley.rect.translate(text.pos.to_vec2());
            texts.push((at, text.galley.elided));
        }
    });
    texts
}

/// Whether the text painted for `words` was cut short.
fn elided(harness: &Harness<'_, Lanes>, words: &str) -> bool {
    let mut cut = None;
    painted(harness, |shape| {
        if let Shape::Text(text) = shape
            && text.galley.job.text == words
        {
            cut = Some(text.galley.elided);
        }
    });
    cut.expect("the words were painted")
}

#[test]
fn the_bottom_lane_stands_centred_twelve_points_above_the_photo_area_s_bottom() {
    let harness = lanes(showing([result(1, COPIED), result(2, APPLIED)]));
    let area = area(700.0);
    let upper = plate_rect(&harness, COPIED);
    let lower = plate_rect(&harness, APPLIED);
    assert_eq!(
        area.bottom() - lower.bottom(),
        12.0,
        "the last given is nearest the edge"
    );
    assert_eq!(lower.top() - upper.bottom(), 6.0);
    for rect in [upper, lower] {
        assert!((rect.center().x - area.center().x).abs() <= 0.5, "{rect:?}");
    }
}

#[test]
fn a_plate_that_is_not_closable_has_no_close_button() {
    let mut fixed = result(1, COPIED);
    fixed.closable = false;
    let harness = lanes(showing([fixed, result(2, APPLIED)]));
    let close = |words: &str| {
        harness
            .get_by_role_and_label(Role::Group, words)
            .query_by_label("Close")
            .is_some()
    };
    assert!(!close(COPIED));
    assert!(close(APPLIED));
}

#[test]
fn a_problem_has_room_for_its_warning_sign_and_a_result_none() {
    let harness = lanes(showing([problem(1, SAVED), result(2, COPIED)]));
    let same = lanes(showing([result(1, SAVED)]));
    let sign = plate_rect(&harness, SAVED).width() - plate_rect(&same, SAVED).width();
    assert!(
        (sign - 22.0).abs() <= 0.5,
        "the sign and its gap, not {sign}"
    );
}

#[test]
fn the_close_and_the_action_report_their_plate() {
    let mut undo = result(2, APPLIED);
    undo.action = Some("Undo");
    let mut harness = lanes(showing([problem(1, SAVED), undo]));
    let pressed = |harness: &mut Harness<'_, Lanes>, words: &str, button: &str| {
        harness.state_mut().outputs.clear();
        harness
            .get_by_role_and_label(Role::Group, words)
            .get_by_role_and_label(Role::Button, button)
            .click();
        harness.run();
        harness
            .state()
            .outputs
            .iter()
            .copied()
            .filter(|output| !matches!(output, NoticeOutput::Hovered(_)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pressed(&mut harness, SAVED, "Close"),
        [NoticeOutput::Close(1)]
    );
    assert_eq!(
        pressed(&mut harness, APPLIED, "Undo"),
        [NoticeOutput::Action(2)]
    );
    assert_eq!(
        pressed(&mut harness, APPLIED, "Close"),
        [NoticeOutput::Close(2)]
    );
}

#[test]
fn a_plate_reports_hovered_under_the_pointer_and_with_the_focus_on_its_controls() {
    let mut undo = result(2, APPLIED);
    undo.action = Some("Undo");
    let mut harness = lanes(showing([result(1, COPIED), undo]));
    let frame = |harness: &mut Harness<'_, Lanes>| {
        harness.state_mut().outputs.clear();
        harness.step();
        harness.state().outputs.clone()
    };
    assert_eq!(frame(&mut harness), []);
    harness.hover_at(plate_rect(&harness, COPIED).left_center() + vec2(4.0, 0.0));
    harness.run();
    assert_eq!(frame(&mut harness), [NoticeOutput::Hovered(1)]);
    harness.hover_at(pos2(30.0, 30.0));
    harness.run();
    assert_eq!(frame(&mut harness), []);
    harness.get_by_role_and_label(Role::Button, "Undo").focus();
    harness.run();
    assert_eq!(frame(&mut harness), [NoticeOutput::Hovered(2)]);
}

#[test]
fn words_too_long_are_cut_with_the_action_and_the_close_button_kept_whole() {
    for (width, widest) in [(700.0, 480.0), (300.0, 268.0)] {
        let mut long = problem(1, LONG);
        long.action = Some("Try Again");
        let mut short = problem(2, SAVED);
        short.action = Some("Try Again");
        let harness = lanes_in(width, 0.25, |_| {}, showing([long, short]));
        let plate = plate_rect(&harness, LONG);
        assert!(
            plate.width() <= widest + 0.5 && plate.width() > widest - 12.0,
            "in {width} points: {}",
            plate.width()
        );
        assert!(elided(&harness, LONG));
        let control = |words: &str, button: &str| {
            harness
                .get_by_role_and_label(Role::Group, words)
                .get_by_label(button)
                .rect()
        };
        for button in ["Try Again", "Close"] {
            let cut = control(LONG, button);
            assert!(plate.contains_rect(cut), "{button} in {plate:?}: {cut:?}");
            assert_eq!(cut.width(), control(SAVED, button).width(), "{button}");
        }
    }
    let short = lanes(showing([problem(2, SAVED)]));
    assert!(!elided(&short, SAVED));
}

#[test]
fn the_count_of_those_waiting_is_drawn_whole_after_the_upper_plate_s_cut_words() {
    for width in [700.0, 300.0] {
        let mut upper = problem(1, LONG);
        upper.action = Some("Try Again");
        upper.more = 4;
        let mut lower = problem(2, SAVED);
        lower.more = 4;
        let harness = lanes_in(width, 0.25, |_| {}, showing([upper, lower]));
        let name = format!("{LONG} +4 more");
        let plate = plate_rect(&harness, &name);
        assert!(elided(&harness, LONG));
        let drawn = texts(&harness, "+4 more");
        assert_eq!(drawn.len(), 1, "the upper plate's alone: {drawn:?}");
        let (count, cut) = drawn[0];
        assert!(!cut, "in {width} points");
        let words = texts(&harness, LONG)[0].0;
        let action = harness.get_by_label("Try Again").rect();
        assert!(
            words.right() <= count.left() && count.right() <= action.left(),
            "in {width} points: {words:?}, {count:?}, {action:?}"
        );
        let close = harness
            .get_by_role_and_label(Role::Group, &name)
            .get_by_label("Close")
            .rect();
        for part in [count, action, close] {
            assert!(
                plate.contains_rect(part),
                "in {width} points, {plate:?}: {part:?}"
            );
        }
        // The lower plate's name has no count.
        plate_rect(&harness, SAVED);
    }
}

#[test]
fn the_count_of_those_waiting_is_part_of_the_plate_s_name() {
    let mut waiting = problem(1, SAVED);
    waiting.more = 4;
    let harness = lanes(showing([waiting]));
    assert!(
        harness
            .query_by_role_and_label(Role::Group, &format!("{SAVED} +4 more"))
            .is_some()
    );
}

#[test]
fn a_changed_count_alone_says_nothing_again() {
    let mut waiting = problem(1, SAVED);
    waiting.more = 4;
    let mut harness = lanes(showing([waiting]));
    assert_eq!(said(&harness, Live::Assertive), SAVED, "without the count");
    harness.state_mut().plates.push(problem(2, LONG));
    harness.run();
    assert_eq!(said(&harness, Live::Assertive), LONG);
    harness.state_mut().plates[0].more = 5;
    harness.run();
    assert_eq!(
        said(&harness, Live::Assertive),
        LONG,
        "the upper plate's problem was said already"
    );
    plate_rect(&harness, &format!("{SAVED} +5 more"));
}

#[test]
fn a_plate_s_tooltip_says_its_words_whole() {
    let mut harness = lanes(showing([problem(1, LONG)]));
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    assert_eq!(named(&harness, LONG), 1, "the plate's name");
    harness.hover_at(plate_rect(&harness, LONG).left_center() + vec2(40.0, 0.0));
    harness.run();
    assert_eq!(named(&harness, LONG), 2, "and its tooltip");
}

#[test]
fn a_cut_plate_s_words_are_said_whole_over_its_action_too() {
    let mut long = problem(1, LONG);
    long.action = Some("Try Again");
    let mut harness = lanes(showing([long]));
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    let action = harness.get_by_label("Try Again").rect().center();
    harness.hover_at(action);
    harness.run();
    assert_eq!(named(&harness, LONG), 2, "the plate's name and one tooltip");
}

#[test]
fn the_close_button_s_tooltip_stands_alone() {
    let mut harness = lanes(showing([problem(1, LONG)]));
    harness
        .ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    let close = harness.get_by_label("Close").rect().center();
    harness.hover_at(close);
    harness.run();
    assert_eq!(harness.query_all_by_label("Close").count(), 2, "its own");
    assert_eq!(named(&harness, LONG), 1, "not the plate's");
}

#[test]
fn both_live_regions_are_in_the_tree_with_no_notice_and_empty() {
    let harness = lanes(Lanes::default());
    assert_eq!(harness.query_all_by_role(Role::Status).count(), 2);
    assert_eq!(said(&harness, Live::Polite), "");
    assert_eq!(said(&harness, Live::Assertive), "");
}

#[test]
fn a_result_is_said_politely_and_a_problem_assertively() {
    let harness = lanes(showing([problem(1, SAVED), result(2, COPIED)]));
    assert_eq!(said(&harness, Live::Polite), COPIED);
    assert_eq!(said(&harness, Live::Assertive), SAVED);
}

#[test]
fn a_live_region_says_the_plates_as_they_come_and_nothing_of_one_gone() {
    let mut harness = lanes(showing([problem(1, SAVED)]));
    harness.state_mut().plates.push(problem(2, LONG));
    harness.run();
    assert_eq!(said(&harness, Live::Assertive), LONG, "the new one alone");
    harness.state_mut().plates[1].words = APPLIED.to_owned();
    harness.run();
    assert_eq!(said(&harness, Live::Assertive), APPLIED, "reworded");
    harness.state_mut().plates.pop();
    harness.run();
    assert_eq!(
        said(&harness, Live::Assertive),
        "",
        "never the one that stayed, said already"
    );
    harness.state_mut().plates.clear();
    harness.run();
    assert_eq!(said(&harness, Live::Assertive), "");
    harness.state_mut().plates.push(problem(3, SAVED));
    harness.run();
    assert_eq!(said(&harness, Live::Assertive), SAVED);
}

#[test]
fn a_plate_fades_in_over_120_ms_and_out_over_200_ms() {
    // 40 ms a frame: three to fade in, five to fade out.
    let mut harness = lanes_in(700.0, 0.04, |_| {}, Lanes::default());
    harness.state_mut().plates.push(result(1, COPIED));
    harness.step();
    let rect = plate_rect(&harness, COPIED);
    // Nothing at all is painted on the frame it comes.
    let mut alphas = vec![plate_alpha(&harness, rect).unwrap_or(0)];
    for _ in 0..3 {
        harness.step();
        alphas.push(plate_alpha(&harness, rect).unwrap());
    }
    assert!(
        alphas.is_sorted_by(|a, b| a < b),
        "ever more opaque: {alphas:?}"
    );
    assert!(alphas[1] < 128 && alphas[3] == 255, "{alphas:?}");
    harness.run();

    harness.state_mut().plates.clear();
    harness.step();
    assert!(
        harness.query_by_label(COPIED).is_none() && harness.query_by_label("Close").is_none(),
        "gone from the tree at once"
    );
    let mut alphas = vec![plate_alpha(&harness, rect).expect("still painted")];
    for _ in 0..4 {
        harness.step();
        alphas.push(plate_alpha(&harness, rect).expect("still painted"));
    }
    assert!(
        alphas.is_sorted_by(|a, b| a > b),
        "ever fainter: {alphas:?}"
    );
    assert!(alphas[4] < 80, "{alphas:?}");
    harness.step();
    harness.step();
    assert_eq!(plate_alpha(&harness, rect), None);
}

#[test]
fn a_plate_given_again_as_it_fades_out_goes_on_from_where_it_was() {
    let mut harness = lanes_in(700.0, 0.04, |_| {}, showing([result(1, COPIED)]));
    let rect = plate_rect(&harness, COPIED);
    harness.state_mut().plates.clear();
    for _ in 0..3 {
        harness.step();
    }
    let going = plate_alpha(&harness, rect).unwrap();
    harness.state_mut().plates.push(result(1, COPIED));
    harness.step();
    let back = plate_alpha(&harness, rect).unwrap();
    // A frame further on than it had faded to, and from there, not from nothing.
    assert!(
        going.abs_diff(153) <= 2 && back.abs_diff(102) <= 2,
        "{going}, {back}"
    );
    harness.step();
    assert!(plate_alpha(&harness, rect).unwrap() > back);
}

#[test]
fn reduced_motion_and_a_theme_with_no_motion_cut_the_fades() {
    let reduced = |t: &mut Theme| {
        t.motion.notice_in_ms = 0.0;
        t.motion.notice_out_ms = 0.0;
    };
    let no_motion = |t: &mut Theme| t.motion.open_ms = 0.0;
    type Setup = fn(&mut Theme);
    for (still, theme) in [
        (true, (|_| {}) as Setup),
        (false, reduced as Setup),
        (false, no_motion as Setup),
    ] {
        let state = Lanes {
            still,
            ..Lanes::default()
        };
        let mut harness = lanes_in(700.0, 0.04, theme, state);
        harness.state_mut().plates.push(result(1, COPIED));
        harness.step();
        let rect = plate_rect(&harness, COPIED);
        assert_eq!(plate_alpha(&harness, rect), Some(255), "in at once");
        harness.state_mut().plates.clear();
        harness.step();
        assert_eq!(plate_alpha(&harness, rect), None, "out at once");
    }
}

#[test]
fn a_press_on_a_plate_never_reaches_the_photo_under_it() {
    let mut harness = lanes(showing([result(1, COPIED)]));
    let on_plate: Pos2 = plate_rect(&harness, COPIED).left_center() + vec2(4.0, 0.0);
    for (at, reached) in [(on_plate, 0), (pos2(30.0, 30.0), 1)] {
        harness.hover_at(at);
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        harness.run();
        assert_eq!(harness.state().photo_pressed, reached, "{at:?}");
    }
}

#[test]
fn tab_runs_down_the_lane_and_the_focus_stays_as_a_plate_above_goes() {
    let mut undo = result(2, APPLIED);
    undo.action = Some("Undo");
    let mut harness = lanes(showing([problem(1, SAVED), undo]));
    let focused = |harness: &Harness<'_, Lanes>| {
        [(SAVED, "Close"), (APPLIED, "Undo"), (APPLIED, "Close")]
            .into_iter()
            .find(|(words, button)| {
                (harness.query_by_role_and_label(Role::Group, words))
                    .and_then(|plate| plate.query_by_label(button).map(|node| node.is_focused()))
                    .unwrap_or(false)
            })
    };
    for stop in [(SAVED, "Close"), (APPLIED, "Undo"), (APPLIED, "Close")] {
        harness.key_press(Key::Tab);
        harness.run();
        assert_eq!(focused(&harness), Some(stop));
    }
    harness.state_mut().plates.remove(0);
    harness.run();
    assert_eq!(focused(&harness), Some((APPLIED, "Close")));
}

#[test]
fn every_built_in_theme_has_the_notices_tokens() {
    for which in Builtin::ALL {
        let t = Theme::builtin(which);
        assert_eq!(
            (t.sizes.notice_width, t.sizes.notice_inset),
            (480.0, 12.0),
            "{which:?}"
        );
        assert_eq!(
            (t.motion.notice_in_ms, t.motion.notice_out_ms),
            (120.0, 200.0),
            "{which:?}"
        );
    }
}
