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

//! The main window (decision 39; `docs/gui.md`, The window frame and menus): its size and
//! place, its frame and the title bar the Toolbar is.
//!
//! - **Its size and place** ([`window`], [`place`], [`reshape`], [`start_placement`]):
//!   as it last stood, on a monitor still there ([`Monitor`], [`on_screen`], [`Spot`]),
//!   never under its least size ([`WINDOW_MIN`], [`WindowMin`]), the start window's or the
//!   main window's; its title ([`window_title`], decision 89) and icon ([`icon`]).
//! - **Its frame:** on macOS the Toolbar is the title bar ([`OWN_TITLE_BAR`]); on Windows
//!   and Linux the Toolbar draws the caption buttons and the window resizes from bands
//!   inside its edges ([`CAPTION_BUTTONS`], [`RESIZE_BAND`], [`resize_press`]), unless the
//!   system's title bar is chosen. What the Toolbar's empty areas ask of the window
//!   ([`TitleBar`]) runs after the frame through the platform ([`WindowControl`],
//!   [`System`], [`run_title_bar`]). On Windows the system answers for the title bar
//!   itself from the map each frame publishes ([`hit_map`]), egui's bands then giving way,
//!   and the maximise button's pointer comes back to egui ([`CaptionPointer`]).
//! - **Its input under a modal dialog** ([`under_modal`], [`reaches_under_modal`]) and after
//!   a move handed to the system ([`release_after_drag`]).
//! - **The photo area's size** held while the window resizes ([`Bounds`]).

use std::path::Path;
use std::time::Instant;

use apertrust_display::{CaptionEvent, DoubleClick, HitMap, PixelRect, WindowButtons};
use apertrust_ui::Theme;
use apertrust_ui::components::{CaptionStyle, HitAreas};
use apertrust_ui::pointer::{self, Pointer, Resize};
use eframe::egui::{self, os::OperatingSystem};
use eframe::egui_wgpu;

use crate::{dialog_host, instance, platform, settings, start};

/// The app's name, never translated: the window's title, Apertrust Nightly for a
/// development build. On macOS the app menu's comes from `Info.plist`, which the build
/// embeds in the binary (`build.rs`).
pub(crate) const APP_NAME: &str = apertrust_base::program!().app_name();
/// The app's id, its desktop file's name on Linux, where a Wayland compositor finds the
/// window's icon and name through it (packaging/linux); a development build's ends in
/// `.Nightly`.
const APP_ID: &str = apertrust_base::program!().app_id();

/// The smallest size the shell takes, in logical pixels; its size at first start is
/// `window.size`'s default. The width grows where the Toolbar needs more ([`window_min`]).
const WINDOW_MIN: [f32; 2] = [960.0, 600.0];

/// The main window's least inner size, in logical pixels: [`WINDOW_MIN`], wider where the
/// Toolbar's least width, `least` points at the interface size `zoom`, needs more, so it
/// never folds a part or loses its empty panel (decision 92, `Toolbar::least_width`).
pub(crate) fn window_min(least: Option<f32>, zoom: f32) -> [f32; 2] {
    let width = least.map_or(0.0, |least| (least * zoom).ceil());
    [WINDOW_MIN[0].max(width), WINDOW_MIN[1]]
}

/// The PCI vendor id of NVIDIA's adapters, as wgpu's `AdapterInfo::vendor` gives it.
const NVIDIA: u32 = 0x10de;

/// The present mode the main window takes in place of egui-wgpu's FIFO, where it needs
/// one: on Wayland, drawn by an adapter of `vendor` NVIDIA's, Mailbox where the surface has
/// it (wgpu's `AutoNoVsync` falls back to FIFO where it has neither it nor Immediate).
/// NVIDIA's Vulkan driver gives each FIFO frame a commit-timing target and a FIFO barrier,
/// and after the window has gone undrawn for a while, covered or with the screen blanked,
/// it sets that target minutes ahead: the compositor holds the frame, and with it the frame
/// callback winit waits for before its next `RedrawRequested`, so the window stops drawing
/// until killed (#774). Mailbox frames carry neither, and winit still paces the window's
/// frames by the frame callback.
pub(crate) fn present_mode(wayland: bool, vendor: u32) -> Option<egui_wgpu::wgpu::PresentMode> {
    (wayland && vendor == NVIDIA).then_some(egui_wgpu::wgpu::PresentMode::AutoNoVsync)
}

/// The inner size, in logical pixels, a main window `inner` large is given as its least
/// size becomes `least`: as wide as that where it is narrower, its height kept; None where
/// it is wide enough, so it is never made smaller.
fn widened(inner: [f32; 2], least: [f32; 2]) -> Option<[f32; 2]> {
    (inner[0] < least[0]).then_some([least[0], inner[1]])
}

/// The main window's least size as last set, in logical pixels ([`window_min`]), and
/// whether its width is still to be checked against it ([`widened`]): X11 and Wayland
/// never resize a window to a new least size themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WindowMin {
    least: Option<[f32; 2]>,
    unchecked: bool,
}

impl WindowMin {
    /// Takes `least` as the least size; whether it changed, to be set on the window again,
    /// its width then checked.
    pub(crate) fn set(&mut self, least: [f32; 2]) -> bool {
        let changed = self.least.replace(least) != Some(least);
        self.unchecked |= changed;
        changed
    }

    /// The size a window `inner` large is widened to as its width is checked, once: never
    /// before it shows or while it still has the start window's size (`settling`), nor while
    /// it is maximised or full screen or about to be (`whole`), whose sizes are not its own,
    /// the check then left for a later frame.
    pub(crate) fn check(
        &mut self,
        inner: [f32; 2],
        settling: bool,
        whole: bool,
    ) -> Option<[f32; 2]> {
        if !self.unchecked || settling || whole {
            return None;
        }
        self.unchecked = false;
        widened(inner, self.least?)
    }
}

