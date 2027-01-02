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

//! A section header's tooltip (`docs/gui.md`, The header's tooltip): when it shows and
//! goes, where it sits, what screen readers hear, and how it looks in each theme, with a
//! name the header cuts and in a narrow window. The images are in `tests/snapshots`,
//! accepted with `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui --test about`.

use apertrust_ui::components::{About, AboutTag, Section, SectionAction, Tint};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme, Translator};
use egui::accesskit::Role;
use egui::epaint::TextShape;
use egui::{Key, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A tool's tooltip from its messages, as the app builds it from the tool's definition: what
/// it does, when to reach for it, the tag for where it works and a link to the Guide.
fn tool(tr: &Translator, id: &str, tag: &str, tint: Tint) -> About {
    About {
        what: tr.text(&format!("tool-{id}-description")),
        when: tr.text(&format!("tool-{id}-when")),
        tag: Some(AboutTag {
            text: tr.text(&format!("tool-tag-{tag}")),
            tint,
        }),
        guide: true,
        photo: None,
    }
}

/// Every header the scenes draw, by its tool's id, with its tooltip.
fn headers(tr: &Translator) -> Vec<(String, About)> {
    let scene = |id: &str| tool(tr, id, "scene", Tint::Scene);
    let raw = |id: &str| tool(tr, id, "raw", Tint::Raw);
    let about = |id: &str| match id {
        "tone_equalizer" | "exposure" | "orientation" | "haze_removal" | "colour_calibration"
        | "primaries" => scene(id),
        "highlight_reconstruction" | "white_balance" | "raw_black_white_point" | "demosaic" => {
            raw(id)
        }
        "crop" => tool(tr, id, "display", Tint::Display),
        "dynamic_range" => tool(tr, id, "scene-to-display", Tint::SceneToDisplay),
        "scopes" => About {
            what: tr.text("tool-scopes-description"),
            when: tr.text("tool-scopes-when"),
            tag: None,
            guide: true,
            photo: None,
        },
        other => panic!("no tooltip for {other}"),
    };
    [
        "tone_equalizer",
        "exposure",
        "orientation",
        "haze_removal",
        "colour_calibration",
        "primaries",
        "highlight_reconstruction",
        "white_balance",
        "raw_black_white_point",
        "dynamic_range",
        "demosaic",
        "crop",
        "scopes",
    ]
    .into_iter()
    .map(|id| (id.to_owned(), about(id)))
    .collect()
}

/// What the scene's sections reported, and what it draws: the window's size, the panel's
/// width and which side it is on, and the headers, by id.
struct Scene {
    panel: f32,
    start: bool,
    ids: Vec<&'static str>,
    peek: bool,
    /// The tools whose tooltip's link was clicked.
    guided: Vec<&'static str>,
    /// Clicks on the photo under the panel and the tooltip.
    under: usize,
    /// Whether the tooltips carry their tool's photo (`tool_photos`), which most of these
    /// tests leave out so that they look at the words alone.
    photos: bool,
}

/// A window of `size` with a Tools panel `panel` points wide at its end (or its start), its
/// sections the tools `ids`, closed, each with its tooltip, over the photo's surround.
fn scene(
    which: Builtin,
    size: egui::Vec2,
    panel: f32,
    start: bool,
    ids: &[&'static str],
) -> Harness<'static, Scene> {
    harness()
        .with_size(size)
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui_state(
            |ui, scene: &mut Scene| {
                let t = apertrust_ui::theme(ui.ctx());
                let tr = apertrust_ui::translator(ui.ctx());
                let screen = ui.ctx().content_rect();
                ui.painter()
                    .rect_filled(screen, 0.0, t.colors.photo_surround);
                // The photo, which takes a click of its own.
                if ui
                    .interact(screen, egui::Id::unique("the photo"), egui::Sense::click())
                    .clicked()
                {
                    scene.under += 1;
                }
                let rect = if scene.start {
                    Rect::from_min_max(
                        screen.min,
                        pos2(screen.left() + scene.panel, screen.bottom()),
                    )
                } else {
                    Rect::from_min_max(pos2(screen.right() - scene.panel, screen.top()), screen.max)
                };
                ui.painter().rect_filled(rect, 0.0, t.colors.panel);
                let edge = if scene.start {
                    rect.right()
                } else {
                    rect.left()
                };
                ui.painter().vline(
                    edge,
                    rect.y_range(),
                    egui::Stroke::new(t.shape.hairline, t.colors.separator),
                );
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                child.spacing_mut().item_spacing.y = 0.0;
                let all = headers(&tr);
                for id in &scene.ids {
                    let mut about = all
                        .iter()
                        .find(|(tool, _)| tool == id)
                        .map(|(_, about)| about.clone())
                        .expect("a header the scene knows");
                    if scene.photos {
                        about.photo = apertrust_ui::tool_photos::of(id);
                    }
                    let title = if *id == "scopes" {
                        tr.text("section-scopes")
                    } else {
                        tr.text(&format!("tool-{id}-title"))
                    };
                    let mut section = Section::new(&title, false).about(about).peek(scene.peek);
                    if *id != "scopes" {
                        section = section.edits();
                    }
                    let out = section.show(&mut child, |_| {});
                    if out.actions.contains(&SectionAction::Guide) {
                        scene.guided.push(id);
                    }
                }
            },
            Scene {
                panel,
                start,
                ids: ids.to_vec(),
                peek: false,
                guided: Vec::new(),
                under: 0,
                photos: false,
            },
        )
}

/// Tone equalizer, Exposure and Orientation at a 320-point panel's end in a 900-point
/// window, drawn once.
fn three() -> Harness<'static, Scene> {
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        false,
        &["tone_equalizer", "exposure", "orientation"],
    );
    harness.run();
    harness
}

