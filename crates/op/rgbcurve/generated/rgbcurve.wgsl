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
    @align(8) white_0 : f32,
    @align(4) pad2_0 : u32,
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

fn _d_exp2_1( dpx_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S29 : f32 = exp2(dpx_4.primal_0);
    var _S30 : DiffPair_float_0 = DiffPair_float_0( _S29, _S29 * 0.69314718246459961f * dpx_4.differential_0 );
    return _S30;
}

fn _d_clamp_1( dpx_5 : DiffPair_float_0,  dpMin_1 : DiffPair_float_0,  dpMax_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S31 : f32 = clamp(dpx_5.primal_0, dpMin_1.primal_0, dpMax_1.primal_0);
    var _S32 : bool;
    if(((dpx_5.primal_0) >= (dpMin_1.primal_0)))
    {
        _S32 = ((dpx_5.primal_0) <= (dpMax_1.primal_0));
    }
    else
    {
        _S32 = false;
    }
    var _S33 : f32;
    if(_S32)
    {
        _S33 = dpx_5.differential_0;
    }
    else
    {
        if(((dpx_5.primal_0) < (dpMin_1.primal_0)))
        {
            _S33 = dpMin_1.differential_0;
        }
        else
        {
            _S33 = dpMax_1.differential_0;
        }
    }
    var _S34 : DiffPair_float_0 = DiffPair_float_0( _S31, _S33 );
    return _S34;
}

fn _d_log2_1( dpx_6 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S35 : DiffPair_float_0 = DiffPair_float_0( log2(dpx_6.primal_0), 1.0f / (dpx_6.primal_0 * 0.69314718246459961f) * dpx_6.differential_0 );
    return _S35;
}

fn _d_max_1( dpx_7 : DiffPair_float_0,  dpy_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S36 : f32 = max(dpx_7.primal_0, dpy_1.primal_0);
    var _S37 : f32;
    if(((dpx_7.primal_0) > (dpy_1.primal_0)))
    {
        _S37 = dpx_7.differential_0;
    }
    else
    {
        if(((dpx_7.primal_0) < (dpy_1.primal_0)))
        {
            _S37 = dpy_1.differential_0;
        }
        else
        {
            _S37 = 0.5f * (dpx_7.differential_0 + dpy_1.differential_0);
        }
    }
    var _S38 : DiffPair_float_0 = DiffPair_float_0( _S36, _S37 );
    return _S38;
}

struct Gradient_0
{
     s0_0 : f32,
     s1_0 : f32,
     s2_0 : f32,
     s3_0 : f32,
};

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

fn Gradient_x24init_0( s0_1 : f32,  s1_1 : f32,  s2_1 : f32,  s3_1 : f32) -> Gradient_0
{
    var _S39 : Gradient_0;
    _S39.s0_0 = s0_1;
    _S39.s1_0 = s1_1;
    _S39.s2_0 = s2_1;
    _S39.s3_0 = s3_1;
    return _S39;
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
        var _S40 : f32;
        if((sum_0 > 0.0f))
        {
            _S40 = dot(rgb_0, squared_0) / sum_0;
        }
        else
        {
            _S40 = 0.0f;
        }
        return _S40;
    }
    return (rgb_0.x + rgb_0.y + rgb_0.z) / 3.0f;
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
     white_0 : f32,
     pad2_0 : u32,
};

fn s_apply_slotted_0( _S41 : f32,  curve_0 : u32,  node_0 : u32,  kind_0 : u32,  p_0 : RgbCurveParams_0,  slots_0 : bool,  _S42 : Gradient_0) -> Tuple_4
{
    var _S43 : f32;
    if(!!slots_0)
    {
        var _S44 : bool;
        if((p_0.gradient_curve_0.x) == curve_0)
        {
            _S44 = (p_0.gradient_node_0.x) == node_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S44 = (p_0.gradient_kind_0.x) == kind_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S43 = _S42.s0_0;
        }
        else
        {
            _S43 = _S41;
        }
        if((p_0.gradient_curve_0.y) == curve_0)
        {
            _S44 = (p_0.gradient_node_0.y) == node_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S44 = (p_0.gradient_kind_0.y) == kind_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S43 = _S42.s1_0;
        }
        if((p_0.gradient_curve_0.z) == curve_0)
        {
            _S44 = (p_0.gradient_node_0.z) == node_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S44 = (p_0.gradient_kind_0.z) == kind_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S43 = _S42.s2_0;
        }
        if((p_0.gradient_curve_0.w) == curve_0)
        {
            _S44 = (p_0.gradient_node_0.w) == node_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S44 = (p_0.gradient_kind_0.w) == kind_0;
        }
        else
        {
            _S44 = false;
        }
        if(_S44)
        {
            _S43 = _S42.s3_0;
        }
    }
    else
    {
        _S43 = _S41;
    }
    var _S45 : Tuple_4;
    _S45.value0_4 = _S43;
    return _S45;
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

fn s_bwdProp_slotted_0( _S46 : s_bwdCallableCtx_slotted_0,  _S47 : ptr<function, f32>,  _S48 : ptr<function, Gradient_0>,  _S49 : f32)
{
    var _S50 : bool = !_S46.value0_6.value4_0;
    var _S51 : bool = !_S50;
    var _S52 : bool;
    var _S53 : bool;
    var _S54 : bool;
    var _S55 : bool;
    if(_S51)
    {
        if((_S46.value0_6.value3_0.gradient_curve_0.x) == (_S46.value0_6.value0_5))
        {
            _S52 = (_S46.value0_6.value3_0.gradient_node_0.x) == (_S46.value0_6.value1_0);
        }
        else
        {
            _S52 = false;
        }
        if(_S52)
        {
            _S52 = (_S46.value0_6.value3_0.gradient_kind_0.x) == (_S46.value0_6.value2_0);
        }
        else
        {
            _S52 = false;
        }
        if((_S46.value0_6.value3_0.gradient_curve_0.y) == (_S46.value0_6.value0_5))
        {
            _S53 = (_S46.value0_6.value3_0.gradient_node_0.y) == (_S46.value0_6.value1_0);
        }
        else
        {
            _S53 = false;
        }
        if(_S53)
        {
            _S53 = (_S46.value0_6.value3_0.gradient_kind_0.y) == (_S46.value0_6.value2_0);
        }
        else
        {
            _S53 = false;
        }
        if((_S46.value0_6.value3_0.gradient_curve_0.z) == (_S46.value0_6.value0_5))
        {
            _S54 = (_S46.value0_6.value3_0.gradient_node_0.z) == (_S46.value0_6.value1_0);
        }
        else
        {
            _S54 = false;
        }
        if(_S54)
        {
            _S54 = (_S46.value0_6.value3_0.gradient_kind_0.z) == (_S46.value0_6.value2_0);
        }
        else
        {
            _S54 = false;
        }
        if((_S46.value0_6.value3_0.gradient_curve_0.w) == (_S46.value0_6.value0_5))
        {
            _S55 = (_S46.value0_6.value3_0.gradient_node_0.w) == (_S46.value0_6.value1_0);
        }
        else
        {
            _S55 = false;
        }
        if(_S55)
        {
            _S55 = (_S46.value0_6.value3_0.gradient_kind_0.w) == (_S46.value0_6.value2_0);
        }
        else
        {
            _S55 = false;
        }
        var _S56 : bool = _S52;
        var _S57 : bool = _S53;
        _S52 = _S55;
        _S53 = _S54;
        _S54 = _S57;
        _S55 = _S56;
    }
    else
    {
        _S52 = false;
        _S53 = false;
        _S54 = false;
        _S55 = false;
    }
    var _S58 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S59 : f32;
    var _S60 : f32;
    var _S61 : Gradient_0;
    if(_S51)
    {
        if(_S52)
        {
            var _S62 : Gradient_0 = _S58;
            _S62.s3_0 = _S49;
            var _S63 : Gradient_0 = Gradient_x24_syn_dadd_0(_S58, _S62);
            _S59 = 0.0f;
            _S61 = _S63;
        }
        else
        {
            _S59 = _S49;
            _S61 = _S58;
        }
        if(_S53)
        {
            var _S64 : Gradient_0 = _S58;
            _S64.s2_0 = _S59;
            var _S65 : Gradient_0 = Gradient_x24_syn_dadd_0(_S61, _S64);
            _S59 = 0.0f;
            _S61 = _S65;
        }
        if(_S54)
        {
            var _S66 : Gradient_0 = _S58;
            _S66.s1_0 = _S59;
            var _S67 : Gradient_0 = Gradient_x24_syn_dadd_0(_S61, _S66);
            _S59 = 0.0f;
            _S61 = _S67;
        }
        if(_S55)
        {
            var _S68 : Gradient_0 = _S58;
            _S68.s0_0 = _S59;
            var _S69 : Gradient_0 = Gradient_x24_syn_dadd_0(_S61, _S68);
            _S59 = 0.0f;
            _S61 = _S69;
        }
        var _S70 : f32 = _S59;
        _S59 = 0.0f;
        _S60 = _S70;
    }
    else
    {
        _S59 = _S49;
        _S60 = 0.0f;
        _S61 = _S58;
    }
    if(_S50)
    {
        _S59 = _S59 + _S60;
    }
    else
    {
        _S59 = _S60;
    }
    (*_S47) = _S59;
    (*_S48) = _S61;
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

fn s_bwdProp_knot_0( _S71 : s_bwdCallableCtx_knot_0,  _S72 : ptr<function, Gradient_0>,  _S73 : vec3<f32>)
{
    var _S74 : s_paramCtx_s_bwdCallableCtx_slotted_0;
    _S74.value0_5 = _S71.value0_8.value0_7;
    _S74.value1_0 = _S71.value0_8.value1_1;
    _S74.value2_0 = u32(0);
    _S74.value3_0 = _S71.value0_8.value2_1;
    _S74.value4_0 = _S71.value0_8.value3_1;
    var _S75 : s_bwdCallableCtx_slotted_0 = s_bwdCallableCtx_slotted_0( _S74 );
    var _S76 : s_paramCtx_s_bwdCallableCtx_slotted_0;
    _S76.value0_5 = _S71.value0_8.value0_7;
    _S76.value1_0 = _S71.value0_8.value1_1;
    _S76.value2_0 = u32(1);
    _S76.value3_0 = _S71.value0_8.value2_1;
    _S76.value4_0 = _S71.value0_8.value3_1;
    var _S77 : s_bwdCallableCtx_slotted_0 = s_bwdCallableCtx_slotted_0( _S76 );
    var _S78 : s_paramCtx_s_bwdCallableCtx_slotted_0;
    _S78.value0_5 = _S71.value0_8.value0_7;
    _S78.value1_0 = _S71.value0_8.value1_1;
    _S78.value2_0 = u32(2);
    _S78.value3_0 = _S71.value0_8.value2_1;
    _S78.value4_0 = _S71.value0_8.value3_1;
    var _S79 : s_bwdCallableCtx_slotted_0 = s_bwdCallableCtx_slotted_0( _S78 );
    var _S80 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S81 : f32 = 0.0f;
    var _S82 : Gradient_0;
    _S82.s0_0 = 0.0f;
    _S82.s1_0 = 0.0f;
    _S82.s2_0 = 0.0f;
    _S82.s3_0 = 0.0f;
    s_bwdProp_slotted_0(_S79, &(_S81), &(_S82), _S73[i32(2)]);
    var _S83 : f32 = 0.0f;
    var _S84 : Gradient_0;
    _S84.s0_0 = 0.0f;
    _S84.s1_0 = 0.0f;
    _S84.s2_0 = 0.0f;
    _S84.s3_0 = 0.0f;
    s_bwdProp_slotted_0(_S77, &(_S83), &(_S84), _S73[i32(1)]);
    var _S85 : f32 = 0.0f;
    var _S86 : Gradient_0;
    _S86.s0_0 = 0.0f;
    _S86.s1_0 = 0.0f;
    _S86.s2_0 = 0.0f;
    _S86.s3_0 = 0.0f;
    s_bwdProp_slotted_0(_S75, &(_S85), &(_S86), _S73[i32(0)]);
    (*_S72) = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S82, _S84), _S86), _S80);
    return;
}

