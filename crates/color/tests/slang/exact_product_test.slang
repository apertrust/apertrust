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
// a · b); `both` writes it and product_less(a, b, c) on the same factors; `less` writes
// product_less(a, b, c) and product_less(d, b, c), two calls that share a factor, as
// Lens correction's normalized() shares its scale; `square` writes, for a and b the
// larger and smaller of |x| and |y| and h the f32 square root of a² + b²,
// square_residual(a, b, h), h and the hypot h + residual / 2h, each as Lens correction's
// refined hypot computes them. `above` and `lens` take the shapes of Lens correction's
// own uses, below, and `quotient` Rotate and perspective's division.

import pass;
import exact_product;

struct Params
{
    PassHeader pass;
    // 0, the masked split's run-time zero (exact_product.slang), then padding.
    uint4 zero;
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
    output[i] = float4(product_error(a, b, a * b, params.zero.x), 0.0, 0.0, 0.0);
}

// product_error(a, b, a · b) and product_less(a, b, c) on the same factors in one
// kernel, the shape RADV rearranged without the masked split's guard: writes both.
[shader("compute")]
[numthreads(16, 16, 1)]
void both(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float4 v = input[i];
    uint zero = params.zero.x;
    output[i] = float4(
        product_error(v.x, v.y, v.x * v.y, zero), product_less(v.x, v.y, v.z, zero), 0.0, 0.0);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void less(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float4 v = input[i];
    uint zero = params.zero.x;
    output[i] = float4(product_less(v.x, v.y, v.z, zero), product_less(v.w, v.y, v.z, zero), 0.0, 0.0);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void square(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float a = max(abs(input[i].x), abs(input[i].y));
    float b = min(abs(input[i].x), abs(input[i].y));
    float h = sqrt(a * a + b * b);
    float residual = square_residual(a, b, h, params.zero.x);
    output[i] = float4(residual, h, a == 0.0 ? 0.0 : fma(residual, 0.5 / h, h), 0.0);
}

// exact_above's shape (Lens correction's lensfun.slang): q = a · b, rounded, decides by
// comparison whether a · b lies above `limit`, its error by product_error where q equals
// it. Writes the decision, 1 or 0, and the error.
[shader("compute")]
[numthreads(16, 16, 1)]
void above(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float4 v = input[i];
    float q = v.x * v.y;
    float e = product_error(v.x, v.y, q, params.zero.x);
    bool is_above = q > v.z || (q == v.z && e > 0.0);
    output[i] = float4(is_above ? 1.0 : 0.0, e, 0.0, 0.0);
}

// Lens correction's uses in one kernel, as lens.wgsl holds them, each on factors of its
// own: normalized()'s product_less(px, NormScale, CenterX), exact_above's product_error(r,
// id, r · id) with its comparison, and poly3's residual, poly3_c0(rd, (k, A)), with its
// three product_errors sharing rd, of rd · rd, rd² · rd and k · rd. An invocation at
// each fourth pixel takes the arguments of that pixel and the next two, (px, NormScale,
// CenterX, r), (id, rd, k, limit) and (A, 0, 0, 0), and writes (product_less, the
// decision, its error) and (the three errors, the residual) to the first two.
[shader("compute")]
[numthreads(16, 16, 1)]
void lens(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    if ((i & 3u) != 0u)
        return;
    float4 u = input[i];
    float4 v = input[i + 1u];
    uint zero = params.zero.x;
    float less = product_less(u.x, u.y, u.z, zero);
    float q = u.w * v.x;
    float e = product_error(u.w, v.x, q, zero);
    bool is_above = q > v.w || (q == v.w && e > 0.0);
    output[i] = float4(less, is_above ? 1.0 : 0.0, e, 0.0);
    float rd = v.y;
    float k = v.z;
    float b = rd * k;
    float p = rd * rd;
    float cube = guarded(p * rd, zero);
    float p_error = product_error(rd, rd, p, zero);
    float cube_error = product_error(p, rd, cube, zero);
    float b_error = product_error(k, rd, b, zero);
    float residual =
        guarded(cube + (input[i + 2u].x - k) * rd, zero) + (b_error + (p_error * rd + cube_error));
    output[i + 1u] = float4(p_error, cube_error, b_error, residual);
}

// Rotate and perspective's divide (ashift.slang): q + quotient_remainder(a, b, q) / b,
// guarded, which Metal's fast math otherwise regroups with the corner subtracted after it.
float corrected(float a, float b, float q, uint zero)
{
    return guarded(q + quotient_remainder(a, b, q, zero) / b, zero);
}

// Rotate and perspective's division in the shape its warp uses it, a whole corner d
// subtracted after it. From (a, b, q, d), with q a quotient a / b given a few ulps from
// the nearest, writes quotient_remainder(a, b, q), q corrected less d, WGSL's own a / b,
// and that corrected less d, as divide corrects it.
[shader("compute")]
[numthreads(16, 16, 1)]
void quotient(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    float4 v = input[i];
    uint zero = params.zero.x;
    float own = v.x / v.y;
    output[i] = float4(quotient_remainder(v.x, v.y, v.z, zero),
        corrected(v.x, v.y, v.z, zero) - v.w, own, corrected(v.x, v.y, own, zero) - v.w);
}
