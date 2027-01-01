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

// An f32 product's exact rounding error, the masked split: the one way a kernel takes
// it (decision 175). Lens correction's lensfun maps use it.
module exact_product;

// a rounded to its leading 12 significant bits by its bits, Veltkamp's split: a − this
// half is exact and fits 12 bits too, so the halves' products are exact. A compiler
// cannot fold the mask, as it may a float identity.
float upper_half(float a)
{
    return asfloat((asuint(a) + 0x800u) & 0xfffff000u);
}

// a · b − p exactly, for p the f32 product (Dekker's product): the sum of the halves'
// four exact products less p. Not fma(a, b, −p): RADV splits WGSL's fma into a product
// and a sum where it may contract them, shares the product with p's and folds the
// difference to 0, so fma's exact error is 0 there. Exact while |a · b| stays above
// about 2⁻¹⁰³ (10⁻³¹): the error's lowest bit is 2^(e_a + e_b − 46), for e_a and e_b
// the factors' exponents, and below that it falls under f32's least subnormal, 2⁻¹⁴⁹.
// Image-scale values always lie above it; a kernel that takes smaller ones handles
// them itself.
public float product_error(float a, float b, float p)
{
    float ah = upper_half(a);
    float al = a - ah;
    float bh = upper_half(b);
    float bl = b - bh;
    return ((ah * bh - p) + ah * bl + al * bh) + al * bl;
}
