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

use egui::{Color32, Context, CursorIcon, RawInput, Rect, pos2};

use super::{
    Alpha, Badge, Platform, Pointer, PointerEnv, Resize, Resolved, Side, env, finish, request,
    set_env, side,
};
use crate::Icon;

/// The icons of the six Geometry cursors: Freehand rotation's, Straighten's, whose cursor
/// cannot be chosen yet, and the four turns'.
const GEOMETRY: [Icon; 6] = [
    Icon::FreehandRotation,
    Icon::Straighten,
    Icon::RotateLeft,
    Icon::RotateRight,
    Icon::FlipHorizontal,
    Icon::FlipVertical,
];

/// The icons of picker cursors, a plain pipette and two with marks: each a picker's pointer.
const PICKERS: [Icon; 3] = [
    Icon::Pick,
    Icon::PickWhiteBalance,
    Icon::PickColourBalanceShadows,
];

/// Runs one frame of `ctx` in which `body` runs, and returns what it returned.
fn frame<T>(ctx: &Context, body: impl FnOnce(&Context) -> T) -> T {
    let (mut body, mut out) = (Some(body), None);
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        out = body.take().map(|body| body(ui.ctx()));
    });
    // No painter takes the fonts' textures.
    output.textures_delta.clear();
    out.expect("the frame ran")
}

/// The system shape each meaning stands for, every variant.
#[test]
fn every_pointer_names_its_system_shape() {
    let badge = Badge {
        icon: Icon::Pick,
        side: Side::AboveStart,
    };
    let cases = [
        (Pointer::Arrow, CursorIcon::Default),
        (Pointer::Text, CursorIcon::Text),
        (Pointer::Move, CursorIcon::Move),
        (Pointer::Resize(Resize::Column), CursorIcon::ResizeColumn),
        (Pointer::Resize(Resize::Row), CursorIcon::ResizeRow),
        (
            Pointer::Resize(Resize::Vertical),
            CursorIcon::ResizeVertical,
        ),
        (Pointer::Resize(Resize::North), CursorIcon::ResizeNorth),
        (Pointer::Resize(Resize::South), CursorIcon::ResizeSouth),
        (Pointer::Resize(Resize::East), CursorIcon::ResizeEast),
        (Pointer::Resize(Resize::West), CursorIcon::ResizeWest),
        (
            Pointer::Resize(Resize::NorthEast),
            CursorIcon::ResizeNorthEast,
        ),
        (
            Pointer::Resize(Resize::NorthWest),
            CursorIcon::ResizeNorthWest,
        ),
        (
            Pointer::Resize(Resize::SouthEast),
            CursorIcon::ResizeSouthEast,
        ),
        (
            Pointer::Resize(Resize::SouthWest),
            CursorIcon::ResizeSouthWest,
        ),
        (Pointer::NotAllowed, CursorIcon::NotAllowed),
        (Pointer::NoDrop, CursorIcon::NoDrop),
        (Pointer::Hand { closed: false }, CursorIcon::Grab),
        (Pointer::Hand { closed: true }, CursorIcon::Grabbing),
        (Pointer::Hidden, CursorIcon::None),
        (Pointer::Precise { badge: None }, CursorIcon::Crosshair),
        (
            Pointer::Precise { badge: Some(badge) },
            CursorIcon::Crosshair,
        ),
        (Pointer::Cursor(Icon::RotateLeft), CursorIcon::Default),
        (Pointer::Cursor(Icon::FreehandRotation), CursorIcon::Default),
        (Pointer::Picker(Icon::Pick), CursorIcon::Crosshair),
        (
            Pointer::Picker(Icon::PickWhiteBalance),
            CursorIcon::Crosshair,
        ),
    ];
    for (pointer, icon) in cases {
        assert_eq!(pointer.fallback(), icon, "{pointer:?}");
    }
}

