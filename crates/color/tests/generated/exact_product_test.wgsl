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
    @align(16) zero_0 : vec4<u32>,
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

fn guarded_0( p_0 : f32,  zero_1 : u32) -> f32
{
    return (bitcast<f32>((((bitcast<u32>((p_0))) | (zero_1)))));
}

fn product_less_0( a_2 : f32,  b_0 : f32,  c_0 : f32,  zero_2 : u32) -> f32
{
    var x_0 : vec2<f32> = halves_0(a_2);
    var y_0 : vec2<f32> = halves_0(b_0);
    var _S1 : f32 = x_0.x;
    var _S2 : f32 = y_0.x;
    var _S3 : f32 = y_0.y;
    var _S4 : f32 = x_0.y;
    return guarded_0(guarded_0(guarded_0(guarded_0(_S1 * _S2, zero_2) - guarded_0(c_0, zero_2), zero_2) + guarded_0(_S1 * _S3, zero_2), zero_2) + guarded_0(_S4 * _S2, zero_2), zero_2) + guarded_0(_S4 * _S3, zero_2);
}

fn product_error_0( a_3 : f32,  b_1 : f32,  p_1 : f32,  zero_3 : u32) -> f32
{
    return product_less_0(a_3, b_1, p_1, zero_3);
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
    output_0[i_0] = vec4<f32>(product_error_0(a_4, b_2, a_4 * b_2, params_0.zero_0.x), 0.0f, 0.0f, 0.0f);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn both(@builtin(global_invocation_id) id_1 : vec3<u32>)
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
    var zero_4 : u32 = params_0.zero_0.x;
    var _S9 : f32 = v_0.x;
    var _S10 : f32 = v_0.y;
    output_0[i_1] = vec4<f32>(product_error_0(_S9, _S10, _S9 * _S10, zero_4), product_less_0(_S9, _S10, v_0.z, zero_4), 0.0f, 0.0f);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn less(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S11 : u32 = id_2.x;
    var _S12 : bool;
    if((_S11 >= (params_0.pass_0.width_0)))
    {
        _S12 = true;
    }
    else
    {
        _S12 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S12)
    {
        return;
    }
    var i_2 : u32 = id_2.y * params_0.pass_0.width_0 + _S11;
    var v_1 : vec4<f32> = input_0[i_2];
    var zero_5 : u32 = params_0.zero_0.x;
    var _S13 : f32 = v_1.y;
    var _S14 : f32 = v_1.z;
    output_0[i_2] = vec4<f32>(product_less_0(v_1.x, _S13, _S14, zero_5), product_less_0(v_1.w, _S13, _S14, zero_5), 0.0f, 0.0f);
    return;
}

fn square_residual_0( a_5 : f32,  b_3 : f32,  h_0 : f32,  zero_6 : u32) -> f32
{
    var x_1 : vec2<f32> = halves_0(a_5);
    var y_1 : vec2<f32> = halves_0(b_3);
    var z_0 : vec2<f32> = halves_0(h_0);
    var _S15 : f32 = x_1.x;
    var _S16 : f32 = z_0.x;
    var _S17 : f32 = y_1.x;
    var _S18 : f32 = x_1.y;
    var _S19 : f32 = z_0.y;
    var _S20 : f32 = y_1.y;
    return guarded_0(guarded_0(guarded_0(guarded_0(guarded_0(_S15 * _S15, zero_6) - guarded_0(_S16 * _S16, zero_6), zero_6) + guarded_0(_S17 * _S17, zero_6), zero_6) + guarded_0(guarded_0(_S15 * (_S18 + _S18), zero_6) - guarded_0(_S16 * (_S19 + _S19), zero_6), zero_6), zero_6) + guarded_0(_S17 * (_S20 + _S20), zero_6), zero_6) + guarded_0(guarded_0(guarded_0(_S18 * _S18, zero_6) - guarded_0(_S19 * _S19, zero_6), zero_6) + guarded_0(_S20 * _S20, zero_6), zero_6);
}

@compute
@workgroup_size(16, 16, 1)
fn square(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S21 : u32 = id_3.x;
    var _S22 : bool;
    if((_S21 >= (params_0.pass_0.width_0)))
    {
        _S22 = true;
    }
    else
    {
        _S22 = ((id_3.y) >= (params_0.pass_0.height_0));
    }
    if(_S22)
    {
        return;
    }
    var i_3 : u32 = id_3.y * params_0.pass_0.width_0 + _S21;
    var _S23 : f32 = max(abs(input_0[i_3].x), abs(input_0[i_3].y));
    var _S24 : f32 = min(abs(input_0[i_3].x), abs(input_0[i_3].y));
    var h_1 : f32 = sqrt(_S23 * _S23 + _S24 * _S24);
    var residual_0 : f32 = square_residual_0(_S23, _S24, h_1, params_0.zero_0.x);
    var _S25 : f32;
    if(_S23 == 0.0f)
    {
        _S25 = 0.0f;
    }
    else
    {
        _S25 = fma(residual_0, 0.5f / h_1, h_1);
    }
    output_0[i_3] = vec4<f32>(residual_0, h_1, _S25, 0.0f);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn above(@builtin(global_invocation_id) id_4 : vec3<u32>)
{
    var _S26 : u32 = id_4.x;
    var is_above_0 : bool;
    if((_S26 >= (params_0.pass_0.width_0)))
    {
        is_above_0 = true;
    }
    else
    {
        is_above_0 = ((id_4.y) >= (params_0.pass_0.height_0));
    }
    if(is_above_0)
    {
        return;
    }
    var i_4 : u32 = id_4.y * params_0.pass_0.width_0 + _S26;
    var v_2 : vec4<f32> = input_0[i_4];
    var _S27 : f32 = v_2.x;
    var _S28 : f32 = v_2.y;
    var q_0 : f32 = _S27 * _S28;
    var e_0 : f32 = product_error_0(_S27, _S28, q_0, params_0.zero_0.x);
    var _S29 : f32 = v_2.z;
    if((q_0 > _S29))
    {
        is_above_0 = true;
    }
    else
    {
        if(q_0 == _S29)
        {
            is_above_0 = (e_0 > 0.0f);
        }
        else
        {
            is_above_0 = false;
        }
    }
    var _S30 : f32;
    if(is_above_0)
    {
        _S30 = 1.0f;
    }
    else
    {
        _S30 = 0.0f;
    }
    output_0[i_4] = vec4<f32>(_S30, e_0, 0.0f, 0.0f);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn lens(@builtin(global_invocation_id) id_5 : vec3<u32>)
{
    var _S31 : u32 = id_5.x;
    var is_above_1 : bool;
    if((_S31 >= (params_0.pass_0.width_0)))
    {
        is_above_1 = true;
    }
    else
    {
        is_above_1 = ((id_5.y) >= (params_0.pass_0.height_0));
    }
    if(is_above_1)
    {
        return;
    }
    var i_5 : u32 = id_5.y * params_0.pass_0.width_0 + _S31;
    if(((i_5 & (u32(3)))) != u32(0))
    {
        return;
    }
    var u_0 : vec4<f32> = input_0[i_5];
    var _S32 : u32 = i_5 + u32(1);
    var v_3 : vec4<f32> = input_0[_S32];
    var zero_7 : u32 = params_0.zero_0.x;
    var less_0 : f32 = product_less_0(u_0.x, u_0.y, u_0.z, zero_7);
    var _S33 : f32 = u_0.w;
    var _S34 : f32 = v_3.x;
    var q_1 : f32 = _S33 * _S34;
    var e_1 : f32 = product_error_0(_S33, _S34, q_1, zero_7);
    var _S35 : f32 = v_3.w;
    if((q_1 > _S35))
    {
        is_above_1 = true;
    }
    else
    {
        if(q_1 == _S35)
        {
            is_above_1 = (e_1 > 0.0f);
        }
        else
        {
            is_above_1 = false;
        }
    }
    var _S36 : f32;
    if(is_above_1)
    {
        _S36 = 1.0f;
    }
    else
    {
        _S36 = 0.0f;
    }
    output_0[i_5] = vec4<f32>(less_0, _S36, e_1, 0.0f);
    var rd_0 : f32 = v_3.y;
    var k_0 : f32 = v_3.z;
    var p_2 : f32 = rd_0 * rd_0;
    var cube_0 : f32 = guarded_0(p_2 * rd_0, zero_7);
    var p_error_0 : f32 = product_error_0(rd_0, rd_0, p_2, zero_7);
    var cube_error_0 : f32 = product_error_0(p_2, rd_0, cube_0, zero_7);
    var b_error_0 : f32 = product_error_0(k_0, rd_0, rd_0 * k_0, zero_7);
    output_0[_S32] = vec4<f32>(p_error_0, cube_error_0, b_error_0, guarded_0(cube_0 + (input_0[i_5 + u32(2)].x - k_0) * rd_0, zero_7) + (b_error_0 + (p_error_0 * rd_0 + cube_error_0)));
    return;
}

fn quotient_remainder_0( a_6 : f32,  b_4 : f32,  q_2 : f32,  zero_8 : u32) -> f32
{
    return product_less_0(- q_2, b_4, - a_6, zero_8);
}

fn nearer_quotient_0( a_7 : f32,  b_5 : f32,  q_3 : f32,  zero_9 : u32) -> f32
{
    var r_0 : f32 = quotient_remainder_0(a_7, b_5, q_3, zero_9);
    var bits_0 : u32 = (bitcast<u32>((q_3)));
    var away_0 : bool = (((((((bitcast<u32>((r_0))) ^ ((bitcast<u32>((b_5)))))) ^ (bits_0))) & (u32(2147483648)))) == u32(0);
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
    var _S37 : f32;
    if(edge_0)
    {
        _S37 = 0.25f;
    }
    else
    {
        _S37 = 0.5f;
    }
    var limit_0 : f32 = _S37 * unit_0 * abs(b_5);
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

fn nearest_quotient_0( a_8 : f32,  b_6 : f32,  q_4 : f32,  zero_10 : u32) -> f32
{
    var _S38 : f32 = q_4;
    var i_6 : i32 = i32(0);
    loop
    {
        if((i_6 < i32(4)))
        {
        }
        else
        {
            break;
        }
        var next_0 : f32 = nearer_quotient_0(a_8, b_6, _S38, zero_10);
        if((bitcast<u32>((next_0))) == (bitcast<u32>((_S38))))
        {
            break;
        }
        var _S39 : i32 = i_6 + i32(1);
        _S38 = next_0;
        i_6 = _S39;
    }
    return _S38;
}

@compute
@workgroup_size(16, 16, 1)
fn quotient(@builtin(global_invocation_id) id_6 : vec3<u32>)
{
    var _S40 : u32 = id_6.x;
    var _S41 : bool;
    if((_S40 >= (params_0.pass_0.width_0)))
    {
        _S41 = true;
    }
    else
    {
        _S41 = ((id_6.y) >= (params_0.pass_0.height_0));
    }
    if(_S41)
    {
        return;
    }
    var i_7 : u32 = id_6.y * params_0.pass_0.width_0 + _S40;
    var v_4 : vec4<f32> = input_0[i_7];
    var zero_11 : u32 = params_0.zero_0.x;
    var _S42 : f32 = v_4.x;
    var _S43 : f32 = v_4.y;
    var own_0 : f32 = _S42 / _S43;
    var _S44 : f32 = v_4.z;
    output_0[i_7] = vec4<f32>(quotient_remainder_0(_S42, _S43, _S44, zero_11), nearest_quotient_0(_S42, _S43, _S44, zero_11), own_0, nearest_quotient_0(_S42, _S43, own_0, zero_11) - v_4.w);
    return;
}

