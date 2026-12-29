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

// Generated from slang/interpolation_test.slang by tools/build-kernels.sh. Do not edit.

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

struct TestParams_std140_0
{
    @align(16) interpolator_0 : u32,
    @align(4) width_1 : u32,
    @align(8) height_1 : u32,
    @align(4) reserved_0 : u32,
    @align(16) direction_0 : vec2<f32>,
    @align(8) reserved1_1 : vec2<f32>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) test_0 : TestParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(3) @group(0) var<storage, read> positions_0 : array<vec2<f32>>;

@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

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

fn Input_pixel_0( x_0 : i32,  y_0 : i32) -> vec4<f32>
{
    return input_0[y_0 * i32(params_0.test_0.width_1) + x_0];
}

fn interpolate_0( p_0 : Pixel4c_0) -> vec4<f32>
{
    if(p_0.outside_0)
    {
        return vec4<f32>(0.0f);
    }
    var _S1 : vec4<f32> = vec4<f32>(0.0f);
    var _S2 : bool = (i32(0) < (p_0.count_0));
    var sum_0 : vec4<f32>;
    if(_S2)
    {
        var _S3 : i32 = Pixel4c_row_0(p_0, i32(0));
        if(_S2)
        {
            sum_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(0)), _S3);
        }
        else
        {
            sum_0 = _S1;
        }
        if((i32(1) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(1)), _S3);
        }
        if((i32(2) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(2)), _S3);
        }
        if((i32(3) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(3)), _S3);
        }
        if((i32(4) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(4)), _S3);
        }
        if((i32(5) < (p_0.count_0)))
        {
            sum_0 = sum_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(5)), _S3);
        }
        sum_0 = vec4<f32>(p_0.ky_0[i32(0)]) * sum_0;
    }
    else
    {
        sum_0 = _S1;
    }
    var _S4 : bool = (i32(1) < (p_0.count_0));
    var h_0 : vec4<f32>;
    if(_S4)
    {
        var _S5 : i32 = Pixel4c_row_0(p_0, i32(1));
        if(_S2)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(0)), _S5);
        }
        else
        {
            h_0 = _S1;
        }
        if(_S4)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(1)), _S5);
        }
        if((i32(2) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(2)), _S5);
        }
        if((i32(3) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(3)), _S5);
        }
        if((i32(4) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(4)), _S5);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(5)), _S5);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(1)]) * h_0;
    }
    var _S6 : bool = (i32(2) < (p_0.count_0));
    if(_S6)
    {
        var _S7 : i32 = Pixel4c_row_0(p_0, i32(2));
        if(_S2)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(0)), _S7);
        }
        else
        {
            h_0 = _S1;
        }
        if(_S4)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(1)), _S7);
        }
        if(_S6)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(2)), _S7);
        }
        if((i32(3) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(3)), _S7);
        }
        if((i32(4) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(4)), _S7);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(5)), _S7);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(2)]) * h_0;
    }
    var _S8 : bool = (i32(3) < (p_0.count_0));
    if(_S8)
    {
        var _S9 : i32 = Pixel4c_row_0(p_0, i32(3));
        if(_S2)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(0)), _S9);
        }
        else
        {
            h_0 = _S1;
        }
        if(_S4)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(1)), _S9);
        }
        if(_S6)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(2)), _S9);
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(3)), _S9);
        }
        if((i32(4) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(4)), _S9);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(5)), _S9);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(3)]) * h_0;
    }
    var _S10 : bool = (i32(4) < (p_0.count_0));
    if(_S10)
    {
        var _S11 : i32 = Pixel4c_row_0(p_0, i32(4));
        if(_S2)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(0)), _S11);
        }
        else
        {
            h_0 = _S1;
        }
        if(_S4)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(1)), _S11);
        }
        if(_S6)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(2)), _S11);
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(3)), _S11);
        }
        if(_S10)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(4)), _S11);
        }
        if((i32(5) < (p_0.count_0)))
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(5)), _S11);
        }
        sum_0 = sum_0 + vec4<f32>(p_0.ky_0[i32(4)]) * h_0;
    }
    var _S12 : bool = (i32(5) < (p_0.count_0));
    if(_S12)
    {
        var _S13 : i32 = Pixel4c_row_0(p_0, i32(5));
        if(_S2)
        {
            h_0 = vec4<f32>(p_0.kx_0[i32(0)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(0)), _S13);
        }
        else
        {
            h_0 = _S1;
        }
        if(_S4)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(1)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(1)), _S13);
        }
        if(_S6)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(2)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(2)), _S13);
        }
        if(_S8)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(3)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(3)), _S13);
        }
        if(_S10)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(4)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(4)), _S13);
        }
        if(_S12)
        {
            h_0 = h_0 + vec4<f32>(p_0.kx_0[i32(5)]) * Input_pixel_0(Pixel4c_column_0(p_0, i32(5)), _S13);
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

fn s_fwd_interpolate_0( dpp_0 : DiffPair_Pixel4c_0) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    if(dpp_0.primal_0.outside_0)
    {
        var _S14 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), vec4<f32>(0.0f) );
        return _S14;
    }
    var _S15 : vec4<f32> = vec4<f32>(0.0f);
    var _S16 : vec4<f32> = vec4<f32>(0.0f);
    var _S17 : bool = (i32(0) < (dpp_0.primal_0.count_0));
    var _S18 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(0));
    var _S19 : bool = (i32(1) < (dpp_0.primal_0.count_0));
    var _S20 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(0));
    var _S21 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(1));
    var _S22 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(1));
    var _S23 : bool = (i32(2) < (dpp_0.primal_0.count_0));
    var _S24 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(2));
    var _S25 : bool = (i32(3) < (dpp_0.primal_0.count_0));
    var _S26 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(2));
    var _S27 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(3));
    var _S28 : bool = (i32(4) < (dpp_0.primal_0.count_0));
    var _S29 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(4));
    var _S30 : bool = (i32(5) < (dpp_0.primal_0.count_0));
    var _S31 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(3));
    var _S32 : i32 = Pixel4c_column_0(dpp_0.primal_0, i32(5));
    var _S33 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(4));
    var _S34 : i32 = Pixel4c_row_0(dpp_0.primal_0, i32(5));
    var sum_1 : vec4<f32>;
    var s_diff_sum_0 : vec4<f32>;
    if(_S17)
    {
        if(_S17)
        {
            var _S35 : vec4<f32> = Input_pixel_0(_S20, _S18);
            var _S36 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S35;
            sum_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S35;
            s_diff_sum_0 = _S36;
        }
        else
        {
            sum_1 = _S15;
            s_diff_sum_0 = _S16;
        }
        if(_S19)
        {
            var _S37 : vec4<f32> = Input_pixel_0(_S22, _S18);
            var _S38 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S37;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S37;
            s_diff_sum_0 = _S38;
        }
        if(_S23)
        {
            var _S39 : vec4<f32> = Input_pixel_0(_S24, _S18);
            var _S40 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S39;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S39;
            s_diff_sum_0 = _S40;
        }
        if(_S25)
        {
            var _S41 : vec4<f32> = Input_pixel_0(_S27, _S18);
            var _S42 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S41;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S41;
            s_diff_sum_0 = _S42;
        }
        if(_S28)
        {
            var _S43 : vec4<f32> = Input_pixel_0(_S29, _S18);
            var _S44 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S43;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S43;
            s_diff_sum_0 = _S44;
        }
        if(_S30)
        {
            var _S45 : vec4<f32> = Input_pixel_0(_S32, _S18);
            var _S46 : vec4<f32> = s_diff_sum_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S45;
            sum_1 = sum_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S45;
            s_diff_sum_0 = _S46;
        }
        var _S47 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(0)]);
        var _S48 : vec4<f32> = vec4<f32>(dpp_0.differential_0.ky_1[i32(0)]) * sum_1 + s_diff_sum_0 * _S47;
        sum_1 = _S47 * sum_1;
        s_diff_sum_0 = _S48;
    }
    else
    {
        sum_1 = _S15;
        s_diff_sum_0 = _S16;
    }
    var h_1 : vec4<f32>;
    var s_diff_h_0 : vec4<f32>;
    if(_S19)
    {
        if(_S17)
        {
            var _S49 : vec4<f32> = Input_pixel_0(_S20, _S21);
            var _S50 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S49;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S49;
            s_diff_h_0 = _S50;
        }
        else
        {
            h_1 = _S15;
            s_diff_h_0 = _S16;
        }
        if(_S19)
        {
            var _S51 : vec4<f32> = Input_pixel_0(_S22, _S21);
            var _S52 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S51;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S51;
            s_diff_h_0 = _S52;
        }
        if(_S23)
        {
            var _S53 : vec4<f32> = Input_pixel_0(_S24, _S21);
            var _S54 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S53;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S53;
            s_diff_h_0 = _S54;
        }
        if(_S25)
        {
            var _S55 : vec4<f32> = Input_pixel_0(_S27, _S21);
            var _S56 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S55;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S55;
            s_diff_h_0 = _S56;
        }
        if(_S28)
        {
            var _S57 : vec4<f32> = Input_pixel_0(_S29, _S21);
            var _S58 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S57;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S57;
            s_diff_h_0 = _S58;
        }
        if(_S30)
        {
            var _S59 : vec4<f32> = Input_pixel_0(_S32, _S21);
            var _S60 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S59;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S59;
            s_diff_h_0 = _S60;
        }
        var _S61 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(1)]);
        var s_diff_sum_1 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(1)]) * h_1 + s_diff_h_0 * _S61);
        sum_1 = sum_1 + _S61 * h_1;
        s_diff_sum_0 = s_diff_sum_1;
    }
    if(_S23)
    {
        if(_S17)
        {
            var _S62 : vec4<f32> = Input_pixel_0(_S20, _S26);
            var _S63 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S62;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S62;
            s_diff_h_0 = _S63;
        }
        else
        {
            h_1 = _S15;
            s_diff_h_0 = _S16;
        }
        if(_S19)
        {
            var _S64 : vec4<f32> = Input_pixel_0(_S22, _S26);
            var _S65 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S64;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S64;
            s_diff_h_0 = _S65;
        }
        if(_S23)
        {
            var _S66 : vec4<f32> = Input_pixel_0(_S24, _S26);
            var _S67 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S66;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S66;
            s_diff_h_0 = _S67;
        }
        if(_S25)
        {
            var _S68 : vec4<f32> = Input_pixel_0(_S27, _S26);
            var _S69 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S68;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S68;
            s_diff_h_0 = _S69;
        }
        if(_S28)
        {
            var _S70 : vec4<f32> = Input_pixel_0(_S29, _S26);
            var _S71 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S70;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S70;
            s_diff_h_0 = _S71;
        }
        if(_S30)
        {
            var _S72 : vec4<f32> = Input_pixel_0(_S32, _S26);
            var _S73 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S72;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S72;
            s_diff_h_0 = _S73;
        }
        var _S74 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(2)]);
        var s_diff_sum_2 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(2)]) * h_1 + s_diff_h_0 * _S74);
        sum_1 = sum_1 + _S74 * h_1;
        s_diff_sum_0 = s_diff_sum_2;
    }
    if(_S25)
    {
        if(_S17)
        {
            var _S75 : vec4<f32> = Input_pixel_0(_S20, _S31);
            var _S76 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S75;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S75;
            s_diff_h_0 = _S76;
        }
        else
        {
            h_1 = _S15;
            s_diff_h_0 = _S16;
        }
        if(_S19)
        {
            var _S77 : vec4<f32> = Input_pixel_0(_S22, _S31);
            var _S78 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S77;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S77;
            s_diff_h_0 = _S78;
        }
        if(_S23)
        {
            var _S79 : vec4<f32> = Input_pixel_0(_S24, _S31);
            var _S80 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S79;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S79;
            s_diff_h_0 = _S80;
        }
        if(_S25)
        {
            var _S81 : vec4<f32> = Input_pixel_0(_S27, _S31);
            var _S82 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S81;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S81;
            s_diff_h_0 = _S82;
        }
        if(_S28)
        {
            var _S83 : vec4<f32> = Input_pixel_0(_S29, _S31);
            var _S84 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S83;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S83;
            s_diff_h_0 = _S84;
        }
        if(_S30)
        {
            var _S85 : vec4<f32> = Input_pixel_0(_S32, _S31);
            var _S86 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S85;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S85;
            s_diff_h_0 = _S86;
        }
        var _S87 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(3)]);
        var s_diff_sum_3 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(3)]) * h_1 + s_diff_h_0 * _S87);
        sum_1 = sum_1 + _S87 * h_1;
        s_diff_sum_0 = s_diff_sum_3;
    }
    if(_S28)
    {
        if(_S17)
        {
            var _S88 : vec4<f32> = Input_pixel_0(_S20, _S33);
            var _S89 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S88;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S88;
            s_diff_h_0 = _S89;
        }
        else
        {
            h_1 = _S15;
            s_diff_h_0 = _S16;
        }
        if(_S19)
        {
            var _S90 : vec4<f32> = Input_pixel_0(_S22, _S33);
            var _S91 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S90;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S90;
            s_diff_h_0 = _S91;
        }
        if(_S23)
        {
            var _S92 : vec4<f32> = Input_pixel_0(_S24, _S33);
            var _S93 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S92;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S92;
            s_diff_h_0 = _S93;
        }
        if(_S25)
        {
            var _S94 : vec4<f32> = Input_pixel_0(_S27, _S33);
            var _S95 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S94;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S94;
            s_diff_h_0 = _S95;
        }
        if(_S28)
        {
            var _S96 : vec4<f32> = Input_pixel_0(_S29, _S33);
            var _S97 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S96;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S96;
            s_diff_h_0 = _S97;
        }
        if(_S30)
        {
            var _S98 : vec4<f32> = Input_pixel_0(_S32, _S33);
            var _S99 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S98;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S98;
            s_diff_h_0 = _S99;
        }
        var _S100 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(4)]);
        var s_diff_sum_4 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(4)]) * h_1 + s_diff_h_0 * _S100);
        sum_1 = sum_1 + _S100 * h_1;
        s_diff_sum_0 = s_diff_sum_4;
    }
    if(_S30)
    {
        if(_S17)
        {
            var _S101 : vec4<f32> = Input_pixel_0(_S20, _S34);
            var _S102 : vec4<f32> = vec4<f32>(dpp_0.differential_0.kx_1[i32(0)]) * _S101;
            h_1 = vec4<f32>(dpp_0.primal_0.kx_0[i32(0)]) * _S101;
            s_diff_h_0 = _S102;
        }
        else
        {
            h_1 = _S15;
            s_diff_h_0 = _S16;
        }
        if(_S19)
        {
            var _S103 : vec4<f32> = Input_pixel_0(_S22, _S34);
            var _S104 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(1)]) * _S103;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(1)]) * _S103;
            s_diff_h_0 = _S104;
        }
        if(_S23)
        {
            var _S105 : vec4<f32> = Input_pixel_0(_S24, _S34);
            var _S106 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(2)]) * _S105;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(2)]) * _S105;
            s_diff_h_0 = _S106;
        }
        if(_S25)
        {
            var _S107 : vec4<f32> = Input_pixel_0(_S27, _S34);
            var _S108 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(3)]) * _S107;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(3)]) * _S107;
            s_diff_h_0 = _S108;
        }
        if(_S28)
        {
            var _S109 : vec4<f32> = Input_pixel_0(_S29, _S34);
            var _S110 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(4)]) * _S109;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(4)]) * _S109;
            s_diff_h_0 = _S110;
        }
        if(_S30)
        {
            var _S111 : vec4<f32> = Input_pixel_0(_S32, _S34);
            var _S112 : vec4<f32> = s_diff_h_0 + vec4<f32>(dpp_0.differential_0.kx_1[i32(5)]) * _S111;
            h_1 = h_1 + vec4<f32>(dpp_0.primal_0.kx_0[i32(5)]) * _S111;
            s_diff_h_0 = _S112;
        }
        var _S113 : vec4<f32> = vec4<f32>(dpp_0.primal_0.ky_0[i32(5)]);
        var s_diff_sum_5 : vec4<f32> = s_diff_sum_0 + (vec4<f32>(dpp_0.differential_0.ky_1[i32(5)]) * h_1 + s_diff_h_0 * _S113);
        sum_1 = sum_1 + _S113 * h_1;
        s_diff_sum_0 = s_diff_sum_5;
    }
    var _S114 : vec4<f32> = vec4<f32>(dpp_0.primal_0.scale_1);
    var _S115 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( sum_1 * _S114, s_diff_sum_0 * _S114 + vec4<f32>(dpp_0.differential_0.scale_2) * sum_1 );
    return _S115;
}

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn _d_abs_0( dpx_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S116 : DiffPair_float_0 = DiffPair_float_0( abs(dpx_0.primal_0), select(select(-1.0f, 0.0f, (dpx_0.primal_0) == 0.0f), 1.0f, ((dpx_0.primal_0) > 0.0f)) * dpx_0.differential_0 );
    return _S116;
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

fn bilinear_0( v_0 : f32) -> f32
{
    return 1.0f - abs(v_0);
}

fn s_fwd_bilinear_0( dpv_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S117 : DiffPair_float_0 = DiffPair_float_0( dpv_0.primal_0, dpv_0.differential_0 );
    var _S118 : DiffPair_float_0 = _d_abs_0(_S117);
    var _S119 : DiffPair_float_0 = DiffPair_float_0( 1.0f - _S118.primal_0, 0.0f - _S118.differential_0 );
    return _S119;
}

fn bicubic_0( v_1 : f32) -> f32
{
    var a_0 : f32 = abs(v_1);
    var t2_0 : f32 = v_1 * v_1;
    var t5_0 : f32 = 5.0f * a_0;
    var r12_0 : f32 = (a_0 * (t5_0 - 8.0f - t2_0) + 4.0f) * 0.5f;
    var r01_0 : f32 = ((3.0f * t2_0 - t5_0) * a_0 + 2.0f) * 0.5f;
    var _S120 : f32;
    if((a_0 <= 1.0f))
    {
        _S120 = r01_0;
    }
    else
    {
        _S120 = r12_0;
    }
    return _S120;
}

fn s_fwd_bicubic_0( dpv_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S121 : DiffPair_float_0 = DiffPair_float_0( dpv_1.primal_0, dpv_1.differential_0 );
    var _S122 : DiffPair_float_0 = _d_abs_0(_S121);
    var t2_1 : f32 = dpv_1.primal_0 * dpv_1.primal_0;
    var _S123 : f32 = dpv_1.differential_0 * dpv_1.primal_0;
    var s_diff_t2_0 : f32 = _S123 + _S123;
    var t5_1 : f32 = 5.0f * _S122.primal_0;
    var _S124 : f32 = _S122.differential_0 * 5.0f;
    var _S125 : f32 = t5_1 - 8.0f - t2_1;
    var r12_1 : f32 = (_S122.primal_0 * _S125 + 4.0f) * 0.5f;
    var _S126 : f32 = (_S122.differential_0 * _S125 + (_S124 - s_diff_t2_0) * _S122.primal_0) * 0.5f;
    var _S127 : f32 = 3.0f * t2_1 - t5_1;
    var r01_1 : f32 = (_S127 * _S122.primal_0 + 2.0f) * 0.5f;
    var _S128 : f32 = ((s_diff_t2_0 * 3.0f - _S124) * _S122.primal_0 + _S122.differential_0 * _S127) * 0.5f;
    var _S129 : f32;
    var _S130 : f32;
    if(((_S122.primal_0) <= 1.0f))
    {
        _S129 = r01_1;
        _S130 = _S128;
    }
    else
    {
        _S129 = r12_1;
        _S130 = _S126;
    }
    var _S131 : DiffPair_float_0 = DiffPair_float_0( _S129, _S130 );
    return _S131;
}

fn sin_fast_0( x_1 : f32) -> f32
{
    var scaled_0 : f32 = 0.40528470277786255f * x_1 * (3.1415927410125732f - abs(x_1));
    return scaled_0 * (0.22499999403953552f * (abs(scaled_0) - 1.0f) + 1.0f);
}

fn s_fwd_sin_fast_0( dpx_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S132 : f32 = 0.40528470277786255f * dpx_1.primal_0;
    var _S133 : DiffPair_float_0 = DiffPair_float_0( dpx_1.primal_0, dpx_1.differential_0 );
    var _S134 : DiffPair_float_0 = _d_abs_0(_S133);
    var _S135 : f32 = 3.1415927410125732f - _S134.primal_0;
    var scaled_1 : f32 = _S132 * _S135;
    var s_diff_scaled_0 : f32 = dpx_1.differential_0 * 0.40528470277786255f * _S135 + (0.0f - _S134.differential_0) * _S132;
    var _S136 : DiffPair_float_0 = DiffPair_float_0( scaled_1, s_diff_scaled_0 );
    var _S137 : DiffPair_float_0 = _d_abs_0(_S136);
    var _S138 : f32 = 0.22499999403953552f * (_S137.primal_0 - 1.0f) + 1.0f;
    var _S139 : DiffPair_float_0 = DiffPair_float_0( scaled_1 * _S138, s_diff_scaled_0 * _S138 + _S137.differential_0 * 0.22499999403953552f * scaled_1 );
    return _S139;
}

fn lanczos_0( w_0 : f32,  v_2 : f32) -> f32
{
    var a_1 : i32 = i32(v_2);
    var r_0 : f32 = v_2 - f32(a_1);
    var sign_0 : f32;
    if(((a_1 & (i32(1)))) != i32(0))
    {
        sign_0 = -1.0f;
    }
    else
    {
        sign_0 = 1.0f;
    }
    return (w_0 * sign_0 * sin_fast_0(3.1415927410125732f * r_0) * sin_fast_0(3.1415927410125732f * v_2 / w_0) + 9.99999971718068537e-10f) / (9.8696050643920898f * v_2 * v_2 + 9.99999971718068537e-10f);
}

fn s_fwd_lanczos_0( w_1 : f32,  dpv_2 : DiffPair_float_0) -> DiffPair_float_0
{
    var a_2 : i32 = i32(dpv_2.primal_0);
    var r_1 : f32 = dpv_2.primal_0 - f32(a_2);
    var sign_1 : f32;
    if(((a_2 & (i32(1)))) != i32(0))
    {
        sign_1 = -1.0f;
    }
    else
    {
        sign_1 = 1.0f;
    }
    var _S140 : f32 = w_1 * sign_1;
    var _S141 : f32 = dpv_2.differential_0 * 3.1415927410125732f;
    var _S142 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * r_1, _S141 );
    var _S143 : DiffPair_float_0 = s_fwd_sin_fast_0(_S142);
    var _S144 : f32 = _S140 * _S143.primal_0;
    var _S145 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * dpv_2.primal_0 / w_1, _S141 / w_1 );
    var _S146 : DiffPair_float_0 = s_fwd_sin_fast_0(_S145);
    var num_0 : f32 = _S144 * _S146.primal_0 + 9.99999971718068537e-10f;
    var _S147 : f32 = 9.8696050643920898f * dpv_2.primal_0;
    var denom_0 : f32 = _S147 * dpv_2.primal_0 + 9.99999971718068537e-10f;
    var _S148 : DiffPair_float_0 = DiffPair_float_0( num_0 / denom_0, ((_S143.differential_0 * _S140 * _S146.primal_0 + _S146.differential_0 * _S144) * denom_0 - num_0 * (dpv_2.differential_0 * 9.8696050643920898f * dpv_2.primal_0 + dpv_2.differential_0 * _S147)) / (denom_0 * denom_0) );
    return _S148;
}

