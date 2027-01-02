// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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

// Lens correction's embedded-metadata method and the manual vignette correction, ported
// from darktable 5.8.0's src/iop/lens.cc, process and _process_md (lens.cc:3093-3178,
// 3358-3400; docs/ports/lens.md, Per pixel), and its Lensfun method in both modes,
// _process_lf (lens.cc:1396-1640; docs/ports/lens-lensfun.md, Per pixel), its maps in
// common/lensfun.slang, each in darktable's two loops (decision 167). The embedded
// method's:
//
// - `vignette`, per pixel of the input buffer: the manual vignette's gain on red, green
//   and blue where its strength is above 0, then each pixel divided by the vignetting's
//   brightness at its radius where its flag is on, all four channels, into the image
//   between the passes, an image of the input buffer's size and place; or, where the
//   corrections copy, as the only manual vignette method does, into the output, the gain
//   then darktable's copy;
// - `main`, per pixel of the output region: each channel sampled from that image, or
//   from the input where no `vignette` pass runs, at its own warped position with the
//   warp interpolator, darktable's dt_interpolation_compute_sample; alpha at green's
//   position, as darktable's CPU path samples it.
//
// The image `main` samples is bound at binding 0, the input's place: the operation's
// input where `vignette` does not run, else the scratch `vignette` wrote at binding 1,
// the output's place. So both passes are image to image, and the derivative entry
// points, bound as `main` is (decision 15), read what `main` reads.
//
// The positions are relative to the bounds, darktable's roi_in of the untiled pipe
// (decision 25): clamped to them, the taps mirrored at their edges and read from the
// buffer, which in a tile is a region inside them. Everything is computed from absolute
// positions, so a tile and a workgroup starting anywhere compute the same pixel
// (decision 13). No value is clamped: a bicubic overshoot is kept, as darktable keeps it.

import pass;
import interpolation;
import exact_product;
import common.lensfun;

// darktable's MAXKNOTS: each row of the table holds this many entries.
static const uint KNOTS = 16;

// The rows of the table, apertrust_op_lens::Splines::bytes: the distortion's knots,
// red's, green's and blue's values, the vignetting's knots and its values.
static const uint KNOTS_DIST = 0;
static const uint COR_RGB = 1;
static const uint KNOTS_VIG = 4;
static const uint VIG = 5;

// darktable's DT_IOP_LENS_MODIFY_FLAG_VIGNETTING.
static const uint VIGNETTING = 2;

// The floor of the vignetting's brightness the pixel is divided by.
static const float VIG_FLOOR = 1e-4;

// The manual vignette's spline, darktable's vigspline of VIGSPLINES entries, in the table
// after the splines' six rows, where the manual vignette is on.
static const uint VIGNETTE_SPLINE = 6 * KNOTS;
static const uint VIGNETTE_ENTRIES = 512;

// The uniforms after the pass header, apertrust_op_lens::Uniforms: 1,360 bytes.
struct LensParams
{
    // The centre at the pipe's scale, darktable's w2 = 0.5 · roi_in->scale ·
    // buf_in.width and h2, 1 over the half-diagonal, and 1 over the image scale.
    float w2;
    float h2;
    float r;
    float inv_scale_md;
    // The output region's corner in its stage at the pipe's scale, roi_out.x and .y.
    uint2 output_origin;
    // The input buffer's corner in the input stage at the pipe's scale, and its size:
    // the image between the passes has the same.
    uint2 input_origin;
    uint2 input_size;
    // The knots each spline reads, darktable's nc, and the corrections applied.
    uint nc;
    uint flags;
    // The bounds, x, y, width and height in the input stage at the pipe's scale.
    uint4 bounds;
    // The warp interpolator, apertrust_color::interpolation::Interpolator's index:
    // bicubic, which prepare holds it to, and the kernel samples with (WARP).
    uint interpolator;
    // The manual vignette's factor, darktable's 2 · v_strength, or 0 where it is off.
    float strength;
    // 0, read as the masked split's run-time zero (exact_product.slang), and padding.
    uint zero;
    uint reserved;
    // Each slot's derivative of the table's rows but the vignetting's knots, in the
    // slots' order: the distortion's knots, red's, green's and blue's values and the
    // vignetting's values, 16 floats a row, four to an element.
    float4 tangents[4 * 5 * 4];
};

