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
    prepare(
        settings,
        &input,
        [width, height],
        1.0,
        &profile(),
        (false, None),
    )
    .unwrap()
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

/// Plans that differ: darktable's defaults, test 0159's radii, the largest and the
/// smallest, at full size, a half, Fit's scale of a 10 MP photo, a fourth and a tenth,
/// and an image narrower than the radii. Each is the settings, the image at the pipe's
/// scale and the scale.
fn plans() -> Vec<(Settings, [u32; 2], f32)> {
    let radii = [
        (1.5, 1.0),
        (2.0, 25.0),
        (10.0, 128.0),
        (1.0, 1.0),
        (10.0, 9.0),
        (4.0, 3.0),
    ];
    let mut plans = Vec::new();
    for (chroma_size, param_size) in radii {
        let settings = Settings {
            chroma_size,
            param_size,
            ..Settings::default()
        };
        for scale in [1.0f32, 0.5, 0.365, 0.25, 0.1] {
            let whole = [640, 480].map(|side| ((side as f32 * scale) as u32).max(1));
            plans.push((settings, whole, scale));
        }
        plans.push((settings, [7, 5], 1.0));
    }
    plans
}

fn prepared_at(settings: &Settings, whole: [u32; 2], scale: f32) -> Prepared {
    let input = ImageDesc::rgba(whole[0], whole[1]);
    prepare(settings, &input, whole, scale, &profile(), (false, None)).unwrap()
}

/// A pass's uniforms' `mode.y`: a short blur's radius.
fn radius_of(pass: &Pass) -> usize {
    u32::from_le_bytes(pass.params[20..24].try_into().unwrap()) as usize
}

#[test]
fn the_short_blur_takes_no_more_scratch_than_the_recursion() {
    // Every contents moved by the short blur lands in a buffer free at that pass, so
    // the buffers are the recursion's, none added, of its sizes.
    let bytes = |scratch: Vec<Scratch>| scratch.iter().map(|s| s.bytes).collect::<Vec<_>>();
    for (settings, whole, scale) in plans() {
        let setup = Setup::new(&settings, whole, scale, &profile());
        let pixels = u64::from(whole[0]) * u64::from(whole[1]);
        assert_eq!(
            bytes(prepared_at(&settings, whole, scale).scratch),
            bytes(recursion_scratch(pixels, &setup.prefilter, &setup.guide)),
            "{settings:?} at {whole:?}, scale {scale}"
        );
    }
}

