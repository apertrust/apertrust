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

// Generated from slang/ashift.slang by tools/build-kernels.sh. Do not edit.

struct PassHeader_std140_0
{
    @align(16) width_0 : u32,
    @align(4) height_0 : u32,
    @align(8) origin_x_0 : u32,
    @align(4) origin_y_0 : u32,
    @align(16) full_width_0 : u32,
    @align(4) full_height_0 : u32,
    @align(8) scale_0 : f32,
    @align(4) repeat_0 : u32,
    @align(16) input_base_0 : u32,
    @align(4) output_base_0 : u32,
    @align(8) reserved0_0 : u32,
    @align(4) reserved1_0 : u32,
};

struct AshiftParams_std140_0
{
    @align(16) inverse_0 : array<vec4<f32>, i32(3)>,
    @align(16) clip_0 : vec2<f32>,
    @align(8) scale_in_0 : f32,
    @align(4) scale_out_0 : f32,
    @align(16) output_origin_0 : vec2<u32>,
    @align(8) input_origin_0 : vec2<u32>,
    @align(16) input_size_0 : vec2<u32>,
    @align(8) interpolator_0 : u32,
    @align(4) zero_0 : u32,
    @align(16) bounds_0 : vec4<u32>,
    @align(16) tangents_0 : array<vec4<f32>, i32(12)>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) ashift_0 : AshiftParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn _d_clamp_0( dpx_0 : DiffPair_float_0,  dpMin_0 : DiffPair_float_0,  dpMax_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S1 : f32 = clamp(dpx_0.primal_0, dpMin_0.primal_0, dpMax_0.primal_0);
    var _S2 : bool;
    if(((dpx_0.primal_0) >= (dpMin_0.primal_0)))
    {
        _S2 = ((dpx_0.primal_0) <= (dpMax_0.primal_0));
    }
    else
    {
        _S2 = false;
    }
    var _S3 : f32;
    if(_S2)
    {
        _S3 = dpx_0.differential_0;
    }
    else
    {
        if(((dpx_0.primal_0) < (dpMin_0.primal_0)))
        {
            _S3 = dpMin_0.differential_0;
        }
        else
        {
            _S3 = dpMax_0.differential_0;
        }
    }
    var _S4 : DiffPair_float_0 = DiffPair_float_0( _S1, _S3 );
    return _S4;
}

struct Pixel4c_0
{
     kx_0 : array<f32, i32(6)>,
     ky_0 : array<f32, i32(6)>,
     scale_1 : f32,
     x0_0 : i32,
     y0_0 : i32,
     last_x_0 : i32,
     last_y_0 : i32,
     count_0 : i32,
     outside_0 : bool,
};

struct Input_0
{
     offset_0 : vec2<i32>,
     width_1 : i32,
};

fn mirror_0( i_0 : i32,  last_0 : i32) -> i32
{
    if((i_0 < i32(0)))
    {
        return - i_0;
    }
    if((i_0 > last_0))
    {
        return i32(2) * last_0 - i_0;
    }
    return i_0;
}

fn Pixel4c_row_0( this_0 : Pixel4c_0,  i_1 : i32) -> i32
{
    return mirror_0(this_0.y0_0 + i_1, this_0.last_y_0);
}

fn Pixel4c_column_0( this_1 : Pixel4c_0,  j_0 : i32) -> i32
{
    return mirror_0(this_1.x0_0 + j_0, this_1.last_x_0);
}

fn Input_pixel_0( this_2 : Input_0,  x_0 : i32,  y_0 : i32) -> vec4<f32>
{
    return input_0[(y_0 + this_2.offset_0.y) * this_2.width_1 + x_0 + this_2.offset_0.x];
}

fn interpolate_0( p_0 : Pixel4c_0,  pixels_0 : Input_0) -> vec4<f32>
{
    if(p_0.outside_0)
    {
        return vec4<f32>(0.0f);
    }
    var _S5 : vec4<f32> = vec4<f32>(0.0f);
    var _S6 : bool = (i32(0) < (p_0.count_0));
    var sum_0 : vec4<f32>;
    if(_S6)
    {
        var _S7 : i32 = Pixel4c_row_0(p_0, i32(0));
        if(_S6)
        {
            sum_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(0)), _S7);
        }
        else
        {
            sum_0 = _S5;
        }
        if((i32(1) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(1)), _S7);
        }
        if((i32(2) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(2)), _S7);
        }
        if((i32(3) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(3)), _S7);
        }
        if((i32(4) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(4)), _S7);
        }
        if((i32(5) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(5)), _S7);
        }
        sum_0 = vec4<f32>(p_0.ky_0[i32(0)]) * sum_0;
    }
    else
    {
        sum_0 = _S5;
    }
    var _S8 : bool = (i32(1) < (p_0.count_0));
    var h_0 : vec4<f32>;
    if(_S8)
    {
        var _S9 : i32 = Pixel4c_row_0(p_0, i32(1));
        if(_S6)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(0)), _S9);
        }
        else
        {
            h_0 = _S5;
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(1)), _S9);
        }
        if((i32(2) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(2)), _S9);
        }
        if((i32(3) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(3)), _S9);
        }
        if((i32(4) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(4)), _S9);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(5)), _S9);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(1)]) * h_0;
    }
    var _S10 : bool = (i32(2) < (p_0.count_0));
    if(_S10)
    {
        var _S11 : i32 = Pixel4c_row_0(p_0, i32(2));
        if(_S6)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(0)), _S11);
        }
        else
        {
            h_0 = _S5;
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(1)), _S11);
        }
        if(_S10)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(2)), _S11);
        }
        if((i32(3) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(3)), _S11);
        }
        if((i32(4) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(4)), _S11);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(5)), _S11);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(2)]) * h_0;
    }
    var _S12 : bool = (i32(3) < (p_0.count_0));
    if(_S12)
    {
        var _S13 : i32 = Pixel4c_row_0(p_0, i32(3));
        if(_S6)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(0)), _S13);
        }
        else
        {
            h_0 = _S5;
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(1)), _S13);
        }
        if(_S10)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(2)), _S13);
        }
        if(_S12)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(3)), _S13);
        }
        if((i32(4) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(4)), _S13);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(5)), _S13);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(3)]) * h_0;
    }
    var _S14 : bool = (i32(4) < (p_0.count_0));
    if(_S14)
    {
        var _S15 : i32 = Pixel4c_row_0(p_0, i32(4));
        if(_S6)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(0)), _S15);
        }
        else
        {
            h_0 = _S5;
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(1)), _S15);
        }
        if(_S10)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(2)), _S15);
        }
        if(_S12)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(3)), _S15);
        }
        if(_S14)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(4)), _S15);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(5)), _S15);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(4)]) * h_0;
    }
    var _S16 : bool = (i32(5) < (p_0.count_0));
    if(_S16)
    {
        var _S17 : i32 = Pixel4c_row_0(p_0, i32(5));
        if(_S6)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(0)), _S17);
        }
        else
        {
            h_0 = _S5;
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(1)), _S17);
        }
        if(_S10)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(2)), _S17);
        }
        if(_S12)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(3)), _S17);
        }
        if(_S14)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(4)), _S17);
        }
        if(_S16)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(pixels_0, Pixel4c_column_0(p_0, i32(5)), _S17);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(5)]) * h_0;
    }
    return sum_0 * vec4<f32>(p_0.scale_1);
}

