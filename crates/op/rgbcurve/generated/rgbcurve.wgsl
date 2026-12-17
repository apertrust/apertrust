// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/rgbcurve.c)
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

// Generated from slang/rgbcurve.slang by tools/build-kernels.sh. Do not edit.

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

struct RgbCurveParams_std140_0
{
    @align(16) luminance_0 : vec4<f32>,
    @align(16) count_0 : vec4<u32>,
    @align(16) end_value_0 : vec4<f32>,
    @align(16) end_power_0 : vec4<f32>,
    @align(16) autoscale_0 : u32,
    @align(4) preserve_colors_0 : u32,
    @align(8) pad0_0 : u32,
    @align(4) pad1_0 : u32,
    @align(16) gradient_curve_0 : vec4<u32>,
    @align(16) gradient_node_0 : vec4<u32>,
    @align(16) gradient_kind_0 : vec4<u32>,
    @align(16) input_width_0 : u32,
    @align(4) input_height_0 : u32,
    @align(8) compensate_0 : u32,
    @align(4) white_0 : f32,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) rgb_curve_0 : RgbCurveParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(3) @group(0) var<storage, read> knots_0 : array<vec4<f32>>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(10) @group(0) var<storage, read_write> counts_0 : array<atomic<u32>>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

struct Tuple_0
{
     value0_0 : f32,
};

fn s_apply_exp2_0( x_0 : f32) -> Tuple_0
{
    var _S1 : Tuple_0 = Tuple_0( exp2(x_0) );
    return _S1;
}

struct s_bwdCallableCtx_exp2_0
{
     _S2 : f32,
};

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn _d_exp2_0( dpx_0 : ptr<function, DiffPair_float_0>,  dOut_0 : f32)
{
    var _S3 : f32 = exp2((*dpx_0).primal_0) * 0.69314718246459961f * dOut_0;
    (*dpx_0).primal_0 = (*dpx_0).primal_0;
    (*dpx_0).differential_0 = _S3;
    return;
}

fn s_bwdProp_exp2_0( ctx_0 : s_bwdCallableCtx_exp2_0,  d_x_0 : ptr<function, f32>,  d_out_0 : f32)
{
    var _S4 : DiffPair_float_0;
    _S4.primal_0 = ctx_0._S2;
    _d_exp2_0(&(_S4), d_out_0);
    (*d_x_0) = _S4.differential_0;
    return;
}

struct Tuple_1
{
     value0_1 : f32,
};

fn s_apply_clamp_0( x_1 : f32,  minBound_0 : f32,  maxBound_0 : f32) -> Tuple_1
{
    var _S5 : Tuple_1 = Tuple_1( clamp(x_1, minBound_0, maxBound_0) );
    return _S5;
}

struct s_bwdCallableCtx_clamp_0
{
     _S6 : f32,
     _S7 : f32,
     _S8 : f32,
};

fn _d_clamp_0( dpx_1 : ptr<function, DiffPair_float_0>,  dpMin_0 : ptr<function, DiffPair_float_0>,  dpMax_0 : ptr<function, DiffPair_float_0>,  dOut_1 : f32)
{
    var _S9 : DiffPair_float_0 = (*dpx_1);
    var _S10 : bool;
    if((((*dpx_1).primal_0) >= ((*dpMin_0).primal_0)))
    {
        _S10 = (((*dpx_1).primal_0) <= ((*dpMax_0).primal_0));
    }
    else
    {
        _S10 = false;
    }
    var _S11 : f32;
    if(_S10)
    {
        _S11 = dOut_1;
    }
    else
    {
        _S11 = 0.0f;
    }
    (*dpx_1).primal_0 = _S9.primal_0;
    (*dpx_1).differential_0 = _S11;
    var _S12 : DiffPair_float_0 = (*dpMin_0);
    if(((_S9.primal_0) < ((*dpMin_0).primal_0)))
    {
        _S11 = dOut_1;
    }
    else
    {
        _S11 = 0.0f;
    }
    (*dpMin_0).primal_0 = _S12.primal_0;
    (*dpMin_0).differential_0 = _S11;
    var _S13 : DiffPair_float_0 = (*dpMax_0);
    if((((*dpx_1).primal_0) > ((*dpMax_0).primal_0)))
    {
        _S11 = dOut_1;
    }
    else
    {
        _S11 = 0.0f;
    }
    (*dpMax_0).primal_0 = _S13.primal_0;
    (*dpMax_0).differential_0 = _S11;
    return;
}

fn s_bwdProp_clamp_0( ctx_1 : s_bwdCallableCtx_clamp_0,  d_x_1 : ptr<function, f32>,  d_minBound_0 : ptr<function, f32>,  d_maxBound_0 : ptr<function, f32>,  d_out_1 : f32)
{
    var _S14 : DiffPair_float_0;
    _S14.primal_0 = ctx_1._S6;
    var _S15 : DiffPair_float_0;
    _S15.primal_0 = ctx_1._S7;
    var _S16 : DiffPair_float_0;
    _S16.primal_0 = ctx_1._S8;
    _d_clamp_0(&(_S14), &(_S15), &(_S16), d_out_1);
    (*d_x_1) = _S14.differential_0;
    (*d_minBound_0) = _S15.differential_0;
    (*d_maxBound_0) = _S16.differential_0;
    return;
}

struct Tuple_2
{
     value0_2 : f32,
};

fn s_apply_log2_0( x_2 : f32) -> Tuple_2
{
    var _S17 : Tuple_2 = Tuple_2( log2(x_2) );
    return _S17;
}

struct s_bwdCallableCtx_log2_0
{
     _S18 : f32,
};

fn _d_log2_0( dpx_2 : ptr<function, DiffPair_float_0>,  dOut_2 : f32)
{
    var _S19 : f32 = 1.0f / ((*dpx_2).primal_0 * 0.69314718246459961f) * dOut_2;
    (*dpx_2).primal_0 = (*dpx_2).primal_0;
    (*dpx_2).differential_0 = _S19;
    return;
}

fn s_bwdProp_log2_0( ctx_2 : s_bwdCallableCtx_log2_0,  d_x_2 : ptr<function, f32>,  d_out_2 : f32)
{
    var _S20 : DiffPair_float_0;
    _S20.primal_0 = ctx_2._S18;
    _d_log2_0(&(_S20), d_out_2);
    (*d_x_2) = _S20.differential_0;
    return;
}

struct Tuple_3
{
     value0_3 : f32,
};

fn s_apply_max_0( x_3 : f32,  y_0 : f32) -> Tuple_3
{
    var _S21 : Tuple_3 = Tuple_3( max(x_3, y_0) );
    return _S21;
}

struct s_bwdCallableCtx_max_0
{
     _S22 : f32,
     _S23 : f32,
};

fn _d_max_0( dpx_3 : ptr<function, DiffPair_float_0>,  dpy_0 : ptr<function, DiffPair_float_0>,  dOut_3 : f32)
{
    var _S24 : DiffPair_float_0 = (*dpx_3);
    var _S25 : f32;
    if((((*dpx_3).primal_0) > ((*dpy_0).primal_0)))
    {
        _S25 = dOut_3;
    }
    else
    {
        if((((*dpx_3).primal_0) < ((*dpy_0).primal_0)))
        {
            _S25 = 0.0f;
        }
        else
        {
            _S25 = 0.5f * dOut_3;
        }
    }
    (*dpx_3).primal_0 = _S24.primal_0;
    (*dpx_3).differential_0 = _S25;
    var _S26 : DiffPair_float_0 = (*dpy_0);
    if((((*dpy_0).primal_0) > (_S24.primal_0)))
    {
        _S25 = dOut_3;
    }
    else
    {
        if((((*dpy_0).primal_0) < ((*dpx_3).primal_0)))
        {
            _S25 = 0.0f;
        }
        else
        {
            _S25 = 0.5f * dOut_3;
        }
    }
    (*dpy_0).primal_0 = _S26.primal_0;
    (*dpy_0).differential_0 = _S25;
    return;
}

fn s_bwdProp_max_0( ctx_3 : s_bwdCallableCtx_max_0,  d_x_3 : ptr<function, f32>,  d_y_0 : ptr<function, f32>,  d_out_3 : f32)
{
    var _S27 : DiffPair_float_0;
    _S27.primal_0 = ctx_3._S22;
    var _S28 : DiffPair_float_0;
    _S28.primal_0 = ctx_3._S23;
    _d_max_0(&(_S27), &(_S28), d_out_3);
    (*d_x_3) = _S27.differential_0;
    (*d_y_0) = _S28.differential_0;
    return;
}

var<workgroup> shared_counts_0 : array<atomic<u32>, i32(1024)>;

struct Gradient_0
{
     s0_0 : f32,
     s1_0 : f32,
     s2_0 : f32,
     s3_0 : f32,
};

fn Gradient_x24init_0( s0_1 : f32,  s1_1 : f32,  s2_1 : f32,  s3_1 : f32) -> Gradient_0
{
    var _S29 : Gradient_0;
    _S29.s0_0 = s0_1;
    _S29.s1_0 = s1_1;
    _S29.s2_0 = s2_1;
    _S29.s3_0 = s3_1;
    return _S29;
}

struct Point_0
{
     curve_0 : u32,
     segment_0 : u32,
     below_0 : u32,
     above_0 : u32,
     v_0 : f32,
};

struct Lookup_0
{
     mode_0 : u32,
     r_0 : Point_0,
     g_0 : Point_0,
     b_0 : Point_0,
};

fn locate_0( _S30 : u32,  _S31 : f32) -> Point_0
{
    var segment_1 : u32;
    var _S32 : vec4<u32> = params_0.rgb_curve_0.count_0;
    var base_0 : u32 = _S30 * u32(20);
    var _S33 : u32 = params_0.rgb_curve_0.count_0[_S30] - u32(2);
    var k_0 : u32 = u32(0);
    loop
    {
        if(((k_0 + u32(2)) < (_S32[_S30])))
        {
        }
        else
        {
            segment_1 = _S33;
            break;
        }
        if((_S31 < (knots_0[base_0 + k_0 + u32(1)].x)))
        {
            segment_1 = k_0;
            break;
        }
        k_0 = k_0 + u32(1);
    }
    var point_0 : Point_0;
    point_0.curve_0 = _S30;
    point_0.segment_0 = segment_1;
    var _S34 : i32;
    if((_S31 < (knots_0[base_0].x)))
    {
        _S34 = i32(1);
    }
    else
    {
        _S34 = i32(0);
    }
    point_0.below_0 = u32(_S34);
    if((_S31 >= (knots_0[base_0 + _S32[_S30] - u32(1)].x)))
    {
        _S34 = i32(1);
    }
    else
    {
        _S34 = i32(0);
    }
    point_0.above_0 = u32(_S34);
    point_0.v_0 = _S31;
    return point_0;
}

fn rgb_norm_0( rgb_0 : vec3<f32>,  norm_0 : u32,  luminance_1 : vec3<f32>) -> f32
{
    if(norm_0 == u32(1))
    {
        return dot(luminance_1, rgb_0);
    }
    if(norm_0 == u32(2))
    {
        return max(rgb_0.x, max(rgb_0.y, rgb_0.z));
    }
    if(norm_0 == u32(4))
    {
        return rgb_0.x + rgb_0.y + rgb_0.z;
    }
    if(norm_0 == u32(5))
    {
        return sqrt(dot(rgb_0, rgb_0));
    }
    if(norm_0 == u32(6))
    {
        var squared_0 : vec3<f32> = rgb_0 * rgb_0;
        var sum_0 : f32 = squared_0.x + squared_0.y + squared_0.z;
        var _S35 : f32;
        if((sum_0 > 0.0f))
        {
            _S35 = dot(rgb_0, squared_0) / sum_0;
        }
        else
        {
            _S35 = 0.0f;
        }
        return _S35;
    }
    return (rgb_0.x + rgb_0.y + rgb_0.z) / 3.0f;
}

