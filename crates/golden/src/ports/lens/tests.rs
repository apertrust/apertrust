// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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
use crate::cases::{self, Case};
use crate::darktable::Reference;
use crate::ports::{
    gradient_parameters, gradient_step, kernel_inputs, perturbed_in_range, perturbed_values,
    plan_values, sweep_blind, synthetic_context,
};
use crate::xmp::set_params_and_version;
use apertrust_operations::lens::{ALL, DISTORT, LENSFUN, ONLY_VIGNETTE};

fn case(name: &str) -> &'static Case {
    cases::find(name).unwrap()
}

/// Test 0145's lens entry with its params replaced by `bytes` of `version`.
fn with_params(version: u32, bytes: &[u8]) -> String {
    set_params_and_version(case("lens-fuji").xmp, "lens", version, bytes).unwrap()
}

#[test]
fn tests_0145_and_0146_render_the_photo_s_defaults() {
    let v6 = module_params(case("lens-fuji").xmp, "lens").unwrap();
    let v7 = module_params(case("lens-fuji-v7").xmp, "lens").unwrap();
    assert_eq!((v6.version, v7.version), (6, 7));
    let six = decode(case("lens-fuji").xmp).unwrap();
    assert_eq!(six.method, EMBEDDED_METADATA as i32);
    assert_eq!(six.modify_flags, 7);
    assert_eq!(six.fine_tunes, [1.0; 4]);
    // Embedded metadata migrates to version 1, which `has_been_set` false then ignores.
    assert_eq!(six.md_version, MD_VERSION_1);
    assert!(!six.has_been_set);
    let seven = decode(case("lens-fuji-v7").xmp).unwrap();
    assert_eq!(seven, six);
    // Both hold no value: the plan resolves the photo's defaults.
    for name in ["lens-fuji", "lens-fuji-v7"] {
        assert_eq!(plan_values(case(name)).unwrap(), Some(ParamValues::new()));
    }
}

#[test]
fn version_10_reads_its_values_and_refuses_version_1() {
    let finetune = plan_values(case("lens-fuji-finetune")).unwrap().unwrap();
    assert_eq!(finetune.choice("method"), EMBEDDED_METADATA);
    assert_eq!(finetune.choice("modify_flags"), ALL);
    assert_eq!(SLOTS.map(|name| finetune.float(name)), [1.5, 0.5, 2.0, 0.5]);
    assert_eq!(finetune.float("scale_md"), 1.05);
    assert_eq!(
        ["v_strength", "v_radius", "v_steepness"].map(|name| finetune.float(name)),
        [0.0, 0.5, 0.5]
    );
    assert!(SCHEMA.resolve(&finetune).is_ok());
    let tca = plan_values(case("lens-fuji-tca")).unwrap().unwrap();
    assert_eq!(MODIFY_FLAG_BITS[tca.choice("modify_flags") as usize], TCA);
    // A set edit of version 1 is not ported.
    let mut bytes = module_params(case("lens-fuji-tca").xmp, "lens")
        .unwrap()
        .bytes;
    bytes[81 * 4..82 * 4].copy_from_slice(&MD_VERSION_1.to_le_bytes());
    assert!(lens_values(&with_params(10, &bytes)).is_err());
    // Nor is a value darktable's enums do not have.
    let mut flags = module_params(case("lens-fuji-tca").xmp, "lens")
        .unwrap()
        .bytes;
    flags[4..8].copy_from_slice(&8i32.to_le_bytes());
    assert!(lens_values(&with_params(10, &flags)).is_err());
}

#[test]
fn the_vignette_case_holds_its_manual_vignette() {
    let values = plan_values(case("lens-vignette")).unwrap().unwrap();
    assert_eq!(values.choice("method"), EMBEDDED_METADATA);
    assert_eq!(values.choice("modify_flags"), ALL);
    assert_eq!(SLOTS.map(|name| values.float(name)), [1.0; 4]);
    assert_eq!(values.float("scale_md"), 1.0);
    assert_eq!(
        ["v_strength", "v_radius", "v_steepness"].map(|name| values.float(name)),
        [0.5, 0.3, 0.7]
    );
    assert!(SCHEMA.resolve(&values).is_ok());
}

