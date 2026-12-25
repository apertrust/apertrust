// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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

// Generated from slang/lens.slang by tools/build-kernels.sh. Do not edit.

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

struct LensParams_std140_0
{
    @align(16) w2_0 : f32,
    @align(4) h2_0 : f32,
    @align(8) r_0 : f32,
    @align(4) inv_scale_md_0 : f32,
    @align(16) output_origin_0 : vec2<u32>,
    @align(8) input_origin_0 : vec2<u32>,
    @align(16) input_size_0 : vec2<u32>,
    @align(8) nc_0 : u32,
    @align(4) flags_0 : u32,
    @align(16) bounds_0 : vec4<u32>,
    @align(16) interpolator_0 : u32,
    @align(4) reserved0_1 : u32,
    @align(8) reserved1_1 : u32,
    @align(4) reserved2_0 : u32,
    @align(16) tangents_0 : array<vec4<f32>, i32(80)>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) lens_0 : LensParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(3) @group(0) var<storage, read> table_0 : array<f32>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

struct DiffPair_float_0
{
     primal_0 : f32,
     differential_0 : f32,
};

fn _d_clamp_0( dpx_0 : DiffPair_float_0,  dpMin_0 : DiffPair_float_0,  dpMax_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S1 : f32 = clamp(dpx_0.primal_0, dpMin_0.primal_0, dpMax_0.primal_0);
    var _S2 : bool;
    if(((dpx_0.primal_0) >= (dpMin_0.primal_0)))
    {
        _S2 = ((dpx_0.primal_0) <= (dpMax_0.primal_0));
    }
    else
    {
        _S2 = false;
    }
    var _S3 : f32;
    if(_S2)
    {
        _S3 = dpx_0.differential_0;
    }
    else
    {
        if(((dpx_0.primal_0) < (dpMin_0.primal_0)))
        {
            _S3 = dpMin_0.differential_0;
        }
        else
        {
            _S3 = dpMax_0.differential_0;
        }
    }
    var _S4 : DiffPair_float_0 = DiffPair_float_0( _S1, _S3 );
    return _S4;
}

fn _d_abs_0( dpx_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S5 : DiffPair_float_0 = DiffPair_float_0( abs(dpx_1.primal_0), select(select(-1.0f, 0.0f, (dpx_1.primal_0) == 0.0f), 1.0f, ((dpx_1.primal_0) > 0.0f)) * dpx_1.differential_0 );
    return _S5;
}

struct DiffPair_vectorx3Cfloatx2C2x3E_0
{
     primal_0 : vec2<f32>,
     differential_0 : vec2<f32>,
};

fn _d_clamp_vector_0( dpx_2 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpy_0 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpz_0 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S6 : DiffPair_float_0 = DiffPair_float_0( dpx_2.primal_0[i32(0)], dpx_2.differential_0[i32(0)] );
    var _S7 : DiffPair_float_0 = DiffPair_float_0( dpy_0.primal_0[i32(0)], dpy_0.differential_0[i32(0)] );
    var _S8 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(0)], dpz_0.differential_0[i32(0)] );
    var dp_elem_0 : DiffPair_float_0 = _d_clamp_0(_S6, _S7, _S8);
    var result_0 : vec2<f32>;
    result_0[i32(0)] = dp_elem_0.primal_0;
    var d_result_0 : vec2<f32>;
    d_result_0[i32(0)] = dp_elem_0.differential_0;
    var _S9 : DiffPair_float_0 = DiffPair_float_0( dpx_2.primal_0[i32(1)], dpx_2.differential_0[i32(1)] );
    var _S10 : DiffPair_float_0 = DiffPair_float_0( dpy_0.primal_0[i32(1)], dpy_0.differential_0[i32(1)] );
    var _S11 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(1)], dpz_0.differential_0[i32(1)] );
    var dp_elem_1 : DiffPair_float_0 = _d_clamp_0(_S9, _S10, _S11);
    result_0[i32(1)] = dp_elem_1.primal_0;
    d_result_0[i32(1)] = dp_elem_1.differential_0;
    var _S12 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( result_0, d_result_0 );
    return _S12;
}

fn _d_max_0( dpx_3 : DiffPair_float_0,  dpy_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S13 : f32 = max(dpx_3.primal_0, dpy_1.primal_0);
    var _S14 : f32;
    if(((dpx_3.primal_0) > (dpy_1.primal_0)))
    {
        _S14 = dpx_3.differential_0;
    }
    else
    {
        if(((dpx_3.primal_0) < (dpy_1.primal_0)))
        {
            _S14 = dpy_1.differential_0;
        }
        else
        {
            _S14 = 0.5f * (dpx_3.differential_0 + dpy_1.differential_0);
        }
    }
    var _S15 : DiffPair_float_0 = DiffPair_float_0( _S13, _S14 );
    return _S15;
}

fn hypot_refined_0( x_0 : f32,  y_0 : f32) -> f32
{
    var ax_0 : f32 = abs(x_0);
    var ay_0 : f32 = abs(y_0);
    var _S16 : f32 = max(ax_0, ay_0);
    var _S17 : f32 = min(ax_0, ay_0);
    if(_S16 == 0.0f)
    {
        return 0.0f;
    }
    var aa_0 : f32 = _S16 * _S16;
    var bb_0 : f32 = _S17 * _S17;
    var s_0 : f32 = aa_0 + bb_0;
    var h_0 : f32 = sqrt(s_0);
    return fma(fma(- h_0, h_0, s_0) + (aa_0 - s_0 + bb_0 + (fma(_S16, _S16, - aa_0) + fma(_S17, _S17, - bb_0))), 0.5f / h_0, h_0);
}

struct Segment_0
{
     start_0 : u32,
     inside_0 : bool,
};

fn segment_0( xs_0 : u32,  n_0 : u32,  x_1 : f32) -> Segment_0
{
    var s_1 : Segment_0;
    s_1.start_0 = u32(0);
    s_1.inside_0 = false;
    if((x_1 < table_0[xs_0]))
    {
        return s_1;
    }
    s_1.start_0 = n_0 - u32(1);
    var i_0 : u32 = u32(1);
    loop
    {
        if((i_0 < n_0))
        {
        }
        else
        {
            break;
        }
        var _S18 : u32 = xs_0 + i_0;
        var x0_0 : f32 = table_0[_S18 - u32(1)];
        var x1_0 : f32 = table_0[_S18];
        var _S19 : bool;
        if((x_1 >= x0_0))
        {
            _S19 = (x_1 <= x1_0);
        }
        else
        {
            _S19 = false;
        }
        if(_S19)
        {
            s_1.start_0 = i_0 - u32(1);
            s_1.inside_0 = x1_0 != x0_0;
            break;
        }
        i_0 = i_0 + u32(1);
    }
    return s_1;
}