fn tap_0( itor_1 : i32,  v_3 : f32) -> f32
{
    switch(itor_1)
    {
    case i32(0):
        {
            return bilinear_0(v_3);
        }
    case i32(1):
        {
            return bicubic_0(v_3);
        }
    case i32(2):
        {
            return lanczos_0(2.0f, v_3);
        }
    default :
        {
            return lanczos_0(3.0f, v_3);
        }
    }
}

fn s_fwd_tap_0( itor_2 : i32,  dpv_3 : DiffPair_float_0) -> DiffPair_float_0
{
    switch(itor_2)
    {
    case i32(0):
        {
            var _S149 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S150 : DiffPair_float_0 = s_fwd_bilinear_0(_S149);
            var _S151 : DiffPair_float_0 = DiffPair_float_0( _S150.primal_0, _S150.differential_0 );
            return _S151;
        }
    case i32(1):
        {
            var _S152 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S153 : DiffPair_float_0 = s_fwd_bicubic_0(_S152);
            var _S154 : DiffPair_float_0 = DiffPair_float_0( _S153.primal_0, _S153.differential_0 );
            return _S154;
        }
    case i32(2):
        {
            var _S155 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S156 : DiffPair_float_0 = s_fwd_lanczos_0(2.0f, _S155);
            var _S157 : DiffPair_float_0 = DiffPair_float_0( _S156.primal_0, _S156.differential_0 );
            return _S157;
        }
    default :
        {
            var _S158 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S159 : DiffPair_float_0 = s_fwd_lanczos_0(3.0f, _S158);
            var _S160 : DiffPair_float_0 = DiffPair_float_0( _S159.primal_0, _S159.differential_0 );
            return _S160;
        }
    }
}

