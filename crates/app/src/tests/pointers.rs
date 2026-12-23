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

//! The pointers the app's frame asks for (decision 130): the environment they are drawn
//! from, as `interface.system_pointers`, `--safe-mode` and the system's own pointer, read
//! through the platform's stand-in, set it, and the frame's end.

use apertrust_display::pointer::SystemPointer;
use apertrust_ui::pointer::{self as api, Platform, Pointer};
use apertrust_ui::testing::harness;

use super::benches::parts;
use super::*;
use crate::pointers::Sharp;
use crate::recovery;

/// The app on Linux made as the run `run` opens, nothing open.
fn run_of(run: recovery::Run) -> Harness<'static, App> {
    let os = OperatingSystem::Nix;
    harness()
        .with_os(os)
        .with_context_setup(move |ctx| ctx.set_os(os))
        .build_eframe(move |cc| {
            let (record, stand, host) =
                (Recorded::default(), Standing::default(), FakeHost::on(os));
            let restart = restart::Restart::new(Vec::new(), true, restart::Slot::default());
            let mut parts = parts(&Settings::default(), &record, &stand, &host, restart);
            parts.launch.run = run;
            App::with(&cc.egui_ctx, parts)
        })
}

/// A run with nothing asked has Apertrust's own pointers allowed, for the platform it is on.
#[test]
fn a_run_with_no_flag_may_draw_its_own_pointers() {
    let harness = bench(OperatingSystem::Nix);
    let env = api::env(&harness.ctx);
    assert!(env.art);
    assert_eq!(env.platform, Platform::X11);
}

/// `--conf interface.system_pointers=true` gives the system's shapes alone for the run.
#[test]
fn the_setting_turns_art_off() {
    let harness = bench_given(OperatingSystem::Nix, &["interface.system_pointers=true"]);
    assert!(!api::env(&harness.ctx).art);
}

/// The setting changed while the app runs, as Settings or the shell's follow gives it, takes
/// effect at once, and `--safe-mode` keeps it off whatever the setting says.
#[test]
fn the_setting_applies_at_once_and_safe_mode_outlasts_it() {
    let mut harness = bench(OperatingSystem::Nix);
    let ctx = harness.ctx.clone();
    let off = Settings {
        system_pointers: true,
        ..Settings::default()
    };
    harness.state_mut().shell.follow(&off, &ctx);
    assert!(!api::env(&ctx).art);
    harness.state_mut().shell.follow(&Settings::default(), &ctx);
    assert!(api::env(&ctx).art);
    harness.state_mut().shell.safe_mode = true;
    harness.state_mut().shell.follow(&off, &ctx);
    harness.state_mut().shell.follow(&Settings::default(), &ctx);
    assert!(!api::env(&ctx).art);
}

/// `--safe-mode` gives the system's shapes alone for the run, whatever the setting says.
#[test]
fn safe_mode_turns_art_off() {
    let harness = run_of(recovery::Run::SafeMode);
    assert!(!api::env(&harness.ctx).art);
    // The same app, started as the settings say.
    let harness = run_of(recovery::Run::Settings);
    assert!(api::env(&harness.ctx).art);
}

/// The frame settles its pointer as it ends: a request made before it is taken, so the next
/// frame starts with none, as every frame's must.
#[test]
fn the_frame_ends_by_settling_its_pointer() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    // The arrow's system shape is what egui shows with nothing under the pointer, so
    // `finish` would give it back were it not taken.
    api::request(&harness.ctx, Pointer::Arrow);
    harness.run();
    assert_eq!(api::finish(&harness.ctx).pointer, None);
}

