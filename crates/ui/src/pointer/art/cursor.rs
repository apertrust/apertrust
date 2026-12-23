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

//! A Geometry cursor's pointer (decision 130, `docs/gui.md`, Pointer art): the cursor's
//! Toolbar icon, drawn as the whole pointer. It is made at run time from the icon's own SVG,
//! so a new icon has its pointer with nothing more to draw: the icon's strokes in two
//! layers on the 24-unit box, an edge layer 5.4 wide under a fill layer 3.0 wide, the
//! Toolbar drawing them 2 wide, round caps and joins, the icon at 0.9 of the box and
//! centred in it. The hotspot is the box's centre: a press acts on the whole photo, and a
//! drag turns it about its pivot, so no tip of the pointer is where it acts.

use resvg::tiny_skia::Pixmap;
use resvg::usvg;

use super::{GRID, hex};
use crate::icons::{self, Icon};
use crate::pointer::Palette;

/// The edge layer's stroke width, in the icon's units.
const EDGE: f32 = 5.4;
/// The fill layer's stroke width, in the icon's units.
const FILL: f32 = 3.0;
/// How much of the box the icon takes, and the margin that centres it, in the box's units.
const SCALE: f32 = 0.9;
const MARGIN: f32 = 1.2;

/// The SVG of `icon`'s pointer: its file's drawing twice, `outline` under `fill`, each in
/// its own width. None where the file is not one `<svg>` element.
fn svg(icon: Icon, outline: &str, fill: &str) -> Option<String> {
    let file = icon.source();
    let start = file.find("<svg")?;
    let body = start + file[start..].find('>')? + 1;
    let inner = &file[body..file.rfind("</svg>")?];
    let layer = |colour: &str, width: f32| {
        format!(r#"<g stroke="{colour}" stroke-width="{width}">{inner}</g>"#)
    };
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{GRID}" height="{GRID}" viewBox="0 0 {GRID} {GRID}"><g transform="translate({MARGIN} {MARGIN}) scale({SCALE})" fill="none" stroke-linecap="round" stroke-linejoin="round">{}{}</g></svg>"#,
        layer(outline, EDGE),
        layer(fill, FILL),
    ))
}

/// `icon`'s pointer in a box `pixels` square painted in `palette`, premultiplied, with its
/// hotspot at the box's centre.
pub(super) fn draw(icon: Icon, pixels: u32, palette: Palette) -> Option<(Pixmap, [u32; 2])> {
    let source = svg(icon, &hex(palette.outline), &hex(palette.fill))?;
    let tree = usvg::Tree::from_str(
        &source,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .ok()?;
    let drawn = icons::render_pixmap(&tree, pixels, pixels)?;
    let centre = (pixels as f32 / 2.0).round() as u32;
    Some((drawn, [centre, centre]))
}

#[cfg(test)]
mod tests {
    use egui::Color32;

    use super::*;

    const PALETTE: Palette = Palette {
        fill: Color32::BLACK,
        outline: Color32::WHITE,
        shadow: false,
    };

    /// The pointer's SVG is the icon's file twice, the edge's colour and width under the
    /// fill's, in the one transform, and parses.
    #[test]
    fn the_svg_is_the_icon_in_two_layers() {
        for icon in [Icon::RotateLeft, Icon::FreehandRotation, Icon::FlipVertical] {
            let text = svg(icon, "#FFFFFF", "#000000").expect("an svg");
            assert!(text.contains("translate(1.2 1.2) scale(0.9)"), "{icon:?}");
            let edge = text.find(r##"stroke="#FFFFFF" stroke-width="5.4""##);
            let fill = text.find(r##"stroke="#000000" stroke-width="3""##);
            assert!(edge < fill && edge.is_some(), "{icon:?}: edge first");
            let paths = icon.source().matches("<path").count();
            assert_eq!(text.matches("<path").count(), 2 * paths, "{icon:?}");
            assert!(!text.contains("currentColor"), "{icon:?}");
            assert!(draw(icon, 24, PALETTE).is_some(), "{icon:?}");
        }
    }
}
