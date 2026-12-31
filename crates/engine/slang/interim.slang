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

// The zoomed view's interim frame (decision 99; docs/engine.md, The zoomed view): while a
// detail's round over the whole image runs, the fitted pipeline's result of the same
// operation and edit is brought into the buffers the detail's later passes bind. `main`
// resamples a grid of floats, its channels interleaved, bilinearly to the detail's grid,
// both covering the whole-image stage, their pixel centres aligned and the edges held, as
// crates/engine/src/detail/interim.rs restates it on the CPU; `copy` copies a value that
// does not depend on the scale, word for word. The engine's own passes, not an operation:
// no golden case and no derivatives.

import pass;

struct InterimParams
{
    // The fitted grid's width and height, its channels, and for `copy` the words to copy.
    uint4 from;
    // Fitted pixels per detail pixel across and down, worked out on the CPU.
    float4 ratio;
};

struct Params
{
    PassHeader pass;
    InterimParams interim;
};

[[vk::binding(0, 0)]] StructuredBuffer<float> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;

// Where a detail pixel's centre falls on one axis of the fitted grid, `size` long, at
// `ratio` fitted pixels a detail pixel: the pixel before it, the one after, held at the
// grid's last, and the weight of the one after.
struct Taps
{
    uint before;
    uint after;
    float weight;
};

Taps taps(uint at, uint size, float ratio)
{
    float place = clamp((float(at) + 0.5) * ratio - 0.5, 0.0, float(size - 1));
    Taps t;
    t.before = min(uint(floor(place)), size - 1);
    t.after = min(t.before + 1, size - 1);
    t.weight = place - float(t.before);
    return t;
}

// One invocation per pixel of the detail's grid, the header's size: each channel from the
// four fitted pixels round its centre, across then down.
[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    InterimParams r = params.interim;
    uint width = r.from.x;
    uint channels = r.from.z;
    Taps across = taps(id.x, width, r.ratio.x);
    Taps down = taps(id.y, r.from.y, r.ratio.y);
    uint top = down.before * width;
    uint bottom = down.after * width;
    uint to = (id.y * params.pass.width + id.x) * channels;
    for (uint c = 0; c < channels; c++)
    {
        float a = input[(top + across.before) * channels + c];
        float b = input[(top + across.after) * channels + c];
        float d = input[(bottom + across.before) * channels + c];
        float e = input[(bottom + across.after) * channels + c];
        float upper = a + (b - a) * across.weight;
        float lower = d + (e - d) * across.weight;
        output[to + c] = upper + (lower - upper) * down.weight;
    }
}

// One invocation per word, in rows of the header's width: the fitted value as it is.
[shader("compute")]
[numthreads(16, 16, 1)]
void copy(uint3 id: SV_DispatchThreadID)
{
    uint word = id.y * params.pass.width + id.x;
    if (id.x >= params.pass.width || word >= params.interim.from.w)
        return;
    output[word] = input[word];
}