/// A request sets egui's icon at once, so a widget drawn after it wins as egui's order has
/// it, and the last request of a frame is the frame's.
#[test]
fn the_last_request_of_a_frame_wins() {
    let ctx = Context::default();
    let icon = frame(&ctx, |ctx| {
        request(ctx, Pointer::Move);
        assert_eq!(ctx.output(|o| o.cursor_icon), CursorIcon::Move);
        request(ctx, Pointer::Text);
        request(ctx, Pointer::Resize(Resize::Row));
        ctx.output(|o| o.cursor_icon)
    });
    assert_eq!(icon, CursorIcon::ResizeRow);
    let resolved = frame(&ctx, |ctx| {
        request(ctx, Pointer::Move);
        request(ctx, Pointer::NotAllowed);
        finish(ctx)
    });
    assert_eq!(
        resolved,
        Resolved {
            pointer: Some(Pointer::NotAllowed),
            icon: Some(CursorIcon::NotAllowed),
            image: None,
            image_2x: None,
        }
    );
}

/// The badge is in the pointer exactly where its art is made: the precise pointer with a
/// badge wherever the resolver draws, the Mac included, not with no platform, not where art
/// is off nor where its canvas is over the cap, the Mac's 2x one included; and no pointer
/// without a badge says so.
#[test]
fn the_badge_is_in_the_pointer_exactly_where_its_art_is_made() {
    let badge = Badge {
        icon: Icon::PickWhiteBalance,
        side: Side::default(),
    };
    let badged = Pointer::Precise { badge: Some(badge) };
    let over_the_cap = PointerEnv {
        size: 400.0,
        ..PointerEnv::new(Platform::Wayland, 1.0, true)
    };
    // 200 points: its canvas fits at 1x, 300 pixels, and not at 2x, 600.
    let mac_over_the_cap = PointerEnv {
        size: 200.0,
        ..PointerEnv::new(Platform::Mac, 2.0, true)
    };
    let cases = [
        (PointerEnv::new(Platform::Windows, 1.5, true), true),
        (PointerEnv::new(Platform::Wayland, 1.25, true), true),
        (PointerEnv::new(Platform::X11, 2.0, true), true),
        (PointerEnv::new(Platform::Mac, 2.0, true), true),
        (PointerEnv::new(Platform::Mac, 1.0, false), false),
        (mac_over_the_cap, false),
        (PointerEnv::new(Platform::None, 1.0, true), false),
        (PointerEnv::new(Platform::Windows, 1.0, false), false),
        (PointerEnv::new(Platform::Wayland, 1.0, false), false),
        (over_the_cap, false),
    ];
    for (env, carried) in cases {
        let ctx = Context::default();
        set_env(&ctx, env.clone());
        let shown = frame(&ctx, |ctx| request(ctx, badged));
        assert_eq!(shown.badge_in_pointer, carried, "{env:?}");
        for pointer in [
            Pointer::Arrow,
            Pointer::Hand { closed: true },
            Pointer::Precise { badge: None },
        ] {
            let shown = frame(&ctx, |ctx| request(ctx, pointer));
            assert!(!shown.badge_in_pointer, "{pointer:?} {env:?}");
        }
    }
}

