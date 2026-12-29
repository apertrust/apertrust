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

use apertrust_plugin::{Format, Geometry, LensCorrection, Resource, SonyCorrection};

use super::*;
use crate::testing::{
    MANUAL_VIGNETTE, X_T3_SIZE, dc_gh6, fine_tuned, fujifilm_photo, om_1_mark_ii, only_vignette,
    params, photo, vignetted, x_t3,
};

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
        (
            photo(
                X_T3_SIZE,
                Some(LensCorrection::Olympus(om_1_mark_ii())),
                false,
            ),
            EMBEDDED_METADATA,
            ALL,
        ),
        (
            photo(X_T3_SIZE, Some(LensCorrection::Panasonic(dc_gh6())), false),
            EMBEDDED_METADATA,
            ALL,
        ),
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
    let lanczos = ImageContext {
        warp_interpolator: WarpInterpolator::Lanczos2,
        ..fujifilm_photo(X_T3_SIZE, &x_t3())
    };
    let input = ImageDesc::rgba(X_T3_SIZE[0], X_T3_SIZE[1]);
    for (params, image, what) in [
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
            &lanczos,
            "warp interpolators other than bicubic",
        ),
    ] {
        let Err(PrepareError::NotPorted(error)) = prepare(&params, image, &input) else {
            panic!("{what} is not refused as not ported");
        };
        assert_eq!(error.operation, "lens");
        assert_eq!(error.what, what);
        if what.starts_with("embedded metadata") {
            assert_eq!(corrections_done(&params, image), None, "{what}");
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
        assert_eq!(pass.tables, [committed.table()]);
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
        strength: 0.0,
        tangents: committed.tangents,
    };
    assert_eq!(pass.params, expected.bytes());
    // The geometry's maps read the same tables.
    let maps = geometry(&params, &image).unwrap();
    assert_eq!(maps.committed, committed);
    assert_eq!(maps.extent(X_T3_SIZE), X_T3_SIZE);
}

/// The corrections done name their option, which the operation gives as its computed
/// value `corrections_done` (decision 171), and none where they refuse.
#[test]
fn the_corrections_done_name_their_option() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let input = ImageDesc::new(X_T3_SIZE[0], X_T3_SIZE[1], Format::Rgba);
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
        let computed = Lens.computed(CORRECTIONS_DONE, &params, &image, &input);
        assert_eq!(computed, Some(option as f32), "{done}");
    }
    // Embedded metadata on a photo that records no corrections refuses, so none.
    let params = fine_tuned([1.0; 4], 1.0, ALL);
    let bare = photo(X_T3_SIZE, None, false);
    assert_eq!(corrections_done(&params, &bare), None);
    assert_eq!(
        Lens.computed(CORRECTIONS_DONE, &params, &bare, &input),
        None
    );
}