/// On macOS and Windows the window is moved where it was once it exists ([`place`]), and
/// only then maximised, since moving resets it, as egui-winit's `WindowSettings` does for
/// eframe's own persistence; Linux's window managers place it from the builder.
const PLACE_AFTER_CREATION: bool = cfg!(any(target_os = "macos", target_os = "windows"));

/// macOS's zoom is not maximising: egui reads it only when the window opens, so settings
/// neither follow nor restore it there, and the window opens at its last size.
pub(crate) const MAXIMISES: bool = !cfg!(target_os = "macos");

/// The Toolbar is the window's title bar (`docs/gui.md`, The window frame and menus;
/// decision 39). On macOS, built: the content runs to the window's top edge under a title
/// bar that is neither drawn nor titled, and the traffic lights sit in the Toolbar. On
/// Windows and Linux, see [`CAPTION_BUTTONS`].
pub(crate) const OWN_TITLE_BAR: bool = cfg!(target_os = "macos");

/// On Windows and on Linux, X11 and Wayland, the Toolbar is the title bar too, built as
/// decision 39 says: decorations off, so no system draws a title bar; the Toolbar draws
/// minimise, maximise or restore and close at its end, and the window resizes from bands
/// inside its edges ([`RESIZE_BAND`]). Moves, resizes and the window menu are the
/// system's: on Windows winit keeps the styles Aero Snap and Win+arrows need, and the
/// window keeps its shadow ([`frame_shadow`]). Use the system's title bar
/// (`window.system_title_bar`) gives the window the system's decorations back there, at
/// start and live ([`crate::Shell::draws_frame`]).
pub(crate) const CAPTION_BUTTONS: bool = cfg!(any(target_os = "linux", target_os = "windows"));

/// The style of the caption buttons the app draws ([`CAPTION_BUTTONS`]), on the Toolbar,
/// a dialog's frame and the start window's: libadwaita's round ones on Linux, every
/// desktop alike, Windows 11's elsewhere (`docs/gui.md`, Windows' and Linux's frames).
pub(crate) const CAPTION_STYLE: CaptionStyle = if cfg!(target_os = "linux") {
    CaptionStyle::Linux
} else {
    CaptionStyle::Windows
};

/// The width of the bands inside the window's edges that resize it where the app draws
/// its own frame ([`CAPTION_BUTTONS`]), in points; a corner where two meet.
pub(crate) const RESIZE_BAND: f32 = 6.0;

/// The room the Mac's window buttons take where AppKit puts them in its 28-point title
/// bar, in the window system's points, for when they cannot be measured: the zoom
/// button ends about 70 points from the window's edge.
const BUTTONS_ROOM: f32 = 78.0;

/// The desktop Linux runs, as `XDG_CURRENT_DESKTOP` names it ("KDE", "ubuntu:GNOME"); none
/// elsewhere, or where it is not set.
pub(crate) fn linux_desktop() -> Option<String> {
    if cfg!(target_os = "linux") {
        std::env::var("XDG_CURRENT_DESKTOP").ok()
    } else {
        None
    }
}

/// The window's title: the app's name, and where the user data folder `user_data` is
/// another than the platform's, `platform`, compared by canonical path, that folder's name
/// after a dash, "Apertrust — work" (decision 89).
pub(crate) fn window_title(user_data: Option<&Path>, platform: Option<&Path>) -> String {
    let default =
        |folder: &&Path| platform.is_some_and(|platform| instance::same_folder(folder, platform));
    match user_data
        .filter(|folder| !default(folder))
        .and_then(Path::file_name)
    {
        Some(name) => format!("{APP_NAME} — {}", name.to_string_lossy()),
        None => APP_NAME.to_owned(),
    }
}

/// The window as it last stood: its size, its position where the platform lets an app
/// place it (Wayland does not), and maximised or not. Full screen is not restored. The
/// window is created at the interface's scale of 1, so a position in logical pixels is
/// its pixels over its scale factor. Its title is kept where it is not drawn, for
/// Mission Control, the Window menu and screen readers, `title` ([`window_title`]). As the
/// start window (`start`), the size `placement` holds, `start_placement`'s, and neither
/// resized nor maximised. On Windows and Linux it has the system's decorations where
/// `system_title_bar` says (`window.system_title_bar`), none otherwise.
pub(crate) fn window(
    placement: &settings::Window,
    start: bool,
    title: &str,
    system_title_bar: bool,
) -> egui::ViewportBuilder {
    let size = inner_size(placement, start);
    let viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id(APP_ID)
        .with_icon(icon());
    let viewport = if start {
        viewport
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size)
            .with_resizable(false)
            .with_maximize_button(false)
    } else {
        viewport
            .with_inner_size(size)
            .with_min_inner_size(WINDOW_MIN)
            .with_maximized(MAXIMISES && !PLACE_AFTER_CREATION && placement.maximized)
    };
    let viewport = if OWN_TITLE_BAR {
        viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_titlebar_buttons_shown(true)
    } else if CAPTION_BUTTONS {
        viewport.with_decorations(system_title_bar)
    } else {
        viewport
    };
    match placement.position {
        Some(at) => viewport.with_position(egui::Pos2::from(at.pixels) / at.scale_factor),
        None => viewport,
    }
}

