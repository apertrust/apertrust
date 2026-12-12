// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2018-2026  darktable developers (ported from src/iop/toneequal.c,
// src/common/luminance_mask.h and src/common/eigf.h)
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

// Tone equalizer, ported from darktable src/iop/toneequal.c: compute_luminance_mask()
// with no mask filter ("preserve details: no"), EIGF or averaged EIGF
// (fast_eigf_surface_blur() of src/common/eigf.h), and apply_toneequalizer(), with the
// estimators of src/common/luminance_mask.h. See docs/ports/toneequal.md; the setup,
// computed once per image on the CPU, is `prepare` in src/setup.rs, and the passes'
// order is `passes` there. darktable reads the curve from a table of 80,001 entries,
// 1e-4 EV apart; this kernel evaluates the sum of Gaussians the table samples, as
// darktable keeps behind DT_TONEEQ_USE_LUT for a GPU.
//
// EIGF's mask is built by whole-image passes (decision 15) over the whole image at the
// pipe's scale, W × H, or before a geometry that keeps part of it the window of it the
// output needs, at the window's corner (decision 16), and its grid, w × h, into scratch buffers that main then reads at
// the pixel's place: eigf_mask (when iterating), then per iteration eigf_downsample,
// eigf_range_partial, eigf_range, eigf_columns, eigf_rows and, but for the last,
// eigf_blend. Only the first reads the input; in an export's tiles it runs in a first
// round, each tile writing its part, and the rest once (docs/engine.md, Tiling).
//
// While the View `zones` is on, main writes darktable's display_luminance_mask() in place
// of the curve's output: the viewport alone, never an export (decision 107).

import color;
import pass;
import readout;
import eigf;

// darktable dt_iop_luminance_mask_method_t.
static const uint RGB_AVERAGE = 0;
static const uint HSL_LIGHTNESS = 1;
static const uint HSV_VALUE = 2;
static const uint RGB_SUM = 3;
static const uint RGB_EUCLIDEAN_NORM = 4;
static const uint RGB_POWER_NORM = 5;
static const uint RGB_GEOMETRIC_MEAN = 6;

// darktable dt_iop_toneequalizer_filter_t, the filters ported.
static const uint FILTER_NONE = 0;
static const uint FILTER_AVERAGED_EIGF = 3;
static const uint FILTER_EIGF = 4;

// The curve's range, darktable DT_TONEEQ_MIN_EV and DT_TONEEQ_MAX_EV: a mask outside
// takes the correction at its end.
static const float MIN_EV = -8.0;
static const float MAX_EV = 0.0;
// The eight Gaussians' centres, darktable centers_ops: -8 + 8j/7 EV.
static const float4 CENTRES_LOW = float4(-8.0, -6.857142857142857, -5.714285714285714, -4.571428571428571);
static const float4 CENTRES_HIGH = float4(-3.4285714285714284, -2.2857142857142856, -1.1428571428571428, 0.0);
// display_luminance_mask()'s mask at -8 EV, 2^-8, shown black, and the span from it to
// 0 EV, shown white.
static const float ZONES_FLOOR = 0.00390625;
static const float ZONES_SPAN = 0.99609375;
// What the estimators see is clamped to this: real images stay far inside it, and the
// power norm's cubes stay finite, so log2 never sees infinity. The output scales the
// unclamped pixel.
static const float ESTIMATOR_LIMIT = 1.0e6;
// The power norm's denominator and the geometric mean's product are at least these. A
// smaller one gives a mask below the floor even at the largest exposure compensation,
// 2^16, as darktable's 0 / 0 and cube root of 0 do.
static const float MIN_SQUARES = 1.0e-30;
static const float MIN_PRODUCT = 1.0e-30;
struct ToneEqualParams
{
    // The curve's weights, one per Gaussian, at CENTRES_LOW then CENTRES_HIGH:
    // darktable's fitted factors.
    float4 weights_low;
    float4 weights_high;
    // The weights' derivative along each of the four directions in band space the
    // derivative entry points differentiate against.
    float4 direction0_low;
    float4 direction0_high;
    float4 direction1_low;
    float4 direction1_high;
    float4 direction2_low;
    float4 direction2_high;
    float4 direction3_low;
    float4 direction3_high;
    // 1 / (2σ²), σ darktable's smoothing.
    float inverse_denominator;
    // 1 while the View `zones` shows the mask in place of the curve's output, else 0.
    uint zones;
    uint pad1;
    uint pad2;
};

