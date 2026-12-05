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

//! The display's transform (decision 26; `docs/gui.md`, Display colour): from a source
//! profile, sRGB for the interface and the edit's output profile for the photo, to the
//! display's, made with moxcms and kept as a 3D LUT over the source's encoded values, so its
//! grid is spaced where the eye needs it. The app applies it on the way to the screen, the
//! viewport's shader looking it up as [`DisplayTransform::apply`] does here, the reference
//! the shader is tested against; the pipe never sees it.

use moxcms::{ColorProfile, Layout, ProfileText, RenderingIntent, TransformOptions};

/// The LUT's cells along each axis.
pub const GRID: usize = 33;

/// How far a cell may lie from its input for the LUT to change nothing: half an 8-bit step.
const UNCHANGED: f32 = 0.5 / 255.0;

/// An ICC profile, read by moxcms.
#[derive(Clone, Debug)]
pub struct Profile(ColorProfile);

/// A profile that cannot be read, or two that make no transform.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("not an ICC profile moxcms reads: {0}")]
    Read(String),
    #[error("no transform between the profiles: {0}")]
    Transform(String),
}

impl Profile {
    /// sRGB, the interface's colours and the profile a display with none known is taken to
    /// have.
    pub fn srgb() -> Self {
        Profile(ColorProfile::new_srgb())
    }

    /// The profile an ICC file's `bytes` hold.
    pub fn from_icc(bytes: &[u8]) -> Result<Self, ProfileError> {
        ColorProfile::new_from_slice(bytes)
            .map(Profile)
            .map_err(|e| ProfileError::Read(e.to_string()))
    }

    /// Its description, in its first language where it has several; None where it has
    /// none.
    pub fn description(&self) -> Option<String> {
        let text = match self.0.description.as_ref()? {
            ProfileText::PlainString(text) => text.clone(),
            ProfileText::Localizable(texts) => texts.first()?.value.clone(),
            ProfileText::Description(text) => text.ascii_string.clone(),
        };
        let text = text.trim_end_matches('\0').trim().to_owned();
        (!text.is_empty()).then_some(text)
    }

    /// Whether it is a matrix and three curves, rather than LUT based.
    pub fn is_matrix_shaper(&self) -> bool {
        self.0.is_matrix_shaper()
    }
}

/// The transform from one profile to the display's: perceptual intent, with no black-point
/// compensation (moxcms has none), as darktable's display transform; a [`GRID`]³ LUT of
/// the display's encoded RGB, indexed by the source's, red slowest and blue fastest.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayTransform {
    cells: Vec<[f32; 3]>,
}

impl DisplayTransform {
    /// The transform from `source` to `display`; None where every cell lies within half an
    /// 8-bit step of its input, as between two sRGB profiles, so nothing need run.
    pub fn new(source: &Profile, display: &Profile) -> Result<Option<Self>, ProfileError> {
        let options = TransformOptions {
            rendering_intent: RenderingIntent::Perceptual,
            allow_use_cicp_transfer: false,
            ..TransformOptions::default()
        };
        let transform = source
            .0
            .create_transform_f32(Layout::Rgb, &display.0, Layout::Rgb, options)
            .map_err(|e| ProfileError::Transform(e.to_string()))?;
        let inputs: Vec<f32> = (0..GRID * GRID * GRID)
            .flat_map(|index| input(index).into_iter())
            .collect();
        let mut outputs = vec![0.0; inputs.len()];
        transform
            .transform(&inputs, &mut outputs)
            .map_err(|e| ProfileError::Transform(e.to_string()))?;
        let cells: Vec<[f32; 3]> = (outputs.as_chunks::<3>().0.iter())
            .map(|cell| cell.map(|v| v.clamp(0.0, 1.0)))
            .collect();
        let unchanged = cells.iter().enumerate().all(|(index, cell)| {
            let input = input(index);
            (0..3).all(|c| (cell[c] - input[c]).abs() <= UNCHANGED)
        });
        Ok((!unchanged).then_some(DisplayTransform { cells }))
    }

    /// A transform of `cells`, [`GRID`]³ of them in the LUT's order: for a transform made
    /// otherwise than from two profiles, as a test's. None where they are not [`GRID`]³.
    pub fn from_cells(cells: Vec<[f32; 3]>) -> Option<Self> {
        (cells.len() == GRID * GRID * GRID).then_some(DisplayTransform { cells })
    }

    /// The LUT's cells, the display's RGB of each grid point, red slowest and blue fastest.
    pub fn cells(&self) -> &[[f32; 3]] {
        &self.cells
    }

    /// The display's RGB of the source's `rgb`, each clamped to 0…1, interpolated in the
    /// tetrahedron of its cube that holds it, as the viewport's shader does.
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let last = (GRID - 1) as f32;
        let mut base = [0; 3];
        let mut f = [0.0; 3];
        for c in 0..3 {
            let at = rgb[c].clamp(0.0, 1.0) * last;
            let i = at.floor().min(last - 1.0);
            base[c] = i as usize;
            f[c] = at - i;
        }
        let cell = |r: usize, g: usize, b: usize| {
            self.cells[((base[0] + r) * GRID + base[1] + g) * GRID + base[2] + b]
        };
        let [fr, fg, fb] = f;
        // The tetrahedron's two inner corners, and the fractions from the first corner to
        // the last in order, largest first.
        let (first, second, [x, y, z]) = if fr >= fg {
            if fg >= fb {
                (cell(1, 0, 0), cell(1, 1, 0), [fr, fg, fb])
            } else if fr >= fb {
                (cell(1, 0, 0), cell(1, 0, 1), [fr, fb, fg])
            } else {
                (cell(0, 0, 1), cell(1, 0, 1), [fb, fr, fg])
            }
        } else if fb >= fg {
            (cell(0, 0, 1), cell(0, 1, 1), [fb, fg, fr])
        } else if fb >= fr {
            (cell(0, 1, 0), cell(0, 1, 1), [fg, fb, fr])
        } else {
            (cell(0, 1, 0), cell(1, 1, 0), [fg, fr, fb])
        };
        let (origin, end) = (cell(0, 0, 0), cell(1, 1, 1));
        [0, 1, 2].map(|c| {
            origin[c]
                + x * (first[c] - origin[c])
                + y * (second[c] - first[c])
                + z * (end[c] - second[c])
        })
    }
}

/// The source's RGB at the LUT's cell `index`.
fn input(index: usize) -> [f32; 3] {
    let last = (GRID - 1) as f32;
    [index / (GRID * GRID), index / GRID % GRID, index % GRID].map(|i| i as f32 / last)
}

#[cfg(test)]
mod tests;