struct DiffPair_vectorx3Cfloatx2C4x3E_0
{
     primal_0 : vec4<f32>,
     differential_0 : vec4<f32>,
};

struct Pixel4c_Differential_0
{
     kx_1 : array<f32, i32(6)>,
     ky_1 : array<f32, i32(6)>,
     scale_2 : f32,
};

struct DiffPair_Pixel4c_0
{
     primal_0 : Pixel4c_0,
     differential_0 : Pixel4c_Differential_0,
};

fn s_fwd_interpolate_0( dpp_0 : DiffPair_Pixel4c_0,  pixels_1 : Input_0) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    if(dpp_0.primal_0.outside_0)
    {
        var _S18 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), vec4<f32>(0.0f) );
        return _S18;
    }
    var _S19 : vec4<f32> = vec4<f32>(0.0f);
    var _S20 : vec4<f32> = vec4<f32>(0.0f);
    var _S21 : bool = (i32(0) < (dpp_0.primal_0.count_0));
    var _S22 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(0));
    var _S23 : bool = (i32(1) < (dpp_0.primal_0.count_0));
    var _S24 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(0));
    var _S25 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(1));
    var _S26 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(1));
    var _S27 : bool = (i32(2) < (dpp_0.primal_0.count_0));
    var _S28 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(2));
    var _S29 : bool = (i32(3) < (dpp_0.primal_0.count_0));
    var _S30 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(2));
    var _S31 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(3));
    var _S32 : bool = (i32(4) < (dpp_0.primal_0.count_0));
    var _S33 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(4));
    var _S34 : bool = (i32(5) < (dpp_0.primal_0.count_0));
    var _S35 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(3));
    var _S36 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(5));
    var _S37 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(4));
    var _S38 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(5));
    var sum_1 : vec4<f32>;
    var s_diff_sum_0 : vec4<f32>;
    if(_S21)
    {
        if(_S21)
        {
            var _S39 : vec4<f32> = Input_pixel_0(pixels_1, _S24, _S22);
            var _S40 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S39;
            sum_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S39;
            s_diff_sum_0 = _S40;
        }
        else
        {
            sum_1 = _S19;
            s_diff_sum_0 = _S20;
        }
        if(_S23)
        {
            var _S41 : vec4<f32> = Input_pixel_0(pixels_1, _S26, _S22);
            var _S42 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S41;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S41;
            s_diff_sum_0 = _S42;
        }
        if(_S27)
        {
            var _S43 : vec4<f32> = Input_pixel_0(pixels_1, _S28, _S22);
            var _S44 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S43;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S43;
            s_diff_sum_0 = _S44;
        }
        if(_S29)
        {
            var _S45 : vec4<f32> = Input_pixel_0(pixels_1, _S31, _S22);
            var _S46 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S45;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S45;
            s_diff_sum_0 = _S46;
        }
        if(_S32)
        {
            var _S47 : vec4<f32> = Input_pixel_0(pixels_1, _S33, _S22);
            var _S48 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S47;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S47;
            s_diff_sum_0 = _S48;
        }
        if(_S34)
        {
            var _S49 : vec4<f32> = Input_pixel_0(pixels_1, _S36, _S22);
            var _S50 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S49;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S49;
            s_diff_sum_0 = _S50;
        }
        var _S51 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(0)]);
        var _S52 : vec4<f32> = vec4<f32>(dpp_0.differential_0.ky_1[i32(0)]) * sum_1 + s_diff_sum_0 * _S51;
        sum_1 = _S51 * sum_1;
        s_diff_sum_0 = _S52;
    }
    else
    {
        sum_1 = _S19;
        s_diff_sum_0 = _S20;
    }
    var h_1 : vec4<f32>;
    var s_diff_h_0 : vec4<f32>;
    if(_S23)
    {
        if(_S21)
        {
            var _S53 : vec4<f32> = Input_pixel_0(pixels_1, _S24, _S25);
            var _S54 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S53;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S53;
            s_diff_h_0 = _S54;
        }
        else
        {
            h_1 = _S19;
            s_diff_h_0 = _S20;
        }
        if(_S23)
        {
            var _S55 : vec4<f32> = Input_pixel_0(pixels_1, _S26, _S25);
            var _S56 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S55;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S55;
            s_diff_h_0 = _S56;
        }
        if(_S27)
        {
            var _S57 : vec4<f32> = Input_pixel_0(pixels_1, _S28, _S25);
            var _S58 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S57;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S57;
            s_diff_h_0 = _S58;
        }
        if(_S29)
        {
            var _S59 : vec4<f32> = Input_pixel_0(pixels_1, _S31, _S25);
            var _S60 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S59;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S59;
            s_diff_h_0 = _S60;
        }
        if(_S32)
        {
            var _S61 : vec4<f32> = Input_pixel_0(pixels_1, _S33, _S25);
            var _S62 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S61;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S61;
            s_diff_h_0 = _S62;
        }
        if(_S34)
        {
            var _S63 : vec4<f32> = Input_pixel_0(pixels_1, _S36, _S25);
            var _S64 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S63;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S63;
            s_diff_h_0 = _S64;
        }
        var _S65 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(1)]);
        var s_diff_sum_1 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(1)]) * h_1 + s_diff_h_0 * _S65);
        sum_1 = sum_1 + _S65 * h_1;
        s_diff_sum_0 = s_diff_sum_1;
    }
    if(_S27)
    {
        if(_S21)
        {
            var _S66 : vec4<f32> = Input_pixel_0(pixels_1, _S24, _S30);
            var _S67 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S66;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S66;
            s_diff_h_0 = _S67;
        }
        else
        {
            h_1 = _S19;
            s_diff_h_0 = _S20;
        }
        if(_S23)
        {
            var _S68 : vec4<f32> = Input_pixel_0(pixels_1, _S26, _S30);
            var _S69 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S68;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S68;
            s_diff_h_0 = _S69;
        }
        if(_S27)
        {
            var _S70 : vec4<f32> = Input_pixel_0(pixels_1, _S28, _S30);
            var _S71 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S70;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S70;
            s_diff_h_0 = _S71;
        }
        if(_S29)
        {
            var _S72 : vec4<f32> = Input_pixel_0(pixels_1, _S31, _S30);
            var _S73 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S72;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S72;
            s_diff_h_0 = _S73;
        }
        if(_S32)
        {
            var _S74 : vec4<f32> = Input_pixel_0(pixels_1, _S33, _S30);
            var _S75 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S74;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S74;
            s_diff_h_0 = _S75;
        }
        if(_S34)
        {
            var _S76 : vec4<f32> = Input_pixel_0(pixels_1, _S36, _S30);
            var _S77 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S76;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S76;
            s_diff_h_0 = _S77;
        }
        var _S78 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(2)]);
        var s_diff_sum_2 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(2)]) * h_1 + s_diff_h_0 * _S78);
        sum_1 = sum_1 + _S78 * h_1;
        s_diff_sum_0 = s_diff_sum_2;
    }
    if(_S29)
    {
        if(_S21)
        {
            var _S79 : vec4<f32> = Input_pixel_0(pixels_1, _S24, _S35);
            var _S80 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S79;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S79;
            s_diff_h_0 = _S80;
        }
        else
        {
            h_1 = _S19;
            s_diff_h_0 = _S20;
        }
        if(_S23)
        {
            var _S81 : vec4<f32> = Input_pixel_0(pixels_1, _S26, _S35);
            var _S82 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S81;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S81;
            s_diff_h_0 = _S82;
        }
        if(_S27)
        {
            var _S83 : vec4<f32> = Input_pixel_0(pixels_1, _S28, _S35);
            var _S84 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S83;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S83;
            s_diff_h_0 = _S84;
        }
        if(_S29)
        {
            var _S85 : vec4<f32> = Input_pixel_0(pixels_1, _S31, _S35);
            var _S86 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S85;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S85;
            s_diff_h_0 = _S86;
        }
        if(_S32)
        {
            var _S87 : vec4<f32> = Input_pixel_0(pixels_1, _S33, _S35);
            var _S88 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S87;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S87;
            s_diff_h_0 = _S88;
        }
        if(_S34)
        {
            var _S89 : vec4<f32> = Input_pixel_0(pixels_1, _S36, _S35);
            var _S90 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S89;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S89;
            s_diff_h_0 = _S90;
        }
        var _S91 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(3)]);
        var s_diff_sum_3 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(3)]) * h_1 + s_diff_h_0 * _S91);
        sum_1 = sum_1 + _S91 * h_1;
        s_diff_sum_0 = s_diff_sum_3;
    }
    if(_S32)
    {
        if(_S21)
        {
            var _S92 : vec4<f32> = Input_pixel_0(pixels_1, _S24, _S37);
            var _S93 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S92;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S92;
            s_diff_h_0 = _S93;
        }
        else
        {
            h_1 = _S19;
            s_diff_h_0 = _S20;
        }
        if(_S23)
        {
            var _S94 : vec4<f32> = Input_pixel_0(pixels_1, _S26, _S37);
            var _S95 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S94;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S94;
            s_diff_h_0 = _S95;
        }
        if(_S27)
        {
            var _S96 : vec4<f32> = Input_pixel_0(pixels_1, _S28, _S37);
            var _S97 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S96;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S96;
            s_diff_h_0 = _S97;
        }
        if(_S29)
        {
            var _S98 : vec4<f32> = Input_pixel_0(pixels_1, _S31, _S37);
            var _S99 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S98;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S98;
            s_diff_h_0 = _S99;
        }
        if(_S32)
        {
            var _S100 : vec4<f32> = Input_pixel_0(pixels_1, _S33, _S37);
            var _S101 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S100;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S100;
            s_diff_h_0 = _S101;
        }
        if(_S34)
        {
            var _S102 : vec4<f32> = Input_pixel_0(pixels_1, _S36, _S37);
            var _S103 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S102;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S102;
            s_diff_h_0 = _S103;
        }
        var _S104 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(4)]);
        var s_diff_sum_4 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(4)]) * h_1 + s_diff_h_0 * _S104);
        sum_1 = sum_1 + _S104 * h_1;
        s_diff_sum_0 = s_diff_sum_4;
    }
    if(_S34)
    {
        if(_S21)
        {
            var _S105 : vec4<f32> = Input_pixel_0(pixels_1, _S24, _S38);
            var _S106 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S105;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S105;
            s_diff_h_0 = _S106;
        }
        else
        {
            h_1 = _S19;
            s_diff_h_0 = _S20;
        }
        if(_S23)
        {
            var _S107 : vec4<f32> = Input_pixel_0(pixels_1, _S26, _S38);
            var _S108 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S107;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S107;
            s_diff_h_0 = _S108;
        }
        if(_S27)
        {
            var _S109 : vec4<f32> = Input_pixel_0(pixels_1, _S28, _S38);
            var _S110 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S109;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S109;
            s_diff_h_0 = _S110;
        }
        if(_S29)
        {
            var _S111 : vec4<f32> = Input_pixel_0(pixels_1, _S31, _S38);
            var _S112 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S111;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S111;
            s_diff_h_0 = _S112;
        }
        if(_S32)
        {
            var _S113 : vec4<f32> = Input_pixel_0(pixels_1, _S33, _S38);
            var _S114 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S113;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S113;
            s_diff_h_0 = _S114;
        }
        if(_S34)
        {
            var _S115 : vec4<f32> = Input_pixel_0(pixels_1, _S36, _S38);
            var _S116 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S115;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S115;
            s_diff_h_0 = _S116;
        }
        var _S117 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(5)]);
        var s_diff_sum_5 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(5)]) * h_1 + s_diff_h_0 * _S117);
        sum_1 = sum_1 + _S117 * h_1;
        s_diff_sum_0 = s_diff_sum_5;
    }
    var _S118 : vec4<f32> = vec4<f32>(dpp_0.primal_0.scale_1);
    var _S119 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( sum_1 * _S118, s_diff_sum_0 * _S118 + vec4<f32>(dpp_0.differential_0.scale_2) * sum_1 );
    return _S119;
}

