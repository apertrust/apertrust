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

use apertrust_plugin::{
    DngCorrection, Geometry, LensCorrection, OlympusCorrection, Resource, SonyCorrection,
};

use super::*;
use crate::testing::{X_T3_SIZE, fine_tuned, fujifilm_photo, params, photo, x_t3};

#[test]
fn the_manifest_is_darktables_place() {
    assert_eq!(MANIFEST.id, "lens");
    assert_eq!(MANIFEST.slot.stage, Stage::CameraRgb);
    assert_eq!(MANIFEST.slot.order, 13.0);
    assert!(!MANIFEST.default_enabled);
    assert!(MANIFEST.differentiable);
    assert_eq!(MANIFEST.radius, 0);
    assert!(!MANIFEST.layers);
    assert_eq!(SCHEMA.version, 1);
}

#[test]
fn every_option_names_its_bits_once() {
    for (index, bits) in MODIFY_FLAG_BITS.iter().enumerate() {
        assert_eq!(
            modify_flags_of(*bits),
            index as u32,
            "{}",
            MODIFY_FLAGS[index]
        );
    }
    assert_eq!(MODIFY_FLAGS[ALL as usize], "all");
    assert_eq!(
        MODIFY_FLAGS[DISTORTION_VIGNETTING as usize],
        "distortion_vignetting"
    );
}

#[test]
fn defaults_follow_the_photo() {
    let fuji = Some(LensCorrection::Fujifilm(x_t3()));
    let sony = Some(LensCorrection::Sony(SonyCorrection {
        nc: 2,
        ..SonyCorrection::default()
    }));
    for (image, method, flags) in [
        (
            photo(X_T3_SIZE, fuji.clone(), false),
            EMBEDDED_METADATA,
            ALL,
        ),
        (
            photo(X_T3_SIZE, fuji, true),
            EMBEDDED_METADATA,
            DISTORTION_VIGNETTING,
        ),
        (photo(X_T3_SIZE, sony, false), EMBEDDED_METADATA, ALL),
        (photo(X_T3_SIZE, None, false), LENSFUN, ALL),
        (photo(X_T3_SIZE, None, true), LENSFUN, DISTORTION_VIGNETTING),
        (ImageContext::full(640, 480), LENSFUN, ALL),
    ] {
        let values = defaults(&image);
        assert_eq!(values.choice("method"), method);
        assert_eq!(values.choice("modify_flags"), flags);
        for (name, value) in [
            ("cor_dist_ft", 1.0),
            ("cor_vig_ft", 1.0),
            ("cor_ca_r_ft", 1.0),
            ("cor_ca_b_ft", 1.0),
            ("scale_md", 1.0),
            ("v_strength", 0.0),
            ("v_radius", 0.5),
            ("v_steepness", 0.5),
        ] {
            assert_eq!(values.float(name), value, "{name}");
        }
    }
}

#[test]
fn what_is_not_ported_says_so() {
    let fujifilm = fujifilm_photo(X_T3_SIZE, &x_t3());
    let with = |corrections| photo(X_T3_SIZE, Some(corrections), false);
    let lanczos = ImageContext {
        warp_interpolator: WarpInterpolator::Lanczos2,
        ..fujifilm.clone()
    };
    let input = ImageDesc::rgba(X_T3_SIZE[0], X_T3_SIZE[1]);
    for (params, image, what) in [
        (
            params(&[("method", Value::Choice(LENSFUN))]),
            &fujifilm,
            "the Lensfun method",
        ),
        (
            params(&[("method", Value::Choice(ONLY_VIGNETTE))]),
            &fujifilm,
            "the only manual vignette method",
        ),
        (
            params(&[("v_strength", Value::Float(0.5))]),
            &fujifilm,
            "the manual vignette correction",
        ),
        (
            params(&[]),
            &photo(X_T3_SIZE, None, false),
            "embedded metadata on a photo without corrections",
        ),
        (
            params(&[]),
            &ImageContext::full(640, 480),
            "embedded metadata on a photo without corrections",
        ),
        (
            params(&[]),
            &with(LensCorrection::Dng(DngCorrection::default())),
            "a DNG's embedded corrections",
        ),
        (
            params(&[]),
            &with(LensCorrection::Olympus(OlympusCorrection::default())),
            "Olympus's embedded corrections",
        ),
        (
            params(&[]),
            &lanczos,
            "warp interpolators other than bicubic",
        ),
    ] {
        let error = prepare(&params, image, &input).unwrap_err();
        assert_eq!(error.operation, "lens");
        assert_eq!(error.what, what);
        if what != "warp interpolators other than bicubic" {
            assert_eq!(corrections_done(&params, image).unwrap_err().what, what);
            assert!(geometry(&params, image).is_none(), "{what}");
        }
    }
}

#[test]
fn nothing_moved_leaves_the_geometry_out() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let vignetting = modify_flags_of(VIGNETTING);
    for (params, moves) in [
        (fine_tuned([1.0; 4], 1.0, ALL), true),
        // The image scale alone moves pixels.
        (fine_tuned([0.0; 4], 1.05, ALL), true),
        // Every table 1 at scale 1: positions are the pixels' own.
        (fine_tuned([0.0; 4], 1.0, ALL), false),
        (fine_tuned([1.0; 4], 1.0, 0), false),
        // Vignetting alone: its brightness, no warp.
        (fine_tuned([1.0; 4], 1.0, vignetting), false),
    ] {
        assert_eq!(geometry(&params, &image).is_some(), moves);
    }
}

