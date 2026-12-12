// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2018-2026  darktable developers (ported from src/iop/toneequal.c,
// src/common/luminance_mask.h and src/common/eigf.h)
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

// Generated from slang/toneequal.slang by tools/build-kernels.sh. Do not edit.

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

struct ToneEqualParams_std140_0
{
    @align(16) weights_low_0 : vec4<f32>,
    @align(16) weights_high_0 : vec4<f32>,
    @align(16) direction0_low_0 : vec4<f32>,
    @align(16) direction0_high_0 : vec4<f32>,
    @align(16) direction1_low_0 : vec4<f32>,
    @align(16) direction1_high_0 : vec4<f32>,
    @align(16) direction2_low_0 : vec4<f32>,
    @align(16) direction2_high_0 : vec4<f32>,
    @align(16) direction3_low_0 : vec4<f32>,
    @align(16) direction3_high_0 : vec4<f32>,
    @align(16) inverse_denominator_0 : f32,
    @align(4) zones_0 : u32,
    @align(8) pad1_0 : u32,
    @align(4) pad2_0 : u32,
};

struct MaskParams_std140_0
{
    @align(16) method_0 : u32,
    @align(4) filter_0 : u32,
    @align(8) iterations_0 : u32,
    @align(4) quantised_0 : u32,
    @align(16) exposure_boost_0 : f32,
    @align(4) fulcrum_0 : f32,
    @align(8) contrast_boost_0 : f32,
    @align(4) feathering_0 : f32,
    @align(16) quantization_0 : f32,
    @align(4) partials_across_0 : u32,
    @align(8) partials_0 : u32,
    @align(4) pad_0 : u32,
    @align(16) width_1 : u32,
    @align(4) height_1 : u32,
    @align(8) grid_width_0 : u32,
    @align(4) grid_height_0 : u32,
    @align(16) input_width_0 : u32,
    @align(4) input_height_0 : u32,
    @align(8) window_x_0 : u32,
    @align(4) window_y_0 : u32,
    @align(16) a_0 : vec4<f32>,
    @align(16) b_0 : vec4<f32>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) tone_equal_0 : ToneEqualParams_std140_0,
    @align(16) mask_0 : MaskParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(17) @group(0) var<storage, read_write> mask_1 : array<f32>;

@binding(15) @group(0) var<storage, read_write> statistics_guide_0 : array<vec2<f32>>;

@binding(16) @group(0) var<storage, read_write> statistics_mask_0 : array<vec2<f32>>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(10) @group(0) var<storage, read_write> samples_0 : array<vec2<f32>>;

@binding(12) @group(0) var<storage, read_write> ranges_0 : array<vec4<f32>>;

@binding(18) @group(0) var<storage, read_write> counts_0 : array<atomic<u32>>;

struct ReadoutPlace_std140_0
{
    @align(16) bounds_0 : vec4<u32>,
    @align(16) kind_0 : vec4<u32>,
};

struct _Array_std140_ReadoutPlace2_0
{
    @align(16) data_0 : array<ReadoutPlace_std140_0, i32(2)>,
};

struct ReadoutPlaces_std140_0
{
    @align(16) places_0 : _Array_std140_ReadoutPlace2_0,
};

@binding(19) @group(0) var<uniform> places_1 : ReadoutPlaces_std140_0;
@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

@binding(11) @group(0) var<storage, read_write> partials_1 : array<vec4<f32>>;

@binding(13) @group(0) var<storage, read_write> columns_guide_0 : array<vec2<f32>>;

@binding(14) @group(0) var<storage, read_write> columns_mask_0 : array<vec2<f32>>;

struct s_bwdCallableCtx_clamp_0
{
     _S1 : f32,
     _S2 : f32,
     _S3 : f32,
};

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn _d_clamp_0( dpx_0 : ptr<function, DiffPair_float_0>,  dpMin_0 : ptr<function, DiffPair_float_0>,  dpMax_0 : ptr<function, DiffPair_float_0>,  dOut_0 : f32)
{
    var _S4 : DiffPair_float_0 = (*dpx_0);
    var _S5 : bool;
    if((((*dpx_0).primal_0) >= ((*dpMin_0).primal_0)))
    {
        _S5 = (((*dpx_0).primal_0) <= ((*dpMax_0).primal_0));
    }
    else
    {
        _S5 = false;
    }
    var _S6 : f32;
    if(_S5)
    {
        _S6 = dOut_0;
    }
    else
    {
        _S6 = 0.0f;
    }
    (*dpx_0).primal_0 = _S4.primal_0;
    (*dpx_0).differential_0 = _S6;
    var _S7 : DiffPair_float_0 = (*dpMin_0);
    if(((_S4.primal_0) < ((*dpMin_0).primal_0)))
    {
        _S6 = dOut_0;
    }
    else
    {
        _S6 = 0.0f;
    }
    (*dpMin_0).primal_0 = _S7.primal_0;
    (*dpMin_0).differential_0 = _S6;
    var _S8 : DiffPair_float_0 = (*dpMax_0);
    if((((*dpx_0).primal_0) > ((*dpMax_0).primal_0)))
    {
        _S6 = dOut_0;
    }
    else
    {
        _S6 = 0.0f;
    }
    (*dpMax_0).primal_0 = _S8.primal_0;
    (*dpMax_0).differential_0 = _S6;
    return;
}

fn s_bwdProp_clamp_0( ctx_0 : s_bwdCallableCtx_clamp_0,  d_x_0 : ptr<function, f32>,  d_minBound_0 : ptr<function, f32>,  d_maxBound_0 : ptr<function, f32>,  d_out_0 : f32)
{
    var _S9 : DiffPair_float_0;
    _S9.primal_0 = ctx_0._S1;
    var _S10 : DiffPair_float_0;
    _S10.primal_0 = ctx_0._S2;
    var _S11 : DiffPair_float_0;
    _S11.primal_0 = ctx_0._S3;
    _d_clamp_0(&(_S9), &(_S10), &(_S11), d_out_0);
    (*d_x_0) = _S9.differential_0;
    (*d_minBound_0) = _S10.differential_0;
    (*d_maxBound_0) = _S11.differential_0;
    return;
}

struct Tuple_0
{
     value0_0 : f32,
};

fn s_apply_dot_0( x_0 : vec4<f32>,  y_0 : vec4<f32>) -> Tuple_0
{
    var _S12 : Tuple_0 = Tuple_0( dot(x_0, y_0) );
    return _S12;
}

struct s_bwdCallableCtx_dot_0
{
     _S13 : vec4<f32>,
     _S14 : vec4<f32>,
};

struct DiffPair_vectorx3Cfloatx2C4x3E_0
{
     primal_0 : vec4<f32>,
     differential_0 : vec4<f32>,
};

fn _d_dot_0( dpx_1 : ptr<function, DiffPair_vectorx3Cfloatx2C4x3E_0>,  dpy_0 : ptr<function, DiffPair_vectorx3Cfloatx2C4x3E_0>,  dOut_1 : f32)
{
    var x_d_result_0 : vec4<f32>;
    x_d_result_0[i32(0)] = (*dpy_0).primal_0[i32(0)] * dOut_1;
    var y_d_result_0 : vec4<f32>;
    y_d_result_0[i32(0)] = (*dpx_1).primal_0[i32(0)] * dOut_1;
    x_d_result_0[i32(1)] = (*dpy_0).primal_0[i32(1)] * dOut_1;
    y_d_result_0[i32(1)] = (*dpx_1).primal_0[i32(1)] * dOut_1;
    x_d_result_0[i32(2)] = (*dpy_0).primal_0[i32(2)] * dOut_1;
    y_d_result_0[i32(2)] = (*dpx_1).primal_0[i32(2)] * dOut_1;
    x_d_result_0[i32(3)] = (*dpy_0).primal_0[i32(3)] * dOut_1;
    y_d_result_0[i32(3)] = (*dpx_1).primal_0[i32(3)] * dOut_1;
    (*dpx_1).primal_0 = (*dpx_1).primal_0;
    (*dpx_1).differential_0 = x_d_result_0;
    (*dpy_0).primal_0 = (*dpy_0).primal_0;
    (*dpy_0).differential_0 = y_d_result_0;
    return;
}

fn s_bwdProp_dot_0( ctx_1 : s_bwdCallableCtx_dot_0,  d_x_1 : ptr<function, vec4<f32>>,  d_y_0 : ptr<function, vec4<f32>>,  d_out_1 : f32)
{
    var _S15 : DiffPair_vectorx3Cfloatx2C4x3E_0;
    _S15.primal_0 = ctx_1._S13;
    var _S16 : DiffPair_vectorx3Cfloatx2C4x3E_0;
    _S16.primal_0 = ctx_1._S14;
    _d_dot_0(&(_S15), &(_S16), d_out_1);
    (*d_x_1) = _S15.differential_0;
    (*d_y_0) = _S16.differential_0;
    return;
}

struct Row_0
{
     start_0 : u32,
     range_guide_0 : vec4<f32>,
     range_mask_0 : vec4<f32>,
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
    var _S17 : f32;
    if((a_1 < low_0))
    {
        _S17 = low_0;
    }
    else
    {
        _S17 = min(a_1, high_0);
    }
    return _S17;
}

fn clampf2_0( a_2 : vec2<f32>,  low_1 : vec2<f32>,  high_1 : vec2<f32>) -> vec2<f32>
{
    return vec2<f32>(clampf_0(a_2.x, low_1.x, high_1.x), clampf_0(a_2.y, low_1.y, high_1.y));
}

fn Row_guide_0( this_0 : Row_0,  i_0 : u32) -> vec2<f32>
{
    return clampf2_0(columns_guide_0[this_0.start_0 + i_0], this_0.range_guide_0.xy, this_0.range_guide_0.zw);
}

fn Row_mask_0( this_1 : Row_0,  i_1 : u32) -> vec2<f32>
{
    return clampf2_0(columns_mask_0[this_1.start_0 + i_1], this_1.range_mask_0.xy, this_1.range_mask_0.zw);
}

fn causal_0( d_0 : Deriche_0,  xc_0 : vec2<f32>,  xp_0 : vec2<f32>,  yp_0 : vec2<f32>,  yb_0 : vec2<f32>) -> vec2<f32>
{
    return vec2<f32>(d_0.a0_0) * xc_0 + vec2<f32>(d_0.a1_0) * xp_0 - vec2<f32>(d_0.b1_0) * yp_0 - vec2<f32>(d_0.b2_0) * yb_0;
}

