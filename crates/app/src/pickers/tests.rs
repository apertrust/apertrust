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

use std::time::{Duration, Instant};

use apertrust_engine::session::{
    ControlState, FrameReading, PhotoModeCommand, PhotoModeRef, PickKeys, PickerReading, Region,
    ToolState, Values,
};
use apertrust_tools::pick::Shown;
use apertrust_tools::testing::Sample;
use apertrust_tools::{ControlValue, ProcessingTool};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::{Action, ActionData, ActionRequest, Live, Role, Toggled, TreeId};
use egui::os::OperatingSystem;
use egui::{Color32, CursorIcon, Key, Modifiers, PointerButton, Rect, UiBuilder, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::testing::actions::registry;
use crate::testing::tool_panel::exposure_reading;
use crate::tool_panel::{self, Change, Panels};

static TOOLS: &[&dyn ProcessingTool] = &[&Sample];

/// The viewer bar's words in Standard mode, a pointer's, off the Mac.
const POINTER: Hands = Hands::Pointer { mac: false };

/// `testing::Sample`'s pickers: brightness's quad, an area; and the row's spread and
/// show, each a point or an area.
const BRIGHTNESS: PhotoModeRef = PhotoModeRef::Tool {
    tool: "sample",
    mode: "brightness",
};
const SPREAD: PhotoModeRef = PhotoModeRef::Tool {
    tool: "sample",
    mode: "spread",
};
const SHOW: PhotoModeRef = PhotoModeRef::Tool {
    tool: "sample",
    mode: "show",
};

/// The pickers' buttons, by their full names: Sample has no messages, so its words are
/// its message ids.
const QUAD: &str = "tool-sample-picker-brightness-full";
const SPREAD_BUTTON: &str = "tool-sample-picker-spread-full";
const SHOW_BUTTON: &str = "tool-sample-picker-show-full";

/// Where the panel is, and the photo, its frame a pixel a point.
const PANEL: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(320.0, 400.0),
};
const PHOTO: Rect = Rect {
    min: pos2(340.0, 40.0),
    max: pos2(740.0, 340.0),
};
const PIXELS: [u32; 2] = [400, 300];

const DEFAULT_AREA: Region = Region::Area([0.02, 0.02, 0.98, 0.98]);

/// Sample's section and the photo, wired as the app wires them: a press on a button
/// sends its command, the photo shows the picker on and sends what the pointer and the
/// keys do, every command numbered as the session numbers it. The session's answers
/// are the test's to give ([`answer`]).
struct Scene {
    mirror: Mirror,
    said: Said,
    values: Values,
    number: u64,
    sent: Vec<PhotoModeCommand>,
}

impl Scene {
    fn send(&mut self, command: PhotoModeCommand, ctx: &egui::Context) {
        let showing = Showing::of(&command, TOOLS);
        self.number += 1;
        showing.sent(
            self.number,
            &mut self.mirror,
            &mut self.said,
            &self.values,
            ctx,
        );
        self.sent.push(command);
    }
}

/// Sample's values at its definition's defaults, every control available.
fn values() -> Values {
    let definition = Sample.definition();
    let controls = definition
        .controls
        .iter()
        .map(|control| ControlState {
            control: control.id,
            value: control.default(),
            default: control.default(),
            mark: None,
            available: true,
            options: Vec::new(),
            range: None,
            visible: true,
            label_value: None,
        })
        .collect();
    Values {
        tools: vec![ToolState {
            tool: definition.tool.id,
            always_on: definition.always_on,
            off: false,
            enabled: true,
            edited: false,
            hidden: false,
            view: None,
            controls,
            presets: Vec::new(),
            views: Vec::new(),
            computed: Vec::new(),
            readouts: Vec::new(),
            actions: Vec::new(),
            warnings: Vec::new(),
            turned: false,
            stage: None,
            worked: Vec::new(),
            unavailable: Vec::new(),
            notes: Vec::new(),
        }],
        settings: Vec::new(),
        edited: false,
        through: 0,
        extent: [6000, 4000],
        live: true,
        styles: Vec::new(),
    }
}

/// The scene on `os`.
fn scene_on(os: OperatingSystem) -> Harness<'static, Scene> {
    let mut harness = harness()
        .with_size(vec2(760.0, 400.0))
        .with_os(os)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            |ui, scene: &mut Scene| {
                let ctx = ui.ctx().clone();
                let t = apertrust_ui::theme(&ctx);
                let colours = &t.colors;
                (ui.painter()).rect_filled(ctx.content_rect(), 0.0, colours.photo_surround);
                ui.painter().rect_filled(PANEL, 0.0, colours.panel);
                let pickers = tool_panel::picker_rows::Pickers {
                    drawn: &["sample"],
                    on: scene.mirror.active(),
                    readouts: &[],
                    enabled: true,
                    why: None,
                    ..tool_panel::picker_rows::Pickers::NONE
                };
                let state = &scene.values.tools[0];
                let changes = ui
                    .scope_builder(UiBuilder::new().max_rect(PANEL), |ui| {
                        tool_panel::processing::section(
                            ui,
                            registry(),
                            &Sample,
                            state,
                            tool_panel::header::Head {
                                open: true,
                                ..tool_panel::header::Head::default()
                            },
                            &Panels::default(),
                            &|_: &str| false,
                            apertrust_ui::components::ShownAs::Sliders,
                            true,
                            None,
                            &pickers,
                            &crate::readouts::Readouts::default(),
                            apertrust_ui::components::Scale::Linear,
                            &apertrust_plugin::ImageContext::full(8, 8),
                            None,
                        )
                    })
                    .inner;
                for change in changes {
                    if let Change::PhotoMode {
                        tool,
                        picker,
                        action,
                        keys,
                    } = change
                    {
                        let picker = PhotoModeRef::Tool { tool, mode: picker };
                        scene.send(pressed(picker, action, keys, Vec::new(), None), &ctx);
                    }
                }
                // A sky over a pale wall over earth, as the wireframe's photo.
                let bands = [(141, 162, 181), (217, 210, 196), (110, 91, 69)];
                for (i, (r, g, b)) in bands.into_iter().enumerate() {
                    let third = PHOTO.height() / 3.0;
                    let band = Rect::from_min_size(
                        PHOTO.min + vec2(0.0, i as f32 * third),
                        vec2(PHOTO.width(), third),
                    );
                    (ui.painter()).rect_filled(band, 0.0, Color32::from_rgb(r, g, b));
                }
                let shown = (scene.mirror.active()).zip(scene.mirror.region());
                let Some((picker, region)) = shown else {
                    return;
                };
                let PhotoModeRef::Tool { mode: id, .. } = picker else {
                    return;
                };
                let words = apertrust_ui::translator(&ctx);
                let name = name(&words, Sample.definition(), id);
                let label = label(&words, Sample.definition(), id);
                let kind = Sample.definition().picker(id).expect("declared").kind;
                let on = OnPhoto {
                    picker,
                    kind,
                    area: PHOTO,
                    photo: PHOTO,
                    fitted: PHOTO.size(),
                    pixels: PIXELS,
                    region,
                    switched: scene.mirror.switched(region),
                    colour: sampled(scene.mirror.reading()),
                    name: &name,
                    label: &label,
                    badge: badge(Sample.definition(), id),
                    panning: false,
                };
                for command in on_photo(ui, &on).commands {
                    scene.send(command, &ctx);
                }
                live_region(ui, PHOTO.left_bottom(), scene.said.text());
            },
            Scene {
                mirror: Mirror::default(),
                said: Said::default(),
                values: values(),
                number: 0,
                sent: Vec::new(),
            },
        );
    harness.run();
    harness
}

fn scene() -> Harness<'static, Scene> {
    scene_on(OperatingSystem::Nix)
}

/// The session's reading of `picker` at `region`, through `through`, its frame's mean
/// a warm grey.
fn reading(picker: PhotoModeRef, region: Region, through: u64) -> PickerReading {
    PickerReading {
        through,
        mode: picker,
        region,
        tool: None,
        frame: Some(FrameReading {
            rgb: [[0.6, 0.5, 0.4]; 3],
            lab: [[0.0; 3]; 3],
        }),
    }
}

/// The session answers every command sent: the active picker at `region`.
fn answer(harness: &mut Harness<'_, Scene>, region: Region) {
    let scene = harness.state_mut();
    let picker = scene.mirror.active().expect("a picker on");
    let through = scene.number;
    scene
        .mirror
        .apply(through, Some(reading(picker, region, through)));
    harness.run();
}

fn sent(harness: &mut Harness<'_, Scene>) -> Vec<PhotoModeCommand> {
    std::mem::take(&mut harness.state_mut().sent)
}

fn toggled(harness: &Harness<'_, Scene>, name: &str) -> Option<Toggled> {
    harness
        .get_by_role_and_label(Role::Button, name)
        .accesskit_node()
        .toggled()
}

fn on(picker: PhotoModeRef, area: bool, keys: PickKeys) -> PhotoModeCommand {
    PhotoModeCommand::On {
        mode: picker,
        area,
        keys,
        settings: Vec::new(),
        channel: None,
    }
}

/// A point on the photo, in the photo's coordinates, on the screen.
fn at(x: f32, y: f32) -> egui::Pos2 {
    PHOTO.min + vec2(x * PHOTO.width(), y * PHOTO.height())
}

/// The picker on the photo, as screen readers find it: a group with a value.
fn on_the_photo<'h, S>(harness: &'h Harness<'_, S>) -> egui_kittest::Node<'h> {
    harness.get_by(|node| node.role() == Role::Group && node.value().is_some())
}

fn shown_on_the_photo<S>(harness: &Harness<'_, S>) -> bool {
    (harness.query_by(|node| node.role() == Role::Group && node.value().is_some())).is_some()
}

/// The quad and the row's buttons show their picker on, at once as pressed, and a
/// press on the one on turns it off; a right-click on a row's button and Ctrl-click
/// on either turn it on as an area, the keys held riding with it. Turning one on moves
/// the focus to the photo, where its marks show once the session's reading arrives.
#[test]
fn the_panel_s_buttons_show_the_picker_on_and_turn_it_on_and_off() {
    let mut harness = scene();
    for button in [QUAD, SPREAD_BUTTON, SHOW_BUTTON] {
        assert_eq!(toggled(&harness, button), Some(Toggled::False), "{button}");
    }
    // The row's label, at its start.
    harness.get_by_label("tool-sample-group-measure");

    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [on(BRIGHTNESS, false, PickKeys::default())]
    );
    assert_eq!(toggled(&harness, QUAD), Some(Toggled::True));
    assert!(!shown_on_the_photo(&harness));
    answer(&mut harness, DEFAULT_AREA);
    let photo = on_the_photo(&harness);
    assert!(photo.is_focused());
    assert_eq!(
        photo.accesskit_node().label().as_deref(),
        Some("Picker area, tool-sample-control-brightness-full")
    );
    assert_eq!(
        photo.value().as_deref(),
        Some("area from 2%, 2% to 98%, 98%")
    );

    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    assert_eq!(sent(&mut harness), [PhotoModeCommand::Off]);
    assert_eq!(toggled(&harness, QUAD), Some(Toggled::False));
    assert!(!shown_on_the_photo(&harness));

    harness
        .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
        .click_secondary();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, SHOW_BUTTON)
        .click_modifiers(Modifiers::COMMAND);
    harness.run();
    let command = PickKeys {
        command: true,
        shift: false,
    };
    assert_eq!(
        sent(&mut harness),
        [
            on(SPREAD, true, PickKeys::default()),
            on(SHOW, true, command)
        ]
    );
    assert_eq!(toggled(&harness, SHOW_BUTTON), Some(Toggled::True));
    assert_eq!(toggled(&harness, SPREAD_BUTTON), Some(Toggled::False));
}

