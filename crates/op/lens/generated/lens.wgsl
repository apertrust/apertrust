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
    return m_0;
}

fn devignetting_0( m_1 : Modifier_0) -> bool
{
    return (m_1.maps_0.w) != 0.0f;
}

fn normalized_0( pixel_0 : vec2<f32>,  m_2 : Modifier_0) -> vec2<f32>
{
    var _S204 : f32 = m_2.frame_0.x;
    return vec2<f32>(fma(pixel_0.x, _S204, - m_2.frame_0.y), fma(pixel_0.y, _S204, - m_2.frame_0.z));
}

fn devignetting_factor_0( point_0 : vec2<f32>,  m_3 : Modifier_0) -> f32
{
    var _S205 : f32 = m_3.vignetting_0.w;
    var x_5 : f32 = point_0.x * _S205;
    var y_1 : f32 = point_0.y * _S205;
    var r2_0 : f32 = x_5 * x_5 + y_1 * y_1;
    var r4_0 : f32 = r2_0 * r2_0;
    var c_2 : f32 = 1.0f + (m_3.vignetting_0.x * r2_0 + (m_3.vignetting_0.y * r4_0 + m_3.vignetting_0.z * (r4_0 * r2_0)));
    var _S206 : f32;
    if((c_2 > 0.0f))
    {
        _S206 = 1.0f / c_2;
    }
    else
    {
        _S206 = 0.0f;
    }
    return _S206;
}

@compute
@workgroup_size(16, 16, 1)
fn lensfun_vignette(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S207 : u32 = id_2.x;
    var _S208 : bool;
    if((_S207 >= (params_0.pass_0.width_0)))
    {
        _S208 = true;
    }
    else
    {
        _S208 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S208)
    {
        return;
    }
    var i_5 : u32 = id_2.y * params_0.lens_0.input_size_0.x + _S207;
    var _S209 : vec2<i32> = vec2<i32>(params_0.lens_0.input_origin_0 + id_2.xy);
    var v_6 : vec4<f32> = input_0[i_5];
    var v_7 : vec4<f32>;
    if(((params_0.lens_0.strength_0) > 0.0f))
    {
        v_7 = vec4<f32>(vec3<f32>((1.0f + manual_gain_0(_S209.x, _S209.y))) * v_6.xyz, v_6.w);
    }
    else
    {
        v_7 = v_6;
    }
    var m_4 : Modifier_0 = modifier_0();
    if(devignetting_0(m_4))
    {
        v_7 = vec4<f32>(v_7.xyz * vec3<f32>(devignetting_factor_0(normalized_0(vec2<f32>(_S209), m_4), m_4)), v_7.w);
    }
    output_0[i_5] = v_7;
    return;
}

fn coordinates_0( point_1 : vec2<f32>,  m_5 : Modifier_0) -> vec2<f32>
{
    var p_1 : vec2<f32> = point_1 * vec2<f32>(m_5.maps_0.x);
    var model_0 : f32 = m_5.maps_0.y;
    var _S210 : f32 = p_1.x;
    var _S211 : f32 = p_1.y;
    var ru2_0 : f32 = _S210 * _S210 + _S211 * _S211;
    var p_2 : vec2<f32>;
    if(model_0 == 1.0f)
    {
        p_2 = p_1 * vec2<f32>((m_5.distortion_0.y + m_5.distortion_0.x * ru2_0));
    }
    else
    {
        if(model_0 == 2.0f)
        {
            p_2 = p_1 * vec2<f32>((1.0f + (m_5.distortion_0.x * ru2_0 + m_5.distortion_0.y * ru2_0 * ru2_0)));
        }
        else
        {
            if(model_0 == 3.0f)
            {
                var r_4 : f32 = sqrt(ru2_0);
                p_2 = p_1 * vec2<f32>((m_5.distortion_0.x * ru2_0 * r_4 + m_5.distortion_0.y * ru2_0 + m_5.distortion_0.z * r_4 + m_5.distortion_0.w));
            }
            else
            {
                p_2 = p_1;
            }
        }
    }
    return p_2;
}

