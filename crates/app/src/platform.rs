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

//! The platform as the app's frame reaches it (decision 120): the open dialog, the
//! window's gestures on its title bar and the screen it is on, the files the system asks the app to open with
//! the Dock icon's click, the system's preference for less motion, and the system's
//! browser, which Help opens the Apertrust Guide in (decision 97), on Windows the
//! system's hit testing of the title bar the app draws (decision 39), and the system's
//! pointer, read and, on the Mac, set to Apertrust's art (decision 130). [`Desktop`] is
//! the platform's own, made by `App::new`; the tests' stand-in is
//! `testing::platform::Standing`. Everything else that takes eframe's frame (the colour
//! tag, the window's buttons and shadow, the surface, the start window's reshape) does
//! nothing without a window, as the tests' frame has none.

use std::path::PathBuf;

use apertrust_display::pointer::SystemPointer;
use apertrust_display::{CaptionEvent, HitMap, HitTesting};
use eframe::egui;

use crate::dialog_host::Parent;
use crate::pointers::Sharp;
use crate::window::{System, TitleBar, run_title_bar, screen};
use crate::{dialogs, reveal};

pub(crate) mod dialog_host;
#[cfg(target_os = "macos")]
pub(crate) mod macos;

/// What the app's frame asks of its platform.
pub(crate) trait Platform {
    /// Whether the open dialog is asking, between its ask and the person's answer.
    fn asking(&self) -> bool;

    /// Asks the open dialog for `asked`, over `parent`, starting in `folder()`, unless it
    /// is asking already, and returns what the person chose once they have
    /// ([`dialogs::open`]).
    fn open(
        &mut self,
        asked: Option<dialogs::Pick>,
        folder: &mut dyn FnMut() -> Option<PathBuf>,
        parent: &dyn Parent,
        ctx: &egui::Context,
    ) -> Option<dialogs::Chosen>;

    /// Does what `gesture` on the title bar asks of `frame`'s window ([`run_title_bar`]),
    /// and returns whether a move went to the system, which may keep its release from egui.
    fn title_bar(&mut self, gesture: TitleBar, ctx: &egui::Context, frame: &eframe::Frame) -> bool;

    /// The screen `frame`'s window is on, its rectangle in physical pixels, where the
    /// platform reports one.
    fn screen(&self, frame: &eframe::Frame) -> Option<egui::Rect>;

    /// The files the system asked the app to open since the last look, Finder's.
    fn opened_files(&mut self) -> Option<Vec<PathBuf>>;

    /// Whether the Dock icon was clicked since the last look.
    fn reopened(&mut self) -> bool;

    /// Whether the system asks apps to reduce motion, read as an animation begins.
    fn reduce_motion(&self) -> bool {
        (self.motion())()
    }

    /// How the system's preference for less motion is read ([`Platform::reduce_motion`]),
    /// for the shell, which holds no platform, to read as the Toolbar's customise mode
    /// begins.
    fn motion(&self) -> fn() -> bool;

    /// Opens `url` in the system's browser, as Help opens the Apertrust Guide.
    fn open_url(&mut self, url: &str, ctx: &egui::Context);

    /// Answers the system's hit tests from `map` from now on, where it asks the app
    /// (Windows): where the title bar, its maximise button and the resize bands are.
    fn hit_map(&mut self, map: HitMap);

    /// Whether the system asks the app's hit map ([`Platform::hit_map`]), whose resize
    /// bands then take the place of egui's.
    fn hit_testing(&self) -> bool;

    /// What the pointer did to the maximise button and the caption since the last look,
    /// which the system sent as non-client messages.
    fn caption_events(&mut self) -> Vec<CaptionEvent>;

    /// The system's pointer for `frame`'s window at `scale`, its display's native pixels per
    /// point: its size, its arrow's colours and Windows' shadow (decision 130).
    fn system_pointer(&mut self, frame: &eframe::Frame, scale: f32) -> SystemPointer;

    /// Does what the Mac's route says with the frame's pointer in `frame`'s window: sets
    /// the art, or gives the pointer back to winit (`docs/gui.md`, The Mac's route).
    fn sharp_pointer(&mut self, frame: &eframe::Frame, sharp: &Sharp);
}

/// The platform the app runs on: rfd's open dialog ([`dialogs::Native`]), the window's
/// own moves and zoom ([`System`]), and `apertrust-display`'s opens, preference for less
/// motion and hit testing.
pub(crate) struct Desktop {
    /// The open dialog's answer on its way, while it asks.
    asking: Option<dialogs::Asking>,
    /// The window's hit testing, where it was installed ([`Desktop::new`]).
    hit_testing: Option<HitTesting>,
}