/// Presses at `from` and releases at `to` on the photo, moving between them.
fn drag<S>(harness: &mut Harness<'_, S>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    if to != from {
        harness.hover_at(to);
        harness.run();
    }
    harness.event(egui::Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// A point follows a drag at once, each step `done: false` and the release `done:
/// true`, before any reading includes it.
#[test]
fn a_dragged_point_sends_its_steps_then_its_release() {
    let mut harness = scene();
    harness
        .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
        .click();
    harness.run();
    answer(&mut harness, Region::Point([0.5, 0.5]));
    sent(&mut harness);
    drag(&mut harness, at(0.25, 0.5), at(0.3, 0.75));
    let point = |at, done| PhotoModeCommand::Point {
        at,
        done,
        keys: PickKeys::default(),
    };
    assert_eq!(
        sent(&mut harness),
        [
            point([0.25, 0.5], false),
            point([0.3, 0.75], false),
            point([0.3, 0.75], true)
        ]
    );
    assert_eq!(
        harness.state().mirror.region(),
        Some(Region::Point([0.3, 0.75]))
    );
    assert_eq!(
        on_the_photo(&harness).value().as_deref(),
        Some("point at 30%, 75%")
    );
}

/// A second finger down mid-drag, a touch screen's pinch, ends the drag where it was,
/// and the fingers' moves pick nothing more.
#[test]
fn a_pinch_ends_a_drag_where_it_was() {
    let mut harness = scene();
    harness
        .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
        .click();
    harness.run();
    answer(&mut harness, Region::Point([0.5, 0.5]));
    sent(&mut harness);
    let touch = |finger: u64, phase, pos| egui::Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(finger),
        phase,
        pos,
        force: None,
    };
    let (first, second) = (at(0.25, 0.5), at(0.75, 0.5));
    harness.hover_at(first);
    harness.run();
    harness.drag_at(first);
    harness.run();
    harness.event(touch(0, egui::TouchPhase::Start, first));
    harness.event(touch(1, egui::TouchPhase::Start, second));
    harness.run();
    let moved = at(0.2, 0.5);
    harness.event(egui::Event::PointerMoved(moved));
    harness.event(touch(0, egui::TouchPhase::Move, moved));
    harness.run();
    let point = |at, done| PhotoModeCommand::Point {
        at,
        done,
        keys: PickKeys::default(),
    };
    assert_eq!(
        sent(&mut harness),
        [point([0.25, 0.5], false), point([0.25, 0.5], true)]
    );
}

/// A press within 6 points of an area's corner takes it, the opposite corner held; one
/// elsewhere draws a new area round it, 2 % of the photo's width each way and as tall
/// on screen; a corner taken and let go where it was sends nothing.
#[test]
fn an_area_is_dragged_by_its_corner_or_drawn_anew() {
    let mut harness = scene();
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, DEFAULT_AREA);
    sent(&mut harness);
    let area = |from, to, done| PhotoModeCommand::Area {
        from,
        to,
        done,
        keys: PickKeys::default(),
    };

    let corner = at(0.98, 0.98) + vec2(4.0, -3.0);
    drag(&mut harness, corner, at(0.5, 0.5));
    assert_eq!(
        sent(&mut harness),
        [
            area([0.02, 0.02], [0.5, 0.5], false),
            area([0.02, 0.02], [0.5, 0.5], true)
        ]
    );

    let down = 0.02 * PHOTO.width() / PHOTO.height();
    let new = ([0.75 - 0.02, 0.75 - down], [0.75 + 0.02, 0.75 + down]);
    drag(&mut harness, at(0.75, 0.75), at(0.75, 0.75));
    assert_eq!(
        sent(&mut harness),
        [area(new.0, new.1, false), area(new.0, new.1, true)]
    );
    // The new area's top left: taken and let go where it was.
    let shown = harness.state().mirror.region();
    drag(&mut harness, at(new.0[0], new.0[1]), at(new.0[0], new.0[1]));
    assert_eq!(sent(&mut harness), []);
    assert_eq!(harness.state().mirror.region(), shown);

    // Exactly 6 points from a corner is outside it, as darktable's `<`: a new area.
    answer(&mut harness, DEFAULT_AREA);
    let outside = at(0.02, 0.02) + vec2(-6.0, 2.0);
    drag(&mut harness, outside, outside);
    assert!(matches!(
        sent(&mut harness)[..],
        [PhotoModeCommand::Area { from, .. }, _] if from != [0.98, 0.98]
    ));
}

/// Where `pos` on the screen is in the photo's coordinates, as the photo takes a press.
fn photo_at(pos: egui::Pos2) -> [f32; 2] {
    let p = (pos - PHOTO.min) / PHOTO.size();
    [p.x, p.y]
}

fn area(from: [f32; 2], to: [f32; 2], done: bool) -> PhotoModeCommand {
    PhotoModeCommand::Area {
        from,
        to,
        done,
        keys: PickKeys::default(),
    }
}

/// The click's area round the photo's middle, as a press there sends it.
fn clicked(done: bool) -> PhotoModeCommand {
    let [left, top, right, bottom] = Region::pressed([0.5, 0.5], 400.0 / 300.0);
    area([left, top], [right, bottom], done)
}

/// A press is a click until the pointer goes more than 6 points from where it went
/// down, egui's `max_click_dist` (decision 105): on an area picker the click's area
/// stays as the press sent it, done on the release. Past them the area runs from the
/// press to the pointer, at least a frame pixel each way, and stays a drag when the
/// pointer comes back.
#[test]
fn an_area_s_press_is_a_click_until_it_moves_past_6_points() {
    let mut harness = scene();
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, DEFAULT_AREA);
    sent(&mut harness);
    let press = at(0.5, 0.5);
    for by in [vec2(5.0, 0.0), vec2(0.0, -6.0), vec2(-6.0, 0.0)] {
        answer(&mut harness, DEFAULT_AREA);
        drag(&mut harness, press, press + by);
        assert_eq!(
            sent(&mut harness),
            [clicked(false), clicked(true)],
            "{by:?}"
        );
    }

    answer(&mut harness, DEFAULT_AREA);
    let past = press + vec2(7.0, 0.0);
    drag(&mut harness, press, past);
    let pixel = [1.0 / 400.0, 1.0 / 300.0];
    let to = at_least_a_pixel([0.5, 0.5], photo_at(past), pixel);
    assert_eq!(
        sent(&mut harness),
        [
            clicked(false),
            area([0.5, 0.5], to, false),
            area([0.5, 0.5], to, true)
        ]
    );

    // Back to the press after passing the threshold: still a drag.
    answer(&mut harness, DEFAULT_AREA);
    harness.hover_at(press);
    harness.run();
    harness.drag_at(press);
    harness.run();
    harness.hover_at(past);
    harness.run();
    harness.hover_at(press);
    harness.run();
    harness.drop_at(press);
    harness.run();
    let back = at_least_a_pixel([0.5, 0.5], [0.5, 0.5], pixel);
    assert_eq!(
        sent(&mut harness),
        [
            clicked(false),
            area([0.5, 0.5], to, false),
            area([0.5, 0.5], back, false),
            area([0.5, 0.5], back, true)
        ]
    );
}

/// Time never counts: a press held still for over a second, egui's click time being
/// 0.8 s, is a click all the same.
#[test]
fn a_press_held_still_is_a_click_however_long() {
    let mut harness = scene();
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, DEFAULT_AREA);
    sent(&mut harness);
    let press = at(0.5, 0.5);
    harness.hover_at(press);
    harness.run();
    harness.drag_at(press);
    // Each step a quarter of a second.
    for _ in 0..5 {
        harness.step();
    }
    harness.hover_at(press + vec2(3.0, 2.0));
    harness.step();
    harness.drop_at(press + vec2(3.0, 2.0));
    harness.run();
    assert_eq!(sent(&mut harness), [clicked(false), clicked(true)]);
}

/// A corner taken moves nothing until the pointer is past the threshold: let go within
/// it, nothing is sent; past it, the area runs from the opposite corner.
#[test]
fn a_corner_moves_only_past_6_points() {
    let mut harness = scene();
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, DEFAULT_AREA);
    sent(&mut harness);
    let corner = at(0.98, 0.98);
    drag(&mut harness, corner, corner + vec2(-5.0, 0.0));
    assert_eq!(sent(&mut harness), []);
    assert_eq!(harness.state().mirror.region(), Some(DEFAULT_AREA));
    let past = corner + vec2(-7.0, 0.0);
    drag(&mut harness, corner, past);
    assert_eq!(
        sent(&mut harness),
        [
            area([0.02, 0.02], photo_at(past), false),
            area([0.02, 0.02], photo_at(past), true)
        ]
    );
}

/// A point stays where the press put it until the pointer is past the threshold, then
/// follows it.
#[test]
fn a_point_follows_only_past_6_points() {
    let mut harness = scene();
    harness
        .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
        .click();
    harness.run();
    answer(&mut harness, Region::Point([0.5, 0.5]));
    sent(&mut harness);
    let point = |at, done| PhotoModeCommand::Point {
        at,
        done,
        keys: PickKeys::default(),
    };
    let press = at(0.25, 0.5);
    drag(&mut harness, press, press + vec2(5.0, 0.0));
    assert_eq!(
        sent(&mut harness),
        [point([0.25, 0.5], false), point([0.25, 0.5], true)]
    );
    let past = press + vec2(7.0, 0.0);
    drag(&mut harness, press, past);
    assert_eq!(
        sent(&mut harness),
        [
            point([0.25, 0.5], false),
            point(photo_at(past), false),
            point(photo_at(past), true)
        ]
    );
}

