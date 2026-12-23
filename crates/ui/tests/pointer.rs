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

//! The pointer art (`docs/gui.md`, Pointer art): the gallery's Pointers section, each hand
//! in the palette of macOS and Linux and in Windows', at boxes of 24, 32 and 48 pixels and
//! at 1x and 2x, over a light, a dark and a busy ground, its hotspot marked; and the precise
//! crosshair in each palette, alone and with the pipette at those boxes, with each picker's
//! badge, and with the pipette at each side, at 1x and 2x, over the same grounds; and the six
//! Geometry cursors' icons and the pickers' pipettes as pointers in each palette at 1x and 2x.
//! Accepted with `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui --test pointer`, reviewed
//! like a golden image.

mod common;

use apertrust_ui::Builtin;
use apertrust_ui::gallery::Gallery;
use apertrust_ui::pointer::Palette;
use egui::Color32;

#[test]
fn the_hands_over_light_dark_and_busy_grounds() {
    let size = egui::vec2(600.0, 760.0);
    let show = Gallery::show_pointer_hands;
    common::photograph_section(Builtin::Dark, size, "pointer-hands", show);
}

/// The size of the precise pointer's photograph, in points.
const PRECISE: egui::Vec2 = egui::vec2(600.0, 900.0);

#[test]
fn the_precise_pointer_black_on_white_as_on_macos_and_linux() {
    let show = |gallery: &mut Gallery, ui: &mut egui::Ui| {
        let palette = Palette {
            fill: Color32::BLACK,
            outline: Color32::WHITE,
            shadow: false,
        };
        gallery.show_precise_pointers(ui, palette);
    };
    common::photograph_section(Builtin::Dark, PRECISE, "pointer-precise-black", show);
}

#[test]
fn the_precise_pointer_white_on_black_with_a_shadow_as_on_windows() {
    let show = |gallery: &mut Gallery, ui: &mut egui::Ui| {
        let palette = Palette {
            fill: Color32::WHITE,
            outline: Color32::BLACK,
            shadow: true,
        };
        gallery.show_precise_pointers(ui, palette);
    };
    common::photograph_section(Builtin::Dark, PRECISE, "pointer-precise-white", show);
}

/// The size of the Geometry cursors' pointers' photograph, in points.
const CURSORS: egui::Vec2 = egui::vec2(600.0, 290.0);

#[test]
fn the_geometry_cursors_icons_black_on_white_as_on_macos_and_linux() {
    let show = |gallery: &mut Gallery, ui: &mut egui::Ui| {
        let palette = Palette {
            fill: Color32::BLACK,
            outline: Color32::WHITE,
            shadow: false,
        };
        gallery.show_cursor_pointers(ui, palette);
    };
    common::photograph_section(Builtin::Dark, CURSORS, "pointer-cursors-black", show);
}

#[test]
fn the_geometry_cursors_icons_white_on_black_with_a_shadow_as_on_windows() {
    let show = |gallery: &mut Gallery, ui: &mut egui::Ui| {
        let palette = Palette {
            fill: Color32::WHITE,
            outline: Color32::BLACK,
            shadow: true,
        };
        gallery.show_cursor_pointers(ui, palette);
    };
    common::photograph_section(Builtin::Dark, CURSORS, "pointer-cursors-white", show);
}

/// The size of the pickers' pointers' photograph, in points.
const PICKERS: egui::Vec2 = egui::vec2(600.0, 470.0);

#[test]
fn the_pickers_pipettes_black_on_white_as_on_macos_and_linux() {
    let show = |gallery: &mut Gallery, ui: &mut egui::Ui| {
        let palette = Palette {
            fill: Color32::BLACK,
            outline: Color32::WHITE,
            shadow: false,
        };
        gallery.show_picker_pointers(ui, palette);
    };
    common::photograph_section(Builtin::Dark, PICKERS, "pointer-pickers-black", show);
}

#[test]
fn the_pickers_pipettes_white_on_black_with_a_shadow_as_on_windows() {
    let show = |gallery: &mut Gallery, ui: &mut egui::Ui| {
        let palette = Palette {
            fill: Color32::WHITE,
            outline: Color32::BLACK,
            shadow: true,
        };
        gallery.show_picker_pointers(ui, palette);
    };
    common::photograph_section(Builtin::Dark, PICKERS, "pointer-pickers-white", show);
}