struct Point_0
{
     curve_1 : u32,
     segment_0 : u32,
     below_0 : u32,
     above_0 : u32,
     v_0 : f32,
};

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

fn s_bwdProp_curve_at_0( _S87 : s_bwdCallableCtx_curve_at_0,  _S88 : ptr<function, Gradient_0>,  _S89 : f32)
{
    var _S90 : vec4<f32> = vec4<f32>(0.0f);
    var _S91 : vec4<u32> = vec4<u32>(u32(0));
    var _S92 : RgbCurveParams_0 = RgbCurveParams_0( _S90, _S91, _S90, _S90, u32(0), u32(0), u32(0), u32(0), _S91, _S91, _S91, u32(0), u32(0), 0.0f, u32(0) );
    var _S93 : s_paramCtx_s_bwdCallableCtx_knot_0 = s_paramCtx_s_bwdCallableCtx_knot_0( u32(0), u32(0), _S92, false );
    var _S94 : s_paramCtx_s_bwdCallableCtx_slotted_0 = s_paramCtx_s_bwdCallableCtx_slotted_0( u32(0), u32(0), u32(0), _S92, false );
    var _S95 : bool = (_S87.value0_11.value0_9.above_0) != u32(0);
    var _S96 : f32;
    var _S97 : f32;
    var _S98 : f32;
    var _S99 : f32;
    var _S100 : f32;
    var _S101 : s_bwdCallableCtx_exp2_0;
    var _S102 : s_bwdCallableCtx_clamp_0;
    var _S103 : s_bwdCallableCtx_max_0;
    var _S104 : s_bwdCallableCtx_max_0;
    var _S105 : s_bwdCallableCtx_max_0;
    var _S106 : s_bwdCallableCtx_log2_0;
    var _S107 : s_bwdCallableCtx_log2_0;
    var _S108 : s_bwdCallableCtx_slotted_0;
    var _S109 : s_bwdCallableCtx_slotted_0;
    var _S110 : s_bwdCallableCtx_knot_0;
    if(_S95)
    {
        var _S111 : u32 = _S87.value0_11.value1_2.count_0[_S87.value0_11.value0_9.curve_1] - u32(1);
        var _S112 : s_paramCtx_s_bwdCallableCtx_knot_0;
        _S112.value0_7 = _S87.value0_11.value0_9.curve_1;
        _S112.value1_1 = _S111;
        _S112.value2_1 = _S87.value0_11.value1_2;
        _S112.value3_1 = _S87.value0_11.value2_2;
        var x_last_0 : f32 = _S87.value1_3.value0_10.x;
        var _S113 : Tuple_4 = s_apply_slotted_0(_S87.value0_11.value1_2.end_value_0[_S87.value0_11.value0_9.curve_1], _S87.value0_11.value0_9.curve_1, u32(0), u32(3), _S87.value0_11.value1_2, _S87.value0_11.value2_2, _S87.value0_11.value3_2);
        var _S114 : s_paramCtx_s_bwdCallableCtx_slotted_0;
        _S114.value0_5 = _S87.value0_11.value0_9.curve_1;
        _S114.value1_0 = u32(0);
        _S114.value2_0 = u32(3);
        _S114.value3_0 = _S87.value0_11.value1_2;
        _S114.value4_0 = _S87.value0_11.value2_2;
        var _S115 : Tuple_4 = s_apply_slotted_0(_S87.value0_11.value1_2.end_power_0[_S87.value0_11.value0_9.curve_1], _S87.value0_11.value0_9.curve_1, u32(0), u32(4), _S87.value0_11.value1_2, _S87.value0_11.value2_2, _S87.value0_11.value3_2);
        var _S116 : s_paramCtx_s_bwdCallableCtx_slotted_0;
        _S116.value0_5 = _S87.value0_11.value0_9.curve_1;
        _S116.value1_0 = u32(0);
        _S116.value2_0 = u32(4);
        _S116.value3_0 = _S87.value0_11.value1_2;
        _S116.value4_0 = _S87.value0_11.value2_2;
        var _S117 : Tuple_3 = s_apply_max_0(_S87.value0_11.value0_9.v_0, x_last_0);
        var _S118 : s_bwdCallableCtx_max_0;
        _S118._S22 = _S87.value0_11.value0_9.v_0;
        _S118._S23 = x_last_0;
        var _S119 : Tuple_2 = s_apply_log2_0(_S117.value0_3);
        var _S120 : s_bwdCallableCtx_log2_0;
        _S120._S18 = _S117.value0_3;
        var _S121 : Tuple_2 = s_apply_log2_0(x_last_0);
        var _S122 : s_bwdCallableCtx_log2_0;
        _S122._S18 = x_last_0;
        var _S123 : f32 = _S119.value0_2 - _S121.value0_2;
        var _S124 : Tuple_3 = s_apply_max_0(_S123, 0.0f);
        var _S125 : s_bwdCallableCtx_max_0;
        _S125._S22 = _S123;
        _S125._S23 = 0.0f;
        var _S126 : Tuple_3 = s_apply_max_0(_S124.value0_3, 9.99999968265522539e-21f);
        var _S127 : s_bwdCallableCtx_max_0;
        _S127._S22 = _S124.value0_3;
        _S127._S23 = 9.99999968265522539e-21f;
        var limit_0 : f32 = 64.0f / _S126.value0_3;
        var _S128 : f32 = _S126.value0_3 * _S126.value0_3;
        var _S129 : f32 = - limit_0;
        var _S130 : Tuple_1 = s_apply_clamp_0(_S115.value0_4, _S129, limit_0);
        var _S131 : s_bwdCallableCtx_clamp_0;
        _S131._S6 = _S115.value0_4;
        _S131._S7 = _S129;
        _S131._S8 = limit_0;
        var _S132 : f32 = _S130.value0_1 * _S124.value0_3;
        var _S133 : Tuple_0 = s_apply_exp2_0(_S132);
        var _S134 : s_bwdCallableCtx_exp2_0;
        _S134._S2 = _S132;
        _S96 = _S113.value0_4;
        _S97 = _S133.value0_0;
        _S101 = _S134;
        _S98 = _S130.value0_1;
        _S99 = _S124.value0_3;
        _S102 = _S131;
        _S100 = _S128;
        _S103 = _S127;
        _S104 = _S125;
        _S106 = _S122;
        _S107 = _S120;
        _S105 = _S118;
        _S108.value0_6 = _S116;
        _S109.value0_6 = _S114;
        _S110.value0_8 = _S112;
    }
    else
    {
        _S96 = 0.0f;
        _S97 = 0.0f;
        _S101._S2 = 0.0f;
        _S98 = 0.0f;
        _S99 = 0.0f;
        _S102._S6 = 0.0f;
        _S102._S7 = 0.0f;
        _S102._S8 = 0.0f;
        _S100 = 0.0f;
        _S103._S22 = 0.0f;
        _S103._S23 = 0.0f;
        _S104._S22 = 0.0f;
        _S104._S23 = 0.0f;
        _S106._S18 = 0.0f;
        _S107._S18 = 0.0f;
        _S105._S22 = 0.0f;
        _S105._S23 = 0.0f;
        _S108.value0_6 = _S94;
        _S109.value0_6 = _S94;
        _S110.value0_8 = _S93;
    }
    var _S135 : bool = !_S95;
    var _S136 : f32;
    var _S137 : f32;
    var _S138 : f32;
    var _S139 : f32;
    var _S140 : f32;
    var _S141 : f32;
    var _S142 : f32;
    var _S143 : f32;
    var _S144 : f32;
    var _S145 : f32;
    var _S146 : f32;
    var _S147 : f32;
    var _S148 : f32;
    var _S149 : f32;
    var _S150 : f32;
    var _S151 : s_bwdCallableCtx_clamp_0;
    var _S152 : s_bwdCallableCtx_knot_0;
    var _S153 : s_bwdCallableCtx_knot_0;
    var _S154 : bool;
    if(_S135)
    {
        var _S155 : s_paramCtx_s_bwdCallableCtx_knot_0;
        _S155.value0_7 = _S87.value0_11.value0_9.curve_1;
        _S155.value1_1 = _S87.value0_11.value0_9.segment_0;
        _S155.value2_1 = _S87.value0_11.value1_2;
        _S155.value3_1 = _S87.value0_11.value2_2;
        var _S156 : s_paramCtx_s_bwdCallableCtx_knot_0 = _S155;
        var _S157 : u32 = _S87.value0_11.value0_9.segment_0 + u32(1);
        var _S158 : s_paramCtx_s_bwdCallableCtx_knot_0;
        _S158.value0_7 = _S87.value0_11.value0_9.curve_1;
        _S158.value1_1 = _S157;
        _S158.value2_1 = _S87.value0_11.value1_2;
        _S158.value3_1 = _S87.value0_11.value2_2;
        var _S159 : s_paramCtx_s_bwdCallableCtx_knot_0 = _S158;
        var _S160 : f32 = _S87.value1_3.value2_3.x;
        var h_0 : f32 = _S87.value1_3.value4_1.x - _S160;
        var _S161 : bool = (_S87.value0_11.value0_9.below_0) != u32(0);
        if(_S161)
        {
            _S136 = 0.0f;
        }
        else
        {
            _S136 = _S87.value0_11.value0_9.v_0 - _S160;
        }
        var t_0 : f32 = _S136 / h_0;
        var _S162 : f32 = h_0 * h_0;
        var t2_0 : f32 = t_0 * t_0;
        var t3_0 : f32 = t_0 * t2_0;
        var _S163 : f32 = 3.0f * t2_0;
        var _S164 : f32 = 2.0f * t3_0 - _S163 + 1.0f;
        var _S165 : f32 = _S87.value1_3.value2_3.y;
        var _S166 : f32 = t3_0 - 2.0f * t2_0 + t_0;
        var _S167 : f32 = _S166 * h_0;
        var _S168 : f32 = _S87.value1_3.value2_3.z;
        var _S169 : f32 = -2.0f * t3_0 + _S163;
        var _S170 : f32 = _S87.value1_3.value4_1.y;
        var _S171 : f32 = t3_0 - t2_0;
        var _S172 : f32 = _S171 * h_0;
        var _S173 : f32 = _S87.value1_3.value4_1.z;
        var _S174 : s_bwdCallableCtx_clamp_0;
        _S174._S6 = _S164 * _S165 + _S167 * _S168 + _S169 * _S170 + _S172 * _S173;
        _S174._S7 = 0.0f;
        _S174._S8 = 1.0f;
        var _S175 : f32 = _S136;
        _S151 = _S174;
        _S136 = _S172;
        _S137 = _S173;
        _S138 = _S171;
        _S139 = h_0;
        _S140 = _S169;
        _S141 = _S170;
        _S142 = _S167;
        _S143 = _S168;
        _S144 = _S166;
        _S145 = _S164;
        _S146 = _S165;
        _S147 = t_0;
        _S148 = t2_0;
        _S149 = _S162;
        _S150 = _S175;
        _S154 = _S161;
        _S152.value0_8 = _S159;
        _S153.value0_8 = _S156;
    }
    else
    {
        _S151._S6 = 0.0f;
        _S151._S7 = 0.0f;
        _S151._S8 = 0.0f;
        _S136 = 0.0f;
        _S137 = 0.0f;
        _S138 = 0.0f;
        _S139 = 0.0f;
        _S140 = 0.0f;
        _S141 = 0.0f;
        _S142 = 0.0f;
        _S143 = 0.0f;
        _S144 = 0.0f;
        _S145 = 0.0f;
        _S146 = 0.0f;
        _S147 = 0.0f;
        _S148 = 0.0f;
        _S149 = 0.0f;
        _S150 = 0.0f;
        _S154 = false;
        _S152.value0_8 = _S93;
        _S153.value0_8 = _S93;
    }
    var _S176 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S177 : Gradient_0;
    if(_S135)
    {
        var _S178 : f32 = 0.0f;
        var _S179 : f32 = 0.0f;
        var _S180 : f32 = 0.0f;
        s_bwdProp_clamp_0(_S151, &(_S178), &(_S179), &(_S180), _S89);
        var _S181 : f32 = _S137 * _S178;
        var _S182 : f32 = _S139 * _S181;
        var _S183 : f32 = _S141 * _S178;
        var _S184 : f32 = _S143 * _S178;
        var _S185 : f32 = _S139 * _S184;
        var _S186 : f32 = _S146 * _S178;
        var _S187 : f32 = _S182 + -2.0f * _S183 + _S185 + 2.0f * _S186;
        var _S188 : f32 = _S147 * (- _S182 + 2.0f * - _S185 + 3.0f * (_S183 + - _S186) + _S147 * _S187);
        var _S189 : f32 = (_S185 + _S148 * _S187 + _S188 + _S188) / _S149;
        var _S190 : f32 = _S139 * _S189;
        var _S191 : vec3<f32> = vec3<f32>(0.0f, _S145 * _S178, _S142 * _S178);
        var _S192 : vec3<f32> = vec3<f32>(0.0f, _S140 * _S178, _S136 * _S178);
        var _S193 : f32 = _S138 * _S181 + _S144 * _S184 + _S150 * - _S189;
        if(_S154)
        {
            _S136 = 0.0f;
        }
        else
        {
            _S136 = - _S190;
        }
        var _S194 : f32 = - _S193 + _S136;
        var _S195 : vec3<f32> = _S192 + vec3<f32>(_S193, 0.0f, 0.0f);
        var _S196 : Gradient_0;
        _S196.s0_0 = 0.0f;
        _S196.s1_0 = 0.0f;
        _S196.s2_0 = 0.0f;
        _S196.s3_0 = 0.0f;
        s_bwdProp_knot_0(_S152, &(_S196), _S195);
        var _S197 : vec3<f32> = _S191 + vec3<f32>(_S194, 0.0f, 0.0f);
        var _S198 : Gradient_0;
        _S198.s0_0 = 0.0f;
        _S198.s1_0 = 0.0f;
        _S198.s2_0 = 0.0f;
        _S198.s3_0 = 0.0f;
        s_bwdProp_knot_0(_S153, &(_S198), _S197);
        var _S199 : Gradient_0 = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S196, _S198), _S176);
        _S136 = 0.0f;
        _S177 = _S199;
    }
    else
    {
        _S136 = _S89;
        _S177 = _S176;
    }
    if(_S95)
    {
        var _S200 : f32 = _S96 * _S136;
        var _S201 : f32 = _S97 * _S136;
        var _S202 : f32 = 0.0f;
        s_bwdProp_exp2_0(_S101, &(_S202), _S200);
        var _S203 : f32 = _S98 * _S202;
        var _S204 : f32 = _S99 * _S202;
        var _S205 : f32 = 0.0f;
        var _S206 : f32 = 0.0f;
        var _S207 : f32 = 0.0f;
        s_bwdProp_clamp_0(_S102, &(_S205), &(_S206), &(_S207), _S204);
        var _S208 : f32 = 64.0f * - ((_S207 + - _S206) / _S100);
        var _S209 : f32 = 0.0f;
        var _S210 : f32 = 0.0f;
        s_bwdProp_max_0(_S103, &(_S209), &(_S210), _S208);
        var _S211 : f32 = _S203 + _S209;
        var _S212 : f32 = 0.0f;
        var _S213 : f32 = 0.0f;
        s_bwdProp_max_0(_S104, &(_S212), &(_S213), _S211);
        var _S214 : f32 = - _S212;
        var _S215 : f32 = 0.0f;
        s_bwdProp_log2_0(_S106, &(_S215), _S214);
        var _S216 : f32 = 0.0f;
        s_bwdProp_log2_0(_S107, &(_S216), _S212);
        var _S217 : f32 = 0.0f;
        var _S218 : f32 = 0.0f;
        s_bwdProp_max_0(_S105, &(_S217), &(_S218), _S216);
        var _S219 : f32 = 0.0f;
        var _S220 : Gradient_0;
        _S220.s0_0 = 0.0f;
        _S220.s1_0 = 0.0f;
        _S220.s2_0 = 0.0f;
        _S220.s3_0 = 0.0f;
        s_bwdProp_slotted_0(_S108, &(_S219), &(_S220), _S205);
        var _S221 : f32 = 0.0f;
        var _S222 : Gradient_0;
        _S222.s0_0 = 0.0f;
        _S222.s1_0 = 0.0f;
        _S222.s2_0 = 0.0f;
        _S222.s3_0 = 0.0f;
        s_bwdProp_slotted_0(_S109, &(_S221), &(_S222), _S201);
        var _S223 : vec3<f32> = vec3<f32>(_S215 + _S218, 0.0f, 0.0f);
        var _S224 : Gradient_0;
        _S224.s0_0 = 0.0f;
        _S224.s1_0 = 0.0f;
        _S224.s2_0 = 0.0f;
        _S224.s3_0 = 0.0f;
        s_bwdProp_knot_0(_S110, &(_S224), _S223);
        _S177 = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S220, _S222), _S224), _S177);
    }
    (*_S88) = _S177;
    return;
}

