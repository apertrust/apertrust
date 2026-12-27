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

// Trigonometry in f32 that does not rest on the GPU's builtins: sine, cosine and tangent,
// arcsine, arctangent and atan2. WGSL lets a platform's builtins be loose (cos may err by
// 2⁻¹¹, the inverse functions by many units), and some are: Mesa 24 and 25 lower asin to
// a short polynomial that errs by 3.4e-4 at 0.89. A map that magnifies that error, as
// lensfun's projections do, then lands pixels in different places on different GPUs.
// These use only +, −, ×, fma, division, sqrt, round, floor, comparisons, selects and
// sign-bit copies, which WGSL holds to within a few units or exactly. A compiler may
// still fuse or not fuse a multiply-add, and reassociate or fold the constants of a sum
// (Metal's fast maths does, and Mesa's, on SPIR-V that marks no operation exact), so the
// bounds below hold whichever it does.
//
// The domain is |x| ≤ 4096 for sin, cos and tan, every finite argument for the others.
// lensfun's projection maps take sin, cos and tan of a point of the frame times inv_dist
// in their first map, which comes to the 35 mm frame's half-diagonal, 21.6 mm, over the
// lens's 35 mm-equivalent focal length and the image scale: under 3 for a fisheye of
// 7.5 mm equivalent, 30 at darktable's least scale, 0.1. In the second map of a
// conversion through equirectangular they take angles within [−π, π]. Past 4096 sin
// and cos stay within [−1, 1] and tan finite, for every finite argument, but lose
// accuracy.
//
// The measures, against f64 of the same f32 argument, as crates/color/tests/trig.rs
// measures them on the GPU: sin and cos err by at most 3 units of 2⁻²⁴ · max(|f(x)|,
// |x · f′(x)|), the most that rounding the result or the argument to f32 changes them;
// tan's backward error, the distance from x to the nearest argument whose tangent is
// the result, is at most 4 units of 2⁻²⁴ · |x|, since near a pole a unit of the
// argument changes tan by more than its derivative at x says; atan errs by at most 3
// units in the last place, asin and atan2 by 4. A relative bound in units in the last
// place cannot hold for sin, cos and tan near their zeros once a compiler folds the
// reduction, and these measures do not ask one. They are measured on the M4 and in
// Rust's strict f32, fused and unfused, with the reduction's two parts folded into one
// (below), the inverse functions' constants' two parts folded too and cos's
// compensation reassociated away; a GPU whose division or sqrt uses all of WGSL's
// allowance (2.5 units for a division) may pass a bound by a unit or two.
//
// sin, cos and tan reduce the argument by π/2 in two parts, PIO2_HI and PIO2_LO: k =
// round(x · 2/π), then x − k · PIO2_HI − k · PIO2_LO, each step an fma. Fused, the
// first step is exact and the reduced argument lies within a rounding and k · 1.8e-15
// of x − kπ/2; unfused, within a rounding of k · PIO2_HI more, under 2⁻²⁴ · |x|. A
// compiler that folds the two parts into one, as Mesa does, reduces by PIO2_HI alone,
// off by k · 4.4e-8 more, again under 2⁻²⁴ · |x|: within the measures above either way.
// The fold can leave r exactly 0 at the f32 nearest kπ/2, where tan's quotient and a
// map's division by cos would not be finite; r is then −k · PIO2_LO, the part folded
// away. The polynomials are fitted to [−0.8, 0.8], past π/4 for the rounding of k, and
// to the inverse functions' reduced ranges, by weighted least squares in f64 and rounded
// to f32; their own error is below 4e-9 relative, a tenth of a unit, so the bounds are
// the arithmetic's rounding.
//
// No function here tests for NaN or an infinity (AGENTS.md rule 25), and a finite
// argument gives a finite result.
module trig;

static const float TWO_OVER_PI = 0.636619747;

// nπ/4 for n from 1 to 4, rounded to f32, and what the rounding left.
static const float PIO4_HI = 0.785398185;
static const float PIO4_LO = -2.18556941e-8;
static const float PIO2_HI = 1.57079637;
static const float PIO2_LO = -4.37113883e-8;
static const float PI3O4_HI = 2.35619450;
static const float PI3O4_LO = -5.96244032e-9;
static const float PI_HI = 3.14159274;
static const float PI_LO = -8.74227766e-8;

// tan(π/8), where atan's reduction moves to (t − 1) / (t + 1).
static const float TAN_PI_8 = 0.414213568;

// The polynomials in z = r²: sin r = r + r · z · S(z), cos r = 1 − z/2 + z² · C(z),
// asin x = x + x · z · A(z) for |x| ≤ 1/2, atan t = t + t · z · T(z) for |t| ≤ tan(π/8).
static const float S0 = -0.166666672;
static const float S1 = 8.33332911e-3;
static const float S2 = -1.98391877e-4;
static const float S3 = 2.71691670e-6;
static const float C0 = 4.16666679e-2;
static const float C1 = -1.38888834e-3;
static const float C2 = 2.47993630e-5;
static const float C3 = -2.71972937e-7;
static const float A0 = 0.166666597;
static const float A1 = 7.50051066e-2;
static const float A2 = 4.45157215e-2;
static const float A3 = 3.18176150e-2;
static const float A4 = 1.44025981e-2;
static const float A5 = 3.75652127e-2;
static const float T0 = -0.333333164;
static const float T1 = 0.199984789;
static const float T2 = -0.142436281;
static const float T3 = 0.105942763;
static const float T4 = -6.07885718e-2;

