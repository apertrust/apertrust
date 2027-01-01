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

fn product_error_0( a_1 : f32,  b_0 : f32,  p_0 : f32) -> f32
{
    var ah_0 : f32 = upper_half_0(a_1);
    var al_0 : f32 = a_1 - ah_0;
    var bh_0 : f32 = upper_half_0(b_0);
    var bl_0 : f32 = b_0 - bh_0;
    return ah_0 * bh_0 - p_0 + ah_0 * bl_0 + al_0 * bh_0 + al_0 * bl_0;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S1 : u32 = id_0.x;
    var _S2 : bool;
    if((_S1 >= (params_0.pass_0.width_0)))
    {
        _S2 = true;
    }
    else
    {
        _S2 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S2)
    {
        return;
    }
    var i_0 : u32 = id_0.y * params_0.pass_0.width_0 + _S1;
    var a_2 : f32 = input_0[i_0].x;
    var b_1 : f32 = input_0[i_0].y;
    output_0[i_0] = vec4<f32>(product_error_0(a_2, b_1, a_2 * b_1), 0.0f, 0.0f, 0.0f);
    return;
}