fn locate_pixel_0( _S36 : vec3<f32>) -> Lookup_0
{
    var l_0 : Lookup_0;
    if((params_0.rgb_curve_0.autoscale_0) == u32(1))
    {
        l_0.mode_0 = u32(0);
        l_0.r_0 = locate_0(u32(0), _S36.x);
        l_0.g_0 = locate_0(u32(1), _S36.y);
        l_0.b_0 = locate_0(u32(2), _S36.z);
    }
    else
    {
        var _S37 : u32 = params_0.rgb_curve_0.preserve_colors_0;
        if((params_0.rgb_curve_0.preserve_colors_0) == u32(0))
        {
            l_0.mode_0 = u32(0);
            l_0.r_0 = locate_0(u32(0), _S36.x);
            l_0.g_0 = locate_0(u32(0), _S36.y);
            l_0.b_0 = locate_0(u32(0), _S36.z);
        }
        else
        {
            var norm_1 : f32 = rgb_norm_0(_S36, _S37, params_0.rgb_curve_0.luminance_0.xyz);
            var _S38 : u32;
            if((norm_1 > 0.0f))
            {
                _S38 = u32(1);
            }
            else
            {
                _S38 = u32(2);
            }
            l_0.mode_0 = _S38;
            var _S39 : Point_0 = locate_0(u32(0), norm_1);
            l_0.r_0 = _S39;
            l_0.g_0 = _S39;
            l_0.b_0 = _S39;
        }
    }
    return l_0;
}

fn slotted_0( _S40 : f32,  _S41 : u32,  _S42 : u32,  _S43 : u32,  _S44 : bool,  _S45 : Gradient_0) -> f32
{
    if(!_S44)
    {
        return _S40;
    }
    var _S46 : vec4<u32> = params_0.rgb_curve_0.gradient_curve_0;
    var _S47 : bool;
    if((params_0.rgb_curve_0.gradient_curve_0.x) == _S41)
    {
        _S47 = (params_0.rgb_curve_0.gradient_node_0.x) == _S42;
    }
    else
    {
        _S47 = false;
    }
    if(_S47)
    {
        _S47 = (params_0.rgb_curve_0.gradient_kind_0.x) == _S43;
    }
    else
    {
        _S47 = false;
    }
    var _S48 : f32;
    if(_S47)
    {
        _S48 = _S45.s0_0;
    }
    else
    {
        _S48 = _S40;
    }
    if((_S46.y) == _S41)
    {
        _S47 = (params_0.rgb_curve_0.gradient_node_0.y) == _S42;
    }
    else
    {
        _S47 = false;
    }
    if(_S47)
    {
        _S47 = (params_0.rgb_curve_0.gradient_kind_0.y) == _S43;
    }
    else
    {
        _S47 = false;
    }
    if(_S47)
    {
        _S48 = _S45.s1_0;
    }
    if((_S46.z) == _S41)
    {
        _S47 = (params_0.rgb_curve_0.gradient_node_0.z) == _S42;
    }
    else
    {
        _S47 = false;
    }
    if(_S47)
    {
        _S47 = (params_0.rgb_curve_0.gradient_kind_0.z) == _S43;
    }
    else
    {
        _S47 = false;
    }
    if(_S47)
    {
        _S48 = _S45.s2_0;
    }
    if((_S46.w) == _S41)
    {
        _S47 = (params_0.rgb_curve_0.gradient_node_0.w) == _S42;
    }
    else
    {
        _S47 = false;
    }
    if(_S47)
    {
        _S47 = (params_0.rgb_curve_0.gradient_kind_0.w) == _S43;
    }
    else
    {
        _S47 = false;
    }
    if(_S47)
    {
        _S48 = _S45.s3_0;
    }
    return _S48;
}

fn knot_0( _S49 : u32,  _S50 : u32,  _S51 : bool,  _S52 : Gradient_0) -> vec3<f32>
{
    var t_0 : vec4<f32> = knots_0[_S49 * u32(20) + _S50];
    return vec3<f32>(slotted_0(t_0.x, _S49, _S50, u32(0), _S51, _S52), slotted_0(t_0.y, _S49, _S50, u32(1), _S51, _S52), slotted_0(t_0.z, _S49, _S50, u32(2), _S51, _S52));
}

fn curve_at_0( _S53 : Point_0,  _S54 : bool,  _S55 : Gradient_0) -> f32
{
    if((_S53.above_0) != u32(0))
    {
        var x_last_0 : f32 = knot_0(_S53.curve_0, params_0.rgb_curve_0.count_0[_S53.curve_0] - u32(1), _S54, _S55).x;
        var _S56 : f32 = max(log2(max(_S53.v_0, x_last_0)) - log2(x_last_0), 0.0f);
        var limit_0 : f32 = 64.0f / max(_S56, 9.99999968265522539e-21f);
        return slotted_0(params_0.rgb_curve_0.end_value_0[_S53.curve_0], _S53.curve_0, u32(0), u32(3), _S54, _S55) * exp2(clamp(slotted_0(params_0.rgb_curve_0.end_power_0[_S53.curve_0], _S53.curve_0, u32(0), u32(4), _S54, _S55), - limit_0, limit_0) * _S56);
    }
    var _S57 : vec3<f32> = knot_0(_S53.curve_0, _S53.segment_0, _S54, _S55);
    var _S58 : vec3<f32> = knot_0(_S53.curve_0, _S53.segment_0 + u32(1), _S54, _S55);
    var _S59 : f32 = _S57.x;
    var h_0 : f32 = _S58.x - _S59;
    var _S60 : f32;
    if((_S53.below_0) != u32(0))
    {
        _S60 = 0.0f;
    }
    else
    {
        _S60 = _S53.v_0 - _S59;
    }
    var t_1 : f32 = _S60 / h_0;
    var t2_0 : f32 = t_1 * t_1;
    var t3_0 : f32 = t_1 * t2_0;
    var _S61 : f32 = 3.0f * t2_0;
    return clamp((2.0f * t3_0 - _S61 + 1.0f) * _S57.y + (t3_0 - 2.0f * t2_0 + t_1) * h_0 * _S57.z + (-2.0f * t3_0 + _S61) * _S58.y + (t3_0 - t2_0) * h_0 * _S58.z, 0.0f, 1.0f);
}

fn rgb_curve_1( _S62 : vec3<f32>,  _S63 : Lookup_0,  _S64 : bool,  _S65 : Gradient_0) -> vec3<f32>
{
    if((_S63.mode_0) == u32(2))
    {
        return _S62;
    }
    if((_S63.mode_0) == u32(1))
    {
        return _S62 * vec3<f32>((curve_at_0(_S63.r_0, _S64, _S65) / _S63.r_0.v_0));
    }
    return vec3<f32>(curve_at_0(_S63.r_0, _S64, _S65), curve_at_0(_S63.g_0, _S64, _S65), curve_at_0(_S63.b_0, _S64, _S65));
}

fn pow0_0( x_4 : f32,  y_1 : f32) -> f32
{
    if((x_4 <= 0.0f))
    {
        return 0.0f;
    }
    return pow(x_4, y_1);
}

fn lab_f_0( x_5 : f32) -> f32
{
    if((x_5 > 0.0088564520701766014f))
    {
        return pow0_0(x_5, 0.3333333432674408f);
    }
    return (903.29632568359375f * x_5 + 16.0f) / 116.0f;
}

fn xyz_to_lab_d50_0( xyz_0 : vec3<f32>) -> vec3<f32>
{
    var x_6 : vec3<f32> = xyz_0 / vec3<f32>(0.96420001983642578f, 1.0f, 0.82489997148513794f);
    var _S66 : f32 = lab_f_0(x_6.y);
    return vec3<f32>(116.0f * _S66 - 16.0f, 500.0f * (lab_f_0(x_6.x) - _S66), -200.0f * (lab_f_0(x_6.z) - _S66));
}

fn on_axis_0( _S67 : f32) -> f32
{
    if((params_0.rgb_curve_0.compensate_0) == u32(0))
    {
        return _S67;
    }
    return xyz_to_lab_d50_0(vec3<f32>(0.0f, _S67 / params_0.rgb_curve_0.white_0, 0.0f)).x / 100.0f;
}

fn histogram_bin_0( _S68 : f32) -> u32
{
    return min(u32(clamp(on_axis_0(_S68) * 256.0f, 0.0f, 255.0f)), u32(255));
}

fn count_histograms_0( group_0 : vec3<u32>,  local_0 : vec3<u32>,  index_0 : u32)
{
    var h_1 : u32 = u32(0);
    loop
    {
        if((h_1 < u32(4)))
        {
        }
        else
        {
            break;
        }
        atomicStore(&(shared_counts_0[h_1 * u32(256) + index_0]), u32(0));
        h_1 = h_1 + u32(1);
    }
    workgroupBarrier();
    var _S69 : Gradient_0 = Gradient_x24init_0(0.0f, 0.0f, 0.0f, 0.0f);
    var _S70 : u32 = params_0.rgb_curve_0.input_width_0;
    var _S71 : u32 = params_0.rgb_curve_0.input_height_0;
    var _S72 : vec2<u32> = group_0.xy * vec2<u32>(u32(64)) + local_0.xy;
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
            var at_0 : vec2<u32> = _S72 + vec2<u32>(bx_0, by_0) * vec2<u32>(u32(16));
            var _S73 : u32 = at_0.x;
            var _S74 : bool;
            if((_S73 < _S70))
            {
                _S74 = ((at_0.y) < _S71);
            }
            else
            {
                _S74 = false;
            }
            if(_S74)
            {
                var rgb_1 : vec3<f32> = input_0[at_0.y * _S70 + _S73].xyz;
                var _S75 : vec3<f32> = rgb_curve_1(rgb_1, locate_pixel_0(rgb_1), false, _S69);
                var _S76 : u32 = atomicAdd(&(shared_counts_0[histogram_bin_0(_S75.x)]), u32(1));
                var _S77 : u32 = atomicAdd(&(shared_counts_0[u32(256) + histogram_bin_0(_S75.y)]), u32(1));
                var _S78 : u32 = atomicAdd(&(shared_counts_0[u32(512) + histogram_bin_0(_S75.z)]), u32(1));
                var _S79 : u32 = atomicAdd(&(shared_counts_0[u32(768) + histogram_bin_0(dot(params_0.rgb_curve_0.luminance_0.xyz, _S75))]), u32(1));
            }
            bx_0 = bx_0 + u32(1);
        }
        by_0 = by_0 + u32(1);
    }
    workgroupBarrier();
    h_1 = u32(0);
    loop
    {
        if((h_1 < u32(4)))
        {
        }
        else
        {
            break;
        }
        var bin_0 : u32 = h_1 * u32(256) + index_0;
        var count_1 : u32 = atomicLoad(&(shared_counts_0[bin_0]));
        if(count_1 != u32(0))
        {
            var _S80 : u32 = atomicAdd(&(counts_0[bin_0]), count_1);
        }
        h_1 = h_1 + u32(1);
    }
    return;
}

