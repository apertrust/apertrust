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

// The color equalizer, ported from darktable src/iop/colorequal.c, process(): each
// pixel's hue, saturation and brightness in darktable UCS changed by three curves over
// its hue. Without the guided filter, `main` does everything per pixel. With it, the
// whole-image passes first smooth the chromaticity the hue is read from (darktable's
// _prefilter_chromaticity), then compute the corrections from it and spread the
// saturation and brightness corrections over areas of one chromaticity
// (_guide_with_chromaticity), both 2×2 guided filters over darktable's recursive
// Gaussian, run as the short blur at a σ up to 1.75; `main` then applies the corrections
// it reads. See docs/ports/colorequal.md; `prepare` in src/setup.rs fills the parameters
// and lists the passes.
//
// The scratch buffers are laid out as the whole image at the pipe's scale, or as a
// filter's grid, a float2 or a float a pixel. A pass binds each where its role says
// (bindings 10 to 30); the setup binds the buffer each pass gives that role. A zoomed
// round's area (decision 99) lays its working buffers out as the area's window from
// `corner` on, the whole image `whole`, and `store` copies the area into the three held
// buffers `main` reads, laid out as the whole image.

import bilinear;
import color;
import gaussian;
import pass;

static const uint LUT_SIZE = 512;
// darktable SATSIZE: the saturation weights' table holds 2 · SATSIZE + 1 entries.
static const uint SATSIZE = 4096;
static const float SAT_EFFECT = 2.0;
static const float BRIGHT_EFFECT = 8.0;
static const float FLT_EPSILON = 1.1920928955078125e-07;
// A guard, not darktable's: each input channel bounded at ±10³⁰, so no infinite pixel
// reaches the colour maths; it changes no finite value a photo has.
static const float MAX_INPUT = 1e30;

// The tables' layout (setup.rs, `table`): main's curves, the gamut and the curves'
// derivatives with respect to their red nodes; the corrections pass's curves, then the
// saturation weights; the prefilter's weights alone.
static const uint TABLE_HUE = 0;
static const uint TABLE_SATURATION = LUT_SIZE;
static const uint TABLE_BRIGHTNESS = 2 * LUT_SIZE;
static const uint TABLE_GAMUT = 3 * LUT_SIZE;
static const uint TABLE_RED_HUE = 4 * LUT_SIZE;
static const uint TABLE_RED_SATURATION = 5 * LUT_SIZE;
static const uint TABLE_RED_BRIGHTNESS = 6 * LUT_SIZE;
static const uint TABLE_CORRECTION_WEIGHTS = 3 * LUT_SIZE;

struct ColorEqualParams
{
    // x, y: the scratch's layout, the whole image at the pipe's scale or a zoomed round
    // area's window of it; z, w: the grid a grid pass or a line pass covers, or its window.
    uint4 size;
    // x: a line pass's axis; y: the grid is resized (smaller than the image), or a short
    // blur's radius; z: main applies the guided corrections it reads; w: the filter blurs
    // in place, as darktable's does where its grid is the image (setup.rs,
    // Grid::in_place).
    uint4 mode;
    // The Gaussian's coefficients: a0, a1, a2, a3, then b1, b2, coefp, coefn.
    float4 deriche_a;
    float4 deriche_b;
    // x: sat_shift; y: bright_shift; z: the filter's feathering; w: gradient_amp.
    float4 shifts;
    // x: the white's L*.
    float4 white;
    // The gradient slots' values: the red node of the hue curve in degrees, of the
    // saturation and of the brightness curve, and the white level in EV.
    float4 slots;
    // Working RGB to XYZ D65 and back, by rows.
    float4 rgb_to_xyz_r0;
    float4 rgb_to_xyz_r1;
    float4 rgb_to_xyz_r2;
    float4 xyz_to_rgb_r0;
    float4 xyz_to_rgb_r1;
    float4 xyz_to_rgb_r2;
    // x, y: the whole image at the pipe's scale; z, w: the whole grid.
    uint4 whole;
    // Where the layout starts: x, y in the whole image, z, w in the whole grid; 0 but in
    // a zoomed round's area (decision 99).
    uint4 corner;
    // The area `store` writes, x, y, width and height in the whole image.
    uint4 area;
};

