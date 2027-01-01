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

use apertrust_plugin::{Note, NoteKind, Value, WarpInterpolator};

use super::*;
use crate::testing::{
    LENSFUN_LENSES, LensfunLens, MANUAL_VIGNETTE, NEWTON_LENSES, lensfun_params, vignetted,
};
use crate::{ALL, CORRECT, Interpolator, SCHEMA};
use apertrust_lensfun::DistortionModel;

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

/// Distort mode's maps in the table, the inverses lensfun adds with `reverse`: the
/// distortion's first (250), at its model's place with poly3's `1 / k1` and `(1 − k1) /
/// k1` as lensfun's floats, the scale last (900) with its factor, TCA's inverse with
/// linear's `1 / kr` and `1 / kb`, and vignetting's polynomial; the mode row 1 and the
/// warp's flag on, and vignetting's factor left to the warp's output.
#[test]
fn the_table_holds_distort_mode_s_inverses() {
    let distort = Value::Choice(DISTORT);
    for (name, model, tca) in [
        ("Macro USM between distances", 3.0, 2.0),
        ("70-200mm", 1.0, 0.0),
        ("G12", 2.0, 2.0),
        ("Distagon", 3.0, 1.0),
        ("Lumix", 3.0, 2.0),
    ] {
        let params = lensfun_params(
            lens(name),
            &[("inverse", distort.clone()), ("scale", Value::Float(1.1))],
        );
        let committed = commit(database(), &params, &ImageContext::full(600, 400));
        let (modifier, _) = committed.modifier([600.0, 400.0], false).unwrap();
        let table = Table::of(&modifier).unwrap();
        assert_eq!(table.mode, [1.0, 1.0, 0.0, 0.0], "{name}");
        assert_eq!(table.maps[1..3], [model, tca], "{name}");
        let maps = modifier.coord_maps();
        assert_eq!(maps.first().unwrap().priority, 250, "{name}");
        let last = maps.last().unwrap();
        assert_eq!(last.priority, 900, "{name}");
        let CoordMap::Scale { factor } = last.map else {
            panic!("{name}: {:?}", last.map);
        };
        assert_eq!(table.maps[0], factor, "{name}");
        assert!((factor - 1.1).abs() < 1e-6, "{name}: {factor}");
        match maps[0].map {
            CoordMap::UnDistPoly3 { inv_k1 } => {
                let inv_k1_64 = f64::from(inv_k1);
                let a = ((1.0 - 1.0 / inv_k1_64) * inv_k1_64) as f32;
                assert_eq!(table.distortion, [inv_k1, a, 0.0, 0.0], "{name}");
            }
            CoordMap::UnDistPoly5 { k1, k2 } => {
                assert_eq!(table.distortion, [k1, k2, 0.0, 0.0], "{name}");
            }
            CoordMap::UnDistPtLens { a, b, c } => {
                assert_eq!(table.distortion[..3], [a, b, c], "{name}");
                assert!((table.distortion[3] - (1.0 - a - b - c)).abs() < 1e-6);
            }
            map => panic!("{name}: {map:?}"),
        }
        for callback in modifier.subpixel_maps() {
            match callback.map {
                SubpixelMap::UnTcaLinear { kr, kb } => assert_eq!(table.tca[..2], [kr, kb]),
                SubpixelMap::UnTcaPoly3 { terms } => assert_eq!(table.tca[..6], terms),
                map => panic!("{name}: {map:?}"),
            }
        }
        for callback in modifier.colour_maps() {
            assert!(callback.map.reverse, "{name}");
            let [k1, k2, k3] = callback.map.terms;
            assert_eq!(
                table.vignetting,
                [k1, k2, k3, callback.map.to_diagonal],
                "{name}"
            );
        }
        assert!(!table.vignettes_input(), "{name}");
    }
    // Correct mode's row is 0 but for the warp; vignetting alone in distort mode moves no
    // pixel, so `lensfun_vignette` multiplies the input by it.
    let correct = table(&lensfun_params(lens("Lumix"), &[]));
    assert_eq!(correct.mode, [0.0, 1.0, 0.0, 0.0]);
    assert!(correct.vignettes_input());
    let alone = table(&lensfun_params(
        lens("Lumix"),
        &[
            ("inverse", distort),
            ("modify_flags", Value::Choice(modify_flags_of(VIGNETTING))),
        ],
    ));
    assert_eq!(alone.mode, [1.0, 0.0, 0.0, 0.0]);
    assert!(!alone.warps() && alone.vignettes_input());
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
    let plain = floats(&table.bytes(None, &Rim::default()));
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
    assert_eq!(plain[40..44], table.mode);
    assert!(plain[44..].iter().all(|&value| value == 0.0));
    let params = vignetted(&lensfun_params(lens("Lumix"), &[]), MANUAL_VIGNETTE);
    let vignette = manual_vignette(&params).unwrap();
    let with = floats(&table.bytes(Some(&vignette), &Rim::default()));
    // The embedded method's splines take the same floats before the vignette's.
    assert_eq!(Splines::zero().bytes().len(), 4 * MODIFIER_FLOATS);
    assert_eq!(with[..MODIFIER_FLOATS], plain[..]);
    assert_eq!(with[MODIFIER_FLOATS..], vignette.spline()[..]);
}

