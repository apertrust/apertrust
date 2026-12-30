// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/sigmoid.c)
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

// Generated from slang/sigmoid.slang by tools/build-kernels.sh. Do not edit.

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

struct SigmoidParams_std140_0
{
    @align(16) pipe_to_base_r0_0 : vec4<f32>,
    @align(16) pipe_to_base_r1_0 : vec4<f32>,
    @align(16) pipe_to_base_r2_0 : vec4<f32>,
    @align(16) base_to_rendering_r0_0 : vec4<f32>,
    @align(16) base_to_rendering_r1_0 : vec4<f32>,
    @align(16) base_to_rendering_r2_0 : vec4<f32>,
    @align(16) rendering_to_pipe_r0_0 : vec4<f32>,
    @align(16) rendering_to_pipe_r1_0 : vec4<f32>,
    @align(16) rendering_to_pipe_r2_0 : vec4<f32>,
    @align(16) white_target_0 : f32,
    @align(4) black_target_0 : f32,
    @align(8) log2_paper_exposure_0 : f32,
    @align(4) film_fog_0 : f32,
    @align(16) film_power_0 : f32,
    @align(4) paper_power_0 : f32,
    @align(8) hue_preservation_0 : f32,
    @align(4) color_processing_0 : u32,
    @align(16) film_overflow_0 : f32,
    @align(4) film_underflow_0 : f32,
    @align(8) paper_exposure_0 : u32,
    @align(4) input_width_0 : u32,
    @align(16) input_height_0 : u32,
    @align(4) strip_left_log2_0 : f32,
    @align(8) strip_span_ev_0 : f32,
    @align(4) _pad0_0 : f32,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) sigmoid_0 : SigmoidParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(10) @group(0) var<storage, read_write> counts_0 : array<atomic<u32>>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

struct Tuple_0
{
     value0_0 : f32,
};

fn s_apply_dot_0( x_0 : vec3<f32>,  y_0 : vec3<f32>) -> Tuple_0
{
    var _S1 : Tuple_0 = Tuple_0( dot(x_0, y_0) );
    return _S1;
}

struct s_bwdCallableCtx_dot_0
{
     _S2 : vec3<f32>,
     _S3 : vec3<f32>,
};

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn _d_dot_0( dpx_0 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dpy_0 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_0 : f32)
{
    var x_d_result_0 : vec3<f32>;
    x_d_result_0[i32(0)] = (*dpy_0).primal_0[i32(0)] * dOut_0;
    var y_d_result_0 : vec3<f32>;
    y_d_result_0[i32(0)] = (*dpx_0).primal_0[i32(0)] * dOut_0;
    x_d_result_0[i32(1)] = (*dpy_0).primal_0[i32(1)] * dOut_0;
    y_d_result_0[i32(1)] = (*dpx_0).primal_0[i32(1)] * dOut_0;
    x_d_result_0[i32(2)] = (*dpy_0).primal_0[i32(2)] * dOut_0;
    y_d_result_0[i32(2)] = (*dpx_0).primal_0[i32(2)] * dOut_0;
    (*dpx_0).primal_0 = (*dpx_0).primal_0;
    (*dpx_0).differential_0 = x_d_result_0;
    (*dpy_0).primal_0 = (*dpy_0).primal_0;
    (*dpy_0).differential_0 = y_d_result_0;
    return;
}

fn s_bwdProp_dot_0( ctx_0 : s_bwdCallableCtx_dot_0,  d_x_0 : ptr<function, vec3<f32>>,  d_y_0 : ptr<function, vec3<f32>>,  d_out_0 : f32)
{
    var _S4 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S4.primal_0 = ctx_0._S2;
    var _S5 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S5.primal_0 = ctx_0._S3;
    _d_dot_0(&(_S4), &(_S5), d_out_0);
    (*d_x_0) = _S4.differential_0;
    (*d_y_0) = _S5.differential_0;
    return;
}

struct Tuple_1
{
     value0_1 : f32,
};

fn s_apply_exp2_0( x_1 : f32) -> Tuple_1
{
    var _S6 : Tuple_1 = Tuple_1( exp2(x_1) );
    return _S6;
}

struct s_bwdCallableCtx_exp2_0
{
     _S7 : f32,
};

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn _d_exp2_0( dpx_1 : ptr<function, DiffPair_float_0>,  dOut_1 : f32)
{
    var _S8 : f32 = exp2((*dpx_1).primal_0) * 0.69314718246459961f * dOut_1;
    (*dpx_1).primal_0 = (*dpx_1).primal_0;
    (*dpx_1).differential_0 = _S8;
    return;
}

fn s_bwdProp_exp2_0( ctx_1 : s_bwdCallableCtx_exp2_0,  d_x_1 : ptr<function, f32>,  d_out_1 : f32)
{
    var _S9 : DiffPair_float_0;
    _S9.primal_0 = ctx_1._S7;
    _d_exp2_0(&(_S9), d_out_1);
    (*d_x_1) = _S9.differential_0;
    return;
}

struct Tuple_2
{
     value0_2 : f32,
};

fn s_apply_log2_0( x_2 : f32) -> Tuple_2
{
    var _S10 : Tuple_2 = Tuple_2( log2(x_2) );
    return _S10;
}

struct s_bwdCallableCtx_log2_0
{
     _S11 : f32,
};

fn _d_log2_0( dpx_2 : ptr<function, DiffPair_float_0>,  dOut_2 : f32)
{
    var _S12 : f32 = 1.0f / ((*dpx_2).primal_0 * 0.69314718246459961f) * dOut_2;
    (*dpx_2).primal_0 = (*dpx_2).primal_0;
    (*dpx_2).differential_0 = _S12;
    return;
}

fn s_bwdProp_log2_0( ctx_2 : s_bwdCallableCtx_log2_0,  d_x_2 : ptr<function, f32>,  d_out_2 : f32)
{
    var _S13 : DiffPair_float_0;
    _S13.primal_0 = ctx_2._S11;
    _d_log2_0(&(_S13), d_out_2);
    (*d_x_2) = _S13.differential_0;
    return;
}

struct s_bwdCallableCtx_mul_0
{
     _S14 : mat3x3<f32>,
     _S15 : vec3<f32>,
};

struct DiffPair_matrixx3Cfloatx2C3x2C3x3E_0
{
     primal_0 : mat3x3<f32>,
     differential_0 : mat3x3<f32>,
};

fn _d_mul_0( left_0 : ptr<function, DiffPair_matrixx3Cfloatx2C3x2C3x3E_0>,  right_0 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_3 : vec3<f32>)
{
    var _S16 : f32 = (*left_0).primal_0[i32(0)][i32(0)] * dOut_3[i32(0)];
    var left_d_result_0 : mat3x3<f32>;
    left_d_result_0[i32(0)][i32(0)] = (*right_0).primal_0[i32(0)] * dOut_3[i32(0)];
    var sum_0 : f32 = _S16 + (*left_0).primal_0[i32(1)][i32(0)] * dOut_3[i32(1)];
    left_d_result_0[i32(1)][i32(0)] = (*right_0).primal_0[i32(0)] * dOut_3[i32(1)];
    var sum_1 : f32 = sum_0 + (*left_0).primal_0[i32(2)][i32(0)] * dOut_3[i32(2)];
    left_d_result_0[i32(2)][i32(0)] = (*right_0).primal_0[i32(0)] * dOut_3[i32(2)];
    var right_d_result_0 : vec3<f32>;
    right_d_result_0[i32(0)] = sum_1;
    var _S17 : f32 = (*left_0).primal_0[i32(0)][i32(1)] * dOut_3[i32(0)];
    left_d_result_0[i32(0)][i32(1)] = (*right_0).primal_0[i32(1)] * dOut_3[i32(0)];
    var sum_2 : f32 = _S17 + (*left_0).primal_0[i32(1)][i32(1)] * dOut_3[i32(1)];
    left_d_result_0[i32(1)][i32(1)] = (*right_0).primal_0[i32(1)] * dOut_3[i32(1)];
    var sum_3 : f32 = sum_2 + (*left_0).primal_0[i32(2)][i32(1)] * dOut_3[i32(2)];
    left_d_result_0[i32(2)][i32(1)] = (*right_0).primal_0[i32(1)] * dOut_3[i32(2)];
    right_d_result_0[i32(1)] = sum_3;
    var _S18 : f32 = (*left_0).primal_0[i32(0)][i32(2)] * dOut_3[i32(0)];
    left_d_result_0[i32(0)][i32(2)] = (*right_0).primal_0[i32(2)] * dOut_3[i32(0)];
    var sum_4 : f32 = _S18 + (*left_0).primal_0[i32(1)][i32(2)] * dOut_3[i32(1)];
    left_d_result_0[i32(1)][i32(2)] = (*right_0).primal_0[i32(2)] * dOut_3[i32(1)];
    var sum_5 : f32 = sum_4 + (*left_0).primal_0[i32(2)][i32(2)] * dOut_3[i32(2)];
    left_d_result_0[i32(2)][i32(2)] = (*right_0).primal_0[i32(2)] * dOut_3[i32(2)];
    right_d_result_0[i32(2)] = sum_5;
    (*left_0).primal_0 = (*left_0).primal_0;
    (*left_0).differential_0 = left_d_result_0;
    (*right_0).primal_0 = (*right_0).primal_0;
    (*right_0).differential_0 = right_d_result_0;
    return;
}

fn s_bwdProp_mul_0( ctx_3 : s_bwdCallableCtx_mul_0,  d_left_0 : ptr<function, mat3x3<f32>>,  d_right_0 : ptr<function, vec3<f32>>,  d_out_3 : vec3<f32>)
{
    var _S19 : DiffPair_matrixx3Cfloatx2C3x2C3x3E_0;
    _S19.primal_0 = ctx_3._S14;
    var _S20 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S20.primal_0 = ctx_3._S15;
    _d_mul_0(&(_S19), &(_S20), d_out_3);
    (*d_left_0) = _S19.differential_0;
    (*d_right_0) = _S20.differential_0;
    return;
}

struct Tuple_3
{
     value0_3 : f32,
};

fn s_apply_sqrt_0( x_3 : f32) -> Tuple_3
{
    var _S21 : Tuple_3 = Tuple_3( sqrt(x_3) );
    return _S21;
}

struct s_bwdCallableCtx_sqrt_0
{
     _S22 : f32,
};

fn _d_sqrt_0( dpx_3 : ptr<function, DiffPair_float_0>,  dOut_4 : f32)
{
    var _S23 : f32 = 0.5f / sqrt(max(1.00000001168609742e-07f, (*dpx_3).primal_0)) * dOut_4;
    (*dpx_3).primal_0 = (*dpx_3).primal_0;
    (*dpx_3).differential_0 = _S23;
    return;
}

fn s_bwdProp_sqrt_0( ctx_4 : s_bwdCallableCtx_sqrt_0,  d_x_3 : ptr<function, f32>,  d_out_4 : f32)
{
    var _S24 : DiffPair_float_0;
    _S24.primal_0 = ctx_4._S22;
    _d_sqrt_0(&(_S24), d_out_4);
    (*d_x_3) = _S24.differential_0;
    return;
}

struct Tuple_4
{
     value0_4 : f32,
};

fn s_apply_max_0( x_4 : f32,  y_1 : f32) -> Tuple_4
{
    var _S25 : Tuple_4 = Tuple_4( max(x_4, y_1) );
    return _S25;
}

struct s_bwdCallableCtx_max_0
{
     _S26 : f32,
     _S27 : f32,
};

fn _d_max_0( dpx_4 : ptr<function, DiffPair_float_0>,  dpy_1 : ptr<function, DiffPair_float_0>,  dOut_5 : f32)
{
    var _S28 : DiffPair_float_0 = (*dpx_4);
    var _S29 : f32;
    if((((*dpx_4).primal_0) > ((*dpy_1).primal_0)))
    {
        _S29 = dOut_5;
    }
    else
    {
        if((((*dpx_4).primal_0) < ((*dpy_1).primal_0)))
        {
            _S29 = 0.0f;
        }
        else
        {
            _S29 = 0.5f * dOut_5;
        }
    }
    (*dpx_4).primal_0 = _S28.primal_0;
    (*dpx_4).differential_0 = _S29;
    var _S30 : DiffPair_float_0 = (*dpy_1);
    if((((*dpy_1).primal_0) > (_S28.primal_0)))
    {
        _S29 = dOut_5;
    }
    else
    {
        if((((*dpy_1).primal_0) < ((*dpx_4).primal_0)))
        {
            _S29 = 0.0f;
        }
        else
        {
            _S29 = 0.5f * dOut_5;
        }
    }
    (*dpy_1).primal_0 = _S30.primal_0;
    (*dpy_1).differential_0 = _S29;
    return;
}

fn s_bwdProp_max_0( ctx_5 : s_bwdCallableCtx_max_0,  d_x_4 : ptr<function, f32>,  d_y_1 : ptr<function, f32>,  d_out_5 : f32)
{
    var _S31 : DiffPair_float_0;
    _S31.primal_0 = ctx_5._S26;
    var _S32 : DiffPair_float_0;
    _S32.primal_0 = ctx_5._S27;
    _d_max_0(&(_S31), &(_S32), d_out_5);
    (*d_x_4) = _S31.differential_0;
    (*d_y_1) = _S32.differential_0;
    return;
}

struct Tuple_5
{
     value0_5 : f32,
};

fn s_apply_min_0( x_5 : f32,  y_2 : f32) -> Tuple_5
{
    var _S33 : Tuple_5 = Tuple_5( min(x_5, y_2) );
    return _S33;
}

struct s_bwdCallableCtx_min_0
{
     _S34 : f32,
     _S35 : f32,
};

