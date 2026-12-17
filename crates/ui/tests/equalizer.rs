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

//! Interaction tests for the equalizer, the tone equalizer's graph of its bands, driven as
//! a person or a screen reader would and found through AccessKit (`docs/gui.md`, Testing),
//! and photographs of it under the pointer, in Standard and in Touch mode.

use apertrust_ui::components::{
    Equalizer, EqualizerAction, EqualizerReading, MaskHistogram, Settle, SliderAction, SliderRow,
    ZonesStrip,
};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Mode, Theme, Translator};
use egui::accesskit::{Action, ActionRequest, Role};
use egui::{Event, Key, Modifiers, Pos2, Rect, Shape, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const NAME: &str = "Tone equalizer, curve";
const BANDS: [&str; 9] = [
    "−8 EV", "−7 EV", "−6 EV", "−5 EV", "−4 EV", "−3 EV", "−2 EV", "−1 EV", "+0 EV",
];

/// The graph's bands, its smoothing and histogram, and what it reported, applied as the
/// app would.
struct Graph {
    bands: Vec<f32>,
    smoothing: f32,
    /// The bins over −8 to 0 EV, and the mask's 5th and 95th percentiles.
    histogram: Option<(Vec<f32>, [f32; 2])>,
    /// Where a drag's bands settle after each step, as the tool's curve gives them.
    settle: Option<Box<Settle<'static>>>,
    /// What the photo mode on reads at its place.
    reading: Option<EqualizerReading>,
    actions: Vec<EqualizerAction>,
    /// An ↑ was still there for the app after the graph read its keys.
    shortcut: bool,
    /// Whether the tool's Zones group is behind More (decision 152).
    behind_more: bool,
}

impl Graph {
    fn apply(&mut self, action: EqualizerAction) {
        match &action {
            EqualizerAction::Move { to, .. } => self.bands.clone_from(to),
            EqualizerAction::ResetBand(i) => self.bands[*i] = 0.0,
            EqualizerAction::Reset => self.bands = vec![0.0; 9],
            EqualizerAction::MiddleClick => {}
        }
        self.actions.push(action);
    }
}

fn graph_with(bands: [f32; 9], setup: impl FnOnce(&mut Graph)) -> Harness<'static, Graph> {
    graph_in(Mode::Standard, bands, setup)
}

/// The graph in `mode`, its bands and the rest as `setup` leaves them.
fn graph_in(
    mode: Mode,
    bands: [f32; 9],
    setup: impl FnOnce(&mut Graph),
) -> Harness<'static, Graph> {
    let mut state = Graph {
        bands: bands.to_vec(),
        smoothing: std::f32::consts::SQRT_2,
        histogram: None,
        settle: None,
        reading: None,
        actions: Vec::new(),
        shortcut: false,
        behind_more: false,
    };
    setup(&mut state);
    let mut harness = harness()
        .with_size(vec2(320.0, 240.0))
        // Frames a sixtieth of a second apart, so two clicks make a double-click (0.3 s).
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
            apertrust_ui::set_mode(ctx, mode);
        })
        .build_ui_state(
            |ui, graph: &mut Graph| {
                ui.set_width(296.0);
                let histogram = graph
                    .histogram
                    .as_ref()
                    .map(|(bins, percentiles)| MaskHistogram {
                        bins,
                        range: [-8.0, 0.0],
                        percentiles: *percentiles,
                    });
                let mut equalizer = Equalizer::new(NAME, &graph.bands, &BANDS)
                    .smoothing(graph.smoothing)
                    .reading(graph.reading)
                    .zones_behind_more(graph.behind_more)
                    .histogram(histogram);
                if let Some(settle) = &graph.settle {
                    equalizer = equalizer.settle(settle.as_ref());
                }
                let action = equalizer.show(ui);
                graph.shortcut |= ui.input(|i| i.key_pressed(Key::ArrowUp));
                if let Some(action) = action {
                    graph.apply(action);
                }
            },
            state,
        );
    harness.run();
    harness
}

fn graph(bands: [f32; 9]) -> Harness<'static, Graph> {
    graph_with(bands, |_| {})
}

/// The graph's plot, less the room its nodes take round it.
fn plot(harness: &Harness<'_, Graph>) -> Rect {
    harness
        .get_by_role_and_label(Role::Group, NAME)
        .rect()
        .shrink(7.0)
}

