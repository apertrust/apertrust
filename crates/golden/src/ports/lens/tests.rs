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
use apertrust_operations::lens::{ALL, LENSFUN, ONLY_VIGNETTE};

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
    assert_eq!(lens.len(), 11);
    for case in cases::CASES {
        assert_eq!(
            case.reference == Reference::Next,
            is_lens(case),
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

/// Each lens case's synthetic sweep carries its raw's corrections, as `apertrust-raw`
/// reads them: needs `APERTRUST_TEST_IMAGES` and the raw corpus.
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
        assert!(camera.lens_correction.is_some(), "{}", case.name);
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
