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

//! A tool's rocker and a section header's slot (decision 115), checked by what they paint,
//! what a click and a key do, and what screen readers hear.

mod common;

use apertrust_ui::components::{
    ButtonState, IconButton, Rocker, RockerForm, Section, SectionAction, SectionOutput, Slot,
};
use apertrust_ui::gallery::Gallery;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Icon, Mode, Theme};
use egui::accesskit::{Role, Toggled};
use egui::epaint::TextShape;
use egui::{Color32, CornerRadius, Key, Pos2, Rect, Shape};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

/// The shapes a frame painted, flattened.
fn shapes(harness: &Harness<'_, impl Sized>) -> Vec<Shape> {
    fn flat(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| flat(s, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        flat(&clipped.shape, &mut out);
    }
    out
}

/// A rocker alone, in `form`, and how many clicks it reported.
fn alone(theme: Theme, form: RockerForm, enabled: bool) -> Harness<'static, usize> {
    let mut harness = harness()
        .with_size(egui::vec2(120.0, 60.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, theme.clone()))
        .build_ui_state(
            move |ui, clicks: &mut usize| {
                if Rocker::new(form, "Apply Vignetting")
                    .enabled(enabled)
                    .show(ui)
                    .clicked()
                {
                    *clicks += 1;
                }
            },
            0,
        );
    harness.run();
    harness
}

/// The rocker's own rectangle a frame painted: the filled one `rocker_width` wide.
fn rocker_rect(harness: &Harness<'_, impl Sized>, t: &Theme) -> Rect {
    shapes(harness)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Rect(r) if (r.rect.width() - t.sizes.rocker_width).abs() < 0.01 => Some(r.rect),
            _ => None,
        })
        .expect("a rocker was painted")
}