/// A Geometry cursor's or a picker's icon pointer is the whole pointer, so it is in the
/// pointer exactly where its art is made: wherever the resolver draws, the Mac included,
/// never with no platform, nor where art is off or its box is over the cap, the Mac's 2x
/// one included; and in every other case the system's arrow, or a picker's crosshair, and
/// the overlay's badge stand for it.
#[test]
fn an_icon_pointer_is_in_the_pointer_exactly_where_its_art_is_made() {
    let over_the_cap = PointerEnv {
        size: 600.0,
        ..PointerEnv::new(Platform::Wayland, 1.0, true)
    };
    // 300 points: 300 pixels at 1x, and 600 at 2x, which is over the cap.
    let mac_over_the_cap = PointerEnv {
        size: 300.0,
        ..PointerEnv::new(Platform::Mac, 2.0, true)
    };
    let cases = [
        (PointerEnv::new(Platform::Windows, 1.5, true), true),
        (PointerEnv::new(Platform::Wayland, 1.25, true), true),
        (PointerEnv::new(Platform::X11, 2.0, true), true),
        (PointerEnv::new(Platform::Mac, 2.0, true), true),
        (PointerEnv::new(Platform::Mac, 1.0, false), false),
        (mac_over_the_cap, false),
        (PointerEnv::new(Platform::None, 1.0, true), false),
        (PointerEnv::new(Platform::Windows, 1.0, false), false),
        (PointerEnv::new(Platform::Wayland, 1.0, false), false),
        (over_the_cap, false),
    ];
    for (env, drawn) in cases {
        let cursors = GEOMETRY.map(Pointer::Cursor).into_iter();
        for pointer in cursors.chain(PICKERS.map(Pointer::Picker)) {
            let ctx = Context::default();
            set_env(&ctx, env.clone());
            let shown = frame(&ctx, |ctx| request(ctx, pointer));
            assert_eq!(shown.badge_in_pointer, drawn, "{pointer:?} {env:?}");
            let resolved = frame(&ctx, |ctx| {
                request(ctx, pointer);
                finish(ctx)
            });
            assert_eq!(resolved.pointer, Some(pointer), "{pointer:?} {env:?}");
            // A cursor's fallback is the arrow, a picker's the crosshair.
            let fallback = pointer.fallback();
            assert_eq!(resolved.icon, Some(fallback), "{pointer:?} {env:?}");
            assert_eq!(resolved.image.is_some(), drawn, "{pointer:?} {env:?}");
        }
    }
}

/// The overlay's badge is half the system pointer's box, side and offset alike, in the
/// frame's points: on Windows `CursorBaseSize` × the scale, not the art's box; never
/// following Interface size, which only changes the points a pixel is.
#[test]
fn the_fallback_badge_is_half_the_system_pointer_s_box() {
    // Wayland, 24 and 48 logical pixels at 1, at Interface size 100 % and 200 %.
    for (size, pixels_per_point, points) in [
        (24.0, 1.0, 12.0),
        (24.0, 2.0, 6.0),
        (48.0, 1.0, 24.0),
        (48.0, 2.0, 12.0),
    ] {
        let env = PointerEnv {
            size,
            ..PointerEnv::new(Platform::Wayland, 1.0, false)
        };
        assert_eq!(
            env.fallback_badge(pixels_per_point),
            points,
            "{size} {pixels_per_point}"
        );
    }
    // Windows at 150 %, step 3: the art's box step 1's, the badge from `CursorBaseSize`.
    let windows = PointerEnv {
        drawn: Some(64.0 * 1.5),
        ..PointerEnv::new(Platform::Windows, 1.5, true)
    };
    assert_eq!(windows.system_box(), 96.0);
    assert_eq!(windows.fallback_badge(1.5), 32.0);
    // The Mac's box in points, at 2x, at Interface size 100 % and 200 %.
    let mac = PointerEnv::new(Platform::Mac, 2.0, true);
    assert_eq!(mac.fallback_badge(2.0), 12.0);
    assert_eq!(mac.fallback_badge(4.0), 6.0);
}

/// A badged pointer's badge flips where its canvas, 1.5 times the system pointer's box in
/// the frame's points, would leave what is shown.
#[test]
fn a_badged_pointer_flips_by_its_canvas() {
    let shown = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
    // 32 pixels at 1: a canvas of 48 points.
    let env = PointerEnv::new(Platform::Windows, 1.0, true);
    assert_eq!(
        env.badge_side(pos2(352.0, 252.0), shown, 1.0),
        Side::BelowEnd
    );
    assert_eq!(
        env.badge_side(pos2(353.0, 100.0), shown, 1.0),
        Side::BelowStart
    );
    assert_eq!(
        env.badge_side(pos2(100.0, 253.0), shown, 1.0),
        Side::AboveEnd
    );
    // At 2 pixels a point, 24 points.
    assert_eq!(
        env.badge_side(pos2(376.0, 276.0), shown, 2.0),
        Side::BelowEnd
    );
    assert_eq!(
        env.badge_side(pos2(377.0, 277.0), shown, 2.0),
        Side::AboveStart
    );
}