fn _d_min_0( dpx_5 : ptr<function, DiffPair_float_0>,  dpy_2 : ptr<function, DiffPair_float_0>,  dOut_6 : f32)
{
    var _S36 : DiffPair_float_0 = (*dpx_5);
    var _S37 : f32;
    if((((*dpx_5).primal_0) < ((*dpy_2).primal_0)))
    {
        _S37 = dOut_6;
    }
    else
    {
        if((((*dpx_5).primal_0) > ((*dpy_2).primal_0)))
        {
            _S37 = 0.0f;
        }
        else
        {
            _S37 = 0.5f * dOut_6;
        }
    }
    (*dpx_5).primal_0 = _S36.primal_0;
    (*dpx_5).differential_0 = _S37;
    var _S38 : DiffPair_float_0 = (*dpy_2);
    if((((*dpy_2).primal_0) < (_S36.primal_0)))
    {
        _S37 = dOut_6;
    }
    else
    {
        if((((*dpy_2).primal_0) > ((*dpx_5).primal_0)))
        {
            _S37 = 0.0f;
        }
        else
        {
            _S37 = 0.5f * dOut_6;
        }
    }
    (*dpy_2).primal_0 = _S38.primal_0;
    (*dpy_2).differential_0 = _S37;
    return;
}

fn s_bwdProp_min_0( ctx_6 : s_bwdCallableCtx_min_0,  d_x_5 : ptr<function, f32>,  d_y_2 : ptr<function, f32>,  d_out_6 : f32)
{
    var _S39 : DiffPair_float_0;
    _S39.primal_0 = ctx_6._S34;
    var _S40 : DiffPair_float_0;
    _S40.primal_0 = ctx_6._S35;
    _d_min_0(&(_S39), &(_S40), d_out_6);
    (*d_x_5) = _S39.differential_0;
    (*d_y_2) = _S40.differential_0;
    return;
}

struct Tuple_6
{
     value0_6 : vec3<f32>,
};

fn s_apply_clamp_0( x_6 : vec3<f32>,  minBound_0 : vec3<f32>,  maxBound_0 : vec3<f32>) -> Tuple_6
{
    var _S41 : Tuple_6 = Tuple_6( clamp(x_6, minBound_0, maxBound_0) );
    return _S41;
}

fn _d_clamp_0( dpx_6 : DiffPair_float_0,  dpMin_0 : DiffPair_float_0,  dpMax_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S42 : f32 = clamp(dpx_6.primal_0, dpMin_0.primal_0, dpMax_0.primal_0);
    var _S43 : bool;
    if(((dpx_6.primal_0) >= (dpMin_0.primal_0)))
    {
        _S43 = ((dpx_6.primal_0) <= (dpMax_0.primal_0));
    }
    else
    {
        _S43 = false;
    }
    var _S44 : f32;
    if(_S43)
    {
        _S44 = dpx_6.differential_0;
    }
    else
    {
        if(((dpx_6.primal_0) < (dpMin_0.primal_0)))
        {
            _S44 = dpMin_0.differential_0;
        }
        else
        {
            _S44 = dpMax_0.differential_0;
        }
    }
    var _S45 : DiffPair_float_0 = DiffPair_float_0( _S42, _S44 );
    return _S45;
}

var<workgroup> shared_counts_0 : array<atomic<u32>, i32(256)>;

fn desaturate_negative_values_0( rgb_0 : vec3<f32>) -> vec3<f32>
{
    var _S46 : f32 = rgb_0.x;
    var _S47 : f32 = rgb_0.y;
    var _S48 : f32 = rgb_0.z;
    var _S49 : f32 = max((_S46 + _S47 + _S48) / 3.0f, 0.0f);
    var _S50 : f32 = min(_S46, min(_S47, _S48));
    var factor_0 : f32;
    if((_S50 < 0.0f))
    {
        factor_0 = - _S49 / (_S50 - _S49);
    }
    else
    {
        factor_0 = 1.0f;
    }
    var _S51 : vec3<f32> = vec3<f32>(_S49);
    return _S51 + vec3<f32>(factor_0) * (rgb_0 - _S51);
}

fn to_rendering_0( _S52 : vec3<f32>) -> vec3<f32>
{
    return (((desaturate_negative_values_0((((_S52) * (mat3x3<f32>(params_0.sigmoid_0.pipe_to_base_r0_0.xyz, params_0.sigmoid_0.pipe_to_base_r1_0.xyz, params_0.sigmoid_0.pipe_to_base_r2_0.xyz)))))) * (mat3x3<f32>(params_0.sigmoid_0.base_to_rendering_r0_0.xyz, params_0.sigmoid_0.base_to_rendering_r1_0.xyz, params_0.sigmoid_0.base_to_rendering_r2_0.xyz))));
}

fn curve_input_0( _S53 : vec3<f32>) -> vec3<f32>
{
    var rgb_1 : vec3<f32> = clamp(_S53, vec3<f32>(-1.00000001504746622e+30f), vec3<f32>(1.00000001504746622e+30f));
    if((params_0.sigmoid_0.color_processing_0) == u32(1))
    {
        var positive_0 : vec3<f32> = desaturate_negative_values_0(rgb_1);
        return vec3<f32>(((positive_0.x + positive_0.y + positive_0.z) / 3.0f));
    }
    return to_rendering_0(rgb_1);
}

fn strip_encoded_0( _S54 : f32) -> f32
{
    return (log2(max(_S54, 1.00000000317107685e-30f)) - params_0.sigmoid_0.strip_left_log2_0) / params_0.sigmoid_0.strip_span_ev_0;
}

fn SigmoidHistogramRead_encoded_0( i_0 : u32) -> vec3<f32>
{
    var _S55 : vec3<f32> = curve_input_0(input_0[i_0].xyz);
    return vec3<f32>(strip_encoded_0(_S55.x), strip_encoded_0(_S55.y), strip_encoded_0(_S55.z));
}

fn histogram_bin_0( encoded_0 : f32) -> u32
{
    return min(u32(clamp(encoded_0 * 256.0f, 0.0f, 255.0f)), u32(255));
}

fn count_input_histogram_0( size_0 : vec2<u32>,  group_0 : vec3<u32>,  local_0 : vec3<u32>,  index_0 : u32)
{
    atomicStore(&(shared_counts_0[index_0]), u32(0));
    workgroupBarrier();
    var _S56 : vec2<u32> = group_0.xy * vec2<u32>(u32(64)) + local_0.xy;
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
            var at_0 : vec2<u32> = _S56 + vec2<u32>(bx_0, by_0) * vec2<u32>(u32(16));
            var _S57 : u32 = at_0.x;
            var _S58 : u32 = size_0.x;
            var _S59 : bool;
            if((_S57 < _S58))
            {
                _S59 = ((at_0.y) < (size_0.y));
            }
            else
            {
                _S59 = false;
            }
            if(_S59)
            {
                var _S60 : vec3<f32> = SigmoidHistogramRead_encoded_0(at_0.y * _S58 + _S57);
                var _S61 : u32 = atomicAdd(&(shared_counts_0[histogram_bin_0(_S60.x)]), u32(1));
                var _S62 : u32 = atomicAdd(&(shared_counts_0[histogram_bin_0(_S60.y)]), u32(1));
                var _S63 : u32 = atomicAdd(&(shared_counts_0[histogram_bin_0(_S60.z)]), u32(1));
            }
            bx_0 = bx_0 + u32(1);
        }
        by_0 = by_0 + u32(1);
    }
    workgroupBarrier();
    var count_0 : u32 = atomicLoad(&(shared_counts_0[index_0]));
    if(count_0 != u32(0))
    {
        var _S64 : u32 = atomicAdd(&(counts_0[index_0]), count_0);
    }
    return;
}

fn _d_dot_1( dpx_7 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_3 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_float_0
{
    var _S65 : DiffPair_float_0 = DiffPair_float_0( dpx_7.primal_0[i32(0)] * dpy_3.primal_0[i32(0)] + dpx_7.primal_0[i32(1)] * dpy_3.primal_0[i32(1)] + dpx_7.primal_0[i32(2)] * dpy_3.primal_0[i32(2)], dpx_7.primal_0[i32(0)] * dpy_3.differential_0[i32(0)] + dpy_3.primal_0[i32(0)] * dpx_7.differential_0[i32(0)] + dpx_7.primal_0[i32(1)] * dpy_3.differential_0[i32(1)] + dpy_3.primal_0[i32(1)] * dpx_7.differential_0[i32(1)] + dpx_7.primal_0[i32(2)] * dpy_3.differential_0[i32(2)] + dpy_3.primal_0[i32(2)] * dpx_7.differential_0[i32(2)] );
    return _S65;
}

fn _d_sqrt_1( dpx_8 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S66 : DiffPair_float_0 = DiffPair_float_0( sqrt(dpx_8.primal_0), 0.5f / sqrt(max(1.00000001168609742e-07f, dpx_8.primal_0)) * dpx_8.differential_0 );
    return _S66;
}

fn _d_exp2_1( dpx_9 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S67 : f32 = exp2(dpx_9.primal_0);
    var _S68 : DiffPair_float_0 = DiffPair_float_0( _S67, _S67 * 0.69314718246459961f * dpx_9.differential_0 );
    return _S68;
}

fn _d_log2_1( dpx_10 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S69 : DiffPair_float_0 = DiffPair_float_0( log2(dpx_10.primal_0), 1.0f / (dpx_10.primal_0 * 0.69314718246459961f) * dpx_10.differential_0 );
    return _S69;
}

fn _d_min_1( dpx_11 : DiffPair_float_0,  dpy_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S70 : f32 = min(dpx_11.primal_0, dpy_4.primal_0);
    var _S71 : f32;
    if(((dpx_11.primal_0) < (dpy_4.primal_0)))
    {
        _S71 = dpx_11.differential_0;
    }
    else
    {
        if(((dpx_11.primal_0) > (dpy_4.primal_0)))
        {
            _S71 = dpy_4.differential_0;
        }
        else
        {
            _S71 = 0.5f * (dpx_11.differential_0 + dpy_4.differential_0);
        }
    }
    var _S72 : DiffPair_float_0 = DiffPair_float_0( _S70, _S71 );
    return _S72;
}

fn _d_max_1( dpx_12 : DiffPair_float_0,  dpy_5 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S73 : f32 = max(dpx_12.primal_0, dpy_5.primal_0);
    var _S74 : f32;
    if(((dpx_12.primal_0) > (dpy_5.primal_0)))
    {
        _S74 = dpx_12.differential_0;
    }
    else
    {
        if(((dpx_12.primal_0) < (dpy_5.primal_0)))
        {
            _S74 = dpy_5.differential_0;
        }
        else
        {
            _S74 = 0.5f * (dpx_12.differential_0 + dpy_5.differential_0);
        }
    }
    var _S75 : DiffPair_float_0 = DiffPair_float_0( _S73, _S74 );
    return _S75;
}

fn _d_clamp_vector_0( dpx_13 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_6 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpz_0 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S76 : DiffPair_float_0 = DiffPair_float_0( dpx_13.primal_0[i32(0)], dpx_13.differential_0[i32(0)] );
    var _S77 : DiffPair_float_0 = DiffPair_float_0( dpy_6.primal_0[i32(0)], dpy_6.differential_0[i32(0)] );
    var _S78 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(0)], dpz_0.differential_0[i32(0)] );
    var dp_elem_0 : DiffPair_float_0 = _d_clamp_0(_S76, _S77, _S78);
    var result_0 : vec3<f32>;
    result_0[i32(0)] = dp_elem_0.primal_0;
    var d_result_0 : vec3<f32>;
    d_result_0[i32(0)] = dp_elem_0.differential_0;
    var _S79 : DiffPair_float_0 = DiffPair_float_0( dpx_13.primal_0[i32(1)], dpx_13.differential_0[i32(1)] );
    var _S80 : DiffPair_float_0 = DiffPair_float_0( dpy_6.primal_0[i32(1)], dpy_6.differential_0[i32(1)] );
    var _S81 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(1)], dpz_0.differential_0[i32(1)] );
    var dp_elem_1 : DiffPair_float_0 = _d_clamp_0(_S79, _S80, _S81);
    result_0[i32(1)] = dp_elem_1.primal_0;
    d_result_0[i32(1)] = dp_elem_1.differential_0;
    var _S82 : DiffPair_float_0 = DiffPair_float_0( dpx_13.primal_0[i32(2)], dpx_13.differential_0[i32(2)] );
    var _S83 : DiffPair_float_0 = DiffPair_float_0( dpy_6.primal_0[i32(2)], dpy_6.differential_0[i32(2)] );
    var _S84 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(2)], dpz_0.differential_0[i32(2)] );
    var dp_elem_2 : DiffPair_float_0 = _d_clamp_0(_S82, _S83, _S84);
    result_0[i32(2)] = dp_elem_2.primal_0;
    d_result_0[i32(2)] = dp_elem_2.differential_0;
    var _S85 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( result_0, d_result_0 );
    return _S85;
}

struct SigmoidCurve_0
{
     white_target_1 : f32,
     black_target_1 : f32,
     log2_paper_exposure_1 : f32,
     film_fog_1 : f32,
     film_power_1 : f32,
     paper_power_1 : f32,
     hue_preservation_1 : f32,
};

