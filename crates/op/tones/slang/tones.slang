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

// Tones, an operation of Apertrust's own (decision 131; docs/tools/tones.md): one gain a
// pixel, 2^s, s the four sliders' shifts in stops, each times a weight placed by the
// photo's own median, top and floor. Highlights and Shadows read a guide at the pixel's
// place, Whites and Blacks the pixel's own Y. Its CPU reference is src/reference.rs, its
// constants src/response.rs, its passes' order `prepare` in src/setup.rs.
//
// Four stages, every pass before main a whole-image pass (decision 15) over the whole
// image at the pipe's scale, W × H, into scratch, with no readback:
//
// 1. grid: the input's linear Y, floored, area-averaged into a grid of fixed size,
//    w × h, its long edge 1,024 cells; the one pass that reads the input, which an
//    export's first round of tiles runs in each tile, the rest running once after it
//    (docs/engine.md, Tiling);
// 2. eigf_range_partial, eigf_range, eigf_columns, eigf_rows, eigf_blend: the tone
//    equalizer's EIGF filter on the grid's linear Y without quantisation, darktable's
//    fast_eigf_surface_blur(), its statistics on the grid downsampled by 4, read from the
//    cells as interpolate_bilinear() samples them: the guide;
// 3. select_begin, then select_count and select_scan for each of three digits, for each
//    anchor: the guide's median, top and floor, each one cell's value, exactly, by radix
//    select;
// 4. main: the guide read bilinearly at the pixel's place, the four weights, the gain.
//
// Only main's uniforms hold the shifts and the ramps, so a slider's drag reruns main
// alone, the viewport keeping the rest's results.

import pass;
import eigf;
import select;

// The four shifts, in stops: what the derivative entry points differentiate against.
struct Shifts : IDifferentiable
{
    float highlights;
    float shadows;
    float whites;
    float blacks;
};

// Version 1's ramps, from src/response.rs: main's alone, zero in every other pass.
struct Ramps
{
    // The fraction of each ramp's width eased at each end; Whites' and Blacks' least
    // distance from the median; where Shadows' weight reaches 0, EV above the median.
    float ease;
    float gap;
    float shadows_end;
    float pad;
    // The widths, EV: Highlights, Shadows, Whites, Blacks.
    float4 widths;
};

// What the guide's and the statistic's passes read, and main with them; never a slider.
struct GuideParams
{
    // The whole image at the pipe's scale, the grid, and the EIGF's downsampled grid.
    uint width;
    uint height;
    uint grid_width;
    uint grid_height;
    uint samples_width;
    uint samples_height;
    // The range pass's workgroups across, and in all.
    uint partials_across;
    uint partials;
    // The statistic's pass: its anchor (0 median, 1 top, 2 floor), its digit, 0 to 2,
    // and the anchor's rank among the cells.
    uint anchor;
    uint digit;
    uint rank;
    // The EIGF's regularisation, 1 / feathering.
    float feathering;
    // The floor and the limit on Y wherever it feeds the guide or a weight.
    float floor;
    float limit;
    // The part of the whole image the input holds, from the pass header's origin: all of
    // it, or a tile of an export's first round.
    uint input_width;
    uint input_height;
    // The working space's Y row, then 0.
    float4 luminance;
    // The Gaussian on the downsampled grid, darktable's _compute_gauss_params().
    float4 a;
    float4 b;
};