struct Lookup_0
{
     mode_0 : u32,
     r_0 : Point_0,
     g_0 : Point_0,
     b_0 : Point_0,
};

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

fn s_bwdProp_rgb_curve_0( _S225 : s_bwdCallableCtx_rgb_curve_0,  _S226 : ptr<function, Gradient_0>,  _S227 : vec3<f32>)
{
    var _S228 : Point_0 = Point_0( u32(0), u32(0), u32(0), u32(0), 0.0f );
    var _S229 : vec4<f32> = vec4<f32>(0.0f);
    var _S230 : vec4<u32> = vec4<u32>(u32(0));
    var _S231 : RgbCurveParams_0 = RgbCurveParams_0( _S229, _S230, _S229, _S229, u32(0), u32(0), u32(0), u32(0), _S230, _S230, _S230, u32(0), u32(0), 0.0f, u32(0) );
    var _S232 : Gradient_0 = Gradient_0( 0.0f, 0.0f, 0.0f, 0.0f );
    var _S233 : s_paramCtx_s_bwdCallableCtx_curve_at_0 = s_paramCtx_s_bwdCallableCtx_curve_at_0( _S228, _S231, false, _S232 );
    var _S234 : vec3<f32> = vec3<f32>(0.0f);
    var _S235 : s_minCtx_s_bwdCallableCtx_curve_at_0 = s_minCtx_s_bwdCallableCtx_curve_at_0( _S234, _S234, _S234 );
    var _S236 : bool = !((_S225.value0_13.value1_4.mode_0) == u32(2));
    var _runFlag_0 : bool;
    var _S237 : bool;
    var _S238 : f32;
    var _S239 : s_bwdCallableCtx_curve_at_0;
    var _S240 : s_bwdCallableCtx_curve_at_0;
    var _S241 : s_bwdCallableCtx_curve_at_0;
    var _S242 : s_bwdCallableCtx_curve_at_0;
    if(_S236)
    {
        var _S243 : bool = (_S225.value0_13.value1_4.mode_0) == u32(1);
        if(_S243)
        {
            var _S244 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S244.value0_9 = _S225.value0_13.value1_4.r_0;
            _S244.value1_2 = _S225.value0_13.value2_4;
            _S244.value2_2 = _S225.value0_13.value3_3;
            _S244.value3_2 = _S225.value0_13.value4_2;
            _runFlag_0 = false;
            _S238 = _S225.value0_13.value1_4.r_0.v_0;
            _S239.value0_11 = _S244;
            _S239.value1_3 = _S225.value1_6.value1_5;
        }
        else
        {
            _runFlag_0 = _S236;
            _S238 = 0.0f;
            _S239.value0_11 = _S233;
            _S239.value1_3 = _S235;
        }
        if(_runFlag_0)
        {
            var _S245 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S245.value0_9 = _S225.value0_13.value1_4.r_0;
            _S245.value1_2 = _S225.value0_13.value2_4;
            _S245.value2_2 = _S225.value0_13.value3_3;
            _S245.value3_2 = _S225.value0_13.value4_2;
            var _S246 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S246.value0_9 = _S225.value0_13.value1_4.g_0;
            _S246.value1_2 = _S225.value0_13.value2_4;
            _S246.value2_2 = _S225.value0_13.value3_3;
            _S246.value3_2 = _S225.value0_13.value4_2;
            var _S247 : s_paramCtx_s_bwdCallableCtx_curve_at_0;
            _S247.value0_9 = _S225.value0_13.value1_4.b_0;
            _S247.value1_2 = _S225.value0_13.value2_4;
            _S247.value2_2 = _S225.value0_13.value3_3;
            _S247.value3_2 = _S225.value0_13.value4_2;
            _S240.value0_11 = _S247;
            _S240.value1_3 = _S225.value1_6.value4_3;
            _S241.value0_11 = _S246;
            _S241.value1_3 = _S225.value1_6.value3_4;
            _S242.value0_11 = _S245;
            _S242.value1_3 = _S225.value1_6.value2_5;
        }
        else
        {
            _S240.value0_11 = _S233;
            _S240.value1_3 = _S235;
            _S241.value0_11 = _S233;
            _S241.value1_3 = _S235;
            _S242.value0_11 = _S233;
            _S242.value1_3 = _S235;
        }
        var _S248 : s_bwdCallableCtx_curve_at_0 = _S239;
        _S239 = _S240;
        _S240 = _S241;
        _S241 = _S242;
        _S237 = _S243;
        _S242 = _S248;
    }
    else
    {
        _runFlag_0 = false;
        _S239.value0_11 = _S233;
        _S239.value1_3 = _S235;
        _S240.value0_11 = _S233;
        _S240.value1_3 = _S235;
        _S241.value0_11 = _S233;
        _S241.value1_3 = _S235;
        _S237 = false;
        _S238 = 0.0f;
        _S242.value0_11 = _S233;
        _S242.value1_3 = _S235;
    }
    var _S249 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var _S250 : Gradient_0;
    if(_S236)
    {
        var _S251 : vec3<f32>;
        if(_runFlag_0)
        {
            var _S252 : Gradient_0;
            _S252.s0_0 = 0.0f;
            _S252.s1_0 = 0.0f;
            _S252.s2_0 = 0.0f;
            _S252.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S239, &(_S252), _S227[i32(2)]);
            var _S253 : Gradient_0;
            _S253.s0_0 = 0.0f;
            _S253.s1_0 = 0.0f;
            _S253.s2_0 = 0.0f;
            _S253.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S240, &(_S253), _S227[i32(1)]);
            var _S254 : Gradient_0;
            _S254.s0_0 = 0.0f;
            _S254.s1_0 = 0.0f;
            _S254.s2_0 = 0.0f;
            _S254.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S241, &(_S254), _S227[i32(0)]);
            var _S255 : Gradient_0 = Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(Gradient_x24_syn_dadd_0(_S252, _S253), _S254), _S249);
            _S251 = _S234;
            _S250 = _S255;
        }
        else
        {
            _S251 = _S227;
            _S250 = _S249;
        }
        if(_S237)
        {
            var _S256 : vec3<f32> = _S225.value0_13.value0_12 * _S251;
            var _S257 : f32 = (_S256[i32(0)] + _S256[i32(1)] + _S256[i32(2)]) / _S238;
            var _S258 : Gradient_0;
            _S258.s0_0 = 0.0f;
            _S258.s1_0 = 0.0f;
            _S258.s2_0 = 0.0f;
            _S258.s3_0 = 0.0f;
            s_bwdProp_curve_at_0(_S242, &(_S258), _S257);
            _S250 = Gradient_x24_syn_dadd_0(_S258, _S250);
        }
    }
    else
    {
        _S250 = _S249;
    }
    (*_S226) = _S250;
    return;
}

