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
    @align(4) strength_0 : f32,
    @align(8) reserved0_1 : u32,
    @align(4) reserved1_1 : u32,
    @align(16) tangents_0 : array<vec4<f32>, i32(80)>,
};

struct Params_std140_0
{
    @align(16) pass_0 : PassHeader_std140_0,
    @align(16) lens_0 : LensParams_std140_0,
};

@binding(2) @group(0) var<uniform> params_0 : Params_std140_0;
@binding(0) @group(0) var<storage, read> input_0 : array<vec4<f32>>;

@binding(3) @group(0) var<storage, read> table_0 : array<f32>;

@binding(1) @group(0) var<storage, read_write> output_0 : array<vec4<f32>>;

@binding(9) @group(0) var<storage, read_write> derivative_out_0 : array<vec4<f32>>;

@binding(8) @group(0) var<storage, read> derivative_in_0 : array<vec4<f32>>;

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

fn vignette_spline_0( radius_0 : f32) -> f32
{
    if((radius_0 >= 1.0f))
    {
        return table_0[u32(607)];
    }
    var r_1 : f32 = radius_0 * 511.0f;
    var _S18 : u32 = u32(96) + u32(r_1);
    var p0_0 : f32 = table_0[_S18];
    return fma(table_0[_S18 + u32(1)] - p0_0, r_1 - trunc(r_1), p0_0);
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
        var _S19 : u32 = xs_0 + i_0;
        var x0_0 : f32 = table_0[_S19 - u32(1)];
        var x1_0 : f32 = table_0[_S19];
        var _S20 : bool;
        if((x_1 >= x0_0))
        {
            _S20 = (x_1 <= x1_0);
        }
        else
        {
            _S20 = false;
        }
        if(_S20)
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
    var _S21 : DiffPair_float_0 = DiffPair_float_0( table_0[at_2], dot(tangent_0(at_2), slots_1.differential_0) );
    return _S21;
}

fn fused_0( a_0 : f32,  b_0 : f32,  c_0 : f32) -> f32
{
    return fma(a_0, b_0, c_0);
}

fn fused_forward_0( a_1 : DiffPair_float_0,  b_1 : DiffPair_float_0,  c_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S22 : DiffPair_float_0 = DiffPair_float_0( fma(a_1.primal_0, b_1.primal_0, c_1.primal_0), a_1.differential_0 * b_1.primal_0 + a_1.primal_0 * b_1.differential_0 + c_1.differential_0 );
    return _S22;
}

fn spline_0( xs_1 : u32,  ys_0 : u32,  n_1 : u32,  x_2 : f32,  slots_2 : vec4<f32>) -> f32
{
    var _S23 : u32 = xs_1 * u32(16);
    var s_2 : Segment_0 = segment_0(_S23, n_1, x_2);
    var next_0 : u32;
    if(s_2.inside_0)
    {
        next_0 = s_2.start_0 + u32(1);
    }
    else
    {
        next_0 = s_2.start_0;
    }
    var x0_1 : f32 = entry_0(_S23 + s_2.start_0, slots_2);
    var x1_1 : f32 = entry_0(_S23 + next_0, slots_2);
    var _S24 : u32 = ys_0 * u32(16);
    var y0_0 : f32 = entry_0(_S24 + s_2.start_0, slots_2);
    var y1_0 : f32 = entry_0(_S24 + next_0, slots_2);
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
    var _S25 : u32 = xs_2 * u32(16);
    var s_3 : Segment_0 = segment_0(_S25, n_2, x_3);
    var next_1 : u32;
    if(s_3.inside_0)
    {
        next_1 = s_3.start_0 + u32(1);
    }
    else
    {
        next_1 = s_3.start_0;
    }
    var _S26 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( dpslots_0.primal_0, dpslots_0.differential_0 );
    var _S27 : DiffPair_float_0 = entry_forward_0(_S25 + s_3.start_0, _S26);
    var _S28 : DiffPair_float_0 = entry_forward_0(_S25 + next_1, _S26);
    var _S29 : u32 = ys_1 * u32(16);
    var _S30 : DiffPair_float_0 = entry_forward_0(_S29 + s_3.start_0, _S26);
    var _S31 : DiffPair_float_0 = entry_forward_0(_S29 + next_1, _S26);
    var width_2 : f32;
    var s_diff_width_0 : f32;
    if(s_3.inside_0)
    {
        var _S32 : f32 = _S28.differential_0 - _S27.differential_0;
        width_2 = _S28.primal_0 - _S27.primal_0;
        s_diff_width_0 = _S32;
    }
    else
    {
        width_2 = 1.0f;
        s_diff_width_0 = 0.0f;
    }
    var _S33 : f32 = _S31.primal_0 - _S30.primal_0;
    var dydx_1 : f32 = _S33 / width_2;
    var s_diff_dydx_0 : f32 = ((_S31.differential_0 - _S30.differential_0) * width_2 - _S33 * s_diff_width_0) / (width_2 * width_2);
    if(s_3.inside_0)
    {
        var _S34 : DiffPair_float_0 = DiffPair_float_0( x_3 - _S27.primal_0, 0.0f - _S27.differential_0 );
        var _S35 : DiffPair_float_0 = DiffPair_float_0( dydx_1, s_diff_dydx_0 );
        var _S36 : DiffPair_float_0 = DiffPair_float_0( _S30.primal_0, _S30.differential_0 );
        var _S37 : DiffPair_float_0 = fused_forward_0(_S34, _S35, _S36);
        width_2 = _S37.primal_0;
        s_diff_width_0 = _S37.differential_0;
    }
    else
    {
        width_2 = _S30.primal_0;
        s_diff_width_0 = _S30.differential_0;
    }
    var _S38 : DiffPair_float_0 = DiffPair_float_0( width_2, s_diff_width_0 );
    return _S38;
}

fn manual_gain_0( _S39 : i32,  _S40 : i32) -> f32
{
    return max(0.0f, params_0.lens_0.strength_0 * vignette_spline_0(hypot_refined_0(f32(_S39) - params_0.lens_0.w2_0, f32(_S40) - params_0.lens_0.h2_0) * params_0.lens_0.r_0));
}

fn brightness_0( _S41 : i32,  _S42 : i32,  _S43 : vec4<f32>) -> f32
{
    return max(9.9999997473787516e-05f, spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S41) - params_0.lens_0.w2_0, f32(_S42) - params_0.lens_0.h2_0), _S43));
}

@compute
@workgroup_size(16, 16, 1)
fn vignette(@builtin(global_invocation_id) id_0 : vec3<u32>)
{
    var _S44 : u32 = id_0.x;
    var _S45 : bool;
    if((_S44 >= (params_0.pass_0.width_0)))
    {
        _S45 = true;
    }
    else
    {
        _S45 = ((id_0.y) >= (params_0.pass_0.height_0));
    }
    if(_S45)
    {
        return;
    }
    var i_2 : u32 = id_0.y * params_0.lens_0.input_size_0.x + _S44;
    var _S46 : vec2<i32> = vec2<i32>(params_0.lens_0.input_origin_0 + id_0.xy);
    var v_0 : vec4<f32> = input_0[i_2];
    var v_1 : vec4<f32>;
    if(((params_0.lens_0.strength_0) > 0.0f))
    {
        v_1 = vec4<f32>(vec3<f32>((1.0f + manual_gain_0(_S46.x, _S46.y))) * v_0.xyz, v_0.w);
    }
    else
    {
        v_1 = v_0;
    }
    if((((params_0.lens_0.flags_0) & (u32(2)))) != u32(0))
    {
        v_1 = v_1 / vec4<f32>(brightness_0(_S46.x, _S46.y, vec4<f32>(0.0f)));
    }
    output_0[i_2] = v_1;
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

fn bilinear_0( v_2 : f32) -> f32
{
    return 1.0f - abs(v_2);
}

fn s_fwd_bilinear_0( dpv_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S47 : DiffPair_float_0 = DiffPair_float_0( dpv_0.primal_0, dpv_0.differential_0 );
    var _S48 : DiffPair_float_0 = _d_abs_0(_S47);
    var _S49 : DiffPair_float_0 = DiffPair_float_0( 1.0f - _S48.primal_0, 0.0f - _S48.differential_0 );
    return _S49;
}

fn bicubic_0( v_3 : f32) -> f32
{
    var a_2 : f32 = abs(v_3);
    var t2_0 : f32 = v_3 * v_3;
    var t5_0 : f32 = 5.0f * a_2;
    var r12_0 : f32 = (a_2 * (t5_0 - 8.0f - t2_0) + 4.0f) * 0.5f;
    var r01_0 : f32 = ((3.0f * t2_0 - t5_0) * a_2 + 2.0f) * 0.5f;
    var _S50 : f32;
    if((a_2 <= 1.0f))
    {
        _S50 = r01_0;
    }
    else
    {
        _S50 = r12_0;
    }
    return _S50;
}

fn s_fwd_bicubic_0( dpv_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S51 : DiffPair_float_0 = DiffPair_float_0( dpv_1.primal_0, dpv_1.differential_0 );
    var _S52 : DiffPair_float_0 = _d_abs_0(_S51);
    var t2_1 : f32 = dpv_1.primal_0 * dpv_1.primal_0;
    var _S53 : f32 = dpv_1.differential_0 * dpv_1.primal_0;
    var s_diff_t2_0 : f32 = _S53 + _S53;
    var t5_1 : f32 = 5.0f * _S52.primal_0;
    var _S54 : f32 = _S52.differential_0 * 5.0f;
    var _S55 : f32 = t5_1 - 8.0f - t2_1;
    var r12_1 : f32 = (_S52.primal_0 * _S55 + 4.0f) * 0.5f;
    var _S56 : f32 = (_S52.differential_0 * _S55 + (_S54 - s_diff_t2_0) * _S52.primal_0) * 0.5f;
    var _S57 : f32 = 3.0f * t2_1 - t5_1;
    var r01_1 : f32 = (_S57 * _S52.primal_0 + 2.0f) * 0.5f;
    var _S58 : f32 = ((s_diff_t2_0 * 3.0f - _S54) * _S52.primal_0 + _S52.differential_0 * _S57) * 0.5f;
    var _S59 : f32;
    var _S60 : f32;
    if(((_S52.primal_0) <= 1.0f))
    {
        _S59 = r01_1;
        _S60 = _S58;
    }
    else
    {
        _S59 = r12_1;
        _S60 = _S56;
    }
    var _S61 : DiffPair_float_0 = DiffPair_float_0( _S59, _S60 );
    return _S61;
}

fn sin_fast_0( x_4 : f32) -> f32
{
    var scaled_0 : f32 = 0.40528470277786255f * x_4 * (3.1415927410125732f - abs(x_4));
    return scaled_0 * (0.22499999403953552f * (abs(scaled_0) - 1.0f) + 1.0f);
}

fn s_fwd_sin_fast_0( dpx_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S62 : f32 = 0.40528470277786255f * dpx_4.primal_0;
    var _S63 : DiffPair_float_0 = DiffPair_float_0( dpx_4.primal_0, dpx_4.differential_0 );
    var _S64 : DiffPair_float_0 = _d_abs_0(_S63);
    var _S65 : f32 = 3.1415927410125732f - _S64.primal_0;
    var scaled_1 : f32 = _S62 * _S65;
    var s_diff_scaled_0 : f32 = dpx_4.differential_0 * 0.40528470277786255f * _S65 + (0.0f - _S64.differential_0) * _S62;
    var _S66 : DiffPair_float_0 = DiffPair_float_0( scaled_1, s_diff_scaled_0 );
    var _S67 : DiffPair_float_0 = _d_abs_0(_S66);
    var _S68 : f32 = 0.22499999403953552f * (_S67.primal_0 - 1.0f) + 1.0f;
    var _S69 : DiffPair_float_0 = DiffPair_float_0( scaled_1 * _S68, s_diff_scaled_0 * _S68 + _S67.differential_0 * 0.22499999403953552f * scaled_1 );
    return _S69;
}

fn lanczos_0( w_0 : f32,  v_4 : f32) -> f32
{
    var a_3 : i32 = i32(v_4);
    var r_2 : f32 = v_4 - f32(a_3);
    var sign_0 : f32;
    if(((a_3 & (i32(1)))) != i32(0))
    {
        sign_0 = -1.0f;
    }
    else
    {
        sign_0 = 1.0f;
    }
    return (w_0 * sign_0 * sin_fast_0(3.1415927410125732f * r_2) * sin_fast_0(3.1415927410125732f * v_4 / w_0) + 9.99999971718068537e-10f) / (9.8696050643920898f * v_4 * v_4 + 9.99999971718068537e-10f);
}

fn s_fwd_lanczos_0( w_1 : f32,  dpv_2 : DiffPair_float_0) -> DiffPair_float_0
{
    var a_4 : i32 = i32(dpv_2.primal_0);
    var r_3 : f32 = dpv_2.primal_0 - f32(a_4);
    var sign_1 : f32;
    if(((a_4 & (i32(1)))) != i32(0))
    {
        sign_1 = -1.0f;
    }
    else
    {
        sign_1 = 1.0f;
    }
    var _S70 : f32 = w_1 * sign_1;
    var _S71 : f32 = dpv_2.differential_0 * 3.1415927410125732f;
    var _S72 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * r_3, _S71 );
    var _S73 : DiffPair_float_0 = s_fwd_sin_fast_0(_S72);
    var _S74 : f32 = _S70 * _S73.primal_0;
    var _S75 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * dpv_2.primal_0 / w_1, _S71 / w_1 );
    var _S76 : DiffPair_float_0 = s_fwd_sin_fast_0(_S75);
    var num_0 : f32 = _S74 * _S76.primal_0 + 9.99999971718068537e-10f;
    var _S77 : f32 = 9.8696050643920898f * dpv_2.primal_0;
    var denom_0 : f32 = _S77 * dpv_2.primal_0 + 9.99999971718068537e-10f;
    var _S78 : DiffPair_float_0 = DiffPair_float_0( num_0 / denom_0, ((_S73.differential_0 * _S70 * _S76.primal_0 + _S76.differential_0 * _S74) * denom_0 - num_0 * (dpv_2.differential_0 * 9.8696050643920898f * dpv_2.primal_0 + dpv_2.differential_0 * _S77)) / (denom_0 * denom_0) );
    return _S78;
}

