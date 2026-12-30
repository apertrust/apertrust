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

//! What the crate's tests share: Fujifilm's, Sony's, DNGs', Olympus's and Panasonic's
//! profiles as `apertrust-raw` reads them from the corpus
//! (`crates/raw/tests/corpus/lens-exiv2.txt`), an X-Trans I to III layout and a DNG with a
//! FixVignetteRadial, which no corpus raw holds, the photos they belong to, and parameters
//! over the schema's defaults, the manual vignette's among them; and the cameras and
//! lenses of lensfun's database the Lensfun method's tests render ([`LENSFUN_LENSES`]),
//! and a database of synthetic lenses of the projections it holds none of
//! ([`synthetic_lensfun`]).

use apertrust_plugin::{
    Camera, DngCorrection, FujifilmCorrection, ImageContext, LensCorrection, OlympusCorrection,
    PanasonicCorrection, ParamValues, Pattern, SonyCorrection, Value,
};

use crate::{EMBEDDED_METADATA, LENSFUN, SCHEMA};

/// `xtransIV.raf`'s developed size, darktable's tests 0145 and 0146.
pub const X_T3_SIZE: [u32; 2] = [6240, 4160];

/// An X-Trans IV or V profile from its tags' values: the knots in 1420ths, distortion and
/// chromatic aberration in 65536ths, vignetting in 2048ths, as Exiv2 reads them.
fn x_trans_iv(
    distortion: [i32; 9],
    ca_r: [i32; 9],
    ca_b: [i32; 9],
    vignetting: [i32; 9],
) -> FujifilmCorrection {
    let knots = [502, 710, 870, 1004, 1123, 1230, 1328, 1420, 1506];
    let mut fuji = FujifilmCorrection {
        nc: 9,
        cropf: 1.0,
        ..FujifilmCorrection::default()
    };
    for i in 0..9 {
        fuji.knots[i] = knots[i] as f32 / 1420.0;
        fuji.distortion[i] = distortion[i] as f32 / 65536.0;
        fuji.ca_r[i] = ca_r[i] as f32 / 65536.0;
        fuji.ca_b[i] = ca_b[i] as f32 / 65536.0;
        fuji.vignetting[i] = vignetting[i] as f32 / 2048.0;
    }
    fuji
}

/// The X-T3 with a Sigma 18-50mm F2.8 DC DN, `xtransIV.raf`: barrel distortion, its
/// vignetting down to 40% past the corner.
pub fn x_t3() -> FujifilmCorrection {
    x_trans_iv(
        [
            -90947, -181789, -267578, -345684, -414736, -469789, -506315, -518421, -530526,
        ],
        [2, 2, 2, 2, 2, 0, 0, -6, -6],
        [4, 4, 6, 8, 8, 12, 18, 24, 24],
        [
            200014, 195174, 189615, 183157, 176751, 167906, 151037, 106023, 81680,
        ],
    )
}

/// The X-H2S's: pincushion distortion, its last two knots equal.
pub fn x_h2s() -> FujifilmCorrection {
    x_trans_iv(
        [
            42210, 72315, 99789, 127263, 154842, 182947, 211789, 241894, 241894,
        ],
        [48, 42, 38, 32, 26, 22, 16, 10, 10],
        [-30, -24, -16, -10, -4, 2, 10, 14, 14],
        [
            198406, 193642, 184771, 175127, 167103, 159055, 151802, 144581, 144581,
        ],
    )
}

/// The X-T5's: the strongest barrel distortion of the corpus.
pub fn x_t5() -> FujifilmCorrection {
    x_trans_iv(
        [
            -50631, -109473, -169052, -229157, -293789, -363578, -439684, -524842, -610000,
        ],
        [52, 46, 42, 40, 38, 40, 44, 54, 54],
        [20, 36, 46, 56, 60, 58, 46, 38, 38],
        [
            194360, 185588, 178329, 172676, 167103, 163075, 158275, 153412, 153412,
        ],
    )
}

