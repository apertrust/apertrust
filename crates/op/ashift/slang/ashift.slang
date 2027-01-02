// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2026  darktable developers (ported from src/iop/ashift.c)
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

// Rotate and perspective, ported from darktable src/iop/ashift.c, process()
// (ashift.c:3436-3569; docs/ports/ashift.md, Per pixel): each output pixel of the output
// region taken back to the original image, through the inverse homography, divided by
// its w, to the input stage at the pipe's scale, then sampled there by
// dt_interpolation_compute_pixel4c with the warp interpolator, all four channels, alpha
// included. Its positions are relative to the bounds, darktable's roi_in of the untiled
// pipe (decision 25), where the taps mirror and outside which the pixel is 0; the taps
// are read from the input buffer, which in a tile is a region inside the bounds.
//
// It indexes only from absolute positions, so a tile and a workgroup starting anywhere
// compute the same pixel (decision 13). It clamps no value: a bicubic or lanczos
// overshoot is kept, as darktable keeps it.

import pass;
import interpolation;
import exact_product;

// Where |w| is at most this, darktable's position, divided by w, lies more than a
// million pixels away, outside the bounds, and its pixel is 0 (docs/ports/ashift.md,
// Precision and special values): the kernel writes 0 there without dividing, so it never
// divides by 0.
static const float W_FLOOR = 1e-6;

// How far outside the bounds a position is held, so that a position darktable puts
// millions of pixels away stays a small number: still outside, so still 0.
static const float OUTSIDE = 8.0;

// The uniforms after the pass header, apertrust_op_ashift::Uniforms: 304 bytes.
struct AshiftParams
{
    // The inverse homography on the input stage at full resolution, by rows, the fourth
    // component 0.
    float4 inverse[3];
    // The clip offset at the pipe's scale, cx and cy.
    float2 clip;
    // darktable's roi_in->scale and roi_out->scale, both the pipe's.
    float scale_in;
    float scale_out;
    // The output region's corner in its stage at the pipe's scale, roi_out.x and .y.
    uint2 output_origin;
    // The input buffer's corner in the input stage at the pipe's scale, and its size.
    uint2 input_origin;
    uint2 input_size;
    // The warp interpolator, apertrust_color::interpolation::Interpolator's index.
    uint interpolator;
    // 0, read as the masked split's run-time zero (exact_product.slang).
    uint zero;
    // The bounds, x, y, width and height in the input stage at the pipe's scale.
    uint4 bounds;
    // Each slot's tangent of the inverse homography, three rows each, in the
    // slots' order: rotation, lens shift (vertical), lens shift (horizontal), shear.
    float4 tangents[12];
};

struct Params
{
    PassHeader pass;
    AshiftParams ashift;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;

// darktable's mat3mulv (src/common/math.h) of a point (x, y, 1), as the reference's
// release build computes it in process (docs/ports/ashift.md, Precision and special
// values): -ffast-math lets the compiler fuse and reorder the sums, and darktable
// 5.6.2's macOS build computes the first row from its third entry,
// fma(y, m1, fma(x, m0, m2)), and the other two as fma(m4, y, m3 x) + m5 and
// fma(m7, y, m6 x) + m8. Spelt out, so a GPU compiler cannot fuse them otherwise: at a
// photo's edge the last bit decides whether a position falls inside it. The fused
// multiply-adds are fused on Metal; another backend may split them.
float3 mat3mulv(float4 r0, float4 r1, float4 r2, float3 v)
{
    return float3(
        fma(v.y, r0.y, fma(v.x, r0.x, r0.z)),
        fma(r1.y, v.y, r1.x * v.x) + r1.z,
        fma(r2.y, v.y, r2.x * v.x) + r2.z);
}

// Output pixel `id` of the output region in the original image at full resolution
// (ashift.c:3545-3549): its whole coordinates in the stage, as an integer, plus the clip
// offset, divided by the scale.
float3 original(uint2 id, AshiftParams p)
{
    float2 at = (float2(p.output_origin + id) + p.clip) / p.scale_out;
    return float3(at, 1.0);
}

// The input buffer's pixels, at a column and row of the bounds: the buffer starts at
// `input_origin` in the stage, the bounds at their own corner.
struct Input : IPixels4c
{
    int2 offset;
    int width;

