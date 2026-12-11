// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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

//! darktable's temperature parameters, at every version the reference release reads and
//! at darktable master's version 5 (decisions 27 and 51), into the schema's values,
//! through master's `legacy_params` chain at commit 19b8bd7bcd (`temperature.c:119-213`), whose
//! migrations from versions 2 and 3 are the reference release's (`temperature.c:121-183` there):
//! versions 2 and 3 become version 4, the one the reference release stores, and version
//! 4 version 5, master's. darktable reads no version 1, and neither does this.

use apertrust_plugin::darktable::{DarktableParams, DarktableParamsError};
use apertrust_plugin::{ParamValues, Value};

use crate::{CAMERA, DARKTABLE_PRESETS, MANIFEST, USER, from_version_4};

/// darktable's `DT_IOP_TEMP_UNKNOWN`: stored coefficients with no mode.
const UNKNOWN: i32 = -1;

/// darktable `dt_iop_temperature_params_v4_t`, the reference release's
/// `dt_iop_temperature_params_t`: red, green, blue and the fourth colour's coefficients,
/// then the mode, the reference release's preset value.
struct Version4 {
    coefficients: [f32; 4],
    preset: i32,
}

/// darktable `dt_iop_temperature_params_v5_t`, master's `dt_iop_temperature_params_t`:
/// version 4's, the mode in master's values, then the late correction.
struct Version5 {
    coefficients: [f32; 4],
    preset: i32,
    late_correction: bool,
}

/// The schema's values of temperature's `params`, migrated as darktable migrates them.
pub(crate) fn params(params: &DarktableParams) -> Result<ParamValues, DarktableParamsError> {
    let latest = match params.version {
        5 => version_5(params)?,
        _ => to_version_5(version_4(params)?),
    };
    Ok(latest.values())
}

/// Version 5 as stored.
fn version_5(params: &DarktableParams) -> Result<Version5, DarktableParamsError> {
    let [red, green, blue, various, preset, late] = params.words(MANIFEST.id)?;
    Ok(Version5 {
        coefficients: [red, green, blue, various].map(f32::from_bits),
        preset: preset as i32,
        late_correction: late != 0,
    })
}

/// Version 4 from versions 2 to 4, as `legacy_params` makes it (`temperature.c:153-189`).
fn version_4(params: &DarktableParams) -> Result<Version4, DarktableParamsError> {
    match params.version {
        // `temp_out`, which darktable drops, then three coefficients; the fourth NaN and
        // no mode.
        2 => {
            let [_temp_out, red, green, blue] = params.words(MANIFEST.id)?;
            Ok(Version4 {
                coefficients: without_fourth([red, green, blue]),
                preset: UNKNOWN,
            })
        }
        // Four coefficients with no mode. darktable drops the stored fourth too, making it
        // NaN as from version 2.
        3 => {
            let [red, green, blue, _various] = params.words(MANIFEST.id)?;
            Ok(Version4 {
                coefficients: without_fourth([red, green, blue]),
                preset: UNKNOWN,
            })
        }
        4 => {
            let [red, green, blue, various, preset] = params.words(MANIFEST.id)?;
            Ok(Version4 {
                coefficients: [red, green, blue, various].map(f32::from_bits),
                preset: preset as i32,
            })
        }
        version => Err(DarktableParamsError::Version {
            operation: MANIFEST.id,
            version,
        }),
    }
}

/// Red, green and blue, the fourth colour NaN, as darktable writes it.
fn without_fourth(coefficients: [u32; 3]) -> [f32; 4] {
    let [red, green, blue] = coefficients.map(f32::from_bits);
    [red, green, blue, f32::NAN]
}

/// Version 5 from version 4, as master's `legacy_params` makes it
/// (`temperature.c:190-211`, [`from_version_4`]): "as shot to reference" becomes As shot
/// with the late correction, the camera's presets one lower.
fn to_version_5(version4: Version4) -> Version5 {
    let (preset, late_correction) = from_version_4(version4.preset);
    Version5 {
        coefficients: version4.coefficients,
        preset,
        late_correction,
    }
}