fn SigmoidCurve_x24_syn_dadd_0( SLANG_anonymous_0_0 : SigmoidCurve_0,  SLANG_anonymous_1_0 : SigmoidCurve_0) -> SigmoidCurve_0
{
    var result_1 : SigmoidCurve_0;
    result_1.white_target_1 = SLANG_anonymous_0_0.white_target_1 + SLANG_anonymous_1_0.white_target_1;
    result_1.black_target_1 = SLANG_anonymous_0_0.black_target_1 + SLANG_anonymous_1_0.black_target_1;
    result_1.log2_paper_exposure_1 = SLANG_anonymous_0_0.log2_paper_exposure_1 + SLANG_anonymous_1_0.log2_paper_exposure_1;
    result_1.film_fog_1 = SLANG_anonymous_0_0.film_fog_1 + SLANG_anonymous_1_0.film_fog_1;
    result_1.film_power_1 = SLANG_anonymous_0_0.film_power_1 + SLANG_anonymous_1_0.film_power_1;
    result_1.paper_power_1 = SLANG_anonymous_0_0.paper_power_1 + SLANG_anonymous_1_0.paper_power_1;
    result_1.hue_preservation_1 = SLANG_anonymous_0_0.hue_preservation_1 + SLANG_anonymous_1_0.hue_preservation_1;
    return result_1;
}

fn SigmoidCurve_x24_syn_dzero_0() -> SigmoidCurve_0
{
    var result_2 : SigmoidCurve_0;
    result_2.white_target_1 = 0.0f;
    result_2.black_target_1 = 0.0f;
    result_2.log2_paper_exposure_1 = 0.0f;
    result_2.film_fog_1 = 0.0f;
    result_2.film_power_1 = 0.0f;
    result_2.paper_power_1 = 0.0f;
    result_2.hue_preservation_1 = 0.0f;
    return result_2;
}

struct Tuple_7
{
     value0_7 : f32,
};

struct SigmoidParams_0
{
     pipe_to_base_r0_0 : vec4<f32>,
     pipe_to_base_r1_0 : vec4<f32>,
     pipe_to_base_r2_0 : vec4<f32>,
     base_to_rendering_r0_0 : vec4<f32>,
     base_to_rendering_r1_0 : vec4<f32>,
     base_to_rendering_r2_0 : vec4<f32>,
     rendering_to_pipe_r0_0 : vec4<f32>,
     rendering_to_pipe_r1_0 : vec4<f32>,
     rendering_to_pipe_r2_0 : vec4<f32>,
     white_target_0 : f32,
     black_target_0 : f32,
     log2_paper_exposure_0 : f32,
     film_fog_0 : f32,
     film_power_0 : f32,
     paper_power_0 : f32,
     hue_preservation_0 : f32,
     color_processing_0 : u32,
     film_overflow_0 : f32,
     film_underflow_0 : f32,
     paper_exposure_0 : u32,
     input_width_0 : u32,
     input_height_0 : u32,
     strip_left_log2_0 : f32,
     strip_span_ev_0 : f32,
     _pad0_0 : f32,
};

fn s_apply_loglogistic_0( x_7 : f32,  p_0 : SigmoidParams_0,  _S86 : SigmoidCurve_0) -> Tuple_7
{
    var film_0 : f32 = _S86.film_fog_1 + s_apply_max_0(x_7, 0.0f).value0_4;
    var _runFlag_0 : bool;
    if((film_0 >= (p_0.film_overflow_0)))
    {
        _runFlag_0 = true;
    }
    else
    {
        _runFlag_0 = (p_0.paper_exposure_0) == u32(2);
    }
    var softplus_0 : f32;
    if(_runFlag_0)
    {
        softplus_0 = _S86.white_target_1;
    }
    var _S87 : bool = !_runFlag_0;
    if(_S87)
    {
        if((film_0 <= (p_0.film_underflow_0)))
        {
            _runFlag_0 = true;
        }
        else
        {
            _runFlag_0 = (p_0.paper_exposure_0) == u32(1);
        }
        if(_runFlag_0)
        {
            _runFlag_0 = false;
            softplus_0 = 0.0f;
        }
        else
        {
            _runFlag_0 = _S87;
        }
        if(_runFlag_0)
        {
            var u_0 : f32 = _S86.log2_paper_exposure_1 - _S86.film_power_1 * s_apply_log2_0(film_0).value0_2;
            if((u_0 > 0.0f))
            {
                softplus_0 = u_0 + s_apply_log2_0(1.0f + s_apply_exp2_0(- u_0).value0_1).value0_2;
            }
            else
            {
                softplus_0 = s_apply_log2_0(1.0f + s_apply_exp2_0(u_0).value0_1).value0_2;
            }
            softplus_0 = _S86.white_target_1 * s_apply_exp2_0(- _S86.paper_power_1 * softplus_0).value0_1;
        }
    }
    var _S88 : Tuple_7;
    _S88.value0_7 = softplus_0;
    return _S88;
}

struct s_paramCtx_s_bwdCallableCtx_loglogistic_0
{
     value0_8 : f32,
     value1_0 : SigmoidParams_0,
     value2_0 : SigmoidCurve_0,
};

struct s_bwdCallableCtx_loglogistic_0
{
     value0_9 : s_paramCtx_s_bwdCallableCtx_loglogistic_0,
};

fn s_bwdProp_loglogistic_0( _S89 : s_bwdCallableCtx_loglogistic_0,  _S90 : ptr<function, SigmoidCurve_0>,  _S91 : f32)
{
    var film_1 : f32 = _S89.value0_9.value2_0.film_fog_1 + s_apply_max_0(_S89.value0_9.value0_8, 0.0f).value0_4;
    var _S92 : bool;
    if((film_1 >= (_S89.value0_9.value1_0.film_overflow_0)))
    {
        _S92 = true;
    }
    else
    {
        _S92 = (_S89.value0_9.value1_0.paper_exposure_0) == u32(2);
    }
    var _S93 : bool = !_S92;
    var _S94 : bool;
    var _runFlag_1 : bool;
    var _S95 : bool;
    var softplus_1 : f32;
    var _S96 : f32;
    var _S97 : f32;
    var _S98 : f32;
    var _S99 : f32;
    var _S100 : f32;
    var _S101 : s_bwdCallableCtx_log2_0;
    var _S102 : s_bwdCallableCtx_log2_0;
    var _S103 : s_bwdCallableCtx_log2_0;
    var _S104 : s_bwdCallableCtx_exp2_0;
    var _S105 : s_bwdCallableCtx_exp2_0;
    var _S106 : s_bwdCallableCtx_exp2_0;
    if(_S93)
    {
        if((film_1 <= (_S89.value0_9.value1_0.film_underflow_0)))
        {
            _S94 = true;
        }
        else
        {
            _S94 = (_S89.value0_9.value1_0.paper_exposure_0) == u32(1);
        }
        if(_S94)
        {
            _runFlag_1 = false;
        }
        else
        {
            _runFlag_1 = _S93;
        }
        if(_runFlag_1)
        {
            var _S107 : Tuple_2 = s_apply_log2_0(film_1);
            var _S108 : s_bwdCallableCtx_log2_0;
            _S108._S11 = film_1;
            var _S109 : s_bwdCallableCtx_log2_0 = _S108;
            var u_1 : f32 = _S89.value0_9.value2_0.log2_paper_exposure_1 - _S89.value0_9.value2_0.film_power_1 * _S107.value0_2;
            var _S110 : bool = (u_1 > 0.0f);
            if(_S110)
            {
                var _S111 : f32 = - u_1;
                var _S112 : Tuple_1 = s_apply_exp2_0(_S111);
                var _S113 : s_bwdCallableCtx_exp2_0;
                _S113._S7 = _S111;
                var _S114 : f32 = 1.0f + _S112.value0_1;
                var _S115 : Tuple_2 = s_apply_log2_0(_S114);
                var _S116 : s_bwdCallableCtx_log2_0;
                _S116._S11 = _S114;
                softplus_1 = u_1 + _S115.value0_2;
                _S101 = _S116;
                _S104 = _S113;
                _S102._S11 = 0.0f;
                _S105._S7 = 0.0f;
            }
            else
            {
                var _S117 : Tuple_1 = s_apply_exp2_0(u_1);
                var _S118 : s_bwdCallableCtx_exp2_0;
                _S118._S7 = u_1;
                var _S119 : f32 = 1.0f + _S117.value0_1;
                var _S120 : Tuple_2 = s_apply_log2_0(_S119);
                var _S121 : s_bwdCallableCtx_log2_0;
                _S121._S11 = _S119;
                softplus_1 = _S120.value0_2;
                _S101._S11 = 0.0f;
                _S104._S7 = 0.0f;
                _S102 = _S121;
                _S105 = _S118;
            }
            var _S122 : f32 = - _S89.value0_9.value2_0.paper_power_1;
            var _S123 : f32 = _S122 * softplus_1;
            var _S124 : Tuple_1 = s_apply_exp2_0(_S123);
            var _S125 : s_bwdCallableCtx_exp2_0;
            _S125._S7 = _S123;
            var _S126 : f32 = softplus_1;
            var _S127 : s_bwdCallableCtx_exp2_0 = _S104;
            var _S128 : s_bwdCallableCtx_exp2_0 = _S105;
            softplus_1 = _S89.value0_9.value2_0.white_target_1;
            _S96 = _S124.value0_1;
            _S104 = _S125;
            _S97 = _S122;
            _S98 = _S126;
            _S95 = _S110;
            _S105 = _S127;
            _S106 = _S128;
            _S99 = _S89.value0_9.value2_0.film_power_1;
            _S100 = _S107.value0_2;
            _S103 = _S109;
        }
        else
        {
            softplus_1 = 0.0f;
            _S96 = 0.0f;
            _S104._S7 = 0.0f;
            _S97 = 0.0f;
            _S98 = 0.0f;
            _S95 = false;
            _S101._S11 = 0.0f;
            _S105._S7 = 0.0f;
            _S102._S11 = 0.0f;
            _S106._S7 = 0.0f;
            _S99 = 0.0f;
            _S100 = 0.0f;
            _S103._S11 = 0.0f;
        }
        var _S129 : bool = _S94;
        _S94 = _runFlag_1;
        _runFlag_1 = _S95;
        _S95 = _S129;
    }
    else
    {
        _S94 = false;
        softplus_1 = 0.0f;
        _S96 = 0.0f;
        _S104._S7 = 0.0f;
        _S97 = 0.0f;
        _S98 = 0.0f;
        _runFlag_1 = false;
        _S101._S11 = 0.0f;
        _S105._S7 = 0.0f;
        _S102._S11 = 0.0f;
        _S106._S7 = 0.0f;
        _S99 = 0.0f;
        _S100 = 0.0f;
        _S103._S11 = 0.0f;
        _S95 = false;
    }
    var _S130 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dzero_0();
    var _S131 : SigmoidCurve_0;
    if(_S93)
    {
        if(_S94)
        {
            var _S132 : f32 = softplus_1 * _S91;
            var _S133 : f32 = _S96 * _S91;
            var _S134 : f32 = 0.0f;
            s_bwdProp_exp2_0(_S104, &(_S134), _S132);
            var _S135 : f32 = _S97 * _S134;
            var _S136 : f32 = - (_S98 * _S134);
            var _S137 : SigmoidCurve_0 = _S130;
            _S137.paper_power_1 = _S136;
            _S137.white_target_1 = _S133;
            var _S138 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dadd_0(_S130, _S137);
            if(_runFlag_1)
            {
                var _S139 : f32 = 0.0f;
                s_bwdProp_log2_0(_S101, &(_S139), _S135);
                var _S140 : f32 = 0.0f;
                s_bwdProp_exp2_0(_S105, &(_S140), _S139);
                softplus_1 = _S135 + - _S140;
            }
            else
            {
                var _S141 : f32 = 0.0f;
                s_bwdProp_log2_0(_S102, &(_S141), _S135);
                var _S142 : f32 = 0.0f;
                s_bwdProp_exp2_0(_S106, &(_S142), _S141);
                softplus_1 = _S142;
            }
            var _S143 : f32 = - softplus_1;
            var _S144 : f32 = _S99 * _S143;
            var _S145 : f32 = _S100 * _S143;
            var _S146 : f32 = 0.0f;
            s_bwdProp_log2_0(_S103, &(_S146), _S144);
            var _S147 : SigmoidCurve_0 = _S130;
            _S147.film_power_1 = _S145;
            _S147.log2_paper_exposure_1 = softplus_1;
            var _S148 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dadd_0(_S138, _S147);
            softplus_1 = 0.0f;
            _S131 = _S148;
            _S96 = _S146;
        }
        else
        {
            softplus_1 = _S91;
            _S131 = _S130;
            _S96 = 0.0f;
        }
        if(_S95)
        {
            softplus_1 = 0.0f;
        }
    }
    else
    {
        softplus_1 = _S91;
        _S131 = _S130;
        _S96 = 0.0f;
    }
    if(_S92)
    {
        var _S149 : SigmoidCurve_0 = _S130;
        _S149.white_target_1 = softplus_1;
        _S131 = SigmoidCurve_x24_syn_dadd_0(_S131, _S149);
    }
    var _S150 : SigmoidCurve_0 = _S130;
    _S150.film_fog_1 = _S96;
    (*_S90) = SigmoidCurve_x24_syn_dadd_0(_S131, _S150);
    return;
}

struct s_paramCtx_s_bwdCallableCtx_rgb_ratio_0
{
     value0_10 : vec3<f32>,
     value1_1 : SigmoidParams_0,
     value2_1 : SigmoidCurve_0,
};

struct s_bwdCallableCtx_rgb_ratio_0
{
     value0_11 : s_paramCtx_s_bwdCallableCtx_rgb_ratio_0,
};

