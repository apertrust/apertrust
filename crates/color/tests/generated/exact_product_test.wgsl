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

// Generated from slang/exact_product_test.slang by tools/build-kernels.sh. Do not edit.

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

fn upper_half_0( a_0 : f32) -> f32
{
    return (bitcast<f32>(((((bitcast<u32>((a_0))) + u32(2048)) & (u32(4294963200))))));
}

fn halves_0( a_1 : f32) -> vec2<f32>
{
    var high_0 : f32 = upper_half_0(a_1);
    return vec2<f32>(high_0, a_1 - high_0);
}

fn product_less_0( a_2 : f32,  b_0 : f32,  c_0 : f32) -> f32
{
    var x_0 : vec2<f32> = halves_0(a_2);
    var y_0 : vec2<f32> = halves_0(b_0);
    var _S1 : f32 = x_0.x;
    var _S2 : f32 = y_0.x;
    var _S3 : f32 = y_0.y;
    var _S4 : f32 = x_0.y;
    return _S1 * _S2 - c_0 + _S1 * _S3 + _S4 * _S2 + _S4 * _S3;
}

fn product_error_0( a_3 : f32,  b_1 : f32,  p_0 : f32) -> f32
{
    return product_less_0(a_3, b_1, p_0);
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S5 : u32 = id_0.x;
    var _S6 : bool;
    if((_S5 >= (params_0.pass_0.width_0)))
    {
        _S6 = true;
    }
    else
    {
        _S6 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S6)
    {
        return;
    }
    var i_0 : u32 = id_0.y * params_0.pass_0.width_0 + _S5;
    var a_4 : f32 = input_0[i_0].x;
    var b_2 : f32 = input_0[i_0].y;
    output_0[i_0] = vec4<f32>(product_error_0(a_4, b_2, a_4 * b_2), 0.0f, 0.0f, 0.0f);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn less(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S7 : u32 = id_1.x;
    var _S8 : bool;
    if((_S7 >= (params_0.pass_0.width_0)))
    {
        _S8 = true;
    }
    else
    {
        _S8 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S8)
    {
        return;
    }
    var i_1 : u32 = id_1.y * params_0.pass_0.width_0 + _S7;
    var v_0 : vec4<f32> = input_0[i_1];
    var _S9 : f32 = v_0.y;
    var _S10 : f32 = v_0.z;
    output_0[i_1] = vec4<f32>(product_less_0(v_0.x, _S9, _S10), product_less_0(v_0.w, _S9, _S10), 0.0f, 0.0f);
    return;
}

fn square_residual_0( a_5 : f32,  b_3 : f32,  h_0 : f32) -> f32
{
    var x_1 : vec2<f32> = halves_0(a_5);
    var y_1 : vec2<f32> = halves_0(b_3);
    var z_0 : vec2<f32> = halves_0(h_0);
    var _S11 : f32 = x_1.x;
    var _S12 : f32 = z_0.x;
    var _S13 : f32 = y_1.x;
    var _S14 : f32 = x_1.y;
    var _S15 : f32 = z_0.y;
    var _S16 : f32 = y_1.y;
    return _S11 * _S11 - _S12 * _S12 + _S13 * _S13 + (_S11 * (_S14 + _S14) - _S12 * (_S15 + _S15)) + _S13 * (_S16 + _S16) + (_S14 * _S14 - _S15 * _S15 + _S16 * _S16);
}

@compute
@workgroup_size(16, 16, 1)
fn square(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S17 : u32 = id_2.x;
    var _S18 : bool;
    if((_S17 >= (params_0.pass_0.width_0)))
    {
        _S18 = true;
    }
    else
    {
        _S18 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S18)
    {
        return;
    }
    var i_2 : u32 = id_2.y * params_0.pass_0.width_0 + _S17;
    var _S19 : f32 = max(abs(input_0[i_2].x), abs(input_0[i_2].y));
    var _S20 : f32 = min(abs(input_0[i_2].x), abs(input_0[i_2].y));
    var h_1 : f32 = sqrt(_S19 * _S19 + _S20 * _S20);
    var residual_0 : f32 = square_residual_0(_S19, _S20, h_1);
    var _S21 : f32;
    if(_S19 == 0.0f)
    {
        _S21 = 0.0f;
    }
    else
    {
        _S21 = fma(residual_0, 0.5f / h_1, h_1);
    }
    output_0[i_2] = vec4<f32>(residual_0, h_1, _S21, 0.0f);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn above(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S22 : u32 = id_3.x;
    var is_above_0 : bool;
    if((_S22 >= (params_0.pass_0.width_0)))
    {
        is_above_0 = true;
    }
    else
    {
        is_above_0 = ((id_3.y) >= (params_0.pass_0.height_0));
    }
    if(is_above_0)
    {
        return;
    }
    var i_3 : u32 = id_3.y * params_0.pass_0.width_0 + _S22;
    var v_1 : vec4<f32> = input_0[i_3];
    var _S23 : f32 = v_1.x;
    var _S24 : f32 = v_1.y;
    var q_0 : f32 = _S23 * _S24;
    var e_0 : f32 = product_error_0(_S23, _S24, q_0);
    var _S25 : f32 = v_1.z;
    if((q_0 > _S25))
    {
        is_above_0 = true;
    }
    else
    {
        if(q_0 == _S25)
        {
            is_above_0 = (e_0 > 0.0f);
        }
        else
        {
            is_above_0 = false;
        }
    }
    var _S26 : f32;
    if(is_above_0)
    {
        _S26 = 1.0f;
    }
    else
    {
        _S26 = 0.0f;
    }
    output_0[i_3] = vec4<f32>(_S26, e_0, 0.0f, 0.0f);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn lens(@builtin(global_invocation_id) id_4 : vec3<u32>)
{
    var _S27 : u32 = id_4.x;
    var is_above_1 : bool;
    if((_S27 >= (params_0.pass_0.width_0)))
    {
        is_above_1 = true;
    }
    else
    {
        is_above_1 = ((id_4.y) >= (params_0.pass_0.height_0));
    }
    if(is_above_1)
    {
        return;
    }
    var i_4 : u32 = id_4.y * params_0.pass_0.width_0 + _S27;
    if(((i_4 & (u32(1)))) != u32(0))
    {
        return;
    }
    var u_0 : vec4<f32> = input_0[i_4];
    var _S28 : u32 = i_4 + u32(1);
    var v_2 : vec4<f32> = input_0[_S28];
    var less_0 : f32 = product_less_0(u_0.x, u_0.y, u_0.z);
    var _S29 : f32 = u_0.w;
    var _S30 : f32 = v_2.x;
    var q_1 : f32 = _S29 * _S30;
    var e_1 : f32 = product_error_0(_S29, _S30, q_1);
    var _S31 : f32 = v_2.w;
    if((q_1 > _S31))
    {
        is_above_1 = true;
    }
    else
    {
        if(q_1 == _S31)
        {
            is_above_1 = (e_1 > 0.0f);
        }
        else
        {
            is_above_1 = false;
        }
    }
    var rd_0 : f32 = v_2.y;
    var p_1 : f32 = rd_0 * rd_0;
    var _S32 : f32;
    if(is_above_1)
    {
        _S32 = 1.0f;
    }
    else
    {
        _S32 = 0.0f;
    }
    output_0[i_4] = vec4<f32>(less_0, _S32, e_1, 0.0f);
    var _S33 : f32 = v_2.z;
    output_0[_S28] = vec4<f32>(product_error_0(rd_0, rd_0, p_1), product_error_0(p_1, rd_0, p_1 * rd_0), product_error_0(_S33, rd_0, _S33 * rd_0), 0.0f);
    return;
}