fn Row_store_guide_0( this_2 : Row_0,  i_2 : u32,  sum_0 : vec2<f32>)
{
    statistics_guide_0[this_2.start_0 + i_2] = sum_0;
    return;
}

fn Row_store_mask_0( this_3 : Row_0,  i_3 : u32,  sum_1 : vec2<f32>)
{
    statistics_mask_0[this_3.start_0 + i_3] = sum_1;
    return;
}

fn anticausal_0( d_1 : Deriche_0,  xn_0 : vec2<f32>,  xa_0 : vec2<f32>,  yn_0 : vec2<f32>,  ya_0 : vec2<f32>) -> vec2<f32>
{
    return vec2<f32>(d_1.a2_0) * xn_0 + vec2<f32>(d_1.a3_0) * xa_0 - vec2<f32>(d_1.b1_0) * yn_0 - vec2<f32>(d_1.b2_0) * ya_0;
}

fn Row_add_guide_0( this_4 : Row_0,  i_4 : u32,  sum_2 : vec2<f32>) -> vec2<f32>
{
    var _S18 : u32 = this_4.start_0 + i_4;
    var guide_0 : vec2<f32> = statistics_guide_0[_S18] + sum_2;
    var _S19 : f32 = guide_0.x;
    statistics_guide_0[_S18] = vec2<f32>(_S19, guide_0.y - _S19 * _S19);
    return guide_0;
}

fn Row_add_mask_0( this_5 : Row_0,  i_5 : u32,  sum_3 : vec2<f32>,  guide_1 : vec2<f32>)
{
    var _S20 : u32 = this_5.start_0 + i_5;
    var masked_0 : vec2<f32> = statistics_mask_0[_S20] + sum_3;
    var _S21 : f32 = masked_0.x;
    statistics_mask_0[_S20] = vec2<f32>(_S21, masked_0.y - guide_1.x * _S21);
    return;
}

fn eigf_blur_line_0( line_0 : Row_0,  d_2 : Deriche_0,  count_0 : u32,  quantised_1 : bool)
{
    var xp_1 : vec2<f32> = Row_guide_0(line_0, u32(0));
    var _S22 : vec2<f32> = vec2<f32>(d_2.coefp_0);
    var yb_1 : vec2<f32> = xp_1 * _S22;
    var _S23 : vec2<f32> = vec2<f32>(0.0f);
    var xp_m_0 : vec2<f32>;
    if(quantised_1)
    {
        xp_m_0 = Row_mask_0(line_0, u32(0));
    }
    else
    {
        xp_m_0 = _S23;
    }
    var yb_m_0 : vec2<f32> = xp_m_0 * _S22;
    var xp_2 : vec2<f32> = xp_1;
    var yp_1 : vec2<f32> = yb_1;
    var yb_2 : vec2<f32> = yb_1;
    var yp_m_0 : vec2<f32> = yb_m_0;
    var yb_m_1 : vec2<f32> = yb_m_0;
    var i_6 : u32 = u32(0);
    loop
    {
        if((i_6 < count_0))
        {
        }
        else
        {
            break;
        }
        var xc_1 : vec2<f32> = Row_guide_0(line_0, i_6);
        var yc_0 : vec2<f32> = causal_0(d_2, xc_1, xp_2, yp_1, yb_2);
        Row_store_guide_0(line_0, i_6, yc_0);
        if(quantised_1)
        {
            var xc_m_0 : vec2<f32> = Row_mask_0(line_0, i_6);
            var yc_m_0 : vec2<f32> = causal_0(d_2, xc_m_0, xp_m_0, yp_m_0, yb_m_1);
            Row_store_mask_0(line_0, i_6, yc_m_0);
            var _S24 : vec2<f32> = yp_m_0;
            xp_m_0 = xc_m_0;
            yp_m_0 = yc_m_0;
            yb_m_1 = _S24;
        }
        var _S25 : u32 = i_6 + u32(1);
        xp_2 = xc_1;
        yb_2 = yp_1;
        yp_1 = yc_0;
        i_6 = _S25;
    }
    var _S26 : u32 = count_0 - u32(1);
    var xn_1 : vec2<f32> = Row_guide_0(line_0, _S26);
    var _S27 : vec2<f32> = vec2<f32>(d_2.coefn_0);
    var yn_1 : vec2<f32> = xn_1 * _S27;
    var xn_m_0 : vec2<f32>;
    if(quantised_1)
    {
        xn_m_0 = Row_mask_0(line_0, _S26);
    }
    else
    {
        xn_m_0 = _S23;
    }
    var yn_m_0 : vec2<f32> = xn_m_0 * _S27;
    var xn_2 : vec2<f32> = xn_1;
    var xa_1 : vec2<f32> = xn_1;
    var yn_2 : vec2<f32> = yn_1;
    var ya_1 : vec2<f32> = yn_1;
    var xa_m_0 : vec2<f32> = xn_m_0;
    var yn_m_1 : vec2<f32> = yn_m_0;
    var ya_m_0 : vec2<f32> = yn_m_0;
    i_6 = count_0;
    loop
    {
        if((i_6 > u32(0)))
        {
        }
        else
        {
            break;
        }
        var _S28 : u32 = i_6 - u32(1);
        var xc_2 : vec2<f32> = Row_guide_0(line_0, _S28);
        var yc_1 : vec2<f32> = anticausal_0(d_2, xn_2, xa_1, yn_2, ya_1);
        var guide_2 : vec2<f32> = Row_add_guide_0(line_0, _S28, yc_1);
        if(quantised_1)
        {
            var xc_m_1 : vec2<f32> = Row_mask_0(line_0, _S28);
            var yc_m_1 : vec2<f32> = anticausal_0(d_2, xn_m_0, xa_m_0, yn_m_1, ya_m_0);
            Row_add_mask_0(line_0, _S28, yc_m_1, guide_2);
            var _S29 : vec2<f32> = xn_m_0;
            var _S30 : vec2<f32> = yn_m_1;
            xn_m_0 = xc_m_1;
            xa_m_0 = _S29;
            yn_m_1 = yc_m_1;
            ya_m_0 = _S30;
        }
        xa_1 = xn_2;
        xn_2 = xc_2;
        ya_1 = yn_2;
        yn_2 = yc_1;
        i_6 = _S28;
    }
    return;
}

struct Column_0
{
     column_0 : u32,
     width_2 : u32,
     range_guide_1 : vec4<f32>,
     range_mask_1 : vec4<f32>,
};

fn guide_channels_0( sample_0 : vec2<f32>,  range_0 : vec4<f32>) -> vec2<f32>
{
    var g_0 : f32 = sample_0.y;
    return clampf2_0(vec2<f32>(g_0, g_0 * g_0), range_0.xy, range_0.zw);
}

fn Column_guide_0( this_6 : Column_0,  i_7 : u32) -> vec2<f32>
{
    return guide_channels_0(samples_0[i_7 * this_6.width_2 + this_6.column_0], this_6.range_guide_1);
}

fn mask_channels_0( sample_1 : vec2<f32>,  range_1 : vec4<f32>) -> vec2<f32>
{
    var _S31 : f32 = sample_1.x;
    return clampf2_0(vec2<f32>(_S31, _S31 * sample_1.y), range_1.xy, range_1.zw);
}

fn Column_mask_0( this_7 : Column_0,  i_8 : u32) -> vec2<f32>
{
    return mask_channels_0(samples_0[i_8 * this_7.width_2 + this_7.column_0], this_7.range_mask_1);
}

fn Column_store_guide_0( this_8 : Column_0,  i_9 : u32,  sum_4 : vec2<f32>)
{
    columns_guide_0[i_9 * this_8.width_2 + this_8.column_0] = sum_4;
    return;
}

fn Column_store_mask_0( this_9 : Column_0,  i_10 : u32,  sum_5 : vec2<f32>)
{
    columns_mask_0[i_10 * this_9.width_2 + this_9.column_0] = sum_5;
    return;
}

fn Column_add_guide_0( this_10 : Column_0,  i_11 : u32,  sum_6 : vec2<f32>) -> vec2<f32>
{
    var at_0 : u32 = i_11 * this_10.width_2 + this_10.column_0;
    var total_0 : vec2<f32> = columns_guide_0[at_0] + sum_6;
    columns_guide_0[at_0] = total_0;
    return total_0;
}

fn Column_add_mask_0( this_11 : Column_0,  i_12 : u32,  sum_7 : vec2<f32>,  guide_3 : vec2<f32>)
{
    var at_1 : u32 = i_12 * this_11.width_2 + this_11.column_0;
    columns_mask_0[at_1] = columns_mask_0[at_1] + sum_7;
    return;
}