fn s_bwdProp_rgb_ratio_0( _S151 : s_bwdCallableCtx_rgb_ratio_0,  _S152 : ptr<function, SigmoidCurve_0>,  _S153 : vec3<f32>)
{
    var positive_1 : vec3<f32> = desaturate_negative_values_0(_S151.value0_11.value0_10);
    var luma_0 : f32 = (positive_1.x + positive_1.y + positive_1.z) / 3.0f;
    var _S154 : Tuple_7 = s_apply_loglogistic_0(luma_0, _S151.value0_11.value1_1, _S151.value0_11.value2_1);
    var _S155 : s_paramCtx_s_bwdCallableCtx_loglogistic_0;
    _S155.value0_8 = luma_0;
    _S155.value1_0 = _S151.value0_11.value1_1;
    _S155.value2_0 = _S151.value0_11.value2_1;
    var _S156 : s_bwdCallableCtx_loglogistic_0 = s_bwdCallableCtx_loglogistic_0( _S155 );
    var _S157 : bool = (luma_0 > 9.99999971718068537e-10f);
    var scaled_0 : vec3<f32>;
    if(_S157)
    {
        scaled_0 = vec3<f32>((_S154.value0_7 / luma_0)) * positive_1;
    }
    else
    {
        scaled_0 = vec3<f32>(_S154.value0_7);
    }
    var _S158 : f32 = scaled_0.x;
    var _S159 : f32 = scaled_0.y;
    var _S160 : f32 = scaled_0.z;
    var _S161 : Tuple_5 = s_apply_min_0(_S159, _S160);
    var _S162 : s_bwdCallableCtx_min_0;
    _S162._S34 = _S159;
    _S162._S35 = _S160;
    var _S163 : s_bwdCallableCtx_min_0 = _S162;
    var _S164 : Tuple_5 = s_apply_min_0(_S158, _S161.value0_5);
    var _S165 : s_bwdCallableCtx_min_0;
    _S165._S34 = _S158;
    _S165._S35 = _S161.value0_5;
    var _S166 : s_bwdCallableCtx_min_0 = _S165;
    var _S167 : Tuple_4 = s_apply_max_0(_S159, _S160);
    var _S168 : s_bwdCallableCtx_max_0;
    _S168._S26 = _S159;
    _S168._S27 = _S160;
    var _S169 : s_bwdCallableCtx_max_0 = _S168;
    var _S170 : Tuple_4 = s_apply_max_0(_S158, _S167.value0_4);
    var _S171 : s_bwdCallableCtx_max_0;
    _S171._S26 = _S158;
    _S171._S27 = _S167.value0_4;
    var _S172 : s_bwdCallableCtx_max_0 = _S171;
    var _S173 : f32 = _S151.value0_11.value2_1.white_target_1 - _S154.value0_7;
    var _S174 : f32 = _S170.value0_4 - _S154.value0_7;
    var _S175 : Tuple_4 = s_apply_max_0(_S174, 0.0f);
    var _S176 : s_bwdCallableCtx_max_0;
    _S176._S26 = _S174;
    _S176._S27 = 0.0f;
    var _S177 : s_bwdCallableCtx_max_0 = _S176;
    var _S178 : f32 = _S175.value0_4 + 9.99999997475242708e-07f;
    var display_border_vs_chroma_white_0 : f32 = _S173 / _S178;
    var _S179 : f32 = _S178 * _S178;
    var _S180 : f32 = _S151.value0_11.value2_1.black_target_1 - _S154.value0_7;
    var _S181 : f32 = _S164.value0_5 - _S154.value0_7;
    var _S182 : Tuple_5 = s_apply_min_0(_S181, 0.0f);
    var _S183 : s_bwdCallableCtx_min_0;
    _S183._S34 = _S181;
    _S183._S35 = 0.0f;
    var _S184 : s_bwdCallableCtx_min_0 = _S183;
    var _S185 : f32 = _S182.value0_5 - 9.99999997475242708e-07f;
    var display_border_vs_chroma_black_0 : f32 = _S180 / _S185;
    var _S186 : f32 = _S185 * _S185;
    var _S187 : Tuple_5 = s_apply_min_0(display_border_vs_chroma_white_0, display_border_vs_chroma_black_0);
    var _S188 : s_bwdCallableCtx_min_0;
    _S188._S34 = display_border_vs_chroma_white_0;
    _S188._S35 = display_border_vs_chroma_black_0;
    var _S189 : s_bwdCallableCtx_min_0 = _S188;
    var _S190 : f32 = _S154.value0_7 - _S164.value0_5;
    var _S191 : f32 = _S154.value0_7 + 9.99999997475242708e-07f;
    var chroma_vs_mapping_border_0 : f32 = _S190 / _S191;
    var _S192 : f32 = _S191 * _S191;
    var _S193 : f32 = chroma_vs_mapping_border_0 * _S187.value0_5 + 9.99999997475242708e-07f;
    var pixel_chroma_adjustment_0 : f32 = 1.0f / _S193;
    var _S194 : f32 = _S193 * _S193;
    var _S195 : f32 = 2.0f * chroma_vs_mapping_border_0;
    var _S196 : f32 = 1.0f - chroma_vs_mapping_border_0 * chroma_vs_mapping_border_0 + 9.99999997475242708e-07f;
    var _S197 : f32 = _S195 / _S196;
    var _S198 : f32 = _S196 * _S196;
    var hyperbolic_chroma_0 : f32 = _S197 * pixel_chroma_adjustment_0;
    var _S199 : f32 = hyperbolic_chroma_0 * hyperbolic_chroma_0 + 1.0f;
    var _S200 : Tuple_3 = s_apply_sqrt_0(_S199);
    var _S201 : s_bwdCallableCtx_sqrt_0;
    _S201._S22 = _S199;
    var _S202 : s_bwdCallableCtx_sqrt_0 = _S201;
    var _S203 : f32 = 1.0f + _S200.value0_3;
    var _S204 : f32 = hyperbolic_chroma_0 / _S203;
    var _S205 : f32 = _S203 * _S203;
    var chroma_factor_0 : f32 = _S204 * _S187.value0_5;
    var _S206 : vec3<f32> = scaled_0 - vec3<f32>(_S154.value0_7);
    var _S207 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dzero_0();
    var _S208 : f32 = _S153[i32(0)] + _S153[i32(1)] + _S153[i32(2)];
    var _S209 : vec3<f32> = vec3<f32>(chroma_factor_0) * _S153;
    var _S210 : vec3<f32> = _S206 * _S153;
    var _S211 : f32 = _S210[i32(0)] + _S210[i32(1)] + _S210[i32(2)];
    var _S212 : vec3<f32> = (vec3<f32>(0) - _S209);
    var _S213 : f32 = _S212[i32(0)] + _S212[i32(1)] + _S212[i32(2)];
    var _S214 : f32 = _S204 * _S211;
    var _S215 : f32 = _S187.value0_5 * _S211 / _S205;
    var _S216 : f32 = hyperbolic_chroma_0 * - _S215;
    var _S217 : f32 = _S203 * _S215;
    var _S218 : f32 = 0.0f;
    s_bwdProp_sqrt_0(_S202, &(_S218), _S216);
    var _S219 : f32 = hyperbolic_chroma_0 * _S218;
    var _S220 : f32 = _S217 + _S219 + _S219;
    var _S221 : f32 = pixel_chroma_adjustment_0 * _S220 / _S198;
    var _S222 : f32 = chroma_vs_mapping_border_0 * - (_S195 * - _S221);
    var _S223 : f32 = - (_S197 * _S220 / _S194);
    var _S224 : f32 = (_S222 + _S222 + 2.0f * (_S196 * _S221) + _S187.value0_5 * _S223) / _S192;
    var _S225 : f32 = _S190 * - _S224;
    var _S226 : f32 = _S191 * _S224;
    var _S227 : f32 = - _S226;
    var _S228 : f32 = _S214 + chroma_vs_mapping_border_0 * _S223;
    var _S229 : f32 = 0.0f;
    var _S230 : f32 = 0.0f;
    s_bwdProp_min_0(_S189, &(_S229), &(_S230), _S228);
    var _S231 : f32 = _S230 / _S186;
    var _S232 : f32 = _S180 * - _S231;
    var _S233 : f32 = _S185 * _S231;
    var _S234 : f32 = 0.0f;
    var _S235 : f32 = 0.0f;
    s_bwdProp_min_0(_S184, &(_S234), &(_S235), _S232);
    var _S236 : f32 = - _S234;
    var _S237 : f32 = - _S233;
    var _S238 : f32 = _S229 / _S179;
    var _S239 : f32 = _S173 * - _S238;
    var _S240 : f32 = _S178 * _S238;
    var _S241 : f32 = 0.0f;
    var _S242 : f32 = 0.0f;
    s_bwdProp_max_0(_S177, &(_S241), &(_S242), _S239);
    var _S243 : f32 = - _S241;
    var _S244 : f32 = - _S240;
    var _S245 : f32 = 0.0f;
    var _S246 : f32 = 0.0f;
    s_bwdProp_max_0(_S172, &(_S245), &(_S246), _S241);
    var _S247 : f32 = 0.0f;
    var _S248 : f32 = 0.0f;
    s_bwdProp_max_0(_S169, &(_S247), &(_S248), _S246);
    var _S249 : f32 = _S227 + _S234;
    var _S250 : f32 = 0.0f;
    var _S251 : f32 = 0.0f;
    s_bwdProp_min_0(_S166, &(_S250), &(_S251), _S249);
    var _S252 : f32 = 0.0f;
    var _S253 : f32 = 0.0f;
    s_bwdProp_min_0(_S163, &(_S252), &(_S253), _S251);
    var _S254 : vec3<f32> = _S209 + vec3<f32>(_S245 + _S250, _S247 + _S252, _S248 + _S253);
    var _S255 : f32 = _S208 + _S213 + _S225 + _S226 + _S236 + _S237 + _S243 + _S244;
    var _S256 : SigmoidCurve_0 = _S207;
    _S256.black_target_1 = _S233;
    _S256.white_target_1 = _S240;
    var _S257 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dadd_0(_S207, _S256);
    var _S258 : f32;
    if(_S157)
    {
        var _S259 : vec3<f32> = positive_1 * _S254;
        _S258 = (_S259[i32(0)] + _S259[i32(1)] + _S259[i32(2)]) / luma_0 + _S255;
    }
    else
    {
        _S258 = _S254[i32(0)] + _S254[i32(1)] + _S254[i32(2)] + _S255;
    }
    var _S260 : SigmoidCurve_0;
    _S260.white_target_1 = 0.0f;
    _S260.black_target_1 = 0.0f;
    _S260.log2_paper_exposure_1 = 0.0f;
    _S260.film_fog_1 = 0.0f;
    _S260.film_power_1 = 0.0f;
    _S260.paper_power_1 = 0.0f;
    _S260.hue_preservation_1 = 0.0f;
    s_bwdProp_loglogistic_0(_S156, &(_S260), _S258);
    (*_S152) = SigmoidCurve_x24_syn_dadd_0(_S260, _S257);
    return;
}

fn to_rendering_1( rgb_2 : vec3<f32>,  p_1 : SigmoidParams_0) -> vec3<f32>
{
    return (((desaturate_negative_values_0((((rgb_2) * (mat3x3<f32>(p_1.pipe_to_base_r0_0.xyz, p_1.pipe_to_base_r1_0.xyz, p_1.pipe_to_base_r2_0.xyz)))))) * (mat3x3<f32>(p_1.base_to_rendering_r0_0.xyz, p_1.base_to_rendering_r1_0.xyz, p_1.base_to_rendering_r2_0.xyz))));
}

fn one_hot_0( i_1 : u32) -> vec3<f32>
{
    var _S261 : f32;
    if(i_1 == u32(0))
    {
        _S261 = 1.0f;
    }
    else
    {
        _S261 = 0.0f;
    }
    var _S262 : f32;
    if(i_1 == u32(1))
    {
        _S262 = 1.0f;
    }
    else
    {
        _S262 = 0.0f;
    }
    var _S263 : f32;
    if(i_1 == u32(2))
    {
        _S263 = 1.0f;
    }
    else
    {
        _S263 = 0.0f;
    }
    return vec3<f32>(_S261, _S262, _S263);
}

struct HueOrder_0
{
     min_0 : vec3<f32>,
     mid_0 : vec3<f32>,
     max_0 : vec3<f32>,
     midscale_0 : f32,
     blend_0 : f32,
};

fn hue_order_0( v_0 : vec3<f32>) -> HueOrder_0
{
    var _S264 : f32 = v_0.x;
    var _S265 : f32 = v_0.y;
    var order_0 : vec3<u32>;
    if((_S264 >= _S265))
    {
        var _S266 : f32 = v_0.z;
        if((_S265 > _S266))
        {
            order_0 = vec3<u32>(u32(2), u32(1), u32(0));
        }
        else
        {
            if((_S266 > _S264))
            {
                order_0 = vec3<u32>(u32(1), u32(0), u32(2));
            }
            else
            {
                if((_S266 > _S265))
                {
                    order_0 = vec3<u32>(u32(1), u32(2), u32(0));
                }
                else
                {
                    order_0 = vec3<u32>(u32(2), u32(1), u32(0));
                }
            }
        }
    }
    else
    {
        var _S267 : f32 = v_0.z;
        if((_S264 >= _S267))
        {
            order_0 = vec3<u32>(u32(2), u32(0), u32(1));
        }
        else
        {
            if((_S267 > _S265))
            {
                order_0 = vec3<u32>(u32(0), u32(1), u32(2));
            }
            else
            {
                order_0 = vec3<u32>(u32(0), u32(2), u32(1));
            }
        }
    }
    var o_0 : HueOrder_0;
    var _S268 : vec3<f32> = one_hot_0(order_0.x);
    o_0.min_0 = _S268;
    var _S269 : vec3<f32> = one_hot_0(order_0.y);
    o_0.mid_0 = _S269;
    var _S270 : vec3<f32> = one_hot_0(order_0.z);
    o_0.max_0 = _S270;
    var low_0 : f32 = dot(v_0, _S268);
    var middle_0 : f32 = dot(v_0, _S269);
    var chroma_0 : f32 = dot(v_0, _S270) - low_0;
    var _S271 : f32;
    if(chroma_0 != 0.0f)
    {
        _S271 = (middle_0 - low_0) / chroma_0;
    }
    else
    {
        _S271 = 0.0f;
    }
    o_0.midscale_0 = _S271;
    var low_plus_middle_0 : f32 = low_0 + middle_0;
    if(low_plus_middle_0 != 0.0f)
    {
        _S271 = 2.0f * low_0 / low_plus_middle_0;
    }
    else
    {
        _S271 = 0.0f;
    }
    o_0.blend_0 = _S271;
    return o_0;
}