/// The text the tooltip drew whose words are `text`, if it drew it this frame.
fn drawn<State>(harness: &Harness<'_, State>, text: &str) -> Option<TextShape> {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.clone()),
            _ => None,
        })
}

fn header<State>(harness: &Harness<'_, State>, name: &str) -> Rect {
    harness.get_by_role_and_label(Role::Button, name).rect()
}

fn english() -> Translator {
    Translator::new(apertrust_ui::Locale::EnGb)
}

/// Hovers the header `name` at its title's start and lets the pointer rest `seconds`, in
/// the harness's quarter-second steps.
fn rest_on<State>(harness: &mut Harness<'_, State>, name: &str, seconds: f32) {
    let rect = header(harness, name);
    harness.hover_at(pos2(rect.left() + 40.0, rect.center().y));
    harness.run();
    harness.run_steps((seconds / 0.25).round() as usize);
}

#[test]
fn it_shows_after_the_pointer_rests_and_never_over_the_header_s_buttons() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        false,
        &["tone_equalizer", "exposure", "orientation"],
    );
    harness.run();
    rest_on(&mut harness, "Exposure", 0.25);
    assert!(
        drawn(&harness, &description).is_none(),
        "shown before 0.6 s"
    );
    harness.run_steps(2);
    assert!(drawn(&harness, &description).is_some(), "not shown at rest");

    // Over the header's reset button: the button's own tooltip, not this.
    harness.event(egui::Event::PointerGone);
    harness.run_steps(4);
    let reset = harness.get_by_label("Reset Exposure").rect();
    harness.hover_at(reset.center());
    harness.run_steps(4);
    assert!(
        drawn(&harness, &description).is_none(),
        "shown over a button"
    );
}

#[test]
fn a_sweep_down_the_headers_shows_each_at_once() {
    let tr = english();
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        false,
        &["tone_equalizer", "exposure", "orientation"],
    );
    harness.run();
    rest_on(&mut harness, "Exposure", 1.0);
    assert!(drawn(&harness, &tr.text("tool-exposure-description")).is_some());
    let next = header(&harness, "Orientation");
    harness.hover_at(pos2(next.left() + 40.0, next.center().y));
    harness.run();
    assert!(
        drawn(&harness, &tr.text("tool-orientation-description")).is_some(),
        "the next header's waits"
    );
    assert!(drawn(&harness, &tr.text("tool-exposure-description")).is_none());
}

/// The pointer leaving for the photo leaves it 0.4 s, long enough to cross to it, and then
/// takes it away. The harness's frames are a quarter second apart.
#[test]
fn it_stays_a_moment_after_the_pointer_leaves_the_header_and_then_goes() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    assert!(drawn(&harness, &description).is_some());
    harness.hover_at(pos2(100.0, 250.0));
    for (frame, stays) in [(0.0, true), (0.25, true), (0.5, false)] {
        harness.step();
        assert_eq!(
            drawn(&harness, &description).is_some(),
            stays,
            "{frame} s after the pointer left"
        );
    }
}

/// Crossing to the tooltip keeps it, for as long as the pointer is in it; it goes 0.4 s
/// after the pointer has left it.
#[test]
fn it_stays_while_the_pointer_is_in_it_and_goes_after_it_leaves() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    let frame = frame_of(&harness, &description);
    // Across the gap, within 0.4 s, and in.
    harness.hover_at(pos2(frame.right() + 4.0, frame.center().y));
    harness.step();
    harness.hover_at(frame.center());
    for _ in 0..12 {
        harness.step();
        assert!(
            drawn(&harness, &description).is_some(),
            "gone with the pointer in it"
        );
    }
    harness.hover_at(pos2(100.0, 250.0));
    for (after, stays) in [(0.0, true), (0.25, false)] {
        harness.step();
        assert_eq!(
            drawn(&harness, &description).is_some(),
            stays,
            "{after} s after the pointer left it"
        );
    }
}

/// Esc, a click elsewhere, a scroll or a key takes a tooltip the pointer has left away at
/// once.
#[test]
fn it_goes_at_once_on_esc_a_click_elsewhere_a_scroll_or_a_key() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let scroll = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -20.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    };
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let press = egui::Event::PointerButton {
        pos: pos2(100.0, 250.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Default::default(),
    };
    for (what, event) in [
        ("Esc", key(Key::Escape)),
        ("a key", key(Key::A)),
        ("a scroll", scroll),
        ("a click elsewhere", press),
    ] {
        let mut harness = three();
        rest_on(&mut harness, "Exposure", 1.0);
        harness.hover_at(pos2(100.0, 250.0));
        harness.step();
        assert!(
            drawn(&harness, &description).is_some(),
            "{what}: not lingering"
        );
        harness.event(event);
        harness.step();
        assert!(drawn(&harness, &description).is_none(), "{what}: it stayed");
    }
}

#[test]
fn a_click_hides_it_until_the_pointer_leaves_and_comes_back() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    assert!(drawn(&harness, &description).is_some());
    let at = header(&harness, "Exposure");
    let at = pos2(at.left() + 40.0, at.center().y);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        harness.run();
        assert!(drawn(&harness, &description).is_none(), "a click left it");
    }
    harness.run_steps(6);
    assert!(
        drawn(&harness, &description).is_none(),
        "back before leaving"
    );
    harness.hover_at(pos2(100.0, 250.0));
    harness.run_steps(2);
    rest_on(&mut harness, "Exposure", 1.0);
    assert!(
        drawn(&harness, &description).is_some(),
        "not back after leaving and returning"
    );
}

