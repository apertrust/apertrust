// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2026  darktable developers (ported from src/common/eigf.h,
// src/common/fast_guided_filter.h and src/common/gaussian.c)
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

// darktable's EIGF filter (src/common/eigf.h, fast_eigf_surface_blur()) and the helpers
// from src/common/ it uses, in darktable's order of arithmetic: the bilinear resampling of
// fast_guided_filter.h (interpolate_bilinear), its quantiser (quantize), the clamp and
// the recursion of gaussian.c's Deriche filter (dt_gaussian_blur), eigf.h's ranges and
// line walks (eigf_variance_analysis()) and its blends. A kernel walks one grid line per
// invocation, as darktable's loops do, and says where values are read and written
// (IEigfRanges, IEigfLine), as box_filter.slang's IBoxLine. Shared by the tone
// equalizer's mask and, once built, Tones' guide on linear Y (decision 131), the helper
// two operations share (decision 65). The Rust restatement is `apertrust_color::eigf`.
module eigf;

// darktable MIN_FLOAT, 2^-16: the mask's floor.
public static const float MIN_MASK = 1.52587890625e-5;
// The quantiser's range, as toneequal.c passes it: 2^-14 to 4.
static const float QUANTIZE_MIN = 6.103515625e-5;
static const float QUANTIZE_MAX = 4.0;

// Where interpolate_bilinear() reads an image size_in across and down for the pixel at
// `at` of one size_out: the four nodes and their weights.
public struct Taps
{
    public uint x_prev;
    public uint x_next;
    public uint y_prev;
    public uint y_next;
    // Dx_next is x_prev's weight and Dx_prev x_next's, as darktable names them.
    public float dx_next;
    public float dx_prev;
    public float dy_next;
    public float dy_prev;
};

// darktable interpolate_bilinear(), for one output pixel: corner-aligned, no half-pixel
// offset, the nodes clamped to the image, the weights from the clamped next node.
public Taps bilinear(uint2 at, uint2 size_in, uint2 size_out)
{
    float x_in = (float(at.x) / float(size_out.x)) * float(size_in.x);
    float y_in = (float(at.y) / float(size_out.y)) * float(size_in.y);
    uint x_prev = uint(floor(x_in));
    uint y_prev = uint(floor(y_in));
    Taps t;
    t.x_next = min(x_prev + 1, size_in.x - 1);
    t.y_next = min(y_prev + 1, size_in.y - 1);
    t.x_prev = min(x_prev, size_in.x - 1);
    t.y_prev = min(y_prev, size_in.y - 1);
    t.dx_next = float(t.x_next) - x_in;
    t.dx_prev = 1.0 - t.dx_next;
    t.dy_next = float(t.y_next) - y_in;
    t.dy_prev = 1.0 - t.dy_next;
    return t;
}

// interpolate_bilinear()'s sum for one channel, from the values at the nodes: north is
// y_prev, west x_prev.
public float interpolate(Taps t, float nw, float ne, float sw, float se)
{
    return t.dy_prev * (sw * t.dx_next + se * t.dx_prev) + t.dy_next * (nw * t.dx_next + ne * t.dx_prev);
}

// The same for two channels at once, each as interpolate() computes it.
public float2 interpolate2(Taps t, float2 nw, float2 ne, float2 sw, float2 se)
{
    return t.dy_prev * (sw * t.dx_next + se * t.dx_prev) + t.dy_next * (nw * t.dx_next + ne * t.dx_prev);
}

// darktable quantize() for one value, `sampling` EV apart, sampling not 0: its fast
// track for 1 is the same arithmetic.
public float quantize(float value, float sampling)
{
    return max(min(exp2(floor(log2(value) / sampling) * sampling), QUANTIZE_MAX), QUANTIZE_MIN);
}

// darktable CLAMPF(a, mn, mx), which takes mn when a is below it even when mn > mx.
public float clampf(float a, float low, float high)
{
    return a < low ? low : min(a, high);
}

public float2 clampf2(float2 a, float2 low, float2 high)
{
    return float2(clampf(a.x, low.x, high.x), clampf(a.y, low.y, high.y));
}

// dt_gaussian_blur()'s coefficients, _compute_gauss_params() for order 0, computed on the
// CPU in darktable's f32 arithmetic.
public struct Deriche
{
    public float a0;
    public float a1;
    public float a2;
    public float a3;
    public float b1;
    public float b2;
    public float coefp;
    public float coefn;
};