// What the mask's passes read: the whole-image passes' uniforms hold this and zeros in
// place of the curve, so a band's change leaves their bytes unchanged.
struct MaskParams
{
    // RGB_* above, FILTER_* above, darktable's iterations, and whether the guide is
    // quantised (quantization is not 0).
    uint method;
    uint filter;
    uint iterations;
    uint quantised;
    // darktable's exposure_boost, linear; luminance_mask()'s fulcrum and contrast,
    // 2^-4 and the linear contrast_boost for EIGF, 0 and 1 otherwise; and the filter's
    // regularisation, 1 / feathering, darktable's d->feathering.
    float exposure_boost;
    float fulcrum;
    float contrast_boost;
    float feathering;
    // The quantiser's step in EV; the range pass's workgroups across and in all.
    float quantization;
    uint partials_across;
    uint partials;
    uint pad;
    // The whole image at the pipe's scale, or before a geometry that keeps part of it
    // the window of it the output needs (decision 16), and the grid.
    uint width;
    uint height;
    uint grid_width;
    uint grid_height;
    // The part of the whole image the operation's input holds: all of it, or a tile;
    // its corner is the pass header's origin, less the window's. Set without a filter
    // too, for the readout.
    uint input_width;
    uint input_height;
    // The window's corner in the image at the pipe's scale, 0 without a window.
    uint window_x;
    uint window_y;
    // The Gaussian on the grid, darktable's _compute_gauss_params().
    float4 a;
    float4 b;
};