#[test]
fn versions_6_and_7_migrate_as_darktable_migrates_them() {
    let v6 = module_params(case("lens-fuji").xmp, "lens").unwrap().bytes;
    // Version 6 modified: set, but version 1 of the embedded algorithm.
    let mut modified = v6.clone();
    modified[78 * 4..79 * 4].copy_from_slice(&1i32.to_le_bytes());
    let decoded = decode(&with_params(6, &modified)).unwrap();
    assert!(decoded.has_been_set);
    assert_eq!(decoded.md_version, MD_VERSION_1);
    assert!(lens_values(&with_params(6, &modified)).is_err());
    // Lensfun's method migrates to version 2 and keeps its method when not set, and
    // so does only manual vignette.
    for method in [LENSFUN, ONLY_VIGNETTE] {
        let mut other = v6.clone();
        other[..4].copy_from_slice(&(method as i32).to_le_bytes());
        assert_eq!(decode(&with_params(6, &other)).unwrap().md_version, 1);
        let values = lens_values(&with_params(7, &other)).unwrap();
        assert_eq!(values.choice("method"), method);
        assert_eq!(values.iter().count(), 1);
    }
    // Version 7's `cor_scale` does not set the params.
    let mut scaled = v6.clone();
    scaled[78 * 4..79 * 4].copy_from_slice(&0.97232f32.to_le_bytes());
    assert!(!decode(&with_params(7, &scaled)).unwrap().has_been_set);
    // Another version, or a blob of another size, is refused.
    assert!(decode(&with_params(8, &v6)).is_err());
    assert!(decode(&with_params(10, &v6)).is_err());
}

#[test]
fn every_case_runs_as_a_plan_on_the_next_release() {
    let is_lens = |case: &Case| case.operation == "lens";
    let lens: Vec<_> = cases::CASES.iter().filter(|case| is_lens(case)).collect();
    assert_eq!(lens.len(), 20);
    // Lens correction's cases, rotate and perspective's, which follows 5.8.0's warp
    // interpolator (#2268), and Colour calibration's, which follows 5.8.0's tag (decision
    // 27), and no other.
    for case in cases::CASES {
        assert_eq!(
            case.reference == Reference::Next,
            is_lens(case) || ["ashift", "channelmixerrgb"].contains(&case.operation),
            "{}",
            case.name
        );
    }
    for case in lens {
        assert!(plan_values(case).unwrap().is_some(), "{}", case.name);
        assert!(kernel_inputs(case).unwrap().is_none(), "{}", case.name);
        assert_eq!(gradient_parameters(case), &LENS_GRADIENT, "{}", case.name);
        for (index, slot) in SLOTS.iter().enumerate() {
            let moved = perturbed_values(case, index, 1e-3).unwrap();
            let (_, value) = fine_tune(&plan_values(case).unwrap().unwrap(), index).unwrap();
            assert_eq!(moved.float(slot), value + 1e-3);
            let blind =
                matches!(case.name, "lens-dng" | "lens-panasonic-s5m2") && *slot == "cor_dist_ft";
            assert_eq!(sweep_blind(case, slot).is_some(), blind, "{}", case.name);
        }
        let step = match case.name {
            "lens-fuji-tca" => Some(0.1),
            "lens-olympus" => Some(1e-2),
            _ => None,
        };
        assert_eq!(gradient_step(case), step, "{}", case.name);
        assert!(perturbed_values(case, 4, 1e-3).is_err());
    }
    // TCA red at 2, the top of its range, steps below it alone.
    let finetune = case("lens-fuji-finetune");
    assert!(!perturbed_in_range(finetune, 2, 1e-3).unwrap());
    assert!(perturbed_in_range(finetune, 2, -2e-3).unwrap());
    assert!(perturbed_in_range(finetune, 0, 1e-3).unwrap());
}

