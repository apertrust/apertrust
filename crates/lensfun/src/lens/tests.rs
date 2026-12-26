// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.
use super::{CalibDistortion, CalibVignetting, Lens, compare};
use crate::strings::MlStr;

fn lens(model: &str) -> Lens {
    Lens {
        model: Some(MlStr::new(model)),
        mounts: vec!["Canon EF".to_owned()],
        crop_factor: 1.0,
        aspect_ratio: 1.5,
        ..Lens::default()
    }
}

fn vignetting(focal: f32, aperture: f32) -> CalibVignetting {
    CalibVignetting {
        focal,
        aperture,
        distance: 1000.0,
        ..CalibVignetting::default()
    }
}

#[test]
fn the_name_and_the_calibrations_give_the_ranges() {
    let mut lens = lens("Canon EF 100mm f/2.8 Macro USM");
    lens.add_calib_vignetting(vignetting(100.0, 2.8));
    lens.add_calib_vignetting(vignetting(100.0, 32.0));
    lens.guess_parameters();
    assert_eq!((lens.min_focal, lens.max_focal), (100.0, 100.0));
    assert_eq!((lens.min_aperture, lens.max_aperture), (2.8, 32.0));
}

#[test]
fn the_calibrations_widen_the_name_s_ranges() {
    let mut lens = lens("Foo 18-55mm f/3.5-5.6");
    lens.add_calib_distortion(CalibDistortion {
        focal: 14.0,
        ..CalibDistortion::default()
    });
    lens.add_calib_vignetting(vignetting(60.0, 2.0));
    lens.guess_parameters();
    assert_eq!((lens.min_focal, lens.max_focal), (14.0, 60.0));
    assert_eq!((lens.min_aperture, lens.max_aperture), (2.0, 2.0));
}

#[test]
fn an_adapter_s_name_is_not_read() {
    // The words are matched as written: "Converter" is read, "converter" is not.
    let mut adapter = lens("Kenko 1.4x converter 50mm f/2");
    adapter.add_calib_distortion(CalibDistortion {
        focal: 70.0,
        ..CalibDistortion::default()
    });
    adapter.guess_parameters();
    assert_eq!(
        (adapter.min_focal, adapter.max_focal, adapter.min_aperture),
        (70.0, 70.0, 0.0)
    );

    let mut converter = lens("Converter 1.4x 50mm f/2");
    converter.guess_parameters();
    assert_eq!(
        (
            converter.min_focal,
            converter.max_focal,
            converter.min_aperture
        ),
        (50.0, 50.0, 2.0)
    );
}

#[test]
fn ranges_the_file_gives_are_kept() {
    let mut lens = lens("Foo 18-55mm f/3.5");
    lens.min_focal = 17.0;
    lens.min_aperture = 4.0;
    lens.guess_parameters();
    // Both minimums given: neither the name nor the calibrations are read, and the maximum
    // focal length is the minimum.
    assert_eq!(
        (
            lens.min_focal,
            lens.max_focal,
            lens.min_aperture,
            lens.max_aperture
        ),
        (17.0, 17.0, 4.0, 0.0)
    );
}

#[test]
fn check_refuses_what_lensfun_refuses() {
    assert!(lens("Foo 50mm f/2").check());
    let refused: [fn(&mut Lens); 6] = [
        |lens| lens.model = None,
        |lens| lens.mounts.clear(),
        |lens| lens.crop_factor = 0.0,
        |lens| lens.max_focal = 40.0,
        |lens| lens.max_aperture = 1.0,
        |lens| lens.aspect_ratio = 0.9,
    ];
    for (index, change) in refused.into_iter().enumerate() {
        let mut lens = lens("Foo 50mm f/2");
        change(&mut lens);
        assert!(!lens.check(), "change {index}");
    }
    // A NaN fails none of lensfun's comparisons.
    let mut lens = lens("Foo 50mm f/2");
    lens.crop_factor = f32::NAN;
    assert!(lens.check());
}

#[test]
fn crop_factors_closer_than_a_hundredth_compare_equal() {
    let at = |crop_factor: f32| Lens {
        crop_factor,
        ..lens("Foo 50mm f/2")
    };
    assert_eq!(compare(&at(1.0), &at(1.009)), 0);
    assert_eq!(compare(&at(1.0), &at(1.011)), -1);
    assert_eq!(compare(&at(1.62), &at(1.0)), 62);
    // The name decides first, case and white space aside.
    let other = Lens {
        model: Some(MlStr::new("foo  50MM f/2")),
        ..at(2.0)
    };
    assert_eq!(compare(&at(1.0), &other), -100);
    let other = Lens {
        model: Some(MlStr::new("Goo 50mm f/2")),
        ..at(1.0)
    };
    assert!(compare(&at(1.0), &other) < 0);
}

#[test]
fn a_calibration_at_a_focal_length_already_calibrated_replaces_it_in_place() {
    let mut lens = lens("Foo 18-55mm f/3.5");
    for (focal, k1) in [(18.0, 0.1), (24.0, 0.2), (18.0, 0.3)] {
        lens.add_calib_distortion(CalibDistortion {
            focal,
            terms: [k1, 0.0, 0.0],
            ..CalibDistortion::default()
        });
    }
    let terms: Vec<_> = lens
        .calib_distortion
        .iter()
        .map(|c| (c.focal, c.terms[0]))
        .collect();
    assert_eq!(terms, [(18.0, 0.3), (24.0, 0.2)]);
    // Vignetting's are the same calibration only at the same aperture and distance too.
    lens.add_calib_vignetting(vignetting(18.0, 4.0));
    lens.add_calib_vignetting(vignetting(18.0, 5.6));
    lens.add_calib_vignetting(CalibVignetting {
        terms: [1.0, 0.0, 0.0],
        ..vignetting(18.0, 4.0)
    });
    assert_eq!(lens.calib_vignetting.len(), 2);
    assert_eq!(lens.calib_vignetting[0].terms[0], 1.0);
}