/// Clicks at `at` with the pointer, as a person would where no node is.
fn click_at(harness: &mut Harness<'_, impl Sized>, at: Pos2) {
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

/// The shape and the mark carry the form; at rest a rocker applied, On or Fixed, is drawn
/// in `text` and one Off in the dimmer `rocker`, so the tools applied stand out.
#[test]
fn each_form_is_drawn_by_its_shape_in_text_while_applied_and_grey_while_off() {
    for which in Builtin::ALL {
        let t = Theme::builtin(which);
        let c = &t.colors;
        for form in RockerForm::ALL {
            let harness = alone(t.clone(), form, true);
            let line = match form {
                RockerForm::On | RockerForm::Fixed => c.text,
                RockerForm::Off => c.rocker,
            };
            let rocker = rocker_rect(&harness, &t);
            assert_eq!(
                (rocker.width(), rocker.height()),
                (t.sizes.rocker_width, t.sizes.rocker_height),
                "{which:?} {form:?}"
            );
            let paddle = 2.0 / 3.0 * t.sizes.rocker_width;
            let mut filled = Vec::new();
            let mut circles = 0;
            let mut lines = Vec::new();
            for shape in shapes(&harness) {
                match shape {
                    // The rocker's own, not the panel's under it.
                    Shape::Rect(r)
                        if r.fill != Color32::TRANSPARENT && rocker.contains_rect(r.rect) =>
                    {
                        // The paddle and the track rounded alike on every corner, 2 units,
                        // the paddle flush, the track's full height.
                        let u = rocker.height() / 12.0;
                        assert_eq!(r.corner_radius, CornerRadius::from(2.0 * u), "{which:?}");
                        assert_eq!(r.rect.height(), rocker.height(), "{which:?} {form:?}");
                        filled.push((r.rect, r.fill));
                    }
                    Shape::Circle(o) => {
                        assert_eq!(o.stroke.color, c.rocker_mark, "{which:?} {form:?}");
                        // O's outer edge as high as I, 2.65 to 9.35 of the 12 units.
                        let u = rocker.height() / 12.0;
                        let outer = 2.0 * o.radius + o.stroke.width;
                        assert!((outer - 6.7 * u).abs() < 0.01, "{which:?}: {outer}");
                        assert_eq!(o.stroke.width, 1.5 * u, "{which:?}");
                        circles += 1;
                    }
                    Shape::LineSegment { points, stroke } => lines.push((points, stroke.color)),
                    _ => {}
                }
            }
            // Never the accent: every fill is its form's paddle or its track, `button` On and
            // `sunken` Off, or high contrast's ground.
            let track = match form {
                _ if c.button_edge.a() > 0 => c.rocker_ground,
                RockerForm::On => c.button,
                RockerForm::Off | RockerForm::Fixed => c.sunken,
            };
            for (_, fill) in &filled {
                assert!([line, track].contains(fill), "{which:?} {form:?}");
            }
            let paddles: Vec<Rect> = filled
                .iter()
                .filter(|(rect, fill)| *fill == line && (rect.width() - paddle).abs() < 0.01)
                .map(|(rect, _)| *rect)
                .collect();
            match form {
                // A filled paddle on the right, I on it.
                RockerForm::On => {
                    assert_eq!(paddles.len(), 1, "{which:?}");
                    assert_eq!(paddles[0].right(), rocker.right(), "{which:?}");
                    assert_eq!(circles, 0, "{which:?}");
                    assert_eq!(lines.len(), 1, "{which:?}");
                    assert_eq!(lines[0].1, c.rocker_mark, "{which:?}");
                    assert!(paddles[0].x_range().contains(lines[0].0[0].x), "{which:?}");
                    let [a, b] = lines[0].0;
                    let u = rocker.height() / 12.0;
                    assert!(((b.y - a.y) - 6.7 * u).abs() < 0.01, "{which:?}");
                }
                // On mirrored: a filled paddle on the left, O on it in I's colour.
                RockerForm::Off => {
                    assert_eq!(paddles.len(), 1, "{which:?}");
                    assert_eq!(paddles[0].left(), rocker.left(), "{which:?}");
                    assert_eq!(circles, 1, "{which:?}");
                    assert!(lines.is_empty(), "{which:?}");
                }
                // Filled end to end, at full strength, with I.
                RockerForm::Fixed => {
                    assert!(filled.contains(&(rocker, line)), "{which:?}");
                    assert_eq!(circles, 0, "{which:?}");
                    assert_eq!(lines.len(), 1, "{which:?}");
                    assert_eq!(lines[0].1, c.rocker_mark, "{which:?}");
                }
            }
        }
    }
}

#[test]
fn a_rocker_is_a_toggle_button_with_one_name_and_its_pressed_state() {
    for (form, toggled) in [
        (RockerForm::On, Toggled::True),
        (RockerForm::Off, Toggled::False),
    ] {
        let harness = alone(Theme::default(), form, true);
        let node = harness.get_by_role_and_label(Role::Button, "Apply Vignetting");
        assert_eq!(node.accesskit_node().toggled(), Some(toggled), "{form:?}");
    }
}

#[test]
fn a_click_or_space_on_a_rocker_reports_a_click() {
    let mut harness = alone(Theme::default(), RockerForm::Off, true);
    harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .click();
    harness.run();
    assert_eq!(*harness.state(), 1);
    harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(*harness.state(), 2);
}

/// Off and no button, as an always-on tool the photo does not run (decision 115): drawn
/// off, O and the divider, out of the tree, its click the header's.
#[test]
fn an_off_rocker_that_is_no_button_is_drawn_off_and_its_click_opens_the_section() {
    let mut harness = two_with(RockerForm::Off, true);
    assert!(harness.query_by_label("Apply Vignetting").is_none());
    let circles = shapes(&harness)
        .iter()
        .filter(|shape| matches!(shape, Shape::Circle(_)))
        .count();
    assert_eq!(circles, 1, "its O");
    let rocker = rocker_rect(&harness, &Theme::default());
    let header = harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .rect();
    assert!(header.contains_rect(rocker));
    click_at(&mut harness, rocker.center());
    assert_eq!(harness.state().tool, vec![SectionAction::Toggle]);
}

#[test]
fn a_fixed_rocker_is_no_button_and_takes_no_click() {
    let mut harness = alone(Theme::default(), RockerForm::Fixed, true);
    assert!(harness.query_by_label("Apply Vignetting").is_none());
    let t = Theme::default();
    let at = rocker_rect(&harness, &t).center();
    click_at(&mut harness, at);
    harness.key_press(Key::Tab);
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(*harness.state(), 0);
}

#[test]
fn a_rocker_that_cannot_run_keeps_its_form_and_takes_no_click() {
    let mut harness = alone(Theme::default(), RockerForm::On, false);
    let node = harness.get_by_role_and_label(Role::Button, "Apply Vignetting");
    assert!(node.accesskit_node().is_disabled());
    assert_eq!(node.accesskit_node().toggled(), Some(Toggled::True));
    node.click();
    harness.run();
    assert_eq!(*harness.state(), 0);
}

#[test]
fn a_rocker_s_target_is_the_slot_and_touch_mode_s_larger_slot() {
    let harness = alone(Theme::default(), RockerForm::On, true);
    let target = harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .rect();
    assert_eq!((target.width(), target.height()), (24.0, 34.0));
    // Touch mode is a second set of token values (decision 94): its slot 44 wide and its
    // header 48 high, the rocker in it the same 18 × 12.
    let touch = Theme::default().in_mode(Mode::Touch);
    let harness = alone(touch.clone(), RockerForm::On, true);
    let target = harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .rect();
    assert_eq!((target.width(), target.height()), (44.0, 48.0));
    let rocker = rocker_rect(&harness, &touch);
    assert_eq!((rocker.width(), rocker.height()), (18.0, 12.0));
    assert!(target.contains_rect(rocker));
}

/// A processing tool's section and a utility's, each with its slot, and what they reported.
#[derive(Default)]
struct Two {
    tool: Vec<SectionAction>,
    utility: Vec<SectionAction>,
    form: Option<RockerForm>,
    /// Whether the tool's rocker is no button ([`Rocker::button`]).
    inert: bool,
}

fn two(form: RockerForm) -> Harness<'static, Two> {
    two_with(form, false)
}

