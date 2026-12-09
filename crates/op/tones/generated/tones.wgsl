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

struct Shifts_std140_0
{
    @align(16) highlights_0 : f32,
    @align(4) shadows_0 : f32,
    @align(8) whites_0 : f32,
    @align(4) blacks_0 : f32,
};

struct Ramps_std140_0
{
    @align(16) ease_0 : f32,
    @align(4) gap_0 : f32,
    @align(8) shadows_end_0 : f32,
    @align(4) pad_0 : f32,
    @align(16) widths_0 : vec4<f32>,
};

struct GuideParams_std140_0
{
    @align(16) width_1 : u32,
    @align(4) height_1 : u32,
    @align(8) grid_width_0 : u32,
    @align(4) grid_height_0 : u32,
    @align(16) samples_width_0 : u32,
    @align(4) samples_height_0 : u32,
    @align(8) partials_across_0 : u32,
    @align(4) partials_0 : u32,
    @align(16) anchor_0 : u32,
    @align(4) digit_0 : u32,
    @align(8) rank_0 : u32,
    @align(4) feathering_0 : f32,
    @align(16) floor_0 : f32,
    @align(4) limit_0 : f32,
    @align(8) input_width_0 : u32,
    @align(4) input_height_0 : u32,
    @align(16) luminance_0 : vec4<f32>,
    @align(16) a_0 : vec4<f32>,
    @align(16) b_0 : vec4<f32>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) shifts_0 : Shifts_std140_0,
    @align(16) ramps_0 : Ramps_std140_0,
    @align(16) guide_0 : GuideParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(10) @group(0) var<storage, read_write> cells_0 : array<f32>;

@binding(12) @group(0) var<storage, read_write> ranges_0 : array<vec4<f32>>;

@binding(14) @group(0) var<storage, read_write> statistics_0 : array<vec2<f32>>;

@binding(15) @group(0) var<storage, read_write> guide_1 : array<f32>;

@binding(17) @group(0) var<storage, read_write> state_0 : array<u32>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

@binding(11) @group(0) var<storage, read_write> partials_1 : array<vec4<f32>>;

@binding(13) @group(0) var<storage, read_write> columns_0 : array<vec2<f32>>;

@binding(16) @group(0) var<storage, read_write> bins_0 : array<atomic<u32>>;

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

fn s_apply_min_0( x_1 : f32,  y_0 : f32) -> Tuple_1
{
    var _S5 : Tuple_1 = Tuple_1( min(x_1, y_0) );
    return _S5;
}

struct Tuple_2
{
     value0_2 : f32,
};

fn s_apply_max_0( x_2 : f32,  y_1 : f32) -> Tuple_2
{
    var _S6 : Tuple_2 = Tuple_2( max(x_2, y_1) );
    return _S6;
}

struct Tuple_3
{
     value0_3 : f32,
};

fn s_apply_log2_0( x_3 : f32) -> Tuple_3
{
    var _S7 : Tuple_3 = Tuple_3( log2(x_3) );
    return _S7;
}

struct s_bwdCallableCtx_log2_0
{
     _S8 : f32,
};

fn _d_log2_0( dpx_1 : ptr<function, DiffPair_float_0>,  dOut_1 : f32)
{
    var _S9 : f32 = 1.0f / ((*dpx_1).primal_0 * 0.69314718246459961f) * dOut_1;
    (*dpx_1).primal_0 = (*dpx_1).primal_0;
    (*dpx_1).differential_0 = _S9;
    return;
}

fn s_bwdProp_log2_0( ctx_1 : s_bwdCallableCtx_log2_0,  d_x_1 : ptr<function, f32>,  d_out_1 : f32)
{
    var _S10 : DiffPair_float_0;
    _S10.primal_0 = ctx_1._S8;
    _d_log2_0(&(_S10), d_out_1);
    (*d_x_1) = _S10.differential_0;
    return;
}

struct Tuple_4
{
     value0_4 : f32,
};

fn s_apply_clamp_0( x_4 : f32,  minBound_0 : f32,  maxBound_0 : f32) -> Tuple_4
{
    var _S11 : Tuple_4 = Tuple_4( clamp(x_4, minBound_0, maxBound_0) );
    return _S11;
}

