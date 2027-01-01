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

//! The four-point solve of the projective map a moved frame is drawn through (decision
//! 181; `docs/gui.md`, The Viewer's states). Pure: the app holds no geometry, only this
//! generic map between two quads, which the shader divides through by its third component.
//!
//! A [`Matrix`] is row-major and acts on a point as a column `(x, y, 1)`: the image is the
//! first two components over the third.

/// A 3 × 3 matrix, row-major.
pub type Matrix = [[f64; 3]; 3];

/// The homography taking each of the four points `from` to the point of `to` at the same
/// place: the unit square's corners are taken to each quad, so the map is `to`'s from the
/// square after the inverse of `from`'s. `None` where either four points are degenerate, as
/// three of them on a line.
pub fn homography(from: [[f64; 2]; 4], to: [[f64; 2]; 4]) -> Option<Matrix> {
    let out = square_to(to)?;
    let back = inverse(&square_to(from)?)?;
    finite(multiply(&out, &back))
}

/// Where `m` takes `point`; `None` at its horizon, where the image has no place.
#[cfg(test)]
pub fn apply(m: &Matrix, point: [f64; 2]) -> Option<[f64; 2]> {
    let [x, y] = point;
    let w = m[2][0] * x + m[2][1] * y + m[2][2];
    if w == 0.0 || !w.is_finite() {
        return None;
    }
    let at = [
        (m[0][0] * x + m[0][1] * y + m[0][2]) / w,
        (m[1][0] * x + m[1][1] * y + m[1][2]) / w,
    ];
    at.iter().all(|v| v.is_finite()).then_some(at)
}

/// `a` after `b`: the map that takes a point through `b` and then `a`.
pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut product = [[0.0; 3]; 3];
    for (row, out) in product.iter_mut().enumerate() {
        for (column, cell) in out.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    product
}

/// The map that undoes `m`; `None` where `m` is singular.
pub fn inverse(m: &Matrix) -> Option<Matrix> {
    let determinant = determinant(m)?;
    let mut inverse = [[0.0; 3]; 3];
    for (row, out) in inverse.iter_mut().enumerate() {
        for (column, cell) in out.iter_mut().enumerate() {
            *cell = cofactor(m, column, row) / determinant;
        }
    }
    finite(inverse)
}

/// The cofactor of `m`'s entry at `row` and `column`.
fn cofactor(m: &Matrix, row: usize, column: usize) -> f64 {
    let (r0, r1) = ((row + 1) % 3, (row + 2) % 3);
    let (c0, c1) = ((column + 1) % 3, (column + 2) % 3);
    m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
}

/// The determinant of `m`, or `None` where `m` is singular: where the determinant of `m`
/// balanced is so small that it may as well be zero. Scaling a row or a column never changes
/// whether a map has an inverse, and it takes away the size a translation or a zoom gives
/// the entries: so a map over thousands of pixels, or far from the origin, is no likelier to
/// pass for singular than one over ten.
fn determinant(m: &Matrix) -> Option<f64> {
    let determinant = expansion(m);
    let regular = expansion(&balanced(m)?).abs() > 1e-12;
    (determinant.is_finite() && determinant != 0.0 && regular).then_some(determinant)
}

/// The determinant of `m`, expanded along its first row.
fn expansion(m: &Matrix) -> f64 {
    (0..3)
        .map(|column| m[0][column] * cofactor(m, 0, column))
        .sum()
}

/// `m` with each column, and then each row, divided by its largest entry's size, so that
/// is one; `None` where one is all zeros, as no regular matrix's is, or holds an infinity.
fn balanced(m: &Matrix) -> Option<Matrix> {
    let mut balanced = *m;
    let regular = |most: f64| most > 0.0 && most.is_finite();
    for column in 0..3 {
        let most = (balanced.iter()).fold(0.0_f64, |most, row| most.max(row[column].abs()));
        if !regular(most) {
            return None;
        }
        for row in &mut balanced {
            row[column] /= most;
        }
    }
    for row in &mut balanced {
        let most = row.iter().fold(0.0_f64, |most, v| most.max(v.abs()));
        if !regular(most) {
            return None;
        }
        for v in row.iter_mut() {
            *v /= most;
        }
    }
    Some(balanced)
}

/// The homography taking the unit square's corners, (0, 0), (1, 0), (1, 1) and (0, 1), to
/// `quad`'s points in that order (Heckbert's closed form).
fn square_to(quad: [[f64; 2]; 4]) -> Option<Matrix> {
    let [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = quad;
    let (sx, sy) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
    if sx == 0.0 && sy == 0.0 {
        return regular([
            [x1 - x0, x2 - x1, x0],
            [y1 - y0, y2 - y1, y0],
            [0.0, 0.0, 1.0],
        ]);
    }
    let (dx1, dx2, dy1, dy2) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
    let den = dx1 * dy2 - dx2 * dy1;
    if den == 0.0 {
        return None;
    }
    let g = (sx * dy2 - dx2 * sy) / den;
    let h = (dx1 * sy - sx * dy1) / den;
    regular([
        [x1 - x0 + g * x1, x3 - x0 + h * x3, x0],
        [y1 - y0 + g * y1, y3 - y0 + h * y3, y0],
        [g, h, 1.0],
    ])
}

/// `m`, where every entry is a number.
fn finite(m: Matrix) -> Option<Matrix> {
    m.iter().flatten().all(|v| v.is_finite()).then_some(m)
}

/// `m`, where it has an inverse: four points on a line, or three of them, give a map that
/// collapses the plane.
fn regular(m: Matrix) -> Option<Matrix> {
    determinant(&finite(m)?).map(|_| m)
}

#[cfg(test)]
mod tests;
