// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/exposure.c)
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

//! darktable's exposure parameters, at every version the reference release reads, into
//! the schema's values (decision 51), through darktable's `legacy_params` chain
//! (`exposure.c:157-307`): versions 2 to 5 become version 6, and version 6 version 7, the
//! one the reference release stores. darktable reads no version 1, and neither does this.

use apertrust_plugin::darktable::{DarktableParams, DarktableParamsError};
use apertrust_plugin::{ParamValues, Value};

use crate::{AUTOMATIC, MANIFEST, MANUAL, PERCENTILE, TARGET_LEVEL};

/// darktable `dt_iop_exposure_params_v6_t`: mode, black, exposure, the deflicker's
/// percentile and target level, and the flag to compensate the camera's exposure bias.
struct Version6 {
    mode: u32,
    black: f32,
    exposure: f32,
    deflicker_percentile: f32,
    deflicker_target_level: f32,
    compensate_exposure_bias: bool,
}

/// darktable `dt_iop_exposure_params_v7_t`, the reference release's
/// `dt_iop_exposure_params_t`: version 6's, then the flag to compensate highlight
/// preservation.
struct Version7 {
    version6: Version6,
    compensate_hilite_pres: bool,
}

/// The schema's values of exposure's `params`, migrated as darktable migrates them.
pub(crate) fn params(params: &DarktableParams) -> Result<ParamValues, DarktableParamsError> {
    let latest = match params.version {
        7 => version_7(params)?,
        _ => from_version_6(version_6(params)?),
    };
    Ok(latest.values())
}

/// Version 7 as stored.
fn version_7(params: &DarktableParams) -> Result<Version7, DarktableParamsError> {
    let [mode, black, exposure, percentile, target, bias, hilite] = words(params)?;
    Ok(Version7 {
        version6: Version6 {
            mode,
            black: f32::from_bits(black),
            exposure: f32::from_bits(exposure),
            deflicker_percentile: f32::from_bits(percentile),
            deflicker_target_level: f32::from_bits(target),
            compensate_exposure_bias: bias != 0,
        },
        compensate_hilite_pres: hilite != 0,
    })
}

/// Version 6 from versions 2 to 6, as `legacy_params` makes it (`exposure.c:185-288`).
fn version_6(params: &DarktableParams) -> Result<Version6, DarktableParamsError> {
    let version6 = |mode, black: u32, exposure: u32, percentile: u32, target: u32| Version6 {
        mode,
        black: f32::from_bits(black),
        exposure: f32::from_bits(exposure),
        deflicker_percentile: f32::from_bits(percentile),
        deflicker_target_level: f32::from_bits(target),
        compensate_exposure_bias: false,
    };
    match params.version {
        // Black, exposure and a gain, which darktable drops; manual mode, the deflicker at
        // its defaults.
        2 => {
            let [black, exposure, _gain] = words(params)?;
            Ok(Version6 {
                mode: MANUAL,
                black: f32::from_bits(black),
                exposure: f32::from_bits(exposure),
                deflicker_percentile: PERCENTILE,
                deflicker_target_level: TARGET_LEVEL,
                compensate_exposure_bias: false,
            })
        }
        // The deflicker as a flag, automatic mode where it is set.
        3 => {
            let [black, exposure, deflicker, percentile, target] = words(params)?;
            let mode = if deflicker != 0 { AUTOMATIC } else { MANUAL };
            Ok(version6(mode, black, exposure, percentile, target))
        }
        // The deflicker's histogram source, which darktable drops.
        4 => {
            let [mode, black, exposure, percentile, target, _source] = words(params)?;
            Ok(version6(mode, black, exposure, percentile, target))
        }
        5 => {
            let [mode, black, exposure, percentile, target] = words(params)?;
            Ok(version6(mode, black, exposure, percentile, target))
        }
        6 => {
            let [mode, black, exposure, percentile, target, bias] = words(params)?;
            Ok(Version6 {
                compensate_exposure_bias: bias != 0,
                ..version6(mode, black, exposure, percentile, target)
            })
        }
        version => Err(DarktableParamsError::Version {
            operation: MANIFEST.id,
            version,
        }),
    }
}

/// Version 7 from version 6, highlight preservation not compensated: "module did not
/// compensate h.p. before version 7" (`exposure.c:289-304`).
fn from_version_6(version6: Version6) -> Version7 {
    Version7 {
        version6,
        compensate_hilite_pres: false,
    }
}

impl Version7 {
    fn values(&self) -> ParamValues {
        let Version6 {
            mode,
            black,
            exposure,
            deflicker_percentile,
            deflicker_target_level,
            compensate_exposure_bias,
        } = self.version6;
        let mut values = ParamValues::new();
        values.set("mode", Value::Choice(mode));
        values.set("black", Value::Float(black));
        values.set("exposure", Value::Float(exposure));
        values.set("deflicker_percentile", Value::Float(deflicker_percentile));
        values.set(
            "deflicker_target_level",
            Value::Float(deflicker_target_level),
        );
        values.set(
            "compensate_exposure_bias",
            Value::Bool(compensate_exposure_bias),
        );
        values.set(
            "compensate_hilite_pres",
            Value::Bool(self.compensate_hilite_pres),
        );
        values
    }
}

