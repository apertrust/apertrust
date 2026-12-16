// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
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

//! darktable's channelmixerrgb parameters, at every version the reference release reads
//! and at darktable master's version 4 (decisions 27 and 51), into the schema's values,
//! through master's `legacy_params` chain at commit 19b8bd7bcd
//! (`channelmixerrgb.c:268-404`), whose migrations from versions 1 and 2 are the
//! reference release's (`channelmixerrgb.c:261-385` there): versions 1 and 2 become
//! version 3, the one the reference release stores, and version 3 version 4, master's.
//!
//! Versions 1 and 2 become version 3 with the colourfulness of version 1, and darktable's
//! GUI can set version 2's on an older edit; Colour calibration fixes it at version 3's
//! and the operation ports only that, so a blob holding another is refused with
//! [`DarktableParamsError::NotPorted`], which leaves the whole module out (decision 51).

use apertrust_plugin::darktable::{DarktableParams, DarktableParamsError};
use apertrust_plugin::{ParamValues, Value};

use crate::MANIFEST;
use crate::setup::{OLD_COLOURFULNESS, Settings, Version};

/// darktable `CHANNELMIXERRGB_V_1` and `CHANNELMIXERRGB_V_3`, the colourfulness
/// algorithm's values.
const V_1: u32 = 0;
const V_3: u32 = 2;

/// darktable `dt_iop_channelmixer_rgb_params_v3_t`, the reference release's
/// `dt_iop_channelmixer_rgb_params_t`: the mixer's rows, colourfulness, brightness and
/// grey, each four floats of which darktable reads three; the six normalisations (red,
/// green and blue's rows, colourfulness, brightness, grey); the illuminant, its
/// fluorescent and LED sources and the adaptation; x, y, the temperature and the gamut
/// compression; clip; then the colourfulness algorithm. Versions 1 and 2 are the same
/// without the algorithm.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Version3 {
    red: [f32; 3],
    green: [f32; 3],
    blue: [f32; 3],
    saturation: [f32; 3],
    lightness: [f32; 3],
    grey: [f32; 3],
    normalize: [bool; 6],
    illuminant: u32,
    illum_fluo: u32,
    illum_led: u32,
    adaptation: u32,
    x: f32,
    y: f32,
    temperature: f32,
    gamut: f32,
    clip: bool,
    version: u32,
}

/// darktable `dt_iop_channelmixer_rgb_params_v4_t`, master's
/// `dt_iop_channelmixer_rgb_params_t`: version 3's, then the colour checker's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Version4 {
    version3: Version3,
    checker_box_set: bool,
    checker_box: [f32; 8],
}

/// The fields versions 1 and 2 store, which every later version keeps in their places.
const COMMON: usize = 39;

/// The schema's values of channelmixerrgb's `params`, migrated as darktable migrates
/// them, or [`DarktableParamsError::NotPorted`] for any colourfulness but version 3's.
pub(crate) fn params(params: &DarktableParams) -> Result<ParamValues, DarktableParamsError> {
    let latest = match params.version {
        4 => version_4(params)?,
        _ => from_version_3(version_3(params)?),
    };
    if latest.version3.version != V_3 {
        return Err(DarktableParamsError::NotPorted {
            operation: MANIFEST.id,
            version: params.version,
            what: OLD_COLOURFULNESS,
        });
    }
    Ok(latest.values())
}

/// Version 4 as stored.
fn version_4(params: &DarktableParams) -> Result<Version4, DarktableParamsError> {
    let words: [u32; 49] = params.words(MANIFEST.id)?;
    Ok(Version4 {
        version3: Version3::read(&words, words[COMMON]),
        checker_box_set: words[COMMON + 1] != 0,
        checker_box: std::array::from_fn(|index| f32::from_bits(words[COMMON + 2 + index])),
    })
}

/// Version 3 from versions 1 to 3, as `legacy_params` makes it (`channelmixerrgb.c:301-389`).
fn version_3(params: &DarktableParams) -> Result<Version3, DarktableParamsError> {
    match params.version {
        // Version 1's grey normalisation had no effect, `commit_params` normalising the
        // grey weights whatever it held, so darktable turns it on to keep the edit; then
        // as version 2.
        1 => {
            let words: [u32; COMMON] = params.words(MANIFEST.id)?;
            let mut version3 = from_version_2(&words);
            version3.normalize[5] = true;
            Ok(version3)
        }
        2 => Ok(from_version_2(&params.words::<COMMON>(MANIFEST.id)?)),
        3 => {
            let words: [u32; 40] = params.words(MANIFEST.id)?;
            Ok(Version3::read(&words, words[COMMON]))
        }
        version => Err(DarktableParamsError::Version {
            operation: MANIFEST.id,
            version,
        }),
    }
}