struct s_bwdCallableCtx_clamp_0
{
     _S12 : f32,
     _S13 : f32,
     _S14 : f32,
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

struct Tuple_5
{
     value0_5 : f32,
};

fn s_apply_dot_0( x_5 : vec3<f32>,  y_2 : vec3<f32>) -> Tuple_5
{
    var _S23 : Tuple_5 = Tuple_5( dot(x_5, y_2) );
    return _S23;
}

struct s_bwdCallableCtx_dot_0
{
     _S24 : vec3<f32>,
     _S25 : vec3<f32>,
};

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn _d_dot_0( dpx_3 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dpy_0 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  dOut_3 : f32)
{
    var x_d_result_0 : vec3<f32>;
    x_d_result_0[i32(0)] = (*dpy_0).primal_0[i32(0)] * dOut_3;
    var y_d_result_0 : vec3<f32>;
    y_d_result_0[i32(0)] = (*dpx_3).primal_0[i32(0)] * dOut_3;
    x_d_result_0[i32(1)] = (*dpy_0).primal_0[i32(1)] * dOut_3;
    y_d_result_0[i32(1)] = (*dpx_3).primal_0[i32(1)] * dOut_3;
    x_d_result_0[i32(2)] = (*dpy_0).primal_0[i32(2)] * dOut_3;
    y_d_result_0[i32(2)] = (*dpx_3).primal_0[i32(2)] * dOut_3;
    (*dpx_3).primal_0 = (*dpx_3).primal_0;
    (*dpx_3).differential_0 = x_d_result_0;
    (*dpy_0).primal_0 = (*dpy_0).primal_0;
    (*dpy_0).differential_0 = y_d_result_0;
    return;
}

fn s_bwdProp_dot_0( ctx_3 : s_bwdCallableCtx_dot_0,  d_x_3 : ptr<function, vec3<f32>>,  d_y_0 : ptr<function, vec3<f32>>,  d_out_3 : f32)
{
    var _S26 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S26.primal_0 = ctx_3._S24;
    var _S27 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    _S27.primal_0 = ctx_3._S25;
    _d_dot_0(&(_S26), &(_S27), d_out_3);
    (*d_x_3) = _S26.differential_0;
    (*d_y_0) = _S27.differential_0;
    return;
}

struct Shifts_0
{
     highlights_0 : f32,
     shadows_0 : f32,
     whites_0 : f32,
     blacks_0 : f32,
};

struct DiffPair_Shifts_0
{
     primal_0 : Shifts_0,
     differential_0 : Shifts_0,
};

struct Guide_0
{
     guide_2 : f32,
     median_0 : f32,
     top_0 : f32,
     floor_1 : f32,
};

struct Ramps_0
{
     ease_0 : f32,
     gap_0 : f32,
     shadows_end_0 : f32,
     pad_0 : f32,
     widths_0 : vec4<f32>,
};

struct GuideParams_0
{
     width_1 : u32,
     height_1 : u32,
     grid_width_0 : u32,
     grid_height_0 : u32,
     samples_width_0 : u32,
     samples_height_0 : u32,
     partials_across_0 : u32,
     partials_0 : u32,
     anchor_0 : u32,
     digit_0 : u32,
     rank_0 : u32,
     feathering_0 : f32,
     floor_0 : f32,
     limit_0 : f32,
     input_width_0 : u32,
     input_height_0 : u32,
     luminance_0 : vec4<f32>,
     a_0 : vec4<f32>,
     b_0 : vec4<f32>,
};

struct s_paramCtx_s_bwdCallableCtx_tones_0
{
     value0_6 : vec3<f32>,
     value1_0 : Shifts_0,
     value2_0 : Guide_0,
     value3_0 : Ramps_0,
     value4_0 : GuideParams_0,
};

struct s_bwdCallableCtx_tones_0
{
     value0_7 : s_paramCtx_s_bwdCallableCtx_tones_0,
};

struct Tuple_6
{
     value0_8 : f32,
};

fn s_apply_ramp_0( _S28 : f32,  e_0 : f32) -> Tuple_6
{
    var _S29 : f32 = 1.0f - e_0;
    var k_0 : f32 = 1.0f / _S29;
    var _S30 : bool = !(_S28 <= 0.0f);
    var _S31 : f32;
    if(_S30)
    {
        var _runFlag_0 : bool;
        if((_S28 >= 1.0f))
        {
            _runFlag_0 = false;
            _S31 = 1.0f;
        }
        else
        {
            _runFlag_0 = _S30;
            _S31 = 0.0f;
        }
        if(_runFlag_0)
        {
            if((_S28 < e_0))
            {
                var _S32 : f32 = k_0 * _S28 * _S28 / (2.0f * e_0);
                _runFlag_0 = false;
                _S31 = _S32;
            }
            if(_runFlag_0)
            {
                if((_S28 > _S29))
                {
                    var _S33 : f32 = 1.0f - _S28;
                    var _S34 : f32 = 1.0f - k_0 * _S33 * _S33 / (2.0f * e_0);
                    _runFlag_0 = false;
                    _S31 = _S34;
                }
                if(_runFlag_0)
                {
                    _S31 = k_0 * (_S28 - 0.5f * e_0);
                }
            }
        }
    }
    else
    {
        _S31 = 0.0f;
    }
    var _S35 : Tuple_6;
    _S35.value0_8 = _S31;
    return _S35;
}

struct s_paramCtx_s_bwdCallableCtx_ramp_0
{
     value0_9 : f32,
     value1_1 : f32,
};

struct s_bwdCallableCtx_ramp_0
{
     value0_10 : s_paramCtx_s_bwdCallableCtx_ramp_0,
};

struct Tuple_7
{
     value0_11 : f32,
};

fn s_apply_gain_0( _S36 : f32) -> Tuple_7
{
    var _S37 : bool = _S36 == 0.0f;
    var _S38 : f32;
    if(_S37)
    {
        _S38 = 1.0f + _S36 * 0.69314718246459961f;
    }
    var _S39 : bool = !_S37;
    if(_S39)
    {
        _S38 = s_apply_exp2_0(_S36).value0_0;
    }
    var _S40 : Tuple_7;
    _S40.value0_11 = _S38;
    return _S40;
}

struct s_paramCtx_s_bwdCallableCtx_gain_0
{
     value0_12 : f32,
};

struct s_bwdCallableCtx_gain_0
{
     value0_13 : s_paramCtx_s_bwdCallableCtx_gain_0,
};

fn Shifts_x24_syn_dzero_0() -> Shifts_0
{
    var result_0 : Shifts_0;
    result_0.highlights_0 = 0.0f;
    result_0.shadows_0 = 0.0f;
    result_0.whites_0 = 0.0f;
    result_0.blacks_0 = 0.0f;
    return result_0;
}

fn s_bwdProp_gain_0( _S41 : s_bwdCallableCtx_gain_0,  _S42 : ptr<function, f32>,  _S43 : f32)
{
    var _S44 : bool = (_S41.value0_13.value0_12) == 0.0f;
    var _S45 : bool = !_S44;
    var _S46 : s_bwdCallableCtx_exp2_0;
    if(_S45)
    {
        var _S47 : s_bwdCallableCtx_exp2_0;
        _S47._S2 = _S41.value0_13.value0_12;
        _S46 = _S47;
    }
    else
    {
        _S46._S2 = 0.0f;
    }
    var _S48 : f32;
    var _S49 : f32;
    if(_S45)
    {
        var _S50 : f32 = 0.0f;
        s_bwdProp_exp2_0(_S46, &(_S50), _S43);
        _S48 = 0.0f;
        _S49 = _S50;
    }
    else
    {
        _S48 = _S43;
        _S49 = 0.0f;
    }
    if(_S44)
    {
        _S48 = 0.69314718246459961f * _S48 + _S49;
    }
    else
    {
        _S48 = _S49;
    }
    (*_S42) = _S48;
    return;
}

fn s_bwdProp_ramp_0( _S51 : s_bwdCallableCtx_ramp_0,  _S52 : ptr<function, f32>,  _S53 : f32)
{
    var _S54 : f32 = 1.0f - _S51.value0_10.value1_1;
    var k_1 : f32 = 1.0f / _S54;
    var _S55 : bool = !((_S51.value0_10.value0_9) <= 0.0f);
    var _runFlag_1 : bool;
    var _runFlag_2 : bool;
    var _runFlag_3 : bool;
    var _S56 : bool;
    var _S57 : bool;
    var _S58 : f32;
    var _S59 : f32;
    var _S60 : f32;
    var _S61 : f32;
    var _S62 : f32;
    if(_S55)
    {
        if(((_S51.value0_10.value0_9) >= 1.0f))
        {
            _runFlag_1 = false;
        }
        else
        {
            _runFlag_1 = _S55;
        }
        if(_runFlag_1)
        {
            var _S63 : bool = ((_S51.value0_10.value0_9) < (_S51.value0_10.value1_1));
            if(_S63)
            {
                var _S64 : f32 = k_1 * _S51.value0_10.value0_9;
                var _S65 : f32 = 2.0f * _S51.value0_10.value1_1;
                _runFlag_2 = false;
                _S58 = _S65;
                _S59 = _S64;
            }
            else
            {
                _runFlag_2 = _runFlag_1;
                _S58 = 0.0f;
                _S59 = 0.0f;
            }
            if(_runFlag_2)
            {
                var _S66 : bool = ((_S51.value0_10.value0_9) > _S54);
                if(_S66)
                {
                    var _S67 : f32 = 1.0f - _S51.value0_10.value0_9;
                    var _S68 : f32 = k_1 * _S67;
                    var _S69 : f32 = 2.0f * _S51.value0_10.value1_1;
                    _runFlag_3 = false;
                    _S60 = _S69;
                    _S61 = _S68;
                    _S62 = _S67;
                }
                else
                {
                    _runFlag_3 = _runFlag_2;
                    _S60 = 0.0f;
                    _S61 = 0.0f;
                    _S62 = 0.0f;
                }
                _S56 = _S66;
            }
            else
            {
                _runFlag_3 = false;
                _S56 = false;
                _S60 = 0.0f;
                _S61 = 0.0f;
                _S62 = 0.0f;
            }
            var _S70 : f32 = _S58;
            var _S71 : f32 = _S59;
            _S58 = _S60;
            _S59 = _S61;
            _S60 = _S62;
            _S57 = _S63;
            _S61 = _S70;
            _S62 = _S71;
        }
        else
        {
            _runFlag_2 = false;
            _runFlag_3 = false;
            _S56 = false;
            _S58 = 0.0f;
            _S59 = 0.0f;
            _S60 = 0.0f;
            _S57 = false;
            _S61 = 0.0f;
            _S62 = 0.0f;
        }
    }
    else
    {
        _runFlag_1 = false;
        _runFlag_2 = false;
        _runFlag_3 = false;
        _S56 = false;
        _S58 = 0.0f;
        _S59 = 0.0f;
        _S60 = 0.0f;
        _S57 = false;
        _S61 = 0.0f;
        _S62 = 0.0f;
    }
    if(_S55)
    {
        if(_runFlag_1)
        {
            if(_runFlag_2)
            {
                var _S72 : f32;
                var _S73 : f32;
                if(_runFlag_3)
                {
                    var _S74 : f32 = k_1 * _S53;
                    _S72 = 0.0f;
                    _S73 = _S74;
                }
                else
                {
                    _S72 = _S53;
                    _S73 = 0.0f;
                }
                if(_S56)
                {
                    var _S75 : f32 = - _S72 / _S58;
                    var _S76 : f32 = - (_S59 * _S75 + k_1 * (_S60 * _S75)) + _S73;
                    _S58 = 0.0f;
                    _S59 = _S76;
                }
                else
                {
                    _S58 = _S72;
                    _S59 = _S73;
                }
            }
            else
            {
                _S58 = _S53;
                _S59 = 0.0f;
            }
            if(_S57)
            {
                var _S77 : f32 = _S58 / _S61;
                _S58 = _S62 * _S77 + k_1 * (_S51.value0_10.value0_9 * _S77) + _S59;
            }
            else
            {
                _S58 = _S59;
            }
        }
        else
        {
            _S58 = 0.0f;
        }
    }
    else
    {
        _S58 = 0.0f;
    }
    (*_S52) = _S58;
    return;
}

fn Shifts_x24_syn_dadd_0( SLANG_anonymous_0_0 : Shifts_0,  SLANG_anonymous_1_0 : Shifts_0) -> Shifts_0
{
    var result_1 : Shifts_0;
    result_1.highlights_0 = SLANG_anonymous_0_0.highlights_0 + SLANG_anonymous_1_0.highlights_0;
    result_1.shadows_0 = SLANG_anonymous_0_0.shadows_0 + SLANG_anonymous_1_0.shadows_0;
    result_1.whites_0 = SLANG_anonymous_0_0.whites_0 + SLANG_anonymous_1_0.whites_0;
    result_1.blacks_0 = SLANG_anonymous_0_0.blacks_0 + SLANG_anonymous_1_0.blacks_0;
    return result_1;
}

fn s_bwdProp_tones_0( _S78 : s_bwdCallableCtx_tones_0,  _S79 : ptr<function, vec3<f32>>,  _S80 : ptr<function, Shifts_0>,  _S81 : vec3<f32>)
{
    var _S82 : vec3<f32> = _S78.value0_7.value4_0.luminance_0.xyz;
    var _S83 : Tuple_5 = s_apply_dot_0(_S78.value0_7.value0_6, _S82);
    var _S84 : s_bwdCallableCtx_dot_0;
    _S84._S24 = _S78.value0_7.value0_6;
    _S84._S25 = _S82;
    var _S85 : Tuple_4 = s_apply_clamp_0(_S83.value0_5, _S78.value0_7.value4_0.floor_0, _S78.value0_7.value4_0.limit_0);
    var _S86 : s_bwdCallableCtx_clamp_0;
    _S86._S12 = _S83.value0_5;
    _S86._S13 = _S78.value0_7.value4_0.floor_0;
    _S86._S14 = _S78.value0_7.value4_0.limit_0;
    var _S87 : Tuple_3 = s_apply_log2_0(_S85.value0_4);
    var _S88 : s_bwdCallableCtx_log2_0;
    _S88._S8 = _S85.value0_4;
    var _S89 : Tuple_6 = s_apply_ramp_0((_S78.value0_7.value2_0.guide_2 - _S78.value0_7.value2_0.median_0) / _S78.value0_7.value3_0.widths_0.x, _S78.value0_7.value3_0.ease_0);
    var _S90 : f32 = _S78.value0_7.value3_0.widths_0.y;
    var shadows_1 : f32 = 1.0f - s_apply_ramp_0((_S78.value0_7.value2_0.guide_2 - (_S78.value0_7.value2_0.median_0 + _S78.value0_7.value3_0.shadows_end_0 - _S90)) / _S90, _S78.value0_7.value3_0.ease_0).value0_8;
    var _S91 : f32 = _S78.value0_7.value3_0.widths_0.z;
    var _S92 : f32 = (_S87.value0_3 - (s_apply_max_0(_S78.value0_7.value2_0.top_0, _S78.value0_7.value2_0.median_0 + _S78.value0_7.value3_0.gap_0 + _S91).value0_2 - _S91)) / _S91;
    var _S93 : Tuple_6 = s_apply_ramp_0(_S92, _S78.value0_7.value3_0.ease_0);
    var _S94 : s_paramCtx_s_bwdCallableCtx_ramp_0;
    _S94.value0_9 = _S92;
    _S94.value1_1 = _S78.value0_7.value3_0.ease_0;
    var _S95 : s_bwdCallableCtx_ramp_0 = s_bwdCallableCtx_ramp_0( _S94 );
    var _S96 : f32 = _S78.value0_7.value3_0.widths_0.w;
    var _S97 : f32 = (_S87.value0_3 - s_apply_min_0(_S78.value0_7.value2_0.floor_1, _S78.value0_7.value2_0.median_0 - _S78.value0_7.value3_0.gap_0 - _S96).value0_1) / _S96;
    var _S98 : Tuple_6 = s_apply_ramp_0(_S97, _S78.value0_7.value3_0.ease_0);
    var _S99 : s_paramCtx_s_bwdCallableCtx_ramp_0;
    _S99.value0_9 = _S97;
    _S99.value1_1 = _S78.value0_7.value3_0.ease_0;
    var _S100 : s_bwdCallableCtx_ramp_0 = s_bwdCallableCtx_ramp_0( _S99 );
    var blacks_1 : f32 = 1.0f - _S98.value0_8;
    var s_0 : f32 = _S78.value0_7.value1_0.highlights_0 * _S89.value0_8 + _S78.value0_7.value1_0.shadows_0 * shadows_1 + _S78.value0_7.value1_0.whites_0 * _S93.value0_8 + _S78.value0_7.value1_0.blacks_0 * blacks_1;
    var _S101 : Tuple_7 = s_apply_gain_0(s_0);
    var _S102 : s_paramCtx_s_bwdCallableCtx_gain_0;
    _S102.value0_12 = s_0;
    var _S103 : s_bwdCallableCtx_gain_0 = s_bwdCallableCtx_gain_0( _S102 );
    var _S104 : Shifts_0 = Shifts_x24_syn_dzero_0();
    var _S105 : vec3<f32> = _S78.value0_7.value0_6 * _S81;
    var _S106 : f32 = _S105[i32(0)] + _S105[i32(1)] + _S105[i32(2)];
    var _S107 : vec3<f32> = vec3<f32>(_S101.value0_11) * _S81;
    var _S108 : f32 = 0.0f;
    s_bwdProp_gain_0(_S103, &(_S108), _S106);
    var _S109 : f32 = blacks_1 * _S108;
    var _S110 : f32 = _S78.value0_7.value1_0.whites_0 * _S108;
    var _S111 : f32 = _S93.value0_8 * _S108;
    var _S112 : f32 = shadows_1 * _S108;
    var _S113 : f32 = _S89.value0_8 * _S108;
    var _S114 : f32 = - (_S78.value0_7.value1_0.blacks_0 * _S108);
    var _S115 : f32 = 0.0f;
    s_bwdProp_ramp_0(_S100, &(_S115), _S114);
    var _S116 : f32 = _S115 / _S96;
    var _S117 : f32 = 0.0f;
    s_bwdProp_ramp_0(_S95, &(_S117), _S110);
    var _S118 : f32 = _S116 + _S117 / _S91;
    var _S119 : f32 = 0.0f;
    s_bwdProp_log2_0(_S88, &(_S119), _S118);
    var _S120 : f32 = 0.0f;
    var _S121 : f32 = 0.0f;
    var _S122 : f32 = 0.0f;
    s_bwdProp_clamp_0(_S86, &(_S120), &(_S121), &(_S122), _S119);
    var _S123 : vec3<f32> = vec3<f32>(0.0f);
    var _S124 : vec3<f32> = _S123;
    var _S125 : vec3<f32> = _S123;
    s_bwdProp_dot_0(_S84, &(_S124), &(_S125), _S120);
    var _S126 : vec3<f32> = _S107 + _S124;
    var _S127 : Shifts_0 = _S104;
    _S127.blacks_0 = _S109;
    _S127.whites_0 = _S111;
    _S127.shadows_0 = _S112;
    _S127.highlights_0 = _S113;
    var _S128 : Shifts_0 = Shifts_x24_syn_dadd_0(_S104, _S127);
    (*_S79) = _S126;
    (*_S80) = _S128;
    return;
}

fn _S129( _S130 : ptr<function, DiffPair_vectorx3Cfloatx2C3x3E_0>,  _S131 : ptr<function, DiffPair_Shifts_0>,  _S132 : Guide_0,  _S133 : ptr<function, Ramps_std140_0>,  _S134 : ptr<function, GuideParams_std140_0>,  _S135 : vec3<f32>)
{
    var _S136 : s_paramCtx_s_bwdCallableCtx_tones_0;
    _S136.value0_6 = (*_S130).primal_0;
    _S136.value1_0 = (*_S131).primal_0;
    _S136.value2_0 = _S132;
    _S136.value3_0.ease_0 = (*_S133).ease_0;
    _S136.value3_0.gap_0 = (*_S133).gap_0;
    _S136.value3_0.shadows_end_0 = (*_S133).shadows_end_0;
    _S136.value3_0.pad_0 = (*_S133).pad_0;
    _S136.value3_0.widths_0 = (*_S133).widths_0;
    _S136.value4_0.width_1 = (*_S134).width_1;
    _S136.value4_0.height_1 = (*_S134).height_1;
    _S136.value4_0.grid_width_0 = (*_S134).grid_width_0;
    _S136.value4_0.grid_height_0 = (*_S134).grid_height_0;
    _S136.value4_0.samples_width_0 = (*_S134).samples_width_0;
    _S136.value4_0.samples_height_0 = (*_S134).samples_height_0;
    _S136.value4_0.partials_across_0 = (*_S134).partials_across_0;
    _S136.value4_0.partials_0 = (*_S134).partials_0;
    _S136.value4_0.anchor_0 = (*_S134).anchor_0;
    _S136.value4_0.digit_0 = (*_S134).digit_0;
    _S136.value4_0.rank_0 = (*_S134).rank_0;
    _S136.value4_0.feathering_0 = (*_S134).feathering_0;
    _S136.value4_0.floor_0 = (*_S134).floor_0;
    _S136.value4_0.limit_0 = (*_S134).limit_0;
    _S136.value4_0.input_width_0 = (*_S134).input_width_0;
    _S136.value4_0.input_height_0 = (*_S134).input_height_0;
    _S136.value4_0.luminance_0 = (*_S134).luminance_0;
    _S136.value4_0.a_0 = (*_S134).a_0;
    _S136.value4_0.b_0 = (*_S134).b_0;
    var _S137 : s_bwdCallableCtx_tones_0 = s_bwdCallableCtx_tones_0( _S136 );
    var _S138 : vec3<f32> = (*_S130).differential_0;
    var _S139 : Shifts_0 = (*_S131).differential_0;
    s_bwdProp_tones_0(_S137, &(_S138), &(_S139), _S135);
    (*_S130).differential_0 = _S138;
    (*_S131).differential_0 = _S139;
    return;
}

fn _d_exp2_1( dpx_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S140 : f32 = exp2(dpx_4.primal_0);
    var _S141 : DiffPair_float_0 = DiffPair_float_0( _S140, _S140 * 0.69314718246459961f * dpx_4.differential_0 );
    return _S141;
}

fn _d_log2_1( dpx_5 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S142 : DiffPair_float_0 = DiffPair_float_0( log2(dpx_5.primal_0), 1.0f / (dpx_5.primal_0 * 0.69314718246459961f) * dpx_5.differential_0 );
    return _S142;
}

fn digit_bits_0( digit_1 : u32) -> u32
{
    var _S143 : u32;
    if(digit_1 == u32(2))
    {
        _S143 = u32(10);
    }
    else
    {
        _S143 = u32(11);
    }
    return _S143;
}

fn Selection_rank_0() -> u32
{
    return state_0[u32(1)];
}

fn Selection_prefix_0() -> u32
{
    return state_0[u32(0)];
}

fn Selection_bin_0( k_2 : u32) -> u32
{
    var _S144 : u32 = atomicLoad(&(bins_0[k_2]));
    return _S144;
}

var<workgroup> shared_sums_0 : array<u32, i32(256)>;

fn Selection_set_0( prefix_0 : u32,  rank_1 : u32)
{
    state_0[u32(0)] = prefix_0;
    state_0[u32(1)] = rank_1;
    return;
}

fn Selection_clear_bin_0( k_3 : u32)
{
    atomicStore(&(bins_0[k_3]), u32(0));
    return;
}

fn scan_digit_0( digit_2 : u32,  t_0 : u32,  prefix_1 : ptr<function, u32>,  rank_2 : ptr<function, u32>) -> bool
{
    var add_0 : u32;
    var bin_0 : u32;
    var _S145 : u32 = digit_bits_0(digit_2);
    var per_0 : u32 = ((u32(1) << (_S145))) / u32(256);
    var first_0 : u32 = t_0 * per_0;
    (*rank_2) = Selection_rank_0();
    (*prefix_1) = Selection_prefix_0();
    var k_4 : u32 = u32(0);
    var sum_0 : u32 = u32(0);
    loop
    {
        if((k_4 < per_0))
        {
        }
        else
        {
            break;
        }
        var _S146 : u32 = Selection_bin_0(first_0 + k_4);
        var sum_1 : u32 = sum_0 + _S146;
        k_4 = k_4 + u32(1);
        sum_0 = sum_1;
    }
    shared_sums_0[t_0] = sum_0;
    storageBarrier(); textureBarrier(); workgroupBarrier();;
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
        if((t_0 >= offset_0))
        {
            add_0 = shared_sums_0[t_0 - offset_0];
        }
        else
        {
            add_0 = u32(0);
        }
        workgroupBarrier();
        shared_sums_0[t_0] = shared_sums_0[t_0] + add_0;
        workgroupBarrier();
        offset_0 = offset_0 * u32(2);
    }
    var inclusive_0 : u32 = shared_sums_0[t_0];
    var below_0 : u32 = shared_sums_0[t_0] - sum_0;
    var found_0 : bool;
    if(((*rank_2) >= below_0))
    {
        found_0 = ((*rank_2) < inclusive_0);
    }
    else
    {
        found_0 = false;
    }
    if(found_0)
    {
        k_4 = u32(0);
        add_0 = below_0;
        loop
        {
            if((k_4 < per_0))
            {
            }
            else
            {
                bin_0 = first_0;
                break;
            }
            var _S147 : u32 = first_0 + k_4;
            var _S148 : u32 = Selection_bin_0(_S147);
            var _S149 : u32 = add_0 + _S148;
            if(((*rank_2) < _S149))
            {
                bin_0 = _S147;
                break;
            }
            k_4 = k_4 + u32(1);
            add_0 = _S149;
        }
        (*rank_2) = (*rank_2) - add_0;
        var _S150 : u32 = ((((*prefix_1) << (_S145))) | (bin_0));
        (*prefix_1) = _S150;
        Selection_set_0(_S150, (*rank_2));
    }
    k_4 = u32(0);
    loop
    {
        if((k_4 < per_0))
        {
        }
        else
        {
            break;
        }
        Selection_clear_bin_0(first_0 + k_4);
        k_4 = k_4 + u32(1);
    }
    return found_0;
}