#[test]
fn holding_the_peek_keys_hides_it() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        false,
        &["tone_equalizer", "exposure", "orientation"],
    );
    harness.run();
    rest_on(&mut harness, "Exposure", 1.0);
    assert!(drawn(&harness, &description).is_some());
    harness.state_mut().peek = true;
    harness.run();
    assert!(drawn(&harness, &description).is_none());
}

#[test]
fn a_header_focused_by_a_key_shows_it_and_a_key_hides_it_until_the_focus_moves() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    harness.key_press(Key::Tab);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .focus();
    harness.run();
    assert!(drawn(&harness, &description).is_none());
    harness.run_steps(3);
    assert!(
        drawn(&harness, &description).is_some(),
        "not shown on focus"
    );
    // A key that leaves the focus where it is.
    harness.key_press(Key::A);
    harness.run_steps(4);
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Exposure")
            .accesskit_node()
            .is_focused(),
        "the key moved the focus"
    );
    assert!(drawn(&harness, &description).is_none(), "a key left it");
    // The focus moves on: the next header's shows.
    harness
        .get_by_role_and_label(Role::Button, "Orientation")
        .focus();
    harness.run();
    harness.run_steps(3);
    assert!(drawn(&harness, &tr.text("tool-orientation-description")).is_some());
}

/// Whether the header `name` has the keyboard's focus.
fn focused<State>(harness: &Harness<'_, State>, name: &str) -> bool {
    harness
        .get_by_role_and_label(Role::Button, name)
        .accesskit_node()
        .is_focused()
}

/// Presses `key` with `modifiers` until the header `name` has the focus, as a keyboard
/// user moves through the panel, and nothing after.
fn tab_to<State>(harness: &mut Harness<'_, State>, name: &str, modifiers: egui::Modifiers) {
    for _ in 0..30 {
        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();
        if focused(harness, name) {
            return;
        }
    }
    panic!("Tab never reached {name}");
}

/// A header reached by Tab, or Shift+Tab, alone shows its tooltip after the delay: the
/// key that brought the focus is no key that hides it.
#[test]
fn a_header_reached_by_tab_or_shift_tab_shows_it() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    tab_to(&mut harness, "Exposure", egui::Modifiers::NONE);
    harness.run_steps(3);
    assert!(
        drawn(&harness, &description).is_some(),
        "not shown after Tab"
    );

    tab_to(&mut harness, "Orientation", egui::Modifiers::NONE);
    tab_to(&mut harness, "Exposure", egui::Modifiers::SHIFT);
    assert!(drawn(&harness, &description).is_none(), "shown at once");
    harness.run_steps(3);
    assert!(
        drawn(&harness, &description).is_some(),
        "not shown after Shift+Tab"
    );
}

/// A key in the frame the pointer leaves the header it shows for hides the tooltip of the
/// header with the keyboard's focus, which takes the target then: the key that brings the
/// focus is the only one let through. Esc would clear egui's focus itself, so a letter.
#[test]
fn a_key_as_the_pointer_leaves_hides_the_focused_header_s() {
    let tr = english();
    let mut harness = three();
    tab_to(&mut harness, "Exposure", egui::Modifiers::NONE);
    rest_on(&mut harness, "Orientation", 1.0);
    assert!(drawn(&harness, &tr.text("tool-orientation-description")).is_some());
    assert!(focused(&harness, "Exposure"));
    // Both in one frame, which the harness's own queue would split into two.
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(pos2(100.0, 250.0)));
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::Key {
            key: Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.step();
    harness.run();
    harness.run_steps(6);
    assert!(focused(&harness, "Exposure"), "the key moved the focus");
    assert!(
        drawn(&harness, &tr.text("tool-exposure-description")).is_none(),
        "the focused header's shows after a key"
    );
}

/// The focused header's tooltip shows once another header's stay ends, with nothing more
/// from the person, each frame until then asking for the next: where the header that stays is drawn after the focused one, and where
/// it is drawn no more, as a tab switch takes it away.
#[test]
fn a_focused_header_s_shows_once_another_s_stay_ends() {
    let tr = english();
    let exposure = tr.text("tool-exposure-description");
    let orientation = tr.text("tool-orientation-description");
    for gone in [false, true] {
        let mut harness = three();
        tab_to(&mut harness, "Exposure", egui::Modifiers::NONE);
        rest_on(&mut harness, "Orientation", 1.0);
        assert!(drawn(&harness, &orientation).is_some(), "gone {gone}");
        harness.hover_at(pos2(100.0, 250.0));
        if gone {
            harness.state_mut().ids.retain(|id| *id != "orientation");
        }
        // Frame by frame, a quarter-second each: until it shows, a later frame is asked for.
        let mut shown = false;
        for step in 0..12 {
            harness.step();
            if drawn(&harness, &exposure).is_some() {
                shown = true;
                break;
            }
            let delay = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            assert!(
                delay < std::time::Duration::MAX,
                "gone {gone}, step {step}: no frame asked for"
            );
        }
        assert!(focused(&harness, "Exposure"), "gone {gone}");
        assert!(drawn(&harness, &orientation).is_none(), "gone {gone}");
        assert!(shown, "gone {gone}: the focused header's never shows");
    }
}

/// Esc hides it under the pointer too, where the focus has nothing to do with it, until
/// the pointer leaves.
#[test]
fn esc_hides_it_under_the_pointer() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    assert!(drawn(&harness, &description).is_some());
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(drawn(&harness, &description).is_none(), "Esc left it");
}