/// The inner size, in logical pixels, the window is made at from `placement`: the start
/// window's as it is (`start`), the main window's never under [`WINDOW_MIN`].
fn inner_size(placement: &settings::Window, start: bool) -> [f32; 2] {
    let size = placement
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    if start {
        size
    } else {
        [size[0].max(WINDOW_MIN[0]), size[1].max(WINDOW_MIN[1])]
    }
}

/// The inner size, in logical pixels, the window made at `size` is given once it exists on
/// macOS (`mac`): at most the largest monitor's size in points, the largest width and the
/// largest height taken apart, as eframe caps it as it makes the window; the main window's
/// never under [`WINDOW_MIN`], the start window's as it is (`start`). On macOS a window
/// created at about the screen's visible size came back 20 points smaller (1450 by 848 of
/// 1470 by 868, on a screen of 1470 by 956); setting its size again once it exists keeps
/// it. None elsewhere, where the window keeps the size it is made at, and where no monitor
/// is known.
fn size_on_screen(
    size: [f32; 2],
    start: bool,
    monitors: &[Monitor],
    mac: bool,
) -> Option<[f32; 2]> {
    if !mac || monitors.is_empty() {
        return None;
    }
    let largest = monitors
        .iter()
        .map(|m| m.points().size())
        .fold(egui::Vec2::ZERO, egui::Vec2::max);
    let size = egui::Vec2::from(size).min(largest);
    let size = if start {
        size
    } else {
        size.max(egui::Vec2::from(WINDOW_MIN))
    };
    Some([size.x, size.y])
}