struct Cells_0
{
     width_2 : u32,
};

var<workgroup> shared_bins_0 : array<atomic<u32>, i32(2048)>;

fn Cells_value_0( this_0 : Cells_0,  at_0 : vec2<u32>,  value_0 : ptr<function, f32>) -> bool
{
    (*value_0) = guide_1[at_0.y * this_0.width_2 + at_0.x];
    return true;
}

fn order_key_0( value_1 : f32) -> u32
{
    var bits_0 : u32 = (bitcast<u32>((value_1)));
    var bits_1 : u32;
    if(bits_0 == u32(2147483648))
    {
        bits_1 = u32(0);
    }
    else
    {
        bits_1 = bits_0;
    }
    if(((bits_1 & (u32(2147483648)))) != u32(0))
    {
        bits_1 = ~bits_1;
    }
    else
    {
        bits_1 = (bits_1 | (u32(2147483648)));
    }
    return bits_1;
}

fn digit_shift_0( digit_3 : u32) -> u32
{
    var _S151 : u32;
    if(digit_3 == u32(0))
    {
        _S151 = u32(21);
    }
    else
    {
        if(digit_3 == u32(1))
        {
            _S151 = u32(10);
        }
        else
        {
            _S151 = u32(0);
        }
    }
    return _S151;
}

fn Selection_add_to_bin_0( k_5 : u32,  count_0 : u32)
{
    var _S152 : u32 = atomicAdd(&(bins_0[k_5]), count_0);
    return;
}