fn count_histograms_1( group_1 : vec3<u32>,  local_1 : vec3<u32>,  index_1 : u32)
{
    var h_2 : u32 = u32(0);
    loop
    {
        if((h_2 < u32(4)))
        {
        }
        else
        {
            break;
        }
        atomicStore(&(shared_counts_0[h_2 * u32(256) + index_1]), u32(0));
        h_2 = h_2 + u32(1);
    }
    workgroupBarrier();
    var _S81 : u32 = params_0.rgb_curve_0.input_width_0;
    var _S82 : u32 = params_0.rgb_curve_0.input_height_0;
    var _S83 : vec2<u32> = group_1.xy * vec2<u32>(u32(64)) + local_1.xy;
    var by_1 : u32 = u32(0);
    loop
    {
        if((by_1 < u32(4)))
        {
        }
        else
        {
            break;
        }
        var bx_1 : u32 = u32(0);
        loop
        {
            if((bx_1 < u32(4)))
            {
            }
            else
            {
                break;
            }
            var at_1 : vec2<u32> = _S83 + vec2<u32>(bx_1, by_1) * vec2<u32>(u32(16));
            var _S84 : u32 = at_1.x;
            var _S85 : bool;
            if((_S84 < _S81))
            {
                _S85 = ((at_1.y) < _S82);
            }
            else
            {
                _S85 = false;
            }
            if(_S85)
            {
                var rgb_2 : vec3<f32> = input_0[at_1.y * _S81 + _S84].xyz;
                var _S86 : u32 = atomicAdd(&(shared_counts_0[histogram_bin_0(rgb_2.x)]), u32(1));
                var _S87 : u32 = atomicAdd(&(shared_counts_0[u32(256) + histogram_bin_0(rgb_2.y)]), u32(1));
                var _S88 : u32 = atomicAdd(&(shared_counts_0[u32(512) + histogram_bin_0(rgb_2.z)]), u32(1));
                var _S89 : u32 = atomicAdd(&(shared_counts_0[u32(768) + histogram_bin_0(dot(params_0.rgb_curve_0.luminance_0.xyz, rgb_2))]), u32(1));
            }
            bx_1 = bx_1 + u32(1);
        }
        by_1 = by_1 + u32(1);
    }
    workgroupBarrier();
    h_2 = u32(0);
    loop
    {
        if((h_2 < u32(4)))
        {
        }
        else
        {
            break;
        }
        var bin_1 : u32 = h_2 * u32(256) + index_1;
        var count_2 : u32 = atomicLoad(&(shared_counts_0[bin_1]));
        if(count_2 != u32(0))
        {
            var _S90 : u32 = atomicAdd(&(counts_0[bin_1]), count_2);
        }
        h_2 = h_2 + u32(1);
    }
    return;
}

fn _d_exp2_1( dpx_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S91 : f32 = exp2(dpx_4.primal_0);
    var _S92 : DiffPair_float_0 = DiffPair_float_0( _S91, _S91 * 0.69314718246459961f * dpx_4.differential_0 );
    return _S92;
}

fn _d_clamp_1( dpx_5 : DiffPair_float_0,  dpMin_1 : DiffPair_float_0,  dpMax_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S93 : f32 = clamp(dpx_5.primal_0, dpMin_1.primal_0, dpMax_1.primal_0);
    var _S94 : bool;
    if(((dpx_5.primal_0) >= (dpMin_1.primal_0)))
    {
        _S94 = ((dpx_5.primal_0) <= (dpMax_1.primal_0));
    }
    else
    {
        _S94 = false;
    }
    var _S95 : f32;
    if(_S94)
    {
        _S95 = dpx_5.differential_0;
    }
    else
    {
        if(((dpx_5.primal_0) < (dpMin_1.primal_0)))
        {
            _S95 = dpMin_1.differential_0;
        }
        else
        {
            _S95 = dpMax_1.differential_0;
        }
    }
    var _S96 : DiffPair_float_0 = DiffPair_float_0( _S93, _S95 );
    return _S96;
}

fn _d_log2_1( dpx_6 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S97 : DiffPair_float_0 = DiffPair_float_0( log2(dpx_6.primal_0), 1.0f / (dpx_6.primal_0 * 0.69314718246459961f) * dpx_6.differential_0 );
    return _S97;
}

fn _d_max_1( dpx_7 : DiffPair_float_0,  dpy_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S98 : f32 = max(dpx_7.primal_0, dpy_1.primal_0);
    var _S99 : f32;
    if(((dpx_7.primal_0) > (dpy_1.primal_0)))
    {
        _S99 = dpx_7.differential_0;
    }
    else
    {
        if(((dpx_7.primal_0) < (dpy_1.primal_0)))
        {
            _S99 = dpy_1.differential_0;
        }
        else
        {
            _S99 = 0.5f * (dpx_7.differential_0 + dpy_1.differential_0);
        }
    }
    var _S100 : DiffPair_float_0 = DiffPair_float_0( _S98, _S99 );
    return _S100;
}

fn Gradient_x24_syn_dadd_0( SLANG_anonymous_0_0 : Gradient_0,  SLANG_anonymous_1_0 : Gradient_0) -> Gradient_0
{
    var result_0 : Gradient_0;
    result_0.s0_0 = SLANG_anonymous_0_0.s0_0 + SLANG_anonymous_1_0.s0_0;
    result_0.s1_0 = SLANG_anonymous_0_0.s1_0 + SLANG_anonymous_1_0.s1_0;
    result_0.s2_0 = SLANG_anonymous_0_0.s2_0 + SLANG_anonymous_1_0.s2_0;
    result_0.s3_0 = SLANG_anonymous_0_0.s3_0 + SLANG_anonymous_1_0.s3_0;
    return result_0;
}

fn Gradient_x24_syn_dzero_0() -> Gradient_0
{
    var result_1 : Gradient_0;
    result_1.s0_0 = 0.0f;
    result_1.s1_0 = 0.0f;
    result_1.s2_0 = 0.0f;
    result_1.s3_0 = 0.0f;
    return result_1;
}

struct Tuple_4
{
     value0_4 : f32,
};

struct RgbCurveParams_0
{
     luminance_0 : vec4<f32>,
     count_0 : vec4<u32>,
     end_value_0 : vec4<f32>,
     end_power_0 : vec4<f32>,
     autoscale_0 : u32,
     preserve_colors_0 : u32,
     pad0_0 : u32,
     pad1_0 : u32,
     gradient_curve_0 : vec4<u32>,
     gradient_node_0 : vec4<u32>,
     gradient_kind_0 : vec4<u32>,
     input_width_0 : u32,
     input_height_0 : u32,
     compensate_0 : u32,
     white_0 : f32,
};

fn s_apply_slotted_0( _S101 : f32,  curve_1 : u32,  node_0 : u32,  kind_0 : u32,  p_0 : RgbCurveParams_0,  slots_0 : bool,  _S102 : Gradient_0) -> Tuple_4
{
    var _S103 : f32;
    if(!!slots_0)
    {
        var _S104 : bool;
        if((p_0.gradient_curve_0.x) == curve_1)
        {
            _S104 = (p_0.gradient_node_0.x) == node_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S104 = (p_0.gradient_kind_0.x) == kind_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S103 = _S102.s0_0;
        }
        else
        {
            _S103 = _S101;
        }
        if((p_0.gradient_curve_0.y) == curve_1)
        {
            _S104 = (p_0.gradient_node_0.y) == node_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S104 = (p_0.gradient_kind_0.y) == kind_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S103 = _S102.s1_0;
        }
        if((p_0.gradient_curve_0.z) == curve_1)
        {
            _S104 = (p_0.gradient_node_0.z) == node_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S104 = (p_0.gradient_kind_0.z) == kind_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S103 = _S102.s2_0;
        }
        if((p_0.gradient_curve_0.w) == curve_1)
        {
            _S104 = (p_0.gradient_node_0.w) == node_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S104 = (p_0.gradient_kind_0.w) == kind_0;
        }
        else
        {
            _S104 = false;
        }
        if(_S104)
        {
            _S103 = _S102.s3_0;
        }
    }
    else
    {
        _S103 = _S101;
    }
    var _S105 : Tuple_4;
    _S105.value0_4 = _S103;
    return _S105;
}

struct s_paramCtx_s_bwdCallableCtx_slotted_0
{
     value0_5 : u32,
     value1_0 : u32,
     value2_0 : u32,
     value3_0 : RgbCurveParams_0,
     value4_0 : bool,
};

struct s_bwdCallableCtx_slotted_0
{
     value0_6 : s_paramCtx_s_bwdCallableCtx_slotted_0,
};

fn s_bwdProp_slotted_0( _S106 : s_bwdCallableCtx_slotted_0,  _S107 : ptr<function, f32>,  _S108 : ptr<function, Gradient_0>,  _S109 : f32)
{
    var _S110 : bool = !_S106.value0_6.value4_0;
    var _S111 : bool = !_S110;
    var _S112 : bool;
    var _S113 : bool;
    var _S114 : bool;
    var _S115 : bool;
    if(_S111)
    {
        if((_S106.value0_6.value3_0.gradient_curve_0.x) == (_S106.value0_6.value0_5))
        {
            _S112 = (_S106.value0_6.value3_0.gradient_node_0.x) == (_S106.value0_6.value1_0);
        }
        else
        {
            _S112 = false;
        }
        if(_S112)
        {
            _S112 = (_S106.value0_6.value3_0.gradient_kind_0.x) == (_S106.value0_6.value2_0);
        }
        else
        {
            _S112 = false;
        }
        if((_S106.value0_6.value3_0.gradient_curve_0.y) == (_S106.value0_6.value0_5))
        {
            _S113 = (_S106.value0_6.value3_0.gradient_node_0.y) == (_S106.value0_6.value1_0);
        }
        else
        {
            _S113 = false;
        }
        if(_S113)
        {
            _S113 = (_S106.value0_6.value3_0.gradient_kind_0.y) == (_S106.value0_6.value2_0);
        }
        else
        {
            _S113 = false;
        }
        if((_S106.value0_6.value3_0.gradient_curve_0.z) == (_S106.value0_6.value0_5))
        {
            _S114 = (_S106.value0_6.value3_0.gradient_node_0.z) == (_S106.value0_6.value1_0);
        }
        else
        {
            _S114 = false;
        }
        if(_S114)
        {
            _S114 = (_S106.value0_6.value3_0.gradient_kind_0.z) == (_S106.value0_6.value2_0);
        }
        else
        {
            _S114 = false;
        }
        if((_S106.value0_6.value3_0.gradient_curve_0.w) == (_S106.value0_6.value0_5))
        {
            _S115 = (_S106.value0_6.value3_0.gradient_node_0.w) == (_S106.value0_6.value1_0);
        }
        else
        {
            _S115 = false;
        }
        if(_S115)
        {
            _S115 = (_S106.value0_6.value3_0.gradient_kind_0.w) == (_S106.value0_6.value2_0);
        }
        else
        {
            _S115 = false;
        }
        var _S116 : bool = _S112;
        var _S117 : bool = _S113;
        _S112 = _S115;
        _S113 = _S114;
        _S114 = _S117;
        _S115 = _S116;
    }
    else
    {
        _S112 = false;
        _S113 = false;
        _S114 = false;
        _S115 = false;
    }
    var _S118 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S119 : f32;
    var _S120 : f32;
    var _S121 : Gradient_0;
    if(_S111)
    {
        if(_S112)
        {
            var _S122 : Gradient_0 = _S118;
            _S122.s3_0 = _S109;
            var _S123 : Gradient_0 = Gradient_x24_syn_dadd_0(_S118, _S122);
            _S119 = 0.0f;
            _S121 = _S123;
        }
        else
        {
            _S119 = _S109;
            _S121 = _S118;
        }
        if(_S113)
        {
            var _S124 : Gradient_0 = _S118;
            _S124.s2_0 = _S119;
            var _S125 : Gradient_0 = Gradient_x24_syn_dadd_0(_S121, _S124);
            _S119 = 0.0f;
            _S121 = _S125;
        }
        if(_S114)
        {
            var _S126 : Gradient_0 = _S118;
            _S126.s1_0 = _S119;
            var _S127 : Gradient_0 = Gradient_x24_syn_dadd_0(_S121, _S126);
            _S119 = 0.0f;
            _S121 = _S127;
        }
        if(_S115)
        {
            var _S128 : Gradient_0 = _S118;
            _S128.s0_0 = _S119;
            var _S129 : Gradient_0 = Gradient_x24_syn_dadd_0(_S121, _S128);
            _S119 = 0.0f;
            _S121 = _S129;
        }
        var _S130 : f32 = _S119;
        _S119 = 0.0f;
        _S120 = _S130;
    }
    else
    {
        _S119 = _S109;
        _S120 = 0.0f;
        _S121 = _S118;
    }
    if(_S110)
    {
        _S119 = _S119 + _S120;
    }
    else
    {
        _S119 = _S120;
    }
    (*_S107) = _S119;
    (*_S108) = _S121;
    return;
}