fn entry_0( at_0 : u32,  slots_0 : vec4<f32>) -> f32
{
    return table_0[at_0];
}

fn tangent_0( at_1 : u32) -> vec4<f32>
{
    var row_0 : u32 = at_1 / u32(16);
    if(row_0 == u32(4))
    {
        return vec4<f32>(0.0f);
    }
    var tangent_row_0 : u32;
    if(row_0 == u32(5))
    {
        tangent_row_0 = u32(4);
    }
    else
    {
        tangent_row_0 = row_0;
    }
    var i_1 : u32 = at_1 % u32(16);
    var element_0 : u32 = tangent_row_0 * u32(4) + i_1 / u32(4);
    var lane_0 : u32 = i_1 % u32(4);
    return vec4<f32>(params_0.lens_0.tangents_0[element_0][lane_0], params_0.lens_0.tangents_0[u32(20) + element_0][lane_0], params_0.lens_0.tangents_0[u32(40) + element_0][lane_0], params_0.lens_0.tangents_0[u32(60) + element_0][lane_0]);
}

struct DiffPair_vectorx3Cfloatx2C4x3E_0
{
     primal_0 : vec4<f32>,
     differential_0 : vec4<f32>,
};

fn entry_forward_0( at_2 : u32,  slots_1 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S20 : DiffPair_float_0 = DiffPair_float_0( table_0[at_2], dot(tangent_0(at_2), slots_1.differential_0) );
    return _S20;
}

fn fused_0( a_0 : f32,  b_0 : f32,  c_0 : f32) -> f32
{
    return fma(a_0, b_0, c_0);
}

fn fused_forward_0( a_1 : DiffPair_float_0,  b_1 : DiffPair_float_0,  c_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S21 : DiffPair_float_0 = DiffPair_float_0( fma(a_1.primal_0, b_1.primal_0, c_1.primal_0), a_1.differential_0 * b_1.primal_0 + a_1.primal_0 * b_1.differential_0 + c_1.differential_0 );
    return _S21;
}

fn spline_0( xs_1 : u32,  ys_0 : u32,  n_1 : u32,  x_2 : f32,  slots_2 : vec4<f32>) -> f32
{
    var _S22 : u32 = xs_1 * u32(16);
    var s_2 : Segment_0 = segment_0(_S22, n_1, x_2);
    var next_0 : u32;
    if(s_2.inside_0)
    {
        next_0 = s_2.start_0 + u32(1);
    }
    else
    {
        next_0 = s_2.start_0;
    }
    var x0_1 : f32 = entry_0(_S22 + s_2.start_0, slots_2);
    var x1_1 : f32 = entry_0(_S22 + next_0, slots_2);
    var _S23 : u32 = ys_0 * u32(16);
    var y0_0 : f32 = entry_0(_S23 + s_2.start_0, slots_2);
    var y1_0 : f32 = entry_0(_S23 + next_0, slots_2);
    var width_1 : f32;
    if(s_2.inside_0)
    {
        width_1 = x1_1 - x0_1;
    }
    else
    {
        width_1 = 1.0f;
    }
    var dydx_0 : f32 = (y1_0 - y0_0) / width_1;
    if(s_2.inside_0)
    {
        width_1 = fused_0(x_2 - x0_1, dydx_0, y0_0);
    }
    else
    {
        width_1 = y0_0;
    }
    return width_1;
}

fn s_fwd_spline_0( xs_2 : u32,  ys_1 : u32,  n_2 : u32,  x_3 : f32,  dpslots_0 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S24 : u32 = xs_2 * u32(16);
    var s_3 : Segment_0 = segment_0(_S24, n_2, x_3);
    var next_1 : u32;
    if(s_3.inside_0)
    {
        next_1 = s_3.start_0 + u32(1);
    }
    else
    {
        next_1 = s_3.start_0;
    }
    var _S25 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( dpslots_0.primal_0, dpslots_0.differential_0 );
    var _S26 : DiffPair_float_0 = entry_forward_0(_S24 + s_3.start_0, _S25);
    var _S27 : DiffPair_float_0 = entry_forward_0(_S24 + next_1, _S25);
    var _S28 : u32 = ys_1 * u32(16);
    var _S29 : DiffPair_float_0 = entry_forward_0(_S28 + s_3.start_0, _S25);
    var _S30 : DiffPair_float_0 = entry_forward_0(_S28 + next_1, _S25);
    var width_2 : f32;
    var s_diff_width_0 : f32;
    if(s_3.inside_0)
    {
        var _S31 : f32 = _S27.differential_0 - _S26.differential_0;
        width_2 = _S27.primal_0 - _S26.primal_0;
        s_diff_width_0 = _S31;
    }
    else
    {
        width_2 = 1.0f;
        s_diff_width_0 = 0.0f;
    }
    var _S32 : f32 = _S30.primal_0 - _S29.primal_0;
    var dydx_1 : f32 = _S32 / width_2;
    var s_diff_dydx_0 : f32 = ((_S30.differential_0 - _S29.differential_0) * width_2 - _S32 * s_diff_width_0) / (width_2 * width_2);
    if(s_3.inside_0)
    {
        var _S33 : DiffPair_float_0 = DiffPair_float_0( x_3 - _S26.primal_0, 0.0f - _S26.differential_0 );
        var _S34 : DiffPair_float_0 = DiffPair_float_0( dydx_1, s_diff_dydx_0 );
        var _S35 : DiffPair_float_0 = DiffPair_float_0( _S29.primal_0, _S29.differential_0 );
        var _S36 : DiffPair_float_0 = fused_forward_0(_S33, _S34, _S35);
        width_2 = _S36.primal_0;
        s_diff_width_0 = _S36.differential_0;
    }
    else
    {
        width_2 = _S29.primal_0;
        s_diff_width_0 = _S29.differential_0;
    }
    var _S37 : DiffPair_float_0 = DiffPair_float_0( width_2, s_diff_width_0 );
    return _S37;
}

fn brightness_0( _S38 : i32,  _S39 : i32,  _S40 : vec4<f32>) -> f32
{
    return max(9.9999997473787516e-05f, spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S38) - params_0.lens_0.w2_0, f32(_S39) - params_0.lens_0.h2_0), _S40));
}

