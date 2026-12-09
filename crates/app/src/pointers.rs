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
//! pointers are drawn from, set as the window's context is made and made again from the
//! system's own pointer, read at the main window's first frame, as it gains the focus, as
//! its display's scale changes and as Linux's settings portal answers, and the call that
//! closes each frame's.
//!
//! The environment holds the platform's default size and colours until the system's
//! pointer is read ([`Platform::system_pointer`](crate::platform::Platform)), and whether
//! Apertrust may draw art at all, which `interface.system_pointers` and `--safe-mode` both
//! turn off, as does a style of the system's it cannot paint, Windows' Inverted and Black.
//!
//! On the Mac the frame's art goes to the system through `apertrust-display` rather than
//! egui ([`Sharp`]; `docs/gui.md`, The Mac's route).

use std::time::Duration;

use apertrust_display::pointer::SystemPointer;
use apertrust_ui::pointer::{self, Palette, Platform, PointerEnv, PointerImage, Resolved};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{self, Color32, CursorIcon, Id};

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

/// How long after a read whose portal answer is pending the system's pointer is read again
/// for it.
const PENDING: Duration = Duration::from_millis(100);

/// What a window's environment is made from besides its platform and its scale, kept with
/// its context.
#[derive(Clone, PartialEq, Debug)]
struct Source {
    /// Whether it is the main window's, the one that reads the system's pointer and logs.
    main: bool,
    /// Whether art is allowed: neither `interface.system_pointers` nor `--safe-mode`.
    allowed: bool,
    /// The system's pointer as last read, the scale it was read at, and egui's time then.
    read: Option<(SystemPointer, f32)>,
    read_at: f64,
    /// Whether the window had the focus as its last frame ended.
    focused: bool,
}

/// Makes the main window's pointer environment, as the window's context is prepared: its
/// platform, and at its display's native scale where it is known, 1 before.
pub(crate) fn install(ctx: &egui::Context, art: bool) {
    let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
    keep(
        ctx,
        Source {
            main: true,
            allowed: art,
            read: None,
            read_at: 0.0,
            focused: true,
        },
    );
    pointer::set_env(ctx, PointerEnv::new(platform(ctx.os()), scale, art));
}

/// Allows or forbids Apertrust's own pointers in `ctx`'s environment, as Settings or the
/// file changes `interface.system_pointers`.
pub(crate) fn allow_art(ctx: &egui::Context, art: bool) {
    keep(
        ctx,
        Source {
            allowed: art,
            ..source(ctx)
        },
    );
    let env = pointer::env(ctx);
    refresh(ctx, env.platform, env.scale);
}

/// Tells `ctx`'s environment its window is on Wayland, known only once a window is up.
pub(crate) fn wayland(ctx: &egui::Context) {
    let env = pointer::env(ctx);
    if env.platform == Platform::X11 {
        refresh(ctx, Platform::Wayland, env.scale);
    }
}

/// A hosted window's context given the main window's environment and the system's pointer
/// it was made from, as it is made; whether art is allowed follows the main window's
/// afterwards ([`follow_art`]), the rest staying as the window opened with it but for its
/// scale.
pub(crate) fn inherit(ctx: &egui::Context, from: &egui::Context) {
    keep(
        ctx,
        Source {
            main: false,
            ..source(from)
        },
    );
    pointer::set_env(ctx, pointer::env(from));
}

/// Gives `ctx`, a hosted window's, the main window's `from` whether art is allowed, as
/// `interface.system_pointers` changes it while the window is open.
pub(crate) fn follow_art(ctx: &egui::Context, from: &egui::Context) {
    let allowed = source(from).allowed;
    if source(ctx).allowed != allowed {
        allow_art(ctx, allowed);
    }
}

/// Closes a frame of `ctx`, once every widget has drawn and before egui's output is
/// handled: the main window reads the system's pointer again through `read` at its first
/// frame, as it gains the focus, as its display's scale changes (unknown as the context is
/// made, and another on another monitor) and, while Linux's settings portal is to answer,
/// [`PENDING`] after the last read, each frame until then asking for a repaint at its end;
/// a hosted window, with no `read`, keeps the main window's. The environment is made again
/// at the scale; then what its widgets asked for is settled ([`pointer::finish`]), and what
/// the Mac's route is to do with it returned ([`route`]).
pub(crate) fn finish(
    ctx: &egui::Context,
    read: Option<&mut dyn FnMut(f32) -> SystemPointer>,
) -> Option<Sharp> {
    follow(ctx, read);
    let resolved = pointer::finish(ctx);
    route(ctx, &resolved)
}

