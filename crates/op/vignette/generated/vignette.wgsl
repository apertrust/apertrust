// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/vignette.c)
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

// Generated from slang/vignette.slang by tools/build-kernels.sh. Do not edit.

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

struct VignetteParams_std140_0
{
    @align(16) scale_1 : f32,
    @align(4) falloff_scale_0 : f32,
    @align(8) brightness_0 : f32,
    @align(4) saturation_0 : f32,
    @align(16) center_x_0 : f32,
    @align(4) center_y_0 : f32,
    @align(8) whratio_0 : f32,
    @align(4) shape_0 : f32,
    @align(16) autoratio_0 : u32,
    @align(4) unbound_0 : u32,
    @align(8) bypass_0 : u32,
    @align(4) pad1_0 : u32,
    @align(16) gradient_0 : vec4<u32>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) vignette_0 : VignetteParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

struct Tuple_0
{
     value0_0 : f32,
};

fn pow0_0( x_0 : f32,  y_0 : f32) -> f32
{
    if((x_0 <= 0.0f))
    {
        return 0.0f;
    }
    return pow(x_0, y_0);
}

fn s_apply_pow0_0( x_1 : f32,  y_1 : f32) -> Tuple_0
{
    var _S1 : Tuple_0 = Tuple_0( pow0_0(x_1, y_1) );
    return _S1;
}

struct s_bwdCallableCtx_pow0_0
{
     _S2 : f32,
     _S3 : f32,
};

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn pow0_backward_0( x_2 : ptr<function, DiffPair_float_0>,  y_2 : ptr<function, DiffPair_float_0>,  d_out_0 : f32)
{
    if((((*x_2).primal_0) <= 0.0f))
    {
        (*x_2).primal_0 = (*x_2).primal_0;
        (*x_2).differential_0 = 0.0f;
        (*y_2).primal_0 = (*y_2).primal_0;
        (*y_2).differential_0 = 0.0f;
        return;
    }
    var d_x_0 : f32 = d_out_0 * (*y_2).primal_0 * pow((*x_2).primal_0, (*y_2).primal_0 - 1.0f);
    var d_y_0 : f32 = d_out_0 * pow((*x_2).primal_0, (*y_2).primal_0) * log((*x_2).primal_0);
    (*x_2).primal_0 = (*x_2).primal_0;
    (*x_2).differential_0 = d_x_0;
    (*y_2).primal_0 = (*y_2).primal_0;
    (*y_2).differential_0 = d_y_0;
    return;
}

fn s_bwdProp_pow0_0( ctx_0 : s_bwdCallableCtx_pow0_0,  d_x_1 : ptr<function, f32>,  d_y_1 : ptr<function, f32>,  d_out_1 : f32)
{
    var _S4 : DiffPair_float_0;
    _S4.primal_0 = ctx_0._S2;
    var _S5 : DiffPair_float_0;
    _S5.primal_0 = ctx_0._S3;
    pow0_backward_0(&(_S4), &(_S5), d_out_1);
    (*d_x_1) = _S4.differential_0;
    (*d_y_1) = _S5.differential_0;
    return;
}

struct Tuple_1
{
     value0_1 : vec2<f32>,
};

fn s_apply_abs_0( x_3 : vec2<f32>) -> Tuple_1
{
    var _S6 : Tuple_1 = Tuple_1( abs(x_3) );
    return _S6;
}

struct s_bwdCallableCtx_abs_0
{
     _S7 : vec2<f32>,
};

struct DiffPair_vectorx3Cfloatx2C2x3E_0
{
     primal_0 : vec2<f32>,
     differential_0 : vec2<f32>,
};

fn _d_abs_vector_0( dpx_0 : ptr<function, DiffPair_vectorx3Cfloatx2C2x3E_0>,  dOut_0 : vec2<f32>)
{
    var _S8 : vec2<f32> = vec2<f32>(0.0f);
    var _S9 : vec2<f32> = select(select(vec2<f32>(-1.0f), _S8, ((*dpx_0).primal_0) == _S8), vec2<f32>(1.0f), (((*dpx_0).primal_0) > _S8)) * dOut_0;
    (*dpx_0).primal_0 = (*dpx_0).primal_0;
    (*dpx_0).differential_0 = _S9;
    return;
}

fn s_bwdProp_abs_0( ctx_1 : s_bwdCallableCtx_abs_0,  d_x_2 : ptr<function, vec2<f32>>,  d_out_2 : vec2<f32>)
{
    var _S10 : DiffPair_vectorx3Cfloatx2C2x3E_0;
    _S10.primal_0 = ctx_1._S7;
    _d_abs_vector_0(&(_S10), d_out_2);
    (*d_x_2) = _S10.differential_0;
    return;
}

struct Tuple_2
{
     value0_2 : vec3<f32>,
};

fn s_apply_clamp_0( x_4 : vec3<f32>,  minBound_0 : vec3<f32>,  maxBound_0 : vec3<f32>) -> Tuple_2
{
    var _S11 : Tuple_2 = Tuple_2( clamp(x_4, minBound_0, maxBound_0) );
    return _S11;
}

struct s_bwdCallableCtx_clamp_0
{
     _S12 : vec3<f32>,
     _S13 : vec3<f32>,
     _S14 : vec3<f32>,
};

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn _d_clamp_0( dpx_1 : ptr<function, DiffPair_float_0>,  dpMin_0 : ptr<function, DiffPair_float_0>,  dpMax_0 : ptr<function, DiffPair_float_0>,  dOut_1 : f32)
{
    var _S15 : DiffPair_float_0 = (*dpx_1);
    var _S16 : bool;
    if((((*dpx_1).primal_0) >= ((*dpMin_0).primal_0)))
    {
        _S16 = (((*dpx_1).primal_0) <= ((*dpMax_0).primal_0));
    }
    else
    {
        _S16 = false;
    }
    var _S17 : f32;
    if(_S16)
    {
        _S17 = dOut_1;
    }
    else
    {
        _S17 = 0.0f;
    }
    (*dpx_1).primal_0 = _S15.primal_0;
    (*dpx_1).differential_0 = _S17;
    var _S18 : DiffPair_float_0 = (*dpMin_0);
    if(((_S15.primal_0) < ((*dpMin_0).primal_0)))
    {
        _S17 = dOut_1;
    }
    else
    {
        _S17 = 0.0f;
    }
    (*dpMin_0).primal_0 = _S18.primal_0;
    (*dpMin_0).differential_0 = _S17;
    var _S19 : DiffPair_float_0 = (*dpMax_0);
    if((((*dpx_1).primal_0) > ((*dpMax_0).primal_0)))
    {
        _S17 = dOut_1;
    }
    else
    {
        _S17 = 0.0f;
    }
    (*dpMax_0).primal_0 = _S19.primal_0;
    (*dpMax_0).differential_0 = _S17;
    return;
}

fn _d_clamp_vector_0( dpx_2 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dpy_0 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dpz_0 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_2 : vec3<f32>)
{
    var left_dp_0 : DiffPair_float_0;
    left_dp_0.primal_0 = (*dpx_2).primal_0[i32(0)];
    left_dp_0.differential_0 = 0.0f;
    var middle_dp_0 : DiffPair_float_0;
    middle_dp_0.primal_0 = (*dpy_0).primal_0[i32(0)];
    middle_dp_0.differential_0 = 0.0f;
    var right_dp_0 : DiffPair_float_0;
    right_dp_0.primal_0 = (*dpz_0).primal_0[i32(0)];
    right_dp_0.differential_0 = 0.0f;
    _d_clamp_0(&(left_dp_0), &(middle_dp_0), &(right_dp_0), dOut_2[i32(0)]);
    var left_d_result_0 : vec3<f32>;
    left_d_result_0[i32(0)] = left_dp_0.differential_0;
    var middle_d_result_0 : vec3<f32>;
    middle_d_result_0[i32(0)] = middle_dp_0.differential_0;
    var right_d_result_0 : vec3<f32>;
    right_d_result_0[i32(0)] = right_dp_0.differential_0;
    var left_dp_1 : DiffPair_float_0;
    left_dp_1.primal_0 = (*dpx_2).primal_0[i32(1)];
    left_dp_1.differential_0 = 0.0f;
    var middle_dp_1 : DiffPair_float_0;
    middle_dp_1.primal_0 = (*dpy_0).primal_0[i32(1)];
    middle_dp_1.differential_0 = 0.0f;
    var right_dp_1 : DiffPair_float_0;
    right_dp_1.primal_0 = (*dpz_0).primal_0[i32(1)];
    right_dp_1.differential_0 = 0.0f;
    _d_clamp_0(&(left_dp_1), &(middle_dp_1), &(right_dp_1), dOut_2[i32(1)]);
    left_d_result_0[i32(1)] = left_dp_1.differential_0;
    middle_d_result_0[i32(1)] = middle_dp_1.differential_0;
    right_d_result_0[i32(1)] = right_dp_1.differential_0;
    var left_dp_2 : DiffPair_float_0;
    left_dp_2.primal_0 = (*dpx_2).primal_0[i32(2)];
    left_dp_2.differential_0 = 0.0f;
    var middle_dp_2 : DiffPair_float_0;
    middle_dp_2.primal_0 = (*dpy_0).primal_0[i32(2)];
    middle_dp_2.differential_0 = 0.0f;
    var right_dp_2 : DiffPair_float_0;
    right_dp_2.primal_0 = (*dpz_0).primal_0[i32(2)];
    right_dp_2.differential_0 = 0.0f;
    _d_clamp_0(&(left_dp_2), &(middle_dp_2), &(right_dp_2), dOut_2[i32(2)]);
    left_d_result_0[i32(2)] = left_dp_2.differential_0;
    middle_d_result_0[i32(2)] = middle_dp_2.differential_0;
    right_d_result_0[i32(2)] = right_dp_2.differential_0;
    (*dpx_2).primal_0 = (*dpx_2).primal_0;
    (*dpx_2).differential_0 = left_d_result_0;
    (*dpy_0).primal_0 = (*dpy_0).primal_0;
    (*dpy_0).differential_0 = middle_d_result_0;
    (*dpz_0).primal_0 = (*dpz_0).primal_0;
    (*dpz_0).differential_0 = right_d_result_0;
    return;
}

