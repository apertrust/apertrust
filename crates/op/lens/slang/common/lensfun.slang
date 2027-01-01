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

// lensfun 0.3.4's maps for one pixel in both modes, the part of the Lensfun method's
// kernel that is a pure function (docs/ports/lens-lensfun.md, Per pixel): a pixel into
// lensfun's first coordinate system and back, the coordinate maps darktable's
// `_get_modifier` asks for, the scale, the projection and the distortion or in distort
// mode its inverse, TCA on red and blue or its inverse, and vignetting's factor, 1 / c
// in correct mode and c in distort mode. Each is apertrust-lensfun's restatement
// (crates/lensfun/src/maps.rs, modifier.rs), whose arithmetic lensfun writes in f32 but
// for a few sums and the projections' trigonometry in double, here in f32: the
// projections in forms that keep f32's precision where lensfun's would lose it in
// single precision, and their trigonometry trig.slang's, within a few units whatever
// the GPU's builtins and however a compiler folds its arithmetic, since the maps
// magnify a platform's looser builtins into pixels (docs/ports/lens-lensfun.md,
// Precision and special values). Where lensfun's
// arithmetic gives a value that is not finite, a flag says so, told by comparisons
// alone, never by testing for NaN or an infinity (AGENTS.md rule 25). Distort mode's
// inverses run lensfun's Newton iterations in f32 where lensfun's run in double, each
// radius held as the start and a step from it so that f32 keeps the precision the
// residual's test needs (docs/ports/lens-lensfun.md, Deliberate differences 3), and
// whether each moves a point is lensfun's own decision where the setup has found it
// (apertrust_op_lens::lensfun::rim), looked up from the squared radius rounded as
// lensfun rounds it, and the f32 test's past the radii it decides. Reading the table
// and sampling stay in the kernel, lens.slang.
module lensfun;

import exact_product;
import trig;

// The models of the maps, as `apertrust_op_lens::lensfun::Table` writes them: the
// distortion's, then TCA's.
public static const float POLY3 = 1.0;
public static const float POLY5 = 2.0;
public static const float PTLENS = 3.0;
public static const float TCA_LINEAR = 1.0;
public static const float TCA_POLY3 = 2.0;

// The projections, `apertrust_lensfun::Projection::ALL`'s order from 1: 0 is none.
static const int FISHEYE_RECT = 1;
static const int PANORAMIC_RECT = 2;
static const int ERECT_RECT = 3;
static const int RECT_FISHEYE = 4;
static const int PANORAMIC_FISHEYE = 5;
static const int ERECT_FISHEYE = 6;
static const int RECT_PANORAMIC = 7;
static const int FISHEYE_PANORAMIC = 8;
static const int ERECT_PANORAMIC = 9;
static const int RECT_ERECT = 10;
static const int FISHEYE_ERECT = 11;
static const int PANORAMIC_ERECT = 12;
static const int ORTHOGRAPHIC_ERECT = 13;
static const int ERECT_ORTHOGRAPHIC = 14;
static const int STEREOGRAPHIC_ERECT = 15;
static const int ERECT_STEREOGRAPHIC = 16;
static const int EQUISOLID_ERECT = 17;
static const int ERECT_EQUISOLID = 18;
static const int THOBY_ERECT = 19;
static const int ERECT_THOBY = 20;

// lensfun's stand-in for infinity in the projections, 1.6e16F.
static const float STAND_IN = 1.6e16;
// The largest finite f32.
static const float FLT_MAX = 3.40282347e38;
// The least f32 at or above π/2, the double lensfun compares a float angle with.
static const float HALF_PI_ABOVE = 1.57079637;
// cos(π/2) in double, which lensfun's maps take where an angle is π/2: not 0.
static const float COS_HALF_PI = 6.12323400e-17;
// The projections' EPSLN, 1e-10, as the least f32 above it, so that `v < EPSLN_ABOVE`
// of a float is lensfun's `v <= EPSLN` in double.
static const float EPSLN_ABOVE = 1.00000001e-10;
// lensfun's two constants of Thoby's fisheye, r = k₁ · f · sin(k₂ · θ).
static const float THOBY_K1 = 1.47;
static const float THOBY_K2 = 0.713;