fn count_digit_0( values_0 : Cells_0,  digit_4 : u32,  id_0 : vec2<u32>,  size_0 : vec2<u32>,  t_1 : u32)
{
    var bin_1 : u32 = t_1;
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
    var _S153 : u32 = ((u32(1) << ((digit_bits_0(digit_4))))) - u32(1);
    var _S154 : u32 = Selection_prefix_0();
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
            var _S155 : u32 = u32(4) * id_0.x + bx_0;
            var _S156 : u32 = u32(4) * id_0.y + by_0;
            var at_1 : vec2<u32> = vec2<u32>(_S155, _S156);
            var _S157 : bool;
            if((_S155 >= (size_0.x)))
            {
                _S157 = true;
            }
            else
            {
                _S157 = (_S156 >= (size_0.y));
            }
            if(_S157)
            {
                bx_0 = bx_0 + u32(1);
                continue;
            }
            var value_2 : f32;
            var counted_0 : bool = Cells_value_0(values_0, at_1, &(value_2));
            var key_0 : u32 = order_key_0(value_2);
            var _S158 : bool;
            if(counted_0)
            {
                if(digit_4 == u32(0))
                {
                    _S158 = true;
                }
                else
                {
                    _S158 = ((key_0 >> ((digit_shift_0(digit_4 - u32(1)))))) == _S154;
                }
            }
            else
            {
                _S158 = false;
            }
            if(_S158)
            {
                var _S159 : u32 = atomicAdd(&(shared_bins_0[(((key_0 >> ((digit_shift_0(digit_4))))) & (_S153))]), u32(1));
            }
            bx_0 = bx_0 + u32(1);
        }
        by_0 = by_0 + u32(1);
    }
    workgroupBarrier();
    bin_1 = t_1;
    loop
    {
        if((bin_1 < u32(2048)))
        {
        }
        else
        {
            break;
        }
        var count_1 : u32 = atomicLoad(&(shared_bins_0[bin_1]));
        if(count_1 != u32(0))
        {
            Selection_add_to_bin_0(bin_1, count_1);
        }
        bin_1 = bin_1 + u32(256);
    }
    return;
}

fn select_start_0( rank_3 : u32,  t_2 : u32)
{
    var bin_2 : u32 = t_2;
    loop
    {
        if((bin_2 < u32(2048)))
        {
        }
        else
        {
            break;
        }
        Selection_clear_bin_0(bin_2);
        bin_2 = bin_2 + u32(256);
    }
    if(t_2 == u32(0))
    {
        Selection_set_0(u32(0), rank_3);
    }
    return;
}

struct Row_0
{
     start_0 : u32,
     range_0 : vec4<f32>,
};

struct Deriche_0
{
     a0_0 : f32,
     a1_0 : f32,
     a2_0 : f32,
     a3_0 : f32,
     b1_0 : f32,
     b2_0 : f32,
     coefp_0 : f32,
     coefn_0 : f32,
};

fn clampf_0( a_1 : f32,  low_0 : f32,  high_0 : f32) -> f32
{
    var _S160 : f32;
    if((a_1 < low_0))
    {
        _S160 = low_0;
    }
    else
    {
        _S160 = min(a_1, high_0);
    }
    return _S160;
}

fn clampf2_0( a_2 : vec2<f32>,  low_1 : vec2<f32>,  high_1 : vec2<f32>) -> vec2<f32>
{
    return vec2<f32>(clampf_0(a_2.x, low_1.x, high_1.x), clampf_0(a_2.y, low_1.y, high_1.y));
}

fn Row_guide_0( this_1 : Row_0,  i_0 : u32) -> vec2<f32>
{
    return clampf2_0(columns_0[this_1.start_0 + i_0], this_1.range_0.xy, this_1.range_0.zw);
}

fn Row_mask_0( this_2 : Row_0,  i_1 : u32) -> vec2<f32>
{
    return vec2<f32>(0.0f);
}

fn causal_0( d_0 : Deriche_0,  xc_0 : vec2<f32>,  xp_0 : vec2<f32>,  yp_0 : vec2<f32>,  yb_0 : vec2<f32>) -> vec2<f32>
{
    return vec2<f32>(d_0.a0_0) * xc_0 + vec2<f32>(d_0.a1_0) * xp_0 - vec2<f32>(d_0.b1_0) * yp_0 - vec2<f32>(d_0.b2_0) * yb_0;
}

fn Row_store_guide_0( this_3 : Row_0,  i_2 : u32,  sum_2 : vec2<f32>)
{
    statistics_0[this_3.start_0 + i_2] = sum_2;
    return;
}

fn anticausal_0( d_1 : Deriche_0,  xn_0 : vec2<f32>,  xa_0 : vec2<f32>,  yn_0 : vec2<f32>,  ya_0 : vec2<f32>) -> vec2<f32>
{
    return vec2<f32>(d_1.a2_0) * xn_0 + vec2<f32>(d_1.a3_0) * xa_0 - vec2<f32>(d_1.b1_0) * yn_0 - vec2<f32>(d_1.b2_0) * ya_0;
}

fn Row_add_guide_0( this_4 : Row_0,  i_3 : u32,  sum_3 : vec2<f32>) -> vec2<f32>
{
    var _S161 : u32 = this_4.start_0 + i_3;
    var total_0 : vec2<f32> = statistics_0[_S161] + sum_3;
    var _S162 : f32 = total_0.x;
    statistics_0[_S161] = vec2<f32>(_S162, total_0.y - _S162 * _S162);
    return total_0;
}

fn eigf_blur_line_0( line_0 : Row_0,  d_2 : Deriche_0,  count_2 : u32,  quantised_0 : bool)
{
    var xp_1 : vec2<f32> = Row_guide_0(line_0, u32(0));
    var _S163 : vec2<f32> = vec2<f32>(d_2.coefp_0);
    var yb_1 : vec2<f32> = xp_1 * _S163;
    var _S164 : vec2<f32> = vec2<f32>(0.0f);
    var xp_m_0 : vec2<f32>;
    if(quantised_0)
    {
        xp_m_0 = Row_mask_0(line_0, u32(0));
    }
    else
    {
        xp_m_0 = _S164;
    }
    var yb_m_0 : vec2<f32> = xp_m_0 * _S163;
    var xp_2 : vec2<f32> = xp_1;
    var yp_1 : vec2<f32> = yb_1;
    var yb_2 : vec2<f32> = yb_1;
    var yp_m_0 : vec2<f32> = yb_m_0;
    var yb_m_1 : vec2<f32> = yb_m_0;
    var i_4 : u32 = u32(0);
    loop
    {
        if((i_4 < count_2))
        {
        }
        else
        {
            break;
        }
        var xc_1 : vec2<f32> = Row_guide_0(line_0, i_4);
        var yc_0 : vec2<f32> = causal_0(d_2, xc_1, xp_2, yp_1, yb_2);
        Row_store_guide_0(line_0, i_4, yc_0);
        if(quantised_0)
        {
            var xc_m_0 : vec2<f32> = Row_mask_0(line_0, i_4);
            var yc_m_0 : vec2<f32> = causal_0(d_2, xc_m_0, xp_m_0, yp_m_0, yb_m_1);
            var _S165 : vec2<f32> = yp_m_0;
            xp_m_0 = xc_m_0;
            yp_m_0 = yc_m_0;
            yb_m_1 = _S165;
        }
        var _S166 : u32 = i_4 + u32(1);
        xp_2 = xc_1;
        yb_2 = yp_1;
        yp_1 = yc_0;
        i_4 = _S166;
    }
    var _S167 : u32 = count_2 - u32(1);
    var xn_1 : vec2<f32> = Row_guide_0(line_0, _S167);
    var _S168 : vec2<f32> = vec2<f32>(d_2.coefn_0);
    var yn_1 : vec2<f32> = xn_1 * _S168;
    var xn_m_0 : vec2<f32>;
    if(quantised_0)
    {
        xn_m_0 = Row_mask_0(line_0, _S167);
    }
    else
    {
        xn_m_0 = _S164;
    }
    var yn_m_0 : vec2<f32> = xn_m_0 * _S168;
    var xn_2 : vec2<f32> = xn_1;
    var xa_1 : vec2<f32> = xn_1;
    var yn_2 : vec2<f32> = yn_1;
    var ya_1 : vec2<f32> = yn_1;
    var xa_m_0 : vec2<f32> = xn_m_0;
    var yn_m_1 : vec2<f32> = yn_m_0;
    var ya_m_0 : vec2<f32> = yn_m_0;
    i_4 = count_2;
    loop
    {
        if((i_4 > u32(0)))
        {
        }
        else
        {
            break;
        }
        var _S169 : u32 = i_4 - u32(1);
        var xc_2 : vec2<f32> = Row_guide_0(line_0, _S169);
        var yc_1 : vec2<f32> = anticausal_0(d_2, xn_2, xa_1, yn_2, ya_1);
        var guide_3 : vec2<f32> = Row_add_guide_0(line_0, _S169, yc_1);
        if(quantised_0)
        {
            var yc_m_1 : vec2<f32> = anticausal_0(d_2, xn_m_0, xa_m_0, yn_m_1, ya_m_0);
            var _S170 : vec2<f32> = xn_m_0;
            var _S171 : vec2<f32> = yn_m_1;
            xn_m_0 = Row_mask_0(line_0, _S169);
            xa_m_0 = _S170;
            yn_m_1 = yc_m_1;
            ya_m_0 = _S171;
        }
        xa_1 = xn_2;
        xn_2 = xc_2;
        ya_1 = yn_2;
        yn_2 = yc_1;
        i_4 = _S169;
    }
    return;
}

struct Column_0
{
     column_0 : u32,
     range_1 : vec4<f32>,
};

struct Taps_0
{
     x_prev_0 : u32,
     x_next_0 : u32,
     y_prev_0 : u32,
     y_next_0 : u32,
     dx_next_0 : f32,
     dx_prev_0 : f32,
     dy_next_0 : f32,
     dy_prev_0 : f32,
};

fn bilinear_0( at_2 : vec2<u32>,  size_in_0 : vec2<u32>,  size_out_0 : vec2<u32>) -> Taps_0
{
    var _S172 : u32 = size_in_0.x;
    var x_in_0 : f32 = f32(at_2.x) / f32(size_out_0.x) * f32(_S172);
    var _S173 : u32 = size_in_0.y;
    var y_in_0 : f32 = f32(at_2.y) / f32(size_out_0.y) * f32(_S173);
    var x_prev_1 : u32 = u32(floor(x_in_0));
    var y_prev_1 : u32 = u32(floor(y_in_0));
    var t_3 : Taps_0;
    var _S174 : u32 = _S172 - u32(1);
    var _S175 : u32 = min(x_prev_1 + u32(1), _S174);
    t_3.x_next_0 = _S175;
    var _S176 : u32 = _S173 - u32(1);
    var _S177 : u32 = min(y_prev_1 + u32(1), _S176);
    t_3.y_next_0 = _S177;
    t_3.x_prev_0 = min(x_prev_1, _S174);
    t_3.y_prev_0 = min(y_prev_1, _S176);
    var _S178 : f32 = f32(_S175) - x_in_0;
    t_3.dx_next_0 = _S178;
    t_3.dx_prev_0 = 1.0f - _S178;
    var _S179 : f32 = f32(_S177) - y_in_0;
    t_3.dy_next_0 = _S179;
    t_3.dy_prev_0 = 1.0f - _S179;
    return t_3;
}