struct s_paramCtx_s_bwdCallableCtx_knot_0
{
     value0_7 : u32,
     value1_1 : u32,
     value2_1 : RgbCurveParams_0,
     value3_1 : bool,
};

struct s_bwdCallableCtx_knot_0
{
     value0_8 : s_paramCtx_s_bwdCallableCtx_knot_0,
};

fn s_bwdProp_knot_0( _S131 : s_bwdCallableCtx_knot_0,  _S132 : ptr<function, Gradient_0>,  _S133 : vec3<f32>)
{
    var _S134 : s_paramCtx_s_bwdCallableCtx_slotted_0;
    _S134.value0_5 = _S131.value0_8.value0_7;
    _S134.value1_0 = _S131.value0_8.value1_1;
    _S134.value2_0 = u32(0);
    _S134.value3_0 = _S131.value0_8.value2_1;
    _S134.value4_0 = _S131.value0_8.value3_1;
    var _S135 : s_bwdCallableCtx_slotted_0 = s_bwdCallableCtx_slotted_0( _S134 );
    var _S136 : s_paramCtx_s_bwdCallableCtx_slotted_0;
    _S136.value0_5 = _S131.value0_8.value0_7;
    _S136.value1_0 = _S131.value0_8.value1_1;
    _S136.value2_0 = u32(1);
    _S136.value3_0 = _S131.value0_8.value2_1;
    _S136.value4_0 = _S131.value0_8.value3_1;
    var _S137 : s_bwdCallableCtx_slotted_0 = s_bwdCallableCtx_slotted_0( _S136 );
    var _S138 : s_paramCtx_s_bwdCallableCtx_slotted_0;
    _S138.value0_5 = _S131.value0_8.value0_7;
    _S138.value1_0 = _S131.value0_8.value1_1;
    _S138.value2_0 = u32(2);
    _S138.value3_0 = _S131.value0_8.value2_1;
    _S138.value4_0 = _S131.value0_8.value3_1;
    var _S139 : s_bwdCallableCtx_slotted_0 = s_bwdCallableCtx_slotted_0( _S138 );
    var _S140 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S141 : f32 = 0.0f;
    var _S142 : Gradient_0;
    _S142.s0_0 = 0.0f;
    _S142.s1_0 = 0.0f;
    _S142.s2_0 = 0.0f;
    _S142.s3_0 = 0.0f;
    s_bwdProp_slotted_0(_S139, &(_S141), &(_S142), _S133[i32(2)]);
    var _S143 : f32 = 0.0f;
    var _S144 : Gradient_0;
    _S144.s0_0 = 0.0f;
    _S144.s1_0 = 0.0f;
    _S144.s2_0 = 0.0f;
    _S144.s3_0 = 0.0f;
    s_bwdProp_slotted_0(_S137, &(_S143), &(_S144), _S133[i32(1)]);
    var _S145 : f32 = 0.0f;
    var _S146 : Gradient_0;
    _S146.s0_0 = 0.0f;
    _S146.s1_0 = 0.0f;
    _S146.s2_0 = 0.0f;
    _S146.s3_0 = 0.0f;
    s_bwdProp_slotted_0(_S135, &(_S145), &(_S146), _S133[i32(0)]);
    (*_S132) = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S142, _S144), _S146), _S140);
    return;
}

struct s_paramCtx_s_bwdCallableCtx_curve_at_0
{
     value0_9 : Point_0,
     value1_2 : RgbCurveParams_0,
     value2_2 : bool,
     value3_2 : Gradient_0,
};

struct s_minCtx_s_bwdCallableCtx_curve_at_0
{
     value0_10 : vec3<f32>,
     value2_3 : vec3<f32>,
     value4_1 : vec3<f32>,
};

struct s_bwdCallableCtx_curve_at_0
{
     value0_11 : s_paramCtx_s_bwdCallableCtx_curve_at_0,
     value1_3 : s_minCtx_s_bwdCallableCtx_curve_at_0,
};

