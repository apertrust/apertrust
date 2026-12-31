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

// Generated from slang/interim.slang by tools/build-kernels.sh. Do not edit.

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

struct InterimParams_std140_0
{
    @align(16) from_0 : vec4<u32>,
    @align(16) ratio_0 : vec4<f32>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) interim_0 : InterimParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<f32>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<f32>;

struct Taps_0
{
     before_0 : u32,
     after_0 : u32,
     weight_0 : f32,
};

fn taps_0( at_0 : u32,  size_0 : u32,  ratio_1 : f32) -> Taps_0
{
    var _S1 : u32 = size_0 - u32(1);
    var place_0 : f32 = clamp((f32(at_0) + 0.5f) * ratio_1 - 0.5f, 0.0f, f32(_S1));
    var t_0 : Taps_0;
    var _S2 : u32 = min(u32(floor(place_0)), _S1);
    t_0.before_0 = _S2;
    t_0.after_0 = min(_S2 + u32(1), _S1);
    t_0.weight_0 = place_0 - f32(_S2);
    return t_0;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S3 : u32 = id_0.x;
    var _S4 : bool;
    if((_S3 >= (params_0.pass_0.width_0)))
    {
        _S4 = true;
    }
    else
    {
        _S4 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S4)
    {
        return;
    }
    var width_1 : u32 = params_0.interim_0.from_0.x;
    var channels_0 : u32 = params_0.interim_0.from_0.z;
    var _S5 : Taps_0 = taps_0(_S3, width_1, params_0.interim_0.ratio_0.x);
    var _S6 : u32 = id_0.y;
    var down_0 : Taps_0 = taps_0(_S6, params_0.interim_0.from_0.y, params_0.interim_0.ratio_0.y);
    var _S7 : u32 = down_0.before_0 * width_1;
    var _S8 : u32 = down_0.after_0 * width_1;
    var _S9 : u32 = (_S6 * params_0.pass_0.width_0 + _S3) * channels_0;
    var c_0 : u32 = u32(0);
    loop
    {
        if((c_0 < channels_0))
        {
        }
        else
        {
            break;
        }
        var a_0 : f32 = input_0[(_S7 + _S5.before_0) * channels_0 + c_0];
        var d_0 : f32 = input_0[(_S8 + _S5.before_0) * channels_0 + c_0];
        var upper_0 : f32 = a_0 + (input_0[(_S7 + _S5.after_0) * channels_0 + c_0] - a_0) * _S5.weight_0;
        output_0[_S9 + c_0] = upper_0 + (d_0 + (input_0[(_S8 + _S5.after_0) * channels_0 + c_0] - d_0) * _S5.weight_0 - upper_0) * down_0.weight_0;
        c_0 = c_0 + u32(1);
    }
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn copy(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S10 : u32 = id_1.x;
    var word_0 : u32 = id_1.y * params_0.pass_0.width_0 + _S10;
    var _S11 : bool;
    if((_S10 >= (params_0.pass_0.width_0)))
    {
        _S11 = true;
    }
    else
    {
        _S11 = (word_0 >= (params_0.interim_0.from_0.w));
    }
    if(_S11)
    {
        return;
    }
    output_0[word_0] = input_0[word_0];
    return;
}

