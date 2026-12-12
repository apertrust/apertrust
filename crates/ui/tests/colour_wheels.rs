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

//! Interaction tests for the colour wheels, Colour balance's four wheels, driven as a
//! person or a screen reader would and found through AccessKit (`docs/gui.md`, Testing),
//! and a photograph of them as the board draws them.

use apertrust_ui::components::{ColourWheel, ColourWheels, ColourWheelsAction};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::accesskit::{Role, Toggled};
use egui::{Color32, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const NAME: &str = "Colour balance, colour wheels";
const NAMES: [&str; 4] = ["Global", "Shadows", "Mid-tones", "Highlights"];
/// The board's width, which the wheels are drawn at here, and its wheels' centres, their
/// ring's radius and their arcs'.
const WIDTH: f32 = 296.0;
const CENTRES: [(f32, f32); 4] = [(74.0, 76.0), (222.0, 76.0), (74.0, 208.0), (222.0, 208.0)];
const ARC: f32 = 47.0;
/// The board's arcs' height, from foot to top: 2 × 47 × sin 55°.
const ARC_HEIGHT: f32 = 77.0;

/// The wheels' values, the one selected, whether they take input, and what they reported,
/// applied as the app would.
struct Wheels {
    values: [[f32; 3]; 4],
    selected: usize,
    enabled: bool,
    actions: Vec<ColourWheelsAction>,
}

impl Wheels {
    fn apply(&mut self, action: ColourWheelsAction) {
        match action {
            ColourWheelsAction::Select(k) => self.selected = k,
            ColourWheelsAction::Point {
                wheel, hue, chroma, ..
            } => self.values[wheel][..2].copy_from_slice(&[hue, chroma]),
            ColourWheelsAction::Chroma { wheel, chroma, .. } => self.values[wheel][1] = chroma,
            ColourWheelsAction::Luminance {
                wheel, luminance, ..
            } => self.values[wheel][2] = luminance,
        }
        self.actions.push(action);
    }
}

fn wheels_with(values: [[f32; 3]; 4], selected: usize, enabled: bool) -> Harness<'static, Wheels> {
    let state = Wheels {
        values,
        selected,
        enabled,
        actions: Vec::new(),
    };
    let hue = |degrees: f32| -> Color32 {
        egui::ecolor::Hsva::new((degrees / 360.0).rem_euclid(1.0), 0.7, 0.9, 1.0).into()
    };
    let mut harness = harness()
        .with_size(vec2(WIDTH + 16.0, 280.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            move |ui, wheels: &mut Wheels| {
                ui.set_width(WIDTH);
                let ring: Vec<Color32> = (0..36).map(|k| hue(k as f32 * 10.0)).collect();
                let arcs: Vec<[(f32, Color32); 2]> = (wheels.values.iter())
                    .map(|&[degrees, ..]| [(0.0, Color32::WHITE), (1.0, hue(degrees))])
                    .collect();
                let grey = [(0.0, Color32::BLACK), (1.0, Color32::WHITE)];
                let drawn: [ColourWheel; 4] = std::array::from_fn(|k| {
                    let [hue, chroma, luminance] = wheels.values[k];
                    ColourWheel {
                        name: NAMES[k],
                        hue,
                        chroma,
                        luminance,
                        chroma_arc: &arcs[k],
                        luminance_arc: &grey,
                    }
                });
                let actions = ColourWheels::new(NAME, &drawn, wheels.selected)
                    .ring(&ring)
                    .enabled(wheels.enabled)
                    .show(ui);
                for action in actions {
                    wheels.apply(action);
                }
            },
            state,
        );
    harness.run();
    harness
}

/// The board's wheels, Shadows selected: Global and Mid-tones untouched, Shadows and
/// Highlights moved.
fn board() -> Harness<'static, Wheels> {
    wheels_with(
        [
            [36.0, 0.0, 0.0],
            [216.0, 0.45, 0.2],
            [0.0, 0.0, 0.0],
            [42.0, 0.3, 0.0],
        ],
        1,
        true,
    )
}

/// The wheels' frame on the screen.
fn frame(harness: &Harness<'_, Wheels>) -> Rect {
    harness.get_by_role_and_label(Role::RadioGroup, NAME).rect()
}

/// Where the point `radius` from wheel `k`'s centre at `degrees` lies, counter-clockwise
/// from the right.
fn on(harness: &Harness<'_, Wheels>, k: usize, radius: f32, degrees: f32) -> Pos2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    frame(harness).min + vec2(CENTRES[k].0 + radius * cos, CENTRES[k].1 - radius * sin)
}

