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

// Generated from slang/trig_test.slang by tools/build-kernels.sh. Do not edit.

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

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

struct Reduced_0
{
     r_0 : f32,
     quadrant_0 : f32,
};

fn reduce_0( x_0 : f32) -> Reduced_0
{
    var k_0 : f32 = round(x_0 * 0.63661974668502808f);
    var _S1 : f32 = - k_0;
    var r_1 : f32 = fma(_S1, -4.37113882867379289e-08f, fma(_S1, 1.5707963705062866f, x_0));
    var r_2 : f32;
    if(r_1 == 0.0f)
    {
        r_2 = _S1 * -4.37113882867379289e-08f;
    }
    else
    {
        r_2 = r_1;
    }
    var o_0 : Reduced_0;
    o_0.r_0 = clamp(r_2, -1.0f, 1.0f);
    o_0.quadrant_0 = k_0 - 4.0f * floor(k_0 * 0.25f);
    return o_0;
}

fn sin_kernel_0( r_3 : f32) -> f32
{
    var z_0 : f32 = r_3 * r_3;
    return r_3 + r_3 * z_0 * (-0.1666666716337204f + z_0 * (0.0083333291113376617f + z_0 * (-0.00019839187734760344f + z_0 * 2.71691669695428573e-06f)));
}

fn cos_kernel_0( r_4 : f32) -> f32
{
    var z_1 : f32 = r_4 * r_4;
    var h_0 : f32 = 0.5f * z_1;
    var w_0 : f32 = 1.0f - h_0;
    return w_0 + (1.0f - w_0 - h_0 + z_1 * z_1 * (0.041666667908430099f + z_1 * (-0.0013888883404433727f + z_1 * (2.4799363018246368e-05f + z_1 * -2.71972936616293737e-07f))));
}

fn trig_sincos_0( x_1 : f32) -> vec2<f32>
{
    var o_1 : Reduced_0 = reduce_0(x_1);
    var s_0 : f32 = sin_kernel_0(o_1.r_0);
    var c_0 : f32 = cos_kernel_0(o_1.r_0);
    var _S2 : bool = (o_1.quadrant_0) == 0.0f;
    var sine_0 : f32;
    if(_S2)
    {
        sine_0 = s_0;
    }
    else
    {
        if((o_1.quadrant_0) == 1.0f)
        {
            sine_0 = c_0;
        }
        else
        {
            if((o_1.quadrant_0) == 2.0f)
            {
                sine_0 = - s_0;
            }
            else
            {
                sine_0 = - c_0;
            }
        }
    }
    var cosine_0 : f32;
    if(_S2)
    {
        cosine_0 = c_0;
    }
    else
    {
        if((o_1.quadrant_0) == 1.0f)
        {
            cosine_0 = - s_0;
        }
        else
        {
            if((o_1.quadrant_0) == 2.0f)
            {
                cosine_0 = - c_0;
            }
            else
            {
                cosine_0 = s_0;
            }
        }
    }
    return vec2<f32>(sine_0, cosine_0);
}

fn trig_sin_0( x_2 : f32) -> f32
{
    return trig_sincos_0(x_2).x;
}

fn trig_cos_0( x_3 : f32) -> f32
{
    return trig_sincos_0(x_3).y;
}

fn trig_tan_0( x_4 : f32) -> f32
{
    var o_2 : Reduced_0 = reduce_0(x_4);
    var s_1 : f32 = sin_kernel_0(o_2.r_0);
    var c_1 : f32 = cos_kernel_0(o_2.r_0);
    var odd_0 : bool;
    if((o_2.quadrant_0) == 1.0f)
    {
        odd_0 = true;
    }
    else
    {
        odd_0 = (o_2.quadrant_0) == 3.0f;
    }
    var _S3 : f32;
    if(odd_0)
    {
        _S3 = - c_1 / s_1;
    }
    else
    {
        _S3 = s_1 / c_1;
    }
    return _S3;
}

struct Unit_0
{
     v_0 : f32,
     quarter_0 : bool,
};

fn atan_unit_0( t_0 : f32) -> Unit_0
{
    var o_3 : Unit_0;
    var _S4 : bool = (t_0 > 0.41421356797218323f);
    o_3.quarter_0 = _S4;
    var u_0 : f32;
    if(_S4)
    {
        u_0 = (t_0 - 1.0f) / (t_0 + 1.0f);
    }
    else
    {
        u_0 = t_0;
    }
    var z_2 : f32 = u_0 * u_0;
    o_3.v_0 = u_0 + u_0 * z_2 * (-0.33333316445350647f + z_2 * (0.19998478889465332f + z_2 * (-0.14243628084659576f + z_2 * (0.10594276338815689f + z_2 * -0.060788571834564209f))));
    return o_3;
}

fn eighths_0( n_0 : i32,  sign_0 : f32,  v_1 : f32) -> f32
{
    var _S5 : bool = n_0 == i32(0);
    var hi_0 : f32;
    if(_S5)
    {
        hi_0 = 0.0f;
    }
    else
    {
        if(n_0 == i32(1))
        {
            hi_0 = 0.78539818525314331f;
        }
        else
        {
            if(n_0 == i32(2))
            {
                hi_0 = 1.5707963705062866f;
            }
            else
            {
                if(n_0 == i32(3))
                {
                    hi_0 = 2.3561944961547852f;
                }
                else
                {
                    hi_0 = 3.1415927410125732f;
                }
            }
        }
    }
    var lo_0 : f32;
    if(_S5)
    {
        lo_0 = 0.0f;
    }
    else
    {
        if(n_0 == i32(1))
        {
            lo_0 = -2.18556941433689644e-08f;
        }
        else
        {
            if(n_0 == i32(2))
            {
                lo_0 = -4.37113882867379289e-08f;
            }
            else
            {
                if(n_0 == i32(3))
                {
                    lo_0 = -5.9624403192515274e-09f;
                }
                else
                {
                    lo_0 = -8.74227765734758577e-08f;
                }
            }
        }
    }
    return hi_0 + sign_0 * v_1 + lo_0;
}