fn s_bwdProp_clamp_0( ctx_2 : s_bwdCallableCtx_clamp_0,  d_x_3 : ptr<function, vec3<f32>>,  d_minBound_0 : ptr<function, vec3<f32>>,  d_maxBound_0 : ptr<function, vec3<f32>>,  d_out_3 : vec3<f32>)
{
    var _S20 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S20.primal_0 = ctx_2._S12;
    var _S21 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S21.primal_0 = ctx_2._S13;
    var _S22 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S22.primal_0 = ctx_2._S14;
    _d_clamp_vector_0(&(_S20), &(_S21), &(_S22), d_out_3);
    (*d_x_3) = _S20.differential_0;
    (*d_minBound_0) = _S21.differential_0;
    (*d_maxBound_0) = _S22.differential_0;
    return;
}

struct Tuple_3
{
     value0_3 : f32,
};

fn s_apply_cos_0( x_5 : f32) -> Tuple_3
{
    var _S23 : Tuple_3 = Tuple_3( cos(x_5) );
    return _S23;
}

struct s_bwdCallableCtx_cos_0
{
     _S24 : f32,
};

fn _d_cos_0( dpx_3 : ptr<function, DiffPair_float_0>,  dOut_3 : f32)
{
    var _S25 : f32 = - sin((*dpx_3).primal_0) * dOut_3;
    (*dpx_3).primal_0 = (*dpx_3).primal_0;
    (*dpx_3).differential_0 = _S25;
    return;
}

fn s_bwdProp_cos_0( ctx_3 : s_bwdCallableCtx_cos_0,  d_x_4 : ptr<function, f32>,  d_out_4 : f32)
{
    var _S26 : DiffPair_float_0;
    _S26.primal_0 = ctx_3._S24;
    _d_cos_0(&(_S26), d_out_4);
    (*d_x_4) = _S26.differential_0;
    return;
}

struct Tuple_4
{
     value0_4 : f32,
};

fn s_apply_clamp_1( x_6 : f32,  minBound_1 : f32,  maxBound_1 : f32) -> Tuple_4
{
    var _S27 : Tuple_4 = Tuple_4( clamp(x_6, minBound_1, maxBound_1) );
    return _S27;
}

struct s_bwdCallableCtx_clamp_1
{
     _S28 : f32,
     _S29 : f32,
     _S30 : f32,
};

fn s_bwdProp_clamp_1( ctx_4 : s_bwdCallableCtx_clamp_1,  d_x_5 : ptr<function, f32>,  d_minBound_1 : ptr<function, f32>,  d_maxBound_1 : ptr<function, f32>,  d_out_5 : f32)
{
    var _S31 : DiffPair_float_0;
    _S31.primal_0 = ctx_4._S28;
    var _S32 : DiffPair_float_0;
    _S32.primal_0 = ctx_4._S29;
    var _S33 : DiffPair_float_0;
    _S33.primal_0 = ctx_4._S30;
    _d_clamp_0(&(_S31), &(_S32), &(_S33), d_out_5);
    (*d_x_5) = _S31.differential_0;
    (*d_minBound_1) = _S32.differential_0;
    (*d_maxBound_1) = _S33.differential_0;
    return;
}

struct Tuple_5
{
     value0_5 : f32,
};

fn s_apply_min_0( x_7 : f32,  y_3 : f32) -> Tuple_5
{
    var _S34 : Tuple_5 = Tuple_5( min(x_7, y_3) );
    return _S34;
}

struct s_bwdCallableCtx_min_0
{
     _S35 : f32,
     _S36 : f32,
};

fn _d_min_0( dpx_4 : ptr<function, DiffPair_float_0>,  dpy_1 : ptr<function, DiffPair_float_0>,  dOut_4 : f32)
{
    var _S37 : DiffPair_float_0 = (*dpx_4);
    var _S38 : f32;
    if((((*dpx_4).primal_0) < ((*dpy_1).primal_0)))
    {
        _S38 = dOut_4;
    }
    else
    {
        if((((*dpx_4).primal_0) > ((*dpy_1).primal_0)))
        {
            _S38 = 0.0f;
        }
        else
        {
            _S38 = 0.5f * dOut_4;
        }
    }
    (*dpx_4).primal_0 = _S37.primal_0;
    (*dpx_4).differential_0 = _S38;
    var _S39 : DiffPair_float_0 = (*dpy_1);
    if((((*dpy_1).primal_0) < (_S37.primal_0)))
    {
        _S38 = dOut_4;
    }
    else
    {
        if((((*dpy_1).primal_0) > ((*dpx_4).primal_0)))
        {
            _S38 = 0.0f;
        }
        else
        {
            _S38 = 0.5f * dOut_4;
        }
    }
    (*dpy_1).primal_0 = _S39.primal_0;
    (*dpy_1).differential_0 = _S38;
    return;
}

fn s_bwdProp_min_0( ctx_5 : s_bwdCallableCtx_min_0,  d_x_6 : ptr<function, f32>,  d_y_2 : ptr<function, f32>,  d_out_6 : f32)
{
    var _S40 : DiffPair_float_0;
    _S40.primal_0 = ctx_5._S35;
    var _S41 : DiffPair_float_0;
    _S41.primal_0 = ctx_5._S36;
    _d_min_0(&(_S40), &(_S41), d_out_6);
    (*d_x_6) = _S40.differential_0;
    (*d_y_2) = _S41.differential_0;
    return;
}

struct Tuple_6
{
     value0_6 : f32,
};

fn s_apply_max_0( x_8 : f32,  y_4 : f32) -> Tuple_6
{
    var _S42 : Tuple_6 = Tuple_6( max(x_8, y_4) );
    return _S42;
}

struct s_bwdCallableCtx_max_0
{
     _S43 : f32,
     _S44 : f32,
};

fn _d_max_0( dpx_5 : ptr<function, DiffPair_float_0>,  dpy_2 : ptr<function, DiffPair_float_0>,  dOut_5 : f32)
{
    var _S45 : DiffPair_float_0 = (*dpx_5);
    var _S46 : f32;
    if((((*dpx_5).primal_0) > ((*dpy_2).primal_0)))
    {
        _S46 = dOut_5;
    }
    else
    {
        if((((*dpx_5).primal_0) < ((*dpy_2).primal_0)))
        {
            _S46 = 0.0f;
        }
        else
        {
            _S46 = 0.5f * dOut_5;
        }
    }
    (*dpx_5).primal_0 = _S45.primal_0;
    (*dpx_5).differential_0 = _S46;
    var _S47 : DiffPair_float_0 = (*dpy_2);
    if((((*dpy_2).primal_0) > (_S45.primal_0)))
    {
        _S46 = dOut_5;
    }
    else
    {
        if((((*dpy_2).primal_0) < ((*dpx_5).primal_0)))
        {
            _S46 = 0.0f;
        }
        else
        {
            _S46 = 0.5f * dOut_5;
        }
    }
    (*dpy_2).primal_0 = _S47.primal_0;
    (*dpy_2).differential_0 = _S46;
    return;
}

fn s_bwdProp_max_0( ctx_6 : s_bwdCallableCtx_max_0,  d_x_7 : ptr<function, f32>,  d_y_3 : ptr<function, f32>,  d_out_7 : f32)
{
    var _S48 : DiffPair_float_0;
    _S48.primal_0 = ctx_6._S43;
    var _S49 : DiffPair_float_0;
    _S49.primal_0 = ctx_6._S44;
    _d_max_0(&(_S48), &(_S49), d_out_7);
    (*d_x_7) = _S48.differential_0;
    (*d_y_3) = _S49.differential_0;
    return;
}

struct Vignette_0
{
     scale_2 : f32,
     falloff_scale_1 : f32,
     brightness_1 : f32,
     saturation_1 : f32,
     center_0 : vec2<f32>,
     whratio_1 : f32,
     shape_1 : f32,
};

struct DiffPair_Vignette_0
{
     primal_0 : Vignette_0,
     differential_0 : Vignette_0,
};

struct Frame_0
{
     full_0 : vec2<f32>,
     scale_3 : f32,
     autoratio_1 : bool,
     unbound_1 : bool,
};

struct s_paramCtx_s_bwdCallableCtx_vignette_from_settings_0
{
     value0_7 : vec3<f32>,
     value1_0 : vec2<f32>,
     value2_0 : bool,
     value3_0 : Vignette_0,
     value4_0 : Frame_0,
};

struct s_bwdCallableCtx_vignette_from_settings_0
{
     value0_8 : s_paramCtx_s_bwdCallableCtx_vignette_from_settings_0,
};

struct Geometry_0
{
     scale_4 : vec2<f32>,
     center_1 : vec2<f32>,
     inner_0 : f32,
     falloff_0 : f32,
     exponent_0 : f32,
     root_0 : f32,
};

struct Tuple_7
{
     value0_9 : Geometry_0,
};

fn s_apply_geometry_0( _S50 : Vignette_0,  f_0 : Frame_0) -> Tuple_7
{
    var scale_5 : vec2<f32>;
    if(f_0.autoratio_1)
    {
        scale_5 = vec2<f32>(2.0f) / (f_0.full_0 * vec2<f32>(f_0.scale_3));
    }
    else
    {
        var basis_0 : f32 = 2.0f / (s_apply_max_0(f_0.full_0.x, f_0.full_0.y).value0_6 * f_0.scale_3);
        if(((_S50.whratio_1) <= 1.0f))
        {
            scale_5 = vec2<f32>(basis_0 / _S50.whratio_1, basis_0);
        }
        else
        {
            scale_5 = vec2<f32>(basis_0, basis_0 / (2.0f - _S50.whratio_1));
        }
    }
    var _S51 : Tuple_6 = s_apply_max_0(_S50.shape_1, 0.0010000000474974513f);
    var _S52 : vec2<f32> = (f_0.full_0 * vec2<f32>(0.5f) + _S50.center_0 * f_0.full_0 / vec2<f32>(2.0f)) * vec2<f32>(f_0.scale_3) * scale_5;
    var _S53 : f32 = _S50.scale_2 / 100.0f;
    var _S54 : f32 = s_apply_max_0(_S50.falloff_scale_1, 100.0f / s_apply_min_0(f_0.full_0.x, f_0.full_0.y).value0_5).value0_6 / 100.0f;
    var _S55 : f32 = 2.0f / _S51.value0_6;
    var _S56 : f32 = _S51.value0_6 / 2.0f;
    var _S57 : Tuple_7;
    _S57.value0_9.scale_4 = scale_5;
    _S57.value0_9.center_1 = _S52;
    _S57.value0_9.inner_0 = _S53;
    _S57.value0_9.falloff_0 = _S54;
    _S57.value0_9.exponent_0 = _S55;
    _S57.value0_9.root_0 = _S56;
    return _S57;
}

