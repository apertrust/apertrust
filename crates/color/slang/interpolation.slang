// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2026  darktable developers (ported from src/common/interpolation.c and
// src/common/math.h)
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

// darktable's warp interpolators (src/common/interpolation.c), which a warp samples its
// input with in its own kernel, in fp32 from its storage buffer, never by hardware
// filtering (decision 16): bilinear, bicubic, lanczos2 and lanczos3, their taps as
// _compute_upsampling_kernel makes them, and dt_interpolation_compute_pixel4c's reads
// and sum. Rotate and perspective's kernel samples through it, and lens correction's is
// to (decision 65). apertrust_color::interpolation restates it on the CPU, the
// reference it is tested against (crates/color/tests/interpolation.rs, through
// tests/slang/interpolation_test.slang).
//
// It is differentiable in the position: the weights are differentiable functions of it,
// while the indices, and the branches on them, are not, so no branch decides which
// entries a differentiable function reads. Every loop that writes an array is unrolled,
// so no local is written at a run-time index (decision 10).

module interpolation;

// darktable's interpolators, its dt_interpolation_type order.
public enum Interpolator
{
    Bilinear,
    Bicubic,
    Lanczos2,
    Lanczos3,
};

// The most taps an axis takes, lanczos3's 2 × 3.
public static const int MAX_TAPS = 6;

// The interpolator's half width, darktable's itor->width: its taps span 2 × width
// pixels.
public int width(Interpolator itor)
{
    switch (itor)
    {
    case Interpolator::Bilinear:
        return 1;
    case Interpolator::Lanczos3:
        return 3;
    default:
        return 2;
    }
}

// darktable's M_PI_F, its square and 4 / π², in f32 as darktable's float constants
// round them.
static const float PI = 3.14159274;
static const float PI2 = 9.86960506;
static const float FOUR_OVER_PI2 = 0.405284703;
// DT_LANCZOS_EPSILON.
static const float LANCZOS_EPSILON = 1e-9;

// darktable's dt_vector_sin (src/common/math.h): a parabola fitted to the sine over
// −π to π, then sharpened, exact at 0, ±π/2 and ±π. Its slope at 0 is 4/π × 0.775,
// about 0.987, not 1.
[Differentiable]
float sin_fast(float x)
{
    float scaled = FOUR_OVER_PI2 * x * (PI - abs(x));
    return scaled * (0.225 * (abs(scaled) - 1.0) + 1.0);
}

// _maketaps_bilinear's tap at v.
[Differentiable]
float bilinear(float v)
{
    return 1.0 - abs(v);
}

// _maketaps_bicubic's tap at v: Keys' cubic with a = −0.5, in darktable's order of
// arithmetic, the inner piece up to |v| = 1 included.
[Differentiable]
float bicubic(float v)
{
    float a = abs(v);
    float t2 = v * v;
    float t5 = 5.0 * a;
    float r12 = (a * (t5 - 8.0 - t2) + 4.0) * 0.5;
    float r01 = ((3.0 * t2 - t5) * a + 2.0) * 0.5;
    return a <= 1.0 ? r01 : r12;
}

// _maketaps_lanczos's tap at v, for a half width `w`: sin(π v) as the sign of v's
// integer part, truncated toward zero, times the fast sine of its remainder. The fast
// sine's slope makes a tap just off 0 about 0.974, where the tap at 0 is 1: the taps jump
// there, as darktable's do, and the norm divides most of the jump out.
[Differentiable]
float lanczos(no_diff float w, float v)
{
    int a = int(detach(v));
    float r = v - float(a);
    float sign = (a & 1) != 0 ? -1.0 : 1.0;
    float num = w * sign * sin_fast(PI * r) * sin_fast(PI * v / w) + LANCZOS_EPSILON;
    float denom = PI2 * v * v + LANCZOS_EPSILON;
    return num / denom;
}

// One tap of the interpolator at v.
[Differentiable]
float tap(no_diff Interpolator itor, float v)
{
    switch (itor)
    {
    case Interpolator::Bilinear:
        return bilinear(v);
    case Interpolator::Bicubic:
        return bicubic(v);
    case Interpolator::Lanczos2:
        return lanczos(2.0, v);
    default:
        return lanczos(3.0, v);
    }
}