// The modifier for one image size, `lfModifier`, with the callbacks `Initialize` added,
// as the table holds them.
public struct Modifier
{
    // NormScale, CenterX, CenterY and NormUnScale, each rounded to f32.
    public float4 frame;
    // Vignetting's k1, k2 and k3, and 1 / AspectRatioCorrection.
    public float4 vignetting;
    // The scale map's factor, 1 / scale in correct mode and scale in distort mode, or 1
    // without one; the distortion's model, its inverse in distort mode; TCA's model, poly3's
    // inverse in distort mode; and 1 where vignetting is on, else 0.
    public float4 maps;
    // poly3: k1 and 1 − k1, or in distort mode 1 / k1 and (1 − k1) / k1; poly5: k1 and k2;
    // ptlens: a, b, c and d = 1 − a − b − c, the last rounded from double as lensfun rounds
    // it.
    public float4 distortion;
    // linear: kr and kb, in distort mode 1 / kr and 1 / kb; poly3: vr, vb, cr and cb, then
    // br and bb.
    public float4 tca;
    public float4 tca_b;
    // The first and second projection maps, 0 for none, and their dist and inv_dist,
    // the focal length in the first coordinate system and its inverse.
    public float4 projection;
    // 1 where darktable's NaN checks are on (`do_nan_checks`), else 0.
    public float4 checks;
    // What rounding NormScale, CenterX and CenterY to f32 left, then 0.
    public float4 rounding;
    // Where the second projection map sends the first's constant stand-in for infinity,
    // ThobyERect's beyond the model's rim or StereographicERect's at the centre, and 1
    // where that is finite: computed by the setup, as lensfun reduces the sine and the
    // tangent of 10¹⁶ radians in double.
    public float4 stand_in;
    // 1 in distort mode, else 0; then 1 where a coordinate or TCA map moves a pixel, so
    // `lensfun_main` runs, else 0.
    public float4 mode;
    // How many thresholds of the squared radius the distortion's inverse, red's TCA
    // inverse and blue's hold (Rim), then 0, read as an opaque zero (squared_radius) and
    // as the masked split's run-time zero (exact_product.slang).
    public float4 rim;
    // The largest squared radius each decides, 0 where it decides none, then 0.
    public float4 rim_top;
};

// A point of lensfun's first coordinate system, as lensfun's arithmetic gives it, with
// whether that is finite (`finite`; the point then 0, so no infinity or NaN arises here)
// and whether a projection gave its stand-in for infinity (`far`).
public struct Point
{
    public float2 p;
    public bool finite;
    public bool far;
};

Point point_of(float2 p)
{
    Point q;
    q.p = p;
    q.finite = true;
    q.far = false;
    return q;
}

// Whether a · b stays finite in f32, a and b finite.
bool fits(float a, float b)
{
    return abs(b) <= 1.0 || abs(a) <= FLT_MAX / abs(b);
}

// Whether a + b stays finite in f32, a and b finite.
bool sums(float a, float b)
{
    return abs(a) <= FLT_MAX - abs(b);
}

// Whether a · b, both f32, is above `limit` in exact arithmetic, as lensfun's double
// product of two floats is: the product rounded to f32 and its exact error from the
// masked split (decision 175), which the_product_error_is_exact
// (crates/color/tests/exact_product.rs) measures on each driver.
bool exact_above(float a, float b, float limit, uint zero)
{
    float q = a * b;
    float e = product_error(a, b, q, zero);
    return q > limit || (q == limit && e > 0.0);
}

// atan2, within a few units (trig.slang), 0 at (0, 0) as libm gives it.
float angle(float y, float x)
{
    return trig_atan2(y, x);
}

// A pixel of the image at the pipe's scale in lensfun's first coordinate system, where 1
// is half the shorter side of the calibration's sensor: X · NormScale − CenterX, which
// lensfun computes in double and rounds once. Here each double is two floats, its
// rounding and what that left: the first's X · NormScale − CenterX from the masked split,
// product_less, correctly rounded where the product nearly cancels CenterX however a
// driver fuses it, plus the second's, a correction small enough that its own rounding
// does not matter. On the image's centre lines, where the product does cancel, a
// projection near its pole multiplies the result by millions, so its rounding from f32's
// frame alone would move the pixel by tens of pixels. crates/color/tests/exact_product.rs
// measures product_less on each driver.
public float2 normalized(float2 pixel, Modifier m)
{
    uint zero = asuint(m.rim.w);
    float2 high = float2(product_less(pixel.x, m.frame.x, m.frame.y, zero),
        product_less(pixel.y, m.frame.x, m.frame.z, zero));
    return high + (pixel * m.rounding.x - m.rounding.yz);
}

// A point of the first coordinate system as a pixel: (u + CenterX) · NormUnScale, not
// finite where lensfun's double would not fit a float.
public Point pixel(Point point, Modifier m)
{
    float2 u = point.p + m.frame.yz;
    point.finite = point.finite && fits(u.x, m.frame.w) && fits(u.y, m.frame.w);
    point.p = point.finite ? u * m.frame.w : float2(0.0);
    return point;
}

// The direction an equirectangular point (x, y) gives, from its longitude φ = x / dist
// and latitude a = y / dist, each product in f32 as lensfun takes them: (sin θ · sin φ,
// cos θ, sin θ · cos φ) of lensfun's polar angle θ = π/2 − a and longitude φ, which its
// folds of θ into [0, π] leave as they are. lensfun computes θ in double, whose cosine
// near the equator f32 would lose; sin θ = cos a and cos θ = sin a keep it.
float3 erect_direction(float2 p, float id)
{
    float2 a = trig_sincos(p.y * id);
    float2 phi = trig_sincos(p.x * id);
    return float3(a.y * phi.x, a.x, a.y * phi.y);
}

