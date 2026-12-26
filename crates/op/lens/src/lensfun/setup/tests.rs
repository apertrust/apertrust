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

use std::path::PathBuf;

use apertrust_plugin::{Value, WarpInterpolator};

use super::*;
use crate::testing::{LENSFUN_LENSES, LensfunLens, MANUAL_VIGNETTE, lensfun_params, vignetted};
use crate::{ALL, Interpolator, SCHEMA};

fn database() -> &'static Database {
    crate::lensfun::database().expect("lensfun's database")
}

fn lens(name: &str) -> &'static LensfunLens {
    LENSFUN_LENSES
        .iter()
        .find(|lens| lens.name.contains(name))
        .expect(name)
}

/// The table of `lens` on a 600 × 400 photo.
fn table(params: &ParamValues) -> Table {
    let committed = commit(database(), params, &ImageContext::full(600, 400));
    let (modifier, _) = committed.modifier([600.0, 400.0], false).unwrap();
    Table::of(&modifier).unwrap()
}

/// The passes of `prepared`: each entry point with what it binds at 0 and 1 and its size.
fn passes(prepared: &Prepared) -> Vec<(&'static str, Resource, Resource, Option<[u32; 2]>)> {
    prepared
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
        .collect()
}

/// Which maps each of the tests' lenses gives, the distortion's, TCA's and devignetting's
/// models as the table names them, so `LENSFUN_LENSES` holds every map of correct mode.
#[test]
fn every_map_of_correct_mode_is_among_the_lenses() {
    for (lens, maps, crop) in [
        ("L Macro IS at 1.605", [1.0, 3.0, 2.0, 0.0], 1.622),
        ("Macro USM between distances", [1.0, 3.0, 2.0, 1.0], 1.0),
        ("70-200mm", [1.0, 1.0, 0.0, 1.0], 1.0),
        ("50mm f/1.8 II", [1.0, 3.0, 0.0, 0.0], 1.622),
        ("G12", [1.0, 2.0, 2.0, 0.0], 4.63),
        ("Distagon", [1.0, 3.0, 1.0, 0.0], 1.0),
        ("RX100", [1.0, 3.0, 2.0, 1.0], 2.73),
        ("Lumix", [1.0, 3.0, 2.0, 1.0], 2.0),
        ("fisheye", [1.0, 3.0, 2.0, 1.0], 1.0),
    ] {
        let lens = self::lens(lens);
        let params = lensfun_params(lens, &[]);
        let committed = commit(database(), &params, &ImageContext::full(600, 400));
        assert_eq!(committed.crop, crop, "{}", lens.name);
        assert!(!committed.copies(), "{}", lens.name);
        assert_eq!(table(&params).maps, maps, "{}", lens.name);
    }
    // The 50mm's calibration is on a crop factor far below the 40D's.
    let fifty = commit(
        database(),
        &lensfun_params(lens("50mm"), &[]),
        &ImageContext::full(600, 400),
    );
    assert!(fifty.lens.unwrap().crop_factor < 1.3);
    // TCA poly3 with its square roots: the Lumix's c terms are set.
    let lumix = table(&lensfun_params(lens("Lumix"), &[]));
    assert!(lumix.tca[2] != 0.0 && lumix.tca[3] != 0.0);
}

