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

use super::*;

/// The ICC file moxcms writes of `profile`, read back: a display's profile as the app reads
/// one, with no file committed.
fn written(profile: ColorProfile) -> Profile {
    let bytes = profile.encode().expect("moxcms writes it");
    Profile::from_icc(&bytes).expect("moxcms reads it back")
}

/// sRGB to `display`'s transform.
fn to(display: ColorProfile) -> DisplayTransform {
    DisplayTransform::new(&Profile::srgb(), &written(display))
        .expect("a transform")
        .expect("one that changes colours")
}

/// `rgb`, 8-bit, through `transform`, 8-bit again.
fn through(transform: &DisplayTransform, rgb: [u8; 3]) -> [u8; 3] {
    let out = transform.apply(rgb.map(|v| f32::from(v) / 255.0));
    out.map(|v| (v * 255.0).round() as u8)
}

/// Each of `cases`, an sRGB colour and the display's, within one 8-bit step.
fn assert_within_a_step(transform: &DisplayTransform, cases: &[([u8; 3], [u8; 3])]) {
    for &(srgb, expected) in cases {
        let got = through(transform, srgb);
        assert!(
            got.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
            "{srgb:?}: {got:?} against {expected:?}"
        );
    }
}

#[test]
fn srgb_to_srgb_is_no_transform() {
    let display = written(ColorProfile::new_srgb());
    let transform = DisplayTransform::new(&Profile::srgb(), &display).expect("a transform");
    assert!(transform.is_none());
}

/// The values from each space's primaries and D65, through sRGB's curve and the display's.
#[test]
fn srgb_to_display_p3_gives_its_known_values() {
    let transform = to(ColorProfile::new_display_p3());
    assert_within_a_step(
        &transform,
        &[
            ([255, 0, 0], [234, 51, 35]),
            ([0, 255, 0], [117, 251, 76]),
            ([0, 0, 255], [0, 0, 245]),
            ([128, 128, 128], [128, 128, 128]),
        ],
    );
}

#[test]
fn srgb_to_adobe_rgb_gives_its_known_values() {
    let transform = to(ColorProfile::new_adobe_rgb());
    assert_within_a_step(
        &transform,
        &[
            ([255, 0, 0], [219, 0, 0]),
            ([0, 255, 0], [144, 255, 60]),
            ([0, 0, 255], [0, 0, 250]),
            ([128, 128, 128], [127, 127, 127]),
        ],
    );
}

/// The lookup lands on each cell exactly, and between cells stays within a step of
/// moxcms's own transform of the same colour.
#[test]
fn the_lookup_follows_moxcms_between_its_cells() {
    let display = ColorProfile::new_display_p3();
    let transform = to(display.clone());
    for (index, cell) in transform.cells().iter().enumerate().step_by(97) {
        assert_eq!(transform.apply(input(index)), *cell, "cell {index}");
    }
    let exact = ColorProfile::new_srgb()
        .create_transform_f32(
            Layout::Rgb,
            &display,
            Layout::Rgb,
            TransformOptions::default(),
        )
        .expect("moxcms's transform");
    let colours: Vec<[f32; 3]> = (0..=255u8)
        .step_by(5)
        .flat_map(|r| [[r, 255 - r, r / 2], [r / 3, r, 200], [r, r, r]])
        .map(|rgb| rgb.map(|v| f32::from(v) / 255.0))
        .collect();
    let mut expected = vec![0.0; colours.len() * 3];
    exact
        .transform(colours.as_flattened(), &mut expected)
        .expect("it transforms");
    for (rgb, expected) in colours.iter().zip(expected.as_chunks::<3>().0) {
        let got = transform.apply(*rgb);
        let off = (0..3)
            .map(|c| (got[c] - expected[c]).abs())
            .fold(0.0, f32::max);
        assert!(off <= 1.0 / 255.0, "{rgb:?}: {got:?} against {expected:?}");
    }
}

#[test]
fn a_profile_says_what_it_is() {
    let p3 = written(ColorProfile::new_display_p3());
    assert_eq!(p3.description().as_deref(), Some("Display P3"));
    assert!(p3.is_matrix_shaper());
}

#[test]
fn bytes_that_are_no_profile_are_refused() {
    assert!(Profile::from_icc(b"not a profile").is_err());
}