// The tail of the maps from a fisheye to equirectangular: the point at angle θ from the
// axis, given by its sine and cosine, in the azimuth of (x, y) at radius r, lensfun's
// `vx = cos θ`, `vy = sin θ · cos φ`, then (dist · atan2(vy, vx), dist · atan(sin θ ·
// sin φ / √(vx² + vy²))), with cos φ = x / r and sin φ = y / r.
float2 to_erect(float sin_theta, float cos_theta, float2 p, float r, float d)
{
    if (r == 0.0)
        return float2(0.0);
    float vy = sin_theta * p.x / r;
    float w = sin_theta * p.y / r;
    return float2(d * angle(vy, cos_theta), d * trig_atan(w / sqrt(cos_theta * cos_theta + vy * vy)));
}

// One of lensfun's twenty projection maps, ModifyCoord_Geom_<to>_<from>, from a point of
// the target's projection to one of the lens's, with lensfun's dist `d` and inv_dist
// `id`: finite false where lensfun's result is not (OrthographicERect's and
// EquisolidERect's asin of a ratio above 1, ERectStereographic's division by 0), far
// where it gives its stand-in for infinity.
Point project(int kind, Point q, float d, float id, uint zero)
{
    float x = q.p.x;
    float y = q.p.y;
    float2 o = q.p;
    switch (kind)
    {
    case FISHEYE_RECT:
    {
        float r = sqrt(x * x + y * y);
        float theta = r * id;
        if (theta >= HALF_PI_ABOVE)
        {
            o = STAND_IN * q.p;
            q.far = true;
        }
        else if (theta != 0.0)
            o = (trig_tan(theta) / theta) * q.p;
        break;
    }
    case RECT_FISHEYE:
    {
        float r = sqrt(x * x + y * y) * id;
        o = (r == 0.0 ? 1.0 : trig_atan(r) / r) * q.p;
        break;
    }
    case PANORAMIC_RECT:
    {
        float xs = x * id;
        o = float2(d * trig_tan(xs), y / trig_cos(xs));
        break;
    }
    case RECT_PANORAMIC:
    {
        float xs = d * trig_atan(x * id);
        o = float2(xs, y * trig_cos(xs * id));
        break;
    }
    case FISHEYE_PANORAMIC:
    case FISHEYE_ERECT:
    {
        float r = sqrt(x * x + y * y);
        float theta = r * id;
        float s = theta == 0.0 ? id : trig_sin(theta) / r;
        float vx = trig_cos(theta);
        float vy = s * x;
        float n = sqrt(vx * vx + vy * vy);
        float along = d * angle(vy, vx);
        o = kind == FISHEYE_PANORAMIC
            ? float2(along, d * s * y / n)
            : float2(along, d * trig_atan(s * y / n));
        break;
    }
    case PANORAMIC_FISHEYE:
    {
        float phi = x * id;
        float s = d * trig_sin(phi);
        float r = sqrt(s * s + y * y);
        float theta = r == 0.0 ? 0.0 : d * angle(r, d * trig_cos(phi)) / r;
        o = float2(theta * s, theta * y);
        break;
    }
    case ERECT_RECT:
    {
        // dist · tan φ and dist / (tan θ · cos φ) = dist · tan a / cos φ.
        float phi = x * id;
        o = float2(d * trig_tan(phi), d * trig_tan(y * id) / trig_cos(phi));
        break;
    }
    case RECT_ERECT:
        o = float2(d * angle(x, d), d * angle(y, sqrt(d * d + x * x)));
        break;
    case ERECT_FISHEYE:
    {
        float3 v = erect_direction(q.p, id);
        float r = sqrt(v.x * v.x + v.y * v.y);
        o = r == 0.0 ? float2(0.0) : (d * angle(r, v.z) / r) * v.xy;
        break;
    }
    case ERECT_PANORAMIC:
        o = float2(x, d * trig_tan(y * id));
        break;
    case PANORAMIC_ERECT:
        o = float2(x, d * trig_atan(y * id));
        break;
    case ORTHOGRAPHIC_ERECT:
    {
        // θ = asin(r / dist): sin θ = r · inv_dist and cos θ = √(1 − sin² θ).
        float r = sqrt(x * x + y * y);
        q.finite = !(r < d && exact_above(r, id, 1.0, zero));
        float s = 1.0;
        float c = COS_HALF_PI;
        if (r < d)
        {
            s = min(r * id, 1.0);
            c = sqrt((1.0 - s) * (1.0 + s));
        }
        o = to_erect(s, c, q.p, r, d);
        break;
    }
    case ERECT_ORTHOGRAPHIC:
        // dist · sin θ in the direction's azimuth: dist times its first two components.
        o = d * erect_direction(q.p, id).xy;
        break;
    case STEREOGRAPHIC_ERECT:
    {
        // c = 2 atan(rh / 2): sin c / rh = 4 / (4 + rh²), cos c = (4 − rh²) / (4 + rh²).
        float xs = x * id;
        float ys = y * id;
        float rh = sqrt(xs * xs + ys * ys);
        if (rh < EPSLN_ABOVE)
        {
            o = float2(0.0, STAND_IN);
            q.far = true;
            break;
        }
        float t = 4.0 + rh * rh;
        float latitude = trig_asin(clamp(4.0 * ys / t, -1.0, 1.0)) * d;
        // 4 − rh² as (2 − rh)(2 + rh), whose sign is exact and which is 0 only at rh = 2:
        // as a difference, a driver may round rh² or fuse it, and near rh = 2 the sign
        // would follow the driver (decision 175).
        float cosc = (2.0 - rh) * (2.0 + rh);
        if (cosc != 0.0 || abs(xs) >= EPSLN_ABOVE)
            o = float2(angle(4.0 * xs, cosc) * d, latitude);
        else
        {
            o = float2(STAND_IN, latitude);
            q.far = true;
        }
        break;
    }
    case ERECT_STEREOGRAPHIC:
    {
        float lon = x * id;
        float lat = y * id;
        float cosphi = trig_cos(lat);
        float below = fma(cosphi, trig_cos(lon), 1.0);
        q.finite = below != 0.0;
        float ksp = q.finite ? d * 2.0 / below : 0.0;
        o = float2(ksp * cosphi * trig_sin(lon), ksp * trig_sin(lat));
        break;
    }
    case EQUISOLID_ERECT:
    {
        // θ = 2 asin(r / 2dist): with q = sin(θ/2), sin θ = 2q · cos(θ/2), cos θ = 1 −
        // 2q², and sin θ · x / r = x · inv_dist · cos(θ/2).
        float r = sqrt(x * x + y * y);
        q.finite = !(r < d * 2.0 && exact_above(r, id, 2.0, zero));
        if (r < d * 2.0)
        {
            float h = min(r * id * 0.5, 1.0);
            float c2 = sqrt((1.0 - h) * (1.0 + h));
            float c = 1.0 - 2.0 * h * h;
            float vy = x * id * c2;
            float w = y * id * c2;
            o = float2(d * angle(vy, c), d * trig_atan(w / sqrt(c * c + vy * vy)));
        }
        else
            o = to_erect(1.0, COS_HALF_PI, q.p, r, d);
        break;
    }
    case ERECT_EQUISOLID:
    {
        // 1 + cos φ cos λ = 2 (cos²(φ/2) cos²(λ/2) + sin²(φ/2) sin²(λ/2)), with no
        // cancellation near the antipode.
        float lambda = x / d;
        float phi = y / d;
        float cc = trig_cos(0.5 * phi) * trig_cos(0.5 * lambda);
        float ss = trig_sin(0.5 * phi) * trig_sin(0.5 * lambda);
        float sum = 2.0 * (cc * cc + ss * ss);
        if (sum < EPSLN_ABOVE)
        {
            o = float2(STAND_IN);
            q.far = true;
        }
        else
        {
            float k1 = sqrt(2.0 / sum);
            o = float2(d * k1 * trig_cos(phi) * trig_sin(lambda), d * k1 * trig_sin(phi));
        }
        break;
    }
    case THOBY_ERECT:
    {
        float r = sqrt(x * x + y * y);
        float rho = r * id;
        if (rho < -THOBY_K1 || rho > THOBY_K1)
        {
            o = float2(STAND_IN);
            q.far = true;
            break;
        }
        // asin(rho / k₁) as atan2(rho, √((k₁ − rho)(k₁ + rho))), exact near the rim.
        float theta = angle(rho, sqrt((THOBY_K1 - rho) * (THOBY_K1 + rho))) / THOBY_K2;
        o = to_erect(trig_sin(theta), trig_cos(theta), q.p, r, d);
        break;
    }
    case ERECT_THOBY:
    {
        float3 v = erect_direction(q.p, id);
        float h = sqrt(v.x * v.x + v.y * v.y);
        float rho = (THOBY_K1 * d) * trig_sin(angle(h, v.z) * THOBY_K2);
        o = h == 0.0 ? float2(rho, 0.0) : (rho / h) * v.xy;
        break;
    }
    default:
        break;
    }
    q.p = q.finite ? o : float2(0.0);
    return q;
}