#[test]
fn a_scroll_hides_it() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    assert!(drawn(&harness, &description).is_some());
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -20.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    });
    harness.run_steps(4);
    assert!(drawn(&harness, &description).is_none(), "a scroll left it");
}

/// The rectangle the tooltip whose description is `text` fills: the frame's, found by its
/// fill round the description.
fn frame_of<State>(harness: &Harness<'_, State>, text: &str) -> Rect {
    let at = drawn(harness, text).expect("shown").pos;
    let raised = apertrust_ui::theme(&harness.ctx).colors.raised;
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.fill == raised && rect.rect.contains(at) => {
                Some(rect.rect)
            }
            _ => None,
        })
        .expect("its frame")
}

/// Beside the panel, a header near the window's foot moves the tooltip up to stay inside
/// the window, 8 points from its edge.
#[test]
fn beside_the_panel_it_moves_up_to_stay_in_the_window() {
    let tr = english();
    let description = tr.text("tool-white_balance-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        false,
        &[
            "tone_equalizer",
            "exposure",
            "orientation",
            "haze_removal",
            "colour_calibration",
            "primaries",
            "highlight_reconstruction",
            "white_balance",
        ],
    );
    harness.run();
    rest_on(&mut harness, "White Balance", 1.0);
    let frame = frame_of(&harness, &description);
    let at = header(&harness, "White Balance");
    assert!(frame.top() < at.top(), "{frame:?} not moved up from {at:?}");
    assert!((frame.bottom() - (300.0 - 8.0)).abs() < 1.0, "{frame:?}");
}

/// In a narrow window, a header near the window's foot puts the tooltip above it.
#[test]
fn in_a_narrow_window_it_flips_above_a_header_near_the_foot() {
    let tr = english();
    let description = tr.text("tool-white_balance-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(500.0, 360.0),
        320.0,
        false,
        &[
            "tone_equalizer",
            "exposure",
            "orientation",
            "haze_removal",
            "colour_calibration",
            "primaries",
            "highlight_reconstruction",
            "white_balance",
        ],
    );
    harness.run();
    rest_on(&mut harness, "White Balance", 1.0);
    let frame = frame_of(&harness, &description);
    let at = header(&harness, "White Balance");
    assert!(
        (frame.bottom() - (at.top() - 4.0)).abs() < 1.0,
        "{frame:?} not above {at:?}"
    );
    assert!((frame.left() - (180.0 + 4.0)).abs() < 1.0, "{frame:?}");
}

/// What it does, when to reach for it, the tag and the link are heard; the name only where
/// the header cuts it. A utility has no tag.
#[test]
fn screen_readers_hear_what_when_the_tag_and_the_link() {
    let tr = english();
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        false,
        &["exposure", "scopes"],
    );
    harness.run();
    let said = |name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .accesskit_node()
            .description()
            .unwrap_or_default()
    };
    assert_eq!(
        said("Exposure"),
        [
            tr.text("tool-exposure-description").as_str(),
            tr.text("tool-exposure-when").as_str(),
            "Captured light",
            "Exposure in the Guide",
        ]
        .join("\n")
    );
    assert_eq!(
        said("Scopes"),
        [
            tr.text("tool-scopes-description").as_str(),
            tr.text("tool-scopes-when").as_str(),
            "Scopes in the Guide",
        ]
        .join("\n")
    );
}

/// At the Tools panel's narrowest the header cuts Highlight Reconstruction's name, so
/// screen readers hear it in the tooltip's words; a name the header does not cut is not.
#[test]
fn screen_readers_hear_the_name_only_where_the_header_cuts_it() {
    let mut harness = scene(
        Builtin::Dark,
        vec2(680.0, 300.0),
        240.0,
        false,
        &["exposure", "highlight_reconstruction"],
    );
    harness.run();
    let said = |name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .accesskit_node()
            .description()
            .unwrap_or_default()
    };
    assert!(said("Highlight Reconstruction").starts_with("Highlight Reconstruction\n"));
    assert!(!said("Exposure").contains("Exposure\n"));
}

#[test]
fn beside_the_panel_it_is_260_wide_level_with_the_header_and_mirrored_on_the_start() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    for start in [false, true] {
        let mut harness = scene(
            Builtin::Dark,
            vec2(900.0, 300.0),
            320.0,
            start,
            &["tone_equalizer", "exposure", "orientation"],
        );
        harness.run();
        rest_on(&mut harness, "Exposure", 1.0);
        let frame = frame_of(&harness, &description);
        let at = header(&harness, "Exposure");
        assert!((frame.width() - 260.0).abs() < 0.5, "{start}: {frame:?}");
        assert!((frame.top() - at.top()).abs() < 1.0, "{start}: {frame:?}");
        if start {
            assert!((frame.left() - (320.0 + 8.0)).abs() < 1.0, "{frame:?}");
        } else {
            assert!(
                (frame.right() - (900.0 - 320.0 - 8.0)).abs() < 1.0,
                "{frame:?}"
            );
        }
    }
}