// `v` with the sign bit of `s`, exactly, zeros included.
float with_sign_of(float v, float s)
{
    return asfloat((asuint(v) & 0x7fffffffu) | (asuint(s) & 0x80000000u));
}

// The argument reduced by π/2: r = x − kπ/2 within [−1, 1], and k mod 4, from 0 to 3.
struct Reduced
{
    float r;
    float quadrant;
};

Reduced reduce(float x)
{
    float k = round(x * TWO_OVER_PI);
    float r = fma(-k, PIO2_HI, x);
    r = fma(-k, PIO2_LO, r);
    // Exactly 0 away from x = 0 only where a compiler folded the two parts (above), or
    // past the domain.
    r = r == 0.0 ? -k * PIO2_LO : r;
    Reduced o;
    o.r = clamp(r, -1.0, 1.0);
    o.quadrant = k - 4.0 * floor(k * 0.25);
    return o;
}

// sin r and cos r for |r| ≤ 0.8.
float sin_kernel(float r)
{
    float z = r * r;
    return r + r * z * (S0 + z * (S1 + z * (S2 + z * S3)));
}

float cos_kernel(float r)
{
    float z = r * r;
    float h = 0.5 * z;
    float w = 1.0 - h;
    // What rounding 1 − z/2 left, added back.
    return w + (((1.0 - w) - h) + z * z * (C0 + z * (C1 + z * (C2 + z * C3))));
}

// sin x and cos x together, from one reduction.
public float2 trig_sincos(float x)
{
    Reduced o = reduce(x);
    float s = sin_kernel(o.r);
    float c = cos_kernel(o.r);
    float q = o.quadrant;
    float sine = q == 0.0 ? s : (q == 1.0 ? c : (q == 2.0 ? -s : -c));
    float cosine = q == 0.0 ? c : (q == 1.0 ? -s : (q == 2.0 ? -c : s));
    return float2(sine, cosine);
}

public float trig_sin(float x)
{
    return trig_sincos(x).x;
}

public float trig_cos(float x)
{
    return trig_sincos(x).y;
}

// tan x as sin r / cos r, or −cos r / sin r in an odd quadrant, so that near a pole the
// quotient keeps the reduced argument's relative accuracy.
public float trig_tan(float x)
{
    Reduced o = reduce(x);
    float s = sin_kernel(o.r);
    float c = cos_kernel(o.r);
    bool odd = o.quadrant == 1.0 || o.quadrant == 3.0;
    return odd ? -c / s : s / c;
}

// asin x for |x| ≤ 1: the polynomial up to 1/2, beyond it π/2 − 2 asin √((1 − |x|)/2),
// where 1 − |x| is exact.
public float trig_asin(float x)
{
    float a = min(abs(x), 1.0);
    bool high = a > 0.5;
    float z = high ? 0.5 * (1.0 - a) : a * a;
    float s = high ? sqrt(z) : a;
    float p = s + s * z * (A0 + z * (A1 + z * (A2 + z * (A3 + z * (A4 + z * A5)))));
    float r = high ? (PIO2_HI - 2.0 * p) + PIO2_LO : p;
    return with_sign_of(r, x);
}

// atan t for 0 ≤ t ≤ 1, as base + v with base 0 or π/4 (`quarter` true): past tan(π/8),
// π/4 + atan((t − 1) / (t + 1)).
struct Unit
{
    float v;
    bool quarter;
};

Unit atan_unit(float t)
{
    Unit o;
    o.quarter = t > TAN_PI_8;
    float u = o.quarter ? (t - 1.0) / (t + 1.0) : t;
    float z = u * u;
    o.v = u + u * z * (T0 + z * (T1 + z * (T2 + z * (T3 + z * T4))));
    return o;
}

// nπ/4 + sign · v, n from 0 to 4, with nπ/4 in two parts.
float eighths(int n, float sign, float v)
{
    float hi = n == 0 ? 0.0 : (n == 1 ? PIO4_HI : (n == 2 ? PIO2_HI : (n == 3 ? PI3O4_HI : PI_HI)));
    float lo = n == 0 ? 0.0 : (n == 1 ? PIO4_LO : (n == 2 ? PIO2_LO : (n == 3 ? PI3O4_LO : PI_LO)));
    return (hi + sign * v) + lo;
}

// atan x for any finite x: past 1, π/2 − atan(1/|x|).
public float trig_atan(float x)
{
    float a = abs(x);
    bool high = a > 1.0;
    Unit o = atan_unit(high ? 1.0 / a : a);
    // Past 1, π/2 − (q + v) with q 0 or π/4.
    int q = o.quarter ? 1 : 0;
    float r = eighths(high ? 2 - q : q, high ? -1.0 : 1.0, o.v);
    return with_sign_of(r, x);
}

// atan2(y, x), the angle of (x, y) in [−π, π], with libm's signs: atan2(±0, x) is ±0 for
// x ≥ +0 and ±π for x < 0. At (±0, ±0) it gives ±0, where libm gives ±π for x = −0.
public float trig_atan2(float y, float x)
{
    float ax = abs(x);
    float ay = abs(y);
    float high = max(ax, ay);
    float t = high > 0.0 ? min(ax, ay) / high : 0.0;
    Unit o = atan_unit(t);
    bool swap = ay > ax;
    bool left = x < 0.0;
    // atan t = q + v, q 0 or π/4. Swapped: π/2 − atan t; on the left: π − that.
    int q = o.quarter ? 1 : 0;
    int n = swap ? (left ? 2 + q : 2 - q) : (left ? 4 - q : q);
    float sign = swap != left ? -1.0 : 1.0;
    return with_sign_of(eighths(n, sign, o.v), y);
}