fn tap_0( itor_1 : i32,  v_5 : f32) -> f32
{
    switch(itor_1)
    {
    case i32(0):
        {
            return bilinear_0(v_5);
        }
    case i32(1):
        {
            return bicubic_0(v_5);
        }
    case i32(2):
        {
            return lanczos_0(2.0f, v_5);
        }
    default :
        {
            return lanczos_0(3.0f, v_5);
        }
    }
}

fn s_fwd_tap_0( itor_2 : i32,  dpv_3 : DiffPair_float_0) -> DiffPair_float_0
{
    switch(itor_2)
    {
    case i32(0):
        {
            var _S79 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S80 : DiffPair_float_0 = s_fwd_bilinear_0(_S79);
            var _S81 : DiffPair_float_0 = DiffPair_float_0( _S80.primal_0, _S80.differential_0 );
            return _S81;
        }
    case i32(1):
        {
            var _S82 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S83 : DiffPair_float_0 = s_fwd_bicubic_0(_S82);
            var _S84 : DiffPair_float_0 = DiffPair_float_0( _S83.primal_0, _S83.differential_0 );
            return _S84;
        }
    case i32(2):
        {
            var _S85 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S86 : DiffPair_float_0 = s_fwd_lanczos_0(2.0f, _S85);
            var _S87 : DiffPair_float_0 = DiffPair_float_0( _S86.primal_0, _S86.differential_0 );
            return _S87;
        }
    default :
        {
            var _S88 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S89 : DiffPair_float_0 = s_fwd_lanczos_0(3.0f, _S88);
            var _S90 : DiffPair_float_0 = DiffPair_float_0( _S89.primal_0, _S89.differential_0 );
            return _S90;
        }
    }
}

fn taps_0( itor_3 : i32,  t_0 : f32,  k_0 : ptr<function, array<f32, i32(6)>>,  first_0 : ptr<function, i32>) -> f32
{
    var w_2 : i32 = width_3(itor_3);
    var _S91 : i32 = i32(floor(t_0)) - w_2 + i32(1);
    (*first_0) = _S91;
    var _S92 : f32 = t_0 - f32(_S91);
    var _S93 : i32 = i32(2) * w_2;
    var _S94 : f32;
    if((i32(0) < _S93))
    {
        _S94 = tap_0(itor_3, _S92);
    }
    else
    {
        _S94 = 0.0f;
    }
    (*k_0)[i32(0)] = _S94;
    var _S95 : f32;
    if((i32(1) < _S93))
    {
        _S95 = tap_0(itor_3, _S92 - 1.0f);
    }
    else
    {
        _S95 = 0.0f;
    }
    (*k_0)[i32(1)] = _S95;
    var norm_0 : f32 = _S94 + _S95;
    if((i32(2) < _S93))
    {
        _S94 = tap_0(itor_3, _S92 - 2.0f);
    }
    else
    {
        _S94 = 0.0f;
    }
    (*k_0)[i32(2)] = _S94;
    var norm_1 : f32 = norm_0 + _S94;
    if((i32(3) < _S93))
    {
        _S94 = tap_0(itor_3, _S92 - 3.0f);
    }
    else
    {
        _S94 = 0.0f;
    }
    (*k_0)[i32(3)] = _S94;
    var norm_2 : f32 = norm_1 + _S94;
    if((i32(4) < _S93))
    {
        _S94 = tap_0(itor_3, _S92 - 4.0f);
    }
    else
    {
        _S94 = 0.0f;
    }
    (*k_0)[i32(4)] = _S94;
    var norm_3 : f32 = norm_2 + _S94;
    if((i32(5) < _S93))
    {
        _S94 = tap_0(itor_3, _S92 - 5.0f);
    }
    else
    {
        _S94 = 0.0f;
    }
    (*k_0)[i32(5)] = _S94;
    var norm_4 : f32 = norm_3 + _S94;
    var _S96 : bool;
    if(itor_3 == i32(0))
    {
        _S96 = true;
    }
    else
    {
        _S96 = itor_3 == i32(1);
    }
    if(_S96)
    {
        _S94 = 1.0f;
    }
    else
    {
        _S94 = norm_4;
    }
    return _S94;
}

struct DiffPair_arrayx3Cfloatx2C6x3E_0
{
     primal_0 : array<f32, i32(6)>,
     differential_0 : array<f32, i32(6)>,
};

