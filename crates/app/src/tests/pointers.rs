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
//! from, as `interface.system_pointers` and `--safe-mode` set it, and the frame's end.

use apertrust_ui::pointer::{self as api, Platform, Pointer};
use apertrust_ui::testing::harness;

use super::benches::parts;
use super::*;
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

/// Pan's hands through the app's real frame, over a photo at 100 %: on a Windows environment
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
        api::set_env(&harness.ctx, env);
        let shell = &mut harness.state_mut().shell;
        shell.cursors.mode.choose(cursors::Cursor::PAN);
        shell.zoom.zoomed = zoomed;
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
