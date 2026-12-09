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

use egui::{Color32, Context};
use resvg::tiny_skia::Pixmap;

use super::{Crosshair, OPEN, badge_of, canvas_of, draw};
use crate::Icon;
use crate::pointer::art::{CAP, image, render};
use crate::pointer::{Badge, Palette, Platform, Pointer, PointerEnv, Side};

/// A fill and an outline no antialiased edge could make.
const FILL: Color32 = Color32::from_rgb(250, 20, 30);
const OUTLINE: Color32 = Color32::from_rgb(10, 40, 240);

const PALETTE: Palette = Palette {
    fill: FILL,
    outline: OUTLINE,
    shadow: false,
};

const SIDES: [Side; 4] = [
    Side::BelowEnd,
    Side::BelowStart,
    Side::AboveEnd,
    Side::AboveStart,
];

/// The picker cursors' icons and the pipette, every badge a picker shows.
const ICONS: [Icon; 4] = [
    Icon::PickWhiteBalance,
    Icon::PickExposure,
    Icon::PickColourCalibration,
    Icon::Pick,
];

/// What a pixel is: nothing, the fill, the outline, or anything else (a badge's
/// antialiased edge).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Is {
    Clear,
    Fill,
    Outline,
    Other,
}

fn is(pixmap: &Pixmap, x: u32, y: u32) -> Is {
    let p = pixmap.pixel(x, y).expect("inside");
    let c = p.demultiply();
    match [c.red(), c.green(), c.blue(), c.alpha()] {
        [_, _, _, 0] => Is::Clear,
        rgba if rgba == FILL.to_array() => Is::Fill,
        rgba if rgba == OUTLINE.to_array() => Is::Outline,
        _ => Is::Other,
    }
}

/// How far `(x, y)` is from `at`, the greater of across and down.
fn distance(at: [u32; 2], x: u32, y: u32) -> u32 {
    at[0].abs_diff(x).max(at[1].abs_diff(y))
}

/// At every whole size from 16 to 256: the hotspot the centre pixel rounded down, it and
/// the ring round it empty, every pixel of the outline 2 pixels from it at least and of the
/// fill 2 + the outline, each arm odd, centred on the hotspot's row or column and edged all
/// round by the outline, reaching the box's edge less the outline.
#[test]
fn the_crosshair_s_invariants_hold_at_every_size() {
    for side in 16..=256 {
        let (made, hotspot) = draw(side, None, PALETTE, CAP).expect("drawn");
        let cross = Crosshair::new(side);
        let (h, o) = (side / 2, cross.outline);
        assert_eq!((made.width(), made.height()), (side, side), "{side}");
        assert_eq!(hotspot, [h, h], "{side}");
        assert_eq!(cross.half, side / 48, "{side}");
        assert_eq!(o, ((side as f32 / 32.0).round() as u32).max(1), "{side}");
        for y in 0..side {
            for x in 0..side {
                let d = distance(hotspot, x, y);
                match is(&made, x, y) {
                    Is::Clear => {}
                    Is::Outline => assert!(d >= OPEN, "{side}: outline at {x},{y}"),
                    Is::Fill => assert!(d >= OPEN + o, "{side}: fill at {x},{y}"),
                    Is::Other => panic!("{side}: neither fill nor outline at {x},{y}"),
                }
            }
        }
        // Each arm across, at its fill's last pixel and halfway along it: the outline, the
        // fill `2 × half + 1` wide on the hotspot's row or column, the outline, then nothing.
        let (near, far) = (h - cross.half, h + cross.half);
        let ends = [
            o,
            side - 1 - o,
            (o + h - 2 - o) / 2,
            (h + 2 + o + side - 1 - o) / 2,
        ];
        for along in ends {
            for across in 0..side {
                let expected = if (near..=far).contains(&across) {
                    Is::Fill
                } else if (near - o..=far + o).contains(&across) {
                    Is::Outline
                } else {
                    Is::Clear
                };
                assert_eq!(
                    is(&made, along, across),
                    expected,
                    "{side}: across {along},{across}"
                );
                assert_eq!(
                    is(&made, across, along),
                    expected,
                    "{side}: down {across},{along}"
                );
            }
        }
        // Along the hotspot's row and column: nothing within 1, the outline from 2, the fill
        // from 2 + the outline to the edge less the outline, the outline to the edge.
        for along in 0..side {
            let d = along.abs_diff(h);
            let expected = if d < OPEN {
                Is::Clear
            } else if d < OPEN + o || along < o || along >= side - o {
                Is::Outline
            } else {
                Is::Fill
            };
            assert_eq!(is(&made, along, h), expected, "{side}: row at {along}");
            assert_eq!(is(&made, h, along), expected, "{side}: column at {along}");
        }
    }
}

/// The shadow, drawn under the art where the palette has one, never reaches the hotspot or
/// the ring round it, at any size, with a badge or without.
#[test]
fn the_shadow_leaves_the_centre_open() {
    let mut env = PointerEnv::new(Platform::Windows, 1.0, true);
    env.palette.shadow = true;
    let badge = Badge {
        icon: Icon::Pick,
        side: Side::AboveStart,
    };
    for side in 16..=256 {
        for pointer in [
            Pointer::Precise { badge: None },
            Pointer::Precise { badge: Some(badge) },
        ] {
            let made = render(pointer, side, &env).expect("made");
            let width = usize::from(made.size[0]);
            let [hx, hy] = made.hotspot.map(usize::from);
            for y in hy - 1..=hy + 1 {
                for x in hx - 1..=hx + 1 {
                    assert_eq!(made.rgba[(y * width + x) * 4 + 3], 0, "{side} {x},{y}");
                }
            }
            // The shadow shows elsewhere: past the right arm's end, down and right.
            let past = (hy + 2) * width + (hx + 2 + side as usize / 4);
            assert!(made.rgba[past * 4 + 3] > 0, "{side}: a shadow at all");
        }
    }
}