struct Params
{
    PassHeader pass;
    Shifts shifts;
    Ramps ramps;
    GuideParams guide;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;

// The scratch buffers: the grid's linear Y; the range pass's partial results, two per
// workgroup (the minima, then the maxima), and the ranges, the guide's and its square's
// minima then maxima, then the mask's, which no quantisation leaves unused; the column
// walk's sums and the statistics, the average and the variance, on the downsampled grid;
// the guide, linear Y per cell; the selection's bins; and its state: the prefix and the
// rank, then from word 4 the anchors as float bits.
[[vk::binding(10, 0)]] RWStructuredBuffer<float> cells;
[[vk::binding(11, 0)]] RWStructuredBuffer<float4> partials;
[[vk::binding(12, 0)]] RWStructuredBuffer<float4> ranges;
[[vk::binding(13, 0)]] RWStructuredBuffer<float2> columns;
[[vk::binding(14, 0)]] RWStructuredBuffer<float2> statistics;
[[vk::binding(15, 0)]] RWStructuredBuffer<float> guide;
[[vk::binding(16, 0)]] RWStructuredBuffer<Atomic<uint>> bins;
[[vk::binding(17, 0)]] RWStructuredBuffer<uint> state;

// The words of `state`.
static const uint PREFIX = 0;
static const uint RANK = 1;
static const uint ANCHORS = 4;
static const uint MEDIAN = 0;
static const uint TOP = 1;
static const uint FLOOR = 2;

// Y as the guide and the weights see it.
float floored(float y, GuideParams g)
{
    return clamp(y, g.floor, g.limit);
}

// ---------------------------------------------------------------------------------
// 1. The grid: each cell the mean of the floored Y of the pixels it covers, each weighted
// by the area it shares with the cell, so a grid finer than the image samples it as a
// box filter would. In a tile, the cells whose every pixel the tile holds: an export's
// first-round tiles reach past their right and bottom edges by the widest cell
// (src/setup.rs, overlap), so the tile holding a cell's first pixel computes it
// whole, and a cell two tiles hold is computed alike in both.

[shader("compute")]
[numthreads(16, 16, 1)]
void grid(uint3 id: SV_DispatchThreadID)
{
    GuideParams g = params.guide;
    if (id.x >= g.grid_width || id.y >= g.grid_height)
        return;
    float sx = float(g.width) / float(g.grid_width);
    float sy = float(g.height) / float(g.grid_height);
    float x0 = float(id.x) * sx;
    float x1 = float(id.x + 1) * sx;
    float y0 = float(id.y) * sy;
    float y1 = float(id.y + 1) * sy;
    uint px0 = uint(floor(x0));
    uint px1 = min(uint(ceil(x1)), g.width);
    uint py0 = uint(floor(y0));
    uint py1 = min(uint(ceil(y1)), g.height);
    uint2 corner = uint2(params.pass.origin_x, params.pass.origin_y);
    if (px0 < corner.x || py0 < corner.y || px1 > corner.x + g.input_width
        || py1 > corner.y + g.input_height)
        return;
    float sum = 0.0;
    float weight = 0.0;
    for (uint py = py0; py < py1; py++)
    {
        float wy = min(y1, float(py + 1)) - max(y0, float(py));
        for (uint px = px0; px < px1; px++)
        {
            float wx = min(x1, float(px + 1)) - max(x0, float(px));
            float w = wx * wy;
            uint i = (py - corner.y) * g.input_width + px - corner.x;
            sum += w * floored(dot(input[i].rgb, g.luminance.xyz), g);
            weight += w;
        }
    }
    cells[id.y * g.grid_width + id.x] = floored(sum / weight, g);
}

// ---------------------------------------------------------------------------------
// 2. The EIGF filter on the grid (eigf.slang), without quantisation: the guide is the
// grid's Y itself.

// The downsampled grid's sample i, read from the cells as interpolate_bilinear()
// downsamples them.
float downsampled(uint i, GuideParams g)
{
    uint2 at = uint2(i % g.samples_width, i / g.samples_width);
    uint w = g.grid_width;
    Taps t = bilinear(at, uint2(w, g.grid_height), uint2(g.samples_width, g.samples_height));
    return interpolate(t, cells[t.y_prev * w + t.x_prev], cells[t.y_prev * w + t.x_next],
                       cells[t.y_next * w + t.x_prev], cells[t.y_next * w + t.x_next]);
}

// The range passes' samples and scratch: the guide, the mask and their product are the
// sample, the sample and its square.
struct Ranges : IEigfRanges
{
    float3 channels(uint i)
    {
        float s = downsampled(i, params.guide);
        return float3(s, s, s * s);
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

// The ranges' first pass: each workgroup's minima and maxima over its samples.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_range_partial(uint3 id: SV_DispatchThreadID, uint3 group: SV_GroupID, uint t: SV_GroupIndex)
{
    GuideParams g = params.guide;
    Ranges r;
    eigf_partial_ranges(r, id.xy, uint2(g.samples_width, g.samples_height), t,
                        group.y * g.partials_across + group.x);
}

// The ranges' second pass, one workgroup: the partial results combined.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_range(uint t: SV_GroupIndex)
{
    Ranges r;
    eigf_combine_ranges(r, params.guide.partials, t);
}

// The Gaussian's coefficients from the uniforms.
Deriche deriche(GuideParams g)
{
    Deriche d;
    d.a0 = g.a.x;
    d.a1 = g.a.y;
    d.a2 = g.a.z;
    d.a3 = g.a.w;
    d.b1 = g.b.x;
    d.b2 = g.b.y;
    d.coefp = g.b.z;
    d.coefn = g.b.w;
    return d;
}

// A column of the downsampled grid for the vertical pass: the sample and its square,
// clamped to their ranges, read; the sums written to `columns`. No quantisation, so no
// mask's channels.
struct Column : IEigfLine
{
    uint column;
    float4 range;

    float2 guide(uint i)
    {
        float s = downsampled(i * params.guide.samples_width + column, params.guide);
        return clampf2(float2(s, s * s), range.xy, range.zw);
    }

    float2 mask(uint i)
    {
        return float2(0.0);
    }

    void store_guide(uint i, float2 sum)
    {
        columns[i * params.guide.samples_width + column] = sum;
    }

    void store_mask(uint i, float2 sum) {}

    float2 add_guide(uint i, float2 sum)
    {
        uint at = i * params.guide.samples_width + column;
        float2 total = columns[at] + sum;
        columns[at] = total;
        return total;
    }

    void add_mask(uint i, float2 sum, float2 guide) {}
};

// dt_gaussian_blur()'s vertical pass, one invocation per column.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_columns(uint3 id: SV_DispatchThreadID)
{
    GuideParams g = params.guide;
    uint column = id.y * 16 + id.x;
    if (column >= g.samples_width)
        return;
    Column line = { column, ranges[0] };
    eigf_blur_line(line, deriche(g), g.samples_height, false);
}

// A row for the horizontal pass: the vertical pass's sums read clamped to the same
// ranges, the statistics written.
struct Row : IEigfLine
{
    uint start;
    float4 range;

    float2 guide(uint i)
    {
        return clampf2(columns[start + i], range.xy, range.zw);
    }

    float2 mask(uint i)
    {
        return float2(0.0);
    }

    void store_guide(uint i, float2 sum)
    {
        statistics[start + i] = sum;
    }

    void store_mask(uint i, float2 sum) {}

    // The average, and the variance: the blurred square less the average's square.
    float2 add_guide(uint i, float2 sum)
    {
        float2 total = statistics[start + i] + sum;
        statistics[start + i] = float2(total.x, total.y - total.x * total.x);
        return total;
    }

    void add_mask(uint i, float2 sum, float2 guide) {}
};

// dt_gaussian_blur()'s horizontal pass, one invocation per row, then
// eigf_variance_analysis_no_mask()'s variance.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_rows(uint3 id: SV_DispatchThreadID)
{
    GuideParams g = params.guide;
    uint row = id.y * 16 + id.x;
    if (row >= g.samples_height)
        return;
    Row line = { row * g.samples_width, ranges[0] };
    eigf_blur_line(line, deriche(g), g.samples_width, false);
}

// eigf_blending_no_mask() on each cell, the statistics upsampled to it, then the blend's
// floor: the guide.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_blend(uint3 id: SV_DispatchThreadID)
{
    GuideParams g = params.guide;
    if (id.x >= g.grid_width || id.y >= g.grid_height)
        return;
    uint w = g.samples_width;
    Taps t = bilinear(id.xy, uint2(w, g.samples_height), uint2(g.grid_width, g.grid_height));
    float2 s = interpolate2(t, statistics[t.y_prev * w + t.x_prev], statistics[t.y_prev * w + t.x_next],
                            statistics[t.y_next * w + t.x_prev], statistics[t.y_next * w + t.x_next]);
    uint i = id.y * g.grid_width + id.x;
    float image = cells[i];
    guide[i] = blend(image, eigf_no_mask(image, s.x, s.y, g.feathering), false);
}

// ---------------------------------------------------------------------------------
// 3. The anchors, by radix select among the guide's cells (select.slang).

// The selection's bins and its running prefix and rank.
struct Selection : ISelectState
{
    uint bin(uint k)
    {
        return bins[k].load();
    }

    void add_to_bin(uint k, uint count)
    {
        bins[k].add(count);
    }

    void clear_bin(uint k)
    {
        bins[k].store(0u);
    }

    uint prefix()
    {
        return state[PREFIX];
    }

    uint rank()
    {
        return state[RANK];
    }

    void set(uint prefix, uint rank)
    {
        state[PREFIX] = prefix;
        state[RANK] = rank;
    }
};

// Every cell of the guide.
struct Cells : ISelectValues
{
    uint width;

    bool value(uint2 at, out float value)
    {
        value = guide[at.y * width + at.x];
        return true;
    }
};

// Clears the bins and starts the anchor's selection.
[shader("compute")]
[numthreads(16, 16, 1)]
void select_begin(uint t: SV_GroupIndex)
{
    Selection s;
    select_start(s, params.guide.rank, t);
}

// Counts this digit of the cells whose higher digits match the prefix.
[shader("compute")]
[numthreads(16, 16, 1)]
void select_count(uint3 id: SV_DispatchThreadID, uint t: SV_GroupIndex)
{
    GuideParams g = params.guide;
    Selection s;
    Cells values = { g.grid_width };
    count_digit(s, values, g.digit, id.xy, uint2(g.grid_width, g.grid_height), t);
}

// One workgroup: the bin the rank falls in; after the last digit, the anchor.
[shader("compute")]
[numthreads(16, 16, 1)]
void select_scan(uint t: SV_GroupIndex)
{
    GuideParams g = params.guide;
    Selection s;
    uint prefix;
    uint rank;
    if (scan_digit(s, g.digit, t, prefix, rank) && g.digit == 2u)
        state[ANCHORS + g.anchor] = asuint(from_order_key(prefix));
}

// ---------------------------------------------------------------------------------
// 4. main: the gain.

// What a pixel's weights read besides its own Y, held constant by the derivatives as
// the tone equalizer's mask is: log2 of the guide at its place, and of the anchors.
struct Guide
{
    float guide;
    float median;
    float top;
    float floor;
};

// The pixel at `at` in the whole image at the pipe's scale: the guide read bilinearly
// there, as interpolate_bilinear() upsamples, and the anchors.
Guide guide_at(uint2 at, GuideParams g)
{
    uint w = g.grid_width;
    Taps t = bilinear(at, uint2(w, g.grid_height), uint2(g.width, g.height));
    float linear = interpolate(t, guide[t.y_prev * w + t.x_prev], guide[t.y_prev * w + t.x_next],
                               guide[t.y_next * w + t.x_prev], guide[t.y_next * w + t.x_next]);
    Guide at_pixel;
    at_pixel.guide = log2(floored(linear, g));
    at_pixel.median = log2(asfloat(state[ANCHORS + MEDIAN]));
    at_pixel.top = log2(asfloat(state[ANCHORS + TOP]));
    at_pixel.floor = log2(asfloat(state[ANCHORS + FLOOR]));
    return at_pixel;
}

// The ramp from 0 at u = 0 to 1 at u = 1: quadratic over a fraction `e` at each end,
// linear between at slope 1 / (1 - e), so the weight and its slope are continuous.
[Differentiable]
float ramp(float u, no_diff float e)
{
    float k = 1.0 / (1.0 - e);
    if (u <= 0.0)
        return 0.0;
    if (u >= 1.0)
        return 1.0;
    if (u < e)
        return k * u * u / (2.0 * e);
    if (u > 1.0 - e)
        return 1.0 - k * (1.0 - u) * (1.0 - u) / (2.0 * e);
    return k * (u - 0.5 * e);
}

// 2^s, exactly 1 where s is 0, since exp2 does not promise it there; the branch's
// 1 + s ln 2 keeps the derivative, ln 2 · 2^s, at 0 too.
[Differentiable]
float gain(float s)
{
    if (s == 0.0)
        return 1.0 + s * 0.69314718055994531;
    return exp2(s);
}

// The per-pixel function: the pixel's own Y taken to log2, the four weights, every
// channel times the gain. Derivatives flow to the shifts and, through Whites' and
// Blacks' weights, to the pixel.
[Differentiable]
float3 tones(float3 rgb, Shifts p, no_diff Guide at, no_diff Ramps r, no_diff GuideParams g)
{
    float y = log2(clamp(dot(rgb, g.luminance.xyz), g.floor, g.limit));
    float4 w = r.widths;
    float highlights = ramp((at.guide - at.median) / w.x, r.ease);
    float shadows = 1.0 - ramp((at.guide - (at.median + r.shadows_end - w.y)) / w.y, r.ease);
    float whites_full = max(at.top, at.median + r.gap + w.z);
    float whites = ramp((y - (whites_full - w.z)) / w.z, r.ease);
    float blacks_full = min(at.floor, at.median - r.gap - w.w);
    float blacks = 1.0 - ramp((y - blacks_full) / w.w, r.ease);
    float s = p.highlights * highlights + p.shadows * shadows + p.whites * whites + p.blacks * blacks;
    return rgb * gain(s);
}

// The pixel's place in the whole image at the pipe's scale.
uint2 place(uint3 id)
{
    return uint2(params.pass.origin_x + id.x, params.pass.origin_y + id.y);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    GuideParams g = params.guide;
    Guide at = guide_at(place(id), g);
    float4 pixel = input[i];
    float3 rgb = pixel.rgb;
    for (uint k = 0; k < params.pass.repeat; k++)
        rgb = tones(rgb, params.shifts, at, params.ramps, g);
    output[i] = float4(rgb, pixel.a);
}

// Derivative entry points, both per pixel, with parameters ordered as Shifts: highlights,
// shadows, whites, blacks, each in stops. The guide and the anchors are constants, read
// as main reads them.
[[vk::binding(8, 0)]] StructuredBuffer<float4> derivative_in;
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> derivative_out;

// Reverse mode: given dLoss/dOutput, the gradient of the loss with respect to the shifts.
[shader("compute")]
[numthreads(16, 16, 1)]
void tones_backward(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    GuideParams g = params.guide;
    Guide at = guide_at(place(id), g);
    var rgb = diffPair(input[i].rgb);
    var p = diffPair(params.shifts);
    bwd_diff(tones)(rgb, p, at, params.ramps, g, derivative_in[i].rgb);
    derivative_out[i] = float4(p.d.highlights, p.d.shadows, p.d.whites, p.d.blacks);
}

// Forward mode: given a direction in the shifts, the directional derivative of the
// output. Checks the reverse mode: for any direction v and output weights w, w · (J v)
// must equal (Jᵀ w) · v.
[shader("compute")]
[numthreads(16, 16, 1)]
void tones_forward_diff(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    GuideParams g = params.guide;
    Guide at = guide_at(place(id), g);
    float4 v = derivative_in[i];
    Shifts.Differential direction;
    direction.highlights = v.x;
    direction.shadows = v.y;
    direction.whites = v.z;
    direction.blacks = v.w;
    let result = fwd_diff(tones)(diffPair(input[i].rgb, float3(0.0)), diffPair(params.shifts, direction),
                                 at, params.ramps, g);
    derivative_out[i] = float4(result.d, 0.0);
}
