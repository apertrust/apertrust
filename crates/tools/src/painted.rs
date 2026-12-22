// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2022-2026  darktable developers (ported from src/iop/agx.c, src/iop/colorequal.c and src/iop/primaries.c)
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c)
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

//! The colours of a painted slider track (`docs/tools/primaries.md`): darktable's tracks of
//! Primaries, which show the colour each value gives (`_paint_hue_slider`,
//! `_paint_purity_slider` in `src/iop/primaries.c`). A track's stops are darktable's, at
//! [`STOPS`] places evenly across the control's whole range, whatever part of it the track
//! shows; the app hands them to the slider as a ramp over the range, which places them over
//! the span the row shows, the soft range or what a value widened it to, as darktable's
//! baseline does (`_draw_baseline`). Plain functions of the
//! track's definition and numbers, so the app, which draws them, needs no more.
//!
//! The Colour Equalizer's node tracks are here too (`_draw_sliders_saturation_gradient`
//! and its siblings in `src/iop/colorequal.c`), painted in its own colours
//! ([`apertrust_color::colour_equalizer::Gradients`]).
//!
//! Colour Calibration's Hue row's track is here too (`_update_xy_color`,
//! `src/iop/channelmixerrgb.c`): the custom light at each hue, as its swatch paints it.
//!
//! AgX's per-colour tracks are here too, [`agx_stops`]: darktable's HSV ramps of each
//! primary's purity and hue (`_paint_slider_gradient`, `src/iop/agx.c`), whose colours are
//! display values as they are, and whose stops it places by its soft range over the hard one.
//!
//! The working profile is linear Rec2020, the one every tool works in, and the display is
//! taken as sRGB, as the pickers' patches and the lightness ramp are painted: a wide-gamut
//! display's own profile is not used.

use std::f32::consts::PI;
use std::sync::OnceLock;

use apertrust_color::colour_equalizer::{Gradients, SLIDER_BRIGHTNESS, hue_node};
use apertrust_color::illuminants::illuminant_xy_to_rgb;
use apertrust_color::{self as color, RgbSpace};

use crate::Track;
use crate::definition::NodeChannel;
use crate::processing::colour_calibration::from_hue_chroma;

/// darktable's number of stops of a painted slider, `DT_BAUHAUS_SLIDER_MAX_STOPS`.
pub const STOPS: usize = 20;

/// darktable's `RAD_2_DEG`, which the hue sliders show their parameter in.
const RAD_2_DEG: f32 = (180.0 / std::f64::consts::PI) as f32;

/// How much a primary is brought towards white for the hue track, so a hue slider's band
/// is not as bright as the primary (`_paint_hue_slider`'s 0.4).
const HUE_DESATURATION: f32 = 0.4;

/// One of the working profile's primaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Primary {
    Red,
    Green,
    Blue,
}

impl Primary {
    fn index(self) -> usize {
        match self {
            Primary::Red => 0,
            Primary::Green => 1,
            Primary::Blue => 2,
        }
    }

    /// The hue AgX's tracks start from, in degrees: red 0°, green 120°, blue 240°
    /// (`red_hue`, `green_hue`, `blue_hue` in `agx.c`'s `gui_init`).
    fn hue(self) -> f32 {
        120.0 * self.index() as f32
    }
}

/// The colours of `track`, a painted one, for a control shown over `hard` in the units it
/// shows, each as encoded sRGB, 0 to 1, at [`STOPS`] places evenly across the range. `hue`
/// is the current value of the control a track follows, in degrees: the hue a purity track
/// follows, a node's Range shift. `None` where
/// `track` is not one of these.
pub fn stops(track: Track, hard: (f32, f32), hue: f32) -> Option<[[f32; 3]; STOPS]> {
    let range = hard.1 - hard.0;
    Some(match track {
        Track::PrimaryHue(primary) => painted(|stop| {
            let angle = (hard.0 + stop * range) / RAD_2_DEG;
            let linear = rotated(primary, angle, HUE_DESATURATION);
            linear.map(color::srgb_transfer)
        }),
        Track::PrimaryPurity { primary, .. } => {
            let end = rotated(primary, hue / RAD_2_DEG, 0.0);
            // The shown value is 100 times the parameter less 100.
            let (low, range) = ((hard.0 + 100.0) / 100.0, range / 100.0);
            painted(|stop| from_white(end, (low + stop * range).min(1.0)))
        }
        Track::TintPurity { .. } => {
            let end = rotated(Primary::Red, hue / RAD_2_DEG, 0.0);
            let (low, range) = (hard.0 / 100.0, range / 100.0);
            painted(|stop| from_white(end, (low + stop * TINT_REACH * range).min(1.0)))
        }
        Track::Node { channel, node, .. } => node_stops(channel, node, hue),
        Track::IlluminantHue => painted(|stop| illuminant_at(stop * ILLUM_X_MAX)),
        _ => return None,
    })
}