/// The pan's hands, Select's drag, through the app's real frame, over a photo at 100 %: on a Windows environment
/// the open hand is an image with `Grab` kept as its fallback, a drag has another with
/// `Grabbing`, and at Fit there is the arrow and no image; on a Mac one, or with art off, the
/// system's hands alone.
#[test]
fn pans_hands_are_art_on_windows_and_the_system_s_elsewhere() {
    let over = egui::pos2(400.0, 250.0);
    let output = |harness: &Harness<'_, Bench>| {
        let platform = &harness.output().platform_output;
        (platform.cursor_icon, platform.cursor_image.clone())
    };
    let panning = |env: api::PointerEnv, zoomed: zoom::Zoomed| {
        let mut harness = bench(OperatingSystem::Nix);
        harness.state().open_sized([6000, 4000]);
        harness.state().frame_shown([6000, 4000]);
        harness.run();
        // The environment kept, its scale following the display's: art as the setting
        // allows it.
        let art = env.art;
        api::set_env(&harness.ctx, env);
        crate::pointers::allow_art(&harness.ctx, art);
        harness.state_mut().shell.zoom.zoomed = zoomed;
        harness
    };
    let drag = |harness: &mut Harness<'_, Bench>| {
        harness.hover_at(over);
        harness.run();
        harness.drag_at(over);
        harness.run();
        harness.hover_at(over + egui::vec2(20.0, 0.0));
        harness.run();
    };
    let at_100 = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);

    let windows = api::PointerEnv::new(Platform::Windows, 2.0, true);
    let mut harness = panning(windows.clone(), at_100);
    let (icon, open) = (pointer_at(&mut harness, over), output(&harness).1);
    assert_eq!(icon, egui::CursorIcon::Grab);
    let open = open.expect("the open hand");
    drag(&mut harness);
    let (icon, closed) = output(&harness);
    assert_eq!(icon, egui::CursorIcon::Grabbing);
    let closed = closed.expect("the closed hand");
    assert_ne!(open.rgba, closed.rgba);

    let mut harness = panning(windows, zoom::Zoomed::FIT);
    assert_eq!(pointer_at(&mut harness, over), egui::CursorIcon::Default);
    assert!(output(&harness).1.is_none());

    for env in [
        api::PointerEnv::new(Platform::Mac, 2.0, true),
        api::PointerEnv::new(Platform::Windows, 2.0, false),
    ] {
        let mut harness = panning(env, at_100);
        assert_eq!(pointer_at(&mut harness, over), egui::CursorIcon::Grab);
        assert!(output(&harness).1.is_none());
        drag(&mut harness);
        assert_eq!(output(&harness), (egui::CursorIcon::Grabbing, None));
    }
}

/// A system pointer as a test reads it: `size` pixels, or points on the Mac, with `colours`
/// and Windows' `shadow`, its style one Apertrust can paint.
fn system(size: f32, colours: Option<([u8; 4], [u8; 4])>, shadow: Option<bool>) -> SystemPointer {
    SystemPointer {
        size,
        source: "test",
        colours,
        shadow,
        reproducible: true,
        pending: false,
    }
}

/// Runs a frame of `harness` at `scale` native pixels to the point.
fn run_at(harness: &mut Harness<'_, Bench>, scale: f32) {
    let input = harness.input_mut();
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(scale);
    harness.run();
}

/// The main window's first frame reads the system's pointer, whatever the host's, and its
/// environment is made from it; another frame reads nothing.
#[test]
fn the_first_frame_reads_the_system_s_pointer() {
    let mut harness = bench(OperatingSystem::Nix);
    let reads = harness.state().stand.pointer_reads();
    assert_eq!(reads, [1.0]);
    assert_eq!(
        api::env(&harness.ctx),
        api::PointerEnv::new(Platform::X11, 1.0, true)
    );
    harness.run();
    assert_eq!(harness.state().stand.pointer_reads(), [1.0]);
}

/// A change of the display's scale reads the system's pointer again, at the new scale, and
/// gives a new environment from it on each platform: the box the system's, in points on the
/// Mac and step 1's at the scale on Windows, which enlarges the art itself, its own box kept
/// there as the one it draws in; the palette the arrow's; the shadow Windows' setting, none
/// elsewhere.
#[test]
fn a_change_of_scale_reads_again_and_makes_a_new_environment() {
    let black = [0, 0, 0, 255];
    let teal = [0, 128, 128, 255];
    let rgba = |[r, g, b, a]: [u8; 4]| egui::Color32::from_rgba_unmultiplied(r, g, b, a);
    for (os, platform, size, box_at) in [
        // 24 logical pixels at 1.25 and 2.
        (OperatingSystem::Nix, Platform::X11, 30.0, [30.0, 48.0]),
        // `CursorBaseSize` 48 at 125 %; the art's box 32 at the scale.
        (
            OperatingSystem::Windows,
            Platform::Windows,
            60.0,
            [40.0, 64.0],
        ),
        (OperatingSystem::Mac, Platform::Mac, 24.0, [24.0, 24.0]),
    ] {
        let mut harness = bench(os);
        let shadow = (platform == Platform::Windows).then_some(true);
        harness
            .state()
            .stand
            .set_pointer(system(size, Some((teal, black)), shadow));
        run_at(&mut harness, 1.25);
        let env = api::env(&harness.ctx);
        assert_eq!(
            (env.platform, env.scale, env.size),
            (platform, 1.25, box_at[0]),
            "{os:?}"
        );
        assert_eq!(
            (env.palette.fill, env.palette.outline),
            (rgba(teal), rgba(black)),
            "{os:?}"
        );
        assert_eq!(env.palette.shadow, shadow.is_some(), "{os:?}");
        assert!(env.art, "{os:?}");
        let drawn = |size: f32| (platform == Platform::Windows).then_some(size);
        assert_eq!(env.drawn, drawn(size), "{os:?}");
        // The stand-in gives the same box at 2: as many more pixels, or the same points.
        let at_2 = if platform == Platform::Mac {
            size
        } else {
            size / 1.25 * 2.0
        };
        harness
            .state()
            .stand
            .set_pointer(system(at_2, Some((teal, black)), shadow));
        run_at(&mut harness, 2.0);
        assert_eq!(
            harness.state().stand.pointer_reads(),
            [1.0, 1.25, 2.0],
            "{os:?}"
        );
        let env = api::env(&harness.ctx);
        assert_eq!((env.scale, env.size), (2.0, box_at[1]), "{os:?}");
        assert_eq!(env.drawn, drawn(at_2), "{os:?}");
    }
}

