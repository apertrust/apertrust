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

use apertrust_engine::session::{
    PhotoModeCommand, PhotoModeKind, PhotoModeOn, PhotoModeRef, PickKeys,
};

use super::{Mirror, On, adjusts, kind};

const SPOT: PhotoModeRef = PhotoModeRef::Tool {
    tool: "white_balance",
    mode: "spot",
};
const FREEHAND_ROTATION: PhotoModeRef = PhotoModeRef::Tool {
    tool: "rotate_and_perspective",
    mode: "freehand_rotation",
};

fn told(mode: PhotoModeRef, kind: PhotoModeKind) -> Option<PhotoModeOn> {
    Some(PhotoModeOn {
        mode,
        kind,
        marks: Vec::new(),
        reading: None,
    })
}

fn on(command: PhotoModeRef) -> PhotoModeCommand {
    PhotoModeCommand::On {
        mode: command,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    }
}

/// A photo mode's kind is its tool's declaration's: Freehand rotation an Adjust photo mode, a
/// picker or anything the tools do not declare a picker.
#[test]
fn a_photo_mode_s_kind_is_its_declaration_s() {
    let tools = apertrust_tools::TOOLS;
    assert_eq!(kind(tools, FREEHAND_ROTATION), PhotoModeKind::Adjust);
    assert_eq!(kind(tools, SPOT), PhotoModeKind::Pick);
    assert_eq!(kind(tools, PhotoModeRef::ColourPicker), PhotoModeKind::Pick);
    assert!(adjusts(tools, FREEHAND_ROTATION));
    assert!(!adjusts(tools, SPOT));
}

/// What the app asked shows at once, until a fact through its command answers it, or it
/// is refused; the session's fact then shows, an older one dropped.
#[test]
fn what_the_app_asked_shows_until_the_session_answers() {
    let tools = apertrust_tools::TOOLS;
    let mut mirror = Mirror::default();
    assert_eq!(mirror.active(), None);
    mirror.sent(3, &on(FREEHAND_ROTATION), tools);
    let freehand_rotation = On {
        mode: FREEHAND_ROTATION,
        kind: PhotoModeKind::Adjust,
    };
    assert_eq!(
        (mirror.on(), mirror.through()),
        (Some(freehand_rotation), Some(3))
    );
    // A fact through an earlier command leaves what was asked showing.
    mirror.apply(2, None);
    assert_eq!(mirror.on(), Some(freehand_rotation));
    mirror.apply(3, told(FREEHAND_ROTATION, PhotoModeKind::Adjust));
    assert_eq!(
        (mirror.on(), mirror.through()),
        (Some(freehand_rotation), Some(3))
    );
    // `Off` refused: the fact shows again.
    mirror.sent(4, &PhotoModeCommand::Off, tools);
    assert_eq!(mirror.active(), None);
    mirror.refused(4);
    assert_eq!(mirror.active(), Some(FREEHAND_ROTATION));
    // A script's picker, then an older fact, dropped.
    mirror.apply(6, told(SPOT, PhotoModeKind::Pick));
    assert_eq!(mirror.active(), Some(SPOT));
    mirror.apply(5, None);
    assert_eq!((mirror.active(), mirror.through()), (Some(SPOT), Some(6)));
    // A picker's moves ask nothing of it.
    mirror.sent(7, &PhotoModeCommand::Reset, tools);
    assert_eq!(mirror.through(), Some(6));
}

/// Leaving the photo takes a picker on with it, asked or told, and leaves an Adjust
/// photo mode on (decision 124).
#[test]
fn leaving_the_photo_ends_a_picker_and_keeps_an_adjust_photo_mode() {
    let tools = apertrust_tools::TOOLS;
    let mut mirror = Mirror::default();
    mirror.apply(1, told(SPOT, PhotoModeKind::Pick));
    mirror.left_photo();
    assert_eq!(mirror.active(), None);
    mirror.sent(2, &on(SPOT), tools);
    mirror.left_photo();
    assert_eq!(mirror.active(), None);
    mirror.apply(3, told(FREEHAND_ROTATION, PhotoModeKind::Adjust));
    mirror.left_photo();
    assert_eq!(mirror.active(), Some(FREEHAND_ROTATION));
    mirror.sent(4, &on(FREEHAND_ROTATION), tools);
    mirror.left_photo();
    assert_eq!(mirror.active(), Some(FREEHAND_ROTATION));
}