struct Params
{
    PassHeader pass;
    ColorEqualParams ce;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;
[[vk::binding(3, 0)]] StructuredBuffer<float> table;

// The image's chromaticity U*′V*′, prefiltered in place.
[[vk::binding(10, 0)]] RWStructuredBuffer<float2> uv;
// A filter's grid: its chromaticity, then the covariance in two halves (P1, P2), then
// the coefficients a (P1, P2) and b (C1); the guide's correlations in C1 and C2.
[[vk::binding(11, 0)]] RWStructuredBuffer<float2> grid_uv;
[[vk::binding(12, 0)]] RWStructuredBuffer<float2> p1;
[[vk::binding(13, 0)]] RWStructuredBuffer<float2> p2;
[[vk::binding(14, 0)]] RWStructuredBuffer<float2> c1;
[[vk::binding(15, 0)]] RWStructuredBuffer<float2> c2;
// The hue and saturation corrections, and the brightness correction.
[[vk::binding(16, 0)]] RWStructuredBuffer<float2> corrections;
[[vk::binding(20, 0)]] RWStructuredBuffer<float> brightness;
// The saturation weights at sat_shift and bright_shift.
[[vk::binding(17, 0)]] RWStructuredBuffer<float2> weights;
// The saturation, blurred in place, and L*, then the saturation's gradient.
[[vk::binding(18, 0)]] RWStructuredBuffer<float> saturation;
[[vk::binding(19, 0)]] RWStructuredBuffer<float> lightness;
// A line pass's buffer and the one it writes.
[[vk::binding(21, 0)]] RWStructuredBuffer<float2> line2_in;
[[vk::binding(22, 0)]] RWStructuredBuffer<float2> line2_out;
[[vk::binding(23, 0)]] RWStructuredBuffer<float> line1_in;
[[vk::binding(24, 0)]] RWStructuredBuffer<float> line1_out;
// The guide's corrections on its grid: the image's own, or downsampled.
[[vk::binding(25, 0)]] RWStructuredBuffer<float2> grid_corrections;
[[vk::binding(26, 0)]] RWStructuredBuffer<float> grid_brightness;
// A short blur's second and third buffers and the ones it writes, for two or three
// blurred at one σ in one pass.
[[vk::binding(27, 0)]] RWStructuredBuffer<float2> line2_in_b;
[[vk::binding(28, 0)]] RWStructuredBuffer<float2> line2_out_b;
[[vk::binding(29, 0)]] RWStructuredBuffer<float2> line2_in_c;
[[vk::binding(30, 0)]] RWStructuredBuffer<float2> line2_out_c;

float3x3 rgb_to_xyz_of(ColorEqualParams p)
{
    return float3x3(p.rgb_to_xyz_r0.xyz, p.rgb_to_xyz_r1.xyz, p.rgb_to_xyz_r2.xyz);
}

float3x3 xyz_to_rgb_of(ColorEqualParams p)
{
    return float3x3(p.xyz_to_rgb_r0.xyz, p.xyz_to_rgb_r1.xyz, p.xyz_to_rgb_r2.xyz);
}

// The pixel's index in the scratch, laid out as the whole image or an area's window of
// it: the pass's origin plus its coordinates, less the layout's corner, so a tile of an
// export reads and writes its own part (decisions 15 and 99).
uint place(uint3 id, ColorEqualParams p)
{
    return (params.pass.origin_y + id.y - p.corner.y) * p.size.x + params.pass.origin_x + id.x - p.corner.x;
}

// A place `at` of the whole image or grid along one axis, in the layout that starts at
// `corner` and is `size` long, kept inside it: only past an area's reach does a place
// fall outside its window, and nothing read there reaches the area (decision 99).
uint laid(uint at, uint corner, uint size)
{
    return min(max(at, corner) - corner, size - 1);
}

// darktable process() STEP 1 for one pixel: its chromaticity, its lightness L* and its
// saturation, (max - min) / max of its channels.
struct Sample
{
    float2 uv;
    float l_star;
    float saturation;
};

Sample sample_of(float3 rgb_in, ColorEqualParams p)
{
    float3 rgb = clamp(rgb_in, float3(-MAX_INPUT), float3(MAX_INPUT));
    float dmin = min(min(rgb.r, rgb.g), rgb.b);
    float dmax = max(max(rgb.r, rgb.g), rgb.b);
    float delta = dmax - dmin;
    Sample s;
    s.saturation = (dmax > NORM_MIN && delta > NORM_MIN) ? delta / dmax : 0.0;
    float3 xyy = d65_xyz_to_xyy(mul(rgb_to_xyz_of(p), rgb));
    s.uv = xy_to_ucs_uv(xyy.xy);
    s.l_star = y_to_ucs_l_star(xyy.z);
    return s;
}

// darktable lookup_gamut() on the table's entries from `offset`: linear interpolation
// between the two around the hue, wrapping around, with no branch for a hue on an entry,
// whose weight is 0 anyway, since Slang's backward pass recomputes such a branch
// (colour balance rgb's lookup_gamut).
[Differentiable]
float lookup(uint offset, float hue)
{
    float x = float(LUT_SIZE) * (hue + PI) / (2.0 * PI);
    float x_prev = no_diff floor(x);
    uint i = asuint(int(x_prev)) & (LUT_SIZE - 1);
    uint j = (i + 1) & (LUT_SIZE - 1);
    float y = table[offset + i];
    return y + (x - x_prev) * (table[offset + j] - y);
}

// darktable _get_satweight(): the weights' table from `offset` interpolated at a
// saturation.
float satweight(uint offset, float sat)
{
    float isat = float(SATSIZE) * (1.0 + clamp(sat, -1.0, 1.0 - (1.0 / float(SATSIZE))));
    float base = floor(isat);
    uint i = uint(base);
    float w = table[offset + i];
    return w + (isat - base) * (table[offset + i + 1] - w);
}

// darktable dt_UCS_LUV_to_JCH: lightness, chroma and hue from L* and U*′V*′.
[Differentiable]
float3 luv_to_jch(float l_star, float l_white, float2 uv_star)
{
    float m2 = uv_star.x * uv_star.x + uv_star.y * uv_star.y;
    return float3(l_star / l_white,
        15.932993652962535 * pow0(l_star, 0.6523997524738018) * pow0(m2, 0.6007557017508491) / l_white,
        atan2(uv_star.y, uv_star.x));
}

// What the derivative entry points differentiate against, the gradient slots: the red
// node of the hue curve (in degrees), of the saturation curve and of the brightness
// curve, and the white level in EV.
struct Slots : IDifferentiable
{
    float hue_red;
    float saturation_red;
    float brightness_red;
    float white_level;
};

Slots slots_of(ColorEqualParams p)
{
    Slots s;
    s.hue_red = p.slots.x;
    s.saturation_red = p.slots.y;
    s.brightness_red = p.slots.z;
    s.white_level = p.slots.w;
    return s;
}

// A curve's value at the hue from its table at `offset`; with `slots`, as a function of
// its red node's slot `slot`, whose value is `value`, through the table at `derivative`,
// the curve's derivative with respect to that node: the curve is linear in its nodes.
// `main` passes no slots, and the substitution costs nothing there.
[Differentiable]
float curve(uint offset, uint derivative, float hue, float slot, float value, bool slots)
{
    float v = lookup(offset, hue);
    if (slots)
        v = v + lookup(derivative, hue) * (slot - value);
    return v;
}

// The per-pixel function: darktable process() STEP 3's HSB of a pixel of lightness
// `l_star` and chromaticity `uv_star`, its corrections, the guided ones `guided` (hue,
// saturation and brightness) when the mode says, otherwise from the curves at its hue,
// and STEP 5: the corrections applied, the saturation gamut-mapped and the result back
// to working RGB. With `slots`, a function of the gradient slots, `s`.
[Differentiable]
float3 colorequal(no_diff float l_star, no_diff float2 uv_star, no_diff float3 guided, no_diff ColorEqualParams p,
                  no_diff bool slots, Slots s)
{
    float white = p.white.x;
    if (slots)
        white = y_to_ucs_l_star(exp2(s.white_level));
    float3 jch = luv_to_jch(l_star, white, uv_star);
    float3 hsb = ucs_jch_to_hsb(jch);

    // The boosts from the curves at the hue, which reads only the pixel's chromaticity,
    // no slot. They are read whatever the pixel, then chosen: Slang's backward pass
    // recomputes a branch's condition, and where the chroma it recomputes lands on the
    // other side of NORM_MIN, a branch around the reads would read table entries the
    // forward pass never saved.
    float h = hsb.x;
    float hue_curve = curve(TABLE_HUE, TABLE_RED_HUE, h, s.hue_red, p.slots.x, slots);
    float saturation_curve = curve(TABLE_SATURATION, TABLE_RED_SATURATION, h, s.saturation_red, p.slots.y, slots);
    float brightness_curve = curve(TABLE_BRIGHTNESS, TABLE_RED_BRIGHTNESS, h, s.brightness_red, p.slots.z, slots);

    // The guided boosts, or the curves', or none for a neutral grey.
    bool guided_mode = p.mode.z != 0;
    bool chromatic = jch.y > NORM_MIN;
    float hue_correction = guided_mode ? guided.x : (chromatic ? hue_curve : 0.0);
    float saturation_correction = guided_mode ? guided.y : (chromatic ? saturation_curve : 1.0);
    float brightness_correction = guided_mode ? guided.z : (chromatic ? hsb.y * (brightness_curve - 1.0) : 0.0);

    // The hue is an offset, the saturation and brightness gains.
    float hue = hsb.x + hue_correction;
    float sat = max(0.0, hsb.y * (1.0 + SAT_EFFECT * (saturation_correction - 1.0)));
    float bright = max(0.0, hsb.z * (1.0 + BRIGHT_EFFECT * brightness_correction));

    // gamut_map_HSB(): the saturation soft-clipped at constant brightness to the working
    // gamut's boundary at this hue and lightness, the table holding its M².
    float3 mapped = ucs_hsb_to_jch(float3(hue, sat, bright));
    float max_colorfulness = lookup(TABLE_GAMUT, mapped.z);
    float max_chroma = 15.932993652962535 * pow0(mapped.x * white, 0.6523997524738018)
        * pow0(max_colorfulness, 0.6007557017508491) / white;
    float3 boundary = ucs_jch_to_hsb(float3(mapped.x, max_chroma, mapped.z));
    sat = soft_clip(sat, 0.8 * boundary.y, boundary.y);

    // dt_UCS_HSB_to_XYZ, then XYZ D65 to working RGB through D50. The colour library's
    // dt_UCS_JCH_to_xyY takes its white as a constant, so J and C come multiplied by the
    // white and the white is 1: darktable's own products, J · L_white and C · L_white,
    // and the white level's derivative reaches them.
    float3 jch_out = ucs_hsb_to_jch(float3(hue, sat, bright));
    float3 xyz = xyy_to_xyz(ucs_jch_to_xyy(float3(jch_out.x * white, jch_out.y * white, jch_out.z), 1.0));
    return mul(xyz_to_rgb_of(p), xyz);
}

// The per-pixel function's inputs at a pixel: its lightness, and its chromaticity and
// guided corrections, from the scratch when guided.
struct Pixel
{
    float l_star;
    float2 uv_star;
    float3 guided;
};

Pixel pixel_of(float3 rgb, uint k, ColorEqualParams p)
{
    Sample s = sample_of(rgb, p);
    Pixel px;
    px.l_star = s.l_star;
    px.uv_star = s.uv;
    px.guided = float3(0.0, 1.0, 0.0);
    if (p.mode.z != 0)
    {
        px.uv_star = uv[k];
        float2 c = corrections[k];
        px.guided = float3(c.x, c.y, brightness[k]);
    }
    return px;
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    ColorEqualParams p = params.ce;
    uint i = id.y * params.pass.width + id.x;
    float4 pixel = input[i];
    Slots s = slots_of(p);
    uint k = place(id, p);
    float3 rgb = pixel.rgb;
    for (uint r = 0; r < params.pass.repeat; r++)
    {
        Pixel px = pixel_of(rgb, k, p);
        rgb = colorequal(px.l_star, px.uv_star, px.guided, p, false, s);
    }
    output[i] = float4(rgb, pixel.a);
}

// Derivative entry points of `main`, per pixel, over the scratch the forward render left
// (decision 15), in the slots' order: the red node of the hue, saturation and brightness
// curves, then the white level. Exact without the guided filter; with it, `main`'s
// own share with the guided corrections held, for which the cases name no slot
// (docs/ports/colorequal.md, Gradients). They bind what `main` binds but its output.
[[vk::binding(8, 0)]] StructuredBuffer<float4> derivative_in;
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> derivative_out;

// Reverse mode: given dLoss/dOutput, the gradient of the loss with respect to the slots.
[shader("compute")]
[numthreads(16, 16, 1)]
void colorequal_backward(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    ColorEqualParams p = params.ce;
    uint i = id.y * params.pass.width + id.x;
    Pixel px = pixel_of(input[i].rgb, place(id, p), p);
    var s = diffPair(slots_of(p));
    bwd_diff(colorequal)(px.l_star, px.uv_star, px.guided, p, true, s, derivative_in[i].rgb);
    derivative_out[i] = float4(s.d.hue_red, s.d.saturation_red, s.d.brightness_red, s.d.white_level);
}

// Forward mode: given a direction in the slots, the directional derivative of the
// output. Checks the reverse mode.
[shader("compute")]
[numthreads(16, 16, 1)]
void colorequal_forward_diff(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    ColorEqualParams p = params.ce;
    uint i = id.y * params.pass.width + id.x;
    Pixel px = pixel_of(input[i].rgb, place(id, p), p);
    float4 v = derivative_in[i];
    Slots.Differential direction;
    direction.hue_red = v.x;
    direction.saturation_red = v.y;
    direction.brightness_red = v.z;
    direction.white_level = v.w;
    let result = fwd_diff(colorequal)(px.l_star, px.uv_star, px.guided, p, true, diffPair(slots_of(p), direction));
    derivative_out[i] = float4(result.d, 0.0);
}

// STEP 1 with the guided filter: each pixel's chromaticity, saturation and L*, at its
// place in the whole image. In a tile, the tile's part of it.
[shader("compute")]
[numthreads(16, 16, 1)]
void sample(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    ColorEqualParams p = params.ce;
    Sample s = sample_of(input[id.y * params.pass.width + id.x].rgb, p);
    uint k = place(id, p);
    uv[k] = s.uv;
    saturation[k] = s.saturation;
    lightness[k] = s.l_star;
}

// The Gaussian's coefficients from the uniforms.
Deriche deriche_of(ColorEqualParams p)
{
    Deriche d;
    d.a0 = p.deriche_a.x;
    d.a1 = p.deriche_a.y;
    d.a2 = p.deriche_a.z;
    d.a3 = p.deriche_a.w;
    d.b1 = p.deriche_b.x;
    d.b2 = p.deriche_b.y;
    d.coefp = p.deriche_b.z;
    d.coefn = p.deriche_b.w;
    return d;
}

// dt_gaussian_blur()'s walk along one line of `count` values from `start`, `stride`
// apart, of line2_in into line2_out: the causal sums written, then the anticausal ones
// added, each value clamped as dt_gaussian_mean_blur() bounds it.
void walk2(uint start, uint stride, uint count, Deriche d)
{
    float2 low = float2(-MEAN_BLUR_RANGE);
    float2 high = float2(MEAN_BLUR_RANGE);
    float2 xp = clampf(line2_in[start], low, high);
    float2 yb = xp * d.coefp;
    float2 yp = yb;
    for (uint n = 0; n < count; n++)
    {
        uint at = start + n * stride;
        float2 xc = clampf(line2_in[at], low, high);
        float2 yc = causal(d, xc, xp, yp, yb);
        line2_out[at] = yc;
        xp = xc;
        yb = yp;
        yp = yc;
    }
    float2 xn = clampf(line2_in[start + (count - 1) * stride], low, high);
    float2 xa = xn;
    float2 yn = xn * d.coefn;
    float2 ya = yn;
    for (uint n = count; n > 0; n--)
    {
        uint at = start + (n - 1) * stride;
        float2 xc = clampf(line2_in[at], low, high);
        float2 yc = anticausal(d, xn, xa, yn, ya);
        xa = xn;
        xn = xc;
        ya = yn;
        yn = yc;
        line2_out[at] = line2_out[at] + yc;
    }
}

// The same for one channel, line1_in into line1_out.
void walk1(uint start, uint stride, uint count, Deriche d)
{
    float xp = clampf(line1_in[start], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
    float yb = xp * d.coefp;
    float yp = yb;
    for (uint n = 0; n < count; n++)
    {
        uint at = start + n * stride;
        float xc = clampf(line1_in[at], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
        float yc = causal(d, xc, xp, yp, yb);
        line1_out[at] = yc;
        xp = xc;
        yb = yp;
        yp = yc;
    }
    float xn = clampf(line1_in[start + (count - 1) * stride], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
    float xa = xn;
    float yn = xn * d.coefn;
    float ya = yn;
    for (uint n = count; n > 0; n--)
    {
        uint at = start + (n - 1) * stride;
        float xc = clampf(line1_in[at], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
        float yc = anticausal(d, xn, xa, yn, ya);
        xa = xn;
        xn = xc;
        ya = yn;
        yn = yc;
        line1_out[at] = line1_out[at] + yc;
    }
}

// dt_gaussian_blur()'s vertical pass over a grid of size.zw, one invocation per column,
// in rows of 16: the pass's size is 16 × the columns over 16.
[shader("compute")]
[numthreads(16, 16, 1)]
void blur_columns2(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    uint column = id.y * 16 + id.x;
    if (column >= p.size.z)
        return;
    walk2(column, p.size.z, p.size.w, deriche_of(p));
}

// Its horizontal pass, the rows staged through workgroup memory (#702): a row walked by
// one invocation reads addresses a row apart from its neighbours', which the GPU cannot
// coalesce. A workgroup of ROWS_PER_GROUP invocations takes as many rows, CHUNK values
// of each at a time: the chunk loaded across the workgroup, coalesced, each invocation
// walking its own row through it, then stored across the workgroup. The anticausal sweep
// loads the causal sums back to add to them. Each row's sums are walk2()'s, in its order.
// The pass's size is 16 × 16 times the groups, one group a row of the dispatch.
//
// Every invocation walks, an invocation past the last row through the zeros its row of
// the stage holds, which are never stored: guarding the walk by the row, slangc reuses
// one variable for a column of the walk and a count of the chunks, and FXC, Direct3D 12's
// compiler, then takes the chunk loops for varying and refuses their barriers (#2381).
static const uint ROWS_PER_GROUP = 32;
static const uint CHUNK = 16;
// A row of the stage one longer than the chunk, so the walks' reads, a row apart, fall in
// different banks.
static const uint STAGE_STRIDE = CHUNK + 1;
groupshared float2 stage2_in[ROWS_PER_GROUP * STAGE_STRIDE];
groupshared float2 stage2_out[ROWS_PER_GROUP * STAGE_STRIDE];
groupshared float stage1_in[ROWS_PER_GROUP * STAGE_STRIDE];
groupshared float stage1_out[ROWS_PER_GROUP * STAGE_STRIDE];

// The workgroup's rows as the stage holds them: element `k` of invocation `t`'s share of
// a chunk, its row in the workgroup and its column in the chunk.
uint2 staged_at(uint k, uint t)
{
    uint e = k * ROWS_PER_GROUP + t;
    return uint2(e / CHUNK, e % CHUNK);
}

[shader("compute")]
[numthreads(32, 1, 1)]
void blur_rows2(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    ColorEqualParams p = params.ce;
    Deriche d = deriche_of(p);
    uint width = p.size.z;
    uint rows = p.size.w;
    uint t = local.x;
    uint first_row = group.y * ROWS_PER_GROUP;
    uint chunks = (width + CHUNK - 1) / CHUNK;
    float2 low = float2(-MEAN_BLUR_RANGE);
    float2 high = float2(MEAN_BLUR_RANGE);

    // The causal sweep, chunk by chunk from the start.
    float2 xp = float2(0.0);
    float2 yb = float2(0.0);
    float2 yp = float2(0.0);
    for (uint chunk = 0; chunk < chunks; chunk++)
    {
        uint c0 = chunk * CHUNK;
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            float2 v = float2(0.0);
            if (row < rows && c0 + rc.y < width)
                v = line2_in[row * width + c0 + rc.y];
            stage2_in[rc.x * STAGE_STRIDE + rc.y] = v;
            stage2_out[rc.x * STAGE_STRIDE + rc.y] = float2(0.0);
        }
        GroupMemoryBarrierWithGroupSync();
        for (uint c = 0; c < min(CHUNK, width - c0); c++)
        {
            float2 xc = clampf(stage2_in[t * STAGE_STRIDE + c], low, high);
            if (chunk == 0 && c == 0)
            {
                xp = xc;
                yb = xp * d.coefp;
                yp = yb;
            }
            float2 yc = causal(d, xc, xp, yp, yb);
            stage2_out[t * STAGE_STRIDE + c] = yc;
            xp = xc;
            yb = yp;
            yp = yc;
        }
        GroupMemoryBarrierWithGroupSync();
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            if (row < rows && c0 + rc.y < width)
                line2_out[row * width + c0 + rc.y] = stage2_out[rc.x * STAGE_STRIDE + rc.y];
        }
        GroupMemoryBarrierWithGroupSync();
    }

    // The anticausal sweep, chunk by chunk from the end, added to the causal sums.
    float2 xn = float2(0.0);
    float2 xa = float2(0.0);
    float2 yn = float2(0.0);
    float2 ya = float2(0.0);
    for (uint left = chunks; left > 0; left--)
    {
        uint c0 = (left - 1) * CHUNK;
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            float2 v = float2(0.0);
            float2 o = float2(0.0);
            if (row < rows && c0 + rc.y < width)
            {
                v = line2_in[row * width + c0 + rc.y];
                o = line2_out[row * width + c0 + rc.y];
            }
            stage2_in[rc.x * STAGE_STRIDE + rc.y] = v;
            stage2_out[rc.x * STAGE_STRIDE + rc.y] = o;
        }
        GroupMemoryBarrierWithGroupSync();
        uint n_end = min(CHUNK, width - c0);
        for (uint n = n_end; n > 0; n--)
        {
            uint c = n - 1;
            float2 xc = clampf(stage2_in[t * STAGE_STRIDE + c], low, high);
            if (left == chunks && n == n_end)
            {
                xn = xc;
                xa = xn;
                yn = xn * d.coefn;
                ya = yn;
            }
            float2 yc = anticausal(d, xn, xa, yn, ya);
            xa = xn;
            xn = xc;
            ya = yn;
            yn = yc;
            stage2_out[t * STAGE_STRIDE + c] = stage2_out[t * STAGE_STRIDE + c] + yc;
        }
        GroupMemoryBarrierWithGroupSync();
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            if (row < rows && c0 + rc.y < width)
                line2_out[row * width + c0 + rc.y] = stage2_out[rc.x * STAGE_STRIDE + rc.y];
        }
        GroupMemoryBarrierWithGroupSync();
    }
}

// The same for one channel, line1_in into line1_out: walk1()'s sums.
[shader("compute")]
[numthreads(32, 1, 1)]
void blur_rows1(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    ColorEqualParams p = params.ce;
    Deriche d = deriche_of(p);
    uint width = p.size.z;
    uint rows = p.size.w;
    uint t = local.x;
    uint first_row = group.y * ROWS_PER_GROUP;
    uint chunks = (width + CHUNK - 1) / CHUNK;

    float xp = 0.0;
    float yb = 0.0;
    float yp = 0.0;
    for (uint chunk = 0; chunk < chunks; chunk++)
    {
        uint c0 = chunk * CHUNK;
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            float v = 0.0;
            if (row < rows && c0 + rc.y < width)
                v = line1_in[row * width + c0 + rc.y];
            stage1_in[rc.x * STAGE_STRIDE + rc.y] = v;
            stage1_out[rc.x * STAGE_STRIDE + rc.y] = 0.0;
        }
        GroupMemoryBarrierWithGroupSync();
        for (uint c = 0; c < min(CHUNK, width - c0); c++)
        {
            float xc = clampf(stage1_in[t * STAGE_STRIDE + c], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
            if (chunk == 0 && c == 0)
            {
                xp = xc;
                yb = xp * d.coefp;
                yp = yb;
            }
            float yc = causal(d, xc, xp, yp, yb);
            stage1_out[t * STAGE_STRIDE + c] = yc;
            xp = xc;
            yb = yp;
            yp = yc;
        }
        GroupMemoryBarrierWithGroupSync();
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            if (row < rows && c0 + rc.y < width)
                line1_out[row * width + c0 + rc.y] = stage1_out[rc.x * STAGE_STRIDE + rc.y];
        }
        GroupMemoryBarrierWithGroupSync();
    }