/// `prepare`'s table holds `Rim::of`'s decisions for the modifier it renders: its two rows
/// after the modifier's, and its thresholds after the manual vignette's spline, the
/// vignette on or off. On the M.Zuiko 14-42mm at 14 mm in distort mode, whose inverses
/// change their decisions on a 6000 × 4000 frame, at image scales 1 and 0.5.
#[test]
fn prepare_s_table_holds_the_rim_s_rows_and_thresholds() {
    let floats = |bytes: &[u8]| -> Vec<f32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    };
    let distort = lensfun_params(&NEWTON_LENSES[1], &[("inverse", Value::Choice(DISTORT))]);
    for scale in [1.0, 0.5] {
        let image = ImageContext {
            scale,
            ..ImageContext::full(6000, 4000)
        };
        let size = pipe_size(scale, [6000, 4000]);
        let input = ImageDesc {
            extent: [6000, 4000],
            scaled_extent: size.map(|side| side as u32),
            ..ImageDesc::rgba(size[0] as u32, size[1] as u32)
        };
        for params in [distort.clone(), vignetted(&distort, MANUAL_VIGNETTE)] {
            let prepared = prepare_with(Ok(database()), &params, &image, &input).unwrap();
            let main = prepared.passes.last().unwrap();
            assert_eq!(main.entry_point, "lensfun_main");
            let table = floats(&main.tables[0]);
            let (modifier, _) = commit(database(), &params, &image)
                .modifier(size, false)
                .unwrap();
            let rim = Rim::of(&modifier);
            assert!(rim.edges.iter().all(Option::is_some), "at {scale}");
            let thresholds: Vec<f32> = rim.thresholds().collect();
            assert!(!thresholds.is_empty(), "at {scale}");
            let [counts, tops] = rim.rows();
            assert_eq!(table[44..48], counts, "at {scale}");
            assert_eq!(table[48..52], tops, "at {scale}");
            let from = MODIFIER_FLOATS + crate::VIGNETTE_ENTRIES;
            assert_eq!(table[from..], thresholds[..], "at {scale}");
            assert_eq!(counts.iter().sum::<f32>(), thresholds.len() as f32);
        }
    }
}