#[test]
fn the_table_holds_each_map_s_terms_in_its_place() {
    let modifier = |name, extra: &[(&str, Value)]| {
        let committed = commit(
            database(),
            &lensfun_params(lens(name), extra),
            &ImageContext::full(600, 400),
        );
        committed.modifier([600.0, 400.0], false).unwrap().0
    };
    for (name, extra) in [
        ("Macro USM between distances", &[][..]),
        ("70-200mm", &[]),
        ("G12", &[]),
        ("Distagon", &[]),
        ("Lumix", &[("scale", Value::Float(1.1))]),
    ] {
        let modifier = modifier(name, extra);
        let table = Table::of(&modifier).unwrap();
        assert_eq!(
            table.frame,
            [
                modifier.norm_scale as f32,
                modifier.center_x as f32,
                modifier.center_y as f32,
                modifier.norm_unscale as f32,
            ],
            "{name}"
        );
        for callback in modifier.coord_maps() {
            match callback.map {
                CoordMap::Scale { factor } => assert_eq!(table.maps[0], factor, "{name}"),
                CoordMap::DistPoly3 { k1 } => {
                    assert_eq!(table.distortion[..2], [k1, 1.0 - k1], "{name}");
                }
                CoordMap::DistPoly5 { k1, k2 } => {
                    assert_eq!(table.distortion[..2], [k1, k2], "{name}");
                }
                CoordMap::DistPtLens { a, b, c } => {
                    assert_eq!(table.distortion[..3], [a, b, c], "{name}");
                    assert!((table.distortion[3] - (1.0 - a - b - c)).abs() < 1e-6);
                }
                map => panic!("{name}: {map:?}"),
            }
        }
        for callback in modifier.subpixel_maps() {
            match callback.map {
                SubpixelMap::TcaLinear { kr, kb } => assert_eq!(table.tca[..2], [kr, kb]),
                SubpixelMap::TcaPoly3 { terms } => assert_eq!(table.tca[..6], terms),
                map => panic!("{name}: {map:?}"),
            }
        }
        for callback in modifier.colour_maps() {
            let [k1, k2, k3] = callback.map.terms;
            assert_eq!(
                table.vignetting,
                [k1, k2, k3, callback.map.to_diagonal],
                "{name}"
            );
        }
    }
    // The scale's factor is 1 / scale, first.
    let scaled = Table::of(&modifier("Lumix", &[("scale", Value::Float(1.1))])).unwrap();
    assert!((scaled.maps[0] - 1.0 / 1.1).abs() < 1e-6);
}

/// A projection's one or two maps in the table, each by its place in `Projection::ALL`
/// from 1, with the dist and inv_dist lensfun gives them, after the scale and before the
/// distortion; and darktable's NaN checks, on only where the target geometry is neither
/// rectilinear nor the lens's own. Over a rectilinear lens and the equisolid fisheye, to
/// every target darktable offers.
#[test]
fn the_table_holds_the_projection_and_the_nan_checks() {
    use Projection::*;
    let kind = |projection| {
        Projection::ALL
            .iter()
            .position(|each| *each == projection)
            .unwrap() as f32
            + 1.0
    };
    for (name, target, maps, checks) in [
        ("Lumix", 1, vec![], false),
        ("Lumix", 2, vec![FishEyeRect], true),
        ("Lumix", 3, vec![PanoramicRect], true),
        ("Lumix", 4, vec![ERectRect], true),
        ("Lumix", 5, vec![OrthographicERect, ERectRect], true),
        ("Lumix", 6, vec![StereographicERect, ERectRect], true),
        ("Lumix", 7, vec![EquisolidERect, ERectRect], true),
        ("Lumix", 8, vec![ThobyERect, ERectRect], true),
        ("fisheye", 1, vec![RectERect, ERectEquisolid], false),
        ("fisheye", 2, vec![FishEyeERect, ERectEquisolid], true),
        ("fisheye", 3, vec![PanoramicERect, ERectEquisolid], true),
        ("fisheye", 4, vec![ERectEquisolid], true),
        ("fisheye", 5, vec![OrthographicERect, ERectEquisolid], true),
        ("fisheye", 6, vec![StereographicERect, ERectEquisolid], true),
        ("fisheye", 7, vec![], false),
        ("fisheye", 8, vec![ThobyERect, ERectEquisolid], true),
    ] {
        let params = lensfun_params(
            lens(name),
            &[
                ("target_geom", Value::Choice(target)),
                ("scale", Value::Float(0.8)),
            ],
        );
        let image = ImageContext::full(600, 400);
        let committed = commit(database(), &params, &image);
        let (modifier, _) = committed.modifier([600.0, 400.0], false).unwrap();
        let table = Table::of(&modifier).unwrap();
        let mut expected = [0.0; 4];
        for (slot, map) in maps.iter().enumerate() {
            expected[slot] = kind(*map);
        }
        for callback in modifier.coord_maps() {
            if let CoordMap::Geometry { dist, inv_dist, .. } = callback.map {
                expected[2..].copy_from_slice(&[dist, inv_dist]);
            }
        }
        assert_eq!(table.projection, expected, "{name} to {target}");
        assert!(
            (table.maps[0] - 1.0 / 0.8).abs() < 1e-6,
            "{name} to {target}"
        );
        assert_eq!(committed.nan_checks(), checks, "{name} to {target}");
        let input = ImageDesc::rgba(600, 400);
        let prepared = prepare_with(Ok(database()), &params, &image, &input).unwrap();
        let main = prepared.passes.last().unwrap();
        assert_eq!(main.entry_point, "lensfun_main", "{name} to {target}");
        let floats: Vec<f32> = main.tables[0]
            .chunks(4)
            .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()))
            .collect();
        assert_eq!(floats[24..28], expected, "{name} to {target}");
        assert_eq!(
            floats[28..32],
            [if checks { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            "{name} to {target}"
        );
        // What rounding the frame left, from lensfun's doubles.
        let rest = |value: f64| (value - f64::from(value as f32)) as f32;
        assert_eq!(
            floats[32..36],
            [
                rest(modifier.norm_scale),
                rest(modifier.center_x),
                rest(modifier.center_y),
                0.0
            ],
            "{name} to {target}"
        );
        // The second map's image of the first's constant stand-in, through Thoby's and
        // stereographic's maps to equirectangular alone.
        let stand_in = match maps.as_slice() {
            [ThobyERect, second] => Some([STAND_IN; 2]).map(|p| (p, *second)),
            [StereographicERect, second] => Some([0.0, STAND_IN]).map(|p| (p, *second)),
            _ => None,
        };
        let expected = stand_in.map_or([0.0; 4], |(point, second)| {
            let [x, y] = second.apply(point, expected[2], expected[3]);
            [x, y, 1.0, 0.0]
        });
        assert_eq!(table.stand_in, expected, "{name} to {target}");
        assert_eq!(floats[36..40], expected, "{name} to {target}");
    }
}