@compute
@workgroup_size(16, 16, 1)
fn vignette(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S41 : u32 = id_0.x;
    var _S42 : bool;
    if((_S41 >= (params_0.pass_0.width_0)))
    {
        _S42 = true;
    }
    else
    {
        _S42 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S42)
    {
        return;
    }
    var i_2 : u32 = id_0.y * params_0.lens_0.input_size_0.x + _S41;
    var _S43 : vec2<i32> = vec2<i32>(params_0.lens_0.input_origin_0 + id_0.xy);
    output_0[i_2] = input_0[i_2] / vec4<f32>(brightness_0(_S43.x, _S43.y, vec4<f32>(0.0f)));
    return;
}

fn width_3( itor_0 : i32) -> i32
{
    switch(itor_0)
    {
    case i32(0):
        {
            return i32(1);
        }
    case i32(3):
        {
            return i32(3);
        }
    default :
        {
            return i32(2);
        }
    }
}

fn bilinear_0( v_0 : f32) -> f32
{
    return 1.0f - abs(v_0);
}

fn s_fwd_bilinear_0( dpv_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S44 : DiffPair_float_0 = DiffPair_float_0( dpv_0.primal_0, dpv_0.differential_0 );
    var _S45 : DiffPair_float_0 = _d_abs_0(_S44);
    var _S46 : DiffPair_float_0 = DiffPair_float_0( 1.0f - _S45.primal_0, 0.0f - _S45.differential_0 );
    return _S46;
}

fn bicubic_0( v_1 : f32) -> f32
{
    var a_2 : f32 = abs(v_1);
    var t2_0 : f32 = v_1 * v_1;
    var t5_0 : f32 = 5.0f * a_2;
    var r12_0 : f32 = (a_2 * (t5_0 - 8.0f - t2_0) + 4.0f) * 0.5f;
    var r01_0 : f32 = ((3.0f * t2_0 - t5_0) * a_2 + 2.0f) * 0.5f;
    var _S47 : f32;
    if((a_2 <= 1.0f))
    {
        _S47 = r01_0;
    }
    else
    {
        _S47 = r12_0;
    }
    return _S47;
}

fn s_fwd_bicubic_0( dpv_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S48 : DiffPair_float_0 = DiffPair_float_0( dpv_1.primal_0, dpv_1.differential_0 );
    var _S49 : DiffPair_float_0 = _d_abs_0(_S48);
    var t2_1 : f32 = dpv_1.primal_0 * dpv_1.primal_0;
    var _S50 : f32 = dpv_1.differential_0 * dpv_1.primal_0;
    var s_diff_t2_0 : f32 = _S50 + _S50;
    var t5_1 : f32 = 5.0f * _S49.primal_0;
    var _S51 : f32 = _S49.differential_0 * 5.0f;
    var _S52 : f32 = t5_1 - 8.0f - t2_1;
    var r12_1 : f32 = (_S49.primal_0 * _S52 + 4.0f) * 0.5f;
    var _S53 : f32 = (_S49.differential_0 * _S52 + (_S51 - s_diff_t2_0) * _S49.primal_0) * 0.5f;
    var _S54 : f32 = 3.0f * t2_1 - t5_1;
    var r01_1 : f32 = (_S54 * _S49.primal_0 + 2.0f) * 0.5f;
    var _S55 : f32 = ((s_diff_t2_0 * 3.0f - _S51) * _S49.primal_0 + _S49.differential_0 * _S54) * 0.5f;
    var _S56 : f32;
    var _S57 : f32;
    if(((_S49.primal_0) <= 1.0f))
    {
        _S56 = r01_1;
        _S57 = _S55;
    }
    else
    {
        _S56 = r12_1;
        _S57 = _S53;
    }
    var _S58 : DiffPair_float_0 = DiffPair_float_0( _S56, _S57 );
    return _S58;
}

fn sin_fast_0( x_4 : f32) -> f32
{
    var scaled_0 : f32 = 0.40528470277786255f * x_4 * (3.1415927410125732f - abs(x_4));
    return scaled_0 * (0.22499999403953552f * (abs(scaled_0) - 1.0f) + 1.0f);
}

fn s_fwd_sin_fast_0( dpx_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S59 : f32 = 0.40528470277786255f * dpx_4.primal_0;
    var _S60 : DiffPair_float_0 = DiffPair_float_0( dpx_4.primal_0, dpx_4.differential_0 );
    var _S61 : DiffPair_float_0 = _d_abs_0(_S60);
    var _S62 : f32 = 3.1415927410125732f - _S61.primal_0;
    var scaled_1 : f32 = _S59 * _S62;
    var s_diff_scaled_0 : f32 = dpx_4.differential_0 * 0.40528470277786255f * _S62 + (0.0f - _S61.differential_0) * _S59;
    var _S63 : DiffPair_float_0 = DiffPair_float_0( scaled_1, s_diff_scaled_0 );
    var _S64 : DiffPair_float_0 = _d_abs_0(_S63);
    var _S65 : f32 = 0.22499999403953552f * (_S64.primal_0 - 1.0f) + 1.0f;
    var _S66 : DiffPair_float_0 = DiffPair_float_0( scaled_1 * _S65, s_diff_scaled_0 * _S65 + _S64.differential_0 * 0.22499999403953552f * scaled_1 );
    return _S66;
}

fn lanczos_0( w_0 : f32,  v_2 : f32) -> f32
{
    var a_3 : i32 = i32(v_2);
    var r_1 : f32 = v_2 - f32(a_3);
    var sign_0 : f32;
    if(((a_3 & (i32(1)))) != i32(0))
    {
        sign_0 = -1.0f;
    }
    else
    {
        sign_0 = 1.0f;
    }
    return (w_0 * sign_0 * sin_fast_0(3.1415927410125732f * r_1) * sin_fast_0(3.1415927410125732f * v_2 / w_0) + 9.99999971718068537e-10f) / (9.8696050643920898f * v_2 * v_2 + 9.99999971718068537e-10f);
}

fn s_fwd_lanczos_0( w_1 : f32,  dpv_2 : DiffPair_float_0) -> DiffPair_float_0
{
    var a_4 : i32 = i32(dpv_2.primal_0);
    var r_2 : f32 = dpv_2.primal_0 - f32(a_4);
    var sign_1 : f32;
    if(((a_4 & (i32(1)))) != i32(0))
    {
        sign_1 = -1.0f;
    }
    else
    {
        sign_1 = 1.0f;
    }
    var _S67 : f32 = w_1 * sign_1;
    var _S68 : f32 = dpv_2.differential_0 * 3.1415927410125732f;
    var _S69 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * r_2, _S68 );
    var _S70 : DiffPair_float_0 = s_fwd_sin_fast_0(_S69);
    var _S71 : f32 = _S67 * _S70.primal_0;
    var _S72 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * dpv_2.primal_0 / w_1, _S68 / w_1 );
    var _S73 : DiffPair_float_0 = s_fwd_sin_fast_0(_S72);
    var num_0 : f32 = _S71 * _S73.primal_0 + 9.99999971718068537e-10f;
    var _S74 : f32 = 9.8696050643920898f * dpv_2.primal_0;
    var denom_0 : f32 = _S74 * dpv_2.primal_0 + 9.99999971718068537e-10f;
    var _S75 : DiffPair_float_0 = DiffPair_float_0( num_0 / denom_0, ((_S70.differential_0 * _S67 * _S73.primal_0 + _S73.differential_0 * _S71) * denom_0 - num_0 * (dpv_2.differential_0 * 9.8696050643920898f * dpv_2.primal_0 + dpv_2.differential_0 * _S74)) / (denom_0 * denom_0) );
    return _S75;
}