struct DiffPair_vectorx3Cfloatx2C2x3E_0
{
     primal_0 : vec2<f32>,
     differential_0 : vec2<f32>,
};

fn _d_clamp_vector_0( dpx_1 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpy_0 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpz_0 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S120 : DiffPair_float_0 = DiffPair_float_0( dpx_1.primal_0[i32(0)], dpx_1.differential_0[i32(0)] );
    var _S121 : DiffPair_float_0 = DiffPair_float_0( dpy_0.primal_0[i32(0)], dpy_0.differential_0[i32(0)] );
    var _S122 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(0)], dpz_0.differential_0[i32(0)] );
    var dp_elem_0 : DiffPair_float_0 = _d_clamp_0(_S120, _S121, _S122);
    var result_0 : vec2<f32>;
    result_0[i32(0)] = dp_elem_0.primal_0;
    var d_result_0 : vec2<f32>;
    d_result_0[i32(0)] = dp_elem_0.differential_0;
    var _S123 : DiffPair_float_0 = DiffPair_float_0( dpx_1.primal_0[i32(1)], dpx_1.differential_0[i32(1)] );
    var _S124 : DiffPair_float_0 = DiffPair_float_0( dpy_0.primal_0[i32(1)], dpy_0.differential_0[i32(1)] );
    var _S125 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(1)], dpz_0.differential_0[i32(1)] );
    var dp_elem_1 : DiffPair_float_0 = _d_clamp_0(_S123, _S124, _S125);
    result_0[i32(1)] = dp_elem_1.primal_0;
    d_result_0[i32(1)] = dp_elem_1.differential_0;
    var _S126 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( result_0, d_result_0 );
    return _S126;
}