struct Params
{
    PassHeader pass;
    LensParams lens;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;
[[vk::binding(3, 0)]] StructuredBuffer<float> table;

// C's fmaf, a · b + c rounded once, as a function of all three: spelt out, so the
// arithmetic is darktable's wherever it writes fmaf. Where the GPU compiler keeps the
// order it fuses nothing else; Metal compiles with fast math, which may contract or
// reassociate, so the golden cases measure it.
[ForwardDerivative(fused_forward)]
float fused(float a, float b, float c)
{
    return fma(a, b, c);
}

DifferentialPair<float> fused_forward(
    DifferentialPair<float> a, DifferentialPair<float> b, DifferentialPair<float> c)
{
    return diffPair(fma(a.p, b.p, c.p), a.d * b.p + a.p * b.d + c.d);
}

// darktable's hypotf_refined (src/common/math.h:195), which returns hypotf, as its
// OpenCL twin computes it (data/kernels/common.h, hypot_refined), which darktable found
// bit-identical to hypotf: a square root and one Newton step, h + (a² + b² − h²) / 2h.
// darktable takes the residual from the squares' errors by fma and the sum's by
// Fast2Sum, exact only where a driver rounds each operation as written, which RADV and
// NVIDIA do not (decision 175). Here it comes from the masked split, square_residual,
// which relies on no sum being exact: this function's arithmetic, the step's fma and
// 0.5 / h included, gives the hypot within a unit in the last place and correctly
// rounded for all but about 1 in 13,000 of the pairs
// the_square_residual_gives_the_hypot_within_a_unit (crates/color/tests/exact_product.rs)
// measures on each driver, the misses where a and b lie just below a power of 2 and close
// to each other. The split needs a above about 2⁻⁵¹, so that its products stay above
// 2⁻¹⁰³; radii here are of pixel positions, finite and far inside 2⁻⁵¹ to 2⁶⁰, where
// darktable's OpenCL also falls back to hypot below 2⁻⁶⁰. `zero` is the masked split's
// run-time 0, the uniforms' `zero`.
float hypot_refined(float x, float y, uint zero)
{
    float ax = abs(x);
    float ay = abs(y);
    float a = max(ax, ay);
    float b = min(ax, ay);
    if (a == 0.0)
        return 0.0;
    float h = sqrt(a * a + b * b);
    return fma(square_residual(a, b, h, zero), 0.5 / h, h);
}

// Each slot's derivative of entry `at` of the table, row · 16 + index: the
// vignetting's knots, which no fine-tune moves, 0.
float4 tangent(uint at)
{
    uint row = at / KNOTS;
    if (row == KNOTS_VIG)
        return float4(0.0);
    uint tangent_row = row == VIG ? 4 : row;
    uint i = at % KNOTS;
    uint element = tangent_row * 4 + i / 4;
    uint lane = i % 4;
    LensParams p = params.lens;
    return float4(
        p.tangents[element][lane],
        p.tangents[20 + element][lane],
        p.tangents[40 + element][lane],
        p.tangents[60 + element][lane]);
}

// Entry `at` of the table, as a function of the four slots, whose derivative along them
// is the slots' tangents the setup computed: `slots` is 0, only its derivative counts.
[ForwardDerivative(entry_forward)]
float entry(no_diff uint at, float4 slots)
{
    return table[at];
}

DifferentialPair<float> entry_forward(uint at, DifferentialPair<float4> slots)
{
    return diffPair(table[at], dot(tangent(at), slots.d));
}

// Where darktable's _interpolate_linear_spline (lens.cc:2317-2338) reads its value for
// `x` over the first `n` knots of row `xs`: the start of the first segment from 1 that
// holds x, and whether x lies inside it, which needs it to have a width; else the first
// value below the first knot and the last past every segment.
struct Segment
{
    uint start;
    bool inside;
};

Segment segment(uint xs, uint n, float x)
{
    Segment s;
    s.start = 0;
    s.inside = false;
    if (x < table[xs])
        return s;
    s.start = n - 1;
    for (uint i = 1; i < n; i++)
    {
        float x0 = table[xs + i - 1];
        float x1 = table[xs + i];
        if (x >= x0 && x <= x1)
        {
            s.start = i - 1;
            // A segment of zero width gives its start value, where darktable divides by
            // zero (docs/ports/lens.md, Precision and special values).
            s.inside = x1 != x0;
            break;
        }
    }
    return s;
}

// darktable's _interpolate_linear_spline at `x` of the first `n` knots of row `xs` and
// values of row `ys`, as a function of the slots: the segment is found from the values
// alone, then interpolated from the four entries it names, all four read whatever the
// segment, so no branch decides which entries a differentiable function reads. The
// slope is divided first, then fmaf(x − x0, dydx, y0), as 5.8.0 writes it.
[ForwardDifferentiable]
float spline(no_diff uint xs, no_diff uint ys, no_diff uint n, no_diff float x, float4 slots)
{
    Segment s = no_diff segment(xs * KNOTS, n, x);
    uint next = s.inside ? s.start + 1 : s.start;
    float x0 = entry(xs * KNOTS + s.start, slots);
    float x1 = entry(xs * KNOTS + next, slots);
    float y0 = entry(ys * KNOTS + s.start, slots);
    float y1 = entry(ys * KNOTS + next, slots);
    float width = s.inside ? x1 - x0 : 1.0;
    float dydx = (y1 - y0) / width;
    return s.inside ? fused(x - x0, dydx, y0) : y0;
}

// The vignetting's brightness the pixel at (x, y) of the input stage is divided by,
// darktable's MAX(1e-4f, sf) (lens.cc:3125-3141): its radius from the pixel's absolute
// position, roi_in->x + x − w2, through hypotf_refined.
[ForwardDifferentiable]
float brightness(no_diff int x, no_diff int y, float4 slots, no_diff LensParams p)
{
    float cx = float(x) - p.w2;
    float cy = float(y) - p.h2;
    float radius = p.r * no_diff hypot_refined(cx, cy, p.zero);
    return max(VIG_FLOOR, spline(KNOTS_VIG, VIG, p.nc, radius, slots));
}

// The manual vignette's spline at radius `radius`, over 1 at the corner, as darktable's
// _calc_vignette_spline reads it (lens.cc:2261-2272): its last entry from 1, else the
// entries either side of radius · 511, by fmaf.
float vignette_spline(float radius)
{
    if (radius >= 1.0)
        return table[VIGNETTE_SPLINE + VIGNETTE_ENTRIES - 1];
    float r = radius * float(VIGNETTE_ENTRIES - 1);
    float frac = r - trunc(r);
    uint i = uint(r);
    float p0 = table[VIGNETTE_SPLINE + i];
    return fma(table[VIGNETTE_SPLINE + i + 1] - p0, frac, p0);
}

// The manual vignette's gain at (x, y) of the input stage, darktable's
// _preprocess_vignette (lens.cc:2275-2310): max(0, strength · S(ρ)) at the radius of the
// pixel's absolute position, roi->x + col − w2, through hypotf_refined.
float manual_gain(int x, int y, LensParams p)
{
    float dx = float(x) - p.w2;
    float dy = float(y) - p.h2;
    float radius = hypot_refined(dx, dy, p.zero) * p.r;
    return max(0.0, p.strength * vignette_spline(radius));
}

// The `vignette` pass, per pixel of the input buffer: where the manual vignette is on,
// red, green and blue times 1 + its gain, alpha kept; then, with the vignetting's flag,
// the pixel divided by its brightness, all four channels, alpha included, as darktable's
// CPU path divides them.
[shader("compute")]
[numthreads(16, 16, 1)]
void vignette(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    LensParams p = params.lens;
    uint i = id.y * p.input_size.x + id.x;
    int2 at = int2(p.input_origin + id.xy);
    float4 v = input[i];
    if (p.strength > 0.0)
        v = float4((1.0 + manual_gain(at.x, at.y, p)) * v.rgb, v.a);
    if ((p.flags & VIGNETTING) != 0)
        v = v / brightness(at.x, at.y, float4(0.0), p);
    output[i] = v;
}

// Tap (x, y) of the bounds, read from the image `main` samples. In the derivative entry
// points (`tangents` true) and with the vignetting on, that image is the input divided by
// the brightness at the tap, so the tap moves with the slots as v / sf does: by
// −(v / sf) · dsf / sf, which `s − s · (sf − sf₀) / sf₀` gives with sf₀ its detached
// value. Its value is the tap's own, as `main` reads it, bit for bit. `main` passes
// false and computes no brightness.
[ForwardDifferentiable]
float4 tap(no_diff int x, no_diff int y, float4 slots, no_diff LensParams p, no_diff bool tangents)
{
    int2 offset = int2(p.bounds.xy) - int2(p.input_origin);
    float4 s = no_diff input[(y + offset.y) * int(p.input_size.x) + x + offset.x];
    if (!tangents || (p.flags & VIGNETTING) == 0)
        return s;
    float sf = brightness(int(p.bounds.x) + x, int(p.bounds.y) + y, slots, p);
    float sf0 = detach(sf);
    return s - s * ((sf - sf0) / sf0);
}

// The warp interpolator, bicubic, the only one ported (docs/ports/lens.md, Deliberate
// differences, 5): prepare refuses the others, so the kernel takes its taps as constants,
// four on each axis, which its loops unroll.
static const Interpolator WARP = Interpolator::Bicubic;
static const int TAPS = 4;

// dt_interpolation_compute_sample's sum at `at`, in the bounds, every channel of the taps
// (src/common/interpolation.c:502-571), in darktable's order: for each row i, h the sum
// over its columns j of kh[j] × tap, from 0; the sample the sum over rows of kv[i] × h,
// from 0; times 1 / (normh × normv). A channel's sample is its component: darktable sums
// each channel alone, in the same order. The position is clamped inside the bounds, where
// floorf and truncation agree and the sum is always taken.
[ForwardDifferentiable]
float4 sample(float2 at, float4 slots, no_diff LensParams p, no_diff bool tangents)
{
    Pixel4c k = pixel4c(WARP, at, p.bounds.zw);
    float4 sum = float4(0.0);
    [ForceUnroll]
    for (int i = 0; i < TAPS; i++)
    {
        int y = k.row(i);
        float4 h = float4(0.0);
        [ForceUnroll]
        for (int j = 0; j < TAPS; j++)
            h = h + k.kx[j] * tap(k.column(j), y, slots, p, tangents);
        sum += k.ky[i] * h;
    }
    return sum * k.scale;
}

// Where channel `c` of the output point `centred`, from the centre and divided by the
// image scale, at radius `radius` samples the input, in the bounds (lens.cc:3158-3171):
// fmaf(dr, cx, w2) − roi_in->x with dr the channel's spline, clamped to the bounds as
// GLib's CLAMP does.
[ForwardDifferentiable]
float2 position(no_diff float2 centred, no_diff float radius, no_diff uint c, float4 slots, no_diff LensParams p)
{
    float d = spline(KNOTS_DIST, COR_RGB + c, p.nc, radius, slots);
    float2 at = float2(
        fused(d, centred.x, p.w2) - float(p.bounds.x),
        fused(d, centred.y, p.h2) - float(p.bounds.y));
    return clamp(at, float2(0.0), float2(p.bounds.zw) - 1.0);
}

// The per-pixel function of `main` (lens.cc:3150-3173): output pixel `id` of the output
// region, its point from the centre at the pipe's scale over the image scale, then red,
// green and blue each sampled at their own position, alpha at green's. A function of the
// slots, which `main` passes as 0 and the derivative entry points differentiate along.
[ForwardDifferentiable]
float4 lens(no_diff uint2 id, float4 slots, no_diff LensParams p, no_diff bool tangents)
{
    uint2 at = p.output_origin + id;
    float2 centred = float2(
        (float(at.x) - p.w2) * p.inv_scale_md,
        (float(at.y) - p.h2) * p.inv_scale_md);
    float radius = p.r * hypot_refined(centred.x, centred.y, p.zero);
    float red = sample(position(centred, radius, 0, slots, p), slots, p, tangents).r;
    float4 green = sample(position(centred, radius, 1, slots, p), slots, p, tangents);
    float blue = sample(position(centred, radius, 2, slots, p), slots, p, tangents).b;
    return float4(red, green.g, blue, green.a);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    output[id.y * params.pass.width + id.x] = lens(id.xy, float4(0.0), params.lens, false);
}

// The Lensfun method in both modes (docs/ports/lens-lensfun.md, Per pixel), darktable
// 5.8.0's process and _process_lf in the same two loops (decision 167), every pixel's
// maps, the projections and distort mode's inverses among them, computed at the pixel
// itself, where darktable interpolates them on its grid (decision 166):
//
// - `lensfun_vignette`, per pixel of the input buffer: the manual vignette's gain, then
//   red, green and blue times devignetting's factor where it is on in correct mode, into
//   the image between the passes; or into the output where no map moves a pixel, times
//   lensfun's factor in either mode;
// - `lensfun_main`, per pixel of the output region: the pixel's position through the
//   coordinate maps and TCA, or their inverses, each channel sampled there from that
//   image, or from the input where no `lensfun_vignette` runs, as `main` samples; alpha
//   at green's position; a channel 0 where its position is not finite and the NaN checks
//   are on; in distort mode red, green and blue then times vignetting's factor at the
//   output pixel where it is on.
//
// Its uniforms are `main`'s, with no knots and no flags, so `vignette`'s and `main`'s
// own work is off, and the derivative entry points, bound as `lensfun_main` is, give 0:
// no slot is a Lensfun parameter. The table holds the modifier in its first 96 floats,
// where the embedded method's splines are, then the manual vignette's spline where it is
// on, at the same place as the embedded method's, then, in distort mode, the thresholds
// of its inverses' decisions (RIM_THRESHOLDS).
static const uint LENSFUN_MODIFIER = 0;

// The modifier the table holds, apertrust_op_lens::lensfun::Table.
Modifier modifier()
{
    Modifier m;
    uint at = LENSFUN_MODIFIER;
    m.frame = float4(table[at], table[at + 1], table[at + 2], table[at + 3]);
    m.vignetting = float4(table[at + 4], table[at + 5], table[at + 6], table[at + 7]);
    m.maps = float4(table[at + 8], table[at + 9], table[at + 10], table[at + 11]);
    m.distortion = float4(table[at + 12], table[at + 13], table[at + 14], table[at + 15]);
    m.tca = float4(table[at + 16], table[at + 17], table[at + 18], table[at + 19]);
    m.tca_b = float4(table[at + 20], table[at + 21], table[at + 22], table[at + 23]);
    m.projection = float4(table[at + 24], table[at + 25], table[at + 26], table[at + 27]);
    m.checks = float4(table[at + 28], table[at + 29], table[at + 30], table[at + 31]);
    m.rounding = float4(table[at + 32], table[at + 33], table[at + 34], table[at + 35]);
    m.stand_in = float4(table[at + 36], table[at + 37], table[at + 38], table[at + 39]);
    m.mode = float4(table[at + 40], table[at + 41], table[at + 42], table[at + 43]);
    m.rim = float4(table[at + 44], table[at + 45], table[at + 46], table[at + 47]);
    m.rim_top = float4(table[at + 48], table[at + 49], table[at + 50], table[at + 51]);
    return m;
}

// Distort mode's thresholds of the squared radius (Modifier's rim), in the table after
// the manual vignette's spline, whose place is kept where it is off.
static const uint RIM_THRESHOLDS = VIGNETTE_SPLINE + VIGNETTE_ENTRIES;

struct TableThresholds : IThresholds
{
    float at(uint i)
    {
        return table[RIM_THRESHOLDS + i];
    }
};

// The `lensfun_vignette` pass, per pixel of the input buffer: where the manual vignette
// is on, red, green and blue times 1 + its gain; then, where vignetting is on, in correct
// mode or where no map moves a pixel, red, green and blue times lensfun's factor at the
// pixel's absolute position, roi_in->x + x, in lensfun's coordinates. Alpha is kept.
// darktable's order and rounding: the gain's product stored, then multiplied by the
// factor (`bufptr[c] *= vigptr[c]`, in distort mode `out[c] *= vigptr[c]` on the copy).
[shader("compute")]
[numthreads(16, 16, 1)]
void lensfun_vignette(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    LensParams p = params.lens;
    uint i = id.y * p.input_size.x + id.x;
    int2 at = int2(p.input_origin + id.xy);
    float4 v = input[i];
    if (p.strength > 0.0)
        v = float4((1.0 + manual_gain(at.x, at.y, p)) * v.rgb, v.a);
    Modifier m = modifier();
    if (vignetting(m) && !(reverse(m) && warps(m)))
        v = float4(v.rgb * vignetting_factor(normalized(float2(at), m), m), v.a);
    output[i] = v;
}

// Where a point of lensfun's first coordinate system samples, in the bounds: back to
// pixels, less roi_in's corner, clamped to it as darktable's fmaxf(fminf(…)) clamps. A
// position that is not finite, where darktable's NaN checks are off, takes the last
// column and row, as fminf gives for a NaN, its other operand, and for +inf. darktable
// gives 0 for −inf on an axis, which cannot arise here: the checks are off only for a
// rectilinear target or the lens's own type, whose maps are bounded.
float2 lensfun_position(Point point, Modifier m, LensParams p)
{
    Point at = pixel(point, m);
    float2 last = float2(p.bounds.zw) - 1.0;
    if (!at.finite)
        return last;
    return clamp(at.p - float2(p.bounds.xy), float2(0.0), last);
}

// Whether a channel at `point` is written 0: its position not finite where darktable's
// NaN checks are on (`_process_lf`'s `do_nan_checks`).
bool blacked(Point point, Modifier m)
{
    return nan_checks(m) && !pixel(point, m).finite;
}

// The `lensfun_main` pass, per pixel of the output region: the pixel's absolute
// position, roi_out->x + x, in lensfun's coordinates, through the coordinate maps, the
// same for the three channels; then red's and blue's through TCA; each channel sampled
// at its own position, alpha at green's, or 0 where its position is not finite and the
// NaN checks are on; in distort mode, where vignetting is on, red, green and blue then
// times its factor at the output pixel (`out[c] *= vigptr[c]`).
[shader("compute")]
[numthreads(16, 16, 1)]
void lensfun_main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    LensParams p = params.lens;
    Modifier m = modifier();
    float2 at = normalized(float2(p.output_origin + id.xy), m);
    TableThresholds thresholds;
    Point point = coordinates(at, m, thresholds);
    Point at_red = tca(point, false, m, thresholds);
    Point at_blue = tca(point, true, m, thresholds);
    float4 slots = float4(0.0);
    float red = blacked(at_red, m) ? 0.0
        : sample(lensfun_position(at_red, m, p), slots, p, false).r;
    float4 green = blacked(point, m) ? float4(0.0)
        : sample(lensfun_position(point, m, p), slots, p, false);
    float blue = blacked(at_blue, m) ? 0.0
        : sample(lensfun_position(at_blue, m, p), slots, p, false).b;
    float3 rgb = float3(red, green.g, blue);
    if (reverse(m) && vignetting(m))
        rgb = rgb * vignetting_factor(at, m);
    output[id.y * params.pass.width + id.x] = float4(rgb, green.a);
}