/// Where `ImageContext::defer_setup` is set (decision 179), `prepare` searches nothing: with
/// no search of its inverses kept, its table holds `Rim::default()`'s decisions, and it
/// defers one work for each inverse, the search's key; `run_setup` of each runs its search
/// once, and the next `prepare` holds `Rim::of`'s decisions and defers nothing, as one
/// without `defer_setup` does. On the M.Zuiko 14-42mm in distort mode at 15 mm, a focal
/// length no other test reads, so that no other test has searched its inverses: poly3's
/// distortion and TCA.
#[test]
fn a_deferred_prepare_searches_nothing_and_run_setup_keeps_the_search() {
    use super::super::rim::{self, Search};
    let lens = LensfunLens {
        focal: 15.0,
        ..NEWTON_LENSES[1]
    };
    let distort = lensfun_params(&lens, &[("inverse", Value::Choice(DISTORT))]);
    let image = ImageContext {
        defer_setup: true,
        ..ImageContext::full(6000, 4000)
    };
    let input = ImageDesc {
        extent: [6000, 4000],
        scaled_extent: [6000, 4000],
        ..ImageDesc::rgba(6000, 4000)
    };
    let committed = commit(database(), &distort, &image);
    let (modifier, _) = committed.modifier([6000.0, 4000.0], false).unwrap();
    let searches: Vec<Search> = Rim::searches(&modifier).into_iter().flatten().collect();
    assert_eq!(searches.len(), 3);
    let runs = || -> Vec<usize> {
        let searched = |search: &Search| rim::searched(search.inverse, search.top);
        searches.iter().map(searched).collect()
    };
    assert_eq!(runs(), [0, 0, 0], "searched before");
    // The table with each decision, as `prepare` writes it.
    let table = |rim: &Rim| {
        let mut table = Table::of(&modifier).unwrap();
        table.checks[0] = if committed.nan_checks() { 1.0 } else { 0.0 };
        table.bytes(None, rim)
    };
    let main = |prepared: &Prepared| prepared.passes.last().unwrap().tables[0].clone();
    let deferred = prepare_with(Ok(database()), &distort, &image, &input).unwrap();
    assert_eq!(runs(), [0, 0, 0]);
    let works: Vec<SetupWork> = (searches.iter())
        .map(|search| SetupWork { key: search.key() })
        .collect();
    assert_eq!(deferred.deferred, works);
    assert_eq!(main(&deferred), table(&Rim::default()));
    for work in &deferred.deferred {
        run_setup(work);
    }
    assert_eq!(runs(), [1, 1, 1]);
    let exact = prepare_with(Ok(database()), &distort, &image, &input).unwrap();
    assert!(exact.deferred.is_empty());
    let rim = Rim::of(&modifier);
    assert!(rim.thresholds().next().is_some());
    assert_eq!(main(&exact), table(&rim));
    assert_eq!(runs(), [1, 1, 1], "kept");
    // Without `defer_setup`, as an export plans it: the same, nothing deferred.
    let waited = ImageContext {
        defer_setup: false,
        ..image
    };
    let waited = prepare_with(Ok(database()), &distort, &waited, &input).unwrap();
    assert_eq!((waited.passes, waited.deferred), (exact.passes, Vec::new()));
}