fn taps_0( itor_3 : i32,  t_0 : f32,  k_0 : ptr<function, array<f32, i32(6)>>,  first_0 : ptr<function, i32>) -> f32
{
    var w_2 : i32 = width_2(itor_3);
    var _S161 : i32 = i32(floor(t_0)) - w_2 + i32(1);
    (*first_0) = _S161;
    var _S162 : f32 = t_0 - f32(_S161);
    var _S163 : i32 = i32(2) * w_2;
    var _S164 : f32;
    if((i32(0) < _S163))
    {
        _S164 = tap_0(itor_3, _S162);
    }
    else
    {
        _S164 = 0.0f;
    }
    (*k_0)[i32(0)] = _S164;
    var _S165 : f32;
    if((i32(1) < _S163))
    {
        _S165 = tap_0(itor_3, _S162 - 1.0f);
    }
    else
    {
        _S165 = 0.0f;
    }
    (*k_0)[i32(1)] = _S165;
    var norm_0 : f32 = _S164 + _S165;
    if((i32(2) < _S163))
    {
        _S164 = tap_0(itor_3, _S162 - 2.0f);
    }
    else
    {
        _S164 = 0.0f;
    }
    (*k_0)[i32(2)] = _S164;
    var norm_1 : f32 = norm_0 + _S164;
    if((i32(3) < _S163))
    {
        _S164 = tap_0(itor_3, _S162 - 3.0f);
    }
    else
    {
        _S164 = 0.0f;
    }
    (*k_0)[i32(3)] = _S164;
    var norm_2 : f32 = norm_1 + _S164;
    if((i32(4) < _S163))
    {
        _S164 = tap_0(itor_3, _S162 - 4.0f);
    }
    else
    {
        _S164 = 0.0f;
    }
    (*k_0)[i32(4)] = _S164;
    var norm_3 : f32 = norm_2 + _S164;
    if((i32(5) < _S163))
    {
        _S164 = tap_0(itor_3, _S162 - 5.0f);
    }
    else
    {
        _S164 = 0.0f;
    }
    (*k_0)[i32(5)] = _S164;
    var norm_4 : f32 = norm_3 + _S164;
    var _S166 : bool;
    if(itor_3 == i32(0))
    {
        _S166 = true;
    }
    else
    {
        _S166 = itor_3 == i32(1);
    }
    if(_S166)
    {
        _S164 = 1.0f;
    }
    else
    {
        _S164 = norm_4;
    }
    return _S164;
}