fn tap_0( itor_1 : i32,  v_3 : f32) -> f32
{
    switch(itor_1)
    {
    case i32(0):
        {
            return bilinear_0(v_3);
        }
    case i32(1):
        {
            return bicubic_0(v_3);
        }
    case i32(2):
        {
            return lanczos_0(2.0f, v_3);
        }
    default :
        {
            return lanczos_0(3.0f, v_3);
        }
    }
}

fn s_fwd_tap_0( itor_2 : i32,  dpv_3 : DiffPair_float_0) -> DiffPair_float_0
{
    switch(itor_2)
    {
    case i32(0):
        {
            var _S76 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S77 : DiffPair_float_0 = s_fwd_bilinear_0(_S76);
            var _S78 : DiffPair_float_0 = DiffPair_float_0( _S77.primal_0, _S77.differential_0 );
            return _S78;
        }
    case i32(1):
        {
            var _S79 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S80 : DiffPair_float_0 = s_fwd_bicubic_0(_S79);
            var _S81 : DiffPair_float_0 = DiffPair_float_0( _S80.primal_0, _S80.differential_0 );
            return _S81;
        }
    case i32(2):
        {
            var _S82 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S83 : DiffPair_float_0 = s_fwd_lanczos_0(2.0f, _S82);
            var _S84 : DiffPair_float_0 = DiffPair_float_0( _S83.primal_0, _S83.differential_0 );
            return _S84;
        }
    default :
        {
            var _S85 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S86 : DiffPair_float_0 = s_fwd_lanczos_0(3.0f, _S85);
            var _S87 : DiffPair_float_0 = DiffPair_float_0( _S86.primal_0, _S86.differential_0 );
            return _S87;
        }
    }
}

fn taps_0( itor_3 : i32,  t_0 : f32,  k_0 : ptr<function, array<f32, i32(6)>>,  first_0 : ptr<function, i32>) -> f32
{
    var w_2 : i32 = width_3(itor_3);
    var _S88 : i32 = i32(floor(t_0)) - w_2 + i32(1);
    (*first_0) = _S88;
    var _S89 : f32 = t_0 - f32(_S88);
    var _S90 : i32 = i32(2) * w_2;
    var _S91 : f32;
    if((i32(0) < _S90))
    {
        _S91 = tap_0(itor_3, _S89);
    }
    else
    {
        _S91 = 0.0f;
    }
    (*k_0)[i32(0)] = _S91;
    var _S92 : f32;
    if((i32(1) < _S90))
    {
        _S92 = tap_0(itor_3, _S89 - 1.0f);
    }
    else
    {
        _S92 = 0.0f;
    }
    (*k_0)[i32(1)] = _S92;
    var norm_0 : f32 = _S91 + _S92;
    if((i32(2) < _S90))
    {
        _S91 = tap_0(itor_3, _S89 - 2.0f);
    }
    else
    {
        _S91 = 0.0f;
    }
    (*k_0)[i32(2)] = _S91;
    var norm_1 : f32 = norm_0 + _S91;
    if((i32(3) < _S90))
    {
        _S91 = tap_0(itor_3, _S89 - 3.0f);
    }
    else
    {
        _S91 = 0.0f;
    }
    (*k_0)[i32(3)] = _S91;
    var norm_2 : f32 = norm_1 + _S91;
    if((i32(4) < _S90))
    {
        _S91 = tap_0(itor_3, _S89 - 4.0f);
    }
    else
    {
        _S91 = 0.0f;
    }
    (*k_0)[i32(4)] = _S91;
    var norm_3 : f32 = norm_2 + _S91;
    if((i32(5) < _S90))
    {
        _S91 = tap_0(itor_3, _S89 - 5.0f);
    }
    else
    {
        _S91 = 0.0f;
    }
    (*k_0)[i32(5)] = _S91;
    var norm_4 : f32 = norm_3 + _S91;
    var _S93 : bool;
    if(itor_3 == i32(0))
    {
        _S93 = true;
    }
    else
    {
        _S93 = itor_3 == i32(1);
    }
    if(_S93)
    {
        _S91 = 1.0f;
    }
    else
    {
        _S91 = norm_4;
    }
    return _S91;
}

struct DiffPair_arrayx3Cfloatx2C6x3E_0
{
     primal_0 : array<f32, i32(6)>,
     differential_0 : array<f32, i32(6)>,
};