struct s_paramCtx_s_bwdCallableCtx_geometry_0
{
     value0_10 : Vignette_0,
     value1_1 : Frame_0,
};

struct s_bwdCallableCtx_geometry_0
{
     value0_11 : s_paramCtx_s_bwdCallableCtx_geometry_0,
};

struct s_paramCtx_s_bwdCallableCtx_vignette_0
{
     value0_12 : vec3<f32>,
     value1_2 : vec2<f32>,
     value2_1 : bool,
     value3_1 : Geometry_0,
     value4_1 : f32,
     value5_0 : f32,
     value6_0 : bool,
};

struct s_bwdCallableCtx_vignette_0
{
     value0_13 : s_paramCtx_s_bwdCallableCtx_vignette_0,
};

fn Vignette_x24_syn_dzero_0() -> Vignette_0
{
    var result_0 : Vignette_0;
    result_0.scale_2 = 0.0f;
    result_0.falloff_scale_1 = 0.0f;
    result_0.brightness_1 = 0.0f;
    result_0.saturation_1 = 0.0f;
    result_0.center_0 = vec2<f32>(0.0f);
    result_0.whratio_1 = 0.0f;
    result_0.shape_1 = 0.0f;
    return result_0;
}

struct s_paramCtx_s_bwdCallableCtx_weight_0
{
     value0_14 : vec2<f32>,
     value1_3 : Geometry_0,
};

struct s_paramCtx_s_bwdCallableCtx_shade_0
{
     value0_15 : vec3<f32>,
     value1_4 : f32,
     value2_2 : f32,
     value3_2 : f32,
     value4_2 : bool,
};

struct s_bwdCallableCtx_shade_0
{
     value0_16 : s_paramCtx_s_bwdCallableCtx_shade_0,
};

struct s_bwdCallableCtx_weight_0
{
     value0_17 : s_paramCtx_s_bwdCallableCtx_weight_0,
};

struct Tuple_8
{
     value0_18 : f32,
};

struct Tuple_9
{
     value0_19 : f32,
};

fn s_apply_ramp_0( position_0 : vec2<f32>,  _S58 : Geometry_0) -> Tuple_9
{
    var _S59 : Tuple_1 = s_apply_abs_0(position_0 * _S58.scale_4 - _S58.center_1);
    var _S60 : f32 = _S59.value0_1.x;
    var _S61 : f32 = _S59.value0_1.y;
    var _S62 : Tuple_6 = s_apply_max_0(_S60, _S61);
    var _S63 : Tuple_9;
    _S63.value0_19 = (_S62.value0_6 * s_apply_pow0_0(1.0f + s_apply_pow0_0(s_apply_min_0(_S60, _S61).value0_5 / s_apply_max_0(_S62.value0_6, 1.00000000317107685e-30f).value0_6, _S58.exponent_0).value0_0, _S58.root_0).value0_0 - _S58.inner_0) / _S58.falloff_0;
    return _S63;
}

fn s_apply_weight_0( position_1 : vec2<f32>,  _S64 : Geometry_0) -> Tuple_8
{
    var _S65 : Tuple_8;
    _S65.value0_18 = 0.5f - s_apply_cos_0(3.1415927410125732f * s_apply_clamp_1(s_apply_ramp_0(position_1, _S64).value0_19, 0.0f, 1.0f).value0_4).value0_3 / 2.0f;
    return _S65;
}

fn Geometry_x24_syn_dzero_0() -> Geometry_0
{
    var result_1 : Geometry_0;
    var _S66 : vec2<f32> = vec2<f32>(0.0f);
    result_1.scale_4 = _S66;
    result_1.center_1 = _S66;
    result_1.inner_0 = 0.0f;
    result_1.falloff_0 = 0.0f;
    result_1.exponent_0 = 0.0f;
    result_1.root_0 = 0.0f;
    return result_1;
}

fn s_bwdProp_shade_0( _S67 : s_bwdCallableCtx_shade_0,  _S68 : ptr<function, f32>,  _S69 : ptr<function, f32>,  _S70 : ptr<function, f32>,  _S71 : vec3<f32>)
{
    var _S72 : vec3<f32> = vec3<f32>(0.0f);
    var _S73 : bool = ((_S67.value0_16.value2_2) < 0.0f);
    var col_0 : vec3<f32>;
    if(_S73)
    {
        col_0 = _S67.value0_16.value0_15 * vec3<f32>((1.0f + _S67.value0_16.value1_4 * _S67.value0_16.value2_2));
    }
    else
    {
        col_0 = _S67.value0_16.value0_15 + vec3<f32>((_S67.value0_16.value1_4 * _S67.value0_16.value2_2));
    }
    var _S74 : bool = !_S67.value0_16.value4_2;
    var _S75 : s_bwdCallableCtx_clamp_0;
    if(_S74)
    {
        var _S76 : vec3<f32> = vec3<f32>(0.0f);
        var _S77 : vec3<f32> = vec3<f32>(1.0f);
        var _S78 : Tuple_2 = s_apply_clamp_0(col_0, _S76, _S77);
        var _S79 : s_bwdCallableCtx_clamp_0;
        _S79._S12 = col_0;
        _S79._S13 = _S76;
        _S79._S14 = _S77;
        col_0 = _S78.value0_2;
        _S75 = _S79;
    }
    else
    {
        _S75._S12 = _S72;
        _S75._S13 = _S72;
        _S75._S14 = _S72;
    }
    var _S80 : vec3<f32> = vec3<f32>(((col_0.x + col_0.y + col_0.z) / 3.0f)) - col_0;
    var _S81 : vec3<f32> = vec3<f32>((_S67.value0_16.value1_4 * _S67.value0_16.value3_2));
    var col_1 : vec3<f32> = col_0 - _S80 * _S81;
    var _S82 : s_bwdCallableCtx_clamp_0;
    if(_S74)
    {
        var _S83 : vec3<f32> = vec3<f32>(0.0f);
        var _S84 : vec3<f32> = vec3<f32>(1.0f);
        var _S85 : s_bwdCallableCtx_clamp_0;
        _S85._S12 = col_1;
        _S85._S13 = _S83;
        _S85._S14 = _S84;
        _S82 = _S85;
    }
    else
    {
        _S82._S12 = _S72;
        _S82._S13 = _S72;
        _S82._S14 = _S72;
    }
    if(_S74)
    {
        var _S86 : vec3<f32> = _S72;
        var _S87 : vec3<f32> = _S72;
        var _S88 : vec3<f32> = _S72;
        s_bwdProp_clamp_0(_S82, &(_S86), &(_S87), &(_S88), _S71);
        col_0 = _S86;
    }
    else
    {
        col_0 = _S71;
    }
    var _S89 : vec3<f32> = (vec3<f32>(0) - col_0);
    var _S90 : vec3<f32> = _S80 * _S89;
    var _S91 : f32 = _S90[i32(0)] + _S90[i32(1)] + _S90[i32(2)];
    var _S92 : vec3<f32> = _S81 * _S89;
    var _S93 : f32 = _S67.value0_16.value1_4 * _S91;
    var _S94 : f32 = _S67.value0_16.value3_2 * _S91;
    var _S95 : f32 = 0.3333333432674408f * (_S92[i32(0)] + _S92[i32(1)] + _S92[i32(2)]);
    var _S96 : vec3<f32> = col_0 + (vec3<f32>(0) - _S92) + vec3<f32>(_S95, _S95, _S95);
    if(_S74)
    {
        var _S97 : vec3<f32> = _S72;
        var _S98 : vec3<f32> = _S72;
        var _S99 : vec3<f32> = _S72;
        s_bwdProp_clamp_0(_S75, &(_S97), &(_S98), &(_S99), _S96);
        col_0 = _S97;
    }
    else
    {
        col_0 = _S96;
    }
    var _S100 : f32;
    var _S101 : f32;
    if(_S73)
    {
        var _S102 : vec3<f32> = _S67.value0_16.value0_15 * col_0;
        var _S103 : f32 = _S102[i32(0)] + _S102[i32(1)] + _S102[i32(2)];
        var _S104 : f32 = _S67.value0_16.value1_4 * _S103;
        _S100 = _S67.value0_16.value2_2 * _S103 + _S94;
        _S101 = _S104;
    }
    else
    {
        var _S105 : f32 = col_0[i32(0)] + col_0[i32(1)] + col_0[i32(2)];
        var _S106 : f32 = _S67.value0_16.value1_4 * _S105;
        _S100 = _S67.value0_16.value2_2 * _S105 + _S94;
        _S101 = _S106;
    }
    (*_S68) = _S100;
    (*_S69) = _S101;
    (*_S70) = _S93;
    return;
}

struct s_paramCtx_s_bwdCallableCtx_ramp_0
{
     value0_20 : vec2<f32>,
     value1_5 : Geometry_0,
};

struct s_bwdCallableCtx_ramp_0
{
     value0_21 : s_paramCtx_s_bwdCallableCtx_ramp_0,
};

fn Geometry_x24_syn_dadd_0( SLANG_anonymous_0_0 : Geometry_0,  SLANG_anonymous_1_0 : Geometry_0) -> Geometry_0
{
    var result_2 : Geometry_0;
    result_2.scale_4 = SLANG_anonymous_0_0.scale_4 + SLANG_anonymous_1_0.scale_4;
    result_2.center_1 = SLANG_anonymous_0_0.center_1 + SLANG_anonymous_1_0.center_1;
    result_2.inner_0 = SLANG_anonymous_0_0.inner_0 + SLANG_anonymous_1_0.inner_0;
    result_2.falloff_0 = SLANG_anonymous_0_0.falloff_0 + SLANG_anonymous_1_0.falloff_0;
    result_2.exponent_0 = SLANG_anonymous_0_0.exponent_0 + SLANG_anonymous_1_0.exponent_0;
    result_2.root_0 = SLANG_anonymous_0_0.root_0 + SLANG_anonymous_1_0.root_0;
    return result_2;
}

