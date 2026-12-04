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

//! darktable's `crop` parameters, as the golden cases' sidecars store them, as the
//! values of Apertrust's plan, and the window the harness cuts from darktable's render
//! without crop (decision 128).

use anyhow::{Result, ensure};
use apertrust_operations::crop::CropGeometry;
use apertrust_plugin::{Extent, Geometry, ImageContext, ParamValues, Value};

use super::words;
use crate::cases::Case;
use crate::pfm::Image;
use crate::raw_stage;
use crate::xmp::module_params;

/// The pixels at the edge of darktable's window that the check of its corner leaves out:
/// darktable's demosaic, asked for the window alone, interpolates them without their
/// neighbours outside it (`docs/ports/crop.md`, Test plan).
const BORDER: usize = 4;

/// Crop's parameters from darktable's params version 3, or version 1, the same 24 bytes,
/// which `legacy_params` copies through version 2: the frame's left, top, right and
/// bottom as floats, then `ratio_n` and `ratio_d` as `int32`s. Version 2, whose step to
/// version 3 corrects "original image" squares by the image as darktable loads it, is not
/// supported (`docs/ports/crop.md`, Parameter versions).
pub(super) fn crop_values(xmp: &str) -> Result<ParamValues> {
    let params = module_params(xmp, "crop")?;
    ensure!(
        matches!(params.version, 1 | 3),
        "crop params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 24,
        "crop v{} params are {} bytes, expected 24",
        params.version,
        params.bytes.len()
    );
    let words = words(&params.bytes);
    let mut values = ParamValues::new();
    for (name, word) in ["cx", "cy", "cw", "ch"].into_iter().zip(&words) {
        values.set(name, Value::Float(f32::from_le_bytes(*word)));
    }
    values.set("ratio_n", Value::Int(i32::from_le_bytes(words[4]).into()));
    values.set("ratio_d", Value::Int(i32::from_le_bytes(words[5]).into()));
    Ok(values)
}

/// The window `case`'s crop keeps of an input `input` wide and high in an export, x, y,
/// width and height: its size `modify_roi_out`'s, aligned, and its corner `modify_roi_in`'s,
/// as the operation's geometry gives them.
fn crop_window(case: &Case, input: [u32; 2]) -> Result<[u32; 4]> {
    let values = crop_values(case.xmp)?;
    let [width, height] = input;
    let Some(geometry) = CropGeometry::of(&values, &ImageContext::full(width, height)) else {
        return Ok([0, 0, width, height]);
    };
    let [out_width, out_height] = geometry.extent(input);
    let extent = Extent {
        full: input,
        scaled: input,
        scale: 1.0,
    };
    Ok(geometry.input_region(&extent, [0, 0, out_width, out_height]))
}

/// `image`, darktable's render without `crop`'s crop, cut to its window (decision 128);
/// `image` itself without a crop case.
pub fn cut_to_window(crop: Option<&Case>, image: Image) -> Result<Image> {
    let Some(case) = crop else {
        return Ok(image);
    };
    let input = [u32::try_from(image.width)?, u32::try_from(image.height)?];
    let [x, y, width, height] = crop_window(case, input)?.map(|v| v as usize);
    raw_stage::crop(&image, x, y, width, height)
}

