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

use std::sync::Arc;

use egui::{Color32, Context};

use super::{CACHE_LIMIT, CAP, PointerImage, Source, check, clear, image, render, source};
use crate::pointer::{Alpha, Palette, Platform, Pointer, PointerEnv, Resize};

const HANDS: [Pointer; 2] = [
    Pointer::Hand { closed: false },
    Pointer::Hand { closed: true },
];

/// The Windows environment at `scale`, its box `size` pixels.
fn windows(scale: f32, size: f32) -> PointerEnv {
    PointerEnv {
        size,
        ..PointerEnv::new(Platform::Windows, scale, true)
    }
}

/// The hands are art on Windows alone, the precise crosshair and a cursor's icon on Windows,
/// Wayland and X11;
/// nothing else is, anywhere, and no art where it is off.
#[test]
fn the_source_follows_the_platform() {
    let precise = [
        Pointer::Precise { badge: None },
        Pointer::Precise {
            badge: Some(crate::pointer::Badge {
                icon: crate::Icon::Pick,
                side: crate::pointer::Side::AboveStart,
            }),
        },
    ];
    let precise = precise.into_iter().chain(GEOMETRY.map(Pointer::Cursor));
    let others = [
        Pointer::Arrow,
        Pointer::Text,
        Pointer::Move,
        Pointer::Resize(Resize::Column),
        Pointer::NotAllowed,
        Pointer::NoDrop,
        Pointer::Hidden,
    ];
    for platform in [
        Platform::Mac,
        Platform::Windows,
        Platform::Wayland,
        Platform::X11,
        Platform::None,
    ] {
        for art in [true, false] {
            let env = PointerEnv::new(platform, 1.0, art);
            let drawn = |yes: bool| {
                if art && yes {
                    Source::Art
                } else {
                    Source::System
                }
            };
            for pointer in HANDS {
                let expected = drawn(platform == Platform::Windows);
                assert_eq!(
                    source(pointer, &env),
                    expected,
                    "{pointer:?} {platform:?} {art}"
                );
            }
            for pointer in precise.clone() {
                let expected = drawn(platform != Platform::None);
                assert_eq!(
                    source(pointer, &env),
                    expected,
                    "{pointer:?} {platform:?} {art}"
                );
            }
            for pointer in others {
                assert_eq!(
                    source(pointer, &env),
                    Source::System,
                    "{pointer:?} {platform:?}"
                );
            }
        }
    }
}

/// The image is the box rounded to whole pixels, square, its hotspot the palm's centre,
/// at every scale and box.
#[test]
fn the_size_and_the_hotspot_follow_the_box() {
    let ctx = Context::default();
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for size in [24.0, 32.0, 48.0, 64.0, 128.0, 40.4, 47.6] {
            let env = windows(scale, size);
            clear(&ctx);
            for pointer in HANDS {
                let made = image(&ctx, pointer, &env).expect("an image");
                let pixels = size.round() as u16;
                assert_eq!(made.size, [pixels, pixels], "{pointer:?} {scale} {size}");
                // (12, 12) of 24 units.
                let centre = (f32::from(pixels) / 2.0).round() as u16;
                assert_eq!(made.hotspot, [centre, centre], "{pointer:?} {scale} {size}");
                assert_eq!(made.rgba.len(), usize::from(pixels).pow(2) * 4);
                assert_eq!(made.scale, scale);
            }
        }
    }
}

/// The six Geometry cursors' icons: Freehand rotation's, Straighten's and the four turns'.
const GEOMETRY: [crate::Icon; 6] = [
    crate::Icon::FreehandRotation,
    crate::Icon::Straighten,
    crate::Icon::RotateLeft,
    crate::Icon::RotateRight,
    crate::Icon::FlipHorizontal,
    crate::Icon::FlipVertical,
];

/// The palettes the art is painted in: the Mac's and Linux's, and Windows' with its shadow.
fn palettes() -> [Palette; 2] {
    [
        Palette {
            fill: Color32::BLACK,
            outline: Color32::WHITE,
            shadow: false,
        },
        Palette {
            fill: Color32::WHITE,
            outline: Color32::BLACK,
            shadow: true,
        },
    ]
}