fn eigf_blur_line_1( line_1 : Column_0,  d_3 : Deriche_0,  count_1 : u32,  quantised_2 : bool)
{
    var xp_3 : vec2<f32> = Column_guide_0(line_1, u32(0));
    var _S32 : vec2<f32> = vec2<f32>(d_3.coefp_0);
    var yb_3 : vec2<f32> = xp_3 * _S32;
    var _S33 : vec2<f32> = vec2<f32>(0.0f);
    var xp_m_1 : vec2<f32>;
    if(quantised_2)
    {
        xp_m_1 = Column_mask_0(line_1, u32(0));
    }
    else
    {
        xp_m_1 = _S33;
    }
    var yb_m_2 : vec2<f32> = xp_m_1 * _S32;
    var xp_4 : vec2<f32> = xp_3;
    var yp_2 : vec2<f32> = yb_3;
    var yb_4 : vec2<f32> = yb_3;
    var yp_m_1 : vec2<f32> = yb_m_2;
    var yb_m_3 : vec2<f32> = yb_m_2;
    var i_13 : u32 = u32(0);
    loop
    {
        if((i_13 < count_1))
        {
        }
        else
        {
            break;
        }
        var xc_3 : vec2<f32> = Column_guide_0(line_1, i_13);
        var yc_2 : vec2<f32> = causal_0(d_3, xc_3, xp_4, yp_2, yb_4);
        Column_store_guide_0(line_1, i_13, yc_2);
        if(quantised_2)
        {
            var xc_m_2 : vec2<f32> = Column_mask_0(line_1, i_13);
            var yc_m_2 : vec2<f32> = causal_0(d_3, xc_m_2, xp_m_1, yp_m_1, yb_m_3);
            Column_store_mask_0(line_1, i_13, yc_m_2);
            var _S34 : vec2<f32> = yp_m_1;
            xp_m_1 = xc_m_2;
            yp_m_1 = yc_m_2;
            yb_m_3 = _S34;
        }
        var _S35 : u32 = i_13 + u32(1);
        xp_4 = xc_3;
        yb_4 = yp_2;
        yp_2 = yc_2;
        i_13 = _S35;
    }
    var _S36 : u32 = count_1 - u32(1);
    var xn_3 : vec2<f32> = Column_guide_0(line_1, _S36);
    var _S37 : vec2<f32> = vec2<f32>(d_3.coefn_0);
    var yn_3 : vec2<f32> = xn_3 * _S37;
    var xn_m_1 : vec2<f32>;
    if(quantised_2)
    {
        xn_m_1 = Column_mask_0(line_1, _S36);
    }
    else
    {
        xn_m_1 = _S33;
    }
    var yn_m_2 : vec2<f32> = xn_m_1 * _S37;
    var xn_4 : vec2<f32> = xn_3;
    var xa_2 : vec2<f32> = xn_3;
    var yn_4 : vec2<f32> = yn_3;
    var ya_2 : vec2<f32> = yn_3;
    var xa_m_1 : vec2<f32> = xn_m_1;
    var yn_m_3 : vec2<f32> = yn_m_2;
    var ya_m_1 : vec2<f32> = yn_m_2;
    i_13 = count_1;
    loop
    {
        if((i_13 > u32(0)))
        {
        }
        else
        {
            break;
        }
        var _S38 : u32 = i_13 - u32(1);
        var xc_4 : vec2<f32> = Column_guide_0(line_1, _S38);
        var yc_3 : vec2<f32> = anticausal_0(d_3, xn_4, xa_2, yn_4, ya_2);
        var guide_4 : vec2<f32> = Column_add_guide_0(line_1, _S38, yc_3);
        if(quantised_2)
        {
            var xc_m_3 : vec2<f32> = Column_mask_0(line_1, _S38);
            var yc_m_3 : vec2<f32> = anticausal_0(d_3, xn_m_1, xa_m_1, yn_m_3, ya_m_1);
            Column_add_mask_0(line_1, _S38, yc_m_3, guide_4);
            var _S39 : vec2<f32> = xn_m_1;
            var _S40 : vec2<f32> = yn_m_3;
            xn_m_1 = xc_m_3;
            xa_m_1 = _S39;
            yn_m_3 = yc_m_3;
            ya_m_1 = _S40;
        }
        xa_2 = xn_4;
        xn_4 = xc_4;
        ya_2 = yn_4;
        yn_4 = yc_3;
        i_13 = _S38;
    }
    return;
}

fn Ranges_low_0( k_0 : u32) -> vec4<f32>
{
    return partials_1[u32(2) * k_0];
}

fn Ranges_high_0( k_1 : u32) -> vec4<f32>
{
    return partials_1[u32(2) * k_1 + u32(1)];
}

var<workgroup> shared_low_0 : array<vec4<f32>, i32(256)>;

var<workgroup> shared_high_0 : array<vec4<f32>, i32(256)>;

fn reduce_range_0( low_2 : vec4<f32>,  high_2 : vec4<f32>,  t_0 : u32)
{
    shared_low_0[t_0] = low_2;
    shared_high_0[t_0] = high_2;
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
        if((t_0 < stride_0))
        {
            var _S41 : u32 = t_0 + stride_0;
            shared_low_0[t_0] = min(shared_low_0[t_0], shared_low_0[_S41]);
            shared_high_0[t_0] = max(shared_high_0[t_0], shared_high_0[_S41]);
        }
        workgroupBarrier();
        stride_0 = stride_0 / u32(2);
    }
    return;
}

fn Ranges_write_ranges_0( guide_5 : vec4<f32>,  mask_2 : vec4<f32>)
{
    ranges_0[i32(0)] = guide_5;
    ranges_0[i32(1)] = mask_2;
    return;
}

fn eigf_combine_ranges_0( partials_2 : u32,  t_1 : u32)
{
    var _S42 : vec4<f32> = vec4<f32>(-3.4028234663852886e+38f);
    var low_3 : vec4<f32> = vec4<f32>(3.4028234663852886e+38f);
    var high_3 : vec4<f32> = _S42;
    var k_2 : u32 = t_1;
    loop
    {
        if((k_2 < partials_2))
        {
        }
        else
        {
            break;
        }
        var _S43 : vec4<f32> = min(low_3, Ranges_low_0(k_2));
        var _S44 : vec4<f32> = max(high_3, Ranges_high_0(k_2));
        var k_3 : u32 = k_2 + u32(256);
        low_3 = _S43;
        high_3 = _S44;
        k_2 = k_3;
    }
    reduce_range_0(low_3, high_3, t_1);
    if(t_1 == u32(0))
    {
        var lowest_0 : vec3<f32> = shared_low_0[i32(0)].xyz;
        var highest_0 : vec3<f32> = shared_high_0[i32(0)].xyz;
        var _S45 : vec2<f32> = vec2<f32>(1.0e+07f);
        var _S46 : f32 = lowest_0.x;
        var _S47 : vec2<f32> = vec2<f32>(0.0f);
        var _S48 : f32 = highest_0.x;
        Ranges_write_ranges_0(vec4<f32>(min(_S45, vec2<f32>(_S46, _S46 * _S46)), max(_S47, vec2<f32>(_S48, _S48 * _S48))), vec4<f32>(min(_S45, lowest_0.yz), max(_S47, highest_0.yz)));
    }
    return;
}

fn channels_of_0( sample_2 : vec2<f32>) -> vec3<f32>
{
    var _S49 : f32 = sample_2.y;
    var _S50 : f32 = sample_2.x;
    return vec3<f32>(_S49, _S50, _S50 * _S49);
}

fn Ranges_channels_0( i_14 : u32) -> vec3<f32>
{
    return channels_of_0(samples_0[i_14]);
}

fn Ranges_write_partial_0( k_4 : u32,  low_4 : vec4<f32>,  high_4 : vec4<f32>)
{
    var _S51 : u32 = u32(2) * k_4;
    partials_1[_S51] = low_4;
    partials_1[_S51 + u32(1)] = high_4;
    return;
}

fn eigf_partial_ranges_0( at_2 : vec2<u32>,  grid_0 : vec2<u32>,  t_2 : u32,  index_0 : u32)
{
    var _S52 : vec4<f32> = vec4<f32>(3.4028234663852886e+38f);
    var _S53 : vec4<f32> = vec4<f32>(-3.4028234663852886e+38f);
    var _S54 : u32 = at_2.x;
    var _S55 : u32 = grid_0.x;
    var _S56 : bool;
    if((_S54 < _S55))
    {
        _S56 = ((at_2.y) < (grid_0.y));
    }
    else
    {
        _S56 = false;
    }
    var low_5 : vec4<f32>;
    var high_5 : vec4<f32>;
    if(_S56)
    {
        var _S57 : vec4<f32> = vec4<f32>(Ranges_channels_0(at_2.y * _S55 + _S54), 0.0f);
        low_5 = _S57;
        high_5 = _S57;
    }
    else
    {
        low_5 = _S52;
        high_5 = _S53;
    }
    reduce_range_0(low_5, high_5, t_2);
    if(t_2 == u32(0))
    {
        Ranges_write_partial_0(index_0, shared_low_0[i32(0)], shared_high_0[i32(0)]);
    }
    return;
}

fn _d_dot_1( dpx_2 : DiffPair_vectorx3Cfloatx2C4x3E_0,  dpy_1 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S58 : DiffPair_float_0 = DiffPair_float_0( dpx_2.primal_0[i32(0)] * dpy_1.primal_0[i32(0)] + dpx_2.primal_0[i32(1)] * dpy_1.primal_0[i32(1)] + dpx_2.primal_0[i32(2)] * dpy_1.primal_0[i32(2)] + dpx_2.primal_0[i32(3)] * dpy_1.primal_0[i32(3)], dpx_2.primal_0[i32(0)] * dpy_1.differential_0[i32(0)] + dpy_1.primal_0[i32(0)] * dpx_2.differential_0[i32(0)] + dpx_2.primal_0[i32(1)] * dpy_1.differential_0[i32(1)] + dpy_1.primal_0[i32(1)] * dpx_2.differential_0[i32(1)] + dpx_2.primal_0[i32(2)] * dpy_1.differential_0[i32(2)] + dpy_1.primal_0[i32(2)] * dpx_2.differential_0[i32(2)] + dpx_2.primal_0[i32(3)] * dpy_1.differential_0[i32(3)] + dpy_1.primal_0[i32(3)] * dpx_2.differential_0[i32(3)] );
    return _S58;
}

fn _d_clamp_1( dpx_3 : DiffPair_float_0,  dpMin_1 : DiffPair_float_0,  dpMax_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S59 : f32 = clamp(dpx_3.primal_0, dpMin_1.primal_0, dpMax_1.primal_0);
    var _S60 : bool;
    if(((dpx_3.primal_0) >= (dpMin_1.primal_0)))
    {
        _S60 = ((dpx_3.primal_0) <= (dpMax_1.primal_0));
    }
    else
    {
        _S60 = false;
    }
    var _S61 : f32;
    if(_S60)
    {
        _S61 = dpx_3.differential_0;
    }
    else
    {
        if(((dpx_3.primal_0) < (dpMin_1.primal_0)))
        {
            _S61 = dpMin_1.differential_0;
        }
        else
        {
            _S61 = dpMax_1.differential_0;
        }
    }
    var _S62 : DiffPair_float_0 = DiffPair_float_0( _S59, _S61 );
    return _S62;
}

struct Bands_0
{
     t0_0 : f32,
     t1_0 : f32,
     t2_0 : f32,
     t3_0 : f32,
};

fn Bands_x24_syn_dadd_0( SLANG_anonymous_0_0 : Bands_0,  SLANG_anonymous_1_0 : Bands_0) -> Bands_0
{
    var result_0 : Bands_0;
    result_0.t0_0 = SLANG_anonymous_0_0.t0_0 + SLANG_anonymous_1_0.t0_0;
    result_0.t1_0 = SLANG_anonymous_0_0.t1_0 + SLANG_anonymous_1_0.t1_0;
    result_0.t2_0 = SLANG_anonymous_0_0.t2_0 + SLANG_anonymous_1_0.t2_0;
    result_0.t3_0 = SLANG_anonymous_0_0.t3_0 + SLANG_anonymous_1_0.t3_0;
    return result_0;
}