    float xn = 0.0;
    float xa = 0.0;
    float yn = 0.0;
    float ya = 0.0;
    for (uint left = chunks; left > 0; left--)
    {
        uint c0 = (left - 1) * CHUNK;
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            float v = 0.0;
            float o = 0.0;
            if (row < rows && c0 + rc.y < width)
            {
                v = line1_in[row * width + c0 + rc.y];
                o = line1_out[row * width + c0 + rc.y];
            }
            stage1_in[rc.x * STAGE_STRIDE + rc.y] = v;
            stage1_out[rc.x * STAGE_STRIDE + rc.y] = o;
        }
        GroupMemoryBarrierWithGroupSync();
        uint n_end = min(CHUNK, width - c0);
        for (uint n = n_end; n > 0; n--)
        {
            uint c = n - 1;
            float xc = clampf(stage1_in[t * STAGE_STRIDE + c], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
            if (left == chunks && n == n_end)
            {
                xn = xc;
                xa = xn;
                yn = xn * d.coefn;
                ya = yn;
            }
            float yc = anticausal(d, xn, xa, yn, ya);
            xa = xn;
            xn = xc;
            ya = yn;
            yn = yc;
            stage1_out[t * STAGE_STRIDE + c] = stage1_out[t * STAGE_STRIDE + c] + yc;
        }
        GroupMemoryBarrierWithGroupSync();
        for (uint k = 0; k < CHUNK; k++)
        {
            uint2 rc = staged_at(k, t);
            uint row = first_row + rc.x;
            if (row < rows && c0 + rc.y < width)
                line1_out[row * width + c0 + rc.y] = stage1_out[rc.x * STAGE_STRIDE + rc.y];
        }
        GroupMemoryBarrierWithGroupSync();
    }
}