impl crate::App {
    /// Closes the main window's frame's pointer ([`finish`]), the system's pointer read
    /// through the platform, and hands the platform what the Mac's route is to do with it.
    pub(crate) fn finish_pointer(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let platform = &mut self.platform;
        let sharp = finish(
            ctx,
            Some(&mut |scale| platform.system_pointer(frame, scale)),
        );
        if let Some(sharp) = sharp {
            self.platform.sharp_pointer(frame, &sharp);
        }
    }
}

/// What the Mac's route does with a frame's pointer (`docs/gui.md`, The Mac's route),
/// through `apertrust_display::pointer`.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Sharp {
    /// Sets the art, its image at 1x and at 2x, as every frame it shows.
    Set {
        one: PointerImage,
        two: PointerImage,
    },
    /// Gives the pointer back to winit's shape, the frame the art stops.
    Release,
}

/// What the Mac's route does with `resolved`, `ctx`'s frame's: sets the art wherever it has
/// its 2x image, which only the Mac's has, a frame more asked for where egui's shape is new,
/// since winit then sets its own after this frame; releases it the frame it stops while
/// egui's shape stays the one it showed over, which winit would not set again; and else
/// nothing, a new shape of egui's setting itself.
fn route(ctx: &egui::Context, resolved: &Resolved) -> Option<Sharp> {
    let routed = ctx.data_mut(|data| data.remove_temp::<CursorIcon>(routed_id()));
    if let (Some(one), Some(two), Some(icon)) = (&resolved.image, &resolved.image_2x, resolved.icon)
    {
        if routed != Some(icon) {
            ctx.request_repaint();
        }
        ctx.data_mut(|data| data.insert_temp(routed_id(), icon));
        return Some(Sharp::Set {
            one: one.clone(),
            two: two.clone(),
        });
    }
    let shown = ctx.output(|output| output.cursor_icon);
    (routed == Some(shown)).then_some(Sharp::Release)
}

fn routed_id() -> Id {
    Id::unique("apertrust pointer routed")
}

/// Reads the system's pointer again where [`finish`] says, and makes `ctx`'s environment
/// again then, keeping its platform and whether art is allowed.
fn follow(ctx: &egui::Context, read: Option<&mut dyn FnMut(f32) -> SystemPointer>) {
    let env = pointer::env(ctx);
    let scale = ctx.native_pixels_per_point().unwrap_or(env.scale);
    let (focused, now) = ctx.input(|i| (i.focused, i.time));
    let mut source = source(ctx);
    let pending = source
        .read
        .as_ref()
        .is_some_and(|(system, _)| system.pending);
    let answered = pending && now - source.read_at >= PENDING.as_secs_f64();
    let due =
        source.read.is_none() || (focused && !source.focused) || scale != env.scale || answered;
    source.focused = focused;
    let reads = read.is_some();
    if due && let Some(read) = read {
        source.read = Some((read(scale), scale));
        source.read_at = now;
    }
    // Any frame meets egui's delayed repaint, so each one asks again for the rest of the wait.
    if reads
        && let Some((system, _)) = &source.read
        && system.pending
    {
        let waited = Duration::from_secs_f64((now - source.read_at).max(0.0));
        ctx.request_repaint_after(PENDING.saturating_sub(waited));
    }
    keep(ctx, source);
    if due {
        refresh(ctx, env.platform, scale);
    }
}

/// Makes `ctx`'s environment again for `platform` at `scale` from what it keeps, logging
/// the change under `-d settings` where the main window read the system's pointer.
fn refresh(ctx: &egui::Context, platform: Platform, scale: f32) {
    let source = source(ctx);
    let env = environment(platform, scale, &source);
    if env == pointer::env(ctx) {
        return;
    }
    if let Some((system, at)) = &source.read
        && source.main
    {
        tracing::debug!(target: "settings", "{}", describe(&env, system, *at));
    }
    pointer::set_env(ctx, env);
}