struct Params
{
    PassHeader pass;
    ToneEqualParams tone_equal;
    MaskParams mask;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;

// The scratch buffers. The grid, w × h, of the mask and its quantised value; the
// range pass's partial results, two per workgroup (the minima, then the maxima, of the
// guide, the mask and their product), and the ranges, the guide's and its square's,
// then the mask's and the product's, each minima then maxima; the column pass's sums of
// the guide and its square, and of the mask and the product; the statistics, the
// guide's average and variance, and the mask's average and the covariance; and, when
// iterating, the mask at W × H. A buffer the settings do not need is 16 bytes, bound
// and never read.
[[vk::binding(10, 0)]] RWStructuredBuffer<float2> samples;
[[vk::binding(11, 0)]] RWStructuredBuffer<float4> partials;
[[vk::binding(12, 0)]] RWStructuredBuffer<float4> ranges;
[[vk::binding(13, 0)]] RWStructuredBuffer<float2> columns_guide;
[[vk::binding(14, 0)]] RWStructuredBuffer<float2> columns_mask;
[[vk::binding(15, 0)]] RWStructuredBuffer<float2> statistics_guide;
[[vk::binding(16, 0)]] RWStructuredBuffer<float2> statistics_mask;
[[vk::binding(17, 0)]] RWStructuredBuffer<float> mask;

// darktable's estimators of luminance_mask.h times exposure_boost.
float estimate(float3 rgb, MaskParams m)
{
    float3 c = clamp(rgb, float3(-ESTIMATOR_LIMIT), float3(ESTIMATOR_LIMIT));
    float3 a = abs(c);
    float e = m.exposure_boost;
    if (m.method == RGB_AVERAGE)
        return e * (c.x + c.y + c.z) / 3.0;
    if (m.method == HSL_LIGHTNESS)
        return e * (max(max(c.x, c.y), c.z) + min(min(c.x, c.y), c.z)) / 2.0;
    if (m.method == HSV_VALUE)
        return e * max(max(c.x, c.y), c.z);
    if (m.method == RGB_SUM)
        return e * (a.x + a.y + a.z);
    if (m.method == RGB_POWER_NORM)
        return e * dot(a * a, a) / max(dot(a, a), MIN_SQUARES);
    if (m.method == RGB_GEOMETRIC_MEAN)
        return e * pow0(max(a.x * a.y * a.z, MIN_PRODUCT), 1.0 / 3.0);
    return e * sqrt(dot(c, c));
}

// darktable luminance_mask(): the estimate, its contrast compensated around the
// fulcrum (linear_contrast()), floored.
float compensated(float3 rgb, MaskParams m)
{
    return max((estimate(rgb, m) - m.fulcrum) * m.contrast_boost + m.fulcrum, MIN_MASK);
}

// The quantised guide darktable builds from the mask, or the mask itself without
// quantisation, as quantize() copies it.
float guide_of(float value, MaskParams m)
{
    return m.quantised != 0 ? quantize(value, m.quantization) : value;
}

// The grid's statistics upsampled to the pixel at `at` of the whole image at the pipe's
// scale, as interpolate_bilinear() upsamples them: the guide's average and variance, and
// the mask's average and the covariance when quantising.
float4 statistics_at(uint2 at, MaskParams m)
{
    uint w = m.grid_width;
    Taps t = bilinear(at, uint2(w, m.grid_height), uint2(m.width, m.height));
    uint nw = t.y_prev * w + t.x_prev;
    uint ne = t.y_prev * w + t.x_next;
    uint sw = t.y_next * w + t.x_prev;
    uint se = t.y_next * w + t.x_next;
    float2 guide = interpolate2(t, statistics_guide[nw], statistics_guide[ne], statistics_guide[sw],
                                statistics_guide[se]);
    float2 masked = float2(0.0);
    if (m.quantised != 0)
        masked = interpolate2(t, statistics_mask[nw], statistics_mask[ne], statistics_mask[sw],
                              statistics_mask[se]);
    return float4(guide, masked);
}

// One EIGF blend of the mask `image` at `at`: eigf_blending_no_mask(), or with
// quantisation eigf_blending(), then the blend's floor, or the geometric mean with the
// unfiltered mask.
float eigf_blend_at(float image, uint2 at, MaskParams m, bool geomean)
{
    float4 s = statistics_at(at, m);
    float mapped = m.quantised != 0
        ? eigf_guided(image, quantize(image, m.quantization), s.x, s.y, s.z, s.w, m.feathering)
        : eigf_no_mask(image, s.x, s.y, m.feathering);
    return blend(image, mapped, geomean);
}

// The pixel's mask, as compute_luminance_mask() leaves it, at `at` in the whole image at
// the pipe's scale: the compensated estimate, or for EIGF its last blend, from the
// estimate or, when iterating, from the mask the earlier iterations left.
float mask_value(float3 rgb, uint2 at, MaskParams m)
{
    if (m.filter == FILTER_NONE)
        return compensated(rgb, m);
    float image = m.iterations > 1 ? mask[at.y * m.width + at.x] : compensated(rgb, m);
    return eigf_blend_at(image, at, m, m.filter == FILTER_AVERAGED_EIGF);
}

// apply_toneequalizer()'s exposure: the mask's log2, clamped to the curve's range.
float mask_exposure(float3 rgb, uint2 at, MaskParams m)
{
    return clamp(log2(mask_value(rgb, at, m)), MIN_EV, MAX_EV);
}

// Each Gaussian of the curve at a mask's exposure. They depend on the pixel alone, not
// on the bands, so the differentiable part takes them as constants.
struct Gaussians
{
    float4 low;
    float4 high;
};

Gaussians gaussians(float exposure, ToneEqualParams p)
{
    float4 d_low = float4(exposure) - CENTRES_LOW;
    float4 d_high = float4(exposure) - CENTRES_HIGH;
    Gaussians g;
    g.low = exp(-(d_low * d_low) * p.inverse_denominator);
    g.high = exp(-(d_high * d_high) * p.inverse_denominator);
    return g;
}

// The four values the derivative entry points differentiate against: how far the band
// gains move along each direction, 0 for the settings themselves.
struct Bands : IDifferentiable
{
    float t0;
    float t1;
    float t2;
    float t3;
};

// The correction for a pixel whose curve's Gaussians are `g`: the band curve, darktable's
// pixel_correction() before its table, clamped to 2 EV each way.
[Differentiable]
float correction(no_diff Gaussians g, no_diff ToneEqualParams p, Bands t)
{
    float4 weights_low = p.weights_low + t.t0 * p.direction0_low + t.t1 * p.direction1_low
        + t.t2 * p.direction2_low + t.t3 * p.direction3_low;
    float4 weights_high = p.weights_high + t.t0 * p.direction0_high + t.t1 * p.direction1_high
        + t.t2 * p.direction2_high + t.t3 * p.direction3_high;
    return clamp(dot(weights_low, g.low) + dot(weights_high, g.high), 0.25, 4.0);
}

// The per-pixel function: every channel times the pixel's correction.
[Differentiable]
float3 toneequal(no_diff float3 rgb, no_diff Gaussians g, no_diff ToneEqualParams p, Bands t)
{
    return rgb * correction(g, p, t);
}

// The input's corner in the whole image at the pipe's scale, or in the window of it: the
// pass header's origin less the window's corner.
uint2 corner()
{
    MaskParams m = params.mask;
    return uint2(params.pass.origin_x - m.window_x, params.pass.origin_y - m.window_y);
}

// The pixel's place in the whole image at the pipe's scale, or in the window of it.
uint2 place(uint3 id)
{
    return corner() + id.xy;
}

// darktable's display_luminance_mask(): the pixel's mask between -8 EV and 0 EV as a grey,
// with a "gamma" of 2 for the shadows' legibility, which the screen shows as it is.
float zones_grey(float mask)
{
    return sqrt(min(max(mask - ZONES_FLOOR, 0.0) / ZONES_SPAN, 1.0));
}

// The output pass: the mask at the pixel, then the curve, or with the View `zones` on the
// mask's grey. Its bindings are the same for
// every filter, the scratch buffers the settings leave unused 16 bytes each, so its
// derivative entry points serve them all (decision 15).
[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    ToneEqualParams p = params.tone_equal;
    MaskParams m = params.mask;
    Bands settings = { 0.0, 0.0, 0.0, 0.0 };
    float4 pixel = input[i];
    float3 rgb = pixel.rgb;
    if (p.zones != 0)
    {
        float grey = zones_grey(mask_value(rgb, place(id), m));
        output[i] = float4(grey, grey, grey, pixel.a);
        return;
    }
    for (uint k = 0; k < params.pass.repeat; k++)
        rgb = toneequal(rgb, gaussians(mask_exposure(rgb, place(id), m), p), p, settings);
    output[i] = float4(rgb, pixel.a);
}

// When iterating: the compensated mask of the input's pixels, at their place in the
// mask at W × H. In a tile, the tile's part of it.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_mask(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    MaskParams m = params.mask;
    uint2 at = place(id);
    mask[at.y * m.width + at.x] = compensated(input[id.y * params.pass.width + id.x].rgb, m);
}