/// The threshold is egui's default click distance, a drag only past it; and in Standard
/// only the secondary button itself resets an area, never egui's long press on a touch
/// screen, which in Touch mode is the secondary press and resets it too.
#[test]
fn the_threshold_is_egui_s_and_a_long_press_resets_only_in_touch_mode() {
    assert_eq!(CLICK, egui::InputOptions::default().max_click_dist);
    let origin = pos2(100.0, 100.0);
    assert!(!dragging(origin, origin + vec2(5.9, 0.0)));
    assert!(!dragging(origin, origin + vec2(0.0, 6.0)));
    assert!(dragging(origin, origin + vec2(6.1, 0.0)));
    let area = Region::Area([0.2, 0.2, 0.4, 0.4]);
    let point = Region::Point([0.5, 0.5]);
    for touch in [false, true] {
        assert!(resets(true, false, touch, area));
        assert!(!resets(false, false, touch, area));
        assert!(!resets(true, false, touch, point));
        assert!(!resets(true, true, touch, point));
    }
    assert!(!resets(true, true, false, area));
    assert!(resets(true, true, true, area));
}

/// A finger's long press on the photo: in Touch mode the secondary press, the press's
/// click's area replaced by `Reset` as it is held and nothing more on the lift, a point
/// let go there as a release lets it go; in Standard no right-click, the click's area
/// done on the lift (decisions 94 and 105).
#[test]
fn a_long_press_resets_the_area_in_touch_mode_alone() {
    use apertrust_ui::testing::{long_press, touch};
    let middle = at(0.5, 0.5);
    for mode in [Mode::Touch, Mode::Standard] {
        let mut harness = scene();
        harness.get_by_role_and_label(Role::Button, QUAD).click();
        harness.run();
        answer(&mut harness, DEFAULT_AREA);
        apertrust_ui::set_mode(&harness.ctx, mode);
        harness.run();
        sent(&mut harness);
        long_press(&mut harness, middle);
        let held = sent(&mut harness);
        touch(&mut harness, egui::TouchPhase::End, middle);
        harness.run();
        let lifted = sent(&mut harness);
        match mode {
            Mode::Touch => {
                assert_eq!(held, [clicked(false), PhotoModeCommand::Reset]);
                assert_eq!(lifted, []);
            }
            Mode::Standard => {
                assert_eq!(held, [clicked(false)]);
                assert_eq!(lifted, [clicked(true)]);
            }
        }
    }
    let mut harness = scene();
    harness
        .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
        .click();
    harness.run();
    answer(&mut harness, Region::Point([0.25, 0.25]));
    apertrust_ui::set_mode(&harness.ctx, Mode::Touch);
    harness.run();
    sent(&mut harness);
    let point = |done| PhotoModeCommand::Point {
        at: [0.5, 0.5],
        done,
        keys: PickKeys::default(),
    };
    long_press(&mut harness, middle);
    assert_eq!(sent(&mut harness), [point(false), point(true)]);
    touch(&mut harness, egui::TouchPhase::End, middle);
    harness.run();
    assert_eq!(sent(&mut harness), []);
}

/// Clicks `button` in the photo's middle with `modifiers` held.
fn click<S>(harness: &mut Harness<'_, S>, button: PointerButton, modifiers: Modifiers) {
    harness.hover_at(at(0.5, 0.5));
    harness.run();
    for pressed in [true, false] {
        let event = egui::Event::PointerButton {
            pos: at(0.5, 0.5),
            button,
            pressed,
            modifiers,
        };
        harness.event_modifiers(event, modifiers);
    }
    harness.run();
}

const COMMAND: PickKeys = PickKeys {
    command: true,
    shift: false,
};

/// A picker that takes one kind keeps it (decision 105): on the area picker Ctrl-click,
/// Cmd-click on the Mac, is a plain click carrying `command`, making the click's area; a
/// picker that takes both kinds still switches. A right-click resets an area, as the
/// Mac's Control-click does, and on a point does nothing, as darktable's.
#[test]
fn ctrl_click_is_a_click_on_one_kind_and_a_right_click_resets_an_area() {
    let with_command = |done| match clicked(done) {
        PhotoModeCommand::Area { from, to, done, .. } => PhotoModeCommand::Area {
            from,
            to,
            done,
            keys: COMMAND,
        },
        other => other,
    };
    let mut harness = scene();
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, DEFAULT_AREA);
    sent(&mut harness);
    click(&mut harness, PointerButton::Secondary, Modifiers::NONE);
    click(&mut harness, PointerButton::Primary, Modifiers::COMMAND);
    assert_eq!(
        sent(&mut harness),
        [
            PhotoModeCommand::Reset,
            with_command(false),
            with_command(true)
        ]
    );

    // On the Mac, Control-click is the right-click, and Cmd-click a click.
    let mut harness = scene_on(OperatingSystem::Mac);
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, DEFAULT_AREA);
    sent(&mut harness);
    click(&mut harness, PointerButton::Primary, Modifiers::CTRL);
    click(&mut harness, PointerButton::Primary, Modifiers::MAC_CMD);
    assert_eq!(
        sent(&mut harness),
        [
            PhotoModeCommand::Reset,
            with_command(false),
            with_command(true)
        ]
    );

    // A picker that takes both kinds, turned on as an area: Ctrl-click switches, and a
    // right-click on its point does nothing.
    for (os, command) in [
        (OperatingSystem::Nix, Modifiers::COMMAND),
        (OperatingSystem::Mac, Modifiers::MAC_CMD),
    ] {
        let mut harness = scene_on(os);
        harness
            .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
            .click_secondary();
        harness.run();
        answer(&mut harness, DEFAULT_AREA);
        sent(&mut harness);
        click(&mut harness, PointerButton::Primary, command);
        assert_eq!(sent(&mut harness), [PhotoModeCommand::Switch], "{os:?}");
        answer(&mut harness, Region::Point([0.5, 0.5]));
        click(&mut harness, PointerButton::Secondary, Modifiers::NONE);
        if os == OperatingSystem::Mac {
            click(&mut harness, PointerButton::Primary, Modifiers::CTRL);
        }
        assert_eq!(sent(&mut harness), [], "{os:?}");
    }
}

/// A picker of `kind` alone over the photo at `region`, on `os`, as the Viewer draws it:
/// the commands it sends.
fn alone(
    kind: PickerKind,
    region: Region,
    os: OperatingSystem,
) -> Harness<'static, Vec<PhotoModeCommand>> {
    let mut harness = harness()
        .with_size(vec2(760.0, 400.0))
        .with_os(os)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, sent: &mut Vec<PhotoModeCommand>| {
                let on = OnPhoto {
                    picker: SPREAD,
                    kind,
                    area: PHOTO,
                    photo: PHOTO,
                    fitted: PHOTO.size(),
                    pixels: PIXELS,
                    region,
                    switched: region,
                    colour: Color32::RED,
                    name: "",
                    label: "",
                    badge: Icon::Pick,
                    panning: false,
                };
                sent.extend(on_photo(ui, &on).commands);
            },
            Vec::new(),
        );
    harness.run();
    harness
}

/// A point picker keeps its point: Ctrl-click, Cmd-click on the Mac, moves the point,
/// carrying `command`, and Space on its focused node does nothing.
#[test]
fn a_point_picker_s_ctrl_click_moves_the_point_and_space_does_nothing() {
    let point = |done| PhotoModeCommand::Point {
        at: [0.5, 0.5],
        done,
        keys: COMMAND,
    };
    for (os, command) in [
        (OperatingSystem::Nix, Modifiers::COMMAND),
        (OperatingSystem::Mac, Modifiers::MAC_CMD),
    ] {
        let mut harness = alone(PickerKind::Point, Region::Point([0.25, 0.25]), os);
        click(&mut harness, PointerButton::Primary, command);
        assert_eq!(
            std::mem::take(harness.state_mut()),
            [point(false), point(true)],
            "{os:?}"
        );
        assert!(on_the_photo(&harness).is_focused());
        harness.key_press(Key::Space);
        harness.run();
        assert_eq!(harness.state()[..], [], "{os:?}");
    }
}

/// With the picker on the photo focused: the arrows move it a frame pixel, Shift ten,
/// Alt with them an area's right or bottom edge, Delete and Backspace reset, and Esc ends
/// it, the focus back on its button. Each is a completed change. Space switches nothing
/// on the area picker, which takes one kind (decision 105); it switches one with both
/// ([`a_switch_or_a_reset_shows_at_once_and_the_keys_after_it_follow`]).
#[test]
fn the_keys_move_resize_reset_and_end_it() {
    let mut harness = scene();
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, Region::Area([0.25, 0.25, 0.5, 0.5]));
    sent(&mut harness);
    assert!(on_the_photo(&harness).is_focused());
    let (x, y) = (1.0 / 400.0_f32, 1.0 / 300.0_f32);
    let area = |from, to| PhotoModeCommand::Area {
        from,
        to,
        done: true,
        keys: PickKeys::default(),
    };
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowDown);
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowRight);
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT | Modifiers::SHIFT, Key::ArrowUp);
    harness.run();
    let (left, right) = (0.25 + x, 0.5 + x);
    let (top, bottom) = (0.25 + 10.0 * y, 0.5 + 10.0 * y);
    assert_eq!(
        sent(&mut harness),
        [
            area([left, 0.25], [right, 0.5]),
            area([left, top], [right, bottom]),
            area([left, top], [right + x, bottom]),
            area([left, top], [right + x, bottom - 10.0 * y]),
        ]
    );
    for key in [Key::Space, Key::Delete, Key::Backspace] {
        harness.key_press(key);
        harness.run();
    }
    assert_eq!(
        sent(&mut harness),
        [PhotoModeCommand::Reset, PhotoModeCommand::Reset]
    );
    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert_eq!(sent(&mut harness), [PhotoModeCommand::Off]);
    assert!(!shown_on_the_photo(&harness));
    assert!(
        harness
            .get_by_role_and_label(Role::Button, QUAD)
            .is_focused()
    );
}

/// Screen readers move the picker along x with Increment and Decrement, and along y
/// with its custom actions, Move up and Move down.
#[test]
fn screen_readers_move_the_picker_on_the_photo() {
    let mut harness = scene();
    harness
        .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
        .click();
    harness.run();
    answer(&mut harness, Region::Point([0.5, 0.5]));
    sent(&mut harness);
    on_the_photo(&harness).increment_accesskit();
    harness.run();
    harness.event(egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::CustomAction,
        target_tree: TreeId::ROOT,
        target_node: photo_id().accesskit_id(),
        data: Some(ActionData::CustomAction(MOVE_DOWN)),
    }));
    harness.run();
    let (x, y) = (1.0 / 400.0_f32, 1.0 / 300.0_f32);
    let point = |at| PhotoModeCommand::Point {
        at,
        done: true,
        keys: PickKeys::default(),
    };
    assert_eq!(
        sent(&mut harness),
        [point([0.5 + x, 0.5]), point([0.5 + x, 0.5 + y])]
    );
}

