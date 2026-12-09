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
    Alpha, Badge, Platform, Pointer, PointerEnv, Resize, Resolved, Shown, Side, env, finish,
    request, set_env, side,
};
use crate::Icon;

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
        (Pointer::Precise { badge: None }, CursorIcon::Crosshair),
        (
            Pointer::Precise { badge: Some(badge) },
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
        }
    );
}

/// For this step nothing carries a badge in its image.
#[test]
fn no_pointer_carries_its_badge_yet() {
    let ctx = Context::default();
    let badge = Badge {
        icon: Icon::Pick,
        side: Side::default(),
    };
    for pointer in [
        Pointer::Arrow,
        Pointer::Hand { closed: true },
        Pointer::Precise { badge: Some(badge) },
    ] {
        let shown = frame(&ctx, |ctx| request(ctx, pointer));
        assert_eq!(
            shown,
            Shown {
                badge_in_pointer: false
            },
            "{pointer:?}"
        );
    }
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
