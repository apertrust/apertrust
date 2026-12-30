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
    var first_x_0 : i32;
    var normh_0 : f32 = taps_0(itor_5, _S135, &(_S136), &(first_x_0));
    p_0.kx_0 = _S136;
    var _S137 : f32 = at_3.y;
    var _S138 : array<f32, i32(6)> = p_0.ky_0;
    var first_y_0 : i32;
    var normv_0 : f32 = taps_0(itor_5, _S137, &(_S138), &(first_y_0));
    p_0.ky_0 = _S138;
    p_0.scale_1 = 1.0f / (normh_0 * normv_0);
    var w_4 : i32 = width_3(itor_5);
    p_0.x0_2 = first_x_0;
    p_0.y0_1 = first_y_0;
    var ix_0 : i32 = first_x_0 + w_4 - i32(1);
    var iy_0 : i32 = first_y_0 + w_4 - i32(1);
    var _S139 : i32 = i32(size_0.x);
    p_0.last_x_0 = _S139 - i32(1);
    var _S140 : i32 = i32(size_0.y);
    p_0.last_y_0 = _S140 - i32(1);
    p_0.count_0 = i32(2) * w_4;
    var _S141 : bool;
    if((ix_0 < i32(-1)))
    {
        _S141 = true;
    }
    else
    {
        _S141 = (iy_0 < i32(-1));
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
    var _S150 : i32 = _S144;
    var _S151 : f32 = dpat_0.primal_0.y;
    var _S152 : f32 = dpat_0.differential_0.y;
    var _S153 : i32 = i32(0);
    var _S154 : DiffPair_float_0 = DiffPair_float_0( _S151, _S152 );
    var _S155 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S156 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S154, &(_S155), &(_S153));
    var _S157 : array<f32, i32(6)> = _S155.primal_0;
    var _S158 : array<f32, i32(6)> = _S155.differential_0;
    var _S159 : i32 = _S153;
    var _S160 : f32 = _S147.primal_0 * _S156.primal_0;
    var _S161 : f32 = 1.0f / _S160;
    var _S162 : f32 = (0.0f - (_S147.differential_0 * _S156.primal_0 + _S156.differential_0 * _S147.primal_0)) / (_S160 * _S160);
    var w_5 : i32 = width_3(itor_6);
    var ix_1 : i32 = _S144 + w_5 - i32(1);
    var iy_1 : i32 = _S153 + w_5 - i32(1);
    var _S163 : i32 = i32(size_1.x);
    var _S164 : i32 = _S163 - i32(1);
    var _S165 : i32 = i32(size_1.y);
    var _S166 : i32 = _S165 - i32(1);
    var _S167 : i32 = i32(2) * w_5;
    var _S168 : bool;
    if((ix_1 < i32(-1)))
    {
        _S168 = true;
    }
    else
    {
        _S168 = (iy_1 < i32(-1));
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
    var _S169 : Pixel4c_0 = Pixel4c_0( _S148, _S157, _S161, _S150, _S159, _S164, _S166, _S167, _S168 );
    var _S170 : Pixel4c_Differential_0 = Pixel4c_Differential_0( _S149, _S158, _S162 );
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
     mode_0 : vec4<f32>,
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
    m_0.mode_0 = vec4<f32>(table_0[u32(40)], table_0[u32(41)], table_0[u32(42)], table_0[u32(43)]);
    return m_0;
}

fn vignetting_1( m_1 : Modifier_0) -> bool
{
    return (m_1.maps_0.w) != 0.0f;
}

fn reverse_0( m_2 : Modifier_0) -> bool
{
    return (m_2.mode_0.x) != 0.0f;
}

fn warps_0( m_3 : Modifier_0) -> bool
{
    return (m_3.mode_0.y) != 0.0f;
}

fn normalized_0( pixel_0 : vec2<f32>,  m_4 : Modifier_0) -> vec2<f32>
{
    var _S204 : f32 = pixel_0.x;
    var _S205 : f32 = m_4.frame_0.x;
    var _S206 : f32 = pixel_0.y;
    var _S207 : f32 = m_4.rounding_0.x;
    return vec2<f32>(fma(_S204, _S205, - m_4.frame_0.y), fma(_S206, _S205, - m_4.frame_0.z)) + vec2<f32>(fma(_S204, _S207, - m_4.rounding_0.y), fma(_S206, _S207, - m_4.rounding_0.z));
}