/// Gives the frameless window on Windows the system's drop shadow and border, which winit
/// leaves off without decorations; Windows 11 rounds its corners with them. Elsewhere the
/// system or the compositor draws them.
pub(crate) fn frame_shadow(window: &egui_winit::winit::window::Window) {
    #[cfg(target_os = "windows")]
    {
        use egui_winit::winit::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(true);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

/// The main window's shadow on Wayland as `apertrust-display` draws it (decision 39): the
/// hosted dialogs' card's ([`dialog_host::card_shadow`]) in theme `t`, in its margin, in the
/// window's logical pixels at the interface's `zoom`.
pub(crate) fn window_shadow(t: &Theme, zoom: f32) -> apertrust_display::Shadow {
    let shadow = dialog_host::card_shadow(t);
    apertrust_display::Shadow {
        margin: dialog_host::MARGIN * zoom,
        offset: shadow.offset.map(|offset| f32::from(offset) * zoom),
        blur: f32::from(shadow.blur) * zoom,
        spread: f32::from(shadow.spread) * zoom,
        color: shadow.color.to_array(),
    }
}

/// Moves the new window, not yet shown, where `placement` says, on a monitor that is still
/// there ([`on_screen`]), then maximises it if it was, on macOS and Windows: there winit
/// would place it on the monitor it is created on, with that monitor's scale factor. On
/// macOS it is given its size again first ([`size_on_screen`]), the start window's as
/// `start` says, since one created at about the screen's visible size came back 20 points
/// smaller.
pub(crate) fn place(
    window: &egui_winit::winit::window::Window,
    placement: &settings::Window,
    start: bool,
) {
    use egui_winit::winit::dpi::LogicalSize;
    if !PLACE_AFTER_CREATION {
        return;
    }
    if let Some(position) = placement.position {
        let size = placement
            .size
            .unwrap_or(settings::registry::WINDOW_SIZE.default());
        let monitors = monitors(window);
        if let Some(spot) = on_screen(&position, size, &monitors, cfg!(target_os = "macos")) {
            let inner = inner_size(placement, start);
            let mac = cfg!(target_os = "macos");
            if let Some([width, height]) = size_on_screen(inner, start, &monitors, mac) {
                let size = LogicalSize::new(f64::from(width), f64::from(height));
                let _ = window.request_inner_size(size);
            }
            move_to(window, spot);
        }
    }
    if MAXIMISES && placement.maximized {
        egui_winit::set_maximized(window, true);
    }
}

/// Where the start window stands at the interface's `scale` (`docs/gui.md`, The start
/// window): its size, in logical pixels, centred on `main`, the main window's last normal
/// placement, where that has a position; never maximised.
pub(crate) fn start_placement(main: &settings::Window, scale: f32) -> settings::Window {
    let size = (start::SIZE * scale).round();
    let kept = main
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    let kept = egui::Vec2::from(kept).max(egui::Vec2::from(WINDOW_MIN));
    let position = main.position.map(|at| {
        let offset = (kept - size) / 2.0 * at.scale_factor;
        settings::Position {
            pixels: [
                (at.pixels[0] + offset.x).round(),
                (at.pixels[1] + offset.y).round(),
            ],
            scale_factor: at.scale_factor,
        }
    });
    settings::Window {
        size: Some([size.x, size.y]),
        position,
        maximized: false,
    }
}

/// Gives the window it shows the start window's placement or the main window's, as `start`
/// says: its size, its least and greatest sizes and whether it resizes and maximises;
/// then its place, where `placement` has one on a monitor still there (Wayland places
/// none); and, for the main window, maximised if it was. The size, the resizing, the
/// buttons and the maximising go through `ctx`'s viewport commands, in that order, never
/// to winit directly: on Wayland winit applies a size at once and sends no `Resized`, so
/// eframe would keep drawing into a surface of the old size, which the compositor then
/// shrinks or stretches into the window; eframe resizes the surface for a size its
/// commands change (egui issue 4196). The resizing follows the size, since a window made
/// fixed in size on Wayland takes its size as it stands then as its least and greatest.
/// The least and greatest sizes go to winit directly, in logical pixels, which follow the
/// monitor's scale where the commands' physical pixels would not.
pub(crate) fn reshape(
    ctx: &egui::Context,
    window: &egui_winit::winit::window::Window,
    placement: &settings::Window,
    start: bool,
) {
    use egui::ViewportCommand;
    use egui_winit::winit::dpi::LogicalSize;
    let [width, height] = placement
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    let logical = |[width, height]: [f32; 2]| LogicalSize::new(f64::from(width), f64::from(height));
    // Logical pixels as egui's points, which the interface's scale enlarges.
    let resize = |size: [f32; 2]| {
        let points = egui::Vec2::from(size) / ctx.zoom_factor();
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(points));
    };
    window.set_min_inner_size(None::<LogicalSize<f64>>);
    window.set_max_inner_size(None::<LogicalSize<f64>>);
    if start {
        let size = logical([width, height]);
        resize([width, height]);
        window.set_min_inner_size(Some(size));
        window.set_max_inner_size(Some(size));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(ViewportCommand::EnableButtons {
            close: true,
            minimized: true,
            maximize: false,
        });
    } else {
        // On macOS at most the largest monitor's, so a first run's default size, larger
        // than a laptop's screen, never runs past its edge and is kept.
        let size = inner_size(placement, false);
        let mac = cfg!(target_os = "macos");
        let size = size_on_screen(size, false, &monitors(window), mac).unwrap_or(size);
        resize(size);
        window.set_min_inner_size(Some(logical(WINDOW_MIN)));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
        ctx.send_viewport_cmd(ViewportCommand::EnableButtons {
            close: true,
            minimized: true,
            maximize: true,
        });
    }
    if let Some(position) = placement.position {
        let monitors = monitors(window);
        let mac = cfg!(target_os = "macos");
        if let Some(spot) = on_screen(&position, [width, height], &monitors, mac) {
            move_to(window, spot);
        }
    }
    if !start && MAXIMISES && placement.maximized {
        // After the size, which would otherwise undo it.
        ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
    }
}

/// `placement` with a place where it has none, as on the first run: centred on the monitor
/// `window` is on ([`centred`]), so the main window, larger than the start window it
/// follows, never reaches past the screen's edge. Unchanged where it has a place, or no
/// monitor is known.
pub(crate) fn placed_on_monitor(
    window: &egui_winit::winit::window::Window,
    placement: settings::Window,
) -> settings::Window {
    if placement.position.is_some() {
        return placement;
    }
    let Some(handle) = window.current_monitor() else {
        return placement;
    };
    let monitor = Monitor::of(&handle, false);
    let size = placement
        .size
        .unwrap_or(settings::registry::WINDOW_SIZE.default());
    settings::Window {
        position: Some(centred(&monitor, size)),
        ..placement
    }
}

/// Where a window of `size` logical pixels stands centred on `monitor` ([`centred_on`]),
/// never smaller than [`WINDOW_MIN`].
fn centred(monitor: &Monitor, size: [f32; 2]) -> settings::Position {
    let size = egui::Vec2::from(size).max(egui::Vec2::from(WINDOW_MIN));
    let at = centred_on(monitor.rect, size, monitor.scale_factor);
    settings::Position {
        pixels: [at.x.round(), at.y.round()],
        scale_factor: monitor.scale_factor,
    }
}

/// Where a window `size` large, `scale` physical pixels to its unit, stands centred on
/// `screen`, a rectangle in physical pixels: its corner in physical pixels, never above or
/// left of the screen's.
pub(crate) fn centred_on(screen: egui::Rect, size: egui::Vec2, scale: f32) -> egui::Pos2 {
    let room = (screen.size() - size * scale).max(egui::Vec2::ZERO);
    screen.min + room / 2.0
}

/// The monitors there are now, as `window`'s platform reports them.
pub(crate) fn monitors(window: &egui_winit::winit::window::Window) -> Vec<Monitor> {
    let primary = window.primary_monitor();
    window
        .available_monitors()
        .map(|m| Monitor::of(&m, primary.as_ref() == Some(&m)))
        .collect()
}

/// The rectangle, in physical pixels, of the monitor `window` is on, where winit knows it.
pub(crate) fn screen(window: &egui_winit::winit::window::Window) -> Option<egui::Rect> {
    let monitor = window.current_monitor()?;
    Some(Monitor::of(&monitor, false).rect)
}

/// Takes the window, as `viewport` describes it, a step a frame out of full screen, then
/// out of its maximised state where egui follows it ([`MAXIMISES`]), each once the system
/// reports the last ([`leaving`]); whether it is neither now, free to take a size.
pub(crate) fn left_full_screen_and_maximised(
    ctx: &egui::Context,
    viewport: &egui::ViewportInfo,
) -> bool {
    let full_screen = viewport.fullscreen.unwrap_or(false);
    let maximised = MAXIMISES && viewport.maximized.unwrap_or(false);
    let Some(command) = leaving(full_screen, maximised) else {
        return true;
    };
    ctx.send_viewport_cmd(command);
    ctx.request_repaint();
    false
}

/// What a window `full_screen` or `maximised` asks next on its way to a size of its own:
/// to leave full screen, then its maximised state; nothing once it is neither.
fn leaving(full_screen: bool, maximised: bool) -> Option<egui::ViewportCommand> {
    if full_screen {
        Some(egui::ViewportCommand::Fullscreen(false))
    } else if maximised {
        Some(egui::ViewportCommand::Maximized(false))
    } else {
        None
    }
}

/// Puts `window`'s corner at `spot`, the main window's or a dialog's.
pub(crate) fn move_to(window: &egui_winit::winit::window::Window, spot: Spot) {
    use egui_winit::winit::dpi::{LogicalPosition, PhysicalPosition};
    match spot {
        Spot::Points(at) => window.set_outer_position(LogicalPosition::new(at.x, at.y)),
        Spot::Pixels(at) => window.set_outer_position(PhysicalPosition::new(at.x, at.y)),
    }
}

/// A monitor, as winit reports it: its rectangle in physical pixels and its scale factor.
pub(crate) struct Monitor {
    rect: egui::Rect,
    scale_factor: f32,
    primary: bool,
}

impl Monitor {
    /// `handle` as winit reports it, `primary` or not.
    fn of(handle: &egui_winit::winit::monitor::MonitorHandle, primary: bool) -> Self {
        let (at, size) = (handle.position(), handle.size());
        Self {
            rect: egui::Rect::from_min_size(
                egui::pos2(at.x as f32, at.y as f32),
                egui::vec2(size.width as f32, size.height as f32),
            ),
            scale_factor: handle.scale_factor() as f32,
            primary,
        }
    }

    /// Its rectangle in points, as macOS places windows.
    fn points(&self) -> egui::Rect {
        self.rect / self.scale_factor
    }
}

/// Where to put a window's corner, in the unit its platform places windows in.
#[derive(Debug, PartialEq)]
pub(crate) enum Spot {
    Points(egui::Pos2),
    Pixels(egui::Pos2),
}

/// Where a window of `size` logical pixels saved at `position` goes on the `monitors` there
/// are now, as egui-winit's `WindowSettings` does it. On macOS, in points, or nowhere when
/// no monitor holds it, as when the one it was on is unplugged. On Windows, in pixels, kept
/// on the monitor it overlaps most (or the primary one), its title bar included, so it never
/// opens out of sight.
pub(crate) fn on_screen(
    position: &settings::Position,
    size: [f32; 2],
    monitors: &[Monitor],
    mac: bool,
) -> Option<Spot> {
    let pixels = egui::Pos2::from(position.pixels);
    if mac {
        let points = pixels / position.scale_factor;
        return monitors
            .iter()
            .any(|m| m.points().contains(points))
            .then_some(Spot::Points(points));
    }
    let size = egui::Vec2::from(size);
    // Apart in both directions, two rectangles meet in one of positive area.
    let overlap = |m: &Monitor| {
        let window = egui::Rect::from_min_size(pixels, size * m.scale_factor);
        let both = window.intersect(m.rect);
        if both.is_positive() { both.area() } else { 0.0 }
    };
    let monitor = monitors
        .iter()
        .filter(|m| overlap(m) > 0.0)
        .max_by(|a, b| overlap(a).total_cmp(&overlap(b)))
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or(monitors.first())?;
    // Windows 10 and 11 draw a title bar of 32 points.
    let window = (size + egui::vec2(0.0, 32.0)) * monitor.scale_factor;
    let room = (monitor.rect.size() - window).max(egui::Vec2::ZERO);
    let rect = monitor.rect;
    Some(Spot::Pixels(pixels.clamp(rect.min, rect.min + room)))
}

/// The window's icon, in place of egui's (`assets/icons`): on a Mac eframe makes it the
/// Dock icon, so it is the macOS plate there, the Windows icon on Windows and the Linux
/// icon elsewhere; in a development build, which names itself Apertrust Nightly, that app's
/// icon of the same kind, on its night plate.
fn icon() -> egui::IconData {
    let nightly = apertrust_base::program!().dev;
    #[cfg(target_os = "macos")]
    let png: &[u8] = if nightly {
        include_bytes!("../assets/icons/png/macos/AppIcon-Nightly.iconset/icon_512x512.png")
    } else {
        include_bytes!("../assets/icons/png/macos/AppIcon.iconset/icon_512x512.png")
    };
    #[cfg(windows)]
    let png: &[u8] = if nightly {
        include_bytes!("../assets/icons/png/windows/apertrust-nightly-256.png")
    } else {
        include_bytes!("../assets/icons/png/windows/apertrust-256.png")
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let png: &[u8] = if nightly {
        include_bytes!(
            "../assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.Nightly.png"
        )
    } else {
        include_bytes!("../assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.png")
    };
    eframe::icon_data::from_png_bytes(png).expect("the bundled icon is a valid PNG")
}

/// What the Toolbar's empty areas, and its caption buttons where it draws them, ask of
/// the window where the panel is its title bar. Close is the Quit action's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TitleBar {
    Move,
    DoubleClick,
    /// A right-click on the start window's strip or the Toolbar's menu button: the window's
    /// menu, where the system has one. The rest of the Toolbar's right-click is the toolbar
    /// menu's (decision 92).
    Menu,
    Minimise,
    MaximiseOrRestore,
}

/// What the window's platform does for the Toolbar's gestures, through
/// `apertrust-display`; the tests stand in for it.
pub(crate) trait WindowControl {
    /// What a double-click on a title bar does, by the system's setting.
    fn double_click(&self) -> DoubleClick;
    /// Zooms the window, or returns it to its size before, where the platform does it
    /// itself; false where egui's `Maximized` does it.
    fn zoom(&mut self) -> bool;
    /// Starts moving the window with the pointer where the platform does it itself;
    /// false where egui's `StartDrag` does it.
    fn drag(&mut self) -> bool;
    /// Opens the window's menu at `at`, in physical pixels from the window's top left,
    /// where the system has one: the compositor's on Wayland, none on X11 or macOS.
    fn menu(&mut self, at: egui::Pos2);
}

/// The window's platform, as the app runs on it.
pub(crate) struct System<'a> {
    pub(crate) frame: &'a eframe::Frame,
    /// Whether a move was handed to the system, which may keep the press's release
    /// from egui ([`release_after_drag`]).
    pub(crate) handed_off: bool,
}