// darktable's _compute_upsampling_kernel at position t on one axis: the taps k of the
// 2 × width pixels from `first` on, the rest of k 0, and their norm, which the sum is
// divided by: 1 for bilinear and bicubic, the taps' sum for lanczos. `first` is
// ⌊t⌋ − width + 1, from floorf; the taps are at t − first, t − first − 1, and so on, as
// darktable's lanes give them (apertrust_color::interpolation::taps).
[Differentiable]
public float taps(no_diff Interpolator itor, float t, out float k[MAX_TAPS], out int first)
{
    int w = width(itor);
    first = int(floor(detach(t))) - w + 1;
    float v = t - float(first);
    float norm = 0.0;
    [ForceUnroll]
    for (int i = 0; i < MAX_TAPS; i++)
    {
        k[i] = i < 2 * w ? tap(itor, v - float(i)) : 0.0;
        norm += k[i];
    }
    return itor == Interpolator::Bilinear || itor == Interpolator::Bicubic ? 1.0 : norm;
}

// darktable's _mirror: an index below 0 reflected at 0, one above `last` at `last`,
// without repeating the edge.
public int mirror(int i, int last)
{
    if (i < 0)
        return -i;
    if (i > last)
        return 2 * last - i;
    return i;
}

// Where dt_interpolation_compute_pixel4c reads an image for one position, and with what
// weights. The columns and rows it reads are from the position truncated toward zero,
// while the taps are from floorf (taps above): for a position between −1 and 0 the two
// are a pixel apart, as in darktable, so such a position reads one pixel to the right
// of, or below, its taps. A position whose truncation falls outside the image reads
// nothing and gives 0.
//
// darktable reads the pixels directly where every tap lies inside the image and through
// _mirror elsewhere; mirroring an index inside the image leaves it as it is, so the
// indices here are always mirrored. Mirroring reflects once, so the image must be at
// least width + 1 pixels on each side, as darktable's must.
public struct Pixel4c : IDifferentiable
{
    // Each axis's taps, the first `count` of them used.
    public float kx[MAX_TAPS];
    public float ky[MAX_TAPS];
    // 1 / (normh × normv), which the sum is multiplied by.
    public float scale;
    // The first column and row read, before mirroring: (int)x − width + 1.
    public no_diff int x0;
    public no_diff int y0;
    // The last column and row, where indices mirror.
    public no_diff int last_x;
    public no_diff int last_y;
    // 2 × width taps on each axis.
    public no_diff int count;
    // Whether the position falls outside the image, so nothing is read.
    public no_diff bool outside;

    // The column of tap j.
    public int column(int j)
    {
        return mirror(x0 + j, last_x);
    }

    // The row of tap i.
    public int row(int i)
    {
        return mirror(y0 + i, last_y);
    }
};

// dt_interpolation_compute_pixel4c's taps for the position `at` in an image of `size`.
[Differentiable]
public Pixel4c pixel4c(no_diff Interpolator itor, float2 at, no_diff uint2 size)
{
    Pixel4c p;
    int first;
    float normh = taps(itor, at.x, p.kx, first);
    float normv = taps(itor, at.y, p.ky, first);
    p.scale = 1.0 / (normh * normv);
    int w = width(itor);
    // (int)x, truncated toward zero.
    int ix = int(detach(at.x));
    int iy = int(detach(at.y));
    p.x0 = ix - w + 1;
    p.y0 = iy - w + 1;
    p.last_x = int(size.x) - 1;
    p.last_y = int(size.y) - 1;
    p.count = 2 * w;
    p.outside = ix < 0 || iy < 0 || ix >= int(size.x) || iy >= int(size.y);
    return p;
}

// Where a kernel reads the pixels a Pixel4c names, from its own input binding.
public interface IPixels4c
{
    float4 pixel(int x, int y);
}

// dt_interpolation_compute_pixel4c's sum, four channels, in darktable's order: for each
// row i, h the sum over its columns j of kh[j] × pixel, from 0; the pixel the sum over
// rows of kv[i] × h, from 0; times the scale. 0 outside the image.
[Differentiable]
public float4 interpolate<P : IPixels4c>(Pixel4c p, no_diff P pixels)
{
    if (p.outside)
        return float4(0.0);
    float4 sum = float4(0.0);
    [ForceUnroll]
    for (int i = 0; i < MAX_TAPS; i++)
    {
        if (i < p.count)
        {
            int y = p.row(i);
            float4 h = float4(0.0);
            [ForceUnroll]
            for (int j = 0; j < MAX_TAPS; j++)
            {
                if (j < p.count)
                    h = h + p.kx[j] * no_diff pixels.pixel(p.column(j), y);
            }
            sum += p.ky[i] * h;
        }
    }
    return sum * p.scale;
}
