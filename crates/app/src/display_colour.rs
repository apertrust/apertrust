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
//! engine or the pipe. The display's profile comes from `display.profile`, `system` or an
//! ICC file's path. `system` is what the system tells of the main window's screen
//! (`apertrust_display::ScreenWatch`, [`follow_screen`]): no transform where the system
//! converts the window itself, its ICC profile where it gives one, sRGB where it gives
//! neither. The transform is built on a thread of its own and swapped into each window's
//! plugin before that window's next frame, so no frame is drawn half with the old and half
//! with the new.
//!
//! Each window's plugin converts every colour egui hands its painter as the frame ends
//! ([`Colours`]'s `output_hook`): every shape's, each unpremultiplied, converted and
//! premultiplied again, and every image uploaded, but the font atlas, whose white coverage
//! the text's converted colour tints. Texture caches fold the transform's generation into
//! their keys (`apertrust_ui::display_generation`), so they upload again when it changes;
//! the viewport converts the photo in its shader ([`conversion`]); the clear colour is
//! converted where the app gives it ([`Taken::clear`]). With no transform, nothing runs.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use apertrust_color::display::{DisplayTransform, Profile};
use apertrust_display::ScreenColour;
use eframe::egui;
use egui::epaint::{Color32, ColorImage, ImageData, TextureId, shape_transform};