/// The window gaining the focus reads the system's pointer again, a pointer changed in the
/// system's settings meanwhile taken; losing it reads nothing.
#[test]
fn a_focus_gained_reads_again() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().stand.set_pointer(system(48.0, None, None));
    harness.input_mut().focused = false;
    harness.run();
    assert_eq!(harness.state().stand.pointer_reads(), [1.0]);
    assert_eq!(api::env(&harness.ctx).size, 24.0);
    harness.input_mut().focused = true;
    harness.run();
    assert_eq!(harness.state().stand.pointer_reads(), [1.0, 1.0]);
    assert_eq!(api::env(&harness.ctx).size, 48.0);
}

/// A style Apertrust cannot paint, Windows' Inverted, turns art off whatever the setting
/// says, and a style it can paint, read as the window gains the focus, turns it on again.
#[test]
fn a_style_that_cannot_be_painted_turns_art_off() {
    let mut harness = bench(OperatingSystem::Windows);
    let ctx = harness.ctx.clone();
    harness.state().stand.set_pointer(SystemPointer {
        reproducible: false,
        ..system(32.0, None, Some(true))
    });
    harness.input_mut().focused = false;
    harness.run();
    harness.input_mut().focused = true;
    harness.run();
    assert!(!api::env(&ctx).art);
    harness.state_mut().shell.follow(&Settings::default(), &ctx);
    assert!(!api::env(&ctx).art);
    harness
        .state()
        .stand
        .set_pointer(system(32.0, None, Some(true)));
    harness.input_mut().focused = false;
    harness.run();
    harness.input_mut().focused = true;
    harness.run();
    assert!(api::env(&ctx).art);
}

/// The bench on `os` with `given` for the run, the system's pointer `size` read as the
/// window regains the focus, on Wayland where `wayland` says so, a photo 6000 × 4000 live
/// and White Balance's picker on at its default area, read.
fn picking(
    os: OperatingSystem,
    given: &[&str],
    size: f32,
    wayland: bool,
) -> Harness<'static, Bench> {
    use apertrust_engine::picker::DEFAULT_AREA;
    use apertrust_engine::session::PickerReading;
    let mut harness = bench_given(os, given);
    harness.state().stand.set_pointer(system(size, None, None));
    harness.input_mut().focused = false;
    harness.run();
    harness.input_mut().focused = true;
    harness.run();
    if wayland {
        crate::pointers::wayland(&harness.ctx);
    }
    harness.state().open_sized([6000, 4000]);
    harness.state().frame_shown([6000, 4000]);
    harness.run();
    spot_on(&mut harness);
    let through = harness.state().record.count();
    let reading = PickerReading {
        through,
        mode: SPOT_PICKER,
        region: DEFAULT_AREA,
        tool: None,
        frame: None,
    };
    let reading = Some(reading);
    harness.state().queue(Event::Picker { through, reading });
    harness.run();
    harness
}

/// The picker on the photo, the area that takes its presses.
fn picker_area(harness: &Harness<'_, Bench>) -> egui::Rect {
    let node = harness.get_by(|node| node.role() == Role::Group && node.value().is_some());
    node.rect()
}

