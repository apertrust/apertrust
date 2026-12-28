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

// A test kernel for the trigonometry (crates/color/slang/trig.slang), which
// crates/color/tests/trig.rs runs against f64: each invocation takes the arguments x and
// y from its input pixel's first two channels. `main` writes sin x, cos x, tan x and
// atan x; `inverse` writes asin x, atan2(y, x), and the two of trig_sincos(x).

import pass;
import trig;

struct Params
{
    PassHeader pass;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float x = input[i].x;
    output[i] = float4(trig_sin(x), trig_cos(x), trig_tan(x), trig_atan(x));
}

[shader("compute")]
[numthreads(16, 16, 1)]
void inverse(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float2 p = input[i].xy;
    output[i] = float4(trig_asin(p.x), trig_atan2(p.y, p.x), trig_sincos(p.x));
}