/// Where that side has under 268 points, it hangs 4 points under the header inside the
/// panel, 4 in from each side: the panel's width less 8, at most the 260 it is beside it.
#[test]
fn in_a_narrow_window_it_hangs_under_the_header_inside_the_panel() {
    let tr = english();
    let description = tr.text("tool-haze_removal-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(500.0, 360.0),
        320.0,
        false,
        &["primaries", "haze_removal", "orientation"],
    );
    harness.run();
    rest_on(&mut harness, "Haze Removal", 1.0);
    let frame = frame_of(&harness, &description);
    let at = header(&harness, "Haze Removal");
    assert!((frame.left() - (180.0 + 4.0)).abs() < 1.0, "{frame:?}");
    assert!((frame.width() - 260.0).abs() < 1.0, "{frame:?}");
    assert!((frame.top() - (at.bottom() + 4.0)).abs() < 1.0, "{frame:?}");
    harness.snapshot("section-about-narrow");
}

/// At the panel's narrowest the window leaves under 268 points beside it, whichever its
/// width, so it hangs inside the panel at 232.
#[test]
fn inside_the_narrowest_panel_it_is_232_wide() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(480.0, 360.0),
        240.0,
        false,
        &["tone_equalizer", "exposure", "orientation"],
    );
    harness.run();
    rest_on(&mut harness, "Exposure", 1.0);
    let frame = frame_of(&harness, &description);
    assert!((frame.width() - 232.0).abs() < 1.0, "{frame:?}");
    assert!((frame.left() - (240.0 + 4.0)).abs() < 1.0, "{frame:?}");
}

/// Top to bottom: the name with its tag at the line's right end, what it does, when to
/// reach for it, a hairline and the link; the words at 10 points in from the sides.
#[test]
fn it_reads_top_to_bottom_the_name_and_tag_what_when_and_the_link() {
    let tr = english();
    let what = tr.text("tool-exposure-description");
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    let frame = frame_of(&harness, &what);
    let words = |text: &str| {
        harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape)
                    if shape.galley.text() == text && frame.contains(shape.pos) =>
                {
                    Some(shape.clone())
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("{text} not drawn in the tooltip"))
    };
    let name = words("Exposure");
    let tag = words("Captured light");
    let when = words(&tr.text("tool-exposure-when"));
    let link = words("Exposure in the Guide");
    let what = words(&what);
    // The name at the left, the tag on its line at the right, 7 points in its pill.
    assert!(
        (name.pos.x - (frame.left() + 10.0)).abs() < 1.0,
        "{:?}",
        name.pos
    );
    assert!(
        (name.pos.y - (frame.top() + 8.0)).abs() < 1.0,
        "{:?}",
        name.pos
    );
    assert!(tag.pos.y > name.pos.y - 1.0 && tag.pos.y < name.pos.y + 18.0);
    let right = tag.pos.x + tag.galley.size().x + 7.0;
    assert!((right - (frame.right() - 10.0)).abs() < 1.5, "{right}");
    // What it does 3 points under the name, when to reach for it under that.
    assert!(
        (what.pos.y - (name.pos.y + 18.0 + 3.0)).abs() < 1.0,
        "{:?}",
        what.pos
    );
    assert!(when.pos.y > what.pos.y + what.galley.size().y);
    assert!(link.pos.y > when.pos.y + when.galley.size().y);
    // The link, after its icon, and the foot 9 points under it.
    assert!(link.pos.x > frame.left() + 10.0 + 12.0);
    assert!(
        (frame.bottom() - (link.pos.y + link.galley.size().y) - 9.0).abs() < 1.0,
        "{frame:?} {:?}",
        link.pos
    );
}

/// A utility has no tag, and says what it does, when to reach for it and the link alone.
#[test]
fn a_utility_has_no_tag() {
    let tr = english();
    let what = tr.text("tool-scopes-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        false,
        &["scopes", "exposure"],
    );
    harness.run();
    rest_on(&mut harness, "Scopes", 1.0);
    let frame = frame_of(&harness, &what);
    assert!((frame.width() - 260.0).abs() < 0.5, "{frame:?}");
    for tag in ["tool-tag-raw", "tool-tag-scene", "tool-tag-display"] {
        assert!(drawn(&harness, &tr.text(tag)).is_none(), "{tag}");
    }
    assert!(drawn(&harness, &tr.text("tool-scopes-when")).is_some());
    assert!(drawn(&harness, "Scopes in the Guide").is_some());
}

/// Where the name and the tag don't both fit on one line, the tag has a line of its own
/// under the name, still at the right.
#[test]
fn the_tag_goes_under_the_name_where_both_do_not_fit() {
    let tr = english();
    let what = tr.text("tool-dynamic_range-description");
    let mut harness = scene(
        Builtin::Dark,
        vec2(900.0, 400.0),
        320.0,
        false,
        &["dynamic_range", "exposure"],
    );
    harness.run();
    rest_on(&mut harness, "Dynamic Range", 1.0);
    let frame = frame_of(&harness, &what);
    let tag = drawn(&harness, &tr.text("tool-tag-scene-to-display")).expect("the tag");
    let name = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.text() == "Dynamic Range" && frame.contains(shape.pos) =>
            {
                Some(shape.clone())
            }
            _ => None,
        })
        .expect("the name");
    assert!(
        tag.pos.y >= name.pos.y + 18.0,
        "{:?} {:?}",
        tag.pos,
        name.pos
    );
    let right = tag.pos.x + tag.galley.size().x + 7.0;
    assert!((right - (frame.right() - 10.0)).abs() < 1.5, "{right}");
    // The tooltip is the taller for it: the name's line, 4 points, the pill, and 3 more to
    // what it does.
    let what = drawn(&harness, &what).expect("what it does");
    assert!(
        (what.pos.y - (name.pos.y + 18.0 + 4.0 + 18.0 + 3.0)).abs() < 1.0,
        "{:?} {:?}",
        what.pos,
        name.pos
    );
    harness.snapshot("section-about-tag-under-name");
}