fn s_bwdProp_ramp_0( _S107 : s_bwdCallableCtx_ramp_0,  _S108 : ptr<function, Geometry_0>,  _S109 : f32)
{
    var _S110 : vec2<f32> = _S107.value0_21.value0_20 * _S107.value0_21.value1_5.scale_4 - _S107.value0_21.value1_5.center_1;
    var _S111 : Tuple_1 = s_apply_abs_0(_S110);
    var _S112 : s_bwdCallableCtx_abs_0;
    _S112._S7 = _S110;
    var _S113 : f32 = _S111.value0_1.x;
    var _S114 : f32 = _S111.value0_1.y;
    var _S115 : Tuple_6 = s_apply_max_0(_S113, _S114);
    var _S116 : s_bwdCallableCtx_max_0;
    _S116._S43 = _S113;
    _S116._S44 = _S114;
    var _S117 : Tuple_5 = s_apply_min_0(_S113, _S114);
    var _S118 : s_bwdCallableCtx_min_0;
    _S118._S35 = _S113;
    _S118._S36 = _S114;
    var _S119 : Tuple_6 = s_apply_max_0(_S115.value0_6, 1.00000000317107685e-30f);
    var _S120 : s_bwdCallableCtx_max_0;
    _S120._S43 = _S115.value0_6;
    _S120._S44 = 1.00000000317107685e-30f;
    var _S121 : f32 = _S117.value0_5 / _S119.value0_6;
    var _S122 : f32 = _S119.value0_6 * _S119.value0_6;
    var _S123 : Tuple_0 = s_apply_pow0_0(_S121, _S107.value0_21.value1_5.exponent_0);
    var _S124 : s_bwdCallableCtx_pow0_0;
    _S124._S2 = _S121;
    _S124._S3 = _S107.value0_21.value1_5.exponent_0;
    var _S125 : f32 = 1.0f + _S123.value0_0;
    var _S126 : Tuple_0 = s_apply_pow0_0(_S125, _S107.value0_21.value1_5.root_0);
    var _S127 : s_bwdCallableCtx_pow0_0;
    _S127._S2 = _S125;
    _S127._S3 = _S107.value0_21.value1_5.root_0;
    var _S128 : f32 = _S107.value0_21.value1_5.falloff_0;
    var _S129 : Geometry_0 = Geometry_x24_syn_dzero_0();
    var _S130 : f32 = _S109 / (_S128 * _S128);
    var _S131 : f32 = (_S115.value0_6 * _S126.value0_0 - _S107.value0_21.value1_5.inner_0) * - _S130;
    var s_diff_length_T_0 : f32 = _S107.value0_21.value1_5.falloff_0 * _S130;
    var _S132 : f32 = - s_diff_length_T_0;
    var _S133 : f32 = _S115.value0_6 * s_diff_length_T_0;
    var _S134 : f32 = _S126.value0_0 * s_diff_length_T_0;
    var _S135 : f32 = 0.0f;
    var _S136 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S127, &(_S135), &(_S136), _S133);
    var _S137 : f32 = 0.0f;
    var _S138 : f32 = 0.0f;
    s_bwdProp_pow0_0(_S124, &(_S137), &(_S138), _S135);
    var _S139 : f32 = _S137 / _S122;
    var _S140 : f32 = _S117.value0_5 * - _S139;
    var _S141 : f32 = _S119.value0_6 * _S139;
    var _S142 : f32 = 0.0f;
    var _S143 : f32 = 0.0f;
    s_bwdProp_max_0(_S120, &(_S142), &(_S143), _S140);
    var _S144 : f32 = 0.0f;
    var _S145 : f32 = 0.0f;
    s_bwdProp_min_0(_S118, &(_S144), &(_S145), _S141);
    var _S146 : f32 = _S134 + _S142;
    var _S147 : f32 = 0.0f;
    var _S148 : f32 = 0.0f;
    s_bwdProp_max_0(_S116, &(_S147), &(_S148), _S146);
    var _S149 : vec2<f32> = vec2<f32>(_S144 + _S147, _S145 + _S148);
    var _S150 : vec2<f32> = vec2<f32>(0.0f);
    s_bwdProp_abs_0(_S112, &(_S150), _S149);
    var _S151 : vec2<f32> = (vec2<f32>(0) - _S150);
    var _S152 : vec2<f32> = _S107.value0_21.value0_20 * _S150;
    var _S153 : Geometry_0 = _S129;
    _S153.falloff_0 = _S131;
    _S153.inner_0 = _S132;
    _S153.root_0 = _S136;
    _S153.exponent_0 = _S138;
    _S153.center_1 = _S151;
    _S153.scale_4 = _S152;
    (*_S108) = Geometry_x24_syn_dadd_0(_S129, _S153);
    return;
}

fn s_bwdProp_weight_0( _S154 : s_bwdCallableCtx_weight_0,  _S155 : ptr<function, Geometry_0>,  _S156 : f32)
{
    var _S157 : Tuple_9 = s_apply_ramp_0(_S154.value0_17.value0_14, _S154.value0_17.value1_3);
    var _S158 : s_paramCtx_s_bwdCallableCtx_ramp_0;
    _S158.value0_20 = _S154.value0_17.value0_14;
    _S158.value1_5 = _S154.value0_17.value1_3;
    var _S159 : s_bwdCallableCtx_ramp_0 = s_bwdCallableCtx_ramp_0( _S158 );
    var _S160 : Tuple_4 = s_apply_clamp_1(_S157.value0_19, 0.0f, 1.0f);
    var _S161 : s_bwdCallableCtx_clamp_1;
    _S161._S28 = _S157.value0_19;
    _S161._S29 = 0.0f;
    _S161._S30 = 1.0f;
    var _S162 : s_bwdCallableCtx_cos_0;
    _S162._S24 = 3.1415927410125732f * _S160.value0_4;
    var _S163 : Geometry_0 = Geometry_x24_syn_dzero_0();
    var _S164 : f32 = 0.5f * - _S156;
    var _S165 : f32 = 0.0f;
    s_bwdProp_cos_0(_S162, &(_S165), _S164);
    var _S166 : f32 = 3.1415927410125732f * _S165;
    var _S167 : f32 = 0.0f;
    var _S168 : f32 = 0.0f;
    var _S169 : f32 = 0.0f;
    s_bwdProp_clamp_1(_S161, &(_S167), &(_S168), &(_S169), _S166);
    var _S170 : vec2<f32> = vec2<f32>(0.0f);
    var _S171 : Geometry_0;
    _S171.scale_4 = _S170;
    _S171.center_1 = _S170;
    _S171.inner_0 = 0.0f;
    _S171.falloff_0 = 0.0f;
    _S171.exponent_0 = 0.0f;
    _S171.root_0 = 0.0f;
    s_bwdProp_ramp_0(_S159, &(_S171), _S167);
    (*_S155) = Geometry_x24_syn_dadd_0(_S171, _S163);
    return;
}

fn s_bwdProp_vignette_0( _S172 : s_bwdCallableCtx_vignette_0,  _S173 : ptr<function, Geometry_0>,  _S174 : ptr<function, f32>,  _S175 : ptr<function, f32>,  _S176 : vec3<f32>)
{
    var _S177 : vec2<f32> = vec2<f32>(0.0f);
    var _S178 : Geometry_0 = Geometry_0( _S177, _S177, 0.0f, 0.0f, 0.0f, 0.0f );
    var _S179 : s_paramCtx_s_bwdCallableCtx_weight_0 = s_paramCtx_s_bwdCallableCtx_weight_0( _S177, _S178 );
    var _S180 : s_paramCtx_s_bwdCallableCtx_shade_0 = s_paramCtx_s_bwdCallableCtx_shade_0( vec3<f32>(0.0f), 0.0f, 0.0f, 0.0f, false );
    var _S181 : bool = !!_S172.value0_13.value2_1;
    var _S182 : s_bwdCallableCtx_shade_0;
    var _S183 : s_bwdCallableCtx_weight_0;
    if(_S181)
    {
        var _S184 : Tuple_8 = s_apply_weight_0(_S172.value0_13.value1_2, _S172.value0_13.value3_1);
        var _S185 : s_paramCtx_s_bwdCallableCtx_weight_0;
        _S185.value0_14 = _S172.value0_13.value1_2;
        _S185.value1_3 = _S172.value0_13.value3_1;
        var _S186 : s_paramCtx_s_bwdCallableCtx_shade_0;
        _S186.value0_15 = _S172.value0_13.value0_12;
        _S186.value1_4 = _S184.value0_18;
        _S186.value2_2 = _S172.value0_13.value4_1;
        _S186.value3_2 = _S172.value0_13.value5_0;
        _S186.value4_2 = _S172.value0_13.value6_0;
        _S182.value0_16 = _S186;
        _S183.value0_17 = _S185;
    }
    else
    {
        _S182.value0_16 = _S180;
        _S183.value0_17 = _S179;
    }
    var _S187 : Geometry_0 = Geometry_x24_syn_dzero_0();
    var _S188 : Geometry_0;
    var _S189 : f32;
    var _S190 : f32;
    if(_S181)
    {
        var _S191 : f32 = 0.0f;
        var _S192 : f32 = 0.0f;
        var _S193 : f32 = 0.0f;
        s_bwdProp_shade_0(_S182, &(_S191), &(_S192), &(_S193), _S176);
        var _S194 : Geometry_0;
        _S194.scale_4 = _S177;
        _S194.center_1 = _S177;
        _S194.inner_0 = 0.0f;
        _S194.falloff_0 = 0.0f;
        _S194.exponent_0 = 0.0f;
        _S194.root_0 = 0.0f;
        s_bwdProp_weight_0(_S183, &(_S194), _S191);
        _S188 = Geometry_x24_syn_dadd_0(_S194, _S187);
        _S189 = _S192;
        _S190 = _S193;
    }
    else
    {
        _S188 = _S187;
        _S189 = 0.0f;
        _S190 = 0.0f;
    }
    (*_S173) = _S188;
    (*_S174) = _S189;
    (*_S175) = _S190;
    return;
}

fn Vignette_x24_syn_dadd_0( SLANG_anonymous_0_1 : Vignette_0,  SLANG_anonymous_1_1 : Vignette_0) -> Vignette_0
{
    var result_3 : Vignette_0;
    result_3.scale_2 = SLANG_anonymous_0_1.scale_2 + SLANG_anonymous_1_1.scale_2;
    result_3.falloff_scale_1 = SLANG_anonymous_0_1.falloff_scale_1 + SLANG_anonymous_1_1.falloff_scale_1;
    result_3.brightness_1 = SLANG_anonymous_0_1.brightness_1 + SLANG_anonymous_1_1.brightness_1;
    result_3.saturation_1 = SLANG_anonymous_0_1.saturation_1 + SLANG_anonymous_1_1.saturation_1;
    result_3.center_0 = SLANG_anonymous_0_1.center_0 + SLANG_anonymous_1_1.center_0;
    result_3.whratio_1 = SLANG_anonymous_0_1.whratio_1 + SLANG_anonymous_1_1.whratio_1;
    result_3.shape_1 = SLANG_anonymous_0_1.shape_1 + SLANG_anonymous_1_1.shape_1;
    return result_3;
}