fn preserve_hue_and_energy_0( per_channel_0 : vec3<f32>,  o_1 : HueOrder_0,  hue_preservation_2 : f32) -> vec3<f32>
{
    var low_1 : f32 = dot(per_channel_0, o_1.min_0);
    var middle_1 : f32 = dot(per_channel_0, o_1.mid_0);
    var high_0 : f32 = dot(per_channel_0, o_1.max_0);
    var _S272 : f32 = (1.0f - hue_preservation_2) * middle_1;
    var naive_hue_mid_0 : f32 = _S272 + hue_preservation_2 * (low_1 + (high_0 - low_1) * o_1.midscale_0);
    var energy_target_0 : f32 = o_1.blend_0 * (per_channel_0.x + per_channel_0.y + per_channel_0.z) + (1.0f - o_1.blend_0) * (low_1 + naive_hue_mid_0 + high_0);
    var new_low_0 : f32;
    var new_mid_0 : f32;
    var new_high_0 : f32;
    if((naive_hue_mid_0 <= middle_1))
    {
        var _S273 : f32 = 1.0f - o_1.midscale_0;
        var _S274 : f32 = energy_target_0 - high_0;
        var new_mid_1 : f32 = (_S272 + hue_preservation_2 * (o_1.midscale_0 * high_0 + _S273 * _S274)) / (1.0f + hue_preservation_2 * _S273);
        new_low_0 = _S274 - new_mid_1;
        new_mid_0 = new_mid_1;
        new_high_0 = high_0;
    }
    else
    {
        var _S275 : f32 = energy_target_0 - low_1;
        var new_mid_2 : f32 = (_S272 + hue_preservation_2 * (low_1 * (1.0f - o_1.midscale_0) + o_1.midscale_0 * _S275)) / (1.0f + hue_preservation_2 * o_1.midscale_0);
        var _S276 : f32 = _S275 - new_mid_2;
        new_low_0 = low_1;
        new_mid_0 = new_mid_2;
        new_high_0 = _S276;
    }
    return o_1.min_0 * vec3<f32>(new_low_0) + o_1.mid_0 * vec3<f32>(new_mid_0) + o_1.max_0 * vec3<f32>(new_high_0);
}

struct Tuple_8
{
     value0_12 : vec3<f32>,
};

fn s_apply_preserve_hue_and_energy_0( _S277 : vec3<f32>,  o_2 : HueOrder_0,  _S278 : f32) -> Tuple_8
{
    var _S279 : Tuple_0 = s_apply_dot_0(_S277, o_2.min_0);
    var _S280 : Tuple_0 = s_apply_dot_0(_S277, o_2.mid_0);
    var _S281 : Tuple_0 = s_apply_dot_0(_S277, o_2.max_0);
    var _S282 : f32 = (1.0f - _S278) * _S280.value0_0;
    var naive_hue_mid_1 : f32 = _S282 + _S278 * (_S279.value0_0 + (_S281.value0_0 - _S279.value0_0) * o_2.midscale_0);
    var energy_target_1 : f32 = o_2.blend_0 * (_S277.x + _S277.y + _S277.z) + (1.0f - o_2.blend_0) * (_S279.value0_0 + naive_hue_mid_1 + _S281.value0_0);
    var new_low_1 : f32;
    var new_mid_3 : f32;
    var new_high_1 : f32;
    if((naive_hue_mid_1 <= (_S280.value0_0)))
    {
        var _S283 : f32 = 1.0f - o_2.midscale_0;
        var _S284 : f32 = energy_target_1 - _S281.value0_0;
        var new_mid_4 : f32 = (_S282 + _S278 * (o_2.midscale_0 * _S281.value0_0 + _S283 * _S284)) / (1.0f + _S278 * _S283);
        new_low_1 = _S284 - new_mid_4;
        new_mid_3 = new_mid_4;
        new_high_1 = _S281.value0_0;
    }
    else
    {
        var _S285 : f32 = energy_target_1 - _S279.value0_0;
        var new_mid_5 : f32 = (_S282 + _S278 * (_S279.value0_0 * (1.0f - o_2.midscale_0) + o_2.midscale_0 * _S285)) / (1.0f + _S278 * o_2.midscale_0);
        var _S286 : f32 = _S285 - new_mid_5;
        new_low_1 = _S279.value0_0;
        new_mid_3 = new_mid_5;
        new_high_1 = _S286;
    }
    var _S287 : Tuple_8;
    _S287.value0_12 = o_2.min_0 * vec3<f32>(new_low_1) + o_2.mid_0 * vec3<f32>(new_mid_3) + o_2.max_0 * vec3<f32>(new_high_1);
    return _S287;
}

struct s_paramCtx_s_bwdCallableCtx_preserve_hue_and_energy_0
{
     value0_13 : vec3<f32>,
     value1_2 : HueOrder_0,
     value2_2 : f32,
};

struct s_bwdCallableCtx_preserve_hue_and_energy_0
{
     value0_14 : s_paramCtx_s_bwdCallableCtx_preserve_hue_and_energy_0,
};

fn s_bwdProp_preserve_hue_and_energy_0( _S288 : s_bwdCallableCtx_preserve_hue_and_energy_0,  _S289 : ptr<function, vec3<f32>>,  _S290 : ptr<function, f32>,  _S291 : vec3<f32>)
{
    var _S292 : Tuple_0 = s_apply_dot_0(_S288.value0_14.value0_13, _S288.value0_14.value1_2.min_0);
    var _S293 : s_bwdCallableCtx_dot_0;
    _S293._S2 = _S288.value0_14.value0_13;
    _S293._S3 = _S288.value0_14.value1_2.min_0;
    var _S294 : s_bwdCallableCtx_dot_0 = _S293;
    var _S295 : Tuple_0 = s_apply_dot_0(_S288.value0_14.value0_13, _S288.value0_14.value1_2.mid_0);
    var _S296 : s_bwdCallableCtx_dot_0;
    _S296._S2 = _S288.value0_14.value0_13;
    _S296._S3 = _S288.value0_14.value1_2.mid_0;
    var _S297 : s_bwdCallableCtx_dot_0 = _S296;
    var _S298 : Tuple_0 = s_apply_dot_0(_S288.value0_14.value0_13, _S288.value0_14.value1_2.max_0);
    var _S299 : s_bwdCallableCtx_dot_0;
    _S299._S2 = _S288.value0_14.value0_13;
    _S299._S3 = _S288.value0_14.value1_2.max_0;
    var _S300 : s_bwdCallableCtx_dot_0 = _S299;
    var full_hue_correction_0 : f32 = _S292.value0_0 + (_S298.value0_0 - _S292.value0_0) * _S288.value0_14.value1_2.midscale_0;
    var _S301 : f32 = 1.0f - _S288.value0_14.value2_2;
    var _S302 : f32 = _S301 * _S295.value0_0;
    var naive_hue_mid_2 : f32 = _S302 + _S288.value0_14.value2_2 * full_hue_correction_0;
    var _S303 : f32 = 1.0f - _S288.value0_14.value1_2.blend_0;
    var energy_target_2 : f32 = _S288.value0_14.value1_2.blend_0 * (_S288.value0_14.value0_13.x + _S288.value0_14.value0_13.y + _S288.value0_14.value0_13.z) + _S303 * (_S292.value0_0 + naive_hue_mid_2 + _S298.value0_0);
    var _S304 : bool = (naive_hue_mid_2 <= (_S295.value0_0));
    var _S305 : f32;
    var _S306 : f32;
    var _S307 : f32;
    var _S308 : f32;
    var _S309 : f32;
    var _S310 : f32;
    var _S311 : f32;
    var _S312 : f32;
    var _S313 : f32;
    var _S314 : f32;
    if(_S304)
    {
        var _S315 : f32 = 1.0f - _S288.value0_14.value1_2.midscale_0;
        var _S316 : f32 = _S288.value0_14.value1_2.midscale_0 * _S298.value0_0 + _S315 * (energy_target_2 - _S298.value0_0);
        var _S317 : f32 = _S302 + _S288.value0_14.value2_2 * _S316;
        var _S318 : f32 = 1.0f + _S288.value0_14.value2_2 * _S315;
        _S305 = _S318 * _S318;
        _S306 = _S317;
        _S307 = _S318;
        _S308 = _S315;
        _S309 = _S316;
        _S310 = 0.0f;
        _S311 = 0.0f;
        _S312 = 0.0f;
        _S313 = 0.0f;
        _S314 = 0.0f;
    }
    else
    {
        var _S319 : f32 = 1.0f - _S288.value0_14.value1_2.midscale_0;
        var _S320 : f32 = _S292.value0_0 * _S319 + _S288.value0_14.value1_2.midscale_0 * (energy_target_2 - _S292.value0_0);
        var _S321 : f32 = _S302 + _S288.value0_14.value2_2 * _S320;
        var _S322 : f32 = 1.0f + _S288.value0_14.value2_2 * _S288.value0_14.value1_2.midscale_0;
        var _S323 : f32 = _S322 * _S322;
        _S305 = 0.0f;
        _S306 = 0.0f;
        _S307 = 0.0f;
        _S308 = 0.0f;
        _S309 = 0.0f;
        _S310 = _S323;
        _S311 = _S321;
        _S312 = _S322;
        _S313 = _S320;
        _S314 = _S319;
    }
    var _S324 : vec3<f32> = _S288.value0_14.value1_2.max_0 * _S291;
    var _S325 : f32 = _S324[i32(0)] + _S324[i32(1)] + _S324[i32(2)];
    var _S326 : vec3<f32> = _S288.value0_14.value1_2.mid_0 * _S291;
    var _S327 : f32 = _S326[i32(0)] + _S326[i32(1)] + _S326[i32(2)];
    var _S328 : vec3<f32> = _S288.value0_14.value1_2.min_0 * _S291;
    var _S329 : f32 = _S328[i32(0)] + _S328[i32(1)] + _S328[i32(2)];
    if(_S304)
    {
        var _S330 : f32 = (_S327 + - _S329) / _S305;
        var _S331 : f32 = _S307 * _S330;
        var _S332 : f32 = _S288.value0_14.value2_2 * _S331;
        var _S333 : f32 = _S329 + _S308 * _S332;
        var _S334 : f32 = _S325 + - _S333 + _S288.value0_14.value1_2.midscale_0 * _S332;
        var _S335 : f32 = _S308 * (_S306 * - _S330) + _S309 * _S331;
        _S305 = _S333;
        _S306 = _S331;
        _S307 = _S334;
        _S308 = 0.0f;
        _S309 = _S335;
    }
    else
    {
        var _S336 : f32 = (_S327 + - _S325) / _S310;
        var _S337 : f32 = _S312 * _S336;
        var _S338 : f32 = _S288.value0_14.value2_2 * _S337;
        var _S339 : f32 = _S325 + _S288.value0_14.value1_2.midscale_0 * _S338;
        var _S340 : f32 = _S329 + - _S339 + _S314 * _S338;
        var _S341 : f32 = _S288.value0_14.value1_2.midscale_0 * (_S311 * - _S336) + _S313 * _S337;
        _S305 = _S339;
        _S306 = _S337;
        _S307 = 0.0f;
        _S308 = _S340;
        _S309 = _S341;
    }
    var s_diff_naive_hue_mid_T_0 : f32 = _S303 * _S305;
    var s_diff_per_channel_energy_T_0 : f32 = _S288.value0_14.value1_2.blend_0 * _S305;
    var s_diff_full_hue_correction_T_0 : f32 = _S288.value0_14.value2_2 * s_diff_naive_hue_mid_T_0;
    var _S342 : f32 = full_hue_correction_0 * s_diff_naive_hue_mid_T_0;
    var _S343 : f32 = s_diff_naive_hue_mid_T_0 + _S306;
    var _S344 : f32 = _S301 * _S343;
    var _S345 : f32 = - (_S295.value0_0 * _S343);
    var _S346 : f32 = _S288.value0_14.value1_2.midscale_0 * s_diff_full_hue_correction_T_0;
    var _S347 : f32 = - _S346;
    var _S348 : f32 = s_diff_naive_hue_mid_T_0 + _S346 + _S307;
    var _S349 : vec3<f32> = vec3<f32>(0.0f);
    var _S350 : vec3<f32> = _S349;
    var _S351 : vec3<f32> = _S349;
    s_bwdProp_dot_0(_S300, &(_S350), &(_S351), _S348);
    var _S352 : vec3<f32> = _S349;
    var _S353 : vec3<f32> = _S349;
    s_bwdProp_dot_0(_S297, &(_S352), &(_S353), _S344);
    var _S354 : f32 = s_diff_naive_hue_mid_T_0 + s_diff_full_hue_correction_T_0 + _S347 + _S308;
    var _S355 : vec3<f32> = _S349;
    var _S356 : vec3<f32> = _S349;
    s_bwdProp_dot_0(_S294, &(_S355), &(_S356), _S354);
    var _S357 : f32 = _S342 + _S345 + _S309;
    (*_S289) = _S350 + _S352 + _S355 + vec3<f32>(s_diff_per_channel_energy_T_0, s_diff_per_channel_energy_T_0, s_diff_per_channel_energy_T_0);
    (*_S290) = _S357;
    return;
}