fn s_bwdProp_curve_at_0( _S147 : s_bwdCallableCtx_curve_at_0,  _S148 : ptr<function, Gradient_0>,  _S149 : f32)
{
    var _S150 : vec4<f32> = vec4<f32>(0.0f);
    var _S151 : vec4<u32> = vec4<u32>(u32(0));
    var _S152 : RgbCurveParams_0 = RgbCurveParams_0( _S150, _S151, _S150, _S150, u32(0), u32(0), u32(0), u32(0), _S151, _S151, _S151, u32(0), u32(0), u32(0), 0.0f );
    var _S153 : s_paramCtx_s_bwdCallableCtx_knot_0 = s_paramCtx_s_bwdCallableCtx_knot_0( u32(0), u32(0), _S152, false );
    var _S154 : s_paramCtx_s_bwdCallableCtx_slotted_0 = s_paramCtx_s_bwdCallableCtx_slotted_0( u32(0), u32(0), u32(0), _S152, false );
    var _S155 : bool = (_S147.value0_11.value0_9.above_0) != u32(0);
    var _S156 : f32;
    var _S157 : f32;
    var _S158 : f32;
    var _S159 : f32;
    var _S160 : f32;
    var _S161 : s_bwdCallableCtx_exp2_0;
    var _S162 : s_bwdCallableCtx_clamp_0;
    var _S163 : s_bwdCallableCtx_max_0;
    var _S164 : s_bwdCallableCtx_max_0;
    var _S165 : s_bwdCallableCtx_max_0;
    var _S166 : s_bwdCallableCtx_log2_0;
    var _S167 : s_bwdCallableCtx_log2_0;
    var _S168 : s_bwdCallableCtx_slotted_0;
    var _S169 : s_bwdCallableCtx_slotted_0;
    var _S170 : s_bwdCallableCtx_knot_0;
    if(_S155)
    {
        var _S171 : u32 = _S147.value0_11.value1_2.count_0[_S147.value0_11.value0_9.curve_0] - u32(1);
        var _S172 : s_paramCtx_s_bwdCallableCtx_knot_0;
        _S172.value0_7 = _S147.value0_11.value0_9.curve_0;
        _S172.value1_1 = _S171;
        _S172.value2_1 = _S147.value0_11.value1_2;
        _S172.value3_1 = _S147.value0_11.value2_2;
        var x_last_1 : f32 = _S147.value1_3.value0_10.x;
        var _S173 : Tuple_4 = s_apply_slotted_0(_S147.value0_11.value1_2.end_value_0[_S147.value0_11.value0_9.curve_0], _S147.value0_11.value0_9.curve_0, u32(0), u32(3), _S147.value0_11.value1_2, _S147.value0_11.value2_2, _S147.value0_11.value3_2);
        var _S174 : s_paramCtx_s_bwdCallableCtx_slotted_0;
        _S174.value0_5 = _S147.value0_11.value0_9.curve_0;
        _S174.value1_0 = u32(0);
        _S174.value2_0 = u32(3);
        _S174.value3_0 = _S147.value0_11.value1_2;
        _S174.value4_0 = _S147.value0_11.value2_2;
        var _S175 : Tuple_4 = s_apply_slotted_0(_S147.value0_11.value1_2.end_power_0[_S147.value0_11.value0_9.curve_0], _S147.value0_11.value0_9.curve_0, u32(0), u32(4), _S147.value0_11.value1_2, _S147.value0_11.value2_2, _S147.value0_11.value3_2);
        var _S176 : s_paramCtx_s_bwdCallableCtx_slotted_0;
        _S176.value0_5 = _S147.value0_11.value0_9.curve_0;
        _S176.value1_0 = u32(0);
        _S176.value2_0 = u32(4);
        _S176.value3_0 = _S147.value0_11.value1_2;
        _S176.value4_0 = _S147.value0_11.value2_2;
        var _S177 : Tuple_3 = s_apply_max_0(_S147.value0_11.value0_9.v_0, x_last_1);
        var _S178 : s_bwdCallableCtx_max_0;
        _S178._S22 = _S147.value0_11.value0_9.v_0;
        _S178._S23 = x_last_1;
        var _S179 : Tuple_2 = s_apply_log2_0(_S177.value0_3);
        var _S180 : s_bwdCallableCtx_log2_0;
        _S180._S18 = _S177.value0_3;
        var _S181 : Tuple_2 = s_apply_log2_0(x_last_1);
        var _S182 : s_bwdCallableCtx_log2_0;
        _S182._S18 = x_last_1;
        var _S183 : f32 = _S179.value0_2 - _S181.value0_2;
        var _S184 : Tuple_3 = s_apply_max_0(_S183, 0.0f);
        var _S185 : s_bwdCallableCtx_max_0;
        _S185._S22 = _S183;
        _S185._S23 = 0.0f;
        var _S186 : Tuple_3 = s_apply_max_0(_S184.value0_3, 9.99999968265522539e-21f);
        var _S187 : s_bwdCallableCtx_max_0;
        _S187._S22 = _S184.value0_3;
        _S187._S23 = 9.99999968265522539e-21f;
        var limit_1 : f32 = 64.0f / _S186.value0_3;
        var _S188 : f32 = _S186.value0_3 * _S186.value0_3;
        var _S189 : f32 = - limit_1;
        var _S190 : Tuple_1 = s_apply_clamp_0(_S175.value0_4, _S189, limit_1);
        var _S191 : s_bwdCallableCtx_clamp_0;
        _S191._S6 = _S175.value0_4;
        _S191._S7 = _S189;
        _S191._S8 = limit_1;
        var _S192 : f32 = _S190.value0_1 * _S184.value0_3;
        var _S193 : Tuple_0 = s_apply_exp2_0(_S192);
        var _S194 : s_bwdCallableCtx_exp2_0;
        _S194._S2 = _S192;
        _S156 = _S173.value0_4;
        _S157 = _S193.value0_0;
        _S161 = _S194;
        _S158 = _S190.value0_1;
        _S159 = _S184.value0_3;
        _S162 = _S191;
        _S160 = _S188;
        _S163 = _S187;
        _S164 = _S185;
        _S166 = _S182;
        _S167 = _S180;
        _S165 = _S178;
        _S168.value0_6 = _S176;
        _S169.value0_6 = _S174;
        _S170.value0_8 = _S172;
    }
    else
    {
        _S156 = 0.0f;
        _S157 = 0.0f;
        _S161._S2 = 0.0f;
        _S158 = 0.0f;
        _S159 = 0.0f;
        _S162._S6 = 0.0f;
        _S162._S7 = 0.0f;
        _S162._S8 = 0.0f;
        _S160 = 0.0f;
        _S163._S22 = 0.0f;
        _S163._S23 = 0.0f;
        _S164._S22 = 0.0f;
        _S164._S23 = 0.0f;
        _S166._S18 = 0.0f;
        _S167._S18 = 0.0f;
        _S165._S22 = 0.0f;
        _S165._S23 = 0.0f;
        _S168.value0_6 = _S154;
        _S169.value0_6 = _S154;
        _S170.value0_8 = _S153;
    }
    var _S195 : bool = !_S155;
    var _S196 : f32;
    var _S197 : f32;
    var _S198 : f32;
    var _S199 : f32;
    var _S200 : f32;
    var _S201 : f32;
    var _S202 : f32;
    var _S203 : f32;
    var _S204 : f32;
    var _S205 : f32;
    var _S206 : f32;
    var _S207 : f32;
    var _S208 : f32;
    var _S209 : f32;
    var _S210 : f32;
    var _S211 : s_bwdCallableCtx_clamp_0;
    var _S212 : s_bwdCallableCtx_knot_0;
    var _S213 : s_bwdCallableCtx_knot_0;
    var _S214 : bool;
    if(_S195)
    {
        var _S215 : s_paramCtx_s_bwdCallableCtx_knot_0;
        _S215.value0_7 = _S147.value0_11.value0_9.curve_0;
        _S215.value1_1 = _S147.value0_11.value0_9.segment_0;
        _S215.value2_1 = _S147.value0_11.value1_2;
        _S215.value3_1 = _S147.value0_11.value2_2;
        var _S216 : s_paramCtx_s_bwdCallableCtx_knot_0 = _S215;
        var _S217 : u32 = _S147.value0_11.value0_9.segment_0 + u32(1);
        var _S218 : s_paramCtx_s_bwdCallableCtx_knot_0;
        _S218.value0_7 = _S147.value0_11.value0_9.curve_0;
        _S218.value1_1 = _S217;
        _S218.value2_1 = _S147.value0_11.value1_2;
        _S218.value3_1 = _S147.value0_11.value2_2;
        var _S219 : s_paramCtx_s_bwdCallableCtx_knot_0 = _S218;
        var _S220 : f32 = _S147.value1_3.value2_3.x;
        var h_3 : f32 = _S147.value1_3.value4_1.x - _S220;
        var _S221 : bool = (_S147.value0_11.value0_9.below_0) != u32(0);
        if(_S221)
        {
            _S196 = 0.0f;
        }
        else
        {
            _S196 = _S147.value0_11.value0_9.v_0 - _S220;
        }
        var t_2 : f32 = _S196 / h_3;
        var _S222 : f32 = h_3 * h_3;
        var t2_1 : f32 = t_2 * t_2;
        var t3_1 : f32 = t_2 * t2_1;
        var _S223 : f32 = 3.0f * t2_1;
        var _S224 : f32 = 2.0f * t3_1 - _S223 + 1.0f;
        var _S225 : f32 = _S147.value1_3.value2_3.y;
        var _S226 : f32 = t3_1 - 2.0f * t2_1 + t_2;
        var _S227 : f32 = _S226 * h_3;
        var _S228 : f32 = _S147.value1_3.value2_3.z;
        var _S229 : f32 = -2.0f * t3_1 + _S223;
        var _S230 : f32 = _S147.value1_3.value4_1.y;
        var _S231 : f32 = t3_1 - t2_1;
        var _S232 : f32 = _S231 * h_3;
        var _S233 : f32 = _S147.value1_3.value4_1.z;
        var _S234 : s_bwdCallableCtx_clamp_0;
        _S234._S6 = _S224 * _S225 + _S227 * _S228 + _S229 * _S230 + _S232 * _S233;
        _S234._S7 = 0.0f;
        _S234._S8 = 1.0f;
        var _S235 : f32 = _S196;
        _S211 = _S234;
        _S196 = _S232;
        _S197 = _S233;
        _S198 = _S231;
        _S199 = h_3;
        _S200 = _S229;
        _S201 = _S230;
        _S202 = _S227;
        _S203 = _S228;
        _S204 = _S226;
        _S205 = _S224;
        _S206 = _S225;
        _S207 = t_2;
        _S208 = t2_1;
        _S209 = _S222;
        _S210 = _S235;
        _S214 = _S221;
        _S212.value0_8 = _S219;
        _S213.value0_8 = _S216;
    }
    else
    {
        _S211._S6 = 0.0f;
        _S211._S7 = 0.0f;
        _S211._S8 = 0.0f;
        _S196 = 0.0f;
        _S197 = 0.0f;
        _S198 = 0.0f;
        _S199 = 0.0f;
        _S200 = 0.0f;
        _S201 = 0.0f;
        _S202 = 0.0f;
        _S203 = 0.0f;
        _S204 = 0.0f;
        _S205 = 0.0f;
        _S206 = 0.0f;
        _S207 = 0.0f;
        _S208 = 0.0f;
        _S209 = 0.0f;
        _S210 = 0.0f;
        _S214 = false;
        _S212.value0_8 = _S153;
        _S213.value0_8 = _S153;
    }
    var _S236 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S237 : Gradient_0;
    if(_S195)
    {
        var _S238 : f32 = 0.0f;
        var _S239 : f32 = 0.0f;
        var _S240 : f32 = 0.0f;
        s_bwdProp_clamp_0(_S211, &(_S238), &(_S239), &(_S240), _S149);
        var _S241 : f32 = _S197 * _S238;
        var _S242 : f32 = _S199 * _S241;
        var _S243 : f32 = _S201 * _S238;
        var _S244 : f32 = _S203 * _S238;
        var _S245 : f32 = _S199 * _S244;
        var _S246 : f32 = _S206 * _S238;
        var _S247 : f32 = _S242 + -2.0f * _S243 + _S245 + 2.0f * _S246;
        var _S248 : f32 = _S207 * (- _S242 + 2.0f * - _S245 + 3.0f * (_S243 + - _S246) + _S207 * _S247);
        var _S249 : f32 = (_S245 + _S208 * _S247 + _S248 + _S248) / _S209;
        var _S250 : f32 = _S199 * _S249;
        var _S251 : vec3<f32> = vec3<f32>(0.0f, _S205 * _S238, _S202 * _S238);
        var _S252 : vec3<f32> = vec3<f32>(0.0f, _S200 * _S238, _S196 * _S238);
        var _S253 : f32 = _S198 * _S241 + _S204 * _S244 + _S210 * - _S249;
        if(_S214)
        {
            _S196 = 0.0f;
        }
        else
        {
            _S196 = - _S250;
        }
        var _S254 : f32 = - _S253 + _S196;
        var _S255 : vec3<f32> = _S252 + vec3<f32>(_S253, 0.0f, 0.0f);
        var _S256 : Gradient_0;
        _S256.s0_0 = 0.0f;
        _S256.s1_0 = 0.0f;
        _S256.s2_0 = 0.0f;
        _S256.s3_0 = 0.0f;
        s_bwdProp_knot_0(_S212, &(_S256), _S255);
        var _S257 : vec3<f32> = _S251 + vec3<f32>(_S254, 0.0f, 0.0f);
        var _S258 : Gradient_0;
        _S258.s0_0 = 0.0f;
        _S258.s1_0 = 0.0f;
        _S258.s2_0 = 0.0f;
        _S258.s3_0 = 0.0f;
        s_bwdProp_knot_0(_S213, &(_S258), _S257);
        var _S259 : Gradient_0 = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S256, _S258), _S236);
        _S196 = 0.0f;
        _S237 = _S259;
    }
    else
    {
        _S196 = _S149;
        _S237 = _S236;
    }
    if(_S155)
    {
        var _S260 : f32 = _S156 * _S196;
        var _S261 : f32 = _S157 * _S196;
        var _S262 : f32 = 0.0f;
        s_bwdProp_exp2_0(_S161, &(_S262), _S260);
        var _S263 : f32 = _S158 * _S262;
        var _S264 : f32 = _S159 * _S262;
        var _S265 : f32 = 0.0f;
        var _S266 : f32 = 0.0f;
        var _S267 : f32 = 0.0f;
        s_bwdProp_clamp_0(_S162, &(_S265), &(_S266), &(_S267), _S264);
        var _S268 : f32 = 64.0f * - ((_S267 + - _S266) / _S160);
        var _S269 : f32 = 0.0f;
        var _S270 : f32 = 0.0f;
        s_bwdProp_max_0(_S163, &(_S269), &(_S270), _S268);
        var _S271 : f32 = _S263 + _S269;
        var _S272 : f32 = 0.0f;
        var _S273 : f32 = 0.0f;
        s_bwdProp_max_0(_S164, &(_S272), &(_S273), _S271);
        var _S274 : f32 = - _S272;
        var _S275 : f32 = 0.0f;
        s_bwdProp_log2_0(_S166, &(_S275), _S274);
        var _S276 : f32 = 0.0f;
        s_bwdProp_log2_0(_S167, &(_S276), _S272);
        var _S277 : f32 = 0.0f;
        var _S278 : f32 = 0.0f;
        s_bwdProp_max_0(_S165, &(_S277), &(_S278), _S276);
        var _S279 : f32 = 0.0f;
        var _S280 : Gradient_0;
        _S280.s0_0 = 0.0f;
        _S280.s1_0 = 0.0f;
        _S280.s2_0 = 0.0f;
        _S280.s3_0 = 0.0f;
        s_bwdProp_slotted_0(_S168, &(_S279), &(_S280), _S265);
        var _S281 : f32 = 0.0f;
        var _S282 : Gradient_0;
        _S282.s0_0 = 0.0f;
        _S282.s1_0 = 0.0f;
        _S282.s2_0 = 0.0f;
        _S282.s3_0 = 0.0f;
        s_bwdProp_slotted_0(_S169, &(_S281), &(_S282), _S261);
        var _S283 : vec3<f32> = vec3<f32>(_S275 + _S278, 0.0f, 0.0f);
        var _S284 : Gradient_0;
        _S284.s0_0 = 0.0f;
        _S284.s1_0 = 0.0f;
        _S284.s2_0 = 0.0f;
        _S284.s3_0 = 0.0f;
        s_bwdProp_knot_0(_S170, &(_S284), _S283);
        _S237 = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S280, _S282), _S284), _S237);
    }
    (*_S148) = _S237;
    return;
}

struct s_paramCtx_s_bwdCallableCtx_rgb_curve_0
{
     value0_12 : vec3<f32>,
     value1_4 : Lookup_0,
     value2_4 : RgbCurveParams_0,
     value3_3 : bool,
     value4_2 : Gradient_0,
};

struct s_minCtx_s_bwdCallableCtx_rgb_curve_0
{
     value1_5 : s_minCtx_s_bwdCallableCtx_curve_at_0,
     value2_5 : s_minCtx_s_bwdCallableCtx_curve_at_0,
     value3_4 : s_minCtx_s_bwdCallableCtx_curve_at_0,
     value4_3 : s_minCtx_s_bwdCallableCtx_curve_at_0,
};

struct s_bwdCallableCtx_rgb_curve_0
{
     value0_13 : s_paramCtx_s_bwdCallableCtx_rgb_curve_0,
     value1_6 : s_minCtx_s_bwdCallableCtx_rgb_curve_0,
};