/// The passes `prepare` gives for each kind of setting, by entry point, with what each
/// binds at 0 and 1 and the scratch they share (decision 167).
#[test]
fn the_passes_are_darktables_two_loops() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let input = ImageDesc::rgba(X_T3_SIZE[0], X_T3_SIZE[1]);
    let warp = ("main", Resource::Input, Resource::Output, None);
    let vignette = (
        "vignette",
        Resource::Input,
        Resource::Scratch(0),
        Some(X_T3_SIZE),
    );
    let warp_of_scratch = ("main", Resource::Scratch(0), Resource::Output, None);
    let two = vec![vignette, warp_of_scratch];
    for (name, params, expected) in [
        ("none", fine_tuned([1.0; 4], 1.0, 0), vec![]),
        // Distortion and TCA at fine-tunes 0, no vignetting asked: the identity.
        (
            "nothing moved",
            fine_tuned([0.0; 4], 1.0, modify_flags_of(DISTORTION | TCA)),
            vec![],
        ),
        (
            "the warp alone",
            fine_tuned([1.0; 4], 1.0, modify_flags_of(DISTORTION | TCA)),
            vec![warp],
        ),
        (
            "the image scale alone",
            fine_tuned([0.0; 4], 1.05, modify_flags_of(DISTORTION)),
            vec![warp],
        ),
        // Fujifilm's vignetting table divides by its floor past its knots, so its pass
        // runs at fine-tunes 0 too.
        (
            "every correction at 0",
            fine_tuned([0.0; 4], 1.0, ALL),
            two.clone(),
        ),
        (
            "every correction",
            fine_tuned([1.0; 4], 1.0, ALL),
            two.clone(),
        ),
        (
            "vignetting alone",
            fine_tuned([1.0; 4], 1.0, modify_flags_of(VIGNETTING)),
            two.clone(),
        ),
    ] {
        let prepared = prepare(&params, &image, &input).unwrap();
        let passes: Vec<_> = prepared
            .passes
            .iter()
            .map(|pass| {
                let at = |binding| {
                    pass.bindings
                        .iter()
                        .find(|b| b.binding == binding)
                        .map(|b| b.resource)
                        .unwrap()
                };
                (pass.entry_point, at(0), at(1), pass.size)
            })
            .collect();
        assert_eq!(passes, expected, "{name}");
        for pass in &prepared.passes {
            let mut bound: Vec<_> = pass.bindings.iter().map(|b| b.binding).collect();
            bound.sort_unstable();
            assert_eq!(bound, [0, 1, 2, 3], "{name}: {}", pass.entry_point);
            assert_eq!(pass.kind, PassKind::PerPixel, "{name}");
        }
        let scratch = if expected.len() == 2 {
            vec![Scratch::per_pixel(&input, 16)]
        } else {
            Vec::new()
        };
        assert_eq!(prepared.scratch, scratch, "{name}");
        if expected.is_empty() {
            assert_eq!(prepared.output, input, "{name}");
        }
    }
}

#[test]
fn prepare_writes_the_output_region_from_the_bounds() {
    let input_size = [700, 500];
    let input = ImageDesc {
        origin: [12, 8],
        extent: X_T3_SIZE,
        scaled_extent: [3120, 2080],
        bounds: [10, 6, 3100, 2070],
        ..ImageDesc::rgba(input_size[0], input_size[1])
    };
    let image = ImageContext {
        scale: 0.5,
        output_region: Some([20, 16, 640, 480]),
        ..fujifilm_photo(X_T3_SIZE, &x_t3())
    };
    let params = fine_tuned([1.5, 0.5, 2.0, 0.5], 1.05, ALL);
    let prepared = prepare(&params, &image, &input).unwrap();
    assert_eq!([prepared.output.width, prepared.output.height], [640, 480]);
    assert_eq!(prepared.output.origin, input.origin);
    let [vignette, pass] = &prepared.passes[..] else {
        panic!("two passes");
    };
    assert_eq!(
        [vignette.entry_point, pass.entry_point],
        ["vignette", "main"]
    );
    // The vignetting runs over the input buffer, into scratch of its size.
    assert_eq!(vignette.size, Some(input_size));
    assert_eq!(prepared.scratch, [Scratch::per_pixel(&input, 16)]);
    let committed = commit(&params, &image).unwrap();
    for pass in [vignette, pass] {
        assert!(
            pass.bindings
                .iter()
                .any(|b| b.resource == Resource::Table(0))
        );
        assert_eq!(pass.tables, [committed.splines.bytes()]);
        assert_eq!(pass.params, vignette.params);
    }
    let [w2, h2, r] = Uniforms::centre(0.5, X_T3_SIZE);
    let expected = Uniforms {
        w2,
        h2,
        r,
        inv_scale_md: 1.0 / 1.05,
        output_origin: [20, 16],
        input_origin: [12, 8],
        input_size,
        nc: 16,
        flags: DISTORTION | TCA | VIGNETTING,
        bounds: [10, 6, 3100, 2070],
        interpolator: Interpolator::Bicubic as u32,
        tangents: committed.tangents,
    };
    assert_eq!(pass.params, expected.bytes());
    // The geometry's maps read the same tables.
    let maps = geometry(&params, &image).unwrap();
    assert_eq!(maps.committed, committed);
    assert_eq!(maps.extent(X_T3_SIZE), X_T3_SIZE);
}

#[test]
fn the_corrections_done_name_their_option() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    for (params, done) in [
        (fine_tuned([1.0; 4], 1.0, ALL), "all"),
        (
            fine_tuned([1.0, 1.0, 0.0, 0.0], 1.0, ALL),
            "distortion_vignetting",
        ),
        (fine_tuned([1.0; 4], 1.0, modify_flags_of(TCA)), "tca"),
        (fine_tuned([1.0; 4], 1.0, 0), "none"),
    ] {
        let option = corrections_done(&params, &image).unwrap();
        assert_eq!(MODIFY_FLAGS[option as usize], done);
    }
}