// The grid sample at (x, y) of w × h, read from `read(x, y)` of the mask at W × H by
// interpolate_bilinear(): the mask and its quantised guide, each sampled as darktable
// samples the full-resolution image and its quantised copy.
float2 grid_sample(Taps t, float nw, float ne, float sw, float se, MaskParams m)
{
    float value = interpolate(t, nw, ne, sw, se);
    float guide = interpolate(t, guide_of(nw, m), guide_of(ne, m), guide_of(sw, m), guide_of(se, m));
    return float2(value, guide);
}

// Without iterating: the grid from the input, the compensated mask computed at the four
// nodes. In a tile, the samples whose north-west node it holds, but in its last column
// and row unless they are the image's: an export's first-round tiles overlap by a pixel
// to the right and below, so each sample is computed once, from nodes the tile holds.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_downsample(uint3 id: SV_DispatchThreadID)
{
    MaskParams m = params.mask;
    if (id.x >= m.grid_width || id.y >= m.grid_height)
        return;
    Taps t = bilinear(id.xy, uint2(m.width, m.height), uint2(m.grid_width, m.grid_height));
    uint2 corner = corner();
    uint2 size = uint2(m.input_width, m.input_height);
    uint2 owned = select(corner + size < uint2(m.width, m.height), size - 1, size);
    if (t.x_prev < corner.x || t.y_prev < corner.y || t.x_prev >= corner.x + owned.x
        || t.y_prev >= corner.y + owned.y)
        return;
    uint north = (t.y_prev - corner.y) * size.x;
    uint south = (t.y_next - corner.y) * size.x;
    uint west = t.x_prev - corner.x;
    uint east = t.x_next - corner.x;
    float nw = compensated(input[north + west].rgb, m);
    float ne = compensated(input[north + east].rgb, m);
    float sw = compensated(input[south + west].rgb, m);
    float se = compensated(input[south + east].rgb, m);
    samples[id.y * m.grid_width + id.x] = grid_sample(t, nw, ne, sw, se, m);
}