/// The marks shown are the latest fact's, while it shows the photo mode the app shows on:
/// none once the app asks for another, or for none, until a fact answers; none with no
/// photo mode on.
#[test]
fn the_marks_shown_are_the_fact_s_for_the_photo_mode_shown() {
    use apertrust_engine::session::photo_modes::{Mark, Shape, Style};
    let tools = apertrust_tools::TOOLS;
    let crop = Mark {
        shape: Shape::Outline(vec![[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]]),
        style: Style::Crop,
        grabs: true,
        label: None,
        tones: None,
    };
    let mut mirror = Mirror::default();
    let with = Some(PhotoModeOn {
        mode: FREEHAND_ROTATION,
        kind: PhotoModeKind::Adjust,
        marks: vec![crop.clone()],
        reading: None,
    });
    mirror.apply(1, with.clone());
    assert_eq!(mirror.marks(), std::slice::from_ref(&crop));
    mirror.sent(2, &on(FREEHAND_ROTATION), tools);
    assert_eq!(
        mirror.marks(),
        std::slice::from_ref(&crop),
        "the same one asked again"
    );
    mirror.sent(3, &on(SPOT), tools);
    assert_eq!(mirror.marks(), []);
    mirror.refused(3);
    assert_eq!(mirror.marks(), [crop]);
    mirror.sent(4, &PhotoModeCommand::Off, tools);
    assert_eq!(mirror.marks(), []);
    mirror.apply(4, None);
    assert_eq!(mirror.marks(), []);
}

/// Freehand rotation's marks over a photo dark on the left and light on the right, in the theme
/// `which`: the crop area, the photo outside it dimmed, and a line being drawn across it.
fn photograph_the_marks(which: apertrust_ui::Builtin, name: &str) {
    use apertrust_engine::session::photo_modes::{Mark, Shape, Style};
    let [left, top, right, bottom] = [0.15, 0.12, 0.85, 0.88];
    let marks = vec![
        Mark {
            shape: Shape::Outline(vec![
                [left, top],
                [right, top],
                [right, bottom],
                [left, bottom],
            ]),
            style: Style::Crop,
            grabs: true,
            label: None,
            tones: None,
        },
        Mark {
            shape: Shape::Line([[0.1, 0.7], [0.75, 0.35]]),
            style: Style::Normal,
            grabs: false,
            label: None,
            tones: None,
        },
    ];
    photograph(which, name, marks, Photographed::default());
}

/// How [`photograph`] shows the marks: the handle a drag holds, the guides in the frame,
/// and the photo zoomed, twice the size of the part shown from its top left, so its centre
/// falls on the part's bottom right corner.
#[derive(Clone, Copy, Default)]
struct Photographed {
    held: Option<apertrust_ui::overlay::Grip>,
    guides: bool,
    zoomed: bool,
}

/// `marks` over a photo dark on the left and light on the right, in the theme `which`,
/// drawn by [`super::adjust::paint`], with the guides as the Viewer draws them inside the
/// frame where `how` asks for them.
fn photograph(
    which: apertrust_ui::Builtin,
    name: &str,
    marks: Vec<apertrust_engine::session::photo_modes::Mark>,
    how: Photographed,
) {
    use eframe::egui;
    let theme = apertrust_ui::Theme::builtin(which);
    let mut harness = apertrust_ui::testing::harness()
        .with_size(egui::vec2(240.0, 160.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, theme))
        .build_ui(move |ui| {
            let shown = ui.ctx().content_rect().shrink(10.0);
            let photo = if how.zoomed {
                egui::Rect::from_min_size(shown.min, shown.size() * 2.0)
            } else {
                shown
            };
            let painter = ui.painter().with_clip_rect(shown);
            let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            let (dark, light) = shown.split_left_right_at_fraction(0.5);
            painter.rect_filled(dark, 0.0, egui::Color32::from_gray(40));
            painter.rect_filled(light, 0.0, egui::Color32::from_gray(210));
            if how.guides
                && let Some(frame) = super::adjust::frame(&marks)
            {
                let frame = egui::Rect::from_two_pos(
                    apertrust_ui::overlay::to_screen(photo, frame.min),
                    apertrust_ui::overlay::to_screen(photo, frame.max),
                );
                let guide = apertrust_ui::guides::Guide::RulesOfThirds;
                apertrust_ui::guides::draw(&painter, frame, guide, Default::default());
            }
            let overlay = apertrust_ui::overlay::Overlay::new(&painter, photo, 0.1);
            let words = apertrust_ui::translator(ui.ctx());
            super::adjust::paint(&overlay, &marks, how.held, &words, shown);
        });
    harness.run();
    harness.snapshot(name);
}