/// The schema's choice of master's stored mode: its own for As shot, from image area,
/// user modified, Camera reference and unknown; `camera` for master's camera presets, its
/// positions 5 on. Any other value, 4, the header with the camera's name, or one below
/// -1, is no mode darktable stores: it applies the stored coefficients as user modified
/// does (`_own_coeffs`), and its `gui_update` labels it so, unless a 4's coefficients
/// match one of the camera's presets.
fn choice(preset: i32) -> u32 {
    match DARKTABLE_PRESETS.iter().position(|&value| value == preset) {
        Some(index) => index as u32,
        None if preset > DARKTABLE_PRESETS[CAMERA as usize] => CAMERA,
        None => USER,
    }
}

impl Version5 {
    fn values(&self) -> ParamValues {
        let [red, green, blue, various] = self.coefficients;
        let mut values = ParamValues::new();
        values.set("red", Value::Float(red));
        values.set("green", Value::Float(green));
        values.set("blue", Value::Float(blue));
        // darktable's NaN from versions 2 and 3, kept by a later version stored after
        // them, is 1: the fourth colour is unused on red, green and blue sensors, the
        // only ones ported, and a NaN is no value of the schema.
        values.set(
            "various",
            Value::Float(if various.is_finite() { various } else { 1.0 }),
        );
        values.set("preset", Value::Choice(choice(self.preset)));
        values.set("late_correction", Value::Bool(self.late_correction));
        values
    }
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::Operation;

    use super::*;
    use crate::{AS_SHOT, D65, SCHEMA, Temperature};

    /// The schema's index of each mode.
    const SPOT: u32 = 1;
    const UNKNOWN_CHOICE: u32 = 4;

    /// One stored version's fields, as `u32` bits.
    struct Fixture {
        version: u32,
        words: &'static [u32],
        /// What darktable's `legacy_params` migrates it to: red, green, blue, the fourth
        /// colour, the mode and the late correction.
        migrated: ([f32; 4], u32, bool),
    }

    const fn f(value: f32) -> u32 {
        value.to_bits()
    }

    /// darktable's `int` as stored.
    const fn int(value: i32) -> u32 {
        value as u32
    }

    /// A blob of each version darktable 5.6.2 reads, and of master's version 5, each field
    /// a value of its own.
    const FIXTURES: &[Fixture] = &[
        // `temp_out`, then three coefficients.
        Fixture {
            version: 2,
            words: &[f(5000.0), f(2.1), f(1.0), f(1.4)],
            migrated: ([2.1, 1.0, 1.4, 1.0], UNKNOWN_CHOICE, false),
        },
        // Four coefficients, the fourth dropped.
        Fixture {
            version: 3,
            words: &[f(1.9), f(1.0), f(1.6), f(0.5)],
            migrated: ([1.9, 1.0, 1.6, 1.0], UNKNOWN_CHOICE, false),
        },
        // Four coefficients, then the reference release's preset.
        Fixture {
            version: 4,
            words: &[f(2.2), f(1.0), f(1.3), f(0.7), int(0)],
            migrated: ([2.2, 1.0, 1.3, 0.7], AS_SHOT, false),
        },
        Fixture {
            version: 4,
            words: &[f(2.3), f(1.0), f(1.25), f(1.0), int(1)],
            migrated: ([2.3, 1.0, 1.25, 1.0], SPOT, false),
        },
        Fixture {
            version: 4,
            words: &[f(2.4), f(1.0), f(1.2), f(1.0), int(2)],
            migrated: ([2.4, 1.0, 1.2, 1.0], USER, false),
        },
        Fixture {
            version: 4,
            words: &[f(2.5), f(1.0), f(1.1), f(1.0), int(3)],
            migrated: ([2.5, 1.0, 1.1, 1.0], D65, false),
        },
        // "As shot to reference": As shot with the late correction.
        Fixture {
            version: 4,
            words: &[f(2.6), f(1.0), f(1.5), f(1.0), int(4)],
            migrated: ([2.6, 1.0, 1.5, 1.0], AS_SHOT, true),
        },
        // The camera's first preset, and one further down its list.
        Fixture {
            version: 4,
            words: &[f(1.8), f(1.0), f(1.7), f(1.0), int(6)],
            migrated: ([1.8, 1.0, 1.7, 1.0], CAMERA, false),
        },
        Fixture {
            version: 4,
            words: &[f(1.7), f(1.0), f(1.8), f(1.0), int(12)],
            migrated: ([1.7, 1.0, 1.8, 1.0], CAMERA, false),
        },
        // Stored after a version 3 darktable migrated: no mode, the fourth NaN.
        Fixture {
            version: 4,
            words: &[f(2.0), f(1.0), f(1.5), f(f32::NAN), int(-1)],
            migrated: ([2.0, 1.0, 1.5, 1.0], UNKNOWN_CHOICE, false),
        },
        // Version 4's, then the late correction, in master's values.
        Fixture {
            version: 5,
            words: &[f(2.3), f(1.0), f(1.25), f(1.0), int(2), 1],
            migrated: ([2.3, 1.0, 1.25, 1.0], USER, true),
        },
        Fixture {
            version: 5,
            words: &[f(2.1), f(1.0), f(1.45), f(0.9), int(0), 0],
            migrated: ([2.1, 1.0, 1.45, 0.9], AS_SHOT, false),
        },
        Fixture {
            version: 5,
            words: &[f(1.0), f(1.0), f(1.0), f(1.0), int(3), 0],
            migrated: ([1.0, 1.0, 1.0, 1.0], D65, false),
        },
        Fixture {
            version: 5,
            words: &[f(1.6), f(1.0), f(1.9), f(1.0), int(5), 1],
            migrated: ([1.6, 1.0, 1.9, 1.0], CAMERA, true),
        },
        Fixture {
            version: 5,
            words: &[f(2.0), f(1.0), f(1.5), f(1.0), int(-1), 1],
            migrated: ([2.0, 1.0, 1.5, 1.0], UNKNOWN_CHOICE, true),
        },
        // No mode master stores: the camera's header, and a value below unknown.
        Fixture {
            version: 5,
            words: &[f(1.5), f(1.0), f(2.0), f(1.0), int(4), 0],
            migrated: ([1.5, 1.0, 2.0, 1.0], USER, false),
        },
        Fixture {
            version: 5,
            words: &[f(1.4), f(1.0), f(2.1), f(1.0), int(-2), 0],
            migrated: ([1.4, 1.0, 2.1, 1.0], USER, false),
        },
    ];