// When iterating: the grid from the mask the earlier iterations left.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_downsample_mask(uint3 id: SV_DispatchThreadID)
{
    MaskParams m = params.mask;
    if (id.x >= m.grid_width || id.y >= m.grid_height)
        return;
    Taps t = bilinear(id.xy, uint2(m.width, m.height), uint2(m.grid_width, m.grid_height));
    float nw = mask[t.y_prev * m.width + t.x_prev];
    float ne = mask[t.y_prev * m.width + t.x_next];
    float sw = mask[t.y_next * m.width + t.x_prev];
    float se = mask[t.y_next * m.width + t.x_next];
    samples[id.y * m.grid_width + id.x] = grid_sample(t, nw, ne, sw, se, m);
}

// The guide, the mask and their product at a grid sample: the guide is the quantised
// mask, or the mask itself without quantisation.
float3 channels_of(float2 sample)
{
    return float3(sample.y, sample.x, sample.x * sample.y);
}

// The range passes' grid samples and scratch: the partial results, two per workgroup,
// and the ranges.
struct Ranges : IEigfRanges
{
    float3 channels(uint i)
    {
        return channels_of(samples[i]);
    }

    float4 low(uint k)
    {
        return partials[2 * k];
    }

    float4 high(uint k)
    {
        return partials[2 * k + 1];
    }

    void write_partial(uint k, float4 low, float4 high)
    {
        partials[2 * k] = low;
        partials[2 * k + 1] = high;
    }

    void write_ranges(float4 guide, float4 mask)
    {
        ranges[0] = guide;
        ranges[1] = mask;
    }
};

// The ranges' first pass (decision 15): each workgroup's minima and maxima of the guide,
// the mask and their product over its grid samples.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_range_partial(uint3 id: SV_DispatchThreadID, uint3 group: SV_GroupID, uint t: SV_GroupIndex)
{
    MaskParams m = params.mask;
    Ranges r;
    eigf_partial_ranges(r, id.xy, uint2(m.grid_width, m.grid_height), t,
                        group.y * m.partials_across + group.x);
}

// The ranges' second pass, one workgroup: the partial results combined. Writes the
// guide's and its square's minima, then maxima, then the mask's and the product's.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_range(uint t: SV_GroupIndex)
{
    Ranges r;
    eigf_combine_ranges(r, params.mask.partials, t);
}

// The Gaussian's coefficients from the uniforms.
Deriche deriche(MaskParams m)
{
    Deriche d;
    d.a0 = m.a.x;
    d.a1 = m.a.y;
    d.a2 = m.a.z;
    d.a3 = m.a.w;
    d.b1 = m.b.x;
    d.b2 = m.b.y;
    d.coefp = m.b.z;
    d.coefn = m.b.w;
    return d;
}

// The two channels the guide's blur and the mask's blur take at a sample, clamped to
// their ranges: the guide and its square, or the mask and the product.
float2 guide_channels(float2 sample, float4 range)
{
    float g = sample.y;
    return clampf2(float2(g, g * g), range.xy, range.zw);
}

float2 mask_channels(float2 sample, float4 range)
{
    return clampf2(float2(sample.x, sample.x * sample.y), range.xy, range.zw);
}

// A grid column for the vertical pass: the samples' channels read, the blurred ones
// written to the column buffers.
struct Column : IEigfLine
{
    uint column;
    uint width;
    float4 range_guide;
    float4 range_mask;

    float2 guide(uint i)
    {
        return guide_channels(samples[i * width + column], range_guide);
    }

    float2 mask(uint i)
    {
        return mask_channels(samples[i * width + column], range_mask);
    }

    void store_guide(uint i, float2 sum)
    {
        columns_guide[i * width + column] = sum;
    }

    void store_mask(uint i, float2 sum)
    {
        columns_mask[i * width + column] = sum;
    }

    float2 add_guide(uint i, float2 sum)
    {
        uint at = i * width + column;
        float2 total = columns_guide[at] + sum;
        columns_guide[at] = total;
        return total;
    }

    void add_mask(uint i, float2 sum, float2 guide)
    {
        uint at = i * width + column;
        columns_mask[at] = columns_mask[at] + sum;
    }
};