/// Where a band's exposure and a correction, both in EV, lie on the plot.
fn at(plot: Rect, exposure: f32, correction: f32) -> Pos2 {
    pos2(
        plot.left() + (exposure + 8.0) / 8.0 * plot.width(),
        plot.center().y - correction / 4.0 * plot.height(),
    )
}

/// Moves the pointer along `path`, the button down from its first point to its last.
fn drag(harness: &mut Harness<'_, Graph>, path: &[Pos2]) {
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

/// darktable's falloff (`set_new_params_interactive`): a band `d` EV from the pointer's
/// exposure takes this much of the drag's rise, at smoothing σ.
fn falloff(d: f32, sigma: f32) -> f32 {
    let blending = sigma * sigma / 2.0;
    (-d * d / (2.0 * blending * blending)).exp()
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

#[test]
fn a_drag_moves_the_bands_around_the_pointer_by_darktable_s_falloff() {
    for sigma in [std::f32::consts::SQRT_2, 2.0, 0.8] {
        let mut harness = graph_with([0.0; 9], |graph| graph.smoothing = sigma);
        let plot = plot(&harness);
        // Up a quarter of the graph, 1 EV, from −2 EV.
        drag(&mut harness, &[at(plot, -2.0, 0.0), at(plot, -2.0, 1.0)]);
        let expected: Vec<f32> = (0..9)
            .map(|i| falloff(i as f32 - 6.0, sigma).min(2.0))
            .collect();
        let actions = &harness.state().actions;
        let [
            EqualizerAction::Move {
                to, done: false, ..
            },
            EqualizerAction::Move {
                from,
                to: last,
                done: true,
            },
        ] = &actions[..]
        else {
            panic!("σ {sigma}: {actions:?}");
        };
        assert!(close(to, &expected), "σ {sigma}: {to:?}");
        // The release ends the gesture, which began at the bands as they were.
        assert_eq!(last, to);
        assert_eq!(from, &vec![0.0; 9]);
    }
}

#[test]
fn each_step_of_a_drag_rises_at_the_exposure_the_pointer_left() {
    let mut harness = graph([0.0; 9]);
    let plot = plot(&harness);
    // Up 0.5 EV at −6 EV, across to −1 EV, then down 1 EV there: as darktable's motion
    // events, each rise is centred where the pointer was before it.
    drag(
        &mut harness,
        &[
            at(plot, -6.0, 0.0),
            at(plot, -6.0, 0.5),
            at(plot, -1.0, 0.5),
            at(plot, -1.0, -0.5),
        ],
    );
    let expected: Vec<f32> = (0..9)
        .map(|i| {
            let exposure = i as f32 - 8.0;
            0.5 * falloff(exposure + 6.0, std::f32::consts::SQRT_2)
                - falloff(exposure + 1.0, std::f32::consts::SQRT_2)
        })
        .collect();
    assert!(
        close(&harness.state().bands, &expected),
        "{:?}",
        harness.state().bands
    );
}

#[test]
fn each_step_of_a_drag_settles_the_bands_as_the_caller_says() {
    // As darktable sets the bands to its curve's correction at each node after each step:
    // here a stand-in that halves them, twice over two steps.
    let mut harness = graph_with([0.0; 9], |graph| {
        graph.settle = Some(Box::new(|bands| {
            Some(bands.iter().map(|b| b / 2.0).collect())
        }));
    });
    let plot = plot(&harness);
    drag(
        &mut harness,
        &[
            at(plot, -4.0, 0.0),
            at(plot, -4.0, 1.0),
            at(plot, -4.0, 2.0),
        ],
    );
    let expected: Vec<f32> = (0..9)
        .map(|i| {
            let f = falloff(i as f32 - 4.0, std::f32::consts::SQRT_2);
            (f / 2.0 + f) / 2.0
        })
        .collect();
    assert!(
        close(&harness.state().bands, &expected),
        "{:?}",
        harness.state().bands
    );
    // Where no curve fits the bands, the step is undone and the drag ends, as darktable's.
    let mut harness = graph_with([0.0; 9], |graph| graph.settle = Some(Box::new(|_| None)));
    drag(&mut harness, &[at(plot, -4.0, 0.0), at(plot, -4.0, 1.0)]);
    assert!(
        harness.state().actions.is_empty(),
        "{:?}",
        harness.state().actions
    );
    assert_eq!(harness.state().bands, vec![0.0; 9]);
}

#[test]
fn the_fit_takes_the_bands_as_raised_with_no_limit() {
    // darktable multiplies the gains by the falloff and fits them as they are; only its
    // curve's correction keeps the settled bands within ±2 EV.
    let mut harness = graph_with([0.0, 0.0, 0.0, 0.0, 1.8, 0.0, 0.0, 0.0, 0.0], |graph| {
        graph.settle = Some(Box::new(|bands| {
            Some(bands.iter().map(|b| b / 2.0).collect())
        }));
    });
    let plot = plot(&harness);
    drag(&mut harness, &[at(plot, -4.0, 0.0), at(plot, -4.0, 1.0)]);
    let band = harness.state().bands[4];
    assert!((band - 1.4).abs() < 1e-5, "{band}");
}

#[test]
fn leaving_the_graph_ends_the_drag() {
    // As darktable's `area_enter_leave_notify`: the drag is committed as it leaves, and a
    // move outside, or back in with the button still down, moves nothing more.
    let mut harness = graph([0.0; 9]);
    let plot = plot(&harness);
    let outside = pos2(plot.center().x, plot.bottom() + 8.0);
    drag(
        &mut harness,
        &[
            at(plot, -4.0, 0.0),
            at(plot, -4.0, 1.0),
            outside,
            at(plot, -4.0, -1.0),
        ],
    );
    let expected: Vec<f32> = (0..9)
        .map(|i| falloff(i as f32 - 4.0, std::f32::consts::SQRT_2))
        .collect();
    assert!(
        close(&harness.state().bands, &expected),
        "{:?}",
        harness.state().bands
    );
    let actions = &harness.state().actions;
    assert!(
        matches!(
            actions[..],
            [
                EqualizerAction::Move { done: false, .. },
                EqualizerAction::Move { done: true, .. }
            ]
        ),
        "{actions:?}"
    );
}

#[test]
fn keyboard_reset_cancels_a_held_drag() {
    let mut harness = graph([0.0; 9]);
    let plot = plot(&harness);
    harness.hover_at(at(plot, -4.0, 0.0));
    harness.step();
    harness.drag_at(at(plot, -4.0, 0.0));
    harness.step();
    harness.hover_at(at(plot, -4.0, 1.0));
    harness.step();
    press(&mut harness, Modifiers::SHIFT, Key::Delete);
    assert_eq!(harness.state().bands, vec![0.0; 9]);
    harness.hover_at(at(plot, -4.0, -1.0));
    harness.step();
    harness.drop_at(at(plot, -4.0, -1.0));
    harness.step();
    assert_eq!(harness.state().bands, vec![0.0; 9]);
}

#[test]
fn an_arrow_moves_no_band_during_a_held_drag() {
    // As on the colour equalizer: the drag's release would report its bands after the
    // key's, undoing the key's move.
    let mut harness = graph([0.0; 9]);
    let plot = plot(&harness);
    harness.hover_at(at(plot, -4.0, 0.0));
    harness.step();
    harness.drag_at(at(plot, -4.0, 0.0));
    harness.step();
    harness.hover_at(at(plot, -4.0, 1.0));
    harness.step();
    press(&mut harness, Modifiers::NONE, Key::ArrowUp);
    harness.drop_at(at(plot, -4.0, 1.0));
    harness.step();
    let expected: Vec<f32> = (0..9)
        .map(|i| falloff(i as f32 - 4.0, std::f32::consts::SQRT_2))
        .collect();
    assert!(
        close(&harness.state().bands, &expected),
        "{:?}",
        harness.state().bands
    );
    let actions = &harness.state().actions;
    assert!(
        matches!(
            actions[..],
            [
                EqualizerAction::Move { done: false, .. },
                EqualizerAction::Move { done: true, .. }
            ]
        ),
        "{actions:?}"
    );
}

#[test]
fn visible_edge_nodes_can_be_dragged_from_their_outer_half() {
    let mut harness = graph([0.0; 9]);
    let plot = plot(&harness);
    let start = pos2(plot.left() - 3.0, plot.center().y);
    let end = pos2(start.x, start.y - plot.height() / 8.0);
    drag(&mut harness, &[start, end]);
    assert!(
        harness.state().bands[0] > 0.1,
        "{:?}",
        harness.state().bands
    );
}

#[test]
fn the_last_move_before_the_release_counts() {
    // A move and the release in one frame, as darktable's last motion event before the
    // button's release: the step is taken, and ends the gesture.
    let mut harness = graph([0.0; 9]);
    let plot = plot(&harness);
    harness.hover_at(at(plot, -4.0, 0.0));
    harness.step();
    harness.drag_at(at(plot, -4.0, 0.0));
    harness.step();
    harness.drop_at(at(plot, -4.0, 1.0));
    harness.step();
    let actions = &harness.state().actions;
    let [EqualizerAction::Move { to, done: true, .. }] = &actions[..] else {
        panic!("{actions:?}");
    };
    assert!((to[4] - 1.0).abs() < 1e-5, "{to:?}");
}

#[test]
fn a_band_stays_within_two_stops() {
    let mut harness = graph([1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.8]);
    let plot = plot(&harness);
    drag(&mut harness, &[at(plot, -8.0, 0.0), at(plot, -8.0, 1.9)]);
    assert_eq!(harness.state().bands[0], 2.0);
    drag(&mut harness, &[at(plot, 0.0, 0.0), at(plot, 0.0, -1.9)]);
    assert_eq!(harness.state().bands[8], -2.0);
}

#[test]
fn a_double_click_resets_every_band() {
    let mut harness = graph([0.5, 0.0, -0.3, 0.0, 1.0, 0.0, 0.0, 0.2, 0.0]);
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness.get_by_role_and_label(Role::Group, NAME).click();
        harness.step();
    }
    harness.step();
    assert_eq!(harness.state().actions, [EqualizerAction::Reset]);
    assert_eq!(harness.state().bands, vec![0.0; 9]);
}

#[test]
fn a_middle_click_is_reported_and_a_primary_click_is_not() {
    let bands = [0.5, 0.0, -0.3, 0.0, 1.0, 0.0, 0.0, 0.2, 0.0];
    let mut harness = graph(bands);
    for _ in 0..30 {
        harness.step();
    }
    harness.get_by_role_and_label(Role::Group, NAME).click();
    harness.step();
    harness.step();
    assert!(harness.state().actions.is_empty());
    harness
        .get_by_role_and_label(Role::Group, NAME)
        .click_button_modifiers(egui::PointerButton::Middle, Modifiers::NONE);
    harness.step();
    harness.step();
    assert_eq!(harness.state().actions, [EqualizerAction::MiddleClick]);
    assert_eq!(harness.state().bands, bands);
}

fn press(harness: &mut Harness<'_, Graph>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.step();
}

/// The last move's band and its new value: a key moves one band, its move done.
fn moved(harness: &Harness<'_, Graph>) -> (usize, f32) {
    let Some(EqualizerAction::Move { from, to, done }) = harness.state().actions.last() else {
        panic!("{:?}", harness.state().actions);
    };
    assert!(*done);
    let changed: Vec<usize> = (0..9).filter(|&i| from[i] != to[i]).collect();
    assert_eq!(changed.len(), 1, "{from:?} to {to:?}");
    (changed[0], to[changed[0]])
}

#[test]
fn keys_choose_a_node_move_it_and_reset() {
    let mut harness = graph([0.0; 9]);
    harness.get_by_role_and_label(Role::Group, NAME).focus();
    harness.run();
    // The first node at first; up and right raise it by its step, Shift ten, Ctrl a tenth.
    press(&mut harness, Modifiers::NONE, Key::ArrowUp);
    assert_eq!(moved(&harness), (0, 0.01));
    press(&mut harness, Modifiers::NONE, Key::PageDown);
    press(&mut harness, Modifiers::SHIFT, Key::ArrowRight);
    let (band, value) = moved(&harness);
    assert!(band == 1 && (value - 0.1).abs() < 1e-6, "{band}: {value}");
    // Ctrl's tenth, 0.001, is less than the last decimal shown, so it moves by that.
    press(
        &mut harness,
        Modifiers::CTRL | Modifiers::COMMAND,
        Key::ArrowDown,
    );
    let (band, value) = moved(&harness);
    assert!(band == 1 && (value - 0.09).abs() < 1e-6, "{band}: {value}");
    press(&mut harness, Modifiers::NONE, Key::End);
    press(&mut harness, Modifiers::NONE, Key::ArrowLeft);
    assert_eq!(moved(&harness), (8, -0.01));
    press(&mut harness, Modifiers::NONE, Key::PageUp);
    press(&mut harness, Modifiers::NONE, Key::ArrowUp);
    assert_eq!(moved(&harness).0, 7);
    // Other keys with Ctrl are the app's, and so are the arrows with Alt.
    let before = harness.state().actions.len();
    press(&mut harness, Modifiers::CTRL | Modifiers::COMMAND, Key::End);
    press(&mut harness, Modifiers::ALT, Key::ArrowUp);
    assert_eq!(harness.state().actions.len(), before);
    // Delete resets the chosen node, Shift with it every node.
    press(&mut harness, Modifiers::NONE, Key::Home);
    press(&mut harness, Modifiers::NONE, Key::Delete);
    assert_eq!(
        harness.state().actions.last(),
        Some(&EqualizerAction::ResetBand(0))
    );
    press(&mut harness, Modifiers::SHIFT, Key::Delete);
    assert_eq!(
        harness.state().actions.last(),
        Some(&EqualizerAction::Reset)
    );
    assert_eq!(harness.state().bands, vec![0.0; 9]);
}

/// The keys in one pass act in the order they came, each with the modifiers it was pressed
/// with, a band held to its range before the next move. Each case: the first two bands, the
/// presses with their modifiers, those held as the pass ends, the two bands after, and
/// whether the app kept an ↑.
#[test]
fn the_keys_act_in_order_with_their_own_modifiers() {
    type Presses<'a> = &'a [(Key, Modifiers)];
    type Pair = [f32; 2];
    let (none, shift) = (Modifiers::NONE, Modifiers::SHIFT);
    // Cmd on the Mac, and on the other systems too, is the app's.
    let app = Modifiers::MAC_CMD | Modifiers::COMMAND;
    let cases: [(Pair, Presses, Modifiers, Pair, bool); 6] = [
        // Shift let go before the pass: the press still had it.
        (
            [0.0, 0.0],
            &[(Key::ArrowRight, shift)],
            none,
            [0.1, 0.0],
            false,
        ),
        // At the end, → stays, ← steps down.
        (
            [2.0, 0.0],
            &[(Key::ArrowRight, none), (Key::ArrowLeft, none)],
            none,
            [1.99, 0.0],
            false,
        ),
        // Each with its own step: ten, then one.
        (
            [0.0, 0.0],
            &[(Key::ArrowUp, shift), (Key::ArrowDown, none)],
            none,
            [0.09, 0.0],
            false,
        ),
        // A node chosen between two moves: the first moves the first, the second the next.
        (
            [0.0, 0.0],
            &[
                (Key::ArrowUp, none),
                (Key::PageDown, none),
                (Key::ArrowUp, none),
            ],
            none,
            [0.01, 0.01],
            false,
        ),
        // The ends, then a move from the one chosen.
        (
            [0.5, 0.0],
            &[
                (Key::PageDown, none),
                (Key::Home, none),
                (Key::ArrowDown, none),
            ],
            none,
            [0.49, 0.0],
            false,
        ),
        // An app's modifier leaves the press to the app's shortcut.
        ([0.0, 0.0], &[(Key::ArrowUp, app)], none, [0.0, 0.0], true),
    ];
    let mut wrong = Vec::new();
    for (from, presses, held, to, shortcut) in cases {
        let mut bands = [0.0; 9];
        bands[..2].copy_from_slice(&from);
        let mut harness = graph(bands);
        harness.get_by_role_and_label(Role::Group, NAME).focus();
        harness.run();
        let input = harness.input_mut();
        for &(key, modifiers) in presses {
            for pressed in [true, false] {
                input.events.push(Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                });
            }
        }
        input.events.push(Event::ModifiersChanged(held));
        harness.step();
        harness.run();
        let (bands, kept) = (&harness.state().bands, harness.state().shortcut);
        if !close(&bands[..2], &to) || !close(&bands[2..], &[0.0; 7]) || kept != shortcut {
            wrong.push(format!(
                "{from:?}, {presses:?}: {:?}, kept {kept}",
                &bands[..2]
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn screen_readers_hear_a_slider_for_each_band() {
    let mut harness = graph([0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, -1.25]);
    let graph = harness.get_by_role_and_label(Role::Group, NAME);
    let description = graph.accesskit_node().description().unwrap_or_default();
    assert!(
        description.starts_with("Page Up and Page Down"),
        "{description}"
    );
    for (i, name) in BANDS.iter().enumerate() {
        let node = harness.get_by_role_and_label(Role::Slider, name);
        let value = harness.state().bands[i];
        let node = node.accesskit_node();
        assert_eq!(node.numeric_value(), Some(f64::from(value)), "{name}");
        assert_eq!(node.min_numeric_value(), Some(-2.0));
        assert_eq!(node.max_numeric_value(), Some(2.0));
        assert!(node.data().supports_action(Action::Increment), "{name}");
    }
    let last = harness.get_by_role_and_label(Role::Slider, "+0 EV");
    assert_eq!(last.accesskit_node().value().as_deref(), Some("−1.25 EV"));
    // A screen reader's step moves its band by the band's step.
    let (target_node, target_tree) = harness
        .get_by_role_and_label(Role::Slider, "−4 EV")
        .accesskit_node()
        .locate();
    harness.event(Event::AccessKitActionRequest(ActionRequest {
        action: Action::Increment,
        target_node,
        target_tree,
        data: None,
    }));
    harness.run();
    assert_eq!(moved(&harness), (4, 0.51));
}

#[test]
fn the_description_says_where_the_zones_overflow_the_bands() {
    for (percentiles, said) in [
        ([-6.0, -1.0], None),
        (
            [-8.0, -1.0],
            Some("The photo's shadows go past the −8 EV band; Fit zones"),
        ),
        (
            [-6.0, -0.05],
            Some("The photo's highlights go past the +0 EV band; Fit zones"),
        ),
        (
            [-7.95, 0.0],
            Some(
                "The photo's shadows go past the −8 EV band, and its highlights past the +0 EV band; Fit zones, in Zones, fits the zones to the bands.",
            ),
        ),
    ] {
        let harness = graph_with([0.0; 9], |graph| {
            graph.histogram = Some((vec![1.0; 256], percentiles));
        });
        let graph = harness.get_by_role_and_label(Role::Group, NAME);
        let description = graph.accesskit_node().description().unwrap_or_default();
        match said {
            Some(said) => assert!(description.starts_with(said), "{description}"),
            None => assert!(description.starts_with("Page Up"), "{description}"),
        }
    }
}

/// While the Zones group is behind More (decision 152), the warning sends the person to
/// More › Zones, in the graph's description and in each warning sign's tooltip, in every
/// language; otherwise to Zones.
#[test]
fn the_warning_points_to_more_zones_while_zones_is_behind_more() {
    let said = |behind: bool| {
        let harness = graph_with([0.0; 9], |graph| {
            graph.histogram = Some((vec![1.0; 256], [-7.95, 0.0]));
            graph.behind_more = behind;
        });
        let graph = harness.get_by_role_and_label(Role::Group, NAME);
        graph.accesskit_node().description().unwrap_or_default()
    };
    assert!(
        said(false).contains("Fit zones, in Zones, fits"),
        "{}",
        said(false)
    );
    assert!(
        said(true).contains("Fit zones, in More › Zones, fits"),
        "{}",
        said(true)
    );
    for locale in [Locale::Uk, Locale::Pl] {
        let tr = Translator::new(locale);
        for id in [
            "equalizer-overflows-shadows",
            "equalizer-overflows-highlights",
            "equalizer-overflows-both",
        ] {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("route", "zones");
            let zones = tr.text_with(id, Some(&args));
            args.set("route", "more");
            let more = tr.text_with(id, Some(&args));
            assert_ne!(zones, more, "{locale:?} {id}");
            assert!(more.contains('›'), "{locale:?} {id}: {more}");
            assert!(!zones.contains('›'), "{locale:?} {id}: {zones}");
        }
    }
}

/// The Zones strip draws the zones' histogram alone with the graph's warnings: screen
/// readers hear which end of the bands the zones overflow, and nothing where they do not
/// or there is no reading.
#[test]
fn the_zones_strip_says_where_the_zones_overflow_the_bands() {
    const STRIP: &str = "Tone equalizer, zones' histogram";
    for (percentiles, said) in [
        (None, None),
        (Some([-6.0, -1.0]), None),
        (
            Some([-8.0, -1.0]),
            Some("The photo's shadows go past the −8 EV band"),
        ),
        (
            Some([-6.0, -0.05]),
            Some("The photo's highlights go past the +0 EV band"),
        ),
    ] {
        let bins = vec![1.0; 256];
        let mut harness = harness()
            .with_size(vec2(320.0, 80.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
            .build_ui(move |ui| {
                ui.set_width(296.0);
                let histogram = percentiles.map(|percentiles| MaskHistogram {
                    bins: &bins,
                    range: [-8.0, 0.0],
                    percentiles,
                });
                ZonesStrip::new(STRIP, histogram).show(ui);
            });
        harness.run();
        let strip = harness.get_by_label(STRIP);
        let description = strip.accesskit_node().description();
        match said {
            Some(said) => assert!(
                description.as_deref().is_some_and(|d| d.starts_with(said)),
                "{description:?}"
            ),
            None => assert_eq!(description, None),
        }
    }
}

/// The graph under the pointer at −3.8 EV: the ring on the curve shows how far a drag
/// reaches, σ/√2, and the −4 EV node, within reach, is drawn larger.
#[test]
fn under_the_pointer_the_ring_shows_the_reach() {
    let mut harness = graph([0.0, 0.0, 0.2, 0.6, 0.9, 0.6, 0.1, -0.4, -0.8]);
    let plot = plot(&harness);
    harness.hover_at(at(plot, -3.8, 0.0));
    harness.step();
    harness.snapshot("equalizer-hovered");
}

/// In Touch mode, the same under the pointer with the larger nodes, 14 points across, the
/// one within reach a point larger still.
#[test]
fn in_touch_mode_the_nodes_are_larger() {
    let mut harness = graph_in(
        Mode::Touch,
        [0.0, 0.0, 0.2, 0.6, 0.9, 0.6, 0.1, -0.4, -0.8],
        |_| {},
    );
    let plot = plot(&harness);
    harness.hover_at(at(plot, -3.8, 0.0));
    harness.step();
    harness.snapshot("touch-equalizer-hovered");
}

/// A slider dragged over the graph grows no node and draws no reach ring there, which the
/// pointer alone shows once the drag is over (`docs/gui.md`, Components).
#[test]
fn a_slider_dragged_over_the_graph_lights_no_node() {
    let at_rest = Theme::builtin(Builtin::Dark).sizes.curve_point / 2.0;
    let mut harness = harness()
        .with_size(vec2(320.0, 280.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            |ui, value: &mut f64| {
                ui.set_width(296.0);
                if let Some(SliderAction::Set { value: set, .. }) =
                    SliderRow::new("Exposure", *value, -4.0..=4.0).show(ui)
                {
                    *value = set;
                }
                Equalizer::new(NAME, &[0.0; 9], &BANDS).show(ui);
            },
            0.0,
        );
    harness.run();
    // On the graph, a node grown as under the pointer, or the ring of radius σ/√2 round the
    // pointer's place: a circle larger than a node at rest.
    let lit = |harness: &Harness<'_, f64>| {
        let graph = harness.get_by_role_and_label(Role::Group, NAME).rect();
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                Shape::Circle(circle) => graph.contains(circle.center) && circle.radius > at_rest,
                _ => false,
            })
    };
    let track = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect();
    let node = harness.get_by_role_and_label(Role::Slider, BANDS[4]).rect();
    harness.hover_at(track.center());
    harness.drag_at(track.center());
    harness.run();
    harness.hover_at(node.center());
    harness.run();
    assert!(!lit(&harness));
    harness.drop_at(node.center());
    harness.run();
    harness.hover_at(node.center());
    harness.run();
    assert!(lit(&harness));
}

/// A node is drawn in the accent only while a drag moves it, the node the drag reaches: not
/// as the keys choose it, the graph focused, nor once the drag ends, where a curve
/// keeps its chosen point lit (`docs/gui.md`, A graph's point).
#[test]
fn a_node_is_the_accent_only_while_dragged() {
    let accent = Theme::builtin(Builtin::Dark).colors.accent;
    let lit = |harness: &Harness<'_, Graph>| -> Vec<f32> {
        harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Circle(circle) if circle.fill == accent => Some(circle.center.x),
                _ => None,
            })
            .collect()
    };
    let mut harness = graph([0.0; 9]);
    harness.get_by_role_and_label(Role::Group, NAME).focus();
    harness.run();
    // The keys choose the -8 EV node, far from the one the drag reaches.
    press(&mut harness, Modifiers::NONE, Key::ArrowUp);
    assert!(lit(&harness).is_empty(), "chosen by the keys");

    let node = at(plot(&harness), -4.0, 0.0);
    harness.hover_at(node);
    harness.step();
    harness.drag_at(node);
    harness.step();
    harness.hover_at(node + vec2(0.0, -10.0));
    harness.step();
    let during = lit(&harness);
    assert!(
        during.len() == 1 && (during[0] - node.x).abs() < 0.5,
        "the dragged node alone while dragged: {during:?}, not {}",
        node.x
    );
    harness.drop_at(node + vec2(0.0, -10.0));
    harness.step();
    harness.run();
    assert!(lit(&harness).is_empty(), "once the drag ends");
}

/// What the graph painted of a reading: the accent's dashes inside the graph and the rings
/// on the curve.
struct Marked {
    /// The x of every dash of the accent's line.
    dashes: Vec<f32>,
    /// The ring's centre, a circle of the accent's stroke.
    rings: Vec<Pos2>,
}

fn marked(harness: &Harness<'_, Graph>) -> Marked {
    let theme = Theme::builtin(Builtin::Dark);
    let accent = theme.colors.accent;
    let mut marked = Marked {
        dashes: Vec::new(),
        rings: Vec::new(),
    };
    let mut visit = |shape: &Shape| match shape {
        Shape::LineSegment { points, stroke } if stroke.color == accent => {
            marked.dashes.push(points[0].x);
        }
        Shape::Circle(circle) if circle.stroke.color == accent => {
            marked.rings.push(circle.center);
        }
        _ => {}
    };
    for clipped in &harness.output().shapes {
        match &clipped.shape {
            Shape::Vec(shapes) => shapes.iter().for_each(&mut visit),
            shape => visit(shape),
        }
    }
    marked
}

/// A point's zone is a dashed line at it and its ring on the curve, drawn only while the
/// photo mode reads there; the ring leaves where the pointer is on the graph, its own
/// taking over.
#[test]
fn a_point_s_zone_is_a_dashed_line_and_a_ring() {
    let none = graph([0.0; 9]);
    let nothing = marked(&none);
    assert!(nothing.dashes.is_empty() && nothing.rings.is_empty());

    let mut harness = graph_with([0.0; 9], |graph| {
        graph.reading = Some(EqualizerReading { zone: -3.5 });
    });
    let plot = plot(&harness);
    let on = |exposure: f32| at(plot, exposure, 0.0).x;
    let marked_at = marked(&harness);
    assert!(!marked_at.dashes.is_empty());
    assert!(marked_at.dashes.iter().all(|x| (x - on(-3.5)).abs() < 8.0));
    let [ring] = marked_at.rings[..] else {
        panic!("one ring, got {:?}", marked_at.rings);
    };
    assert!((ring.x - on(-3.5)).abs() < 8.0);

    harness.hover_at(at(plot, -6.0, 0.0));
    harness.run();
    let hovered = marked(&harness);
    assert!(!hovered.dashes.is_empty(), "the line stays");
    assert!(
        hovered.rings.is_empty(),
        "the pointer's own ring takes over"
    );
}

/// A fixed point's zone at −3.6 EV: the dashed line and its ring on the curve alone.
#[test]
fn a_point_s_zone_draws_its_line_and_ring_alone() {
    let mut harness = graph_with([0.0, 0.0, 0.2, 0.6, 0.9, 0.6, 0.1, -0.4, -0.8], |graph| {
        graph.reading = Some(EqualizerReading { zone: -3.6 });
    });
    harness.step();
    harness.snapshot("equalizer-point-reading");
}

/// A zone off the graph draws no line or ring.
#[test]
fn a_zone_off_the_graph_draws_no_line() {
    let off = graph_with([0.0; 9], |graph| {
        graph.reading = Some(EqualizerReading { zone: -12.0 });
    });
    let off = marked(&off);
    assert!(off.dashes.is_empty() && off.rings.is_empty());
}