// Derivative entry points, both per pixel, bound as `main` is, with the parameters in the
// slots' order, x to w: the fine-tunes of distortion, vignetting, TCA red and TCA blue
// (cor_dist_ft, cor_vig_ft, cor_ca_r_ft, cor_ca_b_ft; docs/ports/lens.md, Gradients).
// Each slot moves the table's entries by the tangents the setup computed through
// darktable's f32 setup, and the output through the splines, the positions, the
// interpolator's weights and, recomputed at each tap, the vignetting's brightness the
// `vignette` pass divided by: exact through both passes, with no tangent image held. The
// manual vignette's gain, which no slot moves, is in the image `main` samples. Where
// the corrections copy, the `vignette` pass alone writes the output, with no knots
// (nc 0): no slot moves it, so both give 0. The Lensfun method's passes carry no knots
// either, since it reads none of the four (docs/ports/lens-lensfun.md, Gradients), so
// bound as `lensfun_main` or `lensfun_vignette` both give 0 too.
[[vk::binding(8, 0)]] StructuredBuffer<float4> derivative_in;
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> derivative_out;

// The output's derivative along `direction` in the slots, all four channels.
float4 along(float4 direction, uint2 id, LensParams p)
{
    return fwd_diff(lens)(id, diffPair(float4(0.0), direction), p, true).d;
}