/// The live region is a polite status on the photo.
fn said(harness: &Harness<'_, Scene>) -> String {
    let live = harness
        .query_all_by_role(Role::Status)
        .find(|node| node.accesskit_node().data().live() == Some(Live::Polite))
        .expect("a live region");
    live.accesskit_node()
        .label()
        .unwrap_or_default()
        .to_string()
}

/// A pick is read out once a reading includes the last move and the picker has rested
/// half a second: each control it changed with its value, else the frame's colour.
#[test]
fn a_pick_is_read_out_once_it_has_rested() {
    let words = Translator::new(Locale::EnGb);
    let mut values = values();
    let mut said = Said::default();
    let now = Instant::now();
    said.moved(3, now, BRIGHTNESS, &values);
    // A later step of the same drag keeps what the values were as it began.
    said.moved(4, now + Duration::from_millis(100), BRIGHTNESS, &values);
    let brightness = &mut values.tools[0].controls[0];
    assert_eq!(brightness.control, "brightness");
    brightness.value = ControlValue::Number(0.5);
    let at = |ms| now + Duration::from_millis(ms);
    let read = reading(BRIGHTNESS, DEFAULT_AREA, 4);
    let early = reading(BRIGHTNESS, DEFAULT_AREA, 3);
    let update =
        |said: &mut Said, ms, read| said.update(at(ms), Some(read), &values, TOOLS, &words);
    assert_eq!(
        update(&mut said, 400, &read),
        Some(Duration::from_millis(200))
    );
    assert_eq!(said.text(), "");
    // Rested, but no reading includes the last move yet.
    assert_eq!(update(&mut said, 700, &early), None);
    assert_eq!(said.text(), "");
    assert_eq!(update(&mut said, 700, &read), None);
    assert_eq!(said.text(), "tool-sample-control-brightness-label +0.50 EV");

    // The picker turning off, or another on, forgets what was said and what waits.
    said.follow(Some(BRIGHTNESS));
    assert_ne!(said.text(), "");
    said.follow(None);
    assert_eq!(said.text(), "");
    said.moved(5, at(750), BRIGHTNESS, &values);
    said.follow(Some(SPREAD));
    assert_eq!(update(&mut said, 1400, &read), None);
    assert_eq!(said.text(), "");

    // A pick that changed nothing reads out the colour measured.
    said.moved(5, at(800), SHOW, &values);
    let read = reading(SHOW, Region::Point([0.5, 0.5]), 5);
    assert_eq!(update(&mut said, 1400, &read), None);
    assert_eq!(said.text(), "mean RGB 153, 128, 102");
}

/// The scene's live region says it, after the picker has rested.
#[test]
fn the_live_region_reads_the_pick_out() {
    let mut harness = scene();
    harness
        .get_by_role_and_label(Role::Button, SHOW_BUTTON)
        .click();
    harness.run();
    answer(&mut harness, Region::Point([0.5, 0.5]));
    assert_eq!(said(&harness), "");
    // As the app's frame does: a frame once the rest is over.
    std::thread::sleep(RESTS);
    let scene = harness.state_mut();
    let words = Translator::new(Locale::EnGb);
    let reading = scene.mirror.reading().cloned();
    scene.said.update(
        Instant::now(),
        reading.as_ref(),
        &scene.values,
        TOOLS,
        &words,
    );
    harness.run();
    assert_eq!(said(&harness), "mean RGB 153, 128, 102");
}

/// Esc's focus given back to a picker's button is taken by that button within two
/// frames, never later, nor once a picker turns on again.
#[test]
fn the_focus_given_back_lasts_two_frames() {
    let ctx = egui::Context::default();
    let frame = |ctx: &egui::Context| {
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
    };
    give_back(&ctx, SPREAD);
    frame(&ctx);
    assert!(!takes_back(&ctx, SHOW));
    assert!(takes_back(&ctx, SPREAD));
    assert!(!takes_back(&ctx, SPREAD));

    give_back(&ctx, SPREAD);
    for _ in 0..3 {
        frame(&ctx);
    }
    assert!(!takes_back(&ctx, SPREAD));

    give_back(&ctx, SPREAD);
    focus_photo(&ctx);
    assert!(!takes_back(&ctx, SPREAD));
}

/// A release to where the last move left the picker brings no reading of its own: the
/// live region reads the pick out from the move's reading once the picker has rested.
#[test]
fn a_release_where_the_move_left_it_waits_for_no_reading_of_its_own() {
    let words = Translator::new(Locale::EnGb);
    let ctx = egui::Context::default();
    let values = values();
    let (mut mirror, mut said) = (Mirror::default(), Said::default());
    let send = |number, command: PhotoModeCommand, mirror: &mut Mirror, said: &mut Said| {
        Showing::of(&command, TOOLS).sent(number, mirror, said, &values, &ctx);
    };
    send(
        1,
        on(SHOW, false, PickKeys::default()),
        &mut mirror,
        &mut said,
    );
    mirror.apply(1, Some(reading(SHOW, Region::Point([0.5, 0.5]), 1)));
    let point = |done| PhotoModeCommand::Point {
        at: [0.3, 0.3],
        done,
        keys: PickKeys::default(),
    };
    send(2, point(false), &mut mirror, &mut said);
    send(3, point(true), &mut mirror, &mut said);
    // The session measures the move; the release, unchanged, brings nothing.
    mirror.apply(2, Some(reading(SHOW, Region::Point([0.3, 0.3]), 2)));
    let later = Instant::now() + RESTS + Duration::from_millis(100);
    assert_eq!(
        said.update(later, mirror.reading(), &values, TOOLS, &words),
        None
    );
    assert_eq!(said.text(), "mean RGB 153, 128, 102");
}

/// `Switch` and `Reset` show at once where they take the picker, so a move after them,
/// in the same frame or before their reading, moves that kind: Space then → on a
/// point moves the area `Switch` went to, and a reset area is darktable's default.
#[test]
fn a_switch_or_a_reset_shows_at_once_and_the_keys_after_it_follow() {
    let mut harness = scene();
    harness
        .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
        .click();
    harness.run();
    answer(&mut harness, Region::Point([0.5, 0.5]));
    sent(&mut harness);
    harness.key_press(Key::Space);
    harness.key_press(Key::ArrowRight);
    harness.run();
    let x = 1.0 / 400.0_f32;
    assert_eq!(
        sent(&mut harness),
        [
            PhotoModeCommand::Switch,
            PhotoModeCommand::Area {
                from: [0.02 + x, 0.02],
                to: [0.98 + x, 0.98],
                done: true,
                keys: PickKeys::default(),
            }
        ]
    );
    // Switched back before any reading: the point it left.
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(sent(&mut harness), [PhotoModeCommand::Switch]);
    assert_eq!(
        harness.state().mirror.region(),
        Some(Region::Point([0.5, 0.5]))
    );
    harness.key_press(Key::Space);
    harness.key_press(Key::Delete);
    harness.run();
    sent(&mut harness);
    assert_eq!(harness.state().mirror.region(), Some(DEFAULT_AREA));
}

#[test]
fn keyboard_changes_cancel_the_pointer_gesture() {
    for key in [Key::Space, Key::Delete] {
        let mut harness = scene();
        harness
            .get_by_role_and_label(Role::Button, SPREAD_BUTTON)
            .click();
        harness.run();
        answer(&mut harness, Region::Point([0.5, 0.5]));
        sent(&mut harness);
        harness.hover_at(at(0.3, 0.3));
        harness.run();
        harness.drag_at(at(0.3, 0.3));
        harness.run();
        sent(&mut harness);
        harness.key_press(key);
        harness.run();
        assert!(!sent(&mut harness).is_empty());
        let region = harness.state().mirror.region();
        harness.hover_at(at(0.6, 0.6));
        harness.run();
        assert!(sent(&mut harness).is_empty());
        assert_eq!(harness.state().mirror.region(), region);
    }
}

/// A press on an area's corner and a move in the same frame take the corner, from
/// where the press was, and follow the move.
#[test]
fn a_press_and_a_move_in_one_frame_take_the_corner_pressed() {
    let mut harness = scene();
    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, DEFAULT_AREA);
    sent(&mut harness);
    let corner = at(0.98, 0.98);
    harness.hover_at(corner);
    harness.run();
    harness.event(egui::Event::PointerButton {
        pos: corner,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.event(egui::Event::PointerMoved(at(0.5, 0.5)));
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [PhotoModeCommand::Area {
            from: [0.02, 0.02],
            to: [0.5, 0.5],
            done: false,
            keys: PickKeys::default(),
        }]
    );
}

/// A reading measured before a move never replaces the place the move sent in the
/// mirror's memory of places: switching away and back before the move's reading comes
/// returns to the moved place.
#[test]
fn an_older_reading_keeps_the_place_a_later_move_sent() {
    let mut mirror = Mirror::default();
    mirror.asked(1, Some((BRIGHTNESS, true)));
    let (old, new) = ([0.1, 0.1, 0.4, 0.4], [0.2, 0.2, 0.6, 0.6]);
    mirror.apply(1, Some(reading(BRIGHTNESS, Region::Area(old), 1)));
    mirror.sent(2, Region::Area(new));
    // The frame before the move, measured late.
    mirror.apply(1, Some(reading(BRIGHTNESS, Region::Area(old), 1)));
    assert_eq!(
        mirror.switched(Region::Point([0.5, 0.5])),
        Region::Area(new)
    );
}

/// What the app asked shows until the session answers: a picker on or off, and the
/// region sent, until a reading through its command; a refused command stops showing.
#[test]
fn what_the_app_asked_shows_until_the_session_answers() {
    let mut mirror = Mirror::default();
    mirror.asked(1, Some((SPREAD, false)));
    assert_eq!(mirror.active(), Some(SPREAD));
    assert_eq!((mirror.region(), mirror.area()), (None, Some(false)));
    mirror.apply(1, Some(reading(SPREAD, Region::Point([0.5, 0.5]), 1)));
    mirror.sent(2, Region::Point([0.2, 0.3]));
    assert_eq!(mirror.region(), Some(Region::Point([0.2, 0.3])));
    // A reading of the frame before the move leaves the move shown.
    mirror.apply(1, Some(reading(SPREAD, Region::Point([0.5, 0.5]), 1)));
    assert_eq!(mirror.region(), Some(Region::Point([0.2, 0.3])));
    mirror.apply(2, Some(reading(SPREAD, Region::Point([0.21, 0.3]), 2)));
    assert_eq!(mirror.region(), Some(Region::Point([0.21, 0.3])));

    // Another picker shows on at once, with no region until its reading.
    mirror.asked(3, Some((BRIGHTNESS, true)));
    assert_eq!((mirror.active(), mirror.region()), (Some(BRIGHTNESS), None));
    mirror.refused(3);
    assert_eq!(mirror.active(), Some(SPREAD));

    // A picker turned on that the session turns off again before its first reading,
    // as a change of its tool does, by command 5: the end answers the ask.
    mirror.asked(4, Some((BRIGHTNESS, true)));
    mirror.apply(5, None);
    assert_eq!((mirror.active(), mirror.region()), (None, None));
    mirror.apply(5, Some(reading(SPREAD, Region::Point([0.21, 0.3]), 5)));

    // Off shows at once; a reading from before it changes nothing, and the end
    // confirms it.
    mirror.asked(6, None);
    assert_eq!(mirror.active(), None);
    mirror.apply(3, Some(reading(SPREAD, Region::Point([0.21, 0.3]), 3)));
    assert_eq!(mirror.active(), None);
    mirror.apply(6, None);
    assert_eq!((mirror.active(), mirror.region()), (None, None));
}