// Whether the table holds distort mode's callbacks, lensfun's `reverse`.
public bool reverse(Modifier m)
{
    return m.mode.x != 0.0;
}

// Whether a coordinate or TCA map moves a pixel, so that `lensfun_main` runs.
public bool warps(Modifier m)
{
    return m.mode.y != 0.0;
}

// The projection's one or two maps (500), ModifyCoord_Geom_*. Where the first map of a
// conversion through equirectangular gives its constant stand-in for infinity, the
// second's image of it is the setup's; where StereographicERect gives its stand-in for
// the longitude alone, on a circle's two points, the stand-in is kept.
Point projections(Point q, Modifier m)
{
    int first = int(m.projection.x);
    int second = int(m.projection.y);
    if (first != 0)
        q = project(first, q, m.projection.z, m.projection.w, asuint(m.rim.w));
    bool constant = q.far && (first == THOBY_ERECT || (first == STEREOGRAPHIC_ERECT && q.p.x == 0.0));
    if (second != 0 && constant)
    {
        q.finite = m.stand_in.z != 0.0;
        q.far = false;
        q.p = m.stand_in.xy;
    }
    else if (second != 0 && q.finite && !q.far)
        q = project(second, q, m.projection.z, m.projection.w, asuint(m.rim.w));
    return q;
}