// Reverse mode: given dLoss/dOutput (RGB), the gradient of the loss with respect to each
// slot, as each slot's forward derivative dotted with it: four forward sweeps, rather than
// reverse mode through the taps' loops.
[shader("compute")]
[numthreads(16, 16, 1)]
void lens_backward(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    LensParams p = params.lens;
    if (p.nc == 0)
    {
        derivative_out[i] = float4(0.0);
        return;
    }
    float3 d_out = derivative_in[i].rgb;
    derivative_out[i] = float4(
        dot(along(float4(1.0, 0.0, 0.0, 0.0), id.xy, p).rgb, d_out),
        dot(along(float4(0.0, 1.0, 0.0, 0.0), id.xy, p).rgb, d_out),
        dot(along(float4(0.0, 0.0, 1.0, 0.0), id.xy, p).rgb, d_out),
        dot(along(float4(0.0, 0.0, 0.0, 1.0), id.xy, p).rgb, d_out));
}

// Forward mode: given a direction in the slots, the output's directional derivative,
// all four channels. Checks the reverse mode: for any direction v and output weights w,
// w · (J v) must equal (Jᵀ w) · v.
[shader("compute")]
[numthreads(16, 16, 1)]
void lens_forward_diff(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    uint i = id.y * params.pass.width + id.x;
    if (params.lens.nc == 0)
    {
        derivative_out[i] = float4(0.0);
        return;
    }
    derivative_out[i] = along(derivative_in[i], id.xy, params.lens);
}