fn s_bwdProp_rgb_curve_0( _S285 : s_bwdCallableCtx_rgb_curve_0,  _S286 : ptr<function, Gradient_0>,  _S287 : vec3<f32>)
{
    var _S288 : Point_0 = Point_0( u32(0), u32(0), u32(0), u32(0), 0.0f );
    var _S289 : vec4<f32> = vec4<f32>(0.0f);
    var _S290 : vec4<u32> = vec4<u32>(u32(0));
    var _S291 : RgbCurveParams_0 = RgbCurveParams_0( _S289, _S290, _S289, _S289, u32(0), u32(0), u32(0), u32(0), _S290, _S290, _S290, u32(0), u32(0), u32(0), 0.0f );
    var _S292 : Gradient_0 = Gradient_0( 0.0f, 0.0f, 0.0f, 0.0f );
    var _S293 : s_paramCtx_s_bwdCallableCtx_curve_at_0 = s_paramCtx_s_bwdCallableCtx_curve_at_0( _S288, _S291, false, _S292 );
    var _S294 : vec3<f32> = vec3<f32>(0.0f);
    var _S295 : s_minCtx_s_bwdCallableCtx_curve_at_0 = s_minCtx_s_bwdCallableCtx_curve_at_0( _S294, _S294, _S294 );
    var _S296 : bool = !((_S285.value0_13.value1_4.mode_0) == u32(2));
    var _runFlag_0 : bool;
    var _S297 : bool;
    var _S298 : f32;
    var _S299 : s_bwdCallableCtx_curve_at_0;
    var _S300 : s_bwdCallableCtx_curve_at_0;
    var _S301 : s_bwdCallableCtx_curve_at_0;
    var _S302 : s_bwdCallableCtx_curve_at_0;
    if(_S296)
    {
        var _S303 : bool = (_S285.value0_13.value1_4.mode_0) == u32(1);
        if(_S303)
        {
            var _S304 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S304.value0_9 = _S285.value0_13.value1_4.r_0;
            _S304.value1_2 = _S285.value0_13.value2_4;
            _S304.value2_2 = _S285.value0_13.value3_3;
            _S304.value3_2 = _S285.value0_13.value4_2;
            _runFlag_0 = false;
            _S298 = _S285.value0_13.value1_4.r_0.v_0;
            _S299.value0_11 = _S304;
            _S299.value1_3 = _S285.value1_6.value1_5;
        }
        else
        {
            _runFlag_0 = _S296;
            _S298 = 0.0f;
            _S299.value0_11 = _S293;
            _S299.value1_3 = _S295;
        }
        if(_runFlag_0)
        {
            var _S305 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S305.value0_9 = _S285.value0_13.value1_4.r_0;
            _S305.value1_2 = _S285.value0_13.value2_4;
            _S305.value2_2 = _S285.value0_13.value3_3;
            _S305.value3_2 = _S285.value0_13.value4_2;
            var _S306 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S306.value0_9 = _S285.value0_13.value1_4.g_0;
            _S306.value1_2 = _S285.value0_13.value2_4;
            _S306.value2_2 = _S285.value0_13.value3_3;
            _S306.value3_2 = _S285.value0_13.value4_2;
            var _S307 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S307.value0_9 = _S285.value0_13.value1_4.b_0;
            _S307.value1_2 = _S285.value0_13.value2_4;
            _S307.value2_2 = _S285.value0_13.value3_3;
            _S307.value3_2 = _S285.value0_13.value4_2;
            _S300.value0_11 = _S307;
            _S300.value1_3 = _S285.value1_6.value4_3;
            _S301.value0_11 = _S306;
            _S301.value1_3 = _S285.value1_6.value3_4;
            _S302.value0_11 = _S305;
            _S302.value1_3 = _S285.value1_6.value2_5;
        }
        else
        {
            _S300.value0_11 = _S293;
            _S300.value1_3 = _S295;
            _S301.value0_11 = _S293;
            _S301.value1_3 = _S295;
            _S302.value0_11 = _S293;
            _S302.value1_3 = _S295;
        }
        var _S308 : s_bwdCallableCtx_curve_at_0 = _S299;
        _S299 = _S300;
        _S300 = _S301;
        _S301 = _S302;
        _S297 = _S303;
        _S302 = _S308;
    }
    else
    {
        _runFlag_0 = false;
        _S299.value0_11 = _S293;
        _S299.value1_3 = _S295;
        _S300.value0_11 = _S293;
        _S300.value1_3 = _S295;
        _S301.value0_11 = _S293;
        _S301.value1_3 = _S295;
        _S297 = false;
        _S298 = 0.0f;
        _S302.value0_11 = _S293;
        _S302.value1_3 = _S295;
    }
    var _S309 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S310 : Gradient_0;
    if(_S296)
    {
        var _S311 : vec3<f32>;
        if(_runFlag_0)
        {
            var _S312 : Gradient_0;
            _S312.s0_0 = 0.0f;
            _S312.s1_0 = 0.0f;
            _S312.s2_0 = 0.0f;
            _S312.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S299, &(_S312), _S287[i32(2)]);
            var _S313 : Gradient_0;
            _S313.s0_0 = 0.0f;
            _S313.s1_0 = 0.0f;
            _S313.s2_0 = 0.0f;
            _S313.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S300, &(_S313), _S287[i32(1)]);
            var _S314 : Gradient_0;
            _S314.s0_0 = 0.0f;
            _S314.s1_0 = 0.0f;
            _S314.s2_0 = 0.0f;
            _S314.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S301, &(_S314), _S287[i32(0)]);
            var _S315 : Gradient_0 = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S312, _S313), _S314), _S309);
            _S311 = _S294;
            _S310 = _S315;
        }
        else
        {
            _S311 = _S287;
            _S310 = _S309;
        }
        if(_S297)
        {
            var _S316 : vec3<f32> = _S285.value0_13.value0_12 * _S311;
            var _S317 : f32 = (_S316[i32(0)] + _S316[i32(1)] + _S316[i32(2)]) / _S298;
            var _S318 : Gradient_0;
            _S318.s0_0 = 0.0f;
            _S318.s1_0 = 0.0f;
            _S318.s2_0 = 0.0f;
            _S318.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S302, &(_S318), _S317);
            _S310 = Gradient_x24_syn_dadd_0(_S318, _S310);
        }
    }
    else
    {
        _S310 = _S309;
    }
    (*_S286) = _S310;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S319 : u32 = id_0.x;
    var _S320 : bool;
    if((_S319 >= (params_0.pass_0.width_0)))
    {
        _S320 = true;
    }
    else
    {
        _S320 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S320)
    {
        return;
    }
    var i_0 : u32 = id_0.y * params_0.pass_0.width_0 + _S319;
    var _S321 : Gradient_0 = Gradient_x24init_0(0.0f, 0.0f, 0.0f, 0.0f);
    var pixel_0 : vec4<f32> = input_0[i_0];
    var rgb_3 : vec3<f32> = pixel_0.xyz;
    var k_1 : u32 = u32(0);
    loop
    {
        if((k_1 < (params_0.pass_0.repeat_0)))
        {
        }
        else
        {
            break;
        }
        var _S322 : vec3<f32> = rgb_curve_1(rgb_3, locate_pixel_0(rgb_3), false, _S321);
        var _S323 : u32 = k_1 + u32(1);
        rgb_3 = _S322;
        k_1 = _S323;
    }
    output_0[i_0] = vec4<f32>(rgb_3, pixel_0.w);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn input_histogram(@builtin(workgroup_id) group_2 : vec3<u32>, @builtin(local_invocation_id) local_2 : vec3<u32>, @builtin(local_invocation_index) index_2 : u32)
{
    count_histograms_1(group_2, local_2, index_2);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn output_histogram(@builtin(workgroup_id) group_3 : vec3<u32>, @builtin(local_invocation_id) local_3 : vec3<u32>, @builtin(local_invocation_index) index_3 : u32)
{
    count_histograms_0(group_3, local_3, index_3);
    return;
}

fn slot_value_0( _S324 : u32,  _S325 : u32,  _S326 : u32) -> f32
{
    if(_S326 == u32(3))
    {
        return params_0.rgb_curve_0.end_value_0[_S324];
    }
    if(_S326 == u32(4))
    {
        return params_0.rgb_curve_0.end_power_0[_S324];
    }
    var knot_1 : vec4<f32> = knots_0[_S324 * u32(20) + _S325];
    var _S327 : f32;
    if(_S326 == u32(0))
    {
        _S327 = knot_1.x;
    }
    else
    {
        if(_S326 == u32(1))
        {
            _S327 = knot_1.y;
        }
        else
        {
            _S327 = knot_1.z;
        }
    }
    return _S327;
}

fn gradient_0() -> Gradient_0
{
    var g_1 : Gradient_0;
    g_1.s0_0 = slot_value_0(params_0.rgb_curve_0.gradient_curve_0.x, params_0.rgb_curve_0.gradient_node_0.x, params_0.rgb_curve_0.gradient_kind_0.x);
    g_1.s1_0 = slot_value_0(params_0.rgb_curve_0.gradient_curve_0.y, params_0.rgb_curve_0.gradient_node_0.y, params_0.rgb_curve_0.gradient_kind_0.y);
    g_1.s2_0 = slot_value_0(params_0.rgb_curve_0.gradient_curve_0.z, params_0.rgb_curve_0.gradient_node_0.z, params_0.rgb_curve_0.gradient_kind_0.z);
    g_1.s3_0 = slot_value_0(params_0.rgb_curve_0.gradient_curve_0.w, params_0.rgb_curve_0.gradient_node_0.w, params_0.rgb_curve_0.gradient_kind_0.w);
    return g_1;
}

struct DiffPair_Gradient_0
{
     primal_0 : Gradient_0,
     differential_0 : Gradient_0,
};

struct Tuple_5
{
     value0_14 : vec3<f32>,
     value1_7 : s_minCtx_s_bwdCallableCtx_rgb_curve_0,
};

struct Tuple_6
{
     value0_15 : f32,
     value1_8 : s_minCtx_s_bwdCallableCtx_curve_at_0,
};

struct Tuple_7
{
     value0_16 : vec3<f32>,
};

fn s_apply_slotted_1( _S328 : f32,  _S329 : u32,  _S330 : u32,  _S331 : u32,  _S332 : bool,  _S333 : Gradient_0) -> Tuple_4
{
    var _S334 : f32;
    if(!!_S332)
    {
        var _S335 : vec4<u32> = params_0.rgb_curve_0.gradient_curve_0;
        var _S336 : bool;
        if((params_0.rgb_curve_0.gradient_curve_0.x) == _S329)
        {
            _S336 = (params_0.rgb_curve_0.gradient_node_0.x) == _S330;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S336 = (params_0.rgb_curve_0.gradient_kind_0.x) == _S331;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S334 = _S333.s0_0;
        }
        else
        {
            _S334 = _S328;
        }
        if((_S335.y) == _S329)
        {
            _S336 = (params_0.rgb_curve_0.gradient_node_0.y) == _S330;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S336 = (params_0.rgb_curve_0.gradient_kind_0.y) == _S331;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S334 = _S333.s1_0;
        }
        if((_S335.z) == _S329)
        {
            _S336 = (params_0.rgb_curve_0.gradient_node_0.z) == _S330;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S336 = (params_0.rgb_curve_0.gradient_kind_0.z) == _S331;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S334 = _S333.s2_0;
        }
        if((_S335.w) == _S329)
        {
            _S336 = (params_0.rgb_curve_0.gradient_node_0.w) == _S330;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S336 = (params_0.rgb_curve_0.gradient_kind_0.w) == _S331;
        }
        else
        {
            _S336 = false;
        }
        if(_S336)
        {
            _S334 = _S333.s3_0;
        }
    }
    else
    {
        _S334 = _S328;
    }
    var _S337 : Tuple_4;
    _S337.value0_4 = _S334;
    return _S337;
}

fn s_apply_knot_0( _S338 : u32,  _S339 : u32,  _S340 : bool,  _S341 : Gradient_0) -> Tuple_7
{
    var t_3 : vec4<f32> = knots_0[_S338 * u32(20) + _S339];
    var _S342 : Tuple_7;
    _S342.value0_16 = vec3<f32>(s_apply_slotted_1(t_3.x, _S338, _S339, u32(0), _S340, _S341).value0_4, s_apply_slotted_1(t_3.y, _S338, _S339, u32(1), _S340, _S341).value0_4, s_apply_slotted_1(t_3.z, _S338, _S339, u32(2), _S340, _S341).value0_4);
    return _S342;
}

fn s_apply_curve_at_0( _S343 : Point_0,  _S344 : bool,  _S345 : Gradient_0) -> Tuple_6
{
    var _S346 : vec3<f32> = vec3<f32>(0.0f);
    var _S347 : s_minCtx_s_bwdCallableCtx_curve_at_0;
    _S347.value0_10 = _S346;
    _S347.value2_3 = _S346;
    _S347.value4_1 = _S346;
    var _S348 : bool = (_S343.above_0) != u32(0);
    var _S349 : f32;
    if(_S348)
    {
        var _S350 : Tuple_7 = s_apply_knot_0(_S343.curve_0, params_0.rgb_curve_0.count_0[_S343.curve_0] - u32(1), _S344, _S345);
        _S347.value0_10 = _S350.value0_16;
        var x_last_2 : f32 = _S350.value0_16.x;
        var _S351 : Tuple_3 = s_apply_max_0(s_apply_log2_0(s_apply_max_0(_S343.v_0, x_last_2).value0_3).value0_2 - s_apply_log2_0(x_last_2).value0_2, 0.0f);
        var limit_2 : f32 = 64.0f / s_apply_max_0(_S351.value0_3, 9.99999968265522539e-21f).value0_3;
        _S349 = s_apply_slotted_1(params_0.rgb_curve_0.end_value_0[_S343.curve_0], _S343.curve_0, u32(0), u32(3), _S344, _S345).value0_4 * s_apply_exp2_0(s_apply_clamp_0(s_apply_slotted_1(params_0.rgb_curve_0.end_power_0[_S343.curve_0], _S343.curve_0, u32(0), u32(4), _S344, _S345).value0_4, - limit_2, limit_2).value0_1 * _S351.value0_3).value0_0;
    }
    var _S352 : bool = !_S348;
    if(_S352)
    {
        var _S353 : Tuple_7 = s_apply_knot_0(_S343.curve_0, _S343.segment_0, _S344, _S345);
        _S347.value2_3 = _S353.value0_16;
        var _S354 : Tuple_7 = s_apply_knot_0(_S343.curve_0, _S343.segment_0 + u32(1), _S344, _S345);
        _S347.value4_1 = _S354.value0_16;
        var _S355 : f32 = _S353.value0_16.x;
        var h_4 : f32 = _S354.value0_16.x - _S355;
        if((_S343.below_0) != u32(0))
        {
            _S349 = 0.0f;
        }
        else
        {
            _S349 = _S343.v_0 - _S355;
        }
        var t_4 : f32 = _S349 / h_4;
        var t2_2 : f32 = t_4 * t_4;
        var t3_2 : f32 = t_4 * t2_2;
        var _S356 : f32 = 3.0f * t2_2;
        _S349 = s_apply_clamp_0((2.0f * t3_2 - _S356 + 1.0f) * _S353.value0_16.y + (t3_2 - 2.0f * t2_2 + t_4) * h_4 * _S353.value0_16.z + (-2.0f * t3_2 + _S356) * _S354.value0_16.y + (t3_2 - t2_2) * h_4 * _S354.value0_16.z, 0.0f, 1.0f).value0_1;
    }
    var _S357 : Tuple_6;
    _S357.value0_15 = _S349;
    _S357.value1_8 = _S347;
    return _S357;
}

fn s_apply_rgb_curve_0( _S358 : vec3<f32>,  _S359 : Lookup_0,  _S360 : bool,  _S361 : Gradient_0) -> Tuple_5
{
    var _S362 : vec3<f32> = vec3<f32>(0.0f);
    var _S363 : s_minCtx_s_bwdCallableCtx_curve_at_0 = s_minCtx_s_bwdCallableCtx_curve_at_0( _S362, _S362, _S362 );
    var _S364 : s_minCtx_s_bwdCallableCtx_rgb_curve_0;
    _S364.value1_5 = _S363;
    _S364.value2_5 = _S363;
    _S364.value3_4 = _S363;
    _S364.value4_3 = _S363;
    var _S365 : bool = !((_S359.mode_0) == u32(2));
    var _S366 : vec3<f32>;
    if(_S365)
    {
        var _runFlag_1 : bool;
        if((_S359.mode_0) == u32(1))
        {
            var _S367 : Tuple_6 = s_apply_curve_at_0(_S359.r_0, _S360, _S361);
            _S364.value1_5 = _S367.value1_8;
            var _S368 : vec3<f32> = _S358 * vec3<f32>((_S367.value0_15 / _S359.r_0.v_0));
            _runFlag_1 = false;
            _S366 = _S368;
        }
        else
        {
            _runFlag_1 = _S365;
            _S366 = _S358;
        }
        if(_runFlag_1)
        {
            var _S369 : Tuple_6 = s_apply_curve_at_0(_S359.r_0, _S360, _S361);
            _S364.value2_5 = _S369.value1_8;
            var _S370 : Tuple_6 = s_apply_curve_at_0(_S359.g_0, _S360, _S361);
            _S364.value3_4 = _S370.value1_8;
            var _S371 : Tuple_6 = s_apply_curve_at_0(_S359.b_0, _S360, _S361);
            _S364.value4_3 = _S371.value1_8;
            _S366 = vec3<f32>(_S369.value0_15, _S370.value0_15, _S371.value0_15);
        }
    }
    else
    {
        _S366 = _S358;
    }
    var _S372 : Tuple_5;
    _S372.value0_14 = _S366;
    _S372.value1_7 = _S364;
    return _S372;
}

fn _S373( _S374 : vec3<f32>,  _S375 : Lookup_0,  _S376 : bool,  _S377 : ptr<function, DiffPair_Gradient_0>,  _S378 : vec3<f32>)
{
    var _S379 : Tuple_5 = s_apply_rgb_curve_0(_S374, _S375, _S376, (*_S377).primal_0);
    var _S380 : s_paramCtx_s_bwdCallableCtx_rgb_curve_0;
    _S380.value0_12 = _S374;
    _S380.value1_4 = _S375;
    _S380.value2_4.luminance_0 = params_0.rgb_curve_0.luminance_0;
    _S380.value2_4.count_0 = params_0.rgb_curve_0.count_0;
    _S380.value2_4.end_value_0 = params_0.rgb_curve_0.end_value_0;
    _S380.value2_4.end_power_0 = params_0.rgb_curve_0.end_power_0;
    _S380.value2_4.autoscale_0 = params_0.rgb_curve_0.autoscale_0;
    _S380.value2_4.preserve_colors_0 = params_0.rgb_curve_0.preserve_colors_0;
    _S380.value2_4.pad0_0 = params_0.rgb_curve_0.pad0_0;
    _S380.value2_4.pad1_0 = params_0.rgb_curve_0.pad1_0;
    _S380.value2_4.gradient_curve_0 = params_0.rgb_curve_0.gradient_curve_0;
    _S380.value2_4.gradient_node_0 = params_0.rgb_curve_0.gradient_node_0;
    _S380.value2_4.gradient_kind_0 = params_0.rgb_curve_0.gradient_kind_0;
    _S380.value2_4.input_width_0 = params_0.rgb_curve_0.input_width_0;
    _S380.value2_4.input_height_0 = params_0.rgb_curve_0.input_height_0;
    _S380.value2_4.compensate_0 = params_0.rgb_curve_0.compensate_0;
    _S380.value2_4.white_0 = params_0.rgb_curve_0.white_0;
    _S380.value3_3 = _S376;
    _S380.value4_2 = (*_S377).primal_0;
    var _S381 : s_bwdCallableCtx_rgb_curve_0 = s_bwdCallableCtx_rgb_curve_0( _S380, _S379.value1_7 );
    var _S382 : Gradient_0 = (*_S377).differential_0;
    s_bwdProp_rgb_curve_0(_S381, &(_S382), _S378);
    (*_S377).differential_0 = _S382;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn rgbcurve_backward(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S383 : u32 = id_1.x;
    var _S384 : bool;
    if((_S383 >= (params_0.pass_0.width_0)))
    {
        _S384 = true;
    }
    else
    {
        _S384 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S384)
    {
        return;
    }
    var i_1 : u32 = id_1.y * params_0.pass_0.width_0 + _S383;
    var rgb_4 : vec3<f32> = input_0[i_1].xyz;
    var _S385 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var g_2 : DiffPair_Gradient_0;
    g_2.primal_0 = gradient_0();
    g_2.differential_0 = _S385;
    _S373(rgb_4, locate_pixel_0(rgb_4), true, &(g_2), derivative_in_0[i_1].xyz);
    derivative_out_0[i_1] = vec4<f32>(g_2.differential_0.s0_0, g_2.differential_0.s1_0, g_2.differential_0.s2_0, g_2.differential_0.s3_0);
    return;
}

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn s_fwd_slotted_0( _S386 : DiffPair_float_0,  _S387 : u32,  _S388 : u32,  _S389 : u32,  _S390 : bool,  _S391 : DiffPair_Gradient_0) -> DiffPair_float_0
{
    if(!_S390)
    {
        var _S392 : DiffPair_float_0 = DiffPair_float_0( _S386.primal_0, _S386.differential_0 );
        return _S392;
    }
    var _S393 : vec4<u32> = params_0.rgb_curve_0.gradient_curve_0;
    var _S394 : bool;
    if((params_0.rgb_curve_0.gradient_curve_0.x) == _S387)
    {
        _S394 = (params_0.rgb_curve_0.gradient_node_0.x) == _S388;
    }
    else
    {
        _S394 = false;
    }
    if(_S394)
    {
        _S394 = (params_0.rgb_curve_0.gradient_kind_0.x) == _S389;
    }
    else
    {
        _S394 = false;
    }
    var _S395 : f32;
    var _S396 : f32;
    if(_S394)
    {
        _S395 = _S391.primal_0.s0_0;
        _S396 = _S391.differential_0.s0_0;
    }
    else
    {
        _S395 = _S386.primal_0;
        _S396 = _S386.differential_0;
    }
    if((_S393.y) == _S387)
    {
        _S394 = (params_0.rgb_curve_0.gradient_node_0.y) == _S388;
    }
    else
    {
        _S394 = false;
    }
    if(_S394)
    {
        _S394 = (params_0.rgb_curve_0.gradient_kind_0.y) == _S389;
    }
    else
    {
        _S394 = false;
    }
    if(_S394)
    {
        _S395 = _S391.primal_0.s1_0;
        _S396 = _S391.differential_0.s1_0;
    }
    if((_S393.z) == _S387)
    {
        _S394 = (params_0.rgb_curve_0.gradient_node_0.z) == _S388;
    }
    else
    {
        _S394 = false;
    }
    if(_S394)
    {
        _S394 = (params_0.rgb_curve_0.gradient_kind_0.z) == _S389;
    }
    else
    {
        _S394 = false;
    }
    if(_S394)
    {
        _S395 = _S391.primal_0.s2_0;
        _S396 = _S391.differential_0.s2_0;
    }
    if((_S393.w) == _S387)
    {
        _S394 = (params_0.rgb_curve_0.gradient_node_0.w) == _S388;
    }
    else
    {
        _S394 = false;
    }
    if(_S394)
    {
        _S394 = (params_0.rgb_curve_0.gradient_kind_0.w) == _S389;
    }
    else
    {
        _S394 = false;
    }
    if(_S394)
    {
        _S395 = _S391.primal_0.s3_0;
        _S396 = _S391.differential_0.s3_0;
    }
    var _S397 : DiffPair_float_0 = DiffPair_float_0( _S395, _S396 );
    return _S397;
}

fn s_fwd_knot_0( _S398 : u32,  _S399 : u32,  _S400 : bool,  _S401 : DiffPair_Gradient_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var t_5 : vec4<f32> = knots_0[_S398 * u32(20) + _S399];
    var _S402 : DiffPair_float_0 = DiffPair_float_0( t_5.x, 0.0f );
    var _S403 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S401.primal_0, _S401.differential_0 );
    var _S404 : DiffPair_float_0 = s_fwd_slotted_0(_S402, _S398, _S399, u32(0), _S400, _S403);
    var _S405 : DiffPair_float_0 = DiffPair_float_0( t_5.y, 0.0f );
    var _S406 : DiffPair_float_0 = s_fwd_slotted_0(_S405, _S398, _S399, u32(1), _S400, _S403);
    var _S407 : DiffPair_float_0 = DiffPair_float_0( t_5.z, 0.0f );
    var _S408 : DiffPair_float_0 = s_fwd_slotted_0(_S407, _S398, _S399, u32(2), _S400, _S403);
    var _S409 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S404.primal_0, _S406.primal_0, _S408.primal_0), vec3<f32>(_S404.differential_0, _S406.differential_0, _S408.differential_0) );
    return _S409;
}