struct DiffPair_arrayx3Cfloatx2C6x3E_0
{
     primal_0 : array<f32, i32(6)>,
     differential_0 : array<f32, i32(6)>,
};

fn s_fwd_taps_0( itor_4 : i32,  dpt_0 : DiffPair_float_0,  dpk_0 : ptr<function, DiffPair_arrayx3Cfloatx2C6x3E_0>,  first_1 : ptr<function, i32>) -> DiffPair_float_0
{
    var w_3 : i32 = width_2(itor_4);
    var _S167 : i32 = i32(floor(dpt_0.primal_0)) - w_3 + i32(1);
    var _S168 : f32 = dpt_0.primal_0 - f32(_S167);
    var _S169 : i32 = i32(2) * w_3;
    var _S170 : DiffPair_float_0 = DiffPair_float_0( _S168, dpt_0.differential_0 );
    var _S171 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S170);
    var _S172 : bool = (i32(1) < _S169);
    var _S173 : DiffPair_float_0 = DiffPair_float_0( _S168 - 1.0f, dpt_0.differential_0 );
    var _S174 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S173);
    var _S175 : bool = (i32(2) < _S169);
    var _S176 : DiffPair_float_0 = DiffPair_float_0( _S168 - 2.0f, dpt_0.differential_0 );
    var _S177 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S176);
    var _S178 : bool = (i32(3) < _S169);
    var _S179 : DiffPair_float_0 = DiffPair_float_0( _S168 - 3.0f, dpt_0.differential_0 );
    var _S180 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S179);
    var _S181 : bool = (i32(4) < _S169);
    var _S182 : DiffPair_float_0 = DiffPair_float_0( _S168 - 4.0f, dpt_0.differential_0 );
    var _S183 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S182);
    var _S184 : bool = (i32(5) < _S169);
    var _S185 : DiffPair_float_0 = DiffPair_float_0( _S168 - 5.0f, dpt_0.differential_0 );
    var _S186 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S185);
    var _S187 : bool = itor_4 == i32(0);
    var _S188 : bool = itor_4 == i32(1);
    var _S189 : f32;
    var _S190 : f32;
    if((i32(0) < _S169))
    {
        _S189 = _S171.primal_0;
        _S190 = _S171.differential_0;
    }
    else
    {
        _S189 = 0.0f;
        _S190 = 0.0f;
    }
    var _S191 : f32;
    var _S192 : f32;
    if(_S172)
    {
        _S191 = _S174.primal_0;
        _S192 = _S174.differential_0;
    }
    else
    {
        _S191 = 0.0f;
        _S192 = 0.0f;
    }
    var norm_5 : f32 = _S189 + _S191;
    var s_diff_norm_0 : f32 = _S190 + _S192;
    var _S193 : f32;
    var _S194 : f32;
    if(_S175)
    {
        _S193 = _S177.primal_0;
        _S194 = _S177.differential_0;
    }
    else
    {
        _S193 = 0.0f;
        _S194 = 0.0f;
    }
    var norm_6 : f32 = norm_5 + _S193;
    var s_diff_norm_1 : f32 = s_diff_norm_0 + _S194;
    var _S195 : f32;
    var _S196 : f32;
    if(_S178)
    {
        _S195 = _S180.primal_0;
        _S196 = _S180.differential_0;
    }
    else
    {
        _S195 = 0.0f;
        _S196 = 0.0f;
    }
    var norm_7 : f32 = norm_6 + _S195;
    var s_diff_norm_2 : f32 = s_diff_norm_1 + _S196;
    var _S197 : f32;
    var _S198 : f32;
    if(_S181)
    {
        _S197 = _S183.primal_0;
        _S198 = _S183.differential_0;
    }
    else
    {
        _S197 = 0.0f;
        _S198 = 0.0f;
    }
    var norm_8 : f32 = norm_7 + _S197;
    var s_diff_norm_3 : f32 = s_diff_norm_2 + _S198;
    var _S199 : f32;
    var _S200 : f32;
    if(_S184)
    {
        _S199 = _S186.primal_0;
        _S200 = _S186.differential_0;
    }
    else
    {
        _S199 = 0.0f;
        _S200 = 0.0f;
    }
    var _S201 : array<f32, i32(6)> = array<f32, i32(6)>( _S189, _S191, _S193, _S195, _S197, _S199 );
    var _S202 : array<f32, i32(6)> = array<f32, i32(6)>( _S190, _S192, _S194, _S196, _S198, _S200 );
    var norm_9 : f32 = norm_8 + _S199;
    var s_diff_norm_4 : f32 = s_diff_norm_3 + _S200;
    var _S203 : bool;
    if(_S187)
    {
        _S203 = true;
    }
    else
    {
        _S203 = _S188;
    }
    if(_S203)
    {
        _S189 = 1.0f;
        _S190 = 0.0f;
    }
    else
    {
        _S189 = norm_9;
        _S190 = s_diff_norm_4;
    }
    (*first_1) = _S167;
    var _S204 : DiffPair_float_0 = DiffPair_float_0( _S189, _S190 );
    (*dpk_0).primal_0 = _S201;
    (*dpk_0).differential_0 = _S202;
    return _S204;
}