/// darktable `ILLUM_X_MAX`: the custom light's hue runs from 0° to 360°
/// (`channelmixerrgb.c:77` at the commit decision 27 names).
const ILLUM_X_MAX: f32 = 360.0;

/// The custom light at the hue `degrees` as Colour Calibration's Hue row paints it
/// (`_update_xy_color`, `channelmixerrgb.c:3669-3706` at the commit decision 27 names):
/// CIE LCh(uv) at L 100 and chroma 50 to x and y (`dt_Lch_to_xyY`, [`from_hue_chroma`]),
/// then its swatch's colour (`illuminant_xy_to_RGB`): linear Rec709 divided by its largest
/// channel, a negative one taken to 0, which darktable hands its slider as they are, so
/// encoded sRGB here.
fn illuminant_at(degrees: f32) -> [f32; 3] {
    let [x, y] = from_hue_chroma([f64::from(degrees), 50.0]);
    illuminant_xy_to_rgb([x as f32, y as f32])
}

/// darktable's width of AgX's hue tracks on each side of the primary's hue, in degrees
/// (`hue_range_deg` in `_update_hsv_for_hue`).
const AGX_HUE_RANGE: f32 = 60.0;

/// The saturation of AgX's hue tracks (`_update_hsv_for_hue`).
const AGX_HUE_SATURATION: f32 = 0.7;

/// AgX's track, one of [`Track::AgxPurity`] and [`Track::AgxHue`], as darktable paints it
/// (`_paint_slider_gradient`): at each of [`STOPS`] places across the slider's soft range
/// `soft` its HSV ramp's colour through `dt_HSV_2_RGB`, as the display shows it, with its
/// place in the hard range `hard`, 0 to 1: bauhaus paints by the soft limits, so darktable
/// rescales each stop from the soft range onto the hard one (`value_in_hard_range`), and
/// the part of the track in view, the soft range, shows the whole ramp. `soft` and `hard`
/// are in the units the control shows. `None` for any other track.
pub fn agx_stops(
    track: Track,
    hard: (f32, f32),
    soft: (f32, f32),
) -> Option<[(f32, [f32; 3]); STOPS]> {
    let ramp = match track {
        Track::AgxPurity { primary, attenuate } => Ramp::Purity {
            hue: primary.hue(),
            attenuate,
        },
        Track::AgxHue { primary, reverse } => Ramp::Hue {
            hue: primary.hue(),
            reverse,
        },
        _ => return None,
    };
    Some(std::array::from_fn(|stop| {
        let position = stop as f32 / (STOPS - 1) as f32;
        let in_soft_range = soft.0 + position * (soft.1 - soft.0);
        let in_hard_range = (in_soft_range - hard.0) / (hard.1 - hard.0);
        (in_hard_range, hsv_to_rgb(ramp.hsv(position)))
    }))
}

/// One of AgX's two kinds of ramp, of a primary's `hue` in degrees.
#[derive(Clone, Copy)]
enum Ramp {
    Purity { hue: f32, attenuate: bool },
    Hue { hue: f32, reverse: bool },
}