/// The environment of `platform` at `scale` from `source`: the platform's defaults, made
/// from the system's pointer where it was read (`docs/gui.md`, The pointer's size and
/// Pointer art). The box is the system's, its pixels following the scale, but on the Mac,
/// in points, and on Windows, step 1's box at the scale, which Windows enlarges by its
/// pointer size itself, its own box, `CursorBaseSize` at the scale, kept as the one it draws
/// in for the overlay's badge; the palette the arrow's colours, else the platform's default, its
/// shadow Windows' setting, the one platform that adds none to a custom pointer, and none
/// elsewhere; art off where the style cannot be painted.
fn environment(platform: Platform, scale: f32, source: &Source) -> PointerEnv {
    let default = PointerEnv::new(platform, scale, source.allowed);
    let Some((system, at)) = &source.read else {
        return default;
    };
    let size = match platform {
        Platform::Mac => system.size,
        Platform::Wayland | Platform::X11 if *at > 0.0 => system.size / at * scale,
        Platform::Windows | Platform::Wayland | Platform::X11 | Platform::None => default.size,
    };
    let drawn = match platform {
        Platform::Windows if *at > 0.0 => Some(system.size / at * scale),
        Platform::Mac | Platform::Windows | Platform::Wayland | Platform::X11 | Platform::None => {
            None
        }
    };
    let rgba = |[r, g, b, a]: [u8; 4]| Color32::from_rgba_unmultiplied(r, g, b, a);
    let (fill, outline) = system.colours.map_or(
        (default.palette.fill, default.palette.outline),
        |(fill, outline)| (rgba(fill), rgba(outline)),
    );
    PointerEnv {
        size,
        drawn,
        palette: Palette {
            fill,
            outline,
            shadow: system.shadow.unwrap_or(false),
        },
        art: source.allowed && system.reproducible,
        ..default
    }
}

/// The `-d settings` line for `env`, made from `system` read at `at`:
/// `pointer: Wayland, 24 logical from portal, scale 1.25, box 30 px, fill #000000 outline
/// #FFFFFF, no shadow, art`.
fn describe(env: &PointerEnv, system: &SystemPointer, at: f32) -> String {
    let (size, unit) = match env.platform {
        Platform::Mac => (system.size, "pt"),
        Platform::Windows | Platform::Wayland | Platform::X11 | Platform::None => {
            (system.size / at, "px")
        }
    };
    let hex = |colour: Color32| format!("#{:02X}{:02X}{:02X}", colour.r(), colour.g(), colour.b());
    format!(
        "pointer: {:?}, {size} logical from {}, scale {}, box {} {unit}, fill {} outline {}{}, {}, {}",
        env.platform,
        system.source,
        env.scale,
        env.size,
        hex(env.palette.fill),
        hex(env.palette.outline),
        if system.colours.is_some() {
            ""
        } else {
            " (default)"
        },
        if env.palette.shadow {
            "shadow"
        } else {
            "no shadow"
        },
        if env.art { "art" } else { "no art" },
    )
}

/// What `ctx`'s environment is made from; where nothing was kept, not the main window's,
/// whether its environment allows art and nothing read.
fn source(ctx: &egui::Context) -> Source {
    ctx.data(|data| data.get_temp::<Source>(source_id()))
        .unwrap_or_else(|| Source {
            main: false,
            allowed: pointer::env(ctx).art,
            read: None,
            read_at: 0.0,
            focused: true,
        })
}

fn keep(ctx: &egui::Context, source: Source) {
    ctx.data_mut(|data| data.insert_temp(source_id(), source));
}