#[test]
fn the_table_s_bytes_put_the_vignette_where_the_embedded_method_does() {
    let table = table(&lensfun_params(lens("Lumix"), &[]));
    let floats = |bytes: &[u8]| -> Vec<f32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    };
    let plain = floats(&table.bytes(None));
    assert_eq!(plain.len(), MODIFIER_FLOATS);
    assert_eq!(plain[..4], table.frame);
    assert_eq!(plain[4..8], table.vignetting);
    assert_eq!(plain[8..12], table.maps);
    assert_eq!(plain[12..16], table.distortion);
    assert_eq!(plain[16..24], table.tca);
    assert_eq!(plain[24..28], table.projection);
    assert_eq!(plain[28..32], table.checks);
    assert_eq!(plain[32..36], table.rounding);
    assert_eq!(plain[36..40], table.stand_in);
    assert!(plain[40..].iter().all(|&value| value == 0.0));
    let params = vignetted(&lensfun_params(lens("Lumix"), &[]), MANUAL_VIGNETTE);
    let vignette = manual_vignette(&params).unwrap();
    let with = floats(&table.bytes(Some(&vignette)));
    // The embedded method's splines take the same floats before the vignette's.
    assert_eq!(Splines::zero().bytes().len(), 4 * MODIFIER_FLOATS);
    assert_eq!(with[..MODIFIER_FLOATS], plain[..]);
    assert_eq!(with[MODIFIER_FLOATS..], vignette.spline()[..]);
}

