// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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

// White balance (darktable's temperature), ported from darktable src/iop/temperature.c,
// process(): multiplies each photosite of the mosaic by the coefficient of its filter
// colour. The setup turns the colour pattern and the coefficients into a coefficient
// for each position of the pattern, so the kernel needs no colour logic. The raw stage
// exports no derivatives (decision 21). It may run in row strips over windows of its
// mosaics (decision 14): photosites are found by their place in the whole mosaics, less
// the windows' starts in the pass header. Its readout chroma_grid, Apertrust's own,
// counts the input's raw chromaticities (decision 156).

import pass;
import components;

struct TemperatureParams
{
    // The colour pattern's size: 2×2 for Bayer, 6×6 for X-Trans.
    uint pattern_width;
    uint pattern_height;
    // The mosaic's top-left photosite on the sensor.
    uint origin_x;
    uint origin_y;
    // The coefficient of each position of the pattern, row by row, four to a vector.
    float4 coefficients[9];
};

struct Params
{
    PassHeader pass;
    TemperatureParams temperature;
};

[[vk::binding(0, 0)]] StructuredBuffer<float> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;

// The coefficient of the photosite at (x, y) on the sensor.
float coefficient(uint x, uint y)
{
    uint width = params.temperature.pattern_width;
    uint i = (y % params.temperature.pattern_height) * width + x % width;
    return params.temperature.coefficients[i / 4][i % 4];
}

// The per-pixel function.
float temperature(float value, float coefficient)
{
    return value * coefficient;
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    // The photosite in the mosaic, then on the sensor.
    uint col = params.pass.origin_x + id.x;
    uint row = params.pass.origin_y + id.y;
    float c = coefficient(params.temperature.origin_x + col, params.temperature.origin_y + row);
    uint i = row * params.pass.width + col;
    float value = input[i - params.pass.input_base];
    for (uint k = 0; k < params.pass.repeat; k++)
        value = temperature(value, c);
    output[i - params.pass.output_base] = value;
}

// The readout chroma_grid (decision 156; docs/engine.md, Readouts): each counted cell of
// the input, its colours' means, by u = ln(G/R) across and v = ln(G/B) down into
// GRID_BINS x GRID_BINS bins from GRID_LOW, GRID_STEPS a unit, each adding its weight,
// max(1, round(16 sqrt(G))), to its bin, and 1 to the cells counted, the word after the
// bins. A cell with a mean at CLIPPED or above, one below NEAR_BLACK, and one off the
// grid is left out. One cell an invocation, the pass's size the cells counted across and
// down; integer atomics straight into the counts, which the engine clears, and no
// workgroup memory, since the grid does not fit a workgroup's. Restated in Rust by the
// crate's chroma_grid::reference.
static const uint GRID_BINS = 128;
static const float GRID_LOW = -1.0;
static const float GRID_STEPS = 32.0;
static const float CLIPPED = 0.95;
static const float NEAR_BLACK = 1.0 / 256.0;

// What the readout reads, its own uniforms, bound apart from main's so that main's stay as
// they are, and holding none of the coefficients, so White balance's values leave its key.
struct ChromaGridParams
{
    // The colour pattern's size, 2 x 2 or 6 x 6, and the input's top-left pixel on the
    // sensor.
    uint pattern_width;
    uint pattern_height;
    uint origin_x;
    uint origin_y;
    // The input's pixels across, a row's length.
    uint width;
    // The values a pixel holds in the input: 1 for a mosaic, 4 for a three-colour image's
    // RGBA.
    uint channels;
    // A cell's pixels each way: 2 for Bayer, 3 for X-Trans, a third of its pattern, 1 for
    // a three-colour image.
    uint cell;
    // Every stride-th cell each way is counted.
    uint stride;
    // The first whole cell's top-left pixel in the input, the cells aligned to the
    // pattern on the sensor.
    uint first_x;
    uint first_y;
    uint reserved0;
    uint reserved1;
    // The filter colour of each position of the pattern, 0 red, 1 green, 2 blue, row by
    // row, four to a vector; unread for a three-colour image.
    uint4 colours[9];
};

struct ChromaGridUniforms
{
    PassHeader pass;
    ChromaGridParams grid;
};

[[vk::binding(3, 0)]] ConstantBuffer<ChromaGridUniforms> grid_params;
[[vk::binding(10, 0)]] RWStructuredBuffer<Atomic<uint>> counts;

// The filter colour of the photosite at (x, y) on the sensor.
uint colour(uint x, uint y)
{
    ChromaGridParams g = grid_params.grid;
    uint i = (y % g.pattern_height) * g.pattern_width + x % g.pattern_width;
    return g.colours[i / 4][i % 4];
}

// A value's bin on the grid, as a float, a power of two's multiple, exact.
float grid_at(float value)
{
    return (value - GRID_LOW) * GRID_STEPS;
}

[shader("compute")]
[numthreads(16, 16, 1)]
void chroma_grid(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= grid_params.pass.width || id.y >= grid_params.pass.height)
        return;
    ChromaGridParams g = grid_params.grid;
    uint left = g.first_x + id.x * g.stride * g.cell;
    uint top = g.first_y + id.y * g.stride * g.cell;
    // Each colour's sum and its photosites, in the cell's rows' order.
    float3 sums = float3(0.0);
    float3 taken = float3(0.0);
    for (uint dy = 0; dy < g.cell; dy++)
    {
        for (uint dx = 0; dx < g.cell; dx++)
        {
            uint x = left + dx;
            uint y = top + dy;
            uint i = (y * g.width + x) * g.channels - grid_params.pass.input_base;
            if (g.channels == 1)
            {
                uint c = colour(g.origin_x + x, g.origin_y + y);
                sums = add_at(sums, c, input[i]);
                taken = add_at(taken, c, 1.0);
            }
            else
            {
                sums += float3(input[i], input[i + 1], input[i + 2]);
                taken += float3(1.0);
            }
        }
    }
    if (any(taken == float3(0.0)))
        return;
    float3 mean = sums / taken;
    if (any(mean >= float3(CLIPPED)) || any(mean < float3(NEAR_BLACK)))
        return;
    float u = grid_at(log(mean.y / mean.x));
    float v = grid_at(log(mean.y / mean.z));
    float bins = float(GRID_BINS);
    if (!(u >= 0.0 && u < bins && v >= 0.0 && v < bins))
        return;
    uint bin = min(uint(v), GRID_BINS - 1) * GRID_BINS + min(uint(u), GRID_BINS - 1);
    uint weight = max(1, uint(floor(16.0 * sqrt(mean.y) + 0.5)));
    counts[bin].add(weight);
    counts[GRID_BINS * GRID_BINS].add(1);
}