/// The struct's `N` fields, each four bytes, little-endian: darktable's enums and
/// gboolean are `int`, its floats `float`.
fn words<const N: usize>(params: &DarktableParams) -> Result<[u32; N], DarktableParamsError> {
    let (words, rest) = params.bytes.as_chunks::<4>();
    if words.len() != N || !rest.is_empty() {
        return Err(DarktableParamsError::Size {
            operation: MANIFEST.id,
            version: params.version,
            expected: N * 4,
            actual: params.bytes.len(),
        });
    }
    Ok(std::array::from_fn(|index| {
        u32::from_le_bytes(words[index])
    }))
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::Operation;

    use super::*;
    use crate::{Exposure, SCHEMA};

    /// One stored version's fields, as `u32` bits.
    struct Fixture {
        version: u32,
        words: &'static [u32],
        /// What darktable's `legacy_params` migrates it to: mode, black, exposure,
        /// percentile, target level, and the two compensations.
        migrated: (u32, f32, f32, f32, f32, bool, bool),
    }

    const fn f(value: f32) -> u32 {
        value.to_bits()
    }

    /// A blob of each version darktable 5.6.2 reads, each field a value of its own.
    const FIXTURES: &[Fixture] = &[
        // Black, exposure, gain.
        Fixture {
            version: 2,
            words: &[f(0.01), f(1.5), f(2.0)],
            migrated: (MANUAL, 0.01, 1.5, 50.0, -4.0, false, false),
        },
        // Black, exposure, deflicker, percentile, target level.
        Fixture {
            version: 3,
            words: &[f(0.02), f(-0.5), 1, f(90.0), f(-2.0)],
            migrated: (AUTOMATIC, 0.02, -0.5, 90.0, -2.0, false, false),
        },
        Fixture {
            version: 3,
            words: &[f(0.02), f(-0.5), 0, f(90.0), f(-2.0)],
            migrated: (MANUAL, 0.02, -0.5, 90.0, -2.0, false, false),
        },
        // Mode, black, exposure, percentile, target level, histogram source.
        Fixture {
            version: 4,
            words: &[AUTOMATIC, f(-0.01), f(2.25), f(10.0), f(-3.0), 1],
            migrated: (AUTOMATIC, -0.01, 2.25, 10.0, -3.0, false, false),
        },
        // Mode, black, exposure, percentile, target level.
        Fixture {
            version: 5,
            words: &[MANUAL, f(0.03), f(0.75), f(60.0), f(-5.0)],
            migrated: (MANUAL, 0.03, 0.75, 60.0, -5.0, false, false),
        },
        // Version 5's, then the exposure bias compensation.
        Fixture {
            version: 6,
            words: &[MANUAL, f(-1.0 / 4096.0), f(0.7), f(50.0), f(-4.0), 1],
            migrated: (MANUAL, -1.0 / 4096.0, 0.7, 50.0, -4.0, true, false),
        },
        Fixture {
            version: 6,
            words: &[AUTOMATIC, f(0.04), f(-1.25), f(20.0), f(-6.0), 0],
            migrated: (AUTOMATIC, 0.04, -1.25, 20.0, -6.0, false, false),
        },
        // Version 6's, then the highlight preservation compensation.
        Fixture {
            version: 7,
            words: &[AUTOMATIC, f(0.05), f(-1.0), f(25.0), f(-6.0), 1, 1],
            migrated: (AUTOMATIC, 0.05, -1.0, 25.0, -6.0, true, true),
        },
        Fixture {
            version: 7,
            words: &[MANUAL, f(-0.02), f(3.5), f(75.0), f(-1.0), 0, 0],
            migrated: (MANUAL, -0.02, 3.5, 75.0, -1.0, false, false),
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
            let (mode, black, exposure, percentile, target, bias, hilite) = fixture.migrated;
            let mut expected = ParamValues::new();
            expected.set("mode", Value::Choice(mode));
            expected.set("black", Value::Float(black));
            expected.set("exposure", Value::Float(exposure));
            expected.set("deflicker_percentile", Value::Float(percentile));
            expected.set("deflicker_target_level", Value::Float(target));
            expected.set("compensate_exposure_bias", Value::Bool(bias));
            expected.set("compensate_hilite_pres", Value::Bool(hilite));
            let values = Exposure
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
        assert!((2..=7).all(|version| versions.contains(&version)));
    }

    #[test]
    fn a_version_darktable_does_not_read_is_refused() {
        for version in [0, 1, 8] {
            assert_eq!(
                Exposure.darktable_params(&blob(version, &[0; 7])),
                Err(DarktableParamsError::Version {
                    operation: "exposure",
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
                    Exposure.darktable_params(&params),
                    Err(DarktableParamsError::Size {
                        operation: "exposure",
                        version: fixture.version,
                        expected,
                        actual,
                    })
                );
            }
        }
    }
}