fn _d_abs_0( dpx_2 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S127 : DiffPair_float_0 = DiffPair_float_0( abs(dpx_2.primal_0), select(select(-1.0f, 0.0f, (dpx_2.primal_0) == 0.0f), 1.0f, ((dpx_2.primal_0) > 0.0f)) * dpx_2.differential_0 );
    return _S127;
}

fn mat3mulv_0( r0_0 : vec4<f32>,  r1_0 : vec4<f32>,  r2_0 : vec4<f32>,  v_0 : vec3<f32>) -> vec3<f32>
{
    var _S128 : f32 = v_0.y;
    var _S129 : f32 = v_0.x;
    return vec3<f32>(fma(_S128, r0_0.y, fma(_S129, r0_0.x, r0_0.z)), fma(r1_0.y, _S128, r1_0.x * _S129) + r1_0.z, fma(r2_0.y, _S128, r2_0.x * _S129) + r2_0.z);
}

fn upper_half_0( a_0 : f32) -> f32
{
    return (bitcast<f32>(((((bitcast<u32>((a_0))) + u32(2048)) & (u32(4294963200))))));
}

fn halves_0( a_1 : f32) -> vec2<f32>
{
    var high_0 : f32 = upper_half_0(a_1);
    return vec2<f32>(high_0, a_1 - high_0);
}

fn guarded_0( p_1 : f32,  zero_1 : u32) -> f32
{
    return (bitcast<f32>((((bitcast<u32>((p_1))) | (zero_1)))));
}

fn product_less_0( a_2 : f32,  b_0 : f32,  c_0 : f32,  zero_2 : u32) -> f32
{
    var x_1 : vec2<f32> = halves_0(a_2);
    var y_1 : vec2<f32> = halves_0(b_0);
    var _S130 : f32 = x_1.x;
    var _S131 : f32 = y_1.x;
    var _S132 : f32 = y_1.y;
    var _S133 : f32 = x_1.y;
    return guarded_0(guarded_0(guarded_0(guarded_0(_S130 * _S131, zero_2) - guarded_0(c_0, zero_2), zero_2) + guarded_0(_S130 * _S132, zero_2), zero_2) + guarded_0(_S133 * _S131, zero_2), zero_2) + guarded_0(_S133 * _S132, zero_2);
}

fn quotient_remainder_0( a_3 : f32,  b_1 : f32,  q_0 : f32,  zero_3 : u32) -> f32
{
    return product_less_0(- q_0, b_1, - a_3, zero_3);
}

fn nearer_quotient_0( a_4 : f32,  b_2 : f32,  q_1 : f32,  zero_4 : u32) -> f32
{
    var r_0 : f32 = quotient_remainder_0(a_4, b_2, q_1, zero_4);
    var bits_0 : u32 = (bitcast<u32>((q_1)));
    var away_0 : bool = (((((((bitcast<u32>((r_0))) ^ ((bitcast<u32>((b_2)))))) ^ (bits_0))) & (u32(2147483648)))) == u32(0);
    var unit_0 : f32 = (bitcast<f32>(((u32(max(i32((((bits_0 >> (u32(23)))) & (u32(255)))) - i32(23), i32(1))) << (u32(23))))));
    var edge_0 : bool;
    if(!away_0)
    {
        edge_0 = ((bits_0 & (u32(8388607)))) == u32(0);
    }
    else
    {
        edge_0 = false;
    }
    var _S134 : f32;
    if(edge_0)
    {
        _S134 = 0.25f;
    }
    else
    {
        _S134 = 0.5f;
    }
    var limit_0 : f32 = _S134 * unit_0 * abs(b_2);
    var size_0 : f32 = abs(r_0);
    var steps_0 : bool;
    if((size_0 > limit_0))
    {
        steps_0 = true;
    }
    else
    {
        if(size_0 == limit_0)
        {
            edge_0 = ((bits_0 & (u32(1)))) != u32(0);
        }
        else
        {
            edge_0 = false;
        }
        steps_0 = edge_0;
    }
    var step_0 : u32;
    if(steps_0)
    {
        step_0 = u32(1);
    }
    else
    {
        step_0 = u32(0);
    }
    if(away_0)
    {
        step_0 = bits_0 + step_0;
    }
    else
    {
        step_0 = bits_0 - min(step_0, (bits_0 & (u32(2147483647))));
    }
    return (bitcast<f32>((step_0)));
}

fn nearest_quotient_0( a_5 : f32,  b_3 : f32,  q_2 : f32,  zero_5 : u32) -> f32
{
    var _S135 : f32 = q_2;
    var i_2 : i32 = i32(0);
    loop
    {
        if((i_2 < i32(4)))
        {
        }
        else
        {
            break;
        }
        var next_0 : f32 = nearer_quotient_0(a_5, b_3, _S135, zero_5);
        if((bitcast<u32>((next_0))) == (bitcast<u32>((_S135))))
        {
            break;
        }
        var _S136 : i32 = i_2 + i32(1);
        _S135 = next_0;
        i_2 = _S136;
    }
    return _S135;
}

fn divide_0( a_6 : f32,  b_4 : f32,  zero_6 : u32) -> f32
{
    return nearest_quotient_0(a_6, b_4, a_6 / b_4, zero_6);
}

fn divide_forward_0( a_7 : DiffPair_float_0,  b_5 : DiffPair_float_0,  zero_7 : u32) -> DiffPair_float_0
{
    var _S137 : DiffPair_float_0 = DiffPair_float_0( divide_0(a_7.primal_0, b_5.primal_0, zero_7), (a_7.differential_0 * b_5.primal_0 - a_7.primal_0 * b_5.differential_0) / (b_5.primal_0 * b_5.primal_0) );
    return _S137;
}

fn width_2( itor_0 : i32) -> i32
{
    switch(itor_0)
    {
    case i32(0):
        {
            return i32(1);
        }
    case i32(3):
        {
            return i32(3);
        }
    default :
        {
            return i32(2);
        }
    }
}

fn bilinear_0( v_1 : f32) -> f32
{
    return 1.0f - abs(v_1);
}

fn s_fwd_bilinear_0( dpv_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S138 : DiffPair_float_0 = DiffPair_float_0( dpv_0.primal_0, dpv_0.differential_0 );
    var _S139 : DiffPair_float_0 = _d_abs_0(_S138);
    var _S140 : DiffPair_float_0 = DiffPair_float_0( 1.0f - _S139.primal_0, 0.0f - _S139.differential_0 );
    return _S140;
}