fn s_fwd_preserve_hue_and_energy_0( dpper_channel_0 : DiffPair_vectorx3Cfloatx2C3x3E_0,  o_3 : HueOrder_0,  dphue_preservation_0 : DiffPair_float_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S358 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( dpper_channel_0.primal_0, dpper_channel_0.differential_0 );
    var _S359 : vec3<f32> = vec3<f32>(0.0f);
    var _S360 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( o_3.min_0, _S359 );
    var _S361 : DiffPair_float_0 = _d_dot_1(_S358, _S360);
    var _S362 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( o_3.mid_0, _S359 );
    var _S363 : DiffPair_float_0 = _d_dot_1(_S358, _S362);
    var _S364 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( o_3.max_0, _S359 );
    var _S365 : DiffPair_float_0 = _d_dot_1(_S358, _S364);
    var full_hue_correction_1 : f32 = _S361.primal_0 + (_S365.primal_0 - _S361.primal_0) * o_3.midscale_0;
    var _S366 : f32 = 1.0f - dphue_preservation_0.primal_0;
    var _S367 : f32 = _S366 * _S363.primal_0;
    var _S368 : f32 = (0.0f - dphue_preservation_0.differential_0) * _S363.primal_0 + _S363.differential_0 * _S366;
    var naive_hue_mid_3 : f32 = _S367 + dphue_preservation_0.primal_0 * full_hue_correction_1;
    var _S369 : f32 = 1.0f - o_3.blend_0;
    var energy_target_3 : f32 = o_3.blend_0 * (dpper_channel_0.primal_0.x + dpper_channel_0.primal_0.y + dpper_channel_0.primal_0.z) + _S369 * (_S361.primal_0 + naive_hue_mid_3 + _S365.primal_0);
    var s_diff_energy_target_0 : f32 = (dpper_channel_0.differential_0.x + dpper_channel_0.differential_0.y + dpper_channel_0.differential_0.z) * o_3.blend_0 + (_S361.differential_0 + (_S368 + (dphue_preservation_0.differential_0 * full_hue_correction_1 + (_S361.differential_0 + (_S365.differential_0 - _S361.differential_0) * o_3.midscale_0) * dphue_preservation_0.primal_0)) + _S365.differential_0) * _S369;
    var new_low_2 : f32;
    var s_diff_new_low_0 : f32;
    var new_mid_6 : f32;
    var s_diff_new_mid_0 : f32;
    var new_high_2 : f32;
    var s_diff_new_high_0 : f32;
    if((naive_hue_mid_3 <= (_S363.primal_0)))
    {
        var _S370 : f32 = 1.0f - o_3.midscale_0;
        var _S371 : f32 = energy_target_3 - _S365.primal_0;
        var _S372 : f32 = s_diff_energy_target_0 - _S365.differential_0;
        var _S373 : f32 = o_3.midscale_0 * _S365.primal_0 + _S370 * _S371;
        var _S374 : f32 = _S367 + dphue_preservation_0.primal_0 * _S373;
        var _S375 : f32 = 1.0f + dphue_preservation_0.primal_0 * _S370;
        var new_mid_7 : f32 = _S374 / _S375;
        var s_diff_new_mid_1 : f32 = ((_S368 + (dphue_preservation_0.differential_0 * _S373 + (_S365.differential_0 * o_3.midscale_0 + _S372 * _S370) * dphue_preservation_0.primal_0)) * _S375 - _S374 * (dphue_preservation_0.differential_0 * _S370)) / (_S375 * _S375);
        var _S376 : f32 = _S372 - s_diff_new_mid_1;
        new_low_2 = _S371 - new_mid_7;
        s_diff_new_low_0 = _S376;
        new_mid_6 = new_mid_7;
        s_diff_new_mid_0 = s_diff_new_mid_1;
        new_high_2 = _S365.primal_0;
        s_diff_new_high_0 = _S365.differential_0;
    }
    else
    {
        var _S377 : f32 = 1.0f - o_3.midscale_0;
        var _S378 : f32 = energy_target_3 - _S361.primal_0;
        var _S379 : f32 = s_diff_energy_target_0 - _S361.differential_0;
        var _S380 : f32 = _S361.primal_0 * _S377 + o_3.midscale_0 * _S378;
        var _S381 : f32 = _S367 + dphue_preservation_0.primal_0 * _S380;
        var _S382 : f32 = 1.0f + dphue_preservation_0.primal_0 * o_3.midscale_0;
        var new_mid_8 : f32 = _S381 / _S382;
        var s_diff_new_mid_2 : f32 = ((_S368 + (dphue_preservation_0.differential_0 * _S380 + (_S361.differential_0 * _S377 + _S379 * o_3.midscale_0) * dphue_preservation_0.primal_0)) * _S382 - _S381 * (dphue_preservation_0.differential_0 * o_3.midscale_0)) / (_S382 * _S382);
        var _S383 : f32 = _S378 - new_mid_8;
        var _S384 : f32 = _S379 - s_diff_new_mid_2;
        new_low_2 = _S361.primal_0;
        s_diff_new_low_0 = _S361.differential_0;
        new_mid_6 = new_mid_8;
        s_diff_new_mid_0 = s_diff_new_mid_2;
        new_high_2 = _S383;
        s_diff_new_high_0 = _S384;
    }
    var _S385 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( o_3.min_0 * vec3<f32>(new_low_2) + o_3.mid_0 * vec3<f32>(new_mid_6) + o_3.max_0 * vec3<f32>(new_high_2), vec3<f32>(s_diff_new_low_0) * o_3.min_0 + vec3<f32>(s_diff_new_mid_0) * o_3.mid_0 + vec3<f32>(s_diff_new_high_0) * o_3.max_0 );
    return _S385;
}

struct s_paramCtx_s_bwdCallableCtx_per_channel_0
{
     value0_15 : vec3<f32>,
     value1_3 : SigmoidParams_0,
     value2_3 : SigmoidCurve_0,
};

struct s_bwdCallableCtx_per_channel_0
{
     value0_16 : s_paramCtx_s_bwdCallableCtx_per_channel_0,
};

fn s_bwdProp_per_channel_0( _S386 : s_bwdCallableCtx_per_channel_0,  _S387 : ptr<function, SigmoidCurve_0>,  _S388 : vec3<f32>)
{
    var rendering_0 : vec3<f32> = to_rendering_1(_S386.value0_16.value0_15, _S386.value0_16.value1_3);
    var order_1 : HueOrder_0 = hue_order_0(rendering_0);
    var _S389 : f32 = rendering_0.x;
    var _S390 : Tuple_7 = s_apply_loglogistic_0(_S389, _S386.value0_16.value1_3, _S386.value0_16.value2_3);
    var _S391 : s_paramCtx_s_bwdCallableCtx_loglogistic_0;
    _S391.value0_8 = _S389;
    _S391.value1_0 = _S386.value0_16.value1_3;
    _S391.value2_0 = _S386.value0_16.value2_3;
    var _S392 : s_bwdCallableCtx_loglogistic_0 = s_bwdCallableCtx_loglogistic_0( _S391 );
    var _S393 : f32 = rendering_0.y;
    var _S394 : Tuple_7 = s_apply_loglogistic_0(_S393, _S386.value0_16.value1_3, _S386.value0_16.value2_3);
    var _S395 : s_paramCtx_s_bwdCallableCtx_loglogistic_0;
    _S395.value0_8 = _S393;
    _S395.value1_0 = _S386.value0_16.value1_3;
    _S395.value2_0 = _S386.value0_16.value2_3;
    var _S396 : s_bwdCallableCtx_loglogistic_0 = s_bwdCallableCtx_loglogistic_0( _S395 );
    var _S397 : f32 = rendering_0.z;
    var _S398 : Tuple_7 = s_apply_loglogistic_0(_S397, _S386.value0_16.value1_3, _S386.value0_16.value2_3);
    var _S399 : s_paramCtx_s_bwdCallableCtx_loglogistic_0;
    _S399.value0_8 = _S397;
    _S399.value1_0 = _S386.value0_16.value1_3;
    _S399.value2_0 = _S386.value0_16.value2_3;
    var _S400 : s_bwdCallableCtx_loglogistic_0 = s_bwdCallableCtx_loglogistic_0( _S399 );
    var curve_0 : vec3<f32> = vec3<f32>(_S390.value0_7, _S394.value0_7, _S398.value0_7);
    var _S401 : Tuple_8 = s_apply_preserve_hue_and_energy_0(curve_0, order_1, _S386.value0_16.value2_3.hue_preservation_1);
    var _S402 : s_paramCtx_s_bwdCallableCtx_preserve_hue_and_energy_0;
    _S402.value0_13 = curve_0;
    _S402.value1_2 = order_1;
    _S402.value2_2 = _S386.value0_16.value2_3.hue_preservation_1;
    var _S403 : s_bwdCallableCtx_preserve_hue_and_energy_0 = s_bwdCallableCtx_preserve_hue_and_energy_0( _S402 );
    var _S404 : s_bwdCallableCtx_mul_0;
    _S404._S14 = mat3x3<f32>(_S386.value0_16.value1_3.rendering_to_pipe_r0_0.xyz, _S386.value0_16.value1_3.rendering_to_pipe_r1_0.xyz, _S386.value0_16.value1_3.rendering_to_pipe_r2_0.xyz);
    _S404._S15 = _S401.value0_12;
    var _S405 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dzero_0();
    var _S406 : mat3x3<f32> = mat3x3<f32>(0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f);
    var _S407 : vec3<f32> = vec3<f32>(0.0f);
    var _S408 : vec3<f32> = _S407;
    s_bwdProp_mul_0(_S404, &(_S406), &(_S408), _S388);
    var _S409 : vec3<f32> = _S407;
    var _S410 : f32 = 0.0f;
    s_bwdProp_preserve_hue_and_energy_0(_S403, &(_S409), &(_S410), _S408);
    var _S411 : SigmoidCurve_0;
    _S411.white_target_1 = 0.0f;
    _S411.black_target_1 = 0.0f;
    _S411.log2_paper_exposure_1 = 0.0f;
    _S411.film_fog_1 = 0.0f;
    _S411.film_power_1 = 0.0f;
    _S411.paper_power_1 = 0.0f;
    _S411.hue_preservation_1 = 0.0f;
    s_bwdProp_loglogistic_0(_S400, &(_S411), _S409[i32(2)]);
    var _S412 : SigmoidCurve_0;
    _S412.white_target_1 = 0.0f;
    _S412.black_target_1 = 0.0f;
    _S412.log2_paper_exposure_1 = 0.0f;
    _S412.film_fog_1 = 0.0f;
    _S412.film_power_1 = 0.0f;
    _S412.paper_power_1 = 0.0f;
    _S412.hue_preservation_1 = 0.0f;
    s_bwdProp_loglogistic_0(_S396, &(_S412), _S409[i32(1)]);
    var _S413 : SigmoidCurve_0;
    _S413.white_target_1 = 0.0f;
    _S413.black_target_1 = 0.0f;
    _S413.log2_paper_exposure_1 = 0.0f;
    _S413.film_fog_1 = 0.0f;
    _S413.film_power_1 = 0.0f;
    _S413.paper_power_1 = 0.0f;
    _S413.hue_preservation_1 = 0.0f;
    s_bwdProp_loglogistic_0(_S392, &(_S413), _S409[i32(0)]);
    var _S414 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dadd_0(SigmoidCurve_x24_syn_dadd_0(SigmoidCurve_x24_syn_dadd_0(_S411, _S412), _S413), _S405);
    var _S415 : SigmoidCurve_0 = _S405;
    _S415.hue_preservation_1 = _S410;
    (*_S387) = SigmoidCurve_x24_syn_dadd_0(_S414, _S415);
    return;
}

struct s_paramCtx_s_bwdCallableCtx_sigmoid_0
{
     value0_17 : vec3<f32>,
     value1_4 : SigmoidParams_0,
     value2_4 : SigmoidCurve_0,
};

struct s_bwdCallableCtx_sigmoid_0
{
     value0_18 : s_paramCtx_s_bwdCallableCtx_sigmoid_0,
};