fn source_id() -> Id {
    Id::unique("apertrust pointer source")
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
            frame_at(&ctx, scale, None);
            let env = pointer::env(&ctx);
            assert_eq!(
                env,
                PointerEnv::new(Platform::Wayland, scale, false),
                "{scale}"
            );
        }
    }

    /// Runs a frame of `ctx` at `scale`, the system's pointer read as `read` gives it, a
    /// hosted window's with none.
    fn frame_at(
        ctx: &egui::Context,
        scale: f32,
        mut read: Option<&mut dyn FnMut(f32) -> SystemPointer>,
    ) {
        let mut input = egui::RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);
        ctx.run_ui(input, |ui| {
            let _ = match &mut read {
                Some(read) => finish(ui.ctx(), Some(&mut **read)),
                None => finish(ui.ctx(), None),
            };
        })
        .textures_delta
        .clear();
    }

    /// Wayland's 24 logical pixels from the portal at 1.25, black in white.
    fn portal() -> SystemPointer {
        SystemPointer {
            size: 30.0,
            source: "portal",
            colours: Some(([0, 0, 0, 255], [255, 255, 255, 255])),
            shadow: None,
            reproducible: true,
            pending: false,
        }
    }

    #[test]
    fn the_log_line_says_what_was_read_and_what_is_drawn() {
        let source = Source {
            main: true,
            allowed: true,
            read: Some((portal(), 1.25)),
            read_at: 0.0,
            focused: true,
        };
        let env = environment(Platform::Wayland, 1.25, &source);
        assert_eq!(
            describe(&env, &portal(), 1.25),
            "pointer: Wayland, 24 logical from portal, scale 1.25, box 30 px, \
             fill #000000 outline #FFFFFF, no shadow, art"
        );
        let unread = SystemPointer {
            colours: None,
            shadow: Some(true),
            reproducible: false,
            source: "CursorBaseSize",
            size: 72.0,
            pending: false,
        };
        let source = Source {
            read: Some((unread.clone(), 1.5)),
            ..source
        };
        let env = environment(Platform::Windows, 1.5, &source);
        assert_eq!(
            describe(&env, &unread, 1.5),
            "pointer: Windows, 48 logical from CursorBaseSize, scale 1.5, box 48 px, \
             fill #FFFFFF outline #000000 (default), shadow, no art"
        );
    }

    /// Linux's settings portal still to answer: the read asks for a repaint within
    /// [`PENDING`], a frame before it reads nothing and asks again, the first frame after it
    /// reads again with no input and takes the answer, and a read with nothing pending asks
    /// for none.
    #[test]
    fn a_pending_read_is_read_again_after_its_wait() {
        let ctx = egui::Context::default();
        install(&ctx, true);
        let mut reads = 0;
        let mut frame = |time: f64, scale: f32, answer: SystemPointer| {
            let mut input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(scale);
            let mut read = |_| {
                reads += 1;
                answer.clone()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let _ = finish(ui.ctx(), Some(&mut read));
            });
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        let pending = SystemPointer {
            pending: true,
            ..portal()
        };
        let answer = SystemPointer {
            size: 60.0,
            ..portal()
        };
        // egui's own first two frames ask for another.
        frame(9.0, 1.0, portal());
        frame(9.1, 1.0, portal());
        assert!(frame(9.5, 1.0, portal()) > PENDING, "a quiet frame");
        // A new scale reads, the portal still to answer, and a frame before the wait is up,
        // which meets the repaint asked for, asks again.
        assert!(frame(10.0, 2.0, pending) <= PENDING);
        assert!(frame(10.05, 2.0, answer.clone()) <= PENDING);
        frame(10.13, 2.0, answer.clone());
        assert!(frame(10.3, 2.0, answer) > PENDING);
        drop(frame);
        assert_eq!(reads, 3);
        let read = source(&ctx).read.map(|(system, _)| system.size);
        assert_eq!(read, Some(60.0));
    }

    /// A hosted window keeps the main window's read, its box following its own scale, and
    /// reads nothing itself.
    #[test]
    fn a_hosted_window_keeps_the_main_window_s_read_at_its_scale() {
        let (main, hosted) = (egui::Context::default(), egui::Context::default());
        pointer::set_env(&main, PointerEnv::new(Platform::Wayland, 1.25, true));
        frame_at(&main, 1.25, Some(&mut |_| portal()));
        inherit(&hosted, &main);
        frame_at(&hosted, 2.0, None);
        let env = pointer::env(&hosted);
        assert_eq!((env.scale, env.size), (2.0, 48.0));
        assert_eq!(env.palette, pointer::env(&main).palette);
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
