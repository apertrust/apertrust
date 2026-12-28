// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/mod-coord.cpp,
// libs/lensfun/mod-subpix.cpp and libs/lensfun/mod-color.cpp)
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

// lensfun 0.3.4's maps for one pixel in correct mode, the part of the Lensfun method's
// kernel that is a pure function (docs/ports/lens-lensfun.md, Per pixel): a pixel into
// lensfun's first coordinate system and back, the coordinate maps darktable's
// `_get_modifier` asks for, scale then distortion, TCA on red and blue, and
// devignetting's factor. Each is apertrust-lensfun's restatement
// (crates/lensfun/src/maps.rs, modifier.rs), whose arithmetic lensfun writes in f32 but
// for a few sums in double, here in f32. Reading the table and sampling stay in the
// kernel, lens.slang. Projections and distort mode are not ported yet: `prepare` never
// gives this module one.
module lensfun;

// The models of the maps, as `apertrust_op_lens::lensfun::Table` writes them: the
// distortion's, then TCA's.
public static const float POLY3 = 1.0;
public static const float POLY5 = 2.0;
public static const float PTLENS = 3.0;
public static const float TCA_LINEAR = 1.0;
public static const float TCA_POLY3 = 2.0;

// The modifier for one image size, `lfModifier`, with the callbacks `Initialize` added,
// as the table holds them.
public struct Modifier
{
    // NormScale, CenterX, CenterY and NormUnScale, each rounded to f32.
    public float4 frame;
    // Devignetting's k1, k2 and k3, and 1 / AspectRatioCorrection.
    public float4 vignetting;
    // The scale map's factor, 1 / scale, or 1 without one; the distortion's model; TCA's
    // model; and 1 where devignetting is on, else 0.
    public float4 maps;
    // poly3: k1 and 1 − k1; poly5: k1 and k2; ptlens: a, b, c and d = 1 − a − b − c, the
    // last two rounded from double as lensfun rounds them.
    public float4 distortion;
    // linear: kr and kb; poly3: vr, vb, cr and cb, then br and bb.
    public float4 tca;
    public float4 tca_b;
};

// A pixel of the image at the pipe's scale in lensfun's first coordinate system, where 1
// is half the shorter side of the calibration's sensor: X · NormScale − CenterX, which
// lensfun computes in double and rounds once, here fused.
public float2 normalized(float2 pixel, Modifier m)
{
    return float2(fma(pixel.x, m.frame.x, -m.frame.y), fma(pixel.y, m.frame.x, -m.frame.z));
}

// A point of the first coordinate system as a pixel: (u + CenterX) · NormUnScale.
public float2 pixel(float2 point, Modifier m)
{
    return float2((point.x + m.frame.y) * m.frame.w, (point.y + m.frame.z) * m.frame.w);
}

// The coordinate maps in lensfun's order of priority, the same for the three channels:
// the scale (100), then the distortion (750), ModifyCoord_Scale and ModifyCoord_Dist_*.
public float2 coordinates(float2 point, Modifier m)
{
    float2 p = point * m.maps.x;
    float model = m.maps.y;
    float4 k = m.distortion;
    float ru2 = p.x * p.x + p.y * p.y;
    if (model == POLY3)
    {
        // Rd = Ru · (1 − k1 + k1 · Ru²).
        p = p * (k.y + k.x * ru2);
    }
    else if (model == POLY5)
    {
        // Rd = Ru · (1 + k1 · Ru² + k2 · Ru⁴), the sum in double in lensfun, here the
        // smaller terms first.
        p = p * (1.0 + (k.x * ru2 + k.y * ru2 * ru2));
    }
    else if (model == PTLENS)
    {
        // Rd = Ru · (a · Ru³ + b · Ru² + c · Ru + d).
        float r = sqrt(ru2);
        p = p * (k.x * ru2 * r + k.y * ru2 + k.z * r + k.w);
    }
    return p;
}

// TCA poly3 on one channel: Rd = Ru · (b · Ru² + c · Ru + v), with lensfun's branch that
// skips the square roots where neither channel's c is set.
float2 tca_poly3(float2 p, float v, float c, float b, bool roots)
{
    float ru2 = p.x * p.x + p.y * p.y;
    float poly2 = roots ? b * ru2 + c * sqrt(ru2) + v : b * ru2 + v;
    return p * poly2;
}

// TCA on red's position (`blue` false) or blue's, after every coordinate map,
// ModifyCoord_TCA_Linear and ModifyCoord_TCA_Poly3; green is never moved.
public float2 tca(float2 p, bool blue, Modifier m)
{
    float model = m.maps.z;
    if (model == TCA_LINEAR)
        return p * (blue ? m.tca.y : m.tca.x);
    if (model == TCA_POLY3)
    {
        bool roots = !(m.tca.z == 0.0 && m.tca.w == 0.0);
        return blue
            ? tca_poly3(p, m.tca.y, m.tca.w, m.tca_b.y, roots)
            : tca_poly3(p, m.tca.x, m.tca.z, m.tca_b.x, roots);
    }
    return p;
}

// Whether devignetting is on.
public bool devignetting(Modifier m)
{
    return m.maps.w != 0.0;
}

// Devignetting's factor at a point of the first coordinate system,
// ModifyColor_DeVignetting_PA's 1 / c with c = 1 + k1 · r² + k2 · r⁴ + k3 · r⁶ and r in
// the second system, where 1 is the half-diagonal. darktable asks lensfun to correct
// pixels of 0.5 and doubles the result, which is this factor rounded to f32. The sum is
// in double in lensfun, here the smaller terms first. lensfun clamps each corrected pixel
// below at 0, so where c is negative, as some calibrations give at the corners, the
// factor is 0; at a c of exactly 0, where lensfun's is infinite, it is 0 too.
public float devignetting_factor(float2 point, Modifier m)
{
    float x = point.x * m.vignetting.w;
    float y = point.y * m.vignetting.w;
    float r2 = x * x + y * y;
    float r4 = r2 * r2;
    float r6 = r4 * r2;
    float c = 1.0 + (m.vignetting.x * r2 + (m.vignetting.y * r4 + m.vignetting.z * r6));
    return c > 0.0 ? 1.0 / c : 0.0;
}