fn interpolate_0( t_4 : Taps_0,  nw_0 : f32,  ne_0 : f32,  sw_0 : f32,  se_0 : f32) -> f32
{
    return t_4.dy_prev_0 * (sw_0 * t_4.dx_next_0 + se_0 * t_4.dx_prev_0) + t_4.dy_next_0 * (nw_0 * t_4.dx_next_0 + ne_0 * t_4.dx_prev_0);
}

fn downsampled_0( i_5 : u32,  g_0 : ptr<function, GuideParams_std140_0>) -> f32
{
    var _S180 : u32 = (*g_0).samples_width_0;
    var _S181 : u32 = i_5 % (*g_0).samples_width_0;
    var _S182 : u32 = i_5 / _S180;
    var t_5 : Taps_0 = bilinear_0(vec2<u32>(_S181, _S182), vec2<u32>((*g_0).grid_width_0, (*g_0).grid_height_0), vec2<u32>(_S180, (*g_0).samples_height_0));
    var _S183 : u32 = t_5.y_prev_0 * (*g_0).grid_width_0;
    var _S184 : u32 = t_5.y_next_0 * (*g_0).grid_width_0;
    return interpolate_0(t_5, cells_0[_S183 + t_5.x_prev_0], cells_0[_S183 + t_5.x_next_0], cells_0[_S184 + t_5.x_prev_0], cells_0[_S184 + t_5.x_next_0]);
}

fn Column_guide_0( this_5 : Column_0,  i_6 : u32) -> vec2<f32>
{
    var _S185 : u32 = i_6 * params_0.guide_0.samples_width_0 + this_5.column_0;
    var _S186 : GuideParams_std140_0 = params_0.guide_0;
    var _S187 : f32 = downsampled_0(_S185, &(_S186));
    return clampf2_0(vec2<f32>(_S187, _S187 * _S187), this_5.range_1.xy, this_5.range_1.zw);
}

fn Column_mask_0( this_6 : Column_0,  i_7 : u32) -> vec2<f32>
{
    return vec2<f32>(0.0f);
}

fn Column_store_guide_0( this_7 : Column_0,  i_8 : u32,  sum_4 : vec2<f32>)
{
    columns_0[i_8 * params_0.guide_0.samples_width_0 + this_7.column_0] = sum_4;
    return;
}

fn Column_add_guide_0( this_8 : Column_0,  i_9 : u32,  sum_5 : vec2<f32>) -> vec2<f32>
{
    var at_3 : u32 = i_9 * params_0.guide_0.samples_width_0 + this_8.column_0;
    var total_1 : vec2<f32> = columns_0[at_3] + sum_5;
    columns_0[at_3] = total_1;
    return total_1;
}

fn eigf_blur_line_1( line_1 : Column_0,  d_3 : Deriche_0,  count_3 : u32,  quantised_1 : bool)
{
    var xp_3 : vec2<f32> = Column_guide_0(line_1, u32(0));
    var _S188 : vec2<f32> = vec2<f32>(d_3.coefp_0);
    var yb_3 : vec2<f32> = xp_3 * _S188;
    var _S189 : vec2<f32> = vec2<f32>(0.0f);
    var xp_m_1 : vec2<f32>;
    if(quantised_1)
    {
        xp_m_1 = Column_mask_0(line_1, u32(0));
    }
    else
    {
        xp_m_1 = _S189;
    }
    var yb_m_2 : vec2<f32> = xp_m_1 * _S188;
    var xp_4 : vec2<f32> = xp_3;
    var yp_2 : vec2<f32> = yb_3;
    var yb_4 : vec2<f32> = yb_3;
    var yp_m_1 : vec2<f32> = yb_m_2;
    var yb_m_3 : vec2<f32> = yb_m_2;
    var i_10 : u32 = u32(0);
    loop
    {
        if((i_10 < count_3))
        {
        }
        else
        {
            break;
        }
        var xc_3 : vec2<f32> = Column_guide_0(line_1, i_10);
        var yc_2 : vec2<f32> = causal_0(d_3, xc_3, xp_4, yp_2, yb_4);
        Column_store_guide_0(line_1, i_10, yc_2);
        if(quantised_1)
        {
            var xc_m_1 : vec2<f32> = Column_mask_0(line_1, i_10);
            var yc_m_2 : vec2<f32> = causal_0(d_3, xc_m_1, xp_m_1, yp_m_1, yb_m_3);
            var _S190 : vec2<f32> = yp_m_1;
            xp_m_1 = xc_m_1;
            yp_m_1 = yc_m_2;
            yb_m_3 = _S190;
        }
        var _S191 : u32 = i_10 + u32(1);
        xp_4 = xc_3;
        yb_4 = yp_2;
        yp_2 = yc_2;
        i_10 = _S191;
    }
    var _S192 : u32 = count_3 - u32(1);
    var xn_3 : vec2<f32> = Column_guide_0(line_1, _S192);
    var _S193 : vec2<f32> = vec2<f32>(d_3.coefn_0);
    var yn_3 : vec2<f32> = xn_3 * _S193;
    var xn_m_1 : vec2<f32>;
    if(quantised_1)
    {
        xn_m_1 = Column_mask_0(line_1, _S192);
    }
    else
    {
        xn_m_1 = _S189;
    }
    var yn_m_2 : vec2<f32> = xn_m_1 * _S193;
    var xn_4 : vec2<f32> = xn_3;
    var xa_2 : vec2<f32> = xn_3;
    var yn_4 : vec2<f32> = yn_3;
    var ya_2 : vec2<f32> = yn_3;
    var xa_m_1 : vec2<f32> = xn_m_1;
    var yn_m_3 : vec2<f32> = yn_m_2;
    var ya_m_1 : vec2<f32> = yn_m_2;
    i_10 = count_3;
    loop
    {
        if((i_10 > u32(0)))
        {
        }
        else
        {
            break;
        }
        var _S194 : u32 = i_10 - u32(1);
        var xc_4 : vec2<f32> = Column_guide_0(line_1, _S194);
        var yc_3 : vec2<f32> = anticausal_0(d_3, xn_4, xa_2, yn_4, ya_2);
        var guide_4 : vec2<f32> = Column_add_guide_0(line_1, _S194, yc_3);
        if(quantised_1)
        {
            var yc_m_3 : vec2<f32> = anticausal_0(d_3, xn_m_1, xa_m_1, yn_m_3, ya_m_1);
            var _S195 : vec2<f32> = xn_m_1;
            var _S196 : vec2<f32> = yn_m_3;
            xn_m_1 = Column_mask_0(line_1, _S194);
            xa_m_1 = _S195;
            yn_m_3 = yc_m_3;
            ya_m_1 = _S196;
        }
        xa_2 = xn_4;
        xn_4 = xc_4;
        ya_2 = yn_4;
        yn_4 = yc_3;
        i_10 = _S194;
    }
    return;
}

fn Ranges_low_0( k_6 : u32) -> vec4<f32>
{
    return partials_1[u32(2) * k_6];
}

fn Ranges_high_0( k_7 : u32) -> vec4<f32>
{
    return partials_1[u32(2) * k_7 + u32(1)];
}

var<workgroup> shared_low_0 : array<vec4<f32>, i32(256)>;

var<workgroup> shared_high_0 : array<vec4<f32>, i32(256)>;

fn reduce_range_0( low_2 : vec4<f32>,  high_2 : vec4<f32>,  t_6 : u32)
{
    shared_low_0[t_6] = low_2;
    shared_high_0[t_6] = high_2;
    workgroupBarrier();
    var stride_0 : u32 = u32(128);
    loop
    {
        if((stride_0 > u32(0)))
        {
        }
        else
        {
            break;
        }
        if((t_6 < stride_0))
        {
            var _S197 : u32 = t_6 + stride_0;
            shared_low_0[t_6] = min(shared_low_0[t_6], shared_low_0[_S197]);
            shared_high_0[t_6] = max(shared_high_0[t_6], shared_high_0[_S197]);
        }
        workgroupBarrier();
        stride_0 = stride_0 / u32(2);
    }
    return;
}

fn Ranges_write_ranges_0( guide_5 : vec4<f32>,  mask_0 : vec4<f32>)
{
    ranges_0[i32(0)] = guide_5;
    ranges_0[i32(1)] = mask_0;
    return;
}

fn eigf_combine_ranges_0( partials_2 : u32,  t_7 : u32)
{
    var _S198 : vec4<f32> = vec4<f32>(-3.4028234663852886e+38f);
    var low_3 : vec4<f32> = vec4<f32>(3.4028234663852886e+38f);
    var high_3 : vec4<f32> = _S198;
    var k_8 : u32 = t_7;
    loop
    {
        if((k_8 < partials_2))
        {
        }
        else
        {
            break;
        }
        var _S199 : vec4<f32> = min(low_3, Ranges_low_0(k_8));
        var _S200 : vec4<f32> = max(high_3, Ranges_high_0(k_8));
        var k_9 : u32 = k_8 + u32(256);
        low_3 = _S199;
        high_3 = _S200;
        k_8 = k_9;
    }
    reduce_range_0(low_3, high_3, t_7);
    if(t_7 == u32(0))
    {
        var lowest_0 : vec3<f32> = shared_low_0[i32(0)].xyz;
        var highest_0 : vec3<f32> = shared_high_0[i32(0)].xyz;
        var _S201 : vec2<f32> = vec2<f32>(1.0e+07f);
        var _S202 : f32 = lowest_0.x;
        var _S203 : vec2<f32> = vec2<f32>(0.0f);
        var _S204 : f32 = highest_0.x;
        Ranges_write_ranges_0(vec4<f32>(min(_S201, vec2<f32>(_S202, _S202 * _S202)), max(_S203, vec2<f32>(_S204, _S204 * _S204))), vec4<f32>(min(_S201, lowest_0.yz), max(_S203, highest_0.yz)));
    }
    return;
}

fn downsampled_1( i_11 : u32,  g_1 : ptr<function, GuideParams_std140_0>) -> f32
{
    var _S205 : u32 = (*g_1).samples_width_0;
    var _S206 : u32 = i_11 % (*g_1).samples_width_0;
    var _S207 : u32 = i_11 / _S205;
    var t_8 : Taps_0 = bilinear_0(vec2<u32>(_S206, _S207), vec2<u32>((*g_1).grid_width_0, (*g_1).grid_height_0), vec2<u32>(_S205, (*g_1).samples_height_0));
    var _S208 : u32 = t_8.y_prev_0 * (*g_1).grid_width_0;
    var _S209 : u32 = t_8.y_next_0 * (*g_1).grid_width_0;
    return interpolate_0(t_8, cells_0[_S208 + t_8.x_prev_0], cells_0[_S208 + t_8.x_next_0], cells_0[_S209 + t_8.x_prev_0], cells_0[_S209 + t_8.x_next_0]);
}