fn locate_0( _S259 : u32,  _S260 : f32) -> Point_0
{
    var segment_1 : u32;
    var _S261 : vec4<u32> = params_0.rgb_curve_0.count_0;
    var base_0 : u32 = _S259 * u32(20);
    var _S262 : u32 = params_0.rgb_curve_0.count_0[_S259] - u32(2);
    var k_0 : u32 = u32(0);
    loop
    {
        if(((k_0 + u32(2)) < (_S261[_S259])))
        {
        }
        else
        {
            segment_1 = _S262;
            break;
        }
        if((_S260 < (knots_0[base_0 + k_0 + u32(1)].x)))
        {
            segment_1 = k_0;
            break;
        }
        k_0 = k_0 + u32(1);
    }
    var point_0 : Point_0;
    point_0.curve_1 = _S259;
    point_0.segment_0 = segment_1;
    var _S263 : i32;
    if((_S260 < (knots_0[base_0].x)))
    {
        _S263 = i32(1);
    }
    else
    {
        _S263 = i32(0);
    }
    point_0.below_0 = u32(_S263);
    if((_S260 >= (knots_0[base_0 + _S261[_S259] - u32(1)].x)))
    {
        _S263 = i32(1);
    }
    else
    {
        _S263 = i32(0);
    }
    point_0.above_0 = u32(_S263);
    point_0.v_0 = _S260;
    return point_0;
}