[shader("compute")]
[numthreads(16, 16, 1)]
void blur_columns1(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    uint column = id.y * 16 + id.x;
    if (column >= p.size.z)
        return;
    walk1(column, p.size.z, p.size.w, deriche_of(p));
}


// The short blur: dt_gaussian_blur() for σ up to 1.75 as the recursion's own impulse
// response, cut where the weight left on both sides is below 1e-7
// (apertrust_color::gaussian::short_blur_weights), `table[0]` the centre's weight and
// `table[k]` the weight at ±k, radius mode.y, over a grid of size.zw. Each line is clamped
// to its edge pixel, as the recursion starts each line as if its edge pixel repeated for
// ever, and each value to ±MEAN_BLUR_RANGE as it is read; the tails are summed first, the
// smallest weights, then the centre. It reads one buffer and writes another, which
// setup.rs takes from the buffers free at that pass. Up to a radius of
// SHORT_TILE_MAX_RADIUS, one pass of 16 × 16 tiles (short_tile*); beyond it, a pass down
// the columns into the free buffer and one along the rows back (short_columns*,
// short_rows*), in workgroups 64 wide and 4 high, so that each read covers 64 neighbours
// in a row, setup.rs sizing their dispatch for that. The *x2 and *x3 entry points blur two
// and three float2 buffers of one σ in one pass, the second and third through line2_*_b
// and line2_*_c.

