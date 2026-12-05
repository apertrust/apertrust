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

//! Display colour (decision 26; `docs/gui.md`, Display colour): the transform from sRGB
//! to the display's profile, which the app applies on the way to the screen, never the
//! engine or the pipe. The display's profile comes from `display.profile`, `system` (sRGB
//! until a platform reads one) or an ICC file's path; its transform is built on a thread of
//! its own and swapped into each window's plugin before that window's next frame, so no
//! frame is drawn half with the old and half with the new.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use apertrust_color::display::{DisplayTransform, Profile};
use eframe::egui;

/// `display.profile`'s value for the display's own profile: sRGB until a platform reads
/// one.
pub const SYSTEM: &str = "system";

/// A transform as the windows apply it, made once for each distinct transform and kept for
/// the run: egui's `adjust_colors` takes a `'static` closure, which a shape's colour
/// callback may keep past the frame, so a window converts through a `&'static Lut`.
#[derive(Debug, PartialEq)]
pub struct Lut {
    transform: DisplayTransform,
}

/// What a window's colours go through: nothing, or a LUT.
pub type Conversion = Option<&'static Lut>;

impl Lut {
    /// The LUT of `transform`, the one kept where an equal transform was made before.
    pub fn of(transform: DisplayTransform) -> &'static Lut {
        static KEPT: Mutex<Vec<&'static Lut>> = Mutex::new(Vec::new());
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(lut) = kept.iter().find(|lut| lut.transform == transform) {
            return lut;
        }
        let lut: &'static Lut = Box::leak(Box::new(Lut { transform }));
        kept.push(lut);
        lut
    }
}

/// The display's profile as the windows apply it: its conversion, what the log says of
/// it, and its generation, one more for each profile swapped in.
#[derive(Clone, Debug)]
struct Applied {
    generation: u64,
    conversion: Conversion,
    about: Arc<str>,
}

/// The display's profile shared by every window's plugin: the setting's value last asked
/// for, and the transform built for it.
#[derive(Clone, Debug)]
pub struct Display(Arc<Mutex<State>>);

#[derive(Debug)]
struct State {
    asked: String,
    applied: Applied,
}

impl Default for Display {
    /// The display's own profile, sRGB: no conversion.
    fn default() -> Self {
        let applied = Applied {
            generation: 0,
            conversion: None,
            about: about_system().into(),
        };
        Display(Arc::new(Mutex::new(State {
            asked: SYSTEM.to_owned(),
            applied,
        })))
    }
}

impl Display {
    /// Follows `profile`, `display.profile`'s value: where it differs from the one last
    /// asked for, its transform is built on a thread of its own and swapped in, `wake`
    /// called so a window draws its next frame with it. A transform built for a value
    /// asked for since is dropped.
    pub fn follow(&self, profile: &str, wake: impl Fn() + Send + 'static) {
        {
            let mut state = self.lock();
            if state.asked == profile {
                return;
            }
            profile.clone_into(&mut state.asked);
        }
        let (display, profile) = (self.clone(), profile.to_owned());
        let built = std::thread::Builder::new()
            .name("display profile".into())
            .spawn(move || {
                let (transform, about) = build(&profile);
                let mut state = display.lock();
                if state.asked == profile {
                    state.applied = Applied {
                        generation: state.applied.generation + 1,
                        conversion: transform.map(Lut::of),
                        about: about.into(),
                    };
                    drop(state);
                    wake();
                }
            });
        if let Err(e) = built {
            tracing::warn!(target: "gpu", "display profile not read: no thread: {e}");
        }
    }

    fn applied(&self) -> Applied {
        self.lock().applied.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the log says of the display's own profile.
fn about_system() -> String {
    format!("{SYSTEM}, sRGB, no transform")
}

/// The transform from sRGB to the display's profile `profile` names, `display.profile`'s
/// value, and what the log says of it: none for the system's, sRGB, and for a file that
/// cannot be read as a profile, which is warned of.
fn build(profile: &str) -> (Option<DisplayTransform>, String) {
    if profile == SYSTEM {
        return (None, about_system());
    }
    let path = Path::new(profile);
    let name = apertrust_base::fs::file_name(path);
    let read = std::fs::read(path).map_err(|e| e.to_string());
    let display = read.and_then(|bytes| Profile::from_icc(&bytes).map_err(|e| e.to_string()));
    let made = display.and_then(|display| {
        let transform = DisplayTransform::new(&Profile::srgb(), &display);
        transform.map(|t| (display, t)).map_err(|e| e.to_string())
    });
    match made {
        Ok((display, transform)) => {
            let description = display.description().unwrap_or_else(|| name.to_string());
            let kind = if display.is_matrix_shaper() {
                "matrix"
            } else {
                "LUT"
            };
            let converts = if transform.is_some() {
                "converted"
            } else {
                "no transform"
            };
            let about = format!("{description} ({name}), {kind}, {converts}");
            (transform, about)
        }
        Err(e) => {
            tracing::warn!(target: "gpu", "display profile {profile} not read: {e}; sRGB taken");
            (None, format!("{name} unread, sRGB, no transform"))
        }
    }
}

/// A window's display colour, an egui plugin on its context: it takes the display's
/// transform as each pass begins, where a new one was swapped in, saying so under `-d gpu`
/// once for each.
pub struct Colours {
    display: Display,
    /// The window's name in the log.
    window: String,
    /// The generation taken last; none before the first pass.
    seen: Option<u64>,
}

impl egui::Plugin for Colours {
    fn debug_name(&self) -> &'static str {
        "display colour"
    }

    fn on_begin_pass(&mut self, ui: &mut egui::Ui) {
        let applied = self.display.applied();
        if self.seen == Some(applied.generation) {
            return;
        }
        self.seen = Some(applied.generation);
        let about = &applied.about;
        tracing::debug!(target: "gpu", "display profile, {}: {about}", self.window);
        (ui.ctx()).data_mut(|d| d.insert_temp(conversion_id(), applied.conversion));
    }
}

/// Converts the colours of `ctx`'s window, named `window` in the log, to `display`'s
/// profile from its next pass.
pub fn install(ctx: &egui::Context, display: &Display, window: impl Into<String>) {
    ctx.add_plugin(Colours {
        display: display.clone(),
        window: window.into(),
        seen: None,
    });
}

fn conversion_id() -> egui::Id {
    egui::Id::unique("display colour conversion")
}

#[cfg(test)]
mod tests;
