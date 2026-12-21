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

//! Accent colour on rockers (`accent_colour_on_rockers`; `docs/gui.md`, Rocker): a processing
//! tool's On rocker has its paddle in the accent where the setting is on, `text` where it is
//! off, as the setting changes and from the settings kept; History's rockers stay neutral.

use super::*;
use apertrust_ui::chosen_theme;
use dialog_host::Output;
use egui::{Color32, Rect, Shape};
use settings_dialog::Change;

const KEY: &str = "accent_colour_on_rockers";

/// The paddle's fill, two thirds of the rocker's width, inside the rocker slot named `name`
/// in the last frame, and the mark's colour on it.
fn paddle(harness: &Harness<'_, Bench>, name: &str) -> (Color32, Color32) {
    fn flat(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| flat(s, out)),
            other => out.push(other.clone()),
        }
    }
    let slot: Rect = harness.get_by_role_and_label(Role::Button, name).rect();
    let mut shapes = Vec::new();
    for clipped in &harness.output().shapes {
        flat(&clipped.shape, &mut shapes);
    }
    let width = 2.0 / 3.0 * chosen_theme(&harness.ctx).sizes.rocker_width;
    let fill = shapes.iter().find_map(|shape| match shape {
        Shape::Rect(r)
            if slot.contains_rect(r.rect)
                && (r.rect.width() - width).abs() < 0.01
                && r.fill != Color32::TRANSPARENT =>
        {
            Some(r.fill)
        }
        _ => None,
    });
    let mark = shapes.iter().find_map(|shape| match shape {
        Shape::LineSegment { points, stroke } if slot.contains(points[0]) => Some(stroke.color),
        _ => None,
    });
    (fill.expect("a paddle"), mark.expect("an I"))
}

/// The bench on Exposure, applied, with `settings`.
fn exposure(settings: &Settings) -> Harness<'static, Bench> {
    revealed_with("exposure", |_| {}, settings)
}

/// The setting turned on in Settings recolours the paddle of a processing tool's On rocker
/// at once, I on it in `text_on_accent`; turned off, it is `text` again.
#[test]
fn turning_the_setting_on_recolours_a_processing_tool_s_on_rocker() {
    let mut harness = exposure(&Settings::default());
    let node = harness.get_by_role_and_label(Role::Button, "Apply Exposure");
    assert_eq!(node.accesskit_node().toggled(), Some(Toggled::True));
    let c = chosen_theme(&harness.ctx).colors.clone();
    assert_eq!(paddle(&harness, "Apply Exposure"), (c.text, c.rocker_mark));
    press_action(&mut harness, ActionId::SETTINGS);
    let set = |on: bool| {
        let change = Change::Set(KEY, on.into());
        vec![Output::Settings(change)]
    };
    harness.state().host.0.borrow_mut().outputs = set(true);
    harness.run();
    assert!(harness.state().shell.workspace.accent_on_rockers);
    assert_eq!(
        paddle(&harness, "Apply Exposure"),
        (c.accent, c.text_on_accent)
    );
    harness.state().host.0.borrow_mut().outputs = set(false);
    harness.run();
    assert_eq!(paddle(&harness, "Apply Exposure"), (c.text, c.rocker_mark));
}

/// The setting kept in the file is read at the start.
#[test]
fn the_setting_kept_shows_from_the_first_frame() {
    let settings = Settings {
        accent_on_rockers: true,
        ..Settings::default()
    };
    let harness = exposure(&settings);
    let c = chosen_theme(&harness.ctx).colors.clone();
    assert_eq!(
        paddle(&harness, "Apply Exposure"),
        (c.accent, c.text_on_accent)
    );
}