/// The passes for each kind of setting (decision 167), and the uniforms every pass takes:
/// the embedded method's, with no knots and no flags.
#[test]
fn the_passes_are_darktables_two_loops() {
    let input = ImageDesc::rgba(600, 400);
    let image = ImageContext::full(600, 400);
    let vignette_alone = (
        "lensfun_vignette",
        Resource::Input,
        Resource::Output,
        Some([600, 400]),
    );
    let vignette = (
        "lensfun_vignette",
        Resource::Input,
        Resource::Scratch(0),
        Some([600, 400]),
    );
    let warp = ("lensfun_main", Resource::Input, Resource::Output, None);
    let warp_of_scratch = ("lensfun_main", Resource::Scratch(0), Resource::Output, None);
    let flags = |bits| Value::Choice(modify_flags_of(bits));
    let no_camera = |extra: &[(&str, Value)]| {
        let mut params = lensfun_params(lens("Lumix"), extra);
        params.set("camera", Value::Text(String::new()));
        SCHEMA.resolve(&params).unwrap()
    };
    for (name, params, expected) in [
        (
            "no corrections",
            lensfun_params(lens("Lumix"), &[("modify_flags", flags(0))]),
            vec![],
        ),
        ("no camera", no_camera(&[]), vec![]),
        (
            "no camera, the manual vignette",
            vignetted(&no_camera(&[]), MANUAL_VIGNETTE),
            vec![vignette_alone],
        ),
        (
            "devignetting alone",
            lensfun_params(lens("Lumix"), &[("modify_flags", flags(VIGNETTING))]),
            vec![vignette_alone],
        ),
        (
            "the manual vignette with no lensfun correction",
            vignetted(
                &lensfun_params(lens("Lumix"), &[("modify_flags", flags(0))]),
                MANUAL_VIGNETTE,
            ),
            vec![vignette_alone],
        ),
        (
            "the warp alone",
            lensfun_params(lens("Lumix"), &[("modify_flags", flags(DISTORTION | TCA))]),
            vec![warp],
        ),
        (
            "a lens with no vignetting",
            lensfun_params(lens("G12"), &[]),
            vec![warp],
        ),
        (
            "every correction",
            lensfun_params(lens("Lumix"), &[]),
            vec![vignette, warp_of_scratch],
        ),
        (
            "the warp and the manual vignette",
            vignetted(&lensfun_params(lens("G12"), &[]), MANUAL_VIGNETTE),
            vec![vignette, warp_of_scratch],
        ),
    ] {
        let prepared = prepare_with(Ok(database()), &params, &image, &input).unwrap();
        assert_eq!(passes(&prepared), expected, "{name}");
        let scratch = if expected.len() == 2 {
            vec![Scratch::per_pixel(&input, 16)]
        } else {
            Vec::new()
        };
        assert_eq!(prepared.scratch, scratch, "{name}");
        assert_eq!(prepared.output, input, "{name}");
        let vignette = manual_vignette(&params);
        for pass in &prepared.passes {
            let mut bound: Vec<_> = pass.bindings.iter().map(|b| b.binding).collect();
            bound.sort_unstable();
            assert_eq!(bound, [0, 1, 2, 3], "{name}");
            assert_eq!(pass.kind, apertrust_plugin::PassKind::PerPixel, "{name}");
            let [w2, h2, r] = Uniforms::centre(1.0, [600, 400]);
            let uniforms = Uniforms {
                w2,
                h2,
                r,
                inv_scale_md: 1.0,
                output_origin: [0, 0],
                input_origin: [0, 0],
                input_size: [600, 400],
                nc: 0,
                flags: 0,
                bounds: input.bounds,
                interpolator: Interpolator::Bicubic as u32,
                strength: vignette.map_or(0.0, |vignette| vignette.factor()),
                tangents: [Splines::zero(); SLOTS],
            };
            assert_eq!(pass.params, uniforms.bytes(), "{name}");
        }
    }
}

#[test]
fn the_warp_writes_the_output_region_at_the_pipe_s_scale() {
    let input = ImageDesc {
        origin: [12, 8],
        extent: [6000, 4000],
        scaled_extent: [3000, 2000],
        bounds: [10, 6, 2990, 1990],
        ..ImageDesc::rgba(700, 500)
    };
    let image = ImageContext {
        scale: 0.5,
        output_region: Some([20, 16, 640, 480]),
        ..ImageContext::full(6000, 4000)
    };
    let params = lensfun_params(lens("Lumix"), &[]);
    let prepared = prepare_with(Ok(database()), &params, &image, &input).unwrap();
    assert_eq!([prepared.output.width, prepared.output.height], [640, 480]);
    assert_eq!(prepared.output.origin, input.origin);
    let [vignette, main] = &prepared.passes[..] else {
        panic!("two passes");
    };
    assert_eq!(vignette.size, Some([700, 500]));
    // The modifier is the one for the image at the pipe's scale.
    let committed = commit(database(), &params, &image);
    let (modifier, _) = committed.modifier([3000.0, 2000.0], false).unwrap();
    let table = Table::of(&modifier).unwrap().bytes(None);
    assert_eq!(main.tables, std::slice::from_ref(&table));
    assert_eq!(vignette.tables, [table]);
    let [w2, h2, r] = Uniforms::centre(0.5, [6000, 4000]);
    let expected = Uniforms {
        w2,
        h2,
        r,
        inv_scale_md: 1.0,
        output_origin: [20, 16],
        input_origin: [12, 8],
        input_size: [700, 500],
        nc: 0,
        flags: 0,
        bounds: [10, 6, 2990, 1990],
        interpolator: Interpolator::Bicubic as u32,
        strength: 0.0,
        tangents: [Splines::zero(); SLOTS],
    };
    assert_eq!(main.params, expected.bytes());
    assert_eq!(vignette.params, main.params);
    assert_eq!(pipe_size(0.5, [6000, 4000]), [3000.0, 2000.0]);
}