/// Sample with its spread picker taking a point alone, as RGB levels' do.
struct PointSample;

impl ProcessingTool for PointSample {
    fn definition(&self) -> &'static ProcessingDefinition {
        use apertrust_tools::{Picker, ToolDefinition};
        let sample = Sample.definition();
        let pickers = (sample.pickers.iter())
            .map(|picker| match picker.id {
                "spread" => Picker {
                    kind: PickerKind::Point,
                    ..*picker
                },
                _ => *picker,
            })
            .collect::<Vec<_>>();
        Box::leak(Box::new(ProcessingDefinition {
            tool: ToolDefinition {
                before: sample.tool.before,
                ..ToolDefinition::processing("sample", &[])
            },
            version: sample.version,
            layers: sample.layers,
            auto_adjust: sample.auto_adjust,
            auto_adjust_excludes: sample.auto_adjust_excludes,
            switched: sample.switched,
            always_on: sample.always_on,
            reads_stage: false,
            copy_safe: true,
            in_styles: false,
            publishes: &[],
            adjust: &[],
            followed: &[],
            kept: &[],
            mapping: &[],
            follows_actions: &[],
            show_as: &[],
            readouts: &[],
            controls: sample.controls,
            preset_rows: sample.preset_rows,
            views: sample.views,
            pickers: Box::leak(pickers.into_boxed_slice()),
            facts: None,
        }))
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        Sample.owns()
    }

    fn bind(
        &self,
        _: &apertrust_tools::ToolValues,
        _: &apertrust_plugin::ImageContext,
        _: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        Vec::new()
    }
}

/// The viewer bar names the tool and the picker, its control's label on a quad, and
/// says how to use it by the kinds the picker takes (decision 105): an area picker's
/// words, a point picker's own sentence, and for one with both until 105.5 its switch,
/// Cmd on the Mac.
#[test]
fn the_viewer_bar_names_the_picker_and_says_how_to_use_it() {
    let words = Translator::new(Locale::EnGb);
    let settings = ToolSettings::default();
    let bar = |picker, area, mac| {
        bar_words(
            &words,
            TOOLS,
            &settings,
            None,
            picker,
            area,
            Hands::Pointer { mac },
        )
        .unwrap()
    };
    let area = "Click for a small area, or drag one. Drag a corner to resize. Right-click \
                resets the area. Esc ends.";
    assert_eq!(
        bar(BRIGHTNESS, true, false),
        (
            "tool-sample-title · tool-sample-control-brightness-full".to_owned(),
            area.to_owned()
        )
    );
    // An area picker is never a point, and says no modifier.
    assert_eq!(bar(BRIGHTNESS, false, true).1, area);
    let point: &[&dyn ProcessingTool] = &[&PointSample];
    assert_eq!(
        bar_words(&words, point, &settings, None, SPREAD, false, POINTER)
            .unwrap()
            .1,
        "tool-sample-picker-spread-what Esc ends."
    );
    assert_eq!(
        bar(SPREAD, false, false),
        (
            "tool-sample-title · tool-sample-picker-spread-label".to_owned(),
            "tool-sample-picker-spread-what Ctrl-click switches to an area. Esc ends.".to_owned()
        )
    );
    assert_eq!(
        bar(SPREAD, true, true).1,
        "Drag an area on the photo. Cmd-click switches to a point. Right-click resets the \
         area. Esc ends."
    );
    assert_eq!(
        bar_words(
            &words,
            TOOLS,
            &settings,
            None,
            PhotoModeRef::ColourPicker,
            true,
            POINTER
        ),
        None
    );
}

/// In Touch mode the viewer bar says a finger's words, each Standard message's `-touch`
/// (decisions 94 and 105): tap and long-press where Standard's say click and right-click,
/// Done where they say Esc, a point picker's own sentence its `-what-touch`, and no
/// modifier for a picker with both kinds; in British English, Ukrainian and Polish.
#[test]
fn in_touch_mode_the_viewer_bar_says_a_finger_s_words() {
    let settings = ToolSettings::default();
    let bar = |locale, tools: &[&dyn ProcessingTool], picker, area| {
        let words = Translator::new(locale);
        let said = bar_words(&words, tools, &settings, None, picker, area, Hands::Finger);
        said.unwrap().1
    };
    assert_eq!(
        bar(Locale::EnGb, TOOLS, BRIGHTNESS, true),
        "Tap for a small area, or drag one. Drag a corner to resize. Long-press resets the \
         area. Done ends."
    );
    assert_eq!(
        bar(Locale::Uk, TOOLS, BRIGHTNESS, true),
        "Торкніться, щоб узяти малу область, або перетягніть її. Перетягніть кут, щоб змінити \
         розмір. Довге натискання скидає область. Готово завершує."
    );
    assert_eq!(
        bar(Locale::Pl, TOOLS, BRIGHTNESS, true),
        "Dotknij, aby wybrać mały obszar, lub przeciągnij go. Przeciągnij róg, aby zmienić \
         rozmiar. Długie naciśnięcie resetuje obszar. Gotowe kończy."
    );
    let point: &[&dyn ProcessingTool] = &[&PointSample];
    assert_eq!(
        bar(Locale::EnGb, point, SPREAD, false),
        "tool-sample-picker-spread-what-touch Done ends."
    );
    assert_eq!(
        bar(Locale::EnGb, TOOLS, SPREAD, false),
        "tool-sample-picker-spread-what-touch Done ends."
    );
    assert_eq!(
        bar(Locale::EnGb, TOOLS, SPREAD, true),
        "Drag an area on the photo. Long-press resets the area. Done ends."
    );
}

/// Exposure's picker says over the photo what a pick will do, by Picker target as the
/// app keeps it (decision 88): middle grey by default; with Lightness chosen, the
/// lightness in the language's numbers, its decimal only where it has one.
#[test]
fn the_viewer_bar_says_what_exposure_s_pick_will_do_by_its_target() {
    use apertrust_tools::processing::exposure::Exposure;
    let tools: &[&dyn ProcessingTool] = &[&Exposure];
    let exposure = PhotoModeRef::Tool {
        tool: "exposure",
        mode: "exposure",
    };
    let mut settings = ToolSettings::default();
    let bar = |settings: &ToolSettings, locale| {
        let words = Translator::new(locale);
        bar_words(&words, tools, settings, None, exposure, true, POINTER)
            .unwrap()
            .0
    };
    assert_eq!(
        bar(&settings, Locale::EnGb),
        "Exposure · Make an area middle grey"
    );
    assert_eq!(
        bar(&settings, Locale::EnUs),
        "Exposure · Make an area middle gray"
    );
    settings.set("exposure", "picker_target", ControlValue::Choice(1));
    settings.set("exposure", "lightness", ControlValue::Number(92.0));
    assert_eq!(
        bar(&settings, Locale::EnGb),
        "Exposure · Make an area L 92 %"
    );
    settings.set("exposure", "lightness", ControlValue::Number(62.5));
    assert_eq!(
        bar(&settings, Locale::EnGb),
        "Exposure · Make an area L 62.5 %"
    );
    assert_eq!(
        bar(&settings, Locale::Uk),
        "Експозиція · Зробити ділянку L 62,5 %"
    );
    // Toward a reference, the photo it was measured on by its name; the reference's
    // own picker says what it keeps.
    settings.set("exposure", "picker_target", ControlValue::Choice(2));
    settings.set(
        "exposure",
        "reference_lightness",
        ControlValue::Number(62.0),
    );
    let photo = "/photos/2026/IMG_2041.CR3".to_owned();
    settings.set_text("exposure", "reference_photo", photo);
    assert_eq!(
        bar(&settings, Locale::EnGb),
        "Exposure · Match an area to IMG_2041 (L 62 %)"
    );
    // The photo it was measured on, once open: this photo, in each language.
    let open = std::path::Path::new("/photos/2026/IMG_2041.CR3");
    let words = Translator::new(Locale::EnGb);
    let here = |locale| {
        let words = Translator::new(locale);
        bar_words(
            &words,
            tools,
            &settings,
            Some(open),
            exposure,
            true,
            POINTER,
        )
        .unwrap()
        .0
    };
    assert_eq!(
        here(Locale::EnGb),
        "Exposure · Match an area to this photo (L 62 %)"
    );
    assert_eq!(
        here(Locale::Uk),
        "Експозиція · Зіставити ділянку з цим знімком (L 62 %)"
    );
    assert_eq!(
        here(Locale::Pl),
        "Ekspozycja · Dopasuj obszar do tego zdjęcia (L 62 %)"
    );
    let elsewhere = std::path::Path::new("/photos/2026/IMG_9999.CR3");
    let (name, _) = bar_words(
        &words,
        tools,
        &settings,
        Some(elsewhere),
        exposure,
        true,
        POINTER,
    )
    .unwrap();
    assert_eq!(name, "Exposure · Match an area to IMG_2041 (L 62 %)");
    let reference = PhotoModeRef::Tool {
        tool: "exposure",
        mode: "reference",
    };
    let (name, _) = bar_words(&words, tools, &settings, None, reference, true, POINTER).unwrap();
    assert_eq!(
        name,
        "Exposure · Drag over the area to keep as the reference"
    );
    // A reference whose photo is not known, as `--conf` gives one: its L alone.
    settings.clear("exposure", "reference_photo");
    assert_eq!(
        bar(&settings, Locale::EnGb),
        "Exposure · Match an area to L 62 %"
    );
}