fn s_fwd_curve_at_0( _S410 : Point_0,  _S411 : bool,  _S412 : DiffPair_Gradient_0) -> DiffPair_float_0
{
    if((_S410.above_0) != u32(0))
    {
        var _S413 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S412.primal_0, _S412.differential_0 );
        var _S414 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_knot_0(_S410.curve_0, params_0.rgb_curve_0.count_0[_S410.curve_0] - u32(1), _S411, _S413);
        var _S415 : DiffPair_float_0 = DiffPair_float_0( params_0.rgb_curve_0.end_value_0[_S410.curve_0], 0.0f );
        var _S416 : DiffPair_float_0 = s_fwd_slotted_0(_S415, _S410.curve_0, u32(0), u32(3), _S411, _S413);
        var _S417 : DiffPair_float_0 = DiffPair_float_0( params_0.rgb_curve_0.end_power_0[_S410.curve_0], 0.0f );
        var _S418 : DiffPair_float_0 = s_fwd_slotted_0(_S417, _S410.curve_0, u32(0), u32(4), _S411, _S413);
        var _S419 : DiffPair_float_0 = DiffPair_float_0( _S410.v_0, 0.0f );
        var _S420 : DiffPair_float_0 = DiffPair_float_0( _S414.primal_0.x, _S414.differential_0.x );
        var _S421 : DiffPair_float_0 = _d_max_1(_S419, _S420);
        var _S422 : DiffPair_float_0 = DiffPair_float_0( _S421.primal_0, _S421.differential_0 );
        var _S423 : DiffPair_float_0 = _d_log2_1(_S422);
        var _S424 : DiffPair_float_0 = _d_log2_1(_S420);
        var _S425 : DiffPair_float_0 = DiffPair_float_0( _S423.primal_0 - _S424.primal_0, _S423.differential_0 - _S424.differential_0 );
        var _S426 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
        var _S427 : DiffPair_float_0 = _d_max_1(_S425, _S426);
        var _S428 : DiffPair_float_0 = DiffPair_float_0( _S427.primal_0, _S427.differential_0 );
        var _S429 : DiffPair_float_0 = DiffPair_float_0( 9.99999968265522539e-21f, 0.0f );
        var _S430 : DiffPair_float_0 = _d_max_1(_S428, _S429);
        var limit_3 : f32 = 64.0f / _S430.primal_0;
        var s_diff_limit_0 : f32 = (0.0f - 64.0f * _S430.differential_0) / (_S430.primal_0 * _S430.primal_0);
        var _S431 : DiffPair_float_0 = DiffPair_float_0( _S418.primal_0, _S418.differential_0 );
        var _S432 : DiffPair_float_0 = DiffPair_float_0( - limit_3, - s_diff_limit_0 );
        var _S433 : DiffPair_float_0 = DiffPair_float_0( limit_3, s_diff_limit_0 );
        var _S434 : DiffPair_float_0 = _d_clamp_1(_S431, _S432, _S433);
        var _S435 : DiffPair_float_0 = DiffPair_float_0( _S434.primal_0 * _S427.primal_0, _S434.differential_0 * _S427.primal_0 + _S427.differential_0 * _S434.primal_0 );
        var _S436 : DiffPair_float_0 = _d_exp2_1(_S435);
        var _S437 : DiffPair_float_0 = DiffPair_float_0( _S416.primal_0 * _S436.primal_0, _S416.differential_0 * _S436.primal_0 + _S436.differential_0 * _S416.primal_0 );
        return _S437;
    }
    var _S438 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S412.primal_0, _S412.differential_0 );
    var _S439 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_knot_0(_S410.curve_0, _S410.segment_0, _S411, _S438);
    var _S440 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_knot_0(_S410.curve_0, _S410.segment_0 + u32(1), _S411, _S438);
    var _S441 : f32 = _S439.primal_0.x;
    var _S442 : f32 = _S439.differential_0.x;
    var h_5 : f32 = _S440.primal_0.x - _S441;
    var s_diff_h_0 : f32 = _S440.differential_0.x - _S442;
    var _S443 : f32;
    var _S444 : f32;
    if((_S410.below_0) != u32(0))
    {
        _S443 = 0.0f;
        _S444 = 0.0f;
    }
    else
    {
        var _S445 : f32 = 0.0f - _S442;
        _S443 = _S410.v_0 - _S441;
        _S444 = _S445;
    }
    var t_6 : f32 = _S443 / h_5;
    var s_diff_t_0 : f32 = (_S444 * h_5 - _S443 * s_diff_h_0) / (h_5 * h_5);
    var t2_3 : f32 = t_6 * t_6;
    var _S446 : f32 = s_diff_t_0 * t_6;
    var s_diff_t2_0 : f32 = _S446 + _S446;
    var t3_3 : f32 = t_6 * t2_3;
    var s_diff_t3_0 : f32 = s_diff_t_0 * t2_3 + s_diff_t2_0 * t_6;
    var _S447 : f32 = 3.0f * t2_3;
    var _S448 : f32 = s_diff_t2_0 * 3.0f;
    var _S449 : f32 = 2.0f * t3_3 - _S447 + 1.0f;
    var _S450 : f32 = _S439.primal_0.y;
    var _S451 : f32 = t3_3 - 2.0f * t2_3 + t_6;
    var _S452 : f32 = _S451 * h_5;
    var _S453 : f32 = _S439.primal_0.z;
    var _S454 : f32 = -2.0f * t3_3 + _S447;
    var _S455 : f32 = _S440.primal_0.y;
    var _S456 : f32 = t3_3 - t2_3;
    var _S457 : f32 = _S456 * h_5;
    var _S458 : f32 = _S440.primal_0.z;
    var _S459 : DiffPair_float_0 = DiffPair_float_0( _S449 * _S450 + _S452 * _S453 + _S454 * _S455 + _S457 * _S458, (s_diff_t3_0 * 2.0f - _S448) * _S450 + _S439.differential_0.y * _S449 + (((s_diff_t3_0 - s_diff_t2_0 * 2.0f + s_diff_t_0) * h_5 + s_diff_h_0 * _S451) * _S453 + _S439.differential_0.z * _S452) + ((s_diff_t3_0 * -2.0f + _S448) * _S455 + _S440.differential_0.y * _S454) + (((s_diff_t3_0 - s_diff_t2_0) * h_5 + s_diff_h_0 * _S456) * _S458 + _S440.differential_0.z * _S457) );
    var _S460 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S461 : DiffPair_float_0 = DiffPair_float_0( 1.0f, 0.0f );
    var _S462 : DiffPair_float_0 = _d_clamp_1(_S459, _S460, _S461);
    var _S463 : DiffPair_float_0 = DiffPair_float_0( _S462.primal_0, _S462.differential_0 );
    return _S463;
}