fn s_fwd_taps_0( itor_4 : i32,  dpt_0 : DiffPair_float_0,  dpk_0 : ptr<function, DiffPair_arrayx3Cfloatx2C6x3E_0>,  first_1 : ptr<function, i32>) -> DiffPair_float_0
{
    var w_3 : i32 = width_3(itor_4);
    var _S97 : i32 = i32(floor(dpt_0.primal_0)) - w_3 + i32(1);
    var _S98 : f32 = dpt_0.primal_0 - f32(_S97);
    var _S99 : i32 = i32(2) * w_3;
    var _S100 : DiffPair_float_0 = DiffPair_float_0( _S98, dpt_0.differential_0 );
    var _S101 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S100);
    var _S102 : bool = (i32(1) < _S99);
    var _S103 : DiffPair_float_0 = DiffPair_float_0( _S98 - 1.0f, dpt_0.differential_0 );
    var _S104 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S103);
    var _S105 : bool = (i32(2) < _S99);
    var _S106 : DiffPair_float_0 = DiffPair_float_0( _S98 - 2.0f, dpt_0.differential_0 );
    var _S107 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S106);
    var _S108 : bool = (i32(3) < _S99);
    var _S109 : DiffPair_float_0 = DiffPair_float_0( _S98 - 3.0f, dpt_0.differential_0 );
    var _S110 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S109);
    var _S111 : bool = (i32(4) < _S99);
    var _S112 : DiffPair_float_0 = DiffPair_float_0( _S98 - 4.0f, dpt_0.differential_0 );
    var _S113 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S112);
    var _S114 : bool = (i32(5) < _S99);
    var _S115 : DiffPair_float_0 = DiffPair_float_0( _S98 - 5.0f, dpt_0.differential_0 );
    var _S116 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S115);
    var _S117 : bool = itor_4 == i32(0);
    var _S118 : bool = itor_4 == i32(1);
    var _S119 : f32;
    var _S120 : f32;
    if((i32(0) < _S99))
    {
        _S119 = _S101.primal_0;
        _S120 = _S101.differential_0;
    }
    else
    {
        _S119 = 0.0f;
        _S120 = 0.0f;
    }
    var _S121 : f32;
    var _S122 : f32;
    if(_S102)
    {
        _S121 = _S104.primal_0;
        _S122 = _S104.differential_0;
    }
    else
    {
        _S121 = 0.0f;
        _S122 = 0.0f;
    }
    var norm_5 : f32 = _S119 + _S121;
    var s_diff_norm_0 : f32 = _S120 + _S122;
    var _S123 : f32;
    var _S124 : f32;
    if(_S105)
    {
        _S123 = _S107.primal_0;
        _S124 = _S107.differential_0;
    }
    else
    {
        _S123 = 0.0f;
        _S124 = 0.0f;
    }
    var norm_6 : f32 = norm_5 + _S123;
    var s_diff_norm_1 : f32 = s_diff_norm_0 + _S124;
    var _S125 : f32;
    var _S126 : f32;
    if(_S108)
    {
        _S125 = _S110.primal_0;
        _S126 = _S110.differential_0;
    }
    else
    {
        _S125 = 0.0f;
        _S126 = 0.0f;
    }
    var norm_7 : f32 = norm_6 + _S125;
    var s_diff_norm_2 : f32 = s_diff_norm_1 + _S126;
    var _S127 : f32;
    var _S128 : f32;
    if(_S111)
    {
        _S127 = _S113.primal_0;
        _S128 = _S113.differential_0;
    }
    else
    {
        _S127 = 0.0f;
        _S128 = 0.0f;
    }
    var norm_8 : f32 = norm_7 + _S127;
    var s_diff_norm_3 : f32 = s_diff_norm_2 + _S128;
    var _S129 : f32;
    var _S130 : f32;
    if(_S114)
    {
        _S129 = _S116.primal_0;
        _S130 = _S116.differential_0;
    }
    else
    {
        _S129 = 0.0f;
        _S130 = 0.0f;
    }
    var _S131 : array<f32, i32(6)> = array<f32, i32(6)>( _S119, _S121, _S123, _S125, _S127, _S129 );
    var _S132 : array<f32, i32(6)> = array<f32, i32(6)>( _S120, _S122, _S124, _S126, _S128, _S130 );
    var norm_9 : f32 = norm_8 + _S129;
    var s_diff_norm_4 : f32 = s_diff_norm_3 + _S130;
    var _S133 : bool;
    if(_S117)
    {
        _S133 = true;
    }
    else
    {
        _S133 = _S118;
    }
    if(_S133)
    {
        _S119 = 1.0f;
        _S120 = 0.0f;
    }
    else
    {
        _S119 = norm_9;
        _S120 = s_diff_norm_4;
    }
    (*first_1) = _S97;
    var _S134 : DiffPair_float_0 = DiffPair_float_0( _S119, _S120 );
    (*dpk_0).primal_0 = _S131;
    (*dpk_0).differential_0 = _S132;
    return _S134;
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
    var _S135 : f32 = at_3.x;
    var p_0 : Pixel4c_0;
    var _S136 : array<f32, i32(6)> = p_0.kx_0;
    var first_2 : i32;
    var normh_0 : f32 = taps_0(itor_5, _S135, &(_S136), &(first_2));
    p_0.kx_0 = _S136;
    var _S137 : f32 = at_3.y;
    var _S138 : array<f32, i32(6)> = p_0.ky_0;
    var normv_0 : f32 = taps_0(itor_5, _S137, &(_S138), &(first_2));
    p_0.ky_0 = _S138;
    p_0.scale_1 = 1.0f / (normh_0 * normv_0);
    var w_4 : i32 = width_3(itor_5);
    var ix_0 : i32 = i32(_S135);
    var iy_0 : i32 = i32(_S137);
    p_0.x0_2 = ix_0 - w_4 + i32(1);
    p_0.y0_1 = iy_0 - w_4 + i32(1);
    var _S139 : i32 = i32(size_0.x);
    p_0.last_x_0 = _S139 - i32(1);
    var _S140 : i32 = i32(size_0.y);
    p_0.last_y_0 = _S140 - i32(1);
    p_0.count_0 = i32(2) * w_4;
    var _S141 : bool;
    if((ix_0 < i32(0)))
    {
        _S141 = true;
    }
    else
    {
        _S141 = (iy_0 < i32(0));
    }
    if(_S141)
    {
        _S141 = true;
    }
    else
    {
        _S141 = (ix_0 >= _S139);
    }
    if(_S141)
    {
        _S141 = true;
    }
    else
    {
        _S141 = (iy_0 >= _S140);
    }
    p_0.outside_0 = _S141;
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
    var _S142 : f32 = dpat_0.primal_0.x;
    var _S143 : f32 = dpat_0.differential_0.x;
    var _S144 : i32 = i32(0);
    var _S145 : DiffPair_float_0 = DiffPair_float_0( _S142, _S143 );
    var _S146 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S147 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S145, &(_S146), &(_S144));
    var _S148 : array<f32, i32(6)> = _S146.primal_0;
    var _S149 : array<f32, i32(6)> = _S146.differential_0;
    var _S150 : f32 = dpat_0.primal_0.y;
    var _S151 : f32 = dpat_0.differential_0.y;
    var _S152 : i32 = _S144;
    var _S153 : DiffPair_float_0 = DiffPair_float_0( _S150, _S151 );
    var _S154 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S155 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S153, &(_S154), &(_S152));
    var _S156 : array<f32, i32(6)> = _S154.primal_0;
    var _S157 : array<f32, i32(6)> = _S154.differential_0;
    var _S158 : f32 = _S147.primal_0 * _S155.primal_0;
    var _S159 : f32 = 1.0f / _S158;
    var _S160 : f32 = (0.0f - (_S147.differential_0 * _S155.primal_0 + _S155.differential_0 * _S147.primal_0)) / (_S158 * _S158);
    var w_5 : i32 = width_3(itor_6);
    var ix_1 : i32 = i32(_S142);
    var iy_1 : i32 = i32(_S150);
    var _S161 : i32 = ix_1 - w_5 + i32(1);
    var _S162 : i32 = iy_1 - w_5 + i32(1);
    var _S163 : i32 = i32(size_1.x);
    var _S164 : i32 = _S163 - i32(1);
    var _S165 : i32 = i32(size_1.y);
    var _S166 : i32 = _S165 - i32(1);
    var _S167 : i32 = i32(2) * w_5;
    var _S168 : bool;
    if((ix_1 < i32(0)))
    {
        _S168 = true;
    }
    else
    {
        _S168 = (iy_1 < i32(0));
    }
    if(_S168)
    {
        _S168 = true;
    }
    else
    {
        _S168 = (ix_1 >= _S163);
    }
    if(_S168)
    {
        _S168 = true;
    }
    else
    {
        _S168 = (iy_1 >= _S165);
    }
    var _S169 : Pixel4c_0 = Pixel4c_0( _S148, _S156, _S159, _S161, _S162, _S164, _S166, _S167, _S168 );
    var _S170 : Pixel4c_Differential_0 = Pixel4c_Differential_0( _S149, _S157, _S160 );
    var _S171 : DiffPair_Pixel4c_0 = DiffPair_Pixel4c_0( _S169, _S170 );
    return _S171;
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

fn position_0( _S172 : vec2<f32>,  _S173 : f32,  _S174 : u32,  _S175 : vec4<f32>) -> vec2<f32>
{
    var d_0 : f32 = spline_0(u32(0), u32(1) + _S174, params_0.lens_0.nc_0, _S173, _S175);
    return clamp(vec2<f32>(fused_0(d_0, _S172.x, params_0.lens_0.w2_0) - f32(params_0.lens_0.bounds_0.x), fused_0(d_0, _S172.y, params_0.lens_0.h2_0) - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(0.0f), vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f));
}

fn tap_1( _S176 : i32,  _S177 : i32,  _S178 : vec4<f32>,  _S179 : bool) -> vec4<f32>
{
    var offset_0 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_4 : vec4<f32> = input_0[(_S177 + offset_0.y) * i32(params_0.lens_0.input_size_0.x) + _S176 + offset_0.x];
    var _S180 : bool;
    if(!_S179)
    {
        _S180 = true;
    }
    else
    {
        _S180 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S180)
    {
        return s_4;
    }
    return s_4;
}

fn sample_0( _S181 : vec2<f32>,  _S182 : vec4<f32>,  _S183 : bool) -> vec4<f32>
{
    var k_1 : Pixel4c_0 = pixel4c_0(i32(1), _S181, params_0.lens_0.bounds_0.zw);
    var _S184 : i32 = Pixel4c_row_0(k_1, i32(0));
    var _S185 : i32 = Pixel4c_column_0(k_1, i32(0));
    var _S186 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(0)]);
    var _S187 : i32 = Pixel4c_column_0(k_1, i32(1));
    var _S188 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(1)]);
    var _S189 : i32 = Pixel4c_column_0(k_1, i32(2));
    var _S190 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(2)]);
    var _S191 : i32 = Pixel4c_column_0(k_1, i32(3));
    var _S192 : vec4<f32> = vec4<f32>(k_1.kx_0[i32(3)]);
    var _S193 : i32 = Pixel4c_row_0(k_1, i32(1));
    var _S194 : i32 = Pixel4c_row_0(k_1, i32(2));
    var _S195 : i32 = Pixel4c_row_0(k_1, i32(3));
    return (vec4<f32>(k_1.ky_0[i32(0)]) * (_S186 * tap_1(_S185, _S184, _S182, _S183) + _S188 * tap_1(_S187, _S184, _S182, _S183) + _S190 * tap_1(_S189, _S184, _S182, _S183) + _S192 * tap_1(_S191, _S184, _S182, _S183)) + vec4<f32>(k_1.ky_0[i32(1)]) * (_S186 * tap_1(_S185, _S193, _S182, _S183) + _S188 * tap_1(_S187, _S193, _S182, _S183) + _S190 * tap_1(_S189, _S193, _S182, _S183) + _S192 * tap_1(_S191, _S193, _S182, _S183)) + vec4<f32>(k_1.ky_0[i32(2)]) * (_S186 * tap_1(_S185, _S194, _S182, _S183) + _S188 * tap_1(_S187, _S194, _S182, _S183) + _S190 * tap_1(_S189, _S194, _S182, _S183) + _S192 * tap_1(_S191, _S194, _S182, _S183)) + vec4<f32>(k_1.ky_0[i32(3)]) * (_S186 * tap_1(_S185, _S195, _S182, _S183) + _S188 * tap_1(_S187, _S195, _S182, _S183) + _S190 * tap_1(_S189, _S195, _S182, _S183) + _S192 * tap_1(_S191, _S195, _S182, _S183))) * vec4<f32>(k_1.scale_1);
}