/// Version 3 from version 2's fields: colourfulness's red and blue swapped "to put them in
/// natural order", and the colourfulness of version 1, "created with legacy code", whose
/// processing swaps them back.
fn from_version_2(words: &[u32; COMMON]) -> Version3 {
    let mut version3 = Version3::read(words, V_1);
    version3.saturation.swap(0, 2);
    version3
}

/// Version 4 from version 3, the colour checker's frame unset and zero, as `calloc`
/// leaves it (`channelmixerrgb.c:391-401`).
fn from_version_3(version3: Version3) -> Version4 {
    Version4 {
        version3,
        checker_box_set: false,
        checker_box: [0.0; 8],
    }
}

impl Version3 {
    /// The first [`COMMON`] fields of `words`, and the colourfulness algorithm `version`.
    fn read(words: &[u32], version: u32) -> Self {
        let float = |index: usize| f32::from_bits(words[index]);
        let array = |at: usize| [float(at), float(at + 1), float(at + 2)];
        Self {
            red: array(0),
            green: array(4),
            blue: array(8),
            saturation: array(12),
            lightness: array(16),
            grey: array(20),
            normalize: std::array::from_fn(|index| words[24 + index] != 0),
            illuminant: words[30],
            illum_fluo: words[31],
            illum_led: words[32],
            adaptation: words[33],
            x: float(34),
            y: float(35),
            temperature: float(36),
            gamut: float(37),
            clip: words[38] != 0,
            version,
        }
    }
}

impl Version4 {
    /// Settings as darktable's version 4 holds them, its enums by their values.
    pub(crate) fn of(settings: &Settings) -> Self {
        let version = Version::ALL
            .iter()
            .position(|&v| v == settings.version)
            .expect("every version is listed");
        Self {
            version3: Version3 {
                red: settings.red,
                green: settings.green,
                blue: settings.blue,
                saturation: settings.saturation,
                lightness: settings.lightness,
                grey: settings.grey,
                normalize: [
                    settings.normalize_r,
                    settings.normalize_g,
                    settings.normalize_b,
                    settings.normalize_sat,
                    settings.normalize_light,
                    settings.normalize_grey,
                ],
                illuminant: settings.illuminant.to_darktable() as u32,
                illum_fluo: settings.illum_fluo,
                illum_led: settings.illum_led,
                adaptation: settings.adaptation.to_darktable() as u32,
                x: settings.x,
                y: settings.y,
                temperature: settings.temperature,
                gamut: settings.gamut,
                clip: settings.clip,
                version: version as u32,
            },
            checker_box_set: settings.checker_box_set,
            checker_box: settings.checker_box,
        }
    }

    /// The schema's values, its choices darktable's enums' values as they are: the one
    /// place the operation's parameters are named, for a decoded blob and for
    /// [`crate::values`].
    pub(crate) fn values(&self) -> ParamValues {
        let v3 = &self.version3;
        let mut values = ParamValues::new();
        let arrays = [
            ("red", v3.red),
            ("green", v3.green),
            ("blue", v3.blue),
            ("saturation", v3.saturation),
            ("lightness", v3.lightness),
            ("grey", v3.grey),
        ];
        for (name, array) in arrays {
            for (index, value) in array.into_iter().enumerate() {
                values.set(&format!("{name}_{index}"), Value::Float(value));
            }
        }
        let normalisations = [
            "normalize_R",
            "normalize_G",
            "normalize_B",
            "normalize_sat",
            "normalize_light",
            "normalize_grey",
        ];
        for (name, flag) in normalisations.into_iter().zip(v3.normalize) {
            values.set(name, Value::Bool(flag));
        }
        for (name, choice) in [
            ("illuminant", v3.illuminant),
            ("illum_fluo", v3.illum_fluo),
            ("illum_led", v3.illum_led),
            ("adaptation", v3.adaptation),
            ("version", v3.version),
        ] {
            values.set(name, Value::Choice(choice));
        }
        for (name, value) in [
            ("x", v3.x),
            ("y", v3.y),
            ("temperature", v3.temperature),
            ("gamut", v3.gamut),
        ] {
            values.set(name, Value::Float(value));
        }
        values.set("clip", Value::Bool(v3.clip));
        values.set("checker_box_set", Value::Bool(self.checker_box_set));
        for (index, value) in self.checker_box.into_iter().enumerate() {
            values.set(&format!("checker_box_{index}"), Value::Float(value));
        }
        values
    }
}