/// The Lensfun cases, and only they, render with darktable's package database pinned:
/// their entries' method is Lensfun, set or not, and every embedded case's is not.
#[test]
fn the_lensfun_cases_are_told_from_the_embedded_ones() {
    for case in cases::CASES {
        let lensfun = case.name.starts_with("lensfun-");
        assert_eq!(
            crate::ports::reads_lensfun(case).unwrap(),
            lensfun,
            "{}",
            case.name
        );
    }
    let set = |name: &str| decode(case(name).xmp).unwrap().has_been_set;
    for name in ["lensfun-rx100", "lensfun-40d", "lensfun-40d-defaults"] {
        assert!(!set(name), "{name}");
        assert_eq!(
            lens_values(case(name).xmp).unwrap().iter().count(),
            1,
            "{name}"
        );
    }
    for name in [
        "lensfun-poly3",
        "lensfun-tca-override",
        "lensfun-fisheye",
        "lensfun-to-fisheye",
        "lensfun-scale",
        "lensfun-distort",
    ] {
        assert!(set(name), "{name}");
    }
    let values = |name: &str| lens_values(case(name).xmp).unwrap();
    let poly3 = values("lensfun-poly3");
    assert_eq!(poly3.text("lens"), "Canon EF 70-300mm f/4.5-5.6 DO IS USM");
    assert_eq!(poly3.float("focal"), 120.0);
    assert_eq!(poly3.float("distance"), 5.0);
    let tca = values("lensfun-tca-override");
    assert!(tca.flag("tca_override"));
    assert_eq!([tca.float("tca_r"), tca.float("tca_b")], [1.0005, 0.9995]);
    let scale = values("lensfun-scale");
    assert_eq!(scale.choice("modify_flags"), modify_flags_of(DISTORTION));
    assert_eq!(scale.float("scale"), 0.9);
    // Equisolid to rectilinear, and rectilinear to fisheye.
    let fisheye = values("lensfun-fisheye");
    assert_eq!(fisheye.text("lens"), "Canon EF 8-15mm f/4L Fisheye USM");
    assert_eq!(fisheye.float("focal"), 15.0);
    assert_eq!(fisheye.choice("target_geom"), 1);
    let to_fisheye = values("lensfun-to-fisheye");
    assert_eq!(
        to_fisheye.text("lens"),
        "Canon EF 100mm f/2.8L Macro IS USM"
    );
    assert_eq!(to_fisheye.choice("target_geom"), 2);
    // Distort mode, the TCA override off, at distort mode's automatic scale.
    let distort = values("lensfun-distort");
    assert_eq!(distort.choice("inverse"), DISTORT);
    assert!(!distort.flag("tca_override"));
    assert_eq!(distort.float("scale"), 0.998_002_95);
    assert_eq!(distort.text("lens"), "Canon EF 100mm f/2.8L Macro IS USM");
    for values in [&poly3, &tca, &fisheye, &to_fisheye, &scale, &distort] {
        assert_eq!(values.text("camera"), "Canon EOS 40D");
        assert_eq!(values.choice("method"), LENSFUN);
    }
}

/// Each lens case's synthetic sweep carries its raw's corrections, or for a Lensfun case
/// its lens's identity, as `apertrust-raw` reads them: needs `APERTRUST_TEST_IMAGES` and
/// the raw corpus.
#[test]
#[ignore = "needs APERTRUST_TEST_IMAGES and the raw corpus"]
fn the_synthetic_corrections_are_the_case_s_raw_s() {
    let images = crate::render::images_dir().unwrap();
    let lens = cases::CASES.iter().filter(|case| case.operation == "lens");
    for case in lens {
        let path = crate::render::image_file(&images, case.image).unwrap();
        let raw = apertrust_raw::decode_file(&path).unwrap();
        let camera = apertrust_engine::raw::image_context(&raw).camera.unwrap();
        let synthetic = synthetic_context(case, 360, 240).camera.unwrap();
        // The Lensfun cases' raws carry no corrections; their sweep carries the lens's
        // identity instead.
        let lensfun = crate::ports::reads_lensfun(case).unwrap();
        assert_eq!(camera.lens_correction.is_some(), !lensfun, "{}", case.name);
        if lensfun {
            assert_eq!(camera.exif_lens, synthetic.exif_lens, "{}", case.name);
            assert_eq!(camera.focal_length, synthetic.focal_length, "{}", case.name);
            assert_eq!(camera.crop_factor, synthetic.crop_factor, "{}", case.name);
        }
        assert_eq!(
            camera.lens_correction, synthetic.lens_correction,
            "{}",
            case.name
        );
        assert_eq!(camera.make, synthetic.make, "{}", case.name);
        let mosaic = |camera: &Camera| camera.cfa.as_ref().map(|cfa| cfa.width);
        assert_eq!(mosaic(&camera), mosaic(&synthetic), "{}", case.name);
    }
}