fn lens_1( _S196 : vec2<u32>,  _S197 : vec4<f32>,  _S198 : bool) -> vec4<f32>
{
    var at_4 : vec2<u32> = params_0.lens_0.output_origin_0 + _S196;
    var _S199 : f32 = (f32(at_4.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S200 : f32 = (f32(at_4.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_0 : vec2<f32> = vec2<f32>(_S199, _S200);
    var radius_1 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S199, _S200);
    var _S201 : vec4<f32> = sample_0(position_0(centred_0, radius_1, u32(1), _S197), _S197, _S198);
    return vec4<f32>(sample_0(position_0(centred_0, radius_1, u32(0), _S197), _S197, _S198).x, _S201.y, sample_0(position_0(centred_0, radius_1, u32(2), _S197), _S197, _S198).z, _S201.w);
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_1 : vec3<u32>)
{
    var _S202 : u32 = id_1.x;
    var _S203 : bool;
    if((_S202 >= (params_0.pass_0.width_0)))
    {
        _S203 = true;
    }
    else
    {
        _S203 = ((id_1.y) >= (params_0.pass_0.height_0));
    }
    if(_S203)
    {
        return;
    }
    output_0[id_1.y * params_0.pass_0.width_0 + _S202] = lens_1(id_1.xy, vec4<f32>(0.0f), false);
    return;
}

struct Modifier_0
{
     frame_0 : vec4<f32>,
     vignetting_0 : vec4<f32>,
     maps_0 : vec4<f32>,
     distortion_0 : vec4<f32>,
     tca_0 : vec4<f32>,
     tca_b_0 : vec4<f32>,
     projection_0 : vec4<f32>,
     checks_0 : vec4<f32>,
     rounding_0 : vec4<f32>,
     stand_in_0 : vec4<f32>,
};

fn modifier_0() -> Modifier_0
{
    var m_0 : Modifier_0;
    m_0.frame_0 = vec4<f32>(table_0[u32(0)], table_0[u32(1)], table_0[u32(2)], table_0[u32(3)]);
    m_0.vignetting_0 = vec4<f32>(table_0[u32(4)], table_0[u32(5)], table_0[u32(6)], table_0[u32(7)]);
    m_0.maps_0 = vec4<f32>(table_0[u32(8)], table_0[u32(9)], table_0[u32(10)], table_0[u32(11)]);
    m_0.distortion_0 = vec4<f32>(table_0[u32(12)], table_0[u32(13)], table_0[u32(14)], table_0[u32(15)]);
    m_0.tca_0 = vec4<f32>(table_0[u32(16)], table_0[u32(17)], table_0[u32(18)], table_0[u32(19)]);
    m_0.tca_b_0 = vec4<f32>(table_0[u32(20)], table_0[u32(21)], table_0[u32(22)], table_0[u32(23)]);
    m_0.projection_0 = vec4<f32>(table_0[u32(24)], table_0[u32(25)], table_0[u32(26)], table_0[u32(27)]);
    m_0.checks_0 = vec4<f32>(table_0[u32(28)], table_0[u32(29)], table_0[u32(30)], table_0[u32(31)]);
    m_0.rounding_0 = vec4<f32>(table_0[u32(32)], table_0[u32(33)], table_0[u32(34)], table_0[u32(35)]);
    m_0.stand_in_0 = vec4<f32>(table_0[u32(36)], table_0[u32(37)], table_0[u32(38)], table_0[u32(39)]);
    return m_0;
}

fn devignetting_0( m_1 : Modifier_0) -> bool
{
    return (m_1.maps_0.w) != 0.0f;
}

fn normalized_0( pixel_0 : vec2<f32>,  m_2 : Modifier_0) -> vec2<f32>
{
    var _S204 : f32 = pixel_0.x;
    var _S205 : f32 = m_2.frame_0.x;
    var _S206 : f32 = pixel_0.y;
    var _S207 : f32 = m_2.rounding_0.x;
    return vec2<f32>(fma(_S204, _S205, - m_2.frame_0.y), fma(_S206, _S205, - m_2.frame_0.z)) + vec2<f32>(fma(_S204, _S207, - m_2.rounding_0.y), fma(_S206, _S207, - m_2.rounding_0.z));
}

fn devignetting_factor_0( point_0 : vec2<f32>,  m_3 : Modifier_0) -> f32
{
    var _S208 : f32 = m_3.vignetting_0.w;
    var x_5 : f32 = point_0.x * _S208;
    var y_1 : f32 = point_0.y * _S208;
    var r2_0 : f32 = x_5 * x_5 + y_1 * y_1;
    var r4_0 : f32 = r2_0 * r2_0;
    var c_2 : f32 = 1.0f + (m_3.vignetting_0.x * r2_0 + (m_3.vignetting_0.y * r4_0 + m_3.vignetting_0.z * (r4_0 * r2_0)));
    var _S209 : f32;
    if((c_2 > 0.0f))
    {
        _S209 = 1.0f / c_2;
    }
    else
    {
        _S209 = 0.0f;
    }
    return _S209;
}

@compute
@workgroup_size(16, 16, 1)
fn lensfun_vignette(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S210 : u32 = id_2.x;
    var _S211 : bool;
    if((_S210 >= (params_0.pass_0.width_0)))
    {
        _S211 = true;
    }
    else
    {
        _S211 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S211)
    {
        return;
    }
    var i_5 : u32 = id_2.y * params_0.lens_0.input_size_0.x + _S210;
    var _S212 : vec2<i32> = vec2<i32>(params_0.lens_0.input_origin_0 + id_2.xy);
    var v_6 : vec4<f32> = input_0[i_5];
    var v_7 : vec4<f32>;
    if(((params_0.lens_0.strength_0) > 0.0f))
    {
        v_7 = vec4<f32>(vec3<f32>((1.0f + manual_gain_0(_S212.x, _S212.y))) * v_6.xyz, v_6.w);
    }
    else
    {
        v_7 = v_6;
    }
    var m_4 : Modifier_0 = modifier_0();
    if(devignetting_0(m_4))
    {
        v_7 = vec4<f32>(v_7.xyz * vec3<f32>(devignetting_factor_0(normalized_0(vec2<f32>(_S212), m_4), m_4)), v_7.w);
    }
    output_0[i_5] = v_7;
    return;
}

struct Point_0
{
     p_1 : vec2<f32>,
     finite_0 : bool,
     far_0 : bool,
};

fn point_of_0( p_2 : vec2<f32>) -> Point_0
{
    var q_0 : Point_0;
    q_0.p_1 = p_2;
    q_0.finite_0 = true;
    q_0.far_0 = false;
    return q_0;
}

struct Reduced_0
{
     r_4 : f32,
     quadrant_0 : f32,
};

fn reduce_0( x_6 : f32) -> Reduced_0
{
    var k_2 : f32 = round(x_6 * 0.63661974668502808f);
    var _S213 : f32 = - k_2;
    var r_5 : f32 = fma(_S213, -4.37113882867379289e-08f, fma(_S213, 1.5707963705062866f, x_6));
    var r_6 : f32;
    if(r_5 == 0.0f)
    {
        r_6 = _S213 * -4.37113882867379289e-08f;
    }
    else
    {
        r_6 = r_5;
    }
    var o_0 : Reduced_0;
    o_0.r_4 = clamp(r_6, -1.0f, 1.0f);
    o_0.quadrant_0 = k_2 - 4.0f * floor(k_2 * 0.25f);
    return o_0;
}

fn sin_kernel_0( r_7 : f32) -> f32
{
    var z_0 : f32 = r_7 * r_7;
    return r_7 + r_7 * z_0 * (-0.1666666716337204f + z_0 * (0.0083333291113376617f + z_0 * (-0.00019839187734760344f + z_0 * 2.71691669695428573e-06f)));
}

fn cos_kernel_0( r_8 : f32) -> f32
{
    var z_1 : f32 = r_8 * r_8;
    var h_1 : f32 = 0.5f * z_1;
    var w_6 : f32 = 1.0f - h_1;
    return w_6 + (1.0f - w_6 - h_1 + z_1 * z_1 * (0.041666667908430099f + z_1 * (-0.0013888883404433727f + z_1 * (2.4799363018246368e-05f + z_1 * -2.71972936616293737e-07f))));
}

fn trig_tan_0( x_7 : f32) -> f32
{
    var o_1 : Reduced_0 = reduce_0(x_7);
    var s_5 : f32 = sin_kernel_0(o_1.r_4);
    var c_3 : f32 = cos_kernel_0(o_1.r_4);
    var odd_0 : bool;
    if((o_1.quadrant_0) == 1.0f)
    {
        odd_0 = true;
    }
    else
    {
        odd_0 = (o_1.quadrant_0) == 3.0f;
    }
    var _S214 : f32;
    if(odd_0)
    {
        _S214 = - c_3 / s_5;
    }
    else
    {
        _S214 = s_5 / c_3;
    }
    return _S214;
}

struct Unit_0
{
     v_8 : f32,
     quarter_0 : bool,
};

fn atan_unit_0( t_1 : f32) -> Unit_0
{
    var o_2 : Unit_0;
    var _S215 : bool = (t_1 > 0.41421356797218323f);
    o_2.quarter_0 = _S215;
    var u_0 : f32;
    if(_S215)
    {
        u_0 = (t_1 - 1.0f) / (t_1 + 1.0f);
    }
    else
    {
        u_0 = t_1;
    }
    var z_2 : f32 = u_0 * u_0;
    o_2.v_8 = u_0 + u_0 * z_2 * (-0.33333316445350647f + z_2 * (0.19998478889465332f + z_2 * (-0.14243628084659576f + z_2 * (0.10594276338815689f + z_2 * -0.060788571834564209f))));
    return o_2;
}

fn eighths_0( n_3 : i32,  sign_2 : f32,  v_9 : f32) -> f32
{
    var _S216 : bool = n_3 == i32(0);
    var hi_0 : f32;
    if(_S216)
    {
        hi_0 = 0.0f;
    }
    else
    {
        if(n_3 == i32(1))
        {
            hi_0 = 0.78539818525314331f;
        }
        else
        {
            if(n_3 == i32(2))
            {
                hi_0 = 1.5707963705062866f;
            }
            else
            {
                if(n_3 == i32(3))
                {
                    hi_0 = 2.3561944961547852f;
                }
                else
                {
                    hi_0 = 3.1415927410125732f;
                }
            }
        }
    }
    var lo_0 : f32;
    if(_S216)
    {
        lo_0 = 0.0f;
    }
    else
    {
        if(n_3 == i32(1))
        {
            lo_0 = -2.18556941433689644e-08f;
        }
        else
        {
            if(n_3 == i32(2))
            {
                lo_0 = -4.37113882867379289e-08f;
            }
            else
            {
                if(n_3 == i32(3))
                {
                    lo_0 = -5.9624403192515274e-09f;
                }
                else
                {
                    lo_0 = -8.74227765734758577e-08f;
                }
            }
        }
    }
    return hi_0 + sign_2 * v_9 + lo_0;
}

fn with_sign_of_0( v_10 : f32,  s_6 : f32) -> f32
{
    return (bitcast<f32>((((((bitcast<u32>((v_10))) & (u32(2147483647)))) | ((((bitcast<u32>((s_6))) & (u32(2147483648)))))))));
}

fn trig_atan_0( x_8 : f32) -> f32
{
    var a_5 : f32 = abs(x_8);
    var high_0 : bool = (a_5 > 1.0f);
    var _S217 : f32;
    if(high_0)
    {
        _S217 = 1.0f / a_5;
    }
    else
    {
        _S217 = a_5;
    }
    var o_3 : Unit_0 = atan_unit_0(_S217);
    var q_1 : i32;
    if(o_3.quarter_0)
    {
        q_1 = i32(1);
    }
    else
    {
        q_1 = i32(0);
    }
    if(high_0)
    {
        q_1 = i32(2) - q_1;
    }
    if(high_0)
    {
        _S217 = -1.0f;
    }
    else
    {
        _S217 = 1.0f;
    }
    return with_sign_of_0(eighths_0(q_1, _S217, o_3.v_8), x_8);
}

fn trig_sincos_0( x_9 : f32) -> vec2<f32>
{
    var o_4 : Reduced_0 = reduce_0(x_9);
    var s_7 : f32 = sin_kernel_0(o_4.r_4);
    var c_4 : f32 = cos_kernel_0(o_4.r_4);
    var _S218 : bool = (o_4.quadrant_0) == 0.0f;
    var sine_0 : f32;
    if(_S218)
    {
        sine_0 = s_7;
    }
    else
    {
        if((o_4.quadrant_0) == 1.0f)
        {
            sine_0 = c_4;
        }
        else
        {
            if((o_4.quadrant_0) == 2.0f)
            {
                sine_0 = - s_7;
            }
            else
            {
                sine_0 = - c_4;
            }
        }
    }
    var cosine_0 : f32;
    if(_S218)
    {
        cosine_0 = c_4;
    }
    else
    {
        if((o_4.quadrant_0) == 1.0f)
        {
            cosine_0 = - s_7;
        }
        else
        {
            if((o_4.quadrant_0) == 2.0f)
            {
                cosine_0 = - c_4;
            }
            else
            {
                cosine_0 = s_7;
            }
        }
    }
    return vec2<f32>(sine_0, cosine_0);
}

fn trig_cos_0( x_10 : f32) -> f32
{
    return trig_sincos_0(x_10).y;
}

fn trig_sin_0( x_11 : f32) -> f32
{
    return trig_sincos_0(x_11).x;
}

fn trig_atan2_0( y_2 : f32,  x_12 : f32) -> f32
{
    var ax_1 : f32 = abs(x_12);
    var ay_1 : f32 = abs(y_2);
    var _S219 : f32 = max(ax_1, ay_1);
    var t_2 : f32;
    if((_S219 > 0.0f))
    {
        t_2 = min(ax_1, ay_1) / _S219;
    }
    else
    {
        t_2 = 0.0f;
    }
    var o_5 : Unit_0 = atan_unit_0(t_2);
    var swap_0 : bool = (ay_1 > ax_1);
    var left_0 : bool = (x_12 < 0.0f);
    var q_2 : i32;
    if(o_5.quarter_0)
    {
        q_2 = i32(1);
    }
    else
    {
        q_2 = i32(0);
    }
    var n_4 : i32;
    if(swap_0)
    {
        if(left_0)
        {
            q_2 = i32(2) + q_2;
        }
        else
        {
            q_2 = i32(2) - q_2;
        }
        n_4 = q_2;
    }
    else
    {
        if(left_0)
        {
            q_2 = i32(4) - q_2;
        }
        n_4 = q_2;
    }
    var sign_3 : f32;
    if(swap_0 != left_0)
    {
        sign_3 = -1.0f;
    }
    else
    {
        sign_3 = 1.0f;
    }
    return with_sign_of_0(eighths_0(n_4, sign_3, o_5.v_8), y_2);
}

fn angle_0( y_3 : f32,  x_13 : f32) -> f32
{
    return trig_atan2_0(y_3, x_13);
}

fn erect_direction_0( p_3 : vec2<f32>,  id_3 : f32) -> vec3<f32>
{
    var a_6 : vec2<f32> = trig_sincos_0(p_3.y * id_3);
    var phi_0 : vec2<f32> = trig_sincos_0(p_3.x * id_3);
    var _S220 : f32 = a_6.y;
    return vec3<f32>(_S220 * phi_0.x, a_6.x, _S220 * phi_0.y);
}

fn exact_above_0( a_7 : f32,  b_2 : f32,  limit_0 : f32) -> bool
{
    var q_3 : f32 = a_7 * b_2;
    var e_0 : f32 = fma(a_7, b_2, - q_3);
    var _S221 : bool;
    if((q_3 > limit_0))
    {
        _S221 = true;
    }
    else
    {
        if(q_3 == limit_0)
        {
            _S221 = (e_0 > 0.0f);
        }
        else
        {
            _S221 = false;
        }
    }
    return _S221;
}

fn to_erect_0( sin_theta_0 : f32,  cos_theta_0 : f32,  p_4 : vec2<f32>,  r_9 : f32,  d_1 : f32) -> vec2<f32>
{
    if(r_9 == 0.0f)
    {
        return vec2<f32>(0.0f);
    }
    var vy_0 : f32 = sin_theta_0 * p_4.x / r_9;
    return vec2<f32>(d_1 * angle_0(vy_0, cos_theta_0), d_1 * trig_atan_0(sin_theta_0 * p_4.y / r_9 / sqrt(cos_theta_0 * cos_theta_0 + vy_0 * vy_0)));
}

fn trig_asin_0( x_14 : f32) -> f32
{
    var _S222 : f32 = min(abs(x_14), 1.0f);
    var high_1 : bool = (_S222 > 0.5f);
    var z_3 : f32;
    if(high_1)
    {
        z_3 = 0.5f * (1.0f - _S222);
    }
    else
    {
        z_3 = _S222 * _S222;
    }
    var s_8 : f32;
    if(high_1)
    {
        s_8 = sqrt(z_3);
    }
    else
    {
        s_8 = _S222;
    }
    var p_5 : f32 = s_8 + s_8 * z_3 * (0.16666659712791443f + z_3 * (0.075005106627941132f + z_3 * (0.044515721499919891f + z_3 * (0.031817615032196045f + z_3 * (0.014402598142623901f + z_3 * 0.037565212696790695f)))));
    var r_10 : f32;
    if(high_1)
    {
        r_10 = 1.5707963705062866f - 2.0f * p_5 + -4.37113882867379289e-08f;
    }
    else
    {
        r_10 = p_5;
    }
    return with_sign_of_0(r_10, x_14);
}

fn project_0( kind_0 : i32,  q_4 : Point_0,  d_2 : f32,  id_4 : f32) -> Point_0
{
    var _S223 : Point_0 = q_4;
    var x_15 : f32 = _S223.p_1.x;
    var y_4 : f32 = _S223.p_1.y;
    var _S224 : vec2<f32> = _S223.p_1;
    var o_6 : vec2<f32>;
    var _S225 : bool;
    var s_9 : f32;
    switch(kind_0)
    {
    case i32(1):
        {
            var theta_0 : f32 = sqrt(x_15 * x_15 + y_4 * y_4) * id_4;
            if((theta_0 >= 1.5707963705062866f))
            {
                var _S226 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f) * _S223.p_1;
                _S223.far_0 = true;
                o_6 = _S226;
            }
            else
            {
                if(theta_0 != 0.0f)
                {
                    o_6 = vec2<f32>((trig_tan_0(theta_0) / theta_0)) * _S223.p_1;
                }
                else
                {
                    o_6 = _S224;
                }
            }
        }
    case i32(4):
        {
            var r_11 : f32 = sqrt(x_15 * x_15 + y_4 * y_4) * id_4;
            if(r_11 == 0.0f)
            {
                s_9 = 1.0f;
            }
            else
            {
                s_9 = trig_atan_0(r_11) / r_11;
            }
            o_6 = vec2<f32>(s_9) * _S223.p_1;
        }
    case i32(2):
        {
            var xs_3 : f32 = x_15 * id_4;
            o_6 = vec2<f32>(d_2 * trig_tan_0(xs_3), y_4 / trig_cos_0(xs_3));
        }
    case i32(7):
        {
            var xs_4 : f32 = d_2 * trig_atan_0(x_15 * id_4);
            o_6 = vec2<f32>(xs_4, y_4 * trig_cos_0(xs_4 * id_4));
        }
    case i32(8), i32(11):
        {
            var r_12 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var theta_1 : f32 = r_12 * id_4;
            if(theta_1 == 0.0f)
            {
                s_9 = id_4;
            }
            else
            {
                s_9 = trig_sin_0(theta_1) / r_12;
            }
            var vx_0 : f32 = trig_cos_0(theta_1);
            var vy_1 : f32 = s_9 * x_15;
            var n_5 : f32 = sqrt(vx_0 * vx_0 + vy_1 * vy_1);
            var along_0 : f32 = d_2 * angle_0(vy_1, vx_0);
            if(kind_0 == i32(8))
            {
                o_6 = vec2<f32>(along_0, d_2 * s_9 * y_4 / n_5);
            }
            else
            {
                o_6 = vec2<f32>(along_0, d_2 * trig_atan_0(s_9 * y_4 / n_5));
            }
        }
    case i32(5):
        {
            var phi_1 : f32 = x_15 * id_4;
            var s_10 : f32 = d_2 * trig_sin_0(phi_1);
            var r_13 : f32 = sqrt(s_10 * s_10 + y_4 * y_4);
            if(r_13 == 0.0f)
            {
                s_9 = 0.0f;
            }
            else
            {
                s_9 = d_2 * angle_0(r_13, d_2 * trig_cos_0(phi_1)) / r_13;
            }
            o_6 = vec2<f32>(s_9 * s_10, s_9 * y_4);
        }
    case i32(3):
        {
            var phi_2 : f32 = x_15 * id_4;
            o_6 = vec2<f32>(d_2 * trig_tan_0(phi_2), d_2 * trig_tan_0(y_4 * id_4) / trig_cos_0(phi_2));
        }
    case i32(10):
        {
            o_6 = vec2<f32>(d_2 * angle_0(x_15, d_2), d_2 * angle_0(y_4, sqrt(d_2 * d_2 + x_15 * x_15)));
        }
    case i32(6):
        {
            var v_11 : vec3<f32> = erect_direction_0(_S223.p_1, id_4);
            var _S227 : f32 = v_11.x;
            var _S228 : f32 = v_11.y;
            var r_14 : f32 = sqrt(_S227 * _S227 + _S228 * _S228);
            if(r_14 == 0.0f)
            {
                o_6 = vec2<f32>(0.0f);
            }
            else
            {
                o_6 = vec2<f32>((d_2 * angle_0(r_14, v_11.z) / r_14)) * v_11.xy;
            }
        }
    case i32(9):
        {
            o_6 = vec2<f32>(x_15, d_2 * trig_tan_0(y_4 * id_4));
        }
    case i32(12):
        {
            o_6 = vec2<f32>(x_15, d_2 * trig_atan_0(y_4 * id_4));
        }
    case i32(13):
        {
            var r_15 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var _S229 : bool = (r_15 < d_2);
            if(_S229)
            {
                _S225 = exact_above_0(r_15, id_4, 1.0f);
            }
            else
            {
                _S225 = false;
            }
            _S223.finite_0 = !_S225;
            var c_5 : f32;
            if(_S229)
            {
                var _S230 : f32 = min(r_15 * id_4, 1.0f);
                var _S231 : f32 = sqrt((1.0f - _S230) * (1.0f + _S230));
                s_9 = _S230;
                c_5 = _S231;
            }
            else
            {
                s_9 = 1.0f;
                c_5 = 6.12323426292583927e-17f;
            }
            o_6 = to_erect_0(s_9, c_5, _S223.p_1, r_15, d_2);
        }
    case i32(14):
        {
            o_6 = vec2<f32>(d_2) * erect_direction_0(_S223.p_1, id_4).xy;
        }
    case i32(15):
        {
            var xs_5 : f32 = x_15 * id_4;
            var ys_2 : f32 = y_4 * id_4;
            var rh_0 : f32 = sqrt(xs_5 * xs_5 + ys_2 * ys_2);
            if((rh_0 < 1.00000001335143196e-10f))
            {
                const _S232 : vec2<f32> = vec2<f32>(0.0f, 1.5999999791857664e+16f);
                _S223.far_0 = true;
                o_6 = _S232;
                break;
            }
            var latitude_0 : f32 = trig_asin_0(clamp(4.0f * ys_2 / (4.0f + rh_0 * rh_0), -1.0f, 1.0f)) * d_2;
            var cosc_0 : f32 = fma(- rh_0, rh_0, 4.0f);
            if(cosc_0 != 0.0f)
            {
                _S225 = true;
            }
            else
            {
                _S225 = ((abs(xs_5)) >= 1.00000001335143196e-10f);
            }
            if(_S225)
            {
                o_6 = vec2<f32>(angle_0(4.0f * xs_5, cosc_0) * d_2, latitude_0);
            }
            else
            {
                var _S233 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f, latitude_0);
                _S223.far_0 = true;
                o_6 = _S233;
            }
        }
    case i32(16):
        {
            var lon_0 : f32 = x_15 * id_4;
            var lat_0 : f32 = y_4 * id_4;
            var cosphi_0 : f32 = trig_cos_0(lat_0);
            var below_0 : f32 = fma(cosphi_0, trig_cos_0(lon_0), 1.0f);
            var _S234 : bool = below_0 != 0.0f;
            _S223.finite_0 = _S234;
            if(_S234)
            {
                s_9 = d_2 * 2.0f / below_0;
            }
            else
            {
                s_9 = 0.0f;
            }
            o_6 = vec2<f32>(s_9 * cosphi_0 * trig_sin_0(lon_0), s_9 * trig_sin_0(lat_0));
        }
    case i32(17):
        {
            var r_16 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var _S235 : bool = (r_16 < (d_2 * 2.0f));
            if(_S235)
            {
                _S225 = exact_above_0(r_16, id_4, 2.0f);
            }
            else
            {
                _S225 = false;
            }
            _S223.finite_0 = !_S225;
            if(_S235)
            {
                var _S236 : f32 = min(r_16 * id_4 * 0.5f, 1.0f);
                var c2_0 : f32 = sqrt((1.0f - _S236) * (1.0f + _S236));
                var c_6 : f32 = 1.0f - 2.0f * _S236 * _S236;
                var vy_2 : f32 = x_15 * id_4 * c2_0;
                o_6 = vec2<f32>(d_2 * angle_0(vy_2, c_6), d_2 * trig_atan_0(y_4 * id_4 * c2_0 / sqrt(c_6 * c_6 + vy_2 * vy_2)));
            }
            else
            {
                o_6 = to_erect_0(1.0f, 6.12323426292583927e-17f, _S223.p_1, r_16, d_2);
            }
        }
    case i32(18):
        {
            var lambda_0 : f32 = x_15 / d_2;
            var phi_3 : f32 = y_4 / d_2;
            var _S237 : f32 = 0.5f * phi_3;
            var _S238 : f32 = 0.5f * lambda_0;
            var cc_0 : f32 = trig_cos_0(_S237) * trig_cos_0(_S238);
            var ss_0 : f32 = trig_sin_0(_S237) * trig_sin_0(_S238);
            var sum_0 : f32 = 2.0f * (cc_0 * cc_0 + ss_0 * ss_0);
            if((sum_0 < 1.00000001335143196e-10f))
            {
                var _S239 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f);
                _S223.far_0 = true;
                o_6 = _S239;
            }
            else
            {
                var _S240 : f32 = d_2 * sqrt(2.0f / sum_0);
                o_6 = vec2<f32>(_S240 * trig_cos_0(phi_3) * trig_sin_0(lambda_0), _S240 * trig_sin_0(phi_3));
            }
        }
    case i32(19):
        {
            var r_17 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var rho_0 : f32 = r_17 * id_4;
            if((rho_0 < -1.4700000286102295f))
            {
                _S225 = true;
            }
            else
            {
                _S225 = (rho_0 > 1.4700000286102295f);
            }
            if(_S225)
            {
                var _S241 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f);
                _S223.far_0 = true;
                o_6 = _S241;
                break;
            }
            var theta_2 : f32 = angle_0(rho_0, sqrt((1.4700000286102295f - rho_0) * (1.4700000286102295f + rho_0))) / 0.71299999952316284f;
            o_6 = to_erect_0(trig_sin_0(theta_2), trig_cos_0(theta_2), _S223.p_1, r_17, d_2);
        }
    case i32(20):
        {
            var v_12 : vec3<f32> = erect_direction_0(_S223.p_1, id_4);
            var _S242 : f32 = v_12.x;
            var _S243 : f32 = v_12.y;
            var h_2 : f32 = sqrt(_S242 * _S242 + _S243 * _S243);
            var rho_1 : f32 = 1.4700000286102295f * d_2 * trig_sin_0(angle_0(h_2, v_12.z) * 0.71299999952316284f);
            if(h_2 == 0.0f)
            {
                o_6 = vec2<f32>(rho_1, 0.0f);
            }
            else
            {
                o_6 = vec2<f32>((rho_1 / h_2)) * v_12.xy;
            }
        }
    default :
        {
            o_6 = _S224;
        }
    }
    if(_S223.finite_0)
    {
    }
    else
    {
        o_6 = vec2<f32>(0.0f);
    }
    _S223.p_1 = o_6;
    return _S223;
}