/// egui's own widget, a text field's I-beam, sets its icon after the request and wins.
#[test]
fn finish_gives_way_to_a_later_choice_of_egui() {
    let ctx = Context::default();
    let resolved = frame(&ctx, |ctx| {
        request(ctx, Pointer::Arrow);
        // What a `TextEdit` does as it is hovered, without the gated call.
        ctx.output_mut(|o| o.cursor_icon = CursorIcon::Text);
        finish(ctx)
    });
    assert_eq!(
        resolved,
        Resolved {
            pointer: None,
            icon: None,
            image: None,
            image_2x: None,
        }
    );
}

/// A request is the frame's alone: `finish` takes it, so the next frame starts with none.
#[test]
fn finish_takes_the_request() {
    let ctx = Context::default();
    let first = frame(&ctx, |ctx| {
        request(ctx, Pointer::Resize(Resize::Column));
        finish(ctx)
    });
    assert_eq!(first.pointer, Some(Pointer::Resize(Resize::Column)));
    let next = frame(&ctx, finish);
    assert_eq!(next.pointer, None);
    assert_eq!(next.icon, None);
}

/// On Windows a hand is handed to egui as the custom pointer, the fallback icon kept, the
/// same `Arc` frame after frame; a frame whose pointer is the system's sets none.
#[test]
fn finish_hands_the_hand_to_egui_on_windows() {
    let ctx = Context::default();
    let custom = |ctx: &Context| ctx.output(|o| o.cursor_image.clone());
    set_env(&ctx, PointerEnv::new(Platform::Windows, 1.0, true));
    let open = frame(&ctx, |ctx| {
        request(ctx, Pointer::Hand { closed: false });
        (finish(ctx), custom(ctx), ctx.output(|o| o.cursor_icon))
    });
    let (resolved, image, icon) = open;
    let made = resolved.image.expect("an image");
    assert_eq!(icon, CursorIcon::Grab);
    assert_eq!(resolved.icon, Some(CursorIcon::Grab));
    let image = image.expect("egui has it");
    assert_eq!(image.size, made.size);
    assert_eq!(image.hotspot, made.hotspot);
    assert!(std::sync::Arc::ptr_eq(&image.rgba, &made.rgba));

    // Held, the closed hand is another image and `Grabbing`.
    let (resolved, image, icon) = frame(&ctx, |ctx| {
        request(ctx, Pointer::Hand { closed: true });
        (finish(ctx), custom(ctx), ctx.output(|o| o.cursor_icon))
    });
    assert_eq!(icon, CursorIcon::Grabbing);
    assert!(!std::sync::Arc::ptr_eq(
        &image.expect("egui has it").rgba,
        &made.rgba
    ));
    assert!(resolved.image.is_some());

    // The same hand again is the same `Arc`, so egui-winit hands nothing to the system again;
    // `request` sets no image, `finish` does.
    let before = frame(&ctx, |ctx| {
        request(ctx, Pointer::Hand { closed: false });
        custom(ctx)
    });
    assert!(before.is_none());
    let (_, image, _) = frame(&ctx, |ctx| {
        request(ctx, Pointer::Hand { closed: false });
        (finish(ctx), custom(ctx), ())
    });
    assert!(std::sync::Arc::ptr_eq(
        &image.expect("egui has it").rgba,
        &made.rgba
    ));

    // A frame whose pointer is the system's clears it; so does a frame with none.
    for pointer in [Some(Pointer::Arrow), None] {
        let (resolved, image, _) = frame(&ctx, |ctx| {
            if let Some(pointer) = pointer {
                request(ctx, pointer);
            }
            (finish(ctx), custom(ctx), ())
        });
        assert_eq!(resolved.image, None);
        assert!(image.is_none(), "{pointer:?}");
        // And a hand after it is made again from the cache.
        let back = frame(&ctx, |ctx| {
            request(ctx, Pointer::Hand { closed: false });
            finish(ctx).image
        });
        assert!(std::sync::Arc::ptr_eq(
            &back.expect("an image").rgba,
            &made.rgba
        ));
    }
}