impl WindowControl for System<'_> {
    fn double_click(&self) -> DoubleClick {
        apertrust_display::title_bar_double_click()
    }

    fn zoom(&mut self) -> bool {
        match apertrust_display::zoom_window(self.frame) {
            Ok(zooms) => zooms,
            Err(e) => {
                tracing::warn!(target: "gpu", "window zoom left to egui: {e}");
                false
            }
        }
    }

    fn drag(&mut self) -> bool {
        match apertrust_display::start_window_drag(self.frame) {
            Ok(Some(start)) => {
                let (x, y) = start.at;
                tracing::debug!(target: "gpu", "window move: {} at {x:.0},{y:.0}, AppKit in: {}", start.handed, start.current);
                self.handed_off = true;
                true
            }
            Ok(None) => false,
            Err(e) => {
                tracing::warn!(target: "gpu", "window move left to egui: {e}");
                false
            }
        }
    }

    fn menu(&mut self, at: egui::Pos2) {
        use egui_winit::winit::dpi::PhysicalPosition;
        if let Some(window) = self.frame.winit_window() {
            let (x, y) = (f64::from(at.x), f64::from(at.y));
            window.show_window_menu(PhysicalPosition::new(x, y));
        }
    }
}

/// The room the Toolbar keeps at its start for the window's buttons, in egui's points at
/// the interface's scale `zoom`, from where `apertrust-display` left them (`buttons`, in
/// the window system's points, `None` where it could not reach the window): none where
/// the Toolbar is not the title bar; the room measured, whether it placed them or not;
/// and where the window could not be reached, the room AppKit's own title bar gives them
/// where the app draws its own (`own_title_bar`), unless in full screen, so the panel stays
/// the title bar and the window can still be moved.
pub(crate) fn button_room(
    buttons: Option<WindowButtons>,
    zoom: f32,
    full_screen: bool,
    own_title_bar: bool,
) -> Option<f32> {
    match buttons {
        Some(WindowButtons::None) => None,
        Some(WindowButtons::Placed(room) | WindowButtons::Unplaced(room)) => Some(room / zoom),
        None => (own_title_bar && !full_screen).then_some(BUTTONS_ROOM / zoom),
    }
}