fn Bands_x24_syn_dzero_0() -> Bands_0
{
    var result_1 : Bands_0;
    result_1.t0_0 = 0.0f;
    result_1.t1_0 = 0.0f;
    result_1.t2_0 = 0.0f;
    result_1.t3_0 = 0.0f;
    return result_1;
}

fn Bands_x24init_0( t0_1 : f32,  t1_1 : f32,  t2_1 : f32,  t3_1 : f32) -> Bands_0
{
    var _S63 : Bands_0;
    _S63.t0_0 = t0_1;
    _S63.t1_0 = t1_1;
    _S63.t2_0 = t2_1;
    _S63.t3_0 = t3_1;
    return _S63;
}

fn corner_0() -> vec2<u32>
{
    return vec2<u32>(params_0.pass_0.origin_x_0 - params_0.mask_0.window_x_0, params_0.pass_0.origin_y_0 - params_0.mask_0.window_y_0);
}

fn place_0( id_0 : vec3<u32>) -> vec2<u32>
{
    return corner_0() + id_0.xy;
}

fn pow0_0( x_1 : f32,  y_1 : f32) -> f32
{
    if((x_1 <= 0.0f))
    {
        return 0.0f;
    }
    return pow(x_1, y_1);
}

fn estimate_0( rgb_0 : vec3<f32>,  m_0 : ptr<function, MaskParams_std140_0>) -> f32
{
    var c_0 : vec3<f32> = clamp(rgb_0, vec3<f32>(-1.0e+06f), vec3<f32>(1.0e+06f));
    var a_3 : vec3<f32> = abs(c_0);
    var _S64 : f32 = (*m_0).exposure_boost_0;
    var _S65 : u32 = (*m_0).method_0;
    if(((*m_0).method_0) == u32(0))
    {
        return _S64 * (c_0.x + c_0.y + c_0.z) / 3.0f;
    }
    if(_S65 == u32(1))
    {
        var _S66 : f32 = c_0.x;
        var _S67 : f32 = c_0.y;
        var _S68 : f32 = c_0.z;
        return _S64 * (max(max(_S66, _S67), _S68) + min(min(_S66, _S67), _S68)) / 2.0f;
    }
    if(_S65 == u32(2))
    {
        return _S64 * max(max(c_0.x, c_0.y), c_0.z);
    }
    if(_S65 == u32(3))
    {
        return _S64 * (a_3.x + a_3.y + a_3.z);
    }
    if(_S65 == u32(5))
    {
        return _S64 * dot(a_3 * a_3, a_3) / max(dot(a_3, a_3), 1.00000000317107685e-30f);
    }
    if(_S65 == u32(6))
    {
        return _S64 * pow0_0(max(a_3.x * a_3.y * a_3.z, 1.00000000317107685e-30f), 0.3333333432674408f);
    }
    return _S64 * sqrt(dot(c_0, c_0));
}

fn compensated_0( rgb_1 : vec3<f32>,  m_1 : ptr<function, MaskParams_std140_0>) -> f32
{
    var _S69 : f32 = estimate_0(rgb_1, &((*m_1)));
    return max((_S69 - (*m_1).fulcrum_0) * (*m_1).contrast_boost_0 + (*m_1).fulcrum_0, 1.52587890625e-05f);
}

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

fn bilinear_0( at_3 : vec2<u32>,  size_in_0 : vec2<u32>,  size_out_0 : vec2<u32>) -> Taps_0
{
    var _S70 : u32 = size_in_0.x;
    var x_in_0 : f32 = f32(at_3.x) / f32(size_out_0.x) * f32(_S70);
    var _S71 : u32 = size_in_0.y;
    var y_in_0 : f32 = f32(at_3.y) / f32(size_out_0.y) * f32(_S71);
    var x_prev_1 : u32 = u32(floor(x_in_0));
    var y_prev_1 : u32 = u32(floor(y_in_0));
    var t_3 : Taps_0;
    var _S72 : u32 = _S70 - u32(1);
    var _S73 : u32 = min(x_prev_1 + u32(1), _S72);
    t_3.x_next_0 = _S73;
    var _S74 : u32 = _S71 - u32(1);
    var _S75 : u32 = min(y_prev_1 + u32(1), _S74);
    t_3.y_next_0 = _S75;
    t_3.x_prev_0 = min(x_prev_1, _S72);
    t_3.y_prev_0 = min(y_prev_1, _S74);
    var _S76 : f32 = f32(_S73) - x_in_0;
    t_3.dx_next_0 = _S76;
    t_3.dx_prev_0 = 1.0f - _S76;
    var _S77 : f32 = f32(_S75) - y_in_0;
    t_3.dy_next_0 = _S77;
    t_3.dy_prev_0 = 1.0f - _S77;
    return t_3;
}

fn interpolate2_0( t_4 : Taps_0,  nw_0 : vec2<f32>,  ne_0 : vec2<f32>,  sw_0 : vec2<f32>,  se_0 : vec2<f32>) -> vec2<f32>
{
    var _S78 : vec2<f32> = vec2<f32>(t_4.dx_next_0);
    var _S79 : vec2<f32> = vec2<f32>(t_4.dx_prev_0);
    return vec2<f32>(t_4.dy_prev_0) * (sw_0 * _S78 + se_0 * _S79) + vec2<f32>(t_4.dy_next_0) * (nw_0 * _S78 + ne_0 * _S79);
}

fn statistics_at_0( at_4 : vec2<u32>,  m_2 : ptr<function, MaskParams_std140_0>) -> vec4<f32>
{
    var t_5 : Taps_0 = bilinear_0(at_4, vec2<u32>((*m_2).grid_width_0, (*m_2).grid_height_0), vec2<u32>((*m_2).width_1, (*m_2).height_1));
    var _S80 : u32 = t_5.y_prev_0 * (*m_2).grid_width_0;
    var nw_1 : u32 = _S80 + t_5.x_prev_0;
    var ne_1 : u32 = _S80 + t_5.x_next_0;
    var _S81 : u32 = t_5.y_next_0 * (*m_2).grid_width_0;
    var sw_1 : u32 = _S81 + t_5.x_prev_0;
    var se_1 : u32 = _S81 + t_5.x_next_0;
    var guide_6 : vec2<f32> = interpolate2_0(t_5, statistics_guide_0[nw_1], statistics_guide_0[ne_1], statistics_guide_0[sw_1], statistics_guide_0[se_1]);
    var _S82 : vec2<f32> = vec2<f32>(0.0f);
    var masked_1 : vec2<f32>;
    if(((*m_2).quantised_0) != u32(0))
    {
        masked_1 = interpolate2_0(t_5, statistics_mask_0[nw_1], statistics_mask_0[ne_1], statistics_mask_0[sw_1], statistics_mask_0[se_1]);
    }
    else
    {
        masked_1 = _S82;
    }
    return vec4<f32>(guide_6, masked_1);
}

fn quantize_0( value_0 : f32,  sampling_0 : f32) -> f32
{
    return max(min(exp2(floor(log2(value_0) / sampling_0) * sampling_0), 4.0f), 6.103515625e-05f);
}

fn eigf_guided_0( image_0 : f32,  mask_3 : f32,  avg_g_0 : f32,  var_g_0 : f32,  avg_m_0 : f32,  covar_mg_0 : f32,  feathering_1 : f32) -> f32
{
    var _S83 : f32 = max(avg_g_0 * image_0, 9.99999997475242708e-07f);
    var a_4 : f32 = covar_mg_0 / sqrt(_S83 * max(avg_m_0 * mask_3, 9.99999997475242708e-07f)) / (var_g_0 / _S83 + feathering_1);
    return image_0 * a_4 + (avg_m_0 - a_4 * avg_g_0);
}

fn eigf_no_mask_0( image_1 : f32,  avg_g_1 : f32,  var_g_1 : f32,  feathering_2 : f32) -> f32
{
    var normalized_var_guide_0 : f32 = var_g_1 / max(avg_g_1 * image_1, 9.99999997475242708e-07f);
    var a_5 : f32 = normalized_var_guide_0 / (normalized_var_guide_0 + feathering_2);
    return image_1 * a_5 + (avg_g_1 - a_5 * avg_g_1);
}

fn blend_0( image_2 : f32,  mapped_0 : f32,  geomean_0 : bool) -> f32
{
    var _S84 : f32 = max(mapped_0, 1.52587890625e-05f);
    var _S85 : f32;
    if(geomean_0)
    {
        _S85 = sqrt(image_2 * _S84);
    }
    else
    {
        _S85 = _S84;
    }
    return _S85;
}

fn eigf_blend_at_0( image_3 : f32,  at_5 : vec2<u32>,  m_3 : ptr<function, MaskParams_std140_0>,  geomean_1 : bool) -> f32
{
    var _S86 : vec4<f32> = statistics_at_0(at_5, &((*m_3)));
    var mapped_1 : f32;
    if(((*m_3).quantised_0) != u32(0))
    {
        mapped_1 = eigf_guided_0(image_3, quantize_0(image_3, (*m_3).quantization_0), _S86.x, _S86.y, _S86.z, _S86.w, (*m_3).feathering_0);
    }
    else
    {
        mapped_1 = eigf_no_mask_0(image_3, _S86.x, _S86.y, (*m_3).feathering_0);
    }
    return blend_0(image_3, mapped_1, geomean_1);
}

fn mask_value_0( rgb_2 : vec3<f32>,  at_6 : vec2<u32>,  m_4 : ptr<function, MaskParams_std140_0>) -> f32
{
    var _S87 : u32 = (*m_4).filter_0;
    if(((*m_4).filter_0) == u32(0))
    {
        var _S88 : f32 = compensated_0(rgb_2, &((*m_4)));
        return _S88;
    }
    var image_4 : f32;
    if((((*m_4).iterations_0) > u32(1)))
    {
        image_4 = mask_1[at_6.y * (*m_4).width_1 + at_6.x];
    }
    else
    {
        var _S89 : f32 = compensated_0(rgb_2, &((*m_4)));
        image_4 = _S89;
    }
    var _S90 : f32 = eigf_blend_at_0(image_4, at_6, &((*m_4)), _S87 == u32(3));
    return _S90;
}

