// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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

// Generated from slang/temperature.slang by tools/build-kernels.sh. Do not edit.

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

struct TemperatureParams_std140_0
{
    @align(16) pattern_width_0 : u32,
    @align(4) pattern_height_0 : u32,
    @align(8) origin_x_1 : u32,
    @align(4) origin_y_1 : u32,
    @align(16) coefficients_0 : array<vec4<f32>, i32(9)>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) temperature_0 : TemperatureParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<f32>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<f32>;

struct ChromaGridParams_std140_0
{
    @align(16) pattern_width_1 : u32,
    @align(4) pattern_height_1 : u32,
    @align(8) origin_x_2 : u32,
    @align(4) origin_y_2 : u32,
    @align(16) width_1 : u32,
    @align(4) channels_0 : u32,
    @align(8) cell_0 : u32,
    @align(4) stride_0 : u32,
    @align(16) first_x_0 : u32,
    @align(4) first_y_0 : u32,
    @align(8) reserved0_1 : u32,
    @align(4) reserved1_1 : u32,
    @align(16) colours_0 : array<vec4<u32>, i32(9)>,
};

struct ChromaGridUniforms_std140_0
{
    @align(16) pass_1 : PassHeader_std140_0,
    @align(16) grid_0 : ChromaGridParams_std140_0,
};

@binding(3) @group(0) var<uniform> grid_params_0 : ChromaGridUniforms_std140_0;
@binding(10) @group(0) var<storage, read_write> counts_0 : array<atomic<u32>>;

fn coefficient_0( x_0 : u32,  y_0 : u32) -> f32
{
    var width_2 : u32 = params_0.temperature_0.pattern_width_0;
    var _S1 : u32 = y_0 % params_0.temperature_0.pattern_height_0;
    var _S2 : u32 = _S1 * width_2;
    var _S3 : u32 = x_0 % width_2;
    var i_0 : u32 = _S2 + _S3;
    return params_0.temperature_0.coefficients_0[i_0 / u32(4)][i_0 % u32(4)];
}

fn temperature_1( value_0 : f32,  coefficient_1 : f32) -> f32
{
    return value_0 * coefficient_1;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S4 : u32 = id_0.x;
    var _S5 : bool;
    if((_S4 >= (params_0.pass_0.width_0)))
    {
        _S5 = true;
    }
    else
    {
        _S5 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S5)
    {
        return;
    }
    var col_0 : u32 = params_0.pass_0.origin_x_0 + _S4;
    var row_0 : u32 = params_0.pass_0.origin_y_0 + id_0.y;
    var _S6 : f32 = coefficient_0(params_0.temperature_0.origin_x_1 + col_0, params_0.temperature_0.origin_y_1 + row_0);
    var i_1 : u32 = row_0 * params_0.pass_0.width_0 + col_0;
    var value_1 : f32 = input_0[i_1 - params_0.pass_0.input_base_0];
    var k_0 : u32 = u32(0);
    loop
    {
        if((k_0 < (params_0.pass_0.repeat_0)))
        {
        }
        else
        {
            break;
        }
        var _S7 : f32 = temperature_1(value_1, _S6);
        var _S8 : u32 = k_0 + u32(1);
        value_1 = _S7;
        k_0 = _S8;
    }
    output_0[i_1 - params_0.pass_0.output_base_0] = value_1;
    return;
}

fn colour_0( x_1 : u32,  y_1 : u32) -> u32
{
    var _S9 : u32 = y_1 % grid_params_0.grid_0.pattern_height_1;
    var _S10 : u32 = _S9 * grid_params_0.grid_0.pattern_width_1;
    var _S11 : u32 = x_1 % grid_params_0.grid_0.pattern_width_1;
    var i_2 : u32 = _S10 + _S11;
    return grid_params_0.grid_0.colours_0[i_2 / u32(4)][i_2 % u32(4)];
}

fn add_at_0( v_0 : vec3<f32>,  c_0 : u32,  x_2 : f32) -> vec3<f32>
{
    return select(v_0, v_0 + vec3<f32>(x_2), vec3<u32>(u32(0), u32(1), u32(2)) == vec3<u32>(c_0));
}