fn fits_0( a_8 : f32,  b_3 : f32) -> bool
{
    var _S244 : f32 = abs(b_3);
    var _S245 : bool;
    if((_S244 <= 1.0f))
    {
        _S245 = true;
    }
    else
    {
        _S245 = ((abs(a_8)) <= (3.4028234663852886e+38f / _S244));
    }
    return _S245;
}

fn sums_0( a_9 : f32,  b_4 : f32) -> bool
{
    return ((abs(a_9)) <= (3.4028234663852886e+38f - abs(b_4)));
}

fn coordinates_0( point_1 : vec2<f32>,  m_5 : Modifier_0) -> Point_0
{
    var q_5 : Point_0 = point_of_0(point_1 * vec2<f32>(m_5.maps_0.x));
    var first_3 : i32 = i32(m_5.projection_0.x);
    var second_0 : i32 = i32(m_5.projection_0.y);
    if(first_3 != i32(0))
    {
        q_5 = project_0(first_3, q_5, m_5.projection_0.z, m_5.projection_0.w);
    }
    var constant_0 : bool;
    if(q_5.far_0)
    {
        if(first_3 == i32(19))
        {
            constant_0 = true;
        }
        else
        {
            if(first_3 == i32(15))
            {
                constant_0 = (q_5.p_1.x) == 0.0f;
            }
            else
            {
                constant_0 = false;
            }
        }
    }
    else
    {
        constant_0 = false;
    }
    var _S246 : bool = second_0 != i32(0);
    if(_S246)
    {
    }
    else
    {
        constant_0 = false;
    }
    if(constant_0)
    {
        q_5.finite_0 = (m_5.stand_in_0.z) != 0.0f;
        q_5.far_0 = false;
        q_5.p_1 = m_5.stand_in_0.xy;
    }
    else
    {
        if(_S246)
        {
            constant_0 = q_5.finite_0;
        }
        else
        {
            constant_0 = false;
        }
        if(constant_0)
        {
            constant_0 = !q_5.far_0;
        }
        else
        {
            constant_0 = false;
        }
        if(constant_0)
        {
            q_5 = project_0(second_0, q_5, m_5.projection_0.z, m_5.projection_0.w);
        }
    }
    var p_6 : vec2<f32> = q_5.p_1;
    var model_0 : f32 = m_5.maps_0.y;
    if(q_5.finite_0)
    {
        var _S247 : f32 = p_6.x;
        constant_0 = fits_0(_S247, _S247);
    }
    else
    {
        constant_0 = false;
    }
    if(constant_0)
    {
        var _S248 : f32 = p_6.y;
        constant_0 = fits_0(_S248, _S248);
    }
    else
    {
        constant_0 = false;
    }
    var ok_0 : bool;
    if(constant_0)
    {
        var _S249 : f32 = p_6.x;
        var _S250 : f32 = p_6.y;
        ok_0 = sums_0(_S249 * _S249, _S250 * _S250);
    }
    else
    {
        ok_0 = false;
    }
    var ru2_0 : f32;
    if(ok_0)
    {
        var _S251 : f32 = p_6.x;
        var _S252 : f32 = p_6.y;
        ru2_0 = _S251 * _S251 + _S252 * _S252;
    }
    else
    {
        ru2_0 = 0.0f;
    }
    var p_7 : vec2<f32>;
    if(model_0 == 1.0f)
    {
        if(ok_0)
        {
            ok_0 = fits_0(m_5.distortion_0.x, ru2_0);
        }
        else
        {
            ok_0 = false;
        }
        var poly2_0 : f32 = m_5.distortion_0.y + m_5.distortion_0.x * ru2_0;
        if(ok_0)
        {
            constant_0 = fits_0(p_6.x, poly2_0);
        }
        else
        {
            constant_0 = false;
        }
        if(constant_0)
        {
            constant_0 = fits_0(p_6.y, poly2_0);
        }
        else
        {
            constant_0 = false;
        }
        var _S253 : vec2<f32> = p_6 * vec2<f32>(poly2_0);
        ok_0 = constant_0;
        p_7 = _S253;
    }
    else
    {
        if(model_0 == 2.0f)
        {
            if(ok_0)
            {
                constant_0 = fits_0(m_5.distortion_0.x, ru2_0);
            }
            else
            {
                constant_0 = false;
            }
            if(constant_0)
            {
                constant_0 = fits_0(m_5.distortion_0.y * ru2_0, ru2_0);
            }
            else
            {
                constant_0 = false;
            }
            if(constant_0)
            {
                ok_0 = fits_0(m_5.distortion_0.y, ru2_0);
            }
            else
            {
                ok_0 = false;
            }
            var poly4_0 : f32 = 1.0f + (m_5.distortion_0.x * ru2_0 + m_5.distortion_0.y * ru2_0 * ru2_0);
            if(ok_0)
            {
                constant_0 = fits_0(p_6.x, poly4_0);
            }
            else
            {
                constant_0 = false;
            }
            if(constant_0)
            {
                constant_0 = fits_0(p_6.y, poly4_0);
            }
            else
            {
                constant_0 = false;
            }
            var _S254 : vec2<f32> = p_6 * vec2<f32>(poly4_0);
            ok_0 = constant_0;
            p_7 = _S254;
        }
        else
        {
            if(model_0 == 3.0f)
            {
                var r_18 : f32 = sqrt(ru2_0);
                if(ok_0)
                {
                    constant_0 = fits_0(m_5.distortion_0.x, ru2_0);
                }
                else
                {
                    constant_0 = false;
                }
                if(constant_0)
                {
                    constant_0 = fits_0(m_5.distortion_0.x * ru2_0, r_18);
                }
                else
                {
                    constant_0 = false;
                }
                if(constant_0)
                {
                    ok_0 = fits_0(m_5.distortion_0.y, ru2_0);
                }
                else
                {
                    ok_0 = false;
                }
                var poly3_0 : f32 = m_5.distortion_0.x * ru2_0 * r_18 + m_5.distortion_0.y * ru2_0 + m_5.distortion_0.z * r_18 + m_5.distortion_0.w;
                if(ok_0)
                {
                    constant_0 = fits_0(p_6.x, poly3_0);
                }
                else
                {
                    constant_0 = false;
                }
                if(constant_0)
                {
                    constant_0 = fits_0(p_6.y, poly3_0);
                }
                else
                {
                    constant_0 = false;
                }
                var _S255 : vec2<f32> = p_6 * vec2<f32>(poly3_0);
                ok_0 = constant_0;
                p_7 = _S255;
            }
            else
            {
                p_7 = p_6;
            }
        }
    }
    q_5.finite_0 = ok_0;
    if(ok_0)
    {
    }
    else
    {
        p_7 = vec2<f32>(0.0f);
    }
    q_5.p_1 = p_7;
    return q_5;
}

