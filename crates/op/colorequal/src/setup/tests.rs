// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2022-2026  darktable developers (ported from src/iop/colorequal.c)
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

use apertrust_color::colour_equalizer::hue_node;

use super::*;

fn profile() -> WorkingProfile {
    WorkingProfile::linear_rec2020()
}

/// The kept curves and gamut table are those of the settings and the profile asked
/// for, whichever were asked for before.
#[test]
fn the_kept_curves_and_gamut_are_those_asked_for() {
    let flat = Settings::default();
    let bent = Settings {
        saturation: [0.7; NODES],
        ..flat
    };
    for settings in [flat, bent, bent, flat] {
        assert_eq!(Curves::new(&settings), Curves::build(&settings));
    }
    let profile = profile();
    let direct = ucs::gamut_lut(&color::mul(
        &color::XYZ_D50_TO_D65_CAT16,
        &profile.rgb_to_xyz_d50,
    ));
    for _ in 0..2 {
        assert_eq!(Setup::new(&flat, [64, 48], 1.0, &profile).gamut, direct);
    }
}

#[test]
fn the_default_curves_are_flat_but_for_the_rbfs_ripple() {
    // Nodes at 1 interpolate 1 at every node; between them a radial basis
    // interpolation ripples. Hue nodes at 0 give 0 exactly.
    let curves = Curves::new(&Settings::default());
    assert!(curves.hue.iter().all(|&v| v == 0.0));
    let ripple = curves
        .saturation
        .iter()
        .map(|v| (v - 1.0).abs())
        .fold(0.0, f32::max);
    // 1.5e-3 at darktable's smoothing, the curve dipping between the nodes.
    assert!(ripple > 1e-3 && ripple < 2e-3, "{ripple}");
    assert_eq!(curves.saturation, curves.brightness);
}

#[test]
fn a_curve_passes_through_its_nodes() {
    let settings = Settings {
        saturation: [1.2, 0.8, 1.0, 1.5, 0.3, 1.0, 0.9, 1.1],
        ..Settings::default()
    };
    let curves = Curves::new(&settings);
    for k in 0..NODES {
        // The node's hue in the table's coordinate, -π to π, then the nearest
        // entries, interpolated.
        let mut hue = hue_node(k, 0.0);
        if hue >= PI {
            hue -= 2.0 * PI;
        }
        let x = LUT_SIZE as f32 * (hue + PI) / (2.0 * PI);
        let i = x.floor() as usize % LUT_SIZE;
        let j = (i + 1) % LUT_SIZE;
        let value =
            curves.saturation[i] + (x - x.floor()) * (curves.saturation[j] - curves.saturation[i]);
        assert!(
            (value - settings.saturation[k]).abs() < 2e-2,
            "{k}: {value}"
        );
    }
}

#[test]
fn the_curves_are_linear_in_their_nodes() {
    let settings = Settings {
        hue: [10.0, -5.0, 0.0, 20.0, 0.0, -30.0, 0.0, 5.0],
        saturation: [1.3, 1.0, 0.7, 1.0, 1.2, 1.0, 0.9, 1.0],
        ..Settings::default()
    };
    let base = Curves::new(&settings);
    let [d_hue, d_saturation, _] = red_node_derivatives(&settings, &base);
    let step = 0.01;
    let mut moved = settings;
    moved.hue[0] += step;
    moved.saturation[0] += step;
    let moved = Curves::new(&moved);
    for i in 0..LUT_SIZE {
        let hue = (moved.hue[i] - base.hue[i]) / step;
        assert!((hue - d_hue[i]).abs() < 1e-4, "hue {i}: {hue} {}", d_hue[i]);
        let saturation = (moved.saturation[i] - base.saturation[i]) / step;
        assert!(
            (saturation - d_saturation[i]).abs() < 2e-3,
            "saturation {i}: {saturation} {}",
            d_saturation[i]
        );
    }
}