#[test]
fn the_short_blur_runs_up_to_its_sigma_and_the_tile_to_its_radius() {
    for (settings, whole, scale) in plans() {
        for pass in &prepared_at(&settings, whole, scale).passes {
            let name = pass.entry_point;
            if !name.starts_with("short_") {
                continue;
            }
            let radius = radius_of(pass);
            assert_eq!(pass.tables[0].len(), 4 * (radius + 1), "{name}");
            if name.starts_with("short_tile") {
                assert!(
                    (1..=SHORT_TILE_MAX_RADIUS).contains(&radius),
                    "{name}: {radius}"
                );
            } else {
                assert!(
                    (SHORT_TILE_MAX_RADIUS + 1..=color::gaussian::SHORT_BLUR_MAX_RADIUS)
                        .contains(&radius),
                    "{name}: {radius}"
                );
            }
        }
    }
    // At darktable's defaults every σ is 1 or less, so none runs the recursion;
    // test 0159's guide, σ 3.125 on its grid, does, and its prefilter does not.
    let names = |settings: &Settings| {
        prepared_at(settings, [640, 480], 1.0)
            .passes
            .iter()
            .map(|pass| pass.entry_point)
            .collect::<Vec<_>>()
    };
    assert!(
        !names(&Settings::default())
            .iter()
            .any(|n| n.starts_with("blur_"))
    );
    // The recursion runs for exactly the contents whose σ has no short blur, a columns
    // and a rows pass each: the saturation's one, the prefilter's six, the gradient's
    // one, the guide's nine and its brightness correction's one. The plans reach a σ
    // past 1 that the short blur still takes.
    let mut past_one = false;
    for (settings, whole, scale) in plans() {
        let setup = Setup::new(&settings, whole, scale, &profile());
        let (p, prefilter, guide) = (&setup.process, setup.prefilter.sigma, setup.guide.sigma);
        let contents = [
            (p.sat_sigma, 1),
            (prefilter, 6),
            (p.scharr_sigma, 1),
            (guide, 9),
            (0.1 * guide, 1),
        ];
        past_one |= contents
            .iter()
            .any(|&(sigma, _)| sigma > 1.0 && short_blur_weights(sigma).is_some());
        let recursive: usize = contents
            .iter()
            .filter(|&&(sigma, _)| short_blur_weights(sigma).is_none())
            .map(|&(_, n)| 2 * n)
            .sum();
        let passes = prepared_at(&settings, whole, scale).passes;
        let ran = passes
            .iter()
            .filter(|pass| pass.entry_point.starts_with("blur_"));
        assert_eq!(
            ran.count(),
            recursive,
            "{settings:?} at {whole:?}, scale {scale}"
        );
    }
    assert!(past_one);
    let test_0159 = Settings {
        chroma_size: 2.0,
        param_size: 25.0,
        ..Settings::default()
    };
    let passes = names(&test_0159);
    let guide = passes.iter().position(|&n| n == "guide_init").unwrap();
    assert!(!passes[..guide].iter().any(|n| n.starts_with("blur_")));
    assert!(
        passes[guide..]
            .iter()
            .any(|n| n.starts_with("blur_columns2"))
    );
}

/// What a scratch buffer holds in [`every_pass_reads_what_was_written_for_it`]: what a
/// pass wrote at a binding, or that blurred down its columns, or blurred.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Written { pass: usize, binding: u32 },
    Columns(Box<Value>),
    Blurred(Box<Value>),
}

impl Value {
    fn written(&self) -> u32 {
        self.origin().1
    }

    /// The pass that wrote the value before any blur, and at which binding.
    fn origin(&self) -> (usize, u32) {
        match self {
            Self::Written { pass, binding } => (*pass, *binding),
            Self::Columns(v) | Self::Blurred(v) => v.origin(),
        }
    }

    fn blurs(&self) -> usize {
        match self {
            Self::Written { .. } => 0,
            Self::Columns(v) => v.blurs(),
            Self::Blurred(v) => 1 + v.blurs(),
        }
    }
}

/// The bindings each pass that is not a blur reads and writes, as the kernel's entry
/// points do.
fn reads_and_writes(entry_point: &str) -> (&'static [u32], &'static [u32]) {
    use binding::*;
    match entry_point {
        "sample" => (&[], &[UV, SATURATION, LIGHTNESS]),
        "prefilter_init" => (&[UV], &[GRID_UV, P1, P2]),
        "prefilter_coefficients" => (&[GRID_UV, P1, P2], &[P1, P2, C1]),
        "prefilter_apply" => (&[UV, GRID_UV, P1, P2, C1, SATURATION], &[UV]),
        "corrections_pass" => (
            &[UV, SATURATION, LIGHTNESS],
            &[LIGHTNESS, CORRECTIONS, BRIGHTNESS, WEIGHTS],
        ),
        "guide_downsample" => (
            &[CORRECTIONS, BRIGHTNESS],
            &[GRID_CORRECTIONS, GRID_BRIGHTNESS],
        ),
        "guide_init" => (
            &[UV, GRID_CORRECTIONS, GRID_BRIGHTNESS],
            &[GRID_UV, P1, P2, C1, C2],
        ),
        "guide_coefficients" => (
            &[GRID_UV, GRID_CORRECTIONS, GRID_BRIGHTNESS, P1, P2, C1, C2],
            &[P1, P2, C1],
        ),
        "guide_apply" => (
            &[GRID_UV, P1, P2, C1, WEIGHTS, LIGHTNESS, CORRECTIONS],
            &[CORRECTIONS, BRIGHTNESS],
        ),
        "main" => (&[UV, CORRECTIONS, BRIGHTNESS], &[]),
        other => panic!("{other}: not a pass of the kernel"),
    }
}