// dt_gaussian_blur()'s vertical pass, one invocation per grid column. The guide's two
// channels, and with quantisation the mask's.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_columns(uint3 id: SV_DispatchThreadID)
{
    MaskParams m = params.mask;
    uint column = id.y * 16 + id.x;
    if (column >= m.grid_width)
        return;
    Column line = { column, m.grid_width, ranges[0], ranges[1] };
    eigf_blur_line(line, deriche(m), m.grid_height, m.quantised != 0);
}

// A grid row for the horizontal pass: the vertical pass's output read clamped to the same
// ranges, the statistics written. The mask's channels only with quantisation: their
// buffers are 16 bytes otherwise.
struct Row : IEigfLine
{
    uint start;
    float4 range_guide;
    float4 range_mask;

    float2 guide(uint i)
    {
        return clampf2(columns_guide[start + i], range_guide.xy, range_guide.zw);
    }

    float2 mask(uint i)
    {
        return clampf2(columns_mask[start + i], range_mask.xy, range_mask.zw);
    }

    void store_guide(uint i, float2 sum)
    {
        statistics_guide[start + i] = sum;
    }

    void store_mask(uint i, float2 sum)
    {
        statistics_mask[start + i] = sum;
    }

    // The average, and the variance: the blurred square less the average's square.
    float2 add_guide(uint i, float2 sum)
    {
        float2 guide = statistics_guide[start + i] + sum;
        statistics_guide[start + i] = float2(guide.x, guide.y - guide.x * guide.x);
        return guide;
    }

    // The mask's average, and the covariance: the blurred product less the product of
    // the averages.
    void add_mask(uint i, float2 sum, float2 guide)
    {
        float2 masked = statistics_mask[start + i] + sum;
        statistics_mask[start + i] = float2(masked.x, masked.y - guide.x * masked.x);
    }
};

// dt_gaussian_blur()'s horizontal pass, one invocation per grid row, then
// eigf_variance_analysis()'s variance and covariance from the blurred channels.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_rows(uint3 id: SV_DispatchThreadID)
{
    MaskParams m = params.mask;
    uint row = id.y * 16 + id.x;
    if (row >= m.grid_height)
        return;
    Row line = { row * m.grid_width, ranges[0], ranges[1] };
    eigf_blur_line(line, deriche(m), m.grid_width, m.quantised != 0);
}

// Every iteration's blend but the last, which main does: the mask at W × H blended
// linearly in place, as fast_eigf_surface_blur() blends its intermediate images.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_blend(uint3 id: SV_DispatchThreadID)
{
    MaskParams m = params.mask;
    if (id.x >= m.width || id.y >= m.height)
        return;
    uint at = id.y * m.width + id.x;
    mask[at] = eigf_blend_at(mask[at], id.xy, m, false);
}

// The readout mask_histogram (decision 19; docs/engine.md, Readouts): the mask each pixel
// of the input gets, as main computes it, unclamped, counted into darktable's extended
// histogram, 512 bins over -10 to +6 EV, as compute_log_histogram_and_stats() bins
// thumb_preview_buf. The engine dispatches it in the viewport alone, after the mask's
// whole-image passes, with the mask's uniforms, and clears the counts first. Counts are
// integers, so atomics add them: first in workgroup memory, then each workgroup's
// non-zero bins into the counts buffer. Each invocation counts COUNT_BLOCK x COUNT_BLOCK
// pixels, COUNT_STEP apart, so a workgroup counts 64 x 64; the pass header's size is the
// invocations, and the input's is the mask's input_width and input_height.
static const uint HISTOGRAM_BINS = 512;
static const uint COUNT_BLOCK = 4;
static const uint COUNT_STEP = 16;

[[vk::binding(18, 0)]] RWStructuredBuffer<Atomic<uint>> counts;

groupshared Atomic<uint> shared_counts[HISTOGRAM_BINS];