#[test]
fn the_weights_are_darktables_logistic() {
    let table = satweights(0.0);
    assert_eq!(table.len(), 2 * SATSIZE + 1);
    assert_eq!(table[SATSIZE], 0.5);
    // Saturation 0.1 past the shift: 1 / (1 + e^-3).
    assert!((satweight(&table, 0.1) - 1.0 / (1.0 + (-3.0f32).exp())).abs() < 1e-5);
    assert!(satweight(&table, -1.0) < 1e-6 && satweight(&table, 1.0) > 1.0 - 1e-6);
    // Steeper with contrast.
    assert!(satweight(&satweights(1.0), 0.05) > satweight(&table, 0.05));
}

#[test]
fn the_process_values_are_darktables() {
    let process = Process::new(&Settings::default(), 1.0);
    // Inflection at 6%: -0.015 + 0.3 · 0.25.
    assert!((process.sat_shift - 0.06).abs() < 1e-7);
    assert!((process.bright_shift - 0.07).abs() < 1e-7);
    assert_eq!(process.gradient_amp, 4.0);
    assert_eq!(process.hue_sigma, 0.75);
    assert_eq!(process.par_sigma, 0.5);
    assert_eq!((process.sat_sigma, process.scharr_sigma), (1.0, 1.0));
    assert_eq!(process.white, ucs::y_to_l_star(2.0));
    let half = Process::new(&Settings::default(), 0.5);
    assert_eq!(
        (half.sat_sigma, half.gradient_amp, half.hue_sigma),
        (0.5, 1.0, 0.375)
    );
}

#[test]
fn the_grids_downsample_as_darktable() {
    // Test 0159's effect radius of 25: σ 12.5, a fourth of the image.
    let grid = Grid::new(12.5, [3908, 2602]);
    assert_eq!(
        (grid.size, grid.sigma, grid.resized),
        ([977, 650], 3.125, true)
    );
    // Its hue analysis radius of 2: σ 1, the image itself, σ 1.
    let grid = Grid::new(1.0, [3908, 2602]);
    assert_eq!(
        (grid.size, grid.sigma, grid.resized),
        ([3908, 2602], 1.0, false)
    );
    // σ 4.4: floor(2.9) = 2.
    assert_eq!(Grid::new(4.4, [100, 50]).size, [50, 25]);
    assert_eq!(Grid::new(0.1, [100, 50]).sigma, 0.2);
}

#[test]
fn a_smaller_view_blurs_in_place_only_where_the_export_does() {
    // Test 0159's effect radius of 25, σ 12.5: at scale 1, darktable's grid, a fourth
    // of the image, not in place.
    let export = Grid::scaled(12.5, [3908, 2602], 12.5);
    assert_eq!(export, Grid::new(12.5, [3908, 2602]));
    assert_eq!(
        (export.size, export.resized, export.in_place),
        ([977, 650], true, false)
    );
    // At a fourth, σ 3.125: darktable's grid is the image, where darktable's preview
    // blurs in place; the export's does not, so neither does the view.
    let view = Grid::scaled(3.125, [977, 650], 12.5);
    assert_eq!((view.size, view.sigma), ([977, 650], 3.125));
    assert!(!view.resized && !view.in_place);
    assert!(Grid::new(3.125, [977, 650]).in_place);
    // A σ under 3.5 at full resolution, where darktable's export blurs in place: in
    // place at every scale. At 3.5 itself the export downsamples by 2.
    for full in [0.5, 1.0, 3.49] {
        for scale in [1.0, 0.5, 0.25, 0.125] {
            let grid = Grid::scaled(full * scale, [400, 300], full);
            assert!(grid.in_place && !grid.resized, "σ {full} at {scale}");
            assert_eq!(grid, Grid::new(full * scale, [400, 300]));
        }
    }
    assert!(!Grid::scaled(3.5, [400, 300], 3.5).in_place);
    assert!(!Grid::scaled(1.75, [200, 150], 3.5).in_place);
    // The setup gives both filters theirs: test 0159's radii at a fourth.
    let settings = Settings {
        chroma_size: 2.0,
        param_size: 25.0,
        ..Settings::default()
    };
    let setup = Setup::new(&settings, [977, 650], 0.25, &profile());
    assert!(setup.prefilter.in_place && !setup.prefilter.resized);
    assert!(!setup.guide.in_place && !setup.guide.resized);
}