fn tca_poly3_0( p_3 : vec2<f32>,  v_8 : f32,  c_3 : f32,  b_2 : f32,  roots_0 : bool) -> vec2<f32>
{
    var _S212 : f32 = p_3.x;
    var _S213 : f32 = p_3.y;
    var ru2_1 : f32 = _S212 * _S212 + _S213 * _S213;
    var poly2_0 : f32;
    if(roots_0)
    {
        poly2_0 = b_2 * ru2_1 + c_3 * sqrt(ru2_1) + v_8;
    }
    else
    {
        poly2_0 = b_2 * ru2_1 + v_8;
    }
    return p_3 * vec2<f32>(poly2_0);
}

fn tca_1( p_4 : vec2<f32>,  blue_0 : bool,  m_6 : Modifier_0) -> vec2<f32>
{
    var model_1 : f32 = m_6.maps_0.z;
    if(model_1 == 1.0f)
    {
        var _S214 : f32;
        if(blue_0)
        {
            _S214 = m_6.tca_0.y;
        }
        else
        {
            _S214 = m_6.tca_0.x;
        }
        return p_4 * vec2<f32>(_S214);
    }
    if(model_1 == 2.0f)
    {
        var _S215 : f32 = m_6.tca_0.z;
        var _S216 : bool;
        if(_S215 == 0.0f)
        {
            _S216 = (m_6.tca_0.w) == 0.0f;
        }
        else
        {
            _S216 = false;
        }
        var roots_1 : bool = !_S216;
        var _S217 : vec2<f32>;
        if(blue_0)
        {
            _S217 = tca_poly3_0(p_4, m_6.tca_0.y, m_6.tca_0.w, m_6.tca_b_0.y, roots_1);
        }
        else
        {
            _S217 = tca_poly3_0(p_4, m_6.tca_0.x, _S215, m_6.tca_b_0.x, roots_1);
        }
        return _S217;
    }
    return p_4;
}

fn pixel_1( point_2 : vec2<f32>,  m_7 : Modifier_0) -> vec2<f32>
{
    var _S218 : f32 = m_7.frame_0.w;
    return vec2<f32>((point_2.x + m_7.frame_0.y) * _S218, (point_2.y + m_7.frame_0.z) * _S218);
}

fn lensfun_position_0( _S219 : vec2<f32>,  _S220 : Modifier_0) -> vec2<f32>
{
    return clamp(pixel_1(_S219, _S220) - vec2<f32>(params_0.lens_0.bounds_0.xy), vec2<f32>(0.0f), vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f));
}

@compute
@workgroup_size(16, 16, 1)
fn lensfun_main(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S221 : u32 = id_3.x;
    var _S222 : bool;
    if((_S221 >= (params_0.pass_0.width_0)))
    {
        _S222 = true;
    }
    else
    {
        _S222 = ((id_3.y) >= (params_0.pass_0.height_0));
    }
    if(_S222)
    {
        return;
    }
    var m_8 : Modifier_0 = modifier_0();
    var point_3 : vec2<f32> = coordinates_0(normalized_0(vec2<f32>(params_0.lens_0.output_origin_0 + id_3.xy), m_8), m_8);
    var slots_3 : vec4<f32> = vec4<f32>(0.0f);
    var _S223 : vec4<f32> = sample_0(lensfun_position_0(point_3, m_8), slots_3, false);
    output_0[id_3.y * params_0.pass_0.width_0 + _S221] = vec4<f32>(sample_0(lensfun_position_0(tca_1(point_3, false, m_8), m_8), slots_3, false).x, _S223.y, sample_0(lensfun_position_0(tca_1(point_3, true, m_8), m_8), slots_3, false).z, _S223.w);
    return;
}

