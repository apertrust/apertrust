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

// Tones, the tuning spike's prototype (decision 131; never merged). Four stages:
//
// 1. grid_fill: the input's linear Y, floored, area-averaged into a grid of fixed size;
// 2. eigf_down, eigf_blur (rows, columns), eigf_blend, per iteration: an EIGF on the
//    grid's linear Y, its statistics on a grid downsampled by 1 to 4 cells, as
//    darktable's fast_eigf_surface_blur() takes them;
// 3. select_begin, select_count, select_scan: the floor, median and top of the guide's
//    cells, exactly, by radix select as haze removal's quantiles;
// 4. main: one gain a pixel, 2^s, s the four sliders' shifts, Highlights and Shadows on
//    the guide read bilinearly at the pixel's place, Whites and Blacks on the pixel's
//    own log2 Y, every ramp placed by the anchors.

import pass;

struct TonesParams
{
    // x, y: the whole image at the pipe's scale; z, w: the grid's cells across and down.
    uint4 image;
    // x, y: the downsampled statistics' cells across and down; z: the blur's axis, 0 rows,
    // 1 columns; w: the cells of the grid per downsampled cell, a side.
    uint4 eigf;
    // x: the blur's sigma in downsampled cells; y: the regularisation, 1 / feathering;
    // z: the floor on Y; w: unused.
    float4 filter;
    // x: the selection, 0 floor, 1 median, 2 top; y: its digit; z: its rank; w: unused.
    uint4 select;
    // main only: Highlights, Shadows, Whites, Blacks, in EV.
    float4 sliders;
    // main only: the ramps' widths in EV, Highlights, Shadows, Whites, Blacks.
    float4 widths;
    // main only: x the gap between the median and Whites' and Blacks' ramps, EV; y the
    // ramps' ease; z the probe (0 off, 1 the pixel's log2 Y, 2 the guide's, 3 the
    // shift); w where Shadows reaches 0, EV above the median.
    float4 shape;
};