fn s_bwdProp_geometry_0( _S195 : s_bwdCallableCtx_geometry_0,  _S196 : ptr<function, Vignette_0>,  _S197 : Geometry_0)
{
    var scale_6 : vec2<f32>;
    var _S198 : f32;
    var _S199 : f32;
    var _S200 : f32;
    var _S201 : bool;
    if(_S195.value0_11.value1_1.autoratio_1)
    {
        scale_6 = vec2<f32>(2.0f) / (_S195.value0_11.value1_1.full_0 * vec2<f32>(_S195.value0_11.value1_1.scale_3));
        _S201 = false;
        _S198 = 0.0f;
        _S199 = 0.0f;
        _S200 = 0.0f;
    }
    else
    {
        var basis_1 : f32 = 2.0f / (s_apply_max_0(_S195.value0_11.value1_1.full_0.x, _S195.value0_11.value1_1.full_0.y).value0_6 * _S195.value0_11.value1_1.scale_3);
        var _S202 : bool = ((_S195.value0_11.value0_10.whratio_1) <= 1.0f);
        if(_S202)
        {
            var _S203 : f32 = _S195.value0_11.value0_10.whratio_1 * _S195.value0_11.value0_10.whratio_1;
            scale_6 = vec2<f32>(basis_1 / _S195.value0_11.value0_10.whratio_1, basis_1);
            _S198 = _S203;
            _S199 = 0.0f;
        }
        else
        {
            var _S204 : f32 = 2.0f - _S195.value0_11.value0_10.whratio_1;
            var _S205 : f32 = _S204 * _S204;
            scale_6 = vec2<f32>(basis_1, basis_1 / _S204);
            _S198 = 0.0f;
            _S199 = _S205;
        }
        var _S206 : f32 = _S199;
        _S201 = _S202;
        _S199 = basis_1;
        _S200 = _S206;
    }
    var _S207 : vec2<f32> = vec2<f32>(0.5f);
    var center_2 : vec2<f32> = _S195.value0_11.value1_1.full_0 * _S207 + _S195.value0_11.value0_10.center_0 * _S195.value0_11.value1_1.full_0 / vec2<f32>(2.0f);
    var min_falloff_0 : f32 = 100.0f / s_apply_min_0(_S195.value0_11.value1_1.full_0.x, _S195.value0_11.value1_1.full_0.y).value0_5;
    var _S208 : Tuple_6 = s_apply_max_0(_S195.value0_11.value0_10.shape_1, 0.0010000000474974513f);
    var _S209 : s_bwdCallableCtx_max_0;
    _S209._S43 = _S195.value0_11.value0_10.shape_1;
    _S209._S44 = 0.0010000000474974513f;
    var _S210 : s_bwdCallableCtx_max_0 = _S209;
    var _S211 : vec2<f32> = vec2<f32>(_S195.value0_11.value1_1.scale_3);
    var _S212 : vec2<f32> = center_2 * _S211;
    var _S213 : s_bwdCallableCtx_max_0;
    _S213._S43 = _S195.value0_11.value0_10.falloff_scale_1;
    _S213._S44 = min_falloff_0;
    var _S214 : s_bwdCallableCtx_max_0 = _S213;
    var _S215 : f32 = _S208.value0_6 * _S208.value0_6;
    var _S216 : Vignette_0 = Vignette_x24_syn_dzero_0();
    var _S217 : f32 = 0.5f * _S197.root_0;
    var _S218 : f32 = 2.0f * - (_S197.exponent_0 / _S215);
    var _S219 : f32 = 0.0099999997764825821f * _S197.falloff_0;
    var _S220 : f32 = 0.0f;
    var _S221 : f32 = 0.0f;
    s_bwdProp_max_0(_S214, &(_S220), &(_S221), _S219);
    var _S222 : f32 = 0.0099999997764825821f * _S197.inner_0;
    var _S223 : vec2<f32> = _S212 * _S197.center_1;
    var s_diff_center_T_0 : vec2<f32> = _S211 * (scale_6 * _S197.center_1);
    var _S224 : f32 = _S217 + _S218;
    var _S225 : f32 = 0.0f;
    var _S226 : f32 = 0.0f;
    s_bwdProp_max_0(_S210, &(_S225), &(_S226), _S224);
    var _S227 : vec2<f32> = _S195.value0_11.value1_1.full_0 * (_S207 * s_diff_center_T_0);
    var _S228 : vec2<f32> = _S197.scale_4 + _S223;
    var _S229 : Vignette_0 = _S216;
    _S229.falloff_scale_1 = _S220;
    _S229.scale_2 = _S222;
    _S229.shape_1 = _S225;
    _S229.center_0 = _S227;
    var _S230 : Vignette_0 = Vignette_x24_syn_dadd_0(_S216, _S229);
    var _S231 : Vignette_0;
    if(_S195.value0_11.value1_1.autoratio_1)
    {
        _S231 = _S230;
    }
    else
    {
        if(_S201)
        {
            _S198 = _S199 * - (_S228[i32(0)] / _S198);
        }
        else
        {
            _S198 = - (_S199 * - (_S228[i32(1)] / _S200));
        }
        var _S232 : Vignette_0 = _S216;
        _S232.whratio_1 = _S198;
        _S231 = Vignette_x24_syn_dadd_0(_S230, _S232);
    }
    (*_S196) = _S231;
    return;
}

fn s_bwdProp_vignette_from_settings_0( _S233 : s_bwdCallableCtx_vignette_from_settings_0,  _S234 : ptr<function, Vignette_0>,  _S235 : vec3<f32>)
{
    var _S236 : Tuple_7 = s_apply_geometry_0(_S233.value0_8.value3_0, _S233.value0_8.value4_0);
    var _S237 : s_paramCtx_s_bwdCallableCtx_geometry_0;
    _S237.value0_10 = _S233.value0_8.value3_0;
    _S237.value1_1 = _S233.value0_8.value4_0;
    var _S238 : s_bwdCallableCtx_geometry_0 = s_bwdCallableCtx_geometry_0( _S237 );
    var _S239 : s_paramCtx_s_bwdCallableCtx_vignette_0;
    _S239.value0_12 = _S233.value0_8.value0_7;
    _S239.value1_2 = _S233.value0_8.value1_0;
    _S239.value2_1 = _S233.value0_8.value2_0;
    _S239.value3_1 = _S236.value0_9;
    _S239.value4_1 = _S233.value0_8.value3_0.brightness_1;
    _S239.value5_0 = _S233.value0_8.value3_0.saturation_1;
    _S239.value6_0 = _S233.value0_8.value4_0.unbound_1;
    var _S240 : s_bwdCallableCtx_vignette_0 = s_bwdCallableCtx_vignette_0( _S239 );
    var _S241 : Vignette_0 = Vignette_x24_syn_dzero_0();
    var _S242 : vec2<f32> = vec2<f32>(0.0f);
    var _S243 : Geometry_0;
    _S243.scale_4 = _S242;
    _S243.center_1 = _S242;
    _S243.inner_0 = 0.0f;
    _S243.falloff_0 = 0.0f;
    _S243.exponent_0 = 0.0f;
    _S243.root_0 = 0.0f;
    var _S244 : f32 = 0.0f;
    var _S245 : f32 = 0.0f;
    s_bwdProp_vignette_0(_S240, &(_S243), &(_S244), &(_S245), _S235);
    var _S246 : Vignette_0;
    _S246.scale_2 = 0.0f;
    _S246.falloff_scale_1 = 0.0f;
    _S246.brightness_1 = 0.0f;
    _S246.saturation_1 = 0.0f;
    _S246.center_0 = _S242;
    _S246.whratio_1 = 0.0f;
    _S246.shape_1 = 0.0f;
    s_bwdProp_geometry_0(_S238, &(_S246), _S243);
    var _S247 : Vignette_0 = Vignette_x24_syn_dadd_0(_S246, _S241);
    var _S248 : Vignette_0 = _S241;
    _S248.saturation_1 = _S245;
    _S248.brightness_1 = _S244;
    (*_S234) = Vignette_x24_syn_dadd_0(_S247, _S248);
    return;
}

fn _S249( _S250 : vec3<f32>,  _S251 : vec2<f32>,  _S252 : bool,  _S253 : ptr<function, DiffPair_Vignette_0>,  _S254 : Frame_0,  _S255 : vec3<f32>)
{
    var _S256 : s_paramCtx_s_bwdCallableCtx_vignette_from_settings_0;
    _S256.value0_7 = _S250;
    _S256.value1_0 = _S251;
    _S256.value2_0 = _S252;
    _S256.value3_0 = (*_S253).primal_0;
    _S256.value4_0 = _S254;
    var _S257 : s_bwdCallableCtx_vignette_from_settings_0 = s_bwdCallableCtx_vignette_from_settings_0( _S256 );
    var _S258 : Vignette_0 = (*_S253).differential_0;
    s_bwdProp_vignette_from_settings_0(_S257, &(_S258), _S255);
    (*_S253).differential_0 = _S258;
    return;
}

fn _d_clamp_1( dpx_6 : DiffPair_float_0,  dpMin_1 : DiffPair_float_0,  dpMax_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S259 : f32 = clamp(dpx_6.primal_0, dpMin_1.primal_0, dpMax_1.primal_0);
    var _S260 : bool;
    if(((dpx_6.primal_0) >= (dpMin_1.primal_0)))
    {
        _S260 = ((dpx_6.primal_0) <= (dpMax_1.primal_0));
    }
    else
    {
        _S260 = false;
    }
    var _S261 : f32;
    if(_S260)
    {
        _S261 = dpx_6.differential_0;
    }
    else
    {
        if(((dpx_6.primal_0) < (dpMin_1.primal_0)))
        {
            _S261 = dpMin_1.differential_0;
        }
        else
        {
            _S261 = dpMax_1.differential_0;
        }
    }
    var _S262 : DiffPair_float_0 = DiffPair_float_0( _S259, _S261 );
    return _S262;
}