fn locate_pixel_0( _S264 : vec3<f32>) -> Lookup_0
{
    var l_0 : Lookup_0;
    if((params_0.rgb_curve_0.autoscale_0) == u32(1))
    {
        l_0.mode_0 = u32(0);
        l_0.r_0 = locate_0(u32(0), _S264.x);
        l_0.g_0 = locate_0(u32(1), _S264.y);
        l_0.b_0 = locate_0(u32(2), _S264.z);
    }
    else
    {
        var _S265 : u32 = params_0.rgb_curve_0.preserve_colors_0;
        if((params_0.rgb_curve_0.preserve_colors_0) == u32(0))
        {
            l_0.mode_0 = u32(0);
            l_0.r_0 = locate_0(u32(0), _S264.x);
            l_0.g_0 = locate_0(u32(0), _S264.y);
            l_0.b_0 = locate_0(u32(0), _S264.z);
        }
        else
        {
            var norm_1 : f32 = rgb_norm_0(_S264, _S265, params_0.rgb_curve_0.luminance_0.xyz);
            var _S266 : u32;
            if((norm_1 > 0.0f))
            {
                _S266 = u32(1);
            }
            else
            {
                _S266 = u32(2);
            }
            l_0.mode_0 = _S266;
            var _S267 : Point_0 = locate_0(u32(0), norm_1);
            l_0.r_0 = _S267;
            l_0.g_0 = _S267;
            l_0.b_0 = _S267;
        }
    }
    return l_0;
}

fn slotted_0( _S268 : f32,  _S269 : u32,  _S270 : u32,  _S271 : u32,  _S272 : bool,  _S273 : Gradient_0) -> f32
{
    if(!_S272)
    {
        return _S268;
    }
    var _S274 : vec4<u32> = params_0.rgb_curve_0.gradient_curve_0;
    var _S275 : bool;
    if((params_0.rgb_curve_0.gradient_curve_0.x) == _S269)
    {
        _S275 = (params_0.rgb_curve_0.gradient_node_0.x) == _S270;
    }
    else
    {
        _S275 = false;
    }
    if(_S275)
    {
        _S275 = (params_0.rgb_curve_0.gradient_kind_0.x) == _S271;
    }
    else
    {
        _S275 = false;
    }
    var _S276 : f32;
    if(_S275)
    {
        _S276 = _S273.s0_0;
    }
    else
    {
        _S276 = _S268;
    }
    if((_S274.y) == _S269)
    {
        _S275 = (params_0.rgb_curve_0.gradient_node_0.y) == _S270;
    }
    else
    {
        _S275 = false;
    }
    if(_S275)
    {
        _S275 = (params_0.rgb_curve_0.gradient_kind_0.y) == _S271;
    }
    else
    {
        _S275 = false;
    }
    if(_S275)
    {
        _S276 = _S273.s1_0;
    }
    if((_S274.z) == _S269)
    {
        _S275 = (params_0.rgb_curve_0.gradient_node_0.z) == _S270;
    }
    else
    {
        _S275 = false;
    }
    if(_S275)
    {
        _S275 = (params_0.rgb_curve_0.gradient_kind_0.z) == _S271;
    }
    else
    {
        _S275 = false;
    }
    if(_S275)
    {
        _S276 = _S273.s2_0;
    }
    if((_S274.w) == _S269)
    {
        _S275 = (params_0.rgb_curve_0.gradient_node_0.w) == _S270;
    }
    else
    {
        _S275 = false;
    }
    if(_S275)
    {
        _S275 = (params_0.rgb_curve_0.gradient_kind_0.w) == _S271;
    }
    else
    {
        _S275 = false;
    }
    if(_S275)
    {
        _S276 = _S273.s3_0;
    }
    return _S276;
}

fn knot_0( _S277 : u32,  _S278 : u32,  _S279 : bool,  _S280 : Gradient_0) -> vec3<f32>
{
    var t_1 : vec4<f32> = knots_0[_S277 * u32(20) + _S278];
    return vec3<f32>(slotted_0(t_1.x, _S277, _S278, u32(0), _S279, _S280), slotted_0(t_1.y, _S277, _S278, u32(1), _S279, _S280), slotted_0(t_1.z, _S277, _S278, u32(2), _S279, _S280));
}

fn curve_at_0( _S281 : Point_0,  _S282 : bool,  _S283 : Gradient_0) -> f32
{
    if((_S281.above_0) != u32(0))
    {
        var x_last_1 : f32 = knot_0(_S281.curve_1, params_0.rgb_curve_0.count_0[_S281.curve_1] - u32(1), _S282, _S283).x;
        var _S284 : f32 = max(log2(max(_S281.v_0, x_last_1)) - log2(x_last_1), 0.0f);
        var limit_1 : f32 = 64.0f / max(_S284, 9.99999968265522539e-21f);
        return slotted_0(params_0.rgb_curve_0.end_value_0[_S281.curve_1], _S281.curve_1, u32(0), u32(3), _S282, _S283) * exp2(clamp(slotted_0(params_0.rgb_curve_0.end_power_0[_S281.curve_1], _S281.curve_1, u32(0), u32(4), _S282, _S283), - limit_1, limit_1) * _S284);
    }
    var _S285 : vec3<f32> = knot_0(_S281.curve_1, _S281.segment_0, _S282, _S283);
    var _S286 : vec3<f32> = knot_0(_S281.curve_1, _S281.segment_0 + u32(1), _S282, _S283);
    var _S287 : f32 = _S285.x;
    var h_1 : f32 = _S286.x - _S287;
    var _S288 : f32;
    if((_S281.below_0) != u32(0))
    {
        _S288 = 0.0f;
    }
    else
    {
        _S288 = _S281.v_0 - _S287;
    }
    var t_2 : f32 = _S288 / h_1;
    var t2_1 : f32 = t_2 * t_2;
    var t3_1 : f32 = t_2 * t2_1;
    var _S289 : f32 = 3.0f * t2_1;
    return clamp((2.0f * t3_1 - _S289 + 1.0f) * _S285.y + (t3_1 - 2.0f * t2_1 + t_2) * h_1 * _S285.z + (-2.0f * t3_1 + _S289) * _S286.y + (t3_1 - t2_1) * h_1 * _S286.z, 0.0f, 1.0f);
}

fn rgb_curve_1( _S290 : vec3<f32>,  _S291 : Lookup_0,  _S292 : bool,  _S293 : Gradient_0) -> vec3<f32>
{
    if((_S291.mode_0) == u32(2))
    {
        return _S290;
    }
    if((_S291.mode_0) == u32(1))
    {
        return _S290 * vec3<f32>((curve_at_0(_S291.r_0, _S292, _S293) / _S291.r_0.v_0));
    }
    return vec3<f32>(curve_at_0(_S291.r_0, _S292, _S293), curve_at_0(_S291.g_0, _S292, _S293), curve_at_0(_S291.b_0, _S292, _S293));
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S294 : u32 = id_0.x;
    var _S295 : bool;
    if((_S294 >= (params_0.pass_0.width_0)))
    {
        _S295 = true;
    }
    else
    {
        _S295 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S295)
    {
        return;
    }
    var i_0 : u32 = id_0.y * params_0.pass_0.width_0 + _S294;
    var _S296 : Gradient_0 = Gradient_x24init_0(0.0f, 0.0f, 0.0f, 0.0f);
    var pixel_0 : vec4<f32> = input_0[i_0];
    var rgb_1 : vec3<f32> = pixel_0.xyz;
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
        var _S297 : vec3<f32> = rgb_curve_1(rgb_1, locate_pixel_0(rgb_1), false, _S296);
        var _S298 : u32 = k_1 + u32(1);
        rgb_1 = _S297;
        k_1 = _S298;
    }
    output_0[i_0] = vec4<f32>(rgb_1, pixel_0.w);
    return;
}

var<workgroup> shared_counts_0 : array<atomic<u32>, i32(2048)>;

fn histogram_bin_0( encoded_0 : f32) -> u32
{
    return min(u32(clamp(encoded_0 * 256.0f, 0.0f, 255.0f)), u32(255));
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
    var _S299 : f32 = lab_f_0(x_6.y);
    return vec3<f32>(116.0f * _S299 - 16.0f, 500.0f * (lab_f_0(x_6.x) - _S299), -200.0f * (lab_f_0(x_6.z) - _S299));
}

fn compensated_0( _S300 : f32) -> f32
{
    return xyz_to_lab_d50_0(vec3<f32>(0.0f, _S300 / params_0.rgb_curve_0.white_0, 0.0f)).x / 100.0f;
}