#[test]
fn what_is_not_ported_says_so() {
    let input = ImageDesc::rgba(600, 400);
    let image = ImageContext::full(600, 400);
    let lanczos = ImageContext {
        warp_interpolator: WarpInterpolator::Lanczos2,
        ..image.clone()
    };
    let distort = Value::Choice(DISTORT);
    for (name, params, image, what) in [
        (
            "distort mode",
            lensfun_params(lens("Lumix"), &[("inverse", distort.clone())]),
            &image,
            "the Lensfun method's distort mode",
        ),
        (
            "distort mode, vignetting alone",
            lensfun_params(
                lens("Lumix"),
                &[
                    ("inverse", distort),
                    ("modify_flags", Value::Choice(modify_flags_of(VIGNETTING))),
                ],
            ),
            &image,
            "the Lensfun method's distort mode",
        ),
        (
            "a warp with Lanczos",
            lensfun_params(lens("Lumix"), &[]),
            &lanczos,
            "warp interpolators other than bicubic",
        ),
    ] {
        let Err(PrepareError::NotPorted(error)) =
            prepare_with(Ok(database()), &params, image, &input)
        else {
            panic!("{name} is not refused as not ported");
        };
        assert_eq!(error.operation, "lens", "{name}");
        assert_eq!(error.what, what, "{name}");
        if what != "warp interpolators other than bicubic" {
            assert!(geometry(&params, image).is_none(), "{name}");
        }
    }
    // An unknown target is no projection: lensfun adds no map for it.
    let params = lensfun_params(lens("Lumix"), &[("target_geom", Value::Choice(0))]);
    assert_eq!(
        table(&params),
        self::table(&lensfun_params(lens("Lumix"), &[]))
    );
    assert!(prepare_with(Ok(database()), &params, &image, &input).is_ok());
    // Lanczos with nothing to warp is the vignetting's pass alone.
    let params = lensfun_params(
        lens("Lumix"),
        &[("modify_flags", Value::Choice(modify_flags_of(VIGNETTING)))],
    );
    assert!(prepare_with(Ok(database()), &params, &lanczos, &input).is_ok());
}

#[test]
fn an_unavailable_database_refuses_as_unavailable() {
    // Each cause lensfun's database has to be unavailable, said as it is and never as
    // not ported (decision 170).
    let input = ImageDesc::rgba(600, 400);
    let image = ImageContext::full(600, 400);
    let params = lensfun_params(lens("Lumix"), &[]);
    let folder = PathBuf::from("/Applications/Apertrust.app/Contents/Resources/lensfun");
    for cause in [
        Unavailable::Resources("no resources folder".to_owned()),
        Unavailable::Missing {
            file: "slr-nikon.xml",
            folder: folder.clone(),
            reason: "No such file or directory (os error 2)".to_owned(),
        },
        Unavailable::Changed {
            file: "slr-nikon.xml",
            folder,
            found: "0f".to_owned(),
            expected: "a5",
        },
        Unavailable::Refused("slr-nikon.xml:3:1: an unclosed tag".to_owned()),
    ] {
        let error = prepare_with(Err(&cause), &params, &image, &input).unwrap_err();
        let message = error.to_string();
        assert_eq!(
            error,
            PrepareError::Unavailable(apertrust_plugin::Unavailable {
                operation: "lens",
                what: "the Lensfun method",
                why: cause.to_string(),
            }),
            "{cause}"
        );
        assert_eq!(
            message,
            format!("lens: the Lensfun method cannot run: {cause}")
        );
        assert!(!message.contains("not ported"), "{message}");
    }
}

