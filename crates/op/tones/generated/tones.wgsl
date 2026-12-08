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

// Generated from slang/tones.slang by tools/build-kernels.sh. Do not edit.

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

struct TonesParams_std140_0
{
    @align(16) image_0 : vec4<u32>,
    @align(16) eigf_0 : vec4<u32>,
    @align(16) filter_0 : vec4<f32>,
    @align(16) select_0 : vec4<u32>,
    @align(16) sliders_0 : vec4<f32>,
    @align(16) widths_0 : vec4<f32>,
    @align(16) shape_0 : vec4<f32>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) tones_0 : TonesParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(11) @group(0) var<storage, read_write> grid_out_0 : array<f32>;

@binding(10) @group(0) var<storage, read_write> grid_in_0 : array<f32>;

@binding(13) @group(0) var<storage, read_write> stats_out_0 : array<vec2<f32>>;

@binding(12) @group(0) var<storage, read_write> stats_in_0 : array<vec2<f32>>;

@binding(14) @group(0) var<storage, read_write> bins_0 : array<atomic<u32>>;

@binding(15) @group(0) var<storage, read_write> state_0 : array<u32>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

fn luminance_0( rgb_0 : vec3<f32>) -> f32
{
    return dot(rgb_0, vec3<f32>(0.26270020008087158f, 0.6779981255531311f, 0.059301700443029404f));
}

fn floored_0( y_0 : f32) -> f32
{
    return clamp(y_0, params_0.tones_0.filter_0.z, 1.0e+06f);
}