fn s_fwd_rgb_curve_0( _S464 : vec3<f32>,  _S465 : Lookup_0,  _S466 : bool,  _S467 : DiffPair_Gradient_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    if((_S465.mode_0) == u32(2))
    {
        var _S468 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S464, vec3<f32>(0.0f) );
        return _S468;
    }
    if((_S465.mode_0) == u32(1))
    {
        var _S469 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S467.primal_0, _S467.differential_0 );
        var _S470 : DiffPair_float_0 = s_fwd_curve_at_0(_S465.r_0, _S466, _S469);
        var _S471 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S464 * vec3<f32>((_S470.primal_0 / _S465.r_0.v_0)), vec3<f32>((_S470.differential_0 / _S465.r_0.v_0)) * _S464 );
        return _S471;
    }
    var _S472 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S467.primal_0, _S467.differential_0 );
    var _S473 : DiffPair_float_0 = s_fwd_curve_at_0(_S465.r_0, _S466, _S472);
    var _S474 : DiffPair_float_0 = s_fwd_curve_at_0(_S465.g_0, _S466, _S472);
    var _S475 : DiffPair_float_0 = s_fwd_curve_at_0(_S465.b_0, _S466, _S472);
    var _S476 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S473.primal_0, _S474.primal_0, _S475.primal_0), vec3<f32>(_S473.differential_0, _S474.differential_0, _S475.differential_0) );
    return _S476;
}

@compute
@workgroup_size(16, 16, 1)
fn rgbcurve_forward_diff(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S477 : u32 = id_2.x;
    var _S478 : bool;
    if((_S477 >= (params_0.pass_0.width_0)))
    {
        _S478 = true;
    }
    else
    {
        _S478 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S478)
    {
        return;
    }
    var i_2 : u32 = id_2.y * params_0.pass_0.width_0 + _S477;
    var rgb_5 : vec3<f32> = input_0[i_2].xyz;
    var v_1 : vec4<f32> = derivative_in_0[i_2];
    var direction_0 : Gradient_0;
    direction_0.s0_0 = v_1.x;
    direction_0.s1_0 = v_1.y;
    direction_0.s2_0 = v_1.z;
    direction_0.s3_0 = v_1.w;
    var _S479 : DiffPair_Gradient_0 = DiffPair_Gradient_0( gradient_0(), direction_0 );
    derivative_out_0[i_2] = vec4<f32>(s_fwd_rgb_curve_0(rgb_5, locate_pixel_0(rgb_5), true, _S479).differential_0, 0.0f);
    return;
}