fn with_sign_of_0( v_2 : f32,  s_2 : f32) -> f32
{
    return (bitcast<f32>((((((bitcast<u32>((v_2))) & (u32(2147483647)))) | ((((bitcast<u32>((s_2))) & (u32(2147483648)))))))));
}

fn trig_atan_0( x_5 : f32) -> f32
{
    var a_0 : f32 = abs(x_5);
    var high_0 : bool = (a_0 > 1.0f);
    var _S6 : f32;
    if(high_0)
    {
        _S6 = 1.0f / a_0;
    }
    else
    {
        _S6 = a_0;
    }
    var o_4 : Unit_0 = atan_unit_0(_S6);
    var q_0 : i32;
    if(o_4.quarter_0)
    {
        q_0 = i32(1);
    }
    else
    {
        q_0 = i32(0);
    }
    if(high_0)
    {
        q_0 = i32(2) - q_0;
    }
    if(high_0)
    {
        _S6 = -1.0f;
    }
    else
    {
        _S6 = 1.0f;
    }
    return with_sign_of_0(eighths_0(q_0, _S6, o_4.v_0), x_5);
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S7 : u32 = id_0.x;
    var _S8 : bool;
    if((_S7 >= (params_0.pass_0.width_0)))
    {
        _S8 = true;
    }
    else
    {
        _S8 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S8)
    {
        return;
    }
    var i_0 : u32 = id_0.y * params_0.pass_0.width_0 + _S7;
    var x_6 : f32 = input_0[i_0].x;
    output_0[i_0] = vec4<f32>(trig_sin_0(x_6), trig_cos_0(x_6), trig_tan_0(x_6), trig_atan_0(x_6));
    return;
}

fn trig_asin_0( x_7 : f32) -> f32
{
    var _S9 : f32 = min(abs(x_7), 1.0f);
    var high_1 : bool = (_S9 > 0.5f);
    var z_3 : f32;
    if(high_1)
    {
        z_3 = 0.5f * (1.0f - _S9);
    }
    else
    {
        z_3 = _S9 * _S9;
    }
    var s_3 : f32;
    if(high_1)
    {
        s_3 = sqrt(z_3);
    }
    else
    {
        s_3 = _S9;
    }
    var p_0 : f32 = s_3 + s_3 * z_3 * (0.16666659712791443f + z_3 * (0.075005106627941132f + z_3 * (0.044515721499919891f + z_3 * (0.031817615032196045f + z_3 * (0.014402598142623901f + z_3 * 0.037565212696790695f)))));
    var r_5 : f32;
    if(high_1)
    {
        r_5 = 1.5707963705062866f - 2.0f * p_0 + -4.37113882867379289e-08f;
    }
    else
    {
        r_5 = p_0;
    }
    return with_sign_of_0(r_5, x_7);
}

fn trig_atan2_0( y_0 : f32,  x_8 : f32) -> f32
{
    var ax_0 : f32 = abs(x_8);
    var ay_0 : f32 = abs(y_0);
    var _S10 : f32 = max(ax_0, ay_0);
    var t_1 : f32;
    if((_S10 > 0.0f))
    {
        t_1 = min(ax_0, ay_0) / _S10;
    }
    else
    {
        t_1 = 0.0f;
    }
    var o_5 : Unit_0 = atan_unit_0(t_1);
    var swap_0 : bool = (ay_0 > ax_0);
    var left_0 : bool = (x_8 < 0.0f);
    var q_1 : i32;
    if(o_5.quarter_0)
    {
        q_1 = i32(1);
    }
    else
    {
        q_1 = i32(0);
    }
    var n_1 : i32;
    if(swap_0)
    {
        if(left_0)
        {
            q_1 = i32(2) + q_1;
        }
        else
        {
            q_1 = i32(2) - q_1;
        }
        n_1 = q_1;
    }
    else
    {
        if(left_0)
        {
            q_1 = i32(4) - q_1;
        }
        n_1 = q_1;
    }
    var sign_1 : f32;
    if(swap_0 != left_0)
    {
        sign_1 = -1.0f;
    }
    else
    {
        sign_1 = 1.0f;
    }
    return with_sign_of_0(eighths_0(n_1, sign_1, o_5.v_0), y_0);
}

@compute
@workgroup_size(16, 16, 1)
fn inverse(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S11 : u32 = id_1.x;
    var _S12 : bool;
    if((_S11 >= (params_0.pass_0.width_0)))
    {
        _S12 = true;
    }
    else
    {
        _S12 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S12)
    {
        return;
    }
    var i_1 : u32 = id_1.y * params_0.pass_0.width_0 + _S11;
    var p_1 : vec2<f32> = input_0[i_1].xy;
    var _S13 : f32 = p_1.x;
    output_0[i_1] = vec4<f32>(trig_asin_0(_S13), trig_atan2_0(p_1.y, _S13), trig_sincos_0(_S13));
    return;
}