/// A tag wider than the tooltip's content is elided, so its pill stays inside the tooltip: the
/// longest tag, German's, at the narrowest panel, 240 points, where the tooltip hangs inside
/// the panel and its content is 212 points wide.
#[test]
fn a_tag_too_wide_for_the_tooltip_is_elided_inside_it() {
    let german = Translator::new(apertrust_ui::Locale::De);
    let text = german.text("tool-tag-scene-to-display");
    let tag = text.clone();
    let mut harness = harness()
        .with_size(vec2(300.0, 300.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui(move |ui| {
            let rect = Rect::from_min_size(pos2(60.0, 0.0), vec2(240.0, 300.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let about = About {
                what: "Fits the scene’s light into what a screen can show.".to_owned(),
                when: "Usually left on.".to_owned(),
                tag: Some(AboutTag {
                    text: tag.clone(),
                    tint: Tint::SceneToDisplay,
                }),
                guide: true,
                photo: None,
            };
            Section::new("Dynamic Range", false)
                .about(about)
                .edits()
                .show(&mut child, |_| {});
        });
    harness.run();
    rest_on(&mut harness, "Dynamic Range", 1.0);
    let what = "Fits the scene’s light into what a screen can show.";
    let frame = frame_of(&harness, what);
    let words = drawn(&harness, &text).expect("the tag");
    assert!(words.galley.elided, "the tag was not cut");
    // The pill: the words and 7 points at each side, inside the content, 10 points in.
    let (left, right) = (words.pos.x - 7.0, words.pos.x + words.galley.size().x + 7.0);
    assert!(left >= frame.left() + 10.0 - 0.5, "{left} {frame:?}");
    assert!(right <= frame.right() - 10.0 + 0.5, "{right} {frame:?}");
    // And it is still the whole line's worth: it fills the content, as wide as it can be.
    assert!(right > frame.right() - 10.0 - 8.0, "{right} {frame:?}");
}

/// The link opens the tool's page in the Guide: a click on it is reported as
/// `SectionAction::Guide`, reached across the gap from the header, and nothing else in the
/// tooltip takes a click.
#[test]
fn a_click_on_the_link_asks_for_the_guide_and_nothing_else_does() {
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    let link = harness
        .get_by_role_and_label(Role::Link, "Exposure in the Guide")
        .rect();
    let frame = frame_of(&harness, &description);
    let click = |harness: &mut Harness<'_, Scene>, at: egui::Pos2| {
        harness.hover_at(at);
        harness.step();
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
            harness.step();
        }
    };
    // Across the gap, as a person's pointer goes, and a click on its words.
    harness.hover_at(pos2(frame.right() + 4.0, link.center().y));
    harness.step();
    click(&mut harness, pos2(frame.center().x, frame.top() + 30.0));
    assert!(
        harness.state().guided.is_empty(),
        "{:?}",
        harness.state().guided
    );
    assert!(
        drawn(&harness, &description).is_some(),
        "a click on its words hid it"
    );
    // The link.
    click(&mut harness, link.center());
    assert_eq!(harness.state().guided, ["exposure"]);
    // Neither click reached the photo under it.
    assert_eq!(harness.state().under, 0, "a click went through the tooltip");
}

/// It never takes the focus: the link is no stop for the keyboard, and asking a screen
/// reader's focus action of it does nothing.
#[test]
fn the_link_is_no_stop_for_the_keyboard() {
    let mut harness = three();
    rest_on(&mut harness, "Exposure", 1.0);
    let link = harness.get_by_role_and_label(Role::Link, "Exposure in the Guide");
    assert!(
        !link
            .accesskit_node()
            .data()
            .supports_action(egui::accesskit::Action::Focus),
        "the link can take the focus"
    );
    link.focus();
    harness.step();
    assert!(
        !harness
            .get_by_role_and_label(Role::Link, "Exposure in the Guide")
            .accesskit_node()
            .is_focused()
    );
}

/// A scene like [`scene`] whose tooltips carry their tool's photo.
fn with_photos(
    which: Builtin,
    size: egui::Vec2,
    panel: f32,
    ids: &[&'static str],
) -> Harness<'static, Scene> {
    let mut harness = scene(which, size, panel, false, ids);
    harness.state_mut().photos = true;
    harness.run();
    harness
}

/// The photo the tooltip in `frame` drew: the one rounded rectangle there filled from a
/// texture that is taller than a tag's pill.
fn photo_in<State>(harness: &Harness<'_, State>, frame: Rect) -> Option<Rect> {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.brush.is_some()
                    && rect.rect.height() > 60.0
                    && frame.contains_rect(rect.rect) =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
}

/// The text `text` drawn inside `frame`, if it was.
fn words_in<State>(harness: &Harness<'_, State>, frame: Rect, text: &str) -> Option<TextShape> {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.text() == text && frame.contains(shape.pos) =>
            {
                Some(shape.clone())
            }
            _ => None,
        })
}