/// Gives egui the release of the press a window move was handed off from, if this
/// frame's input has none and egui still holds the button down: the system moves the
/// window and may keep the release from the app, and while egui thinks the button is
/// down it shows no tooltip until the next click. On Android, too, the release of a drag
/// the system cancelled, or of one under way as the app leaves the screen (decision 122).
pub(crate) fn release_after_drag(ctx: &egui::Context, input: &mut egui::RawInput) {
    let primary = egui::PointerButton::Primary;
    let released = input.events.iter().any(|event| {
        matches!(event, egui::Event::PointerButton { button, pressed: false, .. } if *button == primary)
    });
    let (down, at) = ctx.input(|i| (i.pointer.button_down(primary), i.pointer.latest_pos()));
    if let (false, true, Some(pos)) = (released, down, at) {
        let release = egui::Event::PointerButton {
            pos,
            button: primary,
            pressed: false,
            modifiers: ctx.input(|i| i.modifiers),
        };
        input.events.insert(0, release);
    }
}

/// Takes the main window's input away under a modal dialog, so nothing in it reacts: no
/// key, click, scroll or text reaches it, and the pointer is gone, so nothing shows
/// hovered. What the window itself reports, its focus and the modifiers held, stays, as
/// under an alert: a Shift released under the dialog would otherwise stay down for egui
/// once it closes, and make the next click a Shift-click. The pointer goes only with what
/// was taken, since an event each frame would ask for the next one, and the window would
/// draw for ever under the dialog.
pub(crate) fn under_modal(input: &mut egui::RawInput) {
    // On Android the dialogs and alerts are drawn inside the main window, which keeps its
    // input for them, their backdrop taking the presses meant for what is under it
    // (decision 122).
    if cfg!(target_os = "android") {
        return;
    }
    let events = input.events.len();
    input.events.retain(|event| {
        matches!(
            event,
            egui::Event::WindowFocused(_) | egui::Event::ModifiersChanged(_)
        )
    });
    if input.events.len() < events {
        input.events.push(egui::Event::PointerGone);
    }
    input.hovered_files.clear();
    input.dropped_files.clear();
}

/// Whether a press on the main window, or its taking the focus, brings the window over it
/// forward on `os` ([`dialog_host::Dialogs::raise`]): under a modal window (`modal`), but
/// not while the system's alert asks (`alert`), which would lose the front to the dialog;
/// an alert the host draws ([`platform::dialog_host::draws_alerts`]) is itself the window
/// brought forward.
pub(crate) fn raises_under_modal(modal: bool, alert: bool, os: OperatingSystem) -> bool {
    modal && (!alert || platform::dialog_host::draws_alerts(os))
}

/// Whether `input` reaches for the main window under a modal dialog: a press of a pointer's
/// button in it, or its taking the focus.
pub(crate) fn reaches_under_modal(input: &egui::RawInput) -> bool {
    input.events.iter().any(|event| {
        matches!(
            event,
            egui::Event::PointerButton { pressed: true, .. } | egui::Event::WindowFocused(true)
        )
    })
}