#[cfg(test)]
mod tests {
    use apertrust_color::{Adaptation, Illuminant};
    use apertrust_plugin::Operation;

    use super::*;
    use crate::{ChannelMixerRgb, SCHEMA, Settings, Version, settings};

    /// darktable `CHANNELMIXERRGB_V_2`.
    const V_2: u32 = 1;

    /// What darktable stores in each array's fourth float, which it never reads.
    const UNUSED: f32 = 9.5;

    /// Settings with every field a value of its own, so a field read in another's place
    /// shows.
    const MOVED: Settings = Settings {
        red: [0.5, 0.25, -0.25],
        green: [0.125, 0.75, 0.0625],
        blue: [-0.5, 0.375, 1.25],
        saturation: [0.1, -0.2, 0.3],
        lightness: [-0.4, 0.45, -0.6],
        grey: [0.2, 0.35, 0.5],
        normalize_r: true,
        normalize_g: false,
        normalize_b: true,
        normalize_sat: false,
        normalize_light: true,
        normalize_grey: false,
        illuminant: Illuminant::Led,
        illum_fluo: 7,
        illum_led: 3,
        adaptation: Adaptation::Xyz,
        x: 0.31,
        y: 0.32,
        temperature: 4321.0,
        gamut: 2.5,
        clip: false,
        version: Version::V3,
        checker_box_set: false,
        checker_box: [0.0; 8],
    };

    /// darktable `dt_iop_channelmixer_rgb_params_v1_t`, and `_v2_t`, the same: the six
    /// arrays of four floats, the six normalisations (gboolean), the illuminant, its
    /// fluorescent and LED sources and the adaptation (enums), x, y, the temperature and
    /// the gamut (floats), and clip (gboolean).
    fn version_2_words(s: &Settings) -> Vec<u32> {
        let mut words = Vec::new();
        for array in [s.red, s.green, s.blue, s.saturation, s.lightness, s.grey] {
            words.extend(array.into_iter().chain([UNUSED]).map(f32::to_bits));
        }
        words.extend(
            [
                s.normalize_r,
                s.normalize_g,
                s.normalize_b,
                s.normalize_sat,
                s.normalize_light,
                s.normalize_grey,
            ]
            .map(u32::from),
        );
        words.extend([
            s.illuminant.to_darktable() as u32,
            s.illum_fluo,
            s.illum_led,
            s.adaptation.to_darktable() as u32,
        ]);
        words.extend([s.x, s.y, s.temperature, s.gamut].map(f32::to_bits));
        words.push(u32::from(s.clip));
        words
    }

    /// darktable `dt_iop_channelmixer_rgb_params_v3_t`: version 2's, then the
    /// colourfulness algorithm.
    fn version_3_words(s: &Settings, algorithm: u32) -> Vec<u32> {
        let mut words = version_2_words(s);
        words.push(algorithm);
        words
    }

    /// darktable `dt_iop_channelmixer_rgb_params_t` at master's version 4: version 3's,
    /// then `checker_box_set` (gboolean) and `checker_box` (eight floats).
    fn version_4_words(s: &Settings, algorithm: u32) -> Vec<u32> {
        let mut words = version_3_words(s, algorithm);
        words.push(u32::from(s.checker_box_set));
        words.extend(s.checker_box.map(f32::to_bits));
        words
    }

    fn blob(version: u32, words: &[u32]) -> DarktableParams {
        DarktableParams {
            version,
            bytes: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        }
    }