/// The photo is 240 by 160 in the 260 wide tooltip, 8 points under what the tool does, and
/// when to reach for it is 7 under the photo; the tooltip is that much taller than one
/// without the photo, which has 3 points between the two.
#[test]
fn the_photo_goes_under_what_it_does_and_when_to_reach_for_it_under_the_photo() {
    let tr = english();
    let what = tr.text("tool-exposure-description");
    let when = tr.text("tool-exposure-when");
    let mut plain = three();
    rest_on(&mut plain, "Exposure", 1.0);
    let bare = frame_of(&plain, &what);
    assert!(photo_in(&plain, bare).is_none(), "a photo nobody asked for");

    let mut harness = with_photos(
        Builtin::Dark,
        vec2(900.0, 300.0),
        320.0,
        &["tone_equalizer", "exposure", "orientation"],
    );
    rest_on(&mut harness, "Exposure", 1.0);
    let frame = frame_of(&harness, &what);
    let photo = photo_in(&harness, frame).expect("the photo");
    assert!((photo.width() - 240.0).abs() < 0.5, "{photo:?}");
    assert!((photo.height() - 160.0).abs() < 0.5, "{photo:?}");
    assert!(
        (photo.left() - (frame.left() + 10.0)).abs() < 0.5,
        "{photo:?}"
    );
    let what = words_in(&harness, frame, &what).expect("what it does");
    let when = words_in(&harness, frame, &when).expect("when to reach for it");
    let what_foot = what.pos.y + what.galley.size().y;
    assert!((photo.top() - (what_foot + 8.0)).abs() < 1.0, "{photo:?}");
    assert!(
        (when.pos.y - (photo.bottom() + 7.0)).abs() < 1.0,
        "{photo:?}"
    );
    let grown = frame.height() - bare.height();
    assert!((grown - (8.0 + 160.0 + (7.0 - 3.0))).abs() < 1.0, "{grown}");
}

/// Inside a narrow panel the photo keeps its 3:2 shape at the tooltip's width.
#[test]
fn inside_the_panel_the_photo_keeps_its_three_to_two_shape() {
    let tr = english();
    let what = tr.text("tool-exposure-description");
    let mut harness = with_photos(
        Builtin::Dark,
        vec2(480.0, 400.0),
        240.0,
        &["tone_equalizer", "exposure", "orientation"],
    );
    rest_on(&mut harness, "Exposure", 1.0);
    let frame = frame_of(&harness, &what);
    assert!((frame.width() - 232.0).abs() < 1.0, "{frame:?}");
    let photo = photo_in(&harness, frame).expect("the photo");
    assert!((photo.width() - 212.0).abs() < 1.0, "{photo:?}");
    assert!((photo.height() - 141.0).abs() < 1.0, "{photo:?}");
}

/// In a wide panel the tooltip inside it is no wider than beside it, so its photo is 240 by
/// 160 and it does not grow to cover the panel's tabs.
#[test]
fn inside_a_wide_panel_the_tooltip_and_its_photo_are_no_larger() {
    let tr = english();
    let what = tr.text("tool-orientation-description");
    let mut harness = with_photos(
        Builtin::Dark,
        vec2(560.0, 740.0),
        540.0,
        &["tone_equalizer", "exposure", "orientation"],
    );
    rest_on(&mut harness, "Orientation", 1.0);
    let frame = frame_of(&harness, &what);
    assert!((frame.width() - 260.0).abs() < 1.0, "{frame:?}");
    let photo = photo_in(&harness, frame).expect("the photo");
    assert!((photo.width() - 240.0).abs() < 0.5, "{photo:?}");
    assert!((photo.height() - 160.0).abs() < 0.5, "{photo:?}");
}

/// A split photo has Before and After in its bottom corners, the sensor's mosaic Mosaic and
/// After, a turned photo the quarter-turn badge at its top right, and one that only shows
/// its shape nothing; the words are 5 points in from the photo's edges.
#[test]
fn what_the_tool_shows_decides_what_is_drawn_over_its_photo() {
    let tr = english();
    let mut harness = with_photos(
        Builtin::Dark,
        vec2(900.0, 600.0),
        320.0,
        &["exposure", "demosaic", "orientation", "crop"],
    );
    let check = |harness: &mut Harness<'static, Scene>, name: &str, id: &str, labels: &[&str]| {
        rest_on(harness, name, 1.0);
        let what = tr.text(&format!("tool-{id}-description"));
        let frame = frame_of(harness, &what);
        let photo = photo_in(harness, frame).unwrap_or_else(|| panic!("{id}: the photo"));
        for label in ["Before", "After", "Mosaic"] {
            let seen = words_in(harness, frame, label);
            assert_eq!(seen.is_some(), labels.contains(&label), "{id}: {label}");
            if let Some(seen) = seen {
                assert!(photo.contains(seen.pos), "{id}: {label} in the photo");
                assert!(
                    seen.pos.y > photo.bottom() - 25.0,
                    "{id}: {label} at the foot"
                );
            }
        }
        if let [left, right] = labels {
            let left = words_in(harness, frame, left).expect("the left label");
            let right = words_in(harness, frame, right).expect("the right label");
            assert!(
                (left.pos.x - (photo.left() + 5.0 + 5.0)).abs() < 1.0,
                "{id}: {:?}",
                left.pos
            );
            let end = right.pos.x + right.galley.size().x + 5.0;
            assert!((end - (photo.right() - 5.0)).abs() < 1.5, "{id}: {end}");
        }
        let badge = harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) if photo.contains(circle.center) => Some(*circle),
                _ => None,
            });
        badge.map(|circle| (photo, circle))
    };
    assert!(check(&mut harness, "Exposure", "exposure", &["Before", "After"]).is_none());
    assert!(check(&mut harness, "Demosaic", "demosaic", &["Mosaic", "After"]).is_none());
    let (photo, badge) = check(&mut harness, "Orientation", "orientation", &[])
        .expect("a badge over the turned photo");
    assert!((badge.radius - 13.0).abs() < 0.1, "{badge:?}");
    assert!(
        (badge.center.x - (photo.right() - 6.0 - 13.0)).abs() < 1.0,
        "{badge:?}"
    );
    assert!(
        (badge.center.y - (photo.top() + 6.0 + 13.0)).abs() < 1.0,
        "{badge:?}"
    );
    assert!(check(&mut harness, "Crop", "crop", &[]).is_none());
}