fn s_bwdProp_sigmoid_0( _S416 : s_bwdCallableCtx_sigmoid_0,  _S417 : ptr<function, SigmoidCurve_0>,  _S418 : vec3<f32>)
{
    var _S419 : vec3<f32> = vec3<f32>(0.0f);
    var _S420 : vec4<f32> = vec4<f32>(0.0f);
    var _S421 : SigmoidParams_0 = SigmoidParams_0( _S420, _S420, _S420, _S420, _S420, _S420, _S420, _S420, _S420, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, u32(0), 0.0f, 0.0f, u32(0), u32(0), u32(0), 0.0f, 0.0f, 0.0f );
    var _S422 : SigmoidCurve_0 = SigmoidCurve_0( 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f );
    var _S423 : s_paramCtx_s_bwdCallableCtx_rgb_ratio_0 = s_paramCtx_s_bwdCallableCtx_rgb_ratio_0( _S419, _S421, _S422 );
    var _S424 : s_paramCtx_s_bwdCallableCtx_per_channel_0 = s_paramCtx_s_bwdCallableCtx_per_channel_0( _S419, _S421, _S422 );
    var _S425 : Tuple_6 = s_apply_clamp_0(_S416.value0_18.value0_17, vec3<f32>(-1.00000001504746622e+30f), vec3<f32>(1.00000001504746622e+30f));
    var _S426 : bool = (_S416.value0_18.value1_4.color_processing_0) == u32(1);
    var _S427 : s_bwdCallableCtx_rgb_ratio_0;
    if(_S426)
    {
        var _S428 : s_paramCtx_s_bwdCallableCtx_rgb_ratio_0;
        _S428.value0_10 = _S425.value0_6;
        _S428.value1_1 = _S416.value0_18.value1_4;
        _S428.value2_1 = _S416.value0_18.value2_4;
        _S427.value0_11 = _S428;
    }
    else
    {
        _S427.value0_11 = _S423;
    }
    var _S429 : bool = !_S426;
    var _S430 : s_bwdCallableCtx_per_channel_0;
    if(_S429)
    {
        var _S431 : s_paramCtx_s_bwdCallableCtx_per_channel_0;
        _S431.value0_15 = _S425.value0_6;
        _S431.value1_3 = _S416.value0_18.value1_4;
        _S431.value2_3 = _S416.value0_18.value2_4;
        _S430.value0_16 = _S431;
    }
    else
    {
        _S430.value0_16 = _S424;
    }
    var _S432 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dzero_0();
    var _S433 : vec3<f32>;
    var _S434 : SigmoidCurve_0;
    if(_S429)
    {
        var _S435 : SigmoidCurve_0;
        _S435.white_target_1 = 0.0f;
        _S435.black_target_1 = 0.0f;
        _S435.log2_paper_exposure_1 = 0.0f;
        _S435.film_fog_1 = 0.0f;
        _S435.film_power_1 = 0.0f;
        _S435.paper_power_1 = 0.0f;
        _S435.hue_preservation_1 = 0.0f;
        s_bwdProp_per_channel_0(_S430, &(_S435), _S418);
        var _S436 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dadd_0(_S435, _S432);
        _S433 = _S419;
        _S434 = _S436;
    }
    else
    {
        _S433 = _S418;
        _S434 = _S432;
    }
    if(_S426)
    {
        var _S437 : SigmoidCurve_0;
        _S437.white_target_1 = 0.0f;
        _S437.black_target_1 = 0.0f;
        _S437.log2_paper_exposure_1 = 0.0f;
        _S437.film_fog_1 = 0.0f;
        _S437.film_power_1 = 0.0f;
        _S437.paper_power_1 = 0.0f;
        _S437.hue_preservation_1 = 0.0f;
        s_bwdProp_rgb_ratio_0(_S427, &(_S437), _S433);
        _S434 = SigmoidCurve_x24_syn_dadd_0(_S437, _S434);
    }
    (*_S417) = _S434;
    return;
}

fn sigmoid_curve_0() -> SigmoidCurve_0
{
    var c_0 : SigmoidCurve_0;
    c_0.white_target_1 = params_0.sigmoid_0.white_target_0;
    c_0.black_target_1 = params_0.sigmoid_0.black_target_0;
    c_0.log2_paper_exposure_1 = params_0.sigmoid_0.log2_paper_exposure_0;
    c_0.film_fog_1 = params_0.sigmoid_0.film_fog_0;
    c_0.film_power_1 = params_0.sigmoid_0.film_power_0;
    c_0.paper_power_1 = params_0.sigmoid_0.paper_power_0;
    c_0.hue_preservation_1 = params_0.sigmoid_0.hue_preservation_0;
    return c_0;
}

fn loglogistic_0( _S438 : f32,  _S439 : SigmoidCurve_0) -> f32
{
    var film_2 : f32 = _S439.film_fog_1 + max(_S438, 0.0f);
    var _S440 : bool;
    if((film_2 >= (params_0.sigmoid_0.film_overflow_0)))
    {
        _S440 = true;
    }
    else
    {
        _S440 = (params_0.sigmoid_0.paper_exposure_0) == u32(2);
    }
    if(_S440)
    {
        return _S439.white_target_1;
    }
    if((film_2 <= (params_0.sigmoid_0.film_underflow_0)))
    {
        _S440 = true;
    }
    else
    {
        _S440 = (params_0.sigmoid_0.paper_exposure_0) == u32(1);
    }
    if(_S440)
    {
        return 0.0f;
    }
    var u_2 : f32 = _S439.log2_paper_exposure_1 - _S439.film_power_1 * log2(film_2);
    var softplus_2 : f32;
    if((u_2 > 0.0f))
    {
        softplus_2 = u_2 + log2(1.0f + exp2(- u_2));
    }
    else
    {
        softplus_2 = log2(1.0f + exp2(u_2));
    }
    return _S439.white_target_1 * exp2(- _S439.paper_power_1 * softplus_2);
}

fn rgb_ratio_0( _S441 : vec3<f32>,  _S442 : SigmoidCurve_0) -> vec3<f32>
{
    var positive_2 : vec3<f32> = desaturate_negative_values_0(_S441);
    var luma_1 : f32 = (positive_2.x + positive_2.y + positive_2.z) / 3.0f;
    var _S443 : f32 = loglogistic_0(luma_1, _S442);
    var scaled_1 : vec3<f32>;
    if((luma_1 > 9.99999971718068537e-10f))
    {
        scaled_1 = vec3<f32>((_S443 / luma_1)) * positive_2;
    }
    else
    {
        scaled_1 = vec3<f32>(_S443);
    }
    var _S444 : f32 = scaled_1.x;
    var _S445 : f32 = scaled_1.y;
    var _S446 : f32 = scaled_1.z;
    var _S447 : f32 = min(_S444, min(_S445, _S446));
    var _S448 : f32 = min((_S442.white_target_1 - _S443) / (max(max(_S444, max(_S445, _S446)) - _S443, 0.0f) + 9.99999997475242708e-07f), (_S442.black_target_1 - _S443) / (min(_S447 - _S443, 0.0f) - 9.99999997475242708e-07f));
    var chroma_vs_mapping_border_1 : f32 = (_S443 - _S447) / (_S443 + 9.99999997475242708e-07f);
    var hyperbolic_chroma_1 : f32 = 2.0f * chroma_vs_mapping_border_1 / (1.0f - chroma_vs_mapping_border_1 * chroma_vs_mapping_border_1 + 9.99999997475242708e-07f) * (1.0f / (chroma_vs_mapping_border_1 * _S448 + 9.99999997475242708e-07f));
    var _S449 : vec3<f32> = vec3<f32>(_S443);
    return _S449 + vec3<f32>((hyperbolic_chroma_1 / (1.0f + sqrt(hyperbolic_chroma_1 * hyperbolic_chroma_1 + 1.0f)) * _S448)) * (scaled_1 - _S449);
}

fn per_channel_1( _S450 : vec3<f32>,  _S451 : SigmoidCurve_0) -> vec3<f32>
{
    var _S452 : vec3<f32> = to_rendering_0(_S450);
    return (((preserve_hue_and_energy_0(vec3<f32>(loglogistic_0(_S452.x, _S451), loglogistic_0(_S452.y, _S451), loglogistic_0(_S452.z, _S451)), hue_order_0(_S452), _S451.hue_preservation_1)) * (mat3x3<f32>(params_0.sigmoid_0.rendering_to_pipe_r0_0.xyz, params_0.sigmoid_0.rendering_to_pipe_r1_0.xyz, params_0.sigmoid_0.rendering_to_pipe_r2_0.xyz))));
}

fn sigmoid_1( _S453 : vec3<f32>,  _S454 : SigmoidCurve_0) -> vec3<f32>
{
    var rgb_3 : vec3<f32> = clamp(_S453, vec3<f32>(-1.00000001504746622e+30f), vec3<f32>(1.00000001504746622e+30f));
    if((params_0.sigmoid_0.color_processing_0) == u32(1))
    {
        return rgb_ratio_0(rgb_3, _S454);
    }
    return per_channel_1(rgb_3, _S454);
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S455 : u32 = id_0.x;
    var _S456 : bool;
    if((_S455 >= (params_0.pass_0.width_0)))
    {
        _S456 = true;
    }
    else
    {
        _S456 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S456)
    {
        return;
    }
    var i_2 : u32 = id_0.y * params_0.pass_0.width_0 + _S455;
    var pixel_0 : vec4<f32> = input_0[i_2];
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
        var _S457 : vec3<f32> = sigmoid_1(rgb_4, sigmoid_curve_0());
        var _S458 : u32 = k_0 + u32(1);
        rgb_4 = _S457;
        k_0 = _S458;
    }
    output_0[i_2] = vec4<f32>(rgb_4, pixel_0.w);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn sigmoid_input_histogram(@builtin(workgroup_id) group_1 : vec3<u32>, @builtin(local_invocation_id) local_1 : vec3<u32>, @builtin(local_invocation_index) index_1 : u32)
{
    count_input_histogram_0(vec2<u32>(params_0.sigmoid_0.input_width_0, params_0.sigmoid_0.input_height_0), group_1, local_1, index_1);
    return;
}

struct DiffPair_SigmoidCurve_0
{
     primal_0 : SigmoidCurve_0,
     differential_0 : SigmoidCurve_0,
};