fn vignetting_factor_0( point_0 : vec2<f32>,  m_5 : Modifier_0) -> f32
{
    var _S208 : f32 = m_5.vignetting_0.w;
    var x_5 : f32 = point_0.x * _S208;
    var y_1 : f32 = point_0.y * _S208;
    var r2_0 : f32 = x_5 * x_5 + y_1 * y_1;
    var r4_0 : f32 = r2_0 * r2_0;
    var c_2 : f32 = 1.0f + (m_5.vignetting_0.x * r2_0 + (m_5.vignetting_0.y * r4_0 + m_5.vignetting_0.z * (r4_0 * r2_0)));
    if((c_2 <= 0.0f))
    {
        return 0.0f;
    }
    var _S209 : f32;
    if(reverse_0(m_5))
    {
        _S209 = c_2;
    }
    else
    {
        _S209 = 1.0f / c_2;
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
    var m_6 : Modifier_0 = modifier_0();
    if(vignetting_1(m_6))
    {
        if(reverse_0(m_6))
        {
            _S211 = warps_0(m_6);
        }
        else
        {
            _S211 = false;
        }
        _S211 = !_S211;
    }
    else
    {
        _S211 = false;
    }
    if(_S211)
    {
        v_7 = vec4<f32>(v_7.xyz * vec3<f32>(vignetting_factor_0(normalized_0(vec2<f32>(_S212), m_6), m_6)), v_7.w);
    }
    output_0[i_5] = v_7;
    return;
}

fn fits_0( a_5 : f32,  b_2 : f32) -> bool
{
    var _S213 : f32 = abs(b_2);
    var _S214 : bool;
    if((_S213 <= 1.0f))
    {
        _S214 = true;
    }
    else
    {
        _S214 = ((abs(a_5)) <= (3.4028234663852886e+38f / _S213));
    }
    return _S214;
}

fn sums_0( a_6 : f32,  b_3 : f32) -> bool
{
    return ((abs(a_6)) <= (3.4028234663852886e+38f - abs(b_3)));
}

fn upper_half_0( a_7 : f32) -> f32
{
    return (bitcast<f32>(((((bitcast<u32>((a_7))) + u32(2048)) & (u32(4294963200))))));
}

fn product_error_0( a_8 : f32,  b_4 : f32,  p_1 : f32) -> f32
{
    var ah_0 : f32 = upper_half_0(a_8);
    var al_0 : f32 = a_8 - ah_0;
    var bh_0 : f32 = upper_half_0(b_4);
    var bl_0 : f32 = b_4 - bh_0;
    return ah_0 * bh_0 - p_1 + ah_0 * bl_0 + al_0 * bh_0 + al_0 * bl_0;
}

fn poly3_c0_0( rd_0 : f32,  k_2 : vec4<f32>) -> f32
{
    var _S215 : f32 = k_2.x;
    var p_2 : f32 = rd_0 * rd_0;
    var q_0 : f32 = p_2 * rd_0;
    return q_0 + (k_2.y - _S215) * rd_0 + (product_error_0(_S215, rd_0, rd_0 * _S215) + (product_error_0(rd_0, rd_0, p_2) * rd_0 + product_error_0(p_2, rd_0, q_0)));
}

struct Inverse_0
{
     rd_1 : f32,
     low_0 : vec4<f32>,
     high_0 : vec2<f32>,
};

fn inverse_of_0( model_0 : i32,  rd_2 : f32,  k_3 : vec4<f32>) -> Inverse_0
{
    var s_5 : Inverse_0;
    s_5.rd_1 = rd_2;
    s_5.high_0 = vec2<f32>(0.0f);
    var r2_1 : f32 = rd_2 * rd_2;
    if(model_0 == i32(1))
    {
        var _S216 : f32 = 3.0f * rd_2;
        s_5.low_0 = vec4<f32>(poly3_c0_0(rd_2, k_3), fma(_S216, rd_2, k_3.y), _S216, 1.0f);
    }
    else
    {
        if(model_0 == i32(2))
        {
            var _S217 : f32 = k_3.y;
            var k2r2_0 : f32 = _S217 * r2_1;
            var _S218 : f32 = k_3.x;
            var _S219 : f32 = 3.0f * _S218;
            var _S220 : f32 = 10.0f * k2r2_0;
            s_5.low_0 = vec4<f32>(r2_1 * rd_2 * (_S218 + k2r2_0), 1.0f + r2_1 * (_S219 + 5.0f * k2r2_0), rd_2 * (_S219 + _S220), _S218 + _S220);
            s_5.high_0 = vec2<f32>(5.0f * _S217 * rd_2, _S217);
        }
        else
        {
            if(model_0 == i32(3))
            {
                var _S221 : f32 = k_3.w;
                var _S222 : f32 = k_3.x;
                var _S223 : f32 = k_3.y;
                var _S224 : f32 = k_3.z;
                var _S225 : f32 = 4.0f * _S222;
                var _S226 : f32 = 3.0f * _S223;
                s_5.low_0 = vec4<f32>(rd_2 * (_S221 - 1.0f) + r2_1 * (_S222 * r2_1 + _S223 * rd_2 + _S224), _S225 * r2_1 * rd_2 + _S226 * r2_1 + 2.0f * _S224 * rd_2 + _S221, 6.0f * _S222 * r2_1 + _S226 * rd_2 + _S224, _S225 * rd_2 + _S223);
                s_5.high_0 = vec2<f32>(_S222, 0.0f);
            }
            else
            {
                var _S227 : f32 = k_3.x;
                var _S228 : f32 = k_3.z;
                var _S229 : f32 = k_3.y;
                var _S230 : f32 = 3.0f * _S228;
                s_5.low_0 = vec4<f32>(rd_2 * (_S227 - 1.0f) + r2_1 * (_S228 * rd_2 + _S229), _S230 * r2_1 + 2.0f * _S229 * rd_2 + _S227, _S230 * rd_2 + _S229, _S228);
            }
        }
    }
    return s_5;
}

fn residual_0( s_6 : Inverse_0,  d_1 : f32) -> vec2<f32>
{
    var _S231 : f32 = s_6.low_0.y;
    var _S232 : f32 = s_6.low_0.z;
    var _S233 : f32 = s_6.low_0.w;
    var _S234 : f32 = s_6.high_0.x;
    var _S235 : f32 = s_6.high_0.y;
    return vec2<f32>(s_6.low_0.x + d_1 * (_S231 + d_1 * (_S232 + d_1 * (_S233 + d_1 * (_S234 + d_1 * _S235)))), _S231 + d_1 * (2.0f * _S232 + d_1 * (3.0f * _S233 + d_1 * (4.0f * _S234 + d_1 * (5.0f * _S235)))));
}

fn newton_0( s_7 : Inverse_0,  d_2 : ptr<function, f32>) -> bool
{
    (*d_2) = 0.0f;
    var step_0 : i32 = i32(0);
    loop
    {
        if((step_0 <= i32(6)))
        {
        }
        else
        {
            break;
        }
        if(((abs(s_7.rd_1 + (*d_2))) > 1.0e+06f))
        {
            return false;
        }
        var r_4 : vec2<f32> = residual_0(s_7, (*d_2));
        var _S236 : f32 = r_4.x;
        var _S237 : f32 = abs(_S236);
        if((_S237 <= 9.9999997473787516e-06f))
        {
            return true;
        }
        var _S238 : bool;
        if(step_0 == i32(6))
        {
            _S238 = true;
        }
        else
        {
            _S238 = (_S237 > (1.0e+06f * abs(r_4.y)));
        }
        if(_S238)
        {
            return false;
        }
        (*d_2) = (*d_2) - _S236 / r_4.y;
        step_0 = step_0 + i32(1);
    }
    return false;
}

fn invert_0( p_3 : vec2<f32>,  model_1 : i32,  k_4 : vec4<f32>,  positive_0 : bool) -> vec2<f32>
{
    var _S239 : f32 = p_3.x;
    var _S240 : bool;
    if(fits_0(_S239, _S239))
    {
        var _S241 : f32 = p_3.y;
        _S240 = fits_0(_S241, _S241);
    }
    else
    {
        _S240 = false;
    }
    if(_S240)
    {
        var _S242 : f32 = p_3.y;
        _S240 = sums_0(_S239 * _S239, _S242 * _S242);
    }
    else
    {
        _S240 = false;
    }
    if(!_S240)
    {
        return p_3;
    }
    var _S243 : f32 = p_3.y;
    var rd_3 : f32 = sqrt(_S239 * _S239 + _S243 * _S243);
    if(rd_3 == 0.0f)
    {
        _S240 = true;
    }
    else
    {
        _S240 = (rd_3 > 1.0e+06f);
    }
    if(_S240)
    {
        return p_3;
    }
    var d_3 : f32;
    var _S244 : bool = newton_0(inverse_of_0(model_1, rd_3, k_4), &(d_3));
    if(!_S244)
    {
        return p_3;
    }
    if(positive_0)
    {
        _S240 = (d_3 <= (- rd_3));
    }
    else
    {
        _S240 = (d_3 < (- rd_3));
    }
    if(_S240)
    {
        return p_3;
    }
    var t_1 : f32 = d_3 / rd_3;
    return vec2<f32>(fma(_S239, t_1, _S239), fma(_S243, t_1, _S243));
}

fn undistort_0( p_4 : vec2<f32>,  m_7 : Modifier_0) -> vec2<f32>
{
    var model_2 : f32 = m_7.maps_0.y;
    if(model_2 == 1.0f)
    {
        return invert_0(p_4, i32(1), m_7.distortion_0, false);
    }
    if(model_2 == 2.0f)
    {
        return invert_0(p_4, i32(2), m_7.distortion_0, false);
    }
    if(model_2 == 3.0f)
    {
        return invert_0(p_4, i32(3), m_7.distortion_0, false);
    }
    return p_4;
}

struct Point_0
{
     p_5 : vec2<f32>,
     finite_0 : bool,
     far_0 : bool,
};

fn point_of_0( p_6 : vec2<f32>) -> Point_0
{
    var q_1 : Point_0;
    q_1.p_5 = p_6;
    q_1.finite_0 = true;
    q_1.far_0 = false;
    return q_1;
}

struct Reduced_0
{
     r_5 : f32,
     quadrant_0 : f32,
};

fn reduce_0( x_6 : f32) -> Reduced_0
{
    var k_5 : f32 = round(x_6 * 0.63661974668502808f);
    var _S245 : f32 = - k_5;
    var r_6 : f32 = fma(_S245, -4.37113882867379289e-08f, fma(_S245, 1.5707963705062866f, x_6));
    var r_7 : f32;
    if(r_6 == 0.0f)
    {
        r_7 = _S245 * -4.37113882867379289e-08f;
    }
    else
    {
        r_7 = r_6;
    }
    var o_0 : Reduced_0;
    o_0.r_5 = clamp(r_7, -1.0f, 1.0f);
    o_0.quadrant_0 = k_5 - 4.0f * floor(k_5 * 0.25f);
    return o_0;
}

fn sin_kernel_0( r_8 : f32) -> f32
{
    var z_0 : f32 = r_8 * r_8;
    return r_8 + r_8 * z_0 * (-0.1666666716337204f + z_0 * (0.0083333291113376617f + z_0 * (-0.00019839187734760344f + z_0 * 2.71691669695428573e-06f)));
}

fn cos_kernel_0( r_9 : f32) -> f32
{
    var z_1 : f32 = r_9 * r_9;
    var h_1 : f32 = 0.5f * z_1;
    var w_6 : f32 = 1.0f - h_1;
    return w_6 + (1.0f - w_6 - h_1 + z_1 * z_1 * (0.041666667908430099f + z_1 * (-0.0013888883404433727f + z_1 * (2.4799363018246368e-05f + z_1 * -2.71972936616293737e-07f))));
}

fn trig_tan_0( x_7 : f32) -> f32
{
    var o_1 : Reduced_0 = reduce_0(x_7);
    var s_8 : f32 = sin_kernel_0(o_1.r_5);
    var c_3 : f32 = cos_kernel_0(o_1.r_5);
    var odd_0 : bool;
    if((o_1.quadrant_0) == 1.0f)
    {
        odd_0 = true;
    }
    else
    {
        odd_0 = (o_1.quadrant_0) == 3.0f;
    }
    var _S246 : f32;
    if(odd_0)
    {
        _S246 = - c_3 / s_8;
    }
    else
    {
        _S246 = s_8 / c_3;
    }
    return _S246;
}

struct Unit_0
{
     v_8 : f32,
     quarter_0 : bool,
};

fn atan_unit_0( t_2 : f32) -> Unit_0
{
    var o_2 : Unit_0;
    var _S247 : bool = (t_2 > 0.41421356797218323f);
    o_2.quarter_0 = _S247;
    var u_0 : f32;
    if(_S247)
    {
        u_0 = (t_2 - 1.0f) / (t_2 + 1.0f);
    }
    else
    {
        u_0 = t_2;
    }
    var z_2 : f32 = u_0 * u_0;
    o_2.v_8 = u_0 + u_0 * z_2 * (-0.33333316445350647f + z_2 * (0.19998478889465332f + z_2 * (-0.14243628084659576f + z_2 * (0.10594276338815689f + z_2 * -0.060788571834564209f))));
    return o_2;
}

fn eighths_0( n_3 : i32,  sign_2 : f32,  v_9 : f32) -> f32
{
    var _S248 : bool = n_3 == i32(0);
    var hi_0 : f32;
    if(_S248)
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
    if(_S248)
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

fn with_sign_of_0( v_10 : f32,  s_9 : f32) -> f32
{
    return (bitcast<f32>((((((bitcast<u32>((v_10))) & (u32(2147483647)))) | ((((bitcast<u32>((s_9))) & (u32(2147483648)))))))));
}

fn trig_atan_0( x_8 : f32) -> f32
{
    var a_9 : f32 = abs(x_8);
    var high_1 : bool = (a_9 > 1.0f);
    var _S249 : f32;
    if(high_1)
    {
        _S249 = 1.0f / a_9;
    }
    else
    {
        _S249 = a_9;
    }
    var o_3 : Unit_0 = atan_unit_0(_S249);
    var q_2 : i32;
    if(o_3.quarter_0)
    {
        q_2 = i32(1);
    }
    else
    {
        q_2 = i32(0);
    }
    if(high_1)
    {
        q_2 = i32(2) - q_2;
    }
    if(high_1)
    {
        _S249 = -1.0f;
    }
    else
    {
        _S249 = 1.0f;
    }
    return with_sign_of_0(eighths_0(q_2, _S249, o_3.v_8), x_8);
}

fn trig_sincos_0( x_9 : f32) -> vec2<f32>
{
    var o_4 : Reduced_0 = reduce_0(x_9);
    var s_10 : f32 = sin_kernel_0(o_4.r_5);
    var c_4 : f32 = cos_kernel_0(o_4.r_5);
    var _S250 : bool = (o_4.quadrant_0) == 0.0f;
    var sine_0 : f32;
    if(_S250)
    {
        sine_0 = s_10;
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
                sine_0 = - s_10;
            }
            else
            {
                sine_0 = - c_4;
            }
        }
    }
    var cosine_0 : f32;
    if(_S250)
    {
        cosine_0 = c_4;
    }
    else
    {
        if((o_4.quadrant_0) == 1.0f)
        {
            cosine_0 = - s_10;
        }
        else
        {
            if((o_4.quadrant_0) == 2.0f)
            {
                cosine_0 = - c_4;
            }
            else
            {
                cosine_0 = s_10;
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
    var _S251 : f32 = max(ax_1, ay_1);
    var t_3 : f32;
    if((_S251 > 0.0f))
    {
        t_3 = min(ax_1, ay_1) / _S251;
    }
    else
    {
        t_3 = 0.0f;
    }
    var o_5 : Unit_0 = atan_unit_0(t_3);
    var swap_0 : bool = (ay_1 > ax_1);
    var left_0 : bool = (x_12 < 0.0f);
    var q_3 : i32;
    if(o_5.quarter_0)
    {
        q_3 = i32(1);
    }
    else
    {
        q_3 = i32(0);
    }
    var n_4 : i32;
    if(swap_0)
    {
        if(left_0)
        {
            q_3 = i32(2) + q_3;
        }
        else
        {
            q_3 = i32(2) - q_3;
        }
        n_4 = q_3;
    }
    else
    {
        if(left_0)
        {
            q_3 = i32(4) - q_3;
        }
        n_4 = q_3;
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

fn erect_direction_0( p_7 : vec2<f32>,  id_3 : f32) -> vec3<f32>
{
    var a_10 : vec2<f32> = trig_sincos_0(p_7.y * id_3);
    var phi_0 : vec2<f32> = trig_sincos_0(p_7.x * id_3);
    var _S252 : f32 = a_10.y;
    return vec3<f32>(_S252 * phi_0.x, a_10.x, _S252 * phi_0.y);
}

fn exact_above_0( a_11 : f32,  b_5 : f32,  limit_0 : f32) -> bool
{
    var q_4 : f32 = a_11 * b_5;
    var e_0 : f32 = fma(a_11, b_5, - q_4);
    var _S253 : bool;
    if((q_4 > limit_0))
    {
        _S253 = true;
    }
    else
    {
        if(q_4 == limit_0)
        {
            _S253 = (e_0 > 0.0f);
        }
        else
        {
            _S253 = false;
        }
    }
    return _S253;
}

fn to_erect_0( sin_theta_0 : f32,  cos_theta_0 : f32,  p_8 : vec2<f32>,  r_10 : f32,  d_4 : f32) -> vec2<f32>
{
    if(r_10 == 0.0f)
    {
        return vec2<f32>(0.0f);
    }
    var vy_0 : f32 = sin_theta_0 * p_8.x / r_10;
    return vec2<f32>(d_4 * angle_0(vy_0, cos_theta_0), d_4 * trig_atan_0(sin_theta_0 * p_8.y / r_10 / sqrt(cos_theta_0 * cos_theta_0 + vy_0 * vy_0)));
}

fn trig_asin_0( x_14 : f32) -> f32
{
    var _S254 : f32 = min(abs(x_14), 1.0f);
    var high_2 : bool = (_S254 > 0.5f);
    var z_3 : f32;
    if(high_2)
    {
        z_3 = 0.5f * (1.0f - _S254);
    }
    else
    {
        z_3 = _S254 * _S254;
    }
    var s_11 : f32;
    if(high_2)
    {
        s_11 = sqrt(z_3);
    }
    else
    {
        s_11 = _S254;
    }
    var p_9 : f32 = s_11 + s_11 * z_3 * (0.16666659712791443f + z_3 * (0.075005106627941132f + z_3 * (0.044515721499919891f + z_3 * (0.031817615032196045f + z_3 * (0.014402598142623901f + z_3 * 0.037565212696790695f)))));
    var r_11 : f32;
    if(high_2)
    {
        r_11 = 1.5707963705062866f - 2.0f * p_9 + -4.37113882867379289e-08f;
    }
    else
    {
        r_11 = p_9;
    }
    return with_sign_of_0(r_11, x_14);
}

fn project_0( kind_0 : i32,  q_5 : Point_0,  d_5 : f32,  id_4 : f32) -> Point_0
{
    var _S255 : Point_0 = q_5;
    var x_15 : f32 = _S255.p_5.x;
    var y_4 : f32 = _S255.p_5.y;
    var _S256 : vec2<f32> = _S255.p_5;
    var o_6 : vec2<f32>;
    var _S257 : bool;
    var s_12 : f32;
    switch(kind_0)
    {
    case i32(1):
        {
            var theta_0 : f32 = sqrt(x_15 * x_15 + y_4 * y_4) * id_4;
            if((theta_0 >= 1.5707963705062866f))
            {
                var _S258 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f) * _S255.p_5;
                _S255.far_0 = true;
                o_6 = _S258;
            }
            else
            {
                if(theta_0 != 0.0f)
                {
                    o_6 = vec2<f32>((trig_tan_0(theta_0) / theta_0)) * _S255.p_5;
                }
                else
                {
                    o_6 = _S256;
                }
            }
        }
    case i32(4):
        {
            var r_12 : f32 = sqrt(x_15 * x_15 + y_4 * y_4) * id_4;
            if(r_12 == 0.0f)
            {
                s_12 = 1.0f;
            }
            else
            {
                s_12 = trig_atan_0(r_12) / r_12;
            }
            o_6 = vec2<f32>(s_12) * _S255.p_5;
        }
    case i32(2):
        {
            var xs_3 : f32 = x_15 * id_4;
            o_6 = vec2<f32>(d_5 * trig_tan_0(xs_3), y_4 / trig_cos_0(xs_3));
        }
    case i32(7):
        {
            var xs_4 : f32 = d_5 * trig_atan_0(x_15 * id_4);
            o_6 = vec2<f32>(xs_4, y_4 * trig_cos_0(xs_4 * id_4));
        }
    case i32(8), i32(11):
        {
            var r_13 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var theta_1 : f32 = r_13 * id_4;
            if(theta_1 == 0.0f)
            {
                s_12 = id_4;
            }
            else
            {
                s_12 = trig_sin_0(theta_1) / r_13;
            }
            var vx_0 : f32 = trig_cos_0(theta_1);
            var vy_1 : f32 = s_12 * x_15;
            var n_5 : f32 = sqrt(vx_0 * vx_0 + vy_1 * vy_1);
            var along_0 : f32 = d_5 * angle_0(vy_1, vx_0);
            if(kind_0 == i32(8))
            {
                o_6 = vec2<f32>(along_0, d_5 * s_12 * y_4 / n_5);
            }
            else
            {
                o_6 = vec2<f32>(along_0, d_5 * trig_atan_0(s_12 * y_4 / n_5));
            }
        }
    case i32(5):
        {
            var phi_1 : f32 = x_15 * id_4;
            var s_13 : f32 = d_5 * trig_sin_0(phi_1);
            var r_14 : f32 = sqrt(s_13 * s_13 + y_4 * y_4);
            if(r_14 == 0.0f)
            {
                s_12 = 0.0f;
            }
            else
            {
                s_12 = d_5 * angle_0(r_14, d_5 * trig_cos_0(phi_1)) / r_14;
            }
            o_6 = vec2<f32>(s_12 * s_13, s_12 * y_4);
        }
    case i32(3):
        {
            var phi_2 : f32 = x_15 * id_4;
            o_6 = vec2<f32>(d_5 * trig_tan_0(phi_2), d_5 * trig_tan_0(y_4 * id_4) / trig_cos_0(phi_2));
        }
    case i32(10):
        {
            o_6 = vec2<f32>(d_5 * angle_0(x_15, d_5), d_5 * angle_0(y_4, sqrt(d_5 * d_5 + x_15 * x_15)));
        }
    case i32(6):
        {
            var v_11 : vec3<f32> = erect_direction_0(_S255.p_5, id_4);
            var _S259 : f32 = v_11.x;
            var _S260 : f32 = v_11.y;
            var r_15 : f32 = sqrt(_S259 * _S259 + _S260 * _S260);
            if(r_15 == 0.0f)
            {
                o_6 = vec2<f32>(0.0f);
            }
            else
            {
                o_6 = vec2<f32>((d_5 * angle_0(r_15, v_11.z) / r_15)) * v_11.xy;
            }
        }
    case i32(9):
        {
            o_6 = vec2<f32>(x_15, d_5 * trig_tan_0(y_4 * id_4));
        }
    case i32(12):
        {
            o_6 = vec2<f32>(x_15, d_5 * trig_atan_0(y_4 * id_4));
        }
    case i32(13):
        {
            var r_16 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var _S261 : bool = (r_16 < d_5);
            if(_S261)
            {
                _S257 = exact_above_0(r_16, id_4, 1.0f);
            }
            else
            {
                _S257 = false;
            }
            _S255.finite_0 = !_S257;
            var c_5 : f32;
            if(_S261)
            {
                var _S262 : f32 = min(r_16 * id_4, 1.0f);
                var _S263 : f32 = sqrt((1.0f - _S262) * (1.0f + _S262));
                s_12 = _S262;
                c_5 = _S263;
            }
            else
            {
                s_12 = 1.0f;
                c_5 = 6.12323426292583927e-17f;
            }
            o_6 = to_erect_0(s_12, c_5, _S255.p_5, r_16, d_5);
        }
    case i32(14):
        {
            o_6 = vec2<f32>(d_5) * erect_direction_0(_S255.p_5, id_4).xy;
        }
    case i32(15):
        {
            var xs_5 : f32 = x_15 * id_4;
            var ys_2 : f32 = y_4 * id_4;
            var rh_0 : f32 = sqrt(xs_5 * xs_5 + ys_2 * ys_2);
            if((rh_0 < 1.00000001335143196e-10f))
            {
                const _S264 : vec2<f32> = vec2<f32>(0.0f, 1.5999999791857664e+16f);
                _S255.far_0 = true;
                o_6 = _S264;
                break;
            }
            var latitude_0 : f32 = trig_asin_0(clamp(4.0f * ys_2 / (4.0f + rh_0 * rh_0), -1.0f, 1.0f)) * d_5;
            var cosc_0 : f32 = fma(- rh_0, rh_0, 4.0f);
            if(cosc_0 != 0.0f)
            {
                _S257 = true;
            }
            else
            {
                _S257 = ((abs(xs_5)) >= 1.00000001335143196e-10f);
            }
            if(_S257)
            {
                o_6 = vec2<f32>(angle_0(4.0f * xs_5, cosc_0) * d_5, latitude_0);
            }
            else
            {
                var _S265 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f, latitude_0);
                _S255.far_0 = true;
                o_6 = _S265;
            }
        }
    case i32(16):
        {
            var lon_0 : f32 = x_15 * id_4;
            var lat_0 : f32 = y_4 * id_4;
            var cosphi_0 : f32 = trig_cos_0(lat_0);
            var below_0 : f32 = fma(cosphi_0, trig_cos_0(lon_0), 1.0f);
            var _S266 : bool = below_0 != 0.0f;
            _S255.finite_0 = _S266;
            if(_S266)
            {
                s_12 = d_5 * 2.0f / below_0;
            }
            else
            {
                s_12 = 0.0f;
            }
            o_6 = vec2<f32>(s_12 * cosphi_0 * trig_sin_0(lon_0), s_12 * trig_sin_0(lat_0));
        }
    case i32(17):
        {
            var r_17 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var _S267 : bool = (r_17 < (d_5 * 2.0f));
            if(_S267)
            {
                _S257 = exact_above_0(r_17, id_4, 2.0f);
            }
            else
            {
                _S257 = false;
            }
            _S255.finite_0 = !_S257;
            if(_S267)
            {
                var _S268 : f32 = min(r_17 * id_4 * 0.5f, 1.0f);
                var c2_0 : f32 = sqrt((1.0f - _S268) * (1.0f + _S268));
                var c_6 : f32 = 1.0f - 2.0f * _S268 * _S268;
                var vy_2 : f32 = x_15 * id_4 * c2_0;
                o_6 = vec2<f32>(d_5 * angle_0(vy_2, c_6), d_5 * trig_atan_0(y_4 * id_4 * c2_0 / sqrt(c_6 * c_6 + vy_2 * vy_2)));
            }
            else
            {
                o_6 = to_erect_0(1.0f, 6.12323426292583927e-17f, _S255.p_5, r_17, d_5);
            }
        }
    case i32(18):
        {
            var lambda_0 : f32 = x_15 / d_5;
            var phi_3 : f32 = y_4 / d_5;
            var _S269 : f32 = 0.5f * phi_3;
            var _S270 : f32 = 0.5f * lambda_0;
            var cc_0 : f32 = trig_cos_0(_S269) * trig_cos_0(_S270);
            var ss_0 : f32 = trig_sin_0(_S269) * trig_sin_0(_S270);
            var sum_0 : f32 = 2.0f * (cc_0 * cc_0 + ss_0 * ss_0);
            if((sum_0 < 1.00000001335143196e-10f))
            {
                var _S271 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f);
                _S255.far_0 = true;
                o_6 = _S271;
            }
            else
            {
                var _S272 : f32 = d_5 * sqrt(2.0f / sum_0);
                o_6 = vec2<f32>(_S272 * trig_cos_0(phi_3) * trig_sin_0(lambda_0), _S272 * trig_sin_0(phi_3));
            }
        }
    case i32(19):
        {
            var r_18 : f32 = sqrt(x_15 * x_15 + y_4 * y_4);
            var rho_0 : f32 = r_18 * id_4;
            if((rho_0 < -1.4700000286102295f))
            {
                _S257 = true;
            }
            else
            {
                _S257 = (rho_0 > 1.4700000286102295f);
            }
            if(_S257)
            {
                var _S273 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f);
                _S255.far_0 = true;
                o_6 = _S273;
                break;
            }
            var theta_2 : f32 = angle_0(rho_0, sqrt((1.4700000286102295f - rho_0) * (1.4700000286102295f + rho_0))) / 0.71299999952316284f;
            o_6 = to_erect_0(trig_sin_0(theta_2), trig_cos_0(theta_2), _S255.p_5, r_18, d_5);
        }
    case i32(20):
        {
            var v_12 : vec3<f32> = erect_direction_0(_S255.p_5, id_4);
            var _S274 : f32 = v_12.x;
            var _S275 : f32 = v_12.y;
            var h_2 : f32 = sqrt(_S274 * _S274 + _S275 * _S275);
            var rho_1 : f32 = 1.4700000286102295f * d_5 * trig_sin_0(angle_0(h_2, v_12.z) * 0.71299999952316284f);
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
            o_6 = _S256;
        }
    }
    if(_S255.finite_0)
    {
    }
    else
    {
        o_6 = vec2<f32>(0.0f);
    }
    _S255.p_5 = o_6;
    return _S255;
}

fn projections_0( q_6 : Point_0,  m_8 : Modifier_0) -> Point_0
{
    var _S276 : Point_0 = q_6;
    var first_2 : i32 = i32(m_8.projection_0.x);
    var second_0 : i32 = i32(m_8.projection_0.y);
    if(first_2 != i32(0))
    {
        _S276 = project_0(first_2, _S276, m_8.projection_0.z, m_8.projection_0.w);
    }
    var constant_0 : bool;
    if(_S276.far_0)
    {
        if(first_2 == i32(19))
        {
            constant_0 = true;
        }
        else
        {
            if(first_2 == i32(15))
            {
                constant_0 = (_S276.p_5.x) == 0.0f;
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
    var _S277 : bool = second_0 != i32(0);
    if(_S277)
    {
    }
    else
    {
        constant_0 = false;
    }
    if(constant_0)
    {
        _S276.finite_0 = (m_8.stand_in_0.z) != 0.0f;
        _S276.far_0 = false;
        _S276.p_5 = m_8.stand_in_0.xy;
    }
    else
    {
        if(_S277)
        {
            constant_0 = _S276.finite_0;
        }
        else
        {
            constant_0 = false;
        }
        if(constant_0)
        {
            constant_0 = !_S276.far_0;
        }
        else
        {
            constant_0 = false;
        }
        if(constant_0)
        {
            _S276 = project_0(second_0, _S276, m_8.projection_0.z, m_8.projection_0.w);
        }
    }
    return _S276;
}

fn coordinates_0( point_1 : vec2<f32>,  m_9 : Modifier_0) -> Point_0
{
    var ok_0 : bool;
    var p_10 : vec2<f32>;
    if(reverse_0(m_9))
    {
        var q_7 : Point_0 = projections_0(point_of_0(undistort_0(point_1, m_9)), m_9);
        var s_14 : f32 = m_9.maps_0.x;
        if(q_7.finite_0)
        {
            ok_0 = fits_0(q_7.p_5.x, s_14);
        }
        else
        {
            ok_0 = false;
        }
        if(ok_0)
        {
            ok_0 = fits_0(q_7.p_5.y, s_14);
        }
        else
        {
            ok_0 = false;
        }
        q_7.finite_0 = ok_0;
        if(ok_0)
        {
            p_10 = q_7.p_5 * vec2<f32>(s_14);
        }
        else
        {
            p_10 = vec2<f32>(0.0f);
        }
        q_7.p_5 = p_10;
        return q_7;
    }
    var q_8 : Point_0 = projections_0(point_of_0(point_1 * vec2<f32>(m_9.maps_0.x)), m_9);
    var p_11 : vec2<f32> = q_8.p_5;
    var model_3 : f32 = m_9.maps_0.y;
    if(q_8.finite_0)
    {
        var _S278 : f32 = p_11.x;
        ok_0 = fits_0(_S278, _S278);
    }
    else
    {
        ok_0 = false;
    }
    if(ok_0)
    {
        var _S279 : f32 = p_11.y;
        ok_0 = fits_0(_S279, _S279);
    }
    else
    {
        ok_0 = false;
    }
    if(ok_0)
    {
        var _S280 : f32 = p_11.x;
        var _S281 : f32 = p_11.y;
        ok_0 = sums_0(_S280 * _S280, _S281 * _S281);
    }
    else
    {
        ok_0 = false;
    }
    var ru2_0 : f32;
    if(ok_0)
    {
        var _S282 : f32 = p_11.x;
        var _S283 : f32 = p_11.y;
        ru2_0 = _S282 * _S282 + _S283 * _S283;
    }
    else
    {
        ru2_0 = 0.0f;
    }
    if(model_3 == 1.0f)
    {
        if(ok_0)
        {
            ok_0 = fits_0(m_9.distortion_0.x, ru2_0);
        }
        else
        {
            ok_0 = false;
        }
        var poly2_0 : f32 = m_9.distortion_0.y + m_9.distortion_0.x * ru2_0;
        if(ok_0)
        {
            ok_0 = fits_0(p_11.x, poly2_0);
        }
        else
        {
            ok_0 = false;
        }
        if(ok_0)
        {
            ok_0 = fits_0(p_11.y, poly2_0);
        }
        else
        {
            ok_0 = false;
        }
        p_10 = p_11 * vec2<f32>(poly2_0);
    }
    else
    {
        if(model_3 == 2.0f)
        {
            if(ok_0)
            {
                ok_0 = fits_0(m_9.distortion_0.x, ru2_0);
            }
            else
            {
                ok_0 = false;
            }
            if(ok_0)
            {
                ok_0 = fits_0(m_9.distortion_0.y * ru2_0, ru2_0);
            }
            else
            {
                ok_0 = false;
            }
            if(ok_0)
            {
                ok_0 = fits_0(m_9.distortion_0.y, ru2_0);
            }
            else
            {
                ok_0 = false;
            }
            var poly4_0 : f32 = 1.0f + (m_9.distortion_0.x * ru2_0 + m_9.distortion_0.y * ru2_0 * ru2_0);
            if(ok_0)
            {
                ok_0 = fits_0(p_11.x, poly4_0);
            }
            else
            {
                ok_0 = false;
            }
            if(ok_0)
            {
                ok_0 = fits_0(p_11.y, poly4_0);
            }
            else
            {
                ok_0 = false;
            }
            p_10 = p_11 * vec2<f32>(poly4_0);
        }
        else
        {
            if(model_3 == 3.0f)
            {
                var r_19 : f32 = sqrt(ru2_0);
                if(ok_0)
                {
                    ok_0 = fits_0(m_9.distortion_0.x, ru2_0);
                }
                else
                {
                    ok_0 = false;
                }
                if(ok_0)
                {
                    ok_0 = fits_0(m_9.distortion_0.x * ru2_0, r_19);
                }
                else
                {
                    ok_0 = false;
                }
                if(ok_0)
                {
                    ok_0 = fits_0(m_9.distortion_0.y, ru2_0);
                }
                else
                {
                    ok_0 = false;
                }
                var poly3_0 : f32 = m_9.distortion_0.x * ru2_0 * r_19 + m_9.distortion_0.y * ru2_0 + m_9.distortion_0.z * r_19 + m_9.distortion_0.w;
                if(ok_0)
                {
                    ok_0 = fits_0(p_11.x, poly3_0);
                }
                else
                {
                    ok_0 = false;
                }
                if(ok_0)
                {
                    ok_0 = fits_0(p_11.y, poly3_0);
                }
                else
                {
                    ok_0 = false;
                }
                p_10 = p_11 * vec2<f32>(poly3_0);
            }
            else
            {
                p_10 = p_11;
            }
        }
    }
    q_8.finite_0 = ok_0;
    if(ok_0)
    {
    }
    else
    {
        p_10 = vec2<f32>(0.0f);
    }
    q_8.p_5 = p_10;
    return q_8;
}

fn untca_poly3_0( q_9 : Point_0,  v_13 : f32,  c_7 : f32,  b_6 : f32) -> Point_0
{
    var _S284 : Point_0 = q_9;
    if(_S284.finite_0)
    {
        _S284.p_5 = invert_0(_S284.p_5, i32(4), vec4<f32>(v_13, c_7, b_6, 0.0f), true);
    }
    return _S284;
}

fn tca_poly3_0( q_10 : Point_0,  v_14 : f32,  c_8 : f32,  b_7 : f32,  roots_0 : bool) -> Point_0
{
    var _S285 : Point_0 = q_10;
    var p_12 : vec2<f32> = _S285.p_5;
    var ok_1 : bool;
    if(_S285.finite_0)
    {
        var _S286 : f32 = p_12.x;
        ok_1 = fits_0(_S286, _S286);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        var _S287 : f32 = p_12.y;
        ok_1 = fits_0(_S287, _S287);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        var _S288 : f32 = p_12.x;
        var _S289 : f32 = p_12.y;
        ok_1 = sums_0(_S288 * _S288, _S289 * _S289);
    }
    else
    {
        ok_1 = false;
    }
    var ru2_1 : f32;
    if(ok_1)
    {
        var _S290 : f32 = p_12.x;
        var _S291 : f32 = p_12.y;
        ru2_1 = _S290 * _S290 + _S291 * _S291;
    }
    else
    {
        ru2_1 = 0.0f;
    }
    if(ok_1)
    {
        ok_1 = fits_0(b_7, ru2_1);
    }
    else
    {
        ok_1 = false;
    }
    var poly2_1 : f32;
    if(roots_0)
    {
        poly2_1 = b_7 * ru2_1 + c_8 * sqrt(ru2_1) + v_14;
    }
    else
    {
        poly2_1 = b_7 * ru2_1 + v_14;
    }
    if(ok_1)
    {
        ok_1 = fits_0(p_12.x, poly2_1);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        ok_1 = fits_0(p_12.y, poly2_1);
    }
    else
    {
        ok_1 = false;
    }
    _S285.finite_0 = ok_1;
    var _S292 : vec2<f32>;
    if(ok_1)
    {
        _S292 = p_12 * vec2<f32>(poly2_1);
    }
    else
    {
        _S292 = vec2<f32>(0.0f);
    }
    _S285.p_5 = _S292;
    return _S285;
}

fn tca_1( q_11 : Point_0,  blue_0 : bool,  m_10 : Modifier_0) -> Point_0
{
    var _S293 : Point_0 = q_11;
    var model_4 : f32 = m_10.maps_0.z;
    var _S294 : bool;
    if(model_4 == 1.0f)
    {
        var k_6 : f32;
        if(blue_0)
        {
            k_6 = m_10.tca_0.y;
        }
        else
        {
            k_6 = m_10.tca_0.x;
        }
        if(_S293.finite_0)
        {
            _S294 = fits_0(_S293.p_5.x, k_6);
        }
        else
        {
            _S294 = false;
        }
        if(_S294)
        {
            _S294 = fits_0(_S293.p_5.y, k_6);
        }
        else
        {
            _S294 = false;
        }
        _S293.finite_0 = _S294;
        var _S295 : vec2<f32>;
        if(_S294)
        {
            _S295 = _S293.p_5 * vec2<f32>(k_6);
        }
        else
        {
            _S295 = vec2<f32>(0.0f);
        }
        _S293.p_5 = _S295;
        return _S293;
    }
    var _S296 : bool = model_4 == 2.0f;
    if(_S296)
    {
        _S294 = reverse_0(m_10);
    }
    else
    {
        _S294 = false;
    }
    var _S297 : Point_0;
    if(_S294)
    {
        if(blue_0)
        {
            _S297 = untca_poly3_0(_S293, m_10.tca_0.y, m_10.tca_0.w, m_10.tca_b_0.y);
        }
        else
        {
            _S297 = untca_poly3_0(_S293, m_10.tca_0.x, m_10.tca_0.z, m_10.tca_b_0.x);
        }
        return _S297;
    }
    if(_S296)
    {
        var _S298 : f32 = m_10.tca_0.z;
        if(_S298 == 0.0f)
        {
            _S294 = (m_10.tca_0.w) == 0.0f;
        }
        else
        {
            _S294 = false;
        }
        var roots_1 : bool = !_S294;
        if(blue_0)
        {
            _S297 = tca_poly3_0(_S293, m_10.tca_0.y, m_10.tca_0.w, m_10.tca_b_0.y, roots_1);
        }
        else
        {
            _S297 = tca_poly3_0(_S293, m_10.tca_0.x, _S298, m_10.tca_b_0.x, roots_1);
        }
        return _S297;
    }
    return _S293;
}

fn nan_checks_0( m_11 : Modifier_0) -> bool
{
    return (m_11.checks_0.x) != 0.0f;
}

fn pixel_1( point_2 : Point_0,  m_12 : Modifier_0) -> Point_0
{
    var _S299 : Point_0 = point_2;
    var u_1 : vec2<f32> = _S299.p_5 + m_12.frame_0.yz;
    var _S300 : bool;
    if(_S299.finite_0)
    {
        _S300 = fits_0(u_1.x, m_12.frame_0.w);
    }
    else
    {
        _S300 = false;
    }
    if(_S300)
    {
        _S300 = fits_0(u_1.y, m_12.frame_0.w);
    }
    else
    {
        _S300 = false;
    }
    _S299.finite_0 = _S300;
    var _S301 : vec2<f32>;
    if(_S300)
    {
        _S301 = u_1 * vec2<f32>(m_12.frame_0.w);
    }
    else
    {
        _S301 = vec2<f32>(0.0f);
    }
    _S299.p_5 = _S301;
    return _S299;
}

fn blacked_0( point_3 : Point_0,  m_13 : Modifier_0) -> bool
{
    var _S302 : bool;
    if(nan_checks_0(m_13))
    {
        _S302 = !pixel_1(point_3, m_13).finite_0;
    }
    else
    {
        _S302 = false;
    }
    return _S302;
}

fn lensfun_position_0( _S303 : Point_0,  _S304 : Modifier_0) -> vec2<f32>
{
    var at_5 : Point_0 = pixel_1(_S303, _S304);
    var _S305 : vec4<u32> = params_0.lens_0.bounds_0;
    var last_1 : vec2<f32> = vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f);
    if(!at_5.finite_0)
    {
        return last_1;
    }
    return clamp(at_5.p_5 - vec2<f32>(_S305.xy), vec2<f32>(0.0f), last_1);
}

@compute
@workgroup_size(16, 16, 1)
fn lensfun_main(@builtin(global_invocation_id) id_5 : vec3<u32>)
{
    var _S306 : u32 = id_5.x;
    var _S307 : bool;
    if((_S306 >= (params_0.pass_0.width_0)))
    {
        _S307 = true;
    }
    else
    {
        _S307 = ((id_5.y) >= (params_0.pass_0.height_0));
    }
    if(_S307)
    {
        return;
    }
    var m_14 : Modifier_0 = modifier_0();
    var at_6 : vec2<f32> = normalized_0(vec2<f32>(params_0.lens_0.output_origin_0 + id_5.xy), m_14);
    var point_4 : Point_0 = coordinates_0(at_6, m_14);
    var at_red_0 : Point_0 = tca_1(point_4, false, m_14);
    var at_blue_0 : Point_0 = tca_1(point_4, true, m_14);
    var slots_3 : vec4<f32> = vec4<f32>(0.0f);
    var red_0 : f32;
    if(blacked_0(at_red_0, m_14))
    {
        red_0 = 0.0f;
    }
    else
    {
        red_0 = sample_0(lensfun_position_0(at_red_0, m_14), slots_3, false).x;
    }
    var green_0 : vec4<f32>;
    if(blacked_0(point_4, m_14))
    {
        green_0 = slots_3;
    }
    else
    {
        green_0 = sample_0(lensfun_position_0(point_4, m_14), slots_3, false);
    }
    var blue_1 : f32;
    if(blacked_0(at_blue_0, m_14))
    {
        blue_1 = 0.0f;
    }
    else
    {
        blue_1 = sample_0(lensfun_position_0(at_blue_0, m_14), slots_3, false).z;
    }
    var rgb_0 : vec3<f32> = vec3<f32>(red_0, green_0.y, blue_1);
    if(reverse_0(m_14))
    {
        _S307 = vignetting_1(m_14);
    }
    else
    {
        _S307 = false;
    }
    var rgb_1 : vec3<f32>;
    if(_S307)
    {
        rgb_1 = rgb_0 * vec3<f32>(vignetting_factor_0(at_6, m_14));
    }
    else
    {
        rgb_1 = rgb_0;
    }
    output_0[id_5.y * params_0.pass_0.width_0 + _S306] = vec4<f32>(rgb_1, green_0.w);
    return;
}

fn s_fwd_position_0( _S308 : vec2<f32>,  _S309 : f32,  _S310 : u32,  _S311 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S312 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S311.primal_0, _S311.differential_0 );
    var _S313 : DiffPair_float_0 = s_fwd_spline_0(u32(0), u32(1) + _S310, params_0.lens_0.nc_0, _S309, _S312);
    var _S314 : DiffPair_float_0 = DiffPair_float_0( _S313.primal_0, _S313.differential_0 );
    var _S315 : DiffPair_float_0 = DiffPair_float_0( _S308.x, 0.0f );
    var _S316 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.w2_0, 0.0f );
    var _S317 : DiffPair_float_0 = fused_forward_0(_S314, _S315, _S316);
    var _S318 : DiffPair_float_0 = DiffPair_float_0( _S308.y, 0.0f );
    var _S319 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.h2_0, 0.0f );
    var _S320 : DiffPair_float_0 = fused_forward_0(_S314, _S318, _S319);
    var _S321 : vec2<f32> = vec2<f32>(0.0f);
    var _S322 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S317.primal_0 - f32(params_0.lens_0.bounds_0.x), _S320.primal_0 - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(_S317.differential_0, _S320.differential_0) );
    var _S323 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(0.0f), _S321 );
    var _S324 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f), _S321 );
    var _S325 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_clamp_vector_0(_S322, _S323, _S324);
    var _S326 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S325.primal_0, _S325.differential_0 );
    return _S326;
}