#[test]
fn freehand_rotation_s_marks_in_the_dark_theme() {
    photograph_the_marks(apertrust_ui::Builtin::Dark, "freehand-rotation-marks-dark");
}

#[test]
fn freehand_rotation_s_marks_in_the_light_theme() {
    photograph_the_marks(
        apertrust_ui::Builtin::Light,
        "freehand-rotation-marks-light",
    );
}

/// Crop's frame at 3:2, 10 % in from each edge, as Crop's `marks` gives it: its handles,
/// its words on their plate and the photo outside it dimmed.
fn crop_frame() -> Vec<apertrust_engine::session::photo_modes::Mark> {
    use crate::testing::tool_panel::{crop, crop_photo};
    let set = [
        ("aspect_first_term", 3.0),
        ("aspect_second_term", 2.0),
        ("left", 10.0),
        ("right", 10.0),
        ("top", 10.0),
        ("bottom", 10.0),
    ];
    let values = crate::mirror::pending::values(&crop(&set));
    apertrust_tools::processing::crop::on_photo::marks(Some(&values), &crop_photo())
}

/// At rest, with its guides.
const AT_REST: Photographed = Photographed {
    held: None,
    guides: true,
    zoomed: false,
};

/// Dragged by its bottom right corner, the handle held.
const DRAGGED: Photographed = Photographed {
    held: Some(apertrust_ui::overlay::Grip::BottomRight),
    ..AT_REST
};

#[test]
fn crop_s_frame_at_rest_in_the_dark_theme() {
    photograph(
        apertrust_ui::Builtin::Dark,
        "crop-frame-dark",
        crop_frame(),
        AT_REST,
    );
}

#[test]
fn crop_s_frame_at_rest_in_the_light_theme() {
    photograph(
        apertrust_ui::Builtin::Light,
        "crop-frame-light",
        crop_frame(),
        AT_REST,
    );
}

#[test]
fn crop_s_frame_dragged_in_the_dark_theme() {
    let name = "crop-frame-held-dark";
    photograph(apertrust_ui::Builtin::Dark, name, crop_frame(), DRAGGED);
}

#[test]
fn crop_s_frame_dragged_in_the_light_theme() {
    let name = "crop-frame-held-light";
    photograph(apertrust_ui::Builtin::Light, name, crop_frame(), DRAGGED);
}

/// Zoomed in, the frame's centre at the part shown's corner: its words move inside it.
#[test]
fn crop_s_frame_zoomed_keeps_its_words_in_view() {
    let how = Photographed {
        zoomed: true,
        ..Photographed::default()
    };
    let name = "crop-frame-zoomed-dark";
    photograph(apertrust_ui::Builtin::Dark, name, crop_frame(), how);
}

/// The guides an Adjust photo mode draws in its frame go in the box round its first `Frame`
/// mark, and with none there is nowhere to draw them.
#[test]
fn the_guides_go_in_the_box_round_the_first_frame() {
    use apertrust_engine::session::photo_modes::{Mark, Shape, Style};
    use eframe::egui::{Rect, pos2};
    let mark = |style, corners: Vec<[f32; 2]>| Mark {
        shape: Shape::Outline(corners),
        style,
        grabs: true,
        label: None,
        tones: None,
    };
    let tilted = vec![[0.2, 0.1], [0.9, 0.2], [0.8, 0.9], [0.1, 0.8]];
    let marks = [
        mark(Style::Crop, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]),
        mark(Style::Frame, tilted),
        mark(Style::Frame, vec![[0.4, 0.4], [0.6, 0.6]]),
    ];
    assert_eq!(
        super::adjust::frame(&marks),
        Some(Rect::from_min_max(pos2(0.1, 0.1), pos2(0.9, 0.9)))
    );
    assert_eq!(super::adjust::frame(&marks[..1]), None);
}
