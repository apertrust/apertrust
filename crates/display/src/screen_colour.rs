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

//! The colour of the screen a window shows on, as the system tells it, for
//! `display.profile = system` (decision 26; `docs/gui.md`, Display colour).
//!
//! [`ScreenWatch::start`] is the one entry: it asks each platform's part what the window's
//! screen is, and the answer, a [`ScreenColour`], is one of three: the system converts the
//! window from sRGB itself, so the app converts nothing; the screen's ICC profile, which the
//! app converts to; or not known, sRGB, and why. A platform's part reports again when the
//! screen changes, the window moved to another or its profile changed, and the app, woken,
//! takes it with [`ScreenWatch::take`]. Nothing is polled but Windows' monitor, read once a
//! second, since a profile assigned there sends no message.
//!
//! Wayland's part is `wayland_colour`, through the colour-management protocol; X11's is
//! `x11_colour`, through the root window's `_ICC_PROFILE` atoms and colord; Windows' is
//! `windows_colour`, through the display configuration's advanced colour and the monitor's
//! WCS profile. A platform with no part of its own reports its screen unknown.

use std::sync::{Arc, Mutex, PoisonError};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

/// What the screen a window shows on makes of its colours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenColour {
    /// The system converts the window from sRGB to each screen it shows on, following it
    /// between screens: the app converts nothing. `by` says how, for the log.
    SystemConverts { by: String },
    /// The screen's ICC profile, which the app converts to: `output` names the screen where
    /// it is known, and `source` says where the profile came from, for the log.
    Profile {
        icc: Vec<u8>,
        output: Option<String>,
        source: String,
    },
    /// Not known: the app takes sRGB, and `why` says why, for the log.
    Unknown { why: String },
}

/// Follows the colour of the screen a window shows on until it is dropped, which lets go of
/// what the platform's part keeps.
pub struct ScreenWatch {
    report: Report,
    _platform: Platform,
}

/// What a platform's part keeps while it follows the screen.
enum Platform {
    /// Nothing: its answer is given once.
    Nothing,
    #[cfg(target_os = "linux")]
    Wayland(
        #[expect(
            dead_code,
            reason = "kept until the watch is dropped, which stops its thread"
        )]
        crate::wayland_colour::Watch,
    ),
    #[cfg(target_os = "linux")]
    X11(
        #[expect(
            dead_code,
            reason = "kept until the watch is dropped, which stops its thread"
        )]
        crate::x11_colour::Watch,
    ),
    #[cfg(windows)]
    Windows(
        #[expect(
            dead_code,
            reason = "kept until the watch is dropped, which stops its thread"
        )]
        crate::windows_colour::Watch,
    ),
}

impl ScreenWatch {
    /// Starts following the colour of the screen `window` shows on, `wake` called, from
    /// another thread too, when there is a new [`ScreenColour`] to take. What cannot be
    /// read is reported as [`ScreenColour::Unknown`], with why, never an error. Call it on the
    /// thread that runs winit's loop, from inside it, and drop it there before the window:
    /// asking about a window that is gone is a protocol error.
    pub fn start(
        window: &(impl HasWindowHandle + HasDisplayHandle),
        wake: impl Fn() + Send + Sync + 'static,
    ) -> ScreenWatch {
        let report = Report::new(wake);
        let platform = platform(window, &report);
        if matches!(platform, Platform::Nothing) && report.never_sent() {
            report.send(ScreenColour::Unknown {
                why: format!(
                    "the screen's colour is not read on {}",
                    std::env::consts::OS
                ),
            });
        }
        ScreenWatch {
            report,
            _platform: platform,
        }
    }

    /// The screen's colour where it is new since the last take: the first answer, then each
    /// change.
    pub fn take(&self) -> Option<ScreenColour> {
        self.report.take()
    }
}