// Distort mode's Newton iterations (ModifyCoord_UnDist_* and ModifyCoord_UnTCA_Poly3):
// lensfun solves the polynomial for the radius ru whose image is the point's radius rd,
// from ru = rd, until the residual is within NEWTON_EPS, and gives up after six steps,
// leaving the point as it is. lensfun runs them in double; here ru is held as rd and a
// step d from it, the residual a polynomial in d whose coefficients are computed once
// from rd, so that f32 keeps what the test of the residual needs: poly3's residual,
// divided by k1, has terms of rd / k1, a thousand times the residual's tolerance on a
// weak lens, which f32's rounding of ru alone would pass.
static const int UNDIST_POLY3 = 1;
static const int UNDIST_POLY5 = 2;
static const int UNDIST_PTLENS = 3;
static const int UNTCA_POLY3 = 4;

// NEWTON_EPS (lensfunprv.h), 1e-5 in double: a float residual f passes lensfun's
// `fru >= -NEWTON_EPS && fru < NEWTON_EPS` where |f| is at most the largest float
// below 1e-5, this one.
static const float NEWTON_EPS = 9.99999974737875e-6;
// lensfun gives up once its step count passes 5: at most six steps and seven residuals.
static const int NEWTON_STEPS = 6;
// A radius past this, in the first coordinate system, about 10⁹ pixels, ends the
// iteration as not converging, the point left as it is, so that no residual overflows
// f32: lensfun's cubic or quintic polynomial there needs far more than six steps to come
// back to the frame, and a point that far out is clamped to the same edge either way.
static const float NEWTON_FAR = 1.0e6;

// Where lensfun's inverse moves a point, as the setup found it for the f32 radii up to
// the frame's that it decides (apertrust_op_lens::lensfun::rim): lensfun decides in
// double from the radius rd = sqrtf(x² + y²) alone, so the setup gives each run of radii
// with the other decision as the least squared radius s = x² + y² that reaches it, its
// threshold, and a point decides from s, as lensfun rounds it, by how many thresholds
// are at most s: an even number moves it, an odd number leaves it. Past the largest s
// decided, or where the setup decided none, the kernel's own f32 test decides
// (UNDECIDED).
static const int UNDECIDED = 0;
static const int MOVES = 1;
static const int STAYS = 2;

// The inverses' lists of thresholds, in the table after the modifier: the
// distortion's, then red's TCA inverse and blue's.
public static const int RIM_DISTORTION = 0;
public static const int RIM_RED = 1;
public static const int RIM_BLUE = 2;

// The thresholds of all three lists, one after the other, as the kernel's table holds
// them.
public interface IThresholds
{
    public float at(uint i);
}

// x² + y² as lensfun's floats give it, each square rounded, then their sum: each square
// goes through its bits ORed with the table's 0, which no compiler can see is 0, so none
// fuses a square into the sum as an fma, as RADV's and NVIDIA's compilers may.
float squared_radius(float2 p, Modifier m)
{
    uint zero = asuint(m.rim.w);
    float xx = asfloat(asuint(p.x * p.x) | zero);
    float yy = asfloat(asuint(p.y * p.y) | zero);
    return xx + yy;
}

// lensfun's decision at squared radius s for the inverse of list `list`: MOVES, STAYS,
// or UNDECIDED past what the setup decided. A binary search for how many thresholds are
// at most s.
int decision<T : IThresholds>(float s, int list, Modifier m, T thresholds)
{
    float top = list == RIM_DISTORTION ? m.rim_top.x : (list == RIM_RED ? m.rim_top.y : m.rim_top.z);
    if (!(s <= top))
        return UNDECIDED;
    uint before = list == RIM_DISTORTION ? 0 : (list == RIM_RED ? uint(m.rim.x) : uint(m.rim.x + m.rim.y));
    uint n = uint(list == RIM_DISTORTION ? m.rim.x : (list == RIM_RED ? m.rim.y : m.rim.z));
    uint lo = 0;
    uint hi = n;
    for (int i = 0; i < 32 && lo < hi; i++)
    {
        uint mid = (lo + hi) / 2;
        if (thresholds.at(before + mid) <= s)
            lo = mid + 1;
        else
            hi = mid;
    }
    return lo % 2 == 0 ? MOVES : STAYS;
}