fn _S459( _S460 : vec3<f32>,  _S461 : ptr<function, DiffPair_SigmoidCurve_0>,  _S462 : vec3<f32>)
{
    var _S463 : s_paramCtx_s_bwdCallableCtx_sigmoid_0;
    _S463.value0_17 = _S460;
    _S463.value1_4.pipe_to_base_r0_0 = params_0.sigmoid_0.pipe_to_base_r0_0;
    _S463.value1_4.pipe_to_base_r1_0 = params_0.sigmoid_0.pipe_to_base_r1_0;
    _S463.value1_4.pipe_to_base_r2_0 = params_0.sigmoid_0.pipe_to_base_r2_0;
    _S463.value1_4.base_to_rendering_r0_0 = params_0.sigmoid_0.base_to_rendering_r0_0;
    _S463.value1_4.base_to_rendering_r1_0 = params_0.sigmoid_0.base_to_rendering_r1_0;
    _S463.value1_4.base_to_rendering_r2_0 = params_0.sigmoid_0.base_to_rendering_r2_0;
    _S463.value1_4.rendering_to_pipe_r0_0 = params_0.sigmoid_0.rendering_to_pipe_r0_0;
    _S463.value1_4.rendering_to_pipe_r1_0 = params_0.sigmoid_0.rendering_to_pipe_r1_0;
    _S463.value1_4.rendering_to_pipe_r2_0 = params_0.sigmoid_0.rendering_to_pipe_r2_0;
    _S463.value1_4.white_target_0 = params_0.sigmoid_0.white_target_0;
    _S463.value1_4.black_target_0 = params_0.sigmoid_0.black_target_0;
    _S463.value1_4.log2_paper_exposure_0 = params_0.sigmoid_0.log2_paper_exposure_0;
    _S463.value1_4.film_fog_0 = params_0.sigmoid_0.film_fog_0;
    _S463.value1_4.film_power_0 = params_0.sigmoid_0.film_power_0;
    _S463.value1_4.paper_power_0 = params_0.sigmoid_0.paper_power_0;
    _S463.value1_4.hue_preservation_0 = params_0.sigmoid_0.hue_preservation_0;
    _S463.value1_4.color_processing_0 = params_0.sigmoid_0.color_processing_0;
    _S463.value1_4.film_overflow_0 = params_0.sigmoid_0.film_overflow_0;
    _S463.value1_4.film_underflow_0 = params_0.sigmoid_0.film_underflow_0;
    _S463.value1_4.paper_exposure_0 = params_0.sigmoid_0.paper_exposure_0;
    _S463.value1_4.input_width_0 = params_0.sigmoid_0.input_width_0;
    _S463.value1_4.input_height_0 = params_0.sigmoid_0.input_height_0;
    _S463.value1_4.strip_left_log2_0 = params_0.sigmoid_0.strip_left_log2_0;
    _S463.value1_4.strip_span_ev_0 = params_0.sigmoid_0.strip_span_ev_0;
    _S463.value1_4._pad0_0 = params_0.sigmoid_0._pad0_0;
    _S463.value2_4 = (*_S461).primal_0;
    var _S464 : s_bwdCallableCtx_sigmoid_0 = s_bwdCallableCtx_sigmoid_0( _S463 );
    var _S465 : SigmoidCurve_0 = (*_S461).differential_0;
    s_bwdProp_sigmoid_0(_S464, &(_S465), _S462);
    (*_S461).differential_0 = _S465;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn sigmoid_backward(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S466 : u32 = id_1.x;
    var _S467 : bool;
    if((_S466 >= (params_0.pass_0.width_0)))
    {
        _S467 = true;
    }
    else
    {
        _S467 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S467)
    {
        return;
    }
    var i_3 : u32 = id_1.y * params_0.pass_0.width_0 + _S466;
    var _S468 : SigmoidCurve_0 = SigmoidCurve_x24_syn_dzero_0();
    var curve_1 : DiffPair_SigmoidCurve_0;
    curve_1.primal_0 = sigmoid_curve_0();
    curve_1.differential_0 = _S468;
    _S459(input_0[i_3].xyz, &(curve_1), derivative_in_0[i_3].xyz);
    var last_0 : f32;
    if((params_0.sigmoid_0.color_processing_0) == u32(1))
    {
        last_0 = curve_1.differential_0.black_target_1;
    }
    else
    {
        last_0 = curve_1.differential_0.hue_preservation_1;
    }
    derivative_out_0[i_3] = vec4<f32>(curve_1.differential_0.film_power_1, curve_1.differential_0.paper_power_1, curve_1.differential_0.white_target_1, last_0);
    return;
}

fn s_fwd_loglogistic_0( _S469 : f32,  _S470 : DiffPair_SigmoidCurve_0) -> DiffPair_float_0
{
    var _S471 : DiffPair_float_0 = DiffPair_float_0( _S469, 0.0f );
    var _S472 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S473 : DiffPair_float_0 = _d_max_1(_S471, _S472);
    var film_3 : f32 = _S470.primal_0.film_fog_1 + _S473.primal_0;
    var s_diff_film_0 : f32 = _S470.differential_0.film_fog_1 + _S473.differential_0;
    var _S474 : bool;
    if((film_3 >= (params_0.sigmoid_0.film_overflow_0)))
    {
        _S474 = true;
    }
    else
    {
        _S474 = (params_0.sigmoid_0.paper_exposure_0) == u32(2);
    }
    if(_S474)
    {
        var _S475 : DiffPair_float_0 = DiffPair_float_0( _S470.primal_0.white_target_1, _S470.differential_0.white_target_1 );
        return _S475;
    }
    if((film_3 <= (params_0.sigmoid_0.film_underflow_0)))
    {
        _S474 = true;
    }
    else
    {
        _S474 = (params_0.sigmoid_0.paper_exposure_0) == u32(1);
    }
    if(_S474)
    {
        return _S472;
    }
    var _S476 : DiffPair_float_0 = DiffPair_float_0( film_3, s_diff_film_0 );
    var _S477 : DiffPair_float_0 = _d_log2_1(_S476);
    var u_3 : f32 = _S470.primal_0.log2_paper_exposure_1 - _S470.primal_0.film_power_1 * _S477.primal_0;
    var s_diff_u_0 : f32 = _S470.differential_0.log2_paper_exposure_1 - (_S470.differential_0.film_power_1 * _S477.primal_0 + _S477.differential_0 * _S470.primal_0.film_power_1);
    var softplus_3 : f32;
    var s_diff_softplus_0 : f32;
    if((u_3 > 0.0f))
    {
        var _S478 : DiffPair_float_0 = DiffPair_float_0( - u_3, - s_diff_u_0 );
        var _S479 : DiffPair_float_0 = _d_exp2_1(_S478);
        var _S480 : DiffPair_float_0 = DiffPair_float_0( 1.0f + _S479.primal_0, _S479.differential_0 );
        var _S481 : DiffPair_float_0 = _d_log2_1(_S480);
        var _S482 : f32 = s_diff_u_0 + _S481.differential_0;
        softplus_3 = u_3 + _S481.primal_0;
        s_diff_softplus_0 = _S482;
    }
    else
    {
        var _S483 : DiffPair_float_0 = DiffPair_float_0( u_3, s_diff_u_0 );
        var _S484 : DiffPair_float_0 = _d_exp2_1(_S483);
        var _S485 : DiffPair_float_0 = DiffPair_float_0( 1.0f + _S484.primal_0, _S484.differential_0 );
        var _S486 : DiffPair_float_0 = _d_log2_1(_S485);
        softplus_3 = _S486.primal_0;
        s_diff_softplus_0 = _S486.differential_0;
    }
    var _S487 : f32 = - _S470.primal_0.paper_power_1;
    var _S488 : DiffPair_float_0 = DiffPair_float_0( _S487 * softplus_3, - _S470.differential_0.paper_power_1 * softplus_3 + s_diff_softplus_0 * _S487 );
    var _S489 : DiffPair_float_0 = _d_exp2_1(_S488);
    var _S490 : DiffPair_float_0 = DiffPair_float_0( _S470.primal_0.white_target_1 * _S489.primal_0, _S470.differential_0.white_target_1 * _S489.primal_0 + _S489.differential_0 * _S470.primal_0.white_target_1 );
    return _S490;
}

fn s_fwd_rgb_ratio_0( _S491 : vec3<f32>,  _S492 : DiffPair_SigmoidCurve_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var positive_3 : vec3<f32> = desaturate_negative_values_0(_S491);
    var luma_2 : f32 = (positive_3.x + positive_3.y + positive_3.z) / 3.0f;
    var _S493 : DiffPair_SigmoidCurve_0 = DiffPair_SigmoidCurve_0( _S492.primal_0, _S492.differential_0 );
    var _S494 : DiffPair_float_0 = s_fwd_loglogistic_0(luma_2, _S493);
    var scaled_2 : vec3<f32>;
    var s_diff_scaled_0 : vec3<f32>;
    if((luma_2 > 9.99999971718068537e-10f))
    {
        var _S495 : vec3<f32> = vec3<f32>((_S494.differential_0 / luma_2)) * positive_3;
        scaled_2 = vec3<f32>((_S494.primal_0 / luma_2)) * positive_3;
        s_diff_scaled_0 = _S495;
    }
    else
    {
        var _S496 : vec3<f32> = vec3<f32>(_S494.differential_0);
        scaled_2 = vec3<f32>(_S494.primal_0);
        s_diff_scaled_0 = _S496;
    }
    var _S497 : DiffPair_float_0 = DiffPair_float_0( scaled_2.y, s_diff_scaled_0.y );
    var _S498 : DiffPair_float_0 = DiffPair_float_0( scaled_2.z, s_diff_scaled_0.z );
    var _S499 : DiffPair_float_0 = _d_min_1(_S497, _S498);
    var _S500 : DiffPair_float_0 = DiffPair_float_0( scaled_2.x, s_diff_scaled_0.x );
    var _S501 : DiffPair_float_0 = DiffPair_float_0( _S499.primal_0, _S499.differential_0 );
    var _S502 : DiffPair_float_0 = _d_min_1(_S500, _S501);
    var _S503 : DiffPair_float_0 = _d_max_1(_S497, _S498);
    var _S504 : DiffPair_float_0 = DiffPair_float_0( _S503.primal_0, _S503.differential_0 );
    var _S505 : DiffPair_float_0 = _d_max_1(_S500, _S504);
    var _S506 : f32 = _S492.primal_0.white_target_1 - _S494.primal_0;
    var _S507 : DiffPair_float_0 = DiffPair_float_0( _S505.primal_0 - _S494.primal_0, _S505.differential_0 - _S494.differential_0 );
    var _S508 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
    var _S509 : DiffPair_float_0 = _d_max_1(_S507, _S508);
    var _S510 : f32 = _S509.primal_0 + 9.99999997475242708e-07f;
    var _S511 : f32 = _S492.primal_0.black_target_1 - _S494.primal_0;
    var _S512 : DiffPair_float_0 = DiffPair_float_0( _S502.primal_0 - _S494.primal_0, _S502.differential_0 - _S494.differential_0 );
    var _S513 : DiffPair_float_0 = _d_min_1(_S512, _S508);
    var _S514 : f32 = _S513.primal_0 - 9.99999997475242708e-07f;
    var _S515 : DiffPair_float_0 = DiffPair_float_0( _S506 / _S510, ((_S492.differential_0.white_target_1 - _S494.differential_0) * _S510 - _S506 * _S509.differential_0) / (_S510 * _S510) );
    var _S516 : DiffPair_float_0 = DiffPair_float_0( _S511 / _S514, ((_S492.differential_0.black_target_1 - _S494.differential_0) * _S514 - _S511 * _S513.differential_0) / (_S514 * _S514) );
    var _S517 : DiffPair_float_0 = _d_min_1(_S515, _S516);
    var _S518 : f32 = _S494.primal_0 - _S502.primal_0;
    var _S519 : f32 = _S494.primal_0 + 9.99999997475242708e-07f;
    var chroma_vs_mapping_border_2 : f32 = _S518 / _S519;
    var s_diff_chroma_vs_mapping_border_0 : f32 = ((_S494.differential_0 - _S502.differential_0) * _S519 - _S518 * _S494.differential_0) / (_S519 * _S519);
    var _S520 : f32 = chroma_vs_mapping_border_2 * _S517.primal_0 + 9.99999997475242708e-07f;
    var pixel_chroma_adjustment_1 : f32 = 1.0f / _S520;
    var _S521 : f32 = 2.0f * chroma_vs_mapping_border_2;
    var _S522 : f32 = s_diff_chroma_vs_mapping_border_0 * chroma_vs_mapping_border_2;
    var _S523 : f32 = 1.0f - chroma_vs_mapping_border_2 * chroma_vs_mapping_border_2 + 9.99999997475242708e-07f;
    var _S524 : f32 = _S521 / _S523;
    var hyperbolic_chroma_2 : f32 = _S524 * pixel_chroma_adjustment_1;
    var s_diff_hyperbolic_chroma_0 : f32 = (s_diff_chroma_vs_mapping_border_0 * 2.0f * _S523 - _S521 * (0.0f - (_S522 + _S522))) / (_S523 * _S523) * pixel_chroma_adjustment_1 + (0.0f - (s_diff_chroma_vs_mapping_border_0 * _S517.primal_0 + _S517.differential_0 * chroma_vs_mapping_border_2)) / (_S520 * _S520) * _S524;
    var _S525 : f32 = s_diff_hyperbolic_chroma_0 * hyperbolic_chroma_2;
    var _S526 : DiffPair_float_0 = DiffPair_float_0( hyperbolic_chroma_2 * hyperbolic_chroma_2 + 1.0f, _S525 + _S525 );
    var _S527 : DiffPair_float_0 = _d_sqrt_1(_S526);
    var _S528 : f32 = 1.0f + _S527.primal_0;
    var _S529 : f32 = hyperbolic_chroma_2 / _S528;
    var _S530 : vec3<f32> = vec3<f32>(_S494.primal_0);
    var _S531 : vec3<f32> = scaled_2 - _S530;
    var _S532 : vec3<f32> = vec3<f32>(_S494.differential_0);
    var _S533 : vec3<f32> = vec3<f32>((_S529 * _S517.primal_0));
    var _S534 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S530 + _S533 * _S531, _S532 + (vec3<f32>(((s_diff_hyperbolic_chroma_0 * _S528 - hyperbolic_chroma_2 * _S527.differential_0) / (_S528 * _S528) * _S517.primal_0 + _S517.differential_0 * _S529)) * _S531 + (s_diff_scaled_0 - _S532) * _S533) );
    return _S534;
}

fn s_fwd_per_channel_0( _S535 : vec3<f32>,  _S536 : DiffPair_SigmoidCurve_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S537 : vec3<f32> = to_rendering_0(_S535);
    var _S538 : DiffPair_SigmoidCurve_0 = DiffPair_SigmoidCurve_0( _S536.primal_0, _S536.differential_0 );
    var _S539 : DiffPair_float_0 = s_fwd_loglogistic_0(_S537.x, _S538);
    var _S540 : DiffPair_float_0 = s_fwd_loglogistic_0(_S537.y, _S538);
    var _S541 : DiffPair_float_0 = s_fwd_loglogistic_0(_S537.z, _S538);
    var _S542 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(_S539.primal_0, _S540.primal_0, _S541.primal_0), vec3<f32>(_S539.differential_0, _S540.differential_0, _S541.differential_0) );
    var _S543 : DiffPair_float_0 = DiffPair_float_0( _S536.primal_0.hue_preservation_1, _S536.differential_0.hue_preservation_1 );
    var _S544 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_preserve_hue_and_energy_0(_S542, hue_order_0(_S537), _S543);
    var rendering_to_pipe_0 : mat3x3<f32> = mat3x3<f32>(params_0.sigmoid_0.rendering_to_pipe_r0_0.xyz, params_0.sigmoid_0.rendering_to_pipe_r1_0.xyz, params_0.sigmoid_0.rendering_to_pipe_r2_0.xyz);
    var _S545 : vec3<f32> = vec3<f32>(0.0f);
    var _S546 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( (((_S544.primal_0) * (rendering_to_pipe_0))), (((_S544.primal_0) * (mat3x3<f32>(_S545, _S545, _S545)))) + (((_S544.differential_0) * (rendering_to_pipe_0))) );
    return _S546;
}

fn s_fwd_sigmoid_0( _S547 : vec3<f32>,  _S548 : DiffPair_SigmoidCurve_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S549 : vec3<f32> = vec3<f32>(0.0f);
    var _S550 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S547, _S549 );
    var _S551 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(-1.00000001504746622e+30f), _S549 );
    var _S552 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( vec3<f32>(1.00000001504746622e+30f), _S549 );
    var _S553 : DiffPair_vectorx3Cfloatx2C3x3E_0 = _d_clamp_vector_0(_S550, _S551, _S552);
    if((params_0.sigmoid_0.color_processing_0) == u32(1))
    {
        var _S554 : DiffPair_SigmoidCurve_0 = DiffPair_SigmoidCurve_0( _S548.primal_0, _S548.differential_0 );
        var _S555 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_rgb_ratio_0(_S553.primal_0, _S554);
        var _S556 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S555.primal_0, _S555.differential_0 );
        return _S556;
    }
    var _S557 : DiffPair_SigmoidCurve_0 = DiffPair_SigmoidCurve_0( _S548.primal_0, _S548.differential_0 );
    var _S558 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_per_channel_0(_S553.primal_0, _S557);
    var _S559 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S558.primal_0, _S558.differential_0 );
    return _S559;
}

@compute
@workgroup_size(16, 16, 1)
fn sigmoid_forward_diff(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S560 : u32 = id_2.x;
    var _S561 : bool;
    if((_S560 >= (params_0.pass_0.width_0)))
    {
        _S561 = true;
    }
    else
    {
        _S561 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S561)
    {
        return;
    }
    var i_4 : u32 = id_2.y * params_0.pass_0.width_0 + _S560;
    var v_1 : vec4<f32> = derivative_in_0[i_4];
    var ratio_0 : bool = (params_0.sigmoid_0.color_processing_0) == u32(1);
    var direction_0 : SigmoidCurve_0;
    direction_0.white_target_1 = v_1.z;
    var _S562 : f32;
    if(ratio_0)
    {
        _S562 = v_1.w;
    }
    else
    {
        _S562 = 0.0f;
    }
    direction_0.black_target_1 = _S562;
    direction_0.log2_paper_exposure_1 = 0.0f;
    direction_0.film_fog_1 = 0.0f;
    direction_0.film_power_1 = v_1.x;
    direction_0.paper_power_1 = v_1.y;
    if(ratio_0)
    {
        _S562 = 0.0f;
    }
    else
    {
        _S562 = v_1.w;
    }
    direction_0.hue_preservation_1 = _S562;
    var _S563 : DiffPair_SigmoidCurve_0 = DiffPair_SigmoidCurve_0( sigmoid_curve_0(), direction_0 );
    derivative_out_0[i_4] = vec4<f32>(s_fwd_sigmoid_0(input_0[i_4].xyz, _S563).differential_0, 0.0f);
    return;
}