struct Params
{
    PassHeader pass;
    TonesParams tones;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;
[[vk::binding(10, 0)]] RWStructuredBuffer<float> grid_in;
[[vk::binding(11, 0)]] RWStructuredBuffer<float> grid_out;
[[vk::binding(12, 0)]] RWStructuredBuffer<float2> stats_in;
[[vk::binding(13, 0)]] RWStructuredBuffer<float2> stats_out;
[[vk::binding(14, 0)]] RWStructuredBuffer<Atomic<uint>> bins;
[[vk::binding(15, 0)]] RWStructuredBuffer<uint> state;

static const uint WORKGROUP = 256;
// The words of `state`: the running prefix and rank, then the anchors' linear Y.
static const uint PREFIX = 0;
static const uint RANK = 1;
static const uint ANCHORS = 4;

// Linear Rec2020 Y, the working space's.
float luminance(float3 rgb)
{
    return dot(rgb, float3(0.2627002, 0.6779981, 0.0593017));
}

float floored(float y)
{
    return clamp(y, params.tones.filter.z, 1.0e6);
}

// ---------------------------------------------------------------------------------
// 1. The grid: each cell the average of the floored Y of the pixels it covers, each
// weighted by the area it shares with the cell, so a grid finer than the image samples
// it as a box filter would.

[shader("compute")]
[numthreads(16, 16, 1)]
void grid_fill(uint3 id: SV_DispatchThreadID)
{
    TonesParams p = params.tones;
    if (id.x >= p.image.z || id.y >= p.image.w)
        return;
    float sx = float(p.image.x) / float(p.image.z);
    float sy = float(p.image.y) / float(p.image.w);
    float x0 = float(id.x) * sx;
    float x1 = float(id.x + 1) * sx;
    float y0 = float(id.y) * sy;
    float y1 = float(id.y + 1) * sy;
    uint px0 = uint(floor(x0));
    uint px1 = min(uint(ceil(x1)), p.image.x);
    uint py0 = uint(floor(y0));
    uint py1 = min(uint(ceil(y1)), p.image.y);
    float sum = 0.0;
    float weight = 0.0;
    for (uint py = py0; py < py1; py++)
    {
        float wy = min(y1, float(py + 1)) - max(y0, float(py));
        for (uint px = px0; px < px1; px++)
        {
            float wx = min(x1, float(px + 1)) - max(x0, float(px));
            float w = wx * wy;
            sum += w * floored(luminance(input[py * p.image.x + px].rgb));
            weight += w;
        }
    }
    grid_out[id.y * p.image.z + id.x] = floored(sum / max(weight, 1.0e-12));
}

// ---------------------------------------------------------------------------------
// 2. The EIGF on the grid.

// The grid's Y and Y² averaged over blocks of eigf.w cells a side.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_down(uint3 id: SV_DispatchThreadID)
{
    TonesParams p = params.tones;
    if (id.x >= p.eigf.x || id.y >= p.eigf.y)
        return;
    uint s = p.eigf.w;
    float2 sum = float2(0.0, 0.0);
    float n = 0.0;
    for (uint dy = 0; dy < s; dy++)
    {
        uint y = id.y * s + dy;
        if (y >= p.image.w)
            break;
        for (uint dx = 0; dx < s; dx++)
        {
            uint x = id.x * s + dx;
            if (x >= p.image.z)
                break;
            float g = grid_in[y * p.image.z + x];
            sum += float2(g, g * g);
            n += 1.0;
        }
    }
    stats_out[id.y * p.eigf.x + id.x] = sum / max(n, 1.0);
}

// A Gaussian along the rows or the columns of the statistics, truncated at 3 sigma and
// normalised over the taps inside the grid.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_blur(uint3 id: SV_DispatchThreadID)
{
    TonesParams p = params.tones;
    if (id.x >= p.eigf.x || id.y >= p.eigf.y)
        return;
    float sigma = p.filter.x;
    int radius = int(ceil(3.0 * sigma));
    bool rows = p.eigf.z == 0u;
    int along = rows ? int(id.x) : int(id.y);
    int length = rows ? int(p.eigf.x) : int(p.eigf.y);
    float2 sum = float2(0.0, 0.0);
    float weight = 0.0;
    float inverse = 1.0 / (2.0 * sigma * sigma);
    for (int k = -radius; k <= radius; k++)
    {
        int at = along + k;
        if (at < 0 || at >= length)
            continue;
        float w = exp(-float(k * k) * inverse);
        uint i = rows ? id.y * p.eigf.x + uint(at) : uint(at) * p.eigf.x + id.x;
        sum += w * stats_in[i];
        weight += w;
    }
    stats_out[id.y * p.eigf.x + id.x] = sum / weight;
}

// Bilinear, centre-aligned: the value of a plane `size` cells at the place `at` of
// a plane `to` cells, both covering the same image.
struct Taps
{
    uint i00;
    uint i10;
    uint i01;
    uint i11;
    float fx;
    float fy;
};

Taps taps(float2 at, uint2 to, uint2 size)
{
    float2 scale = float2(size) / float2(to);
    float2 c = clamp((at + 0.5) * scale - 0.5, float2(0.0, 0.0), float2(size) - 1.0);
    uint x0 = uint(floor(c.x));
    uint y0 = uint(floor(c.y));
    uint x1 = min(x0 + 1, size.x - 1);
    uint y1 = min(y0 + 1, size.y - 1);
    Taps t;
    t.i00 = y0 * size.x + x0;
    t.i10 = y0 * size.x + x1;
    t.i01 = y1 * size.x + x0;
    t.i11 = y1 * size.x + x1;
    t.fx = c.x - float(x0);
    t.fy = c.y - float(y0);
    return t;
}

// darktable's eigf_blending_no_mask() on a cell: the statistics upsampled to it.
[shader("compute")]
[numthreads(16, 16, 1)]
void eigf_blend(uint3 id: SV_DispatchThreadID)
{
    TonesParams p = params.tones;
    if (id.x >= p.image.z || id.y >= p.image.w)
        return;
    Taps t = taps(float2(id.xy), p.image.zw, p.eigf.xy);
    float2 top = lerp(stats_in[t.i00], stats_in[t.i10], t.fx);
    float2 bottom = lerp(stats_in[t.i01], stats_in[t.i11], t.fx);
    float2 m = lerp(top, bottom, t.fy);
    uint i = id.y * p.image.z + id.x;
    float g = grid_in[i];
    float variance = max(m.y - m.x * m.x, 0.0);
    float norm = max(m.x * g, 1.0e-6);
    float nv = variance / norm;
    float a = nv / (nv + p.filter.y);
    grid_out[i] = floored(g * a + m.x * (1.0 - a));
}

// ---------------------------------------------------------------------------------
// 3. The anchors, by radix select over the guide's cells, as haze removal's quantiles:
// three digits of 11, 11 and 10 bits of each positive float's bits.

static const uint BINS = 2048;
static const uint BLOCK = 4;

uint digit_shift(uint digit)
{
    return digit == 0u ? 21u : (digit == 1u ? 10u : 0u);
}

uint digit_bits(uint digit)
{
    return digit == 2u ? 10u : 11u;
}

[shader("compute")]
[numthreads(16, 16, 1)]
void select_begin(uint t: SV_GroupIndex)
{
    for (uint bin = t; bin < BINS; bin += WORKGROUP)
        bins[bin].store(0u);
    if (t == 0u)
    {
        state[PREFIX] = 0u;
        state[RANK] = params.tones.select.z;
    }
}

groupshared Atomic<uint> shared_bins[BINS];

[shader("compute")]
[numthreads(16, 16, 1)]
void select_count(uint3 id: SV_DispatchThreadID, uint t: SV_GroupIndex)
{
    for (uint bin = t; bin < BINS; bin += WORKGROUP)
        shared_bins[bin].store(0u);
    GroupMemoryBarrierWithGroupSync();
    TonesParams p = params.tones;
    uint digit = p.select.y;
    uint mask = (1u << digit_bits(digit)) - 1u;
    uint prefix = state[PREFIX];
    for (uint by = 0u; by < BLOCK; by++)
    {
        for (uint bx = 0u; bx < BLOCK; bx++)
        {
            uint x = BLOCK * id.x + bx;
            uint y = BLOCK * id.y + by;
            if (x >= p.image.z || y >= p.image.w)
                continue;
            uint key = asuint(grid_in[y * p.image.z + x]);
            if (digit == 0u || (key >> digit_shift(digit - 1u)) == prefix)
                shared_bins[(key >> digit_shift(digit)) & mask].add(1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    for (uint bin = t; bin < BINS; bin += WORKGROUP)
    {
        uint count = shared_bins[bin].load();
        if (count != 0u)
            bins[bin].add(count);
    }
}

groupshared uint shared_sums[WORKGROUP];

[shader("compute")]
[numthreads(16, 16, 1)]
void select_scan(uint t: SV_GroupIndex)
{
    uint digit = params.tones.select.y;
    uint per = (1u << digit_bits(digit)) / WORKGROUP;
    uint first = t * per;
    uint rank = state[RANK];
    uint prefix = state[PREFIX];
    uint sum = 0u;
    for (uint k = 0u; k < per; k++)
        sum += bins[first + k].load();
    shared_sums[t] = sum;
    GroupMemoryBarrierWithGroupSync();
    for (uint offset = 1u; offset < WORKGROUP; offset *= 2u)
    {
        uint add = t >= offset ? shared_sums[t - offset] : 0u;
        GroupMemoryBarrierWithGroupSync();
        shared_sums[t] += add;
        GroupMemoryBarrierWithGroupSync();
    }
    uint inclusive = shared_sums[t];
    uint below = inclusive - sum;
    if (rank >= below && rank < inclusive)
    {
        uint bin = first;
        for (uint k = 0u; k < per; k++)
        {
            uint count = bins[first + k].load();
            if (rank < below + count)
            {
                bin = first + k;
                break;
            }
            below += count;
        }
        rank -= below;
        prefix = (prefix << digit_bits(digit)) | bin;
        state[PREFIX] = prefix;
        state[RANK] = rank;
        if (digit == 2u)
            state[ANCHORS + params.tones.select.x] = prefix;
    }
    for (uint k = 0u; k < per; k++)
        bins[first + k].store(0u);
}

// ---------------------------------------------------------------------------------
// 4. main.

// A C1 ramp from 0 at u = 0 to 1 at u = 1: linear in the middle at slope 1 / (1 - e),
// eased over a fraction e at each end.
float ramp(float u, float e)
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

float encode(float v)
{
    return clamp((v + 20.0) / 32.0, 0.0, 1.0);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    TonesParams p = params.tones;
    uint i = id.y * params.pass.width + id.x;
    float4 pixel = input[i];
    float2 at = float2(float(params.pass.origin_x + id.x), float(params.pass.origin_y + id.y));
    Taps t = taps(at, p.image.xy, p.image.zw);
    float g = lerp(lerp(grid_in[t.i00], grid_in[t.i10], t.fx), lerp(grid_in[t.i01], grid_in[t.i11], t.fx), t.fy);
    float xg = log2(floored(g));
    float xp = log2(floored(luminance(pixel.rgb)));
    float f = log2(asfloat(state[ANCHORS]));
    float m = log2(asfloat(state[ANCHORS + 1]));
    float top = log2(asfloat(state[ANCHORS + 2]));
    float e = p.shape.y;
    float gap = p.shape.x;
    float4 w = p.widths;
    float wh = ramp((xg - m) / w.x, e);
    float ws = 1.0 - ramp((xg - m - p.shape.w + w.y) / w.y, e);
    float white_end = max(top, m + gap + w.z);
    float ww = ramp((xp - white_end + w.z) / w.z, e);
    float black_start = min(f, m - gap - w.w);
    float wb = 1.0 - ramp((xp - black_start) / w.w, e);
    float s = p.sliders.x * wh + p.sliders.y * ws + p.sliders.z * ww + p.sliders.w * wb;
    float gain = s == 0.0 ? 1.0 : exp2(s);
    float3 rgb = pixel.rgb * gain;
    if (p.shape.z == 1.0)
        rgb = float3(encode(xp));
    else if (p.shape.z == 2.0)
        rgb = float3(encode(xg));
    else if (p.shape.z == 3.0)
        rgb = float3(encode(s));
    output[i] = float4(rgb, pixel.a);
}
