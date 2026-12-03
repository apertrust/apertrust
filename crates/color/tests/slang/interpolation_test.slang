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

// A test kernel for the warp interpolators (crates/color/slang/interpolation.slang), which
// crates/color/tests/interpolation.rs runs against their Rust restatement: each
// invocation samples the input at one position of a table. `main` gives the sample,
// `slope` its derivative along a direction in the position, forward mode, which is
// there to show the module differentiates.

import pass;
import interpolation;

struct TestParams
{
    // The Interpolator.
    uint interpolator;
    // The input's size.
    uint width;
    uint height;
    uint reserved;
    // The direction `slope` takes the derivative along.
    float2 direction;
    float2 reserved1;
};

struct Params
{
    PassHeader pass;
    TestParams test;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;
// One position per invocation, in the input's pixels.
[[vk::binding(3, 0)]] StructuredBuffer<float2> positions;

struct Input : IPixels4c
{
    float4 pixel(int x, int y)
    {
        return input[y * int(params.test.width) + x];
    }
};

[Differentiable]
float4 sample(float2 at)
{
    TestParams t = params.test;
    Pixel4c p = pixel4c(Interpolator(t.interpolator), at, uint2(t.width, t.height));
    return interpolate(p, Input());
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    output[i] = sample(positions[i]);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void slope(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    DifferentialPair<float2> at = diffPair(positions[i], params.test.direction);
    output[i] = fwd_diff(sample)(at).d;
}
