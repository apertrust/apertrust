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

// Generated from slang/downscale.slang by tools/build-kernels.sh. Do not edit.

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

struct DownscaleParams_std140_0
{
    @align(16) source_width_0 : u32,
    @align(4) source_height_0 : u32,
    @align(8) output_width_0 : u32,
    @align(4) output_height_0 : u32,
    @align(16) input_x_0 : u32,
    @align(4) input_y_0 : u32,
    @align(8) input_width_0 : u32,
    @align(4) _pad_0 : u32,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) downscale_0 : DownscaleParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

struct DownscaleRegionParams_std140_0
{
    @align(16) downscale_1 : DownscaleParams_std140_0,
    @align(16) output_x_0 : u32,
    @align(4) output_y_0 : u32,
    @align(8) output_row_0 : u32,
    @align(4) _pad_1 : u32,
};

struct RegionParams_std140_0
{
    @align(16) pass_1 : PassHeader_std140_0,
    @align(16) downscale_2 : DownscaleRegionParams_std140_0,
};

@binding(3) @group(0) var<uniform> region_params_0 : RegionParams_std140_0;
fn workgroup_0( pass_2 : ptr<function, PassHeader_std140_0>,  group_0 : vec2<u32>,  first_0 : ptr<function, vec2<u32>>,  count_0 : ptr<function, vec2<u32>>)
{
    var from_0 : vec2<u32> = group_0 * vec2<u32>(u32(16));
    (*first_0) = vec2<u32>((*pass_2).origin_x_0, (*pass_2).origin_y_0) + from_0;
    (*count_0) = min(vec2<u32>(u32(16)), vec2<u32>((*pass_2).width_0, (*pass_2).height_0) - from_0);
    return;
}

struct Source_0
{
     x_0 : u32,
     y_0 : u32,
     width_1 : u32,
};

fn Source_x24init_0( x_1 : u32,  y_1 : u32,  width_2 : u32) -> Source_0
{
    var _S1 : Source_0;
    _S1.x_0 = x_1;
    _S1.y_0 = y_1;
    _S1.width_1 = width_2;
    return _S1;
}

fn footprint_start_0( o_0 : vec2<u32>,  source_size_0 : vec2<u32>,  output_size_0 : vec2<u32>) -> vec2<u32>
{
    var _S2 : vec2<u32> = o_0 * source_size_0 / output_size_0;
    return _S2;
}

var<workgroup> chunk_0 : array<array<vec4<f32>, i32(32)>, i32(16)>;

fn Source_read_0( this_0 : Source_0,  sx_0 : u32,  sy_0 : u32) -> vec4<f32>
{
    return input_0[(sy_0 - this_0.y_0) * this_0.width_1 + sx_0 - this_0.x_0];
}