@compute
@workgroup_size(16, 16, 1)
fn grid_fill(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var p_0 : TonesParams_std140_0 = params_0.tones_0;
    var _S1 : u32 = id_0.x;
    var _S2 : u32 = params_0.tones_0.image_0.z;
    var _S3 : bool;
    if((_S1 >= _S2))
    {
        _S3 = true;
    }
    else
    {
        _S3 = ((id_0.y) >= (p_0.image_0.w));
    }
    if(_S3)
    {
        return;
    }
    var _S4 : u32 = p_0.image_0.x;
    var sx_0 : f32 = f32(_S4) / f32(_S2);
    var _S5 : u32 = p_0.image_0.y;
    var sy_0 : f32 = f32(_S5) / f32(p_0.image_0.w);
    var x0_0 : f32 = f32(_S1) * sx_0;
    var x1_0 : f32 = f32(_S1 + u32(1)) * sx_0;
    var _S6 : u32 = id_0.y;
    var y0_0 : f32 = f32(_S6) * sy_0;
    var y1_0 : f32 = f32(_S6 + u32(1)) * sy_0;
    var _S7 : u32 = u32(floor(x0_0));
    var _S8 : u32 = min(u32(ceil(x1_0)), _S4);
    var _S9 : u32 = min(u32(ceil(y1_0)), _S5);
    var py_0 : u32 = u32(floor(y0_0));
    var sum_0 : f32 = 0.0f;
    var weight_0 : f32 = 0.0f;
    loop
    {
        if((py_0 < _S9))
        {
        }
        else
        {
            break;
        }
        var _S10 : u32 = py_0 + u32(1);
        var _S11 : f32 = min(y1_0, f32(_S10)) - max(y0_0, f32(py_0));
        var px_0 : u32 = _S7;
        loop
        {
            if((px_0 < _S8))
            {
            }
            else
            {
                break;
            }
            var _S12 : u32 = px_0 + u32(1);
            var w_0 : f32 = (min(x1_0, f32(_S12)) - max(x0_0, f32(px_0))) * _S11;
            var sum_1 : f32 = sum_0 + w_0 * floored_0(luminance_0(input_0[py_0 * _S4 + px_0].xyz));
            var weight_1 : f32 = weight_0 + w_0;
            px_0 = _S12;
            sum_0 = sum_1;
            weight_0 = weight_1;
        }
        py_0 = _S10;
    }
    grid_out_0[_S6 * _S2 + _S1] = floored_0(sum_0 / max(weight_0, 9.999999960041972e-13f));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_down(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var p_1 : TonesParams_std140_0 = params_0.tones_0;
    var _S13 : u32 = id_1.x;
    var _S14 : u32 = params_0.tones_0.eigf_0.x;
    var _S15 : bool;
    if((_S13 >= _S14))
    {
        _S15 = true;
    }
    else
    {
        _S15 = ((id_1.y) >= (p_1.eigf_0.y));
    }
    if(_S15)
    {
        return;
    }
    var _S16 : u32 = p_1.eigf_0.w;
    const _S17 : vec2<f32> = vec2<f32>(0.0f, 0.0f);
    var dy_0 : u32 = u32(0);
    var sum_2 : vec2<f32> = _S17;
    var n_0 : f32 = 0.0f;
    loop
    {
        if((dy_0 < _S16))
        {
        }
        else
        {
            break;
        }
        var y_1 : u32 = id_1.y * _S16 + dy_0;
        if((y_1 >= (p_1.image_0.w)))
        {
            break;
        }
        var dx_0 : u32 = u32(0);
        loop
        {
            if((dx_0 < _S16))
            {
            }
            else
            {
                break;
            }
            var x_0 : u32 = _S13 * _S16 + dx_0;
            var _S18 : u32 = p_1.image_0.z;
            if((x_0 >= _S18))
            {
                break;
            }
            var sum_3 : vec2<f32> = sum_2 + vec2<f32>(grid_in_0[y_1 * _S18 + x_0], grid_in_0[y_1 * _S18 + x_0] * grid_in_0[y_1 * _S18 + x_0]);
            var n_1 : f32 = n_0 + 1.0f;
            dx_0 = dx_0 + u32(1);
            sum_2 = sum_3;
            n_0 = n_1;
        }
        dy_0 = dy_0 + u32(1);
    }
    stats_out_0[id_1.y * _S14 + _S13] = sum_2 / vec2<f32>(max(n_0, 1.0f));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_blur(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var p_2 : TonesParams_std140_0 = params_0.tones_0;
    var _S19 : u32 = id_2.x;
    var _S20 : u32 = params_0.tones_0.eigf_0.x;
    var _S21 : bool;
    if((_S19 >= _S20))
    {
        _S21 = true;
    }
    else
    {
        _S21 = ((id_2.y) >= (p_2.eigf_0.y));
    }
    if(_S21)
    {
        return;
    }
    var sigma_0 : f32 = p_2.filter_0.x;
    var radius_0 : i32 = i32(ceil(3.0f * sigma_0));
    var rows_0 : bool = (p_2.eigf_0.z) == u32(0);
    var _S22 : i32;
    if(rows_0)
    {
        _S22 = i32(_S19);
    }
    else
    {
        _S22 = i32(id_2.y);
    }
    var _S23 : i32;
    if(rows_0)
    {
        _S23 = i32(_S20);
    }
    else
    {
        _S23 = i32(p_2.eigf_0.y);
    }
    const _S24 : vec2<f32> = vec2<f32>(0.0f, 0.0f);
    var _S25 : f32 = 1.0f / (2.0f * sigma_0 * sigma_0);
    var k_0 : i32 = - radius_0;
    var sum_4 : vec2<f32> = _S24;
    var weight_2 : f32 = 0.0f;
    loop
    {
        if((k_0 <= radius_0))
        {
        }
        else
        {
            break;
        }
        var at_0 : i32 = _S22 + k_0;
        if((at_0 < i32(0)))
        {
            _S21 = true;
        }
        else
        {
            _S21 = (at_0 >= _S23);
        }
        if(_S21)
        {
            k_0 = k_0 + i32(1);
            continue;
        }
        var w_1 : f32 = exp(- f32(k_0 * k_0) * _S25);
        var i_0 : u32;
        if(rows_0)
        {
            i_0 = id_2.y * _S20 + u32(at_0);
        }
        else
        {
            i_0 = u32(at_0) * _S20 + _S19;
        }
        var weight_3 : f32 = weight_2 + w_1;
        sum_4 = sum_4 + vec2<f32>(w_1) * stats_in_0[i_0];
        weight_2 = weight_3;
        k_0 = k_0 + i32(1);
    }
    stats_out_0[id_2.y * _S20 + _S19] = sum_4 / vec2<f32>(weight_2);
    return;
}

struct Taps_0
{
     i00_0 : u32,
     i10_0 : u32,
     i01_0 : u32,
     i11_0 : u32,
     fx_0 : f32,
     fy_0 : f32,
};

fn taps_0( at_1 : vec2<f32>,  to_0 : vec2<u32>,  size_0 : vec2<u32>) -> Taps_0
{
    var _S26 : vec2<f32> = vec2<f32>(size_0);
    var _S27 : vec2<f32> = vec2<f32>(0.5f);
    var c_0 : vec2<f32> = clamp((at_1 + _S27) * (_S26 / vec2<f32>(to_0)) - _S27, vec2<f32>(0.0f, 0.0f), _S26 - vec2<f32>(1.0f));
    var _S28 : f32 = c_0.x;
    var x0_1 : u32 = u32(floor(_S28));
    var _S29 : f32 = c_0.y;
    var y0_1 : u32 = u32(floor(_S29));
    var _S30 : u32 = size_0.x;
    var _S31 : u32 = min(x0_1 + u32(1), _S30 - u32(1));
    var _S32 : u32 = min(y0_1 + u32(1), size_0.y - u32(1));
    var t_0 : Taps_0;
    var _S33 : u32 = y0_1 * _S30;
    t_0.i00_0 = _S33 + x0_1;
    t_0.i10_0 = _S33 + _S31;
    var _S34 : u32 = _S32 * _S30;
    t_0.i01_0 = _S34 + x0_1;
    t_0.i11_0 = _S34 + _S31;
    t_0.fx_0 = _S28 - f32(x0_1);
    t_0.fy_0 = _S29 - f32(y0_1);
    return t_0;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_blend(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var p_3 : TonesParams_std140_0 = params_0.tones_0;
    var _S35 : u32 = id_3.x;
    var _S36 : u32 = params_0.tones_0.image_0.z;
    var _S37 : bool;
    if((_S35 >= _S36))
    {
        _S37 = true;
    }
    else
    {
        _S37 = ((id_3.y) >= (p_3.image_0.w));
    }
    if(_S37)
    {
        return;
    }
    var t_1 : Taps_0 = taps_0(vec2<f32>(id_3.xy), p_3.image_0.zw, p_3.eigf_0.xy);
    var _S38 : vec2<f32> = vec2<f32>(t_1.fx_0);
    var m_0 : vec2<f32> = mix(mix(stats_in_0[t_1.i00_0], stats_in_0[t_1.i10_0], _S38), mix(stats_in_0[t_1.i01_0], stats_in_0[t_1.i11_0], _S38), vec2<f32>(t_1.fy_0));
    var i_1 : u32 = id_3.y * _S36 + _S35;
    var _S39 : f32 = m_0.x;
    var nv_0 : f32 = max(m_0.y - _S39 * _S39, 0.0f) / max(_S39 * grid_in_0[i_1], 9.99999997475242708e-07f);
    var a_0 : f32 = nv_0 / (nv_0 + p_3.filter_0.y);
    grid_out_0[i_1] = floored_0(grid_in_0[i_1] * a_0 + _S39 * (1.0f - a_0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn select_begin(@builtin(local_invocation_index) t_2 : u32)
{
    var bin_0 : u32 = t_2;
    loop
    {
        if((bin_0 < u32(2048)))
        {
        }
        else
        {
            break;
        }
        atomicStore(&(bins_0[bin_0]), u32(0));
        bin_0 = bin_0 + u32(256);
    }
    if(t_2 == u32(0))
    {
        state_0[u32(0)] = u32(0);
        state_0[u32(1)] = params_0.tones_0.select_0.z;
    }
    return;
}

var<workgroup> shared_bins_0 : array<atomic<u32>, i32(2048)>;

fn digit_bits_0( digit_0 : u32) -> u32
{
    var _S40 : u32;
    if(digit_0 == u32(2))
    {
        _S40 = u32(10);
    }
    else
    {
        _S40 = u32(11);
    }
    return _S40;
}

fn digit_shift_0( digit_1 : u32) -> u32
{
    var _S41 : u32;
    if(digit_1 == u32(0))
    {
        _S41 = u32(21);
    }
    else
    {
        if(digit_1 == u32(1))
        {
            _S41 = u32(10);
        }
        else
        {
            _S41 = u32(0);
        }
    }
    return _S41;
}

@compute
@workgroup_size(16, 16, 1)
fn select_count(@builtin(global_invocation_id) id_4 : vec3<u32>, @builtin(local_invocation_index) t_3 : u32)
{
    var bin_1 : u32 = t_3;
    loop
    {
        if((bin_1 < u32(2048)))
        {
        }
        else
        {
            break;
        }
        atomicStore(&(shared_bins_0[bin_1]), u32(0));
        bin_1 = bin_1 + u32(256);
    }
    workgroupBarrier();
    var p_4 : TonesParams_std140_0 = params_0.tones_0;
    var digit_2 : u32 = params_0.tones_0.select_0.y;
    var _S42 : u32 = ((u32(1) << ((digit_bits_0(digit_2))))) - u32(1);
    var _S43 : u32 = state_0[u32(0)];
    var by_0 : u32 = u32(0);
    loop
    {
        if((by_0 < u32(4)))
        {
        }
        else
        {
            break;
        }
        var bx_0 : u32 = u32(0);
        loop
        {
            if((bx_0 < u32(4)))
            {
            }
            else
            {
                break;
            }
            var x_1 : u32 = u32(4) * id_4.x + bx_0;
            var y_2 : u32 = u32(4) * id_4.y + by_0;
            var _S44 : u32 = p_4.image_0.z;
            var _S45 : bool;
            if((x_1 >= _S44))
            {
                _S45 = true;
            }
            else
            {
                _S45 = (y_2 >= (p_4.image_0.w));
            }
            if(_S45)
            {
                bx_0 = bx_0 + u32(1);
                continue;
            }
            var key_0 : u32 = (bitcast<u32>((grid_in_0[y_2 * _S44 + x_1])));
            var _S46 : bool;
            if(digit_2 == u32(0))
            {
                _S46 = true;
            }
            else
            {
                _S46 = ((key_0 >> ((digit_shift_0(digit_2 - u32(1)))))) == _S43;
            }
            if(_S46)
            {
                var _S47 : u32 = atomicAdd(&(shared_bins_0[(((key_0 >> ((digit_shift_0(digit_2))))) & (_S42))]), u32(1));
            }
            bx_0 = bx_0 + u32(1);
        }
        by_0 = by_0 + u32(1);
    }
    workgroupBarrier();
    bin_1 = t_3;
    loop
    {
        if((bin_1 < u32(2048)))
        {
        }
        else
        {
            break;
        }
        var count_0 : u32 = atomicLoad(&(shared_bins_0[bin_1]));
        if(count_0 != u32(0))
        {
            var _S48 : u32 = atomicAdd(&(bins_0[bin_1]), count_0);
        }
        bin_1 = bin_1 + u32(256);
    }
    return;
}

var<workgroup> shared_sums_0 : array<u32, i32(256)>;

@compute
@workgroup_size(16, 16, 1)
fn select_scan(@builtin(local_invocation_index) t_4 : u32)
{
    var add_0 : u32;
    var bin_2 : u32;
    var digit_3 : u32 = params_0.tones_0.select_0.y;
    var _S49 : u32 = digit_bits_0(digit_3);
    var per_0 : u32 = ((u32(1) << (_S49))) / u32(256);
    var first_0 : u32 = t_4 * per_0;
    var rank_0 : u32 = state_0[u32(1)];
    var prefix_0 : u32 = state_0[u32(0)];
    var k_1 : u32 = u32(0);
    var sum_5 : u32 = u32(0);
    loop
    {
        if((k_1 < per_0))
        {
        }
        else
        {
            break;
        }
        var _S50 : u32 = atomicLoad(&(bins_0[first_0 + k_1]));
        var sum_6 : u32 = sum_5 + _S50;
        k_1 = k_1 + u32(1);
        sum_5 = sum_6;
    }
    shared_sums_0[t_4] = sum_5;
    workgroupBarrier();
    var offset_0 : u32 = u32(1);
    loop
    {
        if((offset_0 < u32(256)))
        {
        }
        else
        {
            break;
        }
        if((t_4 >= offset_0))
        {
            add_0 = shared_sums_0[t_4 - offset_0];
        }
        else
        {
            add_0 = u32(0);
        }
        workgroupBarrier();
        shared_sums_0[t_4] = shared_sums_0[t_4] + add_0;
        workgroupBarrier();
        offset_0 = offset_0 * u32(2);
    }
    var inclusive_0 : u32 = shared_sums_0[t_4];
    var below_0 : u32 = shared_sums_0[t_4] - sum_5;
    var _S51 : bool;
    if((rank_0 >= below_0))
    {
        _S51 = (rank_0 < inclusive_0);
    }
    else
    {
        _S51 = false;
    }
    if(_S51)
    {
        k_1 = u32(0);
        add_0 = below_0;
        loop
        {
            if((k_1 < per_0))
            {
            }
            else
            {
                bin_2 = first_0;
                break;
            }
            var _S52 : u32 = first_0 + k_1;
            var count_1 : u32 = atomicLoad(&(bins_0[_S52]));
            var _S53 : u32 = add_0 + count_1;
            if((rank_0 < _S53))
            {
                bin_2 = _S52;
                break;
            }
            k_1 = k_1 + u32(1);
            add_0 = _S53;
        }
        var rank_1 : u32 = rank_0 - add_0;
        var prefix_1 : u32 = (((prefix_0 << (_S49))) | (bin_2));
        state_0[u32(0)] = prefix_1;
        state_0[u32(1)] = rank_1;
        if(digit_3 == u32(2))
        {
            state_0[u32(4) + params_0.tones_0.select_0.x] = prefix_1;
        }
    }
    k_1 = u32(0);
    loop
    {
        if((k_1 < per_0))
        {
        }
        else
        {
            break;
        }
        atomicStore(&(bins_0[first_0 + k_1]), u32(0));
        k_1 = k_1 + u32(1);
    }
    return;
}

fn ramp_0( u_0 : f32,  e_0 : f32) -> f32
{
    var _S54 : f32 = 1.0f - e_0;
    var k_2 : f32 = 1.0f / _S54;
    if((u_0 <= 0.0f))
    {
        return 0.0f;
    }
    if((u_0 >= 1.0f))
    {
        return 1.0f;
    }
    if((u_0 < e_0))
    {
        return k_2 * u_0 * u_0 / (2.0f * e_0);
    }
    if((u_0 > _S54))
    {
        var _S55 : f32 = 1.0f - u_0;
        return 1.0f - k_2 * _S55 * _S55 / (2.0f * e_0);
    }
    return k_2 * (u_0 - 0.5f * e_0);
}

fn encode_0( v_0 : f32) -> f32
{
    return clamp((v_0 + 20.0f) / 32.0f, 0.0f, 1.0f);
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_5 : vec3<u32>)
{
    var _S56 : u32 = id_5.x;
    var _S57 : bool;
    if((_S56 >= (params_0.pass_0.width_0)))
    {
        _S57 = true;
    }
    else
    {
        _S57 = ((id_5.y) >= (params_0.pass_0.height_0));
    }
    if(_S57)
    {
        return;
    }
    var p_5 : TonesParams_std140_0 = params_0.tones_0;
    var _S58 : u32 = id_5.y;
    var i_2 : u32 = _S58 * params_0.pass_0.width_0 + _S56;
    var pixel_0 : vec4<f32> = input_0[i_2];
    var t_5 : Taps_0 = taps_0(vec2<f32>(f32(params_0.pass_0.origin_x_0 + _S56), f32(params_0.pass_0.origin_y_0 + _S58)), params_0.tones_0.image_0.xy, params_0.tones_0.image_0.zw);
    var xg_0 : f32 = log2(floored_0(mix(mix(grid_in_0[t_5.i00_0], grid_in_0[t_5.i10_0], t_5.fx_0), mix(grid_in_0[t_5.i01_0], grid_in_0[t_5.i11_0], t_5.fx_0), t_5.fy_0)));
    var _S59 : vec3<f32> = pixel_0.xyz;
    var xp_0 : f32 = log2(floored_0(luminance_0(_S59)));
    var m_1 : f32 = log2((bitcast<f32>((state_0[u32(5)]))));
    var e_1 : f32 = params_0.tones_0.shape_0.y;
    var gap_0 : f32 = params_0.tones_0.shape_0.x;
    var _S60 : f32 = xg_0 - m_1;
    var _S61 : f32 = params_0.tones_0.widths_0.y;
    var _S62 : f32 = params_0.tones_0.widths_0.z;
    var _S63 : f32 = params_0.tones_0.widths_0.w;
    var s_0 : f32 = params_0.tones_0.sliders_0.x * ramp_0(_S60 / params_0.tones_0.widths_0.x, e_1) + params_0.tones_0.sliders_0.y * (1.0f - ramp_0((_S60 - params_0.tones_0.shape_0.w + _S61) / _S61, e_1)) + params_0.tones_0.sliders_0.z * ramp_0((xp_0 - max(log2((bitcast<f32>((state_0[u32(6)])))), m_1 + gap_0 + _S62) + _S62) / _S62, e_1) + params_0.tones_0.sliders_0.w * (1.0f - ramp_0((xp_0 - min(log2((bitcast<f32>((state_0[u32(4)])))), m_1 - gap_0 - _S63)) / _S63, e_1));
    var gain_0 : f32;
    if(s_0 == 0.0f)
    {
        gain_0 = 1.0f;
    }
    else
    {
        gain_0 = exp2(s_0);
    }
    var _S64 : vec3<f32> = _S59 * vec3<f32>(gain_0);
    var _S65 : f32 = p_5.shape_0.z;
    var rgb_1 : vec3<f32>;
    if(_S65 == 1.0f)
    {
        rgb_1 = vec3<f32>(encode_0(xp_0));
    }
    else
    {
        if(_S65 == 2.0f)
        {
            rgb_1 = vec3<f32>(encode_0(xg_0));
        }
        else
        {
            if(_S65 == 3.0f)
            {
                rgb_1 = vec3<f32>(encode_0(s_0));
            }
            else
            {
                rgb_1 = _S64;
            }
        }
    }
    output_0[i_2] = vec4<f32>(rgb_1, pixel_0.w);
    return;
}