// One step of the causal recursion: y = a0 x + a1 x[-1] - b1 y[-1] - b2 y[-2].
public float2 causal(Deriche d, float2 xc, float2 xp, float2 yp, float2 yb)
{
    return (d.a0 * xc) + (d.a1 * xp) - (d.b1 * yp) - (d.b2 * yb);
}

// One step of the anticausal recursion: y = a2 x[+1] + a3 x[+2] - b1 y[+1] - b2 y[+2].
public float2 anticausal(Deriche d, float2 xn, float2 xa, float2 yn, float2 ya)
{
    return (d.a2 * xn) + (d.a3 * xa) - (d.b1 * yn) - (d.b2 * ya);
}

// eigf_blending_no_mask()'s affine map of one pixel, before its floor: the guide is the
// mask itself, its average and variance on the grid upsampled to the pixel.
public float eigf_no_mask(float image, float avg_g, float var_g, float feathering)
{
    float norm_g = max(avg_g * image, 1.0e-6);
    float normalized_var_guide = var_g / norm_g;
    float a = normalized_var_guide / (normalized_var_guide + feathering);
    float b = avg_g - a * avg_g;
    return image * a + b;
}

// eigf_blending()'s, with the quantised mask as the guide: `image` the mask, `mask` its
// quantised value, darktable's names; the guide's average and variance, the mask's
// average and their covariance upsampled to the pixel.
public float eigf_guided(float image, float mask, float avg_g, float var_g, float avg_m, float covar_mg,
                         float feathering)
{
    float norm_g = max(avg_g * image, 1.0e-6);
    float norm_m = max(avg_m * mask, 1.0e-6);
    float normalized_var_guide = var_g / norm_g;
    float normalized_covar = covar_mg / sqrt(norm_g * norm_m);
    float a = normalized_covar / (normalized_var_guide + feathering);
    float b = avg_m - a * avg_g;
    return image * a + b;
}

// The blend's last step, DT_GF_BLENDING_LINEAR or, with `geomean`, DT_GF_BLENDING_GEOMEAN:
// the floored map, or its geometric mean with the unfiltered mask.
public float blend(float image, float mapped, bool geomean)
{
    float floored = max(mapped, MIN_MASK);
    return geomean ? sqrt(image * floored) : floored;
}

// eigf_variance_analysis()'s starting minimum and maximum of each channel.
static const float RANGE_MIN = 10000000.0;
static const float RANGE_MAX = 0.0;
// Larger than any mask value: the range's identity for an invocation past the grid.
static const float FLT_MAX = 3.402823466e38;

// The range passes' workgroup, 16 × 16 invocations, and its minima and maxima.
static const uint WORKGROUP = 256;
groupshared float4 shared_low[WORKGROUP];
groupshared float4 shared_high[WORKGROUP];

// Where the range passes read and write: the kernel's grid samples and its scratch.
public interface IEigfRanges
{
    // The guide, the mask and their product at grid sample i.
    public float3 channels(uint i);
    // Workgroup k's partial result: its minima, then its maxima.
    public float4 low(uint k);
    public float4 high(uint k);
    public void write_partial(uint k, float4 low, float4 high);
    // The ranges: the guide's and its square's minima, then maxima, then the mask's and
    // the product's.
    public void write_ranges(float4 guide, float4 mask);
}

// The workgroup's minima and maxima of what each invocation holds, into shared_low[0] and
// shared_high[0]. Every invocation of the workgroup calls it.
void reduce_range(float4 low, float4 high, uint t)
{
    shared_low[t] = low;
    shared_high[t] = high;
    GroupMemoryBarrierWithGroupSync();
    for (uint stride = WORKGROUP / 2; stride > 0; stride /= 2)
    {
        if (t < stride)
        {
            shared_low[t] = min(shared_low[t], shared_low[t + stride]);
            shared_high[t] = max(shared_high[t], shared_high[t + stride]);
        }
        GroupMemoryBarrierWithGroupSync();
    }
}

// The ranges' first pass (decision 15), in workgroups of 16 × 16: each workgroup's minima
// and maxima of the guide, the mask and their product over its grid samples, as partial
// result `index`. `at` is the invocation's grid sample, `grid` the grid's size, `t` its
// index in the workgroup.
public void eigf_partial_ranges<R : IEigfRanges>(R ranges, uint2 at, uint2 grid, uint t, uint index)
{
    float4 low = float4(FLT_MAX);
    float4 high = float4(-FLT_MAX);
    if (at.x < grid.x && at.y < grid.y)
    {
        float3 c = ranges.channels(at.y * grid.x + at.x);
        low = float4(c, 0.0);
        high = float4(c, 0.0);
    }
    reduce_range(low, high, t);
    if (t == 0)
        ranges.write_partial(index, shared_low[0], shared_high[0]);
}

