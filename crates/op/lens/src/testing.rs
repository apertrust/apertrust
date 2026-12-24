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

//! What the crate's tests share: Fujifilm profiles as `apertrust-raw` reads them from the
//! corpus (`crates/raw/tests/corpus/lens-exiv2.txt`) and an X-Trans I to III layout, the
//! photos they belong to, and parameters over the schema's defaults.

use apertrust_plugin::{
    Camera, FujifilmCorrection, ImageContext, LensCorrection, ParamValues, Pattern, Value,
};

use crate::{EMBEDDED_METADATA, SCHEMA};

/// `xtransIV.raf`'s developed size, darktable's tests 0145 and 0146.
pub(crate) const X_T3_SIZE: [u32; 2] = [6240, 4160];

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
pub(crate) fn x_t3() -> FujifilmCorrection {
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
pub(crate) fn x_h2s() -> FujifilmCorrection {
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
pub(crate) fn x_t5() -> FujifilmCorrection {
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
pub(crate) fn x100vi() -> FujifilmCorrection {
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
pub(crate) fn x_trans_i() -> FujifilmCorrection {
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

/// Every profile the tests sweep, with a name for their messages.
pub(crate) fn profiles() -> [(&'static str, FujifilmCorrection); 5] {
    [
        ("X-T3", x_t3()),
        ("X-H2S", x_h2s()),
        ("X-T5", x_t5()),
        ("X100VI", x100vi()),
        ("X-Trans I to III", x_trans_i()),
    ]
}

/// A raw of `size` carrying `corrections`, with a colour filter array unless
/// `monochrome`.
pub(crate) fn photo(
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
            orientation: 0,
            focal_length: 0.0,
            crop_factor: 0.0,
            white_balance_presets: [].into(),
        }),
        ..ImageContext::full(size[0], size[1])
    }
}

/// A colour raw of `size` with Fujifilm's `fuji`.
pub(crate) fn fujifilm_photo(size: [u32; 2], fuji: &FujifilmCorrection) -> ImageContext {
    photo(size, Some(LensCorrection::Fujifilm(fuji.clone())), false)
}

/// The embedded-metadata method over the schema's defaults, then `extra`.
pub(crate) fn params(extra: &[(&str, Value)]) -> ParamValues {
    let mut values = SCHEMA.defaults();
    values.set("method", Value::Choice(EMBEDDED_METADATA));
    for &(name, value) in extra {
        values.set(name, value);
    }
    SCHEMA.resolve(&values).unwrap()
}

/// The fine-tunes `[distortion, vignetting, TCA red, TCA blue]` and image scale over
/// [`params`].
pub(crate) fn fine_tuned(fine: [f32; 4], scale_md: f32, flags: u32) -> ParamValues {
    params(&[
        ("cor_dist_ft", Value::Float(fine[0])),
        ("cor_vig_ft", Value::Float(fine[1])),
        ("cor_ca_r_ft", Value::Float(fine[2])),
        ("cor_ca_b_ft", Value::Float(fine[3])),
        ("scale_md", Value::Float(scale_md)),
        ("modify_flags", Value::Choice(flags)),
    ])
}