// One inverse at one point: the radius rd and the residual as a polynomial in the step
// d from it, f(rd + d) = e0 + e1·d + … + e5·d⁵, its Taylor coefficients at rd.
struct Inverse
{
    float rd;
    // e0 to e3.
    float4 low;
    // e4 and e5.
    float2 high;
};

// rd³ + A·rd − B, poly3's residual at ru = rd (k: 1 / k1 and A = (1 − k1) / k1; B = rd /
// k1 as lensfun's float), from terms near rd / k1 that nearly cancel: A − 1 / k1 is
// exact where both lie within a factor of 2, as they do for |k1| below a half, and B's
// rounding error is Dekker's; rd³ carries its rounding errors. On the rim of what six
// steps solve the seventh residual can lie within 10⁻⁷ of the test, so without B's and
// rd³'s errors the test decides a pixel there on the other side from lensfun's. rd³
// enters the sum guarded (exact_product.slang): fused into it, as RADV and lavapipe do,
// its product would be exact there and its error counted twice. So does its sum with
// A·rd, which nearly cancels: Metal's fast math otherwise adds the errors to A·rd first,
// where they round away.
float poly3_c0(float rd, float4 k, uint zero)
{
    float b = rd * k.x;
    float p = rd * rd;
    float q = guarded(p * rd, zero);
    float cube_lo = product_error(rd, rd, p, zero) * rd + product_error(p, rd, q, zero);
    return guarded(q + (k.y - k.x) * rd, zero) + (product_error(k.x, rd, b, zero) + cube_lo);
}

// The residual's Taylor coefficients at ru = rd, each model's as lensfun writes the
// residual:
// - poly3, divided by k1: ru³ + A·ru − B (k: 1 / k1, A);
// - poly5: ru · (1 + k1 ru² + k2 ru⁴) − rd (k: k1, k2);
// - ptlens: ru · (a ru³ + b ru² + c ru + d) − rd (k: a, b, c, d);
// - TCA poly3: b ru³ + c ru² + v ru − rd (k: v, c, b).
// Near the rim of what Newton solves the residual's slope falls to a few hundredths, so
// its rounding is magnified into the radius: as a polynomial in the step, which f32
// holds far finer than ru, the terms that cancel are each rounded once, where the
// residual's in ru would carry ru's rounding times the slope of all but its linear term.
Inverse inverse_of(int model, float rd, float4 k, uint zero)
{
    Inverse s;
    s.rd = rd;
    s.high = float2(0.0);
    float r2 = rd * rd;
    if (model == UNDIST_POLY3)
        s.low = float4(poly3_c0(rd, k, zero), fma(3.0 * rd, rd, k.y), 3.0 * rd, 1.0);
    else if (model == UNDIST_POLY5)
    {
        // rd³ · (k1 + k2 rd²), 1 + 3k1 rd² + 5k2 rd⁴, 3k1 rd + 10k2 rd³, k1 + 10k2 rd²,
        // 5k2 rd and k2.
        float k2r2 = k.y * r2;
        s.low = float4(r2 * rd * (k.x + k2r2), 1.0 + r2 * (3.0 * k.x + 5.0 * k2r2),
            rd * (3.0 * k.x + 10.0 * k2r2), k.x + 10.0 * k2r2);
        s.high = float2(5.0 * k.y * rd, k.y);
    }
    else if (model == UNDIST_PTLENS)
    {
        // rd · (d − 1) + rd² · (a rd² + b rd + c), d − 1 exact; 4a rd³ + 3b rd² + 2c rd +
        // d, 6a rd² + 3b rd + c, 4a rd + b and a.
        s.low = float4(rd * (k.w - 1.0) + r2 * (k.x * r2 + k.y * rd + k.z),
            (4.0 * k.x) * r2 * rd + (3.0 * k.y) * r2 + (2.0 * k.z) * rd + k.w,
            (6.0 * k.x) * r2 + (3.0 * k.y) * rd + k.z, (4.0 * k.x) * rd + k.y);
        s.high = float2(k.x, 0.0);
    }
    else
        // TCA poly3, k: v, c and b. rd · (v − 1) + rd² · (b rd + c), v − 1 exact; 3b rd² +
        // 2c rd + v, 3b rd + c and b.
        s.low = float4(rd * (k.x - 1.0) + r2 * (k.z * rd + k.y),
            (3.0 * k.z) * r2 + (2.0 * k.y) * rd + k.x, (3.0 * k.z) * rd + k.y, k.z);
    return s;
}

// The residual and its derivative at ru = rd + d, by Horner's rule in d.
float2 residual(Inverse s, float d)
{
    float4 e = s.low;
    float2 h = s.high;
    float f = e.x + d * (e.y + d * (e.z + d * (e.w + d * (h.x + d * h.y))));
    float df = e.y + d * (2.0 * e.z + d * (3.0 * e.w + d * (4.0 * h.x + d * (5.0 * h.y))));
    return float2(f, df);
}