fn bicubic_0( v_2 : f32) -> f32
{
    var a_8 : f32 = abs(v_2);
    var t2_0 : f32 = v_2 * v_2;
    var t5_0 : f32 = 5.0f * a_8;
    var r12_0 : f32 = (a_8 * (t5_0 - 8.0f - t2_0) + 4.0f) * 0.5f;
    var r01_0 : f32 = ((3.0f * t2_0 - t5_0) * a_8 + 2.0f) * 0.5f;
    var _S141 : f32;
    if((a_8 <= 1.0f))
    {
        _S141 = r01_0;
    }
    else
    {
        _S141 = r12_0;
    }
    return _S141;
}

fn s_fwd_bicubic_0( dpv_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S142 : DiffPair_float_0 = DiffPair_float_0( dpv_1.primal_0, dpv_1.differential_0 );
    var _S143 : DiffPair_float_0 = _d_abs_0(_S142);
    var t2_1 : f32 = dpv_1.primal_0 * dpv_1.primal_0;
    var _S144 : f32 = dpv_1.differential_0 * dpv_1.primal_0;
    var s_diff_t2_0 : f32 = _S144 + _S144;
    var t5_1 : f32 = 5.0f * _S143.primal_0;
    var _S145 : f32 = _S143.differential_0 * 5.0f;
    var _S146 : f32 = t5_1 - 8.0f - t2_1;
    var r12_1 : f32 = (_S143.primal_0 * _S146 + 4.0f) * 0.5f;
    var _S147 : f32 = (_S143.differential_0 * _S146 + (_S145 - s_diff_t2_0) * _S143.primal_0) * 0.5f;
    var _S148 : f32 = 3.0f * t2_1 - t5_1;
    var r01_1 : f32 = (_S148 * _S143.primal_0 + 2.0f) * 0.5f;
    var _S149 : f32 = ((s_diff_t2_0 * 3.0f - _S145) * _S143.primal_0 + _S143.differential_0 * _S148) * 0.5f;
    var _S150 : f32;
    var _S151 : f32;
    if(((_S143.primal_0) <= 1.0f))
    {
        _S150 = r01_1;
        _S151 = _S149;
    }
    else
    {
        _S150 = r12_1;
        _S151 = _S147;
    }
    var _S152 : DiffPair_float_0 = DiffPair_float_0( _S150, _S151 );
    return _S152;
}

fn sin_fast_0( x_2 : f32) -> f32
{
    var scaled_0 : f32 = 0.40528470277786255f * x_2 * (3.1415927410125732f - abs(x_2));
    return scaled_0 * (0.22499999403953552f * (abs(scaled_0) - 1.0f) + 1.0f);
}

fn s_fwd_sin_fast_0( dpx_3 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S153 : f32 = 0.40528470277786255f * dpx_3.primal_0;
    var _S154 : DiffPair_float_0 = DiffPair_float_0( dpx_3.primal_0, dpx_3.differential_0 );
    var _S155 : DiffPair_float_0 = _d_abs_0(_S154);
    var _S156 : f32 = 3.1415927410125732f - _S155.primal_0;
    var scaled_1 : f32 = _S153 * _S156;
    var s_diff_scaled_0 : f32 = dpx_3.differential_0 * 0.40528470277786255f * _S156 + (0.0f - _S155.differential_0) * _S153;
    var _S157 : DiffPair_float_0 = DiffPair_float_0( scaled_1, s_diff_scaled_0 );
    var _S158 : DiffPair_float_0 = _d_abs_0(_S157);
    var _S159 : f32 = 0.22499999403953552f * (_S158.primal_0 - 1.0f) + 1.0f;
    var _S160 : DiffPair_float_0 = DiffPair_float_0( scaled_1 * _S159, s_diff_scaled_0 * _S159 + _S158.differential_0 * 0.22499999403953552f * scaled_1 );
    return _S160;
}

fn lanczos_0( w_0 : f32,  v_3 : f32) -> f32
{
    var a_9 : i32 = i32(v_3);
    var r_1 : f32 = v_3 - f32(a_9);
    var sign_0 : f32;
    if(((a_9 & (i32(1)))) != i32(0))
    {
        sign_0 = -1.0f;
    }
    else
    {
        sign_0 = 1.0f;
    }
    return (w_0 * sign_0 * sin_fast_0(3.1415927410125732f * r_1) * sin_fast_0(3.1415927410125732f * v_3 / w_0) + 9.99999971718068537e-10f) / (9.8696050643920898f * v_3 * v_3 + 9.99999971718068537e-10f);
}

fn s_fwd_lanczos_0( w_1 : f32,  dpv_2 : DiffPair_float_0) -> DiffPair_float_0
{
    var a_10 : i32 = i32(dpv_2.primal_0);
    var r_2 : f32 = dpv_2.primal_0 - f32(a_10);
    var sign_1 : f32;
    if(((a_10 & (i32(1)))) != i32(0))
    {
        sign_1 = -1.0f;
    }
    else
    {
        sign_1 = 1.0f;
    }
    var _S161 : f32 = w_1 * sign_1;
    var _S162 : f32 = dpv_2.differential_0 * 3.1415927410125732f;
    var _S163 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * r_2, _S162 );
    var _S164 : DiffPair_float_0 = s_fwd_sin_fast_0(_S163);
    var _S165 : f32 = _S161 * _S164.primal_0;
    var _S166 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * dpv_2.primal_0 / w_1, _S162 / w_1 );
    var _S167 : DiffPair_float_0 = s_fwd_sin_fast_0(_S166);
    var num_0 : f32 = _S165 * _S167.primal_0 + 9.99999971718068537e-10f;
    var _S168 : f32 = 9.8696050643920898f * dpv_2.primal_0;
    var denom_0 : f32 = _S168 * dpv_2.primal_0 + 9.99999971718068537e-10f;
    var _S169 : DiffPair_float_0 = DiffPair_float_0( num_0 / denom_0, ((_S164.differential_0 * _S161 * _S167.primal_0 + _S167.differential_0 * _S165) * denom_0 - num_0 * (dpv_2.differential_0 * 9.8696050643920898f * dpv_2.primal_0 + dpv_2.differential_0 * _S168)) / (denom_0 * denom_0) );
    return _S169;
}

fn tap_0( itor_1 : i32,  v_4 : f32) -> f32
{
    switch(itor_1)
    {
    case i32(0):
        {
            return bilinear_0(v_4);
        }
    case i32(1):
        {
            return bicubic_0(v_4);
        }
    case i32(2):
        {
            return lanczos_0(2.0f, v_4);
        }
    default :
        {
            return lanczos_0(3.0f, v_4);
        }
    }
}