// darktable's bin, CLAMP((int)(((log2f(L) + 10) / 16) * 512), 0, 511): limited as a float
// before it is converted, since a float beyond a uint's range converts differently on
// different GPUs, and as an integer after, since a NaN converts to whatever the GPU chooses.
uint histogram_bin(float mask)
{
    float at = (log2(mask) + 10.0) / 16.0 * float(HISTOGRAM_BINS);
    return min(uint(clamp(at, 0.0, float(HISTOGRAM_BINS - 1))), HISTOGRAM_BINS - 1);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void mask_histogram(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID, uint index: SV_GroupIndex)
{
    for (uint i = index; i < HISTOGRAM_BINS; i += 256)
        shared_counts[i].store(0);
    GroupMemoryBarrierWithGroupSync();
    MaskParams m = params.mask;
    uint2 size = uint2(m.input_width, m.input_height);
    uint2 first = group.xy * (COUNT_BLOCK * COUNT_STEP) + local.xy;
    for (uint by = 0; by < COUNT_BLOCK; by++)
    {
        for (uint bx = 0; bx < COUNT_BLOCK; bx++)
        {
            uint2 at = first + uint2(bx, by) * COUNT_STEP;
            if (at.x < size.x && at.y < size.y)
            {
                float3 rgb = input[at.y * size.x + at.x].rgb;
                shared_counts[histogram_bin(mask_value(rgb, corner() + at, m))].add(1);
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();
    for (uint i = index; i < HISTOGRAM_BINS; i += 256)
    {
        uint count = shared_counts[i].load();
        if (count != 0)
            counts[i].add(count);
    }
}

// The readout mask_at (decision 139; docs/engine.md, Readouts at places): the mask each
// pixel of the input gets, as main computes it, read at MASK_AT_PLACES places of the
// input, the block the engine writes. A point is darktable's get_luminance_from_buffer(),
// the 3 × 3 Gaussian of the mask round its pixel, which the decode takes the log2 of, as
// darktable's cursor does; an area its pixels' zones, log2 of each one's mask, as each
// workgroup's count, sum, least and greatest, which the decode folds in a fixed order.
// The engine dispatches it in the viewport alone, after the mask's whole-image passes,
// with the mask's uniforms, over the whole input, as mask_histogram counts it, and
// clears the counts first. The counts hold for each place its kind and a point's read,
// then for each place each workgroup's MASK_AT_PARTIAL words; a place missed or a point
// off the input leaves its kind 0, an area off the input its counts 0.
static const int MASK_AT_PLACES = 2;
static const uint MASK_AT_HEADER = 2;
static const uint MASK_AT_PARTIAL = 4;
// What a workgroup counts across and down: COUNT_BLOCK x COUNT_BLOCK pixels an invocation.
static const uint COUNT_SIDE = COUNT_BLOCK * COUNT_STEP;
static const float FLT_MAX = 3.402823466e38;
// darktable's gauss_kernel, a row at the edge of the 3 x 3 and the centre's row.
static const float3 GAUSS_EDGE = float3(0.076555024, 0.124401914, 0.076555024);
static const float3 GAUSS_CENTRE = float3(0.124401914, 0.196172249, 0.124401914);

[[vk::binding(19, 0)]] ConstantBuffer<ReadoutPlaces<MASK_AT_PLACES>> places;

// Each invocation's sum, least, greatest and count of zones, for the workgroup's sum.
groupshared float4 shared_zones[256];

// The mask at pixel `at` of the input, as main computes it there.
float input_mask(uint2 at, MaskParams m)
{
    return mask_value(input[at.y * m.input_width + at.x].rgb, corner() + at, m);
}

// darktable's get_luminance_from_buffer() at pixel `at` of the input: the mask's 3 x 3
// Gaussian, the rows and columns past the input's edges clamped to them, added in
// darktable's order.
float gaussian_read(uint2 at, MaskParams m)
{
    uint2 last = uint2(m.input_width, m.input_height) - 1;
    uint3 xs = uint3(max(at.x, 1) - 1, at.x, min(at.x + 1, last.x));
    uint3 ys = uint3(max(at.y, 1) - 1, at.y, min(at.y + 1, last.y));
    float luminance = 0.0;
    for (uint i = 0; i < 3; i++)
    {
        float3 weights = i == 1 ? GAUSS_CENTRE : GAUSS_EDGE;
        for (uint j = 0; j < 3; j++)
            luminance += input_mask(uint2(xs[j], ys[i]), m) * weights[j];
    }
    return luminance;
}

// Two counts of zones together: the sums, the least, the greatest and the counts.
float4 joined(float4 a, float4 b)
{
    return float4(a.x + b.x, min(a.y, b.y), max(a.z, b.z), a.w + b.w);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void mask_at(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID, uint index: SV_GroupIndex)
{
    MaskParams m = params.mask;
    uint2 size = uint2(m.input_width, m.input_height);
    uint2 groups = (size + COUNT_SIDE - 1) / COUNT_SIDE;
    uint partial = group.y * groups.x + group.x;
    uint2 first = group.xy * COUNT_SIDE + local.xy;
    for (uint p = 0; p < MASK_AT_PLACES; p++)
    {
        ReadoutPlace place = places.places[p];
        uint kind = place.kind.x;
        // The area's pixels this invocation holds, within the input.
        uint2 from = place.bounds.xy;
        uint2 to = min(place.bounds.zw, size);
        float4 zones = float4(0.0, FLT_MAX, -FLT_MAX, 0.0);
        if (kind == PLACE_AREA)
        {
            for (uint by = 0; by < COUNT_BLOCK; by++)
            {
                for (uint bx = 0; bx < COUNT_BLOCK; bx++)
                {
                    uint2 at = first + uint2(bx, by) * COUNT_STEP;
                    if (all(at >= from) && all(at < to))
                    {
                        float zone = log2(input_mask(at, m));
                        zones = joined(zones, float4(zone, zone, zone, 1.0));
                    }
                }
            }
        }
        shared_zones[index] = zones;
        GroupMemoryBarrierWithGroupSync();
        for (uint stride = 128; stride > 0; stride /= 2)
        {
            if (index < stride)
                shared_zones[index] = joined(shared_zones[index], shared_zones[index + stride]);
            GroupMemoryBarrierWithGroupSync();
        }
        if (index == 0)
        {
            float4 total = shared_zones[0];
            if (total.w > 0.0)
            {
                uint at = MASK_AT_HEADER * MASK_AT_PLACES
                    + (p * groups.x * groups.y + partial) * MASK_AT_PARTIAL;
                counts[at].store(uint(total.w));
                counts[at + 1].store(asuint(total.x));
                counts[at + 2].store(asuint(total.y));
                counts[at + 3].store(asuint(total.z));
            }
            if (partial == 0)
            {
                uint header = p * MASK_AT_HEADER;
                if (kind == PLACE_AREA)
                    counts[header].store(PLACE_AREA);
                if (kind == PLACE_POINT && all(from < size))
                {
                    counts[header].store(PLACE_POINT);
                    counts[header + 1].store(asuint(gaussian_read(from, m)));
                }
            }
        }
    }
}

// Derivative entry points, both per pixel, with parameters ordered as the directions:
// direction0 to direction3, each the derivative of the output with respect to the band
// gains moved along it, EV per unit, at the settings. The mask does not depend on the
// bands, so it is a constant, read as main reads it.
[[vk::binding(8, 0)]] StructuredBuffer<float4> derivative_in;
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> derivative_out;

// Reverse mode: given dLoss/dOutput, the gradient of the loss along the directions.
[shader("compute")]
[numthreads(16, 16, 1)]
void toneequal_backward(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    ToneEqualParams p = params.tone_equal;
    float3 rgb = input[i].rgb;
    Bands settings = { 0.0, 0.0, 0.0, 0.0 };
    var t = diffPair(settings);
    Gaussians g = gaussians(mask_exposure(rgb, place(id), params.mask), p);
    bwd_diff(toneequal)(rgb, g, p, t, derivative_in[i].rgb);
    derivative_out[i] = float4(t.d.t0, t.d.t1, t.d.t2, t.d.t3);
}

// Forward mode: given a direction in t, the directional derivative of the output.
// Checks the reverse mode: for any direction v and output weights w, w · (J v) must
// equal (Jᵀ w) · v.
[shader("compute")]
[numthreads(16, 16, 1)]
void toneequal_forward_diff(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    ToneEqualParams p = params.tone_equal;
    float3 rgb = input[i].rgb;
    float4 v = derivative_in[i];
    Bands settings = { 0.0, 0.0, 0.0, 0.0 };
    Bands.Differential direction;
    direction.t0 = v.x;
    direction.t1 = v.y;
    direction.t2 = v.z;
    direction.t3 = v.w;
    Gaussians g = gaussians(mask_exposure(rgb, place(id), params.mask), p);
    let result = fwd_diff(toneequal)(rgb, g, p, diffPair(settings, direction));
    derivative_out[i] = float4(result.d, 0.0);
}