    float4 pixel(int x, int y)
    {
        return input[(y + offset.y) * width + x + offset.x];
    }
};

Input input_of(AshiftParams p)
{
    Input pixels;
    pixels.offset = int2(p.bounds.xy) - int2(p.input_origin);
    pixels.width = int(p.input_size.x);
    return pixels;
}

// a / b correctly rounded, ties to even, as darktable's CPU divides: WGSL's division may
// be up to 2.5 ulps off, which at a photo's edge decides whether a position falls inside
// it. WGSL's quotient is stepped on its bits to the nearest, at most four steps,
// nearest_quotient in exact_product.slang, which decides each step by comparing the
// masked split's remainder with the gap to the next f32 (decision 175). It adds nothing
// to the quotient, so no driver can fuse, factor or regroup the correction, and it holds
// while |a| and |q| stay above about 2⁻¹⁰¹. The caller's W_FLOOR keeps |b| above 10⁻⁶, so
// the quotient stays far from overflow. `zero` is the masked split's run-time 0, the
// uniforms' `zero`. The test crates/color/tests/exact_product.rs measures it in this
// shape, the bounds' corner subtracted after it, on the RTX 5060, the Radeon 780M on
// RADV, lavapipe and the M4 on Metal, and the ashift golden cases on all but lavapipe.
// The steps carry no derivative: its derivative is the quotient's, (a′ b − a b′) / b²,
// in both modes, though only forward mode reaches it.
[ForwardDerivative(divide_forward)]
[BackwardDerivative(divide_backward)]
float divide(float a, float b, uint zero)
{
    return nearest_quotient(a, b, a / b, zero);
}

DifferentialPair<float> divide_forward(
    DifferentialPair<float> a, DifferentialPair<float> b, uint zero)
{
    return diffPair(divide(a.p, b.p, zero), (a.d * b.p - a.p * b.d) / (b.p * b.p));
}

void divide_backward(
    inout DifferentialPair<float> a, inout DifferentialPair<float> b, uint zero, float d_out)
{
    float da = d_out / b.p;
    float db = -d_out * a.p / (b.p * b.p);
    a = diffPair(a.p, da);
    b = diffPair(b.p, db);
}

// The per-pixel function: `pin`, the point in the original image before its projective
// division, to the input stage at the pipe's scale, less the bounds' corner
// (ashift.c:3555-3560), sampled there (3563-3565). Scaled before it is divided, as
// darktable's build computes (scale_in * x) / w where its source has (x / w) * scale_in
// (docs/ports/ashift.md, Precision and special values), the same at a scale of 1.
// Differentiable in `pin`, through the division and the interpolator's weights.
[Differentiable]
float4 warp(float3 pin, no_diff AshiftParams p)
{
    bool divides = abs(detach(pin.z)) > W_FLOOR;
    float w = divides ? pin.z : 1.0;
    float2 at = float2(
        divide(p.scale_in * pin.x, w, p.zero), divide(p.scale_in * pin.y, w, p.zero))
        - float2(p.bounds.xy);
    float2 size = float2(p.bounds.zw);
    at = clamp(at, float2(-OUTSIDE), size + OUTSIDE);
    Pixel4c taps = pixel4c(Interpolator(p.interpolator), at, p.bounds.zw);
    if (!divides)
        return float4(0.0);
    return interpolate(taps, no_diff input_of(p));
}

// The point output pixel `id` maps to, through the inverse homography.
float3 source(uint2 id, AshiftParams p)
{
    return mat3mulv(p.inverse[0], p.inverse[1], p.inverse[2], original(id, p));
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    AshiftParams p = params.ashift;
    output[id.y * params.pass.width + id.x] = warp(source(id.xy, p), p);
}

// Derivative entry points, both per pixel, with the parameters in the slots' order, x to
// w: rotation (degrees), lens shift (vertical), lens shift (horizontal) and shear,
// docs/ports/ashift.md, Gradients. A slot's derivative of the point is its tangent of the
// inverse homography times the original position, which depends on no slot; the rest is
// the warp's forward derivative.
[[vk::binding(8, 0)]] StructuredBuffer<float4> derivative_in;
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> derivative_out;

// Slot `slot`'s derivative of the point output pixel `id` maps to.
float3 tangent(uint slot, uint2 id, AshiftParams p)
{
    uint row = 3 * slot;
    return mat3mulv(p.tangents[row], p.tangents[row + 1], p.tangents[row + 2], original(id, p));
}

// The output's derivative along slot `slot`, all four channels.
float4 along(uint slot, float3 pin, uint2 id, AshiftParams p)
{
    return fwd_diff(warp)(diffPair(pin, tangent(slot, id, p)), p).d;
}

// Reverse mode: given dLoss/dOutput (RGB), the gradient of the loss with respect to each
// slot, as each slot's forward derivative dotted with it: four forward sweeps, rather than
// reverse mode through the taps' loops.
[shader("compute")]
[numthreads(16, 16, 1)]
void ashift_backward(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    AshiftParams p = params.ashift;
    float3 pin = source(id.xy, p);
    float3 d_out = derivative_in[i].rgb;
    derivative_out[i] = float4(
        dot(along(0, pin, id.xy, p).rgb, d_out),
        dot(along(1, pin, id.xy, p).rgb, d_out),
        dot(along(2, pin, id.xy, p).rgb, d_out),
        dot(along(3, pin, id.xy, p).rgb, d_out));
}

// Forward mode: given a direction in the slots, the output's directional derivative,
// all four channels. Checks the reverse mode: for any direction v and output weights w,
// w · (J v) must equal (Jᵀ w) · v.
[shader("compute")]
[numthreads(16, 16, 1)]
void ashift_forward_diff(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    AshiftParams p = params.ashift;
    float4 direction = derivative_in[i];
    float3 d_pin = direction.x * tangent(0, id.xy, p) + direction.y * tangent(1, id.xy, p)
        + direction.z * tangent(2, id.xy, p) + direction.w * tangent(3, id.xy, p);
    derivative_out[i] = fwd_diff(warp)(diffPair(source(id.xy, p), d_pin), p).d;
}