fn s_fwd_position_0( _S224 : vec2<f32>,  _S225 : f32,  _S226 : u32,  _S227 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S228 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S227.primal_0, _S227.differential_0 );
    var _S229 : DiffPair_float_0 = s_fwd_spline_0(u32(0), u32(1) + _S226, params_0.lens_0.nc_0, _S225, _S228);
    var _S230 : DiffPair_float_0 = DiffPair_float_0( _S229.primal_0, _S229.differential_0 );
    var _S231 : DiffPair_float_0 = DiffPair_float_0( _S224.x, 0.0f );
    var _S232 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.w2_0, 0.0f );
    var _S233 : DiffPair_float_0 = fused_forward_0(_S230, _S231, _S232);
    var _S234 : DiffPair_float_0 = DiffPair_float_0( _S224.y, 0.0f );
    var _S235 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.h2_0, 0.0f );
    var _S236 : DiffPair_float_0 = fused_forward_0(_S230, _S234, _S235);
    var _S237 : vec2<f32> = vec2<f32>(0.0f);
    var _S238 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S233.primal_0 - f32(params_0.lens_0.bounds_0.x), _S236.primal_0 - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(_S233.differential_0, _S236.differential_0) );
    var _S239 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(0.0f), _S237 );
    var _S240 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f), _S237 );
    var _S241 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_clamp_vector_0(_S238, _S239, _S240);
    var _S242 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S241.primal_0, _S241.differential_0 );
    return _S242;
}

fn s_fwd_brightness_0( _S243 : i32,  _S244 : i32,  _S245 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S246 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S245.primal_0, _S245.differential_0 );
    var _S247 : DiffPair_float_0 = s_fwd_spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S243) - params_0.lens_0.w2_0, f32(_S244) - params_0.lens_0.h2_0), _S246);
    var _S248 : DiffPair_float_0 = DiffPair_float_0( 9.9999997473787516e-05f, 0.0f );
    var _S249 : DiffPair_float_0 = DiffPair_float_0( _S247.primal_0, _S247.differential_0 );
    var _S250 : DiffPair_float_0 = _d_max_0(_S248, _S249);
    var _S251 : DiffPair_float_0 = DiffPair_float_0( _S250.primal_0, _S250.differential_0 );
    return _S251;
}

fn s_fwd_tap_1( _S252 : i32,  _S253 : i32,  _S254 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S255 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S256 : vec4<u32> = params_0.lens_0.bounds_0;
    var offset_1 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_5 : vec4<f32> = input_0[(_S253 + offset_1.y) * i32(params_0.lens_0.input_size_0.x) + _S252 + offset_1.x];
    var _S257 : bool;
    if(!_S255)
    {
        _S257 = true;
    }
    else
    {
        _S257 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S257)
    {
        var _S258 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_5, vec4<f32>(0.0f) );
        return _S258;
    }
    var _S259 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S254.primal_0, _S254.differential_0 );
    var _S260 : DiffPair_float_0 = s_fwd_brightness_0(i32(_S256.x) + _S252, i32(_S256.y) + _S253, _S259);
    var _S261 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_5, vec4<f32>(0.0f) - vec4<f32>((_S260.differential_0 / _S260.primal_0)) * s_5 );
    return _S261;
}