fn s_fwd_taps_0( itor_4 : i32,  dpt_0 : DiffPair_float_0,  dpk_0 : ptr<function, DiffPair_arrayx3Cfloatx2C6x3E_0>,  first_1 : ptr<function, i32>) -> DiffPair_float_0
{
    var w_3 : i32 = width_3(itor_4);
    var _S94 : i32 = i32(floor(dpt_0.primal_0)) - w_3 + i32(1);
    var _S95 : f32 = dpt_0.primal_0 - f32(_S94);
    var _S96 : i32 = i32(2) * w_3;
    var _S97 : DiffPair_float_0 = DiffPair_float_0( _S95, dpt_0.differential_0 );
    var _S98 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S97);
    var _S99 : bool = (i32(1) < _S96);
    var _S100 : DiffPair_float_0 = DiffPair_float_0( _S95 - 1.0f, dpt_0.differential_0 );
    var _S101 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S100);
    var _S102 : bool = (i32(2) < _S96);
    var _S103 : DiffPair_float_0 = DiffPair_float_0( _S95 - 2.0f, dpt_0.differential_0 );
    var _S104 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S103);
    var _S105 : bool = (i32(3) < _S96);
    var _S106 : DiffPair_float_0 = DiffPair_float_0( _S95 - 3.0f, dpt_0.differential_0 );
    var _S107 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S106);
    var _S108 : bool = (i32(4) < _S96);
    var _S109 : DiffPair_float_0 = DiffPair_float_0( _S95 - 4.0f, dpt_0.differential_0 );
    var _S110 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S109);
    var _S111 : bool = (i32(5) < _S96);
    var _S112 : DiffPair_float_0 = DiffPair_float_0( _S95 - 5.0f, dpt_0.differential_0 );
    var _S113 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S112);
    var _S114 : bool = itor_4 == i32(0);
    var _S115 : bool = itor_4 == i32(1);
    var _S116 : f32;
    var _S117 : f32;
    if((i32(0) < _S96))
    {
        _S116 = _S98.primal_0;
        _S117 = _S98.differential_0;
    }
    else
    {
        _S116 = 0.0f;
        _S117 = 0.0f;
    }
    var _S118 : f32;
    var _S119 : f32;
    if(_S99)
    {
        _S118 = _S101.primal_0;
        _S119 = _S101.differential_0;
    }
    else
    {
        _S118 = 0.0f;
        _S119 = 0.0f;
    }
    var norm_5 : f32 = _S116 + _S118;
    var s_diff_norm_0 : f32 = _S117 + _S119;
    var _S120 : f32;
    var _S121 : f32;
    if(_S102)
    {
        _S120 = _S104.primal_0;
        _S121 = _S104.differential_0;
    }
    else
    {
        _S120 = 0.0f;
        _S121 = 0.0f;
    }
    var norm_6 : f32 = norm_5 + _S120;
    var s_diff_norm_1 : f32 = s_diff_norm_0 + _S121;
    var _S122 : f32;
    var _S123 : f32;
    if(_S105)
    {
        _S122 = _S107.primal_0;
        _S123 = _S107.differential_0;
    }
    else
    {
        _S122 = 0.0f;
        _S123 = 0.0f;
    }
    var norm_7 : f32 = norm_6 + _S122;
    var s_diff_norm_2 : f32 = s_diff_norm_1 + _S123;
    var _S124 : f32;
    var _S125 : f32;
    if(_S108)
    {
        _S124 = _S110.primal_0;
        _S125 = _S110.differential_0;
    }
    else
    {
        _S124 = 0.0f;
        _S125 = 0.0f;
    }
    var norm_8 : f32 = norm_7 + _S124;
    var s_diff_norm_3 : f32 = s_diff_norm_2 + _S125;
    var _S126 : f32;
    var _S127 : f32;
    if(_S111)
    {
        _S126 = _S113.primal_0;
        _S127 = _S113.differential_0;
    }
    else
    {
        _S126 = 0.0f;
        _S127 = 0.0f;
    }
    var _S128 : array<f32, i32(6)> = array<f32, i32(6)>( _S116, _S118, _S120, _S122, _S124, _S126 );
    var _S129 : array<f32, i32(6)> = array<f32, i32(6)>( _S117, _S119, _S121, _S123, _S125, _S127 );
    var norm_9 : f32 = norm_8 + _S126;
    var s_diff_norm_4 : f32 = s_diff_norm_3 + _S127;
    var _S130 : bool;
    if(_S114)
    {
        _S130 = true;
    }
    else
    {
        _S130 = _S115;
    }
    if(_S130)
    {
        _S116 = 1.0f;
        _S117 = 0.0f;
    }
    else
    {
        _S116 = norm_9;
        _S117 = s_diff_norm_4;
    }
    (*first_1) = _S94;
    var _S131 : DiffPair_float_0 = DiffPair_float_0( _S116, _S117 );
    (*dpk_0).primal_0 = _S128;
    (*dpk_0).differential_0 = _S129;
    return _S131;
}

struct Pixel4c_0
{
     kx_0 : array<f32, i32(6)>,
     ky_0 : array<f32, i32(6)>,
     scale_1 : f32,
     x0_2 : i32,
     y0_1 : i32,
     last_x_0 : i32,
     last_y_0 : i32,
     count_0 : i32,
     outside_0 : bool,
};

fn pixel4c_0( itor_5 : i32,  at_3 : vec2<f32>,  size_0 : vec2<u32>) -> Pixel4c_0
{
    var _S132 : f32 = at_3.x;
    var p_0 : Pixel4c_0;
    var _S133 : array<f32, i32(6)> = p_0.kx_0;
    var first_2 : i32;
    var normh_0 : f32 = taps_0(itor_5, _S132, &(_S133), &(first_2));
    p_0.kx_0 = _S133;
    var _S134 : f32 = at_3.y;
    var _S135 : array<f32, i32(6)> = p_0.ky_0;
    var normv_0 : f32 = taps_0(itor_5, _S134, &(_S135), &(first_2));
    p_0.ky_0 = _S135;
    p_0.scale_1 = 1.0f / (normh_0 * normv_0);
    var w_4 : i32 = width_3(itor_5);
    var ix_0 : i32 = i32(_S132);
    var iy_0 : i32 = i32(_S134);
    p_0.x0_2 = ix_0 - w_4 + i32(1);
    p_0.y0_1 = iy_0 - w_4 + i32(1);
    var _S136 : i32 = i32(size_0.x);
    p_0.last_x_0 = _S136 - i32(1);
    var _S137 : i32 = i32(size_0.y);
    p_0.last_y_0 = _S137 - i32(1);
    p_0.count_0 = i32(2) * w_4;
    var _S138 : bool;
    if((ix_0 < i32(0)))
    {
        _S138 = true;
    }
    else
    {
        _S138 = (iy_0 < i32(0));
    }
    if(_S138)
    {
        _S138 = true;
    }
    else
    {
        _S138 = (ix_0 >= _S136);
    }
    if(_S138)
    {
        _S138 = true;
    }
    else
    {
        _S138 = (iy_0 >= _S137);
    }
    p_0.outside_0 = _S138;
    return p_0;
}

struct Pixel4c_Differential_0
{
     kx_1 : array<f32, i32(6)>,
     ky_1 : array<f32, i32(6)>,
     scale_2 : f32,
};

struct DiffPair_Pixel4c_0
{
     primal_0 : Pixel4c_0,
     differential_0 : Pixel4c_Differential_0,
};