fn _d_clamp_vector_1( dpx_7 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_3 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpz_1 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S263 : DiffPair_float_0 = DiffPair_float_0( dpx_7.primal_0[i32(0)], dpx_7.differential_0[i32(0)] );
    var _S264 : DiffPair_float_0 = DiffPair_float_0( dpy_3.primal_0[i32(0)], dpy_3.differential_0[i32(0)] );
    var _S265 : DiffPair_float_0 = DiffPair_float_0( dpz_1.primal_0[i32(0)], dpz_1.differential_0[i32(0)] );
    var dp_elem_0 : DiffPair_float_0 = _d_clamp_1(_S263, _S264, _S265);
    var result_4 : vec3<f32>;
    result_4[i32(0)] = dp_elem_0.primal_0;
    var d_result_0 : vec3<f32>;
    d_result_0[i32(0)] = dp_elem_0.differential_0;
    var _S266 : DiffPair_float_0 = DiffPair_float_0( dpx_7.primal_0[i32(1)], dpx_7.differential_0[i32(1)] );
    var _S267 : DiffPair_float_0 = DiffPair_float_0( dpy_3.primal_0[i32(1)], dpy_3.differential_0[i32(1)] );
    var _S268 : DiffPair_float_0 = DiffPair_float_0( dpz_1.primal_0[i32(1)], dpz_1.differential_0[i32(1)] );
    var dp_elem_1 : DiffPair_float_0 = _d_clamp_1(_S266, _S267, _S268);
    result_4[i32(1)] = dp_elem_1.primal_0;
    d_result_0[i32(1)] = dp_elem_1.differential_0;
    var _S269 : DiffPair_float_0 = DiffPair_float_0( dpx_7.primal_0[i32(2)], dpx_7.differential_0[i32(2)] );
    var _S270 : DiffPair_float_0 = DiffPair_float_0( dpy_3.primal_0[i32(2)], dpy_3.differential_0[i32(2)] );
    var _S271 : DiffPair_float_0 = DiffPair_float_0( dpz_1.primal_0[i32(2)], dpz_1.differential_0[i32(2)] );
    var dp_elem_2 : DiffPair_float_0 = _d_clamp_1(_S269, _S270, _S271);
    result_4[i32(2)] = dp_elem_2.primal_0;
    d_result_0[i32(2)] = dp_elem_2.differential_0;
    var _S272 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( result_4, d_result_0 );
    return _S272;
}

fn _d_cos_1( dpx_8 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S273 : DiffPair_float_0 = DiffPair_float_0( cos(dpx_8.primal_0), - sin(dpx_8.primal_0) * dpx_8.differential_0 );
    return _S273;
}

fn _d_abs_vector_1( dpx_9 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S274 : vec2<f32> = vec2<f32>(0.0f);
    var _S275 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( abs(dpx_9.primal_0), select(select(vec2<f32>(-1.0f), _S274, (dpx_9.primal_0) == _S274), vec2<f32>(1.0f), ((dpx_9.primal_0) > _S274)) * dpx_9.differential_0 );
    return _S275;
}

fn _d_min_1( dpx_10 : DiffPair_float_0,  dpy_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S276 : f32 = min(dpx_10.primal_0, dpy_4.primal_0);
    var _S277 : f32;
    if(((dpx_10.primal_0) < (dpy_4.primal_0)))
    {
        _S277 = dpx_10.differential_0;
    }
    else
    {
        if(((dpx_10.primal_0) > (dpy_4.primal_0)))
        {
            _S277 = dpy_4.differential_0;
        }
        else
        {
            _S277 = 0.5f * (dpx_10.differential_0 + dpy_4.differential_0);
        }
    }
    var _S278 : DiffPair_float_0 = DiffPair_float_0( _S276, _S277 );
    return _S278;
}

fn _d_max_1( dpx_11 : DiffPair_float_0,  dpy_5 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S279 : f32 = max(dpx_11.primal_0, dpy_5.primal_0);
    var _S280 : f32;
    if(((dpx_11.primal_0) > (dpy_5.primal_0)))
    {
        _S280 = dpx_11.differential_0;
    }
    else
    {
        if(((dpx_11.primal_0) < (dpy_5.primal_0)))
        {
            _S280 = dpy_5.differential_0;
        }
        else
        {
            _S280 = 0.5f * (dpx_11.differential_0 + dpy_5.differential_0);
        }
    }
    var _S281 : DiffPair_float_0 = DiffPair_float_0( _S279, _S280 );
    return _S281;
}

fn vignette_of_0( p_0 : ptr<function, VignetteParams_std140_0>) -> Vignette_0
{
    var v_0 : Vignette_0;
    v_0.scale_2 = (*p_0).scale_1;
    v_0.falloff_scale_1 = (*p_0).falloff_scale_0;
    v_0.brightness_1 = (*p_0).brightness_0;
    v_0.saturation_1 = (*p_0).saturation_0;
    v_0.center_0 = vec2<f32>((*p_0).center_x_0, (*p_0).center_y_0);
    v_0.whratio_1 = (*p_0).whratio_0;
    v_0.shape_1 = (*p_0).shape_0;
    return v_0;
}

fn frame_of_0( p_1 : ptr<function, Params_std140_0>) -> Frame_0
{
    var f_1 : Frame_0;
    f_1.full_0 = vec2<f32>(f32((*p_1).pass_0.full_width_0), f32((*p_1).pass_0.full_height_0));
    f_1.scale_3 = (*p_1).pass_0.scale_0;
    f_1.autoratio_1 = ((*p_1).vignette_0.autoratio_0) != u32(0);
    f_1.unbound_1 = ((*p_1).vignette_0.unbound_0) != u32(0);
    return f_1;
}

fn geometry_0( v_1 : Vignette_0,  f_2 : Frame_0) -> Geometry_0
{
    var scale_7 : vec2<f32>;
    if(f_2.autoratio_1)
    {
        scale_7 = vec2<f32>(2.0f) / (f_2.full_0 * vec2<f32>(f_2.scale_3));
    }
    else
    {
        var basis_2 : f32 = 2.0f / (max(f_2.full_0.x, f_2.full_0.y) * f_2.scale_3);
        if(((v_1.whratio_1) <= 1.0f))
        {
            scale_7 = vec2<f32>(basis_2 / v_1.whratio_1, basis_2);
        }
        else
        {
            scale_7 = vec2<f32>(basis_2, basis_2 / (2.0f - v_1.whratio_1));
        }
    }
    var center_3 : vec2<f32> = f_2.full_0 * vec2<f32>(0.5f) + v_1.center_0 * f_2.full_0 / vec2<f32>(2.0f);
    var min_falloff_1 : f32 = 100.0f / min(f_2.full_0.x, f_2.full_0.y);
    var _S282 : f32 = max(v_1.shape_1, 0.0010000000474974513f);
    var g_0 : Geometry_0;
    g_0.scale_4 = scale_7;
    g_0.center_1 = center_3 * vec2<f32>(f_2.scale_3) * scale_7;
    g_0.inner_0 = v_1.scale_2 / 100.0f;
    g_0.falloff_0 = max(v_1.falloff_scale_1, min_falloff_1) / 100.0f;
    g_0.exponent_0 = 2.0f / _S282;
    g_0.root_0 = _S282 / 2.0f;
    return g_0;
}

struct DiffPair_Geometry_0
{
     primal_0 : Geometry_0,
     differential_0 : Geometry_0,
};

fn s_fwd_geometry_0( dpv_0 : DiffPair_Vignette_0,  f_3 : Frame_0) -> DiffPair_Geometry_0
{
    var scale_8 : vec2<f32>;
    var s_diff_scale_0 : vec2<f32>;
    if(f_3.autoratio_1)
    {
        var _S283 : vec2<f32> = vec2<f32>(0.0f);
        scale_8 = vec2<f32>(2.0f) / (f_3.full_0 * vec2<f32>(f_3.scale_3));
        s_diff_scale_0 = _S283;
    }
    else
    {
        var _S284 : DiffPair_float_0 = DiffPair_float_0( f_3.full_0.x, 0.0f );
        var _S285 : DiffPair_float_0 = DiffPair_float_0( f_3.full_0.y, 0.0f );
        var _S286 : DiffPair_float_0 = _d_max_1(_S284, _S285);
        var _S287 : f32 = _S286.primal_0 * f_3.scale_3;
        var basis_3 : f32 = 2.0f / _S287;
        var s_diff_basis_0 : f32 = (0.0f - 2.0f * (_S286.differential_0 * f_3.scale_3)) / (_S287 * _S287);
        if(((dpv_0.primal_0.whratio_1) <= 1.0f))
        {
            var _S288 : vec2<f32> = vec2<f32>((s_diff_basis_0 * dpv_0.primal_0.whratio_1 - basis_3 * dpv_0.differential_0.whratio_1) / (dpv_0.primal_0.whratio_1 * dpv_0.primal_0.whratio_1), s_diff_basis_0);
            scale_8 = vec2<f32>(basis_3 / dpv_0.primal_0.whratio_1, basis_3);
            s_diff_scale_0 = _S288;
        }
        else
        {
            var _S289 : f32 = 2.0f - dpv_0.primal_0.whratio_1;
            var _S290 : vec2<f32> = vec2<f32>(s_diff_basis_0, (s_diff_basis_0 * _S289 - basis_3 * (0.0f - dpv_0.differential_0.whratio_1)) / (_S289 * _S289));
            scale_8 = vec2<f32>(basis_3, basis_3 / _S289);
            s_diff_scale_0 = _S290;
        }
    }
    var _S291 : vec2<f32> = vec2<f32>(0.5f);
    var _S292 : DiffPair_float_0 = DiffPair_float_0( f_3.full_0.x, 0.0f );
    var _S293 : DiffPair_float_0 = DiffPair_float_0( f_3.full_0.y, 0.0f );
    var _S294 : DiffPair_float_0 = _d_min_1(_S292, _S293);
    var _S295 : DiffPair_float_0 = DiffPair_float_0( dpv_0.primal_0.shape_1, dpv_0.differential_0.shape_1 );
    var _S296 : DiffPair_float_0 = DiffPair_float_0( 0.0010000000474974513f, 0.0f );
    var _S297 : DiffPair_float_0 = _d_max_1(_S295, _S296);
    var _S298 : vec2<f32> = vec2<f32>(f_3.scale_3);
    var _S299 : vec2<f32> = (f_3.full_0 * _S291 + dpv_0.primal_0.center_0 * f_3.full_0 / vec2<f32>(2.0f)) * _S298;
    var _S300 : DiffPair_float_0 = DiffPair_float_0( dpv_0.primal_0.falloff_scale_1, dpv_0.differential_0.falloff_scale_1 );
    var _S301 : DiffPair_float_0 = DiffPair_float_0( 100.0f / _S294.primal_0, (0.0f - 100.0f * _S294.differential_0) / (_S294.primal_0 * _S294.primal_0) );
    var _S302 : DiffPair_float_0 = _d_max_1(_S300, _S301);
    var _S303 : Geometry_0 = Geometry_0( scale_8, _S299 * scale_8, dpv_0.primal_0.scale_2 / 100.0f, _S302.primal_0 / 100.0f, 2.0f / _S297.primal_0, _S297.primal_0 / 2.0f );
    var _S304 : Geometry_0 = Geometry_0( s_diff_scale_0, dpv_0.differential_0.center_0 * f_3.full_0 * _S291 * _S298 * scale_8 + s_diff_scale_0 * _S299, dpv_0.differential_0.scale_2 * 0.0099999997764825821f, _S302.differential_0 * 0.0099999997764825821f, (0.0f - 2.0f * _S297.differential_0) / (_S297.primal_0 * _S297.primal_0), _S297.differential_0 * 0.5f );
    var _S305 : DiffPair_Geometry_0 = DiffPair_Geometry_0( _S303, _S304 );
    return _S305;
}

