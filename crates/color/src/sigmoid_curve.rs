// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/sigmoid.c)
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

//! Sigmoid's curve (darktable `src/iop/sigmoid.c`: the curve part of `commit_params` and
//! `_generalized_loglogistic_sigmoid`): a generalised log-logistic curve, fitted so it sends
//! 0 to the display's black, middle grey to itself and infinity to the display's white,
//! with the contrast's slope at middle grey.
//!
//! The operation's setup (`apertrust-op-sigmoid`) packs its coefficients for the kernel;
//! Dynamic range's Sigmoid draws it on its read-only strip (decision 125's rule, for a
//! curve). It runs on the CPU, never on a pixel.
//!
//! The fit follows the f32 arithmetic of darktable's macOS release build, compiled by
//! clang, as its `libsigmoid.so` computes it, because its finite differences magnify the
//! last bit of every value they take (`docs/ports/sigmoid.md`, Precision). Where
//! darktable's f32 curve then breaks down, its film response or paper exposure leaving
//! f32's range, it finds where in f32, for the kernel to render the breakdown as darktable
//! does.

/// darktable `MIDDLE_GREY`: the grey the curve keeps, in the scene and on the display.
pub const MIDDLE_GREY: f32 = 0.1845;

/// The span of Dynamic range's Sigmoid strip in EV from middle grey, its left to its right:
/// the scene's light its curve is drawn over.
pub const STRIP_EV: [f32; 2] = [-8.0, 8.0];

/// The settings the curve depends on: darktable params version 3's curve fields, under
/// their names, the targets percentages as darktable stores them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSettings {
    pub middle_grey_contrast: f32,
    pub contrast_skewness: f32,
    pub display_white_target: f32,
    pub display_black_target: f32,
}

/// `powf` as f64 `pow` rounded once to f32. darktable calls its C library's `powf`, which
/// can be an ulp away from this (Apple's for about 0.6% of arguments) and differs between
/// platforms; the fit's finite differences magnify that ulp, so the platform's own `powf`
/// would make the curve differ between platforms. `f64::powf` calls the platform's `pow`
/// too, but its last bit decides the f32 result only near an f32 halfway point, about one
/// argument in 10^8.
fn powf(x: f32, y: f32) -> f32 {
    f64::from(x).powf(f64::from(y)) as f32
}

/// darktable's NaN check in `_generalized_loglogistic_sigmoid`: a NaN, which `inf / inf`
/// gives, becomes the curve's magnitude.
fn or_magnitude(value: f32, magnitude: f32) -> f32 {
    if value.is_nan() { magnitude } else { value }
}

// The fit's constants as darktable's release build (-ffast-math) folds them.

/// The points of the fit's central differences, `MIDDLE_GREY ± delta`, delta 1e-6.
const GREY_ABOVE: f32 = MIDDLE_GREY + 1e-6;
const GREY_BELOW: f32 = MIDDLE_GREY - 1e-6;
/// `1 / (2 delta)`: the build multiplies by it where the source divides by 2 and delta.
const HALF_INVERSE_DELTA: f32 = 500_000.0;
/// The build's `0.01f * target / MIDDLE_GREY`: `target * (0.01f * (1 / MIDDLE_GREY))`.
const PERCENT_OVER_GREY: f32 = 0.01 * (1.0 / MIDDLE_GREY);

/// Where darktable's f32 paper exposure P lies, which decides how its curve breaks down
/// at the ranges' corners (`docs/ports/sigmoid.md`, Precision).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperExposure {
    /// Finite and positive: the curve, but the target white where the film response F
    /// overflows (`inf / inf`, darktable's NaN check) and black where it underflows to 0.
    Finite,
    /// Overflowed: `F / inf` is 0, black, but the target white where F overflows too.
    Infinite,
    /// Underflowed to 0: `F / F` is 1, or `0 / 0` darktable's NaN check, so the target
    /// white everywhere.
    Zero,
}

impl PaperExposure {
    pub fn of(paper_exposure: f32) -> Self {
        if paper_exposure.is_infinite() {
            Self::Infinite
        } else if paper_exposure == 0.0 {
            Self::Zero
        } else {
            Self::Finite
        }
    }

    /// The kernel's value (`sigmoid.slang`).
    pub fn to_kernel(self) -> u32 {
        match self {
            Self::Finite => 0,
            Self::Infinite => 1,
            Self::Zero => 2,
        }
    }
}

/// The generalised log-logistic curve, `white · (F / (P + F))^q` with `F = (fog + x)^p`
/// (darktable `_generalized_loglogistic_sigmoid`): its coefficients, a pure function of
/// the settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    /// The display's white and black, as fractions: the curve's limits.
    pub white_target: f32,
    pub black_target: f32,
    /// darktable's `paper_exposure` P, in f32 as its build computes it: infinite or 0
    /// where the fit leaves f32's range.
    pub paper_exposure: f32,
    /// The log2 of the paper exposure from the same f32 terms, in f64: finite for every
    /// setting. The kernel takes this.
    pub log2_paper_exposure: f32,
    pub film_fog: f32,
    /// p, which darktable fits to the contrast.
    pub film_power: f32,
    /// q, `5^-skew`.
    pub paper_power: f32,
    /// The smallest film value `fog + x` whose film response `powf` overflows f32, or
    /// f32's largest value where none does, which no clamped input reaches.
    pub film_overflow: f32,
    /// The largest film value whose film response `powf` rounds to 0, or 0 where only 0
    /// does.
    pub film_underflow: f32,
}