/// A reference's photo is asked after off the caller's thread: one there is not gone,
/// one missing is; the references are asked after once a photo opens. Each answer asks
/// for a frame.
#[test]
fn a_reference_s_photo_is_found_gone_off_the_interface_s_thread() {
    let here = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let missing = format!("{here}.not-there");
    let mut photos = ReferencePhotos::new();
    assert!(!photos.photo_opened(None));
    assert!(photos.photo_opened(Some(3)));
    assert!(!photos.photo_opened(Some(3)));
    // Each answer asks for a frame, so it is drawn without waiting for input.
    let ctx = egui::Context::default();
    let repaints = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = repaints.clone();
    ctx.set_request_repaint_callback(move |_| {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    photos.check(here.clone(), &ctx);
    photos.check(missing.clone(), &ctx);
    let started = Instant::now();
    while !photos.gone(&missing) && started.elapsed() < Duration::from_secs(5) {
        photos.take();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(photos.gone(&missing));
    assert!(!photos.gone(&here));
    let started = Instant::now();
    // egui asks once for requests made before the frame they ask for.
    while repaints.load(std::sync::atomic::Ordering::SeqCst) == 0
        && started.elapsed() < Duration::from_secs(5)
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(repaints.load(std::sync::atomic::Ordering::SeqCst) >= 1);
}

/// The live region reads Exposure's pick out as its warnings first, the clipped one, then
/// the short one, then the control the pick changed; with no warning, the change alone
/// (decision 88).
#[test]
fn the_live_region_says_the_pick_warnings_then_what_changed() {
    use apertrust_engine::session::ToolReading;
    use apertrust_tools::pick::{Short, Stats};
    use apertrust_tools::processing::exposure::Exposure;
    let stats = Stats {
        mean: [0.15; 4],
        min: [0.15; 4],
        max: [0.15; 4],
    };
    let shown = Shown {
        warnings: PickWarnings {
            clipped: true,
            short: Some(Short {
                exposure: 18.0,
                reached: 12.0,
                target: 50.0,
                black: false,
            }),
            declined: None,
        },
        ..Shown::default()
    };
    let mut reading = PickerReading {
        through: 3,
        mode: PhotoModeRef::Tool {
            tool: "exposure",
            mode: "exposure",
        },
        region: Region::Area([0.2, 0.2, 0.4, 0.4]),
        tool: Some(ToolReading {
            input: Some(stats),
            output: None,
            picked: Some(shown),
        }),
        frame: None,
    };
    // Exposure moved from 0 to +1.25 EV.
    let mut now = values();
    let mut state = now.tools[0].clone();
    state.tool = Exposure.definition().tool.id;
    state.controls.truncate(1);
    state.controls[0].control = "exposure";
    state.controls[0].value = ControlValue::Number(1.25);
    now.tools = vec![state];
    let before = [("exposure", ControlValue::Number(0.0))];
    let words = Translator::new(Locale::EnGb);
    let tools: &[&dyn ProcessingTool] = &[&Exposure];
    assert_eq!(
        super::said(&reading, &before, &now, tools, &words),
        "The area has clipped pixels. Exposure at +18 EV: the area is L 12 %, not 50 %. \
         Exposure +1.250 EV"
    );
    let picked = reading.tool.as_mut().unwrap().picked.as_mut().unwrap();
    picked.warnings = PickWarnings::default();
    assert_eq!(
        super::said(&reading, &before, &now, tools, &words),
        "Exposure +1.250 EV"
    );
}

/// The Colour picker at `region` over the photo area `PHOTO`, the photo shown at
/// `zoom` times what fits it about its centre, as the Viewer shows a zoomed photo: the
/// whole photo's rectangle that much larger. The state keeps every command sent, the
/// last frame's pan and the last box a key asked the view to show.
fn zoomed(zoom: f32, region: Region) -> Harness<'static, (Region, PhotoPicked)> {
    harness()
        .with_size(vec2(760.0, 400.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, (region, picked): &mut (Region, PhotoPicked)| {
                let photo = Rect::from_center_size(PHOTO.center(), PHOTO.size() * zoom);
                let on = OnPhoto {
                    picker: PhotoModeRef::ColourPicker,
                    kind: PickerKind::PointArea,
                    area: PHOTO,
                    photo,
                    fitted: PHOTO.size(),
                    pixels: PIXELS.map(|side| (side as f32 * zoom) as u32),
                    region: *region,
                    switched: *region,
                    colour: Color32::RED,
                    name: "",
                    label: LABEL,
                    badge: Icon::PickExposure,
                    panning: false,
                };
                let now = on_photo(ui, &on);
                picked.commands.extend(now.commands);
                picked.pan = now.pan;
                picked.reveal = now.reveal.or(picked.reveal);
            },
            (region, PhotoPicked::default()),
        )
}

/// The Colour picker's area at `area` over [`zoomed`]'s photo at 400%, its node with the
/// focus, after Shift+→ moved it ten frame pixels right: where the view must move to
/// show it.
fn shifted_right(area: [f32; 4]) -> Option<Rect> {
    let mut harness = zoomed(4.0, Region::Area(area));
    focus_photo(&harness.ctx);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    harness.run();
    harness.state().1.reveal
}

/// Whether A is held, the commands sent and the picker's region.
type Pointing = (bool, Vec<PhotoModeCommand>, Region);

/// The crosshair over the photo while a picker is on, from either door, the move
/// pointer over an area's corner; while A is held the pan has the pointer: a drag under
/// way ends where it was, as its release would, no crosshair shows and a press sends
/// nothing (`docs/cursors.md`, On the photo).
#[test]
fn the_crosshair_shows_and_a_held_gives_the_pointer_to_the_pan() {
    let mut harness = harness()
        .with_size(vec2(760.0, 400.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (panning, sent, region): &mut Pointing| {
                let on = OnPhoto {
                    picker: PhotoModeRef::ColourPicker,
                    kind: PickerKind::PointArea,
                    area: PHOTO,
                    photo: PHOTO,
                    fitted: PHOTO.size(),
                    pixels: PIXELS,
                    region: *region,
                    switched: DEFAULT_AREA,
                    colour: Color32::RED,
                    name: "",
                    label: "",
                    badge: Icon::Pick,
                    panning: *panning,
                };
                sent.extend(on_photo(ui, &on).commands);
            },
            (false, Vec::new(), Region::Point([0.5, 0.5])),
        );
    let pointer = |harness: &Harness<'_, Pointing>| harness.output().platform_output.cursor_icon;
    let at = PHOTO.center();
    harness.hover_at(at);
    harness.run();
    assert_eq!(pointer(&harness), CursorIcon::Crosshair);
    harness.drag_at(at);
    harness.run();
    harness.hover_at(at + vec2(40.0, 0.0));
    harness.run();
    harness.state_mut().1.clear();
    // A goes down mid-drag: the point's move ends, done, where it was.
    harness.state_mut().0 = true;
    harness.run();
    let ended = std::mem::take(&mut harness.state_mut().1);
    assert!(
        matches!(ended[..], [PhotoModeCommand::Point { done: true, .. }]),
        "{ended:?}"
    );
    harness.drop_at(at + vec2(40.0, 0.0));
    harness.run();
    assert_ne!(pointer(&harness), CursorIcon::Crosshair);
    harness.drag_at(at);
    harness.run();
    harness.hover_at(at + vec2(-40.0, 20.0));
    harness.run();
    harness.drop_at(at + vec2(-40.0, 20.0));
    harness.run();
    assert_eq!(harness.state().1, []);
    // An area: the corner's diagonal resize pointer over a corner a press would take.
    harness.state_mut().0 = false;
    harness.state_mut().2 = Region::Area([0.25, 0.25, 0.75, 0.75]);
    let corner = PHOTO.min + PHOTO.size() * 0.25 + vec2(2.0, 2.0);
    harness.hover_at(corner);
    harness.run();
    assert_eq!(pointer(&harness), CursorIcon::ResizeNorthWest);
    harness.hover_at(at);
    harness.run();
    assert_eq!(pointer(&harness), CursorIcon::Crosshair);
}

#[test]
fn a_picker_area_moved_past_the_edge_pulls_the_view() {
    // At 400% about the centre the area shows 0.375 to 0.625 of the photo each way, a
    // frame pixel 1/1600 of its width. Well inside, a key moves no view.
    assert_eq!(shifted_right([0.45, 0.45, 0.55, 0.55]), None);
    // To 6 points from the edge: the box with the mark's reach round it, to bring in.
    let reveal = shifted_right([0.55, 0.45, 0.615, 0.55]).expect("a box to show");
    let moved = Rect::from_min_max(pos2(0.55625, 0.45), pos2(0.62125, 0.55));
    assert!(reveal.contains_rect(moved), "{reveal:?}");
    assert!(reveal.right() > 0.625, "{reveal:?}");
    // Its reach, the same each way.
    let reach = moved.left() - reveal.left();
    assert!(
        (reveal.right() - moved.right() - reach).abs() < 1e-5,
        "{reveal:?}"
    );
}

/// The label [`zoomed`]'s picker carries.
const LABEL: &str = "Exposure";

/// Where the label `text` was drawn on the photo in the last frame.
fn label_at<S>(harness: &Harness<'_, S>, text: &str) -> Option<Rect> {
    let shapes = &harness.output().shapes;
    shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(shape) if shape.galley.text() == text => {
            Some(shape.visual_bounding_rect())
        }
        _ => None,
    })
}

/// Where the pointer's badge was drawn in the last frame: the image on the photo.
fn badge_at<S>(harness: &Harness<'_, S>) -> Option<Rect> {
    let shapes = &harness.output().shapes;
    shapes
        .iter()
        .rev()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh)
                if clipped.clip_rect == PHOTO && mesh.texture_id != egui::TextureId::default() =>
            {
                Some(mesh.calc_bounds())
            }
            _ => None,
        })
}

/// Sample's first rows, its preset row and its brightness quad, its preset row's Camera
/// option turning on its spread picker: one picker on a quad and one on a preset row.
fn quad_and_preset_row() -> &'static ProcessingDefinition {
    use apertrust_tools::{PresetRow, ToolDefinition};
    let sample = Sample.definition();
    let preset_rows = Box::leak(Box::new([PresetRow {
        id: "look",
        options: &["untouched", "grainy", "camera"],
        controls: &["brightness", "grain", "size"],
        pickers: &[("camera", "spread")],
        follows: false,
        typed: &[],
        custom: false,
        listed: false,
        layout: apertrust_tools::PresetLayout::PLAIN,
    }]));
    let pickers = (sample.pickers.iter())
        .filter(|picker| ["brightness", "spread"].contains(&picker.id))
        .copied()
        .collect::<Vec<_>>();
    Box::leak(Box::new(ProcessingDefinition {
        tool: ToolDefinition {
            before: sample.tool.before,
            ..ToolDefinition::processing("sample", &[])
        },
        version: sample.version,
        layers: sample.layers,
        auto_adjust: sample.auto_adjust,
        auto_adjust_excludes: sample.auto_adjust_excludes,
        switched: sample.switched,
        always_on: sample.always_on,
        reads_stage: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        adjust: &[],
        followed: &[],
        kept: &[],
        mapping: &[],
        follows_actions: &[],
        show_as: &[],
        readouts: &[],
        controls: sample.controls,
        preset_rows,
        views: &[],
        pickers: Box::leak(pickers.into_boxed_slice()),
        facts: None,
    }))
}