fn s_fwd_tap_0( itor_2 : i32,  dpv_3 : DiffPair_float_0) -> DiffPair_float_0
{
    switch(itor_2)
    {
    case i32(0):
        {
            var _S170 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S171 : DiffPair_float_0 = s_fwd_bilinear_0(_S170);
            var _S172 : DiffPair_float_0 = DiffPair_float_0( _S171.primal_0, _S171.differential_0 );
            return _S172;
        }
    case i32(1):
        {
            var _S173 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S174 : DiffPair_float_0 = s_fwd_bicubic_0(_S173);
            var _S175 : DiffPair_float_0 = DiffPair_float_0( _S174.primal_0, _S174.differential_0 );
            return _S175;
        }
    case i32(2):
        {
            var _S176 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S177 : DiffPair_float_0 = s_fwd_lanczos_0(2.0f, _S176);
            var _S178 : DiffPair_float_0 = DiffPair_float_0( _S177.primal_0, _S177.differential_0 );
            return _S178;
        }
    default :
        {
            var _S179 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S180 : DiffPair_float_0 = s_fwd_lanczos_0(3.0f, _S179);
            var _S181 : DiffPair_float_0 = DiffPair_float_0( _S180.primal_0, _S180.differential_0 );
            return _S181;
        }
    }
}

fn taps_0( itor_3 : i32,  t_0 : f32,  k_0 : ptr<function, array<f32, i32(6)>>,  first_0 : ptr<function, i32>) -> f32
{
    var w_2 : i32 = width_2(itor_3);
    var _S182 : i32 = i32(floor(t_0)) - w_2 + i32(1);
    (*first_0) = _S182;
    var _S183 : f32 = t_0 - f32(_S182);
    var _S184 : i32 = i32(2) * w_2;
    var _S185 : f32;
    if((i32(0) < _S184))
    {
        _S185 = tap_0(itor_3, _S183);
    }
    else
    {
        _S185 = 0.0f;
    }
    (*k_0)[i32(0)] = _S185;
    var _S186 : f32;
    if((i32(1) < _S184))
    {
        _S186 = tap_0(itor_3, _S183 - 1.0f);
    }
    else
    {
        _S186 = 0.0f;
    }
    (*k_0)[i32(1)] = _S186;
    var norm_0 : f32 = _S185 + _S186;
    if((i32(2) < _S184))
    {
        _S185 = tap_0(itor_3, _S183 - 2.0f);
    }
    else
    {
        _S185 = 0.0f;
    }
    (*k_0)[i32(2)] = _S185;
    var norm_1 : f32 = norm_0 + _S185;
    if((i32(3) < _S184))
    {
        _S185 = tap_0(itor_3, _S183 - 3.0f);
    }
    else
    {
        _S185 = 0.0f;
    }
    (*k_0)[i32(3)] = _S185;
    var norm_2 : f32 = norm_1 + _S185;
    if((i32(4) < _S184))
    {
        _S185 = tap_0(itor_3, _S183 - 4.0f);
    }
    else
    {
        _S185 = 0.0f;
    }
    (*k_0)[i32(4)] = _S185;
    var norm_3 : f32 = norm_2 + _S185;
    if((i32(5) < _S184))
    {
        _S185 = tap_0(itor_3, _S183 - 5.0f);
    }
    else
    {
        _S185 = 0.0f;
    }
    (*k_0)[i32(5)] = _S185;
    var norm_4 : f32 = norm_3 + _S185;
    var _S187 : bool;
    if(itor_3 == i32(0))
    {
        _S187 = true;
    }
    else
    {
        _S187 = itor_3 == i32(1);
    }
    if(_S187)
    {
        _S185 = 1.0f;
    }
    else
    {
        _S185 = norm_4;
    }
    return _S185;
}

struct DiffPair_arrayx3Cfloatx2C6x3E_0
{
     primal_0 : array<f32, i32(6)>,
     differential_0 : array<f32, i32(6)>,
};

fn s_fwd_taps_0( itor_4 : i32,  dpt_0 : DiffPair_float_0,  dpk_0 : ptr<function, DiffPair_arrayx3Cfloatx2C6x3E_0>,  first_1 : ptr<function, i32>) -> DiffPair_float_0
{
    var w_3 : i32 = width_2(itor_4);
    var _S188 : i32 = i32(floor(dpt_0.primal_0)) - w_3 + i32(1);
    var _S189 : f32 = dpt_0.primal_0 - f32(_S188);
    var _S190 : i32 = i32(2) * w_3;
    var _S191 : DiffPair_float_0 = DiffPair_float_0( _S189, dpt_0.differential_0 );
    var _S192 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S191);
    var _S193 : bool = (i32(1) < _S190);
    var _S194 : DiffPair_float_0 = DiffPair_float_0( _S189 - 1.0f, dpt_0.differential_0 );
    var _S195 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S194);
    var _S196 : bool = (i32(2) < _S190);
    var _S197 : DiffPair_float_0 = DiffPair_float_0( _S189 - 2.0f, dpt_0.differential_0 );
    var _S198 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S197);
    var _S199 : bool = (i32(3) < _S190);
    var _S200 : DiffPair_float_0 = DiffPair_float_0( _S189 - 3.0f, dpt_0.differential_0 );
    var _S201 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S200);
    var _S202 : bool = (i32(4) < _S190);
    var _S203 : DiffPair_float_0 = DiffPair_float_0( _S189 - 4.0f, dpt_0.differential_0 );
    var _S204 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S203);
    var _S205 : bool = (i32(5) < _S190);
    var _S206 : DiffPair_float_0 = DiffPair_float_0( _S189 - 5.0f, dpt_0.differential_0 );
    var _S207 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S206);
    var _S208 : bool = itor_4 == i32(0);
    var _S209 : bool = itor_4 == i32(1);
    var _S210 : f32;
    var _S211 : f32;
    if((i32(0) < _S190))
    {
        _S210 = _S192.primal_0;
        _S211 = _S192.differential_0;
    }
    else
    {
        _S210 = 0.0f;
        _S211 = 0.0f;
    }
    var _S212 : f32;
    var _S213 : f32;
    if(_S193)
    {
        _S212 = _S195.primal_0;
        _S213 = _S195.differential_0;
    }
    else
    {
        _S212 = 0.0f;
        _S213 = 0.0f;
    }
    var norm_5 : f32 = _S210 + _S212;
    var s_diff_norm_0 : f32 = _S211 + _S213;
    var _S214 : f32;
    var _S215 : f32;
    if(_S196)
    {
        _S214 = _S198.primal_0;
        _S215 = _S198.differential_0;
    }
    else
    {
        _S214 = 0.0f;
        _S215 = 0.0f;
    }
    var norm_6 : f32 = norm_5 + _S214;
    var s_diff_norm_1 : f32 = s_diff_norm_0 + _S215;
    var _S216 : f32;
    var _S217 : f32;
    if(_S199)
    {
        _S216 = _S201.primal_0;
        _S217 = _S201.differential_0;
    }
    else
    {
        _S216 = 0.0f;
        _S217 = 0.0f;
    }
    var norm_7 : f32 = norm_6 + _S216;
    var s_diff_norm_2 : f32 = s_diff_norm_1 + _S217;
    var _S218 : f32;
    var _S219 : f32;
    if(_S202)
    {
        _S218 = _S204.primal_0;
        _S219 = _S204.differential_0;
    }
    else
    {
        _S218 = 0.0f;
        _S219 = 0.0f;
    }
    var norm_8 : f32 = norm_7 + _S218;
    var s_diff_norm_3 : f32 = s_diff_norm_2 + _S219;
    var _S220 : f32;
    var _S221 : f32;
    if(_S205)
    {
        _S220 = _S207.primal_0;
        _S221 = _S207.differential_0;
    }
    else
    {
        _S220 = 0.0f;
        _S221 = 0.0f;
    }
    var _S222 : array<f32, i32(6)> = array<f32, i32(6)>( _S210, _S212, _S214, _S216, _S218, _S220 );
    var _S223 : array<f32, i32(6)> = array<f32, i32(6)>( _S211, _S213, _S215, _S217, _S219, _S221 );
    var norm_9 : f32 = norm_8 + _S220;
    var s_diff_norm_4 : f32 = s_diff_norm_3 + _S221;
    var _S224 : bool;
    if(_S208)
    {
        _S224 = true;
    }
    else
    {
        _S224 = _S209;
    }
    if(_S224)
    {
        _S210 = 1.0f;
        _S211 = 0.0f;
    }
    else
    {
        _S210 = norm_9;
        _S211 = s_diff_norm_4;
    }
    (*first_1) = _S188;
    var _S225 : DiffPair_float_0 = DiffPair_float_0( _S210, _S211 );
    (*dpk_0).primal_0 = _S222;
    (*dpk_0).differential_0 = _S223;
    return _S225;
}