fn s_fwd_sample_0( _S262 : DiffPair_vectorx3Cfloatx2C2x3E_0,  _S263 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S264 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S265 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S262.primal_0, _S262.differential_0 );
    var _S266 : DiffPair_Pixel4c_0 = s_fwd_pixel4c_0(i32(1), _S265, params_0.lens_0.bounds_0.zw);
    var _S267 : i32 = Pixel4c_row_0(_S266.primal_0, i32(0));
    var _S268 : i32 = Pixel4c_column_0(_S266.primal_0, i32(0));
    var _S269 : i32 = Pixel4c_column_0(_S266.primal_0, i32(1));
    var _S270 : i32 = Pixel4c_column_0(_S266.primal_0, i32(2));
    var _S271 : i32 = Pixel4c_column_0(_S266.primal_0, i32(3));
    var _S272 : i32 = Pixel4c_row_0(_S266.primal_0, i32(1));
    var _S273 : i32 = Pixel4c_row_0(_S266.primal_0, i32(2));
    var _S274 : i32 = Pixel4c_row_0(_S266.primal_0, i32(3));
    var _S275 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S263.primal_0, _S263.differential_0 );
    var _S276 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S268, _S267, _S275, _S264);
    var _S277 : vec4<f32> = vec4<f32>(_S266.primal_0.kx_0[i32(0)]);
    var _S278 : vec4<f32> = vec4<f32>(_S266.differential_0.kx_1[i32(0)]);
    var _S279 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S269, _S267, _S275, _S264);
    var _S280 : vec4<f32> = vec4<f32>(_S266.primal_0.kx_0[i32(1)]);
    var _S281 : vec4<f32> = vec4<f32>(_S266.differential_0.kx_1[i32(1)]);
    var _S282 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S270, _S267, _S275, _S264);
    var _S283 : vec4<f32> = vec4<f32>(_S266.primal_0.kx_0[i32(2)]);
    var _S284 : vec4<f32> = vec4<f32>(_S266.differential_0.kx_1[i32(2)]);
    var _S285 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S271, _S267, _S275, _S264);
    var _S286 : vec4<f32> = vec4<f32>(_S266.primal_0.kx_0[i32(3)]);
    var _S287 : vec4<f32> = vec4<f32>(_S266.differential_0.kx_1[i32(3)]);
    var h_1 : vec4<f32> = _S277 * _S276.primal_0 + _S280 * _S279.primal_0 + _S283 * _S282.primal_0 + _S286 * _S285.primal_0;
    var _S288 : vec4<f32> = vec4<f32>(_S266.primal_0.ky_0[i32(0)]);
    var _S289 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S268, _S272, _S275, _S264);
    var _S290 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S269, _S272, _S275, _S264);
    var _S291 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S270, _S272, _S275, _S264);
    var _S292 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S271, _S272, _S275, _S264);
    var h_2 : vec4<f32> = _S277 * _S289.primal_0 + _S280 * _S290.primal_0 + _S283 * _S291.primal_0 + _S286 * _S292.primal_0;
    var _S293 : vec4<f32> = vec4<f32>(_S266.primal_0.ky_0[i32(1)]);
    var _S294 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S268, _S273, _S275, _S264);
    var _S295 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S269, _S273, _S275, _S264);
    var _S296 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S270, _S273, _S275, _S264);
    var _S297 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S271, _S273, _S275, _S264);
    var h_3 : vec4<f32> = _S277 * _S294.primal_0 + _S280 * _S295.primal_0 + _S283 * _S296.primal_0 + _S286 * _S297.primal_0;
    var _S298 : vec4<f32> = vec4<f32>(_S266.primal_0.ky_0[i32(2)]);
    var _S299 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S268, _S274, _S275, _S264);
    var _S300 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S269, _S274, _S275, _S264);
    var _S301 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S270, _S274, _S275, _S264);
    var _S302 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S271, _S274, _S275, _S264);
    var h_4 : vec4<f32> = _S277 * _S299.primal_0 + _S280 * _S300.primal_0 + _S283 * _S301.primal_0 + _S286 * _S302.primal_0;
    var _S303 : vec4<f32> = vec4<f32>(_S266.primal_0.ky_0[i32(3)]);
    var sum_0 : vec4<f32> = _S288 * h_1 + _S293 * h_2 + _S298 * h_3 + _S303 * h_4;
    var _S304 : vec4<f32> = vec4<f32>(_S266.primal_0.scale_1);
    var _S305 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( sum_0 * _S304, (vec4<f32>(_S266.differential_0.ky_1[i32(0)]) * h_1 + (_S278 * _S276.primal_0 + _S276.differential_0 * _S277 + (_S281 * _S279.primal_0 + _S279.differential_0 * _S280) + (_S284 * _S282.primal_0 + _S282.differential_0 * _S283) + (_S287 * _S285.primal_0 + _S285.differential_0 * _S286)) * _S288 + (vec4<f32>(_S266.differential_0.ky_1[i32(1)]) * h_2 + (_S278 * _S289.primal_0 + _S289.differential_0 * _S277 + (_S281 * _S290.primal_0 + _S290.differential_0 * _S280) + (_S284 * _S291.primal_0 + _S291.differential_0 * _S283) + (_S287 * _S292.primal_0 + _S292.differential_0 * _S286)) * _S293) + (vec4<f32>(_S266.differential_0.ky_1[i32(2)]) * h_3 + (_S278 * _S294.primal_0 + _S294.differential_0 * _S277 + (_S281 * _S295.primal_0 + _S295.differential_0 * _S280) + (_S284 * _S296.primal_0 + _S296.differential_0 * _S283) + (_S287 * _S297.primal_0 + _S297.differential_0 * _S286)) * _S298) + (vec4<f32>(_S266.differential_0.ky_1[i32(3)]) * h_4 + (_S278 * _S299.primal_0 + _S299.differential_0 * _S277 + (_S281 * _S300.primal_0 + _S300.differential_0 * _S280) + (_S284 * _S301.primal_0 + _S301.differential_0 * _S283) + (_S287 * _S302.primal_0 + _S302.differential_0 * _S286)) * _S303)) * _S304 + vec4<f32>(_S266.differential_0.scale_2) * sum_0 );
    return _S305;
}