/// The label names the picker's tool, and the picker where the tool has more than one
/// a person can turn on; the badge is the picker's cursor's icon, else the pipette.
#[test]
fn the_label_names_the_tool_and_the_badge_shows_the_picker_s_icon() {
    use apertrust_tools::processing::exposure::Exposure;
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let words = Translator::new(Locale::EnGb);
    assert_eq!(
        label(&words, Sample.definition(), "spread"),
        "tool-sample-title · tool-sample-picker-spread-label"
    );
    assert_eq!(
        label(&words, WhiteBalance.definition(), "spot"),
        "White Balance"
    );
    assert_eq!(
        label(&words, Exposure.definition(), "reference"),
        "Exposure · Reference"
    );
    // A picker a preset row's option turns on counts as one a person can turn on.
    let both = quad_and_preset_row();
    assert_eq!(
        label(&words, both, "spread"),
        "tool-sample-title · tool-sample-picker-spread-label"
    );
    // A picker's name that repeats its tool's is said once, in every language.
    assert_eq!(label(&words, Exposure.definition(), "exposure"), "Exposure");
    let words = Translator::new(Locale::Uk);
    let title = words.text(&messages::title("exposure"));
    assert_eq!(label(&words, Exposure.definition(), "exposure"), title);
    assert_eq!(
        badge(WhiteBalance.definition(), "spot"),
        Icon::PickWhiteBalance
    );
    assert_eq!(badge(Exposure.definition(), "exposure"), Icon::PickExposure);
    assert_eq!(badge(Sample.definition(), "spread"), Icon::Pick);
}

/// The label shows while the picker is on, whatever turned it on, and goes with it;
/// the badge sits below and right of the pointer over the photo, flips near its right
/// and bottom edges, and hides while an area is dragged, the label following the area.
#[test]
fn the_label_and_the_badge_show_while_the_picker_is_on() {
    let mut harness = scene();
    let text = "tool-sample-title · tool-sample-control-brightness-full";
    harness.hover_at(at(0.5, 0.5));
    harness.run();
    assert_eq!(label_at(&harness, text), None);
    assert_eq!(badge_at(&harness), None);

    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    answer(&mut harness, Region::Area([0.2, 0.3, 0.5, 0.6]));
    // Above the area's top-left handle.
    let drawn = label_at(&harness, text).expect("the label");
    assert!(drawn.bottom() <= at(0.2, 0.3).y - 5.0, "{drawn:?}");
    harness.hover_at(at(0.5, 0.5));
    harness.run();
    let badge = badge_at(&harness).expect("the badge");
    assert!(
        (badge.min - (at(0.5, 0.5) + vec2(12.0, 12.0))).length() < 1.0,
        "{badge:?}"
    );
    // Near the right and bottom edges, on the pointer's other side.
    harness.hover_at(at(0.99, 0.99));
    harness.run();
    let badge = badge_at(&harness).expect("the badge");
    assert!(badge.max.x < at(0.99, 0.99).x && badge.max.y < at(0.99, 0.99).y);

    // Dragging a new area: no badge, the label following the area at once.
    harness.hover_at(at(0.7, 0.6));
    harness.run();
    harness.drag_at(at(0.7, 0.6));
    harness.run();
    harness.hover_at(at(0.9, 0.8));
    harness.run();
    assert_eq!(badge_at(&harness), None);
    let drawn = label_at(&harness, text).expect("the label");
    // Sample's long words cross the photo's right edge left-aligned: right-aligned
    // to the right-hand handles.
    let handles = at(0.9, 0.8).x + 5.0;
    assert!((drawn.right() - handles).abs() < 2.0, "{drawn:?}");
    harness.drop_at(at(0.9, 0.8));
    harness.run();
    // kittest's drop takes the pointer away; back over the photo, the badge is back.
    harness.hover_at(at(0.5, 0.5));
    harness.run();
    assert!(badge_at(&harness).is_some());

    harness.get_by_role_and_label(Role::Button, QUAD).click();
    harness.run();
    assert_eq!(label_at(&harness, text), None);
    assert_eq!(badge_at(&harness), None);
}

#[test]
fn the_label_is_not_drawn_while_the_area_is_out_of_view() {
    let mut harness = zoomed(4.0, Region::Area([0.1, 0.1, 0.2, 0.2]));
    harness.run();
    assert_eq!(label_at(&harness, LABEL), None);
    let mut harness = zoomed(4.0, Region::Area([0.45, 0.45, 0.55, 0.55]));
    harness.run();
    assert!(label_at(&harness, LABEL).is_some());
}

/// Where the sampled colour's dot, the point's centre, was drawn in the last frame.
fn dot(harness: &Harness<'_, (Region, PhotoPicked)>) -> Option<Pos2> {
    let shapes = &harness.output().shapes;
    shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Circle(circle) if circle.fill == Color32::RED => Some(circle.center),
        _ => None,
    })
}

#[test]
fn the_marks_stay_on_their_photo_point_at_every_zoom() {
    let point = [0.45, 0.55];
    for zoom in [1.0, 4.0] {
        let mut harness = zoomed(zoom, Region::Point(point));
        harness.run();
        let photo = Rect::from_center_size(PHOTO.center(), PHOTO.size() * zoom);
        let expected = photo.min + vec2(point[0], point[1]) * photo.size();
        let drawn = dot(&harness).expect("the point's dot");
        // On the pixel the point falls in, its centre.
        assert!(
            (drawn - expected).abs().max_elem() <= 0.5,
            "{zoom}: {drawn:?}"
        );
    }
}

#[test]
fn the_marks_are_clipped_to_the_photo_area() {
    // An area larger than the part of the photo shown at 400%.
    let mut harness = zoomed(4.0, Region::Area([0.1, 0.1, 0.9, 0.9]));
    harness.run();
    let shapes = &harness.output().shapes;
    assert!(!shapes.is_empty());
    // Every mark's, the panel's ground under them aside.
    let marks = shapes.iter().filter(|clipped| match &clipped.shape {
        egui::Shape::Rect(rect) => rect.fill == Color32::TRANSPARENT,
        _ => true,
    });
    for clipped in marks {
        let clip = clipped.clip_rect;
        assert!(PHOTO.contains_rect(clip), "{clip:?}");
    }
}