/// The Mac and the Linux compositors keep their system hands, and art off keeps them on
/// Windows too.
#[test]
fn finish_sets_no_image_where_the_system_has_the_hands() {
    for env in [
        PointerEnv::new(Platform::Mac, 2.0, true),
        PointerEnv::new(Platform::Wayland, 1.0, true),
        PointerEnv::new(Platform::X11, 1.0, true),
        PointerEnv::new(Platform::Windows, 1.0, false),
        PointerEnv::default(),
    ] {
        let ctx = Context::default();
        set_env(&ctx, env.clone());
        for (closed, icon) in [(false, CursorIcon::Grab), (true, CursorIcon::Grabbing)] {
            let (resolved, image) = frame(&ctx, |ctx| {
                request(ctx, Pointer::Hand { closed });
                (finish(ctx), ctx.output(|o| o.cursor_image.clone()))
            });
            assert_eq!(resolved.icon, Some(icon), "{env:?}");
            assert_eq!(resolved.image, None, "{env:?}");
            assert!(image.is_none(), "{env:?}");
        }
    }
}

/// egui's own later choice wins over a hand: no image either.
#[test]
fn finish_gives_no_image_to_a_hand_egui_overrode() {
    let ctx = Context::default();
    set_env(&ctx, PointerEnv::new(Platform::Windows, 1.0, true));
    let (resolved, image) = frame(&ctx, |ctx| {
        request(ctx, Pointer::Hand { closed: false });
        ctx.output_mut(|o| o.cursor_icon = CursorIcon::Text);
        (finish(ctx), ctx.output(|o| o.cursor_image.clone()))
    });
    assert_eq!(resolved.pointer, None);
    assert_eq!(resolved.image, None);
    assert!(image.is_none());
}

/// Each hosted window has a context of its own, and so its own request and environment.
#[test]
fn a_request_and_an_environment_belong_to_their_context() {
    let (main, dialog) = (Context::default(), Context::default());
    set_env(&dialog, PointerEnv::new(Platform::Windows, 2.0, false));
    assert_eq!(env(&main), PointerEnv::default());
    assert_eq!(env(&dialog).platform, Platform::Windows);
    request(&main, Pointer::Move);
    assert_eq!(frame(&dialog, finish).pointer, None);
    assert_eq!(finish(&main).pointer, Some(Pointer::Move));
}

/// Each platform's start values until the system's own pointer is read.
#[test]
fn the_environment_starts_from_the_platform_s_defaults() {
    let mac = PointerEnv::new(Platform::Mac, 2.0, true);
    assert_eq!((mac.size, mac.alpha), (24.0, Alpha::Straight));
    assert_eq!(
        (mac.palette.fill, mac.palette.outline),
        (Color32::BLACK, Color32::WHITE)
    );
    let windows = PointerEnv::new(Platform::Windows, 1.5, true);
    assert_eq!(windows.size, 48.0);
    assert_eq!(
        (windows.palette.fill, windows.palette.outline),
        (Color32::WHITE, Color32::BLACK)
    );
    let wayland = PointerEnv::new(Platform::Wayland, 1.25, true);
    assert_eq!((wayland.size, wayland.alpha), (30.0, Alpha::Straight));
    let x11 = PointerEnv::new(Platform::X11, 2.0, true);
    assert_eq!((x11.size, x11.alpha), (48.0, Alpha::Premultiplied));
    assert!(PointerEnv::new(Platform::None, 1.0, true).art);
    assert!(!PointerEnv::new(Platform::None, 1.0, false).art);
    let ctx = Context::default();
    set_env(&ctx, x11.clone());
    assert_eq!(env(&ctx), x11);
}