/// Moves the pointer along `path`, the button down from its first point to its last.
fn drag(harness: &mut Harness<'_, Wheels>, path: &[Pos2]) {
    harness.hover_at(path[0]);
    harness.step();
    harness.drag_at(path[0]);
    harness.step();
    for &p in &path[1..] {
        harness.hover_at(p);
        harness.step();
    }
    harness.drop_at(path[path.len() - 1]);
    harness.step();
}

fn selected(harness: &Harness<'_, Wheels>, name: &str) -> bool {
    let wheel = harness.get_by_role_and_label(Role::RadioButton, name);
    wheel.accesskit_node().toggled() == Some(Toggled::True)
        || wheel.accesskit_node().is_selected() == Some(true)
}

#[test]
fn screen_readers_hear_a_radio_group_of_four_wheels_the_selected_one_checked() {
    let harness = board();
    assert_eq!(frame(&harness).width(), WIDTH);
    for (k, name) in NAMES.into_iter().enumerate() {
        assert_eq!(selected(&harness, name), k == 1, "{name}");
    }
    let group = harness.get_by_role_and_label(Role::RadioGroup, NAME);
    assert!(
        group
            .accesskit_node()
            .description()
            .is_some_and(|keys| keys.contains("Space")),
        "{:?}",
        group.accesskit_node().description()
    );
}

#[test]
fn a_click_on_a_wheel_selects_it_and_moves_nothing() {
    // Every wheel, at no chroma, a trace of it and more, the selected one too: a click that
    // does not move the pointer selects and edits nothing, whatever the wheel holds.
    let values = [
        [0.0, 0.005, 0.0],
        [216.0, 0.45, 0.2],
        [0.0, 0.0, 0.0],
        [42.0, 0.3, 0.0],
    ];
    for (k, name) in NAMES.into_iter().enumerate() {
        let mut harness = wheels_with(values, 1, true);
        // Inside its ring, off its point.
        let at = on(&harness, k, 20.0, 200.0);
        harness.hover_at(at);
        harness.step();
        harness.drag_at(at);
        harness.step();
        harness.drop_at(at);
        harness.run();
        let expected: &[ColourWheelsAction] = if k == 1 {
            &[]
        } else {
            &[ColourWheelsAction::Select(k)]
        };
        assert_eq!(harness.state().actions, expected, "{name}");
        assert!(selected(&harness, name), "{name}");
    }
    let mut harness = board();
    // Through a screen reader too.
    harness
        .get_by_role_and_label(Role::RadioButton, "Highlights")
        .click();
    harness.run();
    assert_eq!(harness.state().selected, 3);
}

#[test]
fn a_drag_of_the_point_sets_hue_and_chroma_and_ends_once_on_release() {
    let mut harness = board();
    // Global, at no chroma: dragged straight up two thirds of the way to the ring.
    let centre = on(&harness, 0, 0.0, 0.0);
    drag(
        &mut harness,
        &[centre, centre - vec2(0.0, 10.0), centre - vec2(0.0, 20.0)],
    );
    let actions = &harness.state().actions;
    assert_eq!(actions[0], ColourWheelsAction::Select(0));
    let points: Vec<_> = (actions[1..].iter())
        .map(|action| match *action {
            ColourWheelsAction::Point {
                wheel: 0,
                hue,
                chroma,
                done,
            } => (hue, chroma, done),
            other => panic!("{other:?}"),
        })
        .collect();
    // Each step of the drag, then once on release; up is 90°, the ring's 0° 15° on.
    let dones: Vec<bool> = points.iter().map(|p| p.2).collect();
    assert_eq!(dones.iter().filter(|&&done| done).count(), 1, "{points:?}");
    assert_eq!(dones.last(), Some(&true));
    let &(hue, chroma, _) = points.last().unwrap();
    assert!((hue - 75.0).abs() < 0.5, "{hue}");
    assert!((chroma - 20.0 / 30.0).abs() < 0.02, "{chroma}");
}