fn Ranges_channels_0( i_12 : u32) -> vec3<f32>
{
    var _S210 : GuideParams_std140_0 = params_0.guide_0;
    var _S211 : f32 = downsampled_1(i_12, &(_S210));
    return vec3<f32>(_S211, _S211, _S211 * _S211);
}

fn Ranges_write_partial_0( k_10 : u32,  low_4 : vec4<f32>,  high_4 : vec4<f32>)
{
    var _S212 : u32 = u32(2) * k_10;
    partials_1[_S212] = low_4;
    partials_1[_S212 + u32(1)] = high_4;
    return;
}

fn eigf_partial_ranges_0( at_4 : vec2<u32>,  grid_0 : vec2<u32>,  t_9 : u32,  index_0 : u32)
{
    var _S213 : vec4<f32> = vec4<f32>(3.4028234663852886e+38f);
    var _S214 : vec4<f32> = vec4<f32>(-3.4028234663852886e+38f);
    var _S215 : u32 = at_4.x;
    var _S216 : u32 = grid_0.x;
    var _S217 : bool;
    if((_S215 < _S216))
    {
        _S217 = ((at_4.y) < (grid_0.y));
    }
    else
    {
        _S217 = false;
    }
    var low_5 : vec4<f32>;
    var high_5 : vec4<f32>;
    if(_S217)
    {
        var _S218 : vec3<f32> = Ranges_channels_0(at_4.y * _S216 + _S215);
        var _S219 : vec4<f32> = vec4<f32>(_S218, 0.0f);
        low_5 = _S219;
        high_5 = _S219;
    }
    else
    {
        low_5 = _S213;
        high_5 = _S214;
    }
    reduce_range_0(low_5, high_5, t_9);
    if(t_9 == u32(0))
    {
        Ranges_write_partial_0(index_0, shared_low_0[i32(0)], shared_high_0[i32(0)]);
    }
    return;
}

fn _d_clamp_1( dpx_6 : DiffPair_float_0,  dpMin_1 : DiffPair_float_0,  dpMax_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S220 : f32 = clamp(dpx_6.primal_0, dpMin_1.primal_0, dpMax_1.primal_0);
    var _S221 : bool;
    if(((dpx_6.primal_0) >= (dpMin_1.primal_0)))
    {
        _S221 = ((dpx_6.primal_0) <= (dpMax_1.primal_0));
    }
    else
    {
        _S221 = false;
    }
    var _S222 : f32;
    if(_S221)
    {
        _S222 = dpx_6.differential_0;
    }
    else
    {
        if(((dpx_6.primal_0) < (dpMin_1.primal_0)))
        {
            _S222 = dpMin_1.differential_0;
        }
        else
        {
            _S222 = dpMax_1.differential_0;
        }
    }
    var _S223 : DiffPair_float_0 = DiffPair_float_0( _S220, _S222 );
    return _S223;
}

fn _d_dot_1( dpx_7 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpy_1 : DiffPair_vectorx3Cfloatx2C3x3E_0) -> DiffPair_float_0
{
    var _S224 : DiffPair_float_0 = DiffPair_float_0( dpx_7.primal_0[i32(0)] * dpy_1.primal_0[i32(0)] + dpx_7.primal_0[i32(1)] * dpy_1.primal_0[i32(1)] + dpx_7.primal_0[i32(2)] * dpy_1.primal_0[i32(2)], dpx_7.primal_0[i32(0)] * dpy_1.differential_0[i32(0)] + dpy_1.primal_0[i32(0)] * dpx_7.differential_0[i32(0)] + dpx_7.primal_0[i32(1)] * dpy_1.differential_0[i32(1)] + dpy_1.primal_0[i32(1)] * dpx_7.differential_0[i32(1)] + dpx_7.primal_0[i32(2)] * dpy_1.differential_0[i32(2)] + dpy_1.primal_0[i32(2)] * dpx_7.differential_0[i32(2)] );
    return _S224;
}

fn _d_max_0( dpx_8 : DiffPair_float_0,  dpy_2 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S225 : f32 = max(dpx_8.primal_0, dpy_2.primal_0);
    var _S226 : f32;
    if(((dpx_8.primal_0) > (dpy_2.primal_0)))
    {
        _S226 = dpx_8.differential_0;
    }
    else
    {
        if(((dpx_8.primal_0) < (dpy_2.primal_0)))
        {
            _S226 = dpy_2.differential_0;
        }
        else
        {
            _S226 = 0.5f * (dpx_8.differential_0 + dpy_2.differential_0);
        }
    }
    var _S227 : DiffPair_float_0 = DiffPair_float_0( _S225, _S226 );
    return _S227;
}

fn _d_min_0( dpx_9 : DiffPair_float_0,  dpy_3 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S228 : f32 = min(dpx_9.primal_0, dpy_3.primal_0);
    var _S229 : f32;
    if(((dpx_9.primal_0) < (dpy_3.primal_0)))
    {
        _S229 = dpx_9.differential_0;
    }
    else
    {
        if(((dpx_9.primal_0) > (dpy_3.primal_0)))
        {
            _S229 = dpy_3.differential_0;
        }
        else
        {
            _S229 = 0.5f * (dpx_9.differential_0 + dpy_3.differential_0);
        }
    }
    var _S230 : DiffPair_float_0 = DiffPair_float_0( _S228, _S229 );
    return _S230;
}

fn floored_0( y_3 : f32,  g_2 : ptr<function, GuideParams_std140_0>) -> f32
{
    return clamp(y_3, (*g_2).floor_0, (*g_2).limit_0);
}