fn pixel4c_0( itor_5 : i32,  at_0 : vec2<f32>,  size_0 : vec2<u32>) -> Pixel4c_0
{
    var _S205 : f32 = at_0.x;
    var p_1 : Pixel4c_0;
    var _S206 : array<f32, i32(6)> = p_1.kx_0;
    var first_x_0 : i32;
    var normh_0 : f32 = taps_0(itor_5, _S205, &(_S206), &(first_x_0));
    p_1.kx_0 = _S206;
    var _S207 : f32 = at_0.y;
    var _S208 : array<f32, i32(6)> = p_1.ky_0;
    var first_y_0 : i32;
    var normv_0 : f32 = taps_0(itor_5, _S207, &(_S208), &(first_y_0));
    p_1.ky_0 = _S208;
    p_1.scale_1 = 1.0f / (normh_0 * normv_0);
    var w_4 : i32 = width_2(itor_5);
    p_1.x0_0 = first_x_0;
    p_1.y0_0 = first_y_0;
    var ix_0 : i32 = first_x_0 + w_4 - i32(1);
    var iy_0 : i32 = first_y_0 + w_4 - i32(1);
    var _S209 : i32 = i32(size_0.x);
    p_1.last_x_0 = _S209 - i32(1);
    var _S210 : i32 = i32(size_0.y);
    p_1.last_y_0 = _S210 - i32(1);
    p_1.count_0 = i32(2) * w_4;
    var _S211 : bool;
    if((ix_0 < i32(-1)))
    {
        _S211 = true;
    }
    else
    {
        _S211 = (iy_0 < i32(-1));
    }
    if(_S211)
    {
        _S211 = true;
    }
    else
    {
        _S211 = (ix_0 >= _S209);
    }
    if(_S211)
    {
        _S211 = true;
    }
    else
    {
        _S211 = (iy_0 >= _S210);
    }
    p_1.outside_0 = _S211;
    return p_1;
}

