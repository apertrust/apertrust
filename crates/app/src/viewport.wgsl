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

// Draws a frame of the engine's inside egui's render pass (viewport.rs): each physical
// pixel of the area reads the frame where the view puts it, through `View`'s 3×3 matrix
// from the pixel's centre to a frame pixel, divided by its third component (a frame moved
// by a geometry drag is a projective map; otherwise the matrix is a scale and a shift).
// At one to one it reads its own frame pixel, nothing resampled, and at half, at Small,
// the mean of a 2×2 block, both from `source`, the frame pixel under the area's corner;
// from 200% the frame pixel the map puts it in, a sharp square; otherwise between the four
// round where it falls, as for a frame rendered for another size or scale. Where the frame
// does not reach, nothing is drawn, so what is under it shows, but for a layer that fills
// (`fill`, a geometry drag's moved frame): it is black outside the photo's outline and
// takes the frame's nearest pixels inside it. Where a clipping overlay is
// on, a frame pixel that clips, or that colorout marked outside the output profile's gamut,
// is its colour instead, before any mixing, so the marks scale as the photo does. The pixel,
// sRGB-encoded, is then converted to the display's profile where the window converts
// (display_colour.wgsl, joined to this file). A render shader of the window's, not a
// kernel: it has no derivatives and stays WGSL.

struct View {
    // From a physical pixel's centre, in the area (its pixel plus a half), to the frame
    // pixel it falls on, before the division by the third component.
    matrix: mat3x3<f32>,
    // The area, in the window's physical pixels: its top-left corner and its size.
    origin: vec2<i32>,
    shown: vec2<u32>,
    // The frame's size in its pixels.
    size: vec2<u32>,
    // The frame pixel under the area's top-left corner, where the frame is axis-aligned:
    // the paths that read whole frame pixels start from it.
    source: vec2<f32>,
    // How frame pixels become the window's: 0 one for one, 1 between the four round where
    // a pixel falls, 2 the mean of each 2×2 block, 3 the one it falls in (viewport.rs,
    // `Filter`).
    sampling: u32,
    // 1 when the window's format encodes to sRGB itself, so the frame is decoded first.
    decode: u32,
    // 1 when the frame is converted to the display's profile through `display_lut`.
    convert: u32,
    // 1 when the clipping overlay of highlights, of shadows, or of colours out of gamut is
    // on (viewport.rs, `Clipping`); the last also takes the colours' alignment, a vec4's.
    highlights: u32,
    shadows: u32,
    gamut: u32,
    // How much of the frame covers what is under it: 1, but for a frame fading out over the
    // next while a slow drag blends, which a pipeline of its own blends (viewport.rs,
    // `Held`).
    alpha: f32,
    // 1 where a moved frame fills the area (viewport.rs, `Shown::outline`): black outside
    // the photo's outline, the frame's nearest pixels inside it where the frame does not
    // reach.
    fill: u32,
    // The overlays' colours, sRGB-encoded as the frame is, their alpha unused.
    highlight_colour: vec4<f32>,
    shadow_colour: vec4<f32>,
    gamut_colour: vec4<f32>,
    // The photo's outline in the area's physical pixels, a convex quad, two corners to each.
    outline: array<vec4<f32>, 2>,
}

@group(0) @binding(0) var<uniform> view: View;
// RGB in the output profile's encoding, rows top to bottom; in the live frame the fourth
// channel is colorout's mark of a colour outside the profile's gamut, 1 or 0.
@group(0) @binding(1) var<storage, read> pixels: array<vec4<f32>>;
// The display transform's LUT (display_colour.wgsl), read where `view.convert` is 1.
@group(0) @binding(2) var<storage, read> display_lut: array<f32>;

// One triangle over the whole viewport egui sets for the callback.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

// What a frame pixel is, one thing at most and in this order: 1 a clipped highlight, any
// channel at or above 1; 2 a clipped shadow, all three at or below 0; 3 out of gamut, a
// colour colorout marked in the fourth channel, a channel of the profile's linear RGB below
// 0, which sRGB's curve clips to 0 and a linear profile keeps; else 0. The colour's values
// are the output profile's, before the clamp for display.
fn clip_class(pixel: vec4<f32>) -> u32 {
    if any(pixel.rgb >= vec3<f32>(1.0)) {
        return 1u;
    }
    if all(pixel.rgb <= vec3<f32>(0.0)) {
        return 2u;
    }
    if pixel.a > 0.5 {
        return 3u;
    }
    return 0u;
}