impl Curve {
    /// darktable `commit_params`, the curve's part, in its build's f32 arithmetic: the fit
    /// makes the curve send 0 to the target black, middle grey to itself and infinity to
    /// the target white, with the slope at middle grey the contrast's, whatever the skew,
    /// wherever its f32 arithmetic holds. Where it breaks down ([`Curve::film_overflow`],
    /// [`Curve::film_underflow`]), as at contrast 10, skew −1 and a target of 20 % to 15 %,
    /// the curve gives darktable's result, which can send every input to the target white.
    pub fn new(s: &CurveSettings) -> Self {
        // The reference: no skew, a display from 0 to 1 and no fog, at film power c, whose
        // slope at grey is the one to reach.
        let contrast = s.middle_grey_contrast;
        let reference_exposure = powf(MIDDLE_GREY, contrast) * (1.0 / MIDDLE_GREY - 1.0);
        let reference = |grey: f32| {
            let film = powf(grey, contrast);
            or_magnitude(film / (reference_exposure + film), 1.0)
        };
        let reference_slope = (reference(GREY_ABOVE) - reference(GREY_BELOW)) * HALF_INVERSE_DELTA;

        // The skewed curve at film power 1; its slope sets the film power.
        let paper_power = powf(5.0, -s.contrast_skewness);
        let white_target = 0.01 * s.display_white_target;
        let black_target = 0.01 * s.display_black_target;
        // White over grey to the power 1 / q, the white-grey relation plus 1.
        let white_over_grey = powf(
            s.display_white_target * PERCENT_OVER_GREY,
            1.0 / paper_power,
        );
        let skewed = |grey: f32| {
            // The build folds the paper exposure `MIDDLE_GREY · relation` into the sum
            // with `grey`: `MIDDLE_GREY · white_over_grey + (grey − MIDDLE_GREY)`.
            let ratio = grey / (MIDDLE_GREY * white_over_grey + (grey - MIDDLE_GREY));
            or_magnitude(powf(ratio, paper_power) * white_target, white_target)
        };
        let skewed_slope = (skewed(GREY_ABOVE) - skewed(GREY_BELOW)) * HALF_INVERSE_DELTA;
        let film_power = reference_slope / skewed_slope;

        let white_grey_relation = white_over_grey - 1.0;
        let white_black_relation = powf(black_target / white_target, -1.0 / paper_power) - 1.0;
        let inverse_film_power = 1.0 / film_power;
        let grey_term = powf(white_grey_relation, inverse_film_power);
        let film_fog =
            grey_term * MIDDLE_GREY / (powf(white_black_relation, inverse_film_power) - grey_term);
        let paper_exposure = powf(film_fog + MIDDLE_GREY, film_power) * white_grey_relation;
        let log2_paper_exposure = f64::from(film_power) * f64::from(film_fog + MIDDLE_GREY).log2()
            + f64::from(white_grey_relation).log2();

        // Where darktable's film response leaves f32's range, found in f32 here, so the
        // kernel compares film values and never tests for infinity.
        let response = |film: f32| powf(film, film_power);
        let film_overflow = first_positive(|film| response(film).is_infinite()).unwrap_or(f32::MAX);
        let film_underflow = first_positive(|film| response(film) > 0.0)
            .map_or(0.0, |film| film.next_down().max(0.0));

        Self {
            white_target,
            black_target,
            paper_exposure,
            log2_paper_exposure: log2_paper_exposure as f32,
            film_fog,
            film_power,
            paper_power,
            film_overflow,
            film_underflow,
        }
    }

    pub fn paper(&self) -> PaperExposure {
        PaperExposure::of(self.paper_exposure)
    }

    /// The curve as the kernel computes it: darktable's breakdown where its film response
    /// or paper exposure leaves f32's range ([`PaperExposure`]), and otherwise the log
    /// domain, where `F / (P + F)` is `1 / (1 + 2^u)` with `u = log2 P − p · log2(fog + x)`.
    pub fn eval(&self, x: f32) -> f32 {
        let film = self.film_fog + x.max(0.0);
        if film >= self.film_overflow || self.paper() == PaperExposure::Zero {
            return self.white_target;
        }
        if film <= self.film_underflow || self.paper() == PaperExposure::Infinite {
            return 0.0;
        }
        let u = self.log2_paper_exposure - self.film_power * film.log2();
        // log2(1 + 2^u), without overflowing 2^u.
        let softplus = if u > 0.0 {
            u + (1.0 + (-u).exp2()).log2()
        } else {
            (1.0 + u.exp2()).log2()
        };
        self.white_target * (-self.paper_power * softplus).exp2()
    }

    /// darktable `_generalized_loglogistic_sigmoid` in f32, as its CPU path computes it,
    /// for comparisons.
    pub fn darktable(&self, x: f32) -> f32 {
        let film = powf(self.film_fog + x.max(0.0), self.film_power);
        let paper = self.white_target * powf(film / (self.paper_exposure + film), self.paper_power);
        or_magnitude(paper, self.white_target)
    }
}

/// The smallest positive f32 for which `holds`, a test that holds from some value up, is
/// true, or `None`: a binary search over the bit patterns, which rise with the values.
fn first_positive(holds: impl Fn(f32) -> bool) -> Option<f32> {
    let (mut low, mut high) = (1u32, f32::MAX.to_bits());
    if !holds(f32::from_bits(high)) {
        return None;
    }
    while low < high {
        let middle = low + (high - low) / 2;
        if holds(f32::from_bits(middle)) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Some(f32::from_bits(low))
}

#[cfg(test)]
mod tests;