struct DiffPair_vectorx3Cfloatx2C2x3E_0
{
     primal_0 : vec2<f32>,
     differential_0 : vec2<f32>,
};

fn s_fwd_pixel4c_0( itor_6 : i32,  dpat_0 : DiffPair_vectorx3Cfloatx2C2x3E_0,  size_1 : vec2<u32>) -> DiffPair_Pixel4c_0
{
    var _S212 : f32 = dpat_0.primal_0.x;
    var _S213 : f32 = dpat_0.differential_0.x;
    var _S214 : i32 = i32(0);
    var _S215 : DiffPair_float_0 = DiffPair_float_0( _S212, _S213 );
    var _S216 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S217 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S215, &(_S216), &(_S214));
    var _S218 : array<f32, i32(6)> = _S216.primal_0;
    var _S219 : array<f32, i32(6)> = _S216.differential_0;
    var _S220 : i32 = _S214;
    var _S221 : f32 = dpat_0.primal_0.y;
    var _S222 : f32 = dpat_0.differential_0.y;
    var _S223 : i32 = i32(0);
    var _S224 : DiffPair_float_0 = DiffPair_float_0( _S221, _S222 );
    var _S225 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S226 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S224, &(_S225), &(_S223));
    var _S227 : array<f32, i32(6)> = _S225.primal_0;
    var _S228 : array<f32, i32(6)> = _S225.differential_0;
    var _S229 : i32 = _S223;
    var _S230 : f32 = _S217.primal_0 * _S226.primal_0;
    var _S231 : f32 = 1.0f / _S230;
    var _S232 : f32 = (0.0f - (_S217.differential_0 * _S226.primal_0 + _S226.differential_0 * _S217.primal_0)) / (_S230 * _S230);
    var w_5 : i32 = width_2(itor_6);
    var ix_1 : i32 = _S214 + w_5 - i32(1);
    var iy_1 : i32 = _S223 + w_5 - i32(1);
    var _S233 : i32 = i32(size_1.x);
    var _S234 : i32 = _S233 - i32(1);
    var _S235 : i32 = i32(size_1.y);
    var _S236 : i32 = _S235 - i32(1);
    var _S237 : i32 = i32(2) * w_5;
    var _S238 : bool;
    if((ix_1 < i32(-1)))
    {
        _S238 = true;
    }
    else
    {
        _S238 = (iy_1 < i32(-1));
    }
    if(_S238)
    {
        _S238 = true;
    }
    else
    {
        _S238 = (ix_1 >= _S233);
    }
    if(_S238)
    {
        _S238 = true;
    }
    else
    {
        _S238 = (iy_1 >= _S235);
    }
    var _S239 : Pixel4c_0 = Pixel4c_0( _S218, _S227, _S231, _S220, _S229, _S234, _S236, _S237, _S238 );
    var _S240 : Pixel4c_Differential_0 = Pixel4c_Differential_0( _S219, _S228, _S232 );
    var _S241 : DiffPair_Pixel4c_0 = DiffPair_Pixel4c_0( _S239, _S240 );
    return _S241;
}

