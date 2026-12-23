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

//! A cursor's pointer (decision 130, `docs/gui.md`, Pointer art): the cursor's Toolbar icon,
//! drawn as the whole pointer. It is made at run time from the icon's own SVG, so a new icon
//! has its pointer with nothing more to draw: the icon's strokes in two layers on the 24-unit
//! box, an edge layer 5.4 wide under a fill layer 3.0 wide, the Toolbar drawing them 2 wide,
//! round caps and joins. Where the icon sits in the box and where the hotspot is depend on
//! what the pointer means ([`Fit`]): a Geometry cursor's icon fills the box with its hotspot
//! at the centre, since a press acts on the whole photo and no tip of the pointer is where
//! it acts; a picker's pipette is drawn smaller, so its mark stays in the box, with its
//! hotspot just past the pipette's tip, where the pixel being picked is never covered.

use resvg::tiny_skia::Pixmap;
use resvg::usvg;

use super::{GRID, hex};
use crate::icons::{self, Icon};
use crate::pointer::Palette;

/// The edge layer's stroke width, in the icon's units.
const EDGE: f32 = 5.4;
/// The fill layer's stroke width, in the icon's units.
const FILL: f32 = 3.0;

/// Where an icon sits in the pointer's box and where the pointer's point is, by what the
/// pointer means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fit {
    /// A Geometry cursor's: the icon at 0.9 of the box and centred, the hotspot the box's
    /// centre.
    Whole,
    /// A picker's: the icon at 0.76 of the box, `translate(0.55 2.2)`, the whole icon, its
    /// mark included, inside the box; the hotspot (1, 22) of the 24 units, below the pipette
    /// tip's outer edge, which ends about 1.5 units short of the hotspot pixel's centre. The
    /// tip's edge, its antialiasing included, ends clear of the 3 × 3 ring round the hotspot
    /// at every box from 24 pixels up, so clearing the ring takes no ink.
    Pipette,
}

/// A fit's numbers, in the box's units.
struct Placement {
    /// The icon's offset in the box.
    offset: [f32; 2],
    /// The icon's scale.
    scale: f32,
    /// The pointer's point.
    hotspot: [f32; 2],
}

impl Fit {
    fn placement(self) -> Placement {
        match self {
            Fit::Whole => Placement {
                offset: [1.2, 1.2],
                scale: 0.9,
                hotspot: [GRID / 2.0, GRID / 2.0],
            },
            Fit::Pipette => Placement {
                offset: [0.55, 2.2],
                scale: 0.76,
                hotspot: [1.0, 22.0],
            },
        }
    }
}

/// The SVG of `icon`'s pointer: its file's drawing twice, `outline` under `fill`, each in
/// its own width, placed as `fit` says. None where the file is not one `<svg>` element.
fn svg(icon: Icon, fit: Fit, outline: &str, fill: &str) -> Option<String> {
    let file = icon.source();
    let start = file.find("<svg")?;
    let body = start + file[start..].find('>')? + 1;
    let inner = &file[body..file.rfind("</svg>")?];
    let layer = |colour: &str, width: f32| {
        format!(r#"<g color="{colour}" stroke="{colour}" stroke-width="{width}">{inner}</g>"#)
    };
    let Placement {
        offset: [x, y],
        scale,
        ..
    } = fit.placement();
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{GRID}" height="{GRID}" viewBox="0 0 {GRID} {GRID}"><g transform="translate({x} {y}) scale({scale})" fill="none" stroke-linecap="round" stroke-linejoin="round">{}{}</g></svg>"#,
        layer(outline, EDGE),
        layer(fill, FILL),
    ))
}