fn s_fwd_brightness_0( _S327 : i32,  _S328 : i32,  _S329 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S330 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S329.primal_0, _S329.differential_0 );
    var _S331 : DiffPair_float_0 = s_fwd_spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S327) - params_0.lens_0.w2_0, f32(_S328) - params_0.lens_0.h2_0), _S330);
    var _S332 : DiffPair_float_0 = DiffPair_float_0( 9.9999997473787516e-05f, 0.0f );
    var _S333 : DiffPair_float_0 = DiffPair_float_0( _S331.primal_0, _S331.differential_0 );
    var _S334 : DiffPair_float_0 = _d_max_0(_S332, _S333);
    var _S335 : DiffPair_float_0 = DiffPair_float_0( _S334.primal_0, _S334.differential_0 );
    return _S335;
}

fn s_fwd_tap_1( _S336 : i32,  _S337 : i32,  _S338 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S339 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S340 : vec4<u32> = params_0.lens_0.bounds_0;
    var offset_1 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_15 : vec4<f32> = input_0[(_S337 + offset_1.y) * i32(params_0.lens_0.input_size_0.x) + _S336 + offset_1.x];
    var _S341 : bool;
    if(!_S339)
    {
        _S341 = true;
    }
    else
    {
        _S341 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S341)
    {
        var _S342 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_15, vec4<f32>(0.0f) );
        return _S342;
    }
    var _S343 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S338.primal_0, _S338.differential_0 );
    var _S344 : DiffPair_float_0 = s_fwd_brightness_0(i32(_S340.x) + _S336, i32(_S340.y) + _S337, _S343);
    var _S345 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_15, vec4<f32>(0.0f) - vec4<f32>((_S344.differential_0 / _S344.primal_0)) * s_15 );
    return _S345;
}