/// `display.profile`'s value for the display's own profile, as the system tells it: none
/// where the system converts the window, sRGB where it says nothing.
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

    /// Its cells, in `apertrust_color::display`'s order, as a shader reads them
    /// (`display_colour.wgsl`).
    pub fn cells(&self) -> &[[f32; 3]] {
        self.transform.cells()
    }

    /// `colour`, premultiplied sRGB as egui keeps it, in the display's: unpremultiplied,
    /// converted and premultiplied again, its alpha kept. Opaque colours and additive ones,
    /// of no alpha, need no unpremultiplying; transparent stays transparent, whatever the
    /// display makes of black.
    pub fn colour(&self, colour: Color32) -> Color32 {
        if colour == Color32::TRANSPARENT {
            return colour;
        }
        let [r, g, b, a] = colour.to_array();
        if a == 0 || a == 255 {
            let [r, g, b] = self.rgb([r, g, b]);
            return Color32::from_rgba_premultiplied(r, g, b, a);
        }
        let [r, g, b, a] = colour.to_srgba_unmultiplied();
        let [r, g, b] = self.rgb([r, g, b]);
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    /// 8-bit sRGB in the display's, rounded to 8 bits.
    fn rgb(&self, rgb: [u8; 3]) -> [u8; 3] {
        let display = self.transform.apply(rgb.map(|v| f32::from(v) / 255.0));
        display.map(|v| (v * 255.0).round() as u8)
    }

    /// Converts every pixel of `image`.
    fn image(&self, image: &mut ColorImage) {
        for pixel in image.pixels_mut() {
            *pixel = self.colour(*pixel);
        }
    }

    /// Converts what `output` hands the painter: every shape's colours, a callback's
    /// excepted, which converts its own pixels, and every image uploaded but the font
    /// atlas's.
    pub fn output(&'static self, output: &mut egui::FullOutput) {
        let convert = move |colour: &mut Color32| {
            // Text's mark for its fallback colour, which is converted itself.
            if *colour != Color32::PLACEHOLDER {
                *colour = self.colour(*colour);
            }
        };
        for clipped in &mut output.shapes {
            shape_transform::adjust_colors(&mut clipped.shape, convert);
        }
        for (id, deltas) in &mut output.textures_delta.set {
            if *id == TextureId::Managed(0) {
                continue;
            }
            for delta in deltas {
                let ImageData::Color(image) = &mut delta.image;
                self.image(Arc::make_mut(image));
            }
        }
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
/// for, the main window's screen as the system last told it, and the transform built for
/// them.
#[derive(Clone, Debug)]
pub struct Display(Arc<Mutex<State>>);

#[derive(Debug)]
struct State {
    asked: String,
    screen: ScreenColour,
    /// How many builds were asked for: a build asked for before the last is dropped.
    builds: u64,
    applied: Applied,
}

impl Default for Display {
    /// The display's own profile, its screen not read yet, so sRGB: no conversion.
    fn default() -> Self {
        let screen = ScreenColour::Unknown {
            why: "not read yet".to_owned(),
        };
        let applied = Applied {
            generation: 0,
            conversion: None,
            about: from_screen(&screen).1.into(),
        };
        Display(Arc::new(Mutex::new(State {
            asked: SYSTEM.to_owned(),
            screen,
            builds: 0,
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
        let mut state = self.lock();
        if state.asked == profile {
            return;
        }
        profile.clone_into(&mut state.asked);
        self.build(state, wake);
    }

    /// Follows `screen`, the main window's screen as the system tells it: where it differs
    /// from the one last told and `display.profile` is `system`, its transform is built and
    /// swapped in as [`Display::follow`]'s is. An ICC file's path still wins.
    pub fn follow_screen(&self, screen: ScreenColour, wake: impl Fn() + Send + 'static) {
        let mut state = self.lock();
        if state.screen == screen {
            return;
        }
        state.screen = screen;
        if state.asked == SYSTEM {
            self.build(state, wake);
        }
    }

    /// Builds the transform of what `state` asks for on a thread of its own and swaps it
    /// in, unless another is asked for meanwhile.
    fn build(&self, mut state: std::sync::MutexGuard<'_, State>, wake: impl Fn() + Send + 'static) {
        state.builds += 1;
        let (display, build) = (self.clone(), state.builds);
        let (profile, screen) = (state.asked.clone(), state.screen.clone());
        drop(state);
        let built = std::thread::Builder::new()
            .name("display profile".into())
            .spawn(move || {
                let (transform, about) = transform(&profile, &screen);
                let mut state = display.lock();
                if state.builds == build {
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

    /// `transform` swapped in as a built one is, `about` what the log says of it: a test's,
    /// made otherwise than from a profile.
    #[cfg(test)]
    pub fn swap(&self, transform: Option<DisplayTransform>, about: &str) {
        let mut state = self.lock();
        state.applied = Applied {
            generation: state.applied.generation + 1,
            conversion: transform.map(Lut::of),
            about: about.into(),
        };
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The transform from sRGB to the display's profile, and what the log says of it: for
/// `profile`, `display.profile`'s value, the system's, `screen`, or the ICC file it names;
/// none for a file that cannot be read as a profile, which is warned of.
fn transform(profile: &str, screen: &ScreenColour) -> (Option<DisplayTransform>, String) {
    if profile == SYSTEM {
        return from_screen(screen);
    }
    let path = Path::new(profile);
    let name = apertrust_base::fs::file_name(path).to_string();
    let read = std::fs::read(path).map_err(|e| e.to_string());
    match read.and_then(|icc| from_icc(&icc, &name)) {
        Ok(made) => made,
        Err(e) => {
            tracing::warn!(target: "gpu", "display profile {profile} not read: {e}; sRGB taken");
            (None, format!("{name} unread, sRGB, no transform"))
        }
    }
}

/// The transform from sRGB to the screen's colour as the system tells it, and what the log
/// says of it: none where the system converts or says nothing, and for a profile that cannot
/// be read, which is warned of.
fn from_screen(screen: &ScreenColour) -> (Option<DisplayTransform>, String) {
    match screen {
        ScreenColour::SystemConverts { by } => {
            (None, format!("{SYSTEM}, converted by {by}, no transform"))
        }
        ScreenColour::Unknown { why } => (None, format!("{SYSTEM}, sRGB ({why}), no transform")),
        ScreenColour::Profile {
            icc,
            output,
            source,
        } => {
            let output = output.as_deref().unwrap_or("its screen");
            match from_icc(icc, output) {
                Ok((transform, about)) => (transform, format!("{SYSTEM}, {about}, from {source}")),
                Err(e) => {
                    tracing::warn!(target: "gpu", "screen profile from {source} not read: {e}; sRGB taken");
                    (
                        None,
                        format!("{SYSTEM}, {output}'s profile unread, sRGB, no transform"),
                    )
                }
            }
        }
    }
}

/// The transform from sRGB to the ICC profile `icc`, and what the log says of it, `name`
/// naming it after its description.
fn from_icc(icc: &[u8], name: &str) -> Result<(Option<DisplayTransform>, String), String> {
    let display = Profile::from_icc(icc).map_err(|e| e.to_string())?;
    let transform = DisplayTransform::new(&Profile::srgb(), &display).map_err(|e| e.to_string())?;
    let description = display.description().unwrap_or_else(|| name.to_owned());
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
    Ok((
        transform,
        format!("{description} ({name}), {kind}, {converts}"),
    ))
}

/// A window's display colour, an egui plugin on its context: it takes the display's
/// transform as each pass begins, where a new one was swapped in, saying so under `-d gpu`
/// once for each, and converts the pass's output with it.
pub struct Colours {
    display: Display,
    /// The window's name in the log.
    window: String,
    /// The generation taken last; none before the first pass.
    seen: Option<u64>,
    /// The conversion taken last, which the app's clear colour reads too.
    taken: Taken,
}

/// The conversion a window took as its pass began, for what the app draws outside egui's
/// output: the clear colour.
#[derive(Clone, Debug, Default)]
pub struct Taken(Arc<Mutex<Conversion>>);

impl Taken {
    fn get(&self) -> Conversion {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, conversion: Conversion) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = conversion;
    }

    /// The clear colour `colour` in the display's ([`clear_colour`]).
    pub fn clear(&self, colour: [f32; 4]) -> [f32; 4] {
        clear_colour(self.get(), colour)
    }
}

/// The clear colour `colour`, normalised sRGB with premultiplied alpha as egui-wgpu takes
/// it, through `conversion`.
fn clear_colour(conversion: Conversion, colour: [f32; 4]) -> [f32; 4] {
    let Some(lut) = conversion else {
        return colour;
    };
    let [r, g, b, a] = colour.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    lut.colour(Color32::from_rgba_premultiplied(r, g, b, a))
        .to_normalized_gamma_f32()
}

/// The clear colour `colour` of `ctx`'s window, in the display's as the pass just run took
/// it: a dialog window's, whose host draws it.
pub fn clear(ctx: &egui::Context, colour: [f32; 4]) -> [f32; 4] {
    clear_colour(conversion(ctx), colour)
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
        self.taken.set(applied.conversion);
        let ctx = ui.ctx();
        ctx.data_mut(|d| d.insert_temp(conversion_id(), applied.conversion));
        apertrust_ui::set_display_generation(ctx, applied.generation);
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(lut) = self.taken.get() {
            lut.output(output);
        }
    }
}

/// Converts the colours of `ctx`'s window, named `window` in the log, to `display`'s
/// profile from its next pass; returns what it takes, for the app's clear colour.
pub fn install(ctx: &egui::Context, display: &Display, window: impl Into<String>) -> Taken {
    let taken = Taken::default();
    ctx.add_plugin(Colours {
        display: display.clone(),
        window: window.into(),
        seen: None,
        taken: taken.clone(),
    });
    taken
}

/// Converts the colours of a dialog's window, `ctx`'s, named `window` in the log, to the
/// profile the main window's, `main`'s, follows. Nothing where the main window has no
/// plugin, as in a test of a dialog alone.
pub fn install_like(ctx: &egui::Context, main: &egui::Context, window: impl Into<String>) {
    if let Some(display) = display(main) {
        let _ = install(ctx, &display, window);
    }
}

/// The display `ctx`'s window follows; none where it has no plugin.
pub fn display(ctx: &egui::Context) -> Option<Display> {
    ctx.with_plugin(|colours: &mut Colours| colours.display.clone())
}

/// Follows `profile`, `display.profile`'s value, in `ctx`'s window and the dialogs' that
/// convert as it does ([`Display::follow`]), its next frame asked for once it is built.
pub fn follow(ctx: &egui::Context, profile: &str) {
    let wake = ctx.clone();
    if let Some(display) = display(ctx) {
        display.follow(profile, move || wake.request_repaint());
    }
}

/// Follows `screen`, the main window's screen as the system tells it, in `ctx`'s window and
/// the dialogs' that convert as it does ([`Display::follow_screen`]), its next frame asked
/// for once its transform is built.
pub fn follow_screen(ctx: &egui::Context, screen: ScreenColour) {
    let wake = ctx.clone();
    if let Some(display) = display(ctx) {
        display.follow_screen(screen, move || wake.request_repaint());
    }
}

/// What `ctx`'s window converts with in the pass under way: none before its plugin's
/// first pass.
pub fn conversion(ctx: &egui::Context) -> Conversion {
    ctx.data(|d| d.get_temp::<Conversion>(conversion_id()))
        .flatten()
}

fn conversion_id() -> egui::Id {
    egui::Id::unique("display colour conversion")
}

#[cfg(test)]
mod tests;