fn tca_poly3_0( q_6 : Point_0,  v_13 : f32,  c_7 : f32,  b_5 : f32,  roots_0 : bool) -> Point_0
{
    var _S256 : Point_0 = q_6;
    var p_8 : vec2<f32> = _S256.p_1;
    var ok_1 : bool;
    if(_S256.finite_0)
    {
        var _S257 : f32 = p_8.x;
        ok_1 = fits_0(_S257, _S257);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        var _S258 : f32 = p_8.y;
        ok_1 = fits_0(_S258, _S258);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        var _S259 : f32 = p_8.x;
        var _S260 : f32 = p_8.y;
        ok_1 = sums_0(_S259 * _S259, _S260 * _S260);
    }
    else
    {
        ok_1 = false;
    }
    var ru2_1 : f32;
    if(ok_1)
    {
        var _S261 : f32 = p_8.x;
        var _S262 : f32 = p_8.y;
        ru2_1 = _S261 * _S261 + _S262 * _S262;
    }
    else
    {
        ru2_1 = 0.0f;
    }
    if(ok_1)
    {
        ok_1 = fits_0(b_5, ru2_1);
    }
    else
    {
        ok_1 = false;
    }
    var poly2_1 : f32;
    if(roots_0)
    {
        poly2_1 = b_5 * ru2_1 + c_7 * sqrt(ru2_1) + v_13;
    }
    else
    {
        poly2_1 = b_5 * ru2_1 + v_13;
    }
    if(ok_1)
    {
        ok_1 = fits_0(p_8.x, poly2_1);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        ok_1 = fits_0(p_8.y, poly2_1);
    }
    else
    {
        ok_1 = false;
    }
    _S256.finite_0 = ok_1;
    var _S263 : vec2<f32>;
    if(ok_1)
    {
        _S263 = p_8 * vec2<f32>(poly2_1);
    }
    else
    {
        _S263 = vec2<f32>(0.0f);
    }
    _S256.p_1 = _S263;
    return _S256;
}