/// Does what the Toolbar's empty areas or its caption buttons asked of the window, as its
/// title bar would, after the frame: a drag moves it, a double-click does what the
/// system's setting says, a right-click on the start window's strip or the Toolbar's menu
/// button opens the window's menu where the pointer is, and the buttons minimise it, or
/// maximise or restore it. The platform zooms the window from its run loop, not within the
/// frame, so each step of the animation is drawn (`apertrust_display::zoom_window`);
/// elsewhere egui's `Maximized` does.
pub(crate) fn run_title_bar(
    gesture: TitleBar,
    ctx: &egui::Context,
    window: &mut impl WindowControl,
) {
    let maximise_or_restore = || {
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    };
    match gesture {
        TitleBar::Move => {
            if !window.drag() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        TitleBar::DoubleClick => match window.double_click() {
            DoubleClick::Zoom => {
                if !window.zoom() {
                    maximise_or_restore();
                }
            }
            DoubleClick::Minimise => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            DoubleClick::Nothing => {}
        },
        TitleBar::Menu => {
            if let Some(at) = ctx.input(|i| i.pointer.interact_pos()) {
                window.menu(at * ctx.pixels_per_point());
            }
        }
        TitleBar::Minimise => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
        TitleBar::MaximiseOrRestore => maximise_or_restore(),
    }
}

/// The map Windows' hit testing answers from (`apertrust_display::hit_test`): the title
/// bar's `areas` drawn this frame, in points, at `ppp` pixels a point, the bar rounded
/// inwards and its controls and the maximise button outwards, so a pixel partly on a control
/// is the control's; and the bands `band` points wide inside the window's edges, where it
/// resizes. Empty with neither, the whole window then the app's.
pub(crate) fn hit_map(areas: Option<&HitAreas>, band: Option<f32>, ppp: f32) -> HitMap {
    let inwards = |rect: egui::Rect| PixelRect {
        left: (rect.left() * ppp).ceil() as i32,
        top: (rect.top() * ppp).ceil() as i32,
        right: (rect.right() * ppp).floor() as i32,
        bottom: (rect.bottom() * ppp).floor() as i32,
    };
    let outwards = |rect: &egui::Rect| PixelRect {
        left: (rect.left() * ppp).floor() as i32,
        top: (rect.top() * ppp).floor() as i32,
        right: (rect.right() * ppp).ceil() as i32,
        bottom: (rect.bottom() * ppp).ceil() as i32,
    };
    HitMap {
        caption: areas.map(|areas| inwards(areas.bar)),
        holes: areas.map_or_else(Vec::new, |areas| {
            areas.controls.iter().map(outwards).collect()
        }),
        maximise: areas.and_then(|areas| areas.maximise.as_ref().map(outwards)),
        band: band.map(|band| (band * ppp).round().max(1.0) as i32),
    }
}

/// Where a press of the maximise button is let go of when the pointer leaves it first, in
/// points: outside the window, and further from the button than egui's click distance, so
/// the press clicks nothing.
const AWAY: egui::Pos2 = egui::pos2(-1000.0, -1000.0);

/// The maximise button's pointer as Windows' hit testing hands it to the app
/// (`apertrust_display::CaptionEvent`): Windows sends the pointer over the button as
/// non-client messages, which egui never sees, so they are fed to egui as the pointer at
/// the button's centre, and the button draws its hover and pressed looks and reports its
/// click as the other caption buttons do.
#[derive(Debug, Default)]
pub(crate) struct CaptionPointer {
    /// The maximise button's centre, in points, as the map last published placed it.
    pub(crate) at: Option<egui::Pos2>,
    /// Whether a press of it fed to egui is not yet let go of.
    pressed: bool,
}

impl CaptionPointer {
    /// egui's events for `events`, in order, at `ppp` pixels a point, the buttons with
    /// `modifiers`: the pointer at the maximise button's centre as it comes onto it, gone as
    /// it leaves, a press there let go of away from it ([`AWAY`]); a press and its release
    /// at its centre; and the caption's right-click a secondary click where it was, as the
    /// Toolbar's own empty areas take one, for the toolbar menu (decision 92). Nothing of
    /// the button's where no map placed it.
    pub(crate) fn input(
        &mut self,
        events: Vec<CaptionEvent>,
        ppp: f32,
        modifiers: egui::Modifiers,
    ) -> Vec<egui::Event> {
        use egui::{Event, PointerButton};
        let button = |pos, button, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };
        let mut input = Vec::new();
        for event in events {
            match (event, self.at) {
                (CaptionEvent::Hover(true), Some(at)) => input.push(Event::PointerMoved(at)),
                (CaptionEvent::Hover(false), _) => {
                    if std::mem::take(&mut self.pressed) {
                        input.push(Event::PointerMoved(AWAY));
                        input.push(button(AWAY, PointerButton::Primary, false));
                    }
                    input.push(Event::PointerGone);
                }
                (CaptionEvent::Press, Some(at)) => {
                    self.pressed = true;
                    input.push(Event::PointerMoved(at));
                    input.push(button(at, PointerButton::Primary, true));
                }
                (CaptionEvent::Release, at) => {
                    if std::mem::take(&mut self.pressed) {
                        let at = at.unwrap_or(AWAY);
                        input.push(Event::PointerMoved(at));
                        input.push(button(at, PointerButton::Primary, false));
                    }
                }
                (CaptionEvent::Menu((x, y)), _) => {
                    let at = egui::pos2(x as f32, y as f32) / ppp;
                    input.push(Event::PointerMoved(at));
                    input.push(button(at, PointerButton::Secondary, true));
                    input.push(button(at, PointerButton::Secondary, false));
                }
                (CaptionEvent::Hover(true) | CaptionEvent::Press, None) => {}
            }
        }
        input
    }
}

