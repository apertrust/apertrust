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

//! The input darktable's module reads (decision 168). darktable's pipe computes only the
//! region each stage's next one asks for, so a module whose geometry reads less than the
//! whole image reads the stages before it as they render that region alone. That differs
//! from their render of the whole image wherever a stage looks at its neighbours: X-Trans
//! Markesteijn's demosaic renders a region's outer 12 pixels otherwise. A case's input is
//! then darktable's render with the module off, its module's region replaced by
//! darktable's render of that region alone, which a crop at the module's place asks for
//! as the module does.

use anyhow::{Context, Result, bail, ensure};
use apertrust_plugin::{Extent, ImageContext};

use crate::cases::Case;
use crate::pfm::Image;
use crate::ports;
use crate::xmp::append_entry_text;

/// The region of its input, x, y, width and height, that `case`'s operation reads for its
/// whole output from an input of `size`, as the planner sizes it untiled at full
/// resolution (its bounds, decision 25), where that is less than the whole input: `None`
/// for an operation that moves no pixels, one that reads the whole image, and a case
/// whose expected output is cut from its own input (crop's), whose comparison never reads
/// what darktable's module reads.
///
/// The case's own image context decodes its raw, so the operation's geometry is asked
/// first over the context the gradient check's sweep takes, which reads no image
/// ([`ports::synthetic_context`], a lens case's carrying corrections): an operation with
/// none there, or one of whole pixels, a turn or a mirror, which reads its whole input,
/// has no region.
pub fn module_region(case: &Case, size: [u32; 2]) -> Result<Option<[u32; 4]>> {
    if ports::expected_from_input(case) {
        return Ok(None);
    }
    let Some(values) = ports::plan_values(case)? else {
        return Ok(None);
    };
    let operation = apertrust_operations::operation(case.operation)
        .with_context(|| format!("no operation {}", case.operation))?;
    let geometry = |context: &ImageContext| -> Result<_> {
        let params = operation
            .schema()
            .resolve_over(&operation.defaults(context), &values)?;
        Ok(operation.geometry(&params, context))
    };
    let probe = ports::synthetic_context(case, size[0], size[1]);
    if geometry(&probe)?.is_none_or(|geometry| geometry.whole_pixels()) {
        return Ok(None);
    }
    let Some(geometry) = geometry(&ports::plan_context(case, size[0], size[1])?)? else {
        return Ok(None);
    };
    let [width, height] = geometry.extent(size);
    let input = Extent {
        full: size,
        scaled: size,
        scale: 1.0,
    };
    let region = geometry.input_region(&input, [0, 0, width, height]);
    Ok((region != [0, 0, size[0], size[1]]).then_some(region))
}

/// Blend parameters of an unmasked module at blend version 9, as darktable's own test
/// sidecars hold them; every release since reads them.
const UNMASKED_BLEND: &str = "gz11eJxjYGBgkGAAgRNODGiAEV0AJ2iwh+CRyscOAAdeGQQ=";

/// `xmp_off`, the case's sidecar with its module off, with a crop of `region` of its
/// image of `size` appended: darktable then renders that region alone, its stages before
/// the crop computing what its module would read there. Crop's params version 3 is the
/// reference release's and the next one's.
///
/// That holds only if no module enabled between the case's module and crop, in the
/// pipe's order, changes the region crop asks of it (`modify_roi_in`), as none of the
/// cases' does; a geometry there, or a neighbourhood that widens the region, would make
/// the stages before it compute another region. A sidecar with a custom module order
/// (`iop_order_version` 0) could put crop anywhere, so it is refused.
pub fn region_sidecar(xmp_off: &str, region: [u32; 4], size: [u32; 2]) -> Result<String> {
    ensure!(
        !xmp_off.contains("darktable:iop_order_version=\"0\""),
        "a sidecar with a custom module order has no region render"
    );
    let [x, y, width, height] = region;
    let (cx, cw) = crop_fractions(x, width, size[0])?;
    let (cy, ch) = crop_fractions(y, height, size[1])?;
    let mut params = Vec::with_capacity(24);
    for fraction in [cx, cy, cw, ch] {
        params.extend_from_slice(&fraction.to_le_bytes());
    }
    // A free ratio, which no export aligns.
    params.extend_from_slice(&[0; 8]);
    let hex: String = params.iter().map(|byte| format!("{byte:02x}")).collect();
    let entry = format!(
        "<rdf:li\n      darktable:num=\"0\"\n      darktable:operation=\"crop\"\n      \
         darktable:enabled=\"1\"\n      darktable:modversion=\"3\"\n      \
         darktable:params=\"{hex}\"\n      darktable:multi_name=\"\"\n      \
         darktable:multi_priority=\"0\"\n      darktable:blendop_version=\"9\"\n      \
         darktable:blendop_params=\"{UNMASKED_BLEND}\"/>"
    );
    append_entry_text(xmp_off, "crop", &entry)
        .context("the region's crop goes into a sidecar without one")
}