// Newton's method on `s` as lensfun runs it: from ru = rd, seven residuals at most, the
// iteration ending where one is within NEWTON_EPS. Where lensfun moves the point
// (`moves`, its decision), the radius is the iterate where the f32 residual first
// passes, or where none does, the one after the sixth step, lensfun's own last; else
// the iteration fails where the seventh residual does not pass. Either way it fails
// where ru passes NEWTON_FAR, or where a step would carry it past NEWTON_FAR, as at a
// derivative of 0, where lensfun's step is infinite and it never converges. The step
// from rd in `d`.
bool newton(Inverse s, bool moves, out float d)
{
    d = 0.0;
    for (int step = 0; step <= NEWTON_STEPS; step++)
    {
        if (abs(s.rd + d) > NEWTON_FAR)
            return false;
        float2 r = residual(s, d);
        if (abs(r.x) <= NEWTON_EPS)
            return true;
        if (step == NEWTON_STEPS)
            return moves;
        if (abs(r.x) > NEWTON_FAR * abs(r.y))
            return false;
        d -= r.x / r.y;
    }
    return false;
}

// The point p moved to the radius Newton finds for the model, as lensfun's inverses move
// it: × ru / rd, here p + p · (d / rd). Left as it is where rd is 0, where lensfun
// leaves it (its decision from the squared radius, list `list` of the thresholds), where
// Newton fails, where the radius found is negative (`positive` false: the distortion's
// inverses) or not positive (`positive`: TCA's), or where p's squared radius passes
// f32's largest value, where lensfun's radius is infinite and its Newton never
// converges.
float2 invert<T : IThresholds>(float2 p, int model, float4 k, bool positive, int list, Modifier m,
    T thresholds)
{
    if (!(fits(p.x, p.x) && fits(p.y, p.y) && sums(p.x * p.x, p.y * p.y)))
        return p;
    float s = squared_radius(p, m);
    float rd = sqrt(s);
    if (rd == 0.0 || rd > NEWTON_FAR)
        return p;
    int decided = decision(s, list, m, thresholds);
    if (decided == STAYS)
        return p;
    float d;
    if (!newton(inverse_of(model, rd, k, asuint(m.rim.w)), decided == MOVES, d))
        return p;
    if (positive ? d <= -rd : d < -rd)
        return p;
    float t = d / rd;
    return float2(fma(p.x, t, p.x), fma(p.y, t, p.y));
}

// The distortion's inverse (250), ModifyCoord_UnDist_*, by Newton's method.
float2 undistort<T : IThresholds>(float2 p, Modifier m, T thresholds)
{
    float model = m.maps.y;
    if (model == POLY3)
        return invert(p, UNDIST_POLY3, m.distortion, false, RIM_DISTORTION, m, thresholds);
    if (model == POLY5)
        return invert(p, UNDIST_POLY5, m.distortion, false, RIM_DISTORTION, m, thresholds);
    if (model == PTLENS)
        return invert(p, UNDIST_PTLENS, m.distortion, false, RIM_DISTORTION, m, thresholds);
    return p;
}

// The coordinate maps in lensfun's order of priority, the same for the three channels.
// In correct mode the scale (100), the projection's one or two maps (500), then the
// distortion (750), ModifyCoord_Scale, ModifyCoord_Geom_* and ModifyCoord_Dist_*; in
// distort mode the distortion's inverse (250), the projection's maps (500), then the
// scale (900). The inverse's decisions from `thresholds`.
public Point coordinates<T : IThresholds>(float2 point, Modifier m, T thresholds)
{
    if (reverse(m))
    {
        Point q = projections(point_of(undistort(point, m, thresholds)), m);
        float s = m.maps.x;
        bool ok = q.finite && fits(q.p.x, s) && fits(q.p.y, s);
        q.finite = ok;
        q.p = ok ? q.p * s : float2(0.0);
        return q;
    }
    Point q = projections(point_of(point * m.maps.x), m);
    float2 p = q.p;
    float model = m.maps.y;
    float4 k = m.distortion;
    // Whether lensfun's f32 arithmetic stays finite, for a point a projection sent far.
    bool ok = q.finite && fits(p.x, p.x) && fits(p.y, p.y) && sums(p.x * p.x, p.y * p.y);
    float ru2 = ok ? p.x * p.x + p.y * p.y : 0.0;
    if (model == POLY3)
    {
        // Rd = Ru · (1 − k1 + k1 · Ru²).
        ok = ok && fits(k.x, ru2);
        float poly2 = k.y + k.x * ru2;
        ok = ok && fits(p.x, poly2) && fits(p.y, poly2);
        p = p * poly2;
    }
    else if (model == POLY5)
    {
        // Rd = Ru · (1 + k1 · Ru² + k2 · Ru⁴), the sum in double in lensfun, here the
        // smaller terms first.
        ok = ok && fits(k.x, ru2) && fits(k.y * ru2, ru2) && fits(k.y, ru2);
        float poly4 = 1.0 + (k.x * ru2 + k.y * ru2 * ru2);
        ok = ok && fits(p.x, poly4) && fits(p.y, poly4);
        p = p * poly4;
    }
    else if (model == PTLENS)
    {
        // Rd = Ru · (a · Ru³ + b · Ru² + c · Ru + d).
        float r = sqrt(ru2);
        ok = ok && fits(k.x, ru2) && fits(k.x * ru2, r) && fits(k.y, ru2);
        float poly3 = k.x * ru2 * r + k.y * ru2 + k.z * r + k.w;
        ok = ok && fits(p.x, poly3) && fits(p.y, poly3);
        p = p * poly3;
    }
    q.finite = ok;
    q.p = ok ? p : float2(0.0);
    return q;
}