/// A sidecar whose one entry is `lens` at `version` with darktable's `params`, as its
/// history writes them.
fn sidecar(version: u32, params: &str) -> String {
    format!(
        r#"darktable:history_end="1">
     <rdf:li darktable:num="0" darktable:operation="lens" darktable:enabled="1"
      darktable:modversion="{version}" darktable:params="{params}"/>"#
    )
}

/// darktable 5.8.0's integration tests' lens entries (`src/tests/integration` at its
/// `release-5.8.0` tag): 0096-lensfun's, version 5, 0097-sigmoid's, version 6,
/// 0103-almost-all's, version 7, and 0151-sigmoid-no-hue-preservation's, version 9.
const TEST_0096: &str = "gz04eJyzZoCASY4N9kE79BzOnuFxNDbe7MDAUOXCCBR3CXbWDYowNDDwNWYYCAC3X8HT01NBTSE5P7cgsSQzKSe1mI6uaLCHYAYGAED1E7o=";
const TEST_0097: &str = "gz04eJxjZGBgYGeAgEWFDfab5p63Z2A44QTkOj6sCnFgBDKcE/Py8xRc/YMVTAxcGOgPoPa7KRgaGOTmKqTpG+lZKPgmJhflK4QG+9LLFQ32qJiBAQBhDhbG";
const TEST_0103: &str = "gz04eJxjZGBgYGeAgKmFDfab5p63Z2A44QTkOj6sCnFgBDKcE/Py8xRc/YMVTAxcGOgPoPa7KRgaGOTmKqTpG+lZ+Cj4JiYX5St4BiuEBvvSwxUN9qiYgQEAzUUXwQ==";
const TEST_0151: &str = "gz04eJxjZGBgYGeAgEWFDfab5p63Z2A44QTkOj6sCnFgBDKcE/Py8xRc/YMVTAxcGOgPoPa7KRgaGOTmKqTpG+lZKPgmJhflK4QG+9LLFQ322DEDAyNcnoEBAEpFGQQ=";

#[test]
fn lensfun_s_corrections_become_darktable_s_as_legacy_params_turns_them() {
    for (lensfun, darktable) in [
        (0, 0),
        // Test 0096's: TCA, vignetting, distortion, geometry and scale; all three.
        (59, DISTORTION | TCA | VIGNETTING),
        (0x01, TCA),
        (0x02, VIGNETTING),
        (0x08, DISTORTION),
        (0x01 | 0x08, DISTORTION | TCA),
        // lensfun's colour correction (0x04), geometry (0x10) and scale (0x20) are dropped.
        (0x04, 0),
        (0x10 | 0x20, 0),
        // LF_MODIFY_ALL.
        (-1, DISTORTION | TCA | VIGNETTING),
    ] {
        assert_eq!(
            modflags_from_lensfun_mods(lensfun),
            darktable as i32,
            "{lensfun:#x}"
        );
    }
    for lens_type in 0..=8 {
        assert_eq!(lenstype_from_lensfun_lenstype(lens_type), lens_type);
    }
    for unknown in [-1, 9, 100] {
        assert_eq!(lenstype_from_lensfun_lenstype(unknown), 0);
    }
}

