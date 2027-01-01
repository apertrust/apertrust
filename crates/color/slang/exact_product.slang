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

// f32 products with no rounding error, the masked split (decision 175): each factor split
// into 12-bit halves by a bit mask, so every product of two halves is exact, and the same
// whether a driver fuses it into a sum or not. The sums of those products add the large
// ones first, where they cancel, and rely on no sum's exact error (TwoSum or Fast2Sum),
// which drivers fold. The one way a kernel takes a product's exact error; Lens
// correction's lensfun maps and its refined hypot use them, and
// crates/color/tests/exact_product.rs measures them on a GPU adapter against exact
// arithmetic. Each holds while the products stay above about 2⁻¹⁰³ (10⁻³¹): a half
// product's lowest bit is 2^(e_a + e_b − 46), for e_a and e_b the factors' exponents, and
// below that it falls under f32's least subnormal, 2⁻¹⁴⁹. Image-scale values always lie
// above it; a kernel that takes smaller ones handles them itself.
module exact_product;

// a rounded to its leading 12 significant bits by its bits, Veltkamp's split: a − this
// half is exact and fits 12 bits too, so the halves' products are exact. A compiler
// cannot fold the mask, as it may a float identity.
float upper_half(float a)
{
    return asfloat((asuint(a) + 0x800u) & 0xfffff000u);
}

// a as its upper half and the exact remainder.
float2 halves(float a)
{
    float high = upper_half(a);
    return float2(high, a - high);
}

// a · b − c for c near a · b, from the halves' four exact products, the largest first.
// Where c lies within 2⁻¹⁴ of a · b, every sum but the last is exact: the first by
// Sterbenz, the next two since each result fits 24 bits on the grid of the term it adds,
// so the result is correctly rounded there. Elsewhere it is within 2.5 units in the last
// place, as crates/color/tests/exact_product.rs holds it; the worst measured is 2.0.
public float product_less(float a, float b, float c)
{
    float2 x = halves(a);
    float2 y = halves(b);
    return ((x.x * y.x - c) + x.x * y.y) + x.y * y.x + x.y * y.y;
}

// a · b − p exactly, for p the f32 product (Dekker's product): p lies within a unit of
// a · b, so product_less's every sum is exact. Not fma(a, b, −p): RADV splits WGSL's fma
// into a product and a sum where it may contract them, shares the product with p's and
// folds the difference to 0, so fma's exact error is 0 there.
public float product_error(float a, float b, float p)
{
    return product_less(a, b, p);
}

// a² + b² − h² for a ≥ b ≥ 0 and h the f32 square root of a² + b², the residual of
// darktable's refined hypot, of the order of 2⁻²³ · h²: the halves' nine exact products
// in one fixed order, the squares of the upper halves first, ah² − hh², which nearly
// cancel, then bh², then the cross terms, then the squares of the remainders. It relies
// on no sum being exact, and is not always: ah² − hh² fits 24 bits on ah²'s grid but
// where a and b lie just below a power of 2 and close to each other, and the sum with bh²
// rounds where b is much smaller than a, each by far less than the residual's unit. It
// has no branch: with one choosing among three orders of the sums, each exact nearly
// everywhere in strict f32, all three drivers measured rearranged them, and 1.7 to 7.7%
// of the hypots lost their last bit.
public float square_residual(float a, float b, float h)
{
    float2 x = halves(a);
    float2 y = halves(b);
    float2 z = halves(h);
    float high = ((x.x * x.x - z.x * z.x) + y.x * y.x)
        + (x.x * (x.y + x.y) - z.x * (z.y + z.y));
    return (high + y.x * (y.y + y.y)) + ((x.y * x.y - z.y * z.y) + y.y * y.y);
}
