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

// The display's transform in a shader that draws pixels into a window (display_colour.rs;
// decision 26): sRGB-encoded RGB in the display's profile, interpolated between the LUT's
// cells in the tetrahedron round it, as `DisplayTransform::apply` does on the CPU, never by
// hardware filtering. A shader that draws with it is joined to this file and declares
// `display_lut`, the LUT's DISPLAY_GRID³ cells, three floats each, red slowest and blue
// fastest, as a read-only storage array<f32>.

// apertrust_color::display::GRID.
const DISPLAY_GRID: u32 = 33u;

// The cell `base` + `d`.
fn display_cell(base: vec3<u32>, d: vec3<u32>) -> vec3<f32> {
    let at = base + d;
    let i = ((at.x * DISPLAY_GRID + at.y) * DISPLAY_GRID + at.z) * 3u;
    return vec3<f32>(display_lut[i], display_lut[i + 1u], display_lut[i + 2u]);
}

// `rgb`, sRGB-encoded, in the display's profile, each channel clamped to 0..1 first.
fn display_convert(rgb: vec3<f32>) -> vec3<f32> {
    let last = f32(DISPLAY_GRID - 1u);
    let at = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * last;
    let i = min(floor(at), vec3<f32>(last - 1.0));
    let base = vec3<u32>(i);
    let f = at - i;
    // The tetrahedron's two inner corners, and the fractions from the first corner to the
    // last in order, largest first.
    var first: vec3<u32>;
    var second: vec3<u32>;
    var t: vec3<f32>;
    if f.x >= f.y {
        if f.y >= f.z {
            first = vec3<u32>(1u, 0u, 0u);
            second = vec3<u32>(1u, 1u, 0u);
            t = f.xyz;
        } else if f.x >= f.z {
            first = vec3<u32>(1u, 0u, 0u);
            second = vec3<u32>(1u, 0u, 1u);
            t = f.xzy;
        } else {
            first = vec3<u32>(0u, 0u, 1u);
            second = vec3<u32>(1u, 0u, 1u);
            t = f.zxy;
        }
    } else if f.z >= f.y {
        first = vec3<u32>(0u, 0u, 1u);
        second = vec3<u32>(0u, 1u, 1u);
        t = f.zyx;
    } else if f.z >= f.x {
        first = vec3<u32>(0u, 1u, 0u);
        second = vec3<u32>(0u, 1u, 1u);
        t = f.yzx;
    } else {
        first = vec3<u32>(0u, 1u, 0u);
        second = vec3<u32>(1u, 1u, 0u);
        t = f.yxz;
    }
    let origin = display_cell(base, vec3<u32>(0u));
    let a = display_cell(base, first);
    let b = display_cell(base, second);
    let end = display_cell(base, vec3<u32>(1u));
    return origin + t.x * (a - origin) + t.y * (b - a) + t.z * (end - b);
}