/// Crop's two fractions along one side of `size` pixels, its start and its end, that give
/// the span from `start` of `length` pixels: darktable's crop truncates `size · start` and
/// `size · (end − start)` toward zero in f32 for its output's corner and size
/// (`modify_roi_out`), the first again for its input's corner (`modify_roi_in`), with the
/// end clamped to 1. A quarter pixel past the start and half a pixel past the end keep
/// each product clear of a whole number. A span that reaches the far side from inside
/// ends at 1, and both products are then whole only for an f32 start within a few ulps of
/// `start / size` that makes them exact. How many starts lack one depends on the size,
/// 16% to 20% at the cases' (2592, 2602, 3908, 4168 and 6250) and 63% at 4097: such a
/// span is an error, never another region.
fn crop_fractions(start: u32, length: u32, size: u32) -> Result<(f32, f32)> {
    ensure!(
        length > 0 && start + length <= size,
        "a span of {length} from {start} leaves {size} pixels"
    );
    let side = size as f32;
    let gives = |from: f32, to: f32| {
        (side * from) as i64 == i64::from(start)
            && (side * (to.min(1.0) - from)) as i64 == i64::from(length)
    };
    if start + length < size || start == 0 {
        let fraction = |pixels: f64| (pixels / f64::from(size)) as f32;
        let from = if start == 0 {
            0.0
        } else {
            fraction(f64::from(start) + 0.25)
        };
        let end = if start + length == size {
            1.0
        } else {
            fraction(f64::from(start + length) + 0.5)
        };
        ensure!(
            gives(from, end),
            "a crop of {size} pixels gives no {length} from {start}"
        );
        return Ok((from, end));
    }
    let nearest = (f64::from(start) / f64::from(size)) as f32;
    let (mut below, mut above) = (nearest, nearest);
    for _ in 0..4 {
        for candidate in [above, below] {
            if gives(candidate, 1.0) {
                return Ok((candidate, 1.0));
            }
        }
        (below, above) = (below.next_down(), above.next_up());
    }
    bail!(
        "no crop of {size} pixels in f32 gives {length} from {start}, to its far side: \
         the case's region cannot be rendered alone"
    )
}