fn two_with(form: RockerForm, inert: bool) -> Harness<'static, Two> {
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, two: &mut Two| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let form = two.form.unwrap_or(RockerForm::On);
                let out: SectionOutput = Section::new("Vignetting", false)
                    .edits()
                    .slot(Slot::Rocker(
                        Rocker::new(form, "Apply Vignetting").button(!two.inert),
                    ))
                    .show(ui, |_| {});
                two.tool.extend(out.actions);
                let out = Section::new("History", false)
                    .slot(Slot::Icon(Icon::History))
                    .show(ui, |_| {});
                two.utility.extend(out.actions);
            },
            Two {
                form: Some(form),
                inert,
                ..Two::default()
            },
        );
    harness.run();
    harness
}

#[test]
fn the_rocker_never_opens_the_section_and_the_header_never_toggles_the_tool() {
    let mut harness = two(RockerForm::On);
    harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .click();
    harness.run();
    assert_eq!(harness.state().tool, vec![SectionAction::Rocker]);
    harness.state_mut().tool.clear();
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .click();
    harness.run();
    assert_eq!(harness.state().tool, vec![SectionAction::Toggle]);
}

#[test]
fn the_rocker_keeps_its_id_as_a_section_above_opens() {
    // Whether the section above is open, and the rocker's id each frame.
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (open, rocker): &mut (bool, Option<egui::Id>)| {
                Section::new("Grain", *open).edits().show(ui, |ui| {
                    ui.label("Coarseness");
                });
                let out = Section::new("Vignetting", false)
                    .edits()
                    .slot(Slot::Rocker(Rocker::new(
                        RockerForm::On,
                        "Apply Vignetting",
                    )))
                    .show(ui, |_| {});
                *rocker = out.rocker;
            },
            (false, None),
        );
    harness.run();
    let closed = harness.state().1.expect("the rocker is a button");
    harness.state_mut().0 = true;
    harness.run();
    assert_eq!(harness.state().1, Some(closed));
}