/// The platform's part that follows `window`'s screen, reporting to `report`: nothing where
/// none reads it, which leaves the screen unknown.
fn platform(window: &(impl HasWindowHandle + HasDisplayHandle), report: &Report) -> Platform {
    #[cfg(target_os = "linux")]
    match crate::wayland_colour::watch(window, report) {
        Ok(Some(watch)) => return Platform::Wayland(watch),
        Ok(None) => {}
        Err(e) => report.send(ScreenColour::Unknown {
            why: format!("Wayland's colour management failed: {e}"),
        }),
    }
    #[cfg(target_os = "linux")]
    match crate::x11_colour::watch(window, report) {
        Ok(Some(watch)) => return Platform::X11(watch),
        Ok(None) => {}
        Err(e) => report.send(ScreenColour::Unknown {
            why: format!("X11's screen profile failed: {e}"),
        }),
    }
    #[cfg(windows)]
    match crate::windows_colour::watch(window, report) {
        Ok(Some(watch)) => return Platform::Windows(watch),
        Ok(None) => {}
        Err(e) => report.send(ScreenColour::Unknown {
            why: format!("Windows' monitor profile failed: {e}"),
        }),
    }
    let _ = (window, report);
    Platform::Nothing
}

/// Where a platform's part reports the screen's colour: kept for the app to take, and the
/// app woken, only when it differs from the one reported last.
#[derive(Clone)]
pub(crate) struct Report(Arc<Reported>);

struct Reported {
    wake: Box<dyn Fn() + Send + Sync>,
    colours: Mutex<Colours>,
}

#[derive(Default)]
struct Colours {
    /// The one reported last, none before the first.
    last: Option<ScreenColour>,
    /// The one the app has still to take.
    new: Option<ScreenColour>,
}

impl Report {
    fn new(wake: impl Fn() + Send + Sync + 'static) -> Report {
        Report(Arc::new(Reported {
            wake: Box::new(wake),
            colours: Mutex::default(),
        }))
    }

    fn colours(&self) -> std::sync::MutexGuard<'_, Colours> {
        self.0
            .colours
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Reports `colour`, waking the app where it is not the one reported last.
    pub(crate) fn send(&self, colour: ScreenColour) {
        let mut colours = self.colours();
        if colours.last.as_ref() == Some(&colour) {
            return;
        }
        colours.last = Some(colour.clone());
        colours.new = Some(colour);
        drop(colours);
        (self.0.wake)();
    }

    fn never_sent(&self) -> bool {
        self.colours().last.is_none()
    }

    fn take(&self) -> Option<ScreenColour> {
        self.colours().new.take()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{Report, ScreenColour};

    fn unknown(why: &str) -> ScreenColour {
        ScreenColour::Unknown { why: why.into() }
    }

    /// A colour is taken once, and the app woken once for it; the same again wakes nothing.
    #[test]
    fn a_colour_is_taken_once_and_wakes_once() {
        let woken = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&woken);
        let report = Report::new(move || {
            counted.fetch_add(1, Ordering::Relaxed);
        });
        assert!(report.never_sent());
        assert_eq!(report.take(), None);
        report.send(unknown("no protocol"));
        assert_eq!(report.take(), Some(unknown("no protocol")));
        assert_eq!(report.take(), None);
        report.send(unknown("no protocol"));
        assert_eq!(report.take(), None);
        assert_eq!(woken.load(Ordering::Relaxed), 1);
        let converts = ScreenColour::SystemConverts {
            by: "the compositor".into(),
        };
        report.send(converts.clone());
        assert_eq!(report.take(), Some(converts));
        assert_eq!(woken.load(Ordering::Relaxed), 2);
    }

    /// Of two colours reported before the app takes one, it takes the later.
    #[test]
    fn the_app_takes_the_latest() {
        let report = Report::new(|| {});
        report.send(unknown("first"));
        report.send(unknown("second"));
        assert_eq!(report.take(), Some(unknown("second")));
        assert!(!report.never_sent());
    }
}