fn s_fwd_pixel4c_0( itor_6 : i32,  dpat_0 : DiffPair_vectorx3Cfloatx2C2x3E_0,  size_1 : vec2<u32>) -> DiffPair_Pixel4c_0
{
    var _S139 : f32 = dpat_0.primal_0.x;
    var _S140 : f32 = dpat_0.differential_0.x;
    var _S141 : i32 = i32(0);
    var _S142 : DiffPair_float_0 = DiffPair_float_0( _S139, _S140 );
    var _S143 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S144 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S142, &(_S143), &(_S141));
    var _S145 : array<f32, i32(6)> = _S143.primal_0;
    var _S146 : array<f32, i32(6)> = _S143.differential_0;
    var _S147 : f32 = dpat_0.primal_0.y;
    var _S148 : f32 = dpat_0.differential_0.y;
    var _S149 : i32 = _S141;
    var _S150 : DiffPair_float_0 = DiffPair_float_0( _S147, _S148 );
    var _S151 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S152 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S150, &(_S151), &(_S149));
    var _S153 : array<f32, i32(6)> = _S151.primal_0;
    var _S154 : array<f32, i32(6)> = _S151.differential_0;
    var _S155 : f32 = _S144.primal_0 * _S152.primal_0;
    var _S156 : f32 = 1.0f / _S155;
    var _S157 : f32 = (0.0f - (_S144.differential_0 * _S152.primal_0 + _S152.differential_0 * _S144.primal_0)) / (_S155 * _S155);
    var w_5 : i32 = width_3(itor_6);
    var ix_1 : i32 = i32(_S139);
    var iy_1 : i32 = i32(_S147);
    var _S158 : i32 = ix_1 - w_5 + i32(1);
    var _S159 : i32 = iy_1 - w_5 + i32(1);
    var _S160 : i32 = i32(size_1.x);
    var _S161 : i32 = _S160 - i32(1);
    var _S162 : i32 = i32(size_1.y);
    var _S163 : i32 = _S162 - i32(1);
    var _S164 : i32 = i32(2) * w_5;
    var _S165 : bool;
    if((ix_1 < i32(0)))
    {
        _S165 = true;
    }
    else
    {
        _S165 = (iy_1 < i32(0));
    }
    if(_S165)
    {
        _S165 = true;
    }
    else
    {
        _S165 = (ix_1 >= _S160);
    }
    if(_S165)
    {
        _S165 = true;
    }
    else
    {
        _S165 = (iy_1 >= _S162);
    }
    var _S166 : Pixel4c_0 = Pixel4c_0( _S145, _S153, _S156, _S158, _S159, _S161, _S163, _S164, _S165 );
    var _S167 : Pixel4c_Differential_0 = Pixel4c_Differential_0( _S146, _S154, _S157 );
    var _S168 : DiffPair_Pixel4c_0 = DiffPair_Pixel4c_0( _S166, _S167 );
    return _S168;
}

fn mirror_0( i_3 : i32,  last_0 : i32) -> i32
{
    if((i_3 < i32(0)))
    {
        return - i_3;
    }
    if((i_3 > last_0))
    {
        return i32(2) * last_0 - i_3;
    }
    return i_3;
}

fn Pixel4c_row_0( this_0 : Pixel4c_0,  i_4 : i32) -> i32
{
    return mirror_0(this_0.y0_1 + i_4, this_0.last_y_0);
}

fn Pixel4c_column_0( this_1 : Pixel4c_0,  j_0 : i32) -> i32
{
    return mirror_0(this_1.x0_2 + j_0, this_1.last_x_0);
}

fn position_0( _S169 : vec2<f32>,  _S170 : f32,  _S171 : u32,  _S172 : vec4<f32>) -> vec2<f32>
{
    var d_0 : f32 = spline_0(u32(0), u32(1) + _S171, params_0.lens_0.nc_0, _S170, _S172);
    return clamp(vec2<f32>(fused_0(d_0, _S169.x, params_0.lens_0.w2_0) - f32(params_0.lens_0.bounds_0.x), fused_0(d_0, _S169.y, params_0.lens_0.h2_0) - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(0.0f), vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f));
}

fn tap_1( _S173 : i32,  _S174 : i32,  _S175 : vec4<f32>,  _S176 : bool) -> vec4<f32>
{
    var offset_0 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_4 : vec4<f32> = input_0[(_S174 + offset_0.y) * i32(params_0.lens_0.input_size_0.x) + _S173 + offset_0.x];
    var _S177 : bool;
    if(!_S176)
    {
        _S177 = true;
    }
    else
    {
        _S177 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S177)
    {
        return s_4;
    }
    return s_4;
}

fn sample_0( _S178 : vec2<f32>,  _S179 : vec4<f32>,  _S180 : bool) -> vec4<f32>
{
    var k_1 : Pixel4c_0 = pixel4c_0(i32(1), _S178, params_0.lens_0.bounds_0.zw);
    var _S181 : i32 = Pixel4c_row_0(k_1, i32(0));
    var _S182 : i32 = Pixel4c_column_0(k_1, i32(0));
    var _S183 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(0)]);
    var _S184 : i32 = Pixel4c_column_0(k_1, i32(1));
    var _S185 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(1)]);
    var _S186 : i32 = Pixel4c_column_0(k_1, i32(2));
    var _S187 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(2)]);
    var _S188 : i32 = Pixel4c_column_0(k_1, i32(3));
    var _S189 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(3)]);
    var _S190 : i32 = Pixel4c_row_0(k_1, i32(1));
    var _S191 : i32 = Pixel4c_row_0(k_1, i32(2));
    var _S192 : i32 = Pixel4c_row_0(k_1, i32(3));
    return (vec4<f32>(k_1.ky_0[i32(0)]) * (_S183 * tap_1(_S182, _S181, _S179, _S180) + _S185 * tap_1(_S184, _S181, _S179, _S180) + _S187 * tap_1(_S186, _S181, _S179, _S180) + _S189 * tap_1(_S188, _S181, _S179, _S180)) + vec4<f32>(k_1.ky_0[i32(1)]) * (_S183 * tap_1(_S182, _S190, _S179, _S180) + _S185 * tap_1(_S184, _S190, _S179, _S180) + _S187 * tap_1(_S186, _S190, _S179, _S180) + _S189 * tap_1(_S188, _S190, _S179, _S180)) + vec4<f32>(k_1.ky_0[i32(2)]) * (_S183 * tap_1(_S182, _S191, _S179, _S180) + _S185 * tap_1(_S184, _S191, _S179, _S180) + _S187 * tap_1(_S186, _S191, _S179, _S180) + _S189 * tap_1(_S188, _S191, _S179, _S180)) + vec4<f32>(k_1.ky_0[i32(3)]) * (_S183 * tap_1(_S182, _S192, _S179, _S180) + _S185 * tap_1(_S184, _S192, _S179, _S180) + _S187 * tap_1(_S186, _S192, _S179, _S180) + _S189 * tap_1(_S188, _S192, _S179, _S180))) * vec4<f32>(k_1.scale_1);
}