/// The pointer egui was given in the last frame: its shape and its image.
fn shown(harness: &Harness<'_, Bench>) -> (egui::CursorIcon, Option<egui::CustomCursorImage>) {
    let platform = &harness.output().platform_output;
    (platform.cursor_icon, platform.cursor_image.clone())
}

/// Where the overlay drew White Balance's picker badge in the last frame, within the photo
/// area round `pointer`: none where the pointer's image carries it. Its box, not the
/// texture, which holds the mark's overhang past the box too.
fn overlay_badge(harness: &Harness<'_, Bench>, pointer: egui::Pos2) -> Option<egui::Rect> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    let near = egui::Rect::from_center_size(pointer, egui::vec2(200.0, 200.0));
    (harness.output().shapes.iter()).find_map(|clipped| match &clipped.shape {
        egui::Shape::Mesh(mesh) => {
            let name = &textures.meta(mesh.texture_id)?.name;
            let bounds = mesh.calc_bounds();
            let overhang = apertrust_ui::Icon::PickWhiteBalance.overhang();
            let boxed =
                egui::Rect::from_min_size(bounds.min, bounds.size() * 24.0 / (24.0 + overhang));
            (name.starts_with("icon pick-white-balance ") && near.contains_rect(bounds))
                .then_some(boxed)
        }
        _ => None,
    })
}

/// A picker on, through the app's real frame on Windows and Wayland: over the photo its
/// icon pointer as egui's image, its box, `Crosshair` its fallback, no badge from the
/// overlay and nothing for the Mac's route; elsewhere no image; while an area is drawn the
/// crosshair alone as the image and no badge; with A held the hands, art on Windows alone,
/// and no badge.
#[test]
fn a_picker_s_icon_is_its_pointer_on_windows_and_linux() {
    // Step 1's 32 pixels on Windows, whatever its pointer size; 24 on Wayland.
    for (os, size, wayland, canvas) in [
        (OperatingSystem::Windows, 48.0, false, 32),
        (OperatingSystem::Nix, 24.0, true, 24),
    ] {
        let mut harness = picking(os, &[], size, wayland);
        let area = picker_area(&harness);
        let at = area.center();
        assert_eq!(
            pointer_at(&mut harness, at),
            egui::CursorIcon::Crosshair,
            "{os:?}"
        );
        let image = shown(&harness).1.expect("the picker's icon pointer");
        let image_of_icon = image.clone();
        assert_eq!(image.size, [canvas, canvas], "{os:?}");
        assert_eq!(overlay_badge(&harness, at), None, "{os:?}");
        assert_eq!(harness.state().stand.take_sharp(), [], "{os:?}");

        // Off the photo, over the Toolbar: no image.
        let off = egui::pos2(area.center().x, 4.0);
        pointer_at(&mut harness, off);
        assert!(shown(&harness).1.is_none(), "{os:?}");

        // An area drawn: the crosshair alone, no badge.
        harness.hover_at(at);
        harness.run();
        harness.drag_at(at);
        harness.run();
        let to = at + egui::vec2(60.0, 40.0);
        harness.hover_at(to);
        harness.run();
        let (icon, image) = shown(&harness);
        assert_eq!(icon, egui::CursorIcon::Crosshair, "{os:?}");
        let crosshair = image.expect("the crosshair");
        assert_eq!(crosshair.size, [canvas, canvas], "{os:?}");
        assert_ne!(crosshair.rgba, image_of_icon.rgba, "{os:?}");
        assert_eq!(overlay_badge(&harness, to), None, "{os:?}");
        harness.drop_at(to);
        harness.run();

        // A held over the photo at 100 %, where it can move: the hands, the badge gone.
        harness.state_mut().shell.zoom.zoomed = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
        harness.hover_at(at);
        harness.key_down(egui::Key::A);
        harness.run();
        harness.run();
        let (icon, hand) = shown(&harness);
        assert_eq!(icon, egui::CursorIcon::Grab, "{os:?}");
        assert_eq!(hand.is_some(), os == OperatingSystem::Windows, "{os:?}");
        assert_eq!(overlay_badge(&harness, at), None, "{os:?}");
        harness.key_up(egui::Key::A);
        harness.run();
    }
}