#[test]
fn a_drag_of_an_arc_sets_its_one_value_by_the_pointer_s_height() {
    for (degrees, half_up) in [(180.0, 0.5), (0.0, 1.0)] {
        let mut harness = board();
        let at = on(&harness, 3, ARC, degrees);
        let up = at - vec2(0.0, ARC_HEIGHT / 2.0);
        drag(&mut harness, &[at, at - vec2(0.0, 5.0), up]);
        let actions = &harness.state().actions;
        assert_eq!(actions[0], ColourWheelsAction::Select(3));
        let last = *actions.last().unwrap();
        match last {
            // Chroma from 0.3, up half the arc.
            ColourWheelsAction::Chroma {
                wheel: 3,
                chroma,
                done: true,
            } if degrees == 180.0 => assert!((chroma - 0.3 - half_up).abs() < 0.02, "{chroma}"),
            // Luminance from 0, up half the arc: half its span of 2.
            ColourWheelsAction::Luminance {
                wheel: 3,
                luminance,
                done: true,
            } if degrees == 0.0 => assert!((luminance - half_up).abs() < 0.02, "{luminance}"),
            other => panic!("{other:?}"),
        }
        assert!(
            actions[1..]
                .iter()
                .all(|action| std::mem::discriminant(action) == std::mem::discriminant(&last)),
            "{actions:?}"
        );
    }
}

#[test]
fn between_the_arcs_a_press_only_selects() {
    let mut harness = board();
    let at = on(&harness, 0, ARC, 90.0);
    drag(&mut harness, &[at, at - vec2(0.0, 20.0)]);
    assert_eq!(harness.state().actions, [ColourWheelsAction::Select(0)]);
}

#[test]
fn disabled_wheels_take_nothing() {
    let mut harness = wheels_with([[0.0; 3]; 4], 0, false);
    let centre = on(&harness, 1, 0.0, 0.0);
    drag(&mut harness, &[centre, centre - vec2(0.0, 20.0)]);
    assert!(harness.state().actions.is_empty());
}

#[test]
fn the_wheels_as_the_board_draws_them() {
    let mut harness = board();
    harness.snapshot("colour-wheels");
}

/// A disabled wheel's ring and arcs are dimmed, the gradient's colours faded as the plain
/// ones are.
#[test]
fn disabled_wheels_ring_and_arcs_are_dimmed() {
    let strokes = |enabled: bool| {
        let harness = wheels_with([[0.0; 3]; 4], 0, enabled);
        let alphas: Vec<u8> = harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Path(path) => match &path.stroke.color {
                    egui::epaint::ColorMode::UV(colour) => Some(
                        path.points
                            .iter()
                            .map(|&point| colour(egui::Rect::EVERYTHING, point).a())
                            .max()
                            .unwrap_or(0),
                    ),
                    egui::epaint::ColorMode::Solid(_) => None,
                },
                _ => None,
            })
            .collect();
        alphas
    };
    let (on, off) = (strokes(true), strokes(false));
    // A ring and two arcs on each of the four wheels.
    assert_eq!(on.len(), 12);
    assert_eq!(off.len(), 12);
    assert!(on.iter().all(|&a| a == 255), "{on:?}");
    assert!(off.iter().all(|&a| a < 255), "{off:?}");
}

/// Each wheel's ring is one closed path of the theme's slider-track width, its colour a
/// gradient from each point's own hue, the points a few pixels apart and the colour changing
/// a few levels at most from one to the next, so no step shows and egui softens its edges;
/// and a dot marks each wheel's centre, on a wheel at no chroma and on one moved alike.
#[test]
fn the_ring_is_a_smooth_track_thick_path_and_a_dot_marks_each_centre() {
    let harness = board();
    let theme = Theme::builtin(Builtin::Dark);
    let shapes = &harness.output().shapes;
    let rings: Vec<_> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Path(path) if path.closed => Some(path.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(rings.len(), 4);
    for ring in &rings {
        assert!((ring.stroke.width - theme.shape.track).abs() < 1e-3);
        let egui::epaint::ColorMode::UV(colour) = &ring.stroke.color else {
            panic!(
                "the ring's stroke is a gradient, got {:?}",
                ring.stroke.color
            );
        };
        let points = &ring.points;
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            assert!((*a - *b).length() <= 4.5, "{a:?} to {b:?}");
            let (a_rgb, b_rgb) = (
                colour(egui::Rect::EVERYTHING, *a).to_array(),
                colour(egui::Rect::EVERYTHING, *b).to_array(),
            );
            let step = (a_rgb.iter().zip(b_rgb)).map(|(&x, y)| x.abs_diff(y)).max();
            assert!(step.unwrap_or(0) <= 24, "{a:?} to {b:?}: {step:?}");
        }
    }
    let dots = |k: usize| {
        let centre = frame(&harness).min + vec2(CENTRES[k].0, CENTRES[k].1);
        shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) => {
                    circle.center == centre
                        && circle.fill == theme.colors.text_secondary
                        && circle.radius == 1.5
                }
                _ => false,
            })
            .count()
    };
    for k in 0..4 {
        assert_eq!(dots(k), 1, "wheel {k}");
    }
}