/// Which way the window resizes from `at`, in the bands `band` wide inside the edges of
/// `window`, its rectangle in points: [`RESIZE_BAND`] for the main window, wider for a
/// dialog's whose card sits inside a margin (`dialog_host::resize_band`); a corner where two
/// bands meet. None elsewhere.
pub(crate) fn resize_direction(
    window: egui::Rect,
    at: egui::Pos2,
    band: f32,
) -> Option<egui::ResizeDirection> {
    use egui::ResizeDirection as Way;
    if !window.contains(at) {
        return None;
    }
    let west = at.x < window.left() + band;
    let east = at.x >= window.right() - band;
    let north = at.y < window.top() + band;
    let south = at.y >= window.bottom() - band;
    match (north, south, west, east) {
        (true, _, true, _) => Some(Way::NorthWest),
        (true, _, _, true) => Some(Way::NorthEast),
        (_, true, true, _) => Some(Way::SouthWest),
        (_, true, _, true) => Some(Way::SouthEast),
        (true, ..) => Some(Way::North),
        (_, true, ..) => Some(Way::South),
        (_, _, true, _) => Some(Way::West),
        (_, _, _, true) => Some(Way::East),
        _ => None,
    }
}

/// The pointer that says which way the window resizes.
fn resize_pointer(way: egui::ResizeDirection) -> Pointer {
    use egui::ResizeDirection as Way;
    Pointer::Resize(match way {
        Way::North => Resize::North,
        Way::South => Resize::South,
        Way::East => Resize::East,
        Way::West => Resize::West,
        Way::NorthEast => Resize::NorthEast,
        Way::SouthEast => Resize::SouthEast,
        Way::NorthWest => Resize::NorthWest,
        Way::SouthWest => Resize::SouthWest,
    })
}

/// Whether the window, as `viewport` describes it, can be resized from its edges: not
/// while it is maximised or in full screen.
pub(crate) fn resizable(viewport: &egui::ViewportInfo) -> bool {
    !viewport.maximized.unwrap_or(false) && !viewport.fullscreen.unwrap_or(false)
}

/// Takes from `input` a press of the primary button in the bands inside the window's
/// edges, where it can be resized, so no widget under a band sees it, and returns which
/// way the window is to resize. The compositor or window manager then resizes it and may
/// keep the release, which egui, never having seen the press, ignores.
pub(crate) fn resize_press(
    ctx: &egui::Context,
    input: &mut egui::RawInput,
    band: f32,
) -> Option<egui::ResizeDirection> {
    if !resizable(input.viewport()) {
        return None;
    }
    let window = input.screen_rect.unwrap_or_else(|| ctx.viewport_rect());
    let mut way = None;
    input.events.retain(|event| match event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            ..
        } => match resize_direction(window, *pos, band) {
            Some(direction) => {
                way = Some(direction);
                false
            }
            None => true,
        },
        _ => true,
    });
    way
}

/// Shows the resize cursor over the bands inside the window's edges where it can be
/// resized, in place of any a widget under them asked for, while no button is down.
pub(crate) fn resize_hover(ctx: &egui::Context, band: f32) {
    let (can, at, down, window) = ctx.input(|i| {
        let pointer = &i.pointer;
        let viewport = resizable(i.viewport());
        (
            viewport,
            pointer.latest_pos(),
            pointer.any_down(),
            i.viewport_rect(),
        )
    });
    if let (true, false, Some(at)) = (can, down, at)
        && let Some(way) = resize_direction(window, at, band)
    {
        pointer::request(ctx, resize_pointer(way));
    }
}

/// How long the window must keep its size before the photo is rendered for it again.
pub(crate) const RESIZE_SETTLED: std::time::Duration = std::time::Duration::from_millis(150);

/// The photo area's size for the engine, held while the window resizes. AppKit resizes it
/// step by step through a zoom's animation or a live resize, and eframe draws each step;
/// the engine could not render each step in time, and nobody would see most of them, so
/// the last frame is shown scaled to the coming size until the window has kept its size
/// for [`RESIZE_SETTLED`]. The Tools panel's edge, dragged or held under a key, resizes the
/// photo the same way and is held the same way.
#[derive(Debug, Default)]
pub(crate) struct Bounds {
    /// The size last sent, in physical pixels.
    pub(crate) sent: (u32, u32),
    /// A size held while the window resizes.
    held: Option<(u32, u32)>,
    /// When the window last changed size.
    resized: Option<Instant>,
}

impl Bounds {
    /// The size to send the engine now, if any: `bounds` at once, unless the window has
    /// changed size (`resized`, this frame) within [`RESIZE_SETTLED`] and a size has been
    /// sent before, when it waits.
    pub(crate) fn update(
        &mut self,
        bounds: (u32, u32),
        resized: bool,
        now: Instant,
    ) -> Option<(u32, u32)> {
        if resized {
            self.resized = Some(now);
        }
        if bounds.0 == 0 || bounds.1 == 0 || bounds == self.sent {
            self.held = None;
            return None;
        }
        let settled = self
            .resized
            .is_none_or(|at| now.duration_since(at) >= RESIZE_SETTLED);
        if !settled && self.sent != (0, 0) {
            self.held = Some(bounds);
            return None;
        }
        self.held = None;
        self.sent = bounds;
        Some(bounds)
    }

    /// How long until a held size is due, for a frame then.
    pub(crate) fn wait(&self, now: Instant) -> Option<std::time::Duration> {
        let at = self.resized?;
        self.held
            .map(|_| RESIZE_SETTLED.saturating_sub(now.duration_since(at)))
    }
}

#[cfg(test)]
mod tests;