fn s_fwd_sample_0( _S346 : DiffPair_vectorx3Cfloatx2C2x3E_0,  _S347 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S348 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S349 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S346.primal_0, _S346.differential_0 );
    var _S350 : DiffPair_Pixel4c_0 = s_fwd_pixel4c_0(i32(1), _S349, params_0.lens_0.bounds_0.zw);
    var _S351 : i32 = Pixel4c_row_0(_S350.primal_0, i32(0));
    var _S352 : i32 = Pixel4c_column_0(_S350.primal_0, i32(0));
    var _S353 : i32 = Pixel4c_column_0(_S350.primal_0, i32(1));
    var _S354 : i32 = Pixel4c_column_0(_S350.primal_0, i32(2));
    var _S355 : i32 = Pixel4c_column_0(_S350.primal_0, i32(3));
    var _S356 : i32 = Pixel4c_row_0(_S350.primal_0, i32(1));
    var _S357 : i32 = Pixel4c_row_0(_S350.primal_0, i32(2));
    var _S358 : i32 = Pixel4c_row_0(_S350.primal_0, i32(3));
    var _S359 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S347.primal_0, _S347.differential_0 );
    var _S360 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S352, _S351, _S359, _S348);
    var _S361 : vec4<f32> = vec4<f32>(_S350.primal_0.kx_0[i32(0)]);
    var _S362 : vec4<f32> = vec4<f32>(_S350.differential_0.kx_1[i32(0)]);
    var _S363 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S353, _S351, _S359, _S348);
    var _S364 : vec4<f32> = vec4<f32>(_S350.primal_0.kx_0[i32(1)]);
    var _S365 : vec4<f32> = vec4<f32>(_S350.differential_0.kx_1[i32(1)]);
    var _S366 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S354, _S351, _S359, _S348);
    var _S367 : vec4<f32> = vec4<f32>(_S350.primal_0.kx_0[i32(2)]);
    var _S368 : vec4<f32> = vec4<f32>(_S350.differential_0.kx_1[i32(2)]);
    var _S369 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S355, _S351, _S359, _S348);
    var _S370 : vec4<f32> = vec4<f32>(_S350.primal_0.kx_0[i32(3)]);
    var _S371 : vec4<f32> = vec4<f32>(_S350.differential_0.kx_1[i32(3)]);
    var h_3 : vec4<f32> = _S361 * _S360.primal_0 + _S364 * _S363.primal_0 + _S367 * _S366.primal_0 + _S370 * _S369.primal_0;
    var _S372 : vec4<f32> = vec4<f32>(_S350.primal_0.ky_0[i32(0)]);
    var _S373 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S352, _S356, _S359, _S348);
    var _S374 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S353, _S356, _S359, _S348);
    var _S375 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S354, _S356, _S359, _S348);
    var _S376 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S355, _S356, _S359, _S348);
    var h_4 : vec4<f32> = _S361 * _S373.primal_0 + _S364 * _S374.primal_0 + _S367 * _S375.primal_0 + _S370 * _S376.primal_0;
    var _S377 : vec4<f32> = vec4<f32>(_S350.primal_0.ky_0[i32(1)]);
    var _S378 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S352, _S357, _S359, _S348);
    var _S379 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S353, _S357, _S359, _S348);
    var _S380 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S354, _S357, _S359, _S348);
    var _S381 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S355, _S357, _S359, _S348);
    var h_5 : vec4<f32> = _S361 * _S378.primal_0 + _S364 * _S379.primal_0 + _S367 * _S380.primal_0 + _S370 * _S381.primal_0;
    var _S382 : vec4<f32> = vec4<f32>(_S350.primal_0.ky_0[i32(2)]);
    var _S383 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S352, _S358, _S359, _S348);
    var _S384 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S353, _S358, _S359, _S348);
    var _S385 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S354, _S358, _S359, _S348);
    var _S386 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S355, _S358, _S359, _S348);
    var h_6 : vec4<f32> = _S361 * _S383.primal_0 + _S364 * _S384.primal_0 + _S367 * _S385.primal_0 + _S370 * _S386.primal_0;
    var _S387 : vec4<f32> = vec4<f32>(_S350.primal_0.ky_0[i32(3)]);
    var sum_1 : vec4<f32> = _S372 * h_3 + _S377 * h_4 + _S382 * h_5 + _S387 * h_6;
    var _S388 : vec4<f32> = vec4<f32>(_S350.primal_0.scale_1);
    var _S389 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( sum_1 * _S388, (vec4<f32>(_S350.differential_0.ky_1[i32(0)]) * h_3 + (_S362 * _S360.primal_0 + _S360.differential_0 * _S361 + (_S365 * _S363.primal_0 + _S363.differential_0 * _S364) + (_S368 * _S366.primal_0 + _S366.differential_0 * _S367) + (_S371 * _S369.primal_0 + _S369.differential_0 * _S370)) * _S372 + (vec4<f32>(_S350.differential_0.ky_1[i32(1)]) * h_4 + (_S362 * _S373.primal_0 + _S373.differential_0 * _S361 + (_S365 * _S374.primal_0 + _S374.differential_0 * _S364) + (_S368 * _S375.primal_0 + _S375.differential_0 * _S367) + (_S371 * _S376.primal_0 + _S376.differential_0 * _S370)) * _S377) + (vec4<f32>(_S350.differential_0.ky_1[i32(2)]) * h_5 + (_S362 * _S378.primal_0 + _S378.differential_0 * _S361 + (_S365 * _S379.primal_0 + _S379.differential_0 * _S364) + (_S368 * _S380.primal_0 + _S380.differential_0 * _S367) + (_S371 * _S381.primal_0 + _S381.differential_0 * _S370)) * _S382) + (vec4<f32>(_S350.differential_0.ky_1[i32(3)]) * h_6 + (_S362 * _S383.primal_0 + _S383.differential_0 * _S361 + (_S365 * _S384.primal_0 + _S384.differential_0 * _S364) + (_S368 * _S385.primal_0 + _S385.differential_0 * _S367) + (_S371 * _S386.primal_0 + _S386.differential_0 * _S370)) * _S387)) * _S388 + vec4<f32>(_S350.differential_0.scale_2) * sum_1 );
    return _S389;
}