// TCA poly3 on one channel: Rd = Ru · (b · Ru² + c · Ru + v), with lensfun's branch that
// skips the square roots where neither channel's c is set.
Point tca_poly3(Point q, float v, float c, float b, bool roots)
{
    float2 p = q.p;
    bool ok = q.finite && fits(p.x, p.x) && fits(p.y, p.y) && sums(p.x * p.x, p.y * p.y);
    float ru2 = ok ? p.x * p.x + p.y * p.y : 0.0;
    ok = ok && fits(b, ru2);
    float poly2 = roots ? b * ru2 + c * sqrt(ru2) + v : b * ru2 + v;
    ok = ok && fits(p.x, poly2) && fits(p.y, poly2);
    q.finite = ok;
    q.p = ok ? p * poly2 : float2(0.0);
    return q;
}

// TCA poly3's inverse on one channel, ModifyCoord_UnTCA_Poly3: b · Ru³ + c · Ru² + v ·
// Ru = Rd solved by Newton's method, the point moved only to a positive radius.
Point untca_poly3<T : IThresholds>(Point q, float v, float c, float b, int list, Modifier m,
    T thresholds)
{
    if (q.finite)
        q.p = invert(q.p, UNTCA_POLY3, float4(v, c, b, 0.0), true, list, m, thresholds);
    return q;
}

// TCA on red's position (`blue` false) or blue's, after every coordinate map,
// ModifyCoord_TCA_Linear and ModifyCoord_TCA_Poly3, or in distort mode
// ModifyCoord_UnTCA_Linear, whose terms are the inverses, and ModifyCoord_UnTCA_Poly3,
// its decisions from `thresholds`; green is never moved.
public Point tca<T : IThresholds>(Point q, bool blue, Modifier m, T thresholds)
{
    float model = m.maps.z;
    if (model == TCA_LINEAR)
    {
        float k = blue ? m.tca.y : m.tca.x;
        q.finite = q.finite && fits(q.p.x, k) && fits(q.p.y, k);
        q.p = q.finite ? q.p * k : float2(0.0);
        return q;
    }
    if (model == TCA_POLY3 && reverse(m))
    {
        return blue
            ? untca_poly3(q, m.tca.y, m.tca.w, m.tca_b.y, RIM_BLUE, m, thresholds)
            : untca_poly3(q, m.tca.x, m.tca.z, m.tca_b.x, RIM_RED, m, thresholds);
    }
    if (model == TCA_POLY3)
    {
        bool roots = !(m.tca.z == 0.0 && m.tca.w == 0.0);
        return blue
            ? tca_poly3(q, m.tca.y, m.tca.w, m.tca_b.y, roots)
            : tca_poly3(q, m.tca.x, m.tca.z, m.tca_b.x, roots);
    }
    return q;
}

// Whether darktable's NaN checks are on: then a channel whose position is not finite is
// written 0.
public bool nan_checks(Modifier m)
{
    return m.checks.x != 0.0;
}

// Whether vignetting is on.
public bool vignetting(Modifier m)
{
    return m.maps.w != 0.0;
}

// Vignetting's factor at a point of the first coordinate system: in correct mode
// ModifyColor_DeVignetting_PA's 1 / c, in distort mode ModifyColor_Vignetting_PA's c,
// with c = 1 + k1 · r² + k2 · r⁴ + k3 · r⁶ and r in the second system, where 1 is the
// half-diagonal. darktable asks lensfun to correct pixels of 0.5 and doubles the result,
// which is this factor rounded to f32. The sum is in double in lensfun, here the smaller
// terms first. lensfun clamps each corrected pixel below at 0, so where c is negative, as
// some calibrations give at the corners, the factor is 0; at a c of exactly 0, where
// lensfun's 1 / c is infinite, it is 0 too.
public float vignetting_factor(float2 point, Modifier m)
{
    float x = point.x * m.vignetting.w;
    float y = point.y * m.vignetting.w;
    float r2 = x * x + y * y;
    float r4 = r2 * r2;
    float r6 = r4 * r2;
    float c = 1.0 + (m.vignetting.x * r2 + (m.vignetting.y * r4 + m.vignetting.z * r6));
    if (c <= 0.0)
        return 0.0;
    return reverse(m) ? c : 1.0 / c;
}