fn s_fwd_lens_0( _S306 : vec2<u32>,  _S307 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S308 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var at_5 : vec2<u32> = params_0.lens_0.output_origin_0 + _S306;
    var _S309 : f32 = (f32(at_5.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S310 : f32 = (f32(at_5.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_1 : vec2<f32> = vec2<f32>(_S309, _S310);
    var radius_2 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S309, _S310);
    var _S311 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S307.primal_0, _S307.differential_0 );
    var _S312 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(0), _S311);
    var _S313 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S312.primal_0, _S312.differential_0 );
    var _S314 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S313, _S311, _S308);
    var _S315 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(1), _S311);
    var _S316 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S315.primal_0, _S315.differential_0 );
    var _S317 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S316, _S311, _S308);
    var _S318 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(2), _S311);
    var _S319 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S318.primal_0, _S318.differential_0 );
    var _S320 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S319, _S311, _S308);
    var _S321 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(_S314.primal_0.x, _S317.primal_0.y, _S320.primal_0.z, _S317.primal_0.w), vec4<f32>(_S314.differential_0.x, _S317.differential_0.y, _S320.differential_0.z, _S317.differential_0.w) );
    return _S321;
}

fn along_0( _S322 : vec4<f32>,  _S323 : vec2<u32>) -> vec4<f32>
{
    var _S324 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), _S322 );
    return s_fwd_lens_0(_S323, _S324, true).differential_0;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_backward(@builtin(global_invocation_id) id_4 : vec3<u32>)
{
    var _S325 : u32 = id_4.x;
    var _S326 : bool;
    if((_S325 >= (params_0.pass_0.width_0)))
    {
        _S326 = true;
    }
    else
    {
        _S326 = ((id_4.y) >= (params_0.pass_0.height_0));
    }
    if(_S326)
    {
        return;
    }
    var i_6 : u32 = id_4.y * params_0.pass_0.width_0 + _S325;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_6] = vec4<f32>(0.0f);
        return;
    }
    var d_out_0 : vec3<f32> = derivative_in_0[i_6].xyz;
    var _S327 : vec2<u32> = id_4.xy;
    derivative_out_0[i_6] = vec4<f32>(dot(along_0(vec4<f32>(1.0f, 0.0f, 0.0f, 0.0f), _S327).xyz, d_out_0), dot(along_0(vec4<f32>(0.0f, 1.0f, 0.0f, 0.0f), _S327).xyz, d_out_0), dot(along_0(vec4<f32>(0.0f, 0.0f, 1.0f, 0.0f), _S327).xyz, d_out_0), dot(along_0(vec4<f32>(0.0f, 0.0f, 0.0f, 1.0f), _S327).xyz, d_out_0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_forward_diff(@builtin(global_invocation_id) id_5 : vec3<u32>)
{
    var _S328 : u32 = id_5.x;
    var _S329 : bool;
    if((_S328 >= (params_0.pass_0.width_0)))
    {
        _S329 = true;
    }
    else
    {
        _S329 = ((id_5.y) >= (params_0.pass_0.height_0));
    }
    if(_S329)
    {
        return;
    }
    var i_7 : u32 = id_5.y * params_0.pass_0.width_0 + _S328;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_7] = vec4<f32>(0.0f);
        return;
    }
    derivative_out_0[i_7] = along_0(derivative_in_0[i_7], id_5.xy);
    return;
}