/// The X100VI's: a fixed lens with no distortion, only chromatic aberration and
/// vignetting.
pub fn x100vi() -> FujifilmCorrection {
    x_trans_iv(
        [0; 9],
        [47, 41, 37, 31, 26, 22, 18, 12, -27],
        [-27, -24, -14, -6, 2, 10, 16, 24, 0],
        [
            195995, 188001, 179167, 170292, 160639, 152631, 143788, 137338, 137338,
        ],
    )
}

/// An X-Trans I to III layout as darktable reads it, which no corpus raw has: 11 knots
/// from 0 to 1.1, the first carrying no chromatic aberration, in a 1.25× crop mode.
pub fn x_trans_i() -> FujifilmCorrection {
    let mut fuji = FujifilmCorrection {
        nc: 11,
        cropf: 1.25,
        ..FujifilmCorrection::default()
    };
    for i in 0..11 {
        let t = i as f32 / 10.0;
        fuji.knots[i] = 0.88 * t;
        fuji.distortion[i] = -2.5 * t * t;
        if i > 0 {
            fuji.ca_r[i] = 1e-4 * t;
            fuji.ca_b[i] = -2e-4 * t;
        }
        fuji.vignetting[i] = 100.0 - 35.0 * t * t;
    }
    fuji
}

/// Every Fujifilm profile the tests sweep, with a name for their messages.
pub fn profiles() -> [(&'static str, FujifilmCorrection); 5] {
    [
        ("X-T3", x_t3()),
        ("X-H2S", x_h2s()),
        ("X-T5", x_t5()),
        ("X100VI", x100vi()),
        ("X-Trans I to III", x_trans_i()),
    ]
}

/// A Sony profile from its tags' values after their counts, `nc` of each.
fn sony(distortion: &[i16], ca_r: &[i16], ca_b: &[i16], vignetting: &[i16]) -> SonyCorrection {
    let mut sony = SonyCorrection {
        nc: distortion.len() as u32,
        ..SonyCorrection::default()
    };
    let nc = distortion.len();
    sony.distortion[..nc].copy_from_slice(distortion);
    sony.ca_r[..nc].copy_from_slice(ca_r);
    sony.ca_b[..nc].copy_from_slice(ca_b);
    sony.vignetting[..nc].copy_from_slice(vignetting);
    sony
}

/// The ILCE-7RM5 with an FE 50mm F1.2 GM, the corpus's lossless large ARW: 16 knots, the
/// strongest vignetting of the corpus, its brightness 0.49 at the last knot.
pub fn ilce_7rm5() -> SonyCorrection {
    sony(
        &[
            3, 0, -5, -12, -22, -32, -46, -58, -70, -77, -79, -70, -48, -4, 61, 168,
        ],
        &[
            0, 0, 0, 128, 128, 128, 128, 256, 256, 256, 256, 256, 256, 256, 256, 256,
        ],
        &[
            -256, -128, -128, 0, 0, 0, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128,
        ],
        &[
            0, 576, 1280, 2048, 2912, 3808, 4768, 5792, 6816, 7840, 8832, 9824, 10752, 11648,
            12480, 13312,
        ],
    )
}

/// The ILCE-6400 with an E PZ 18-105mm F4 G OSS: 11 knots, pincushion distortion of 13%
/// at the last knot.
pub fn ilce_6400() -> SonyCorrection {
    sony(
        &[29, 29, 58, 144, 259, 417, 633, 891, 1222, 1639, 2156],
        &[
            -1280, -1408, -1536, -1536, -1664, -1536, -1536, -1536, -1664, -1664, -1664,
        ],
        &[
            0, -128, -256, -384, -512, -640, -640, -768, -896, -1024, -1152,
        ],
        &[0, 320, 768, 1376, 2080, 2816, 3744, 4992, 6528, 8384, 10592],
    )
}

/// The ILCE-1 with an FE 135mm F1.8 GM: 16 knots, little distortion.
pub fn ilce_1() -> SonyCorrection {
    sony(
        &[1, 1, 3, 5, 10, 15, 22, 31, 40, 49, 61, 73, 85, 98, 111, 124],
        &[
            0, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -256, -256, -256, -256,
            -384,
        ],
        &[
            -512, -512, -512, -512, -512, -512, -512, -512, -512, -384, -384, -384, -256, -256,
            -256, -128,
        ],
        &[
            0, 8, 48, 112, 200, 320, 456, 616, 792, 992, 1208, 1448, 1696, 1960, 2240, 2512,
        ],
    )
}

/// Every Sony profile the tests sweep, with a name for their messages.
pub fn sony_profiles() -> [(&'static str, SonyCorrection); 3] {
    [
        ("ILCE-7RM5", ilce_7rm5()),
        ("ILCE-6400", ilce_6400()),
        ("ILCE-1", ilce_1()),
    ]
}

/// A DNG's WarpRectilinear of `planes`, kr0 to kr3 each, kt0 and kt1 0 and the centre the
/// image's, as `apertrust-raw` stores its doubles, in floats.
fn warp(planes: &[[f64; 4]]) -> DngCorrection {
    let mut dng = DngCorrection {
        planes: planes.len() as u32,
        centre_warp: [0.5, 0.5],
        has_warp: true,
        ..DngCorrection::default()
    };
    for (p, k) in planes.iter().enumerate() {
        for (to, &from) in dng.cwarp[p].iter_mut().zip(k) {
            *to = from as f32;
        }
    }
    dng
}

/// The Leica Q2's DNG: three planes, red, green and blue, barrel distortion of 9% at the
/// corner and each plane's own scale, its chromatic aberration; no FixVignetteRadial.
pub fn leica_q2() -> DngCorrection {
    warp(&[
        [
            0.9996216308165431,
            -0.04787844936561948,
            -0.09821650922200259,
            0.05547169955651253,
        ],
        [
            0.999251106,
            -0.047206985980232964,
            -0.0985599100713025,
            0.055324309073773385,
        ],
        [
            0.9991769974193434,
            -0.04597953970427109,
            -0.09942464206440757,
            0.055257758618096245,
        ],
    ])
}

/// The Pixel 4a's DNG: one plane, the identity.
pub fn pixel_4a() -> DngCorrection {
    warp(&[[1.0, 0.0, 0.0, 0.0]])
}

/// A DNG no corpus raw is: one plane of pincushion distortion, 2% at the corner, and a
/// FixVignetteRadial brightening the corner 1.33 times.
pub fn dng_vignette() -> DngCorrection {
    DngCorrection {
        cvig: [0.4, -0.1, 0.05, -0.02, 0.003],
        centre_vig: [0.5, 0.5],
        has_vignette: true,
        ..warp(&[[1.0, 0.03, -0.015, 0.005]])
    }
}

/// Every DNG profile the tests sweep that corrects something, with a name for their
/// messages; the Pixel 4a's identity has tests of its own.
pub fn dng_profiles() -> [(&'static str, DngCorrection); 2] {
    [
        ("Leica Q2", leica_q2()),
        ("a DNG's vignette", dng_vignette()),
    ]
}

/// The OM-1 Mark II with an M.12-40mm F2.8, the corpus's ORF: barrel distortion
/// to the corner, its radius 1, and chromatic aberration, red's 2.4e-4 at the centre.
pub fn om_1_mark_ii() -> OlympusCorrection {
    OlympusCorrection {
        has_dist: true,
        dist: [-0.02000282, 0.011160127, -0.0031677452, 1.0],
        has_ca: true,
        ca: [
            0.00023722649,
            1.9729137e-5,
            6.520748e-5,
            3.298126e-6,
            -0.00011630853,
            -0.0001507004,
        ],
    }
}

/// The E-M1 Mark III's 80 MP high resolution shot with an M.12-40mm F2.8: pincushion
/// distortion with the corner's radius 0.98977, and chromatic aberration.
pub fn e_m1_mark_iii() -> OlympusCorrection {
    OlympusCorrection {
        has_dist: true,
        dist: [0.0070190723, 0.006152451, -0.0027516, 0.9897748],
        has_ca: true,
        ca: [
            -0.00017784665,
            1.2479508e-5,
            9.1975075e-5,
            0.00036968506,
            -0.00019826888,
            -0.00017192023,
        ],
    }
}

/// Every Olympus profile the tests sweep, with a name for their messages.
pub fn olympus_profiles() -> [(&'static str, OlympusCorrection); 2] {
    [
        ("OM-1 Mark II", om_1_mark_ii()),
        ("E-M1 Mark III", e_m1_mark_iii()),
    ]
}

/// Panasonic's terms from DistortionInfo's sixteen values `v[8]`, `v[4]`, `v[11]` and
/// `v[5]`, as darktable computes them.
fn panasonic([a, b, c, scale]: [i16; 4]) -> PanasonicCorrection {
    PanasonicCorrection {
        a: f32::from(a) / 32768.0,
        b: f32::from(b) / 32768.0,
        c: f32::from(c) / 32768.0,
        scale: 1.0 / (1.0 + f32::from(scale) / 32768.0),
    }
}

/// The DC-GH6, the corpus's RW2: barrel distortion, the corner's output radius 1.0153 of
/// its input radius.
pub fn dc_gh6() -> PanasonicCorrection {
    panasonic([1012, -626, 114, -32])
}

/// The DC-S5M2's mechanical shutter shot: pincushion distortion, the corner's output
/// radius 0.9949 of its input radius.
pub fn dc_s5m2() -> PanasonicCorrection {
    panasonic([328, -372, -122, -167])
}

/// The DC-S5M2's 96 MP high resolution shot, its terms near the 24 MP shot's.
pub fn dc_s5m2_96mp() -> PanasonicCorrection {
    panasonic([330, -371, -122, -164])
}

/// Every Panasonic profile the tests sweep, with a name for their messages.
pub fn panasonic_profiles() -> [(&'static str, PanasonicCorrection); 3] {
    [
        ("DC-GH6", dc_gh6()),
        ("DC-S5M2", dc_s5m2()),
        ("DC-S5M2, 96 MP", dc_s5m2_96mp()),
    ]
}

/// Every profile of every type that corrects something, as the image context carries
/// them.
pub fn every_profile() -> Vec<(&'static str, LensCorrection)> {
    let fujifilm = profiles()
        .into_iter()
        .map(|(name, fuji)| (name, LensCorrection::Fujifilm(fuji)));
    let sony = sony_profiles()
        .into_iter()
        .map(|(name, sony)| (name, LensCorrection::Sony(sony)));
    let dng = dng_profiles()
        .into_iter()
        .map(|(name, dng)| (name, LensCorrection::Dng(dng)));
    let olympus = olympus_profiles()
        .into_iter()
        .map(|(name, olympus)| (name, LensCorrection::Olympus(olympus)));
    let panasonic = panasonic_profiles()
        .into_iter()
        .map(|(name, panasonic)| (name, LensCorrection::Panasonic(panasonic)));
    fujifilm
        .chain(sony)
        .chain(dng)
        .chain(olympus)
        .chain(panasonic)
        .collect()
}

/// A raw of `size` carrying `corrections`, with a colour filter array unless
/// `monochrome`.
pub fn photo(
    size: [u32; 2],
    corrections: Option<LensCorrection>,
    monochrome: bool,
) -> ImageContext {
    ImageContext {
        camera: Some(Camera {
            make: "Fujifilm".to_owned(),
            model: String::new(),
            alias: String::new(),
            width: size[0],
            height: size[1],
            cfa: (!monochrome).then(|| Pattern {
                width: 6,
                height: 6,
                values: vec![1; 36],
            }),
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 1.0,
            white_balance: None,
            xyz_to_camera: None,
            embedded_matrix: false,
            crop: [0, 0, size[0], size[1]],
            declared: [0, 0, size[0], size[1]],
            exposure_bias: 0.0,
            iso: 0.0,
            linear_response_limit: 1.0,
            user_crop: None,
            lens_correction: corrections,
            highlight_preservation: 0.0,
            baseline_exposure: 0.0,
            orientation: 0,
            focal_length: 0.0,
            crop_factor: 0.0,
            exif_lens: Default::default(),
            shading_compensation: false,
            white_balance_presets: [].into(),
        }),
        ..ImageContext::full(size[0], size[1])
    }
}

/// A colour raw of `size` with Fujifilm's `fuji`.
pub fn fujifilm_photo(size: [u32; 2], fuji: &FujifilmCorrection) -> ImageContext {
    corrected_photo(size, &LensCorrection::Fujifilm(fuji.clone()))
}

/// A colour raw of `size` with Sony's `sony`.
pub fn sony_photo(size: [u32; 2], sony: &SonyCorrection) -> ImageContext {
    corrected_photo(size, &LensCorrection::Sony(sony.clone()))
}

/// A colour raw of `size` with a DNG's `dng`.
pub fn dng_photo(size: [u32; 2], dng: &DngCorrection) -> ImageContext {
    corrected_photo(size, &LensCorrection::Dng(dng.clone()))
}

/// A colour raw of `size` with Olympus's `olympus`.
pub fn olympus_photo(size: [u32; 2], olympus: &OlympusCorrection) -> ImageContext {
    corrected_photo(size, &LensCorrection::Olympus(olympus.clone()))
}

/// A colour raw of `size` with Panasonic's `panasonic`.
pub fn panasonic_photo(size: [u32; 2], panasonic: &PanasonicCorrection) -> ImageContext {
    corrected_photo(size, &LensCorrection::Panasonic(panasonic.clone()))
}

/// A colour raw of `size` carrying `corrections`.
pub fn corrected_photo(size: [u32; 2], corrections: &LensCorrection) -> ImageContext {
    photo(size, Some(corrections.clone()), false)
}

/// The embedded-metadata method over the schema's defaults, then `extra`.
pub fn params(extra: &[(&str, Value)]) -> ParamValues {
    let mut values = SCHEMA.defaults();
    values.set("method", Value::Choice(EMBEDDED_METADATA));
    for (name, value) in extra {
        values.set(name, value.clone());
    }
    SCHEMA.resolve(&values).unwrap()
}

/// The fine-tunes `[distortion, vignetting, TCA red, TCA blue]` and image scale over
/// [`params`].
pub fn fine_tuned(fine: [f32; 4], scale_md: f32, flags: u32) -> ParamValues {
    params(&[
        ("cor_dist_ft", Value::Float(fine[0])),
        ("cor_vig_ft", Value::Float(fine[1])),
        ("cor_ca_r_ft", Value::Float(fine[2])),
        ("cor_ca_b_ft", Value::Float(fine[3])),
        ("scale_md", Value::Float(scale_md)),
        ("modify_flags", Value::Choice(flags)),
    ])
}

/// The manual vignette's strength, radius and steepness of the golden case
/// `lens-vignette`.
pub const MANUAL_VIGNETTE: [f32; 3] = [0.5, 0.3, 0.7];

/// `values` with the manual vignette's strength, radius and steepness `vignette`.
pub fn vignetted(values: &ParamValues, vignette: [f32; 3]) -> ParamValues {
    let mut values = values.clone();
    for (name, value) in ["v_strength", "v_radius", "v_steepness"]
        .into_iter()
        .zip(vignette)
    {
        values.set(name, Value::Float(value));
    }
    SCHEMA.resolve(&values).unwrap()
}

/// The only manual vignette method over the schema's defaults, with the manual vignette
/// `vignette`.
pub fn only_vignette(vignette: [f32; 3]) -> ParamValues {
    vignetted(
        &params(&[("method", Value::Choice(crate::ONLY_VIGNETTE))]),
        vignette,
    )
}

/// A camera and a lens of lensfun's database, by the names the Lensfun method searches
/// for, at the settings the tests render them at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensfunLens {
    /// What the tests call it.
    pub name: &'static str,
    pub camera: &'static str,
    pub lens: &'static str,
    pub focal: f32,
    pub aperture: f32,
    pub distance: f32,
    /// The index of [`TARGET_GEOMS`](crate::TARGET_GEOMS): the lens's own type, so no
    /// projection is added.
    pub target_geom: u32,
}

/// The cameras and lenses the Lensfun method's tests render, each map of correct mode
/// among them, and so each of distort mode's inverses: ptlens, poly3 and poly5 distortion, linear TCA and poly3 TCA without and
/// with its square roots, devignetting interpolated over the distance, crop factors equal
/// to the calibration's, above it and far above it, and a fisheye at its own projection.
/// `lensfun::setup`'s tests hold which maps each gives.
pub const LENSFUN_LENSES: [LensfunLens; 9] = [
    LensfunLens {
        name: "the 40D's EF 100mm, the L Macro IS at 1.605",
        camera: "Canon EOS 40D",
        lens: "Canon EF 100mm f/2.8 Macro USM",
        focal: 100.0,
        aperture: 8.0,
        distance: 3.32,
        target_geom: 1,
    },
    LensfunLens {
        name: "the EF 100mm Macro USM between distances",
        camera: "Canon EOS 5D Mark II",
        lens: "Canon EF 100mm f/2.8 Macro USM",
        focal: 100.0,
        aperture: 4.0,
        distance: 1.0,
        target_geom: 1,
    },
    LensfunLens {
        name: "the EF 70-200mm between focal lengths",
        camera: "Canon EOS 5D Mark II",
        lens: "Canon EF 70-200mm f/2.8L IS USM",
        focal: 135.0,
        aperture: 5.6,
        distance: 1000.0,
        target_geom: 1,
    },
    LensfunLens {
        name: "the 40D's EF 50mm f/1.8 II, calibrated on full frame",
        camera: "Canon EOS 40D",
        lens: "Canon EF 50mm f/1.8 II",
        focal: 50.0,
        aperture: 8.0,
        distance: 1000.0,
        target_geom: 1,
    },
    LensfunLens {
        name: "the PowerShot G12",
        camera: "Canon PowerShot G12",
        lens: "Canon PowerShot G12 & compatibles (Standard)",
        focal: 7.0,
        aperture: 4.0,
        distance: 1000.0,
        target_geom: 1,
    },
    LensfunLens {
        name: "the Distagon 21mm",
        camera: "Canon EOS 5D Mark II",
        lens: "Carl Zeiss Distagon T* 2.8/21 ZF.2",
        focal: 21.0,
        aperture: 5.6,
        distance: 10.0,
        target_geom: 1,
    },
    LensfunLens {
        name: "the RX100 III",
        camera: "DSC-RX100M3",
        lens: "DSC-RX100 III & compatibles",
        focal: 8.8,
        aperture: 5.6,
        distance: 1000.0,
        target_geom: 1,
    },
    LensfunLens {
        name: "the Lumix 14-45mm",
        camera: "DMC-G1",
        // Searched without the name's last word, Panasonic's abbreviation for its
        // stabiliser, which the spelling check takes for a typo: lensfun's fuzzy search
        // finds the same lens.
        lens: "Lumix G Vario 14-45mm f/3.5-5.6 Asph. Mega",
        focal: 20.0,
        aperture: 5.6,
        distance: 1000.0,
        target_geom: 1,
    },
    LensfunLens {
        name: "the EF 8-15mm fisheye, equisolid",
        camera: "Canon EOS 5D Mark II",
        lens: "Canon EF 8-15mm f/4L Fisheye USM",
        focal: 15.0,
        aperture: 8.0,
        distance: 1000.0,
        target_geom: 7,
    },
];

/// Lenses whose distortion lensfun's Newton iteration cannot invert at the frame's
/// corners in distort mode, at a camera of the calibration's crop factor, so that it
/// leaves those points where they are: an equisolid circular fisheye's ptlens and a zoom's
/// poly3 at its widest, each barrel distortion turning back inside the frame, at their own
/// projections.
pub const NEWTON_LENSES: [LensfunLens; 2] = [
    LensfunLens {
        name: "the Sigma 8mm circular fisheye",
        camera: "Canon EOS 5D Mark II",
        lens: "Sigma 8mm f/3.5 EX DG Circular",
        focal: 8.0,
        aperture: 8.0,
        distance: 1000.0,
        target_geom: 7,
    },
    LensfunLens {
        name: "the M.Zuiko 14-42mm at 14 mm",
        camera: "DMC-G1",
        lens: "Olympus M.Zuiko Digital ED 14-42mm f/3.5-5.6",
        focal: 14.0,
        aperture: 8.0,
        distance: 1000.0,
        target_geom: 1,
    },
];

/// The EF 100-400mm II with its 1.4× extender at 140 mm, whose distortion polynomial,
/// read far beyond its calibration at a small image scale, folds within the frame.
pub const EXTENDER: LensfunLens = LensfunLens {
    name: "the EF 100-400mm II with the 1.4x extender at 140 mm",
    camera: "Canon EOS 5D Mark II",
    lens: "Canon EF 100-400mm f/4.5-5.6L IS II USM + 1.4x extender",
    focal: 140.0,
    aperture: 8.0,
    distance: 1000.0,
    target_geom: 1,
};

/// The Lensfun method for `lens` over the schema's defaults, every correction in correct
/// mode at scale 1, then `extra`.
pub fn lensfun_params(lens: &LensfunLens, extra: &[(&str, Value)]) -> ParamValues {
    let mut values = SCHEMA.defaults();
    values.set("method", Value::Choice(LENSFUN));
    values.set("camera", Value::Text(lens.camera.to_owned()));
    values.set("lens", Value::Text(lens.lens.to_owned()));
    values.set("focal", Value::Float(lens.focal));
    values.set("aperture", Value::Float(lens.aperture));
    values.set("distance", Value::Float(lens.distance));
    values.set("target_geom", Value::Choice(lens.target_geom));
    for (name, value) in extra {
        values.set(name, value.clone());
    }
    SCHEMA.resolve(&values).unwrap()
}

/// A camera on the synthetic lenses' mount, at a crop factor every one of them is found
/// at.
const SYNTHETIC_CAMERA: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<lensdatabase version="1">
    <camera>
        <maker>Synthetic</maker>
        <model>Synthetic camera</model>
        <mount>Synthetic</mount>
        <cropfactor>2</cropfactor>
    </camera>
</lensdatabase>
"#;

/// The synthetic lenses of `apertrust-lensfun`'s tests
/// (`crates/lensfun/tests/fixtures/synthetic.xml`), with a camera, `Synthetic camera`, to
/// find them on: the orthographic, Thoby and equirectangular lenses the shipped database
/// holds none of, and a panoramic one.
pub fn synthetic_lensfun() -> &'static apertrust_lensfun::Database {
    static DATABASE: std::sync::OnceLock<apertrust_lensfun::Database> = std::sync::OnceLock::new();
    DATABASE.get_or_init(|| {
        apertrust_lensfun::Database::from_files([
            (
                "synthetic.xml",
                include_bytes!("../../../lensfun/tests/fixtures/synthetic.xml").as_slice(),
            ),
            ("camera.xml", SYNTHETIC_CAMERA.as_bytes()),
        ])
        .unwrap()
    })
}

/// Which database a lens is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// lensfun's database, which Apertrust ships.
    Shipped,
    /// [`synthetic_lensfun`].
    Synthetic,
}

impl Source {
    /// The database.
    pub fn database(self) -> &'static apertrust_lensfun::Database {
        match self {
            Source::Shipped => crate::lensfun::database().unwrap(),
            Source::Synthetic => synthetic_lensfun(),
        }
    }
}

/// A lens of one projection, its own [`target_geom`](LensfunLens::target_geom), with the
/// image scales the tests render it at to the other targets.
pub struct Projected {
    pub lens: LensfunLens,
    pub source: Source,
    /// The image scales: 1, and one that carries the frame past each map's domain.
    pub scales: [f32; 2],
}

impl Projected {
    /// Every target geometry darktable offers but the lens's own: 1 rectilinear, 2
    /// fisheye, 3 panoramic, 4 equirectangular, 5 orthographic, 6 stereographic, 7
    /// equisolid and 8 Thoby.
    pub fn targets(&self) -> impl Iterator<Item = u32> + '_ {
        (1..=8).filter(|&target| target != self.lens.target_geom)
    }
}