fn count_value_0( _S301 : f32,  _S302 : u32)
{
    var _S303 : u32 = atomicAdd(&(shared_counts_0[_S302 * u32(256) + histogram_bin_0(_S301)]), u32(1));
    var _S304 : u32 = atomicAdd(&(shared_counts_0[(u32(4) + _S302) * u32(256) + histogram_bin_0(compensated_0(_S301))]), u32(1));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn input_histogram(@builtin(workgroup_id) group_0 : vec3<u32>, @builtin(local_invocation_id) local_0 : vec3<u32>, @builtin(local_invocation_index) index_0 : u32)
{
    var h_2 : u32 = u32(0);
    loop
    {
        if((h_2 < u32(8)))
        {
        }
        else
        {
            break;
        }
        atomicStore(&(shared_counts_0[h_2 * u32(256) + index_0]), u32(0));
        h_2 = h_2 + u32(1);
    }
    workgroupBarrier();
    var _S305 : u32 = params_0.rgb_curve_0.input_width_0;
    var _S306 : u32 = params_0.rgb_curve_0.input_height_0;
    var _S307 : vec2<u32> = group_0.xy * vec2<u32>(u32(64)) + local_0.xy;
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
            var at_0 : vec2<u32> = _S307 + vec2<u32>(bx_0, by_0) * vec2<u32>(u32(16));
            var _S308 : u32 = at_0.x;
            var _S309 : bool;
            if((_S308 < _S305))
            {
                _S309 = ((at_0.y) < _S306);
            }
            else
            {
                _S309 = false;
            }
            if(_S309)
            {
                var rgb_2 : vec3<f32> = input_0[at_0.y * _S305 + _S308].xyz;
                count_value_0(rgb_2.x, u32(0));
                count_value_0(rgb_2.y, u32(1));
                count_value_0(rgb_2.z, u32(2));
                count_value_0(dot(params_0.rgb_curve_0.luminance_0.xyz, rgb_2), u32(3));
            }
            bx_0 = bx_0 + u32(1);
        }
        by_0 = by_0 + u32(1);
    }
    workgroupBarrier();
    h_2 = u32(0);
    loop
    {
        if((h_2 < u32(8)))
        {
        }
        else
        {
            break;
        }
        var bin_0 : u32 = h_2 * u32(256) + index_0;
        var count_1 : u32 = atomicLoad(&(shared_counts_0[bin_0]));
        if(count_1 != u32(0))
        {
            var _S310 : u32 = atomicAdd(&(counts_0[bin_0]), count_1);
        }
        h_2 = h_2 + u32(1);
    }
    return;
}