/// What a tree says of each of its nodes that the tooltip adds: role, label and description,
/// the same as what a screen reader is given, in the order of the tree.
fn said_by_tree<State>(
    harness: &Harness<'_, State>,
) -> Vec<(Role, Option<String>, Option<String>)> {
    (harness.root().children_recursive())
        .map(|node| node.accesskit_node())
        .map(|node| {
            (
                node.role(),
                node.label().map(|label| label.to_string()),
                node.description().map(|text| text.to_string()),
            )
        })
        .collect()
}

/// The photo is silent: a tooltip with it is described to a screen reader as one without, and
/// its tree holds no node of the photo nor of the labels drawn on it.
#[test]
fn a_screen_reader_does_not_hear_the_photo() {
    let ids = ["exposure", "orientation"];
    let tr = english();
    let description = tr.text("tool-exposure-description");
    let said = |photos: bool| {
        let mut harness = scene(Builtin::Dark, vec2(900.0, 300.0), 320.0, false, &ids);
        harness.state_mut().photos = photos;
        harness.run();
        // Open past its delay, so that the tooltip, photo and all, is in the tree.
        rest_on(&mut harness, "Exposure", 1.0);
        let frame = frame_of(&harness, &description);
        let photo = photo_in(&harness, frame);
        assert_eq!(
            photo.is_some(),
            photos,
            "the photo's drawing, photos {photos}"
        );
        // Before and After are drawn over the photo, for the eye alone.
        for label in [
            tr.text("section-about-before"),
            tr.text("section-about-after"),
        ] {
            assert_eq!(
                drawn(&harness, &label).is_some(),
                photos,
                "{label}, photos {photos}"
            );
            assert!(
                harness.query_by_label(&label).is_none(),
                "{label} in the tree"
            );
        }
        assert!(
            harness.query_by_role(Role::Image).is_none(),
            "an image node"
        );
        let header = harness
            .get_by_role_and_label(Role::Button, "Exposure")
            .accesskit_node()
            .description()
            .unwrap_or_default();
        (header, said_by_tree(&harness))
    };
    let (with, tree_with) = said(true);
    let (without, tree_without) = said(false);
    assert_eq!(with, without);
    assert_eq!(tree_with, tree_without, "the photo added a node");
}

#[test]
fn the_tooltip_with_a_split_photo_in_the_dark_theme() {
    let mut harness = with_photos(
        Builtin::Dark,
        vec2(720.0, 520.0),
        280.0,
        &["tone_equalizer", "exposure", "orientation"],
    );
    rest_on(&mut harness, "Exposure", 1.0);
    harness.snapshot("section-about-photo-split");
}

#[test]
fn the_tooltip_with_the_mosaic_in_the_light_theme() {
    let mut harness = with_photos(
        Builtin::Light,
        vec2(720.0, 520.0),
        280.0,
        &["primaries", "demosaic", "exposure"],
    );
    rest_on(&mut harness, "Demosaic", 1.0);
    harness.snapshot("section-about-photo-mosaic");
}

#[test]
fn the_tooltip_with_a_turned_photo_in_the_high_contrast_theme() {
    let mut harness = with_photos(
        Builtin::HighContrast,
        vec2(720.0, 520.0),
        280.0,
        &["exposure", "orientation", "crop"],
    );
    rest_on(&mut harness, "Orientation", 1.0);
    harness.snapshot("section-about-photo-turn");
}

#[test]
fn the_tooltip_in_the_dark_theme() {
    let mut harness = scene(
        Builtin::Dark,
        vec2(720.0, 300.0),
        280.0,
        false,
        &[
            "tone_equalizer",
            "exposure",
            "orientation",
            "highlight_reconstruction",
        ],
    );
    harness.run();
    rest_on(&mut harness, "Exposure", 1.0);
    harness.snapshot("section-about-dark");
}

#[test]
fn the_tooltip_in_the_light_theme() {
    let mut harness = scene(
        Builtin::Light,
        vec2(720.0, 300.0),
        280.0,
        false,
        &["primaries", "colour_calibration", "exposure"],
    );
    harness.run();
    rest_on(&mut harness, "Colour Calibration", 1.0);
    harness.snapshot("section-about-light");
}

#[test]
fn the_tooltip_in_the_high_contrast_theme() {
    let mut harness = scene(
        Builtin::HighContrast,
        vec2(720.0, 300.0),
        280.0,
        false,
        &[
            "highlight_reconstruction",
            "white_balance",
            "raw_black_white_point",
        ],
    );
    harness.run();
    rest_on(&mut harness, "White Balance", 1.0);
    harness.snapshot("section-about-high-contrast");
}

/// At the Tools panel's narrowest, 240 points, the header cuts Highlight reconstruction's
/// name, so the tooltip starts with it whole, here with the header focused by a key.
#[test]
fn a_name_the_header_cuts_comes_first_whole() {
    let mut harness = scene(
        Builtin::Dark,
        vec2(680.0, 300.0),
        240.0,
        false,
        &[
            "white_balance",
            "highlight_reconstruction",
            "raw_black_white_point",
        ],
    );
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Highlight Reconstruction")
        .focus();
    harness.run();
    harness.run_steps(3);
    let whole = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text)
            if text.galley.text() == "Highlight Reconstruction" && !text.galley.elided)
    });
    assert!(whole, "the name is not drawn whole");
    harness.snapshot("section-about-cut-name");
}