/// In Touch mode, where a finger has no pointer to carry it, the picker's badge is the
/// overlay's on Wayland too: the pointer's image the crosshair alone, its box with no
/// badged canvas.
#[test]
fn in_touch_mode_the_overlay_draws_the_picker_s_badge() {
    let mut harness = picking(OperatingSystem::Nix, &["interface.mode=touch"], 24.0, true);
    assert_eq!(api::env(&harness.ctx).platform, Platform::Wayland);
    let at = picker_area(&harness).center();
    assert_eq!(pointer_at(&mut harness, at), egui::CursorIcon::Crosshair);
    let image = shown(&harness).1.expect("the crosshair");
    assert_eq!(image.size, [24, 24]);
    assert!(overlay_badge(&harness, at).is_some());
}

/// Where no image can carry the badge, with art off, the system crosshair and the overlay's
/// badge, half the system pointer's box across and as far from the hotspot, in the frame's
/// points, at boxes of 24 and 48 and at Interface size 100 % and 200 %: the badge follows
/// the pointer's size and never Interface size.
#[test]
fn with_no_image_the_overlay_s_badge_follows_the_system_pointer() {
    for (os, given) in [
        (
            OperatingSystem::Mac,
            &["interface.system_pointers=true"][..],
        ),
        (
            OperatingSystem::Nix,
            &["interface.system_pointers=true"][..],
        ),
    ] {
        for size in [24.0, 48.0] {
            for zoom in [1.0, 2.0] {
                let mut harness = picking(os, given, size, os == OperatingSystem::Nix);
                harness.ctx.set_zoom_factor(zoom);
                harness.run();
                let at = picker_area(&harness).center();
                let icon = pointer_at(&mut harness, at);
                let case = format!("{os:?} {size} {zoom}");
                assert_eq!(icon, egui::CursorIcon::Crosshair, "{case}");
                assert!(shown(&harness).1.is_none(), "{case}");
                assert_eq!(harness.state().stand.take_sharp(), [], "{case}");
                let badge = overlay_badge(&harness, at).expect("the overlay's badge");
                let half = size / 2.0 / zoom;
                assert!((badge.width() - half).abs() < 0.5, "{case}: {badge:?}");
                let offset = badge.min - at;
                assert!((offset.x - half).abs() < 1.0, "{case}: {offset:?}");
                assert!((offset.y - half).abs() < 1.0, "{case}: {offset:?}");
            }
        }
    }
}

/// The Mac's route, through the app's real frame: over the photo with a picker on, egui gets
/// `Crosshair` and no image, and the platform the picker's icon pointer at 1x and 2x every
/// frame, and no badge from the overlay; off the photo, where egui's shape changes, nothing more;
/// back on, the art again; and art turned off while the pointer stays, egui's shape the
/// same, the pointer released once, the overlay's badge back.
#[test]
fn the_mac_hands_its_art_to_the_system_and_releases_it() {
    let mut harness = picking(OperatingSystem::Mac, &[], 24.0, false);
    let ctx = harness.ctx.clone();
    let area = picker_area(&harness);
    let at = area.center();
    let set = |harness: &Harness<'_, Bench>| {
        let sharp = harness.state().stand.take_sharp();
        assert!(!sharp.is_empty());
        for each in &sharp {
            let Sharp::Set { one, two } = each else {
                panic!("{sharp:?}");
            };
            assert_eq!((one.size, two.size), ([24, 24], [48, 48]));
            // (1, 22) of the 24 units, on a whole pixel each: the 2x one twice the 1x one, the
            // system taking the 1x hotspot in points.
            assert_eq!(one.hotspot, [1, 22]);
            assert_eq!(two.hotspot, one.hotspot.map(|at| 2 * at));
        }
    };
    harness.state().stand.take_sharp();
    assert_eq!(pointer_at(&mut harness, at), egui::CursorIcon::Crosshair);
    assert!(shown(&harness).1.is_none());
    assert_eq!(overlay_badge(&harness, at), None);
    set(&harness);
    harness.run();
    set(&harness);

    let off = egui::pos2(area.center().x, 4.0);
    pointer_at(&mut harness, off);
    assert_eq!(harness.state().stand.take_sharp(), []);
    assert_eq!(pointer_at(&mut harness, at), egui::CursorIcon::Crosshair);
    set(&harness);

    let art_off = Settings {
        system_pointers: true,
        ..Settings::default()
    };
    harness.state_mut().shell.follow(&art_off, &ctx);
    harness.run();
    assert_eq!(shown(&harness), (egui::CursorIcon::Crosshair, None));
    assert_eq!(harness.state().stand.take_sharp(), [Sharp::Release]);
    assert!(overlay_badge(&harness, at).is_some());
    harness.run();
    assert_eq!(harness.state().stand.take_sharp(), []);
}