fn slot_value_0( _S311 : u32,  _S312 : u32,  _S313 : u32) -> f32
{
    if(_S313 == u32(3))
    {
        return params_0.rgb_curve_0.end_value_0[_S311];
    }
    if(_S313 == u32(4))
    {
        return params_0.rgb_curve_0.end_power_0[_S311];
    }
    var knot_1 : vec4<f32> = knots_0[_S311 * u32(20) + _S312];
    var _S314 : f32;
    if(_S313 == u32(0))
    {
        _S314 = knot_1.x;
    }
    else
    {
        if(_S313 == u32(1))
        {
            _S314 = knot_1.y;
        }
        else
        {
            _S314 = knot_1.z;
        }
    }
    return _S314;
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

fn s_apply_slotted_1( _S315 : f32,  _S316 : u32,  _S317 : u32,  _S318 : u32,  _S319 : bool,  _S320 : Gradient_0) -> Tuple_4
{
    var _S321 : f32;
    if(!!_S319)
    {
        var _S322 : vec4<u32> = params_0.rgb_curve_0.gradient_curve_0;
        var _S323 : bool;
        if((params_0.rgb_curve_0.gradient_curve_0.x) == _S316)
        {
            _S323 = (params_0.rgb_curve_0.gradient_node_0.x) == _S317;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S323 = (params_0.rgb_curve_0.gradient_kind_0.x) == _S318;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S321 = _S320.s0_0;
        }
        else
        {
            _S321 = _S315;
        }
        if((_S322.y) == _S316)
        {
            _S323 = (params_0.rgb_curve_0.gradient_node_0.y) == _S317;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S323 = (params_0.rgb_curve_0.gradient_kind_0.y) == _S318;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S321 = _S320.s1_0;
        }
        if((_S322.z) == _S316)
        {
            _S323 = (params_0.rgb_curve_0.gradient_node_0.z) == _S317;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S323 = (params_0.rgb_curve_0.gradient_kind_0.z) == _S318;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S321 = _S320.s2_0;
        }
        if((_S322.w) == _S316)
        {
            _S323 = (params_0.rgb_curve_0.gradient_node_0.w) == _S317;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S323 = (params_0.rgb_curve_0.gradient_kind_0.w) == _S318;
        }
        else
        {
            _S323 = false;
        }
        if(_S323)
        {
            _S321 = _S320.s3_0;
        }
    }
    else
    {
        _S321 = _S315;
    }
    var _S324 : Tuple_4;
    _S324.value0_4 = _S321;
    return _S324;
}

fn s_apply_knot_0( _S325 : u32,  _S326 : u32,  _S327 : bool,  _S328 : Gradient_0) -> Tuple_7
{
    var t_3 : vec4<f32> = knots_0[_S325 * u32(20) + _S326];
    var _S329 : Tuple_7;
    _S329.value0_16 = vec3<f32>(s_apply_slotted_1(t_3.x, _S325, _S326, u32(0), _S327, _S328).value0_4, s_apply_slotted_1(t_3.y, _S325, _S326, u32(1), _S327, _S328).value0_4, s_apply_slotted_1(t_3.z, _S325, _S326, u32(2), _S327, _S328).value0_4);
    return _S329;
}

fn s_apply_curve_at_0( _S330 : Point_0,  _S331 : bool,  _S332 : Gradient_0) -> Tuple_6
{
    var _S333 : vec3<f32> = vec3<f32>(0.0f);
    var _S334 : s_minCtx_s_bwdCallableCtx_curve_at_0;
    _S334.value0_10 = _S333;
    _S334.value2_3 = _S333;
    _S334.value4_1 = _S333;
    var _S335 : bool = (_S330.above_0) != u32(0);
    var _S336 : f32;
    if(_S335)
    {
        var _S337 : Tuple_7 = s_apply_knot_0(_S330.curve_1, params_0.rgb_curve_0.count_0[_S330.curve_1] - u32(1), _S331, _S332);
        _S334.value0_10 = _S337.value0_16;
        var x_last_2 : f32 = _S337.value0_16.x;
        var _S338 : Tuple_3 = s_apply_max_0(s_apply_log2_0(s_apply_max_0(_S330.v_0, x_last_2).value0_3).value0_2 - s_apply_log2_0(x_last_2).value0_2, 0.0f);
        var limit_2 : f32 = 64.0f / s_apply_max_0(_S338.value0_3, 9.99999968265522539e-21f).value0_3;
        _S336 = s_apply_slotted_1(params_0.rgb_curve_0.end_value_0[_S330.curve_1], _S330.curve_1, u32(0), u32(3), _S331, _S332).value0_4 * s_apply_exp2_0(s_apply_clamp_0(s_apply_slotted_1(params_0.rgb_curve_0.end_power_0[_S330.curve_1], _S330.curve_1, u32(0), u32(4), _S331, _S332).value0_4, - limit_2, limit_2).value0_1 * _S338.value0_3).value0_0;
    }
    var _S339 : bool = !_S335;
    if(_S339)
    {
        var _S340 : Tuple_7 = s_apply_knot_0(_S330.curve_1, _S330.segment_0, _S331, _S332);
        _S334.value2_3 = _S340.value0_16;
        var _S341 : Tuple_7 = s_apply_knot_0(_S330.curve_1, _S330.segment_0 + u32(1), _S331, _S332);
        _S334.value4_1 = _S341.value0_16;
        var _S342 : f32 = _S340.value0_16.x;
        var h_3 : f32 = _S341.value0_16.x - _S342;
        if((_S330.below_0) != u32(0))
        {
            _S336 = 0.0f;
        }
        else
        {
            _S336 = _S330.v_0 - _S342;
        }
        var t_4 : f32 = _S336 / h_3;
        var t2_2 : f32 = t_4 * t_4;
        var t3_2 : f32 = t_4 * t2_2;
        var _S343 : f32 = 3.0f * t2_2;
        _S336 = s_apply_clamp_0((2.0f * t3_2 - _S343 + 1.0f) * _S340.value0_16.y + (t3_2 - 2.0f * t2_2 + t_4) * h_3 * _S340.value0_16.z + (-2.0f * t3_2 + _S343) * _S341.value0_16.y + (t3_2 - t2_2) * h_3 * _S341.value0_16.z, 0.0f, 1.0f).value0_1;
    }
    var _S344 : Tuple_6;
    _S344.value0_15 = _S336;
    _S344.value1_8 = _S334;
    return _S344;
}

fn s_apply_rgb_curve_0( _S345 : vec3<f32>,  _S346 : Lookup_0,  _S347 : bool,  _S348 : Gradient_0) -> Tuple_5
{
    var _S349 : vec3<f32> = vec3<f32>(0.0f);
    var _S350 : s_minCtx_s_bwdCallableCtx_curve_at_0 = s_minCtx_s_bwdCallableCtx_curve_at_0( _S349, _S349, _S349 );
    var _S351 : s_minCtx_s_bwdCallableCtx_rgb_curve_0;
    _S351.value1_5 = _S350;
    _S351.value2_5 = _S350;
    _S351.value3_4 = _S350;
    _S351.value4_3 = _S350;
    var _S352 : bool = !((_S346.mode_0) == u32(2));
    var _S353 : vec3<f32>;
    if(_S352)
    {
        var _runFlag_1 : bool;
        if((_S346.mode_0) == u32(1))
        {
            var _S354 : Tuple_6 = s_apply_curve_at_0(_S346.r_0, _S347, _S348);
            _S351.value1_5 = _S354.value1_8;
            var _S355 : vec3<f32> = _S345 * vec3<f32>((_S354.value0_15 / _S346.r_0.v_0));
            _runFlag_1 = false;
            _S353 = _S355;
        }
        else
        {
            _runFlag_1 = _S352;
            _S353 = _S345;
        }
        if(_runFlag_1)
        {
            var _S356 : Tuple_6 = s_apply_curve_at_0(_S346.r_0, _S347, _S348);
            _S351.value2_5 = _S356.value1_8;
            var _S357 : Tuple_6 = s_apply_curve_at_0(_S346.g_0, _S347, _S348);
            _S351.value3_4 = _S357.value1_8;
            var _S358 : Tuple_6 = s_apply_curve_at_0(_S346.b_0, _S347, _S348);
            _S351.value4_3 = _S358.value1_8;
            _S353 = vec3<f32>(_S356.value0_15, _S357.value0_15, _S358.value0_15);
        }
    }
    else
    {
        _S353 = _S345;
    }
    var _S359 : Tuple_5;
    _S359.value0_14 = _S353;
    _S359.value1_7 = _S351;
    return _S359;
}

fn _S360( _S361 : vec3<f32>,  _S362 : Lookup_0,  _S363 : bool,  _S364 : ptr<function, DiffPair_Gradient_0>,  _S365 : vec3<f32>)
{
    var _S366 : Tuple_5 = s_apply_rgb_curve_0(_S361, _S362, _S363, (*_S364).primal_0);
    var _S367 : s_paramCtx_s_bwdCallableCtx_rgb_curve_0;
    _S367.value0_12 = _S361;
    _S367.value1_4 = _S362;
    _S367.value2_4.luminance_0 = params_0.rgb_curve_0.luminance_0;
    _S367.value2_4.count_0 = params_0.rgb_curve_0.count_0;
    _S367.value2_4.end_value_0 = params_0.rgb_curve_0.end_value_0;
    _S367.value2_4.end_power_0 = params_0.rgb_curve_0.end_power_0;
    _S367.value2_4.autoscale_0 = params_0.rgb_curve_0.autoscale_0;
    _S367.value2_4.preserve_colors_0 = params_0.rgb_curve_0.preserve_colors_0;
    _S367.value2_4.pad0_0 = params_0.rgb_curve_0.pad0_0;
    _S367.value2_4.pad1_0 = params_0.rgb_curve_0.pad1_0;
    _S367.value2_4.gradient_curve_0 = params_0.rgb_curve_0.gradient_curve_0;
    _S367.value2_4.gradient_node_0 = params_0.rgb_curve_0.gradient_node_0;
    _S367.value2_4.gradient_kind_0 = params_0.rgb_curve_0.gradient_kind_0;
    _S367.value2_4.input_width_0 = params_0.rgb_curve_0.input_width_0;
    _S367.value2_4.input_height_0 = params_0.rgb_curve_0.input_height_0;
    _S367.value2_4.white_0 = params_0.rgb_curve_0.white_0;
    _S367.value2_4.pad2_0 = params_0.rgb_curve_0.pad2_0;
    _S367.value3_3 = _S363;
    _S367.value4_2 = (*_S364).primal_0;
    var _S368 : s_bwdCallableCtx_rgb_curve_0 = s_bwdCallableCtx_rgb_curve_0( _S367, _S366.value1_7 );
    var _S369 : Gradient_0 = (*_S364).differential_0;
    s_bwdProp_rgb_curve_0(_S368, &(_S369), _S365);
    (*_S364).differential_0 = _S369;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn rgbcurve_backward(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S370 : u32 = id_1.x;
    var _S371 : bool;
    if((_S370 >= (params_0.pass_0.width_0)))
    {
        _S371 = true;
    }
    else
    {
        _S371 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S371)
    {
        return;
    }
    var i_1 : u32 = id_1.y * params_0.pass_0.width_0 + _S370;
    var rgb_3 : vec3<f32> = input_0[i_1].xyz;
    var _S372 : Gradient_0 = Gradient_x24_syn_dzero_0();
    var g_2 : DiffPair_Gradient_0;
    g_2.primal_0 = gradient_0();
    g_2.differential_0 = _S372;
    _S360(rgb_3, locate_pixel_0(rgb_3), true, &(g_2), derivative_in_0[i_1].xyz);
    derivative_out_0[i_1] = vec4<f32>(g_2.differential_0.s0_0, g_2.differential_0.s1_0, g_2.differential_0.s2_0, g_2.differential_0.s3_0);
    return;
}

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn s_fwd_slotted_0( _S373 : DiffPair_float_0,  _S374 : u32,  _S375 : u32,  _S376 : u32,  _S377 : bool,  _S378 : DiffPair_Gradient_0) -> DiffPair_float_0
{
    if(!_S377)
    {
        var _S379 : DiffPair_float_0 = DiffPair_float_0( _S373.primal_0, _S373.differential_0 );
        return _S379;
    }
    var _S380 : vec4<u32> = params_0.rgb_curve_0.gradient_curve_0;
    var _S381 : bool;
    if((params_0.rgb_curve_0.gradient_curve_0.x) == _S374)
    {
        _S381 = (params_0.rgb_curve_0.gradient_node_0.x) == _S375;
    }
    else
    {
        _S381 = false;
    }
    if(_S381)
    {
        _S381 = (params_0.rgb_curve_0.gradient_kind_0.x) == _S376;
    }
    else
    {
        _S381 = false;
    }
    var _S382 : f32;
    var _S383 : f32;
    if(_S381)
    {
        _S382 = _S378.primal_0.s0_0;
        _S383 = _S378.differential_0.s0_0;
    }
    else
    {
        _S382 = _S373.primal_0;
        _S383 = _S373.differential_0;
    }
    if((_S380.y) == _S374)
    {
        _S381 = (params_0.rgb_curve_0.gradient_node_0.y) == _S375;
    }
    else
    {
        _S381 = false;
    }
    if(_S381)
    {
        _S381 = (params_0.rgb_curve_0.gradient_kind_0.y) == _S376;
    }
    else
    {
        _S381 = false;
    }
    if(_S381)
    {
        _S382 = _S378.primal_0.s1_0;
        _S383 = _S378.differential_0.s1_0;
    }
    if((_S380.z) == _S374)
    {
        _S381 = (params_0.rgb_curve_0.gradient_node_0.z) == _S375;
    }
    else
    {
        _S381 = false;
    }
    if(_S381)
    {
        _S381 = (params_0.rgb_curve_0.gradient_kind_0.z) == _S376;
    }
    else
    {
        _S381 = false;
    }
    if(_S381)
    {
        _S382 = _S378.primal_0.s2_0;
        _S383 = _S378.differential_0.s2_0;
    }
    if((_S380.w) == _S374)
    {
        _S381 = (params_0.rgb_curve_0.gradient_node_0.w) == _S375;
    }
    else
    {
        _S381 = false;
    }
    if(_S381)
    {
        _S381 = (params_0.rgb_curve_0.gradient_kind_0.w) == _S376;
    }
    else
    {
        _S381 = false;
    }
    if(_S381)
    {
        _S382 = _S378.primal_0.s3_0;
        _S383 = _S378.differential_0.s3_0;
    }
    var _S384 : DiffPair_float_0 = DiffPair_float_0( _S382, _S383 );
    return _S384;
}

fn s_fwd_knot_0( _S385 : u32,  _S386 : u32,  _S387 : bool,  _S388 : DiffPair_Gradient_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var t_5 : vec4<f32> = knots_0[_S385 * u32(20) + _S386];
    var _S389 : DiffPair_float_0 = DiffPair_float_0( t_5.x, 0.0f );
    var _S390 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S388.primal_0, _S388.differential_0 );
    var _S391 : DiffPair_float_0 = s_fwd_slotted_0(_S389, _S385, _S386, u32(0), _S387, _S390);
    var _S392 : DiffPair_float_0 = DiffPair_float_0( t_5.y, 0.0f );
    var _S393 : DiffPair_float_0 = s_fwd_slotted_0(_S392, _S385, _S386, u32(1), _S387, _S390);
    var _S394 : DiffPair_float_0 = DiffPair_float_0( t_5.z, 0.0f );
    var _S395 : DiffPair_float_0 = s_fwd_slotted_0(_S394, _S385, _S386, u32(2), _S387, _S390);
    var _S396 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S391.primal_0, _S393.primal_0, _S395.primal_0), vec3<f32>(_S391.differential_0, _S393.differential_0, _S395.differential_0) );
    return _S396;
}