/// darktable's four tests that enable lens on its Lensfun method, each unset, so each
/// renders the photo's defaults, the method kept.
#[test]
fn darktable_s_lensfun_tests_render_the_photo_s_defaults() {
    let fortyd = |lens: &str, scale: f32| Lensfun {
        inverse: 0,
        scale,
        crop: 1.622,
        focal: 100.0,
        aperture: 8.0,
        distance: 3.32,
        target_geom: 1,
        camera: "Canon EOS 40D".to_owned(),
        lens: lens.to_owned(),
        tca_override: false,
        tca_r: 1.0,
        tca_b: 1.0,
    };
    for (version, params, lensfun) in [
        (
            5,
            TEST_0096,
            Lensfun {
                inverse: 0,
                scale: 1.002_001,
                crop: 2.73,
                focal: 8.8,
                aperture: 5.6,
                distance: 1000.0,
                target_geom: 1,
                camera: "DSC-RX100M3".to_owned(),
                lens: "DSC-RX100 III & compatibles".to_owned(),
                tca_override: false,
                tca_r: 1.0,
                tca_b: 1.0,
            },
        ),
        (
            6,
            TEST_0097,
            fortyd("Canon EF 100mm f/2.8 Macro USM", 1.003_467_8),
        ),
        (
            7,
            TEST_0103,
            fortyd("Canon EF 100mm f/2.8L Macro IS USM", 1.003_466_2),
        ),
        (
            9,
            TEST_0151,
            fortyd("Canon EF 100mm f/2.8 Macro USM", 1.003_467_8),
        ),
    ] {
        let xmp = sidecar(version, params);
        let decoded = decode(&xmp).unwrap();
        assert_eq!(decoded.method, LENSFUN as i32, "v{version}");
        // Test 0096's 59 is every correction, as the others store them.
        assert_eq!(decoded.modify_flags, 7, "v{version}");
        assert!(!decoded.has_been_set, "v{version}");
        assert_eq!(decoded.lensfun, lensfun, "v{version}");
        assert_eq!(decoded.fine_tunes, [1.0; 4], "v{version}");
        assert_eq!(decoded.md_version, MD_VERSION_1 + 1, "v{version}");
        let values = lens_values(&xmp).unwrap();
        assert_eq!(values.choice("method"), LENSFUN, "v{version}");
        assert_eq!(values.iter().count(), 1, "v{version}");
    }
}

/// Test 0151's entry, version 9, set: it holds its camera and its lens as text, read to
/// their NULs, beside the rest, and the schema takes them.
#[test]
fn test_0151_s_entry_set_holds_its_names() {
    let mut bytes = module_params(&sidecar(9, TEST_0151), "lens").unwrap().bytes;
    // `has_been_set`, the last word of version 9.
    let last = bytes.len() - 4;
    bytes[last..].copy_from_slice(&1i32.to_le_bytes());
    let values = lens_values(&with_params(9, &bytes)).unwrap();
    assert_eq!(values.choice("method"), LENSFUN);
    assert_eq!(values.text("camera"), "Canon EOS 40D");
    assert_eq!(values.text("lens"), "Canon EF 100mm f/2.8 Macro USM");
    assert_eq!(values.float("scale"), 1.003_467_8);
    assert!(SCHEMA.resolve(&values).is_ok());
}