fn position_of_0( id_0 : vec3<u32>) -> vec2<f32>
{
    return vec2<f32>(f32(params_0.pass_0.origin_x_0 + id_0.x), f32(params_0.pass_0.origin_y_0 + id_0.y));
}

fn pow0_forward_0( x_9 : DiffPair_float_0,  y_5 : DiffPair_float_0) -> DiffPair_float_0
{
    if(((x_9.primal_0) <= 0.0f))
    {
        var _S306 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
        return _S306;
    }
    var value_0 : f32 = pow(x_9.primal_0, y_5.primal_0);
    var _S307 : DiffPair_float_0 = DiffPair_float_0( value_0, x_9.differential_0 * y_5.primal_0 * pow(x_9.primal_0, y_5.primal_0 - 1.0f) + y_5.differential_0 * value_0 * log(x_9.primal_0) );
    return _S307;
}

fn ramp_0( position_2 : vec2<f32>,  g_1 : Geometry_0) -> f32
{
    var pv_0 : vec2<f32> = abs(position_2 * g_1.scale_4 - g_1.center_1);
    var _S308 : f32 = pv_0.x;
    var _S309 : f32 = pv_0.y;
    var _S310 : f32 = max(_S308, _S309);
    return (_S310 * pow0_0(1.0f + pow0_0(min(_S308, _S309) / max(_S310, 1.00000000317107685e-30f), g_1.exponent_0), g_1.root_0) - g_1.inner_0) / g_1.falloff_0;
}

fn s_fwd_ramp_0( position_3 : vec2<f32>,  dpg_0 : DiffPair_Geometry_0) -> DiffPair_float_0
{
    var _S311 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( position_3 * dpg_0.primal_0.scale_4 - dpg_0.primal_0.center_1, dpg_0.differential_0.scale_4 * position_3 - dpg_0.differential_0.center_1 );
    var _S312 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_abs_vector_1(_S311);
    var _S313 : DiffPair_float_0 = DiffPair_float_0( _S312.primal_0.x, _S312.differential_0.x );
    var _S314 : DiffPair_float_0 = DiffPair_float_0( _S312.primal_0.y, _S312.differential_0.y );
    var _S315 : DiffPair_float_0 = _d_max_1(_S313, _S314);
    var _S316 : DiffPair_float_0 = _d_min_1(_S313, _S314);
    var _S317 : DiffPair_float_0 = DiffPair_float_0( _S315.primal_0, _S315.differential_0 );
    var _S318 : DiffPair_float_0 = DiffPair_float_0( 1.00000000317107685e-30f, 0.0f );
    var _S319 : DiffPair_float_0 = _d_max_1(_S317, _S318);
    var _S320 : DiffPair_float_0 = DiffPair_float_0( _S316.primal_0 / _S319.primal_0, (_S316.differential_0 * _S319.primal_0 - _S316.primal_0 * _S319.differential_0) / (_S319.primal_0 * _S319.primal_0) );
    var _S321 : DiffPair_float_0 = DiffPair_float_0( dpg_0.primal_0.exponent_0, dpg_0.differential_0.exponent_0 );
    var _S322 : DiffPair_float_0 = pow0_forward_0(_S320, _S321);
    var _S323 : DiffPair_float_0 = DiffPair_float_0( 1.0f + _S322.primal_0, _S322.differential_0 );
    var _S324 : DiffPair_float_0 = DiffPair_float_0( dpg_0.primal_0.root_0, dpg_0.differential_0.root_0 );
    var _S325 : DiffPair_float_0 = pow0_forward_0(_S323, _S324);
    var _S326 : f32 = _S315.primal_0 * _S325.primal_0 - dpg_0.primal_0.inner_0;
    var _S327 : DiffPair_float_0 = DiffPair_float_0( _S326 / dpg_0.primal_0.falloff_0, ((_S315.differential_0 * _S325.primal_0 + _S325.differential_0 * _S315.primal_0 - dpg_0.differential_0.inner_0) * dpg_0.primal_0.falloff_0 - _S326 * dpg_0.differential_0.falloff_0) / (dpg_0.primal_0.falloff_0 * dpg_0.primal_0.falloff_0) );
    return _S327;
}

fn is_vignetted_0( position_4 : vec2<f32>,  g_2 : Geometry_0) -> bool
{
    return ((3.1415927410125732f * ramp_0(position_4, g_2)) > 0.000244140625f);
}

fn weight_0( position_5 : vec2<f32>,  g_3 : Geometry_0) -> f32
{
    return 0.5f - cos(3.1415927410125732f * clamp(ramp_0(position_5, g_3), 0.0f, 1.0f)) / 2.0f;
}

fn s_fwd_weight_0( position_6 : vec2<f32>,  dpg_1 : DiffPair_Geometry_0) -> DiffPair_float_0
{
    var _S328 : DiffPair_Geometry_0 = DiffPair_Geometry_0( dpg_1.primal_0, dpg_1.differential_0 );
    var _S329 : DiffPair_float_0 = s_fwd_ramp_0(position_6, _S328);
    var _S330 : DiffPair_float_0 = DiffPair_float_0( _S329.primal_0, _S329.differential_0 );
    var _S331 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S332 : DiffPair_float_0 = DiffPair_float_0( 1.0f, 0.0f );
    var _S333 : DiffPair_float_0 = _d_clamp_1(_S330, _S331, _S332);
    var _S334 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * _S333.primal_0, _S333.differential_0 * 3.1415927410125732f );
    var _S335 : DiffPair_float_0 = _d_cos_1(_S334);
    var _S336 : DiffPair_float_0 = DiffPair_float_0( 0.5f - _S335.primal_0 / 2.0f, 0.0f - _S335.differential_0 * 0.5f );
    return _S336;
}

fn shade_0( rgb_0 : vec3<f32>,  w_0 : f32,  brightness_2 : f32,  saturation_2 : f32,  unbound_2 : bool) -> vec3<f32>
{
    var col_2 : vec3<f32>;
    if((brightness_2 < 0.0f))
    {
        col_2 = rgb_0 * vec3<f32>((1.0f + w_0 * brightness_2));
    }
    else
    {
        col_2 = rgb_0 + vec3<f32>((w_0 * brightness_2));
    }
    var _S337 : bool = !unbound_2;
    if(_S337)
    {
        col_2 = clamp(col_2, vec3<f32>(0.0f), vec3<f32>(1.0f));
    }
    var col_3 : vec3<f32> = col_2 - (vec3<f32>(((col_2.x + col_2.y + col_2.z) / 3.0f)) - col_2) * vec3<f32>((w_0 * saturation_2));
    if(_S337)
    {
        col_2 = clamp(col_3, vec3<f32>(0.0f), vec3<f32>(1.0f));
    }
    else
    {
        col_2 = col_3;
    }
    return col_2;
}

fn s_fwd_shade_0( rgb_1 : vec3<f32>,  dpw_0 : DiffPair_float_0,  dpbrightness_0 : DiffPair_float_0,  dpsaturation_0 : DiffPair_float_0,  unbound_3 : bool) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var col_4 : vec3<f32>;
    var s_diff_col_0 : vec3<f32>;
    if(((dpbrightness_0.primal_0) < 0.0f))
    {
        var _S338 : vec3<f32> = vec3<f32>((dpw_0.differential_0 * dpbrightness_0.primal_0 + dpbrightness_0.differential_0 * dpw_0.primal_0)) * rgb_1;
        col_4 = rgb_1 * vec3<f32>((1.0f + dpw_0.primal_0 * dpbrightness_0.primal_0));
        s_diff_col_0 = _S338;
    }
    else
    {
        var _S339 : vec3<f32> = vec3<f32>((dpw_0.differential_0 * dpbrightness_0.primal_0 + dpbrightness_0.differential_0 * dpw_0.primal_0));
        col_4 = rgb_1 + vec3<f32>((dpw_0.primal_0 * dpbrightness_0.primal_0));
        s_diff_col_0 = _S339;
    }
    var _S340 : bool = !unbound_3;
    if(_S340)
    {
        var _S341 : vec3<f32> = vec3<f32>(0.0f);
        var _S342 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( col_4, s_diff_col_0 );
        var _S343 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0f), _S341 );
        var _S344 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(1.0f), _S341 );
        var _S345 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_clamp_vector_1(_S342, _S343, _S344);
        col_4 = _S345.primal_0;
        s_diff_col_0 = _S345.differential_0;
    }
    var _S346 : vec3<f32> = vec3<f32>(((col_4.x + col_4.y + col_4.z) / 3.0f)) - col_4;
    var _S347 : vec3<f32> = vec3<f32>((dpw_0.primal_0 * dpsaturation_0.primal_0));
    var col_5 : vec3<f32> = col_4 - _S346 * _S347;
    var s_diff_col_1 : vec3<f32> = s_diff_col_0 - ((vec3<f32>(((s_diff_col_0.x + s_diff_col_0.y + s_diff_col_0.z) * 0.3333333432674408f)) - s_diff_col_0) * _S347 + vec3<f32>((dpw_0.differential_0 * dpsaturation_0.primal_0 + dpsaturation_0.differential_0 * dpw_0.primal_0)) * _S346);
    if(_S340)
    {
        var _S348 : vec3<f32> = vec3<f32>(0.0f);
        var _S349 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( col_5, s_diff_col_1 );
        var _S350 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(0.0f), _S348 );
        var _S351 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(1.0f), _S348 );
        var _S352 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_clamp_vector_1(_S349, _S350, _S351);
        col_4 = _S352.primal_0;
        s_diff_col_0 = _S352.differential_0;
    }
    else
    {
        col_4 = col_5;
        s_diff_col_0 = s_diff_col_1;
    }
    var _S353 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( col_4, s_diff_col_0 );
    return _S353;
}