impl Ramp {
    /// The ramp's HSV colour `position` of the way along the track, 0 to 1
    /// (`_update_hsv_for_purity`, `_update_hsv_for_hue`).
    fn hsv(self, position: f32) -> [f32; 3] {
        match self {
            // The hue, the saturation rising along the track, or falling where it
            // attenuates, at full value.
            Ramp::Purity { hue, attenuate } => {
                let saturation = if attenuate { 1.0 - position } else { position };
                [hue / 360.0, saturation, 1.0]
            }
            // The hue offset by −60° to +60° along the track, reversed where `reverse`, at
            // 70 % saturation and full value.
            Ramp::Hue { hue, reverse } => {
                let mut offset = -AGX_HUE_RANGE + position * (2.0 * AGX_HUE_RANGE);
                if reverse {
                    offset = -offset;
                }
                [
                    (hue + offset + 360.0) % 360.0 / 360.0,
                    AGX_HUE_SATURATION,
                    1.0,
                ]
            }
        }
    }
}

/// `dt_HSV_2_RGB` (`colorspaces_inline_conversions.h`): hue, saturation and value, each 0
/// to 1, to RGB, "almost straight from" the Wikipedia article, six sectors of the hue.
fn hsv_to_rgb([hue, saturation, value]: [f32; 3]) -> [f32; 3] {
    let chroma = saturation * value;
    let min = value - chroma;
    let scaled = hue * 6.0;
    let sector = scaled.floor();
    let fraction = scaled - sector;
    let top = chroma + min;
    let rising = fraction * chroma + min;
    let falling = top - fraction * chroma;
    match sector as usize {
        0 => [top, rising, min],
        1 => [falling, top, min],
        2 => [min, top, rising],
        3 => [min, falling, top],
        4 => [rising, min, top],
        _ => [top, min, falling],
    }
}

/// The colours of a Colour Equalizer node's track at [`STOPS`] places, darktable's, for the
/// node `node` with Range shift `shift`, in degrees: from grey to the node's hue on
/// Saturation (`_draw_sliders_saturation_gradient`), the hues round the node's, from half a
/// turn before it, on Hue (`_draw_sliders_hue_gradient`), and from dark to light in the
/// node's hue on Lightness (`_draw_sliders_brightness_gradient`, whose brightness starts at
/// 0.001 and ends at 1).
fn node_stops(channel: NodeChannel, node: usize, shift: f32) -> [[f32; 3]; STOPS] {
    static GRADIENTS: OnceLock<Gradients> = OnceLock::new();
    let gradients = GRADIENTS.get_or_init(Gradients::srgb);
    let (hue, s) = (hue_node(node, shift), gradients.max_saturation);
    painted(|stop| {
        gradients.colour(match channel {
            NodeChannel::Saturation => [hue, stop * s, SLIDER_BRIGHTNESS],
            NodeChannel::Hue => [hue - PI + stop * 2.0 * PI, s, SLIDER_BRIGHTNESS],
            NodeChannel::Lightness => [hue, s, stop * (1.0 - 0.001) + 0.001],
        })
    })
}

/// How many times the tint purity's range its track takes to reach the primary's colour,
/// the `saturation` `gui_changed` gives `_paint_purity_slider` (5), the others' 1.
const TINT_REACH: f32 = 5.0;

/// The colour of each stop, `colour` given the stop's place across the control's range,
/// 0 to 1 (`i / (DT_BAUHAUS_SLIDER_MAX_STOPS - 1)`).
fn painted(colour: impl Fn(f32) -> [f32; 3]) -> [[f32; 3]; STOPS] {
    std::array::from_fn(|i| colour(i as f32 / (STOPS - 1) as f32))
}

/// `primary` of the working profile rotated about the white by `angle` radians and moved
/// to the gamut's edge, as linear display RGB: its luminance dropped, brought into the
/// sRGB hull and `desaturate` closer to white there, then scaled to a largest channel of 1
/// (`_rotated_primary_to_display_RGB`). With the display taken as sRGB, the trip through
/// the sRGB profile to the display's is the identity.
fn rotated(primary: Primary, angle: f32, desaturate: f32) -> [f32; 3] {
    let chromaticities = RgbSpace::LINEAR_REC2020.chromaticities();
    let [x, y] =
        color::rotate_and_scale_primary(&chromaticities, 1.0, f64::from(angle), primary.index());
    // xyY with Y = 1 to XYZ.
    let (x, y) = (x as f32, y as f32);
    let xyz = [x / y, 1.0, (1.0 - x - y) / y];
    let mut rgb = color::xyz_to_rec709_d50(xyz);
    let lowest = rgb[0].min(rgb[1]).min(rgb[2]);
    let offset = -lowest.min(0.0) + desaturate;
    rgb = rgb.map(|c| c + offset);
    let display_offset = -rgb[0].min(rgb[1]).min(rgb[2]).min(0.0);
    let highest = rgb[0].max(rgb[1]).max(rgb[2]) + display_offset;
    rgb.map(|c| (c + display_offset) / highest)
}