fn lens_1( _S193 : vec2<u32>,  _S194 : vec4<f32>,  _S195 : bool) -> vec4<f32>
{
    var at_4 : vec2<u32> = params_0.lens_0.output_origin_0 + _S193;
    var _S196 : f32 = (f32(at_4.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S197 : f32 = (f32(at_4.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_0 : vec2<f32> = vec2<f32>(_S196, _S197);
    var radius_0 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S196, _S197);
    var _S198 : vec4<f32> = sample_0(position_0(centred_0, radius_0, u32(1), _S194), _S194, _S195);
    return vec4<f32>(sample_0(position_0(centred_0, radius_0, u32(0), _S194), _S194, _S195).x, _S198.y, sample_0(position_0(centred_0, radius_0, u32(2), _S194), _S194, _S195).z, _S198.w);
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S199 : u32 = id_1.x;
    var _S200 : bool;
    if((_S199 >= (params_0.pass_0.width_0)))
    {
        _S200 = true;
    }
    else
    {
        _S200 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S200)
    {
        return;
    }
    output_0[id_1.y * params_0.pass_0.width_0 + _S199] = lens_1(id_1.xy, vec4<f32>(0.0f), false);
    return;
}

fn s_fwd_position_0( _S201 : vec2<f32>,  _S202 : f32,  _S203 : u32,  _S204 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S205 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S204.primal_0, _S204.differential_0 );
    var _S206 : DiffPair_float_0 = s_fwd_spline_0(u32(0), u32(1) + _S203, params_0.lens_0.nc_0, _S202, _S205);
    var _S207 : DiffPair_float_0 = DiffPair_float_0( _S206.primal_0, _S206.differential_0 );
    var _S208 : DiffPair_float_0 = DiffPair_float_0( _S201.x, 0.0f );
    var _S209 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.w2_0, 0.0f );
    var _S210 : DiffPair_float_0 = fused_forward_0(_S207, _S208, _S209);
    var _S211 : DiffPair_float_0 = DiffPair_float_0( _S201.y, 0.0f );
    var _S212 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.h2_0, 0.0f );
    var _S213 : DiffPair_float_0 = fused_forward_0(_S207, _S211, _S212);
    var _S214 : vec2<f32> = vec2<f32>(0.0f);
    var _S215 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S210.primal_0 - f32(params_0.lens_0.bounds_0.x), _S213.primal_0 - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(_S210.differential_0, _S213.differential_0) );
    var _S216 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(0.0f), _S214 );
    var _S217 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f), _S214 );
    var _S218 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_clamp_vector_0(_S215, _S216, _S217);
    var _S219 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S218.primal_0, _S218.differential_0 );
    return _S219;
}

fn s_fwd_brightness_0( _S220 : i32,  _S221 : i32,  _S222 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S223 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S222.primal_0, _S222.differential_0 );
    var _S224 : DiffPair_float_0 = s_fwd_spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S220) - params_0.lens_0.w2_0, f32(_S221) - params_0.lens_0.h2_0), _S223);
    var _S225 : DiffPair_float_0 = DiffPair_float_0( 9.9999997473787516e-05f, 0.0f );
    var _S226 : DiffPair_float_0 = DiffPair_float_0( _S224.primal_0, _S224.differential_0 );
    var _S227 : DiffPair_float_0 = _d_max_0(_S225, _S226);
    var _S228 : DiffPair_float_0 = DiffPair_float_0( _S227.primal_0, _S227.differential_0 );
    return _S228;
}

fn s_fwd_tap_1( _S229 : i32,  _S230 : i32,  _S231 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S232 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S233 : vec4<u32> = params_0.lens_0.bounds_0;
    var offset_1 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_5 : vec4<f32> = input_0[(_S230 + offset_1.y) * i32(params_0.lens_0.input_size_0.x) + _S229 + offset_1.x];
    var _S234 : bool;
    if(!_S232)
    {
        _S234 = true;
    }
    else
    {
        _S234 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S234)
    {
        var _S235 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_5, vec4<f32>(0.0f) );
        return _S235;
    }
    var _S236 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S231.primal_0, _S231.differential_0 );
    var _S237 : DiffPair_float_0 = s_fwd_brightness_0(i32(_S233.x) + _S229, i32(_S233.y) + _S230, _S236);
    var _S238 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_5, vec4<f32>(0.0f) - vec4<f32>((_S237.differential_0 / _S237.primal_0)) * s_5 );
    return _S238;
}