fn prepared(settings: &Settings, width: u32, height: u32) -> Prepared {
    let input = ImageDesc::rgba(width, height);
    prepare(settings, &input, [width, height], 1.0, &profile()).unwrap()
}

#[test]
fn without_the_filter_one_pass_does_everything() {
    let settings = Settings {
        use_filter: false,
        ..Settings::default()
    };
    let prepared = prepared(&settings, 64, 48);
    assert_eq!(prepared.passes.len(), 1);
    let main = &prepared.passes[0];
    assert_eq!((main.entry_point, main.kind), ("main", PassKind::PerPixel));
    assert_eq!(main.params.len(), PARAMS_SIZE);
    assert_eq!(main.tables[0].len(), 4 * 7 * LUT_SIZE);
    assert_eq!(prepared.scratch.len(), 3);
}

#[test]
fn with_the_filter_every_pass_binds_what_it_may() {
    for param_size in [1.0, 25.0] {
        let settings = Settings {
            param_size,
            ..Settings::default()
        };
        let filtered = prepared(&settings, 640, 480);
        let main = filtered.passes.last().unwrap();
        assert_eq!(main.entry_point, "main");
        for pass in &filtered.passes {
            assert_eq!(pass.params.len(), PARAMS_SIZE, "{}", pass.entry_point);
            let storage = pass
                .bindings
                .iter()
                .filter(|b| b.resource != Resource::Uniforms)
                .count();
            assert!(storage <= 8, "{}: {storage}", pass.entry_point);
            let has = |resource| pass.bindings.iter().any(|b| b.resource == resource);
            // Only `main` writes the output and is per pixel; only it and `sample`
            // read the input.
            assert_eq!(has(Resource::Output), pass.entry_point == "main");
            assert_eq!(pass.kind == PassKind::PerPixel, pass.entry_point == "main");
            assert_eq!(
                has(Resource::Input),
                matches!(pass.entry_point, "main" | "sample")
            );
            for binding in &pass.bindings {
                if let Resource::Scratch(index) = binding.resource {
                    assert!(index < filtered.scratch.len(), "{}", pass.entry_point);
                }
                // No pass binds one buffer twice.
                assert_eq!(
                    pass.bindings
                        .iter()
                        .filter(|b| b.resource == binding.resource)
                        .count(),
                    1,
                    "{}",
                    pass.entry_point
                );
            }
        }
        // `main` binds the same in both modes, for the derivative entry points.
        let unfiltered = prepared(
            &Settings {
                use_filter: false,
                ..settings
            },
            640,
            480,
        );
        let bound = |pass: &Pass| pass.bindings.iter().map(|b| b.binding).collect::<Vec<_>>();
        assert_eq!(bound(main), bound(&unfiltered.passes[0]));
        assert_eq!(
            filtered.scratch.len(),
            if param_size > 7.0 { 14 } else { 12 }
        );
    }
}

#[test]
fn only_the_guide_reads_the_effect_radius() {
    // The prefilter's passes hold neither the effect radius nor the curves.
    let base = Settings::default();
    let other = Settings {
        param_size: 3.0,
        hue: [10.0; NODES],
        ..base
    };
    let a = prepared(&base, 320, 200);
    let b = prepared(&other, 320, 200);
    let prefilter = |p: &Prepared| {
        p.passes
            .iter()
            .take_while(|pass| pass.entry_point != "corrections_pass")
            .map(|pass| (pass.params.clone(), pass.tables.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(prefilter(&a), prefilter(&b));
}