fn mask_value_1( rgb_3 : vec3<f32>,  at_7 : vec2<u32>,  m_5 : ptr<function, MaskParams_std140_0>) -> f32
{
    var _S91 : u32 = (*m_5).filter_0;
    if(((*m_5).filter_0) == u32(0))
    {
        var _S92 : f32 = compensated_0(rgb_3, &((*m_5)));
        return _S92;
    }
    var image_5 : f32;
    if((((*m_5).iterations_0) > u32(1)))
    {
        image_5 = mask_1[at_7.y * (*m_5).width_1 + at_7.x];
    }
    else
    {
        var _S93 : f32 = compensated_0(rgb_3, &((*m_5)));
        image_5 = _S93;
    }
    var _S94 : f32 = eigf_blend_at_0(image_5, at_7, &((*m_5)), _S91 == u32(3));
    return _S94;
}

fn zones_grey_0( mask_4 : f32) -> f32
{
    return sqrt(min(max(mask_4 - 0.00390625f, 0.0f) / 0.99609375f, 1.0f));
}

fn mask_exposure_0( rgb_4 : vec3<f32>,  at_8 : vec2<u32>,  m_6 : ptr<function, MaskParams_std140_0>) -> f32
{
    var _S95 : f32 = mask_value_1(rgb_4, at_8, &((*m_6)));
    return clamp(log2(_S95), -8.0f, 0.0f);
}

struct Gaussians_0
{
     low_6 : vec4<f32>,
     high_6 : vec4<f32>,
};

struct ToneEqualParams_0
{
     weights_low_0 : vec4<f32>,
     weights_high_0 : vec4<f32>,
     direction0_low_0 : vec4<f32>,
     direction0_high_0 : vec4<f32>,
     direction1_low_0 : vec4<f32>,
     direction1_high_0 : vec4<f32>,
     direction2_low_0 : vec4<f32>,
     direction2_high_0 : vec4<f32>,
     direction3_low_0 : vec4<f32>,
     direction3_high_0 : vec4<f32>,
     inverse_denominator_0 : f32,
     zones_0 : u32,
     pad1_0 : u32,
     pad2_0 : u32,
};

struct s_paramCtx_s_bwdCallableCtx_correction_0
{
     value0_1 : Gaussians_0,
     value1_0 : ToneEqualParams_0,
     value2_0 : Bands_0,
};

struct s_bwdCallableCtx_correction_0
{
     value0_2 : s_paramCtx_s_bwdCallableCtx_correction_0,
};

fn s_bwdProp_correction_0( _S96 : s_bwdCallableCtx_correction_0,  _S97 : ptr<function, Bands_0>,  _S98 : f32)
{
    var _S99 : vec4<f32> = vec4<f32>(_S96.value0_2.value2_0.t0_0);
    var _S100 : vec4<f32> = vec4<f32>(_S96.value0_2.value2_0.t1_0);
    var _S101 : vec4<f32> = vec4<f32>(_S96.value0_2.value2_0.t2_0);
    var _S102 : vec4<f32> = vec4<f32>(_S96.value0_2.value2_0.t3_0);
    var weights_low_1 : vec4<f32> = _S96.value0_2.value1_0.weights_low_0 + _S99 * _S96.value0_2.value1_0.direction0_low_0 + _S100 * _S96.value0_2.value1_0.direction1_low_0 + _S101 * _S96.value0_2.value1_0.direction2_low_0 + _S102 * _S96.value0_2.value1_0.direction3_low_0;
    var weights_high_1 : vec4<f32> = _S96.value0_2.value1_0.weights_high_0 + _S99 * _S96.value0_2.value1_0.direction0_high_0 + _S100 * _S96.value0_2.value1_0.direction1_high_0 + _S101 * _S96.value0_2.value1_0.direction2_high_0 + _S102 * _S96.value0_2.value1_0.direction3_high_0;
    var _S103 : Tuple_0 = s_apply_dot_0(weights_low_1, _S96.value0_2.value0_1.low_6);
    var _S104 : s_bwdCallableCtx_dot_0;
    _S104._S13 = weights_low_1;
    _S104._S14 = _S96.value0_2.value0_1.low_6;
    var _S105 : Tuple_0 = s_apply_dot_0(weights_high_1, _S96.value0_2.value0_1.high_6);
    var _S106 : s_bwdCallableCtx_dot_0;
    _S106._S13 = weights_high_1;
    _S106._S14 = _S96.value0_2.value0_1.high_6;
    var _S107 : s_bwdCallableCtx_clamp_0;
    _S107._S1 = _S103.value0_0 + _S105.value0_0;
    _S107._S2 = 0.25f;
    _S107._S3 = 4.0f;
    var _S108 : Bands_0 = Bands_x24_syn_dzero_0();
    var _S109 : f32 = 0.0f;
    var _S110 : f32 = 0.0f;
    var _S111 : f32 = 0.0f;
    s_bwdProp_clamp_0(_S107, &(_S109), &(_S110), &(_S111), _S98);
    var _S112 : vec4<f32> = vec4<f32>(0.0f);
    var _S113 : vec4<f32> = _S112;
    var _S114 : vec4<f32> = _S112;
    s_bwdProp_dot_0(_S106, &(_S113), &(_S114), _S109);
    var _S115 : vec4<f32> = _S112;
    var _S116 : vec4<f32> = _S112;
    s_bwdProp_dot_0(_S104, &(_S115), &(_S116), _S109);
    var _S117 : vec4<f32> = _S96.value0_2.value1_0.direction3_high_0 * _S113;
    var _S118 : vec4<f32> = _S96.value0_2.value1_0.direction2_high_0 * _S113;
    var _S119 : vec4<f32> = _S96.value0_2.value1_0.direction1_high_0 * _S113;
    var _S120 : vec4<f32> = _S96.value0_2.value1_0.direction0_high_0 * _S113;
    var _S121 : vec4<f32> = _S96.value0_2.value1_0.direction3_low_0 * _S115;
    var _S122 : f32 = _S117[i32(0)] + _S117[i32(1)] + _S117[i32(2)] + _S117[i32(3)] + (_S121[i32(0)] + _S121[i32(1)] + _S121[i32(2)] + _S121[i32(3)]);
    var _S123 : vec4<f32> = _S96.value0_2.value1_0.direction2_low_0 * _S115;
    var _S124 : f32 = _S118[i32(0)] + _S118[i32(1)] + _S118[i32(2)] + _S118[i32(3)] + (_S123[i32(0)] + _S123[i32(1)] + _S123[i32(2)] + _S123[i32(3)]);
    var _S125 : vec4<f32> = _S96.value0_2.value1_0.direction1_low_0 * _S115;
    var _S126 : f32 = _S119[i32(0)] + _S119[i32(1)] + _S119[i32(2)] + _S119[i32(3)] + (_S125[i32(0)] + _S125[i32(1)] + _S125[i32(2)] + _S125[i32(3)]);
    var _S127 : vec4<f32> = _S96.value0_2.value1_0.direction0_low_0 * _S115;
    var _S128 : f32 = _S120[i32(0)] + _S120[i32(1)] + _S120[i32(2)] + _S120[i32(3)] + (_S127[i32(0)] + _S127[i32(1)] + _S127[i32(2)] + _S127[i32(3)]);
    var _S129 : Bands_0 = _S108;
    _S129.t3_0 = _S122;
    _S129.t2_0 = _S124;
    _S129.t1_0 = _S126;
    _S129.t0_0 = _S128;
    (*_S97) = Bands_x24_syn_dadd_0(_S108, _S129);
    return;
}

struct s_paramCtx_s_bwdCallableCtx_toneequal_0
{
     value0_3 : vec3<f32>,
     value1_1 : Gaussians_0,
     value2_1 : ToneEqualParams_0,
     value3_0 : Bands_0,
};

struct s_bwdCallableCtx_toneequal_0
{
     value0_4 : s_paramCtx_s_bwdCallableCtx_toneequal_0,
};

fn s_bwdProp_toneequal_0( _S130 : s_bwdCallableCtx_toneequal_0,  _S131 : ptr<function, Bands_0>,  _S132 : vec3<f32>)
{
    var _S133 : s_paramCtx_s_bwdCallableCtx_correction_0;
    _S133.value0_1 = _S130.value0_4.value1_1;
    _S133.value1_0 = _S130.value0_4.value2_1;
    _S133.value2_0 = _S130.value0_4.value3_0;
    var _S134 : s_bwdCallableCtx_correction_0 = s_bwdCallableCtx_correction_0( _S133 );
    var _S135 : Bands_0 = Bands_x24_syn_dzero_0();
    var _S136 : vec3<f32> = _S130.value0_4.value0_3 * _S132;
    var _S137 : f32 = _S136[i32(0)] + _S136[i32(1)] + _S136[i32(2)];
    var _S138 : Bands_0;
    _S138.t0_0 = 0.0f;
    _S138.t1_0 = 0.0f;
    _S138.t2_0 = 0.0f;
    _S138.t3_0 = 0.0f;
    s_bwdProp_correction_0(_S134, &(_S138), _S137);
    (*_S131) = Bands_x24_syn_dadd_0(_S138, _S135);
    return;
}

fn gaussians_0( _S139 : f32) -> Gaussians_0
{
    var _S140 : vec4<f32> = vec4<f32>(_S139);
    var d_low_0 : vec4<f32> = _S140 - vec4<f32>(-8.0f, -6.8571429252624512f, -5.7142858505249023f, -4.5714287757873535f);
    var d_high_0 : vec4<f32> = _S140 - vec4<f32>(-3.4285714626312256f, -2.2857143878936768f, -1.1428571939468384f, 0.0f);
    var g_1 : Gaussians_0;
    var _S141 : vec4<f32> = vec4<f32>(params_0.tone_equal_0.inverse_denominator_0);
    g_1.low_6 = exp((vec4<f32>(0) - d_low_0 * d_low_0) * _S141);
    g_1.high_6 = exp((vec4<f32>(0) - d_high_0 * d_high_0) * _S141);
    return g_1;
}