/// With a badge, at each side and for each icon: the canvas round(1.5 × B), the crosshair as
/// it is alone in the corner the side leaves it, the hotspot moved with it, and the badge in
/// the diagonal corner, round(0.5 × B), in the outline and the fill, none of it within 2
/// pixels of the hotspot or on an arm's rows or columns, whatever its antialiased edge.
#[test]
fn the_badge_sits_in_the_diagonal_corner_clear_of_the_crosshair() {
    for side in [
        16, 24, 25, 31, 32, 47, 48, 49, 64, 96, 127, 128, 200, 256, 341,
    ] {
        let (alone, at) = draw(side, None, PALETTE, CAP).expect("alone");
        let cross = Crosshair::new(side);
        let reach = cross.half + cross.outline;
        for icon in ICONS {
            for way in SIDES {
                let badge = Badge { icon, side: way };
                let (made, hotspot) = draw(side, Some(badge), PALETTE, CAP).expect("badged");
                let canvas = canvas_of(side);
                assert_eq!(canvas, (1.5 * side as f32).round() as u32, "{side}");
                assert_eq!(badge_of(side), (0.5 * side as f32).round() as u32, "{side}");
                assert_eq!(made.width(), canvas, "{side} {way:?}");
                let rest = canvas - side;
                let origin = [
                    if way.to_end() { 0 } else { rest },
                    if way.below() { 0 } else { rest },
                ];
                assert_eq!(hotspot, [origin[0] + at[0], origin[1] + at[1]], "{way:?}");
                let (mut outline, mut fill) = (0, 0);
                for y in 0..canvas {
                    for x in 0..canvas {
                        let inside = |v: u32, from: u32| (from..from + side).contains(&v);
                        let pixel = is(&made, x, y);
                        if inside(x, origin[0]) && inside(y, origin[1]) {
                            let own = is(&alone, x - origin[0], y - origin[1]);
                            assert_eq!(pixel, own, "{side} {icon:?} {way:?}: {x},{y}");
                            continue;
                        }
                        if pixel == Is::Clear {
                            continue;
                        }
                        // The line, a pixel wide at the smaller boxes, is all antialiased
                        // edge: told by which colour has the pixel.
                        let c = made.pixel(x, y).expect("inside").demultiply();
                        outline += usize::from(c.blue() > c.red());
                        fill += usize::from(c.red() > c.blue());
                        let where_ = format!("{side} {icon:?} {way:?}: badge at {x},{y}");
                        assert!(distance(hotspot, x, y) > 2, "{where_}");
                        assert!(y.abs_diff(hotspot[1]) > reach, "{where_}, an arm's row");
                        assert!(x.abs_diff(hotspot[0]) > reach, "{where_}, an arm's column");
                    }
                }
                assert!(
                    outline > 0 && fill > 0,
                    "{side} {icon:?} {way:?}: {outline} {fill}"
                );
            }
        }
    }
}

/// Through the resolver: the image and its hotspot from the box at each scale, the box of
/// 24, 32, 48, 64 and 128 logical pixels at it; badged, round(1.5 × B) with the hotspot at
/// the crosshair's centre, and alone `B`.
#[test]
fn the_canvas_and_the_hotspot_follow_the_box() {
    let ctx = Context::default();
    let badge = Badge {
        icon: Icon::PickExposure,
        side: Side::BelowEnd,
    };
    for scale in [1.0, 1.25, 1.5, 2.0] {
        // The cache keys an image by its pixels alone, not the scale it was made for.
        crate::pointer::art::clear(&ctx);
        for logical in [24.0, 32.0, 48.0, 64.0, 128.0] {
            let env = PointerEnv {
                size: logical * scale,
                ..PointerEnv::new(Platform::Wayland, scale, true)
            };
            let side = (logical * scale).round() as u16;
            let alone = image(&ctx, Pointer::Precise { badge: None }, &env).expect("alone");
            assert_eq!(alone.size, [side, side], "{scale} {logical}");
            assert_eq!(alone.hotspot, [side / 2, side / 2], "{scale} {logical}");
            assert_eq!(alone.scale, scale);
            let badged =
                image(&ctx, Pointer::Precise { badge: Some(badge) }, &env).expect("badged");
            let canvas = (1.5 * f32::from(side)).round() as u16;
            assert_eq!(badged.size, [canvas, canvas], "{scale} {logical}");
            assert_eq!(badged.hotspot, [side / 2, side / 2], "{scale} {logical}");
            assert_eq!(badged.rgba.len(), usize::from(canvas).pow(2) * 4);
        }
    }
}

/// A badged canvas over the cap, 512 pixels, is refused, the system crosshair and the
/// overlay's badge in its place; the largest box under it is made, and alone a box of 512.
#[test]
fn a_badged_canvas_over_the_cap_falls_back() {
    let ctx = Context::default();
    let badge = Badge {
        icon: Icon::Pick,
        side: Side::BelowEnd,
    };
    let windows = |size: f32| PointerEnv {
        size,
        ..PointerEnv::new(Platform::Windows, 1.0, true)
    };
    let badged = Pointer::Precise { badge: Some(badge) };
    assert_eq!(canvas_of(341), CAP);
    assert!(image(&ctx, badged, &windows(341.0)).is_some());
    assert!(image(&ctx, badged, &windows(342.0)).is_none());
    assert!(image(&ctx, Pointer::Precise { badge: None }, &windows(512.0)).is_some());
}