/// The badge's quadrant at each edge and the corner of what is shown, and exactly where it
/// stops fitting.
#[test]
fn the_badge_flips_near_the_end_and_the_bottom_of_what_is_shown() {
    let shown = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
    let reach = 24.0;
    let at = |x, y| side(pos2(x, y), reach, shown);
    assert_eq!(at(100.0, 100.0), Side::BelowEnd);
    assert_eq!(at(390.0, 100.0), Side::BelowStart);
    assert_eq!(at(100.0, 290.0), Side::AboveEnd);
    assert_eq!(at(390.0, 290.0), Side::AboveStart);
    // A badge that just fits stays, one a point past it flips.
    assert_eq!(at(376.0, 276.0), Side::BelowEnd);
    assert_eq!(at(377.0, 100.0), Side::BelowStart);
    assert_eq!(at(100.0, 277.0), Side::AboveEnd);
    // The start's edge never flips it.
    assert_eq!(at(0.0, 0.0), Side::BelowEnd);
    assert_eq!(Side::default(), Side::BelowEnd);
}

#[test]
fn a_side_says_which_way_the_badge_goes() {
    let ways = [
        (Side::BelowEnd, true, true),
        (Side::BelowStart, false, true),
        (Side::AboveEnd, true, false),
        (Side::AboveStart, false, false),
    ];
    for (side, to_end, below) in ways {
        assert_eq!((side.to_end(), side.below()), (to_end, below), "{side:?}");
    }
}

/// The Mac's art at 1x and 2x: the box in points as pixels and twice it, its hotspot the
/// same point, alone and badged at each side; egui is given no image, the app handing both
/// to the system, and elsewhere there is no 2x image.
#[test]
fn the_mac_s_art_is_drawn_at_1x_and_2x_for_the_app_to_hand_on() {
    let precise = |side| Pointer::Precise {
        badge: Some(Badge {
            icon: Icon::PickWhiteBalance,
            side,
        }),
    };
    let pointers = [
        Pointer::Precise { badge: None },
        precise(Side::BelowEnd),
        precise(Side::BelowStart),
        precise(Side::AboveEnd),
        precise(Side::AboveStart),
    ];
    for scale in [1.0, 2.0] {
        let ctx = Context::default();
        set_env(&ctx, PointerEnv::new(Platform::Mac, scale, true));
        for pointer in pointers {
            let (resolved, custom) = frame(&ctx, |ctx| {
                request(ctx, pointer);
                (finish(ctx), ctx.output(|o| o.cursor_image.clone()))
            });
            let case = format!("{pointer:?} at {scale}");
            assert_eq!(resolved.icon, Some(CursorIcon::Crosshair), "{case}");
            assert!(custom.is_none(), "{case}");
            let one = resolved.image.expect("the 1x image");
            let two = resolved.image_2x.expect("the 2x image");
            let side = if pointer == (Pointer::Precise { badge: None }) {
                24
            } else {
                36
            };
            assert_eq!(one.size, [side, side], "{case}");
            assert_eq!(two.size, [2 * side, 2 * side], "{case}");
            assert_eq!(two.hotspot, one.hotspot.map(|at| 2 * at), "{case}");
        }
    }
    for env in [
        PointerEnv::new(Platform::Windows, 1.0, true),
        PointerEnv::new(Platform::Wayland, 2.0, true),
    ] {
        let ctx = Context::default();
        set_env(&ctx, env.clone());
        let resolved = frame(&ctx, |ctx| {
            request(ctx, pointers[1]);
            finish(ctx)
        });
        assert!(resolved.image.is_some(), "{env:?}");
        assert_eq!(resolved.image_2x, None, "{env:?}");
    }
}