// The short blur along one line of `line` at its value `n`: the line starts at `base`,
// its values `step` apart, `len` of them.
float2 short_line2(RWStructuredBuffer<float2> line, uint base, uint step, uint n, uint len, uint radius)
{
    float2 low = float2(-MEAN_BLUR_RANGE);
    float2 high = float2(MEAN_BLUR_RANGE);
    float2 sum = float2(0.0);
    for (uint k = radius; k > 0; k--)
    {
        uint before = n >= k ? n - k : 0;
        uint after = min(n + k, len - 1);
        sum = sum + table[k] * (clampf(line[base + before * step], low, high) + clampf(line[base + after * step], low, high));
    }
    return sum + table[0] * clampf(line[base + n * step], low, high);
}

float short_line1(RWStructuredBuffer<float> line, uint base, uint step, uint n, uint len, uint radius)
{
    float sum = 0.0;
    for (uint k = radius; k > 0; k--)
    {
        uint before = n >= k ? n - k : 0;
        uint after = min(n + k, len - 1);
        float a = clampf(line[base + before * step], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
        float b = clampf(line[base + after * step], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
        sum = sum + table[k] * (a + b);
    }
    return sum + table[0] * clampf(line[base + n * step], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
}

// Down the column, and along the row, through the grid's value `at`.
float2 short_column2(RWStructuredBuffer<float2> line, uint2 at, ColorEqualParams p)
{
    return short_line2(line, at.x, p.size.z, at.y, p.size.w, p.mode.y);
}

float2 short_row2(RWStructuredBuffer<float2> line, uint2 at, ColorEqualParams p)
{
    return short_line2(line, at.y * p.size.z, 1, at.x, p.size.z, p.mode.y);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_columns2(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    line2_out[id.y * p.size.z + id.x] = short_column2(line2_in, id.xy, p);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_rows2(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    line2_out[id.y * p.size.z + id.x] = short_row2(line2_in, id.xy, p);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_columns2x2(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint at = id.y * p.size.z + id.x;
    line2_out[at] = short_column2(line2_in, id.xy, p);
    line2_out_b[at] = short_column2(line2_in_b, id.xy, p);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_rows2x2(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint at = id.y * p.size.z + id.x;
    line2_out[at] = short_row2(line2_in, id.xy, p);
    line2_out_b[at] = short_row2(line2_in_b, id.xy, p);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_columns2x3(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint at = id.y * p.size.z + id.x;
    line2_out[at] = short_column2(line2_in, id.xy, p);
    line2_out_b[at] = short_column2(line2_in_b, id.xy, p);
    line2_out_c[at] = short_column2(line2_in_c, id.xy, p);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_rows2x3(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint at = id.y * p.size.z + id.x;
    line2_out[at] = short_row2(line2_in, id.xy, p);
    line2_out_b[at] = short_row2(line2_in_b, id.xy, p);
    line2_out_c[at] = short_row2(line2_in_c, id.xy, p);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_columns1(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    line1_out[id.y * p.size.z + id.x] = short_line1(line1_in, id.x, p.size.z, id.y, p.size.w, p.mode.y);
}

[shader("compute")]
[numthreads(64, 4, 1)]
void short_rows1(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    line1_out[id.y * p.size.z + id.x] = short_line1(line1_in, id.y * p.size.z, 1, id.x, p.size.z, p.mode.y);
}

// The short blur in one pass of a 16 × 16 tile of the grid, from one buffer into
// another: first down the columns, for the tile's 16 rows and its columns widened by the
// radius on both sides, into the stage in workgroup memory, those widened columns clamped
// to the grid's edge as the rows pass reads them; then along the stage's rows. The
// columns are computed again for each tile's halo, so it is faster than the two passes at
// small radii only, and setup.rs takes it up to a radius of SHORT_TILE_MAX_RADIUS, which
// sizes the stage.
static const uint SHORT_TILE = 16;
static const uint SHORT_TILE_MAX_RADIUS = 4;
static const uint SHORT_STAGE = SHORT_TILE * (SHORT_TILE + 2 * SHORT_TILE_MAX_RADIUS);
groupshared float2 short_stage2[SHORT_STAGE];
groupshared float short_stage1[SHORT_STAGE];

// Where invocation `t`'s `e`th share of the stage reads the grid, its rows SHORT_TILE +
// 2 · radius apart, for the tile at `origin`; `inside` false past the tile's rows, where
// the stage is never read.
struct StageAt
{
    uint2 at;
    bool inside;
};

StageAt stage_at(uint e, uint2 origin, ColorEqualParams p)
{
    uint radius = p.mode.y;
    uint span = SHORT_TILE + 2 * radius;
    uint row = e / span;
    uint c = e - row * span;
    StageAt s;
    s.inside = e < SHORT_TILE * span;
    s.at = uint2(uint(clamp(int(origin.x + c) - int(radius), 0, int(p.size.z) - 1)), min(origin.y + row, p.size.w - 1));
    return s;
}

// The columns' short blur of `line` into the stage: every element written, those past
// the tile's rows with 0, so the stage holds nothing another workgroup left (decision 80).
void stage_columns2(RWStructuredBuffer<float2> line, uint2 origin, uint t, ColorEqualParams p)
{
    for (uint e = t; e < SHORT_STAGE; e += SHORT_TILE * SHORT_TILE)
    {
        StageAt s = stage_at(e, origin, p);
        float2 v = float2(0.0);
        if (s.inside)
            v = short_column2(line, s.at, p);
        short_stage2[e] = v;
    }
}

void stage_columns1(RWStructuredBuffer<float> line, uint2 origin, uint t, ColorEqualParams p)
{
    for (uint e = t; e < SHORT_STAGE; e += SHORT_TILE * SHORT_TILE)
    {
        StageAt s = stage_at(e, origin, p);
        float v = 0.0;
        if (s.inside)
            v = short_line1(line, s.at.x, p.size.z, s.at.y, p.size.w, p.mode.y);
        short_stage1[e] = v;
    }
}

// The rows' short blur of the stage at the tile's value `local`.
float2 stage_row2(uint2 local, uint radius)
{
    uint centre = local.y * (SHORT_TILE + 2 * radius) + local.x + radius;
    float2 low = float2(-MEAN_BLUR_RANGE);
    float2 high = float2(MEAN_BLUR_RANGE);
    float2 sum = float2(0.0);
    for (uint k = radius; k > 0; k--)
        sum = sum + table[k] * (clampf(short_stage2[centre - k], low, high) + clampf(short_stage2[centre + k], low, high));
    return sum + table[0] * clampf(short_stage2[centre], low, high);
}

float stage_row1(uint2 local, uint radius)
{
    uint centre = local.y * (SHORT_TILE + 2 * radius) + local.x + radius;
    float sum = 0.0;
    for (uint k = radius; k > 0; k--)
    {
        float a = clampf(short_stage1[centre - k], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
        float b = clampf(short_stage1[centre + k], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
        sum = sum + table[k] * (a + b);
    }
    return sum + table[0] * clampf(short_stage1[centre], -MEAN_BLUR_RANGE, MEAN_BLUR_RANGE);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void short_tile2(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    ColorEqualParams p = params.ce;
    uint2 origin = group.xy * SHORT_TILE;
    uint2 at = origin + local.xy;
    stage_columns2(line2_in, origin, local.y * SHORT_TILE + local.x, p);
    GroupMemoryBarrierWithGroupSync();
    if (at.x < p.size.z && at.y < p.size.w)
        line2_out[at.y * p.size.z + at.x] = stage_row2(local.xy, p.mode.y);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void short_tile2x2(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    ColorEqualParams p = params.ce;
    uint2 origin = group.xy * SHORT_TILE;
    uint t = local.y * SHORT_TILE + local.x;
    uint2 at = origin + local.xy;
    bool inside = at.x < p.size.z && at.y < p.size.w;
    uint k = at.y * p.size.z + at.x;

    stage_columns2(line2_in, origin, t, p);
    GroupMemoryBarrierWithGroupSync();
    if (inside)
        line2_out[k] = stage_row2(local.xy, p.mode.y);
    GroupMemoryBarrierWithGroupSync();

    stage_columns2(line2_in_b, origin, t, p);
    GroupMemoryBarrierWithGroupSync();
    if (inside)
        line2_out_b[k] = stage_row2(local.xy, p.mode.y);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void short_tile2x3(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    ColorEqualParams p = params.ce;
    uint2 origin = group.xy * SHORT_TILE;
    uint t = local.y * SHORT_TILE + local.x;
    uint2 at = origin + local.xy;
    bool inside = at.x < p.size.z && at.y < p.size.w;
    uint k = at.y * p.size.z + at.x;

    stage_columns2(line2_in, origin, t, p);
    GroupMemoryBarrierWithGroupSync();
    if (inside)
        line2_out[k] = stage_row2(local.xy, p.mode.y);
    GroupMemoryBarrierWithGroupSync();

    stage_columns2(line2_in_b, origin, t, p);
    GroupMemoryBarrierWithGroupSync();
    if (inside)
        line2_out_b[k] = stage_row2(local.xy, p.mode.y);
    GroupMemoryBarrierWithGroupSync();

    stage_columns2(line2_in_c, origin, t, p);
    GroupMemoryBarrierWithGroupSync();
    if (inside)
        line2_out_c[k] = stage_row2(local.xy, p.mode.y);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void short_tile1(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    ColorEqualParams p = params.ce;
    uint2 origin = group.xy * SHORT_TILE;
    uint2 at = origin + local.xy;
    stage_columns1(line1_in, origin, local.y * SHORT_TILE + local.x, p);
    GroupMemoryBarrierWithGroupSync();
    if (at.x < p.size.z && at.y < p.size.w)
        line1_out[at.y * p.size.z + at.x] = stage_row1(local.xy, p.mode.y);
}

// The image's chromaticity at a cell of the grid: itself where the grid is the image,
// otherwise sampled by interpolate_bilinear().
float2 uv_on_grid(uint2 at, ColorEqualParams p)
{
    uint w = p.size.x;
    if (p.mode.y == 0)
        return uv[at.y * w + at.x];
    Taps t = bilinear(at + p.corner.zw, p.whole.xy, p.whole.zw);
    uint x_prev = laid(t.x_prev, p.corner.x, p.size.x);
    uint x_next = laid(t.x_next, p.corner.x, p.size.x);
    uint y_prev = laid(t.y_prev, p.corner.y, p.size.y) * w;
    uint y_next = laid(t.y_next, p.corner.y, p.size.y) * w;
    return interpolate(t, uv[y_prev + x_prev], uv[y_prev + x_next], uv[y_next + x_prev], uv[y_next + x_next]);
}

// A filter's coefficients a and b at a pixel of the image: the grid's own where it is
// the image, otherwise upsampled by interpolate_bilinear(), each channel as darktable's
// four-channel a and two-channel b.
struct Coefficients
{
    float4 a;
    float2 b;
};

Coefficients coefficients_at(uint2 at, uint k, ColorEqualParams p)
{
    Coefficients c;
    if (p.mode.y == 0)
    {
        c.a = float4(p1[k], p2[k]);
        c.b = c1[k];
        return c;
    }
    uint w = p.size.z;
    Taps t = bilinear(at + p.corner.xy, p.whole.zw, p.whole.xy);
    uint x_prev = laid(t.x_prev, p.corner.z, p.size.z);
    uint x_next = laid(t.x_next, p.corner.z, p.size.z);
    uint y_prev = laid(t.y_prev, p.corner.w, p.size.w) * w;
    uint y_next = laid(t.y_next, p.corner.w, p.size.w) * w;
    uint nw = y_prev + x_prev;
    uint ne = y_prev + x_next;
    uint sw = y_next + x_prev;
    uint se = y_next + x_next;
    c.a = float4(interpolate(t, p1[nw], p1[ne], p1[sw], p1[se]), interpolate(t, p2[nw], p2[ne], p2[sw], p2[se]));
    c.b = interpolate(t, c1[nw], c1[ne], c1[sw], c1[se]);
    return c;
}

// The 2×2 inverse of the regularised covariance `sigma`, or 0 where its determinant is
// within 4 FLT_EPSILON of 0, as darktable leaves a singular matrix's coefficients.
float4 inverse_of(float4 sigma, out bool invertible)
{
    float det = sigma.x * sigma.w - sigma.y * sigma.z;
    invertible = abs(det) > 4.0 * FLT_EPSILON;
    if (!invertible)
        return float4(0.0);
    return float4(sigma.w / det, -sigma.y / det, -sigma.z / det, sigma.x / det);
}

// _prefilter_chromaticity()'s start, on its grid: the chromaticity (downsampled, or the
// image's own) and its products, the covariance before its average (_init_covariance).
[shader("compute")]
[numthreads(16, 16, 1)]
void prefilter_init(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint d = id.y * p.size.z + id.x;
    float2 v = uv_on_grid(id.xy, p);
    grid_uv[d] = v;
    p1[d] = float2(v.x * v.x, v.x * v.y);
    p2[d] = float2(v.x * v.y, v.y * v.y);
}

// _finish_covariance() and _prepare_prefilter() on the blurred grid: the covariance,
// then a and b with U′ = a0 U + a1 V + b0 and V′ = a2 U + a3 V + b1.
[shader("compute")]
[numthreads(16, 16, 1)]
void prefilter_coefficients(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint d = id.y * p.size.z + id.x;
    float2 m = grid_uv[d];
    float2 q1 = p1[d];
    float2 q2 = p2[d];
    float4 cov = float4(q1.x - m.x * m.x, q1.y - m.x * m.y, q2.x - m.x * m.y, q2.y - m.y * m.y);
    float eps = p.shifts.z;
    bool invertible;
    float4 inv = inverse_of(float4(cov.x + eps, cov.y, cov.z, cov.w + eps), invertible);
    float4 a = float4(0.0);
    if (invertible)
        a = float4(cov.x * inv.x + cov.y * inv.y, cov.x * inv.z + cov.y * inv.w, cov.z * inv.x + cov.w * inv.y,
            cov.z * inv.z + cov.w * inv.w);
    p1[d] = a.xy;
    p2[d] = a.zw;
    c1[d] = float2(m.x - a.x * m.x - a.y * m.y, m.y - a.z * m.x - a.w * m.y);
}

// _apply_prefilter(): each pixel's chromaticity mixed towards the filter's by its
// saturation's weight, so chroma does not blur into achromatic areas. The chromaticity
// it filters is its blur where the filter blurs in place, as darktable's in-place blur
// leaves it, otherwise the image's.
[shader("compute")]
[numthreads(16, 16, 1)]
void prefilter_apply(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.x || id.y >= p.size.y)
        return;
    uint k = id.y * p.size.x + id.x;
    float2 base = p.mode.w != 0 ? grid_uv[k] : uv[k];
    Coefficients c = coefficients_at(id.xy, k, p);
    float2 cv = float2(c.a.x * base.x + c.a.y * base.y + c.b.x, c.a.z * base.x + c.a.w * base.y + c.b.y);
    float w = satweight(0, saturation[k] - p.shifts.x);
    uv[k] = w * (cv - base) + base;
}

// darktable's scharr_gradient() of the blurred saturation around (row, col) of the whole
// image, its neighbours clamped to the image, which they always are but on an image under
// three pixels across or down, where darktable reads outside it.
float scharr_at(int row, int col, ColorEqualParams p)
{
    int w = int(p.whole.x);
    int h = int(p.whole.y);
    uint stride = p.size.x;
    uint up = laid(uint(clamp(row - 1, 0, h - 1)), p.corner.y, p.size.y) * stride;
    uint mid = laid(uint(clamp(row, 0, h - 1)), p.corner.y, p.size.y) * stride;
    uint down = laid(uint(clamp(row + 1, 0, h - 1)), p.corner.y, p.size.y) * stride;
    uint left = laid(uint(clamp(col - 1, 0, w - 1)), p.corner.x, p.size.x);
    uint centre = laid(uint(clamp(col, 0, w - 1)), p.corner.x, p.size.x);
    uint right = laid(uint(clamp(col + 1, 0, w - 1)), p.corner.x, p.size.x);
    float nw = saturation[up + left];
    float n = saturation[up + centre];
    float ne = saturation[up + right];
    float west = saturation[mid + left];
    float east = saturation[mid + right];
    float sw = saturation[down + left];
    float s = saturation[down + centre];
    float se = saturation[down + right];
    float gx = 47.0 / 255.0 * (nw - ne + sw - se) + 162.0 / 255.0 * (west - east);
    float gy = 47.0 / 255.0 * (nw - sw + ne - se) + 162.0 / 255.0 * (n - s);
    return sqrt(gx * gx + gy * gy);
}

// process() STEP 3 with the guided filter, before the guide: each pixel's HSB from the
// prefiltered chromaticity, its saturation's gradient in place of its L*, its
// corrections from the curves, and its saturation's weights for the guide.
[shader("compute")]
[numthreads(16, 16, 1)]
void corrections_pass(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.x || id.y >= p.size.y)
        return;
    uint k = id.y * p.size.x + id.x;
    float3 jch = luv_to_jch(lightness[k], p.white.x, uv[k]);
    float3 hsb = ucs_jch_to_hsb(jch);

    int vrow = min(int(p.whole.y) - 2, max(1, int(id.y + p.corner.y)));
    int vcol = min(int(p.whole.x) - 2, max(1, int(id.x + p.corner.x)));
    float gradient = max(0.0, scharr_at(vrow, vcol, p) - 0.02);
    lightness[k] = p.shifts.w * (gradient * gradient);

    float2 c = float2(0.0, 1.0);
    float b = 0.0;
    if (jch.y > NORM_MIN)
    {
        c = float2(lookup(TABLE_HUE, hsb.x), lookup(TABLE_SATURATION, hsb.x));
        b = hsb.y * (lookup(TABLE_BRIGHTNESS, hsb.x) - 1.0);
    }
    corrections[k] = c;
    brightness[k] = b;
    float sat = saturation[k];
    weights[k] = float2(satweight(TABLE_CORRECTION_WEIGHTS, sat - p.shifts.x),
        satweight(TABLE_CORRECTION_WEIGHTS, sat - p.shifts.y));
}

// _guide_with_chromaticity()'s downsampling of the corrections onto its grid, or their
// copy where a smaller view's grid is the image but the export's is not.
[shader("compute")]
[numthreads(16, 16, 1)]
void guide_downsample(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint d = id.y * p.size.z + id.x;
    if (p.mode.y == 0)
    {
        grid_corrections[d] = corrections[d];
        grid_brightness[d] = brightness[d];
        return;
    }
    uint w = p.size.x;
    Taps t = bilinear(id.xy + p.corner.zw, p.whole.xy, p.whole.zw);
    uint x_prev = laid(t.x_prev, p.corner.x, p.size.x);
    uint x_next = laid(t.x_next, p.corner.x, p.size.x);
    uint y_prev = laid(t.y_prev, p.corner.y, p.size.y) * w;
    uint y_next = laid(t.y_next, p.corner.y, p.size.y) * w;
    uint nw = y_prev + x_prev;
    uint ne = y_prev + x_next;
    uint sw = y_next + x_prev;
    uint se = y_next + x_next;
    grid_corrections[d] = interpolate(t, corrections[nw], corrections[ne], corrections[sw], corrections[se]);
    grid_brightness[d] = interpolate(t, brightness[nw], brightness[ne], brightness[sw], brightness[se]);
}

// The guide's start on its grid: the chromaticity, its covariance's products and its
// correlations with the saturation and brightness corrections, before their averages.
[shader("compute")]
[numthreads(16, 16, 1)]
void guide_init(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint d = id.y * p.size.z + id.x;
    float2 u = uv_on_grid(id.xy, p);
    float c = grid_corrections[d].y;
    float b = grid_brightness[d];
    grid_uv[d] = u;
    p1[d] = float2(u.x * u.x, u.x * u.y);
    p2[d] = float2(u.x * u.y, u.y * u.y);
    c1[d] = float2(u.x * c, u.y * c);
    c2[d] = float2(u.x * b, u.y * b);
}

// The guide's coefficients on the blurred grid: the covariance and the correlations
// finished, then a and b with saturation′ = a0 U + a1 V + b0 and
// brightness′ = a2 U + a3 V + b1.
[shader("compute")]
[numthreads(16, 16, 1)]
void guide_coefficients(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.z || id.y >= p.size.w)
        return;
    uint d = id.y * p.size.z + id.x;
    float2 m = grid_uv[d];
    float mc = grid_corrections[d].y;
    float mb = grid_brightness[d];
    float2 q1 = p1[d];
    float2 q2 = p2[d];
    float2 r1 = c1[d];
    float2 r2 = c2[d];
    float4 cov = float4(q1.x - m.x * m.x, q1.y - m.x * m.y, q2.x - m.x * m.y, q2.y - m.y * m.y);
    float4 corr = float4(r1.x - m.x * mc, r1.y - m.y * mc, r2.x - m.x * mb, r2.y - m.y * mb);
    float eps = p.shifts.z;
    bool invertible;
    float4 inv = inverse_of(float4(cov.x + eps, cov.y, cov.z, cov.w + eps), invertible);
    float4 a = float4(0.0);
    if (invertible)
        a = float4(corr.x * inv.x + corr.y * inv.y, corr.x * inv.z + corr.y * inv.w, corr.z * inv.x + corr.w * inv.y,
            corr.z * inv.z + corr.w * inv.w);
    p1[d] = a.xy;
    p2[d] = a.zw;
    c1[d] = float2(mc - a.x * m.x - a.y * m.y, mb - a.z * m.x - a.w * m.y);
}

// The guide applied: the saturation correction re-expressed from the chromaticity and
// weighted by the saturation, the brightness correction likewise and held off sharp
// saturation edges. The hue correction stays: blurred where the filter blurs in place,
// as darktable's in-place blur leaves it.
[shader("compute")]
[numthreads(16, 16, 1)]
void guide_apply(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.size.x || id.y >= p.size.y)
        return;
    uint k = id.y * p.size.x + id.x;
    float2 base = grid_uv[k];
    Coefficients c = coefficients_at(id.xy, k, p);
    float2 cv = float2(c.a.x * base.x + c.a.y * base.y + c.b.x, c.a.z * base.x + c.a.w * base.y + c.b.y);
    float2 w = weights[k];
    corrections[k] = float2(corrections[k].x, 1.0 + (cv.x - 1.0) * w.x);
    float gradient_weight = 1.0 - clamp(lightness[k], 0.0, 1.0);
    brightness[k] = cv.y * gradient_weight * w.y;
}

// A zoomed round's area (decision 99): the three results `main` reads, the prefiltered
// chromaticity, the corrections and the brightness correction, copied from the area's
// window, where its passes left them, to their places in the whole image's layout of the
// buffers the detail holds, the area alone.
[shader("compute")]
[numthreads(16, 16, 1)]
void store(uint3 id: SV_DispatchThreadID)
{
    ColorEqualParams p = params.ce;
    if (id.x >= p.area.z || id.y >= p.area.w)
        return;
    uint2 at = p.area.xy + id.xy;
    uint k = (at.y - p.corner.y) * p.size.x + at.x - p.corner.x;
    uint held = at.y * p.whole.x + at.x;
    line2_out[held] = line2_in[k];
    line2_out_b[held] = line2_in_b[k];
    line1_out[held] = line1_in[k];
}
