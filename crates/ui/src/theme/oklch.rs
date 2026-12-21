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

//! OKLCH, the polar form of Björn Ottosson's OKLab (<https://bottosson.github.io/posts/oklab/>,
//! his matrices), in which the accent's family moves a colour's lightness ([`super::accent`]).
//! The interface's colours only: the photo's colour science is `apertrust-color`'s, which the
//! design system may not depend on.

use egui::Color32;

/// A colour's lightness, from 0 (black) to 1 (white), its chroma and its hue in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

/// How far outside 0 to 1 a linear channel may fall and still count as inside sRGB: what
/// the round trip through `f32` adds to a colour that was inside.
const SLACK: f32 = 1e-4;

impl Oklch {
    /// An sRGB colour's, its alpha left out.
    pub fn of(colour: Color32) -> Oklch {
        let [r, g, b, _] = colour
            .to_srgba_unmultiplied()
            .map(|v| linear(f32::from(v) / 255.0));
        let l = 0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b;
        let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
        let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
        let [l, m, s] = [l, m, s].map(f32::cbrt);
        let lightness = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Oklch {
            l: lightness,
            c: a.hypot(b),
            h: b.atan2(a),
        }
    }

    /// How far apart two colours are in OKLab, the straight distance between them in
    /// lightness and the two colour axes, so that a grey and a colour of the same lightness
    /// are apart by the colour's chroma.
    pub fn distance(self, other: Oklch) -> f32 {
        let axes = |o: Oklch| (o.c * o.h.cos(), o.c * o.h.sin());
        let ((a, b), (a2, b2)) = (axes(self), axes(other));
        (self.l - other.l).hypot((a - a2).hypot(b - b2))
    }

    /// This colour with its lightness moved by `by`: past 0 or 1 where it is moved so far,
    /// which [`Oklch::to_srgb`] shows as black or white.
    pub fn lighter(self, by: f32) -> Oklch {
        Oklch {
            l: self.l + by,
            ..self
        }
    }

    /// The opaque sRGB colour nearest it at its lightness and hue: its chroma reduced, as
    /// little as it takes, where sRGB cannot show it.
    pub fn to_srgb(self) -> Color32 {
        let l = self.l.clamp(0.0, 1.0);
        let inside = |c: f32| {
            linear_rgb(l, c, self.h)
                .iter()
                .all(|&v| (-SLACK..=1.0 + SLACK).contains(&v))
        };
        let chroma = if inside(self.c) {
            self.c
        } else {
            let (mut within, mut beyond) = (0.0, self.c);
            for _ in 0..24 {
                let mid = f32::midpoint(within, beyond);
                if inside(mid) {
                    within = mid;
                } else {
                    beyond = mid;
                }
            }
            within
        };
        let [r, g, b] = linear_rgb(l, chroma, self.h)
            .map(|v| (encoded(v.clamp(0.0, 1.0)) * 255.0).round() as u8);
        Color32::from_rgb(r, g, b)
    }
}

/// OKLCH to linear sRGB, which may fall outside 0 to 1.
fn linear_rgb(l: f32, c: f32, h: f32) -> [f32; 3] {
    let (a, b) = (c * h.cos(), c * h.sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let [l, m, s] = [l_, m_, s_].map(|v| v * v * v);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// sRGB's transfer function, from an encoded channel to linear light, and back.
fn linear(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every colour of a grid over sRGB, its corners and greys among them, comes back as it
    /// went in.
    #[test]
    fn srgb_comes_back_as_it_went_in() {
        let steps = (0..=255).step_by(15).chain([1, 254]);
        for r in steps.clone() {
            for g in steps.clone() {
                for b in steps.clone() {
                    let colour = Color32::from_rgb(r, g, b);
                    assert_eq!(Oklch::of(colour).to_srgb(), colour);
                }
            }
        }
    }

    /// Ottosson's published values: white at lightness 1, black at 0, a grey with no chroma.
    #[test]
    fn white_black_and_grey_are_where_oklab_puts_them() {
        let white = Oklch::of(Color32::WHITE);
        assert!((white.l - 1.0).abs() < 1e-3 && white.c < 1e-3, "{white:?}");
        let black = Oklch::of(Color32::BLACK);
        assert!(black.l.abs() < 1e-6 && black.c < 1e-6, "{black:?}");
        assert!(Oklch::of(Color32::from_gray(128)).c < 1e-3);
        // sRGB's red: L 0.628, C 0.258, h 29.2°.
        let red = Oklch::of(Color32::from_rgb(255, 0, 0));
        assert!((red.l - 0.628).abs() < 1e-3, "{red:?}");
        assert!((red.c - 0.2577).abs() < 1e-3, "{red:?}");
        assert!((red.h.to_degrees() - 29.23).abs() < 0.1, "{red:?}");
    }

    /// A colour sRGB cannot show keeps its lightness and hue and loses chroma.
    #[test]
    fn a_colour_outside_srgb_loses_chroma_alone() {
        let red = Oklch::of(Color32::from_rgb(255, 0, 0));
        let lighter = red.lighter(0.2);
        let shown = Oklch::of(lighter.to_srgb());
        assert!((shown.l - lighter.l).abs() < 0.01, "{shown:?}");
        assert!((shown.h - lighter.h).abs() < 0.05, "{shown:?}");
        assert!(shown.c < lighter.c, "{shown:?}");
        assert_eq!(red.lighter(2.0).to_srgb(), Color32::WHITE);
        assert_eq!(red.lighter(-2.0).to_srgb(), Color32::BLACK);
    }
}