/// The colour `t` of the way from white to `primary`, in linear light, encoded
/// (`_paint_purity_slider`'s interpolation, which the display cannot show at full purity
/// but gives an idea of the effect).
fn from_white(primary: [f32; 3], t: f32) -> [f32; 3] {
    primary.map(|c| color::srgb_transfer(1.0 - t + t * c))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HUE: (f32, f32) = (-180.0, 180.0);
    const PURITY: (f32, f32) = (-99.0, 400.0);

    fn near(a: [f32; 3], b: [f32; 3], within: f32) -> bool {
        (0..3).all(|c| (a[c] - b[c]).abs() <= within)
    }

    /// What darktable's arithmetic gives for a primary, by hand, to the Bradford adaptation's
    /// few thousandths: `primary` in linear Rec709 for a luminance of 1 (it sets Y = 1,
    /// which the offset of `desaturate` is measured from), lifted into the hull and
    /// scaled to a largest channel of 1, encoded.
    fn by_hand(primary: [f32; 3], desaturate: f32) -> [f32; 3] {
        linear_by_hand(primary, desaturate).map(color::srgb_transfer)
    }

    /// [`by_hand`], not yet encoded.
    fn linear_by_hand(primary: [f32; 3], desaturate: f32) -> [f32; 3] {
        let lowest = primary.iter().copied().fold(f32::MAX, f32::min);
        let offset = -lowest.min(0.0) + desaturate;
        let lifted = primary.map(|c| c + offset);
        let highest = lifted.iter().copied().fold(f32::MIN, f32::max);
        lifted.map(|c| c / highest)
    }

    /// Rec2020's red and green in linear Rec709 (the columns of its matrix to sRGB's) over
    /// their luminances, 0.2627 and 0.6780.
    const RED: [f32; 3] = [1.6605 / 0.2627, -0.1246 / 0.2627, -0.0182 / 0.2627];
    const GREEN: [f32; 3] = [-0.5876 / 0.6780, 1.1329 / 0.6780, -0.1006 / 0.6780];

    /// A hue's track is its primary turned through the range: over 0° to 180°, whose first
    /// stop is at 0°, it starts at the primary brought into the sRGB hull and 0.4 towards
    /// white, scaled to a largest channel of 1; there are the 20 stops of darktable's, and
    /// a whole turn ends where it began.
    #[test]
    fn a_hue_track_is_the_primary_turned_through_the_range() {
        let half = (0.0, 180.0);
        let red = stops_of(Track::PrimaryHue(Primary::Red), half);
        assert!(near(red[0], by_hand(RED, 0.4), 0.03), "{:?}", red[0]);
        let green = stops_of(Track::PrimaryHue(Primary::Green), half);
        assert!(near(green[0], by_hand(GREEN, 0.4), 0.03), "{:?}", green[0]);
        let turn = stops_of(Track::PrimaryHue(Primary::Red), HUE);
        assert!(near(turn[0], turn[STOPS - 1], 1e-3));
    }

    fn stops_of(track: Track, hard: (f32, f32)) -> [[f32; 3]; STOPS] {
        stops(track, hard, 0.0).unwrap()
    }

    /// A purity's track runs from white, at the range's low end almost white, to its
    /// primary, which it reaches by a fifth of the range and keeps: `min(low + stop ×
    /// range, 1)` in parameter units, 0.01 to 5 for a primary's.
    #[test]
    fn a_primary_s_purity_track_runs_from_white_to_the_primary_and_stays() {
        let track = Track::PrimaryPurity {
            primary: Primary::Red,
            hue: "red_hue",
        };
        let stops = stops(track, PURITY, 0.0).unwrap();
        let primary = by_hand(RED, 0.0);
        // 0.01 of the way: 1 − t + t × c, in linear light, encoded.
        let low = linear_by_hand(RED, 0.0).map(|c| color::srgb_transfer(0.99 + 0.01 * c));
        assert!(near(stops[0], low, 0.03), "{:?}", stops[0]);
        assert!(near(stops[STOPS - 1], primary, 0.03), "{:?}", stops[19]);
        // t reaches 1 at stop 4 (0.01 + 4/19 × 4.99 = 1.06), so the rest are one colour.
        assert!(stops[3] != stops[STOPS - 1]);
        assert!((4..STOPS).all(|i| stops[i] == stops[STOPS - 1]));
    }

    /// The tint's purity track takes a fifth of its range to reach the colour: stop 3's
    /// t is 3/19 × 5 × 0.99 = 0.78, stop 4's 1.04, held at 1.
    #[test]
    fn the_tint_s_purity_track_reaches_red_in_a_fifth_of_its_range() {
        let track = Track::TintPurity { hue: "tint_hue" };
        let stops = stops(track, (0.0, 99.0), 0.0).unwrap();
        assert!(near(stops[0], [1.0, 1.0, 1.0], 1e-5));
        assert!(stops[3] != stops[4]);
        assert!((4..STOPS).all(|i| stops[i] == stops[STOPS - 1]));
        assert!(near(stops[STOPS - 1], by_hand(RED, 0.0), 0.03));
    }

    /// A purity track follows its hue: green's at 0° ends in green, and turned by 120°
    /// the same track ends in what green's primary turns to at 120°, not in green.
    #[test]
    fn a_purity_track_follows_the_hue_it_is_given() {
        let track = Track::PrimaryPurity {
            primary: Primary::Green,
            hue: "green_hue",
        };
        let at = |hue: f32| stops(track, PURITY, hue).unwrap()[STOPS - 1];
        assert!(near(at(0.0), by_hand(GREEN, 0.0), 0.03), "{:?}", at(0.0));
        assert!(!near(at(120.0), at(0.0), 0.2));
        // 360° is the same direction again.
        assert!(near(at(360.0), at(0.0), 1e-3));
    }

    /// A Colour Equalizer node's track is darktable's (`_draw_sliders_*_gradient`, `_init_sliders`
    /// in `colorequal.c`): at the green node, with Range shift 0° and 12°, each stop is
    /// `_build_dt_UCS_HSB_gradients` of the hue `_get_hue_node` gives (`(k · 45° + shift + 20°)`
    /// in radians), written out here from the C: Saturation from 0 to the maximum at
    /// brightness 0.65, Hue from half a turn before the node's across a whole turn, Lightness
    /// from 0.001 to 1 at the maximum saturation.
    #[test]
    fn a_colour_equalizer_node_s_track_is_darktable_s_and_follows_range_shift() {
        let gradients = Gradients::srgb();
        let max = gradients.max_saturation;
        let k = 3;
        for shift in [0.0_f32, 12.0] {
            let node = (k as f32 * 360.0 / 8.0 + shift + 20.0).to_radians();
            let stop = |i: usize| i as f32 / (STOPS - 1) as f32;
            for channel in [
                NodeChannel::Saturation,
                NodeChannel::Hue,
                NodeChannel::Lightness,
            ] {
                let track = Track::Node {
                    channel,
                    node: k,
                    shift: "range_shift",
                };
                let painted = stops(track, (0.0, 1.0), shift).unwrap();
                for (i, colour) in painted.iter().enumerate() {
                    let t = stop(i);
                    let hsb = match channel {
                        NodeChannel::Saturation => [node, t * max, 0.65],
                        NodeChannel::Hue => [node - PI + t * 2.0 * PI, max, 0.65],
                        NodeChannel::Lightness => [node, max, t * (1.0 - 0.001) + 0.001],
                    };
                    // The hue's radians differ in the last bits between two routes.
                    let expected = gradients.colour(hsb);
                    assert!(near(*colour, expected, 1e-4), "{channel:?} {shift} {i}");
                }
            }
        }
        // Range shift moves the colours: the saturation track's end is another hue at 12°.
        let end = |shift: f32| {
            let track = Track::Node {
                channel: NodeChannel::Saturation,
                node: k,
                shift: "range_shift",
            };
            stops(track, (0.0, 2.0), shift).unwrap()[STOPS - 1]
        };
        assert!(!near(end(0.0), end(12.0), 0.02));
        // Its start is grey, whatever the hue.
        let track = Track::Node {
            channel: NodeChannel::Saturation,
            node: k,
            shift: "range_shift",
        };
        let [r, g, b] = stops(track, (0.0, 2.0), 12.0).unwrap()[0];
        assert!((r - g).abs() < 2e-3 && (g - b).abs() < 2e-3);
    }

    /// darktable's formula in f64, written out: L*u*v* at L 100 and chroma 50 to u′v′
    /// around its D50, to xy, to XYZ at Y = 1, to linear Rec709 through
    /// `xyz_to_srgb_transposed`, divided by its largest channel, a negative one taken to 0.
    fn illuminant_reference(degrees: f64) -> [f64; 3] {
        let h = degrees.to_radians();
        let u = 50.0 * h.cos() / 1300.0 + 0.20915914598542354;
        let v = 50.0 * h.sin() / 1300.0 + 0.488075320769787;
        let d = 6.0 * u - 16.0 * v + 12.0;
        let (x, y) = (9.0 * u / d, 4.0 * v / d);
        let xyz = [x / y, 1.0, (1.0 - x - y) / y];
        let m = [
            [3.1338561, -1.6168667, -0.4906146],
            [-0.9787684, 1.9161415, 0.0334540],
            [0.0719453, -0.2289914, 1.4052427],
        ];
        let rgb = m.map(|row| row[0] * xyz[0] + row[1] * xyz[1] + row[2] * xyz[2]);
        let largest = rgb[0].max(rgb[1]).max(rgb[2]);
        rgb.map(|c| (c / largest).max(0.0))
    }

    /// Colour Calibration's Hue row: each of the 20 stops is darktable's light at its hue,
    /// evenly over 0° to 360° whatever the range given, the ends included and the same.
    #[test]
    fn the_illuminant_hue_track_is_darktable_s_stops() {
        let track = stops(Track::IlluminantHue, (0.0, 360.0), 0.0).unwrap();
        for (i, got) in track.iter().enumerate() {
            let degrees = 360.0 * i as f64 / (STOPS - 1) as f64;
            let want = illuminant_reference(degrees);
            for (got_c, want_c) in got.iter().zip(want) {
                assert!(
                    (f64::from(*got_c) - want_c).abs() < 1e-5,
                    "stop {i} at {degrees}°: {got:?}, want {want:?}"
                );
            }
        }
        for (first, last) in track[0].iter().zip(track[STOPS - 1]) {
            assert!((first - last).abs() < 1e-5);
        }
    }

    /// Only these tracks are painted here.
    #[test]
    fn the_others_are_not_painted_here() {
        for track in [Track::Plain, Track::YrgHue, Track::Lightness, Track::Tint] {
            assert_eq!(stops(track, HUE, 0.0), None);
        }
    }

    /// AgX's tracks are painted over the soft range and placed in the hard one
    /// (`_paint_slider_gradient`): over a soft 20 to 80 of a hard 0 to 99, stop 0 is at
    /// 20/99, stop 19 at 80/99 and each between at `(20 + 60 i/19) / 99`, with the colours
    /// the full range gives, the ramp in view whole.
    #[test]
    fn an_agx_track_is_rescaled_from_the_soft_range_onto_the_hard_one() {
        let track = Track::AgxPurity {
            primary: Primary::Blue,
            attenuate: true,
        };
        let whole = agx_stops(track, (0.0, 99.0), (0.0, 99.0)).unwrap();
        let soft = agx_stops(track, (0.0, 99.0), (20.0, 80.0)).unwrap();
        for (i, ((place, colour), (_, whole))) in soft.into_iter().zip(whole).enumerate() {
            let want = (20.0 + 60.0 * i as f32 / 19.0) / 99.0;
            assert!((place - want).abs() < 1e-6, "{i}: {place} for {want}");
            assert_eq!(colour, whole);
        }
        assert!(agx_stops(Track::Plain, (0.0, 1.0), (0.0, 1.0)).is_none());
        assert!(stops(track, (0.0, 99.0), 0.0).is_none());
    }
}