#[test]
fn the_rocker_is_a_focus_stop_before_the_header_s_own() {
    let mut harness = two(RockerForm::Off);
    harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Vignetting")
            .is_focused()
    );
    // Space on the focused rocker toggles the tool, never the section.
    harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(harness.state().tool, vec![SectionAction::Rocker]);
}

#[test]
fn a_click_on_a_fixed_rocker_opens_its_section_as_the_header_s() {
    let mut harness = two(RockerForm::Fixed);
    assert!(harness.query_by_label("Apply Vignetting").is_none());
    let header = harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .rect();
    // No button: the header's toggle runs under it.
    let rocker = rocker_rect(&harness, &Theme::default());
    assert!(header.contains_rect(rocker));
    click_at(&mut harness, rocker.center());
    assert_eq!(harness.state().tool, vec![SectionAction::Toggle]);
}

#[test]
fn a_click_on_a_utility_s_icon_opens_its_section_and_the_icon_is_hidden() {
    let mut harness = two(RockerForm::On);
    let header = harness
        .get_by_role_and_label(Role::Button, "History")
        .rect();
    // The icon is decoration, the header's toggle starting 2 points from the section's
    // edge and the slot's middle at 16: the header is the only node there.
    let at = egui::pos2(header.left() + 14.0, header.center().y);
    assert!(header.contains(at));
    click_at(&mut harness, at);
    assert_eq!(harness.state().utility, vec![SectionAction::Toggle]);
    assert!(harness.state().tool.is_empty());
}

#[test]
fn every_title_starts_at_one_edge_whatever_fills_the_slot() {
    let harness = two(RockerForm::On);
    let starts: Vec<f32> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Text(TextShape { pos, galley, .. })
                if ["Vignetting", "History"].contains(&galley.text()) =>
            {
                Some(pos.x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0], starts[1]);
    // 8 points after the slot, where the rocker's header's toggle starts.
    let toggle = harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .rect();
    assert_eq!(starts[0], toggle.left() + 8.0);
}

/// The rocker's forms in each state and the header slots, in every built-in theme.
#[test]
fn the_rocker_and_the_header_slots_in_every_theme() {
    let mut results = SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "rocker-dark"),
        (Builtin::Grey, "rocker-grey"),
        (Builtin::Light, "rocker-light"),
        (Builtin::HighContrast, "rocker-high-contrast"),
    ] {
        let size = egui::vec2(560.0, 330.0);
        results.extend(common::photograph_section(
            which,
            size,
            name,
            Gallery::show_header_slots,
        ));
    }
    results.unwrap();
}

/// Like the header's icon buttons, the rocker draws no plate in any state, and its focus
/// ring is theirs, round the whole slot.
#[test]
fn the_pinned_states_draw_no_plate_and_the_ring_round_the_slot() {
    let t = Theme::default();
    let c = &t.colors;
    let pinned = |state: ButtonState| {
        let mut harness = harness()
            .with_size(egui::vec2(120.0, 60.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui(move |ui| {
                Rocker::new(RockerForm::On, "Apply Vignetting")
                    .state(state)
                    .show(ui);
            });
        harness.run();
        harness
    };
    let plate = |harness: &Harness<'_>| {
        shapes(harness).into_iter().any(|shape| {
            matches!(shape, Shape::Rect(r) if r.rect.width() == t.sizes.section_slot
                && r.fill != Color32::TRANSPARENT && r.fill != c.panel)
        })
    };
    let ring = |harness: &Harness<'_>| {
        shapes(harness).into_iter().find_map(|shape| match shape {
            Shape::Rect(r) if r.stroke.color == c.focus_ring => Some(r.rect),
            _ => None,
        })
    };
    for state in ButtonState::ALL {
        assert!(!plate(&pinned(state)), "{state:?}");
    }
    assert!(ring(&pinned(ButtonState::Rest)).is_none());
    let ring = ring(&pinned(ButtonState::Focus)).expect("a focus ring");
    assert!(ring.width() >= t.sizes.section_slot, "{ring:?}");
}