/// The manual vignette's passes, for every method and kind of setting, by entry point,
/// with what each binds at 0 and 1: its gain joins the `vignette` pass before the warp,
/// which runs it even with the vignetting off; where the corrections copy, as the only
/// manual vignette method does, it alone writes the output, with no knots and no flags;
/// at strength 0 it is not there.
#[test]
fn the_manual_vignette_runs_in_the_vignette_pass() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let input = ImageDesc::rgba(X_T3_SIZE[0], X_T3_SIZE[1]);
    let alone = vec![(
        "vignette",
        Resource::Input,
        Resource::Output,
        Some(X_T3_SIZE),
    )];
    let two = vec![
        (
            "vignette",
            Resource::Input,
            Resource::Scratch(0),
            Some(X_T3_SIZE),
        ),
        ("main", Resource::Scratch(0), Resource::Output, None),
    ];
    let lanczos = ImageContext {
        warp_interpolator: WarpInterpolator::Lanczos3,
        ..image.clone()
    };
    let with = |values: ParamValues| vignetted(&values, MANUAL_VIGNETTE);
    for (name, params, image, expected) in [
        (
            "only manual vignette",
            only_vignette(MANUAL_VIGNETTE),
            &image,
            alone.clone(),
        ),
        // No warp, so any interpolator.
        (
            "only manual vignette, lanczos3",
            only_vignette(MANUAL_VIGNETTE),
            &lanczos,
            alone.clone(),
        ),
        (
            "only manual vignette at strength 0",
            only_vignette([0.0, 0.3, 0.7]),
            &image,
            vec![],
        ),
        (
            "the corrections none",
            with(fine_tuned([1.0; 4], 1.0, 0)),
            &image,
            alone,
        ),
        (
            "every correction",
            with(fine_tuned([1.0; 4], 1.0, ALL)),
            &image,
            two.clone(),
        ),
        (
            "the warp alone",
            with(fine_tuned([1.0; 4], 1.0, modify_flags_of(DISTORTION | TCA))),
            &image,
            two.clone(),
        ),
        // The warp at the identity runs, as darktable runs it, so the fine-tunes'
        // derivatives are there.
        (
            "nothing moved",
            with(fine_tuned([0.0; 4], 1.0, modify_flags_of(DISTORTION | TCA))),
            &image,
            two,
        ),
    ] {
        let prepared = prepare(&params, image, &input).unwrap();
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
        let committed = commit(&params, image).unwrap();
        let strength = params.float("v_strength");
        assert_eq!(committed.vignette.is_some(), strength > 0.0, "{name}");
        let scratch = if expected.len() == 2 {
            vec![Scratch::per_pixel(&input, 16)]
        } else {
            Vec::new()
        };
        assert_eq!(prepared.scratch, scratch, "{name}");
        if expected.len() < 2 {
            assert_eq!(prepared.output, input, "{name}");
            assert!(geometry(&params, image).is_none(), "{name}");
        }
        for pass in &prepared.passes {
            // The table: the splines, then the manual vignette's 512 entries.
            assert_eq!(pass.tables, [committed.table()], "{name}");
            assert_eq!(pass.tables[0].len(), 384 + 512 * 4, "{name}");
            let word = |at: usize| u32::from_le_bytes(pass.params[at..at + 4].try_into().unwrap());
            // The uniforms' strength, 2 · v_strength, and where the gain alone runs, no
            // knots and no flags.
            assert_eq!(f32::from_bits(word(68)), 2.0 * strength, "{name}");
            if expected.len() == 1 {
                assert_eq!([word(40), word(44)], [0, 0], "{name}");
            }
        }
    }
}

/// The only manual vignette method corrects nothing but by the gain, as darktable's
/// `_commit_params_vig`: its corrections done are none, whatever the photo carries, and it
/// needs no corrections.
#[test]
fn only_manual_vignette_corrects_nothing_else() {
    for image in [
        fujifilm_photo(X_T3_SIZE, &x_t3()),
        photo(X_T3_SIZE, None, false),
        ImageContext::full(640, 480),
    ] {
        let params = only_vignette(MANUAL_VIGNETTE);
        let committed = commit(&params, &image).unwrap();
        assert_eq!(committed.flags, 0);
        assert_eq!(committed.splines.nc, 0);
        assert!(committed.copies());
        assert_eq!(
            committed.vignette,
            Some(ManualVignette {
                strength: 0.5,
                radius: 0.3,
                steepness: 0.7
            })
        );
        assert_eq!(
            MODIFY_FLAGS[corrections_done(&params, &image).unwrap() as usize],
            "none"
        );
        assert!(geometry(&params, &image).is_none());
    }
}

/// `can_note` gates only the values report's plan (decision 171), so a method it says
/// gives no note must give none from `prepare` either, or the report would drop it. The
/// photo is one the Lensfun method notes on, so the check has a note to miss.
#[test]
fn a_method_that_cannot_note_prepares_no_note() {
    let image = fujifilm_photo(X_T3_SIZE, &x_t3());
    let input = ImageDesc::rgba(X_T3_SIZE[0], X_T3_SIZE[1]);
    let mut noted = false;
    for (method, name) in METHODS.iter().enumerate() {
        let method = u32::try_from(method).unwrap();
        let params = vignetted(
            &params(&[("method", Value::Choice(method))]),
            MANUAL_VIGNETTE,
        );
        let prepared = prepare(&params, &image, &input).unwrap();
        if Lens.can_note(&params) {
            noted |= !prepared.notes.is_empty();
        } else {
            assert!(prepared.notes.is_empty(), "{name}: {:?}", prepared.notes);
        }
    }
    assert!(noted, "no method noted on this photo");
}