fn tca_1( q_7 : Point_0,  blue_0 : bool,  m_6 : Modifier_0) -> Point_0
{
    var _S264 : Point_0 = q_7;
    var model_1 : f32 = m_6.maps_0.z;
    var _S265 : bool;
    if(model_1 == 1.0f)
    {
        var k_3 : f32;
        if(blue_0)
        {
            k_3 = m_6.tca_0.y;
        }
        else
        {
            k_3 = m_6.tca_0.x;
        }
        if(_S264.finite_0)
        {
            _S265 = fits_0(_S264.p_1.x, k_3);
        }
        else
        {
            _S265 = false;
        }
        if(_S265)
        {
            _S265 = fits_0(_S264.p_1.y, k_3);
        }
        else
        {
            _S265 = false;
        }
        _S264.finite_0 = _S265;
        var _S266 : vec2<f32>;
        if(_S265)
        {
            _S266 = _S264.p_1 * vec2<f32>(k_3);
        }
        else
        {
            _S266 = vec2<f32>(0.0f);
        }
        _S264.p_1 = _S266;
        return _S264;
    }
    if(model_1 == 2.0f)
    {
        var _S267 : f32 = m_6.tca_0.z;
        if(_S267 == 0.0f)
        {
            _S265 = (m_6.tca_0.w) == 0.0f;
        }
        else
        {
            _S265 = false;
        }
        var roots_1 : bool = !_S265;
        var _S268 : Point_0;
        if(blue_0)
        {
            _S268 = tca_poly3_0(_S264, m_6.tca_0.y, m_6.tca_0.w, m_6.tca_b_0.y, roots_1);
        }
        else
        {
            _S268 = tca_poly3_0(_S264, m_6.tca_0.x, _S267, m_6.tca_b_0.x, roots_1);
        }
        return _S268;
    }
    return _S264;
}

fn nan_checks_0( m_7 : Modifier_0) -> bool
{
    return (m_7.checks_0.x) != 0.0f;
}

fn pixel_1( point_2 : Point_0,  m_8 : Modifier_0) -> Point_0
{
    var _S269 : Point_0 = point_2;
    var u_1 : vec2<f32> = _S269.p_1 + m_8.frame_0.yz;
    var _S270 : bool;
    if(_S269.finite_0)
    {
        _S270 = fits_0(u_1.x, m_8.frame_0.w);
    }
    else
    {
        _S270 = false;
    }
    if(_S270)
    {
        _S270 = fits_0(u_1.y, m_8.frame_0.w);
    }
    else
    {
        _S270 = false;
    }
    _S269.finite_0 = _S270;
    var _S271 : vec2<f32>;
    if(_S270)
    {
        _S271 = u_1 * vec2<f32>(m_8.frame_0.w);
    }
    else
    {
        _S271 = vec2<f32>(0.0f);
    }
    _S269.p_1 = _S271;
    return _S269;
}

fn blacked_0( point_3 : Point_0,  m_9 : Modifier_0) -> bool
{
    var _S272 : bool;
    if(nan_checks_0(m_9))
    {
        _S272 = !pixel_1(point_3, m_9).finite_0;
    }
    else
    {
        _S272 = false;
    }
    return _S272;
}

fn lensfun_position_0( _S273 : Point_0,  _S274 : Modifier_0) -> vec2<f32>
{
    var at_5 : Point_0 = pixel_1(_S273, _S274);
    var _S275 : vec4<u32> = params_0.lens_0.bounds_0;
    var last_1 : vec2<f32> = vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f);
    if(!at_5.finite_0)
    {
        return last_1;
    }
    return clamp(at_5.p_1 - vec2<f32>(_S275.xy), vec2<f32>(0.0f), last_1);
}

@compute
@workgroup_size(16, 16, 1)
fn lensfun_main(@builtin(global_invocation_id) id_5 : vec3<u32>)
{
    var _S276 : u32 = id_5.x;
    var _S277 : bool;
    if((_S276 >= (params_0.pass_0.width_0)))
    {
        _S277 = true;
    }
    else
    {
        _S277 = ((id_5.y) >= (params_0.pass_0.height_0));
    }
    if(_S277)
    {
        return;
    }
    var m_10 : Modifier_0 = modifier_0();
    var point_4 : Point_0 = coordinates_0(normalized_0(vec2<f32>(params_0.lens_0.output_origin_0 + id_5.xy), m_10), m_10);
    var at_red_0 : Point_0 = tca_1(point_4, false, m_10);
    var at_blue_0 : Point_0 = tca_1(point_4, true, m_10);
    var slots_3 : vec4<f32> = vec4<f32>(0.0f);
    var red_0 : f32;
    if(blacked_0(at_red_0, m_10))
    {
        red_0 = 0.0f;
    }
    else
    {
        red_0 = sample_0(lensfun_position_0(at_red_0, m_10), slots_3, false).x;
    }
    var green_0 : vec4<f32>;
    if(blacked_0(point_4, m_10))
    {
        green_0 = slots_3;
    }
    else
    {
        green_0 = sample_0(lensfun_position_0(point_4, m_10), slots_3, false);
    }
    var blue_1 : f32;
    if(blacked_0(at_blue_0, m_10))
    {
        blue_1 = 0.0f;
    }
    else
    {
        blue_1 = sample_0(lensfun_position_0(at_blue_0, m_10), slots_3, false).z;
    }
    output_0[id_5.y * params_0.pass_0.width_0 + _S276] = vec4<f32>(red_0, green_0.y, blue_1, green_0.w);
    return;
}

fn s_fwd_position_0( _S278 : vec2<f32>,  _S279 : f32,  _S280 : u32,  _S281 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S282 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S281.primal_0, _S281.differential_0 );
    var _S283 : DiffPair_float_0 = s_fwd_spline_0(u32(0), u32(1) + _S280, params_0.lens_0.nc_0, _S279, _S282);
    var _S284 : DiffPair_float_0 = DiffPair_float_0( _S283.primal_0, _S283.differential_0 );
    var _S285 : DiffPair_float_0 = DiffPair_float_0( _S278.x, 0.0f );
    var _S286 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.w2_0, 0.0f );
    var _S287 : DiffPair_float_0 = fused_forward_0(_S284, _S285, _S286);
    var _S288 : DiffPair_float_0 = DiffPair_float_0( _S278.y, 0.0f );
    var _S289 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.h2_0, 0.0f );
    var _S290 : DiffPair_float_0 = fused_forward_0(_S284, _S288, _S289);
    var _S291 : vec2<f32> = vec2<f32>(0.0f);
    var _S292 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S287.primal_0 - f32(params_0.lens_0.bounds_0.x), _S290.primal_0 - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(_S287.differential_0, _S290.differential_0) );
    var _S293 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(0.0f), _S291 );
    var _S294 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f), _S291 );
    var _S295 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_clamp_vector_0(_S292, _S293, _S294);
    var _S296 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S295.primal_0, _S295.differential_0 );
    return _S296;
}