/// The colour an icon button's icon is drawn in, in `state`: its image's tint.
fn icon_colour(theme: Theme, state: ButtonState) -> Color32 {
    let mut harness = harness()
        .with_size(egui::vec2(120.0, 60.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, theme.clone()))
        .build_ui(move |ui| {
            IconButton::new(Icon::Reset, "Reset Vignetting")
                .state(state)
                .show(ui);
        });
    harness.run();
    shapes(&harness)
        .into_iter()
        .find_map(|shape| match shape {
            // The icon is an image, its vertices' colour its tint.
            Shape::Mesh(mesh) => mesh.vertices.first().map(|v| v.color),
            _ => None,
        })
        .expect("an icon")
}

/// Under the pointer, held down and disabled, the rocker's paddle takes the colour of the
/// header's icon buttons' icons (↺, presets, ⋯), in every theme; at rest and focused it
/// keeps its form's colour, `text` On and `rocker` Off. Its track follows its form and state,
/// after the Switch's but `sunken_hover` Off under the pointer and `sunken` disabled On too,
/// with no outline, but in high contrast, whose plates have an edge: `rocker_ground`
/// outlined in the paddle's colour.
#[test]
fn the_rocker_s_paddle_follows_the_header_buttons_and_its_track_its_form_and_state() {
    for which in Builtin::ALL {
        let t = Theme::builtin(which);
        let c = &t.colors;
        let edged = c.button_edge.a() > 0;
        for form in [RockerForm::Off, RockerForm::On] {
            for state in ButtonState::ALL {
                let theme = t.clone();
                let mut harness = harness()
                    .with_size(egui::vec2(120.0, 60.0))
                    .with_context_setup(move |ctx| apertrust_ui::install(ctx, theme.clone()))
                    .build_ui(move |ui| {
                        Rocker::new(form, "Apply Vignetting").state(state).show(ui);
                    });
                harness.run();
                let width = |w: f32, r: &egui::epaint::RectShape| (r.rect.width() - w).abs() < 0.01;
                let rects: Vec<_> = shapes(&harness)
                    .into_iter()
                    .filter_map(|shape| match shape {
                        Shape::Rect(r) => Some(r),
                        _ => None,
                    })
                    .collect();
                let paddle = rects
                    .iter()
                    .find(|r| width(2.0 / 3.0 * t.sizes.rocker_width, r))
                    .expect("a paddle");
                let track = rects
                    .iter()
                    .find(|r| width(t.sizes.rocker_width, r) && r.fill != Color32::TRANSPARENT)
                    .expect("a track");
                let outline = rects
                    .iter()
                    .find(|r| width(t.sizes.rocker_width, r) && r.stroke.width > 0.0);
                let expected = match state {
                    ButtonState::Rest | ButtonState::Focus if form == RockerForm::On => c.text,
                    ButtonState::Rest | ButtonState::Focus => c.rocker,
                    _ => icon_colour(t.clone(), state),
                };
                assert_eq!(paddle.fill, expected, "{which:?} {form:?} {state:?}");
                let on = form == RockerForm::On;
                let ground = match state {
                    _ if edged => c.rocker_ground,
                    ButtonState::Rest | ButtonState::Focus if on => c.button,
                    ButtonState::Rest | ButtonState::Focus => c.sunken,
                    ButtonState::Hover if on => c.button_hover,
                    ButtonState::Hover => c.sunken_hover,
                    ButtonState::Pressed => c.button_pressed,
                    ButtonState::Disabled => c.sunken,
                };
                assert_eq!(track.fill, ground, "{which:?} {form:?} {state:?}");
                let outline = outline.map(|r| r.stroke.color);
                let wanted = edged.then_some(expected);
                assert_eq!(outline, wanted, "{which:?} {form:?} {state:?}");
            }
        }
    }
}