// The ranges' second pass, one workgroup of 16 × 16: the `partials` partial results
// combined, from eigf_variance_analysis()'s starting values, the square's range from the
// guide's, which is positive.
public void eigf_combine_ranges<R : IEigfRanges>(R ranges, uint partials, uint t)
{
    float4 low = float4(FLT_MAX);
    float4 high = float4(-FLT_MAX);
    for (uint k = t; k < partials; k += WORKGROUP)
    {
        low = min(low, ranges.low(k));
        high = max(high, ranges.high(k));
    }
    reduce_range(low, high, t);
    if (t == 0)
    {
        float3 lowest = shared_low[0].xyz;
        float3 highest = shared_high[0].xyz;
        float2 low_guide = min(float2(RANGE_MIN), float2(lowest.x, lowest.x * lowest.x));
        float2 high_guide = max(float2(RANGE_MAX), float2(highest.x, highest.x * highest.x));
        float2 low_mask = min(float2(RANGE_MIN), lowest.yz);
        float2 high_mask = max(float2(RANGE_MAX), highest.yz);
        ranges.write_ranges(float4(low_guide, high_guide), float4(low_mask, high_mask));
    }
}

// A line of the grid that dt_gaussian_blur() walks, a column or a row: where its values
// are read and its sums written.
public interface IEigfLine
{
    // The guide's two channels at position i, the guide and its square, clamped to their
    // ranges; and with quantisation the mask's, the mask and the product.
    public float2 guide(uint i);
    public float2 mask(uint i);
    // The causal sums at i, stored.
    public void store_guide(uint i, float2 sum);
    public void store_mask(uint i, float2 sum);
    // The anticausal sums at i, added to the stored ones: the guide's first, returning
    // the total, which the mask's then takes.
    public float2 add_guide(uint i, float2 sum);
    public void add_mask(uint i, float2 sum, float2 guide);
}

// dt_gaussian_blur()'s recursion along one line of `count` values, as darktable's loop
// walks it: the causal sums stored, then the anticausal ones added. The guide's two
// channels, and with quantisation the mask's.
public void eigf_blur_line<L : IEigfLine>(L line, Deriche d, uint count, bool quantised)
{
    float2 xp = line.guide(0);
    float2 yb = xp * d.coefp;
    float2 yp = yb;
    // The mask's channels only with quantisation: a kernel's buffers for them may be
    // empty otherwise.
    float2 xp_m = float2(0.0);
    if (quantised)
        xp_m = line.mask(0);
    float2 yb_m = xp_m * d.coefp;
    float2 yp_m = yb_m;
    for (uint i = 0; i < count; i++)
    {
        float2 xc = line.guide(i);
        float2 yc = causal(d, xc, xp, yp, yb);
        line.store_guide(i, yc);
        xp = xc;
        yb = yp;
        yp = yc;
        if (quantised)
        {
            float2 xc_m = line.mask(i);
            float2 yc_m = causal(d, xc_m, xp_m, yp_m, yb_m);
            line.store_mask(i, yc_m);
            xp_m = xc_m;
            yb_m = yp_m;
            yp_m = yc_m;
        }
    }

    float2 xn = line.guide(count - 1);
    float2 xa = xn;
    float2 yn = xn * d.coefn;
    float2 ya = yn;
    float2 xn_m = float2(0.0);
    if (quantised)
        xn_m = line.mask(count - 1);
    float2 xa_m = xn_m;
    float2 yn_m = xn_m * d.coefn;
    float2 ya_m = yn_m;
    for (uint i = count; i > 0; i--)
    {
        float2 xc = line.guide(i - 1);
        float2 yc = anticausal(d, xn, xa, yn, ya);
        xa = xn;
        xn = xc;
        ya = yn;
        yn = yc;
        float2 guide = line.add_guide(i - 1, yc);
        if (quantised)
        {
            float2 xc_m = line.mask(i - 1);
            float2 yc_m = anticausal(d, xn_m, xa_m, yn_m, ya_m);
            xa_m = xn_m;
            xn_m = xc_m;
            ya_m = yn_m;
            yn_m = yc_m;
            line.add_mask(i - 1, yc_m, guide);
        }
    }
}