fn correction_0( _S142 : Gaussians_0,  _S143 : Bands_0) -> f32
{
    var _S144 : vec4<f32> = vec4<f32>(_S143.t0_0);
    var _S145 : vec4<f32> = vec4<f32>(_S143.t1_0);
    var _S146 : vec4<f32> = vec4<f32>(_S143.t2_0);
    var _S147 : vec4<f32> = vec4<f32>(_S143.t3_0);
    return clamp(dot(params_0.tone_equal_0.weights_low_0 + _S144 * params_0.tone_equal_0.direction0_low_0 + _S145 * params_0.tone_equal_0.direction1_low_0 + _S146 * params_0.tone_equal_0.direction2_low_0 + _S147 * params_0.tone_equal_0.direction3_low_0, _S142.low_6) + dot(params_0.tone_equal_0.weights_high_0 + _S144 * params_0.tone_equal_0.direction0_high_0 + _S145 * params_0.tone_equal_0.direction1_high_0 + _S146 * params_0.tone_equal_0.direction2_high_0 + _S147 * params_0.tone_equal_0.direction3_high_0, _S142.high_6), 0.25f, 4.0f);
}

fn toneequal_0( _S148 : vec3<f32>,  _S149 : Gaussians_0,  _S150 : Bands_0) -> vec3<f32>
{
    return _S148 * vec3<f32>(correction_0(_S149, _S150));
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S151 : u32 = id_1.x;
    var _S152 : bool;
    if((_S151 >= (params_0.pass_0.width_0)))
    {
        _S152 = true;
    }
    else
    {
        _S152 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S152)
    {
        return;
    }
    var i_15 : u32 = id_1.y * params_0.pass_0.width_0 + _S151;
    var _S153 : MaskParams_std140_0 = params_0.mask_0;
    var _S154 : Bands_0 = Bands_x24init_0(0.0f, 0.0f, 0.0f, 0.0f);
    var pixel_0 : vec4<f32> = input_0[i_15];
    var rgb_5 : vec3<f32> = pixel_0.xyz;
    if((params_0.tone_equal_0.zones_0) != u32(0))
    {
        var _S155 : f32 = mask_value_0(rgb_5, place_0(id_1), &(_S153));
        var grey_0 : f32 = zones_grey_0(_S155);
        output_0[i_15] = vec4<f32>(grey_0, grey_0, grey_0, pixel_0.w);
        return;
    }
    var rgb_6 : vec3<f32> = rgb_5;
    var k_5 : u32 = u32(0);
    loop
    {
        if((k_5 < (params_0.pass_0.repeat_0)))
        {
        }
        else
        {
            break;
        }
        var _S156 : f32 = mask_exposure_0(rgb_6, place_0(id_1), &(_S153));
        var _S157 : vec3<f32> = toneequal_0(rgb_6, gaussians_0(_S156), _S154);
        var _S158 : u32 = k_5 + u32(1);
        rgb_6 = _S157;
        k_5 = _S158;
    }
    output_0[i_15] = vec4<f32>(rgb_6, pixel_0.w);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_mask(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S159 : u32 = id_2.x;
    var _S160 : bool;
    if((_S159 >= (params_0.pass_0.width_0)))
    {
        _S160 = true;
    }
    else
    {
        _S160 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S160)
    {
        return;
    }
    var _S161 : MaskParams_std140_0 = params_0.mask_0;
    var at_9 : vec2<u32> = place_0(id_2);
    var _S162 : f32 = compensated_0(input_0[id_2.y * params_0.pass_0.width_0 + _S159].xyz, &(_S161));
    mask_1[at_9.y * _S161.width_1 + at_9.x] = _S162;
    return;
}

fn interpolate_0( t_6 : Taps_0,  nw_2 : f32,  ne_2 : f32,  sw_2 : f32,  se_2 : f32) -> f32
{
    return t_6.dy_prev_0 * (sw_2 * t_6.dx_next_0 + se_2 * t_6.dx_prev_0) + t_6.dy_next_0 * (nw_2 * t_6.dx_next_0 + ne_2 * t_6.dx_prev_0);
}

fn guide_of_0( value_1 : f32,  m_7 : ptr<function, MaskParams_std140_0>) -> f32
{
    var _S163 : f32;
    if(((*m_7).quantised_0) != u32(0))
    {
        _S163 = quantize_0(value_1, (*m_7).quantization_0);
    }
    else
    {
        _S163 = value_1;
    }
    return _S163;
}

fn grid_sample_0( t_7 : Taps_0,  nw_3 : f32,  ne_3 : f32,  sw_3 : f32,  se_3 : f32,  m_8 : ptr<function, MaskParams_std140_0>) -> vec2<f32>
{
    var value_2 : f32 = interpolate_0(t_7, nw_3, ne_3, sw_3, se_3);
    var _S164 : f32 = guide_of_0(nw_3, &((*m_8)));
    var _S165 : f32 = guide_of_0(ne_3, &((*m_8)));
    var _S166 : f32 = guide_of_0(sw_3, &((*m_8)));
    var _S167 : f32 = guide_of_0(se_3, &((*m_8)));
    return vec2<f32>(value_2, interpolate_0(t_7, _S164, _S165, _S166, _S167));
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_downsample(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S168 : MaskParams_std140_0 = params_0.mask_0;
    var _S169 : u32 = id_3.x;
    var _S170 : u32 = _S168.grid_width_0;
    var _S171 : bool;
    if((_S169 >= (_S168.grid_width_0)))
    {
        _S171 = true;
    }
    else
    {
        _S171 = ((id_3.y) >= (_S168.grid_height_0));
    }
    if(_S171)
    {
        return;
    }
    var _S172 : vec2<u32> = vec2<u32>(_S168.width_1, _S168.height_1);
    var t_8 : Taps_0 = bilinear_0(id_3.xy, _S172, vec2<u32>(_S170, _S168.grid_height_0));
    var corner_1 : vec2<u32> = corner_0();
    var _S173 : u32 = _S168.input_width_0;
    var size_0 : vec2<u32> = vec2<u32>(_S168.input_width_0, _S168.input_height_0);
    var owned_0 : vec2<u32> = select(size_0, size_0 - vec2<u32>(u32(1)), ((corner_1 + size_0) < _S172));
    var _S174 : u32 = corner_1.x;
    if(((t_8.x_prev_0) < _S174))
    {
        _S171 = true;
    }
    else
    {
        _S171 = ((t_8.y_prev_0) < (corner_1.y));
    }
    if(_S171)
    {
        _S171 = true;
    }
    else
    {
        _S171 = ((t_8.x_prev_0) >= (_S174 + owned_0.x));
    }
    if(_S171)
    {
        _S171 = true;
    }
    else
    {
        _S171 = ((t_8.y_prev_0) >= (corner_1.y + owned_0.y));
    }
    if(_S171)
    {
        return;
    }
    var _S175 : u32 = corner_1.y;
    var north_0 : u32 = (t_8.y_prev_0 - _S175) * _S173;
    var south_0 : u32 = (t_8.y_next_0 - _S175) * _S173;
    var west_0 : u32 = t_8.x_prev_0 - _S174;
    var east_0 : u32 = t_8.x_next_0 - _S174;
    var _S176 : f32 = compensated_0(input_0[north_0 + west_0].xyz, &(_S168));
    var _S177 : f32 = compensated_0(input_0[north_0 + east_0].xyz, &(_S168));
    var _S178 : f32 = compensated_0(input_0[south_0 + west_0].xyz, &(_S168));
    var _S179 : f32 = compensated_0(input_0[south_0 + east_0].xyz, &(_S168));
    var _S180 : vec2<f32> = grid_sample_0(t_8, _S176, _S177, _S178, _S179, &(_S168));
    samples_0[id_3.y * _S170 + _S169] = _S180;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_downsample_mask(@builtin(global_invocation_id) id_4 : vec3<u32>)
{
    var _S181 : MaskParams_std140_0 = params_0.mask_0;
    var _S182 : u32 = id_4.x;
    var _S183 : u32 = _S181.grid_width_0;
    var _S184 : bool;
    if((_S182 >= (_S181.grid_width_0)))
    {
        _S184 = true;
    }
    else
    {
        _S184 = ((id_4.y) >= (_S181.grid_height_0));
    }
    if(_S184)
    {
        return;
    }
    var t_9 : Taps_0 = bilinear_0(id_4.xy, vec2<u32>(_S181.width_1, _S181.height_1), vec2<u32>(_S183, _S181.grid_height_0));
    var _S185 : u32 = t_9.y_prev_0 * _S181.width_1;
    var _S186 : u32 = t_9.y_next_0 * _S181.width_1;
    var _S187 : vec2<f32> = grid_sample_0(t_9, mask_1[_S185 + t_9.x_prev_0], mask_1[_S185 + t_9.x_next_0], mask_1[_S186 + t_9.x_prev_0], mask_1[_S186 + t_9.x_next_0], &(_S181));
    samples_0[id_4.y * _S183 + _S182] = _S187;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_range_partial(@builtin(global_invocation_id) id_5 : vec3<u32>, @builtin(workgroup_id) group_0 : vec3<u32>, @builtin(local_invocation_index) t_10 : u32)
{
    eigf_partial_ranges_0(id_5.xy, vec2<u32>(params_0.mask_0.grid_width_0, params_0.mask_0.grid_height_0), t_10, group_0.y * params_0.mask_0.partials_across_0 + group_0.x);
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_range(@builtin(local_invocation_index) t_11 : u32)
{
    eigf_combine_ranges_0(params_0.mask_0.partials_0, t_11);
    return;
}

fn Column_x24init_0( column_1 : u32,  width_3 : u32,  range_guide_2 : vec4<f32>,  range_mask_2 : vec4<f32>) -> Column_0
{
    var _S188 : Column_0;
    _S188.column_0 = column_1;
    _S188.width_2 = width_3;
    _S188.range_guide_1 = range_guide_2;
    _S188.range_mask_1 = range_mask_2;
    return _S188;
}

fn deriche_0( m_9 : ptr<function, MaskParams_std140_0>) -> Deriche_0
{
    var d_4 : Deriche_0;
    d_4.a0_0 = (*m_9).a_0.x;
    d_4.a1_0 = (*m_9).a_0.y;
    d_4.a2_0 = (*m_9).a_0.z;
    d_4.a3_0 = (*m_9).a_0.w;
    d_4.b1_0 = (*m_9).b_0.x;
    d_4.b2_0 = (*m_9).b_0.y;
    d_4.coefp_0 = (*m_9).b_0.z;
    d_4.coefn_0 = (*m_9).b_0.w;
    return d_4;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_columns(@builtin(global_invocation_id) id_6 : vec3<u32>)
{
    var _S189 : MaskParams_std140_0 = params_0.mask_0;
    var column_2 : u32 = id_6.y * u32(16) + id_6.x;
    var _S190 : u32 = _S189.grid_width_0;
    if((column_2 >= (_S189.grid_width_0)))
    {
        return;
    }
    var line_2 : Column_0 = Column_x24init_0(column_2, _S190, ranges_0[i32(0)], ranges_0[i32(1)]);
    var _S191 : Deriche_0 = deriche_0(&(_S189));
    eigf_blur_line_1(line_2, _S191, _S189.grid_height_0, (_S189.quantised_0) != u32(0));
    return;
}

fn Row_x24init_0( start_1 : u32,  range_guide_3 : vec4<f32>,  range_mask_3 : vec4<f32>) -> Row_0
{
    var _S192 : Row_0;
    _S192.start_0 = start_1;
    _S192.range_guide_0 = range_guide_3;
    _S192.range_mask_0 = range_mask_3;
    return _S192;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_rows(@builtin(global_invocation_id) id_7 : vec3<u32>)
{
    var _S193 : MaskParams_std140_0 = params_0.mask_0;
    var row_0 : u32 = id_7.y * u32(16) + id_7.x;
    if((row_0 >= (_S193.grid_height_0)))
    {
        return;
    }
    var _S194 : u32 = _S193.grid_width_0;
    var line_3 : Row_0 = Row_x24init_0(row_0 * _S193.grid_width_0, ranges_0[i32(0)], ranges_0[i32(1)]);
    var _S195 : Deriche_0 = deriche_0(&(_S193));
    eigf_blur_line_0(line_3, _S195, _S194, (_S193.quantised_0) != u32(0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn eigf_blend(@builtin(global_invocation_id) id_8 : vec3<u32>)
{
    var _S196 : MaskParams_std140_0 = params_0.mask_0;
    var _S197 : u32 = id_8.x;
    var _S198 : u32 = _S196.width_1;
    var _S199 : bool;
    if((_S197 >= (_S196.width_1)))
    {
        _S199 = true;
    }
    else
    {
        _S199 = ((id_8.y) >= (_S196.height_1));
    }
    if(_S199)
    {
        return;
    }
    var at_10 : u32 = id_8.y * _S198 + _S197;
    var _S200 : f32 = eigf_blend_at_0(mask_1[at_10], id_8.xy, &(_S196), false);
    mask_1[at_10] = _S200;
    return;
}

var<workgroup> shared_counts_0 : array<atomic<u32>, i32(512)>;

fn histogram_bin_0( mask_5 : f32) -> u32
{
    return min(u32(clamp((log2(mask_5) + 10.0f) / 16.0f * 512.0f, 0.0f, 511.0f)), u32(511));
}

@compute
@workgroup_size(16, 16, 1)
fn mask_histogram(@builtin(workgroup_id) group_1 : vec3<u32>, @builtin(local_invocation_id) local_0 : vec3<u32>, @builtin(local_invocation_index) index_1 : u32)
{
    var i_16 : u32 = index_1;
    loop
    {
        if((i_16 < u32(512)))
        {
        }
        else
        {
            break;
        }
        atomicStore(&(shared_counts_0[i_16]), u32(0));
        i_16 = i_16 + u32(256);
    }
    workgroupBarrier();
    var _S201 : MaskParams_std140_0 = params_0.mask_0;
    var _S202 : u32 = _S201.input_width_0;
    var _S203 : u32 = _S201.input_height_0;
    var _S204 : vec2<u32> = group_1.xy * vec2<u32>(u32(64)) + local_0.xy;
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
            var at_11 : vec2<u32> = _S204 + vec2<u32>(bx_0, by_0) * vec2<u32>(u32(16));
            var _S205 : u32 = at_11.x;
            var _S206 : bool;
            if((_S205 < _S202))
            {
                _S206 = ((at_11.y) < _S203);
            }
            else
            {
                _S206 = false;
            }
            if(_S206)
            {
                var _S207 : f32 = mask_value_0(input_0[at_11.y * _S202 + _S205].xyz, corner_0() + at_11, &(_S201));
                var _S208 : u32 = atomicAdd(&(shared_counts_0[histogram_bin_0(_S207)]), u32(1));
            }
            bx_0 = bx_0 + u32(1);
        }
        by_0 = by_0 + u32(1);
    }
    workgroupBarrier();
    i_16 = index_1;
    loop
    {
        if((i_16 < u32(512)))
        {
        }
        else
        {
            break;
        }
        var count_2 : u32 = atomicLoad(&(shared_counts_0[i_16]));
        if(count_2 != u32(0))
        {
            var _S209 : u32 = atomicAdd(&(counts_0[i_16]), count_2);
        }
        i_16 = i_16 + u32(256);
    }
    return;
}

fn input_mask_0( at_12 : vec2<u32>,  m_10 : ptr<function, MaskParams_std140_0>) -> f32
{
    var _S210 : f32 = mask_value_0(input_0[at_12.y * (*m_10).input_width_0 + at_12.x].xyz, corner_0() + at_12, &((*m_10)));
    return _S210;
}

fn joined_0( a_6 : vec4<f32>,  b_1 : vec4<f32>) -> vec4<f32>
{
    return vec4<f32>(a_6.x + b_1.x, min(a_6.y, b_1.y), max(a_6.z, b_1.z), a_6.w + b_1.w);
}

var<workgroup> shared_zones_0 : array<vec4<f32>, i32(256)>;

fn gaussian_read_0( at_13 : vec2<u32>,  m_11 : ptr<function, MaskParams_std140_0>) -> f32
{
    var last_0 : vec2<u32> = vec2<u32>((*m_11).input_width_0, (*m_11).input_height_0) - vec2<u32>(u32(1));
    var _S211 : u32 = at_13.x;
    var _S212 : vec3<u32> = vec3<u32>(max(_S211, u32(1)) - u32(1), _S211, min(_S211 + u32(1), last_0.x));
    var _S213 : u32 = at_13.y;
    var _S214 : vec3<u32> = vec3<u32>(max(_S213, u32(1)) - u32(1), _S213, min(_S213 + u32(1), last_0.y));
    var i_17 : u32 = u32(0);
    var luminance_0 : f32 = 0.0f;
    loop
    {
        if((i_17 < u32(3)))
        {
        }
        else
        {
            break;
        }
        var _S215 : vec3<f32>;
        if(i_17 == u32(1))
        {
            _S215 = vec3<f32>(0.12440191209316254f, 0.19617225229740143f, 0.12440191209316254f);
        }
        else
        {
            _S215 = vec3<f32>(0.076555021107196808f, 0.12440191209316254f, 0.076555021107196808f);
        }
        var j_0 : u32 = u32(0);
        loop
        {
            if((j_0 < u32(3)))
            {
            }
            else
            {
                break;
            }
            var _S216 : f32 = input_mask_0(vec2<u32>(_S212[j_0], _S214[i_17]), &((*m_11)));
            var luminance_1 : f32 = luminance_0 + _S216 * _S215[j_0];
            j_0 = j_0 + u32(1);
            luminance_0 = luminance_1;
        }
        i_17 = i_17 + u32(1);
    }
    return luminance_0;
}

@compute
@workgroup_size(16, 16, 1)
fn mask_at(@builtin(workgroup_id) group_2 : vec3<u32>, @builtin(local_invocation_id) local_1 : vec3<u32>, @builtin(local_invocation_index) index_2 : u32)
{
    var _S217 : MaskParams_std140_0 = params_0.mask_0;
    var size_1 : vec2<u32> = vec2<u32>(_S217.input_width_0, _S217.input_height_0);
    var _S218 : vec2<u32> = vec2<u32>(u32(64));
    var groups_0 : vec2<u32> = (size_1 + _S218 - vec2<u32>(u32(1))) / _S218;
    var _S219 : u32 = groups_0.x;
    var _S220 : u32 = group_2.y * _S219 + group_2.x;
    var _S221 : vec2<u32> = group_2.xy * _S218 + local_1.xy;
    var p_0 : u32 = u32(0);
    loop
    {
        if((p_0 < u32(2)))
        {
        }
        else
        {
            break;
        }
        var kind_1 : u32 = places_1.places_0.data_0[p_0].kind_0.x;
        var from_0 : vec2<u32> = places_1.places_0.data_0[p_0].bounds_0.xy;
        var _S222 : vec2<u32> = min(places_1.places_0.data_0[p_0].bounds_0.zw, size_1);
        const _S223 : vec4<f32> = vec4<f32>(0.0f, 3.4028234663852886e+38f, -3.4028234663852886e+38f, 0.0f);
        var _S224 : bool = kind_1 == u32(2);
        var stride_1 : u32;
        var zones_1 : vec4<f32>;
        var _S225 : bool;
        if(_S224)
        {
            var zones_2 : vec4<f32> = _S223;
            stride_1 = u32(0);
            loop
            {
                if((stride_1 < u32(4)))
                {
                }
                else
                {
                    break;
                }
                zones_1 = zones_2;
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
                    var at_14 : vec2<u32> = _S221 + vec2<u32>(bx_1, stride_1) * vec2<u32>(u32(16));
                    if((all(((at_14 >= from_0)))))
                    {
                        _S225 = (all(((at_14 < _S222))));
                    }
                    else
                    {
                        _S225 = false;
                    }
                    if(_S225)
                    {
                        var _S226 : f32 = input_mask_0(at_14, &(_S217));
                        var zone_0 : f32 = log2(_S226);
                        zones_1 = joined_0(zones_1, vec4<f32>(zone_0, zone_0, zone_0, 1.0f));
                    }
                    bx_1 = bx_1 + u32(1);
                }
                var _S227 : u32 = stride_1 + u32(1);
                zones_2 = zones_1;
                stride_1 = _S227;
            }
            zones_1 = zones_2;
        }
        else
        {
            zones_1 = _S223;
        }
        shared_zones_0[index_2] = zones_1;
        workgroupBarrier();
        stride_1 = u32(128);
        loop
        {
            if((stride_1 > u32(0)))
            {
            }
            else
            {
                break;
            }
            if((index_2 < stride_1))
            {
                shared_zones_0[index_2] = joined_0(shared_zones_0[index_2], shared_zones_0[index_2 + stride_1]);
            }
            workgroupBarrier();
            stride_1 = stride_1 / u32(2);
        }
        if(index_2 == u32(0))
        {
            var total_1 : vec4<f32> = shared_zones_0[i32(0)];
            var _S228 : f32 = shared_zones_0[i32(0)].w;
            if((_S228 > 0.0f))
            {
                var at_15 : u32 = u32(4) + (p_0 * _S219 * groups_0.y + _S220) * u32(4);
                atomicStore(&(counts_0[at_15]), u32(_S228));
                atomicStore(&(counts_0[at_15 + u32(1)]), (bitcast<u32>((total_1.x))));
                atomicStore(&(counts_0[at_15 + u32(2)]), (bitcast<u32>((total_1.y))));
                atomicStore(&(counts_0[at_15 + u32(3)]), (bitcast<u32>((total_1.z))));
            }
            if(_S220 == u32(0))
            {
                var header_0 : u32 = p_0 * u32(2);
                if(_S224)
                {
                    atomicStore(&(counts_0[header_0]), u32(2));
                }
                if(kind_1 == u32(1))
                {
                    _S225 = (all(((from_0 < size_1))));
                }
                else
                {
                    _S225 = false;
                }
                if(_S225)
                {
                    atomicStore(&(counts_0[header_0]), u32(1));
                    var _S229 : f32 = gaussian_read_0(from_0, &(_S217));
                    atomicStore(&(counts_0[header_0 + u32(1)]), (bitcast<u32>((_S229))));
                }
            }
        }
        p_0 = p_0 + u32(1);
    }
    return;
}

struct DiffPair_Bands_0
{
     primal_0 : Bands_0,
     differential_0 : Bands_0,
};

fn _S230( _S231 : vec3<f32>,  _S232 : Gaussians_0,  _S233 : ptr<function, DiffPair_Bands_0>,  _S234 : vec3<f32>)
{
    var _S235 : s_paramCtx_s_bwdCallableCtx_toneequal_0;
    _S235.value0_3 = _S231;
    _S235.value1_1 = _S232;
    _S235.value2_1.weights_low_0 = params_0.tone_equal_0.weights_low_0;
    _S235.value2_1.weights_high_0 = params_0.tone_equal_0.weights_high_0;
    _S235.value2_1.direction0_low_0 = params_0.tone_equal_0.direction0_low_0;
    _S235.value2_1.direction0_high_0 = params_0.tone_equal_0.direction0_high_0;
    _S235.value2_1.direction1_low_0 = params_0.tone_equal_0.direction1_low_0;
    _S235.value2_1.direction1_high_0 = params_0.tone_equal_0.direction1_high_0;
    _S235.value2_1.direction2_low_0 = params_0.tone_equal_0.direction2_low_0;
    _S235.value2_1.direction2_high_0 = params_0.tone_equal_0.direction2_high_0;
    _S235.value2_1.direction3_low_0 = params_0.tone_equal_0.direction3_low_0;
    _S235.value2_1.direction3_high_0 = params_0.tone_equal_0.direction3_high_0;
    _S235.value2_1.inverse_denominator_0 = params_0.tone_equal_0.inverse_denominator_0;
    _S235.value2_1.zones_0 = params_0.tone_equal_0.zones_0;
    _S235.value2_1.pad1_0 = params_0.tone_equal_0.pad1_0;
    _S235.value2_1.pad2_0 = params_0.tone_equal_0.pad2_0;
    _S235.value3_0 = (*_S233).primal_0;
    var _S236 : s_bwdCallableCtx_toneequal_0 = s_bwdCallableCtx_toneequal_0( _S235 );
    var _S237 : Bands_0 = (*_S233).differential_0;
    s_bwdProp_toneequal_0(_S236, &(_S237), _S234);
    (*_S233).differential_0 = _S237;
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn toneequal_backward(@builtin(global_invocation_id) id_9 : vec3<u32>)
{
    var _S238 : u32 = id_9.x;
    var _S239 : bool;
    if((_S238 >= (params_0.pass_0.width_0)))
    {
        _S239 = true;
    }
    else
    {
        _S239 = ((id_9.y) >= (params_0.pass_0.height_0));
    }
    if(_S239)
    {
        return;
    }
    var i_18 : u32 = id_9.y * params_0.pass_0.width_0 + _S238;
    var rgb_7 : vec3<f32> = input_0[i_18].xyz;
    var _S240 : Bands_0 = Bands_x24_syn_dzero_0();
    var t_12 : DiffPair_Bands_0;
    t_12.primal_0 = Bands_x24init_0(0.0f, 0.0f, 0.0f, 0.0f);
    t_12.differential_0 = _S240;
    var _S241 : vec2<u32> = place_0(id_9);
    var _S242 : MaskParams_std140_0 = params_0.mask_0;
    var _S243 : f32 = mask_exposure_0(rgb_7, _S241, &(_S242));
    _S230(rgb_7, gaussians_0(_S243), &(t_12), derivative_in_0[i_18].xyz);
    derivative_out_0[i_18] = vec4<f32>(t_12.differential_0.t0_0, t_12.differential_0.t1_0, t_12.differential_0.t2_0, t_12.differential_0.t3_0);
    return;
}

struct DiffPair_vectorx3Cfloatx2C3x3E_0
{
     primal_0 : vec3<f32>,
     differential_0 : vec3<f32>,
};

fn s_fwd_correction_0( _S244 : Gaussians_0,  _S245 : DiffPair_Bands_0) -> DiffPair_float_0
{
    var _S246 : vec4<f32> = vec4<f32>(_S245.primal_0.t0_0);
    var _S247 : vec4<f32> = vec4<f32>(_S245.differential_0.t0_0);
    var _S248 : vec4<f32> = vec4<f32>(_S245.primal_0.t1_0);
    var _S249 : vec4<f32> = vec4<f32>(_S245.differential_0.t1_0);
    var _S250 : vec4<f32> = vec4<f32>(_S245.primal_0.t2_0);
    var _S251 : vec4<f32> = vec4<f32>(_S245.differential_0.t2_0);
    var _S252 : vec4<f32> = vec4<f32>(_S245.primal_0.t3_0);
    var _S253 : vec4<f32> = vec4<f32>(_S245.differential_0.t3_0);
    var _S254 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( params_0.tone_equal_0.weights_low_0 + _S246 * params_0.tone_equal_0.direction0_low_0 + _S248 * params_0.tone_equal_0.direction1_low_0 + _S250 * params_0.tone_equal_0.direction2_low_0 + _S252 * params_0.tone_equal_0.direction3_low_0, _S247 * params_0.tone_equal_0.direction0_low_0 + _S249 * params_0.tone_equal_0.direction1_low_0 + _S251 * params_0.tone_equal_0.direction2_low_0 + _S253 * params_0.tone_equal_0.direction3_low_0 );
    var _S255 : vec4<f32> = vec4<f32>(0.0f);
    var _S256 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S244.low_6, _S255 );
    var _S257 : DiffPair_float_0 = _d_dot_1(_S254, _S256);
    var _S258 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( params_0.tone_equal_0.weights_high_0 + _S246 * params_0.tone_equal_0.direction0_high_0 + _S248 * params_0.tone_equal_0.direction1_high_0 + _S250 * params_0.tone_equal_0.direction2_high_0 + _S252 * params_0.tone_equal_0.direction3_high_0, _S247 * params_0.tone_equal_0.direction0_high_0 + _S249 * params_0.tone_equal_0.direction1_high_0 + _S251 * params_0.tone_equal_0.direction2_high_0 + _S253 * params_0.tone_equal_0.direction3_high_0 );
    var _S259 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S244.high_6, _S255 );
    var _S260 : DiffPair_float_0 = _d_dot_1(_S258, _S259);
    var _S261 : DiffPair_float_0 = DiffPair_float_0( _S257.primal_0 + _S260.primal_0, _S257.differential_0 + _S260.differential_0 );
    var _S262 : DiffPair_float_0 = DiffPair_float_0( 0.25f, 0.0f );
    var _S263 : DiffPair_float_0 = DiffPair_float_0( 4.0f, 0.0f );
    var _S264 : DiffPair_float_0 = _d_clamp_1(_S261, _S262, _S263);
    var _S265 : DiffPair_float_0 = DiffPair_float_0( _S264.primal_0, _S264.differential_0 );
    return _S265;
}

fn s_fwd_toneequal_0( _S266 : vec3<f32>,  _S267 : Gaussians_0,  _S268 : DiffPair_Bands_0) -> DiffPair_vectorx3Cfloatx2C3x3E_0
{
    var _S269 : DiffPair_Bands_0 = DiffPair_Bands_0( _S268.primal_0, _S268.differential_0 );
    var _S270 : DiffPair_float_0 = s_fwd_correction_0(_S267, _S269);
    var _S271 : DiffPair_vectorx3Cfloatx2C3x3E_0 = DiffPair_vectorx3Cfloatx2C3x3E_0( _S266 * vec3<f32>(_S270.primal_0), vec3<f32>(_S270.differential_0) * _S266 );
    return _S271;
}

@compute
@workgroup_size(16, 16, 1)
fn toneequal_forward_diff(@builtin(global_invocation_id) id_10 : vec3<u32>)
{
    var _S272 : u32 = id_10.x;
    var _S273 : bool;
    if((_S272 >= (params_0.pass_0.width_0)))
    {
        _S273 = true;
    }
    else
    {
        _S273 = ((id_10.y) >= (params_0.pass_0.height_0));
    }
    if(_S273)
    {
        return;
    }
    var i_19 : u32 = id_10.y * params_0.pass_0.width_0 + _S272;
    var rgb_8 : vec3<f32> = input_0[i_19].xyz;
    var v_0 : vec4<f32> = derivative_in_0[i_19];
    var settings_0 : Bands_0 = Bands_x24init_0(0.0f, 0.0f, 0.0f, 0.0f);
    var direction_0 : Bands_0;
    direction_0.t0_0 = v_0.x;
    direction_0.t1_0 = v_0.y;
    direction_0.t2_0 = v_0.z;
    direction_0.t3_0 = v_0.w;
    var _S274 : vec2<u32> = place_0(id_10);
    var _S275 : MaskParams_std140_0 = params_0.mask_0;
    var _S276 : f32 = mask_exposure_0(rgb_8, _S274, &(_S275));
    var _S277 : DiffPair_Bands_0 = DiffPair_Bands_0( settings_0, direction_0 );
    derivative_out_0[i_19] = vec4<f32>(s_fwd_toneequal_0(rgb_8, gaussians_0(_S276), _S277).differential_0, 0.0f);
    return;
}