/// Each Geometry cursor's icon is an image in both palettes at every box, square, its
/// hotspot the box's centre, painted in the palette's fill over its edge, each present and
/// the edge's pixels all round the fill's, and nothing past the box.
#[test]
fn each_icon_pointer_is_drawn_in_both_palettes_with_its_hotspot_at_the_centre() {
    let ctx = Context::default();
    for palette in palettes() {
        for size in [24.0, 32.0, 48.0, 64.0] {
            let env = PointerEnv {
                palette,
                ..windows(1.0, size)
            };
            clear(&ctx);
            for icon in GEOMETRY {
                let pointer = Pointer::Cursor(icon);
                let case = format!("{icon:?} {size} {}", palette.fill.r());
                let made = image(&ctx, pointer, &env).expect("an image");
                let pixels = size as u16;
                assert_eq!(made.size, [pixels, pixels], "{case}");
                assert_eq!(made.hotspot, [pixels / 2, pixels / 2], "{case}");
                let side = usize::from(pixels);
                let mut ink = [0, 0];
                for y in 0..side {
                    for x in 0..side {
                        let p = pixel(&made, x, y);
                        if p[3] < 250 {
                            continue;
                        }
                        // Black and white, whatever the antialiasing leaves of a pixel.
                        let near = |colour: Color32| {
                            (0..3).all(|c| p[c].abs_diff(colour.to_array()[c]) < 64)
                        };
                        ink[0] += usize::from(near(palette.fill));
                        ink[1] += usize::from(near(palette.outline));
                    }
                }
                assert!(ink[0] > 10 && ink[1] > 10, "{case}: fill, edge {ink:?}");
            }
        }
    }
}

/// The icon is centred in the box, so a flip's pointer, whose icon is symmetric about its
/// axis, is its own mirror image about the box's centre line.
#[test]
fn a_flip_s_pointer_is_its_own_mirror_image() {
    let ctx = Context::default();
    let env = windows(1.0, 48.0);
    let horizontal = image(&ctx, Pointer::Cursor(crate::Icon::FlipHorizontal), &env).unwrap();
    let vertical = image(&ctx, Pointer::Cursor(crate::Icon::FlipVertical), &env).unwrap();
    let side = 48;
    for along in 0..side {
        for across in 0..side / 2 {
            let mirror = side - 1 - across;
            // The horizontal flip's triangles face each other across the vertical axis.
            let (a, b) = (
                pixel(&horizontal, across, along),
                pixel(&horizontal, mirror, along),
            );
            assert!(
                a[3].abs_diff(b[3]) < 32,
                "horizontal {across},{along}: {a:?} {b:?}"
            );
            // The vertical flip's, across the horizontal one.
            let (a, b) = (
                pixel(&vertical, along, across),
                pixel(&vertical, along, mirror),
            );
            assert!(a[3].abs_diff(b[3]) < 32, "vertical {along},{across}");
        }
    }
}

/// A pointer with no art, or where art is off, has no image.
#[test]
fn a_system_pointer_has_no_image() {
    let ctx = Context::default();
    assert!(image(&ctx, Pointer::Arrow, &windows(1.0, 32.0)).is_none());
    let off = PointerEnv {
        art: false,
        ..windows(1.0, 32.0)
    };
    assert!(image(&ctx, HANDS[0], &off).is_none());
    assert!(image(&ctx, Pointer::Cursor(crate::Icon::RotateLeft), &off).is_none());
    let mac = PointerEnv::new(Platform::Mac, 2.0, true);
    assert!(image(&ctx, HANDS[0], &mac).is_none());
}

/// What the check refuses: a wrong length, a hotspot on an edge, a side over the cap.
#[test]
fn the_check_refuses_what_a_system_cannot_take() {
    assert_eq!(check(32 * 32 * 4, [32, 32], [16, 16]), Ok(()));
    assert!(check(32 * 32 * 4 - 1, [32, 32], [16, 16]).is_err(), "short");
    assert!(check(32 * 32 * 4 + 4, [32, 32], [16, 16]).is_err(), "long");
    for hotspot in [[0, 16], [16, 0], [31, 16], [16, 31], [32, 16], [16, 99]] {
        assert!(
            check(32 * 32 * 4, [32, 32], hotspot).is_err(),
            "hotspot {hotspot:?}"
        );
    }
    assert_eq!(check(3 * 3 * 4, [3, 3], [1, 1]), Ok(()));
    assert!(check(0, [0, 0], [0, 0]).is_err(), "empty");
    let over = CAP + 1;
    assert!(
        check(
            over as usize * over as usize * 4,
            [over, over],
            [over / 2, over / 2]
        )
        .is_err(),
        "over the cap"
    );
    assert_eq!(
        check(
            CAP as usize * CAP as usize * 4,
            [CAP, CAP],
            [CAP / 2, CAP / 2]
        ),
        Ok(())
    );
}

/// An image the check refuses falls back to the system's shape, each time and without
/// another render: a box over the cap, one too small for a hotspot inside, one that is no
/// number.
#[test]
fn a_refused_image_falls_back() {
    let ctx = Context::default();
    for size in [513.0, 600.0, 2.0, 0.0, f32::NAN, f32::INFINITY, -3.0] {
        let env = windows(1.0, size);
        assert!(image(&ctx, HANDS[0], &env).is_none(), "{size}");
        assert!(image(&ctx, HANDS[0], &env).is_none(), "{size} again");
    }
    // The biggest the cap takes is made.
    assert!(image(&ctx, HANDS[0], &windows(1.0, 512.0)).is_some());
}