    fn blob(version: u32, words: &[u32]) -> DarktableParams {
        DarktableParams {
            version,
            bytes: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        }
    }

    #[test]
    fn every_version_migrates_as_darktable_s_legacy_params() {
        for fixture in FIXTURES {
            let ([red, green, blue, various], preset, late) = fixture.migrated;
            let mut expected = ParamValues::new();
            expected.set("red", Value::Float(red));
            expected.set("green", Value::Float(green));
            expected.set("blue", Value::Float(blue));
            expected.set("various", Value::Float(various));
            expected.set("preset", Value::Choice(preset));
            expected.set("late_correction", Value::Bool(late));
            let values = Temperature
                .darktable_params(&blob(fixture.version, fixture.words))
                .unwrap();
            assert_eq!(values, expected, "version {}", fixture.version);
            // Every parameter of the schema, each within its range.
            assert_eq!(
                SCHEMA.resolve(&values),
                Ok(expected),
                "version {}",
                fixture.version
            );
        }
        let versions: Vec<u32> = FIXTURES.iter().map(|fixture| fixture.version).collect();
        assert!((2..=5).all(|version| versions.contains(&version)));
    }

    #[test]
    fn a_version_darktable_does_not_read_is_refused() {
        for version in [0, 1, 6] {
            assert_eq!(
                Temperature.darktable_params(&blob(version, &[0; 6])),
                Err(DarktableParamsError::Version {
                    operation: "temperature",
                    version
                })
            );
        }
    }

    #[test]
    fn a_blob_of_another_size_than_its_version_s_is_refused() {
        for fixture in FIXTURES {
            let mut params = blob(fixture.version, fixture.words);
            let expected = params.bytes.len();
            for actual in [expected - 4, expected - 1, expected + 4] {
                params.bytes.resize(actual, 0);
                assert_eq!(
                    Temperature.darktable_params(&params),
                    Err(DarktableParamsError::Size {
                        operation: "temperature",
                        version: fixture.version,
                        expected,
                        actual,
                    })
                );
            }
        }
    }
}
