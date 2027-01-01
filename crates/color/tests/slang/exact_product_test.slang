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


// A test kernel for the masked split (crates/color/slang/exact_product.slang), which
// crates/color/tests/exact_product.rs runs against exact arithmetic: each invocation
// takes its arguments from its input pixel's channels. `main` writes product_error(a, b,
// a · b); `less` writes product_less(a, b, c) and product_less(d, b, c), two calls that
// share a factor, as Lens correction's normalized() shares its scale. Each stands alone
// in its entry point: RADV's compiler, given product_error and product_less of the same
// factors in one kernel, rearranges their sums, so that product_error was exact nowhere.

import pass;
import exact_product;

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
    float a = input[i].x;
    float b = input[i].y;
    output[i] = float4(product_error(a, b, a * b), 0.0, 0.0, 0.0);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void less(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float4 v = input[i];
    output[i] = float4(product_less(v.x, v.y, v.z), product_less(v.w, v.y, v.z), 0.0, 0.0);
}