/// The straight image is the premultiplied one divided by its alpha.
#[test]
fn premultiplied_and_straight_agree() {
    // Each in a context of its own: the cache's key has no alpha, one platform having one.
    let (ctx, other) = (Context::default(), Context::default());
    for size in [24.0, 32.0, 48.0] {
        let straight = image(&ctx, HANDS[0], &windows(1.0, size)).expect("straight");
        let env = PointerEnv {
            alpha: Alpha::Premultiplied,
            ..windows(1.0, size)
        };
        let premultiplied = image(&other, HANDS[0], &env).expect("premultiplied");
        let mut partial = 0;
        for (s, p) in straight.rgba.chunks(4).zip(premultiplied.rgba.chunks(4)) {
            assert_eq!(s[3], p[3], "alpha");
            for c in 0..3 {
                assert!(p[c] <= p[3], "premultiplied never exceeds its alpha");
                let from_straight = (f32::from(s[c]) * f32::from(s[3]) / 255.0).round();
                assert!(
                    (from_straight - f32::from(p[c])).abs() <= 2.0,
                    "{s:?} {p:?}"
                );
            }
            partial += usize::from(p[3] > 0 && p[3] < 255);
        }
        assert!(partial > 0, "an antialiased edge tells the two apart");
    }
}

/// The same `Arc` frame after frame, which keeps egui-winit's one custom pointer, and a new
/// one once the environment changes.
#[test]
fn the_image_is_kept_until_the_environment_changes() {
    let ctx = Context::default();
    let env = windows(1.0, 32.0);
    crate::pointer::set_env(&ctx, env.clone());
    let first = image(&ctx, HANDS[0], &env).expect("an image");
    for _ in 0..3 {
        let again = image(&ctx, HANDS[0], &env).expect("an image");
        assert!(Arc::ptr_eq(&first.rgba, &again.rgba));
    }
    let closed = image(&ctx, HANDS[1], &env).expect("an image");
    assert!(!Arc::ptr_eq(&first.rgba, &closed.rgba));

    // The same environment set again keeps it.
    crate::pointer::set_env(&ctx, env.clone());
    let same = image(&ctx, HANDS[0], &env).expect("an image");
    assert!(Arc::ptr_eq(&first.rgba, &same.rgba));

    let other = PointerEnv {
        palette: crate::pointer::Palette {
            fill: Color32::RED,
            ..env.palette
        },
        ..env
    };
    crate::pointer::set_env(&ctx, other.clone());
    let changed = image(&ctx, HANDS[0], &other).expect("an image");
    assert!(!Arc::ptr_eq(&first.rgba, &changed.rgba));
}

/// Up to 32 entries; a 33rd drops them all.
#[test]
fn the_cache_drops_everything_for_a_33rd() {
    let ctx = Context::default();
    let sizes: Vec<f32> = (0..=CACHE_LIMIT).map(|n| 24.0 + n as f32).collect();
    let first = image(&ctx, HANDS[0], &windows(1.0, sizes[0])).expect("an image");
    let second = image(&ctx, HANDS[0], &windows(1.0, sizes[1])).expect("an image");
    for size in &sizes[2..CACHE_LIMIT] {
        image(&ctx, HANDS[0], &windows(1.0, *size)).expect("an image");
    }
    // 32 entries, all still there.
    let kept = image(&ctx, HANDS[0], &windows(1.0, sizes[0])).expect("an image");
    assert!(Arc::ptr_eq(&first.rgba, &kept.rgba));
    image(&ctx, HANDS[0], &windows(1.0, sizes[CACHE_LIMIT])).expect("the 33rd");
    let after = image(&ctx, HANDS[0], &windows(1.0, sizes[1])).expect("an image");
    assert!(
        !Arc::ptr_eq(&second.rgba, &after.rgba),
        "dropped with the rest"
    );
}

fn pixel(made: &PointerImage, x: usize, y: usize) -> [u8; 4] {
    let side = usize::from(made.size[0]);
    let at = (y * side + x) * 4;
    [
        made.rgba[at],
        made.rgba[at + 1],
        made.rgba[at + 2],
        made.rgba[at + 3],
    ]
}

fn colour(c: Color32) -> [u8; 4] {
    c.to_array()
}