/// A setup work's key names its search ([`Search::key`]), each kind of inverse read back
/// as it was, and bytes no search gives name none.
#[test]
fn a_search_s_key_names_it() {
    use super::super::rim::{Inverse, Search};
    let inverses = [
        Inverse::Poly3 { inv_k1: -12.5 },
        Inverse::Poly5 {
            k1: 0.01,
            k2: -0.002,
        },
        Inverse::PtLens {
            a: 0.01,
            b: -0.03,
            c: 0.02,
        },
        Inverse::Tca {
            v: 1.0001,
            c: 0.0,
            b: -0.0002,
        },
    ];
    for inverse in inverses {
        let search = Search {
            inverse,
            top: 1.375,
        };
        assert_eq!(Search::of_key(&search.key()), Some(search));
    }
    let key = Search {
        inverse: inverses[0],
        top: 1.0,
    }
    .key();
    assert_eq!(Search::of_key(&key[..key.len() - 1]), None);
    assert_eq!(Search::of_key(&[9, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    assert_eq!(Search::of_key(&[]), None);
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
    let distort = Value::Choice(DISTORT);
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
        // In distort mode darktable multiplies the warp's output by vignetting's factor,
        // so `lensfun_vignette` runs before the warp only for the manual vignette.
        (
            "every correction in distort mode",
            lensfun_params(lens("Lumix"), &[("inverse", distort.clone())]),
            vec![warp],
        ),
        (
            "vignetting alone in distort mode",
            lensfun_params(
                lens("Lumix"),
                &[
                    ("inverse", distort.clone()),
                    ("modify_flags", flags(VIGNETTING)),
                ],
            ),
            vec![vignette_alone],
        ),
        (
            "every correction and the manual vignette in distort mode",
            vignetted(
                &lensfun_params(lens("Lumix"), &[("inverse", distort.clone())]),
                MANUAL_VIGNETTE,
            ),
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
    let table = Table::of(&modifier).unwrap().bytes(None, &Rim::default());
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
    for (name, params) in [
        ("a warp with Lanczos", lensfun_params(lens("Lumix"), &[])),
        (
            "a warp with Lanczos in distort mode",
            lensfun_params(lens("Lumix"), &[("inverse", Value::Choice(DISTORT))]),
        ),
    ] {
        let Err(PrepareError::NotPorted(error)) =
            prepare_with(Ok(database()), &params, &lanczos, &input)
        else {
            panic!("{name} is not refused as not ported");
        };
        assert_eq!(error.operation, "lens", "{name}");
        assert_eq!(
            error.what, "warp interpolators other than bicubic",
            "{name}"
        );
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

/// Each cause lensfun's database has to be unavailable, the file the cause names.
fn unavailable_causes() -> [Unavailable; 4] {
    let folder = PathBuf::from("/Applications/Apertrust.app/Contents/Resources/lensfun");
    [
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
    ]
}

/// Without lensfun's database the render is the bypass of a lens it does not find, the
/// manual vignette's gain still applied where it is on, and its one note says why in the
/// cause's words, naming the file, never a refusal (decision 171). On a lens that the
/// database corrects and a raw whose camera compensated its shading, so neither the
/// corrections nor the shading warning come with it.
#[test]
fn an_unavailable_database_renders_the_bypass_with_its_note() {
    let input = ImageDesc::rgba(600, 400);
    let image = shading_compensated(true);
    let lumix = lens("Lumix");
    for vignette in [None, Some(MANUAL_VIGNETTE)] {
        let with = |params: ParamValues| match vignette {
            Some(vignette) => vignetted(&params, vignette),
            None => params,
        };
        let params = with(lensfun_params(lumix, &[]));
        let not_found = with(named(lumix, None, Some("no such lens at all")));
        let bypass = Prepared {
            notes: Vec::new(),
            ..prepare_with(Ok(database()), &not_found, &image, &input).unwrap()
        };
        for cause in unavailable_causes() {
            let what = format!("{cause}, {vignette:?}");
            let prepared = prepare_with(Err(&cause), &params, &image, &input)
                .unwrap_or_else(|error| panic!("{what}: refused: {error}"));
            assert_eq!(
                prepared.notes,
                [Note {
                    id: "database_unavailable",
                    kind: NoteKind::Unavailable,
                    text: format!("the Lensfun method: {cause}"),
                }],
                "{what}"
            );
            if let Some(file) = cause.file() {
                assert!(prepared.notes[0].text.contains(file), "{what}");
            }
            let passes = Prepared {
                notes: Vec::new(),
                ..prepared
            };
            assert_eq!(passes, bypass, "{what}");
            assert_eq!(
                passes.passes.len(),
                usize::from(vignette.is_some()),
                "{what}"
            );
            assert_eq!(
                corrections_done_with(Err(&cause), &params, &image),
                0,
                "{what}"
            );
        }
        // With the database, the same lens corrects, so the bypass is the note's doing.
        assert_ne!(
            Prepared {
                notes: Vec::new(),
                ..prepare_with(Ok(database()), &params, &image, &input).unwrap()
            },
            bypass,
            "{vignette:?}"
        );
        assert_eq!(corrections_done_with(Ok(database()), &params, &image), ALL);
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

/// In both modes: darktable's readout passes `d->inverse` to `_get_modifier`, so distort
/// mode's are what `Initialize(reverse)` adds.
#[test]
fn the_corrections_done_are_what_initialize_adds() {
    let image = ImageContext::full(600, 400);
    for mode in [CORRECT, DISTORT] {
        for (name, done) in [
            ("Lumix", ALL),
            ("G12", modify_flags_of(DISTORTION | TCA)),
            ("70-200mm", modify_flags_of(DISTORTION | VIGNETTING)),
            ("50mm", modify_flags_of(DISTORTION)),
        ] {
            let params = lensfun_params(lens(name), &[("inverse", Value::Choice(mode))]);
            assert_eq!(
                commit(database(), &params, &image).corrections_done(&image),
                done,
                "{name} in mode {mode}"
            );
            assert_eq!(
                crate::corrections_done(&params, &image),
                Some(done),
                "{name} in mode {mode}"
            );
        }
    }
}

/// lensfun's reverse refuses what correct mode takes: poly3's inverse with `k1` = 0 and a
/// linear TCA's with a term of 0 (`AddCoordCallbackDistortion`, `AddSubpixelCallbackTCA`),
/// so distort mode's readout leaves that correction out.
#[test]
fn distort_mode_s_corrections_done_leave_out_what_reverse_refuses() {
    let image = ImageContext::full(600, 400);
    let committed = |name: &str, mode: u32, zero: fn(&mut LfLens)| {
        let params = lensfun_params(lens(name), &[("inverse", Value::Choice(mode))]);
        let mut committed = commit(database(), &params, &image);
        zero(committed.lens.as_mut().unwrap());
        committed.corrections_done(&image)
    };
    let poly3 = |lens: &mut LfLens| {
        assert!(!lens.calib_distortion.is_empty());
        for calibration in &mut lens.calib_distortion {
            assert_eq!(calibration.model, DistortionModel::Poly3);
            calibration.terms[0] = 0.0;
        }
    };
    let linear_tca = |lens: &mut LfLens| {
        assert!(!lens.calib_tca.is_empty());
        for calibration in &mut lens.calib_tca {
            assert_eq!(calibration.model, TcaModel::Linear);
            calibration.terms[0] = 0.0;
        }
    };
    for (name, zero, correct, distort) in [
        (
            "70-200mm",
            poly3 as fn(&mut LfLens),
            DISTORTION | VIGNETTING,
            VIGNETTING,
        ),
        ("Distagon", linear_tca, DISTORTION | TCA, DISTORTION),
    ] {
        assert_eq!(
            committed(name, CORRECT, zero),
            modify_flags_of(correct),
            "{name}"
        );
        assert_eq!(
            committed(name, DISTORT, zero),
            modify_flags_of(distort),
            "{name}"
        );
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

/// A colour photo of 600 × 400 whose camera applied its own shading compensation, or not.
fn shading_compensated(on: bool) -> ImageContext {
    let mut image = crate::testing::photo([600, 400], None, false);
    image.camera.as_mut().unwrap().shading_compensation = on;
    image
}

/// darktable 5.8.0's `_shading_overcorrected`: on only where every condition holds, each
/// alone false turning it off, and lensfun's database read only where the rest holds, as
/// darktable asks them in order. Without the database it is off, whether or not the rest
/// holds, as darktable's empty database finds no lens (decision 171).
#[test]
fn the_shading_warning_needs_every_condition() {
    let compensated = shading_compensated(true);
    let lumix = |extra: &[(&str, Value)]| lensfun_params(lens("Lumix"), extra);
    let asked = |bits| ("modify_flags", Value::Choice(modify_flags_of(bits)));
    let method = |method| ("method", Value::Choice(method));
    let unknown = ("lens", Value::Text("no such lens at all".to_owned()));
    for (name, params, image, reads, warned) in [
        ("every condition", lumix(&[]), &compensated, true, true),
        (
            "vignetting alone asked",
            lumix(&[asked(VIGNETTING)]),
            &compensated,
            true,
            true,
        ),
        (
            "the manual vignette on too",
            vignetted(&lumix(&[]), MANUAL_VIGNETTE),
            &compensated,
            true,
            true,
        ),
        (
            "distort mode",
            lumix(&[("inverse", Value::Choice(DISTORT))]),
            &compensated,
            false,
            false,
        ),
        (
            "the embedded method",
            lumix(&[method(crate::EMBEDDED_METADATA)]),
            &compensated,
            false,
            false,
        ),
        (
            "only manual vignette",
            lumix(&[method(crate::ONLY_VIGNETTE)]),
            &compensated,
            false,
            false,
        ),
        (
            "vignetting not asked",
            lumix(&[asked(DISTORTION | TCA)]),
            &compensated,
            false,
            false,
        ),
        (
            "no correction asked",
            lumix(&[asked(0)]),
            &compensated,
            false,
            false,
        ),
        (
            "no vignetting calibration at these settings",
            lensfun_params(lens("G12"), &[]),
            &compensated,
            true,
            false,
        ),
        (
            "no lens found",
            lumix(&[unknown]),
            &compensated,
            true,
            false,
        ),
        (
            "shading compensation off",
            lumix(&[]),
            &shading_compensated(false),
            false,
            false,
        ),
        (
            "no camera metadata",
            lumix(&[]),
            &ImageContext::full(600, 400),
            false,
            false,
        ),
    ] {
        let read = || {
            assert!(reads, "{name} reads lensfun's database");
            Ok(database())
        };
        assert_eq!(
            shading_overcorrected_with(read, &params, image),
            warned,
            "{name}"
        );
        assert_eq!(
            crate::shading_overcorrected(&params, image),
            warned,
            "{name}"
        );
        for cause in unavailable_causes() {
            assert!(
                !shading_overcorrected_with(|| Err(&cause), &params, image),
                "{name} without lensfun's database: {cause}"
            );
        }
    }
}

/// `lens`'s parameters with the camera's name `camera` and the lens's `lens`, each kept
/// where `None`.
fn named(lens: &LensfunLens, camera: Option<&str>, name: Option<&str>) -> ParamValues {
    let mut params = lensfun_params(lens, &[]);
    for (param, value) in [("camera", camera), ("lens", name)] {
        if let Some(value) = value {
            params.set(param, Value::Text(value.to_owned()));
        }
    }
    SCHEMA.resolve(&params).unwrap()
}

/// The ids of the notes `prepare` gives for `params` on `image`.
fn noted(params: &ParamValues, image: &ImageContext) -> Vec<&'static str> {
    let input = ImageDesc::rgba(image.width, image.height);
    let prepared = prepare_with(Ok(database()), params, image, &input).unwrap();
    prepared.notes.iter().map(|note| note.id).collect()
}

/// Each state of the tests' lenses gives its one note, the first that holds, and the
/// render copies exactly where one says it is not applied; found, none.
#[test]
fn each_state_of_the_lenses_gives_its_one_note() {
    let image = ImageContext::full(600, 400);
    let (none, unknown_camera, unknown_lens) = (
        Some(""),
        Some("No such camera"),
        Some("no such lens at all"),
    );
    for lens in &LENSFUN_LENSES {
        for (state, camera, name, expected) in [
            ("found", None, None, None),
            ("no camera named", none, None, Some("camera_not_detected")),
            ("nor a lens", none, none, Some("camera_not_detected")),
            (
                "no camera found",
                unknown_camera,
                None,
                Some("camera_not_found"),
            ),
            (
                "nor a lens named",
                unknown_camera,
                none,
                Some("camera_not_found"),
            ),
            ("no lens named", None, none, Some("lens_not_detected")),
            ("no lens found", None, unknown_lens, Some("lens_not_found")),
        ] {
            let params = named(lens, camera, name);
            let what = format!("{}, {state}", lens.name);
            assert_eq!(noted(&params, &image), Vec::from_iter(expected), "{what}");
            let committed = commit(database(), &params, &image);
            let note = notes::not_applied(&params, &committed);
            assert_eq!(note.is_some(), committed.copies(), "{what}");
            assert!(
                note.is_none_or(|note| note.kind == NoteKind::NotApplied),
                "{what}"
            );
        }
    }
}

/// Each note's kind and words, the names searched for in them.
#[test]
fn each_note_says_what_is_missing() {
    let image = ImageContext::full(600, 400);
    let lumix = lens("Lumix");
    let note = |params: &ParamValues, image: &ImageContext| {
        let input = ImageDesc::rgba(600, 400);
        let prepared = prepare_with(Ok(database()), params, image, &input).unwrap();
        let [note] = prepared.notes.try_into().unwrap();
        (note.id, note.kind, note.text)
    };
    let not_applied = |id, text: &str| (id, NoteKind::NotApplied, text.to_owned());
    assert_eq!(
        note(&named(lumix, Some(""), None), &image),
        not_applied(
            "camera_not_detected",
            "the Lensfun method: the photo's metadata names no camera"
        )
    );
    assert_eq!(
        note(&named(lumix, Some("No such camera"), None), &image),
        not_applied(
            "camera_not_found",
            "the Lensfun method: lensfun's database has no camera No such camera"
        )
    );
    assert_eq!(
        note(&named(lumix, None, Some("")), &image),
        not_applied(
            "lens_not_detected",
            "the Lensfun method: the photo's metadata names no lens"
        )
    );
    assert_eq!(
        note(&named(lumix, None, Some("no such lens at all")), &image),
        not_applied(
            "lens_not_found",
            "the Lensfun method: lensfun's database has no lens no such lens at all for the \
             camera DMC-G1"
        )
    );
    assert_eq!(
        note(&lensfun_params(lumix, &[]), &shading_compensated(true)),
        (
            "shading_overcorrected",
            NoteKind::Warning,
            "the Lensfun method: vignetting may be overcorrected: the camera's shading \
             compensation already corrected it in the raw data"
                .to_owned()
        )
    );
    // A lens with no maker copies too, which no lens of the database is.
    let params = lensfun_params(lumix, &[]);
    let mut makerless = commit(database(), &params, &image);
    makerless.lens.as_mut().unwrap().maker = None;
    let note = notes::not_applied(&params, &makerless).unwrap();
    assert_eq!(
        (note.id, note.text.as_str()),
        (
            "lens_not_found",
            "the Lensfun method: lensfun's database names no maker for the lens Lumix G Vario \
             14-45mm f/3.5-5.6 Asph. Mega"
        )
    );
    // The manifest lists every id `prepare` gives, the database's among them.
    assert_eq!(
        MANIFEST.notes,
        [
            "database_unavailable",
            "camera_not_detected",
            "camera_not_found",
            "lens_not_detected",
            "lens_not_found",
            "shading_overcorrected",
        ]
    );
}

/// The shading warning comes after the note that the method is not applied, where both
/// hold: with no camera the lens is searched on every mount, and the corrections done
/// are its, copying or not, as darktable computes them. It holds where
/// [`shading_overcorrected_with`] does, and only there.
#[test]
fn the_shading_warning_follows_its_conditions() {
    let compensated = shading_compensated(true);
    let lumix = lens("Lumix");
    for (state, params, expected) in [
        (
            "found",
            named(lumix, None, None),
            &["shading_overcorrected"][..],
        ),
        (
            "no camera named",
            named(lumix, Some(""), None),
            &["camera_not_detected", "shading_overcorrected"],
        ),
        (
            "no lens found",
            named(lumix, None, Some("no such lens at all")),
            &["lens_not_found"],
        ),
        (
            "no vignetting calibration",
            named(lens("G12"), None, None),
            &[],
        ),
        (
            "distort mode",
            lensfun_params(lumix, &[("inverse", Value::Choice(DISTORT))]),
            &[],
        ),
    ] {
        assert_eq!(noted(&params, &compensated), expected, "{state}");
        let warned = expected.contains(&"shading_overcorrected");
        let read = || Ok(database());
        assert_eq!(
            shading_overcorrected_with(read, &params, &compensated),
            warned,
            "{state}"
        );
        // Off where the camera did not compensate.
        assert!(
            !noted(&params, &shading_compensated(false)).contains(&"shading_overcorrected"),
            "{state}"
        );
    }
}

/// A note changes no pass: where it says the method is not applied the render is
/// `Committed::copies`' bypass, nothing or the manual vignette's gain from the empty
/// table, whichever note it is; with the shading warning the render is the one the same
/// photo gives with the camera's shading compensation off, which warns of nothing.
#[test]
fn the_passes_are_those_without_notes() {
    let input = ImageDesc::rgba(600, 400);
    let image = ImageContext::full(600, 400);
    let prepare = |params: &ParamValues, image: &ImageContext| {
        prepare_with(Ok(database()), params, image, &input).unwrap()
    };
    let without_notes = |prepared: Prepared| Prepared {
        notes: Vec::new(),
        ..prepared
    };
    let lumix = lens("Lumix");
    for vignette in [None, Some(MANUAL_VIGNETTE)] {
        let mut bypasses = Vec::new();
        for (camera, name) in [
            (Some(""), None),
            (Some("No such camera"), None),
            (None, Some("")),
            (None, Some("no such lens at all")),
        ] {
            let mut params = named(lumix, camera, name);
            if let Some(vignette) = vignette {
                params = vignetted(&params, vignette);
            }
            let prepared = prepare(&params, &image);
            assert!(!prepared.notes.is_empty(), "{camera:?}, {name:?}");
            bypasses.push(without_notes(prepared));
        }
        let bypass = &bypasses[0];
        assert!(bypasses.iter().all(|each| each == bypass), "{vignette:?}");
        assert_eq!(bypass.output, input);
        assert!(bypass.scratch.is_empty());
        match vignette {
            None => assert!(bypass.passes.is_empty()),
            Some(vignette) => {
                let [pass] = bypass.passes.as_slice() else {
                    panic!("{:?}", passes(bypass));
                };
                assert_eq!(
                    passes(bypass),
                    [(
                        "lensfun_vignette",
                        Resource::Input,
                        Resource::Output,
                        Some([600, 400])
                    )]
                );
                let gain = manual_vignette(&vignetted(&lensfun_params(lumix, &[]), vignette));
                assert_eq!(
                    pass.tables,
                    [Table::default().bytes(gain.as_ref(), &Rim::default())]
                );
            }
        }
    }
    for params in [
        lensfun_params(lumix, &[]),
        vignetted(&lensfun_params(lumix, &[]), MANUAL_VIGNETTE),
        named(lumix, Some(""), None),
        vignetted(&named(lumix, Some(""), None), MANUAL_VIGNETTE),
    ] {
        let warned = prepare(&params, &shading_compensated(true));
        assert!(
            (warned.notes.iter()).any(|note| note.id == "shading_overcorrected"),
            "{params:?}"
        );
        let plain = prepare(&params, &shading_compensated(false));
        assert!(
            (plain.notes.iter()).all(|note| note.id != "shading_overcorrected"),
            "{params:?}"
        );
        assert_eq!(without_notes(warned), without_notes(plain), "{params:?}");
    }
}