/// A crop case's expected output (decision 128): `input`, darktable's render without the
/// crop, cut to its window, once darktable's render with it, `cropped`, is found there:
/// its size the window's, and its interior nearer the input at the window's corner than
/// one pixel off in any direction. Nearer, not equal: darktable's demosaic, asked for the
/// window alone, changes its edge and, with RCD from an odd column, the whole window.
pub(super) fn crop_expected(case: &Case, input: &Image, cropped: &Image) -> Result<Image> {
    let size = [u32::try_from(input.width)?, u32::try_from(input.height)?];
    let [x, y, width, height] = crop_window(case, size)?.map(|v| v as usize);
    ensure!(
        (cropped.width, cropped.height) == (width, height),
        "{}: darktable's window is {}×{}, the port's {width}×{height}",
        case.name,
        cropped.width,
        cropped.height
    );
    ensure!(
        width > 2 * BORDER && height > 2 * BORDER,
        "{}: a {width}×{height} window has no interior to place",
        case.name
    );
    // The interior's summed difference from the input at the corner moved by dx - 1 and
    // dy - 1; the border keeps every position inside the input.
    let distance = |dx: usize, dy: usize| -> f64 {
        let mut sum = 0.0;
        for row in BORDER..height - BORDER {
            let from = (y + row + dy - 1) * input.width + x + dx - 1;
            for column in BORDER..width - BORDER {
                let ours = input.pixels[from + column];
                let theirs = cropped.pixels[row * width + column];
                sum += (0..3)
                    .map(|c| f64::from((ours[c] - theirs[c]).abs()))
                    .sum::<f64>();
            }
        }
        sum
    };
    let at = distance(1, 1);
    for (dx, dy) in [
        (0, 0),
        (1, 0),
        (2, 0),
        (0, 1),
        (2, 1),
        (0, 2),
        (1, 2),
        (2, 2),
    ] {
        ensure!(
            distance(dx, dy) > at,
            "{}: darktable's window lies at ({}, {}), not at the port's ({x}, {y})",
            case.name,
            x + dx - 1,
            y + dy - 1
        );
    }
    raw_stage::crop(input, x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;

    const SIZE: [usize; 2] = [200, 150];

    /// darktable's renders of a 200 × 150 image without crop: no shift of a pixel maps it
    /// onto itself.
    fn input() -> Image {
        let [width, height] = SIZE;
        let pixels = (0..width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width);
                [(x * 7 + y * 13) % 17, (x * x + y) % 11, (x + y * y) % 5].map(|v| v as f32 / 17.0)
            })
            .collect();
        Image::new(width, height, pixels).unwrap()
    }

    fn freehand() -> &'static Case {
        cases::find("crop-freehand").unwrap()
    }

    /// darktable's render with crop on, its window's corner `(dx, dy)` from the port's
    /// and its width `dw` narrower.
    fn darktable_at(input: &Image, dx: usize, dy: usize, dw: usize) -> Image {
        let [x, y, width, height] = crop_window(freehand(), SIZE.map(|v| v as u32))
            .unwrap()
            .map(|v| v as usize);
        raw_stage::crop(input, x + dx, y + dy, width - dw, height).unwrap()
    }

    #[test]
    fn a_crop_case_expects_its_input_cut_where_darktables_window_lies() {
        let input = input();
        let cut = darktable_at(&input, 0, 0, 0);
        // darktable's window: its edge demosaiced without neighbours, its interior a little
        // off, as RCD's from an odd column.
        let mut cropped = cut.clone();
        for (i, pixel) in cropped.pixels.iter_mut().enumerate() {
            let (x, y) = (i % cut.width, i / cut.width);
            let edge = x.min(y).min(cut.width - 1 - x).min(cut.height - 1 - y) < BORDER;
            *pixel = if edge {
                [1.0; 3]
            } else {
                pixel.map(|v| v + 1e-3)
            };
        }
        let expected = crop_expected(freehand(), &input, &cropped).unwrap();
        assert_eq!((expected.width, expected.height), (cut.width, cut.height));
        assert_eq!(expected.pixels, cut.pixels);
    }

    #[test]
    fn a_crop_case_refuses_darktables_window_a_pixel_off() {
        let input = input();
        for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
            let cropped = darktable_at(&input, dx, dy, 0);
            let error = crop_expected(freehand(), &input, &cropped).unwrap_err();
            assert!(
                error.to_string().contains("darktable's window lies at"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_crop_case_refuses_darktables_window_of_another_size() {
        let input = input();
        let cropped = darktable_at(&input, 0, 0, 1);
        let error = crop_expected(freehand(), &input, &cropped).unwrap_err();
        assert!(
            error.to_string().contains("darktable's window is"),
            "{error}"
        );
    }
}