fn s_fwd_brightness_0( _S297 : i32,  _S298 : i32,  _S299 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S300 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S299.primal_0, _S299.differential_0 );
    var _S301 : DiffPair_float_0 = s_fwd_spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S297) - params_0.lens_0.w2_0, f32(_S298) - params_0.lens_0.h2_0), _S300);
    var _S302 : DiffPair_float_0 = DiffPair_float_0( 9.9999997473787516e-05f, 0.0f );
    var _S303 : DiffPair_float_0 = DiffPair_float_0( _S301.primal_0, _S301.differential_0 );
    var _S304 : DiffPair_float_0 = _d_max_0(_S302, _S303);
    var _S305 : DiffPair_float_0 = DiffPair_float_0( _S304.primal_0, _S304.differential_0 );
    return _S305;
}

fn s_fwd_tap_1( _S306 : i32,  _S307 : i32,  _S308 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S309 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S310 : vec4<u32> = params_0.lens_0.bounds_0;
    var offset_1 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_11 : vec4<f32> = input_0[(_S307 + offset_1.y) * i32(params_0.lens_0.input_size_0.x) + _S306 + offset_1.x];
    var _S311 : bool;
    if(!_S309)
    {
        _S311 = true;
    }
    else
    {
        _S311 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S311)
    {
        var _S312 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_11, vec4<f32>(0.0f) );
        return _S312;
    }
    var _S313 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S308.primal_0, _S308.differential_0 );
    var _S314 : DiffPair_float_0 = s_fwd_brightness_0(i32(_S310.x) + _S306, i32(_S310.y) + _S307, _S313);
    var _S315 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_11, vec4<f32>(0.0f) - vec4<f32>((_S314.differential_0 / _S314.primal_0)) * s_11 );
    return _S315;
}

fn s_fwd_sample_0( _S316 : DiffPair_vectorx3Cfloatx2C2x3E_0,  _S317 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S318 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S319 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S316.primal_0, _S316.differential_0 );
    var _S320 : DiffPair_Pixel4c_0 = s_fwd_pixel4c_0(i32(1), _S319, params_0.lens_0.bounds_0.zw);
    var _S321 : i32 = Pixel4c_row_0(_S320.primal_0, i32(0));
    var _S322 : i32 = Pixel4c_column_0(_S320.primal_0, i32(0));
    var _S323 : i32 = Pixel4c_column_0(_S320.primal_0, i32(1));
    var _S324 : i32 = Pixel4c_column_0(_S320.primal_0, i32(2));
    var _S325 : i32 = Pixel4c_column_0(_S320.primal_0, i32(3));
    var _S326 : i32 = Pixel4c_row_0(_S320.primal_0, i32(1));
    var _S327 : i32 = Pixel4c_row_0(_S320.primal_0, i32(2));
    var _S328 : i32 = Pixel4c_row_0(_S320.primal_0, i32(3));
    var _S329 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S317.primal_0, _S317.differential_0 );
    var _S330 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S322, _S321, _S329, _S318);
    var _S331 : vec4<f32> = vec4<f32>(_S320.primal_0.kx_0[i32(0)]);
    var _S332 : vec4<f32> = vec4<f32>(_S320.differential_0.kx_1[i32(0)]);
    var _S333 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S323, _S321, _S329, _S318);
    var _S334 : vec4<f32> = vec4<f32>(_S320.primal_0.kx_0[i32(1)]);
    var _S335 : vec4<f32> = vec4<f32>(_S320.differential_0.kx_1[i32(1)]);
    var _S336 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S324, _S321, _S329, _S318);
    var _S337 : vec4<f32> = vec4<f32>(_S320.primal_0.kx_0[i32(2)]);
    var _S338 : vec4<f32> = vec4<f32>(_S320.differential_0.kx_1[i32(2)]);
    var _S339 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S325, _S321, _S329, _S318);
    var _S340 : vec4<f32> = vec4<f32>(_S320.primal_0.kx_0[i32(3)]);
    var _S341 : vec4<f32> = vec4<f32>(_S320.differential_0.kx_1[i32(3)]);
    var h_3 : vec4<f32> = _S331 * _S330.primal_0 + _S334 * _S333.primal_0 + _S337 * _S336.primal_0 + _S340 * _S339.primal_0;
    var _S342 : vec4<f32> = vec4<f32>(_S320.primal_0.ky_0[i32(0)]);
    var _S343 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S322, _S326, _S329, _S318);
    var _S344 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S323, _S326, _S329, _S318);
    var _S345 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S324, _S326, _S329, _S318);
    var _S346 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S325, _S326, _S329, _S318);
    var h_4 : vec4<f32> = _S331 * _S343.primal_0 + _S334 * _S344.primal_0 + _S337 * _S345.primal_0 + _S340 * _S346.primal_0;
    var _S347 : vec4<f32> = vec4<f32>(_S320.primal_0.ky_0[i32(1)]);
    var _S348 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S322, _S327, _S329, _S318);
    var _S349 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S323, _S327, _S329, _S318);
    var _S350 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S324, _S327, _S329, _S318);
    var _S351 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S325, _S327, _S329, _S318);
    var h_5 : vec4<f32> = _S331 * _S348.primal_0 + _S334 * _S349.primal_0 + _S337 * _S350.primal_0 + _S340 * _S351.primal_0;
    var _S352 : vec4<f32> = vec4<f32>(_S320.primal_0.ky_0[i32(2)]);
    var _S353 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S322, _S328, _S329, _S318);
    var _S354 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S323, _S328, _S329, _S318);
    var _S355 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S324, _S328, _S329, _S318);
    var _S356 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S325, _S328, _S329, _S318);
    var h_6 : vec4<f32> = _S331 * _S353.primal_0 + _S334 * _S354.primal_0 + _S337 * _S355.primal_0 + _S340 * _S356.primal_0;
    var _S357 : vec4<f32> = vec4<f32>(_S320.primal_0.ky_0[i32(3)]);
    var sum_1 : vec4<f32> = _S342 * h_3 + _S347 * h_4 + _S352 * h_5 + _S357 * h_6;
    var _S358 : vec4<f32> = vec4<f32>(_S320.primal_0.scale_1);
    var _S359 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( sum_1 * _S358, (vec4<f32>(_S320.differential_0.ky_1[i32(0)]) * h_3 + (_S332 * _S330.primal_0 + _S330.differential_0 * _S331 + (_S335 * _S333.primal_0 + _S333.differential_0 * _S334) + (_S338 * _S336.primal_0 + _S336.differential_0 * _S337) + (_S341 * _S339.primal_0 + _S339.differential_0 * _S340)) * _S342 + (vec4<f32>(_S320.differential_0.ky_1[i32(1)]) * h_4 + (_S332 * _S343.primal_0 + _S343.differential_0 * _S331 + (_S335 * _S344.primal_0 + _S344.differential_0 * _S334) + (_S338 * _S345.primal_0 + _S345.differential_0 * _S337) + (_S341 * _S346.primal_0 + _S346.differential_0 * _S340)) * _S347) + (vec4<f32>(_S320.differential_0.ky_1[i32(2)]) * h_5 + (_S332 * _S348.primal_0 + _S348.differential_0 * _S331 + (_S335 * _S349.primal_0 + _S349.differential_0 * _S334) + (_S338 * _S350.primal_0 + _S350.differential_0 * _S337) + (_S341 * _S351.primal_0 + _S351.differential_0 * _S340)) * _S352) + (vec4<f32>(_S320.differential_0.ky_1[i32(3)]) * h_6 + (_S332 * _S353.primal_0 + _S353.differential_0 * _S331 + (_S335 * _S354.primal_0 + _S354.differential_0 * _S334) + (_S338 * _S355.primal_0 + _S355.differential_0 * _S337) + (_S341 * _S356.primal_0 + _S356.differential_0 * _S340)) * _S357)) * _S358 + vec4<f32>(_S320.differential_0.scale_2) * sum_1 );
    return _S359;
}

fn s_fwd_lens_0( _S360 : vec2<u32>,  _S361 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S362 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var at_6 : vec2<u32> = params_0.lens_0.output_origin_0 + _S360;
    var _S363 : f32 = (f32(at_6.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S364 : f32 = (f32(at_6.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_1 : vec2<f32> = vec2<f32>(_S363, _S364);
    var radius_2 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S363, _S364);
    var _S365 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S361.primal_0, _S361.differential_0 );
    var _S366 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(0), _S365);
    var _S367 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S366.primal_0, _S366.differential_0 );
    var _S368 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S367, _S365, _S362);
    var _S369 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(1), _S365);
    var _S370 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S369.primal_0, _S369.differential_0 );
    var _S371 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S370, _S365, _S362);
    var _S372 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(2), _S365);
    var _S373 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S372.primal_0, _S372.differential_0 );
    var _S374 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S373, _S365, _S362);
    var _S375 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(_S368.primal_0.x, _S371.primal_0.y, _S374.primal_0.z, _S371.primal_0.w), vec4<f32>(_S368.differential_0.x, _S371.differential_0.y, _S374.differential_0.z, _S371.differential_0.w) );
    return _S375;
}

fn along_1( _S376 : vec4<f32>,  _S377 : vec2<u32>) -> vec4<f32>
{
    var _S378 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), _S376 );
    return s_fwd_lens_0(_S377, _S378, true).differential_0;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_backward(@builtin(global_invocation_id) id_6 : vec3<u32>)
{
    var _S379 : u32 = id_6.x;
    var _S380 : bool;
    if((_S379 >= (params_0.pass_0.width_0)))
    {
        _S380 = true;
    }
    else
    {
        _S380 = ((id_6.y) >= (params_0.pass_0.height_0));
    }
    if(_S380)
    {
        return;
    }
    var i_6 : u32 = id_6.y * params_0.pass_0.width_0 + _S379;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_6] = vec4<f32>(0.0f);
        return;
    }
    var d_out_0 : vec3<f32> = derivative_in_0[i_6].xyz;
    var _S381 : vec2<u32> = id_6.xy;
    derivative_out_0[i_6] = vec4<f32>(dot(along_1(vec4<f32>(1.0f, 0.0f, 0.0f, 0.0f), _S381).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 1.0f, 0.0f, 0.0f), _S381).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 0.0f, 1.0f, 0.0f), _S381).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 0.0f, 0.0f, 1.0f), _S381).xyz, d_out_0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_forward_diff(@builtin(global_invocation_id) id_7 : vec3<u32>)
{
    var _S382 : u32 = id_7.x;
    var _S383 : bool;
    if((_S382 >= (params_0.pass_0.width_0)))
    {
        _S383 = true;
    }
    else
    {
        _S383 = ((id_7.y) >= (params_0.pass_0.height_0));
    }
    if(_S383)
    {
        return;
    }
    var i_7 : u32 = id_7.y * params_0.pass_0.width_0 + _S382;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_7] = vec4<f32>(0.0f);
        return;
    }
    derivative_out_0[i_7] = along_1(derivative_in_0[i_7], id_7.xy);
    return;
}