@compute
@workgroup_size(16, 16, 1)
fn grid(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S231 : GuideParams_std140_0 = params_0.guide_0;
    var _S232 : u32 = id_1.x;
    var _S233 : u32 = _S231.grid_width_0;
    var _S234 : bool;
    if((_S232 >= (_S231.grid_width_0)))
    {
        _S234 = true;
    }
    else
    {
        _S234 = ((id_1.y) >= (_S231.grid_height_0));
    }
    if(_S234)
    {
        return;
    }
    var sx_0 : f32 = f32(_S231.width_1) / f32(_S233);
    var sy_0 : f32 = f32(_S231.height_1) / f32(_S231.grid_height_0);
    var x0_0 : f32 = f32(_S232) * sx_0;
    var x1_0 : f32 = f32(_S232 + u32(1)) * sx_0;
    var _S235 : u32 = id_1.y;
    var y0_0 : f32 = f32(_S235) * sy_0;
    var y1_0 : f32 = f32(_S235 + u32(1)) * sy_0;
    var px0_0 : u32 = u32(floor(x0_0));
    var _S236 : u32 = min(u32(ceil(x1_0)), _S231.width_1);
    var py0_0 : u32 = u32(floor(y0_0));
    var _S237 : u32 = min(u32(ceil(y1_0)), _S231.height_1);
    var _S238 : u32 = params_0.pass_0.origin_x_0;
    var _S239 : u32 = params_0.pass_0.origin_y_0;
    if((px0_0 < (params_0.pass_0.origin_x_0)))
    {
        _S234 = true;
    }
    else
    {
        _S234 = (py0_0 < _S239);
    }
    if(_S234)
    {
        _S234 = true;
    }
    else
    {
        _S234 = (_S236 > (_S238 + _S231.input_width_0));
    }
    if(_S234)
    {
        _S234 = true;
    }
    else
    {
        _S234 = (_S237 > (_S239 + _S231.input_height_0));
    }
    if(_S234)
    {
        return;
    }
    var py_0 : u32 = py0_0;
    var sum_6 : f32 = 0.0f;
    var weight_0 : f32 = 0.0f;
    loop
    {
        if((py_0 < _S237))
        {
        }
        else
        {
            break;
        }
        var _S240 : u32 = py_0 + u32(1);
        var _S241 : f32 = min(y1_0, f32(_S240)) - max(y0_0, f32(py_0));
        var px_0 : u32 = px0_0;
        loop
        {
            if((px_0 < _S236))
            {
            }
            else
            {
                break;
            }
            var _S242 : u32 = px_0 + u32(1);
            var w_0 : f32 = (min(x1_0, f32(_S242)) - max(x0_0, f32(px_0))) * _S241;
            var _S243 : f32 = floored_0(dot(input_0[(py_0 - _S239) * _S231.input_width_0 + px_0 - _S238].xyz, _S231.luminance_0.xyz), &(_S231));
            var sum_7 : f32 = sum_6 + w_0 * _S243;
            var weight_1 : f32 = weight_0 + w_0;
            px_0 = _S242;
            sum_6 = sum_7;
            weight_0 = weight_1;
        }
        py_0 = _S240;
    }
    var _S244 : f32 = floored_0(sum_6 / weight_0, &(_S231));
    cells_0[_S235 * _S233 + _S232] = _S244;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_range_partial(@builtin(global_invocation_id) id_2 : vec3<u32>, @builtin(workgroup_id) group_0 : vec3<u32>, @builtin(local_invocation_index) t_10 : u32)
{
    eigf_partial_ranges_0(id_2.xy, vec2<u32>(params_0.guide_0.samples_width_0, params_0.guide_0.samples_height_0), t_10, group_0.y * params_0.guide_0.partials_across_0 + group_0.x);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_range(@builtin(local_invocation_index) t_11 : u32)
{
    eigf_combine_ranges_0(params_0.guide_0.partials_0, t_11);
    return;
}

fn Column_x24init_0( column_1 : u32,  range_2 : vec4<f32>) -> Column_0
{
    var _S245 : Column_0;
    _S245.column_0 = column_1;
    _S245.range_1 = range_2;
    return _S245;
}

fn deriche_0( g_3 : ptr<function, GuideParams_std140_0>) -> Deriche_0
{
    var d_4 : Deriche_0;
    d_4.a0_0 = (*g_3).a_0.x;
    d_4.a1_0 = (*g_3).a_0.y;
    d_4.a2_0 = (*g_3).a_0.z;
    d_4.a3_0 = (*g_3).a_0.w;
    d_4.b1_0 = (*g_3).b_0.x;
    d_4.b2_0 = (*g_3).b_0.y;
    d_4.coefp_0 = (*g_3).b_0.z;
    d_4.coefn_0 = (*g_3).b_0.w;
    return d_4;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_columns(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S246 : GuideParams_std140_0 = params_0.guide_0;
    var column_2 : u32 = id_3.y * u32(16) + id_3.x;
    if((column_2 >= (_S246.samples_width_0)))
    {
        return;
    }
    var line_2 : Column_0 = Column_x24init_0(column_2, ranges_0[i32(0)]);
    var _S247 : Deriche_0 = deriche_0(&(_S246));
    eigf_blur_line_1(line_2, _S247, _S246.samples_height_0, false);
    return;
}

fn Row_x24init_0( start_1 : u32,  range_3 : vec4<f32>) -> Row_0
{
    var _S248 : Row_0;
    _S248.start_0 = start_1;
    _S248.range_0 = range_3;
    return _S248;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_rows(@builtin(global_invocation_id) id_4 : vec3<u32>)
{
    var _S249 : GuideParams_std140_0 = params_0.guide_0;
    var row_0 : u32 = id_4.y * u32(16) + id_4.x;
    if((row_0 >= (_S249.samples_height_0)))
    {
        return;
    }
    var _S250 : u32 = _S249.samples_width_0;
    var line_3 : Row_0 = Row_x24init_0(row_0 * _S249.samples_width_0, ranges_0[i32(0)]);
    var _S251 : Deriche_0 = deriche_0(&(_S249));
    eigf_blur_line_0(line_3, _S251, _S250, false);
    return;
}

fn interpolate2_0( t_12 : Taps_0,  nw_1 : vec2<f32>,  ne_1 : vec2<f32>,  sw_1 : vec2<f32>,  se_1 : vec2<f32>) -> vec2<f32>
{
    var _S252 : vec2<f32> = vec2<f32>(t_12.dx_next_0);
    var _S253 : vec2<f32> = vec2<f32>(t_12.dx_prev_0);
    return vec2<f32>(t_12.dy_prev_0) * (sw_1 * _S252 + se_1 * _S253) + vec2<f32>(t_12.dy_next_0) * (nw_1 * _S252 + ne_1 * _S253);
}

fn eigf_no_mask_0( image_0 : f32,  avg_g_0 : f32,  var_g_0 : f32,  feathering_1 : f32) -> f32
{
    var normalized_var_guide_0 : f32 = var_g_0 / max(avg_g_0 * image_0, 9.99999997475242708e-07f);
    var a_3 : f32 = normalized_var_guide_0 / (normalized_var_guide_0 + feathering_1);
    return image_0 * a_3 + (avg_g_0 - a_3 * avg_g_0);
}

fn blend_0( image_1 : f32,  mapped_0 : f32,  geomean_0 : bool) -> f32
{
    var _S254 : f32 = max(mapped_0, 1.52587890625e-05f);
    var _S255 : f32;
    if(geomean_0)
    {
        _S255 = sqrt(image_1 * _S254);
    }
    else
    {
        _S255 = _S254;
    }
    return _S255;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_blend(@builtin(global_invocation_id) id_5 : vec3<u32>)
{
    var g_4 : GuideParams_std140_0 = params_0.guide_0;
    var _S256 : u32 = id_5.x;
    var _S257 : bool;
    if((_S256 >= (params_0.guide_0.grid_width_0)))
    {
        _S257 = true;
    }
    else
    {
        _S257 = ((id_5.y) >= (g_4.grid_height_0));
    }
    if(_S257)
    {
        return;
    }
    var t_13 : Taps_0 = bilinear_0(id_5.xy, vec2<u32>(g_4.samples_width_0, g_4.samples_height_0), vec2<u32>(g_4.grid_width_0, g_4.grid_height_0));
    var _S258 : u32 = t_13.y_prev_0 * g_4.samples_width_0;
    var _S259 : u32 = t_13.y_next_0 * g_4.samples_width_0;
    var s_1 : vec2<f32> = interpolate2_0(t_13, statistics_0[_S258 + t_13.x_prev_0], statistics_0[_S258 + t_13.x_next_0], statistics_0[_S259 + t_13.x_prev_0], statistics_0[_S259 + t_13.x_next_0]);
    var i_13 : u32 = id_5.y * g_4.grid_width_0 + _S256;
    guide_1[i_13] = blend_0(cells_0[i_13], eigf_no_mask_0(cells_0[i_13], s_1.x, s_1.y, g_4.feathering_0), false);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn select_begin(@builtin(local_invocation_index) t_14 : u32)
{
    select_start_0(params_0.guide_0.rank_0, t_14);
    return;
}

fn Cells_x24init_0( width_3 : u32) -> Cells_0
{
    var _S260 : Cells_0;
    _S260.width_2 = width_3;
    return _S260;
}

@compute
@workgroup_size(16, 16, 1)
fn select_count(@builtin(global_invocation_id) id_6 : vec3<u32>, @builtin(local_invocation_index) t_15 : u32)
{
    count_digit_0(Cells_x24init_0(params_0.guide_0.grid_width_0), params_0.guide_0.digit_0, id_6.xy, vec2<u32>(params_0.guide_0.grid_width_0, params_0.guide_0.grid_height_0), t_15);
    return;
}

fn from_order_key_0( key_1 : u32) -> f32
{
    var _S261 : u32;
    if(((key_1 & (u32(2147483648)))) != u32(0))
    {
        _S261 = (key_1 & (u32(2147483647)));
    }
    else
    {
        _S261 = ~key_1;
    }
    return (bitcast<f32>((_S261)));
}

@compute
@workgroup_size(16, 16, 1)
fn select_scan(@builtin(local_invocation_index) t_16 : u32)
{
    var g_5 : GuideParams_std140_0 = params_0.guide_0;
    var prefix_2 : u32;
    var rank_4 : u32;
    var _S262 : bool = scan_digit_0(params_0.guide_0.digit_0, t_16, &(prefix_2), &(rank_4));
    var _S263 : bool;
    if(_S262)
    {
        _S263 = (g_5.digit_0) == u32(2);
    }
    else
    {
        _S263 = false;
    }
    if(_S263)
    {
        state_0[u32(4) + g_5.anchor_0] = (bitcast<u32>((from_order_key_0(prefix_2))));
    }
    return;
}

fn place_0( id_7 : vec3<u32>) -> vec2<u32>
{
    return vec2<u32>(params_0.pass_0.origin_x_0 + id_7.x, params_0.pass_0.origin_y_0 + id_7.y);
}

fn guide_at_0( at_5 : vec2<u32>,  g_6 : ptr<function, GuideParams_std140_0>) -> Guide_0
{
    var t_17 : Taps_0 = bilinear_0(at_5, vec2<u32>((*g_6).grid_width_0, (*g_6).grid_height_0), vec2<u32>((*g_6).width_1, (*g_6).height_1));
    var _S264 : u32 = t_17.y_prev_0 * (*g_6).grid_width_0;
    var _S265 : u32 = t_17.y_next_0 * (*g_6).grid_width_0;
    var at_pixel_0 : Guide_0;
    var _S266 : f32 = floored_0(interpolate_0(t_17, guide_1[_S264 + t_17.x_prev_0], guide_1[_S264 + t_17.x_next_0], guide_1[_S265 + t_17.x_prev_0], guide_1[_S265 + t_17.x_next_0]), &((*g_6)));
    at_pixel_0.guide_2 = log2(_S266);
    at_pixel_0.median_0 = log2((bitcast<f32>((state_0[u32(4)]))));
    at_pixel_0.top_0 = log2((bitcast<f32>((state_0[u32(5)]))));
    at_pixel_0.floor_1 = log2((bitcast<f32>((state_0[u32(6)]))));
    return at_pixel_0;
}

fn ramp_0( u_0 : f32,  e_1 : f32) -> f32
{
    var _S267 : f32 = 1.0f - e_1;
    var k_11 : f32 = 1.0f / _S267;
    if((u_0 <= 0.0f))
    {
        return 0.0f;
    }
    if((u_0 >= 1.0f))
    {
        return 1.0f;
    }
    if((u_0 < e_1))
    {
        return k_11 * u_0 * u_0 / (2.0f * e_1);
    }
    if((u_0 > _S267))
    {
        var _S268 : f32 = 1.0f - u_0;
        return 1.0f - k_11 * _S268 * _S268 / (2.0f * e_1);
    }
    return k_11 * (u_0 - 0.5f * e_1);
}

fn s_fwd_ramp_0( dpu_0 : DiffPair_float_0,  e_2 : f32) -> DiffPair_float_0
{
    var _S269 : f32 = 1.0f - e_2;
    var k_12 : f32 = 1.0f / _S269;
    if(((dpu_0.primal_0) <= 0.0f))
    {
        var _S270 : DiffPair_float_0 = DiffPair_float_0( 0.0f, 0.0f );
        return _S270;
    }
    if(((dpu_0.primal_0) >= 1.0f))
    {
        var _S271 : DiffPair_float_0 = DiffPair_float_0( 1.0f, 0.0f );
        return _S271;
    }
    if(((dpu_0.primal_0) < e_2))
    {
        var _S272 : f32 = k_12 * dpu_0.primal_0;
        var _S273 : f32 = 2.0f * e_2;
        var _S274 : DiffPair_float_0 = DiffPair_float_0( _S272 * dpu_0.primal_0 / _S273, (dpu_0.differential_0 * k_12 * dpu_0.primal_0 + dpu_0.differential_0 * _S272) / _S273 );
        return _S274;
    }
    if(((dpu_0.primal_0) > _S269))
    {
        var _S275 : f32 = 1.0f - dpu_0.primal_0;
        var _S276 : f32 = 0.0f - dpu_0.differential_0;
        var _S277 : f32 = k_12 * _S275;
        var _S278 : f32 = 2.0f * e_2;
        var _S279 : DiffPair_float_0 = DiffPair_float_0( 1.0f - _S277 * _S275 / _S278, 0.0f - (_S276 * k_12 * _S275 + _S276 * _S277) / _S278 );
        return _S279;
    }
    var _S280 : DiffPair_float_0 = DiffPair_float_0( k_12 * (dpu_0.primal_0 - 0.5f * e_2), dpu_0.differential_0 * k_12 );
    return _S280;
}

fn gain_0( s_2 : f32) -> f32
{
    if(s_2 == 0.0f)
    {
        return 1.0f + s_2 * 0.69314718246459961f;
    }
    return exp2(s_2);
}

fn s_fwd_gain_0( dps_0 : DiffPair_float_0) -> DiffPair_float_0
{
    if((dps_0.primal_0) == 0.0f)
    {
        var _S281 : DiffPair_float_0 = DiffPair_float_0( 1.0f + dps_0.primal_0 * 0.69314718246459961f, dps_0.differential_0 * 0.69314718246459961f );
        return _S281;
    }
    var _S282 : DiffPair_float_0 = DiffPair_float_0( dps_0.primal_0, dps_0.differential_0 );
    var _S283 : DiffPair_float_0 = _d_exp2_1(_S282);
    var _S284 : DiffPair_float_0 = DiffPair_float_0( _S283.primal_0, _S283.differential_0 );
    return _S284;
}

fn tones_0( rgb_0 : vec3<f32>,  p_0 : ptr<function, Shifts_std140_0>,  at_6 : Guide_0,  r_0 : ptr<function, Ramps_std140_0>,  g_7 : ptr<function, GuideParams_std140_0>) -> vec3<f32>
{
    var y_4 : f32 = log2(clamp(dot(rgb_0, (*g_7).luminance_0.xyz), (*g_7).floor_0, (*g_7).limit_0));
    var _S285 : f32 = (*r_0).widths_0.y;
    var _S286 : f32 = (*r_0).widths_0.z;
    var _S287 : f32 = (*r_0).widths_0.w;
    return rgb_0 * vec3<f32>(gain_0((*p_0).highlights_0 * ramp_0((at_6.guide_2 - at_6.median_0) / (*r_0).widths_0.x, (*r_0).ease_0) + (*p_0).shadows_0 * (1.0f - ramp_0((at_6.guide_2 - (at_6.median_0 + (*r_0).shadows_end_0 - _S285)) / _S285, (*r_0).ease_0)) + (*p_0).whites_0 * ramp_0((y_4 - (max(at_6.top_0, at_6.median_0 + (*r_0).gap_0 + _S286) - _S286)) / _S286, (*r_0).ease_0) + (*p_0).blacks_0 * (1.0f - ramp_0((y_4 - min(at_6.floor_1, at_6.median_0 - (*r_0).gap_0 - _S287)) / _S287, (*r_0).ease_0))));
}

fn s_fwd_tones_0( dprgb_0 : DiffPair_vectorx3Cfloatx2C3x3E_0,  dpp_0 : DiffPair_Shifts_0,  at_7 : Guide_0,  r_1 : ptr<function, Ramps_std140_0>,  g_8 : ptr<function, GuideParams_std140_0>) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S288 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( dprgb_0.primal_0, dprgb_0.differential_0 );
    var _S289 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( (*g_8).luminance_0.xyz, vec3<f32>(0.0f) );
    var _S290 : DiffPair_float_0 = _d_dot_1(_S288, _S289);
    var _S291 : DiffPair_float_0 = DiffPair_float_0( _S290.primal_0, _S290.differential_0 );
    var _S292 : DiffPair_float_0 = DiffPair_float_0( (*g_8).floor_0, 0.0f );
    var _S293 : DiffPair_float_0 = DiffPair_float_0( (*g_8).limit_0, 0.0f );
    var _S294 : DiffPair_float_0 = _d_clamp_1(_S291, _S292, _S293);
    var _S295 : DiffPair_float_0 = DiffPair_float_0( _S294.primal_0, _S294.differential_0 );
    var _S296 : DiffPair_float_0 = _d_log2_1(_S295);
    var _S297 : DiffPair_float_0 = DiffPair_float_0( (at_7.guide_2 - at_7.median_0) / (*r_1).widths_0.x, 0.0f );
    var _S298 : DiffPair_float_0 = s_fwd_ramp_0(_S297, (*r_1).ease_0);
    var _S299 : f32 = (*r_1).widths_0.y;
    var _S300 : DiffPair_float_0 = DiffPair_float_0( (at_7.guide_2 - (at_7.median_0 + (*r_1).shadows_end_0 - _S299)) / _S299, 0.0f );
    var _S301 : DiffPair_float_0 = s_fwd_ramp_0(_S300, (*r_1).ease_0);
    var shadows_2 : f32 = 1.0f - _S301.primal_0;
    var _S302 : f32 = (*r_1).widths_0.z;
    var _S303 : DiffPair_float_0 = DiffPair_float_0( at_7.top_0, 0.0f );
    var _S304 : DiffPair_float_0 = DiffPair_float_0( at_7.median_0 + (*r_1).gap_0 + _S302, 0.0f );
    var _S305 : DiffPair_float_0 = _d_max_0(_S303, _S304);
    var _S306 : DiffPair_float_0 = DiffPair_float_0( (_S296.primal_0 - (_S305.primal_0 - _S302)) / _S302, (_S296.differential_0 - _S305.differential_0) / _S302 );
    var _S307 : DiffPair_float_0 = s_fwd_ramp_0(_S306, (*r_1).ease_0);
    var _S308 : f32 = (*r_1).widths_0.w;
    var _S309 : DiffPair_float_0 = DiffPair_float_0( at_7.floor_1, 0.0f );
    var _S310 : DiffPair_float_0 = DiffPair_float_0( at_7.median_0 - (*r_1).gap_0 - _S308, 0.0f );
    var _S311 : DiffPair_float_0 = _d_min_0(_S309, _S310);
    var _S312 : DiffPair_float_0 = DiffPair_float_0( (_S296.primal_0 - _S311.primal_0) / _S308, (_S296.differential_0 - _S311.differential_0) / _S308 );
    var _S313 : DiffPair_float_0 = s_fwd_ramp_0(_S312, (*r_1).ease_0);
    var blacks_2 : f32 = 1.0f - _S313.primal_0;
    var _S314 : DiffPair_float_0 = DiffPair_float_0( dpp_0.primal_0.highlights_0 * _S298.primal_0 + dpp_0.primal_0.shadows_0 * shadows_2 + dpp_0.primal_0.whites_0 * _S307.primal_0 + dpp_0.primal_0.blacks_0 * blacks_2, dpp_0.differential_0.highlights_0 * _S298.primal_0 + _S298.differential_0 * dpp_0.primal_0.highlights_0 + (dpp_0.differential_0.shadows_0 * shadows_2 + (0.0f - _S301.differential_0) * dpp_0.primal_0.shadows_0) + (dpp_0.differential_0.whites_0 * _S307.primal_0 + _S307.differential_0 * dpp_0.primal_0.whites_0) + (dpp_0.differential_0.blacks_0 * blacks_2 + (0.0f - _S313.differential_0) * dpp_0.primal_0.blacks_0) );
    var _S315 : DiffPair_float_0 = s_fwd_gain_0(_S314);
    var _S316 : vec3<f32> = vec3<f32>(_S315.primal_0);
    var _S317 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( dprgb_0.primal_0 * _S316, dprgb_0.differential_0 * _S316 + vec3<f32>(_S315.differential_0) * dprgb_0.primal_0 );
    return _S317;
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_8 : vec3<u32>)
{
    var _S318 : u32 = id_8.x;
    var _S319 : bool;
    if((_S318 >= (params_0.pass_0.width_0)))
    {
        _S319 = true;
    }
    else
    {
        _S319 = ((id_8.y) >= (params_0.pass_0.height_0));
    }
    if(_S319)
    {
        return;
    }
    var i_14 : u32 = id_8.y * params_0.pass_0.width_0 + _S318;
    var _S320 : GuideParams_std140_0 = params_0.guide_0;
    var _S321 : Guide_0 = guide_at_0(place_0(id_8), &(_S320));
    var pixel_0 : vec4<f32> = input_0[i_14];
    var rgb_1 : vec3<f32> = pixel_0.xyz;
    var k_13 : u32 = u32(0);
    loop
    {
        if((k_13 < (params_0.pass_0.repeat_0)))
        {
        }
        else
        {
            break;
        }
        var _S322 : Shifts_std140_0 = params_0.shifts_0;
        var _S323 : Ramps_std140_0 = params_0.ramps_0;
        var _S324 : vec3<f32> = tones_0(rgb_1, &(_S322), _S321, &(_S323), &(_S320));
        var _S325 : u32 = k_13 + u32(1);
        rgb_1 = _S324;
        k_13 = _S325;
    }
    output_0[i_14] = vec4<f32>(rgb_1, pixel_0.w);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn tones_backward(@builtin(global_invocation_id) id_9 : vec3<u32>)
{
    var _S326 : u32 = id_9.x;
    var _S327 : bool;
    if((_S326 >= (params_0.pass_0.width_0)))
    {
        _S327 = true;
    }
    else
    {
        _S327 = ((id_9.y) >= (params_0.pass_0.height_0));
    }
    if(_S327)
    {
        return;
    }
    var i_15 : u32 = id_9.y * params_0.pass_0.width_0 + _S326;
    var _S328 : GuideParams_std140_0 = params_0.guide_0;
    var _S329 : Guide_0 = guide_at_0(place_0(id_9), &(_S328));
    var _S330 : vec3<f32> = vec3<f32>(0.0f);
    var rgb_2 : DiffPair_vectorx3Cfloatx2C3x3E_0;
    rgb_2.primal_0 = input_0[i_15].xyz;
    rgb_2.differential_0 = _S330;
    var _S331 : Shifts_0 = Shifts_0( params_0.shifts_0.highlights_0, params_0.shifts_0.shadows_0, params_0.shifts_0.whites_0, params_0.shifts_0.blacks_0 );
    var _S332 : Shifts_0 = Shifts_x24_syn_dzero_0();
    var p_1 : DiffPair_Shifts_0;
    p_1.primal_0 = _S331;
    p_1.differential_0 = _S332;
    var _S333 : Ramps_std140_0 = params_0.ramps_0;
    _S129(&(rgb_2), &(p_1), _S329, &(_S333), &(_S328), derivative_in_0[i_15].xyz);
    derivative_out_0[i_15] = vec4<f32>(p_1.differential_0.highlights_0, p_1.differential_0.shadows_0, p_1.differential_0.whites_0, p_1.differential_0.blacks_0);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn tones_forward_diff(@builtin(global_invocation_id) id_10 : vec3<u32>)
{
    var _S334 : u32 = id_10.x;
    var _S335 : bool;
    if((_S334 >= (params_0.pass_0.width_0)))
    {
        _S335 = true;
    }
    else
    {
        _S335 = ((id_10.y) >= (params_0.pass_0.height_0));
    }
    if(_S335)
    {
        return;
    }
    var i_16 : u32 = id_10.y * params_0.pass_0.width_0 + _S334;
    var _S336 : GuideParams_std140_0 = params_0.guide_0;
    var _S337 : Guide_0 = guide_at_0(place_0(id_10), &(_S336));
    var v_0 : vec4<f32> = derivative_in_0[i_16];
    var direction_0 : Shifts_0;
    direction_0.highlights_0 = v_0.x;
    direction_0.shadows_0 = v_0.y;
    direction_0.whites_0 = v_0.z;
    direction_0.blacks_0 = v_0.w;
    var _S338 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( input_0[i_16].xyz, vec3<f32>(0.0f) );
    var _S339 : Shifts_0 = Shifts_0( params_0.shifts_0.highlights_0, params_0.shifts_0.shadows_0, params_0.shifts_0.whites_0, params_0.shifts_0.blacks_0 );
    var _S340 : DiffPair_Shifts_0 = DiffPair_Shifts_0( _S339, direction_0 );
    var _S341 : Ramps_std140_0 = params_0.ramps_0;
    var _S342 : DiffPair_vectorx3Cfloatx2C3x3E_0 = s_fwd_tones_0(_S338, _S340, _S337, &(_S341), &(_S336));
    derivative_out_0[i_16] = vec4<f32>(_S342.differential_0, 0.0f);
    return;
}