fn sample_0( at_1 : vec2<f32>) -> vec4<f32>
{
    return interpolate_0(pixel4c_0(i32(params_0.test_0.interpolator_0), at_1, vec2<u32>(params_0.test_0.width_1, params_0.test_0.height_1)));
}

fn s_fwd_sample_0( dpat_1 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S242 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( dpat_1.primal_0, dpat_1.differential_0 );
    var _S243 : DiffPair_Pixel4c_0 = s_fwd_pixel4c_0(i32(params_0.test_0.interpolator_0), _S242, vec2<u32>(params_0.test_0.width_1, params_0.test_0.height_1));
    var _S244 : DiffPair_Pixel4c_0 = DiffPair_Pixel4c_0( _S243.primal_0, _S243.differential_0 );
    var _S245 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_interpolate_0(_S244);
    var _S246 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S245.primal_0, _S245.differential_0 );
    return _S246;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S247 : u32 = id_0.x;
    var _S248 : bool;
    if((_S247 >= (params_0.pass_0.width_0)))
    {
        _S248 = true;
    }
    else
    {
        _S248 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S248)
    {
        return;
    }
    var i_2 : u32 = id_0.y * params_0.pass_0.width_0 + _S247;
    output_0[i_2] = sample_0(positions_0[i_2]);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn slope(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S249 : u32 = id_1.x;
    var _S250 : bool;
    if((_S249 >= (params_0.pass_0.width_0)))
    {
        _S250 = true;
    }
    else
    {
        _S250 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S250)
    {
        return;
    }
    var i_3 : u32 = id_1.y * params_0.pass_0.width_0 + _S249;
    var _S251 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( positions_0[i_3], params_0.test_0.direction_0 );
    output_0[i_3] = s_fwd_sample_0(_S251).differential_0;
    return;
}

