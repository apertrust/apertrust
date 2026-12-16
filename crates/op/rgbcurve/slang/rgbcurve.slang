// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/rgbcurve.c)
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

// RGB curve, ported from darktable src/iop/rgbcurve.c, process(). See
// docs/ports/rgbcurve.md; the setup, computed once per image on the CPU, is `prepare` in
// src/setup.rs. darktable samples each curve into a 16-bit table of 65536 entries; this
// kernel evaluates the cubic darktable samples, from the knots and the tangents its
// interpolation gives them.

import color;
import pass;

static const uint MAX_NODES = 20;
// darktable's curve_autoscale: each channel its own curve.
static const uint INDEPENDENT = 1;
// What a gradient slot stands for.
static const uint KIND_X = 0;
static const uint KIND_Y = 1;
static const uint KIND_TANGENT = 2;
static const uint KIND_END_VALUE = 3;
static const uint KIND_END_POWER = 4;

struct RgbCurveParams
{
    // The Y row of working RGB to XYZ D50, for the luminance norm.
    float4 luminance;
    // Knots per curve: red, or the linked curve, then green and blue.
    uint4 count;
    // Past its last knot, curve c is end_value[c] · (v / x_last)^end_power[c].
    float4 end_value;
    float4 end_power;
    // darktable's curve_autoscale and preserve_colors (RGB_NORM_*).
    uint autoscale;
    uint preserve_colors;
    uint pad0;
    uint pad1;
    // The four values the derivative entry points differentiate against: per slot, a
    // curve, a knot (0 for the end value and power) and a KIND_*.
    uint4 gradient_curve;
    uint4 gradient_node;
    uint4 gradient_kind;
    // What only the readouts read: the input's size, their pass header holding their
    // invocations; whether they count on middle grey compensated axes; and the linear
    // value of white those axes divide by. 0 in main's.
    uint input_width;
    uint input_height;
    uint compensate;
    float white;
};