/// `icon`'s pointer in a box `pixels` square painted in `palette`, premultiplied, with its
/// hotspot on a whole pixel: the fit's point scaled with the box. A picker's, which sits near
/// the box's corner, is also kept one pixel inside it, which the system's validation asks
/// and which only a box under 24 pixels needs.
pub(super) fn draw(
    icon: Icon,
    fit: Fit,
    pixels: u32,
    palette: Palette,
) -> Option<(Pixmap, [u32; 2])> {
    let source = svg(icon, fit, &hex(palette.outline), &hex(palette.fill))?;
    let tree = usvg::Tree::from_str(
        &source,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .ok()?;
    let drawn = icons::render_pixmap(&tree, pixels, pixels)?;
    let to_pixel = |unit: f32| (unit * pixels as f32 / GRID).round() as u32;
    let hotspot = fit.placement().hotspot.map(to_pixel);
    let hotspot = match fit {
        Fit::Whole => hotspot,
        Fit::Pipette => hotspot.map(|at| at.clamp(1, pixels.saturating_sub(2).max(1))),
    };
    Some((drawn, hotspot))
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
    /// fill's, in the one transform its fit gives, and parses.
    #[test]
    fn the_svg_is_the_icon_in_two_layers() {
        let fits = [
            (Fit::Whole, "translate(1.2 1.2) scale(0.9)"),
            (Fit::Pipette, "translate(0.55 2.2) scale(0.76)"),
        ];
        for (fit, transform) in fits {
            for icon in [Icon::RotateLeft, Icon::FreehandRotation, Icon::FlipVertical] {
                let text = svg(icon, fit, "#FFFFFF", "#000000").expect("an svg");
                assert!(text.contains(transform), "{icon:?} {fit:?}");
                let edge = text.find(r##"stroke="#FFFFFF" stroke-width="5.4""##);
                let fill = text.find(r##"stroke="#000000" stroke-width="3""##);
                assert!(edge < fill && edge.is_some(), "{icon:?}: edge first");
                let paths = icon.source().matches("<path").count();
                assert_eq!(text.matches("<path").count(), 2 * paths, "{icon:?}");
                assert!(!text.contains("currentColor"), "{icon:?}");
                assert!(draw(icon, fit, 24, PALETTE).is_some(), "{icon:?} {fit:?}");
            }
        }
    }

    /// A pipette pointer keeps the whole icon, its mark included, inside the box: drawn on a
    /// canvas with 6 units more on each side at 8 pixels to the unit, nothing lies outside the
    /// box, where the icon at the Geometry cursors' 0.9 would reach more than 2 units past
    /// it.
    #[test]
    fn a_pipette_pointer_keeps_its_whole_icon_in_the_box() {
        const PIXELS: u32 = 288;
        const UNIT: u32 = 8;
        let picker_icons = [
            Icon::Pick,
            Icon::PickWhiteBalance,
            Icon::PickExposure,
            Icon::PickExposureReference,
            Icon::PickColourCalibration,
            Icon::PickColourBalanceGlobal,
            Icon::PickColourBalanceShadows,
            Icon::PickColourBalanceMidTones,
            Icon::PickColourBalanceHighlights,
            Icon::PickArea,
        ];
        let outside = |icon: Icon, fit: Fit| {
            let text = svg(icon, fit, "#FFFFFF", "#000000").expect("an svg");
            let padded = text.replace(
                r#"width="24" height="24" viewBox="0 0 24 24""#,
                r#"width="288" height="288" viewBox="-6 -6 36 36""#,
            );
            assert_ne!(padded, text, "the canvas is padded");
            let tree = usvg::Tree::from_str(
                &padded,
                &usvg::Options::default(),
                &usvg::Resolvers::default(),
            )
            .expect("parses");
            let drawn = icons::render_pixmap(&tree, PIXELS, PIXELS).expect("renders");
            // The box is pixels 48 to 240 each way.
            let (low, high) = (6 * UNIT, 30 * UNIT);
            let mut out = 0;
            let mut within = 0;

            for (at, pixel) in drawn.pixels().iter().enumerate() {
                let (x, y) = (at as u32 % PIXELS, at as u32 / PIXELS);
                if pixel.alpha() == 0 {
                    continue;
                }
                if x < low || x >= high || y < low || y >= high {
                    out += 1;
                } else {
                    within += 1;
                }
            }
            (out, within)
        };
        for icon in picker_icons {
            let (out, within) = outside(icon, Fit::Pipette);
            assert_eq!(out, 0, "{icon:?} reaches outside the box");
            assert!(within > 1000, "{icon:?} draws {within} pixels");
        }
        // The mark reaches the box's end edge: at the cursors' 0.9 it would overshoot.
        let (out, _) = outside(Icon::PickExposure, Fit::Whole);
        assert!(out > 0, "the test sees an icon outside the box");
    }
}