// The frame pixel at `p`, or the nearest in the frame, clamped for display; where an
// overlay is on and the pixel is of its class (`clip_class`), the overlay's colour instead.
// A pixel of a class whose overlay is off is shown clamped, not marked as another.
fn texel(p: vec2<i32>) -> vec3<f32> {
    let q = clamp(p, vec2<i32>(0), vec2<i32>(view.size) - vec2<i32>(1));
    return marked(pixels[u32(q.y) * view.size.x + u32(q.x)]);
}

// A frame pixel as drawn: in an overlay's colour where it marks it, else clamped.
fn marked(pixel: vec4<f32>) -> vec3<f32> {
    let rgb = pixel.rgb;
    let mark = clip_class(pixel);
    if mark == 1u && view.highlights != 0u {
        return view.highlight_colour.rgb;
    }
    if mark == 2u && view.shadows != 0u {
        return view.shadow_colour.rgb;
    }
    if mark == 3u && view.gamut != 0u {
        return view.gamut_colour.rgb;
    }
    return clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Whether the frame pixel `q` lies in the frame.
fn inside(q: vec2<i32>) -> bool {
    return all(q >= vec2<i32>(0)) && all(q < vec2<i32>(view.size));
}

// Which side of the line from `a` to `b` the point `p` lies on, by its sign.
fn side(a: vec2<f32>, b: vec2<f32>, p: vec2<f32>) -> f32 {
    let e = b - a;
    let d = p - a;
    return e.x * d.y - e.y * d.x;
}

// Whether the point `p` of the area lies in the photo's outline: on one side of each of its
// edges, whichever way a mirror turns them.
fn in_outline(p: vec2<f32>) -> bool {
    let a = view.outline[0].xy;
    let b = view.outline[0].zw;
    let c = view.outline[1].xy;
    let d = view.outline[1].zw;
    let sides = vec4<f32>(side(a, b, p), side(b, c, p), side(c, d, p), side(d, a, p));
    return all(sides >= vec4<f32>(0.0)) || all(sides <= vec4<f32>(0.0));
}

// `rgb` as the window takes it: in the display's profile, decoded, at the frame's alpha.
fn finished(colour: vec3<f32>) -> vec4<f32> {
    var rgb = colour;
    if view.convert != 0u {
        rgb = display_convert(rgb);
    }
    if view.decode != 0u {
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, view.alpha);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(position.xy)) - view.origin;
    if p.x < 0 || p.y < 0 || p.x >= i32(view.shown.x) || p.y >= i32(view.shown.y) {
        discard;
    }
    let centre = vec2<f32>(p) + 0.5;
    // A moved frame filling the area: outside the photo black, as the exact frame has it,
    // marked as its black would be.
    if view.fill != 0u && !in_outline(centre) {
        return finished(marked(vec4<f32>(0.0)));
    }
    // Where the physical pixel's centre falls in the frame: the matrix's image, divided by
    // its third component, which is 1 unless the frame is moved. At the horizon of a moved
    // frame, which its quad never reaches, nothing is drawn.
    let h = view.matrix * vec3<f32>(centre, 1.0);
    if h.z == 0.0 {
        discard;
    }
    let at = h.xy / h.z;
    let corner = vec2<i32>(floor(view.source));
    var rgb: vec3<f32>;
    if view.sampling == 0u {
        let q = corner + p;
        if !inside(q) {
            discard;
        }
        rgb = texel(q);
    } else if view.sampling == 2u {
        // The block's far row and column stay inside the frame at an odd edge.
        let a = corner + p * 2;
        if !inside(a) {
            discard;
        }
        let last = vec2<i32>(view.size) - vec2<i32>(1);
        let b = min(a + vec2<i32>(1), last);
        rgb = (texel(a) + texel(vec2<i32>(b.x, a.y)) + texel(vec2<i32>(a.x, b.y)) + texel(b)) * 0.25;
    } else if view.sampling == 3u {
        let q = vec2<i32>(floor(at));
        if !inside(q) {
            discard;
        }
        rgb = texel(q);
    } else {
        // Filling, a point of the photo the frame does not reach takes its nearest pixels.
        let last = vec2<f32>(view.size) - vec2<f32>(0.5);
        let reach = select(at, clamp(at, vec2<f32>(0.5), last), view.fill != 0u);
        if any(reach < vec2<f32>(0.0)) || any(reach >= vec2<f32>(view.size)) {
            discard;
        }
        // Between the four frame pixels round where this one falls.
        let s = reach - 0.5;
        let i = vec2<i32>(floor(s));
        let f = clamp(s - floor(s), vec2<f32>(0.0), vec2<f32>(1.0));
        let b = i + vec2<i32>(1);
        let top = mix(texel(i), texel(vec2<i32>(b.x, i.y)), f.x);
        let bottom = mix(texel(vec2<i32>(i.x, b.y)), texel(b), f.x);
        rgb = mix(top, bottom, f.y);
    }
    return finished(rgb);
}