fn pixel4c_0( itor_5 : i32,  at_0 : vec2<f32>,  size_1 : vec2<u32>) -> Pixel4c_0
{
    var _S226 : f32 = at_0.x;
    var p_2 : Pixel4c_0;
    var _S227 : array<f32, i32(6)> = p_2.kx_0;
    var first_x_0 : i32;
    var normh_0 : f32 = taps_0(itor_5, _S226, &(_S227), &(first_x_0));
    p_2.kx_0 = _S227;
    var _S228 : f32 = at_0.y;
    var _S229 : array<f32, i32(6)> = p_2.ky_0;
    var first_y_0 : i32;
    var normv_0 : f32 = taps_0(itor_5, _S228, &(_S229), &(first_y_0));
    p_2.ky_0 = _S229;
    p_2.scale_1 = 1.0f / (normh_0 * normv_0);
    var w_4 : i32 = width_2(itor_5);
    p_2.x0_0 = first_x_0;
    p_2.y0_0 = first_y_0;
    var ix_0 : i32 = first_x_0 + w_4 - i32(1);
    var iy_0 : i32 = first_y_0 + w_4 - i32(1);
    var _S230 : i32 = i32(size_1.x);
    p_2.last_x_0 = _S230 - i32(1);
    var _S231 : i32 = i32(size_1.y);
    p_2.last_y_0 = _S231 - i32(1);
    p_2.count_0 = i32(2) * w_4;
    var _S232 : bool;
    if((ix_0 < i32(-1)))
    {
        _S232 = true;
    }
    else
    {
        _S232 = (iy_0 < i32(-1));
    }
    if(_S232)
    {
        _S232 = true;
    }
    else
    {
        _S232 = (ix_0 >= _S230);
    }
    if(_S232)
    {
        _S232 = true;
    }
    else
    {
        _S232 = (iy_0 >= _S231);
    }
    p_2.outside_0 = _S232;
    return p_2;
}

fn s_fwd_pixel4c_0( itor_6 : i32,  dpat_0 : DiffPair_vectorx3Cfloatx2C2x3E_0,  size_2 : vec2<u32>) -> DiffPair_Pixel4c_0
{
    var _S233 : f32 = dpat_0.primal_0.x;
    var _S234 : f32 = dpat_0.differential_0.x;
    var _S235 : i32 = i32(0);
    var _S236 : DiffPair_float_0 = DiffPair_float_0( _S233, _S234 );
    var _S237 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S238 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S236, &(_S237), &(_S235));
    var _S239 : array<f32, i32(6)> = _S237.primal_0;
    var _S240 : array<f32, i32(6)> = _S237.differential_0;
    var _S241 : i32 = _S235;
    var _S242 : f32 = dpat_0.primal_0.y;
    var _S243 : f32 = dpat_0.differential_0.y;
    var _S244 : i32 = i32(0);
    var _S245 : DiffPair_float_0 = DiffPair_float_0( _S242, _S243 );
    var _S246 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S247 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S245, &(_S246), &(_S244));
    var _S248 : array<f32, i32(6)> = _S246.primal_0;
    var _S249 : array<f32, i32(6)> = _S246.differential_0;
    var _S250 : i32 = _S244;
    var _S251 : f32 = _S238.primal_0 * _S247.primal_0;
    var _S252 : f32 = 1.0f / _S251;
    var _S253 : f32 = (0.0f - (_S238.differential_0 * _S247.primal_0 + _S247.differential_0 * _S238.primal_0)) / (_S251 * _S251);
    var w_5 : i32 = width_2(itor_6);
    var ix_1 : i32 = _S235 + w_5 - i32(1);
    var iy_1 : i32 = _S244 + w_5 - i32(1);
    var _S254 : i32 = i32(size_2.x);
    var _S255 : i32 = _S254 - i32(1);
    var _S256 : i32 = i32(size_2.y);
    var _S257 : i32 = _S256 - i32(1);
    var _S258 : i32 = i32(2) * w_5;
    var _S259 : bool;
    if((ix_1 < i32(-1)))
    {
        _S259 = true;
    }
    else
    {
        _S259 = (iy_1 < i32(-1));
    }
    if(_S259)
    {
        _S259 = true;
    }
    else
    {
        _S259 = (ix_1 >= _S254);
    }
    if(_S259)
    {
        _S259 = true;
    }
    else
    {
        _S259 = (iy_1 >= _S256);
    }
    var _S260 : Pixel4c_0 = Pixel4c_0( _S239, _S248, _S252, _S241, _S250, _S255, _S257, _S258, _S259 );
    var _S261 : Pixel4c_Differential_0 = Pixel4c_Differential_0( _S240, _S249, _S253 );
    var _S262 : DiffPair_Pixel4c_0 = DiffPair_Pixel4c_0( _S260, _S261 );
    return _S262;
}

fn original_0( _S263 : vec2<u32>) -> vec3<f32>
{
    return vec3<f32>((vec2<f32>(params_0.ashift_0.output_origin_0 + _S263) + params_0.ashift_0.clip_0) / vec2<f32>(params_0.ashift_0.scale_out_0), 1.0f);
}

fn source_0( _S264 : vec2<u32>) -> vec3<f32>
{
    return mat3mulv_0(params_0.ashift_0.inverse_0[i32(0)], params_0.ashift_0.inverse_0[i32(1)], params_0.ashift_0.inverse_0[i32(2)], original_0(_S264));
}