fn s_fwd_curve_at_0( _S397 : Point_0,  _S398 : bool,  _S399 : DiffPair_Gradient_0) -> DiffPair_float_0
{
    if((_S397.above_0) != u32(0))
    {
        var _S400 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S399.primal_0, _S399.differential_0 );
        var _S401 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_knot_0(_S397.curve_1, params_0.rgb_curve_0.count_0[_S397.curve_1] - u32(1), _S398, _S400);
        var _S402 : DiffPair_float_0 = DiffPair_float_0( params_0.rgb_curve_0.end_value_0[_S397.curve_1], 0.0f );
        var _S403 : DiffPair_float_0 = s_fwd_slotted_0(_S402, _S397.curve_1, u32(0), u32(3), _S398, _S400);
        var _S404 : DiffPair_float_0 = DiffPair_float_0( params_0.rgb_curve_0.end_power_0[_S397.curve_1], 0.0f );
        var _S405 : DiffPair_float_0 = s_fwd_slotted_0(_S404, _S397.curve_1, u32(0), u32(4), _S398, _S400);
        var _S406 : DiffPair_float_0 = DiffPair_float_0( _S397.v_0, 0.0f );
        var _S407 : DiffPair_float_0 = DiffPair_float_0( _S401.primal_0.x, _S401.differential_0.x );
        var _S408 : DiffPair_float_0 = _d_max_1(_S406, _S407);
        var _S409 : DiffPair_float_0 = DiffPair_float_0( _S408.primal_0, _S408.differential_0 );
        var _S410 : DiffPair_float_0 = _d_log2_1(_S409);
        var _S411 : DiffPair_float_0 = _d_log2_1(_S407);
        var _S412 : DiffPair_float_0 = DiffPair_float_0( _S410.primal_0 - _S411.primal_0, _S410.differential_0 - _S411.differential_0 );
        var _S413 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
        var _S414 : DiffPair_float_0 = _d_max_1(_S412, _S413);
        var _S415 : DiffPair_float_0 = DiffPair_float_0( _S414.primal_0, _S414.differential_0 );
        var _S416 : DiffPair_float_0 = DiffPair_float_0( 9.99999968265522539e-21f, 0.0f );
        var _S417 : DiffPair_float_0 = _d_max_1(_S415, _S416);
        var limit_3 : f32 = 64.0f / _S417.primal_0;
        var s_diff_limit_0 : f32 = (0.0f - 64.0f * _S417.differential_0) / (_S417.primal_0 * _S417.primal_0);
        var _S418 : DiffPair_float_0 = DiffPair_float_0( _S405.primal_0, _S405.differential_0 );
        var _S419 : DiffPair_float_0 = DiffPair_float_0( - limit_3, - s_diff_limit_0 );
        var _S420 : DiffPair_float_0 = DiffPair_float_0( limit_3, s_diff_limit_0 );
        var _S421 : DiffPair_float_0 = _d_clamp_1(_S418, _S419, _S420);
        var _S422 : DiffPair_float_0 = DiffPair_float_0( _S421.primal_0 * _S414.primal_0, _S421.differential_0 * _S414.primal_0 + _S414.differential_0 * _S421.primal_0 );
        var _S423 : DiffPair_float_0 = _d_exp2_1(_S422);
        var _S424 : DiffPair_float_0 = DiffPair_float_0( _S403.primal_0 * _S423.primal_0, _S403.differential_0 * _S423.primal_0 + _S423.differential_0 * _S403.primal_0 );
        return _S424;
    }
    var _S425 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S399.primal_0, _S399.differential_0 );
    var _S426 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_knot_0(_S397.curve_1, _S397.segment_0, _S398, _S425);
    var _S427 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_knot_0(_S397.curve_1, _S397.segment_0 + u32(1), _S398, _S425);
    var _S428 : f32 = _S426.primal_0.x;
    var _S429 : f32 = _S426.differential_0.x;
    var h_4 : f32 = _S427.primal_0.x - _S428;
    var s_diff_h_0 : f32 = _S427.differential_0.x - _S429;
    var _S430 : f32;
    var _S431 : f32;
    if((_S397.below_0) != u32(0))
    {
        _S430 = 0.0f;
        _S431 = 0.0f;
    }
    else
    {
        var _S432 : f32 = 0.0f - _S429;
        _S430 = _S397.v_0 - _S428;
        _S431 = _S432;
    }
    var t_6 : f32 = _S430 / h_4;
    var s_diff_t_0 : f32 = (_S431 * h_4 - _S430 * s_diff_h_0) / (h_4 * h_4);
    var t2_3 : f32 = t_6 * t_6;
    var _S433 : f32 = s_diff_t_0 * t_6;
    var s_diff_t2_0 : f32 = _S433 + _S433;
    var t3_3 : f32 = t_6 * t2_3;
    var s_diff_t3_0 : f32 = s_diff_t_0 * t2_3 + s_diff_t2_0 * t_6;
    var _S434 : f32 = 3.0f * t2_3;
    var _S435 : f32 = s_diff_t2_0 * 3.0f;
    var _S436 : f32 = 2.0f * t3_3 - _S434 + 1.0f;
    var _S437 : f32 = _S426.primal_0.y;
    var _S438 : f32 = t3_3 - 2.0f * t2_3 + t_6;
    var _S439 : f32 = _S438 * h_4;
    var _S440 : f32 = _S426.primal_0.z;
    var _S441 : f32 = -2.0f * t3_3 + _S434;
    var _S442 : f32 = _S427.primal_0.y;
    var _S443 : f32 = t3_3 - t2_3;
    var _S444 : f32 = _S443 * h_4;
    var _S445 : f32 = _S427.primal_0.z;
    var _S446 : DiffPair_float_0 = DiffPair_float_0( _S436 * _S437 + _S439 * _S440 + _S441 * _S442 + _S444 * _S445, (s_diff_t3_0 * 2.0f - _S435) * _S437 + _S426.differential_0.y * _S436 + (((s_diff_t3_0 - s_diff_t2_0 * 2.0f + s_diff_t_0) * h_4 + s_diff_h_0 * _S438) * _S440 + _S426.differential_0.z * _S439) + ((s_diff_t3_0 * -2.0f + _S435) * _S442 + _S427.differential_0.y * _S441) + (((s_diff_t3_0 - s_diff_t2_0) * h_4 + s_diff_h_0 * _S443) * _S445 + _S427.differential_0.z * _S444) );
    var _S447 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S448 : DiffPair_float_0 = DiffPair_float_0( 1.0f, 0.0f );
    var _S449 : DiffPair_float_0 = _d_clamp_1(_S446, _S447, _S448);
    var _S450 : DiffPair_float_0 = DiffPair_float_0( _S449.primal_0, _S449.differential_0 );
    return _S450;
}

fn s_fwd_rgb_curve_0( _S451 : vec3<f32>,  _S452 : Lookup_0,  _S453 : bool,  _S454 : DiffPair_Gradient_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    if((_S452.mode_0) == u32(2))
    {
        var _S455 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S451, vec3<f32>(0.0f) );
        return _S455;
    }
    if((_S452.mode_0) == u32(1))
    {
        var _S456 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S454.primal_0, _S454.differential_0 );
        var _S457 : DiffPair_float_0 = s_fwd_curve_at_0(_S452.r_0, _S453, _S456);
        var _S458 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S451 * vec3<f32>((_S457.primal_0 / _S452.r_0.v_0)), vec3<f32>((_S457.differential_0 / _S452.r_0.v_0)) * _S451 );
        return _S458;
    }
    var _S459 : DiffPair_Gradient_0 = DiffPair_Gradient_0( _S454.primal_0, _S454.differential_0 );
    var _S460 : DiffPair_float_0 = s_fwd_curve_at_0(_S452.r_0, _S453, _S459);
    var _S461 : DiffPair_float_0 = s_fwd_curve_at_0(_S452.g_0, _S453, _S459);
    var _S462 : DiffPair_float_0 = s_fwd_curve_at_0(_S452.b_0, _S453, _S459);
    var _S463 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S460.primal_0, _S461.primal_0, _S462.primal_0), vec3<f32>(_S460.differential_0, _S461.differential_0, _S462.differential_0) );
    return _S463;
}

@compute
@workgroup_size(16, 16, 1)
fn rgbcurve_forward_diff(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S464 : u32 = id_2.x;
    var _S465 : bool;
    if((_S464 >= (params_0.pass_0.width_0)))
    {
        _S465 = true;
    }
    else
    {
        _S465 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S465)
    {
        return;
    }
    var i_2 : u32 = id_2.y * params_0.pass_0.width_0 + _S464;
    var rgb_4 : vec3<f32> = input_0[i_2].xyz;
    var v_1 : vec4<f32> = derivative_in_0[i_2];
    var direction_0 : Gradient_0;
    direction_0.s0_0 = v_1.x;
    direction_0.s1_0 = v_1.y;
    direction_0.s2_0 = v_1.z;
    direction_0.s3_0 = v_1.w;
    var _S466 : DiffPair_Gradient_0 = DiffPair_Gradient_0( gradient_0(), direction_0 );
    derivative_out_0[i_2] = vec4<f32>(s_fwd_rgb_curve_0(rgb_4, locate_pixel_0(rgb_4), true, _S466).differential_0, 0.0f);
    return;
}