impl Desktop {
    /// The platform of the window `hit_testing` answers for, None where it could not be
    /// installed.
    pub(crate) fn new(hit_testing: Option<HitTesting>) -> Desktop {
        Desktop {
            asking: None,
            hit_testing,
        }
    }
}

impl Platform for Desktop {
    fn asking(&self) -> bool {
        self.asking.is_some()
    }

    fn open(
        &mut self,
        asked: Option<dialogs::Pick>,
        folder: &mut dyn FnMut() -> Option<PathBuf>,
        parent: &dyn Parent,
        ctx: &egui::Context,
    ) -> Option<dialogs::Chosen> {
        let mut dialog = dialogs::Native {
            window: parent,
            ctx,
            asking: &mut self.asking,
        };
        dialogs::open(&mut dialog, asked, folder)
    }

    fn title_bar(&mut self, gesture: TitleBar, ctx: &egui::Context, frame: &eframe::Frame) -> bool {
        let mut system = System {
            frame,
            handed_off: false,
        };
        run_title_bar(gesture, ctx, &mut system);
        system.handed_off
    }

    fn screen(&self, frame: &eframe::Frame) -> Option<egui::Rect> {
        frame.winit_window().and_then(|window| screen(window))
    }

    fn opened_files(&mut self) -> Option<Vec<PathBuf>> {
        apertrust_display::take_opened_files()
    }

    fn reopened(&mut self) -> bool {
        apertrust_display::take_reopened()
    }

    fn motion(&self) -> fn() -> bool {
        apertrust_display::reduce_motion
    }

    /// Through `xdg-open` on Linux and the BSDs ([`url_command`]), elsewhere through egui's
    /// `open_url`, which eframe hands to the system's browser at the end of the frame.
    fn open_url(&mut self, url: &str, ctx: &egui::Context) {
        if let Some((program, args)) = url_command(url) {
            match reveal::start(program, args) {
                Ok(()) => return,
                // No `xdg-open` to start: egui's way may still find a browser.
                Err(e) => tracing::warn!(target: "control", "cannot start {program}: {e}"),
            }
        }
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }

    fn hit_map(&mut self, map: HitMap) {
        if let Some(hit_testing) = &self.hit_testing {
            hit_testing.publish(map);
        }
    }

    fn hit_testing(&self) -> bool {
        self.hit_testing.as_ref().is_some_and(HitTesting::installed)
    }

    fn caption_events(&mut self) -> Vec<CaptionEvent> {
        (self.hit_testing.as_ref()).map_or_else(Vec::new, HitTesting::take_events)
    }

    fn system_pointer(&mut self, frame: &eframe::Frame, scale: f32) -> SystemPointer {
        apertrust_display::pointer::system(frame, scale)
    }

    fn sharp_pointer(&mut self, frame: &eframe::Frame, sharp: &Sharp) {
        #[cfg(target_os = "macos")]
        {
            use apertrust_display::pointer::{Rep, release, set_cursor};
            let done = match sharp {
                Sharp::Set { one, two } => {
                    let reps = [one, two].map(|image| Rep {
                        rgba: &image.rgba,
                        size: image.size.map(u32::from),
                    });
                    let points = one.size.map(f64::from);
                    let hotspot = one.hotspot.map(f64::from);
                    set_cursor(&one.rgba, points, hotspot, &reps)
                }
                Sharp::Release => release(frame),
            };
            if let Err(e) = done {
                tracing::debug!(target: "settings", "pointer art not handed to the system: {e}");
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (frame, sharp);
    }
}

/// The program and arguments that open `url` in the system's browser on Linux and the BSDs,
/// `xdg-open` with the URL as one argument, None on macOS, Windows and Android, where egui's
/// `open_url` opens it. egui's reaches the `webbrowser` crate, which on Linux splits the
/// browser's desktop entry's `Exec` line on spaces without its quoting rules, so a quoted
/// argument there, as in Vivaldi's snap, reaches the browser as a URL; `xdg-open` follows
/// the desktop's own.
fn url_command(url: &str) -> Option<(&'static str, Vec<std::ffi::OsString>)> {
    let desktop = cfg!(all(
        unix,
        not(any(target_os = "macos", target_os = "android"))
    ));
    desktop.then(|| ("xdg-open", vec![url.into()]))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn xdg_open_takes_the_url_as_one_argument() {
        let url = "https://guide.apertrust.org/1.0/en/browser/?a=1&b=two words";
        assert_eq!(url_command(url), Some(("xdg-open", vec![url.into()])));
    }
}