fn workgroup_mean_0( part_0 : Source_0,  first_1 : vec2<u32>,  count_1 : vec2<u32>,  local_0 : vec2<u32>,  source_0 : vec2<u32>,  size_0 : vec2<u32>) -> vec4<f32>
{
    var o_1 : vec2<u32> = first_1 + local_0;
    var _S3 : bool = (all(((local_0 < count_1))));
    var start_0 : vec2<u32> = footprint_start_0(o_1, source_0, size_0);
    var end_0 : vec2<u32> = footprint_start_0(o_1 + vec2<u32>(u32(1)), source_0, size_0);
    var _S4 : vec2<u32> = footprint_start_0(first_1, source_0, size_0);
    var _S5 : u32 = _S4.x;
    var _S6 : vec2<u32> = footprint_start_0(first_1 + count_1, source_0, size_0);
    var _S7 : u32 = _S6.x;
    var _S8 : u32 = size_0.y;
    var _S9 : u32 = (source_0.y + _S8 - u32(1)) / _S8;
    var sum_0 : vec4<f32> = vec4<f32>(vec4<i32>(i32(0)));
    var k_0 : u32 = u32(0);
    loop
    {
        if((k_0 < _S9))
        {
        }
        else
        {
            break;
        }
        var _S10 : u32 = local_0.y;
        var _S11 : bool;
        if((_S10 < (count_1.y)))
        {
            _S11 = ((start_0.y + k_0) < (end_0.y));
        }
        else
        {
            _S11 = false;
        }
        var sum_1 : vec4<f32> = sum_0;
        var from_1 : u32 = _S5;
        loop
        {
            if((from_1 < _S7))
            {
            }
            else
            {
                break;
            }
            var x_2 : u32;
            var _S12 : bool;
            if(_S11)
            {
                x_2 = local_0.x;
                loop
                {
                    if((x_2 < u32(32)))
                    {
                        _S12 = ((from_1 + x_2) < _S7);
                    }
                    else
                    {
                        _S12 = false;
                    }
                    if(_S12)
                    {
                    }
                    else
                    {
                        break;
                    }
                    chunk_0[_S10][x_2] = Source_read_0(part_0, from_1 + x_2, start_0.y + k_0);
                    x_2 = x_2 + u32(16);
                }
            }
            workgroupBarrier();
            if(_S3)
            {
                _S12 = _S11;
            }
            else
            {
                _S12 = false;
            }
            if(_S12)
            {
                var _S13 : u32 = max(start_0.x, from_1);
                var sum_2 : vec4<f32> = sum_1;
                x_2 = _S13;
                loop
                {
                    if((x_2 < (min(end_0.x, from_1 + u32(32)))))
                    {
                    }
                    else
                    {
                        break;
                    }
                    var _S14 : vec4<f32> = sum_2 + chunk_0[_S10][x_2 - from_1];
                    var _S15 : u32 = x_2 + u32(1);
                    sum_2 = _S14;
                    x_2 = _S15;
                }
                sum_1 = sum_2;
            }
            workgroupBarrier();
            from_1 = from_1 + u32(32);
        }
        var _S16 : u32 = k_0 + u32(1);
        sum_0 = sum_1;
        k_0 = _S16;
    }
    return sum_0 / vec4<f32>(vec4<i32>(i32((end_0.x - start_0.x) * (end_0.y - start_0.y))));
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(workgroup_id) group_1 : vec3<u32>, @builtin(local_invocation_id) local_1 : vec3<u32>)
{
    var p_0 : DownscaleParams_std140_0 = params_0.downscale_0;
    var _S17 : PassHeader_std140_0 = params_0.pass_0;
    var first_2 : vec2<u32>;
    var count_2 : vec2<u32>;
    workgroup_0(&(_S17), group_1.xy, &(first_2), &(count_2));
    var _S18 : vec2<u32> = local_1.xy;
    var mean_0 : vec4<f32> = workgroup_mean_0(Source_x24init_0(params_0.downscale_0.input_x_0, params_0.downscale_0.input_y_0, params_0.downscale_0.input_width_0), first_2, count_2, _S18, vec2<u32>(params_0.downscale_0.source_width_0, params_0.downscale_0.source_height_0), vec2<u32>(params_0.downscale_0.output_width_0, params_0.downscale_0.output_height_0));
    var o_2 : vec2<u32> = first_2 + _S18;
    if((all(((_S18 < count_2)))))
    {
        output_0[o_2.y * p_0.output_width_0 + o_2.x] = mean_0;
    }
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn main_region(@builtin(workgroup_id) group_2 : vec3<u32>, @builtin(local_invocation_id) local_2 : vec3<u32>)
{
    var r_0 : DownscaleRegionParams_std140_0 = region_params_0.downscale_2;
    var _S19 : PassHeader_std140_0 = region_params_0.pass_1;
    var first_3 : vec2<u32>;
    var count_3 : vec2<u32>;
    workgroup_0(&(_S19), group_2.xy, &(first_3), &(count_3));
    var _S20 : vec2<u32> = local_2.xy;
    var mean_1 : vec4<f32> = workgroup_mean_0(Source_x24init_0(region_params_0.downscale_2.downscale_1.input_x_0, region_params_0.downscale_2.downscale_1.input_y_0, region_params_0.downscale_2.downscale_1.input_width_0), first_3, count_3, _S20, vec2<u32>(region_params_0.downscale_2.downscale_1.source_width_0, region_params_0.downscale_2.downscale_1.source_height_0), vec2<u32>(region_params_0.downscale_2.downscale_1.output_width_0, region_params_0.downscale_2.downscale_1.output_height_0));
    var o_3 : vec2<u32> = first_3 + _S20;
    if((all(((_S20 < count_3)))))
    {
        output_0[(o_3.y - r_0.output_y_0) * r_0.output_row_0 + o_3.x - r_0.output_x_0] = mean_1;
    }
    return;
}