fn s_fwd_lens_0( _S390 : vec2<u32>,  _S391 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S392 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var at_7 : vec2<u32> = params_0.lens_0.output_origin_0 + _S390;
    var _S393 : f32 = (f32(at_7.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S394 : f32 = (f32(at_7.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_1 : vec2<f32> = vec2<f32>(_S393, _S394);
    var radius_2 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S393, _S394);
    var _S395 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S391.primal_0, _S391.differential_0 );
    var _S396 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(0), _S395);
    var _S397 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S396.primal_0, _S396.differential_0 );
    var _S398 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S397, _S395, _S392);
    var _S399 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(1), _S395);
    var _S400 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S399.primal_0, _S399.differential_0 );
    var _S401 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S400, _S395, _S392);
    var _S402 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(2), _S395);
    var _S403 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S402.primal_0, _S402.differential_0 );
    var _S404 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S403, _S395, _S392);
    var _S405 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(_S398.primal_0.x, _S401.primal_0.y, _S404.primal_0.z, _S401.primal_0.w), vec4<f32>(_S398.differential_0.x, _S401.differential_0.y, _S404.differential_0.z, _S401.differential_0.w) );
    return _S405;
}

fn along_1( _S406 : vec4<f32>,  _S407 : vec2<u32>) -> vec4<f32>
{
    var _S408 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), _S406 );
    return s_fwd_lens_0(_S407, _S408, true).differential_0;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_backward(@builtin(global_invocation_id) id_6 : vec3<u32>)
{
    var _S409 : u32 = id_6.x;
    var _S410 : bool;
    if((_S409 >= (params_0.pass_0.width_0)))
    {
        _S410 = true;
    }
    else
    {
        _S410 = ((id_6.y) >= (params_0.pass_0.height_0));
    }
    if(_S410)
    {
        return;
    }
    var i_6 : u32 = id_6.y * params_0.pass_0.width_0 + _S409;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_6] = vec4<f32>(0.0f);
        return;
    }
    var d_out_0 : vec3<f32> = derivative_in_0[i_6].xyz;
    var _S411 : vec2<u32> = id_6.xy;
    derivative_out_0[i_6] = vec4<f32>(dot(along_1(vec4<f32>(1.0f, 0.0f, 0.0f, 0.0f), _S411).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 1.0f, 0.0f, 0.0f), _S411).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 0.0f, 1.0f, 0.0f), _S411).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 0.0f, 0.0f, 1.0f), _S411).xyz, d_out_0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_forward_diff(@builtin(global_invocation_id) id_7 : vec3<u32>)
{
    var _S412 : u32 = id_7.x;
    var _S413 : bool;
    if((_S412 >= (params_0.pass_0.width_0)))
    {
        _S413 = true;
    }
    else
    {
        _S413 = ((id_7.y) >= (params_0.pass_0.height_0));
    }
    if(_S413)
    {
        return;
    }
    var i_7 : u32 = id_7.y * params_0.pass_0.width_0 + _S412;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_7] = vec4<f32>(0.0f);
        return;
    }
    derivative_out_0[i_7] = along_1(derivative_in_0[i_7], id_7.xy);
    return;
}