/// The placeholder colours are the palette's: the palm's centre is the fill, the shape's
/// edge the outline, and no placeholder is left.
#[test]
fn the_palette_replaces_the_placeholders() {
    let ctx = Context::default();
    for pointer in HANDS {
        for (fill, outline) in [
            (Color32::WHITE, Color32::BLACK),
            (Color32::BLACK, Color32::WHITE),
            (
                Color32::from_rgb(200, 30, 60),
                Color32::from_rgb(10, 120, 240),
            ),
        ] {
            let mut env = windows(1.0, 48.0);
            env.palette.fill = fill;
            env.palette.outline = outline;
            let made = image(&ctx, pointer, &env).expect("an image");
            let [hx, hy] = made.hotspot;
            assert_eq!(
                pixel(&made, hx.into(), hy.into()),
                colour(fill),
                "{pointer:?} centre"
            );
            let side = usize::from(made.size[0]);
            let mut outlined = 0;
            for y in 0..side {
                for x in 0..side {
                    let p = pixel(&made, x, y);
                    outlined += usize::from(p == colour(outline));
                    assert_ne!(p[..3], [0x00, 0xFF, 0xFF], "outline placeholder at {x},{y}");
                    assert_ne!(p[..3], [0xFF, 0x00, 0xFF], "fill placeholder at {x},{y}");
                }
            }
            assert!(
                outlined > 20,
                "{pointer:?}: the outline shows, {outlined} pixels"
            );
        }
    }
}

/// The outline is all round, a pixel at least, even at a 24-pixel box: no fill pixel lies on
/// the canvas's edge or beside a clear one.
#[test]
fn the_outline_runs_all_round_at_24_pixels() {
    let ctx = Context::default();
    let fill = Color32::from_rgb(250, 10, 10);
    let outline = Color32::from_rgb(10, 10, 250);
    for pointer in HANDS {
        let mut env = windows(1.0, 24.0);
        env.palette.fill = fill;
        env.palette.outline = outline;
        let made = image(&ctx, pointer, &env).expect("an image");
        let side = usize::from(made.size[0]);
        let mut filled = 0;
        for y in 0..side {
            for x in 0..side {
                let p = pixel(&made, x, y);
                // A pixel the fill mostly owns: red well over blue, and not faint.
                if p[3] < 200 || p[0] < 150 || p[2] > 100 {
                    continue;
                }
                filled += 1;
                assert!(
                    x > 0 && y > 0 && x + 1 < side && y + 1 < side,
                    "{pointer:?}: fill on the edge at {x},{y}"
                );
                for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    assert!(
                        pixel(&made, nx, ny)[3] > 0,
                        "{pointer:?}: fill at {x},{y} touches nothing at {nx},{ny}"
                    );
                }
            }
        }
        assert!(filled > 40, "{pointer:?}: {filled} fill pixels");
    }
}

/// The shadow sits under the art, down and right alone, in black at most 30 %.
#[test]
fn the_shadow_falls_down_and_right() {
    let ctx = Context::default();
    let mut plain = windows(1.0, 48.0);
    plain.palette.shadow = false;
    let mut shadowed = plain.clone();
    shadowed.palette.shadow = true;
    for pointer in HANDS {
        let without = image(&ctx, pointer, &plain).expect("an image");
        let with = image(&ctx, pointer, &shadowed).expect("an image");
        let side = usize::from(with.size[0]);
        let mut extra = 0;
        let (mut top, mut left) = (side, side);
        let (mut top_without, mut left_without) = (side, side);
        for y in 0..side {
            for x in 0..side {
                let (a, b) = (pixel(&with, x, y), pixel(&without, x, y));
                if a[3] > 0 {
                    top = top.min(y);
                    left = left.min(x);
                }
                if b[3] > 0 {
                    top_without = top_without.min(y);
                    left_without = left_without.min(x);
                }
                if b[3] == 0 && a[3] > 0 {
                    extra += 1;
                    assert_eq!(a[..3], [0, 0, 0], "black");
                    assert!(
                        f32::from(a[3]) <= 0.3 * 255.0 + 1.0,
                        "at most 30 %: {}",
                        a[3]
                    );
                }
            }
        }
        assert!(extra > 10, "{pointer:?}: the shadow shows, {extra} pixels");
        assert_eq!(
            (top, left),
            (top_without, left_without),
            "{pointer:?}: none up or left"
        );
    }
}

/// The two hands differ, the closed one being the open one's fist.
#[test]
fn the_hands_differ() {
    let ctx = Context::default();
    let env = windows(1.0, 48.0);
    let open = image(&ctx, HANDS[0], &env).expect("an image");
    let closed = image(&ctx, HANDS[1], &env).expect("an image");
    assert_ne!(open.rgba, closed.rgba);
}

/// `render` itself refuses a box over the cap before it makes a pixmap.
#[test]
fn render_refuses_what_the_cap_forbids() {
    let env = windows(1.0, 32.0);
    assert!(render(HANDS[0], CAP + 1, &env).is_none());
    assert!(render(HANDS[0], 0, &env).is_none());
    assert!(render(HANDS[0], CAP, &env).is_some());
}