    /// A blob of version 3 and 4 at version 3's colourfulness, each with what darktable's
    /// `legacy_params` migrates it to.
    fn fixtures() -> Vec<(DarktableParams, Settings)> {
        let framed = Settings {
            illuminant: Illuminant::FromWhiteBalance,
            adaptation: Adaptation::Cat16,
            normalize_grey: true,
            checker_box_set: true,
            checker_box: [0.125, 0.25, 0.875, 0.1875, 0.8125, 0.75, 0.0625, 0.6875],
            ..MOVED
        };
        // Stored once with a frame, then unset with the frame kept.
        let unset = Settings {
            illuminant: Illuminant::Camera,
            checker_box_set: false,
            ..framed
        };
        // Corners dragged into darkroom's border, which darktable stores unclamped.
        let outside = Settings {
            checker_box: [-0.0625, -0.125, 1.25, 0.1875, 1.0625, 1.375, -0.5, 0.6875],
            ..framed
        };
        vec![
            // The frame unset and zero.
            (blob(3, &version_3_words(&MOVED, V_3)), MOVED),
            (
                blob(3, &version_3_words(&Settings::DEFAULT, V_3)),
                Settings::DEFAULT,
            ),
            (blob(4, &version_4_words(&MOVED, V_3)), MOVED),
            (blob(4, &version_4_words(&framed, V_3)), framed),
            (blob(4, &version_4_words(&unset, V_3)), unset),
            (blob(4, &version_4_words(&outside, V_3)), outside),
        ]
    }

    #[test]
    fn versions_3_and_4_migrate_as_darktable_s_legacy_params() {
        for (params, migrated) in fixtures() {
            let values = ChannelMixerRgb.darktable_params(&params).unwrap();
            // Every parameter of the schema, each within its range.
            let resolved = SCHEMA.resolve(&values);
            assert_eq!(resolved.as_ref(), Ok(&values), "version {}", params.version);
            assert_eq!(settings(&values), migrated, "version {}", params.version);
        }
    }

    /// Versions 1 and 2 become the version 3 darktable writes for them, at version 1's
    /// colourfulness: version 1 with its grey normalised, both with colourfulness's red
    /// and blue swapped.
    #[test]
    fn versions_1_and_2_migrate_as_darktable_s_legacy_params() {
        let swapped = Settings {
            saturation: [0.3, -0.2, 0.1],
            ..MOVED
        };
        for (version, migrated) in [
            (
                1,
                Settings {
                    normalize_grey: true,
                    ..swapped
                },
            ),
            (2, swapped),
        ] {
            let stored = blob(version, &version_2_words(&MOVED));
            let written = blob(3, &version_3_words(&migrated, V_1));
            assert_eq!(version_3(&stored), version_3(&written), "version {version}");
        }
        // Version 1's grey normalisation is on whatever it held.
        let on = Settings {
            normalize_grey: true,
            ..MOVED
        };
        let stored = version_3(&blob(1, &version_2_words(&on))).unwrap();
        assert!(stored.normalize[5]);
    }

    /// Versions 1 and 2, which darktable migrates to version 1's colourfulness, and a
    /// version 3 or 4 at version 1's or 2's: Colour calibration fixes it at version 3's,
    /// so the module is left out whole.
    #[test]
    fn a_colourfulness_but_version_3_s_is_not_ported() {
        for params in [
            blob(1, &version_2_words(&MOVED)),
            blob(2, &version_2_words(&MOVED)),
            blob(3, &version_3_words(&MOVED, V_1)),
            blob(3, &version_3_words(&MOVED, V_2)),
            blob(4, &version_4_words(&MOVED, V_1)),
            blob(4, &version_4_words(&MOVED, V_2)),
        ] {
            assert_eq!(
                ChannelMixerRgb.darktable_params(&params),
                Err(DarktableParamsError::NotPorted {
                    operation: "channelmixerrgb",
                    version: params.version,
                    what: OLD_COLOURFULNESS,
                })
            );
        }
    }

    #[test]
    fn a_version_darktable_does_not_read_is_refused() {
        for version in [0, 5] {
            assert_eq!(
                ChannelMixerRgb.darktable_params(&blob(version, &[0; 49])),
                Err(DarktableParamsError::Version {
                    operation: "channelmixerrgb",
                    version
                })
            );
        }
    }

    #[test]
    fn a_blob_of_another_size_than_its_version_s_is_refused() {
        for (version, expected) in [(1, 156), (2, 156), (3, 160), (4, 196)] {
            for actual in [expected - 4, expected - 1, expected + 4] {
                let params = DarktableParams {
                    version,
                    bytes: vec![0; actual],
                };
                assert_eq!(
                    ChannelMixerRgb.darktable_params(&params),
                    Err(DarktableParamsError::Size {
                        operation: "channelmixerrgb",
                        version,
                        expected,
                        actual,
                    })
                );
            }
        }
    }
}