/// One field of a darktable params struct, as its typedef declares it.
#[derive(Clone)]
enum Field {
    Int(i32),
    Float(f32),
    Name(&'static str, usize),
}

/// The bytes of `fields`, little-endian, each name padded with NULs to its size.
fn blob(fields: &[Field]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in fields {
        match field {
            Field::Int(value) => bytes.extend(value.to_le_bytes()),
            Field::Float(value) => bytes.extend(value.to_le_bytes()),
            Field::Name(text, size) => {
                let mut name = text.as_bytes().to_vec();
                name.resize(*size, 0);
                bytes.extend(name);
            }
        }
    }
    bytes
}

/// The fields of darktable's `dt_iop_lens_params_v{version}_t` (`lens.cc:430-1009`), in
/// its typedef's order, with distinct values: the method 2 (only manual vignette) where it
/// has one, corrections `flags`, `modified` or `has_been_set` `set`.
fn fields(version: u32, flags: i32, set: i32) -> Vec<Field> {
    use Field::{Float, Int, Name};
    let names = if version == 2 { 52 } else { 128 };
    let mut fields = Vec::new();
    if version >= 6 {
        fields.push(Int(2));
    }
    fields.extend([
        Int(flags),
        Int(1),
        Float(1.25),
        Float(1.5),
        Float(35.0),
        Float(4.0),
        Float(2.5),
        Int(7),
        Name("Canon EOS 40D", names),
        Name("Canon EF 8-15mm f/4L Fisheye USM", names),
        Int(1),
        Float(1.002),
        Float(0.998),
    ]);
    match version {
        2 | 3 => {}
        4 | 5 => fields.push(Int(set)),
        6 => fields.extend([Float(1.1), Float(0.9), Int(set)]),
        7 => fields.extend([Float(1.1), Float(0.9), Float(0.97)]),
        _ => {
            fields.extend([
                Float(1.1),
                Float(0.9),
                Float(1.2),
                Float(0.8),
                Float(0.97),
                Int(1),
                Float(1.05),
            ]);
            if version >= 9 {
                fields.push(Int(set));
            }
            if version == 10 {
                fields.extend([Float(0.4), Float(0.3), Float(0.6), Float(0.0), Float(0.0)]);
            }
        }
    }
    fields
}

#[test]
fn every_version_migrates_as_legacy_params_migrates_it() {
    for version in 2..=10 {
        for set in [0, 1] {
            // Versions 2 to 5 store lensfun's bits: 0x0b is TCA, vignetting and distortion.
            let flags = if version <= 5 { 0x0b | 0x30 } else { 7 };
            let bytes = blob(&fields(version, flags, set));
            assert_eq!(Some(bytes.len()), size(version), "v{version}");
            let decoded = decode(&with_params(version, &bytes)).unwrap();
            let at = format!("v{version}, set {set}");
            let method = if version >= 6 { 2 } else { LENSFUN as i32 };
            assert_eq!(decoded.method, method, "{at}");
            assert_eq!(decoded.modify_flags, 7, "{at}");
            // Version 2 stored TCA red and blue swapped.
            let (tca_r, tca_b) = if version == 2 {
                (0.998, 1.002)
            } else {
                (1.002, 0.998)
            };
            assert_eq!(
                decoded.lensfun,
                Lensfun {
                    inverse: 1,
                    scale: 1.25,
                    crop: 1.5,
                    focal: 35.0,
                    aperture: 4.0,
                    distance: 2.5,
                    target_geom: 7,
                    camera: "Canon EOS 40D".to_owned(),
                    lens: "Canon EF 8-15mm f/4L Fisheye USM".to_owned(),
                    tca_override: true,
                    tca_r,
                    tca_b,
                },
                "{at}"
            );
            let has_been_set = match version {
                2 | 3 => true,
                7 | 8 => false,
                _ => set != 0,
            };
            assert_eq!(decoded.has_been_set, has_been_set, "{at}");
            let fine_tunes = match version {
                2..=5 => [1.0; 4],
                6 | 7 => [1.1, 0.9, 1.0, 1.0],
                _ => [1.1, 0.9, 1.2, 0.8],
            };
            assert_eq!(decoded.fine_tunes, fine_tunes, "{at}");
            let md_version = if version == 8 { MD_VERSION_1 } else { 1 };
            assert_eq!(decoded.md_version, md_version, "{at}");
            let scale_md = if version >= 8 { 1.05 } else { 1.0 };
            assert_eq!(decoded.scale_md, scale_md, "{at}");
            let vignette = if version == 10 {
                [0.4, 0.3, 0.6]
            } else {
                [0.0, 0.5, 0.5]
            };
            assert_eq!(decoded.vignette, vignette, "{at}");
        }
    }
    // A blob of another size is refused, and versions darktable does not migrate.
    let v9 = blob(&fields(9, 7, 1));
    assert!(decode(&with_params(10, &v9)).is_err());
    for version in [1, 11] {
        assert!(decode(&with_params(version, &v9)).is_err(), "v{version}");
    }
}

/// A set entry holds its Lensfun values and names beside the rest, a set Lensfun entry's
/// too; values darktable's enums do not have are refused.
#[test]
fn a_set_entry_holds_its_lensfun_values_and_names() {
    let bytes = blob(&fields(10, 7, 1));
    let values = lens_values(&with_params(10, &bytes)).unwrap();
    assert_eq!(values.choice("method"), ONLY_VIGNETTE);
    assert_eq!(values.text("camera"), "Canon EOS 40D");
    assert_eq!(values.text("lens"), "Canon EF 8-15mm f/4L Fisheye USM");
    assert_eq!(values.choice("inverse"), 1);
    assert_eq!(values.choice("target_geom"), 7);
    assert!(values.flag("tca_override"));
    for (name, value) in [
        ("scale", 1.25),
        ("crop", 1.5),
        ("focal", 35.0),
        ("aperture", 4.0),
        ("distance", 2.5),
        ("tca_r", 1.002),
        ("tca_b", 0.998),
        ("scale_md", 1.05),
    ] {
        assert_eq!(values.float(name), value, "{name}");
    }
    assert!(SCHEMA.resolve(&values).is_ok());
    // The Lensfun method, set, with its names.
    let mut lensfun = bytes.clone();
    lensfun[..4].copy_from_slice(&(LENSFUN as i32).to_le_bytes());
    let values = lens_values(&with_params(10, &lensfun)).unwrap();
    assert_eq!(values.choice("method"), LENSFUN);
    assert_eq!(values.text("lens"), "Canon EF 8-15mm f/4L Fisheye USM");
    assert!(SCHEMA.resolve(&values).is_ok());
    // A mode or a target geometry darktable's enums do not have.
    for (word, value) in [(2, 2), (8, 9), (8, -1)] {
        let mut wrong = bytes.clone();
        wrong[word * 4..word * 4 + 4].copy_from_slice(&i32::to_le_bytes(value));
        assert!(
            lens_values(&with_params(10, &wrong)).is_err(),
            "{word} {value}"
        );
    }
}

/// darktable's names as text: read to the first NUL, a field with none cut to 127 bytes on
/// a character's boundary; bytes that are not UTF-8 or a control character refuse the
/// entry, naming the field.
#[test]
fn darktable_s_names_are_read_as_text_or_refuse_the_entry() {
    // The camera's field starts after the method and eight words of version 10.
    let camera = 9 * 4;
    let lens = camera + 128;
    let with_camera = |name: &[u8]| {
        let mut bytes = blob(&fields(10, 7, 1));
        bytes[camera..lens].fill(0);
        bytes[camera..camera + name.len()].copy_from_slice(name);
        lens_values(&with_params(10, &bytes))
    };
    // Bytes after the first NUL are not the name's.
    let values = with_camera(b"Canon EOS 40D\0junk \xff").unwrap();
    assert_eq!(values.text("camera"), "Canon EOS 40D");
    // An empty name, darktable's none.
    assert_eq!(with_camera(b"").unwrap().text("camera"), "");
    // 128 bytes and no NUL: cut to 127, before the two-byte character the 127th starts.
    let full = [&[b'a'; 126][..], "é".as_bytes()].concat();
    assert_eq!(full.len(), 128);
    assert_eq!(with_camera(&full).unwrap().text("camera"), "a".repeat(126));
    for (name, refused) in [
        (&b"Canon \xff"[..], "not UTF-8"),
        (b"Canon\tEOS", "control character"),
        (b"Canon\nEOS", "control character"),
    ] {
        let error = with_camera(name).unwrap_err().to_string();
        assert!(error.contains("lens camera"), "{error}");
        assert!(error.contains(refused), "{error}");
    }
    // The lens's field the same.
    let mut bytes = blob(&fields(10, 7, 1));
    bytes[lens] = 0xff;
    let error = lens_values(&with_params(10, &bytes))
        .unwrap_err()
        .to_string();
    assert!(error.contains("lens lens"), "{error}");
}
