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

//! The app's end of pointers (decision 130, `docs/gui.md`, Pointers): what each window's
//! pointers are drawn from, set as the window's context is made, its scale following the
//! display's, and the call that closes each frame's.
//!
//! The environment holds the platform's default size and colours until the system's own
//! pointer is read, and whether Apertrust may draw art at all, which
//! `interface.system_pointers` and `--safe-mode` both turn off.

use apertrust_ui::pointer::{self, Platform, PointerEnv};
use eframe::egui;
use eframe::egui::os::OperatingSystem;

/// Whether Apertrust may draw its own pointers: not where `interface.system_pointers` says
/// the system's shapes alone, nor under `--safe-mode`.
pub(crate) fn art(system_pointers: bool, safe_mode: bool) -> bool {
    !(system_pointers || safe_mode)
}

/// The windowing system of `os`, X11 for Linux until [`wayland`] says otherwise, and none
/// where the app draws no pointer of its own.
fn platform(os: OperatingSystem) -> Platform {
    match os {
        OperatingSystem::Mac => Platform::Mac,
        OperatingSystem::Windows => Platform::Windows,
        OperatingSystem::Nix => Platform::X11,
        OperatingSystem::Android | OperatingSystem::IOS | OperatingSystem::Unknown => {
            Platform::None
        }
    }
}

/// Makes the main window's pointer environment, as the window's context is prepared: its
/// platform, and at its display's native scale where it is known, 1 before.
pub(crate) fn install(ctx: &egui::Context, art: bool) {
    let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
    pointer::set_env(ctx, PointerEnv::new(platform(ctx.os()), scale, art));
}

/// Allows or forbids Apertrust's own pointers in `ctx`'s environment, as Settings or the
/// file changes `interface.system_pointers`.
pub(crate) fn allow_art(ctx: &egui::Context, art: bool) {
    pointer::set_env(
        ctx,
        PointerEnv {
            art,
            ..pointer::env(ctx)
        },
    );
}

/// Tells `ctx`'s environment its window is on Wayland, known only once a window is up.
pub(crate) fn wayland(ctx: &egui::Context) {
    let env = pointer::env(ctx);
    if env.platform == Platform::X11 {
        pointer::set_env(ctx, PointerEnv::new(Platform::Wayland, env.scale, env.art));
    }
}

/// A hosted window's context given the main window's environment, as it is made; whether
/// art is allowed follows the main window's afterwards ([`follow_art`]), the rest staying
/// as the window opened with it.
pub(crate) fn inherit(ctx: &egui::Context, from: &egui::Context) {
    pointer::set_env(ctx, pointer::env(from));
}

/// Gives `ctx`, a hosted window's, the main window's `from` whether art is allowed, as
/// `interface.system_pointers` changes it while the window is open.
pub(crate) fn follow_art(ctx: &egui::Context, from: &egui::Context) {
    let art = pointer::env(from).art;
    if pointer::env(ctx).art != art {
        allow_art(ctx, art);
    }
}

/// Closes a frame of `ctx`, once every widget has drawn and before egui's output is
/// handled: the environment takes the display's scale where it has changed (unknown as the
/// context is made, and another on another monitor), then what its widgets asked for is
/// settled ([`pointer::finish`]).
pub(crate) fn finish(ctx: &egui::Context) {
    follow_scale(ctx);
    let _ = pointer::finish(ctx);
}

/// Gives `ctx`'s environment its display's native scale, keeping its platform and whether
/// art is allowed, where egui knows the scale and it differs.
fn follow_scale(ctx: &egui::Context) {
    let Some(scale) = ctx.native_pixels_per_point() else {
        return;
    };
    let env = pointer::env(ctx);
    if env.scale != scale {
        pointer::set_env(ctx, PointerEnv::new(env.platform, scale, env.art));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_is_off_for_the_setting_and_for_safe_mode() {
        assert!(art(false, false));
        assert!(!art(true, false));
        assert!(!art(false, true));
        assert!(!art(true, true));
    }

    #[test]
    fn each_operating_system_has_its_platform() {
        assert_eq!(platform(OperatingSystem::Mac), Platform::Mac);
        assert_eq!(platform(OperatingSystem::Windows), Platform::Windows);
        assert_eq!(platform(OperatingSystem::Nix), Platform::X11);
        assert_eq!(platform(OperatingSystem::Android), Platform::None);
    }

    #[test]
    fn a_frame_takes_its_display_s_scale_and_keeps_the_rest() {
        let ctx = egui::Context::default();
        pointer::set_env(&ctx, PointerEnv::new(Platform::Wayland, 1.0, false));
        for scale in [2.0, 1.5] {
            let mut input = egui::RawInput::default();
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(scale);
            ctx.run_ui(input, |ui| finish(ui.ctx()))
                .textures_delta
                .clear();
            let env = pointer::env(&ctx);
            assert_eq!(
                env,
                PointerEnv::new(Platform::Wayland, scale, false),
                "{scale}"
            );
        }
    }

    #[test]
    fn a_hosted_window_follows_whether_art_is_allowed_and_keeps_the_rest() {
        let (main, hosted) = (egui::Context::default(), egui::Context::default());
        pointer::set_env(&main, PointerEnv::new(Platform::Windows, 1.0, true));
        inherit(&hosted, &main);
        allow_art(&main, false);
        follow_art(&hosted, &main);
        let env = pointer::env(&hosted);
        assert!(!env.art);
        assert_eq!(env.platform, Platform::Windows);
        allow_art(&main, true);
        follow_art(&hosted, &main);
        assert!(pointer::env(&hosted).art);
    }

    #[test]
    fn wayland_changes_a_linux_environment_alone() {
        let ctx = egui::Context::default();
        pointer::set_env(&ctx, PointerEnv::new(Platform::X11, 2.0, true));
        wayland(&ctx);
        let env = pointer::env(&ctx);
        assert_eq!((env.platform, env.scale), (Platform::Wayland, 2.0));
        let other = egui::Context::default();
        pointer::set_env(&other, PointerEnv::new(Platform::Windows, 1.0, true));
        wayland(&other);
        assert_eq!(pointer::env(&other).platform, Platform::Windows);
    }
}