/// With the accent asked for, an On rocker's paddle is `accent` at rest and focused,
/// `accent_hover` under the pointer, `accent_pressed` held down and `text_disabled` disabled,
/// I on it in `text_on_accent` where it is lit by the accent and `rocker_mark` disabled; its
/// track and, in high contrast, its outline in the paddle's colour as they are without. Off and
/// Fixed are drawn as ever, asked or not; and not asked, On's paddle is `text`.
#[test]
fn the_accent_draws_an_on_rocker_s_paddle_in_it_and_nothing_else() {
    for which in Builtin::ALL {
        let t = Theme::builtin(which);
        let c = &t.colors;
        let edged = c.button_edge.a() > 0;
        for form in RockerForm::ALL {
            for state in ButtonState::ALL {
                let drawn = |accent: bool| {
                    let theme = t.clone();
                    let mut harness = harness()
                        .with_size(egui::vec2(120.0, 60.0))
                        .with_context_setup(move |ctx| apertrust_ui::install(ctx, theme.clone()))
                        .build_ui(move |ui| {
                            Rocker::new(form, "Apply Vignetting")
                                .accent(accent)
                                .state(state)
                                .show(ui);
                        });
                    harness.run();
                    let shapes = shapes(&harness);
                    let paddle = shapes.iter().find_map(|shape| match shape {
                        Shape::Rect(r)
                            if (r.rect.width() - 2.0 / 3.0 * t.sizes.rocker_width).abs() < 0.01 =>
                        {
                            Some(r.fill)
                        }
                        _ => None,
                    });
                    let track = shapes.iter().find_map(|shape| match shape {
                        Shape::Rect(r)
                            if (r.rect.width() - t.sizes.rocker_width).abs() < 0.01
                                && r.fill != Color32::TRANSPARENT =>
                        {
                            Some(r.fill)
                        }
                        _ => None,
                    });
                    let outline = shapes.iter().find_map(|shape| match shape {
                        Shape::Rect(r)
                            if (r.rect.width() - t.sizes.rocker_width).abs() < 0.01
                                && r.stroke.width > 0.0 =>
                        {
                            Some(r.stroke.color)
                        }
                        _ => None,
                    });
                    let mark = shapes.iter().find_map(|shape| match shape {
                        Shape::LineSegment { stroke, .. } => Some(stroke.color),
                        Shape::Circle(o) => Some(o.stroke.color),
                        _ => None,
                    });
                    (paddle, track, outline, mark)
                };
                let (plain, asked) = (drawn(false), drawn(true));
                let context = format!("{which:?} {form:?} {state:?}");
                if form != RockerForm::On {
                    assert_eq!(asked, plain, "{context}");
                    continue;
                }
                let paddle = match state {
                    ButtonState::Rest | ButtonState::Focus => c.accent,
                    ButtonState::Hover => c.accent_hover,
                    ButtonState::Pressed => c.accent_pressed,
                    ButtonState::Disabled => c.text_disabled,
                };
                let mark = if state == ButtonState::Disabled {
                    c.rocker_mark
                } else {
                    c.text_on_accent
                };
                assert_eq!(asked.0, Some(paddle), "{context}");
                assert_eq!(asked.3, Some(mark), "{context}");
                // Only the paddle and its mark: the track as without, the outline, in high
                // contrast, in the paddle's colour.
                assert_eq!(asked.1, plain.1, "{context}");
                assert_eq!(asked.2, edged.then_some(paddle), "{context}");
                if state == ButtonState::Rest {
                    assert_eq!(plain.0, Some(c.text), "{context}");
                }
            }
        }
    }
}