#[test]
fn every_pass_reads_what_was_written_for_it() {
    // The passes run on values, not pixels: each pass that is not a blur writes a
    // value of its own at each binding it writes, which replaces every earlier one of
    // that binding, and a blur replaces what it reads with its blur. Every binding a
    // pass reads must then hold the latest value of what that binding is, blurred as
    // often as darktable blurs it, so no buffer the short blur writes holds what a
    // later pass still reads.
    use binding::*;
    let line_pairs = [
        (LINE2_IN, LINE2_OUT),
        (LINE2_IN_B, LINE2_OUT_B),
        (LINE2_IN_C, LINE2_OUT_C),
        (LINE1_IN, LINE1_OUT),
    ];
    for (settings, whole, scale) in plans() {
        let setup = Setup::new(&settings, whole, scale, &profile());
        let in_place = usize::from(setup.guide.in_place);
        let bright = usize::from(short_blur_weights(0.1 * setup.guide.sigma) != Some(vec![1.0]));
        // How often each read is blurred: the grids after their blurs, the saturation
        // and the gradient after theirs, the hue correction where the guide blurs in
        // place.
        let blurs = |entry_point: &str, b: u32| match (entry_point, b) {
            ("prefilter_coefficients", _) => 1,
            ("prefilter_apply", UV) => 0,
            ("prefilter_apply", _) | ("corrections_pass", SATURATION) => 1,
            ("guide_coefficients", GRID_BRIGHTNESS) => bright,
            ("guide_coefficients", _) => 1,
            ("guide_apply", GRID_UV | CORRECTIONS) => in_place,
            ("guide_apply", WEIGHTS) => 0,
            ("guide_apply", _) => 1,
            _ => 0,
        };
        // What a binding may hold besides its own: the image's corrections where the
        // guide's grid is the image, and its chromaticity where the guide applies to it.
        let holds = |b: u32, written: u32| {
            written == b
                || matches!(
                    (b, written),
                    (GRID_CORRECTIONS, CORRECTIONS) | (GRID_BRIGHTNESS, BRIGHTNESS) | (GRID_UV, UV)
                )
        };
        let plan = format!("{settings:?} at {whole:?}, scale {scale}");
        let prepared = prepared_at(&settings, whole, scale);
        let mut buffers: Vec<Option<Value>> = vec![None; prepared.scratch.len()];
        let mut latest: Vec<Value> = Vec::new();
        for (index, pass) in prepared.passes.iter().enumerate() {
            let name = pass.entry_point;
            let buffer = |b: u32| {
                pass.bindings
                    .iter()
                    .find_map(|binding| match binding.resource {
                        Resource::Scratch(buffer) if binding.binding == b => Some(buffer),
                        _ => None,
                    })
            };
            let read = |buffers: &[Option<Value>], b: u32| {
                let buffer = buffer(b).unwrap_or_else(|| panic!("{plan}: {name} binds {b}"));
                buffers[buffer]
                    .clone()
                    .unwrap_or_else(|| panic!("{plan}: {name} reads {b} unwritten"))
            };
            if name.starts_with("blur_") || name.starts_with("short_") {
                let (columns, rows) = (name.contains("_columns"), name.contains("_rows"));
                if name.starts_with("short_") {
                    // One dispatch reads and writes at once: no buffer it writes may be
                    // one it reads or another it writes.
                    let pairs = line_pairs
                        .iter()
                        .filter_map(|&(i, o)| Some((buffer(i)?, buffer(o)?)));
                    let (ins, outs): (Vec<usize>, Vec<usize>) = pairs.unzip();
                    for (n, out) in outs.iter().enumerate() {
                        assert!(!ins.contains(out), "{plan}: {name} writes what it reads");
                        assert!(
                            !outs[..n].contains(out),
                            "{plan}: {name} writes a buffer twice"
                        );
                    }
                }
                for (line_in, line_out) in line_pairs {
                    let Some(out) = buffer(line_out) else {
                        continue;
                    };
                    let value = read(&buffers, line_in);
                    if columns {
                        assert!(latest.contains(&value), "{plan}: {name} of {value:?}");
                        buffers[out] = Some(Value::Columns(Box::new(value)));
                        continue;
                    }
                    // A rows pass blurs what a columns pass wrote; a tile, the value.
                    let blurred = match value {
                        Value::Columns(value) if rows => *value,
                        value if !rows => value,
                        value => panic!("{plan}: {name} of {value:?}"),
                    };
                    assert!(latest.contains(&blurred), "{plan}: {name} of {blurred:?}");
                    latest.retain(|v| *v != blurred);
                    let value = Value::Blurred(Box::new(blurred));
                    latest.push(value.clone());
                    buffers[out] = Some(value);
                }
                continue;
            }
            let (reads, writes) = reads_and_writes(name);
            for &b in reads {
                let value = read(&buffers, b);
                assert!(
                    latest.contains(&value),
                    "{plan}: {name} reads {b}: {value:?}, replaced"
                );
                assert!(
                    holds(b, value.written()),
                    "{plan}: {name} reads {b}: {value:?}"
                );
                assert_eq!(
                    value.blurs(),
                    blurs(name, b),
                    "{plan}: {name} reads {b}: {value:?}"
                );
            }
            for &b in writes {
                let value = Value::Written {
                    pass: index,
                    binding: b,
                };
                latest.retain(|v| v.written() != b);
                latest.push(value.clone());
                buffers[buffer(b).unwrap()] = Some(value);
            }
        }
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

// The frozen layout of a slow drag (decision 176; docs/ports/colorequal.md, The frozen
// layout).

/// The golden cases' settings the layout depends on, as their sidecars give them migrated
/// to version 4: test 0159's, with the guided filter, a hue analysis radius of 2 and an
/// effect radius of 25, and test 0158's filter switch and radii, without the filter, its
/// curves and white level left at their defaults; and darktable's defaults, both filters
/// blurring in place.
fn golden_settings() -> [(&'static str, Settings); 3] {
    let soften = |v: f32| 1.0 + 0.75 * (v - 1.0);
    let test_0159 = Settings {
        threshold: 0.024 + 0.1,
        chroma_size: 2.0,
        param_size: 25.0,
        saturation: [1.3297, 1.0, 0.667, 1.0, 1.3939, 1.0, 0.6185, 1.0].map(soften),
        hue: [42.75, -22.49, 0.0, 0.0, 40.9, 0.0, -44.75, 0.0],
        brightness: [1.0, 1.1675, 1.0, 0.8463, 1.0, 1.3491, 1.0, 0.6816].map(soften),
        ..Settings::default()
    };
    let test_0158 = Settings {
        use_filter: false,
        chroma_size: 5.0,
        param_size: 5.0,
        ..Settings::default()
    };
    [
        ("test 0159", test_0159),
        ("test 0158", test_0158),
        ("darktable's defaults", Settings::default()),
    ]
}

/// [`plans`], and the golden cases' settings at full size, a half, Fit's scale of a 10 MP
/// photo, a fourth and a tenth.
fn frozen_plans() -> Vec<(Settings, [u32; 2], f32)> {
    let mut all = plans();
    for (_, settings) in golden_settings() {
        for scale in [1.0f32, 0.5, 0.365, 0.25, 0.1] {
            let whole = [640, 480].map(|side| ((side as f32 * scale) as u32).max(1));
            all.push((settings, whole, scale));
        }
    }
    all
}

/// The ordinary layout and the frozen one.
fn layouts(settings: &Settings, whole: [u32; 2], scale: f32) -> [Prepared; 2] {
    let input = ImageDesc::rgba(whole[0], whole[1]);
    [false, true].map(|drag_freeze| {
        prepare(
            settings,
            &input,
            whole,
            scale,
            &profile(),
            (drag_freeze, None),
        )
        .unwrap()
    })
}

/// A pass with its scratch bindings' buffers left out: what the two layouts share.
fn unbound(pass: &Pass) -> Pass {
    let mut pass = pass.clone();
    for binding in &mut pass.bindings {
        if let Resource::Scratch(_) = binding.resource {
            binding.resource = Resource::Scratch(0);
        }
    }
    pass
}

#[test]
fn the_two_layouts_have_the_same_passes() {
    // The same passes in the same order, of the same kinds, flags, sizes, uniforms and
    // tables, binding the same bindings: only their scratch buffers and the scratch
    // sizes differ.
    for (settings, whole, scale) in frozen_plans() {
        let plan = format!("{settings:?} at {whole:?}, scale {scale}");
        let [ordinary, frozen] = layouts(&settings, whole, scale);
        assert_eq!(ordinary.output, frozen.output, "{plan}");
        assert_eq!(
            ordinary.passes.iter().map(unbound).collect::<Vec<_>>(),
            frozen.passes.iter().map(unbound).collect::<Vec<_>>(),
            "{plan}"
        );
        if !settings.use_filter {
            assert_eq!(ordinary, frozen, "{plan}");
        }
    }
}

#[test]
fn the_filters_whole_image_work_freezes_but_what_they_apply_to() {
    // The guide's coefficients and the blurs of its means freeze; the passes that make the
    // image it applies to, and those that apply it, never do. Its start freezes only
    // where it does not blur in place, since in place it copies the chromaticity it then
    // applies to, whose blur reruns too; so do the blurs of the image's own saturation,
    // gradient and corrections. The prefilter, which smooths the chromaticity itself, never
    // freezes: its `b` carries the colour a drag upstream changes.
    let rerun = [
        "sample",
        "prefilter_init",
        "prefilter_coefficients",
        "prefilter_apply",
        "corrections_pass",
        "guide_apply",
        "main",
    ];
    let frozen = ["guide_downsample", "guide_coefficients"];
    for (settings, whole, scale) in frozen_plans() {
        let plan = format!("{settings:?} at {whole:?}, scale {scale}");
        let setup = Setup::new(&settings, whole, scale, &profile());
        let [prepared, _] = layouts(&settings, whole, scale);
        if !settings.use_filter {
            assert!(!prepared.passes.iter().any(|pass| pass.frozen_in_drag));
            continue;
        }
        let apply = prepared
            .passes
            .iter()
            .position(|pass| pass.entry_point == "guide_apply");
        let mut buffers: Vec<Option<Value>> = vec![None; prepared.scratch.len()];
        let full = run(&prepared, &mut buffers, false);
        // Whether a blur of what a pass wrote at a binding freezes.
        let blur_freezes = |(writer, b): (usize, u32)| {
            let by_prefilter = prepared.passes[writer]
                .entry_point
                .starts_with("prefilter_");
            match b {
                _ if by_prefilter => false,
                binding::SATURATION | binding::LIGHTNESS => false,
                binding::CORRECTIONS | binding::BRIGHTNESS => false,
                binding::GRID_UV => !setup.guide.in_place,
                _ => true,
            }
        };
        for (index, pass) in prepared.passes.iter().enumerate() {
            let name = pass.entry_point;
            let blurred = || full.reads[index].iter().flatten().map(|(_, v)| v.origin());
            let freezes = match name {
                "guide_init" => !setup.guide.in_place,
                name if rerun.contains(&name) => false,
                name if frozen.contains(&name) => true,
                name if name.starts_with("blur_") || name.starts_with("short_") => {
                    blurred().all(blur_freezes)
                }
                name => panic!("{name}: not a pass of the kernel"),
            };
            assert_eq!(pass.frozen_in_drag, freezes, "{plan}: {name}");
            if pass.frozen_in_drag {
                assert_eq!(pass.kind, PassKind::Reduction, "{plan}: {name}");
                assert!(apply.is_some_and(|apply| index < apply), "{plan}: {name}");
            }
        }
        assert!(
            prepared.passes.iter().any(|pass| pass.frozen_in_drag),
            "{plan}"
        );
    }
}

/// What a run of a plan's passes on values reads and writes: the value each pass read
/// at each binding it reads, `None` for a pass the run skips, and the buffers each pass
/// wrote.
struct Run {
    reads: Vec<Option<Vec<(u32, Value)>>>,
    writes: Vec<Vec<usize>>,
}

/// Runs `prepared`'s passes on values over `buffers`, as
/// [`every_pass_reads_what_was_written_for_it`] does, those frozen through a slow drag
/// left out where `frozen_step`: each pass that is not a blur writes a value of its own
/// at each binding it writes, the same at each run, and a blur writes its blur of what it
/// reads.
fn run(prepared: &Prepared, buffers: &mut [Option<Value>], frozen_step: bool) -> Run {
    use binding::*;
    let line_pairs = [
        (LINE2_IN, LINE2_OUT),
        (LINE2_IN_B, LINE2_OUT_B),
        (LINE2_IN_C, LINE2_OUT_C),
        (LINE1_IN, LINE1_OUT),
    ];
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    for (index, pass) in prepared.passes.iter().enumerate() {
        let name = pass.entry_point;
        let buffer = |b: u32| {
            pass.bindings
                .iter()
                .find_map(|binding| match binding.resource {
                    Resource::Scratch(buffer) if binding.binding == b => Some(buffer),
                    _ => None,
                })
        };
        if frozen_step && pass.frozen_in_drag {
            reads.push(None);
            writes.push(Vec::new());
            continue;
        }
        let read = |buffers: &[Option<Value>], b: u32| {
            let buffer = buffer(b).unwrap_or_else(|| panic!("{name} binds {b}"));
            buffers[buffer]
                .clone()
                .unwrap_or_else(|| panic!("{name} reads {b} unwritten"))
        };
        let mut read_here = Vec::new();
        let mut written = Vec::new();
        if name.starts_with("blur_") || name.starts_with("short_") {
            let (columns, rows) = (name.contains("_columns"), name.contains("_rows"));
            for (line_in, line_out) in line_pairs {
                let Some(out) = buffer(line_out) else {
                    continue;
                };
                let value = read(buffers, line_in);
                read_here.push((line_in, value.clone()));
                let value = match value {
                    value if columns => Value::Columns(Box::new(value)),
                    Value::Columns(value) if rows => Value::Blurred(value),
                    value => Value::Blurred(Box::new(value)),
                };
                written.push((out, value));
            }
        } else {
            let (bindings_read, bindings_written) = reads_and_writes(name);
            for &b in bindings_read {
                read_here.push((b, read(buffers, b)));
            }
            for &b in bindings_written {
                let value = Value::Written {
                    pass: index,
                    binding: b,
                };
                written.push((buffer(b).unwrap(), value));
            }
        }
        // One dispatch reads everything before it writes.
        let mut wrote = Vec::new();
        for (out, value) in written {
            buffers[out] = Some(value);
            wrote.push(out);
        }
        reads.push(Some(read_here));
        writes.push(wrote);
    }
    Run { reads, writes }
}

/// A full render's run of `prepared` on values, then a drag's frozen step's.
fn full_then_frozen(prepared: &Prepared) -> (Run, Run) {
    let mut buffers: Vec<Option<Value>> = vec![None; prepared.scratch.len()];
    let full = run(prepared, &mut buffers, false);
    let step = run(prepared, &mut buffers, true);
    (full, step)
}

#[test]
fn a_frozen_step_reads_what_the_full_render_read() {
    // A frozen step over an unchanged input: every pass it runs, each one not frozen,
    // reads what it read in the full render before it, at every binding, so the frozen
    // results survive the passes that rerun; and so does a second step after it.
    for (settings, whole, scale) in frozen_plans() {
        // Without the filter nothing freezes, and `main` binds placeholders.
        if !settings.use_filter {
            continue;
        }
        let plan = format!("{settings:?} at {whole:?}, scale {scale}");
        let [_, frozen] = layouts(&settings, whole, scale);
        let mut buffers: Vec<Option<Value>> = vec![None; frozen.scratch.len()];
        let full = run(&frozen, &mut buffers, false);
        for step in 1..=2 {
            let stepped = run(&frozen, &mut buffers, true);
            for (index, pass) in frozen.passes.iter().enumerate() {
                let Some(reads) = &stepped.reads[index] else {
                    assert!(pass.frozen_in_drag, "{plan}");
                    continue;
                };
                assert_eq!(
                    Some(reads),
                    full.reads[index].as_ref(),
                    "{plan}, step {step}: {} (pass {index})",
                    pass.entry_point
                );
            }
        }
    }
    // The ordinary layout reuses buffers that hold frozen results, which is why the
    // frozen layout exists: at darktable's defaults a frozen step there reads otherwise.
    let [ordinary, _] = layouts(&Settings::default(), [640, 480], 1.0);
    let (full, step) = full_then_frozen(&ordinary);
    assert!(
        (step.reads.iter().zip(&full.reads)).any(|(step, full)| step.is_some() && step != full)
    );
}

#[test]
fn no_pass_not_frozen_and_no_reuse_writes_a_frozen_result() {
    // Each buffer a pass not frozen reads a frozen pass's result from: no pass not frozen
    // writes it anywhere in the plan, and no pass writes it after that result, so the
    // full render leaves it there for a frozen step.
    for (settings, whole, scale) in frozen_plans() {
        if !settings.use_filter {
            continue;
        }
        let plan = format!("{settings:?} at {whole:?}, scale {scale}");
        let [_, frozen] = layouts(&settings, whole, scale);
        let (full, _) = full_then_frozen(&frozen);
        let passes = &frozen.passes;
        let mut last_writer: Vec<Option<usize>> = vec![None; frozen.scratch.len()];
        let mut results: Vec<(usize, usize)> = Vec::new();
        for (index, pass) in passes.iter().enumerate() {
            if !pass.frozen_in_drag {
                for binding in &pass.bindings {
                    let Resource::Scratch(buffer) = binding.resource else {
                        continue;
                    };
                    let read = |(b, _): &(u32, Value)| *b == binding.binding;
                    let reads = full.reads[index].as_ref().unwrap();
                    if let Some(writer) = last_writer[buffer]
                        && passes[writer].frozen_in_drag
                        && reads.iter().any(read)
                    {
                        results.push((buffer, writer));
                    }
                }
            }
            for &buffer in &full.writes[index] {
                last_writer[buffer] = Some(index);
            }
        }
        assert!(!results.is_empty(), "{plan}");
        for (buffer, writer) in results {
            for (index, pass) in passes.iter().enumerate() {
                if !full.writes[index].contains(&buffer) {
                    continue;
                }
                let name = passes[writer].entry_point;
                assert!(
                    pass.frozen_in_drag,
                    "{plan}: {} writes {name}'s result",
                    pass.entry_point
                );
                assert!(
                    index <= writer,
                    "{plan}: {} reuses {name}'s result's buffer",
                    pass.entry_point
                );
            }
        }
    }
}

#[test]
fn the_frozen_layout_takes_40_bytes_a_pixel_more_at_darktable_s_defaults() {
    // Both filters blur in place, so every grid is the image: 84 bytes a pixel in the
    // ordinary layout and 124 in the frozen one, at any scale (docs/ports/colorequal.md,
    // The frozen layout).
    for (whole, scale) in [
        ([2400, 1600], 0.5),
        ([1424, 1899], 0.365),
        ([640, 480], 1.0),
    ] {
        let pixels = u64::from(whole[0]) * u64::from(whole[1]);
        let [ordinary, frozen] = layouts(&Settings::default(), whole, scale);
        let bytes = |p: &Prepared| p.scratch.iter().map(|s| s.bytes).sum::<u64>();
        assert_eq!(bytes(&ordinary), 84 * pixels, "{whole:?}");
        assert_eq!(bytes(&frozen), 124 * pixels, "{whole:?}");
    }
}

#[test]
fn the_zoomed_interim_resamples_what_main_reads_and_nothing_else() {
    // In both layouts, each buffer `main` binds is a grid of the whole image at the pipe's
    // scale, its channels its binding's, filling the buffer; every other buffer, and every
    // one without the filter, takes no interim (decision 99).
    for (settings, whole, scale) in frozen_plans() {
        let plan = format!("{settings:?} at {whole:?}, scale {scale}");
        for prepared in layouts(&settings, whole, scale) {
            let main = (prepared.passes.iter())
                .find(|pass| pass.entry_point == "main")
                .expect("a main pass");
            let read: Vec<(usize, u32)> = (main.bindings.iter())
                .filter_map(|bound| match bound.resource {
                    Resource::Scratch(index) => Some((index, bound.binding)),
                    _ => None,
                })
                .collect();
            for (index, scratch) in prepared.scratch.iter().enumerate() {
                let binding = read.iter().find(|(at, _)| *at == index).map(|(_, b)| *b);
                let expected = match binding.filter(|_| settings.use_filter) {
                    Some(binding) => {
                        let channels = match binding {
                            binding::UV | binding::CORRECTIONS => 2,
                            binding::BRIGHTNESS => 1,
                            other => panic!("{plan}: main binds scratch at {other}"),
                        };
                        let bytes = u64::from(whole[0]) * u64::from(whole[1]) * channels * 4;
                        assert_eq!(scratch.bytes, bytes, "{plan}: buffer {index}");
                        Interim::Resample {
                            width: whole[0],
                            height: whole[1],
                            channels: channels as u32,
                        }
                    }
                    None => Interim::None,
                };
                assert_eq!(scratch.interim, expected, "{plan}: buffer {index}");
            }
        }
    }
}

#[test]
fn the_whole_image_reach_sums_the_filters_blurs() {
    // darktable's defaults at 100%: the saturation's and the gradient's blurs at σ 1, a
    // radius of 11 each, the gradient a pixel more; the prefilter's two at σ 0.75 on the
    // image, 8 each; the guide's two at σ 0.5, 5 each, and its brightness's at 0.05, none.
    // The corrections reach 16 and the guide 10 more; the gradient 23.
    let defaults = Settings::default();
    assert_eq!(whole_image_reach(&defaults, 1.0), Some(26));
    // At 57% every σ shrinks with the scale, and the reach with it.
    assert_eq!(whole_image_reach(&defaults, 0.57), Some(14));
    // Both grids a third of the image: each grid's blurs at σ 5 / 3, 18 cells, counted
    // at four pixels a cell with three more cells, 156 for each filter.
    let thirds = Settings {
        chroma_size: 10.0,
        param_size: 10.0,
        ..Settings::default()
    };
    assert_eq!(whole_image_reach(&thirds, 1.0), Some(312));
    // Test 0159's guide, an effect radius of 25, blurs by the recursion at 100%: the
    // stage is rounded whole.
    let guide = Settings {
        chroma_size: 2.0,
        param_size: 25.0,
        ..Settings::default()
    };
    assert_eq!(whole_image_reach(&guide, 1.0), None);
    // Without the filter there is nothing to reach.
    let per_pixel = Settings {
        use_filter: false,
        ..Settings::default()
    };
    assert_eq!(whole_image_reach(&per_pixel, 1.0), Some(0));
}