const fn projected(
    name: &'static str,
    camera: &'static str,
    lens: &'static str,
    focal: f32,
    own: u32,
    source: Source,
    scales: [f32; 2],
) -> Projected {
    Projected {
        lens: LensfunLens {
            name,
            camera,
            lens,
            focal,
            aperture: 8.0,
            distance: 1000.0,
            target_geom: own,
        },
        source,
        scales,
    }
}

/// Every lens type, each to every target darktable offers but its own: so every one of
/// lensfun's twenty maps, the direct ones among rectilinear, fisheye, panoramic and
/// equirectangular, and through equirectangular each map to it and from it. The smaller
/// scale carries a rectilinear lens's corners past 90° as a fisheye, a Thoby target past
/// its model's rim, and an equirectangular target past the antipode of a stereographic
/// lens.
pub const PROJECTED: [Projected; 8] = [
    projected(
        "the Distagon 21mm, rectilinear",
        "Canon EOS 5D Mark II",
        "Carl Zeiss Distagon T* 2.8/21 ZF.2",
        21.0,
        1,
        Source::Shipped,
        [1.0, 0.45],
    ),
    projected(
        "the Zenitar 16mm, fisheye",
        "Canon EOS 40D",
        "Zenitar MC 16mm f/2.8",
        16.0,
        2,
        Source::Shipped,
        [1.0, 0.5],
    ),
    projected(
        "the EF 8-15mm, equisolid",
        "Canon EOS 5D Mark II",
        "Canon EF 8-15mm f/4L Fisheye USM",
        15.0,
        7,
        Source::Shipped,
        [1.0, 0.5],
    ),
    projected(
        "the Samyang 12mm, stereographic",
        "Canon EOS 5D Mark II",
        "Samyang 12mm f/2.8 Fish-Eye ED AS NCS",
        12.0,
        6,
        Source::Shipped,
        [1.0, 0.3],
    ),
    projected(
        "the synthetic panoramic",
        "Synthetic camera",
        "Synthetic panoramic 24-35mm",
        24.0,
        3,
        Source::Synthetic,
        [1.0, 0.5],
    ),
    projected(
        "the synthetic equirectangular",
        "Synthetic camera",
        "Synthetic equirectangular 6-12mm",
        9.0,
        4,
        Source::Synthetic,
        [1.0, 0.5],
    ),
    projected(
        "the synthetic orthographic",
        "Synthetic camera",
        "Synthetic orthographic 10-20mm",
        14.0,
        5,
        Source::Synthetic,
        [1.0, 0.5],
    ),
    projected(
        "the synthetic Thoby",
        "Synthetic camera",
        "Synthetic Thoby 10.5mm",
        10.5,
        8,
        Source::Synthetic,
        [1.0, 0.5],
    ),
];