fn vignette_1( rgb_2 : vec3<f32>,  position_7 : vec2<f32>,  vignetted_0 : bool,  g_4 : Geometry_0,  brightness_3 : f32,  saturation_3 : f32,  unbound_4 : bool) -> vec3<f32>
{
    if(!vignetted_0)
    {
        return rgb_2;
    }
    return shade_0(rgb_2, weight_0(position_7, g_4), brightness_3, saturation_3, unbound_4);
}

fn s_fwd_vignette_0( rgb_3 : vec3<f32>,  position_8 : vec2<f32>,  vignetted_1 : bool,  dpg_2 : DiffPair_Geometry_0,  dpbrightness_1 : DiffPair_float_0,  dpsaturation_1 : DiffPair_float_0,  unbound_5 : bool) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    if(!vignetted_1)
    {
        var _S354 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( rgb_3, vec3<f32>(0.0f) );
        return _S354;
    }
    var _S355 : DiffPair_Geometry_0 = DiffPair_Geometry_0( dpg_2.primal_0, dpg_2.differential_0 );
    var _S356 : DiffPair_float_0 = s_fwd_weight_0(position_8, _S355);
    var _S357 : DiffPair_float_0 = DiffPair_float_0( _S356.primal_0, _S356.differential_0 );
    var _S358 : DiffPair_float_0 = DiffPair_float_0( dpbrightness_1.primal_0, dpbrightness_1.differential_0 );
    var _S359 : DiffPair_float_0 = DiffPair_float_0( dpsaturation_1.primal_0, dpsaturation_1.differential_0 );
    var _S360 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_shade_0(rgb_3, _S357, _S358, _S359, unbound_5);
    var _S361 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S360.primal_0, _S360.differential_0 );
    return _S361;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S362 : u32 = id_1.x;
    var _S363 : bool;
    if((_S362 >= (params_0.pass_0.width_0)))
    {
        _S363 = true;
    }
    else
    {
        _S363 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S363)
    {
        return;
    }
    var i_0 : u32 = id_1.y * params_0.pass_0.width_0 + _S362;
    var _S364 : VignetteParams_std140_0 = params_0.vignette_0;
    var _S365 : Vignette_0 = vignette_of_0(&(_S364));
    var _S366 : Params_std140_0 = params_0;
    var _S367 : Frame_0 = frame_of_0(&(_S366));
    var g_5 : Geometry_0 = geometry_0(_S365, _S367);
    var position_9 : vec2<f32> = position_of_0(id_1);
    if((params_0.vignette_0.bypass_0) == u32(0))
    {
        _S363 = is_vignetted_0(position_9, g_5);
    }
    else
    {
        _S363 = false;
    }
    var pixel_0 : vec4<f32> = input_0[i_0];
    var rgb_4 : vec3<f32> = pixel_0.xyz;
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
        var _S368 : vec3<f32> = vignette_1(rgb_4, position_9, _S363, g_5, _S365.brightness_1, _S365.saturation_1, _S367.unbound_1);
        var _S369 : u32 = k_0 + u32(1);
        rgb_4 = _S368;
        k_0 = _S369;
    }
    output_0[i_0] = vec4<f32>(rgb_4, pixel_0.w);
    return;
}

fn s_fwd_vignette_from_settings_0( rgb_5 : vec3<f32>,  position_10 : vec2<f32>,  vignetted_2 : bool,  dpv_1 : DiffPair_Vignette_0,  f_4 : Frame_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S370 : DiffPair_Vignette_0 = DiffPair_Vignette_0( dpv_1.primal_0, dpv_1.differential_0 );
    var _S371 : DiffPair_Geometry_0 = s_fwd_geometry_0(_S370, f_4);
    var _S372 : DiffPair_Geometry_0 = DiffPair_Geometry_0( _S371.primal_0, _S371.differential_0 );
    var _S373 : DiffPair_float_0 = DiffPair_float_0( dpv_1.primal_0.brightness_1, dpv_1.differential_0.brightness_1 );
    var _S374 : DiffPair_float_0 = DiffPair_float_0( dpv_1.primal_0.saturation_1, dpv_1.differential_0.saturation_1 );
    var _S375 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_vignette_0(rgb_5, position_10, vignetted_2, _S372, _S373, _S374, f_4.unbound_1);
    var _S376 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S375.primal_0, _S375.differential_0 );
    return _S376;
}

fn pick_0( d_0 : Vignette_0,  which_0 : u32) -> f32
{
    switch(which_0)
    {
    case u32(0):
        {
            return d_0.scale_2;
        }
    case u32(1):
        {
            return d_0.falloff_scale_1;
        }
    case u32(2):
        {
            return d_0.brightness_1;
        }
    case u32(3):
        {
            return d_0.saturation_1;
        }
    case u32(4):
        {
            return d_0.center_0.x;
        }
    case u32(5):
        {
            return d_0.center_0.y;
        }
    case u32(6):
        {
            return d_0.whratio_1;
        }
    case u32(7):
        {
            return d_0.shape_1;
        }
    default :
        {
            return 0.0f;
        }
    }
}

@compute
@workgroup_size(16, 16, 1)
fn vignette_backward(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S377 : u32 = id_2.x;
    var vignetted_3 : bool;
    if((_S377 >= (params_0.pass_0.width_0)))
    {
        vignetted_3 = true;
    }
    else
    {
        vignetted_3 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(vignetted_3)
    {
        return;
    }
    var i_1 : u32 = id_2.y * params_0.pass_0.width_0 + _S377;
    var _S378 : VignetteParams_std140_0 = params_0.vignette_0;
    var _S379 : Vignette_0 = vignette_of_0(&(_S378));
    var _S380 : Params_std140_0 = params_0;
    var _S381 : Frame_0 = frame_of_0(&(_S380));
    var position_11 : vec2<f32> = position_of_0(id_2);
    if((_S378.bypass_0) == u32(0))
    {
        vignetted_3 = is_vignetted_0(position_11, geometry_0(_S379, _S381));
    }
    else
    {
        vignetted_3 = false;
    }
    var _S382 : Vignette_0 = Vignette_x24_syn_dzero_0();
    var d_1 : DiffPair_Vignette_0;
    d_1.primal_0 = _S379;
    d_1.differential_0 = _S382;
    _S249(input_0[i_1].xyz, position_11, vignetted_3, &(d_1), _S381, derivative_in_0[i_1].xyz);
    derivative_out_0[i_1] = vec4<f32>(pick_0(d_1.differential_0, _S378.gradient_0.x), pick_0(d_1.differential_0, _S378.gradient_0.y), pick_0(d_1.differential_0, _S378.gradient_0.z), pick_0(d_1.differential_0, _S378.gradient_0.w));
    return;
}

fn add_slot_0( d_2 : ptr<function, Vignette_0>,  which_1 : u32,  x_10 : f32)
{
    var _S383 : f32;
    if(which_1 == u32(0))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).scale_2 = (*d_2).scale_2 + _S383;
    if(which_1 == u32(1))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).falloff_scale_1 = (*d_2).falloff_scale_1 + _S383;
    if(which_1 == u32(2))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).brightness_1 = (*d_2).brightness_1 + _S383;
    if(which_1 == u32(3))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).saturation_1 = (*d_2).saturation_1 + _S383;
    if(which_1 == u32(4))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).center_0[i32(0)] = (*d_2).center_0[i32(0)] + _S383;
    if(which_1 == u32(5))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).center_0[i32(1)] = (*d_2).center_0[i32(1)] + _S383;
    if(which_1 == u32(6))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).whratio_1 = (*d_2).whratio_1 + _S383;
    if(which_1 == u32(7))
    {
        _S383 = x_10;
    }
    else
    {
        _S383 = 0.0f;
    }
    (*d_2).shape_1 = (*d_2).shape_1 + _S383;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn vignette_forward_diff(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S384 : u32 = id_3.x;
    var vignetted_4 : bool;
    if((_S384 >= (params_0.pass_0.width_0)))
    {
        vignetted_4 = true;
    }
    else
    {
        vignetted_4 = ((id_3.y) >= (params_0.pass_0.height_0));
    }
    if(vignetted_4)
    {
        return;
    }
    var i_2 : u32 = id_3.y * params_0.pass_0.width_0 + _S384;
    var _S385 : VignetteParams_std140_0 = params_0.vignette_0;
    var _S386 : Vignette_0 = vignette_of_0(&(_S385));
    var _S387 : Params_std140_0 = params_0;
    var _S388 : Frame_0 = frame_of_0(&(_S387));
    var position_12 : vec2<f32> = position_of_0(id_3);
    if((_S385.bypass_0) == u32(0))
    {
        vignetted_4 = is_vignetted_0(position_12, geometry_0(_S386, _S388));
    }
    else
    {
        vignetted_4 = false;
    }
    var direction_in_0 : vec4<f32> = derivative_in_0[i_2];
    var direction_0 : Vignette_0;
    direction_0.scale_2 = 0.0f;
    direction_0.falloff_scale_1 = 0.0f;
    direction_0.brightness_1 = 0.0f;
    direction_0.saturation_1 = 0.0f;
    direction_0.center_0 = vec2<f32>(0.0f);
    direction_0.whratio_1 = 0.0f;
    direction_0.shape_1 = 0.0f;
    add_slot_0(&(direction_0), _S385.gradient_0.x, direction_in_0.x);
    add_slot_0(&(direction_0), _S385.gradient_0.y, direction_in_0.y);
    add_slot_0(&(direction_0), _S385.gradient_0.z, direction_in_0.z);
    add_slot_0(&(direction_0), _S385.gradient_0.w, direction_in_0.w);
    var _S389 : DiffPair_Vignette_0 = DiffPair_Vignette_0( _S386, direction_0 );
    derivative_out_0[i_2] = vec4<f32>(s_fwd_vignette_from_settings_0(input_0[i_2].xyz, position_12, vignetted_4, _S389, _S388).differential_0, 0.0f);
    return;
}