struct Params
{
    PassHeader pass;
    RgbCurveParams rgb_curve;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;
// Per curve, MAX_NODES knots (x, y, tangent, 0) in linear values, the tangent dy/dx.
[[vk::binding(3, 0)]] StructuredBuffer<float4> knots;

// Where a value meets a curve. It is found before the differentiable part, so the
// derivative passes get the segment and the side as arguments rather than recomputing
// the comparisons that chose them, which on Metal need not repeat bit for bit.
struct Point
{
    uint curve;
    // The segment from knot `segment` to the next that the value falls in.
    uint segment;
    // 1 below the curve's first knot, where it is flat at that knot's y.
    uint below;
    // 1 at or past the curve's last knot, where the extrapolation takes over.
    uint above;
    float v;
};

// darktable's segment search (catmull_rom_val, spline_cubic_val): the first segment
// whose right knot lies above v, or the last.
Point locate(uint curve, float v, RgbCurveParams p)
{
    uint n = p.count[curve];
    uint base = curve * MAX_NODES;
    uint segment = n - 2;
    for (uint k = 0; k + 2 < n; k++)
    {
        if (v < knots[base + k + 1].x)
        {
            segment = k;
            break;
        }
    }
    Point point;
    point.curve = curve;
    point.segment = segment;
    point.below = v < knots[base].x ? 1 : 0;
    point.above = v >= knots[base + n - 1].x ? 1 : 0;
    point.v = v;
    return point;
}

// How a pixel meets the curves (darktable process()).
static const uint CHANNELS = 0;  // each channel through its curve
static const uint RATIO = 1;     // every channel scaled by the curve of a norm, over the norm
static const uint UNCHANGED = 2; // a norm of 0 or less: the pixel as it is

struct Lookup
{
    uint mode;
    Point r;
    Point g;
    Point b;
};

Lookup locate_pixel(float3 rgb, RgbCurveParams p)
{
    Lookup l;
    if (p.autoscale == INDEPENDENT)
    {
        l.mode = CHANNELS;
        l.r = locate(0, rgb.x, p);
        l.g = locate(1, rgb.y, p);
        l.b = locate(2, rgb.z, p);
    }
    else if (p.preserve_colors == RGB_NORM_NONE)
    {
        l.mode = CHANNELS;
        l.r = locate(0, rgb.x, p);
        l.g = locate(0, rgb.y, p);
        l.b = locate(0, rgb.z, p);
    }
    else
    {
        float norm = rgb_norm(rgb, p.preserve_colors, p.luminance.xyz);
        l.mode = norm > 0.0 ? RATIO : UNCHANGED;
        l.r = locate(0, norm, p);
        l.g = l.r;
        l.b = l.r;
    }
    return l;
}

// The values the derivative entry points differentiate against: the gradient slots'.
// The per-pixel function reads them from here rather than from the tables, which are
// constants.
struct Gradient : IDifferentiable
{
    float s0;
    float s1;
    float s2;
    float s3;
};

float slot_value(uint curve, uint node, uint kind, RgbCurveParams p)
{
    if (kind == KIND_END_VALUE)
        return p.end_value[curve];
    if (kind == KIND_END_POWER)
        return p.end_power[curve];
    float4 knot = knots[curve * MAX_NODES + node];
    return kind == KIND_X ? knot.x : (kind == KIND_Y ? knot.y : knot.z);
}

Gradient gradient(RgbCurveParams p)
{
    Gradient g;
    g.s0 = slot_value(p.gradient_curve.x, p.gradient_node.x, p.gradient_kind.x, p);
    g.s1 = slot_value(p.gradient_curve.y, p.gradient_node.y, p.gradient_kind.y, p);
    g.s2 = slot_value(p.gradient_curve.z, p.gradient_node.z, p.gradient_kind.z, p);
    g.s3 = slot_value(p.gradient_curve.w, p.gradient_node.w, p.gradient_kind.w, p);
    return g;
}

// `value`, a curve's value of this kind at this knot, or the gradient slot's that stands
// for it, so derivatives reach the slot. Without `slots`, as in `main`, where the slots
// hold the tables' values anyway, `value` as it is. `main` passes a literal false; with
// it, the comparisons cost nothing measurable (`docs/ports/rgbcurve.md`, Gradients).
[Differentiable]
float slotted(float value, no_diff uint curve, no_diff uint node, no_diff uint kind, no_diff RgbCurveParams p, no_diff bool slots, Gradient g)
{
    if (!slots)
        return value;
    if (p.gradient_curve.x == curve && p.gradient_node.x == node && p.gradient_kind.x == kind)
        value = g.s0;
    if (p.gradient_curve.y == curve && p.gradient_node.y == node && p.gradient_kind.y == kind)
        value = g.s1;
    if (p.gradient_curve.z == curve && p.gradient_node.z == node && p.gradient_kind.z == kind)
        value = g.s2;
    if (p.gradient_curve.w == curve && p.gradient_node.w == node && p.gradient_kind.w == kind)
        value = g.s3;
    return value;
}

// Knot k of a curve: x, y and tangent.
[Differentiable]
float3 knot(no_diff uint curve, no_diff uint k, no_diff RgbCurveParams p, no_diff bool slots, Gradient g)
{
    float4 t = knots[curve * MAX_NODES + k];
    return float3(
        slotted(t.x, curve, k, KIND_X, p, slots, g),
        slotted(t.y, curve, k, KIND_Y, p, slots, g),
        slotted(t.z, curve, k, KIND_TANGENT, p, slots, g));
}

// The curve at the point's value. Below the last knot: the cubic Hermite segment the
// value falls in (darktable catmull_rom_val), flat at the first knot's y below it, and
// clamped to [0, 1] as darktable clamps its table. From the last knot on: darktable's
// power-law extrapolation (dt_iop_eval_exp).
[Differentiable]
float curve_at(no_diff Point point, no_diff RgbCurveParams p, no_diff bool slots, Gradient g)
{
    uint c = point.curve;
    if (point.above != 0)
    {
        float x_last = knot(c, p.count[c] - 1, p, slots, g).x;
        float value = slotted(p.end_value[c], c, 0, KIND_END_VALUE, p, slots, g);
        float power = slotted(p.end_power[c], c, 0, KIND_END_POWER, p, slots, g);
        // Form the ratio in log space so neither division nor exponentiation can
        // overflow. Limit the power before multiplication, for both derivative modes.
        float log_base = max(log2(max(point.v, x_last)) - log2(x_last), 0.0);
        float limit = 64.0 / max(log_base, 1e-20);
        return value * exp2(clamp(power, -limit, limit) * log_base);
    }
    float3 a = knot(c, point.segment, p, slots, g);
    float3 b = knot(c, point.segment + 1, p, slots, g);
    float h = b.x - a.x;
    // Flat below the first knot by the point's side, not by max(v, a.x): at a value on
    // a knot, Slang's max gives each argument half the derivative, which would halve the
    // derivative with respect to the knot's x there.
    float t = (point.below != 0 ? 0.0 : point.v - a.x) / h;
    float t2 = t * t;
    float t3 = t * t2;
    float y = (2.0 * t3 - 3.0 * t2 + 1.0) * a.y
        + (t3 - 2.0 * t2 + t) * h * a.z
        + (-2.0 * t3 + 3.0 * t2) * b.y
        + (t3 - t2) * h * b.z;
    return clamp(y, 0.0, 1.0);
}

// The per-pixel function. `slots` makes it a function of the gradient slots' values in
// `g`, for the derivative entry points; without, it reads the tables alone.
[Differentiable]
float3 rgb_curve(no_diff float3 rgb, no_diff Lookup l, no_diff RgbCurveParams p, no_diff bool slots, Gradient g)
{
    if (l.mode == UNCHANGED)
        return rgb;
    if (l.mode == RATIO)
        return rgb * (curve_at(l.r, p, slots, g) / l.r.v);
    return float3(curve_at(l.r, p, slots, g), curve_at(l.g, p, slots, g), curve_at(l.b, p, slots, g));
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    RgbCurveParams p = params.rgb_curve;
    Gradient unused = { 0.0, 0.0, 0.0, 0.0 };
    float4 pixel = input[i];
    float3 rgb = pixel.rgb;
    for (uint k = 0; k < params.pass.repeat; k++)
        rgb = rgb_curve(rgb, locate_pixel(rgb, p), p, false, unused);
    output[i] = float4(rgb, pixel.a);
}

// The readouts input_histogram and output_histogram (decision 19; docs/engine.md,
// Readouts; decision 140): four histograms of HISTOGRAM_BINS bins each, of red, green, blue
// and the working space's luminance (the luminance row), on the curve's axes: linear
// values, or while `compensate` is set middle grey compensated, the lightness, Lab L / 100,
// of the grey of that value, as darktable's graph draws them. Below 0 and above 1 fall in
// the end bins. input_histogram counts the instance's input on its own axes;
// output_histogram what main makes of it, the curve applied, on the axes rgbcurve's
// defaults give, the reading of a tab whose instance is not planned, read at the output
// of the last instance planned before it. The engine dispatches them in the viewport
// alone, after main, and clears the counts first. Counts are integers, so atomics add them:
// first in workgroup memory, then each workgroup's non-zero bins into the counts buffer.
// Each invocation counts COUNT_BLOCK x COUNT_BLOCK pixels, COUNT_STEP apart, so a
// workgroup counts 64 x 64; the pass header's size is the invocations. Its 1024 bins are
// four an invocation of the workgroup's 256, which clears and adds its own. AgX's
// input_histogram counts the same way.
static const uint HISTOGRAM_BINS = 256;
static const uint HISTOGRAMS = 4;
static const uint GROUP_INVOCATIONS = 256;
static const uint COUNT_BLOCK = 4;
static const uint COUNT_STEP = 16;

[[vk::binding(10, 0)]] RWStructuredBuffer<Atomic<uint>> counts;

groupshared Atomic<uint> shared_counts[HISTOGRAMS * HISTOGRAM_BINS];

// A value on the curve's axes: as it is, or its grey's lightness, darktable's
// dt_ioppr_compensate_middle_grey.
float on_axis(float v, RgbCurveParams p)
{
    if (p.compensate == 0)
        return v;
    return xyz_to_lab_d50(float3(0.0, v / p.white, 0.0)).x / 100.0;
}

// The bin of a value on the axes, from 0 to 1: limited as a float before it is converted,
// since a float beyond a uint's range converts differently on different GPUs, and as an
// integer after, since a NaN converts to whatever the GPU chooses.
uint histogram_bin(float v, RgbCurveParams p)
{
    float at = on_axis(v, p) * float(HISTOGRAM_BINS);
    return min(uint(clamp(at, 0.0, float(HISTOGRAM_BINS - 1))), HISTOGRAM_BINS - 1);
}

// Counts the input, or with CURVE 1 the curve's output of it, into the four histograms.
// CURVE is a generic's, so input_histogram never reads the knots and binds none.
void count_histograms<let CURVE : int>(uint3 group, uint3 local, uint index)
{
    for (uint h = 0; h < HISTOGRAMS; h++)
        shared_counts[h * GROUP_INVOCATIONS + index].store(0);
    GroupMemoryBarrierWithGroupSync();
    RgbCurveParams p = params.rgb_curve;
    Gradient unused = { 0.0, 0.0, 0.0, 0.0 };
    uint2 size = uint2(p.input_width, p.input_height);
    uint2 first = group.xy * (COUNT_BLOCK * COUNT_STEP) + local.xy;
    for (uint by = 0; by < COUNT_BLOCK; by++)
    {
        for (uint bx = 0; bx < COUNT_BLOCK; bx++)
        {
            uint2 at = first + uint2(bx, by) * COUNT_STEP;
            if (at.x < size.x && at.y < size.y)
            {
                float3 rgb = input[at.y * size.x + at.x].rgb;
                if (CURVE == 1)
                    rgb = rgb_curve(rgb, locate_pixel(rgb, p), p, false, unused);
                shared_counts[histogram_bin(rgb.x, p)].add(1);
                shared_counts[HISTOGRAM_BINS + histogram_bin(rgb.y, p)].add(1);
                shared_counts[2 * HISTOGRAM_BINS + histogram_bin(rgb.z, p)].add(1);
                shared_counts[3 * HISTOGRAM_BINS + histogram_bin(dot(p.luminance.xyz, rgb), p)].add(1);
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();
    for (uint h = 0; h < HISTOGRAMS; h++)
    {
        uint bin = h * GROUP_INVOCATIONS + index;
        uint count = shared_counts[bin].load();
        if (count != 0)
            counts[bin].add(count);
    }
}

[shader("compute")]
[numthreads(16, 16, 1)]
void input_histogram(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID, uint index: SV_GroupIndex)
{
    count_histograms<0>(group, local, index);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void output_histogram(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID, uint index: SV_GroupIndex)
{
    count_histograms<1>(group, local, index);
}

// Derivative entry points, both per pixel, with parameters ordered as the gradient
// slots (gradient_curve, gradient_node and gradient_kind's x, y, z and w). Each stands
// for one of the kernel's own values: a knot's x, y or tangent, or a curve's end value
// or end power. A slot naming a knot past the curve's count stands for nothing and gets
// a zero gradient.
[[vk::binding(8, 0)]] StructuredBuffer<float4> derivative_in;
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> derivative_out;

// Reverse mode: given dLoss/dOutput, the gradient of the loss with respect to the
// slots' values.
[shader("compute")]
[numthreads(16, 16, 1)]
void rgbcurve_backward(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    RgbCurveParams p = params.rgb_curve;
    float3 rgb = input[i].rgb;
    var g = diffPair(gradient(p));
    bwd_diff(rgb_curve)(rgb, locate_pixel(rgb, p), p, true, g, derivative_in[i].rgb);
    derivative_out[i] = float4(g.d.s0, g.d.s1, g.d.s2, g.d.s3);
}

// Forward mode: given a direction in the slots' values, the directional derivative of
// the output. Checks the reverse mode: for any direction v and output weights w,
// w · (J v) must equal (Jᵀ w) · v.
[shader("compute")]
[numthreads(16, 16, 1)]
void rgbcurve_forward_diff(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    RgbCurveParams p = params.rgb_curve;
    float3 rgb = input[i].rgb;
    float4 v = derivative_in[i];
    Gradient.Differential direction;
    direction.s0 = v.x;
    direction.s1 = v.y;
    direction.s2 = v.z;
    direction.s3 = v.w;
    let result = fwd_diff(rgb_curve)(rgb, locate_pixel(rgb, p), p, true, diffPair(gradient(p), direction));
    derivative_out[i] = float4(result.d, 0.0);
}