fn s_fwd_sample_0( _S239 : DiffPair_vectorx3Cfloatx2C2x3E_0,  _S240 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S241 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S242 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S239.primal_0, _S239.differential_0 );
    var _S243 : DiffPair_Pixel4c_0 = s_fwd_pixel4c_0(i32(1), _S242, params_0.lens_0.bounds_0.zw);
    var _S244 : i32 = Pixel4c_row_0(_S243.primal_0, i32(0));
    var _S245 : i32 = Pixel4c_column_0(_S243.primal_0, i32(0));
    var _S246 : i32 = Pixel4c_column_0(_S243.primal_0, i32(1));
    var _S247 : i32 = Pixel4c_column_0(_S243.primal_0, i32(2));
    var _S248 : i32 = Pixel4c_column_0(_S243.primal_0, i32(3));
    var _S249 : i32 = Pixel4c_row_0(_S243.primal_0, i32(1));
    var _S250 : i32 = Pixel4c_row_0(_S243.primal_0, i32(2));
    var _S251 : i32 = Pixel4c_row_0(_S243.primal_0, i32(3));
    var _S252 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S240.primal_0, _S240.differential_0 );
    var _S253 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S245, _S244, _S252, _S241);
    var _S254 : vec4<f32> = vec4<f32>(_S243.primal_0.kx_0[i32(0)]);
    var _S255 : vec4<f32> = vec4<f32>(_S243.differential_0.kx_1[i32(0)]);
    var _S256 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S246, _S244, _S252, _S241);
    var _S257 : vec4<f32> = vec4<f32>(_S243.primal_0.kx_0[i32(1)]);
    var _S258 : vec4<f32> = vec4<f32>(_S243.differential_0.kx_1[i32(1)]);
    var _S259 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S247, _S244, _S252, _S241);
    var _S260 : vec4<f32> = vec4<f32>(_S243.primal_0.kx_0[i32(2)]);
    var _S261 : vec4<f32> = vec4<f32>(_S243.differential_0.kx_1[i32(2)]);
    var _S262 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S248, _S244, _S252, _S241);
    var _S263 : vec4<f32> = vec4<f32>(_S243.primal_0.kx_0[i32(3)]);
    var _S264 : vec4<f32> = vec4<f32>(_S243.differential_0.kx_1[i32(3)]);
    var h_1 : vec4<f32> = _S254 * _S253.primal_0 + _S257 * _S256.primal_0 + _S260 * _S259.primal_0 + _S263 * _S262.primal_0;
    var _S265 : vec4<f32> = vec4<f32>(_S243.primal_0.ky_0[i32(0)]);
    var _S266 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S245, _S249, _S252, _S241);
    var _S267 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S246, _S249, _S252, _S241);
    var _S268 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S247, _S249, _S252, _S241);
    var _S269 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S248, _S249, _S252, _S241);
    var h_2 : vec4<f32> = _S254 * _S266.primal_0 + _S257 * _S267.primal_0 + _S260 * _S268.primal_0 + _S263 * _S269.primal_0;
    var _S270 : vec4<f32> = vec4<f32>(_S243.primal_0.ky_0[i32(1)]);
    var _S271 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S245, _S250, _S252, _S241);
    var _S272 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S246, _S250, _S252, _S241);
    var _S273 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S247, _S250, _S252, _S241);
    var _S274 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S248, _S250, _S252, _S241);
    var h_3 : vec4<f32> = _S254 * _S271.primal_0 + _S257 * _S272.primal_0 + _S260 * _S273.primal_0 + _S263 * _S274.primal_0;
    var _S275 : vec4<f32> = vec4<f32>(_S243.primal_0.ky_0[i32(2)]);
    var _S276 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S245, _S251, _S252, _S241);
    var _S277 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S246, _S251, _S252, _S241);
    var _S278 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S247, _S251, _S252, _S241);
    var _S279 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S248, _S251, _S252, _S241);
    var h_4 : vec4<f32> = _S254 * _S276.primal_0 + _S257 * _S277.primal_0 + _S260 * _S278.primal_0 + _S263 * _S279.primal_0;
    var _S280 : vec4<f32> = vec4<f32>(_S243.primal_0.ky_0[i32(3)]);
    var sum_0 : vec4<f32> = _S265 * h_1 + _S270 * h_2 + _S275 * h_3 + _S280 * h_4;
    var _S281 : vec4<f32> = vec4<f32>(_S243.primal_0.scale_1);
    var _S282 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( sum_0 * _S281, (vec4<f32>(_S243.differential_0.ky_1[i32(0)]) * h_1 + (_S255 * _S253.primal_0 + _S253.differential_0 * _S254 + (_S258 * _S256.primal_0 + _S256.differential_0 * _S257) + (_S261 * _S259.primal_0 + _S259.differential_0 * _S260) + (_S264 * _S262.primal_0 + _S262.differential_0 * _S263)) * _S265 + (vec4<f32>(_S243.differential_0.ky_1[i32(1)]) * h_2 + (_S255 * _S266.primal_0 + _S266.differential_0 * _S254 + (_S258 * _S267.primal_0 + _S267.differential_0 * _S257) + (_S261 * _S268.primal_0 + _S268.differential_0 * _S260) + (_S264 * _S269.primal_0 + _S269.differential_0 * _S263)) * _S270) + (vec4<f32>(_S243.differential_0.ky_1[i32(2)]) * h_3 + (_S255 * _S271.primal_0 + _S271.differential_0 * _S254 + (_S258 * _S272.primal_0 + _S272.differential_0 * _S257) + (_S261 * _S273.primal_0 + _S273.differential_0 * _S260) + (_S264 * _S274.primal_0 + _S274.differential_0 * _S263)) * _S275) + (vec4<f32>(_S243.differential_0.ky_1[i32(3)]) * h_4 + (_S255 * _S276.primal_0 + _S276.differential_0 * _S254 + (_S258 * _S277.primal_0 + _S277.differential_0 * _S257) + (_S261 * _S278.primal_0 + _S278.differential_0 * _S260) + (_S264 * _S279.primal_0 + _S279.differential_0 * _S263)) * _S280)) * _S281 + vec4<f32>(_S243.differential_0.scale_2) * sum_0 );
    return _S282;
}

fn s_fwd_lens_0( _S283 : vec2<u32>,  _S284 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S285 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var at_5 : vec2<u32> = params_0.lens_0.output_origin_0 + _S283;
    var _S286 : f32 = (f32(at_5.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S287 : f32 = (f32(at_5.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_1 : vec2<f32> = vec2<f32>(_S286, _S287);
    var radius_1 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S286, _S287);
    var _S288 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S284.primal_0, _S284.differential_0 );
    var _S289 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_1, u32(0), _S288);
    var _S290 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S289.primal_0, _S289.differential_0 );
    var _S291 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S290, _S288, _S285);
    var _S292 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_1, u32(1), _S288);
    var _S293 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S292.primal_0, _S292.differential_0 );
    var _S294 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S293, _S288, _S285);
    var _S295 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_1, u32(2), _S288);
    var _S296 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S295.primal_0, _S295.differential_0 );
    var _S297 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S296, _S288, _S285);
    var _S298 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(_S291.primal_0.x, _S294.primal_0.y, _S297.primal_0.z, _S294.primal_0.w), vec4<f32>(_S291.differential_0.x, _S294.differential_0.y, _S297.differential_0.z, _S294.differential_0.w) );
    return _S298;
}

fn along_0( _S299 : vec4<f32>,  _S300 : vec2<u32>) -> vec4<f32>
{
    var _S301 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), _S299 );
    return s_fwd_lens_0(_S300, _S301, true).differential_0;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_backward(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S302 : u32 = id_2.x;
    var _S303 : bool;
    if((_S302 >= (params_0.pass_0.width_0)))
    {
        _S303 = true;
    }
    else
    {
        _S303 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S303)
    {
        return;
    }
    var i_5 : u32 = id_2.y * params_0.pass_0.width_0 + _S302;
    var d_out_0 : vec3<f32> = derivative_in_0[i_5].xyz;
    var _S304 : vec2<u32> = id_2.xy;
    derivative_out_0[i_5] = vec4<f32>(dot(along_0(vec4<f32>(1.0f, 0.0f, 0.0f, 0.0f), _S304).xyz, d_out_0), dot(along_0(vec4<f32>(0.0f, 1.0f, 0.0f, 0.0f), _S304).xyz, d_out_0), dot(along_0(vec4<f32>(0.0f, 0.0f, 1.0f, 0.0f), _S304).xyz, d_out_0), dot(along_0(vec4<f32>(0.0f, 0.0f, 0.0f, 1.0f), _S304).xyz, d_out_0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_forward_diff(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S305 : u32 = id_3.x;
    var _S306 : bool;
    if((_S305 >= (params_0.pass_0.width_0)))
    {
        _S306 = true;
    }
    else
    {
        _S306 = ((id_3.y) >= (params_0.pass_0.height_0));
    }
    if(_S306)
    {
        return;
    }
    var i_6 : u32 = id_3.y * params_0.pass_0.width_0 + _S305;
    derivative_out_0[i_6] = along_0(derivative_in_0[i_6], id_3.xy);
    return;
}