fn input_of_0() -> Input_0
{
    var pixels_2 : Input_0;
    pixels_2.offset_0 = vec2<i32>(params_0.ashift_0.bounds_0.xy) - vec2<i32>(params_0.ashift_0.input_origin_0);
    pixels_2.width_1 = i32(params_0.ashift_0.input_size_0.x);
    return pixels_2;
}

fn warp_0( _S265 : vec3<f32>) -> vec4<f32>
{
    var _S266 : f32 = _S265.z;
    var divides_0 : bool = ((abs(_S266)) > 9.99999997475242708e-07f);
    var w_6 : f32;
    if(divides_0)
    {
        w_6 = _S266;
    }
    else
    {
        w_6 = 1.0f;
    }
    var _S267 : vec2<u32> = params_0.ashift_0.bounds_0.zw;
    var taps_1 : Pixel4c_0 = pixel4c_0(i32(params_0.ashift_0.interpolator_0), clamp(vec2<f32>(divide_0(params_0.ashift_0.scale_in_0 * _S265.x, w_6, params_0.ashift_0.zero_0), divide_0(params_0.ashift_0.scale_in_0 * _S265.y, w_6, params_0.ashift_0.zero_0)) - vec2<f32>(params_0.ashift_0.bounds_0.xy), vec2<f32>(-8.0f), vec2<f32>(_S267) + vec2<f32>(8.0f)), _S267);
    if(!divides_0)
    {
        return vec4<f32>(0.0f);
    }
    return interpolate_0(taps_1, input_of_0());
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S268 : u32 = id_0.x;
    var _S269 : bool;
    if((_S268 >= (params_0.pass_0.width_0)))
    {
        _S269 = true;
    }
    else
    {
        _S269 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S269)
    {
        return;
    }
    output_0[id_0.y * params_0.pass_0.width_0 + _S268] = warp_0(source_0(id_0.xy));
    return;
}

fn tangent_0( _S270 : u32,  _S271 : vec2<u32>) -> vec3<f32>
{
    var row_0 : u32 = u32(3) * _S270;
    return mat3mulv_0(params_0.ashift_0.tangents_0[row_0], params_0.ashift_0.tangents_0[row_0 + u32(1)], params_0.ashift_0.tangents_0[row_0 + u32(2)], original_0(_S271));
}

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn s_fwd_warp_0( _S272 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S273 : f32 = _S272.primal_0.z;
    var _S274 : f32 = _S272.differential_0.z;
    var _S275 : DiffPair_float_0 = DiffPair_float_0( _S273, 0.0f );
    var divides_1 : bool = ((_d_abs_0(_S275).primal_0) > 9.99999997475242708e-07f);
    var w_7 : f32;
    var s_diff_w_0 : f32;
    if(divides_1)
    {
        w_7 = _S273;
        s_diff_w_0 = _S274;
    }
    else
    {
        w_7 = 1.0f;
        s_diff_w_0 = 0.0f;
    }
    var _S276 : DiffPair_float_0 = DiffPair_float_0( params_0.ashift_0.scale_in_0 * _S272.primal_0.x, _S272.differential_0.x * params_0.ashift_0.scale_in_0 );
    var _S277 : DiffPair_float_0 = DiffPair_float_0( w_7, s_diff_w_0 );
    var _S278 : DiffPair_float_0 = divide_forward_0(_S276, _S277, params_0.ashift_0.zero_0);
    var _S279 : DiffPair_float_0 = DiffPair_float_0( params_0.ashift_0.scale_in_0 * _S272.primal_0.y, _S272.differential_0.y * params_0.ashift_0.scale_in_0 );
    var _S280 : DiffPair_float_0 = divide_forward_0(_S279, _S277, params_0.ashift_0.zero_0);
    var _S281 : vec2<u32> = params_0.ashift_0.bounds_0.zw;
    var _S282 : vec2<f32> = vec2<f32>(0.0f);
    var _S283 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S278.primal_0, _S280.primal_0) - vec2<f32>(params_0.ashift_0.bounds_0.xy), vec2<f32>(_S278.differential_0, _S280.differential_0) );
    var _S284 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(-8.0f), _S282 );
    var _S285 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S281) + vec2<f32>(8.0f), _S282 );
    var _S286 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_clamp_vector_0(_S283, _S284, _S285);
    var _S287 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S286.primal_0, _S286.differential_0 );
    var _S288 : DiffPair_Pixel4c_0 = s_fwd_pixel4c_0(i32(params_0.ashift_0.interpolator_0), _S287, _S281);
    if(!divides_1)
    {
        var _S289 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), vec4<f32>(0.0f) );
        return _S289;
    }
    var _S290 : DiffPair_Pixel4c_0 = DiffPair_Pixel4c_0( _S288.primal_0, _S288.differential_0 );
    var _S291 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_interpolate_0(_S290, input_of_0());
    var _S292 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S291.primal_0, _S291.differential_0 );
    return _S292;
}

fn along_0( _S293 : u32,  _S294 : vec3<f32>,  _S295 : vec2<u32>) -> vec4<f32>
{
    var _S296 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S294, tangent_0(_S293, _S295) );
    return s_fwd_warp_0(_S296).differential_0;
}

@compute
@workgroup_size(16, 16, 1)
fn ashift_backward(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S297 : u32 = id_1.x;
    var _S298 : bool;
    if((_S297 >= (params_0.pass_0.width_0)))
    {
        _S298 = true;
    }
    else
    {
        _S298 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S298)
    {
        return;
    }
    var i_3 : u32 = id_1.y * params_0.pass_0.width_0 + _S297;
    var _S299 : vec2<u32> = id_1.xy;
    var _S300 : vec3<f32> = source_0(_S299);
    var d_out_0 : vec3<f32> = derivative_in_0[i_3].xyz;
    derivative_out_0[i_3] = vec4<f32>(dot(along_0(u32(0), _S300, _S299).xyz, d_out_0), dot(along_0(u32(1), _S300, _S299).xyz, d_out_0), dot(along_0(u32(2), _S300, _S299).xyz, d_out_0), dot(along_0(u32(3), _S300, _S299).xyz, d_out_0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn ashift_forward_diff(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S301 : u32 = id_2.x;
    var _S302 : bool;
    if((_S301 >= (params_0.pass_0.width_0)))
    {
        _S302 = true;
    }
    else
    {
        _S302 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S302)
    {
        return;
    }
    var i_4 : u32 = id_2.y * params_0.pass_0.width_0 + _S301;
    var direction_0 : vec4<f32> = derivative_in_0[i_4];
    var _S303 : vec2<u32> = id_2.xy;
    var _S304 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( source_0(_S303), vec3<f32>(direction_0.x) * tangent_0(u32(0), _S303) + vec3<f32>(direction_0.y) * tangent_0(u32(1), _S303) + vec3<f32>(direction_0.z) * tangent_0(u32(2), _S303) + vec3<f32>(direction_0.w) * tangent_0(u32(3), _S303) );
    derivative_out_0[i_4] = s_fwd_warp_0(_S304).differential_0;
    return;
}