/// The area a click at `press` on the area picker makes over the photo at `photo`, the
/// photo area [`PHOTO`] and the photo at Fit as large.
fn clicked_over(photo: Rect, press: Pos2) -> [f32; 4] {
    let zoom = photo.width() / PHOTO.width();
    let mut harness = harness()
        .with_size(vec2(760.0, 400.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, sent: &mut Vec<PhotoModeCommand>| {
                let on = OnPhoto {
                    picker: BRIGHTNESS,
                    kind: PickerKind::Area,
                    area: PHOTO,
                    photo,
                    fitted: PHOTO.size(),
                    pixels: PIXELS.map(|side| (side as f32 * zoom) as u32),
                    region: DEFAULT_AREA,
                    switched: DEFAULT_AREA,
                    colour: Color32::RED,
                    name: "",
                    label: "",
                    badge: Icon::Pick,
                    panning: false,
                };
                sent.extend(on_photo(ui, &on).commands);
            },
            Vec::new(),
        );
    harness.run();
    drag(&mut harness, press, press);
    match harness.state()[..] {
        [
            PhotoModeCommand::Area {
                from: [left, top],
                to: [right, bottom],
                done: false,
                ..
            },
            _,
        ] => [left, top, right, bottom],
        ref sent => panic!("{sent:?}"),
    }
}

/// A click's area keeps its size on screen at every zoom (decision 105): at Fit
/// [`Region::pressed`]'s, zoomed in as many points wide and as tall on screen, so a
/// smaller share of the photo, and clamped to the photo at its edge.
#[test]
fn a_click_s_area_keeps_its_size_on_screen_at_every_zoom() {
    let press = PHOTO.center() + vec2(10.0, -20.0);
    let at = photo_at(press);
    assert_eq!(
        clicked_over(PHOTO, press),
        Region::pressed(at, 400.0 / 300.0)
    );
    let points = |photo: Rect, [left, top, right, bottom]: [f32; 4]| {
        vec2(
            (right - left) * photo.width(),
            (bottom - top) * photo.height(),
        )
    };
    let fit = points(PHOTO, clicked_over(PHOTO, press));
    assert!((fit.x - 2.0 * 0.02 * PHOTO.width()).abs() < 0.01, "{fit:?}");
    assert!((fit.y - fit.x).abs() < 0.01, "{fit:?}");
    for zoom in [2.0, 8.0] {
        let photo = Rect::from_center_size(PHOTO.center(), PHOTO.size() * zoom);
        let area = clicked_over(photo, press);
        let zoomed = points(photo, area);
        assert!((zoomed - fit).abs().max_elem() < 0.01, "{zoom}: {zoomed:?}");
        assert!(
            ((area[2] - area[0]) * zoom - 2.0 * 0.02).abs() < 1e-5,
            "{zoom}: {area:?}"
        );
    }
    // At 800% with the photo's top-left corner in view, near it: clamped to the photo.
    let photo = Rect::from_min_size(PHOTO.min, PHOTO.size() * 8.0);
    let [left, top, right, bottom] = clicked_over(photo, PHOTO.min + vec2(2.0, 3.0));
    assert_eq!([left, top], [0.0, 0.0]);
    let shown = points(photo, [left, top, right, bottom]);
    assert!((shown.x - (2.0 + 8.0)).abs() < 0.01, "{shown:?}");
    assert!((shown.y - (3.0 + 8.0)).abs() < 0.01, "{shown:?}");
}

#[test]
fn a_picker_drag_past_the_edge_moves_the_view() {
    let mut harness = zoomed(4.0, Region::Point([0.5, 0.5]));
    harness.run();
    harness.hover_at(PHOTO.center());
    harness.drag_at(PHOTO.center());
    harness.run();
    assert_eq!(harness.state().1.pan, None);
    // 30 points past the area's right edge and 10 above its top: the view moves that
    // far each frame, and the point stays at the area's corner.
    let past = pos2(PHOTO.right() + 30.0, PHOTO.top() - 10.0);
    harness.hover_at(past);
    harness.run();
    let picked = &harness.state().1;
    assert_eq!(picked.pan, Some(vec2(30.0, -10.0)));
    let photo = Rect::from_center_size(PHOTO.center(), PHOTO.size() * 4.0);
    let corner = (PHOTO.right_top() - photo.min) / photo.size();
    let last = picked.commands.last();
    let followed = PhotoModeCommand::Point {
        at: [corner.x, corner.y],
        done: false,
        keys: PickKeys::default(),
    };
    assert_eq!(last, Some(&followed));
    // Held there, it keeps moving, the point following the view under the still
    // pointer each frame; let go, it stops.
    let sent = harness.state().1.commands.len();
    harness.run();
    assert_eq!(harness.state().1.pan, Some(vec2(30.0, -10.0)));
    assert!(harness.state().1.commands.len() > sent);
    harness.drop_at(past);
    harness.run();
    assert_eq!(harness.state().1.pan, None);
    // A drag inside the area moves no view.
    let mut harness = zoomed(4.0, Region::Point([0.5, 0.5]));
    harness.hover_at(PHOTO.center());
    harness.drag_at(PHOTO.center());
    harness.run();
    harness.hover_at(PHOTO.center() + vec2(40.0, 20.0));
    harness.run();
    assert_eq!(harness.state().1.pan, None);
}

/// A pick that gives a setting back hands it to the app once: the readings after it
/// carry the same pick.
#[test]
fn a_setting_a_pick_gives_back_is_handed_to_the_app_once() {
    let mut picked = Picked::default();
    let reading = exposure_reading();
    assert_eq!(
        picked.apply(Some(&reading)),
        Some(("exposure", vec![("lightness", ControlValue::Number(61.0))]))
    );
    assert_eq!(picked.apply(Some(&reading)), None);
}

/// Exposure's reading with the warnings of a pick that fell short of its target at L
/// `reached`, measured by the commands up to number `through`.
fn warned(through: u64, reached: f32) -> apertrust_engine::session::PickerReading {
    use apertrust_tools::pick::{PickWarnings, Short};
    let mut reading = exposure_reading();
    reading.through = through;
    let shown = reading.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.warnings = PickWarnings {
        clipped: true,
        short: Some(Short {
            exposure: 18.0,
            reached,
            target: 50.0,
            black: false,
        }),
        declined: None,
    };
    reading
}

/// The L Exposure's last pick fell short at, which `warned` sets, while its warnings show.
fn reached(picked: &Picked) -> Option<f32> {
    picked
        .warnings("exposure")?
        .short
        .map(|short| short.reached)
}

/// A pick measured before a Clear Reference, still on its way, hands no reference back
/// over the clear, so the cleared reference is not restored; one measured after it
/// does (decision 88).
#[test]
fn a_pick_measured_before_a_clear_hands_no_setting_back() {
    let mut picked = Picked::default();
    picked.settings_cleared("exposure", 5);
    let before = warned(4, 12.0);
    assert_eq!(picked.apply(Some(&before)), None);
    // Its warnings still show, as the clear takes none away, and stay as the picker turns
    // off.
    assert_eq!(reached(&picked), Some(12.0));
    picked.apply(None);
    assert_eq!(reached(&picked), Some(12.0));
    let mut after = exposure_reading();
    after.through = 5;
    let shown = after.tool.as_mut().unwrap().picked.as_mut().unwrap();
    shown.settings = vec![("lightness", ControlValue::Number(70.0))];
    assert_eq!(
        picked.apply(Some(&after)),
        Some(("exposure", vec![("lightness", ControlValue::Number(70.0))]))
    );
    // The same values measured after the clear, as another area may give: the refused
    // pick was not taken as seen, so they are handed back.
    let mut picked = Picked::default();
    picked.settings_cleared("exposure", 5);
    assert_eq!(picked.apply(Some(&before)), None);
    let same = apertrust_engine::session::PickerReading {
        through: 5,
        ..exposure_reading()
    };
    assert_eq!(
        picked.apply(Some(&same)),
        Some(("exposure", vec![("lightness", ControlValue::Number(61.0))]))
    );
}

/// A pick of another area is a new pick even where it shows what the one before showed, a
/// clipping warning alone: after Compress History took the warning away, it shows again,
/// while a pick measured before the Compress, of any area, shows none and hands no setting
/// back.
#[test]
fn a_pick_of_another_area_shows_its_warning_again_after_compress_history() {
    use apertrust_engine::session::Command;
    use apertrust_tools::pick::PickWarnings;
    // Exposure's reading of `area`, measured through `through`, with a clipping warning
    // alone and the settings it measured, its statistics those of `measured`'s area.
    let read = |through: u64, area: [f32; 4], measured: [f32; 4]| {
        let mut reading = exposure_reading();
        reading.through = through;
        reading.region = Region::Area(area);
        let part = reading.tool.as_mut().unwrap();
        let stats = part.input.as_mut().unwrap();
        stats.mean = measured;
        let shown = part.picked.as_mut().unwrap();
        shown.warnings = PickWarnings {
            clipped: true,
            short: None,
            declined: None,
        };
        reading
    };
    let clipped = |through: u64, area: [f32; 4]| read(through, area, area);
    let clipping = |picked: &Picked| picked.warnings("exposure").is_some_and(|w| w.clipped);
    let mut picked = Picked::default();
    picked.apply(Some(&clipped(3, [0.1, 0.1, 0.4, 0.4])));
    assert!(clipping(&picked));
    picked.settings_cleared("exposure", 5);
    picked.sent(5, Picked::clears(&Command::Compress { up_to: None }));
    assert!(!clipping(&picked));
    // The same pick, carried by the reading after it, brings nothing back.
    assert_eq!(picked.apply(Some(&clipped(6, [0.1, 0.1, 0.4, 0.4]))), None);
    assert!(!clipping(&picked));
    // A reading of a moved area that still carries the last pick, until its own arrives,
    // brings nothing back either.
    let carried = read(6, [0.5, 0.5, 0.9, 0.9], [0.1, 0.1, 0.4, 0.4]);
    assert_eq!(picked.apply(Some(&carried)), None);
    assert!(!clipping(&picked));
    // A pick of another area, measured before the Compress, still on its way: no warning,
    // no setting.
    assert_eq!(picked.apply(Some(&clipped(4, [0.5, 0.5, 0.9, 0.9]))), None);
    assert!(!clipping(&picked));
    // One measured after it: its warning shows again, and its setting is handed back.
    assert_eq!(
        picked.apply(Some(&clipped(7, [0.2, 0.5, 0.6, 0.9]))),
        Some(("exposure", vec![("lightness", ControlValue::Number(61.0))]))
    );
    assert!(clipping(&picked));
}

/// The warnings go as darktable's `gui_update` zeroes what a pick showed (`exposure.c:707-710`):
/// at undo, redo, a move through history, the edit's reset, and Compress, Truncate and
/// Discard History, and at the tool's own reset, never another's, nor an edit of a
/// control.
#[test]
fn the_warnings_go_as_the_tool_s_values_change_from_outside_a_pick() {
    use apertrust_engine::session::{Command, StepId};
    let picked = || {
        let mut picked = Picked::default();
        picked.apply(Some(&warned(3, 12.0)));
        picked
    };
    let tool = |tool: &str| Command::ResetTool {
        tool: tool.to_owned(),
    };
    let set = Command::SetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    for (command, kept) in [
        (Command::Undo, false),
        (Command::Redo, false),
        (
            Command::GoTo {
                step: Some(StepId(1)),
            },
            false,
        ),
        (Command::Reset, false),
        (Command::Compress { up_to: None }, false),
        (Command::Truncate { after: None }, false),
        (Command::DiscardHistory, false),
        (tool("exposure"), false),
        (tool("dynamic_range"), true),
        (set, true),
    ] {
        let mut picked = picked();
        picked.sent(5, Picked::clears(&command));
        assert_eq!(reached(&picked).is_some(), kept, "{command:?}");
    }
}

/// The warnings an undo took away stay away: the readings after it carry the same pick
/// again, and a pick measured before the undo, still on its way as it was sent, shows
/// none; the next pick measured after it does.
#[test]
fn warnings_taken_away_are_not_brought_back_by_a_pick_from_before() {
    use apertrust_engine::session::Command;
    let mut picked = Picked::default();
    let first = warned(3, 12.0);
    picked.apply(Some(&first));
    picked.sent(5, Picked::clears(&Command::Undo));
    // The same pick, carried by every reading after it.
    let again = apertrust_engine::session::PickerReading {
        through: 6,
        ..first.clone()
    };
    picked.apply(Some(&again));
    assert!(reached(&picked).is_none());
    // Another pick, measured before the undo.
    picked.apply(Some(&warned(4, 30.0)));
    assert!(reached(&picked).is_none());
    // One measured after it.
    picked.apply(Some(&warned(7, 60.0)));
    assert_eq!(reached(&picked), Some(60.0));
    // A tool's reset takes only its own.
    picked.sent(
        8,
        Picked::clears(&Command::ResetTool {
            tool: "dynamic_range".to_owned(),
        }),
    );
    picked.apply(Some(&warned(7, 61.0)));
    assert_eq!(reached(&picked), Some(61.0));
    // A preset applied, inside its step, takes its own tool's away.
    let preset = crate::presets::apply("exposure", "Bright", Default::default());
    assert_eq!(Picked::clears(&preset), Some(Some("exposure".to_owned())));
    picked.sent(9, Picked::clears(&preset));
    assert!(reached(&picked).is_none());
    // A step changing two tools takes every tool's, not the first's alone.
    let reset = |tool: &str| Command::ResetTool {
        tool: tool.to_owned(),
    };
    let step = |commands| Command::Step {
        source: apertrust_engine::session::StepSource::You,
        note: None,
        commands,
    };
    let two = step(vec![
        reset("dynamic_range"),
        reset("exposure"),
        reset("dynamic_range"),
    ]);
    assert_eq!(Picked::clears(&two), Some(None));
    let one = step(vec![reset("dynamic_range"), reset("dynamic_range")]);
    assert_eq!(Picked::clears(&one), Some(Some("dynamic_range".to_owned())));
    assert_eq!(Picked::clears(&step(Vec::new())), None);
}

/// `Settings` completes a change on the edit, whose write Quit waits for, whatever picker
/// is on or none; a tool picker's completing commands do, the Colour picker's never.
#[test]
fn settings_and_a_tool_pick_complete_a_change_on_the_edit() {
    use crate::pickers::completes_edit;
    use apertrust_engine::session::PhotoModeCommand;
    let settings = PhotoModeCommand::Settings {
        tool: "exposure",
        settings: Vec::new(),
    };
    let exposure = PhotoModeRef::Tool {
        tool: "exposure",
        mode: "exposure",
    };
    for active in [None, Some(exposure), Some(PhotoModeRef::ColourPicker)] {
        assert!(completes_edit(&settings, active), "{active:?}");
    }
    assert!(completes_edit(&PhotoModeCommand::Reset, Some(exposure)));
    assert!(!completes_edit(
        &PhotoModeCommand::Reset,
        Some(PhotoModeRef::ColourPicker)
    ));
    assert!(!completes_edit(&PhotoModeCommand::Reset, None));
    assert!(!completes_edit(&PhotoModeCommand::Off, Some(exposure)));
}