/// The rocker with the accent asked for, in dark, light and high contrast.
#[test]
fn the_accent_rocker_in_three_themes() {
    let mut results = SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "rocker-accent-dark"),
        (Builtin::Light, "rocker-accent-light"),
        (Builtin::HighContrast, "rocker-accent-high-contrast"),
    ] {
        let size = egui::vec2(560.0, 230.0);
        results.extend(common::photograph_section(
            which,
            size,
            name,
            Gallery::show_accent_rockers,
        ));
    }
    results.unwrap();
}

/// A rocker's section alone, and what it reported.
fn alone_in_a_header() -> Harness<'static, Vec<SectionAction>> {
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 80.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, actions: &mut Vec<SectionAction>| {
                // Clear of the window's edge, so there is ground above the header.
                ui.add_space(20.0);
                let out = Section::new("Vignetting", false)
                    .edits()
                    .slot(Slot::Rocker(Rocker::new(
                        RockerForm::On,
                        "Apply Vignetting",
                    )))
                    .show(ui, |_| {});
                actions.extend(out.actions);
            },
            Vec::new(),
        );
    harness.run();
    harness
}

#[test]
fn only_the_slot_toggles_the_tool_and_every_point_round_it_opens_the_section() {
    let harness = alone_in_a_header();
    let slot = harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .rect();
    drop(harness);
    let c = slot.center();
    for (place, at) in [
        ("left", egui::pos2(slot.left() - 1.0, c.y)),
        ("right", egui::pos2(slot.right() + 1.0, c.y)),
        ("above", egui::pos2(c.x, slot.top() - 1.0)),
        ("below", egui::pos2(c.x, slot.bottom() + 1.0)),
    ] {
        let mut harness = alone_in_a_header();
        click_at(&mut harness, at);
        assert_eq!(*harness.state(), vec![SectionAction::Toggle], "{place}");
    }
    let mut harness = alone_in_a_header();
    click_at(&mut harness, c);
    assert_eq!(*harness.state(), vec![SectionAction::Rocker]);
}

/// The header is never tinted under the pointer, as a header without a slot is not, and
/// the rocker draws no plate under it: its paddle lights, as an icon button's icon does.
#[test]
fn the_header_is_never_tinted_under_the_pointer_nor_the_rocker_plated() {
    let t = Theme::default();
    let c = &t.colors;
    let mut harness = two(RockerForm::On);
    let fills = |harness: &Harness<'_, Two>| -> Vec<(Rect, Color32)> {
        shapes(harness)
            .into_iter()
            .filter_map(|shape| match shape {
                Shape::Rect(r) => Some((r.rect, r.fill)),
                _ => None,
            })
            .collect()
    };
    let header = harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .rect();
    harness.hover_at(header.center());
    harness.run();
    let tinted = fills(&harness)
        .into_iter()
        .any(|(rect, fill)| fill == c.hover && rect.height() == t.sizes.section_header);
    assert!(!tinted, "the header not tinted under the pointer");
    let rocker = harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .rect();
    harness.hover_at(rocker.center());
    harness.run();
    let shown = fills(&harness);
    assert!(!shown.iter().any(|(_, fill)| *fill == c.hover));
    assert!(!shown.iter().any(|(rect, _)| *rect == rocker), "no plate");
    assert!(
        shown.iter().any(|(_, fill)| *fill == c.text_strong),
        "the rocker lit"
    );
}

/// A rocker with its own id, as a section header gives it, takes the slot's height and no
/// more, enabled or not, so a header with a rocker is as high as one without.
#[test]
fn a_rocker_with_its_own_id_takes_the_slot_s_height_alone() {
    let t = Theme::default();
    for enabled in [true, false] {
        let mut harness = harness()
            .with_size(egui::vec2(120.0, 120.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                move |ui, height: &mut f32| {
                    let top = ui.min_rect().top();
                    Rocker::new(RockerForm::Off, "Apply Vignetting")
                        .enabled(enabled)
                        .id_salt("rocker")
                        .show(ui);
                    *height = ui.min_rect().bottom() - top;
                },
                0.0,
            );
        harness.run();
        assert_eq!(*harness.state(), t.sizes.section_header, "{enabled}");
    }
}