/// `input`, darktable's render with the case's module off, with `region` replaced by
/// `rendered`, darktable's render of that region alone.
pub fn paste(input: &mut Image, region: [u32; 4], rendered: &Image) -> Result<()> {
    let [x, y, width, height] = region.map(|side| side as usize);
    ensure!(
        (rendered.width, rendered.height) == (width, height),
        "darktable rendered the region {region:?} as {}×{}",
        rendered.width,
        rendered.height
    );
    ensure!(
        x + width <= input.width && y + height <= input.height,
        "the region {region:?} leaves the {}×{} input",
        input.width,
        input.height
    );
    for (row, from) in rendered.pixels.chunks_exact(width).enumerate() {
        let at = (y + row) * input.width + x;
        input.pixels[at..at + width].copy_from_slice(from);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Crop's arithmetic in darktable's f32, as `crop_fractions` checks it.
    fn crops(start: u32, length: u32, size: u32) -> [i64; 2] {
        let (from, to) = crop_fractions(start, length, size).unwrap();
        let side = size as f32;
        [(side * from) as i64, (side * (to.min(1.0) - from)) as i64]
    }

    /// Every span from the near side or inside gives back its start and length, and one
    /// that reaches the far side from inside does wherever a crop gives it, as
    /// `ashift-crop`'s 2536 rows from 66 of 2602 do, over a sweep of the sizes the cases
    /// have and a few odd ones.
    #[test]
    fn a_crop_gives_back_each_span() {
        for size in [2592, 2602, 3908, 4168, 6250, 1, 7, 4097] {
            let step = (size / 97).max(1);
            for start in (0..size).step_by(step as usize) {
                for length in [1, size - start, (size - start) / 2, (size - start) / 3] {
                    if length == 0 {
                        continue;
                    }
                    let at = format!("{length} from {start} of {size}");
                    let reaches = start > 0 && start + length == size;
                    match crop_fractions(start, length, size) {
                        Ok(_) => assert_eq!(
                            crops(start, length, size),
                            [i64::from(start), i64::from(length)],
                            "{at}"
                        ),
                        Err(error) => assert!(reaches, "{at}: {error}"),
                    }
                }
            }
        }
        assert_eq!(crops(66, 2536, 2602), [66, 2536]);
        assert!(crop_fractions(546, 2046, 2592).is_err());
    }

    /// Rotate and perspective's cropped case reads a region of darktable's 3908 × 2602
    /// render, to its bottom edge; its uncropped case reads the whole image, and crop's
    /// cases, cut from their own input, none of their own.
    #[test]
    fn a_geometry_that_reads_less_than_the_image_has_a_region() {
        let region = |name| module_region(crate::cases::find(name).unwrap(), [3908, 2602]);
        assert_eq!(region("ashift-crop").unwrap(), Some([0, 66, 3877, 2536]));
        assert_eq!(region("ashift").unwrap(), None);
        assert_eq!(region("crop-freehand").unwrap(), None);
        assert_eq!(region("exposure").unwrap(), None);
    }

    #[test]
    fn a_span_past_the_side_is_an_error() {
        assert!(crop_fractions(10, 0, 100).is_err());
        assert!(crop_fractions(90, 11, 100).is_err());
    }

    /// The crop goes in as the history's last entry, within its end, with the region's
    /// fractions; a sidecar that has a crop already is refused.
    #[test]
    fn the_region_sidecar_appends_a_crop() {
        let xmp = include_str!("../cases/ashift-crop.xmp");
        let off = crate::xmp::switch_off(xmp, "ashift").unwrap();
        let region = [0, 66, 3877, 2536];
        let sidecar = region_sidecar(&off, region, [3908, 2602]).unwrap();
        assert!(sidecar.contains("darktable:history_end=\"11\""));
        assert!(sidecar.contains("darktable:num=\"10\"\n      darktable:operation=\"crop\""));
        let params = crate::xmp::module_params(&sidecar, "crop").unwrap();
        assert_eq!(params.bytes.len(), 24);
        assert!(region_sidecar(&sidecar, [0, 0, 10, 10], [3908, 2602]).is_err());
        let custom = off.replace(
            "darktable:iop_order_version=\"2\"",
            "darktable:iop_order_version=\"0\"",
        );
        assert_ne!(custom, off);
        assert!(region_sidecar(&custom, region, [3908, 2602]).is_err());
    }

    #[test]
    fn the_region_s_render_replaces_its_pixels_alone() {
        let mut input = Image::new(4, 3, vec![[0.0; 3]; 12]).unwrap();
        let rendered = Image::new(2, 2, vec![[1.0; 3]; 4]).unwrap();
        paste(&mut input, [1, 1, 2, 2], &rendered).unwrap();
        let ones: Vec<usize> = (0..12).filter(|&i| input.pixels[i][0] == 1.0).collect();
        assert_eq!(ones, [5, 6, 9, 10]);
        assert!(paste(&mut input, [3, 1, 2, 2], &rendered).is_err());
        assert!(paste(&mut input, [0, 0, 3, 2], &rendered).is_err());
    }
}