fn grid_at_0( value_2 : f32) -> f32
{
    return (value_2 - -1.0f) * 32.0f;
}

@compute
@workgroup_size(16, 16, 1)
fn chroma_grid(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S12 : u32 = id_1.x;
    var _S13 : bool;
    if((_S12 >= (grid_params_0.pass_1.width_0)))
    {
        _S13 = true;
    }
    else
    {
        _S13 = ((id_1.y) >= (grid_params_0.pass_1.height_0));
    }
    if(_S13)
    {
        return;
    }
    var _S14 : u32 = grid_params_0.grid_0.cell_0;
    var _S15 : u32 = grid_params_0.grid_0.first_x_0 + _S12 * grid_params_0.grid_0.stride_0 * grid_params_0.grid_0.cell_0;
    var _S16 : u32 = grid_params_0.grid_0.first_y_0 + id_1.y * grid_params_0.grid_0.stride_0 * grid_params_0.grid_0.cell_0;
    var _S17 : vec3<f32> = vec3<f32>(0.0f);
    var dy_0 : u32 = u32(0);
    var sums_0 : vec3<f32> = _S17;
    var taken_0 : vec3<f32> = _S17;
    loop
    {
        if((dy_0 < _S14))
        {
        }
        else
        {
            break;
        }
        var dx_0 : u32 = u32(0);
        loop
        {
            if((dx_0 < _S14))
            {
            }
            else
            {
                break;
            }
            var x_3 : u32 = _S15 + dx_0;
            var y_2 : u32 = _S16 + dy_0;
            var i_3 : u32 = (y_2 * grid_params_0.grid_0.width_1 + x_3) * grid_params_0.grid_0.channels_0 - grid_params_0.pass_1.input_base_0;
            var sums_1 : vec3<f32>;
            var taken_1 : vec3<f32>;
            if((grid_params_0.grid_0.channels_0) == u32(1))
            {
                var c_1 : u32 = colour_0(grid_params_0.grid_0.origin_x_2 + x_3, grid_params_0.grid_0.origin_y_2 + y_2);
                var _S18 : vec3<f32> = add_at_0(taken_0, c_1, 1.0f);
                sums_1 = add_at_0(sums_0, c_1, input_0[i_3]);
                taken_1 = _S18;
            }
            else
            {
                var taken_2 : vec3<f32> = taken_0 + vec3<f32>(1.0f);
                sums_1 = sums_0 + vec3<f32>(input_0[i_3], input_0[i_3 + u32(1)], input_0[i_3 + u32(2)]);
                taken_1 = taken_2;
            }
            dx_0 = dx_0 + u32(1);
            sums_0 = sums_1;
            taken_0 = taken_1;
        }
        dy_0 = dy_0 + u32(1);
    }
    if((any((taken_0 == _S17))))
    {
        return;
    }
    var mean_0 : vec3<f32> = sums_0 / taken_0;
    if((any(((mean_0 >= vec3<f32>(0.94999998807907104f))))))
    {
        _S13 = true;
    }
    else
    {
        _S13 = (any(((mean_0 < vec3<f32>(0.00390625f)))));
    }
    if(_S13)
    {
        return;
    }
    var _S19 : f32 = mean_0.y;
    var u_0 : f32 = grid_at_0(log(_S19 / mean_0.x));
    var v_1 : f32 = grid_at_0(log(_S19 / mean_0.z));
    if((u_0 >= 0.0f))
    {
        _S13 = (u_0 < 128.0f);
    }
    else
    {
        _S13 = false;
    }
    if(_S13)
    {
        _S13 = (v_1 >= 0.0f);
    }
    else
    {
        _S13 = false;
    }
    if(_S13)
    {
        _S13 = (v_1 < 128.0f);
    }
    else
    {
        _S13 = false;
    }
    if(!_S13)
    {
        return;
    }
    var _S20 : u32 = atomicAdd(&(counts_0[min(u32(v_1), u32(127)) * u32(128) + min(u32(u_0), u32(127))]), max(u32(1), u32(floor(16.0f * sqrt(_S19) + 0.5f))));
    var _S21 : u32 = atomicAdd(&(counts_0[u32(16384)]), u32(1));
    return;
}

