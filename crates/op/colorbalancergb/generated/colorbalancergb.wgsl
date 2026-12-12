// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/colorbalancergb.c)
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

// Generated from slang/colorbalancergb.slang by tools/build-kernels.sh. Do not edit.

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

struct ColorBalanceParams_std140_0
{
    @align(16) input_r0_0 : vec4<f32>,
    @align(16) input_r1_0 : vec4<f32>,
    @align(16) input_r2_0 : vec4<f32>,
    @align(16) output_r0_0 : vec4<f32>,
    @align(16) output_r1_0 : vec4<f32>,
    @align(16) output_r2_0 : vec4<f32>,
    @align(16) global_0 : vec4<f32>,
    @align(16) shadows_0 : vec4<f32>,
    @align(16) highlights_0 : vec4<f32>,
    @align(16) midtones_0 : vec4<f32>,
    @align(16) chroma_0 : vec4<f32>,
    @align(16) saturation_0 : vec4<f32>,
    @align(16) brilliance_0 : vec4<f32>,
    @align(16) chroma_global_0 : f32,
    @align(4) vibrance_0 : f32,
    @align(8) contrast_0 : f32,
    @align(4) saturation_global_0 : f32,
    @align(16) brilliance_global_0 : f32,
    @align(4) hue_cos_0 : f32,
    @align(8) hue_sin_0 : f32,
    @align(4) shadows_weight_0 : f32,
    @align(16) highlights_weight_0 : f32,
    @align(4) midtones_weight_0 : f32,
    @align(8) mask_grey_fulcrum_0 : f32,
    @align(4) white_fulcrum_0 : f32,
    @align(16) grey_fulcrum_0 : f32,
    @align(4) midtones_y_0 : f32,
    @align(8) l_white_0 : f32,
    @align(4) saturation_formula_0 : u32,
    @align(16) view_range_0 : vec4<f32>,
    @align(16) checker_light_0 : vec4<f32>,
    @align(16) checker_dark_0 : vec4<f32>,
    @align(16) view_0 : u32,
    @align(4) checker_size_0 : u32,
    @align(8) pad0_0 : u32,
    @align(4) pad1_0 : u32,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) color_balance_0 : ColorBalanceParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(3) @group(0) var<storage, read> gamut_lut_0 : array<f32>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

struct Tuple_0
{
     value0_0 : vec2<f32>,
};

fn s_apply_abs_0( x_0 : vec2<f32>) -> Tuple_0
{
    var _S1 : Tuple_0 = Tuple_0( abs(x_0) );
    return _S1;
}

struct s_bwdCallableCtx_abs_0
{
     _S2 : vec2<f32>,
};

struct DiffPair_vectorx3Cfloatx2C2x3E_0
{
     primal_0 : vec2<f32>,
     differential_0 : vec2<f32>,
};

fn _d_abs_vector_0( dpx_0 : ptr<function, DiffPair_vectorx3Cfloatx2C2x3E_0>,  dOut_0 : vec2<f32>)
{
    var _S3 : vec2<f32> = vec2<f32>(0.0f);
    var _S4 : vec2<f32> = select(select(vec2<f32>(-1.0f), _S3, ((*dpx_0).primal_0) == _S3), vec2<f32>(1.0f), (((*dpx_0).primal_0) > _S3)) * dOut_0;
    (*dpx_0).primal_0 = (*dpx_0).primal_0;
    (*dpx_0).differential_0 = _S4;
    return;
}

fn s_bwdProp_abs_0( ctx_0 : s_bwdCallableCtx_abs_0,  d_x_0 : ptr<function, vec2<f32>>,  d_out_0 : vec2<f32>)
{
    var _S5 : DiffPair_vectorx3Cfloatx2C2x3E_0;
    _S5.primal_0 = ctx_0._S2;
    _d_abs_vector_0(&(_S5), d_out_0);
    (*d_x_0) = _S5.differential_0;
    return;
}

struct Tuple_1
{
     value0_1 : f32,
};

fn s_apply_dot_0( x_1 : vec2<f32>,  y_0 : vec2<f32>) -> Tuple_1
{
    var _S6 : Tuple_1 = Tuple_1( dot(x_1, y_0) );
    return _S6;
}

struct s_bwdCallableCtx_dot_0
{
     _S7 : vec2<f32>,
     _S8 : vec2<f32>,
};

fn _d_dot_0( dpx_1 : ptr<function, DiffPair_vectorx3Cfloatx2C2x3E_0>,  dpy_0 : ptr<function, DiffPair_vectorx3Cfloatx2C2x3E_0>,  dOut_1 : f32)
{
    var x_d_result_0 : vec2<f32>;
    x_d_result_0[i32(0)] = (*dpy_0).primal_0[i32(0)] * dOut_1;
    var y_d_result_0 : vec2<f32>;
    y_d_result_0[i32(0)] = (*dpx_1).primal_0[i32(0)] * dOut_1;
    x_d_result_0[i32(1)] = (*dpy_0).primal_0[i32(1)] * dOut_1;
    y_d_result_0[i32(1)] = (*dpx_1).primal_0[i32(1)] * dOut_1;
    (*dpx_1).primal_0 = (*dpx_1).primal_0;
    (*dpx_1).differential_0 = x_d_result_0;
    (*dpy_0).primal_0 = (*dpy_0).primal_0;
    (*dpy_0).differential_0 = y_d_result_0;
    return;
}

fn s_bwdProp_dot_0( ctx_1 : s_bwdCallableCtx_dot_0,  d_x_1 : ptr<function, vec2<f32>>,  d_y_0 : ptr<function, vec2<f32>>,  d_out_1 : f32)
{
    var _S9 : DiffPair_vectorx3Cfloatx2C2x3E_0;
    _S9.primal_0 = ctx_1._S7;
    var _S10 : DiffPair_vectorx3Cfloatx2C2x3E_0;
    _S10.primal_0 = ctx_1._S8;
    _d_dot_0(&(_S9), &(_S10), d_out_1);
    (*d_x_1) = _S9.differential_0;
    (*d_y_0) = _S10.differential_0;
    return;
}

struct Tuple_2
{
     value0_2 : f32,
};

fn s_apply_clamp_0( x_2 : f32,  minBound_0 : f32,  maxBound_0 : f32) -> Tuple_2
{
    var _S11 : Tuple_2 = Tuple_2( clamp(x_2, minBound_0, maxBound_0) );
    return _S11;
}

struct s_bwdCallableCtx_clamp_0
{
     _S12 : f32,
     _S13 : f32,
     _S14 : f32,
};

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn _d_clamp_0( dpx_2 : ptr<function, DiffPair_float_0>,  dpMin_0 : ptr<function, DiffPair_float_0>,  dpMax_0 : ptr<function, DiffPair_float_0>,  dOut_2 : f32)
{
    var _S15 : DiffPair_float_0 = (*dpx_2);
    var _S16 : bool;
    if((((*dpx_2).primal_0) >= ((*dpMin_0).primal_0)))
    {
        _S16 = (((*dpx_2).primal_0) <= ((*dpMax_0).primal_0));
    }
    else
    {
        _S16 = false;
    }
    var _S17 : f32;
    if(_S16)
    {
        _S17 = dOut_2;
    }
    else
    {
        _S17 = 0.0f;
    }
    (*dpx_2).primal_0 = _S15.primal_0;
    (*dpx_2).differential_0 = _S17;
    var _S18 : DiffPair_float_0 = (*dpMin_0);
    if(((_S15.primal_0) < ((*dpMin_0).primal_0)))
    {
        _S17 = dOut_2;
    }
    else
    {
        _S17 = 0.0f;
    }
    (*dpMin_0).primal_0 = _S18.primal_0;
    (*dpMin_0).differential_0 = _S17;
    var _S19 : DiffPair_float_0 = (*dpMax_0);
    if((((*dpx_2).primal_0) > ((*dpMax_0).primal_0)))
    {
        _S17 = dOut_2;
    }
    else
    {
        _S17 = 0.0f;
    }
    (*dpMax_0).primal_0 = _S19.primal_0;
    (*dpMax_0).differential_0 = _S17;
    return;
}

fn s_bwdProp_clamp_0( ctx_2 : s_bwdCallableCtx_clamp_0,  d_x_2 : ptr<function, f32>,  d_minBound_0 : ptr<function, f32>,  d_maxBound_0 : ptr<function, f32>,  d_out_2 : f32)
{
    var _S20 : DiffPair_float_0;
    _S20.primal_0 = ctx_2._S12;
    var _S21 : DiffPair_float_0;
    _S21.primal_0 = ctx_2._S13;
    var _S22 : DiffPair_float_0;
    _S22.primal_0 = ctx_2._S14;
    _d_clamp_0(&(_S20), &(_S21), &(_S22), d_out_2);
    (*d_x_2) = _S20.differential_0;
    (*d_minBound_0) = _S21.differential_0;
    (*d_maxBound_0) = _S22.differential_0;
    return;
}

struct Tuple_3
{
     value0_3 : f32,
};

fn s_apply_sqrt_0( x_3 : f32) -> Tuple_3
{
    var _S23 : Tuple_3 = Tuple_3( sqrt(x_3) );
    return _S23;
}

struct s_bwdCallableCtx_sqrt_0
{
     _S24 : f32,
};

fn _d_sqrt_0( dpx_3 : ptr<function, DiffPair_float_0>,  dOut_3 : f32)
{
    var _S25 : f32 = 0.5f / sqrt(max(1.00000001168609742e-07f, (*dpx_3).primal_0)) * dOut_3;
    (*dpx_3).primal_0 = (*dpx_3).primal_0;
    (*dpx_3).differential_0 = _S25;
    return;
}

fn s_bwdProp_sqrt_0( ctx_3 : s_bwdCallableCtx_sqrt_0,  d_x_3 : ptr<function, f32>,  d_out_3 : f32)
{
    var _S26 : DiffPair_float_0;
    _S26.primal_0 = ctx_3._S24;
    _d_sqrt_0(&(_S26), d_out_3);
    (*d_x_3) = _S26.differential_0;
    return;
}

struct Tuple_4
{
     value0_4 : vec2<f32>,
};

fn s_apply_max_0( x_4 : vec2<f32>,  y_1 : vec2<f32>) -> Tuple_4
{
    var _S27 : Tuple_4 = Tuple_4( max(x_4, y_1) );
    return _S27;
}

struct s_bwdCallableCtx_max_0
{
     _S28 : vec2<f32>,
     _S29 : vec2<f32>,
};

fn _d_max_0( dpx_4 : ptr<function, DiffPair_float_0>,  dpy_1 : ptr<function, DiffPair_float_0>,  dOut_4 : f32)
{
    var _S30 : DiffPair_float_0 = (*dpx_4);
    var _S31 : f32;
    if((((*dpx_4).primal_0) > ((*dpy_1).primal_0)))
    {
        _S31 = dOut_4;
    }
    else
    {
        if((((*dpx_4).primal_0) < ((*dpy_1).primal_0)))
        {
            _S31 = 0.0f;
        }
        else
        {
            _S31 = 0.5f * dOut_4;
        }
    }
    (*dpx_4).primal_0 = _S30.primal_0;
    (*dpx_4).differential_0 = _S31;
    var _S32 : DiffPair_float_0 = (*dpy_1);
    if((((*dpy_1).primal_0) > (_S30.primal_0)))
    {
        _S31 = dOut_4;
    }
    else
    {
        if((((*dpy_1).primal_0) < ((*dpx_4).primal_0)))
        {
            _S31 = 0.0f;
        }
        else
        {
            _S31 = 0.5f * dOut_4;
        }
    }
    (*dpy_1).primal_0 = _S32.primal_0;
    (*dpy_1).differential_0 = _S31;
    return;
}

fn _d_max_vector_0( dpx_5 : ptr<function, DiffPair_vectorx3Cfloatx2C2x3E_0>,  dpy_2 : ptr<function, DiffPair_vectorx3Cfloatx2C2x3E_0>,  dOut_5 : vec2<f32>)
{
    var left_dp_0 : DiffPair_float_0;
    left_dp_0.primal_0 = (*dpx_5).primal_0[i32(0)];
    left_dp_0.differential_0 = 0.0f;
    var right_dp_0 : DiffPair_float_0;
    right_dp_0.primal_0 = (*dpy_2).primal_0[i32(0)];
    right_dp_0.differential_0 = 0.0f;
    _d_max_0(&(left_dp_0), &(right_dp_0), dOut_5[i32(0)]);
    var left_d_result_0 : vec2<f32>;
    left_d_result_0[i32(0)] = left_dp_0.differential_0;
    var right_d_result_0 : vec2<f32>;
    right_d_result_0[i32(0)] = right_dp_0.differential_0;
    var left_dp_1 : DiffPair_float_0;
    left_dp_1.primal_0 = (*dpx_5).primal_0[i32(1)];
    left_dp_1.differential_0 = 0.0f;
    var right_dp_1 : DiffPair_float_0;
    right_dp_1.primal_0 = (*dpy_2).primal_0[i32(1)];
    right_dp_1.differential_0 = 0.0f;
    _d_max_0(&(left_dp_1), &(right_dp_1), dOut_5[i32(1)]);
    left_d_result_0[i32(1)] = left_dp_1.differential_0;
    right_d_result_0[i32(1)] = right_dp_1.differential_0;
    (*dpx_5).primal_0 = (*dpx_5).primal_0;
    (*dpx_5).differential_0 = left_d_result_0;
    (*dpy_2).primal_0 = (*dpy_2).primal_0;
    (*dpy_2).differential_0 = right_d_result_0;
    return;
}

fn s_bwdProp_max_0( ctx_4 : s_bwdCallableCtx_max_0,  d_x_4 : ptr<function, vec2<f32>>,  d_y_1 : ptr<function, vec2<f32>>,  d_out_4 : vec2<f32>)
{
    var _S33 : DiffPair_vectorx3Cfloatx2C2x3E_0;
    _S33.primal_0 = ctx_4._S28;
    var _S34 : DiffPair_vectorx3Cfloatx2C2x3E_0;
    _S34.primal_0 = ctx_4._S29;
    _d_max_vector_0(&(_S33), &(_S34), d_out_4);
    (*d_x_4) = _S33.differential_0;
    (*d_y_1) = _S34.differential_0;
    return;
}

struct Tuple_5
{
     value0_5 : f32,
};

fn s_apply_cos_0( x_5 : f32) -> Tuple_5
{
    var _S35 : Tuple_5 = Tuple_5( cos(x_5) );
    return _S35;
}

struct s_bwdCallableCtx_cos_0
{
     _S36 : f32,
};

fn _d_cos_0( dpx_6 : ptr<function, DiffPair_float_0>,  dOut_6 : f32)
{
    var _S37 : f32 = - sin((*dpx_6).primal_0) * dOut_6;
    (*dpx_6).primal_0 = (*dpx_6).primal_0;
    (*dpx_6).differential_0 = _S37;
    return;
}

fn s_bwdProp_cos_0( ctx_5 : s_bwdCallableCtx_cos_0,  d_x_5 : ptr<function, f32>,  d_out_5 : f32)
{
    var _S38 : DiffPair_float_0;
    _S38.primal_0 = ctx_5._S36;
    _d_cos_0(&(_S38), d_out_5);
    (*d_x_5) = _S38.differential_0;
    return;
}

struct Tuple_6
{
     value0_6 : f32,
};

fn s_apply_sin_0( x_6 : f32) -> Tuple_6
{
    var _S39 : Tuple_6 = Tuple_6( sin(x_6) );
    return _S39;
}

struct s_bwdCallableCtx_sin_0
{
     _S40 : f32,
};

fn _d_sin_0( dpx_7 : ptr<function, DiffPair_float_0>,  dOut_7 : f32)
{
    var _S41 : f32 = cos((*dpx_7).primal_0) * dOut_7;
    (*dpx_7).primal_0 = (*dpx_7).primal_0;
    (*dpx_7).differential_0 = _S41;
    return;
}

fn s_bwdProp_sin_0( ctx_6 : s_bwdCallableCtx_sin_0,  d_x_6 : ptr<function, f32>,  d_out_6 : f32)
{
    var _S42 : DiffPair_float_0;
    _S42.primal_0 = ctx_6._S40;
    _d_sin_0(&(_S42), d_out_6);
    (*d_x_6) = _S42.differential_0;
    return;
}

struct Tuple_7
{
     value0_7 : f32,
};

fn s_apply_atan2_0( y_2 : f32,  x_7 : f32) -> Tuple_7
{
    var _S43 : Tuple_7 = Tuple_7( atan2(y_2, x_7) );
    return _S43;
}

struct s_bwdCallableCtx_atan2_0
{
     _S44 : f32,
     _S45 : f32,
};

fn _d_atan2_0( dpy_3 : ptr<function, DiffPair_float_0>,  dpx_8 : ptr<function, DiffPair_float_0>,  dOut_8 : f32)
{
    var _S46 : DiffPair_float_0 = (*dpx_8);
    var _S47 : f32 = - (*dpy_3).primal_0 / ((*dpx_8).primal_0 * (*dpx_8).primal_0 + (*dpy_3).primal_0 * (*dpy_3).primal_0) * dOut_8;
    (*dpx_8).primal_0 = (*dpx_8).primal_0;
    (*dpx_8).differential_0 = _S47;
    var _S48 : f32 = _S46.primal_0 / (_S46.primal_0 * _S46.primal_0 + (*dpy_3).primal_0 * (*dpy_3).primal_0) * dOut_8;
    (*dpy_3).primal_0 = (*dpy_3).primal_0;
    (*dpy_3).differential_0 = _S48;
    return;
}

fn s_bwdProp_atan2_0( ctx_7 : s_bwdCallableCtx_atan2_0,  d_y_2 : ptr<function, f32>,  d_x_7 : ptr<function, f32>,  d_out_7 : f32)
{
    var _S49 : DiffPair_float_0;
    _S49.primal_0 = ctx_7._S44;
    var _S50 : DiffPair_float_0;
    _S50.primal_0 = ctx_7._S45;
    _d_atan2_0(&(_S49), &(_S50), d_out_7);
    (*d_y_2) = _S49.differential_0;
    (*d_x_7) = _S50.differential_0;
    return;
}

struct Tuple_8
{
     value0_8 : f32,
};

fn s_apply_length_0( x_8 : vec2<f32>) -> Tuple_8
{
    var _S51 : Tuple_8 = Tuple_8( length(x_8) );
    return _S51;
}

struct s_bwdCallableCtx_length_0
{
     _S52 : vec2<f32>,
};

struct s_paramCtx_s_bwdCallableCtx_length_impl_0
{
     value0_9 : vec2<f32>,
};

struct s_bwdCallableCtx_length_impl_0
{
     value0_10 : s_paramCtx_s_bwdCallableCtx_length_impl_0,
};

fn s_bwdProp_length_impl_0( _S53 : s_bwdCallableCtx_length_impl_0,  _S54 : ptr<function, vec2<f32>>,  _S55 : f32)
{
    var _S56 : f32 = _S53.value0_10.value0_9[i32(0)];
    var _S57 : f32 = _S53.value0_10.value0_9[i32(1)];
    var _S58 : s_bwdCallableCtx_sqrt_0;
    _S58._S24 = _S56 * _S56 + _S57 * _S57;
    var _S59 : f32 = 0.0f;
    s_bwdProp_sqrt_0(_S58, &(_S59), _S55);
    var _S60 : f32 = _S53.value0_10.value0_9[i32(1)] * _S59;
    var _S61 : f32 = _S60 + _S60;
    var _S62 : f32 = _S53.value0_10.value0_9[i32(0)] * _S59;
    var _S63 : f32 = _S62 + _S62;
    var _S64 : vec2<f32> = vec2<f32>(0.0f);
    _S64[i32(1)] = _S61;
    _S64[i32(0)] = _S63;
    (*_S54) = _S64;
    return;
}

fn _S65( _S66 : ptr<function, DiffPair_vectorx3Cfloatx2C2x3E_0>,  _S67 : f32)
{
    var _S68 : s_paramCtx_s_bwdCallableCtx_length_impl_0;
    _S68.value0_9 = (*_S66).primal_0;
    var _S69 : s_bwdCallableCtx_length_impl_0 = s_bwdCallableCtx_length_impl_0( _S68 );
    var _S70 : vec2<f32> = (*_S66).differential_0;
    s_bwdProp_length_impl_0(_S69, &(_S70), _S67);
    (*_S66).differential_0 = _S70;
    return;
}

fn s_bwdProp_length_0( ctx_8 : s_bwdCallableCtx_length_0,  d_x_8 : ptr<function, vec2<f32>>,  d_out_8 : f32)
{
    var _S71 : DiffPair_vectorx3Cfloatx2C2x3E_0;
    _S71.primal_0 = ctx_8._S52;
    _S65(&(_S71), d_out_8);
    (*d_x_8) = _S71.differential_0;
    return;
}

struct Tuple_9
{
     value0_11 : f32,
};

fn s_apply_exp2_0( x_9 : f32) -> Tuple_9
{
    var _S72 : Tuple_9 = Tuple_9( exp2(x_9) );
    return _S72;
}

struct s_bwdCallableCtx_exp2_0
{
     _S73 : f32,
};

fn _d_exp2_0( dpx_9 : ptr<function, DiffPair_float_0>,  dOut_9 : f32)
{
    var _S74 : f32 = exp2((*dpx_9).primal_0) * 0.69314718246459961f * dOut_9;
    (*dpx_9).primal_0 = (*dpx_9).primal_0;
    (*dpx_9).differential_0 = _S74;
    return;
}

fn s_bwdProp_exp2_0( ctx_9 : s_bwdCallableCtx_exp2_0,  d_x_9 : ptr<function, f32>,  d_out_9 : f32)
{
    var _S75 : DiffPair_float_0;
    _S75.primal_0 = ctx_9._S73;
    _d_exp2_0(&(_S75), d_out_9);
    (*d_x_9) = _S75.differential_0;
    return;
}

struct Tuple_10
{
     value0_12 : f32,
};

fn s_apply_log2_0( x_10 : f32) -> Tuple_10
{
    var _S76 : Tuple_10 = Tuple_10( log2(x_10) );
    return _S76;
}

struct s_bwdCallableCtx_log2_0
{
     _S77 : f32,
};

fn _d_log2_0( dpx_10 : ptr<function, DiffPair_float_0>,  dOut_10 : f32)
{
    var _S78 : f32 = 1.0f / ((*dpx_10).primal_0 * 0.69314718246459961f) * dOut_10;
    (*dpx_10).primal_0 = (*dpx_10).primal_0;
    (*dpx_10).differential_0 = _S78;
    return;
}

fn s_bwdProp_log2_0( ctx_10 : s_bwdCallableCtx_log2_0,  d_x_10 : ptr<function, f32>,  d_out_10 : f32)
{
    var _S79 : DiffPair_float_0;
    _S79.primal_0 = ctx_10._S77;
    _d_log2_0(&(_S79), d_out_10);
    (*d_x_10) = _S79.differential_0;
    return;
}

struct Tuple_11
{
     value0_13 : f32,
};

fn s_apply_min_0( x_11 : f32,  y_3 : f32) -> Tuple_11
{
    var _S80 : Tuple_11 = Tuple_11( min(x_11, y_3) );
    return _S80;
}

struct s_bwdCallableCtx_min_0
{
     _S81 : f32,
     _S82 : f32,
};

fn _d_min_0( dpx_11 : ptr<function, DiffPair_float_0>,  dpy_4 : ptr<function, DiffPair_float_0>,  dOut_11 : f32)
{
    var _S83 : DiffPair_float_0 = (*dpx_11);
    var _S84 : f32;
    if((((*dpx_11).primal_0) < ((*dpy_4).primal_0)))
    {
        _S84 = dOut_11;
    }
    else
    {
        if((((*dpx_11).primal_0) > ((*dpy_4).primal_0)))
        {
            _S84 = 0.0f;
        }
        else
        {
            _S84 = 0.5f * dOut_11;
        }
    }
    (*dpx_11).primal_0 = _S83.primal_0;
    (*dpx_11).differential_0 = _S84;
    var _S85 : DiffPair_float_0 = (*dpy_4);
    if((((*dpy_4).primal_0) < (_S83.primal_0)))
    {
        _S84 = dOut_11;
    }
    else
    {
        if((((*dpy_4).primal_0) > ((*dpx_11).primal_0)))
        {
            _S84 = 0.0f;
        }
        else
        {
            _S84 = 0.5f * dOut_11;
        }
    }
    (*dpy_4).primal_0 = _S85.primal_0;
    (*dpy_4).differential_0 = _S84;
    return;
}

fn s_bwdProp_min_0( ctx_11 : s_bwdCallableCtx_min_0,  d_x_11 : ptr<function, f32>,  d_y_3 : ptr<function, f32>,  d_out_11 : f32)
{
    var _S86 : DiffPair_float_0;
    _S86.primal_0 = ctx_11._S81;
    var _S87 : DiffPair_float_0;
    _S87.primal_0 = ctx_11._S82;
    _d_min_0(&(_S86), &(_S87), d_out_11);
    (*d_x_11) = _S86.differential_0;
    (*d_y_3) = _S87.differential_0;
    return;
}

struct Tuple_12
{
     value0_14 : f32,
};

fn s_apply_exp_0( x_12 : f32) -> Tuple_12
{
    var _S88 : Tuple_12 = Tuple_12( exp(x_12) );
    return _S88;
}

struct s_bwdCallableCtx_exp_0
{
     _S89 : f32,
};

fn _d_exp_0( dpx_12 : ptr<function, DiffPair_float_0>,  dOut_12 : f32)
{
    var _S90 : f32 = exp((*dpx_12).primal_0) * dOut_12;
    (*dpx_12).primal_0 = (*dpx_12).primal_0;
    (*dpx_12).differential_0 = _S90;
    return;
}

fn s_bwdProp_exp_0( ctx_12 : s_bwdCallableCtx_exp_0,  d_x_12 : ptr<function, f32>,  d_out_12 : f32)
{
    var _S91 : DiffPair_float_0;
    _S91.primal_0 = ctx_12._S89;
    _d_exp_0(&(_S91), d_out_12);
    (*d_x_12) = _S91.differential_0;
    return;
}

struct Tuple_13
{
     value0_15 : vec3<f32>,
};

fn s_apply_max_1( x_13 : vec3<f32>,  y_4 : vec3<f32>) -> Tuple_13
{
    var _S92 : Tuple_13 = Tuple_13( max(x_13, y_4) );
    return _S92;
}

struct s_bwdCallableCtx_max_1
{
     _S93 : vec3<f32>,
     _S94 : vec3<f32>,
};

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn _d_max_vector_1( dpx_13 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dpy_5 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_13 : vec3<f32>)
{
    var left_dp_2 : DiffPair_float_0;
    left_dp_2.primal_0 = (*dpx_13).primal_0[i32(0)];
    left_dp_2.differential_0 = 0.0f;
    var right_dp_2 : DiffPair_float_0;
    right_dp_2.primal_0 = (*dpy_5).primal_0[i32(0)];
    right_dp_2.differential_0 = 0.0f;
    _d_max_0(&(left_dp_2), &(right_dp_2), dOut_13[i32(0)]);
    var left_d_result_1 : vec3<f32>;
    left_d_result_1[i32(0)] = left_dp_2.differential_0;
    var right_d_result_1 : vec3<f32>;
    right_d_result_1[i32(0)] = right_dp_2.differential_0;
    var left_dp_3 : DiffPair_float_0;
    left_dp_3.primal_0 = (*dpx_13).primal_0[i32(1)];
    left_dp_3.differential_0 = 0.0f;
    var right_dp_3 : DiffPair_float_0;
    right_dp_3.primal_0 = (*dpy_5).primal_0[i32(1)];
    right_dp_3.differential_0 = 0.0f;
    _d_max_0(&(left_dp_3), &(right_dp_3), dOut_13[i32(1)]);
    left_d_result_1[i32(1)] = left_dp_3.differential_0;
    right_d_result_1[i32(1)] = right_dp_3.differential_0;
    var left_dp_4 : DiffPair_float_0;
    left_dp_4.primal_0 = (*dpx_13).primal_0[i32(2)];
    left_dp_4.differential_0 = 0.0f;
    var right_dp_4 : DiffPair_float_0;
    right_dp_4.primal_0 = (*dpy_5).primal_0[i32(2)];
    right_dp_4.differential_0 = 0.0f;
    _d_max_0(&(left_dp_4), &(right_dp_4), dOut_13[i32(2)]);
    left_d_result_1[i32(2)] = left_dp_4.differential_0;
    right_d_result_1[i32(2)] = right_dp_4.differential_0;
    (*dpx_13).primal_0 = (*dpx_13).primal_0;
    (*dpx_13).differential_0 = left_d_result_1;
    (*dpy_5).primal_0 = (*dpy_5).primal_0;
    (*dpy_5).differential_0 = right_d_result_1;
    return;
}

fn s_bwdProp_max_1( ctx_13 : s_bwdCallableCtx_max_1,  d_x_13 : ptr<function, vec3<f32>>,  d_y_4 : ptr<function, vec3<f32>>,  d_out_13 : vec3<f32>)
{
    var _S95 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S95.primal_0 = ctx_13._S93;
    var _S96 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S96.primal_0 = ctx_13._S94;
    _d_max_vector_1(&(_S95), &(_S96), d_out_13);
    (*d_x_13) = _S95.differential_0;
    (*d_y_4) = _S96.differential_0;
    return;
}

struct Tuple_14
{
     value0_16 : vec3<f32>,
};

fn s_apply_abs_1( x_14 : vec3<f32>) -> Tuple_14
{
    var _S97 : Tuple_14 = Tuple_14( abs(x_14) );
    return _S97;
}

struct s_bwdCallableCtx_abs_1
{
     _S98 : vec3<f32>,
};

fn _d_abs_vector_1( dpx_14 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_14 : vec3<f32>)
{
    var _S99 : vec3<f32> = vec3<f32>(0.0f);
    var _S100 : vec3<f32> = select(select(vec3<f32>(-1.0f), _S99, ((*dpx_14).primal_0) == _S99), vec3<f32>(1.0f), (((*dpx_14).primal_0) > _S99)) * dOut_14;
    (*dpx_14).primal_0 = (*dpx_14).primal_0;
    (*dpx_14).differential_0 = _S100;
    return;
}

fn s_bwdProp_abs_1( ctx_14 : s_bwdCallableCtx_abs_1,  d_x_14 : ptr<function, vec3<f32>>,  d_out_14 : vec3<f32>)
{
    var _S101 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S101.primal_0 = ctx_14._S98;
    _d_abs_vector_1(&(_S101), d_out_14);
    (*d_x_14) = _S101.differential_0;
    return;
}

struct Tuple_15
{
     value0_17 : vec3<f32>,
};

fn s_apply_mul_0( left_0 : mat3x3<f32>,  right_0 : vec3<f32>) -> Tuple_15
{
    var _S102 : Tuple_15 = Tuple_15( (((right_0) * (left_0))) );
    return _S102;
}

struct s_bwdCallableCtx_mul_0
{
     _S103 : mat3x3<f32>,
     _S104 : vec3<f32>,
};

struct DiffPair_matrixx3Cfloatx2C3x2C3x3E_0
{
     primal_0 : mat3x3<f32>,
     differential_0 : mat3x3<f32>,
};

fn _d_mul_0( left_1 : ptr<function, DiffPair_matrixx3Cfloatx2C3x2C3x3E_0>,  right_1 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_15 : vec3<f32>)
{
    var _S105 : f32 = (*left_1).primal_0[i32(0)][i32(0)] * dOut_15[i32(0)];
    var left_d_result_2 : mat3x3<f32>;
    left_d_result_2[i32(0)][i32(0)] = (*right_1).primal_0[i32(0)] * dOut_15[i32(0)];
    var sum_0 : f32 = _S105 + (*left_1).primal_0[i32(1)][i32(0)] * dOut_15[i32(1)];
    left_d_result_2[i32(1)][i32(0)] = (*right_1).primal_0[i32(0)] * dOut_15[i32(1)];
    var sum_1 : f32 = sum_0 + (*left_1).primal_0[i32(2)][i32(0)] * dOut_15[i32(2)];
    left_d_result_2[i32(2)][i32(0)] = (*right_1).primal_0[i32(0)] * dOut_15[i32(2)];
    var right_d_result_2 : vec3<f32>;
    right_d_result_2[i32(0)] = sum_1;
    var _S106 : f32 = (*left_1).primal_0[i32(0)][i32(1)] * dOut_15[i32(0)];
    left_d_result_2[i32(0)][i32(1)] = (*right_1).primal_0[i32(1)] * dOut_15[i32(0)];
    var sum_2 : f32 = _S106 + (*left_1).primal_0[i32(1)][i32(1)] * dOut_15[i32(1)];
    left_d_result_2[i32(1)][i32(1)] = (*right_1).primal_0[i32(1)] * dOut_15[i32(1)];
    var sum_3 : f32 = sum_2 + (*left_1).primal_0[i32(2)][i32(1)] * dOut_15[i32(2)];
    left_d_result_2[i32(2)][i32(1)] = (*right_1).primal_0[i32(1)] * dOut_15[i32(2)];
    right_d_result_2[i32(1)] = sum_3;
    var _S107 : f32 = (*left_1).primal_0[i32(0)][i32(2)] * dOut_15[i32(0)];
    left_d_result_2[i32(0)][i32(2)] = (*right_1).primal_0[i32(2)] * dOut_15[i32(0)];
    var sum_4 : f32 = _S107 + (*left_1).primal_0[i32(1)][i32(2)] * dOut_15[i32(1)];
    left_d_result_2[i32(1)][i32(2)] = (*right_1).primal_0[i32(2)] * dOut_15[i32(1)];
    var sum_5 : f32 = sum_4 + (*left_1).primal_0[i32(2)][i32(2)] * dOut_15[i32(2)];
    left_d_result_2[i32(2)][i32(2)] = (*right_1).primal_0[i32(2)] * dOut_15[i32(2)];
    right_d_result_2[i32(2)] = sum_5;
    (*left_1).primal_0 = (*left_1).primal_0;
    (*left_1).differential_0 = left_d_result_2;
    (*right_1).primal_0 = (*right_1).primal_0;
    (*right_1).differential_0 = right_d_result_2;
    return;
}

fn s_bwdProp_mul_0( ctx_15 : s_bwdCallableCtx_mul_0,  d_left_0 : ptr<function, mat3x3<f32>>,  d_right_0 : ptr<function, vec3<f32>>,  d_out_15 : vec3<f32>)
{
    var _S108 : DiffPair_matrixx3Cfloatx2C3x2C3x3E_0;
    _S108.primal_0 = ctx_15._S103;
    var _S109 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S109.primal_0 = ctx_15._S104;
    _d_mul_0(&(_S108), &(_S109), d_out_15);
    (*d_left_0) = _S108.differential_0;
    (*d_right_0) = _S109.differential_0;
    return;
}

struct Tuple_16
{
     value0_18 : f32,
};

fn s_apply_max_2( x_15 : f32,  y_5 : f32) -> Tuple_16
{
    var _S110 : Tuple_16 = Tuple_16( max(x_15, y_5) );
    return _S110;
}

struct s_bwdCallableCtx_max_2
{
     _S111 : f32,
     _S112 : f32,
};

fn s_bwdProp_max_2( ctx_16 : s_bwdCallableCtx_max_2,  d_x_15 : ptr<function, f32>,  d_y_5 : ptr<function, f32>,  d_out_16 : f32)
{
    var _S113 : DiffPair_float_0;
    _S113.primal_0 = ctx_16._S111;
    var _S114 : DiffPair_float_0;
    _S114.primal_0 = ctx_16._S112;
    _d_max_0(&(_S113), &(_S114), d_out_16);
    (*d_x_15) = _S113.differential_0;
    (*d_y_5) = _S114.differential_0;
    return;
}

struct Tuple_17
{
     value0_19 : f32,
};

fn s_apply_dot_1( x_16 : vec3<f32>,  y_6 : vec3<f32>) -> Tuple_17
{
    var _S115 : Tuple_17 = Tuple_17( dot(x_16, y_6) );
    return _S115;
}

struct s_bwdCallableCtx_dot_1
{
     _S116 : vec3<f32>,
     _S117 : vec3<f32>,
};

fn _d_dot_1( dpx_15 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dpy_6 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_16 : f32)
{
    var x_d_result_1 : vec3<f32>;
    x_d_result_1[i32(0)] = (*dpy_6).primal_0[i32(0)] * dOut_16;
    var y_d_result_1 : vec3<f32>;
    y_d_result_1[i32(0)] = (*dpx_15).primal_0[i32(0)] * dOut_16;
    x_d_result_1[i32(1)] = (*dpy_6).primal_0[i32(1)] * dOut_16;
    y_d_result_1[i32(1)] = (*dpx_15).primal_0[i32(1)] * dOut_16;
    x_d_result_1[i32(2)] = (*dpy_6).primal_0[i32(2)] * dOut_16;
    y_d_result_1[i32(2)] = (*dpx_15).primal_0[i32(2)] * dOut_16;
    (*dpx_15).primal_0 = (*dpx_15).primal_0;
    (*dpx_15).differential_0 = x_d_result_1;
    (*dpy_6).primal_0 = (*dpy_6).primal_0;
    (*dpy_6).differential_0 = y_d_result_1;
    return;
}

fn s_bwdProp_dot_1( ctx_17 : s_bwdCallableCtx_dot_1,  d_x_16 : ptr<function, vec3<f32>>,  d_y_6 : ptr<function, vec3<f32>>,  d_out_17 : f32)
{
    var _S118 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S118.primal_0 = ctx_17._S116;
    var _S119 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S119.primal_0 = ctx_17._S117;
    _d_dot_1(&(_S118), &(_S119), d_out_17);
    (*d_x_16) = _S118.differential_0;
    (*d_y_6) = _S119.differential_0;
    return;
}

struct Tuple_18
{
     value0_20 : f32,
};

fn s_apply_abs_2( x_17 : f32) -> Tuple_18
{
    var _S120 : Tuple_18 = Tuple_18( abs(x_17) );
    return _S120;
}

struct Tuple_19
{
     value0_21 : f32,
};

fn pow0_0( x_18 : f32,  y_7 : f32) -> f32
{
    if((x_18 <= 0.0f))
    {
        return 0.0f;
    }
    return pow(x_18, y_7);
}

fn s_apply_pow0_0( x_19 : f32,  y_8 : f32) -> Tuple_19
{
    var _S121 : Tuple_19 = Tuple_19( pow0_0(x_19, y_8) );
    return _S121;
}

struct s_bwdCallableCtx_pow0_0
{
     _S122 : f32,
     _S123 : f32,
};

fn pow0_backward_0( x_20 : ptr<function, DiffPair_float_0>,  y_9 : ptr<function, DiffPair_float_0>,  d_out_18 : f32)
{
    if((((*x_20).primal_0) <= 0.0f))
    {
        (*x_20).primal_0 = (*x_20).primal_0;
        (*x_20).differential_0 = 0.0f;
        (*y_9).primal_0 = (*y_9).primal_0;
        (*y_9).differential_0 = 0.0f;
        return;
    }
    var d_x_17 : f32 = d_out_18 * (*y_9).primal_0 * pow((*x_20).primal_0, (*y_9).primal_0 - 1.0f);
    var d_y_7 : f32 = d_out_18 * pow((*x_20).primal_0, (*y_9).primal_0) * log((*x_20).primal_0);
    (*x_20).primal_0 = (*x_20).primal_0;
    (*x_20).differential_0 = d_x_17;
    (*y_9).primal_0 = (*y_9).primal_0;
    (*y_9).differential_0 = d_y_7;
    return;
}

fn s_bwdProp_pow0_0( ctx_18 : s_bwdCallableCtx_pow0_0,  d_x_18 : ptr<function, f32>,  d_y_8 : ptr<function, f32>,  d_out_19 : f32)
{
    var _S124 : DiffPair_float_0;
    _S124.primal_0 = ctx_18._S122;
    var _S125 : DiffPair_float_0;
    _S125.primal_0 = ctx_18._S123;
    pow0_backward_0(&(_S124), &(_S125), d_out_19);
    (*d_x_18) = _S124.differential_0;
    (*d_y_8) = _S125.differential_0;
    return;
}

fn _d_sqrt_1( dpx_16 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S126 : DiffPair_float_0 = DiffPair_float_0( sqrt(dpx_16.primal_0), 0.5f / sqrt(max(1.00000001168609742e-07f, dpx_16.primal_0)) * dpx_16.differential_0 );
    return _S126;
}

fn s_fwd_length_impl_0( dpx_17 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_float_0
{
    var _S127 : f32 = dpx_17.primal_0[i32(0)];
    var _S128 : f32 = dpx_17.differential_0[i32(0)] * dpx_17.primal_0[i32(0)];
    var _S129 : f32 = dpx_17.primal_0[i32(1)];
    var _S130 : f32 = dpx_17.differential_0[i32(1)] * dpx_17.primal_0[i32(1)];
    var _S131 : DiffPair_float_0 = DiffPair_float_0( _S127 * _S127 + _S129 * _S129, _S128 + _S128 + (_S130 + _S130) );
    var _S132 : DiffPair_float_0 = _d_sqrt_1(_S131);
    var _S133 : DiffPair_float_0 = DiffPair_float_0( _S132.primal_0, _S132.differential_0 );
    return _S133;
}

fn _d_dot_2( dpx_18 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpy_7 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_float_0
{
    var _S134 : DiffPair_float_0 = DiffPair_float_0( dpx_18.primal_0[i32(0)] * dpy_7.primal_0[i32(0)] + dpx_18.primal_0[i32(1)] * dpy_7.primal_0[i32(1)], dpx_18.primal_0[i32(0)] * dpy_7.differential_0[i32(0)] + dpy_7.primal_0[i32(0)] * dpx_18.differential_0[i32(0)] + dpx_18.primal_0[i32(1)] * dpy_7.differential_0[i32(1)] + dpy_7.primal_0[i32(1)] * dpx_18.differential_0[i32(1)] );
    return _S134;
}

fn _d_abs_vector_2( dpx_19 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S135 : vec2<f32> = vec2<f32>(0.0f);
    var _S136 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( abs(dpx_19.primal_0), select(select(vec2<f32>(-1.0f), _S135, (dpx_19.primal_0) == _S135), vec2<f32>(1.0f), ((dpx_19.primal_0) > _S135)) * dpx_19.differential_0 );
    return _S136;
}

fn _d_max_1( dpx_20 : DiffPair_float_0,  dpy_8 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S137 : f32 = max(dpx_20.primal_0, dpy_8.primal_0);
    var _S138 : f32;
    if(((dpx_20.primal_0) > (dpy_8.primal_0)))
    {
        _S138 = dpx_20.differential_0;
    }
    else
    {
        if(((dpx_20.primal_0) < (dpy_8.primal_0)))
        {
            _S138 = dpy_8.differential_0;
        }
        else
        {
            _S138 = 0.5f * (dpx_20.differential_0 + dpy_8.differential_0);
        }
    }
    var _S139 : DiffPair_float_0 = DiffPair_float_0( _S137, _S138 );
    return _S139;
}

fn _d_max_vector_2( dpx_21 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpy_9 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S140 : DiffPair_float_0 = DiffPair_float_0( dpx_21.primal_0[i32(0)], dpx_21.differential_0[i32(0)] );
    var _S141 : DiffPair_float_0 = DiffPair_float_0( dpy_9.primal_0[i32(0)], dpy_9.differential_0[i32(0)] );
    var dp_elem_0 : DiffPair_float_0 = _d_max_1(_S140, _S141);
    var result_0 : vec2<f32>;
    result_0[i32(0)] = dp_elem_0.primal_0;
    var d_result_0 : vec2<f32>;
    d_result_0[i32(0)] = dp_elem_0.differential_0;
    var _S142 : DiffPair_float_0 = DiffPair_float_0( dpx_21.primal_0[i32(1)], dpx_21.differential_0[i32(1)] );
    var _S143 : DiffPair_float_0 = DiffPair_float_0( dpy_9.primal_0[i32(1)], dpy_9.differential_0[i32(1)] );
    var dp_elem_1 : DiffPair_float_0 = _d_max_1(_S142, _S143);
    result_0[i32(1)] = dp_elem_1.primal_0;
    d_result_0[i32(1)] = dp_elem_1.differential_0;
    var _S144 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( result_0, d_result_0 );
    return _S144;
}

fn _d_cos_1( dpx_22 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S145 : DiffPair_float_0 = DiffPair_float_0( cos(dpx_22.primal_0), - sin(dpx_22.primal_0) * dpx_22.differential_0 );
    return _S145;
}

fn _d_sin_1( dpx_23 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S146 : DiffPair_float_0 = DiffPair_float_0( sin(dpx_23.primal_0), cos(dpx_23.primal_0) * dpx_23.differential_0 );
    return _S146;
}

fn _d_atan2_1( dpy_10 : DiffPair_float_0,  dpx_24 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S147 : f32 = dpx_24.primal_0;
    var _S148 : f32 = _S147 * _S147 + dpy_10.primal_0 * dpy_10.primal_0;
    var _S149 : DiffPair_float_0 = DiffPair_float_0( atan2(dpy_10.primal_0, dpx_24.primal_0), - dpy_10.primal_0 / _S148 * dpx_24.differential_0 + dpx_24.primal_0 / _S148 * dpy_10.differential_0 );
    return _S149;
}

fn _d_exp2_1( dpx_25 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S150 : f32 = exp2(dpx_25.primal_0);
    var _S151 : DiffPair_float_0 = DiffPair_float_0( _S150, _S150 * 0.69314718246459961f * dpx_25.differential_0 );
    return _S151;
}

fn _d_log2_1( dpx_26 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S152 : DiffPair_float_0 = DiffPair_float_0( log2(dpx_26.primal_0), 1.0f / (dpx_26.primal_0 * 0.69314718246459961f) * dpx_26.differential_0 );
    return _S152;
}

fn _d_abs_vector_3( dpx_27 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S153 : vec3<f32> = vec3<f32>(0.0f);
    var _S154 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( abs(dpx_27.primal_0), select(select(vec3<f32>(-1.0f), _S153, (dpx_27.primal_0) == _S153), vec3<f32>(1.0f), ((dpx_27.primal_0) > _S153)) * dpx_27.differential_0 );
    return _S154;
}

fn _d_min_1( dpx_28 : DiffPair_float_0,  dpy_11 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S155 : f32 = min(dpx_28.primal_0, dpy_11.primal_0);
    var _S156 : f32;
    if(((dpx_28.primal_0) < (dpy_11.primal_0)))
    {
        _S156 = dpx_28.differential_0;
    }
    else
    {
        if(((dpx_28.primal_0) > (dpy_11.primal_0)))
        {
            _S156 = dpy_11.differential_0;
        }
        else
        {
            _S156 = 0.5f * (dpx_28.differential_0 + dpy_11.differential_0);
        }
    }
    var _S157 : DiffPair_float_0 = DiffPair_float_0( _S155, _S156 );
    return _S157;
}

fn _d_dot_3( dpx_29 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_12 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_float_0
{
    var _S158 : DiffPair_float_0 = DiffPair_float_0( dpx_29.primal_0[i32(0)] * dpy_12.primal_0[i32(0)] + dpx_29.primal_0[i32(1)] * dpy_12.primal_0[i32(1)] + dpx_29.primal_0[i32(2)] * dpy_12.primal_0[i32(2)], dpx_29.primal_0[i32(0)] * dpy_12.differential_0[i32(0)] + dpy_12.primal_0[i32(0)] * dpx_29.differential_0[i32(0)] + dpx_29.primal_0[i32(1)] * dpy_12.differential_0[i32(1)] + dpy_12.primal_0[i32(1)] * dpx_29.differential_0[i32(1)] + dpx_29.primal_0[i32(2)] * dpy_12.differential_0[i32(2)] + dpy_12.primal_0[i32(2)] * dpx_29.differential_0[i32(2)] );
    return _S158;
}

fn _d_abs_0( dpx_30 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S159 : DiffPair_float_0 = DiffPair_float_0( abs(dpx_30.primal_0), select(select(-1.0f, 0.0f, (dpx_30.primal_0) == 0.0f), 1.0f, ((dpx_30.primal_0) > 0.0f)) * dpx_30.differential_0 );
    return _S159;
}

fn _d_exp_1( dpx_31 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S160 : f32 = exp(dpx_31.primal_0);
    var _S161 : DiffPair_float_0 = DiffPair_float_0( _S160, _S160 * dpx_31.differential_0 );
    return _S161;
}

fn _d_clamp_1( dpx_32 : DiffPair_float_0,  dpMin_1 : DiffPair_float_0,  dpMax_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S162 : f32 = clamp(dpx_32.primal_0, dpMin_1.primal_0, dpMax_1.primal_0);
    var _S163 : bool;
    if(((dpx_32.primal_0) >= (dpMin_1.primal_0)))
    {
        _S163 = ((dpx_32.primal_0) <= (dpMax_1.primal_0));
    }
    else
    {
        _S163 = false;
    }
    var _S164 : f32;
    if(_S163)
    {
        _S164 = dpx_32.differential_0;
    }
    else
    {
        if(((dpx_32.primal_0) < (dpMin_1.primal_0)))
        {
            _S164 = dpMin_1.differential_0;
        }
        else
        {
            _S164 = dpMax_1.differential_0;
        }
    }
    var _S165 : DiffPair_float_0 = DiffPair_float_0( _S162, _S164 );
    return _S165;
}

fn _d_max_vector_3( dpx_33 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_13 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S166 : DiffPair_float_0 = DiffPair_float_0( dpx_33.primal_0[i32(0)], dpx_33.differential_0[i32(0)] );
    var _S167 : DiffPair_float_0 = DiffPair_float_0( dpy_13.primal_0[i32(0)], dpy_13.differential_0[i32(0)] );
    var dp_elem_2 : DiffPair_float_0 = _d_max_1(_S166, _S167);
    var result_1 : vec3<f32>;
    result_1[i32(0)] = dp_elem_2.primal_0;
    var d_result_1 : vec3<f32>;
    d_result_1[i32(0)] = dp_elem_2.differential_0;
    var _S168 : DiffPair_float_0 = DiffPair_float_0( dpx_33.primal_0[i32(1)], dpx_33.differential_0[i32(1)] );
    var _S169 : DiffPair_float_0 = DiffPair_float_0( dpy_13.primal_0[i32(1)], dpy_13.differential_0[i32(1)] );
    var dp_elem_3 : DiffPair_float_0 = _d_max_1(_S168, _S169);
    result_1[i32(1)] = dp_elem_3.primal_0;
    d_result_1[i32(1)] = dp_elem_3.differential_0;
    var _S170 : DiffPair_float_0 = DiffPair_float_0( dpx_33.primal_0[i32(2)], dpx_33.differential_0[i32(2)] );
    var _S171 : DiffPair_float_0 = DiffPair_float_0( dpy_13.primal_0[i32(2)], dpy_13.differential_0[i32(2)] );
    var dp_elem_4 : DiffPair_float_0 = _d_max_1(_S170, _S171);
    result_1[i32(2)] = dp_elem_4.primal_0;
    d_result_1[i32(2)] = dp_elem_4.differential_0;
    var _S172 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( result_1, d_result_1 );
    return _S172;
}

struct Grading_0
{
     chroma_global_1 : f32,
     contrast_1 : f32,
     saturation_global_1 : f32,
     brilliance_global_1 : f32,
};

fn Grading_x24_syn_dadd_0( SLANG_anonymous_0_0 : Grading_0,  SLANG_anonymous_1_0 : Grading_0) -> Grading_0
{
    var result_2 : Grading_0;
    result_2.chroma_global_1 = SLANG_anonymous_0_0.chroma_global_1 + SLANG_anonymous_1_0.chroma_global_1;
    result_2.contrast_1 = SLANG_anonymous_0_0.contrast_1 + SLANG_anonymous_1_0.contrast_1;
    result_2.saturation_global_1 = SLANG_anonymous_0_0.saturation_global_1 + SLANG_anonymous_1_0.saturation_global_1;
    result_2.brilliance_global_1 = SLANG_anonymous_0_0.brilliance_global_1 + SLANG_anonymous_1_0.brilliance_global_1;
    return result_2;
}

fn Grading_x24_syn_dzero_0() -> Grading_0
{
    var result_3 : Grading_0;
    result_3.chroma_global_1 = 0.0f;
    result_3.contrast_1 = 0.0f;
    result_3.saturation_global_1 = 0.0f;
    result_3.brilliance_global_1 = 0.0f;
    return result_3;
}

fn lms_to_yrg_0( lms_0 : vec3<f32>) -> vec3<f32>
{
    var _S173 : f32 = lms_0.x;
    var _S174 : f32 = lms_0.y;
    var y_10 : f32 = 0.68990272283554077f * _S173 + 0.34832188487052917f * _S174;
    var a_0 : f32 = _S173 + _S174 + lms_0.z;
    var _S175 : vec3<f32> = vec3<f32>(0.0f);
    var normalized_0 : vec3<f32>;
    if(a_0 != 0.0f)
    {
        normalized_0 = lms_0 / vec3<f32>(a_0);
    }
    else
    {
        normalized_0 = _S175;
    }
    var rgb_0 : vec3<f32> = (((normalized_0) * (mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f))));
    return vec3<f32>(y_10, rgb_0.x, rgb_0.y);
}

struct Tuple_20
{
     value0_22 : vec3<f32>,
};

fn s_apply_lms_to_yrg_0( _S176 : vec3<f32>) -> Tuple_20
{
    var _S177 : f32 = _S176.x;
    var _S178 : f32 = _S176.y;
    var y_11 : f32 = 0.68990272283554077f * _S177 + 0.34832188487052917f * _S178;
    var a_1 : f32 = _S177 + _S178 + _S176.z;
    var _S179 : vec3<f32> = vec3<f32>(0.0f);
    var normalized_1 : vec3<f32>;
    if(a_1 != 0.0f)
    {
        normalized_1 = _S176 / vec3<f32>(a_1);
    }
    else
    {
        normalized_1 = _S179;
    }
    var _S180 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f), normalized_1);
    var _S181 : Tuple_20;
    _S181.value0_22 = vec3<f32>(y_11, _S180.value0_17.x, _S180.value0_17.y);
    return _S181;
}

struct s_paramCtx_s_bwdCallableCtx_lms_to_yrg_0
{
     value0_23 : vec3<f32>,
};

struct s_bwdCallableCtx_lms_to_yrg_0
{
     value0_24 : s_paramCtx_s_bwdCallableCtx_lms_to_yrg_0,
};

fn s_bwdProp_lms_to_yrg_0( _S182 : s_bwdCallableCtx_lms_to_yrg_0,  _S183 : ptr<function, vec3<f32>>,  _S184 : vec3<f32>)
{
    var a_2 : f32 = _S182.value0_24.value0_23.x + _S182.value0_24.value0_23.y + _S182.value0_24.value0_23.z;
    var _S185 : vec3<f32> = vec3<f32>(0.0f);
    var _S186 : bool = a_2 != 0.0f;
    var normalized_2 : vec3<f32>;
    var _S187 : f32;
    if(_S186)
    {
        var _S188 : f32 = a_2 * a_2;
        normalized_2 = _S182.value0_24.value0_23 / vec3<f32>(a_2);
        _S187 = _S188;
    }
    else
    {
        normalized_2 = _S185;
        _S187 = 0.0f;
    }
    var _S189 : s_bwdCallableCtx_mul_0;
    _S189._S103 = mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f);
    _S189._S104 = normalized_2;
    var _S190 : s_bwdCallableCtx_mul_0 = _S189;
    var _S191 : vec3<f32> = vec3<f32>(0.0f);
    var _S192 : vec3<f32> = vec3<f32>(_S184[i32(1)], _S184[i32(2)], 0.0f);
    var _S193 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S194 : vec3<f32> = _S191;
    s_bwdProp_mul_0(_S190, &(_S193), &(_S194), _S192);
    var _S195 : vec3<f32> = _S194;
    if(_S186)
    {
        var _S196 : vec3<f32> = _S195 / vec3<f32>(_S187);
        var _S197 : vec3<f32> = _S182.value0_24.value0_23 * (vec3<f32>(0) - _S196);
        var _S198 : vec3<f32> = vec3<f32>(a_2) * _S196;
        _S187 = _S197[i32(0)] + _S197[i32(1)] + _S197[i32(2)];
        normalized_2 = _S198;
    }
    else
    {
        _S187 = 0.0f;
        normalized_2 = _S191;
    }
    (*_S183) = normalized_2 + vec3<f32>(_S187 + 0.68990272283554077f * _S184[i32(0)], _S187 + 0.34832188487052917f * _S184[i32(0)], _S187);
    return;
}

fn s_fwd_lms_to_yrg_0( dplms_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S199 : f32 = dplms_0.primal_0.x;
    var _S200 : f32 = dplms_0.differential_0.x;
    var _S201 : f32 = dplms_0.primal_0.y;
    var _S202 : f32 = dplms_0.differential_0.y;
    var y_12 : f32 = 0.68990272283554077f * _S199 + 0.34832188487052917f * _S201;
    var s_diff_y_0 : f32 = _S200 * 0.68990272283554077f + _S202 * 0.34832188487052917f;
    var a_3 : f32 = _S199 + _S201 + dplms_0.primal_0.z;
    var s_diff_a_0 : f32 = _S200 + _S202 + dplms_0.differential_0.z;
    var _S203 : vec3<f32> = vec3<f32>(0.0f);
    var _S204 : vec3<f32> = vec3<f32>(0.0f);
    var normalized_3 : vec3<f32>;
    var s_diff_normalized_0 : vec3<f32>;
    if(a_3 != 0.0f)
    {
        var _S205 : vec3<f32> = vec3<f32>(a_3);
        var _S206 : vec3<f32> = (dplms_0.differential_0 * _S205 - dplms_0.primal_0 * vec3<f32>(s_diff_a_0)) / vec3<f32>((a_3 * a_3));
        normalized_3 = dplms_0.primal_0 / _S205;
        s_diff_normalized_0 = _S206;
    }
    else
    {
        normalized_3 = _S203;
        s_diff_normalized_0 = _S204;
    }
    var _S207 : vec3<f32> = (((normalized_3) * (mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f))));
    var _S208 : vec3<f32> = (((normalized_3) * (mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f)))) + (((s_diff_normalized_0) * (mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f))));
    var _S209 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(y_12, _S207.x, _S207.y), vec3<f32>(s_diff_y_0, _S208.x, _S208.y) );
    return _S209;
}

fn yrg_to_ych_0( yrg_0 : vec3<f32>) -> vec4<f32>
{
    var rg_0 : vec2<f32> = yrg_0.yz - vec2<f32>(0.21902142465114594f, 0.54371398687362671f);
    var c_0 : f32 = length(rg_0);
    const _S210 : vec2<f32> = vec2<f32>(1.0f, 0.0f);
    var cos_sin_0 : vec2<f32>;
    if(c_0 != 0.0f)
    {
        cos_sin_0 = rg_0 / vec2<f32>(c_0);
    }
    else
    {
        cos_sin_0 = _S210;
    }
    return vec4<f32>(yrg_0.x, c_0, cos_sin_0.x, cos_sin_0.y);
}

struct ColorBalanceParams_0
{
     input_r0_0 : vec4<f32>,
     input_r1_0 : vec4<f32>,
     input_r2_0 : vec4<f32>,
     output_r0_0 : vec4<f32>,
     output_r1_0 : vec4<f32>,
     output_r2_0 : vec4<f32>,
     global_0 : vec4<f32>,
     shadows_0 : vec4<f32>,
     highlights_0 : vec4<f32>,
     midtones_0 : vec4<f32>,
     chroma_0 : vec4<f32>,
     saturation_0 : vec4<f32>,
     brilliance_0 : vec4<f32>,
     chroma_global_0 : f32,
     vibrance_0 : f32,
     contrast_0 : f32,
     saturation_global_0 : f32,
     brilliance_global_0 : f32,
     hue_cos_0 : f32,
     hue_sin_0 : f32,
     shadows_weight_0 : f32,
     highlights_weight_0 : f32,
     midtones_weight_0 : f32,
     mask_grey_fulcrum_0 : f32,
     white_fulcrum_0 : f32,
     grey_fulcrum_0 : f32,
     midtones_y_0 : f32,
     l_white_0 : f32,
     saturation_formula_0 : u32,
     view_range_0 : vec4<f32>,
     checker_light_0 : vec4<f32>,
     checker_dark_0 : vec4<f32>,
     view_0 : u32,
     checker_size_0 : u32,
     pad0_0 : u32,
     pad1_0 : u32,
};

fn input_ych_0( rgb_in_0 : vec3<f32>,  p_0 : ColorBalanceParams_0) -> vec4<f32>
{
    var _S211 : vec4<f32> = yrg_to_ych_0(lms_to_yrg_0((((max(rgb_in_0, vec3<f32>(0.0f))) * (mat3x3<f32>(p_0.input_r0_0.xyz, p_0.input_r1_0.xyz, p_0.input_r2_0.xyz))))));
    var ych_0 : vec4<f32> = _S211;
    ych_0[i32(0)] = max(_S211.x, 0.0f);
    return ych_0;
}

fn pow0_forward_0( x_21 : DiffPair_float_0,  y_13 : DiffPair_float_0) -> DiffPair_float_0
{
    if(((x_21.primal_0) <= 0.0f))
    {
        var _S212 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
        return _S212;
    }
    var value_0 : f32 = pow(x_21.primal_0, y_13.primal_0);
    var _S213 : DiffPair_float_0 = DiffPair_float_0( value_0, x_21.differential_0 * y_13.primal_0 * pow(x_21.primal_0, y_13.primal_0 - 1.0f) + y_13.differential_0 * value_0 * log(x_21.primal_0) );
    return _S213;
}

fn logistic_0( t_0 : f32) -> f32
{
    return 1.0f / (1.0f + exp(clamp(t_0, -80.0f, 80.0f)));
}

struct Tuple_21
{
     value0_25 : f32,
};

fn s_apply_logistic_0( _S214 : f32) -> Tuple_21
{
    var _S215 : Tuple_21;
    _S215.value0_25 = 1.0f / (1.0f + s_apply_exp_0(s_apply_clamp_0(_S214, -80.0f, 80.0f).value0_2).value0_14);
    return _S215;
}

fn s_fwd_logistic_0( dpt_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S216 : DiffPair_float_0 = DiffPair_float_0( dpt_0.primal_0, dpt_0.differential_0 );
    var _S217 : DiffPair_float_0 = DiffPair_float_0( -80.0f, 0.0f );
    var _S218 : DiffPair_float_0 = DiffPair_float_0( 80.0f, 0.0f );
    var _S219 : DiffPair_float_0 = _d_clamp_1(_S216, _S217, _S218);
    var _S220 : DiffPair_float_0 = DiffPair_float_0( _S219.primal_0, _S219.differential_0 );
    var _S221 : DiffPair_float_0 = _d_exp_1(_S220);
    var _S222 : f32 = 1.0f + _S221.primal_0;
    var _S223 : DiffPair_float_0 = DiffPair_float_0( 1.0f / _S222, (0.0f - _S221.differential_0) / (_S222 * _S222) );
    return _S223;
}

struct Tuple_22
{
     value0_26 : vec3<f32>,
};

fn s_apply_opacity_masks_0( _S224 : f32,  p_1 : ColorBalanceParams_0) -> Tuple_22
{
    var offset_0 : f32 = _S224 - p_1.mask_grey_fulcrum_0;
    var norm_0 : f32 = offset_0 / p_1.mask_grey_fulcrum_0;
    var _S225 : Tuple_21 = s_apply_logistic_0(norm_0 * p_1.shadows_weight_0);
    var _S226 : Tuple_21 = s_apply_logistic_0(- norm_0 * p_1.highlights_weight_0);
    var a_4 : f32 = 1.0f - _S225.value0_25;
    var b_0 : f32 = 1.0f - _S226.value0_25;
    var _S227 : Tuple_22;
    _S227.value0_26 = vec3<f32>(_S225.value0_25, s_apply_exp_0(- offset_0 * offset_0 * p_1.midtones_weight_0 / 4.0f).value0_14 * a_4 * a_4 * b_0 * b_0 * 8.0f, _S226.value0_25);
    return _S227;
}

fn ych_to_yrg_0( ych_1 : vec4<f32>) -> vec3<f32>
{
    var rg_1 : vec2<f32> = vec2<f32>(ych_1.y) * ych_1.zw + vec2<f32>(0.21902142465114594f, 0.54371398687362671f);
    return vec3<f32>(ych_1.x, rg_1.x, rg_1.y);
}

struct Tuple_23
{
     value0_27 : vec3<f32>,
};

fn s_apply_ych_to_yrg_0( _S228 : vec4<f32>) -> Tuple_23
{
    var rg_2 : vec2<f32> = vec2<f32>(_S228.y) * _S228.zw + vec2<f32>(0.21902142465114594f, 0.54371398687362671f);
    var _S229 : Tuple_23;
    _S229.value0_27 = vec3<f32>(_S228.x, rg_2.x, rg_2.y);
    return _S229;
}

struct s_paramCtx_s_bwdCallableCtx_ych_to_yrg_0
{
     value0_28 : vec4<f32>,
};

struct s_bwdCallableCtx_ych_to_yrg_0
{
     value0_29 : s_paramCtx_s_bwdCallableCtx_ych_to_yrg_0,
};

fn s_bwdProp_ych_to_yrg_0( _S230 : s_bwdCallableCtx_ych_to_yrg_0,  _S231 : ptr<function, vec4<f32>>,  _S232 : vec3<f32>)
{
    var s_diff_rg_T_0 : vec2<f32> = vec2<f32>(_S232[i32(1)], _S232[i32(2)]);
    var _S233 : vec2<f32> = vec2<f32>(_S230.value0_29.value0_28.y) * s_diff_rg_T_0;
    var _S234 : vec2<f32> = _S230.value0_29.value0_28.zw * s_diff_rg_T_0;
    (*_S231) = vec4<f32>(_S232[i32(0)], _S234[i32(0)] + _S234[i32(1)], _S233[i32(0)], _S233[i32(1)]);
    return;
}

struct DiffPair_vectorx3Cfloatx2C4x3E_0
{
     primal_0 : vec4<f32>,
     differential_0 : vec4<f32>,
};

fn s_fwd_ych_to_yrg_0( dpych_0 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S235 : vec2<f32> = dpych_0.primal_0.zw;
    var _S236 : vec2<f32> = vec2<f32>(dpych_0.primal_0.y);
    var _S237 : vec2<f32> = vec2<f32>(dpych_0.differential_0.y) * _S235 + dpych_0.differential_0.zw * _S236;
    var rg_3 : vec2<f32> = _S236 * _S235 + vec2<f32>(0.21902142465114594f, 0.54371398687362671f);
    var _S238 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(dpych_0.primal_0.x, rg_3.x, rg_3.y), vec3<f32>(dpych_0.differential_0.x, _S237.x, _S237.y) );
    return _S238;
}

fn gamut_check_yrg_0( ych_2 : vec4<f32>) -> vec4<f32>
{
    var yrg_1 : vec3<f32> = ych_to_yrg_0(ych_2);
    var max_c_0 : f32 = ych_2.y;
    var _S239 : f32 = yrg_1.y;
    var max_c_1 : f32;
    if((_S239 < 0.0f))
    {
        max_c_1 = min(-0.21902142465114594f / ych_2.z, max_c_0);
    }
    else
    {
        max_c_1 = max_c_0;
    }
    var _S240 : f32 = yrg_1.z;
    if((_S240 < 0.0f))
    {
        max_c_1 = min(-0.54371398687362671f / ych_2.w, max_c_1);
    }
    if(((_S239 + _S240) > 1.0f))
    {
        max_c_1 = min(0.23726457357406616f / (ych_2.z + ych_2.w), max_c_1);
    }
    return vec4<f32>(ych_2.x, max_c_1, ych_2.z, ych_2.w);
}

struct Tuple_24
{
     value0_30 : vec4<f32>,
};

fn s_apply_gamut_check_yrg_0( _S241 : vec4<f32>) -> Tuple_24
{
    var _S242 : Tuple_23 = s_apply_ych_to_yrg_0(_S241);
    var max_c_2 : f32 = _S241.y;
    var _S243 : f32 = _S242.value0_27.y;
    var max_c_3 : f32;
    if((_S243 < 0.0f))
    {
        max_c_3 = s_apply_min_0(-0.21902142465114594f / _S241.z, max_c_2).value0_13;
    }
    else
    {
        max_c_3 = max_c_2;
    }
    var _S244 : f32 = _S242.value0_27.z;
    if((_S244 < 0.0f))
    {
        max_c_3 = s_apply_min_0(-0.54371398687362671f / _S241.w, max_c_3).value0_13;
    }
    if(((_S243 + _S244) > 1.0f))
    {
        max_c_3 = s_apply_min_0(0.23726457357406616f / (_S241.z + _S241.w), max_c_3).value0_13;
    }
    var _S245 : Tuple_24;
    _S245.value0_30 = vec4<f32>(_S241.x, max_c_3, _S241.z, _S241.w);
    return _S245;
}

struct s_paramCtx_s_bwdCallableCtx_gamut_check_yrg_0
{
     value0_31 : vec4<f32>,
};

struct s_bwdCallableCtx_gamut_check_yrg_0
{
     value0_32 : s_paramCtx_s_bwdCallableCtx_gamut_check_yrg_0,
};

fn s_bwdProp_gamut_check_yrg_0( _S246 : s_bwdCallableCtx_gamut_check_yrg_0,  _S247 : ptr<function, vec4<f32>>,  _S248 : vec4<f32>)
{
    var _S249 : Tuple_23 = s_apply_ych_to_yrg_0(_S246.value0_32.value0_31);
    var _S250 : s_paramCtx_s_bwdCallableCtx_ych_to_yrg_0;
    _S250.value0_28 = _S246.value0_32.value0_31;
    var _S251 : s_bwdCallableCtx_ych_to_yrg_0 = s_bwdCallableCtx_ych_to_yrg_0( _S250 );
    var max_c_4 : f32 = _S246.value0_32.value0_31.y;
    var _S252 : f32 = _S249.value0_27.y;
    var _S253 : bool = (_S252 < 0.0f);
    var max_c_5 : f32;
    var _S254 : f32;
    var _S255 : s_bwdCallableCtx_min_0;
    if(_S253)
    {
        var _S256 : f32 = _S246.value0_32.value0_31.z;
        var _S257 : f32 = -0.21902142465114594f / _S256;
        var _S258 : f32 = _S256 * _S256;
        var _S259 : Tuple_11 = s_apply_min_0(_S257, max_c_4);
        var _S260 : s_bwdCallableCtx_min_0;
        _S260._S81 = _S257;
        _S260._S82 = max_c_4;
        max_c_5 = _S259.value0_13;
        _S255 = _S260;
        _S254 = _S258;
    }
    else
    {
        max_c_5 = max_c_4;
        _S255._S81 = 0.0f;
        _S255._S82 = 0.0f;
        _S254 = 0.0f;
    }
    var _S261 : f32 = _S249.value0_27.z;
    var _S262 : bool = (_S261 < 0.0f);
    var _S263 : f32;
    var _S264 : s_bwdCallableCtx_min_0;
    if(_S262)
    {
        var _S265 : f32 = _S246.value0_32.value0_31.w;
        var _S266 : f32 = -0.54371398687362671f / _S265;
        var _S267 : f32 = _S265 * _S265;
        var _S268 : Tuple_11 = s_apply_min_0(_S266, max_c_5);
        var _S269 : s_bwdCallableCtx_min_0;
        _S269._S81 = _S266;
        _S269._S82 = max_c_5;
        max_c_5 = _S268.value0_13;
        _S264 = _S269;
        _S263 = _S267;
    }
    else
    {
        _S264._S81 = 0.0f;
        _S264._S82 = 0.0f;
        _S263 = 0.0f;
    }
    var _S270 : bool = ((_S252 + _S261) > 1.0f);
    var _S271 : s_bwdCallableCtx_min_0;
    if(_S270)
    {
        var _S272 : f32 = _S246.value0_32.value0_31.z + _S246.value0_32.value0_31.w;
        var _S273 : f32 = _S272 * _S272;
        var _S274 : s_bwdCallableCtx_min_0;
        _S274._S81 = 0.23726457357406616f / _S272;
        _S274._S82 = max_c_5;
        _S271 = _S274;
        max_c_5 = _S273;
    }
    else
    {
        _S271._S81 = 0.0f;
        _S271._S82 = 0.0f;
        max_c_5 = 0.0f;
    }
    var _S275 : vec4<f32> = vec4<f32>(_S248[i32(0)], 0.0f, _S248[i32(2)], _S248[i32(3)]);
    var _S276 : vec4<f32>;
    if(_S270)
    {
        var _S277 : f32 = 0.0f;
        var _S278 : f32 = 0.0f;
        s_bwdProp_min_0(_S271, &(_S277), &(_S278), _S248[i32(1)]);
        var _S279 : f32 = 0.23726457357406616f * - (_S277 / max_c_5);
        var _S280 : vec4<f32> = _S275 + vec4<f32>(0.0f, 0.0f, _S279, _S279);
        max_c_5 = _S278;
        _S276 = _S280;
    }
    else
    {
        max_c_5 = _S248[i32(1)];
        _S276 = _S275;
    }
    if(_S262)
    {
        var _S281 : f32 = 0.0f;
        var _S282 : f32 = 0.0f;
        s_bwdProp_min_0(_S264, &(_S281), &(_S282), max_c_5);
        var _S283 : vec4<f32> = _S276 + vec4<f32>(0.0f, 0.0f, 0.0f, -0.54371398687362671f * - (_S281 / _S263));
        max_c_5 = _S282;
        _S276 = _S283;
    }
    if(_S253)
    {
        var _S284 : f32 = 0.0f;
        var _S285 : f32 = 0.0f;
        s_bwdProp_min_0(_S255, &(_S284), &(_S285), max_c_5);
        var _S286 : vec4<f32> = _S276 + vec4<f32>(0.0f, 0.0f, -0.21902142465114594f * - (_S284 / _S254), 0.0f);
        max_c_5 = _S285;
        _S276 = _S286;
    }
    const _S287 : vec3<f32> = vec3<f32>(0.0f, 0.0f, 0.0f);
    var _S288 : vec4<f32> = vec4<f32>(0.0f);
    s_bwdProp_ych_to_yrg_0(_S251, &(_S288), _S287);
    (*_S247) = _S288 + _S276 + vec4<f32>(0.0f, max_c_5, 0.0f, 0.0f);
    return;
}

fn s_fwd_gamut_check_yrg_0( dpych_1 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S289 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( dpych_1.primal_0, dpych_1.differential_0 );
    var _S290 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ych_to_yrg_0(_S289);
    var max_c_6 : f32 = dpych_1.primal_0.y;
    var s_diff_max_c_0 : f32 = dpych_1.differential_0.y;
    var _S291 : f32 = _S290.primal_0.y;
    var max_c_7 : f32;
    var s_diff_max_c_1 : f32;
    if((_S291 < 0.0f))
    {
        var _S292 : f32 = dpych_1.primal_0.z;
        var _S293 : DiffPair_float_0 = DiffPair_float_0( -0.21902142465114594f / _S292, (0.0f - -0.21902142465114594f * dpych_1.differential_0.z) / (_S292 * _S292) );
        var _S294 : DiffPair_float_0 = DiffPair_float_0( max_c_6, s_diff_max_c_0 );
        var _S295 : DiffPair_float_0 = _d_min_1(_S293, _S294);
        max_c_7 = _S295.primal_0;
        s_diff_max_c_1 = _S295.differential_0;
    }
    else
    {
        max_c_7 = max_c_6;
        s_diff_max_c_1 = s_diff_max_c_0;
    }
    var _S296 : f32 = _S290.primal_0.z;
    if((_S296 < 0.0f))
    {
        var _S297 : f32 = dpych_1.primal_0.w;
        var _S298 : DiffPair_float_0 = DiffPair_float_0( -0.54371398687362671f / _S297, (0.0f - -0.54371398687362671f * dpych_1.differential_0.w) / (_S297 * _S297) );
        var _S299 : DiffPair_float_0 = DiffPair_float_0( max_c_7, s_diff_max_c_1 );
        var _S300 : DiffPair_float_0 = _d_min_1(_S298, _S299);
        max_c_7 = _S300.primal_0;
        s_diff_max_c_1 = _S300.differential_0;
    }
    if(((_S291 + _S296) > 1.0f))
    {
        var _S301 : f32 = dpych_1.primal_0.z + dpych_1.primal_0.w;
        var _S302 : DiffPair_float_0 = DiffPair_float_0( 0.23726457357406616f / _S301, (0.0f - 0.23726457357406616f * (dpych_1.differential_0.z + dpych_1.differential_0.w)) / (_S301 * _S301) );
        var _S303 : DiffPair_float_0 = DiffPair_float_0( max_c_7, s_diff_max_c_1 );
        var _S304 : DiffPair_float_0 = _d_min_1(_S302, _S303);
        max_c_7 = _S304.primal_0;
        s_diff_max_c_1 = _S304.differential_0;
    }
    var _S305 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(dpych_1.primal_0.x, max_c_7, dpych_1.primal_0.z, dpych_1.primal_0.w), vec4<f32>(dpych_1.differential_0.x, s_diff_max_c_1, dpych_1.differential_0.z, dpych_1.differential_0.w) );
    return _S305;
}

fn yrg_to_lms_0( yrg_2 : vec3<f32>) -> vec3<f32>
{
    var _S306 : f32 = yrg_2.y;
    var _S307 : f32 = yrg_2.z;
    var lms_1 : vec3<f32> = (((vec3<f32>(_S306, _S307, 1.0f - _S306 - _S307)) * (mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f))));
    var denominator_0 : f32 = 0.68990272283554077f * lms_1.x + 0.34832188487052917f * lms_1.y;
    var a_5 : f32;
    if(denominator_0 != 0.0f)
    {
        a_5 = yrg_2.x / denominator_0;
    }
    else
    {
        a_5 = 0.0f;
    }
    return lms_1 * vec3<f32>(a_5);
}

struct Tuple_25
{
     value0_33 : vec3<f32>,
};

fn s_apply_yrg_to_lms_0( _S308 : vec3<f32>) -> Tuple_25
{
    var _S309 : f32 = _S308.y;
    var _S310 : f32 = _S308.z;
    var _S311 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f), vec3<f32>(_S309, _S310, 1.0f - _S309 - _S310));
    var denominator_1 : f32 = 0.68990272283554077f * _S311.value0_17.x + 0.34832188487052917f * _S311.value0_17.y;
    var a_6 : f32;
    if(denominator_1 != 0.0f)
    {
        a_6 = _S308.x / denominator_1;
    }
    else
    {
        a_6 = 0.0f;
    }
    var _S312 : Tuple_25;
    _S312.value0_33 = _S311.value0_17 * vec3<f32>(a_6);
    return _S312;
}

struct s_paramCtx_s_bwdCallableCtx_yrg_to_lms_0
{
     value0_34 : vec3<f32>,
};

struct s_bwdCallableCtx_yrg_to_lms_0
{
     value0_35 : s_paramCtx_s_bwdCallableCtx_yrg_to_lms_0,
};

fn s_bwdProp_yrg_to_lms_0( _S313 : s_bwdCallableCtx_yrg_to_lms_0,  _S314 : ptr<function, vec3<f32>>,  _S315 : vec3<f32>)
{
    var _S316 : f32 = _S313.value0_35.value0_34.y;
    var _S317 : f32 = _S313.value0_35.value0_34.z;
    var _S318 : vec3<f32> = vec3<f32>(_S316, _S317, 1.0f - _S316 - _S317);
    var _S319 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f), _S318);
    var _S320 : s_bwdCallableCtx_mul_0;
    _S320._S103 = mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f);
    _S320._S104 = _S318;
    var _S321 : s_bwdCallableCtx_mul_0 = _S320;
    var denominator_2 : f32 = 0.68990272283554077f * _S319.value0_17.x + 0.34832188487052917f * _S319.value0_17.y;
    var _S322 : bool = denominator_2 != 0.0f;
    var a_7 : f32;
    var _S323 : f32;
    var _S324 : f32;
    if(_S322)
    {
        var _S325 : f32 = _S313.value0_35.value0_34.x;
        var _S326 : f32 = denominator_2 * denominator_2;
        a_7 = _S325 / denominator_2;
        _S323 = _S326;
        _S324 = _S325;
    }
    else
    {
        a_7 = 0.0f;
        _S323 = 0.0f;
        _S324 = 0.0f;
    }
    var _S327 : vec3<f32> = vec3<f32>(0.0f);
    var _S328 : vec3<f32> = _S319.value0_17 * _S315;
    var _S329 : f32 = _S328[i32(0)] + _S328[i32(1)] + _S328[i32(2)];
    var _S330 : vec3<f32> = vec3<f32>(a_7) * _S315;
    var _S331 : vec3<f32>;
    if(_S322)
    {
        var _S332 : f32 = _S329 / _S323;
        var _S333 : vec3<f32> = vec3<f32>(denominator_2 * _S332, 0.0f, 0.0f);
        a_7 = _S324 * - _S332;
        _S331 = _S333;
    }
    else
    {
        a_7 = 0.0f;
        _S331 = _S327;
    }
    var _S334 : vec3<f32> = _S330 + vec3<f32>(0.68990272283554077f * a_7, 0.34832188487052917f * a_7, 0.0f);
    var _S335 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S336 : vec3<f32> = _S327;
    s_bwdProp_mul_0(_S321, &(_S335), &(_S336), _S334);
    var _S337 : f32 = - _S336[i32(2)];
    (*_S314) = _S331 + vec3<f32>(0.0f, _S336[i32(0)] + _S337, _S336[i32(1)] + _S337);
    return;
}

fn s_fwd_yrg_to_lms_0( dpyrg_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S338 : f32 = dpyrg_0.primal_0.y;
    var _S339 : f32 = dpyrg_0.differential_0.y;
    var _S340 : f32 = dpyrg_0.primal_0.z;
    var _S341 : f32 = dpyrg_0.differential_0.z;
    var _S342 : vec3<f32> = vec3<f32>(_S338, _S340, 1.0f - _S338 - _S340);
    var _S343 : vec3<f32> = (((_S342) * (mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f))));
    var _S344 : vec3<f32> = (((_S342) * (mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f)))) + (((vec3<f32>(_S339, _S341, 0.0f - _S339 - _S341)) * (mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f))));
    var denominator_3 : f32 = 0.68990272283554077f * _S343.x + 0.34832188487052917f * _S343.y;
    var s_diff_denominator_0 : f32 = _S344.x * 0.68990272283554077f + _S344.y * 0.34832188487052917f;
    var a_8 : f32;
    var s_diff_a_1 : f32;
    if(denominator_3 != 0.0f)
    {
        var _S345 : f32 = dpyrg_0.primal_0.x;
        var _S346 : f32 = (dpyrg_0.differential_0.x * denominator_3 - _S345 * s_diff_denominator_0) / (denominator_3 * denominator_3);
        a_8 = _S345 / denominator_3;
        s_diff_a_1 = _S346;
    }
    else
    {
        a_8 = 0.0f;
        s_diff_a_1 = 0.0f;
    }
    var _S347 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S343 * vec3<f32>(a_8), _S344 * vec3<f32>(a_8) + vec3<f32>(s_diff_a_1) * _S343 );
    return _S347;
}

fn bounded_pow_0( x_22 : f32,  y_14 : f32) -> f32
{
    if((x_22 <= 0.0f))
    {
        return 0.0f;
    }
    return exp2(min(y_14 * log2(x_22), 32.0f));
}

struct Tuple_26
{
     value0_36 : f32,
};

fn s_apply_bounded_pow_0( _S348 : f32,  _S349 : f32) -> Tuple_26
{
    var _S350 : f32;
    if(!(_S348 <= 0.0f))
    {
        _S350 = s_apply_exp2_0(s_apply_min_0(_S349 * s_apply_log2_0(_S348).value0_12, 32.0f).value0_13).value0_11;
    }
    else
    {
        _S350 = 0.0f;
    }
    var _S351 : Tuple_26;
    _S351.value0_36 = _S350;
    return _S351;
}

struct s_paramCtx_s_bwdCallableCtx_bounded_pow_0
{
     value0_37 : f32,
     value1_0 : f32,
};

struct s_bwdCallableCtx_bounded_pow_0
{
     value0_38 : s_paramCtx_s_bwdCallableCtx_bounded_pow_0,
};

fn s_bwdProp_bounded_pow_0( _S352 : s_bwdCallableCtx_bounded_pow_0,  _S353 : ptr<function, f32>,  _S354 : ptr<function, f32>,  _S355 : f32)
{
    var _S356 : bool = !((_S352.value0_38.value0_37) <= 0.0f);
    var _S357 : s_bwdCallableCtx_exp2_0;
    var _S358 : s_bwdCallableCtx_min_0;
    var _S359 : f32;
    var _S360 : s_bwdCallableCtx_log2_0;
    if(_S356)
    {
        var _S361 : Tuple_10 = s_apply_log2_0(_S352.value0_38.value0_37);
        var _S362 : s_bwdCallableCtx_log2_0;
        _S362._S77 = _S352.value0_38.value0_37;
        var _S363 : f32 = _S352.value0_38.value1_0 * _S361.value0_12;
        var _S364 : Tuple_11 = s_apply_min_0(_S363, 32.0f);
        var _S365 : s_bwdCallableCtx_min_0;
        _S365._S81 = _S363;
        _S365._S82 = 32.0f;
        var _S366 : s_bwdCallableCtx_exp2_0;
        _S366._S73 = _S364.value0_13;
        _S357 = _S366;
        _S358 = _S365;
        _S359 = _S361.value0_12;
        _S360 = _S362;
    }
    else
    {
        _S357._S73 = 0.0f;
        _S358._S81 = 0.0f;
        _S358._S82 = 0.0f;
        _S359 = 0.0f;
        _S360._S77 = 0.0f;
    }
    var _S367 : f32;
    if(_S356)
    {
        var _S368 : f32 = 0.0f;
        s_bwdProp_exp2_0(_S357, &(_S368), _S355);
        var _S369 : f32 = 0.0f;
        var _S370 : f32 = 0.0f;
        s_bwdProp_min_0(_S358, &(_S369), &(_S370), _S368);
        var _S371 : f32 = _S352.value0_38.value1_0 * _S369;
        var _S372 : f32 = _S359 * _S369;
        var _S373 : f32 = 0.0f;
        s_bwdProp_log2_0(_S360, &(_S373), _S371);
        _S359 = _S373;
        _S367 = _S372;
    }
    else
    {
        _S359 = 0.0f;
        _S367 = 0.0f;
    }
    (*_S353) = _S359;
    (*_S354) = _S367;
    return;
}

fn s_fwd_bounded_pow_0( dpx_34 : DiffPair_float_0,  dpy_14 : DiffPair_float_0) -> DiffPair_float_0
{
    if(((dpx_34.primal_0) <= 0.0f))
    {
        var _S374 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
        return _S374;
    }
    var _S375 : DiffPair_float_0 = DiffPair_float_0( dpx_34.primal_0, dpx_34.differential_0 );
    var _S376 : DiffPair_float_0 = _d_log2_1(_S375);
    var _S377 : DiffPair_float_0 = DiffPair_float_0( dpy_14.primal_0 * _S376.primal_0, dpy_14.differential_0 * _S376.primal_0 + _S376.differential_0 * dpy_14.primal_0 );
    var _S378 : DiffPair_float_0 = DiffPair_float_0( 32.0f, 0.0f );
    var _S379 : DiffPair_float_0 = _d_min_1(_S377, _S378);
    var _S380 : DiffPair_float_0 = DiffPair_float_0( _S379.primal_0, _S379.differential_0 );
    var _S381 : DiffPair_float_0 = _d_exp2_1(_S380);
    var _S382 : DiffPair_float_0 = DiffPair_float_0( _S381.primal_0, _S381.differential_0 );
    return _S382;
}

fn bounded_pow_1( x_23 : vec3<f32>,  y_15 : vec3<f32>) -> vec3<f32>
{
    return vec3<f32>(bounded_pow_0(x_23.x, y_15.x), bounded_pow_0(x_23.y, y_15.y), bounded_pow_0(x_23.z, y_15.z));
}

struct Tuple_27
{
     value0_39 : vec3<f32>,
};

fn s_apply_bounded_pow_1( _S383 : vec3<f32>,  _S384 : vec3<f32>) -> Tuple_27
{
    var _S385 : Tuple_27;
    _S385.value0_39 = vec3<f32>(s_apply_bounded_pow_0(_S383.x, _S384.x).value0_36, s_apply_bounded_pow_0(_S383.y, _S384.y).value0_36, s_apply_bounded_pow_0(_S383.z, _S384.z).value0_36);
    return _S385;
}

struct s_paramCtx_s_bwdCallableCtx_bounded_pow_1
{
     value0_40 : vec3<f32>,
     value1_1 : vec3<f32>,
};

struct s_bwdCallableCtx_bounded_pow_1
{
     value0_41 : s_paramCtx_s_bwdCallableCtx_bounded_pow_1,
};

fn s_bwdProp_bounded_pow_1( _S386 : s_bwdCallableCtx_bounded_pow_1,  _S387 : ptr<function, vec3<f32>>,  _S388 : ptr<function, vec3<f32>>,  _S389 : vec3<f32>)
{
    var _S390 : f32 = _S386.value0_41.value1_1.x;
    var _S391 : s_paramCtx_s_bwdCallableCtx_bounded_pow_0;
    _S391.value0_37 = _S386.value0_41.value0_40.x;
    _S391.value1_0 = _S390;
    var _S392 : s_bwdCallableCtx_bounded_pow_0 = s_bwdCallableCtx_bounded_pow_0( _S391 );
    var _S393 : f32 = _S386.value0_41.value1_1.y;
    var _S394 : s_paramCtx_s_bwdCallableCtx_bounded_pow_0;
    _S394.value0_37 = _S386.value0_41.value0_40.y;
    _S394.value1_0 = _S393;
    var _S395 : s_bwdCallableCtx_bounded_pow_0 = s_bwdCallableCtx_bounded_pow_0( _S394 );
    var _S396 : f32 = _S386.value0_41.value1_1.z;
    var _S397 : s_paramCtx_s_bwdCallableCtx_bounded_pow_0;
    _S397.value0_37 = _S386.value0_41.value0_40.z;
    _S397.value1_0 = _S396;
    var _S398 : s_bwdCallableCtx_bounded_pow_0 = s_bwdCallableCtx_bounded_pow_0( _S397 );
    var _S399 : f32 = 0.0f;
    var _S400 : f32 = 0.0f;
    s_bwdProp_bounded_pow_0(_S398, &(_S399), &(_S400), _S389[i32(2)]);
    var _S401 : f32 = 0.0f;
    var _S402 : f32 = 0.0f;
    s_bwdProp_bounded_pow_0(_S395, &(_S401), &(_S402), _S389[i32(1)]);
    var _S403 : f32 = 0.0f;
    var _S404 : f32 = 0.0f;
    s_bwdProp_bounded_pow_0(_S392, &(_S403), &(_S404), _S389[i32(0)]);
    var _S405 : vec3<f32> = vec3<f32>(_S404, _S402, _S400);
    (*_S387) = vec3<f32>(_S403, _S401, _S399);
    (*_S388) = _S405;
    return;
}

fn s_fwd_bounded_pow_1( dpx_35 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_15 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S406 : DiffPair_float_0 = DiffPair_float_0( dpx_35.primal_0.x, dpx_35.differential_0.x );
    var _S407 : DiffPair_float_0 = DiffPair_float_0( dpy_15.primal_0.x, dpy_15.differential_0.x );
    var _S408 : DiffPair_float_0 = s_fwd_bounded_pow_0(_S406, _S407);
    var _S409 : DiffPair_float_0 = DiffPair_float_0( dpx_35.primal_0.y, dpx_35.differential_0.y );
    var _S410 : DiffPair_float_0 = DiffPair_float_0( dpy_15.primal_0.y, dpy_15.differential_0.y );
    var _S411 : DiffPair_float_0 = s_fwd_bounded_pow_0(_S409, _S410);
    var _S412 : DiffPair_float_0 = DiffPair_float_0( dpx_35.primal_0.z, dpx_35.differential_0.z );
    var _S413 : DiffPair_float_0 = DiffPair_float_0( dpy_15.primal_0.z, dpy_15.differential_0.z );
    var _S414 : DiffPair_float_0 = s_fwd_bounded_pow_0(_S412, _S413);
    var _S415 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S408.primal_0, _S411.primal_0, _S414.primal_0), vec3<f32>(_S408.differential_0, _S411.differential_0, _S414.differential_0) );
    return _S415;
}

fn pow0_1( x_24 : vec3<f32>,  y_16 : vec3<f32>) -> vec3<f32>
{
    return vec3<f32>(pow0_0(x_24.x, y_16.x), pow0_0(x_24.y, y_16.y), pow0_0(x_24.z, y_16.z));
}

struct Tuple_28
{
     value0_42 : vec3<f32>,
};

fn s_apply_pow0_1( _S416 : vec3<f32>,  _S417 : vec3<f32>) -> Tuple_28
{
    var _S418 : Tuple_28;
    _S418.value0_42 = vec3<f32>(s_apply_pow0_0(_S416.x, _S417.x).value0_21, s_apply_pow0_0(_S416.y, _S417.y).value0_21, s_apply_pow0_0(_S416.z, _S417.z).value0_21);
    return _S418;
}

struct s_paramCtx_s_bwdCallableCtx_pow0_0
{
     value0_43 : vec3<f32>,
     value1_2 : vec3<f32>,
};

struct s_bwdCallableCtx_pow0_1
{
     value0_44 : s_paramCtx_s_bwdCallableCtx_pow0_0,
};

fn s_bwdProp_pow0_1( _S419 : s_bwdCallableCtx_pow0_1,  _S420 : ptr<function, vec3<f32>>,  _S421 : ptr<function, vec3<f32>>,  _S422 : vec3<f32>)
{
    var _S423 : f32 = _S419.value0_44.value1_2.x;
    var _S424 : s_bwdCallableCtx_pow0_0;
    _S424._S122 = _S419.value0_44.value0_43.x;
    _S424._S123 = _S423;
    var _S425 : f32 = _S419.value0_44.value1_2.y;
    var _S426 : s_bwdCallableCtx_pow0_0;
    _S426._S122 = _S419.value0_44.value0_43.y;
    _S426._S123 = _S425;
    var _S427 : f32 = _S419.value0_44.value1_2.z;
    var _S428 : s_bwdCallableCtx_pow0_0;
    _S428._S122 = _S419.value0_44.value0_43.z;
    _S428._S123 = _S427;
    var _S429 : f32 = 0.0f;
    var _S430 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S428, &(_S429), &(_S430), _S422[i32(2)]);
    var _S431 : f32 = 0.0f;
    var _S432 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S426, &(_S431), &(_S432), _S422[i32(1)]);
    var _S433 : f32 = 0.0f;
    var _S434 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S424, &(_S433), &(_S434), _S422[i32(0)]);
    var _S435 : vec3<f32> = vec3<f32>(_S434, _S432, _S430);
    (*_S420) = vec3<f32>(_S433, _S431, _S429);
    (*_S421) = _S435;
    return;
}

fn s_fwd_pow0_0( dpx_36 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_16 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S436 : DiffPair_float_0 = DiffPair_float_0( dpx_36.primal_0.x, dpx_36.differential_0.x );
    var _S437 : DiffPair_float_0 = DiffPair_float_0( dpy_16.primal_0.x, dpy_16.differential_0.x );
    var _S438 : DiffPair_float_0 = pow0_forward_0(_S436, _S437);
    var _S439 : DiffPair_float_0 = DiffPair_float_0( dpx_36.primal_0.y, dpx_36.differential_0.y );
    var _S440 : DiffPair_float_0 = DiffPair_float_0( dpy_16.primal_0.y, dpy_16.differential_0.y );
    var _S441 : DiffPair_float_0 = pow0_forward_0(_S439, _S440);
    var _S442 : DiffPair_float_0 = DiffPair_float_0( dpx_36.primal_0.z, dpx_36.differential_0.z );
    var _S443 : DiffPair_float_0 = DiffPair_float_0( dpy_16.primal_0.z, dpy_16.differential_0.z );
    var _S444 : DiffPair_float_0 = pow0_forward_0(_S442, _S443);
    var _S445 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S438.primal_0, _S441.primal_0, _S444.primal_0), vec3<f32>(_S438.differential_0, _S441.differential_0, _S444.differential_0) );
    return _S445;
}

fn xyz_to_jzazbz_0( xyz_0 : vec3<f32>) -> vec3<f32>
{
    var _S446 : f32 = xyz_0.x;
    var _S447 : f32 = xyz_0.z;
    var t_1 : vec3<f32> = pow0_1(max((((vec3<f32>(1.1499999761581421f * _S446 - 0.14999997615814209f * _S447, 0.6600000262260437f * xyz_0.y - -0.3399999737739563f * _S446, _S447)) * (mat3x3<f32>(0.41478970646858215f, 0.57999902963638306f, 0.014647999778389931f, -0.2015099972486496f, 1.120648980140686f, 0.053100798279047012f, -0.016600800678133965f, 0.26480001211166382f, 0.66847991943359375f)))) / vec3<f32>(10000.0f), vec3<f32>(0.0f)), vec3<f32>(0.1593017578125f));
    var iab_0 : vec3<f32> = (((pow0_1((vec3<f32>(0.8359375f) + vec3<f32>(18.8515625f) * t_1) / (vec3<f32>(1.0f) + vec3<f32>(18.6875f) * t_1), vec3<f32>(134.03437805175781f))) * (mat3x3<f32>(0.5f, 0.5f, 0.0f, 3.5239999294281006f, -4.0667080879211426f, 0.54270797967910767f, 0.19907599687576294f, 1.0967990159988403f, -1.2958749532699585f))));
    var _S448 : f32 = iab_0.x;
    return vec3<f32>(max(0.43999999761581421f * _S448 / (1.0f + -0.56000000238418579f * _S448) - 1.62954996718589484e-11f, 0.0f), iab_0.y, iab_0.z);
}

struct Tuple_29
{
     value0_45 : vec3<f32>,
};

fn s_apply_xyz_to_jzazbz_0( _S449 : vec3<f32>) -> Tuple_29
{
    var _S450 : f32 = _S449.x;
    var _S451 : f32 = _S449.z;
    var _S452 : Tuple_28 = s_apply_pow0_1(s_apply_max_1(s_apply_mul_0(mat3x3<f32>(0.41478970646858215f, 0.57999902963638306f, 0.014647999778389931f, -0.2015099972486496f, 1.120648980140686f, 0.053100798279047012f, -0.016600800678133965f, 0.26480001211166382f, 0.66847991943359375f), vec3<f32>(1.1499999761581421f * _S450 - 0.14999997615814209f * _S451, 0.6600000262260437f * _S449.y - -0.3399999737739563f * _S450, _S451)).value0_17 / vec3<f32>(10000.0f), vec3<f32>(0.0f)).value0_15, vec3<f32>(0.1593017578125f));
    var _S453 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(0.5f, 0.5f, 0.0f, 3.5239999294281006f, -4.0667080879211426f, 0.54270797967910767f, 0.19907599687576294f, 1.0967990159988403f, -1.2958749532699585f), s_apply_pow0_1((vec3<f32>(0.8359375f) + vec3<f32>(18.8515625f) * _S452.value0_42) / (vec3<f32>(1.0f) + vec3<f32>(18.6875f) * _S452.value0_42), vec3<f32>(134.03437805175781f)).value0_42);
    var _S454 : f32 = _S453.value0_17.x;
    var _S455 : Tuple_29;
    _S455.value0_45 = vec3<f32>(s_apply_max_2(0.43999999761581421f * _S454 / (1.0f + -0.56000000238418579f * _S454) - 1.62954996718589484e-11f, 0.0f).value0_18, _S453.value0_17.y, _S453.value0_17.z);
    return _S455;
}

struct s_paramCtx_s_bwdCallableCtx_xyz_to_jzazbz_0
{
     value0_46 : vec3<f32>,
};

struct s_bwdCallableCtx_xyz_to_jzazbz_0
{
     value0_47 : s_paramCtx_s_bwdCallableCtx_xyz_to_jzazbz_0,
};

fn s_bwdProp_xyz_to_jzazbz_0( _S456 : s_bwdCallableCtx_xyz_to_jzazbz_0,  _S457 : ptr<function, vec3<f32>>,  _S458 : vec3<f32>)
{
    var _S459 : f32 = _S456.value0_47.value0_46.x;
    var _S460 : f32 = _S456.value0_47.value0_46.z;
    var xyz_prime_0 : vec3<f32> = vec3<f32>(1.1499999761581421f * _S459 - 0.14999997615814209f * _S460, 0.6600000262260437f * _S456.value0_47.value0_46.y - -0.3399999737739563f * _S459, _S460);
    var _S461 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(0.41478970646858215f, 0.57999902963638306f, 0.014647999778389931f, -0.2015099972486496f, 1.120648980140686f, 0.053100798279047012f, -0.016600800678133965f, 0.26480001211166382f, 0.66847991943359375f), xyz_prime_0);
    var _S462 : s_bwdCallableCtx_mul_0;
    _S462._S103 = mat3x3<f32>(0.41478970646858215f, 0.57999902963638306f, 0.014647999778389931f, -0.2015099972486496f, 1.120648980140686f, 0.053100798279047012f, -0.016600800678133965f, 0.26480001211166382f, 0.66847991943359375f);
    _S462._S104 = xyz_prime_0;
    var _S463 : vec3<f32> = _S461.value0_17 / vec3<f32>(10000.0f);
    var _S464 : vec3<f32> = vec3<f32>(0.0f);
    var _S465 : Tuple_13 = s_apply_max_1(_S463, _S464);
    var _S466 : s_bwdCallableCtx_max_1;
    _S466._S93 = _S463;
    _S466._S94 = _S464;
    var _S467 : vec3<f32> = vec3<f32>(0.1593017578125f);
    var _S468 : Tuple_28 = s_apply_pow0_1(_S465.value0_15, _S467);
    var _S469 : s_paramCtx_s_bwdCallableCtx_pow0_0;
    _S469.value0_43 = _S465.value0_15;
    _S469.value1_2 = _S467;
    var _S470 : s_bwdCallableCtx_pow0_1 = s_bwdCallableCtx_pow0_1( _S469 );
    var _S471 : vec3<f32> = vec3<f32>(18.8515625f);
    var _S472 : vec3<f32> = vec3<f32>(0.8359375f) + _S471 * _S468.value0_42;
    var _S473 : vec3<f32> = vec3<f32>(18.6875f);
    var _S474 : vec3<f32> = vec3<f32>(1.0f) + _S473 * _S468.value0_42;
    var _S475 : vec3<f32> = _S472 / _S474;
    var _S476 : vec3<f32> = _S474 * _S474;
    var _S477 : vec3<f32> = vec3<f32>(134.03437805175781f);
    var _S478 : Tuple_28 = s_apply_pow0_1(_S475, _S477);
    var _S479 : s_paramCtx_s_bwdCallableCtx_pow0_0;
    _S479.value0_43 = _S475;
    _S479.value1_2 = _S477;
    var _S480 : s_bwdCallableCtx_pow0_1 = s_bwdCallableCtx_pow0_1( _S479 );
    var _S481 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(0.5f, 0.5f, 0.0f, 3.5239999294281006f, -4.0667080879211426f, 0.54270797967910767f, 0.19907599687576294f, 1.0967990159988403f, -1.2958749532699585f), _S478.value0_42);
    var _S482 : s_bwdCallableCtx_mul_0;
    _S482._S103 = mat3x3<f32>(0.5f, 0.5f, 0.0f, 3.5239999294281006f, -4.0667080879211426f, 0.54270797967910767f, 0.19907599687576294f, 1.0967990159988403f, -1.2958749532699585f);
    _S482._S104 = _S478.value0_42;
    var _S483 : f32 = _S481.value0_17.x;
    var _S484 : f32 = 0.43999999761581421f * _S483;
    var _S485 : f32 = 1.0f + -0.56000000238418579f * _S483;
    var _S486 : f32 = _S485 * _S485;
    var _S487 : s_bwdCallableCtx_max_2;
    _S487._S111 = _S484 / _S485 - 1.62954996718589484e-11f;
    _S487._S112 = 0.0f;
    var _S488 : f32 = 0.0f;
    var _S489 : f32 = 0.0f;
    s_bwdProp_max_2(_S487, &(_S488), &(_S489), _S458[i32(0)]);
    var _S490 : f32 = _S488 / _S486;
    var _S491 : vec3<f32> = vec3<f32>(-0.56000000238418579f * (_S484 * - _S490) + 0.43999999761581421f * (_S485 * _S490), _S458[i32(1)], _S458[i32(2)]);
    var _S492 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S493 : mat3x3<f32> = _S492;
    var _S494 : vec3<f32> = vec3<f32>(0.0f);
    var _S495 : vec3<f32> = _S494;
    s_bwdProp_mul_0(_S482, &(_S493), &(_S495), _S491);
    var _S496 : vec3<f32> = _S494;
    var _S497 : vec3<f32> = _S494;
    s_bwdProp_pow0_1(_S480, &(_S496), &(_S497), _S495);
    var _S498 : vec3<f32> = _S496 / _S476;
    var _S499 : vec3<f32> = _S473 * (_S472 * (vec3<f32>(0) - _S498)) + _S471 * (_S474 * _S498);
    var _S500 : vec3<f32> = _S494;
    var _S501 : vec3<f32> = _S494;
    s_bwdProp_pow0_1(_S470, &(_S500), &(_S501), _S499);
    var _S502 : vec3<f32> = _S494;
    var _S503 : vec3<f32> = _S494;
    s_bwdProp_max_1(_S466, &(_S502), &(_S503), _S500);
    var _S504 : vec3<f32> = vec3<f32>(9.9999997473787516e-05f) * _S502;
    var _S505 : mat3x3<f32> = _S492;
    var _S506 : vec3<f32> = _S494;
    s_bwdProp_mul_0(_S462, &(_S505), &(_S506), _S504);
    (*_S457) = vec3<f32>(-0.3399999737739563f * - _S506[i32(1)] + 1.1499999761581421f * _S506[i32(0)], 0.6600000262260437f * _S506[i32(1)], _S506[i32(2)] + 0.14999997615814209f * - _S506[i32(0)]);
    return;
}

fn s_fwd_xyz_to_jzazbz_0( dpxyz_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S507 : f32 = dpxyz_0.primal_0.x;
    var _S508 : f32 = dpxyz_0.differential_0.x;
    var _S509 : f32 = dpxyz_0.primal_0.z;
    var _S510 : f32 = dpxyz_0.differential_0.z;
    var xyz_prime_1 : vec3<f32> = vec3<f32>(1.1499999761581421f * _S507 - 0.14999997615814209f * _S509, 0.6600000262260437f * dpxyz_0.primal_0.y - -0.3399999737739563f * _S507, _S509);
    var _S511 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S512 : vec3<f32> = vec3<f32>(0.0f);
    var _S513 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( (((xyz_prime_1) * (mat3x3<f32>(0.41478970646858215f, 0.57999902963638306f, 0.014647999778389931f, -0.2015099972486496f, 1.120648980140686f, 0.053100798279047012f, -0.016600800678133965f, 0.26480001211166382f, 0.66847991943359375f)))) / vec3<f32>(10000.0f), ((((xyz_prime_1) * (_S511))) + (((vec3<f32>(_S508 * 1.1499999761581421f - _S510 * 0.14999997615814209f, dpxyz_0.differential_0.y * 0.6600000262260437f - _S508 * -0.3399999737739563f, _S510)) * (mat3x3<f32>(0.41478970646858215f, 0.57999902963638306f, 0.014647999778389931f, -0.2015099972486496f, 1.120648980140686f, 0.053100798279047012f, -0.016600800678133965f, 0.26480001211166382f, 0.66847991943359375f))))) * vec3<f32>(9.9999997473787516e-05f) );
    var _S514 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0f), _S512 );
    var _S515 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_max_vector_3(_S513, _S514);
    var _S516 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S515.primal_0, _S515.differential_0 );
    var _S517 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.1593017578125f), _S512 );
    var _S518 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_pow0_0(_S516, _S517);
    var _S519 : vec3<f32> = vec3<f32>(18.8515625f);
    var _S520 : vec3<f32> = vec3<f32>(0.8359375f) + _S519 * _S518.primal_0;
    var _S521 : vec3<f32> = vec3<f32>(18.6875f);
    var _S522 : vec3<f32> = vec3<f32>(1.0f) + _S521 * _S518.primal_0;
    var _S523 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S520 / _S522, (_S518.differential_0 * _S519 * _S522 - _S520 * (_S518.differential_0 * _S521)) / (_S522 * _S522) );
    var _S524 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(134.03437805175781f), _S512 );
    var _S525 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_pow0_0(_S523, _S524);
    var _S526 : vec3<f32> = (((_S525.primal_0) * (mat3x3<f32>(0.5f, 0.5f, 0.0f, 3.5239999294281006f, -4.0667080879211426f, 0.54270797967910767f, 0.19907599687576294f, 1.0967990159988403f, -1.2958749532699585f))));
    var _S527 : vec3<f32> = (((_S525.primal_0) * (_S511))) + (((_S525.differential_0) * (mat3x3<f32>(0.5f, 0.5f, 0.0f, 3.5239999294281006f, -4.0667080879211426f, 0.54270797967910767f, 0.19907599687576294f, 1.0967990159988403f, -1.2958749532699585f))));
    var _S528 : f32 = _S526.x;
    var _S529 : f32 = _S527.x;
    var _S530 : f32 = 0.43999999761581421f * _S528;
    var _S531 : f32 = 1.0f + -0.56000000238418579f * _S528;
    var _S532 : DiffPair_float_0 = DiffPair_float_0( _S530 / _S531 - 1.62954996718589484e-11f, (_S529 * 0.43999999761581421f * _S531 - _S530 * (_S529 * -0.56000000238418579f)) / (_S531 * _S531) );
    var _S533 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S534 : DiffPair_float_0 = _d_max_1(_S532, _S533);
    var _S535 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S534.primal_0, _S526.y, _S526.z), vec3<f32>(_S534.differential_0, _S527.y, _S527.z) );
    return _S535;
}

fn lookup_gamut_0( hue_0 : f32) -> f32
{
    var x_25 : f32 = 512.0f * (hue_0 + 3.1415927410125732f) / 6.2831854820251465f;
    var x_prev_0 : f32 = floor(x_25);
    var i_0 : u32 = ((bitcast<u32>((i32(x_prev_0)))) & (u32(511)));
    var y_17 : f32 = gamut_lut_0[i_0];
    return y_17 + (x_25 - x_prev_0) * (gamut_lut_0[((i_0 + u32(1)) & (u32(511)))] - y_17);
}

fn s_fwd_lookup_gamut_0( dphue_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var x_26 : f32 = 512.0f * (dphue_0.primal_0 + 3.1415927410125732f) / 6.2831854820251465f;
    var x_prev_1 : f32 = floor(x_26);
    var i_1 : u32 = ((bitcast<u32>((i32(x_prev_1)))) & (u32(511)));
    var y_18 : f32 = gamut_lut_0[i_1];
    var _S536 : f32 = gamut_lut_0[((i_1 + u32(1)) & (u32(511)))] - y_18;
    var _S537 : DiffPair_float_0 = DiffPair_float_0( y_18 + (x_26 - x_prev_1) * _S536, dphue_0.differential_0 * 512.0f * 0.15915493667125702f * _S536 );
    return _S537;
}

struct s_minCtx_s_bwdCallableCtx_lookup_gamut_0
{
     value0_48 : f32,
     value1_3 : f32,
};

struct Tuple_30
{
     value0_49 : f32,
     value1_4 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0,
};

fn s_apply_lookup_gamut_0( _S538 : f32) -> Tuple_30
{
    var _S539 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0;
    _S539.value0_48 = 0.0f;
    _S539.value1_3 = 0.0f;
    var x_27 : f32 = 512.0f * (_S538 + 3.1415927410125732f) / 6.2831854820251465f;
    var x_prev_2 : f32 = floor(x_27);
    var i_2 : u32 = ((bitcast<u32>((i32(x_prev_2)))) & (u32(511)));
    var j_0 : u32 = ((i_2 + u32(1)) & (u32(511)));
    var y_19 : f32 = gamut_lut_0[i_2];
    _S539.value0_48 = y_19;
    var _S540 : f32 = x_27 - x_prev_2;
    var _S541 : f32 = gamut_lut_0[j_0];
    _S539.value1_3 = _S541;
    var _S542 : Tuple_30;
    _S542.value0_49 = y_19 + _S540 * (_S541 - y_19);
    _S542.value1_4 = _S539;
    return _S542;
}

struct s_bwdCallableCtx_lookup_gamut_0
{
     value1_5 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0,
};

fn s_bwdProp_lookup_gamut_0( _S543 : s_bwdCallableCtx_lookup_gamut_0,  _S544 : ptr<function, f32>,  _S545 : f32)
{
    (*_S544) = 512.0f * (0.15915493667125702f * ((_S543.value1_5.value1_3 - _S543.value1_5.value0_48) * _S545));
    return;
}

fn soft_clip_0( x_28 : f32,  soft_0 : f32,  hard_0 : f32) -> f32
{
    if((x_28 <= soft_0))
    {
        return x_28;
    }
    var norm_1 : f32 = hard_0 - soft_0;
    if((norm_1 <= 0.0f))
    {
        return soft_0;
    }
    return soft_0 + (1.0f - exp(- (x_28 - soft_0) / norm_1)) * norm_1;
}

struct Tuple_31
{
     value0_50 : f32,
};

fn s_apply_soft_clip_0( _S546 : f32,  _S547 : f32,  _S548 : f32) -> Tuple_31
{
    var _S549 : bool = !(_S546 <= _S547);
    var _S550 : f32;
    if(_S549)
    {
        var norm_2 : f32 = _S548 - _S547;
        var _runFlag_0 : bool;
        if((norm_2 <= 0.0f))
        {
            _runFlag_0 = false;
            _S550 = _S547;
        }
        else
        {
            _runFlag_0 = _S549;
            _S550 = _S546;
        }
        if(_runFlag_0)
        {
            _S550 = _S547 + (1.0f - s_apply_exp_0(- (_S546 - _S547) / norm_2).value0_14) * norm_2;
        }
    }
    else
    {
        _S550 = _S546;
    }
    var _S551 : Tuple_31;
    _S551.value0_50 = _S550;
    return _S551;
}

struct s_paramCtx_s_bwdCallableCtx_soft_clip_0
{
     value0_51 : f32,
     value1_6 : f32,
     value2_0 : f32,
};

struct s_bwdCallableCtx_soft_clip_0
{
     value0_52 : s_paramCtx_s_bwdCallableCtx_soft_clip_0,
};

fn s_bwdProp_soft_clip_0( _S552 : s_bwdCallableCtx_soft_clip_0,  _S553 : ptr<function, f32>,  _S554 : ptr<function, f32>,  _S555 : ptr<function, f32>,  _S556 : f32)
{
    var _S557 : bool = ((_S552.value0_52.value0_51) <= (_S552.value0_52.value1_6));
    var _S558 : bool = !_S557;
    var _runFlag_1 : bool;
    var _S559 : bool;
    var _S560 : f32;
    var _S561 : f32;
    var _S562 : f32;
    var _S563 : f32;
    var _S564 : s_bwdCallableCtx_exp_0;
    if(_S558)
    {
        var norm_3 : f32 = _S552.value0_52.value2_0 - _S552.value0_52.value1_6;
        var _S565 : bool = (norm_3 <= 0.0f);
        if(_S565)
        {
            _runFlag_1 = false;
        }
        else
        {
            _runFlag_1 = _S558;
        }
        if(_runFlag_1)
        {
            var _S566 : f32 = - (_S552.value0_52.value0_51 - _S552.value0_52.value1_6);
            var _S567 : f32 = _S566 / norm_3;
            var _S568 : f32 = norm_3 * norm_3;
            var _S569 : Tuple_12 = s_apply_exp_0(_S567);
            var _S570 : s_bwdCallableCtx_exp_0;
            _S570._S89 = _S567;
            _S560 = 1.0f - _S569.value0_14;
            _S564 = _S570;
            _S561 = _S568;
            _S562 = _S566;
        }
        else
        {
            _S560 = 0.0f;
            _S564._S89 = 0.0f;
            _S561 = 0.0f;
            _S562 = 0.0f;
        }
        var _S571 : f32 = _S561;
        var _S572 : f32 = _S562;
        _S561 = norm_3;
        _S562 = _S571;
        _S563 = _S572;
        _S559 = _S565;
    }
    else
    {
        _runFlag_1 = false;
        _S560 = 0.0f;
        _S561 = 0.0f;
        _S564._S89 = 0.0f;
        _S562 = 0.0f;
        _S563 = 0.0f;
        _S559 = false;
    }
    if(_S558)
    {
        if(_runFlag_1)
        {
            var _S573 : f32 = _S560 * _S556;
            var _S574 : f32 = - (_S561 * _S556);
            var _S575 : f32 = 0.0f;
            s_bwdProp_exp_0(_S564, &(_S575), _S574);
            var _S576 : f32 = _S575 / _S562;
            var _S577 : f32 = - (_S561 * _S576);
            var _S578 : f32 = _S556 + - _S577;
            var _S579 : f32 = _S573 + _S563 * - _S576;
            _S560 = 0.0f;
            _S561 = _S578;
            _S562 = _S579;
            _S563 = _S577;
        }
        else
        {
            _S560 = _S556;
            _S561 = 0.0f;
            _S562 = 0.0f;
            _S563 = 0.0f;
        }
        if(_S559)
        {
            _S560 = _S560 + _S561;
            _S561 = 0.0f;
        }
        else
        {
            var _S580 : f32 = _S560;
            _S560 = _S561;
            _S561 = _S580;
        }
        var _S581 : f32 = - _S562 + _S560;
        var _S582 : f32 = _S562;
        _S560 = _S561;
        _S561 = _S563;
        _S562 = _S581;
        _S563 = _S582;
    }
    else
    {
        _S560 = _S556;
        _S561 = 0.0f;
        _S562 = 0.0f;
        _S563 = 0.0f;
    }
    if(_S557)
    {
        _S560 = _S560 + _S561;
    }
    else
    {
        _S560 = _S561;
    }
    (*_S553) = _S560;
    (*_S554) = _S562;
    (*_S555) = _S563;
    return;
}

fn s_fwd_soft_clip_0( dpx_37 : DiffPair_float_0,  dpsoft_0 : DiffPair_float_0,  dphard_0 : DiffPair_float_0) -> DiffPair_float_0
{
    if(((dpx_37.primal_0) <= (dpsoft_0.primal_0)))
    {
        var _S583 : DiffPair_float_0 = DiffPair_float_0( dpx_37.primal_0, dpx_37.differential_0 );
        return _S583;
    }
    var norm_4 : f32 = dphard_0.primal_0 - dpsoft_0.primal_0;
    var s_diff_norm_0 : f32 = dphard_0.differential_0 - dpsoft_0.differential_0;
    if((norm_4 <= 0.0f))
    {
        var _S584 : DiffPair_float_0 = DiffPair_float_0( dpsoft_0.primal_0, dpsoft_0.differential_0 );
        return _S584;
    }
    var _S585 : f32 = - (dpx_37.primal_0 - dpsoft_0.primal_0);
    var _S586 : DiffPair_float_0 = DiffPair_float_0( _S585 / norm_4, (- (dpx_37.differential_0 - dpsoft_0.differential_0) * norm_4 - _S585 * s_diff_norm_0) / (norm_4 * norm_4) );
    var _S587 : DiffPair_float_0 = _d_exp_1(_S586);
    var _S588 : f32 = 1.0f - _S587.primal_0;
    var _S589 : DiffPair_float_0 = DiffPair_float_0( dpsoft_0.primal_0 + _S588 * norm_4, dpsoft_0.differential_0 + ((0.0f - _S587.differential_0) * norm_4 + s_diff_norm_0 * _S588) );
    return _S589;
}

fn jz_to_iz_0( jz_0 : f32) -> f32
{
    var iz_0 : f32 = jz_0 + 1.62954996718589484e-11f;
    return max(iz_0 / (0.43999999761581421f - -0.56000000238418579f * iz_0), 0.0f);
}

struct Tuple_32
{
     value0_53 : f32,
};

fn s_apply_jz_to_iz_0( _S590 : f32) -> Tuple_32
{
    var iz_1 : f32 = _S590 + 1.62954996718589484e-11f;
    var _S591 : Tuple_32;
    _S591.value0_53 = s_apply_max_2(iz_1 / (0.43999999761581421f - -0.56000000238418579f * iz_1), 0.0f).value0_18;
    return _S591;
}

struct s_paramCtx_s_bwdCallableCtx_jz_to_iz_0
{
     value0_54 : f32,
};

struct s_bwdCallableCtx_jz_to_iz_0
{
     value0_55 : s_paramCtx_s_bwdCallableCtx_jz_to_iz_0,
};

fn s_bwdProp_jz_to_iz_0( _S592 : s_bwdCallableCtx_jz_to_iz_0,  _S593 : ptr<function, f32>,  _S594 : f32)
{
    var iz_2 : f32 = _S592.value0_55.value0_54 + 1.62954996718589484e-11f;
    var _S595 : f32 = 0.43999999761581421f - -0.56000000238418579f * iz_2;
    var _S596 : f32 = _S595 * _S595;
    var _S597 : s_bwdCallableCtx_max_2;
    _S597._S111 = iz_2 / _S595;
    _S597._S112 = 0.0f;
    var _S598 : f32 = 0.0f;
    var _S599 : f32 = 0.0f;
    s_bwdProp_max_2(_S597, &(_S598), &(_S599), _S594);
    var _S600 : f32 = _S598 / _S596;
    (*_S593) = _S595 * _S600 + -0.56000000238418579f * - (iz_2 * - _S600);
    return;
}

fn s_fwd_jz_to_iz_0( dpjz_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var iz_3 : f32 = dpjz_0.primal_0 + 1.62954996718589484e-11f;
    var _S601 : f32 = 0.43999999761581421f - -0.56000000238418579f * iz_3;
    var _S602 : DiffPair_float_0 = DiffPair_float_0( iz_3 / _S601, (dpjz_0.differential_0 * _S601 - iz_3 * (0.0f - dpjz_0.differential_0 * -0.56000000238418579f)) / (_S601 * _S601) );
    var _S603 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S604 : DiffPair_float_0 = _d_max_1(_S602, _S603);
    var _S605 : DiffPair_float_0 = DiffPair_float_0( _S604.primal_0, _S604.differential_0 );
    return _S605;
}

fn jzazbz_to_xyz_0( jab_0 : vec3<f32>) -> vec3<f32>
{
    var _S606 : vec3<f32> = vec3<f32>(0.0f);
    var t_2 : vec3<f32> = pow0_1(max((((vec3<f32>(jz_to_iz_0(jab_0.x), jab_0.y, jab_0.z)) * (mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f)))), _S606), vec3<f32>(0.0074607725255191326f));
    var xyz_prime_2 : vec3<f32> = (((vec3<f32>(10000.0f) * pow0_1(max((vec3<f32>(0.8359375f) - t_2) / (vec3<f32>(18.6875f) * t_2 - vec3<f32>(18.8515625f)), _S606), vec3<f32>(6.2773947715759277f))) * (mat3x3<f32>(1.9242264032363892f, -1.004792332649231f, 0.037651404738426208f, 0.35031676292419434f, 0.72648119926452637f, -0.065384425222873688f, -0.090982809662818909f, -0.31272828578948975f, 1.5227665901184082f))));
    var _S607 : f32 = xyz_prime_2.z;
    var x_29 : f32 = (xyz_prime_2.x + 0.14999997615814209f * _S607) / 1.1499999761581421f;
    return vec3<f32>(x_29, (xyz_prime_2.y + -0.3399999737739563f * x_29) / 0.6600000262260437f, _S607);
}

struct Tuple_33
{
     value0_56 : vec3<f32>,
};

fn s_apply_jzazbz_to_xyz_0( _S608 : vec3<f32>) -> Tuple_33
{
    var _S609 : vec3<f32> = vec3<f32>(0.0f);
    var _S610 : Tuple_28 = s_apply_pow0_1(s_apply_max_1(s_apply_mul_0(mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f), vec3<f32>(s_apply_jz_to_iz_0(_S608.x).value0_53, _S608.y, _S608.z)).value0_17, _S609).value0_15, vec3<f32>(0.0074607725255191326f));
    var _S611 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.9242264032363892f, -1.004792332649231f, 0.037651404738426208f, 0.35031676292419434f, 0.72648119926452637f, -0.065384425222873688f, -0.090982809662818909f, -0.31272828578948975f, 1.5227665901184082f), vec3<f32>(10000.0f) * s_apply_pow0_1(s_apply_max_1((vec3<f32>(0.8359375f) - _S610.value0_42) / (vec3<f32>(18.6875f) * _S610.value0_42 - vec3<f32>(18.8515625f)), _S609).value0_15, vec3<f32>(6.2773947715759277f)).value0_42);
    var _S612 : f32 = _S611.value0_17.z;
    var x_30 : f32 = (_S611.value0_17.x + 0.14999997615814209f * _S612) / 1.1499999761581421f;
    var _S613 : Tuple_33;
    _S613.value0_56 = vec3<f32>(x_30, (_S611.value0_17.y + -0.3399999737739563f * x_30) / 0.6600000262260437f, _S612);
    return _S613;
}

struct s_paramCtx_s_bwdCallableCtx_jzazbz_to_xyz_0
{
     value0_57 : vec3<f32>,
};

struct s_bwdCallableCtx_jzazbz_to_xyz_0
{
     value0_58 : s_paramCtx_s_bwdCallableCtx_jzazbz_to_xyz_0,
};

fn s_bwdProp_jzazbz_to_xyz_0( _S614 : s_bwdCallableCtx_jzazbz_to_xyz_0,  _S615 : ptr<function, vec3<f32>>,  _S616 : vec3<f32>)
{
    var _S617 : f32 = _S614.value0_58.value0_57.x;
    var _S618 : Tuple_32 = s_apply_jz_to_iz_0(_S617);
    var _S619 : s_paramCtx_s_bwdCallableCtx_jz_to_iz_0;
    _S619.value0_54 = _S617;
    var _S620 : s_bwdCallableCtx_jz_to_iz_0 = s_bwdCallableCtx_jz_to_iz_0( _S619 );
    var _S621 : vec3<f32> = vec3<f32>(_S618.value0_53, _S614.value0_58.value0_57.y, _S614.value0_58.value0_57.z);
    var _S622 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f), _S621);
    var _S623 : s_bwdCallableCtx_mul_0;
    _S623._S103 = mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f);
    _S623._S104 = _S621;
    var _S624 : vec3<f32> = vec3<f32>(0.0f);
    var _S625 : Tuple_13 = s_apply_max_1(_S622.value0_17, _S624);
    var _S626 : s_bwdCallableCtx_max_1;
    _S626._S93 = _S622.value0_17;
    _S626._S94 = _S624;
    var _S627 : vec3<f32> = vec3<f32>(0.0074607725255191326f);
    var _S628 : Tuple_28 = s_apply_pow0_1(_S625.value0_15, _S627);
    var _S629 : s_paramCtx_s_bwdCallableCtx_pow0_0;
    _S629.value0_43 = _S625.value0_15;
    _S629.value1_2 = _S627;
    var _S630 : s_bwdCallableCtx_pow0_1 = s_bwdCallableCtx_pow0_1( _S629 );
    var _S631 : vec3<f32> = vec3<f32>(0.8359375f) - _S628.value0_42;
    var _S632 : vec3<f32> = vec3<f32>(18.6875f);
    var _S633 : vec3<f32> = _S632 * _S628.value0_42 - vec3<f32>(18.8515625f);
    var _S634 : vec3<f32> = _S631 / _S633;
    var _S635 : vec3<f32> = _S633 * _S633;
    var _S636 : Tuple_13 = s_apply_max_1(_S634, _S624);
    var _S637 : s_bwdCallableCtx_max_1;
    _S637._S93 = _S634;
    _S637._S94 = _S624;
    var _S638 : vec3<f32> = vec3<f32>(6.2773947715759277f);
    var _S639 : Tuple_28 = s_apply_pow0_1(_S636.value0_15, _S638);
    var _S640 : s_paramCtx_s_bwdCallableCtx_pow0_0;
    _S640.value0_43 = _S636.value0_15;
    _S640.value1_2 = _S638;
    var _S641 : s_bwdCallableCtx_pow0_1 = s_bwdCallableCtx_pow0_1( _S640 );
    var _S642 : vec3<f32> = vec3<f32>(10000.0f);
    var lms_2 : vec3<f32> = _S642 * _S639.value0_42;
    var _S643 : s_bwdCallableCtx_mul_0;
    _S643._S103 = mat3x3<f32>(1.9242264032363892f, -1.004792332649231f, 0.037651404738426208f, 0.35031676292419434f, 0.72648119926452637f, -0.065384425222873688f, -0.090982809662818909f, -0.31272828578948975f, 1.5227665901184082f);
    _S643._S104 = lms_2;
    var _S644 : f32 = 1.5151515007019043f * _S616[i32(1)];
    var _S645 : f32 = 0.86956524848937988f * (_S616[i32(0)] + -0.3399999737739563f * _S644);
    var _S646 : vec3<f32> = vec3<f32>(_S645, _S644, _S616[i32(2)] + 0.14999997615814209f * _S645);
    var _S647 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S648 : mat3x3<f32> = _S647;
    var _S649 : vec3<f32> = vec3<f32>(0.0f);
    var _S650 : vec3<f32> = _S649;
    s_bwdProp_mul_0(_S643, &(_S648), &(_S650), _S646);
    var _S651 : vec3<f32> = _S642 * _S650;
    var _S652 : vec3<f32> = _S649;
    var _S653 : vec3<f32> = _S649;
    s_bwdProp_pow0_1(_S641, &(_S652), &(_S653), _S651);
    var _S654 : vec3<f32> = _S649;
    var _S655 : vec3<f32> = _S649;
    s_bwdProp_max_1(_S637, &(_S654), &(_S655), _S652);
    var _S656 : vec3<f32> = _S654 / _S635;
    var _S657 : vec3<f32> = _S632 * (_S631 * (vec3<f32>(0) - _S656)) + (vec3<f32>(0) - _S633 * _S656);
    var _S658 : vec3<f32> = _S649;
    var _S659 : vec3<f32> = _S649;
    s_bwdProp_pow0_1(_S630, &(_S658), &(_S659), _S657);
    var _S660 : vec3<f32> = _S649;
    var _S661 : vec3<f32> = _S649;
    s_bwdProp_max_1(_S626, &(_S660), &(_S661), _S658);
    var _S662 : mat3x3<f32> = _S647;
    var _S663 : vec3<f32> = _S649;
    s_bwdProp_mul_0(_S623, &(_S662), &(_S663), _S660);
    var _S664 : f32 = 0.0f;
    s_bwdProp_jz_to_iz_0(_S620, &(_S664), _S663[i32(0)]);
    (*_S615) = vec3<f32>(_S664, _S663[i32(1)], _S663[i32(2)]);
    return;
}

fn s_fwd_jzazbz_to_xyz_0( dpjab_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S665 : DiffPair_float_0 = DiffPair_float_0( dpjab_0.primal_0.x, dpjab_0.differential_0.x );
    var _S666 : DiffPair_float_0 = s_fwd_jz_to_iz_0(_S665);
    var _S667 : vec3<f32> = vec3<f32>(_S666.primal_0, dpjab_0.primal_0.y, dpjab_0.primal_0.z);
    var _S668 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S669 : vec3<f32> = vec3<f32>(0.0f);
    var _S670 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( (((_S667) * (mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f)))), (((_S667) * (_S668))) + (((vec3<f32>(_S666.differential_0, dpjab_0.differential_0.y, dpjab_0.differential_0.z)) * (mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f)))) );
    var _S671 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0f), _S669 );
    var _S672 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_max_vector_3(_S670, _S671);
    var _S673 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S672.primal_0, _S672.differential_0 );
    var _S674 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0074607725255191326f), _S669 );
    var _S675 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_pow0_0(_S673, _S674);
    var _S676 : vec3<f32> = vec3<f32>(0.8359375f) - _S675.primal_0;
    var _S677 : vec3<f32> = vec3<f32>(18.6875f);
    var _S678 : vec3<f32> = _S677 * _S675.primal_0 - vec3<f32>(18.8515625f);
    var _S679 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S676 / _S678, ((_S669 - _S675.differential_0) * _S678 - _S676 * (_S675.differential_0 * _S677)) / (_S678 * _S678) );
    var _S680 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_max_vector_3(_S679, _S671);
    var _S681 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S680.primal_0, _S680.differential_0 );
    var _S682 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(6.2773947715759277f), _S669 );
    var _S683 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_pow0_0(_S681, _S682);
    var _S684 : vec3<f32> = vec3<f32>(10000.0f);
    var lms_3 : vec3<f32> = _S684 * _S683.primal_0;
    var _S685 : vec3<f32> = (((lms_3) * (mat3x3<f32>(1.9242264032363892f, -1.004792332649231f, 0.037651404738426208f, 0.35031676292419434f, 0.72648119926452637f, -0.065384425222873688f, -0.090982809662818909f, -0.31272828578948975f, 1.5227665901184082f))));
    var _S686 : vec3<f32> = (((lms_3) * (_S668))) + (((_S683.differential_0 * _S684) * (mat3x3<f32>(1.9242264032363892f, -1.004792332649231f, 0.037651404738426208f, 0.35031676292419434f, 0.72648119926452637f, -0.065384425222873688f, -0.090982809662818909f, -0.31272828578948975f, 1.5227665901184082f))));
    var _S687 : f32 = _S685.z;
    var _S688 : f32 = _S686.z;
    var x_31 : f32 = (_S685.x + 0.14999997615814209f * _S687) / 1.1499999761581421f;
    var s_diff_x_0 : f32 = (_S686.x + _S688 * 0.14999997615814209f) * 0.86956524848937988f;
    var _S689 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(x_31, (_S685.y + -0.3399999737739563f * x_31) / 0.6600000262260437f, _S687), vec3<f32>(s_diff_x_0, (_S686.y + s_diff_x_0 * -0.3399999737739563f) * 1.5151515007019043f, _S688) );
    return _S689;
}

struct s_paramCtx_s_bwdCallableCtx_jzazbz_saturation_0
{
     value0_59 : vec3<f32>,
     value1_7 : vec3<f32>,
     value2_1 : ColorBalanceParams_0,
     value3_0 : Grading_0,
};

struct s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0
{
     value0_60 : f32,
     value1_8 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0,
};

struct s_bwdCallableCtx_jzazbz_saturation_0
{
     value0_61 : s_paramCtx_s_bwdCallableCtx_jzazbz_saturation_0,
     value1_9 : s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0,
};

fn s_bwdProp_jzazbz_saturation_0( _S690 : s_bwdCallableCtx_jzazbz_saturation_0,  _S691 : ptr<function, vec3<f32>>,  _S692 : ptr<function, vec3<f32>>,  _S693 : ptr<function, Grading_0>,  _S694 : vec3<f32>)
{
    var _S695 : s_paramCtx_s_bwdCallableCtx_soft_clip_0 = s_paramCtx_s_bwdCallableCtx_soft_clip_0( 0.0f, 0.0f, 0.0f );
    var _S696 : Tuple_29 = s_apply_xyz_to_jzazbz_0(_S690.value0_61.value0_59);
    var _S697 : s_paramCtx_s_bwdCallableCtx_xyz_to_jzazbz_0;
    _S697.value0_46 = _S690.value0_61.value0_59;
    var _S698 : s_bwdCallableCtx_xyz_to_jzazbz_0 = s_bwdCallableCtx_xyz_to_jzazbz_0( _S697 );
    var _S699 : f32 = _S696.value0_45.x;
    var _S700 : vec2<f32> = _S696.value0_45.yz;
    var _S701 : Tuple_8 = s_apply_length_0(_S700);
    var _S702 : s_bwdCallableCtx_length_0;
    _S702._S52 = _S700;
    var _S703 : s_bwdCallableCtx_length_0 = _S702;
    var _S704 : f32 = _S696.value0_45.z;
    var _S705 : f32 = _S696.value0_45.y;
    var _S706 : Tuple_7 = s_apply_atan2_0(_S704, _S705);
    var _S707 : s_bwdCallableCtx_atan2_0;
    _S707._S44 = _S704;
    _S707._S45 = _S705;
    var _S708 : s_bwdCallableCtx_atan2_0 = _S707;
    var _S709 : Tuple_7 = s_apply_atan2_0(_S701.value0_8, _S699);
    var _S710 : s_bwdCallableCtx_atan2_0;
    _S710._S44 = _S701.value0_8;
    _S710._S45 = _S699;
    var _S711 : s_bwdCallableCtx_atan2_0 = _S710;
    var _S712 : Tuple_6 = s_apply_sin_0(_S709.value0_7);
    var _S713 : s_bwdCallableCtx_sin_0;
    _S713._S40 = _S709.value0_7;
    var _S714 : s_bwdCallableCtx_sin_0 = _S713;
    var _S715 : Tuple_5 = s_apply_cos_0(_S709.value0_7);
    var _S716 : s_bwdCallableCtx_cos_0;
    _S716._S36 = _S709.value0_7;
    var _S717 : s_bwdCallableCtx_cos_0 = _S716;
    var _S718 : f32 = 1.0f + _S690.value0_61.value3_0.brilliance_global_1;
    var _S719 : vec3<f32> = _S690.value0_61.value2_1.brilliance_0.xyz;
    var _S720 : Tuple_17 = s_apply_dot_1(_S690.value0_61.value1_7, _S719);
    var _S721 : s_bwdCallableCtx_dot_1;
    _S721._S116 = _S690.value0_61.value1_7;
    _S721._S117 = _S719;
    var _S722 : s_bwdCallableCtx_dot_1 = _S721;
    var brilliance_1 : f32 = _S718 + _S720.value0_19;
    var _S723 : vec3<f32> = _S690.value0_61.value2_1.saturation_0.xyz;
    var _S724 : Tuple_17 = s_apply_dot_1(_S690.value0_61.value1_7, _S723);
    var _S725 : s_bwdCallableCtx_dot_1;
    _S725._S116 = _S690.value0_61.value1_7;
    _S725._S117 = _S723;
    var _S726 : s_bwdCallableCtx_dot_1 = _S725;
    var saturation_1 : f32 = _S690.value0_61.value3_0.saturation_global_1 + _S724.value0_19;
    var s_0 : f32 = _S699 * _S715.value0_5 + _S701.value0_8 * _S712.value0_6;
    var _S727 : f32 = _S709.value0_7 * saturation_1;
    var _S728 : f32 = - _S709.value0_7;
    var _S729 : Tuple_16 = s_apply_max_2(_S727, _S728);
    var _S730 : s_bwdCallableCtx_max_2;
    _S730._S111 = _S727;
    _S730._S112 = _S728;
    var _S731 : s_bwdCallableCtx_max_2 = _S730;
    var _S732 : f32 = 1.5707963705062866f - _S709.value0_7;
    var _S733 : Tuple_11 = s_apply_min_0(_S729.value0_18, _S732);
    var _S734 : s_bwdCallableCtx_min_0;
    _S734._S81 = _S729.value0_18;
    _S734._S82 = _S732;
    var _S735 : s_bwdCallableCtx_min_0 = _S734;
    var o_0 : f32 = s_0 * _S733.value0_13;
    var _S736 : f32 = s_0 * brilliance_1;
    var _S737 : Tuple_16 = s_apply_max_2(_S736, 0.0f);
    var _S738 : s_bwdCallableCtx_max_2;
    _S738._S111 = _S736;
    _S738._S112 = 0.0f;
    var _S739 : s_bwdCallableCtx_max_2 = _S738;
    var _S740 : vec2<f32> = vec2<f32>(_S737.value0_18 * _S715.value0_5 - o_0 * _S712.value0_6, _S737.value0_18 * _S712.value0_6 + o_0 * _S715.value0_5);
    var _S741 : vec2<f32> = vec2<f32>(0.0f);
    var _S742 : Tuple_4 = s_apply_max_0(_S740, _S741);
    var _S743 : s_bwdCallableCtx_max_0;
    _S743._S28 = _S740;
    _S743._S29 = _S741;
    var _S744 : s_bwdCallableCtx_max_0 = _S743;
    var _S745 : s_bwdCallableCtx_lookup_gamut_0 = s_bwdCallableCtx_lookup_gamut_0( _S690.value1_9.value1_8 );
    var _S746 : f32 = _S742.value0_4.x;
    var _S747 : bool = (_S746 > 0.0f);
    var sat_0 : f32;
    var _S748 : f32;
    var _S749 : f32;
    var _S750 : s_bwdCallableCtx_soft_clip_0;
    if(_S747)
    {
        var _S751 : f32 = _S742.value0_4.y;
        var _S752 : f32 = _S751 / _S746;
        var _S753 : f32 = _S746 * _S746;
        var _S754 : f32 = 0.80000001192092896f * _S690.value1_9.value0_60;
        var _S755 : Tuple_31 = s_apply_soft_clip_0(_S752, _S754, _S690.value1_9.value0_60);
        var _S756 : s_paramCtx_s_bwdCallableCtx_soft_clip_0;
        _S756.value0_51 = _S752;
        _S756.value1_6 = _S754;
        _S756.value2_0 = _S690.value1_9.value0_60;
        sat_0 = _S755.value0_50;
        _S750.value0_52 = _S756;
        _S748 = _S753;
        _S749 = _S751;
    }
    else
    {
        sat_0 = _S690.value1_9.value0_60;
        _S750.value0_52 = _S695;
        _S748 = 0.0f;
        _S749 = 0.0f;
    }
    var _S757 : bool = (sat_0 > 0.0f);
    var max_j_at_sat_0 : f32;
    var _S758 : f32;
    var _S759 : f32;
    if(_S757)
    {
        var _S760 : f32 = _S742.value0_4.y;
        var _S761 : f32 = sat_0 * sat_0;
        max_j_at_sat_0 = _S760 / sat_0;
        _S758 = _S761;
        _S759 = _S760;
    }
    else
    {
        max_j_at_sat_0 = _S746;
        _S758 = 0.0f;
        _S759 = 0.0f;
    }
    var _S762 : f32 = (_S746 + max_j_at_sat_0) / 2.0f;
    var _S763 : f32 = (_S742.value0_4.y + _S746 * sat_0) / 2.0f;
    var _S764 : Tuple_5 = s_apply_cos_0(_S706.value0_7);
    var _S765 : s_bwdCallableCtx_cos_0;
    _S765._S36 = _S706.value0_7;
    var _S766 : s_bwdCallableCtx_cos_0 = _S765;
    var _S767 : Tuple_6 = s_apply_sin_0(_S706.value0_7);
    var _S768 : s_bwdCallableCtx_sin_0;
    _S768._S40 = _S706.value0_7;
    var _S769 : s_bwdCallableCtx_sin_0 = _S768;
    var _S770 : Tuple_32 = s_apply_jz_to_iz_0(_S762);
    var _S771 : s_paramCtx_s_bwdCallableCtx_jz_to_iz_0;
    _S771.value0_54 = _S762;
    var _S772 : s_bwdCallableCtx_jz_to_iz_0 = s_bwdCallableCtx_jz_to_iz_0( _S771 );
    var _S773 : vec3<f32> = vec3<f32>(_S770.value0_53, _S763 * _S764.value0_5, _S763 * _S767.value0_6);
    var _S774 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f), _S773);
    var _S775 : s_bwdCallableCtx_mul_0;
    _S775._S103 = mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f);
    _S775._S104 = _S773;
    var _S776 : s_bwdCallableCtx_mul_0 = _S775;
    var _S777 : bool = ((_S774.value0_17.x) < 0.0f);
    var max_c_8 : f32;
    var _S778 : f32;
    var _S779 : f32;
    var _S780 : s_bwdCallableCtx_min_0;
    if(_S777)
    {
        var _S781 : f32 = - _S770.value0_53;
        var _S782 : f32 = 0.13860504329204559f * _S764.value0_5 + 0.05804731696844101f * _S767.value0_6;
        var _S783 : f32 = _S781 / _S782;
        var _S784 : f32 = _S782 * _S782;
        var _S785 : Tuple_11 = s_apply_min_0(_S783, _S763);
        var _S786 : s_bwdCallableCtx_min_0;
        _S786._S81 = _S783;
        _S786._S82 = _S763;
        max_c_8 = _S785.value0_13;
        _S780 = _S786;
        max_j_at_sat_0 = _S784;
        _S778 = _S781;
        _S779 = _S782;
    }
    else
    {
        max_c_8 = _S763;
        _S780._S81 = 0.0f;
        _S780._S82 = 0.0f;
        max_j_at_sat_0 = 0.0f;
        _S778 = 0.0f;
        _S779 = 0.0f;
    }
    var _S787 : bool = ((_S774.value0_17.y) < 0.0f);
    var _S788 : f32;
    var _S789 : f32;
    var _S790 : f32;
    var _S791 : s_bwdCallableCtx_min_0;
    if(_S787)
    {
        var _S792 : f32 = - _S770.value0_53;
        var _S793 : f32 = -0.13860504329204559f * _S764.value0_5 - 0.05804731696844101f * _S767.value0_6;
        var _S794 : f32 = _S792 / _S793;
        var _S795 : f32 = _S793 * _S793;
        var _S796 : Tuple_11 = s_apply_min_0(_S794, max_c_8);
        var _S797 : s_bwdCallableCtx_min_0;
        _S797._S81 = _S794;
        _S797._S82 = max_c_8;
        max_c_8 = _S796.value0_13;
        _S791 = _S797;
        _S788 = _S795;
        _S789 = _S792;
        _S790 = _S793;
    }
    else
    {
        _S791._S81 = 0.0f;
        _S791._S82 = 0.0f;
        _S788 = 0.0f;
        _S789 = 0.0f;
        _S790 = 0.0f;
    }
    var _S798 : bool = ((_S774.value0_17.z) < 0.0f);
    var _S799 : f32;
    var _S800 : f32;
    var _S801 : f32;
    var _S802 : s_bwdCallableCtx_min_0;
    if(_S798)
    {
        var _S803 : f32 = - _S770.value0_53;
        var _S804 : f32 = -0.096019245684146881f * _S764.value0_5 - 0.81189191341400146f * _S767.value0_6;
        var _S805 : f32 = _S803 / _S804;
        var _S806 : f32 = _S804 * _S804;
        var _S807 : Tuple_11 = s_apply_min_0(_S805, max_c_8);
        var _S808 : s_bwdCallableCtx_min_0;
        _S808._S81 = _S805;
        _S808._S82 = max_c_8;
        max_c_8 = _S807.value0_13;
        _S802 = _S808;
        _S799 = _S806;
        _S800 = _S803;
        _S801 = _S804;
    }
    else
    {
        _S802._S81 = 0.0f;
        _S802._S82 = 0.0f;
        _S799 = 0.0f;
        _S800 = 0.0f;
        _S801 = 0.0f;
    }
    var _S809 : s_paramCtx_s_bwdCallableCtx_jzazbz_to_xyz_0;
    _S809.value0_57 = vec3<f32>(_S762, max_c_8 * _S764.value0_5, max_c_8 * _S767.value0_6);
    var _S810 : s_bwdCallableCtx_jzazbz_to_xyz_0 = s_bwdCallableCtx_jzazbz_to_xyz_0( _S809 );
    var _S811 : Grading_0 = Grading_x24_syn_dzero_0();
    var _S812 : vec3<f32> = vec3<f32>(0.0f);
    var _S813 : vec3<f32> = _S812;
    s_bwdProp_jzazbz_to_xyz_0(_S810, &(_S813), _S694);
    var _S814 : vec3<f32> = _S813;
    var _S815 : f32 = max_c_8 * _S813[i32(2)];
    var _S816 : f32 = max_c_8 * _S813[i32(1)];
    var _S817 : f32 = _S767.value0_6 * _S813[i32(2)] + _S764.value0_5 * _S813[i32(1)];
    if(_S798)
    {
        var _S818 : f32 = 0.0f;
        var _S819 : f32 = 0.0f;
        s_bwdProp_min_0(_S802, &(_S818), &(_S819), _S817);
        var _S820 : f32 = _S818 / _S799;
        var _S821 : f32 = _S800 * - _S820;
        var _S822 : f32 = - (_S801 * _S820);
        var _S823 : f32 = -0.096019245684146881f * _S821 + _S816;
        var _S824 : f32 = 0.81189191341400146f * - _S821 + _S815;
        max_c_8 = _S819;
        _S799 = _S823;
        _S800 = _S824;
        _S801 = _S822;
    }
    else
    {
        max_c_8 = _S817;
        _S799 = _S816;
        _S800 = _S815;
        _S801 = 0.0f;
    }
    if(_S787)
    {
        var _S825 : f32 = 0.0f;
        var _S826 : f32 = 0.0f;
        s_bwdProp_min_0(_S791, &(_S825), &(_S826), max_c_8);
        var _S827 : f32 = _S825 / _S788;
        var _S828 : f32 = _S789 * - _S827;
        var _S829 : f32 = -0.13860504329204559f * _S828 + _S799;
        var _S830 : f32 = 0.05804731696844101f * - _S828 + _S800;
        var _S831 : f32 = - (_S790 * _S827) + _S801;
        max_c_8 = _S826;
        _S788 = _S829;
        _S789 = _S830;
        _S790 = _S831;
    }
    else
    {
        _S788 = _S799;
        _S789 = _S800;
        _S790 = _S801;
    }
    if(_S777)
    {
        var _S832 : f32 = 0.0f;
        var _S833 : f32 = 0.0f;
        s_bwdProp_min_0(_S780, &(_S832), &(_S833), max_c_8);
        var _S834 : f32 = _S832 / max_j_at_sat_0;
        var _S835 : f32 = _S778 * - _S834;
        var _S836 : f32 = 0.13860504329204559f * _S835 + _S788;
        var _S837 : f32 = 0.05804731696844101f * _S835 + _S789;
        max_j_at_sat_0 = - (_S779 * _S834) + _S790;
        max_c_8 = _S837;
        _S778 = _S836;
        _S779 = _S833;
    }
    else
    {
        var _S838 : f32 = max_c_8;
        max_j_at_sat_0 = _S790;
        max_c_8 = _S789;
        _S778 = _S788;
        _S779 = _S838;
    }
    var _S839 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S840 : vec3<f32> = _S812;
    s_bwdProp_mul_0(_S776, &(_S839), &(_S840), _S812);
    var _S841 : f32 = _S763 * _S840[i32(2)];
    var _S842 : f32 = _S767.value0_6 * _S840[i32(2)];
    var _S843 : f32 = _S763 * _S840[i32(1)];
    var _S844 : f32 = _S764.value0_5 * _S840[i32(1)];
    var _S845 : f32 = _S840[i32(0)] + max_j_at_sat_0;
    var _S846 : f32 = 0.0f;
    s_bwdProp_jz_to_iz_0(_S772, &(_S846), _S845);
    var _S847 : f32 = _S841 + max_c_8;
    var _S848 : f32 = 0.0f;
    s_bwdProp_sin_0(_S769, &(_S848), _S847);
    var _S849 : f32 = _S843 + _S778;
    var _S850 : f32 = 0.0f;
    s_bwdProp_cos_0(_S766, &(_S850), _S849);
    var _S851 : f32 = 0.5f * (_S842 + _S844 + _S779);
    var _S852 : f32 = _S746 * _S851;
    var _S853 : f32 = 0.5f * (_S846 + _S814[i32(0)]);
    var _S854 : f32 = _S848 + _S850;
    var _S855 : vec2<f32> = vec2<f32>(0.0f, _S851);
    var _S856 : f32 = sat_0 * _S851 + _S853;
    var _S857 : vec2<f32>;
    if(_S757)
    {
        var _S858 : f32 = _S853 / _S758;
        var _S859 : vec2<f32> = _S855 + vec2<f32>(0.0f, sat_0 * _S858);
        sat_0 = _S759 * - _S858 + _S852;
        max_j_at_sat_0 = _S856;
        _S857 = _S859;
    }
    else
    {
        var _S860 : f32 = _S853 + _S856;
        sat_0 = _S852;
        max_j_at_sat_0 = _S860;
        _S857 = _S855;
    }
    if(_S747)
    {
        var _S861 : f32 = 0.0f;
        var _S862 : f32 = 0.0f;
        var _S863 : f32 = 0.0f;
        s_bwdProp_soft_clip_0(_S750, &(_S861), &(_S862), &(_S863), sat_0);
        var _S864 : f32 = _S861 / _S748;
        var _S865 : f32 = _S863 + 0.80000001192092896f * _S862;
        var _S866 : vec2<f32> = _S857 + vec2<f32>(0.0f, _S746 * _S864);
        sat_0 = _S749 * - _S864 + max_j_at_sat_0;
        _S748 = _S865;
        _S857 = _S866;
    }
    else
    {
        var _S867 : f32 = sat_0;
        sat_0 = max_j_at_sat_0;
        _S748 = _S867;
    }
    var _S868 : f32 = 0.0f;
    s_bwdProp_lookup_gamut_0(_S745, &(_S868), _S748);
    var _S869 : vec2<f32> = _S857 + vec2<f32>(sat_0, 0.0f);
    var _S870 : vec2<f32> = vec2<f32>(0.0f);
    var _S871 : vec2<f32> = _S870;
    var _S872 : vec2<f32> = _S870;
    s_bwdProp_max_0(_S744, &(_S871), &(_S872), _S869);
    var _S873 : f32 = o_0 * _S871[i32(1)];
    var _S874 : f32 = _S715.value0_5 * _S871[i32(1)];
    var _S875 : f32 = _S737.value0_18 * _S871[i32(1)];
    var _S876 : f32 = - _S871[i32(0)];
    var _S877 : f32 = o_0 * _S876;
    var _S878 : f32 = _S712.value0_6 * _S876;
    var _S879 : f32 = _S737.value0_18 * _S871[i32(0)];
    var _S880 : f32 = _S712.value0_6 * _S871[i32(1)] + _S715.value0_5 * _S871[i32(0)];
    var _S881 : f32 = 0.0f;
    var _S882 : f32 = 0.0f;
    s_bwdProp_max_2(_S739, &(_S881), &(_S882), _S880);
    var s_diff_brilliance_T_0 : f32 = s_0 * _S881;
    var _S883 : f32 = brilliance_1 * _S881;
    var _S884 : f32 = _S874 + _S878;
    var _S885 : f32 = s_0 * _S884;
    var _S886 : f32 = _S733.value0_13 * _S884;
    var _S887 : f32 = 0.0f;
    var _S888 : f32 = 0.0f;
    s_bwdProp_min_0(_S735, &(_S887), &(_S888), _S885);
    var _S889 : f32 = - _S888;
    var _S890 : f32 = 0.0f;
    var _S891 : f32 = 0.0f;
    s_bwdProp_max_2(_S731, &(_S890), &(_S891), _S887);
    var _S892 : f32 = - _S891;
    var s_diff_saturation_T_0 : f32 = _S709.value0_7 * _S890;
    var _S893 : f32 = saturation_1 * _S890;
    var _S894 : f32 = _S883 + _S886;
    var _S895 : f32 = _S701.value0_8 * _S894;
    var _S896 : f32 = _S712.value0_6 * _S894;
    var _S897 : f32 = _S699 * _S894;
    var _S898 : f32 = _S715.value0_5 * _S894;
    var _S899 : vec3<f32> = _S812;
    var _S900 : vec3<f32> = _S812;
    s_bwdProp_dot_1(_S726, &(_S899), &(_S900), s_diff_saturation_T_0);
    var _S901 : vec3<f32> = _S812;
    var _S902 : vec3<f32> = _S812;
    s_bwdProp_dot_1(_S722, &(_S901), &(_S902), s_diff_brilliance_T_0);
    var _S903 : f32 = _S873 + _S879 + _S897;
    var _S904 : f32 = 0.0f;
    s_bwdProp_cos_0(_S717, &(_S904), _S903);
    var _S905 : f32 = _S875 + _S877 + _S895;
    var _S906 : f32 = 0.0f;
    s_bwdProp_sin_0(_S714, &(_S906), _S905);
    var _S907 : f32 = _S889 + _S892 + _S893 + _S904 + _S906;
    var _S908 : f32 = 0.0f;
    var _S909 : f32 = 0.0f;
    s_bwdProp_atan2_0(_S711, &(_S908), &(_S909), _S907);
    var _S910 : f32 = _S868 + _S854;
    var _S911 : f32 = 0.0f;
    var _S912 : f32 = 0.0f;
    s_bwdProp_atan2_0(_S708, &(_S911), &(_S912), _S910);
    var _S913 : f32 = _S896 + _S908;
    var _S914 : vec2<f32> = _S870;
    s_bwdProp_length_0(_S703, &(_S914), _S913);
    var _S915 : vec3<f32> = vec3<f32>(_S898 + _S909, _S912 + _S914[i32(0)], _S911 + _S914[i32(1)]);
    var _S916 : vec3<f32> = _S812;
    s_bwdProp_xyz_to_jzazbz_0(_S698, &(_S916), _S915);
    var _S917 : Grading_0 = _S811;
    _S917.saturation_global_1 = s_diff_saturation_T_0;
    _S917.brilliance_global_1 = s_diff_brilliance_T_0;
    var _S918 : Grading_0 = Grading_x24_syn_dadd_0(_S811, _S917);
    var _S919 : vec3<f32> = _S899 + _S901;
    (*_S691) = _S916;
    (*_S692) = _S919;
    (*_S693) = _S918;
    return;
}

fn d65_xyz_to_xyy_0( xyz_1 : vec3<f32>) -> vec3<f32>
{
    var _S920 : vec3<f32> = max(xyz_1, vec3<f32>(0.0f));
    var _S921 : f32 = _S920.y;
    var sum_6 : f32 = _S920.x + _S921 + _S920.z;
    var xy_0 : vec2<f32>;
    if((sum_6 > 0.0f))
    {
        xy_0 = _S920.xy / vec2<f32>(sum_6);
    }
    else
    {
        xy_0 = vec2<f32>(0.3127099871635437f, 0.32901999354362488f);
    }
    return vec3<f32>(xy_0.x, xy_0.y, _S921);
}

struct Tuple_34
{
     value0_62 : vec3<f32>,
};

fn s_apply_d65_xyz_to_xyy_0( _S922 : vec3<f32>) -> Tuple_34
{
    var _S923 : Tuple_13 = s_apply_max_1(_S922, vec3<f32>(0.0f));
    var _S924 : f32 = _S923.value0_15.y;
    var sum_7 : f32 = _S923.value0_15.x + _S924 + _S923.value0_15.z;
    var xy_1 : vec2<f32>;
    if((sum_7 > 0.0f))
    {
        xy_1 = _S923.value0_15.xy / vec2<f32>(sum_7);
    }
    else
    {
        xy_1 = vec2<f32>(0.3127099871635437f, 0.32901999354362488f);
    }
    var _S925 : Tuple_34;
    _S925.value0_62 = vec3<f32>(xy_1.x, xy_1.y, _S924);
    return _S925;
}

struct s_paramCtx_s_bwdCallableCtx_d65_xyz_to_xyy_0
{
     value0_63 : vec3<f32>,
};

struct s_bwdCallableCtx_d65_xyz_to_xyy_0
{
     value0_64 : s_paramCtx_s_bwdCallableCtx_d65_xyz_to_xyy_0,
};

fn s_bwdProp_d65_xyz_to_xyy_0( _S926 : s_bwdCallableCtx_d65_xyz_to_xyy_0,  _S927 : ptr<function, vec3<f32>>,  _S928 : vec3<f32>)
{
    var _S929 : vec2<f32> = vec2<f32>(0.0f);
    var _S930 : vec3<f32> = vec3<f32>(0.0f);
    var _S931 : Tuple_13 = s_apply_max_1(_S926.value0_64.value0_63, _S930);
    var _S932 : s_bwdCallableCtx_max_1;
    _S932._S93 = _S926.value0_64.value0_63;
    _S932._S94 = _S930;
    var _S933 : s_bwdCallableCtx_max_1 = _S932;
    var sum_8 : f32 = _S931.value0_15.x + _S931.value0_15.y + _S931.value0_15.z;
    var _S934 : bool = (sum_8 > 0.0f);
    var _S935 : f32;
    var _S936 : vec2<f32>;
    if(_S934)
    {
        var _S937 : vec2<f32> = _S931.value0_15.xy;
        _S935 = sum_8 * sum_8;
        _S936 = _S937;
    }
    else
    {
        _S935 = 0.0f;
        _S936 = _S929;
    }
    var _S938 : vec3<f32> = vec3<f32>(0.0f);
    var _S939 : vec2<f32> = vec2<f32>(_S928[i32(0)], _S928[i32(1)]);
    var _S940 : vec3<f32>;
    if(_S934)
    {
        var _S941 : vec2<f32> = _S939 / vec2<f32>(_S935);
        var _S942 : vec2<f32> = _S936 * (vec2<f32>(0) - _S941);
        var _S943 : vec2<f32> = vec2<f32>(sum_8) * _S941;
        var _S944 : vec3<f32> = vec3<f32>(_S943[i32(0)], _S943[i32(1)], 0.0f);
        _S935 = _S942[i32(0)] + _S942[i32(1)];
        _S940 = _S944;
    }
    else
    {
        _S935 = 0.0f;
        _S940 = _S938;
    }
    var _S945 : vec3<f32> = _S940 + vec3<f32>(_S935, _S935 + _S928[i32(2)], _S935);
    var _S946 : vec3<f32> = _S938;
    var _S947 : vec3<f32> = _S938;
    s_bwdProp_max_1(_S933, &(_S946), &(_S947), _S945);
    (*_S927) = _S946;
    return;
}

fn s_fwd_d65_xyz_to_xyy_0( dpxyz_1 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S948 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( dpxyz_1.primal_0, dpxyz_1.differential_0 );
    var _S949 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0f), vec3<f32>(0.0f) );
    var _S950 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_max_vector_3(_S948, _S949);
    var _S951 : f32 = _S950.primal_0.y;
    var _S952 : f32 = _S950.differential_0.y;
    var sum_9 : f32 = _S950.primal_0.x + _S951 + _S950.primal_0.z;
    var s_diff_sum_0 : f32 = _S950.differential_0.x + _S952 + _S950.differential_0.z;
    var xy_2 : vec2<f32>;
    var s_diff_xy_0 : vec2<f32>;
    if((sum_9 > 0.0f))
    {
        var _S953 : vec2<f32> = _S950.primal_0.xy;
        var _S954 : vec2<f32> = vec2<f32>(sum_9);
        var _S955 : vec2<f32> = (_S950.differential_0.xy * _S954 - _S953 * vec2<f32>(s_diff_sum_0)) / vec2<f32>((sum_9 * sum_9));
        xy_2 = _S953 / _S954;
        s_diff_xy_0 = _S955;
    }
    else
    {
        var _S956 : vec2<f32> = vec2<f32>(0.0f);
        xy_2 = vec2<f32>(0.3127099871635437f, 0.32901999354362488f);
        s_diff_xy_0 = _S956;
    }
    var _S957 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(xy_2.x, xy_2.y, _S951), vec3<f32>(s_diff_xy_0.x, s_diff_xy_0.y, _S952) );
    return _S957;
}

fn away_from_flt_min_0( d_0 : f32) -> f32
{
    var _S958 : f32;
    if((d_0 >= 0.0f))
    {
        _S958 = max(1.17549435082228751e-38f, d_0);
    }
    else
    {
        _S958 = min(-1.17549435082228751e-38f, d_0);
    }
    return _S958;
}

struct Tuple_35
{
     value0_65 : f32,
};

fn s_apply_away_from_flt_min_0( _S959 : f32) -> Tuple_35
{
    var _S960 : f32;
    if((_S959 >= 0.0f))
    {
        _S960 = s_apply_max_2(1.17549435082228751e-38f, _S959).value0_18;
    }
    else
    {
        _S960 = s_apply_min_0(-1.17549435082228751e-38f, _S959).value0_13;
    }
    var _S961 : Tuple_35;
    _S961.value0_65 = _S960;
    return _S961;
}

struct s_paramCtx_s_bwdCallableCtx_away_from_flt_min_0
{
     value0_66 : f32,
};

struct s_bwdCallableCtx_away_from_flt_min_0
{
     value0_67 : s_paramCtx_s_bwdCallableCtx_away_from_flt_min_0,
};

fn s_bwdProp_away_from_flt_min_0( _S962 : s_bwdCallableCtx_away_from_flt_min_0,  _S963 : ptr<function, f32>,  _S964 : f32)
{
    var _S965 : bool = ((_S962.value0_67.value0_66) >= 0.0f);
    var _S966 : s_bwdCallableCtx_max_2;
    var _S967 : s_bwdCallableCtx_min_0;
    if(_S965)
    {
        var _S968 : s_bwdCallableCtx_max_2;
        _S968._S111 = 1.17549435082228751e-38f;
        _S968._S112 = _S962.value0_67.value0_66;
        _S966 = _S968;
        _S967._S81 = 0.0f;
        _S967._S82 = 0.0f;
    }
    else
    {
        var _S969 : s_bwdCallableCtx_min_0;
        _S969._S81 = -1.17549435082228751e-38f;
        _S969._S82 = _S962.value0_67.value0_66;
        _S966._S111 = 0.0f;
        _S966._S112 = 0.0f;
        _S967 = _S969;
    }
    var _S970 : f32;
    if(_S965)
    {
        var _S971 : f32 = 0.0f;
        var _S972 : f32 = 0.0f;
        s_bwdProp_max_2(_S966, &(_S971), &(_S972), _S964);
        _S970 = _S972;
    }
    else
    {
        var _S973 : f32 = 0.0f;
        var _S974 : f32 = 0.0f;
        s_bwdProp_min_0(_S967, &(_S973), &(_S974), _S964);
        _S970 = _S974;
    }
    (*_S963) = _S970;
    return;
}

fn s_fwd_away_from_flt_min_0( dpd_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S975 : f32;
    var _S976 : f32;
    if(((dpd_0.primal_0) >= 0.0f))
    {
        var _S977 : DiffPair_float_0 = DiffPair_float_0( 1.17549435082228751e-38f, 0.0f );
        var _S978 : DiffPair_float_0 = DiffPair_float_0( dpd_0.primal_0, dpd_0.differential_0 );
        var _S979 : DiffPair_float_0 = _d_max_1(_S977, _S978);
        _S975 = _S979.primal_0;
        _S976 = _S979.differential_0;
    }
    else
    {
        var _S980 : DiffPair_float_0 = DiffPair_float_0( -1.17549435082228751e-38f, 0.0f );
        var _S981 : DiffPair_float_0 = DiffPair_float_0( dpd_0.primal_0, dpd_0.differential_0 );
        var _S982 : DiffPair_float_0 = _d_min_1(_S980, _S981);
        _S975 = _S982.primal_0;
        _S976 = _S982.differential_0;
    }
    var _S983 : DiffPair_float_0 = DiffPair_float_0( _S975, _S976 );
    return _S983;
}

fn xy_to_ucs_uv_0( xy_3 : vec2<f32>) -> vec2<f32>
{
    var uvd_0 : vec3<f32> = vec3<f32>(-0.78394103050231934f, 0.74527353048324585f, 0.31870728731155396f) * vec3<f32>(xy_3.x) + vec3<f32>(0.27751299738883972f, -0.20537586510181427f, 2.1674368381500244f) * vec3<f32>(xy_3.y) + vec3<f32>(0.15383657813072205f, -0.16547837853431702f, 0.2913205623626709f);
    var uv_0 : vec2<f32> = uvd_0.xy / vec2<f32>(away_from_flt_min_0(uvd_0.z));
    var uv_star_0 : vec2<f32> = vec2<f32>(1.3965622186660767f, 1.4513953924179077f) * uv_0 / (abs(uv_0) + vec2<f32>(1.4921735525131226f, 1.5248863697052002f));
    var _S984 : f32 = uv_star_0.x;
    var _S985 : f32 = uv_star_0.y;
    return vec2<f32>(-1.1249839067459106f * _S984 - 0.98048371076583862f * _S985, 1.863233208656311f * _S984 + 1.9718531370162964f * _S985);
}

struct Tuple_36
{
     value0_68 : vec2<f32>,
};

fn s_apply_xy_to_ucs_uv_0( _S986 : vec2<f32>) -> Tuple_36
{
    var uvd_1 : vec3<f32> = vec3<f32>(-0.78394103050231934f, 0.74527353048324585f, 0.31870728731155396f) * vec3<f32>(_S986.x) + vec3<f32>(0.27751299738883972f, -0.20537586510181427f, 2.1674368381500244f) * vec3<f32>(_S986.y) + vec3<f32>(0.15383657813072205f, -0.16547837853431702f, 0.2913205623626709f);
    var uv_1 : vec2<f32> = uvd_1.xy / vec2<f32>(s_apply_away_from_flt_min_0(uvd_1.z).value0_65);
    var uv_star_1 : vec2<f32> = vec2<f32>(1.3965622186660767f, 1.4513953924179077f) * uv_1 / (s_apply_abs_0(uv_1).value0_0 + vec2<f32>(1.4921735525131226f, 1.5248863697052002f));
    var _S987 : f32 = uv_star_1.x;
    var _S988 : f32 = uv_star_1.y;
    var _S989 : Tuple_36;
    _S989.value0_68 = vec2<f32>(-1.1249839067459106f * _S987 - 0.98048371076583862f * _S988, 1.863233208656311f * _S987 + 1.9718531370162964f * _S988);
    return _S989;
}

struct s_paramCtx_s_bwdCallableCtx_xy_to_ucs_uv_0
{
     value0_69 : vec2<f32>,
};

struct s_bwdCallableCtx_xy_to_ucs_uv_0
{
     value0_70 : s_paramCtx_s_bwdCallableCtx_xy_to_ucs_uv_0,
};

fn s_bwdProp_xy_to_ucs_uv_0( _S990 : s_bwdCallableCtx_xy_to_ucs_uv_0,  _S991 : ptr<function, vec2<f32>>,  _S992 : vec2<f32>)
{
    const _S993 : vec3<f32> = vec3<f32>(-0.78394103050231934f, 0.74527353048324585f, 0.31870728731155396f);
    const _S994 : vec3<f32> = vec3<f32>(0.27751299738883972f, -0.20537586510181427f, 2.1674368381500244f);
    var uvd_2 : vec3<f32> = _S993 * vec3<f32>(_S990.value0_70.value0_69.x) + _S994 * vec3<f32>(_S990.value0_70.value0_69.y) + vec3<f32>(0.15383657813072205f, -0.16547837853431702f, 0.2913205623626709f);
    var _S995 : vec2<f32> = uvd_2.xy;
    var _S996 : f32 = uvd_2.z;
    var _S997 : Tuple_35 = s_apply_away_from_flt_min_0(_S996);
    var _S998 : s_paramCtx_s_bwdCallableCtx_away_from_flt_min_0;
    _S998.value0_66 = _S996;
    var _S999 : s_bwdCallableCtx_away_from_flt_min_0 = s_bwdCallableCtx_away_from_flt_min_0( _S998 );
    var _S1000 : vec2<f32> = vec2<f32>(_S997.value0_65);
    var uv_2 : vec2<f32> = _S995 / _S1000;
    var _S1001 : f32 = _S997.value0_65 * _S997.value0_65;
    const _S1002 : vec2<f32> = vec2<f32>(1.3965622186660767f, 1.4513953924179077f);
    var _S1003 : vec2<f32> = _S1002 * uv_2;
    var _S1004 : Tuple_0 = s_apply_abs_0(uv_2);
    var _S1005 : s_bwdCallableCtx_abs_0;
    _S1005._S2 = uv_2;
    var _S1006 : vec2<f32> = _S1004.value0_0 + vec2<f32>(1.4921735525131226f, 1.5248863697052002f);
    var _S1007 : vec2<f32> = vec2<f32>(1.863233208656311f * _S992[i32(1)] + -1.1249839067459106f * _S992[i32(0)], 1.9718531370162964f * _S992[i32(1)] + 0.98048371076583862f * - _S992[i32(0)]) / (_S1006 * _S1006);
    var _S1008 : vec2<f32> = _S1003 * (vec2<f32>(0) - _S1007);
    var _S1009 : vec2<f32> = _S1006 * _S1007;
    var _S1010 : vec2<f32> = vec2<f32>(0.0f);
    s_bwdProp_abs_0(_S1005, &(_S1010), _S1008);
    var _S1011 : vec2<f32> = (_S1010 + _S1002 * _S1009) / vec2<f32>(_S1001);
    var _S1012 : vec2<f32> = _S995 * (vec2<f32>(0) - _S1011);
    var _S1013 : f32 = _S1012[i32(0)] + _S1012[i32(1)];
    var _S1014 : vec2<f32> = _S1000 * _S1011;
    var _S1015 : f32 = 0.0f;
    s_bwdProp_away_from_flt_min_0(_S999, &(_S1015), _S1013);
    var s_diff_uvd_T_0 : vec3<f32> = vec3<f32>(_S1014[i32(0)], _S1014[i32(1)], _S1015);
    var _S1016 : vec3<f32> = _S994 * s_diff_uvd_T_0;
    var _S1017 : vec3<f32> = _S993 * s_diff_uvd_T_0;
    (*_S991) = vec2<f32>(_S1017[i32(0)] + _S1017[i32(1)] + _S1017[i32(2)], _S1016[i32(0)] + _S1016[i32(1)] + _S1016[i32(2)]);
    return;
}

fn s_fwd_xy_to_ucs_uv_0( dpxy_0 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    const _S1018 : vec3<f32> = vec3<f32>(-0.78394103050231934f, 0.74527353048324585f, 0.31870728731155396f);
    const _S1019 : vec3<f32> = vec3<f32>(0.27751299738883972f, -0.20537586510181427f, 2.1674368381500244f);
    var _S1020 : vec3<f32> = vec3<f32>(dpxy_0.differential_0.x) * _S1018 + vec3<f32>(dpxy_0.differential_0.y) * _S1019;
    var uvd_3 : vec3<f32> = _S1018 * vec3<f32>(dpxy_0.primal_0.x) + _S1019 * vec3<f32>(dpxy_0.primal_0.y) + vec3<f32>(0.15383657813072205f, -0.16547837853431702f, 0.2913205623626709f);
    var _S1021 : vec2<f32> = uvd_3.xy;
    var _S1022 : DiffPair_float_0 = DiffPair_float_0( uvd_3.z, _S1020.z );
    var _S1023 : DiffPair_float_0 = s_fwd_away_from_flt_min_0(_S1022);
    var _S1024 : vec2<f32> = vec2<f32>(_S1023.primal_0);
    var uv_3 : vec2<f32> = _S1021 / _S1024;
    var s_diff_uv_0 : vec2<f32> = (_S1020.xy * _S1024 - _S1021 * vec2<f32>(_S1023.differential_0)) / vec2<f32>((_S1023.primal_0 * _S1023.primal_0));
    const _S1025 : vec2<f32> = vec2<f32>(1.3965622186660767f, 1.4513953924179077f);
    var _S1026 : vec2<f32> = _S1025 * uv_3;
    var _S1027 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( uv_3, s_diff_uv_0 );
    var _S1028 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_abs_vector_2(_S1027);
    var _S1029 : vec2<f32> = _S1028.primal_0 + vec2<f32>(1.4921735525131226f, 1.5248863697052002f);
    var uv_star_2 : vec2<f32> = _S1026 / _S1029;
    var s_diff_uv_star_0 : vec2<f32> = (s_diff_uv_0 * _S1025 * _S1029 - _S1026 * _S1028.differential_0) / (_S1029 * _S1029);
    var _S1030 : f32 = uv_star_2.x;
    var _S1031 : f32 = s_diff_uv_star_0.x;
    var _S1032 : f32 = uv_star_2.y;
    var _S1033 : f32 = s_diff_uv_star_0.y;
    var _S1034 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(-1.1249839067459106f * _S1030 - 0.98048371076583862f * _S1032, 1.863233208656311f * _S1030 + 1.9718531370162964f * _S1032), vec2<f32>(_S1031 * -1.1249839067459106f - _S1033 * 0.98048371076583862f, _S1031 * 1.863233208656311f + _S1033 * 1.9718531370162964f) );
    return _S1034;
}

fn y_to_ucs_l_star_0( y_20 : f32) -> f32
{
    var y_hat_0 : f32 = pow0_0(y_20, 0.63165134191513062f);
    return 2.0988838672637939f * y_hat_0 / (y_hat_0 + 1.1242676973342896f);
}

struct Tuple_37
{
     value0_71 : f32,
};

fn s_apply_y_to_ucs_l_star_0( _S1035 : f32) -> Tuple_37
{
    var _S1036 : Tuple_19 = s_apply_pow0_0(_S1035, 0.63165134191513062f);
    var _S1037 : Tuple_37;
    _S1037.value0_71 = 2.0988838672637939f * _S1036.value0_21 / (_S1036.value0_21 + 1.1242676973342896f);
    return _S1037;
}

struct s_paramCtx_s_bwdCallableCtx_y_to_ucs_l_star_0
{
     value0_72 : f32,
};

struct s_bwdCallableCtx_y_to_ucs_l_star_0
{
     value0_73 : s_paramCtx_s_bwdCallableCtx_y_to_ucs_l_star_0,
};

fn s_bwdProp_y_to_ucs_l_star_0( _S1038 : s_bwdCallableCtx_y_to_ucs_l_star_0,  _S1039 : ptr<function, f32>,  _S1040 : f32)
{
    var _S1041 : Tuple_19 = s_apply_pow0_0(_S1038.value0_73.value0_72, 0.63165134191513062f);
    var _S1042 : s_bwdCallableCtx_pow0_0;
    _S1042._S122 = _S1038.value0_73.value0_72;
    _S1042._S123 = 0.63165134191513062f;
    var _S1043 : f32 = _S1041.value0_21 + 1.1242676973342896f;
    var _S1044 : f32 = _S1040 / (_S1043 * _S1043);
    var _S1045 : f32 = 2.0988838672637939f * _S1041.value0_21 * - _S1044 + 2.0988838672637939f * (_S1043 * _S1044);
    var _S1046 : f32 = 0.0f;
    var _S1047 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1042, &(_S1046), &(_S1047), _S1045);
    (*_S1039) = _S1046;
    return;
}

fn s_fwd_y_to_ucs_l_star_0( dpy_17 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S1048 : DiffPair_float_0 = DiffPair_float_0( dpy_17.primal_0, dpy_17.differential_0 );
    var _S1049 : DiffPair_float_0 = DiffPair_float_0( 0.63165134191513062f, 0.0f );
    var _S1050 : DiffPair_float_0 = pow0_forward_0(_S1048, _S1049);
    var _S1051 : f32 = 2.0988838672637939f * _S1050.primal_0;
    var _S1052 : f32 = _S1050.primal_0 + 1.1242676973342896f;
    var _S1053 : DiffPair_float_0 = DiffPair_float_0( _S1051 / _S1052, (_S1050.differential_0 * 2.0988838672637939f * _S1052 - _S1051 * _S1050.differential_0) / (_S1052 * _S1052) );
    return _S1053;
}

fn xyy_to_ucs_jch_0( xyy_0 : vec3<f32>,  l_white_1 : f32) -> vec3<f32>
{
    var uv_4 : vec2<f32> = xy_to_ucs_uv_0(xyy_0.xy);
    var l_star_0 : f32 = y_to_ucs_l_star_0(xyy_0.z);
    return vec3<f32>(l_star_0 / l_white_1, 15.93299388885498f * pow0_0(l_star_0, 0.65239977836608887f) * pow0_0(dot(uv_4, uv_4), 0.60075569152832031f) / l_white_1, atan2(uv_4.y, uv_4.x));
}

struct Tuple_38
{
     value0_74 : vec3<f32>,
};

fn s_apply_xyy_to_ucs_jch_0( _S1054 : vec3<f32>,  l_white_2 : f32) -> Tuple_38
{
    var _S1055 : Tuple_36 = s_apply_xy_to_ucs_uv_0(_S1054.xy);
    var _S1056 : Tuple_37 = s_apply_y_to_ucs_l_star_0(_S1054.z);
    var _S1057 : Tuple_38;
    _S1057.value0_74 = vec3<f32>(_S1056.value0_71 / l_white_2, 15.93299388885498f * s_apply_pow0_0(_S1056.value0_71, 0.65239977836608887f).value0_21 * s_apply_pow0_0(s_apply_dot_0(_S1055.value0_68, _S1055.value0_68).value0_1, 0.60075569152832031f).value0_21 / l_white_2, s_apply_atan2_0(_S1055.value0_68.y, _S1055.value0_68.x).value0_7);
    return _S1057;
}

struct s_paramCtx_s_bwdCallableCtx_xyy_to_ucs_jch_0
{
     value0_75 : vec3<f32>,
     value1_10 : f32,
};

struct s_bwdCallableCtx_xyy_to_ucs_jch_0
{
     value0_76 : s_paramCtx_s_bwdCallableCtx_xyy_to_ucs_jch_0,
};

fn s_bwdProp_xyy_to_ucs_jch_0( _S1058 : s_bwdCallableCtx_xyy_to_ucs_jch_0,  _S1059 : ptr<function, vec3<f32>>,  _S1060 : vec3<f32>)
{
    var _S1061 : vec2<f32> = _S1058.value0_76.value0_75.xy;
    var _S1062 : Tuple_36 = s_apply_xy_to_ucs_uv_0(_S1061);
    var _S1063 : s_paramCtx_s_bwdCallableCtx_xy_to_ucs_uv_0;
    _S1063.value0_69 = _S1061;
    var _S1064 : s_bwdCallableCtx_xy_to_ucs_uv_0 = s_bwdCallableCtx_xy_to_ucs_uv_0( _S1063 );
    var _S1065 : f32 = _S1058.value0_76.value0_75.z;
    var _S1066 : Tuple_37 = s_apply_y_to_ucs_l_star_0(_S1065);
    var _S1067 : s_paramCtx_s_bwdCallableCtx_y_to_ucs_l_star_0;
    _S1067.value0_72 = _S1065;
    var _S1068 : s_bwdCallableCtx_y_to_ucs_l_star_0 = s_bwdCallableCtx_y_to_ucs_l_star_0( _S1067 );
    var _S1069 : Tuple_1 = s_apply_dot_0(_S1062.value0_68, _S1062.value0_68);
    var _S1070 : s_bwdCallableCtx_dot_0;
    _S1070._S7 = _S1062.value0_68;
    _S1070._S8 = _S1062.value0_68;
    var _S1071 : Tuple_19 = s_apply_pow0_0(_S1066.value0_71, 0.65239977836608887f);
    var _S1072 : s_bwdCallableCtx_pow0_0;
    _S1072._S122 = _S1066.value0_71;
    _S1072._S123 = 0.65239977836608887f;
    var _S1073 : f32 = 15.93299388885498f * _S1071.value0_21;
    var _S1074 : Tuple_19 = s_apply_pow0_0(_S1069.value0_1, 0.60075569152832031f);
    var _S1075 : s_bwdCallableCtx_pow0_0;
    _S1075._S122 = _S1069.value0_1;
    _S1075._S123 = 0.60075569152832031f;
    var _S1076 : f32 = _S1062.value0_68.x;
    var _S1077 : s_bwdCallableCtx_atan2_0;
    _S1077._S44 = _S1062.value0_68.y;
    _S1077._S45 = _S1076;
    var _S1078 : f32 = 0.0f;
    var _S1079 : f32 = 0.0f;
    s_bwdProp_atan2_0(_S1077, &(_S1078), &(_S1079), _S1060[i32(2)]);
    var _S1080 : f32 = _S1060[i32(1)] / _S1058.value0_76.value1_10;
    var _S1081 : f32 = _S1073 * _S1080;
    var _S1082 : f32 = _S1074.value0_21 * _S1080;
    var _S1083 : f32 = 0.0f;
    var _S1084 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1075, &(_S1083), &(_S1084), _S1081);
    var _S1085 : f32 = 15.93299388885498f * _S1082;
    var _S1086 : f32 = 0.0f;
    var _S1087 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1072, &(_S1086), &(_S1087), _S1085);
    var _S1088 : f32 = _S1060[i32(0)] / _S1058.value0_76.value1_10;
    var _S1089 : vec2<f32> = vec2<f32>(0.0f);
    var _S1090 : vec2<f32> = _S1089;
    var _S1091 : vec2<f32> = _S1089;
    s_bwdProp_dot_0(_S1070, &(_S1090), &(_S1091), _S1083);
    var _S1092 : f32 = _S1086 + _S1088;
    var _S1093 : f32 = 0.0f;
    s_bwdProp_y_to_ucs_l_star_0(_S1068, &(_S1093), _S1092);
    var _S1094 : vec2<f32> = _S1090 + _S1091 + vec2<f32>(_S1079, _S1078);
    var _S1095 : vec2<f32> = _S1089;
    s_bwdProp_xy_to_ucs_uv_0(_S1064, &(_S1095), _S1094);
    (*_S1059) = vec3<f32>(_S1095[i32(0)], _S1095[i32(1)], _S1093);
    return;
}

fn s_fwd_xyy_to_ucs_jch_0( dpxyy_0 : DiffPair_vectorx3Cfloatx2C3x3E_0,  l_white_3 : f32) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1096 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( dpxyy_0.primal_0.xy, dpxyy_0.differential_0.xy );
    var _S1097 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_xy_to_ucs_uv_0(_S1096);
    var _S1098 : DiffPair_float_0 = DiffPair_float_0( dpxyy_0.primal_0.z, dpxyy_0.differential_0.z );
    var _S1099 : DiffPair_float_0 = s_fwd_y_to_ucs_l_star_0(_S1098);
    var _S1100 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S1097.primal_0, _S1097.differential_0 );
    var _S1101 : DiffPair_float_0 = _d_dot_2(_S1100, _S1100);
    var _S1102 : DiffPair_float_0 = DiffPair_float_0( _S1099.primal_0, _S1099.differential_0 );
    var _S1103 : DiffPair_float_0 = DiffPair_float_0( 0.65239977836608887f, 0.0f );
    var _S1104 : DiffPair_float_0 = pow0_forward_0(_S1102, _S1103);
    var _S1105 : f32 = 15.93299388885498f * _S1104.primal_0;
    var _S1106 : DiffPair_float_0 = DiffPair_float_0( _S1101.primal_0, _S1101.differential_0 );
    var _S1107 : DiffPair_float_0 = DiffPair_float_0( 0.60075569152832031f, 0.0f );
    var _S1108 : DiffPair_float_0 = pow0_forward_0(_S1106, _S1107);
    var _S1109 : DiffPair_float_0 = DiffPair_float_0( _S1097.primal_0.y, _S1097.differential_0.y );
    var _S1110 : DiffPair_float_0 = DiffPair_float_0( _S1097.primal_0.x, _S1097.differential_0.x );
    var _S1111 : DiffPair_float_0 = _d_atan2_1(_S1109, _S1110);
    var _S1112 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S1099.primal_0 / l_white_3, _S1105 * _S1108.primal_0 / l_white_3, _S1111.primal_0), vec3<f32>(_S1099.differential_0 / l_white_3, (_S1104.differential_0 * 15.93299388885498f * _S1108.primal_0 + _S1108.differential_0 * _S1105) / l_white_3, _S1111.differential_0) );
    return _S1112;
}

fn ucs_jch_to_hcb_0( jch_0 : vec3<f32>) -> vec3<f32>
{
    var _S1113 : f32 = jch_0.y;
    return vec3<f32>(jch_0.z, _S1113, jch_0.x * (pow0_0(_S1113, 1.3365422487258911f) + 1.0f));
}

struct Tuple_39
{
     value0_77 : vec3<f32>,
};

fn s_apply_ucs_jch_to_hcb_0( _S1114 : vec3<f32>) -> Tuple_39
{
    var _S1115 : f32 = _S1114.y;
    var _S1116 : Tuple_39;
    _S1116.value0_77 = vec3<f32>(_S1114.z, _S1115, _S1114.x * (s_apply_pow0_0(_S1115, 1.3365422487258911f).value0_21 + 1.0f));
    return _S1116;
}

struct s_paramCtx_s_bwdCallableCtx_ucs_jch_to_hcb_0
{
     value0_78 : vec3<f32>,
};

struct s_bwdCallableCtx_ucs_jch_to_hcb_0
{
     value0_79 : s_paramCtx_s_bwdCallableCtx_ucs_jch_to_hcb_0,
};

fn s_bwdProp_ucs_jch_to_hcb_0( _S1117 : s_bwdCallableCtx_ucs_jch_to_hcb_0,  _S1118 : ptr<function, vec3<f32>>,  _S1119 : vec3<f32>)
{
    var _S1120 : f32 = _S1117.value0_79.value0_78.y;
    var _S1121 : f32 = _S1117.value0_79.value0_78.x;
    var _S1122 : Tuple_19 = s_apply_pow0_0(_S1120, 1.3365422487258911f);
    var _S1123 : s_bwdCallableCtx_pow0_0;
    _S1123._S122 = _S1120;
    _S1123._S123 = 1.3365422487258911f;
    var _S1124 : f32 = _S1121 * _S1119[i32(2)];
    var _S1125 : f32 = (_S1122.value0_21 + 1.0f) * _S1119[i32(2)];
    var _S1126 : f32 = 0.0f;
    var _S1127 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1123, &(_S1126), &(_S1127), _S1124);
    (*_S1118) = vec3<f32>(_S1125, _S1119[i32(1)] + _S1126, _S1119[i32(0)]);
    return;
}

fn s_fwd_ucs_jch_to_hcb_0( dpjch_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1128 : f32 = dpjch_0.primal_0.y;
    var _S1129 : f32 = dpjch_0.differential_0.y;
    var _S1130 : f32 = dpjch_0.primal_0.x;
    var _S1131 : DiffPair_float_0 = DiffPair_float_0( _S1128, _S1129 );
    var _S1132 : DiffPair_float_0 = DiffPair_float_0( 1.3365422487258911f, 0.0f );
    var _S1133 : DiffPair_float_0 = pow0_forward_0(_S1131, _S1132);
    var _S1134 : f32 = _S1133.primal_0 + 1.0f;
    var _S1135 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(dpjch_0.primal_0.z, _S1128, _S1130 * _S1134), vec3<f32>(dpjch_0.differential_0.z, _S1129, dpjch_0.differential_0.x * _S1134 + _S1133.differential_0 * _S1130) );
    return _S1135;
}

fn ucs_hcb_to_jch_0( hcb_0 : vec3<f32>) -> vec3<f32>
{
    var _S1136 : f32 = hcb_0.y;
    return vec3<f32>(hcb_0.z / (pow0_0(_S1136, 1.3365422487258911f) + 1.0f), _S1136, hcb_0.x);
}

struct Tuple_40
{
     value0_80 : vec3<f32>,
};

fn s_apply_ucs_hcb_to_jch_0( _S1137 : vec3<f32>) -> Tuple_40
{
    var _S1138 : f32 = _S1137.y;
    var _S1139 : Tuple_40;
    _S1139.value0_80 = vec3<f32>(_S1137.z / (s_apply_pow0_0(_S1138, 1.3365422487258911f).value0_21 + 1.0f), _S1138, _S1137.x);
    return _S1139;
}

struct s_paramCtx_s_bwdCallableCtx_ucs_hcb_to_jch_0
{
     value0_81 : vec3<f32>,
};

struct s_bwdCallableCtx_ucs_hcb_to_jch_0
{
     value0_82 : s_paramCtx_s_bwdCallableCtx_ucs_hcb_to_jch_0,
};

fn s_bwdProp_ucs_hcb_to_jch_0( _S1140 : s_bwdCallableCtx_ucs_hcb_to_jch_0,  _S1141 : ptr<function, vec3<f32>>,  _S1142 : vec3<f32>)
{
    var _S1143 : f32 = _S1140.value0_82.value0_81.z;
    var _S1144 : f32 = _S1140.value0_82.value0_81.y;
    var _S1145 : Tuple_19 = s_apply_pow0_0(_S1144, 1.3365422487258911f);
    var _S1146 : s_bwdCallableCtx_pow0_0;
    _S1146._S122 = _S1144;
    _S1146._S123 = 1.3365422487258911f;
    var _S1147 : f32 = _S1145.value0_21 + 1.0f;
    var _S1148 : f32 = _S1142[i32(0)] / (_S1147 * _S1147);
    var _S1149 : f32 = _S1143 * - _S1148;
    var _S1150 : f32 = _S1147 * _S1148;
    var _S1151 : f32 = 0.0f;
    var _S1152 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1146, &(_S1151), &(_S1152), _S1149);
    (*_S1141) = vec3<f32>(_S1142[i32(2)], _S1142[i32(1)] + _S1151, _S1150);
    return;
}

fn s_fwd_ucs_hcb_to_jch_0( dphcb_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1153 : f32 = dphcb_0.primal_0.z;
    var _S1154 : f32 = dphcb_0.primal_0.y;
    var _S1155 : f32 = dphcb_0.differential_0.y;
    var _S1156 : DiffPair_float_0 = DiffPair_float_0( _S1154, _S1155 );
    var _S1157 : DiffPair_float_0 = DiffPair_float_0( 1.3365422487258911f, 0.0f );
    var _S1158 : DiffPair_float_0 = pow0_forward_0(_S1156, _S1157);
    var _S1159 : f32 = _S1158.primal_0 + 1.0f;
    var _S1160 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S1153 / _S1159, _S1154, dphcb_0.primal_0.x), vec3<f32>((dphcb_0.differential_0.z * _S1159 - _S1153 * _S1158.differential_0) / (_S1159 * _S1159), _S1155, dphcb_0.differential_0.x) );
    return _S1160;
}

fn ucs_jch_to_hsb_0( jch_1 : vec3<f32>) -> vec3<f32>
{
    var _S1161 : f32 = jch_1.y;
    var b_1 : f32 = jch_1.x * (pow0_0(_S1161, 1.3365422487258911f) + 1.0f);
    var s_1 : f32;
    if((b_1 > 0.0f))
    {
        s_1 = _S1161 / b_1;
    }
    else
    {
        s_1 = 0.0f;
    }
    return vec3<f32>(jch_1.z, s_1, b_1);
}

struct Tuple_41
{
     value0_83 : vec3<f32>,
};

fn s_apply_ucs_jch_to_hsb_0( _S1162 : vec3<f32>) -> Tuple_41
{
    var _S1163 : f32 = _S1162.y;
    var b_2 : f32 = _S1162.x * (s_apply_pow0_0(_S1163, 1.3365422487258911f).value0_21 + 1.0f);
    var s_2 : f32;
    if((b_2 > 0.0f))
    {
        s_2 = _S1163 / b_2;
    }
    else
    {
        s_2 = 0.0f;
    }
    var _S1164 : Tuple_41;
    _S1164.value0_83 = vec3<f32>(_S1162.z, s_2, b_2);
    return _S1164;
}

struct s_paramCtx_s_bwdCallableCtx_ucs_jch_to_hsb_0
{
     value0_84 : vec3<f32>,
};

struct s_bwdCallableCtx_ucs_jch_to_hsb_0
{
     value0_85 : s_paramCtx_s_bwdCallableCtx_ucs_jch_to_hsb_0,
};

fn s_bwdProp_ucs_jch_to_hsb_0( _S1165 : s_bwdCallableCtx_ucs_jch_to_hsb_0,  _S1166 : ptr<function, vec3<f32>>,  _S1167 : vec3<f32>)
{
    var _S1168 : f32 = _S1165.value0_85.value0_84.x;
    var _S1169 : f32 = _S1165.value0_85.value0_84.y;
    var _S1170 : Tuple_19 = s_apply_pow0_0(_S1169, 1.3365422487258911f);
    var _S1171 : s_bwdCallableCtx_pow0_0;
    _S1171._S122 = _S1169;
    _S1171._S123 = 1.3365422487258911f;
    var _S1172 : s_bwdCallableCtx_pow0_0 = _S1171;
    var _S1173 : f32 = _S1170.value0_21 + 1.0f;
    var b_3 : f32 = _S1168 * _S1173;
    var _S1174 : bool = (b_3 > 0.0f);
    var _S1175 : f32;
    if(_S1174)
    {
        _S1175 = b_3 * b_3;
    }
    else
    {
        _S1175 = 0.0f;
    }
    var _S1176 : vec3<f32> = vec3<f32>(0.0f, 0.0f, _S1167[i32(0)]);
    var _S1177 : f32;
    if(_S1174)
    {
        var _S1178 : f32 = _S1167[i32(1)] / _S1175;
        var _S1179 : f32 = b_3 * _S1178;
        _S1175 = _S1169 * - _S1178 + _S1167[i32(2)];
        _S1177 = _S1179;
    }
    else
    {
        _S1175 = _S1167[i32(2)];
        _S1177 = 0.0f;
    }
    var _S1180 : f32 = _S1168 * _S1175;
    var _S1181 : f32 = _S1173 * _S1175;
    var _S1182 : f32 = 0.0f;
    var _S1183 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1172, &(_S1182), &(_S1183), _S1180);
    (*_S1166) = _S1176 + vec3<f32>(_S1181, _S1182 + _S1177, 0.0f);
    return;
}

fn s_fwd_ucs_jch_to_hsb_0( dpjch_1 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1184 : f32 = dpjch_1.primal_0.x;
    var _S1185 : f32 = dpjch_1.primal_0.y;
    var _S1186 : f32 = dpjch_1.differential_0.y;
    var _S1187 : DiffPair_float_0 = DiffPair_float_0( _S1185, _S1186 );
    var _S1188 : DiffPair_float_0 = DiffPair_float_0( 1.3365422487258911f, 0.0f );
    var _S1189 : DiffPair_float_0 = pow0_forward_0(_S1187, _S1188);
    var _S1190 : f32 = _S1189.primal_0 + 1.0f;
    var b_4 : f32 = _S1184 * _S1190;
    var s_diff_b_0 : f32 = dpjch_1.differential_0.x * _S1190 + _S1189.differential_0 * _S1184;
    var s_3 : f32;
    var s_diff_s_0 : f32;
    if((b_4 > 0.0f))
    {
        var _S1191 : f32 = (_S1186 * b_4 - _S1185 * s_diff_b_0) / (b_4 * b_4);
        s_3 = _S1185 / b_4;
        s_diff_s_0 = _S1191;
    }
    else
    {
        s_3 = 0.0f;
        s_diff_s_0 = 0.0f;
    }
    var _S1192 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(dpjch_1.primal_0.z, s_3, b_4), vec3<f32>(dpjch_1.differential_0.z, s_diff_s_0, s_diff_b_0) );
    return _S1192;
}

fn ucs_hsb_to_jch_0( hsb_0 : vec3<f32>) -> vec3<f32>
{
    var _S1193 : f32 = hsb_0.z;
    var c_1 : f32 = hsb_0.y * _S1193;
    return vec3<f32>(_S1193 / (pow0_0(c_1, 1.3365422487258911f) + 1.0f), c_1, hsb_0.x);
}

struct Tuple_42
{
     value0_86 : vec3<f32>,
};

fn s_apply_ucs_hsb_to_jch_0( _S1194 : vec3<f32>) -> Tuple_42
{
    var _S1195 : f32 = _S1194.z;
    var c_2 : f32 = _S1194.y * _S1195;
    var _S1196 : Tuple_42;
    _S1196.value0_86 = vec3<f32>(_S1195 / (s_apply_pow0_0(c_2, 1.3365422487258911f).value0_21 + 1.0f), c_2, _S1194.x);
    return _S1196;
}

struct s_paramCtx_s_bwdCallableCtx_ucs_hsb_to_jch_0
{
     value0_87 : vec3<f32>,
};

struct s_bwdCallableCtx_ucs_hsb_to_jch_0
{
     value0_88 : s_paramCtx_s_bwdCallableCtx_ucs_hsb_to_jch_0,
};

fn s_bwdProp_ucs_hsb_to_jch_0( _S1197 : s_bwdCallableCtx_ucs_hsb_to_jch_0,  _S1198 : ptr<function, vec3<f32>>,  _S1199 : vec3<f32>)
{
    var _S1200 : f32 = _S1197.value0_88.value0_87.y;
    var _S1201 : f32 = _S1197.value0_88.value0_87.z;
    var c_3 : f32 = _S1200 * _S1201;
    var _S1202 : Tuple_19 = s_apply_pow0_0(c_3, 1.3365422487258911f);
    var _S1203 : s_bwdCallableCtx_pow0_0;
    _S1203._S122 = c_3;
    _S1203._S123 = 1.3365422487258911f;
    var _S1204 : f32 = _S1202.value0_21 + 1.0f;
    var _S1205 : f32 = _S1199[i32(0)] / (_S1204 * _S1204);
    var _S1206 : f32 = _S1201 * - _S1205;
    var _S1207 : f32 = _S1204 * _S1205;
    var _S1208 : f32 = 0.0f;
    var _S1209 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1203, &(_S1208), &(_S1209), _S1206);
    var _S1210 : f32 = _S1199[i32(1)] + _S1208;
    (*_S1198) = vec3<f32>(_S1199[i32(2)], _S1201 * _S1210, _S1207 + _S1200 * _S1210);
    return;
}

fn s_fwd_ucs_hsb_to_jch_0( dphsb_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1211 : f32 = dphsb_0.primal_0.y;
    var _S1212 : f32 = dphsb_0.primal_0.z;
    var _S1213 : f32 = dphsb_0.differential_0.z;
    var c_4 : f32 = _S1211 * _S1212;
    var s_diff_c_0 : f32 = dphsb_0.differential_0.y * _S1212 + _S1213 * _S1211;
    var _S1214 : DiffPair_float_0 = DiffPair_float_0( c_4, s_diff_c_0 );
    var _S1215 : DiffPair_float_0 = DiffPair_float_0( 1.3365422487258911f, 0.0f );
    var _S1216 : DiffPair_float_0 = pow0_forward_0(_S1214, _S1215);
    var _S1217 : f32 = _S1216.primal_0 + 1.0f;
    var _S1218 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S1212 / _S1217, c_4, dphsb_0.primal_0.x), vec3<f32>((_S1213 * _S1217 - _S1212 * _S1216.differential_0) / (_S1217 * _S1217), s_diff_c_0, dphsb_0.differential_0.x) );
    return _S1218;
}

fn ucs_l_star_to_y_0( l_star_1 : f32) -> f32
{
    return pow0_0(1.1242676973342896f * l_star_1 / (2.0988838672637939f - l_star_1), 1.5831518173217773f);
}

struct Tuple_43
{
     value0_89 : f32,
};

fn s_apply_ucs_l_star_to_y_0( _S1219 : f32) -> Tuple_43
{
    var _S1220 : Tuple_43;
    _S1220.value0_89 = s_apply_pow0_0(1.1242676973342896f * _S1219 / (2.0988838672637939f - _S1219), 1.5831518173217773f).value0_21;
    return _S1220;
}

struct s_paramCtx_s_bwdCallableCtx_ucs_l_star_to_y_0
{
     value0_90 : f32,
};

struct s_bwdCallableCtx_ucs_l_star_to_y_0
{
     value0_91 : s_paramCtx_s_bwdCallableCtx_ucs_l_star_to_y_0,
};

fn s_bwdProp_ucs_l_star_to_y_0( _S1221 : s_bwdCallableCtx_ucs_l_star_to_y_0,  _S1222 : ptr<function, f32>,  _S1223 : f32)
{
    var _S1224 : f32 = 1.1242676973342896f * _S1221.value0_91.value0_90;
    var _S1225 : f32 = 2.0988838672637939f - _S1221.value0_91.value0_90;
    var _S1226 : f32 = _S1225 * _S1225;
    var _S1227 : s_bwdCallableCtx_pow0_0;
    _S1227._S122 = _S1224 / _S1225;
    _S1227._S123 = 1.5831518173217773f;
    var _S1228 : f32 = 0.0f;
    var _S1229 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1227, &(_S1228), &(_S1229), _S1223);
    var _S1230 : f32 = _S1228 / _S1226;
    (*_S1222) = - (_S1224 * - _S1230) + 1.1242676973342896f * (_S1225 * _S1230);
    return;
}

fn s_fwd_ucs_l_star_to_y_0( dpl_star_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S1231 : f32 = 1.1242676973342896f * dpl_star_0.primal_0;
    var _S1232 : f32 = 2.0988838672637939f - dpl_star_0.primal_0;
    var _S1233 : DiffPair_float_0 = DiffPair_float_0( _S1231 / _S1232, (dpl_star_0.differential_0 * 1.1242676973342896f * _S1232 - _S1231 * (0.0f - dpl_star_0.differential_0)) / (_S1232 * _S1232) );
    var _S1234 : DiffPair_float_0 = DiffPair_float_0( 1.5831518173217773f, 0.0f );
    var _S1235 : DiffPair_float_0 = pow0_forward_0(_S1233, _S1234);
    var _S1236 : DiffPair_float_0 = DiffPair_float_0( _S1235.primal_0, _S1235.differential_0 );
    return _S1236;
}

fn ucs_jch_to_xyy_0( jch_2 : vec3<f32>,  l_white_4 : f32) -> vec3<f32>
{
    var l_star_2 : f32 = clamp(jch_2.x * l_white_4, 0.0f, 2.0988500118255615f);
    var m_0 : f32;
    if(l_star_2 != 0.0f)
    {
        m_0 = pow0_0(jch_2.y * l_white_4 / (15.93299388885498f * pow0_0(l_star_2, 0.65239977836608887f)), 0.83228504657745361f);
    }
    else
    {
        m_0 = 0.0f;
    }
    var _S1237 : f32 = jch_2.z;
    var uv_star_prime_0 : vec2<f32> = vec2<f32>(m_0) * vec2<f32>(cos(_S1237), sin(_S1237));
    var _S1238 : f32 = uv_star_prime_0.x;
    var _S1239 : f32 = uv_star_prime_0.y;
    var uv_star_3 : vec2<f32> = vec2<f32>(-5.0375223159790039f * _S1238 - 2.5048563480377197f * _S1239, 4.7600293159484863f * _S1238 + 2.8740129470825195f * _S1239);
    var uv_5 : vec2<f32> = (vec2<f32>(0) - vec2<f32>(1.4921735525131226f, 1.5248863697052002f)) * uv_star_3 / (abs(uv_star_3) - vec2<f32>(1.3965622186660767f, 1.4513953924179077f));
    var xyd_0 : vec3<f32> = vec3<f32>(0.16717147827148438f, -0.15095908939838409f, 0.94025474786758423f) * vec3<f32>(uv_5.x) + vec3<f32>(0.14129979908466339f, -0.15518505871295929f, 1.0f) * vec3<f32>(uv_5.y) + vec3<f32>(-0.0080153131857514381f, -0.0084331240504980087f, -0.025632597506046295f);
    var xy_4 : vec2<f32> = xyd_0.xy / vec2<f32>(away_from_flt_min_0(xyd_0.z));
    return vec3<f32>(xy_4.x, xy_4.y, ucs_l_star_to_y_0(l_star_2));
}

struct Tuple_44
{
     value0_92 : vec3<f32>,
};

fn s_apply_ucs_jch_to_xyy_0( _S1240 : vec3<f32>,  l_white_5 : f32) -> Tuple_44
{
    var _S1241 : Tuple_2 = s_apply_clamp_0(_S1240.x * l_white_5, 0.0f, 2.0988500118255615f);
    var m_1 : f32;
    if((_S1241.value0_2) != 0.0f)
    {
        m_1 = s_apply_pow0_0(_S1240.y * l_white_5 / (15.93299388885498f * s_apply_pow0_0(_S1241.value0_2, 0.65239977836608887f).value0_21), 0.83228504657745361f).value0_21;
    }
    else
    {
        m_1 = 0.0f;
    }
    var _S1242 : f32 = _S1240.z;
    var uv_star_prime_1 : vec2<f32> = vec2<f32>(m_1) * vec2<f32>(s_apply_cos_0(_S1242).value0_5, s_apply_sin_0(_S1242).value0_6);
    var _S1243 : f32 = uv_star_prime_1.x;
    var _S1244 : f32 = uv_star_prime_1.y;
    var uv_star_4 : vec2<f32> = vec2<f32>(-5.0375223159790039f * _S1243 - 2.5048563480377197f * _S1244, 4.7600293159484863f * _S1243 + 2.8740129470825195f * _S1244);
    var uv_6 : vec2<f32> = (vec2<f32>(0) - vec2<f32>(1.4921735525131226f, 1.5248863697052002f)) * uv_star_4 / (s_apply_abs_0(uv_star_4).value0_0 - vec2<f32>(1.3965622186660767f, 1.4513953924179077f));
    var xyd_1 : vec3<f32> = vec3<f32>(0.16717147827148438f, -0.15095908939838409f, 0.94025474786758423f) * vec3<f32>(uv_6.x) + vec3<f32>(0.14129979908466339f, -0.15518505871295929f, 1.0f) * vec3<f32>(uv_6.y) + vec3<f32>(-0.0080153131857514381f, -0.0084331240504980087f, -0.025632597506046295f);
    var xy_5 : vec2<f32> = xyd_1.xy / vec2<f32>(s_apply_away_from_flt_min_0(xyd_1.z).value0_65);
    var _S1245 : Tuple_44;
    _S1245.value0_92 = vec3<f32>(xy_5.x, xy_5.y, s_apply_ucs_l_star_to_y_0(_S1241.value0_2).value0_89);
    return _S1245;
}

struct s_paramCtx_s_bwdCallableCtx_ucs_jch_to_xyy_0
{
     value0_93 : vec3<f32>,
     value1_11 : f32,
};

struct s_bwdCallableCtx_ucs_jch_to_xyy_0
{
     value0_94 : s_paramCtx_s_bwdCallableCtx_ucs_jch_to_xyy_0,
};

fn s_bwdProp_ucs_jch_to_xyy_0( _S1246 : s_bwdCallableCtx_ucs_jch_to_xyy_0,  _S1247 : ptr<function, vec3<f32>>,  _S1248 : vec3<f32>)
{
    var _S1249 : f32 = _S1246.value0_94.value0_93.x * _S1246.value0_94.value1_11;
    var _S1250 : Tuple_2 = s_apply_clamp_0(_S1249, 0.0f, 2.0988500118255615f);
    var _S1251 : s_bwdCallableCtx_clamp_0;
    _S1251._S12 = _S1249;
    _S1251._S13 = 0.0f;
    _S1251._S14 = 2.0988500118255615f;
    var _S1252 : s_bwdCallableCtx_clamp_0 = _S1251;
    var _S1253 : bool = (_S1250.value0_2) != 0.0f;
    var m_2 : f32;
    var _S1254 : f32;
    var _S1255 : f32;
    var _S1256 : f32;
    var _S1257 : s_bwdCallableCtx_pow0_0;
    var _S1258 : s_bwdCallableCtx_pow0_0;
    if(_S1253)
    {
        var _S1259 : f32 = _S1246.value0_94.value0_93.y * _S1246.value0_94.value1_11;
        var _S1260 : Tuple_19 = s_apply_pow0_0(_S1250.value0_2, 0.65239977836608887f);
        var _S1261 : s_bwdCallableCtx_pow0_0;
        _S1261._S122 = _S1250.value0_2;
        _S1261._S123 = 0.65239977836608887f;
        var _S1262 : f32 = 15.93299388885498f * _S1260.value0_21;
        var _S1263 : f32 = _S1259 / _S1262;
        var _S1264 : f32 = _S1262 * _S1262;
        var _S1265 : Tuple_19 = s_apply_pow0_0(_S1263, 0.83228504657745361f);
        var _S1266 : s_bwdCallableCtx_pow0_0;
        _S1266._S122 = _S1263;
        _S1266._S123 = 0.83228504657745361f;
        m_2 = _S1265.value0_21;
        _S1257 = _S1266;
        _S1254 = _S1264;
        _S1255 = _S1259;
        _S1256 = _S1262;
        _S1258 = _S1261;
    }
    else
    {
        m_2 = 0.0f;
        _S1257._S122 = 0.0f;
        _S1257._S123 = 0.0f;
        _S1254 = 0.0f;
        _S1255 = 0.0f;
        _S1256 = 0.0f;
        _S1258._S122 = 0.0f;
        _S1258._S123 = 0.0f;
    }
    var _S1267 : f32 = _S1246.value0_94.value0_93.z;
    var _S1268 : Tuple_5 = s_apply_cos_0(_S1267);
    var _S1269 : s_bwdCallableCtx_cos_0;
    _S1269._S36 = _S1267;
    var _S1270 : s_bwdCallableCtx_cos_0 = _S1269;
    var _S1271 : Tuple_6 = s_apply_sin_0(_S1267);
    var _S1272 : s_bwdCallableCtx_sin_0;
    _S1272._S40 = _S1267;
    var _S1273 : s_bwdCallableCtx_sin_0 = _S1272;
    var _S1274 : vec2<f32> = vec2<f32>(_S1268.value0_5, _S1271.value0_6);
    var uv_star_prime_2 : vec2<f32> = vec2<f32>(m_2) * _S1274;
    var _S1275 : f32 = uv_star_prime_2.x;
    var _S1276 : f32 = uv_star_prime_2.y;
    var uv_star_5 : vec2<f32> = vec2<f32>(-5.0375223159790039f * _S1275 - 2.5048563480377197f * _S1276, 4.7600293159484863f * _S1275 + 2.8740129470825195f * _S1276);
    var _S1277 : vec2<f32> = (vec2<f32>(0) - vec2<f32>(1.4921735525131226f, 1.5248863697052002f));
    var _S1278 : vec2<f32> = _S1277 * uv_star_5;
    var _S1279 : Tuple_0 = s_apply_abs_0(uv_star_5);
    var _S1280 : s_bwdCallableCtx_abs_0;
    _S1280._S2 = uv_star_5;
    var _S1281 : s_bwdCallableCtx_abs_0 = _S1280;
    var _S1282 : vec2<f32> = _S1279.value0_0 - vec2<f32>(1.3965622186660767f, 1.4513953924179077f);
    var uv_7 : vec2<f32> = _S1278 / _S1282;
    var _S1283 : vec2<f32> = _S1282 * _S1282;
    const _S1284 : vec3<f32> = vec3<f32>(0.16717147827148438f, -0.15095908939838409f, 0.94025474786758423f);
    const _S1285 : vec3<f32> = vec3<f32>(0.14129979908466339f, -0.15518505871295929f, 1.0f);
    var xyd_2 : vec3<f32> = _S1284 * vec3<f32>(uv_7.x) + _S1285 * vec3<f32>(uv_7.y) + vec3<f32>(-0.0080153131857514381f, -0.0084331240504980087f, -0.025632597506046295f);
    var _S1286 : vec2<f32> = xyd_2.xy;
    var _S1287 : f32 = xyd_2.z;
    var _S1288 : Tuple_35 = s_apply_away_from_flt_min_0(_S1287);
    var _S1289 : s_paramCtx_s_bwdCallableCtx_away_from_flt_min_0;
    _S1289.value0_66 = _S1287;
    var _S1290 : s_bwdCallableCtx_away_from_flt_min_0 = s_bwdCallableCtx_away_from_flt_min_0( _S1289 );
    var _S1291 : f32 = _S1288.value0_65 * _S1288.value0_65;
    var _S1292 : s_paramCtx_s_bwdCallableCtx_ucs_l_star_to_y_0;
    _S1292.value0_90 = _S1250.value0_2;
    var _S1293 : s_bwdCallableCtx_ucs_l_star_to_y_0 = s_bwdCallableCtx_ucs_l_star_to_y_0( _S1292 );
    var _S1294 : f32 = 0.0f;
    s_bwdProp_ucs_l_star_to_y_0(_S1293, &(_S1294), _S1248[i32(2)]);
    var _S1295 : f32 = _S1294;
    var _S1296 : vec2<f32> = vec2<f32>(_S1248[i32(0)], _S1248[i32(1)]) / vec2<f32>(_S1291);
    var _S1297 : vec2<f32> = _S1286 * (vec2<f32>(0) - _S1296);
    var _S1298 : f32 = _S1297[i32(0)] + _S1297[i32(1)];
    var _S1299 : vec2<f32> = vec2<f32>(_S1288.value0_65) * _S1296;
    var _S1300 : f32 = 0.0f;
    s_bwdProp_away_from_flt_min_0(_S1290, &(_S1300), _S1298);
    var s_diff_xyd_T_0 : vec3<f32> = vec3<f32>(_S1299[i32(0)], _S1299[i32(1)], _S1300);
    var _S1301 : vec3<f32> = _S1285 * s_diff_xyd_T_0;
    var _S1302 : vec3<f32> = _S1284 * s_diff_xyd_T_0;
    var _S1303 : vec2<f32> = vec2<f32>(_S1302[i32(0)] + _S1302[i32(1)] + _S1302[i32(2)], _S1301[i32(0)] + _S1301[i32(1)] + _S1301[i32(2)]) / _S1283;
    var _S1304 : vec2<f32> = _S1278 * (vec2<f32>(0) - _S1303);
    var _S1305 : vec2<f32> = _S1282 * _S1303;
    var _S1306 : vec2<f32> = vec2<f32>(0.0f);
    s_bwdProp_abs_0(_S1281, &(_S1306), _S1304);
    var _S1307 : vec2<f32> = _S1306 + _S1277 * _S1305;
    var s_diff_uv_star_prime_T_0 : vec2<f32> = vec2<f32>(4.7600293159484863f * _S1307[i32(1)] + -5.0375223159790039f * _S1307[i32(0)], 2.8740129470825195f * _S1307[i32(1)] + 2.5048563480377197f * - _S1307[i32(0)]);
    var _S1308 : vec2<f32> = vec2<f32>(m_2) * s_diff_uv_star_prime_T_0;
    var _S1309 : vec2<f32> = _S1274 * s_diff_uv_star_prime_T_0;
    var _S1310 : f32 = _S1309[i32(0)] + _S1309[i32(1)];
    var _S1311 : f32 = 0.0f;
    s_bwdProp_sin_0(_S1273, &(_S1311), _S1308[i32(1)]);
    var _S1312 : f32 = 0.0f;
    s_bwdProp_cos_0(_S1270, &(_S1312), _S1308[i32(0)]);
    var _S1313 : vec3<f32> = vec3<f32>(0.0f, 0.0f, _S1311 + _S1312);
    var _S1314 : vec3<f32>;
    if(_S1253)
    {
        var _S1315 : f32 = 0.0f;
        var _S1316 : f32 = 0.0f;
        s_bwdProp_pow0_0(_S1257, &(_S1315), &(_S1316), _S1310);
        var _S1317 : f32 = _S1315 / _S1254;
        var _S1318 : f32 = _S1256 * _S1317;
        var _S1319 : f32 = 15.93299388885498f * (_S1255 * - _S1317);
        var _S1320 : f32 = 0.0f;
        var _S1321 : f32 = 0.0f;
        s_bwdProp_pow0_0(_S1258, &(_S1320), &(_S1321), _S1319);
        var _S1322 : vec3<f32> = _S1313 + vec3<f32>(0.0f, _S1246.value0_94.value1_11 * _S1318, 0.0f);
        m_2 = _S1320 + _S1295;
        _S1314 = _S1322;
    }
    else
    {
        m_2 = _S1295;
        _S1314 = _S1313;
    }
    var _S1323 : f32 = 0.0f;
    var _S1324 : f32 = 0.0f;
    var _S1325 : f32 = 0.0f;
    s_bwdProp_clamp_0(_S1252, &(_S1323), &(_S1324), &(_S1325), m_2);
    (*_S1247) = _S1314 + vec3<f32>(_S1246.value0_94.value1_11 * _S1323, 0.0f, 0.0f);
    return;
}

fn s_fwd_ucs_jch_to_xyy_0( dpjch_2 : DiffPair_vectorx3Cfloatx2C3x3E_0,  l_white_6 : f32) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1326 : DiffPair_float_0 = DiffPair_float_0( dpjch_2.primal_0.x * l_white_6, dpjch_2.differential_0.x * l_white_6 );
    var _S1327 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S1328 : DiffPair_float_0 = DiffPair_float_0( 2.0988500118255615f, 0.0f );
    var _S1329 : DiffPair_float_0 = _d_clamp_1(_S1326, _S1327, _S1328);
    var m_3 : f32;
    var s_diff_m_0 : f32;
    if((_S1329.primal_0) != 0.0f)
    {
        var _S1330 : f32 = dpjch_2.primal_0.y * l_white_6;
        var _S1331 : DiffPair_float_0 = DiffPair_float_0( _S1329.primal_0, _S1329.differential_0 );
        var _S1332 : DiffPair_float_0 = DiffPair_float_0( 0.65239977836608887f, 0.0f );
        var _S1333 : DiffPair_float_0 = pow0_forward_0(_S1331, _S1332);
        var _S1334 : f32 = 15.93299388885498f * _S1333.primal_0;
        var _S1335 : DiffPair_float_0 = DiffPair_float_0( _S1330 / _S1334, (dpjch_2.differential_0.y * l_white_6 * _S1334 - _S1330 * (_S1333.differential_0 * 15.93299388885498f)) / (_S1334 * _S1334) );
        var _S1336 : DiffPair_float_0 = DiffPair_float_0( 0.83228504657745361f, 0.0f );
        var _S1337 : DiffPair_float_0 = pow0_forward_0(_S1335, _S1336);
        m_3 = _S1337.primal_0;
        s_diff_m_0 = _S1337.differential_0;
    }
    else
    {
        m_3 = 0.0f;
        s_diff_m_0 = 0.0f;
    }
    var _S1338 : DiffPair_float_0 = DiffPair_float_0( dpjch_2.primal_0.z, dpjch_2.differential_0.z );
    var _S1339 : DiffPair_float_0 = _d_cos_1(_S1338);
    var _S1340 : DiffPair_float_0 = _d_sin_1(_S1338);
    var _S1341 : vec2<f32> = vec2<f32>(_S1339.primal_0, _S1340.primal_0);
    var uv_star_prime_3 : vec2<f32> = vec2<f32>(m_3) * _S1341;
    var s_diff_uv_star_prime_0 : vec2<f32> = vec2<f32>(s_diff_m_0) * _S1341 + vec2<f32>(_S1339.differential_0, _S1340.differential_0) * vec2<f32>(m_3);
    var _S1342 : f32 = uv_star_prime_3.x;
    var _S1343 : f32 = s_diff_uv_star_prime_0.x;
    var _S1344 : f32 = uv_star_prime_3.y;
    var _S1345 : f32 = s_diff_uv_star_prime_0.y;
    var uv_star_6 : vec2<f32> = vec2<f32>(-5.0375223159790039f * _S1342 - 2.5048563480377197f * _S1344, 4.7600293159484863f * _S1342 + 2.8740129470825195f * _S1344);
    var s_diff_uv_star_1 : vec2<f32> = vec2<f32>(_S1343 * -5.0375223159790039f - _S1345 * 2.5048563480377197f, _S1343 * 4.7600293159484863f + _S1345 * 2.8740129470825195f);
    var _S1346 : vec2<f32> = (vec2<f32>(0) - vec2<f32>(1.4921735525131226f, 1.5248863697052002f));
    var _S1347 : vec2<f32> = _S1346 * uv_star_6;
    var _S1348 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( uv_star_6, s_diff_uv_star_1 );
    var _S1349 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_abs_vector_2(_S1348);
    var _S1350 : vec2<f32> = _S1349.primal_0 - vec2<f32>(1.3965622186660767f, 1.4513953924179077f);
    var uv_8 : vec2<f32> = _S1347 / _S1350;
    var s_diff_uv_1 : vec2<f32> = (((vec2<f32>(0) - vec2<f32>(0.0f, 0.0f)) * uv_star_6 + s_diff_uv_star_1 * _S1346) * _S1350 - _S1347 * _S1349.differential_0) / (_S1350 * _S1350);
    const _S1351 : vec3<f32> = vec3<f32>(0.16717147827148438f, -0.15095908939838409f, 0.94025474786758423f);
    const _S1352 : vec3<f32> = vec3<f32>(0.14129979908466339f, -0.15518505871295929f, 1.0f);
    var _S1353 : vec3<f32> = vec3<f32>(s_diff_uv_1.x) * _S1351 + vec3<f32>(s_diff_uv_1.y) * _S1352;
    var xyd_3 : vec3<f32> = _S1351 * vec3<f32>(uv_8.x) + _S1352 * vec3<f32>(uv_8.y) + vec3<f32>(-0.0080153131857514381f, -0.0084331240504980087f, -0.025632597506046295f);
    var _S1354 : vec2<f32> = xyd_3.xy;
    var _S1355 : DiffPair_float_0 = DiffPair_float_0( xyd_3.z, _S1353.z );
    var _S1356 : DiffPair_float_0 = s_fwd_away_from_flt_min_0(_S1355);
    var _S1357 : vec2<f32> = vec2<f32>(_S1356.primal_0);
    var xy_6 : vec2<f32> = _S1354 / _S1357;
    var s_diff_xy_1 : vec2<f32> = (_S1353.xy * _S1357 - _S1354 * vec2<f32>(_S1356.differential_0)) / vec2<f32>((_S1356.primal_0 * _S1356.primal_0));
    var _S1358 : DiffPair_float_0 = DiffPair_float_0( _S1329.primal_0, _S1329.differential_0 );
    var _S1359 : DiffPair_float_0 = s_fwd_ucs_l_star_to_y_0(_S1358);
    var _S1360 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(xy_6.x, xy_6.y, _S1359.primal_0), vec3<f32>(s_diff_xy_1.x, s_diff_xy_1.y, _S1359.differential_0) );
    return _S1360;
}

fn xyy_to_xyz_0( xyy_1 : vec3<f32>) -> vec3<f32>
{
    var _S1361 : f32 = xyy_1.y;
    if(_S1361 == 0.0f)
    {
        return vec3<f32>(0.0f);
    }
    var _S1362 : f32 = xyy_1.z;
    var _S1363 : f32 = xyy_1.x;
    return vec3<f32>(_S1362 * _S1363 / _S1361, _S1362, _S1362 * (1.0f - _S1363 - _S1361) / _S1361);
}

struct Tuple_45
{
     value0_95 : vec3<f32>,
};

fn s_apply_xyy_to_xyz_0( _S1364 : vec3<f32>) -> Tuple_45
{
    var _S1365 : f32 = _S1364.y;
    var _S1366 : bool = _S1365 == 0.0f;
    var _S1367 : vec3<f32>;
    if(_S1366)
    {
        _S1367 = vec3<f32>(0.0f);
    }
    var _S1368 : bool = !_S1366;
    if(_S1368)
    {
        var _S1369 : f32 = _S1364.z;
        var _S1370 : f32 = _S1364.x;
        _S1367 = vec3<f32>(_S1369 * _S1370 / _S1365, _S1369, _S1369 * (1.0f - _S1370 - _S1365) / _S1365);
    }
    var _S1371 : Tuple_45;
    _S1371.value0_95 = _S1367;
    return _S1371;
}

struct s_paramCtx_s_bwdCallableCtx_xyy_to_xyz_0
{
     value0_96 : vec3<f32>,
};

struct s_bwdCallableCtx_xyy_to_xyz_0
{
     value0_97 : s_paramCtx_s_bwdCallableCtx_xyy_to_xyz_0,
};

fn s_bwdProp_xyy_to_xyz_0( _S1372 : s_bwdCallableCtx_xyy_to_xyz_0,  _S1373 : ptr<function, vec3<f32>>,  _S1374 : vec3<f32>)
{
    var _S1375 : f32 = _S1372.value0_97.value0_96.y;
    var _S1376 : bool = !(_S1375 == 0.0f);
    var _S1377 : f32;
    var _S1378 : f32;
    var _S1379 : f32;
    var _S1380 : f32;
    var _S1381 : f32;
    var _S1382 : f32;
    if(_S1376)
    {
        var _S1383 : f32 = _S1372.value0_97.value0_96.z;
        var _S1384 : f32 = _S1372.value0_97.value0_96.x;
        var _S1385 : f32 = _S1383 * _S1384;
        var _S1386 : f32 = 1.0f - _S1384 - _S1375;
        var _S1387 : f32 = _S1383 * _S1386;
        _S1377 = _S1375 * _S1375;
        _S1378 = _S1387;
        _S1379 = _S1383;
        _S1380 = _S1386;
        _S1381 = _S1385;
        _S1382 = _S1384;
    }
    else
    {
        _S1377 = 0.0f;
        _S1378 = 0.0f;
        _S1379 = 0.0f;
        _S1380 = 0.0f;
        _S1381 = 0.0f;
        _S1382 = 0.0f;
    }
    var _S1388 : vec3<f32> = vec3<f32>(0.0f);
    var _S1389 : vec3<f32>;
    if(_S1376)
    {
        var _S1390 : f32 = _S1374[i32(2)] / _S1377;
        var _S1391 : f32 = _S1375 * _S1390;
        var _S1392 : f32 = - (_S1379 * _S1391);
        var _S1393 : f32 = _S1374[i32(0)] / _S1377;
        var _S1394 : f32 = _S1375 * _S1393;
        var _S1395 : vec3<f32> = vec3<f32>(_S1392 + _S1379 * _S1394, 0.0f, _S1374[i32(1)] + _S1380 * _S1391 + _S1382 * _S1394);
        _S1377 = _S1378 * - _S1390 + _S1392 + _S1381 * - _S1393;
        _S1389 = _S1395;
    }
    else
    {
        _S1377 = 0.0f;
        _S1389 = _S1388;
    }
    (*_S1373) = _S1389 + vec3<f32>(0.0f, _S1377, 0.0f);
    return;
}

fn s_fwd_xyy_to_xyz_0( dpxyy_1 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1396 : f32 = dpxyy_1.primal_0.y;
    var _S1397 : f32 = dpxyy_1.differential_0.y;
    if(_S1396 == 0.0f)
    {
        var _S1398 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0f), vec3<f32>(0.0f) );
        return _S1398;
    }
    var _S1399 : f32 = dpxyy_1.primal_0.z;
    var _S1400 : f32 = dpxyy_1.differential_0.z;
    var _S1401 : f32 = dpxyy_1.primal_0.x;
    var _S1402 : f32 = dpxyy_1.differential_0.x;
    var _S1403 : f32 = _S1399 * _S1401;
    var _S1404 : f32 = _S1396 * _S1396;
    var _S1405 : f32 = 1.0f - _S1401 - _S1396;
    var _S1406 : f32 = _S1399 * _S1405;
    var _S1407 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S1403 / _S1396, _S1399, _S1406 / _S1396), vec3<f32>(((_S1400 * _S1401 + _S1402 * _S1399) * _S1396 - _S1403 * _S1397) / _S1404, _S1400, ((_S1400 * _S1405 + (0.0f - _S1402 - _S1397) * _S1399) * _S1396 - _S1406 * _S1397) / _S1404) );
    return _S1407;
}

struct s_paramCtx_s_bwdCallableCtx_ucs_saturation_0
{
     value0_98 : vec3<f32>,
     value1_12 : vec3<f32>,
     value2_2 : ColorBalanceParams_0,
     value3_1 : Grading_0,
};

struct s_minCtx_s_bwdCallableCtx_ucs_saturation_0
{
     value0_99 : f32,
     value1_13 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0,
};

struct s_bwdCallableCtx_ucs_saturation_0
{
     value0_100 : s_paramCtx_s_bwdCallableCtx_ucs_saturation_0,
     value1_14 : s_minCtx_s_bwdCallableCtx_ucs_saturation_0,
};

fn s_bwdProp_ucs_saturation_0( _S1408 : s_bwdCallableCtx_ucs_saturation_0,  _S1409 : ptr<function, vec3<f32>>,  _S1410 : ptr<function, vec3<f32>>,  _S1411 : ptr<function, Grading_0>,  _S1412 : vec3<f32>)
{
    var _S1413 : Tuple_34 = s_apply_d65_xyz_to_xyy_0(_S1408.value0_100.value0_98);
    var _S1414 : s_paramCtx_s_bwdCallableCtx_d65_xyz_to_xyy_0;
    _S1414.value0_63 = _S1408.value0_100.value0_98;
    var _S1415 : s_bwdCallableCtx_d65_xyz_to_xyy_0 = s_bwdCallableCtx_d65_xyz_to_xyy_0( _S1414 );
    var _S1416 : Tuple_38 = s_apply_xyy_to_ucs_jch_0(_S1413.value0_62, _S1408.value0_100.value2_2.l_white_0);
    var _S1417 : s_paramCtx_s_bwdCallableCtx_xyy_to_ucs_jch_0;
    _S1417.value0_75 = _S1413.value0_62;
    _S1417.value1_10 = _S1408.value0_100.value2_2.l_white_0;
    var _S1418 : s_bwdCallableCtx_xyy_to_ucs_jch_0 = s_bwdCallableCtx_xyy_to_ucs_jch_0( _S1417 );
    var _S1419 : Tuple_39 = s_apply_ucs_jch_to_hcb_0(_S1416.value0_74);
    var _S1420 : s_paramCtx_s_bwdCallableCtx_ucs_jch_to_hcb_0;
    _S1420.value0_78 = _S1416.value0_74;
    var _S1421 : s_bwdCallableCtx_ucs_jch_to_hcb_0 = s_bwdCallableCtx_ucs_jch_to_hcb_0( _S1420 );
    var _S1422 : f32 = _S1419.value0_77.y;
    var _S1423 : f32 = _S1419.value0_77.z;
    var _S1424 : f32 = _S1422 * _S1422 + _S1423 * _S1423;
    var _S1425 : Tuple_3 = s_apply_sqrt_0(_S1424);
    var _S1426 : s_bwdCallableCtx_sqrt_0;
    _S1426._S24 = _S1424;
    var _S1427 : s_bwdCallableCtx_sqrt_0 = _S1426;
    var _S1428 : bool = ((_S1425.value0_3) > 0.0f);
    var sin_t_0 : f32;
    var cos_t_0 : f32;
    var _S1429 : f32;
    if(_S1428)
    {
        var _S1430 : f32 = _S1425.value0_3 * _S1425.value0_3;
        var _S1431 : f32 = _S1423 / _S1425.value0_3;
        sin_t_0 = _S1422 / _S1425.value0_3;
        cos_t_0 = _S1431;
        _S1429 = _S1430;
    }
    else
    {
        sin_t_0 = 0.0f;
        cos_t_0 = 0.0f;
        _S1429 = 0.0f;
    }
    var _S1432 : Tuple_16 = s_apply_max_2(1.00000000362749373e-15f, _S1422);
    var _S1433 : s_bwdCallableCtx_max_2;
    _S1433._S111 = 1.00000000362749373e-15f;
    _S1433._S112 = _S1422;
    var _S1434 : s_bwdCallableCtx_max_2 = _S1433;
    var w_0 : f32 = sin_t_0 * _S1422 + cos_t_0 * _S1423;
    var _S1435 : f32 = 1.0f + _S1408.value0_100.value3_1.saturation_global_1;
    var _S1436 : vec3<f32> = _S1408.value0_100.value2_2.saturation_0.xyz;
    var _S1437 : Tuple_17 = s_apply_dot_1(_S1408.value0_100.value1_12, _S1436);
    var _S1438 : s_bwdCallableCtx_dot_1;
    _S1438._S116 = _S1408.value0_100.value1_12;
    _S1438._S117 = _S1436;
    var _S1439 : s_bwdCallableCtx_dot_1 = _S1438;
    var _S1440 : f32 = _S1435 + _S1437.value0_19;
    var _S1441 : Tuple_16 = s_apply_max_2(_S1440, 0.0f);
    var _S1442 : s_bwdCallableCtx_max_2;
    _S1442._S111 = _S1440;
    _S1442._S112 = 0.0f;
    var _S1443 : s_bwdCallableCtx_max_2 = _S1442;
    var _S1444 : f32 = 1.0f + _S1408.value0_100.value3_1.brilliance_global_1;
    var _S1445 : vec3<f32> = _S1408.value0_100.value2_2.brilliance_0.xyz;
    var _S1446 : Tuple_17 = s_apply_dot_1(_S1408.value0_100.value1_12, _S1445);
    var _S1447 : s_bwdCallableCtx_dot_1;
    _S1447._S116 = _S1408.value0_100.value1_12;
    _S1447._S117 = _S1445;
    var _S1448 : s_bwdCallableCtx_dot_1 = _S1447;
    var _S1449 : f32 = _S1444 + _S1446.value0_19;
    var _S1450 : Tuple_16 = s_apply_max_2(_S1449, 0.0f);
    var _S1451 : s_bwdCallableCtx_max_2;
    _S1451._S111 = _S1449;
    _S1451._S112 = 0.0f;
    var _S1452 : s_bwdCallableCtx_max_2 = _S1451;
    var _S1453 : f32 = _S1432.value0_18 * _S1432.value0_18;
    var _S1454 : f32 = w_0 * w_0;
    var _S1455 : f32 = _S1453 + _S1454;
    var _S1456 : Tuple_3 = s_apply_sqrt_0(_S1455);
    var _S1457 : s_bwdCallableCtx_sqrt_0;
    _S1457._S24 = _S1455;
    var _S1458 : s_bwdCallableCtx_sqrt_0 = _S1457;
    var max_a_0 : f32 = _S1456.value0_3 / _S1432.value0_18;
    var _S1459 : f32 = 0.5f * max_a_0;
    var _S1460 : Tuple_31 = s_apply_soft_clip_0(_S1441.value0_18, _S1459, max_a_0);
    var _S1461 : s_paramCtx_s_bwdCallableCtx_soft_clip_0;
    _S1461.value0_51 = _S1441.value0_18;
    _S1461.value1_6 = _S1459;
    _S1461.value2_0 = max_a_0;
    var _S1462 : s_bwdCallableCtx_soft_clip_0 = s_bwdCallableCtx_soft_clip_0( _S1461 );
    var _S1463 : f32 = _S1460.value0_50 - 1.0f;
    var p_prime_0 : f32 = _S1463 * _S1432.value0_18;
    var _S1464 : f32 = 1.0f - _S1460.value0_50 * _S1460.value0_50;
    var _S1465 : f32 = _S1453 * _S1464 + _S1454;
    var _S1466 : Tuple_16 = s_apply_max_2(_S1465, 0.0f);
    var _S1467 : s_bwdCallableCtx_max_2;
    _S1467._S111 = _S1465;
    _S1467._S112 = 0.0f;
    var _S1468 : s_bwdCallableCtx_max_2 = _S1467;
    var _S1469 : Tuple_3 = s_apply_sqrt_0(_S1466.value0_18);
    var _S1470 : s_bwdCallableCtx_sqrt_0;
    _S1470._S24 = _S1466.value0_18;
    var _S1471 : s_bwdCallableCtx_sqrt_0 = _S1470;
    var w_prime_0 : f32 = _S1469.value0_3 * _S1450.value0_18;
    var _S1472 : f32 = cos_t_0 * p_prime_0 + sin_t_0 * w_prime_0;
    var _S1473 : Tuple_16 = s_apply_max_2(_S1472, 0.0f);
    var _S1474 : s_bwdCallableCtx_max_2;
    _S1474._S111 = _S1472;
    _S1474._S112 = 0.0f;
    var _S1475 : s_bwdCallableCtx_max_2 = _S1474;
    var _S1476 : vec3<f32> = _S1419.value0_77;
    _S1476[i32(1)] = _S1473.value0_18;
    var _S1477 : f32 = - sin_t_0;
    var _S1478 : f32 = _S1477 * p_prime_0 + cos_t_0 * w_prime_0;
    var _S1479 : Tuple_16 = s_apply_max_2(_S1478, 0.0f);
    var _S1480 : s_bwdCallableCtx_max_2;
    _S1480._S111 = _S1478;
    _S1480._S112 = 0.0f;
    var _S1481 : s_bwdCallableCtx_max_2 = _S1480;
    _S1476[i32(2)] = _S1479.value0_18;
    var _S1482 : Tuple_40 = s_apply_ucs_hcb_to_jch_0(_S1476);
    var _S1483 : s_paramCtx_s_bwdCallableCtx_ucs_hcb_to_jch_0;
    _S1483.value0_81 = _S1476;
    var _S1484 : s_bwdCallableCtx_ucs_hcb_to_jch_0 = s_bwdCallableCtx_ucs_hcb_to_jch_0( _S1483 );
    var _S1485 : f32 = _S1482.value0_80.z;
    var _S1486 : s_bwdCallableCtx_lookup_gamut_0 = s_bwdCallableCtx_lookup_gamut_0( _S1408.value1_14.value1_13 );
    var _S1487 : f32 = _S1482.value0_80.x;
    var _S1488 : f32 = _S1487 * _S1408.value0_100.value2_2.l_white_0;
    var _S1489 : Tuple_19 = s_apply_pow0_0(_S1488, 0.65239977836608887f);
    var _S1490 : s_bwdCallableCtx_pow0_0;
    _S1490._S122 = _S1488;
    _S1490._S123 = 0.65239977836608887f;
    var _S1491 : s_bwdCallableCtx_pow0_0 = _S1490;
    var _S1492 : f32 = 15.93299388885498f * _S1489.value0_21;
    var _S1493 : Tuple_19 = s_apply_pow0_0(_S1408.value1_14.value0_99, 0.60075569152832031f);
    var _S1494 : s_bwdCallableCtx_pow0_0;
    _S1494._S122 = _S1408.value1_14.value0_99;
    _S1494._S123 = 0.60075569152832031f;
    var _S1495 : s_bwdCallableCtx_pow0_0 = _S1494;
    var _S1496 : vec3<f32> = vec3<f32>(_S1487, _S1492 * _S1493.value0_21 / _S1408.value0_100.value2_2.l_white_0, _S1485);
    var _S1497 : Tuple_41 = s_apply_ucs_jch_to_hsb_0(_S1496);
    var _S1498 : s_paramCtx_s_bwdCallableCtx_ucs_jch_to_hsb_0;
    _S1498.value0_84 = _S1496;
    var _S1499 : s_bwdCallableCtx_ucs_jch_to_hsb_0 = s_bwdCallableCtx_ucs_jch_to_hsb_0( _S1498 );
    var _S1500 : f32 = _S1476.z;
    var _S1501 : bool = (_S1500 > 0.0f);
    var saturation_2 : f32;
    var _S1502 : f32;
    var _S1503 : f32;
    if(_S1501)
    {
        var _S1504 : f32 = _S1476.y;
        var _S1505 : f32 = _S1500 * _S1500;
        saturation_2 = _S1504 / _S1500;
        _S1502 = _S1505;
        _S1503 = _S1504;
    }
    else
    {
        saturation_2 = 0.0f;
        _S1502 = 0.0f;
        _S1503 = 0.0f;
    }
    var _S1506 : f32 = _S1497.value0_83.y;
    var _S1507 : f32 = 0.80000001192092896f * _S1506;
    var _S1508 : Tuple_31 = s_apply_soft_clip_0(saturation_2, _S1507, _S1506);
    var _S1509 : s_paramCtx_s_bwdCallableCtx_soft_clip_0;
    _S1509.value0_51 = saturation_2;
    _S1509.value1_6 = _S1507;
    _S1509.value2_0 = _S1506;
    var _S1510 : s_bwdCallableCtx_soft_clip_0 = s_bwdCallableCtx_soft_clip_0( _S1509 );
    var _S1511 : vec3<f32> = vec3<f32>(_S1476.x, _S1508.value0_50, _S1500);
    var _S1512 : Tuple_42 = s_apply_ucs_hsb_to_jch_0(_S1511);
    var _S1513 : s_paramCtx_s_bwdCallableCtx_ucs_hsb_to_jch_0;
    _S1513.value0_87 = _S1511;
    var _S1514 : s_bwdCallableCtx_ucs_hsb_to_jch_0 = s_bwdCallableCtx_ucs_hsb_to_jch_0( _S1513 );
    var _S1515 : Tuple_44 = s_apply_ucs_jch_to_xyy_0(_S1512.value0_86, _S1408.value0_100.value2_2.l_white_0);
    var _S1516 : s_paramCtx_s_bwdCallableCtx_ucs_jch_to_xyy_0;
    _S1516.value0_93 = _S1512.value0_86;
    _S1516.value1_11 = _S1408.value0_100.value2_2.l_white_0;
    var _S1517 : s_bwdCallableCtx_ucs_jch_to_xyy_0 = s_bwdCallableCtx_ucs_jch_to_xyy_0( _S1516 );
    var _S1518 : s_paramCtx_s_bwdCallableCtx_xyy_to_xyz_0;
    _S1518.value0_96 = _S1515.value0_92;
    var _S1519 : s_bwdCallableCtx_xyy_to_xyz_0 = s_bwdCallableCtx_xyy_to_xyz_0( _S1518 );
    var _S1520 : Grading_0 = Grading_x24_syn_dzero_0();
    var _S1521 : vec3<f32> = vec3<f32>(0.0f);
    var _S1522 : vec3<f32> = _S1521;
    s_bwdProp_xyy_to_xyz_0(_S1519, &(_S1522), _S1412);
    var _S1523 : vec3<f32> = _S1521;
    s_bwdProp_ucs_jch_to_xyy_0(_S1517, &(_S1523), _S1522);
    var _S1524 : vec3<f32> = _S1521;
    s_bwdProp_ucs_hsb_to_jch_0(_S1514, &(_S1524), _S1523);
    var _S1525 : vec3<f32> = _S1524;
    var _S1526 : f32 = 0.0f;
    var _S1527 : f32 = 0.0f;
    var _S1528 : f32 = 0.0f;
    s_bwdProp_soft_clip_0(_S1510, &(_S1526), &(_S1527), &(_S1528), _S1524[i32(1)]);
    var _S1529 : f32 = _S1526;
    var _S1530 : vec3<f32> = vec3<f32>(_S1524[i32(0)], 0.0f, 0.0f);
    var _S1531 : vec3<f32> = vec3<f32>(0.0f, _S1528 + 0.80000001192092896f * _S1527, 0.0f);
    if(_S1501)
    {
        var _S1532 : f32 = _S1529 / _S1502;
        var _S1533 : vec3<f32> = _S1530 + vec3<f32>(0.0f, _S1500 * _S1532, 0.0f);
        saturation_2 = _S1503 * - _S1532 + _S1525[i32(2)];
        _S1476 = _S1533;
    }
    else
    {
        saturation_2 = _S1525[i32(2)];
        _S1476 = _S1530;
    }
    var _S1534 : vec3<f32> = _S1521;
    s_bwdProp_ucs_jch_to_hsb_0(_S1499, &(_S1534), _S1531);
    var _S1535 : f32 = _S1534[i32(1)] / _S1408.value0_100.value2_2.l_white_0;
    var _S1536 : f32 = _S1492 * _S1535;
    var _S1537 : f32 = _S1493.value0_21 * _S1535;
    var _S1538 : f32 = 0.0f;
    var _S1539 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1495, &(_S1538), &(_S1539), _S1536);
    var _S1540 : f32 = 15.93299388885498f * _S1537;
    var _S1541 : f32 = 0.0f;
    var _S1542 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S1491, &(_S1541), &(_S1542), _S1540);
    var _S1543 : f32 = _S1534[i32(0)] + _S1408.value0_100.value2_2.l_white_0 * _S1541;
    var _S1544 : f32 = 0.0f;
    s_bwdProp_lookup_gamut_0(_S1486, &(_S1544), _S1538);
    var _S1545 : vec3<f32> = vec3<f32>(_S1543, 0.0f, _S1534[i32(2)] + _S1544);
    var _S1546 : vec3<f32> = _S1521;
    s_bwdProp_ucs_hcb_to_jch_0(_S1484, &(_S1546), _S1545);
    var _S1547 : vec3<f32> = _S1546 + _S1476 + vec3<f32>(0.0f, 0.0f, saturation_2);
    _S1476 = _S1547;
    _S1476[i32(2)] = 0.0f;
    var _S1548 : f32 = 0.0f;
    var _S1549 : f32 = 0.0f;
    s_bwdProp_max_2(_S1481, &(_S1548), &(_S1549), _S1547[i32(2)]);
    var _S1550 : f32 = cos_t_0 * _S1548;
    var _S1551 : f32 = w_prime_0 * _S1548;
    var _S1552 : f32 = _S1477 * _S1548;
    var _S1553 : f32 = - (p_prime_0 * _S1548);
    _S1476[i32(1)] = 0.0f;
    var _S1554 : f32 = 0.0f;
    var _S1555 : f32 = 0.0f;
    s_bwdProp_max_2(_S1475, &(_S1554), &(_S1555), _S1547[i32(1)]);
    var _S1556 : f32 = w_prime_0 * _S1554;
    var _S1557 : f32 = cos_t_0 * _S1554;
    var _S1558 : f32 = p_prime_0 * _S1554;
    var _S1559 : f32 = _S1550 + sin_t_0 * _S1554;
    var _S1560 : f32 = _S1469.value0_3 * _S1559;
    var _S1561 : f32 = _S1450.value0_18 * _S1559;
    var _S1562 : f32 = 0.0f;
    s_bwdProp_sqrt_0(_S1471, &(_S1562), _S1561);
    var _S1563 : f32 = 0.0f;
    var _S1564 : f32 = 0.0f;
    s_bwdProp_max_2(_S1468, &(_S1563), &(_S1564), _S1562);
    var _S1565 : f32 = _S1464 * _S1563;
    var _S1566 : f32 = _S1460.value0_50 * - (_S1453 * _S1563);
    var _S1567 : f32 = _S1552 + _S1557;
    var _S1568 : f32 = _S1463 * _S1567;
    var _S1569 : f32 = _S1566 + _S1566 + _S1432.value0_18 * _S1567;
    var _S1570 : f32 = 0.0f;
    var _S1571 : f32 = 0.0f;
    var _S1572 : f32 = 0.0f;
    s_bwdProp_soft_clip_0(_S1462, &(_S1570), &(_S1571), &(_S1572), _S1569);
    var _S1573 : f32 = (_S1572 + 0.5f * _S1571) / _S1453;
    var _S1574 : f32 = _S1456.value0_3 * - _S1573;
    var _S1575 : f32 = _S1432.value0_18 * _S1573;
    var _S1576 : f32 = 0.0f;
    s_bwdProp_sqrt_0(_S1458, &(_S1576), _S1575);
    var _S1577 : f32 = w_0 * (_S1563 + _S1576);
    var _S1578 : f32 = _S1432.value0_18 * (_S1565 + _S1576);
    var _S1579 : f32 = 0.0f;
    var _S1580 : f32 = 0.0f;
    s_bwdProp_max_2(_S1452, &(_S1579), &(_S1580), _S1560);
    var _S1581 : vec3<f32> = _S1521;
    var _S1582 : vec3<f32> = _S1521;
    s_bwdProp_dot_1(_S1448, &(_S1581), &(_S1582), _S1579);
    var _S1583 : f32 = 0.0f;
    var _S1584 : f32 = 0.0f;
    s_bwdProp_max_2(_S1443, &(_S1583), &(_S1584), _S1570);
    var _S1585 : vec3<f32> = _S1521;
    var _S1586 : vec3<f32> = _S1521;
    s_bwdProp_dot_1(_S1439, &(_S1585), &(_S1586), _S1583);
    var _S1587 : f32 = _S1577 + _S1577;
    var _S1588 : f32 = cos_t_0 * _S1587;
    var _S1589 : f32 = _S1423 * _S1587;
    var _S1590 : f32 = sin_t_0 * _S1587;
    var _S1591 : f32 = _S1422 * _S1587;
    var _S1592 : f32 = _S1568 + _S1574 + _S1578 + _S1578;
    var _S1593 : f32 = 0.0f;
    var _S1594 : f32 = 0.0f;
    s_bwdProp_max_2(_S1434, &(_S1593), &(_S1594), _S1592);
    var _S1595 : f32 = _S1553 + _S1556 + _S1591;
    var _S1596 : f32 = _S1551 + _S1558 + _S1589;
    var _S1597 : Grading_0 = _S1520;
    _S1597.brilliance_global_1 = _S1579;
    _S1597.saturation_global_1 = _S1583;
    var _S1598 : Grading_0 = Grading_x24_syn_dadd_0(_S1520, _S1597);
    var _S1599 : f32 = _S1590 + _S1594;
    var _S1600 : vec3<f32> = _S1581 + _S1585;
    if(_S1428)
    {
        var _S1601 : f32 = _S1596 / _S1429;
        var _S1602 : f32 = _S1595 / _S1429;
        var _S1603 : f32 = _S1425.value0_3 * _S1601 + _S1588;
        var _S1604 : f32 = _S1425.value0_3 * _S1602 + _S1599;
        sin_t_0 = _S1423 * - _S1601 + _S1422 * - _S1602;
        cos_t_0 = _S1603;
        _S1429 = _S1604;
    }
    else
    {
        sin_t_0 = 0.0f;
        cos_t_0 = _S1588;
        _S1429 = _S1599;
    }
    var _S1605 : f32 = 0.0f;
    s_bwdProp_sqrt_0(_S1427, &(_S1605), sin_t_0);
    var _S1606 : f32 = _S1423 * _S1605;
    var _S1607 : f32 = _S1422 * _S1605;
    var _S1608 : vec3<f32> = _S1476 + vec3<f32>(0.0f, _S1607 + _S1607 + _S1429, _S1606 + _S1606 + cos_t_0);
    var _S1609 : vec3<f32> = _S1521;
    s_bwdProp_ucs_jch_to_hcb_0(_S1421, &(_S1609), _S1608);
    var _S1610 : vec3<f32> = _S1521;
    s_bwdProp_xyy_to_ucs_jch_0(_S1418, &(_S1610), _S1609);
    var _S1611 : vec3<f32> = _S1521;
    s_bwdProp_d65_xyz_to_xyy_0(_S1415, &(_S1611), _S1610);
    (*_S1409) = _S1611;
    (*_S1410) = _S1600;
    (*_S1411) = _S1598;
    return;
}

struct s_paramCtx_s_bwdCallableCtx_color_balance_0
{
     value0_101 : vec3<f32>,
     value1_15 : ColorBalanceParams_0,
     value2_3 : Grading_0,
};

struct s_minCtx_s_bwdCallableCtx_color_balance_0
{
     value0_102 : vec3<f32>,
     value1_16 : s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0,
     value2_4 : vec3<f32>,
     value3_2 : s_minCtx_s_bwdCallableCtx_ucs_saturation_0,
};

struct s_bwdCallableCtx_color_balance_0
{
     value0_103 : s_paramCtx_s_bwdCallableCtx_color_balance_0,
     value1_17 : s_minCtx_s_bwdCallableCtx_color_balance_0,
};

fn s_bwdProp_color_balance_0( _S1612 : s_bwdCallableCtx_color_balance_0,  _S1613 : ptr<function, Grading_0>,  _S1614 : vec3<f32>)
{
    var _S1615 : vec3<f32> = vec3<f32>(0.0f);
    var _S1616 : vec4<f32> = vec4<f32>(0.0f);
    var _S1617 : ColorBalanceParams_0 = ColorBalanceParams_0( _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, _S1616, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, u32(0), _S1616, _S1616, _S1616, u32(0), u32(0), u32(0), u32(0) );
    var _S1618 : Grading_0 = Grading_0( 0.0f, 0.0f, 0.0f, 0.0f );
    var _S1619 : s_paramCtx_s_bwdCallableCtx_jzazbz_saturation_0 = s_paramCtx_s_bwdCallableCtx_jzazbz_saturation_0( _S1615, _S1615, _S1617, _S1618 );
    var _S1620 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0 = s_minCtx_s_bwdCallableCtx_lookup_gamut_0( 0.0f, 0.0f );
    var _S1621 : s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0 = s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0( 0.0f, _S1620 );
    var _S1622 : s_paramCtx_s_bwdCallableCtx_ucs_saturation_0 = s_paramCtx_s_bwdCallableCtx_ucs_saturation_0( _S1615, _S1615, _S1617, _S1618 );
    var _S1623 : s_minCtx_s_bwdCallableCtx_ucs_saturation_0 = s_minCtx_s_bwdCallableCtx_ucs_saturation_0( 0.0f, _S1620 );
    var output_matrix_0 : mat3x3<f32> = mat3x3<f32>(_S1612.value0_103.value1_15.output_r0_0.xyz, _S1612.value0_103.value1_15.output_r1_0.xyz, _S1612.value0_103.value1_15.output_r2_0.xyz);
    var _S1624 : vec4<f32> = input_ych_0(_S1612.value0_103.value0_101, _S1612.value0_103.value1_15);
    var _S1625 : f32 = _S1624.x;
    var _S1626 : Tuple_22 = s_apply_opacity_masks_0(s_apply_pow0_0(_S1625, 0.41012057662010193f).value0_21, _S1612.value0_103.value1_15);
    var _S1627 : f32 = _S1624.y;
    var _S1628 : f32 = _S1624.z;
    var _S1629 : f32 = _S1624.w;
    var ych_3 : vec4<f32> = vec4<f32>(_S1625, _S1627, _S1612.value0_103.value1_15.hue_cos_0 * _S1628 - _S1612.value0_103.value1_15.hue_sin_0 * _S1629, _S1612.value0_103.value1_15.hue_sin_0 * _S1628 + _S1612.value0_103.value1_15.hue_cos_0 * _S1629);
    var vibrance_1 : f32;
    if((_S1612.value0_103.value1_15.vibrance_0) != 0.0f)
    {
        vibrance_1 = _S1612.value0_103.value1_15.vibrance_0 * (1.0f - s_apply_pow0_0(_S1627, s_apply_abs_2(_S1612.value0_103.value1_15.vibrance_0).value0_20).value0_21);
    }
    else
    {
        vibrance_1 = 0.0f;
    }
    var chroma_factor_0 : f32 = 1.0f + _S1612.value0_103.value2_3.chroma_global_1 + s_apply_dot_1(_S1626.value0_26, _S1612.value0_103.value1_15.chroma_0.xyz).value0_19 + vibrance_1;
    var _S1630 : Tuple_16 = s_apply_max_2(chroma_factor_0, 0.0f);
    var _S1631 : s_bwdCallableCtx_max_2;
    _S1631._S111 = chroma_factor_0;
    _S1631._S112 = 0.0f;
    var _S1632 : s_bwdCallableCtx_max_2 = _S1631;
    var _S1633 : f32 = _S1627 * _S1630.value0_18;
    var _S1634 : vec4<f32> = ych_3;
    _S1634[i32(1)] = _S1633;
    var _S1635 : Tuple_24 = s_apply_gamut_check_yrg_0(_S1634);
    var _S1636 : s_paramCtx_s_bwdCallableCtx_gamut_check_yrg_0;
    _S1636.value0_31 = _S1634;
    var _S1637 : s_bwdCallableCtx_gamut_check_yrg_0 = s_bwdCallableCtx_gamut_check_yrg_0( _S1636 );
    var _S1638 : Tuple_23 = s_apply_ych_to_yrg_0(_S1635.value0_30);
    var _S1639 : s_paramCtx_s_bwdCallableCtx_ych_to_yrg_0;
    _S1639.value0_28 = _S1635.value0_30;
    var _S1640 : s_bwdCallableCtx_ych_to_yrg_0 = s_bwdCallableCtx_ych_to_yrg_0( _S1639 );
    var _S1641 : Tuple_25 = s_apply_yrg_to_lms_0(_S1638.value0_27);
    var _S1642 : s_paramCtx_s_bwdCallableCtx_yrg_to_lms_0;
    _S1642.value0_34 = _S1638.value0_27;
    var _S1643 : s_bwdCallableCtx_yrg_to_lms_0 = s_bwdCallableCtx_yrg_to_lms_0( _S1642 );
    var _S1644 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f), _S1641.value0_33);
    var _S1645 : s_bwdCallableCtx_mul_0;
    _S1645._S103 = mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f);
    _S1645._S104 = _S1641.value0_33;
    var _S1646 : s_bwdCallableCtx_mul_0 = _S1645;
    var _S1647 : f32 = _S1626.value0_26.z;
    var _S1648 : f32 = _S1626.value0_26.x;
    var _S1649 : vec3<f32> = vec3<f32>((1.0f - _S1647)) * (vec3<f32>((1.0f - _S1648)) + vec3<f32>(_S1648) * _S1612.value0_103.value1_15.shadows_0.xyz) + vec3<f32>(_S1647) * _S1612.value0_103.value1_15.highlights_0.xyz;
    var rgb_1 : vec3<f32> = (_S1644.value0_17 + _S1612.value0_103.value1_15.global_0.xyz) * _S1649;
    if(((rgb_1.x) < 0.0f))
    {
        vibrance_1 = -1.0f;
    }
    else
    {
        vibrance_1 = 1.0f;
    }
    var _S1650 : f32;
    if(((rgb_1.y) < 0.0f))
    {
        _S1650 = -1.0f;
    }
    else
    {
        _S1650 = 1.0f;
    }
    var _S1651 : f32;
    if(((rgb_1.z) < 0.0f))
    {
        _S1651 = -1.0f;
    }
    else
    {
        _S1651 = 1.0f;
    }
    var sign_0 : vec3<f32> = vec3<f32>(vibrance_1, _S1650, _S1651);
    var _S1652 : Tuple_14 = s_apply_abs_1(rgb_1);
    var _S1653 : s_bwdCallableCtx_abs_1;
    _S1653._S98 = rgb_1;
    var _S1654 : s_bwdCallableCtx_abs_1 = _S1653;
    var _S1655 : vec3<f32> = vec3<f32>(_S1612.value0_103.value1_15.white_fulcrum_0);
    var _S1656 : vec3<f32> = _S1652.value0_16 / _S1655;
    var _S1657 : vec3<f32> = _S1612.value0_103.value1_15.midtones_0.xyz;
    var _S1658 : Tuple_27 = s_apply_bounded_pow_1(_S1656, _S1657);
    var _S1659 : s_paramCtx_s_bwdCallableCtx_bounded_pow_1;
    _S1659.value0_40 = _S1656;
    _S1659.value1_1 = _S1657;
    var _S1660 : s_bwdCallableCtx_bounded_pow_1 = s_bwdCallableCtx_bounded_pow_1( _S1659 );
    var rgb_2 : vec3<f32> = sign_0 * _S1658.value0_39 * _S1655;
    var _S1661 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f), rgb_2);
    var _S1662 : s_bwdCallableCtx_mul_0;
    _S1662._S103 = mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f);
    _S1662._S104 = rgb_2;
    var _S1663 : s_bwdCallableCtx_mul_0 = _S1662;
    var _S1664 : Tuple_20 = s_apply_lms_to_yrg_0(_S1661.value0_17);
    var _S1665 : s_paramCtx_s_bwdCallableCtx_lms_to_yrg_0;
    _S1665.value0_23 = _S1661.value0_17;
    var _S1666 : s_bwdCallableCtx_lms_to_yrg_0 = s_bwdCallableCtx_lms_to_yrg_0( _S1665 );
    var _S1667 : f32 = _S1664.value0_22.x / _S1612.value0_103.value1_15.white_fulcrum_0;
    var _S1668 : Tuple_16 = s_apply_max_2(_S1667, 0.0f);
    var _S1669 : s_bwdCallableCtx_max_2;
    _S1669._S111 = _S1667;
    _S1669._S112 = 0.0f;
    var _S1670 : s_bwdCallableCtx_max_2 = _S1669;
    var _S1671 : Tuple_26 = s_apply_bounded_pow_0(_S1668.value0_18, _S1612.value0_103.value1_15.midtones_y_0);
    var _S1672 : s_paramCtx_s_bwdCallableCtx_bounded_pow_0;
    _S1672.value0_37 = _S1668.value0_18;
    _S1672.value1_0 = _S1612.value0_103.value1_15.midtones_y_0;
    var _S1673 : s_bwdCallableCtx_bounded_pow_0 = s_bwdCallableCtx_bounded_pow_0( _S1672 );
    var _S1674 : f32 = _S1671.value0_36 * _S1612.value0_103.value1_15.white_fulcrum_0;
    var xyz_2 : vec3<f32> = _S1664.value0_22;
    xyz_2[i32(0)] = _S1674;
    var _S1675 : f32 = xyz_2.x / _S1612.value0_103.value1_15.grey_fulcrum_0;
    var _S1676 : Tuple_26 = s_apply_bounded_pow_0(_S1675, _S1612.value0_103.value2_3.contrast_1);
    var _S1677 : s_paramCtx_s_bwdCallableCtx_bounded_pow_0;
    _S1677.value0_37 = _S1675;
    _S1677.value1_0 = _S1612.value0_103.value2_3.contrast_1;
    var _S1678 : s_bwdCallableCtx_bounded_pow_0 = s_bwdCallableCtx_bounded_pow_0( _S1677 );
    xyz_2[i32(0)] = _S1612.value0_103.value1_15.grey_fulcrum_0 * _S1676.value0_36;
    var _S1679 : Tuple_25 = s_apply_yrg_to_lms_0(xyz_2);
    var _S1680 : s_paramCtx_s_bwdCallableCtx_yrg_to_lms_0;
    _S1680.value0_34 = xyz_2;
    var _S1681 : s_bwdCallableCtx_yrg_to_lms_0 = s_bwdCallableCtx_yrg_to_lms_0( _S1680 );
    var _S1682 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.8079465627670288f, -1.299716591835022f, 0.34785878658294678f, 0.61783957481384277f, 0.39595451951026917f, -0.0410468690097332f, -0.12546959519386292f, 0.20478038489818573f, 1.7427418231964111f), _S1679.value0_33);
    var _S1683 : s_bwdCallableCtx_mul_0;
    _S1683._S103 = mat3x3<f32>(1.8079465627670288f, -1.299716591835022f, 0.34785878658294678f, 0.61783957481384277f, 0.39595451951026917f, -0.0410468690097332f, -0.12546959519386292f, 0.20478038489818573f, 1.7427418231964111f);
    _S1683._S104 = _S1679.value0_33;
    var _S1684 : s_bwdCallableCtx_mul_0 = _S1683;
    var _S1685 : bool = (_S1612.value0_103.value1_15.saturation_formula_0) == u32(0);
    var _S1686 : s_bwdCallableCtx_jzazbz_saturation_0;
    var _S1687 : s_bwdCallableCtx_ucs_saturation_0;
    if(_S1685)
    {
        var _S1688 : s_paramCtx_s_bwdCallableCtx_jzazbz_saturation_0;
        _S1688.value0_59 = _S1682.value0_17;
        _S1688.value1_7 = _S1626.value0_26;
        _S1688.value2_1 = _S1612.value0_103.value1_15;
        _S1688.value3_0 = _S1612.value0_103.value2_3;
        xyz_2 = _S1612.value1_17.value0_102;
        _S1686.value0_61 = _S1688;
        _S1686.value1_9 = _S1612.value1_17.value1_16;
        _S1687.value0_100 = _S1622;
        _S1687.value1_14 = _S1623;
    }
    else
    {
        var _S1689 : s_paramCtx_s_bwdCallableCtx_ucs_saturation_0;
        _S1689.value0_98 = _S1682.value0_17;
        _S1689.value1_12 = _S1626.value0_26;
        _S1689.value2_2 = _S1612.value0_103.value1_15;
        _S1689.value3_1 = _S1612.value0_103.value2_3;
        xyz_2 = _S1612.value1_17.value2_4;
        _S1686.value0_61 = _S1619;
        _S1686.value1_9 = _S1621;
        _S1687.value0_100 = _S1689;
        _S1687.value1_14 = _S1612.value1_17.value3_2;
    }
    var _S1690 : Tuple_15 = s_apply_mul_0(output_matrix_0, xyz_2);
    var _S1691 : s_bwdCallableCtx_mul_0;
    _S1691._S103 = output_matrix_0;
    _S1691._S104 = xyz_2;
    var _S1692 : s_bwdCallableCtx_mul_0 = _S1691;
    var _S1693 : vec3<f32> = vec3<f32>(0.0f);
    var _S1694 : s_bwdCallableCtx_max_1;
    _S1694._S93 = _S1690.value0_17;
    _S1694._S94 = _S1693;
    var _S1695 : s_bwdCallableCtx_max_1 = _S1694;
    var _S1696 : Grading_0 = Grading_x24_syn_dzero_0();
    var _S1697 : vec3<f32> = _S1615;
    var _S1698 : vec3<f32> = _S1615;
    s_bwdProp_max_1(_S1695, &(_S1697), &(_S1698), _S1614);
    var _S1699 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S1700 : mat3x3<f32> = _S1699;
    var _S1701 : vec3<f32> = _S1615;
    s_bwdProp_mul_0(_S1692, &(_S1700), &(_S1701), _S1697);
    var _S1702 : vec3<f32> = _S1701;
    var _S1703 : Grading_0;
    if(_S1685)
    {
        var _S1704 : vec3<f32> = _S1615;
        var _S1705 : vec3<f32> = _S1615;
        var _S1706 : Grading_0;
        _S1706.chroma_global_1 = 0.0f;
        _S1706.contrast_1 = 0.0f;
        _S1706.saturation_global_1 = 0.0f;
        _S1706.brilliance_global_1 = 0.0f;
        s_bwdProp_jzazbz_saturation_0(_S1686, &(_S1704), &(_S1705), &(_S1706), _S1702);
        var _S1707 : Grading_0 = Grading_x24_syn_dadd_0(_S1706, _S1696);
        xyz_2 = _S1704;
        _S1703 = _S1707;
    }
    else
    {
        var _S1708 : vec3<f32> = _S1615;
        var _S1709 : vec3<f32> = _S1615;
        var _S1710 : Grading_0;
        _S1710.chroma_global_1 = 0.0f;
        _S1710.contrast_1 = 0.0f;
        _S1710.saturation_global_1 = 0.0f;
        _S1710.brilliance_global_1 = 0.0f;
        s_bwdProp_ucs_saturation_0(_S1687, &(_S1708), &(_S1709), &(_S1710), _S1702);
        var _S1711 : Grading_0 = Grading_x24_syn_dadd_0(_S1710, _S1696);
        xyz_2 = _S1708;
        _S1703 = _S1711;
    }
    var _S1712 : mat3x3<f32> = _S1699;
    var _S1713 : vec3<f32> = _S1615;
    s_bwdProp_mul_0(_S1684, &(_S1712), &(_S1713), xyz_2);
    var _S1714 : vec3<f32> = _S1615;
    s_bwdProp_yrg_to_lms_0(_S1681, &(_S1714), _S1713);
    xyz_2 = _S1714;
    xyz_2[i32(0)] = 0.0f;
    var _S1715 : f32 = _S1612.value0_103.value1_15.grey_fulcrum_0 * _S1714[i32(0)];
    var _S1716 : f32 = 0.0f;
    var _S1717 : f32 = 0.0f;
    s_bwdProp_bounded_pow_0(_S1678, &(_S1716), &(_S1717), _S1715);
    var _S1718 : vec3<f32> = xyz_2 + vec3<f32>(_S1716 / _S1612.value0_103.value1_15.grey_fulcrum_0, 0.0f, 0.0f);
    xyz_2 = _S1718;
    xyz_2[i32(0)] = 0.0f;
    var _S1719 : f32 = _S1612.value0_103.value1_15.white_fulcrum_0 * _S1718[i32(0)];
    var _S1720 : f32 = 0.0f;
    var _S1721 : f32 = 0.0f;
    s_bwdProp_bounded_pow_0(_S1673, &(_S1720), &(_S1721), _S1719);
    var _S1722 : f32 = 0.0f;
    var _S1723 : f32 = 0.0f;
    s_bwdProp_max_2(_S1670, &(_S1722), &(_S1723), _S1720);
    var _S1724 : vec3<f32> = xyz_2 + vec3<f32>(_S1722 / _S1612.value0_103.value1_15.white_fulcrum_0, 0.0f, 0.0f);
    var _S1725 : vec3<f32> = _S1615;
    s_bwdProp_lms_to_yrg_0(_S1666, &(_S1725), _S1724);
    var _S1726 : mat3x3<f32> = _S1699;
    var _S1727 : vec3<f32> = _S1615;
    s_bwdProp_mul_0(_S1663, &(_S1726), &(_S1727), _S1725);
    var _S1728 : vec3<f32> = sign_0 * (_S1655 * _S1727);
    var _S1729 : vec3<f32> = _S1615;
    var _S1730 : vec3<f32> = _S1615;
    s_bwdProp_bounded_pow_1(_S1660, &(_S1729), &(_S1730), _S1728);
    var _S1731 : vec3<f32> = _S1729 / _S1655;
    var _S1732 : vec3<f32> = _S1615;
    s_bwdProp_abs_1(_S1654, &(_S1732), _S1731);
    var _S1733 : vec3<f32> = _S1732;
    var _S1734 : Grading_0 = _S1696;
    _S1734.contrast_1 = _S1717;
    var _S1735 : Grading_0 = Grading_x24_syn_dadd_0(_S1703, _S1734);
    var s_diff_rgb_T_0 : vec3<f32> = _S1649 * _S1733;
    var _S1736 : mat3x3<f32> = _S1699;
    var _S1737 : vec3<f32> = _S1615;
    s_bwdProp_mul_0(_S1646, &(_S1736), &(_S1737), s_diff_rgb_T_0);
    var _S1738 : vec3<f32> = _S1615;
    s_bwdProp_yrg_to_lms_0(_S1643, &(_S1738), _S1737);
    var _S1739 : vec4<f32> = _S1616;
    s_bwdProp_ych_to_yrg_0(_S1640, &(_S1739), _S1738);
    var _S1740 : vec4<f32> = _S1616;
    s_bwdProp_gamut_check_yrg_0(_S1637, &(_S1740), _S1739);
    var _S1741 : f32 = _S1627 * _S1740[i32(1)];
    var _S1742 : f32 = 0.0f;
    var _S1743 : f32 = 0.0f;
    s_bwdProp_max_2(_S1632, &(_S1742), &(_S1743), _S1741);
    var _S1744 : Grading_0 = _S1696;
    _S1744.chroma_global_1 = _S1742;
    (*_S1613) = Grading_x24_syn_dadd_0(_S1735, _S1744);
    return;
}

fn grading_0() -> Grading_0
{
    var g_0 : Grading_0;
    g_0.chroma_global_1 = params_0.color_balance_0.chroma_global_0;
    g_0.contrast_1 = params_0.color_balance_0.contrast_0;
    g_0.saturation_global_1 = params_0.color_balance_0.saturation_global_0;
    g_0.brilliance_global_1 = params_0.color_balance_0.brilliance_global_0;
    return g_0;
}

fn input_ych_1( _S1745 : vec3<f32>) -> vec4<f32>
{
    var _S1746 : vec4<f32> = yrg_to_ych_0(lms_to_yrg_0((((max(_S1745, vec3<f32>(0.0f))) * (mat3x3<f32>(params_0.color_balance_0.input_r0_0.xyz, params_0.color_balance_0.input_r1_0.xyz, params_0.color_balance_0.input_r2_0.xyz))))));
    var ych_4 : vec4<f32> = _S1746;
    ych_4[i32(0)] = max(_S1746.x, 0.0f);
    return ych_4;
}

fn opacity_masks_0( _S1747 : f32) -> vec3<f32>
{
    var offset_1 : f32 = _S1747 - params_0.color_balance_0.mask_grey_fulcrum_0;
    var norm_5 : f32 = offset_1 / params_0.color_balance_0.mask_grey_fulcrum_0;
    var shadows_1 : f32 = logistic_0(norm_5 * params_0.color_balance_0.shadows_weight_0);
    var highlights_1 : f32 = logistic_0(- norm_5 * params_0.color_balance_0.highlights_weight_0);
    var a_9 : f32 = 1.0f - shadows_1;
    var b_5 : f32 = 1.0f - highlights_1;
    return vec3<f32>(shadows_1, exp(- offset_1 * offset_1 * params_0.color_balance_0.midtones_weight_0 / 4.0f) * a_9 * a_9 * b_5 * b_5 * 8.0f, highlights_1);
}

fn jzazbz_saturation_0( _S1748 : vec3<f32>,  _S1749 : vec3<f32>,  _S1750 : Grading_0) -> vec3<f32>
{
    var jab_1 : vec3<f32> = xyz_to_jzazbz_0(_S1748);
    var _S1751 : f32 = jab_1.x;
    var _S1752 : f32 = length(jab_1.yz);
    var h_0 : f32 = atan2(jab_1.z, jab_1.y);
    var t_3 : f32 = atan2(_S1752, _S1751);
    var sin_t_1 : f32 = sin(t_3);
    var cos_t_1 : f32 = cos(t_3);
    var s_4 : f32 = _S1751 * cos_t_1 + _S1752 * sin_t_1;
    var o_1 : f32 = s_4 * min(max(t_3 * (_S1750.saturation_global_1 + dot(_S1749, params_0.color_balance_0.saturation_0.xyz)), - t_3), 1.5707963705062866f - t_3);
    var _S1753 : f32 = max(s_4 * (1.0f + _S1750.brilliance_global_1 + dot(_S1749, params_0.color_balance_0.brilliance_0.xyz)), 0.0f);
    var _S1754 : vec2<f32> = max(vec2<f32>(_S1753 * cos_t_1 - o_1 * sin_t_1, _S1753 * sin_t_1 + o_1 * cos_t_1), vec2<f32>(0.0f));
    var max_saturation_0 : f32 = lookup_gamut_0(h_0);
    var _S1755 : f32 = _S1754.x;
    var sat_1 : f32;
    if((_S1755 > 0.0f))
    {
        sat_1 = soft_clip_0(_S1754.y / _S1755, 0.80000001192092896f * max_saturation_0, max_saturation_0);
    }
    else
    {
        sat_1 = max_saturation_0;
    }
    var max_j_at_sat_1 : f32;
    if((sat_1 > 0.0f))
    {
        max_j_at_sat_1 = _S1754.y / sat_1;
    }
    else
    {
        max_j_at_sat_1 = _S1755;
    }
    var _S1756 : f32 = (_S1755 + max_j_at_sat_1) / 2.0f;
    var _S1757 : f32 = (_S1754.y + _S1755 * sat_1) / 2.0f;
    var cos_h_0 : f32 = cos(h_0);
    var sin_h_0 : f32 = sin(h_0);
    var iz_4 : f32 = jz_to_iz_0(_S1756);
    var lms_test_0 : vec3<f32> = (((vec3<f32>(iz_4, _S1757 * cos_h_0, _S1757 * sin_h_0)) * (mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f))));
    var max_c_9 : f32;
    if(((lms_test_0.x) < 0.0f))
    {
        max_c_9 = min(- iz_4 / (0.13860504329204559f * cos_h_0 + 0.05804731696844101f * sin_h_0), _S1757);
    }
    else
    {
        max_c_9 = _S1757;
    }
    if(((lms_test_0.y) < 0.0f))
    {
        max_c_9 = min(- iz_4 / (-0.13860504329204559f * cos_h_0 - 0.05804731696844101f * sin_h_0), max_c_9);
    }
    if(((lms_test_0.z) < 0.0f))
    {
        max_c_9 = min(- iz_4 / (-0.096019245684146881f * cos_h_0 - 0.81189191341400146f * sin_h_0), max_c_9);
    }
    return jzazbz_to_xyz_0(vec3<f32>(_S1756, max_c_9 * cos_h_0, max_c_9 * sin_h_0));
}

fn ucs_saturation_0( _S1758 : vec3<f32>,  _S1759 : vec3<f32>,  _S1760 : Grading_0) -> vec3<f32>
{
    var l_white_7 : f32 = params_0.color_balance_0.l_white_0;
    var _S1761 : vec3<f32> = ucs_jch_to_hcb_0(xyy_to_ucs_jch_0(d65_xyz_to_xyy_0(_S1758), params_0.color_balance_0.l_white_0));
    var hcb_1 : vec3<f32> = _S1761;
    var _S1762 : f32 = _S1761.y;
    var _S1763 : f32 = _S1761.z;
    var radius_0 : f32 = sqrt(_S1762 * _S1762 + _S1763 * _S1763);
    var sin_t_2 : f32;
    var cos_t_2 : f32;
    if((radius_0 > 0.0f))
    {
        var _S1764 : f32 = hcb_1.z / radius_0;
        sin_t_2 = hcb_1.y / radius_0;
        cos_t_2 = _S1764;
    }
    else
    {
        sin_t_2 = 0.0f;
        cos_t_2 = 0.0f;
    }
    var _S1765 : f32 = max(1.00000000362749373e-15f, hcb_1.y);
    var w_1 : f32 = sin_t_2 * hcb_1.y + cos_t_2 * hcb_1.z;
    var _S1766 : f32 = _S1765 * _S1765;
    var _S1767 : f32 = w_1 * w_1;
    var max_a_1 : f32 = sqrt(_S1766 + _S1767) / _S1765;
    var a_10 : f32 = soft_clip_0(max(1.0f + _S1760.saturation_global_1 + dot(_S1759, params_0.color_balance_0.saturation_0.xyz), 0.0f), 0.5f * max_a_1, max_a_1);
    var p_prime_1 : f32 = (a_10 - 1.0f) * _S1765;
    var w_prime_1 : f32 = sqrt(max(_S1766 * (1.0f - a_10 * a_10) + _S1767, 0.0f)) * max(1.0f + _S1760.brilliance_global_1 + dot(_S1759, params_0.color_balance_0.brilliance_0.xyz), 0.0f);
    hcb_1[i32(1)] = max(cos_t_2 * p_prime_1 + sin_t_2 * w_prime_1, 0.0f);
    hcb_1[i32(2)] = max(- sin_t_2 * p_prime_1 + cos_t_2 * w_prime_1, 0.0f);
    var jch_3 : vec3<f32> = ucs_hcb_to_jch_0(hcb_1);
    var _S1768 : f32 = jch_3.z;
    var _S1769 : f32 = jch_3.x;
    var boundary_0 : vec3<f32> = ucs_jch_to_hsb_0(vec3<f32>(_S1769, 15.93299388885498f * pow0_0(_S1769 * l_white_7, 0.65239977836608887f) * pow0_0(lookup_gamut_0(_S1768), 0.60075569152832031f) / l_white_7, _S1768));
    var saturation_3 : f32;
    if(((hcb_1.z) > 0.0f))
    {
        saturation_3 = hcb_1.y / hcb_1.z;
    }
    else
    {
        saturation_3 = 0.0f;
    }
    var _S1770 : f32 = boundary_0.y;
    return xyy_to_xyz_0(ucs_jch_to_xyy_0(ucs_hsb_to_jch_0(vec3<f32>(hcb_1.x, soft_clip_0(saturation_3, 0.80000001192092896f * _S1770, _S1770), hcb_1.z)), l_white_7));
}

fn color_balance_1( _S1771 : vec3<f32>,  _S1772 : Grading_0) -> vec3<f32>
{
    var output_matrix_1 : mat3x3<f32> = mat3x3<f32>(params_0.color_balance_0.output_r0_0.xyz, params_0.color_balance_0.output_r1_0.xyz, params_0.color_balance_0.output_r2_0.xyz);
    var _S1773 : vec4<f32> = input_ych_1(_S1771);
    var _S1774 : f32 = _S1773.x;
    var _S1775 : vec3<f32> = opacity_masks_0(pow0_0(_S1774, 0.41012057662010193f));
    var _S1776 : f32 = _S1773.z;
    var _S1777 : f32 = _S1773.w;
    var ych_5 : vec4<f32> = vec4<f32>(_S1774, _S1773.y, params_0.color_balance_0.hue_cos_0 * _S1776 - params_0.color_balance_0.hue_sin_0 * _S1777, params_0.color_balance_0.hue_sin_0 * _S1776 + params_0.color_balance_0.hue_cos_0 * _S1777);
    var _S1778 : f32 = params_0.color_balance_0.vibrance_0;
    var vibrance_2 : f32;
    if((params_0.color_balance_0.vibrance_0) != 0.0f)
    {
        vibrance_2 = _S1778 * (1.0f - pow0_0(ych_5.y, abs(_S1778)));
    }
    else
    {
        vibrance_2 = 0.0f;
    }
    ych_5[i32(1)] = ych_5[i32(1)] * max(1.0f + _S1772.chroma_global_1 + dot(_S1775, params_0.color_balance_0.chroma_0.xyz) + vibrance_2, 0.0f);
    var _S1779 : vec4<f32> = gamut_check_yrg_0(ych_5);
    ych_5 = _S1779;
    var _S1780 : f32 = _S1775.z;
    var _S1781 : f32 = _S1775.x;
    var rgb_3 : vec3<f32> = ((((yrg_to_lms_0(ych_to_yrg_0(_S1779))) * (mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f)))) + params_0.color_balance_0.global_0.xyz) * (vec3<f32>((1.0f - _S1780)) * (vec3<f32>((1.0f - _S1781)) + vec3<f32>(_S1781) * params_0.color_balance_0.shadows_0.xyz) + vec3<f32>(_S1780) * params_0.color_balance_0.highlights_0.xyz);
    var w_2 : f32 = params_0.color_balance_0.white_fulcrum_0;
    if(((rgb_3.x) < 0.0f))
    {
        vibrance_2 = -1.0f;
    }
    else
    {
        vibrance_2 = 1.0f;
    }
    var _S1782 : f32;
    if(((rgb_3.y) < 0.0f))
    {
        _S1782 = -1.0f;
    }
    else
    {
        _S1782 = 1.0f;
    }
    var _S1783 : f32;
    if(((rgb_3.z) < 0.0f))
    {
        _S1783 = -1.0f;
    }
    else
    {
        _S1783 = 1.0f;
    }
    var _S1784 : vec3<f32> = vec3<f32>(w_2);
    var _S1785 : vec3<f32> = lms_to_yrg_0((((vec3<f32>(vibrance_2, _S1782, _S1783) * bounded_pow_1(abs(rgb_3) / _S1784, params_0.color_balance_0.midtones_0.xyz) * _S1784) * (mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f)))));
    var yrg_3 : vec3<f32> = _S1785;
    yrg_3[i32(0)] = bounded_pow_0(max(_S1785.x / w_2, 0.0f), params_0.color_balance_0.midtones_y_0) * w_2;
    yrg_3[i32(0)] = params_0.color_balance_0.grey_fulcrum_0 * bounded_pow_0(yrg_3.x / params_0.color_balance_0.grey_fulcrum_0, _S1772.contrast_1);
    var xyz_3 : vec3<f32> = (((yrg_to_lms_0(yrg_3)) * (mat3x3<f32>(1.8079465627670288f, -1.299716591835022f, 0.34785878658294678f, 0.61783957481384277f, 0.39595451951026917f, -0.0410468690097332f, -0.12546959519386292f, 0.20478038489818573f, 1.7427418231964111f))));
    var xyz_4 : vec3<f32>;
    if((params_0.color_balance_0.saturation_formula_0) == u32(0))
    {
        xyz_4 = jzazbz_saturation_0(xyz_3, _S1775, _S1772);
    }
    else
    {
        xyz_4 = ucs_saturation_0(xyz_3, _S1775, _S1772);
    }
    return max((((xyz_4) * (output_matrix_1))), vec3<f32>(0.0f));
}

fn range_shown_0( _S1786 : vec3<f32>,  _S1787 : vec3<f32>,  _S1788 : vec2<u32>) -> vec3<f32>
{
    var opacity_0 : f32 = dot(opacity_masks_0(pow0_0(input_ych_1(_S1786).x, 0.41012057662010193f)), params_0.color_balance_0.view_range_0.xyz);
    var _S1789 : vec2<u32> = _S1788 / vec2<u32>(params_0.color_balance_0.checker_size_0);
    var square_0 : vec2<u32> = (_S1789 & (vec2<u32>(vec2<i32>(i32(1)))));
    var checker_0 : vec3<f32>;
    if((square_0.x) == (square_0.y))
    {
        checker_0 = params_0.color_balance_0.checker_dark_0.xyz;
    }
    else
    {
        checker_0 = params_0.color_balance_0.checker_light_0.xyz;
    }
    return vec3<f32>((1.0f - opacity_0)) * checker_0 + vec3<f32>(opacity_0) * _S1787;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S1790 : u32 = id_0.x;
    var _S1791 : bool;
    if((_S1790 >= (params_0.pass_0.width_0)))
    {
        _S1791 = true;
    }
    else
    {
        _S1791 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S1791)
    {
        return;
    }
    var i_3 : u32 = id_0.y * params_0.pass_0.width_0 + _S1790;
    var pixel_0 : vec4<f32> = input_0[i_3];
    var _S1792 : vec3<f32> = pixel_0.xyz;
    var rgb_4 : vec3<f32> = _S1792;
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
        var _S1793 : vec3<f32> = color_balance_1(rgb_4, grading_0());
        var _S1794 : u32 = k_0 + u32(1);
        rgb_4 = _S1793;
        k_0 = _S1794;
    }
    if((params_0.color_balance_0.view_0) != u32(0))
    {
        var _S1795 : vec3<f32> = range_shown_0(_S1792, rgb_4, vec2<u32>(params_0.pass_0.origin_x_0, params_0.pass_0.origin_y_0) + id_0.xy);
        output_0[i_3] = vec4<f32>(_S1795, 1.0f);
        return;
    }
    output_0[i_3] = vec4<f32>(rgb_4, pixel_0.w);
    return;
}

struct DiffPair_Grading_0
{
     primal_0 : Grading_0,
     differential_0 : Grading_0,
};

struct Tuple_46
{
     value0_104 : vec3<f32>,
     value1_18 : s_minCtx_s_bwdCallableCtx_color_balance_0,
};

fn s_apply_opacity_masks_1( _S1796 : f32) -> Tuple_22
{
    var offset_2 : f32 = _S1796 - params_0.color_balance_0.mask_grey_fulcrum_0;
    var norm_6 : f32 = offset_2 / params_0.color_balance_0.mask_grey_fulcrum_0;
    var _S1797 : Tuple_21 = s_apply_logistic_0(norm_6 * params_0.color_balance_0.shadows_weight_0);
    var _S1798 : Tuple_21 = s_apply_logistic_0(- norm_6 * params_0.color_balance_0.highlights_weight_0);
    var a_11 : f32 = 1.0f - _S1797.value0_25;
    var b_6 : f32 = 1.0f - _S1798.value0_25;
    var _S1799 : Tuple_22;
    _S1799.value0_26 = vec3<f32>(_S1797.value0_25, s_apply_exp_0(- offset_2 * offset_2 * params_0.color_balance_0.midtones_weight_0 / 4.0f).value0_14 * a_11 * a_11 * b_6 * b_6 * 8.0f, _S1798.value0_25);
    return _S1799;
}

struct Tuple_47
{
     value0_105 : vec3<f32>,
     value1_19 : s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0,
};

fn s_apply_jzazbz_saturation_0( _S1800 : vec3<f32>,  _S1801 : vec3<f32>,  _S1802 : Grading_0) -> Tuple_47
{
    var _S1803 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0 = s_minCtx_s_bwdCallableCtx_lookup_gamut_0( 0.0f, 0.0f );
    var _S1804 : s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0;
    _S1804.value0_60 = 0.0f;
    _S1804.value1_8 = _S1803;
    var _S1805 : Tuple_29 = s_apply_xyz_to_jzazbz_0(_S1800);
    var _S1806 : f32 = _S1805.value0_45.x;
    var _S1807 : Tuple_8 = s_apply_length_0(_S1805.value0_45.yz);
    var _S1808 : Tuple_7 = s_apply_atan2_0(_S1805.value0_45.z, _S1805.value0_45.y);
    var _S1809 : Tuple_7 = s_apply_atan2_0(_S1807.value0_8, _S1806);
    var _S1810 : Tuple_6 = s_apply_sin_0(_S1809.value0_7);
    var _S1811 : Tuple_5 = s_apply_cos_0(_S1809.value0_7);
    var s_5 : f32 = _S1806 * _S1811.value0_5 + _S1807.value0_8 * _S1810.value0_6;
    var o_2 : f32 = s_5 * s_apply_min_0(s_apply_max_2(_S1809.value0_7 * (_S1802.saturation_global_1 + s_apply_dot_1(_S1801, params_0.color_balance_0.saturation_0.xyz).value0_19), - _S1809.value0_7).value0_18, 1.5707963705062866f - _S1809.value0_7).value0_13;
    var _S1812 : Tuple_16 = s_apply_max_2(s_5 * (1.0f + _S1802.brilliance_global_1 + s_apply_dot_1(_S1801, params_0.color_balance_0.brilliance_0.xyz).value0_19), 0.0f);
    var _S1813 : Tuple_4 = s_apply_max_0(vec2<f32>(_S1812.value0_18 * _S1811.value0_5 - o_2 * _S1810.value0_6, _S1812.value0_18 * _S1810.value0_6 + o_2 * _S1811.value0_5), vec2<f32>(0.0f));
    var _S1814 : Tuple_30 = s_apply_lookup_gamut_0(_S1808.value0_7);
    _S1804.value0_60 = _S1814.value0_49;
    _S1804.value1_8 = _S1814.value1_4;
    var _S1815 : f32 = _S1813.value0_4.x;
    var sat_2 : f32;
    if((_S1815 > 0.0f))
    {
        sat_2 = s_apply_soft_clip_0(_S1813.value0_4.y / _S1815, 0.80000001192092896f * _S1814.value0_49, _S1814.value0_49).value0_50;
    }
    else
    {
        sat_2 = _S1814.value0_49;
    }
    var max_j_at_sat_2 : f32;
    if((sat_2 > 0.0f))
    {
        max_j_at_sat_2 = _S1813.value0_4.y / sat_2;
    }
    else
    {
        max_j_at_sat_2 = _S1815;
    }
    var _S1816 : f32 = (_S1815 + max_j_at_sat_2) / 2.0f;
    var _S1817 : f32 = (_S1813.value0_4.y + _S1815 * sat_2) / 2.0f;
    var _S1818 : Tuple_5 = s_apply_cos_0(_S1808.value0_7);
    var _S1819 : Tuple_6 = s_apply_sin_0(_S1808.value0_7);
    var _S1820 : Tuple_32 = s_apply_jz_to_iz_0(_S1816);
    var _S1821 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f), vec3<f32>(_S1820.value0_53, _S1817 * _S1818.value0_5, _S1817 * _S1819.value0_6));
    var max_c_10 : f32;
    if(((_S1821.value0_17.x) < 0.0f))
    {
        max_c_10 = s_apply_min_0(- _S1820.value0_53 / (0.13860504329204559f * _S1818.value0_5 + 0.05804731696844101f * _S1819.value0_6), _S1817).value0_13;
    }
    else
    {
        max_c_10 = _S1817;
    }
    if(((_S1821.value0_17.y) < 0.0f))
    {
        max_c_10 = s_apply_min_0(- _S1820.value0_53 / (-0.13860504329204559f * _S1818.value0_5 - 0.05804731696844101f * _S1819.value0_6), max_c_10).value0_13;
    }
    if(((_S1821.value0_17.z) < 0.0f))
    {
        max_c_10 = s_apply_min_0(- _S1820.value0_53 / (-0.096019245684146881f * _S1818.value0_5 - 0.81189191341400146f * _S1819.value0_6), max_c_10).value0_13;
    }
    var _S1822 : Tuple_47;
    _S1822.value0_105 = s_apply_jzazbz_to_xyz_0(vec3<f32>(_S1816, max_c_10 * _S1818.value0_5, max_c_10 * _S1819.value0_6)).value0_56;
    _S1822.value1_19 = _S1804;
    return _S1822;
}

struct Tuple_48
{
     value0_106 : vec3<f32>,
     value1_20 : s_minCtx_s_bwdCallableCtx_ucs_saturation_0,
};

fn s_apply_ucs_saturation_0( _S1823 : vec3<f32>,  _S1824 : vec3<f32>,  _S1825 : Grading_0) -> Tuple_48
{
    var _S1826 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0 = s_minCtx_s_bwdCallableCtx_lookup_gamut_0( 0.0f, 0.0f );
    var _S1827 : s_minCtx_s_bwdCallableCtx_ucs_saturation_0;
    _S1827.value0_99 = 0.0f;
    _S1827.value1_13 = _S1826;
    var _S1828 : f32 = params_0.color_balance_0.l_white_0;
    var _S1829 : Tuple_39 = s_apply_ucs_jch_to_hcb_0(s_apply_xyy_to_ucs_jch_0(s_apply_d65_xyz_to_xyy_0(_S1823).value0_62, params_0.color_balance_0.l_white_0).value0_74);
    var _S1830 : f32 = _S1829.value0_77.y;
    var _S1831 : f32 = _S1829.value0_77.z;
    var _S1832 : Tuple_3 = s_apply_sqrt_0(_S1830 * _S1830 + _S1831 * _S1831);
    var sin_t_3 : f32;
    var cos_t_3 : f32;
    if(((_S1832.value0_3) > 0.0f))
    {
        var _S1833 : f32 = _S1831 / _S1832.value0_3;
        sin_t_3 = _S1830 / _S1832.value0_3;
        cos_t_3 = _S1833;
    }
    else
    {
        sin_t_3 = 0.0f;
        cos_t_3 = 0.0f;
    }
    var _S1834 : Tuple_16 = s_apply_max_2(1.00000000362749373e-15f, _S1830);
    var w_3 : f32 = sin_t_3 * _S1830 + cos_t_3 * _S1831;
    var _S1835 : f32 = _S1834.value0_18 * _S1834.value0_18;
    var _S1836 : f32 = w_3 * w_3;
    var max_a_2 : f32 = s_apply_sqrt_0(_S1835 + _S1836).value0_3 / _S1834.value0_18;
    var _S1837 : Tuple_31 = s_apply_soft_clip_0(s_apply_max_2(1.0f + _S1825.saturation_global_1 + s_apply_dot_1(_S1824, params_0.color_balance_0.saturation_0.xyz).value0_19, 0.0f).value0_18, 0.5f * max_a_2, max_a_2);
    var p_prime_2 : f32 = (_S1837.value0_50 - 1.0f) * _S1834.value0_18;
    var w_prime_2 : f32 = s_apply_sqrt_0(s_apply_max_2(_S1835 * (1.0f - _S1837.value0_50 * _S1837.value0_50) + _S1836, 0.0f).value0_18).value0_3 * s_apply_max_2(1.0f + _S1825.brilliance_global_1 + s_apply_dot_1(_S1824, params_0.color_balance_0.brilliance_0.xyz).value0_19, 0.0f).value0_18;
    var _S1838 : Tuple_16 = s_apply_max_2(cos_t_3 * p_prime_2 + sin_t_3 * w_prime_2, 0.0f);
    var _S1839 : vec3<f32> = _S1829.value0_77;
    _S1839[i32(1)] = _S1838.value0_18;
    _S1839[i32(2)] = s_apply_max_2(- sin_t_3 * p_prime_2 + cos_t_3 * w_prime_2, 0.0f).value0_18;
    var _S1840 : Tuple_40 = s_apply_ucs_hcb_to_jch_0(_S1839);
    var _S1841 : f32 = _S1840.value0_80.z;
    var _S1842 : Tuple_30 = s_apply_lookup_gamut_0(_S1841);
    _S1827.value0_99 = _S1842.value0_49;
    _S1827.value1_13 = _S1842.value1_4;
    var _S1843 : f32 = _S1840.value0_80.x;
    var _S1844 : Tuple_41 = s_apply_ucs_jch_to_hsb_0(vec3<f32>(_S1843, 15.93299388885498f * s_apply_pow0_0(_S1843 * _S1828, 0.65239977836608887f).value0_21 * s_apply_pow0_0(_S1842.value0_49, 0.60075569152832031f).value0_21 / _S1828, _S1841));
    var _S1845 : f32 = _S1839.z;
    var saturation_4 : f32;
    if((_S1845 > 0.0f))
    {
        saturation_4 = _S1839.y / _S1845;
    }
    else
    {
        saturation_4 = 0.0f;
    }
    var _S1846 : f32 = _S1844.value0_83.y;
    var _S1847 : Tuple_48;
    _S1847.value0_106 = s_apply_xyy_to_xyz_0(s_apply_ucs_jch_to_xyy_0(s_apply_ucs_hsb_to_jch_0(vec3<f32>(_S1839.x, s_apply_soft_clip_0(saturation_4, 0.80000001192092896f * _S1846, _S1846).value0_50, _S1845)).value0_86, _S1828).value0_92).value0_95;
    _S1847.value1_20 = _S1827;
    return _S1847;
}

fn s_apply_color_balance_0( _S1848 : vec3<f32>,  _S1849 : Grading_0) -> Tuple_46
{
    var _S1850 : vec3<f32> = vec3<f32>(0.0f);
    var _S1851 : s_minCtx_s_bwdCallableCtx_lookup_gamut_0 = s_minCtx_s_bwdCallableCtx_lookup_gamut_0( 0.0f, 0.0f );
    var _S1852 : s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0 = s_minCtx_s_bwdCallableCtx_jzazbz_saturation_0( 0.0f, _S1851 );
    var _S1853 : s_minCtx_s_bwdCallableCtx_ucs_saturation_0 = s_minCtx_s_bwdCallableCtx_ucs_saturation_0( 0.0f, _S1851 );
    var _S1854 : s_minCtx_s_bwdCallableCtx_color_balance_0;
    _S1854.value0_102 = _S1850;
    _S1854.value1_16 = _S1852;
    _S1854.value2_4 = _S1850;
    _S1854.value3_2 = _S1853;
    var output_matrix_2 : mat3x3<f32> = mat3x3<f32>(params_0.color_balance_0.output_r0_0.xyz, params_0.color_balance_0.output_r1_0.xyz, params_0.color_balance_0.output_r2_0.xyz);
    var _S1855 : vec4<f32> = input_ych_1(_S1848);
    var _S1856 : f32 = _S1855.x;
    var _S1857 : Tuple_22 = s_apply_opacity_masks_1(s_apply_pow0_0(_S1856, 0.41012057662010193f).value0_21);
    var _S1858 : f32 = _S1855.y;
    var _S1859 : f32 = _S1855.z;
    var _S1860 : f32 = _S1855.w;
    var ych_6 : vec4<f32> = vec4<f32>(_S1856, _S1858, params_0.color_balance_0.hue_cos_0 * _S1859 - params_0.color_balance_0.hue_sin_0 * _S1860, params_0.color_balance_0.hue_sin_0 * _S1859 + params_0.color_balance_0.hue_cos_0 * _S1860);
    var _S1861 : f32 = params_0.color_balance_0.vibrance_0;
    var vibrance_3 : f32;
    if((params_0.color_balance_0.vibrance_0) != 0.0f)
    {
        vibrance_3 = _S1861 * (1.0f - s_apply_pow0_0(_S1858, s_apply_abs_2(_S1861).value0_20).value0_21);
    }
    else
    {
        vibrance_3 = 0.0f;
    }
    var _S1862 : f32 = _S1858 * s_apply_max_2(1.0f + _S1849.chroma_global_1 + s_apply_dot_1(_S1857.value0_26, params_0.color_balance_0.chroma_0.xyz).value0_19 + vibrance_3, 0.0f).value0_18;
    var _S1863 : vec4<f32> = ych_6;
    _S1863[i32(1)] = _S1862;
    var _S1864 : f32 = _S1857.value0_26.z;
    var _S1865 : f32 = _S1857.value0_26.x;
    var rgb_5 : vec3<f32> = (s_apply_mul_0(mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f), s_apply_yrg_to_lms_0(s_apply_ych_to_yrg_0(s_apply_gamut_check_yrg_0(_S1863).value0_30).value0_27).value0_33).value0_17 + params_0.color_balance_0.global_0.xyz) * (vec3<f32>((1.0f - _S1864)) * (vec3<f32>((1.0f - _S1865)) + vec3<f32>(_S1865) * params_0.color_balance_0.shadows_0.xyz) + vec3<f32>(_S1864) * params_0.color_balance_0.highlights_0.xyz);
    var _S1866 : f32 = params_0.color_balance_0.white_fulcrum_0;
    if(((rgb_5.x) < 0.0f))
    {
        vibrance_3 = -1.0f;
    }
    else
    {
        vibrance_3 = 1.0f;
    }
    var _S1867 : f32;
    if(((rgb_5.y) < 0.0f))
    {
        _S1867 = -1.0f;
    }
    else
    {
        _S1867 = 1.0f;
    }
    var _S1868 : f32;
    if(((rgb_5.z) < 0.0f))
    {
        _S1868 = -1.0f;
    }
    else
    {
        _S1868 = 1.0f;
    }
    var _S1869 : vec3<f32> = vec3<f32>(_S1866);
    var _S1870 : Tuple_20 = s_apply_lms_to_yrg_0(s_apply_mul_0(mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f), vec3<f32>(vibrance_3, _S1867, _S1868) * s_apply_bounded_pow_1(s_apply_abs_1(rgb_5).value0_16 / _S1869, params_0.color_balance_0.midtones_0.xyz).value0_39 * _S1869).value0_17);
    var _S1871 : f32 = s_apply_bounded_pow_0(s_apply_max_2(_S1870.value0_22.x / _S1866, 0.0f).value0_18, params_0.color_balance_0.midtones_y_0).value0_36 * _S1866;
    var xyz_5 : vec3<f32> = _S1870.value0_22;
    xyz_5[i32(0)] = _S1871;
    xyz_5[i32(0)] = params_0.color_balance_0.grey_fulcrum_0 * s_apply_bounded_pow_0(xyz_5.x / params_0.color_balance_0.grey_fulcrum_0, _S1849.contrast_1).value0_36;
    var _S1872 : Tuple_15 = s_apply_mul_0(mat3x3<f32>(1.8079465627670288f, -1.299716591835022f, 0.34785878658294678f, 0.61783957481384277f, 0.39595451951026917f, -0.0410468690097332f, -0.12546959519386292f, 0.20478038489818573f, 1.7427418231964111f), s_apply_yrg_to_lms_0(xyz_5).value0_33);
    if((params_0.color_balance_0.saturation_formula_0) == u32(0))
    {
        var _S1873 : Tuple_47 = s_apply_jzazbz_saturation_0(_S1872.value0_17, _S1857.value0_26, _S1849);
        _S1854.value0_102 = _S1873.value0_105;
        _S1854.value1_16 = _S1873.value1_19;
        xyz_5 = _S1873.value0_105;
    }
    else
    {
        var _S1874 : Tuple_48 = s_apply_ucs_saturation_0(_S1872.value0_17, _S1857.value0_26, _S1849);
        _S1854.value2_4 = _S1874.value0_106;
        _S1854.value3_2 = _S1874.value1_20;
        xyz_5 = _S1874.value0_106;
    }
    var _S1875 : Tuple_46;
    _S1875.value0_104 = s_apply_max_1(s_apply_mul_0(output_matrix_2, xyz_5).value0_17, vec3<f32>(0.0f)).value0_15;
    _S1875.value1_18 = _S1854;
    return _S1875;
}

fn _S1876( _S1877 : vec3<f32>,  _S1878 : ptr<function, DiffPair_Grading_0>,  _S1879 : vec3<f32>)
{
    var _S1880 : Tuple_46 = s_apply_color_balance_0(_S1877, (*_S1878).primal_0);
    var _S1881 : s_paramCtx_s_bwdCallableCtx_color_balance_0;
    _S1881.value0_101 = _S1877;
    _S1881.value1_15.input_r0_0 = params_0.color_balance_0.input_r0_0;
    _S1881.value1_15.input_r1_0 = params_0.color_balance_0.input_r1_0;
    _S1881.value1_15.input_r2_0 = params_0.color_balance_0.input_r2_0;
    _S1881.value1_15.output_r0_0 = params_0.color_balance_0.output_r0_0;
    _S1881.value1_15.output_r1_0 = params_0.color_balance_0.output_r1_0;
    _S1881.value1_15.output_r2_0 = params_0.color_balance_0.output_r2_0;
    _S1881.value1_15.global_0 = params_0.color_balance_0.global_0;
    _S1881.value1_15.shadows_0 = params_0.color_balance_0.shadows_0;
    _S1881.value1_15.highlights_0 = params_0.color_balance_0.highlights_0;
    _S1881.value1_15.midtones_0 = params_0.color_balance_0.midtones_0;
    _S1881.value1_15.chroma_0 = params_0.color_balance_0.chroma_0;
    _S1881.value1_15.saturation_0 = params_0.color_balance_0.saturation_0;
    _S1881.value1_15.brilliance_0 = params_0.color_balance_0.brilliance_0;
    _S1881.value1_15.chroma_global_0 = params_0.color_balance_0.chroma_global_0;
    _S1881.value1_15.vibrance_0 = params_0.color_balance_0.vibrance_0;
    _S1881.value1_15.contrast_0 = params_0.color_balance_0.contrast_0;
    _S1881.value1_15.saturation_global_0 = params_0.color_balance_0.saturation_global_0;
    _S1881.value1_15.brilliance_global_0 = params_0.color_balance_0.brilliance_global_0;
    _S1881.value1_15.hue_cos_0 = params_0.color_balance_0.hue_cos_0;
    _S1881.value1_15.hue_sin_0 = params_0.color_balance_0.hue_sin_0;
    _S1881.value1_15.shadows_weight_0 = params_0.color_balance_0.shadows_weight_0;
    _S1881.value1_15.highlights_weight_0 = params_0.color_balance_0.highlights_weight_0;
    _S1881.value1_15.midtones_weight_0 = params_0.color_balance_0.midtones_weight_0;
    _S1881.value1_15.mask_grey_fulcrum_0 = params_0.color_balance_0.mask_grey_fulcrum_0;
    _S1881.value1_15.white_fulcrum_0 = params_0.color_balance_0.white_fulcrum_0;
    _S1881.value1_15.grey_fulcrum_0 = params_0.color_balance_0.grey_fulcrum_0;
    _S1881.value1_15.midtones_y_0 = params_0.color_balance_0.midtones_y_0;
    _S1881.value1_15.l_white_0 = params_0.color_balance_0.l_white_0;
    _S1881.value1_15.saturation_formula_0 = params_0.color_balance_0.saturation_formula_0;
    _S1881.value1_15.view_range_0 = params_0.color_balance_0.view_range_0;
    _S1881.value1_15.checker_light_0 = params_0.color_balance_0.checker_light_0;
    _S1881.value1_15.checker_dark_0 = params_0.color_balance_0.checker_dark_0;
    _S1881.value1_15.view_0 = params_0.color_balance_0.view_0;
    _S1881.value1_15.checker_size_0 = params_0.color_balance_0.checker_size_0;
    _S1881.value1_15.pad0_0 = params_0.color_balance_0.pad0_0;
    _S1881.value1_15.pad1_0 = params_0.color_balance_0.pad1_0;
    _S1881.value2_3 = (*_S1878).primal_0;
    var _S1882 : s_bwdCallableCtx_color_balance_0 = s_bwdCallableCtx_color_balance_0( _S1881, _S1880.value1_18 );
    var _S1883 : Grading_0 = (*_S1878).differential_0;
    s_bwdProp_color_balance_0(_S1882, &(_S1883), _S1879);
    (*_S1878).differential_0 = _S1883;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn colorbalancergb_backward(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S1884 : u32 = id_1.x;
    var _S1885 : bool;
    if((_S1884 >= (params_0.pass_0.width_0)))
    {
        _S1885 = true;
    }
    else
    {
        _S1885 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S1885)
    {
        return;
    }
    var i_4 : u32 = id_1.y * params_0.pass_0.width_0 + _S1884;
    var _S1886 : Grading_0 = Grading_x24_syn_dzero_0();
    var g_1 : DiffPair_Grading_0;
    g_1.primal_0 = grading_0();
    g_1.differential_0 = _S1886;
    _S1876(input_0[i_4].xyz, &(g_1), derivative_in_0[i_4].xyz);
    derivative_out_0[i_4] = vec4<f32>(g_1.differential_0.chroma_global_1, g_1.differential_0.contrast_1, g_1.differential_0.saturation_global_1, g_1.differential_0.brilliance_global_1);
    return;
}

fn s_fwd_opacity_masks_0( _S1887 : DiffPair_float_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var offset_3 : f32 = _S1887.primal_0 - params_0.color_balance_0.mask_grey_fulcrum_0;
    var norm_7 : f32 = offset_3 / params_0.color_balance_0.mask_grey_fulcrum_0;
    var s_diff_norm_1 : f32 = _S1887.differential_0 / params_0.color_balance_0.mask_grey_fulcrum_0;
    var _S1888 : DiffPair_float_0 = DiffPair_float_0( norm_7 * params_0.color_balance_0.shadows_weight_0, s_diff_norm_1 * params_0.color_balance_0.shadows_weight_0 );
    var _S1889 : DiffPair_float_0 = s_fwd_logistic_0(_S1888);
    var _S1890 : DiffPair_float_0 = DiffPair_float_0( - norm_7 * params_0.color_balance_0.highlights_weight_0, - s_diff_norm_1 * params_0.color_balance_0.highlights_weight_0 );
    var _S1891 : DiffPair_float_0 = s_fwd_logistic_0(_S1890);
    var a_12 : f32 = 1.0f - _S1889.primal_0;
    var s_diff_a_2 : f32 = 0.0f - _S1889.differential_0;
    var b_7 : f32 = 1.0f - _S1891.primal_0;
    var s_diff_b_1 : f32 = 0.0f - _S1891.differential_0;
    var _S1892 : f32 = - offset_3;
    var _S1893 : DiffPair_float_0 = DiffPair_float_0( _S1892 * offset_3 * params_0.color_balance_0.midtones_weight_0 / 4.0f, (- _S1887.differential_0 * offset_3 + _S1887.differential_0 * _S1892) * params_0.color_balance_0.midtones_weight_0 * 0.25f );
    var _S1894 : DiffPair_float_0 = _d_exp_1(_S1893);
    var _S1895 : f32 = _S1894.primal_0 * a_12;
    var _S1896 : f32 = _S1895 * a_12;
    var _S1897 : f32 = _S1896 * b_7;
    var _S1898 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S1889.primal_0, _S1897 * b_7 * 8.0f, _S1891.primal_0), vec3<f32>(_S1889.differential_0, ((((_S1894.differential_0 * a_12 + s_diff_a_2 * _S1894.primal_0) * a_12 + s_diff_a_2 * _S1895) * b_7 + s_diff_b_1 * _S1896) * b_7 + s_diff_b_1 * _S1897) * 8.0f, _S1891.differential_0) );
    return _S1898;
}

fn s_fwd_jzazbz_saturation_0( _S1899 : DiffPair_vectorx3Cfloatx2C3x3E_0,  _S1900 : DiffPair_vectorx3Cfloatx2C3x3E_0,  _S1901 : DiffPair_Grading_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1902 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S1899.primal_0, _S1899.differential_0 );
    var _S1903 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_xyz_to_jzazbz_0(_S1902);
    var _S1904 : f32 = _S1903.primal_0.x;
    var _S1905 : f32 = _S1903.differential_0.x;
    var _S1906 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S1903.primal_0.yz, _S1903.differential_0.yz );
    var _S1907 : DiffPair_float_0 = s_fwd_length_impl_0(_S1906);
    var _S1908 : DiffPair_float_0 = DiffPair_float_0( _S1903.primal_0.z, _S1903.differential_0.z );
    var _S1909 : DiffPair_float_0 = DiffPair_float_0( _S1903.primal_0.y, _S1903.differential_0.y );
    var _S1910 : DiffPair_float_0 = _d_atan2_1(_S1908, _S1909);
    var _S1911 : DiffPair_float_0 = DiffPair_float_0( _S1907.primal_0, _S1907.differential_0 );
    var _S1912 : DiffPair_float_0 = DiffPair_float_0( _S1904, _S1905 );
    var _S1913 : DiffPair_float_0 = _d_atan2_1(_S1911, _S1912);
    var _S1914 : DiffPair_float_0 = DiffPair_float_0( _S1913.primal_0, _S1913.differential_0 );
    var _S1915 : DiffPair_float_0 = _d_sin_1(_S1914);
    var _S1916 : DiffPair_float_0 = _d_cos_1(_S1914);
    var _S1917 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S1900.primal_0, _S1900.differential_0 );
    var _S1918 : vec3<f32> = vec3<f32>(0.0f);
    var _S1919 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( params_0.color_balance_0.brilliance_0.xyz, _S1918 );
    var _S1920 : DiffPair_float_0 = _d_dot_3(_S1917, _S1919);
    var brilliance_2 : f32 = 1.0f + _S1901.primal_0.brilliance_global_1 + _S1920.primal_0;
    var _S1921 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( params_0.color_balance_0.saturation_0.xyz, _S1918 );
    var _S1922 : DiffPair_float_0 = _d_dot_3(_S1917, _S1921);
    var saturation_5 : f32 = _S1901.primal_0.saturation_global_1 + _S1922.primal_0;
    var s_6 : f32 = _S1904 * _S1916.primal_0 + _S1907.primal_0 * _S1915.primal_0;
    var s_diff_s_1 : f32 = _S1905 * _S1916.primal_0 + _S1916.differential_0 * _S1904 + (_S1907.differential_0 * _S1915.primal_0 + _S1915.differential_0 * _S1907.primal_0);
    var _S1923 : DiffPair_float_0 = DiffPair_float_0( _S1913.primal_0 * saturation_5, _S1913.differential_0 * saturation_5 + (_S1901.differential_0.saturation_global_1 + _S1922.differential_0) * _S1913.primal_0 );
    var _S1924 : DiffPair_float_0 = DiffPair_float_0( - _S1913.primal_0, - _S1913.differential_0 );
    var _S1925 : DiffPair_float_0 = _d_max_1(_S1923, _S1924);
    var _S1926 : DiffPair_float_0 = DiffPair_float_0( _S1925.primal_0, _S1925.differential_0 );
    var _S1927 : DiffPair_float_0 = DiffPair_float_0( 1.5707963705062866f - _S1913.primal_0, 0.0f - _S1913.differential_0 );
    var _S1928 : DiffPair_float_0 = _d_min_1(_S1926, _S1927);
    var o_3 : f32 = s_6 * _S1928.primal_0;
    var s_diff_o_0 : f32 = s_diff_s_1 * _S1928.primal_0 + _S1928.differential_0 * s_6;
    var _S1929 : DiffPair_float_0 = DiffPair_float_0( s_6 * brilliance_2, s_diff_s_1 * brilliance_2 + (_S1901.differential_0.brilliance_global_1 + _S1920.differential_0) * s_6 );
    var _S1930 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S1931 : DiffPair_float_0 = _d_max_1(_S1929, _S1930);
    var _S1932 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S1931.primal_0 * _S1916.primal_0 - o_3 * _S1915.primal_0, _S1931.primal_0 * _S1915.primal_0 + o_3 * _S1916.primal_0), vec2<f32>(_S1931.differential_0 * _S1916.primal_0 + _S1916.differential_0 * _S1931.primal_0 - (s_diff_o_0 * _S1915.primal_0 + _S1915.differential_0 * o_3), _S1931.differential_0 * _S1915.primal_0 + _S1915.differential_0 * _S1931.primal_0 + (s_diff_o_0 * _S1916.primal_0 + _S1916.differential_0 * o_3)) );
    var _S1933 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(0.0f), vec2<f32>(0.0f) );
    var _S1934 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_max_vector_2(_S1932, _S1933);
    var _S1935 : DiffPair_float_0 = DiffPair_float_0( _S1910.primal_0, _S1910.differential_0 );
    var _S1936 : DiffPair_float_0 = s_fwd_lookup_gamut_0(_S1935);
    var _S1937 : f32 = _S1934.primal_0.x;
    var _S1938 : f32 = _S1934.differential_0.x;
    var sat_3 : f32;
    var s_diff_sat_0 : f32;
    if((_S1937 > 0.0f))
    {
        var _S1939 : f32 = _S1934.primal_0.y;
        var _S1940 : DiffPair_float_0 = DiffPair_float_0( _S1939 / _S1937, (_S1934.differential_0.y * _S1937 - _S1939 * _S1938) / (_S1937 * _S1937) );
        var _S1941 : DiffPair_float_0 = DiffPair_float_0( 0.80000001192092896f * _S1936.primal_0, _S1936.differential_0 * 0.80000001192092896f );
        var _S1942 : DiffPair_float_0 = DiffPair_float_0( _S1936.primal_0, _S1936.differential_0 );
        var _S1943 : DiffPair_float_0 = s_fwd_soft_clip_0(_S1940, _S1941, _S1942);
        sat_3 = _S1943.primal_0;
        s_diff_sat_0 = _S1943.differential_0;
    }
    else
    {
        sat_3 = _S1936.primal_0;
        s_diff_sat_0 = _S1936.differential_0;
    }
    var max_j_at_sat_3 : f32;
    var s_diff_max_j_at_sat_0 : f32;
    if((sat_3 > 0.0f))
    {
        var _S1944 : f32 = _S1934.primal_0.y;
        var _S1945 : f32 = (_S1934.differential_0.y * sat_3 - _S1944 * s_diff_sat_0) / (sat_3 * sat_3);
        max_j_at_sat_3 = _S1944 / sat_3;
        s_diff_max_j_at_sat_0 = _S1945;
    }
    else
    {
        max_j_at_sat_3 = _S1937;
        s_diff_max_j_at_sat_0 = _S1938;
    }
    var _S1946 : f32 = (_S1937 + max_j_at_sat_3) / 2.0f;
    var _S1947 : f32 = (_S1938 + s_diff_max_j_at_sat_0) * 0.5f;
    var _S1948 : f32 = (_S1934.primal_0.y + _S1937 * sat_3) / 2.0f;
    var _S1949 : f32 = (_S1934.differential_0.y + (_S1938 * sat_3 + s_diff_sat_0 * _S1937)) * 0.5f;
    var _S1950 : DiffPair_float_0 = _d_cos_1(_S1935);
    var _S1951 : DiffPair_float_0 = _d_sin_1(_S1935);
    var _S1952 : DiffPair_float_0 = DiffPair_float_0( _S1946, _S1947 );
    var _S1953 : DiffPair_float_0 = s_fwd_jz_to_iz_0(_S1952);
    var _S1954 : vec3<f32> = (((vec3<f32>(_S1953.primal_0, _S1948 * _S1950.primal_0, _S1948 * _S1951.primal_0)) * (mat3x3<f32>(1.0f, 0.13860504329204559f, 0.05804731696844101f, 1.0f, -0.13860504329204559f, -0.05804731696844101f, 1.0f, -0.096019245684146881f, -0.81189191341400146f))));
    var max_c_11 : f32;
    var s_diff_max_c_2 : f32;
    if(((_S1954.x) < 0.0f))
    {
        var _S1955 : f32 = - _S1953.primal_0;
        var _S1956 : f32 = 0.13860504329204559f * _S1950.primal_0 + 0.05804731696844101f * _S1951.primal_0;
        var _S1957 : DiffPair_float_0 = DiffPair_float_0( _S1955 / _S1956, (- _S1953.differential_0 * _S1956 - _S1955 * (_S1950.differential_0 * 0.13860504329204559f + _S1951.differential_0 * 0.05804731696844101f)) / (_S1956 * _S1956) );
        var _S1958 : DiffPair_float_0 = DiffPair_float_0( _S1948, _S1949 );
        var _S1959 : DiffPair_float_0 = _d_min_1(_S1957, _S1958);
        max_c_11 = _S1959.primal_0;
        s_diff_max_c_2 = _S1959.differential_0;
    }
    else
    {
        max_c_11 = _S1948;
        s_diff_max_c_2 = _S1949;
    }
    if(((_S1954.y) < 0.0f))
    {
        var _S1960 : f32 = - _S1953.primal_0;
        var _S1961 : f32 = -0.13860504329204559f * _S1950.primal_0 - 0.05804731696844101f * _S1951.primal_0;
        var _S1962 : DiffPair_float_0 = DiffPair_float_0( _S1960 / _S1961, (- _S1953.differential_0 * _S1961 - _S1960 * (_S1950.differential_0 * -0.13860504329204559f - _S1951.differential_0 * 0.05804731696844101f)) / (_S1961 * _S1961) );
        var _S1963 : DiffPair_float_0 = DiffPair_float_0( max_c_11, s_diff_max_c_2 );
        var _S1964 : DiffPair_float_0 = _d_min_1(_S1962, _S1963);
        max_c_11 = _S1964.primal_0;
        s_diff_max_c_2 = _S1964.differential_0;
    }
    if(((_S1954.z) < 0.0f))
    {
        var _S1965 : f32 = - _S1953.primal_0;
        var _S1966 : f32 = -0.096019245684146881f * _S1950.primal_0 - 0.81189191341400146f * _S1951.primal_0;
        var _S1967 : DiffPair_float_0 = DiffPair_float_0( _S1965 / _S1966, (- _S1953.differential_0 * _S1966 - _S1965 * (_S1950.differential_0 * -0.096019245684146881f - _S1951.differential_0 * 0.81189191341400146f)) / (_S1966 * _S1966) );
        var _S1968 : DiffPair_float_0 = DiffPair_float_0( max_c_11, s_diff_max_c_2 );
        var _S1969 : DiffPair_float_0 = _d_min_1(_S1967, _S1968);
        max_c_11 = _S1969.primal_0;
        s_diff_max_c_2 = _S1969.differential_0;
    }
    var _S1970 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S1946, max_c_11 * _S1950.primal_0, max_c_11 * _S1951.primal_0), vec3<f32>(_S1947, s_diff_max_c_2 * _S1950.primal_0 + _S1950.differential_0 * max_c_11, s_diff_max_c_2 * _S1951.primal_0 + _S1951.differential_0 * max_c_11) );
    var _S1971 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_jzazbz_to_xyz_0(_S1970);
    var _S1972 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S1971.primal_0, _S1971.differential_0 );
    return _S1972;
}

fn s_fwd_ucs_saturation_0( _S1973 : DiffPair_vectorx3Cfloatx2C3x3E_0,  _S1974 : DiffPair_vectorx3Cfloatx2C3x3E_0,  _S1975 : DiffPair_Grading_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S1976 : f32 = params_0.color_balance_0.l_white_0;
    var _S1977 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S1973.primal_0, _S1973.differential_0 );
    var _S1978 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_d65_xyz_to_xyy_0(_S1977);
    var _S1979 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S1978.primal_0, _S1978.differential_0 );
    var _S1980 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_xyy_to_ucs_jch_0(_S1979, params_0.color_balance_0.l_white_0);
    var _S1981 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S1980.primal_0, _S1980.differential_0 );
    var _S1982 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ucs_jch_to_hcb_0(_S1981);
    var _S1983 : f32 = _S1982.primal_0.y;
    var _S1984 : f32 = _S1982.differential_0.y;
    var _S1985 : f32 = _S1984 * _S1983;
    var _S1986 : f32 = _S1982.primal_0.z;
    var _S1987 : f32 = _S1982.differential_0.z;
    var _S1988 : f32 = _S1987 * _S1986;
    var _S1989 : DiffPair_float_0 = DiffPair_float_0( _S1983 * _S1983 + _S1986 * _S1986, _S1985 + _S1985 + (_S1988 + _S1988) );
    var _S1990 : DiffPair_float_0 = _d_sqrt_1(_S1989);
    var sin_t_4 : f32;
    var s_diff_sin_t_0 : f32;
    var cos_t_4 : f32;
    var s_diff_cos_t_0 : f32;
    if(((_S1990.primal_0) > 0.0f))
    {
        var _S1991 : f32 = _S1990.primal_0 * _S1990.primal_0;
        var _S1992 : f32 = (_S1984 * _S1990.primal_0 - _S1983 * _S1990.differential_0) / _S1991;
        var _S1993 : f32 = _S1986 / _S1990.primal_0;
        var _S1994 : f32 = (_S1987 * _S1990.primal_0 - _S1986 * _S1990.differential_0) / _S1991;
        sin_t_4 = _S1983 / _S1990.primal_0;
        s_diff_sin_t_0 = _S1992;
        cos_t_4 = _S1993;
        s_diff_cos_t_0 = _S1994;
    }
    else
    {
        sin_t_4 = 0.0f;
        s_diff_sin_t_0 = 0.0f;
        cos_t_4 = 0.0f;
        s_diff_cos_t_0 = 0.0f;
    }
    var _S1995 : DiffPair_float_0 = DiffPair_float_0( 1.00000000362749373e-15f, 0.0f );
    var _S1996 : DiffPair_float_0 = DiffPair_float_0( _S1983, _S1984 );
    var _S1997 : DiffPair_float_0 = _d_max_1(_S1995, _S1996);
    var w_4 : f32 = sin_t_4 * _S1983 + cos_t_4 * _S1986;
    var _S1998 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S1974.primal_0, _S1974.differential_0 );
    var _S1999 : vec3<f32> = vec3<f32>(0.0f);
    var _S2000 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( params_0.color_balance_0.saturation_0.xyz, _S1999 );
    var _S2001 : DiffPair_float_0 = _d_dot_3(_S1998, _S2000);
    var _S2002 : DiffPair_float_0 = DiffPair_float_0( 1.0f + _S1975.primal_0.saturation_global_1 + _S2001.primal_0, _S1975.differential_0.saturation_global_1 + _S2001.differential_0 );
    var _S2003 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S2004 : DiffPair_float_0 = _d_max_1(_S2002, _S2003);
    var _S2005 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( params_0.color_balance_0.brilliance_0.xyz, _S1999 );
    var _S2006 : DiffPair_float_0 = _d_dot_3(_S1998, _S2005);
    var _S2007 : DiffPair_float_0 = DiffPair_float_0( 1.0f + _S1975.primal_0.brilliance_global_1 + _S2006.primal_0, _S1975.differential_0.brilliance_global_1 + _S2006.differential_0 );
    var _S2008 : DiffPair_float_0 = _d_max_1(_S2007, _S2003);
    var _S2009 : f32 = _S1997.primal_0 * _S1997.primal_0;
    var _S2010 : f32 = _S1997.differential_0 * _S1997.primal_0;
    var _S2011 : f32 = _S2010 + _S2010;
    var _S2012 : f32 = w_4 * w_4;
    var _S2013 : f32 = (s_diff_sin_t_0 * _S1983 + _S1984 * sin_t_4 + (s_diff_cos_t_0 * _S1986 + _S1987 * cos_t_4)) * w_4;
    var _S2014 : f32 = _S2013 + _S2013;
    var _S2015 : DiffPair_float_0 = DiffPair_float_0( _S2009 + _S2012, _S2011 + _S2014 );
    var _S2016 : DiffPair_float_0 = _d_sqrt_1(_S2015);
    var max_a_3 : f32 = _S2016.primal_0 / _S1997.primal_0;
    var s_diff_max_a_0 : f32 = (_S2016.differential_0 * _S1997.primal_0 - _S2016.primal_0 * _S1997.differential_0) / _S2009;
    var _S2017 : DiffPair_float_0 = DiffPair_float_0( _S2004.primal_0, _S2004.differential_0 );
    var _S2018 : DiffPair_float_0 = DiffPair_float_0( 0.5f * max_a_3, s_diff_max_a_0 * 0.5f );
    var _S2019 : DiffPair_float_0 = DiffPair_float_0( max_a_3, s_diff_max_a_0 );
    var _S2020 : DiffPair_float_0 = s_fwd_soft_clip_0(_S2017, _S2018, _S2019);
    var _S2021 : f32 = _S2020.primal_0 - 1.0f;
    var p_prime_3 : f32 = _S2021 * _S1997.primal_0;
    var s_diff_p_prime_0 : f32 = _S2020.differential_0 * _S1997.primal_0 + _S1997.differential_0 * _S2021;
    var _S2022 : f32 = _S2020.differential_0 * _S2020.primal_0;
    var _S2023 : f32 = 1.0f - _S2020.primal_0 * _S2020.primal_0;
    var _S2024 : DiffPair_float_0 = DiffPair_float_0( _S2009 * _S2023 + _S2012, _S2011 * _S2023 + (0.0f - (_S2022 + _S2022)) * _S2009 + _S2014 );
    var _S2025 : DiffPair_float_0 = _d_max_1(_S2024, _S2003);
    var _S2026 : DiffPair_float_0 = DiffPair_float_0( _S2025.primal_0, _S2025.differential_0 );
    var _S2027 : DiffPair_float_0 = _d_sqrt_1(_S2026);
    var w_prime_3 : f32 = _S2027.primal_0 * _S2008.primal_0;
    var s_diff_w_prime_0 : f32 = _S2027.differential_0 * _S2008.primal_0 + _S2008.differential_0 * _S2027.primal_0;
    var _S2028 : DiffPair_float_0 = DiffPair_float_0( cos_t_4 * p_prime_3 + sin_t_4 * w_prime_3, s_diff_cos_t_0 * p_prime_3 + s_diff_p_prime_0 * cos_t_4 + (s_diff_sin_t_0 * w_prime_3 + s_diff_w_prime_0 * sin_t_4) );
    var _S2029 : DiffPair_float_0 = _d_max_1(_S2028, _S2003);
    var _S2030 : vec3<f32> = _S1982.primal_0;
    _S2030[i32(1)] = _S2029.primal_0;
    var _S2031 : vec3<f32> = _S1982.differential_0;
    _S2031[i32(1)] = _S2029.differential_0;
    var _S2032 : f32 = - sin_t_4;
    var _S2033 : DiffPair_float_0 = DiffPair_float_0( _S2032 * p_prime_3 + cos_t_4 * w_prime_3, - s_diff_sin_t_0 * p_prime_3 + s_diff_p_prime_0 * _S2032 + (s_diff_cos_t_0 * w_prime_3 + s_diff_w_prime_0 * cos_t_4) );
    var _S2034 : DiffPair_float_0 = _d_max_1(_S2033, _S2003);
    _S2030[i32(2)] = _S2034.primal_0;
    _S2031[i32(2)] = _S2034.differential_0;
    var _S2035 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2030, _S2031 );
    var _S2036 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ucs_hcb_to_jch_0(_S2035);
    var _S2037 : f32 = _S2036.primal_0.z;
    var _S2038 : f32 = _S2036.differential_0.z;
    var _S2039 : DiffPair_float_0 = DiffPair_float_0( _S2037, _S2038 );
    var _S2040 : DiffPair_float_0 = s_fwd_lookup_gamut_0(_S2039);
    var _S2041 : f32 = _S2036.primal_0.x;
    var _S2042 : f32 = _S2036.differential_0.x;
    var _S2043 : DiffPair_float_0 = DiffPair_float_0( _S2041 * _S1976, _S2042 * _S1976 );
    var _S2044 : DiffPair_float_0 = DiffPair_float_0( 0.65239977836608887f, 0.0f );
    var _S2045 : DiffPair_float_0 = pow0_forward_0(_S2043, _S2044);
    var _S2046 : f32 = 15.93299388885498f * _S2045.primal_0;
    var _S2047 : DiffPair_float_0 = DiffPair_float_0( _S2040.primal_0, _S2040.differential_0 );
    var _S2048 : DiffPair_float_0 = DiffPair_float_0( 0.60075569152832031f, 0.0f );
    var _S2049 : DiffPair_float_0 = pow0_forward_0(_S2047, _S2048);
    var _S2050 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S2041, _S2046 * _S2049.primal_0 / _S1976, _S2037), vec3<f32>(_S2042, (_S2045.differential_0 * 15.93299388885498f * _S2049.primal_0 + _S2049.differential_0 * _S2046) / _S1976, _S2038) );
    var _S2051 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ucs_jch_to_hsb_0(_S2050);
    var _S2052 : f32 = _S2030.z;
    var _S2053 : f32 = _S2031.z;
    var saturation_6 : f32;
    var s_diff_saturation_0 : f32;
    if((_S2052 > 0.0f))
    {
        var _S2054 : f32 = _S2030.y;
        var _S2055 : f32 = (_S2031.y * _S2052 - _S2054 * _S2053) / (_S2052 * _S2052);
        saturation_6 = _S2054 / _S2052;
        s_diff_saturation_0 = _S2055;
    }
    else
    {
        saturation_6 = 0.0f;
        s_diff_saturation_0 = 0.0f;
    }
    var _S2056 : f32 = _S2051.primal_0.y;
    var _S2057 : f32 = _S2051.differential_0.y;
    var _S2058 : DiffPair_float_0 = DiffPair_float_0( saturation_6, s_diff_saturation_0 );
    var _S2059 : DiffPair_float_0 = DiffPair_float_0( 0.80000001192092896f * _S2056, _S2057 * 0.80000001192092896f );
    var _S2060 : DiffPair_float_0 = DiffPair_float_0( _S2056, _S2057 );
    var _S2061 : DiffPair_float_0 = s_fwd_soft_clip_0(_S2058, _S2059, _S2060);
    var _S2062 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S2030.x, _S2061.primal_0, _S2052), vec3<f32>(_S2031.x, _S2061.differential_0, _S2053) );
    var _S2063 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ucs_hsb_to_jch_0(_S2062);
    var _S2064 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2063.primal_0, _S2063.differential_0 );
    var _S2065 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ucs_jch_to_xyy_0(_S2064, _S1976);
    var _S2066 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2065.primal_0, _S2065.differential_0 );
    var _S2067 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_xyy_to_xyz_0(_S2066);
    var _S2068 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2067.primal_0, _S2067.differential_0 );
    return _S2068;
}

fn s_fwd_color_balance_0( _S2069 : vec3<f32>,  _S2070 : DiffPair_Grading_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var output_matrix_3 : mat3x3<f32> = mat3x3<f32>(params_0.color_balance_0.output_r0_0.xyz, params_0.color_balance_0.output_r1_0.xyz, params_0.color_balance_0.output_r2_0.xyz);
    var _S2071 : vec3<f32> = vec3<f32>(0.0f);
    var s_diff_output_matrix_0 : mat3x3<f32> = mat3x3<f32>(_S2071, _S2071, _S2071);
    var _S2072 : vec4<f32> = input_ych_1(_S2069);
    var _S2073 : f32 = _S2072.x;
    var _S2074 : DiffPair_float_0 = DiffPair_float_0( _S2073, 0.0f );
    var _S2075 : DiffPair_float_0 = DiffPair_float_0( 0.41012057662010193f, 0.0f );
    var _S2076 : DiffPair_float_0 = pow0_forward_0(_S2074, _S2075);
    var _S2077 : DiffPair_float_0 = DiffPair_float_0( _S2076.primal_0, _S2076.differential_0 );
    var _S2078 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_opacity_masks_0(_S2077);
    var _S2079 : f32 = _S2072.y;
    var _S2080 : f32 = _S2072.z;
    var _S2081 : f32 = _S2072.w;
    var ych_7 : vec4<f32> = vec4<f32>(_S2073, _S2079, params_0.color_balance_0.hue_cos_0 * _S2080 - params_0.color_balance_0.hue_sin_0 * _S2081, params_0.color_balance_0.hue_sin_0 * _S2080 + params_0.color_balance_0.hue_cos_0 * _S2081);
    const s_diff_ych_0 : vec4<f32> = vec4<f32>(0.0f, 0.0f, 0.0f, 0.0f);
    var _S2082 : f32 = params_0.color_balance_0.vibrance_0;
    var vibrance_4 : f32;
    var s_diff_vibrance_0 : f32;
    if((params_0.color_balance_0.vibrance_0) != 0.0f)
    {
        var _S2083 : DiffPair_float_0 = DiffPair_float_0( _S2082, 0.0f );
        var _S2084 : DiffPair_float_0 = _d_abs_0(_S2083);
        var _S2085 : DiffPair_float_0 = DiffPair_float_0( _S2079, 0.0f );
        var _S2086 : DiffPair_float_0 = DiffPair_float_0( _S2084.primal_0, _S2084.differential_0 );
        var _S2087 : DiffPair_float_0 = pow0_forward_0(_S2085, _S2086);
        var _S2088 : f32 = (0.0f - _S2087.differential_0) * _S2082;
        vibrance_4 = _S2082 * (1.0f - _S2087.primal_0);
        s_diff_vibrance_0 = _S2088;
    }
    else
    {
        vibrance_4 = 0.0f;
        s_diff_vibrance_0 = 0.0f;
    }
    var _S2089 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2078.primal_0, _S2078.differential_0 );
    var _S2090 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( params_0.color_balance_0.chroma_0.xyz, _S2071 );
    var _S2091 : DiffPair_float_0 = _d_dot_3(_S2089, _S2090);
    var _S2092 : DiffPair_float_0 = DiffPair_float_0( 1.0f + _S2070.primal_0.chroma_global_1 + _S2091.primal_0 + vibrance_4, _S2070.differential_0.chroma_global_1 + _S2091.differential_0 + s_diff_vibrance_0 );
    var _S2093 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S2094 : DiffPair_float_0 = _d_max_1(_S2092, _S2093);
    var _S2095 : f32 = _S2079 * _S2094.primal_0;
    var _S2096 : f32 = _S2094.differential_0 * _S2079;
    var _S2097 : vec4<f32> = ych_7;
    _S2097[i32(1)] = _S2095;
    var _S2098 : vec4<f32> = s_diff_ych_0;
    _S2098[i32(1)] = _S2096;
    var _S2099 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S2097, _S2098 );
    var _S2100 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_gamut_check_yrg_0(_S2099);
    var _S2101 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S2100.primal_0, _S2100.differential_0 );
    var _S2102 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ych_to_yrg_0(_S2101);
    var _S2103 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2102.primal_0, _S2102.differential_0 );
    var _S2104 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_yrg_to_lms_0(_S2103);
    var _S2105 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var rgb_6 : vec3<f32> = (((_S2104.primal_0) * (mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f)))) + params_0.color_balance_0.global_0.xyz;
    var _S2106 : f32 = _S2078.primal_0.z;
    var _S2107 : f32 = _S2078.differential_0.z;
    var _S2108 : f32 = _S2078.primal_0.x;
    var _S2109 : f32 = _S2078.differential_0.x;
    var _S2110 : vec3<f32> = params_0.color_balance_0.shadows_0.xyz;
    var _S2111 : vec3<f32> = vec3<f32>((1.0f - _S2108)) + vec3<f32>(_S2108) * _S2110;
    var _S2112 : vec3<f32> = vec3<f32>((1.0f - _S2106));
    var _S2113 : vec3<f32> = params_0.color_balance_0.highlights_0.xyz;
    var _S2114 : vec3<f32> = _S2112 * _S2111 + vec3<f32>(_S2106) * _S2113;
    var rgb_7 : vec3<f32> = rgb_6 * _S2114;
    var s_diff_rgb_0 : vec3<f32> = ((((_S2104.primal_0) * (_S2105))) + (((_S2104.differential_0) * (mat3x3<f32>(1.0877193212509155f, -0.66666668653488159f, 0.020618559792637825f, -0.087719298899173737f, 1.6666666269302368f, -0.051546391099691391f, 0.0f, 0.0f, 1.0309278964996338f))))) * _S2114 + (vec3<f32>((0.0f - _S2107)) * _S2111 + (vec3<f32>((0.0f - _S2109)) + vec3<f32>(_S2109) * _S2110) * _S2112 + vec3<f32>(_S2107) * _S2113) * rgb_6;
    var _S2115 : f32 = params_0.color_balance_0.white_fulcrum_0;
    if(((rgb_7.x) < 0.0f))
    {
        vibrance_4 = -1.0f;
    }
    else
    {
        vibrance_4 = 1.0f;
    }
    if(((rgb_7.y) < 0.0f))
    {
        s_diff_vibrance_0 = -1.0f;
    }
    else
    {
        s_diff_vibrance_0 = 1.0f;
    }
    var _S2116 : f32;
    if(((rgb_7.z) < 0.0f))
    {
        _S2116 = -1.0f;
    }
    else
    {
        _S2116 = 1.0f;
    }
    var sign_1 : vec3<f32> = vec3<f32>(vibrance_4, s_diff_vibrance_0, _S2116);
    var _S2117 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( rgb_7, s_diff_rgb_0 );
    var _S2118 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_abs_vector_3(_S2117);
    var _S2119 : vec3<f32> = vec3<f32>(_S2115);
    var _S2120 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2118.primal_0 / _S2119, _S2118.differential_0 / _S2119 );
    var _S2121 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( params_0.color_balance_0.midtones_0.xyz, _S2071 );
    var _S2122 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_bounded_pow_1(_S2120, _S2121);
    var rgb_8 : vec3<f32> = sign_1 * _S2122.primal_0 * _S2119;
    var _S2123 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( (((rgb_8) * (mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f)))), (((rgb_8) * (_S2105))) + (((_S2122.differential_0 * sign_1 * _S2119) * (mat3x3<f32>(0.94999998807907104f, 0.37999999523162842f, 0.0f, 0.05000000074505806f, 0.62000000476837158f, 0.029999999329447746f, 0.0f, 0.0f, 0.97000002861022949f)))) );
    var _S2124 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_lms_to_yrg_0(_S2123);
    var _S2125 : DiffPair_float_0 = DiffPair_float_0( _S2124.primal_0.x / _S2115, _S2124.differential_0.x / _S2115 );
    var _S2126 : DiffPair_float_0 = _d_max_1(_S2125, _S2093);
    var _S2127 : DiffPair_float_0 = DiffPair_float_0( _S2126.primal_0, _S2126.differential_0 );
    var _S2128 : DiffPair_float_0 = DiffPair_float_0( params_0.color_balance_0.midtones_y_0, 0.0f );
    var _S2129 : DiffPair_float_0 = s_fwd_bounded_pow_0(_S2127, _S2128);
    var _S2130 : f32 = _S2129.primal_0 * _S2115;
    var _S2131 : f32 = _S2129.differential_0 * _S2115;
    var xyz_6 : vec3<f32> = _S2124.primal_0;
    xyz_6[i32(0)] = _S2130;
    var s_diff_xyz_0 : vec3<f32> = _S2124.differential_0;
    s_diff_xyz_0[i32(0)] = _S2131;
    var _S2132 : DiffPair_float_0 = DiffPair_float_0( xyz_6.x / params_0.color_balance_0.grey_fulcrum_0, s_diff_xyz_0.x / params_0.color_balance_0.grey_fulcrum_0 );
    var _S2133 : DiffPair_float_0 = DiffPair_float_0( _S2070.primal_0.contrast_1, _S2070.differential_0.contrast_1 );
    var _S2134 : DiffPair_float_0 = s_fwd_bounded_pow_0(_S2132, _S2133);
    var _S2135 : f32 = _S2134.differential_0 * params_0.color_balance_0.grey_fulcrum_0;
    xyz_6[i32(0)] = params_0.color_balance_0.grey_fulcrum_0 * _S2134.primal_0;
    s_diff_xyz_0[i32(0)] = _S2135;
    var _S2136 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( xyz_6, s_diff_xyz_0 );
    var _S2137 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_yrg_to_lms_0(_S2136);
    var _S2138 : vec3<f32> = (((_S2137.primal_0) * (mat3x3<f32>(1.8079465627670288f, -1.299716591835022f, 0.34785878658294678f, 0.61783957481384277f, 0.39595451951026917f, -0.0410468690097332f, -0.12546959519386292f, 0.20478038489818573f, 1.7427418231964111f))));
    var _S2139 : vec3<f32> = (((_S2137.primal_0) * (_S2105))) + (((_S2137.differential_0) * (mat3x3<f32>(1.8079465627670288f, -1.299716591835022f, 0.34785878658294678f, 0.61783957481384277f, 0.39595451951026917f, -0.0410468690097332f, -0.12546959519386292f, 0.20478038489818573f, 1.7427418231964111f))));
    if((params_0.color_balance_0.saturation_formula_0) == u32(0))
    {
        var _S2140 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2138, _S2139 );
        var _S2141 : DiffPair_Grading_0 = DiffPair_Grading_0( _S2070.primal_0, _S2070.differential_0 );
        var _S2142 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_jzazbz_saturation_0(_S2140, _S2089, _S2141);
        xyz_6 = _S2142.primal_0;
        s_diff_xyz_0 = _S2142.differential_0;
    }
    else
    {
        var _S2143 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2138, _S2139 );
        var _S2144 : DiffPair_Grading_0 = DiffPair_Grading_0( _S2070.primal_0, _S2070.differential_0 );
        var _S2145 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_ucs_saturation_0(_S2143, _S2089, _S2144);
        xyz_6 = _S2145.primal_0;
        s_diff_xyz_0 = _S2145.differential_0;
    }
    var _S2146 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( (((xyz_6) * (output_matrix_3))), (((xyz_6) * (s_diff_output_matrix_0))) + (((s_diff_xyz_0) * (output_matrix_3))) );
    var _S2147 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0f), _S2071 );
    var _S2148 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_max_vector_3(_S2146, _S2147);
    var _S2149 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S2148.primal_0, _S2148.differential_0 );
    return _S2149;
}

@compute
@workgroup_size(16, 16, 1)
fn colorbalancergb_forward_diff(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S2150 : u32 = id_2.x;
    var _S2151 : bool;
    if((_S2150 >= (params_0.pass_0.width_0)))
    {
        _S2151 = true;
    }
    else
    {
        _S2151 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S2151)
    {
        return;
    }
    var i_5 : u32 = id_2.y * params_0.pass_0.width_0 + _S2150;
    var v_0 : vec4<f32> = derivative_in_0[i_5];
    var direction_0 : Grading_0;
    direction_0.chroma_global_1 = v_0.x;
    direction_0.contrast_1 = v_0.y;
    direction_0.saturation_global_1 = v_0.z;
    direction_0.brilliance_global_1 = v_0.w;
    var _S2152 : DiffPair_Grading_0 = DiffPair_Grading_0( grading_0(), direction_0 );
    derivative_out_0[i_5] = vec4<f32>(s_fwd_color_balance_0(input_0[i_5].xyz, _S2152).differential_0, 0.0f);
    return;
}