#[test]
fn the_tca_override_replaces_the_lens_s_tca_by_a_linear_one() {
    let params = lensfun_params(
        lens("Lumix"),
        &[
            ("tca_override", Value::Bool(true)),
            ("tca_r", Value::Float(1.001)),
            ("tca_b", Value::Float(0.998)),
        ],
    );
    let table = table(&params);
    assert_eq!(table.maps[2], 1.0);
    assert_eq!(table.tca[..2], [1.001, 0.998]);
}

#[test]
fn a_monochrome_photo_takes_no_tca() {
    let params = lensfun_params(lens("Lumix"), &[]);
    let monochrome = crate::testing::photo([600, 400], None, true);
    let committed = commit(database(), &params, &monochrome);
    let (modifier, done) = committed.modifier([600.0, 400.0], false).unwrap();
    assert!(modifier.subpixel_maps().is_empty());
    assert!(!done.intersects(Modify::TCA));
    assert_eq!(
        committed.corrections_done(&monochrome),
        modify_flags_of(DISTORTION | VIGNETTING)
    );
}

/// darktable copies with no lens, a lens without a maker or no crop factor; and with no
/// camera, the lens is searched on every mount but the crop factor is 0.
#[test]
fn darktable_copies_without_a_lens_or_a_crop_factor() {
    let image = ImageContext::full(600, 400);
    let lumix = lens("Lumix");
    let set = |name: &str, value: &str| {
        let mut params = lensfun_params(lumix, &[]);
        params.set(name, Value::Text(value.to_owned()));
        SCHEMA.resolve(&params).unwrap()
    };
    let no_camera = commit(database(), &set("camera", ""), &image);
    assert!(no_camera.lens.is_some());
    assert_eq!(no_camera.crop, 0.0);
    assert!(no_camera.copies());
    let unknown = commit(database(), &set("lens", "no such lens at all"), &image);
    assert!(unknown.lens.is_none());
    assert!(unknown.copies());
    assert_eq!(unknown.corrections_done(&image), 0);
    let no_lens = commit(database(), &set("lens", ""), &image);
    assert!(no_lens.copies());
    let mut makerless = commit(database(), &lensfun_params(lumix, &[]), &image);
    assert!(!makerless.copies());
    makerless.lens.as_mut().unwrap().maker = None;
    assert!(makerless.copies());
    // darktable computes the corrections done from the lens it found, copying or not.
    assert_eq!(no_camera.corrections_done(&image), ALL);
}

#[test]
fn the_corrections_done_are_what_initialize_adds() {
    let image = ImageContext::full(600, 400);
    for (name, done) in [
        ("Lumix", ALL),
        ("G12", modify_flags_of(DISTORTION | TCA)),
        ("70-200mm", modify_flags_of(DISTORTION | VIGNETTING)),
        ("50mm", modify_flags_of(DISTORTION)),
    ] {
        let params = lensfun_params(lens(name), &[]);
        assert_eq!(
            commit(database(), &params, &image).corrections_done(&image),
            done,
            "{name}"
        );
        assert_eq!(crate::corrections_done(&params, &image).unwrap(), done);
    }
}

/// The embedded method's fine-tunes and image scale are not the Lensfun method's: they
/// change nothing it renders.
#[test]
fn the_embedded_method_s_controls_change_nothing() {
    let input = ImageDesc::rgba(600, 400);
    let image = ImageContext::full(600, 400);
    let plain = lensfun_params(lens("Lumix"), &[]);
    let tuned = lensfun_params(
        lens("Lumix"),
        &[
            ("cor_dist_ft", Value::Float(2.0)),
            ("cor_vig_ft", Value::Float(0.0)),
            ("cor_ca_r_ft", Value::Float(1.5)),
            ("cor_ca_b_ft", Value::Float(0.5)),
            ("scale_md", Value::Float(1.2)),
        ],
    );
    assert_eq!(
        prepare_with(Ok(database()), &tuned, &image, &input).unwrap(),
        prepare_with(Ok(database()), &plain, &image, &input).unwrap()
    );
    assert_eq!(geometry(&tuned, &image), geometry(&plain, &image));
}
